//! 表の枚: 点（まとめた行）の一覧。1 行 = 時の窓の内で、絞りに合う点 1 つ。欄は 18（[`Dim::ALL`] の順）。
//!
//! - 初めの並びは金額の大きい順。欄の名を押すと、その欄で並べ替える（もう 1 度押すと向きが替わる。▲ は小さい順、▼ は大きい順）。
//! - 行を押すと、その点を選ぶ（空間と右の盤と同じ選び）。図で点を選ぶと、表はその行まで巻いて、行を明るくする。
//! - 上に、「しまう」の button と、絞りの字の欄（[`hexascope_core::View::matcher`]）と、点の数。表をしまっている間は、同じ 1 行を
//!   中央の下のしまった帯に出す（button は「表を出す」。[`filter_row`]）。
//!
//! 4.9 万点でも重くしない: 並べ替えは、答えか並べる欄が替わった時だけ（全部の点を並べて持つ）。窓か絞りが替わった時は、その
//! 並びから行を拾い直すだけ。描くのは見えている行だけ（egui_table）。
use egui::{Align, Color32, FontId, RichText, Sense};
use egui_table::{CellInfo, Column, HeaderCellInfo, HeaderRow, Table, TableDelegate};
use hexascope_core::{Dim, View, Window};

use crate::i18n::{self, t, t_args};
use crate::state::Chosen;
use crate::theme::{ACCENT, FG, MUTE};

/// 絞りの字の欄の名。
pub(crate) fn filter_label() -> String {
    t("table-filter")
}

/// 絞りの字の欄に、何も書いていない時の字。
pub(crate) fn filter_hint() -> String {
    t("table-filter-hint")
}

/// 表をしまう button（表の枚の頭）の字。表は下に在るので、しまうは ▼。
pub(crate) fn shut() -> String {
    t("table-shut")
}

/// 表を出す button（しまった帯）の字。表は下に在るので、出すは ▲。
pub(crate) fn open() -> String {
    t("table-open")
}

/// しまった帯の高さ（画面の点の単位）。
pub(crate) const BAR_HEIGHT: f32 = 32.0;

/// [`filter_row`] で押した物。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pressed {
    /// 頭の button を押した。
    pub(crate) pressed: bool,
    /// 絞りの字を替えた。
    pub(crate) edited: bool,
}

/// 絞りの 1 行: 頭に `button` の字の button、絞りの字の欄、終わりに点の数（`count`）。表の枚の頭と、しまった帯が使う（2 つは
/// 同時には出ない）。
pub(crate) fn filter_row(
    ui: &mut egui::Ui,
    button: &str,
    filter: &mut String,
    count: usize,
) -> Pressed {
    ui.horizontal(|ui| {
        let pressed = ui.button(button).clicked();
        let label = ui.label(RichText::new(filter_label()).strong());
        let edited = ui
            .with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(t_args("table-count", &[("count", count.into())]))
                        .color(MUTE)
                        .size(11.5),
                );
                ui.add(
                    egui::TextEdit::singleline(filter)
                        .hint_text(filter_hint())
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label.id)
                .changed()
            })
            .inner;
        Pressed { pressed, edited }
    })
    .inner
}

/// 行の高さ（画面の点の単位）。
pub(crate) const ROW_HEIGHT: f32 = 20.0;

/// 並べる欄と向き。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sort {
    pub(crate) dim: Dim,
    /// 大きい順（▼）か。
    pub(crate) descending: bool,
}

impl Default for Sort {
    /// 金額の大きい順。
    fn default() -> Self {
        Self {
            dim: Dim::Cost,
            descending: true,
        }
    }
}

/// 行を拾い直す鍵（答え・窓・絞り・並び）。これが前と同じなら、行は替わらない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    generation: u64,
    window: Option<Window>,
    filtered: u64,
    sort: Sort,
}

/// 表の状態。
#[derive(Debug, Default)]
pub(crate) struct Sheet {
    pub(crate) sort: Sort,
    /// 全部の点を、今の並びで並べた番号（答えか並びが替わった時だけ作り直す）。
    order: Vec<usize>,
    /// `order` を作った時の（答えの数, 並び）。
    ordered: Option<(u64, Sort)>,
    /// 表の行（点の番号）。
    pub(crate) rows: Vec<usize>,
    /// `rows` を拾った時の鍵。
    listed: Option<Key>,
    /// 前の枚で選んでいた点の鍵（替われば、その行まで巻く。点の番号でなく鍵で見るので、読み直しで番号がずれても巻かない）。
    seen: Option<Chosen>,
    /// 選んだ行まで巻いた数（試験が見る）。
    pub(crate) scrolls: u64,
}

impl Sheet {
    /// 行を、要る時だけ作り直す。`generation` は答えの数、`filtered` は絞りの版、`matched` は点ごとに絞りに合うか。
    pub(crate) fn refresh(
        &mut self,
        view: &View,
        generation: u64,
        window: Option<Window>,
        filtered: u64,
        matched: &[bool],
    ) {
        let key = Key {
            generation,
            window,
            filtered,
            sort: self.sort,
        };
        if self.listed == Some(key) {
            return;
        }
        if self.ordered != Some((generation, self.sort)) {
            self.order = sorted(view, self.sort);
            self.ordered = Some((generation, self.sort));
        }
        let points = view.points();
        self.rows = self
            .order
            .iter()
            .copied()
            .filter(|i| {
                matched.get(*i).copied().unwrap_or(false)
                    && window.is_none_or(|w| w.contains(points[*i].t_ms))
            })
            .collect();
        self.listed = Some(key);
    }

    /// 欄の名を押した: その欄で並べる（同じ欄なら向きを替える。初めは、数と時刻は大きい順、名は名の順）。
    fn sort_by(&mut self, dim: Dim) {
        self.sort = if self.sort.dim == dim {
            Sort {
                dim,
                descending: !self.sort.descending,
            }
        } else {
            Sort {
                dim,
                descending: !is_name(dim),
            }
        };
    }

    /// 表の枚を描く: 上に絞りの 1 行（「しまう」・絞りの字の欄・点の数）、その下に表。返すのは、「しまう」を押したかと、絞りの
    /// 字を替えたか。`chosen` は選んだ点（行を押すと替える）。
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        view: &View,
        filter: &mut String,
        chosen: &mut Option<(Chosen, usize)>,
    ) -> Pressed {
        let shown = filter_row(ui, &shut(), filter, self.rows.len());
        let edited = shown.edited;
        let now = chosen.as_ref().map(|(_, i)| *i);
        let key = chosen.as_ref().map(|(key, _)| key);
        let mut table = Table::new()
            .id_salt("points")
            .num_rows(self.rows.len() as u64)
            .columns(
                Dim::ALL
                    .map(|dim| Column::new(if dim == Dim::Time { 128.0 } else { 108.0 }))
                    .to_vec(),
            )
            .headers([HeaderRow::new(22.0)]);
        // 選んだ点が替わったら（図で選んだ時。表の行を押した時は、もう `seen` にしてある）、その行まで巻く。
        if key != self.seen.as_ref() {
            self.seen = key.cloned();
            if let Some(row) = now.and_then(|i| self.rows.iter().position(|r| *r == i)) {
                table = table.scroll_to_row(row as u64, Some(Align::Center));
                self.scrolls += 1;
            }
        }
        let mut cells = Cells {
            view,
            rows: &self.rows,
            sort: self.sort,
            chosen: now,
            pressed_header: None,
            pressed_row: None,
        };
        table.show(ui, &mut cells);
        let (header, row) = (cells.pressed_header, cells.pressed_row);
        if let Some(dim) = header {
            self.sort_by(dim);
        }
        if let Some(i) = row
            && let Some(key) = Chosen::of(view, i)
        {
            // 押した行は指の下に在るので、巻かない。
            self.seen = Some(key.clone());
            *chosen = Some((key, i));
        }
        // 並びか選びか絞りが替わった: 表と図に効くのは次の枚なので、すぐ描き直す。
        if header.is_some() || row.is_some() || edited {
            ui.ctx().request_repaint();
        }
        shown
    }
}

/// 名の欄（カテゴリ）か。
fn is_name(dim: Dim) -> bool {
    matches!(
        dim,
        Dim::Model | Dim::Role | Dim::Key | Dim::Actor | Dim::Agent
    )
}

/// 全部の点を `sort` で並べた番号。数と時刻はその値、名は名の字で比べる。同じなら点の番号の順（並びが揺れない）。
fn sorted(view: &View, sort: Sort) -> Vec<usize> {
    let points = view.points();
    let mut order: Vec<usize> = (0..points.len()).collect();
    if is_name(sort.dim) {
        let names: Vec<String> = (0..points.len()).map(|i| view.text(sort.dim, i)).collect();
        order.sort_by(|a, b| {
            let o = names[*a].cmp(&names[*b]);
            if sort.descending { o.reverse() } else { o }.then(a.cmp(b))
        });
    } else if sort.dim == Dim::CostPerResponse {
        // 割った値（f64）で比べる。回の数が 0 の点（値が無い）は、いちばん小さい物とする。
        let per = |i: usize| {
            let p = &points[i];
            if p.turns > 0 {
                p.cost_micro_usd as f64 / p.turns as f64
            } else {
                f64::NEG_INFINITY
            }
        };
        order.sort_by(|a, b| {
            let o = per(*a).total_cmp(&per(*b));
            if sort.descending { o.reverse() } else { o }.then(a.cmp(b))
        });
    } else {
        let value = |i: usize| {
            let p = &points[i];
            match sort.dim {
                Dim::Time => p.t_ms,
                Dim::Cost => p.cost_micro_usd,
                Dim::InputTokens => p.input_tokens,
                Dim::OutputTokens => p.output_tokens,
                Dim::CacheReadTokens => p.cache_read_tokens,
                Dim::CacheWriteTokens => p.cache_write_tokens,
                Dim::CacheReadCost => p.cache_read_cost_micro_usd,
                Dim::CacheWriteCost => p.cache_write_cost_micro_usd,
                Dim::OutputCost => p.output_cost_micro_usd,
                Dim::InputCost => p.input_cost_micro_usd,
                Dim::Turns => p.turns,
                Dim::MaxContext => p.max_context,
                // 名の欄と 1 回あたりの金額は、上で並べた（欄を足した時に、腕の書き忘れを compile が止めるよう、名指して書く）。
                Dim::Model
                | Dim::Role
                | Dim::Key
                | Dim::Actor
                | Dim::Agent
                | Dim::CostPerResponse => 0,
            }
        };
        order.sort_by(|a, b| {
            let o = value(*a).cmp(&value(*b));
            if sort.descending { o.reverse() } else { o }.then(a.cmp(b))
        });
    }
    order
}

/// 升の字を Painter で描く（部品の木に載せない）。升の幅は字の幅だけ取る（egui_table が、初めの枚に欄の幅を字に合わせる）。
pub(crate) fn text_cell(ui: &mut egui::Ui, text: String, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text, FontId::proportional(12.0), color);
    ui.set_min_width(galley.size().x + 2.0 * CELL_MARGIN);
    let rect = ui.max_rect();
    let at = egui::pos2(
        rect.left() + CELL_MARGIN,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter().galley(at, galley, color);
}

/// 升の左右の余白。
const CELL_MARGIN: f32 = 6.0;

/// 表の升を描く物（egui_table の delegate）。
struct Cells<'a> {
    view: &'a View,
    rows: &'a [usize],
    sort: Sort,
    chosen: Option<usize>,
    pressed_header: Option<Dim>,
    pressed_row: Option<usize>,
}

impl TableDelegate for Cells<'_> {
    // 欄の名と升の字は Painter で描き、部品の木には、欄ごとの「並べる: 名」と、行ごとの点の鍵の字だけを載せる
    // （同じ字の升がいくつも在っても、部品を名で引けるように）。
    fn header_cell_ui(&mut self, ui: &mut egui::Ui, cell: &HeaderCellInfo) {
        let Some(dim) = Dim::ALL.get(cell.col_range.start).copied() else {
            return;
        };
        let rect = ui.max_rect();
        let response = ui.interact(rect, ui.scope_id().with("sort"), Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                t_args("table-sort", &[("dim", i18n::dim(dim).into())]),
            )
        });
        if response.clicked() {
            self.pressed_header = Some(dim);
        }
        let text = if self.sort.dim == dim {
            format!(
                "{} {}",
                i18n::dim(dim),
                if self.sort.descending { "▼" } else { "▲" }
            )
        } else {
            i18n::dim(dim)
        };
        let color = if response.hovered() { ACCENT } else { FG };
        text_cell(ui, text, color);
    }

    fn row_ui(&mut self, ui: &mut egui::Ui, row_nr: u64) {
        // egui_table は、固定の欄（ここでは無い）と巻く欄の区ごとに row_ui を呼ぶ。見える幅の無い区（固定の欄）では何もしない
        // （押しを受ける部品を、1 行に 1 つにする）。
        if ui.clip_rect().width() < 1.0 {
            return;
        }
        let Some(i) = usize::try_from(row_nr)
            .ok()
            .and_then(|r| self.rows.get(r).copied())
        else {
            return;
        };
        let rect = ui.max_rect();
        let chosen = self.chosen == Some(i);
        if chosen {
            ui.painter()
                .rect_filled(rect, 0.0, ACCENT.gamma_multiply(0.3));
        } else if row_nr % 2 == 1 {
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_white_alpha(6));
        }
        let response = ui.interact(rect, ui.scope_id().with("row"), Sense::click());
        let view = self.view;
        response.widget_info(|| {
            let key = Chosen::of(view, i)
                .map(|key| key.text())
                .unwrap_or_default();
            egui::WidgetInfo::selected(egui::Role::Button, true, chosen, key)
        });
        if response.clicked() {
            self.pressed_row = Some(i);
        }
    }

    fn cell_ui(&mut self, ui: &mut egui::Ui, cell: &CellInfo) {
        let (Some(i), Some(dim)) = (
            usize::try_from(cell.row_nr)
                .ok()
                .and_then(|r| self.rows.get(r).copied()),
            Dim::ALL.get(cell.col_nr).copied(),
        ) else {
            return;
        };
        text_cell(ui, i18n::field(self.view, dim, i), FG);
    }

    fn default_row_height(&self) -> f32 {
        ROW_HEIGHT
    }
}
