//! 偽の castlist の `ListUsage`（`GET /api/usage`）と `ListEvents`（`GET /api/events`）と `ListWork`（`GET /api/work`）。形は
//! castlist の API（restJson1。欄は camelCase）の答えと同じで、窓（使用量は `from <= toAt < to`、出来事は `from <= receivedAt <= to`、
//! 仕事は `from <= occurredAt < to`）・頁（`maxResults`・`nextToken`）・頁ごとのセッションも、castlist と同じ決まりで答える。
//! 3 つの道は、同時に捌く数を 1 つの [`Gauge`] で数える。
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::Router;
use axum::extract::Query;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::json as answer;

pub const SE: &str = "019a0000-0000-7000-8000-000000000003";
pub const TPM: &str = "019a0000-0000-7000-8000-000000000002";
pub const BARE: &str = "019a0000-0000-7000-8000-000000000009";

/// 数の 1 行（Usage）。`agent` が在れば subagent の回。`to_at` は区間の終わりの時刻。`counts` は、既定の値に重ねる欄。
/// 額の内訳の 5 つ（castlist 2.3.0 から）は、既定で 0 で在る（無い行は [`without_costs`] で作る）。
pub fn usage_row(
    id: &str,
    session: &str,
    agent: Option<&str>,
    to_at: &str,
    counts: Value,
) -> Value {
    let mut row = json!({
        "id": id, "sessionId": session, "model": "claude-opus-5-5", "speed": "standard", "serviceTier": "standard",
        "fromAt": to_at, "toAt": to_at, "apiRequestCount": 1,
        "inputTokens": 10, "outputTokens": 20, "cacheReadTokens": 30, "cacheWrite5mTokens": 0, "cacheWrite1hTokens": 40,
        "webSearchRequests": 0, "webFetchRequests": 0, "costMicroUsd": 0, "peakTotalInputTokens": 0,
        "inputCostMicroUsd": 0, "outputCostMicroUsd": 0, "cacheReadCostMicroUsd": 0,
        "cacheWrite5mCostMicroUsd": 0, "cacheWrite1hCostMicroUsd": 0,
        "buckets": [{"bucket": 0, "apiRequestCount": 1, "costMicroUsd": 0}],
        "sentAt": to_at, "receivedAt": to_at, "clockSkew": false,
    });
    if let Some(agent) = agent {
        row["agent"] = json!(agent);
    }
    for (name, value) in counts.as_object().expect("counts は JSON の object") {
        row[name] = value.clone();
    }
    row
}

/// 額の内訳の 5 つを除いた行（castlist 2.3.0 より前に送った行）。
pub fn without_costs(mut row: Value) -> Value {
    let fields = row.as_object_mut().expect("行は JSON の object");
    for name in [
        "inputCostMicroUsd",
        "outputCostMicroUsd",
        "cacheReadCostMicroUsd",
        "cacheWrite5mCostMicroUsd",
        "cacheWrite1hCostMicroUsd",
    ] {
        fields.remove(name);
    }
    row
}

/// 既定の値の行（セッションは [`SE`]）。
pub fn row_at(id: &str, to_at: &str) -> Value {
    usage_row(id, SE, None, to_at, json!({}))
}

/// 出来事の 1 行（EventRow。出来事の欄に、セッションの名を足した物）。`received_at` は castlist が受けた時刻。
pub fn event_row(id: &str, session: &str, name: &str, kind: &str, received_at: &str) -> Value {
    json!({
        "id": id, "sessionId": session, "sessionName": name, "type": kind, "detail": {},
        "sentAt": received_at, "receivedAt": received_at, "clockSkew": false,
    })
}

/// 仕事の出来事の 1 行（Work）。`occurred_at` は起きた時刻。`more` は、種類ごとの欄（`verdict`・`round` など）。
pub fn work_row(id: &str, session: &str, kind: &str, occurred_at: &str, more: Value) -> Value {
    let mut row = json!({
        "id": id, "sessionId": session, "issuer": "tpm", "kind": kind, "occurredAt": occurred_at, "key": "t-ytmq",
        "sentAt": occurred_at, "receivedAt": occurred_at, "clockSkew": false,
    });
    for (name, value) in more.as_object().expect("more は JSON の object") {
        row[name] = value.clone();
    }
    row
}

/// 行に出てきたセッション（UsageSession・WorkSession）。
pub fn usage_session(id: &str, name: &str, labels: Value) -> Value {
    json!({"id": id, "name": name, "labels": labels})
}

/// どの問いにも、決まった本文（200）を返す偽の castlist の道 `path`（欄の欠けた答えを試す）。
pub fn fixed(path: &str, body: &Value) -> Router {
    let body = body.to_string();
    Router::new().route(
        path,
        get(move || {
            let body = body.clone();
            async move { answer(StatusCode::OK, &body) }
        }),
    )
}

pub fn error(status: StatusCode, kind: &'static str, message: &str) -> Response {
    let mut response = answer(status, &json!({ "message": message }).to_string());
    response
        .headers_mut()
        .insert("x-amzn-errortype", kind.parse().unwrap());
    response
}

/// 偽の castlist が持つ行と、答え方。
#[derive(Clone, Debug)]
pub struct Ledger {
    /// 受けた順の行。
    pub rows: Vec<Value>,
    /// 頁に付けるセッション（`sessions`）の元。既定は [`SE`]（`se.1`。ラベル無し）だけ（castlist は行のセッションをみな頁に付けるので、
    /// 既定の行（[`row_at`]）の頁が空の `sessions` にならないように）。
    pub sessions: Vec<Value>,
    /// 受けた順の出来事（`ListEvents` の行）。
    pub events: Vec<Value>,
    /// 受けた順の仕事の出来事（`ListWork` の行）。
    pub work: Vec<Value>,
    /// 1 頁の行の上限（`maxResults` とこれの小さい方で頁を切る。少ない行で頁をまたがせる）。
    pub cap: usize,
    /// `slow_from` 回目（0 から数える）より後の問いには、答える前に `delay` 待つ。
    pub delay: Duration,
    pub slow_from: usize,
}

impl Ledger {
    pub fn new(rows: Vec<Value>) -> Self {
        Self {
            rows,
            sessions: vec![usage_session(SE, "se.1", json!({}))],
            events: Vec::new(),
            work: Vec::new(),
            cap: 1000,
            delay: Duration::ZERO,
            slow_from: 0,
        }
    }

    pub fn sessions(mut self, sessions: Vec<Value>) -> Self {
        self.sessions = sessions;
        self
    }

    pub fn events(mut self, events: Vec<Value>) -> Self {
        self.events = events;
        self
    }

    pub fn work(mut self, work: Vec<Value>) -> Self {
        self.work = work;
        self
    }

    pub fn cap(mut self, cap: usize) -> Self {
        self.cap = cap;
        self
    }

    /// どの問いにも、答える前に `delay` 待つ。
    pub fn slow(self, delay: Duration) -> Self {
        self.slow_after(0, delay)
    }

    /// `from` 回目（0 から数える）より後の問いにだけ、答える前に `delay` 待つ。
    pub fn slow_after(mut self, from: usize, delay: Duration) -> Self {
        self.slow_from = from;
        self.delay = delay;
        self
    }
}

/// 偽の castlist が数えた物。
#[derive(Debug, Default)]
pub struct Gauge {
    calls: AtomicUsize,
    running: AtomicUsize,
    most: AtomicUsize,
}

impl Gauge {
    /// 同時に捌いていた問いの、いちばん多かった数。
    pub fn most(&self) -> usize {
        self.most.load(Ordering::SeqCst)
    }
}

/// 頁の印: この検索（窓の始め）と、続きの位置。castlist の印と同じく、呼ぶ側は中を読まない。
/// URL にそのまま書けない字（空白・`+`・`/`・`=`・`&`）を混ぜてある（もらったままの字が返るかを見る）。
pub fn token(from: &str, offset: usize) -> String {
    format!("{from} +/=&{offset}")
}

/// `n` 回目（0 から数える）の問いへの答えの `asOf`。
pub fn as_of(n: usize) -> String {
    format!("2026-11-30T00:00:{n:02}Z")
}

fn at(text: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(text, &Rfc3339).ok()
}

/// `ListUsage`（`GET /api/usage`）と `ListEvents`（`GET /api/events`）と `ListWork`（`GET /api/work`）を返す偽の castlist の道。
/// 遅らせ方と数え方は、3 つの道で 1 つ（何度目の問いかも、3 つの道を合わせて数える）。
pub fn usage_routes(ledger: Ledger) -> (Router, Arc<Gauge>) {
    let gauge = Arc::new(Gauge::default());
    let ledger = Arc::new(ledger);
    let route = |answer: fn(&Ledger, &HashMap<String, String>, usize) -> Response| {
        let (ledger, gauge) = (ledger.clone(), gauge.clone());
        get(move |Query(query): Query<HashMap<String, String>>| {
            let (ledger, gauge) = (ledger.clone(), gauge.clone());
            async move {
                let n = gauge.calls.fetch_add(1, Ordering::SeqCst);
                let running = gauge.running.fetch_add(1, Ordering::SeqCst) + 1;
                gauge.most.fetch_max(running, Ordering::SeqCst);
                if n >= ledger.slow_from && !ledger.delay.is_zero() {
                    tokio::time::sleep(ledger.delay).await;
                }
                let response = answer(&ledger, &query, n);
                gauge.running.fetch_sub(1, Ordering::SeqCst);
                response
            }
        })
    };
    let routes = Router::new()
        .route("/api/usage", route(page))
        .route("/api/events", route(events_page))
        .route("/api/work", route(work_page));
    (routes, gauge)
}

/// 頁の始め（`nextToken` の続きの位置。無ければ 0）。読めない印なら、その答え（400）。
fn offset(query: &HashMap<String, String>, from_text: &str) -> Result<usize, Box<Response>> {
    match query.get("nextToken") {
        None => Ok(0),
        Some(got) => got
            .rsplit_once('&')
            .and_then(|(_, n)| n.parse::<usize>().ok())
            .filter(|offset| *got == token(from_text, *offset))
            .ok_or_else(|| {
                Box::new(error(
                    StatusCode::BAD_REQUEST,
                    "ValidationException",
                    "nextToken が読めない",
                ))
            }),
    }
}

/// `ListEvents` の 1 頁。窓は受けた時刻の両端を含む（`from <= receivedAt <= to`）。窓の長さの上限は無い。
fn events_page(ledger: &Ledger, query: &HashMap<String, String>, n: usize) -> Response {
    let invalid = |why: &str| error(StatusCode::BAD_REQUEST, "ValidationException", why);
    let (Some(from_text), Some(to_text)) = (query.get("from"), query.get("to")) else {
        return invalid("この試験では from と to を付けて聞く");
    };
    let (Some(from), Some(to)) = (at(from_text), at(to_text)) else {
        return invalid("時刻が読めない");
    };
    let offset = match offset(query, from_text) {
        Ok(offset) => offset,
        Err(refused) => return *refused,
    };
    let size = query
        .get("maxResults")
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(100)
        .min(ledger.cap);
    let inside: Vec<&Value> = ledger
        .events
        .iter()
        .filter(|row| {
            let t = at(row["receivedAt"].as_str().unwrap()).unwrap();
            from <= t && t <= to
        })
        .collect();
    let rows: Vec<&Value> = inside.iter().skip(offset).take(size).copied().collect();
    let mut body = json!({"asOf": as_of(n), "events": rows});
    if offset + rows.len() < inside.len() {
        body["nextToken"] = json!(token(from_text, offset + rows.len()));
    }
    answer(StatusCode::OK, &body.to_string())
}

fn page(ledger: &Ledger, query: &HashMap<String, String>, n: usize) -> Response {
    windowed(ledger, &ledger.rows, "toAt", "usage", query, n)
}

/// `ListWork` の 1 頁。窓は起きた時刻の `from <= occurredAt < to` で、31 日まで（使用量と同じ決まり）。
fn work_page(ledger: &Ledger, query: &HashMap<String, String>, n: usize) -> Response {
    windowed(ledger, &ledger.work, "occurredAt", "work", query, n)
}

/// 窓が `from <= <at> < to`（31 日まで）で、頁に行のセッションを付ける表（使用量と仕事）の 1 頁。行は `items` の欄に置く。
fn windowed(
    ledger: &Ledger,
    all: &[Value],
    at_field: &str,
    items: &str,
    query: &HashMap<String, String>,
    n: usize,
) -> Response {
    let invalid = |why: &str| error(StatusCode::BAD_REQUEST, "ValidationException", why);
    let (Some(from_text), Some(to_text)) = (query.get("from"), query.get("to")) else {
        return invalid("from と to が要る");
    };
    let (Some(from), Some(to)) = (at(from_text), at(to_text)) else {
        return invalid("時刻が読めない");
    };
    if to - from > time::Duration::days(31) {
        return invalid("to - from は 31 日まで");
    }
    let offset = match offset(query, from_text) {
        Ok(offset) => offset,
        Err(refused) => return *refused,
    };
    let size = query
        .get("maxResults")
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(100)
        .min(ledger.cap);
    let inside: Vec<&Value> = all
        .iter()
        .filter(|row| {
            let t = at(row[at_field].as_str().unwrap()).unwrap();
            from <= t && t < to
        })
        .collect();
    let rows: Vec<&Value> = inside.iter().skip(offset).take(size).copied().collect();
    // その頁の行に出てきたセッションを 1 度ずつ（行に初めて出た順）。
    let mut sessions: Vec<&Value> = Vec::new();
    for row in &rows {
        if let Some(session) = ledger.sessions.iter().find(|s| s["id"] == row["sessionId"])
            && !sessions.iter().any(|s| s["id"] == session["id"])
        {
            sessions.push(session);
        }
    }
    let mut body = json!({"asOf": as_of(n), items: rows, "sessions": sessions});
    if offset + rows.len() < inside.len() {
        body["nextToken"] = json!(token(from_text, offset + rows.len()));
    }
    answer(StatusCode::OK, &body.to_string())
}
