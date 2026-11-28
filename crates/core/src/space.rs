//! 3D の空間の計算: 目（向きと距離）と、その行列・点を画面の位置と深さに写す・指に近い点を選ぶ・
//! 欄の割り当てから点の 3D の位置を作る・軸の「欄の座標 → 箱の中の位置」の写しと、目盛りの字の間引き。
//!
//! 画面（egui）を持たない純な計算。async でなく、外に触らず、どの入力でも panic しない。描くのは `crates/app`。
//!
//! 空間の向き: x は横、y は奥、z は高さ。点は、箱（x・y は −1〜+1、z は ±[`EXTENT`] の 3 つ目）の内に置く。
use crate::dim::Dim;
use crate::view::View;

/// 箱の、軸ごとの半分の幅（x・y・z）。高さを低めにした比は、試しの箱（1.35・1.35・0.95）と同じ。
pub const EXTENT: [f32; 3] = [1.0, 1.0, 0.7];

/// 遠近の強さ（画面の短い辺の半分を 1 とした時の、目からの距離 1 の所の 1 の長さ）。既定の目で、
/// 箱の角がどれも、縦横どちらの向きの枠にも収まる値。
pub const FOCAL: f32 = 3.0;

/// 写す深さの手前の限り。これより目に近い点（目の後ろの点も）は写らない。
pub const NEAR: f32 = 0.5;

/// 写す深さの奥の限り（深さの buffer の幅）。いちばん遠い目（[`DISTANCE_MAX`]）から見た、箱のいちばん遠い角より奥。
pub const FAR: f32 = 30.0;

/// 高さの角の下の限り（ラジアン）。少し下から見上げる所まで。それより下は、床の下から覗くことになり、軸の字が箱に隠れる。
pub const PITCH_MIN: f32 = -0.3;

/// 高さの角の上の限り（ラジアン）。真上（π/2 ≒ 1.571）を越えると上下が逆さに見えるので、その手前で止める。
pub const PITCH_MAX: f32 = 1.45;

/// 目の距離の近い方の限り。箱を包む球の半径（√(1 + 1 + 0.7²) ≒ 1.58）に [`NEAR`] を足した 2.08 より外。
/// これより寄せても、箱の中の点が [`NEAR`] の手前に入らない（どの点も写り続ける）。
pub const DISTANCE_MIN: f32 = 2.1;

/// 目の距離の遠い方の限り。これより遠いと、箱が画面の高さの 1 割ほどになり、点を見分けられない。
pub const DISTANCE_MAX: f32 = 16.0;

/// 横に引いた 1 点あたりの、水平の角の回り（ラジアン）。800 点ほど引くと 1 回り。
pub const TURN_PER_POINT: f32 = 0.008;

/// 縦に引いた 1 点あたりの、高さの角の変わり（ラジアン）。横より少し鈍くし、上下に回しすぎない。
pub const TILT_PER_POINT: f32 = 0.006;

/// 輪の 1 点あたりの寄り（距離の log の変わり）。輪の 1 刻み（50 点ほど）で 7% ほど寄る。
pub const ZOOM_PER_POINT: f32 = 0.0015;

/// 指で点を選ぶ時の、点の半径の外の遊び（画面の点の単位。指の揺れの分）。
pub const PICK_SLACK: f32 = 4.0;

/// カテゴリの欄の散らしの幅（番号の幅 1 に対して）。番号の周り ±0.3 に散らし、隣の番号の点と混ざらない。
pub const SPREAD: f64 = 0.6;

/// 目盛りの字の枠に足す余白（画面の点の単位。上下左右に）。字と字がくっついて読めなくならない分。
pub const LABEL_GAP: f32 = 4.0;

/// 既定の目の向きと距離（試しの目と同じ。箱がまるごと写る）。
const DEFAULT_YAW: f32 = -0.62;
const DEFAULT_PITCH: f32 = 0.42;
const DEFAULT_DISTANCE: f32 = 6.6;

/// 描く枠（画面の点の単位。`min` が左上、`max` が右下。y は下向き）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl Rect {
    pub fn new(min: [f32; 2], max: [f32; 2]) -> Self {
        Self { min, max }
    }

    pub fn width(&self) -> f32 {
        0.0
    }

    pub fn height(&self) -> f32 {
        0.0
    }

    pub fn center(&self) -> [f32; 2] {
        [0.0, 0.0]
    }

    /// 縦横の比（幅 / 高さ）。
    pub fn aspect(&self) -> f32 {
        1.0
    }
}

/// 目の行列（行ごと。見る行列と遠近の行列を合わせた物）。点 `p` の写しは `行列 × (p, 1)`。
/// CPU の写し（[`project`]）と GPU の shader が同じ物を使う。
pub type Matrix = [[f32; 4]; 4];

/// 目: 箱の中心の周りを回る。向き（水平の角・高さの角）と距離。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl Default for Eye {
    fn default() -> Self {
        Self::new(DEFAULT_YAW, DEFAULT_PITCH, DEFAULT_DISTANCE)
    }
}

impl Eye {
    /// 向きと距離から作る。
    pub fn new(yaw: f32, pitch: f32, distance: f32) -> Self {
        Self {
            yaw,
            pitch,
            distance,
        }
    }

    /// 水平の角（ラジアン）。
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// 高さの角（ラジアン）。
    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    /// 箱の中心からの距離。
    pub fn distance(&self) -> f32 {
        self.distance
    }

    /// 引いた量（画面の点の単位。右と下が正）で回す。
    pub fn drag(&mut self, dx: f32, dy: f32) {
        let _ = (dx, dy);
    }

    /// 輪の量（画面の点の単位。上へ回すと正で、寄る）と、つまみの比（1 で変わらず、1 より大きいと寄る）で、距離を変える。
    pub fn zoom(&mut self, scroll: f32, pinch: f32) {
        let _ = (scroll, pinch);
    }

    /// 目の行列（`aspect` は描く枠の幅 / 高さ）。
    pub fn matrix(&self, aspect: f32) -> Matrix {
        let _ = aspect;
        [[0.0; 4]; 4]
    }

    /// 点の画面の上の半径。`radius` は、目の距離の所に在る時の半径で、遠い点ほど小さく描く。
    pub fn apparent(&self, radius: f32, depth: f32) -> f32 {
        let _ = depth;
        radius
    }
}

/// 写した点: 描く枠の中の位置と、目からの深さ。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub depth: f32,
}

/// 3D の点 `p` を、描く枠 `rect` の中の位置と深さに写す。目の後ろと [`NEAR`] の手前の点、数でない点は写らない。
pub fn project(m: &Matrix, p: [f32; 3], rect: Rect) -> Option<Spot> {
    let _ = (m, p, rect);
    None
}

/// 指の所 `at` に近い点の番号。点ごとの半径（`radii`。目の距離の所での画面の半径）に [`PICK_SLACK`] を足した内に
/// 指が在る点のうち、目に近い点。どれも当たらなければ `None`。点を 1 度ずつ写す（指が動いた時だけ呼ぶ）。
pub fn pick(
    eye: &Eye,
    rect: Rect,
    points: &[[f32; 3]],
    radii: &[f32],
    at: [f32; 2],
) -> Option<usize> {
    let _ = (eye, rect, points, radii, at);
    None
}

/// 欄の割り当て（3 つの軸）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axes {
    pub x: Dim,
    pub y: Dim,
    pub z: Dim,
}

impl Axes {
    /// x・y・z の順の欄。
    pub fn dims(&self) -> [Dim; 3] {
        [self.x, self.y, self.z]
    }
}

/// 軸 1 本の、欄の座標 → 箱の中の位置の写し。`lo` が `-extent`、`hi` が `+extent` に当たる。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub lo: f64,
    pub hi: f64,
    pub extent: f32,
}

impl Scale {
    /// 欄の座標 `v` の、箱の中の位置。
    pub fn at(&self, v: f64) -> f32 {
        let _ = v;
        0.0
    }
}

/// 3 つの軸の写し（[`View::range`] の幅を、箱の幅に合わせる）。
pub fn scales(view: &View, axes: Axes) -> [Scale; 3] {
    let _ = (view, axes);
    [Scale {
        lo: 0.0,
        hi: 1.0,
        extent: 1.0,
    }; 3]
}

/// 点 `i` の、軸 `axis`（0・1・2）でのカテゴリの散らし（番号の単位。±[`SPREAD`] / 2 の内）。
/// 点のまとめの鍵の字（席の名・10 分の枠・モデル名・手伝いの種類の名）と軸から決まり、点の並びの位置には因らない。
pub fn spread(view: &View, i: usize, axis: usize) -> f64 {
    let _ = (view, i, axis);
    0.0
}

/// 点ごとの 3D の位置（箱の内）。カテゴリの欄は、番号の位置の周りに [`spread`] だけ散らす。
pub fn positions(view: &View, axes: Axes) -> Vec<[f32; 3]> {
    let _ = (view, axes);
    Vec::new()
}

/// 軸の目盛り 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    /// 欄の座標。
    pub value: f64,
    /// 箱の中の位置（その軸の上）。
    pub at: f32,
    /// 字。
    pub text: String,
    /// 字を残す順の優先（大きいほど先に残す）。
    pub priority: f64,
}

/// 軸 1 本の目盛り（欄の座標の順）。カテゴリと時刻は [`View::marks`] の所、ほかの数は切りのよい所。字は [`View::tick`]。
pub fn ticks(view: &View, dim: Dim, scale: Scale) -> Vec<Tick> {
    let _ = (view, dim, scale);
    Vec::new()
}

/// 目盛りの字 1 つの、画面の上の置き所（画面が量って渡す）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    /// 字の枠の中心（写らない目盛りは `None`）。
    pub at: Option<[f32; 2]>,
    /// 字の幅と高さ。
    pub size: [f32; 2],
    /// 残す順の優先（大きいほど先。同じなら番号の小さい方が先）。
    pub priority: f64,
}

/// 字を描く目盛りの番号（小さい順）。優先の順に見て、描く枠の外の字と、前に残した字の枠（[`LABEL_GAP`] の余白を足した物）に
/// 重なる字は描かない。線は別に描くので、ここでは線の数に触らない。
pub fn labels(items: &[Label], rect: Rect) -> Vec<usize> {
    let _ = (items, rect);
    Vec::new()
}
