//! 空間の画面（3D）。軸の箱と格子・3 本の軸の目盛りの線と字・原点の印と軸の色の矢と軸の名・選んだ点と指を乗せた点の枠を、
//! egui の Painter で描く。
//! 引いて回す・輪で寄る・2 度押して目を既定に戻す・点に指を乗せると中身の小さな枠・押して選ぶと右の盤に中身。
//!
//! 点を描くのは、渡された描き手（[`Renderer`]。wasm の入口が GPU の描き手を渡す）。渡されていなければ（native の試験）、
//! 点も egui の Painter で描く。
//!
//! 目と写しと選びと目盛りは芯（`hexascope_core::space`）の純な計算。ここは、それを描いて、指の操作を目に渡すだけ。
use std::sync::Arc;

use egui::{Color32, FontId, Galley, Pos2, RichText, Sense, Shape, Stroke, pos2, vec2};
use hexascope_core::space::{LABEL_GAP, Plane, banded, bands, painted};
use hexascope_core::{
    AgentDocs, Axes, Eye, Kind, Label, Matrix, PALETTE, Rect, View, Window, align, edges,
    even_step, labels, origin, pick_by, positions_in, project, scales_in, ticks_by,
};

use crate::app::{Explainer, fits_within, listed, mute, text_width, tooltip, unit};
use crate::i18n::{self, t, t_args};
use crate::state::{Chosen, SpaceSlots};
use crate::theme::{
    self, ACCENT, BAND, DIVIDER, DIVIDER_WIDTH, FG, LINE, MUTE, OUTSIDE, OUTSIDE_FADE,
};

/// 目盛りの字と、軸の字の大きさ。
const TICK_FONT: f32 = 11.0;
const AXIS_FONT: f32 = 13.0;

/// 目盛りの字を、軸の線から離す長さ（画面の点の単位）。
const TICK_GAP: f32 = 8.0;

/// log の軸の細い線（10 倍でない所）の濃さ（格子の線に掛ける）。
const MINOR_FADE: f32 = 0.5;

/// 軸の名（`X モデル` の形）を、矢じりの先から離す長さ（画面の点の単位。矢の向きに離す）。
const NAME_GAP: f32 = 6.0;

/// 軸の名が先に置いた名に重なる時に、矢の向きへずらす 1 歩の長さと、歩の数の限り。
const NAME_STEP: f32 = 14.0;
const NAME_TRIES: usize = 6;

/// 右の盤（選んだ点）の、名の列と値の列の間。
const CHOSEN_GAP: f32 = 10.0;

/// 結んだ点の、表 1 つの素の行（右の盤の、選んだ点の中身の下に出す）。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Raw {
    /// 表の名。
    pub(crate) table: String,
    /// 出す行（行ごとに、列の名と値の字）。
    pub(crate) rows: Vec<Vec<(String, String)>>,
    /// 出さなかった行の数（「ほか n 行」）。
    pub(crate) more: usize,
}

/// 軸の名と「原点」の字の枠を、描く枠の端から離す長さ（字の下の地は枠より 2 点広いので、それより広く）。
const NAME_MARGIN: f32 = 4.0;

/// 点の後に、点の上へ重ねて描く軸の矢の濃さ（点の下に隠れた矢の向きも見えるように、薄く透かして重ねる）。
const ARROW_OVER: f32 = 0.45;

/// 原点の字と軸の名の下に敷く地の濃さ（点の色の上でも字が読めるように）。
const PLATE: f32 = 0.75;

/// 軸の矢（原点から出る 3 本の辺）の太さ（画面の点の単位。ほかの辺は 1）。
const ARROW_WIDTH: f32 = 2.5;

/// 矢じりの長さと、根の幅の半分（画面の点の単位）。
const HEAD_LENGTH: f32 = 9.0;
const HEAD_HALF: f32 = 4.0;

/// 原点の丸の半径と、「原点」の字を丸から離す長さ（画面の点の単位）。
const ORIGIN_RADIUS: f32 = 4.0;
const ORIGIN_GAP: f32 = 6.0;

/// 軸（X・Y・Z）の色。
fn axis_color(k: usize) -> Color32 {
    match k {
        0 => ACCENT,
        1 => theme::color(PALETTE[2]),
        _ => theme::color(PALETTE[3]),
    }
}

/// 点の塗りの濃さ（欄の色に掛ける。Painter でも GPU でも同じ）。
pub const FILL: f32 = 0.88;

/// 点の縁の色（白の 3 割。`Color32::WHITE.gamma_multiply(0.3)` と同じ値）。縁は、塗りの円の外側に、太さ 1（画面の点の単位）で描く。
pub const EDGE: Color32 = Color32::from_rgba_premultiplied(77, 77, 77, 77);

/// 時の窓の見方。窓の外の点は灰で描き（[`OUTSIDE`]）、指で選ばない。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Lens {
    /// 期間の初め（UNIX の時刻。ミリ秒）。点の時刻と窓は、ここからの秒で GPU に送る。
    pub(crate) base_ms: i64,
    /// 時の窓。無ければ、みな窓の内。
    pub(crate) window: Option<Window>,
}

impl Lens {
    /// 時刻 `t_ms` の点が窓の内か（窓が無ければ真）。
    pub(crate) fn inside(&self, t_ms: i64) -> bool {
        self.window.is_none_or(|w| w.contains(t_ms))
    }

    /// 時刻 `t_ms` の、期間の初めからの秒（GPU に送る形）。f32 なので、1 年の期間の終わりの近くで 2 秒ほどの細かさ。だから
    /// 窓の端から 1 秒ほどの内の点は、CPU（ミリ秒で見る [`Lens::inside`]）と GPU で、内外が違いうる。
    fn seconds(&self, t_ms: i64) -> f32 {
        ((t_ms - self.base_ms) as f64 / 1000.0) as f32
    }

    /// 窓の始めと終わりの、期間の初めからの秒。窓が無ければ無い。
    fn bounds(&self) -> Option<[f32; 2]> {
        self.window
            .map(|w| [self.seconds(w.from_ms), self.seconds(w.to_ms)])
    }
}

/// 点ごとの、空間の値（欄の割り当てか答えが替わった時だけ作り直す）。
#[derive(Debug, Default)]
pub struct Dots {
    /// 箱の中の位置（芯の [`positions`]）。
    pub at: Vec<[f32; 3]>,
    /// 目の距離の所での半径（画面の点の単位。2D の点と同じ決まり。遠近は [`Eye::apparent`]）。
    pub radius: Vec<f32>,
    /// 塗りの色（欄の色に [`FILL`] を掛けた物）。
    pub fill: Vec<Color32>,
    /// 時刻（期間の初めからの秒）。GPU が、窓の内外を、点を送り直さずに決める。時刻の無い点（時刻の列の無い frame）は
    /// `f32::MIN`（どの窓の始めよりも前なので、窓が在れば窓の外に描く。CPU の決め（時刻の無い点は窓の外）と同じ）。
    pub t: Vec<f32>,
    /// 絞りに合うか。合わない点は描かず、指で選ばない（GPU には送らない。絞りが替わると点を作り直して送り直す）。
    pub shown: Vec<bool>,
    /// 位置を決めた箱の半分の幅（芯の [`edges`]）。そろえが替わって辺が替われば、点を作り直す。
    edges: [f32; 3],
}

impl Dots {
    fn new(view: &View, slots: &SpaceSlots, lens: Lens, matched: &[bool], edges: [f32; 3]) -> Self {
        let n = view.len();
        let (size, color) = (
            view.axis(slots.size.as_str()),
            view.axis(slots.color.as_str()),
        );
        Self {
            edges,
            shown: (0..n)
                .map(|i| matched.get(i).copied().unwrap_or(true))
                .collect(),
            t: (0..n)
                .map(|i| view.t_ms(i).map_or(f32::MIN, |t| lens.seconds(t)))
                .collect(),
            at: positions_in(view, slots.axes(view), edges),
            radius: (0..n).map(|i| view.radius(size.column, i)).collect(),
            fill: (0..n)
                .map(|i| theme::color(view.color(color.column, i)).gamma_multiply(FILL))
                .collect(),
        }
    }
}

/// 描き手に渡す、1 枚の空間。
#[derive(Debug)]
pub struct Scene<'a> {
    /// 描く枠（画面の点の単位）。
    pub rect: egui::Rect,
    /// 目の行列（芯の [`Eye::matrix`]。CPU の写し [`project`] と同じ物）。
    pub matrix: Matrix,
    /// 目の距離（点の半径の遠近の決まり [`Eye::apparent`] に使う）。
    pub distance: f32,
    /// 点の値。点を作り直した枚（答えか割り当てが替わった後の初めの枚）だけ在る。ほかの枚は無く、描き手は前に受けた点を描く。
    pub fresh: Option<&'a Dots>,
    /// 時の窓の始めと終わり（期間の初めからの秒。[`Dots::t`] と同じ物差し）。窓が無ければ無い。窓の外の点は灰で描く。
    pub window: Option<[f32; 2]>,
}

/// 空間の点の描き手（wasm では GPU）。軸・格子・字・選んだ点と指を乗せた点の枠は、描き手に依らず Painter で描く。
pub trait Renderer: std::fmt::Debug {
    /// 1 枚の点を描く（`painter` に描く物を足す）。空間を描く枚ごとに 1 度呼ぶ。
    fn draw(&mut self, painter: &egui::Painter, scene: Scene<'_>);
}

/// 点の値。無ければ作る。返す真偽は、いま作ったか（描き手に点を送り直すか）。
/// 点を作り直すのは、答えか割り当てが替わった時と、箱の辺 `edges` が替わった時（そろえの替わり）だけ（[`Room::answered`]・
/// [`Room::reassigned`] が点の値を捨てる）。絞りが
/// 替わった時は、見せる点だけを替えて送り直す（[`Room::refiltered`]）。時の窓が替わっても作り直さず、送り直さない。
fn dots<'a>(
    kept: &'a mut Option<Dots>,
    view: &View,
    slots: &SpaceSlots,
    lens: Lens,
    matched: &[bool],
    edges: [f32; 3],
    resend: &mut bool,
) -> (&'a Dots, bool) {
    if kept.as_ref().is_some_and(|d| d.edges != edges) {
        *kept = None;
    }
    // 作り直した時と、見せる点（絞り）を替えた時に送り直す。
    let fresh = kept.is_none() | std::mem::take(resend);
    (
        kept.get_or_insert_with(|| Dots::new(view, slots, lens, matched, edges)),
        fresh,
    )
}

/// 軸ごとの、等間隔の数の目盛りの刻み（ほかの軸は無い）。そろえた等間隔の軸（`on`）は、いちばん広い軸の刻み
/// （芯の [`even_step`]）を、どの軸にも使う（1 マスが同じ値・同じ長さになる）。そろえない軸は、軸ごとの刻み。
fn steps(view: &View, axes: Axes, on: [bool; 3]) -> [Option<f64>; 3] {
    let axes = axes.axes();
    let linear = |k: usize| view.kind(axes[k].column) == Some(Kind::Number) && !view.log(axes[k]);
    let own = |k: usize| {
        let (lo, hi) = view.range(axes[k]);
        even_step(lo, hi)
    };
    let widest = (0..3)
        .filter(|&k| on[k] && linear(k))
        .max_by(|&a, &b| align::width(view, axes[a]).total_cmp(&align::width(view, axes[b])));
    let shared = widest.and_then(own);
    [0, 1, 2].map(|k| {
        if !linear(k) {
            None
        } else if on[k] {
            shared
        } else {
            own(k)
        }
    })
}

/// 指の構え: 指の位置と、目と、描く枠と、時の窓。これが前の枚と同じなら、指の下の点も同じ。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aim {
    at: Pos2,
    eye: Eye,
    area: Rect,
    window: Option<Window>,
}

/// 指の下の点。前の枚と同じ構えで、点を作り直していなければ（`fresh` が偽）、前の結果を使い、`pick` を呼ばない
/// （全点を写し直すのは、指か目が動いた枚と、点が替わった枚だけ）。指が空間の上に無ければ無い。
fn aim(
    memo: &mut Option<(Aim, Option<usize>)>,
    now: Option<Aim>,
    fresh: bool,
    pick: impl FnOnce(&Aim) -> Option<usize>,
) -> Option<usize> {
    let Some(now) = now else {
        *memo = None;
        return None;
    };
    if let Some((before, hit)) = *memo
        && before == now
        && !fresh
    {
        return hit;
    }
    let hit = pick(&now);
    *memo = Some((now, hit));
    hit
}

/// 空間の画面の状態（割り当て・目・選んだ点・点ごとの値）。
///
/// 目の決まり: 空間の欄の割り当てを替えた時は既定に戻す。読み直しと期間の替わりでは保つ（点はいつも箱の中に写すので、
/// 答えが替わっても、目を保ったまま全部が見える。2D の範囲は答えの値の幅に依るので、答えごとに戻す）。
#[derive(Debug, Default)]
pub(crate) struct Room {
    pub(crate) slots: SpaceSlots,
    pub(crate) eye: Eye,
    /// 選んだ点の鍵と、今の答えでの、その点の番号。
    pub(crate) chosen: Option<(Chosen, usize)>,
    /// 点ごとの値。無ければ、描く前に作る。
    dots: Option<Dots>,
    /// 最後に描いた枠と目の行列（点の画面の上の位置は、これで写して引く）。
    last: Option<(Rect, Matrix)>,
    /// 描いた点の数を数えた時の目と枠と時の窓（描き手の道で、同じなら数え直さない）。
    counted: Option<(Eye, Rect, Option<Window>)>,
    /// 最後に描いた点の数（目の前に写った点。窓の外の灰の点も数える）。
    pub(crate) drawn: usize,
    /// 最後に描いた、時の窓の内の点のうち、いちばん手前の点の中心（描いた点が無ければ無い）。
    pub(crate) probe: Option<Pos2>,
    /// 最後に描いた、時の窓の外の点のうち、いちばん手前の点の中心（窓が無い時と、描いた点が無ければ無い）。
    pub(crate) probe_outside: Option<Pos2>,
    /// 最後に描いた、原点の丸の中心（原点が目の後ろで写らない時と、枠の外へ写る時は無い）。
    pub(crate) origin: Option<Pos2>,
    /// 最後の枚で、指の下に在った点（窓の外の点は当たらない）。
    pub(crate) hovered: Option<usize>,
    /// 前の枚の指の構えと、その時の指の下の点。
    aimed: Option<(Aim, Option<usize>)>,
    /// 点の描き手。無ければ、点も Painter で描く。
    pub(crate) renderer: Option<Box<dyn Renderer>>,
    /// 見せる点（絞り）を替えたので、次の枚で描き手に点を送り直す。
    resend: bool,
    /// 最後に描いた箱の半分の幅（そろえた軸は 1 単位が同じ長さ）。まだ描いていなければ無い。
    pub(crate) edges: Option<[f32; 3]>,
    /// 最後に描いた枚で、軸ごとに区画の帯と境の線を描いたか（芯の [`banded`]。既定の目で量るので、回しても替わらない）。
    pub(crate) bands: [bool; 3],
}

impl Room {
    /// その割り当てで始める（目は既定・まだ何も選んでいない）。
    pub(crate) fn new(slots: SpaceSlots) -> Self {
        Self {
            slots,
            ..Self::default()
        }
    }

    /// データソースを替えた: 割り当て `slots` で初めから（目は既定・選んだ点も描いた印も無い）。点の描き手は保つ（次に描く枚で、
    /// 新しい点を送る）。
    pub(crate) fn restart(&mut self, slots: SpaceSlots) {
        let renderer = self.renderer.take();
        *self = Self {
            renderer,
            ..Self::new(slots)
        };
    }

    /// 割り当てが替わった（目を既定に戻し、点の値を作り直す）。
    pub(crate) fn reassigned(&mut self) {
        self.eye = Eye::default();
        self.dots = None;
    }

    /// 軸の刻み方だけが替わった（点の値を作り直す。目と選びは保つ）。
    pub(crate) fn respaced(&mut self) {
        self.dots = None;
    }

    /// 絞りが替わった（点の値を作り直し、描き手に送り直す）。選びは保つ。
    pub(crate) fn refiltered(&mut self, matched: &[bool]) {
        // 位置と色は作り直さず、見せる点だけを替えて、描き手に送り直す。
        if let Some(dots) = &mut self.dots {
            dots.shown = (0..dots.at.len())
                .map(|i| matched.get(i).copied().unwrap_or(true))
                .collect();
            self.resend = true;
        }
    }

    /// 新しい答え。目は保ち、選んだ点は鍵で引き直す（無くなっていれば選びを外す）。
    pub(crate) fn answered(&mut self, view: &View) {
        self.dots = None;
        self.chosen = self
            .chosen
            .take()
            .and_then(|(key, _)| key.find(view))
            // data-selected の字は、今の答えの点から作り直す（同じ id のセッションの名が替わっていれば、今の名）。
            .and_then(|i| Chosen::of(view, i).map(|chosen| (chosen, i)));
    }

    /// 最後に描いた、点 `i` の画面の上の位置。
    pub(crate) fn spot(&self, i: usize) -> Option<Pos2> {
        let (area, m) = self.last?;
        let at = *self.dots.as_ref()?.at.get(i)?;
        project(&m, at, area).map(|s| pos2(s.x, s.y))
    }

    /// 最後に描いた空間の、点 `i` の深さ（写らない点・まだ描いていない点は無い）。
    pub(crate) fn depth(&self, i: usize) -> Option<f32> {
        let (area, m) = self.last?;
        let at = *self.dots.as_ref()?.at.get(i)?;
        project(&m, at, area).map(|s| s.depth)
    }

    /// 点を描く道（`data-renderer`）。描き手が在れば `gpu`、無ければ `painter`。
    pub(crate) fn renderer(&self) -> &'static str {
        if self.renderer.is_some() {
            "gpu"
        } else {
            "painter"
        }
    }

    /// 選んだ点の鍵の字。選んでいなければ空。
    pub(crate) fn selected(&self) -> String {
        self.chosen
            .as_ref()
            .map(|(key, _)| key.text())
            .unwrap_or_default()
    }

    /// 右の盤: 選んだ点の中身（点に指を乗せた時の枠と同じ欄）。解説を結べれば（`explainer`）、その列の値の下に、要約と
    /// docs の節への link（無い名は「docs に解説なし」と、頁の頭への link）。結んだ点なら、その下に、表ごとの素の行（`raw`）。
    pub(crate) fn detail(
        &self,
        ui: &mut egui::Ui,
        view: &View,
        explainer: Option<Explainer>,
        raw: &[Raw],
    ) {
        egui::Panel::right("chosen")
            .exact_size(236.0)
            .show(ui, |ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(t("space-chosen")).strong());
                let Some((_, i)) = self.chosen else {
                    ui.label(mute(&t("space-chosen-hint")));
                    return;
                };
                // 名と値の 2 列。名の列は、いちばん長い名の幅（盤の幅の 55% まで。越える名は折り返す）。値は残りの幅で
                // 折り返す（長い名と長い値で、盤の端を越えて窓の端で切れていた）。窓が低い時は巻く。
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let width = ui.available_width();
                    let fields = listed(view);
                    let names: Vec<RichText> = fields
                        .iter()
                        .map(|c| mute(&i18n::label(view, *c)))
                        .collect();
                    let widest = names.iter().map(|n| text_width(ui, n)).fold(0.0, f32::max);
                    let name_width = widest.min(width * 0.55).ceil();
                    let value_width = width - name_width - CHOSEN_GAP;
                    for (column, name) in fields.into_iter().zip(names) {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = CHOSEN_GAP;
                            ui.allocate_ui(vec2(name_width, 0.0), |ui| {
                                ui.set_width(name_width);
                                ui.add(egui::Label::new(name).wrap());
                            });
                            ui.allocate_ui(vec2(value_width, 0.0), |ui| {
                                ui.set_width(value_width);
                                // agent type の解説は、値の下に積む（この列は横に並べる行の中なので、縦の枠を作る）。
                                ui.vertical(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(i18n::field(view, column, i)).size(12.0),
                                        )
                                        .wrap(),
                                    );
                                    if let Some(e) = explainer.filter(|e| e.column == column) {
                                        agent_detail(ui, e.docs, &view.text(column, i));
                                    }
                                    // 用語の項の在る欄だけ、値の下に用語集への link（無い欄は何も出さない）。
                                    if view.field(column).is_some_and(|f| f.term.is_some()) {
                                        crate::app::term_link(
                                            ui,
                                            view.field(column),
                                            i18n::label(view, column),
                                        );
                                    }
                                    // 値からの link（列の links の型に点の値を埋めた物）。出さない値の点には何も出さない。
                                    crate::app::value_links(ui, view, column, i);
                                });
                            });
                        });
                    }
                    raw_rows(ui, raw);
                });
            });
    }

    /// 中央: 空間。上に軸の名と操作の字、下に箱と点。時の窓の外の点（`lens`）は灰で描き、指で選ばない。絞りに合わない点
    /// （`matched` が偽）は描かず、指で選ばない。
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        view: &View,
        explainer: Option<Explainer>,
        lens: Lens,
        matched: &[bool],
    ) {
        let axes = self.slots.axes(view);
        // 箱の辺（そろえた軸は 1 単位が同じ長さ。そろえない軸は今の辺）と、等間隔の軸の目盛りの刻み。
        let on = self.slots.align.resolve(view, &axes.axes()).on;
        let on = [0, 1, 2].map(|k| on.get(k).copied().unwrap_or(false));
        let edges = edges(view, axes, on);
        let steps = steps(view, axes, on);
        self.edges = Some(edges);
        // 枚の枠（この後の上の行が枠より長くても、描く枠はこれを越えない）。
        let pane = ui.max_rect();
        // 軸の名と「1 マス」の値。Painter で描く字は部品の木に載らないので、名は部品の字として出す（空間の中には X・Y・Z の字だけ）。
        // 枚より長い時は、次の行へ折り返す（1 行に並べると、egui が枚の枠を右へ広げ、箱と軸の名が枚の外へ写る）。
        ui.horizontal_wrapped(|ui| {
            let first = ui.cursor().min.y;
            for (k, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                let axis = axes.axes()[k];
                let (lo, hi) = view.range(axis);
                // カテゴリの軸は、点を名の周りに散らすことを注に書く（帯を描かない細い軸でも。散らしは帯に依らない）。
                let spread = view.kind(axis.column) == Some(Kind::Category);
                let text = match unit(view, axis, lo, hi, steps[k]) {
                    _ if spread => t_args(
                        "space-axis-spread",
                        &[
                            ("axis", name.into()),
                            ("dim", i18n::label(view, axis.column).into()),
                        ],
                    ),
                    Some(u) => t_args(
                        "space-axis-cell",
                        &[
                            ("axis", name.into()),
                            ("dim", i18n::label(view, axis.column).into()),
                            ("unit", u.into()),
                        ],
                    ),
                    None => t_args(
                        "space-axis",
                        &[
                            ("axis", name.into()),
                            ("dim", i18n::label(view, axis.column).into()),
                        ],
                    ),
                };
                ui.label(RichText::new(text).color(axis_color(k)));
            }
            // 操作の字は、名と「1 マス」の値が 1 行に収まり、その後に入りきる時だけ出す（名が長い時に重ならない。行の高さは
            // 替えない。折り返した時は出さない: 右から置く字が、2 行目の名に重なる）。
            let hint = mute(&t("space-hint"));
            if ui.cursor().min.y == first
                && fits_within(ui, &hint, pane.right() - ui.cursor().min.x)
            {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(hint);
                });
            }
        });
        let frame = ui.available_rect_before_wrap().intersect(pane);
        let response = ui.allocate_rect(frame, Sense::click_and_drag());
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, t("space-canvas")));
        if response.dragged() {
            let d = response.drag_delta();
            self.eye.drag(d.x, d.y);
        }
        if response.hovered() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            self.eye.zoom(scroll, pinch);
        }
        // 2 度押しは、目を既定に戻すだけ（選びは替えない）。
        let double = response.double_clicked();
        if double {
            self.eye = Eye::default();
        }
        // 選びを外すのは Esc（点の無い所の押しでは外さない。2 度押しの前の 1 度目で外れないように）。Esc は App が見る
        // （どちらの図でも外す。部品に focus が在る時と、popup が開いている時は外さない）。

        let area = Rect::new([frame.left(), frame.top()], [frame.right(), frame.bottom()]);
        let m = self.eye.matrix(area.aspect());
        let painter = ui.painter_at(frame);
        // 原点の印と軸の名は、点の後に描く（原点の近くの点に隠れない）。軸の矢の線は、ほかの辺と同じく点の先に描く
        // （点を隠さない）。
        // 帯を描く軸は、今の目でなく既定の目で量る（回しても寄っても、帯が点いたり消えたりしない）。
        self.bands = banded(view, axes, edges, area);
        let marks = scaffold(&painter, view, axes, edges, steps, self.bands, &m, area);
        // 寄って原点が枠の外へ写る時は、印に書かない（丸は枠で切られて見えない）。
        self.origin = marks.origin.filter(|at| frame.contains(*at));

        let (dots, fresh) = dots(
            &mut self.dots,
            view,
            &self.slots,
            lens,
            matched,
            edges,
            &mut self.resend,
        );
        let eye = self.eye;
        self.last = Some((area, m));
        // 点 `i` が時の窓の内か。
        let inside = |i: usize| view.t_ms(i).is_some_and(|t| lens.inside(t));
        // 点 `i` を指で選べるか（窓の内で、絞りに合う）。
        let hit = |i: usize| inside(i) && dots.shown.get(i).copied().unwrap_or(false);
        let window = lens.window;
        match self.renderer.as_mut() {
            Some(renderer) => {
                // 描いた点の数（目の前に写る点。GPU も同じ決まりで、目の手前の点を描かない）。数え直すのは、目か枠か
                // 窓か点が替わった枚だけ。
                if fresh || self.counted != Some((eye, area, window)) {
                    let probes = count(&m, area, dots, inside);
                    (self.drawn, self.probe, self.probe_outside) = probes;
                    self.counted = Some((eye, area, window));
                }
                renderer.draw(
                    &painter,
                    Scene {
                        rect: frame,
                        matrix: m,
                        distance: eye.distance(),
                        fresh: fresh.then_some(dots),
                        window: lens.bounds(),
                    },
                );
            }
            None => {
                let probes = paint(&painter, &eye, &m, area, dots, inside);
                (self.drawn, self.probe, self.probe_outside) = probes;
                self.counted = None;
            }
        }
        marks.paint(&painter);

        // 指の下の点（重なれば目に近い方。芯の選びの決まり。窓の外の点は当たらない）。選び直すのは、指か目か窓が
        // 動いた枚と、点が替わった枚だけ。
        let now = response.hover_pos().map(|at| Aim {
            at,
            eye,
            area,
            window,
        });
        let hover = aim(&mut self.aimed, now, fresh, |now| {
            pick_by(
                &now.eye,
                now.area,
                &dots.at,
                &dots.radius,
                [now.at.x, now.at.y],
                hit,
            )
        });
        self.hovered = hover;
        // 押して選ぶ: 押した所（指で触る画面では、離した枚に指の位置が無いことがあるので、押した所で見る）に
        // 窓の内の点が在る時だけ、選びを替える。2 度押しの枚は替えない。前に選んだ点は、窓の外になっても選んだまま。
        if response.clicked() && !double {
            let pressed = response
                .interact_pointer_pos()
                .and_then(|at| pick_by(&eye, area, &dots.at, &dots.radius, [at.x, at.y], hit));
            if let Some(key) = pressed.and_then(|i| Chosen::of(view, i).map(|key| (key, i))) {
                self.chosen = Some(key);
                // 表（と散布図の枠）に効くのは次の枚なので、すぐ描き直す。
                ui.ctx().request_repaint();
            }
        }
        // 点 `i` を写した所と、描いた半径。
        let seen = |i: usize| {
            let s = project(&m, *dots.at.get(i)?, area)?;
            Some((pos2(s.x, s.y), eye.apparent(dots.radius[i], s.depth)))
        };
        // 選んだ点の枠は、絞りで隠した点には描かない（選びは保つ）。
        if let Some((at, r)) = self
            .chosen
            .as_ref()
            .filter(|(_, i)| dots.shown.get(*i).copied().unwrap_or(false))
            .and_then(|(_, i)| seen(*i))
        {
            painter.circle_stroke(at, r + 3.0, Stroke::new(2.0, ACCENT));
        }
        if let Some((i, (at, r))) = hover.and_then(|i| seen(i).map(|s| (i, s))) {
            painter.circle_stroke(at, r + 3.0, Stroke::new(2.0, FG));
            tooltip(&painter, frame, at, view, explainer, i);
        }
    }
}

/// 描いた点の数と、時の窓の内の点・外の点それぞれの、いちばん手前の点の中心。
type Probes = (usize, Option<Pos2>, Option<Pos2>);

/// 目の前に写る点の数と、窓の内・外のいちばん手前の点の中心（描き手の道。GPU も同じ決まりで、目の手前の点を描かない）。
fn count(m: &Matrix, area: Rect, dots: &Dots, inside: impl Fn(usize) -> bool) -> Probes {
    let mut drawn = 0;
    // 窓の内と外の、いちばん手前の点（深さと中心）。
    let mut nearest: [Option<(f32, Pos2)>; 2] = [None; 2];
    for (i, p) in dots.at.iter().enumerate() {
        if !dots.shown[i] {
            continue;
        }
        if let Some(s) = project(m, *p, area) {
            drawn += 1;
            let best = &mut nearest[usize::from(!inside(i))];
            if best.is_none_or(|(d, _)| s.depth < d) {
                *best = Some((s.depth, pos2(s.x, s.y)));
            }
        }
    }
    let [near_in, near_out] = nearest.map(|n| n.map(|(_, at)| at));
    (drawn, near_in, near_out)
}

/// 点を Painter で描く（描き手の無い時）。写して、奥の点から描く（手前の点が、奥の点に隠れない）。時の窓の外の点は灰で
/// 薄く描く（GPU と同じ決まり）。返すのは、描いた点の数（目の前に写った点）と、窓の内・外のいちばん手前の点の中心。
fn paint(
    painter: &egui::Painter,
    eye: &Eye,
    m: &Matrix,
    area: Rect,
    dots: &Dots,
    inside: impl Fn(usize) -> bool,
) -> Probes {
    let mut drawn: Vec<(f32, usize, Pos2, f32)> = Vec::with_capacity(dots.at.len());
    for (i, p) in dots.at.iter().enumerate() {
        if !dots.shown[i] {
            continue;
        }
        if let Some(s) = project(m, *p, area) {
            drawn.push((
                s.depth,
                i,
                pos2(s.x, s.y),
                eye.apparent(dots.radius[i], s.depth),
            ));
        }
    }
    drawn.sort_by(|a, b| b.0.total_cmp(&a.0));
    let edge = Stroke::new(1.0, EDGE);
    let faint = (
        OUTSIDE.gamma_multiply(OUTSIDE_FADE),
        Stroke::new(1.0, EDGE.gamma_multiply(OUTSIDE_FADE)),
    );
    painter.extend(drawn.iter().map(|(_, i, at, r)| {
        let (fill, stroke) = if inside(*i) {
            (dots.fill[*i], edge)
        } else {
            faint
        };
        Shape::Circle(egui::epaint::CircleShape {
            center: *at,
            radius: *r,
            fill,
            stroke,
        })
    }));
    // 奥から並べたので、終わりから探すと、いちばん手前。
    let near = |want: bool| {
        drawn
            .iter()
            .rev()
            .find(|d| inside(d.1) == want)
            .map(|d| d.2)
    };
    (drawn.len(), near(true), near(false))
}

/// 点の後に描く物: 軸の矢を薄く重ねた物・原点の丸と「原点」の字・3 本の軸の名。原点の近くの点に隠れないように、点を描いた
/// 後に描く。
#[derive(Debug, Default)]
struct Marks {
    /// 原点の丸の中心（原点が写らなければ無い）。
    origin: Option<Pos2>,
    /// 軸の矢（線と、矢じりの三角。無ければ空）と、その色。
    arrows: Vec<([Pos2; 2], Option<[Pos2; 3]>, Color32)>,
    /// 字の置き所（左上）と、組んだ字。
    texts: Vec<(Pos2, Arc<Galley>)>,
}

impl Marks {
    /// 軸の矢を描く（`fade` を掛けた濃さで）。
    fn arrows(&self, painter: &egui::Painter, fade: f32) {
        for (line, tri, color) in &self.arrows {
            let color = color.gamma_multiply(fade);
            painter.line_segment(*line, Stroke::new(ARROW_WIDTH, color));
            if let Some(tri) = tri {
                painter.add(Shape::convex_polygon(tri.to_vec(), color, Stroke::NONE));
            }
        }
    }

    /// 点の後に描く物を描く。
    fn paint(&self, painter: &egui::Painter) {
        self.arrows(painter, ARROW_OVER);
        if let Some(at) = self.origin {
            painter.circle(at, ORIGIN_RADIUS, FG, Stroke::new(1.0, theme::BG));
        }
        for (at, galley) in &self.texts {
            let rect = egui::Rect::from_min_size(*at, galley.size()).expand(2.0);
            painter.rect_filled(rect, 3.0, theme::BG.gamma_multiply(PLATE));
            painter.galley(*at, galley.clone(), FG);
        }
    }
}

/// 字の枠（大きさ `size`）を、`at` から向き `u`（長さ 1）へ、`gap` だけ離して置いた時の中心。字の枠の端が `at` から
/// `gap` の所に来る。
fn beyond(at: Pos2, u: egui::Vec2, size: egui::Vec2, gap: f32) -> Pos2 {
    let half = size.x / 2.0 * u.x.abs() + size.y / 2.0 * u.y.abs();
    at + u * (gap + half)
}

/// 軸の名の枠を置く: 描く枠 `area` の内（[`within`]）で、`others` のどれにも重ならない所。重なれば、向き `u` へ
/// [`NAME_STEP`] ずつずらす（[`NAME_TRIES`] 回まで。ずらすたびに枠の内へ寄せ直す）。枠の端に阻まれて `u` へずらせない時
/// （狭い枚で、2 本の矢の先がどちらも同じ端の外に写る時）は、そこから `u` に直交する向きへ、両側を交互にずらす。それでも
/// 重なれば、`u` へずらした最後の所。
fn place(rect: egui::Rect, u: egui::Vec2, others: &[egui::Rect], area: Rect) -> egui::Rect {
    let free = |r: &egui::Rect| !others.iter().any(|o| o.intersects(*r));
    let mut last = within(rect, area);
    for i in 0..=NAME_TRIES {
        let at = within(rect.translate(u * NAME_STEP * i as f32), area);
        if free(&at) {
            return at;
        }
        last = at;
    }
    let across = vec2(-u.y, u.x);
    for i in 1..=NAME_TRIES {
        for side in [1.0, -1.0] {
            let at = within(last.translate(across * side * NAME_STEP * i as f32), area);
            if free(&at) {
                return at;
            }
        }
    }
    last
}

/// 字の枠を、描く枠 `area` の内（端から [`NAME_MARGIN`] 離す）へ、はみ出した分だけ寄せる（はみ出さなければ動かさない）。
/// 矢の先が枠の端の近く・外に写る時（狭い枚・長い欄の名）に、名が枠で切れないように。枠より大きい字は、左と上の端に
/// 合わせる（字の頭が読める）。
fn within(rect: egui::Rect, area: Rect) -> egui::Rect {
    let bounds = egui::Rect::from_min_max(
        pos2(area.min[0], area.min[1]),
        pos2(area.max[0], area.max[1]),
    )
    .shrink(NAME_MARGIN);
    // 1 本の向きの、寄せる長さ（先に終わりの端に合わせ、それで初めの端を越えれば初めの端に合わせる）。
    let shift = |lo: f32, hi: f32, min: f32, max: f32| {
        let d = if hi > max { max - hi } else { 0.0 };
        if lo + d < min { min - lo } else { d }
    };
    rect.translate(vec2(
        shift(rect.min.x, rect.max.x, bounds.min.x, bounds.max.x),
        shift(rect.min.y, rect.max.y, bounds.min.y, bounds.max.y),
    ))
}

/// 矢じりの三角（先・根の 2 つの角）。`from` から `to` への線の、`to` の端に置く。写した線が矢じりより短い時
/// （軸の向きに沿って見る時）は無い。
fn head(from: Pos2, to: Pos2) -> Option<[Pos2; 3]> {
    let d = to - from;
    let length = d.length();
    // 数でない長さも落とす。
    if length.is_nan() || length <= HEAD_LENGTH {
        return None;
    }
    let u = d / length;
    let side = vec2(-u.y, u.x) * HEAD_HALF;
    let base = to - u * HEAD_LENGTH;
    Some([to, base + side, base - side])
}

/// 箱の半分の幅 `edges` の時の、軸 `k` の、原点から出る辺の正の端（箱の中の位置）。
fn axis_end(edges: [f32; 3], k: usize) -> [f32; 3] {
    let mut p = origin(edges);
    p[k] = edges[k];
    p
}

/// 面が張る 2 本の軸と、面を置く軸（その軸の値は、目から見て奥の側）。
fn spans(plane: Plane) -> ([usize; 2], usize) {
    match plane {
        Plane::Floor => ([0, 1], 2),
        Plane::WallX => ([0, 2], 1),
        Plane::WallY => ([1, 2], 0),
    }
}

/// 箱の 12 の辺・奥の 2 つの壁と床の格子・軸の色の矢・3 本の軸の目盛りの字（重なる字は間引く）。原点の丸と字・軸の名は
/// 置き所を決めて返し、点の後に描く（[`Marks`]）。
///
/// 格子を置くのは、目から見て奥の壁（x と y のそれぞれで、目の向きの側の壁）と床（z の目の向きの側の面。下から見上げる時は上の面）
/// なので、回しても点の前に格子が来ない。
/// 原点（芯の [`origin`]。3 本の軸が始まる角）から出る 3 本の辺は、灰の辺でなく、軸の色の太い線と矢じり（軸の矢）で描く。軸の名
/// （`X モデル` の形）は、その矢の先に置く。目に依らない所なので、回しても別の辺へ跳ばない。
/// 目盛りの字は、手前の辺に置く（X は手前の床の辺、Y は横の床の辺、Z は奥の縦の辺）。
/// 字の間引きは軸 1 本ずつ（芯の [`labels`]。優先の尺度が軸ごとに違う）で、その後に、先に置いた原点の字・軸の名と目盛りの字に
/// 重なる字を落とす（2 本の軸の字が出会う、箱の角の所）。
/// 箱の半分の幅は `edges`（芯の [`edges`]）、等間隔の軸の目盛りの刻みは `steps`（[`steps`]）。
///
/// カテゴリの軸で `banded` が真の物は、名ごとの区画（芯の [`bands`]）を、床と奥の 2 つの壁に交互の薄い帯と境の線で描く
/// （格子と箱の辺の下）。面ごとに塗る軸は 1 本（芯の [`painted`]）で、境の線は、その軸が張る面にはみな引く。
#[allow(clippy::too_many_arguments)]
fn scaffold(
    painter: &egui::Painter,
    view: &View,
    axes: Axes,
    edges: [f32; 3],
    steps: [Option<f64>; 3],
    banded: [bool; 3],
    m: &Matrix,
    area: Rect,
) -> Marks {
    let to = |p: [f32; 3]| project(m, p, area).map(|s| pos2(s.x, s.y));
    let line = |a: [f32; 3], b: [f32; 3], stroke: Stroke| {
        if let (Some(a), Some(b)) = (to(a), to(b)) {
            painter.line_segment([a, b], stroke);
        }
    };
    let [ex, ey, ez] = edges;
    // 目から箱の中心へ向かう向き（行列の 4 行目）。その向きの側の壁が奥。
    let far = |k: usize| {
        if m[3][k] >= 0.0 { edges[k] } else { -edges[k] }
    };
    // 床も、目から見て奥の側（上から見る時は下の面、下から見上げる時は上の面）に置く。点の前に格子が来ないように。
    let (fx, fy, floor) = (far(0), far(1), far(2));
    let grid = Stroke::new(1.0, LINE);
    // log の軸の 10 倍でない所の細い線（点の前に線が増えすぎないように、格子より薄く）。
    let minor = Stroke::new(1.0, LINE.gamma_multiply(MINOR_FADE));
    let edge = Stroke::new(1.0, MUTE.gamma_multiply(0.45));
    let scale = scales_in(view, axes, edges);
    let wall = [fx, fy, floor];

    // カテゴリの区画の帯と境の線（箱の辺と格子の下）。面の点 `p` は、面を張る 2 本の軸の値を入れ、残りの軸を奥の面に置く。
    let on_plane = |plane: Plane, p: [f32; 3]| {
        let (_, fixed) = spans(plane);
        let mut p = p;
        p[fixed] = wall[fixed];
        p
    };
    for plane in [Plane::Floor, Plane::WallX, Plane::WallY] {
        let Some(k) = painted(plane, banded) else {
            continue;
        };
        let Some(b) = bands(view, axes.axes()[k]) else {
            continue;
        };
        let ([u, v], _) = spans(plane);
        let other = if u == k { v } else { u };
        for cell in b.cells.iter().filter(|c| c.fill) {
            let corners = [
                (cell.lo, -1.0),
                (cell.hi, -1.0),
                (cell.hi, 1.0),
                (cell.lo, 1.0),
            ]
            .map(|(at, side)| {
                let mut p = [0.0; 3];
                p[k] = scale[k].at(at);
                p[other] = side * edges[other];
                to(on_plane(plane, p))
            });
            if let [Some(a), Some(b), Some(c), Some(d)] = corners {
                painter.add(Shape::convex_polygon(vec![a, b, c, d], BAND, Stroke::NONE));
            }
        }
    }
    let divider = Stroke::new(DIVIDER_WIDTH, DIVIDER);
    for k in (0..3).filter(|&k| banded[k]) {
        let Some(b) = bands(view, axes.axes()[k]) else {
            continue;
        };
        for plane in [Plane::Floor, Plane::WallX, Plane::WallY] {
            let ([u, v], _) = spans(plane);
            if k != u && k != v {
                continue;
            }
            let other = if u == k { v } else { u };
            for &d in &b.dividers {
                let mut p = [0.0; 3];
                p[k] = scale[k].at(d);
                let mut q = p;
                p[other] = -edges[other];
                q[other] = edges[other];
                line(on_plane(plane, p), on_plane(plane, q), divider);
            }
        }
    }

    // 箱の辺: 軸ごとに、それに沿う 4 本。原点から出る 1 本は、下の軸の矢で描く。
    for k in 0..3 {
        let (u, v) = ((k + 1) % 3, (k + 2) % 3);
        for a in [-1.0, 1.0] {
            for b in [-1.0, 1.0] {
                if a < 0.0 && b < 0.0 {
                    continue;
                }
                let mut p = [0.0; 3];
                p[u] = a * edges[u];
                p[v] = b * edges[v];
                let mut q = p;
                p[k] = -edges[k];
                q[k] = edges[k];
                line(p, q, edge);
            }
        }
    }

    let axes = axes.axes();
    let center = to([0.0, 0.0, 0.0]).unwrap_or(pos2(
        (area.min[0] + area.max[0]) / 2.0,
        (area.min[1] + area.max[1]) / 2.0,
    ));
    let mut marks = Marks {
        origin: to(origin(edges)),
        arrows: Vec::new(),
        texts: Vec::new(),
    };
    // 描いた字の枠（余白を足した物）。後の字は、これに重なれば描かない。
    let mut taken: Vec<egui::Rect> = Vec::new();
    // 残した目盛りの字（置き所と字）。軸の矢の後に描く。
    let mut tick_texts: Vec<(Pos2, Arc<Galley>)> = Vec::new();

    // 軸の矢: 原点から、辺の正の端へ。矢じりの所は線を止める（太い線の端が、矢じりの先からはみ出さない）。ここでは置き場だけ
    // 決め、目盛りの線の後・点の先に描き（点を隠さない）、点の後に薄く重ねる（[`Marks::paint`]。点の下に隠れた矢の向きも見える）。
    // 軸の名（`X モデル`）は、画面の上で矢の向きに、矢じりの先から離して置く（矢じりに重ならない）。
    if let Some(origin) = marks.origin {
        for (k, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            let Some(end) = to(axis_end(edges, k)) else {
                continue;
            };
            let tri = head(origin, end);
            let stop = tri.map_or(end, |t| {
                pos2((t[1].x + t[2].x) / 2.0, (t[1].y + t[2].y) / 2.0)
            });
            marks.arrows.push(([origin, stop], tri, axis_color(k)));
            let galley = painter.layout_no_wrap(
                t_args(
                    "space-arrow",
                    &[
                        ("axis", axis.into()),
                        ("dim", i18n::label(view, axes[k].column).into()),
                    ],
                ),
                FontId::proportional(AXIS_FONT),
                axis_color(k),
            );
            let u = (end - origin).normalized();
            // 軸の向きに沿って見る時（写した辺が点ほどの長さ）は、原点の右上に置く。
            let u = if u.is_finite() && (end - origin).length() > 1.0 {
                u
            } else {
                vec2(1.0, -1.0).normalized()
            };
            let rect = egui::Rect::from_center_size(
                beyond(end, u, galley.size(), NAME_GAP),
                galley.size(),
            );
            // 枠の外へはみ出す分を内へ寄せ（狭い枚で、長い名が枠の端で切れない）、先に置いた軸の名に重なれば、矢の向きへ
            // ずらす（2 本の矢の先が画面の上で寄る向き。枠の端に阻まれれば、横へ）。
            let rect = place(rect, u, &taken, area);
            taken.push(rect.expand(LABEL_GAP));
            marks.texts.push((rect.min, galley));
        }
        // 「原点」の字: 丸の横の、箱の中心から離れる側（目盛りの字は辺の上か下に並ぶので、横に置くと重なりにくい）。
        let galley = painter.layout_no_wrap(t("space-origin"), FontId::proportional(TICK_FONT), FG);
        let side = if origin.x < center.x { -1.0 } else { 1.0 };
        let at = beyond(
            origin,
            vec2(side, 0.0),
            galley.size(),
            ORIGIN_RADIUS + ORIGIN_GAP,
        );
        // 原点が枠の内に写る時だけ、字を枠の内へ寄せる（外なら丸は枠で切られて見えないので、字も前どおり枠で切らせる。
        // 端に字だけが残ると、そこに原点が在ると読める）。
        let rect = egui::Rect::from_center_size(at, galley.size());
        let shown = egui::Rect::from_min_max(
            pos2(area.min[0], area.min[1]),
            pos2(area.max[0], area.max[1]),
        );
        let rect = if shown.contains(origin) {
            within(rect, area)
        } else {
            rect
        };
        taken.push(rect.expand(LABEL_GAP));
        marks.texts.push((rect.min, galley));
    }
    for k in 0..3 {
        let marks = ticks_by(view, axes[k], scale[k], steps[k]);
        // 線を描き、字の置き所を量る。
        let mut items = Vec::new();
        let mut texts = Vec::new();
        for tick in &marks {
            let t = tick.at;
            let grid = if tick.minor { minor } else { grid };
            let anchor = match k {
                0 => {
                    line([t, -ey, floor], [t, ey, floor], grid);
                    line([t, fy, -ez], [t, fy, ez], grid);
                    [t, -fy, floor]
                }
                1 => {
                    line([-ex, t, floor], [ex, t, floor], grid);
                    line([fx, t, -ez], [fx, t, ez], grid);
                    [-fx, t, floor]
                }
                _ => {
                    line([fx, -ey, t], [fx, ey, t], grid);
                    line([-ex, fy, t], [ex, fy, t], grid);
                    [-fx, fy, t]
                }
            };
            // 空の字の目盛り（同じ字が続く所）は、線だけ描き、字は間引きに渡さない。
            if tick.text.is_empty() {
                continue;
            }
            let galley =
                painter.layout_no_wrap(i18n::name(&tick.text), FontId::proportional(TICK_FONT), FG);
            let size = galley.size();
            // 字の枠の中心: X・Y は線の端の下、Z は箱の外の側（画面の上で、箱の中心から離れる側）。
            let at = to(anchor).map(|at| match k {
                2 if at.x > center.x => at + vec2(TICK_GAP + size.x / 2.0, 0.0),
                2 => at - vec2(TICK_GAP + size.x / 2.0, 0.0),
                _ => at + vec2(0.0, TICK_GAP + size.y / 2.0),
            });
            items.push(Label {
                at: at.map(|at| [at.x, at.y]),
                size: [size.x, size.y],
                priority: tick.priority,
            });
            texts.push(galley);
        }
        // 優先の尺度は軸ごとに違うので、間引きは軸 1 本ずつ。
        let mut kept = Vec::new();
        for n in labels(&items, area) {
            let Some([x, y]) = items[n].at else {
                continue;
            };
            let rect =
                egui::Rect::from_center_size(pos2(x, y), vec2(items[n].size[0], items[n].size[1]));
            if taken.iter().any(|t| t.intersects(rect)) {
                continue;
            }
            tick_texts.push((rect.min, texts[n].clone()));
            kept.push(rect.expand(LABEL_GAP));
        }
        taken.extend(kept);
    }
    // 軸の矢は、目盛りの線の後・目盛りの字の前に描く（幅の端の目盛りの線は原点の辺に乗るので、先に描くと矢の上を灰の線が
    // 通る。目盛りの字は矢の辺のすぐ横に並ぶので、後に描くと字の上を矢が通る）。
    marks.arrows(painter, 1.0);
    for (at, galley) in tick_texts {
        painter.galley(at, galley, FG);
    }
    marks
}

/// 結んだ点の素の行（表ごとに、表の名・行ごとの「列の名: 値」・ほかの行の数）。素の行が無い表は「行なし」。
fn raw_rows(ui: &mut egui::Ui, raw: &[Raw]) {
    if raw.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.separator();
    ui.label(RichText::new(t("space-raw")).strong());
    for table in raw {
        ui.add_space(4.0);
        ui.label(RichText::new(&table.table).strong().size(12.0));
        if table.rows.is_empty() {
            ui.label(mute(&t("space-raw-none")));
        }
        for (k, row) in table.rows.iter().enumerate() {
            if k > 0 {
                ui.add_space(2.0);
            }
            for (name, value) in row {
                let text = t_args(
                    "point-hover-line",
                    &[
                        ("name", name.as_str().into()),
                        ("value", value.as_str().into()),
                    ],
                );
                ui.add(egui::Label::new(RichText::new(text).size(12.0)).wrap());
            }
        }
        if table.more > 0 {
            ui.label(mute(&t_args(
                "space-raw-more",
                &[("rows", table.more.into())],
            )));
        }
    }
}

/// 右の盤の agent type の値の下: docs の要約（青・折り返す）と節への link。無い名は「docs に解説なし」と、頁の頭への link
/// （頁の URL が設定と同じ origin の時だけ）。link は、用語の項の link と同じく、opener を渡さずに新しい tab で開く
/// （[`crate::app::queue_open`]）。
fn agent_detail(ui: &mut egui::Ui, docs: &AgentDocs, name: &str) {
    // docs に無い名の link は、その名の節が在るように読めないよう、頁の頭への字（「解説の頁 ↗」）にする。
    let (summary, url, color, link) = match docs.get(name) {
        Some(doc) => (
            doc.summary.clone(),
            Some(doc.url.as_str()),
            ACCENT,
            t("agent-docs-link"),
        ),
        None => (
            t("agent-docs-none"),
            docs.page(),
            MUTE,
            t("agent-docs-page"),
        ),
    };
    ui.add(egui::Label::new(RichText::new(summary).size(11.5).color(color)).wrap());
    if let Some(url) = url {
        let response = ui
            .add(egui::Link::new(RichText::new(link).size(11.5)))
            .on_hover_text(url);
        if response.clicked() {
            crate::app::queue_open(ui.ctx(), url.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexascope_core::Answer;

    /// 行が 2 つ（点も 2 つ）の答え。
    fn answer() -> Answer {
        let body = serde_json::json!({
            "asOf": null, "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z",
            "truncated": false, "truncatedBy": null,
            "sessions": ["se.1", "tpm.1"], "models": ["m"], "roles": ["se"], "keys": ["t-1"], "agents": ["main"],
            "rows": {
                "t": ["2026-11-01T00:00:00Z", "2026-11-02T00:00:00Z"], "session": [0, 1], "model": [0, 0],
                "role": [0, 0], "key": [0, 0], "agent": [0, 0], "costMicroUsd": [1, 2], "inputTokens": [0, 0],
                "outputTokens": [10, 20], "cacheReadTokens": [0, 0], "cacheWriteTokens": [0, 0], "cacheReadCostMicroUsd": [0, 0], "cacheWriteCostMicroUsd": [0, 0], "outputCostMicroUsd": [0, 0], "inputCostMicroUsd": [0, 0],
                "apiRequestCount": [1, 2], "peakTotalInputTokens": [0, 0]
            }
        });
        serde_json::from_value(body).unwrap()
    }

    #[test]
    fn 読み直しで選んだ点を引き直すと_data_selected_の字も今の答えの名にする() {
        // 同じセッションの id（sessionId）のまま、セッションの名が替わった答え（review-27）。
        let mut before = answer();
        before.session_ids = vec!["id-a".to_owned(), "id-b".to_owned()];
        let mut after = before.clone();
        after.sessions[1] = "tpm.renamed".to_owned();
        let view = View::from_frame(&hexascope_core::usage_frame(&before, None));
        let mut room = Room::new(SpaceSlots::default());
        let chosen = Chosen::of(&view, 1).unwrap();
        assert!(chosen.text().starts_with("tpm.1|"), "{}", chosen.text());
        room.chosen = Some((chosen, 1));
        room.answered(&View::from_frame(&hexascope_core::usage_frame(
            &after, None,
        )));
        let (chosen, i) = room.chosen.clone().expect("同じ id の点を選んだまま");
        assert_eq!(i, 1);
        assert!(
            chosen.text().starts_with("tpm.renamed|"),
            "{}",
            chosen.text()
        );
    }

    #[test]
    fn 点を送り直すのは_答えか割り当てが替わった後の初めの枚だけ() {
        let view = View::from_frame(&hexascope_core::usage_frame(&answer(), None));
        let mut room = Room::new(SpaceSlots::default());
        let fresh = |room: &mut Room| {
            dots(
                &mut room.dots,
                &view,
                &room.slots,
                Lens::default(),
                &[],
                hexascope_core::space::EXTENT,
                &mut room.resend,
            )
            .1
        };
        // 初めの枚は送る。次の枚からは、目を動かしても送らない。
        assert!(fresh(&mut room), "初めの枚");
        assert!(!fresh(&mut room), "2 枚目");
        room.eye.drag(30.0, 10.0);
        room.eye.zoom(50.0, 1.0);
        assert!(!fresh(&mut room), "目を動かした枚");
        // 新しい答え（読み直し・期間の替わり）: 送る。
        room.answered(&view);
        assert!(fresh(&mut room), "新しい答えの後の初めの枚");
        assert!(!fresh(&mut room), "新しい答えの後の 2 枚目");
        // 割り当ての替わり: 送る。
        room.slots.z = "apiRequestCount".to_owned();
        room.reassigned();
        assert!(fresh(&mut room), "割り当てを替えた後の初めの枚");
        assert!(!fresh(&mut room), "割り当てを替えた後の 2 枚目");
        // 箱の辺の替わり（そろえの替わり）: 送る。
        let squeezed = [0.5, 1.0, 0.7];
        let mut resend = false;
        let fresh_in = |room: &mut Room, resend: &mut bool| {
            dots(
                &mut room.dots,
                &view,
                &room.slots,
                Lens::default(),
                &[],
                squeezed,
                resend,
            )
            .1
        };
        assert!(fresh_in(&mut room, &mut resend), "辺が替わった後の初めの枚");
        assert!(!fresh_in(&mut room, &mut resend), "辺が替わった後の 2 枚目");
        assert_eq!(room.dots.as_ref().unwrap().edges, squeezed);
    }

    #[test]
    fn 時刻の無い点の_gpu_の時刻は_どの窓より前で_窓が在れば窓の外に描く() {
        // 時刻の列の無い frame（どの点も時刻が無い）と、使用量の答え（時刻の在る点）。
        let frame = serde_json::json!({
            "protocol": "hexascope/1", "source": {"name": "s"},
            "from": "2026-12-01T00:00:00Z", "to": "2026-12-02T00:00:00Z",
            "fields": [
                {"name": "host", "type": "string", "role": "dimension"},
                {"name": "latency", "type": "number", "role": "measure"}
            ],
            "values": [["a", "b"], [1.0, 2.0]]
        });
        let timeless = View::from_frame(&hexascope_core::Frame::parse(&frame.to_string()).unwrap());
        let lens = Lens {
            base_ms: 1_000,
            window: None,
        };
        let edges = hexascope_core::space::EXTENT;
        let dots = Dots::new(&timeless, &SpaceSlots::default(), lens, &[], edges);
        assert_eq!(dots.t, [f32::MIN; 2]);
        // どの窓の始めの秒よりも前なので、GPU の窓の内外の決め（始めより前は外）で、窓が在れば窓の外に描く
        // （CPU の決め（時刻の無い点は窓の外）と同じ）。
        // 時刻の在る点は、期間の初めからの秒。
        let dots = Dots::new(
            &View::from_frame(&hexascope_core::usage_frame(&answer(), None)),
            &SpaceSlots::default(),
            lens,
            &[],
            edges,
        );
        assert_eq!(dots.t[0], lens.seconds(1_793_491_200_000));
    }

    #[test]
    fn 描き手が無ければ_painter_在れば_gpu() {
        #[derive(Debug)]
        struct Nothing;
        impl Renderer for Nothing {
            fn draw(&mut self, _: &egui::Painter, _: Scene<'_>) {}
        }
        let mut room = Room::new(SpaceSlots::default());
        assert_eq!(room.renderer(), "painter");
        room.renderer = Some(Box::new(Nothing));
        assert_eq!(room.renderer(), "gpu");
    }

    fn aim_at(x: f32, eye: Eye) -> Option<Aim> {
        Some(Aim {
            at: Pos2::new(x, 300.0),
            eye,
            area: Rect::new([0.0, 0.0], [800.0, 600.0]),
            window: None,
        })
    }

    #[test]
    fn 指の下の点を選び直すのは_指か目が動いた枚と_点が替わった枚だけ() {
        let mut memo = None;
        let mut calls = 0;
        let mut hover = |memo: &mut Option<(Aim, Option<usize>)>, now: Option<Aim>, fresh: bool| {
            aim(memo, now, fresh, |a| {
                calls += 1;
                Some(a.at.x as usize)
            })
        };
        let eye = Eye::default();
        assert_eq!(
            hover(&mut memo, aim_at(10.0, eye), false),
            Some(10),
            "初めの枚"
        );
        // 同じ構え: 前の結果を使う（選び直さない）。
        assert_eq!(
            hover(&mut memo, aim_at(10.0, eye), false),
            Some(10),
            "同じ構え"
        );
        assert_eq!(
            hover(&mut memo, aim_at(10.0, eye), false),
            Some(10),
            "同じ構え"
        );
        // 指が動いた・目が動いた・点が替わった: 選び直す。
        assert_eq!(
            hover(&mut memo, aim_at(11.0, eye), false),
            Some(11),
            "指が動いた"
        );
        let mut turned = eye;
        turned.drag(5.0, 0.0);
        assert_eq!(
            hover(&mut memo, aim_at(11.0, turned), false),
            Some(11),
            "目が動いた"
        );
        assert_eq!(
            hover(&mut memo, aim_at(11.0, turned), true),
            Some(11),
            "点が替わった"
        );
        // 指が空間の外: 無い（選ばない）。戻れば選び直す。
        assert_eq!(hover(&mut memo, None, false), None, "指が外");
        assert_eq!(
            hover(&mut memo, aim_at(11.0, turned), false),
            Some(11),
            "指が戻った"
        );
        drop(hover);
        assert_eq!(calls, 5, "選んだのは、初め・指・目・点・戻りの 5 枚だけ");
    }

    #[test]
    fn 矢じりは_線の先の端に_線に沿って置き_写した線が短ければ無い() {
        let from = pos2(10.0, 20.0);
        let to = pos2(110.0, 20.0);
        let [tip, a, b] = head(from, to).unwrap();
        assert_eq!(tip, to, "先は線の端");
        // 根の 2 つの角は、先から線を戻った所の両側。
        for corner in [a, b] {
            assert!((corner.x - (to.x - HEAD_LENGTH)).abs() < 1e-4, "{corner:?}");
            assert!(
                ((corner.y - to.y).abs() - HEAD_HALF).abs() < 1e-4,
                "{corner:?}"
            );
        }
        assert!(a.y != b.y, "両側");
        // 斜めの線でも、根の真ん中は線の上。
        let to = pos2(40.0, 60.0);
        let [_, a, b] = head(from, to).unwrap();
        let mid = pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let along = (to - from).normalized();
        assert!(((mid - from).normalized() - along).length() < 1e-4);
        assert!(((to - mid).length() - HEAD_LENGTH).abs() < 1e-4);
        // 軸の向きに沿って見る時（写した線が矢じりより短い）と、長さの無い線・数でない線は無い。
        assert_eq!(head(from, from + vec2(HEAD_LENGTH, 0.0)), None);
        assert_eq!(head(from, from), None);
        assert_eq!(head(from, pos2(f32::NAN, 0.0)), None);
    }

    #[test]
    fn 字の枠は_向きの先へ_端が離した長さの所に来るよう置く() {
        let size = vec2(40.0, 10.0);
        // 右へ: 中心は 幅の半分 + 離す長さ。
        assert_eq!(
            beyond(pos2(0.0, 0.0), vec2(1.0, 0.0), size, 6.0),
            pos2(26.0, 0.0)
        );
        // 上へ: 高さの半分 + 離す長さ。
        assert_eq!(
            beyond(pos2(0.0, 0.0), vec2(0.0, -1.0), size, 6.0),
            pos2(0.0, -11.0)
        );
    }

    #[test]
    fn 軸の名は_先に置いた名に重なれば矢の向きへずらし_重ならなければ動かさない() {
        let big = Rect::new([-10_000.0, -10_000.0], [10_000.0, 10_000.0]);
        let rect = egui::Rect::from_center_size(pos2(100.0, 100.0), vec2(40.0, 10.0));
        let u = vec2(1.0, 0.0);
        assert_eq!(place(rect, u, &[], big), rect, "重ならない");
        let other = egui::Rect::from_center_size(pos2(110.0, 100.0), vec2(40.0, 10.0));
        let moved = place(rect, u, &[other], big);
        assert!(!moved.intersects(other), "{moved:?}");
        assert_eq!(moved.center().y, 100.0, "矢の向きにだけずらす");
        assert!(moved.center().x > 100.0);
        // どの向きへ限りまでずらしても重なる時は、矢の向きへずらした最後の所。
        let wall = egui::Rect::from_center_size(pos2(100.0, 100.0), vec2(5000.0, 5000.0));
        let last = place(rect, u, &[wall], big);
        assert_eq!(last.center().x, 100.0 + NAME_STEP * NAME_TRIES as f32);
    }

    #[test]
    fn 同じ端に寄せた_2_つの軸の名は重ならない() {
        // 狭い枚で、X と Y の矢の先がどちらも右の端の外に写る時: 矢の向き（右）へずらしても枠の端に戻されるので、横へずらす。
        let area = Rect::new([0.0, 0.0], [400.0, 300.0]);
        let size = vec2(120.0, 16.0);
        let u = vec2(1.0, 0.0);
        let first = place(
            egui::Rect::from_center_size(pos2(450.0, 150.0), size),
            u,
            &[],
            area,
        );
        let second = place(
            egui::Rect::from_center_size(pos2(470.0, 155.0), size),
            u,
            &[first.expand(LABEL_GAP)],
            area,
        );
        assert!(!second.intersects(first), "{first:?}・{second:?}");
        for r in [first, second] {
            assert!(
                r.max.x <= 400.0 - NAME_MARGIN + 0.01 && r.min.y >= 0.0,
                "{r:?}"
            );
        }
    }

    #[test]
    fn 字の枠は_枠の外へはみ出す分だけ内へ寄せ_はみ出さなければ動かさない() {
        let area = Rect::new([0.0, 0.0], [400.0, 300.0]);
        let size = vec2(80.0, 16.0);
        let inside = egui::Rect::from_min_size(pos2(100.0, 100.0), size);
        assert_eq!(within(inside, area), inside, "内なら動かさない");
        // 右の端を越える名（狭い枚の X の名）: 右の端から離した所まで左へ。縦は動かさない。
        let right = egui::Rect::from_min_size(pos2(360.0, 100.0), size);
        let moved = within(right, area);
        assert_eq!(moved.max.x, 400.0 - NAME_MARGIN);
        assert_eq!(moved.min.y, 100.0);
        // 左の上の角の外: 両方の向きに寄せる。
        let corner = egui::Rect::from_min_size(pos2(-30.0, -5.0), size);
        assert_eq!(within(corner, area).min, pos2(NAME_MARGIN, NAME_MARGIN));
        // 枠より広い字は、左の端に合わせる（字の頭が読める）。
        let wide = egui::Rect::from_min_size(pos2(50.0, 100.0), vec2(500.0, 16.0));
        assert_eq!(within(wide, area).min.x, NAME_MARGIN);
    }

    #[test]
    fn 軸の矢の端は_原点から出る辺の正の端() {
        use hexascope_core::space::EXTENT;
        for edges in [EXTENT, [0.5, 1.0, 0.02]] {
            for k in 0..3 {
                let end = axis_end(edges, k);
                for j in 0..3 {
                    let want = if j == k { edges[j] } else { -edges[j] };
                    assert_eq!(end[j], want, "軸 {k} の成分 {j}");
                }
            }
        }
        assert_eq!(origin(EXTENT), hexascope_core::ORIGIN);
    }
}
