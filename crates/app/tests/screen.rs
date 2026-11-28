//! 画面（[`App`]）の試験。egui_kittest で、部品を名で引いて見る（絵の比べはしない）。
//!
//! HTTP は使わない: 読めた答え・読めなかった訳・今の時刻を、試験が画面に渡す。日本語の字は、試験の font に無いので、
//! 描けない字を許す（部品は名で引くので、字が描けなくても見られる）。
#![cfg(not(target_arch = "wasm32"))]

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value, json};
use usagescope_app::{App, Failure, Period, REFRESH_MS, Request, Slots, Status};
use usagescope_core::{Answer, Dim};

/// 2026-11-28T12:34:56.789Z（UNIX の時刻。ミリ秒）。
const NOW: i64 = 1_795_869_296_789;

/// 行が 5 つの答え（初めの 2 行は、同じ席・同じ 10 分・同じモデル・同じ種類なので、1 つの点にまとまる → 点は 4 つ）。
fn sample() -> Value {
    json!({
        "asOf": "2026-11-28T12:34:56.789Z", "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z",
        "truncated": false, "truncatedBy": null, "windows": 1, "castlistCalls": 1,
        "actors": ["se.1", "tpm.1"],
        "models": ["claude-opus-5-5", "claude-haiku-5"],
        "roles": ["software-engineer", "tpm"],
        "keys": ["t-1", "t-2"],
        "agents": ["main", "Explore"],
        "rows": {
            "t": [
                "2026-11-27T10:01:00Z", "2026-11-27T10:07:00Z", "2026-11-27T11:00:00Z",
                "2026-11-28T09:00:00Z", "2026-11-28T09:30:00Z",
            ],
            "actor": [0, 0, 0, 1, 1],
            "model": [0, 0, 1, 0, 0],
            "role": [0, 0, 0, 1, 1],
            "key": [0, 0, 0, 1, 1],
            "agent": [0, 0, 1, 0, 0],
            "costMicroUsd": [1_200_000, 300_000, 40_000, 2_500_000, 900_000],
            "inputTokens": [30, 10, 500, 60, 20],
            "outputTokens": [1200, 300, 800, 4000, 900],
            "cacheReadTokens": [90_000, 10_000, 2000, 150_000, 30_000],
            "cacheWriteTokens": [4000, 0, 100, 9000, 0],
            "turns": [3, 1, 2, 6, 2],
            "maxContext": [61_000, 62_000, 9000, 120_000, 80_000],
        },
    })
}

fn answer(json: Value) -> Answer {
    serde_json::from_value(json).unwrap()
}

/// 行の無い答え。
fn empty() -> Answer {
    let mut json = sample();
    for (_, column) in json["rows"].as_object_mut().unwrap() {
        *column = json!([]);
    }
    for table in ["actors", "models", "roles", "keys", "agents"] {
        json[table] = json!([]);
    }
    answer(json)
}

/// 途中までで切れた答え。
fn cut(by: &str) -> Answer {
    let mut json = sample();
    json["truncated"] = json!(true);
    json["truncatedBy"] = json!(by);
    answer(json)
}

/// 画面を、試験の枠に載せる。
fn harness(app: App) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut App| app.ui(ui), app);
    harness.run();
    harness
}

/// 初めの読み（問いを出し、答えを渡す）を済ませた画面。
fn loaded(answer: Answer) -> Harness<'static, App> {
    let mut app = App::new();
    assert!(app.poll(NOW).is_some());
    app.loaded(answer);
    harness(app)
}

/// その名の部品が在るか。
fn shown(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.query_by_label(label).is_some()
}

/// 欄の選び（名 `slot`）を開いて、`item` を選ぶ。
fn choose(harness: &mut Harness<'_, App>, slot: &str, item: &str) {
    harness.get_by_role_and_label(Role::ComboBox, slot).click();
    harness.run();
    harness.get_by_label(item).click();
    harness.run();
}

const READING: &str = "castlist の行を読んでいます…";
const NO_ROWS: &str = "この期間に、使用量の行は有りません。";
const UNREACHABLE: &str = "castlist に届きません";
const RELOAD: &str = "読み直す";
const RETRY: &str = "もう 1 度";

#[test]
fn 初めは_読んでいる字を出し_期間は_31_日_割り当ては既定() {
    let mut app = App::new();
    assert_eq!(app.period(), Period::Month);
    assert_eq!(
        app.slots(),
        Slots {
            x: Dim::Time,
            y: Dim::Cost,
            color: Dim::Model,
            size: Dim::OutputTokens,
        }
    );
    assert!(!app.loading());
    // 初めは、すぐ読む: 今から 31 日遡る期間。
    assert_eq!(
        app.poll(NOW),
        Some(Request {
            from: "2026-10-28T12:34:56Z".to_owned(),
            to: "2026-11-28T12:34:56Z".to_owned(),
        })
    );
    assert!(app.loading());
    assert_eq!(
        app.status(),
        Status {
            state: "loading",
            rows: 0,
            points: 0,
            x: "time",
            y: "cost",
            color: "model",
            size: "outputTokens",
            truncated: "false",
            as_of: String::new(),
        }
    );
    let harness = harness(app);
    assert!(shown(&harness, "usagescope"));
    assert!(shown(&harness, READING));
    for period in ["7 日", "31 日", "90 日", "1 年"] {
        assert!(shown(&harness, period), "{period}");
    }
    // まだ行が無いので、図も、行が無い旨の字も出さない。
    assert!(!shown(&harness, "横: 時刻"));
    assert!(!shown(&harness, NO_ROWS));
    assert!(!shown(&harness, UNREACHABLE));
}

#[test]
fn 読めた行を図にし_data_の欄に書く今の状態を持つ() {
    let harness = loaded(answer(sample()));
    assert!(!shown(&harness, READING));
    // 軸の名と、凡例の題。
    for label in [
        "横: 時刻",
        "縦: 金額 (USD)",
        "色: モデル",
        "大きさ: 出力トークン",
    ] {
        assert!(shown(&harness, label), "{label}");
    }
    // 色の凡例（カテゴリの名。金額の合計が大きい順）。
    assert!(shown(&harness, "claude-opus-5-5"));
    assert!(shown(&harness, "claude-haiku-5"));
    // 上の帯: 読めた時刻（UTC）と、行と点の数。
    assert!(shown(
        &harness,
        "2026-11-28 12:34 UTC に読めた ・ 5 行 ・ 4 点"
    ));
    assert_eq!(
        harness.state().status(),
        Status {
            state: "ready",
            rows: 5,
            points: 4,
            x: "time",
            y: "cost",
            color: "model",
            size: "outputTokens",
            truncated: "false",
            as_of: "2026-11-28T12:34:56.789Z".to_owned(),
        }
    );
    assert!(!harness.state().loading());
}

#[test]
fn 欄を選び替えると_軸の名と凡例の題が替わる() {
    let mut harness = loaded(answer(sample()));
    choose(&mut harness, "X 軸", "回の数");
    assert!(shown(&harness, "横: 回の数"));
    assert!(!shown(&harness, "横: 時刻"));
    choose(&mut harness, "Y 軸", "文脈の長さ");
    assert!(shown(&harness, "縦: 文脈の長さ"));
    assert!(!shown(&harness, "縦: 金額 (USD)"));
    choose(&mut harness, "色", "役割");
    assert!(shown(&harness, "色: 役割"));
    // 色の凡例も、選んだ欄の名に替わる。
    assert!(shown(&harness, "software-engineer"));
    assert!(!shown(&harness, "claude-opus-5-5"));
    choose(&mut harness, "大きさ", "cache 読みトークン");
    assert!(shown(&harness, "大きさ: cache 読みトークン"));
    assert_eq!(
        harness.state().slots(),
        Slots {
            x: Dim::Turns,
            y: Dim::MaxContext,
            color: Dim::Role,
            size: Dim::CacheReadTokens,
        }
    );
    let status = harness.state().status();
    assert_eq!(
        (status.x, status.y, status.color, status.size),
        ("turns", "maxContext", "role", "cacheReadTokens")
    );
    // 数の欄を色にすると、凡例は両端の字（連なる色）。
    choose(&mut harness, "色", "金額 (USD)");
    assert!(shown(&harness, "色: 金額 (USD)"));
    assert!(!shown(&harness, "software-engineer"));
}

#[test]
fn 行が_0_の時は_その旨の字を出し_図は出さない() {
    let harness = loaded(empty());
    assert!(shown(&harness, NO_ROWS));
    assert!(!shown(&harness, "横: 時刻"));
    assert!(!shown(&harness, READING));
    let status = harness.state().status();
    assert_eq!((status.state, status.rows, status.points), ("ready", 0, 0));
}

#[test]
fn 届かない時は_前に読めた行を出したまま_帯に訳と最後に読めた時刻を出す() {
    let mut harness = loaded(answer(sample()));
    assert!(harness.state_mut().poll(NOW + REFRESH_MS).is_some());
    harness.state_mut().failed(Failure::Castlist);
    harness.run();
    assert!(shown(
        &harness,
        "castlist に届きません（サーバーが castlist に聞けません）。出しているのは、2026-11-28 12:34 UTC に読めた行です。"
    ));
    // 前の行は、出したまま。
    assert!(shown(&harness, "横: 時刻"));
    assert!(shown(&harness, "claude-opus-5-5"));
    let status = harness.state().status();
    assert_eq!((status.state, status.rows, status.points), ("ready", 5, 4));
    assert_eq!(status.as_of, "2026-11-28T12:34:56.789Z");
    assert!(!shown(&harness, RETRY));
    // 次に読めたら、帯は消える。
    assert!(harness.state_mut().poll(NOW + 2 * REFRESH_MS).is_some());
    harness.state_mut().loaded(answer(sample()));
    harness.run();
    assert!(harness.query_by_label_contains(UNREACHABLE).is_none());
}

#[test]
fn 初めて開いて届かない時は_訳と_もう_1_度_の_button_を出す() {
    let mut app = App::new();
    assert!(app.poll(NOW).is_some());
    app.failed(Failure::Connect);
    let mut harness = harness(app);
    assert!(shown(&harness, UNREACHABLE));
    assert!(shown(&harness, "usagescope のサーバーにつながりません"));
    assert!(!shown(&harness, READING));
    assert!(!shown(&harness, "横: 時刻"));
    assert_eq!(harness.state().status().state, "error");
    // 自分からは、すぐには読み直さない。
    assert_eq!(harness.state_mut().poll(NOW + 1000), None);
    harness.get_by_label(RETRY).click();
    harness.run();
    assert_eq!(
        harness.state_mut().poll(NOW + 2000),
        Some(Request {
            from: "2026-10-28T12:34:58Z".to_owned(),
            to: "2026-11-28T12:34:58Z".to_owned(),
        })
    );
    // 読んでいる間は、読んでいる字に戻る。
    harness.run();
    assert!(shown(&harness, READING));
    assert_eq!(harness.state().status().state, "loading");
    harness.state_mut().loaded(answer(sample()));
    harness.run();
    assert!(!shown(&harness, UNREACHABLE));
    assert!(shown(&harness, "横: 時刻"));
}

#[test]
fn 途中までの答えには_訳ごとの帯を出す() {
    let pages = "途中まで: 読む頁の上限で止めました。期間を短くすると、全部を読めます。";
    let time = "途中まで: castlist を読む時間の上限で止めました。期間を短くするか、少し待って読み直します。";
    let harness = loaded(cut("pages"));
    assert!(shown(&harness, pages));
    assert!(!shown(&harness, time));
    assert_eq!(harness.state().status().truncated, "pages");
    // 切れていても、読めた行は図にする。
    assert!(shown(&harness, "横: 時刻"));

    let harness = loaded(cut("time"));
    assert!(shown(&harness, time));
    assert!(!shown(&harness, pages));
    assert_eq!(harness.state().status().truncated, "time");

    let harness = loaded(answer(sample()));
    assert!(harness.query_by_label_contains("途中まで").is_none());
}

#[test]
fn 期間を選び替えると_次に読む_from_と_to_が替わる() {
    let mut harness = loaded(answer(sample()));
    // 選び替えるまでは、読み直さない。
    assert_eq!(harness.state_mut().poll(NOW + 1000), None);
    for (label, period, from) in [
        ("7 日", Period::Week, "2026-11-21T12:34:56Z"),
        ("90 日", Period::Quarter, "2026-08-30T12:34:56Z"),
        ("1 年", Period::Year, "2025-11-28T12:34:56Z"),
        ("31 日", Period::Month, "2026-10-28T12:34:56Z"),
    ] {
        harness.get_by_label(label).click();
        harness.run();
        assert_eq!(harness.state().period(), period, "{label}");
        let request = harness.state_mut().poll(NOW).unwrap();
        assert_eq!(request.from, from, "{label}");
        assert_eq!(request.to, "2026-11-28T12:34:56Z", "{label}");
        assert_eq!(
            request.path(),
            format!("/api/rows?from={from}&to=2026-11-28T12:34:56Z"),
            "{label}"
        );
        harness.state_mut().loaded(answer(sample()));
        harness.run();
    }
}

#[test]
fn 前に読み始めてから_10_分たつと読み直しを求め_たたなければ求めない() {
    assert_eq!(REFRESH_MS, 10 * 60 * 1000);
    let mut app = App::new();
    assert!(app.poll(NOW).is_some());
    // 答えが届くまでに 3 秒かかった。
    app.loaded(answer(sample()));
    assert_eq!(app.poll(NOW + 3000), None);
    assert_eq!(app.poll(NOW + REFRESH_MS - 1), None);
    assert!(!app.loading());
    // 10 分は、読み始めた時から数える。
    assert_eq!(
        app.poll(NOW + REFRESH_MS),
        Some(Request {
            from: "2026-10-28T12:44:56Z".to_owned(),
            to: "2026-11-28T12:44:56Z".to_owned(),
        })
    );
    assert!(app.loading());
    // 読んでいる間は、いくら時がたっても、重ねて求めない。
    assert_eq!(app.poll(NOW + 3 * REFRESH_MS), None);
    // 届かなかった後も、次は 10 分後（すぐには求めない）。
    app.failed(Failure::Busy);
    assert_eq!(app.poll(NOW + 2 * REFRESH_MS - 1), None);
    assert!(app.poll(NOW + 2 * REFRESH_MS).is_some());
}

#[test]
fn 読んでいる間は_読み直すを_2_度打てない() {
    let mut harness = loaded(answer(sample()));
    let disabled =
        |harness: &Harness<'_, App>| harness.get_by_label(RELOAD).accesskit_node().is_disabled();
    assert!(!disabled(&harness));
    harness.get_by_label(RELOAD).click();
    harness.run();
    // 1 度打つと、次の機会に読む。
    assert!(harness.state_mut().poll(NOW + 1000).is_some());
    assert!(harness.state().loading());
    harness.run();
    assert!(disabled(&harness));
    // 読んでいる間に打っても、効かない（答えが届いた後に、読み直しを求めない）。
    harness.get_by_label(RELOAD).click();
    harness.run();
    assert_eq!(harness.state_mut().poll(NOW + 2000), None);
    harness.state_mut().loaded(answer(sample()));
    harness.run();
    assert!(!disabled(&harness));
    assert_eq!(harness.state_mut().poll(NOW + 3000), None);
    // 前の行を出したまま読む（読んでいる字には戻らない）。
    assert!(shown(&harness, "横: 時刻"));
    assert!(!shown(&harness, READING));
}
