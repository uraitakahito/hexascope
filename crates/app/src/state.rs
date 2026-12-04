//! 画面の状態のうち、描かない物: 期間・画面（散布図・空間）・欄の割り当て・選んだ点の鍵・初めの状態（URL の `#` の引数）・
//! 次に読む問い・読めなかった訳・`data-` の欄に書く今の状態。
use hexascope_core::agent_docs;
use hexascope_core::align::{self, Note};
use hexascope_core::{
    AgentDocs, Answer, Axes, Axis, Dim, FRAME_SECONDS, FourKeys, Issue, Kind, Spacing, View, Window,
};
use time::OffsetDateTime;

use crate::i18n::{t, t_args};
use time::format_description::well_known::Rfc3339;

/// 自動で読み直す間（ミリ秒）。10 分。前に読み始めた時から数える。
pub const REFRESH_MS: i64 = 600_000;

/// 見る期間（今から遡る長さ）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Period {
    Week,
    /// 初めの期間。
    #[default]
    Month,
    Quarter,
    Year,
}

impl Period {
    /// 選べる期間（画面に出す順）。
    pub const ALL: [Period; 4] = [Period::Week, Period::Month, Period::Quarter, Period::Year];

    /// 長さ（日）。
    pub fn days(self) -> i64 {
        match self {
            Period::Week => 7,
            Period::Month => 31,
            Period::Quarter => 90,
            Period::Year => 365,
        }
    }

    /// 画面に出す名。
    pub fn label(self) -> String {
        match self {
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
}

/// 軸ごとの刻み方の選び（X・Y・Z の順）。選んでいない軸は、欄の既定の刻み方（[`Dim::spacing`]）。
/// 欄の既定と同じ選びと、数でない欄の選びは持たない（同じ見た目の割り当てが、いつも同じ値になる）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spacings([Option<Spacing>; 3]);

impl Spacings {
    /// 軸 `k`（0・1・2）の、欄 `dim` での刻み方（数でない欄は、選びに依らず欄の既定）。
    pub fn of(&self, k: usize, dim: Dim) -> Spacing {
        match self.0.get(k).copied().flatten() {
            Some(chosen) if dim.kind() == Kind::Number => chosen,
            _ => dim.spacing(),
        }
    }

    /// 軸 `k` の、欄 `dim` での欄と刻み方。
    pub fn axis(&self, k: usize, dim: Dim) -> Axis {
        Axis::new(dim, self.of(k, dim))
    }

    /// 軸 `k` の刻み方を選ぶ（欄 `dim` の既定と同じ・数でない欄なら、選びを外す）。
    pub fn set(&mut self, k: usize, dim: Dim, spacing: Spacing) {
        if let Some(slot) = self.0.get_mut(k) {
            *slot = (dim.kind() == Kind::Number && spacing != dim.spacing()).then_some(spacing);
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

    /// 軸 `axes` の、見せるチェックと、効いている軸と、状態（`view` は今の答え。答えが無ければ空の答え）。
    pub fn resolve(&self, view: &View, axes: &[Axis]) -> Aligned {
        let checks = if self.touched {
            (0..axes.len())
                .map(|k| self.marks.get(k).copied().unwrap_or(false))
                .collect()
        } else {
            align::defaults(view, axes)
        };
        let on = align::effective(axes, &checks);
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

/// 散布図の欄の割り当て（X 軸・Y 軸・色・大きさと、X・Y 軸の刻み方と、そろえる軸のチェック）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slots {
    pub x: Dim,
    pub y: Dim,
    pub color: Dim,
    pub size: Dim,
    /// X・Y 軸の刻み方（Z の所は使わない）。
    pub spacing: Spacings,
    /// X・Y 軸のそろえる軸のチェック（Z の所は使わない）。
    pub align: Aligns,
}

impl Default for Slots {
    /// 既定の割り当て: 時刻と金額の図に、モデルの色と、出力トークンの大きさ。刻み方は欄の既定。
    fn default() -> Self {
        Self {
            x: Dim::Time,
            y: Dim::Cost,
            color: Dim::Model,
            size: Dim::OutputTokens,
            spacing: Spacings::default(),
            align: Aligns::default(),
        }
    }
}

/// 軸の刻み方の id（`data-x-scale` などに書く）。数でない欄の軸は空（刻み方を選べない）。
pub fn scale_id(axis: Axis) -> &'static str {
    if axis.dim.kind() == Kind::Number {
        axis.spacing.id()
    } else {
        ""
    }
}

impl Slots {
    /// X 軸の欄と刻み方。
    pub fn x_axis(&self) -> Axis {
        self.spacing.axis(0, self.x)
    }

    /// Y 軸の欄と刻み方。
    pub fn y_axis(&self) -> Axis {
        self.spacing.axis(1, self.y)
    }

    /// X・Y 軸の欄と刻み方。
    pub fn axes(&self) -> [Axis; 2] {
        [self.x_axis(), self.y_axis()]
    }
}

/// 空間の欄の割り当て（X 軸・Y 軸・Z 軸・色・大きさ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpaceSlots {
    pub x: Dim,
    pub y: Dim,
    pub z: Dim,
    pub color: Dim,
    pub size: Dim,
    /// X・Y・Z 軸の刻み方。
    pub spacing: Spacings,
    /// X・Y・Z 軸のそろえる軸のチェック。
    pub align: Aligns,
}

impl Default for SpaceSlots {
    /// 既定の割り当て: モデルと役割と出力トークンの空間に、金額の色と、回の数の大きさ（散布図の既定とは違う）。
    fn default() -> Self {
        Self {
            x: Dim::Model,
            y: Dim::Role,
            z: Dim::OutputTokens,
            color: Dim::Cost,
            size: Dim::Turns,
            spacing: Spacings::default(),
            align: Aligns::default(),
        }
    }
}

impl SpaceSlots {
    /// 3 つの軸の欄と刻み方。
    pub fn axes(&self) -> Axes {
        Axes {
            x: self.spacing.axis(0, self.x),
            y: self.spacing.axis(1, self.y),
            z: self.spacing.axis(2, self.z),
        }
    }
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
    /// 初めの点の種類（`points=issues`。four-keys を読めるまでは使用量の点を出す）。
    pub points: Points,
    /// 週の数の行を、記した物だけで描く（`recorded=1`。four-keys の `recordedOnly=true` の数）。
    pub recorded: bool,
}

impl Start {
    /// URL の `#` から後ろの字（`#days=7&view=space&x=model&y=cost&z=turns&color=role&size=turns`。頭の `#` は、
    /// 在っても無くてもよい）を読む。`days` は期間の日の数（7・31・90・365）、`view` は開く画面の id（`scatter`・`space`）、
    /// `x`・`y`・`z`・`color`・`size` は欄の id。`x`・`y`・`color`・`size` は、`view` で開く画面の割り当てに効く
    /// （並びは問わない）。`z` は、空間の割り当てに効く（散布図には Z が無い）。`xscale`・`yscale`・`zscale` は軸の刻み方の
    /// id（`log`・`linear`）で、欄の引数と同じ画面に効く。欄が決まった後に当てる（`#yscale=linear&y=cost` のように前に
    /// 書いても効く）。数でない欄の軸には効かない。`align` はそろえる軸のチェックの字（`xy`・`xyz` など。空はどれも
    /// チェックしない）で、`view` で開く画面に効き（散布図では `z` を読み飛ばす）、人が選んだとみなす（答えで既定に戻さない）。
    /// 知らない字は読み飛ばす。欄の前に書いても効く。`points` は初めの点の種類の id（`usage`・`issues`）、`recorded` は
    /// `1` で週の数の行を記した物だけで描く（`0` で既定）。
    /// 知らない名・知らない値・`=` の無い物は読み飛ばし、そこは既定のまま。同じ名が 2 度在れば、後の物。
    pub fn parse(hash: &str) -> Self {
        let mut start = Self::default();
        // 欄の引数は、どちらの画面に効くかが終わりまで決まらないので、読めた値を控えておく（x・y・color・size・z の順）。
        let mut dims: [Option<Dim>; 5] = [None; 5];
        // 刻み方の引数も、欄が決まるまで控える（xscale・yscale・zscale の順）。
        let mut scales: [Option<Spacing>; 3] = [None; 3];
        // そろえる軸のチェックも、画面が決まるまで控える。
        let mut aligns: Option<[bool; 3]> = None;
        for pair in hash.strip_prefix('#').unwrap_or(hash).split('&') {
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            let at = match name {
                "days" => {
                    let period = Period::ALL
                        .into_iter()
                        .find(|period| period.days().to_string() == value);
                    start.period = period.unwrap_or(start.period);
                    continue;
                }
                "window" => {
                    start.window = unescape(value)
                        .and_then(|v| Window::parse(&v))
                        .or(start.window);
                    continue;
                }
                "play" => {
                    start.play = match value {
                        "1" => true,
                        "0" => false,
                        _ => start.play,
                    };
                    continue;
                }
                "filter" => {
                    if let Some(text) = unescape(value) {
                        start.filter = text;
                    }
                    continue;
                }
                "points" => {
                    let points = Points::ALL.into_iter().find(|p| p.id() == value);
                    start.points = points.unwrap_or(start.points);
                    continue;
                }
                "recorded" => {
                    start.recorded = match value {
                        "1" => true,
                        "0" => false,
                        _ => start.recorded,
                    };
                    continue;
                }
                "view" => {
                    let screen = Screen::ALL.into_iter().find(|screen| screen.id() == value);
                    start.screen = screen.unwrap_or(start.screen);
                    continue;
                }
                "align" => {
                    let mut marks = [false; 3];
                    for c in value.chars() {
                        if let Some(k) = AXIS_LETTERS.iter().position(|l| *l == c) {
                            marks[k] = true;
                        }
                    }
                    aligns = Some(marks);
                    continue;
                }
                "xscale" | "yscale" | "zscale" => {
                    let k = match name {
                        "xscale" => 0,
                        "yscale" => 1,
                        _ => 2,
                    };
                    scales[k] = Spacing::parse(value).or(scales[k]);
                    continue;
                }
                "x" => 0,
                "y" => 1,
                "color" => 2,
                "size" => 3,
                "z" => 4,
                _ => continue,
            };
            if let Some(dim) = Dim::ALL.into_iter().find(|dim| dim.id() == value) {
                dims[at] = Some(dim);
            }
        }
        let [x, y, color, size, z] = dims;
        let put = |slot: &mut Dim, dim: Option<Dim>| *slot = dim.unwrap_or(*slot);
        // 刻み方は、決まった欄に当てる（数でない欄・欄の既定と同じ刻み方は、選びにならない）。
        let space = |spacing: &mut Spacings, k: usize, dim: Dim| {
            if let Some(s) = scales[k] {
                spacing.set(k, dim, s);
            }
        };
        match start.screen {
            Screen::Scatter => {
                let slots = &mut start.slots;
                put(&mut slots.x, x);
                put(&mut slots.y, y);
                put(&mut slots.color, color);
                put(&mut slots.size, size);
                space(&mut slots.spacing, 0, slots.x);
                space(&mut slots.spacing, 1, slots.y);
                if let Some([x, y, _]) = aligns {
                    slots.align = Aligns::chosen([x, y, false]);
                }
            }
            Screen::Space => {
                let slots = &mut start.space;
                put(&mut slots.x, x);
                put(&mut slots.y, y);
                put(&mut slots.color, color);
                put(&mut slots.size, size);
                space(&mut slots.spacing, 0, slots.x);
                space(&mut slots.spacing, 1, slots.y);
                if let Some(marks) = aligns {
                    slots.align = Aligns::chosen(marks);
                }
            }
        }
        put(&mut start.space.z, z);
        space(&mut start.space.spacing, 2, start.space.z);
        start
    }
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

/// 点のまとめの鍵（席の名・10 分の枠・モデル名・手伝いの種類の名）。選んだ点を、点の番号でなく、これで持つ
/// （読み直しで点の並びがずれても、同じ点を選んだままにする。名の表の番号でなく名そのものなので、表の並びにも因らない）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    actor: String,
    /// 10 分の枠の番号（UNIX の時刻を枠の長さで割った物）。
    frame: i64,
    model: String,
    agent: String,
}

impl Chosen {
    /// 点 `i` の鍵。無い点は無い。
    pub fn of(view: &View, i: usize) -> Option<Self> {
        let point = view.points().get(i)?;
        Some(Self {
            actor: view.text(Dim::Actor, i),
            frame: frame(point.t_ms),
            model: view.text(Dim::Model, i),
            agent: view.text(Dim::Agent, i),
        })
    }

    /// この鍵の点の番号。無ければ無い（答えが替わって、その点が無くなった）。点を 1 つずつ見る（答えが届いた時だけ呼ぶ）。
    pub fn find(&self, view: &View) -> Option<usize> {
        (0..view.len()).find(|i| {
            // 枠の番号を先に比べ、名の字を作るのは、枠が同じ点だけ。
            frame(view.points()[*i].t_ms) == self.frame
                && view.text(Dim::Actor, *i) == self.actor
                && view.text(Dim::Model, *i) == self.model
                && view.text(Dim::Agent, *i) == self.agent
        })
    }

    /// 1 つの字にした鍵（`席|枠の初めの時刻|モデル|手伝いの種類`。時刻は UTC の RFC 3339）。`data-selected` に書く。
    pub fn text(&self) -> String {
        let start = utc(self.frame.saturating_mul(FRAME_SECONDS));
        format!("{}|{start}|{}|{}", self.actor, self.model, self.agent)
    }
}

/// 時刻（UNIX の時刻。ミリ秒）の、10 分の枠の番号（点のまとめと同じ枠）。
fn frame(t_ms: i64) -> i64 {
    t_ms.div_euclid(FRAME_SECONDS * 1000)
}

/// 次に読む問い（`/api/rows` の期間。RFC 3339 の UTC の字）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub from: String,
    pub to: String,
}

impl Request {
    /// 今（UNIX の時刻。ミリ秒）から `days` 日遡る期間。秒より下は切り捨てる。
    pub fn back(now_ms: i64, days: i64) -> Self {
        let to = now_ms.div_euclid(1000);
        Self {
            from: utc(to - days * 24 * 60 * 60),
            to: utc(to),
        }
    }

    /// 読む先の path と引数（`/api/rows?from=…&to=…`）。時刻は UTC の `Z` の字なので、そのまま書ける。
    pub fn path(&self) -> String {
        format!("/api/rows?from={}&to={}", self.from, self.to)
    }

    /// 同じ期間の four-keys の読み先（`/api/four-keys?from=…&to=…`）。
    pub fn four_keys_path(&self) -> String {
        format!("/api/four-keys?from={}&to={}", self.from, self.to)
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
    /// サーバーが castlist に聞けなかった（`/api/rows` の 502）。
    Castlist,
    /// サーバーが four-keys に聞けなかった（`/api/four-keys` の 502）。
    FourKeys,
    /// サーバーが混んでいるか、時間がかかりすぎた（503）。
    Busy,
    /// ほかの状態の答え。
    Status(u16),
    /// 答えを読めない（JSON の形が違う）。
    Unreadable,
}

impl Failure {
    /// 帯と、初めて届かない時の画面の題（訳ごと）。
    pub fn title(self) -> String {
        match self {
            // castlist の名を出すのは、castlist に聞けなかった時だけ（ほかの訳で出すと、見る人を castlist に向けてしまう）。
            Failure::Castlist => t("failure-castlist-title"),
            Failure::Connect => t("failure-connect-title"),
            Failure::Busy => t("failure-busy-title"),
            Failure::FourKeys => t("failure-four-keys-title"),
            Failure::Status(_) | Failure::Unreadable => t("failure-unreadable-title"),
        }
    }

    /// 画面に出す訳の字。
    pub fn text(self) -> String {
        match self {
            Failure::Connect => t("failure-connect"),
            Failure::Castlist => t("failure-castlist"),
            Failure::Busy => t("failure-busy"),
            // 状態の番号は数え上げでないので、字で渡す（`1,000` のような形にしない）。
            Failure::Status(status) => {
                t_args("failure-status", &[("status", status.to_string().into())])
            }
            Failure::FourKeys => t("failure-four-keys"),
            Failure::Unreadable => t("failure-unreadable"),
        }
    }
}

/// `/api/rows` の答え（状態と本文）を、答えか、読めなかった訳にする。200 のほかは、本文を読まない。
pub fn read(status: u16, body: &[u8]) -> Result<Answer, Failure> {
    match status {
        200 => serde_json::from_slice(body).map_err(|_| Failure::Unreadable),
        502 => Err(Failure::Castlist),
        503 => Err(Failure::Busy),
        other => Err(Failure::Status(other)),
    }
}

/// 手伝いの種類の解説（roster の docs の `agents.json`）の、読みの状態。hexascope は解説を持たず、開いている間だけ持つ。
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

/// `/api/config` の答えを読む。200 のほか・読めない本文は誤り。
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
    let four_keys = match config.get("fourKeys") {
        Some(serde_json::Value::Bool(on)) => *on,
        // 前の版の server（four-keys の欄が無い）。
        None => false,
        _ => return Err("/api/config の fourKeys が真偽でない".to_owned()),
    };
    let callboard_link = match config.get("callboardLink") {
        Some(serde_json::Value::String(link)) => Some(link.clone()),
        Some(serde_json::Value::Null) | None => None,
        _ => return Err("/api/config の callboardLink が字でも null でもない".to_owned()),
    };
    Ok(Config {
        agent_docs,
        four_keys,
        callboard_link,
    })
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

/// 画面に渡す設定（`/api/config` の答え）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// 手伝いの種類の解説の JSON の URL（無ければ解説を出さない）。
    pub agent_docs: Option<String>,
    /// four-keys に聞く先が在るか（偽なら、点の種類「課題」を選べない）。
    pub four_keys: bool,
    /// callboard への link の頭（`http://127.0.0.1:8803`。後ろの `/` は無い）。
    pub callboard_link: Option<String>,
}

/// 点の種類（左の盤の切り替え）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Points {
    /// 使用量の点（まとめた行。初め）。
    #[default]
    Usage,
    /// 課題の点（課題の Key 1 つが点 1 つ。`/api/four-keys` が読めた時だけ選べる）。
    Issues,
}

impl Points {
    /// 選べる種類（左の盤の切り替えの順）。
    pub const ALL: [Points; 2] = [Points::Usage, Points::Issues];

    /// id（URL の `#points=` と、`data-kind` に書く）。
    pub fn id(self) -> &'static str {
        match self {
            Points::Usage => "usage",
            Points::Issues => "issues",
        }
    }
}

/// 課題の点の欄（散布図の軸と大きさに選べる物）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueField {
    /// 変更の数。
    Changes,
    /// リードタイムの中央（時間）。
    LeadTime,
    /// 額（USD）。
    Cost,
    /// 触った repo の数。
    Repos,
}

impl IssueField {
    /// 選べる欄（選びの一覧の順）。
    pub const ALL: [IssueField; 4] = [
        IssueField::Changes,
        IssueField::LeadTime,
        IssueField::Cost,
        IssueField::Repos,
    ];

    /// id（選びの部品の鍵）。
    pub fn id(self) -> &'static str {
        match self {
            IssueField::Changes => "changes",
            IssueField::LeadTime => "leadTime",
            IssueField::Cost => "cost",
            IssueField::Repos => "repos",
        }
    }

    /// 軸を log で刻むか（リードタイムと額は log、数は等間隔）。
    pub fn log(self) -> bool {
        matches!(self, IssueField::LeadTime | IssueField::Cost)
    }

    /// log の軸の下の端（これより小さい値は、ここに寄せる）。
    fn floor(self) -> f64 {
        match self {
            // 36 秒。
            IssueField::LeadTime => 0.01,
            IssueField::Cost => hexascope_core::COST_FLOOR,
            IssueField::Changes | IssueField::Repos => 0.0,
        }
    }

    /// 課題 `issue` の値（リードタイムの無い課題は無い。額は USD）。
    pub fn value(self, issue: &Issue) -> Option<f64> {
        match self {
            IssueField::Changes => Some(f64::from(issue.changes)),
            IssueField::LeadTime => issue.lead_time_hours,
            IssueField::Cost => Some(issue.cost_micro_usd as f64 / 1_000_000.0),
            IssueField::Repos => Some(f64::from(issue.repo_count())),
        }
    }

    /// 課題 `issue` の図の上の座標（log の欄は log10。値の無い課題は無い）。
    pub fn coord(self, issue: &Issue) -> Option<f64> {
        let v = self.value(issue)?;
        Some(if self.log() {
            v.max(self.floor()).log10()
        } else {
            v
        })
    }
}

/// 課題の点の散布図の割り当て（X 軸・Y 軸・大きさ）。色は 1 色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IssueSlots {
    pub x: IssueField,
    pub y: IssueField,
    pub size: IssueField,
}

impl Default for IssueSlots {
    /// 既定: 横 = リードタイム（log）・縦 = 額（log）・大きさ = 変更の数。
    fn default() -> Self {
        Self {
            x: IssueField::LeadTime,
            y: IssueField::Cost,
            size: IssueField::Changes,
        }
    }
}

/// callboard の課題の筋の頁（`<callboardLink>/messages/tasks/<Key>`）。Key の字は、URL の段に置けない字を `%` の形にする。
pub fn task_link(base: &str, key: &str) -> String {
    let mut link = format!("{base}/messages/tasks/");
    for byte in key.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            link.push(char::from(byte));
        } else {
            link.push_str(&format!("%{byte:02X}"));
        }
    }
    link
}

/// `/api/four-keys` の答え（状態と本文）を、答えか、読めなかった訳にする。200 のほかは、本文を読まない。
pub fn read_four_keys(status: u16, body: &[u8]) -> Result<FourKeys, Failure> {
    match status {
        200 => serde_json::from_slice(body).map_err(|_| Failure::Unreadable),
        502 => Err(Failure::FourKeys),
        503 => Err(Failure::Busy),
        other => Err(Failure::Status(other)),
    }
}

/// four-keys の答えの、読みの状態。hexascope は答えを持たず、開いている間だけ持つ。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum FourKeysState {
    /// 設定が無い（`/api/config` の `fourKeys` が偽）か、まだ設定を読めていない。課題の点を選べない。
    #[default]
    Off,
    /// 読んでいる間（読み直しの間は、前に読めた答えを [`FourKeysState::Ready`] のまま出す）。
    Loading,
    /// 読めた答え。
    Ready(FourKeys),
    /// 読めなかった（訳）。課題の点を選べない。
    Failed(Failure),
}

impl FourKeysState {
    /// 状態の id（`data-four-keys`）: `off`・`loading`・`ready`・`failed`。
    pub fn id(&self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Loading => "loading",
            Self::Ready(_) => "ready",
            Self::Failed(_) => "failed",
        }
    }
}

/// four-keys の読み: 設定（`fourKeys`）が真の時だけ、`/api/rows` と同じ期間（from・to）で読む。読むのは、行を読む時
/// （初め・読み直し・期間の選び替え・10 分おき）と、設定が後から届いた時。読んでいる間は次の読みを始めず、届いた後に読む
/// （答えが前後しない）。
#[derive(Clone, Debug, Default)]
pub struct FourKeysRead {
    /// 設定（`/api/config` の `fourKeys`）。まだ読めていなければ無い。
    on: Option<bool>,
    /// 今の状態。
    pub state: FourKeysState,
    /// 最後に行を読んだ問い（同じ期間で four-keys を読む）。
    asked: Option<Request>,
    /// 次に読む問い（読んでいる間に求められたら、届いてから読む）。
    due: Option<Request>,
    /// 読んでいる間（[`FourKeysRead::request`] が問いを返してから、[`FourKeysRead::loaded`] まで）。
    loading: bool,
}

impl FourKeysRead {
    /// 行を読み始めた（その期間で four-keys も読む）。
    pub fn asked(&mut self, request: &Request) {
        self.asked = Some(request.clone());
        if self.on == Some(true) {
            self.due = Some(request.clone());
            if self.answer().is_none() {
                self.state = FourKeysState::Loading;
            }
        }
    }

    /// 設定が届いた（`Some(fourKeys)`。設定を読めなければ `None`）。状態か答えが替わったなら真。
    ///
    /// 設定の読み直し（「読み直す」のたび）が読めなければ、前に分かった設定と答えを残す（一時の 503 で、課題の点を
    /// 選べなくしない）。初めて読む設定が読めなければ、読めない訳を持つ。
    pub fn configured(&mut self, four_keys: Option<bool>) -> bool {
        let was = self.on;
        let before = self.state.clone();
        match four_keys {
            // 同じ設定がまた届いた（読み直しのたびに設定を読む）なら、何もしない（読むのは、行を読む時）。
            Some(true) if was == Some(true) => {}
            Some(true) => {
                self.on = Some(true);
                self.due = self.asked.clone();
                self.state = FourKeysState::Loading;
            }
            Some(false) => {
                self.on = Some(false);
                self.due = None;
                self.state = FourKeysState::Off;
            }
            None if was.is_some() => {}
            None => {
                self.on = Some(false);
                self.due = None;
                self.state = FourKeysState::Failed(Failure::Unreadable);
            }
        }
        self.state != before
    }

    /// 今読むべきなら、その問い（返した時から [`FourKeysRead::loaded`] までが読んでいる間）。
    pub fn request(&mut self) -> Option<Request> {
        if self.loading {
            return None;
        }
        let request = self.due.take()?;
        self.loading = true;
        Some(request)
    }

    /// 読みの結果を渡す。答えを当てた（状態が替わった）なら真。設定が偽になった後の答えと、読んでいる間に次の問いが
    /// 求められた時の答えは捨てる（次の読みが替える）。
    pub fn loaded(&mut self, result: Result<FourKeys, Failure>) -> bool {
        self.loading = false;
        if self.on != Some(true) || self.due.is_some() {
            return false;
        }
        self.state = match result {
            Ok(answer) => FourKeysState::Ready(answer),
            Err(why) => FourKeysState::Failed(why),
        };
        true
    }

    /// 読めた答え（読めた時だけ）。
    pub fn answer(&self) -> Option<&FourKeys> {
        match &self.state {
            FourKeysState::Ready(answer) => Some(answer),
            _ => None,
        }
    }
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
    pub x: &'static str,
    pub y: &'static str,
    pub color: &'static str,
    pub size: &'static str,
    /// 空間の Z 軸の欄の id。散布図の時は空。
    pub z: &'static str,
    /// X・Y 軸の刻み方の id（`log`・`linear`。今の画面の割り当て）。数でない欄の軸は空。
    pub x_scale: &'static str,
    pub y_scale: &'static str,
    /// 空間の Z 軸の刻み方の id。数でない欄・散布図の時は空。
    pub z_scale: &'static str,
    /// 今の画面で、そろえが効いている軸の字（`xy`・`xyz` など。そろえていなければ空）。
    pub align: String,
    /// 今の画面のそろえの状態（[`Note::id`]: `aligned`・`free`・`squashed`・`none`）。
    pub align_note: &'static str,
    /// 選んだ点の鍵の字（[`Chosen::text`]）。選んでいない時と、散布図の時は空。
    pub selected: String,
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
    /// 表が出ているか（`open`）、しまってあるか（`shut`）。
    pub sheet: &'static str,
    /// 最後に読めた時刻（答えの `asOf`）。まだ読めていなければ空。
    pub as_of: String,
    /// 画面の言語の id（`ja`・`en`）。
    pub lang: &'static str,
    /// 手伝いの種類の解説の読みの状態（[`Docs::id`]）。
    pub docs: &'static str,
    /// 出している点の種類（[`Points::id`]: `usage`・`issues`）。
    pub kind: &'static str,
    /// four-keys の読みの状態（[`FourKeysState::id`]）。
    pub four_keys: &'static str,
    /// 課題の点の数（four-keys を読めていなければ 0）。
    pub issues: usize,
    /// 選んだ課題の Key（選んでいなければ空。使用量の点の選びとは別に持つ）。
    pub issue: String,
    /// 選んだ課題の、callboard の課題の筋への link（選んでいない・link の頭が無い時は空）。
    pub issue_link: String,
    /// 課題の散布図に描いた点のうち、Key の順で初めの点の中心（`probe` と同じ形。e2e が押す）。課題の点を出していない時・
    /// 描いた点が無い時は空。
    pub issue_probe: String,
    /// 週の数の行（時の帯の下）に出した週の数（行を出していなければ 0）。
    pub weeks: usize,
    /// 週の数の行を、記した物だけで描いているか（左の盤の「記した物だけ」）。
    pub recorded: bool,
    /// 週の数の行に出した、推し量りのデプロイの和（記した物だけの時と、行を出していない時は 0）。
    pub inferred: i64,
}

/// URL の `#` から後ろの字 `hash` の `lang=` だけを、`lang` に書き替えた字（頭に `#`）。ほかの引数は、並びも
/// 符号の形（`%` の形）もそのまま保つ（空の組 `&&` は消す。読み方は同じ）。`lang=` が無ければ終わりに足し、2 つ以上
/// 在れば 1 つにする（名だけで `=` の無い `lang` も消す）。
pub fn hash_with_lang(hash: &str, lang: crate::i18n::Lang) -> String {
    let mut pairs: Vec<&str> = hash
        .strip_prefix('#')
        .unwrap_or(hash)
        .split('&')
        .filter(|pair| !pair.is_empty() && pair.split('=').next() != Some("lang"))
        .collect();
    let lang = format!("lang={}", lang.id());
    pairs.push(&lang);
    format!("#{}", pairs.join("&"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn 言語を替えると_url_の_lang_だけを書き替える() {
        assert_eq!(hash_with_lang("", Lang::En), "#lang=en");
        assert_eq!(hash_with_lang("#", Lang::En), "#lang=en");
        assert_eq!(hash_with_lang("#lang=ja", Lang::En), "#lang=en");
        // ほかの引数は、並びも % の形もそのまま。
        assert_eq!(
            hash_with_lang(
                "#view=space&filter=%E7%84%A1%E3%81%97&lang=ja&x=model",
                Lang::En
            ),
            "#view=space&filter=%E7%84%A1%E3%81%97&x=model&lang=en"
        );
        // % の形にしていない字も、そのまま。
        assert_eq!(
            hash_with_lang("#filter=無し", Lang::Ja),
            "#filter=無し&lang=ja"
        );
        // 2 つ以上在れば 1 つに。名だけ（= の無い）の lang も消す。
        assert_eq!(
            hash_with_lang("#lang=xx&days=7&lang", Lang::Ja),
            "#days=7&lang=ja"
        );
        // 名が lang で始まるだけの引数は残す。
        assert_eq!(
            hash_with_lang("#language=1", Lang::Ja),
            "#language=1&lang=ja"
        );
        // 書き替えた字を読んでも、ほかの引数は同じに読める。
        let hash = hash_with_lang("#days=7&view=space&x=model", Lang::En);
        let start = Start::parse(&hash);
        assert_eq!((start.period, start.screen), (Period::Week, Screen::Space));
    }

    /// 2026-11-28T12:34:56.789Z（UNIX の時刻。ミリ秒）。
    const NOW: i64 = 1_795_869_296_789;

    #[test]
    fn 期間は_7_日_31_日_90_日_1_年_初めは_31_日() {
        let table = [
            (Period::Week, 7, "7 日"),
            (Period::Month, 31, "31 日"),
            (Period::Quarter, 90, "90 日"),
            (Period::Year, 365, "1 年"),
        ];
        assert_eq!(table.map(|row| row.0), Period::ALL);
        for (period, days, label) in table {
            assert_eq!(period.days(), days, "{period:?}");
            assert_eq!(period.label(), label, "{period:?}");
        }
        assert_eq!(Period::default(), Period::Month);
    }

    #[test]
    fn 既定の割り当ては_時刻と金額_色はモデル_大きさは出力トークン() {
        assert_eq!(
            Slots::default(),
            Slots {
                x: Dim::Time,
                y: Dim::Cost,
                color: Dim::Model,
                size: Dim::OutputTokens,
                spacing: Spacings::default(),
                align: Aligns::default(),
            }
        );
    }

    #[test]
    fn 初めの状態は_hash_の引数で決まり_何も無ければ既定() {
        // 何も無い（`#` だけ・空）なら、既定（31 日・時刻と金額・モデルの色・出力トークンの大きさ）。
        for hash in ["", "#"] {
            assert_eq!(Start::parse(hash), Start::default(), "{hash:?}");
        }
        assert_eq!(Start::default().period, Period::Month);
        assert_eq!(Start::default().slots, Slots::default());
        // どの引数も在る。
        let all = Start {
            period: Period::Week,
            slots: Slots {
                x: Dim::Model,
                y: Dim::Cost,
                color: Dim::Role,
                size: Dim::Turns,
                spacing: Spacings::default(),
                align: Aligns::default(),
            },
            ..Start::default()
        };
        assert_eq!(
            Start::parse("#days=7&x=model&y=cost&color=role&size=turns"),
            all
        );
        // 頭の `#` は無くてもよい。並びは問わない。
        assert_eq!(
            Start::parse("size=turns&color=role&y=cost&x=model&days=7"),
            all
        );
        // 在る引数だけが替わり、ほかは既定のまま。
        assert_eq!(
            Start::parse("#days=90"),
            Start {
                period: Period::Quarter,
                ..Start::default()
            }
        );
        assert_eq!(
            Start::parse("#color=actor"),
            Start {
                slots: Slots {
                    color: Dim::Actor,
                    ..Slots::default()
                },
                ..Start::default()
            }
        );
    }

    #[test]
    fn hash_の_days_は_選べる期間の日の数だけ_欄は_id_のどれも() {
        for period in Period::ALL {
            let hash = format!("#days={}", period.days());
            assert_eq!(Start::parse(&hash).period, period, "{hash}");
        }
        // 欄の id は、どの欄も、どの置き場にも書ける（大文字と小文字は分ける）。
        for dim in Dim::ALL {
            let id = dim.id();
            let start = Start::parse(&format!("#x={id}&y={id}&color={id}&size={id}"));
            assert_eq!(
                start.slots,
                Slots {
                    x: dim,
                    y: dim,
                    color: dim,
                    size: dim,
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
            "#x=nope",
            "#x=Model",
            "#size=outputtokens",
            "#color=",
            "#y=%63ost",
        ] {
            assert_eq!(Start::parse(hash), Start::default(), "{hash}");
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
            assert_eq!(Start::parse(hash), Start::default(), "{hash}");
        }
        // 読めない物が混じっていても、読める物は読む。
        assert_eq!(
            Start::parse("#days=8&x=model&nope=1&&y=nope&size=turns&color"),
            Start {
                period: Period::Month,
                slots: Slots {
                    x: Dim::Model,
                    size: Dim::Turns,
                    ..Slots::default()
                },
                ..Start::default()
            }
        );
        // 同じ名が 2 度在れば、後の物（後の物が読めなければ、前の物のまま）。
        assert_eq!(Start::parse("#days=7&days=90").period, Period::Quarter);
        assert_eq!(Start::parse("#days=7&days=8").period, Period::Week);
        assert_eq!(Start::parse("#x=model&x=actor").slots.x, Dim::Actor);
    }

    #[test]
    fn hash_の_points_と_recorded_は知らない名として読み飛ばす() {
        assert_eq!(
            Start::parse("#points=issues&recorded=1&days=7"),
            Start::parse("#days=7")
        );
        for hash in [
            "#points=issues",
            "#points=usage",
            "#recorded=1",
            "#recorded=0",
        ] {
            assert_eq!(Start::parse(hash), Start::default(), "{hash}");
        }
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
    fn 空間の既定の割り当ては_モデルと役割と出力トークン_色は金額_大きさは回の数() {
        let space = SpaceSlots::default();
        assert_eq!(
            space,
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
        assert_eq!(
            space.axes(),
            Axes {
                x: Dim::Model.into(),
                y: Dim::Role.into(),
                z: Dim::OutputTokens.into(),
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
        assert_eq!(Start::parse("#view=space"), space(SpaceSlots::default()));
        assert_eq!(
            Start::parse("#view=scatter"),
            Start::default(),
            "散布図は既定の画面"
        );
        // 空間で開くなら、x などは空間の割り当てに効き、散布図の割り当ては既定のまま。並びは問わない。
        let want = space(SpaceSlots {
            x: Dim::Role,
            y: Dim::Actor,
            z: Dim::Turns,
            color: Dim::Model,
            size: Dim::Cost,
            spacing: Spacings::default(),
            align: Aligns::default(),
        });
        for hash in [
            "#view=space&x=role&y=actor&z=turns&color=model&size=cost",
            "#x=role&y=actor&z=turns&color=model&size=cost&view=space",
            "size=cost&color=model&view=space&z=turns&y=actor&x=role",
        ] {
            let start = Start::parse(hash);
            assert_eq!(start, want, "{hash}");
            assert_eq!(start.slots, Slots::default(), "{hash}");
        }
        // 散布図で開くなら、x などは散布図の割り当てに効く。z は空間の割り当て（散布図に Z は無い）。
        assert_eq!(
            Start::parse("#view=scatter&x=role&z=turns"),
            Start {
                slots: Slots {
                    x: Dim::Role,
                    ..Slots::default()
                },
                space: SpaceSlots {
                    z: Dim::Turns,
                    ..SpaceSlots::default()
                },
                ..Start::default()
            }
        );
        // 期間とも一緒に書ける。
        let start = Start::parse("#days=90&view=space&z=maxContext");
        assert_eq!(start.period, Period::Quarter);
        assert_eq!(start.screen, Screen::Space);
        assert_eq!(start.space.z, Dim::MaxContext);
    }

    #[test]
    fn 刻み方の選びは_欄の既定と同じ時と数でない欄の時は持たず_欄を替えると外せる() {
        let mut s = Spacings::default();
        assert_eq!(s.of(1, Dim::Cost), Spacing::Log);
        s.set(1, Dim::Cost, Spacing::Linear);
        assert_eq!(s.of(1, Dim::Cost), Spacing::Linear);
        // 既定と同じ刻み方を選ぶと、選びを持たない形（初めと同じ値）に戻る。
        s.set(1, Dim::Cost, Spacing::Log);
        assert_eq!(s, Spacings::default());
        // 数でない欄の軸は、選べない。
        s.set(0, Dim::Time, Spacing::Log);
        s.set(2, Dim::Model, Spacing::Log);
        assert_eq!(s, Spacings::default());
        // 文脈の長さ（既定は等間隔）は、log を選べる。
        s.set(2, Dim::MaxContext, Spacing::Log);
        assert_eq!(
            s.axis(2, Dim::MaxContext),
            Axis::new(Dim::MaxContext, Spacing::Log)
        );
        s.clear(2);
        assert_eq!(s, Spacings::default());
        // 選んだ後に軸の欄が数でない欄になれば、その軸は欄の既定（選びの log が残っていても使わない）。
        s.set(1, Dim::MaxContext, Spacing::Log);
        assert_eq!(s.of(1, Dim::MaxContext), Spacing::Log);
        assert_eq!(s.of(1, Dim::Model), Spacing::Linear);
        assert_eq!(s.of(1, Dim::Time), Spacing::Linear);
        assert!(!s.axis(1, Dim::Model).log());
        s.clear(1);
        // 軸の番号の外は、何もしない。
        s.set(3, Dim::Cost, Spacing::Linear);
        s.clear(3);
        assert_eq!(s.of(3, Dim::Cost), Spacing::Log);
    }

    #[test]
    fn hash_の_scale_は_欄が決まった後に当て_並びを問わず_数でない欄と知らない値は読み飛ばす() {
        let linear_y = |slots: Slots| slots.y_axis().spacing;
        // 散布図の Y（既定は金額）を等間隔に。欄の引数の前に書いても後に書いても効く。
        for hash in [
            "#yscale=linear",
            "#yscale=linear&y=cost",
            "#y=cost&yscale=linear",
        ] {
            assert_eq!(
                linear_y(Start::parse(hash).slots),
                Spacing::Linear,
                "{hash}"
            );
        }
        // 欄を回の数にして等間隔。X（時刻）は数でないので、xscale は効かない。
        let start = Start::parse("#xscale=log&yscale=linear&y=turns");
        assert_eq!(start.slots.y_axis(), Axis::new(Dim::Turns, Spacing::Linear));
        assert_eq!(start.slots.x_axis(), Axis::new(Dim::Time, Spacing::Linear));
        // 文脈の長さを log に。
        let start = Start::parse("#x=maxContext&xscale=log");
        assert_eq!(
            start.slots.x_axis(),
            Axis::new(Dim::MaxContext, Spacing::Log)
        );
        // 空間で開けば、xscale・yscale は空間の割り当てに効き、zscale は空間の Z に効く（並びを問わない）。
        for hash in [
            "#view=space&zscale=linear&z=cost",
            "#zscale=linear&view=space&z=cost",
        ] {
            let start = Start::parse(hash);
            assert_eq!(
                start.space.axes().z,
                Axis::new(Dim::Cost, Spacing::Linear),
                "{hash}"
            );
            assert_eq!(start.slots, Slots::default(), "{hash}");
        }
        let start = Start::parse("#view=space&x=cost&xscale=linear");
        assert_eq!(start.space.axes().x, Axis::new(Dim::Cost, Spacing::Linear));
        assert_eq!(start.slots, Slots::default());
        // 散布図で開けば、zscale は空間の Z（既定は出力トークン）に効く。
        assert_eq!(
            Start::parse("#zscale=linear").space.axes().z,
            Axis::new(Dim::OutputTokens, Spacing::Linear)
        );
        // 知らない値・大文字・空は読み飛ばす。後の物が読めなければ、前の物のまま。
        for hash in [
            "#yscale=Linear",
            "#yscale=",
            "#yscale",
            "#YSCALE=linear",
            "#yscale=log",
        ] {
            assert_eq!(Start::parse(hash), Start::default(), "{hash}");
        }
        assert_eq!(
            linear_y(Start::parse("#yscale=linear&yscale=nope").slots),
            Spacing::Linear
        );
    }

    #[test]
    fn hash_の_align_は_view_で開く画面に効き_欄の前に書いても効き_知らない字は読み飛ばす() {
        // 散布図の X・Y。欄の前に書いても後に書いても同じ。人が選んだとみなす。
        let start = Start::parse("#align=xy&x=inputTokens&y=outputTokens");
        assert_eq!(start.slots.align, Aligns::chosen([true, true, false]));
        assert!(start.slots.align.touched());
        assert_eq!(
            (start.slots.x, start.slots.y),
            (Dim::InputTokens, Dim::OutputTokens)
        );
        assert_eq!(
            Start::parse("#x=inputTokens&y=outputTokens&align=xy").slots,
            start.slots
        );
        // 空は、どれもチェックしない（人が選んだ形なので、答えで既定に戻さない）。
        let none = Start::parse("#align=");
        assert_eq!(none.slots.align, Aligns::chosen([false; 3]));
        assert!(none.slots.align.touched());
        // 知らない字・大文字は読み飛ばす。散布図には Z が無いので、z も読み飛ばす。
        assert_eq!(
            Start::parse("#align=xQz").slots.align,
            Aligns::chosen([true, false, false])
        );
        assert_eq!(
            Start::parse("#align=XY").slots.align,
            Aligns::chosen([false; 3])
        );
        // 空間で開けば空間に効き（並びを問わない）、散布図は既定のまま。
        for hash in ["#view=space&align=xyz", "#align=zyx&view=space"] {
            let start = Start::parse(hash);
            assert_eq!(start.space.align, Aligns::chosen([true; 3]), "{hash}");
            assert_eq!(start.slots, Slots::default(), "{hash}");
        }
        // そろえられない軸の字も、印として持つ（効くかは画面が決める）。
        assert_eq!(
            Start::parse("#view=space&align=yz").space.align,
            Aligns::chosen([false, true, true])
        );
        // `=` の無い物は読み飛ばす（既定のまま）。同じ名が 2 度在れば、後の物。
        assert_eq!(Start::parse("#align"), Start::default());
        assert_eq!(
            Start::parse("#align=xy&align=").slots.align,
            Aligns::chosen([false; 3])
        );
    }

    #[test]
    fn そろえる軸は_触るまで既定で_触ると見せていた形から人の印を保ち_欄の替わりで既定に戻る() {
        let view = View::default();
        let tokens = [Dim::InputTokens.into(), Dim::OutputTokens.into()];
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
            Dim::InputTokens.into(),
            Axis::new(Dim::OutputTokens, Spacing::Linear),
        ];
        assert_eq!(align.resolve(&view, &mixed).checks, [false, true]);
        assert_eq!(align.resolve(&view, &mixed).note, Note::Unavailable);
        // 欄を選び替えたら、触っていない形に戻す。
        align.clear();
        assert_eq!(align, Aligns::default());
        // 今の初めの割り当て（時刻 × 金額）には、そろえられる組が無い。
        let first = Slots::default().axes();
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
            assert_eq!(Start::parse(hash), Start::default(), "{hash}");
        }
        // 後の物が読めなければ、前の物のまま。読めない画面の名では、x は既定の画面（散布図）に効く。
        assert_eq!(Start::parse("#view=space&view=nope").screen, Screen::Space);
        assert_eq!(
            Start::parse("#view=space&view=scatter").screen,
            Screen::Scatter
        );
        assert_eq!(Start::parse("#z=turns&z=nope").space.z, Dim::Turns);
        let start = Start::parse("#view=nope&x=role");
        assert_eq!(start.screen, Screen::Scatter);
        assert_eq!(start.slots.x, Dim::Role);
        assert_eq!(start.space, SpaceSlots::default());
    }

    /// 席・時刻・モデル・手伝いの種類の、行 1 つの答え。
    fn one(actor: &str, t: &str, model: &str, agent: &str) -> Answer {
        let body = serde_json::json!({
            "asOf": null, "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z",
            "truncated": false, "truncatedBy": null, "windows": 1, "castlistCalls": 1,
            "actors": ["other.1", actor], "models": ["other", model], "roles": ["se"], "keys": ["t-1"],
            "agents": ["other", agent], "withoutCosts": 0,
            "rows": {
                "t": ["2026-11-01T00:00:00Z", t], "actor": [0, 1], "model": [0, 1], "role": [0, 0],
                "key": [0, 0], "agent": [0, 1], "costMicroUsd": [1, 2], "inputTokens": [0, 0],
                "outputTokens": [0, 0], "cacheReadTokens": [0, 0], "cacheWriteTokens": [0, 0], "cacheReadCostMicroUsd": [0, 0], "cacheWriteCostMicroUsd": [0, 0], "outputCostMicroUsd": [0, 0], "inputCostMicroUsd": [0, 0],
                "turns": [1, 1], "maxContext": [0, 0]
            }
        });
        serde_json::from_value(body).unwrap()
    }

    #[test]
    fn 選んだ点の鍵は_席と_10_分の枠と_モデルと手伝いの種類の名で決まり_1_つの字にできる() {
        let view = View::new(&one("se.1", "2026-11-27T10:07:30Z", "m", "Explore"));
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
        other.actors.reverse();
        other.rows.actor = vec![1, 0];
        assert_eq!(chosen.find(&View::new(&other)), Some(1));
        // 鍵のどれかが違えば、別の点。
        for answer in [
            one("se.2", "2026-11-27T10:07:30Z", "m", "Explore"),
            one("se.1", "2026-11-27T10:10:00Z", "m", "Explore"),
            one("se.1", "2026-11-27T10:07:30Z", "m2", "Explore"),
            one("se.1", "2026-11-27T10:07:30Z", "m", "main"),
        ] {
            assert_eq!(chosen.find(&View::new(&answer)), None);
        }
    }

    #[test]
    fn 次に読む問いは_今から遡る期間_秒より下は切り捨てる() {
        let request = Request::back(NOW, 31);
        assert_eq!(request.to, "2026-11-28T12:34:56Z");
        assert_eq!(request.from, "2026-10-28T12:34:56Z");
        assert_eq!(
            request.path(),
            "/api/rows?from=2026-10-28T12:34:56Z&to=2026-11-28T12:34:56Z"
        );
        assert_eq!(Request::back(NOW, 365).from, "2025-11-28T12:34:56Z");
        // 秒ちょうどの時刻。
        assert_eq!(Request::back(NOW - 789, 7).to, "2026-11-28T12:34:56Z");
        assert_eq!(Request::back(NOW - 790, 7).to, "2026-11-28T12:34:55Z");
    }

    #[test]
    fn 読めなかった訳の字() {
        for (why, text) in [
            (Failure::Connect, "hexascope のサーバーにつながりません"),
            (Failure::Castlist, "サーバーが castlist に聞けません"),
            (
                Failure::Busy,
                "サーバーが混んでいるか、時間がかかりすぎました",
            ),
            (Failure::Status(400), "サーバーの答えが 400 でした"),
            (Failure::Unreadable, "サーバーの答えを読めません"),
        ] {
            assert_eq!(why.text(), text, "{why:?}");
        }
    }

    #[test]
    fn 答えの読み方_200_は_json_を読み_502_と_503_とほかの状態は訳にする() {
        let body = br#"{
            "asOf": "2026-11-28T12:34:56.789Z", "from": "2026-10-28T12:34:56Z", "to": "2026-11-28T12:34:56Z",
            "truncated": true, "truncatedBy": "pages", "windows": 1, "castlistCalls": 2,
            "actors": ["se.1"], "models": ["m"], "roles": ["se"], "keys": ["t-1"], "agents": ["main"], "withoutCosts": 0,
            "rows": {
                "t": ["2026-11-27T10:01:00Z"], "actor": [0], "model": [0], "role": [0], "key": [0], "agent": [0],
                "costMicroUsd": [1], "inputTokens": [2], "outputTokens": [3], "cacheReadTokens": [4],
                "cacheWriteTokens": [5], "cacheReadCostMicroUsd": [0], "cacheWriteCostMicroUsd": [0], "outputCostMicroUsd": [0], "inputCostMicroUsd": [0], "turns": [6], "maxContext": [7]
            }
        }"#;
        let answer = read(200, body).unwrap();
        assert_eq!(answer.as_of.as_deref(), Some("2026-11-28T12:34:56.789Z"));
        assert_eq!(answer.truncated_by, Some(hexascope_core::Cut::Pages));
        assert_eq!(answer.actors, ["se.1"]);
        assert_eq!(answer.rows.len(), 1);
        assert_eq!(answer.rows.max_context, [7]);
        // 200 でも、読めない本文。
        assert_eq!(read(200, b"<html>"), Err(Failure::Unreadable));
        assert_eq!(read(200, b"{}"), Err(Failure::Unreadable));
        // 状態で分ける（本文は読まない）。
        assert_eq!(read(502, body), Err(Failure::Castlist));
        assert_eq!(read(503, body), Err(Failure::Busy));
        assert_eq!(read(400, body), Err(Failure::Status(400)));
        assert_eq!(read(404, b""), Err(Failure::Status(404)));
        assert_eq!(read(204, b""), Err(Failure::Status(204)));
    }

    #[test]
    fn 入口の引数の_window_play_filter() {
        let start =
            Start::parse("#window=2026-11-01T00:00:00Z/2026-11-02T00:00:00Z&play=1&filter=opus");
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
        assert_eq!(Start::parse("#filter=%E5%BD%B9%20a%26b").filter, "役 a&b");
        // 読めない窓・1 でない play・壊れた % の形は、読み飛ばす（既定のまま）。
        for hash in [
            "#window=x/y",
            "#window=2026-11-02T00:00:00Z/2026-11-01T00:00:00Z",
            "#play=yes",
            "#play=0",
            "#filter=%E5%",
        ] {
            assert_eq!(Start::parse(hash), Start::default(), "{hash}");
        }
        // ほかの引数と並べても、効き方は替わらない。
        let start = Start::parse("#view=space&filter=tpm&days=7");
        assert_eq!(
            (start.screen, start.period, start.filter.as_str()),
            (Screen::Space, Period::Week, "tpm")
        );
    }

    #[test]
    fn 入口の引数の_play_は後の物_壊れた_percent_と_window_の_percent() {
        assert!(!Start::parse("#play=1&play=0").play, "後の物");
        assert!(Start::parse("#play=0&play=1").play);
        assert_eq!(
            Start::parse("#filter=%+A"),
            Start::default(),
            "% の後が 16 進の 2 字でない"
        );
        assert_eq!(
            Start::parse("#window=2026-11-01T00%3A00%3A00Z%2F2026-11-02T00%3A00%3A00Z").window,
            Some(Window {
                from_ms: 1_793_491_200_000,
                to_ms: 1_793_577_600_000
            }),
            "encodeURIComponent で作った link"
        );
    }

    #[test]
    fn 設定の道の答えの_four_keys_と_callboard_の欄は形を問わず読み飛ばす() {
        // 今の server の答え（four-keys の欄が在る）も、前の版の答え（無い）も、解説の URL だけを読む。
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
    fn 設定の道の答えから_解説の_url_と_four_keys_の有無と_callboard_の_link_の頭を読む() {
        assert_eq!(
            read_config(
                200,
                br#"{"agentDocs":"https://d.example/agents.json","fourKeys":true,"callboardLink":"http://127.0.0.1:8803"}"#
            ),
            Ok(Config {
                agent_docs: Some("https://d.example/agents.json".to_owned()),
                four_keys: true,
                callboard_link: Some("http://127.0.0.1:8803".to_owned()),
            })
        );
        assert_eq!(
            read_config(
                200,
                br#"{"agentDocs":null,"fourKeys":false,"callboardLink":"http://127.0.0.1:8803"}"#
            ),
            Ok(Config {
                agent_docs: None,
                four_keys: false,
                callboard_link: Some("http://127.0.0.1:8803".to_owned()),
            })
        );
        // 前の版の server（four-keys の欄が無い）なら、four-keys は無く、link の頭も無い。
        assert_eq!(
            read_config(200, br#"{"agentDocs":null}"#),
            Ok(Config::default())
        );
        // 形の違う欄は誤り。
        assert!(read_config(200, br#"{"agentDocs":null,"fourKeys":"yes"}"#).is_err());
        assert!(read_config(200, br#"{"agentDocs":null,"callboardLink":3}"#).is_err());
        assert!(read_config(200, br#"{"agentDocs":3}"#).is_err());
        assert!(read_config(200, br#"{}"#).is_err());
        assert!(read_config(200, b"x").is_err());
        assert!(read_config(404, br#"{"agentDocs":null}"#).is_err());
    }

    #[test]
    fn four_keys_の答えの読み方_200_は_json_を読み_502_は_four_keys_に聞けない訳() {
        let body = br#"{"from":"2026-10-28T12:34:56Z","to":"2026-11-28T12:34:56Z","asOf":"2026-11-28T12:35:00Z",
            "truncated":true,"changes":[{"repo":"o/a","number":1,"issueKey":"t-1","leadTimeHours":2.0,
            "mergedAt":"2026-11-27T10:00:00Z","deployedAt":"2026-11-27T12:00:00Z"}],"weeks":[]}"#;
        let answer = read_four_keys(200, body).unwrap();
        assert!(answer.truncated);
        assert_eq!(answer.changes[0].issue_key.as_deref(), Some("t-1"));
        assert_eq!(read_four_keys(200, b"{}"), Err(Failure::Unreadable));
        assert_eq!(read_four_keys(502, body), Err(Failure::FourKeys));
        assert_eq!(read_four_keys(503, body), Err(Failure::Busy));
        assert_eq!(read_four_keys(404, b""), Err(Failure::Status(404)));
        assert_eq!(
            Failure::FourKeys.text(),
            "サーバーが four-keys に聞けません"
        );
        assert_eq!(Failure::FourKeys.title(), "four-keys に届きません");
        // 同じ期間で読む。
        let request = Request::back(NOW, 31);
        assert_eq!(
            request.four_keys_path(),
            "/api/four-keys?from=2026-10-28T12:34:56Z&to=2026-11-28T12:34:56Z"
        );
    }

    #[test]
    fn callboard_の課題の筋の_link_は_頭に_messages_tasks_と_key() {
        assert_eq!(
            task_link("http://127.0.0.1:8803", "t-9gxu"),
            "http://127.0.0.1:8803/messages/tasks/t-9gxu"
        );
        assert_eq!(
            task_link("https://cb.example", "AI-55"),
            "https://cb.example/messages/tasks/AI-55"
        );
        // 段に置けない字は % の形にする（Key の字は four-keys が返す物なので、念のため）。
        assert_eq!(
            task_link("https://cb.example", "a/b c?#"),
            "https://cb.example/messages/tasks/a%2Fb%20c%3F%23"
        );
        assert_eq!(
            task_link("https://cb.example", "課題"),
            "https://cb.example/messages/tasks/%E8%AA%B2%E9%A1%8C"
        );
    }

    #[test]
    fn 入口の引数の_points_は_issues_で課題の点_知らない値は読み飛ばす() {
        assert_eq!(Start::parse("#points=issues").points, Points::Issues);
        assert_eq!(Start::parse("#points=usage").points, Points::Usage);
        for hash in ["#points=Issues", "#points=", "#points"] {
            assert_eq!(Start::parse(hash), Start::default(), "{hash}");
        }
        assert_eq!(
            Start::parse("#points=issues&points=nope").points,
            Points::Issues
        );
        assert_eq!(Points::ALL.map(Points::id), ["usage", "issues"]);
    }

    #[test]
    fn 入口の引数の_recorded_は_1_で記した物だけ_0_で既定_ほかの値は読み飛ばす_同じ名は後の物() {
        assert!(Start::parse("#recorded=1").recorded);
        assert!(Start::parse("recorded=1&points=issues").recorded);
        assert!(!Start::parse("#recorded=0").recorded);
        for hash in ["#recorded=true", "#recorded=", "#recorded", "#recorded=0"] {
            assert_eq!(Start::parse(hash), Start::default(), "{hash}");
        }
        assert!(!Start::parse("#recorded=1&recorded=0").recorded, "後の物");
        assert!(
            Start::parse("#recorded=1&recorded=yes").recorded,
            "読めない値は読み飛ばす"
        );
    }

    #[test]
    fn 課題の点の既定の割り当ては_リードタイムと額_大きさは変更の数_log_はリードタイムと額() {
        assert_eq!(
            IssueSlots::default(),
            IssueSlots {
                x: IssueField::LeadTime,
                y: IssueField::Cost,
                size: IssueField::Changes,
            }
        );
        let issue = Issue {
            key: "t-1".to_owned(),
            changes: 3,
            lead_time_hours: Some(100.0),
            cost_micro_usd: 2_500_000,
            repos: vec!["o/a".to_owned(), "o/b".to_owned()],
            items: Vec::new(),
        };
        assert_eq!(IssueField::LeadTime.coord(&issue), Some(2.0));
        assert_eq!(IssueField::Cost.value(&issue), Some(2.5));
        assert_eq!(IssueField::Changes.coord(&issue), Some(3.0));
        assert_eq!(IssueField::Repos.coord(&issue), Some(2.0));
        let early = Issue {
            lead_time_hours: None,
            cost_micro_usd: 0,
            ..issue
        };
        assert_eq!(IssueField::LeadTime.coord(&early), None);
        // log の軸の下の端に寄せる。
        assert_eq!(IssueField::Cost.coord(&early), Some(-3.0));
    }

    fn four_keys_answer() -> FourKeys {
        FourKeys {
            from: "2026-10-28T12:34:56Z".to_owned(),
            to: "2026-11-28T12:34:56Z".to_owned(),
            ..FourKeys::default()
        }
    }

    #[test]
    fn four_keys_は_設定が真の時だけ_行と同じ期間で読み_読む間は次を待つ() {
        let first = Request::back(NOW, 31);
        let week = Request::back(NOW, 7);
        // 設定が届く前に行を読み始めた: まだ読まない（設定が無い形）。
        let mut read = FourKeysRead::default();
        read.asked(&first);
        assert_eq!(read.request(), None);
        assert_eq!(read.state.id(), "off");
        // 設定が真で届くと、行と同じ期間で読む。
        read.configured(Some(true));
        assert_eq!(read.state.id(), "loading");
        assert_eq!(read.request(), Some(first.clone()));
        assert_eq!(read.request(), None, "読んでいる間は次を始めない");
        assert!(read.loaded(Ok(four_keys_answer())));
        assert_eq!(read.state.id(), "ready");
        assert!(read.answer().is_some());
        // 期間を替えて行を読むと、同じ期間で読む。読み直しの間も、前の答えを出したまま。
        read.asked(&week);
        assert_eq!(read.state.id(), "ready");
        assert_eq!(read.request(), Some(week.clone()));
        // 読んでいる間にもう 1 度行を読んだ: 届いた答えは捨て、次の問いを読む。
        read.asked(&first);
        assert_eq!(read.request(), None);
        assert!(!read.loaded(Ok(FourKeys::default())));
        assert_eq!(read.answer(), Some(&four_keys_answer()));
        assert_eq!(read.request(), Some(first.clone()));
        // 読めなかった: 訳を持ち、前の答えは捨てる（課題の点を選べない）。
        assert!(read.loaded(Err(Failure::FourKeys)));
        assert_eq!(read.state, FourKeysState::Failed(Failure::FourKeys));
        assert!(read.answer().is_none());
        // 同じ設定がまた届いても、読み直さない（読むのは、行を読む時）。
        read.configured(Some(true));
        assert_eq!(read.request(), None);
        read.asked(&first);
        assert_eq!(read.request(), Some(first.clone()));
        // 読んでいる間に設定が偽になった: 届いた答えは捨て、設定が無い形。
        read.configured(Some(false));
        assert_eq!(read.state.id(), "off");
        assert!(!read.loaded(Ok(four_keys_answer())));
        assert_eq!(read.state.id(), "off");
        read.asked(&week);
        assert_eq!(read.request(), None);
        // 設定を読めない: 前に分かった設定（偽）のまま。
        read.configured(None);
        assert_eq!(read.state.id(), "off");
        assert_eq!(read.request(), None);
    }

    #[test]
    fn four_keys_の設定を読み直せなければ_前の設定と答えを残し_初めてなら読めない訳() {
        let first = Request::back(NOW, 31);
        let week = Request::back(NOW, 7);
        // 初めて読む設定が読めない: 訳を持ち、読まない。
        let mut read = FourKeysRead::default();
        read.asked(&first);
        read.configured(None);
        assert_eq!(read.state, FourKeysState::Failed(Failure::Unreadable));
        assert_eq!(read.request(), None);
        // 後から設定が真で届けば、読む。
        read.configured(Some(true));
        assert_eq!(read.request(), Some(first.clone()));
        assert!(read.loaded(Ok(four_keys_answer())));
        // 読み直しで設定だけが読めない（一時の 503 など）: 真の設定と読めた答えを残す。
        read.configured(None);
        assert_eq!(read.state.id(), "ready");
        assert_eq!(read.answer(), Some(&four_keys_answer()));
        read.asked(&week);
        assert_eq!(
            read.request(),
            Some(week),
            "設定は真のまま、行と同じ期間で読む"
        );
    }

    #[test]
    fn four_keys_の設定が行より先に届けば_初めの行の読みと同じ期間で読む() {
        let first = Request::back(NOW, 31);
        let mut read = FourKeysRead::default();
        read.configured(Some(true));
        assert_eq!(read.state.id(), "loading");
        assert_eq!(read.request(), None, "行をまだ読んでいない");
        read.asked(&first);
        assert_eq!(read.request(), Some(first));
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
}
