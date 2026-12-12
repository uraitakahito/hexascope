//! hexascope の server: AI の使用量（トークンと額）を見る画面を配る所。
//!
//! 今あるのは: 設定（[`config`]）・入口の守りの層（[`guard`]）・`/healthz`・画面を配る道（`/` と、その script・style・wasm・tab の印。
//! `web.rs`）・画面と一緒に配る物の許しの文（`/licenses/<名>`。`licenses.rs`）と、API 3 つ:
//! `/api/frame`（castlist の使用量の行を受け渡しの frame（`hexascope/1`）にして返す castlist の翻訳。画面が読む。`rows.rs`。
//! `?table=events` なら castlist の出来事の表。`events.rs`。`?table=work` なら castlist の仕事の表。`work.rs`。castlist を呼ぶ所は `upstream.rs`。`?source=<名>` なら外のデータソースの frame の中継。`sources.rs`）と、`/api/sources`（データソースの一覧。
//! `sources.rs`）と、`/api/config`（画面に渡す設定。agent type の解説の JSON の URL。[`config_answer`]）。
//! data は持たない（控えも cache も無い）。解説の文も持たない（画面が roster の docs から直に読む）。
pub mod config;
mod errors;
mod events;
mod guard;
mod licenses;
mod rows;
mod sources;
mod upstream;
mod web;
mod work;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::Path;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tower_http::compression::CompressionLayer;

use crate::config::Settings;
pub use crate::licenses::{DEFAULT_DIR as DEFAULT_LICENSES_DIR, HTML_CSP as LICENSES_HTML_CSP};
pub use crate::rows::{
    EVENTS_BUDGET, EVENTS_MAX_PAGES, EVENTS_MAX_ROWS, EVENTS_PAGE_SIZE, MAX_PAGES, MAX_RANGE_DAYS,
    MAX_WAITING, PAGE_SIZE, UPSTREAM_BUDGET, UPSTREAM_TIMEOUT,
};

/// 画面の応答に付ける Content-Security-Policy。script と style は、hexascope 自身が配る file だけを許す。
/// callboard の値に `'wasm-unsafe-eval'` を 1 つ足した物: 画面は WebAssembly で配るので、wasm を組んで動かすことだけを許す。
/// JavaScript の `eval`（`'unsafe-eval'`）と inline の script・style は許さない。
pub const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// 画面の応答に付ける CSP（設定から組む）。agent type の解説の JSON の URL（[`config::parse_docs_url`] で確かめた字）があれば、
/// その URL だけを `connect-src` に足す（画面が直に読むため。path が `/` で終わらないので、その URL だけに当たる）。無ければ [`CSP`]。
pub fn csp(agent_docs: Option<&str>) -> String {
    match agent_docs {
        Some(url) => CSP.replace("connect-src 'self'", &format!("connect-src 'self' {url}")),
        None => CSP.to_owned(),
    }
}

/// 画面が設定を読む道。
pub const CONFIG_PATH: &str = "/api/config";

/// `GET /api/config` の答え: 画面に渡す設定。中継も読み込みもしない。
/// `{"agentDocs": <解説の JSON の URL か null>}`。
pub fn config_answer(settings: &Settings) -> Response {
    let body = serde_json::json!({
        "agentDocs": settings.agent_docs,
    });
    (
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body.to_string(),
    )
        .into_response()
}

/// 1 つの問い合わせにかけてよい長さ（`/api/frame` のほかの道）。過ぎれば 503 `Unavailable` で返す（castlist・pagetray・callboard と同じ）。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// `/api/frame` の 1 つの問い合わせにかけてよい長さ。castlist を何頁も読むので、ほかの道より長い。
/// castlist を読む全体にかけてよい長さ（[`UPSTREAM_BUDGET`]）より長くする（呼ぶ先を待つ長さは、自分の時間切れより短く）。
pub const ROWS_TIMEOUT: Duration = Duration::from_secs(20);

/// 本文の上限（axum の既定と同じ 2 MiB）。超えれば 413 `PayloadTooLarge` で返す。
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// 外のデータソースを読む全体（並んで待つ時間・つなぐ・答えを読み終えるまで）にかけてよい長さ。castlist を読む全体の長さ
/// （[`UPSTREAM_BUDGET`]）と同じで、`/api/frame` の時間切れ（[`ROWS_TIMEOUT`]）より短い。
pub const SOURCE_BUDGET: Duration = Duration::from_secs(15);

/// 外のデータソースの答えの本文の上限。読みながら数え、越えれば切って 502。castlist の翻訳の答え（上限ちょうどで memory の山が
/// 約 110 MiB。2026-12-12）と同時に読んでも、container の memory（200 MiB）に余りを残すよう、小さめにする（review-33）。
pub const SOURCE_MAX_BYTES: usize = 4 * 1024 * 1024;

/// 外のデータソースの頁を辿って継ぐ行の上限。届いたら、頁の境で止め、そこまでの行に切れた印（`truncatedBy: "pages"`）を付ける。
/// castlist の出来事の表の上限（[`EVENTS_MAX_ROWS`]）と同じ。
pub const SOURCE_MAX_ROWS: usize = 100_000;

/// 外のデータソースの 1 つの問いで辿る頁の上限。届いたら、行の上限と同じに止める。
pub const SOURCE_MAX_PAGES: usize = 64;

/// 外のデータソースの頁を継いだ本文の大きさの上限。次の頁が上限（[`SOURCE_MAX_BYTES`]）いっぱいでも越えない時だけ、続きを読む。
/// 越えるなら、頁の境で止め、切れた印（`truncatedBy: "size"`）を付ける。castlist の翻訳の答えと同時に持っても、memory の山が
/// 150 MiB を越えない大きさ（試験 `rows_memory`。2026-12-12 に 3 度測った山は、上限で切れる大きな行で 129.7〜148.0 MiB。線までの余りは
/// 小さいので、上げる時は測り直す）。継いだ答えは、流し終えるまで読む順を握るので、同時に持つのは 1 つ分。
pub const SOURCE_MAX_JOINED: usize = 24 * 1024 * 1024;

/// 継いだ答えの本文を、送り先が読み終えるまで待つ長さ（継ぎ終えた時から数える）。過ぎれば、本文を誤りで終え（持っていた頁を捨てる）、
/// 読む順を次の問いへ回す。頭だけ読んで止まった送り先が、外のデータソースへの問いをみな止め続けないため。並んで待つ問いの期限
/// （[`SOURCE_BUDGET`]）より短くする（前の問いが切られるのを待って、まだ読める）。
pub const SOURCE_DRAIN: Duration = Duration::from_secs(5);

/// 外のデータソースを読む順を、並んで待てる問いの数。頁を辿る問いは順を長く握るので、castlist の翻訳の並び（[`MAX_WAITING`]）より多い。
pub const SOURCE_MAX_WAITING: usize = 8;

/// 守りの層と、中継の道の上限の設定（既定は、それぞれの定数。試験は短く・小さくする）。
#[derive(Clone, Debug)]
pub struct Config {
    /// 1 つの問い合わせにかけてよい長さ（`/api/frame` のほかの道。既定は [`REQUEST_TIMEOUT`]）。
    pub timeout: Duration,
    /// `/api/frame` の 1 つの問い合わせにかけてよい長さ（既定は [`ROWS_TIMEOUT`]）。
    pub rows_timeout: Duration,
    /// castlist への 1 回の問いを待つ長さ（既定は [`UPSTREAM_TIMEOUT`]）。
    pub upstream_timeout: Duration,
    /// castlist を読む全体にかけてよい長さ（並んで待つ時間も含む。既定は [`UPSTREAM_BUDGET`]）。
    pub upstream_budget: Duration,
    /// 1 つの問いで読む頁の上限（既定は [`MAX_PAGES`]）。
    pub max_pages: usize,
    /// `/licenses/<名>` が読む folder（既定は [`DEFAULT_LICENSES_DIR`]。image の `/licenses`）。
    pub licenses_dir: PathBuf,
    /// 外のデータソースを読む全体にかけてよい長さ（並んで待つ時間も含む。既定は [`SOURCE_BUDGET`]）。
    pub source_budget: Duration,
    /// 外のデータソースの答えの本文の上限（既定は [`SOURCE_MAX_BYTES`]）。
    pub source_max_bytes: usize,
    /// 外のデータソースの頁を辿って継ぐ行の上限（既定は [`SOURCE_MAX_ROWS`]）。
    pub source_max_rows: usize,
    /// 外のデータソースの 1 つの問いで辿る頁の上限（既定は [`SOURCE_MAX_PAGES`]）。
    pub source_max_pages: usize,
    /// 外のデータソースの頁を継いだ本文の大きさの上限（既定は [`SOURCE_MAX_JOINED`]）。
    pub source_max_joined: usize,
    /// 継いだ答えの本文を、送り先が読み終えるまで待つ長さ（既定は [`SOURCE_DRAIN`]）。
    pub source_drain: Duration,
    /// 出来事の表を読む全体にかけてよい長さ（並んで待つ時間も含む。既定は [`EVENTS_BUDGET`]）。仕事の表も同じ値で読む。
    pub events_budget: Duration,
    /// 出来事の表で、1 つの問いで読む頁の上限（既定は [`EVENTS_MAX_PAGES`]）。仕事の表も同じ値（窓をまたいで合わせた数）。
    pub events_max_pages: usize,
    /// 出来事の表の行の上限（既定は [`EVENTS_MAX_ROWS`]）。仕事の表も同じ値。
    pub events_max_rows: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout: REQUEST_TIMEOUT,
            rows_timeout: ROWS_TIMEOUT,
            upstream_timeout: UPSTREAM_TIMEOUT,
            upstream_budget: UPSTREAM_BUDGET,
            max_pages: MAX_PAGES,
            licenses_dir: PathBuf::from(DEFAULT_LICENSES_DIR),
            source_budget: SOURCE_BUDGET,
            source_max_bytes: SOURCE_MAX_BYTES,
            source_max_rows: SOURCE_MAX_ROWS,
            source_max_pages: SOURCE_MAX_PAGES,
            source_max_joined: SOURCE_MAX_JOINED,
            source_drain: SOURCE_DRAIN,
            events_budget: EVENTS_BUDGET,
            events_max_pages: EVENTS_MAX_PAGES,
            events_max_rows: EVENTS_MAX_ROWS,
        }
    }
}

/// 動かす Router。
pub fn app(settings: &Settings) -> Router {
    app_with(settings, Config::default())
}

/// 動かす Router（守りの層と、中継の道の上限の設定を渡す）。
pub fn app_with(settings: &Settings, config: Config) -> Router {
    let relay = Arc::new(rows::Relay::new(settings, &config));
    let timeouts = guard::Timeouts::new(config.timeout).path(rows::PATH, config.rows_timeout);
    let answer_settings = Arc::new(settings.clone());
    let list_settings = answer_settings.clone();
    let list_relay = relay.clone();
    let mut router = Router::new()
        .route("/healthz", get(healthz))
        .route(rows::PATH, get(rows::frame))
        .route(
            CONFIG_PATH,
            get(move || async move { config_answer(&answer_settings) }),
        )
        .route(
            sources::PATH,
            get(move || async move { sources::list(&list_settings, &list_relay.sources) }),
        );
    let licenses_dir = Arc::new(config.licenses_dir.clone());
    router =
        router.route(
            licenses::PATH,
            get(move |Path(name): Path<String>| async move {
                licenses::serve(&licenses_dir, &name).await
            }),
        );
    for (n, asset) in web::ASSETS.iter().enumerate() {
        router = router.route(
            asset.path,
            get(move |headers: HeaderMap| web::serve(n, headers)),
        );
    }
    router
        .with_state(relay)
        // 一番内に置く: 道の答え（画面の file・`/api/frame`・`/api/config` など）だけを、
        // `Accept-Encoding: gzip` の問いに gzip で返す。
        // 守りの層が断る答えは縮めない。`HEAD` の本文を捨てる層（guard）より内なので、`HEAD` の header は `GET` と同じ。
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(guard::limit))
        .layer(middleware::from_fn_with_state(timeouts, guard::timeout))
        .layer(middleware::from_fn(guard::guard))
        // 一番外に置く。guard が断った答えにも付く。CSP の字は、確かめた設定から起きた時に 1 度組む。
        .layer(middleware::from_fn_with_state(
            Arc::new(
                HeaderValue::from_str(&csp(settings.agent_docs.as_deref()))
                    .expect("CSP は確かめた字だけで組む"),
            ),
            guard::stamp,
        ))
}

/// `GET /healthz`: hexascope 自身が生きているか（castlist・pagetray・callboard の `/healthz` と同じ形）。呼ぶ先には依らない。
async fn healthz() -> Response {
    let now = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let body = serde_json::json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "now": now,
        // 埋め込んだ画面が、build した物（built）か、代わりの物（placeholder）か。
        "web": web::KIND,
    });
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}
