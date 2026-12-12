//! `GET /api/frame?from=<RFC 3339>&to=<RFC 3339>`: castlist の使用量の行（`ListUsage`）を、受け渡しの frame（`hexascope/1`。
//! 表 `usage`）にして返す、castlist の翻訳。`&table=events` なら、castlist の出来事（`ListEvents`）を表 `events` にして返す
//! （`events.rs`）。`&table=work` なら、castlist の仕事の出来事（`ListWork`）を表 `work` にして返す（`work.rs`）。
//!
//! 聞かれるたびに castlist を読み（[`collect`]）、小さな形（列ごとの配列。[`hexascope_core::Answer`]）にしてから、翻訳
//! （[`hexascope_core::usage_frame`]）に通して返す。何も覚えない（控えも cache も持たない）。
//!
//! - 期間 `[from, to)` を、castlist が 1 度に受ける長さ（31 日）までの窓に分け、窓ごとに、頁の印が無くなるまで頁を読む。
//!   頁を受けたら、その場で列に移し、元の行は持たない。
//! - 額の内訳（castlist 2.3.0 から）の無い行は、列に移さない（frame に入らない）。
//! - castlist を読むのは 1 度に 1 つ（[`Queue`]。使用量の表・出来事の表・仕事の表で 1 つ）。後の問いは並んで待ち、待ちが [`MAX_WAITING`] を
//!   超えたら、すぐ断る。
//! - 読む量と時間に上限を置く（下の定数）。上限で切れた時は、そこまでの行に、切れた印を付けて返す（黙って欠けない）。
//!   1 頁も読めずに期限が来た時は、503（行が無いのでなく、読めなかった）。
//! - castlist に聞けなかった時は 502。途中まで読めていても、行は返さない（どこが欠けたかを言えないので）。
//! - castlist を読み終えたら、表・頁の数・行の数・並んで待った長さ・読んだ長さを記録に 1 行残す（[`logged`]。castlist への重さを測る）。
//!
//! 引数 `source` が castlist でない名なら、ここでは読まず、外のデータソースの中継（`sources.rs`）に渡す。設定 `HEXASCOPE_SOURCES` に
//! 名 `castlist` が在れば、castlist の問い（`source` が無い・`castlist`）も中継に渡す（ここの翻訳は使わない）。castlist の知らない表は 404。
use std::sync::Arc;
use std::time::Duration;

use aws_smithy_types::DateTime;
use aws_smithy_types::date_time::Format;
use axum::body::Body;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use castlist_client::types::Usage;
use hexascope_core::bridge::{EVENTS, USAGE, WORK};
use hexascope_core::frame::slug;
use hexascope_core::{
    Answer, Builder, CastlistLinks, Costs, Cut, Meta, Row, Session, castlist_links, castlist_terms,
    usage_frame, windows,
};
use serde::Deserialize;
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::Instant;

use crate::Config;
use crate::config::{CASTLIST_SOURCE, Settings};
use crate::errors::{Text, reply};
use crate::sources::Sources;
use crate::upstream::{Castlist, Failed, required, sessions};

/// frame の道の path。
pub(crate) const PATH: &str = "/api/frame";

/// 1 頁の行の数。castlist の `ListUsage` が 1 頁に返す上限（既定は 100 なので、必ず付けて聞く。聞く回数を減らすため）。
pub const PAGE_SIZE: i32 = 1000;

/// 1 つの問いで読む頁の上限（窓をまたいで合わせた数）。行は多くて [`PAGE_SIZE`] × これ（10 万行）で、答えを組む memory と、
/// 画面が 1 度に受ける大きさを、ここで抑える。越える分は読まず、切れた印（`truncatedBy: "pages"`）を付ける。
pub const MAX_PAGES: usize = 100;

/// castlist への 1 回の問い（1 頁）を待つ長さ。過ぎれば、castlist が答えないと見て 502。
pub const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(3);

/// castlist を読む全体（並んで待つ時間と、どの頁も合わせて）にかけてよい長さ。この道の自分の時間切れ（[`crate::ROWS_TIMEOUT`]）
/// より短くする（守りの層の時間切れより先に、読めた所までを、切れた印（`truncatedBy: "time"`）を付けて返すため）。
pub const UPSTREAM_BUDGET: Duration = Duration::from_secs(15);

/// 読む順を並んで待てる問いの数。これを超えた問いは、並ばせずに 503 で断る（1 つが長くて 15 秒かかるので、
/// 並びを伸ばすと、後ろの問いは待つだけで期限が来る）。
pub const MAX_WAITING: usize = 4;

/// 1 度に聞ける期間の上限（日）。うるう年の 1 年。越える問いは 400（窓は多くて 12 個）。
pub const MAX_RANGE_DAYS: i64 = 366;

/// 出来事の表（`?table=events`）の 1 頁の数。castlist の `ListEvents` が受ける上限（`maxResults` は 1〜1000。既定は 100 なので、
/// 必ず付けて聞く）。頁ごとに castlist は検索を 1 度走らせるので、大きい頁で聞く回数を減らす。
pub const EVENTS_PAGE_SIZE: i32 = 1000;

/// 出来事の表で、1 つの問いで読む頁の上限。castlist に投げる検索の数を、1 つの問いで 20 までに抑える（出来事の表は、使用量の表に
/// 結ぶ相手で、使用量の 100 頁より小さくてよい）。越える分は読まず、切れた印（`truncatedBy: "pages"`）を付ける。
pub const EVENTS_MAX_PAGES: usize = 20;

/// 出来事の表の行の上限（[`EVENTS_PAGE_SIZE`] × [`EVENTS_MAX_PAGES`]）。castlist が頁をどう切っても、答えと memory をここで抑える
/// （頁ごとに、残りの数までしか頼まない）。越える分が在れば、切れた印（`truncatedBy: "pages"`。画面が読む訳の語）を付ける。
pub const EVENTS_MAX_ROWS: usize = 20_000;

/// 出来事の表を読む全体（並んで待つ時間と、どの頁も合わせて）にかけてよい長さ。使用量の枠（[`UPSTREAM_BUDGET`]）とは別に、
/// 短く持つ: castlist を読む順は使用量と分け合うので、出来事の表が順を握る長さを抑え、後ろに並んだ使用量の問いに、自分の枠の
/// 2/3（10 秒）を残す。越えれば、そこまでの行に切れた印（`truncatedBy: "time"`）を付ける。
pub const EVENTS_BUDGET: Duration = Duration::from_secs(5);

/// 読む順を待つのを、断った訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// 並びが一杯。
    Busy,
    /// 期限までに、順が回ってこなかった。
    Waited,
}

/// castlist（と、外のデータソースみなで 1 つ。`sources.rs`）を読む順（1 度に 1 つ）と、その並び。
#[derive(Debug)]
pub(crate) struct Queue {
    /// 読んでいる 1 つと、並んで待つ物の枠。
    slots: Arc<Semaphore>,
    /// 読む順（1 つだけ。待つ物は、並んだ順に通る）。
    gate: Arc<Semaphore>,
}

/// 読む順が来た印。落とすと、次の問いに順が回る（並びを借りないので、答えの本文に持たせて、流し終えるまで握れる）。
#[derive(Debug)]
pub(crate) struct Turn {
    _slot: OwnedSemaphorePermit,
    _gate: OwnedSemaphorePermit,
}

impl Queue {
    /// 読むのは 1 度に 1 つ。`waiting` 個まで並んで待てる。
    pub(crate) fn new(waiting: usize) -> Self {
        Self {
            slots: Arc::new(Semaphore::new(1 + waiting)),
            gate: Arc::new(Semaphore::new(1)),
        }
    }

    /// 読む順を待つ。並びが一杯なら、待たずに断る。`deadline` までに順が来なければ、断る。
    /// 待っている間に問いが捨てられれば（送り手が切った・時間切れ）、枠は空く。
    pub(crate) async fn enter(&self, deadline: Instant) -> Result<Turn, Refusal> {
        let slot = self
            .slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| Refusal::Busy)?;
        match tokio::time::timeout_at(deadline, self.gate.clone().acquire_owned()).await {
            Ok(Ok(gate)) => Ok(Turn {
                _slot: slot,
                _gate: gate,
            }),
            // 期限が来た（閉じた semaphore の誤りは、閉じないので起きない）。
            _ => Err(Refusal::Waited),
        }
    }
}

/// frame の道が持つ物。
#[derive(Debug)]
pub(crate) struct Relay {
    /// 組み込みの翻訳が読む castlist。無いのは、名 `castlist` を外のデータソースに書いた時だけ（その時、組み込みの翻訳は使わない）。
    pub(crate) castlist: Option<Castlist>,
    /// castlist を読む順（使用量の表・出来事の表・仕事の表で 1 つ）。
    pub(crate) queue: Queue,
    budget: Duration,
    max_pages: usize,
    /// 出来事の表（と仕事の表）を読む全体にかけてよい長さ（[`EVENTS_BUDGET`]）。
    pub(crate) events_budget: Duration,
    /// 出来事の表（と仕事の表）の頁の上限（[`EVENTS_MAX_PAGES`]）。
    pub(crate) events_max_pages: usize,
    /// 出来事の表（と仕事の表）の行の上限（[`EVENTS_MAX_ROWS`]）。
    pub(crate) events_max_rows: usize,
    /// agent type の解説の JSON の URL（設定 `HEXASCOPE_AGENT_DOCS_URL`）。frame の `hints.explain` に書く。
    agent_docs: Option<String>,
    /// castlist の列を説明する用語集の道具の URL（設定 `HEXASCOPE_CASTLIST_GLOSSARY_URL`）。列の `term` を書く。
    pub(crate) castlist_glossary: Option<String>,
    /// castlist の列の値からの link（設定 `HEXASCOPE_CASTLIST_LINKS`）。列の `links` を書く。
    pub(crate) castlist_links: CastlistLinks,
    /// 外のデータソース（設定 `HEXASCOPE_SOURCES`）。`?source=<名>` の問いを中継する。
    pub(crate) sources: Sources,
}

impl Relay {
    /// 聞く先（`http://<host>:<port>`）と解説の URL は `settings` から。
    pub(crate) fn new(settings: &Settings, config: &Config) -> Self {
        Self {
            castlist: settings
                .castlist
                .as_deref()
                .map(|api| Castlist::new(api, config.upstream_timeout)),
            queue: Queue::new(MAX_WAITING),
            budget: config.upstream_budget,
            max_pages: config.max_pages,
            events_budget: config.events_budget,
            events_max_pages: config.events_max_pages,
            events_max_rows: config.events_max_rows,
            agent_docs: settings.agent_docs.clone(),
            castlist_glossary: settings.castlist_glossary.clone(),
            castlist_links: settings.castlist_links.clone(),
            sources: Sources::new(settings, config),
        }
    }
}

/// 引数。`source` が無ければ `castlist`。名が外のデータソース（設定 `HEXASCOPE_SOURCES`）に在れば、その中継（`table`・`next` をデータソースに
/// 渡す）。`castlist` が外のデータソースに無ければ、castlist の翻訳（`table` は表を選ぶ。無ければ使用量。`next` は読まない: 1 度の答えで
/// 読み切る）。
#[derive(Debug, Deserialize)]
pub(crate) struct Params {
    from: Option<String>,
    to: Option<String>,
    source: Option<String>,
    pub(crate) table: Option<String>,
    pub(crate) next: Option<String>,
}

pub(crate) fn invalid(message: &Text) -> Response {
    reply(StatusCode::BAD_REQUEST, "ValidationException", message)
}

pub(crate) fn unavailable(key: &'static str) -> Response {
    tracing::info!(reason = key, path = PATH, "refused");
    reply(
        StatusCode::SERVICE_UNAVAILABLE,
        "Unavailable",
        &Text::new(key),
    )
}

pub(crate) fn bad_gateway() -> Response {
    reply(
        StatusCode::BAD_GATEWAY,
        "BadGateway",
        &Text::new("errors.upstream"),
    )
}

/// 引数の時刻を読み、UTC のミリ秒にそろえる。読めない字・UTC に直せない時刻・RFC 3339 の字にできない年（0 より前・9999 より後）は `None`。
///
/// - 読めた時刻でも、UTC に直すと時刻の型の端を越える物が在る（`9999-12-31T23:00:00-05:00`）。そのまま直すと panic するので、
///   ここで確かめて断る（release の binary は panic で process ごと落ちる）。
/// - castlist は、ミリ秒より下を切って比べる。切らずに送ると、答えに書く期間と、castlist が見た窓がずれる。
pub(crate) fn settle(text: &str) -> Option<OffsetDateTime> {
    let t = OffsetDateTime::parse(text, &Rfc3339)
        .ok()?
        .checked_to_offset(UtcOffset::UTC)?;
    let t = t
        .replace_nanosecond(u32::from(t.millisecond()) * 1_000_000)
        .ok()?;
    t.format(&Rfc3339).is_ok().then_some(t)
}

/// [`settle`] を通った時刻を、RFC 3339 の字にする（UTC で、字にできる年なので、失敗しない）。
pub(crate) fn utc(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

/// castlist に渡す時刻。
pub(crate) fn smithy(t: OffsetDateTime) -> DateTime {
    DateTime::from_secs_and_nanos(t.unix_timestamp(), t.nanosecond())
}

/// castlist の答えの時刻を、RFC 3339 の字にする。字にできない時刻（年が 4 桁に収まらない）は、読めない答え。
pub(crate) fn text(t: &DateTime) -> Result<String, Failed> {
    t.fmt(Format::DateTime).map_err(|e| {
        tracing::warn!(upstream = "castlist", error = %e, "呼ぶ先の答えの時刻を読めない");
        Failed
    })
}

/// `GET /api/frame`。
pub(crate) async fn frame(
    State(relay): State<Arc<Relay>>,
    params: Result<Query<Params>, QueryRejection>,
) -> Response {
    let Ok(Query(params)) = params else {
        return invalid(&Text::new("errors.rows.time"));
    };
    // 名 castlist を外のデータソースに書いてあれば、castlist も中継で読む（組み込みの翻訳は使わない）。
    let name = params.source.as_deref().unwrap_or(CASTLIST_SOURCE);
    if name != CASTLIST_SOURCE || relay.sources.has(CASTLIST_SOURCE) {
        return relay.sources.relay(name, &params).await;
    }
    match params.table.as_deref() {
        None | Some(USAGE) => usage(&relay, &params).await,
        Some(EVENTS) => crate::events::frame(&relay, &params).await,
        Some(WORK) => crate::work::frame(&relay, &params).await,
        // 形の悪い名は、外のデータソースの中継と同じ 400。
        Some(table) if !slug(table) => invalid(&Text::new("errors.source.table")),
        // 知らない表は、知らないデータソースと同じ形の 404（castlist に聞かない）。
        Some(_) => reply(
            StatusCode::NOT_FOUND,
            "NotFound",
            &Text::new("errors.table.unknown"),
        ),
    }
}

/// 使用量の表（`table` が無いか `usage`）。
async fn usage(relay: &Relay, params: &Params) -> Response {
    let (answer, turn) = match collect(relay, params).await {
        Ok(read) => read,
        Err(refused) => return *refused,
    };
    let mut frame = usage_frame(&answer, relay.agent_docs.as_deref());
    if let Some(glossary) = &relay.castlist_glossary {
        castlist_terms(&mut frame, glossary);
    }
    castlist_links(&mut frame, &relay.castlist_links);
    drop(answer);
    let body = serde_json::to_vec(&frame).expect("frame は JSON にできる");
    // 読む順は、frame を JSON にし終えるまで握る（列と JSON を、同時に 2 つの問いの分は持たない）。
    drop(frame);
    drop(turn);
    json(body)
}

/// castlist を読み終えた時の記録の 1 行（`castlist を読んだ`）: 表・答えの返った頁の数・frame の行の数・並んで待った長さ・
/// castlist を読んだ長さ（ms）・期間・切れた訳（無ければ `-`）。8804 の castlist への重さは、この行で測る。
#[allow(clippy::too_many_arguments)]
pub(crate) fn logged(
    table: &str,
    pages: usize,
    rows: usize,
    wait: Duration,
    read: Duration,
    from: &str,
    to: &str,
    cut: Option<Cut>,
) {
    let cut = match cut {
        None => "-",
        Some(Cut::Pages) => "pages",
        Some(Cut::Time) => "time",
        Some(Cut::Size) => "size",
    };
    tracing::info!(
        table = %table,
        pages,
        rows,
        wait_ms = wait.as_millis() as u64,
        read_ms = read.as_millis() as u64,
        from = %from,
        to = %to,
        truncated_by = %cut,
        path = PATH,
        "castlist を読んだ"
    );
}

/// JSON の答え（控えさせない）。`Accept-Encoding: gzip` の問いには、縮める層が gzip にする。
pub(crate) fn json(body: impl Into<Body>) -> Response {
    (
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body.into(),
    )
        .into_response()
}

/// 引数の期間 `[from, to)` を確かめ、UTC のミリ秒にそろえる（castlist の翻訳と外のデータソースの中継で同じ）。
/// 断る時は、その答え（400。大きいので箱に入れる）。
pub(crate) fn window(params: &Params) -> Result<(OffsetDateTime, OffsetDateTime), Box<Response>> {
    let (Some(from), Some(to)) = (params.from.as_deref(), params.to.as_deref()) else {
        return Err(Box::new(invalid(&Text::new("errors.rows.missing"))));
    };
    let (Some(from), Some(to)) = (settle(from), settle(to)) else {
        return Err(Box::new(invalid(&Text::new("errors.rows.time"))));
    };
    if to - from > time::Duration::days(MAX_RANGE_DAYS) {
        return Err(Box::new(invalid(
            &Text::new("errors.rows.tooLong").with_n(MAX_RANGE_DAYS.unsigned_abs()),
        )));
    }
    Ok((from, to))
}

/// 引数を確かめ、読む順を待って castlist を読み、答えにする。読む順（読んだ時は在る）は返し、呼ぶ側が答えを JSON にし終えるまで握る。
/// 断る時は、その答え（400・502・503。大きいので箱に入れる）。
async fn collect(relay: &Relay, params: &Params) -> Result<(Answer, Option<Turn>), Box<Response>> {
    // 期限は、問いを受けた時から数える（並んで待つ時間も、この内）。
    let started = Instant::now();
    let deadline = started + relay.budget;
    let (from, to) = window(params)?;

    let windows = windows(from, to);
    let mut builder = Builder::new();
    let mut meta = Meta {
        from: utc(from),
        to: utc(to),
        ..Meta::default()
    };
    // 窓が無い（`from >= to`）なら、castlist を呼ばず、並びもしない。
    let turn = if windows.is_empty() {
        None
    } else {
        match relay.queue.enter(deadline).await {
            Ok(turn) => Some(turn),
            Err(Refusal::Busy) => return Err(Box::new(unavailable("errors.rows.busy"))),
            Err(Refusal::Waited) => return Err(Box::new(unavailable("errors.rows.waited"))),
        }
    };
    if turn.is_some() {
        let entered = Instant::now();
        if read(relay, &windows, deadline, &mut builder, &mut meta)
            .await
            .is_err()
        {
            return Err(Box::new(bad_gateway()));
        }
        logged(
            USAGE,
            meta.castlist_calls as usize,
            builder.len(),
            entered - started,
            entered.elapsed(),
            &meta.from,
            &meta.to,
            meta.cut,
        );
        // 1 頁も読めずに期限が来た（並んで待つ内に期限を使った）。行が無いのでなく、読めなかったので、
        // 「途中まで」の空の答えにしない。
        if meta.cut == Some(Cut::Time) && meta.castlist_calls == 0 {
            return Err(Box::new(unavailable("errors.rows.waited")));
        }
        if let Some(cut) = meta.cut {
            tracing::warn!(
                ?cut,
                rows = builder.len(),
                calls = meta.castlist_calls,
                from = meta.from,
                to = meta.to,
                path = PATH,
                "行を途中で切った"
            );
        }
    }
    Ok((builder.finish(meta), turn))
}

/// 窓ごとに、頁の印が無くなるまで読み、行を `builder` に移す。上限（頁の数・`deadline`）で止めた時は、`meta.cut` に訳を入れる。
async fn read(
    relay: &Relay,
    windows: &[(OffsetDateTime, OffsetDateTime)],
    deadline: Instant,
    builder: &mut Builder,
    meta: &mut Meta,
) -> Result<(), Failed> {
    let castlist = relay.castlist.as_ref().ok_or(Failed)?;
    let mut calls = 0usize;
    for (from, to) in windows {
        let mut next = None;
        loop {
            // まだ読む物が在るのに、頁の上限に当たった。
            if calls == relay.max_pages {
                meta.cut = Some(Cut::Pages);
                return Ok(());
            }
            let call = castlist.usage_page(smithy(*from), smithy(*to), PAGE_SIZE, next);
            let Ok(page) = tokio::time::timeout_at(deadline, call).await else {
                meta.cut = Some(Cut::Time);
                return Ok(());
            };
            let page = page?;
            calls += 1;
            meta.castlist_calls = u32::try_from(calls).unwrap_or(u32::MAX);
            meta.as_of = Some(text(&page.as_of)?);
            let sessions: Vec<Session> = sessions(page.sessions.as_deref(), page.usage.len())?
                .iter()
                .map(|session| Session {
                    id: &session.id,
                    name: &session.name,
                    labels: &session.labels,
                })
                .collect();
            let mut rows = Vec::with_capacity(page.usage.len());
            for row in &page.usage {
                rows.push(Row {
                    session_id: required(row.session_id.as_deref(), "sessionId")?,
                    model: &row.model,
                    agent: row.agent.as_deref(),
                    t: text(&row.to_at)?,
                    cost_micro_usd: row.cost_micro_usd,
                    input_tokens: row.input_tokens,
                    output_tokens: row.output_tokens,
                    cache_read_tokens: row.cache_read_tokens,
                    cache_write_5m_tokens: row.cache_write5m_tokens,
                    cache_write_1h_tokens: row.cache_write1h_tokens,
                    api_request_count: row.api_request_count,
                    peak_total_input_tokens: row.peak_total_input_tokens,
                    total_input_tokens: row.total_input_tokens,
                    costs: costs(row),
                });
            }
            builder.page(rows, &sessions);
            // 頁（castlist の行）は、ここで捨てる。
            next = page.next_token;
            if next.is_none() {
                break;
            }
        }
    }
    Ok(())
}

/// 行の額の内訳。5 つみな在る時だけ在る（castlist は、5 つみな付けるか、みな付けないかで受ける。2.3.0 より前に送った行には無い）。
fn costs(row: &Usage) -> Option<Costs> {
    Some(Costs {
        input: row.input_cost_micro_usd?,
        output: row.output_cost_micro_usd?,
        cache_read: row.cache_read_cost_micro_usd?,
        cache_write_5m: row.cache_write5m_cost_micro_usd?,
        cache_write_1h: row.cache_write1h_cost_micro_usd?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soon(ms: u64) -> Instant {
        Instant::now() + Duration::from_millis(ms)
    }

    #[tokio::test]
    async fn 読む順は_1_度に_1_つ_期限までに順が来なければ断り_空けば次が通る() {
        let queue = Queue::new(4);
        let far = soon(60_000);
        let first = queue.enter(far).await.unwrap();
        // 読んでいる物が在る間は、期限まで待って断る。
        let started = Instant::now();
        assert_eq!(queue.enter(soon(100)).await.unwrap_err(), Refusal::Waited);
        let took = started.elapsed();
        assert!(
            took >= Duration::from_millis(100) && took < Duration::from_millis(1000),
            "{took:?}"
        );
        // 断られた物は、枠も順も残さない: 読んでいた物が退けば、次の物がすぐ通る。
        drop(first);
        let second = queue.enter(soon(100)).await.unwrap();
        drop(second);
    }

    #[tokio::test]
    async fn 並びが一杯なら_待たずに断り_並んだ物は並んだ順に通る() {
        let queue = std::sync::Arc::new(Queue::new(4));
        let far = soon(60_000);
        let first = queue.enter(far).await.unwrap();
        // 4 つが並んで待つ。通った順を残す。
        let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut waiting = Vec::new();
        for n in 0..4 {
            let (queue, order) = (queue.clone(), order.clone());
            waiting.push(tokio::spawn(async move {
                let turn = queue.enter(far).await.unwrap();
                order.lock().unwrap().push(n);
                tokio::time::sleep(Duration::from_millis(10)).await;
                drop(turn);
            }));
            // 並ぶ順を決める。
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(order.lock().unwrap().is_empty());
        // 5 つ目は、期限が先でも、待たずに断る。
        let started = Instant::now();
        assert_eq!(queue.enter(far).await.unwrap_err(), Refusal::Busy);
        assert!(started.elapsed() < Duration::from_millis(50));
        drop(first);
        for task in waiting {
            task.await.unwrap();
        }
        assert_eq!(*order.lock().unwrap(), [0, 1, 2, 3]);
        // 並びが空けば、また並べる。
        queue.enter(soon(100)).await.unwrap();
    }
}
