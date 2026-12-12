//! 外のデータソース（設定 `HEXASCOPE_SOURCES`）: データソースの一覧の道 `GET /api/sources` と、`GET /api/frame?source=<名>` の中継。
//! 偽のデータソース（frame をそのまま返す server）を process の中に立て、hexascope の Router を直に呼び、答えと、偽のデータソースが受けた要求
//! （`fake.seen()`）の両方を見る。castlist の翻訳（`source` が無い・`castlist`）の中身は `frame.rs` で見る。
//! 設定に名 `castlist` を書いた時（castlist も外の道で読む）は、ここで見る。
mod common;

use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get as route;
use common::castlist::{Ledger, row_at, usage_routes};
use common::{Fake, get, json, nowhere, refused, send, with_host};
use hexascope::Config;
use hexascope::config::Settings;
use hexascope_core::frame::Frame;
use serde_json::{Value, json};

/// いちばん小さい frame（本の「データソースを作る」の例）。改行と字下げも、そのまま画面に返るかを見る。
const MINIMAL: &str = include_str!("../../../docs/src/protocol/example-minimal.json");

/// 偽のデータソースの道。
const PATH: &str = "/frames/ci";

/// 偽のデータソースの名（[`MINIMAL`] の `source.name` と同じ）。
const NAME: &str = "ci-runs";

const DAY: (&str, &str) = ("2026-12-01T00:00:00Z", "2026-12-08T00:00:00Z");

/// `/api/frame` に、データソースの名を付けて聞く path。
fn frame(source: &str) -> String {
    format!("/api/frame?source={source}&from={}&to={}", DAY.0, DAY.1)
}

/// 環境変数の代わりの名と値から設定を読み、Router を組む（castlist に聞く先は、書くだけで、つながない所）。
fn app(sources: &str, config: Config) -> Router {
    app_on("http://127.0.0.1:9", sources, config)
}

fn app_on(castlist: &str, sources: &str, config: Config) -> Router {
    let settings = Settings::read(|name| match name {
        "HEXASCOPE_CASTLIST_URL" => Some(castlist.to_owned()),
        "HEXASCOPE_SOURCES" => Some(sources.to_owned()),
        _ => None,
    })
    .unwrap();
    hexascope::app_with(&settings, config)
}

/// この答えを返す偽のデータソース（道は [`PATH`]）。
async fn source(reply: fn() -> Response) -> Fake {
    Fake::start(Router::new().route(PATH, route(move || async move { reply() }))).await
}

/// 偽のデータソースを 1 つ、名 [`NAME`]（frame の `source.name` と同じ）で書いた設定。
fn ci(fake: &Fake) -> String {
    format!("{NAME}={}{PATH}", fake.url())
}

fn minimal() -> Response {
    json(StatusCode::OK, MINIMAL)
}

/// 502 `BadGateway` の形。`code` を確かめ、`message` を返す。
fn bad_gateway(
    status: StatusCode,
    headers: &axum::http::HeaderMap,
    body: &str,
    code: &str,
) -> String {
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{code}: {body}");
    let (message, got) = refused(headers, body, "BadGateway");
    assert_eq!(got, code, "{body}");
    message
}

/// データソースの一覧の castlist の項: 表の一覧 `tables`（使用量が既定の表、出来事が 2 つ目、仕事が 3 つ目）を持つ。
fn castlist() -> Value {
    json!({
        "name": "castlist",
        "kind": "builtin",
        "tables": [
            {"name": "usage", "label": {"ja": "使用量", "en": "Usage"}},
            {"name": "events", "label": {"ja": "出来事", "en": "Events"}},
            {"name": "work", "label": {"ja": "仕事", "en": "Work"}},
        ],
    })
}

#[tokio::test]
async fn データソースの一覧は_castlist_と設定のデータソースを_名と種類で返し_聞く先の_url_は出さない()
 {
    let (status, headers, body) = send(
        &app(
            "ci-runs=http://127.0.0.1:18900/frames/ci,b2=http://source.box:8080",
            Config::default(),
        ),
        get("/api/sources"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
    let got: Value = serde_json::from_str(&body).unwrap();
    // castlist が先で、外のデータソースは書いた順。読む前に表の一覧（初めが既定の表）を持つのは castlist だけ。
    assert_eq!(
        got,
        json!({"sources": [
            castlist(),
            {"name": "ci-runs", "kind": "external"},
            {"name": "b2", "kind": "external"},
        ]})
    );
    // 聞く先（host・port・path）は、画面に出さない。
    for word in ["18900", "frames", "source.box", "http"] {
        assert!(!body.contains(word), "{word}: {body}");
    }

    // 設定が無ければ、castlist だけ。
    let (status, _, body) = send(&common::app(), get("/api/sources")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let got: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(got, json!({"sources": [castlist()]}));

    // 守りの層を通る: 外の Host は 403、書く method は 405。
    let (status, _, _) = send(
        &common::app(),
        with_host("GET", "/api/sources", "evil.example"),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = send(
        &common::app(),
        with_host("POST", "/api/sources", "127.0.0.1:8804"),
    )
    .await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn 一覧は_読めた_frame_の題を_データソースごとに覚えて返し_読めなかった答えでは替えない() {
    let fake = source(minimal).await;
    let app = app(
        &format!("{},b2=http://127.0.0.1:9", ci(&fake)),
        Config::default(),
    );
    let list = || async {
        let (status, _, body) = send(&app, get("/api/sources")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_str::<Value>(&body).unwrap()
    };
    // まだ読んでいなければ、題は無い。
    assert_eq!(
        list().await,
        json!({"sources": [
            castlist(),
            {"name": NAME, "kind": "external"},
            {"name": "b2", "kind": "external"},
        ]})
    );
    let (status, _, body) = send(&app, get(&frame(NAME))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // 読めた後は、その frame の題（在る言語だけ）。読んでいない b2 は題が無いまま。
    let titled = json!({"sources": [
        castlist(),
        {"name": NAME, "kind": "external", "title": {"ja": "CI の回", "en": "CI runs"}},
        {"name": "b2", "kind": "external"},
    ]});
    assert_eq!(list().await, titled);
    // 問いと合わない frame（期間が違う）では、覚えた題を替えない。
    let (status, _, _) = send(
        &app,
        get(&format!(
            "/api/frame?source={NAME}&from=2026-12-02T00:00:00Z&to=2026-12-08T00:00:00Z"
        )),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(list().await, titled);
}

/// 手がかりの `tables` で表の一覧（回が既定の表、見せる名の無い job が 2 つ目）を述べる frame。
fn tabled() -> Response {
    let mut frame: Value = serde_json::from_str(MINIMAL).unwrap();
    frame["hints"] = json!({"tables": [
        {"name": "runs", "label": {"ja": "回", "en": "Runs"}},
        {"name": "jobs"},
    ]});
    json(StatusCode::OK, &frame.to_string())
}

#[tokio::test]
async fn 一覧は_読めた_frame_が述べる表の一覧を_データソースごとに覚えて返し_読めなかった答えでは替えない()
 {
    let fake = source(tabled).await;
    let app = app(
        &format!("{},b2=http://127.0.0.1:9", ci(&fake)),
        Config::default(),
    );
    let list = || async {
        let (status, _, body) = send(&app, get("/api/sources")).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_str::<Value>(&body).unwrap()
    };
    // まだ読んでいなければ、表の一覧は無い（hexascope の設定には書かない）。
    assert_eq!(
        list().await,
        json!({"sources": [
            castlist(),
            {"name": NAME, "kind": "external"},
            {"name": "b2", "kind": "external"},
        ]})
    );
    let (status, _, body) = send(&app, get(&frame(NAME))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // 読めた後は、その frame が述べた表の一覧（castlist の項と同じ形。見せる名は在る物だけ）。読んでいない b2 は無いまま。
    let told = json!({"sources": [
        castlist(),
        {
            "name": NAME,
            "kind": "external",
            "title": {"ja": "CI の回", "en": "CI runs"},
            "tables": [
                {"name": "runs", "label": {"ja": "回", "en": "Runs"}},
                {"name": "jobs"},
            ],
        },
        {"name": "b2", "kind": "external"},
    ]});
    assert_eq!(list().await, told);
    // 問いと合わない frame（期間が違う）では、覚えた表の一覧を替えない。
    let (status, _, _) = send(
        &app,
        get(&format!(
            "/api/frame?source={NAME}&from=2026-12-02T00:00:00Z&to=2026-12-08T00:00:00Z"
        )),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(list().await, told);
}

#[tokio::test]
async fn 表の一覧を述べない_frame_のデータソースは_一覧に_tables_を書かない() {
    let fake = source(minimal).await;
    let app = app(&ci(&fake), Config::default());
    let (status, _, body) = send(&app, get(&frame(NAME))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, _, body) = send(&app, get("/api/sources")).await;
    let got: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(got["sources"][1].get("tables"), None, "{body}");
}

#[tokio::test]
async fn 一覧は_前の名の設定があれば_前の名から今の名への_aliases_を返す() {
    let settings = Settings::read(|name| match name {
        "HEXASCOPE_CASTLIST_URL" => Some("http://127.0.0.1:9".to_owned()),
        "HEXASCOPE_SOURCES" => Some("request-intervals=http://127.0.0.1:9/x".to_owned()),
        "HEXASCOPE_SOURCE_ALIASES" => Some("castlist-cache=request-intervals".to_owned()),
        _ => None,
    })
    .unwrap();
    let (status, _, body) = send(
        &hexascope::app_with(&settings, Config::default()),
        get("/api/sources"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        json!({
            "sources": [castlist(), {"name": "request-intervals", "kind": "external"}],
            "aliases": {"castlist-cache": "request-intervals"},
        })
    );
    // 前の名は一覧の道の字だけで、中継は今の名だけを受ける（前の名を読み替えるのは画面）。
    let (status, _, body) = send(
        &hexascope::app_with(&settings, Config::default()),
        get(&frame("castlist-cache")),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

/// 問いの `from`・`to`（と `table`）を書き込んだ [`MINIMAL`] を返す偽のデータソース。返した本文を残す。
async fn echo() -> (Fake, Arc<std::sync::Mutex<Vec<String>>>) {
    let sent: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
    let record = sent.clone();
    let routes = Router::new().route(
        PATH,
        route(
            move |axum::extract::Query(query): axum::extract::Query<
                std::collections::HashMap<String, String>,
            >| {
                let mut body = MINIMAL
                    .replace("2026-12-01T00:00:00.000Z", &query["from"])
                    .replace("2026-12-08T00:00:00.000Z", &query["to"]);
                if let Some(table) = query.get("table") {
                    body = body.replacen(
                        "\"protocol\": \"hexascope/1\",",
                        &format!("\"protocol\": \"hexascope/1\",\n  \"table\": \"{table}\","),
                        1,
                    );
                }
                record.lock().unwrap().push(body.clone());
                async move { json(StatusCode::OK, &body) }
            },
        ),
    );
    (Fake::start(routes).await, sent)
}

#[tokio::test]
async fn データソースの中継は_from_to_table_next_を付けて_get_し_返った本文をそのまま返す() {
    let (fake, sent) = echo().await;
    let app = app(&ci(&fake), Config::default());
    // 時刻は UTC のミリ秒にそろえて送る。頁の印は、URL にそのまま書けない字も、もらった字のまま送る。
    let path = "/api/frame?source=ci-runs&from=2026-12-01T09:00:00.1234%2B09:00&to=2026-12-08T00:00:00Z\
                &table=runs-2&next=a%20b%2B%2F%3D%26c";
    let (status, headers, body) = send(&app, get(path)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // 本文は、データソースが返した字のまま（並べ直しも、詰めも、足しもしない）。
    assert_eq!(body, sent.lock().unwrap()[0]);
    assert!(body.contains("\n  \"table\": \"runs-2\","), "{body}");
    Frame::parse(&body).unwrap();
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
    assert_eq!(headers.get(header::CONTENT_SECURITY_POLICY), None);

    let seen = fake.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "GET");
    assert_eq!(seen[0].path(), PATH);
    let query = seen[0].query();
    assert_eq!(query["from"], "2026-12-01T00:00:00.123Z");
    assert_eq!(query["to"], "2026-12-08T00:00:00Z");
    assert_eq!(query["table"], "runs-2");
    assert_eq!(query["next"], "a b+/=&c");
    assert_eq!(query.len(), 4, "{query:?}");

    // table と next は、書かなければ送らない。
    let (status, _, body) = send(&app, get(&frame(NAME))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let query = fake.seen()[1].query();
    assert_eq!(query.len(), 2, "{query:?}");
    assert_eq!(query["from"], DAY.0);
    assert_eq!(query["to"], DAY.1);

    // 覚えない: 聞かれるたびにデータソースを読む。
    let (status, _, _) = send(&app, get(&frame(NAME))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fake.seen().len(), 3);
}

#[tokio::test]
async fn データソースの答えの名_期間_表が問いと合わなければ_502_期間は字でなく時刻で比べる() {
    type Reply = fn() -> Response;
    // 問いは DAY（2026-12-01T00:00:00Z から 2026-12-08T00:00:00Z）で、table=runs を付ける。
    let ask = format!("{}&table=runs", frame(NAME));
    let wrong: [(&str, Reply); 5] = [
        ("名が違う", || {
            json(
                StatusCode::OK,
                &MINIMAL
                    .replace("\"name\": \"ci-runs\"", "\"name\": \"other\"")
                    .replacen(
                        "\"protocol\": \"hexascope/1\",",
                        "\"protocol\": \"hexascope/1\",\n  \"table\": \"runs\",",
                        1,
                    ),
            )
        }),
        ("from が違う", || {
            json(
                StatusCode::OK,
                &MINIMAL
                    .replace("2026-12-01T00:00:00.000Z", "2026-12-01T00:00:00.001Z")
                    .replacen(
                        "\"protocol\": \"hexascope/1\",",
                        "\"protocol\": \"hexascope/1\",\n  \"table\": \"runs\",",
                        1,
                    ),
            )
        }),
        ("to が違う", || {
            json(
                StatusCode::OK,
                &MINIMAL
                    .replace("2026-12-08T00:00:00.000Z", "2026-12-07T00:00:00Z")
                    .replacen(
                        "\"protocol\": \"hexascope/1\",",
                        "\"protocol\": \"hexascope/1\",\n  \"table\": \"runs\",",
                        1,
                    ),
            )
        }),
        // table を問いに書いたのに、frame が名乗らない。
        ("table が無い", minimal),
        ("table が違う", || {
            json(
                StatusCode::OK,
                &MINIMAL.replacen(
                    "\"protocol\": \"hexascope/1\",",
                    "\"protocol\": \"hexascope/1\",\n  \"table\": \"other\",",
                    1,
                ),
            )
        }),
    ];
    for (what, reply) in wrong {
        let fake = source(reply).await;
        let (status, headers, body) = send(&app(&ci(&fake), Config::default()), get(&ask)).await;
        let message = bad_gateway(status, &headers, &body, "errors.source.mismatch");
        assert_eq!(
            message, "データソースの答えが問いと合わない（データソースの名・期間・表のどれか）",
            "{what}"
        );
        assert_eq!(fake.seen().len(), 1, "{what}");
    }

    // 時刻の字が違っても、同じ時刻なら受ける（帯の違う字・ミリ秒を書かない字）。table も合う。
    let fake = source(|| {
        json(
            StatusCode::OK,
            &MINIMAL
                .replace("2026-12-01T00:00:00.000Z", "2026-12-01T09:00:00+09:00")
                .replace("2026-12-08T00:00:00.000Z", "2026-12-08T00:00:00Z")
                .replacen(
                    "\"protocol\": \"hexascope/1\",",
                    "\"protocol\": \"hexascope/1\",\n  \"table\": \"runs\",",
                    1,
                ),
        )
    })
    .await;
    let (status, _, body) = send(&app(&ci(&fake), Config::default()), get(&ask)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body.contains("\"2026-12-01T09:00:00+09:00\""), "{body}");
    // table を問いに書かなければ、frame の table は問わない。
    let fake = source(|| {
        json(
            StatusCode::OK,
            &MINIMAL.replacen(
                "\"protocol\": \"hexascope/1\",",
                "\"protocol\": \"hexascope/1\",\n  \"table\": \"other\",",
                1,
            ),
        )
    })
    .await;
    let (status, _, body) = send(&app(&ci(&fake), Config::default()), get(&frame(NAME))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn データソースの答えの型が_application_json_でなければ_502() {
    type Reply = fn() -> Response;
    let wrong: [(&str, Reply); 4] = [
        ("text/html", || {
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/html")],
                MINIMAL,
            )
                .into_response()
        }),
        ("text/plain", || {
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
                MINIMAL,
            )
                .into_response()
        }),
        ("application/jsonp", || {
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/jsonp")],
                MINIMAL,
            )
                .into_response()
        }),
        ("型が無い", || {
            let mut response = (StatusCode::OK, MINIMAL).into_response();
            response.headers_mut().remove(header::CONTENT_TYPE);
            response
        }),
    ];
    for (what, reply) in wrong {
        let fake = source(reply).await;
        let (status, headers, body) =
            send(&app(&ci(&fake), Config::default()), get(&frame(NAME))).await;
        let message = bad_gateway(status, &headers, &body, "errors.source.type");
        assert_eq!(
            message, "データソースの答えの型が application/json でない",
            "{what}"
        );
    }
    // 引数（charset など）と、大文字の字は受ける。
    let fine: [(&str, Reply); 2] = [
        ("charset", || {
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
                MINIMAL,
            )
                .into_response()
        }),
        ("大文字", || {
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "Application/JSON")],
                MINIMAL,
            )
                .into_response()
        }),
    ];
    for (what, reply) in fine {
        let fake = source(reply).await;
        let (status, _, body) = send(&app(&ci(&fake), Config::default()), get(&frame(NAME))).await;
        assert_eq!(status, StatusCode::OK, "{what}: {body}");
        assert_eq!(body, MINIMAL, "{what}");
    }
}

#[tokio::test]
async fn データソースには_host_を聞く先の_host_のまま送り_browser_から来た_header_は渡さない() {
    let fake = source(minimal).await;
    // localhost で書いたデータソースには、Host: localhost:<port> で送る（castlist の翻訳のように 127.0.0.1 に替えない）。
    let app = app(
        &format!("{NAME}=http://localhost:{}{PATH}", fake.addr.port()),
        Config::default(),
    );
    let request = Request::get(frame(NAME))
        .header(header::HOST, "127.0.0.1:8804")
        .header(header::ORIGIN, "http://127.0.0.1:8804")
        .header(header::COOKIE, "a=b")
        .header(header::REFERER, "http://127.0.0.1:8804/")
        .body(Body::empty())
        .unwrap();
    let (status, _, body) = send(&app, request).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let seen = fake.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].header("host"),
        Some(format!("localhost:{}", fake.addr.port()).as_str())
    );
    for name in ["origin", "cookie", "referer"] {
        assert_eq!(seen[0].header(name), None, "{name}");
    }

    // 127.0.0.1 で書いたデータソースには、port 付きの Host: 127.0.0.1:<port>。
    let app = self::app(&ci(&fake), Config::default());
    let (status, _, _) = send(&app, get(&frame(NAME))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        fake.seen()[1].header("host"),
        Some(fake.addr.to_string().as_str())
    );
}

#[tokio::test]
async fn 送る_host_を書いたデータソースには_その字で送り_つなぐ先は聞く先のまま() {
    let fake = source(minimal).await;
    // castlist の写しの frame の口のように、Host で名を確かめる先には、受ける字（127.0.0.1）を書く。
    let settings = Settings::read(|name| match name {
        "HEXASCOPE_CASTLIST_URL" => Some("http://127.0.0.1:9".to_owned()),
        "HEXASCOPE_SOURCES" => Some(format!(
            "{NAME}=http://localhost:{}{PATH}",
            fake.addr.port()
        )),
        "HEXASCOPE_SOURCE_HOSTS" => Some(format!("{NAME}=127.0.0.1")),
        _ => None,
    })
    .unwrap();
    let app = hexascope::app_with(&settings, Config::default());
    let (status, _, body) = send(&app, get(&frame(NAME))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, MINIMAL);
    let seen = fake.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].header("host"), Some("127.0.0.1"));
    assert_eq!(seen[0].header("accept"), Some("application/json"));
}

#[tokio::test]
async fn source_が無いか_castlist_なら_今の_castlist_の翻訳と同じで_外のデータソースには聞かない() {
    let castlist =
        Fake::start(usage_routes(Ledger::new(vec![row_at("u-1", "2026-12-02T00:00:00Z")])).0).await;
    let fake = source(minimal).await;
    let app = app_on(&castlist.url(), &ci(&fake), Config::default());
    let plain = format!("/api/frame?from={}&to={}", DAY.0, DAY.1);
    let (status, _, without) = send(&app, get(&plain)).await;
    assert_eq!(status, StatusCode::OK, "{without}");
    let (status, _, named) = send(&app, get(&frame("castlist"))).await;
    assert_eq!(status, StatusCode::OK, "{named}");
    let parse = |body: &str| -> Value {
        let mut value: Value = serde_json::from_str(body).unwrap();
        // 答えた時刻（偽の castlist が問いごとに替える）のほかは同じ。
        value.as_object_mut().unwrap().remove("asOf");
        value
    };
    assert_eq!(parse(&without), parse(&named));
    let got = Frame::parse(&named).unwrap();
    assert_eq!(got.source.name, "castlist");
    assert_eq!(got.rows(), 1);
    assert_eq!(castlist.seen().len(), 2);
    assert_eq!(fake.seen().len(), 0);
}

/// 名 `castlist` の frame を返す偽のデータソース（[`MINIMAL`] の `source.name` だけを替えた物）。
fn as_castlist() -> Response {
    json(StatusCode::OK, &MINIMAL.replace(NAME, "castlist"))
}

#[tokio::test]
async fn 設定に_castlist_を書けば_source_が無い問いも_castlist_の問いも_外の道で読み_組み込みには聞かない()
 {
    let castlist =
        Fake::start(usage_routes(Ledger::new(vec![row_at("u-1", "2026-12-02T00:00:00Z")])).0).await;
    let fake = source(as_castlist).await;
    let sources = format!("castlist={}{PATH}", fake.url());
    let app = app_on(&castlist.url(), &sources, Config::default());
    let plain = format!("/api/frame?from={}&to={}", DAY.0, DAY.1);
    for path in [plain, frame("castlist")] {
        let (status, _, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::OK, "{path}: {body}");
        // 外のデータソースの答えを、そのまま返す（組み込みの翻訳の frame ではない）。
        assert_eq!(body, MINIMAL.replace(NAME, "castlist"), "{path}");
    }
    assert_eq!(castlist.seen().len(), 0);
    let seen = fake.seen();
    assert_eq!(seen.len(), 2);
    for seen in &seen {
        assert_eq!(seen.path(), PATH);
        // データソースに渡すのは窓（と table・next）だけ。source は渡さない。
        assert_eq!(seen.query().get("source"), None);
    }

    // 表の名も、外のデータソースに渡す（組み込みの表の一覧で断らない）。
    let path = format!("{}&table=nightly", frame("castlist"));
    let _ = send(&app, get(&path)).await;
    let seen = fake.seen();
    assert_eq!(seen.len(), 3);
    assert_eq!(
        seen[2].query().get("table").map(String::as_str),
        Some("nightly")
    );
    assert_eq!(castlist.seen().len(), 0);
}

#[tokio::test]
async fn 設定に_castlist_を書けば_組み込みの聞く先が無くても起きて読める() {
    let fake = source(as_castlist).await;
    // 後ろに書いても、一覧では castlist が頭。
    let sources = format!("{},castlist={}{PATH}", ci(&fake), fake.url());
    let settings = Settings::read(|name| match name {
        "HEXASCOPE_SOURCES" => Some(sources.clone()),
        _ => None,
    })
    .expect("HEXASCOPE_CASTLIST_URL が無くても、名 castlist が外のデータソースに在れば起きる");
    let app = hexascope::app_with(&settings, Config::default());
    let plain = format!("/api/frame?from={}&to={}", DAY.0, DAY.1);
    let (status, _, body) = send(&app, get(&plain)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(Frame::parse(&body).unwrap().source.name, "castlist");

    // 一覧: castlist が頭で、外の道の時は kind が external（表の一覧は、読めた frame が述べた時だけ）。名は 1 度だけ。
    let (status, _, body) = send(&app, get("/api/sources")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let got: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        got,
        json!({"sources": [
            {"name": "castlist", "kind": "external", "title": {"ja": "CI の回", "en": "CI runs"}},
            {"name": "ci-runs", "kind": "external"},
        ]})
    );
}

#[tokio::test]
async fn 知らないデータソースの名は_404_で_どこにも聞かない() {
    let fake = source(minimal).await;
    let app = app(&ci(&fake), Config::default());
    for name in ["nope", "ci", "CI-RUNS", "", "ci-runs%2Fx"] {
        let (status, headers, body) = send(&app, get(&frame(name))).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{name}: {body}");
        let (message, code) = refused(&headers, &body, "NotFound");
        assert_eq!(code, "errors.source.unknown");
        assert_eq!(message, "知らないデータソースの名");
    }
    assert_eq!(fake.seen().len(), 0);
}

#[tokio::test]
async fn 引数が無い_読めない_table_の字が違う問いは_400_で_データソースに聞かない() {
    let fake = source(minimal).await;
    let app = app(&ci(&fake), Config::default());
    for (path, code) in [
        ("/api/frame?source=ci-runs", "errors.rows.missing"),
        (
            "/api/frame?source=ci-runs&from=2026-12-01T00:00:00Z",
            "errors.rows.missing",
        ),
        ("/api/frame?source=ci-runs&from=x&to=y", "errors.rows.time"),
        (
            "/api/frame?source=ci-runs&from=2026-01-01T00:00:00Z&to=2027-01-03T00:00:00Z",
            "errors.rows.tooLong",
        ),
        (
            "/api/frame?source=ci-runs&from=2026-12-01T00:00:00Z&to=2026-12-02T00:00:00Z&table=Runs",
            "errors.source.table",
        ),
        (
            "/api/frame?source=ci-runs&from=2026-12-01T00:00:00Z&to=2026-12-02T00:00:00Z&table=",
            "errors.source.table",
        ),
    ] {
        let (status, headers, body) = send(&app, get(path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        let (_, got) = refused(&headers, &body, "ValidationException");
        assert_eq!(got, code, "{path}");
    }
    assert_eq!(fake.seen().len(), 0);
}

#[tokio::test]
async fn データソースの答えが_frame_として読めない_版が違う_2xx_でない時は_502_で_中身を出さない() {
    type Reply = fn() -> Response;
    let unreadable: [(&str, Reply); 6] = [
        ("JSON でない", || {
            json(StatusCode::OK, "<html>秘密の字</html>")
        }),
        ("版が違う", || {
            json(
                StatusCode::OK,
                &MINIMAL.replace("hexascope/1", "hexascope/2"),
            )
        }),
        ("要る欄が無い", || {
            json(StatusCode::OK, r#"{"protocol":"hexascope/1","秘密の字":1}"#)
        }),
        ("列の長さが違う", || {
            json(StatusCode::OK, &MINIMAL.replace("[12.5, 4.0]", "[12.5]"))
        }),
        ("UTF-8 でない", || {
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                Bytes::from_static(&[0xff, 0xfe, b'{']),
            )
                .into_response()
        }),
        ("空の本文", || json(StatusCode::OK, "")),
    ];
    for (what, reply) in unreadable {
        let fake = source(reply).await;
        let (status, headers, body) =
            send(&app(&ci(&fake), Config::default()), get(&frame(NAME))).await;
        let message = bad_gateway(status, &headers, &body, "errors.source.invalid");
        assert_eq!(
            message, "データソースの答えが受け渡しの形（hexascope/1）でない",
            "{what}"
        );
        assert!(!body.contains("秘密"), "{what}: {body}");
        // 送り直さない。
        assert_eq!(fake.seen().len(), 1, "{what}");
    }

    let failed: [(&str, Reply); 6] = [
        ("500", || {
            json(
                StatusCode::INTERNAL_SERVER_ERROR,
                r#"{"message":"秘密の字"}"#,
            )
        }),
        // 移した先へは、ついて行かない。
        ("302", || {
            (
                StatusCode::FOUND,
                [(header::LOCATION, "http://127.0.0.1:9/elsewhere")],
            )
                .into_response()
        }),
        ("204", || StatusCode::NO_CONTENT.into_response()),
        // 道が無い・守り・混みの 4xx は、短い期間では直らないので、断った訳を付けない。
        ("404", || json(StatusCode::NOT_FOUND, MINIMAL)),
        ("403", || StatusCode::FORBIDDEN.into_response()),
        ("429", || StatusCode::TOO_MANY_REQUESTS.into_response()),
    ];
    for (what, reply) in failed {
        let fake = source(reply).await;
        let (status, headers, body) =
            send(&app(&ci(&fake), Config::default()), get(&frame(NAME))).await;
        let message = bad_gateway(status, &headers, &body, "errors.source.upstream");
        assert_eq!(message, "データソースに聞けない", "{what}");
        assert!(!body.contains("秘密"), "{what}: {body}");
        assert_eq!(fake.seen().len(), 1, "{what}");
    }
}

#[tokio::test]
async fn データソースが問いの中身を_4xx_で断れば_断った_code_と状態の番号の_502_で_字は出さない() {
    type Reply = fn() -> Response;
    let refused: [(u64, Reply); 3] = [
        (400, || {
            json(
                StatusCode::BAD_REQUEST,
                r#"{"message":"秘密の字: 期間は 31 日まで"}"#,
            )
        }),
        (413, || StatusCode::PAYLOAD_TOO_LARGE.into_response()),
        (422, || StatusCode::UNPROCESSABLE_ENTITY.into_response()),
    ];
    for (code, reply) in refused {
        let fake = source(reply).await;
        let (status, headers, body) =
            send(&app(&ci(&fake), Config::default()), get(&frame(NAME))).await;
        let message = bad_gateway(status, &headers, &body, "errors.source.refused");
        assert_eq!(message, format!("データソースが問いを断った（{code}）"));
        let got: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(got["values"], json!({"n": code}), "{body}");
        assert!(!body.contains("秘密"), "{code}: {body}");
        assert!(!body.contains("31"), "{code}: {body}");
        assert_eq!(fake.seen().len(), 1, "{code}");
    }
}

#[tokio::test]
async fn データソースが落ちている時は_502() {
    let app = app(
        &format!("{NAME}={}/frames", nowhere().await),
        Config::default(),
    );
    let started = Instant::now();
    let (status, headers, body) = send(&app, get(&frame(NAME))).await;
    let message = bad_gateway(status, &headers, &body, "errors.source.upstream");
    assert_eq!(message, "データソースに聞けない");
    assert!(started.elapsed() < Duration::from_secs(2));
}

/// 同時に捌いていた問いの数と、そのいちばん多かった数（偽のデータソースいくつかで分け合う）。
#[derive(Default)]
struct Gauge {
    running: AtomicUsize,
    most: AtomicUsize,
}

/// どの問いにも、答える前に `delay` 待ち、名 `name` の [`MINIMAL`] を返す偽のデータソース。捌く数は `gauge` に数える。
async fn slow_named(delay: Duration, name: &'static str, gauge: Arc<Gauge>) -> Fake {
    let routes = Router::new().route(
        PATH,
        route(move || {
            let gauge = gauge.clone();
            async move {
                let now = gauge.running.fetch_add(1, Ordering::SeqCst) + 1;
                gauge.most.fetch_max(now, Ordering::SeqCst);
                tokio::time::sleep(delay).await;
                gauge.running.fetch_sub(1, Ordering::SeqCst);
                json(StatusCode::OK, &MINIMAL.replace(NAME, name))
            }
        }),
    );
    Fake::start(routes).await
}

/// どの問いにも、答える前に `delay` 待つ偽のデータソース（名は [`NAME`]）。
async fn slow_source(delay: Duration) -> Fake {
    slow_named(delay, NAME, Arc::default()).await
}

#[tokio::test]
async fn データソースを読む全体の期限は_並んだ時から数え_過ぎれば_502() {
    // 既定は、castlist を読む全体と同じ 15 秒で、/api/frame の時間切れより短い。
    assert_eq!(hexascope::SOURCE_BUDGET, Duration::from_secs(15));
    assert_eq!(hexascope::SOURCE_BUDGET, hexascope::UPSTREAM_BUDGET);
    assert!(hexascope::SOURCE_BUDGET < hexascope::ROWS_TIMEOUT);
    assert_eq!(Config::default().source_budget, hexascope::SOURCE_BUDGET);

    // どの問いにも 5 秒かかるデータソース。期限は 1 秒。
    let fake = slow_source(Duration::from_secs(5)).await;
    let app = app(
        &ci(&fake),
        Config {
            source_budget: Duration::from_secs(1),
            ..Config::default()
        },
    );
    let first = {
        let app = app.clone();
        tokio::spawn(async move {
            let started = Instant::now();
            let answer = send(&app, get(&frame(NAME))).await;
            (answer, started.elapsed())
        })
    };
    tokio::time::sleep(Duration::from_millis(700)).await;
    // 2 つ目は 300 ms 並んで待ち、初めの問いが期限（1 秒）で退いてから読み始める。期限は、並んだ時から数えるので、
    // 読めるのは残りの 700 ms だけ（読み始めてから 1 秒なら 1.7 秒かかる）。並んだ長さより読んだ長さが長いので、503 でなく 502。
    let started = Instant::now();
    let (status, headers, body) = send(&app, get(&frame(NAME))).await;
    let took = started.elapsed();
    let message = bad_gateway(status, &headers, &body, "errors.source.upstream");
    assert_eq!(message, "データソースに聞けない");
    assert!(
        took >= Duration::from_millis(900) && took < Duration::from_millis(1300),
        "並んだ時から 1 秒で返る: {took:?}"
    );

    // 1 つ目は、読む間に期限が来て 502。
    let ((status, headers, body), took) = first.await.unwrap();
    bad_gateway(status, &headers, &body, "errors.source.upstream");
    assert!(
        took >= Duration::from_millis(1000) && took < Duration::from_millis(1400),
        "{took:?}"
    );
    // どちらも、データソースに 1 度ずつ聞き始めている（送り直さない）。
    assert_eq!(fake.seen().len(), 2);
}

#[tokio::test]
async fn 頁を_1_つも読めずに期限が来ても_並んだ長さが読んだ長さより長ければ_503() {
    // どの問いにも 5 秒かかるデータソース。期限は 1 秒。
    let fake = slow_source(Duration::from_secs(5)).await;
    let app = app(
        &ci(&fake),
        Config {
            source_budget: Duration::from_secs(1),
            ..Config::default()
        },
    );
    let first = {
        let app = app.clone();
        tokio::spawn(async move { send(&app, get(&frame(NAME))).await })
    };
    tokio::time::sleep(Duration::from_millis(300)).await;
    // 2 つ目は 700 ms 並んで待ち、初めの問いが期限で退いてから 300 ms 読む。期限を使ったのは並びなので、データソースに
    // 聞けない（502）でなく、順が回ってこなかった（503）。
    let started = Instant::now();
    let (status, headers, body) = send(&app, get(&frame(NAME))).await;
    let took = started.elapsed();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (_, code) = refused(&headers, &body, "Unavailable");
    assert_eq!(code, "errors.source.waited");
    assert!(
        took >= Duration::from_millis(900) && took < Duration::from_millis(1300),
        "並んだ時から 1 秒で返る: {took:?}"
    );
    // 1 つ目は、並ばずに読む間に期限が来たので 502。
    let (status, headers, body) = first.await.unwrap();
    bad_gateway(status, &headers, &body, "errors.source.upstream");
    // どちらも、データソースに 1 度ずつ聞き始めている。
    assert_eq!(fake.seen().len(), 2);
}

#[tokio::test]
async fn 外のデータソースを読むのは_データソースみなで_1_度に_1_つ_待ちが_8_つを超えたら_すぐ_503()
{
    // 頁を辿る問いは順を長く握るので、castlist の翻訳の並び（4）より多く待たせる。
    assert_eq!(hexascope::SOURCE_MAX_WAITING, 8);
    assert_eq!(hexascope::MAX_WAITING, 4);
    // 2 つのデータソース（ci-runs・deploys）。どちらも 300 ms かかる。同時に捌く数は、2 つを合わせて数える。
    let gauge = Arc::new(Gauge::default());
    let a = slow_named(Duration::from_millis(300), NAME, gauge.clone()).await;
    let b = slow_named(Duration::from_millis(300), "deploys", gauge.clone()).await;
    let app = app(
        &format!("{NAME}={}{PATH},deploys={}{PATH}", a.url(), b.url()),
        Config::default(),
    );
    // 1 つが読み、8 つが待つ（データソースを交互に）。
    let mut waiting = Vec::new();
    for n in 0..9 {
        let app = app.clone();
        let name = [NAME, "deploys"][n % 2];
        waiting.push(tokio::spawn(async move {
            (name, send(&app, get(&frame(name))).await)
        }));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    // 10 個目は、ほかのデータソースへの問いでも、並ばせずに断る。
    for name in ["deploys", NAME] {
        let started = Instant::now();
        let (status, headers, body) = send(&app, get(&frame(name))).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{name}: {body}");
        let (message, code) = refused(&headers, &body, "Unavailable");
        assert_eq!(code, "errors.source.busy");
        assert_eq!(
            message,
            "データソースを読む問いが並びすぎている。少し待ってから送り直す"
        );
        assert!(started.elapsed() < Duration::from_millis(150));
    }
    // その間も、castlist の翻訳の道は、外のデータソースの並びに関わらず受ける（ここの castlist は届かないので 502）。
    let (status, _, _) = send(
        &app,
        get(&format!("/api/frame?from={}&to={}", DAY.0, DAY.1)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);

    for task in waiting {
        let (name, (status, _, body)) = task.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{name}: {body}");
        assert_eq!(body, MINIMAL.replace(NAME, name));
    }
    assert_eq!(a.seen().len() + b.seen().len(), 9);
    assert_eq!(
        gauge.most.load(Ordering::SeqCst),
        1,
        "外のデータソースを同時に読むのは、データソースみなで 1 つ"
    );
}

/// 64 KiB ずつ、終わり無く流れる本文（大きさを言わない）。
struct Endless;

impl http_body::Body for Endless {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        Poll::Ready(Some(Ok(http_body::Frame::data(Bytes::from(vec![
            b' ';
            64 * 1024
        ])))))
    }
}

#[tokio::test]
async fn 大きすぎる答えは_読みながら数えて切り_502() {
    assert_eq!(hexascope::SOURCE_MAX_BYTES, 4 * 1024 * 1024);
    assert_eq!(
        Config::default().source_max_bytes,
        hexascope::SOURCE_MAX_BYTES
    );
    let config = || Config {
        source_max_bytes: 1024 * 1024,
        ..Config::default()
    };
    type Reply = fn() -> Response;
    let replies: [(&str, Reply); 2] = [
        // 大きさを言う答え（上限より 1 字多い）。
        ("Content-Length", || {
            json(
                StatusCode::OK,
                &format!("{MINIMAL}{}", " ".repeat(1024 * 1024 + 1 - MINIMAL.len())),
            )
        }),
        // 大きさを言わずに、終わり無く流す答え。
        ("終わらない", || {
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                Body::new(Endless),
            )
                .into_response()
        }),
    ];
    for (what, reply) in replies {
        let fake = source(reply).await;
        let started = Instant::now();
        let (status, headers, body) = send(&app(&ci(&fake), config()), get(&frame(NAME))).await;
        let message = bad_gateway(status, &headers, &body, "errors.source.tooLarge");
        assert_eq!(message, "データソースの答えが 1 MiB を超えた", "{what}");
        assert!(started.elapsed() < Duration::from_secs(2), "{what}");
    }

    // 上限ちょうどは受ける（後ろの空白も、そのまま返す）。
    let fake = source(|| {
        json(
            StatusCode::OK,
            &format!("{MINIMAL}{}", " ".repeat(1024 * 1024 - MINIMAL.len())),
        )
    })
    .await;
    let (status, _, body) = send(&app(&ci(&fake), config()), get(&frame(NAME))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.len(), 1024 * 1024);
}
