//! 画面。上の帯（名・画面の切り替え・期間・読み直す・読めた時刻）・知らせの帯（途中まで・届かない）・
//! 左の盤（最後に触った図の欄の割り当てと凡例）・中央（散布図・空間・表の割り。[`crate::panes`]）・
//! 右の盤（空間が見えている時だけ。選んだ点の中身）・中央の下の時の帯（棒・時の窓・再生）。
//! 空間の画面は [`crate::space`]、時の帯は [`crate::strip`]。
//!
//! 最後に触った図（[`App::screen`]。`data-view`）: 図の枚の中を押す（引く・押して選ぶも）か、その tab を開くと、その図に
//! なる。上の帯の「散布図」「空間」も、その図にして、その tab を開く。左の盤が替えるのは、この図の割り当て。
//! 時の窓の外の点は、どちらの図でも灰で薄く描き、指で選ばない。
//!
//! HTTP を持たない。読めた答え（[`App::loaded`]）と読めなかった訳（[`App::failed`]）と今の時刻（[`App::poll`]）は、
//! 外（wasm の入口か、試験）から渡す。
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, pos2, vec2};
use hexascope_core::{
    Answer, Axis, Bars, Cut, Dim, Eye, Kind, Matcher, RADIUS_MAX, RADIUS_MIN, Spacing, Span, View,
    Window, bars, ramp,
};

use crate::panes::{Layout, Pane};
use crate::space::{Lens, Renderer, Room};
use crate::state::{
    Chosen, Failure, Period, REFRESH_MS, Request, Screen, Slots, SpaceSlots, Spacings, Start,
    Status, scale_id,
};
use crate::strip::{self, Strip};
use crate::table::{self, Sheet};
use crate::theme::{self, ACCENT, BG, CARD, FG, MUTE, NOTICE_BG, NOTICE_FG, OUTSIDE, OUTSIDE_FADE};

/// 色の凡例に出すカテゴリの数（越えた分は「ほか」にまとめる）。
const LEGEND_NAMES: usize = 12;

/// 読めた答え（図にした物と、帯に出す欄）。
#[derive(Debug)]
struct Loaded {
    view: View,
    /// まとめる前の行の数。
    rows: usize,
    /// 途中までなら、その訳。
    cut: Option<Cut>,
    /// castlist が答えた時刻（RFC 3339）。
    as_of: Option<String>,
    /// 答えの期間（読めなければ無く、時の帯も出さない）。
    span: Option<Span>,
    /// 期間を分けた棒の金額（時の帯）。
    bars: Bars,
}

/// 点ごとの、図の上の値（欄の割り当てか答えが替わった時だけ作り直す）。
#[derive(Debug, Default)]
struct Dots {
    /// 描く順（大きい点から。小さい点が、大きい点の下に隠れない）の、点の番号。
    order: Vec<usize>,
    at: Vec<[f64; 2]>,
    color: Vec<Color32>,
    radius: Vec<f32>,
}

impl Dots {
    fn new(view: &View, slots: Slots) -> Self {
        let n = view.len();
        let radius: Vec<f32> = (0..n).map(|i| view.radius(slots.size, i)).collect();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|a, b| radius[*b].total_cmp(&radius[*a]));
        Self {
            order,
            at: (0..n)
                .map(|i| [view.value(slots.x_axis(), i), view.value(slots.y_axis(), i)])
                .collect(),
            color: (0..n)
                .map(|i| theme::color(view.color(slots.color, i)))
                .collect(),
            radius,
        }
    }
}

/// 画面。
#[derive(Debug, Default)]
pub struct App {
    period: Period,
    /// 最後に触った図（左の盤が替える割り当ての図）。
    screen: Screen,
    /// 中央の割り。
    layout: Layout,
    /// 散布図の割り当て。
    slots: Slots,
    /// 空間の画面の状態。
    room: Room,
    /// 前に読めた答え（届かなくなっても、出したままにする）。
    loaded: Option<Loaded>,
    /// いちばん新しい読みが届かなかったなら、その訳。
    failure: Option<Failure>,
    /// 読んでいる間（問いを返してから、答えか訳を渡されるまで）。
    loading: bool,
    /// 読み直しを求められた（「読み直す」・「もう 1 度」・期間の選び替え）。
    wanted: bool,
    /// 前に読み始めた時刻（UNIX の時刻。ミリ秒）。
    asked_at: Option<i64>,
    /// いま読んでいる問いの期間（答えが届いた時に、今の期間と違えば、その答えは捨てる）。
    asked_for: Option<Period>,
    /// 読めた答えの数。図の範囲（寄せた所・動かした所）は、答えごとに初めに戻す。
    generation: u64,
    /// いま出している図の範囲（X の下・X の上・Y の下・Y の上）。
    bounds: Option<[f64; 4]>,
    /// 点ごとの値。無ければ、描く前に作る。
    dots: Option<Dots>,
    /// 時の帯（時の窓と再生）。
    strip: Strip,
    /// 前に [`App::poll`] に渡された時刻（再生は、その差で進める）。
    polled_at: Option<i64>,
    /// 最後の枚で、散布図の指の下に在った点。
    hovered: Option<usize>,
    /// 最後に描いた散布図の、図の座標と画面の写し。
    plotted: Option<egui_plot::PlotTransform>,
    /// 最後に描いた散布図で、選んだ点の枠を描いた所。
    ring: Option<Pos2>,
    /// 絞りの字（表の枚の上の欄と、しまった帯の欄）。
    filter: String,
    /// 絞りの版（絞りの字か答えが替わるたびに進める。表の行を拾い直す）。
    filtered: u64,
    /// 点ごとに、絞りに合うか（今の答えの点の並び）。
    matched: Vec<bool>,
    /// `matched` を引いた絞りの決まり（字を替えても、決まりが同じなら引き直さない）。
    matcher: Option<Matcher>,
    /// 表の枚。
    sheet: Sheet,
}

impl App {
    /// 初めの画面（期間は 31 日・既定の割り当て・まだ何も読んでいない）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 初めの状態（期間と欄の割り当て）を決めて始める画面（まだ何も読んでいない）。
    pub fn starting(start: Start) -> Self {
        Self {
            period: start.period,
            screen: start.screen,
            layout: Layout::new(start.screen),
            slots: start.slots,
            room: Room::new(start.space),
            strip: Strip::starting(start.window, start.play),
            filter: start.filter,
            ..Self::default()
        }
    }

    /// 空間の点の描き手を渡す（wasm の入口が GPU の描き手を渡す）。渡さなければ、点も egui の Painter で描く（native の試験）。
    pub fn with_renderer(mut self, renderer: Box<dyn Renderer>) -> Self {
        self.room.renderer = Some(renderer);
        self
    }

    /// 読んでいた問いが、今の期間の物でなければ真（読んでいる間に、期間を選び替えた）。その答えと訳は捨て、
    /// 今の期間で、すぐに読み直す（選び替えた時に、もう読み直しを求めてある）。
    fn stale(&mut self) -> bool {
        self.loading = false;
        self.asked_for.take() != Some(self.period)
    }

    /// 読めた答えを渡す。読んでいる間に期間を選び替えていたら、前の期間の答えなので、出さない。
    pub fn loaded(&mut self, answer: Answer) {
        if self.stale() {
            return;
        }
        self.failure = None;
        self.dots = None;
        // 図の範囲は、答えごとに初めに戻す（前の答えの範囲のままだと、新しい点が枠の外に出る）。
        self.generation += 1;
        self.bounds = None;
        let view = View::new(&answer);
        // 空間の目は保ち、選んだ点は鍵で引き直す。
        self.room.answered(&view);
        // 時の窓は、時刻のまま新しい期間に収める（初めの答えなら、入口の URL の窓と再生を効かせる）。
        let span = Span::parse(&answer.from, &answer.to);
        self.strip.answered(span);
        self.loaded = Some(Loaded {
            bars: span.map(|s| bars(s, view.points())).unwrap_or_default(),
            view,
            rows: answer.rows.len(),
            cut: answer.truncated_by,
            as_of: answer.as_of,
            span,
        });
        // 新しい答え: 点が替わったので、決まりが同じでも引き直す。
        self.matcher = None;
        self.refilter();
    }

    /// 絞りの字か答えが替わった: 点ごとに合うかを引き直す（名は欄ごとに 1 度だけ引く）。字が替わっても、絞りの決まりが
    /// 前と同じ（前後の空白だけ・合う名が同じ）なら、何もしない。空間は、見せる点を替えて送り直す（位置と色は作り直さない）。
    fn refilter(&mut self) {
        let Some(loaded) = &self.loaded else {
            return;
        };
        let matcher = loaded.view.matcher(&self.filter);
        if self.matcher.as_ref() == Some(&matcher) {
            return;
        }
        self.matched = (0..loaded.view.len())
            .map(|i| matcher.hit(&loaded.view, i))
            .collect();
        self.matcher = Some(matcher);
        self.filtered += 1;
        self.room.refiltered(&self.matched);
    }

    /// 読めなかった訳を渡す。前に読めた行は、出したままにする。読んでいる間に期間を選び替えていたら、
    /// 前の期間の訳なので、出さない。
    pub fn failed(&mut self, why: Failure) {
        if self.stale() {
            return;
        }
        self.failure = Some(why);
    }

    /// 今（UNIX の時刻。ミリ秒）読むべきなら、次に読む問いを返す（返した時から、答えか訳を渡されるまでが「読んでいる間」）。
    /// 読むのは: 初め・「読み直す」か期間の選び替えの後・前に読み始めてから [`crate::REFRESH_MS`] たった時。
    /// 読んでいる間は、読まない。
    ///
    /// 再生している間は、前に渡された時刻からの差だけ、時の窓を進める（画面は自分で時計を読まない）。
    pub fn poll(&mut self, now_ms: i64) -> Option<Request> {
        let elapsed = self.polled_at.map_or(0, |at| now_ms.saturating_sub(at));
        self.polled_at = Some(now_ms);
        if let Some(span) = self.span() {
            self.strip.tick(span, elapsed);
        }
        if self.loading {
            return None;
        }
        let due = self
            .asked_at
            .is_none_or(|asked| now_ms.saturating_sub(asked) >= REFRESH_MS);
        if !self.wanted && !due {
            return None;
        }
        self.wanted = false;
        self.loading = true;
        self.asked_at = Some(now_ms);
        self.asked_for = Some(self.period);
        Some(Request::back(now_ms, self.period.days()))
    }

    /// 読めた答えの期間（読めていない・読めない期間なら無い）。
    fn span(&self) -> Option<Span> {
        self.loaded.as_ref().and_then(|l| l.span)
    }

    /// 時の窓（無ければ無い）。
    pub fn window(&self) -> Option<Window> {
        self.strip.window
    }

    /// 再生しているか。
    pub fn playing(&self) -> bool {
        self.strip.playing
    }

    /// 最後に描いた時の帯の、棒の枠（帯を出していなければ無い）。
    pub fn strip(&self) -> Option<Rect> {
        self.strip.rect
    }

    /// 最後に描いた散布図の、点 `i` の画面の上の位置（試験が、押す所を決める）。散布図を描いていなければ無い。
    pub fn scatter_spot(&self, i: usize) -> Option<Pos2> {
        let [x, y] = *self.dots.as_ref()?.at.get(i)?;
        Some(
            self.plotted?
                .position_from_point(&egui_plot::PlotPoint::new(x, y)),
        )
    }

    /// 最後に描いた散布図で、選んだ点の枠を描いた所（選んだ点の中心）。描いていなければ無い。
    pub fn scatter_ring(&self) -> Option<Pos2> {
        self.ring
    }

    /// 表を、選んだ点の行まで巻いた数（試験が、巻いたかを見る）。
    pub fn table_scrolls(&self) -> u64 {
        self.sheet.scrolls
    }

    /// 表で明るくしている行（選んだ点の、表の上の行の番号。選んだ点が表に無ければ無い）。
    pub fn chosen_row(&self) -> Option<usize> {
        let (_, i) = self.room.chosen.as_ref()?;
        self.sheet.rows.iter().position(|r| r == i)
    }

    /// 最後の枚で、指の下に在った点（今の画面の物。窓の外の点は当たらない）。
    pub fn hovered(&self) -> Option<usize> {
        match self.screen {
            Screen::Scatter => self.hovered,
            Screen::Space => self.room.hovered,
        }
    }

    /// いま出している図の範囲（X の下・X の上・Y の下・Y の上。図の上の座標）。図を出していなければ無い。
    pub fn bounds(&self) -> Option<[f64; 4]> {
        self.bounds
    }

    /// 読んでいる間か。
    pub fn loading(&self) -> bool {
        self.loading
    }

    /// 選んでいる期間。
    pub fn period(&self) -> Period {
        self.period
    }

    /// 最後に触った図（散布図か空間。左の盤が替える割り当ての図）。
    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// 散布図の欄の割り当て。
    pub fn slots(&self) -> Slots {
        self.slots
    }

    /// 空間の欄の割り当て。
    pub fn space_slots(&self) -> SpaceSlots {
        self.room.slots
    }

    /// 空間の目。
    pub fn eye(&self) -> Eye {
        self.room.eye
    }

    /// 最後に描いた空間の、点 `i` の画面の上の位置（写らない点・まだ描いていない点は無い）。
    pub fn spot(&self, i: usize) -> Option<Pos2> {
        self.room.spot(i)
    }

    /// 最後に描いた空間の、点 `i` の深さ（目からの距離の向きの値。写らない点・まだ描いていない点は無い）。
    pub fn depth(&self, i: usize) -> Option<f32> {
        self.room.depth(i)
    }

    /// 今の状態（`data-` の欄に書く物）。
    pub fn status(&self) -> Status {
        let loaded = self.loaded.as_ref();
        let space = self.screen == Screen::Space;
        let slots = if space {
            let s = self.room.slots;
            Slots {
                x: s.x,
                y: s.y,
                color: s.color,
                size: s.size,
                spacing: s.spacing,
            }
        } else {
            self.slots
        };
        // 空間の印（Z 軸・選んだ点・描き手・描いた点）は、空間の枚が見えている時に書く（右の盤と同じ決まり）。
        let seen = self.layout.visible().contains(&Pane::Space);
        Status {
            state: match (loaded, self.failure) {
                (Some(_), _) => "ready",
                // 「もう 1 度」で読んでいる間は、読んでいる側。
                (None, Some(_)) if !self.loading => "error",
                (None, _) => "loading",
            },
            rows: loaded.map_or(0, |l| l.rows),
            points: loaded.map_or(0, |l| l.view.len()),
            view: self.screen.id(),
            x: slots.x.id(),
            y: slots.y.id(),
            color: slots.color.id(),
            size: slots.size.id(),
            truncated: match loaded.and_then(|l| l.cut) {
                Some(Cut::Pages) => "pages",
                Some(Cut::Time) => "time",
                None => "false",
            },
            z: if seen { self.room.slots.z.id() } else { "" },
            x_scale: scale_id(slots.x_axis()),
            y_scale: scale_id(slots.y_axis()),
            z_scale: if seen {
                scale_id(self.room.slots.axes().z)
            } else {
                ""
            },
            selected: self.room.selected(),
            renderer: if seen { self.room.renderer() } else { "" },
            drawn: if seen { self.room.drawn } else { 0 },
            probe: match (seen, self.room.probe) {
                (true, Some(at)) => format!("{:.1},{:.1}", at.x, at.y),
                _ => String::new(),
            },
            probe_outside: match (seen, self.room.probe_outside) {
                (true, Some(at)) => format!("{:.1},{:.1}", at.x, at.y),
                _ => String::new(),
            },
            origin: match (seen, self.room.origin) {
                (true, Some(at)) => format!("{:.1},{:.1}", at.x, at.y),
                _ => String::new(),
            },
            window: self.strip.window.map(|w| w.text()).unwrap_or_default(),
            playing: self.strip.playing,
            inside: loaded.map_or(0, |l| {
                l.view
                    .points()
                    .iter()
                    .zip(&self.matched)
                    .filter(|(p, matched)| {
                        **matched && self.strip.window.is_none_or(|w| w.contains(p.t_ms))
                    })
                    .count()
            }),
            listed: self.sheet.rows.len(),
            filter: self.filter.clone(),
            panes: self.layout.text(),
            sheet: if self.layout.sheet_open() {
                "open"
            } else {
                "shut"
            },
            as_of: loaded.and_then(|l| l.as_of.clone()).unwrap_or_default(),
        }
    }

    /// 画面を描く。
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        // 鍵（Space・Esc）は、部品より先に見る（Esc は、窓が在れば窓を外し、空間の選びには渡さない）。
        // 鍵を画面が取れるか（どの部品にも focus が無く、popup が開いていない）。部品を描く前に見る（開いた選びは、Esc で
        // 同じ枚の内に閉じるので、後で見ると開いていなかったことになる）。
        let free = keys_free(ui);
        if free {
            if let Some(span) = self.span() {
                self.strip.keys(ui, span);
            }
            // 選びを外すのは Esc（どちらの図でも。窓が在れば、時の帯がその Esc を先に取って窓を外す）。
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.room.chosen = None;
            }
        }
        self.top(ui);
        self.notices(ui);
        if let Some(loaded) = &self.loaded {
            // 右の盤（選んだ点）: 選んだ点が在る時と、空間の枚が見えている時（選んでいない時は、選び方の字）。
            if self.room.chosen.is_some() || self.layout.visible().contains(&Pane::Space) {
                self.room.detail(ui, &loaded.view);
            }
            self.side(ui);
        }
        if let Some(loaded) = &self.loaded
            && let Some(span) = loaded.span
        {
            egui::Panel::bottom("strip")
                .exact_size(strip::HEIGHT)
                .frame(
                    egui::Frame::new()
                        .fill(BG)
                        .inner_margin(egui::Margin::symmetric(10, 6)),
                )
                .show(ui, |ui| self.strip.show(ui, span, &loaded.bars));
        }
        self.sheet_bar(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(10.0))
            .show(ui, |ui| self.center(ui));
    }

    /// 上の帯: 名・画面の切り替え（散布図・空間）・期間の選び・「読み直す」・読めた時刻と行の数。
    fn top(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top").exact_size(40.0).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new("hexascope").strong().size(15.0));
                ui.separator();
                for screen in Screen::ALL {
                    if ui
                        .selectable_label(self.screen == screen, screen.label())
                        .clicked()
                    {
                        // その図にして、その tab を開く（tab の箱の中に在れば）。
                        self.screen = screen;
                        self.layout.activate(Pane::of(screen));
                    }
                }
                ui.separator();
                ui.label(mute("期間"));
                for period in Period::ALL {
                    if ui
                        .selectable_label(self.period == period, period.label())
                        .clicked()
                        && self.period != period
                    {
                        self.period = period;
                        self.wanted = true;
                        // 期間を替えたら、時の窓を外し、再生を止める。
                        self.strip.clear();
                    }
                }
                ui.separator();
                if ui
                    .add_enabled(!self.loading, egui::Button::new("読み直す"))
                    .clicked()
                {
                    self.wanted = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(loaded) = &self.loaded {
                        ui.label(mute(&format!(
                            "{} に読めた ・ {} 行 ・ {} 点",
                            clock(loaded.as_of.as_deref()),
                            loaded.rows,
                            loaded.view.len()
                        )));
                    }
                    if self.loading {
                        ui.label(RichText::new("読んでいます").color(ACCENT).size(11.5));
                    }
                });
            });
        });
    }

    /// 知らせの帯: 途中まで・届かない（前に読めた行を出している時）。
    fn notices(&self, ui: &mut egui::Ui) {
        let Some(loaded) = &self.loaded else {
            return;
        };
        let mut lines = Vec::new();
        if let Some(why) = self.failure {
            lines.push(format!(
                "{}（{}）。出しているのは、{} に読めた行です。",
                why.title(),
                why.text(),
                clock(loaded.as_of.as_deref())
            ));
        }
        match loaded.cut {
            Some(Cut::Pages) => lines.push(
                "途中まで: 読む頁の上限で止めました。期間を短くすると、全部を読めます。".to_owned(),
            ),
            Some(Cut::Time) => lines.push(
                "途中まで: castlist を読む時間の上限で止めました。期間を短くするか、少し待って読み直します。"
                    .to_owned(),
            ),
            None => {}
        }
        if lines.is_empty() {
            return;
        }
        egui::Panel::top("notices")
            .frame(egui::Frame::new().fill(NOTICE_BG).inner_margin(8.0))
            .show(ui, |ui| {
                for line in lines {
                    ui.label(RichText::new(line).color(NOTICE_FG));
                }
            });
    }

    /// 左の盤: 今の画面の欄の割り当て（散布図は X 軸・Y 軸・色・大きさ、空間は Z 軸も）と、色と大きさの凡例。
    fn side(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("side").exact_size(236.0).show(ui, |ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("欄の割り当て").strong());
            ui.label(mute("欄を選んで、軸・色・大きさに置く"));
            // 図の枚がどれも見えていなければ（表の tab だけを開いた時）、割り当ては出さない。
            let visible = self.layout.visible();
            if !visible.contains(&Pane::Scatter) && !visible.contains(&Pane::Space) {
                ui.add_space(8.0);
                ui.label(RichText::new(NO_PLOT).strong());
                ui.label(mute("散布図か空間の tab を開くと、ここで欄を選べる"));
                return;
            }
            let screen = self.screen;
            let (color, size) = match screen {
                Screen::Scatter => {
                    let before = self.slots;
                    let s = &mut self.slots;
                    axis_slot(ui, screen, "X 軸", &mut s.x, &mut s.spacing, 0);
                    axis_slot(ui, screen, "Y 軸", &mut s.y, &mut s.spacing, 1);
                    slot(ui, screen, "色", &mut s.color);
                    slot(ui, screen, "大きさ", &mut s.size);
                    if before != self.slots {
                        self.dots = None;
                    }
                    (self.slots.color, self.slots.size)
                }
                Screen::Space => {
                    let before: SpaceSlots = self.room.slots;
                    let s = &mut self.room.slots;
                    axis_slot(ui, screen, "X 軸", &mut s.x, &mut s.spacing, 0);
                    axis_slot(ui, screen, "Y 軸", &mut s.y, &mut s.spacing, 1);
                    axis_slot(ui, screen, "Z 軸", &mut s.z, &mut s.spacing, 2);
                    slot(ui, screen, "色", &mut s.color);
                    slot(ui, screen, "大きさ", &mut s.size);
                    let after = self.room.slots;
                    // 刻み方を前のままにした割り当て（これが前と違えば、欄が替わった）。
                    let same_spacing = SpaceSlots {
                        spacing: before.spacing,
                        ..after
                    };
                    if same_spacing != before {
                        // 空間の欄を替えたら、目は既定に戻す。
                        self.room.reassigned();
                    } else if after != before {
                        // 刻み方だけを替えたら、回した向きは保つ（同じ欄を別の物差しで見比べる）。
                        self.room.respaced();
                    }
                    (self.room.slots.color, self.room.slots.size)
                }
            };
            ui.separator();
            if let Some(loaded) = &self.loaded {
                color_legend(ui, &loaded.view, color);
                ui.add_space(4.0);
                size_legend(ui, &loaded.view, size);
            }
        });
    }

    /// 表の行を拾い直し（答え・窓・絞り・並びが替わった時だけ。行が 0 の答えでも拾い直し、data-listed を 0 にする）、表を
    /// しまっている間は、中央の下に、しまった帯（「表を出す」・絞りの欄・点の数）を出す。帯を出すのは、割りを描く時（読めて
    /// いて、この期間に行が在る時）だけ。時の帯の後・中央の前に描くので、時の帯の上に出る。
    fn sheet_bar(&mut self, ui: &mut egui::Ui) {
        let Some(loaded) = &self.loaded else {
            return;
        };
        self.sheet.refresh(
            &loaded.view,
            self.generation,
            self.strip.window,
            self.filtered,
            &self.matched,
        );
        if loaded.view.is_empty() || self.layout.sheet_open() {
            return;
        }
        let pressed = egui::Panel::bottom("sheet")
            .exact_size(table::BAR_HEIGHT)
            .frame(
                egui::Frame::new()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ui, |ui| {
                table::filter_row(ui, table::OPEN, &mut self.filter, self.sheet.rows.len())
            })
            .inner;
        if pressed.edited {
            self.refilter();
        }
        if pressed.pressed {
            self.layout.show_sheet();
        }
        if pressed.edited || pressed.pressed {
            ui.ctx().request_repaint();
        }
    }

    /// 中央: 散布図か空間。まだ読めていない時・届かない時・行が無い時は、どちらの画面でも、その旨の字。
    fn center(&mut self, ui: &mut egui::Ui) {
        let Some(loaded) = &self.loaded else {
            match self.failure {
                Some(why) if !self.loading => {
                    if unreachable(ui, why) {
                        self.wanted = true;
                    }
                }
                _ => {
                    ui.centered_and_justified(|ui| ui.label("castlist の行を読んでいます…"));
                }
            }
            return;
        };
        let window = self.strip.window;
        if loaded.view.is_empty() {
            ui.centered_and_justified(|ui| ui.label("この期間に、使用量の行は有りません。"));
            return;
        }
        let mut panes = Panes {
            view: &loaded.view,
            slots: self.slots,
            generation: self.generation,
            dots: self
                .dots
                .get_or_insert_with(|| Dots::new(&loaded.view, self.slots)),
            room: &mut self.room,
            lens: Lens {
                base_ms: loaded.span.map_or(0, |s| s.from_ms),
                window,
            },
            bounds: &mut self.bounds,
            plotted: &mut self.plotted,
            ring: &mut self.ring,
            hovered: &mut self.hovered,
            matched: &self.matched,
            sheet: &mut self.sheet,
            filter: &mut self.filter,
            edited: false,
            touched: None,
            shut: false,
        };
        self.layout.tree.ui(&mut panes, ui);
        // 最後に触った図: この枚で、中を押した図か、tab を押した（引き始めた）図。
        let (edited, shut) = (panes.edited, panes.shut);
        if let Some(screen) = panes.touched {
            self.screen = screen;
        }
        // 表の枚で「しまう」を押した（枚を描いている間は木を借りているので、描いた後に当てる）。
        if shut {
            self.layout.shut_sheet(self.screen);
            ui.ctx().request_repaint();
        }
        if edited {
            self.refilter();
        }
    }
}

/// 割りの枚を描く物（egui_tiles の Behavior）。図は今までの描き方のまま、枚の中に描く。
struct Panes<'a> {
    view: &'a View,
    slots: Slots,
    generation: u64,
    dots: &'a Dots,
    room: &'a mut Room,
    lens: Lens,
    bounds: &'a mut Option<[f64; 4]>,
    plotted: &'a mut Option<egui_plot::PlotTransform>,
    ring: &'a mut Option<Pos2>,
    hovered: &'a mut Option<usize>,
    /// 点ごとに、絞りに合うか。
    matched: &'a [bool],
    sheet: &'a mut Sheet,
    filter: &'a mut String,
    /// この枚で、絞りの字を替えた。
    edited: bool,
    /// この枚で、中を押した図。
    touched: Option<Screen>,
    /// この枚で、表の「しまう」を押した。
    shut: bool,
}

impl egui_tiles::Behavior<Pane> for Panes<'_> {
    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        pane.title().into()
    }

    fn pane_ui(
        &mut self,
        ui: &mut egui::Ui,
        _tile_id: egui_tiles::TileId,
        pane: &mut Pane,
    ) -> egui_tiles::UiResponse {
        // 中を押した（引き始め・押して選ぶ・2 度押しも）図を、最後に触った図にする。
        if let Some(screen) = pane.screen()
            && ui.input(|i| i.pointer.any_pressed())
            && ui.rect_contains_pointer(ui.max_rect())
        {
            self.touched = Some(screen);
        }
        egui::Frame::new()
            .inner_margin(8.0)
            .show(ui, |ui| match pane {
                Pane::Scatter => {
                    let drawn = scatter(
                        ui,
                        self.view,
                        self.slots,
                        self.generation,
                        self.dots,
                        self.lens.window,
                        self.matched,
                        &mut self.room.chosen,
                    );
                    *self.bounds = Some(drawn.bounds);
                    *self.hovered = drawn.hovered;
                    *self.plotted = Some(drawn.transform);
                    *self.ring = drawn.ring;
                }
                Pane::Space => self.room.show(ui, self.view, self.lens, self.matched),
                Pane::Table => {
                    let shown = self
                        .sheet
                        .show(ui, self.view, self.filter, &mut self.room.chosen);
                    self.edited |= shown.edited;
                    self.shut |= shown.pressed;
                }
            });
        egui_tiles::UiResponse::None
    }

    /// tab を押した・引き始めた図を、最後に触った図にする（tab が開いた・見えるようになっただけでは替えない。引いている
    /// 間は、指の下の tab が開くため）。
    fn on_tab_button(
        &mut self,
        tiles: &mut egui_tiles::Tiles<Pane>,
        tile_id: egui_tiles::TileId,
        button_response: egui::Response,
    ) -> egui::Response {
        if (button_response.clicked() || button_response.drag_started())
            && let Some(screen) = tiles.get_pane(&tile_id).and_then(|pane| pane.screen())
        {
            self.touched = Some(screen);
        }
        button_response
    }

    fn simplification_options(&self) -> egui_tiles::SimplificationOptions {
        crate::panes::simplification()
    }
}

/// 図の枚がどれも見えていない時の、左の盤の字。
const NO_PLOT: &str = "図が見えていない";

/// 画面が鍵（Space・Esc）を取れるか: どの部品にも focus が無く、popup（選びなど）が開いていない。
pub(crate) fn keys_free(ui: &egui::Ui) -> bool {
    ui.memory(|m| m.focused().is_none()) && !egui::Popup::is_any_open(ui.ctx())
}

/// 控えめな字。
pub(crate) fn mute(text: &str) -> RichText {
    RichText::new(text).color(MUTE).size(11.5)
}

/// 答えの時刻（RFC 3339 の UTC）を、帯に出す字（`YYYY-MM-DD HH:MM UTC`）にする。無ければ「—」。
fn clock(as_of: Option<&str>) -> String {
    match as_of {
        Some(t) => match (t.get(..10), t.get(11..16)) {
            (Some(day), Some(minute)) => format!("{day} {minute} UTC"),
            _ => t.to_owned(),
        },
        None => "—".to_owned(),
    }
}

/// 欄の選び 1 つ（名の字と、その名を持つ選び）。開いた所は、画面ごとに覚える。
fn slot(ui: &mut egui::Ui, screen: Screen, name: &str, dim: &mut Dim) {
    let label = ui.label(RichText::new(name).strong().size(12.5));
    egui::ComboBox::from_id_salt((screen.id(), name))
        .width(200.0)
        // どの欄も、巻かずに見える高さ。
        .height(440.0)
        .selected_text(dim.label())
        .show_ui(ui, |ui| {
            for choice in Dim::ALL {
                ui.selectable_value(dim, choice, choice.label());
            }
        })
        .response
        .labelled_by(label.id);
}

/// 軸の欄の選びと、その下の刻み方の button（「log」「等間隔」。数の欄の時だけ）。欄を選び替えたら、刻み方は欄の既定に戻す。
fn axis_slot(
    ui: &mut egui::Ui,
    screen: Screen,
    name: &str,
    dim: &mut Dim,
    spacing: &mut Spacings,
    k: usize,
) {
    let was = *dim;
    slot(ui, screen, name, dim);
    if *dim != was {
        spacing.clear(k);
    }
    if dim.kind() != Kind::Number {
        return;
    }
    ui.horizontal(|ui| {
        let now = spacing.of(k, *dim);
        for choice in Spacing::ALL {
            let button = egui::Button::selectable(now == choice, choice.label())
                .min_size(egui::vec2(98.0, 0.0));
            if ui
                .add(button)
                .on_hover_text(format!("{name}の刻み方: {}", choice.label()))
                .clicked()
            {
                spacing.set(k, *dim, choice);
            }
        }
    });
}

/// 色の凡例: カテゴリは名と色、ほかは連なる色と両端の字。
fn color_legend(ui: &mut egui::Ui, view: &View, dim: Dim) {
    ui.label(RichText::new(format!("色: {}", dim.label())).strong());
    if dim.kind() == Kind::Category {
        let names = view.categories(dim);
        for (n, name) in names.iter().take(LEGEND_NAMES).enumerate() {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                let color = hexascope_core::PALETTE[n % hexascope_core::PALETTE.len()];
                ui.painter()
                    .circle_filled(rect.center(), 5.0, theme::color(color));
                ui.label(RichText::new(name).size(11.5));
            });
        }
        if names.len() > LEGEND_NAMES {
            ui.label(mute(&format!("ほか {}", names.len() - LEGEND_NAMES)));
        }
    } else {
        const STEPS: usize = 50;
        let (rect, _) = ui.allocate_exact_size(vec2(200.0, 10.0), Sense::hover());
        let step = rect.width() / STEPS as f32;
        for k in 0..STEPS {
            let left = rect.left() + step * k as f32;
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(left, rect.top()), vec2(step + 0.5, rect.height())),
                0.0,
                theme::color(ramp(k as f32 / (STEPS - 1) as f32)),
            );
        }
        let (low, high) = view.ends(dim);
        ui.label(mute(&format!("{low} 〜 {high}")));
    }
}

/// 大きさの凡例: 小さい点と大きい点と、両端の字。
fn size_legend(ui: &mut egui::Ui, view: &View, dim: Dim) {
    ui.label(RichText::new(format!("大きさ: {}", dim.label())).strong());
    let (low, high) = view.ends(dim);
    for (radius, text) in [(RADIUS_MIN, low), (RADIUS_MAX, high)] {
        ui.horizontal(|ui| {
            let (rect, _) =
                ui.allocate_exact_size(vec2(RADIUS_MAX * 2.0, radius * 2.0), Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), radius, MUTE.gamma_multiply(0.6));
            ui.label(mute(&text));
        });
    }
}

/// 初めて開いて届かない時の画面。「もう 1 度」が押されたら真。
fn unreachable(ui: &mut egui::Ui, why: Failure) -> bool {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.3);
        ui.label(RichText::new(why.title()).strong().size(18.0));
        ui.label(RichText::new(why.text()).color(MUTE));
        ui.add_space(8.0);
        ui.button("もう 1 度").clicked()
    })
    .inner
}

/// 散布図の目盛りの字（`range` は、いま見えている座標の幅）。字を書かない目盛り（log の欄の 3・4・6〜9 倍）は空の字。
fn label(
    view: &View,
    axis: Axis,
    mark: egui_plot::GridMark,
    range: &std::ops::RangeInclusive<f64>,
) -> String {
    if view.labelled(axis, mark.value, *range.start(), *range.end()) {
        // 等間隔の数は、目盛りの刻みを書き分けられる細かさまで書く。
        view.tick_by(axis, mark.value, mark.step_size)
    } else {
        String::new()
    }
}

/// 軸の目盛りを置く所。欄が決まった所に置くなら（カテゴリ・時刻・log の欄）それを、ほかは図の既定（10 の刻み）を使う。
fn grid(view: &View, axis: Axis, input: egui_plot::GridInput) -> Vec<egui_plot::GridMark> {
    let (lo, hi) = input.bounds;
    match view.marks(axis, lo, hi) {
        Some(marks) => marks
            .into_iter()
            .map(|m| egui_plot::GridMark {
                value: m.value,
                step_size: m.step,
            })
            .collect(),
        None => egui_plot::log_grid_spacer(10)(input),
    }
}

/// 2D の散布図（egui_plot の軸と操作の上に、点を自分で描く）。点に指を乗せると、その行の中身を小さな枠に出す。
/// 時の窓の外の点は、灰で薄く、窓の内の点の下に描き、指で選ばない。絞りに合わない点（`matched` が偽）は描かず、指で選ばない。
/// 点を押すと、その点を選ぶ（空間と表と同じ選び。押した所の点が無ければ、選びは替えない）。選んだ点には枠を描く。
#[allow(clippy::too_many_arguments)]
fn scatter(
    ui: &mut egui::Ui,
    view: &View,
    slots: Slots,
    generation: u64,
    dots: &Dots,
    window: Option<Window>,
    matched: &[bool],
    chosen: &mut Option<(Chosen, usize)>,
) -> Scattered {
    ui.label(RichText::new(format!("縦: {}", slots.y.label())).color(MUTE));
    let pad = |(lo, hi): (f64, f64)| (lo - (hi - lo) * 0.04, hi + (hi - lo) * 0.06);
    let (ax, ay) = (slots.x_axis(), slots.y_axis());
    let (x, y) = (pad(view.range(ax)), pad(view.range(ay)));
    let below = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
    // 図は、範囲（寄せた所・動かした所）を id ごとに覚え、下の既定の範囲は、覚えが無い初めの 1 度しか効かない。
    // 欄か刻み方か答えが替わったら id を替えて、範囲を初めに戻す（刻み方が替われば座標も替わり、前の範囲は意味を持たない）。
    let id = (
        "scatter",
        ax.dim.id(),
        ax.spacing.id(),
        ay.dim.id(),
        ay.spacing.id(),
    );
    let plot = egui_plot::Plot::new((id, generation))
        .height((ui.available_height() - below).max(80.0))
        .show_background(false)
        .show_x(false)
        .show_y(false)
        .x_axis_formatter(move |mark, range| label(view, ax, mark, range))
        .y_axis_formatter(move |mark, range| label(view, ay, mark, range))
        .default_x_bounds(x.0, x.1)
        .default_y_bounds(y.0, y.1)
        // 目盛りを置く所。カテゴリ・時刻・log の欄は決まった所に置き、等間隔の数の欄は図の既定の刻みに任せる。
        .x_grid_spacer(move |input| grid(view, ax, input))
        .y_grid_spacer(move |input| grid(view, ay, input))
        .show(ui, |_| {});
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(format!("横: {}", slots.x.label())).color(MUTE));
    });

    let frame = *plot.transform.frame();
    let painter = ui.painter_at(frame);
    let pointer = plot.response.hover_pos();
    // 押した所（2 度押しの枚は、範囲を戻すだけで、選びは替えない）。
    let pressed = (plot.response.clicked() && !plot.response.double_clicked())
        .then(|| plot.response.interact_pointer_pos())
        .flatten();
    // 指にいちばん近い点と、押した所にいちばん近い点（番号・距離・画面の上の位置）。
    let mut nearest: Option<(usize, f32, Pos2)> = None;
    let mut hit: Option<(usize, f32, Pos2)> = None;
    // 選んだ点の、画面の上の位置と半径（窓の外の灰の点でも描く。絞りで隠した点には描かない）。
    let mut ring: Option<(Pos2, f32)> = None;
    let chosen_i = chosen.as_ref().map(|(_, i)| *i);
    let mut shapes = Vec::with_capacity(dots.order.len());
    // 窓の外の点（先に描くので、窓の内の点の下になる）。
    let mut faint = Vec::new();
    let points = view.points();
    for &i in &dots.order {
        let [px, py] = dots.at[i];
        let pos = plot
            .transform
            .position_from_point(&egui_plot::PlotPoint::new(px, py));
        if !frame.expand(RADIUS_MAX).contains(pos) {
            continue;
        }
        if !matched.get(i).copied().unwrap_or(false) {
            continue;
        }
        let radius = dots.radius[i];
        if chosen_i == Some(i) {
            ring = Some((pos, radius));
        }
        if !window.is_none_or(|w| w.contains(points[i].t_ms)) {
            faint.push(egui::Shape::circle_filled(
                pos,
                radius,
                OUTSIDE.gamma_multiply(OUTSIDE_FADE),
            ));
            continue;
        }
        shapes.push(egui::Shape::circle_filled(
            pos,
            radius,
            dots.color[i].gamma_multiply(0.55),
        ));
        // 指の下の点と、押した点（窓の内で、絞りに合う点だけ。円から 4 点の内でいちばん近い点）。
        for (at, best) in [(pointer, &mut nearest), (pressed, &mut hit)] {
            if let Some(at) = at {
                let distance = at.distance(pos);
                if distance < radius + 4.0 && best.is_none_or(|(_, d, _)| distance < d) {
                    *best = Some((i, distance, pos));
                }
            }
        }
    }
    painter.extend(faint);
    painter.extend(shapes);
    if let Some((i, _, at)) = hit
        && let Some(key) = Chosen::of(view, i)
    {
        *chosen = Some((key, i));
        ring = Some((at, dots.radius[i]));
        // 表（と右の盤）に効くのは次の枚なので、すぐ描き直す。
        ui.ctx().request_repaint();
    }
    if let Some((at, radius)) = ring {
        painter.circle_stroke(at, radius + 3.0, Stroke::new(2.0, ACCENT));
    }
    if let Some((i, _, pos)) = nearest {
        painter.circle_stroke(pos, dots.radius[i] + 3.0, Stroke::new(2.0, FG));
        tooltip(&painter, frame, pos, view, i);
    }
    let bounds = plot.transform.bounds();
    let (min, max) = (bounds.min(), bounds.max());
    Scattered {
        bounds: [min[0], max[0], min[1], max[1]],
        hovered: nearest.map(|(i, _, _)| i),
        transform: plot.transform,
        ring: ring.map(|(at, _)| at),
    }
}

/// 散布図を描いた結果。
struct Scattered {
    /// いま出している図の範囲（X の下・X の上・Y の下・Y の上）。
    bounds: [f64; 4],
    /// 指の下の点。
    hovered: Option<usize>,
    /// 図の座標と画面の写し。
    transform: egui_plot::PlotTransform,
    /// 選んだ点の枠を描いた所。
    ring: Option<Pos2>,
}

/// 点に指を乗せた時の枠（その行の中身）。図の端では、内に収まる側に出す。散布図と空間で同じ物。
pub(crate) fn tooltip(painter: &egui::Painter, frame: Rect, at: Pos2, view: &View, i: usize) {
    let field = |dim: Dim| view.text(dim, i);
    let text = format!(
        "{}\n{} ・ {}\n{} ・ {} ・ {}\n{} ・ {} 回 ・ 1 回 {}\n入力 {} ・ 出力 {}\ncache 読み {} ・ 書き {}\n文脈 {}",
        field(Dim::Time),
        field(Dim::Model),
        field(Dim::Agent),
        field(Dim::Actor),
        field(Dim::Role),
        field(Dim::Key),
        field(Dim::Cost),
        field(Dim::Turns),
        field(Dim::CostPerResponse),
        field(Dim::InputTokens),
        field(Dim::OutputTokens),
        field(Dim::CacheReadTokens),
        field(Dim::CacheWriteTokens),
        field(Dim::MaxContext),
    );
    let galley = painter.layout_no_wrap(text, FontId::proportional(12.0), FG);
    let margin = vec2(8.0, 6.0);
    let size = galley.size() + margin * 2.0;
    let anchor = if at.x + 18.0 + size.x > frame.right() {
        Align2::RIGHT_BOTTOM.anchor_size(at + vec2(-18.0, -16.0), size)
    } else {
        Align2::LEFT_BOTTOM.anchor_size(at + vec2(18.0, -16.0), size)
    };
    // 上にはみ出す時は、下へずらす。
    let rect = anchor.translate(vec2(0.0, (frame.top() + 4.0 - anchor.top()).max(0.0)));
    painter.rect(
        rect,
        5.0,
        CARD,
        Stroke::new(1.0, ACCENT),
        egui::StrokeKind::Outside,
    );
    painter.galley(rect.min + margin, galley, FG);
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexascope_core::{Answer, Dim};

    /// 行が 1 つの答え（散布図の目盛りは、欄の種類と見えている幅だけで決まる）。
    fn view() -> View {
        let body = serde_json::json!({
            "asOf": null, "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z",
            "truncated": false, "truncatedBy": null, "windows": 1, "castlistCalls": 1,
            "actors": ["se.1"], "models": ["m"], "roles": ["se"], "keys": ["t-1"], "agents": ["main"],
            "rows": {
                "t": ["2026-11-01T00:00:00Z"], "actor": [0], "model": [0], "role": [0], "key": [0], "agent": [0],
                "costMicroUsd": [1000], "inputTokens": [0], "outputTokens": [10], "cacheReadTokens": [0],
                "cacheWriteTokens": [0], "turns": [1], "maxContext": [100]
            }
        });
        View::new(&serde_json::from_value::<Answer>(body).unwrap())
    }

    /// 刻みを知らない目盛り（字の細かさは、ふだんの書き方）。
    fn mark(value: f64) -> egui_plot::GridMark {
        egui_plot::GridMark {
            value,
            step_size: f64::NAN,
        }
    }

    fn input(lo: f64, hi: f64) -> egui_plot::GridInput {
        egui_plot::GridInput {
            bounds: (lo, hi),
            base_step_size: (hi - lo) / 100.0,
        }
    }

    #[test]
    fn 散布図の_log_の軸は_view_の目盛りを使い_字は_1_2_5_倍だけ() {
        let view = view();
        let (lo, hi) = (-3.0, 1.5);
        let marks = grid(&view, Dim::Cost.into(), input(lo, hi));
        let want = view.marks(Dim::Cost, lo, hi).unwrap();
        assert_eq!(
            marks
                .iter()
                .map(|m| (m.value, m.step_size))
                .collect::<Vec<_>>(),
            want.iter().map(|m| (m.value, m.step)).collect::<Vec<_>>()
        );
        let range = lo..=hi;
        assert_eq!(label(&view, Dim::Cost.into(), mark(0.0), &range), "$1");
        assert_eq!(
            label(&view, Dim::Cost.into(), mark(5f64.log10()), &range),
            "$5"
        );
        assert_eq!(
            label(&view, Dim::Cost.into(), mark(3f64.log10()), &range),
            ""
        );
    }

    #[test]
    fn 散布図の等間隔の軸と_狭い_log_の幅は_図の既定の刻みで_字はいつも書く() {
        let view = view();
        // 図の既定の刻み（egui_plot の 10 の刻み）の所と、散布図の目盛りの所。
        let theirs = |lo: f64, hi: f64| -> Vec<f64> {
            egui_plot::log_grid_spacer(10)(input(lo, hi))
                .iter()
                .map(|m| m.value)
                .collect()
        };
        let ours = |dim: Dim, lo: f64, hi: f64| -> Vec<f64> {
            grid(&view, dim.into(), input(lo, hi))
                .iter()
                .map(|m| m.value)
                .collect()
        };
        assert_eq!(
            ours(Dim::MaxContext, 0.0, 200_000.0),
            theirs(0.0, 200_000.0)
        );
        // 2 倍から 2.5 倍の幅（字の出る所が 1 つ）は、log の欄でも図に任せる。
        assert_eq!(ours(Dim::Turns, 0.30, 0.40), theirs(0.30, 0.40));
        let range = 0.30..=0.40;
        assert!(!label(&view, Dim::Turns.into(), mark(0.35), &range).is_empty());
        assert_eq!(
            label(
                &view,
                Dim::MaxContext.into(),
                mark(25_000.0),
                &(0.0..=200_000.0)
            ),
            "25k"
        );
        // 等間隔の金額を $1.00〜$1.10 に寄せた時: 刻み 0.01 の目盛りの字は、刻みまで書く（みな「$1」にならない）。
        let linear = Axis::new(Dim::Cost, Spacing::Linear);
        let fine = egui_plot::GridMark {
            value: 1.01,
            step_size: 0.01,
        };
        assert_eq!(label(&view, linear, fine, &(1.0..=1.1)), "$1.01");
    }
}
