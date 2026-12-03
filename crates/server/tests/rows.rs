//! `GET /api/rows?from=…&to=…`: castlist の `ListUsage`（`GET /api/usage`）を、聞かれるたびに読んで、小さな形で返す中継。
//! 偽の castlist（`common/castlist.rs`）に向けて Router を直に呼び、答えと、偽の castlist が受けた要求の両方を見る。
mod common;

use std::time::{Duration, Instant};

use axum::Router;
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::routing::get as route;
use common::castlist::{
    BARE, Ledger, SE, TPM, as_of, error, row_at, token, usage_actor, usage_routes, usage_row,
    without_costs,
};
use common::{Fake, Stalled, get, json, nowhere, refused, send, settings, with_host};
use hexascope::Config;
use serde_json::{Value, json};

/// 偽の castlist を、この行で起こす。
async fn start(ledger: Ledger) -> Fake {
    Fake::start(usage_routes(ledger).0).await
}

/// `/api/rows` に聞く path。
fn rows(from: &str, to: &str) -> String {
    format!("/api/rows?from={from}&to={to}")
}

/// 200 の答えを、JSON にして返す。
async fn ok(app: &Router, path: &str) -> (HeaderMap, Value) {
    let (status, headers, body) = send(app, get(path)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    let json = serde_json::from_str(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
    (headers, json)
}

/// 答えの行の時刻（列 `t`）。
fn times(answer: &Value) -> Vec<&str> {
    answer["rows"]["t"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn 頁をまたいで読み_次の頁の印をもらったまま返す_行は受けた順() {
    let ledger = Ledger::new(vec![
        row_at("u-1", "2026-11-22T22:18:20.906Z"),
        row_at("u-2", "2026-11-22T01:00:00Z"),
        row_at("u-3", "2026-11-23T05:00:00Z"),
        row_at("u-4", "2026-11-22T03:00:00Z"),
        row_at("u-5", "2026-11-24T00:00:00Z"),
    ])
    .cap(2);
    let fake = start(ledger).await;
    let (_, answer) = ok(
        &fake.app(),
        &rows("2026-11-22T00:00:00Z", "2026-11-25T00:00:00Z"),
    )
    .await;
    // 行は、castlist が返した順（受けた順）のまま。時刻で並べ替えない。
    assert_eq!(
        times(&answer),
        [
            "2026-11-22T22:18:20.906Z",
            "2026-11-22T01:00:00Z",
            "2026-11-23T05:00:00Z",
            "2026-11-22T03:00:00Z",
            "2026-11-24T00:00:00Z",
        ]
    );
    assert_eq!(answer["castlistCalls"], 3);
    assert_eq!(answer["windows"], 1);
    assert_eq!(answer["truncated"], false);
    assert_eq!(answer["truncatedBy"], Value::Null);
    assert_eq!(answer["from"], "2026-11-22T00:00:00Z");
    assert_eq!(answer["to"], "2026-11-25T00:00:00Z");
    // 最後に読んだ頁の asOf。
    assert_eq!(answer["asOf"], as_of(2));

    let seen = fake.seen();
    assert_eq!(seen.len(), 3);
    assert_eq!(seen[0].query().get("nextToken"), None);
    // 印は、URL に書けない字ごと、もらったままの字で返る。
    assert_eq!(
        seen[1].query()["nextToken"],
        token("2026-11-22T00:00:00Z", 2)
    );
    assert_eq!(
        seen[2].query()["nextToken"],
        token("2026-11-22T00:00:00Z", 4)
    );
    assert_eq!(
        token("2026-11-22T00:00:00Z", 2),
        "2026-11-22T00:00:00Z +/=&2"
    );
}

#[tokio::test]
async fn 窓の上限を超える期間は窓に分けて聞き_窓の境で行が重ならない() {
    let ledger = Ledger::new(vec![
        // 期間の前（入らない）。
        row_at("u-0", "2026-08-31T23:59:59.999Z"),
        // 期間の始めちょうど（入る）。
        row_at("u-1", "2026-09-01T00:00:00Z"),
        // 初めの窓の終わりの 1 ミリ秒前と、境ちょうど（境の行は、次の窓に 1 度だけ）。
        row_at("u-2", "2026-10-01T23:59:59.999Z"),
        row_at("u-3", "2026-10-02T00:00:00Z"),
        row_at("u-4", "2026-11-02T00:00:00Z"),
        row_at("u-5", "2026-11-14T23:59:59.999Z"),
        // 期間の終わりちょうど（入らない）。
        row_at("u-6", "2026-11-15T00:00:00Z"),
    ]);
    let fake = start(ledger).await;
    // 75 日: 31 日・31 日・13 日。
    let (_, answer) = ok(
        &fake.app(),
        &rows("2026-09-01T00:00:00Z", "2026-11-15T00:00:00Z"),
    )
    .await;
    let windows: Vec<(String, String)> = fake
        .seen()
        .iter()
        .map(|seen| {
            let query = seen.query();
            (query["from"].clone(), query["to"].clone())
        })
        .collect();
    let expected = [
        ("2026-09-01T00:00:00Z", "2026-10-02T00:00:00Z"),
        ("2026-10-02T00:00:00Z", "2026-11-02T00:00:00Z"),
        ("2026-11-02T00:00:00Z", "2026-11-15T00:00:00Z"),
    ]
    .map(|(from, to)| (from.to_owned(), to.to_owned()));
    assert_eq!(windows, expected);
    assert_eq!(
        times(&answer),
        [
            "2026-09-01T00:00:00Z",
            "2026-10-01T23:59:59.999Z",
            "2026-10-02T00:00:00Z",
            "2026-11-02T00:00:00Z",
            "2026-11-14T23:59:59.999Z",
        ]
    );
    assert_eq!(answer["windows"], 3);
    assert_eq!(answer["castlistCalls"], 3);
    assert_eq!(answer["truncated"], false);
    assert_eq!(answer["asOf"], as_of(2));
}

#[tokio::test]
async fn 行の無い窓は飛ばさずに聞き_空のまま次へ進む() {
    // 2 つ目の窓にだけ行が在る。
    let fake = start(Ledger::new(vec![row_at("u-1", "2026-10-20T00:00:00Z")])).await;
    let app = fake.app();
    let (_, answer) = ok(&app, &rows("2026-09-01T00:00:00Z", "2026-11-15T00:00:00Z")).await;
    assert_eq!(times(&answer), ["2026-10-20T00:00:00Z"]);
    assert_eq!(answer["windows"], 3);
    assert_eq!(answer["castlistCalls"], 3);
    assert_eq!(fake.seen().len(), 3);

    // どの窓にも行が無い: 空の答え（castlist には聞いている）。
    let (_, answer) = ok(&app, &rows("2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z")).await;
    assert_eq!(times(&answer), [] as [&str; 0]);
    assert_eq!(answer["windows"], 1);
    assert_eq!(answer["castlistCalls"], 1);
    assert_eq!(answer["truncated"], false);
    assert!(answer["asOf"].is_string(), "{answer}");
    assert_eq!(answer["models"], json!([]));
    assert_eq!(fake.seen().len(), 4);
}

#[tokio::test]
async fn 始めが終わりより前でない期間は_castlist_を呼ばずに空の答え() {
    let fake = start(Ledger::new(vec![row_at("u-1", "2026-11-22T00:00:00Z")])).await;
    let app = fake.app();
    for (from, to) in [
        ("2026-11-22T00:00:00Z", "2026-11-22T00:00:00Z"),
        ("2026-11-23T00:00:00Z", "2026-11-22T00:00:00Z"),
    ] {
        let (headers, answer) = ok(&app, &rows(from, to)).await;
        assert_eq!(
            answer,
            json!({
                "asOf": null, "from": from, "to": to,
                "truncated": false, "truncatedBy": null, "windows": 0, "castlistCalls": 0,
                "actors": [], "models": [], "roles": [], "keys": [], "agents": [],
                "withoutCosts": 0,
                "rows": {
                    "t": [], "actor": [], "model": [], "role": [], "key": [], "agent": [],
                    "costMicroUsd": [], "inputTokens": [], "outputTokens": [], "cacheReadTokens": [],
                    "cacheWriteTokens": [], "cacheReadCostMicroUsd": [], "cacheWriteCostMicroUsd": [],
                    "outputCostMicroUsd": [], "inputCostMicroUsd": [], "turns": [], "maxContext": [],
                },
            })
        );
        assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
    }
    assert_eq!(fake.seen().len(), 0, "{:#?}", fake.seen());
}

#[tokio::test]
async fn castlist_には_get_api_usage_を_max_results_1000_と_host_127_0_0_1_で送る() {
    assert_eq!(hexascope::PAGE_SIZE, 1000);
    let ledger = Ledger::new(vec![
        row_at("u-1", "2026-09-01T00:00:00Z"),
        row_at("u-2", "2026-09-02T00:00:00Z"),
        row_at("u-3", "2026-09-03T00:00:00Z"),
        row_at("u-4", "2026-10-20T00:00:00Z"),
    ])
    .cap(2);
    let fake = start(ledger).await;
    // browser からの Host（port 付き）と Origin は、castlist に渡さない。
    let request = Request::get(rows("2026-09-01T00:00:00Z", "2026-11-15T00:00:00Z"))
        .header(header::HOST, "localhost:8804")
        .header(header::ORIGIN, "http://localhost:8804")
        .header(header::COOKIE, "a=b")
        .body(axum::body::Body::empty())
        .unwrap();
    let (status, _, body) = send(&fake.app(), request).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let seen = fake.seen();
    // 初めの窓は 2 頁、後の 2 つの窓は 1 頁ずつ。
    assert_eq!(seen.len(), 4);
    for (n, seen) in seen.iter().enumerate() {
        assert_eq!(seen.method, "GET", "{n}");
        assert_eq!(seen.path(), "/api/usage", "{n}");
        assert_eq!(seen.header("host"), Some("127.0.0.1"), "{n}");
        assert_eq!(seen.header("origin"), None, "{n}");
        assert_eq!(seen.header("cookie"), None, "{n}");
        let query = seen.query();
        assert_eq!(query["maxResults"], "1000", "{n}: {}", seen.uri);
        let mut names: Vec<&str> = query.keys().map(String::as_str).collect();
        names.sort_unstable();
        if n == 1 {
            assert_eq!(names, ["from", "maxResults", "nextToken", "to"], "{n}");
        } else {
            assert_eq!(names, ["from", "maxResults", "to"], "{n}");
        }
    }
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
async fn 頁の上限で切れると_そこまでの行に_truncated_と_pages_の印を付けて_200() {
    assert_eq!(hexascope::MAX_PAGES, 100);
    assert_eq!(Config::default().max_pages, hexascope::MAX_PAGES);
    let day = rows("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");

    // 上限 2 頁: 3 頁目が在るので、2 頁（4 行）で切れる。
    let fake = start(five()).await;
    let app = fake.app_with(Config {
        max_pages: 2,
        ..Config::default()
    });
    let (_, answer) = ok(&app, &day).await;
    assert_eq!(
        times(&answer),
        [
            "2026-11-22T01:00:00Z",
            "2026-11-22T02:00:00Z",
            "2026-11-22T03:00:00Z",
            "2026-11-22T04:00:00Z",
        ]
    );
    assert_eq!(answer["truncated"], true);
    assert_eq!(answer["truncatedBy"], "pages");
    assert_eq!(answer["castlistCalls"], 2);
    assert_eq!(answer["asOf"], as_of(1));
    assert_eq!(fake.seen().len(), 2);

    // 上限ちょうどで読み終えた時は、切れていない。
    let app = fake.app_with(Config {
        max_pages: 3,
        ..Config::default()
    });
    let (_, answer) = ok(&app, &day).await;
    assert_eq!(times(&answer).len(), 5);
    assert_eq!(answer["truncated"], false);
    assert_eq!(answer["truncatedBy"], Value::Null);
    assert_eq!(answer["castlistCalls"], 3);

    // 頁は、窓をまたいで合わせて数える: 上限 1 頁で窓が 2 つなら、2 つ目の窓は読めていないので、切れている。
    let app = fake.app_with(Config {
        max_pages: 1,
        ..Config::default()
    });
    let (_, answer) = ok(&app, &rows("2026-10-01T00:00:00Z", "2026-11-05T00:00:00Z")).await;
    assert_eq!(times(&answer), [] as [&str; 0]);
    assert_eq!(answer["windows"], 2);
    assert_eq!(answer["castlistCalls"], 1);
    assert_eq!(answer["truncated"], true);
    assert_eq!(answer["truncatedBy"], "pages");
}

#[tokio::test]
async fn 読む全体の期限を越えると_そこまでの行に_truncated_と_time_の印を付けて_200() {
    assert_eq!(hexascope::UPSTREAM_BUDGET, Duration::from_secs(15));
    assert_eq!(
        Config::default().upstream_budget,
        hexascope::UPSTREAM_BUDGET
    );
    // 2 回目の問いから、答えるのに 3 秒かかる castlist。期限は 400 ms。
    let fake = start(five().slow_after(1, Duration::from_secs(3))).await;
    let app = fake.app_with(Config {
        upstream_budget: Duration::from_millis(400),
        ..Config::default()
    });
    let started = Instant::now();
    let (_, answer) = ok(&app, &rows("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z")).await;
    let took = started.elapsed();
    assert_eq!(
        times(&answer),
        ["2026-11-22T01:00:00Z", "2026-11-22T02:00:00Z"]
    );
    assert_eq!(answer["truncated"], true);
    assert_eq!(answer["truncatedBy"], "time");
    assert_eq!(answer["castlistCalls"], 1);
    assert_eq!(answer["asOf"], as_of(0));
    assert!(
        took >= Duration::from_millis(400) && took < Duration::from_millis(2000),
        "期限（400 ms）で切り、遅い頁（3 秒）を待たない: {took:?}"
    );
}

#[tokio::test]
async fn castlist_を読むのは_1_度に_1_つ_待ちが_4_つを超えたら_すぐ_503() {
    assert_eq!(hexascope::MAX_WAITING, 4);
    // どの問いにも 300 ms かかる castlist。
    let (routes, gauge) = usage_routes(five().cap(1000).slow(Duration::from_millis(300)));
    let fake = Fake::start(routes).await;
    let app = fake.app();
    let day = rows("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");
    // 1 つが読み、4 つが待つ。
    let mut waiting = Vec::new();
    for _ in 0..5 {
        let (app, day) = (app.clone(), day.clone());
        waiting.push(tokio::spawn(async move { send(&app, get(&day)).await }));
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    // 6 つ目は、並ばせずに断る。
    let started = Instant::now();
    let (status, headers, body) = send(&app, get(&day)).await;
    let took = started.elapsed();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (message, code) = refused(&headers, &body, "Unavailable");
    assert_eq!(code, "errors.rows.busy");
    assert_eq!(
        message,
        "castlist を読む問いが並びすぎている。少し待ってから送り直す"
    );
    assert!(took < Duration::from_millis(150), "すぐ断る: {took:?}");

    // 並んだ 5 つは、順に読めて、みな答えが返る。
    for task in waiting {
        let (status, _, body) = task.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
        let answer: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(times(&answer).len(), 5);
    }
    assert_eq!(fake.seen().len(), 5);
    assert_eq!(gauge.most(), 1, "castlist を同時に読むのは 1 つ");
    // 並びが空けば、また受ける。
    let (status, _, body) = send(&app, get(&day)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn 並んで待つ時間も_読む全体の期限の内に数える() {
    // どの問いにも 5 秒かかる castlist。期限は 1 秒。
    let fake = start(five().slow(Duration::from_secs(5))).await;
    let app = fake.app_with(Config {
        upstream_budget: Duration::from_secs(1),
        ..Config::default()
    });
    let day = rows("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");
    let first = {
        let (app, day) = (app.clone(), day.clone());
        tokio::spawn(async move { send(&app, get(&day)).await })
    };
    tokio::time::sleep(Duration::from_millis(500)).await;
    // 2 つ目は 500 ms 並んで待ち、初めの問いが期限（1 秒）で退いてから読み始める。期限は、並んだ時から数えるので、
    // 読めるのは残りの 500 ms だけ（読み始めてから 1 秒ではない）。
    let started = Instant::now();
    let (status, headers, body) = send(&app, get(&day)).await;
    let took = started.elapsed();
    assert!(
        took >= Duration::from_millis(900) && took < Duration::from_millis(1300),
        "並んだ時から 1 秒で返る（読み始めてから 1 秒なら 1.5 秒かかる）: {took:?}"
    );
    // 1 頁も読めずに期限が来た問いは、「途中まで」の 200（行 0）にしない: 行が無いのでなく、読めなかったので 503。
    let waited = "castlist を読む順が、期限までに回ってこなかった。少し待ってから送り直す";
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (message, code) = refused(&headers, &body, "Unavailable");
    assert_eq!(code, "errors.rows.waited");
    assert_eq!(message, waited);
    // 初めの問いも、読み始めたが 1 頁も読めずに期限が来た: 同じ 503。
    let (status, headers, body) = first.await.unwrap();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (message, code) = refused(&headers, &body, "Unavailable");
    assert_eq!(code, "errors.rows.waited");
    assert_eq!(message, waited);
    // どちらも、castlist に 1 度ずつ聞き始めている。
    assert_eq!(fake.seen().len(), 2);
}

#[tokio::test]
async fn 期間は_utc_のミリ秒に切りそろえて_castlist_に聞き_答えにも同じ字で書く() {
    let fake = start(Ledger::new(vec![row_at("u-1", "2026-11-22T10:00:00Z")])).await;
    // ミリ秒より下の付いた、UTC でない時刻（castlist はミリ秒より下を切って比べる）。
    let (_, answer) = ok(
        &fake.app(),
        &rows(
            "2026-11-22T09:00:00.000900%2B09:00",
            "2026-11-23T09:00:00.123999%2B09:00",
        ),
    )
    .await;
    assert_eq!(answer["from"], "2026-11-22T00:00:00Z");
    assert_eq!(answer["to"], "2026-11-23T00:00:00.123Z");
    let seen = fake.seen();
    assert_eq!(seen.len(), 1);
    let query = seen[0].query();
    assert_eq!(query["from"], "2026-11-22T00:00:00Z", "{}", seen[0].uri);
    assert_eq!(query["to"], "2026-11-23T00:00:00.123Z", "{}", seen[0].uri);
}

#[tokio::test]
async fn 引数が無い_読めない_期間が_366_日を超える問いは_400_で_castlist_を呼ばない() {
    assert_eq!(hexascope::MAX_RANGE_DAYS, 366);
    let fake = start(five()).await;
    let app = fake.app();
    let t = "2026-11-22T00:00:00Z";
    for (path, code, message) in [
        (
            "/api/rows".to_owned(),
            "errors.rows.missing",
            "from と to がどちらも要る（RFC 3339 の時刻）",
        ),
        (
            format!("/api/rows?from={t}"),
            "errors.rows.missing",
            "from と to がどちらも要る（RFC 3339 の時刻）",
        ),
        (
            format!("/api/rows?to={t}"),
            "errors.rows.missing",
            "from と to がどちらも要る（RFC 3339 の時刻）",
        ),
        (
            format!("/api/rows?from=&to={t}"),
            "errors.rows.time",
            "from と to は RFC 3339 の時刻（2026-11-28T00:00:00Z の形）",
        ),
        (
            rows("yesterday", t),
            "errors.rows.time",
            "from と to は RFC 3339 の時刻（2026-11-28T00:00:00Z の形）",
        ),
        (
            rows("2026-11-21", t),
            "errors.rows.time",
            "from と to は RFC 3339 の時刻（2026-11-28T00:00:00Z の形）",
        ),
        (
            rows(t, "2026-11-23%2000:00:00"),
            "errors.rows.time",
            "from と to は RFC 3339 の時刻（2026-11-28T00:00:00Z の形）",
        ),
        // UTC に直すと年が 9999 を越える（読めた時刻でも、UTC に直せなければ断る。落ちない）。
        (
            rows("9999-12-31T23:00:00-05:00", "9999-12-31T23:00:00-05:00"),
            "errors.rows.time",
            "from と to は RFC 3339 の時刻（2026-11-28T00:00:00Z の形）",
        ),
        // UTC に直すと年が 0 より前になる（RFC 3339 の字にできないので断る。空の字の from を返さない）。
        (
            rows("0000-01-01T00:00:00%2B05:00", "0000-01-01T00:00:00%2B05:00"),
            "errors.rows.time",
            "from と to は RFC 3339 の時刻（2026-11-28T00:00:00Z の形）",
        ),
        // 366 日と 1 ミリ秒。
        (
            rows("2025-11-28T00:00:00Z", "2026-11-29T00:00:00.001Z"),
            "errors.rows.tooLong",
            "期間は 366 日まで",
        ),
    ] {
        let (status, headers, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        let (got_message, got_code) = refused(&headers, &body, "ValidationException");
        assert_eq!(got_code, code, "{path}");
        assert_eq!(got_message, message, "{path}");
    }
    let (_, headers, body) = send(
        &app,
        get(&rows("2025-11-28T00:00:00Z", "2026-11-29T00:00:00.001Z")),
    )
    .await;
    refused(&headers, &body, "ValidationException");
    let json: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["values"], json!({"n": 366}));
    assert_eq!(fake.seen().len(), 0, "{:#?}", fake.seen());

    // ちょうど 366 日は受ける（31 日の窓 11 個と、残りの 25 日）。
    let (_, answer) = ok(&app, &rows("2025-11-28T00:00:00Z", "2026-11-29T00:00:00Z")).await;
    assert_eq!(answer["windows"], 12);
    // 行の在る窓だけ 3 頁、ほかの 11 の窓は 1 頁ずつ。
    assert_eq!(answer["castlistCalls"], 14);
    assert_eq!(times(&answer).len(), 5);
    // 時刻の帯の付いた時刻も読み、答えには UTC で書く（`+` は URL では `%2B`）。
    let (_, answer) = ok(
        &app,
        &rows("2026-11-22T09:00:00%2B09:00", "2026-11-23T09:00:00%2B09:00"),
    )
    .await;
    assert_eq!(answer["from"], "2026-11-22T00:00:00Z");
    assert_eq!(answer["to"], "2026-11-23T00:00:00Z");
    assert_eq!(times(&answer).len(), 5);
}

/// 502 `BadGateway` の形。
fn bad_gateway(status: StatusCode, headers: &HeaderMap, body: &str, what: &str) {
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{what}: {body}");
    let (message, code) = refused(headers, body, "BadGateway");
    assert_eq!(code, "errors.upstream", "{what}");
    assert_eq!(message, "castlist に聞けない", "{what}");
}

#[tokio::test]
async fn castlist_が_5xx_4xx_壊れた_json_を返す_つながらない_答えない時は_502() {
    let day = rows("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");
    type Answer = fn() -> axum::response::Response;
    let answers: [(&str, Answer); 5] = [
        ("500", || {
            error(StatusCode::INTERNAL_SERVER_ERROR, "InternalError", "壊れた")
        }),
        ("503", || {
            error(StatusCode::SERVICE_UNAVAILABLE, "Unavailable", "混んでいる")
        }),
        // hexascope の問いの形が悪い時（castlist が断った）。
        ("400", || {
            error(
                StatusCode::BAD_REQUEST,
                "ValidationException",
                "to - from は 31 日まで",
            )
        }),
        ("404", || {
            json(StatusCode::NOT_FOUND, r#"{"message":"無い"}"#)
        }),
        ("壊れた JSON", || {
            json(
                StatusCode::OK,
                r#"{"asOf":"2026-11-30T00:00:00Z","usage":[{"id":"#,
            )
        }),
    ];
    for (what, answer) in answers {
        let fake =
            Fake::start(Router::new().route("/api/usage", route(move || async move { answer() })))
                .await;
        let (status, headers, body) = send(&fake.app(), get(&day)).await;
        bad_gateway(status, &headers, &body, what);
        // 送り直さない。
        assert_eq!(fake.seen().len(), 1, "{what}");
        // castlist の誤りの字は、答えに出さない。
        assert!(
            !body.contains("壊れた") && !body.contains("31 日"),
            "{body}"
        );
    }

    // つながらない（閉じた口）。
    let app = hexascope::app(&settings(&nowhere().await));
    let (status, headers, body) = send(&app, get(&day)).await;
    bad_gateway(status, &headers, &body, "閉じた口");

    // 2 頁目で落ちた時も 502（読めた行を、全部のように返さない）。
    let pages = Ledger::new(
        (1..=3)
            .map(|n| row_at(&format!("u-{n}"), &format!("2026-11-22T0{n}:00:00Z")))
            .collect(),
    )
    .cap(2);
    let (routes, _) = usage_routes(pages);
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let routes = routes.layer(axum::middleware::from_fn(
        move |request: axum::extract::Request, next: axum::middleware::Next| {
            let n = calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            async move {
                if n == 1 {
                    error(StatusCode::INTERNAL_SERVER_ERROR, "InternalError", "壊れた")
                } else {
                    next.run(request).await
                }
            }
        },
    ));
    let fake = Fake::start(routes).await;
    let (status, headers, body) = send(&fake.app(), get(&day)).await;
    bad_gateway(status, &headers, &body, "2 頁目");
    assert_eq!(fake.seen().len(), 2);

    // 1 回の問いに答えない（1 回の問いを待つ長さを 200 ms にして見る。既定は 3 秒）。
    assert_eq!(hexascope::UPSTREAM_TIMEOUT, Duration::from_secs(3));
    assert_eq!(
        Config::default().upstream_timeout,
        hexascope::UPSTREAM_TIMEOUT
    );
    let fake = start(five().slow(Duration::from_secs(3))).await;
    let app = fake.app_with(Config {
        upstream_timeout: Duration::from_millis(200),
        ..Config::default()
    });
    let started = Instant::now();
    let (status, headers, body) = send(&app, get(&day)).await;
    let took = started.elapsed();
    bad_gateway(status, &headers, &body, "答えない");
    assert!(
        took >= Duration::from_millis(200) && took < Duration::from_millis(1500),
        "1 回の問いを待つ長さ（200 ms）で諦める: {took:?}"
    );
}

#[tokio::test]
async fn 席の名と_役割_tpm_role_課題_tpm_subject_無ければ_tpm_key_を引き_数の列を移し_内訳の無い行は数えるだけ()
 {
    let ledger = Ledger::new(vec![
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
        // castlist 2.3.0 より前に送った行（額の内訳が無い）。答えに入らず、名の表にも出ない。
        without_costs(usage_row(
            "u-old-1",
            TPM,
            Some("Plan"),
            "2026-11-22T22:19:00Z",
            json!({"model": "claude-old-4", "costMicroUsd": 999}),
        )),
        usage_row(
            "u-2",
            SE,
            Some("Explore"),
            "2026-11-22T22:20:00Z",
            json!({
                "model": "claude-haiku-5", "cacheWrite5mTokens": 5, "cacheWrite1hTokens": 0, "costMicroUsd": 7,
                "inputCostMicroUsd": 1, "outputCostMicroUsd": 2, "cacheReadCostMicroUsd": 0,
                "cacheWrite5mCostMicroUsd": 4, "cacheWrite1hCostMicroUsd": 0,
            }),
        ),
        usage_row("u-3", TPM, None, "2026-11-22T22:30:00Z", json!({})),
        usage_row("u-4", BARE, None, "2026-11-22T22:40:00Z", json!({})),
        without_costs(usage_row(
            "u-old-2",
            SE,
            None,
            "2026-11-22T22:45:00Z",
            json!({}),
        )),
        usage_row(
            "u-5",
            TPM,
            Some("general-purpose"),
            "2026-11-22T22:50:00Z",
            json!({}),
        ),
    ])
    .actors(vec![
        // tpm.subject が在る時: tpm.key が在っても、subject を取る。
        usage_actor(
            SE,
            "se.1",
            json!({"tpm.role": "software-engineer", "tpm.subject": "t-new", "tpm.key": "t-old", "project": "x"}),
        ),
        // tpm.subject が無い時: tpm.key。
        usage_actor(TPM, "tpm.1", json!({"tpm.role": "tpm", "tpm.key": "t-key"})),
        // どれも無い時。
        usage_actor(BARE, "x.1", json!({"project": "x"})),
    ]);
    let fake = start(ledger).await;
    let (_, answer) = ok(
        &fake.app(),
        &rows("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z"),
    )
    .await;
    assert_eq!(
        answer,
        json!({
            "asOf": as_of(0), "from": "2026-11-22T00:00:00Z", "to": "2026-11-23T00:00:00Z",
            "truncated": false, "truncatedBy": null, "windows": 1, "castlistCalls": 1,
            // 席（アクター）の名（行に初めて出た順）。
            "actors": ["se.1", "tpm.1", "x.1"],
            "models": ["claude-opus-5-5", "claude-haiku-5"],
            "roles": ["software-engineer", "tpm", "（無し）"],
            "keys": ["t-new", "t-key", "（無し）"],
            // agent の欄の無い行は "main"。
            "agents": ["main", "Explore", "general-purpose"],
            // 額の内訳の無い行（u-old-1・u-old-2）の数。
            "withoutCosts": 2,
            "rows": {
                "t": [
                    "2026-11-22T22:18:20.906Z", "2026-11-22T22:20:00Z", "2026-11-22T22:30:00Z",
                    "2026-11-22T22:40:00Z", "2026-11-22T22:50:00Z",
                ],
                "actor": [0, 0, 1, 2, 1],
                "model": [0, 1, 0, 0, 0],
                "role": [0, 0, 1, 2, 1],
                "key": [0, 0, 1, 2, 1],
                "agent": [0, 1, 0, 0, 2],
                "costMicroUsd": [250000, 7, 0, 0, 0],
                "inputTokens": [30, 10, 10, 10, 10],
                "outputTokens": [1200, 20, 20, 20, 20],
                "cacheReadTokens": [90000, 30, 30, 30, 30],
                // 5 分の物と 1 時間の物の和。
                "cacheWriteTokens": [4700, 5, 40, 40, 40],
                // 額の内訳: castlist の行の物を写す。cache 書きは 5 分の物と 1 時間の物の和。
                "cacheReadCostMicroUsd": [45000, 0, 0, 0, 0],
                "cacheWriteCostMicroUsd": [174850, 4, 0, 0, 0],
                "outputCostMicroUsd": [30000, 2, 0, 0, 0],
                "inputCostMicroUsd": [150, 1, 0, 0, 0],
                "turns": [3, 1, 1, 1, 1],
                "maxContext": [61000, 0, 0, 0, 0],
            },
        })
    );
}

#[tokio::test]
async fn 答えは_json_で_csp_は付かず_nosniff_と_no_store_が付く_書く要求と外の_host_は断る() {
    let fake = start(five()).await;
    let app = fake.app();
    let day = rows("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");
    let (headers, _) = ok(&app, &day).await;
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
    assert_eq!(
        headers.get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
        "nosniff"
    );
    assert_eq!(headers.get(header::REFERRER_POLICY).unwrap(), "no-referrer");
    assert_eq!(headers.get(header::CONTENT_SECURITY_POLICY), None);
    // gzip は掛けない。
    assert_eq!(headers.get(header::CONTENT_ENCODING), None);
    assert_eq!(fake.seen().len(), 3);

    // 書く要求は 405、外の Host は 403。どちらも、castlist を呼ぶ前に断る。
    let (status, headers, body) = send(&app, with_host("POST", &day, "127.0.0.1:8804")).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "{body}");
    refused(&headers, &body, "MethodNotAllowed");
    let (status, headers, body) = send(&app, with_host("GET", &day, "evil.example")).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    refused(&headers, &body, "Forbidden");
    assert_eq!(fake.seen().len(), 3);
}

#[tokio::test]
async fn api_rows_だけは長い時間切れ_ほかの道は今の時間切れのまま() {
    assert_eq!(hexascope::REQUEST_TIMEOUT, Duration::from_secs(5));
    assert_eq!(hexascope::ROWS_TIMEOUT, Duration::from_secs(20));
    let config = Config::default();
    assert_eq!(config.timeout, hexascope::REQUEST_TIMEOUT);
    assert_eq!(config.rows_timeout, hexascope::ROWS_TIMEOUT);
    // 呼ぶ先を待つ長さは、自分の時間切れより短い。
    assert!(hexascope::UPSTREAM_TIMEOUT < hexascope::UPSTREAM_BUDGET);
    assert!(hexascope::UPSTREAM_BUDGET < hexascope::ROWS_TIMEOUT);

    // 短くした値で見る: ほかの道は 200 ms、/api/rows は 5 秒。castlist は、どの問いにも 600 ms かかる。
    let fake = start(five().cap(1000).slow(Duration::from_millis(600))).await;
    let app = fake.app_with(Config {
        timeout: Duration::from_millis(200),
        rows_timeout: Duration::from_secs(5),
        ..Config::default()
    });
    let day = rows("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");
    // /api/rows は、ほかの道の時間切れ（200 ms）を超えても切れない。
    let started = Instant::now();
    let (_, answer) = ok(&app, &day).await;
    assert!(started.elapsed() >= Duration::from_millis(600));
    assert_eq!(times(&answer).len(), 5);
    // ほかの道（/healthz・無い道）は、200 ms で切れる。
    for path in ["/healthz", "/no/such", "/api/rows/x"] {
        let request = Request::get(path)
            .header(header::HOST, "127.0.0.1:8804")
            .body(Stalled::body(Duration::from_secs(3)))
            .unwrap();
        let started = Instant::now();
        let (status, headers, body) = send(&app, request).await;
        let took = started.elapsed();
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}: {body}");
        let (_, code) = refused(&headers, &body, "Unavailable");
        assert_eq!(code, "errors.tooSlow.ms", "{path}");
        assert!(took < Duration::from_millis(1500), "{path}: {took:?}");
    }

    // /api/rows も、自分の時間切れ（ここでは 300 ms）を過ぎれば 503。
    let app = fake.app_with(Config {
        rows_timeout: Duration::from_millis(300),
        ..Config::default()
    });
    let started = Instant::now();
    let (status, headers, body) = send(&app, get(&day)).await;
    let took = started.elapsed();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (message, code) = refused(&headers, &body, "Unavailable");
    assert_eq!(code, "errors.tooSlow.ms");
    assert_eq!(
        message,
        "時間がかかりすぎた（300 ms）。少し待ってから送り直す"
    );
    assert!(
        took >= Duration::from_millis(300) && took < Duration::from_millis(550),
        "{took:?}"
    );
}
