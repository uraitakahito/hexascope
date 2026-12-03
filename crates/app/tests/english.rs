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
use hexascope_core::Dim;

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
    fits_but(harness, width, right_panel, what, None);
}

/// [`fits`] と同じ。ただし、`skip`（横に送れる週の数の行）の高さの内に在る部品は見ない（行の内で切って描くので、
/// 部品の枠は窓の外まで伸びうる。行は別に見る）。
fn fits_but(
    harness: &Harness<'_, App>,
    width: f32,
    right_panel: bool,
    what: &str,
    skip: Option<egui::Rect>,
) {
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
        if skip.is_some_and(|row| rect.min.y >= row.min.y - 0.5 && rect.max.y <= row.max.y + 0.5) {
            continue;
        }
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
    // 上の帯: 窓に収まり、部品どうしが重ならない。
    for (a, ra) in &top {
        assert!(ra.max.x <= width + 0.5, "{what}: 上の帯の「{a}」が窓の外");
    }
    apart(&top, &format!("{what}・上の帯"));
}

/// 上の帯の部品（名か値と、枠）。
fn top_items(harness: &Harness<'_, App>) -> Vec<(String, egui::Rect)> {
    harness
        .query_all_by(|node| {
            matches!(
                node.role(),
                Role::Label | Role::Button | Role::CheckBox | Role::ComboBox | Role::TextInput
            )
        })
        .map(|node| {
            let name = node
                .accesskit_node()
                .label()
                .or_else(|| node.accesskit_node().value())
                .unwrap_or_default();
            (name, node.rect())
        })
        .filter(|(_, rect)| rect.max.y <= TOP + 0.5)
        .collect()
}

/// 部品どうしが重ならない（`what` は所の名。上の帯なら「上の帯」を含める）。
fn apart(top: &[(String, egui::Rect)], what: &str) {
    for (i, (a, ra)) in top.iter().enumerate() {
        for (b, rb) in &top[i + 1..] {
            assert!(
                !ra.shrink(0.5).intersects(rb.shrink(0.5)),
                "{what}: 「{a}」と「{b}」が重なる"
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
    for width in [1280.0, 900.0, 800.0, 700.0, 680.0, 640.0] {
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
fn 狭い窓では_言語の切り替えを今の言語でない名だけにし_名を落とし_それも入らなければ左の部品の後ろに並べる()
 {
    // 上の帯の「日本語」「English」の部品の名（左から）。
    let names = |harness: &Harness<'_, App>| -> Vec<String> {
        let mut items: Vec<_> = top_items(harness)
            .into_iter()
            .filter(|(name, _)| name == "日本語" || name == "English")
            .collect();
        items.sort_by(|a, b| a.1.min.x.total_cmp(&b.1.min.x));
        items.into_iter().map(|(name, _)| name).collect()
    };
    let named =
        |harness: &Harness<'_, App>| top_items(harness).iter().any(|(n, _)| n == "hexascope");
    let at = |harness: &Harness<'_, App>, name: &str| {
        top_items(harness)
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap()
            .1
    };
    // 右の端に寄せた「日本語」が、窓の右の端の近くで、「Reload」の右に在り、どの部品にも重ならない。
    let at_right = |harness: &Harness<'_, App>, width: f32| {
        let japanese = at(harness, "日本語");
        assert!(
            (japanese.max.x - width).abs() < 20.0,
            "{width}: 右の端に寄せる（{japanese:?}）"
        );
        assert!(japanese.min.x > at(harness, "Reload").max.x);
        apart(&top_items(harness), &format!("英語・{width}・上の帯"));
    };
    // 広い窓: 名と、両方の言語の名。
    let wide = english("", sample(), 900.0);
    assert_eq!(names(&wide), ["日本語", "English"]);
    assert!(named(&wide));
    // 両方は入らない窓（英語の名から「Reload」までは 520 ほど。両方の言語の名は 660 ほどまで）: 今の言語でない
    // 「日本語」だけを右の端に。名は残す。
    let mut narrow = english("", sample(), 640.0);
    assert_eq!(names(&narrow), ["日本語"]);
    assert!(named(&narrow));
    at_right(&narrow, 640.0);
    // 押すと、その言語になる（日本語の上の帯の幅は試験の font で量れないので、そちらの形は写しで見る）。
    narrow.get_by_label("日本語").click();
    narrow.run();
    narrow.run();
    assert_eq!(narrow.state().status().lang, "ja");
    // 名を置くと「日本語」も入らない窓: 名を落とし、「日本語」を右の端に。
    let nameless = english("", sample(), 560.0);
    assert!(!named(&nameless));
    assert_eq!(names(&nameless), ["日本語"]);
    at_right(&nameless, 560.0);
    // それも入らない窓: 右に寄せず「Reload」の後ろに並べる（重ねない。窓の外へ出る分は切れる）。
    let tight = english("", sample(), 450.0);
    apart(&top_items(&tight), "英語・450・上の帯");
    let (japanese, reload) = (at(&tight, "日本語"), at(&tight, "Reload"));
    assert!(
        japanese.min.x > reload.max.x && japanese.min.x - reload.max.x < 40.0,
        "「Reload」のすぐ後ろ（{japanese:?}・{reload:?}）"
    );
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
fn 空間の上の行が枚より長くても_折り返し_箱を描く枠は中央の枚に収まる() {
    // 900 の窓の空間（中央の枚は 430 ほど）で、名の長い欄を 3 本選ぶと、上の行の軸の名は 1 行に入らない。1 行に並べると、
    // egui が枚の枠を右へ広げ、箱と軸の端の名が右の盤の下へ写って切れた（t-fhn5）。
    let width = 900.0;
    let harness = english(
        "#view=space&x=cacheReadTokens&y=cacheWriteTokens&z=costPerResponse",
        sample(),
        width,
    );
    fits(&harness, width, true, "空間・名の長い欄・900");
    let canvas = harness
        .query_all_by(|node| node.role() == Role::Canvas)
        .next()
        .expect("空間の枠")
        .rect();
    assert!(
        canvas.max.x <= width - SIDE + 0.5 && canvas.min.x >= SIDE - 0.5,
        "空間の枠 {canvas:?} が中央の枚の外へ出る"
    );
    // 上の行は折り返す（3 つ目の軸の名が、次の行へ渡る）。
    let bottoms: Vec<f32> = harness
        .query_all_by_label_contains("cell")
        .map(|node| node.rect().max.y)
        .collect();
    let (low, high) = (
        bottoms.iter().copied().fold(f32::INFINITY, f32::min),
        bottoms.iter().copied().fold(0.0, f32::max),
    );
    assert!(high > low + 5.0, "上の行が折り返していない（{bottoms:?}）");
    // 折り返した時は、操作の字を出さない（右から置くと 2 行目の名に重なる）。広い窓では出す。
    assert!(!anywhere(&harness, "Drag: rotate"));
    let wide = english("#view=space", sample(), 1280.0);
    assert!(anywhere(&wide, "Drag: rotate"));
    // 1 行に入るが、操作の字までは入らない窓では、操作の字を出さない（折り返す行では、行の残りを枚の右の端から量る。
    // `available_width` は行の幅を返すので、それで量ると、右から置いた操作の字が名に重なった）。
    let full = english(
        "#view=space&x=cacheReadTokens&y=cacheWriteTokens&z=cost&xscale=linear&yscale=linear",
        sample(),
        1280.0,
    );
    let row: Vec<(String, egui::Rect)> = full
        .query_all_by(|node| node.role() == Role::Label)
        .map(|node| {
            let name = node
                .accesskit_node()
                .label()
                .or_else(|| node.accesskit_node().value())
                .unwrap_or_default();
            (name, node.rect())
        })
        .filter(|(name, _)| name.contains("cell") || name.contains("Drag: rotate"))
        .collect();
    assert!(row.len() >= 3, "{row:?}");
    apart(&row, "空間の上の行・1280");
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

#[test]
fn 欄の一覧は_時刻と名_金額_量の_3_列に並べ_巻かない() {
    // 1 列に 18 の欄を並べると、ブラウザでは一覧の高さに収まらずに巻いた。3 列なら 6 行。
    let mut harness = english("", sample(), 1280.0);
    harness
        .get_by_role_and_label(Role::ComboBox, "X axis")
        .click();
    harness.run();
    harness.run();
    let combo = harness
        .get_by_role_and_label(Role::ComboBox, "X axis")
        .rect();
    let items: Vec<(String, egui::Rect)> = harness
        .query_all_by(|node| node.role() == Role::Button)
        .map(|node| {
            let name = node
                .accesskit_node()
                .label()
                .or_else(|| node.accesskit_node().value())
                .unwrap_or_default();
            (name, node.rect())
        })
        .filter(|(_, rect)| rect.min.y > combo.max.y)
        .filter(|(name, _)| {
            i18n::set(Lang::En);
            Dim::ALL.iter().any(|d| i18n::dim(*d) == *name)
        })
        .collect();
    assert_eq!(items.len(), Dim::ALL.len(), "{items:?}");
    let column = |name: &str| {
        let x = items.iter().find(|(n, _)| n == name).unwrap().1.min.x;
        let mut xs: Vec<f32> = items.iter().map(|(_, r)| r.min.x).collect();
        xs.sort_by(f32::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < 1.0);
        xs.iter().position(|c| (c - x).abs() < 1.0).unwrap()
    };
    assert_eq!(
        (
            column("Time"),
            column("Agent type"),
            column("Cost (USD)"),
            column("Input cost (USD)")
        ),
        (0, 0, 1, 1)
    );
    assert_eq!((column("Input tokens"), column("Context length")), (2, 2));
    // いちばん下の欄も、一覧の初めの欄から 6 行のうち（巻かずに見える）。
    let top = items.iter().map(|(_, r)| r.min.y).fold(f32::MAX, f32::min);
    let bottom = items.iter().map(|(_, r)| r.max.y).fold(0.0, f32::max);
    let row = items[0].1.height();
    assert!(
        bottom - top < row * 6.0 + 5.0 * 6.0 + 1.0,
        "{top}〜{bottom}"
    );
    apart(&items, "欄の一覧");
}

#[test]
fn 右の盤の名と値は_盤の幅に収まる() {
    // 長い名（Cache write cost (USD)）と長い値（software-engineer）が並ぶと、2 列が盤の幅を越えて窓の端で切れた。
    let width = 1280.0;
    // 試験の font は本番より字が狭いので、長い値は見本より長い役割の名で作る。
    let mut json = sample();
    json["roles"][0] = json!("software-engineer-on-a-long-task");
    let mut harness = english("#view=space", json, width);
    let at = harness.state().spot(0).expect("点 0 が空間に写る");
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
    assert!(!harness.state().status().selected.is_empty(), "点を選んだ");
    let panel: Vec<(String, egui::Rect)> = harness
        .query_all_by(|node| node.role() == Role::Label)
        .map(|node| {
            let name = node
                .accesskit_node()
                .label()
                .or_else(|| node.accesskit_node().value())
                .unwrap_or_default();
            (name, node.rect())
        })
        .filter(|(_, rect)| rect.min.x >= width - SIDE && rect.min.y > TOP)
        .collect();
    assert!(panel.iter().any(|(n, _)| n == "Cache write cost (USD)"));
    assert!(
        panel
            .iter()
            .any(|(n, _)| n == "software-engineer-on-a-long-task")
    );
    for (name, rect) in &panel {
        assert!(
            rect.max.x <= width - 4.0,
            "右の盤の「{name}」が盤の端を越える（{rect:?}）"
        );
    }
    apart(&panel, "右の盤");
}

#[test]
fn 英語の画面の右の盤の_docs_の要約と_link_は_盤の幅に収まる() {
    let width = 1280.0;
    let entries: Vec<Value> = ["main", "Explore"]
        .map(|name| {
            json!({
                "name": name,
                "url": format!("https://docs.example/roster/agents/#{name}"),
                "summary": "A summary long enough to wrap inside the narrow right panel of the space view"
            })
        })
        .into();
    let raw = serde_json::from_value(json!({
        "version": 1,
        "page": "https://docs.example/roster/agents/",
        "agents": entries,
    }))
    .unwrap();
    let docs = hexascope_core::AgentDocs::from_raw("https://docs.example/roster/agents.json", raw)
        .unwrap();
    let mut harness = english("#view=space", sample(), width);
    harness
        .state_mut()
        .docs_loaded(hexascope_app::Docs::Ready(docs));
    let at = harness.state().spot(0).expect("点 0 が空間に写る");
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
    assert!(!harness.state().status().selected.is_empty(), "点を選んだ");
    let link = harness.get_by_label("Read in the docs (Japanese) ↗");
    assert_eq!(link.accesskit_node().role(), Role::Link);
    for node in [
        link,
        harness.get_by_label(
            "A summary long enough to wrap inside the narrow right panel of the space view",
        ),
    ] {
        let rect = node.rect();
        assert!(
            rect.min.x >= width - SIDE && rect.max.x <= width - 4.0,
            "右の盤の「{:?}」が盤の内に無い（{rect:?}）",
            node.accesskit_node().label()
        );
    }
}

/// 英語の画面で、four-keys を読めて課題の点を出した画面（`width` × 800）。
fn english_issues(width: f32) -> Harness<'static, App> {
    let mut harness = english("", sample(), width);
    let app = harness.state_mut();
    app.configured(Some(hexascope_app::Config {
        agent_docs: None,
        four_keys: true,
        callboard_link: Some("http://127.0.0.1:8803".to_owned()),
    }));
    assert!(app.four_keys_request().is_some());
    let answer = serde_json::from_value(json!({
        "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z", "asOf": "2026-11-28T12:35:00Z",
        "truncated": true,
        "changes": [
            {"repo": "uraitakahito/a-long-repository-name", "number": 1234, "issueKey": "t-1",
             "leadTimeHours": 2.0, "mergedAt": "2026-11-27T09:00:00Z", "deployedAt": "2026-11-27T11:00:00Z"},
            {"repo": "uraitakahito/another-long-repository", "number": 5678, "issueKey": "t-1",
             "leadTimeHours": null, "mergedAt": "2026-11-27T10:00:00Z", "deployedAt": null},
            {"repo": "o/c", "number": 6, "issueKey": null, "leadTimeHours": 1.0,
             "mergedAt": "2026-11-28T10:30:00Z", "deployedAt": "2026-11-28T11:30:00Z"},
        ],
        "weeks": [],
    }))
    .unwrap();
    app.four_keys_loaded(Ok(answer));
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Tasks").click();
    harness.run();
    assert_eq!(harness.state().status().kind, "issues");
    harness
}

#[test]
fn 英語の課題の点の字は_左の盤と上の帯からはみ出さない() {
    for width in [1280.0, 900.0] {
        let harness = english_issues(width);
        assert!(has(&harness, "Points"));
        assert!(has(&harness, "X: Median lead time (h)"));
        assert!(has(&harness, "Y: Cost (USD)"));
        assert!(has(
            &harness,
            "Cost counts only rows with a cost breakdown (castlist 2.3.0 and later)"
        ));
        assert!(has(&harness, "Too many changes: the answer was cut"));
        fits(&harness, width, false, &format!("課題の点・{width}"));
    }
}

#[test]
fn 英語の課題の右の盤の字と_callboard_への_link_は_盤の幅に収まる() {
    let width = 1280.0;
    let mut harness = english_issues(width);
    let at = harness
        .state()
        .issue_spot("t-1")
        .expect("t-1 が散布図に写る");
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
    assert_eq!(harness.state().status().issue, "t-1");
    let link = harness.get_by_label("Open the task thread in callboard ↗");
    assert_eq!(link.accesskit_node().role(), Role::Link);
    assert!(has(&harness, "not deployed yet"));
    let panel: Vec<(String, egui::Rect)> = harness
        .query_all_by(|node| matches!(node.role(), Role::Label | Role::Link))
        .map(|node| {
            let name = node
                .accesskit_node()
                .label()
                .or_else(|| node.accesskit_node().value())
                .unwrap_or_default();
            (name, node.rect())
        })
        .filter(|(_, rect)| rect.min.x >= width - SIDE && rect.min.y > TOP)
        .collect();
    assert!(
        panel
            .iter()
            .any(|(n, _)| n.contains("a-long-repository-name"))
    );
    for (name, rect) in &panel {
        assert!(
            rect.max.x <= width - 4.0,
            "右の盤の「{name}」が盤の端を越える（{rect:?}）"
        );
    }
    fits(&harness, width, true, "課題の右の盤");
}

/// 英語の画面で、four-keys の 14 週の数を読んだ画面（`width` × 800。点は使用量のまま）。W47 の o/a は、デプロイ 3
/// （記した物 1）・推し量りの障害 1。行の答えも、four-keys の答えと同じ 90 日の期間（期間が違えば週の行を出さない）。
fn english_weeks(width: f32) -> Harness<'static, App> {
    let mut rows = sample();
    rows["from"] = json!("2026-08-30T12:34:56Z");
    let mut harness = english("#days=90", rows, width);
    let app = harness.state_mut();
    app.configured(Some(hexascope_app::Config {
        agent_docs: None,
        four_keys: true,
        callboard_link: None,
    }));
    assert!(app.four_keys_request().is_some());
    let weeks: Vec<Value> = (35..=48)
        .map(|n| {
            json!({
                "repo": "uraitakahito/a-long-repository-name", "week": format!("2026-W{n}"),
                "monday": format!("2026-{}", ["08-24", "08-31", "09-07", "09-14", "09-21", "09-28", "10-05",
                    "10-12", "10-19", "10-26", "11-02", "11-09", "11-16", "11-23"][n - 35]),
                "deployments": 3, "failedDeployments": 1, "inferredFailedDeployments": 1,
                "recordedDeployments": 1, "recordedFailedDeployments": 0,
            })
        })
        .collect();
    let answer = serde_json::from_value(json!({
        "from": "2026-08-30T12:34:56Z", "to": "2026-11-28T12:34:56Z", "asOf": "2026-11-28T12:35:00Z",
        "truncated": false, "changes": [], "weeks": weeks,
    }))
    .unwrap();
    app.four_keys_loaded(Ok(answer));
    harness.run();
    harness
}

#[test]
fn 英語の週の数の行は_1_行で窓に収まり_いちばん新しい週が見え_左の盤の記した物だけもはみ出さない() {
    for width in [1280.0, 900.0] {
        let harness = english_weeks(width);
        assert_eq!(harness.state().status().weeks, 14);
        let row = harness.state().weeks_row().expect("週の数の行");
        assert!(
            row.min.x >= SIDE - 0.5 && row.max.x <= width + 0.5,
            "{width}: {row:?}"
        );
        assert!(row.max.y <= 800.5, "{width}: {row:?}");
        let newest = "W48 (partial) deploys 3 (inferred 2) · change failure rate 33% (inferred 1) · lead time —";
        let rect = harness.get_by_label(newest).rect();
        assert!(
            rect.min.x >= row.min.x - 0.5 && rect.max.x <= row.max.x + 0.5,
            "{width}: いちばん新しい週が行の内に見える（{rect:?}・{row:?}）"
        );
        // どの週の字も 1 行（折り返さず、行の高さの内）。
        for node in harness.query_all_by_label_contains("deploys") {
            let r = node.rect();
            assert!(
                r.min.y >= row.min.y - 0.5 && r.max.y <= row.max.y + 0.5,
                "{width}: 週の字が行の高さを越える（{r:?}・{row:?}）"
            );
        }
        assert!(has(&harness, "Recorded only"));
        fits_but(
            &harness,
            width,
            false,
            &format!("週の数の行・{width}"),
            Some(row),
        );
    }
}
