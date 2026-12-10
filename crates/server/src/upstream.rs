//! 呼ぶ先（castlist）。その定義（Smithy）から作った client で呼ぶ（crates/castlist-client/）。
//! 使う操作は、castlist の `ListUsage`（使用量の表）と `ListEvents`（出来事の表）と `ListWork`（仕事の表。castlist 3.1.0 から）だけ。
//!
//! - HTTP の client は、TLS の無い HTTP/1.1（`aws-smithy-http-client` の hyper の作りの `build_http`）。呼ぶ先は同じ機械の中の
//!   `http://` だけなので、TLS の crate を build しない。接続は使い回さない（1 度ごとにつなぐ。古い接続で落ちて送り直す、が起きない）。
//! - 1 回の問いを待つ長さ（つなぐ・送る・答えを読み終えるまでの全部）は、作る時に渡す。送り直さない。
//! - castlist は、`Host` が 127.0.0.1・localhost でない要求を断る。だから、つなぐ先がどこでも `Host: 127.0.0.1` で送り、
//!   `Origin` は付けない（callboard が castlist に聞く時と同じ）。browser から来た header は、何も渡さない。
//! - 聞けなかった時は、聞く先と訳を記録（stdout）に 1 行残す。答えには、決まった字だけを出す（聞く先の URL と中の誤りの字は出さない）。
//! - 答えのセッションは、castlist 4.1.0 の新しい名の欄（`sessionId`・`sessionName`・`sessions`）で読む。前の名（`actorId` など。
//!   `@deprecated`）は読まない（crate の lint `deprecated = "deny"` で止める）。新しい名の欄が無い・空の答えは、読めない答え（[`required`]・
//!   [`sessions`]）。
use std::time::Duration;

use aws_smithy_types::DateTime;
use castlist_client::Client;
use castlist_client::config::retry::RetryConfig;
use castlist_client::config::timeout::TimeoutConfig;
use castlist_client::config::{BehaviorVersion, Config};
use castlist_client::error::DisplayErrorContext;
use castlist_client::operation::list_events::ListEventsOutput;
use castlist_client::operation::list_usage::ListUsageOutput;
use castlist_client::operation::list_work::ListWorkOutput;

/// 呼ぶ先に聞けなかった（つながらない・答えない・2xx でない・読めない答え）。訳は、記録に書いてある。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Failed;

/// castlist 4.1.0 で足した、新しい名の欄（`@required @clientOptional`。生成した client では `Option`）の字。
/// 生成した client は、答えに無い `@required` の欄を既定の値（`Some` の空の字）で埋めるので、空の字も無い物とし、
/// 読めない答えにする（既定の値のまま使わない）。`field` は記録に書く欄の名。
pub(crate) fn required<S: AsRef<str>>(value: Option<S>, field: &'static str) -> Result<S, Failed> {
    value
        .filter(|v| !v.as_ref().is_empty())
        .ok_or_else(|| missing(field))
}

/// 頁の行に出てきたセッション（castlist 4.1.0 の `sessions`。`@required @clientOptional`）。答えに無ければ、生成した client が
/// 空の並びで埋めるので、行（`rows` 個）が在るのに空なら、読めない答えにする。
pub(crate) fn sessions<T>(value: Option<&[T]>, rows: usize) -> Result<&[T], Failed> {
    value
        .filter(|s| !s.is_empty() || rows == 0)
        .ok_or_else(|| missing("sessions"))
}

/// 答えに要る欄が無い時: 欄の名を記録に 1 行残す。
fn missing(field: &'static str) -> Failed {
    tracing::warn!(upstream = "castlist", field, "呼ぶ先の答えに要る欄が無い");
    Failed
}

/// castlist の居場所と、呼ぶ client。
#[derive(Clone, Debug)]
pub(crate) struct Castlist {
    /// 聞く先（`http://<host>:<port>`）。
    api: String,
    client: Client,
}

/// TLS の無い HTTP/1.1 の client（接続は使い回さない）。型は smithy の runtime の物。
fn http() -> castlist_client::config::SharedHttpClient {
    aws_smithy_http_client::Builder::new()
        .pool_max_idle_per_host(0)
        .build_http()
}

impl Castlist {
    /// `api` は聞く先（`http://<host>:<port>`）、`timeout` は 1 回の問いを待つ長さ。
    pub(crate) fn new(api: &str, timeout: Duration) -> Self {
        let config = Config::builder()
            .behavior_version(BehaviorVersion::latest())
            .endpoint_url(api)
            .http_client(http())
            .retry_config(RetryConfig::disabled())
            .timeout_config(TimeoutConfig::builder().operation_timeout(timeout).build())
            .build();
        Self {
            api: api.to_owned(),
            client: Client::from_conf(config),
        }
    }

    /// `ListUsage`（`GET /api/usage`。castlist 2.1.0 から）の 1 頁。窓は `from <= toAt < to`。`next` は、前の答えの頁の印
    /// （中は読まず、もらった物をそのまま返す）。1 頁の数（`max`）は必ず付ける（castlist の既定は 100）。
    ///
    /// castlist が問いを断った時（4xx。hexascope の問いの形が悪い）も、聞けなかった側に入れる（訳は記録に残る）。
    pub(crate) async fn usage_page(
        &self,
        from: DateTime,
        to: DateTime,
        max: i32,
        next: Option<String>,
    ) -> Result<ListUsageOutput, Failed> {
        self.client
            .list_usage()
            .from(from)
            .to(to)
            .max_results(max)
            .set_next_token(next)
            .customize()
            .mutate_request(|request| {
                request.headers_mut().insert("host", "127.0.0.1");
            })
            .send()
            .await
            .map_err(|e| self.failed(&e))
    }

    /// `ListEvents`（`GET /api/events`）の 1 頁。窓は受けた時刻の `from <= receivedAt <= to`（両端を含む）。`next` は、前の答えの
    /// 頁の印（そのまま返す）。1 頁の数（`max`）は必ず付ける（castlist の既定は 100）。ほかの絞り（種類・セッションなど）は付けない。
    ///
    /// castlist が問いを断った時（4xx）も、聞けなかった側に入れる（訳は記録に残る）。
    pub(crate) async fn events_page(
        &self,
        from: DateTime,
        to: DateTime,
        max: i32,
        next: Option<String>,
    ) -> Result<ListEventsOutput, Failed> {
        self.client
            .list_events()
            .from(from)
            .to(to)
            .max_results(max)
            .set_next_token(next)
            .customize()
            .mutate_request(|request| {
                request.headers_mut().insert("host", "127.0.0.1");
            })
            .send()
            .await
            .map_err(|e| self.failed(&e))
    }

    /// `ListWork`（`GET /api/work`。castlist 3.1.0 から）の 1 頁。窓は起きた時刻の `from <= occurredAt < to`（castlist が 1 度に
    /// 受けるのは 31 日まで）。`next` は、前の答えの頁の印（そのまま返す）。1 頁の数（`max`）は必ず付ける（castlist の既定は 100）。
    /// ほかの絞り（ラベル・セッション・種類）は付けない。
    ///
    /// castlist が問いを断った時（4xx。3.1.0 より前の castlist の 404 も）も、聞けなかった側に入れる（訳は記録に残る）。
    pub(crate) async fn work_page(
        &self,
        from: DateTime,
        to: DateTime,
        max: i32,
        next: Option<String>,
    ) -> Result<ListWorkOutput, Failed> {
        self.client
            .list_work()
            .from(from)
            .to(to)
            .max_results(max)
            .set_next_token(next)
            .customize()
            .mutate_request(|request| {
                request.headers_mut().insert("host", "127.0.0.1");
            })
            .send()
            .await
            .map_err(|e| self.failed(&e))
    }

    /// 聞けなかった時: 聞く先と訳を記録に 1 行残す。
    fn failed(&self, e: &(impl std::error::Error + 'static)) -> Failed {
        tracing::warn!(
            upstream = "castlist",
            api = self.api,
            error = %DisplayErrorContext(e),
            "呼ぶ先に聞けない"
        );
        Failed
    }
}
