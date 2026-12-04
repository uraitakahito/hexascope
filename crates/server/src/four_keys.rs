//! `GET /api/four-keys?from=<RFC 3339>&to=<RFC 3339>`: four-keys の変更と週の数の、素の中継。
//!
//! 聞かれるたびに four-keys を読み、画面が使う欄だけを写して返す（[`hexascope_core::FourKeys`]）。何も覚えない
//! （控えも cache も持たない）。数を束ねる・足す計算はしない（画面の側でする）。
//!
//! - 聞く先の設定（`HEXASCOPE_FOUR_KEYS_URL`）が無ければ 404。
//! - 引数の読み方は `/api/rows` と同じ（UTC のミリ秒にそろえる。期間は 366 日まで）。`from >= to` なら呼ばずに空の答え。
//! - `ListChanges`・`GetMetrics`（既定）・`GetMetrics`（`recordedOnly=true`）の 3 つを、同じ `to` で並べて読む。`from` は
//!   `GetMetrics` の 2 つには問いのまま、`ListChanges` には [`CHANGES_BEFORE`] 前に広げて渡す（`ListChanges` は merge の時で
//!   切るので、窓の前に merge して窓の内にデプロイした変更も、週のリードタイムに入れるため）。答えの `from`・`to` は問いのまま。
//!   期間は窓に分けない（中央値と段は足せないので、1 度で聞く）。どれか 1 つでも聞けなければ 502（何も返さない）。
//!   1 つが落ちれば、残りの答えは待たずに落とす（[`tokio::try_join!`]。席をすぐ空ける）。
//! - `/api/rows` の読む順（castlist の `Queue`）は使わない。別に、同時に読める問いを [`FOUR_KEYS_RUNNING`] に限り、
//!   順を待てるのは [`FOUR_KEYS_WAIT`] まで（過ぎれば 503）。1 回の問いは [`FOUR_KEYS_TIMEOUT`] で切る（送り直さない）。
//!   待つ長さと問いの長さを足しても、道の時間切れ（[`crate::REQUEST_TIMEOUT`] の 5 秒）より短い。
//! - `ListChanges` は頁送りも件数の上限も無いので、答えの変更の数を [`MAX_CHANGES`] までにし、越えた分は後ろを切って
//!   切れた印（`truncated`）を付ける。広げた分のうち、デプロイも `from` より前（かデプロイ前）の変更は先に捨て、上限は残りの数に掛かる。
use std::collections::HashMap;
use std::time::Duration;

use aws_smithy_types::DateTime;
use aws_smithy_types::date_time::Format;
use axum::extract::Query;
use axum::extract::rejection::QueryRejection;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use four_keys_client::operation::get_metrics::GetMetricsOutput;
use hexascope_core::FourKeys;
use hexascope_core::four_keys::{Change, Week};
use serde::Deserialize;
use time::OffsetDateTime;
use tokio::sync::Semaphore;

use crate::Config;
use crate::errors::{Text, reply};
use crate::rows::{MAX_RANGE_DAYS, settle, smithy, utc};
use crate::upstream::{Failed, FourKeys as Api};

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

/// `ListChanges` の `from` を、問いの `from` より前に広げる長さ（4 週）。これより長く待ってデプロイした変更は、週の
/// リードタイムに入らない。
pub const CHANGES_BEFORE: time::Duration = time::Duration::weeks(4);

/// 中継の道が持つ物。
#[derive(Debug)]
pub(crate) struct Relay {
    /// 聞く先。設定が無ければ無い。
    api: Option<Api>,
    /// 同時に読める問いの席。
    seats: Semaphore,
    wait: Duration,
    max_changes: usize,
}

impl Relay {
    /// `four_keys` は聞く先（`http://<host>:<port>`）。無ければ、この道は 404。
    pub(crate) fn new(four_keys: Option<&str>, config: &Config) -> Self {
        Self {
            api: four_keys.map(|api| Api::new(api, config.four_keys_timeout)),
            seats: Semaphore::new(FOUR_KEYS_RUNNING),
            wait: config.four_keys_wait,
            max_changes: config.max_changes,
        }
    }
}

/// 引数。
#[derive(Debug, Deserialize)]
pub(crate) struct Params {
    from: Option<String>,
    to: Option<String>,
}

fn invalid(message: &Text) -> Response {
    reply(StatusCode::BAD_REQUEST, "ValidationException", message)
}

/// `GET /api/four-keys`。
pub(crate) async fn four_keys(
    relay: &Relay,
    params: Result<Query<Params>, QueryRejection>,
) -> Response {
    let Some(api) = &relay.api else {
        return reply(
            StatusCode::NOT_FOUND,
            "NotFound",
            &Text::new("errors.fourKeys.notConfigured"),
        );
    };
    let unreadable = || invalid(&Text::new("errors.fourKeys.time"));
    let Ok(Query(params)) = params else {
        return unreadable();
    };
    let (Some(from), Some(to)) = (params.from, params.to) else {
        return invalid(&Text::new("errors.fourKeys.missing"));
    };
    let (Some(from), Some(to)) = (settle(&from), settle(&to)) else {
        return unreadable();
    };
    if to - from > time::Duration::days(MAX_RANGE_DAYS) {
        return invalid(
            &Text::new("errors.fourKeys.tooLong").with_n(MAX_RANGE_DAYS.unsigned_abs()),
        );
    }
    let mut answer = FourKeys {
        from: utc(from),
        to: utc(to),
        ..FourKeys::default()
    };
    // 期間が無い（`from >= to`）なら、four-keys を呼ばず、並びもしない。
    if from < to {
        let Ok(Ok(_seat)) = tokio::time::timeout(relay.wait, relay.seats.acquire()).await else {
            tracing::info!(reason = "errors.fourKeys.busy", path = PATH, "refused");
            return reply(
                StatusCode::SERVICE_UNAVAILABLE,
                "Unavailable",
                &Text::new("errors.fourKeys.busy"),
            );
        };
        if read(api, from, to, relay.max_changes, &mut answer)
            .await
            .is_err()
        {
            return reply(
                StatusCode::BAD_GATEWAY,
                "BadGateway",
                &Text::new("errors.fourKeys.upstream"),
            );
        }
    }
    answer.as_of = utc(OffsetDateTime::now_utc());
    let body = serde_json::to_vec(&answer).expect("答えは JSON にできる");
    (
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

/// 3 つを並べて読み、`answer` の変更と週に写す。
async fn read(
    api: &Api,
    from: OffsetDateTime,
    to: OffsetDateTime,
    max_changes: usize,
    answer: &mut FourKeys,
) -> Result<(), Failed> {
    let changes_from = smithy(from - CHANGES_BEFORE);
    let (from, to) = (smithy(from), smithy(to));
    // 最初の誤りで残りの問いを落とす（遅い答えを待たずに 502 にし、席を空ける）。
    let (changes, metrics, recorded) = tokio::try_join!(
        api.changes(changes_from, to),
        api.metrics(from, to, false),
        api.metrics(from, to, true),
    )?;

    // 広げた分（merge が from より前）のうち、デプロイも from より前（かデプロイ前）の変更は、週にも課題の点にも使えない。
    // 上限で切る前に捨てる（merge の順に並ぶので、捨てないと、使えない古い変更が窓の内の新しい変更を押し出す）。
    let usable: Vec<_> = changes
        .changes
        .iter()
        .filter(|c| {
            c.merged_at.secs() >= from.secs()
                || c.deployed_at
                    .as_ref()
                    .is_some_and(|d| d.secs() >= from.secs())
        })
        .collect();
    answer.truncated = usable.len() > max_changes;
    if answer.truncated {
        tracing::warn!(
            changes = usable.len(),
            max = max_changes,
            from = answer.from,
            to = answer.to,
            "変更を上限で切った"
        );
    }
    answer.changes = usable
        .into_iter()
        .take(max_changes)
        .map(|c| {
            Ok(Change {
                repo: c.repo.clone(),
                number: c.number,
                issue_key: c.issue_key.clone(),
                lead_time_hours: c.lead_time_hours,
                merged_at: text(&c.merged_at)?,
                deployed_at: c.deployed_at.as_ref().map(text).transpose()?,
            })
        })
        .collect::<Result<_, Failed>>()?;

    let recorded = by_week(&recorded);
    answer.weeks = metrics
        .repos
        .iter()
        .flat_map(|repo| repo.weeks.iter().map(move |week| (repo, week)))
        .map(|(repo, week)| {
            let (recorded_deployments, recorded_failed_deployments) = recorded
                .get(&(repo.repo.as_str(), week.week.as_str()))
                .copied()
                .unwrap_or_default();
            Week {
                repo: repo.repo.clone(),
                week: week.week.clone(),
                monday: week.monday.clone(),
                deployments: week.numbers.deployments,
                failed_deployments: week.numbers.failed_deployments,
                inferred_failed_deployments: week.numbers.inferred_failed_deployments,
                recorded_deployments,
                recorded_failed_deployments,
            }
        })
        .collect();
    Ok(())
}

/// 記した物だけの答えの、repo と週ごとの（デプロイ・障害が結ばれたデプロイ）。
fn by_week(recorded: &GetMetricsOutput) -> HashMap<(&str, &str), (i32, i32)> {
    recorded
        .repos
        .iter()
        .flat_map(|repo| {
            repo.weeks.iter().map(move |week| {
                (
                    (repo.repo.as_str(), week.week.as_str()),
                    (week.numbers.deployments, week.numbers.failed_deployments),
                )
            })
        })
        .collect()
}

/// four-keys の答えの時刻を、RFC 3339 の字にする。字にできない時刻（年が 4 桁に収まらない）は、読めない答え。
fn text(t: &DateTime) -> Result<String, Failed> {
    t.fmt(Format::DateTime).map_err(|e| {
        tracing::warn!(upstream = "four-keys", error = %e, "呼ぶ先の答えの時刻を読めない");
        Failed
    })
}
