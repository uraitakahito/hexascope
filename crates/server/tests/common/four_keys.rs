//! 偽の four-keys の `ListChanges`（`GET /api/changes`）と `GetMetrics`（`GET /api/metrics`）。形は four-keys の API
//! （restJson1。欄は camelCase）の答えと同じ。`recordedOnly=true` の問いには、記した物だけの答えを返す。
//! four-keys と同じく、`recordedOnly` と `withInferred` を一緒に付けた問いは 400 で断る。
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

use super::castlist::error;
use super::json as answer;

pub const HEXASCOPE: &str = "uraitakahito/hexascope";
pub const CALLBOARD: &str = "uraitakahito/callboard";

/// 変更 1 つ（ChangeLead）。`issue_key`・`deployed_at`・`lead` は無くてよい。
pub fn change(
    repo: &str,
    number: i64,
    issue_key: Option<&str>,
    merged_at: &str,
    deployed_at: Option<&str>,
    lead: Option<f64>,
) -> Value {
    let mut change = json!({
        "repo": repo, "number": number, "title": format!("変更 {number}"), "author": "uraitakahito", "isBot": false,
        "firstCommitAt": merged_at, "createdAt": merged_at, "mergedAt": merged_at,
        "mergeSha": "48b7951372605959dfb9c4a85939d6a4c1b2ede4",
    });
    if let Some(key) = issue_key {
        change["issueKey"] = json!(key);
    }
    if let Some(at) = deployed_at {
        change["deployedAt"] = json!(at);
        change["deploymentId"] = json!(format!("merge:{number}"));
    }
    if let Some(hours) = lead {
        change["leadTimeHours"] = json!(hours);
    }
    change
}

/// 週 1 つ（WeekNumbers）の数。
pub fn week(week: &str, monday: &str, deployments: i32, failed: i32, inferred: i32) -> Value {
    json!({
        "week": week, "monday": monday,
        "numbers": numbers(deployments, failed, inferred),
    })
}

fn numbers(deployments: i32, failed: i32, inferred: i32) -> Value {
    json!({
        "deployments": deployments, "failedDeployments": failed, "inferredFailedDeployments": inferred,
        "changes": 0, "recoveries": 0,
    })
}

/// repo 1 つ（RepoNumbers）。
pub fn repo(name: &str, weeks: Vec<Value>) -> Value {
    json!({
        "repo": name, "deployFrom": "merge", "weeks": weeks,
        "total": numbers(0, 0, 0), "levels": {},
    })
}

/// 偽の four-keys の答え方。
#[derive(Clone, Debug)]
pub struct Board {
    pub changes: Vec<Value>,
    /// 既定の `GetMetrics` の repos。
    pub metrics: Vec<Value>,
    /// `recordedOnly=true` の `GetMetrics` の repos。
    pub recorded: Vec<Value>,
    /// どの問いにも、答える前に待つ長さ。
    pub delay: Duration,
    /// この path（`/api/changes`・`/api/metrics`）の問いは、待たずに 500 で断る。
    pub broken: Option<&'static str>,
    /// `recordedOnly=true` の `GetMetrics` だけを、待たずに 500 で断る。
    pub broken_recorded: bool,
}

impl Board {
    pub fn new(changes: Vec<Value>, metrics: Vec<Value>, recorded: Vec<Value>) -> Self {
        Self {
            changes,
            metrics,
            recorded,
            delay: Duration::ZERO,
            broken: None,
            broken_recorded: false,
        }
    }

    pub fn slow(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn broken(mut self, path: &'static str) -> Self {
        self.broken = Some(path);
        self
    }

    pub fn broken_recorded(mut self) -> Self {
        self.broken_recorded = true;
        self
    }

    /// この問いを断るか。
    fn fails(&self, path: &str, query: &HashMap<String, String>) -> bool {
        self.broken == Some(path)
            || (self.broken_recorded
                && path == "/api/metrics"
                && query.get("recordedOnly").map(String::as_str) == Some("true"))
    }
}

/// 偽の four-keys が数えた物。
#[derive(Debug, Default)]
pub struct Gauge {
    running: AtomicUsize,
    most: AtomicUsize,
}

/// 捌いている間だけ、数えた問いを 1 つ持つ。落ちても（`try_join!` が handler ごと落としても）減らす。
struct Running(Arc<Gauge>);

impl Running {
    fn enter(gauge: Arc<Gauge>) -> Self {
        let running = gauge.running.fetch_add(1, Ordering::SeqCst) + 1;
        gauge.most.fetch_max(running, Ordering::SeqCst);
        Self(gauge)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.running.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Gauge {
    /// 同時に捌いていた問いの、いちばん多かった数。
    pub fn most(&self) -> usize {
        self.most.load(Ordering::SeqCst)
    }
}

/// `ListChanges`・`GetMetrics` を返す偽の four-keys の道。
pub fn routes(board: Board) -> (Router, Arc<Gauge>) {
    let gauge = Arc::new(Gauge::default());
    let board = Arc::new(board);
    let serve = |path: &'static str| {
        let board = board.clone();
        let gauge = gauge.clone();
        get(move |Query(query): Query<HashMap<String, String>>| {
            let board = board.clone();
            let gauge = gauge.clone();
            async move {
                let _running = Running::enter(gauge);
                // 断る問いは待たない（すぐ落ちる上流）。
                if !board.delay.is_zero() && !board.fails(path, &query) {
                    tokio::time::sleep(board.delay).await;
                }
                reply(&board, path, &query)
            }
        })
    };
    let routes = Router::new()
        .route("/api/changes", serve("/api/changes"))
        .route("/api/metrics", serve("/api/metrics"));
    (routes, gauge)
}

fn reply(board: &Board, path: &str, query: &HashMap<String, String>) -> Response {
    if board.fails(path, query) {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "InternalError", "壊れた");
    }
    let flag = |name: &str| query.get(name).map(String::as_str);
    if path == "/api/changes" {
        return answer(
            StatusCode::OK,
            &json!({ "changes": board.changes }).to_string(),
        );
    }
    if flag("recordedOnly") == Some("true") && flag("withInferred") == Some("true") {
        return error(
            StatusCode::BAD_REQUEST,
            "ValidationException",
            "recordedOnly と withInferred は一緒に書けない",
        );
    }
    let repos = if flag("recordedOnly") == Some("true") {
        &board.recorded
    } else {
        &board.metrics
    };
    let from = flag("from").unwrap_or("2026-09-07T00:00:00Z");
    let to = flag("to").unwrap_or("2026-11-30T00:00:00Z");
    answer(
        StatusCode::OK,
        &json!({ "from": from, "to": to, "repos": repos }).to_string(),
    )
}
