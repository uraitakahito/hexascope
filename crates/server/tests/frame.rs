//! `GET /api/frame?from=…&to=…`: castlist の `ListUsage` を `/api/rows` と同じ決まりで読み、受け渡しの frame（`hexascope/1`。
//! 表 `usage`）にして返す、castlist の翻訳。偽の castlist（`common/castlist.rs`）に向けて Router を直に呼ぶ。
mod common;

use std::io::{Read, Write};
use std::time::{Duration, Instant};

use axum::Router;
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::get as route;
use common::castlist::{
    BARE, Ledger, SE, TPM, as_of, error, row_at, usage_actor, usage_routes, usage_row,
};
use common::{Fake, get, refused, send, settings};
use hexascope::Config;
use hexascope::config::Settings;
use hexascope_core::frame::{Column, Explain, Frame};
use hexascope_core::{Answer, usage_frame};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

/// 解説の JSON の URL（設定 `HEXASCOPE_AGENT_DOCS_URL`）。
const DOCS: &str = "http://127.0.0.1:18899/agents.json";

/// 偽の castlist を、この行で起こす。
async fn start(ledger: Ledger) -> Fake {
    Fake::start(usage_routes(ledger).0).await
}

/// 解説の URL を設定した、偽の castlist に聞く Router。
fn with_docs(fake: &Fake) -> Router {
    hexascope::app(&Settings {
        agent_docs: Some(DOCS.to_owned()),
        ..settings(&fake.url())
    })
}

/// `/api/frame` に聞く path。
fn frame(from: &str, to: &str) -> String {
    format!("/api/frame?from={from}&to={to}")
}

/// 200 の答えを、JSON と、読んで確かめた frame にして返す。
async fn ok(app: &Router, path: &str) -> (HeaderMap, Value, Frame) {
    let (status, headers, body) = send(app, get(path)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    let json = serde_json::from_str(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
    let frame = Frame::parse(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
    (headers, json, frame)
}

/// frame の字の列。
fn texts(frame: &Frame, name: &str) -> Vec<Option<String>> {
    match &frame.columns[frame.index(name).unwrap()] {
        Column::Text(v) => v.clone(),
        other => panic!("{name} は字の列でない: {other:?}"),
    }
}

/// 席・役割・課題・手伝いの種類の違う 5 行と、そのアクター（`tests/rows.rs` の名の引き方の試験と同じ形）。
fn ledger() -> Ledger {
    Ledger::new(vec![
        usage_row(
            "u-1",
            SE,
            None,
            "2026-11-22T22:18:20.906Z",
            json!({
                "turns": 3, "inputTokens": 30, "outputTokens": 1200, "cacheReadTokens": 90000,
                "cacheWrite5mTokens": 700, "cacheWrite1hTokens": 4000, "costMicroUsd": 250000, "maxContext": 61000,
                "inputCostMicroUsd": 150, "outputCostMicroUsd": 30000, "cacheReadCostMicroUsd": 45000,
                "cacheWrite5mCostMicroUsd": 2100, "cacheWrite1hCostMicroUsd": 172750,
            }),
        ),
        usage_row(
            "u-2",
            SE,
            Some("Explore"),
            "2026-11-22T22:20:00Z",
            json!({"model": "claude-haiku-5", "costMicroUsd": 7}),
        ),
        usage_row("u-3", TPM, None, "2026-11-22T22:30:00Z", json!({})),
        usage_row("u-4", BARE, None, "2026-11-22T22:40:00Z", json!({})),
        usage_row(
            "u-5",
            TPM,
            Some("general-purpose"),
            "2026-11-22T22:50:00Z",
            json!({}),
        ),
    ])
    .actors(vec![
        // 出し手の違うアクターが、同じ名を持つ（id で分ける）。
        usage_actor(
            SE,
            "se.1",
            json!({"tpm.role": "software-engineer", "tpm.subject": "t-new"}),
        ),
        usage_actor(TPM, "se.1", json!({"tpm.role": "tpm", "tpm.key": "t-key"})),
        usage_actor(BARE, "x.1", json!({"project": "x"})),
    ])
}

const DAY: (&str, &str) = ("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");

#[tokio::test]
async fn 使用量の行を_frame_にして返す_中身は翻訳と同じ_席の_id_は_castlist_の_id_解説は設定の_url()
{
    let fake = start(ledger()).await;
    let app = with_docs(&fake);
    let (headers, json, got) = ok(&app, &frame(DAY.0, DAY.1)).await;
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
    assert_eq!(headers.get(header::CONTENT_SECURITY_POLICY), None);
    assert_eq!(json["protocol"], "hexascope/1");
    assert_eq!(json["next"], Value::Null);
    assert_eq!(json["truncated"], false);
    assert_eq!(json.get("truncatedBy"), None, "{json}");

    // 席の id の列は、castlist のアクターの id。名の列は、同じ名（se.1）でも id ごとに分かれる。
    assert_eq!(
        texts(&got, "actorId"),
        [SE, SE, TPM, BARE, TPM].map(|id| Some(id.to_owned()))
    );
    assert_eq!(
        texts(&got, "actor"),
        ["se.1", "se.1", "se.1", "x.1", "se.1"].map(|n| Some(n.to_owned()))
    );
    assert_eq!(
        got.hints.explain,
        Some(Explain {
            field: got.index("agent").unwrap(),
            docs: DOCS.to_owned(),
        })
    );
    assert_eq!(got.from, DAY.0);
    assert_eq!(got.to, DAY.1);
    assert_eq!(got.as_of, Some(as_of(0)));
    assert_eq!(got.rows(), 5);
    assert_eq!(
        json["values"][0],
        json!([
            "2026-11-22T22:18:20.906Z",
            "2026-11-22T22:20:00.000Z",
            "2026-11-22T22:30:00.000Z",
            "2026-11-22T22:40:00.000Z",
            "2026-11-22T22:50:00.000Z",
        ])
    );

    // 同じ行の `/api/rows` の答えを、翻訳に通した物と同じ（`/api/rows` は id の表を持たないので、castlist の id を足す）。
    let (status, _, body) =
        send(&app, get(&format!("/api/rows?from={}&to={}", DAY.0, DAY.1))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut answer: Answer = serde_json::from_str(&body).unwrap();
    assert!(answer.actor_ids.is_empty());
    answer.actor_ids = [SE, TPM, BARE].map(str::to_owned).to_vec();
    answer.as_of = Some(as_of(0));
    assert_eq!(got, usage_frame(&answer, Some(DOCS)));
}

#[tokio::test]
async fn 解説の_url_を設定しなければ_解説を結ばない() {
    let fake = start(ledger()).await;
    let (_, json, got) = ok(&fake.app(), &frame(DAY.0, DAY.1)).await;
    assert_eq!(got.hints.explain, None);
    assert_eq!(json["hints"].get("explain"), None, "{json}");
    assert_eq!(got.rows(), 5);
}

#[tokio::test]
async fn 始めが終わりより前でない期間は_castlist_を呼ばずに行の無い_frame() {
    let fake = start(ledger()).await;
    let app = with_docs(&fake);
    for (from, to) in [(DAY.0, DAY.0), (DAY.1, DAY.0)] {
        let (_, json, got) = ok(&app, &frame(from, to)).await;
        assert_eq!(got.rows(), 0);
        assert_eq!(got.fields.len(), 19);
        assert_eq!(json["values"], json!(vec![json!([]); 19]));
        assert_eq!((got.from.as_str(), got.to.as_str()), (from, to));
        assert_eq!(json.get("asOf"), None, "{json}");
        assert_eq!(json["truncated"], false);
    }
    assert_eq!(fake.seen().len(), 0, "{:#?}", fake.seen());
}

#[tokio::test]
async fn 引数が無い_読めない_期間が_366_日を超える問いは_400_で_castlist_を呼ばない() {
    let fake = start(ledger()).await;
    let app = fake.app();
    for (path, code) in [
        ("/api/frame".to_owned(), "errors.rows.missing"),
        (format!("/api/frame?from={}", DAY.0), "errors.rows.missing"),
        (frame("yesterday", DAY.1), "errors.rows.time"),
        (
            frame("9999-12-31T23:00:00-05:00", "9999-12-31T23:00:00-05:00"),
            "errors.rows.time",
        ),
        (
            frame("2025-11-28T00:00:00Z", "2026-11-29T00:00:00.001Z"),
            "errors.rows.tooLong",
        ),
    ] {
        let (status, headers, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        let (_, got) = refused(&headers, &body, "ValidationException");
        assert_eq!(got, code, "{path}");
    }
    assert_eq!(fake.seen().len(), 0, "{:#?}", fake.seen());
}

#[tokio::test]
async fn 前の行の中継の道_api_rows_は無い_404_で_castlist_を呼ばない() {
    let fake = start(ledger()).await;
    let app = fake.app();
    for path in [
        format!("/api/rows?from={}&to={}", DAY.0, DAY.1),
        "/api/rows".to_owned(),
    ] {
        let (status, _, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {body}");
    }
    assert_eq!(fake.seen().len(), 0, "{:#?}", fake.seen());
}

#[tokio::test]
async fn castlist_に聞けない時は_502() {
    let fake = Fake::start(Router::new().route(
        "/api/usage",
        route(|| async { error(StatusCode::INTERNAL_SERVER_ERROR, "InternalError", "壊れた") }),
    ))
    .await;
    let (status, headers, body) = send(&fake.app(), get(&frame(DAY.0, DAY.1))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    let (message, code) = refused(&headers, &body, "BadGateway");
    assert_eq!(code, "errors.upstream");
    assert_eq!(message, "castlist に聞けない");
    assert!(!body.contains("壊れた"), "{body}");
}

/// 5 行（1 頁 2 行なら 3 頁）。
fn five() -> Ledger {
    Ledger::new(
        (1..=5)
            .map(|n| row_at(&format!("u-{n}"), &format!("2026-11-22T0{n}:00:00Z")))
            .collect(),
    )
    .cap(2)
}

#[tokio::test]
async fn 頁の上限と読む全体の期限で切れると_そこまでの行に_truncated_と訳を付ける() {
    let fake = start(five()).await;
    let app = fake.app_with(Config {
        max_pages: 2,
        ..Config::default()
    });
    let (_, json, got) = ok(&app, &frame(DAY.0, DAY.1)).await;
    assert_eq!(got.rows(), 4);
    assert!(got.truncated);
    assert_eq!(json["truncatedBy"], "pages");
    assert_eq!(got.as_of, Some(as_of(1)));
    assert_eq!(json["next"], Value::Null);

    // 2 回目の問いから、答えるのに 3 秒かかる castlist。期限は 400 ms。
    let fake = start(five().slow_after(1, Duration::from_secs(3))).await;
    let app = fake.app_with(Config {
        upstream_budget: Duration::from_millis(400),
        ..Config::default()
    });
    let started = Instant::now();
    let (_, json, got) = ok(&app, &frame(DAY.0, DAY.1)).await;
    assert!(started.elapsed() < Duration::from_millis(2000));
    assert_eq!(got.rows(), 2);
    assert!(got.truncated);
    assert_eq!(json["truncatedBy"], "time");
}

#[tokio::test]
async fn 期限までに_1_頁も読めなければ_503_で_api_rows_と同じ長い時間切れ() {
    // どの問いにも 5 秒かかる castlist。期限は 300 ms。
    let fake = start(five().slow(Duration::from_secs(5))).await;
    let app = fake.app_with(Config {
        upstream_budget: Duration::from_millis(300),
        ..Config::default()
    });
    let (status, headers, body) = send(&app, get(&frame(DAY.0, DAY.1))).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (_, code) = refused(&headers, &body, "Unavailable");
    assert_eq!(code, "errors.rows.waited");

    // ほかの道の時間切れ（200 ms）を超えても切れない（`/api/rows` と同じ長さ）。
    let fake = start(five().cap(1000).slow(Duration::from_millis(600))).await;
    let app = fake.app_with(Config {
        timeout: Duration::from_millis(200),
        rows_timeout: Duration::from_secs(5),
        ..Config::default()
    });
    let (_, _, got) = ok(&app, &frame(DAY.0, DAY.1)).await;
    assert_eq!(got.rows(), 5);
}

#[tokio::test]
async fn api_rows_と_api_frame_は_castlist_を読む順を分け合う() {
    // どの問いにも 300 ms かかる castlist。
    let (routes, gauge) = usage_routes(five().cap(1000).slow(Duration::from_millis(300)));
    let fake = Fake::start(routes).await;
    let app = fake.app();
    let mut tasks = Vec::new();
    for path in [
        frame(DAY.0, DAY.1),
        format!("/api/rows?from={}&to={}", DAY.0, DAY.1),
        frame(DAY.0, DAY.1),
    ] {
        let app = app.clone();
        tasks.push(tokio::spawn(async move { send(&app, get(&path)).await }));
    }
    for task in tasks {
        let (status, _, body) = task.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    assert_eq!(gauge.most(), 1, "castlist を同時に読むのは 1 つ");
}

/// 縮めずに返った本文と、gzip で返った本文。
async fn bodies(app: &Router, path: &str) -> (Vec<u8>, Vec<u8>) {
    let mut out = Vec::new();
    for accept in [None, Some("gzip")] {
        let mut request = get(path);
        if let Some(accept) = accept {
            request
                .headers_mut()
                .insert(header::ACCEPT_ENCODING, accept.parse().unwrap());
        }
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_ENCODING)
                .map(|v| v.to_str().unwrap()),
            accept,
            "{path}"
        );
        out.push(
            response
                .into_body()
                .collect()
                .await
                .unwrap()
                .to_bytes()
                .to_vec(),
        );
    }
    let gzip = out.pop().unwrap();
    (out.pop().unwrap(), gzip)
}

fn gunzip(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(body)
        .read_to_end(&mut out)
        .expect("gzip として読める");
    out
}

fn gzip(body: &[u8]) -> usize {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(body).unwrap();
    encoder.finish().unwrap().len()
}

/// 見本の行（1 日に散らした `n` 行。席 12・モデル 3・手伝いの種類 4・数はばらつかせる）とアクター。
fn typical(n: usize) -> Ledger {
    let ids: Vec<String> = (0..12)
        .map(|i| format!("019a{i:04x}-0000-7000-8000-0000000000{i:02}"))
        .collect();
    let models = ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"];
    let agents = [None, Some("Explore"), Some("general-purpose"), Some("Plan")];
    let rows = (0..n)
        .map(|k| {
            let ms = k * 86_400_000 / n;
            let t = time::OffsetDateTime::from_unix_timestamp_nanos(
                (1_795_305_600_000 + ms as i128) * 1_000_000,
            )
            .unwrap()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
            let v = (k * 7919 % 1000) as i64;
            usage_row(
                &format!("u-{k}"),
                &ids[k % ids.len()],
                agents[k * 7 % agents.len()],
                &t,
                json!({
                    "model": models[k % models.len()], "turns": 1 + v % 9,
                    "inputTokens": 10 + v * 3, "outputTokens": 200 + v * 41, "cacheReadTokens": 40_000 + v * 997,
                    "cacheWrite5mTokens": 0, "cacheWrite1hTokens": 1_000 + v * 37, "maxContext": 60_000 + v * 151,
                    "costMicroUsd": 100_000 + v * 2_713,
                    "inputCostMicroUsd": 50 + v, "outputCostMicroUsd": 20_000 + v * 1_000,
                    "cacheReadCostMicroUsd": 30_000 + v * 700, "cacheWrite5mCostMicroUsd": 0,
                    "cacheWrite1hCostMicroUsd": 49_950 + v * 1_012,
                }),
            )
        })
        .collect();
    let actors = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            usage_actor(
                id,
                &format!("t-uh{i}-swe.1"),
                json!({"tpm.role": "software-engineer", "tpm.subject": format!("t-uh{i}")}),
            )
        })
        .collect();
    Ledger::new(rows).actors(actors)
}

/// 答えの大きさの見積もり（10 万行の上限を考えるため）。`--nocapture` で数を出す。
/// 同じ 1,000 行の `/api/rows`（名を番号にした形）と `/api/frame`（名を行ごとに書く形）を、縮めない大きさと gzip の大きさで比べる。
#[tokio::test]
async fn 答えの大きさ_1000_行の_frame_と_api_rows_を比べる() {
    let fake = start(typical(1000)).await;
    let app = with_docs(&fake);
    let (from, to) = ("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");
    let (frame_raw, frame_gz) = bodies(&app, &frame(from, to)).await;
    let (rows_raw, rows_gz) = bodies(&app, &format!("/api/rows?from={from}&to={to}")).await;
    // 縮めた本文を戻すと、縮めない本文と同じ（castlist に聞くたびに `asOf` だけが変わるので、そこはそろえて比べる）。
    let unchanged = |raw: &[u8], gz: &[u8]| {
        let mut raw: Value = serde_json::from_slice(raw).unwrap();
        let mut gz: Value = serde_json::from_slice(&gunzip(gz)).unwrap();
        raw["asOf"] = Value::Null;
        gz["asOf"] = Value::Null;
        assert_eq!(raw, gz);
    };
    unchanged(&frame_raw, &frame_gz);
    unchanged(&rows_raw, &rows_gz);
    let got = Frame::parse(std::str::from_utf8(&frame_raw).unwrap()).unwrap();
    assert_eq!(got.rows(), 1000);
    let answer: Value = serde_json::from_slice(&rows_raw).unwrap();
    assert_eq!(answer["rows"]["t"].as_array().unwrap().len(), 1000);

    let (fr, fg, rr, rg) = (
        frame_raw.len(),
        frame_gz.len(),
        rows_raw.len(),
        rows_gz.len(),
    );
    eprintln!(
        "1,000 行: /api/frame {fr} byte（gzip {fg}）・/api/rows {rr} byte（gzip {rg}）・比 {:.2}（gzip {:.2}）・gzip の水準 6 で縮め直すと frame {}・rows {}",
        fr as f64 / rr as f64,
        fg as f64 / rg as f64,
        gzip(&frame_raw),
        gzip(&rows_raw),
    );
    // frame は名を行ごとに書くので大きいが、gzip ではほぼ縮む（上限の目安: 縮めない形で 4 倍・gzip で 2 倍まで）。
    assert!(fr < rr * 4, "{fr} {rr}");
    assert!(fg < rg * 2, "{fg} {rg}");
}
