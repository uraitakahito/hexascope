//! `GET /api/frame?table=work&from=<RFC 3339>&to=<RFC 3339>`: castlist の仕事の出来事（`ListWork`。castlist 3.1.0 から）を、
//! 受け渡しの frame（`hexascope/1`。表 `work`）にして返す、castlist の翻訳の 3 つ目の表。使用量の表（`rows.rs`）と、セッションの id で
//! 結ぶ相手（結び `usage-work`）。
//!
//! 聞かれるたびに castlist を読み、行を [`Works`] に移してから、翻訳（[`work_frame`]）に通して返す。何も覚えない。
//!
//! - `ListWork` の窓は起きた時刻の `from <= occurredAt < to`（問いの窓と同じ形）で、1 度に 31 日まで。使用量の表と同じく、期間を
//!   31 日までの窓に分け（[`windows`]）、窓ごとに、頁の印が無くなるまで頁を読む。
//! - セッションの名と圧縮の窓（ラベル `tpm.compact-window`）は、頁に付いてきたセッションから引く（頁に無いセッションは名が [`NO_NAME`]）。
//! - 読む順（1 度に 1 つ）と、その並びは、使用量の表・出来事の表と分け合う（[`crate::rows::Queue`]）。
//! - 1 頁の数・頁の上限（窓をまたいで合わせた数）・行の上限・時間の枠は、出来事の表と同じ値（[`crate::EVENTS_PAGE_SIZE`] など。
//!   どちらも使用量の表に結ぶ相手の表）。上限で切れた時は、そこまでの行に切れた印を付けて返す。1 頁も読めずに枠が尽きれば 503、
//!   castlist に聞けなければ 502（3.1.0 より前の castlist は `/api/work` を知らないので 502）。
use std::collections::HashMap;

use hexascope_core::bridge::WORK;
use hexascope_core::{
    Cut, NO_NAME, Work, Works, castlist_links, castlist_terms, compact_window, windows, work_frame,
};
use time::OffsetDateTime;
use tokio::time::Instant;

use crate::EVENTS_PAGE_SIZE;
use crate::rows::{
    Params, Refusal, Relay, bad_gateway, json, logged, smithy, text, unavailable, utc, window,
};
use crate::upstream::{Failed, required, sessions};

/// 仕事の表の答え。断る時は、その答え（400・502・503）。
pub(crate) async fn frame(relay: &Relay, params: &Params) -> axum::response::Response {
    // 枠は、問いを受けた時から数える（並んで待つ時間も、この内）。
    let started = Instant::now();
    let deadline = started + relay.events_budget;
    let (from, to) = match window(params) {
        Ok(window) => window,
        Err(refused) => return *refused,
    };
    let mut works = Works {
        from: utc(from),
        to: utc(to),
        ..Works::default()
    };
    let windows = windows(from, to);
    // 窓が無い（`from >= to`）なら、castlist を呼ばず、並びもしない。
    if windows.is_empty() {
        return answer(relay, &works);
    }
    let turn = match relay.queue.enter(deadline).await {
        Ok(turn) => turn,
        Err(Refusal::Busy) => return unavailable("errors.rows.busy"),
        Err(Refusal::Waited) => return unavailable("errors.rows.waited"),
    };
    let entered = Instant::now();
    let Ok(pages) = read(relay, &windows, deadline, &mut works).await else {
        return bad_gateway();
    };
    logged(
        WORK,
        pages,
        works.rows.len(),
        entered - started,
        entered.elapsed(),
        &works.from,
        &works.to,
        works.cut,
    );
    // 1 頁も読めずに枠が尽きた: 行が無いのでなく、読めなかった。
    if works.cut == Some(Cut::Time) && pages == 0 {
        return unavailable("errors.rows.waited");
    }
    // 読む順は、frame を JSON にし終えるまで握る（使用量と同じ）。
    let response = answer(relay, &works);
    drop(turn);
    response
}

/// 仕事の frame を JSON で返す。用語集の設定があれば、ほかの表と同じく、列の `term` を書き、link の設定があれば `links` を書く（欄 `session`。[`castlist_terms`]）。
fn answer(relay: &Relay, works: &Works) -> axum::response::Response {
    let mut frame = work_frame(works);
    if let Some(glossary) = relay.castlist_glossary.as_deref() {
        castlist_terms(&mut frame, glossary);
    }
    castlist_links(&mut frame, &relay.castlist_links);
    json(serde_json::to_vec(&frame).expect("frame は JSON にできる"))
}

/// 窓ごとに、頁の印が無くなるまで読み、行を `works` に移す。上限（頁の数・行の数・`deadline`）で止めた時は、`works.cut` に訳を
/// 入れる。返すのは、答えの返った頁の数。
async fn read(
    relay: &Relay,
    windows: &[(OffsetDateTime, OffsetDateTime)],
    deadline: Instant,
    works: &mut Works,
) -> Result<usize, Failed> {
    let castlist = relay.castlist.as_ref().ok_or(Failed)?;
    let mut pages = 0usize;
    for (from, to) in windows {
        let mut next = None;
        loop {
            // まだ読む物が在るのに、頁か行の上限に当たった。
            let left = relay.events_max_rows.saturating_sub(works.rows.len());
            if pages == relay.events_max_pages || left == 0 {
                works.cut = Some(Cut::Pages);
                return Ok(pages);
            }
            // 行の上限までの残りしか頼まない。
            let size = EVENTS_PAGE_SIZE.min(i32::try_from(left).unwrap_or(i32::MAX));
            let call = castlist.work_page(smithy(*from), smithy(*to), size, next);
            let Ok(page) = tokio::time::timeout_at(deadline, call).await else {
                works.cut = Some(Cut::Time);
                return Ok(pages);
            };
            let page = page?;
            pages += 1;
            works.as_of = Some(text(&page.as_of)?);
            // この頁のセッション → （名, 圧縮の窓）。セッションは頁ごとに付いてくるので、頁をまたいで持たない。
            let sessions: HashMap<&str, (&str, Option<&str>)> =
                sessions(page.sessions.as_deref(), page.work.len())?
                    .iter()
                    .map(|session| {
                        (
                            session.id.as_str(),
                            (session.name.as_str(), compact_window(&session.labels)),
                        )
                    })
                    .collect();
            // 頼んだより多く返った分は入れない（行の上限を守る）。
            let over = page.work.len() > left;
            for row in page.work.iter().take(left) {
                let session_id = required(row.session_id.as_deref(), "sessionId")?;
                let (name, window) = sessions.get(session_id).copied().unwrap_or((NO_NAME, None));
                works.rows.push(Work {
                    t: text(&row.occurred_at)?,
                    session_id: session_id.to_owned(),
                    session: name.to_owned(),
                    compact_window: window.map(str::to_owned),
                    key: row.key.clone(),
                    kind: row.kind.clone(),
                    verdict: row.verdict.clone(),
                    round: row.round,
                    target_kind: row.target_kind.clone(),
                });
            }
            if over {
                works.cut = Some(Cut::Pages);
                return Ok(pages);
            }
            next = page.next_token;
            if next.is_none() {
                break;
            }
        }
    }
    Ok(pages)
}
