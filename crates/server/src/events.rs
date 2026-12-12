//! `GET /api/frame?table=events&from=<RFC 3339>&to=<RFC 3339>`: castlist の出来事（`ListEvents`）を、受け渡しの frame
//! （`hexascope/1`。表 `events`）にして返す、castlist の翻訳の 2 つ目の表。使用量の表（`rows.rs`）と、セッションの id で結ぶ相手。
//!
//! 聞かれるたびに castlist を読み、行を [`Events`] に移してから、翻訳（[`events_frame`]）に通して返す。何も覚えない。
//!
//! - `ListEvents` の窓は受けた時刻の両端を含む（`from <= receivedAt <= to`）。castlist はミリ秒で比べるので、終わりを `to` の
//!   1 ms 前にして聞き、問いの窓 `[from, to)` にそろえる。窓の長さに上限は無いので、期間を分けずに 1 つの窓で聞く。
//! - 読む順（1 度に 1 つ）と、その並びは、使用量の表と分け合う（[`crate::rows::Queue`]）。同時に castlist を読むのは 1 つのまま。
//! - 1 頁の数・頁の上限・行の上限・時間の枠は、使用量とは別の物（[`crate::EVENTS_PAGE_SIZE`] など）。上限で切れた時は、そこまでの行に
//!   切れた印を付けて返す。1 頁も読めずに枠が尽きれば 503、castlist に聞けなければ 502（使用量と同じ）。
use hexascope_core::bridge::EVENTS;
use hexascope_core::{Cut, Event, Events, castlist_links, castlist_terms, events_frame};
use time::OffsetDateTime;
use tokio::time::Instant;

use crate::EVENTS_PAGE_SIZE;
use crate::rows::{
    Params, Refusal, Relay, bad_gateway, json, logged, smithy, text, unavailable, utc, window,
};
use crate::upstream::{Failed, required};

/// 出来事の表の答え。断る時は、その答え（400・502・503）。
pub(crate) async fn frame(relay: &Relay, params: &Params) -> axum::response::Response {
    // 枠は、問いを受けた時から数える（並んで待つ時間も、この内）。
    let started = Instant::now();
    let deadline = started + relay.events_budget;
    let (from, to) = match window(params) {
        Ok(window) => window,
        Err(refused) => return *refused,
    };
    let mut events = Events {
        from: utc(from),
        to: utc(to),
        ..Events::default()
    };
    // 窓が無い（`from >= to`）なら、castlist を呼ばず、並びもしない。
    if from >= to {
        return answer(relay, &events);
    }
    let turn = match relay.queue.enter(deadline).await {
        Ok(turn) => turn,
        Err(Refusal::Busy) => return unavailable("errors.rows.busy"),
        Err(Refusal::Waited) => return unavailable("errors.rows.waited"),
    };
    let entered = Instant::now();
    let Ok(pages) = read(relay, from, to, deadline, &mut events).await else {
        return bad_gateway();
    };
    logged(
        EVENTS,
        pages,
        events.rows.len(),
        entered - started,
        entered.elapsed(),
        &events.from,
        &events.to,
        events.cut,
    );
    // 1 頁も読めずに枠が尽きた: 行が無いのでなく、読めなかった。
    if events.cut == Some(Cut::Time) && pages == 0 {
        return unavailable("errors.rows.waited");
    }
    // 読む順は、frame を JSON にし終えるまで握る（使用量と同じ）。
    let response = answer(relay, &events);
    drop(turn);
    response
}

/// 出来事の frame を JSON で返す。用語集の設定があれば、使用量の表と同じく、列の `term` を書き、link の設定があれば `links` を書く（欄 `session` など。[`castlist_terms`]）。
fn answer(relay: &Relay, events: &Events) -> axum::response::Response {
    let mut frame = events_frame(events);
    if let Some(glossary) = relay.castlist_glossary.as_deref() {
        castlist_terms(&mut frame, glossary);
    }
    castlist_links(&mut frame, &relay.castlist_links);
    json(serde_json::to_vec(&frame).expect("frame は JSON にできる"))
}

/// 頁の印が無くなるまで読み、行を `events` に移す。上限（頁の数・行の数・`deadline`）で止めた時は、`events.cut` に訳を入れる。
/// 返すのは、答えの返った頁の数。
async fn read(
    relay: &Relay,
    from: OffsetDateTime,
    to: OffsetDateTime,
    deadline: Instant,
    events: &mut Events,
) -> Result<usize, Failed> {
    let castlist = relay.castlist.as_ref().ok_or(Failed)?;
    let last = to - time::Duration::milliseconds(1);
    let mut pages = 0usize;
    let mut next = None;
    loop {
        // まだ読む物が在るのに、頁か行の上限に当たった。
        let left = relay.events_max_rows.saturating_sub(events.rows.len());
        if pages == relay.events_max_pages || left == 0 {
            events.cut = Some(Cut::Pages);
            return Ok(pages);
        }
        // 行の上限までの残りしか頼まない。
        let size = EVENTS_PAGE_SIZE.min(i32::try_from(left).unwrap_or(i32::MAX));
        let call = castlist.events_page(smithy(from), smithy(last), size, next);
        let Ok(page) = tokio::time::timeout_at(deadline, call).await else {
            events.cut = Some(Cut::Time);
            return Ok(pages);
        };
        let page = page?;
        pages += 1;
        events.as_of = Some(text(&page.as_of)?);
        // 頼んだより多く返った分は入れない（行の上限を守る）。
        let over = page.events.len() > left;
        for row in page.events.into_iter().take(left) {
            events.rows.push(Event {
                t: text(&row.received_at)?,
                session_id: required(row.session_id, "sessionId")?,
                session: required(row.session_name, "sessionName")?,
                kind: row.r#type,
            });
        }
        if over {
            events.cut = Some(Cut::Pages);
            return Ok(pages);
        }
        next = page.next_token;
        if next.is_none() {
            return Ok(pages);
        }
    }
}
