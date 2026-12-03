//! hexascope の server: AI の使用量（トークンと額）を見る画面を配る所。
//!
//! 今あるのは: 設定（[`config`]）・入口の守りの層（[`guard`]）・`/healthz`・画面を配る道（`/` と、その script・style・wasm・tab の印。
//! `web.rs`）・画面と一緒に配る物の許しの文（`/licenses/<名>`。`licenses.rs`）と、画面が読む API 3 つ: `/api/rows`（castlist の使用量の行の中継。`rows.rs`。castlist を呼ぶ所は `upstream.rs`）・
//! `/api/four-keys`（four-keys の変更と週の数の中継。`four_keys.rs`。four-keys を呼ぶ所も `upstream.rs`）と
//! `/api/config`（画面に渡す設定。手伝いの種類の解説の JSON の URL・four-keys の有無・callboard への link の頭。[`config_answer`]）。
//! data は持たない（控えも cache も無い）。解説の文も持たない（画面が roster の docs から直に読む）。
pub mod config;
mod errors;
mod four_keys;
mod guard;
mod licenses;
mod rows;
mod upstream;
mod web;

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
pub use crate::four_keys::{FOUR_KEYS_RUNNING, FOUR_KEYS_TIMEOUT, FOUR_KEYS_WAIT, MAX_CHANGES};
pub use crate::licenses::{DEFAULT_DIR as DEFAULT_LICENSES_DIR, HTML_CSP as LICENSES_HTML_CSP};
pub use crate::rows::{
    MAX_PAGES, MAX_RANGE_DAYS, MAX_WAITING, PAGE_SIZE, UPSTREAM_BUDGET, UPSTREAM_TIMEOUT,
};

/// 画面の応答に付ける Content-Security-Policy。script と style は、hexascope 自身が配る file だけを許す。
/// callboard の値に `'wasm-unsafe-eval'` を 1 つ足した物: 画面は WebAssembly で配るので、wasm を組んで動かすことだけを許す。
/// JavaScript の `eval`（`'unsafe-eval'`）と inline の script・style は許さない。
pub const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// 画面の応答に付ける CSP（設定から組む）。手伝いの種類の解説の JSON の URL（[`config::parse_docs_url`] で確かめた字）があれば、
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
/// `{"agentDocs": <解説の JSON の URL か null>, "fourKeys": <four-keys に聞く先が在るか>, "callboardLink": <callboard への link の頭>}`。
/// four-keys に聞く先の字は渡さない（画面は `/api/four-keys` を読むだけ）。
pub fn config_answer(settings: &Settings) -> Response {
    let body = serde_json::json!({
        "agentDocs": settings.agent_docs,
        "fourKeys": settings.four_keys.is_some(),
        "callboardLink": settings.callboard_link,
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

/// 1 つの問い合わせにかけてよい長さ（`/api/rows` のほかの道）。過ぎれば 503 `Unavailable` で返す（castlist・pagetray・callboard と同じ）。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// `/api/rows` の 1 つの問い合わせにかけてよい長さ。castlist を何頁も読むので、ほかの道より長い。
/// castlist を読む全体にかけてよい長さ（[`UPSTREAM_BUDGET`]）より長くする（呼ぶ先を待つ長さは、自分の時間切れより短く）。
pub const ROWS_TIMEOUT: Duration = Duration::from_secs(20);

/// 本文の上限（axum の既定と同じ 2 MiB）。超えれば 413 `PayloadTooLarge` で返す。
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// 守りの層と、中継の道の上限の設定（既定は、それぞれの定数。試験は短く・小さくする）。
#[derive(Clone, Debug)]
pub struct Config {
    /// 1 つの問い合わせにかけてよい長さ（`/api/rows` のほかの道。既定は [`REQUEST_TIMEOUT`]）。
    pub timeout: Duration,
    /// `/api/rows` の 1 つの問い合わせにかけてよい長さ（既定は [`ROWS_TIMEOUT`]）。
    pub rows_timeout: Duration,
    /// castlist への 1 回の問いを待つ長さ（既定は [`UPSTREAM_TIMEOUT`]）。
    pub upstream_timeout: Duration,
    /// castlist を読む全体にかけてよい長さ（並んで待つ時間も含む。既定は [`UPSTREAM_BUDGET`]）。
    pub upstream_budget: Duration,
    /// 1 つの問いで読む頁の上限（既定は [`MAX_PAGES`]）。
    pub max_pages: usize,
    /// four-keys への 1 回の問いを待つ長さ（既定は [`FOUR_KEYS_TIMEOUT`]）。
    pub four_keys_timeout: Duration,
    /// four-keys を読む順を待てる長さ（既定は [`FOUR_KEYS_WAIT`]）。
    pub four_keys_wait: Duration,
    /// `/api/four-keys` の答えに入れる変更の数の上限（既定は [`MAX_CHANGES`]）。
    pub max_changes: usize,
    /// `/licenses/<名>` が読む folder（既定は [`DEFAULT_LICENSES_DIR`]。image の `/licenses`）。
    pub licenses_dir: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout: REQUEST_TIMEOUT,
            rows_timeout: ROWS_TIMEOUT,
            upstream_timeout: UPSTREAM_TIMEOUT,
            upstream_budget: UPSTREAM_BUDGET,
            max_pages: MAX_PAGES,
            four_keys_timeout: FOUR_KEYS_TIMEOUT,
            four_keys_wait: FOUR_KEYS_WAIT,
            max_changes: MAX_CHANGES,
            licenses_dir: PathBuf::from(DEFAULT_LICENSES_DIR),
        }
    }
}

/// 動かす Router。
pub fn app(settings: &Settings) -> Router {
    app_with(settings, Config::default())
}

/// 動かす Router（守りの層と、中継の道の上限の設定を渡す）。
pub fn app_with(settings: &Settings, config: Config) -> Router {
    let relay = Arc::new(rows::Relay::new(&settings.castlist, &config));
    let timeouts = guard::Timeouts::new(config.timeout).path(rows::PATH, config.rows_timeout);
    let four_keys_relay = Arc::new(four_keys::Relay::new(
        settings.four_keys.as_deref(),
        &config,
    ));
    let answer_settings = Arc::new(settings.clone());
    let mut router = Router::new()
        .route("/healthz", get(healthz))
        .route(rows::PATH, get(rows::rows))
        .route(
            four_keys::PATH,
            get(move |params| async move { four_keys::four_keys(&four_keys_relay, params).await }),
        )
        .route(
            CONFIG_PATH,
            get(move || async move { config_answer(&answer_settings) }),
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
        // 一番内に置く: 道の答え（画面の file・`/api/rows`・`/api/four-keys`・`/api/config` など）だけを、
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
