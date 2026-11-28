//! 画面の計算: `/api/rows` の答えの行をまとめて点にし、点を、図の上の座標・目盛りの字・色・大きさに写す。
//!
//! 画面（egui）を持たない純な計算。描くのは `crates/app`。
use crate::dim::Dim;
use crate::rows::Answer;

/// 行をまとめる時の、時の枠の長さ（秒）。10 分（UTC の分の十の位まで）。
pub const FRAME_SECONDS: i64 = 600;

/// log の軸で、これより小さい金額（USD。0 と負も）を寄せる下の端。
pub const COST_FLOOR: f64 = 0.001;

/// log の軸で、これより小さい数（トークン・回の数。0 と負も）を寄せる下の端。
pub const COUNT_FLOOR: f64 = 1.0;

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
    pub turns: i64,
    pub max_context: i64,
}

/// 行をまとめる。同じ席・同じ時の枠（[`FRAME_SECONDS`]）・同じモデル・同じ手伝いの種類の行を 1 つにし、数は足し、
/// `maxContext` は大きい方、時刻は遅い方（役割と課題は、その遅い方の行の物）を取る。並びは、鍵が初めて出た順。
/// 時刻を読めない行と、列の長さが足りない行は捨てる。
pub fn merge(answer: &Answer) -> Vec<Point> {
    let _ = answer;
    Vec::new()
}

/// 数を、短い字にする（`12k`・`3.4M`・`1.2B`。小数は 1 桁までで、`.0` は書かない。1 より小さい数は 3 桁まで）。
pub fn human(x: f64) -> String {
    let _ = x;
    String::new()
}

/// 連なる色（0 が低い方、1 が高い方。外は端に寄せる）。
pub fn ramp(t: f32) -> Rgb {
    let _ = t;
    [0, 0, 0]
}

/// 点の半径（0 が [`RADIUS_MIN`]、1 が [`RADIUS_MAX`]。外は端に寄せる）。
pub fn radius(t: f32) -> f32 {
    let _ = t;
    0.0
}

/// 答え 1 つぶんの、図への写し。
#[derive(Clone, Debug, Default)]
pub struct View {
    points: Vec<Point>,
}

impl View {
    /// 答えから作る（行をまとめ、カテゴリの並びを決める）。
    pub fn new(answer: &Answer) -> Self {
        let _ = answer;
        Self::default()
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

    /// カテゴリの欄の名（図の上の並び: その期間の金額の合計が大きい順。同じ額なら名の順）。カテゴリでない欄は空。
    pub fn categories(&self, dim: Dim) -> &[String] {
        let _ = dim;
        &[]
    }

    /// 点 `i` の、図の上の座標。時刻は UNIX の秒、カテゴリは並びの番号、log の欄（[`Dim::log`]）は log10
    /// （[`COST_FLOOR`]・[`COUNT_FLOOR`] より小さい値は、その端に寄せる）、ほかの数はそのまま。
    pub fn value(&self, dim: Dim, i: usize) -> f64 {
        let _ = (dim, i);
        0.0
    }

    /// 欄の座標の幅（下と上）。カテゴリは `-0.5` から `数 - 0.5`。ほかは点の座標の小さい方と大きい方で、
    /// 幅が無ければ（点が 1 つ・どれも同じ値）上下に 0.5 ずつ広げる。点が無ければ 0 から 1。
    pub fn range(&self, dim: Dim) -> (f64, f64) {
        let _ = dim;
        (0.0, 0.0)
    }

    /// 軸の目盛りの字（`v` は図の上の座標）。カテゴリは名（番号ちょうどの所だけ）、時刻は `MM-DD HH:MM`（UTC）、
    /// 金額は `$1.2k` の形、数は `12k`・`3.4M` の形。
    pub fn tick(&self, dim: Dim, v: f64) -> String {
        let _ = (dim, v);
        String::new()
    }

    /// 凡例の両端の字（下と上）。カテゴリは並びの初めと終わりの名、ほかは幅の両端の目盛りの字。
    pub fn ends(&self, dim: Dim) -> (String, String) {
        let _ = dim;
        (String::new(), String::new())
    }

    /// 点 `i` の、欄の中身の字（点に指を乗せた時に出す）。カテゴリは名、時刻は `YYYY-MM-DD HH:MM`（UTC）、
    /// 金額は `$12.34`（1 セントより小さければ 4 桁まで）、数は 3 桁ごとに `,` を入れた字。
    pub fn text(&self, dim: Dim, i: usize) -> String {
        let _ = (dim, i);
        String::new()
    }

    /// 点 `i` の色。カテゴリの欄は [`PALETTE`]（並びの順）、ほかは [`ramp`]（欄の幅の内の位置）。
    pub fn color(&self, dim: Dim, i: usize) -> Rgb {
        let _ = (dim, i);
        [0, 0, 0]
    }

    /// 点 `i` の半径（[`radius`]。欄の幅の内の位置）。
    pub fn radius(&self, dim: Dim, i: usize) -> f32 {
        let _ = (dim, i);
        0.0
    }
}
