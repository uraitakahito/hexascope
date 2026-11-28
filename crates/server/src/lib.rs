//! usagescope の server: AI の使用量（トークンと額）を見る画面を配る所。
//!
//! 今あるのは骨だけ: 設定（[`config`]）・入口の守りの層（[`guard`]）・`/healthz`・画面がまだ無いことを書いた入口（`/`）。
//! data は持たない。
pub mod config;
mod errors;
mod guard;

use std::time::Duration;

use axum::Router;
use axum::http::header;
use axum::middleware;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;

/// 画面の応答に付ける Content-Security-Policy。script と style は、usagescope 自身が配る file だけを許す。
/// callboard の値に `'wasm-unsafe-eval'` を 1 つ足した物: 画面は WebAssembly で配るので、wasm を組んで動かすことだけを許す。
/// JavaScript の `eval`（`'unsafe-eval'`）と inline の script・style は許さない。
pub const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// 1 つの問い合わせにかけてよい長さ。過ぎれば 503 `Unavailable` で返す（castlist・pagetray・callboard と同じ）。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// 本文の上限（axum の既定と同じ 2 MiB）。超えれば 413 `PayloadTooLarge` で返す。
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// 守りの層の設定。
#[derive(Clone)]
pub struct Config {
    /// 1 つの問い合わせにかけてよい長さ（既定は [`REQUEST_TIMEOUT`]。試験は短くする）。
    pub timeout: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout: REQUEST_TIMEOUT,
        }
    }
}

/// 動かす Router。
pub fn app() -> Router {
    app_with(Config::default())
}

/// 動かす Router（守りの層の設定を渡す）。
pub fn app_with(config: Config) -> Router {
    Router::new()
        .route("/", get(home))
        .route("/healthz", get(healthz))
        .layer(middleware::from_fn(guard::limit))
        .layer(middleware::from_fn_with_state(
            config.timeout,
            guard::timeout,
        ))
        .layer(middleware::from_fn(guard::guard))
        // 一番外に置く。guard が断った答えにも付く。
        .layer(middleware::from_fn(guard::stamp))
}

/// 入口の HTML。画面はまだ無い（inline の script・style は書かない。[`CSP`] が断る）。
const HOME: &str = "<!doctype html>
<html lang=\"ja\">
<head>
<meta charset=\"utf-8\">
<title>usagescope</title>
</head>
<body>
<h1>usagescope</h1>
<p>画面はまだ有りません。</p>
</body>
</html>
";

/// `GET /`: 入口。
async fn home() -> Html<&'static str> {
    Html(HOME)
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
    });
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}
