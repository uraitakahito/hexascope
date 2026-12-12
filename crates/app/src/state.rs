//! 画面の状態のうち、描かない物: 期間・画面（散布図・空間）・欄の割り当て・選んだ点の鍵・初めの状態（URL の `#` の引数）・
//! 次に読む問い・読めなかった訳・`data-` の欄に書く今の状態。
use hexascope_core::agent_docs;
use hexascope_core::align::{self, Note};
use hexascope_core::frame::{self, Role, ViewName};
use hexascope_core::{
    AgentDocs, Axes, Axis, ColumnRef, Eye, Frame, Key, Kind, Spacing, View, Window,
};
use time::OffsetDateTime;

use crate::i18n::{t, t_args};
use time::format_description::well_known::Rfc3339;

/// 読めた答えの無い間に使う写し: 列も行も無い。初めの答えが届くまでは、どの列も知らないので、入口の URL の欄の id は
/// 読まずに既定の割り当てのまま出し、初めの答えが届いたら、その frame の列で読み直す（[`crate::App::starting`]）。
pub fn blank() -> &'static View {
    static BLANK: std::sync::LazyLock<View> = std::sync::LazyLock::new(View::default);
    &BLANK
}

/// 自動で読み直す間（ミリ秒）。10 分。前に読み始めた時から数える。
pub const REFRESH_MS: i64 = 600_000;

/// 見る期間（今から遡る長さ）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Period {
    Hour,
    Day,
    Week,
    /// 初めの期間。
    #[default]
    Month,
    Quarter,
    Year,
}

impl Period {
    /// 選べる期間（画面に出す順）。
    pub const ALL: [Period; 6] = [
        Period::Hour,
        Period::Day,
        Period::Week,
        Period::Month,
        Period::Quarter,
        Period::Year,
    ];

    /// 長さ（秒）。
    pub fn seconds(self) -> i64 {
        const HOUR: i64 = 60 * 60;
        const DAY: i64 = 24 * HOUR;
        match self {
            Period::Hour => HOUR,
            Period::Day => DAY,
            Period::Week => 7 * DAY,
            Period::Month => 31 * DAY,
            Period::Quarter => 90 * DAY,
            Period::Year => 365 * DAY,
        }
    }

    /// URL の `#` に書く名と値（`hours=1`・`days=7` など）。
    pub fn param(self) -> (&'static str, &'static str) {
        match self {
            Period::Hour => ("hours", "1"),
            Period::Day => ("days", "1"),
            Period::Week => ("days", "7"),
            Period::Month => ("days", "31"),
            Period::Quarter => ("days", "90"),
            Period::Year => ("days", "365"),
        }
    }

    /// 画面に出す名。
    pub fn label(self) -> String {
        match self {
            Period::Hour => t("period-hour"),
            Period::Day => t("period-day"),
            Period::Week => t("period-week"),
            Period::Month => t("period-month"),
            Period::Quarter => t("period-quarter"),
            Period::Year => t("period-year"),
        }
    }
}

/// 画面（上の帯で切り替える）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    /// 2D の散布図（初めの画面）。
    #[default]
    Scatter,
    /// 3D の空間。
    Space,
}

impl Screen {
    /// 選べる画面（上の帯に出す順）。
    pub const ALL: [Screen; 2] = [Screen::Scatter, Screen::Space];

    /// id（URL の `#view=` と、`data-view` の欄に書く）。
    pub fn id(self) -> &'static str {
        match self {
            Screen::Scatter => "scatter",
            Screen::Space => "space",
        }
    }

    /// 上の帯に出す名。
    pub fn label(self) -> String {
        match self {
            Screen::Scatter => t("screen-scatter"),
            Screen::Space => t("screen-space"),
        }
    }

    /// frame の手がかりの `views`（出してよい画面。無ければ両方）が許す画面（[`Screen::ALL`] の順）。1 つも許さない
    /// `views`（frame を読む時に、書かれなかった物にしてある）も両方。
    pub fn allowed(views: Option<&[ViewName]>) -> Vec<Screen> {
        let allowed: Vec<Screen> = Self::ALL
            .into_iter()
            .filter(|screen| views.is_none_or(|views| views.contains(&screen.name())))
            .collect();
        if allowed.is_empty() {
            Self::ALL.to_vec()
        } else {
            allowed
        }
    }

    /// frame の手がかりの画面の名。
    fn name(self) -> ViewName {
        match self {
            Screen::Scatter => ViewName::Scatter,
            Screen::Space => ViewName::Space,
        }
    }
}

/// 軸ごとの刻み方の選び（X・Y・Z の順）。選んでいない軸は、列の既定の刻み方（[`View::spacing`]）。
/// 列の既定と同じ選びと、数でない列の選びは持たない（同じ見た目の割り当てが、いつも同じ値になる）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spacings([Option<Spacing>; 3]);

impl Spacings {
    /// 軸 `k`（0・1・2）の、`view` の列 `column` での刻み方（数でない列・無い列は、選びに依らず列の既定）。
    pub fn of(&self, k: usize, view: &View, column: impl ColumnRef) -> Spacing {
        match self.0.get(k).copied().flatten() {
            Some(chosen) if view.kind(column) == Some(Kind::Number) => chosen,
            _ => view.spacing(column),
        }
    }

    /// 軸 `k` の、`view` の列 `column` での列と刻み方（無い列は、無い列の番号の軸）。
    pub fn axis(&self, k: usize, view: &View, column: impl ColumnRef) -> Axis {
        let column = column.column(view).unwrap_or(view.fields().len());
        Axis::new(column, self.of(k, view, column))
    }

    /// 軸 `k` の刻み方を選ぶ（`view` の列 `column` の既定と同じ・数でない列なら、選びを外す）。
    pub fn set(&mut self, k: usize, view: &View, column: impl ColumnRef, spacing: Spacing) {
        if let Some(slot) = self.0.get_mut(k) {
            *slot = (view.kind(column) == Some(Kind::Number) && spacing != view.spacing(column))
                .then_some(spacing);
        }
    }

    /// 軸 `k` の選びを外す（欄の既定に戻す。欄を選び替えた時）。
    pub fn clear(&mut self, k: usize) {
        if let Some(slot) = self.0.get_mut(k) {
            *slot = None;
        }
    }
}

/// 軸の字（X・Y・Z の順。`data-align` と URL の `#align=` に書く）。
const AXIS_LETTERS: [char; 3] = ['x', 'y', 'z'];

/// そろえる軸のチェック（「同じ尺度にそろえる軸」。X・Y・Z の順の印）と、人がチェックに触ったか。
///
/// 触っていない間は、印を使わず、答えと割り当てから既定（[`align::defaults`]）を毎枚決め直す（欄・刻み方・答えが替われば、
/// 既定も当て直す）。人がチェックを押したら、その画面は人の印を保つ（刻み方の替わりと答えでは戻さない）。その画面の軸の欄を
/// 選び替えたら、触っていない形に戻す（[`Aligns::clear`]。刻み方の選びの戻り方と同じ）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Aligns {
    marks: [bool; 3],
    touched: bool,
}

/// そろえの今（[`Aligns::resolve`]）。
#[derive(Clone, Debug, PartialEq)]
pub struct Aligned {
    /// 見せるチェック（軸ごと。触っていなければ既定）。
    pub checks: Vec<bool>,
    /// 効いている軸（[`align::effective`]）。
    pub on: Vec<bool>,
    /// 状態の 1 行の種類。
    pub note: Note,
}

impl Aligns {
    /// 人が選んだ印（URL の `#align=` も、人が選んだとみなす）。
    pub fn chosen(marks: [bool; 3]) -> Self {
        Self {
            marks,
            touched: true,
        }
    }

    /// 人がチェックに触ったか。
    pub fn touched(&self) -> bool {
        self.touched
    }

    /// 軸 `axes` の、見せるチェックと、効いている軸と、状態（`view` は今の答え。答えが無ければ、行の無い使用量の答え）。
    pub fn resolve(&self, view: &View, axes: &[Axis]) -> Aligned {
        let checks = if self.touched {
            (0..axes.len())
                .map(|k| self.marks.get(k).copied().unwrap_or(false))
                .collect()
        } else {
            align::defaults(view, axes)
        };
        let on = align::effective(view, axes, &checks);
        let note = align::note(view, axes, &on);
        Aligned { checks, on, note }
    }

    /// チェック `k` を `on` にする。見せていたチェック `shown`（触っていなければ既定）を印に移し、人が触った形にする。
    pub fn set(&mut self, shown: &[bool], k: usize, on: bool) {
        if !self.touched {
            for (j, mark) in self.marks.iter_mut().enumerate() {
                *mark = shown.get(j).copied().unwrap_or(false);
            }
            self.touched = true;
        }
        if let Some(mark) = self.marks.get_mut(k) {
            *mark = on;
        }
    }

    /// 触っていない形に戻す（その画面の軸の欄を選び替えた時）。
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// 軸ごとの真偽を、真の軸の字（`xy`・`xyz` など。どれも偽なら空）にする。
pub fn letters(on: &[bool]) -> String {
    AXIS_LETTERS
        .iter()
        .zip(on)
        .filter(|(_, on)| **on)
        .map(|(c, _)| *c)
        .collect()
}

/// 置き場の欄（列の id）が、今の frame の選び（[`View::choices`]）に無ければ、置き場の既定の id にし、それも無ければ
/// 役 `role` の初めの列、それも無ければ初めの列の id にする（選びが 1 つも無ければ、替えない）。替えたら真。
fn fit(view: &View, id: &mut String, (default, role): (&str, Role)) -> bool {
    let choices = view.choices();
    let name = |c: &usize| view.fields()[*c].name.as_str();
    if choices.iter().any(|c| name(c) == id.as_str()) {
        return false;
    }
    let found = choices
        .iter()
        .find(|c| name(c) == default)
        .or_else(|| choices.iter().find(|c| view.fields()[**c].role == role))
        .or(choices.first());
    match found {
        Some(c) => {
            *id = name(c).to_owned();
            true
        }
        None => false,
    }
}

/// 名を替えた列の、前の id と今の id（castlist の名替え t-m4kv と、呼び名の替え t-2gjz）。前の URL（`#x=turns`・`#z=maxContext`・
/// `#color=actor`・`#sort=-actor` など）の欄と表の並べの引数を、今の id で読む。前の URL を開けるように、ずっと残す。
const RENAMED: [(&str, &str); 4] = [
    ("turns", "apiRequestCount"),
    ("maxContext", "peakTotalInputTokens"),
    ("actor", "session"),
    ("actorId", "sessionId"),
];

/// URL の欄の id を、名を替えた列なら今の id にする（[`RENAMED`]）。ほかの id はそのまま。
fn renamed(id: &str) -> &str {
    RENAMED
        .iter()
        .find(|(old, _)| *old == id)
        .map_or(id, |(_, new)| new)
}

/// URL の `#` から後ろの字が、欄（頭の付いた欄も）か表の並べに、名を替えた列の前の id（[`RENAMED`]）を書いているか。書いていれば、
/// 画面は開いてすぐ URL を今の id で書き替える（[`crate::App::starting`]）。
pub(crate) fn renames(hash: &str) -> bool {
    let old = |id: &str| RENAMED.iter().any(|(before, _)| *before == id);
    hash.strip_prefix('#')
        .unwrap_or(hash)
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .any(|(name, value)| {
            // 頭の付いた欄（`<画面の id>.<欄>`）も、欄として見る。
            let name = name.split_once('.').map_or(name, |(_, rest)| rest);
            match name {
                "x" | "y" | "z" | "color" | "size" => old(value),
                "sort" => old(value.strip_prefix('-').unwrap_or(value)),
                _ => false,
            }
        })
}

/// `view` の選び（[`View::choices`]）に在る列の id か。
fn chosen(view: &View, id: &str) -> bool {
    view.choices().iter().any(|c| view.fields()[*c].name == id)
}

/// 置き場の欄（列の id）を、手がかりの列 `hinted`（frame の列の番号）の id にする。`view` の選びに無い列（隠した列）と、
/// 手がかりの無い置き場は替えない（後の [`fit`] が既定の決め方で埋める）。替えたら真。
fn hint(view: &View, id: &mut String, hinted: Option<usize>) -> bool {
    let Some(c) = hinted.filter(|c| view.choices().contains(c)) else {
        return false;
    };
    let name = &view.fields()[c].name;
    if id == name {
        return false;
    }
    name.clone_into(id);
    true
}

/// 散布図の欄の割り当て（X 軸・Y 軸・色・大きさの列の id と、X・Y 軸の刻み方と、そろえる軸のチェック）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slots {
    pub x: String,
    pub y: String,
    pub color: String,
    pub size: String,
    /// X・Y 軸の刻み方（Z の所は使わない）。
    pub spacing: Spacings,
    /// X・Y 軸のそろえる軸のチェック（Z の所は使わない）。
    pub align: Aligns,
}

impl Default for Slots {
    /// 既定の割り当て: 時刻と金額の図に、モデルの色と、出力トークンの大きさ。刻み方は列の既定。
    fn default() -> Self {
        let [x, y, color, size] = Self::DEFAULTS.map(|(id, _)| id.to_owned());
        Self {
            x,
            y,
            color,
            size,
            spacing: Spacings::default(),
            align: Aligns::default(),
        }
    }
}

/// 軸の刻み方の id（`data-x-scale` などに書く）。数でない列・無い列の軸は空（刻み方を選べない）。
pub fn scale_id(view: &View, axis: Axis) -> &'static str {
    if view.kind(axis.column) == Some(Kind::Number) {
        axis.spacing.id()
    } else {
        ""
    }
}

impl Slots {
    /// 置き場（X・Y・色・大きさ）ごとの、既定の欄の id と、それが frame に無い時に代わりに取る列の役（時刻の列・初めの数・
    /// 初めの名）。
    const DEFAULTS: [(&'static str, Role); 4] = [
        ("time", Role::Time),
        ("cost", Role::Measure),
        ("model", Role::Dimension),
        ("outputTokens", Role::Measure),
    ];

    /// X 軸の列と刻み方（`view` の列。frame に無い id は、無い列の軸）。
    pub fn x_axis(&self, view: &View) -> Axis {
        self.spacing.axis(0, view, self.x.as_str())
    }

    /// Y 軸の列と刻み方。
    pub fn y_axis(&self, view: &View) -> Axis {
        self.spacing.axis(1, view, self.y.as_str())
    }

    /// X・Y 軸の列と刻み方。
    pub fn axes(&self, view: &View) -> [Axis; 2] {
        [self.x_axis(view), self.y_axis(view)]
    }

    /// 欄の id を `view` の列に合わせる（選びに無い id は、置き場の既定の決め方の id にする。[`fit`]）。軸の欄を替えたら、
    /// その軸の刻み方の選びと、そろえる軸のチェックを外す（人が欄を選び替えた時と同じ）。どれかを替えたら真。
    pub fn fit(&mut self, view: &View) -> bool {
        self.each(|k, id| fit(view, id, Self::DEFAULTS[k]))
    }

    /// frame の手がかりの初めの割り当て `hint` を、入口の URL が決めていない置き場（`pinned` が偽。X・Y・色・大きさの順）に
    /// 当てる（`view` の選びに無い列は当てない。[`hint`]）。軸の欄を替えたら、[`Slots::fit`] と同じく刻み方の選びとそろえを
    /// 外す。どれかを替えたら真。
    pub fn hint(&mut self, view: &View, hint: &frame::Slots, pinned: [bool; 4]) -> bool {
        let hinted = [hint.x, hint.y, hint.color, hint.size];
        self.each(|k, id| !pinned[k] && self::hint(view, id, hinted[k]))
    }

    /// 置き場ごと（X・Y・色・大きさの順）に `put` で欄の id を替え、替えた軸の刻み方の選びと、そろえる軸のチェックを外す。
    /// どれかを替えたら真。
    fn each(&mut self, mut put: impl FnMut(usize, &mut String) -> bool) -> bool {
        let axes = [put(0, &mut self.x), put(1, &mut self.y)];
        for (k, moved) in axes.into_iter().enumerate() {
            if moved {
                self.spacing.clear(k);
                self.align.clear();
            }
        }
        let others = [put(2, &mut self.color), put(3, &mut self.size)];
        axes.contains(&true) || others.contains(&true)
    }
}

/// 空間の欄の割り当て（X 軸・Y 軸・Z 軸・色・大きさの列の id）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceSlots {
    pub x: String,
    pub y: String,
    pub z: String,
    pub color: String,
    pub size: String,
    /// X・Y・Z 軸の刻み方。
    pub spacing: Spacings,
    /// X・Y・Z 軸のそろえる軸のチェック。
    pub align: Aligns,
}

impl Default for SpaceSlots {
    /// 既定の割り当て: モデルと役割と出力トークンの空間に、金額の色と、リクエスト数の大きさ（散布図の既定とは違う）。
    fn default() -> Self {
        let [x, y, z, color, size] = Self::DEFAULTS.map(|(id, _)| id.to_owned());
        Self {
            x,
            y,
            z,
            color,
            size,
            spacing: Spacings::default(),
            align: Aligns::default(),
        }
    }
}

impl SpaceSlots {
    /// 置き場（X・Y・Z・色・大きさ）ごとの、既定の欄の id と、それが frame に無い時に代わりに取る列の役。
    const DEFAULTS: [(&'static str, Role); 5] = [
        ("model", Role::Dimension),
        ("role", Role::Dimension),
        ("outputTokens", Role::Measure),
        ("cost", Role::Measure),
        ("apiRequestCount", Role::Measure),
    ];

    /// 3 つの軸の列と刻み方（`view` の列。frame に無い id は、無い列の軸）。
    pub fn axes(&self, view: &View) -> Axes {
        Axes {
            x: self.spacing.axis(0, view, self.x.as_str()),
            y: self.spacing.axis(1, view, self.y.as_str()),
            z: self.spacing.axis(2, view, self.z.as_str()),
        }
    }

    /// 欄の id を `view` の列に合わせる（[`Slots::fit`] と同じ決まり）。どれかを替えたら真。
    pub fn fit(&mut self, view: &View) -> bool {
        self.each(|k, id| fit(view, id, Self::DEFAULTS[k]))
    }

    /// frame の手がかりの初めの割り当て `hint` を、入口の URL が決めていない置き場（`pinned` が偽。X・Y・Z・色・大きさの順）に
    /// 当てる（[`Slots::hint`] と同じ決まり）。どれかを替えたら真。
    pub fn hint(&mut self, view: &View, hint: &frame::Slots, pinned: [bool; 5]) -> bool {
        let hinted = [hint.x, hint.y, hint.z, hint.color, hint.size];
        self.each(|k, id| !pinned[k] && self::hint(view, id, hinted[k]))
    }

    /// 置き場ごと（X・Y・Z・色・大きさの順）に `put` で欄の id を替え、替えた軸の刻み方の選びと、そろえる軸のチェックを
    /// 外す（[`Slots`] の物と同じ）。どれかを替えたら真。
    fn each(&mut self, mut put: impl FnMut(usize, &mut String) -> bool) -> bool {
        let axes = [
            put(0, &mut self.x),
            put(1, &mut self.y),
            put(2, &mut self.z),
        ];
        for (k, moved) in axes.into_iter().enumerate() {
            if moved {
                self.spacing.clear(k);
                self.align.clear();
            }
        }
        let others = [put(3, &mut self.color), put(4, &mut self.size)];
        axes.contains(&true) || others.contains(&true)
    }
}

/// 入口の URL が決めた置き場（frame の手がかりの初めの割り当てより強い。[`Slots::hint`]）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pinned {
    /// 散布図の X・Y・色・大きさ。
    pub scatter: [bool; 4],
    /// 空間の X・Y・Z・色・大きさ。
    pub space: [bool; 5],
}

/// 初めの状態（期間・画面・欄の割り当て）。入口の URL の `#` の引数で渡せる（その画面への link を渡せる）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Start {
    pub period: Period,
    pub screen: Screen,
    /// 散布図の割り当て。
    pub slots: Slots,
    /// 空間の割り当て。
    pub space: SpaceSlots,
    /// 時の窓（`window=<始め>/<終わり>`。RFC 3339）。
    pub window: Option<Window>,
    /// 開いたら再生する（`play=1`）。
    pub play: bool,
    /// 絞りの字（`filter=<字>`。`%` の形の字は戻す）。
    pub filter: String,
    /// 入口の URL が決めた置き場（欄の引数の在った置き場）。
    pub pinned: Pinned,
    /// 入口のデータソース（`source=<名>`）。無ければ既定のデータソース。
    pub source: Option<String>,
    /// 入口の点の種類（`points=<結びの id>`）。無ければデータソースのまま。
    pub points: Option<String>,
    /// 表を出しているか（`sheet=open`）。
    pub sheet: bool,
    /// 表の並べ（`sort=<列の id>`。頭に `-` で大きい順）。無ければ初めの並べ（主の量の大きい順）。
    pub sort: Option<(String, bool)>,
    /// 選んだ点の鍵（`pick=<時の枠の番号>/<値>/…`。[`pick_text`]）。
    pub pick: Option<Key>,
    /// 空間の目（`eye=<横の回り>,<縦の傾き>,<遠さ>`）。小数 2 桁に丸め、100 倍した整数で持つ。無ければ初めの目。
    pub eye: Option<[i32; 3]>,
}

impl Start {
    /// URL の `#` から後ろの字（`#days=7&view=space&x=model&y=cost&z=apiRequestCount&color=role&size=apiRequestCount`。頭の `#` は、
    /// 在っても無くてもよい）を読む。`hours` と `days` は期間の長さ（`hours=1`、`days=1`・`7`・`31`・`90`・`365`。同じ置き場なので、両方在れば後に書いた読める物）、`view` は開く画面の id（`scatter`・`space`）、
    /// `x`・`y`・`z`・`color`・`size` は欄の id（`view` の選び（[`View::choices`]）に在る列の id。無い id は知らない値。名を替えた
    /// 列の前の id は、今の id で読む（[`RENAMED`]））。`x`・`y`・`color`・`size` は、`view` で開く画面の割り当てに効く
    /// （並びは問わない）。`z` は、空間の割り当てに効く（散布図には Z が無い）。`xscale`・`yscale`・`zscale` は軸の刻み方の
    /// id（`log`・`linear`）で、欄の引数と同じ画面に効く。欄が決まった後に当てる（`#yscale=linear&y=cost` のように前に
    /// 書いても効く）。数でない欄の軸には効かない。`align` はそろえる軸のチェックの字（`xy`・`xyz` など。空はどれも
    /// チェックしない）で、`view` で開く画面に効き（散布図では `z` を読み飛ばす）、人が選んだとみなす（答えで既定に戻さない）。
    /// 知らない字は読み飛ばす。欄の前に書いても効く。
    /// 欄・刻み方・そろえの名の頭に画面の id を付けた物（`space.x`・`scatter.color`・`space.align` など）は、`view` に依らず
    /// その画面に効く（開かない方の図の割り当て。[`Start::hash`] が書く）。頭の無い物と同じ置き場なら、後に書いた方。
    /// `space.z` は `z` と同じ。`scatter.z` と知らない頭は読み飛ばす。
    /// `source` は入口のデータソースの名（英小文字・数字・`-`）。在るデータソースか・既定のデータソースかは、ここでは見ない（画面が
    /// `/api/sources` の一覧で見て、無い名なら既定のデータソースに落とし、既定の名なら無いのと同じにする。[`crate::App::sources_loaded`]）。
    /// `points` は入口の点の種類の結びの id（英小文字で始まり、英小文字・数字・`-`）。在る結びかは、ここでは見ない（画面が
    /// データソースの既定の表の手がかりで探し、在れば `source` を読み飛ばす。[`crate::App::starting`]）。
    /// 知らない名・知らない値・`=` の無い物は読み飛ばし、そこは既定のまま。同じ名が 2 度在れば、後の物。
    ///
    /// 欄の id と刻み方は、`view` の列で読む（入口では、まだ答えが無いので、列の無い写し [`blank`] で読み（欄の引数はみな
    /// 知らない値）、初めの答えが届いたら、その frame の列で読み直す。[`crate::App::starting`]）。既定の欄の id が答えの frame に無い時は、答えが届いた
    /// 時に埋める（[`Slots::fit`]）。`view` の選びに在る id の欄の引数の置き場は [`Start::pinned`] に控え、初めの答えの手がかりの
    /// 割り当て（[`Slots::hint`]）を当てない（URL が手がかりに勝つ）。
    pub fn parse(hash: &str, view: &View) -> Self {
        let mut start = Self::default();
        // 欄・刻み方・そろえの引数は、どちらの画面に効くかが終わりまで決まらない（`view` が後ろに在りうる）ので、読めた値を
        // 引数の並びの番号と一緒に控えておく。頭の無い物（`x` など）は開く画面に、頭の付いた物（`space.x` など）は
        // その画面に効く。同じ置き場を 2 度書いたら、後の物（[`later`]）。
        let mut plain = Marks::default();
        let mut headed = [Marks::default(), Marks::default()];
        for (seq, pair) in hash
            .strip_prefix('#')
            .unwrap_or(hash)
            .split('&')
            .enumerate()
        {
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            // 頭の付いた引数（`<画面の id>.<名>`）は、その画面の控えに入れる。`z`・`zscale` は、頭に依らず空間に効く。
            let headed_name = name.contains('.');
            let (marks, name) = match name.split_once('.') {
                Some((head, rest)) => {
                    let Some(screen) = Screen::ALL.into_iter().find(|s| s.id() == head) else {
                        continue;
                    };
                    if screen == Screen::Scatter && matches!(rest, "z" | "zscale") {
                        continue;
                    }
                    (&mut headed[screen as usize], rest)
                }
                None => match name {
                    "z" | "zscale" => (&mut headed[Screen::Space as usize], name),
                    _ => (&mut plain, name),
                },
            };
            if marks.read(seq, name, value, view) {
                continue;
            }
            if headed_name {
                // 頭の付いた名で、欄・刻み方・そろえでない物は知らない名。
                continue;
            }
            match name {
                "hours" | "days" => {
                    let period = Period::ALL
                        .into_iter()
                        .find(|period| period.param() == (name, value));
                    start.period = period.unwrap_or(start.period);
                }
                "window" => {
                    start.window = unescape(value)
                        .and_then(|v| Window::parse(&v))
                        .or(start.window);
                }
                "play" => {
                    start.play = match value {
                        "1" => true,
                        "0" => false,
                        _ => start.play,
                    };
                }
                "filter" => {
                    if let Some(text) = unescape(value) {
                        start.filter = text;
                    }
                }
                "source" => {
                    // データソースの名の形でない字は読み飛ばす。
                    if frame::slug(value) {
                        start.source = Some(value.to_owned());
                    }
                }
                "points" => {
                    // 結びの id の形でない字は読み飛ばす。在る結びかは、ここでは見ない（画面がデータソースの frame の手がかりで探す）。
                    if joined_id(value) {
                        start.points = Some(value.to_owned());
                    }
                }
                "view" => {
                    let screen = Screen::ALL.into_iter().find(|screen| screen.id() == value);
                    start.screen = screen.unwrap_or(start.screen);
                }
                "sheet" => match value {
                    "open" => start.sheet = true,
                    "shut" => start.sheet = false,
                    _ => {}
                },
                "sort" => {
                    let (column, descending) = match value.strip_prefix('-') {
                        Some(column) => (column, true),
                        None => (value, false),
                    };
                    let column = renamed(column);
                    if sort_id(column) {
                        start.sort = Some((column.to_owned(), descending));
                    }
                }
                "pick" => {
                    if let Some(key) = read_pick(value) {
                        start.pick = Some(key);
                    }
                }
                "eye" => {
                    if let Some(eye) = read_eye(value) {
                        start.eye = Some(eye);
                    }
                }
                _ => {}
            }
        }
        // 開く画面の控え: 頭の無い物と、その画面の頭の付いた物の、後に書いた方。
        let open = start.screen as usize;
        headed[open] = plain.merged(&headed[open]);
        let [scatter, space] = headed;
        let put = |slot: &mut String, id: Option<&str>| {
            if let Some(id) = id {
                *slot = id.to_owned();
            }
        };
        {
            let [x, y, _, color, size] = scatter.dims();
            let slots = &mut start.slots;
            put(&mut slots.x, x);
            put(&mut slots.y, y);
            put(&mut slots.color, color);
            put(&mut slots.size, size);
            start.pinned.scatter = [x, y, color, size].map(|id| id.is_some());
        }
        {
            let [x, y, z, color, size] = space.dims();
            let slots = &mut start.space;
            put(&mut slots.x, x);
            put(&mut slots.y, y);
            put(&mut slots.z, z);
            put(&mut slots.color, color);
            put(&mut slots.size, size);
            start.pinned.space = [x, y, z, color, size].map(|id| id.is_some());
        }
        // 刻み方とそろえは、欄の id を `view` の列に合わせてから当てる（既定の欄が `view` に無ければ、代わりの欄に効く。
        // 使用量の frame の列では、どの欄も在るので替わらない）。数でない欄・欄の既定と同じ刻み方は、選びにならない。
        start.slots.fit(view);
        start.space.fit(view);
        {
            let slots = &mut start.slots;
            for (k, id) in [&slots.x, &slots.y].into_iter().enumerate() {
                if let Some(s) = scatter.scale(k) {
                    slots.spacing.set(k, view, id.as_str(), s);
                }
            }
            if let Some([x, y, _]) = scatter.align() {
                slots.align = Aligns::chosen([x, y, false]);
            }
        }
        {
            let slots = &mut start.space;
            for (k, id) in [&slots.x, &slots.y, &slots.z].into_iter().enumerate() {
                if let Some(s) = space.scale(k) {
                    slots.spacing.set(k, view, id.as_str(), s);
                }
            }
            if let Some(marks) = space.align() {
                slots.align = Aligns::chosen(marks);
            }
        }
        start
    }
}

impl Start {
    /// 今の状態を、URL の `#` から後ろの字にする（[`Start::parse`] の逆。頭に `#`。初めのままの物は書かず、書く物が無ければ
    /// 空の字）。`lang` は書く言語の id（開いた URL に `lang=` が在ったか、見る人が言語を替えた時だけ渡す）。
    ///
    /// 欄は決めた置き場（[`Pinned`]）だけ、刻み方は選んだ軸だけ、そろえは人が触った画面だけを書く（書かない置き場は、読み直すと
    /// 今どおり frame の手がかりか既定で埋まる）。開く画面の物は頭を付けず、もう片方の画面の物は画面の id を頭に付ける
    /// （`space.x=model`）。`z`・`zscale` は、いつも頭を付けない（どの画面で開いても空間に効く）。点の種類が在れば `source` は
    /// 書かない（読む時に読み飛ばす）。`play` は書かない（読み込み直すと止まって開く）。
    pub fn hash(&self, lang: Option<&str>) -> String {
        let mut pairs: Vec<String> = Vec::new();
        if self.period != Period::default() {
            let (name, value) = self.period.param();
            pairs.push(format!("{name}={value}"));
        }
        if self.screen != Screen::default() {
            pairs.push(format!("view={}", self.screen.id()));
        }
        let other = match self.screen {
            Screen::Scatter => Screen::Space,
            Screen::Space => Screen::Scatter,
        };
        for screen in [self.screen, other] {
            let head = if screen == self.screen {
                String::new()
            } else {
                format!("{}.", screen.id())
            };
            let named = |name: &str| match name {
                "z" | "zscale" => name.to_owned(),
                _ => format!("{head}{name}"),
            };
            let (ids, pinned, spacing, align, axes) = match screen {
                Screen::Scatter => {
                    let (s, p) = (&self.slots, self.pinned.scatter);
                    (
                        [Some(&s.x), Some(&s.y), None, Some(&s.color), Some(&s.size)],
                        [p[0], p[1], false, p[2], p[3]],
                        &s.spacing,
                        &s.align,
                        2,
                    )
                }
                Screen::Space => {
                    let s = &self.space;
                    (
                        [
                            Some(&s.x),
                            Some(&s.y),
                            Some(&s.z),
                            Some(&s.color),
                            Some(&s.size),
                        ],
                        self.pinned.space,
                        &s.spacing,
                        &s.align,
                        3,
                    )
                }
            };
            for (k, name) in DIM_NAMES.iter().enumerate() {
                if let (Some(id), true) = (ids[k], pinned[k]) {
                    pairs.push(format!("{}={id}", named(name)));
                }
            }
            for (k, name) in SCALE_NAMES.iter().enumerate().take(axes) {
                if let Some(s) = spacing.0[k] {
                    pairs.push(format!("{}={}", named(name), s.id()));
                }
            }
            if align.touched {
                pairs.push(format!(
                    "{}={}",
                    named("align"),
                    letters(&align.marks[..axes])
                ));
            }
        }
        match (&self.points, &self.source) {
            (Some(points), _) => pairs.push(format!("points={points}")),
            (None, Some(source)) => pairs.push(format!("source={source}")),
            (None, None) => {}
        }
        if let Some(window) = &self.window {
            pairs.push(format!("window={}", escape(&window.text())));
        }
        if !self.filter.is_empty() {
            pairs.push(format!("filter={}", escape(&self.filter)));
        }
        if self.sheet {
            pairs.push("sheet=open".to_owned());
        }
        if let Some((column, descending)) = &self.sort {
            pairs.push(format!(
                "sort={}{column}",
                if *descending { "-" } else { "" }
            ));
        }
        if let Some(key) = &self.pick {
            pairs.push(format!("pick={}", pick_text(key)));
        }
        if let Some(eye) = self.eye {
            let [yaw, pitch, distance] = eye.map(|v| format!("{:.2}", f64::from(v) / 100.0));
            pairs.push(format!("eye={yaw},{pitch},{distance}"));
        }
        if let Some(lang) = lang {
            pairs.push(format!("lang={lang}"));
        }
        if pairs.is_empty() {
            String::new()
        } else {
            format!("#{}", pairs.join("&"))
        }
    }
}

impl Pinned {
    /// 見る人が左の盤で散布図の割り当てを `before` から `after` に替えた: 欄を替えた置き場と、刻み方を選び替えた軸の置き場に
    /// 印を付け、そろえのチェックを押したら軸の置き場（X・Y）にみな付ける（印の在る置き場を URL に書く。[`Start::hash`]）。
    /// 印の無い軸の刻み方とそろえは、読み込み直すと frame の手がかりが欄を動かして外れるので、欄と一緒に書く。
    pub fn touch_scatter(&mut self, before: &Slots, after: &Slots) {
        let ids = |s: &Slots| [s.x.clone(), s.y.clone(), s.color.clone(), s.size.clone()];
        touch(
            &mut self.scatter,
            (ids(before), ids(after)),
            (&before.spacing, &after.spacing),
            (&before.align, &after.align),
            2,
        );
    }

    /// 見る人が左の盤で空間の割り当てを替えた（[`Pinned::touch_scatter`] と同じ決まり。軸は X・Y・Z）。
    pub fn touch_space(&mut self, before: &SpaceSlots, after: &SpaceSlots) {
        let ids = |s: &SpaceSlots| {
            [
                s.x.clone(),
                s.y.clone(),
                s.z.clone(),
                s.color.clone(),
                s.size.clone(),
            ]
        };
        touch(
            &mut self.space,
            (ids(before), ids(after)),
            (&before.spacing, &after.spacing),
            (&before.align, &after.align),
            3,
        );
    }
}

/// [`Pinned::touch_scatter`] の中身（置き場の印 `pins`、前と後の欄の id・刻み方・そろえ、軸の数 `axes`）。そろえは、人が
/// チェックを押した時だけ（欄を替えてそろえが外れた時は、人がそろえを選んだのではない）。
fn touch<const N: usize>(
    pins: &mut [bool; N],
    (before, after): ([String; N], [String; N]),
    (was, now): (&Spacings, &Spacings),
    (aligned, aligns): (&Aligns, &Aligns),
    axes: usize,
) {
    for (k, pin) in pins.iter_mut().enumerate() {
        if before[k] != after[k] || (k < axes && was.0[k] != now.0[k]) {
            *pin = true;
        }
    }
    if aligns.touched && aligned != aligns {
        for pin in pins.iter_mut().take(axes) {
            *pin = true;
        }
    }
}

/// 表の並べの列の id の形か（列の名 `^[A-Za-z][A-Za-z0-9_]*$` と、結んだ点の `<表の番号>.<列の名>`）。在る列かは、表が並べる時に
/// 見る（無い列なら初めの並べ）。
fn sort_id(column: &str) -> bool {
    // 列の名（英字で始まり、英数字・`_`）か、結んだ点の鍵の列の名（結びの `on`。英小文字で始まり、英小文字・数字・`-`）。
    let name = |s: &str| {
        let field = s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let entity = s
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        s.starts_with(|c: char| c.is_ascii_alphabetic()) && (field || entity)
    };
    match column.split_once('.') {
        Some((table, rest)) => {
            !table.is_empty() && table.chars().all(|c| c.is_ascii_digit()) && name(rest)
        }
        None => name(column),
    }
}

/// 選んだ点の鍵の字（`pick=` の値）: 時の枠の番号（無ければ空）に、鍵の値を 1 つずつ `/` を付けて続ける（値は、英数字と
/// `-`・`.`・`_`・`~`・`:` のほかを `%` の形にする。`/` も）。値が 0 個なら `/` を付けず、空の値 1 個なら終わりが `/`。
pub fn pick_text(key: &Key) -> String {
    let mut text = key.slot.map(|s| s.to_string()).unwrap_or_default();
    for name in &key.names {
        text.push('/');
        text.push_str(&escape_but(name, b"-._~:"));
    }
    text
}

/// `pick=` の値を鍵にする（[`pick_text`] の逆）。時の枠の番号が数でない・値の `%` の形が壊れていれば無い。
fn read_pick(text: &str) -> Option<Key> {
    let mut parts = text.split('/');
    let slot = match parts.next()? {
        "" => None,
        slot => Some(slot.parse().ok()?),
    };
    let names = parts.map(unescape).collect::<Option<Vec<_>>>()?;
    Some(Key { slot, names })
}

/// `eye=` の値（`,` でつないだ 3 つの数）を、小数 2 桁に丸めて 100 倍した整数にする。数でない・3 つでなければ無い。
/// 限りの外の値は、当てる時に目が限りに入れる（[`Eye::new`]）。
fn read_eye(text: &str) -> Option<[i32; 3]> {
    let parts: Vec<f64> = text
        .split(',')
        .map(|p| p.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect::<Option<_>>()?;
    let [yaw, pitch, distance] = <[f64; 3]>::try_from(parts).ok()?;
    let round = |v: f64| (v * 100.0).round().clamp(-1e6, 1e6) as i32;
    Some([round(yaw), round(pitch), round(distance)])
}

/// 目を `eye=` の値の形（小数 2 桁に丸めて 100 倍した整数）にする。
pub fn eye_marks(eye: &Eye) -> [i32; 3] {
    [eye.yaw(), eye.pitch(), eye.distance()].map(|v| (f64::from(v) * 100.0).round() as i32)
}

/// `eye=` の値（[`eye_marks`]）の目（限りの外は、限りに入れる）。
pub fn eye_of(marks: [i32; 3]) -> Eye {
    let [yaw, pitch, distance] = marks.map(|v| (f64::from(v) / 100.0) as f32);
    Eye::new(yaw, pitch, distance)
}

/// 欄の引数の名（X・Y・Z・色・大きさの順）。
const DIM_NAMES: [&str; 5] = ["x", "y", "z", "color", "size"];

/// 字を URL の `#` の値に書ける形にする（[`unescape`] の逆）。英数字と `-`・`.`・`_`・`~`・`:`・`/` のほかの byte は、
/// `%` の形にする（UTF-8 の byte ごと。`&`・`=`・`#`・`%`・`+`・空白も）。
fn escape(text: &str) -> String {
    escape_but(text, b"-._~:/")
}

/// 英数字と `keep` の記号のほかの byte を `%` の形にする。
fn escape_but(text: &str, keep: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || keep.contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// 条件が替わってから、これだけ替わらなければ URL を書き替える（ミリ秒。3D を回す・時の窓を引く・字を打つ間に何十回も
/// 書かない。ブラウザは書き替えの回数を絞る）。
pub const SETTLE_MS: i64 = 300;

/// URL の書き替えの決め（[`Rewrite::step`]）。
#[derive(Debug, Default)]
pub struct Rewrite {
    /// 初めの字を見たか。
    began: bool,
    /// URL に出ていると知っている字（元が無ければ無い）。
    shown: Option<String>,
    /// 書く前の字と、それになった時刻（ミリ秒）。
    pending: Option<(String, i64)>,
}

/// [`Rewrite::step`] の答え。
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// 書く物は無い。
    Idle,
    /// まだ落ち着いていない（この時間の後に、もう 1 度見る。ミリ秒）。
    Wait(i64),
    /// この字を、履歴を増やさずに URL に書く。
    Write(String),
}

impl Rewrite {
    /// 画面の今の字 `now`（[`crate::App::url`]。まだ初めの答えを出していなければ無い）を、URL に書くかを決める（ブラウザの
    /// 入口が毎枚呼ぶ。`at` は今の時刻（ミリ秒））。初めて字が来た時、`base`（[`crate::App::url_base`]）を URL に出ている字と
    /// みなす（開いただけでは書かない。元が無ければ、すぐ書く）。字が替わってから [`SETTLE_MS`] 替わらず、`still`（何も
    /// 引いておらず、再生もしていない）なら書く。
    pub fn step(&mut self, now: Option<String>, base: Option<&str>, still: bool, at: i64) -> Step {
        let Some(now) = now else {
            return Step::Idle;
        };
        if !self.began {
            self.began = true;
            self.shown = base.map(str::to_owned);
        }
        if self.shown.as_deref() == Some(now.as_str()) {
            self.pending = None;
            return Step::Idle;
        }
        let since = match &self.pending {
            Some((text, since)) if *text == now => *since,
            _ => {
                self.pending = Some((now.clone(), at));
                at
            }
        };
        let left = since + SETTLE_MS - at;
        if !still {
            return Step::Wait(SETTLE_MS);
        }
        if left > 0 {
            return Step::Wait(left);
        }
        self.pending = None;
        self.shown = Some(now.clone());
        Step::Write(now)
    }
}

/// 1 つの画面の、欄・刻み方・そろえの引数の控え（[`Start::parse`]）。値は、引数の並びの番号と一緒に持つ（同じ置き場を
/// 2 度書いたら、後に書いた方）。
#[derive(Clone, Copy, Default)]
struct Marks<'a> {
    /// 欄の id（X・Y・Z・色・大きさの順）。`view` の選びに在る id だけ。
    dims: [Option<(usize, &'a str)>; 5],
    /// 刻み方（X・Y・Z の順）。
    scales: [Option<(usize, Spacing)>; 3],
    /// そろえる軸のチェック（X・Y・Z の順）。
    align: Option<(usize, [bool; 3])>,
}

impl<'a> Marks<'a> {
    /// 引数 `name=value`（並びの番号 `seq`）が欄・刻み方・そろえなら控えて真（知らない値は読み飛ばし、前の値のまま）。
    fn read(&mut self, seq: usize, name: &str, value: &'a str, view: &View) -> bool {
        if let Some(k) = ["x", "y", "z", "color", "size"]
            .iter()
            .position(|n| *n == name)
        {
            let value = renamed(value);
            if chosen(view, value) {
                self.dims[k] = Some((seq, value));
            }
            return true;
        }
        if let Some(k) = SCALE_NAMES.iter().position(|n| *n == name) {
            if let Some(s) = Spacing::parse(value) {
                self.scales[k] = Some((seq, s));
            }
            return true;
        }
        if name == "align" {
            let mut marks = [false; 3];
            for c in value.chars() {
                if let Some(k) = AXIS_LETTERS.iter().position(|l| *l == c) {
                    marks[k] = true;
                }
            }
            self.align = Some((seq, marks));
            return true;
        }
        false
    }

    /// `self` と `other` を重ねた控え（置き場ごとに、後に書いた方）。
    fn merged(&self, other: &Self) -> Self {
        Self {
            dims: std::array::from_fn(|k| later(self.dims[k], other.dims[k])),
            scales: std::array::from_fn(|k| later(self.scales[k], other.scales[k])),
            align: later(self.align, other.align),
        }
    }

    /// 欄の id（X・Y・Z・色・大きさの順）。
    fn dims(&self) -> [Option<&'a str>; 5] {
        self.dims.map(|d| d.map(|(_, id)| id))
    }

    /// 軸 `k` の刻み方。
    fn scale(&self, k: usize) -> Option<Spacing> {
        self.scales[k].map(|(_, s)| s)
    }

    /// そろえる軸のチェック。
    fn align(&self) -> Option<[bool; 3]> {
        self.align.map(|(_, marks)| marks)
    }
}

/// 並びの番号の付いた 2 つの値のうち、後に書いた方（片方だけなら、それ）。
fn later<T: Copy>(a: Option<(usize, T)>, b: Option<(usize, T)>) -> Option<(usize, T)> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.0 > a.0 { b } else { a }),
        (a, None) => a,
        (None, b) => b,
    }
}

/// 刻み方の引数の名（X・Y・Z の順）。
const SCALE_NAMES: [&str; 3] = ["xscale", "yscale", "zscale"];

/// 結びの id の形（英小文字で始まり、英小文字・数字・`-`。受け渡しの定めの `joined` の `id`）か。
fn joined_id(value: &str) -> bool {
    value.starts_with(|c: char| c.is_ascii_lowercase()) && frame::slug(value)
}

/// URL の `%` の形（`%E5%BD%B9` など）を戻す（`+` は空白にしない。`#` の後ろは form の形でないため）。形が壊れている・UTF-8 にならない字は無い。
fn unescape(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = bytes.get(i + 1..i + 3)?;
            // from_str_radix は頭の + を受けるので、先に 16 進の 2 字かを見る。
            if !hex.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            out.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// 選んだ点の鍵。選んだ点を、点の番号でなく、点のまとめの鍵（[`View::key`]: 時刻の列の枠と、frame の `key` の印の列
/// （隠した列も含む）の値の字）で持つ（読み直しで点の並びがずれても、同じ点を選んだままにする。名の表の番号でなく名
/// そのものなので、表の並びにも因らない）。使用量の frame では、セッションは隠した id の列（`sessionId`）で引くので、名の同じ 2 つの
/// セッションも別の点。
///
/// `data-selected` に書く字（[`Chosen::text`]）は、鍵とは別に、今の答えの点の `セッション|枠の初めの時刻|モデル|agent type` の形
/// （使用量の frame の id の列。無い列は空の名。読み直しで引き直す時に作り直す）。
#[derive(Clone, Debug)]
pub struct Chosen {
    key: Key,
    text: String,
}

/// 鍵が同じなら同じ点（字は、読み直しでセッションの名が替わっても、同じ点のまま）。
impl PartialEq for Chosen {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Eq for Chosen {}

impl Chosen {
    /// 点 `i` の鍵。無い点は無い。
    pub fn of(view: &View, i: usize) -> Option<Self> {
        let key = view.key(i)?;
        let start = start_ms(view, i)
            .map(|ms| utc(ms.div_euclid(1000)))
            .unwrap_or_default();
        let text = format!(
            "{}|{start}|{}|{}",
            view.text("session", i),
            view.text("model", i),
            view.text("agent", i)
        );
        Some(Self { key, text })
    }

    /// 入口の URL の `pick=` の鍵（字は、答えが届いて引き直す時に作る。[`crate::space::Room`] の `answered`）。
    pub fn waiting(key: Key) -> Self {
        Self {
            key,
            text: String::new(),
        }
    }

    /// 鍵。
    pub fn key(&self) -> &Key {
        &self.key
    }

    /// この鍵の点の番号。無ければ無い（答えが替わって、その点が無くなった）。点を 1 つずつ見る（答えが届いた時だけ呼ぶ）。
    pub fn find(&self, view: &View) -> Option<usize> {
        (0..view.len()).find(|i| view.key(*i).as_ref() == Some(&self.key))
    }

    /// 1 つの字にした鍵（`セッション|枠の初めの時刻|モデル|agent type`。時刻は UTC の RFC 3339 で、秒より下は書かない。時刻の無い
    /// 点は空）。`data-selected` に書く。
    pub fn text(&self) -> String {
        self.text.clone()
    }
}

/// 点 `i` の時の枠の初めの時刻（UNIX の時刻。ミリ秒）。時刻の列の枠（点のまとめと同じ枠）が無ければ点の時刻。
/// 時刻の無い点は無い。
fn start_ms(view: &View, i: usize) -> Option<i64> {
    let t_ms = view.t_ms(i)?;
    Some(match view.bucket_ms() {
        Some(ms) if ms > 0 => t_ms.div_euclid(ms) * ms,
        _ => t_ms,
    })
}

/// 次に読む問い（`/api/frame` の期間。RFC 3339 の UTC の字）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub from: String,
    pub to: String,
    /// 読むデータソースの名。既定のデータソースなら無い（`source` を付けない）。
    pub source: Option<String>,
    /// 読む表の名（結びの表）。データソースの既定の表なら無い（`table` を付けない）。
    pub table: Option<String>,
}

impl Request {
    /// 今（UNIX の時刻。ミリ秒）から `seconds` 秒遡る期間。秒より下は切り捨てる。
    pub fn back(now_ms: i64, seconds: i64) -> Self {
        let to = now_ms.div_euclid(1000);
        Self {
            from: utc(to - seconds),
            to: utc(to),
            source: None,
            table: None,
        }
    }

    /// 読む先の path と引数（`/api/frame?from=…&to=…`。既定でないデータソースなら `&source=<名>` を、既定でない表なら `&table=<名>` を
    /// 足す）。時刻は UTC の `Z` の字、データソースの名と表の名は英小文字・数字・`-` なので、そのまま書ける。
    pub fn path(&self) -> String {
        let mut path = format!("/api/frame?from={}&to={}", self.from, self.to);
        if let Some(source) = &self.source {
            path = format!("{path}&source={source}");
        }
        if let Some(table) = &self.table {
            path = format!("{path}&table={table}");
        }
        path
    }
}

/// UNIX の秒を、UTC の RFC 3339 の字にする（字にできない時刻は空）。
fn utc(seconds: i64) -> String {
    OffsetDateTime::from_unix_timestamp(seconds)
        .ok()
        .and_then(|t| t.format(&Rfc3339).ok())
        .unwrap_or_default()
}

/// 読めなかった訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// hexascope のサーバーにつながらない。
    Connect,
    /// サーバーがデータソースに聞けなかった（`/api/frame` の 502）。
    Source,
    /// データソースに届いたが、サーバーが答えを断った（`/api/frame` の 502 で、本文の `code` が `errors.source.type`・
    /// `errors.source.invalid`・`errors.source.mismatch`・`errors.source.tooLarge`。型・形・問いとの照らし・大きさ）。
    SourceUnreadable,
    /// データソースが、問いを断った（`/api/frame` の 502 で、本文の `code` が `errors.source.refused`。値はデータソースの
    /// 答えた 4xx の状態の番号）。長い期間を断るデータソースがある。
    SourceRefused(u16),
    /// サーバーが混んでいるか、時間がかかりすぎた（503）。
    Busy,
    /// ほかの状態の答え。
    Status(u16),
    /// 答えを読めない（frame の形でない。[`Frame::parse`] が断った）。
    Unreadable,
}

impl Failure {
    /// データソース `source`（データソースの名。名を知らない既定のデータソースなら、一般の語）を読んだ時の、帯と初めて届かない時の画面の題（訳ごと）。
    pub fn title_for(self, source: &str) -> String {
        match self {
            // データソースの名を出すのは、データソースに聞けなかった時だけ（ほかの訳で出すと、見る人をデータソースに向けてしまう）。
            Failure::Source => t_args("failure-source-title", &[("source", source.into())]),
            Failure::Connect => t("failure-connect-title"),
            Failure::Busy => t("failure-busy-title"),
            Failure::SourceUnreadable => t_args(
                "failure-source-unreadable-title",
                &[("source", source.into())],
            ),
            // 状態の番号は数え上げでないので、字で渡す（`1,000` のような形にしない）。
            Failure::SourceRefused(status) => t_args(
                "failure-source-refused-title",
                &[
                    ("source", source.into()),
                    ("status", status.to_string().into()),
                ],
            ),
            Failure::Status(_) | Failure::Unreadable => t("failure-unreadable-title"),
        }
    }

    /// データソース `source` を読んだ時の、画面に出す訳の字。
    pub fn text_for(self, source: &str) -> String {
        match self {
            Failure::Connect => t("failure-connect"),
            Failure::Source => t_args("failure-source", &[("source", source.into())]),
            Failure::Busy => t("failure-busy"),
            // 状態の番号は数え上げでないので、字で渡す（`1,000` のような形にしない）。
            Failure::Status(status) => {
                t_args("failure-status", &[("status", status.to_string().into())])
            }
            Failure::SourceUnreadable => {
                t_args("failure-source-unreadable", &[("source", source.into())])
            }
            Failure::SourceRefused(_) => t("failure-source-refused"),
            Failure::Unreadable => t("failure-unreadable"),
        }
    }
}

/// `/api/frame` の答え（状態と本文）を、frame か、読めなかった訳にする。502 は、本文の `code` で、データソースに届かない
/// （[`Failure::Source`]。`errors.source.upstream`・知らない code・読めない本文）と、
/// 届いたが答えを断った（[`Failure::SourceUnreadable`]）と、データソースが問いを断った（[`Failure::SourceRefused`]。`values.n` が
/// 4xx の番号でなければ届かない）に分ける。200 と 502 のほかは、本文を読まない。
pub fn read(status: u16, body: &[u8]) -> Result<Frame, Failure> {
    match status {
        200 => std::str::from_utf8(body)
            .ok()
            .and_then(|text| Frame::parse(text).ok())
            .ok_or(Failure::Unreadable),
        502 => {
            let answer = serde_json::from_slice::<serde_json::Value>(body).ok();
            match answer.as_ref().and_then(|a| a.get("code")?.as_str()) {
                Some(
                    "errors.source.type"
                    | "errors.source.invalid"
                    | "errors.source.mismatch"
                    | "errors.source.tooLarge",
                ) => Err(Failure::SourceUnreadable),
                Some("errors.source.refused") => Err(answer
                    .as_ref()
                    .and_then(|a| a.pointer("/values/n")?.as_u64())
                    .and_then(|n| u16::try_from(n).ok())
                    .filter(|n| (400..500).contains(n))
                    .map_or(Failure::Source, Failure::SourceRefused)),
                _ => Err(Failure::Source),
            }
        }
        503 => Err(Failure::Busy),
        other => Err(Failure::Status(other)),
    }
}

/// agent type の解説（roster の docs の `agents.json`）の、読みの状態。hexascope は解説を持たず、開いている間だけ持つ。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Docs {
    /// 設定が無い（`/api/config` の `agentDocs` が `null`）か、まだ読み始めていない。解説を出さない。
    #[default]
    Off,
    /// 読んでいる間。解説を出さない（読み直しの間は、前の表を出したまま）。
    Loading,
    /// 読めた表。
    Ready(AgentDocs),
    /// 読めなかった（設定の道・docs の JSON のどちらか）。解説を出さない（図を見るのは妨げない）。
    Failed,
}

impl Docs {
    /// 出す表（読めた時だけ）。
    pub fn table(&self) -> Option<&AgentDocs> {
        match self {
            Self::Ready(docs) => Some(docs),
            _ => None,
        }
    }

    /// 状態の id（`data-docs`）: `off`・`loading`・`ready`・`failed`。
    pub fn id(&self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Loading => "loading",
            Self::Ready(_) => "ready",
            Self::Failed => "failed",
        }
    }
}

/// `/api/config` の答えを読む。200 のほか・読めない本文は誤り。解説の URL（`agentDocs`）のほかの欄は読み飛ばす。
pub fn read_config(status: u16, body: &[u8]) -> Result<Config, String> {
    if status != 200 {
        return Err(format!("/api/config が {status}"));
    }
    let config: serde_json::Value =
        serde_json::from_slice(body).map_err(|e| format!("/api/config を読めない: {e}"))?;
    let agent_docs = match config.get("agentDocs") {
        Some(serde_json::Value::String(url)) => Some(url.clone()),
        Some(serde_json::Value::Null) => None,
        _ => return Err("/api/config の agentDocs が字でも null でもない".to_owned()),
    };
    Ok(Config { agent_docs })
}

/// 解説の JSON（`source` から読んだ答え）を、確かめた表にする。200 のほか・大きすぎる本文・読めない本文は誤り。
pub fn read_docs(source: &str, status: u16, body: &[u8]) -> Result<AgentDocs, String> {
    if status != 200 {
        return Err(format!("{source} が {status}"));
    }
    if body.len() > agent_docs::BODY_MAX {
        return Err(format!(
            "{source} の本文が大きすぎる（{} バイト）",
            body.len()
        ));
    }
    let raw = serde_json::from_slice(body).map_err(|e| format!("{source} を読めない: {e}"))?;
    AgentDocs::from_raw(source, raw)
}

/// データソースの一覧（`/api/sources`）のデータソース 1 つ: 名と、表の一覧（`tables` の名の並び。並びの初めが既定の表。書かれていなければ無い）と、
/// サーバーが最後に読めた frame の題（`title`。まだ読んでいなければ無い）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub tables: Option<Vec<String>>,
    pub title: Option<frame::Text>,
}

impl From<String> for Listed {
    /// 表の一覧と題を知らないデータソース。
    fn from(name: String) -> Self {
        Self {
            name,
            tables: None,
            title: None,
        }
    }
}

/// データソースの一覧（`/api/sources` の答え）: データソースの並び（server の設定に書いた順）と、既定のデータソースの名（`default`）と、
/// 前の名から今の名への読み替え（`aliases`。書いた順）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub sources: Vec<Listed>,
    /// 既定のデータソースの名（`/api/frame` に `source` を付けない問いが読むデータソース）。答えの `default` が並びに在る名なら
    /// それ、そうでなければ並びの初めの名。並びが空なら無い。
    pub default: Option<String>,
    pub aliases: Vec<(String, String)>,
}

impl From<&str> for Listed {
    fn from(name: &str) -> Self {
        name.to_owned().into()
    }
}

/// `/api/sources` の答えを、データソースの並び（書かれた順のまま）と既定のデータソースの名にする。200 のほか・読めない本文は誤り
/// （画面は、既定のデータソースだけを読む）。データソースの名の形でない名・2 度目の名・名の無い物は捨てる（種類 `kind` は読まない）。
/// 既定の名は `default`（並びに在る名だけ。無ければ並びの初めの名）。データソースごとの
/// `tables` は、表の名の並びにする（見せる名 `label` は読まない）。`title` は、日本語か英語の字が在る時だけ読む。`aliases`（前の名 → 今の名）は、
/// 両方がデータソースの名の形で、今の名が並びに在り、前の名が並びに無い物だけを読む（ほかは捨てる。無ければ空）。
pub fn read_sources(status: u16, body: &[u8]) -> Result<Listing, String> {
    if status != 200 {
        return Err(format!("/api/sources が {status}"));
    }
    let answer: serde_json::Value =
        serde_json::from_slice(body).map_err(|e| format!("/api/sources を読めない: {e}"))?;
    let Some(list) = answer.get("sources").and_then(|s| s.as_array()) else {
        return Err("/api/sources の sources が並びでない".to_owned());
    };
    let mut names: Vec<Listed> = Vec::new();
    for source in list {
        let Some(name) = source.get("name").and_then(|n| n.as_str()) else {
            continue;
        };
        if !frame::slug(name) {
            continue;
        }
        // 表の一覧: 各項の名（表の名の形の字だけ。2 度目は捨てる）。`tables` が並びでなければ、一覧を知らないデータソース。
        let tables = source
            .get("tables")
            .and_then(|t| t.as_array())
            .map(|items| {
                let mut tables: Vec<String> = Vec::new();
                for table in items.iter().filter_map(|t| t.get("name")?.as_str()) {
                    if frame::slug(table) && !tables.iter().any(|t| t == table) {
                        tables.push(table.to_owned());
                    }
                }
                tables
            });
        let title = source.get("title").map(|t| {
            let lang = |key: &str| t.get(key)?.as_str().map(str::to_owned);
            frame::Text {
                ja: lang("ja"),
                en: lang("en"),
            }
        });
        let title = title.filter(|t| !t.is_empty());
        if !names.iter().any(|n| n.name == name) {
            names.push(Listed {
                name: name.to_owned(),
                tables,
                title,
            });
        }
    }
    let default = answer
        .get("default")
        .and_then(|d| d.as_str())
        .filter(|d| names.iter().any(|n| n.name == *d))
        .or(names.first().map(|n| n.name.as_str()))
        .map(str::to_owned);
    let mut aliases: Vec<(String, String)> = Vec::new();
    if let Some(map) = answer.get("aliases").and_then(|a| a.as_object()) {
        for (old, now) in map {
            let Some(now) = now.as_str() else {
                continue;
            };
            let listed = |name: &str| names.iter().any(|n| n.name == name);
            if frame::slug(old) && frame::slug(now) && !listed(old) && listed(now) {
                aliases.push((old.clone(), now.to_owned()));
            }
        }
    }
    Ok(Listing {
        sources: names,
        default,
        aliases,
    })
}

/// 画面に渡す設定（`/api/config` の答え）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// agent type の解説の JSON の URL（無ければ解説を出さない）。
    pub agent_docs: Option<String>,
}

/// 画面の今の状態（wasm の時、`document.body` の `data-` の欄に書く。e2e の試験が読む）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// `loading`（初めの読みの間）・`ready`（行を出している）・`error`（初めの読みで届かなかった）。
    pub state: &'static str,
    /// まとめる前の行の数。
    pub rows: usize,
    /// 点（まとめた行）の数。
    pub points: usize,
    /// 最後に触った図の id（`scatter`・`space`）。
    pub view: &'static str,
    /// 割り当てた欄の id（今の画面の割り当て）。
    pub x: String,
    pub y: String,
    pub color: String,
    pub size: String,
    /// 空間の Z 軸の欄の id。散布図の時は空。
    pub z: String,
    /// X・Y 軸の刻み方の id（`log`・`linear`。今の画面の割り当て）。数でない欄の軸は空。
    pub x_scale: &'static str,
    pub y_scale: &'static str,
    /// 空間の Z 軸の刻み方の id。数でない欄・散布図の時は空。
    pub z_scale: &'static str,
    /// 今の画面で、そろえが効いている軸の字（`xy`・`xyz` など。そろえていなければ空）。
    pub align: String,
    /// 空間で、カテゴリの区画の帯と境の線を描いた軸の字（`xy` など。[`Status::align`] と同じ形。描いていなければ空）。
    /// 既定の目で量るので、回しても寄っても替わらない。散布図の時は空。
    pub bands: String,
    /// 散布図で、カテゴリの区画の帯と境の線を描いた軸の字（`x`・`y`・`xy`。描いていなければ空）。今の範囲で量るので、
    /// 寄せると替わる。散布図の枚が見えていない時は空。
    pub scatter_bands: String,
    /// 今の画面のそろえの状態（[`Note::id`]: `aligned`・`free`・`squashed`・`none`）。
    pub align_note: &'static str,
    /// 選んだ点の鍵の字（[`Chosen::text`]）。選んでいない時と、散布図の時は空。
    pub selected: String,
    /// 今の画面の割り当ての欄のうち、用語の項（列の `term`）の在る物（`<置き場>=<URL>` を空白で並べる。置き場は
    /// `x`・`y`・`z`・`color`・`size` の順）。無ければ空。
    pub terms: String,
    /// 選んだ点の、右の盤に出す欄の値からの link（列の `links` の型に点の値を埋めた物）を `<列の id>=<URL>` で空白に並べた物
    /// （欄は右の盤の並び、同じ欄の link は書かれた順）。選んでいない時と、link が無い時は空。
    pub links: String,
    /// 空間の点を描いた道（`painter`）。散布図の時は空。
    pub renderer: &'static str,
    /// 空間で描いた点の数（目の前に写った点。時の窓の外の灰の点も数える）。散布図の時は 0。
    pub drawn: usize,
    /// 空間で、時の窓の内に描いた点のうち、いちばん手前の点の中心（画面の点の単位の `x,y`。e2e が、その画素に点が
    /// 描かれたかを見る）。窓が無ければ、描いた点のうち、いちばん手前の点。描いた点が無い時と、散布図の時は空。
    pub probe: String,
    /// 空間で、時の窓の外に描いた点（灰）のうち、いちばん手前の点の中心（`probe` と同じ形）。窓が無い時・窓の外の点を
    /// 描いていない時と、散布図の時は空。
    pub probe_outside: String,
    /// 空間の原点（3 本の軸が始まる角。[`hexascope_core::ORIGIN`]）の丸の中心（`probe` と同じ形。丸は点の後に描くので、
    /// その画素は丸の色になる。e2e が見る）。原点が目の後ろで写らない時・寄って枠の外へ写る時と、散布図の時は空。
    pub origin: String,
    /// 時の窓（[`hexascope_core::Window::text`]。`<始め>/<終わり>` の RFC 3339）。無ければ空。
    pub window: String,
    /// 再生しているか。
    pub playing: bool,
    /// 時の窓の内で、絞りに合う点の数。窓が無く絞りも空なら、点の数と同じ。
    pub inside: usize,
    /// 表の行の数（時の窓の内で、絞りに合う点）。
    pub listed: usize,
    /// 絞りの字。
    pub filter: String,
    /// 途中までなら、その訳（`pages`・`time`）。全部なら `false`。
    pub truncated: &'static str,
    /// 見えている枚（`scatter`・`space`・`table` の順で、見えている物を `,` でつなぐ）。
    pub panes: String,
    /// 表の並べ（`data-sort`。`-<列の id>` は大きい順、`<列の id>` は小さい順。並べていなければ空）。
    pub sort: String,
    /// 空間の目（`data-eye`。横の回り・縦の傾き・遠さを小数 2 桁で `,` につなぐ。URL の `eye=` と同じ形）。
    pub eye: String,
    /// 表が出ているか（`open`）、しまってあるか（`shut`）。
    pub sheet: &'static str,
    /// 最後に読めた時刻（答えの `asOf`）。まだ読めていなければ空。
    pub as_of: String,
    /// 画面の言語の id（`ja`・`en`）。
    pub lang: &'static str,
    /// agent type の解説の読みの状態（[`Docs::id`]）。
    pub docs: &'static str,
    /// 今のデータソースの名（`data-source`。既定のデータソースを読んでいて、その名をまだ知らなければ空）。
    pub source: String,
    /// 左の盤のデータソースの切り替えに出しているデータソースの名（`data-sources`。`,` でつなぐ）。切り替えを出していなければ空。
    pub sources: String,
    /// データソースの切り替えの button の中心（`data-sources-at`。画面の点の単位の `x,y` を、`sources` の順に `;` でつなぐ）。
    /// 切り替えを描いていなければ空。
    pub sources_at: String,
    /// 今の点の種類（`data-kind`。`source`（データソースのまま）・`joined`（名を付けた結び））。
    pub kind: &'static str,
    /// 今の結びの id（`data-joined`）。データソースのままなら空。
    pub joined: String,
    /// 左の盤の点の種類の段に出している結びの id（`data-kinds`。`,` でつなぐ）。段を出していなければ空。
    pub kinds: String,
    /// 点の種類の段の button の中心（`data-kinds-at`。`sources_at` と同じ形で、頭が「データソースのまま」、後が `kinds` の順）。
    /// 段を描いていなければ空。
    pub kinds_at: String,
    /// 結べなかった物の数（`data-unmatched`。表ごとに `<鍵の無い行>/<相手の無い鍵>` を、結びの表の順に `,` でつなぐ）。
    /// 結んだ点を出していなければ空。
    pub unmatched: String,
    /// 選んだ結んだ点の、表ごとの素の行の数（`data-raw-rows`。結びの表の順に `,` でつなぐ）。選んでいない時・データソースのままの時は空。
    pub raw_rows: String,
    /// 結びを描けない訳の id（`data-join-failure`。`read`・`table`・`entity`・`within`・`missing`）。無ければ空。
    pub join_failure: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexascope_core::{Answer, usage_frame};

    /// 試験の道具: 行の無い見本の使用量の frame の写し（欄の id と刻み方を読む試験の列）。
    fn usage() -> &'static View {
        static USAGE: std::sync::LazyLock<View> =
            std::sync::LazyLock::new(|| View::from_frame(&usage_frame(&Answer::default(), None)));
        &USAGE
    }

    /// 試験の道具: 答えを使用量の frame（[`usage_frame`]）にして写す。セッションの id の表が無い答えは、セッションの名を id にする（行を
    /// 足しても id が替わらない）。
    fn usage_view(answer: &Answer) -> View {
        let mut answer = answer.clone();
        if answer.session_ids.is_empty() {
            answer.session_ids = answer.sessions.clone();
        }
        View::from_frame(&usage_frame(&answer, None))
    }

    use crate::i18n::Lang;

    #[test]
    fn 入口の_source_はデータソースの名の形だけを読み_空と形の悪い字は無い() {
        let source = |hash: &str| Start::parse(hash, usage()).source;
        assert_eq!(source("#source=e2e"), Some("e2e".to_owned()));
        assert_eq!(
            source("#source=ci-runs2&days=7"),
            Some("ci-runs2".to_owned())
        );
        // 既定のデータソースの名かは、ここでは見ない（一覧が届いてから、画面が見る）。
        assert_eq!(source("#source=castlist"), Some("castlist".to_owned()));
        // 空・データソースの名の形でない字は無い（既定のデータソース）。
        for hash in ["", "#source=", "#source=E2E", "#source=-a", "#source=a%20b"] {
            assert_eq!(source(hash), None, "{hash}");
        }
        // 同じ名が 2 度在れば、後の物（読めない字は読み飛ばし、前の物のまま）。
        assert_eq!(source("#source=a&source=b"), Some("b".to_owned()));
        assert_eq!(source("#source=a&source=B"), Some("a".to_owned()));
    }

    #[test]
    fn 選んだデータソースの問いには_source_を付け_既定のデータソースには付けない() {
        let mut request = Request::back(NOW, 7 * DAY);
        assert_eq!(request.source, None);
        assert_eq!(
            request.path(),
            "/api/frame?from=2026-11-21T12:34:56Z&to=2026-11-28T12:34:56Z"
        );
        request.source = Some("e2e".to_owned());
        assert_eq!(
            request.path(),
            "/api/frame?from=2026-11-21T12:34:56Z&to=2026-11-28T12:34:56Z&source=e2e"
        );
    }

    #[test]
    fn 結びの表の問いには_既定でない表に_table_を付ける() {
        let mut request = Request::back(NOW, 7 * DAY);
        assert_eq!(request.table, None);
        request.table = Some("usage".to_owned());
        assert_eq!(
            request.path(),
            "/api/frame?from=2026-11-21T12:34:56Z&to=2026-11-28T12:34:56Z&table=usage"
        );
        request.source = Some("e2e".to_owned());
        assert_eq!(
            request.path(),
            "/api/frame?from=2026-11-21T12:34:56Z&to=2026-11-28T12:34:56Z&source=e2e&table=usage"
        );
    }

    #[test]
    fn データソースの一覧は書かれた順の名の並びで_何も足さず_読めなければ誤り() {
        let body = br#"{"sources":[{"name":"e2e","kind":"external"},{"name":"castlist","kind":"external"},{"name":"ci-runs","kind":"external"}],"default":"castlist","aliases":{}}"#;
        assert_eq!(
            read_sources(200, body).map(|l| l.sources),
            Ok(vec!["e2e".into(), "castlist".into(), "ci-runs".into()])
        );
        // castlist が無くても足さない。データソースの名の形でない名・2 度目の名・名の無い物は捨てる。
        let body = br#"{"sources":[{"name":"e2e"},{"name":"Bad"},{"name":"e2e"},{"kind":"external"},{"name":"ci-runs"}]}"#;
        assert_eq!(
            read_sources(200, body),
            Ok(Listing {
                sources: vec![Listed::from("e2e"), "ci-runs".into()],
                default: Some("e2e".to_owned()),
                aliases: Vec::new(),
            })
        );
        // 並びが空なら、既定のデータソースの名も無い。
        assert_eq!(
            read_sources(200, br#"{"sources":[],"default":"e2e"}"#),
            Ok(Listing::default())
        );
        assert!(read_sources(404, b"{}").is_err());
        assert!(read_sources(200, b"not json").is_err());
        assert!(read_sources(200, br#"{"sources":"castlist"}"#).is_err());
    }

    #[test]
    fn 既定のデータソースは一覧の_default_で_無いか並びに無い名なら初めの名() {
        let default = |body: &str| read_sources(200, body.as_bytes()).unwrap().default;
        let sources =
            r#""sources":[{"name":"e2e","kind":"external"},{"name":"ci-runs","kind":"external"}]"#;
        assert_eq!(
            default(&format!(r#"{{{sources},"default":"ci-runs"}}"#)).as_deref(),
            Some("ci-runs")
        );
        // `default` が無い・並びに無い名・字でないなら、並びの初めの名。
        for rest in ["", r#","default":"gone""#, r#","default":7"#] {
            assert_eq!(
                default(&format!("{{{sources}{rest}}}")).as_deref(),
                Some("e2e"),
                "{rest}"
            );
        }
    }

    #[test]
    fn データソースの一覧の_title_は字の在る時だけ_aliases_は今の名が在り前の名が無い物だけ() {
        let body = r#"{
            "sources": [
                {"name": "castlist", "kind": "external"},
                {"name": "request-intervals", "kind": "external", "title": {"ja": "リクエストの間隔と cache", "en": "Cache gaps"}},
                {"name": "ci-runs", "title": {"en": "CI runs", "ja": 7}},
                {"name": "bare", "title": {}}
            ],
            "aliases": {
                "castlist-cache": "request-intervals",
                "gone": "missing",
                "ci-runs": "request-intervals",
                "Bad": "request-intervals",
                "number": 1
            }
        }"#;
        let listing = read_sources(200, body.as_bytes()).unwrap();
        let titles: Vec<_> = listing
            .sources
            .iter()
            .map(|l| (l.name.as_str(), l.title.clone()))
            .collect();
        let text = |ja: Option<&str>, en: Option<&str>| {
            Some(frame::Text {
                ja: ja.map(str::to_owned),
                en: en.map(str::to_owned),
            })
        };
        assert_eq!(
            titles,
            [
                ("castlist", None),
                (
                    "request-intervals",
                    text(Some("リクエストの間隔と cache"), Some("Cache gaps"))
                ),
                ("ci-runs", text(None, Some("CI runs"))),
                ("bare", None),
            ]
        );
        assert_eq!(
            listing.aliases,
            [("castlist-cache".to_owned(), "request-intervals".to_owned())]
        );
    }

    #[test]
    fn データソースの一覧の_tables_は表の名の並びで読み_形の悪い名は捨て_無いか並びでなければ無い()
    {
        let body = br#"{"sources":[
            {"name":"castlist","kind":"external","tables":[{"name":"usage","label":{"ja":"Usage"}},{"name":"events"}]},
            {"name":"e2e","kind":"external"},
            {"name":"tracker","tables":[{"name":"issues"},{"name":"Bad"},{"label":{}},{"name":"issues"}]},
            {"name":"odd","tables":"issues"}
        ]}"#;
        let listed = |name: &str, tables: Option<&[&str]>| Listed {
            name: name.to_owned(),
            tables: tables.map(|t| t.iter().map(|n| (*n).to_owned()).collect()),
            title: None,
        };
        assert_eq!(
            read_sources(200, body).map(|l| l.sources),
            Ok(vec![
                listed("castlist", Some(&["usage", "events"])),
                listed("e2e", None),
                listed("tracker", Some(&["issues"])),
                listed("odd", None),
            ])
        );
    }

    /// 2026-11-28T12:34:56.789Z（UNIX の時刻。ミリ秒）。
    const NOW: i64 = 1_795_869_296_789;
    /// 1 日（秒）。
    const DAY: i64 = 24 * 60 * 60;

    #[test]
    fn 期間は_1_時間_1_日_7_日_31_日_90_日_1_年_初めは_31_日() {
        let table = [
            (Period::Hour, 60 * 60, ("hours", "1"), "1 時間"),
            (Period::Day, DAY, ("days", "1"), "1 日"),
            (Period::Week, 7 * DAY, ("days", "7"), "7 日"),
            (Period::Month, 31 * DAY, ("days", "31"), "31 日"),
            (Period::Quarter, 90 * DAY, ("days", "90"), "90 日"),
            (Period::Year, 365 * DAY, ("days", "365"), "1 年"),
        ];
        assert_eq!(table.map(|row| row.0), Period::ALL);
        for (period, seconds, param, label) in table {
            assert_eq!(period.seconds(), seconds, "{period:?}");
            assert_eq!(period.param(), param, "{period:?}");
            assert_eq!(period.label(), label, "{period:?}");
        }
        assert_eq!(Period::default(), Period::Month);
    }

    #[test]
    fn 既定の割り当ては_時刻と金額_色はモデル_大きさは出力トークン() {
        assert_eq!(
            Slots::default(),
            Slots {
                x: "time".into(),
                y: "cost".into(),
                color: "model".into(),
                size: "outputTokens".into(),
                spacing: Spacings::default(),
                align: Aligns::default(),
            }
        );
    }

    #[test]
    fn 初めの状態は_hash_の引数で決まり_何も無ければ既定() {
        // 何も無い（`#` だけ・空）なら、既定（31 日・時刻と金額・モデルの色・出力トークンの大きさ）。
        for hash in ["", "#"] {
            assert_eq!(Start::parse(hash, usage()), Start::default(), "{hash:?}");
        }
        assert_eq!(Start::default().period, Period::Month);
        assert_eq!(Start::default().slots, Slots::default());
        // どの引数も在る。
        let all = Start {
            period: Period::Week,
            slots: Slots {
                x: "model".into(),
                y: "cost".into(),
                color: "role".into(),
                size: "apiRequestCount".into(),
                spacing: Spacings::default(),
                align: Aligns::default(),
            },
            pinned: Pinned {
                scatter: [true; 4],
                ..Pinned::default()
            },
            ..Start::default()
        };
        assert_eq!(
            Start::parse(
                "#days=7&x=model&y=cost&color=role&size=apiRequestCount",
                usage()
            ),
            all
        );
        // 頭の `#` は無くてもよい。並びは問わない。
        assert_eq!(
            Start::parse(
                "size=apiRequestCount&color=role&y=cost&x=model&days=7",
                usage()
            ),
            all
        );
        // 在る引数だけが替わり、ほかは既定のまま。
        assert_eq!(
            Start::parse("#days=90", usage()),
            Start {
                period: Period::Quarter,
                ..Start::default()
            }
        );
        assert_eq!(
            Start::parse("#color=session", usage()),
            Start {
                slots: Slots {
                    color: "session".into(),
                    ..Slots::default()
                },
                pinned: Pinned {
                    scatter: [false, false, true, false],
                    ..Pinned::default()
                },
                ..Start::default()
            }
        );
    }

    #[test]
    fn hash_の_days_と_hours_は_選べる期間の長さだけ_欄は_id_のどれも() {
        for period in Period::ALL {
            let (name, value) = period.param();
            let hash = format!("#{name}={value}");
            assert_eq!(Start::parse(&hash, usage()).period, period, "{hash}");
        }
        // 欄の id は、どの欄も、どの置き場にも書ける（大文字と小文字は分ける）。
        for c in usage().choices() {
            let id = usage().fields()[c].name.as_str();
            let start = Start::parse(&format!("#x={id}&y={id}&color={id}&size={id}"), usage());
            assert_eq!(
                start.slots,
                Slots {
                    x: id.into(),
                    y: id.into(),
                    color: id.into(),
                    size: id.into(),
                    spacing: Spacings::default(),
                    align: Aligns::default(),
                },
                "{id}"
            );
        }
    }

    #[test]
    fn hash_の知らない名と値は読み飛ばし_そこは既定のまま() {
        // 知らない値（選べない日の数・数でない字・知らない欄・大文字と小文字の違い・空）。
        for hash in [
            "#days=8",
            "#days=0",
            "#days=-7",
            "#days=7.0",
            "#days= 7",
            "#days=week",
            "#days=",
            "#hours=24",
            "#hours=2",
            "#hours=0",
            "#x=nope",
            "#x=Model",
            "#size=outputtokens",
            "#color=",
            "#y=%63ost",
        ] {
            assert_eq!(Start::parse(hash, usage()), Start::default(), "{hash}");
        }
        // 知らない名・`=` の無い物・空の組。
        for hash in [
            "#w=model",
            "#Days=7",
            "#days",
            "#x",
            "#&&",
            "#=7",
            "#from=2026-01-01",
        ] {
            assert_eq!(Start::parse(hash, usage()), Start::default(), "{hash}");
        }
        // 読めない物が混じっていても、読める物は読む。
        assert_eq!(
            Start::parse(
                "#days=8&x=model&nope=1&&y=nope&size=apiRequestCount&color",
                usage()
            ),
            Start {
                period: Period::Month,
                slots: Slots {
                    x: "model".into(),
                    size: "apiRequestCount".into(),
                    ..Slots::default()
                },
                pinned: Pinned {
                    scatter: [true, false, false, true],
                    ..Pinned::default()
                },
                ..Start::default()
            }
        );
        // 同じ名が 2 度在れば、後の物（後の物が読めなければ、前の物のまま）。
        assert_eq!(
            Start::parse("#days=7&days=90", usage()).period,
            Period::Quarter
        );
        assert_eq!(Start::parse("#days=7&days=8", usage()).period, Period::Week);
        // `hours` と `days` は同じ置き場（期間）。後に書いた読める物。
        assert_eq!(
            Start::parse("#hours=1&days=8", usage()).period,
            Period::Hour
        );
        assert_eq!(
            Start::parse("#days=1&hours=24", usage()).period,
            Period::Day
        );
        assert_eq!(
            Start::parse("#days=1&hours=1", usage()).period,
            Period::Hour
        );
        assert_eq!(
            Start::parse("#hours=1&days=7", usage()).period,
            Period::Week
        );
        assert_eq!(
            Start::parse("#x=model&x=session", usage()).slots.x,
            "session"
        );
    }

    #[test]
    fn hash_の_recorded_は知らない名として読み飛ばし_points_は結びの_id_として読む() {
        assert_eq!(
            Start::parse("#recorded=1&days=7", usage()),
            Start::parse("#days=7", usage())
        );
        for hash in ["#recorded=1", "#recorded=0"] {
            assert_eq!(Start::parse(hash, usage()), Start::default(), "{hash}");
        }
        // 0.17.0 までの点の種類の名（issues・usage）も、結びの id の形なので、結びの id として読む（無い結びなら、画面が
        // データソースのままに落として帯に出す）。
        assert_eq!(
            Start::parse("#points=issues&days=7", usage()),
            Start {
                points: Some("issues".to_owned()),
                ..Start::parse("#days=7", usage())
            }
        );
    }

    #[test]
    fn hash_の_points_は結びの_id_の形だけを読み_source_と一緒でも両方を控える() {
        let points = |hash: &str| Start::parse(hash, usage()).points;
        assert_eq!(points("#points=issue-cost"), Some("issue-cost".to_owned()));
        assert_eq!(points("#days=7&points=a1"), Some("a1".to_owned()));
        // 結びの id の形（英小文字で始まり、英小文字・数字・`-`）でない字・空は無い。
        for hash in [
            "",
            "#points=",
            "#points=1a",
            "#points=-a",
            "#points=Issue",
            "#points=a%20b",
        ] {
            assert_eq!(points(hash), None, "{hash}");
        }
        // 同じ名が 2 度在れば、後の物（読めない字は読み飛ばし、前の物のまま）。
        assert_eq!(points("#points=a&points=b"), Some("b".to_owned()));
        assert_eq!(points("#points=a&points=B"), Some("a".to_owned()));
        // source と一緒でも、どちらも控える（どちらが勝つかは画面が決める。[`crate::App::starting`]）。
        let start = Start::parse("#source=e2e&points=issue-cost", usage());
        assert_eq!(
            (start.source.as_deref(), start.points.as_deref()),
            (Some("e2e"), Some("issue-cost"))
        );
    }

    #[test]
    fn 画面は散布図と空間_初めは散布図() {
        assert_eq!(Screen::ALL, [Screen::Scatter, Screen::Space]);
        assert_eq!(Screen::default(), Screen::Scatter);
        assert_eq!(
            Screen::ALL.map(|screen| (screen.id(), screen.label())),
            [
                ("scatter", "散布図".to_owned()),
                ("space", "空間".to_owned())
            ]
        );
    }

    #[test]
    fn 空間の既定の割り当ては_モデルと役割と出力トークン_色は金額_大きさはリクエスト数() {
        let space = SpaceSlots::default();
        assert_eq!(
            space,
            SpaceSlots {
                x: "model".into(),
                y: "role".into(),
                z: "outputTokens".into(),
                color: "cost".into(),
                size: "apiRequestCount".into(),
                spacing: Spacings::default(),
                align: Aligns::default(),
            }
        );
        assert_eq!(
            space.axes(usage()),
            Axes {
                x: usage().axis("model"),
                y: usage().axis("role"),
                z: usage().axis("outputTokens"),
            }
        );
        assert_eq!(Start::default().screen, Screen::Scatter);
        assert_eq!(Start::default().space, space);
    }

    #[test]
    fn hash_の_view_で開く画面が決まり_欄の引数は_その画面の割り当てに効く() {
        let space = |slots: SpaceSlots| Start {
            screen: Screen::Space,
            space: slots,
            ..Start::default()
        };
        assert_eq!(
            Start::parse("#view=space", usage()),
            space(SpaceSlots::default())
        );
        assert_eq!(
            Start::parse("#view=scatter", usage()),
            Start::default(),
            "散布図は既定の画面"
        );
        // 空間で開くなら、x などは空間の割り当てに効き、散布図の割り当ては既定のまま。並びは問わない。
        let want = Start {
            pinned: Pinned {
                space: [true; 5],
                ..Pinned::default()
            },
            ..space(SpaceSlots {
                x: "role".into(),
                y: "session".into(),
                z: "apiRequestCount".into(),
                color: "model".into(),
                size: "cost".into(),
                spacing: Spacings::default(),
                align: Aligns::default(),
            })
        };
        for hash in [
            "#view=space&x=role&y=session&z=apiRequestCount&color=model&size=cost",
            "#x=role&y=session&z=apiRequestCount&color=model&size=cost&view=space",
            "size=cost&color=model&view=space&z=apiRequestCount&y=session&x=role",
        ] {
            let start = Start::parse(hash, usage());
            assert_eq!(start, want, "{hash}");
            assert_eq!(start.slots, Slots::default(), "{hash}");
        }
        // 散布図で開くなら、x などは散布図の割り当てに効く。z は空間の割り当て（散布図に Z は無い）。
        assert_eq!(
            Start::parse("#view=scatter&x=role&z=apiRequestCount", usage()),
            Start {
                slots: Slots {
                    x: "role".into(),
                    ..Slots::default()
                },
                space: SpaceSlots {
                    z: "apiRequestCount".into(),
                    ..SpaceSlots::default()
                },
                pinned: Pinned {
                    scatter: [true, false, false, false],
                    space: [false, false, true, false, false],
                },
                ..Start::default()
            }
        );
        // 期間とも一緒に書ける。
        let start = Start::parse("#days=90&view=space&z=peakTotalInputTokens", usage());
        assert_eq!(start.period, Period::Quarter);
        assert_eq!(start.screen, Screen::Space);
        assert_eq!(start.space.z, "peakTotalInputTokens");
    }

    #[test]
    fn 刻み方の選びは_欄の既定と同じ時と数でない欄の時は持たず_欄を替えると外せる() {
        let mut s = Spacings::default();
        assert_eq!(s.of(1, usage(), "cost"), Spacing::Log);
        s.set(1, usage(), "cost", Spacing::Linear);
        assert_eq!(s.of(1, usage(), "cost"), Spacing::Linear);
        // 既定と同じ刻み方を選ぶと、選びを持たない形（初めと同じ値）に戻る。
        s.set(1, usage(), "cost", Spacing::Log);
        assert_eq!(s, Spacings::default());
        // 数でない欄の軸は、選べない。
        s.set(0, usage(), "time", Spacing::Log);
        s.set(2, usage(), "model", Spacing::Log);
        assert_eq!(s, Spacings::default());
        // 最大の total input tokens（既定は等間隔）は、log を選べる。
        s.set(2, usage(), "peakTotalInputTokens", Spacing::Log);
        assert_eq!(
            s.axis(2, usage(), "peakTotalInputTokens"),
            usage().axis(("peakTotalInputTokens", Spacing::Log))
        );
        s.clear(2);
        assert_eq!(s, Spacings::default());
        // 選んだ後に軸の欄が数でない欄になれば、その軸は欄の既定（選びの log が残っていても使わない）。
        s.set(1, usage(), "peakTotalInputTokens", Spacing::Log);
        assert_eq!(s.of(1, usage(), "peakTotalInputTokens"), Spacing::Log);
        assert_eq!(s.of(1, usage(), "model"), Spacing::Linear);
        assert_eq!(s.of(1, usage(), "time"), Spacing::Linear);
        assert!(!usage().log(s.axis(1, usage(), "model")));
        s.clear(1);
        // 軸の番号の外は、何もしない。
        s.set(3, usage(), "cost", Spacing::Linear);
        s.clear(3);
        assert_eq!(s.of(3, usage(), "cost"), Spacing::Log);
    }

    #[test]
    fn hash_の名を替えた列の前の_id_は_今の_id_で読む() {
        // castlist の名替え（t-m4kv）の前の URL: turns と maxContext。
        let start = Start::parse(
            "#x=turns&y=maxContext&xscale=log&color=turns&size=maxContext",
            usage(),
        );
        assert_eq!(start.slots.x, "apiRequestCount");
        assert_eq!(start.slots.y, "peakTotalInputTokens");
        assert_eq!(start.slots.color, "apiRequestCount");
        assert_eq!(start.slots.size, "peakTotalInputTokens");
        assert_eq!(
            start.slots.x_axis(usage()),
            usage().axis(("apiRequestCount", Spacing::Log))
        );
        let start = Start::parse("#view=space&z=turns&size=turns", usage());
        assert_eq!(start.space.z, "apiRequestCount");
        assert_eq!(start.space.size, "apiRequestCount");
        // 今の id はそのまま、知らない id は読み飛ばす（大文字の違いも知らない id）。
        let start = Start::parse("#view=space&z=Turns", usage());
        assert_ne!(start.space.z, "Turns");
    }

    #[test]
    fn hash_の前の列の名_actor_は_欄と頭の付いた欄と並べで_session_で読み_絞りと選んだ点の字は替えない()
     {
        // 呼び名の替え（t-2gjz）の前の URL: 列 actor は session。
        let start = Start::parse("#x=actor&color=actor&sort=actor", usage());
        assert_eq!(start.slots.x, "session");
        assert_eq!(start.slots.color, "session");
        assert_eq!(start.sort, Some(("session".to_owned(), false)));
        let start = Start::parse("#sort=-actor", usage());
        assert_eq!(start.sort, Some(("session".to_owned(), true)));
        let start = Start::parse(
            "#view=space&y=actor&scatter.x=actor&space.size=actor",
            usage(),
        );
        assert_eq!(start.space.y, "session");
        assert_eq!(start.space.size, "session");
        assert_eq!(start.slots.x, "session");
        // 隠した鍵の列 actorId は sessionId で並べる。
        let start = Start::parse("#sort=actorId", usage());
        assert_eq!(start.sort, Some(("sessionId".to_owned(), false)));
        // 絞りの字は、見る人の書いた字のまま（列の id でない）。
        let start = Start::parse("#filter=actor", usage());
        assert_eq!(start.filter, "actor");
        // 前の名を書いた URL か（開いたらすぐ今の名に書き替える）。頭の付いた欄も並べも見る。絞りの字は見ない。
        for hash in [
            "#x=actor",
            "#color=actor",
            "#space.x=actor",
            "#sort=actor",
            "#sort=-actor",
            "#sort=actorId",
            "#x=turns",
        ] {
            assert!(renames(hash), "{hash}");
        }
        for hash in [
            "",
            "#x=session",
            "#filter=actor",
            "#pick=1/actor",
            "#source=actor",
        ] {
            assert!(!renames(hash), "{hash}");
        }
    }

    #[test]
    fn hash_の_scale_は_欄が決まった後に当て_並びを問わず_数でない欄と知らない値は読み飛ばす() {
        let linear_y = |slots: Slots| slots.y_axis(usage()).spacing;
        // 散布図の Y（既定は金額）を等間隔に。欄の引数の前に書いても後に書いても効く。
        for hash in [
            "#yscale=linear",
            "#yscale=linear&y=cost",
            "#y=cost&yscale=linear",
        ] {
            assert_eq!(
                linear_y(Start::parse(hash, usage()).slots),
                Spacing::Linear,
                "{hash}"
            );
        }
        // 欄をリクエスト数にして等間隔。X（時刻）は数でないので、xscale は効かない。
        let start = Start::parse("#xscale=log&yscale=linear&y=apiRequestCount", usage());
        assert_eq!(
            start.slots.y_axis(usage()),
            usage().axis(("apiRequestCount", Spacing::Linear))
        );
        assert_eq!(
            start.slots.x_axis(usage()),
            usage().axis(("time", Spacing::Linear))
        );
        // 最大の total input tokens を log に。
        let start = Start::parse("#x=peakTotalInputTokens&xscale=log", usage());
        assert_eq!(
            start.slots.x_axis(usage()),
            usage().axis(("peakTotalInputTokens", Spacing::Log))
        );
        // 空間で開けば、xscale・yscale は空間の割り当てに効き、zscale は空間の Z に効く（並びを問わない）。
        for hash in [
            "#view=space&zscale=linear&z=cost",
            "#zscale=linear&view=space&z=cost",
        ] {
            let start = Start::parse(hash, usage());
            assert_eq!(
                start.space.axes(usage()).z,
                usage().axis(("cost", Spacing::Linear)),
                "{hash}"
            );
            assert_eq!(start.slots, Slots::default(), "{hash}");
        }
        let start = Start::parse("#view=space&x=cost&xscale=linear", usage());
        assert_eq!(
            start.space.axes(usage()).x,
            usage().axis(("cost", Spacing::Linear))
        );
        assert_eq!(start.slots, Slots::default());
        // 散布図で開けば、zscale は空間の Z（既定は出力トークン）に効く。
        assert_eq!(
            Start::parse("#zscale=linear", usage())
                .space
                .axes(usage())
                .z,
            usage().axis(("outputTokens", Spacing::Linear))
        );
        // 知らない値・大文字・空は読み飛ばす。後の物が読めなければ、前の物のまま。
        for hash in [
            "#yscale=Linear",
            "#yscale=",
            "#yscale",
            "#YSCALE=linear",
            "#yscale=log",
        ] {
            assert_eq!(Start::parse(hash, usage()), Start::default(), "{hash}");
        }
        assert_eq!(
            linear_y(Start::parse("#yscale=linear&yscale=nope", usage()).slots),
            Spacing::Linear
        );
    }

    #[test]
    fn hash_の_align_は_view_で開く画面に効き_欄の前に書いても効き_知らない字は読み飛ばす() {
        // 散布図の X・Y。欄の前に書いても後に書いても同じ。人が選んだとみなす。
        let start = Start::parse("#align=xy&x=inputTokens&y=outputTokens", usage());
        assert_eq!(start.slots.align, Aligns::chosen([true, true, false]));
        assert!(start.slots.align.touched());
        assert_eq!(
            (start.slots.x.as_str(), start.slots.y.as_str()),
            ("inputTokens", "outputTokens")
        );
        assert_eq!(
            Start::parse("#x=inputTokens&y=outputTokens&align=xy", usage()).slots,
            start.slots
        );
        // 空は、どれもチェックしない（人が選んだ形なので、答えで既定に戻さない）。
        let none = Start::parse("#align=", usage());
        assert_eq!(none.slots.align, Aligns::chosen([false; 3]));
        assert!(none.slots.align.touched());
        // 知らない字・大文字は読み飛ばす。散布図には Z が無いので、z も読み飛ばす。
        assert_eq!(
            Start::parse("#align=xQz", usage()).slots.align,
            Aligns::chosen([true, false, false])
        );
        assert_eq!(
            Start::parse("#align=XY", usage()).slots.align,
            Aligns::chosen([false; 3])
        );
        // 空間で開けば空間に効き（並びを問わない）、散布図は既定のまま。
        for hash in ["#view=space&align=xyz", "#align=zyx&view=space"] {
            let start = Start::parse(hash, usage());
            assert_eq!(start.space.align, Aligns::chosen([true; 3]), "{hash}");
            assert_eq!(start.slots, Slots::default(), "{hash}");
        }
        // そろえられない軸の字も、印として持つ（効くかは画面が決める）。
        assert_eq!(
            Start::parse("#view=space&align=yz", usage()).space.align,
            Aligns::chosen([false, true, true])
        );
        // `=` の無い物は読み飛ばす（既定のまま）。同じ名が 2 度在れば、後の物。
        assert_eq!(Start::parse("#align", usage()), Start::default());
        assert_eq!(
            Start::parse("#align=xy&align=", usage()).slots.align,
            Aligns::chosen([false; 3])
        );
    }

    #[test]
    fn そろえる軸は_触るまで既定で_触ると見せていた形から人の印を保ち_欄の替わりで既定に戻る() {
        let view = usage().clone();
        let tokens = [usage().axis("inputTokens"), usage().axis("outputTokens")];
        let mut align = Aligns::default();
        // 触っていない: 既定（そろえられる軸をみなチェック）。
        let now = align.resolve(&view, &tokens);
        assert_eq!(now.checks, [true, true]);
        assert_eq!(now.on, [true, true]);
        assert_eq!(now.note, Note::Aligned);
        assert_eq!(letters(&now.on), "xy");
        // X を外す: 見せていた Y のチェックは残る。効く軸は 1 本なので、どれも効かない。
        align.set(&now.checks, 0, false);
        assert!(align.touched());
        let now = align.resolve(&view, &tokens);
        assert_eq!(now.checks, [false, true]);
        assert_eq!(now.on, [false, false]);
        assert_eq!(now.note, Note::Free);
        assert_eq!(letters(&now.on), "");
        // 刻み方を替えて Y が組から外れても、印は残る（灰で効かない）。
        let mixed = [
            usage().axis("inputTokens"),
            usage().axis(("outputTokens", Spacing::Linear)),
        ];
        assert_eq!(align.resolve(&view, &mixed).checks, [false, true]);
        assert_eq!(align.resolve(&view, &mixed).note, Note::Unavailable);
        // 欄を選び替えたら、触っていない形に戻す。
        align.clear();
        assert_eq!(align, Aligns::default());
        // 今の初めの割り当て（時刻 × 金額）には、そろえられる組が無い。
        let first = Slots::default().axes(usage());
        let now = Aligns::default().resolve(&view, &first);
        assert_eq!(
            (now.checks, now.on, now.note),
            (vec![false, false], vec![false, false], Note::Unavailable)
        );
    }

    #[test]
    fn hash_の_view_と_z_の知らない値は読み飛ばし_そこは既定のまま() {
        for hash in [
            "#view=Space",
            "#view=3d",
            "#view=",
            "#view",
            "#View=space",
            "#z=nope",
            "#z=Turns",
            "#z=",
        ] {
            assert_eq!(Start::parse(hash, usage()), Start::default(), "{hash}");
        }
        // 後の物が読めなければ、前の物のまま。読めない画面の名では、x は既定の画面（散布図）に効く。
        assert_eq!(
            Start::parse("#view=space&view=nope", usage()).screen,
            Screen::Space
        );
        assert_eq!(
            Start::parse("#view=space&view=scatter", usage()).screen,
            Screen::Scatter
        );
        assert_eq!(
            Start::parse("#z=apiRequestCount&z=nope", usage()).space.z,
            "apiRequestCount"
        );
        let start = Start::parse("#view=nope&x=role", usage());
        assert_eq!(start.screen, Screen::Scatter);
        assert_eq!(start.slots.x, "role");
        assert_eq!(start.space, SpaceSlots::default());
    }

    /// セッション・時刻・モデル・agent type の、行 1 つの答え。
    fn one(session: &str, t: &str, model: &str, agent: &str) -> Answer {
        let body = serde_json::json!({
            "asOf": null, "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z",
            "truncated": false, "truncatedBy": null,
            "sessions": ["other.1", session], "models": ["other", model], "roles": ["se"], "keys": ["t-1"],
            "agents": ["other", agent],
            "rows": {
                "t": ["2026-11-01T00:00:00Z", t], "session": [0, 1], "model": [0, 1], "role": [0, 0],
                "key": [0, 0], "agent": [0, 1], "costMicroUsd": [1, 2], "inputTokens": [0, 0],
                "outputTokens": [0, 0], "cacheReadTokens": [0, 0], "cacheWriteTokens": [0, 0], "cacheReadCostMicroUsd": [0, 0], "cacheWriteCostMicroUsd": [0, 0], "outputCostMicroUsd": [0, 0], "inputCostMicroUsd": [0, 0],
                "apiRequestCount": [1, 1], "peakTotalInputTokens": [0, 0]
            }
        });
        serde_json::from_value(body).unwrap()
    }

    #[test]
    fn 選んだ点の鍵は_セッションと_10_分の枠と_モデルと_agent_type_の名で決まり_1_つの字にできる() {
        let view = usage_view(&one("se.1", "2026-11-27T10:07:30Z", "m", "Explore"));
        // 時刻は、10 分の枠の初め（UTC）。
        assert_eq!(
            Chosen::of(&view, 1).map(|chosen| chosen.text()).as_deref(),
            Some("se.1|2026-11-27T10:00:00Z|m|Explore")
        );
        let chosen = Chosen::of(&view, 1).unwrap();
        assert_eq!(chosen.find(&view), Some(1));
        assert_ne!(Chosen::of(&view, 0), Some(chosen.clone()));
        assert_eq!(Chosen::of(&view, 2), None, "無い点");
        // 同じ鍵の点は、名の表の番号や点の並びが違う答えでも見つかる（同じ枠の内の、違う時刻でも）。
        let mut other = one("se.1", "2026-11-27T10:01:00Z", "m", "Explore");
        other.sessions.reverse();
        other.rows.session = vec![1, 0];
        assert_eq!(chosen.find(&usage_view(&other)), Some(1));
        // 鍵のどれかが違えば、別の点。
        for answer in [
            one("se.2", "2026-11-27T10:07:30Z", "m", "Explore"),
            one("se.1", "2026-11-27T10:10:00Z", "m", "Explore"),
            one("se.1", "2026-11-27T10:07:30Z", "m2", "Explore"),
            one("se.1", "2026-11-27T10:07:30Z", "m", "main"),
        ] {
            assert_eq!(chosen.find(&usage_view(&answer)), None);
        }
    }

    /// セッション・モデル・agent type の列と、時刻の列（`time` が無ければ持たない。`bucket` はその枠）の、行 2 つ（セッションが違う）の frame。
    fn keyed(time: Option<Option<&str>>) -> View {
        let mut fields = Vec::new();
        let mut values = Vec::new();
        if let Some(bucket) = time {
            let mut field = serde_json::json!({"name": "time", "type": "datetime", "role": "time"});
            if let Some(bucket) = bucket {
                field["bucket"] = bucket.into();
            }
            fields.push(field);
            values.push(serde_json::json!([
                "2026-12-01T09:37:12.345Z",
                "2026-12-01T10:05:00Z"
            ]));
        }
        for name in ["session", "model", "agent"] {
            fields.push(
                serde_json::json!({"name": name, "type": "string", "role": "dimension", "key": true}),
            );
        }
        values.push(serde_json::json!(["se.1", "se.2"]));
        values.push(serde_json::json!(["m", "m"]));
        values.push(serde_json::json!(["main", "main"]));
        fields.push(serde_json::json!({"name": "cost", "type": "number", "role": "measure"}));
        values.push(serde_json::json!([1.0, 2.0]));
        let frame = serde_json::json!({
            "protocol": "hexascope/1", "source": {"name": "s"},
            "from": "2026-12-01T00:00:00Z", "to": "2026-12-02T00:00:00Z",
            "fields": fields, "values": values,
        });
        View::from_frame(&hexascope_core::Frame::parse(&frame.to_string()).unwrap())
    }

    #[test]
    fn 選んだ点の鍵の時刻は_frame_の時刻の列の枠で_枠が無ければ点の時刻_時刻の列が無ければ空() {
        let text = |view: &View, i: usize| Chosen::of(view, i).map(|chosen| chosen.text());
        // 1 時間の枠: 時刻は枠の初め（10 分の枠ではない）。
        let hourly = keyed(Some(Some("PT1H")));
        assert_eq!(hourly.len(), 2);
        assert_eq!(
            text(&hourly, 0).as_deref(),
            Some("se.1|2026-12-01T09:00:00Z|m|main")
        );
        let chosen = Chosen::of(&hourly, 1).unwrap();
        assert_eq!(chosen.find(&hourly), Some(1));
        // 枠が無ければ、点の時刻（秒より下は書かない）。
        let plain = keyed(Some(None));
        assert_eq!(
            text(&plain, 0).as_deref(),
            Some("se.1|2026-12-01T09:37:12Z|m|main")
        );
        assert_eq!(Chosen::of(&plain, 1).unwrap().find(&plain), Some(1));
        // 時刻の列が無ければ、時刻の所は空（時刻の無い点も選べる）。
        let timeless = keyed(None);
        assert_eq!(timeless.len(), 2);
        assert_eq!(text(&timeless, 1).as_deref(), Some("se.2||m|main"));
        assert_eq!(Chosen::of(&timeless, 1).unwrap().find(&timeless), Some(1));
    }

    /// 時刻の列の無い、使用量でない frame（鍵は隠した `host`。`region` は鍵でない名の列）。行は `(host, region, load)`。
    fn hosts(rows: &[(&str, &str, f64)]) -> View {
        let column = |k: usize| -> Vec<serde_json::Value> {
            rows.iter()
                .map(|r| match k {
                    0 => serde_json::json!(r.0),
                    1 => serde_json::json!(r.1),
                    _ => serde_json::json!(r.2),
                })
                .collect()
        };
        let frame = serde_json::json!({
            "protocol": "hexascope/1", "source": {"name": "hosts"},
            "from": "2026-12-01T00:00:00Z", "to": "2026-12-02T00:00:00Z",
            "fields": [
                {"name": "host", "type": "string", "role": "dimension", "key": true, "hidden": true},
                {"name": "region", "type": "string", "role": "dimension"},
                {"name": "load", "type": "number", "role": "measure"}
            ],
            "values": [column(0), column(1), column(2)],
        });
        View::from_frame(&hexascope_core::Frame::parse(&frame.to_string()).unwrap())
    }

    #[test]
    fn 選んだ点の鍵は_frame_の鍵の列で_時刻の列の無い_frame_でも読み直して同じ点を選んだまま() {
        let view = hosts(&[("h-1", "east", 1.0), ("h-2", "east", 2.0)]);
        let chosen = Chosen::of(&view, 1).unwrap();
        assert_eq!(chosen.find(&view), Some(1));
        assert_ne!(Chosen::of(&view, 0), Some(chosen.clone()), "鍵の違う点");
        // 読み直して並びが替わっても、同じ host の点。
        let again = hosts(&[
            ("h-3", "west", 3.0),
            ("h-2", "east", 2.5),
            ("h-1", "east", 1.0),
        ]);
        assert_eq!(chosen.find(&again), Some(1));
        // その host が無くなれば無い。
        assert_eq!(chosen.find(&hosts(&[("h-1", "east", 1.0)])), None);
    }

    #[test]
    fn 名の同じ_2_つのセッションは_鍵の_id_の列で別の点として選ぶ() {
        // 2 行とも名は se.1 で、時刻・モデル・agent type も同じ。castlist のセッションの id だけが違う。
        let mut answer = one("se.1", "2026-11-27T10:01:00Z", "m", "main");
        answer.sessions = vec!["se.1".to_owned(), "se.1".to_owned()];
        answer.session_ids = vec!["id-a".to_owned(), "id-b".to_owned()];
        let r = &mut answer.rows;
        r.t[0] = r.t[1].clone();
        r.model[0] = r.model[1];
        r.agent[0] = r.agent[1];
        let view = View::from_frame(&hexascope_core::usage_frame(&answer, None));
        assert_eq!(view.len(), 2, "セッションの id で分かれる");
        let chosen = Chosen::of(&view, 1).unwrap();
        assert_ne!(Chosen::of(&view, 0), Some(chosen.clone()));
        assert_eq!(chosen.find(&view), Some(1));
    }

    #[test]
    fn 答えは_frame_で読み_frame_でない本文は読めない() {
        let frame = br#"{
            "protocol": "hexascope/1", "source": {"name": "s"},
            "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z", "asOf": "2026-11-28T12:34:56.789Z",
            "fields": [{"name": "n", "type": "number", "role": "measure"}],
            "values": [[1.0]]
        }"#;
        assert_eq!(
            read(200, frame).map(|f| f.as_of),
            Ok(Some("2026-11-28T12:34:56.789Z".to_owned()))
        );
        // 前の `/api/rows` の答えの形は、frame でない。
        let rows = br#"{
            "asOf": null, "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z",
            "truncated": false, "truncatedBy": null,
            "sessions": [], "models": [], "roles": [], "keys": [], "agents": [],
            "rows": {
                "t": [], "session": [], "model": [], "role": [], "key": [], "agent": [],
                "costMicroUsd": [], "inputTokens": [], "outputTokens": [], "cacheReadTokens": [],
                "cacheWriteTokens": [], "cacheReadCostMicroUsd": [], "cacheWriteCostMicroUsd": [],
                "outputCostMicroUsd": [], "inputCostMicroUsd": [], "apiRequestCount": [], "peakTotalInputTokens": []
            }
        }"#;
        assert_eq!(read(200, rows).map(|f| f.as_of), Err(Failure::Unreadable));
    }

    #[test]
    fn 次に読む問いは_今から遡る期間_秒より下は切り捨てる() {
        let request = Request::back(NOW, 31 * DAY);
        assert_eq!(request.to, "2026-11-28T12:34:56Z");
        assert_eq!(request.from, "2026-10-28T12:34:56Z");
        assert_eq!(
            request.path(),
            "/api/frame?from=2026-10-28T12:34:56Z&to=2026-11-28T12:34:56Z"
        );
        assert_eq!(Request::back(NOW, 365 * DAY).from, "2025-11-28T12:34:56Z");
        assert_eq!(Request::back(NOW, 60 * 60).from, "2026-11-28T11:34:56Z");
        // 秒ちょうどの時刻。
        assert_eq!(Request::back(NOW - 789, 7 * DAY).to, "2026-11-28T12:34:56Z");
        assert_eq!(Request::back(NOW - 790, 7 * DAY).to, "2026-11-28T12:34:55Z");
    }

    #[test]
    fn 読めなかった訳の字() {
        for (why, text) in [
            (Failure::Connect, "hexascope のサーバーにつながりません"),
            (Failure::Source, "サーバーが castlist に聞けません"),
            (
                Failure::SourceUnreadable,
                "サーバーが castlist の答えを断りました（形・型・大きさ・問いとの照らしのどれか）",
            ),
            (
                Failure::Busy,
                "サーバーが混んでいるか、時間がかかりすぎました",
            ),
            (Failure::Status(400), "サーバーの答えが 400 でした"),
            (Failure::Unreadable, "サーバーの答えを読めません"),
            (
                Failure::SourceRefused(400),
                "長い期間を断るデータソースがあります。短い期間で読み直してください",
            ),
        ] {
            assert_eq!(why.text_for("castlist"), text, "{why:?}");
        }
        assert_eq!(
            Failure::SourceRefused(422).title_for("ci-runs"),
            "ci-runs が、この問いを断りました（422）"
        );
    }

    #[test]
    fn 答えの読み方_200_は_frame_を読み_502_と_503_とほかの状態は訳にする() {
        let body = br#"{
            "protocol": "hexascope/1", "source": {"name": "s"},
            "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z", "asOf": "2026-11-28T12:34:56.789Z",
            "truncated": true, "truncatedBy": "pages",
            "fields": [
                {"name": "time", "type": "datetime", "role": "time"},
                {"name": "n", "type": "number", "role": "measure"}
            ],
            "values": [["2026-11-27T10:01:00Z"], [7]]
        }"#;
        let frame = read(200, body).unwrap();
        assert_eq!(frame.as_of.as_deref(), Some("2026-11-28T12:34:56.789Z"));
        assert_eq!(frame.truncated_by.as_deref(), Some("pages"));
        assert_eq!(frame.rows(), 1);
        // 200 でも、読めない本文（frame の形でない・UTF-8 でない）。
        assert_eq!(
            read(200, b"<html>").map(|f| f.rows()),
            Err(Failure::Unreadable)
        );
        assert_eq!(read(200, b"{}").map(|f| f.rows()), Err(Failure::Unreadable));
        assert_eq!(
            read(200, b"\xff").map(|f| f.rows()),
            Err(Failure::Unreadable)
        );
        // 状態で分ける（本文は読まない）。
        for (status, why) in [
            (502, Failure::Source),
            (503, Failure::Busy),
            (400, Failure::Status(400)),
        ] {
            assert_eq!(read(status, body).map(|f| f.rows()), Err(why), "{status}");
        }
        assert_eq!(read(404, b"").map(|f| f.rows()), Err(Failure::Status(404)));
        assert_eq!(read(204, b"").map(|f| f.rows()), Err(Failure::Status(204)));
    }

    #[test]
    fn 答えの_502_は本文の_code_で_届かないと_届いたが読めないに分ける() {
        let error =
            |code: &str| format!(r#"{{"message":"m","code":"{code}","values":{{}}}}"#).into_bytes();
        for (code, why) in [
            ("errors.source.upstream", Failure::Source),
            ("errors.source.type", Failure::SourceUnreadable),
            ("errors.source.invalid", Failure::SourceUnreadable),
            ("errors.source.mismatch", Failure::SourceUnreadable),
            ("errors.source.tooLarge", Failure::SourceUnreadable),
            // 知らない code は、届かない。
            ("errors.source.other", Failure::Source),
            // 断りの番号が無い・4xx でない時も、届かない。
            ("errors.source.refused", Failure::Source),
        ] {
            assert_eq!(
                read(502, &error(code)).map(|f| f.rows()),
                Err(why),
                "{code}"
            );
        }
        let refused = |n: &str| {
            format!(r#"{{"message":"m","code":"errors.source.refused","values":{{"n":{n}}}}}"#)
                .into_bytes()
        };
        assert_eq!(
            read(502, &refused("400")).map(|f| f.rows()),
            Err(Failure::SourceRefused(400))
        );
        for n in ["500", "399", "\"400\"", "70000"] {
            assert_eq!(
                read(502, &refused(n)).map(|f| f.rows()),
                Err(Failure::Source),
                "{n}"
            );
        }
        // 読めない本文も、届かない。
        assert_eq!(read(502, b"").map(|f| f.rows()), Err(Failure::Source));
        assert_eq!(read(502, b"<html>").map(|f| f.rows()), Err(Failure::Source));
        assert_eq!(
            Failure::SourceUnreadable.title_for("e2e"),
            "e2e の答えを読めません"
        );
    }

    #[test]
    fn 入口の引数の_window_play_filter() {
        let start = Start::parse(
            "#window=2026-11-01T00:00:00Z/2026-11-02T00:00:00Z&play=1&filter=opus",
            usage(),
        );
        assert_eq!(
            start.window,
            Some(Window {
                from_ms: 1_793_491_200_000,
                to_ms: 1_793_577_600_000
            })
        );
        assert!(start.play);
        assert_eq!(start.filter, "opus");
        // % の形の字は戻す（日本語・空白・& など）。
        assert_eq!(
            Start::parse("#filter=%E5%BD%B9%20a%26b", usage()).filter,
            "役 a&b"
        );
        // 読めない窓・1 でない play・壊れた % の形は、読み飛ばす（既定のまま）。
        for hash in [
            "#window=x/y",
            "#window=2026-11-02T00:00:00Z/2026-11-01T00:00:00Z",
            "#play=yes",
            "#play=0",
            "#filter=%E5%",
        ] {
            assert_eq!(Start::parse(hash, usage()), Start::default(), "{hash}");
        }
        // ほかの引数と並べても、効き方は替わらない。
        let start = Start::parse("#view=space&filter=tpm&days=7", usage());
        assert_eq!(
            (start.screen, start.period, start.filter.as_str()),
            (Screen::Space, Period::Week, "tpm")
        );
    }

    #[test]
    fn 入口の引数の_play_は後の物_壊れた_percent_と_window_の_percent() {
        assert!(!Start::parse("#play=1&play=0", usage()).play, "後の物");
        assert!(Start::parse("#play=0&play=1", usage()).play);
        assert_eq!(
            Start::parse("#filter=%+A", usage()),
            Start::default(),
            "% の後が 16 進の 2 字でない"
        );
        assert_eq!(
            Start::parse(
                "#window=2026-11-01T00%3A00%3A00Z%2F2026-11-02T00%3A00%3A00Z",
                usage()
            )
            .window,
            Some(Window {
                from_ms: 1_793_491_200_000,
                to_ms: 1_793_577_600_000
            }),
            "encodeURIComponent で作った link"
        );
    }

    #[test]
    fn 設定の道の答えの_four_keys_と_callboard_の欄は形を問わず読み飛ばす() {
        // 前の版の server の答え（four-keys・callboard の欄が在る。形が違っても）も、今の答え（無い）も、解説の URL だけを読む。
        for body in [
            &br#"{"agentDocs":null,"fourKeys":true,"callboardLink":"http://127.0.0.1:8803"}"#[..],
            br#"{"agentDocs":null,"fourKeys":"yes","callboardLink":3}"#,
            br#"{"agentDocs":null}"#,
        ] {
            assert_eq!(
                read_config(200, body).map(|c| c.agent_docs),
                Ok(None),
                "{}",
                String::from_utf8_lossy(body)
            );
        }
    }

    #[test]
    fn 設定の道の答えから_解説の_url_を読む() {
        assert_eq!(
            read_config(200, br#"{"agentDocs":"https://d.example/agents.json"}"#),
            Ok(Config {
                agent_docs: Some("https://d.example/agents.json".to_owned()),
            })
        );
        assert_eq!(
            read_config(200, br#"{"agentDocs":null}"#),
            Ok(Config::default())
        );
        // 形の違う欄は誤り。
        assert!(read_config(200, br#"{"agentDocs":3}"#).is_err());
        assert!(read_config(200, br#"{}"#).is_err());
        assert!(read_config(200, b"x").is_err());
        assert!(read_config(404, br#"{"agentDocs":null}"#).is_err());
    }

    #[test]
    fn 解説の_json_は_200_で_上限までの本文だけを読む() {
        let source = "https://d.example/r/agents.json";
        let body = br#"{"version":1,"page":"https://d.example/r/agents/","agents":[{"name":"main","url":"https://d.example/r/agents/#main","summary":"x"}]}"#;
        let docs = read_docs(source, 200, body).unwrap();
        assert_eq!(docs.get("main").unwrap().summary, "x");
        assert!(read_docs(source, 404, body).is_err());
        assert!(read_docs(source, 200, b"<html>").is_err());
        assert!(read_docs(source, 200, br#"{"version":2,"agents":[]}"#).is_err());
        let big = vec![b' '; agent_docs::BODY_MAX + 1];
        assert!(
            read_docs(source, 200, &big)
                .unwrap_err()
                .contains("大きすぎる")
        );
        assert_eq!(Docs::Ready(docs).id(), "ready");
        assert_eq!(Docs::default().id(), "off");
        assert!(Docs::Failed.table().is_none());
    }

    #[test]
    fn 使用量の_frame_の手がかりの初めの割り当ては_今の既定の割り当てと同じ() {
        // 使用量の答えでは、手がかりを当てても割り当ては替わらない（散布図も空間も）。
        let hints = usage_frame(&Answer::default(), None).hints;
        let mut slots = Slots::default();
        assert!(!slots.hint(usage(), &hints.scatter, [false; 4]));
        assert_eq!(slots, Slots::default());
        let mut space = SpaceSlots::default();
        assert!(!space.hint(usage(), &hints.space, [false; 5]));
        assert_eq!(space, SpaceSlots::default());
        // 当てる時は、決めていない置き場だけ（散布図の手がかりで、空間の既定を替えてみる）。
        let mut slots = Slots::default();
        assert!(slots.hint(usage(), &hints.space, [false, true, false, false]));
        assert_eq!(
            [slots.x, slots.y, slots.color, slots.size],
            ["model", "cost", "cost", "apiRequestCount"].map(str::to_owned)
        );
    }

    #[test]
    fn 軸の欄を手がかりで替えると_その軸の刻み方の選びとそろえを外す() {
        let start = Start::parse("#yscale=linear&align=xy", usage());
        let mut slots = start.slots;
        assert_ne!(slots.spacing, Spacings::default());
        assert!(slots.align.touched());
        let hints = usage_frame(&Answer::default(), None).hints;
        // 金額（y）を役割（role）に替える: y の刻み方の選びと、そろえのチェックを外す。
        assert!(slots.hint(usage(), &hints.space, [true, false, true, true]));
        assert_eq!(slots.y, "role");
        assert_eq!(slots.spacing, Spacings::default());
        assert!(!slots.align.touched());
    }

    #[test]
    fn 今の条件を_url_の字にし_読むと同じ条件になる() {
        // 初めのままなら、何も書かない。
        assert_eq!(Start::default().hash(None), "");
        // 読んで書くと同じ字（書く並びの字）。読み直すと同じ条件。
        for hash in [
            "#days=7",
            "#hours=1",
            "#days=1",
            "#hours=1&view=space",
            "#view=space",
            "#x=model&y=role&color=role&size=apiRequestCount",
            "#y=cost&yscale=linear",
            "#x=inputTokens&y=outputTokens&xscale=linear&yscale=linear&align=xy",
            "#align=",
            "#view=space&x=role&z=cost&align=xz",
            "#view=space&z=cost&zscale=linear",
            "#color=role&space.x=role&space.size=cost&space.align=xyz",
            "#view=space&y=session&scatter.x=model&scatter.yscale=linear&scatter.align=y",
            "#z=cost",
            "#source=ci-runs",
            "#points=usage-events",
            "#window=2026-11-27T00:00:00Z/2026-11-28T00:00:00Z",
            "#filter=%E7%84%A1%E3%81%97%20a%26b%3Dc%23d%25e%2Bf",
            "#days=365&view=space&x=model&scatter.color=role&source=e2e&filter=opus",
        ] {
            let start = Start::parse(hash, usage());
            assert_eq!(start.hash(None), hash, "{hash}");
            assert_eq!(Start::parse(&start.hash(None), usage()), start, "{hash}");
        }
        // 点の種類が在れば source は書かない（読む時に読み飛ばす）。play は書かない。知らない名は消える。
        let mut start = Start::parse("#source=e2e&play=1&bogus=1", usage());
        start.points = Some("usage-events".into());
        assert_eq!(start.hash(None), "#points=usage-events");
        // 言語は、渡した時だけ終わりに書く。
        assert_eq!(Start::default().hash(Some("en")), "#lang=en");
        assert_eq!(
            Start::parse("#days=7", usage()).hash(Some(Lang::Ja.id())),
            "#days=7&lang=ja"
        );
    }

    #[test]
    fn url_の字は_英数字と_一部の記号のほかを_percent_の形にし_戻すと同じ() {
        for text in ["opus", "無し", "a b&c=d#e%f+g", "a/b:c.d-e_f~g", "?\"'<>\\"] {
            let escaped = escape(text);
            assert!(
                escaped
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._~:/%".contains(&b)),
                "{escaped}"
            );
            assert_eq!(unescape(&escaped).as_deref(), Some(text), "{text}");
        }
        assert_eq!(escape("a b"), "a%20b");
        assert_eq!(escape("+"), "%2B");
    }

    #[test]
    fn 頭の付いた欄の引数は_開く画面に依らず_その画面に効き_同じ置き場は後の物() {
        let space_x = |hash: &str| {
            let start = Start::parse(hash, usage());
            (start.space.x, start.pinned.space[0])
        };
        // 散布図で開いても、space. の付いた欄は空間に効く（散布図は既定のまま）。
        let start = Start::parse("#space.x=role&scatter.color=role", usage());
        assert_eq!(
            (start.space.x.as_str(), start.pinned.space[0]),
            ("role", true)
        );
        assert_eq!(
            (start.slots.color.as_str(), start.pinned.scatter[2]),
            ("role", true)
        );
        assert_eq!(start.slots.x, Slots::default().x);
        // 開く画面と同じ頭も効く。頭の無い物と同じ置き場なら、後に書いた物。
        assert_eq!(space_x("#view=space&space.x=role"), ("role".into(), true));
        assert_eq!(
            space_x("#view=space&x=model&space.x=role"),
            ("role".into(), true)
        );
        assert_eq!(
            space_x("#view=space&space.x=role&x=session"),
            ("session".into(), true)
        );
        assert_eq!(
            space_x("#space.x=role&x=session"),
            ("role".into(), true),
            "x は散布図"
        );
        // space.z は z と同じ。scatter.z・scatter.zscale と、知らない頭・欄でない名は読み飛ばす。
        assert_eq!(
            Start::parse("#space.z=cost", usage()),
            Start::parse("#z=cost", usage())
        );
        assert_eq!(
            Start::parse("#z=cost&space.z=role", usage()).space.z,
            "role"
        );
        for hash in [
            "#scatter.z=cost",
            "#scatter.zscale=linear",
            "#plot.x=role",
            "#space.days=7",
            "#space.view=space",
            "#space.lang=en",
            "#space.x=nothing",
        ] {
            assert_eq!(Start::parse(hash, usage()), Start::default(), "{hash}");
        }
        // 頭の付いた刻み方とそろえは、その画面の欄が決まった後に当てる。
        let start = Start::parse("#space.yscale=linear&space.y=cost&space.align=", usage());
        assert_eq!(start.space.y, "cost");
        assert_eq!(start.space.spacing.0[1], Some(Spacing::Linear));
        assert!(start.space.align.touched());
        assert_eq!(start.slots.spacing, Spacings::default());
    }

    #[test]
    fn 見る人が替えた欄と_刻み方を選んだ軸と_そろえを押した画面の軸に印を付ける() {
        let view = usage();
        let before = Slots::default();
        // 欄を替えた置き場。
        let mut pinned = Pinned::default();
        let after = Slots {
            color: "role".into(),
            ..before.clone()
        };
        pinned.touch_scatter(&before, &after);
        assert_eq!(pinned.scatter, [false, false, true, false]);
        // 刻み方を選んだ軸（欄は替えていない）。
        let mut pinned = Pinned::default();
        let mut after = before.clone();
        after.spacing.set(1, view, "cost", Spacing::Linear);
        pinned.touch_scatter(&before, &after);
        assert_eq!(pinned.scatter, [false, true, false, false]);
        // そろえを押したら、軸の置き場にみな。
        let mut pinned = Pinned::default();
        let mut after = before.clone();
        after.align.set(&[false, false], 0, true);
        pinned.touch_scatter(&before, &after);
        assert_eq!(pinned.scatter, [true, true, false, false]);
        // 欄を替えてそろえが外れただけなら、そろえは見る人の選びでない（替えた置き場だけ）。
        let touched = Slots {
            align: Aligns::chosen([true, true, false]),
            ..before.clone()
        };
        let mut pinned = Pinned::default();
        let after = Slots {
            x: "model".into(),
            align: Aligns::default(),
            ..touched.clone()
        };
        pinned.touch_scatter(&touched, &after);
        assert_eq!(pinned.scatter, [true, false, false, false]);
        // 空間: Z の刻み方と、そろえ（X・Y・Z）。
        let before = SpaceSlots::default();
        let mut pinned = Pinned::default();
        let mut after = before.clone();
        after.spacing.set(2, view, "outputTokens", Spacing::Linear);
        pinned.touch_space(&before, &after);
        assert_eq!(pinned.space, [false, false, true, false, false]);
        let spaced = after.clone();
        let mut after = spaced.clone();
        after.align.set(&[false, false, false], 2, true);
        pinned.touch_space(&spaced, &after);
        assert_eq!(pinned.space, [true, true, true, false, false]);
        // 印の在る欄と刻み方とそろえは書かれ、読むと同じ。
        let start = Start {
            space: after,
            pinned,
            ..Start::default()
        };
        let hash = start.hash(None);
        assert_eq!(
            hash,
            "#space.x=model&space.y=role&z=outputTokens&zscale=linear&space.align=z"
        );
        assert_eq!(Start::parse(&hash, view).space, start.space);
    }

    #[test]
    fn url_は_元と違う字が落ち着いて_何も引いていない時だけ書く() {
        let s = |text: &str| Some(text.to_owned());
        // 初めの答えの前は、書かない。
        let mut rewrite = Rewrite::default();
        assert_eq!(rewrite.step(None, None, true, 0), Step::Idle);
        // 元と同じなら書かない（開いただけでは書かない）。
        assert_eq!(
            rewrite.step(s("#days=7"), Some("#days=7"), true, 10),
            Step::Idle
        );
        // 替わったら、落ち着くまで待つ。
        assert_eq!(
            rewrite.step(s("#days=90"), None, true, 100),
            Step::Wait(SETTLE_MS)
        );
        assert_eq!(
            rewrite.step(s("#days=90"), None, true, 300),
            Step::Wait(100)
        );
        // 待つ間にまた替われば、そこから数え直す。
        assert_eq!(
            rewrite.step(s("#days=365"), None, true, 350),
            Step::Wait(SETTLE_MS)
        );
        // 引いている間・再生している間は書かない。離せば、落ち着いていれば書く。
        assert_eq!(
            rewrite.step(s("#days=365"), None, false, 700),
            Step::Wait(SETTLE_MS)
        );
        assert_eq!(
            rewrite.step(s("#days=365"), None, true, 700),
            Step::Write("#days=365".into())
        );
        assert_eq!(rewrite.step(s("#days=365"), None, true, 800), Step::Idle);
        // 元に戻しても、書いた字と違うので書く（空の字は # ごと消す）。
        assert_eq!(rewrite.step(s(""), None, true, 900), Step::Wait(SETTLE_MS));
        assert_eq!(
            rewrite.step(s(""), None, true, 1200),
            Step::Write(String::new())
        );
        // 元が無ければ（答えの前に見る人が替えた）、初めの字もすぐ書く。
        let mut rewrite = Rewrite::default();
        assert_eq!(
            rewrite.step(s("#days=7"), None, true, 0),
            Step::Wait(SETTLE_MS)
        );
        assert_eq!(
            rewrite.step(s("#days=7"), None, true, SETTLE_MS),
            Step::Write("#days=7".into())
        );
    }

    #[test]
    fn 表の並べと表の開け閉めと選んだ点と空間の目を_url_に書き_読むと同じ() {
        for hash in [
            "#sheet=open",
            "#sort=-cost",
            "#sort=model",
            "#sort=-0.points",
            "#sort=agent-type",
            "#sort=-1.agent-type",
            "#pick=2952031/se.1/claude-opus-5-5/main",
            "#pick=/a",
            "#pick=5",
            "#pick=5/",
            "#pick=5/a%2Fb/%E7%84%A1%E3%81%97",
            "#pick=-3/n1024/t1700000000000",
            "#eye=-1.10,0.60,5.20",
            "#days=7&view=space&x=model&sheet=open&sort=-cost&pick=7/a&eye=0.00,1.45,16.00&lang=en",
        ] {
            let start = Start::parse(hash, usage());
            let lang = hash.ends_with("lang=en").then_some("en");
            assert_eq!(start.hash(lang), hash, "{hash}");
            assert_eq!(Start::parse(&start.hash(lang), usage()), start, "{hash}");
        }
        // 読めない値は読み飛ばす（前の値のまま）。
        for hash in [
            "#sheet=yes",
            "#sort=-",
            "#sort=",
            "#sort=1abc",
            "#sort=a.b",
            "#sort=cost%20x",
            "#sort=Agent-type",
            "#pick=x/a",
            "#pick=5/%ZZ",
            "#eye=1,2",
            "#eye=a,b,c",
            "#eye=1,2,3,4",
            "#eye=NaN,0,1",
        ] {
            assert_eq!(Start::parse(hash, usage()), Start::default(), "{hash}");
        }
        assert!(
            !Start::parse("#sheet=open&sheet=shut", usage()).sheet,
            "後の物"
        );
        // 目は小数 2 桁に丸める。限りの外は、当てる時に限りに入れる。
        let start = Start::parse("#eye=1.234,0.5,3", usage());
        assert_eq!(start.eye, Some([123, 50, 300]));
        assert_eq!(start.hash(None), "#eye=1.23,0.50,3.00");
        let eye = eye_of([0, 500, 10_000]);
        assert_eq!(eye_marks(&eye), [0, 145, 1600]);
        assert_eq!(eye_of(eye_marks(&Eye::default())), Eye::default());
    }

    #[test]
    fn 選んだ点の鍵の字は_時の枠の番号と値を_スラッシュでつなぎ_無い所も見分けられる() {
        let key = |slot: Option<i64>, names: &[&str]| Key {
            slot,
            names: names.iter().map(|n| (*n).to_owned()).collect(),
        };
        let table = [
            (key(None, &[]), ""),
            (key(Some(5), &[]), "5"),
            (key(Some(5), &[""]), "5/"),
            (key(None, &[""]), "/"),
            (key(None, &["a/b"]), "/a%2Fb"),
            (key(Some(1), &["", ""]), "1//"),
            (key(Some(2), &["x y", "無"]), "2/x%20y/%E7%84%A1"),
        ];
        for (key, text) in table {
            assert_eq!(pick_text(&key), text, "{key:?}");
            assert_eq!(read_pick(text), Some(key), "{text}");
        }
    }
}
