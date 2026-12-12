//! 外のデータソース（設定 `HEXASCOPE_SOURCES`）: データソースの一覧の道 `GET /api/sources`（castlist の表の一覧も）と、`GET /api/frame?source=<名>` の中継。
//!
//! 外のデータソースは、受け渡しの frame（`hexascope/1`）をそのまま返す物。hexascope は、聞かれるたびにデータソースを `GET` し、返った本文を
//! [`Frame::parse`] で確かめてから、字を変えずに画面に返す。行は覚えない（控えも cache も持たない）。覚えるのは、データソースごとに
//! 最後に読めた frame の題（`source.title`）と、frame が述べた表の一覧（手がかりの `tables`）だけで、一覧の道 `/api/sources` の
//! `title` と `tables` に出す（起こし直すと消える）。
//!
//! 頁を辿る: 答えに `next`（頁の印）があれば、同じ問い（`from`・`to`・`table`）に `next` を付けて続きを聞き、列ごとに継いで 1 つの frame
//! にして返す（画面は頁を知らなくてよい）。
//! - 頁ごとに、1 頁目と同じ確かめをする。2 頁目からは、列の記述（本文に書かれたままの `fields`。hexascope の知らない型の列も
//!   含む）と表の名（`table`）が 1 頁目と同じかも見る（違えば 502）。題・列・手がかり・`asOf` は 1 頁目の物。
//! - 行は解釈しない。頁の本文から列の中身の字を切り出し（写さず、本文を指す）、列ごとに頁の順に流す。`next` の無い 1 頁だけの答えは、
//!   今までどおり本文をそのまま返す（列も切り出さない）。
//! - 上限に届いたら、頁の境で止め、そこまでの行に切れた印（`truncated`・`truncatedBy`）と、最後に読めた頁の `next` を付けて返す:
//!   行（[`crate::SOURCE_MAX_ROWS`]）と頁（[`crate::SOURCE_MAX_PAGES`]）は `pages`、継いだ大きさ（[`crate::SOURCE_MAX_JOINED`]。次の頁が
//!   上限いっぱいでも越えない時だけ読む）は `size`、続きを読む内に来た全体の期限は `time`。期限のほかの訳で続きが読めなければ 502
//!   （途中までの行を、切れた印の無いまま見せない）。データソースが自分で切った頁（`truncated`）で止め、その印と訳はそのまま伝える。
//!
//! 守り（castlist の翻訳と同じ考え方）:
//! - `GET` だけを送る。送る header は `Host`（設定 `HEXASCOPE_SOURCE_HOSTS` に書いた字。書かなければ聞く先の `<host>:<port>` のまま）と
//!   `Accept` だけで、browser から来た header は何も渡さない。移した先（3xx）へは、ついて行かない。接続は使い回さない。
//! - 読む全体（並んで待つ時間・つなぐ・答えを読み終えるまで）に期限（[`crate::SOURCE_BUDGET`]）を置く。期限は問いを受けた時から
//!   数え、並ぶ内に過ぎれば 503。1 頁目を読む内に過ぎれば 502 だが、並んで待った長さが読んだ長さより長ければ、期限を使ったのは
//!   並びなので 503（前の問いが期限まで順を握ると、同じころに並んだ後ろの問いは、自分の期限の間際に順を受け取る）。
//! - 外のデータソースを読むのは、データソースみなで 1 度に 1 つ（castlist の翻訳と同じ形の並びを、外のデータソースみなで 1 つ持つ。castlist の並びとは別。
//!   [`crate::SOURCE_MAX_WAITING`] を超えた問いは、すぐ 503）。読む順は、頁をみな読み終えるまで握る。読む内に memory に持つ
//!   外のデータソースの頁と、読んだ frame を、1 つの問いの分に抑えるため。継いだ答えは、送り先が本文を読み終えるまで握るが、
//!   限りの長さ（[`crate::SOURCE_DRAIN`]）を過ぎれば、本文を誤りで終えて頁を捨て、順を次へ回す（読まない送り先が、外のデータソースへの
//!   問いをみな止め続けない）。
//! - 頁 1 つの本文は、読みながら数え、上限（[`crate::SOURCE_MAX_BYTES`]）を越えれば切って 502。
//! - 200 でない答え（4xx は `errors.source.refused`、ほかは `errors.source.upstream`）・型が `application/json` でない答え・読めない frame・問いと合わない frame（データソースの名・`from`・`to`・問いに
//!   書いた `table`）は 502。訳は記録（stdout）に 1 行残し、答えにはデータソースの字（誤りの字・聞く先）を出さない。
use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode, header};
use axum::response::Response;
use hexascope_core::bridge::TABLES;
use hexascope_core::frame::{Frame, SourceTable, Text as Title, slug};
use http_body_util::{BodyExt, Empty, LengthLimitError, Limited};
use hyper_util::rt::TokioIo;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::time::Instant;

use serde::Deserialize;
use serde_json::value::RawValue;

use crate::config::{CASTLIST_SOURCE, Settings, Source};
use crate::errors::{Text, reply};
use crate::rows::{Params, Queue, Refusal, Turn, json, utc, window};
use crate::{Config, SOURCE_MAX_WAITING};

/// データソースの一覧の道の path。
pub(crate) const PATH: &str = "/api/sources";

/// `GET /api/sources` の答え: `{"sources": [{"name": …, "kind": "builtin" | "external"}, …]}`。castlist が先で、外のデータソースは
/// 設定に書いた順。castlist の項の `kind` は、組み込みの翻訳が答える時 `builtin`、名 `castlist` を外のデータソースに書いた時 `external`
/// （その時は、ほかの外のデータソースと同じく、表の一覧と題は読めた frame から）。聞く先の URL は出さない（画面はデータソースを直に読まないので要らず、中の host と port を外に見せない）。
/// 表の一覧 `tables`（`[{"name": …, "label": {"ja": …, "en": …}}, …]`。初めが既定の表）は、組み込みの castlist はいつも持つ。外のデータソースの表は
/// 設定に書かず、データソースが frame の手がかり `tables` で述べる: 一度読めた後は、最後に読めた frame が述べた表の一覧を持つ（述べない
/// データソースは、書かないまま）。外のデータソースは、一度読めた後は、その frame の題 `title`（`{"ja": …, "en": …}`。在る言語だけ）も持つ。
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
    // castlist が頭。外のデータソースに名 castlist が在れば、その項（kind は external）を頭に置き、組み込みの項は書かない。
    let castlist = |name: &str| name == CASTLIST_SOURCE;
    let builtin = (!sources.has(CASTLIST_SOURCE)).then(|| {
        serde_json::json!({
            "name": CASTLIST_SOURCE,
            "kind": "builtin",
            "tables": tables,
        })
    });
    let head = sources.list.iter().filter(|u| castlist(&u.source.name));
    let rest = sources.list.iter().filter(|u| !castlist(&u.source.name));
    let sources: Vec<_> = builtin
        .into_iter()
        .chain(head.chain(rest).map(|upstream| {
            let mut item = serde_json::json!({
                "name": upstream.source.name,
                "kind": "external",
            });
            if let Some(title) = upstream.title() {
                item["title"] = title;
            }
            if let Some(tables) = upstream.tables() {
                item["tables"] = tables;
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
                    max_rows: config.source_max_rows,
                    max_pages: config.source_max_pages,
                    max_joined: config.source_max_joined,
                    drain: config.source_drain,
                    title: Mutex::new(Title::default()),
                    tables: Mutex::new(Vec::new()),
                })
                .collect(),
            queue: Queue::new(SOURCE_MAX_WAITING),
        }
    }

    /// 名のデータソースが在るか。
    pub(crate) fn has(&self, name: &str) -> bool {
        self.list
            .iter()
            .any(|upstream| upstream.source.name == name)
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
    /// 頁を辿って継ぐ行・頁・本文の大きさの上限。
    max_rows: usize,
    max_pages: usize,
    max_joined: usize,
    /// 継いだ答えの本文を、送り先が読み終えるまで待つ長さ。
    drain: Duration,
    /// 最後に読めた frame の題（読めていなければ空）。
    title: Mutex<Title>,
    /// 最後に読めた、表の一覧を述べた frame の表の一覧（手がかりの `tables`。読めていない・述べていなければ空）。
    tables: Mutex<Vec<SourceTable>>,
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
    /// 引数を確かめ、読む順を待ってデータソースを読み（`next` があれば頁を辿る）、確かめた frame を返す。断る時は、その答え
    /// （400・502・503）。
    async fn relay(&self, queue: &Queue, params: &Params) -> Response {
        // 期限は、問いを受けた時から数える（並んで待つ時間も、どの頁も、この内）。
        let started = Instant::now();
        let deadline = started + self.budget;
        let (from, to) = match window(params) {
            Ok(window) => window,
            Err(refused) => return *refused,
        };
        let table = params.table.as_deref();
        if table.is_some_and(|table| !slug(table)) {
            return reply(
                StatusCode::BAD_REQUEST,
                "ValidationException",
                &Text::new("errors.source.table"),
            );
        }
        // 読む順は、頁をみな読み、確かめ終えるまで握る（読む内の頁と frame を、同時に 2 つの問いの分は持たない）。
        // 継いだ答えは、本文を流し終えるまで（長くても [`SOURCE_DRAIN`](crate::SOURCE_DRAIN)）握る（下）。
        let turn = match queue.enter(deadline).await {
            Ok(turn) => turn,
            Err(Refusal::Busy) => return self.unavailable("errors.source.busy"),
            Err(Refusal::Waited) => return self.unavailable("errors.source.waited"),
        };
        let entered = Instant::now();
        // 読めた頁の本文。
        let mut pages: Vec<Bytes> = Vec::new();
        // 1 頁目の表の名と、本文に書かれたままの列の記述（続きの頁を読む時に、初めて切り出す）。
        let mut first_table: Option<String> = None;
        let mut first_fields: Option<serde_json::Value> = None;
        let (mut rows, mut bytes) = (0, 0);
        // 次に聞く頁の印。止めた時は、最後に読めた頁の `next`（そのまま返す）。
        let mut next = params.next.clone();
        let end = loop {
            let target = self.target(from, to, table, next.as_deref());
            let body = match tokio::time::timeout_at(deadline, self.fetch(&target)).await {
                Ok(Ok(body)) => body,
                Ok(Err(fault)) => return self.failed(&fault),
                // 1 頁も読めずに期限が来た。並んで待った長さが読んだ長さより長ければ、期限を使ったのは並びなので 503
                // （前の問いが期限まで順を握ると、後ろの問いは自分の期限の間際に順を受け取る）。さもなくば、データソースが遅いので 502。
                Err(_) if pages.is_empty() => {
                    let waited = entered.saturating_duration_since(started);
                    let read = deadline.saturating_duration_since(entered);
                    return if waited > read {
                        // 答えは 503 でも、データソースに聞き始めて間に合わなかったことは記録に残す（並んだだけの問いと見分ける）。
                        tracing::warn!(
                            source = self.source.name,
                            api = self.source.url(),
                            waited = ?waited,
                            read = ?read,
                            "データソースに聞けない（期限の多くを並びで使った）"
                        );
                        self.unavailable("errors.source.waited")
                    } else {
                        self.failed(&Fault::Slow)
                    };
                }
                Err(_) => break End::Cut("time"),
            };
            let frame = match self.checked(&body, from, to, table) {
                Ok(frame) => frame,
                Err(refused) => return *refused,
            };
            if let Some(first) = pages.first() {
                // 問いに `table` が無い時も、続きの頁は 1 頁目と同じ表でなければならない。
                if frame.table != first_table {
                    return self.mismatch(&format!(
                        "続きの頁の table が {:?}（1 頁目は {first_table:?}）",
                        frame.table
                    ));
                }
                // 列は、読んだ後の物（知らない型の列を捨てた後）でなく、本文に書かれたままの記述で比べる。継ぐのは本文の
                // 値の並びの位置なので、続きの頁だけが列を足すと、値がずれる。
                if first_fields.is_none() {
                    first_fields = fields_of(first);
                }
                if first_fields.is_none() || fields_of(&body) != first_fields {
                    return self.unreadable("続きの頁の列の記述が 1 頁目と違う");
                }
            } else {
                if !frame.source.title.is_empty() {
                    *self.title.lock().unwrap_or_else(|e| e.into_inner()) = frame.source.title;
                }
                if !frame.hints.tables.is_empty() {
                    *self.tables.lock().unwrap_or_else(|e| e.into_inner()) = frame.hints.tables;
                }
                first_table = frame.table;
            }
            rows += frame.columns.first().map_or(0, |column| column.len());
            bytes += body.len();
            next = frame.next;
            pages.push(body);
            if frame.truncated {
                break End::Source(frame.truncated_by);
            }
            if next.is_none() {
                break End::Whole;
            }
            if rows >= self.max_rows || pages.len() >= self.max_pages {
                break End::Cut("pages");
            }
            // 次の頁が上限いっぱいでも越えない時だけ、続きを読む（読んだ頁は捨てない）。
            if bytes + self.max_bytes > self.max_joined {
                break End::Cut("size");
            }
        };
        if pages.len() > 1 || matches!(end, End::Cut(_)) {
            tracing::info!(
                source = self.source.name,
                pages = pages.len(),
                rows,
                bytes,
                end = ?end,
                "データソースの頁を辿った"
            );
        }
        match (pages.len(), &end) {
            // 1 頁だけで、hexascope が切っていない答えは、本文をそのまま返す。
            (1, End::Whole | End::Source(_)) => json(pages.remove(0)),
            // 継いだ答え（[`SOURCE_MAX_JOINED`](crate::SOURCE_MAX_JOINED) まで）は、読む順を本文に持たせ、流し終える（か、
            // 送り先が切る・限りの長さが過ぎる）まで握る。遅い送り先がいくつ並んでも、server が持つ継いだ答えは 1 つ分。
            _ => match joined(&pages, next.as_deref(), &end, turn, self.drain) {
                Some(body) => json(body),
                None => self.unreadable("頁の欄・列の値を切り出せない"),
            },
        }
    }

    /// 頁 1 つの本文を frame として読み、問いと合うかを確かめる。断る時は、その答え（502。大きいので箱に入れる）。
    fn checked(
        &self,
        body: &[u8],
        from: OffsetDateTime,
        to: OffsetDateTime,
        table: Option<&str>,
    ) -> Result<Frame, Box<Response>> {
        let frame = std::str::from_utf8(body)
            .map_err(|e| e.to_string())
            .and_then(|text| Frame::parse(text).map_err(|e| e.to_string()))
            .map_err(|error| Box::new(self.unreadable(&error)))?;
        if let Some(error) = self.differs(&frame, from, to, table) {
            return Err(Box::new(self.mismatch(&error)));
        }
        Ok(frame)
    }

    /// 問い（か 1 頁目）と合わない答え: 記録に 1 行残し、決まった字の 502 を返す。
    fn mismatch(&self, error: &str) -> Response {
        tracing::warn!(
            source = self.source.name,
            api = self.source.url(),
            error,
            "データソースの答えが問いと合わない"
        );
        bad_gateway(&Text::new("errors.source.mismatch"))
    }

    /// frame として読めない答え: 記録に 1 行残し、決まった字の 502 を返す。
    fn unreadable(&self, error: &str) -> Response {
        tracing::warn!(
            source = self.source.name,
            api = self.source.url(),
            error,
            "データソースの答えを frame として読めない"
        );
        bad_gateway(&Text::new("errors.source.invalid"))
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

    /// 最後に読めた frame が述べた表の一覧（castlist の項の `tables` と同じ形）。述べた frame をまだ読めていなければ `None`。
    fn tables(&self) -> Option<serde_json::Value> {
        let tables = self.tables.lock().unwrap_or_else(|e| e.into_inner());
        if tables.is_empty() {
            return None;
        }
        Some(tables.iter().map(SourceTable::json).collect())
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
    fn target(
        &self,
        from: OffsetDateTime,
        to: OffsetDateTime,
        table: Option<&str>,
        next: Option<&str>,
    ) -> String {
        let mut query = vec![("from", utc(from)), ("to", utc(to))];
        query.extend(table.map(|table| ("table", table.to_owned())));
        query.extend(next.map(|next| ("next", next.to_owned())));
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

/// 頁を辿り終えた訳。
#[derive(Debug)]
enum End {
    /// 終わりの頁まで読んだ。
    Whole,
    /// データソースが自分で切った頁で止めた（その頁の `truncatedBy`）。
    Source(Option<String>),
    /// hexascope の上限で止めた（`truncatedBy` に書く字）。
    Cut(&'static str),
}

/// JSON の空白。
const BLANK: [char; 4] = [' ', '\t', '\n', '\r'];

/// 頁の本文に書かれたままの列の記述（`fields`。値の並びは読み捨てる）。切り出せなければ `None`（`fields` を 2 度書いた本文など）。
fn fields_of(body: &[u8]) -> Option<serde_json::Value> {
    #[derive(Deserialize)]
    struct Listed {
        fields: serde_json::Value,
    }
    serde_json::from_slice::<Listed>(body)
        .ok()
        .map(|listed| listed.fields)
}

/// 頁の本文から、列ごとの値の並びの中身の字（外の `[` `]` を除いた所。行が無ければ空）を切り出す（写さず、本文を指す）。
/// [`Frame::parse`] が通った、継ぐ頁の本文に使う。切り出せなければ `None`（`values` を 2 度書いた本文など）。
fn columns(body: &Bytes) -> Option<Vec<Bytes>> {
    #[derive(Deserialize)]
    struct Values<'a> {
        #[serde(borrow)]
        values: Vec<&'a RawValue>,
    }
    let text = std::str::from_utf8(body).ok()?;
    let page: Values<'_> = serde_json::from_str(text).ok()?;
    page.values
        .iter()
        .map(|column| {
            let inner = column
                .get()
                .strip_prefix('[')?
                .strip_suffix(']')?
                .trim_matches(BLANK);
            Some(body.slice_ref(inner.as_bytes()))
        })
        .collect()
}

/// 1 頁目の欄（書かれた順の、名と値の字）。
struct Members<'a>(Vec<(String, &'a RawValue)>);

impl<'de: 'a, 'a> Deserialize<'de> for Members<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = Members<'de>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("frame の object")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut members = Vec::new();
                while let Some(member) = map.next_entry::<String, &'de RawValue>()? {
                    members.push(member);
                }
                Ok(Members(members))
            }
        }
        deserializer.deserialize_map(Visitor)
    }
}

/// 頁を継いだ frame の本文: 1 頁目の欄（`values`・`next`・`truncated`・`truncatedBy` のほか）をそのまま書き、`values` は列ごとに
/// 頁の中身の字を順に流す（字を写さない）。`next` は止めた所の頁の印、切れた印は止めた訳から書く。`turn`（読む順）は、本文が
/// 持つ（`drain` まで）。
fn joined(
    pages: &[Bytes],
    next: Option<&str>,
    end: &End,
    turn: Turn,
    drain: Duration,
) -> Option<Body> {
    const COMMA: Bytes = Bytes::from_static(b",");
    let first = std::str::from_utf8(pages.first()?).ok()?;
    let pages: Vec<Vec<Bytes>> = pages.iter().map(columns).collect::<Option<_>>()?;
    let Members(members) = serde_json::from_str(first).ok()?;
    let text = |text: &str| serde_json::Value::from(text).to_string();
    let mut head = String::from("{");
    for (name, value) in &members {
        if !matches!(
            name.as_str(),
            "values" | "next" | "truncated" | "truncatedBy"
        ) {
            head.push_str(&text(name));
            head.push(':');
            head.push_str(value.get());
            head.push(',');
        }
    }
    head.push_str("\"values\":[");
    let mut chunks = VecDeque::from([Bytes::from(head)]);
    for column in 0..pages[0].len() {
        chunks.push_back(Bytes::from_static(if column == 0 { b"[" } else { b",[" }));
        let mut filled = false;
        for inner in pages.iter().filter_map(|page| page.get(column)) {
            if inner.is_empty() {
                continue;
            }
            if filled {
                chunks.push_back(COMMA);
            }
            chunks.push_back(inner.clone());
            filled = true;
        }
        chunks.push_back(Bytes::from_static(b"]"));
    }
    let mut tail = String::from("]");
    if let Some(next) = next {
        tail.push_str(",\"next\":");
        tail.push_str(&text(next));
    }
    let by = match end {
        End::Whole => None,
        End::Source(by) => Some(by.as_deref()),
        End::Cut(by) => Some(Some(*by)),
    };
    if let Some(by) = by {
        tail.push_str(",\"truncated\":true");
        if let Some(by) = by {
            tail.push_str(",\"truncatedBy\":");
            tail.push_str(&text(by));
        }
    }
    tail.push('}');
    chunks.push_back(Bytes::from(tail));
    Some(Body::new(Chunks::new(chunks, turn, drain)))
}

/// 継いだ本文が持つ物: まだ流していない切れ端と、読む順。
struct Held {
    chunks: VecDeque<Bytes>,
    _turn: Turn,
}

/// 切れ端を順に流す本文。読む順を持ち、流し終えて捨てられる（か、送り先が切って捨てられる）時に、次の問いへ回す。
/// 限りの長さ（`drain`）の内に流し終えなければ、見張りが切れ端と読む順を捨て、本文は誤りで終わる（送り先が読まずに
/// 止まっていても、memory と順が空く）。
struct Chunks {
    held: Arc<Mutex<Option<Held>>>,
    /// みな流した。
    done: bool,
    /// 限りの長さを見張る task。
    watch: tokio::task::JoinHandle<()>,
}

/// 持っている物を取り上げる（もう無ければ `None`）。
fn take(held: &Mutex<Option<Held>>) -> Option<Held> {
    held.lock().unwrap_or_else(|e| e.into_inner()).take()
}

impl Chunks {
    fn new(chunks: VecDeque<Bytes>, turn: Turn, drain: Duration) -> Self {
        let held = Arc::new(Mutex::new(Some(Held {
            chunks,
            _turn: turn,
        })));
        let watch = tokio::spawn({
            let held = Arc::clone(&held);
            async move {
                tokio::time::sleep(drain).await;
                drop(take(&held));
            }
        });
        Self {
            held,
            done: false,
            watch,
        }
    }
}

impl Drop for Chunks {
    fn drop(&mut self) {
        self.watch.abort();
        drop(take(&self.held));
    }
}

impl http_body::Body for Chunks {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        if self.done {
            return Poll::Ready(None);
        }
        let next = match self.held.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            Some(held) => held.chunks.pop_front(),
            // 見張りが捨てた: 切れた答えを、終わりまで届いた物に見せない。
            None => {
                return Poll::Ready(Some(Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "送り先が、限りの長さの内に本文を読み終えなかった",
                ))));
            }
        };
        self.done = next.is_none();
        Poll::Ready(next.map(|chunk| Ok(http_body::Frame::data(chunk))))
    }

    fn is_end_stream(&self) -> bool {
        self.done
    }

    fn size_hint(&self) -> http_body::SizeHint {
        match self.held.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            Some(held) => http_body::SizeHint::with_exact(
                held.chunks.iter().map(|chunk| chunk.len() as u64).sum(),
            ),
            None => http_body::SizeHint::default(),
        }
    }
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
