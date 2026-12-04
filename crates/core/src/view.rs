//! 画面の計算: `/api/rows` の答えの行をまとめて点にし、点を、図の上の座標・目盛りの字・色・大きさに写す。
//!
//! 画面（egui）を持たない純な計算。描くのは `crates/app`。
use std::collections::HashMap;

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::dim::{Axis, Dim, Kind, Spacing};
use crate::rows::{Answer, NO_NAME};

/// 行をまとめる時の、時の枠の長さ（秒）。10 分（UTC の分の十の位まで）。
pub const FRAME_SECONDS: i64 = 600;

/// log の軸で、これより小さい金額（USD。0 と負も）を寄せる下の端。
pub const COST_FLOOR: f64 = 0.001;

/// log の軸で、これより小さい 1 回あたりの金額（USD。0 と、回の数が 0 の点も）を寄せる下の端。安い model の 1 回は
/// 0.001 ドルを下回るので、金額の下の端より 1 桁下げる。
pub const PER_RESPONSE_FLOOR: f64 = 0.0001;

/// log の軸で、これより小さい数（トークン・回の数。0 と負も）を寄せる下の端。
pub const COUNT_FLOOR: f64 = 1.0;

/// log の軸で、これより小さい金額の内訳（USD。0 と負も）を寄せる下の端。額の最小の単位（100 万分の 1 ドル）。
/// 入力の金額は 1 点で $0.0001 を下回ることが多い（31 日の行の中央が $0.00014）ので、金額の下の端より 3 桁下げる。
pub const MICRO_USD_FLOOR: f64 = 0.000_001;

/// log の軸で、欄の値を寄せる下の端。欄を足した時に腕の書き忘れを compile が止めるよう、どの欄も名指して書く。
pub fn floor(dim: Dim) -> f64 {
    match dim {
        Dim::Cost => COST_FLOOR,
        Dim::CostPerResponse => PER_RESPONSE_FLOOR,
        Dim::CacheReadCost | Dim::CacheWriteCost | Dim::OutputCost | Dim::InputCost => {
            MICRO_USD_FLOOR
        }
        Dim::InputTokens
        | Dim::OutputTokens
        | Dim::CacheReadTokens
        | Dim::CacheWriteTokens
        | Dim::Turns
        | Dim::MaxContext => COUNT_FLOOR,
        // 時刻とカテゴリの欄は log の軸にならない（[`Axis::log`]）。
        Dim::Time | Dim::Model | Dim::Role | Dim::Key | Dim::Actor | Dim::Agent => COUNT_FLOOR,
    }
}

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

/// まとめた行（図の点 1 つ）。名の欄は、答えの名の表への番号。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Point {
    /// 時刻（UNIX の時刻。ミリ秒）。まとめた行のうち、遅い方。
    pub t_ms: i64,
    pub actor: u32,
    pub model: u32,
    pub role: u32,
    pub key: u32,
    pub agent: u32,
    pub cost_micro_usd: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_tokens: i64,
    /// 金額の内訳（100 万分の 1 ドル）: cache 読み・cache 書き・出力・入力。
    pub cache_read_cost_micro_usd: i64,
    pub cache_write_cost_micro_usd: i64,
    pub output_cost_micro_usd: i64,
    pub input_cost_micro_usd: i64,
    pub turns: i64,
    pub max_context: i64,
}

/// 答えの `i` 行目を、点にする。時刻を読めない行と、列の長さが足りない行は無い。
fn point(answer: &Answer, i: usize) -> Option<Point> {
    let rows = &answer.rows;
    let t = OffsetDateTime::parse(rows.t.get(i)?, &Rfc3339).ok()?;
    Some(Point {
        t_ms: i64::try_from(t.unix_timestamp_nanos() / 1_000_000).ok()?,
        actor: *rows.actor.get(i)?,
        model: *rows.model.get(i)?,
        role: *rows.role.get(i)?,
        key: *rows.key.get(i)?,
        agent: *rows.agent.get(i)?,
        cost_micro_usd: *rows.cost_micro_usd.get(i)?,
        input_tokens: *rows.input_tokens.get(i)?,
        output_tokens: *rows.output_tokens.get(i)?,
        cache_read_tokens: *rows.cache_read_tokens.get(i)?,
        cache_write_tokens: *rows.cache_write_tokens.get(i)?,
        cache_read_cost_micro_usd: *rows.cache_read_cost_micro_usd.get(i)?,
        cache_write_cost_micro_usd: *rows.cache_write_cost_micro_usd.get(i)?,
        output_cost_micro_usd: *rows.output_cost_micro_usd.get(i)?,
        input_cost_micro_usd: *rows.input_cost_micro_usd.get(i)?,
        turns: *rows.turns.get(i)?,
        max_context: *rows.max_context.get(i)?,
    })
}

/// 行をまとめる。同じ席・同じ時の枠（[`FRAME_SECONDS`]）・同じモデル・同じ手伝いの種類の行を 1 つにし、数は足し、
/// `maxContext` は大きい方、時刻は遅い方（役割と課題は、その遅い方の行の物）を取る。並びは、鍵が初めて出た順。
/// 時刻を読めない行と、列の長さが足りない行は捨てる。
///
/// castlist は、同じアクター・同じ時・同じ種類の行を 2 つ以上持ちうる（まとめるのは読む側、と決めている）。
pub fn merge(answer: &Answer) -> Vec<Point> {
    let mut points: Vec<Point> = Vec::new();
    // 鍵（席・時の枠・モデル・手伝いの種類）→ `points` の中の位置。
    let mut seen: HashMap<(u32, i64, u32, u32), usize> = HashMap::new();
    for i in 0..answer.rows.len() {
        let Some(row) = point(answer, i) else {
            continue;
        };
        let frame = row.t_ms.div_euclid(FRAME_SECONDS * 1000);
        let at = *seen
            .entry((row.actor, frame, row.model, row.agent))
            .or_insert(points.len());
        let Some(p) = points.get_mut(at) else {
            points.push(row);
            continue;
        };
        if row.t_ms > p.t_ms {
            p.t_ms = row.t_ms;
            p.role = row.role;
            p.key = row.key;
        }
        p.cost_micro_usd = p.cost_micro_usd.saturating_add(row.cost_micro_usd);
        p.input_tokens = p.input_tokens.saturating_add(row.input_tokens);
        p.output_tokens = p.output_tokens.saturating_add(row.output_tokens);
        p.cache_read_tokens = p.cache_read_tokens.saturating_add(row.cache_read_tokens);
        p.cache_write_tokens = p.cache_write_tokens.saturating_add(row.cache_write_tokens);
        p.cache_read_cost_micro_usd = p
            .cache_read_cost_micro_usd
            .saturating_add(row.cache_read_cost_micro_usd);
        p.cache_write_cost_micro_usd = p
            .cache_write_cost_micro_usd
            .saturating_add(row.cache_write_cost_micro_usd);
        p.output_cost_micro_usd = p
            .output_cost_micro_usd
            .saturating_add(row.output_cost_micro_usd);
        p.input_cost_micro_usd = p
            .input_cost_micro_usd
            .saturating_add(row.input_cost_micro_usd);
        p.turns = p.turns.saturating_add(row.turns);
        p.max_context = p.max_context.max(row.max_context);
    }
    points
}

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
fn grouped(n: i64) -> String {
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

/// 点の、カテゴリの欄 1 つの、答えの名の表への番号。
type Pick = fn(&Point) -> u32;

/// カテゴリの欄 1 つの並び。
#[derive(Clone, Debug, Default)]
struct Order {
    /// 並びの順の名。
    names: Vec<String>,
    /// 並びの順の名を小文字にした物（絞りが引く）。[`NO_NAME`] は無い（絞りの字に合わない）。
    lower: Vec<Option<String>>,
    /// 答えの名の表の番号 → 並びの番号。
    rank: Vec<u32>,
}

impl Order {
    /// 名の表と、点ごとの（表の番号, 金額）から、並びを決める（金額の合計が大きい順。同じ額なら名の順）。
    fn new(table: &[String], points: impl Iterator<Item = (u32, i64)>) -> Self {
        let mut totals = vec![0i64; table.len()];
        for (n, cost) in points {
            if let Some(total) = totals.get_mut(n as usize) {
                *total = total.saturating_add(cost);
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

/// 絞りが見る欄（モデル・役割・課題・席・手伝いの種類）。
const FILTERED: [Dim; 5] = [Dim::Model, Dim::Role, Dim::Key, Dim::Actor, Dim::Agent];

/// 絞りの字に合う名（[`View::matcher`] で作る）。欄ごとに、並びの番号の名が合うか。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Matcher {
    /// 無ければ、空の字（みな合う）。
    hits: Option<[Vec<bool>; 5]>,
}

impl Matcher {
    /// 空の字（みな合う）か。
    pub fn is_all(&self) -> bool {
        self.hits.is_none()
    }

    /// `view` の点 `i` が合うか（無い点は合わない）。名を引き直さず、点の名の番号で見る。
    pub fn hit(&self, view: &View, i: usize) -> bool {
        let Some(p) = view.points.get(i) else {
            return false;
        };
        let Some(hits) = &self.hits else {
            return true;
        };
        FILTERED.iter().zip(hits).any(|(dim, hits)| {
            view.order(*dim).is_some_and(|(order, of)| {
                hits.get(order.of(of(p)) as usize).copied().unwrap_or(false)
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

/// 答え 1 つぶんの、図への写し。
#[derive(Clone, Debug, Default)]
pub struct View {
    points: Vec<Point>,
    /// カテゴリの欄の並び（モデル・役割・課題・席・手伝いの種類）。
    models: Order,
    roles: Order,
    keys: Order,
    actors: Order,
    agents: Order,
    /// 欄ごと・刻み方ごとの座標の幅（[`Dim::ALL`] と [`Spacing::ALL`] と同じ並び）。作る時に 1 度だけ量る
    /// （点ごとの色と大きさが、何度も引く）。
    ranges: [[(f64, f64); Spacing::ALL.len()]; Dim::ALL.len()],
}

impl View {
    /// 答えから作る（行をまとめ、カテゴリの並びを決め、欄ごとの幅を量る）。
    pub fn new(answer: &Answer) -> Self {
        let points = merge(answer);
        let order = |table: &[String], of: Pick| {
            Order::new(table, points.iter().map(|p| (of(p), p.cost_micro_usd)))
        };
        let mut view = Self {
            models: order(&answer.models, |p| p.model),
            roles: order(&answer.roles, |p| p.role),
            keys: order(&answer.keys, |p| p.key),
            actors: order(&answer.actors, |p| p.actor),
            agents: order(&answer.agents, |p| p.agent),
            points,
            ranges: Default::default(),
        };
        view.ranges =
            Dim::ALL.map(|dim| Spacing::ALL.map(|spacing| view.measure(Axis::new(dim, spacing))));
        view
    }

    /// 点（まとめた行）。
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// 点の数。
    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// カテゴリの欄の並びと、点の、その欄の表の番号。カテゴリでない欄は無い。
    fn order(&self, dim: Dim) -> Option<(&Order, Pick)> {
        match dim {
            Dim::Model => Some((&self.models, |p| p.model)),
            Dim::Role => Some((&self.roles, |p| p.role)),
            Dim::Key => Some((&self.keys, |p| p.key)),
            Dim::Actor => Some((&self.actors, |p| p.actor)),
            Dim::Agent => Some((&self.agents, |p| p.agent)),
            _ => None,
        }
    }

    /// カテゴリの欄の名（図の上の並び: その期間の金額の合計が大きい順。同じ額なら名の順）。カテゴリでない欄は空。
    pub fn categories(&self, dim: Dim) -> &[String] {
        self.order(dim).map_or(&[], |(order, _)| &order.names)
    }

    /// 点 `i` の、数の欄の素の値（金額は USD）。数でない欄と、無い点は 0。
    fn number(&self, dim: Dim, i: usize) -> f64 {
        let Some(p) = self.points.get(i) else {
            return 0.0;
        };
        // 図の座標にするので、大きな数の端数は落ちてよい。
        match dim {
            Dim::Cost => p.cost_micro_usd as f64 / 1e6,
            // castlist の行の回の数は 1 以上で、点は行の和なので 0 にはならない。0 なら 0（log の軸では下の端に寄せる）。
            Dim::CostPerResponse if p.turns > 0 => p.cost_micro_usd as f64 / 1e6 / p.turns as f64,
            Dim::CostPerResponse => 0.0,
            Dim::CacheReadCost => p.cache_read_cost_micro_usd as f64 / 1e6,
            Dim::CacheWriteCost => p.cache_write_cost_micro_usd as f64 / 1e6,
            Dim::OutputCost => p.output_cost_micro_usd as f64 / 1e6,
            Dim::InputCost => p.input_cost_micro_usd as f64 / 1e6,
            Dim::InputTokens => p.input_tokens as f64,
            Dim::OutputTokens => p.output_tokens as f64,
            Dim::CacheReadTokens => p.cache_read_tokens as f64,
            Dim::CacheWriteTokens => p.cache_write_tokens as f64,
            Dim::Turns => p.turns as f64,
            Dim::MaxContext => p.max_context as f64,
            // 数でない欄（欄を足した時に、数の欄の腕の書き忘れを compile が止めるよう、名指して書く）。
            Dim::Time | Dim::Model | Dim::Role | Dim::Key | Dim::Actor | Dim::Agent => 0.0,
        }
    }

    /// 点 `i` の、図の上の座標。時刻は UNIX の秒、カテゴリは並びの番号、刻み方が log の数（[`Axis::log`]）は log10
    /// （欄の下の端（[`floor`]）より小さい値は、その端に寄せる）、等間隔の数はそのまま（0 も寄せない）。無い点は 0。
    /// 欄だけを渡すと、欄の既定の刻み方（[`Dim::spacing`]）。
    pub fn value(&self, axis: impl Into<Axis>, i: usize) -> f64 {
        let axis = axis.into();
        let dim = axis.dim;
        let Some(p) = self.points.get(i) else {
            return 0.0;
        };
        if let Some((order, of)) = self.order(dim) {
            return f64::from(order.of(of(p)));
        }
        if dim.kind() == Kind::Time {
            return p.t_ms as f64 / 1000.0;
        }
        let x = self.number(dim, i);
        if axis.log() {
            x.max(floor(dim)).log10()
        } else {
            x
        }
    }

    /// 欄の座標の幅（下と上）。カテゴリは `-0.5` から `数 - 0.5`（1 つも無ければ、1 つぶんの幅）。ほかは点の座標の
    /// 小さい方と大きい方で、幅が無ければ（点が 1 つ・どれも同じ値）上下に 0.5 ずつ広げる。点が無ければ 0 から 1。
    /// 等間隔の数も、0 からでなく、点のいちばん小さい値から（原点は、刻み方に依らず幅の下の端）。
    pub fn range(&self, axis: impl Into<Axis>) -> (f64, f64) {
        let axis = axis.into();
        // `Dim::ALL`・`Spacing::ALL` は、書いた順（番号の順）に並ぶ。
        self.ranges[axis.dim as usize][axis.spacing as usize]
    }

    /// 欄の座標の幅を量る（どの点も見る）。
    fn measure(&self, axis: Axis) -> (f64, f64) {
        if let Some((order, _)) = self.order(axis.dim) {
            return (-0.5, order.names.len().max(1) as f64 - 0.5);
        }
        if self.points.is_empty() {
            return (0.0, 1.0);
        }
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for i in 0..self.points.len() {
            let v = self.value(axis, i);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        if lo < hi {
            (lo, hi)
        } else {
            (lo - 0.5, hi + 0.5)
        }
    }

    /// 点 `i` の、欄の幅の内の位置（0 が下、1 が上）。
    fn position(&self, dim: Dim, i: usize) -> f32 {
        let (lo, hi) = self.range(dim);
        // 0 から 1 の内の値。
        ((self.value(dim, i) - lo) / (hi - lo)) as f32
    }

    /// 軸の目盛りの字（`v` は図の上の座標）。カテゴリは名（番号ちょうどの所だけ）、時刻は `MM-DD HH:MM`（UTC）、
    /// 金額は `$1.2k` の形（負は `-$0.5`）、数は `12k`・`3.4M` の形（刻み方が log なら、座標の 10 の冪の値）。
    pub fn tick(&self, axis: impl Into<Axis>, v: f64) -> String {
        self.tick_by(axis, v, f64::NAN)
    }

    /// [`View::tick`] と同じで、等間隔の数の目盛りは、刻み `step`（座標の幅）を書き分けられる細かさまで書く（[`stepped`]）。
    /// log の数・時刻・カテゴリは、刻みを見ない。
    pub fn tick_by(&self, axis: impl Into<Axis>, v: f64, step: f64) -> String {
        let axis = axis.into();
        let dim = axis.dim;
        if let Some((order, _)) = self.order(dim) {
            let n = v.round();
            if (v - n).abs() > 0.01 || n < 0.0 {
                return String::new();
            }
            // 0 から上の、丸めた番号。
            return order.names.get(n as usize).cloned().unwrap_or_default();
        }
        if dim.kind() == Kind::Time {
            return clock(v).map_or_else(String::new, |(_, month, day, hour, minute)| {
                format!("{month:02}-{day:02} {hour:02}:{minute:02}")
            });
        }
        let text = if axis.log() {
            human(10f64.powf(v))
        } else {
            stepped(v, step)
        };
        match (dim.money(), text.strip_prefix('-')) {
            (true, Some(rest)) => format!("-${rest}"),
            (true, None) => format!("${text}"),
            (false, _) => text,
        }
    }

    /// 軸の目盛りを置く所（`lo`・`hi` は、いま見えている座標の幅）。決まった所に置く欄だけが答える。
    /// - カテゴリ: 番号ちょうどの所。
    /// - 時刻: UTC の暦の切りのよい所。見えている幅が 3 日までは 6 時間ごと、21 日までは 1 日ごと（0 時）、150 日までは週ごと（月曜の 0 時）、
    ///   4 年までは月ごと（1 日の 0 時）に太い線。その間に、1 段細かい刻みの細い線。
    ///   1 時間より狭い幅・4 年より広い幅・目盛りが [`MARKS_MAX`] を越える幅は `None`（図を引き続けても、目盛りを作りすぎない）。
    /// - 刻み方が log の数（[`Axis::log`]）: [`log_marks`]（10 倍ごとと、見えている桁の数に依って、その間の 2〜9 倍か 2・5 倍）。
    /// - 等間隔の数は `None`（図の既定の刻みに任せる）。
    pub fn marks(&self, axis: impl Into<Axis>, lo: f64, hi: f64) -> Option<Vec<Mark>> {
        let axis = axis.into();
        let dim = axis.dim;
        if !(lo.is_finite() && hi.is_finite() && lo < hi) {
            return None;
        }
        if let Some((order, _)) = self.order(dim) {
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
        if axis.log() {
            return log_marks(lo, hi);
        }
        if dim.kind() != Kind::Time {
            return None;
        }
        const HOUR: f64 = 3600.0;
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
        let marks: Vec<Mark> = if days < 1.0 / 24.0 || days > 4.0 * 366.0 {
            // 1 時間より狭い幅は置く所が無く、4 年より広い幅は多すぎる。図の既定の刻みに任せる。
            return None;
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

    /// 座標 `v` の目盛りに字を書くか（`lo`・`hi` は、いま見えている座標の幅）。[`View::marks`] が目盛りを答える log の欄は
    /// [`log_label`]（[`Mark::label`] と同じ）、ほかの欄と、答えない幅（図の既定の刻みに任せた所）は、いつも書く。
    /// 図の目盛りの字を決める所（[`Mark::label`] を運べない図）が呼ぶ。
    pub fn labelled(&self, axis: impl Into<Axis>, v: f64, lo: f64, hi: f64) -> bool {
        !axis.into().log() || log_marks(lo, hi).is_none() || log_label(v, hi - lo)
    }

    /// 凡例の両端の字（下と上）。カテゴリは並びの初めと終わりの名、ほかは幅の両端の目盛りの字。
    pub fn ends(&self, dim: Dim) -> (String, String) {
        if let Some((order, _)) = self.order(dim) {
            let name = |n: Option<&String>| n.cloned().unwrap_or_default();
            return (name(order.names.first()), name(order.names.last()));
        }
        let (lo, hi) = self.range(dim);
        (self.tick(dim, lo), self.tick(dim, hi))
    }

    /// 点 `i` の、欄の中身の字（点に指を乗せた時に出す）。カテゴリは名、時刻は `YYYY-MM-DD HH:MM`（UTC）、
    /// 金額は `$12.34`（1 セントより小さければ 4 桁まで）、金額の内訳は金額と同じで、0.0001 ドルより小さければ 6 桁まで、1 回あたりの金額は `$0.106`（0.001 ドルより小さければ 4 桁まで。
    /// 回の数が 0 なら `—`）、数は 3 桁ごとに `,` を入れた字。無い点は空。
    pub fn text(&self, dim: Dim, i: usize) -> String {
        let Some(p) = self.points.get(i) else {
            return String::new();
        };
        if let Some((order, of)) = self.order(dim) {
            let name = order.names.get(order.of(of(p)) as usize);
            return name.cloned().unwrap_or_default();
        }
        match dim {
            Dim::Time => clock(p.t_ms.div_euclid(1000) as f64).map_or_else(
                String::new,
                |(year, month, day, hour, minute)| {
                    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
                },
            ),
            Dim::Cost => {
                let usd = self.number(dim, i);
                if usd == 0.0 || usd.abs() >= 0.01 {
                    format!("${usd:.2}")
                } else {
                    format!("${usd:.4}")
                }
            }
            // 金額の内訳は、入力の額のように 1 点で $0.0001 を下回る物が多いので、そこまで下がれば 6 桁（1 µ$）まで。
            Dim::CacheReadCost | Dim::CacheWriteCost | Dim::OutputCost | Dim::InputCost => {
                let usd = self.number(dim, i);
                if usd == 0.0 || usd.abs() >= 0.01 {
                    format!("${usd:.2}")
                } else if usd.abs() >= 0.0001 {
                    format!("${usd:.4}")
                } else {
                    format!("${usd:.6}")
                }
            }
            // 1 回あたりは小数 3 桁（callboard の「1 回あたり」と同じ桁。0.001 ドルより小さければ 4 桁）。回の数が 0 なら「—」。
            Dim::CostPerResponse if p.turns <= 0 => "—".to_owned(),
            Dim::CostPerResponse => {
                let usd = self.number(dim, i);
                if usd == 0.0 || usd.abs() >= 0.001 {
                    format!("${usd:.3}")
                } else {
                    format!("${usd:.4}")
                }
            }
            Dim::InputTokens => grouped(p.input_tokens),
            Dim::OutputTokens => grouped(p.output_tokens),
            Dim::CacheReadTokens => grouped(p.cache_read_tokens),
            Dim::CacheWriteTokens => grouped(p.cache_write_tokens),
            Dim::Turns => grouped(p.turns),
            Dim::MaxContext => grouped(p.max_context),
            // カテゴリの欄は、上で返した。
            Dim::Model | Dim::Role | Dim::Key | Dim::Actor | Dim::Agent => String::new(),
        }
    }

    /// 点 `i` が絞りの字 `needle` に合うか（[`View::matcher`] の決まり）。多くの点を見る時は、[`View::matcher`] を 1 度作って使う。
    pub fn matches(&self, i: usize, needle: &str) -> bool {
        i < self.len() && self.matcher(needle).hit(self, i)
    }

    /// 絞りの字 `needle` に合う名を、欄ごとに 1 度だけ引いておく。点が合うのは、モデル・役割・課題・席・手伝いの種類の名の
    /// どれかが、その字を含む時（大文字と小文字は見ない。前後の空白は見ない）。空の字は、みな合う。名の無い印
    /// [`NO_NAME`]（「（無し）」）は、どの字にも合わない（「無し」で引いても、名の無い点をみな拾わない）。
    pub fn matcher(&self, needle: &str) -> Matcher {
        let needle = needle.trim().to_lowercase();
        if needle.is_empty() {
            return Matcher::default();
        }
        let hits = |order: &Order| {
            order
                .lower
                .iter()
                .map(|name| name.as_deref().is_some_and(|name| name.contains(&needle)))
                .collect()
        };
        Matcher {
            hits: Some(FILTERED.map(|dim| self.order(dim).map_or_else(Vec::new, |(o, _)| hits(o)))),
        }
    }

    /// 点 `i` の色。カテゴリの欄は [`PALETTE`]（並びの順。越えたら初めに戻る）、ほかは [`ramp`]（欄の幅の内の位置）。
    pub fn color(&self, dim: Dim, i: usize) -> Rgb {
        match (self.order(dim), self.points.get(i)) {
            (Some((order, of)), Some(p)) => PALETTE[order.of(of(p)) as usize % PALETTE.len()],
            _ => ramp(self.position(dim, i)),
        }
    }

    /// 点 `i` の半径（[`radius`]。欄の幅の内の位置）。
    pub fn radius(&self, dim: Dim, i: usize) -> f32 {
        radius(self.position(dim, i))
    }
    // 段 1-3b の試験を先に書くための、仮の口（まだ frame の列で動かない）。
    pub fn from_frame(_frame: &crate::frame::Frame) -> Self {
        Self::default()
    }

    pub fn index(&self, _name: &str) -> Option<usize> {
        None
    }

    pub fn column(&self, _dim: Dim) -> Option<usize> {
        None
    }

    pub fn t_ms(&self, _i: usize) -> Option<i64> {
        None
    }

    pub fn floor(&self, _dim: Dim) -> f64 {
        f64::NAN
    }

    pub fn floor_of(&self, _column: usize) -> f64 {
        f64::NAN
    }

    pub fn categories_of(&self, _column: usize) -> &[String] {
        &[]
    }

    pub fn value_of(&self, _column: usize, _spacing: Spacing, _i: usize) -> f64 {
        f64::NAN
    }

    pub fn range_of(&self, _column: usize, _spacing: Spacing) -> (f64, f64) {
        (f64::NAN, f64::NAN)
    }

    pub fn tick_of(&self, _column: usize, _spacing: Spacing, _v: f64, _step: f64) -> String {
        String::new()
    }

    pub fn text_of(&self, _column: usize, _i: usize) -> String {
        String::new()
    }

    pub fn bars(&self, _span: crate::timeline::Span) -> crate::timeline::Bars {
        crate::timeline::Bars::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Frame;
    use crate::rows::Columns;

    /// 試験の行 1 つ（名は字で書く。表への番号は [`answer`] が振る）。
    #[derive(Clone, Copy)]
    struct R {
        t: &'static str,
        actor: &'static str,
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

    /// 既定の行（1 回・どの数も 0）。
    const BASE: R = R {
        t: "2026-11-22T10:05:00Z",
        actor: "se.1",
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
            a.rows.actor.push(number(&mut a.actors, r.actor));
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
            a.rows.turns.push(r.turns);
            a.rows.max_context.push(r.context);
        }
        a
    }

    /// RFC 3339 の字の、UNIX の時刻（ミリ秒）。
    fn ms(t: &str) -> i64 {
        let t =
            time::OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339).unwrap();
        i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap()
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} と {b}");
    }

    #[test]
    fn 同じ席_時の枠_モデル_手伝いの種類の行をまとめ_数は足し_文脈は大きい方_時刻は遅い方() {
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
            // 3〜5: 席・モデル・手伝いの種類のどれかが違えば、同じ枠でも別の点。
            R {
                t: "2026-11-22T10:05:00Z",
                actor: "se.2",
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
                actor: 0,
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
                max_context: 900,
            }
        );
        assert_eq!(points[1].t_ms, ms("2026-11-22T10:10:00Z"));
        assert_eq!(points[1].cost_micro_usd, 100);
        assert_eq!(
            points[1..].iter().map(|p| p.actor).collect::<Vec<_>>(),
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
        assert_eq!(FRAME_SECONDS, 600);
        // 画面の写しも、まとめた点を持つ。
        assert_eq!(View::new(&a).points(), points);
        assert_eq!(View::new(&a).len(), 5);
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
                actor: "se.2",
                ..BASE
            },
            R {
                actor: "se.3",
                ..BASE
            },
        ]);
        // 3 行目だけ、数の列が 1 つ足りない。
        a.rows.turns.pop();
        let points = merge(&a);
        assert_eq!(points.len(), 1, "{points:#?}");
        assert_eq!(points[0].actor, 0);
        // 行の無い答え。
        assert!(merge(&Answer::default()).is_empty());
        assert!(View::new(&Answer::default()).is_empty());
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
        let view = View::new(&four_models());
        assert_eq!(view.categories(Dim::Model), ["m-b", "m-c", "m-a", "m-d"]);
        // 点は行の順（m-a・m-c・m-b・m-b・m-d）。
        let at: Vec<f64> = (0..view.len()).map(|i| view.value(Dim::Model, i)).collect();
        assert_eq!(at, [2.0, 1.0, 0.0, 0.0, 3.0]);
        assert_eq!(view.range(Dim::Model), (-0.5, 3.5));
        // ほかのカテゴリの欄も、同じ決まり（ここでは、どれも 1 つ）。
        assert_eq!(view.categories(Dim::Role), ["se"]);
        assert_eq!(view.categories(Dim::Key), ["t-1"]);
        assert_eq!(view.categories(Dim::Actor), ["se.1"]);
        assert_eq!(view.categories(Dim::Agent), ["main"]);
        assert_eq!(view.range(Dim::Role), (-0.5, 0.5));
        // カテゴリでない欄には、名の並びは無い。
        assert!(view.categories(Dim::Time).is_empty());
        assert!(view.categories(Dim::Cost).is_empty());
    }

    #[test]
    fn 座標_時刻は_unix_の秒_log_の欄は_log10_で_0_と負は下の端_文脈はそのまま() {
        let a = answer(&[
            R {
                t: "2026-11-22T10:05:00Z",
                actor: "a",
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
                actor: "b",
                cost: 500,
                input: -3,
                turns: 0,
                context: 0,
                ..BASE
            },
            R {
                actor: "c",
                cost: 0,
                ..BASE
            },
            R {
                actor: "d",
                cost: -5,
                ..BASE
            },
            // 下の端ちょうど。
            R {
                actor: "e",
                cost: 1000,
                ..BASE
            },
        ]);
        let view = View::new(&a);
        assert_eq!(view.len(), 5);
        close(
            view.value(Dim::Time, 0),
            ms("2026-11-22T10:05:00Z") as f64 / 1000.0,
        );
        close(
            view.value(Dim::Time, 1),
            ms("2026-11-22T10:15:00.500Z") as f64 / 1000.0,
        );
        // $2 → log10(2)。
        close(view.value(Dim::Cost, 0), 2f64.log10());
        for i in 1..5 {
            close(view.value(Dim::Cost, i), -3.0);
        }
        assert_eq!(COST_FLOOR, 0.001);
        assert_eq!(COUNT_FLOOR, 1.0);
        // 数（トークン・回の数）: 1 より小さい数（0・負）は、下の端（1 → 0.0）。
        close(view.value(Dim::InputTokens, 0), 0.0);
        close(view.value(Dim::InputTokens, 1), 0.0);
        close(view.value(Dim::OutputTokens, 0), 3.0);
        close(view.value(Dim::CacheReadTokens, 0), 1.0);
        close(view.value(Dim::CacheWriteTokens, 0), 2.0);
        close(view.value(Dim::Turns, 0), 0.0);
        close(view.value(Dim::Turns, 1), 0.0);
        // 文脈の長さは log にしない。
        close(view.value(Dim::MaxContext, 0), 61_000.0);
        close(view.value(Dim::MaxContext, 1), 0.0);
    }

    #[test]
    fn 幅は_点の座標の小さい方と大きい方_幅が無ければ上下に_0_5_点が無ければ_0_から_1() {
        let a = answer(&[
            R {
                actor: "a",
                cost: 1_000_000,
                context: 100,
                ..BASE
            },
            R {
                actor: "b",
                cost: 100_000_000,
                context: 300,
                ..BASE
            },
            R {
                actor: "c",
                cost: 10_000_000,
                context: 200,
                ..BASE
            },
        ]);
        let view = View::new(&a);
        let (lo, hi) = view.range(Dim::Cost);
        close(lo, 0.0);
        close(hi, 2.0);
        assert_eq!(view.range(Dim::MaxContext), (100.0, 300.0));
        // どの点も同じ値（回の数は、どれも 1 → 0.0）。
        assert_eq!(view.range(Dim::Turns), (-0.5, 0.5));
        let t = ms(BASE.t) as f64 / 1000.0;
        assert_eq!(view.range(Dim::Time), (t - 0.5, t + 0.5));
        let empty = View::new(&Answer::default());
        for dim in [Dim::Time, Dim::Cost, Dim::MaxContext] {
            assert_eq!(empty.range(dim), (0.0, 1.0), "{dim:?}");
        }
        // カテゴリが 1 つも無い時も、幅を持つ。
        assert_eq!(empty.range(Dim::Model), (-0.5, 0.5));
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
        let view = View::new(&answer(&[BASE]));
        let linear = Axis::new(Dim::Cost, Spacing::Linear);
        assert_eq!(view.tick_by(linear, 10.5, 0.5), "$10.5");
        assert_eq!(view.tick_by(linear, -0.5, 0.5), "-$0.5");
        assert_eq!(view.tick(linear, -1200.0), "-$1.2k");
        // log の数・時刻・カテゴリは、刻みを見ない。
        let log = Axis::new(Dim::Cost, Spacing::Log);
        assert_eq!(view.tick_by(log, 1.0, 0.001), view.tick(log, 1.0));
        assert_eq!(
            view.tick_by(Dim::Time, 0.0, 0.001),
            view.tick(Dim::Time, 0.0)
        );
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
        let view = View::new(&four_models());
        // カテゴリ: 番号ちょうどの所だけ名を出す（間と外は空）。
        assert_eq!(view.tick(Dim::Model, 0.0), "m-b");
        assert_eq!(view.tick(Dim::Model, 3.0), "m-d");
        for v in [0.5, -1.0, 4.0, -0.5, 3.5] {
            assert_eq!(view.tick(Dim::Model, v), "", "{v}");
        }
        // 時刻: UTC の MM-DD HH:MM。
        let t = ms("2026-11-22T10:05:59Z") as f64 / 1000.0;
        assert_eq!(view.tick(Dim::Time, t), "11-22 10:05");
        let t = ms("2027-01-02T00:00:00Z") as f64 / 1000.0;
        assert_eq!(view.tick(Dim::Time, t), "01-02 00:00");
        // 金額: 座標は log10（USD）。
        assert_eq!(view.tick(Dim::Cost, 1200f64.log10()), "$1.2k");
        assert_eq!(view.tick(Dim::Cost, 0.0), "$1");
        assert_eq!(view.tick(Dim::Cost, 25f64.log10()), "$25");
        assert_eq!(view.tick(Dim::Cost, -3.0), "$0.001");
        // 数: 座標は log10。
        assert_eq!(view.tick(Dim::OutputTokens, 12_000f64.log10()), "12k");
        assert_eq!(view.tick(Dim::CacheReadTokens, 3.4e6f64.log10()), "3.4M");
        assert_eq!(view.tick(Dim::Turns, 0.0), "1");
        // 文脈の長さ: 座標はそのまま。
        assert_eq!(view.tick(Dim::MaxContext, 61_000.0), "61k");
        assert_eq!(view.tick(Dim::MaxContext, 0.0), "0");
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
                actor: key,
                cost: 10_i64.pow(8 - u32::try_from(n).unwrap()),
                context: i64::try_from(n).unwrap() * 100,
                ..BASE
            })
            .collect();
        let view = View::new(&answer(&rows));
        assert_eq!(view.categories(Dim::Key), names);
        for (i, color) in PALETTE.iter().enumerate() {
            assert_eq!(view.color(Dim::Key, i), *color, "{i}");
        }
        assert_eq!(view.color(Dim::Key, 7), PALETTE[0]);
        // 数の欄: いちばん小さい点が低い方の端、いちばん大きい点が高い方の端。
        assert_eq!(view.color(Dim::MaxContext, 0), ramp(0.0));
        assert_eq!(view.color(Dim::MaxContext, 7), ramp(1.0));
        // 金額は log の座標の内の位置（$100 から $0.00001 → 下の端 $0.001 まで）。
        assert_eq!(view.color(Dim::Cost, 0), ramp(1.0));
        assert_eq!(view.color(Dim::Cost, 7), ramp(0.0));
        // 幅の無い欄（どの点も同じ値）は、真ん中。
        assert_eq!(view.color(Dim::Turns, 3), ramp(0.5));
    }

    #[test]
    fn 点の大きさは_幅の内の位置の半径_下と上の限りの内() {
        let a = answer(&[
            R {
                actor: "a",
                output: 10,
                ..BASE
            },
            R {
                actor: "b",
                output: 1000,
                ..BASE
            },
            R {
                actor: "c",
                output: 100_000,
                ..BASE
            },
        ]);
        let view = View::new(&a);
        assert_eq!(view.radius(Dim::OutputTokens, 0), RADIUS_MIN);
        // log の座標の真ん中。
        assert_eq!(view.radius(Dim::OutputTokens, 1), radius(0.5));
        assert_eq!(view.radius(Dim::OutputTokens, 2), RADIUS_MAX);
        // 幅の無い欄は、真ん中。
        assert_eq!(view.radius(Dim::Turns, 0), radius(0.5));
        for i in 0..3 {
            let r = view.radius(Dim::Time, i);
            assert!((RADIUS_MIN..=RADIUS_MAX).contains(&r), "{r}");
        }
    }

    #[test]
    fn 一回あたりの金額は_金額を回の数で割り_log_の下の端は_0_0001_ドル_回が無ければ字は線() {
        let a = answer(&[
            // $2 ÷ 10 回 = $0.2。
            R {
                actor: "a.1",
                cost: 2_000_000,
                turns: 10,
                ..BASE
            },
            // $0.0005 ÷ 1 回（安い model の 1 回。0.001 ドルより小さい）。
            R {
                actor: "b.1",
                cost: 500,
                ..BASE
            },
            // $0.00003 ÷ 1 回: 下の端（0.0001 ドル）に寄せる。
            R {
                actor: "c.1",
                cost: 30,
                ..BASE
            },
            // 回の数が 0 の点（castlist の行では起きない）: 値は無く、log の軸では下の端、等間隔の軸では 0。
            R {
                actor: "d.1",
                cost: 100,
                turns: 0,
                ..BASE
            },
        ]);
        let view = View::new(&a);
        assert_eq!(PER_RESPONSE_FLOOR, 0.0001);
        assert!(Dim::CostPerResponse.log() && Dim::CostPerResponse.money());
        close(view.value(Dim::CostPerResponse, 0), 0.2f64.log10());
        close(view.value(Dim::CostPerResponse, 1), 0.0005f64.log10());
        close(view.value(Dim::CostPerResponse, 2), -4.0);
        close(view.value(Dim::CostPerResponse, 3), -4.0);
        let linear = Axis::new(Dim::CostPerResponse, Spacing::Linear);
        close(view.value(linear, 0), 0.2);
        close(view.value(linear, 3), 0.0);
        // 点の字は小数 3 桁（0.001 ドルより小さければ 4 桁）。回が 0 なら「—」。
        assert_eq!(view.text(Dim::CostPerResponse, 0), "$0.200");
        assert_eq!(view.text(Dim::CostPerResponse, 1), "$0.0005");
        assert_eq!(view.text(Dim::CostPerResponse, 3), "—");
        // 目盛りの字: 0.001 ドルより下も読める（$0 にならない）。
        assert_eq!(view.tick(Dim::CostPerResponse, -4.0), "$0.0001");
        assert_eq!(
            view.tick(Dim::CostPerResponse, 0.0002f64.log10()),
            "$0.0002"
        );
        assert_eq!(
            view.tick(Dim::CostPerResponse, 0.0005f64.log10()),
            "$0.0005"
        );
        assert_eq!(view.tick(Dim::CostPerResponse, -1.0), "$0.1");
        assert_eq!(view.range(Dim::CostPerResponse), (-4.0, 0.2f64.log10()));
    }

    #[test]
    fn 金額の内訳の_log_の座標は_百万分の_1_ドルまで寄せずに置く() {
        let view = View::new(&answer(&[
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
        close(view.value(Dim::CacheReadCost, 0), 0.5f64.log10());
        // 1 µ$ はそのまま、0 は下の端（1 µ$）に寄せる。
        close(view.value(Dim::CacheWriteCost, 0), -6.0);
        close(view.value(Dim::OutputCost, 0), -6.0);
        close(view.value(Dim::InputCost, 0), (0.000_002f64).log10());
        close(view.value(Dim::InputCost, 1), -6.0);
        // 等間隔の軸は、ドルのまま。
        close(
            view.value(Axis::new(Dim::CacheReadCost, Spacing::Linear), 0),
            0.5,
        );
        assert_eq!(floor(Dim::CacheReadCost), MICRO_USD_FLOOR);
        assert_eq!(floor(Dim::Cost), COST_FLOOR);
        assert_eq!(floor(Dim::CacheReadTokens), COUNT_FLOOR);
    }

    #[test]
    fn 点の中身の字と_凡例の両端の字() {
        let a = answer(&[
            R {
                t: "2026-11-22T10:05:59Z",
                actor: "se.1",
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
                actor: "tpm.1",
                model: "m-small",
                cost: 1200,
                input: -1234,
                ..BASE
            },
            R {
                actor: "x.1",
                cost: 0,
                ..BASE
            },
        ]);
        let view = View::new(&a);
        assert_eq!(view.text(Dim::Time, 0), "2026-11-22 10:05");
        assert_eq!(view.text(Dim::Model, 0), "m-big");
        assert_eq!(view.text(Dim::Role, 0), "software-engineer");
        assert_eq!(view.text(Dim::Key, 0), "t-1");
        assert_eq!(view.text(Dim::Actor, 0), "se.1");
        assert_eq!(view.text(Dim::Agent, 0), "Explore");
        assert_eq!(view.text(Dim::Cost, 0), "$12.34");
        // 1 セントより小さい額は、4 桁まで。0 は $0.00。
        assert_eq!(view.text(Dim::Cost, 1), "$0.0012");
        assert_eq!(view.text(Dim::Cost, 2), "$0.00");
        // 金額の内訳: 1 セント以上は 2 桁、0.0001 ドル以上は 4 桁、その下は 6 桁（1 µ$）。0 は $0.00。
        assert_eq!(view.text(Dim::CacheReadCost, 0), "$0.000005");
        assert_eq!(view.text(Dim::CacheWriteCost, 0), "$0.0005");
        assert_eq!(view.text(Dim::OutputCost, 0), "$10.00");
        assert_eq!(view.text(Dim::InputCost, 0), "$2.34");
        assert_eq!(view.text(Dim::InputCost, 1), "$0.00");
        assert_eq!(view.text(Dim::InputTokens, 0), "1,234,567");
        assert_eq!(view.text(Dim::InputTokens, 1), "-1,234");
        assert_eq!(view.text(Dim::OutputTokens, 0), "999");
        assert_eq!(view.text(Dim::CacheReadTokens, 0), "0");
        assert_eq!(view.text(Dim::CacheWriteTokens, 0), "1,000");
        assert_eq!(view.text(Dim::Turns, 0), "3");
        assert_eq!(view.text(Dim::MaxContext, 0), "61,000");
        // 凡例の両端: カテゴリは並びの初めと終わりの名、ほかは幅の両端の目盛りの字。
        assert_eq!(view.ends(Dim::Model), ("m-big".to_owned(), "m1".to_owned()));
        assert_eq!(
            view.ends(Dim::Cost),
            ("$0.001".to_owned(), "$12".to_owned())
        );
        assert_eq!(
            view.ends(Dim::MaxContext),
            ("0".to_owned(), "61k".to_owned())
        );
        assert_eq!(
            view.ends(Dim::Time),
            ("11-22 10:05".to_owned(), "11-23 00:00".to_owned())
        );
    }

    /// 目盛りの座標と刻みを、刻みごとに分けて取る。
    fn marks_of(view: &View, dim: Dim, lo: f64, hi: f64) -> Vec<(f64, f64)> {
        let marks = view.marks(dim, lo, hi).expect("決まった所に置く欄");
        marks.iter().map(|m| (m.value, m.step)).collect()
    }

    #[test]
    fn カテゴリの軸の目盛りは_番号ちょうどの所だけ() {
        let view = View::new(&answer(&[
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
            marks_of(&view, Dim::Model, -0.7, 2.6),
            [(0.0, 1.0), (1.0, 1.0), (2.0, 1.0)]
        );
        // 寄せて、番号が 1 つだけ見えている時。
        assert_eq!(marks_of(&view, Dim::Model, 0.6, 1.4), [(1.0, 1.0)]);
    }

    #[test]
    fn 時刻の軸の目盛りは_utc_の切りのよい所_幅で刻みを替える() {
        let view = View::new(&answer(&[BASE]));
        let at = |t: &str| ms(t) as f64 / 1000.0;
        let (hour, day) = (3600.0, 86_400.0);
        // 7 日の幅: 太い線は 1 日ごと（UTC の 0 時）、細い線は 6 時間ごと（0 時は太い線だけ）。
        let marks = marks_of(
            &view,
            Dim::Time,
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
            Dim::Time,
            at("2026-11-22T00:00:00Z"),
            at("2026-11-23T00:00:00Z"),
        );
        assert_eq!(marks.iter().filter(|m| m.1 == 6.0 * hour).count(), 5);
        assert_eq!(marks.iter().filter(|m| m.1 == hour).count(), 20);
        // 31 日の幅: 太い線は週ごと（月曜の 0 時）、細い線は 1 日ごと。
        let marks = marks_of(
            &view,
            Dim::Time,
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
            Dim::Time,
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
        let view = View::new(&answer(&[BASE]));
        let at = |t: &str| ms(t) as f64 / 1000.0;
        // どれだけ引いても（幅を広げても）、目盛りを作りすぎない・終わる。
        for width in [1e9, 1e12, 1e15, 1e20, 1e300] {
            let n = view
                .marks(Dim::Time, -width, width)
                .map_or(0, |marks| marks.len());
            assert!(n <= MARKS_MAX, "幅 {width:e}: {n}");
        }
        assert_eq!(view.marks(Dim::Time, -f64::MAX, f64::MAX), None);
        assert_eq!(view.marks(Dim::Time, 0.0, f64::MAX), None);
        // 4 年の幅までは、月の初めに置く。
        let marks = view
            .marks(
                Dim::Time,
                at("2023-01-01T00:00:00Z"),
                at("2026-12-31T00:00:00Z"),
            )
            .expect("4 年までは置く");
        assert!(marks.len() <= MARKS_MAX, "{}", marks.len());
        // 1 時間より狭い幅は、置く所が無いので、図に任せる。
        assert_eq!(
            view.marks(
                Dim::Time,
                at("2026-11-22T10:01:00Z"),
                at("2026-11-22T10:31:00Z")
            ),
            None
        );
    }

    #[test]
    fn 等間隔の数の欄と_幅の無い時刻は_目盛りを図に任せる() {
        let view = View::new(&answer(&[BASE]));
        // log の欄は答える（下の log_marks の試験）。等間隔の数の欄（文脈の長さ）は、図の既定の刻みに任せる。
        assert!(view.marks(Dim::Cost, -3.0, 2.0).is_some());
        assert!(view.marks(Dim::Turns, 0.0, 2.0).is_some());
        assert_eq!(view.marks(Dim::MaxContext, 0.0, 200_000.0), None);
        // 幅が無い・逆さ・数でない時は、置かない（図に任せる）。
        assert_eq!(view.marks(Dim::Time, 5.0, 5.0), None);
        assert_eq!(view.marks(Dim::Time, 9.0, 1.0), None);
        assert_eq!(view.marks(Dim::Time, f64::NAN, 1.0), None);
        assert_eq!(view.marks(Dim::Model, f64::NEG_INFINITY, 1.0), None);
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
        let view = View::new(&answer(&[BASE]));
        let (lo, hi) = (-3.0, 2.0);
        let marks = view.marks(Dim::Cost, lo, hi).expect("log の欄は答える");
        assert_eq!(triples(&marks), triples(&log_marks(lo, hi).unwrap()));
        for m in &marks {
            assert_eq!(view.labelled(Dim::Cost, m.value, lo, hi), m.label, "{m:?}");
        }
        // 3 倍は、5 桁の幅では線も無いが、字を書かない所。1 桁より狭い幅なら書く。
        assert!(!view.labelled(Dim::Cost, 3f64.log10(), 0.0, 2.0));
        assert!(view.labelled(Dim::Cost, 3f64.log10(), 0.0, 0.9));
        // 図に任せる幅（2 倍から 2.5 倍）・等間隔の数・時刻の欄は、いつも書く。
        assert!(view.labelled(Dim::Cost, 0.35, 0.30, 0.40));
        assert!(view.labelled(Dim::MaxContext, 12_345.0, 0.0, 200_000.0));
        assert!(view.labelled(Dim::Time, 1.5, 0.0, 9.0));
    }

    #[test]
    fn 等間隔の刻み方は_値そのものを座標にし_0_も寄せず_幅も字も目盛りも刻み方ごと() {
        let view = View::new(&answer(&[
            R {
                actor: "a",
                cost: 20_000_000,
                turns: 0,
                ..BASE
            },
            R {
                actor: "b",
                cost: 0,
                turns: 40,
                ..BASE
            },
            R {
                actor: "c",
                cost: 500,
                turns: 3,
                ..BASE
            },
        ]));
        let linear = Axis::new(Dim::Cost, Spacing::Linear);
        let log = Axis::new(Dim::Cost, Spacing::Log);
        // 座標: 等間隔は USD そのまま（0 も $0.0005 も寄せない）。log は今と同じ（欄だけを渡すと log）。
        let costs: Vec<f64> = (0..3).map(|i| view.value(linear, i)).collect();
        assert_eq!(costs, [20.0, 0.0, 0.0005]);
        for i in 0..3 {
            assert_eq!(view.value(log, i), view.value(Dim::Cost, i));
        }
        assert_eq!(view.value(log, 1), COST_FLOOR.log10());
        // 幅は刻み方ごと（等間隔は 0 から 20、log は $0.001 の端から $20）。
        assert_eq!(view.range(linear), (0.0, 20.0));
        assert_eq!(view.range(log), (COST_FLOOR.log10(), 20f64.log10()));
        assert_eq!(view.range(Dim::Cost), view.range(log));
        // 回の数（既定は log）も等間隔にできる。0 は 0 の所。
        assert_eq!(
            view.range(Axis::new(Dim::Turns, Spacing::Linear)),
            (0.0, 40.0)
        );
        // 文脈の長さ（既定は等間隔）を log にすると、1 より小さい値は 1 の端に寄る。
        let context = Axis::new(Dim::MaxContext, Spacing::Log);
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
        let view = View::new(&answer(&[
            R {
                actor: "t-sf5x-swe.1",
                model: "claude-opus-5-5",
                role: "software-engineer",
                key: "AI-46",
                agent: "main",
                ..BASE
            },
            R {
                t: "2026-11-22T11:05:00Z",
                actor: "tpm",
                model: "claude-haiku-5-5",
                role: "tpm",
                key: "t-1",
                agent: "Explore",
                ..BASE
            },
        ]));
        let at = |model: &str| {
            (0..view.len())
                .find(|i| view.text(Dim::Model, *i) == model)
                .unwrap()
        };
        let (opus, haiku) = (at("claude-opus-5-5"), at("claude-haiku-5-5"));
        assert!(view.matches(opus, ""), "空の字は、みな合う");
        assert!(view.matches(haiku, ""));
        assert!(view.matches(opus, "OPUS"), "モデル・大文字");
        assert!(!view.matches(haiku, "opus"));
        assert!(view.matches(opus, "swe.1"), "席");
        assert!(view.matches(opus, "software"), "役割");
        assert!(view.matches(opus, "ai-46"), "課題");
        assert!(view.matches(haiku, "explore"), "手伝いの種類");
        assert!(!view.matches(opus, "explore"));
        assert!(!view.matches(opus, "nothing"));
        assert!(!view.matches(99, ""), "無い点は合わない");
    }

    #[test]
    fn 絞りは名を_1_度だけ引き_無しの印には合わず_日本語と前後の空白も見る() {
        let view = View::new(&answer(&[
            R {
                actor: "swe.1",
                model: "claude-opus-5-5",
                role: "software-engineer",
                key: "課題-七",
                agent: "main",
                ..BASE
            },
            R {
                t: "2026-11-28T09:00:00Z",
                actor: "（無し）",
                model: "claude-haiku-5-5",
                role: "（無し）",
                key: "（無し）",
                agent: "main",
                ..BASE
            },
        ]));
        let at = |model: &str| {
            (0..view.len())
                .find(|i| view.text(Dim::Model, *i) == model)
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
        assert_eq!(hits("main"), [true, true], "手伝いの種類");
        assert!(!view.matcher("x").hit(&view, 99), "無い点は合わない");
    }

    /// docs の最小の frame（CI の回。手がかりも鍵も束ねの枠も無い）。
    const MINIMAL: &str = include_str!("../../../docs/src/protocol/example-minimal.json");

    /// 手で組んだ frame（使用量でない源）: 時の枠 1 時間・鍵は repo と隠した走り手の id・金額（USD・下の端 $0.01・小数 2〜6 桁）・
    /// 回の数（整数）・1 回あたり（比・小数 3 桁）・分（小数 1 桁）・枝（latest）。主の量は金額。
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
            view.categories_of(repo),
            ["uraitakahito/hexascope", "uraitakahito/roster"]
        );
        // log の列: 下の端は書かれていなければ 1。
        assert_eq!(view.floor_of(minutes), 1.0);
        close(view.value_of(minutes, Spacing::Log, 0), 12.5f64.log10());
        close(view.value_of(minutes, Spacing::Linear, 1), 4.0);
        assert_eq!(view.range_of(minutes, Spacing::Linear), (4.0, 12.5));
        // 小数の桁の無い number の列は短い字。単位は字に付けない。
        assert_eq!(view.text_of(minutes, 1), "4");
        assert_eq!(view.tick_of(minutes, Spacing::Log, 3.0, f64::NAN), "1k");
        // Dim は列の id で引く口: frame に在る id の列だけを引ける。
        assert_eq!(view.column(Dim::Time), Some(0));
        assert_eq!(view.column(Dim::Cost), None);
        assert_eq!(view.text(Dim::Time, 0), "2026-12-01 09:00");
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
        assert_eq!(view.categories_of(repo), ["c", "a", "b"]);
        let order: Vec<f64> = (0..3)
            .map(|i| view.value_of(repo, Spacing::Log, i))
            .collect();
        assert_eq!(order, [1.0, 2.0, 0.0]);
        // 下の端は列の floor。log の軸では、それより小さい値を寄せる。等間隔では寄せない。
        assert_eq!(view.floor_of(cost), 0.01);
        close(view.value_of(cost, Spacing::Log, 0), 2f64.log10());
        close(view.value_of(cost, Spacing::Log, 1), -2.0);
        close(view.value_of(cost, Spacing::Linear, 1), 0.000_012_3);
        assert_eq!(view.range_of(cost, Spacing::Linear), (0.000_012_3, 3.0));
        // 字: 通貨 USD は `$`、小数は 2 桁から、値が小さい間は 2 桁ずつ 6 桁まで。
        assert_eq!(view.text_of(cost, 0), "$2.00");
        assert_eq!(view.text_of(cost, 1), "$0.000012");
        assert_eq!(view.text_of(cost, 2), "$3.00");
        // 小数の桁の無い integer の列は、3 桁ごとに区切る。
        assert_eq!(view.text_of(runs, 0), "4");
        assert_eq!(view.text_of(runs, 2), "1,000");
        // 比: 束ねた後に割る。分母が 0 の点は値が無く、字は「—」、log の軸では下の端、等間隔では 0。
        assert_eq!(view.text_of(per, 0), "$0.500");
        assert_eq!(view.text_of(per, 1), "—");
        assert_eq!(view.text_of(per, 2), "$0.003");
        close(view.value_of(per, Spacing::Log, 1), -3.0);
        assert_eq!(view.value_of(per, Spacing::Linear, 1), 0.0);
        // いつも 1 桁（max でまとめる）。値の無い点は「—」。
        assert_eq!(view.text_of(minutes, 0), "12.3");
        assert_eq!(view.text_of(minutes, 2), "—");
        // 目盛りの字: 通貨の印は符号の後。
        assert_eq!(view.tick_of(cost, Spacing::Log, 0.0, f64::NAN), "$1");
        assert_eq!(view.tick_of(cost, Spacing::Linear, -0.5, 0.5), "-$0.5");
        // 名の列の字と、時刻（束ねた行の遅い方）。
        assert_eq!(view.text_of(at("branch"), 0), "dev");
        assert_eq!(view.text(Dim::Time, 0), "2026-12-01 09:40");
        // Dim は id で列を引き、列の記述で書く（今の Dim::Cost の 4 桁の決まりでなく、この列の 6 桁）。
        assert_eq!(view.column(Dim::Cost), Some(cost));
        assert_eq!(view.text(Dim::Cost, 1), "$0.000012");
        assert_eq!(view.floor(Dim::Cost), 0.01);
    }

    #[test]
    fn frame_の絞りは隠した列を見ず_時の帯の棒は主の量を足す() {
        let view = View::from_frame(&runs());
        assert!(view.matches(0, "DEV"), "枝（latest の名の列）");
        assert!(!view.matches(1, "dev"));
        assert!(view.matches(2, "c"), "repo");
        assert!(!view.matches(0, "x1"), "隠した列の名には合わない");
        // 棒（1 時間ごと）: 主の量（金額）を 100 万分の 1 にして足す。
        let span =
            crate::timeline::Span::parse("2026-12-01T09:00:00Z", "2026-12-01T12:00:00Z").unwrap();
        let bars = view.bars(span);
        assert_eq!(bars.width_ms, 3_600_000);
        assert_eq!(bars.cost_micro_usd, [2_000_000, 3_000_012, 0]);
    }
}
