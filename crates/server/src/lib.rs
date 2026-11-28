//! usagescope の server: AI の使用量（トークンと額）を見る画面を配る所。
pub mod config;

use std::time::Duration;

use axum::Router;

/// 画面の応答に付ける Content-Security-Policy。
pub const CSP: &str = "";

/// 1 つの問い合わせにかけてよい長さ。
pub const REQUEST_TIMEOUT: Duration = Duration::ZERO;

/// 本文の上限。
pub const BODY_LIMIT: usize = 0;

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
pub fn app_with(_config: Config) -> Router {
    Router::new()
}
