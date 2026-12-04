//! `GET /api/four-keys?from=…&to=…`: four-keys の `ListChanges`・`GetMetrics`（既定）・`GetMetrics`（`recordedOnly=true`）を、
//! 聞かれるたびに並べて読み、画面が使う欄だけを写して返す中継。
//! 偽の four-keys（`common/four_keys.rs`）に向けて Router を直に呼び、答えと、偽の four-keys が受けた要求の両方を見る。
mod common;

use std::time::{Duration, Instant};

use axum::Router;
use axum::http::{HeaderMap, StatusCode, header};
use common::four_keys::{Board, CALLBOARD, HEXASCOPE, change, repo, routes, week};
use common::{Fake, four_keys_settings, get, nowhere, refused, send};
use hexascope::Config;
use serde_json::{Value, json};

/// `/api/four-keys` に聞く path。
fn path(from: &str, to: &str) -> String {
    format!("/api/four-keys?from={from}&to={to}")
}

const FROM: &str = "2026-11-23T00:00:00Z";
const TO: &str = "2026-12-07T00:00:00Z";

/// 変更 3 つ・2 つの repo の 2 週の数を持つ four-keys。記した物だけの答えには、callboard の W49 が無い。
fn board() -> Board {
    Board::new(
        vec![
            change(
                HEXASCOPE,
                54,
                Some("t-fz5e"),
                "2026-11-24T01:00:00Z",
                Some("2026-11-24T03:30:00Z"),
                Some(4.5),
            ),
            change(HEXASCOPE, 55, None, "2026-11-25T00:00:00Z", None, None),
            change(
                CALLBOARD,
                120,
                Some("AI-47"),
                "2026-12-01T09:00:00.250Z",
                Some("2026-12-01T10:00:00Z"),
                Some(1.0),
            ),
        ],
        vec![
            repo(
                CALLBOARD,
                vec![
                    week("2026-W48", "2026-11-23", 3, 1, 1),
                    week("2026-W49", "2026-11-30", 2, 0, 0),
                ],
            ),
            repo(
                HEXASCOPE,
                vec![
                    week("2026-W48", "2026-11-23", 5, 2, 1),
                    week("2026-W49", "2026-11-30", 0, 0, 0),
                ],
            ),
        ],
        vec![
            repo(CALLBOARD, vec![week("2026-W48", "2026-11-23", 2, 0, 0)]),
            repo(
                HEXASCOPE,
                vec![
                    week("2026-W48", "2026-11-23", 4, 1, 0),
                    week("2026-W49", "2026-11-30", 0, 0, 0),
                ],
            ),
        ],
    )
}

async fn start(board: Board) -> Fake {
    Fake::start(routes(board).0).await
}

/// 200 の答えを、JSON にして返す。
async fn ok(app: &Router, path: &str) -> (HeaderMap, Value) {
    let (status, headers, body) = send(app, get(path)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    let json = serde_json::from_str(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
    (headers, json)
}

#[test]
fn 一回の問いの時間切れは_4_秒以下で_待つ長さと足しても道の時間切れより短い() {
    assert!(hexascope::FOUR_KEYS_TIMEOUT <= Duration::from_secs(4));
    assert!(hexascope::FOUR_KEYS_TIMEOUT + hexascope::FOUR_KEYS_WAIT < hexascope::REQUEST_TIMEOUT);
    assert_eq!(hexascope::FOUR_KEYS_RUNNING, 2);
    assert_eq!(hexascope::MAX_CHANGES, 20_000);
}

#[tokio::test]
async fn 変更と週の数を写して返し_記した物だけの数を同じ_repo_と週に並べる() {
    let fake = start(board()).await;
    let started = Instant::now();
    let (headers, answer) = ok(&fake.four_keys_app(), &path(FROM, TO)).await;
    let took = started.elapsed();
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
    assert_eq!(answer["from"], FROM);
    assert_eq!(answer["to"], TO);
    assert_eq!(answer["truncated"], false);
    // 読んだ時刻（RFC 3339）。
    let as_of = answer["asOf"].as_str().unwrap();
    assert!(
        time::OffsetDateTime::parse(as_of, &time::format_description::well_known::Rfc3339).is_ok(),
        "{as_of}"
    );
    assert_eq!(
        answer["changes"],
        json!([
            {"repo": HEXASCOPE, "number": 54, "issueKey": "t-fz5e", "leadTimeHours": 4.5,
             "mergedAt": "2026-11-24T01:00:00Z", "deployedAt": "2026-11-24T03:30:00Z"},
            {"repo": HEXASCOPE, "number": 55, "issueKey": null, "leadTimeHours": null,
             "mergedAt": "2026-11-25T00:00:00Z", "deployedAt": null},
            {"repo": CALLBOARD, "number": 120, "issueKey": "AI-47", "leadTimeHours": 1.0,
             "mergedAt": "2026-12-01T09:00:00.25Z", "deployedAt": "2026-12-01T10:00:00Z"},
        ])
    );
    // 週は four-keys の順（repo・週）。記した物だけの答えに無い repo と週（callboard の W49）は 0。
    assert_eq!(
        answer["weeks"],
        json!([
            {"repo": CALLBOARD, "week": "2026-W48", "monday": "2026-11-23", "deployments": 3, "failedDeployments": 1,
             "inferredFailedDeployments": 1, "recordedDeployments": 2, "recordedFailedDeployments": 0},
            {"repo": CALLBOARD, "week": "2026-W49", "monday": "2026-11-30", "deployments": 2, "failedDeployments": 0,
             "inferredFailedDeployments": 0, "recordedDeployments": 0, "recordedFailedDeployments": 0},
            {"repo": HEXASCOPE, "week": "2026-W48", "monday": "2026-11-23", "deployments": 5, "failedDeployments": 2,
             "inferredFailedDeployments": 1, "recordedDeployments": 4, "recordedFailedDeployments": 1},
            {"repo": HEXASCOPE, "week": "2026-W49", "monday": "2026-11-30", "deployments": 0, "failedDeployments": 0,
             "inferredFailedDeployments": 0, "recordedDeployments": 0, "recordedFailedDeployments": 0},
        ])
    );
    // 画面は同じ型で読む。
    let typed: hexascope_core::FourKeys = serde_json::from_value(answer).unwrap();
    assert_eq!(typed.changes.len(), 3);
    assert!(took < Duration::from_secs(2), "{took:?}");
}

#[tokio::test]
async fn 三つの問いに_utc_のミリ秒の_from_to_を渡し_list_changes_の_from_だけ_4_週前に広げ_host_は_127_0_0_1_で_記した物だけは_1_つにだけ付ける()
 {
    let fake = start(board()).await;
    // ミリ秒より下の付いた、UTC でない時刻。
    let (_, answer) = ok(
        &fake.four_keys_app(),
        &path(
            "2026-11-23T09:00:00.000900%2B09:00",
            "2026-12-07T09:00:00.123999%2B09:00",
        ),
    )
    .await;
    assert_eq!(answer["from"], "2026-11-23T00:00:00Z");
    assert_eq!(answer["to"], "2026-12-07T00:00:00.123Z");
    let seen = fake.seen();
    assert_eq!(seen.len(), 3, "{seen:?}");
    let mut paths: Vec<String> = seen.iter().map(|s| s.path()).collect();
    paths.sort();
    assert_eq!(paths, ["/api/changes", "/api/metrics", "/api/metrics"]);
    let mut recorded = Vec::new();
    for s in &seen {
        assert_eq!(s.method, "GET");
        let query = s.query();
        // ListChanges は merge の時で切るので、窓の前に merge して窓の内にデプロイした変更も読むよう、from だけを
        // 4 週前に広げる。GetMetrics の 2 つは問いの from のまま。答えの from・to は問いのまま（上）。
        let from = if s.path() == "/api/changes" {
            "2026-10-26T00:00:00Z"
        } else {
            "2026-11-23T00:00:00Z"
        };
        assert_eq!(query["from"], from, "{}", s.uri);
        assert_eq!(query["to"], "2026-12-07T00:00:00.123Z", "{}", s.uri);
        // repo を付けない（four-keys は、どの repo もみな返す）。推し量りの障害を復元時間に混ぜる印も付けない。
        assert!(!query.contains_key("repo"), "{}", s.uri);
        assert!(!query.contains_key("withInferred"), "{}", s.uri);
        assert_eq!(s.header("host"), Some("127.0.0.1"), "{}", s.uri);
        assert_eq!(s.header("origin"), None, "{}", s.uri);
        if s.path() == "/api/metrics" {
            recorded.push(query.get("recordedOnly").cloned());
        } else {
            assert!(!query.contains_key("recordedOnly"), "{}", s.uri);
        }
    }
    recorded.sort();
    assert_eq!(recorded, [None, Some("true".to_owned())]);
}

#[tokio::test]
async fn 三つの問いは並べて読む() {
    let (routes, gauge) = routes(board().slow(Duration::from_millis(400)));
    let fake = Fake::start(routes).await;
    let started = Instant::now();
    ok(&fake.four_keys_app(), &path(FROM, TO)).await;
    let took = started.elapsed();
    assert_eq!(gauge.most(), 3, "3 つを同時に聞く");
    assert!(
        took < Duration::from_millis(1000),
        "順に読めば 1.2 秒かかる: {took:?}"
    );
}

#[tokio::test]
async fn four_keys_が止まっていれば_502() {
    let mut settings = four_keys_settings(None);
    settings.four_keys = Some(nowhere().await);
    let app = hexascope::app(&settings);
    let (status, headers, body) = send(&app, get(&path(FROM, TO))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    let (message, code) = refused(&headers, &body, "BadGateway");
    assert_eq!(code, "errors.fourKeys.upstream");
    assert_eq!(message, "four-keys に聞けない");
}

#[tokio::test]
async fn 三つのどれかに聞けなければ_502_で_変更も数も返さない() {
    for broken in ["/api/changes", "/api/metrics"] {
        let fake = start(board().broken(broken)).await;
        let (status, headers, body) = send(&fake.four_keys_app(), get(&path(FROM, TO))).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY, "{broken}: {body}");
        let (_, code) = refused(&headers, &body, "BadGateway");
        assert_eq!(code, "errors.fourKeys.upstream");
    }
}

#[tokio::test]
async fn 記した物だけの_get_metrics_だけが落ちても_502() {
    let fake = start(board().broken_recorded()).await;
    let (status, headers, body) = send(&fake.four_keys_app(), get(&path(FROM, TO))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    let (_, code) = refused(&headers, &body, "BadGateway");
    assert_eq!(code, "errors.fourKeys.upstream");
    // try_join! は、落ちた問いを見た時に残りを落とすので、残りの 2 つが偽の server に届いたかは時による（数えない）。
    // 落ちたのが、記した物だけの問いであることを見る。
    let seen = fake.seen();
    assert!(
        seen.iter()
            .any(|s| s.uri.starts_with("/api/metrics") && s.uri.contains("recordedOnly=true")),
        "{seen:?}"
    );
}

#[tokio::test]
async fn 一つがすぐ落ちれば_遅い残りを待たずに_502() {
    for broken in ["/api/changes", "/api/metrics"] {
        let fake = start(board().slow(Duration::from_secs(2)).broken(broken)).await;
        let started = Instant::now();
        let (status, headers, body) = send(&fake.four_keys_app(), get(&path(FROM, TO))).await;
        let took = started.elapsed();
        assert_eq!(status, StatusCode::BAD_GATEWAY, "{broken}: {body}");
        let (_, code) = refused(&headers, &body, "BadGateway");
        assert_eq!(code, "errors.fourKeys.upstream");
        assert!(
            took < Duration::from_millis(1000),
            "{broken}: 落ちた答えで返り、遅い答え（2 秒）を待たない: {took:?}"
        );
    }
    // 記した物だけの GetMetrics がすぐ落ちる時も同じ。
    let fake = start(board().slow(Duration::from_secs(2)).broken_recorded()).await;
    let started = Instant::now();
    let (status, _, body) = send(&fake.four_keys_app(), get(&path(FROM, TO))).await;
    let took = started.elapsed();
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert!(took < Duration::from_millis(1000), "{took:?}");
}

#[tokio::test]
async fn four_keys_が遅ければ_一回の問いの時間切れで_502() {
    let fake = start(board().slow(Duration::from_secs(3))).await;
    let app = fake.four_keys_app_with(Config {
        four_keys_timeout: Duration::from_millis(300),
        ..Config::default()
    });
    let started = Instant::now();
    let (status, headers, body) = send(&app, get(&path(FROM, TO))).await;
    let took = started.elapsed();
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    let (_, code) = refused(&headers, &body, "BadGateway");
    assert_eq!(code, "errors.fourKeys.upstream");
    assert!(
        took >= Duration::from_millis(300) && took < Duration::from_millis(1500),
        "時間切れ（300 ms）で返り、遅い答え（3 秒）を待たない。送り直さない: {took:?}"
    );
    assert_eq!(fake.seen().len(), 3, "送り直さない");
}

#[tokio::test]
async fn 聞く先の設定が無ければ_404_で_引数も見ない() {
    let app = hexascope::app(&four_keys_settings(None));
    for path in [path(FROM, TO), "/api/four-keys".to_owned()] {
        let (status, headers, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {body}");
        let (message, code) = refused(&headers, &body, "NotFound");
        assert_eq!(code, "errors.fourKeys.notConfigured");
        assert_eq!(
            message,
            "four-keys に聞く先が設定されていない（HEXASCOPE_FOUR_KEYS_URL）"
        );
    }
}

#[tokio::test]
async fn 引数が無い_読めない_期間が_366_日を超える問いは_400_で_four_keys_を呼ばない() {
    let fake = start(board()).await;
    let app = fake.four_keys_app();
    let missing = "from と to がどちらも要る（RFC 3339 の時刻）";
    let unreadable = "from と to は RFC 3339 の時刻（2026-11-28T00:00:00Z の形）";
    for (path, code, message) in [
        (
            "/api/four-keys".to_owned(),
            "errors.fourKeys.missing",
            missing,
        ),
        (
            format!("/api/four-keys?from={FROM}"),
            "errors.fourKeys.missing",
            missing,
        ),
        (
            format!("/api/four-keys?to={TO}"),
            "errors.fourKeys.missing",
            missing,
        ),
        (
            format!("/api/four-keys?from=&to={TO}"),
            "errors.fourKeys.time",
            unreadable,
        ),
        (path("yesterday", TO), "errors.fourKeys.time", unreadable),
        (path("2026-11-23", TO), "errors.fourKeys.time", unreadable),
        (
            path("9999-12-31T23:00:00-05:00", "9999-12-31T23:00:00-05:00"),
            "errors.fourKeys.time",
            unreadable,
        ),
        // 366 日と 1 ミリ秒。
        (
            path("2025-11-28T00:00:00Z", "2026-11-29T00:00:00.001Z"),
            "errors.fourKeys.tooLong",
            "期間は 366 日まで",
        ),
    ] {
        let (status, headers, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        let (got_message, got_code) = refused(&headers, &body, "ValidationException");
        assert_eq!(got_code, code, "{path}");
        assert_eq!(got_message, message, "{path}");
    }
    // ちょうど 366 日は受ける。
    ok(&app, &path("2025-11-28T00:00:00Z", "2026-11-29T00:00:00Z")).await;
    assert_eq!(fake.seen().len(), 3, "400 の問いでは four-keys を呼ばない");
}

#[tokio::test]
async fn from_が_to_より前でなければ_呼ばずに空の答え() {
    let fake = start(board()).await;
    let app = fake.four_keys_app();
    for (from, to) in [(FROM, FROM), (TO, FROM)] {
        let (_, answer) = ok(&app, &path(from, to)).await;
        assert_eq!(answer["from"], from);
        assert_eq!(answer["to"], to);
        assert_eq!(answer["truncated"], false);
        assert_eq!(answer["changes"], json!([]));
        assert_eq!(answer["weeks"], json!([]));
        assert!(answer["asOf"].as_str().is_some_and(|t| !t.is_empty()));
    }
    assert!(fake.seen().is_empty());
}

#[tokio::test]
async fn 変更の数が上限を超えれば_前から上限まで残して切れた印を付ける() {
    let fake = start(board()).await;
    let app = fake.four_keys_app_with(Config {
        max_changes: 2,
        ..Config::default()
    });
    let (_, answer) = ok(&app, &path(FROM, TO)).await;
    assert_eq!(answer["truncated"], true);
    let numbers: Vec<i64> = answer["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["number"].as_i64().unwrap())
        .collect();
    assert_eq!(numbers, [54, 55]);
    // 週の数は切らない。
    assert_eq!(answer["weeks"].as_array().unwrap().len(), 4);
    // ちょうど上限なら切らない。
    let app = fake.four_keys_app_with(Config {
        max_changes: 3,
        ..Config::default()
    });
    let (_, answer) = ok(&app, &path(FROM, TO)).await;
    assert_eq!(answer["truncated"], false);
    assert_eq!(answer["changes"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn 広げた分のうち_窓の前にデプロイした変更は捨ててから上限で切る() {
    // 窓の前に merge し、窓の前にデプロイした変更（10）は、週にも課題の点にも使えないので答えに入れない。
    // 窓の前に merge し、窓の内にデプロイした変更（11）は、初めの週のリードタイムに使うので残す。
    let mut board = board();
    board.changes.splice(
        0..0,
        [
            change(
                HEXASCOPE,
                10,
                None,
                "2026-11-10T00:00:00Z",
                Some("2026-11-11T00:00:00Z"),
                Some(24.0),
            ),
            change(
                HEXASCOPE,
                11,
                None,
                "2026-11-20T00:00:00Z",
                Some("2026-11-24T00:00:00Z"),
                Some(96.0),
            ),
        ],
    );
    let fake = start(board).await;
    let numbers = |answer: &Value| -> Vec<i64> {
        answer["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["number"].as_i64().unwrap())
            .collect()
    };
    let (_, answer) = ok(&fake.four_keys_app(), &path(FROM, TO)).await;
    assert_eq!(numbers(&answer), [11, 54, 55, 120]);
    assert_eq!(answer["truncated"], false);
    // 上限は、捨てた後の数に掛かる（4 つなら切らない）。
    let app = fake.four_keys_app_with(Config {
        max_changes: 4,
        ..Config::default()
    });
    let (_, answer) = ok(&app, &path(FROM, TO)).await;
    assert_eq!(answer["truncated"], false);
    assert_eq!(numbers(&answer), [11, 54, 55, 120]);
}

#[tokio::test]
async fn 同時に読むのは_2_つまで_3_つ目は待てる長さを過ぎれば_503() {
    let (routes, gauge) = routes(board().slow(Duration::from_millis(800)));
    let fake = Fake::start(routes).await;
    let app = fake.four_keys_app_with(Config {
        four_keys_wait: Duration::from_millis(200),
        ..Config::default()
    });
    let mut reading = Vec::new();
    for _ in 0..2 {
        let app = app.clone();
        reading.push(tokio::spawn(async move {
            send(&app, get(&path(FROM, TO))).await
        }));
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    let started = Instant::now();
    let (status, headers, body) = send(&app, get(&path(FROM, TO))).await;
    let took = started.elapsed();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (message, code) = refused(&headers, &body, "Unavailable");
    assert_eq!(code, "errors.fourKeys.busy");
    assert_eq!(
        message,
        "four-keys を読む問いが込んでいる。少し待ってから送り直す"
    );
    assert!(
        took >= Duration::from_millis(200) && took < Duration::from_millis(600),
        "待てる長さ（200 ms）で断る: {took:?}"
    );
    for task in reading {
        let (status, _, body) = task.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    assert_eq!(fake.seen().len(), 6, "断った問いは four-keys を呼ばない");
    assert_eq!(gauge.most(), 6, "2 つの問いが 3 つずつ");
    // 空けば、また受ける。
    ok(&app, &path(FROM, TO)).await;
}

#[tokio::test]
async fn 待っている間に前の問いが済めば_読める() {
    let (routes, gauge) = routes(board().slow(Duration::from_millis(300)));
    let fake = Fake::start(routes).await;
    let app = fake.four_keys_app_with(Config {
        four_keys_wait: Duration::from_secs(2),
        ..Config::default()
    });
    let started = Instant::now();
    let mut tasks = Vec::new();
    for _ in 0..3 {
        let app = app.clone();
        tasks.push(tokio::spawn(async move {
            let (status, _, body) = send(&app, get(&path(FROM, TO))).await;
            (status, body, started.elapsed())
        }));
    }
    let mut took = Vec::new();
    for task in tasks {
        let (status, body, elapsed) = task.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
        took.push(elapsed);
    }
    assert_eq!(fake.seen().len(), 9);
    assert_eq!(gauge.most(), 6, "席は 2 つ（2 つの問いが 3 つずつ）");
    took.sort();
    assert!(
        took[2] >= Duration::from_millis(600),
        "3 つ目は前の問い（300 ms）が済むのを待ってから読む: {took:?}"
    );
}
