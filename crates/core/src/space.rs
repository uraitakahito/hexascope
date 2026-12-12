//! 3D の空間の計算: 目（向きと距離）と、その行列・点を画面の位置と深さに写す・指に近い点を選ぶ・
//! 欄の割り当てから点の 3D の位置を作る・軸の「欄の座標 → 箱の中の位置」の写しと、目盛りの字の間引き。
//!
//! 画面（egui）を持たない純な計算。async でなく、外に触らず、どの入力でも panic しない。描くのは `crates/app`。
//!
//! 空間の向き: x は横、y は奥、z は高さ。点は、箱（x・y は −1〜+1、z は ±[`EXTENT`] の 3 つ目）の内に置く。
use crate::dim::{Axis, Kind};
use crate::view::{AxisRef, View};

/// 箱の、軸ごとの半分の幅（x・y・z）。高さを低めにした比は、試しの箱（1.35・1.35・0.95）と同じ。
pub const EXTENT: [f32; 3] = [1.0, 1.0, 0.7];

/// 原点: 3 本の軸が始まる箱の角（どの軸も、欄の幅のいちばん小さい端 [`Scale::lo`] が写る所）。値 0 の所ではない
/// （幅は点の値の最小〜最大で、名の欄と log の欄には 0 が無い）。画面は、ここに印を置き、ここから軸の矢を出す。
pub const ORIGIN: [f32; 3] = [-EXTENT[0], -EXTENT[1], -EXTENT[2]];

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
        self.max[0] - self.min[0]
    }

    pub fn height(&self) -> f32 {
        self.max[1] - self.min[1]
    }

    pub fn center(&self) -> [f32; 2] {
        [
            (self.min[0] + self.max[0]) / 2.0,
            (self.min[1] + self.max[1]) / 2.0,
        ]
    }

    /// 縦横の比（幅 / 高さ）。幅か高さが 0 より大きい数でない枠は 1。
    pub fn aspect(&self) -> f32 {
        let (w, h) = (self.width(), self.height());
        let usable = |v: f32| v.is_finite() && v > 0.0;
        if usable(w) && usable(h) && usable(w / h) {
            w / h
        } else {
            1.0
        }
    }

    /// 点が枠の内（端を含む）に在るか。
    fn contains(&self, p: [f32; 2]) -> bool {
        (self.min[0]..=self.max[0]).contains(&p[0]) && (self.min[1]..=self.max[1]).contains(&p[1])
    }
}

/// 目の行列（行ごと。見る行列と遠近の行列を合わせた物）。点 `p` の写しは `行列 × (p, 1)` で、
/// 1・2 行目が画面の横と縦（−1〜+1 が描く枠の端）、3 行目が深さの buffer の値（[`NEAR`] で 0、[`FAR`] で 1）の `w` 倍、
/// 4 行目が `w`（目からの深さ）。CPU の写し（[`project`]）と GPU の shader が同じ物を使う。
/// WGSL の `mat4x4<f32>` は列ごとに読むので、この配列をそのまま渡した時は、shader で `vec4(p, 1.0) * m` と書く。
pub type Matrix = [[f32; 4]; 4];

/// 水平の角を −π〜+π の内に戻す（回し続けても、数が大きくなって精度を失わない）。
fn wrap(yaw: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    if yaw.abs() <= PI {
        yaw
    } else {
        (yaw + PI).rem_euclid(TAU) - PI
    }
}

/// 目: 箱の中心の周りを回る。向き（水平の角・高さの角）と距離。値はいつも限りの内に在る（作る時と動かす時に入れる）。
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
    /// 向きと距離から作る。高さの角と距離は限りの内に入れ、数でない値（無限も）は既定の値にする。
    pub fn new(yaw: f32, pitch: f32, distance: f32) -> Self {
        let or = |v: f32, default: f32| if v.is_finite() { v } else { default };
        Self {
            yaw: wrap(or(yaw, DEFAULT_YAW)),
            pitch: or(pitch, DEFAULT_PITCH).clamp(PITCH_MIN, PITCH_MAX),
            distance: or(distance, DEFAULT_DISTANCE).clamp(DISTANCE_MIN, DISTANCE_MAX),
        }
    }

    /// 水平の角（ラジアン）。
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// 高さの角（ラジアン。正は上から見下ろす）。
    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    /// 箱の中心からの距離。
    pub fn distance(&self) -> f32 {
        self.distance
    }

    /// 引いた量（画面の点の単位。右と下が正）で回す。箱を掴んで回す向き: 右へ引くと手前の面が右へ動き、
    /// 下へ引くと上の面が手前へ倒れて、上から見下ろす向きになる。数でない量では動かない。
    pub fn drag(&mut self, dx: f32, dy: f32) {
        if !(dx.is_finite() && dy.is_finite()) {
            return;
        }
        self.yaw = wrap(self.yaw + dx * TURN_PER_POINT);
        self.pitch = (self.pitch + dy * TILT_PER_POINT).clamp(PITCH_MIN, PITCH_MAX);
    }

    /// 輪の量（画面の点の単位。上へ回すと正で、寄る）と、つまみの比（1 で変わらず、1 より大きいと寄る）で、距離を変える。
    /// 輪は距離の log を動かすので、同じ量を戻すと元の距離に戻る。数でない量と、0 より大きくないつまみの比では動かない。
    pub fn zoom(&mut self, scroll: f32, pinch: f32) {
        if !(scroll.is_finite() && pinch.is_finite() && pinch > 0.0) {
            return;
        }
        let distance = self.distance * (-scroll * ZOOM_PER_POINT).exp() / pinch;
        if !distance.is_nan() {
            self.distance = distance.clamp(DISTANCE_MIN, DISTANCE_MAX);
        }
    }

    /// 目の行列（`aspect` は描く枠の幅 / 高さ。0 より大きい数でなければ 1）。横長の枠では縦に、縦長の枠では横に
    /// [`FOCAL`] を当て、どちらの向きの枠でも箱が収まるようにする。
    pub fn matrix(&self, aspect: f32) -> Matrix {
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            1.0
        };
        // とても細長い枠でも、数を返し続ける（0 に近い値と大きい値を止める）。
        let aspect = aspect.clamp(1e-3, 1e3);
        let (fx, fy) = (FOCAL / aspect.max(1.0), FOCAL * aspect.min(1.0));
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        // 画面の右・上と、目から箱の中心へ向かう向き（どれも長さ 1 で、互いに直角）。
        let right = [cy, -sy, 0.0];
        let up = [sp * sy, sp * cy, cp];
        let forward = [cp * sy, cp * cy, -sp];
        // 深さの buffer の値を、NEAR で 0・FAR で 1 にする係数。
        let (a, b) = (FAR / (FAR - NEAR), -FAR * NEAR / (FAR - NEAR));
        [
            [fx * right[0], fx * right[1], fx * right[2], 0.0],
            [fy * up[0], fy * up[1], fy * up[2], 0.0],
            [
                a * forward[0],
                a * forward[1],
                a * forward[2],
                a * self.distance + b,
            ],
            [forward[0], forward[1], forward[2], self.distance],
        ]
    }

    /// 点の画面の上の半径。`radius` は、目の距離の所に在る時の半径で、遠い点ほど小さく描く。
    /// 数でない半径は 0、[`NEAR`] より手前の深さ（数でない深さも）は [`NEAR`] の所として見る。
    pub fn apparent(&self, radius: f32, depth: f32) -> f32 {
        if !radius.is_finite() {
            return 0.0;
        }
        radius * self.distance / depth.max(NEAR)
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
    let row = |r: &[f32; 4]| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3];
    let depth = row(&m[3]);
    // 数でない深さも、ここで落ちる（比べが偽になる）。
    if !(depth >= NEAR && depth.is_finite()) {
        return None;
    }
    let c = rect.center();
    let x = c[0] + row(&m[0]) / depth * rect.width() / 2.0;
    let y = c[1] - row(&m[1]) / depth * rect.height() / 2.0;
    (x.is_finite() && y.is_finite()).then_some(Spot { x, y, depth })
}

/// 指の所 `at` に近い点の番号。当たりは 2 段で見る:
/// 1. 指が、点の描いた円（半径。`radii` は目の距離の所での画面の半径で、[`Eye::apparent`] で遠近を掛ける）の内に在る点
///    （指の下を覆っている点）。在れば、その中で目に近い点。
/// 2. 1 が無い時だけ、円に [`PICK_SLACK`] を足した内に指が在る点の中で、目に近い点（指の揺れの分）。
///
/// 遊びの内に在るだけの手前の点を、指の下に描かれている点より先に選ばないため（点が混んだ所で、乗せた点と違う点を出さない）。
/// どれも当たらなければ `None`。半径の数が足りない点と、数でない半径は、半径 0 として見る。点を 1 度ずつ写す（指が動いた時だけ呼ぶ）。
pub fn pick(
    eye: &Eye,
    rect: Rect,
    points: &[[f32; 3]],
    radii: &[f32],
    at: [f32; 2],
) -> Option<usize> {
    pick_by(eye, rect, points, radii, at, |_| true)
}

/// [`pick`] と同じ決まりで、`keep` が真の番号の点だけから選ぶ（時の窓の外の点を、指で選ばない）。
pub fn pick_by(
    eye: &Eye,
    rect: Rect,
    points: &[[f32; 3]],
    radii: &[f32],
    at: [f32; 2],
    keep: impl Fn(usize) -> bool,
) -> Option<usize> {
    let m = eye.matrix(rect.aspect());
    // （番号, 深さ）: 指の下を覆う点と、遊びの内の点。
    let mut under: Option<(usize, f32)> = None;
    let mut slack: Option<(usize, f32)> = None;
    let closer = |best: Option<(usize, f32)>, depth: f32| best.is_none_or(|(_, d)| depth < d);
    for (i, p) in points.iter().enumerate() {
        if !keep(i) {
            continue;
        }
        let Some(s) = project(&m, *p, rect) else {
            continue;
        };
        let r = radii.get(i).copied().unwrap_or(0.0);
        let r = if r.is_finite() { r.max(0.0) } else { 0.0 };
        let drawn = eye.apparent(r, s.depth);
        // 数でない指では、比べが偽になって選ばない。
        let gap = (at[0] - s.x).hypot(at[1] - s.y);
        if gap <= drawn {
            if closer(under, s.depth) {
                under = Some((i, s.depth));
            }
        } else if gap <= drawn + PICK_SLACK && closer(slack, s.depth) {
            slack = Some((i, s.depth));
        }
    }
    under.or(slack).map(|(i, _)| i)
}

/// 欄の割り当て（3 つの軸。軸ごとに列と刻み方）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axes {
    pub x: Axis,
    pub y: Axis,
    pub z: Axis,
}

impl Axes {
    /// x・y・z の順の軸。
    pub fn axes(&self) -> [Axis; 3] {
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
    /// 欄の座標 `v` の、箱の中の位置。幅の外は壁に寄せる。数でない値と、幅の無い（逆さ・数でない）写しは真ん中（0）。
    pub fn at(&self, v: f64) -> f32 {
        if !(self.lo.is_finite() && self.hi.is_finite() && self.lo < self.hi) {
            return 0.0;
        }
        let t = (v - self.lo) / (self.hi - self.lo);
        if t.is_nan() {
            return 0.0;
        }
        // 0 から 1 の内に寄せた値。図の位置なので f32 で足りる。
        let at = (t.clamp(0.0, 1.0) * 2.0 - 1.0) as f32 * self.extent;
        if at.is_finite() { at } else { 0.0 }
    }
}

/// 3 つの軸の写し（[`View::range`] の幅を、箱の幅 [`EXTENT`] に合わせる）。
pub fn scales(view: &View, axes: Axes) -> [Scale; 3] {
    scales_in(view, axes, EXTENT)
}

/// 3 つの軸の写し（[`View::range`] の幅を、箱の半分の幅 `edges`（[`edges`] が決める）に合わせる）。
pub fn scales_in(view: &View, axes: Axes, edges: [f32; 3]) -> [Scale; 3] {
    let axes = axes.axes();
    [0, 1, 2].map(|k| {
        let (lo, hi) = view.range(axes[k]);
        Scale {
            lo,
            hi,
            extent: edges[k],
        }
    })
}

/// 箱の半分の幅の、短い方の限り。人が潰れる軸をそろえた時も、図の上で 1〜2 点の厚みを残す（回しても読めなくならない）。
pub const EDGE_MIN: f32 = 0.02;

/// 箱の半分の幅（x・y・z）。そろえた軸（`on` が真の軸。[`crate::align::effective`] の答え）は、1 単位（log は 1 桁）が
/// 同じ長さになるよう、1 つの倍率 × 座標の幅にする。倍率は、そろえた軸の「今の辺（[`EXTENT`]）÷ 座標の幅」のいちばん
/// 小さい物なので、どの辺も [`EXTENT`] を越えない（目の限り [`DISTANCE_MIN`]・[`FOCAL`] は、今の箱で選んだ値のため）。
/// そろえた軸が 2 本に満たない・幅が量れない時は、[`EXTENT`] のまま。辺は [`EDGE_MIN`] より短くしない。
pub fn edges(view: &View, axes: Axes, on: [bool; 3]) -> [f32; 3] {
    let axes = axes.axes();
    let widths = [0, 1, 2].map(|k| crate::align::width(view, axes[k]));
    let chosen: Vec<usize> = (0..3).filter(|&k| on[k] && widths[k] > 0.0).collect();
    if chosen.len() < 2 {
        return EXTENT;
    }
    let factor = chosen
        .iter()
        .map(|&k| f64::from(EXTENT[k]) / widths[k])
        .fold(f64::INFINITY, f64::min);
    [0, 1, 2].map(|k| {
        if chosen.contains(&k) {
            ((factor * widths[k]) as f32).clamp(EDGE_MIN, EXTENT[k])
        } else {
            EXTENT[k]
        }
    })
}

/// 箱の半分の幅 `edges` の時の原点（[`ORIGIN`] と同じ角）。
pub fn origin(edges: [f32; 3]) -> [f32; 3] {
    edges.map(|e| -e)
}

/// 字の並びの、版で替わらない hash（FNV-1a 64）。std の `Hash` は版や process で替わりうるので使わない。
fn fnv1a(bytes: impl IntoIterator<Item = u8>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// hash の値の、どの bit も混ぜる（FNV-1a の下の bit は偏るので、0〜1 の値にする前に掛ける。splitmix64 の終わりの段）。
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// 点 `i` の、軸 `axis`（0・1・2）でのカテゴリの散らし（番号の単位。±[`SPREAD`] / 2 の内）。無い点・無い軸は 0。
///
/// 点のまとめの鍵（[`View::key`]: 時刻の列の枠と、`key` の印の列（隠した列も含む）の値の字。表への番号でなく名そのもの）と
/// 軸の印から決まる。だから、鍵の違う点は、同じカテゴリでも（時刻の列の無い frame でも）散らしが違う。
/// 点の並びの位置や表の番号には因らないので、読み直しで行が増えても、散らし（番号の周りのずれ）は替わらない。
/// ただし箱の中の位置そのものは、答えに依って動きうる（カテゴリの並びは主の量の大きい順で、順が入れ替われば帯ごと動き、
/// 名が増えれば軸の幅が替わる。数の欄は、新しい最大の値で幅が替わる）。
pub fn spread(view: &View, i: usize, axis: usize) -> f64 {
    let Ok(axis) = u8::try_from(axis) else {
        return 0.0;
    };
    if axis >= 3 {
        return 0.0;
    }
    let Some(key) = view.key(i) else {
        return 0.0;
    };
    // 枠の有無の印と、名と名の間に 0xFF（UTF-8 の字に出ない byte）を挟み、名の切れ目を違えた鍵が同じ並びにならないようにする。
    let mut bytes = vec![axis, 0xff, u8::from(key.slot.is_some())];
    bytes.extend(key.slot.into_iter().flat_map(i64::to_le_bytes));
    for name in &key.names {
        bytes.push(0xff);
        bytes.extend(name.bytes());
    }
    // 上の 53 bit を、0 から 1 の手前の値にする（f64 の仮数に収まる）。
    let u = (mix(fnv1a(bytes)) >> 11) as f64 / (1u64 << 53) as f64;
    (u - 0.5) * SPREAD
}

/// 点ごとの 3D の位置（箱の内）。数の欄は [`View::value`] の座標（log の欄は log）を幅に合わせ、
/// カテゴリの欄は、番号の位置の周りに [`spread`] だけ散らす。
pub fn positions(view: &View, axes: Axes) -> Vec<[f32; 3]> {
    positions_in(view, axes, EXTENT)
}

/// [`positions`] の、箱の半分の幅が `edges` の時。
pub fn positions_in(view: &View, axes: Axes, edges: [f32; 3]) -> Vec<[f32; 3]> {
    let s = scales_in(view, axes, edges);
    let axes = axes.axes();
    (0..view.len())
        .map(|i| {
            [0, 1, 2].map(|k| {
                let mut v = view.value(axes[k], i);
                if view.kind(axes[k].column) == Some(Kind::Category) {
                    v += spread(view, i, k);
                }
                s[k].at(v)
            })
        })
        .collect()
}

/// 区画の帯と境の線を描く、区画 1 つの画面の上の長さの下限（画面の点の単位）。これより短い区画の軸は、帯も境も描かない
/// （名が数十〜数百ある軸では、帯が細かい縞になって読みの邪魔になる。目盛りの字を間引くのと同じ考え）。
pub const BAND_MIN: f32 = 6.0;

/// カテゴリの区画 1 つ（番号の座標）。番号 `i` の名の区画は `[i − 0.5, i + 0.5]` で、[`spread`] の散らしはこの内に収まる。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub lo: f64,
    pub hi: f64,
    /// 塗る区画か（番号が偶数の区画を塗り、奇数は塗らない。交互の帯）。
    pub fill: bool,
}

/// カテゴリの軸 1 本の、区画と境の線（どれも番号の座標）。
#[derive(Clone, Debug, PartialEq)]
pub struct Bands {
    /// 名ごとの区画（番号の順）。
    pub cells: Vec<Cell>,
    /// 区画の境の所（`i + 0.5`。軸の両端は除く）。
    pub dividers: Vec<f64>,
}

/// 軸 1 本の区画と境の線。カテゴリでない欄と、名の無い欄は無し。
pub fn bands(view: &View, axis: impl AxisRef) -> Option<Bands> {
    let axis = view.axis(axis);
    if view.kind(axis.column) != Some(Kind::Category) {
        return None;
    }
    let n = view.categories(axis.column).len();
    if n == 0 {
        return None;
    }
    let cells = (0..n)
        .map(|i| {
            let at = i as f64;
            Cell {
                lo: at - 0.5,
                hi: at + 0.5,
                fill: i % 2 == 0,
            }
        })
        .collect();
    let dividers = (1..n).map(|i| i as f64 - 0.5).collect();
    Some(Bands { cells, dividers })
}

/// 帯を描く面（3D の、床と 2 枚の奥の壁）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plane {
    /// 床（x と y が張る面）。
    Floor,
    /// x に沿う奥の壁（x と z が張る面）。
    WallX,
    /// y に沿う奥の壁（y と z が張る面）。
    WallY,
}

/// 面 `plane` で帯を塗る軸（0・1・2）。`banded` は、軸ごとに帯を描くか（[`banded`] の答え）。
/// 面ごとに塗るのは 1 本だけ（2 本を同じ面に塗ると市松になり、どちらの区画か読めない）: 床は x、x に描かなければ y。
/// x に沿う壁は x、でなければ z。y に沿う壁は y、でなければ z。どれも描かなければ無し。
/// 境の線は塗る軸に依らず、帯を描く軸で、その面を張る物にはみな引く（画面が決める）。
pub fn painted(plane: Plane, banded: [bool; 3]) -> Option<usize> {
    let order = match plane {
        Plane::Floor => [0, 1],
        Plane::WallX => [0, 2],
        Plane::WallY => [1, 2],
    };
    order.into_iter().find(|&k| banded[k])
}

/// 3D の軸 `k`（0・1・2）の区画 1 つの、画面の上の長さ（画面の点の単位）。箱の中心を通る軸の向きの線分（長さは辺の 2 倍
/// `2 × edges[k]`）を、既定の目（[`Eye::default`]）と描く枠 `rect` で写した長さを、名の数 `n` で割る。
/// 今の目でなく既定の目で量るので、回しても寄っても替わらない（閾の近くで帯が点いたり消えたりしない）。
/// 写らない・名の無い時は 0。
pub fn cell_length(edges: [f32; 3], k: usize, n: usize, rect: Rect) -> f32 {
    if k >= 3 || n == 0 || !(rect.width() > 0.0 && rect.height() > 0.0) {
        return 0.0;
    }
    let m = Eye::default().matrix(rect.aspect());
    let end = |sign: f32| {
        let mut p = [0.0; 3];
        p[k] = sign * edges[k];
        project(&m, p, rect)
    };
    let (Some(from), Some(to)) = (end(-1.0), end(1.0)) else {
        return 0.0;
    };
    let length = (to.x - from.x).hypot(to.y - from.y) / n as f32;
    if length.is_finite() { length } else { 0.0 }
}

/// 3D の軸ごとに、帯と境の線を描くか: カテゴリの欄で、区画 1 つの長さ（[`cell_length`]）が [`BAND_MIN`] 以上の軸。
pub fn banded(view: &View, axes: Axes, edges: [f32; 3], rect: Rect) -> [bool; 3] {
    let axes = axes.axes();
    [0, 1, 2].map(|k| {
        view.kind(axes[k].column) == Some(Kind::Category)
            && cell_length(edges, k, view.categories(axes[k].column).len(), rect) >= BAND_MIN
    })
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
    /// 字を残す順の優先（大きいほど先に残す）。カテゴリは名の並びの前ほど（金額の大きい名ほど）、時刻は太い線ほど高い。
    /// log の欄は 10 倍・2 倍と 5 倍・ほかの倍の順に高い。
    pub priority: f64,
    /// 細い線（log の欄の、10 倍でない所）。画面は薄く描く。
    pub minor: bool,
}

/// 等間隔の数の欄の目盛りの本数の上限（[`even_marks`]）。
const EVEN_MAX: f64 = 10.0;

/// 軸 1 本の目盛り（欄の座標の順）。字は [`View::tick`]。
/// - カテゴリ・時刻・log の欄: [`View::marks`] の所（カテゴリは名ごと、時刻は暦の切りのよい所、log は 10 倍ごとと、その間の
///   2〜9 倍か 2・5 倍。字は [`Mark::label`] の所だけ）。
/// - 等間隔の数: [`even_marks`]（1・2・5 の刻みの、切りのよい所）。
/// - 上が答えない幅（狭い時刻・狭い log・幅の無い数）: 幅を 4 つに割った 5 つの所。
pub fn ticks(view: &View, axis: impl AxisRef, scale: Scale) -> Vec<Tick> {
    ticks_by(view, axis, scale, None)
}

/// [`ticks`] の、等間隔の数の欄の刻みを `step` に決めた時（そろえた軸どうしで刻みを 1 つにする。[`even_step`]）。
/// `step` が無い・0 より大きい数でない時と、等間隔の数でない欄は、[`ticks`] と同じ。
pub fn ticks_by(view: &View, axis: impl AxisRef, scale: Scale, step: Option<f64>) -> Vec<Tick> {
    let mut out = raw_ticks(view, view.axis(axis), scale, step);
    // 続く目盛りが同じ字なら、後の字を空にする（線は残す。点が 1 つで幅の狭い時刻の軸など）。
    for i in (1..out.len()).rev() {
        if !out[i].text.is_empty()
            && out[..i]
                .iter()
                .rev()
                .find(|t| !t.text.is_empty())
                .is_some_and(|t| t.text == out[i].text)
        {
            out[i].text.clear();
        }
    }
    out
}

/// [`ticks`] の、字の重なりを外す前の目盛り。
fn raw_ticks(view: &View, axis: Axis, scale: Scale, step: Option<f64>) -> Vec<Tick> {
    let kind = view.kind(axis.column);
    let log = view.log(axis);
    let (lo, hi) = (scale.lo, scale.hi);
    // 目盛り 1 つ（`step` は等間隔の数の刻み。字の細かさを決める。ほかは NaN）。
    let tick = |value: f64, priority: f64, step: f64| Tick {
        value,
        at: scale.at(value),
        text: view.tick_by(axis, value, step),
        priority,
        minor: false,
    };
    if let Some(mut marks) = view.marks(axis, lo, hi) {
        marks.sort_by(|a, b| a.value.total_cmp(&b.value));
        return marks
            .into_iter()
            .map(|m| {
                let priority = if kind == Some(Kind::Category) {
                    -m.value
                } else {
                    m.step
                };
                let mut t = tick(m.value, priority, f64::NAN);
                if !m.label {
                    t.text.clear();
                }
                t.minor = log && m.step < 1.0;
                t
            })
            .collect();
    }
    if kind == Some(Kind::Category) || !(lo.is_finite() && hi.is_finite() && lo < hi) {
        return Vec::new();
    }
    // 暦の切りに置けない狭い時刻の幅（5 分より狭い。[`View::marks`] が答えない。点が 1 つの時など）は、真ん中に
    // 1 つだけ（5 つに割ると、分の境をまたいで 10:04 と 10:05 のように、幅より細かい違いの字が並ぶ）。
    if kind == Some(Kind::Time) && hi - lo < 5.0 * 60.0 {
        return vec![tick(lo + (hi - lo) / 2.0, 1.0, f64::NAN)];
    }
    let chosen = step.filter(|s| s.is_finite() && *s > 0.0);
    if kind == Some(Kind::Number) && !log {
        // 刻みを決めた時（そろえた軸どうし）は、本数が足りなくても、その刻みで置く（格子と「1 マス」の字を、組のどの軸でも
        // 同じ刻みにする）。決めた刻みの所が 2 本に満たない狭い軸は、幅の両端にも字だけの目盛り（細い線）を足す。
        // 刻みが幅に比べて細かすぎる（1000 本を越える）時だけ、決めない時と同じにする。
        if let Some(step) = chosen
            && let Some(values) = values_at(lo, hi, step)
        {
            let mut out: Vec<Tick> = values.iter().map(|&v| tick(v, 1.0, step)).collect();
            if out.len() < 2 {
                for end in [lo, hi] {
                    if values.iter().all(|v| (v - end).abs() > step * SLACK) {
                        let mut t = tick(end, 0.5, step);
                        t.minor = true;
                        out.push(t);
                    }
                }
                out.sort_by(|a, b| a.value.total_cmp(&b.value));
            }
            return out;
        }
        if let Some(values) = even_marks(lo, hi) {
            let step = values[1] - values[0];
            return values.into_iter().map(|v| tick(v, 1.0, step)).collect();
        }
    }
    let step = (hi - lo) / 4.0;
    (0..=4)
        .map(|j| tick(lo + step * f64::from(j), 1.0, step))
        .collect()
}

/// 等間隔の数の目盛りの所（小さい順）。刻みは 1・2・5 に 10 の冪を掛けた切りのよい数（字の [`crate::human`] が書き切れる
/// 細かさ。2.5 の刻みは 12.5 が「12」になるので使わない）で、幅の内の目盛りが [`EVEN_MAX`] 本以下になるいちばん細かい物。
/// 幅の端ちょうどの目盛りは、割り算の丸めで落とさない。幅が無い・逆さ・数でない時と、目盛りが 2 本に満たない時は `None`。
fn even_marks(lo: f64, hi: f64) -> Option<Vec<f64>> {
    marks_at(lo, hi, even_step(lo, hi)?)
}

/// 割り算の丸めの余裕（刻みの単位。0.7 / 0.1 = 6.999… を 7 と読む）。
const SLACK: f64 = 1e-9;

/// 幅の内の、刻み `step` の倍数の番号（初めと終わり）。
fn step_range(lo: f64, hi: f64, step: f64) -> (f64, f64) {
    ((lo / step - SLACK).ceil(), (hi / step + SLACK).floor())
}

/// 等間隔の数の目盛りの刻み（[`even_marks`] が使う物）: 1・2・5 に 10 の冪を掛けた数で、幅の内の目盛りが
/// [`EVEN_MAX`] 本以下になるいちばん細かい物。幅が無い・逆さ・数でない時は `None`。そろえた軸どうしは、
/// いちばん広い軸のこの刻みを、どの軸にも使う（[`ticks_by`]）。
pub fn even_step(lo: f64, hi: f64) -> Option<f64> {
    if !(lo.is_finite() && hi.is_finite() && lo < hi) {
        return None;
    }
    // いちばん細かい候補は、幅を EVEN_MAX で割った値の 10 の冪。そこから粗い方へ見る。
    let mut power = 10f64.powf(((hi - lo) / EVEN_MAX).log10().floor());
    if !(power.is_finite() && power > 0.0) {
        return None;
    }
    // 10 の冪を 1 つ上げるごとに 1・2・5 を見るので、3 つ目の冪までには本数が EVEN_MAX 以下になる。
    for _ in 0..3 {
        for f in [1.0, 2.0, 5.0] {
            let step = f * power;
            let (first, last) = step_range(lo, hi, step);
            if last - first + 1.0 <= EVEN_MAX {
                return Some(step);
            }
        }
        power *= 10.0;
    }
    None
}

/// 幅の内の、刻み `step` の倍数の所（小さい順。幅の端ちょうどの目盛りは、割り算の丸めで落とさない）。目盛りが 2 本に
/// 満たない時と、本数が多すぎる時（刻みが幅に比べて細かすぎる。1000 本を越える）は `None`。
fn marks_at(lo: f64, hi: f64, step: f64) -> Option<Vec<f64>> {
    values_at(lo, hi, step).filter(|values| values.len() >= 2)
}

/// 幅の内の、刻み `step` の倍数の所（小さい順。0 本・1 本もある）。幅か刻みが使えない時と、本数が多すぎる時（刻みが
/// 幅に比べて細かすぎる。1000 本を越える）は `None`。
fn values_at(lo: f64, hi: f64, step: f64) -> Option<Vec<f64>> {
    if !(lo.is_finite() && hi.is_finite() && lo < hi && step.is_finite() && step > 0.0) {
        return None;
    }
    let (first, last) = step_range(lo, hi, step);
    // 0 からの、整数の数。
    let n = (last - first).max(-1.0) + 1.0;
    if !(n.is_finite() && n <= 1000.0) {
        return None;
    }
    Some(
        (0..n as usize)
            .map(|j| ((first + j as f64) * step).clamp(lo, hi))
            .collect(),
    )
}

/// 目盛りの字 1 つの、画面の上の置き所（画面が量って渡す）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    /// 字の枠の中心（写らない目盛りは `None`）。
    pub at: Option<[f32; 2]>,
    /// 字の幅と高さ。
    pub size: [f32; 2],
    /// 残す順の優先（大きいほど先。同じなら番号の小さい方が先。数でない値は、いちばん後）。
    pub priority: f64,
}

/// 字を描く目盛りの番号（小さい順）。**軸 1 本ずつ呼ぶ**（優先の尺度は軸ごとに違う: カテゴリは −番号、時刻は刻みの秒、
/// ほかは 1。軸をまとめて 1 度に呼ぶと、カテゴリの字がいつも負ける）。字の無い目盛り（空の字）は、呼ぶ側が渡さない。優先の順に見て、写らない字・中心が描く枠の外の字・大きさが数でない字と、
/// 前に残した字の枠（[`LABEL_GAP`] の余白を足した物）に重なる字は描かない。線は別に描くので、ここでは線の数に触らない。
pub fn labels(items: &[Label], rect: Rect) -> Vec<usize> {
    let rank = |l: &Label| {
        if l.priority.is_nan() {
            f64::NEG_INFINITY
        } else {
            l.priority
        }
    };
    let mut order: Vec<usize> = (0..items.len()).collect();
    // 並べ替えは安定なので、同じ優先なら番号の順。
    order.sort_by(|a, b| rank(&items[*b]).total_cmp(&rank(&items[*a])));
    // 残した字の枠（左上と右下）。
    let mut kept: Vec<(usize, [f32; 2], [f32; 2])> = Vec::new();
    for i in order {
        let l = &items[i];
        let Some(c) = l.at else {
            continue;
        };
        let sized = l.size.iter().all(|v| v.is_finite() && *v >= 0.0);
        if !(sized && rect.contains(c)) {
            continue;
        }
        let half = [l.size[0] / 2.0, l.size[1] / 2.0];
        let (lo, hi) = (
            [c[0] - half[0], c[1] - half[1]],
            [c[0] + half[0], c[1] + half[1]],
        );
        let clash = kept.iter().any(|(_, a, b)| {
            a[0] - LABEL_GAP < hi[0]
                && lo[0] < b[0] + LABEL_GAP
                && a[1] - LABEL_GAP < hi[1]
                && lo[1] < b[1] + LABEL_GAP
        });
        if !clash {
            kept.push((i, lo, hi));
        }
    }
    let mut out: Vec<usize> = kept.into_iter().map(|(i, _, _)| i).collect();
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dim::Spacing;
    use crate::sample::Answer;

    /// 使用量の frame の軸（列は id で引く。列の並びは答えに依らない）。
    fn a(axis: impl AxisRef) -> Axis {
        View::of_answer(&Answer::default()).axis(axis)
    }

    /// 試験の行 1 つ（名は字で書く。表への番号は [`answer`] が振る）。
    #[derive(Clone, Copy)]
    struct R {
        t: &'static str,
        session: &'static str,
        model: &'static str,
        role: &'static str,
        agent: &'static str,
        cost: i64,
        output: i64,
        context: i64,
    }

    const BASE: R = R {
        t: "2026-11-22T10:05:00Z",
        session: "se.1",
        model: "m1",
        role: "se",
        agent: "main",
        cost: 0,
        output: 0,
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
            a.rows.key.push(number(&mut a.keys, "t-1"));
            a.rows.agent.push(number(&mut a.agents, r.agent));
            a.rows.cost_micro_usd.push(r.cost);
            a.rows.input_tokens.push(0);
            a.rows.output_tokens.push(r.output);
            a.rows.cache_read_tokens.push(0);
            a.rows.cache_write_tokens.push(0);
            a.rows.cache_read_cost_micro_usd.push(0);
            a.rows.cache_write_cost_micro_usd.push(0);
            a.rows.output_cost_micro_usd.push(0);
            a.rows.input_cost_micro_usd.push(0);
            a.rows.api_request_count.push(1);
            a.rows.peak_total_input_tokens.push(r.context);
        }
        a
    }

    /// セッションの名が違う点を `n` 個（モデルは 3 つ・役割は 2 つ・agent type は 2 つを回して当て、数はみな違う）。
    fn many(n: usize) -> Vec<R> {
        const SESSIONS: [&str; 12] = [
            "a.1", "a.2", "a.3", "a.4", "a.5", "a.6", "a.7", "a.8", "a.9", "a.10", "a.11", "a.12",
        ];
        (0..n)
            .map(|k| R {
                session: SESSIONS[k % SESSIONS.len()],
                model: ["m-a", "m-b", "m-c"][k % 3],
                role: ["se", "tpm"][k % 2],
                agent: ["main", "Explore"][k / 2 % 2],
                cost: 1000 * (i64::try_from(k).unwrap() + 1),
                output: 10 * (i64::try_from(k).unwrap() + 1),
                context: 100 * i64::try_from(k).unwrap(),
                ..BASE
            })
            .collect()
    }

    /// 横 800・縦 500 の枠（中心は 400・250）。
    const WIDE: Rect = Rect {
        min: [0.0, 0.0],
        max: [800.0, 500.0],
    };

    fn spot(eye: &Eye, p: [f32; 3], rect: Rect) -> Spot {
        project(&eye.matrix(rect.aspect()), p, rect).expect("写る点")
    }

    /// 目の向き（行列の 4 行目の初めの 3 つ。目から箱の中心へ向かう長さ 1 の向き）。
    fn forward(eye: &Eye) -> [f32; 3] {
        let m = eye.matrix(1.0);
        [m[3][0], m[3][1], m[3][2]]
    }

    fn scaled(v: [f32; 3], s: f32) -> [f32; 3] {
        v.map(|c| c * s)
    }

    fn near(a: f32, b: f32, eps: f32) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn 描く枠の幅_高さ_中心_縦横の比() {
        assert_eq!(WIDE.width(), 800.0);
        assert_eq!(WIDE.height(), 500.0);
        assert_eq!(WIDE.center(), [400.0, 250.0]);
        assert_eq!(WIDE.aspect(), 1.6);
        // 幅や高さが 0・逆さ・数でない枠の比は 1（行列が数を返し続けるように）。
        for rect in [
            Rect::new([10.0, 10.0], [10.0, 200.0]),
            Rect::new([10.0, 10.0], [200.0, 10.0]),
            Rect::new([200.0, 200.0], [10.0, 10.0]),
            Rect::new([0.0, 0.0], [f32::NAN, 100.0]),
            Rect::new([0.0, 0.0], [f32::INFINITY, 100.0]),
        ] {
            assert_eq!(rect.aspect(), 1.0, "{rect:?}");
        }
    }

    #[test]
    fn 既定の目は試しと同じ向きと距離() {
        let eye = Eye::default();
        assert_eq!(eye.yaw(), -0.62);
        assert_eq!(eye.pitch(), 0.42);
        assert_eq!(eye.distance(), 6.6);
    }

    #[test]
    fn 既定の目で_箱の中心は描く枠の中心に写り_深さは目の距離() {
        let eye = Eye::default();
        for rect in [WIDE, Rect::new([20.0, 40.0], [520.0, 840.0])] {
            let s = spot(&eye, [0.0, 0.0, 0.0], rect);
            let c = rect.center();
            assert!(near(s.x, c[0], 1e-3) && near(s.y, c[1], 1e-3), "{s:?}");
            assert!(near(s.depth, eye.distance(), 1e-4), "{s:?}");
        }
    }

    #[test]
    fn 既定の目で_横の軸の正は右_高さの軸の正は上_奥の軸の正は奥に写る() {
        let eye = Eye::default();
        let center = spot(&eye, [0.0, 0.0, 0.0], WIDE);
        let x = spot(&eye, [0.5, 0.0, 0.0], WIDE);
        assert!(x.x > center.x + 10.0, "右へ: {x:?}");
        let z = spot(&eye, [0.0, 0.0, 0.5], WIDE);
        assert!(z.y < center.y - 10.0, "上へ（画面の y は下向き）: {z:?}");
        assert!(near(z.x, center.x, 1e-3), "高さの軸は縦にだけ動く: {z:?}");
        let y = spot(&eye, [0.0, 0.5, 0.0], WIDE);
        assert!(y.depth > center.depth, "奥へ: {y:?}");
        // 下から見上げない目では、床（高さの負）は中心より下に写る。
        let floor = spot(&eye, [0.0, 0.0, -0.5], WIDE);
        assert!(floor.y > center.y + 10.0, "{floor:?}");
    }

    #[test]
    fn 既定の目で_箱の角はどれも_縦横どの比の枠の内にも写る() {
        let eye = Eye::default();
        let [ex, ey, ez] = EXTENT;
        for rect in [
            WIDE,
            Rect::new([0.0, 0.0], [500.0, 800.0]),
            Rect::new([0.0, 0.0], [600.0, 600.0]),
        ] {
            for sx in [-ex, ex] {
                for sy in [-ey, ey] {
                    for sz in [-ez, ez] {
                        let s = spot(&eye, [sx, sy, sz], rect);
                        assert!(
                            (rect.min[0]..=rect.max[0]).contains(&s.x)
                                && (rect.min[1]..=rect.max[1]).contains(&s.y),
                            "{rect:?} の角 {:?}: {s:?}",
                            [sx, sy, sz]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn 目に近い点ほど深さが小さい() {
        let eye = Eye::default();
        let f = forward(&eye);
        let depths: Vec<f32> = [-2.0, -1.0, 0.0, 1.0, 2.0]
            .into_iter()
            .map(|s| spot(&eye, scaled(f, s), WIDE).depth)
            .collect();
        assert!(depths.windows(2).all(|d| d[0] < d[1]), "{depths:?}");
        assert!(near(depths[1], eye.distance() - 1.0, 1e-4), "{depths:?}");
    }

    #[test]
    fn 目の後ろと_手前の限りより近い点と_数でない点は写らない() {
        let eye = Eye::default();
        let m = eye.matrix(WIDE.aspect());
        let f = forward(&eye);
        let d = eye.distance();
        // 目の後ろ。
        assert_eq!(project(&m, scaled(f, -(d + 1.0)), WIDE), None);
        // 目の所ちょうど。
        assert_eq!(project(&m, scaled(f, -d), WIDE), None);
        // 目の前だが、手前の限りより近い。
        assert_eq!(project(&m, scaled(f, -(d - NEAR * 0.8)), WIDE), None);
        // 手前の限りより少し奥は写る。
        assert!(project(&m, scaled(f, -(d - NEAR * 1.2)), WIDE).is_some());
        for p in [
            [f32::NAN, 0.0, 0.0],
            [0.0, f32::INFINITY, 0.0],
            [0.0, 0.0, f32::NEG_INFINITY],
        ] {
            assert_eq!(project(&m, p, WIDE), None, "{p:?}");
        }
    }

    #[test]
    fn 行列は_数でない比や幅の無い枠でも_数を返す() {
        let eye = Eye::default();
        for aspect in [0.0, -1.0, f32::NAN, f32::INFINITY, 1e-30, 1e30] {
            let m = eye.matrix(aspect);
            assert!(m.iter().flatten().all(|v| v.is_finite()), "{aspect}: {m:?}");
        }
        // 幅の無い枠でも panic せず、写るなら枠の中心の所。
        let flat = Rect::new([100.0, 100.0], [100.0, 100.0]);
        if let Some(s) = project(&eye.matrix(flat.aspect()), [0.3, 0.2, 0.1], flat) {
            assert!(near(s.x, 100.0, 1e-3) && near(s.y, 100.0, 1e-3), "{s:?}");
        }
    }

    #[test]
    fn 目を回すと点の位置が動き_同じだけ戻すと元に戻る() {
        let p = [0.6, -0.4, 0.3];
        let mut eye = Eye::default();
        let before = spot(&eye, p, WIDE);
        eye.drag(120.0, 40.0);
        assert!(near(eye.yaw(), -0.62 + 120.0 * TURN_PER_POINT, 1e-5));
        assert!(near(eye.pitch(), 0.42 + 40.0 * TILT_PER_POINT, 1e-5));
        let moved = spot(&eye, p, WIDE);
        assert!(
            (moved.x - before.x).abs() + (moved.y - before.y).abs() > 5.0,
            "{before:?} → {moved:?}"
        );
        eye.drag(-120.0, -40.0);
        let back = spot(&eye, p, WIDE);
        assert!(
            near(back.x, before.x, 0.01) && near(back.y, before.y, 0.01),
            "{before:?} → {back:?}"
        );
        // 輪で寄ると、中心から離れた点は、さらに離れて写る。戻すと元の距離。
        let mut eye = Eye::default();
        eye.zoom(200.0, 1.0);
        assert!(eye.distance() < 6.6, "{}", eye.distance());
        let closer = spot(&eye, p, WIDE);
        assert!((closer.x - 400.0).abs() > (before.x - 400.0).abs());
        eye.zoom(-200.0, 1.0);
        assert!(near(eye.distance(), 6.6, 1e-4), "{}", eye.distance());
        // つまみの比 2 は、距離を半分にする。
        let mut eye = Eye::default();
        eye.zoom(0.0, 2.0);
        assert!(near(eye.distance(), 3.3, 1e-4), "{}", eye.distance());
    }

    #[test]
    fn 高さの角と距離は限りで止まり_数でない量では動かない() {
        let mut eye = Eye::default();
        eye.drag(0.0, 1e9);
        assert_eq!(eye.pitch(), PITCH_MAX);
        eye.drag(0.0, -1e9);
        assert_eq!(eye.pitch(), PITCH_MIN);
        eye.zoom(1e9, 1.0);
        assert_eq!(eye.distance(), DISTANCE_MIN);
        eye.zoom(-1e9, 1.0);
        assert_eq!(eye.distance(), DISTANCE_MAX);
        eye.zoom(0.0, 1e30);
        assert_eq!(eye.distance(), DISTANCE_MIN);
        // 水平の角は、いくら回しても −π〜+π の内に保つ（数が大きくなって精度を失わない）。
        eye.drag(1e9, 0.0);
        assert!(eye.yaw().abs() <= std::f32::consts::PI, "{}", eye.yaw());
        // 数でない量・0 と負のつまみは、目を動かさない。
        let still = Eye::default();
        let mut eye = still;
        eye.drag(f32::NAN, 1.0);
        eye.drag(1.0, f32::INFINITY);
        eye.zoom(f32::NAN, 1.0);
        eye.zoom(0.0, 0.0);
        eye.zoom(0.0, -2.0);
        eye.zoom(0.0, f32::NAN);
        assert_eq!(eye, still);
        // 作る時も、限りの内に入れ、数でない値は既定に戻す。
        let eye = Eye::new(f32::NAN, 9.0, 0.0);
        assert_eq!(eye.yaw(), -0.62);
        assert_eq!(eye.pitch(), PITCH_MAX);
        assert_eq!(eye.distance(), DISTANCE_MIN);
        let eye = Eye::new(10.0, f32::NEG_INFINITY, f32::INFINITY);
        assert!(eye.yaw().abs() <= std::f32::consts::PI, "{}", eye.yaw());
        assert_eq!(eye.pitch(), 0.42);
        assert_eq!(eye.distance(), 6.6);
        let eye = Eye::new(0.0, -9.0, 1e9);
        assert_eq!(eye.pitch(), PITCH_MIN);
        assert_eq!(eye.distance(), DISTANCE_MAX);
        // 限りの値の訳（コメント）が成り立つ: いちばん寄せても、箱の角は手前の限りより奥。
        let corner = EXTENT.iter().map(|e| e * e).sum::<f32>().sqrt();
        assert!(DISTANCE_MIN > corner + NEAR, "{corner}");
        assert!(FAR > DISTANCE_MAX + corner);
        const { assert!(PITCH_MAX < std::f32::consts::FRAC_PI_2) };
    }

    #[test]
    fn 遠い点ほど小さく描く() {
        let eye = Eye::default();
        assert!(near(eye.apparent(5.0, eye.distance()), 5.0, 1e-5));
        assert!(near(eye.apparent(5.0, eye.distance() * 2.0), 2.5, 1e-5));
        assert!(eye.apparent(5.0, 1.0) > 5.0);
        for depth in [0.0, -1.0, f32::NAN] {
            assert!(eye.apparent(5.0, depth).is_finite(), "{depth}");
        }
        assert_eq!(eye.apparent(f32::NAN, 3.0), 0.0);
    }

    #[test]
    fn 選び_重なった_2_点は目に近い方() {
        let eye = Eye::default();
        let f = forward(&eye);
        let c = WIDE.center();
        // どちらも枠の中心に写る（同じ向きの線の上）。2 つ目が目に近い。
        let points = [[0.0, 0.0, 0.0], scaled(f, -1.0)];
        assert_eq!(pick(&eye, WIDE, &points, &[5.0, 5.0], c), Some(1));
        let swapped = [points[1], points[0]];
        assert_eq!(pick(&eye, WIDE, &swapped, &[5.0, 5.0], c), Some(0));
    }

    #[test]
    fn 引いた向きに回る_右へ引くと手前の点は右へ_下へ引くと上の点は下へ() {
        // 目は箱の正面（-y の側）から、少し上から見る。手前の点は箱の -y の面の中ほど、上の点は +z の面の中ほど。
        let eye = Eye::new(0.0, 0.3, Eye::default().distance());
        let front = [0.0, -EXTENT[1], 0.0];
        let top = [0.0, 0.0, EXTENT[2]];
        let (front0, top0) = (spot(&eye, front, WIDE), spot(&eye, top, WIDE));
        let mut right = eye;
        right.drag(40.0, 0.0);
        let front1 = spot(&right, front, WIDE);
        assert!(
            front1.x > front0.x + 1.0,
            "右へ引くと、手前の点は画面の右へ動く（掴んで回す）: {} → {}",
            front0.x,
            front1.x
        );
        let mut down = eye;
        down.drag(0.0, 40.0);
        let top1 = spot(&down, top, WIDE);
        assert!(
            top1.y > top0.y + 1.0,
            "下へ引くと、上の面の点は画面の下へ動く（掴んで回す）: {} → {}",
            top0.y,
            top1.y
        );
    }

    #[test]
    fn 選び_指の下の点を_遊びの内の手前の点より先に選ぶ() {
        let eye = Eye::default();
        let f = forward(&eye);
        let c = WIDE.center();
        let r = 6.0;
        // 遠い点は箱の中心（枠の中心に写る）で、指はその真上に置く。
        let far = [0.0, 0.0, 0.0];
        let at = c;
        // 近い点は、目の右の向き（行列の 1 行目の向き。動かしても深さと画面の縦は替わらない）にずらし、
        // 中心が指から「近い点の半径 + 3 px」の所に来るようにする（遊びの内だが、指の下を覆っていない）。
        let m = eye.matrix(WIDE.aspect());
        let len = (m[0][0].powi(2) + m[0][1].powi(2) + m[0][2].powi(2)).sqrt();
        let right = [m[0][0] / len, m[0][1] / len, m[0][2] / len];
        let base = scaled(f, -1.0);
        let base_s = spot(&eye, base, WIDE);
        let want = eye.apparent(r, base_s.depth) + 3.0;
        // 右へ 1 進むと画面で何 px 動くかを量って、ずらす量を決める。
        let one = spot(
            &eye,
            [base[0] + right[0], base[1] + right[1], base[2] + right[2]],
            WIDE,
        );
        let t = want / (one.x - base_s.x);
        let near_p = [
            base[0] + right[0] * t,
            base[1] + right[1] * t,
            base[2] + right[2] * t,
        ];
        let near_s = spot(&eye, near_p, WIDE);
        assert!(
            (near_s.y - at[1]).abs() < 0.5,
            "近い点の縦は指と同じ: {near_s:?}"
        );
        let gap = near_s.x - at[0];
        assert!(
            gap > eye.apparent(r, near_s.depth) && gap < eye.apparent(r, near_s.depth) + PICK_SLACK,
            "近い点は遊びの内で、指の下を覆っていない: {gap}"
        );
        assert!(
            near_s.depth < spot(&eye, far, WIDE).depth,
            "近い点が目に近い"
        );
        let points = [far, near_p];
        assert_eq!(
            pick(&eye, WIDE, &points, &[r, r], at),
            Some(0),
            "指の下の点（遠い）を、遊びの内の手前の点より先に選ぶ"
        );
        // 指の下に点が無い時は、遊びの内の点から選ぶ。
        assert_eq!(pick(&eye, WIDE, &points[1..], &[r], at), Some(0));
    }

    #[test]
    fn 目盛りの字が同じなら_字は_1_つだけ() {
        // 点が 1 つ: 時刻の幅は 1 秒で、目盛りはどれも同じ時刻の字になる。
        let view = View::of_answer(&answer(&[BASE]));
        let scale = scales(
            &view,
            Axes {
                x: a("time"),
                y: a("cost"),
                z: a("model"),
            },
        )[0];
        let ticks = ticks(&view, "time", scale);
        let texts: Vec<&str> = ticks
            .iter()
            .map(|t| t.text.as_str())
            .filter(|t| !t.is_empty())
            .collect();
        let mut unique = texts.clone();
        unique.dedup();
        assert_eq!(
            texts, unique,
            "続く目盛りに同じ字を並べない（線は残してよい）: {texts:?}"
        );
        assert_eq!(texts.len(), 1, "{texts:?}");
    }

    #[test]
    fn 選び_半径と遊びの外は選ばない_点が無ければ無い() {
        let eye = Eye::default();
        let c = WIDE.center();
        let points = [[0.0, 0.0, 0.0]];
        let r = 6.0;
        let inside = [c[0] + r + PICK_SLACK - 1.0, c[1]];
        let outside = [c[0] + r + PICK_SLACK + 1.0, c[1]];
        assert_eq!(pick(&eye, WIDE, &points, &[r], inside), Some(0));
        assert_eq!(pick(&eye, WIDE, &points, &[r], outside), None);
        // 大きい点は、遠くの指でも選ぶ。
        assert_eq!(pick(&eye, WIDE, &points, &[r + 5.0], outside), Some(0));
        assert_eq!(pick(&eye, WIDE, &[], &[], c), None);
        // 数でない指・半径・点では、panic せず、選ばない（数でない半径は 0 として、遊びの内だけ）。
        assert_eq!(pick(&eye, WIDE, &points, &[r], [f32::NAN, c[1]]), None);
        assert_eq!(pick(&eye, WIDE, &points, &[f32::NAN], inside), None);
        assert_eq!(pick(&eye, WIDE, &points, &[f32::NAN], c), Some(0));
        assert_eq!(pick(&eye, WIDE, &[[f32::NAN; 3]], &[r], c), None);
        // 半径の数が足りない点は、半径 0 として見る。
        assert_eq!(pick(&eye, WIDE, &points, &[], c), Some(0));
    }

    #[test]
    fn 選びは_keep_が偽の点を飛ばし_その下の点を選ぶ() {
        let eye = Eye::default();
        let f = forward(&eye);
        let c = WIDE.center();
        // どちらも枠の中心に写る。2 つ目が目に近い。
        let points = [[0.0, 0.0, 0.0], scaled(f, -1.0)];
        let radii = [5.0, 5.0];
        assert_eq!(
            (
                pick_by(&eye, WIDE, &points, &radii, c, |_| true),
                pick_by(&eye, WIDE, &points, &radii, c, |i| i != 1),
                pick_by(&eye, WIDE, &points, &radii, c, |_| false),
            ),
            (Some(1), Some(0), None)
        );
    }

    /// 位置がどれも箱の内か。
    fn inside_box(points: &[[f32; 3]]) {
        for p in points {
            for k in 0..3 {
                assert!(p[k].is_finite() && p[k].abs() <= EXTENT[k] + 1e-6, "{p:?}");
            }
        }
    }

    #[test]
    fn 点の_3d_の位置は箱の内に収まる() {
        let view = View::of_answer(&answer(&many(30)));
        let all = [
            Axes {
                x: a("model"),
                y: a("role"),
                z: a("outputTokens"),
            },
            Axes {
                x: a("time"),
                y: a("cost"),
                z: a("peakTotalInputTokens"),
            },
            Axes {
                x: a("session"),
                y: a("agent"),
                z: a("key"),
            },
        ];
        for axes in all {
            let points = positions(&view, axes);
            assert_eq!(points.len(), view.len(), "{axes:?}");
            inside_box(&points);
        }
    }

    #[test]
    fn 数の欄は_幅の両端が箱の壁_幅の無い欄と空の答えでも_panic_しない() {
        let view = View::of_answer(&answer(&many(10)));
        let axes = Axes {
            x: a("cost"),
            y: a("outputTokens"),
            z: a("peakTotalInputTokens"),
        };
        let points = positions(&view, axes);
        // 点 0 がどの数もいちばん小さく、点 9 がいちばん大きい。
        for k in 0..3 {
            assert!(near(points[0][k], -EXTENT[k], 1e-6), "{:?}", points[0]);
            assert!(near(points[9][k], EXTENT[k], 1e-6), "{:?}", points[9]);
        }
        // log の欄（出力トークン）は log の座標で並ぶ: 10・100・… の真ん中あたりは、真ん中より上。
        assert!(points[4][1] > 0.0, "{:?}", points[4]);
        // 点が 1 つ（どの数の欄も幅が無い）: 真ん中。
        let one = View::of_answer(&answer(&[BASE]));
        assert_eq!(positions(&one, axes), [[0.0, 0.0, 0.0]]);
        // 空の答え。
        let empty = View::of_answer(&Answer::default());
        assert!(positions(&empty, axes).is_empty());
        let cats = Axes {
            x: a("model"),
            y: a("role"),
            z: a("agent"),
        };
        assert!(positions(&empty, cats).is_empty());
        inside_box(&positions(&one, cats));
    }

    #[test]
    fn 原点は_どの欄と刻み方を割り当てても_3_本の軸の幅のいちばん小さい端が写る角() {
        let view = View::of_answer(&answer(&many(10)));
        for dim in view.choices() {
            for spacing in Spacing::ALL {
                let axis = Axis::new(dim, spacing);
                let axes = Axes {
                    x: axis,
                    y: axis,
                    z: axis,
                };
                let s = scales(&view, axes);
                for k in 0..3 {
                    assert!(near(s[k].at(s[k].lo), ORIGIN[k], 1e-6), "{axis:?} の軸 {k}");
                    assert_eq!(ORIGIN[k], -EXTENT[k]);
                }
            }
        }
    }

    #[test]
    fn 軸の写し_幅の両端が箱の壁_数でない値と幅の無い写しでも箱の内() {
        let view = View::of_answer(&answer(&many(10)));
        let axes = Axes {
            x: a("model"),
            y: a("cost"),
            z: a("peakTotalInputTokens"),
        };
        let s = scales(&view, axes);
        for (k, dim) in axes.axes().into_iter().enumerate() {
            assert_eq!((s[k].lo, s[k].hi), view.range(dim), "{dim:?}");
            assert_eq!(s[k].extent, EXTENT[k]);
            assert!(near(s[k].at(s[k].lo), -EXTENT[k], 1e-6));
            assert!(near(s[k].at(s[k].hi), EXTENT[k], 1e-6));
            assert!(near(s[k].at((s[k].lo + s[k].hi) / 2.0), 0.0, 1e-6));
        }
        // 幅の外は壁に寄せる。
        assert_eq!(s[0].at(1e9), EXTENT[0]);
        assert_eq!(s[0].at(-1e9), -EXTENT[0]);
        for scale in [
            s[0],
            Scale {
                lo: 1.0,
                hi: 1.0,
                extent: 1.0,
            },
            Scale {
                lo: 2.0,
                hi: 1.0,
                extent: 1.0,
            },
            Scale {
                lo: f64::NAN,
                hi: 1.0,
                extent: 1.0,
            },
            Scale {
                lo: f64::NEG_INFINITY,
                hi: f64::INFINITY,
                extent: 1.0,
            },
        ] {
            for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.5] {
                let at = scale.at(v);
                assert!(at.is_finite() && at.abs() <= 1.0, "{scale:?} の {v}: {at}");
            }
        }
    }

    #[test]
    fn カテゴリの欄は_番号の位置の周りに散らす_隣の番号とは混ざらない() {
        let view = View::of_answer(&answer(&many(30)));
        let axes = Axes {
            x: a("model"),
            y: a("role"),
            z: a("cost"),
        };
        let points = positions(&view, axes);
        let s = scales(&view, axes);
        for (k, dim) in [(0, "model"), (1, "role")] {
            // 番号の幅（箱の中の長さ）。
            let band = s[k].at(1.0) - s[k].at(0.0);
            let mut offsets = Vec::new();
            for (i, p) in points.iter().enumerate() {
                let n = view.value(dim, i);
                let offset = p[k] - s[k].at(n);
                assert!(
                    offset.abs() <= band * (SPREAD as f32) / 2.0 + 1e-6,
                    "{dim:?} の点 {i}: {offset}"
                );
                let d = spread(&view, i, k);
                assert!(d.abs() <= SPREAD / 2.0, "{d}");
                assert!(near(offset, s[k].at(n + d) - s[k].at(n), 1e-6));
                offsets.push(offset);
            }
            // 実に散らばる（どれも同じ所ではない）。
            assert!(
                offsets.iter().any(|o| (o - offsets[0]).abs() > band * 0.05),
                "{dim:?}: {offsets:?}"
            );
        }
        // 数の欄（金額）は散らさない。
        assert!((0..view.len()).all(|i| points[i][2] == s[2].at(view.value("cost", i))));
        // 軸ごとに、散らしは別の値。
        assert!(
            (0..view.len()).any(|i| spread(&view, i, 0) != spread(&view, i, 1)),
            "軸の印が混ざっていない"
        );
        // 無い点・無い軸は 0。
        assert_eq!(spread(&view, view.len(), 0), 0.0);
        assert_eq!(spread(&view, 0, 3), 0.0);
    }

    /// 点 `i` のまとめの鍵。
    fn key_of(view: &View, i: usize) -> crate::view::Key {
        view.key(i).unwrap()
    }

    #[test]
    fn 散らしは点のまとめの鍵で決まり_行を足しても前から在った点は動かない() {
        let rows = many(12);
        // 足す行: 前から在るモデル・役割・agent type で、新しいセッション。金額は 0（カテゴリの並びを変えない）。
        let extra = R {
            session: "new.1",
            model: "m-b",
            ..BASE
        };
        let base = View::of_answer(&answer(&rows));
        let again = View::of_answer(&answer(&rows));
        let axes = Axes {
            x: a("model"),
            y: a("role"),
            z: a("agent"),
        };
        assert_eq!(
            positions(&base, axes),
            positions(&again, axes),
            "2 度作って同じ"
        );
        let front = View::of_answer(&answer(&[&[extra][..], &rows].concat()));
        let back = View::of_answer(&answer(&[&rows[..], &[extra]].concat()));
        for other in [&front, &back] {
            assert_eq!(other.len(), base.len() + 1);
            let points = positions(other, axes);
            let before = positions(&base, axes);
            for (i, was) in before.iter().enumerate() {
                let j = (0..other.len())
                    .find(|j| key_of(other, *j) == key_of(&base, i))
                    .expect("同じ鍵の点");
                for k in 0..3 {
                    assert_eq!(spread(other, j, k), spread(&base, i, k), "点 {i} の軸 {k}");
                }
                assert_eq!(points[j], *was, "点 {i}");
            }
        }
        // 前に足すと、前から在った点の並びの位置はずれる（それでも散らしは同じ、を見ている）。
        assert_ne!(key_of(&front, 0), key_of(&base, 0));
    }

    /// 時刻の列の無い、使用量でない frame（鍵は `host`。`region` は鍵でない名の列）。行は `(host, region, load)`。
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
        View::from_frame(&crate::frame::Frame::parse(&frame.to_string()).unwrap())
    }

    #[test]
    fn 散らしは_frame_の鍵の列で決まり_時刻の列の無い_frame_でも同じカテゴリの点が重ならない() {
        let view = hosts(&[
            ("h-1", "east", 1.0),
            ("h-2", "east", 2.0),
            ("h-3", "west", 3.0),
        ]);
        assert_eq!(view.len(), 3);
        let axes = Axes {
            x: view.axis("region"),
            y: view.axis("region"),
            z: view.axis("load"),
        };
        let points = positions(&view, axes);
        // 同じカテゴリ（east）の 2 点は、鍵（隠した host の列）が違うので、散らしが違い、重ならない。
        assert_ne!(spread(&view, 0, 0), spread(&view, 1, 0));
        assert_ne!(points[0], points[1]);
        // 散らしは鍵で決まる: 行の並びを替えても、同じ host の点は同じ散らし。
        let swapped = hosts(&[
            ("h-2", "east", 2.0),
            ("h-1", "east", 1.0),
            ("h-3", "west", 3.0),
        ]);
        for k in 0..3 {
            assert_eq!(spread(&swapped, 1, k), spread(&view, 0, k), "h-1 の軸 {k}");
            assert_eq!(spread(&swapped, 0, k), spread(&view, 1, k), "h-2 の軸 {k}");
        }
    }

    #[test]
    fn カテゴリの目盛りは名ごとに_並びの前ほど優先() {
        let view = View::of_answer(&answer(&many(30)));
        let axes = Axes {
            x: a("model"),
            y: a("cost"),
            z: a("outputTokens"),
        };
        let s = scales(&view, axes);
        let t = ticks(&view, "model", s[0]);
        assert_eq!(
            t.iter().map(|t| t.value).collect::<Vec<_>>(),
            [0.0, 1.0, 2.0]
        );
        assert_eq!(
            t.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
            view.categories("model")
        );
        assert!(t.windows(2).all(|w| w[0].priority > w[1].priority), "{t:?}");
        assert!(t.iter().all(|t| t.at == s[0].at(t.value)));
    }

    #[test]
    fn 数の目盛り_log_の欄は_10_倍ごとと_2_から_9_倍の細い線_等間隔は切りのよい数() {
        let view = View::of_answer(&answer(&many(10)));
        // 出力トークンは 10 から 100 まで（log の座標で 1 から 2）。
        let axes = Axes {
            x: a("outputTokens"),
            y: a("peakTotalInputTokens"),
            z: a("time"),
        };
        let s = scales(&view, axes);
        let t = ticks(&view, "outputTokens", s[0]);
        let want: Vec<f64> = (1..=10).map(|m| 1.0 + f64::from(m).log10()).collect();
        assert_eq!(t.len(), want.len());
        for (tick, want) in t.iter().zip(&want) {
            assert!((tick.value - want).abs() < 1e-12, "{tick:?} {want}");
        }
        // 字は 10 倍・2 倍・5 倍だけ。ほかの倍は線だけで、細い線（10 倍でない所）は薄く描く印が付く。
        assert_eq!(
            t.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
            ["10", "20", "", "", "50", "", "", "", "", "100"]
        );
        assert_eq!(
            t.iter().map(|t| t.minor).collect::<Vec<_>>(),
            [false, true, true, true, true, true, true, true, true, false]
        );
        // 字を残す順は、10 倍・2 倍と 5 倍・ほかの倍。
        assert!(t[0].priority > t[1].priority && t[1].priority == t[4].priority);
        assert!(t[4].priority > t[2].priority);
        // 等間隔の数は、幅を 4 つに割った所でなく、1・2・5 の刻みの切りのよい数（0 から 900 → 100 ごとの 10 本）。
        let t = ticks(&view, "peakTotalInputTokens", s[1]);
        assert_eq!(
            t.iter().map(|t| t.value).collect::<Vec<_>>(),
            (0..=9).map(|j| f64::from(j) * 100.0).collect::<Vec<_>>()
        );
        assert_eq!(t[9].text, "900");
        assert!(t.iter().all(|t| !t.minor));
        // 目盛りはみな、箱の内。
        for dim in ["outputTokens", "peakTotalInputTokens"] {
            let k = if dim == "outputTokens" { 0 } else { 1 };
            for tick in ticks(&view, dim, s[k]) {
                assert!(tick.at.abs() <= EXTENT[k] + 1e-6, "{tick:?}");
            }
        }
    }

    #[test]
    fn 等間隔の目盛りは_1_2_5_の刻みで_10_本まで_字は値と合う() {
        // 12,345 から 187,654 → 20k ごとの 9 本。
        assert_eq!(
            even_marks(12_345.0, 187_654.0),
            Some((1..=9).map(|j| f64::from(j) * 20_000.0).collect())
        );
        // 0 から 8 → 1 ごとの 9 本。0 から 20 → 2 ごとの 11 本は多いので 5 ごと。
        assert_eq!(even_marks(0.0, 8.0), Some((0..=8).map(f64::from).collect()));
        assert_eq!(
            even_marks(0.0, 20.0),
            Some(vec![0.0, 5.0, 10.0, 15.0, 20.0])
        );
        // 幅の端ちょうどの目盛りは、割り算の丸め（0.7 / 0.1 = 6.999…）で落とさない。
        let tenths = even_marks(0.0, 0.7).expect("置く");
        assert_eq!(tenths.len(), 8);
        assert_eq!(tenths.last(), Some(&0.7));
        // 小さな値（$0.001〜$0.2）でも、刻みは切りのよい数で、目盛りは 2 本以上。
        let small = even_marks(0.001, 0.2).expect("置く");
        assert!((small[1] - small[0] - 0.02).abs() < 1e-12, "{small:?}");
        for (lo, hi) in [
            (0.0, 1.0),
            (-7.0, 3.0),
            (1e9, 3e9),
            (1.0, 19.0),
            (0.0, 2_000.0),
            (0.0, 0.02),
        ] {
            let marks = even_marks(lo, hi).expect("置く");
            assert!((2..=10).contains(&marks.len()), "{lo}..{hi}: {marks:?}");
            assert!(marks.iter().all(|v| (lo..=hi).contains(v)), "{marks:?}");
            // 字は値と合う（`human` が書き切れる細かさ）。
            for v in marks {
                let text = crate::human(v);
                let back: f64 = if let Some(k) = text.strip_suffix('k') {
                    k.parse::<f64>().unwrap() * 1e3
                } else if let Some(b) = text.strip_suffix('B') {
                    b.parse::<f64>().unwrap() * 1e9
                } else {
                    text.parse().unwrap()
                };
                assert!((back - v).abs() <= 1e-9 * v.abs().max(1.0), "{v} → {text}");
            }
        }
        // 幅が無い・逆さ・数でない時は、置かない。
        assert_eq!(even_marks(5.0, 5.0), None);
        assert_eq!(even_marks(5.0, 1.0), None);
        assert_eq!(even_marks(f64::NAN, 1.0), None);
    }

    #[test]
    fn 等間隔の金額の小さな幅でも_目盛りの字は残り_値と合う() {
        let view = View::of_answer(&answer(&many(3)));
        let linear = a(("cost", Spacing::Linear));
        for (lo, hi) in [
            (0.001, 0.2),
            (0.0, 0.004),
            (0.0, 20.0),
            (1.0, 19.0),
            (10.0, 14.0),
            (1.0, 1.3),
        ] {
            let scale = Scale {
                lo,
                hi,
                extent: 1.0,
            };
            let t = ticks(&view, linear, scale);
            assert!(t.len() >= 2, "{lo}..{hi}: {t:?}");
            for tick in &t {
                assert!(!tick.minor, "{tick:?}");
                let back: f64 = tick.text.trim_start_matches('$').parse().expect("数の字");
                assert!((back - tick.value).abs() <= 1e-12, "{lo}..{hi}: {tick:?}");
            }
        }
    }

    #[test]
    fn log_の幅が狭く_目盛りを答えない時は_幅を_4_つに割り_字を書く() {
        // リクエスト数が 3.2 から 3.8 ほど（log の座標で 0.5〜0.58。1〜9 倍の所が無い）。
        let view = View::of_answer(&answer(&many(3)));
        let scale = Scale {
            lo: 3.2f64.log10(),
            hi: 3.8f64.log10(),
            extent: 1.0,
        };
        let t = ticks(&view, "apiRequestCount", scale);
        assert_eq!(t.len(), 5);
        assert!(t.iter().all(|t| !t.text.is_empty() && !t.minor), "{t:?}");
    }

    #[test]
    fn 時刻の目盛りは_太い線ほど優先() {
        let view = View::of_answer(&answer(&[
            BASE,
            R {
                t: "2026-11-29T10:05:00Z",
                session: "se.2",
                ..BASE
            },
        ]));
        let axes = Axes {
            x: a("time"),
            y: a("cost"),
            z: a("apiRequestCount"),
        };
        let s = scales(&view, axes);
        let t = ticks(&view, "time", s[0]);
        // 7 日の幅: 1 日ごとの太い線（7）と、6 時間ごとの細い線（21）。
        assert_eq!(t.len(), 28, "{t:?}");
        assert!(t.windows(2).all(|w| w[0].value < w[1].value), "座標の順");
        let day = 86_400.0;
        for tick in &t {
            if tick.value.rem_euclid(day) == 0.0 {
                assert_eq!(tick.priority, day, "{tick:?}");
            } else {
                assert_eq!(tick.priority, 6.0 * 3600.0, "{tick:?}");
            }
        }
        assert_eq!(t[0].text, view.tick("time", t[0].value));
    }

    #[test]
    fn 目盛りは空の答え_数でない写しでも_panic_しない() {
        let empty = View::of_answer(&Answer::default());
        let s = Scale {
            lo: -0.5,
            hi: 0.5,
            extent: 1.0,
        };
        assert!(ticks(&empty, "model", s).is_empty(), "名が無い");
        let bad = Scale {
            lo: f64::NAN,
            hi: f64::INFINITY,
            extent: 1.0,
        };
        for dim in empty.choices() {
            for tick in ticks(&empty, dim, bad) {
                assert!(tick.at.is_finite(), "{dim:?}: {tick:?}");
            }
            let _ = ticks(&empty, dim, s);
        }
    }

    /// 字の枠（中心と大きさから）。
    fn frame(l: &Label) -> ([f32; 2], [f32; 2]) {
        let c = l.at.unwrap();
        (
            [c[0] - l.size[0] / 2.0, c[1] - l.size[1] / 2.0],
            [c[0] + l.size[0] / 2.0, c[1] + l.size[1] / 2.0],
        )
    }

    /// 2 つの字の枠が、余白を足して重なるか。
    fn overlap(a: &Label, b: &Label) -> bool {
        let (a0, a1) = frame(a);
        let (b0, b1) = frame(b);
        a0[0] - LABEL_GAP < b1[0]
            && b0[0] < a1[0] + LABEL_GAP
            && a0[1] - LABEL_GAP < b1[1]
            && b0[1] < a1[1] + LABEL_GAP
    }

    #[test]
    fn 字の間引き_軸が画面の上で_20_px_しか無い時は_字は_1_つ() {
        let items: Vec<Label> = (0..5)
            .map(|k| Label {
                at: Some([100.0 + 5.0 * k as f32, 50.0]),
                size: [30.0, 12.0],
                priority: 1.0,
            })
            .collect();
        assert_eq!(labels(&items, WIDE), [0]);
        // 優先が高ければ、後ろの字が残る。
        let mut items = items;
        items[3].priority = 2.0;
        assert_eq!(labels(&items, WIDE), [3]);
    }

    #[test]
    fn 字の間引き_名_50_個が_300_px_の軸に並ぶ時_残った字は重ならず_並びの前の方() {
        // 名の並びの前ほど優先（カテゴリの目盛りと同じ）。
        let items: Vec<Label> = (0..50)
            .map(|k| Label {
                at: Some([20.0 + 6.0 * k as f32, 80.0]),
                size: [40.0, 14.0],
                priority: -(k as f64),
            })
            .collect();
        let kept = labels(&items, WIDE);
        assert_eq!(kept.first(), Some(&0), "{kept:?}");
        assert!(kept.len() > 1 && kept.len() < 50, "{kept:?}");
        assert!(kept.windows(2).all(|w| w[0] < w[1]), "小さい順");
        for (n, a) in kept.iter().enumerate() {
            for b in &kept[n + 1..] {
                assert!(!overlap(&items[*a], &items[*b]), "{a} と {b}");
            }
        }
        // 落とした字はどれも、それより前の、残した字に重なる（前の方が残る）。
        for k in (0..50).filter(|k| !kept.contains(k)) {
            assert!(
                kept.iter()
                    .any(|a| *a < k && overlap(&items[*a], &items[k])),
                "{k}"
            );
        }
    }

    #[test]
    fn 字の間引き_写らない目盛りと描く枠の外の目盛りは描かない() {
        let at = |x: f32, y: f32| Label {
            at: Some([x, y]),
            size: [30.0, 12.0],
            priority: 1.0,
        };
        let items = [
            Label {
                at: None,
                size: [30.0, 12.0],
                priority: 9.0,
            },
            at(-50.0, 100.0),
            at(100.0, 900.0),
            at(100.0, 100.0),
            at(f32::NAN, 100.0),
            Label {
                size: [f32::NAN, 12.0],
                ..at(300.0, 100.0)
            },
            Label {
                priority: f64::NAN,
                ..at(500.0, 100.0)
            },
        ];
        assert_eq!(labels(&items, WIDE), [3, 6]);
        assert!(labels(&[], WIDE).is_empty());
    }
    /// 出力（log の既定）・最大の total input tokens（等間隔の既定）・金額の 3 本を、等間隔か log に揃えた割り当て。
    fn tokens(spacing: Spacing) -> Axes {
        Axes {
            x: a(("outputTokens", spacing)),
            y: a(("peakTotalInputTokens", spacing)),
            z: a(("cost", spacing)),
        }
    }

    #[test]
    fn そろえた辺は_1_単位を同じ長さにし_今の辺を越えない() {
        // 出力 10〜100（幅 90）・最大の total input tokens 0〜900（幅 900）・金額 0.001〜0.012。
        let view = View::of_answer(&answer(&many(10)));
        let axes = tokens(Spacing::Linear);
        let w = |k: usize| crate::align::width(&view, axes.axes()[k]);
        let e = edges(&view, axes, [true, true, false]);
        // 最大の total input tokens（広い方）が今の辺 1、出力は幅の比で 0.1。
        assert!(near(e[1], 1.0, 1e-6), "{e:?}");
        assert!(near(e[0], (w(0) / w(1)) as f32, 1e-6), "{e:?}");
        assert!(
            near(e[2], EXTENT[2], 1e-6),
            "そろえない Z は今のまま: {e:?}"
        );
        // 1 単位の長さが同じ。
        assert!(near(e[0] / w(0) as f32, e[1] / w(1) as f32, 1e-9), "{e:?}");
        // Z とそろえる時: Z の今の辺は 0.7 なので、Z が広くても 0.7 を越えない（倍率はいちばん小さい物）。
        let tall = Axes {
            x: a(("outputTokens", Spacing::Linear)),
            y: a(("cost", Spacing::Linear)),
            z: a(("peakTotalInputTokens", Spacing::Linear)),
        };
        let e = edges(&view, tall, [true, false, true]);
        assert!(near(e[2], EXTENT[2], 1e-6), "{e:?}");
        for k in 0..3 {
            assert!(e[k] <= EXTENT[k] + 1e-6 && e[k] >= EDGE_MIN, "{e:?}");
        }
    }

    #[test]
    fn 辺は_どの割り当てでも今の箱の内_短い方は限りまで() {
        let view = View::of_answer(&answer(&many(12)));
        for spacing in Spacing::ALL {
            for on in [
                [true, true, true],
                [true, true, false],
                [false, true, true],
                [true, false, true],
            ] {
                let e = edges(&view, tokens(spacing), on);
                for k in 0..3 {
                    assert!(
                        e[k] <= EXTENT[k] + 1e-6 && e[k] >= EDGE_MIN - 1e-6,
                        "{spacing:?} {on:?} {e:?}"
                    );
                }
            }
        }
        // 2 本に満たない・点が無い時は今の箱。
        assert_eq!(
            edges(&view, tokens(Spacing::Linear), [true, false, false]),
            EXTENT
        );
        // 点が無い時は、どの軸も幅 1（0〜1）なので、3 本とも Z の今の辺の長さ。
        let empty = View::of_answer(&answer(&[]));
        assert_eq!(
            edges(&empty, tokens(Spacing::Linear), [true, true, true]),
            [EXTENT[2]; 3]
        );
        // 幅が 1000 倍違えば、狭い軸は限りの長さ。
        let squash = View::of_answer(&answer(&[
            R {
                output: 1,
                context: 1,
                ..BASE
            },
            R {
                session: "se.2",
                output: 2,
                context: 1_000_000,
                ..BASE
            },
        ]));
        let e = edges(&squash, tokens(Spacing::Linear), [true, true, false]);
        assert!(near(e[0], EDGE_MIN, 1e-6), "{e:?}");
        assert_eq!(origin(e), [-e[0], -e[1], -e[2]]);
        assert_eq!(origin(EXTENT), ORIGIN);
    }

    #[test]
    fn 今の辺を渡せば_今と同じ写しと位置() {
        let view = View::of_answer(&answer(&many(9)));
        for spacing in Spacing::ALL {
            let axes = tokens(spacing);
            assert_eq!(scales_in(&view, axes, EXTENT), scales(&view, axes));
            assert_eq!(positions_in(&view, axes, EXTENT), positions(&view, axes));
            // そろえた辺の内に、点がみな入る。
            let e = edges(&view, axes, [true, true, true]);
            for p in positions_in(&view, axes, e) {
                for k in 0..3 {
                    assert!(p[k].abs() <= e[k] + 1e-6, "{p:?} {e:?}");
                }
            }
        }
    }

    #[test]
    fn 刻みを決めた目盛りと_決めない目盛り() {
        let view = View::of_answer(&answer(&many(10)));
        let axis = a(("peakTotalInputTokens", Spacing::Linear));
        let scale = scales(&view, tokens(Spacing::Linear))[1];
        // 決めない時は今の目盛り（0〜900 は 100 ごと）。
        let free: Vec<f64> = ticks(&view, axis, scale).iter().map(|t| t.value).collect();
        assert_eq!(even_step(scale.lo, scale.hi), Some(100.0));
        assert_eq!(free.first(), Some(&0.0));
        assert!(near((free[1] - free[0]) as f32, 100.0, 1e-6), "{free:?}");
        assert_eq!(
            ticks_by(&view, axis, scale, None),
            ticks(&view, axis, scale)
        );
        // 200 に決めると 200 ごと、字もその細かさ。
        let fixed = ticks_by(&view, axis, scale, Some(200.0));
        let values: Vec<f64> = fixed.iter().map(|t| t.value).collect();
        assert_eq!(values, [0.0, 200.0, 400.0, 600.0, 800.0]);
        // 0 や NaN は決めない時と同じ。log の欄は刻みに因らない。
        assert_eq!(
            ticks_by(&view, axis, scale, Some(0.0)),
            ticks(&view, axis, scale)
        );
        assert_eq!(
            ticks_by(&view, axis, scale, Some(f64::NAN)),
            ticks(&view, axis, scale)
        );
        let log = a(("outputTokens", Spacing::Log));
        let ls = scales(&view, tokens(Spacing::Log))[0];
        assert_eq!(ticks_by(&view, log, ls, Some(200.0)), ticks(&view, log, ls));
        // 細かすぎる刻みは、決めない時と同じに戻る（目盛りを 1000 本より多く作らない）。
        assert_eq!(
            ticks_by(&view, axis, scale, Some(0.001)),
            ticks(&view, axis, scale)
        );
        assert_eq!(even_step(1.0, 1.0), None);
        // 広い軸の刻み（200）が、狭い軸の幅（0〜90 の出力の座標）より粗い時も、その刻みで置き（0 の 1 本）、
        // 幅の両端に字だけの細い目盛りを足す（軸ごとの細かい刻みに戻らない）。
        let out = a(("outputTokens", Spacing::Linear));
        let os = scales(&view, tokens(Spacing::Linear))[0];
        let narrow = ticks_by(&view, out, os, Some(200.0));
        let on_step: Vec<f64> = narrow
            .iter()
            .filter(|t| !t.minor)
            .map(|t| t.value)
            .collect();
        assert!(
            on_step.iter().all(|v| (v / 200.0).fract().abs() < 1e-9),
            "決めた刻みの所だけ: {narrow:?}"
        );
        assert!(
            narrow.iter().any(|t| t.minor && t.value == os.lo),
            "{narrow:?}"
        );
        assert!(
            narrow.iter().any(|t| t.minor && t.value == os.hi),
            "{narrow:?}"
        );
        assert!(narrow.iter().all(|t| !t.text.is_empty()), "{narrow:?}");
    }
    /// セッションの名が `n` 個の点（セッションごとに 1 点。モデルは 2 つを回して当てる）。
    fn sessions(n: usize) -> View {
        let rows: Vec<R> = (0..n)
            .map(|k| R {
                session: Box::leak(format!("a.{k}").into_boxed_str()),
                model: ["m-a", "m-b"][k % 2],
                cost: 1000 * (i64::try_from(k).unwrap() + 1),
                ..BASE
            })
            .collect();
        View::of_answer(&answer(&rows))
    }

    #[test]
    fn 帯は名ごとの区画を交互に塗り_境は区画の間だけ() {
        let view = sessions(2);
        let b = bands(&view, a("model")).expect("カテゴリの欄の帯");
        assert_eq!(
            b.cells,
            vec![
                Cell {
                    lo: -0.5,
                    hi: 0.5,
                    fill: true
                },
                Cell {
                    lo: 0.5,
                    hi: 1.5,
                    fill: false
                },
            ]
        );
        assert_eq!(b.dividers, vec![0.5]);
        // 区画は軸の幅をちょうど埋める。
        let (lo, hi) = view.range(a("model"));
        assert_eq!((b.cells[0].lo, b.cells[b.cells.len() - 1].hi), (lo, hi));

        let many = sessions(5);
        let b = bands(&many, a("session")).expect("カテゴリの欄の帯");
        assert_eq!(
            b.cells.iter().map(|c| c.fill).collect::<Vec<_>>(),
            vec![true, false, true, false, true]
        );
        assert_eq!(b.dividers, vec![0.5, 1.5, 2.5, 3.5]);
    }

    #[test]
    fn 名が_1_つなら境は無く_数と時刻の欄と空の答えは帯が無い() {
        let one = View::of_answer(&answer(&[BASE]));
        let b = bands(&one, a("model")).expect("カテゴリの欄の帯");
        assert_eq!(b.cells.len(), 1);
        assert!(b.dividers.is_empty());
        assert_eq!(bands(&one, a("cost")), None);
        assert_eq!(bands(&one, a("time")), None);
        let empty = View::of_answer(&Answer::default());
        assert_eq!(bands(&empty, a("model")), None);
    }

    #[test]
    fn 面ごとに塗る軸は_1_本() {
        use Plane::{Floor, WallX, WallY};
        // x・y がともにカテゴリ: 床は x、x の壁は x、y の壁は y。
        let both = [true, true, false];
        assert_eq!(painted(Floor, both), Some(0));
        assert_eq!(painted(WallX, both), Some(0));
        assert_eq!(painted(WallY, both), Some(1));
        // x に描かない（数の欄か、細すぎるカテゴリ）: 床は y、x の壁は z（描くなら）。
        assert_eq!(painted(Floor, [false, true, false]), Some(1));
        assert_eq!(painted(WallX, [false, true, true]), Some(2));
        assert_eq!(painted(WallX, [false, true, false]), None);
        assert_eq!(painted(WallY, [true, false, true]), Some(2));
        // z だけ: 床には塗らない。
        assert_eq!(painted(Floor, [false, false, true]), None);
        assert_eq!(painted(Floor, [false; 3]), None);
    }

    #[test]
    fn 名が多い軸は区画が細いので描かず_名が少ない軸は描く() {
        let axes = Axes {
            x: a("session"),
            y: a("model"),
            z: a("cost"),
        };
        // 名 40 のセッションは、既定の目と横 800 の枠で、区画 1 つが 6 点を割る。名 2 のモデルは描く。数の金額は描かない。
        assert!(cell_length(EXTENT, 0, 40, WIDE) < BAND_MIN);
        assert!(cell_length(EXTENT, 1, 2, WIDE) >= BAND_MIN);
        assert_eq!(
            banded(&sessions(40), axes, EXTENT, WIDE),
            [false, true, false]
        );
        // 床で塗る軸は、カテゴリかでなく帯を描くかで選ぶ: セッションの x は細いので、床はモデルの y で塗る。
        assert_eq!(
            painted(Plane::Floor, banded(&sessions(40), axes, EXTENT, WIDE)),
            Some(1)
        );
        // 名が 2 ならセッションも描く。
        assert_eq!(
            banded(&sessions(2), axes, EXTENT, WIDE),
            [true, true, false]
        );
        // 名が多いほど区画は短い（名の数で割る）。
        let l2 = cell_length(EXTENT, 0, 2, WIDE);
        assert!(
            near(cell_length(EXTENT, 0, 40, WIDE) * 20.0, l2, 1e-3),
            "{l2}"
        );
    }

    #[test]
    fn 区画の長さは既定の目で量り_枠と辺で替わる_写らない時は_0() {
        // 既定の目で、箱の中心を通る軸の線分を写した長さを名の数で割った物。
        let eye = Eye::default();
        let from = spot(&eye, [-EXTENT[0], 0.0, 0.0], WIDE);
        let to = spot(&eye, [EXTENT[0], 0.0, 0.0], WIDE);
        let whole = (to.x - from.x).hypot(to.y - from.y);
        assert!(near(cell_length(EXTENT, 0, 4, WIDE), whole / 4.0, 1e-3));
        // 枠が大きいほど長い。辺が短いほど短い。
        let big = Rect::new([0.0, 0.0], [1600.0, 1000.0]);
        assert!(cell_length(EXTENT, 0, 4, big) > cell_length(EXTENT, 0, 4, WIDE));
        let short = [0.5, 1.0, 0.7];
        assert!(cell_length(short, 0, 4, WIDE) < cell_length(EXTENT, 0, 4, WIDE));
        // 名が無い・軸の番号が外・幅の無い枠は 0。
        assert_eq!(cell_length(EXTENT, 0, 0, WIDE), 0.0);
        assert_eq!(cell_length(EXTENT, 3, 4, WIDE), 0.0);
        assert_eq!(
            cell_length(EXTENT, 0, 4, Rect::new([0.0, 0.0], [0.0, 0.0])),
            0.0
        );
    }
}
