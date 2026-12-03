//! `GET /api/four-keys?from=<RFC 3339>&to=<RFC 3339>`: four-keys の変更と週の数の、素の中継。
//!
//! 聞かれるたびに four-keys を読み、画面が使う欄だけを写して返す（[`hexascope_core::FourKeys`]）。何も覚えない。
use std::time::Duration;

use axum::extract::Query;
use axum::extract::rejection::QueryRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::Config;

/// この道の path。
pub(crate) const PATH: &str = "/api/four-keys";

/// four-keys への 1 回の問いを待つ長さ。3 つの問いを並べて読むので、道の時間切れ（[`crate::REQUEST_TIMEOUT`] の 5 秒）に
/// 収まるよう、並ぶのを待つ長さ（[`FOUR_KEYS_WAIT`]）と足して 5 秒より短くする。
pub const FOUR_KEYS_TIMEOUT: Duration = Duration::from_secs(4);

/// four-keys を読む順を待てる長さ。過ぎれば 503。
pub const FOUR_KEYS_WAIT: Duration = Duration::from_millis(500);

/// four-keys を同時に読める問いの数（1 つの問いは、four-keys に 3 つを並べて聞く）。
pub const FOUR_KEYS_RUNNING: usize = 2;

/// 答えに入れる変更の数の上限（`ListChanges` は頁送りも件数の上限も無い）。越えた分は切り、切れた印を付ける。
pub const MAX_CHANGES: usize = 20_000;

/// 中継の道が持つ物。
#[derive(Debug)]
pub(crate) struct Relay {}

impl Relay {
    /// `four_keys` は聞く先（`http://<host>:<port>`）。無ければ、この道は 404。
    pub(crate) fn new(_four_keys: Option<&str>, _config: &Config) -> Self {
        Self {}
    }
}

/// 引数。
#[derive(Debug, Deserialize)]
pub(crate) struct Params {
    #[allow(dead_code)]
    from: Option<String>,
    #[allow(dead_code)]
    to: Option<String>,
}

/// `GET /api/four-keys`。
pub(crate) async fn four_keys(
    _relay: &Relay,
    _params: Result<Query<Params>, QueryRejection>,
) -> Response {
    StatusCode::NOT_IMPLEMENTED.into_response()
}
