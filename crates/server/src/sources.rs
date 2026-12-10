//! 外のデータソース（設定 `HEXASCOPE_SOURCES`）: データソースの一覧の道 `GET /api/sources`（castlist の表の一覧も）と、`GET /api/frame?source=<名>` の中継。
//!
//! 外のデータソースは、受け渡しの frame（`hexascope/1`）をそのまま返す物。hexascope は、聞かれるたびにデータソースを 1 度 `GET` し、返った本文を
//! [`Frame::parse`] で確かめてから、字を変えずに画面に返す。行は覚えない（控えも cache も持たない）。覚えるのは、データソースごとに
//! 最後に読めた frame の題（`source.title`）だけで、一覧の道 `/api/sources` の `title` に出す（起こし直すと消える）。
//!
//! 守り（castlist の翻訳と同じ考え方）:
//! - `GET` だけを送る。送る header は `Host`（設定 `HEXASCOPE_SOURCE_HOSTS` に書いた字。書かなければ聞く先の `<host>:<port>` のまま）と
//!   `Accept` だけで、browser から来た header は何も渡さない。移した先（3xx）へは、ついて行かない。接続は使い回さない。
//! - 読む全体（並んで待つ時間・つなぐ・答えを読み終えるまで）に期限（[`crate::SOURCE_BUDGET`]）を置く。期限は問いを受けた時から
//!   数え、読む内に過ぎれば 502、並ぶ内に過ぎれば 503（読む順は先に並んだ物から空くので、ふつうは読み始めてから 502 になる）。
//! - 外のデータソースを読むのは、データソースみなで 1 度に 1 つ（castlist の翻訳と同じ形の並びを、外のデータソースみなで 1 つ持つ。castlist の並びとは別。
//!   [`MAX_WAITING`] を超えた問いは、すぐ 503）。同時に memory に持つ外のデータソースの答えと、読んだ frame を、1 つ分に抑えるため。
//! - 答えの本文は、読みながら数え、上限（[`crate::SOURCE_MAX_BYTES`]）を越えれば切って 502。
//! - 200 でない答え（4xx は `errors.source.refused`、ほかは `errors.source.upstream`）・型が `application/json` でない答え・読めない frame・問いと合わない frame（データソースの名・`from`・`to`・問いに
//!   書いた `table`）は 502。訳は記録（stdout）に 1 行残し、答えにはデータソースの字（誤りの字・聞く先）を出さない。
use std::sync::Mutex;
use std::time::Duration;

use axum::body::Bytes;
use axum::http::{Request, StatusCode, header};
use axum::response::Response;
use hexascope_core::bridge::TABLES;
use hexascope_core::frame::{Frame, Text as Title, slug};
use http_body_util::{BodyExt, Empty, LengthLimitError, Limited};
use hyper_util::rt::TokioIo;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::time::Instant;

use crate::Config;
use crate::config::{CASTLIST_SOURCE, Settings, Source};
use crate::errors::{Text, reply};
use crate::rows::{MAX_WAITING, Params, Queue, Refusal, json, utc, window};

/// データソースの一覧の道の path。
pub(crate) const PATH: &str = "/api/sources";

/// `GET /api/sources` の答え: `{"sources": [{"name": …, "kind": "builtin" | "external"}, …]}`。castlist が先で、外のデータソースは
/// 設定に書いた順。聞く先の URL は出さない（画面はデータソースを直に読まないので要らず、中の host と port を外に見せない）。
/// castlist だけが表の一覧 `tables`（`[{"name": …, "label": {"ja": …, "en": …}}, …]`。初めが既定の表）を持つ。外のデータソースの表は
/// hexascope が知らないので書かない。外のデータソースは、一度読めた後は、その frame の題 `title`（`{"ja": …, "en": …}`。在る言語だけ）を持つ。
/// 前の名（設定 `HEXASCOPE_SOURCE_ALIASES`）があれば、`aliases`（`{"前の名": "今の名", …}`）も書く。どちらも任意の欄。
pub(crate) fn list(settings: &Settings, sources: &Sources) -> Response {
    let tables: Vec<_> = TABLES
        .iter()
        .map(|table| {
            serde_json::json!({
                "name": table.name,
                "label": {"ja": table.ja, "en": table.en},
            })
        })
        .collect();
    let sources: Vec<_> = std::iter::once(serde_json::json!({
        "name": CASTLIST_SOURCE,
        "kind": "builtin",
        "tables": tables,
    }))
    .chain(sources.list.iter().map(|upstream| {
        let mut item = serde_json::json!({
            "name": upstream.source.name,
            "kind": "external",
        });
        if let Some(title) = upstream.title() {
            item["title"] = title;
        }
        item
    }))
    .collect();
    let mut answer = serde_json::json!({ "sources": sources });
    if !settings.aliases.is_empty() {
        answer["aliases"] = settings
            .aliases
            .iter()
            .map(|(alias, target)| (alias.clone(), serde_json::Value::from(target.as_str())))
            .collect::<serde_json::Map<_, _>>()
            .into();
    }
    json(answer.to_string())
}

/// 知らないデータソースの名への答え（404）。
pub(crate) fn unknown() -> Response {
    reply(
        StatusCode::NOT_FOUND,
        "NotFound",
        &Text::new("errors.source.unknown"),
    )
}

/// 外のデータソースみな（設定に書いた順）と、それらを読む順（データソースみなで 1 つ）。
#[derive(Debug)]
pub(crate) struct Sources {
    list: Vec<Upstream>,
    queue: Queue,
}

impl Sources {
    pub(crate) fn new(settings: &Settings, config: &Config) -> Self {
        Self {
            list: settings
                .sources
                .iter()
                .map(|source| Upstream {
                    source: source.clone(),
                    budget: config.source_budget,
                    max_bytes: config.source_max_bytes,
                    title: Mutex::new(Title::default()),
                })
                .collect(),
            queue: Queue::new(MAX_WAITING),
        }
    }

    /// 名のデータソースを中継する。知らない名なら 404。
    pub(crate) async fn relay(&self, name: &str, params: &Params) -> Response {
        match self
            .list
            .iter()
            .find(|upstream| upstream.source.name == name)
        {
            Some(upstream) => upstream.relay(&self.queue, params).await,
            None => unknown(),
        }
    }
}

/// 外のデータソース 1 つと、その上限。
#[derive(Debug)]
struct Upstream {
    source: Source,
    budget: Duration,
    max_bytes: usize,
    /// 最後に読めた frame の題（読めていなければ空）。
    title: Mutex<Title>,
}

/// データソースに聞けなかった訳（記録に書く。答えには出さない）。
#[derive(Debug)]
enum Fault {
    /// つながらない・送れない・本文を読み終えられない。
    Http(String),
    /// 200 でない答え。
    Status(StatusCode),
    /// 型が `application/json` でない答え（見えた型）。
    Type(String),
    /// 期限までに読み終えなかった。
    Slow,
    /// 本文が上限を越えた。
    TooLarge,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Http(e) => f.write_str(e),
            Self::Status(status) => write!(f, "200 でない答え（{status}）"),
            Self::Type(seen) => write!(f, "型が application/json でない答え（{seen:?}）"),
            Self::Slow => f.write_str("期限までに読み終えなかった"),
            Self::TooLarge => f.write_str("本文が上限を越えた"),
        }
    }
}

impl Upstream {
    /// 引数を確かめ、読む順を待ってデータソースを読み、確かめた本文をそのまま返す。断る時は、その答え（400・502・503）。
    async fn relay(&self, queue: &Queue, params: &Params) -> Response {
        // 期限は、問いを受けた時から数える（並んで待つ時間も、この内）。
        let deadline = Instant::now() + self.budget;
        let (from, to) = match window(params) {
            Ok(window) => window,
            Err(refused) => return *refused,
        };
        if params.table.as_deref().is_some_and(|table| !slug(table)) {
            return reply(
                StatusCode::BAD_REQUEST,
                "ValidationException",
                &Text::new("errors.source.table"),
            );
        }
        let target = self.target(from, to, params);
        let turn = match queue.enter(deadline).await {
            Ok(turn) => turn,
            Err(Refusal::Busy) => return self.unavailable("errors.source.busy"),
            Err(Refusal::Waited) => return self.unavailable("errors.source.waited"),
        };
        let body = match tokio::time::timeout_at(deadline, self.fetch(&target)).await {
            Ok(Ok(body)) => body,
            Ok(Err(fault)) => return self.failed(&fault),
            Err(_) => return self.failed(&Fault::Slow),
        };
        // 読む順は、frame を確かめ終えるまで握る（本文と、読んだ frame を、同時に 2 つの問いの分は持たない）。
        let checked = std::str::from_utf8(&body)
            .map_err(|e| e.to_string())
            .and_then(|text| Frame::parse(text).map_err(|e| e.to_string()))
            .map(|frame| {
                let differs = self.differs(&frame, from, to, params.table.as_deref());
                (differs, frame.source.title)
            });
        drop(turn);
        let checked = checked.map(|(differs, title)| {
            if differs.is_none() && !title.is_empty() {
                *self.title.lock().unwrap_or_else(|e| e.into_inner()) = title;
            }
            differs
        });
        match checked {
            Err(error) => {
                tracing::warn!(
                    source = self.source.name,
                    api = self.source.url(),
                    error,
                    "データソースの答えを frame として読めない"
                );
                return bad_gateway(&Text::new("errors.source.invalid"));
            }
            Ok(Some(error)) => {
                tracing::warn!(
                    source = self.source.name,
                    api = self.source.url(),
                    error,
                    "データソースの答えが問いと合わない"
                );
                return bad_gateway(&Text::new("errors.source.mismatch"));
            }
            Ok(None) => {}
        }
        json(body)
    }

    /// 最後に読めた frame の題（`{"ja": …, "en": …}`。在る言語だけ）。まだ読めていなければ `None`。
    fn title(&self) -> Option<serde_json::Value> {
        let title = self.title.lock().unwrap_or_else(|e| e.into_inner());
        if title.is_empty() {
            return None;
        }
        let mut out = serde_json::Map::new();
        for (lang, text) in [("ja", &title.ja), ("en", &title.en)] {
            if let Some(text) = text {
                out.insert(lang.to_owned(), text.clone().into());
            }
        }
        Some(out.into())
    }

    /// 読んだ frame が問いと合わない所（無ければ `None`）: データソースの名が設定の名と違う・`from`・`to` が問いと違う時刻
    /// （字でなく時刻で比べる）・問いに `table` を書いた時に frame の `table` が違う。
    fn differs(
        &self,
        frame: &Frame,
        from: OffsetDateTime,
        to: OffsetDateTime,
        table: Option<&str>,
    ) -> Option<String> {
        if frame.source.name != self.source.name {
            return Some(format!(
                "source.name が {:?}（設定の名は {:?}）",
                frame.source.name, self.source.name
            ));
        }
        for (at, seen, want) in [("from", &frame.from, from), ("to", &frame.to, to)] {
            if OffsetDateTime::parse(seen, &Rfc3339).ok() != Some(want) {
                return Some(format!("{at} が {seen:?}（問いは {:?}）", utc(want)));
            }
        }
        if let Some(table) = table
            && frame.table.as_deref() != Some(table)
        {
            return Some(format!("table が {:?}（問いは {table:?}）", frame.table));
        }
        None
    }

    /// 聞く道と引数（`<path>?from=…&to=…[&table=…][&next=…]`）。時刻は UTC のミリ秒にそろえた字。
    fn target(&self, from: OffsetDateTime, to: OffsetDateTime, params: &Params) -> String {
        let mut query = vec![("from", utc(from)), ("to", utc(to))];
        query.extend(params.table.clone().map(|table| ("table", table)));
        query.extend(params.next.clone().map(|next| ("next", next)));
        let query = serde_urlencoded::to_string(query).expect("字の組は URL の字にできる");
        format!("{}?{query}", self.source.path)
    }

    /// データソースに 1 度 `GET` し、200 の答えの本文を、上限まで数えながら読む。
    async fn fetch(&self, target: &str) -> Result<Bytes, Fault> {
        let http = |e: &dyn std::fmt::Display| Fault::Http(e.to_string());
        let stream = tokio::net::TcpStream::connect(self.source.authority.as_str())
            .await
            .map_err(|e| http(&e))?;
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .map_err(|e| http(&e))?;
        // 接続を動かす task。読み終えた・期限が来た（この future が捨てられた）時に、落として接続を閉じる。
        let _connection = Abort(tokio::spawn(connection));
        let request = Request::get(target)
            .header(header::HOST, self.source.host.as_str())
            .header(header::ACCEPT, "application/json")
            .body(Empty::<Bytes>::new())
            .expect("確かめた字だけで組む");
        let response = sender.send_request(request).await.map_err(|e| http(&e))?;
        if response.status() != StatusCode::OK {
            return Err(Fault::Status(response.status()));
        }
        // 型は application/json だけ（`; charset=utf-8` などの引数と、大文字の字は受ける）。
        let kind = response
            .headers()
            .get(header::CONTENT_TYPE)
            .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned())
            .unwrap_or_default();
        let essence = kind.split(';').next().unwrap_or_default().trim();
        if !essence.eq_ignore_ascii_case("application/json") {
            return Err(Fault::Type(kind));
        }
        // 大きさを言う答えは、読む前に断る。
        if http_body::Body::size_hint(response.body()).lower() > self.max_bytes as u64 {
            return Err(Fault::TooLarge);
        }
        match Limited::new(response.into_body(), self.max_bytes)
            .collect()
            .await
        {
            Ok(body) => Ok(body.to_bytes()),
            Err(e) if e.is::<LengthLimitError>() => Err(Fault::TooLarge),
            Err(e) => Err(Fault::Http(e.to_string())),
        }
    }

    /// 聞けなかった時: 記録に 1 行残し、決まった字の 502 を返す。
    fn failed(&self, fault: &Fault) -> Response {
        tracing::warn!(
            source = self.source.name,
            api = self.source.url(),
            error = %fault,
            "データソースに聞けない"
        );
        match fault {
            Fault::TooLarge => bad_gateway(
                &Text::new("errors.source.tooLarge")
                    .with_n((self.max_bytes / (1024 * 1024)) as u64),
            ),
            Fault::Type(_) => bad_gateway(&Text::new("errors.source.type")),
            // 問いの中身を断る番号（400・413・414・422）は、届いたデータソースが問いを断った（長い期間を断るデータソースがある）。
            // 状態の番号だけを渡す（字は出さない）。404・410（道が無い。設定の URL が古い）・401・403（守り）・429（混み）などは、
            // 短い期間では直らないので、聞けない（upstream）のまま。
            Fault::Status(status) if refuses_query(*status) => {
                bad_gateway(&Text::new("errors.source.refused").with_n(u64::from(status.as_u16())))
            }
            Fault::Http(_) | Fault::Status(_) | Fault::Slow => {
                bad_gateway(&Text::new("errors.source.upstream"))
            }
        }
    }

    fn unavailable(&self, key: &'static str) -> Response {
        tracing::info!(reason = key, source = self.source.name, "refused");
        reply(
            StatusCode::SERVICE_UNAVAILABLE,
            "Unavailable",
            &Text::new(key),
        )
    }
}

fn bad_gateway(message: &Text) -> Response {
    reply(StatusCode::BAD_GATEWAY, "BadGateway", message)
}

/// 問いの中身（期間・引数・大きさ）を断る状態の番号か（400・413・414・422）。
fn refuses_query(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::BAD_REQUEST
            | StatusCode::PAYLOAD_TOO_LARGE
            | StatusCode::URI_TOO_LONG
            | StatusCode::UNPROCESSABLE_ENTITY
    )
}

/// 落とすと、task を止める。
struct Abort(tokio::task::JoinHandle<Result<(), hyper::Error>>);

impl Drop for Abort {
    fn drop(&mut self) {
        self.0.abort();
    }
}
