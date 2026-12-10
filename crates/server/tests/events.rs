//! `GET /api/frame?table=events&from=…&to=…`: castlist の `ListEvents`（`GET /api/events`）を、聞かれるたびに読んで、受け渡しの
//! frame（`hexascope/1`。表 `events`）にして返す、castlist の翻訳の 2 つ目の表。使用量の表（`table` を書かないか `usage`）と、
//! セッションの id（`entity: "session"`）で結ぶ結び `usage-events` も見る。偽の castlist（`common/castlist.rs`）に向けて Router を直に呼び、
//! 答えと、偽の castlist が受けた要求（`fake.seen()`）の両方を見る。
mod common;

use std::time::{Duration, Instant};

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get as route;
use common::castlist::{
    BARE, Ledger, SE, TPM, as_of, error, event_row, fixed, row_at, token, usage_routes,
    usage_session,
};
use common::{Fake, get, refused, send, settings};
use hexascope::Config;
use hexascope::config::Settings;
use hexascope_core::frame::{Agg, Column, JoinTable, Joined, Require, Role, Text};
use hexascope_core::{Event, Events, Frame, events_frame};
use serde_json::{Value, json};

const DAY: (&str, &str) = ("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");

/// 偽の castlist を、この行で起こす。
async fn start(ledger: Ledger) -> Fake {
    Fake::start(usage_routes(ledger).0).await
}

/// 出来事の表に聞く path。
fn events(from: &str, to: &str) -> String {
    format!("/api/frame?table=events&from={from}&to={to}")
}

/// 200 の答えを、JSON と、読んで確かめた frame にして返す。
async fn ok(app: &Router, path: &str) -> (HeaderMap, Value, Frame) {
    let (status, headers, body) = send(app, get(path)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    let json = serde_json::from_str(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
    let frame = Frame::parse(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
    (headers, json, frame)
}

fn texts(frame: &Frame, name: &str) -> Vec<Option<String>> {
    match &frame.columns[frame
        .index(name)
        .unwrap_or_else(|| panic!("{name} の列が無い"))]
    {
        Column::Text(v) => v.clone(),
        other => panic!("{name} は字の列でない: {other:?}"),
    }
}

fn numbers(frame: &Frame, name: &str) -> Vec<Option<f64>> {
    match &frame.columns[frame
        .index(name)
        .unwrap_or_else(|| panic!("{name} の列が無い"))]
    {
        Column::Number(v) => v.clone(),
        other => panic!("{name} は数の列でない: {other:?}"),
    }
}

/// 答えの行の時刻（列 `time` の、JSON に書かれた字）。
fn times(json: &Value, frame: &Frame) -> Vec<String> {
    json["values"][frame.index("time").unwrap()]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap().to_owned())
        .collect()
}

fn some(names: &[&str]) -> Vec<Option<String>> {
    names.iter().map(|n| Some((*n).to_owned())).collect()
}

/// 使用量の表と出来事の表を、セッションの id で結ぶ結び（どちらの frame の手がかりにも、同じ中身で書く）。
fn usage_events() -> Joined {
    let table = |name: &str| JoinTable {
        source: "castlist".to_owned(),
        table: Some(name.to_owned()),
        within: None,
    };
    Joined {
        id: "usage-events".to_owned(),
        label: Text {
            ja: Some("セッションごとの使用量と出来事の数".to_owned()),
            en: Some("Usage and event count by session".to_owned()),
        },
        tables: vec![table("usage"), table("events")],
        on: "session".to_owned(),
        require: Require::Left(0),
    }
}

/// 窓の端の前後の出来事: 始めの 1 ms 前（入らない）・始めちょうど（入る）・中・終わりの 1 ms 前（入る）・終わりちょうど（入らない）。
fn ledger() -> Ledger {
    Ledger::new(Vec::new()).events(vec![
        event_row("e-0", SE, "se.1", "entered", "2026-11-21T23:59:59.999Z"),
        event_row("e-1", SE, "se.1", "entered", "2026-11-22T00:00:00Z"),
        // 出し手の違うセッションが、同じ名を持つ（id で分ける）。
        event_row("e-2", TPM, "se.1", "compacted", "2026-11-22T10:00:00.250Z"),
        event_row("e-3", SE, "se.1", "exited", "2026-11-22T23:59:59.999Z"),
        event_row("e-4", BARE, "x.1", "entered", "2026-11-23T00:00:00Z"),
    ])
}

/// 受けた時刻が `2026-11-22T0<n>:00:00Z` の出来事 5 つ（1 頁 2 つの castlist）。
fn five() -> Ledger {
    Ledger::new(Vec::new())
        .events(
            (1..=5)
                .map(|n| {
                    event_row(
                        &format!("e-{n}"),
                        SE,
                        "se.1",
                        "compacted",
                        &format!("2026-11-22T0{n}:00:00Z"),
                    )
                })
                .collect(),
        )
        .cap(2)
}

#[tokio::test]
async fn 出来事の表は_list_events_を問いの窓で読み_セッションの_id_種類_数の_frame_にする() {
    let fake = start(ledger()).await;
    let (_, json, got) = ok(&fake.app(), &events(DAY.0, DAY.1)).await;
    assert_eq!(json["protocol"], "hexascope/1");
    assert_eq!(json["source"]["name"], "castlist");
    assert_eq!(json["table"], "events");
    assert_eq!(json["next"], Value::Null);
    assert_eq!(json["truncated"], false);
    assert_eq!(json.get("truncatedBy"), None, "{json}");
    assert_eq!(got.from, DAY.0);
    assert_eq!(got.to, DAY.1);
    assert_eq!(got.as_of, Some(as_of(0)));

    // 窓は [from, to): 始めちょうどは入り、終わりちょうどは入らない。並びは castlist が受けた順。
    assert_eq!(
        times(&json, &got),
        [
            "2026-11-22T00:00:00.000Z",
            "2026-11-22T10:00:00.250Z",
            "2026-11-22T23:59:59.999Z",
        ]
    );
    assert_eq!(texts(&got, "sessionId"), some(&[SE, TPM, SE]));
    assert_eq!(texts(&got, "session"), some(&["se.1", "se.1", "se.1"]));
    assert_eq!(
        texts(&got, "type"),
        some(&["entered", "compacted", "exited"])
    );
    // 数は、どの行も 1（束ねた点の数は、出来事の数）。
    assert_eq!(numbers(&got, "events"), [Some(1.0); 3]);

    // 列: 時刻・セッションの名・セッションの id（鍵。結びの entity session。画面には出さない）・種類（鍵）・数（主の量）。
    let names: Vec<&str> = got.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["time", "session", "sessionId", "type", "events"]);
    let field = |name: &str| &got.fields[got.index(name).unwrap()];
    assert_eq!(field("time").role, Role::Time);
    assert_eq!(field("sessionId").entity.as_deref(), Some("session"));
    assert!(field("sessionId").hidden && field("sessionId").key);
    assert!(field("type").key && !field("type").hidden);
    assert_eq!(field("session").entity, None);
    assert_eq!(field("events").role, Role::Measure);
    assert_eq!(field("events").agg, Agg::Sum);
    assert_eq!(got.hints.primary, got.index("events"));
    // 使用量の表と同じ結びを書く。
    assert_eq!(got.hints.joined, [usage_events()]);

    // 中身は、翻訳（芯の events_frame）に通した物と同じ。
    let row = |id: &str, name: &str, kind: &str, t: &str| Event {
        t: t.to_owned(),
        session_id: id.to_owned(),
        session: name.to_owned(),
        kind: kind.to_owned(),
    };
    let want = events_frame(&Events {
        as_of: Some(as_of(0)),
        from: DAY.0.to_owned(),
        to: DAY.1.to_owned(),
        cut: None,
        rows: vec![
            row(SE, "se.1", "entered", "2026-11-22T00:00:00Z"),
            row(TPM, "se.1", "compacted", "2026-11-22T10:00:00.250Z"),
            row(SE, "se.1", "exited", "2026-11-22T23:59:59.999Z"),
        ],
    });
    assert_eq!(got, want);

    // castlist には、GET /api/events を 1 度。窓は受けた時刻の両端を含むので、終わりは to の 1 ms 前。
    // 1 頁の数は必ず付け、ほかの絞り（種類・セッションなど）は付けない。Host は 127.0.0.1。
    let seen = fake.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "GET");
    assert_eq!(seen[0].path(), "/api/events");
    let query = seen[0].query();
    assert_eq!(query.len(), 3, "{query:?}");
    assert_eq!(query["from"], "2026-11-22T00:00:00Z");
    assert_eq!(query["to"], "2026-11-22T23:59:59.999Z");
    assert_eq!(query["maxResults"], "1000");
    assert_eq!(seen[0].header("host"), Some("127.0.0.1"));
}

#[tokio::test]
async fn 出来事の表は_頁を送って読み_次の頁の印をもらったまま返す() {
    let fake = start(five()).await;
    let (_, json, got) = ok(&fake.app(), &events(DAY.0, DAY.1)).await;
    assert_eq!(got.rows(), 5);
    assert_eq!(
        times(&json, &got),
        (1..=5)
            .map(|n| format!("2026-11-22T0{n}:00:00.000Z"))
            .collect::<Vec<_>>()
    );
    assert!(!got.truncated);
    // asOf は、最後に読んだ頁の物。
    assert_eq!(got.as_of, Some(as_of(2)));
    let seen = fake.seen();
    assert_eq!(seen.len(), 3);
    assert_eq!(seen[0].query().get("nextToken"), None);
    // 印は、URL にそのまま書けない字を含んだまま、もらった字で返す。
    assert_eq!(
        seen[1].query()["nextToken"],
        token("2026-11-22T00:00:00Z", 2)
    );
    assert_eq!(
        seen[2].query()["nextToken"],
        token("2026-11-22T00:00:00Z", 4)
    );
    // 窓は 1 つ（出来事の窓に長さの上限は無いので、期間を分けない）。
    for s in &seen {
        assert_eq!(s.query()["from"], "2026-11-22T00:00:00Z");
        assert_eq!(s.query()["to"], "2026-11-22T23:59:59.999Z");
    }

    // 31 日を超える期間も、窓に分けずに 1 度に聞く。
    let fake = start(five()).await;
    let (_, _, got) = ok(
        &fake.app(),
        &events("2026-10-01T00:00:00Z", "2026-12-01T00:00:00Z"),
    )
    .await;
    assert_eq!(got.rows(), 5);
    let seen = fake.seen();
    assert_eq!(seen.len(), 3);
    assert_eq!(seen[0].query()["from"], "2026-10-01T00:00:00Z");
    assert_eq!(seen[0].query()["to"], "2026-11-30T23:59:59.999Z");
}

#[tokio::test]
async fn 出来事の表は_頁の上限で切ると_そこまでの行に_truncated_と_pages_の印を付ける() {
    assert_eq!(hexascope::EVENTS_MAX_PAGES, 20);
    assert_eq!(
        Config::default().events_max_pages,
        hexascope::EVENTS_MAX_PAGES
    );
    let day = events(DAY.0, DAY.1);
    let fake = start(five()).await;
    // 上限 2 頁: 3 頁目が在るので、2 頁（4 行）で切れる。
    let app = fake.app_with(Config {
        events_max_pages: 2,
        ..Config::default()
    });
    let (_, json, got) = ok(&app, &day).await;
    assert_eq!(got.rows(), 4);
    assert!(got.truncated);
    assert_eq!(json["truncatedBy"], "pages");
    assert_eq!(got.as_of, Some(as_of(1)));
    assert_eq!(fake.seen().len(), 2);

    // 上限ちょうどで読み終えた時は、切れていない。
    let app = fake.app_with(Config {
        events_max_pages: 3,
        ..Config::default()
    });
    let (_, json, got) = ok(&app, &day).await;
    assert_eq!(got.rows(), 5);
    assert!(!got.truncated);
    assert_eq!(json.get("truncatedBy"), None, "{json}");
    assert_eq!(fake.seen().len(), 2 + 3);

    // 使用量の頁の上限（max_pages）は、出来事の表には効かない。
    let app = fake.app_with(Config {
        max_pages: 1,
        ..Config::default()
    });
    let (_, _, got) = ok(&app, &day).await;
    assert_eq!(got.rows(), 5);
    assert!(!got.truncated);
}

#[tokio::test]
async fn 出来事の表は_行の上限まで_残りの数だけを頼み_越える分が在れば_pages_の印を付ける() {
    assert_eq!(hexascope::EVENTS_PAGE_SIZE, 1000);
    assert_eq!(hexascope::EVENTS_MAX_ROWS, 20_000);
    assert_eq!(
        Config::default().events_max_rows,
        hexascope::EVENTS_MAX_ROWS
    );
    let day = events(DAY.0, DAY.1);
    let fake = start(five()).await;
    // 上限 3 行: 1 頁目は 3 つを頼み（castlist は 2 つ返す）、2 頁目は残りの 1 つだけを頼む。まだ在るので切れる。
    let app = fake.app_with(Config {
        events_max_rows: 3,
        ..Config::default()
    });
    let (_, json, got) = ok(&app, &day).await;
    assert_eq!(got.rows(), 3);
    assert!(got.truncated);
    assert_eq!(json["truncatedBy"], "pages");
    let seen = fake.seen();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].query()["maxResults"], "3");
    assert_eq!(seen[1].query()["maxResults"], "1");

    // 上限ちょうどの行で読み終えた時は、切れていない。
    let app = fake.app_with(Config {
        events_max_rows: 5,
        ..Config::default()
    });
    let (_, json, got) = ok(&app, &day).await;
    assert_eq!(got.rows(), 5);
    assert!(!got.truncated);
    assert_eq!(json.get("truncatedBy"), None, "{json}");
    let seen = fake.seen();
    assert_eq!(seen.len(), 2 + 3);
    assert_eq!(seen[4].query()["maxResults"], "1");
}

#[tokio::test]
async fn 出来事の表は_使用量と別の時間の枠で読み_越えると_time_の印を付ける() {
    assert_eq!(hexascope::EVENTS_BUDGET, Duration::from_secs(5));
    assert_eq!(Config::default().events_budget, hexascope::EVENTS_BUDGET);
    assert!(hexascope::EVENTS_BUDGET < hexascope::UPSTREAM_BUDGET);
    // 2 回目の問いから、答えるのに 3 秒かかる castlist。出来事の枠は 400 ms（使用量の枠は既定の 15 秒のまま）。
    let fake = start(five().slow_after(1, Duration::from_secs(3))).await;
    let app = fake.app_with(Config {
        events_budget: Duration::from_millis(400),
        ..Config::default()
    });
    let started = Instant::now();
    let (_, json, got) = ok(&app, &events(DAY.0, DAY.1)).await;
    let took = started.elapsed();
    assert_eq!(got.rows(), 2);
    assert!(got.truncated);
    assert_eq!(json["truncatedBy"], "time");
    assert_eq!(got.as_of, Some(as_of(0)));
    assert_eq!(fake.seen().len(), 2);
    assert!(
        took >= Duration::from_millis(400) && took < Duration::from_millis(2000),
        "出来事の枠（400 ms）で切り、遅い頁（3 秒）を待たない: {took:?}"
    );

    // 1 頁も読めずに枠が尽きた時は、「途中まで」の空の答えでなく 503。
    let fake = start(five().slow(Duration::from_secs(5))).await;
    let app = fake.app_with(Config {
        events_budget: Duration::from_millis(300),
        ..Config::default()
    });
    let (status, headers, body) = send(&app, get(&events(DAY.0, DAY.1))).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (_, code) = refused(&headers, &body, "Unavailable");
    assert_eq!(code, "errors.rows.waited");
}

#[tokio::test]
async fn 使用量と出来事を同時に聞いても_castlist_を読むのは_1_度に_1_つで_並びも分け合う() {
    // どの問いにも 300 ms かかる castlist。
    let ledger = Ledger::new(vec![row_at("u-1", "2026-11-22T01:00:00Z")])
        .events(vec![event_row(
            "e-1",
            SE,
            "se.1",
            "entered",
            "2026-11-22T01:00:00Z",
        )])
        .slow(Duration::from_millis(300));
    let (routes, gauge) = usage_routes(ledger);
    let fake = Fake::start(routes).await;
    let app = fake.app();
    let usage = format!("/api/frame?from={}&to={}", DAY.0, DAY.1);
    let paths = [&usage, &events(DAY.0, DAY.1)].map(String::clone);
    // 1 つが読み、4 つが待つ（使用量と出来事を交互に）。
    let mut waiting = Vec::new();
    for n in 0..5 {
        let (app, path) = (app.clone(), paths[n % 2].clone());
        waiting.push(tokio::spawn(async move { send(&app, get(&path)).await }));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    // 6 つ目（出来事）は、使用量と同じ並びが一杯なので、並ばせずに断る。
    let (status, headers, body) = send(&app, get(&paths[1])).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (_, code) = refused(&headers, &body, "Unavailable");
    assert_eq!(code, "errors.rows.busy");
    for task in waiting {
        let (status, _, body) = task.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(Frame::parse(&body).unwrap().rows(), 1);
    }
    assert_eq!(fake.seen().len(), 5);
    assert_eq!(gauge.most(), 1, "castlist を同時に読むのは 1 つ");
}

#[tokio::test]
async fn 表の名_usage_は今の使用量の_frame_知らない表は_404_形の悪い名は_400_で_castlist_を呼ばない()
 {
    let ledger = Ledger::new(vec![row_at("u-1", "2026-11-22T01:00:00Z")])
        .sessions(vec![usage_session(SE, "se.1", json!({}))])
        .events(vec![event_row(
            "e-1",
            SE,
            "se.1",
            "entered",
            "2026-11-22T01:00:00Z",
        )]);
    let fake = start(ledger).await;
    let app = fake.app();
    let (_, _, plain) = ok(&app, &format!("/api/frame?from={}&to={}", DAY.0, DAY.1)).await;
    let (_, _, usage) = ok(
        &app,
        &format!("/api/frame?table=usage&from={}&to={}", DAY.0, DAY.1),
    )
    .await;
    assert_eq!(plain.table.as_deref(), Some("usage"));
    // asOf は、偽の castlist が問いごとに進める。ほかは同じ。
    assert_eq!(
        Frame {
            as_of: usage.as_of.clone(),
            ..plain
        },
        usage
    );
    // source=castlist と書いても同じ翻訳。
    let (_, _, got) = ok(
        &app,
        &format!(
            "/api/frame?source=castlist&table=events&from={}&to={}",
            DAY.0, DAY.1
        ),
    )
    .await;
    assert_eq!(got.table.as_deref(), Some("events"));
    let called = fake.seen().len();
    assert_eq!(called, 3);

    // 知らない表は 404（知らないデータソースと同じ形）。
    for path in [
        format!("/api/frame?table=issues&from={}&to={}", DAY.0, DAY.1),
        format!(
            "/api/frame?source=castlist&table=issues&from={}&to={}",
            DAY.0, DAY.1
        ),
    ] {
        let (status, headers, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {body}");
        let (message, code) = refused(&headers, &body, "NotFound");
        assert_eq!(code, "errors.table.unknown");
        assert_eq!(message, "知らない表の名");
    }
    // 形の悪い表の名は、外のデータソースと同じ 400。
    let (status, headers, body) = send(
        &app,
        get(&format!(
            "/api/frame?table=Bad!&from={}&to={}",
            DAY.0, DAY.1
        )),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (_, code) = refused(&headers, &body, "ValidationException");
    assert_eq!(code, "errors.source.table");
    // 出来事の表も、引数の誤りは使用量と同じ 400。
    let (status, headers, body) = send(&app, get("/api/frame?table=events")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let (_, code) = refused(&headers, &body, "ValidationException");
    assert_eq!(code, "errors.rows.missing");
    assert_eq!(fake.seen().len(), called);
}

#[tokio::test]
async fn 始めが終わりより前でない期間は_castlist_を呼ばずに行の無い出来事の_frame() {
    let fake = start(ledger()).await;
    let (_, json, got) = ok(&fake.app(), &events(DAY.0, DAY.0)).await;
    assert_eq!(got.table.as_deref(), Some("events"));
    assert_eq!(got.rows(), 0);
    assert_eq!(got.as_of, None);
    assert_eq!(json["truncated"], false);
    assert!(fake.seen().is_empty());
}

#[tokio::test]
async fn 出来事の行に新しい名の_session_id_session_name_が無い_空なら_読めない答えとして_502() {
    let row = event_row("e-1", SE, "se.1", "entered", "2026-11-22T01:00:00Z");
    let renamed = |from: &str, to: &str| {
        let mut row = row.clone();
        let value = row.as_object_mut().unwrap().remove(from).unwrap();
        row[to] = value;
        row
    };
    let emptied = |name: &str| {
        let mut row = row.clone();
        row[name] = json!("");
        row
    };
    // castlist 4.1.0 より前の行（前の名だけ）。
    let mut old = renamed("sessionId", "actorId");
    old["actorName"] = old.as_object_mut().unwrap().remove("sessionName").unwrap();
    let rows = [
        ("前の名だけ", old),
        ("sessionId が無い", renamed("sessionId", "actorId")),
        ("sessionName が無い", renamed("sessionName", "actorName")),
        ("sessionId が空", emptied("sessionId")),
        ("sessionName が空", emptied("sessionName")),
    ];
    for (what, row) in rows {
        let body = json!({"asOf": as_of(0), "events": [row]});
        let fake = Fake::start(fixed("/api/events", &body)).await;
        let (status, headers, body) = send(&fake.app(), get(&events(DAY.0, DAY.1))).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY, "{what}: {body}");
        let (_, code) = refused(&headers, &body, "BadGateway");
        assert_eq!(code, "errors.upstream", "{what}");
    }
}

#[tokio::test]
async fn 出来事の表も_castlist_に聞けなければ_502() {
    let fake = Fake::start(Router::new().route(
        "/api/events",
        route(|| async {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "InternalError",
                "db is locked",
            )
        }),
    ))
    .await;
    let (status, headers, body) = send(&fake.app(), get(&events(DAY.0, DAY.1))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    let (_, code) = refused(&headers, &body, "BadGateway");
    assert_eq!(code, "errors.upstream");
    assert!(!body.contains("db is locked"), "{body}");
}

#[tokio::test]
async fn 使用量の_frame_のセッションの_id_は_entity_session_で_手がかりに出来事と結ぶ結びを書く() {
    let ledger = Ledger::new(vec![row_at("u-1", "2026-11-22T01:00:00Z")])
        .sessions(vec![usage_session(SE, "se.1", json!({}))]);
    let fake = start(ledger).await;
    let (_, json, got) = ok(
        &fake.app(),
        &format!("/api/frame?from={}&to={}", DAY.0, DAY.1),
    )
    .await;
    let at = got.index("sessionId").unwrap();
    assert_eq!(got.fields[at].entity.as_deref(), Some("session"));
    assert!(got.fields[at].hidden);
    // 名の列には書かない（名は、出し手の違うセッションで重なりうる）。
    assert_eq!(got.fields[got.index("session").unwrap()].entity, None);
    assert_eq!(json["fields"][at]["entity"], "session");
    // 出来事と結ぶ結びが初め（仕事と結ぶ結びは tests/work.rs で見る）。
    assert_eq!(got.hints.joined[0], usage_events());
    assert_eq!(
        json["hints"]["joined"][0],
        json!({
            "id": "usage-events",
            "label": {"ja": "セッションごとの使用量と出来事の数", "en": "Usage and event count by session"},
            "tables": [
                {"source": "castlist", "table": "usage"},
                {"source": "castlist", "table": "events"},
            ],
            "on": "session",
            "require": {"left": 0},
        })
    );
}

#[tokio::test]
async fn 用語集の_url_を設定すると_出来事の表のセッションの欄にも用語の項の_url_を書き_無ければ書かない()
 {
    let fake = start(ledger()).await;
    let app = hexascope::app(&Settings {
        castlist_glossary: Some("http://127.0.0.1:8808".to_owned()),
        ..settings(&fake.url())
    });
    let (_, json, got) = ok(&app, &events(DAY.0, DAY.1)).await;
    let term = |name: &str| {
        got.fields[got.index(name).unwrap()]
            .term
            .clone()
            .map(|t| t.url)
    };
    assert_eq!(
        term("session").as_deref(),
        Some("http://127.0.0.1:8808/glossary/castlist.session")
    );
    for name in ["time", "sessionId", "type", "events"] {
        assert_eq!(term(name), None, "{name}");
    }
    let session = json["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "session")
        .unwrap();
    assert_eq!(
        session["term"],
        "http://127.0.0.1:8808/glossary/castlist.session"
    );
    // 設定が無ければ、どの列にも書かない。
    let (_, json, got) = ok(&fake.app(), &events(DAY.0, DAY.1)).await;
    assert!(got.fields.iter().all(|f| f.term.is_none()));
    assert!(
        json["fields"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f.get("term").is_none()),
        "{json}"
    );
}

#[tokio::test]
async fn link_の設定を書くと_出来事の表のセッションの欄にも_隠した_id_を置き字にした型を書く() {
    let fake = start(ledger()).await;
    let app = hexascope::app(&Settings {
        castlist_links: hexascope_core::parse_castlist_links(
            r#"{"session": [{"url": "https://tracker.example/people/{sessionId}"}], "key": [{"url": "https://tracker.example/tasks/{key}"}]}"#,
        )
        .unwrap(),
        ..settings(&fake.url())
    });
    let (_, _, got) = ok(&app, &events(DAY.0, DAY.1)).await;
    for field in &got.fields {
        let want = usize::from(field.name == "session");
        assert_eq!(field.links.len(), want, "{}", field.name);
    }
    let session = &got.fields[got.index("session").unwrap()];
    assert_eq!(
        session.links[0].url,
        "https://tracker.example/people/{sessionId}"
    );
}
