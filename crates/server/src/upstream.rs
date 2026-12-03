//! 呼ぶ先（castlist・four-keys）。その定義（Smithy）から作った client で呼ぶ（crates/castlist-client/・crates/four-keys-client/）。
//! 使う操作は、castlist の `ListUsage` と、four-keys の `ListChanges`・`GetMetrics` だけ。
//!
//! - HTTP の client は、TLS の無い HTTP/1.1（`aws-smithy-http-client` の hyper の作りの `build_http`）。呼ぶ先は同じ機械の中の
//!   `http://` だけなので、TLS の crate を build しない。接続は使い回さない（1 度ごとにつなぐ。古い接続で落ちて送り直す、が起きない）。
//! - 1 回の問いを待つ長さ（つなぐ・送る・答えを読み終えるまでの全部）は、作る時に渡す。送り直さない。
//! - castlist・four-keys は、`Host` が 127.0.0.1・localhost でない要求を断る。だから、つなぐ先がどこでも `Host: 127.0.0.1` で送り、
//!   `Origin` は付けない（callboard が castlist に聞く時と同じ）。browser から来た header は、何も渡さない。
//! - 聞けなかった時は、聞く先と訳を記録（stdout）に 1 行残す。答えには、決まった字だけを出す（聞く先の URL と中の誤りの字は出さない）。
use std::time::Duration;

use aws_smithy_types::DateTime;
use castlist_client::Client;
use castlist_client::config::retry::RetryConfig;
use castlist_client::config::timeout::TimeoutConfig;
use castlist_client::config::{BehaviorVersion, Config};
use castlist_client::error::DisplayErrorContext;
use castlist_client::operation::list_usage::ListUsageOutput;
use four_keys_client::operation::get_metrics::GetMetricsOutput;
use four_keys_client::operation::list_changes::ListChangesOutput;

/// 呼ぶ先に聞けなかった（つながらない・答えない・2xx でない・読めない答え）。訳は、記録に書いてある。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Failed;

/// castlist の居場所と、呼ぶ client。
#[derive(Clone, Debug)]
pub(crate) struct Castlist {
    /// 聞く先（`http://<host>:<port>`）。
    api: String,
    client: Client,
}

/// TLS の無い HTTP/1.1 の client（接続は使い回さない）。型は smithy の runtime の物で、castlist と four-keys の client が同じ物を受ける。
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
            .map_err(|e| {
                tracing::warn!(
                    upstream = "castlist",
                    api = self.api,
                    error = %DisplayErrorContext(&e),
                    "呼ぶ先に聞けない"
                );
                Failed
            })
    }
}

/// four-keys の居場所と、呼ぶ client。
#[derive(Clone, Debug)]
pub(crate) struct FourKeys {
    /// 聞く先（`http://<host>:<port>`）。
    api: String,
    client: four_keys_client::Client,
}

impl FourKeys {
    /// `api` は聞く先（`http://<host>:<port>`）、`timeout` は 1 回の問いを待つ長さ。
    pub(crate) fn new(api: &str, timeout: Duration) -> Self {
        use four_keys_client::config;
        let config = config::Config::builder()
            .behavior_version(config::BehaviorVersion::latest())
            .endpoint_url(api)
            .http_client(http())
            .retry_config(config::retry::RetryConfig::disabled())
            .timeout_config(
                config::timeout::TimeoutConfig::builder()
                    .operation_timeout(timeout)
                    .build(),
            )
            .build();
        Self {
            api: api.to_owned(),
            client: four_keys_client::Client::from_conf(config),
        }
    }

    fn failed<E>(&self, e: &E) -> Failed
    where
        E: std::error::Error,
    {
        tracing::warn!(
            upstream = "four-keys",
            api = self.api,
            error = %four_keys_client::error::DisplayErrorContext(e),
            "呼ぶ先に聞けない"
        );
        Failed
    }

    /// `ListChanges`（`GET /api/changes`）。窓は merge の時で `from <= mergedAt < to`。repo は付けない（みな読む）。
    pub(crate) async fn changes(
        &self,
        from: DateTime,
        to: DateTime,
    ) -> Result<ListChangesOutput, Failed> {
        self.client
            .list_changes()
            .from(from)
            .to(to)
            .customize()
            .mutate_request(|request| {
                request.headers_mut().insert("host", "127.0.0.1");
            })
            .send()
            .await
            .map_err(|e| self.failed(&e))
    }

    /// `GetMetrics`（`GET /api/metrics`）。repo は付けない（みな読む）。`recorded_only` なら `recordedOnly=true` を付け、
    /// そうでなければ何も付けない（four-keys の既定: 推し量りを含む）。`withInferred` は付けない。
    pub(crate) async fn metrics(
        &self,
        from: DateTime,
        to: DateTime,
        recorded_only: bool,
    ) -> Result<GetMetricsOutput, Failed> {
        self.client
            .get_metrics()
            .from(from)
            .to(to)
            .set_recorded_only(recorded_only.then_some(true))
            .customize()
            .mutate_request(|request| {
                request.headers_mut().insert("host", "127.0.0.1");
            })
            .send()
            .await
            .map_err(|e| self.failed(&e))
    }
}
