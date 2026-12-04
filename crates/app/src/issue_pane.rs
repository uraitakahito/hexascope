//! 課題の点（点の種類「課題」）の画面: 左の盤の欄の選びと注・散布図・表・右の盤（選んだ課題の中身・変更の一覧・callboard の
//! 課題の筋への link）。
//!
//! 点は `/api/rows` と `/api/four-keys` の 2 つの答えから組んだ物（[`hexascope_core::issues()`]）。選びの鍵は課題の Key で、
//! 使用量の点の選び（[`crate::state::Chosen`]）とは別に持つ。時の窓と絞りは掛けない（窓で絞るのは、読む from・to）。
//! 空間には出さない（空間の枚には、その訳の字）。
use egui::{Align, FontId, Pos2, RichText, Sense, Stroke, vec2};
use egui_table::{CellInfo, Column, HeaderCellInfo, HeaderRow, Table, TableDelegate};
use hexascope_core::{Axis, Dim, Issue, Issues, RADIUS_MIN, Spacing, View, human, radius};

use crate::app::{bubble, mute, text_width};
use crate::i18n::{t, t_args};
use crate::state::{IssueField, IssueSlots, task_link};
use crate::table::{ROW_HEIGHT, text_cell};
use crate::theme::{ACCENT, FG, MUTE, NOTICE_FG};

/// 右の盤の名と値の 2 列の間。
const GAP: f32 = 10.0;

/// 課題の点の画面の状態（選んだ課題と、最後に描いた散布図）。
#[derive(Debug, Default)]
pub(crate) struct IssuePane {
    /// 選んだ課題の Key（使用量の点の選びとは別）。読み直しで、その Key の課題が無くなれば外す。
    pub(crate) chosen: Option<String>,
    /// この枚に描いた散布図の、点ごとの画面の上の位置（写らない点は無い。描いていなければ空）。
    spots: Vec<Option<Pos2>>,
    /// 表で前の枚に選んでいた Key（替われば、その行まで巻く）。
    seen: Option<String>,
}

impl IssuePane {
    /// 新しい課題の点。選んだ Key の課題が無くなれば、選びを外す。
    pub(crate) fn answered(&mut self, issues: &Issues) {
        if let Some(key) = &self.chosen
            && find(issues, key).is_none()
        {
            self.chosen = None;
        }
        self.spots.clear();
    }

    /// 最後に描いた散布図の、課題 `key` の点の位置。
    pub(crate) fn spot(&self, issues: &Issues, key: &str) -> Option<Pos2> {
        self.spots.get(find(issues, key)?).copied().flatten()
    }

    /// 散布図の点の位置を捨てる（枚の初めに。この枚に散布図を描けば、描いた時に持ち直す）。
    pub(crate) fn unseen(&mut self) {
        self.spots.clear();
    }

    /// 最後に描いた散布図に写った点のうち、Key の順で初めの点の位置（写った点が無ければ無い）。
    pub(crate) fn first_spot(&self) -> Option<Pos2> {
        self.spots.iter().flatten().next().copied()
    }
}

/// 課題 `key` の点の番号。
pub(crate) fn find(issues: &Issues, key: &str) -> Option<usize> {
    issues.points.iter().position(|p| p.key == key)
}

/// 欄の名。
pub(crate) fn field_name(field: IssueField) -> String {
    match field {
        IssueField::Changes => t("issue-field-changes"),
        IssueField::LeadTime => t("issue-field-lead-time"),
        IssueField::Cost => t("issue-field-cost"),
        IssueField::Repos => t("issue-field-repos"),
    }
}

/// リードタイム（時間）の字（[`duration`]。無ければ `—`）。
pub(crate) fn hours(value: Option<f64>) -> String {
    value.map_or_else(|| "—".to_owned(), duration)
}

/// 長さ（時間）の字。丸めた後の値で単位を決める: 1 時間未満は分（「29 分」。0 分なら「1 分未満」）、48 時間未満は時間
/// （「1.5 時間」。小数 1 桁）、その先は日（「3.6 日」。小数 1 桁）。callboard の Four Keys の頁と同じ決まり（docs/src/ui.md）。
fn duration(hours: f64) -> String {
    // 丸めた分・時間の 10 分の 1・日の 10 分の 1（`as` は f64 の大きな値を飽和させる）。数は字で渡す（`1,234` の形にしない）。
    let round = |x: f64| x.max(0.0).round() as i64;
    let tenths = |n: i64| format!("{}.{}", n / 10, n % 10);
    let minutes = round(hours * 60.0);
    let hour_tenths = round(hours * 10.0);
    if minutes == 0 {
        t("duration-under-minute")
    } else if minutes < 60 {
        t_args("duration-minutes", &[("n", minutes.to_string().into())])
    } else if hour_tenths < 480 {
        t_args("duration-hours", &[("n", tenths(hour_tenths).into())])
    } else {
        t_args(
            "duration-days",
            &[("n", tenths(round(hours / 24.0 * 10.0)).into())],
        )
    }
}

/// 額（100 万分の 1 ドル）の字（`$1.54`）。
fn usd(micro: i64) -> String {
    format!("${:.2}", micro as f64 / 1_000_000.0)
}

/// 点の吹き出しの字（課題の Key と 4 つの欄）。
pub(crate) fn hover_text(issue: &Issue) -> String {
    t_args(
        "issue-hover",
        &[
            ("key", issue.key.clone().into()),
            ("changes", issue.changes.into()),
            ("repos", issue.repo_count().into()),
            ("lead", hours(issue.lead_time_hours).into()),
            ("cost", usd(issue.cost_micro_usd).into()),
        ],
    )
}

/// 左の盤: 課題の欄の割り当て（X 軸・Y 軸・大きさ）と、切れた印（four-keys の答えの変更が上限で切れた時。`truncated`）・
/// 図に出さない課題の数・結べなかった物・額の注。図の枚が見えていなければ（`slots` が無い）、割り当てと図に出さない
/// 課題の数だけを省く（切れた印と注は、表の数にも掛かる）。
pub(crate) fn side(
    ui: &mut egui::Ui,
    slots: Option<&mut IssueSlots>,
    issues: &Issues,
    truncated: bool,
) {
    let slots = slots.map(|slots| {
        field_slot(ui, "x", &t("slot-x"), &mut slots.x);
        field_slot(ui, "y", &t("slot-y"), &mut slots.y);
        field_slot(ui, "size", &t("slot-size"), &mut slots.size);
        *slots
    });
    ui.separator();
    if truncated {
        ui.label(RichText::new(t("issues-cut")).color(NOTICE_FG).size(11.5));
    }
    // 軸の欄の値が無い課題（リードタイムの無い課題）は、図に出さない。
    if let Some(slots) = slots {
        let hidden = issues
            .points
            .iter()
            .filter(|p| slots.x.coord(p).is_none() || slots.y.coord(p).is_none())
            .count();
        if hidden > 0 {
            ui.label(mute(&t_args("issues-no-lead", &[("count", hidden.into())])));
        }
    }
    let u = issues.unlinked;
    let (no_key, no_changes) = (
        usd(u.cost_without_key_micro_usd),
        usd(u.cost_without_changes_micro_usd),
    );
    ui.label(mute(&t_args(
        "issues-unlinked",
        &[
            ("cost-no-key", no_key.into()),
            ("cost-no-changes", no_changes.into()),
            ("changes-no-cost", u.changes_without_cost.into()),
            ("changes-no-key", u.changes_without_key.into()),
        ],
    )));
    ui.label(mute(&t("issues-cost-note")));
}

/// 課題の欄の選び 1 つ。
fn field_slot(ui: &mut egui::Ui, id: &str, name: &str, field: &mut IssueField) {
    let label = ui.label(RichText::new(name).strong().size(12.5));
    egui::ComboBox::from_id_salt(("issues", id))
        .width(200.0)
        .selected_text(field_name(*field))
        .show_ui(ui, |ui| {
            for choice in IssueField::ALL {
                ui.selectable_value(field, choice, field_name(choice));
            }
        })
        .response
        .labelled_by(label.id);
}

/// 欄の log の目盛り（[`View::marks`] の log の数の目盛りは、座標だけで決まる）。
fn log_axis() -> Axis {
    Axis::new(Dim::Cost, Spacing::Log)
}

/// 目盛りを置く所: log の欄は 10 倍ごと（と、その間）、数の欄は図の既定の刻み。
fn grid(field: IssueField, input: egui_plot::GridInput) -> Vec<egui_plot::GridMark> {
    let (lo, hi) = input.bounds;
    if field.log()
        && let Some(marks) = View::default().marks(log_axis(), lo, hi)
    {
        return marks
            .into_iter()
            .map(|m| egui_plot::GridMark {
                value: m.value,
                step_size: m.step,
            })
            .collect();
    }
    egui_plot::log_grid_spacer(10)(input)
}

/// 目盛りの字（`v` は図の上の座標）。log の欄は 1・2・5 倍の所だけ、数の欄は 0 から上の整数の所だけ書く。
fn tick(field: IssueField, v: f64, range: &std::ops::RangeInclusive<f64>) -> String {
    let value = if field.log() {
        if !View::default().labelled(log_axis(), v, *range.start(), *range.end()) {
            return String::new();
        }
        10f64.powf(v)
    } else {
        if v < 0.0 || (v - v.round()).abs() > 1e-9 {
            return String::new();
        }
        v.round()
    };
    match field {
        IssueField::LeadTime => format!("{}h", human(value)),
        IssueField::Cost => format!("${}", human(value)),
        IssueField::Changes | IssueField::Repos => human(value),
    }
}

/// 座標の下と上（値の無い課題は見ない）。無ければ 0〜1、幅が無ければ前後に 0.5 広げる。
fn extent(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let (lo, hi) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
        (lo.min(v), hi.max(v))
    });
    if !(lo.is_finite() && hi.is_finite()) {
        (0.0, 1.0)
    } else if lo == hi {
        (lo - 0.5, hi + 0.5)
    } else {
        (lo, hi)
    }
}

/// 課題の散布図（egui_plot の軸と操作の上に、点を自分で描く）。点に指を乗せると吹き出し、押すとその課題を選ぶ（点の無い所を
/// 押しても外さない）。選んだ課題には枠。軸の欄の値が無い課題は描かない（左の盤にその数）。
pub(crate) fn scatter(
    ui: &mut egui::Ui,
    issues: &Issues,
    slots: IssueSlots,
    generation: u64,
    pane: &mut IssuePane,
) {
    let points = &issues.points;
    pane.spots = vec![None; points.len()];
    if points.is_empty() {
        ui.centered_and_justified(|ui| ui.label(t("issues-empty")));
        return;
    }
    let name_height = ui.text_style_height(&egui::TextStyle::Body);
    let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), name_height), Sense::hover());
    let below = name_height + ui.spacing().item_spacing.y;
    let at: Vec<Option<[f64; 2]>> = points
        .iter()
        .map(|p| Some([slots.x.coord(p)?, slots.y.coord(p)?]))
        .collect();
    let pad = |(lo, hi): (f64, f64)| (lo - (hi - lo) * 0.06, hi + (hi - lo) * 0.06);
    let x = pad(extent(at.iter().flatten().map(|a| a[0])));
    let y = pad(extent(at.iter().flatten().map(|a| a[1])));
    // 大きさ: 欄の幅の内の位置（値の無い課題は、いちばん小さい点）。
    let sizes: Vec<Option<f64>> = points.iter().map(|p| slots.size.coord(p)).collect();
    let (s_lo, s_hi) = extent(sizes.iter().flatten().copied());
    let radii: Vec<f32> = sizes
        .iter()
        .map(|s| s.map_or(RADIUS_MIN, |s| radius(((s - s_lo) / (s_hi - s_lo)) as f32)))
        .collect();
    let (fx, fy) = (slots.x, slots.y);
    let plot = egui_plot::Plot::new(("issues", fx.id(), fy.id(), slots.size.id(), generation))
        .height((ui.available_height() - below).max(80.0))
        .show_background(false)
        .show_x(false)
        .show_y(false)
        .x_axis_formatter(move |mark, range| tick(fx, mark.value, range))
        .y_axis_formatter(move |mark, range| tick(fy, mark.value, range))
        .x_grid_spacer(move |input| grid(fx, input))
        .y_grid_spacer(move |input| grid(fy, input))
        .default_x_bounds(x.0, x.1)
        .default_y_bounds(y.0, y.1)
        .show(ui, |_| {});
    let axis_name = |side: &str, field: IssueField| {
        t_args(
            "axis-name",
            &[("side", side.into()), ("dim", field_name(field).into())],
        )
    };
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(axis_name(&t("axis-side-x"), fx)).color(MUTE));
    });
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(top)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| ui.label(RichText::new(axis_name(&t("axis-side-y"), fy)).color(MUTE)),
    );

    let frame = *plot.transform.frame();
    let painter = ui.painter_at(frame);
    let pointer = plot.response.hover_pos();
    let pressed = (plot.response.clicked() && !plot.response.double_clicked())
        .then(|| plot.response.interact_pointer_pos())
        .flatten();
    // 大きい点から描く（小さい点が隠れない）。
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|a, b| radii[*b].total_cmp(&radii[*a]));
    let mut nearest: Option<(usize, f32)> = None;
    let mut hit: Option<(usize, f32)> = None;
    for i in order {
        let Some([px, py]) = at[i] else {
            continue;
        };
        let pos = plot
            .transform
            .position_from_point(&egui_plot::PlotPoint::new(px, py));
        if !frame.expand(radii[i]).contains(pos) {
            continue;
        }
        pane.spots[i] = Some(pos);
        painter.circle_filled(pos, radii[i], ACCENT.gamma_multiply(0.55));
        for (aim, best) in [(pointer, &mut nearest), (pressed, &mut hit)] {
            if let Some(aim) = aim {
                let distance = aim.distance(pos);
                if distance < radii[i] + 4.0 && best.is_none_or(|(_, d)| distance < d) {
                    *best = Some((i, distance));
                }
            }
        }
    }
    if let Some((i, _)) = hit {
        pane.chosen = Some(points[i].key.clone());
        ui.ctx().request_repaint();
    }
    let chosen = pane.chosen.as_deref().and_then(|key| find(issues, key));
    if let Some(i) = chosen
        && let Some(pos) = pane.spots[i]
    {
        painter.circle_stroke(pos, radii[i] + 3.0, Stroke::new(2.0, ACCENT));
    }
    if let Some((i, _)) = nearest
        && let Some(pos) = pane.spots[i]
    {
        painter.circle_stroke(pos, radii[i] + 3.0, Stroke::new(2.0, FG));
        let galley = painter.layout_no_wrap(hover_text(&points[i]), FontId::proportional(12.0), FG);
        bubble(&painter, frame, pos, galley);
    }
}

/// 表の並び: 額の大きい順（同じ額なら Key の順）。
fn sorted(issues: &Issues) -> Vec<usize> {
    let mut order: Vec<usize> = (0..issues.points.len()).collect();
    let points = &issues.points;
    order.sort_by(|a, b| {
        points[*b]
            .cost_micro_usd
            .cmp(&points[*a].cost_micro_usd)
            .then_with(|| points[*a].key.cmp(&points[*b].key))
    });
    order
}

/// 表の頭と、しまった帯の 1 行: 頭に `button` の字の button、終わりに課題の数。button を押したら真。
pub(crate) fn bar(ui: &mut egui::Ui, button: &str, count: usize) -> bool {
    ui.horizontal(|ui| {
        let pressed = ui.button(button).clicked();
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(t_args("issues-count", &[("count", count.into())]))
                    .color(MUTE)
                    .size(11.5),
            );
        });
        pressed
    })
    .inner
}

/// 表の欄（Key・変更の数・リードタイム・額・repo）。
const COLUMNS: usize = 5;

/// 表の欄の名。
fn column_name(k: usize) -> String {
    match k {
        0 => t("issue-col-key"),
        1 => field_name(IssueField::Changes),
        2 => field_name(IssueField::LeadTime),
        3 => field_name(IssueField::Cost),
        _ => t("issue-col-repos"),
    }
}

/// 課題 `issue` の欄 `k` の字。
fn column_text(issue: &Issue, k: usize) -> String {
    match k {
        0 => issue.key.clone(),
        1 => issue.changes.to_string(),
        2 => hours(issue.lead_time_hours),
        3 => usd(issue.cost_micro_usd),
        _ => issue.repos.join(", "),
    }
}

/// 表の枚: 上に「しまう」と課題の数、その下に課題の欄の表（額の大きい順）。行を押すと、その課題を選ぶ。「しまう」を押したら真。
pub(crate) fn table(ui: &mut egui::Ui, issues: &Issues, pane: &mut IssuePane, shut: &str) -> bool {
    let rows = sorted(issues);
    let pressed = bar(ui, shut, rows.len());
    let chosen = pane.chosen.as_deref().and_then(|key| find(issues, key));
    let mut table = Table::new()
        .id_salt("issues")
        .num_rows(rows.len() as u64)
        .columns(
            [120.0, 100.0, 170.0, 100.0, 320.0]
                .map(Column::new)
                .to_vec(),
        )
        .headers([HeaderRow::new(22.0)]);
    if pane.chosen != pane.seen {
        pane.seen = pane.chosen.clone();
        if let Some(row) = chosen.and_then(|i| rows.iter().position(|r| *r == i)) {
            table = table.scroll_to_row(row as u64, Some(Align::Center));
        }
    }
    let mut cells = Cells {
        issues,
        rows: &rows,
        chosen,
        pressed: None,
    };
    table.show(ui, &mut cells);
    if let Some(i) = cells.pressed {
        let key = issues.points[i].key.clone();
        // 押した行は指の下に在るので、巻かない。
        pane.seen = Some(key.clone());
        pane.chosen = Some(key);
        ui.ctx().request_repaint();
    }
    pressed
}

/// 表の升を描く物。
struct Cells<'a> {
    issues: &'a Issues,
    rows: &'a [usize],
    chosen: Option<usize>,
    pressed: Option<usize>,
}

impl TableDelegate for Cells<'_> {
    fn header_cell_ui(&mut self, ui: &mut egui::Ui, cell: &HeaderCellInfo) {
        if cell.col_range.start < COLUMNS {
            ui.add_space(6.0);
            ui.label(RichText::new(column_name(cell.col_range.start)).size(12.0));
        }
    }

    fn row_ui(&mut self, ui: &mut egui::Ui, row_nr: u64) {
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
                .rect_filled(rect, 0.0, egui::Color32::from_white_alpha(6));
        }
        let response = ui.interact(rect, ui.scope_id().with("row"), Sense::click());
        let key = &self.issues.points[i].key;
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, chosen, key.clone())
        });
        if response.clicked() {
            self.pressed = Some(i);
        }
    }

    fn cell_ui(&mut self, ui: &mut egui::Ui, cell: &CellInfo) {
        let Some(i) = usize::try_from(cell.row_nr)
            .ok()
            .and_then(|r| self.rows.get(r).copied())
        else {
            return;
        };
        text_cell(ui, column_text(&self.issues.points[i], cell.col_nr), FG);
    }

    fn default_row_height(&self) -> f32 {
        ROW_HEIGHT
    }
}

/// 右の盤: 選んだ課題の中身（Key・変更の数・リードタイム・額・repo）・変更の一覧（repo・#番号・リードタイム・デプロイの時刻）・
/// callboard の課題の筋への link（新しい tab）。選んでいなければ、選び方の字。
pub(crate) fn detail(
    ui: &mut egui::Ui,
    issues: &Issues,
    pane: &IssuePane,
    callboard: Option<&str>,
) {
    egui::Panel::right("issue")
        .exact_size(236.0)
        .show(ui, |ui| {
            ui.add_space(6.0);
            ui.label(RichText::new(t("issue-chosen")).strong());
            let Some(issue) = pane
                .chosen
                .as_deref()
                .and_then(|key| find(issues, key))
                .map(|i| &issues.points[i])
            else {
                ui.label(mute(&t("space-chosen-hint")));
                return;
            };
            egui::ScrollArea::vertical().show(ui, |ui| {
                let width = ui.available_width();
                let names: Vec<RichText> = (0..COLUMNS).map(|k| mute(&column_name(k))).collect();
                let widest = names.iter().map(|n| text_width(ui, n)).fold(0.0, f32::max);
                let name_width = widest.min(width * 0.55).ceil();
                let value_width = width - name_width - GAP;
                for (k, name) in names.into_iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        ui.allocate_ui(vec2(name_width, 0.0), |ui| {
                            ui.set_width(name_width);
                            ui.add(egui::Label::new(name).wrap());
                        });
                        ui.allocate_ui(vec2(value_width, 0.0), |ui| {
                            ui.set_width(value_width);
                            ui.add(
                                egui::Label::new(RichText::new(column_text(issue, k)).size(12.0))
                                    .wrap(),
                            );
                        });
                    });
                }
                if let Some(base) = callboard {
                    ui.add_space(4.0);
                    ui.add(
                        egui::Hyperlink::from_label_and_url(
                            RichText::new(t("issue-link")).size(11.5),
                            task_link(base, &issue.key),
                        )
                        .open_in_new_tab(true),
                    );
                }
                ui.separator();
                ui.label(
                    RichText::new(t_args(
                        "issue-changes",
                        &[("count", issue.items.len().into())],
                    ))
                    .strong()
                    .size(12.0),
                );
                for item in &issue.items {
                    let deployed = item
                        .deployed_at
                        .as_deref()
                        .map_or_else(|| t("issue-not-deployed"), |at| crate::app::clock(Some(at)));
                    let line = t_args(
                        "issue-change",
                        &[
                            ("repo", item.repo.clone().into()),
                            // 番号は数え上げでないので、字で渡す（`1,234` の形にしない）。
                            ("number", item.number.to_string().into()),
                            ("lead", hours(item.lead_time_hours).into()),
                            ("deployed", deployed.into()),
                        ],
                    );
                    ui.add(egui::Label::new(RichText::new(line).size(11.5)).wrap());
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{self, Lang};

    #[test]
    fn 吹き出しは課題の_key_と_4_つの欄() {
        let issue = Issue {
            key: "t-1".to_owned(),
            changes: 2,
            lead_time_hours: Some(5.0),
            cost_micro_usd: 1_540_000,
            repos: vec!["o/a".to_owned(), "o/b".to_owned()],
            items: Vec::new(),
        };
        i18n::set(Lang::Ja);
        assert_eq!(
            hover_text(&issue),
            "t-1\n変更 2 ・ repo 2\nリードタイムの中央 5.0 時間\n額 $1.54"
        );
        let early = Issue {
            lead_time_hours: None,
            ..issue
        };
        i18n::set(Lang::En);
        assert_eq!(
            hover_text(&early),
            "t-1\n2 changes · 2 repos\nMedian lead time —\nCost $1.54"
        );
        i18n::set(Lang::Ja);
    }

    /// 長さの字（日本語と英語）。
    fn both(hours: f64) -> (String, String) {
        i18n::set(Lang::Ja);
        let ja = duration(hours);
        i18n::set(Lang::En);
        let en = duration(hours);
        i18n::set(Lang::Ja);
        (ja, en)
    }

    #[test]
    fn 長さの字は_1_時間未満は分_48_時間未満は時間_その先は日で_境は丸めた後の値で決める() {
        // callboard の `duration` の試験と同じ値の並び（docs/src/ui.md の決まり）。
        let minute = 1.0 / 60.0;
        for (h, ja, en) in [
            // 1 分未満（丸めて 0 分）。
            (0.0, "1 分未満", "under 1 min"),
            (0.49 * minute, "1 分未満", "under 1 min"),
            // 分に四捨五入。
            (0.5 * minute, "1 分", "1 min"),
            (0.476, "29 分", "29 min"),
            (59.4 * minute, "59 分", "59 min"),
            // 丸めて 60 分なら時間。
            (59.6 * minute, "1.0 時間", "1.0 h"),
            (1.0, "1.0 時間", "1.0 h"),
            (1.5, "1.5 時間", "1.5 h"),
            (47.94, "47.9 時間", "47.9 h"),
            // 丸めて 48.0 時間なら日。
            (47.95, "2.0 日", "2.0 d"),
            (48.0, "2.0 日", "2.0 d"),
            (86.4, "3.6 日", "3.6 d"),
            (1000.0, "41.7 日", "41.7 d"),
        ] {
            assert_eq!(both(h), (ja.to_owned(), en.to_owned()), "{h}");
        }
        assert_eq!(hours(None), "—");
    }
}
