//! 画面。上の帯（名・画面の切り替え・期間・読み直す・読めた時刻）・知らせの帯（途中まで・届かない）・
//! 左の盤（最後に触った図の欄の割り当てと凡例）・中央（散布図・空間・表の割り。[`crate::panes`]）・
//! 右の盤（空間が見えている時だけ。選んだ点の中身）・中央の下の時の帯（棒・時の窓・再生）と、その下の週の数の行
//! （four-keys を読めた時だけ）。
//! 空間の画面は [`crate::space`]、時の帯は [`crate::strip`]、週の数の行は [`crate::weeks`]。
//!
//! 最後に触った図（[`App::screen`]。`data-view`）: 図の枚の中を押す（引く・押して選ぶも）か、その tab を開くと、その図に
//! なる。上の帯の「散布図」「空間」も、その図にして、その tab を開く。左の盤が替えるのは、この図の割り当て。
//! 時の窓の外の点は、どちらの図でも灰で薄く描き、指で選ばない。
//!
//! HTTP を持たない。読めた答え（[`App::loaded`]）と読めなかった訳（[`App::failed`]）と今の時刻（[`App::poll`]）は、
//! 外（wasm の入口か、試験）から渡す。
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, pos2, vec2};
use hexascope_core::align::{self, Note};
use hexascope_core::{
    AgentDocs, Answer, Axis, Bars, Cut, Dim, Eye, Issues, Kind, Matcher, RADIUS_MAX, RADIUS_MIN,
    Spacing, Span, Unit, View, WeekTotal, Window, bars, issues, ramp, weeks,
};

use crate::i18n::{self, Lang, t, t_args};
use crate::issue_pane::{self, IssuePane};
use crate::panes::{Layout, Pane};
use crate::space::{Lens, Renderer, Room};
use crate::state::{
    Aligned, Aligns, Chosen, Config, Docs, Failure, FourKeysRead, FourKeysState, IssueSlots,
    Period, Points, REFRESH_MS, Request, Screen, Slots, SpaceSlots, Spacings, Start, Status,
    letters, scale_id, task_link,
};
use crate::strip::{self, Strip};
use crate::table::{self, Sheet};
use crate::theme::{self, ACCENT, BG, CARD, FG, MUTE, NOTICE_BG, NOTICE_FG, OUTSIDE, OUTSIDE_FADE};
use crate::weeks;

/// 色の凡例に出すカテゴリの数（越えた分は「ほか」にまとめる）。
const LEGEND_NAMES: usize = 12;

/// 読めた答え（図にした物と、帯に出す欄）。
#[derive(Debug)]
struct Loaded {
    /// 読めた答え（課題の点は、four-keys の答えと、この答えの行の額から組む）。
    answer: Answer,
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
    /// 画面の言語（上の帯の右の切り替え。描く前に [`i18n::set`] で置く）。
    lang: Lang,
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
    /// 上の帯の、名（hexascope）の後ろから「読み直す」までの幅（前の枚で量った物。狭い窓で名を落とすかを決める）。
    top_rest: f32,
    /// 手伝いの種類の解説（roster の docs から、開いている間だけ読む。hexascope は持たない）。
    docs: Docs,
    /// 解説を読み始めたか（開いて初めの 1 度）。
    docs_asked: bool,
    /// 解説の読み直しを求められた（「読み直す」・「もう 1 度」）。読んでいる間に求められたら、届いてから読む。
    docs_wanted: bool,
    /// 解説を読んでいる間（[`App::docs_request`] が真を返してから、[`App::docs_loaded`] を渡されるまで）。この間は新しい
    /// 読みを始めない（答えが前後して、古い答えが新しい答えを上書きしないため）。
    docs_loading: bool,
    /// 選んだ点の種類（four-keys を読めていなければ、使用量の点を出す）。
    points: Points,
    /// four-keys の読み（`/api/four-keys`。開いている間だけ持つ）。
    four_keys: FourKeysRead,
    /// callboard への link の頭（`/api/config` の `callboardLink`）。
    callboard: Option<String>,
    /// 課題の点（行と four-keys の答えの両方を読めた時だけ在る）。
    issues: Option<Issues>,
    /// 課題の点を組み直した数（課題の散布図の範囲は、組み直すたびに初めに戻す）。
    issued: u64,
    /// 課題の散布図の割り当て。
    issue_slots: IssueSlots,
    /// 課題の点の選びと、最後に描いた散布図。
    issue_pane: IssuePane,
    /// 週の数の行を、記した物だけで描く（左の盤の「記した物だけ」・URL の `recorded=1`）。
    recorded: bool,
    /// 週の数（four-keys の答えを読めた時だけ在る。週の数の行に出す）。
    weeks: Option<Vec<WeekTotal>>,
    /// 最後の枚で描いた週の数の行の枠（描いていなければ無い）。
    weeks_rect: Option<Rect>,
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
            points: start.points,
            recorded: start.recorded,
            ..Self::default()
        }
    }

    /// 画面の言語を決める（wasm の入口が、`boot.js` の決めた `<html lang>` を渡す。渡さなければ日本語）。
    pub fn with_lang(mut self, lang: Lang) -> Self {
        self.lang = lang;
        self
    }

    /// 今の画面の言語。
    pub fn lang(&self) -> Lang {
        self.lang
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
            as_of: answer.as_of.clone(),
            span,
            answer,
        });
        self.reissue();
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

    /// 解説（手伝いの種類の docs）を今読み始めるべきなら真（開いて初めの 1 度と、「読み直す」・「もう 1 度」の後）。
    /// 真を返した時から、[`App::docs_loaded`] を渡されるまでが読んでいる間（前に読めた表は、その間も出したまま）。
    /// 読んでいる間は偽（読み直しの求めは残し、届いた後に読む）。
    pub fn docs_request(&mut self) -> bool {
        if self.docs_loading || (self.docs_asked && !self.docs_wanted) {
            return false;
        }
        self.docs_asked = true;
        self.docs_wanted = false;
        self.docs_loading = true;
        if self.docs.table().is_none() {
            self.docs = Docs::Loading;
        }
        true
    }

    /// 解説の読みの結果を渡す（設定が無ければ [`Docs::Off`]、読めなければ [`Docs::Failed`]。読み直しで読めなかった時は、
    /// 前に読めた表を捨てる（docs が消した・替えた物を出し続けない））。
    pub fn docs_loaded(&mut self, docs: Docs) {
        self.docs_loading = false;
        self.docs = docs;
    }

    /// `/api/config` の答えを渡す（読めなければ `None`。前に分かった設定を残す）。four-keys の設定が真なら、行と同じ
    /// 期間で four-keys を読む。課題の点は、four-keys の状態か答えが替わった時だけ組み直す（読み直しのたびに設定が
    /// 届いても、課題の散布図の範囲を戻さない）。
    pub fn configured(&mut self, config: Option<Config>) {
        if let Some(config) = &config {
            self.callboard = config.callboard_link.clone();
        }
        if self.four_keys.configured(config.map(|c| c.four_keys)) {
            self.reissue();
        }
    }

    /// four-keys を今読むべきなら、その問い（[`Request::four_keys_path`] を読む）。返した時から
    /// [`App::four_keys_loaded`] を渡されるまでが読んでいる間。
    pub fn four_keys_request(&mut self) -> Option<Request> {
        self.four_keys.request()
    }

    /// four-keys の読みの結果を渡す。
    pub fn four_keys_loaded(&mut self, result: Result<hexascope_core::FourKeys, Failure>) {
        if self.four_keys.loaded(result) {
            self.reissue();
        }
    }

    /// 行か four-keys の答えが替わった: 週の数（four-keys の答えだけから組み、答えの期間で描く）と、課題の点を組み直す。
    /// どちらも、2 つの答えのどちらかが無いか、期間（from・to）が違えば無い（期間を替えた後は、両方が新しい期間で届くまで
    /// 読んでいる扱い。時の帯の下に前の期間の週を出さない）。選んだ課題は Key で引き直す。
    fn reissue(&mut self) {
        self.weeks = None;
        self.issues = None;
        let (Some(loaded), Some(four_keys)) = (&self.loaded, self.four_keys.answer()) else {
            return;
        };
        // 期間は同じ問いの from・to の字を両方に使うので、字で比べる。
        if (&loaded.answer.from, &loaded.answer.to) != (&four_keys.from, &four_keys.to) {
            return;
        }
        self.weeks = Some(weeks(four_keys));
        let issues = issues(&loaded.answer, four_keys);
        self.issue_pane.answered(&issues);
        self.issues = Some(issues);
        self.issued += 1;
    }

    /// 課題の点を出しているなら、その点（点の種類が「課題」で、課題の点を組めた時）。
    fn issue_points(&self) -> Option<&Issues> {
        self.issues
            .as_ref()
            .filter(|_| self.points == Points::Issues)
    }

    /// 最後の枚に描いた課題の散布図の、課題 `key` の点の画面の上の位置（その枚に描いていなければ無い）。
    pub fn issue_spot(&self, key: &str) -> Option<Pos2> {
        self.issue_pane.spot(self.issue_points()?, key)
    }

    /// 選んだ課題の、callboard の課題の筋への link（選んでいなければ無い）。
    pub fn issue_link(&self) -> Option<String> {
        let key = self.issue_pane.chosen.as_deref()?;
        Some(task_link(self.callboard.as_deref()?, key))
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
        let request = Request::back(now_ms, self.period.days());
        // four-keys も、同じ期間で読む（設定が真の時だけ）。
        self.four_keys.asked(&request);
        Some(request)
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

    /// 最後に描いた散布図の、図の箱（画面の点の単位。範囲 [`App::bounds`] が写る所）。描いていなければ無い。
    pub fn scatter_frame(&self) -> Option<Rect> {
        self.plotted.map(|t| *t.frame())
    }

    /// 今の画面の、そろえの今（見せるチェック・効いている軸・状態）。答えが無ければ、空の答えで決める。
    pub fn aligned(&self) -> Aligned {
        let empty = View::default();
        let view = self.loaded.as_ref().map_or(&empty, |l| &l.view);
        match self.screen {
            Screen::Scatter => self.slots.align.resolve(view, &self.slots.axes()),
            Screen::Space => self
                .room
                .slots
                .align
                .resolve(view, &self.room.slots.axes().axes()),
        }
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

    /// 最後に描いた空間の、箱の半分の幅（X・Y・Z。そろえた軸は 1 単位が同じ長さ）。まだ描いていなければ無い。
    pub fn space_edges(&self) -> Option<[f32; 3]> {
        self.room.edges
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
                align: s.align,
            }
        } else {
            self.slots
        };
        // 空間の印（Z 軸・選んだ点・描き手・描いた点）は、空間の枚が見えている時に書く（右の盤と同じ決まり）。課題の点を
        // 出している間は、空間を描かない。
        let issue_points = self.issue_points();
        let seen = self.layout.visible().contains(&Pane::Space) && issue_points.is_none();
        let aligned = self.aligned();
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
            align: letters(&aligned.on),
            align_note: aligned.note.id(),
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
            lang: self.lang.id(),
            docs: self.docs.id(),
            kind: if issue_points.is_some() {
                Points::Issues.id()
            } else {
                Points::Usage.id()
            },
            four_keys: self.four_keys.state.id(),
            issues: self.issues.as_ref().map_or(0, |i| i.points.len()),
            issue: self.issue_pane.chosen.clone().unwrap_or_default(),
            issue_link: issue_points
                .and_then(|_| self.issue_link())
                .unwrap_or_default(),
            issue_probe: match issue_points.and(self.issue_pane.first_spot()) {
                Some(at) => format!("{:.1},{:.1}", at.x, at.y),
                None => String::new(),
            },
            weeks: self.week_totals().map_or(0, <[WeekTotal]>::len),
            recorded: self.recorded,
            inferred: self
                .week_totals()
                .map_or(0, |w| weeks::inferred(w, self.recorded)),
        }
    }

    /// 週の数の行に出す週（行と four-keys の答えの両方を同じ期間で読めて、行の答えに期間が在る時だけ。行の時の帯の下に
    /// 出す）。
    fn week_totals(&self) -> Option<&[WeekTotal]> {
        self.span()?;
        self.weeks.as_deref()
    }

    /// 最後に描いた週の数の行の枠（画面の点の単位。出していなければ無い）。
    pub fn weeks_row(&self) -> Option<Rect> {
        self.weeks_rect
    }

    /// 画面を描く。
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        // この枚の字は、この画面の言語で引く。
        i18n::set(self.lang);
        // 鍵（Space・Esc）は、部品より先に見る（Esc は、窓が在れば窓を外し、空間の選びには渡さない）。
        // 鍵を画面が取れるか（どの部品にも focus が無く、popup が開いていない）。部品を描く前に見る（開いた選びは、Esc で
        // 同じ枚の内に閉じるので、後で見ると開いていなかったことになる）。
        let free = keys_free(ui);
        if free {
            if let Some(span) = self.span() {
                self.strip.keys(ui, span);
            }
            // 選びを外すのは Esc（どちらの図でも。窓が在れば、時の帯がその Esc を先に取って窓を外す）。外すのは、出している
            // 点の種類の選びだけ。
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                if self.issue_points().is_some() {
                    self.issue_pane.chosen = None;
                } else {
                    self.room.chosen = None;
                }
            }
        }
        self.top(ui);
        self.notices(ui);
        self.weeks_rect = None;
        // 課題の散布図の点の位置は、この枚に描いた時だけ持つ（表の tab だけの枚に、前に描いた位置を残さない）。
        self.issue_pane.unseen();
        if let Some(loaded) = &self.loaded {
            // 右の盤（選んだ点）: 選んだ点が在る時と、空間の枚が見えている時（選んでいない時は、選び方の字）。課題の点では、
            // 選んだ課題が在る時だけ。
            if let Some(issues) = self.issue_points() {
                if self.issue_pane.chosen.is_some() {
                    issue_pane::detail(ui, issues, &self.issue_pane, self.callboard.as_deref());
                }
            } else if self.room.chosen.is_some() || self.layout.visible().contains(&Pane::Space) {
                self.room.detail(ui, &loaded.view, self.docs.table());
            }
            self.side(ui);
        }
        if let Some(loaded) = &self.loaded
            && let Some(span) = loaded.span
        {
            // 週の数の行は、時の帯の下に別に足す（先に足した下の盤ほど下になる。時の帯の高さは替えない）。
            if let Some(weeks) = &self.weeks {
                let recorded = self.recorded;
                let row = egui::Panel::bottom("weeks")
                    .exact_size(weeks::HEIGHT)
                    .frame(
                        egui::Frame::new()
                            .fill(BG)
                            .inner_margin(egui::Margin::symmetric(10, 5)),
                    )
                    .show(ui, |ui| weeks::show(ui, weeks, recorded));
                self.weeks_rect = Some(row.response.rect);
            }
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
                // 名は、窓が狭くて、名を置くと言語の切り替え（今の言語でない名だけの形）が入らない時は落とす（画面の部品と
                // 言語の切り替えを先に残す）。名の後ろの幅は前の枚で量った物（名を落としても替わらないので、1 枚で落ち着く）。
                let name = RichText::new("hexascope").strong().size(15.0);
                let others: Vec<Lang> = Lang::ALL.into_iter().filter(|l| *l != self.lang).collect();
                let spacing = ui.spacing().item_spacing.x;
                let named = text_width(ui, &name) + spacing + SEPARATOR + spacing;
                if named + self.top_rest + switch_width(ui, &others) <= ui.available_width() {
                    ui.label(name);
                    ui.separator();
                }
                let rest = ui.cursor().min.x;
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
                ui.label(mute(&t("top-period")));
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
                    .add_enabled(!self.loading, egui::Button::new(t("top-reload")))
                    .clicked()
                {
                    self.wanted = true;
                    self.docs_wanted = true;
                }
                let measured = ui.cursor().min.x - rest;
                if measured != self.top_rest {
                    // 名を出すかの決めは、この幅を次の枚で使う。替わった枚は描き直させ、1 枚で落ち着かせる。
                    self.top_rest = measured;
                    ui.ctx().request_repaint();
                }
                // 言語の切り替え: 右の端に、言語の名をみな並べる。入らなければ、今の言語でない名だけ（押すとその言語）。
                // それも入らなければ、右に寄せず「読み直す」の後ろに並べる（左の部品に重ねない。窓の外へ出る分は切れる）。
                let room = ui.available_width();
                let langs = if switch_width(ui, &Lang::ALL) <= room {
                    Lang::ALL.to_vec()
                } else {
                    others
                };
                if switch_width(ui, &langs) > room {
                    ui.separator();
                    self.languages(ui, langs.iter().copied());
                    // 読んでいる印は、入りきれば、この窓でも出す（数は出さない）。
                    if self.loading {
                        let text = RichText::new(t("top-loading")).color(ACCENT).size(11.5);
                        if fits(ui, &text) {
                            ui.label(text);
                        }
                    }
                    return;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // 右から左へ置くので、English・日本語の順に置く。
                    self.languages(ui, langs.iter().rev().copied());
                    ui.separator();
                    // 読んでいる印は、数より先に置く（狭い窓でも、読み直している間の印を数に譲らない）。
                    if self.loading {
                        let text = RichText::new(t("top-loading")).color(ACCENT).size(11.5);
                        if fits(ui, &text) {
                            ui.label(text);
                        }
                    }
                    // 読めた時刻と数は、左の部品（「読み直す」まで）との間に入りきる字だけを出す（狭い窓では、時刻を
                    // 落として数だけ、それも入らなければ出さない。左の部品に重ねない）。
                    if let Some(loaded) = &self.loaded {
                        let (rows, points) = (loaded.rows, loaded.view.len());
                        let time = clock(loaded.as_of.as_deref());
                        let texts = [
                            t_args(
                                "top-read-at",
                                &[
                                    ("time", time.into()),
                                    ("rows", rows.into()),
                                    ("points", points.into()),
                                ],
                            ),
                            t_args(
                                "top-counts",
                                &[("rows", rows.into()), ("points", points.into())],
                            ),
                        ];
                        if let Some(text) =
                            texts.into_iter().map(|t| mute(&t)).find(|t| fits(ui, t))
                        {
                            ui.label(text);
                        }
                    }
                });
            });
        });
    }

    /// 言語の切り替えの名を、`langs` の順に置く。押すと、この枚の残りの字からその言語で引く（読み直さない。割り当て・
    /// 選んだ点・目・時の窓は保つ）。
    fn languages(&mut self, ui: &mut egui::Ui, langs: impl Iterator<Item = Lang>) {
        for lang in langs {
            if ui
                .selectable_label(self.lang == lang, lang.name())
                .clicked()
            {
                self.lang = lang;
                i18n::set(lang);
            }
        }
    }

    /// 知らせの帯: 途中まで・届かない（前に読めた行を出している時）。
    fn notices(&self, ui: &mut egui::Ui) {
        let Some(loaded) = &self.loaded else {
            return;
        };
        let mut lines = Vec::new();
        if let Some(why) = self.failure {
            lines.push(t_args(
                "notice-failure",
                &[
                    ("title", why.title().into()),
                    ("text", why.text().into()),
                    ("time", clock(loaded.as_of.as_deref()).into()),
                ],
            ));
        }
        match loaded.cut {
            Some(Cut::Pages) => lines.push(t("notice-cut-pages")),
            Some(Cut::Time) => lines.push(t("notice-cut-time")),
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
            self.kinds(ui);
            ui.add_space(4.0);
            ui.label(RichText::new(t("side-fields")).strong());
            ui.label(mute(&t("side-fields-hint")));
            // 図の枚がどれも見えていなければ（表の tab だけを開いた時）、割り当ては出さない。
            let visible = self.layout.visible();
            let plot = visible.contains(&Pane::Scatter) || visible.contains(&Pane::Space);
            if !plot {
                ui.add_space(8.0);
                ui.label(RichText::new(t("side-no-plot")).strong());
                ui.label(mute(&t("side-no-plot-hint")));
            }
            if let Some(issues) = &self.issues
                && self.points == Points::Issues
            {
                // four-keys の答えの変更が上限で切れたら、その印（課題の変更の数とリードタイムが少なく出る）。切れた印と
                // 注は、表だけの時も出す（表の数にも掛かる）。
                let truncated = self.four_keys.answer().is_some_and(|a| a.truncated);
                let slots = plot.then_some(&mut self.issue_slots);
                issue_pane::side(ui, slots, issues, truncated);
                return;
            }
            if !plot {
                return;
            }
            let screen = self.screen;
            let empty = View::default();
            let view = self.loaded.as_ref().map_or(&empty, |l| &l.view);
            let (color, size) = match screen {
                Screen::Scatter => {
                    let before = self.slots;
                    let s = &mut self.slots;
                    axis_slot(ui, screen, "x", &t("slot-x"), &mut s.x, &mut s.spacing, 0);
                    axis_slot(ui, screen, "y", &t("slot-y"), &mut s.y, &mut s.spacing, 1);
                    // 軸の欄を選び替えたら、そろえる軸のチェックは既定に戻す。
                    if (s.x, s.y) != (before.x, before.y) {
                        s.align.clear();
                    }
                    let axes = s.axes();
                    align_box(ui, &mut s.align, view, &axes);
                    slot(ui, screen, "color", &t("slot-color"), &mut s.color);
                    slot(ui, screen, "size", &t("slot-size"), &mut s.size);
                    // 点の値は、そろえには依らない。
                    if (Slots {
                        align: before.align,
                        ..self.slots
                    }) != before
                    {
                        self.dots = None;
                    }
                    (self.slots.color, self.slots.size)
                }
                Screen::Space => {
                    let before: SpaceSlots = self.room.slots;
                    let s = &mut self.room.slots;
                    axis_slot(ui, screen, "x", &t("slot-x"), &mut s.x, &mut s.spacing, 0);
                    axis_slot(ui, screen, "y", &t("slot-y"), &mut s.y, &mut s.spacing, 1);
                    axis_slot(ui, screen, "z", &t("slot-z"), &mut s.z, &mut s.spacing, 2);
                    if (s.x, s.y, s.z) != (before.x, before.y, before.z) {
                        s.align.clear();
                    }
                    let axes = s.axes().axes();
                    align_box(ui, &mut s.align, view, &axes);
                    slot(ui, screen, "color", &t("slot-color"), &mut s.color);
                    slot(ui, screen, "size", &t("slot-size"), &mut s.size);
                    let after = self.room.slots;
                    // 刻み方とそろえを前のままにした割り当て（これが前と違えば、欄が替わった）。
                    let same_spacing = SpaceSlots {
                        spacing: before.spacing,
                        align: before.align,
                        ..after
                    };
                    if same_spacing != before {
                        // 空間の欄を替えたら、目は既定に戻す。
                        self.room.reassigned();
                    } else if after != before {
                        // 刻み方かそろえだけを替えたら、回した向きは保つ（同じ欄を別の物差しで見比べる）。
                        self.room.respaced();
                    }
                    (self.room.slots.color, self.room.slots.size)
                }
            };
            ui.separator();
            if let Some(loaded) = &self.loaded {
                color_legend(ui, &loaded.view, color, self.docs.table());
                ui.add_space(4.0);
                size_legend(ui, &loaded.view, size);
            }
        });
    }

    /// 左の盤の頭: 点の種類の切り替え（使用量・課題）。課題は、four-keys を読めた時だけ押せる（押せない時は、訳を出す）。
    fn kinds(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(t("side-points")).strong());
        let ready = self.issues.is_some();
        let now = if ready { self.points } else { Points::Usage };
        ui.horizontal(|ui| {
            for (points, label) in [
                (Points::Usage, t("points-usage")),
                (Points::Issues, t("points-issues")),
            ] {
                let enabled = points == Points::Usage || ready;
                if ui
                    .add_enabled(enabled, egui::Button::selectable(now == points, label))
                    .clicked()
                {
                    self.points = points;
                }
            }
        });
        let why = match &self.four_keys.state {
            FourKeysState::Off => Some(t("issues-off")),
            // 答えは在るが、課題の点を組めない（行と four-keys の答えの期間がまだ揃わない）間も、読んでいる。
            FourKeysState::Loading => Some(t("issues-loading")),
            FourKeysState::Ready(_) if !ready => Some(t("issues-loading")),
            FourKeysState::Failed(why) => {
                Some(t_args("issues-failed", &[("text", why.text().into())]))
            }
            _ => None,
        };
        if let Some(why) = why {
            ui.label(mute(&why));
        }
        // 週の数の行を、記した物だけで描く（週の数の行を出す時だけ）。課題の点には効かない（その注）。
        if self.week_totals().is_some() {
            ui.checkbox(&mut self.recorded, t("side-recorded"));
            ui.label(mute(&t("side-recorded-note")));
        }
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
        // 課題の点: 「表を出す」と課題の数だけ（絞りは使用量の点の物）。
        if let Some(count) = self.issue_points().map(|i| i.points.len()) {
            let pressed = egui::Panel::bottom("sheet")
                .exact_size(table::BAR_HEIGHT)
                .frame(
                    egui::Frame::new()
                        .fill(BG)
                        .inner_margin(egui::Margin::symmetric(10, 4)),
                )
                .show(ui, |ui| issue_pane::bar(ui, &table::open(), count))
                .inner;
            if pressed {
                self.layout.show_sheet();
                ui.ctx().request_repaint();
            }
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
                table::filter_row(ui, &table::open(), &mut self.filter, self.sheet.rows.len())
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
                        self.docs_wanted = true;
                    }
                }
                _ => {
                    ui.centered_and_justified(|ui| ui.label(t("center-loading")));
                }
            }
            return;
        };
        let window = self.strip.window;
        if loaded.view.is_empty() {
            ui.centered_and_justified(|ui| ui.label(t("center-empty")));
            return;
        }
        let aligned = self
            .slots
            .align
            .resolve(&loaded.view, &self.slots.axes())
            .on
            .iter()
            .all(|on| *on);
        let issues = self
            .issues
            .as_ref()
            .filter(|_| self.points == Points::Issues)
            .map(|issues| IssueView {
                issues,
                slots: self.issue_slots,
                generation: self.issued,
                pane: &mut self.issue_pane,
            });
        let mut panes = Panes {
            issues,
            view: &loaded.view,
            docs: self.docs.table(),
            slots: self.slots,
            aligned,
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

/// 課題の点を出す時に、枚が描く物。
struct IssueView<'a> {
    issues: &'a Issues,
    slots: IssueSlots,
    generation: u64,
    pane: &'a mut IssuePane,
}

/// 割りの枚を描く物（egui_tiles の Behavior）。図は今までの描き方のまま、枚の中に描く。
struct Panes<'a> {
    /// 課題の点を出しているなら、その点（散布図と表は課題の点、空間はその訳）。
    issues: Option<IssueView<'a>>,
    view: &'a View,
    /// 手伝いの種類の解説（読めた時だけ）。
    docs: Option<&'a AgentDocs>,
    slots: Slots,
    /// 散布図の X と Y をそろえているか。
    aligned: bool,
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
        if let Some(issues) = &mut self.issues {
            egui::Frame::new()
                .inner_margin(8.0)
                .show(ui, |ui| match pane {
                    Pane::Scatter => issue_pane::scatter(
                        ui,
                        issues.issues,
                        issues.slots,
                        issues.generation,
                        issues.pane,
                    ),
                    Pane::Space => {
                        ui.centered_and_justified(|ui| ui.label(t("issues-space")));
                    }
                    Pane::Table => {
                        self.shut |=
                            issue_pane::table(ui, issues.issues, issues.pane, &table::shut());
                    }
                });
            return egui_tiles::UiResponse::None;
        }
        egui::Frame::new()
            .inner_margin(8.0)
            .show(ui, |ui| match pane {
                Pane::Scatter => {
                    let drawn = scatter(
                        ui,
                        self.view,
                        self.docs,
                        self.slots,
                        self.aligned,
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
                Pane::Space => self
                    .room
                    .show(ui, self.view, self.docs, self.lens, self.matched),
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

/// 画面が鍵（Space・Esc）を取れるか: どの部品にも focus が無く、popup（選びなど）が開いていない。
pub(crate) fn keys_free(ui: &egui::Ui) -> bool {
    ui.memory(|m| m.focused().is_none()) && !egui::Popup::is_any_open(ui.ctx())
}

/// 字 `text` が、今の行の残りの幅に 1 行で入りきるか（前後の間も見込む）。入りきらない字を出さない所で使う。
pub(crate) fn fits(ui: &egui::Ui, text: &RichText) -> bool {
    fits_within(ui, text, ui.available_width())
}

/// 字 `text` が、幅 `room` に 1 行で入りきるか（前後の間も見込む）。折り返す行（`horizontal_wrapped`）では
/// `available_width` が行の残りでなく行の幅を返すので、残りを自分で量って渡す。
pub(crate) fn fits_within(ui: &egui::Ui, text: &RichText, room: f32) -> bool {
    text_width(ui, text) + ui.spacing().item_spacing.x * 2.0 <= room
}

/// 字を折らずに組んだ時の幅。
pub(crate) fn text_width(ui: &egui::Ui, text: &RichText) -> f32 {
    egui::WidgetText::from(text.clone())
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        )
        .size()
        .x
}

/// 上の帯の言語の切り替え（区切りと、`langs` の名の選び）の幅。部品の間に `item_spacing` を足し、[`fits`] と同じく
/// 終わりに 1 つ余らせる。
fn switch_width(ui: &egui::Ui, langs: &[Lang]) -> f32 {
    let spacing = ui.spacing();
    let names: f32 = langs
        .iter()
        .map(|l| {
            text_width(ui, &RichText::new(l.name()))
                + spacing.button_padding.x * 2.0
                + spacing.item_spacing.x
        })
        .sum();
    names + SEPARATOR + spacing.item_spacing.x * 2.0
}

/// 区切りの線の幅（線の両側の空きを含む。egui の `Separator` の既定）。
const SEPARATOR: f32 = 6.0;

/// 控えめな字。
pub(crate) fn mute(text: &str) -> RichText {
    RichText::new(text).color(MUTE).size(11.5)
}

/// 答えの時刻（RFC 3339 の UTC）を、帯に出す字（`YYYY-MM-DD HH:MM UTC`）にする。無ければ「—」。
pub(crate) fn clock(as_of: Option<&str>) -> String {
    match as_of {
        Some(t) => match (t.get(..10), t.get(11..16)) {
            (Some(day), Some(minute)) => format!("{day} {minute} UTC"),
            _ => t.to_owned(),
        },
        None => "—".to_owned(),
    }
}

/// 欄の選び 1 つ（名の字と、その名を持つ選び）。開いた所は、画面ごとに覚える（覚える鍵は `id`。言語に依らない）。
///
/// 一覧は、欄を単位で 3 つの列に分けて並べる（時刻と名・金額・量）。1 列に 18 の欄を並べると、ブラウザでは 1 行が 31 点
/// ほどあり、一覧の高さ（窓の下の端まで）に収まらずに巻いた。列に分けると 6 行ほどで、どの窓でも巻かない。
fn slot(ui: &mut egui::Ui, screen: Screen, id: &str, name: &str, dim: &mut Dim) {
    let label = ui.label(RichText::new(name).strong().size(12.5));
    egui::ComboBox::from_id_salt((screen.id(), id))
        .width(200.0)
        .height(440.0)
        .selected_text(i18n::dim(*dim))
        .show_ui(ui, |ui| {
            ui.horizontal_top(|ui| {
                for (k, group) in DIM_GROUPS.iter().enumerate() {
                    if k > 0 {
                        ui.separator();
                    }
                    ui.vertical(|ui| {
                        for choice in Dim::ALL.into_iter().filter(|d| group(d.unit())) {
                            ui.selectable_value(dim, choice, i18n::dim(choice));
                        }
                    });
                }
            });
        })
        .response
        .labelled_by(label.id);
}

/// 欄の一覧の列（欄の単位で分ける）: 時刻と名（単位無し）・金額（USD）・量（トークンと回）。どの欄も、どれか 1 つに入る。
const DIM_GROUPS: [fn(Option<Unit>) -> bool; 3] = [
    |u| u.is_none(),
    |u| u == Some(Unit::Usd),
    |u| matches!(u, Some(Unit::Tokens | Unit::Turns)),
];

/// 軸の欄の選びと、その下の刻み方の button（「log」「等間隔」。数の欄の時だけ）。欄を選び替えたら、刻み方は欄の既定に戻す。
fn axis_slot(
    ui: &mut egui::Ui,
    screen: Screen,
    id: &str,
    name: &str,
    dim: &mut Dim,
    spacing: &mut Spacings,
    k: usize,
) {
    let was = *dim;
    slot(ui, screen, id, name, dim);
    if *dim != was {
        spacing.clear(k);
    }
    if dim.kind() != Kind::Number {
        return;
    }
    ui.horizontal(|ui| {
        let now = spacing.of(k, *dim);
        for choice in Spacing::ALL {
            let button = egui::Button::selectable(now == choice, i18n::spacing(choice))
                .min_size(egui::vec2(98.0, 0.0));
            if ui
                .add(button)
                .on_hover_text(t_args(
                    "slot-spacing-hover",
                    &[
                        ("slot", name.into()),
                        ("spacing", i18n::spacing(choice).into()),
                    ],
                ))
                .clicked()
            {
                spacing.set(k, *dim, choice);
            }
        }
    });
}

/// 軸の大文字の字（X・Y・Z の順）。
const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];

/// 「同じ尺度にそろえる軸」の題・軸ごとのチェック（そろえられない軸は灰にし、指を乗せると訳）・状態の 1 行。
/// チェックを押すと、その画面は人の選びを保つ（[`Aligns::set`]）。
fn align_box(ui: &mut egui::Ui, align: &mut Aligns, view: &View, axes: &[Axis]) {
    ui.add_space(4.0);
    ui.label(RichText::new(t("align-title")).strong().size(12.5));
    let now = align.resolve(view, axes);
    let can = align::eligible(axes);
    ui.horizontal(|ui| {
        for (k, name) in AXIS_NAMES.iter().take(axes.len()).enumerate() {
            let mut on = now.checks[k];
            let response = ui.add_enabled(can[k], egui::Checkbox::new(&mut on, *name));
            let response = match align::why_not(axes, k) {
                Some(why) => response.on_disabled_hover_text(i18n::unaligned(why)),
                None => response.on_hover_text(t_args("align-hover", &[("axis", (*name).into())])),
            };
            if response.changed() {
                align.set(&now.checks, k, on);
            }
        }
    });
    ui.label(mute(&note_text(view, axes, &now)));
}

/// そろえの状態の 1 行の字。
fn note_text(view: &View, axes: &[Axis], now: &Aligned) -> String {
    let names = |on: bool| -> Vec<&str> {
        AXIS_NAMES
            .iter()
            .zip(&now.on)
            .take(axes.len())
            .filter(|(_, o)| **o == on)
            .map(|(n, _)| *n)
            .collect()
    };
    match now.note {
        Note::Aligned => {
            let on = names(true);
            let ones = vec!["1"; on.len()];
            let mut text = format!("{} = {}", on.join(" : "), ones.join(" : "));
            for off in names(false) {
                text.push_str(&t_args("align-stretched", &[("axis", off.into())]));
            }
            // 人が潰れる軸をそろえた時は、潰れていることも書く。
            let widths: Vec<f64> = axes.iter().map(|a| align::width(view, *a)).collect();
            let top = (0..axes.len())
                .filter(|&k| now.on[k])
                .map(|k| widths[k])
                .fold(0.0, f64::max);
            let mut squashed_tokens = false;
            for k in (0..axes.len()).filter(|&k| now.on[k]) {
                let ratio = widths[k] / top;
                if top > 0.0 && ratio < align::SQUASH {
                    text.push_str(&t_args(
                        "align-squashed",
                        &[
                            ("axis", AXIS_NAMES[k].into()),
                            ("ratio", fraction(ratio).into()),
                        ],
                    ));
                    squashed_tokens |= priced(axes[k].dim);
                }
            }
            // 値段の付くトークンの軸が潰れた時は、長さのほかに、金額への効きの見え方も変わることを書く（そろうのはトークンの量で、
            // 1 トークンの値段は欄で違う。cache の書きは読みよりずっと高いのに、潰れた書きの軸の上では点がほとんど動かない）。
            if squashed_tokens {
                text.push('\n');
                text.push_str(&t("align-squashed-price"));
            }
            text
        }
        Note::Free => t("align-free"),
        Note::Squashed { axis, ratio } => t_args(
            "align-squash-free",
            &[
                ("axis", AXIS_NAMES.get(axis).copied().unwrap_or("?").into()),
                ("ratio", fraction(ratio).into()),
            ],
        ),
        Note::Unavailable => t("align-none"),
    }
}

/// 1 トークンごとに値段の付く欄（入力・出力・cache の読み・cache の書き）。文脈の長さもトークンを数えるが、値段は付かない。
fn priced(dim: Dim) -> bool {
    matches!(
        dim,
        Dim::InputTokens | Dim::OutputTokens | Dim::CacheReadTokens | Dim::CacheWriteTokens
    )
}

/// 1 より小さい比を `1/500` の形にする（分母は頭の 1 桁に切り上げる。潰れの限り 1/20 より狭い 1/23 を「1/20」と
/// 書かず「1/30」と書く）。
fn fraction(ratio: f64) -> String {
    if !(ratio.is_finite() && ratio > 0.0) {
        return "0".to_owned();
    }
    let n = 1.0 / ratio;
    let power = 10f64.powf(n.log10().floor());
    // 割り算の丸めの余裕（5.000000001 を 6 に切り上げない）。
    let rounded = (n / power - 1e-9).ceil() * power;
    format!("1/{rounded:.0}")
}

/// 色の凡例: カテゴリは名と色、ほかは連なる色と両端の字。
fn color_legend(ui: &mut egui::Ui, view: &View, dim: Dim, docs: Option<&AgentDocs>) {
    ui.label(RichText::new(t_args("legend-color", &[("dim", i18n::dim(dim).into())])).strong());
    if dim.kind() == Kind::Category {
        let names = view.categories(dim);
        for (n, name) in names.iter().take(LEGEND_NAMES).enumerate() {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                let color = hexascope_core::PALETTE[n % hexascope_core::PALETTE.len()];
                ui.painter()
                    .circle_filled(rect.center(), 5.0, theme::color(color));
                let label = ui.label(RichText::new(i18n::name(name)).size(11.5));
                // 手伝いの種類の名に指を乗せると、docs の要約（無い名は「docs に解説なし」）。
                if dim == Dim::Agent
                    && let Some(docs) = docs
                {
                    label.on_hover_text(agent_doc_line(docs, name));
                }
            });
        }
        if names.len() > LEGEND_NAMES {
            ui.label(mute(&t_args(
                "legend-more",
                &[("count", (names.len() - LEGEND_NAMES).into())],
            )));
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
        ui.label(mute(&t_args(
            "legend-range",
            &[("low", low.into()), ("high", high.into())],
        )));
    }
}

/// 大きさの凡例: 小さい点と大きい点と、両端の字。
fn size_legend(ui: &mut egui::Ui, view: &View, dim: Dim) {
    ui.label(RichText::new(t_args("legend-size", &[("dim", i18n::dim(dim).into())])).strong());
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
        ui.button(t("retry")).clicked()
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
        // カテゴリの名の無い印は、その言語の字にする（数・時刻の字は、そのまま）。
        i18n::name(&view.tick_by(axis, mark.value, mark.step_size))
    } else {
        String::new()
    }
}

/// 散布図の目盛りの字の間の限り（画面の点の単位。横・縦）。egui_plot は、目盛りの間が 60・20 点以下だと字を描かず、
/// 80・30 点までは薄く描く（濃くなりきるのは 80・30 点から）ので、刻みは、間がこれ以上になる物から選ぶ。
const LABEL_SPACING: [f32; 2] = [80.0, 30.0];

/// 散布図の格子の線の間の限り（egui_plot の既定と同じ値。目盛りを置く所が受ける刻みの元は、1 点あたりの値のこの倍）。
const GRID_MIN: f32 = 8.0;

/// 等間隔の数の軸の目盛りの刻み: 1 点あたりの値 `per_point` で、目盛りの間が `min` 点以上になる、いちばん細かい
/// 1・2・5 の刻み（`min` は [`LABEL_SPACING`]。字が濃くなりきる間）。
fn even_tick(per_point: f64, min: f32) -> f64 {
    align::step_at_least(per_point * f64::from(min))
}

/// 刻み `step` の倍数の所の目盛り（10 倍の刻みの倍数の所は、太い線にするため、10 倍の刻みで渡す）。多すぎる時は無い。
fn even_grid(lo: f64, hi: f64, step: f64) -> Option<Vec<egui_plot::GridMark>> {
    if !(lo.is_finite() && hi.is_finite() && lo < hi && step.is_finite() && step > 0.0) {
        return None;
    }
    // 割り算の丸めの余裕（0.7 / 0.1 = 6.999… を 7 と読み、端の目盛りを落とさない。芯の目盛りと同じ）。
    const SLACK: f64 = 1e-9;
    let (first, last) = ((lo / step - SLACK).ceil(), (hi / step + SLACK).floor());
    if last - first > 1000.0 {
        return None;
    }
    let mut marks = Vec::new();
    let mut n = first;
    while n <= last {
        let thick = (n / 10.0).fract() == 0.0;
        marks.push(egui_plot::GridMark {
            value: n * step,
            step_size: if thick { step * 10.0 } else { step },
        });
        n += 1.0;
    }
    Some(marks)
}

/// 軸の目盛りを置く所。欄が決まった所に置くなら（カテゴリ・時刻・log の欄）それを使う。等間隔の数の欄は、目盛りの間が
/// `min` 点より広くなるいちばん細かい 1・2・5 の刻み（[`even_tick`]）の所だけに置く（字もその刻みに付き、軸の名の
/// 「1 マス」と同じ）。ほか（狭い log の幅など）は図の既定（10 の刻み）。
fn grid(
    view: &View,
    axis: Axis,
    input: egui_plot::GridInput,
    min: f32,
) -> Vec<egui_plot::GridMark> {
    let (lo, hi) = input.bounds;
    if let Some(marks) = view.marks(axis, lo, hi) {
        return marks
            .into_iter()
            .map(|m| egui_plot::GridMark {
                value: m.value,
                step_size: m.step,
            })
            .collect();
    }
    if axis.dim.kind() == Kind::Number && !axis.log() {
        let per_point = input.base_step_size / f64::from(GRID_MIN);
        if let Some(marks) = even_grid(lo, hi, even_tick(per_point, min)) {
            return marks;
        }
    }
    egui_plot::log_grid_spacer(10)(input)
}

/// 軸の「1 マス」の値の字（`lo`・`hi` は見えている座標の幅、`even` は等間隔の数の軸の刻み）。等間隔の数は刻みの値
/// （金額は `$0.5` の形）、log の数は、見えている幅が 1 桁以上で 10 倍ごとに目盛りを置く時だけ「10 倍」、時刻は太い線の
/// 暦の刻み（6 時間・1 日・1 週・1 か月）。カテゴリと、上に当たらない幅は無い。
pub(crate) fn unit(view: &View, axis: Axis, lo: f64, hi: f64, even: Option<f64>) -> Option<String> {
    match axis.dim.kind() {
        Kind::Category => None,
        Kind::Time => {
            let step = view
                .marks(axis, lo, hi)?
                .iter()
                .map(|m| m.step)
                .fold(0.0, f64::max);
            const HOUR: f64 = 3600.0;
            let text = if step >= 30.0 * 24.0 * HOUR {
                t("unit-month")
            } else if step >= 7.0 * 24.0 * HOUR {
                t("unit-week")
            } else if step >= 24.0 * HOUR {
                t("unit-day")
            } else if step >= 6.0 * HOUR {
                t("unit-six-hours")
            } else {
                return None;
            };
            Some(text)
        }
        Kind::Number if axis.log() => {
            (hi - lo >= 1.0 && view.marks(axis, lo, hi).is_some()).then(|| t("unit-tenfold"))
        }
        Kind::Number => even.map(|step| view.tick_by(axis, step, step)),
    }
}

/// 散布図の軸の名（`横: 回の数　1 マス = 100` の形。「1 マス」の字が無ければ名だけ）。
fn axis_name(side: &str, dim: Dim, unit: Option<String>) -> String {
    match unit {
        Some(unit) => t_args(
            "axis-name-cell",
            &[
                ("side", side.into()),
                ("dim", i18n::dim(dim).into()),
                ("unit", unit.into()),
            ],
        ),
        None => t_args(
            "axis-name",
            &[("side", side.into()), ("dim", i18n::dim(dim).into())],
        ),
    }
}

/// 10 の冪 `10^n` の字（`n` が 6 までは数字、ほかは `1e{n}`）。
fn power_text(n: i32) -> String {
    if n <= 6 {
        10u64.pow(n.unsigned_abs()).to_string()
    } else {
        format!("1e{n}")
    }
}

/// 比の線の字（`k` は縦 = 横 × 10^k の k）: `1 : 1`・`× 10`・`× 1/100` の形。
fn ratio_text(k: i32) -> String {
    match k {
        0 => "1 : 1".to_owned(),
        k if k > 0 => format!("× {}", power_text(k)),
        k => format!("× 1/{}", power_text(-k)),
    }
}

/// 比の線（log どうしをそろえた時）: 縦 = 横 × 10^k の斜めの線を、点の比（log10 の縦 − 横）の下と上を 1 桁ずつ広げた
/// 内で、見えている範囲に入る k ごとに薄い点線で引き、上か右の端に字（前の字と重なる字は落とす）。点の下に描く（点を
/// 隠さない）。線が多すぎる幅では引かない。`ks` は点の比の下と上（点が無ければ無い）。
fn ratio_lines(
    painter: &egui::Painter,
    transform: &egui_plot::PlotTransform,
    ks: Option<(f64, f64)>,
) {
    let Some((k_lo, k_hi)) = ks else {
        return;
    };
    let b = transform.bounds();
    let (x0, x1, y0, y1) = (b.min()[0], b.max()[0], b.min()[1], b.max()[1]);
    let first = (y0 - x1).ceil().max((k_lo - 1.0).floor());
    let last = (y1 - x0).floor().min((k_hi + 1.0).ceil());
    if !(first.is_finite() && last.is_finite()) || last - first > 40.0 {
        return;
    }
    let color = MUTE.gamma_multiply(0.5);
    let stroke = Stroke::new(1.0, color);
    // 書いた字の枠（重なる字は落とす）。
    let mut placed: Vec<egui::Rect> = Vec::new();
    let mut k = first;
    while k <= last {
        let (from, to) = ((y0 - k).max(x0), (y1 - k).min(x1));
        if from < to {
            let at = |x: f64| transform.position_from_point(&egui_plot::PlotPoint::new(x, x + k));
            let (a, b) = (at(from), at(to));
            painter.extend(egui::Shape::dashed_line(&[a, b], stroke, 4.0, 4.0));
            let galley =
                painter.layout_no_wrap(ratio_text(k as i32), FontId::proportional(11.0), color);
            let rect = Align2::RIGHT_TOP
                .anchor_size(b + vec2(-4.0, 4.0), galley.size())
                .expand(2.0);
            if placed.iter().all(|r| !r.intersects(rect)) {
                painter.galley(rect.shrink(2.0).min, galley, color);
                placed.push(rect);
            }
        }
        k += 1.0;
    }
}

/// 2D の散布図（egui_plot の軸と操作の上に、点を自分で描く）。点に指を乗せると、その行の中身を小さな枠に出す。
/// 時の窓の外の点は、灰で薄く、窓の内の点の下に描き、指で選ばない。絞りに合わない点（`matched` が偽）は描かず、指で選ばない。
/// 点を押すと、その点を選ぶ（空間と表と同じ選び。押した所の点が無ければ、選びは替えない）。選んだ点には枠を描く。
/// `aligned` なら X と Y をそろえる（1 単位（log は 1 桁）が縦横で同じ長さ。範囲を広げて比を合わせる）。
#[allow(clippy::too_many_arguments)]
fn scatter(
    ui: &mut egui::Ui,
    view: &View,
    docs: Option<&AgentDocs>,
    slots: Slots,
    aligned: bool,
    generation: u64,
    dots: &Dots,
    window: Option<Window>,
    matched: &[bool],
    chosen: &mut Option<(Chosen, usize)>,
) -> Scattered {
    // 縦の軸の名の置き場（字は「1 マス」の刻みが決まる図の後に書く）。
    let name_height = ui.text_style_height(&egui::TextStyle::Body);
    let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), name_height), Sense::hover());
    let pad = |(lo, hi): (f64, f64)| (lo - (hi - lo) * 0.04, hi + (hi - lo) * 0.06);
    let (ax, ay) = (slots.x_axis(), slots.y_axis());
    let (x, y) = (pad(view.range(ax)), pad(view.range(ay)));
    let below = name_height + ui.spacing().item_spacing.y;
    // 目盛りの字の間の限り。そろえた等間隔の軸どうしは、1 点あたりの値が同じなので、横の限りを両方に使い、刻みを 1 つにする。
    let [x_min, y_min] = if aligned {
        [LABEL_SPACING[0]; 2]
    } else {
        LABEL_SPACING
    };
    // 図は、範囲（寄せた所・動かした所）を id ごとに覚え、下の既定の範囲は、覚えが無い初めの 1 度しか効かない。
    // 欄か刻み方かそろえか答えが替わったら id を替えて、範囲を初めに戻す（刻み方が替われば座標も替わり、前の範囲は意味を持たない）。
    let id = (
        "scatter",
        ax.dim.id(),
        ax.spacing.id(),
        ay.dim.id(),
        ay.spacing.id(),
        aligned,
    );
    let plot = egui_plot::Plot::new((id, generation))
        .height((ui.available_height() - below).max(80.0))
        .show_background(false)
        .show_x(false)
        .show_y(false)
        .grid_spacing(egui::Rangef::new(GRID_MIN, 300.0))
        .x_axis_formatter(move |mark, range| label(view, ax, mark, range))
        .y_axis_formatter(move |mark, range| label(view, ay, mark, range))
        // 目盛りを置く所。カテゴリ・時刻・log の欄は決まった所に、等間隔の数の欄は字の付く刻みの所だけに置く。
        .x_grid_spacer(move |input| grid(view, ax, input, x_min))
        .y_grid_spacer(move |input| grid(view, ay, input, y_min));
    let plot = if aligned {
        // そろえる時は、範囲を広げて比を合わせる道（既定の範囲で渡すと、egui_plot は Y の幅を縮めて合わせ、点が切れる）。
        plot.data_aspect(1.0)
            .auto_bounds(true)
            .include_x(x.0)
            .include_x(x.1)
            .include_y(y.0)
            .include_y(y.1)
            .set_margin_fraction(egui::Vec2::ZERO)
    } else {
        plot.default_x_bounds(x.0, x.1).default_y_bounds(y.0, y.1)
    };
    let plot = plot.show(ui, |_| {});
    // 軸の名と「1 マス」の値（見えている範囲と図の箱の大きさから、目盛りと同じ決まりで刻みを出す）。
    let (bounds, per_point) = (plot.transform.bounds(), plot.transform.dvalue_dpos());
    let units = [(ax, 0, x_min), (ay, 1, y_min)].map(|(axis, k, min)| {
        let even = even_tick(per_point[k].abs(), min);
        unit(view, axis, bounds.min()[k], bounds.max()[k], Some(even))
    });
    let [x_unit, y_unit] = units;
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(axis_name(&t("axis-side-x"), slots.x, x_unit)).color(MUTE));
    });
    // 縦の軸の名は、図の上に空けておいた所の左に書く（今までの置き場と同じ）。
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(top)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| ui.label(RichText::new(axis_name(&t("axis-side-y"), slots.y, y_unit)).color(MUTE)),
    );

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
    // 比の線は、log どうしをそろえた時だけ（点の下に描く）。
    if aligned && ax.log() && ay.log() {
        // 点の比（log10 の縦 − 横）の下と上。
        let ks = (0..points.len())
            .map(|i| view.value(ay, i) - view.value(ax, i))
            .filter(|k| k.is_finite())
            .fold(None, |acc: Option<(f64, f64)>, k| {
                Some(acc.map_or((k, k), |(lo, hi)| (lo.min(k), hi.max(k))))
            });
        ratio_lines(&painter, &plot.transform, ks);
    }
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
        tooltip(&painter, frame, pos, view, docs, i);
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
pub(crate) fn tooltip(
    painter: &egui::Painter,
    frame: Rect,
    at: Pos2,
    view: &View,
    docs: Option<&AgentDocs>,
    i: usize,
) {
    let text = hover_text(view, i);
    let margin = BUBBLE_MARGIN;
    // 要約の行だけが長くなりうる（docs は 60 字まで、core は 200 字まで許す）。ほかの行の幅で折り返し、それが枚より
    // 広ければ、枚の幅で折り返す（吹き出しが枚の外に出ない）。
    let plain = painter
        .layout_no_wrap(text.clone(), FontId::proportional(12.0), FG)
        .size()
        .x;
    let galley = painter.layout_job(hover_job(
        &text,
        docs.map(|d| d.get(&view.text(Dim::Agent, i))),
        hover_wrap(plain, frame.width() - margin.x * 2.0 - 8.0),
    ));
    bubble(painter, frame, at, galley);
}

/// 吹き出しの枠の内の余白。
const BUBBLE_MARGIN: egui::Vec2 = vec2(8.0, 6.0);

/// 点 `at` の吹き出し（組んだ字 `galley`）を描く。点の右上に出し、枚の右の端を越えるなら左上に返し、上と左にはみ出す分は
/// 内へずらす。散布図・空間・課題の点で同じ物。
pub(crate) fn bubble(
    painter: &egui::Painter,
    frame: Rect,
    at: Pos2,
    galley: std::sync::Arc<egui::Galley>,
) {
    let margin = BUBBLE_MARGIN;
    let size = galley.size() + margin * 2.0;
    let anchor = if at.x + 18.0 + size.x > frame.right() {
        Align2::RIGHT_BOTTOM.anchor_size(at + vec2(-18.0, -16.0), size)
    } else {
        Align2::LEFT_BOTTOM.anchor_size(at + vec2(18.0, -16.0), size)
    };
    // 上にはみ出す時は、下へずらす。左へ返して左にはみ出す時（枚より広い吹き出し。日本語は字が広い）は、右へずらす。
    let rect = anchor.translate(vec2(
        (frame.left() + 4.0 - anchor.left()).max(0.0),
        (frame.top() + 4.0 - anchor.top()).max(0.0),
    ));
    painter.rect(
        rect,
        5.0,
        CARD,
        Stroke::new(1.0, ACCENT),
        egui::StrokeKind::Outside,
    );
    painter.galley(rect.min + margin, galley, FG);
}

/// 吹き出しの折り返しの幅の下限（要約が、短い行に合わせて細く折れすぎない）。
const HOVER_WRAP_MIN: f32 = 240.0;

/// 吹き出しの折り返しの幅: ほかの行のいちばん長い幅（`plain`。[`HOVER_WRAP_MIN`] より狭ければ、それ）。枚の内の幅（`room`）より
/// 広ければ、枚の内の幅（それも下限より狭くはしない）。
fn hover_wrap(plain: f32, room: f32) -> f32 {
    plain.max(HOVER_WRAP_MIN).min(room.max(HOVER_WRAP_MIN))
}

/// 点の吹き出しの字（`point-hover` の訳に、点 `i` の欄の字を差し込んだ物）。
fn hover_text(view: &View, i: usize) -> String {
    let field = |dim: Dim| i18n::field(view, dim, i).into();
    t_args(
        "point-hover",
        &[
            ("time", field(Dim::Time)),
            ("model", field(Dim::Model)),
            ("agent", field(Dim::Agent)),
            ("actor", field(Dim::Actor)),
            ("role", field(Dim::Role)),
            ("key", field(Dim::Key)),
            ("cost", field(Dim::Cost)),
            ("turns", field(Dim::Turns)),
            ("cost-per-response", field(Dim::CostPerResponse)),
            ("input", field(Dim::InputTokens)),
            ("output", field(Dim::OutputTokens)),
            ("cache-read", field(Dim::CacheReadTokens)),
            ("cache-write", field(Dim::CacheWriteTokens)),
            ("cost-cache-read", field(Dim::CacheReadCost)),
            ("cost-cache-write", field(Dim::CacheWriteCost)),
            ("cost-output", field(Dim::OutputCost)),
            ("cost-input", field(Dim::InputCost)),
            ("context", field(Dim::MaxContext)),
        ],
    )
}

/// 凡例の hover の 1 行: 手伝いの種類 `name` の docs の要約か、「docs に解説なし」。
fn agent_doc_line(docs: &AgentDocs, name: &str) -> String {
    docs.get(name)
        .map_or_else(|| t("agent-docs-none"), |doc| doc.summary.clone())
}

/// 点の吹き出しの字の組み: `point-hover` の字に、解説の行を足す。解説の行は、2 行目（「モデル ・ 手伝いの種類」。
/// `point-hover` の訳の並び。ja.ftl・en.ftl とも同じ）の下に、`└ <要約>`（青）か `└ docs に解説なし`（薄字）で入れる。
/// `doc` が `None` なら解説を読めていない（設定が無い・読めない）ので、足さない。字は `wrap` の幅で折り返す（[`hover_wrap`]）。
fn hover_job(
    text: &str,
    doc: Option<Option<&hexascope_core::AgentDoc>>,
    wrap: f32,
) -> egui::text::LayoutJob {
    let font = FontId::proportional(12.0);
    let format = |color: Color32| egui::TextFormat::simple(font.clone(), color);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap;
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            job.append("\n", 0.0, format(FG));
        }
        job.append(line, 0.0, format(FG));
        if n == 1
            && let Some(doc) = doc
        {
            let (line, color) = match doc {
                Some(doc) => (doc.summary.clone(), ACCENT),
                None => (t("agent-docs-none"), MUTE),
            };
            job.append(&format!("\n└ {line}"), 0.0, format(color));
        }
    }
    job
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
            "actors": ["se.1"], "models": ["m"], "roles": ["se"], "keys": ["t-1"], "agents": ["main"], "withoutCosts": 0,
            "rows": {
                "t": ["2026-11-01T00:00:00Z"], "actor": [0], "model": [0], "role": [0], "key": [0], "agent": [0],
                "costMicroUsd": [1000], "inputTokens": [0], "outputTokens": [10], "cacheReadTokens": [0],
                "cacheWriteTokens": [0], "cacheReadCostMicroUsd": [0], "cacheWriteCostMicroUsd": [0], "outputCostMicroUsd": [0], "inputCostMicroUsd": [0], "turns": [1], "maxContext": [100]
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
        let marks = grid(&view, Dim::Cost.into(), input(lo, hi), LABEL_SPACING[1]);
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
    fn 散布図の狭い_log_の幅は_図の既定の刻みで_字はいつも書く() {
        let view = view();
        // 図の既定の刻み（egui_plot の 10 の刻み）の所と、散布図の目盛りの所。
        let theirs = |lo: f64, hi: f64| -> Vec<f64> {
            egui_plot::log_grid_spacer(10)(input(lo, hi))
                .iter()
                .map(|m| m.value)
                .collect()
        };
        let ours = |dim: Dim, lo: f64, hi: f64| -> Vec<f64> {
            grid(&view, dim.into(), input(lo, hi), LABEL_SPACING[1])
                .iter()
                .map(|m| m.value)
                .collect()
        };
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

    #[test]
    fn 散布図の等間隔の軸は_字の間が限りより広いいちばん細かい_1_2_5_の刻みだけに目盛りを置く() {
        let view = view();
        // 0〜200k を 1000 点で見る（1 点 200）。横（80 点）は 80 × 200 = 16k 以上 → 20k、縦（30 点）は 6k 以上 → 10k。
        let input = || egui_plot::GridInput {
            bounds: (0.0, 200_000.0),
            base_step_size: 200.0 * f64::from(GRID_MIN),
        };
        for (min, step) in [(LABEL_SPACING[0], 20_000.0), (LABEL_SPACING[1], 10_000.0)] {
            let marks = grid(&view, Dim::MaxContext.into(), input(), min);
            let values: Vec<f64> = marks.iter().map(|m| m.value).collect();
            let want: Vec<f64> = (0..=(200_000.0 / step) as i32)
                .map(|n| f64::from(n) * step)
                .collect();
            assert_eq!(values, want, "{min}");
            // 10 倍の刻みの所だけ、太い線（字の細かさは、どちらでも書き分けられる）。
            assert!(
                marks
                    .iter()
                    .all(|m| m.step_size == step || m.step_size == step * 10.0)
            );
            assert_eq!(even_tick(200.0, min), step);
        }
        // 「1 マス」の字は、その刻み（金額は $ の形）。
        let range = view.range(Dim::MaxContext);
        assert_eq!(
            unit(
                &view,
                Dim::MaxContext.into(),
                range.0,
                range.1,
                Some(20_000.0)
            )
            .as_deref(),
            Some("20k")
        );
        let money = Axis::new(Dim::Cost, Spacing::Linear);
        assert_eq!(
            unit(&view, money, 0.0, 3.0, Some(0.5)).as_deref(),
            Some("$0.5")
        );
    }

    #[test]
    fn 一マスの字は_log_は_1_桁以上で_10_倍_時刻は暦の刻み_カテゴリは無い() {
        let view = view();
        assert_eq!(
            unit(&view, Dim::Cost.into(), -3.0, 1.0, None).as_deref(),
            Some("10 倍")
        );
        // 1 桁より狭い幅は書かない。
        assert_eq!(unit(&view, Dim::Cost.into(), 0.0, 0.8, None), None);
        let day = 24.0 * 3600.0;
        for (days, text) in [
            (2.0, "6 時間"),
            (10.0, "1 日"),
            (60.0, "1 週"),
            (400.0, "1 か月"),
        ] {
            assert_eq!(
                unit(
                    &view,
                    Dim::Time.into(),
                    1_793_491_200.0,
                    1_793_491_200.0 + days * day,
                    None
                )
                .as_deref(),
                Some(text),
                "{days} 日"
            );
        }
        assert_eq!(unit(&view, Dim::Model.into(), -0.5, 0.5, None), None);
        assert_eq!(axis_name("横", Dim::Model, None), "横: モデル");
        assert_eq!(
            axis_name("縦", Dim::OutputTokens, Some("10 倍".to_owned())),
            "縦: 出力トークン　1 マス = 10 倍"
        );
    }

    #[test]
    fn 比の線の字と_潰れの比の字() {
        assert_eq!(
            [-3, -1, 0, 1, 2].map(ratio_text),
            ["× 1/1000", "× 1/10", "1 : 1", "× 10", "× 100"]
        );
        // 分母は頭の 1 桁に切り上げる（1/435 → 1/500・1/909 → 1/1000）。ちょうどの数は替えない。
        assert_eq!(fraction(1.0 / 500.0), "1/500");
        assert_eq!(fraction(0.0023), "1/500");
        assert_eq!(fraction(0.0011), "1/1000");
        assert_eq!(fraction(0.04), "1/30");
        // 潰れの限り（1/20 より狭い）の 1/23 を「1/20」と書かない。
        assert_eq!(fraction(1.0 / 23.0), "1/30");
    }

    #[test]
    fn 吹き出しは_2_行目の下に解説の行を足し_読めていなければ足さない() {
        crate::i18n::set(Lang::Ja);
        let text = "時刻\nモデル ・ main\n席 ・ 役割\n金額";
        let doc = hexascope_core::AgentDoc {
            url: "https://docs.example/a/#main".to_owned(),
            summary: "席の本体の会話。".to_owned(),
        };
        let lines = |job: &egui::text::LayoutJob| {
            job.text.split('\n').map(str::to_owned).collect::<Vec<_>>()
        };
        let color_of = |job: &egui::text::LayoutJob, needle: &str| {
            let start = job.text.find(needle).unwrap();
            job.sections
                .iter()
                .find(|s| s.byte_range.contains(&egui::epaint::text::ByteIndex(start)))
                .unwrap()
                .format
                .color
        };
        // 解説が在る名: 2 行目の下に「└ 要約」（青）。
        let job = hover_job(text, Some(Some(&doc)), 1000.0);
        assert_eq!(
            lines(&job),
            [
                "時刻",
                "モデル ・ main",
                "└ 席の本体の会話。",
                "席 ・ 役割",
                "金額"
            ]
        );
        assert_eq!(color_of(&job, "└ 席"), ACCENT);
        assert_eq!(color_of(&job, "金額"), FG);
        // docs に無い名: 「└ docs に解説なし」（薄字）。
        let job = hover_job(text, Some(None), 1000.0);
        assert_eq!(lines(&job)[2], "└ docs に解説なし");
        assert_eq!(color_of(&job, "└ docs"), MUTE);
        // 読めていない（設定が無い・読めない）: 今のまま。
        assert_eq!(hover_job(text, None, 1000.0).text, text);
    }

    #[test]
    fn 吹き出しの解説の行は_本物の訳の_2_行目_手伝いの種類の行_の下に入る() {
        for lang in [Lang::Ja, Lang::En] {
            crate::i18n::set(lang);
            let text = hover_text(&view(), 0);
            let lines: Vec<&str> = text.split('\n').collect();
            // 見本の点の手伝いの種類は main。訳の 2 行目が「モデル ・ 手伝いの種類」の行。
            assert!(lines[1].ends_with("main"), "{lang:?}: {text}");
            assert!(
                lines.iter().skip(2).all(|l| !l.contains("main")),
                "{lang:?}: {text}"
            );
        }
        crate::i18n::set(Lang::Ja);
    }

    #[test]
    fn 吹き出しの折り返しの幅は_ほかの行の幅か下限で_枚の内に収める() {
        assert_eq!(hover_wrap(300.0, 1000.0), 300.0);
        assert_eq!(hover_wrap(100.0, 1000.0), HOVER_WRAP_MIN);
        assert_eq!(hover_wrap(300.0, 260.0), 260.0);
        // 枚が下限より狭くても、下限より細くは折らない（字が 1 字ずつに崩れない）。
        assert_eq!(hover_wrap(300.0, 100.0), HOVER_WRAP_MIN);
    }

    #[test]
    fn 長い要約は_折り返しの幅で折り返し_吹き出しの幅を広げない() {
        crate::i18n::set(Lang::Ja);
        let ctx = egui::Context::default();
        // font を支度する 1 枚を回す（出た絵の差分は使わないので、片付けてから捨てる）。
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
        let doc = hexascope_core::AgentDoc {
            url: "https://docs.example/a/#main".to_owned(),
            summary: "A long summary ".repeat(12),
        };
        let wrap = 260.0;
        let galley = ctx.fonts_mut(|f| {
            f.layout_job(hover_job(
                "time\nmodel ・ main\nactor",
                Some(Some(&doc)),
                wrap,
            ))
        });
        assert!(galley.size().x <= wrap + 0.5, "{:?}", galley.size());
        // 要約の行が折り返して、行が増えた（3 行 + 要約の 2 行以上）。
        assert!(galley.rows.len() >= 5, "{}", galley.rows.len());
    }
}
