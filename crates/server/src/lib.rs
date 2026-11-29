//! usagescope の server: AI の使用量（トークンと額）を見る画面を配る所。
//!
//! 今あるのは: 設定（[`config`]）・入口の守りの層（[`guard`]）・`/healthz`・画面を配る道（`/` と、その script・style・wasm・tab の印。
//! `web.rs`）・画面と一緒に配る物の許しの文（`/licenses/<名>`。`licenses.rs`）と、画面が読む、ただ 1 つの API `/api/rows`（castlist の使用量の行の中継。`rows.rs`。castlist を呼ぶ所は `upstream.rs`）。
//! data は持たない（控えも cache も無い）。
pub mod config;
mod errors;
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
use axum::http::{HeaderMap, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tower_http::compression::CompressionLayer;

use crate::config::Settings;
pub use crate::licenses::{DEFAULT_DIR as DEFAULT_LICENSES_DIR, HTML_CSP as LICENSES_HTML_CSP};
pub use crate::rows::{
    MAX_PAGES, MAX_RANGE_DAYS, MAX_WAITING, PAGE_SIZE, UPSTREAM_BUDGET, UPSTREAM_TIMEOUT,
};

/// 画面の応答に付ける Content-Security-Policy。script と style は、usagescope 自身が配る file だけを許す。
/// callboard の値に `'wasm-unsafe-eval'` を 1 つ足した物: 画面は WebAssembly で配るので、wasm を組んで動かすことだけを許す。
/// JavaScript の `eval`（`'unsafe-eval'`）と inline の script・style は許さない。
pub const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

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
    let mut router = Router::new()
        .route("/healthz", get(healthz))
        .route(rows::PATH, get(rows::rows));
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
        // 一番内に置く: 道の答え（画面の file と `/api/rows`）だけを、`Accept-Encoding: gzip` の問いに gzip で返す。
        // 守りの層が断る答えは縮めない。`HEAD` の本文を捨てる層（guard）より内なので、`HEAD` の header は `GET` と同じ。
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(guard::limit))
        .layer(middleware::from_fn_with_state(timeouts, guard::timeout))
        .layer(middleware::from_fn(guard::guard))
        // 一番外に置く。guard が断った答えにも付く。
        .layer(middleware::from_fn(guard::stamp))
}

/// `GET /healthz`: usagescope 自身が生きているか（castlist・pagetray・callboard の `/healthz` と同じ形）。呼ぶ先には依らない。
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
