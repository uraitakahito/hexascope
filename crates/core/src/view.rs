//! 画面の計算: frame（[`Frame`]）の行を束ねた点の表（[`Merged`]）を、図の上の座標・目盛りの字・色・大きさに写す。
//!
//! 列ごとの振る舞い（座標・幅・目盛り・log の軸の下の端・字の書き方・カテゴリの並び）は、frame の列の記述（[`Field`]）と
//! 手がかり（`primary`）から決める。列は、frame の列の並びの番号か id（名）で引く（[`ColumnRef`]・[`AxisRef`]）。
//!
//! 画面（egui）を持たない純な計算。描くのは `crates/app`。
use time::OffsetDateTime;

use crate::dim::{Axis, Kind, Spacing, Unit};
use crate::frame::{Column, Decimals, Field, FieldType, Frame, Role};
use crate::points::NO_NAME;
use crate::points::{self, Merged, MergedColumn};
use crate::timeline::{self, Bars, Span};

/// 使用量の frame の列の、log の軸の下の端（列の `floor`。値は frame の列の記述が持ち、ここは試験と説明のための写し）。
/// 金額（USD）。
pub const COST_FLOOR: f64 = 0.001;

/// 1 リクエストあたりの金額（USD）。安い model の 1 リクエストは 0.001 ドルを下回るので、金額の下の端より 1 桁下げる。
pub const PER_RESPONSE_FLOOR: f64 = 0.0001;

/// 数（トークン・リクエスト数）。`floor` の無い列の下の端と同じ。
pub const COUNT_FLOOR: f64 = 1.0;

/// 金額の内訳（USD）。額の最小の単位（100 万分の 1 ドル）。
pub const MICRO_USD_FLOOR: f64 = 0.000_001;

/// 点の半径の、下と上の限り（画面の点の単位）。
pub const RADIUS_MIN: f32 = 2.5;
pub const RADIUS_MAX: f32 = 15.5;

/// 色（赤・緑・青）。
pub type Rgb = [u8; 3];

/// カテゴリの色の並び（並びの順に当て、越えたら初めに戻る）。
pub const PALETTE: [Rgb; 7] = [
    [86, 168, 255],
    [255, 122, 89],
    [64, 214, 160],
    [246, 196, 68],
    [190, 132, 255],
    [255, 110, 180],
    [120, 220, 232],
];

/// 連なる色の節（低い方から高い方へ）。
const RAMP: [[f32; 3]; 5] = [
    [40.0, 60.0, 160.0],
    [40.0, 170.0, 220.0],
    [80.0, 220.0, 150.0],
    [250.0, 210.0, 70.0],
    [255.0, 110.0, 70.0],
];

/// 主の量を、この倍の整数にして足す（カテゴリの並びと時の帯の棒。100 万分の 1 の単位。金額なら µ$）。
/// 浮動小数の足し算の順で、同じ額の並びや棒が揺れないよう、点ごとに整数に丸めてから足す。
const AMOUNT_SCALE: f64 = 1e6;

/// 小数を `digits` 桁まで書き、終わりの 0（と `.`）は落とす。
fn trimmed(x: f64, digits: usize) -> String {
    let text = format!("{x:.digits$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// 数を、短い字にする（`12k`・`3.4M`・`1.2B`。小数は 1 桁までで、`.0` は書かない。10 から上は小数を書かず、
/// 1 より小さい数は、小数 3 桁か、0 でない頭の数字から 3 桁の、細かい方まで: `0.25`・`0.0015`）。丸めて次の単位に届く数
/// （999.5 など）は、次の単位で書く（`1k`）。
pub fn human(x: f64) -> String {
    stepped(x, f64::NAN)
}

/// [`human`] と同じ形で、目盛りの刻み `step`（値の幅）を書き分けられる細かさまでは小数を書く（等間隔の軸の目盛り。
/// 10〜14 を 0.5 ごとに置く時の `10.5`・150,000〜150,300 を 50 ごとに置く時の `150.05k`）。刻みが数でない・0 より
/// 大きくない時は [`human`] と同じ。
pub fn stepped(x: f64, step: f64) -> String {
    let a = x.abs();
    let (div, unit) = if a >= 999_950_000.0 {
        (1e9, "B")
    } else if a >= 999_950.0 {
        (1e6, "M")
    } else if a >= 999.5 {
        (1e3, "k")
    } else {
        (1.0, "")
    };
    // 単位ごとの、ふだんの小数の桁の数。
    let usual = if !unit.is_empty() {
        1
    } else if a >= 10.0 {
        0
    } else if a >= 1.0 {
        1
    } else if a > 0.0 {
        // 1 より小さい数の頭の数字の桁（0.0015 なら -3）から、3 桁目までの小数の桁の数（3 から 14 の内）。
        (2 - a.log10().floor().clamp(-12.0, -1.0) as i32) as usize
    } else {
        // 0 と、数でない値。
        3
    };
    // 刻みを書き分ける小数の桁の数（刻みは 1・2・5 か 10 の冪なので、頭の数字の桁で足りる。0 から 14 の内）。
    let need = if step.is_finite() && step > 0.0 {
        (-(step / div).log10().floor()).clamp(0.0, 14.0) as usize
    } else {
        0
    };
    let text = format!("{}{unit}", trimmed(a / div, usual.max(need)));
    if x < 0.0 && text != "0" {
        format!("-{text}")
    } else {
        text
    }
}

/// 整数を、3 桁ごとに `,` を入れた字にする。
pub fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        text.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(c);
    }
    text
}

/// 0 から 1 に収める（数でない値は 0）。
fn unit(t: f32) -> f32 {
    if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) }
}

/// 連なる色（0 が低い方、1 が高い方。外は端に寄せる）。
pub fn ramp(t: f32) -> Rgb {
    let t = unit(t) * (RAMP.len() - 1) as f32;
    // 節の番号（終わりの節の 1 つ前まで）。`t` は 0 から 4 の内なので、切り捨てて番号にしてよい。
    let k = (t.floor() as usize).min(RAMP.len() - 2);
    let f = t - k as f32;
    let (a, b) = (RAMP[k], RAMP[k + 1]);
    // 節の間をつないだ値は 0 から 255 の内。
    [0, 1, 2].map(|c| (a[c] + (b[c] - a[c]) * f).round() as u8)
}

/// 点の半径（0 が [`RADIUS_MIN`]、1 が [`RADIUS_MAX`]。外は端に寄せる）。小さい値の差を潰さないよう、緩い曲線で上げる。
pub fn radius(t: f32) -> f32 {
    RADIUS_MIN + (RADIUS_MAX - RADIUS_MIN) * unit(t).powf(1.6)
}

/// カテゴリの列 1 本の並び。
#[derive(Clone, Debug, Default)]
struct Order {
    /// 並びの順の名。
    names: Vec<String>,
    /// 並びの順の名を小文字にした物（絞りが引く）。[`NO_NAME`] は無い（絞りの字に合わない）。
    lower: Vec<Option<String>>,
    /// 名の表の番号 → 並びの番号。
    rank: Vec<u32>,
}

impl Order {
    /// 名の表と、点ごとの（表の番号, 主の量の整数）から、並びを決める（合計が大きい順。同じなら名の順）。
    fn new(table: &[String], points: impl Iterator<Item = (u32, i64)>) -> Self {
        let mut totals = vec![0i64; table.len()];
        for (n, amount) in points {
            if let Some(total) = totals.get_mut(n as usize) {
                *total = total.saturating_add(amount);
            }
        }
        let mut order: Vec<usize> = (0..table.len()).collect();
        order.sort_by(|a, b| {
            totals[*b]
                .cmp(&totals[*a])
                .then_with(|| table[*a].cmp(&table[*b]))
        });
        let mut rank = vec![0u32; table.len()];
        for (position, n) in order.iter().enumerate() {
            rank[*n] = u32::try_from(position).unwrap_or(u32::MAX);
        }
        let names: Vec<String> = order.iter().map(|n| table[*n].clone()).collect();
        Self {
            lower: names
                .iter()
                .map(|name| (name != NO_NAME).then(|| name.to_lowercase()))
                .collect(),
            names,
            rank,
        }
    }

    /// 表の番号の、並びの番号（表に無い番号は、並びの後ろ）。
    fn of(&self, n: u32) -> u32 {
        self.rank
            .get(n as usize)
            .copied()
            .unwrap_or(u32::try_from(self.names.len()).unwrap_or(u32::MAX))
    }
}

/// 絞りの字に合う名（[`View::matcher`] で作る）。絞りが見る列（隠していない名の列）ごとに、並びの番号の名が合うか。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Matcher {
    /// （列の番号, 並びの番号ごとに合うか）。無ければ、空の字（みな合う）。
    hits: Option<Vec<(usize, Vec<bool>)>>,
}

impl Matcher {
    /// 空の字（みな合う）か。
    pub fn is_all(&self) -> bool {
        self.hits.is_none()
    }

    /// `view` の点 `i` が合うか（無い点は合わない）。名を引き直さず、点の名の番号で見る。
    pub fn hit(&self, view: &View, i: usize) -> bool {
        if i >= view.len() {
            return false;
        }
        let Some(hits) = &self.hits else {
            return true;
        };
        hits.iter().any(|(column, hits)| {
            view.order(*column).is_some_and(|(order, index)| {
                hits.get(order.of(index[i]) as usize)
                    .copied()
                    .unwrap_or(false)
            })
        })
    }
}

/// UNIX の秒を、UTC の（年, 月, 日, 時, 分）にする。字にできない時刻は無い。
fn clock(seconds: f64) -> Option<(i32, u8, u8, u8, u8)> {
    if !seconds.is_finite() {
        return None;
    }
    // 秒より下は切り捨てる（収まらない値は、次の行が無いと答える）。
    let t = OffsetDateTime::from_unix_timestamp(seconds.floor() as i64).ok()?;
    Some((t.year(), u8::from(t.month()), t.day(), t.hour(), t.minute()))
}

/// 軸の目盛りの数の上限（時刻の欄。越える幅は、図の既定の刻みに任せる）。
pub const MARKS_MAX: usize = 400;

/// log の欄の、目盛りの幅の桁の数（log10 の座標の幅）の上限。越える幅（写しを広げすぎた時）は、目盛りを図に任せる。
pub(crate) const DECADES_MAX: f64 = 40.0;

/// log の欄の、1 桁の 2〜9 倍のどれにも細い線を引く、見えている桁の数の上限（この値ちょうどを含む）。
pub(crate) const DECADES_ALL: f64 = 4.0;

/// log の欄の、1 桁の 2 倍と 5 倍だけに細い線を引く、見えている桁の数の上限（この値ちょうどを含む）。越えれば 10 倍ごとだけ。
pub(crate) const DECADES_TWO_FIVE: f64 = 8.0;

/// 軸の目盛り 1 つ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// 図の上の座標。
    pub value: f64,
    /// この目盛りの刻み（座標の幅。となりの目盛りまでのおよその幅で、大きいほど太い線で、字が残りやすい）。
    pub step: f64,
    /// 字を書くか（偽なら線だけ。log の欄の 3・4・6〜9 倍）。
    pub label: bool,
}

/// 太い線と細い線を合わせる（細い線は、太い線の無い所だけ）。
fn two(
    thick: impl IntoIterator<Item = f64>,
    thick_step: f64,
    thin: impl IntoIterator<Item = f64>,
    thin_step: f64,
) -> Vec<Mark> {
    let mut marks: Vec<Mark> = thick
        .into_iter()
        .map(|value| Mark {
            value,
            step: thick_step,
            label: true,
        })
        .collect();
    let taken: Vec<f64> = marks.iter().map(|m| m.value).collect();
    marks.extend(
        thin.into_iter()
            .filter(|value| !taken.contains(value))
            .map(|value| Mark {
                value,
                step: thin_step,
                label: true,
            }),
    );
    marks
}

/// log10 の座標 `v` が、1 桁の何倍（1〜9）の所か。整数の倍の所でなければ `None`。
fn multiple(v: f64) -> Option<u8> {
    if !v.is_finite() {
        return None;
    }
    // 1 から 10 の手前の値。
    let m = 10f64.powf(v - v.floor());
    let n = m.round();
    if (m - n).abs() > 1e-9 * n {
        return None;
    }
    // 10 ちょうど（丸めの誤りで 9.999…）は、次の桁の 1 倍。1 から 10 の内の整数なので u8 に収まる。
    Some(if n >= 10.0 { 1 } else { n as u8 })
}

/// log の欄の目盛り（log10 の座標 `v`）に字を書くか。1 倍（10 の冪）・2 倍・5 倍の所と、見えている幅 `span`（座標の幅）が
/// 1 桁より狭い時の 1〜9 倍の所。
pub(crate) fn log_label(v: f64, span: f64) -> bool {
    match multiple(v) {
        Some(1 | 2 | 5) => true,
        Some(_) => span < 1.0,
        None => false,
    }
}

/// log の欄（log10 の座標）の目盛り（座標の順）。10 倍ごと（1 倍）と、その間の細い線。細い線は、見えている桁の数（`hi - lo`）が
/// [`DECADES_ALL`] まで（ちょうどを含む）は 2〜9 倍のどれにも、[`DECADES_TWO_FIVE`] までは 2 倍と 5 倍だけ、越えれば無い。
/// 字は [`log_label`]（1・2・5 倍と、1 桁より狭い幅の 1〜9 倍）。刻み（[`Mark::step`]）は、10 倍が 1、2・5 倍が 0.3、
/// ほかの倍は次の倍までの幅（log10((m+1)/m)）。
/// 幅が無い・逆さ・数でない時、[`DECADES_MAX`] を越える時、字の出る目盛りが 2 つに満たない時（2 倍から 2.5 倍ほどの狭い幅）は
/// `None`（図の既定の刻みに任せる）。
pub(crate) fn log_marks(lo: f64, hi: f64) -> Option<Vec<Mark>> {
    if !(lo.is_finite() && hi.is_finite() && lo < hi) {
        return None;
    }
    let span = hi - lo;
    if span > DECADES_MAX {
        return None;
    }
    let subs: &[u8] = if span <= DECADES_ALL {
        &[2, 3, 4, 5, 6, 7, 8, 9]
    } else if span <= DECADES_TWO_FIVE {
        &[2, 5]
    } else {
        &[]
    };
    let mut marks = Vec::new();
    // 幅は DECADES_MAX まで（上で見た）なので、桁の番号は i32 に収まる。
    let (first, last) = (lo.floor() as i32, hi.ceil() as i32);
    for k in first..=last {
        for m in std::iter::once(1u8).chain(subs.iter().copied()) {
            let value = f64::from(k) + f64::from(m).log10();
            if !(lo..=hi).contains(&value) {
                continue;
            }
            let step = match m {
                1 => 1.0,
                2 | 5 => 0.3,
                _ => (f64::from(m + 1) / f64::from(m)).log10(),
            };
            marks.push(Mark {
                value,
                step,
                label: log_label(value, span),
            });
        }
    }
    (marks.iter().filter(|m| m.label).count() >= 2).then_some(marks)
}

/// `lo` から `hi`（UNIX の秒）の内の、暦の月の初め（UTC の 1 日の 0 時）。時刻の型に収まらない幅は無い。
fn months(lo: f64, hi: f64) -> Option<Vec<f64>> {
    let first = OffsetDateTime::from_unix_timestamp(lo.ceil() as i64).ok()?;
    let last = OffsetDateTime::from_unix_timestamp(hi.floor() as i64).ok()?;
    let (mut year, mut month) = (first.year(), first.month());
    let mut out = Vec::new();
    loop {
        let start = time::Date::from_calendar_date(year, month, 1)
            .ok()?
            .midnight()
            .assume_utc();
        if start > last {
            return Some(out);
        }
        if start >= first {
            out.push(start.unix_timestamp() as f64);
        }
        if month == time::Month::December {
            year += 1;
        }
        month = month.next();
    }
}

/// 列の引き方: frame の列の並びの番号か、列の id（名）。
pub trait ColumnRef: Copy {
    /// `view` の中の列の番号。無い列は無い。
    fn column(self, view: &View) -> Option<usize>;
}

impl ColumnRef for usize {
    fn column(self, view: &View) -> Option<usize> {
        (self < view.fields.len()).then_some(self)
    }
}

impl ColumnRef for &str {
    fn column(self, view: &View) -> Option<usize> {
        view.index(self)
    }
}

/// 軸の引き方: 軸（[`Axis`]）か、列（[`ColumnRef`]。列の既定の刻み方 [`View::spacing`]）か、列と刻み方の組。
pub trait AxisRef: Copy {
    /// `view` の中の軸。無い列の軸は無い。
    fn axis(self, view: &View) -> Option<Axis>;
}

impl AxisRef for Axis {
    fn axis(self, view: &View) -> Option<Axis> {
        self.column.column(view).map(|_| self)
    }
}

impl AxisRef for usize {
    fn axis(self, view: &View) -> Option<Axis> {
        let column = self.column(view)?;
        Some(Axis::new(column, view.spacing(column)))
    }
}

impl AxisRef for &str {
    fn axis(self, view: &View) -> Option<Axis> {
        view.index(self)?.axis(view)
    }
}

impl<C: ColumnRef> AxisRef for (C, Spacing) {
    fn axis(self, view: &View) -> Option<Axis> {
        Some(Axis::new(self.0.column(view)?, self.1))
    }
}

/// 点のまとめの鍵（[`View::key`]）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    /// 時刻の列の枠の番号（`bucket` の無い・`key` の列の無い frame では点の時刻。どちらも無ければ無い）。
    pub slot: Option<i64>,
    /// `key` の印の列（frame の並び。隠した列も含む）の、点の値そのものの字（見せる字ではない）。
    pub names: Vec<String>,
}

/// frame 1 つぶんの、図への写し。
///
/// 列は、番号か id で引く（[`ColumnRef`]・[`AxisRef`]）。frame に無い列は、どの写しも無い列の値（座標 0・幅 0 から 1・
/// 空の字・低い方の端の色・下の限りの半径）を返す。
#[derive(Clone, Debug, Default)]
pub struct View {
    /// 列の記述（frame の列と同じ並び）。
    fields: Vec<Field>,
    /// 束ねた点の表（列は [`View::fields`] と同じ並び）。
    merged: Merged,
    /// 主の量の列（手がかりの `primary`。数の列だけ）。無ければ、点の数を主の量にする。
    primary: Option<usize>,
    /// 列ごとの、カテゴリの並び（名の列だけ）。
    orders: Vec<Option<Order>>,
    /// 列ごと・刻み方ごとの座標の幅（[`Spacing::ALL`] と同じ並び）。作る時に 1 度だけ量る（点ごとの色と大きさが、何度も引く）。
    ranges: Vec<[(f64, f64); Spacing::ALL.len()]>,
}

impl View {
    /// 結んだ表（[`crate::join::Join`]）から作る。[`View::from_frame`] と同じだが、時刻の無い点も捨てない（点 i は、
    /// 結んだ表の行 i。点の数・素の行の口・結べなかった物の数と食い違わない）。
    pub fn from_join(join: &crate::join::Join) -> Self {
        Self::with(&join.frame, points::merge_timeless(&join.frame))
    }

    /// frame から作る（行を列の印のとおりに束ね（[`points::merge`]）、カテゴリの並びを決め、列ごとの幅を量る）。
    pub fn from_frame(frame: &Frame) -> Self {
        Self::with(frame, points::merge(frame))
    }

    /// 束ねた点から作る。
    fn with(frame: &Frame, merged: Merged) -> Self {
        let primary = frame
            .hints
            .primary
            .filter(|c| matches!(merged.columns.get(*c), Some(MergedColumn::Number(_))));
        let mut view = Self {
            fields: frame.fields.clone(),
            merged,
            primary,
            orders: Vec::new(),
            ranges: Vec::new(),
        };
        view.orders = view
            .merged
            .columns
            .iter()
            .map(|column| match column {
                MergedColumn::Category { names, index } => Some(Order::new(
                    names,
                    index.iter().enumerate().map(|(i, n)| (*n, view.amount(i))),
                )),
                _ => None,
            })
            .collect();
        view.ranges = (0..view.fields.len())
            .map(|c| Spacing::ALL.map(|spacing| view.measure(c, spacing)))
            .collect();
        view
    }

    /// 点の数。
    pub fn len(&self) -> usize {
        self.merged.len()
    }

    pub fn is_empty(&self) -> bool {
        self.merged.is_empty()
    }

    /// 点 `i` の時刻（UNIX の時刻のミリ秒。束ねた行のうち遅い方）。無い点と、時刻の列の無い frame では無い。
    pub fn t_ms(&self, i: usize) -> Option<i64> {
        self.merged.t_ms.get(i).copied().flatten()
    }

    /// 点 `i` の鍵（点のまとめの鍵: 時刻の列の枠と、`key` の印の列（隠した列も含む）の値そのもの）。読み直しで点の並びが
    /// ずれても、同じ鍵の点は同じ点（選んだ点の引き直し・空間の散らしが使う）。無い点は無い。
    ///
    /// 枠は、時刻の列の `bucket` の枠の番号（UTC の 1970-01-01 から数える）。`bucket` も `key` の列も無い frame（行ごとに
    /// 1 点）は、点の時刻を枠の代わりにする。`key` の列が在って `bucket` の無い frame は、時刻で束ねないので、枠を持たない。
    pub fn key(&self, i: usize) -> Option<Key> {
        if i >= self.len() {
            return None;
        }
        let keys: Vec<usize> = (0..self.fields.len())
            .filter(|c| self.fields[*c].key)
            .collect();
        let slot = match self.bucket_ms().filter(|ms| *ms > 0) {
            Some(ms) => self.t_ms(i).map(|t| t.div_euclid(ms)),
            None if keys.is_empty() => self.t_ms(i),
            None => None,
        };
        Some(Key {
            slot,
            names: keys.into_iter().map(|c| self.raw(c, i)).collect(),
        })
    }

    /// 鍵の列 `column` の、点 `i` の値そのものの字（[`View::key`] の名）。見せる字（[`View::text`]）は数を丸め・時刻を分で
    /// 切るので使わない。束ね（`points::merge`）と同じく、名は名の字、数は bit（-0 は 0）、時刻はミリ秒で見分ける。
    fn raw(&self, column: usize, i: usize) -> String {
        match self.merged.columns.get(column) {
            Some(MergedColumn::Category { names, index }) => {
                names.get(index[i] as usize).cloned().unwrap_or_default()
            }
            Some(MergedColumn::Number(values)) => {
                values[i].map_or_else(String::new, |n| format!("n{}", (n + 0.0).to_bits()))
            }
            Some(MergedColumn::Time(values)) => {
                values[i].map_or_else(String::new, |t| format!("t{t}"))
            }
            None => String::new(),
        }
    }

    /// 時刻の列の、束ねる枠の長さ（ミリ秒）。時刻の列か枠が無ければ無い。
    pub fn bucket_ms(&self) -> Option<i64> {
        self.fields
            .iter()
            .find(|field| field.role == Role::Time)
            .and_then(|field| field.bucket_ms)
    }

    /// 列の記述（frame の列と同じ並び）。
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// 列の記述。無い列は無い。
    pub fn field(&self, column: impl ColumnRef) -> Option<&Field> {
        self.fields.get(column.column(self)?)
    }

    /// 名 `name` の列の番号。
    pub fn index(&self, name: &str) -> Option<usize> {
        self.merged.index(name)
    }

    /// 画面の欄の選び（軸・色・大きさ）と表に出す列: 隠していない列（`hidden` でない）の番号を、frame の並びで。
    pub fn choices(&self) -> Vec<usize> {
        (0..self.fields.len())
            .filter(|c| !self.fields[*c].hidden)
            .collect()
    }

    /// 列の種類（列の値の形から: 時刻の列は時刻・字の列はカテゴリ・数の列は数）。無い列は無い。
    pub fn kind(&self, column: impl ColumnRef) -> Option<Kind> {
        Some(match self.merged.columns.get(column.column(self)?)? {
            MergedColumn::Time(_) => Kind::Time,
            MergedColumn::Category { .. } => Kind::Category,
            MergedColumn::Number(_) => Kind::Number,
        })
    }

    /// 数の列の単位（列の `unit` か `currency`）。数でない列・どちらも無い列は無い。
    pub fn unit(&self, column: impl ColumnRef) -> Option<Unit<'_>> {
        let column = column.column(self)?;
        if self.kind(column) != Some(Kind::Number) {
            return None;
        }
        let field = &self.fields[column];
        match (&field.unit, &field.currency) {
            (Some(unit), _) => Some(Unit::Ucum(unit)),
            (None, Some(currency)) => Some(Unit::Currency(currency)),
            (None, None) => None,
        }
    }

    /// 列の既定の刻み方（数の列で `log` なら log、ほかは等間隔）。
    pub fn spacing(&self, column: impl ColumnRef) -> Spacing {
        match column.column(self) {
            Some(c) if self.fields[c].log && self.kind(c) == Some(Kind::Number) => Spacing::Log,
            _ => Spacing::Linear,
        }
    }

    /// 軸（[`AxisRef`]。列だけなら、列の既定の刻み方）。無い列は、無い列の番号（列の数）の等間隔の軸。
    pub fn axis(&self, axis: impl AxisRef) -> Axis {
        axis.axis(self)
            .unwrap_or(Axis::new(self.fields.len(), Spacing::Linear))
    }

    /// 軸の座標が値の log10 か（数の列で、刻み方が log の時だけ。時刻とカテゴリは、刻み方に依らず、いつも偽）。
    pub fn log(&self, axis: impl AxisRef) -> bool {
        axis.axis(self)
            .is_some_and(|a| self.is_log(a.column, a.spacing))
    }

    /// 主の量の列（手がかりの `primary`。数の列だけ）。無ければ、時の帯の棒とカテゴリの並びは点の数で量る。
    pub fn primary(&self) -> Option<usize> {
        self.primary
    }

    /// 点 `i` の、主の量の整数（[`AMOUNT_SCALE`] 倍に丸めた物。値の無い点は 0）。主の量の列が無ければ、1 点を 1 とする。
    fn amount(&self, i: usize) -> i64 {
        match self.primary {
            // 図と棒の高さにするので、収まらない値は端に寄せてよい（`as` は寄せる）。
            Some(c) => (self.number(c, i).unwrap_or(0.0) * AMOUNT_SCALE).round() as i64,
            None => AMOUNT_SCALE as i64,
        }
    }

    /// 期間を棒に分け、棒ごとに点の主の量を足す（[`timeline::bars`]。棒の値は主の量の 100 万分の 1。金額なら µ$）。
    /// 時刻の無い点は数えない。
    pub fn bars(&self, span: Span) -> Bars {
        let points: Vec<timeline::Point> = (0..self.len())
            .filter_map(|i| {
                Some(timeline::Point {
                    t_ms: self.t_ms(i)?,
                    cost_micro_usd: self.amount(i),
                })
            })
            .collect();
        timeline::bars(span, &points)
    }

    /// 点 `i` の、数の列の素の値（束ねた値。金額は通貨の単位）。数でない列・無い点・値の無い点（比の分母が 0 の点）は無い。
    pub fn number(&self, column: impl ColumnRef, i: usize) -> Option<f64> {
        match self.merged.columns.get(column.column(self)?)? {
            MergedColumn::Number(values) => values.get(i).copied().flatten(),
            _ => None,
        }
    }

    /// 点 `i` の、時刻の列の値（UNIX の時刻のミリ秒）。時刻でない列・無い点・値の無い点は無い。
    pub fn time(&self, column: impl ColumnRef, i: usize) -> Option<i64> {
        match self.merged.columns.get(column.column(self)?)? {
            MergedColumn::Time(values) => values.get(i).copied().flatten(),
            _ => None,
        }
    }

    /// カテゴリの列の並びと、点ごとの名の表の番号。名の列でなければ無い。
    fn order(&self, column: usize) -> Option<(&Order, &[u32])> {
        let order = self.orders.get(column)?.as_ref()?;
        match self.merged.columns.get(column)? {
            MergedColumn::Category { index, .. } => Some((order, index)),
            _ => None,
        }
    }

    /// 時刻の列か。
    fn is_time(&self, column: usize) -> bool {
        matches!(self.merged.columns.get(column), Some(MergedColumn::Time(_)))
    }

    /// 座標が値の log10 か（数の列で、刻み方が log の時だけ）。
    fn is_log(&self, column: usize, spacing: Spacing) -> bool {
        spacing == Spacing::Log
            && matches!(
                self.merged.columns.get(column),
                Some(MergedColumn::Number(_))
            )
    }

    /// 通貨の印（`USD` は `$`、ほかの通貨は字の頭に通貨の名と空白）。通貨の列でなければ無い。
    fn symbol(&self, column: usize) -> Option<String> {
        symbol(self.fields.get(column)?)
    }

    /// 列の、log の軸の下の端（列の `floor`。無ければ 1。無い列も 1）。
    pub fn floor(&self, column: impl ColumnRef) -> f64 {
        self.field(column).map_or(COUNT_FLOOR, |field| field.floor)
    }

    /// カテゴリの列の名（図の上の並び: 主の量の合計が大きい順。同じなら名の順）。カテゴリでない列・無い列は空。
    pub fn categories(&self, column: impl ColumnRef) -> &[String] {
        column
            .column(self)
            .and_then(|c| self.order(c))
            .map_or(&[], |(order, _)| &order.names)
    }

    /// 点 `i` の、軸の図の上の座標。時刻は UNIX の秒、カテゴリは並びの番号、刻み方が log の数は log10
    /// （列の下の端（[`View::floor`]）より小さい値と、値の無い点は、その端に寄せる）、等間隔の数はそのまま（0 も寄せない。
    /// 値の無い点は 0）。無い点・無い列は 0。
    pub fn value(&self, axis: impl AxisRef, i: usize) -> f64 {
        axis.axis(self)
            .map_or(0.0, |a| self.value_at(a.column, a.spacing, i))
    }

    /// [`View::value`] の、列と刻み方の決まった時。
    fn value_at(&self, column: usize, spacing: Spacing, i: usize) -> f64 {
        if i >= self.len() {
            return 0.0;
        }
        if let Some((order, index)) = self.order(column) {
            return f64::from(order.of(index[i]));
        }
        match self.merged.columns.get(column) {
            Some(MergedColumn::Time(values)) => values[i].map_or(0.0, |t| t as f64 / 1000.0),
            Some(MergedColumn::Number(values)) if spacing == Spacing::Log => {
                let floor = self.floor(column);
                values[i].unwrap_or(floor).max(floor).log10()
            }
            Some(MergedColumn::Number(values)) => values[i].unwrap_or(0.0),
            _ => 0.0,
        }
    }

    /// 軸の座標の幅（下と上）。カテゴリは `-0.5` から `数 - 0.5`（1 つも無ければ、1 つぶんの幅）。ほかは点の座標の
    /// 小さい方と大きい方で、幅が無ければ（点が 1 つ・どれも同じ値）上下に 0.5 ずつ広げる。点が無ければ・無い列は 0 から 1。
    /// 等間隔の数も、0 からでなく、点のいちばん小さい値から（原点は、刻み方に依らず幅の下の端）。
    pub fn range(&self, axis: impl AxisRef) -> (f64, f64) {
        // `Spacing::ALL` は、書いた順（番号の順）に並ぶ。
        axis.axis(self)
            .and_then(|a| Some(self.ranges.get(a.column)?[a.spacing as usize]))
            .unwrap_or((0.0, 1.0))
    }

    /// 列の座標の幅を量る（どの点も見る）。
    fn measure(&self, column: usize, spacing: Spacing) -> (f64, f64) {
        if let Some((order, _)) = self.order(column) {
            return (-0.5, order.names.len().max(1) as f64 - 0.5);
        }
        if self.is_empty() {
            return (0.0, 1.0);
        }
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for i in 0..self.len() {
            let v = self.value_at(column, spacing, i);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        if lo < hi {
            (lo, hi)
        } else {
            (lo - 0.5, hi + 0.5)
        }
    }

    /// 点 `i` の、列の既定の刻み方での幅の内の位置（0 が下、1 が上）。
    fn position(&self, column: usize, i: usize) -> f32 {
        let axis = Axis::new(column, self.spacing(column));
        let (lo, hi) = self.range(axis);
        // 0 から 1 の内の値。
        ((self.value_at(column, axis.spacing, i) - lo) / (hi - lo)) as f32
    }

    /// 軸の目盛りの字（[`View::tick_by`]。刻みを見ない）。無い列は空。
    pub fn tick(&self, axis: impl AxisRef, v: f64) -> String {
        self.tick_by(axis, v, f64::NAN)
    }

    /// 軸の目盛りの字（`v` は図の上の座標）。カテゴリは名（番号ちょうどの所だけ）、時刻は `MM-DD HH:MM`（UTC）、
    /// 数は `12k`・`3.4M` の形（刻み方が log なら座標の 10 の冪の値。等間隔なら刻み `step`（座標の幅）を書き分けられる
    /// 細かさまで。[`stepped`]。log の数・時刻・カテゴリは、刻みを見ない）。通貨の列は通貨の印を付ける（`$1.2k`。
    /// 負は `-$0.5`）。無い列は空。
    pub fn tick_by(&self, axis: impl AxisRef, v: f64, step: f64) -> String {
        let Some(Axis { column, spacing }) = axis.axis(self) else {
            return String::new();
        };
        if let Some((order, _)) = self.order(column) {
            let n = v.round();
            if (v - n).abs() > 0.01 || n < 0.0 {
                return String::new();
            }
            // 0 から上の、丸めた番号。
            return order.names.get(n as usize).cloned().unwrap_or_default();
        }
        if self.is_time(column) {
            return clock(v).map_or_else(String::new, |(_, month, day, hour, minute)| {
                format!("{month:02}-{day:02} {hour:02}:{minute:02}")
            });
        }
        let text = if self.is_log(column, spacing) {
            human(10f64.powf(v))
        } else {
            stepped(v, step)
        };
        match (self.symbol(column), text.strip_prefix('-')) {
            (Some(symbol), Some(rest)) => format!("-{symbol}{rest}"),
            (Some(symbol), None) => format!("{symbol}{text}"),
            (None, _) => text,
        }
    }

    /// 軸の目盛りを置く所（`lo`・`hi` は、いま見えている座標の幅）。決まった所に置く列だけが答える。
    /// - カテゴリ: 番号ちょうどの所。
    /// - 時刻: UTC の暦の切りのよい所。見えている幅が 1 時間より狭ければ 10 分ごと、3 時間までは 1 時間ごと、3 日までは 6 時間ごと、
    ///   21 日までは 1 日ごと（0 時）、150 日までは週ごと（月曜の 0 時）、4 年までは月ごと（1 日の 0 時）に太い線。その間に、1 段細かい
    ///   刻みの細い線（10 分ごとの太い線の間は 5 分ごと、1 時間ごとの間は 10 分ごと）。
    ///   5 分より狭い幅・4 年より広い幅・目盛りが [`MARKS_MAX`] を越える幅は `None`（図を引き続けても、目盛りを作りすぎない）。
    /// - 刻み方が log の数: [`log_marks`]（10 倍ごとと、見えている桁の数に依って、その間の 2〜9 倍か 2・5 倍）。
    /// - 等間隔の数と、無い列は `None`（図の既定の刻みに任せる）。
    pub fn marks(&self, axis: impl AxisRef, lo: f64, hi: f64) -> Option<Vec<Mark>> {
        let Axis { column, spacing } = axis.axis(self)?;
        if !(lo.is_finite() && hi.is_finite() && lo < hi) {
            return None;
        }
        if let Some((order, _)) = self.order(column) {
            // 番号は 0 から、名の数の手前まで。
            let last = order.names.len().checked_sub(1)? as f64;
            let (first, last) = (lo.ceil().max(0.0), hi.floor().min(last));
            let mut marks = Vec::new();
            let mut value = first;
            while value <= last {
                marks.push(Mark {
                    value,
                    step: 1.0,
                    label: true,
                });
                value += 1.0;
            }
            return Some(marks);
        }
        if self.is_log(column, spacing) {
            return log_marks(lo, hi);
        }
        if !self.is_time(column) {
            return None;
        }
        const MINUTE: f64 = 60.0;
        const HOUR: f64 = 60.0 * MINUTE;
        const DAY: f64 = 24.0 * HOUR;
        /// 暦の月の初めに置く太い線の、刻みの印（線の太さと字の出やすさを決める値。30 日）。
        const MONTH: f64 = 30.0 * DAY;
        const WEEK: f64 = 7.0 * DAY;
        // UNIX の時刻の 0（1970-01-01）は木曜。月曜は、その 4 日後から 7 日ごと。
        const MONDAY: f64 = 4.0 * DAY;
        let days = (hi - lo) / DAY;
        // 刻み `step` の倍数に `shift` を足した所（1 日までの刻みは UTC の切りに、週は月曜に揃う）。
        let multiples = move |step: f64, shift: f64| {
            let first = ((lo - shift) / step).ceil() as i64;
            let last = ((hi - shift) / step).floor() as i64;
            (first..=last).map(move |n| n as f64 * step + shift)
        };
        let width = hi - lo;
        let marks: Vec<Mark> = if width < 5.0 * MINUTE || days > 4.0 * 366.0 {
            // 5 分より狭い幅は置く所が無く、4 年より広い幅は多すぎる。図の既定の刻みに任せる。
            return None;
        } else if width < HOUR {
            two(
                multiples(10.0 * MINUTE, 0.0),
                10.0 * MINUTE,
                multiples(5.0 * MINUTE, 0.0),
                5.0 * MINUTE,
            )
        } else if width <= 3.0 * HOUR {
            two(
                multiples(HOUR, 0.0),
                HOUR,
                multiples(10.0 * MINUTE, 0.0),
                10.0 * MINUTE,
            )
        } else if days <= 3.0 {
            two(
                multiples(6.0 * HOUR, 0.0),
                6.0 * HOUR,
                multiples(HOUR, 0.0),
                HOUR,
            )
        } else if days <= 21.0 {
            two(
                multiples(DAY, 0.0),
                DAY,
                multiples(6.0 * HOUR, 0.0),
                6.0 * HOUR,
            )
        } else if days <= 150.0 {
            two(multiples(WEEK, MONDAY), WEEK, multiples(DAY, 0.0), DAY)
        } else {
            two(months(lo, hi)?, MONTH, multiples(WEEK, MONDAY), WEEK)
        };
        (marks.len() <= MARKS_MAX).then_some(marks)
    }

    /// 座標 `v` の目盛りに字を書くか（`lo`・`hi` は、いま見えている座標の幅）。[`View::marks`] が目盛りを答える log の軸は
    /// [`log_label`]（[`Mark::label`] と同じ）、ほかの軸と、答えない幅（図の既定の刻みに任せた所）は、いつも書く。
    /// 図の目盛りの字を決める所（[`Mark::label`] を運べない図）が呼ぶ。
    pub fn labelled(&self, axis: impl AxisRef, v: f64, lo: f64, hi: f64) -> bool {
        !self.log(axis) || log_marks(lo, hi).is_none() || log_label(v, hi - lo)
    }

    /// 凡例の両端の字（下と上）。カテゴリは並びの初めと終わりの名、ほかは列の既定の刻み方の幅の両端の目盛りの字。
    /// 無い列は空。
    pub fn ends(&self, column: impl ColumnRef) -> (String, String) {
        let Some(column) = column.column(self) else {
            return (String::new(), String::new());
        };
        if let Some((order, _)) = self.order(column) {
            let name = |n: Option<&String>| n.cloned().unwrap_or_default();
            return (name(order.names.first()), name(order.names.last()));
        }
        let (lo, hi) = self.range(column);
        (self.tick(column, lo), self.tick(column, hi))
    }

    /// 点 `i` の、列の中身の字（点に指を乗せた時と表に出す）。カテゴリは名、時刻は `YYYY-MM-DD HH:MM`（UTC）。
    /// 数は列の `decimals` で書く（数ならいつもその桁。幅なら `min` 桁から始め、0 でない値の大きさが `10^-桁` より小さい間は
    /// 2 桁ずつ増やし、`max` 桁で止める）。`decimals` の無い `integer` の列は 3 桁ごとに `,` を入れた字、`number` の列は
    /// 短い字（[`human`]）。通貨の列は、頭に通貨の印（`$12.34`）。値の無い点は `—`。無い点・無い列は空。
    pub fn text(&self, column: impl ColumnRef, i: usize) -> String {
        let Some(column) = column.column(self) else {
            return String::new();
        };
        if i >= self.len() {
            return String::new();
        }
        if let Some((order, index)) = self.order(column) {
            let name = order.names.get(order.of(index[i]) as usize);
            return name.cloned().unwrap_or_default();
        }
        match self.merged.columns.get(column) {
            Some(MergedColumn::Time(values)) => values[i]
                .and_then(|t| clock(t.div_euclid(1000) as f64))
                .map_or_else(String::new, |(year, month, day, hour, minute)| {
                    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
                }),
            Some(MergedColumn::Number(values)) => match (values[i], self.fields.get(column)) {
                (Some(x), Some(field)) => number_text(field, x),
                _ => "—".to_owned(),
            },
            _ => String::new(),
        }
    }

    /// 点 `i` の、列の link（列の `links`）の型に点の値を埋めた物と、その URL（書かれた順。出さない link は除く。
    /// [`crate::frame::Link::fill`]）。置き字の値は [`View::link_value`]。無い列・無い点は空。
    pub fn links(&self, column: impl ColumnRef, i: usize) -> Vec<(&crate::frame::Link, String)> {
        let Some(field) = self.field(column) else {
            return Vec::new();
        };
        if i >= self.len() {
            return Vec::new();
        }
        field
            .links
            .iter()
            .filter_map(|link| Some((link, link.fill(|name| self.link_value(name, i))?)))
            .collect()
    }

    /// 点 `i` の、link の置き字に埋める値の字（束ねた点の値。右の盤に出す値と同じ）。字の列は名（名の無い印 [`NO_NAME`] は
    /// 値の無い行をまとめた名なので、無い値）、整数の列は小数の無い字（[`crate::frame::link_number`]）。ほかの列・無い点は無い。
    fn link_value(&self, column: &str, i: usize) -> Option<String> {
        let c = self.index(column)?;
        if let Some((order, index)) = self.order(c) {
            let name = order.names.get(order.of(*index.get(i)?) as usize)?;
            return (name != NO_NAME).then(|| name.clone());
        }
        match (self.fields.get(c)?.kind, self.merged.columns.get(c)?) {
            (FieldType::Integer, MergedColumn::Number(values)) => {
                crate::frame::link_number(values.get(i).copied().flatten()?)
            }
            _ => None,
        }
    }

    /// 点 `i` が絞りの字 `needle` に合うか（[`View::matcher`] の決まり）。多くの点を見る時は、[`View::matcher`] を 1 度作って使う。
    pub fn matches(&self, i: usize, needle: &str) -> bool {
        i < self.len() && self.matcher(needle).hit(self, i)
    }

    /// 絞りの字 `needle` に合う名を、列ごとに 1 度だけ引いておく。点が合うのは、隠していない名の列（使用量の frame なら
    /// モデル・役割・課題・圧縮の窓・セッション・agent type）の名のどれかが、その字を含む時（大文字と小文字は見ない。前後の空白は見ない）。
    /// 空の字は、みな合う。名の無い印 [`NO_NAME`]（「（無し）」）は、どの字にも合わない（「無し」で引いても、名の無い点を
    /// みな拾わない）。隠した列（`hidden`。セッションの id など）の名には合わない。
    pub fn matcher(&self, needle: &str) -> Matcher {
        let needle = needle.trim().to_lowercase();
        if needle.is_empty() {
            return Matcher::default();
        }
        let hits = self
            .orders
            .iter()
            .enumerate()
            .filter(|(c, _)| !self.fields[*c].hidden)
            .filter_map(|(c, order)| {
                let hits = order
                    .as_ref()?
                    .lower
                    .iter()
                    .map(|name| name.as_deref().is_some_and(|name| name.contains(&needle)))
                    .collect();
                Some((c, hits))
            })
            .collect();
        Matcher { hits: Some(hits) }
    }

    /// 点 `i` の、列での色。カテゴリの列は [`PALETTE`]（並びの順。越えたら初めに戻る）、ほかは [`ramp`]（列の既定の
    /// 刻み方での、幅の内の位置）。無い列は、低い方の端の色。
    pub fn color(&self, column: impl ColumnRef, i: usize) -> Rgb {
        let Some(column) = column.column(self) else {
            return ramp(0.0);
        };
        match self.order(column) {
            Some((order, index)) if i < self.len() => {
                PALETTE[order.of(index[i]) as usize % PALETTE.len()]
            }
            _ => ramp(self.position(column, i)),
        }
    }

    /// 点 `i` の、列での半径（[`radius`]。列の既定の刻み方での、幅の内の位置）。無い列は、下の限り。
    pub fn radius(&self, column: impl ColumnRef, i: usize) -> f32 {
        column
            .column(self)
            .map_or(RADIUS_MIN, |c| radius(self.position(c, i)))
    }
}

/// frame の素の行 `row` の列 `column` の値の字（結んだ点の素の行を右の盤に出す。点の字 [`View::text`] と同じ書き方:
/// 時刻は `YYYY-MM-DD HH:MM`（UTC）、数は列の桁と通貨の印、値の無い数は「—」、値の無い名と時刻は空）。無い列・行は空。
pub fn cell(frame: &Frame, column: usize, row: usize) -> String {
    let (Some(field), Some(values)) = (frame.fields.get(column), frame.columns.get(column)) else {
        return String::new();
    };
    if row >= values.len() {
        return String::new();
    }
    match values {
        Column::Time(values) => values[row]
            .and_then(|t| clock(t.div_euclid(1000) as f64))
            .map_or_else(String::new, |(year, month, day, hour, minute)| {
                format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
            }),
        Column::Text(values) => values[row].clone().unwrap_or_default(),
        Column::Number(values) => {
            values[row].map_or_else(|| "—".to_owned(), |x| number_text(field, x))
        }
    }
}

/// 数の列 `field` の値 `x` の字（列の桁と、通貨の列は頭に通貨の印。[`View::text`] と同じ書き方）。
pub fn number_text(field: &Field, x: f64) -> String {
    let text = written(field, x);
    match symbol(field) {
        Some(symbol) => format!("{symbol}{text}"),
        None => text,
    }
}

/// 通貨の列の印（USD は `$`、ほかは `<通貨> `）。通貨の無い列は無い。
fn symbol(field: &Field) -> Option<String> {
    let currency = field.currency.as_deref()?;
    Some(if currency == "USD" {
        "$".to_owned()
    } else {
        format!("{currency} ")
    })
}

/// 数の列の値 `x` の字（通貨の印は付けない。決まりは [`View::text`]）。
fn written(field: &Field, x: f64) -> String {
    match field.decimals {
        Some(Decimals::Fixed(digits)) => format!("{x:.digits$}", digits = usize::from(digits)),
        Some(Decimals::Range { min, max }) => {
            let mut digits = min;
            // `10^-桁` は 1 ÷ 10^桁（10^桁 は丸めの無い整数で、割り算は正しく丸まる。0.01 などの字の値と同じ）。
            while digits < max && x != 0.0 && x.abs() < 1.0 / 10f64.powi(i32::from(digits)) {
                digits = (digits + 2).min(max);
            }
            format!("{x:.digits$}", digits = usize::from(digits))
        }
        // 整数の列の値は整数（2^53 を超えれば丸まる）。
        None if field.kind == FieldType::Integer => grouped(x.round() as i64),
        None => human(x),
    }
}

/// 試験の道具: 見本の答えを使用量の frame（[`crate::sample::usage_frame`]）にして作る。セッションの id の表が無い答えは、セッションの名を id にする
/// （行を足しても id が替わらない。名の同じ別のセッションを見る試験は、id の表を自分で書く）。
#[cfg(test)]
impl View {
    pub(crate) fn of_answer(answer: &crate::sample::Answer) -> Self {
        let mut answer = answer.clone();
        if answer.session_ids.is_empty() {
            answer.session_ids = answer.sessions.clone();
        }
        Self::from_frame(&crate::sample::usage_frame(&answer, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{Answer, Columns};

    /// 課題の列（link の型を持つ）・整数の名の列・数の列の frame。2 行目の課題は無い値。
    fn linked() -> View {
        let frame = Frame::parse(
            &serde_json::json!({
                "protocol": "hexascope/1",
                "source": {"name": "tracker"},
                "from": "2026-12-01T00:00:00Z",
                "to": "2026-12-08T00:00:00Z",
                "fields": [
                    {"name": "time", "type": "datetime", "role": "time"},
                    {"name": "issue", "type": "string", "role": "dimension", "key": true,
                     "links": [
                        {"url": "https://tracker.example/issues/{issue}?run={run}", "label": {"ja": "課題の記録"}},
                        {"url": "https://tracker.example/runs/{run}", "except": ["9"]}
                     ]},
                    {"name": "run", "type": "integer", "role": "dimension", "key": true},
                    {"name": "cost", "type": "number", "role": "measure"}
                ],
                "values": [
                    ["2026-12-02T00:00:00Z", "2026-12-03T00:00:00Z", "2026-12-04T00:00:00Z"],
                    ["t-1/a", null, "t-3"],
                    [7, 8, 9],
                    [1.5, 2.5, 3.5]
                ]
            })
            .to_string(),
        )
        .unwrap();
        View::from_frame(&frame)
    }

    #[test]
    fn 点の値で列の_link_の型を埋め_値が無い点と出さない値の点には出さない() {
        let view = linked();
        let urls = |i: usize| -> Vec<String> {
            view.links("issue", i).into_iter().map(|(_, u)| u).collect()
        };
        assert_eq!(
            urls(0),
            [
                "https://tracker.example/issues/t-1%2Fa?run=7",
                "https://tracker.example/runs/7"
            ]
        );
        let first = view.links("issue", 0);
        assert_eq!(first[0].0.label.ja.as_deref(), Some("課題の記録"));
        // 課題の無い点（名の列は「（無し）」の名にまとまる）は、課題を置き字にした link を出さない。整数の置き字だけの型は出す。
        assert_eq!(urls(1), ["https://tracker.example/runs/8"]);
        // except の字（整数は小数の無い字で照らす）。
        assert_eq!(urls(2), ["https://tracker.example/issues/t-3?run=9"]);
        // link の無い列・無い点は空。
        assert!(view.links("run", 0).is_empty());
        assert!(view.links("issue", 99).is_empty());
        assert!(view.links("nothing", 0).is_empty());
    }

    #[test]
    fn 素の行の値の字は_点の字と同じ書き方() {
        let frame = serde_json::json!({
            "protocol": "hexascope/1", "source": {"name": "s"},
            "from": "2026-12-01T00:00:00Z", "to": "2026-12-02T00:00:00Z",
            "fields": [
                {"name": "time", "type": "datetime", "role": "time"},
                {"name": "issue", "type": "string", "role": "dimension"},
                {"name": "cost", "type": "number", "role": "measure", "currency": "USD", "decimals": 2},
                {"name": "points", "type": "integer", "role": "measure"},
                {"name": "minutes", "type": "number", "role": "measure", "currency": "EUR"}
            ],
            "values": [
                ["2026-12-01T10:05:30Z", null],
                ["A-1", null],
                [1.5, null],
                [12000, null],
                [0.0015, 3.0]
            ]
        });
        let frame = crate::Frame::parse(&frame.to_string()).unwrap();
        let row: Vec<String> = (0..5).map(|c| cell(&frame, c, 0)).collect();
        assert_eq!(
            row,
            ["2026-12-01 10:05", "A-1", "$1.50", "12,000", "EUR 0.0015"]
        );
        let row: Vec<String> = (0..5).map(|c| cell(&frame, c, 1)).collect();
        assert_eq!(row, ["", "", "—", "—", "EUR 3"]);
        // 無い列・無い行は空。
        assert_eq!(cell(&frame, 5, 0), "");
        assert_eq!(cell(&frame, 0, 2), "");
    }

    #[test]
    fn 鍵は見せる字でなく値そのもので作り_数や時刻の鍵の列でも束ねた別の点は別の鍵() {
        // 数の鍵の列の 1.2 と 1.4 は、桁 0 の見せる字ではどちらも 1。時刻の鍵の列の 2 つは、同じ分の中で秒が違う（review-27）。
        let frame = serde_json::json!({
            "protocol": "hexascope/1", "source": {"name": "s"},
            "from": "2026-12-01T00:00:00Z", "to": "2026-12-02T00:00:00Z",
            "fields": [
                {"name": "pid", "type": "number", "role": "dimension", "key": true, "decimals": 0},
                {"name": "seen", "type": "datetime", "role": "dimension", "key": true},
                {"name": "load", "type": "number", "role": "measure"}
            ],
            "values": [
                [1.2, 1.4, 1.2],
                ["2026-12-01T10:00:01Z", "2026-12-01T10:00:01Z", "2026-12-01T10:00:02Z"],
                [1.0, 2.0, 3.0]
            ]
        });
        let view = View::from_frame(&crate::Frame::parse(&frame.to_string()).unwrap());
        assert_eq!(view.len(), 3, "points.rs は 3 点に分ける");
        assert_eq!(view.text("pid", 0), view.text("pid", 1), "見せる字は同じ");
        assert_eq!(view.text("seen", 0), view.text("seen", 2), "見せる字は同じ");
        let keys: Vec<_> = (0..3).map(|i| view.key(i).unwrap()).collect();
        assert_ne!(keys[0], keys[1], "数の鍵の列");
        assert_ne!(keys[0], keys[2], "時刻の鍵の列");
    }

    /// まとめた点の、決まった欄の形（名は答えの名の表への番号、額は µ$）。写しの点を、これにして比べる（[`merge`]）。
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct Point {
        t_ms: i64,
        session: u32,
        model: u32,
        role: u32,
        key: u32,
        agent: u32,
        cost_micro_usd: i64,
        input_tokens: i64,
        output_tokens: i64,
        cache_read_tokens: i64,
        cache_write_tokens: i64,
        cache_read_cost_micro_usd: i64,
        cache_write_cost_micro_usd: i64,
        output_cost_micro_usd: i64,
        input_cost_micro_usd: i64,
        turns: i64,
        peak_total_input_tokens: i64,
    }

    /// 答えを使用量の frame にして束ねた点（[`points_of`] の形）。
    fn merge(a: &Answer) -> Vec<Point> {
        points_of(&View::of_answer(a), a)
    }

    /// 試験の行 1 つ（名は字で書く。表への番号は [`answer`] が振る）。
    #[derive(Clone, Copy)]
    struct R {
        t: &'static str,
        session: &'static str,
        model: &'static str,
        role: &'static str,
        key: &'static str,
        agent: &'static str,
        cost: i64,
        input: i64,
        output: i64,
        cache_read: i64,
        cache_write: i64,
        /// 金額の内訳（cache 読み・cache 書き・出力・入力。µ$）。
        parts: [i64; 4],
        turns: i64,
        context: i64,
    }

    /// 既定の行（1 リクエスト・どの数も 0）。
    const BASE: R = R {
        t: "2026-11-22T10:05:00Z",
        session: "se.1",
        model: "m1",
        role: "se",
        key: "t-1",
        agent: "main",
        cost: 0,
        input: 0,
        output: 0,
        cache_read: 0,
        cache_write: 0,
        parts: [0; 4],
        turns: 1,
        context: 0,
    };

    fn number(table: &mut Vec<String>, name: &str) -> u32 {
        let at = table.iter().position(|n| n == name).unwrap_or_else(|| {
            table.push(name.to_owned());
            table.len() - 1
        });
        u32::try_from(at).unwrap()
    }

    /// 行から、答えを組む（名の表は、行に初めて出た順）。
    fn answer(rows: &[R]) -> Answer {
        let mut a = Answer::default();
        for r in rows {
            a.rows.t.push(r.t.to_owned());
            a.rows.session.push(number(&mut a.sessions, r.session));
            a.rows.model.push(number(&mut a.models, r.model));
            a.rows.role.push(number(&mut a.roles, r.role));
            a.rows.key.push(number(&mut a.keys, r.key));
            a.rows.agent.push(number(&mut a.agents, r.agent));
            a.rows.cost_micro_usd.push(r.cost);
            a.rows.input_tokens.push(r.input);
            a.rows.output_tokens.push(r.output);
            a.rows.cache_read_tokens.push(r.cache_read);
            a.rows.cache_write_tokens.push(r.cache_write);
            let [read, write, output, input] = r.parts;
            a.rows.cache_read_cost_micro_usd.push(read);
            a.rows.cache_write_cost_micro_usd.push(write);
            a.rows.output_cost_micro_usd.push(output);
            a.rows.input_cost_micro_usd.push(input);
            a.rows.api_request_count.push(r.turns);
            a.rows.peak_total_input_tokens.push(r.context);
        }
        a
    }

    /// RFC 3339 の字の、UNIX の時刻（ミリ秒）。
    fn ms(t: &str) -> i64 {
        let t =
            time::OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339).unwrap();
        i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap()
    }

    /// 写しの点を、[`Point`] の形（名は答えの名の表の番号、額は µ$）にする（名は表に 1 度ずつ）。
    fn points_of(view: &View, a: &Answer) -> Vec<Point> {
        let name = |table: &[String], dim: &str, i: usize| {
            u32::try_from(table.iter().position(|n| *n == view.text(dim, i)).unwrap()).unwrap()
        };
        let micro = |dim: &str, i: usize| (view.number(dim, i).unwrap() * 1e6).round() as i64;
        let count = |dim: &str, i: usize| view.number(dim, i).unwrap() as i64;
        (0..view.len())
            .map(|i| Point {
                t_ms: view.t_ms(i).unwrap(),
                session: name(&a.sessions, "session", i),
                model: name(&a.models, "model", i),
                role: name(&a.roles, "role", i),
                key: name(&a.keys, "key", i),
                agent: name(&a.agents, "agent", i),
                cost_micro_usd: micro("cost", i),
                input_tokens: count("inputTokens", i),
                output_tokens: count("outputTokens", i),
                cache_read_tokens: count("cacheReadTokens", i),
                cache_write_tokens: count("cacheWriteTokens", i),
                cache_read_cost_micro_usd: micro("cacheReadCost", i),
                cache_write_cost_micro_usd: micro("cacheWriteCost", i),
                output_cost_micro_usd: micro("outputCost", i),
                input_cost_micro_usd: micro("inputCost", i),
                turns: count("apiRequestCount", i),
                peak_total_input_tokens: count("peakTotalInputTokens", i),
            })
            .collect()
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} と {b}");
    }

    #[test]
    fn 同じセッション_時の枠_モデル_agent_type_の行をまとめ_数は足し_peak_は大きい方_時刻は遅い方()
    {
        let full = R {
            cost: 100,
            input: 1,
            output: 2,
            cache_read: 3,
            cache_write: 4,
            parts: [40, 30, 20, 10],
            turns: 1,
            context: 500,
            ..BASE
        };
        let a = answer(&[
            // 0: 枠 10:00〜10:10 の初めの行。
            R {
                t: "2026-11-22T10:00:00Z",
                ..full
            },
            // 1: 同じ枠の終わりの 1 ミリ秒前。0 にまとまる（時刻は、こちらが遅い）。役割と課題も、こちらの物。
            R {
                t: "2026-11-22T10:09:59.999Z",
                role: "tpm",
                key: "t-2",
                cost: 20,
                context: 900,
                turns: 2,
                ..full
            },
            // 2: 次の枠の始めちょうど。別の点。
            R {
                t: "2026-11-22T10:10:00Z",
                ..full
            },
            // 3〜5: セッション・モデル・agent type のどれかが違えば、同じ枠でも別の点。
            R {
                t: "2026-11-22T10:05:00Z",
                session: "se.2",
                ..full
            },
            R {
                t: "2026-11-22T10:05:00Z",
                model: "m2",
                ..full
            },
            R {
                t: "2026-11-22T10:05:00Z",
                agent: "Explore",
                ..full
            },
            // 6: 0 と同じ鍵（時刻の帯が違う書き方でも、UTC の同じ枠）。後から来たが、時刻は 1 より早い。
            R {
                t: "2026-11-22T19:03:00+09:00",
                context: 700,
                ..full
            },
        ]);
        let points = merge(&a);
        assert_eq!(points.len(), 5, "{points:#?}");
        // 並びは、鍵が初めて出た順。
        assert_eq!(
            points[0],
            Point {
                t_ms: ms("2026-11-22T10:09:59.999Z"),
                session: 0,
                model: 0,
                // 遅い方の行（1）の役割と課題。
                role: 1,
                key: 1,
                agent: 0,
                cost_micro_usd: 220,
                input_tokens: 3,
                output_tokens: 6,
                cache_read_tokens: 9,
                cache_write_tokens: 12,
                // 金額の内訳も足す（0・1・6 の 3 行）。
                cache_read_cost_micro_usd: 120,
                cache_write_cost_micro_usd: 90,
                output_cost_micro_usd: 60,
                input_cost_micro_usd: 30,
                turns: 4,
                peak_total_input_tokens: 900,
            }
        );
        assert_eq!(points[1].t_ms, ms("2026-11-22T10:10:00Z"));
        assert_eq!(points[1].cost_micro_usd, 100);
        assert_eq!(
            points[1..].iter().map(|p| p.session).collect::<Vec<_>>(),
            [0, 1, 0, 0]
        );
        assert_eq!(
            points[1..].iter().map(|p| p.model).collect::<Vec<_>>(),
            [0, 0, 1, 0]
        );
        assert_eq!(
            points[1..].iter().map(|p| p.agent).collect::<Vec<_>>(),
            [0, 0, 0, 1]
        );
        // 時の枠は 10 分。
        assert_eq!(View::of_answer(&a).bucket_ms(), Some(600_000));
        assert_eq!(View::of_answer(&a).len(), 5);
    }

    #[test]
    fn 時の枠は_utc_の_10_分ごと_日をまたぐ所でも分かれる() {
        let a = answer(&[
            R {
                t: "2026-11-22T23:59:59Z",
                ..BASE
            },
            R {
                t: "2026-11-23T00:00:00Z",
                ..BASE
            },
            R {
                t: "2026-11-23T00:09:00Z",
                ..BASE
            },
        ]);
        let points = merge(&a);
        assert_eq!(
            points.iter().map(|p| p.t_ms).collect::<Vec<_>>(),
            [ms("2026-11-22T23:59:59Z"), ms("2026-11-23T00:09:00Z")]
        );
        assert_eq!(points[1].turns, 2);
    }

    #[test]
    fn 時刻を読めない行と_列の長さが足りない行は捨てる() {
        let mut a = answer(&[
            BASE,
            R {
                t: "きのう",
                session: "se.2",
                ..BASE
            },
            R {
                session: "se.3",
                ..BASE
            },
        ]);
        // 3 行目だけ、数の列が 1 つ足りない。
        a.rows.api_request_count.pop();
        let points = merge(&a);
        assert_eq!(points.len(), 1, "{points:#?}");
        assert_eq!(points[0].session, 0);
        // 行の無い答え。
        assert!(merge(&Answer::default()).is_empty());
        assert!(View::of_answer(&Answer::default()).is_empty());
        assert_eq!(Columns::default().len(), 0);
    }

    /// モデルが 4 つ: 出る順は m-a・m-c・m-b・m-d、金額の合計は m-b = m-c = $5 > m-a = $1 > m-d = $0。
    fn four_models() -> Answer {
        answer(&[
            R {
                t: "2026-11-22T10:05:00Z",
                model: "m-a",
                cost: 1_000_000,
                ..BASE
            },
            R {
                t: "2026-11-22T11:05:00Z",
                model: "m-c",
                cost: 5_000_000,
                ..BASE
            },
            R {
                t: "2026-11-22T12:05:00Z",
                model: "m-b",
                cost: 2_000_000,
                ..BASE
            },
            R {
                t: "2026-11-22T13:05:00Z",
                model: "m-b",
                cost: 3_000_000,
                ..BASE
            },
            R {
                t: "2026-11-22T14:05:00Z",
                model: "m-d",
                ..BASE
            },
        ])
    }

    #[test]
    fn カテゴリの並びは_金額の合計が大きい順_同じ額なら名の順_座標は並びの番号() {
        let view = View::of_answer(&four_models());
        assert_eq!(view.categories("model"), ["m-b", "m-c", "m-a", "m-d"]);
        // 点は行の順（m-a・m-c・m-b・m-b・m-d）。
        let at: Vec<f64> = (0..view.len()).map(|i| view.value("model", i)).collect();
        assert_eq!(at, [2.0, 1.0, 0.0, 0.0, 3.0]);
        assert_eq!(view.range("model"), (-0.5, 3.5));
        // ほかのカテゴリの欄も、同じ決まり（ここでは、どれも 1 つ）。
        assert_eq!(view.categories("role"), ["se"]);
        assert_eq!(view.categories("key"), ["t-1"]);
        assert_eq!(view.categories("session"), ["se.1"]);
        assert_eq!(view.categories("agent"), ["main"]);
        assert_eq!(view.range("role"), (-0.5, 0.5));
        // カテゴリでない欄には、名の並びは無い。
        assert!(view.categories("time").is_empty());
        assert!(view.categories("cost").is_empty());
    }

    #[test]
    fn 座標_時刻は_unix_の秒_log_の欄は_log10_で_0_と負は下の端_peak_はそのまま() {
        let a = answer(&[
            R {
                t: "2026-11-22T10:05:00Z",
                session: "a",
                cost: 2_000_000,
                input: 0,
                output: 1000,
                cache_read: 10,
                cache_write: 100,
                turns: 1,
                context: 61_000,
                ..BASE
            },
            // 金額: 下の端（$0.001）より小さい額・0・負は、どれも下の端。
            R {
                t: "2026-11-22T10:15:00.500Z",
                session: "b",
                cost: 500,
                input: -3,
                turns: 0,
                context: 0,
                ..BASE
            },
            R {
                session: "c",
                cost: 0,
                ..BASE
            },
            R {
                session: "d",
                cost: -5,
                ..BASE
            },
            // 下の端ちょうど。
            R {
                session: "e",
                cost: 1000,
                ..BASE
            },
        ]);
        let view = View::of_answer(&a);
        assert_eq!(view.len(), 5);
        close(
            view.value("time", 0),
            ms("2026-11-22T10:05:00Z") as f64 / 1000.0,
        );
        close(
            view.value("time", 1),
            ms("2026-11-22T10:15:00.500Z") as f64 / 1000.0,
        );
        // $2 → log10(2)。
        close(view.value("cost", 0), 2f64.log10());
        for i in 1..5 {
            close(view.value("cost", i), -3.0);
        }
        assert_eq!(COST_FLOOR, 0.001);
        assert_eq!(COUNT_FLOOR, 1.0);
        // 数（トークン・リクエスト数）: 1 より小さい数（0・負）は、下の端（1 → 0.0）。
        close(view.value("inputTokens", 0), 0.0);
        close(view.value("inputTokens", 1), 0.0);
        close(view.value("outputTokens", 0), 3.0);
        close(view.value("cacheReadTokens", 0), 1.0);
        close(view.value("cacheWriteTokens", 0), 2.0);
        close(view.value("apiRequestCount", 0), 0.0);
        close(view.value("apiRequestCount", 1), 0.0);
        // 最大の total input tokens は log にしない。
        close(view.value("peakTotalInputTokens", 0), 61_000.0);
        close(view.value("peakTotalInputTokens", 1), 0.0);
    }

    #[test]
    fn 幅は_点の座標の小さい方と大きい方_幅が無ければ上下に_0_5_点が無ければ_0_から_1() {
        let a = answer(&[
            R {
                session: "a",
                cost: 1_000_000,
                context: 100,
                ..BASE
            },
            R {
                session: "b",
                cost: 100_000_000,
                context: 300,
                ..BASE
            },
            R {
                session: "c",
                cost: 10_000_000,
                context: 200,
                ..BASE
            },
        ]);
        let view = View::of_answer(&a);
        let (lo, hi) = view.range("cost");
        close(lo, 0.0);
        close(hi, 2.0);
        assert_eq!(view.range("peakTotalInputTokens"), (100.0, 300.0));
        // どの点も同じ値（リクエスト数は、どれも 1 → 0.0）。
        assert_eq!(view.range("apiRequestCount"), (-0.5, 0.5));
        let t = ms(BASE.t) as f64 / 1000.0;
        assert_eq!(view.range("time"), (t - 0.5, t + 0.5));
        let empty = View::of_answer(&Answer::default());
        for dim in ["time", "cost", "peakTotalInputTokens"] {
            assert_eq!(empty.range(dim), (0.0, 1.0), "{dim:?}");
        }
        // カテゴリが 1 つも無い時も、幅を持つ。
        assert_eq!(empty.range("model"), (-0.5, 0.5));
    }

    #[test]
    fn 刻みを書き分けられる細かさまで書く字() {
        for (x, step, text) in [
            // 刻みを知らない時は human と同じ。
            (10.5, f64::NAN, "10"),
            (0.0015, f64::NAN, "0.0015"),
            // 10〜14 を 0.5 ごと・1〜1.3 を 0.05 ごと。
            (10.5, 0.5, "10.5"),
            (12.0, 0.5, "12"),
            (1.05, 0.05, "1.05"),
            (1.25, 0.05, "1.25"),
            // 散布図を $1.00〜$1.10 に寄せた時の 0.01 ごと。
            (1.01, 0.01, "1.01"),
            // 150,000〜150,300 を 50 ごと（k の単位で小数 2 桁）。
            (150_050.0, 50.0, "150.05k"),
            (150_000.0, 50.0, "150k"),
            // 刻みが字の細かさより粗ければ、ふだんの書き方。
            (25_000.0, 5_000.0, "25k"),
            (0.025, 0.005, "0.025"),
            (-0.5, 0.5, "-0.5"),
            (0.0, 0.5, "0"),
        ] {
            assert_eq!(stepped(x, step), text, "{x} / {step}");
        }
        for x in [0.0, 0.25, 1.5, 999.5, 12_340.0, -1200.0] {
            assert_eq!(stepped(x, f64::NAN), human(x), "{x}");
            assert_eq!(stepped(x, 0.0), human(x), "{x}");
        }
    }

    #[test]
    fn 等間隔の金額の字は刻みまで書き_負は符号を先に書く() {
        let view = View::of_answer(&answer(&[BASE]));
        let linear = ("cost", Spacing::Linear);
        assert_eq!(view.tick_by(linear, 10.5, 0.5), "$10.5");
        assert_eq!(view.tick_by(linear, -0.5, 0.5), "-$0.5");
        assert_eq!(view.tick(linear, -1200.0), "-$1.2k");
        // log の数・時刻・カテゴリは、刻みを見ない。
        let log = ("cost", Spacing::Log);
        assert_eq!(view.tick_by(log, 1.0, 0.001), view.tick(log, 1.0));
        assert_eq!(view.tick_by("time", 0.0, 0.001), view.tick("time", 0.0));
    }

    #[test]
    fn 数の短い字() {
        for (x, text) in [
            (0.0, "0"),
            (0.001, "0.001"),
            // 1 より小さい数は、頭の数字から 3 桁まで（小さな幅の等間隔の目盛り 0.0015 が「0.002」にならない）。
            (0.0015, "0.0015"),
            (0.0125, "0.0125"),
            (0.012_345, "0.0123"),
            (0.123_45, "0.123"),
            (0.999_6, "1"),
            (0.25, "0.25"),
            (0.5, "0.5"),
            (1.0, "1"),
            (2.5, "2.5"),
            (12.0, "12"),
            (999.0, "999"),
            (999.5, "1k"),
            (1000.0, "1k"),
            (1200.0, "1.2k"),
            (12_000.0, "12k"),
            (12_340.0, "12.3k"),
            (999_949.0, "999.9k"),
            (999_950.0, "1M"),
            (3_400_000.0, "3.4M"),
            (1_200_000_000.0, "1.2B"),
            (-1200.0, "-1.2k"),
        ] {
            assert_eq!(human(x), text, "{x}");
        }
    }

    #[test]
    fn 目盛りの字_カテゴリは名_時刻は月日と時分_金額は_ドルの短い字_数は短い字() {
        let view = View::of_answer(&four_models());
        // カテゴリ: 番号ちょうどの所だけ名を出す（間と外は空）。
        assert_eq!(view.tick("model", 0.0), "m-b");
        assert_eq!(view.tick("model", 3.0), "m-d");
        for v in [0.5, -1.0, 4.0, -0.5, 3.5] {
            assert_eq!(view.tick("model", v), "", "{v}");
        }
        // 時刻: UTC の MM-DD HH:MM。
        let t = ms("2026-11-22T10:05:59Z") as f64 / 1000.0;
        assert_eq!(view.tick("time", t), "11-22 10:05");
        let t = ms("2027-01-02T00:00:00Z") as f64 / 1000.0;
        assert_eq!(view.tick("time", t), "01-02 00:00");
        // 金額: 座標は log10（USD）。
        assert_eq!(view.tick("cost", 1200f64.log10()), "$1.2k");
        assert_eq!(view.tick("cost", 0.0), "$1");
        assert_eq!(view.tick("cost", 25f64.log10()), "$25");
        assert_eq!(view.tick("cost", -3.0), "$0.001");
        // 数: 座標は log10。
        assert_eq!(view.tick("outputTokens", 12_000f64.log10()), "12k");
        assert_eq!(view.tick("cacheReadTokens", 3.4e6f64.log10()), "3.4M");
        assert_eq!(view.tick("apiRequestCount", 0.0), "1");
        // 最大の total input tokens: 座標はそのまま。
        assert_eq!(view.tick("peakTotalInputTokens", 61_000.0), "61k");
        assert_eq!(view.tick("peakTotalInputTokens", 0.0), "0");
    }

    #[test]
    fn 連なる色と半径は_端で止まる() {
        assert_eq!(ramp(0.0), [40, 60, 160]);
        assert_eq!(ramp(0.5), [80, 220, 150]);
        assert_eq!(ramp(1.0), [255, 110, 70]);
        assert_eq!(ramp(-1.0), ramp(0.0));
        assert_eq!(ramp(2.0), ramp(1.0));
        assert_eq!(ramp(f32::NAN), ramp(0.0));
        assert_eq!(RADIUS_MIN, 2.5);
        assert_eq!(RADIUS_MAX, 15.5);
        assert_eq!(radius(0.0), RADIUS_MIN);
        assert_eq!(radius(1.0), RADIUS_MAX);
        assert_eq!(radius(-1.0), RADIUS_MIN);
        assert_eq!(radius(2.0), RADIUS_MAX);
        assert_eq!(radius(f32::NAN), RADIUS_MIN);
        assert!(radius(0.25) < radius(0.5) && radius(0.5) < radius(0.75));
    }

    #[test]
    fn 点の色_カテゴリは色の並びを順に当てて越えたら初めに戻り_数は幅の内の位置の連なる色() {
        // 課題が 8 つ（金額は k-0 がいちばん大きい）。
        let names = ["k-0", "k-1", "k-2", "k-3", "k-4", "k-5", "k-6", "k-7"];
        let rows: Vec<R> = names
            .iter()
            .enumerate()
            .map(|(n, key)| R {
                key,
                session: key,
                cost: 10_i64.pow(8 - u32::try_from(n).unwrap()),
                context: i64::try_from(n).unwrap() * 100,
                ..BASE
            })
            .collect();
        let view = View::of_answer(&answer(&rows));
        assert_eq!(view.categories("key"), names);
        for (i, color) in PALETTE.iter().enumerate() {
            assert_eq!(view.color("key", i), *color, "{i}");
        }
        assert_eq!(view.color("key", 7), PALETTE[0]);
        // 数の欄: いちばん小さい点が低い方の端、いちばん大きい点が高い方の端。
        assert_eq!(view.color("peakTotalInputTokens", 0), ramp(0.0));
        assert_eq!(view.color("peakTotalInputTokens", 7), ramp(1.0));
        // 金額は log の座標の内の位置（$100 から $0.00001 → 下の端 $0.001 まで）。
        assert_eq!(view.color("cost", 0), ramp(1.0));
        assert_eq!(view.color("cost", 7), ramp(0.0));
        // 幅の無い欄（どの点も同じ値）は、真ん中。
        assert_eq!(view.color("apiRequestCount", 3), ramp(0.5));
    }

    #[test]
    fn 点の大きさは_幅の内の位置の半径_下と上の限りの内() {
        let a = answer(&[
            R {
                session: "a",
                output: 10,
                ..BASE
            },
            R {
                session: "b",
                output: 1000,
                ..BASE
            },
            R {
                session: "c",
                output: 100_000,
                ..BASE
            },
        ]);
        let view = View::of_answer(&a);
        assert_eq!(view.radius("outputTokens", 0), RADIUS_MIN);
        // log の座標の真ん中。
        assert_eq!(view.radius("outputTokens", 1), radius(0.5));
        assert_eq!(view.radius("outputTokens", 2), RADIUS_MAX);
        // 幅の無い欄は、真ん中。
        assert_eq!(view.radius("apiRequestCount", 0), radius(0.5));
        for i in 0..3 {
            let r = view.radius("time", i);
            assert!((RADIUS_MIN..=RADIUS_MAX).contains(&r), "{r}");
        }
    }

    #[test]
    fn リクエストあたりの金額は_金額をリクエスト数で割り_log_の下の端は_0_0001_ドル_無ければ字は線()
    {
        let a = answer(&[
            // $2 ÷ 10 リクエスト = $0.2。
            R {
                session: "a.1",
                cost: 2_000_000,
                turns: 10,
                ..BASE
            },
            // $0.0005 ÷ 1 リクエスト（安い model の 1 リクエスト。0.001 ドルより小さい）。
            R {
                session: "b.1",
                cost: 500,
                ..BASE
            },
            // $0.00003 ÷ 1 リクエスト: 下の端（0.0001 ドル）に寄せる。
            R {
                session: "c.1",
                cost: 30,
                ..BASE
            },
            // リクエスト数が 0 の点（castlist の行では起きない）: 値は無く、log の軸では下の端、等間隔の軸では 0。
            R {
                session: "d.1",
                cost: 100,
                turns: 0,
                ..BASE
            },
        ]);
        let view = View::of_answer(&a);
        assert_eq!(PER_RESPONSE_FLOOR, 0.0001);
        assert!(
            view.log("costPerResponse")
                && view.unit("costPerResponse") == Some(Unit::Currency("USD"))
        );
        close(view.value("costPerResponse", 0), 0.2f64.log10());
        close(view.value("costPerResponse", 1), 0.0005f64.log10());
        close(view.value("costPerResponse", 2), -4.0);
        close(view.value("costPerResponse", 3), -4.0);
        let linear = ("costPerResponse", Spacing::Linear);
        close(view.value(linear, 0), 0.2);
        close(view.value(linear, 3), 0.0);
        // 点の字は小数 3 桁（0.001 ドルより小さければ 4 桁）。リクエスト数が 0 なら「—」。
        assert_eq!(view.text("costPerResponse", 0), "$0.200");
        assert_eq!(view.text("costPerResponse", 1), "$0.0005");
        assert_eq!(view.text("costPerResponse", 3), "—");
        // 目盛りの字: 0.001 ドルより下も読める（$0 にならない）。
        assert_eq!(view.tick("costPerResponse", -4.0), "$0.0001");
        assert_eq!(view.tick("costPerResponse", 0.0002f64.log10()), "$0.0002");
        assert_eq!(view.tick("costPerResponse", 0.0005f64.log10()), "$0.0005");
        assert_eq!(view.tick("costPerResponse", -1.0), "$0.1");
        assert_eq!(view.range("costPerResponse"), (-4.0, 0.2f64.log10()));
    }

    #[test]
    fn 金額の内訳の_log_の座標は_百万分の_1_ドルまで寄せずに置く() {
        let view = View::of_answer(&answer(&[
            R {
                parts: [500_000, 1, 0, 2],
                ..BASE
            },
            R {
                t: "2026-11-22T10:15:00Z",
                parts: [0, 0, 0, 0],
                ..BASE
            },
        ]));
        // $0.5 は log10(0.5)。$1 の端（数の欄の下の端）に寄せない。
        close(view.value("cacheReadCost", 0), 0.5f64.log10());
        // 1 µ$ はそのまま、0 は下の端（1 µ$）に寄せる。
        close(view.value("cacheWriteCost", 0), -6.0);
        close(view.value("outputCost", 0), -6.0);
        close(view.value("inputCost", 0), (0.000_002f64).log10());
        close(view.value("inputCost", 1), -6.0);
        // 等間隔の軸は、ドルのまま。
        close(view.value(("cacheReadCost", Spacing::Linear), 0), 0.5);
        assert_eq!(view.floor("cacheReadCost"), MICRO_USD_FLOOR);
        assert_eq!(view.floor("cost"), COST_FLOOR);
        assert_eq!(view.floor("cacheReadTokens"), COUNT_FLOOR);
    }

    #[test]
    fn 点の中身の字と_凡例の両端の字() {
        let a = answer(&[
            R {
                t: "2026-11-22T10:05:59Z",
                session: "se.1",
                model: "m-big",
                role: "software-engineer",
                key: "t-1",
                agent: "Explore",
                cost: 12_340_000,
                input: 1_234_567,
                output: 999,
                cache_read: 0,
                cache_write: 1000,
                parts: [5, 500, 10_000_000, 2_339_495],
                turns: 3,
                context: 61_000,
            },
            R {
                t: "2026-11-23T00:00:00Z",
                session: "tpm.1",
                model: "m-small",
                cost: 1200,
                input: -1234,
                ..BASE
            },
            R {
                session: "x.1",
                cost: 0,
                ..BASE
            },
        ]);
        let view = View::of_answer(&a);
        assert_eq!(view.text("time", 0), "2026-11-22 10:05");
        assert_eq!(view.text("model", 0), "m-big");
        assert_eq!(view.text("role", 0), "software-engineer");
        assert_eq!(view.text("key", 0), "t-1");
        assert_eq!(view.text("session", 0), "se.1");
        assert_eq!(view.text("agent", 0), "Explore");
        assert_eq!(view.text("cost", 0), "$12.34");
        // 1 セントより小さい額は、4 桁まで。0 は $0.00。
        assert_eq!(view.text("cost", 1), "$0.0012");
        assert_eq!(view.text("cost", 2), "$0.00");
        // 金額の内訳: 1 セント以上は 2 桁、0.0001 ドル以上は 4 桁、その下は 6 桁（1 µ$）。0 は $0.00。
        assert_eq!(view.text("cacheReadCost", 0), "$0.000005");
        assert_eq!(view.text("cacheWriteCost", 0), "$0.0005");
        assert_eq!(view.text("outputCost", 0), "$10.00");
        assert_eq!(view.text("inputCost", 0), "$2.34");
        assert_eq!(view.text("inputCost", 1), "$0.00");
        assert_eq!(view.text("inputTokens", 0), "1,234,567");
        assert_eq!(view.text("inputTokens", 1), "-1,234");
        assert_eq!(view.text("outputTokens", 0), "999");
        assert_eq!(view.text("cacheReadTokens", 0), "0");
        assert_eq!(view.text("cacheWriteTokens", 0), "1,000");
        assert_eq!(view.text("apiRequestCount", 0), "3");
        assert_eq!(view.text("peakTotalInputTokens", 0), "61,000");
        // 凡例の両端: カテゴリは並びの初めと終わりの名、ほかは幅の両端の目盛りの字。
        assert_eq!(view.ends("model"), ("m-big".to_owned(), "m1".to_owned()));
        assert_eq!(view.ends("cost"), ("$0.001".to_owned(), "$12".to_owned()));
        assert_eq!(
            view.ends("peakTotalInputTokens"),
            ("0".to_owned(), "61k".to_owned())
        );
        assert_eq!(
            view.ends("time"),
            ("11-22 10:05".to_owned(), "11-23 00:00".to_owned())
        );
    }

    /// 目盛りの座標と刻みを、刻みごとに分けて取る。
    fn marks_of(view: &View, dim: impl AxisRef, lo: f64, hi: f64) -> Vec<(f64, f64)> {
        let marks = view.marks(dim, lo, hi).expect("決まった所に置く欄");
        marks.iter().map(|m| (m.value, m.step)).collect()
    }

    #[test]
    fn カテゴリの軸の目盛りは_番号ちょうどの所だけ() {
        let view = View::of_answer(&answer(&[
            R {
                model: "m1",
                cost: 3,
                ..BASE
            },
            R {
                model: "m2",
                cost: 2,
                t: "2026-11-22T10:15:00Z",
                ..BASE
            },
            R {
                model: "m3",
                cost: 1,
                t: "2026-11-22T10:25:00Z",
                ..BASE
            },
        ]));
        // 見えている幅が番号の外まで在っても、置くのは 0・1・2 だけ（刻みは 1）。
        assert_eq!(
            marks_of(&view, "model", -0.7, 2.6),
            [(0.0, 1.0), (1.0, 1.0), (2.0, 1.0)]
        );
        // 寄せて、番号が 1 つだけ見えている時。
        assert_eq!(marks_of(&view, "model", 0.6, 1.4), [(1.0, 1.0)]);
    }

    #[test]
    fn 時刻の軸の目盛りは_utc_の切りのよい所_幅で刻みを替える() {
        let view = View::of_answer(&answer(&[BASE]));
        let at = |t: &str| ms(t) as f64 / 1000.0;
        let (hour, day) = (3600.0, 86_400.0);
        // 7 日の幅: 太い線は 1 日ごと（UTC の 0 時）、細い線は 6 時間ごと（0 時は太い線だけ）。
        let marks = marks_of(
            &view,
            "time",
            at("2026-11-22T10:00:00Z"),
            at("2026-11-29T10:00:00Z"),
        );
        let thick: Vec<f64> = marks.iter().filter(|m| m.1 == day).map(|m| m.0).collect();
        assert_eq!(thick.len(), 7);
        assert_eq!(thick[0], at("2026-11-23T00:00:00Z"));
        assert_eq!(thick[6], at("2026-11-29T00:00:00Z"));
        let thin: Vec<f64> = marks
            .iter()
            .filter(|m| m.1 == 6.0 * hour)
            .map(|m| m.0)
            .collect();
        assert_eq!(thin[0], at("2026-11-22T12:00:00Z"));
        assert!(
            thin.iter().all(|v| v.rem_euclid(day) != 0.0),
            "0 時は太い線だけ"
        );
        assert_eq!(marks.len(), thick.len() + thin.len());
        assert_eq!(thin.len(), 21);
        // 1 日の幅: 太い線は 6 時間ごと、細い線は 1 時間ごと。
        let marks = marks_of(
            &view,
            "time",
            at("2026-11-22T00:00:00Z"),
            at("2026-11-23T00:00:00Z"),
        );
        assert_eq!(marks.iter().filter(|m| m.1 == 6.0 * hour).count(), 5);
        assert_eq!(marks.iter().filter(|m| m.1 == hour).count(), 20);
        // 1 時間の幅: 太い線は 1 時間ごと、細い線は 10 分ごと（どれも字が付く）。
        let marks = marks_of(
            &view,
            "time",
            at("2026-11-22T10:00:00Z"),
            at("2026-11-22T11:00:00Z"),
        );
        assert_eq!(marks.iter().filter(|m| m.1 == hour).count(), 2);
        assert_eq!(marks.iter().filter(|m| m.1 == 600.0).count(), 5);
        assert_eq!(marks.len(), 7);
        // 30 分の幅: 太い線は 10 分ごと（3 本）、細い線は 5 分ごと。
        let marks = marks_of(
            &view,
            "time",
            at("2026-11-22T10:01:00Z"),
            at("2026-11-22T10:31:00Z"),
        );
        let thick: Vec<f64> = marks.iter().filter(|m| m.1 == 600.0).map(|m| m.0).collect();
        assert_eq!(
            thick,
            [
                at("2026-11-22T10:10:00Z"),
                at("2026-11-22T10:20:00Z"),
                at("2026-11-22T10:30:00Z")
            ]
        );
        assert_eq!(marks.iter().filter(|m| m.1 == 300.0).count(), 3);
        // 10 分ちょうどの幅（時の窓の下限）: 字の付く線が出る。
        let marks = view
            .marks(
                "time",
                at("2026-11-22T10:03:00Z"),
                at("2026-11-22T10:13:00Z"),
            )
            .expect("10 分の幅にも置く");
        assert!(!marks.is_empty() && marks.iter().all(|m| m.label));
        // 31 日の幅: 太い線は週ごと（月曜の 0 時）、細い線は 1 日ごと。
        let marks = marks_of(
            &view,
            "time",
            at("2026-10-28T00:00:00Z"),
            at("2026-11-28T00:00:00Z"),
        );
        let weekday = |v: f64| {
            OffsetDateTime::from_unix_timestamp(v as i64)
                .unwrap()
                .weekday()
        };
        let thick: Vec<f64> = marks
            .iter()
            .filter(|m| m.1 == 7.0 * day)
            .map(|m| m.0)
            .collect();
        assert_eq!(thick.len(), 4, "{thick:?}");
        assert_eq!(thick[0], at("2026-11-02T00:00:00Z"));
        assert!(thick.iter().all(|v| weekday(*v) == time::Weekday::Monday));
        assert!(marks.iter().all(|m| m.1 == 7.0 * day || m.1 == day));
        assert!(
            marks.iter().all(|m| m.0.rem_euclid(day) == 0.0),
            "どれも UTC の 0 時"
        );
        assert_eq!(marks.len(), 32, "1 日ごとに 1 つ（両端を含む）");
        // 1 年の幅: 太い線は暦の月の初め、細い線は週ごと（月曜）。
        let marks = marks_of(
            &view,
            "time",
            at("2025-11-28T00:00:00Z"),
            at("2026-11-28T00:00:00Z"),
        );
        let thick: Vec<f64> = marks
            .iter()
            .filter(|m| m.1 == 30.0 * day)
            .map(|m| m.0)
            .collect();
        assert_eq!(thick.len(), 12, "{thick:?}");
        assert_eq!(thick[0], at("2025-12-01T00:00:00Z"));
        assert_eq!(thick[11], at("2026-11-01T00:00:00Z"));
        assert!(marks.iter().all(|m| m.1 == 30.0 * day || m.1 == 7.0 * day));
        assert!(
            marks
                .iter()
                .filter(|m| m.1 == 7.0 * day)
                .all(|m| weekday(m.0) == time::Weekday::Monday)
        );
        assert!(marks.len() < 80, "目盛りが多すぎない: {}", marks.len());
    }

    #[test]
    fn 時刻の軸の目盛りの数には上限が在り_広すぎる幅と狭すぎる幅は図に任せる() {
        let view = View::of_answer(&answer(&[BASE]));
        let at = |t: &str| ms(t) as f64 / 1000.0;
        // どれだけ引いても（幅を広げても）、目盛りを作りすぎない・終わる。
        for width in [1e9, 1e12, 1e15, 1e20, 1e300] {
            let n = view
                .marks("time", -width, width)
                .map_or(0, |marks| marks.len());
            assert!(n <= MARKS_MAX, "幅 {width:e}: {n}");
        }
        assert_eq!(view.marks("time", -f64::MAX, f64::MAX), None);
        assert_eq!(view.marks("time", 0.0, f64::MAX), None);
        // 4 年の幅までは、月の初めに置く。
        let marks = view
            .marks(
                "time",
                at("2023-01-01T00:00:00Z"),
                at("2026-12-31T00:00:00Z"),
            )
            .expect("4 年までは置く");
        assert!(marks.len() <= MARKS_MAX, "{}", marks.len());
        // 5 分より狭い幅は、置く所が無いので、図に任せる。
        assert_eq!(
            view.marks(
                "time",
                at("2026-11-22T10:01:00Z"),
                at("2026-11-22T10:05:59Z")
            ),
            None
        );
    }

    #[test]
    fn 等間隔の数の欄と_幅の無い時刻は_目盛りを図に任せる() {
        let view = View::of_answer(&answer(&[BASE]));
        // log の欄は答える（下の log_marks の試験）。等間隔の数の欄（最大の total input tokens）は、図の既定の刻みに任せる。
        assert!(view.marks("cost", -3.0, 2.0).is_some());
        assert!(view.marks("apiRequestCount", 0.0, 2.0).is_some());
        assert_eq!(view.marks("peakTotalInputTokens", 0.0, 200_000.0), None);
        // 幅が無い・逆さ・数でない時は、置かない（図に任せる）。
        assert_eq!(view.marks("time", 5.0, 5.0), None);
        assert_eq!(view.marks("time", 9.0, 1.0), None);
        assert_eq!(view.marks("time", f64::NAN, 1.0), None);
        assert_eq!(view.marks("model", f64::NEG_INFINITY, 1.0), None);
    }

    /// 目盛りの（座標・刻み・字を書くか）。
    fn triples(marks: &[Mark]) -> Vec<(f64, f64, bool)> {
        marks.iter().map(|m| (m.value, m.step, m.label)).collect()
    }

    /// 目盛りの所を、1 桁の何倍か（桁の番号, 倍）にする。
    fn multiples(marks: &[Mark]) -> Vec<(i32, u8)> {
        marks
            .iter()
            .map(|m| {
                (
                    m.value.floor() as i32,
                    multiple(m.value).expect("整数の倍の所"),
                )
            })
            .collect()
    }

    #[test]
    fn log_の目盛りは_10_倍ごとと_4_桁までは_2_から_9_倍の細い線_字は_1_2_5_倍() {
        // 1 から 100（2 桁）。
        let marks = log_marks(0.0, 2.0).expect("2 桁は置く");
        let mut want: Vec<(i32, u8)> = Vec::new();
        for k in 0..2 {
            want.extend((1..=9).map(|m| (k, m)));
        }
        want.push((2, 1));
        assert_eq!(multiples(&marks), want);
        for m in &marks {
            let n = multiple(m.value).unwrap();
            assert_eq!(m.label, matches!(n, 1 | 2 | 5), "{m:?}");
            let step = match n {
                1 => 1.0,
                2 | 5 => 0.3,
                _ => (f64::from(n + 1) / f64::from(n)).log10(),
            };
            assert_eq!(m.step, step, "{m:?}");
        }
        // 座標の順。
        assert!(marks.windows(2).all(|w| w[0].value < w[1].value));
        // 1 倍の所は、10 の冪ちょうど。
        assert_eq!(marks[0].value, 0.0);
        assert_eq!(marks.last().map(|m| m.value), Some(2.0));
    }

    #[test]
    fn log_の細い線は_見えている桁の数で減る_境はちょうどを含む() {
        let subs = |lo: f64, hi: f64| -> Vec<u8> {
            let mut s: Vec<u8> = multiples(&log_marks(lo, hi).expect("置く"))
                .into_iter()
                .map(|(_, m)| m)
                .filter(|m| *m != 1)
                .collect();
            s.sort_unstable();
            s.dedup();
            s
        };
        // 4 桁ちょうどまでは 2〜9 倍。
        assert_eq!(subs(0.0, DECADES_ALL), [2, 3, 4, 5, 6, 7, 8, 9]);
        // 4 桁を越えて 8 桁ちょうどまでは、2 倍と 5 倍だけ。
        assert_eq!(subs(0.0, DECADES_ALL + 0.01), [2, 5]);
        assert_eq!(subs(-3.0, -3.0 + DECADES_TWO_FIVE), [2, 5]);
        // 8 桁を越えると 10 倍ごとだけ。
        assert_eq!(subs(0.0, DECADES_TWO_FIVE + 0.01), Vec::<u8>::new());
        assert_eq!(
            log_marks(0.0, DECADES_TWO_FIVE + 0.01).map(|m| m.len()),
            Some(9)
        );
        // 40 桁を越える幅（写しを広げすぎた時）は、図に任せる。
        assert!(log_marks(0.0, DECADES_MAX).is_some());
        assert_eq!(log_marks(0.0, DECADES_MAX + 0.5), None);
    }

    #[test]
    fn log_の幅が_1_桁より狭いと_1_から_9_倍のどれにも字_字が_2_つに満たない幅は図に任せる() {
        // 1 から 8 ほど（0.9 桁）: 1〜8 倍のどれにも字。
        let marks = log_marks(0.0, 0.9).expect("置く");
        assert_eq!(
            multiples(&marks)
                .into_iter()
                .map(|(_, m)| m)
                .collect::<Vec<_>>(),
            [1, 2, 3, 4, 5, 6, 7]
        );
        assert!(marks.iter().all(|m| m.label));
        // 2 倍から 2.5 倍（0.3〜0.4）: 字の出る所が 2 倍の 1 つだけ。2.2 から 2.8: 字の出る所が無い。
        assert_eq!(log_marks(0.30, 0.40), None);
        assert_eq!(log_marks(2.2f64.log10(), 2.8f64.log10()), None);
        // 幅が無い・逆さ・数でない時は、置かない。
        assert_eq!(log_marks(1.0, 1.0), None);
        assert_eq!(log_marks(2.0, 1.0), None);
        assert_eq!(log_marks(f64::NAN, 1.0), None);
        assert_eq!(log_marks(0.0, f64::INFINITY), None);
    }

    #[test]
    fn log_の欄は_view_の_marks_が答え_字を書くかは_labelled_と同じ() {
        let view = View::of_answer(&answer(&[BASE]));
        let (lo, hi) = (-3.0, 2.0);
        let marks = view.marks("cost", lo, hi).expect("log の欄は答える");
        assert_eq!(triples(&marks), triples(&log_marks(lo, hi).unwrap()));
        for m in &marks {
            assert_eq!(view.labelled("cost", m.value, lo, hi), m.label, "{m:?}");
        }
        // 3 倍は、5 桁の幅では線も無いが、字を書かない所。1 桁より狭い幅なら書く。
        assert!(!view.labelled("cost", 3f64.log10(), 0.0, 2.0));
        assert!(view.labelled("cost", 3f64.log10(), 0.0, 0.9));
        // 図に任せる幅（2 倍から 2.5 倍）・等間隔の数・時刻の欄は、いつも書く。
        assert!(view.labelled("cost", 0.35, 0.30, 0.40));
        assert!(view.labelled("peakTotalInputTokens", 12_345.0, 0.0, 200_000.0));
        assert!(view.labelled("time", 1.5, 0.0, 9.0));
    }

    #[test]
    fn 等間隔の刻み方は_値そのものを座標にし_0_も寄せず_幅も字も目盛りも刻み方ごと() {
        let view = View::of_answer(&answer(&[
            R {
                session: "a",
                cost: 20_000_000,
                turns: 0,
                ..BASE
            },
            R {
                session: "b",
                cost: 0,
                turns: 40,
                ..BASE
            },
            R {
                session: "c",
                cost: 500,
                turns: 3,
                ..BASE
            },
        ]));
        let linear = ("cost", Spacing::Linear);
        let log = ("cost", Spacing::Log);
        // 座標: 等間隔は USD そのまま（0 も $0.0005 も寄せない）。log は今と同じ（欄だけを渡すと log）。
        let costs: Vec<f64> = (0..3).map(|i| view.value(linear, i)).collect();
        assert_eq!(costs, [20.0, 0.0, 0.0005]);
        for i in 0..3 {
            assert_eq!(view.value(log, i), view.value("cost", i));
        }
        assert_eq!(view.value(log, 1), COST_FLOOR.log10());
        // 幅は刻み方ごと（等間隔は 0 から 20、log は $0.001 の端から $20）。
        assert_eq!(view.range(linear), (0.0, 20.0));
        assert_eq!(view.range(log), (COST_FLOOR.log10(), 20f64.log10()));
        assert_eq!(view.range("cost"), view.range(log));
        // リクエスト数（既定は log）も等間隔にできる。0 は 0 の所。
        assert_eq!(
            view.range(("apiRequestCount", Spacing::Linear)),
            (0.0, 40.0)
        );
        // 最大の total input tokens（既定は等間隔）を log にすると、1 より小さい値は 1 の端に寄る。
        let context = ("peakTotalInputTokens", Spacing::Log);
        assert_eq!(view.value(context, 0), 0.0);
        // 字: 等間隔の座標は値そのもの、log は 10 の冪。
        assert_eq!(view.tick(linear, 10.0), "$10");
        assert_eq!(view.tick(linear, 0.025), "$0.025");
        assert_eq!(view.tick(log, 1.0), "$10");
        // 目盛り: log は答え、等間隔は図の既定に任せる。字はいつも書く。
        assert!(view.marks(log, -3.0, 2.0).is_some());
        assert_eq!(view.marks(linear, 0.0, 20.0), None);
        assert!(view.labelled(linear, 3.0, 0.0, 20.0));
    }

    #[test]
    fn 整数の倍の所は_丸めの誤りを見ない_10_ちょうどは次の桁の_1_倍() {
        assert_eq!(multiple(0.0), Some(1));
        assert_eq!(multiple(2.0 + 2f64.log10()), Some(2));
        assert_eq!(multiple(-1.0 + 5f64.log10()), Some(5));
        assert_eq!(multiple(1.0 + 9f64.log10()), Some(9));
        // 1 の手前（丸めで 0.99999…）は、10 倍ちょうど。
        assert_eq!(multiple(1.0 - 1e-15), Some(1));
        assert_eq!(multiple(0.35), None);
        assert_eq!(multiple(f64::NAN), None);
    }

    #[test]
    fn 絞りの字は_カテゴリの名のどれかに含めば合い_大文字小文字を見ない() {
        let view = View::of_answer(&answer(&[
            R {
                session: "t-sf5x-swe.1",
                model: "claude-opus-5-5",
                role: "software-engineer",
                key: "AI-46",
                agent: "main",
                ..BASE
            },
            R {
                t: "2026-11-22T11:05:00Z",
                session: "tpm",
                model: "claude-haiku-5-5",
                role: "tpm",
                key: "t-1",
                agent: "Explore",
                ..BASE
            },
        ]));
        let at = |model: &str| {
            (0..view.len())
                .find(|i| view.text("model", *i) == model)
                .unwrap()
        };
        let (opus, haiku) = (at("claude-opus-5-5"), at("claude-haiku-5-5"));
        assert!(view.matches(opus, ""), "空の字は、みな合う");
        assert!(view.matches(haiku, ""));
        assert!(view.matches(opus, "OPUS"), "モデル・大文字");
        assert!(!view.matches(haiku, "opus"));
        assert!(view.matches(opus, "swe.1"), "セッション");
        assert!(view.matches(opus, "software"), "役割");
        assert!(view.matches(opus, "ai-46"), "課題");
        assert!(view.matches(haiku, "explore"), "agent type");
        assert!(!view.matches(opus, "explore"));
        assert!(!view.matches(opus, "nothing"));
        assert!(!view.matches(99, ""), "無い点は合わない");
    }

    #[test]
    fn 絞りは名を_1_度だけ引き_無しの印には合わず_日本語と前後の空白も見る() {
        let view = View::of_answer(&answer(&[
            R {
                session: "swe.1",
                model: "claude-opus-5-5",
                role: "software-engineer",
                key: "課題-七",
                agent: "main",
                ..BASE
            },
            R {
                t: "2026-11-28T09:00:00Z",
                session: "（無し）",
                model: "claude-haiku-5-5",
                role: "（無し）",
                key: "（無し）",
                agent: "main",
                ..BASE
            },
        ]));
        let at = |model: &str| {
            (0..view.len())
                .find(|i| view.text("model", *i) == model)
                .unwrap()
        };
        let (opus, haiku) = (at("claude-opus-5-5"), at("claude-haiku-5-5"));
        let hits = |needle: &str| {
            let m = view.matcher(needle);
            [m.hit(&view, opus), m.hit(&view, haiku)]
        };
        assert_eq!(hits(""), [true, true], "空の字は、みな合う");
        assert!(view.matcher("  ").is_all(), "空白だけの字も、みな合う");
        assert_eq!(hits("無し"), [false, false], "（無し）の印には合わない");
        assert_eq!(hits("（無し）"), [false, false]);
        assert_eq!(hits("七"), [true, false], "日本語の名");
        assert_eq!(hits(" HAIKU "), [false, true], "大文字・前後の空白");
        assert_eq!(hits("main"), [true, true], "agent type");
        assert!(!view.matcher("x").hit(&view, 99), "無い点は合わない");
    }

    /// docs の最小の frame（CI の回。手がかりも鍵も束ねの枠も無い）。
    const MINIMAL: &str = include_str!("../../../docs/src/protocol/example-minimal.json");

    /// 手で組んだ frame（使用量でないデータソース）: 時の枠 1 時間・鍵は repo と隠した走り手の id・金額（USD・下の端 $0.01・小数 2〜6 桁）・
    /// 走った回の数（整数）・1 回あたり（比・小数 3 桁）・分（小数 1 桁）・枝（latest）。主の量は金額。
    fn runs() -> Frame {
        let v = serde_json::json!({
            "protocol": "hexascope/1",
            "source": {"name": "ci-runs"},
            "from": "2026-12-01T09:00:00Z",
            "to": "2026-12-01T12:00:00Z",
            "fields": [
                {"name": "time", "type": "datetime", "role": "time", "bucket": "PT1H"},
                {"name": "repo", "type": "string", "role": "dimension", "key": true},
                {"name": "runnerId", "type": "string", "role": "dimension", "key": true, "hidden": true},
                {"name": "branch", "type": "string", "role": "dimension"},
                {"name": "cost", "type": "number", "role": "measure", "currency": "USD", "log": true,
                 "floor": 0.01, "decimals": {"min": 2, "max": 6}},
                {"name": "runs", "type": "integer", "role": "measure", "unit": "{run}", "log": true},
                {"name": "perRun", "type": "number", "role": "measure", "currency": "USD", "log": true,
                 "floor": 0.001, "decimals": 3, "agg": {"ratio": ["cost", "runs"]}},
                {"name": "minutes", "type": "number", "role": "measure", "unit": "min", "decimals": 1, "agg": "max"}
            ],
            "values": [
                ["2026-12-01T09:10:00Z", "2026-12-01T09:40:00Z", "2026-12-01T10:05:00Z", "2026-12-01T10:30:00Z"],
                ["a", "a", "b", "c"],
                ["x1", "x1", "x1", "x1"],
                ["main", "dev", "main", "main"],
                [1.5, 0.5, 0.0000123, 3.0],
                [3, 1, 0, 1000],
                [null, null, null, null],
                [12.3, 2.0, 1.0, null]
            ],
            "hints": {"primary": "cost"}
        });
        Frame::parse(&v.to_string()).unwrap()
    }

    #[test]
    fn frame_から作る_最小の_frame_は行ごとに点_主の量が無ければ点の数の多い順_同じなら名の順() {
        let view = View::from_frame(&Frame::parse(MINIMAL).unwrap());
        assert_eq!(view.len(), 2);
        let repo = view.index("repo").expect("repo の列");
        let minutes = view.index("minutes").expect("minutes の列");
        assert_eq!(
            view.categories(repo),
            ["uraitakahito/hexascope", "uraitakahito/roster"]
        );
        // log の列: 下の端は書かれていなければ 1。
        assert_eq!(view.floor(minutes), 1.0);
        close(view.value((minutes, Spacing::Log), 0), 12.5f64.log10());
        close(view.value((minutes, Spacing::Linear), 1), 4.0);
        assert_eq!(view.range((minutes, Spacing::Linear)), (4.0, 12.5));
        // 小数の桁の無い number の列は短い字。単位は字に付けない。
        assert_eq!(view.text(minutes, 1), "4");
        assert_eq!(view.tick_by((minutes, Spacing::Log), 3.0, f64::NAN), "1k");
        // 列は id でも引ける: frame に在る id の列だけを引ける。
        assert_eq!(view.index("time"), Some(0));
        assert_eq!(view.index("cost"), None);
        assert_eq!(view.text("time", 0), "2026-12-01 09:00");
        assert_eq!(view.t_ms(1), Some(ms("2026-12-01T09:30:00Z")));
        assert_eq!(view.t_ms(2), None);
    }

    #[test]
    fn frame_の列の記述で_値_幅_字_下の端_並びを決める() {
        let view = View::from_frame(&runs());
        // 1 時間の枠と鍵（repo・隠した id）で束ねる: a は 2 行が 1 点。
        assert_eq!(view.len(), 3);
        let at = |name: &str| view.index(name).unwrap();
        let (repo, cost, runs, per, minutes) = (
            at("repo"),
            at("cost"),
            at("runs"),
            at("perRun"),
            at("minutes"),
        );
        // カテゴリの並びは、主の量（金額）の合計が大きい順: c（$3）・a（$2）・b。
        assert_eq!(view.categories(repo), ["c", "a", "b"]);
        let order: Vec<f64> = (0..3)
            .map(|i| view.value((repo, Spacing::Log), i))
            .collect();
        assert_eq!(order, [1.0, 2.0, 0.0]);
        // 下の端は列の floor。log の軸では、それより小さい値を寄せる。等間隔では寄せない。
        assert_eq!(view.floor(cost), 0.01);
        close(view.value((cost, Spacing::Log), 0), 2f64.log10());
        close(view.value((cost, Spacing::Log), 1), -2.0);
        close(view.value((cost, Spacing::Linear), 1), 0.000_012_3);
        assert_eq!(view.range((cost, Spacing::Linear)), (0.000_012_3, 3.0));
        // 字: 通貨 USD は `$`、小数は 2 桁から、値が小さい間は 2 桁ずつ 6 桁まで。
        assert_eq!(view.text(cost, 0), "$2.00");
        assert_eq!(view.text(cost, 1), "$0.000012");
        assert_eq!(view.text(cost, 2), "$3.00");
        // 小数の桁の無い integer の列は、3 桁ごとに区切る。
        assert_eq!(view.text(runs, 0), "4");
        assert_eq!(view.text(runs, 2), "1,000");
        // 比: 束ねた後に割る。分母が 0 の点は値が無く、字は「—」、log の軸では下の端、等間隔では 0。
        assert_eq!(view.text(per, 0), "$0.500");
        assert_eq!(view.text(per, 1), "—");
        assert_eq!(view.text(per, 2), "$0.003");
        close(view.value((per, Spacing::Log), 1), -3.0);
        assert_eq!(view.value((per, Spacing::Linear), 1), 0.0);
        // いつも 1 桁（max でまとめる）。値の無い点は「—」。
        assert_eq!(view.text(minutes, 0), "12.3");
        assert_eq!(view.text(minutes, 2), "—");
        // 目盛りの字: 通貨の印は符号の後。
        assert_eq!(view.tick_by((cost, Spacing::Log), 0.0, f64::NAN), "$1");
        assert_eq!(view.tick_by((cost, Spacing::Linear), -0.5, 0.5), "-$0.5");
        // 名の列の字と、時刻（束ねた行の遅い方）。
        assert_eq!(view.text(at("branch"), 0), "dev");
        assert_eq!(view.text("time", 0), "2026-12-01 09:40");
        // id で引いても、列の記述で書く（使用量の frame の cost の 4 桁の決まりでなく、この列の 6 桁）。
        assert_eq!(view.index("cost"), Some(cost));
        assert_eq!(view.text("cost", 1), "$0.000012");
        assert_eq!(view.floor("cost"), 0.01);
    }

    #[test]
    fn frame_の絞りは隠した列を見ず_時の帯の棒は主の量を足す() {
        let view = View::from_frame(&runs());
        assert!(view.matches(0, "DEV"), "枝（latest の名の列）");
        assert!(!view.matches(1, "dev"));
        assert!(view.matches(2, "c"), "repo");
        assert!(!view.matches(0, "x1"), "隠した列の名には合わない");
        // 棒（3 時間の期間は 10 分ごと）: 主の量（金額）を 100 万分の 1 にして足す。点の時刻は束ねた行の遅い方
        // （09:40・10:05・10:30）なので、その時刻の棒に入る。
        let span =
            crate::timeline::Span::parse("2026-12-01T09:00:00Z", "2026-12-01T12:00:00Z").unwrap();
        let bars = view.bars(span);
        assert_eq!(bars.width_ms, 600_000);
        let mut want = [0; 18];
        want[4] = 2_000_000;
        want[6] = 12;
        want[9] = 3_000_000;
        assert_eq!(bars.cost_micro_usd, want);
    }

    /// 時刻の列が無く、隠した鍵の列（`hostId`）の在る frame（ホストごとの待ち時間）。a は id の違う 2 つのホスト。
    fn hosts() -> Frame {
        let v = serde_json::json!({
            "protocol": "hexascope/1",
            "source": {"name": "hosts"},
            "from": "2026-12-01T00:00:00Z",
            "to": "2026-12-02T00:00:00Z",
            "fields": [
                {"name": "host", "type": "string", "role": "dimension",
                 "label": {"ja": "ホスト", "en": "Host"}},
                {"name": "hostId", "type": "string", "role": "dimension", "key": true, "hidden": true},
                {"name": "latency", "type": "number", "role": "measure", "unit": "ms", "agg": "max",
                 "label": {"ja": "待ち時間", "en": "Latency"}},
                {"name": "bytes", "type": "integer", "role": "measure", "unit": "By", "log": true},
                {"name": "spend", "type": "number", "role": "measure", "currency": "USD"}
            ],
            "values": [
                ["a", "a", "b"],
                ["1", "2", "3"],
                [12.0, 30.0, 7.5],
                [100, 2000, 30],
                [0.5, 1.0, 0.25]
            ]
        });
        Frame::parse(&v.to_string()).unwrap()
    }

    #[test]
    fn 欄の選びは隠していない列を_frame_の並びで_種類は列の値の形から() {
        let view = View::from_frame(&hosts());
        assert_eq!(
            view.choices(),
            [0, 2, 3, 4],
            "隠した hostId は選びに出さない"
        );
        assert_eq!(
            (0..5).map(|c| view.kind(c)).collect::<Vec<_>>(),
            [
                Some(Kind::Category),
                Some(Kind::Category),
                Some(Kind::Number),
                Some(Kind::Number),
                Some(Kind::Number)
            ]
        );
        assert_eq!(view.kind(5), None, "無い列");
        // 使用量の frame の欄の選びは、20 の欄（段 1-4 までの 18 の欄の並びに、t-g663 の 2 つを足した物）。
        let usage = View::of_answer(&Answer::default());
        let ids: Vec<&str> = usage
            .choices()
            .into_iter()
            .map(|c| usage.fields[c].name.as_str())
            .collect();
        assert_eq!(
            ids,
            [
                "time",
                "model",
                "role",
                "key",
                "compactWindow",
                "session",
                "agent",
                "cost",
                "costPerResponse",
                "cacheReadCost",
                "cacheWriteCost",
                "outputCost",
                "inputCost",
                "inputTokens",
                "outputTokens",
                "cacheReadTokens",
                "cacheWriteTokens",
                "apiRequestCount",
                "peakTotalInputTokens",
                "totalInputTokens",
                "totalInputTokensPerRequest",
            ]
        );
        assert_eq!(usage.kind(0), Some(Kind::Time));
    }

    #[test]
    fn 時刻の列の無い_frame_も点にし_点の時刻と束ねる枠は無い() {
        let view = View::from_frame(&hosts());
        // 隠した鍵（hostId）で束ねる: 行ごとに id が違うので、3 点。
        assert_eq!(view.len(), 3);
        assert_eq!(view.bucket_ms(), None);
        assert!((0..view.len()).all(|i| view.t_ms(i).is_none()));
        // 時刻が無くても、カテゴリと数の座標は在る（散布図に置ける）。主の量が無いので、点の数の多い順。
        assert_eq!(view.categories(0), ["a", "b"]);
        close(view.value((2, Spacing::Linear), 1), 30.0);
        close(view.value((3, Spacing::Log), 1), 2000f64.log10());
        // 時の帯の棒には、時刻の無い点を数えない。
        let span =
            crate::timeline::Span::parse("2026-12-01T00:00:00Z", "2026-12-02T00:00:00Z").unwrap();
        assert!(view.bars(span).cost_micro_usd.iter().all(|v| *v == 0));
    }

    #[test]
    fn 名の同じ_2_つのセッションは_隠した_id_で別の点になり_凡例のカテゴリは_1_つ() {
        // 出し手の違う 2 つのセッションが、同じ名を持つ（答えのセッションの表に同じ名が 2 つ。翻訳は castlist のセッションの id を、
        // 隠した id の列 `sessionId` にする）。セッションは id で束ねるので 2 点。名の列 `session` のカテゴリ（凡例・軸の並び・色）は
        // 名で引くので 1 つ（段 1-3a までの画面は、セッションの表の番号ごとに別の名として、同じ名が凡例と軸に 2 つ出た）。
        let mut a = answer(&[BASE, BASE]);
        a.sessions = vec!["se.1".to_owned(), "se.1".to_owned()];
        a.session_ids = vec!["id-a".to_owned(), "id-b".to_owned()];
        a.rows.session = vec![0, 1];
        let view = View::of_answer(&a);
        assert_eq!(view.len(), 2);
        assert_eq!(view.categories("session"), ["se.1"]);
        assert_eq!(view.text("session", 0), view.text("session", 1));
        assert_eq!(view.color("session", 0), view.color("session", 1));
    }

    #[test]
    fn 使用量の_frame_の欄の種類と既定の刻み方と単位() {
        let view = View::of_answer(&Answer::default());
        let tokens = Some(Unit::Ucum("{token}"));
        let usd = Some(Unit::Currency("USD"));
        let table = [
            ("time", Kind::Time, false, None),
            ("model", Kind::Category, false, None),
            ("role", Kind::Category, false, None),
            ("key", Kind::Category, false, None),
            ("compactWindow", Kind::Category, false, None),
            ("session", Kind::Category, false, None),
            ("agent", Kind::Category, false, None),
            ("cost", Kind::Number, true, usd),
            ("costPerResponse", Kind::Number, true, usd),
            ("cacheReadCost", Kind::Number, true, usd),
            ("cacheWriteCost", Kind::Number, true, usd),
            ("outputCost", Kind::Number, true, usd),
            ("inputCost", Kind::Number, true, usd),
            ("inputTokens", Kind::Number, true, tokens),
            ("outputTokens", Kind::Number, true, tokens),
            ("cacheReadTokens", Kind::Number, true, tokens),
            ("cacheWriteTokens", Kind::Number, true, tokens),
            (
                "apiRequestCount",
                Kind::Number,
                true,
                Some(Unit::Ucum("{request}")),
            ),
            // 最大の total input tokens は、裾が長くないので log にしない。
            ("peakTotalInputTokens", Kind::Number, false, tokens),
            // total input tokens の和は、ほかのトークンの和と同じく log。1 リクエストあたりは、最大と比べるので等間隔。
            ("totalInputTokens", Kind::Number, true, tokens),
            ("totalInputTokensPerRequest", Kind::Number, false, tokens),
        ];
        let ids: Vec<&str> = view
            .choices()
            .into_iter()
            .map(|c| view.fields()[c].name.as_str())
            .collect();
        assert_eq!(ids, table.map(|row| row.0), "選びに出す順");
        for (id, kind, log, unit) in table {
            let spacing = if log { Spacing::Log } else { Spacing::Linear };
            assert_eq!(view.kind(id), Some(kind), "{id}");
            assert_eq!(view.spacing(id), spacing, "{id}");
            assert_eq!(
                view.axis(id),
                Axis::new(view.index(id).unwrap(), spacing),
                "{id}"
            );
            assert_eq!(view.unit(id), unit, "{id}");
            // 数の欄だけが単位を持つ。
            assert_eq!(view.unit(id).is_some(), kind == Kind::Number, "{id}");
        }
        // 軸の座標が log なのは、数の欄で刻み方が log の時だけ。
        assert!(view.log(("cost", Spacing::Log)));
        assert!(!view.log(("cost", Spacing::Linear)));
        assert!(view.log(("peakTotalInputTokens", Spacing::Log)));
        assert!(!view.log(("time", Spacing::Log)));
        assert!(!view.log(("model", Spacing::Log)));
        // 無い列: 種類も単位も無く、軸は無い列の番号の等間隔。
        assert_eq!((view.kind("nope"), view.unit("nope")), (None, None));
        assert!(!view.log(("nope", Spacing::Log)));
        assert_eq!(
            view.axis("nope"),
            Axis::new(view.fields().len(), Spacing::Linear)
        );
        assert_eq!(view.text("nope", 0), "");
        assert_eq!(view.range("nope"), (0.0, 1.0));
    }
}
