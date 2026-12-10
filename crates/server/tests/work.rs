//! `GET /api/frame?table=work&from=…&to=…`: castlist の `ListWork`（`GET /api/work`。castlist 3.1.0 から）を、聞かれるたびに読んで、
//! 受け渡しの frame（`hexascope/1`。表 `work`）にして返す、castlist の翻訳の 3 つ目の表。使用量の表と、セッションの id
//! （`entity: "session"`）で結ぶ結び `usage-work` と、セッションのラベル `tpm.compact-window` の欄（圧縮の窓）も見る。
//! 偽の castlist（`common/castlist.rs`）に向けて Router を直に呼び、答えと、偽の castlist が受けた要求（`fake.seen()`）の両方を見る。
mod common;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get as route;
use common::castlist::{
    BARE, Ledger, SE, TPM, as_of, error, fixed, row_at, token, usage_routes, usage_row,
    usage_session, work_row,
};
use common::{Fake, get, refused, send};
use hexascope::Config;
use hexascope_core::frame::{Agg, Column, JoinTable, Joined, Require, Role, Text};
use hexascope_core::join::join;
use hexascope_core::{Frame, NO_NAME, View, Work, Works, work_frame};
use serde_json::{Value, json};

const DAY: (&str, &str) = ("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");

async fn start(ledger: Ledger) -> Fake {
    Fake::start(usage_routes(ledger).0).await
}

/// 仕事の表に聞く path。
fn work(from: &str, to: &str) -> String {
    format!("/api/frame?table=work&from={from}&to={to}")
}

/// 200 の答えを、JSON と、読んで確かめた frame にして返す。
async fn ok(app: &Router, path: &str) -> (Value, Frame) {
    let (status, _, body) = send(app, get(path)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    let json = serde_json::from_str(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
    let frame = Frame::parse(&body).unwrap_or_else(|e| panic!("{e}: {body}"));
    (json, frame)
}

fn texts(frame: &Frame, name: &str) -> Vec<Option<String>> {
    match &frame.columns[frame.index(name).unwrap()] {
        Column::Text(v) => v.clone(),
        other => panic!("{name} は字の列でない: {other:?}"),
    }
}

fn numbers(frame: &Frame, name: &str) -> Vec<Option<f64>> {
    match &frame.columns[frame.index(name).unwrap()] {
        Column::Number(v) => v.clone(),
        other => panic!("{name} は数の列でない: {other:?}"),
    }
}

fn some(names: &[&str]) -> Vec<Option<String>> {
    names.iter().map(|n| Some((*n).to_owned())).collect()
}

/// 使用量の表と仕事の表を、セッションの id で結ぶ結び（どちらの frame の手がかりにも、同じ中身で書く）。
fn usage_work() -> Joined {
    let table = |name: &str| JoinTable {
        source: "castlist".to_owned(),
        table: Some(name.to_owned()),
        within: None,
    };
    Joined {
        id: "usage-work".to_owned(),
        label: Text {
            ja: Some("セッションごとの使用量と仕事".to_owned()),
            en: Some("Usage and work by session".to_owned()),
        },
        tables: vec![table("usage"), table("work")],
        on: "session".to_owned(),
        require: Require::Left(0),
    }
}

/// 窓の端の前後の仕事: 始めの 1 ms 前（入らない）・始めちょうど（入る）・中・終わりの 1 ms 前（入る）・終わりちょうど（入らない）。
/// SE は圧縮の窓のラベルを持ち、TPM は持たず、BARE は頁のセッションに無い。
fn ledger() -> Ledger {
    Ledger::new(Vec::new())
        .sessions(vec![
            usage_session(
                SE,
                "se.1",
                json!({"tpm.role": "se", "tpm.compact-window": "200k"}),
            ),
            usage_session(TPM, "tpm.1", json!({"tpm.role": "tpm"})),
        ])
        .work(vec![
            work_row("w-0", SE, "done", "2026-11-21T23:59:59.999Z", json!({})),
            work_row(
                "w-1",
                SE,
                "review",
                "2026-11-22T00:00:00Z",
                json!({"verdict": "reject", "round": 2, "target": "https://github.com/o/r/pull/1", "targetKind": "pr"}),
            ),
            work_row(
                "w-2",
                TPM,
                "review",
                "2026-11-22T10:00:00.250Z",
                json!({"verdict": "concerns"}),
            ),
            work_row(
                "w-3",
                BARE,
                "incident",
                "2026-11-22T12:00:00Z",
                json!({"incidentType": "safety", "tags": ["guard"]}),
            ),
            work_row("w-4", SE, "merged", "2026-11-22T23:59:59.999Z", json!({})),
            work_row("w-5", SE, "done", "2026-11-23T00:00:00Z", json!({})),
        ])
}

#[tokio::test]
async fn 仕事の表は_list_work_を問いの窓で読み_種類ごとの数と比と圧縮の窓の_frame_にする() {
    let fake = start(ledger()).await;
    let (json, got) = ok(&fake.app(), &work(DAY.0, DAY.1)).await;
    assert_eq!(json["protocol"], "hexascope/1");
    assert_eq!(json["source"]["name"], "castlist");
    assert_eq!(json["table"], "work");
    assert_eq!(json["truncated"], false);
    assert_eq!(got.from, DAY.0);
    assert_eq!(got.to, DAY.1);
    assert_eq!(got.as_of, Some(as_of(0)));

    // 窓は [from, to): 始めちょうどは入り、終わりちょうどは入らない。並びは castlist が返した順。
    assert_eq!(got.rows(), 4);
    assert_eq!(texts(&got, "sessionId"), some(&[SE, TPM, BARE, SE]));
    // 頁のセッションに無いセッションの名は「（無し）」。
    assert_eq!(
        texts(&got, "session"),
        some(&["se.1", "tpm.1", NO_NAME, "se.1"])
    );
    // 圧縮の窓: ラベルが在ればその字、無いセッション・頁に無いセッションは「（無し）」（役割の無いセッションと同じ字）。
    assert_eq!(
        texts(&got, "compactWindow"),
        some(&["200k", NO_NAME, NO_NAME, "200k"])
    );
    assert_eq!(texts(&got, "key"), some(&["t-ytmq"; 4]));
    assert_eq!(
        texts(&got, "kind"),
        some(&["review", "review", "incident", "merged"])
    );
    assert_eq!(
        texts(&got, "verdict"),
        vec![
            Some("reject".to_owned()),
            Some("concerns".to_owned()),
            None,
            None
        ]
    );
    assert_eq!(
        texts(&got, "targetKind"),
        vec![Some("pr".to_owned()), None, None, None]
    );
    let n = |v: [f64; 4]| v.map(Some).to_vec();
    assert_eq!(numbers(&got, "work"), n([1.0; 4]));
    assert_eq!(numbers(&got, "reviews"), n([1.0, 1.0, 0.0, 0.0]));
    assert_eq!(numbers(&got, "rejects"), n([1.0, 0.0, 0.0, 0.0]));
    assert_eq!(numbers(&got, "concerns"), n([0.0, 1.0, 0.0, 0.0]));
    assert_eq!(numbers(&got, "dones"), n([0.0; 4]));
    assert_eq!(numbers(&got, "merges"), n([0.0, 0.0, 0.0, 1.0]));
    assert_eq!(numbers(&got, "incidents"), n([0.0, 0.0, 1.0, 0.0]));
    // 回は、レビューの行の round（送られていなければ 0）。
    assert_eq!(numbers(&got, "rounds"), n([2.0, 0.0, 0.0, 0.0]));
    // 比の列は値を持たない（JSON でも null）。
    assert_eq!(numbers(&got, "rejectRate"), vec![None; 4]);

    // 列の記述: 時刻・セッションの名・セッションの id（鍵・entity session・隠す）・種類（鍵）・主の量は仕事の数。
    let field = |name: &str| &got.fields[got.index(name).unwrap()];
    assert_eq!(field("time").role, Role::Time);
    assert_eq!(field("sessionId").entity.as_deref(), Some("session"));
    assert!(field("sessionId").hidden && field("sessionId").key);
    assert!(field("kind").key);
    assert_eq!(field("compactWindow").role, Role::Dimension);
    assert_eq!(field("compactWindow").label.ja.as_deref(), Some("圧縮の窓"));
    assert_eq!(got.hints.primary, got.index("work"));
    assert_eq!(
        field("rejectRate").agg,
        Agg::Ratio {
            numerator: got.index("rejects").unwrap(),
            denominator: got.index("reviews").unwrap(),
        }
    );
    // 使用量の表と結ぶ結びを書く。
    assert_eq!(got.hints.joined, [usage_work()]);

    // 中身は、翻訳（芯の work_frame）に通した物と同じ。
    let row = |id: &str, name: &str, window: Option<&str>, kind: &str, t: &str| Work {
        t: t.to_owned(),
        session_id: id.to_owned(),
        session: name.to_owned(),
        compact_window: window.map(str::to_owned),
        key: "t-ytmq".to_owned(),
        kind: kind.to_owned(),
        ..Work::default()
    };
    let want = work_frame(&Works {
        as_of: Some(as_of(0)),
        from: DAY.0.to_owned(),
        to: DAY.1.to_owned(),
        cut: None,
        rows: vec![
            Work {
                verdict: Some("reject".to_owned()),
                round: Some(2),
                target_kind: Some("pr".to_owned()),
                ..row(SE, "se.1", Some("200k"), "review", "2026-11-22T00:00:00Z")
            },
            Work {
                verdict: Some("concerns".to_owned()),
                ..row(TPM, "tpm.1", None, "review", "2026-11-22T10:00:00.250Z")
            },
            row(BARE, NO_NAME, None, "incident", "2026-11-22T12:00:00Z"),
            row(
                SE,
                "se.1",
                Some("200k"),
                "merged",
                "2026-11-22T23:59:59.999Z",
            ),
        ],
    });
    assert_eq!(got, want);

    // castlist には、GET /api/work を 1 度。窓は起きた時刻の [from, to) なので、そのまま渡す。
    // 1 頁の数は必ず付け、ほかの絞り（ラベル・セッション・種類）は付けない。Host は 127.0.0.1。
    let seen = fake.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].method, "GET");
    assert_eq!(seen[0].path(), "/api/work");
    let query = seen[0].query();
    assert_eq!(query.len(), 3, "{query:?}");
    assert_eq!(query["from"], "2026-11-22T00:00:00Z");
    assert_eq!(query["to"], "2026-11-23T00:00:00Z");
    assert_eq!(query["maxResults"], "1000");
    assert_eq!(seen[0].header("host"), Some("127.0.0.1"));
}

/// 起きた時刻が 2026-10-0<n>・2026-11-0<n> の仕事（1 頁 2 つの castlist）。
fn spread() -> Ledger {
    let mut rows = Vec::new();
    for month in ["10", "11"] {
        for n in 1..=3 {
            rows.push(work_row(
                &format!("w-{month}-{n}"),
                SE,
                "done",
                &format!("2026-{month}-0{n}T00:00:00Z"),
                json!({}),
            ));
        }
    }
    Ledger::new(Vec::new()).work(rows).cap(2)
}

#[tokio::test]
async fn 仕事の表は_期間を_31_日までの窓に分け_窓ごとに頁を送って読む() {
    let fake = start(spread()).await;
    let (_, got) = ok(
        &fake.app(),
        &work("2026-10-01T00:00:00Z", "2026-11-15T00:00:00Z"),
    )
    .await;
    assert_eq!(got.rows(), 6);
    assert!(!got.truncated);
    let seen = fake.seen();
    // 窓 2 つ（10-01〜11-01・11-01〜11-15）、どちらも 3 行を 2 頁で。
    assert_eq!(seen.len(), 4);
    let windows: Vec<(String, String)> = seen
        .iter()
        .map(|s| (s.query()["from"].clone(), s.query()["to"].clone()))
        .collect();
    let first = (
        "2026-10-01T00:00:00Z".to_owned(),
        "2026-11-01T00:00:00Z".to_owned(),
    );
    let second = (
        "2026-11-01T00:00:00Z".to_owned(),
        "2026-11-15T00:00:00Z".to_owned(),
    );
    assert_eq!(
        windows,
        [first.clone(), first.clone(), second.clone(), second]
    );
    // 頁の印は、もらった字のまま返し、窓が替われば付けない。
    assert_eq!(seen[0].query().get("nextToken"), None);
    assert_eq!(seen[1].query()["nextToken"], token(&first.0, 2));
    assert_eq!(seen[2].query().get("nextToken"), None);
    // asOf は、最後に読んだ頁の物。
    assert_eq!(got.as_of, Some(as_of(3)));
}

#[tokio::test]
async fn 仕事の表は_出来事の表と同じ頁と行の上限で切り_pages_の印を付ける() {
    let fake = start(spread()).await;
    let app = fake.app_with(Config {
        events_max_pages: 3,
        ..Config::default()
    });
    // 頁の上限は、窓をまたいで合わせた数: 初めの窓の 2 頁（3 行）と、次の窓の 1 頁（2 行）で切る。
    let (json, got) = ok(&app, &work("2026-10-01T00:00:00Z", "2026-11-15T00:00:00Z")).await;
    assert_eq!(got.rows(), 5);
    assert!(got.truncated);
    assert_eq!(json["truncatedBy"], "pages");
    assert_eq!(fake.seen().len(), 3);

    let app = fake.app_with(Config {
        events_max_rows: 3,
        ..Config::default()
    });
    let (json, got) = ok(&app, &work("2026-10-01T00:00:00Z", "2026-11-15T00:00:00Z")).await;
    assert_eq!(got.rows(), 3);
    assert_eq!(json["truncatedBy"], "pages");
    // 行の上限までの残りしか頼まない。
    let seen = fake.seen();
    assert_eq!(seen[3].query()["maxResults"], "3");
    assert_eq!(seen[4].query()["maxResults"], "1");
}

#[tokio::test]
async fn 仕事の答えに新しい名の_session_id_sessions_が無い_空なら_読めない答えとして_502() {
    let session = usage_session(SE, "se.1", json!({}));
    let row = work_row("w-1", SE, "done", "2026-11-22T01:00:00Z", json!({}));
    let mut old = row.clone();
    old["actorId"] = old.as_object_mut().unwrap().remove("sessionId").unwrap();
    let mut empty = row.clone();
    empty["sessionId"] = json!("");
    let page = |work: Value, sessions: Option<Value>| {
        let mut body = json!({"asOf": as_of(0), "work": work});
        if let Some(sessions) = sessions {
            body["sessions"] = sessions;
        }
        body
    };
    let answers = [
        // castlist 4.1.0 より前の答え（前の名だけ）。
        (
            "前の名だけ",
            json!({"asOf": as_of(0), "work": [old], "actors": [session]}),
        ),
        (
            "行の sessionId が無い",
            page(json!([old]), Some(json!([session]))),
        ),
        (
            "行の sessionId が空",
            page(json!([empty]), Some(json!([session]))),
        ),
        ("行が在るのに sessions が無い", page(json!([row]), None)),
        (
            "行が在るのに sessions が空",
            page(json!([row]), Some(json!([]))),
        ),
    ];
    for (what, body) in answers {
        let fake = Fake::start(fixed("/api/work", &body)).await;
        let (status, headers, body) = send(&fake.app(), get(&work(DAY.0, DAY.1))).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY, "{what}: {body}");
        let (_, code) = refused(&headers, &body, "BadGateway");
        assert_eq!(code, "errors.upstream", "{what}");
    }
    // 行が無ければ、sessions が空でも（無くても）読める。
    let fake = Fake::start(fixed("/api/work", &page(json!([]), None))).await;
    let (_, got) = ok(&fake.app(), &work(DAY.0, DAY.1)).await;
    assert_eq!(got.rows(), 0);
}

#[tokio::test]
async fn 仕事の表も_castlist_に聞けなければ_502_3_1_0_より前の_castlist_も() {
    // castlist が答えを断る。
    let fake = Fake::start(Router::new().route(
        "/api/work",
        route(|| async {
            error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "InternalError",
                "db is locked",
            )
        }),
    ))
    .await;
    let (status, headers, body) = send(&fake.app(), get(&work(DAY.0, DAY.1))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    let (_, code) = refused(&headers, &body, "BadGateway");
    assert_eq!(code, "errors.upstream");
    assert!(!body.contains("db is locked"), "{body}");

    // /api/work を知らない castlist（3.1.0 より前。道が無いので 404）。
    let fake = Fake::start(Router::new()).await;
    let (status, _, body) = send(&fake.app(), get(&work(DAY.0, DAY.1))).await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
}

#[tokio::test]
async fn 始めが終わりより前でない期間は_castlist_を呼ばずに行の無い仕事の_frame() {
    let fake = start(ledger()).await;
    let (_, got) = ok(&fake.app(), &work(DAY.0, DAY.0)).await;
    assert_eq!(got.table.as_deref(), Some("work"));
    assert_eq!(got.rows(), 0);
    assert!(fake.seen().is_empty());
}

#[tokio::test]
async fn 使用量の_frame_は_圧縮の窓の欄を持ち_手がかりに仕事と結ぶ結びを書き_結んだ点で使用量と仕事の比を並べられる()
 {
    let mut ledger = ledger();
    ledger.rows = vec![
        row_at("u-1", "2026-11-22T01:00:00Z"),
        usage_row(
            "u-2",
            TPM,
            None,
            "2026-11-22T02:00:00Z",
            json!({"costMicroUsd": 500_000}),
        ),
    ];
    let fake = start(ledger).await;
    let app = fake.app();
    let (json, usage) = ok(&app, &format!("/api/frame?from={}&to={}", DAY.0, DAY.1)).await;
    // 圧縮の窓の欄: ラベルの字か「（無し）」。
    assert_eq!(texts(&usage, "compactWindow"), some(&["200k", NO_NAME]));
    // 使用量の frame の手がかりの 2 つ目の結びが usage-work（仕事の frame と同じ中身）。
    assert_eq!(usage.hints.joined[1], usage_work());
    assert_eq!(json["hints"]["joined"][1]["id"], "usage-work");

    // 画面と同じく、2 つの frame を結びで結ぶ: 横に使用量の金額、縦に仕事の差し戻しの率を置ける。
    let (_, work) = ok(&app, &work(DAY.0, DAY.1)).await;
    let tables = ["usage".to_owned(), "events".to_owned(), "work".to_owned()];
    let tables_of = |source: &str| (source == "castlist").then_some(Some(tables.as_slice()));
    let got = join(&usage_work(), &[&usage, &work], tables_of).unwrap();
    let view = View::from_join(&got);
    assert_eq!(view.len(), 2);
    let point = |id: &str| {
        (0..view.len())
            .find(|i| view.text("session", *i) == id)
            .unwrap()
    };
    let (se, tpm) = (point(SE), point(TPM));
    // SE: レビュー 1 つで差し戻し 1。TPM: レビュー 1 つで差し戻し 0。
    assert_eq!(view.number("1.rejectRate", se), Some(1.0));
    assert_eq!(view.number("1.rejectRate", tpm), Some(0.0));
    assert_eq!(view.number("1.roundsPerReview", se), Some(2.0));
    assert_eq!(view.number("0.cost", tpm), Some(0.5));
}

#[tokio::test]
async fn link_の設定を書くと_仕事の表の課題の列にも_link_の型を書く() {
    let fake = start(Ledger::new(Vec::new())).await;
    let app = hexascope::app(&hexascope::config::Settings {
        castlist_links: hexascope_core::parse_castlist_links(
            r#"{"key": [{"url": "https://tracker.example/tasks/{key}"}]}"#,
        )
        .unwrap(),
        ..common::settings(&fake.url())
    });
    let (_, got) = ok(&app, &work(DAY.0, DAY.1)).await;
    let key = &got.fields[got.index("key").unwrap()];
    assert_eq!(key.links.len(), 1);
    assert_eq!(key.links[0].except, [NO_NAME]);
    // 設定が無ければ書かない。
    let (_, got) = ok(&fake.app(), &work(DAY.0, DAY.1)).await;
    assert!(got.fields.iter().all(|f| f.links.is_empty()));
}
