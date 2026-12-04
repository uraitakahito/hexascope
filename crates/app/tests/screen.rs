//! 画面（[`App`]）の試験。egui_kittest で、部品を名で引いて見る（絵の比べはしない）。
//!
//! HTTP は使わない: 読めた答え・読めなかった訳・今の時刻を、試験が画面に渡す。日本語の字は、試験の font に無いので、
//! 描けない字を許す（部品は名で引くので、字が描けなくても見られる）。
#![cfg(not(target_arch = "wasm32"))]

use egui::accesskit::Role;
use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

use hexascope_app::{
    Aligns, App, Config, Docs, Failure, Period, REFRESH_MS, Renderer, Request, Scene, Screen,
    Slots, SpaceSlots, Spacings, Start, Status,
};
use hexascope_core::{
    Answer, Axis, Dim, Eye, Matrix, ORIGIN, Rect, Spacing, Span, Window, project,
};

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
        "agents": ["main", "Explore"], "withoutCosts": 0,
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
            // 金額の内訳（4 つの和は金額）。書きの額の順（点 3・2・0・1）は、金額の順（点 2・0・3・1）と違う。
            "cacheReadCostMicroUsd": [1_000_000, 200_000, 5000, 2_000_000, 200_000],
            "cacheWriteCostMicroUsd": [100_000, 50_000, 30_000, 200_000, 600_000],
            "outputCostMicroUsd": [99_900, 49_900, 4900, 299_900, 99_900],
            "inputCostMicroUsd": [100, 100, 100, 100, 100],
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

/// その名の部品が在るか。軸の名（`横: 時刻`・`X: モデル` など）は、後ろに「1 マス」の字が付いていても在るとみなす
/// （[`axis_label`]）。
fn shown(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.query_by_label(label).is_some() || axis_label(harness, label).is_some()
}

/// 軸の名の部品の字（`横: 回の数　1 マス = 100`・`X: 回の数（1 マス 50）` の形）。`name` は「1 マス」の前の名。
fn axis_label(harness: &Harness<'_, App>, name: &str) -> Option<String> {
    let heads = [format!("{name}　1 マス = "), format!("{name}（1 マス ")];
    harness
        .query_all_by_label_contains(name)
        .filter_map(|node| {
            node.accesskit_node()
                .value()
                .or(node.accesskit_node().label())
        })
        .find(|text| text == name || heads.iter().any(|h| text.starts_with(h.as_str())))
}

/// 軸の名の部品（後ろに「1 マス」の字が付いていてもよい）。
fn axis_node<'a>(harness: &'a Harness<'_, App>, name: &str) -> egui_kittest::Node<'a> {
    let text = axis_label(harness, name).unwrap_or_else(|| panic!("軸の名「{name}」が在る"));
    harness.get_by(move |node| {
        node.role() == Role::Label && node.value().as_deref() == Some(text.as_str())
    })
}

/// 欄の選び（名 `slot`）を開いて、`item` を選ぶ。
fn choose(harness: &mut Harness<'_, App>, slot: &str, item: &str) {
    assert!(combo(harness, slot), "欄の選び「{slot}」が在る");
    harness.get_by_role_and_label(Role::ComboBox, slot).click();
    harness.run();
    // 欄の一覧は、見える枠に収まらなければ巻く（試験の窓では下の欄が枠の外に出る）。人と同じく、巻いてから押す。
    harness.get_by_label(item).scroll_to_me();
    harness.run();
    harness.get_by_label(item).click();
    harness.run();
}

/// その名の欄の選びが在るか。
fn combo(harness: &Harness<'_, App>, slot: &str) -> bool {
    harness
        .query_by_role_and_label(Role::ComboBox, slot)
        .is_some()
}

/// その名の部品（上の帯の切り替えなど）を押す。
fn press(harness: &mut Harness<'_, App>, label: &str) {
    assert!(shown(harness, label), "「{label}」が在る");
    harness.get_by_label(label).click();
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
            spacing: Spacings::default(),
            align: Aligns::default(),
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
            view: "scatter",
            x: "time",
            y: "cost",
            color: "model",
            size: "outputTokens",
            z: "",
            x_scale: "",
            y_scale: "log",
            z_scale: "",
            align: String::new(),
            align_note: "none",
            selected: String::new(),
            renderer: "",
            drawn: 0,
            probe: String::new(),
            probe_outside: String::new(),
            origin: String::new(),
            window: String::new(),
            playing: false,
            inside: 0,
            listed: 0,
            filter: String::new(),
            truncated: "false",
            panes: "scatter".to_owned(),
            sheet: "shut",
            as_of: String::new(),
            lang: "ja",
            docs: "off",
            kind: "usage",
            four_keys: "off",
            issues: 0,
            issue: String::new(),
            issue_link: String::new(),
            issue_probe: String::new(),
            weeks: 0,
            recorded: false,
            inferred: 0,
        }
    );
    let harness = harness(app);
    assert!(shown(&harness, "hexascope"));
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
fn 初めの状態を渡すと_その期間で読み_その割り当てで出す() {
    let start = Start::parse("#days=7&x=model&y=cost&color=role&size=turns");
    let mut app = App::starting(start);
    assert_eq!(app.period(), Period::Week);
    assert_eq!(
        app.slots(),
        Slots {
            x: Dim::Model,
            y: Dim::Cost,
            color: Dim::Role,
            size: Dim::Turns,
            spacing: Spacings::default(),
            align: Aligns::default(),
        }
    );
    // まだ何も読んでいない。初めに読むのは、渡した期間（今から 7 日遡る）。
    assert!(!app.loading());
    assert_eq!(
        app.poll(NOW),
        Some(Request {
            from: "2026-11-21T12:34:56Z".to_owned(),
            to: "2026-11-28T12:34:56Z".to_owned(),
        })
    );
    let status = app.status();
    assert_eq!(status.state, "loading");
    assert_eq!(
        (status.x, status.y, status.color, status.size),
        ("model", "cost", "role", "turns")
    );
    // 読めたら、渡した割り当ての図（軸の名と凡例の題）を出す。
    app.loaded(answer(sample()));
    let harness = harness(app);
    for label in ["横: モデル", "縦: 金額 (USD)", "色: 役割", "大きさ: 回の数"] {
        assert!(shown(&harness, label), "{label}");
    }
    // 既定の初めの状態を渡した画面は、`App::new` と同じ。
    let mut plain = App::starting(Start::default());
    assert_eq!(plain.period(), Period::Month);
    assert_eq!(plain.slots(), Slots::default());
    assert_eq!(plain.poll(NOW), App::new().poll(NOW));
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
            view: "scatter",
            x: "time",
            y: "cost",
            color: "model",
            size: "outputTokens",
            z: "",
            x_scale: "",
            y_scale: "log",
            z_scale: "",
            align: String::new(),
            align_note: "none",
            selected: String::new(),
            renderer: "",
            drawn: 0,
            probe: String::new(),
            probe_outside: String::new(),
            origin: String::new(),
            window: String::new(),
            playing: false,
            inside: 4,
            listed: 4,
            filter: String::new(),
            truncated: "false",
            panes: "scatter".to_owned(),
            sheet: "shut",
            as_of: "2026-11-28T12:34:56.789Z".to_owned(),
            lang: "ja",
            docs: "off",
            kind: "usage",
            four_keys: "off",
            issues: 0,
            issue: String::new(),
            issue_link: String::new(),
            issue_probe: String::new(),
            weeks: 0,
            recorded: false,
            inferred: 0,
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
            spacing: Spacings::default(),
            align: Aligns::default(),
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
    // 題は訳ごと: hexascope のサーバーにつながらない時に、castlist の名を出さない。
    assert!(shown(&harness, "サーバーにつながりません"));
    assert!(!shown(&harness, UNREACHABLE));
    assert!(shown(&harness, "hexascope のサーバーにつながりません"));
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
    assert!(!shown(&harness, "サーバーにつながりません"));
    assert!(shown(&harness, "横: 時刻"));
}

#[test]
fn 帯と題は_読めなかった訳ごと_castlist_の名は_castlist_に聞けない時だけ() {
    for (why, title, line) in [
        (
            Failure::Castlist,
            "castlist に届きません",
            "castlist に届きません（サーバーが castlist に聞けません）。出しているのは、2026-11-28 12:34 UTC に読めた行です。",
        ),
        (
            Failure::Connect,
            "サーバーにつながりません",
            "サーバーにつながりません（hexascope のサーバーにつながりません）。出しているのは、2026-11-28 12:34 UTC に読めた行です。",
        ),
        (
            Failure::Busy,
            "いまは読めません",
            "いまは読めません（サーバーが混んでいるか、時間がかかりすぎました）。出しているのは、2026-11-28 12:34 UTC に読めた行です。",
        ),
        (
            Failure::Status(400),
            "読めません",
            "読めません（サーバーの答えが 400 でした）。出しているのは、2026-11-28 12:34 UTC に読めた行です。",
        ),
        (
            Failure::Unreadable,
            "読めません",
            "読めません（サーバーの答えを読めません）。出しているのは、2026-11-28 12:34 UTC に読めた行です。",
        ),
    ] {
        assert_eq!(why.title(), title, "{why:?}");
        // 前に読めた行が在る時: 帯。
        let mut with_rows = loaded(answer(sample()));
        assert!(with_rows.state_mut().poll(NOW + REFRESH_MS).is_some());
        with_rows.state_mut().failed(why);
        with_rows.run();
        assert!(shown(&with_rows, line), "{why:?}");
        // 初めて開いた時: 題。
        let mut app = App::new();
        assert!(app.poll(NOW).is_some());
        app.failed(why);
        assert!(shown(&harness(app), title), "{why:?}");
    }
}

/// RFC 3339 の字の、UNIX の秒。
fn unix(t: &str) -> f64 {
    let format = &time::format_description::well_known::Rfc3339;
    time::OffsetDateTime::parse(t, format)
        .unwrap()
        .unix_timestamp() as f64
}

#[test]
fn 答えが替わると_図の範囲は新しい答えに合わせて戻る() {
    let mut harness = loaded(answer(sample()));
    let first = harness.state().bounds().expect("図を出している");
    assert!(first[0] <= unix("2026-11-27T10:07:00Z") && first[1] >= unix("2026-11-28T09:30:00Z"));
    // 期間を 1 年に替える。答えには、1 年近く前の行が在る。
    harness.get_by_label("1 年").click();
    harness.run();
    assert!(harness.state_mut().poll(NOW).is_some());
    let mut json = sample();
    json["rows"]["t"][0] = json!("2025-12-01T10:01:00Z");
    harness.state_mut().loaded(answer(json.clone()));
    harness.run();
    harness.run();
    let year = harness.state().bounds().expect("図を出している");
    assert!(
        year[0] <= unix("2025-12-01T10:01:00Z"),
        "図の左の端が、1 年前の行を含む: {year:?}（前は {first:?}）"
    );
    assert!(year[1] >= unix("2026-11-28T09:30:00Z"), "{year:?}");
    // 同じ期間の読み直しでも、新しい答えに合わせる（前より高い額の行が、上で切れない）。
    harness.get_by_label(RELOAD).click();
    harness.run();
    assert!(harness.state_mut().poll(NOW + 1000).is_some());
    json["rows"]["costMicroUsd"][3] = json!(900_000_000);
    harness.state_mut().loaded(answer(json));
    harness.run();
    harness.run();
    let again = harness.state().bounds().expect("図を出している");
    assert!(
        again[3] >= 900f64.log10() && again[3] > year[3],
        "図の上の端が、$900 の行を含む: {again:?}（前は {year:?}）"
    );
}

#[test]
fn 読んでいる間に期間を替えたら_前の期間の答えと訳は出さず_新しい期間で読み直す() {
    let mut app = App::new();
    // 31 日の問いを出した所。
    assert!(app.poll(NOW).is_some());
    let mut harness = harness(app);
    harness.get_by_label("7 日").click();
    harness.run();
    // 前の期間（31 日）の答えが届く: 出さない。
    harness.state_mut().loaded(answer(sample()));
    harness.run();
    let status = harness.state().status();
    assert_eq!((status.state, status.rows), ("loading", 0));
    assert!(!shown(&harness, "横: 時刻"));
    // すぐに、新しい期間で読む。
    let request = harness
        .state_mut()
        .poll(NOW + 1000)
        .expect("新しい期間で読む");
    assert_eq!(request.from, "2026-11-21T12:34:57Z");
    harness.state_mut().loaded(answer(sample()));
    harness.run();
    assert_eq!(harness.state().status().rows, 5);
    // 読めなかった訳も同じ: 前の期間の訳は、帯に出さない。
    assert!(harness.state_mut().poll(NOW + REFRESH_MS + 1000).is_some());
    harness.get_by_label("90 日").click();
    harness.run();
    harness.state_mut().failed(Failure::Castlist);
    harness.run();
    assert!(harness.query_by_label_contains(UNREACHABLE).is_none());
    let request = harness
        .state_mut()
        .poll(NOW + REFRESH_MS + 2000)
        .expect("新しい期間で読む");
    assert_eq!(request.from, "2026-08-30T12:44:58Z");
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

// ---- 空間の画面 ----

/// 空間の軸の名（既定の割り当て）。
const SPACE_AXES: [&str; 3] = ["X: モデル", "Y: 役割", "Z: 出力トークン"];
/// 選んだ点の盤の題と、選んでいない時の字。
const CHOSEN: &str = "選んだ点";
const CHOOSE_HINT: &str = "点を押すと、ここに中身を出す";

/// 見本の点 2（`tpm.1`・2026-11-28 09:00・claude-opus-5-5・main。行 3 の 1 行だけ）の鍵の字と、盤に出る中身の字。
const KEY_2: &str = "tpm.1|2026-11-28T09:00:00Z|claude-opus-5-5|main";
const FIELDS_2: [&str; 9] = [
    "2026-11-28 09:00",
    "$2.50",
    "4,000",
    "150,000",
    "120,000",
    // 金額の内訳（cache 読み・cache 書き・出力・入力）。
    "$2.00",
    "$0.20",
    "$0.30",
    "$0.0001",
];

/// 空間の画面で、読めた見本を出した画面。
fn space(answer: Answer) -> Harness<'static, App> {
    let mut harness = loaded(answer);
    press(&mut harness, "空間");
    harness
}

/// 最後に描いた空間の、点 `i` の画面の上の位置。
fn spot(harness: &Harness<'_, App>, i: usize) -> Pos2 {
    let at = harness.state().spot(i);
    assert!(at.is_some(), "点 {i} が空間に写る");
    at.unwrap()
}

/// 最後に描いた空間の、点 `i` の深さ。
fn depth(harness: &Harness<'_, App>, i: usize) -> f32 {
    let d = harness.state().depth(i);
    assert!(d.is_some(), "点 {i} の深さが在る");
    d.unwrap()
}

/// 指を `at` に乗せて、押して離す。
fn click_at(harness: &mut Harness<'_, App>, at: Pos2) {
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
}

/// 指を `at` に乗せて、2 度続けて押す（同じ枠の内で押すので、間は 2 度押しの限りより短い）。
fn double_click_at(harness: &mut Harness<'_, App>, at: Pos2) {
    harness.hover_at(at);
    harness.run();
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness
        .input_mut()
        .events
        .extend([button(true), button(false), button(true), button(false)]);
    harness.run();
}

/// 空間の真ん中あたり（左の盤・右の盤・上の帯の外）。
const MIDDLE: Pos2 = pos2(640.0, 450.0);

/// `from` から `by` だけ引く。
fn drag(harness: &mut Harness<'_, App>, from: Pos2, by: egui::Vec2) {
    harness.hover_at(from);
    harness.drag_at(from);
    for k in 1..=8 {
        harness.hover_at(from + by * (k as f32 / 8.0));
    }
    harness.drop_at(from + by);
    harness.run();
}

/// 指を `at` に乗せて、輪を上へ回す。
fn wheel_at(harness: &mut Harness<'_, App>, at: Pos2, up: f32) {
    harness.hover_at(at);
    harness.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, up),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

/// 引いて回した目（既定の目とは違う）。
fn turned(harness: &mut Harness<'_, App>) -> Eye {
    drag(harness, MIDDLE, vec2(120.0, 40.0));
    let eye = harness.state().eye();
    assert_ne!(eye, Eye::default(), "引くと目が回る");
    eye
}

/// 見本の答えの JSON の、前に行を 1 つ足す（新しい席 `new.1`。前から在った点の並びの番号が 1 つずれる）。
fn with_new_row_first() -> Answer {
    let mut json = sample();
    json["actors"].as_array_mut().unwrap().push(json!("new.1"));
    let row = [
        ("t", json!("2026-11-28T08:00:00Z")),
        ("actor", json!(2)),
        ("model", json!(1)),
        ("role", json!(0)),
        ("key", json!(0)),
        ("agent", json!(0)),
        ("costMicroUsd", json!(70_000)),
        ("inputTokens", json!(5)),
        ("outputTokens", json!(70)),
        ("cacheReadTokens", json!(700)),
        ("cacheWriteTokens", json!(7)),
        ("cacheReadCostMicroUsd", json!(0)),
        ("cacheWriteCostMicroUsd", json!(0)),
        ("outputCostMicroUsd", json!(0)),
        ("inputCostMicroUsd", json!(0)),
        ("turns", json!(1)),
        ("maxContext", json!(7000)),
    ];
    for (column, value) in row {
        json["rows"][column]
            .as_array_mut()
            .unwrap()
            .insert(0, value);
    }
    answer(json)
}

/// 見本の答えから、行 `k` を除く。
fn without_row(k: usize) -> Answer {
    let mut json = sample();
    for (_, column) in json["rows"].as_object_mut().unwrap() {
        column.as_array_mut().unwrap().remove(k);
    }
    answer(json)
}

#[test]
fn 画面を切り替えると_軸の名が替わり_散布図に戻すと元の軸の名() {
    let mut harness = loaded(answer(sample()));
    assert_eq!(harness.state().screen(), Screen::Scatter);
    assert!(shown(&harness, "散布図") && shown(&harness, "空間"));
    assert!(shown(&harness, "横: 時刻"));
    press(&mut harness, "空間");
    assert_eq!(harness.state().screen(), Screen::Space);
    for label in SPACE_AXES {
        assert!(shown(&harness, label), "{label}");
    }
    assert!(!shown(&harness, "横: 時刻"));
    assert!(!shown(&harness, "縦: 金額 (USD)"));
    press(&mut harness, "散布図");
    assert_eq!(harness.state().screen(), Screen::Scatter);
    assert!(shown(&harness, "横: 時刻"));
    for label in SPACE_AXES {
        assert!(!shown(&harness, label), "{label}");
    }
}

#[test]
fn 空間には_z_軸の選びが在り_既定の割り当ては_モデルと役割と出力トークン_色は金額_大きさは回の数() {
    let mut harness = loaded(answer(sample()));
    assert!(!combo(&harness, "Z 軸"), "散布図に Z 軸は無い");
    press(&mut harness, "空間");
    for slot in ["X 軸", "Y 軸", "Z 軸", "色", "大きさ"] {
        assert!(combo(&harness, slot), "{slot}");
    }
    assert_eq!(
        harness.state().space_slots(),
        SpaceSlots {
            x: Dim::Model,
            y: Dim::Role,
            z: Dim::OutputTokens,
            color: Dim::Cost,
            size: Dim::Turns,
            spacing: Spacings::default(),
            align: Aligns::default(),
        }
    );
    // 凡例の題も、空間の割り当て。
    assert!(shown(&harness, "色: 金額 (USD)"));
    assert!(shown(&harness, "大きさ: 回の数"));
    assert!(!shown(&harness, "色: モデル"));
    // 散布図の割り当ては、既定のまま。
    assert_eq!(harness.state().slots(), Slots::default());
}

#[test]
fn 行き来しても_割り当ては画面ごとに残る() {
    let mut harness = loaded(answer(sample()));
    choose(&mut harness, "X 軸", "回の数");
    press(&mut harness, "空間");
    // 空間は、空間の既定の割り当てで始まる（散布図で選んだ物は効かない）。
    assert!(shown(&harness, "X: モデル"));
    choose(&mut harness, "X 軸", "席");
    choose(&mut harness, "Z 軸", "文脈の長さ");
    assert!(shown(&harness, "X: 席") && shown(&harness, "Z: 文脈の長さ"));
    press(&mut harness, "散布図");
    assert!(shown(&harness, "横: 回の数"));
    assert_eq!(
        harness.state().slots(),
        Slots {
            x: Dim::Turns,
            ..Slots::default()
        }
    );
    let status = harness.state().status();
    assert_eq!((status.view, status.x, status.z), ("scatter", "turns", ""));
    press(&mut harness, "空間");
    assert!(shown(&harness, "X: 席") && shown(&harness, "Z: 文脈の長さ"));
    assert_eq!(
        harness.state().space_slots(),
        SpaceSlots {
            x: Dim::Actor,
            z: Dim::MaxContext,
            ..SpaceSlots::default()
        }
    );
    let status = harness.state().status();
    assert_eq!(
        (status.view, status.x, status.y, status.z),
        ("space", "actor", "role", "maxContext")
    );
}

#[test]
fn 空間の今の状態の印_画面と_z_と描き手は空間の時だけ() {
    let opened = space(answer(sample()));
    assert_eq!(
        opened.state().status(),
        Status {
            state: "ready",
            rows: 5,
            points: 4,
            view: "space",
            x: "model",
            y: "role",
            color: "cost",
            size: "turns",
            z: "outputTokens",
            x_scale: "",
            y_scale: "",
            z_scale: "log",
            align: String::new(),
            align_note: "none",
            selected: String::new(),
            renderer: "painter",
            drawn: 4,
            probe: opened.state().status().probe.clone(),
            probe_outside: String::new(),
            origin: opened.state().status().origin.clone(),
            window: String::new(),
            playing: false,
            inside: 4,
            listed: 4,
            filter: String::new(),
            truncated: "false",
            panes: "space".to_owned(),
            sheet: "shut",
            as_of: "2026-11-28T12:34:56.789Z".to_owned(),
            lang: "ja",
            docs: "off",
            kind: "usage",
            four_keys: "off",
            issues: 0,
            issue: String::new(),
            issue_link: String::new(),
            issue_probe: String::new(),
            weeks: 0,
            recorded: false,
            inferred: 0,
        }
    );
    assert!(
        !opened.state().status().origin.is_empty(),
        "空間では原点の印を書く"
    );
    // 初めの状態で空間を開く（まだ読んでいない）。x などは空間の割り当てに効く。
    let mut app = App::starting(Start::parse("#view=space&x=role&z=turns"));
    assert_eq!(app.screen(), Screen::Space);
    assert_eq!(app.slots(), Slots::default());
    assert!(app.poll(NOW).is_some());
    let status = app.status();
    assert_eq!(
        (
            status.state,
            status.view,
            status.x,
            status.y,
            status.z,
            status.color,
            status.size,
            status.renderer
        ),
        (
            "loading", "space", "role", "role", "turns", "cost", "turns", "painter"
        )
    );
    app.loaded(answer(sample()));
    let harness = harness(app);
    for label in ["X: 役割", "Y: 役割", "Z: 回の数"] {
        assert!(shown(&harness, label), "{label}");
    }
}

#[test]
fn 押した点の中身を右の盤に出し_鍵を印に書く() {
    let mut harness = space(answer(sample()));
    assert!(shown(&harness, CHOSEN));
    assert!(shown(&harness, CHOOSE_HINT));
    let at = spot(&harness, 2);
    click_at(&mut harness, at);
    assert_eq!(harness.state().status().selected, KEY_2);
    for field in FIELDS_2 {
        assert!(shown(&harness, field), "{field}");
    }
    assert!(!shown(&harness, CHOOSE_HINT));
    // 選びは画面の物: 散布図にしても、選んだ点の盤と印は残る。空間に戻しても、選んだまま。
    press(&mut harness, "散布図");
    assert_eq!(
        (shown(&harness, CHOSEN), harness.state().status().selected),
        (true, KEY_2.to_owned())
    );
    press(&mut harness, "空間");
    assert_eq!(harness.state().status().selected, KEY_2);
    // 点の無い所を押しても、選びは外さない（点から遠い、空間の隅）。外すのは Esc。
    let spots: Vec<Pos2> = (0..4).map(|i| spot(&harness, i)).collect();
    let far = |p: &Pos2| {
        spots
            .iter()
            .map(|s| s.distance(*p))
            .fold(f32::MAX, f32::min)
    };
    // 空間の枚の隅（上の tab の箱の中。下の表の枚より上）。
    let corner = [
        pos2(260.0, 140.0),
        pos2(1020.0, 140.0),
        pos2(260.0, 470.0),
        pos2(1020.0, 470.0),
    ]
    .into_iter()
    .max_by(|a, b| far(a).total_cmp(&far(b)))
    .unwrap();
    assert!(far(&corner) > 40.0, "{corner:?} は点から遠い");
    click_at(&mut harness, corner);
    assert_eq!(
        harness.state().status().selected,
        KEY_2,
        "点の無い所の押しでは外さない"
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(harness.state().status().selected, "", "Esc で外す");
    assert!(shown(&harness, CHOOSE_HINT));
}

#[test]
fn 点を選び_何も無い所を_2_度押すと_目は戻り_選びは残る() {
    let mut harness = space(answer(sample()));
    let at = spot(&harness, 2);
    click_at(&mut harness, at);
    assert_eq!(harness.state().status().selected, KEY_2);
    turned(&mut harness);
    // 今の目で、どの点からも遠い所（空間の隅）を探して、2 度押す。
    let spots: Vec<Pos2> = (0..4).map(|i| spot(&harness, i)).collect();
    let far = |p: &Pos2| {
        spots
            .iter()
            .map(|s| s.distance(*p))
            .fold(f32::MAX, f32::min)
    };
    // 空間の枚の隅（上の tab の箱の中。下の表の枚より上）。
    let corner = [
        pos2(260.0, 140.0),
        pos2(1020.0, 140.0),
        pos2(260.0, 470.0),
        pos2(1020.0, 470.0),
    ]
    .into_iter()
    .max_by(|a, b| far(a).total_cmp(&far(b)))
    .unwrap();
    assert!(far(&corner) > 40.0, "{corner:?} は点から遠い");
    double_click_at(&mut harness, corner);
    assert_eq!(harness.state().eye(), Eye::default(), "目は既定に戻る");
    assert_eq!(harness.state().status().selected, KEY_2, "選びは残る");
}

#[test]
fn 空間で描いた点の数を持ち_散布図では_0() {
    let harness = space(answer(sample()));
    let status = harness.state().status();
    assert_eq!(status.points, 4);
    assert_eq!(
        status.drawn, 4,
        "既定の目では、箱の中の点はみな写って描かれる"
    );
    // いちばん手前に描いた点の中心: 4 点のうち目に近い点の、写った位置（印の字は画面の点の単位の x,y。小数 1 桁）。
    let nearest = (0..4)
        .min_by(|a, b| depth(&harness, *a).total_cmp(&depth(&harness, *b)))
        .unwrap();
    let at = spot(&harness, nearest);
    assert_eq!(status.probe, format!("{:.1},{:.1}", at.x, at.y));
    let mut harness = harness;
    press(&mut harness, "散布図");
    assert_eq!(harness.state().status().drawn, 0);
    assert_eq!(harness.state().status().probe, "");
}

#[test]
fn 引くと回り_輪で寄り_2_度押すと目が既定に戻る() {
    let mut harness = space(answer(sample()));
    assert_eq!(harness.state().eye(), Eye::default());
    let eye = turned(&mut harness);
    // 右へ引くと、水平の角が増える（掴んで回す向き）。下へ引くと、上から見下ろす向き。
    assert!(eye.yaw() > Eye::default().yaw(), "{eye:?}");
    assert!(eye.pitch() > Eye::default().pitch(), "{eye:?}");
    wheel_at(&mut harness, MIDDLE, 120.0);
    assert!(
        harness.state().eye().distance() < eye.distance(),
        "輪を上へ回すと寄る: {:?}",
        harness.state().eye()
    );
    double_click_at(&mut harness, MIDDLE);
    assert_eq!(harness.state().eye(), Eye::default());
}

#[test]
fn 空間の欄を替えると目は既定に戻り_読み直しと期間の替わりでは保つ() {
    let mut harness = space(answer(sample()));
    let eye = turned(&mut harness);
    // 読み直し: 目を保つ。
    press(&mut harness, RELOAD);
    assert!(harness.state_mut().poll(NOW + 1000).is_some());
    harness.state_mut().loaded(answer(sample()));
    harness.run();
    assert_eq!(harness.state().eye(), eye, "読み直し");
    // 期間の替わり: 目を保つ。
    press(&mut harness, "7 日");
    assert!(harness.state_mut().poll(NOW + 2000).is_some());
    harness.state_mut().loaded(answer(sample()));
    harness.run();
    assert_eq!(harness.state().eye(), eye, "期間の替わり");
    // 画面を行き来しても、目を保つ。
    press(&mut harness, "散布図");
    press(&mut harness, "空間");
    assert_eq!(harness.state().eye(), eye, "画面の行き来");
    // 空間の欄を替える: 既定に戻す。
    choose(&mut harness, "Z 軸", "文脈の長さ");
    assert_eq!(harness.state().eye(), Eye::default(), "欄の替わり");
}

/// 刻み方の button の数（「log」と「等間隔」は、数の欄の軸ごとに 1 組）。
fn spacing_buttons(harness: &Harness<'_, App>) -> usize {
    harness.query_all_by_label("等間隔").count()
}

#[test]
fn 刻み方の_button_は数の欄の軸だけに在り_押すと座標が替わり_欄を替えると既定に戻る() {
    let mut harness = loaded(answer(sample()));
    // 散布図の初め: X は時刻（数でない）、Y は金額。button は Y の 1 組だけ。
    assert_eq!(spacing_buttons(&harness), 1);
    let status = harness.state().status();
    assert_eq!((status.x_scale, status.y_scale), ("", "log"));
    let before = harness.state().bounds();
    press(&mut harness, "等間隔");
    let status = harness.state().status();
    assert_eq!((status.x_scale, status.y_scale), ("", "linear"));
    assert_eq!(
        harness.state().slots().y_axis(),
        Axis::new(Dim::Cost, Spacing::Linear)
    );
    // 座標が替わるので、図の範囲は新しい座標の初めに戻る。
    harness.run();
    assert_ne!(harness.state().bounds(), before, "範囲");
    // log に戻せる。
    press(&mut harness, "log");
    assert_eq!(harness.state().status().y_scale, "log");
    press(&mut harness, "等間隔");
    // X も数の欄にすれば、button は 2 組。
    choose(&mut harness, "X 軸", "文脈の長さ");
    assert_eq!(spacing_buttons(&harness), 2);
    assert_eq!(harness.state().status().x_scale, "linear");
    // Y の欄を替えると、刻み方はその欄の既定に戻る（回の数は log）。
    choose(&mut harness, "Y 軸", "回の数");
    assert_eq!(harness.state().status().y_scale, "log");
    // カテゴリにすれば、その軸の button は無くなる。
    choose(&mut harness, "Y 軸", "モデル");
    assert_eq!(spacing_buttons(&harness), 1);
    assert_eq!(harness.state().status().y_scale, "");
}

#[test]
fn 空間で刻み方だけを替えると目は保ち_点は作り直す() {
    let mut harness = space(answer(sample()));
    // 空間の初め: X はモデル、Y は役割、Z は出力トークン。button は Z の 1 組だけ。
    assert_eq!(spacing_buttons(&harness), 1);
    assert_eq!(harness.state().status().z_scale, "log");
    let eye = turned(&mut harness);
    let before = harness.state().spot(0);
    press(&mut harness, "等間隔");
    harness.run();
    assert_eq!(harness.state().status().z_scale, "linear");
    assert_eq!(
        harness.state().space_slots().axes().z,
        Axis::new(Dim::OutputTokens, Spacing::Linear)
    );
    assert_eq!(harness.state().eye(), eye, "刻み方だけの替わりでは目を保つ");
    assert_ne!(harness.state().spot(0), before, "点の位置が替わる");
    // 散布図の割り当ての刻み方は替わらない。
    assert_eq!(harness.state().slots(), Slots::default());
}

#[test]
fn 選んだ点は鍵で持ち_前に行が足された答えでも同じ点_その点が無くなれば選びを外す() {
    let mut harness = space(answer(sample()));
    let at = spot(&harness, 2);
    click_at(&mut harness, at);
    assert_eq!(harness.state().status().selected, KEY_2);
    // 前に行が 1 つ足された答え: 点の並びの番号は 1 つずれるが、同じ点を選んだまま。
    press(&mut harness, RELOAD);
    assert!(harness.state_mut().poll(NOW + 1000).is_some());
    harness.state_mut().loaded(with_new_row_first());
    harness.run();
    let status = harness.state().status();
    assert_eq!((status.rows, status.points), (6, 5));
    assert_eq!(status.selected, KEY_2);
    for field in FIELDS_2 {
        assert!(shown(&harness, field), "{field}");
    }
    // その点（行 3 の 1 行だけ）が無い答え: 選びを外す。
    press(&mut harness, RELOAD);
    assert!(harness.state_mut().poll(NOW + 2000).is_some());
    harness.state_mut().loaded(without_row(3));
    harness.run();
    let status = harness.state().status();
    assert_eq!((status.rows, status.points), (4, 3));
    assert_eq!(status.selected, "");
    assert!(shown(&harness, CHOOSE_HINT));
    assert!(!shown(&harness, "4,000"));
}

#[test]
fn 空間でも_行が_0_の時はその旨の字_知らせの帯も出す() {
    let harness = space(empty());
    assert!(shown(&harness, NO_ROWS));
    for label in SPACE_AXES {
        assert!(!shown(&harness, label), "{label}");
    }
    assert!(combo(&harness, "Z 軸"));
    assert_eq!(harness.state().status().view, "space");
    // 途中までの帯と、届かない時の帯。
    let mut harness = space(cut("pages"));
    assert!(shown(
        &harness,
        "途中まで: 読む頁の上限で止めました。期間を短くすると、全部を読めます。"
    ));
    assert!(shown(&harness, "X: モデル"));
    assert!(harness.state_mut().poll(NOW + REFRESH_MS).is_some());
    harness.state_mut().failed(Failure::Castlist);
    harness.run();
    assert!(shown(
        &harness,
        "castlist に届きません（サーバーが castlist に聞けません）。出しているのは、2026-11-28 12:34 UTC に読めた行です。"
    ));
    assert!(shown(&harness, "X: モデル"));
}

/// 描き手が受けた 1 枚。
#[derive(Clone, Debug)]
struct Drawn {
    rect: egui::Rect,
    matrix: Matrix,
    distance: f32,
    /// 点を受けた枚だけ、その点の位置。
    fresh: Option<Vec<[f32; 3]>>,
}

/// 受けた枚を控えるだけの描き手（GPU の描き手の代わり。点は描かない）。
#[derive(Clone, Debug, Default)]
struct Recorder(Arc<Mutex<Vec<Drawn>>>);

impl Renderer for Recorder {
    fn draw(&mut self, _painter: &egui::Painter, scene: Scene<'_>) {
        self.0.lock().unwrap().push(Drawn {
            rect: scene.rect,
            matrix: scene.matrix,
            distance: scene.distance,
            fresh: scene.fresh.map(|dots| dots.at.clone()),
        });
    }
}

impl Recorder {
    /// 前に見た後に受けた枚の数と、その中で点を受けた枚の点の数（受けた順）。見た枚は捨てる。
    fn take(&self) -> (usize, Vec<usize>) {
        let drawn: Vec<Drawn> = self.0.lock().unwrap().drain(..).collect();
        let sent = drawn
            .iter()
            .filter_map(|d| d.fresh.as_ref().map(Vec::len))
            .collect();
        (drawn.len(), sent)
    }

    /// 最後に受けた枚と、それまでに最後に受けた点の位置。
    fn last(&self) -> Option<(Drawn, Vec<[f32; 3]>)> {
        let drawn = self.0.lock().unwrap();
        let last = drawn.last()?.clone();
        let at = drawn.iter().rev().find_map(|d| d.fresh.clone())?;
        Some((last, at))
    }
}

/// 描き手を渡して、空間で開き、見本の答えを読んだ画面。
fn handed(recorder: &Recorder) -> Harness<'static, App> {
    let mut app =
        App::starting(Start::parse("#view=space")).with_renderer(Box::new(recorder.clone()));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    harness(app)
}

#[test]
fn 描き手を渡すと_空間の点はそれが描き_印は_gpu() {
    let recorder = Recorder::default();
    let mut harness = handed(&recorder);
    let status = harness.state().status();
    assert_eq!((status.renderer, status.drawn), ("gpu", 4));
    let (frames, sent) = recorder.take();
    assert_eq!(
        (frames > 0, sent),
        (true, vec![4]),
        "初めの枚で、4 つの点を受ける"
    );
    // 散布図には、描き手を使わない（印も空）。
    // 切り替えを押す間の枚は、まだ空間を描くので捨て、散布図で欄を選び替える間に呼ばれないことを見る。
    press(&mut harness, "散布図");
    assert_eq!(harness.state().status().renderer, "");
    recorder.take();
    choose(&mut harness, "色", "役割");
    assert_eq!(recorder.take(), (0, vec![]), "散布図では描き手を呼ばない");
    press(&mut harness, "空間");
    assert_eq!(harness.state().status().renderer, "gpu");
    // 描き手を渡さない画面は Painter で描く（印は painter）。
    assert_eq!(space(answer(sample())).state().status().renderer, "painter");
}

#[test]
fn 描き手に点を送るのは_答えか割り当てが替わった時だけ_毎枚は目の行列だけ() {
    let recorder = Recorder::default();
    let mut harness = handed(&recorder);
    assert_eq!(recorder.take().1, vec![4], "初めの答え");
    // 目を回す・寄る・画面を行き来する: 点は送らない（毎枚の行列は受ける）。
    turned(&mut harness);
    wheel_at(&mut harness, MIDDLE, 120.0);
    press(&mut harness, "散布図");
    press(&mut harness, "空間");
    let (frames, sent) = recorder.take();
    assert_eq!((frames > 0, sent), (true, vec![]), "目を動かした枚");
    // 読み直しの答え（行が 1 つ増えた）: 送る。
    press(&mut harness, RELOAD);
    assert!(harness.state_mut().poll(NOW + 1000).is_some());
    harness.state_mut().loaded(with_new_row_first());
    harness.run();
    assert_eq!(recorder.take().1, vec![5], "読み直しの答え");
    // 空間の欄の替わり: 送る。
    choose(&mut harness, "Z 軸", "文脈の長さ");
    assert_eq!(recorder.take().1, vec![5], "欄の替わり");
    // 散布図の欄の替わりでは、空間の点は替わらないので送らない。
    press(&mut harness, "散布図");
    choose(&mut harness, "色", "役割");
    press(&mut harness, "空間");
    let (frames, sent) = recorder.take();
    assert_eq!((frames > 0, sent), (true, vec![]), "散布図の欄の替わり");
}

#[test]
fn 描き手が受ける行列は芯の目の行列で_それで写した位置が画面の点の位置() {
    let recorder = Recorder::default();
    let mut harness = handed(&recorder);
    turned(&mut harness);
    let last = recorder.last();
    assert!(last.is_some(), "描き手が、点と目の行列を受けている");
    let (drawn, at) = last.unwrap();
    let eye = harness.state().eye();
    let area = Rect::new(
        [drawn.rect.left(), drawn.rect.top()],
        [drawn.rect.right(), drawn.rect.bottom()],
    );
    assert_eq!(drawn.matrix, eye.matrix(area.aspect()));
    assert_eq!(drawn.distance, eye.distance());
    for (i, p) in at.iter().enumerate() {
        let s = project(&drawn.matrix, *p, area).map(|s| pos2(s.x, s.y));
        assert_eq!(s, harness.state().spot(i), "点 {i}");
    }
    // 描き手で描いても、点は押して選べる（選びは CPU の写し）。
    let at = spot(&harness, 2);
    click_at(&mut harness, at);
    assert_eq!(harness.state().status().selected, KEY_2);
}

/// `data-origin` の字（`x,y`）を位置にする。空なら無い。
fn origin_at(harness: &Harness<'_, App>) -> Option<Pos2> {
    let text = harness.state().status().origin;
    let (x, y) = text.split_once(',')?;
    Some(pos2(x.parse().ok()?, y.parse().ok()?))
}

#[test]
fn 原点の印は_芯の原点を目の行列で写した所で_回すと動き_2_度押すと戻る_散布図では空() {
    let recorder = Recorder::default();
    let mut harness = handed(&recorder);
    let first = origin_at(&harness);
    assert!(first.is_some(), "空間では原点の印を書く");
    let eye = turned(&mut harness);
    let (drawn, _) = recorder.last().unwrap();
    let area = Rect::new(
        [drawn.rect.left(), drawn.rect.top()],
        [drawn.rect.right(), drawn.rect.bottom()],
    );
    assert_eq!(drawn.matrix, eye.matrix(area.aspect()));
    let want = project(&drawn.matrix, ORIGIN, area).map(|s| pos2(s.x, s.y));
    let got = origin_at(&harness);
    assert!(want.is_some() && got.is_some());
    // 印の字は小数 1 桁まで。
    assert!(
        (want.unwrap() - got.unwrap()).length() < 0.1,
        "{want:?} と {got:?}"
    );
    assert!((got.unwrap() - first.unwrap()).length() > 1.0, "回すと動く");
    double_click_at(&mut harness, MIDDLE);
    assert_eq!(origin_at(&harness), first, "2 度押すと戻る");
    // 散布図だけを見ている時は空。
    press(&mut harness, "散布図");
    assert_eq!(harness.state().status().origin, "");
}

// ---- 時の帯（棒・時の窓・再生） ----

/// 見本の答えの期間（2026-10-28T12:34:56Z から 31 日）。
fn sample_span() -> Span {
    let ms = |t: &str| (unix(t) * 1000.0) as i64;
    Span {
        from_ms: ms("2026-10-28T12:34:56Z"),
        to_ms: ms("2026-11-28T12:34:56Z"),
    }
}

const DAY: i64 = 24 * 3_600_000;

/// 見本の期間の初めから `days` 日の時刻。
fn day(days: i64) -> i64 {
    sample_span().from_ms + days * DAY
}

/// 窓 `[from_ms, to_ms)`。
fn win(from_ms: i64, to_ms: i64) -> Window {
    Window { from_ms, to_ms }
}

/// 見本の点 2・3（2026-11-28 の 09:00 と 09:30）だけを含む窓。点 0・1（2026-11-27）は外。
const NOV_28: &str = "2026-11-28T00:00:00Z/2026-11-28T12:00:00Z";

/// 時の帯の上の、時刻 `t_ms` の所（棒の枠の高さの真ん中）。
fn strip_at(harness: &Harness<'_, App>, t_ms: i64) -> Pos2 {
    let rect = harness.state().strip();
    assert!(rect.is_some(), "時の帯を描いている");
    let rect = rect.unwrap();
    let span = sample_span();
    let f = (t_ms - span.from_ms) as f32 / span.len() as f32;
    pos2(rect.left() + rect.width() * f, rect.center().y)
}

/// 帯の上の 2 点（画面の点の単位）の間の、時刻の幅の見積もりの誤差の限り（1 点の幅の 2 つ分）。
fn slack(harness: &Harness<'_, App>) -> i64 {
    let width = harness.state().strip().map_or(1.0, |r| r.width());
    2 * (sample_span().len() as f32 / width) as i64
}

/// 窓が `expected` に近い（両端の差が `slack` の内）か。
fn assert_near(actual: Option<Window>, expected: Window, slack: i64) {
    assert!(
        actual.is_some_and(|w| (w.from_ms - expected.from_ms).abs() <= slack
            && (w.to_ms - expected.to_ms).abs() <= slack),
        "窓 {actual:?} が {expected:?} に近い（差 {slack} ms の内）"
    );
}

/// 初めの状態 `hash` で始め、見本の答えを読んだ画面。
fn started(hash: &str) -> Harness<'static, App> {
    let mut app = App::starting(Start::parse(hash));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    harness(app)
}

#[test]
fn 時の帯は_どちらの画面でも_棒の幅の字と再生の_button_を出す() {
    let mut harness = loaded(answer(sample()));
    let label = "棒: 金額 (USD)・1 本 3 時間";
    let scatter = (shown(&harness, label), shown(&harness, "▶ 再生"));
    press(&mut harness, "空間");
    let space = (shown(&harness, label), shown(&harness, "▶ 再生"));
    assert_eq!((scatter, space), ((true, true), (true, true)));
    // 7 日の期間の棒は 1 時間。
    press(&mut harness, "7 日");
    assert!(harness.state_mut().poll(NOW + 1000).is_some());
    let mut week = sample();
    week["from"] = json!("2026-11-21T12:34:56Z");
    harness.state_mut().loaded(answer(week));
    harness.run();
    assert!(shown(&harness, "棒: 金額 (USD)・1 本 1 時間"));
}

#[test]
fn 帯の窓の無い所を引くと_窓を作る() {
    let mut harness = loaded(answer(sample()));
    let (from, to) = (strip_at(&harness, day(10)), strip_at(&harness, day(12)));
    drag(&mut harness, to, from - to);
    let slack = slack(&harness);
    assert_near(harness.state().window(), win(day(10), day(12)), slack);
    let window = harness.state().window().unwrap();
    assert_eq!(harness.state().status().window, window.text());
}

#[test]
fn 窓の中を引くと_幅を保って動く() {
    let start = win(day(10), day(12));
    let mut harness = started(&format!("#window={}", start.text()));
    let (at, by) = (strip_at(&harness, day(11)), strip_at(&harness, day(14)));
    drag(&mut harness, at, by - at);
    let slack = slack(&harness);
    assert_near(harness.state().window(), win(day(13), day(15)), slack);
    assert_eq!(
        harness.state().window().map(|w| w.width()),
        Some(start.width()),
        "幅は保つ"
    );
}

#[test]
fn 窓の端の近くを引くと_その端だけ動く() {
    let start = win(day(10), day(12));
    let mut harness = started(&format!("#window={}", start.text()));
    let slack = slack(&harness);
    // 始めの端を前へ。終わりは動かない。
    let (edge, to) = (strip_at(&harness, day(10)), strip_at(&harness, day(8)));
    drag(&mut harness, edge + vec2(2.0, 0.0), to - edge);
    let first = harness.state().window();
    // 終わりの端を後ろへ。始めは動かない。
    let (edge, to) = (strip_at(&harness, day(12)), strip_at(&harness, day(15)));
    drag(&mut harness, edge - vec2(2.0, 0.0), to - edge);
    let second = harness.state().window();
    assert_near(first, win(day(8), day(12)), slack);
    assert_eq!(first.map(|w| w.to_ms), Some(day(12)), "終わりは動かない");
    assert_near(second, win(day(8), day(15)), slack);
    assert_eq!(
        second.map(|w| w.from_ms),
        first.map(|w| w.from_ms),
        "始めは動かない"
    );
}

#[test]
fn 帯を_2_度押すと窓を外す() {
    let start = win(day(10), day(12));
    let mut harness = started(&format!("#window={}", start.text()));
    let before = harness.state().window();
    let at = strip_at(&harness, day(20));
    double_click_at(&mut harness, at);
    assert_eq!((before, harness.state().window()), (Some(start), None));
    assert_eq!(harness.state().status().window, "");
}

#[test]
fn esc_は窓が在れば窓を外し_選びは残す_窓が無ければ選びを外す() {
    let mut app = App::starting(Start::parse(&format!("#view=space&window={NOV_28}")));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    let mut harness = harness(app);
    let at = spot(&harness, 2);
    click_at(&mut harness, at);
    let before = (
        harness.state().window().is_some(),
        harness.state().status().selected,
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    let first = (harness.state().window(), harness.state().status().selected);
    harness.key_press(egui::Key::Escape);
    harness.run();
    let second = harness.state().status().selected;
    assert_eq!(
        (before, first, second),
        (
            (true, KEY_2.to_owned()),
            (None, KEY_2.to_owned()),
            String::new()
        )
    );
}

#[test]
fn 窓の外の点は_指を乗せても当たらず_押しても選ばない_選んだ点は残す() {
    let mut app = App::starting(Start::parse(&format!("#view=space&window={NOV_28}")));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    let mut harness = harness(app);
    // 窓の内の点 2 を選ぶ。
    let inner = spot(&harness, 2);
    click_at(&mut harness, inner);
    harness.hover_at(inner);
    harness.run();
    let on_inner = harness.state().hovered();
    // 窓の外の点 0 に指を乗せて、押す。
    let outer = spot(&harness, 0);
    harness.hover_at(outer);
    harness.run();
    let on_outer = harness.state().hovered();
    click_at(&mut harness, outer);
    assert_eq!(
        (on_inner, on_outer, harness.state().status().selected),
        (Some(2), None, KEY_2.to_owned())
    );
}

#[test]
fn 窓の内の点の数と_空間の窓の内と外のいちばん手前の点の印() {
    let mut app = App::starting(Start::parse(&format!("#view=space&window={NOV_28}")));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    let mut harness = harness(app);
    // 窓の内（点 2・3）と外（点 0・1）の、いちばん手前（深さがいちばん小さい）の点。
    let front = |harness: &Harness<'_, App>, points: [usize; 2]| {
        let i = points
            .into_iter()
            .min_by(|a, b| depth(harness, *a).total_cmp(&depth(harness, *b)))
            .unwrap();
        let at = spot(harness, i);
        format!("{:.1},{:.1}", at.x, at.y)
    };
    let status = harness.state().status();
    assert_eq!(
        (
            status.window,
            status.inside,
            status.drawn,
            status.probe,
            status.probe_outside
        ),
        (
            NOV_28.to_owned(),
            2,
            4,
            front(&harness, [2, 3]),
            front(&harness, [0, 1])
        )
    );
    // 散布図では、空間の印は空（窓と窓の内の点の数は、どちらの画面でも）。
    press(&mut harness, "散布図");
    let status = harness.state().status();
    assert_eq!(
        (status.inside, status.probe, status.probe_outside),
        (2, String::new(), String::new())
    );
}

#[test]
fn 再生は_始めた後の初めの_poll_では進まず_次から時刻の差で進み_終わりで止まる() {
    let mut harness = loaded(answer(sample()));
    let span = sample_span();
    press(&mut harness, "▶ 再生");
    let stop_shown = shown(&harness, "■ 止める");
    // 窓が無いので、期間の初めから 1 日の幅で始める。始めた後の初めの poll は、前の poll からの時を数えない。
    assert!(harness.state_mut().poll(NOW + 1000).is_none());
    let first = harness.state().window();
    // 次の poll から、時刻の差（200 ミリ秒）の分、期間を 20 秒で渡る速さで進む。
    assert!(harness.state_mut().poll(NOW + 1200).is_none());
    let step = span.len() * 200 / 20_000;
    let second = (
        harness.state().window(),
        harness.state().playing(),
        harness.state().status().playing,
    );
    // 250 ミリ秒ずつ進めると、終わりに着いて止まる（窓は終わりに残す）。
    let mut now = NOW + 1200;
    for _ in 0..100 {
        if !harness.state().playing() {
            break;
        }
        now += 250;
        harness.state_mut().poll(now);
    }
    harness.run();
    let end = (harness.state().window(), harness.state().playing());
    assert_eq!(
        (stop_shown, first, second, end),
        (
            true,
            Some(win(span.from_ms, span.from_ms + DAY)),
            (
                Some(win(span.from_ms + step, span.from_ms + DAY + step)),
                true,
                true
            ),
            (Some(win(span.to_ms - DAY, span.to_ms)), false)
        )
    );
    assert!(shown(&harness, "▶ 再生"), "止めたら ▶ に戻る");
}

#[test]
fn 入口の_play_は_読むのにかかった時を数えず_期間の初めから始める() {
    let span = sample_span();
    let mut app = App::starting(Start::parse("#play=1"));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    // 答えが届くまでに 3 秒かかった。
    app.poll(NOW + 3000);
    let first = app.window();
    app.poll(NOW + 3100);
    let second = app.window();
    let step = span.len() * 100 / 20_000;
    assert_eq!(
        (first, second),
        (
            Some(win(span.from_ms, span.from_ms + DAY)),
            Some(win(span.from_ms + step, span.from_ms + DAY + step))
        )
    );
}

#[test]
fn 再生の_1_歩は_250_ミリ秒より長い時を_250_ミリ秒として進む() {
    let span = sample_span();
    let mut app = App::starting(Start::parse("#play=1"));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    app.poll(NOW + 10);
    // 隠れた tab から戻った時のような、60 秒の間。
    app.poll(NOW + 60_010);
    let step = span.len() * 250 / 20_000;
    assert_eq!(
        (app.window(), app.playing()),
        (
            Some(win(span.from_ms + step, span.from_ms + DAY + step)),
            true
        )
    );
}

#[test]
fn space_の鍵で再生し_もう_1_度で止める() {
    let mut harness = loaded(answer(sample()));
    harness.key_press(egui::Key::Space);
    harness.run();
    let first = harness.state().playing();
    harness.key_press(egui::Key::Space);
    harness.run();
    assert_eq!((first, harness.state().playing()), (true, false));
}

#[test]
fn 入口の_window_と_play_は_初めの答えが届いた時に効く() {
    let start = win(day(10), day(12));
    // 窓: 答えの前は無く、届いたら効く。
    let mut app = App::starting(Start::parse(&format!("#window={}", start.text())));
    assert!(app.poll(NOW).is_some());
    let before = app.window();
    app.loaded(answer(sample()));
    let after = (app.window(), app.playing());
    // 期間の外の窓は外す。
    let mut outside = App::starting(Start::parse(
        "#window=2025-01-01T00:00:00Z/2025-01-02T00:00:00Z",
    ));
    assert!(outside.poll(NOW).is_some());
    outside.loaded(answer(sample()));
    // play=1: 窓が無ければ、期間の初めから 1 日の幅で再生する。窓が在れば、その窓から。
    let mut play = App::starting(Start::parse("#play=1"));
    assert!(play.poll(NOW).is_some());
    let play_before = play.playing();
    play.loaded(answer(sample()));
    let mut both = App::starting(Start::parse(&format!("#window={}&play=1", start.text())));
    assert!(both.poll(NOW).is_some());
    both.loaded(answer(sample()));
    let span = sample_span();
    assert_eq!(
        (
            before,
            after,
            outside.window(),
            (play_before, play.window(), play.playing()),
            (both.window(), both.playing()),
        ),
        (
            None,
            (Some(start), false),
            None,
            (false, Some(win(span.from_ms, span.from_ms + DAY)), true),
            (Some(start), true),
        )
    );
}

#[test]
fn 読み直しで期間が進んでも_窓は時刻のまま_外へ出た分は縮める() {
    let start = win(day(0), day(2));
    let mut harness = started(&format!("#window={}", start.text()));
    press(&mut harness, RELOAD);
    assert!(harness.state_mut().poll(NOW + 1000).is_some());
    // 1 日進んだ期間。
    let mut later = sample();
    later["from"] = json!("2026-10-29T12:34:56Z");
    later["to"] = json!("2026-11-29T12:34:56Z");
    harness.state_mut().loaded(answer(later));
    harness.run();
    assert_eq!(harness.state().window(), Some(win(day(1), day(2))));
}

#[test]
fn 期間を替えると_窓を外し_再生を止める() {
    let mut harness = started(&format!("#window={NOV_28}&play=1"));
    let before = (
        harness.state().window().is_some(),
        harness.state().playing(),
    );
    press(&mut harness, "7 日");
    assert_eq!(
        (before, harness.state().window(), harness.state().playing()),
        ((true, true), None, false)
    );
}

#[test]
fn 部品に_focus_が在る時の_space_は部品が受け_再生しない() {
    let mut harness = loaded(answer(sample()));
    harness.get_by_label(RELOAD).focus();
    harness.run();
    let focused = harness.get_by_label(RELOAD).is_focused();
    harness.key_press(egui::Key::Space);
    harness.run();
    // 「読み直す」が押されたので、次の poll で読み直す。
    let reload = harness.state_mut().poll(NOW + 1000).is_some();
    assert_eq!(
        (focused, harness.state().playing(), reload),
        (true, false, true)
    );
}

#[test]
fn 選びが開いている時の_esc_は選びを閉じ_窓は外さない() {
    let start = win(day(10), day(12));
    let mut harness = started(&format!("#window={}", start.text()));
    harness.get_by_role_and_label(Role::ComboBox, "色").click();
    harness.run();
    let open = shown(&harness, "役割");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(
        (open, harness.state().window(), shown(&harness, "役割")),
        (true, Some(start), false)
    );
}

#[test]
fn 狭い窓は_中を引くと動く() {
    // 1 年の期間の 1 日の窓（帯の上では、端を掴める幅の 2 倍より狭い）。
    let mut year = sample();
    year["from"] = json!("2025-11-28T12:34:56Z");
    let ms = |t: &str| (unix(t) * 1000.0) as i64;
    let span = Span {
        from_ms: ms("2025-11-28T12:34:56Z"),
        to_ms: ms("2026-11-28T12:34:56Z"),
    };
    let start = win(span.from_ms + 100 * DAY, span.from_ms + 101 * DAY);
    let mut app = App::starting(Start::parse(&format!("#days=365&window={}", start.text())));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(year));
    let mut harness = harness(app);
    let rect = harness.state().strip();
    assert!(rect.is_some(), "時の帯を描いている");
    let rect = rect.unwrap();
    let x = |t: i64| rect.left() + rect.width() * ((t - span.from_ms) as f32 / span.len() as f32);
    assert!(
        x(start.to_ms) - x(start.from_ms) < 10.0,
        "窓は 10 点より狭い"
    );
    let at = pos2(x(start.from_ms + DAY / 2), rect.center().y);
    drag(
        &mut harness,
        at,
        vec2(x(span.from_ms + 30 * DAY) - x(span.from_ms), 0.0),
    );
    let slack = 2 * (span.len() as f32 / rect.width()) as i64;
    assert_near(
        harness.state().window(),
        win(start.from_ms + 30 * DAY, start.to_ms + 30 * DAY),
        slack,
    );
    assert_eq!(
        harness.state().window().map(|w| w.width()),
        Some(DAY),
        "幅は保つ"
    );
}

// ---- 画面の割り（散布図・空間・表） ----

/// tab の名。
const SCATTER_TAB: &str = "散布図（2D）";
const SPACE_TAB: &str = "空間（3D）";
const TABLE_TAB: &str = "表";
/// 絞りの字の欄の名（表の枚の上と、しまった帯）。
const FILTER: &str = "絞り";
/// 表を出す（しまった帯）・しまう（表の枚の上）の button の字。
const OPEN: &str = "▲ 表を出す";
const SHUT: &str = "▼ しまう";

/// しまってある表を出す。
fn open_sheet(harness: &mut Harness<'_, App>) {
    press(harness, OPEN);
}

#[test]
fn 初めの割りは_上に散布図と空間の_tab_表はしまって下に帯() {
    let harness = loaded(answer(sample()));
    let status = harness.state().status();
    assert_eq!(
        (
            status.panes,
            status.sheet,
            status.view,
            [SCATTER_TAB, SPACE_TAB, FILTER, OPEN].map(|label| shown(&harness, label)),
            [TABLE_TAB, SHUT].map(|label| shown(&harness, label)),
        ),
        (
            "scatter".to_owned(),
            "shut",
            "scatter",
            [true; 4],
            [false; 2]
        )
    );
    // 開いている tab の枚だけを描く: 散布図の軸の名は在り、空間の軸の名は無い。
    assert!(shown(&harness, "横: 時刻"));
    assert!(!shown(&harness, "X: モデル"));
}

#[test]
fn 表を出すと表の枚と_しまうが出て_しまうと帯に戻る() {
    let mut harness = loaded(answer(sample()));
    open_sheet(&mut harness);
    let status = harness.state().status();
    let opened = (
        status.panes,
        status.sheet,
        [TABLE_TAB, SHUT, FILTER].map(|label| shown(&harness, label)),
        shown(&harness, OPEN),
    );
    press(&mut harness, SHUT);
    let status = harness.state().status();
    assert_eq!(
        (
            opened,
            (
                status.panes,
                status.sheet,
                shown(&harness, OPEN),
                shown(&harness, TABLE_TAB)
            )
        ),
        (
            ("scatter,table".to_owned(), "open", [true; 3], false),
            ("scatter".to_owned(), "shut", true, false)
        )
    );
}

#[test]
fn しまうと散布図の枚は帯の上まで伸び_出すと上_3_分の_2_に戻る() {
    let mut harness = loaded(answer(sample()));
    // 散布図の枚の下は、横の軸の名の下（枚の余白の分だけ上）。
    let shut = axis_node(&harness, "横: 時刻").rect().bottom();
    let bar = harness.get_by_label(OPEN).rect().top();
    open_sheet(&mut harness);
    let open = axis_node(&harness, "横: 時刻").rect().bottom();
    let table = harness.get_by_label(TABLE_TAB).rect().top();
    assert!(
        (0.0..=40.0).contains(&(bar - shut)),
        "しまうと、軸の名の下（{shut}）は帯の上（{bar}）に接する"
    );
    assert!(
        (0.0..=40.0).contains(&(table - open)),
        "出すと、軸の名の下（{open}）は表の tab の上（{table}）に接する"
    );
    assert!(
        shut - open > 150.0,
        "しまうと散布図が表の分だけ伸びる（{open} → {shut}）"
    );
}

#[test]
fn 境を引いて広さを替えてから_しまって出すと_替えた広さに戻る() {
    let mut harness = loaded(answer(sample()));
    open_sheet(&mut harness);
    let before = harness.get_by_label(TABLE_TAB).rect().top();
    // 上の箱と表の箱の境（表の tab の少し上）を、上へ 100 引く。
    drag(&mut harness, pos2(700.0, before - 3.0), vec2(0.0, -100.0));
    let moved = harness.get_by_label(TABLE_TAB).rect().top();
    press(&mut harness, SHUT);
    open_sheet(&mut harness);
    let back = harness.get_by_label(TABLE_TAB).rect().top();
    assert!(
        before - moved > 50.0,
        "境を引くと表が広がる（{before} → {moved}）"
    );
    assert!(
        (back - moved).abs() < 1.0,
        "出すと替えた広さ（{moved}）に戻る（{back}）"
    );
}

#[test]
fn しまった帯の絞りでも_図と点の数が減る() {
    let mut harness = space(answer(sample()));
    let before = shown(&harness, "4 点");
    type_filter(&mut harness, "haiku");
    let status = harness.state().status();
    assert_eq!(
        (
            before,
            status.sheet,
            status.filter,
            status.listed,
            status.inside,
            status.drawn,
            shown(&harness, "1 点")
        ),
        (true, "shut", "haiku".to_owned(), 1, 1, 1, true)
    );
    // 出すと、表の枚の絞りの欄に同じ字が在り、行も絞ってある。
    open_sheet(&mut harness);
    assert_eq!(
        (harness.state().status().filter, table_rows(&harness)),
        ("haiku".to_owned(), vec![KEY_1])
    );
}

#[test]
fn 表を図の_tab_の箱へ移してからしまうと_表だけが隠れ_箱は図の_tab_を開く() {
    let mut harness = space(answer(sample()));
    open_sheet(&mut harness);
    let to = harness.get_by_label(SPACE_TAB).rect().right_center() + vec2(60.0, 0.0);
    drag_tab(&mut harness, TABLE_TAB, to);
    let moved = harness.state().status().panes;
    press(&mut harness, SHUT);
    let status = harness.state().status();
    assert_eq!(
        (
            moved,
            status.panes,
            status.sheet,
            shown(&harness, SPACE_TAB)
        ),
        ("table".to_owned(), "space".to_owned(), "shut", true)
    );
}

#[test]
fn しまったまま図で選んでも表は出さず_出すとその行まで巻く() {
    let mut harness = loaded(answer(sample()));
    let start = harness.state().table_scrolls();
    let at = scatter_spot(&harness, 3);
    click_at(&mut harness, at);
    let chosen = (
        harness.state().status().selected,
        harness.state().status().sheet,
        harness.state().table_scrolls() - start,
    );
    open_sheet(&mut harness);
    assert_eq!(
        (chosen, harness.state().table_scrolls() - start),
        ((KEY_3.to_owned(), "shut", 0), 1)
    );
}

#[test]
fn 読んでいる間と_行が無い時は_しまった帯を出さない() {
    let mut app = App::new();
    assert!(app.poll(NOW).is_some());
    let reading = harness(app);
    let empty = loaded(empty());
    assert_eq!(
        [
            shown(&reading, READING),
            shown(&reading, OPEN),
            shown(&empty, NO_ROWS),
            shown(&empty, OPEN),
        ],
        [true, false, true, false]
    );
}

#[test]
fn 上の帯の空間は_空間の_tab_を開き_最後に触った図にする() {
    let mut harness = loaded(answer(sample()));
    press(&mut harness, "空間");
    let status = harness.state().status();
    assert_eq!(
        (status.panes, status.view, shown(&harness, "X: モデル")),
        ("space".to_owned(), "space", true)
    );
    // #view=space で開くと、初めから空間の tab。
    let mut app = App::starting(Start::parse("#view=space"));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    assert_eq!(app.status().panes, "space");
}

#[test]
fn tab_を開くと最後に触った図になり_左の盤はその図の割り当てを替える() {
    let mut harness = loaded(answer(sample()));
    harness.get_by_label(SPACE_TAB).click();
    harness.run();
    let opened = (harness.state().screen(), harness.state().status().panes);
    choose(&mut harness, "X 軸", "席");
    let space = harness.state().space_slots().x;
    let scatter = harness.state().slots().x;
    harness.get_by_label(SCATTER_TAB).click();
    harness.run();
    assert_eq!(
        (opened, space, scatter, harness.state().screen()),
        (
            (Screen::Space, "space".to_owned()),
            Dim::Actor,
            Dim::Time,
            Screen::Scatter
        )
    );
}

/// `tab` の名の tab を押して、`to` まで引いて離す。
fn drag_tab(harness: &mut Harness<'_, App>, tab: &str, to: Pos2) {
    let from = harness.get_by_label(tab).rect().center();
    harness.hover_at(from);
    harness.drag_at(from);
    for k in 1..=12 {
        harness.hover_at(from + (to - from) * (k as f32 / 12.0));
    }
    harness.drop_at(to);
    harness.run();
}

/// 上の tab の箱の、図の枚の右の 4 分の 1・高さの真ん中（散布図を開いている時に量る）。枚の左は tab の左、枚の真ん中は
/// 散布図の横の軸の名の真ん中、枚の下は横の軸の名の上。
fn right_of_views(harness: &Harness<'_, App>) -> Pos2 {
    let tab = harness.get_by_label(SCATTER_TAB).rect();
    let axis = axis_node(harness, "横: 時刻").rect();
    let (left, right) = (tab.left(), 2.0 * axis.center().x - tab.left());
    pos2(
        left + (right - left) * 0.875,
        (tab.bottom() + axis.top()) / 2.0,
    )
}

/// 空間の tab を、散布図の枚の右の端へ引いて、左右に並べる。
fn split_side_by_side(harness: &mut Harness<'_, App>) {
    let to = right_of_views(harness);
    drag_tab(harness, SPACE_TAB, to);
}

#[test]
fn 左右に並べると両方の図が見え_中を押した図が最後に触った図になる() {
    let mut harness = loaded(answer(sample()));
    split_side_by_side(&mut harness);
    // 引いて離した tab の図（空間）が、最後に触った図。
    let dropped = (harness.state().status().panes, harness.state().screen());
    // 空間の点（右の枚）を押す: 空間になり、その点を選ぶ。
    let at = spot(&harness, 2);
    click_at(&mut harness, at);
    let space = (harness.state().screen(), harness.state().status().selected);
    // 散布図の枚（左）の中を押す: 散布図になる。
    let inside_scatter = axis_node(&harness, "横: 時刻").rect().center_top() - vec2(0.0, 60.0);
    click_at(&mut harness, inside_scatter);
    let scatter = harness.state().screen();
    assert_eq!(
        (dropped, space, scatter),
        (
            ("scatter,space".to_owned(), Screen::Space),
            (Screen::Space, KEY_2.to_owned()),
            Screen::Scatter
        )
    );
}

#[test]
fn 引いて離した_tab_の図が最後に触った図になり_見えている_tab_を押してもなる() {
    let mut harness = loaded(answer(sample()));
    // 散布図の tab を、右へ引いて並べる（離した後に新しく見えたのは空間だが、触ったのは散布図）。
    let to = right_of_views(&harness);
    drag_tab(&mut harness, SCATTER_TAB, to);
    let dropped = (harness.state().status().panes, harness.state().screen());
    // 見えている空間の tab を押す。
    harness.get_by_label(SPACE_TAB).click();
    harness.run();
    let clicked = harness.state().screen();
    assert_eq!(
        (dropped, clicked),
        (("scatter,space".to_owned(), Screen::Scatter), Screen::Space)
    );
}

#[test]
fn 並べた空間の印は_散布図を触っても出したまま() {
    let mut harness = loaded(answer(sample()));
    split_side_by_side(&mut harness);
    let at = spot(&harness, 2);
    click_at(&mut harness, at);
    let inside_scatter = axis_node(&harness, "横: 時刻").rect().center_top() - vec2(0.0, 60.0);
    click_at(&mut harness, inside_scatter);
    let status = harness.state().status();
    assert_eq!(
        (
            status.view,
            status.selected,
            status.z,
            status.renderer,
            status.drawn,
            status.probe.is_empty()
        ),
        (
            "scatter",
            KEY_2.to_owned(),
            "outputTokens",
            "painter",
            4,
            false
        )
    );
}

#[test]
fn 選びが開いている時の_esc_は_空間の選びも外さない() {
    let mut harness = space(answer(sample()));
    let at = spot(&harness, 2);
    click_at(&mut harness, at);
    harness.get_by_role_and_label(Role::ComboBox, "色").click();
    harness.run();
    let open = egui::Popup::is_any_open(&harness.ctx);
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(
        (
            open,
            harness.state().status().selected,
            egui::Popup::is_any_open(&harness.ctx)
        ),
        (true, KEY_2.to_owned(), false)
    );
}

#[test]
fn 図が見えていない時は_左の盤がその旨を出し_空間の印は空() {
    let mut harness = space(answer(sample()));
    open_sheet(&mut harness);
    // 表の tab を、上の tab の箱の帯（空間の tab の右）へ引いて、その箱の tab にする（図はどれも見えない）。
    let to = harness.get_by_label(SPACE_TAB).rect().right_center() + vec2(60.0, 0.0);
    drag_tab(&mut harness, TABLE_TAB, to);
    let status = harness.state().status();
    assert_eq!(
        (
            status.panes,
            shown(&harness, "図が見えていない"),
            combo(&harness, "X 軸"),
            status.z,
            status.drawn
        ),
        ("table".to_owned(), true, false, "", 0)
    );
}

// ---- 表と絞り ----

/// 見本の点の鍵（表の行の名）。金額: 点 2 = $2.50・点 0 = $1.50・点 3 = $0.90・点 1 = $0.04。
const KEY_0: &str = "se.1|2026-11-27T10:00:00Z|claude-opus-5-5|main";
const KEY_1: &str = "se.1|2026-11-27T11:00:00Z|claude-haiku-5|Explore";
const KEY_3: &str = "tpm.1|2026-11-28T09:30:00Z|claude-opus-5-5|main";

/// 表の行の鍵を、上から順に（行は、部品の木に点の鍵の名で載る）。
fn table_rows(harness: &Harness<'_, App>) -> Vec<&'static str> {
    let mut rows: Vec<(f32, &'static str)> = [KEY_0, KEY_1, KEY_2, KEY_3]
        .into_iter()
        .filter_map(|key| {
            harness
                .query_by_label(key)
                .map(|node| (node.rect().top(), key))
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, key)| key).collect()
}

/// 絞りの字の欄に、字を打つ（欄を押して focus を移してから）。
fn type_filter(harness: &mut Harness<'_, App>, text: &str) {
    harness.get_by_role(Role::TextInput).click();
    harness.run();
    harness.get_by_role(Role::TextInput).type_text(text);
    harness.run();
}

#[test]
fn 表は窓の内の点を_初めは金額の大きい順に出す() {
    let mut harness = loaded(answer(sample()));
    open_sheet(&mut harness);
    assert_eq!(
        (table_rows(&harness), harness.state().status().listed),
        (vec![KEY_2, KEY_0, KEY_3, KEY_1], 4)
    );
    // 窓の内の点だけ（2026-11-28 の点 2・3）。
    let mut harness = started(&format!("#window={NOV_28}"));
    open_sheet(&mut harness);
    assert_eq!(
        (table_rows(&harness), harness.state().status().listed),
        (vec![KEY_2, KEY_3], 2)
    );
}

#[test]
fn 一回あたりの金額で並べると_割った値の順になる() {
    // 点 0: $1.50 ÷ 4 回 = $0.375・点 1: $0.04 ÷ 2 回 = $0.02・点 2: $2.50 ÷ 6 回 ≒ $0.417・点 3: $0.90 ÷ 2 回 = $0.45。
    // 金額の順（2・0・3・1）とは違う。
    let mut harness = loaded(answer(sample()));
    open_sheet(&mut harness);
    press(&mut harness, "並べる: 1 回あたりの金額 (USD)");
    let first = table_rows(&harness);
    press(&mut harness, "並べる: 1 回あたりの金額 (USD)");
    let second = table_rows(&harness);
    assert_eq!(
        (first, second),
        (
            vec![KEY_3, KEY_2, KEY_0, KEY_1],
            vec![KEY_1, KEY_0, KEY_2, KEY_3]
        )
    );
}

#[test]
fn 金額の内訳で並べると_その額の順になる() {
    // 書きの額: 点 0 $0.15・点 1 $0.03・点 2 $0.20・点 3 $0.60。文脈の長さの順（点 2・3・1・0）でも、金額の順でもない。
    let mut harness = loaded(answer(sample()));
    open_sheet(&mut harness);
    press(&mut harness, "並べる: cache 書きの金額 (USD)");
    let first = table_rows(&harness);
    press(&mut harness, "並べる: cache 書きの金額 (USD)");
    let second = table_rows(&harness);
    assert_eq!(
        (first, second),
        (
            vec![KEY_3, KEY_2, KEY_0, KEY_1],
            vec![KEY_1, KEY_0, KEY_2, KEY_3]
        )
    );
}

#[test]
fn 金額の内訳どうしは_url_で選んでそろえられ_軸の名は組_1_の名() {
    let harness = started("#x=cacheReadCost&y=cacheWriteCost");
    assert_eq!(
        (harness.state().status().x, harness.state().status().y),
        ("cacheReadCost", "cacheWriteCost")
    );
    assert!(shown(&harness, "横: cache 読みの金額 (USD)"));
    assert!(shown(&harness, "縦: cache 書きの金額 (USD)"));
    assert_align(&harness, "xy", "aligned", "X : Y = 1 : 1");
}

#[test]
fn 額の内訳の無い前の行は_図にも表にも出さず_帯でも知らせない() {
    let mut json = sample();
    json["withoutCosts"] = json!(3);
    let harness = loaded(answer(json));
    // 点と行の数は、前の行が無い時と同じ（前の行は数えるだけで、図にも表にも入らない）。帯の枚も出ない。
    let status = harness.state().status();
    assert_eq!((status.rows, status.points), (5, 4));
    assert!(harness.query_by_label_contains("castlist 2.3.0").is_none());
    assert!(
        harness
            .query_by_label_contains("金額の内訳の無い")
            .is_none()
    );
}

#[test]
fn 欄の名を押すと_その欄で並べ_もう_1_度で向きが替わる() {
    let mut harness = loaded(answer(sample()));
    open_sheet(&mut harness);
    press(&mut harness, "並べる: 時刻");
    let newest = table_rows(&harness);
    press(&mut harness, "並べる: 時刻");
    let oldest = table_rows(&harness);
    press(&mut harness, "並べる: 席");
    let actors = table_rows(&harness);
    assert_eq!(
        (newest, oldest, actors[..2].to_vec()),
        (
            vec![KEY_3, KEY_2, KEY_1, KEY_0],
            vec![KEY_0, KEY_1, KEY_2, KEY_3],
            vec![KEY_0, KEY_1]
        )
    );
}

#[test]
fn 行を押すと_その点を選び_右の盤に出す() {
    let mut app = App::starting(Start::parse("#view=space"));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    let mut harness = harness(app);
    open_sheet(&mut harness);
    harness.get_by_label(KEY_2).click();
    harness.run();
    assert_eq!(
        (
            harness.state().status().selected,
            FIELDS_2.map(|text| shown(&harness, text)),
            harness.state().chosen_row()
        ),
        (KEY_2.to_owned(), [true; FIELDS_2.len()], Some(0))
    );
}

#[test]
fn 空間で点を選ぶと_表のその行を明るくする() {
    let mut app = App::starting(Start::parse("#view=space"));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    let mut harness = harness(app);
    let before = harness.state().chosen_row();
    let at = spot(&harness, 3);
    click_at(&mut harness, at);
    assert_eq!(
        (
            before,
            harness.state().status().selected,
            harness.state().chosen_row()
        ),
        (None, KEY_3.to_owned(), Some(2))
    );
}

#[test]
fn 絞りの字を打つと_合わない点は図と表から消え_指も当たらない() {
    let mut app = App::starting(Start::parse("#view=space"));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    let mut harness = harness(app);
    open_sheet(&mut harness);
    let hidden = spot(&harness, 2);
    type_filter(&mut harness, "haiku");
    harness.hover_at(hidden);
    harness.run();
    let status = harness.state().status();
    assert_eq!(
        (
            status.filter,
            status.listed,
            status.inside,
            status.drawn,
            table_rows(&harness),
            harness.state().hovered()
        ),
        ("haiku".to_owned(), 1, 1, 1, vec![KEY_1], None)
    );
}

#[test]
fn 入口の_filter_は絞りの字の欄に入る() {
    let mut harness = started("#filter=tpm");
    open_sheet(&mut harness);
    let status = harness.state().status();
    assert_eq!(
        (status.filter, status.listed, table_rows(&harness)),
        ("tpm".to_owned(), 2, vec![KEY_2, KEY_3])
    );
}

#[test]
fn 絞りの字の欄で_space_を打つと字に入り_再生しない() {
    let mut harness = loaded(answer(sample()));
    type_filter(&mut harness, "opus");
    harness.key_press(egui::Key::Space);
    harness.get_by_role(Role::TextInput).type_text(" ");
    harness.run();
    assert_eq!(
        (harness.state().status().filter, harness.state().playing()),
        ("opus ".to_owned(), false)
    );
}

// ---- 選びは画面の物（散布図と表でも） ----

/// 最後に描いた散布図の、点 `i` の画面の上の位置。
fn scatter_spot(harness: &Harness<'_, App>, i: usize) -> Pos2 {
    let at = harness.state().scatter_spot(i);
    assert!(at.is_some(), "点 {i} が散布図に写る");
    at.unwrap()
}

#[test]
fn 表を出して行を押すと_右の盤に中身を出し_散布図に枠を描く() {
    let mut harness = loaded(answer(sample()));
    open_sheet(&mut harness);
    let before = (shown(&harness, CHOSEN), harness.state().scatter_ring());
    harness.get_by_label(KEY_2).click();
    harness.run();
    let at = scatter_spot(&harness, 2);
    assert_eq!(
        (
            before,
            harness.state().status().selected,
            shown(&harness, CHOSEN),
            FIELDS_2.map(|text| shown(&harness, text)),
            harness.state().scatter_ring()
        ),
        (
            (false, None),
            KEY_2.to_owned(),
            true,
            [true; FIELDS_2.len()],
            Some(at)
        )
    );
}

#[test]
fn 散布図で点を押すと選び_表のその行を明るくし_esc_で外す() {
    let mut harness = loaded(answer(sample()));
    let at = scatter_spot(&harness, 3);
    click_at(&mut harness, at);
    // 選ぶと右の盤が出て、散布図は狭くなる: 枠は、押した後の点の所に在る。
    let chosen = (
        harness.state().status().selected,
        harness.state().chosen_row(),
        harness.state().scatter_ring() == Some(scatter_spot(&harness, 3)),
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(
        (chosen, harness.state().status().selected),
        ((KEY_3.to_owned(), Some(2), true), String::new())
    );
}

#[test]
fn 散布図でも_窓の外と絞りで隠した点は押しても選ばず_選んだ隠れた点に枠は描かない() {
    // 点 0・1（2026-11-27）は窓の外。
    let mut harness = started(&format!("#window={NOV_28}"));
    let outside = scatter_spot(&harness, 0);
    click_at(&mut harness, outside);
    let after_outside = harness.state().status().selected;
    // 点 2 を選んでから、合わない字で絞る: 選んだまま、枠は描かない。
    let at = scatter_spot(&harness, 2);
    click_at(&mut harness, at);
    type_filter(&mut harness, "haiku");
    assert_eq!(
        (
            after_outside,
            harness.state().status().selected,
            harness.state().scatter_ring()
        ),
        (String::new(), KEY_2.to_owned(), None)
    );
}

// ---- review-22: 表を巻く時・空の答え・絞りの送り直し ----

#[test]
fn 行を押しても表は巻かず_図で選ぶと巻き_読み直しで同じ点なら巻かない() {
    let mut app = App::starting(Start::parse("#view=space"));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    let mut harness = harness(app);
    open_sheet(&mut harness);
    let start = harness.state().table_scrolls();
    // 表の行を押す: その行は指の下に在るので、巻かない。
    harness.get_by_label(KEY_0).click();
    harness.run();
    let row = harness.state().table_scrolls() - start;
    // 空間で点を選ぶ: 表をその行まで巻く。
    let at = spot(&harness, 2);
    click_at(&mut harness, at);
    let plot = harness.state().table_scrolls() - start;
    // 読み直し（前に行が足され、点の番号がずれる）: 同じ点を選んだままなので、巻かない。
    press(&mut harness, RELOAD);
    assert!(harness.state_mut().poll(NOW + 1000).is_some());
    harness.state_mut().loaded(with_new_row_first());
    harness.run();
    let reload = harness.state().table_scrolls() - start;
    assert_eq!(
        (row, plot, reload, harness.state().status().selected),
        (0, 1, 1, KEY_2.to_owned())
    );
}

#[test]
fn 行が_0_の答えでは_表の行の数は_0() {
    let mut harness = loaded(answer(sample()));
    let before = harness.state().status().listed;
    press(&mut harness, RELOAD);
    assert!(harness.state_mut().poll(NOW + 1000).is_some());
    harness.state_mut().loaded(empty());
    harness.run();
    assert_eq!((before, harness.state().status().listed), (4, 0));
}

#[test]
fn 絞りが同じ決まりのままなら_空間の点を送り直さない() {
    let recorder = Recorder::default();
    let mut harness = handed(&recorder);
    recorder.take();
    type_filter(&mut harness, "opus");
    let opus = recorder.take().1;
    // 後ろに空白を足しても、絞りの決まりは同じ（前後の空白は見ない）。
    harness.get_by_role(Role::TextInput).type_text(" ");
    harness.run();
    let space = recorder.take().1;
    assert_eq!(
        (opus, space, harness.state().status().filter),
        (vec![4], vec![], "opus ".to_owned())
    );
}

// ---- そろえる軸 ----

/// そろえる軸のチェック（X・Y・Z）。
fn check<'a>(harness: &'a Harness<'_, App>, axis: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::CheckBox, axis)
}

/// チェックが押せるか（そろえられる軸か）。
fn enabled(harness: &Harness<'_, App>, axis: &str) -> bool {
    !check(harness, axis).accesskit_node().is_disabled()
}

/// チェックを押す。
fn toggle(harness: &mut Harness<'_, App>, axis: &str) {
    check(harness, axis).click();
    harness.run();
    harness.run();
}

/// 散布図の、横と縦の 1 点あたりの値（座標の幅 ÷ 図の箱の幅・高さ）。
fn per_point(harness: &Harness<'_, App>) -> (f64, f64) {
    let [x0, x1, y0, y1] = harness.state().bounds().expect("図を出している");
    let frame = harness.state().scatter_frame().expect("図を出している");
    (
        (x1 - x0) / f64::from(frame.width()),
        (y1 - y0) / f64::from(frame.height()),
    )
}

/// 1 点あたりの値が、縦横で同じ（そろっている）。
fn assert_square(harness: &Harness<'_, App>) {
    let (x, y) = per_point(harness);
    assert!(
        (x / y - 1.0).abs() < 1e-3,
        "横 {x} と縦 {y} の 1 点あたりの値"
    );
}

/// 点がどれも図の箱の内に写る（切れない）。
fn assert_all_inside(harness: &Harness<'_, App>) {
    let frame = harness.state().scatter_frame().expect("図を出している");
    for i in 0..harness.state().status().points {
        let at = harness.state().scatter_spot(i).expect("点の位置");
        assert!(
            frame.expand(0.5).contains(at),
            "点 {i}（{at:?}）が箱 {frame:?} の内"
        );
    }
}

/// 状態の 1 行と、`data-align`・`data-align-note`。
fn assert_align(harness: &Harness<'_, App>, letters: &str, note: &str, line: &str) {
    let status = harness.state().status();
    assert_eq!((status.align.as_str(), status.align_note), (letters, note));
    assert!(shown(harness, line), "状態の行「{line}」");
}

const FREE: &str = "どの軸も伸ばす（そろえていない）";
const NONE: &str = "そろえられる軸が無い（単位と刻み方が同じ数の軸が 2 本要る）";

#[test]
fn 初めの割り当てには_そろえられる軸が無く_チェックはみな灰() {
    let harness = loaded(answer(sample()));
    assert!(shown(&harness, "同じ尺度にそろえる軸"));
    assert!(!enabled(&harness, "X") && !enabled(&harness, "Y"));
    assert_align(&harness, "", "none", NONE);
    // 空間の初め（モデル × 役割 × 出力トークン）も、みな灰。
    let harness = space(answer(sample()));
    for axis in ["X", "Y", "Z"] {
        assert!(!enabled(&harness, axis), "{axis}");
    }
    assert_align(&harness, "", "none", NONE);
}

#[test]
fn 入力と出力の_log_は既定でそろい_1_単位の長さが縦横で同じで_点は切れない() {
    let mut harness = loaded(answer(sample()));
    choose(&mut harness, "X 軸", "入力トークン");
    choose(&mut harness, "Y 軸", "出力トークン");
    harness.run();
    assert!(enabled(&harness, "X") && enabled(&harness, "Y"));
    assert_align(&harness, "xy", "aligned", "X : Y = 1 : 1");
    // 横に長い組（入力 1.4 桁・出力 0.7 桁）。
    assert_square(&harness);
    assert_all_inside(&harness);
    // log どうしなので、軸の名に「1 マス = 10 倍」。
    assert_eq!(
        axis_label(&harness, "横: 入力トークン").as_deref(),
        Some("横: 入力トークン　1 マス = 10 倍")
    );
    // 縦の軸の名は図の左上（横の軸の名は図の下の真ん中）。
    let (tall, wide) = (
        axis_node(&harness, "縦: 出力トークン").rect(),
        axis_node(&harness, "横: 入力トークン").rect(),
    );
    let frame = harness.state().scatter_frame().unwrap();
    assert!(
        tall.bottom() <= frame.top() && tall.left() < frame.left(),
        "{tall:?}"
    );
    assert!(
        wide.top() >= frame.bottom() && wide.left() > tall.right(),
        "{wide:?}"
    );
    // 縦に長い組（入れ替え）でも、比は同じで、点は切れない。
    choose(&mut harness, "X 軸", "出力トークン");
    choose(&mut harness, "Y 軸", "入力トークン");
    harness.run();
    assert_align(&harness, "xy", "aligned", "X : Y = 1 : 1");
    assert_square(&harness);
    assert_all_inside(&harness);
}

#[test]
fn チェックを外すと伸ばし_刻み方を片方だけ替えると灰になり_戻すとそろう() {
    let mut harness = started("#x=inputTokens&y=outputTokens");
    harness.run();
    assert_align(&harness, "xy", "aligned", "X : Y = 1 : 1");
    // X を外す: 今の伸ばし方（範囲は、それぞれの値の幅に余白を足した物）。
    toggle(&mut harness, "X");
    assert_align(&harness, "", "free", FREE);
    let (x, y) = per_point(&harness);
    assert!(
        (x / y - 1.0).abs() > 0.05,
        "伸ばすと、縦横の 1 点あたりの値は違う（{x}・{y}）"
    );
    // また押すと、そろう。
    toggle(&mut harness, "X");
    assert_align(&harness, "xy", "aligned", "X : Y = 1 : 1");
    assert_square(&harness);
    // Y を等間隔にすると、組が無くなり灰（印は残す）。
    harness.get_all_by_label("等間隔").nth(1).unwrap().click();
    harness.run();
    harness.run();
    assert_eq!(harness.state().status().y_scale, "linear");
    assert!(!enabled(&harness, "X") && !enabled(&harness, "Y"));
    assert_align(&harness, "", "none", NONE);
    // log に戻すと、またそろう。
    harness.get_all_by_label("log").nth(1).unwrap().click();
    harness.run();
    harness.run();
    assert_align(&harness, "xy", "aligned", "X : Y = 1 : 1");
    assert_square(&harness);
}

#[test]
fn そろえた等間隔の軸どうしは_横と縦の_1_マスの字が同じ() {
    let mut harness = started("#x=maxContext&y=cacheReadTokens&yscale=linear");
    harness.run();
    assert_align(&harness, "xy", "aligned", "X : Y = 1 : 1");
    assert_square(&harness);
    assert_all_inside(&harness);
    let unit = |label: Option<String>| {
        label.and_then(|t| t.split_once("1 マス = ").map(|(_, u)| u.to_owned()))
    };
    let x = unit(axis_label(&harness, "横: 文脈の長さ"));
    let y = unit(axis_label(&harness, "縦: cache 読みトークン"));
    assert!(x.is_some(), "横の 1 マスの字");
    assert_eq!(x, y);
}

#[test]
fn 等間隔の入力と出力は潰れるので既定でそろえず_人が押せばそろえる() {
    let mut json = sample();
    json["rows"]["inputTokens"] = json!([1, 1, 2, 3, 1]);
    let mut app = App::starting(Start::parse(
        "#x=inputTokens&y=outputTokens&xscale=linear&yscale=linear",
    ));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(json));
    let mut harness = harness(app);
    harness.run();
    // 入力の幅 2・出力の幅 3200: 1/1600 → 頭の 1 桁で 1/2000。
    assert!(enabled(&harness, "X") && enabled(&harness, "Y"));
    assert_align(
        &harness,
        "",
        "squashed",
        "そろえると X が 1/2000 に潰れるので、伸ばしています",
    );
    // 人が押せば、潰れてもそろえる（点は切れない）。
    toggle(&mut harness, "X");
    toggle(&mut harness, "Y");
    let status = harness.state().status();
    assert_eq!(
        (status.align.as_str(), status.align_note),
        ("xy", "aligned")
    );
    // 潰れたのはトークンの軸なので、長さのほかに、金額への効きの見え方も変わることを書く（t-fhn5）。
    assert_align(
        &harness,
        "xy",
        "aligned",
        "X : Y = 1 : 1・X は 1/2000 に潰れる\n潰れた軸の向きの差は小さく見える。トークンの値段は欄で違う（cache の書きは読みより高い）ので、金額への効きまで小さいとは限らない。効きを見るには、その軸のチェックを外す",
    );
    assert_square(&harness);
    assert_all_inside(&harness);
}

#[test]
fn 潰れたのが値段の付かない文脈の長さなら_値段の注は出さない() {
    // 文脈の長さの幅 2・出力の幅 3700: 1/1850 → 1/2000。文脈の長さもトークンを数えるが、値段は付かない。
    let mut json = sample();
    json["rows"]["maxContext"] = json!([61_000, 61_001, 61_002, 61_000, 61_001]);
    let mut app = App::starting(Start::parse(
        "#x=maxContext&y=outputTokens&xscale=linear&yscale=linear",
    ));
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(json));
    let mut harness = harness(app);
    harness.run();
    toggle(&mut harness, "X");
    toggle(&mut harness, "Y");
    assert_align(
        &harness,
        "xy",
        "aligned",
        "X : Y = 1 : 1・X は 1/2000 に潰れる",
    );
}

#[test]
fn 表をしまう_出すでも_そろえた比を保ち_点は切れない() {
    let mut harness = started("#x=inputTokens&y=outputTokens");
    harness.run();
    assert_square(&harness);
    let shut = harness.state().scatter_frame().unwrap();
    open_sheet(&mut harness);
    harness.run();
    assert_ne!(
        harness.state().scatter_frame().unwrap().height(),
        shut.height(),
        "箱の高さが替わる"
    );
    assert_square(&harness);
    assert_all_inside(&harness);
    press(&mut harness, SHUT);
    harness.run();
    assert_square(&harness);
    assert_all_inside(&harness);
}

#[test]
fn 空間で_x_と_y_をそろえると辺の比が幅の比になり_そろえを替えても目は保つ() {
    let mut harness = started("#view=space&x=maxContext&y=cacheReadTokens&yscale=linear");
    harness.run();
    // Z（出力トークン・log）は刻み方が違うので灰。X・Y はそろい、Z は伸ばす。
    assert!(enabled(&harness, "X") && enabled(&harness, "Y") && !enabled(&harness, "Z"));
    assert_align(&harness, "xy", "aligned", "X : Y = 1 : 1・Z は伸ばす");
    // 文脈の長さ 9k〜120k（幅 111k）・cache 読み 2k〜150k（幅 148k）。
    let [ex, ey, ez] = harness.state().space_edges().expect("空間を描いた");
    assert!((ex / ey - 111.0 / 148.0).abs() < 1e-4, "辺の比 {ex} / {ey}");
    assert_eq!((ey, ez), (1.0, 0.7), "広い軸は今の辺のまま、Z は今の辺");
    // 等間隔のそろえた軸の目盛りは 1 つの刻み（1 マスの字が同じ）。
    let x = axis_label(&harness, "X: 文脈の長さ").expect("X の名");
    let y = axis_label(&harness, "Y: cache 読みトークン").expect("Y の名");
    assert_eq!(
        x.split_once('（').map(|p| p.1),
        y.split_once('（').map(|p| p.1)
    );
    // 回してから、そろえを外す: 目は保ち、辺は今の辺に戻る。
    let eye = turned(&mut harness);
    toggle(&mut harness, "X");
    assert_eq!(harness.state().eye(), eye, "そろえを替えても目を保つ");
    assert_eq!(harness.state().space_edges(), Some([1.0, 1.0, 0.7]));
    assert_align(&harness, "", "free", FREE);
    toggle(&mut harness, "X");
    assert_eq!(harness.state().eye(), eye);
    assert_align(&harness, "xy", "aligned", "X : Y = 1 : 1・Z は伸ばす");
}

/// 手伝いの種類の解説の見本（docs の `agents.json` を読んで確かめた表）。`main` だけを持つ（`Explore` は持たない）。
fn docs() -> hexascope_core::AgentDocs {
    let raw = serde_json::from_value(json!({
        "version": 1,
        "page": "https://docs.example/roster/agents/",
        "agents": [{
            "name": "main",
            "url": "https://docs.example/roster/agents/#main",
            "summary": "席の本体の会話。手伝いでない回。"
        }]
    }))
    .unwrap();
    hexascope_core::AgentDocs::from_raw("https://docs.example/roster/agents.json", raw).unwrap()
}

const DOCS_LINK: &str = "docs で読む ↗";
const DOCS_NONE: &str = "docs に解説なし";

#[test]
fn 解説は_開いて初めの_1_度と_読み直すの後に読み_読む間も前の表を出したまま() {
    let mut app = App::new();
    assert_eq!(app.status().docs, "off");
    assert!(app.docs_request());
    assert_eq!(app.status().docs, "loading");
    // 読んでいる間と、読めた後は、求めない。
    assert!(!app.docs_request());
    app.docs_loaded(Docs::Ready(docs()));
    assert_eq!(app.status().docs, "ready");
    assert!(!app.docs_request());
    // 「読み直す」を押すと、もう 1 度読む（読む間も、前に読めた表を出したまま）。
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    let mut harness = harness(app);
    press(&mut harness, RELOAD);
    assert!(harness.state_mut().docs_request());
    assert_eq!(harness.state().status().docs, "ready");
    // 読めなければ、解説を出さない（前の表も捨てる）。設定が無ければ off。
    harness.state_mut().docs_loaded(Docs::Failed);
    assert_eq!(harness.state().status().docs, "failed");
    harness.state_mut().docs_loaded(Docs::Off);
    assert_eq!(harness.state().status().docs, "off");
}

#[test]
fn 右の盤は_手伝いの種類の下に_docs_の要約と_link_を出し_無い名は解説なしと頁への_link() {
    // 解説を読めていない時は、今のまま（要約も link も出さない）。
    let mut harness = space(answer(sample()));
    let at = spot(&harness, 2);
    click_at(&mut harness, at);
    assert_eq!(harness.state().status().selected, KEY_2);
    assert!(!shown(&harness, DOCS_LINK));
    assert!(!shown(&harness, DOCS_NONE));
    // 読めた: 点 2 は main なので、要約と、節への link。
    harness.state_mut().docs_loaded(Docs::Ready(docs()));
    harness.run();
    assert!(shown(&harness, "席の本体の会話。手伝いでない回。"));
    let link = harness.get_by_label(DOCS_LINK);
    assert_eq!(link.accesskit_node().role(), Role::Link);
    assert!(!shown(&harness, DOCS_NONE));
    // Explore の点（行 2。点 0〜3 のどれか）を選ぶと、docs に無い名なので「docs に解説なし」と、頁への link。
    let explore = (0..4)
        .find(|&i| {
            let at = spot(&harness, i);
            click_at(&mut harness, at);
            harness.state().status().selected.ends_with("|Explore")
        })
        .expect("Explore の点が在る");
    assert!(explore < 4);
    assert!(shown(&harness, DOCS_NONE));
    assert!(shown(&harness, "解説の頁 ↗"));
    assert!(!shown(&harness, DOCS_LINK));
}

#[test]
fn 解説を読んでいる間に読み直すを押しても_新しい読みは始めず_届いてから読み直す() {
    let mut app = App::new();
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(sample()));
    assert!(app.docs_request());
    let mut harness = harness(app);
    // 1 つ目の読みが届く前に「読み直す」を押す: 2 つ目は始めない（答えが前後しない）。
    press(&mut harness, RELOAD);
    assert!(!harness.state_mut().docs_request());
    assert_eq!(harness.state().status().docs, "loading");
    // 1 つ目が届いた後に、求めておいた読み直しを始める（1 度だけ）。
    harness.state_mut().docs_loaded(Docs::Ready(docs()));
    assert!(harness.state_mut().docs_request());
    assert!(!harness.state_mut().docs_request());
    // 読み直しの間も、前の表を出したまま。
    assert_eq!(harness.state().status().docs, "ready");
}

#[test]
fn 左の盤に点の種類の切り替えは無い() {
    let harness = loaded(answer(sample()));
    assert!(!shown(&harness, "点の種類"), "「点の種類」は無い");
    for label in ["使用量", "課題"] {
        assert!(
            harness
                .query_by_role_and_label(Role::Button, label)
                .is_none(),
            "「{label}」の button は無い"
        );
    }
}

// 課題の点（点の種類「課題」。`/api/four-keys` と `/api/rows` から組む）。

/// 見本の four-keys の答え。課題 t-1 は変更 2 つ（o/a・o/b。リードタイム 2・8 時間 → 中央 5）、t-2 は変更 2 つ（o/a。
/// 18 時間と、まだデプロイしていない物 → 中央 18）。t-3 は額が無く（結べない変更 1）、Key の無い変更が 1 つ。
fn four_keys() -> Value {
    json!({
        "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z", "asOf": "2026-11-28T12:35:00Z",
        "truncated": false,
        "changes": [
            {"repo": "o/a", "number": 1, "issueKey": "t-1", "leadTimeHours": 2.0,
             "mergedAt": "2026-11-27T09:00:00Z", "deployedAt": "2026-11-27T11:00:00Z"},
            {"repo": "o/b", "number": 2, "issueKey": "t-1", "leadTimeHours": 8.0,
             "mergedAt": "2026-11-27T10:00:00Z", "deployedAt": "2026-11-27T18:00:00Z"},
            {"repo": "o/a", "number": 3, "issueKey": "t-2", "leadTimeHours": 18.0,
             "mergedAt": "2026-11-27T12:00:00Z", "deployedAt": "2026-11-28T06:00:00Z"},
            {"repo": "o/a", "number": 4, "issueKey": "t-2", "leadTimeHours": null,
             "mergedAt": "2026-11-28T10:00:00Z", "deployedAt": null},
            {"repo": "o/c", "number": 5, "issueKey": "t-3", "leadTimeHours": 1.0,
             "mergedAt": "2026-11-28T10:00:00Z", "deployedAt": "2026-11-28T11:00:00Z"},
            {"repo": "o/c", "number": 6, "issueKey": null, "leadTimeHours": 1.0,
             "mergedAt": "2026-11-28T10:30:00Z", "deployedAt": "2026-11-28T11:30:00Z"},
        ],
        "weeks": [],
    })
}

fn fk(json: Value) -> hexascope_core::FourKeys {
    serde_json::from_value(json).unwrap()
}

/// four-keys の設定が真の `/api/config`。
fn config(four_keys: bool) -> Config {
    Config {
        agent_docs: None,
        four_keys,
        callboard_link: Some("http://127.0.0.1:8803".to_owned()),
    }
}

const USAGE: &str = "使用量";
const ISSUES: &str = "課題";
const FOUR_KEYS_OFF: &str = "four-keys の設定がありません";
const ISSUE_CHOSEN: &str = "選んだ課題";
const TASK_LINK: &str = "callboard で課題の筋を見る ↗";
const ISSUES_SPACE: &str = "課題の点は散布図と表だけ（空間には出さない）";
const ISSUES_CUT: &str =
    "変更が多く、途中で切れています（課題の変更の数とリードタイムは、読めた変更だけの数）";

/// 点の種類の button（`使用量`・`課題`）。
fn kind_button<'a>(harness: &'a Harness<'_, App>, label: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::Button, label)
}

/// 点の種類の button が押せるか。
fn kind_enabled(harness: &Harness<'_, App>, label: &str) -> bool {
    harness
        .query_by_role_and_label(Role::Button, label)
        .is_some_and(|node| !node.accesskit_node().is_disabled())
}

fn choose_kind(harness: &mut Harness<'_, App>, label: &str) {
    assert!(kind_enabled(harness, label), "「{label}」が押せる");
    kind_button(harness, label).click();
    harness.run();
}

/// 行と four-keys（`answer`）を読めた画面（点の種類はまだ使用量）。four-keys は、行と同じ期間で読む。
fn with_four_keys(answer_json: Value) -> Harness<'static, App> {
    let mut app = App::new();
    let request = app.poll(NOW).expect("初めの読み");
    app.loaded(answer(sample()));
    app.configured(Some(config(true)));
    assert_eq!(app.four_keys_request(), Some(request));
    app.four_keys_loaded(Ok(fk(answer_json)));
    harness(app)
}

/// 課題の点を出した画面。
fn issues_shown(answer_json: Value) -> Harness<'static, App> {
    let mut harness = with_four_keys(answer_json);
    choose_kind(&mut harness, ISSUES);
    harness
}

fn issue_spot(harness: &Harness<'_, App>, key: &str) -> Pos2 {
    let at = harness.state().issue_spot(key);
    assert!(at.is_some(), "課題 {key} が散布図に写る");
    at.unwrap()
}

#[test]
fn 点の種類の切り替えが左の盤に在り_four_keys_の設定が無ければ課題を選べず訳を出す() {
    // 設定がまだ届いていない時も、偽の時も、課題は押せない。
    let mut harness = loaded(answer(sample()));
    assert!(kind_enabled(&harness, USAGE));
    assert!(shown(&harness, ISSUES), "課題の button が在る");
    assert!(!kind_enabled(&harness, ISSUES));
    harness.state_mut().configured(Some(config(false)));
    harness.run();
    assert!(!kind_enabled(&harness, ISSUES));
    assert!(shown(&harness, FOUR_KEYS_OFF));
    assert_eq!(
        harness.state_mut().four_keys_request(),
        None,
        "設定が無ければ読まない"
    );
    let status = harness.state().status();
    assert_eq!((status.kind, status.four_keys), ("usage", "off"));
}

#[test]
fn four_keys_を読めないと課題を選べず訳を出し_課題の点を出していれば使用量に戻す() {
    let mut harness = issues_shown(four_keys());
    assert_eq!(harness.state().status().kind, "issues");
    // 読み直しで、four-keys が読めなかった。
    press(&mut harness, RELOAD);
    let request = harness.state_mut().poll(NOW + 1).expect("読み直す");
    harness.state_mut().loaded(answer(sample()));
    assert_eq!(harness.state_mut().four_keys_request(), Some(request));
    harness.state_mut().four_keys_loaded(Err(Failure::FourKeys));
    harness.run();
    assert!(!kind_enabled(&harness, ISSUES));
    assert!(shown(
        &harness,
        "four-keys を読めません（サーバーが four-keys に聞けません）"
    ));
    let status = harness.state().status();
    assert_eq!(
        (status.kind, status.four_keys, status.issues),
        ("usage", "failed", 0)
    );
    assert!(shown(&harness, "横: 時刻"), "使用量の散布図に戻る");
}

#[test]
fn 課題の点は_変更と額の両方が在る課題_既定の軸は横がリードタイムで縦が額_大きさは変更の数() {
    let harness = issues_shown(four_keys());
    let status = harness.state().status();
    assert_eq!(
        (status.kind, status.four_keys, status.issues),
        ("issues", "ready", 2)
    );
    assert!(shown(&harness, "横: リードタイムの中央（時間）"));
    assert!(shown(&harness, "縦: 額 (USD)"));
    // 左の盤の選び（X・Y・大きさ）は課題の欄。使用量の色の選びは出さない。
    for (slot, field) in [
        ("X 軸", "リードタイムの中央（時間）"),
        ("Y 軸", "額 (USD)"),
        ("大きさ", "変更の数"),
    ] {
        let node = harness.get_by_role_and_label(Role::ComboBox, slot);
        assert_eq!(node.value().as_deref(), Some(field), "{slot}");
    }
    assert!(!combo(&harness, "色"));
    // 2 つの課題が散布図に写る。リードタイムの短い t-1 が左、額の大きい t-2 が上。
    let (one, two) = (issue_spot(&harness, "t-1"), issue_spot(&harness, "t-2"));
    assert!(one.x < two.x && two.y < one.y, "{one:?} {two:?}");
    assert!(
        harness.state().issue_spot("t-3").is_none(),
        "額の無い課題は点にしない"
    );
    // 結べなかった物の 1 行と、額の注。
    assert!(shown(
        &harness,
        "結べなかった物: 額 $0.00（Key の無い席）・$0.00（変更の無い課題）・変更 1（額の無い課題）・1（Key の無い変更）"
    ));
    assert!(shown(
        &harness,
        "額は、額の内訳の有る行（castlist 2.3.0 から）だけ"
    ));
    assert!(!shown(&harness, ISSUES_CUT));
}

#[test]
fn 課題の欄を選び替えると_軸の名が替わる() {
    let mut harness = issues_shown(four_keys());
    choose(&mut harness, "X 軸", "触った repo の数");
    assert!(shown(&harness, "横: 触った repo の数"));
    choose(&mut harness, "Y 軸", "変更の数");
    assert!(shown(&harness, "縦: 変更の数"));
    // 使用量に戻すと、使用量の割り当てのまま。
    choose_kind(&mut harness, USAGE);
    assert!(shown(&harness, "横: 時刻"));
    assert!(shown(&harness, "縦: 金額 (USD)"));
}

#[test]
fn リードタイムの無い課題は_リードタイムの軸の図に出さず_その数を書く() {
    let mut json = four_keys();
    // t-2 のデプロイした変更を除く: t-2 はリードタイムが無い。
    json["changes"].as_array_mut().unwrap().remove(2);
    let harness = issues_shown(json);
    assert_eq!(harness.state().status().issues, 2);
    assert!(harness.state().issue_spot("t-1").is_some());
    assert!(harness.state().issue_spot("t-2").is_none());
    assert!(shown(
        &harness,
        "リードタイムの無い課題 1 は図に出さない（表に在る）"
    ));
}

#[test]
fn 課題の点を押すと右の盤に中身と変更の一覧と_callboard_の課題の筋への_link_を出す() {
    let mut harness = issues_shown(four_keys());
    assert_eq!(harness.state().issue_link(), None);
    let at = issue_spot(&harness, "t-1");
    click_at(&mut harness, at);
    assert_eq!(harness.state().status().issue, "t-1");
    assert!(shown(&harness, ISSUE_CHOSEN));
    for text in [
        "5.0 時間",
        "$1.54",
        "o/a, o/b",
        "o/a #1 ・ 2.0 時間 ・ 2026-11-27 11:00 UTC",
        "o/b #2 ・ 8.0 時間 ・ 2026-11-27 18:00 UTC",
    ] {
        assert!(shown(&harness, text), "{text}");
    }
    let link = harness.get_by_label(TASK_LINK);
    assert_eq!(link.accesskit_node().role(), Role::Link);
    assert_eq!(
        harness.state().issue_link().as_deref(),
        Some("http://127.0.0.1:8803/messages/tasks/t-1")
    );
    // まだデプロイしていない変更。
    let at = issue_spot(&harness, "t-2");
    click_at(&mut harness, at);
    assert_eq!(harness.state().status().issue, "t-2");
    assert!(shown(&harness, "o/a #4 ・ — ・ まだデプロイしていない"));
    assert!(shown(&harness, "18.0 時間"));
    // Esc で外す（使用量の点の選びには触らない）。
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(harness.state().status().issue, "");
    assert_eq!(harness.state().issue_link(), None);
}

#[test]
fn 使用量の点の選びと課題の選びは別に持ち_切り替えて戻ってもそれぞれ残る() {
    let mut harness = with_four_keys(four_keys());
    let at = scatter_spot(&harness, 2);
    click_at(&mut harness, at);
    assert_eq!(harness.state().status().selected, KEY_2);
    choose_kind(&mut harness, ISSUES);
    let at = issue_spot(&harness, "t-2");
    click_at(&mut harness, at);
    let status = harness.state().status();
    assert_eq!(
        (status.selected.as_str(), status.issue.as_str()),
        (KEY_2, "t-2")
    );
    // 使用量に戻すと、使用量の点の選びの盤（課題の盤でない）。
    choose_kind(&mut harness, USAGE);
    assert!(shown(&harness, CHOSEN));
    assert!(!shown(&harness, ISSUE_CHOSEN));
    // 使用量の画面の Esc は、使用量の選びだけを外す。
    harness.key_press(egui::Key::Escape);
    harness.run();
    let status = harness.state().status();
    assert_eq!(
        (status.selected.as_str(), status.issue.as_str()),
        ("", "t-2")
    );
    choose_kind(&mut harness, ISSUES);
    assert!(shown(&harness, ISSUE_CHOSEN));
    assert_eq!(harness.state().status().issue, "t-2");
}

#[test]
fn 課題の点の表は_課題の欄の表で_行を押すと選ぶ() {
    let mut harness = issues_shown(four_keys());
    assert!(shown(&harness, "2 課題"), "しまった帯の数");
    open_sheet(&mut harness);
    for header in [
        "Key",
        "変更の数",
        "リードタイムの中央（時間）",
        "額 (USD)",
        "repo",
    ] {
        assert!(
            harness
                .query_by_role_and_label(Role::Button, &format!("並べる: {header}"))
                .is_some()
                || shown(&harness, header),
            "{header}"
        );
    }
    // 行は課題の Key で引ける（額の大きい順: t-2 が上）。
    let top = |key: &str| {
        harness
            .get_by_role_and_label(Role::Button, key)
            .rect()
            .top()
    };
    assert!(top("t-2") < top("t-1"));
    harness.get_by_role_and_label(Role::Button, "t-1").click();
    harness.run();
    assert_eq!(harness.state().status().issue, "t-1");
    assert!(shown(&harness, TASK_LINK));
}

#[test]
fn 課題の点は空間に出さず_空間の枚にはその訳を出す() {
    let mut harness = issues_shown(four_keys());
    press(&mut harness, "空間");
    assert!(shown(&harness, ISSUES_SPACE));
    assert!(!shown(&harness, SPACE_AXES[0]));
    assert_eq!(harness.state().status().drawn, 0);
    // 使用量に戻すと、空間を描く。
    choose_kind(&mut harness, USAGE);
    assert!(!shown(&harness, ISSUES_SPACE));
    assert!(shown(&harness, SPACE_AXES[0]));
}

#[test]
fn 入口の_points_issues_で課題の点を出し_時の窓は課題の点に掛けない() {
    // どの課題の変更も含まない窓（期間の初めの 1 日）。課題の点は窓に依らない（窓が効くのは使用量の点）。
    let mut harness = started("#points=issues&window=2026-10-28T12:34:56Z/2026-10-29T12:34:56Z");
    assert_eq!(
        harness.state().status().kind,
        "usage",
        "four-keys を読むまでは使用量"
    );
    harness.state_mut().configured(Some(config(true)));
    let request = harness
        .state_mut()
        .four_keys_request()
        .expect("行と同じ期間で読む");
    assert_eq!(
        (request.from.as_str(), request.to.as_str()),
        ("2026-10-28T12:34:56Z", "2026-11-28T12:34:56Z")
    );
    harness.state_mut().four_keys_loaded(Ok(fk(four_keys())));
    harness.run();
    let status = harness.state().status();
    assert_eq!(status.kind, "issues");
    assert!(!status.window.is_empty(), "窓は在る");
    let at = issue_spot(&harness, "t-1");
    click_at(&mut harness, at);
    assert_eq!(harness.state().status().issue, "t-1");
}

#[test]
fn four_keys_の答えが切れていれば_課題の点に切れた印を出す() {
    let mut json = four_keys();
    json["truncated"] = json!(true);
    let mut harness = issues_shown(json);
    assert!(shown(&harness, ISSUES_CUT));
    // 使用量の点では出さない（使用量の数は切れていない）。
    choose_kind(&mut harness, USAGE);
    assert!(!shown(&harness, ISSUES_CUT));
}

// 週の数の行（時の帯の下）と、左の盤の「記した物だけ」（`/api/four-keys` の週の数）。

/// 見本の four-keys の答えに、週の数を足した物（期間 10-28〜11-28 の 5 週。初めの W44 と終わりの W48 は途中）。
/// W47 は o/a（デプロイ 4・記した物 2・推し量りの障害 1）と o/b（デプロイ 1・記した物 1）で、和はデプロイ 5（推し量り 2）・
/// 障害 1（推し量り 1）→ 変更障害率 20%。記した物だけならデプロイ 3・障害 0。W48 のリードタイムは、その週にデプロイした
/// 変更（2・8・18・1・1 時間）の中央 2 時間。
fn four_keys_weeks() -> Value {
    let week = |repo: &str, week: &str, monday: &str, n: [i32; 5]| {
        json!({
            "repo": repo, "week": week, "monday": monday,
            "deployments": n[0], "failedDeployments": n[1], "inferredFailedDeployments": n[2],
            "recordedDeployments": n[3], "recordedFailedDeployments": n[4],
        })
    };
    let mut json = four_keys();
    json["weeks"] = json!([
        week("o/a", "2026-W44", "2026-10-26", [1, 0, 0, 1, 0]),
        week("o/a", "2026-W45", "2026-11-02", [0, 0, 0, 0, 0]),
        week("o/a", "2026-W46", "2026-11-09", [0, 0, 0, 0, 0]),
        week("o/a", "2026-W47", "2026-11-16", [4, 1, 1, 2, 0]),
        week("o/a", "2026-W48", "2026-11-23", [2, 0, 0, 2, 0]),
        week("o/b", "2026-W47", "2026-11-16", [1, 0, 0, 1, 0]),
    ]);
    json
}

const W44: &str = "W44（途中） デプロイ 1・変更障害率 0%・リードタイム —";
const W45: &str = "W45 デプロイ 0・変更障害率 —・リードタイム —";
const W47: &str = "W47 デプロイ 5（推 2）・変更障害率 20%（推し量り 1）・リードタイム —";
const W47_RECORDED: &str = "W47 デプロイ 3・変更障害率 0%・リードタイム —";
const W48: &str = "W48（途中） デプロイ 2・変更障害率 0%・リードタイム 2.0 時間";
const RECORDED: &str = "記した物だけ";
const RECORDED_NOTE: &str =
    "週の数の行だけに効く（課題の点は替わらない。変更の読みには記した物だけが無い）";

#[test]
fn 週の数の行は_four_keys_を読めた時だけ_時の帯の下に出し_端の週は途中と書く() {
    // four-keys の設定が無い間は出さない。
    let mut harness = loaded(answer(sample()));
    let strip = harness.state().strip().expect("時の帯");
    assert_eq!(harness.state().weeks_row(), None);
    assert_eq!(harness.state().status().weeks, 0);
    harness.state_mut().configured(Some(config(false)));
    harness.run();
    assert_eq!(harness.state().weeks_row(), None);
    assert!(!shown(&harness, W47));

    // 読めたら、使用量の点のままでも出す。
    let mut harness = with_four_keys(four_keys_weeks());
    assert_eq!(harness.state().status().kind, "usage");
    for text in [W44, W45, W47, W48] {
        assert!(shown(&harness, text), "{text}");
    }
    let status = harness.state().status();
    assert_eq!(
        (status.weeks, status.recorded, status.inferred),
        (5, false, 2)
    );
    // 時の帯の下の別の行（時の帯の棒の枠は、行の無い時と同じ大きさ）。
    let row = harness.state().weeks_row().expect("週の数の行");
    let bars = harness.state().strip().expect("時の帯");
    assert_eq!(bars.size(), strip.size(), "時の帯の高さは替えない");
    assert!(
        row.min.y >= bars.max.y,
        "行は時の帯の下（{row:?}・{bars:?}）"
    );
    assert!(row.max.y <= 800.5);
    // 週の字は 1 行で、行の内に在る（いちばん新しい週は見えている）。
    let newest = harness.get_by_label(W48).rect();
    assert!(
        newest.min.y >= row.min.y - 0.5 && newest.max.y <= row.max.y + 0.5,
        "{newest:?}"
    );
    assert!(newest.max.x <= row.max.x + 0.5, "{newest:?}・{row:?}");
    // 課題の点にしても出したまま。
    choose_kind(&mut harness, ISSUES);
    assert!(shown(&harness, W47));
    assert_eq!(harness.state().status().weeks, 5);
    // 読めなくなれば消す。
    press(&mut harness, RELOAD);
    let request = harness.state_mut().poll(NOW + 1).expect("読み直す");
    harness.state_mut().loaded(answer(sample()));
    assert_eq!(harness.state_mut().four_keys_request(), Some(request));
    harness.state_mut().four_keys_loaded(Err(Failure::FourKeys));
    harness.run();
    assert!(!shown(&harness, W47));
    assert_eq!(harness.state().weeks_row(), None);
    assert_eq!(harness.state().status().weeks, 0);
}

#[test]
fn 週の数が無い答えなら_行にその訳を出す() {
    let harness = with_four_keys(four_keys());
    assert!(shown(
        &harness,
        "この期間に、four-keys の週の数は有りません"
    ));
    assert_eq!(harness.state().status().weeks, 0);
    assert!(harness.state().weeks_row().is_some());
}

#[test]
fn 記した物だけを入れると_週の数の行を記した物だけで描き_推し量りの字が消え_課題の点は替わらない() {
    let mut harness = with_four_keys(four_keys_weeks());
    choose_kind(&mut harness, ISSUES);
    let issues = harness.state().status().issues;
    assert!(shown(&harness, RECORDED_NOTE));
    let check = harness.get_by_role_and_label(Role::CheckBox, RECORDED);
    check.click();
    harness.run();
    assert!(shown(&harness, W47_RECORDED));
    assert!(!shown(&harness, W47));
    assert!(
        harness.query_all_by_label_contains("推").next().is_none(),
        "推し量りの字が無い"
    );
    let status = harness.state().status();
    assert_eq!((status.recorded, status.inferred), (true, 0));
    assert_eq!(status.issues, issues, "課題の点は替わらない");
    // 外すと戻る。
    harness
        .get_by_role_and_label(Role::CheckBox, RECORDED)
        .click();
    harness.run();
    assert!(shown(&harness, W47));
    assert_eq!(harness.state().status().inferred, 2);
}

#[test]
fn 記した物だけの切り替えは_four_keys_を読めた時だけ左の盤に出す() {
    let mut harness = loaded(answer(sample()));
    assert!(
        harness
            .query_by_role_and_label(Role::CheckBox, RECORDED)
            .is_none()
    );
    harness.state_mut().configured(Some(config(true)));
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::CheckBox, RECORDED)
            .is_none(),
        "読んでいる間"
    );
    let _ = harness.state_mut().four_keys_request();
    harness.state_mut().four_keys_loaded(Err(Failure::FourKeys));
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::CheckBox, RECORDED)
            .is_none(),
        "読めない"
    );
}

#[test]
fn 入口の_recorded_1_で記した物だけで始める() {
    let mut harness = started("#recorded=1");
    assert!(harness.state().status().recorded);
    harness.state_mut().configured(Some(config(true)));
    let _ = harness.state_mut().four_keys_request();
    harness
        .state_mut()
        .four_keys_loaded(Ok(fk(four_keys_weeks())));
    harness.run();
    assert!(shown(&harness, W47_RECORDED));
    assert!(!shown(&harness, W47));
    let status = harness.state().status();
    assert_eq!(
        (status.weeks, status.recorded, status.inferred),
        (5, true, 0)
    );
}

#[test]
fn 課題の点の初めの点の位置と_選んだ課題の_callboard_の_link_を_data_の欄に書く() {
    let mut harness = issues_shown(four_keys());
    let status = harness.state().status();
    assert_eq!(status.issue_link, "");
    let first = issue_spot(&harness, "t-1");
    assert_eq!(
        status.issue_probe,
        format!("{:.1},{:.1}", first.x, first.y),
        "Key の順で初めの点"
    );
    click_at(&mut harness, first);
    let status = harness.state().status();
    assert_eq!(status.issue, "t-1");
    assert_eq!(
        status.issue_link,
        "http://127.0.0.1:8803/messages/tasks/t-1"
    );
    // 使用量の点の時は書かない。
    choose_kind(&mut harness, USAGE);
    let status = harness.state().status();
    assert_eq!(
        (status.issue_probe.as_str(), status.issue_link.as_str()),
        ("", "")
    );
}

// review-10 の指摘。

const FOUR_KEYS_LOADING: &str = "four-keys を読んでいます";
/// 7 日の期間の初め（NOW から 7 日遡る）。
const WEEK_FROM: &str = "2026-11-21T12:34:56Z";

/// 答えの期間を 7 日にした物（行と four-keys の答えのどちらにも使う）。
fn week(mut json: Value) -> Value {
    json["from"] = json!(WEEK_FROM);
    json
}

/// 課題の点を出していない（読んでいる訳を出し、課題は押せず、使用量の点）。
fn issues_waiting(harness: &Harness<'_, App>) {
    let status = harness.state().status();
    assert_eq!((status.kind, status.issues), ("usage", 0));
    assert!(!kind_enabled(harness, ISSUES));
    assert!(shown(harness, FOUR_KEYS_LOADING));
}

#[test]
fn 期間を替えて行だけ落ちた時は_課題の点を出さない() {
    let mut harness = issues_shown(four_keys());
    press(&mut harness, "7 日");
    let request = harness.state_mut().poll(NOW).expect("7 日で読む");
    assert_eq!(request.from, WEEK_FROM);
    // 7 日の行は読めず（31 日の行が残る）、four-keys だけ 7 日で読めた: 31 日の額と 7 日の変更を結ばない。
    harness.state_mut().failed(Failure::Busy);
    assert_eq!(harness.state_mut().four_keys_request(), Some(request));
    harness
        .state_mut()
        .four_keys_loaded(Ok(fk(week(four_keys()))));
    harness.run();
    issues_waiting(&harness);
}

#[test]
fn 期間を替えた直後_新しい行と古い_four_keys_の答えでは点を出さず_four_keys_が届けば出す() {
    let mut harness = issues_shown(four_keys());
    press(&mut harness, "7 日");
    let request = harness.state_mut().poll(NOW).expect("7 日で読む");
    harness.state_mut().loaded(answer(week(sample())));
    harness.run();
    issues_waiting(&harness);
    assert_eq!(harness.state_mut().four_keys_request(), Some(request));
    harness
        .state_mut()
        .four_keys_loaded(Ok(fk(week(four_keys()))));
    harness.run();
    let status = harness.state().status();
    assert_eq!((status.kind, status.issues), ("issues", 2));
}

// review-15 の指摘 2〜5。

#[test]
fn 期間を替えて行だけ先に届いた時は_週の行を出さず_four_keys_が届けば出す() {
    let mut harness = with_four_keys(four_keys_weeks());
    assert_eq!(harness.state().status().weeks, 5);
    press(&mut harness, "7 日");
    let request = harness.state_mut().poll(NOW).expect("7 日で読む");
    harness.state_mut().loaded(answer(week(sample())));
    harness.run();
    // 7 日の時の帯の下に、31 日の週を出さない。
    assert!(!shown(&harness, W47));
    assert_eq!(harness.state().weeks_row(), None);
    let status = harness.state().status();
    assert_eq!((status.weeks, status.inferred), (0, 0));
    assert_eq!(harness.state_mut().four_keys_request(), Some(request));
    harness
        .state_mut()
        .four_keys_loaded(Ok(fk(week(four_keys_weeks()))));
    harness.run();
    // 7 日の期間では、W47 は期間の初めの途中の週。
    assert!(shown(
        &harness,
        "W47（途中） デプロイ 5（推 2）・変更障害率 20%（推し量り 1）・リードタイム —"
    ));
    assert!(harness.state().weeks_row().is_some());
    let status = harness.state().status();
    assert_eq!((status.weeks, status.inferred), (5, 2));
}

/// 行と four-keys の答えを、同じ期間（`from`〜`to`）で読めた画面（four-keys は `four_keys_json` の期間を替えた物）。
fn with_span(from: &str, to: &str, four_keys_json: Value) -> Harness<'static, App> {
    let span = |mut json: Value| {
        json["from"] = json!(from);
        json["to"] = json!(to);
        json
    };
    let mut app = App::new();
    let _ = app.poll(NOW).expect("初めの読み");
    app.loaded(answer(span(sample())));
    app.configured(Some(config(true)));
    assert!(app.four_keys_request().is_some());
    app.four_keys_loaded(Ok(fk(span(four_keys_json))));
    harness(app)
}

#[test]
fn 行の答えに期間が無ければ_週の行も記した物だけのチェックも出さない() {
    // from と to が同じ（期間の長さが 0）: 時の帯も週の行も描けない。
    let at = "2026-11-28T12:34:56Z";
    let harness = with_span(at, at, four_keys_weeks());
    assert_eq!(harness.state().strip(), None);
    assert_eq!(harness.state().weeks_row(), None);
    assert_eq!(harness.state().status().weeks, 0);
    assert!(
        harness
            .query_by_role_and_label(Role::CheckBox, RECORDED)
            .is_none(),
        "効く所の無いチェックは出さない"
    );
}

/// 週の数の 1 行（repo `o/a`。lead は無い）。
fn week_row(week: &str, monday: &str, deployments: i32) -> Value {
    json!({
        "repo": "o/a", "week": week, "monday": monday,
        "deployments": deployments, "failedDeployments": 0, "inferredFailedDeployments": 0,
        "recordedDeployments": deployments, "recordedFailedDeployments": 0,
    })
}

#[test]
fn 一年の期間で同じ週の番号が重なれば_週の名に年を付け_重ならなければ付けない() {
    let mut json = four_keys();
    json["changes"] = json!([]);
    json["weeks"] = json!([
        week_row("2025-W48", "2025-11-24", 1),
        week_row("2026-W01", "2025-12-29", 0),
        week_row("2026-W48", "2026-11-23", 2),
    ]);
    let harness = with_span("2025-11-28T12:34:56Z", "2026-11-28T12:34:56Z", json);
    for text in [
        "2025-W48（途中） デプロイ 1・変更障害率 0%・リードタイム —",
        "2026-W01 デプロイ 0・変更障害率 —・リードタイム —",
        "2026-W48（途中） デプロイ 2・変更障害率 0%・リードタイム —",
    ] {
        assert!(shown(&harness, text), "{text}");
    }
    // 年をまたいでも、番号が重ならなければ今のまま。
    let mut json = four_keys();
    json["changes"] = json!([]);
    json["weeks"] = json!([
        week_row("2025-W52", "2025-12-22", 1),
        week_row("2026-W01", "2025-12-29", 2),
    ]);
    let harness = with_span("2025-12-24T12:34:56Z", "2026-01-02T12:34:56Z", json);
    for text in [
        "W52（途中） デプロイ 1・変更障害率 0%・リードタイム —",
        "W01（途中） デプロイ 2・変更障害率 0%・リードタイム —",
    ] {
        assert!(shown(&harness, text), "{text}");
    }
}

#[test]
fn 課題の散布図を描かない枚では_課題の初めの点の位置を書かない() {
    let mut harness = issues_shown(four_keys());
    assert_ne!(harness.state().status().issue_probe, "");
    open_sheet(&mut harness);
    // 表の tab だけを開く（課題の散布図は描かない）。
    let to = harness.get_by_label(SPACE_TAB).rect().right_center() + vec2(60.0, 0.0);
    drag_tab(&mut harness, TABLE_TAB, to);
    assert_eq!(harness.state().status().panes, "table");
    assert_eq!(harness.state().status().issue_probe, "");
    assert_eq!(harness.state().issue_spot("t-1"), None);
}

#[test]
fn 同じ設定がまた届いても_課題の散布図の動かした所は戻らない() {
    let mut harness = issues_shown(four_keys());
    let (one, two) = (issue_spot(&harness, "t-1"), issue_spot(&harness, "t-2"));
    // 2 つの点の間の下（点の無い所）から、左へ動かす。
    let from = pos2((one.x + two.x) / 2.0, (one.y + two.y) / 2.0 + 20.0);
    drag(&mut harness, from, vec2(-30.0, 0.0));
    let moved = issue_spot(&harness, "t-2");
    assert!(moved.x < two.x - 10.0, "{two:?} → {moved:?}");
    // 「読み直す」で設定がまた届いた（four-keys の状態も答えも同じ）。
    harness.state_mut().configured(Some(config(true)));
    harness.run();
    assert_eq!(issue_spot(&harness, "t-2"), moved);
}

#[test]
fn 表だけを開いても_課題の点の切れた印と結べない物と額の注を出す() {
    let mut json = four_keys();
    json["truncated"] = json!(true);
    let mut harness = issues_shown(json);
    open_sheet(&mut harness);
    // 表の tab を、上の tab の箱の帯（空間の tab の右）へ引いて、その箱の tab にする（図はどれも見えない）。
    let to = harness.get_by_label(SPACE_TAB).rect().right_center() + vec2(60.0, 0.0);
    drag_tab(&mut harness, TABLE_TAB, to);
    assert_eq!(harness.state().status().panes, "table");
    assert!(shown(&harness, "図が見えていない"));
    assert!(shown(&harness, ISSUES_CUT));
    assert!(shown(
        &harness,
        "結べなかった物: 額 $0.00（Key の無い席）・$0.00（変更の無い課題）・変更 1（額の無い課題）・1（Key の無い変更）"
    ));
    assert!(shown(
        &harness,
        "額は、額の内訳の有る行（castlist 2.3.0 から）だけ"
    ));
    // 割り当ての部品は出さない。
    assert!(!combo(&harness, "X 軸"));
}
