//! 英語の画面の試験。上の帯の切り替え・数え上げの複数形・名の無い印・英語の字のはみ出し。
//!
//! はみ出しは、部品の枠（egui_kittest の `rect()`。部品が取った場所）で見る。試験の font は egui の既定の物で、英字は
//! 本番と同じ font なので、英語の字の幅は本番と同じに量れる（日本語の字は試験の font に無いので、日本語の幅は量れない）。
//! 枠は、字が部品の外へ伸びる「はみ出し」は捉えるが、枠の中で「…」に詰められる切れと、Painter で描く字（空間の軸の端の名・
//! 「原点」・目盛り）は捉えない。前の物は、決まった字（絞りの欄の薄字）の幅を量って欄の幅と比べ、後の物は、結果の写しで
//! 目で見る。
#![cfg(not(target_arch = "wasm32"))]

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value, json};

use hexascope_app::{App, Lang, Start, i18n};
use hexascope_core::Answer;

/// 2026-11-28T12:34:56.789Z（UNIX の時刻。ミリ秒）。
const NOW: i64 = 1_795_869_296_789;

/// 左の盤と右の盤の幅（`app.rs`・`space.rs` の `exact_size`）。
const SIDE: f32 = 236.0;
/// 上の帯の高さ。
const TOP: f32 = 40.0;

/// 行が 5 つ（点は 4 つ）の答え。2 つ目の席は、役割と課題の無い席（名の無い印「（無し）」）。
fn sample() -> Value {
    json!({
        "asOf": "2026-11-28T12:34:56.789Z", "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z",
        "truncated": false, "truncatedBy": null, "windows": 1, "castlistCalls": 1,
        "actors": ["se.1", "other.1"],
        "models": ["claude-opus-5-5", "claude-haiku-5"],
        "roles": ["software-engineer", "（無し）"],
        "keys": ["t-1", "（無し）"],
        "agents": ["main", "Explore"], "unpricedModels": [], "mispricedModels": [],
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
            "cacheWriteTokens": [4000, 0, 100, 9000, 0], "cacheReadCostMicroUsd": [0, 0, 0, 0, 0], "cacheWriteCostMicroUsd": [0, 0, 0, 0, 0], "outputCostMicroUsd": [0, 0, 0, 0, 0], "inputCostMicroUsd": [0, 0, 0, 0, 0],
            "turns": [3, 1, 2, 6, 2],
            "maxContext": [61_000, 62_000, 9000, 120_000, 80_000],
        },
    })
}

/// 行が 1 つ（点も 1 つ）の答え。
fn single() -> Value {
    let mut json = sample();
    for (_, column) in json["rows"].as_object_mut().unwrap() {
        let first = column[0].clone();
        *column = json!([first]);
    }
    json
}

fn answer(json: Value) -> Answer {
    serde_json::from_value(json).unwrap()
}

/// `app` に答えを渡して、`width` × 800 の枠に載せる。
fn shown_with(mut app: App, json: Value, width: f32) -> Harness<'static, App> {
    assert!(app.poll(NOW).is_some());
    app.loaded(answer(json));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(width, 800.0))
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut App| app.ui(ui), app);
    harness.run();
    harness
}

fn english(hash: &str, json: Value, width: f32) -> Harness<'static, App> {
    shown_with(
        App::starting(Start::parse(hash)).with_lang(Lang::En),
        json,
        width,
    )
}

/// その字の部品が在るか（名か値）。
fn has(harness: &Harness<'_, App>, text: &str) -> bool {
    harness.query_by_label(text).is_some()
        || harness.query_all_by_label_contains(text).next().is_some()
}

/// 部品の木の、どれかの名か値に `text` を含むか。
fn anywhere(harness: &Harness<'_, App>, text: &str) -> bool {
    harness
        .query_all_by(|node| {
            node.label().is_some_and(|l| l.contains(text))
                || node.value().is_some_and(|v| v.contains(text))
        })
        .next()
        .is_some()
}

#[test]
fn 上の帯の切り替えで_英語と日本語を行き来し_割り当てと選びは保つ() {
    let mut harness = shown_with(App::starting(Start::parse("#color=role")), sample(), 1280.0);
    assert_eq!(harness.state().lang(), Lang::Ja);
    assert!(has(&harness, "読み直す"));
    assert_eq!(harness.state().status().lang, "ja");

    harness.get_by_label("English").click();
    harness.run();
    assert_eq!(harness.state().lang(), Lang::En);
    assert_eq!(harness.state().status().lang, "en");
    for text in [
        "Reload",
        "Scatter (2D)",
        "Space (3D)",
        "Fields",
        "Same scale",
        "▲ Show table",
    ] {
        assert!(has(&harness, text), "「{text}」が在る");
    }
    assert!(!has(&harness, "読み直す"));
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, "X axis")
            .is_some()
    );
    // 割り当ては替わらない（色 = 役割のまま）。
    assert_eq!(harness.state().status().color, "role");

    harness.get_by_label("日本語").click();
    harness.run();
    assert_eq!(harness.state().lang(), Lang::Ja);
    assert!(has(&harness, "読み直す"));
    assert_eq!(harness.state().status().color, "role");
}

#[test]
fn 英語の数え上げは_1_と_2_で字が替わる() {
    let one = english("", single(), 1280.0);
    assert!(anywhere(&one, "· 1 row · 1 pt"), "1 行 1 点");
    assert!(has(&one, "1 pt"));
    let many = english("", sample(), 1280.0);
    assert!(anywhere(&many, "· 5 rows · 4 pts"), "5 行 4 点");
    assert!(has(&many, "4 pts"));
}

#[test]
fn 英語の画面に_名の無い印の日本語が残らない() {
    // 色 = 役割の凡例・空間のカテゴリの軸（Painter の字は部品の木に載らないので、凡例と選んだ点の盤で見る）。
    let harness = english("#color=role", sample(), 1280.0);
    assert!(has(&harness, "(none)"), "凡例に (none)");
    assert!(!anywhere(&harness, "（無し）"));
    let harness = english("#view=space&color=key", sample(), 1280.0);
    assert!(has(&harness, "(none)"));
    assert!(!anywhere(&harness, "（無し）"));
}

/// 英語の画面で、左の盤（と空間の右の盤）・上の帯の部品が、決めた所からはみ出さない。
fn fits(harness: &Harness<'_, App>, width: f32, right_panel: bool, what: &str) {
    let central_right = if right_panel { width - SIDE } else { width };
    let mut top: Vec<(String, egui::Rect)> = Vec::new();
    for node in harness.query_all_by(|node| {
        matches!(
            node.role(),
            Role::Label | Role::Button | Role::CheckBox | Role::ComboBox | Role::TextInput
        )
    }) {
        let rect = node.rect();
        let name = node
            .accesskit_node()
            .label()
            .or_else(|| node.accesskit_node().value())
            .unwrap_or_default();
        if rect.max.y <= TOP + 0.5 {
            top.push((name, rect));
            continue;
        }
        // 窓の外へはみ出さない。
        assert!(
            rect.max.x <= width + 0.5,
            "{what}: 「{name}」が窓の右の端を越える（{rect:?}）"
        );
        if rect.min.x < SIDE {
            assert!(
                rect.max.x <= SIDE + 0.5,
                "{what}: 左の盤の「{name}」が盤の幅を越える（{rect:?}）"
            );
        } else if rect.min.x < central_right {
            assert!(
                rect.max.x <= central_right + 0.5,
                "{what}: 中央の「{name}」が右の盤に掛かる（{rect:?}）"
            );
        }
    }
    // 上の帯: 高さに収まり、部品どうしが重ならない。
    for (i, (a, ra)) in top.iter().enumerate() {
        assert!(ra.max.x <= width + 0.5, "{what}: 上の帯の「{a}」が窓の外");
        for (b, rb) in &top[i + 1..] {
            assert!(
                !ra.shrink(0.5).intersects(rb.shrink(0.5)),
                "{what}: 上の帯の「{a}」と「{b}」が重なる"
            );
        }
    }
}

#[test]
fn 英語の字は_左の盤と上の帯からはみ出さない() {
    for width in [1280.0, 900.0] {
        let harness = english("", sample(), width);
        fits(&harness, width, false, &format!("散布図・{width}"));
        let harness = english("#view=space", sample(), width);
        fits(&harness, width, true, &format!("空間・{width}"));
        // 名の長い欄（左の盤の選びの字と、凡例の題）。
        let harness = english(
            "#color=cacheWriteTokens&size=costPerResponse&x=maxContext&y=cacheReadTokens",
            sample(),
            width,
        );
        fits(&harness, width, false, &format!("名の長い欄・{width}"));
    }
}

#[test]
fn 上の帯は_狭い窓でも重ならず_入らない時刻と数を落とす() {
    // 言語の切り替えを足した分、狭い窓では読めた時刻と数が「読み直す」に重なりうる。入りきる字だけを出す。
    // 量れるのは英語だけ（日本語の字は試験の font に無く、代わりの印の幅になる）。日本語の上の帯は写しで見る。
    for width in [1280.0, 900.0, 800.0, 700.0] {
        let harness = english("", sample(), width);
        fits(&harness, width, false, &format!("英語・{width}"));
    }
    // 広い窓では時刻まで、狭い窓では数だけ。
    let wide = english("", sample(), 1280.0);
    assert!(anywhere(
        &wide,
        "Read 2026-11-28 12:34 UTC · 5 rows · 4 pts"
    ));
    let narrow = english("", sample(), 800.0);
    assert!(!anywhere(&narrow, "Read 2026-11-28"));
    assert!(anywhere(&narrow, "5 rows · 4 pts"));
}

#[test]
fn 空間の上の行の軸の名は_既定の窓で枚に収まる() {
    // 既定の窓（1280）で、名の長い欄を 3 本選んでも、軸の名（部品）は中央の枚に収まる（操作の字は入らなければ出さない）。
    let harness = english(
        "#view=space&x=costPerResponse&y=cacheWriteTokens&z=maxContext",
        sample(),
        1280.0,
    );
    fits(&harness, 1280.0, true, "空間・名の長い欄・1280");
}

#[test]
fn 絞りの欄の薄字は_欄の幅に収まる() {
    // 薄字は枠の中で「…」に詰められるので、枠では捉えられない。字の幅を量って、欄の幅と比べる。
    // 空間は右の盤が在るので、欄がいちばん狭い。
    for (hash, width) in [("", 1280.0), ("", 900.0), ("#view=space", 900.0)] {
        let harness = english(hash, sample(), width);
        let field = harness
            .get_by_role_and_label(Role::TextInput, "Filter")
            .rect();
        // 量るのは en.ftl の今の字（試験に字を直に書くと、file の字を長くしても古い字を量り続ける）。
        i18n::set(Lang::En);
        let text = i18n::t("table-filter-hint");
        let font = egui::TextStyle::Body.resolve(&harness.ctx.global_style());
        let hint = harness.ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(text.clone(), font, egui::Color32::WHITE)
                .size()
                .x
        });
        // 欄の枠の内の余白（左右。egui の字の欄の既定を見込む）の分を引いた幅に、薄字が 1 行で収まる。
        const MARGIN: f32 = 8.0;
        assert!(
            hint <= field.width() - MARGIN,
            "{hash}・{width}: 薄字「{text}」の幅 {hint} が欄の内の幅 {} を越える",
            field.width() - MARGIN
        );
    }
}
