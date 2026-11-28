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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rows::Answer;

    /// 試験の行 1 つ（名は字で書く。表への番号は [`answer`] が振る）。
    #[derive(Clone, Copy)]
    struct R {
        t: &'static str,
        actor: &'static str,
        model: &'static str,
        role: &'static str,
        agent: &'static str,
        cost: i64,
        output: i64,
        context: i64,
    }

    const BASE: R = R {
        t: "2026-11-22T10:05:00Z",
        actor: "se.1",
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
            a.rows.actor.push(number(&mut a.actors, r.actor));
            a.rows.model.push(number(&mut a.models, r.model));
            a.rows.role.push(number(&mut a.roles, r.role));
            a.rows.key.push(number(&mut a.keys, "t-1"));
            a.rows.agent.push(number(&mut a.agents, r.agent));
            a.rows.cost_micro_usd.push(r.cost);
            a.rows.input_tokens.push(0);
            a.rows.output_tokens.push(r.output);
            a.rows.cache_read_tokens.push(0);
            a.rows.cache_write_tokens.push(0);
            a.rows.turns.push(1);
            a.rows.max_context.push(r.context);
        }
        a
    }

    /// 席の名が違う点を `n` 個（モデルは 3 つ・役割は 2 つ・手伝いの種類は 2 つを回して当て、数はみな違う）。
    fn many(n: usize) -> Vec<R> {
        const ACTORS: [&str; 12] = [
            "a.1", "a.2", "a.3", "a.4", "a.5", "a.6", "a.7", "a.8", "a.9", "a.10", "a.11", "a.12",
        ];
        (0..n)
            .map(|k| R {
                actor: ACTORS[k % ACTORS.len()],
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
        assert!(near(eye.yaw(), -0.62 - 120.0 * TURN_PER_POINT, 1e-5));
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
        let view = View::new(&answer(&many(30)));
        let all = [
            Axes {
                x: Dim::Model,
                y: Dim::Role,
                z: Dim::OutputTokens,
            },
            Axes {
                x: Dim::Time,
                y: Dim::Cost,
                z: Dim::MaxContext,
            },
            Axes {
                x: Dim::Actor,
                y: Dim::Agent,
                z: Dim::Key,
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
        let view = View::new(&answer(&many(10)));
        let axes = Axes {
            x: Dim::Cost,
            y: Dim::OutputTokens,
            z: Dim::MaxContext,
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
        let one = View::new(&answer(&[BASE]));
        assert_eq!(positions(&one, axes), [[0.0, 0.0, 0.0]]);
        // 空の答え。
        let empty = View::new(&Answer::default());
        assert!(positions(&empty, axes).is_empty());
        let cats = Axes {
            x: Dim::Model,
            y: Dim::Role,
            z: Dim::Agent,
        };
        assert!(positions(&empty, cats).is_empty());
        inside_box(&positions(&one, cats));
    }

    #[test]
    fn 軸の写し_幅の両端が箱の壁_数でない値と幅の無い写しでも箱の内() {
        let view = View::new(&answer(&many(10)));
        let axes = Axes {
            x: Dim::Model,
            y: Dim::Cost,
            z: Dim::MaxContext,
        };
        let s = scales(&view, axes);
        for (k, dim) in axes.dims().into_iter().enumerate() {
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
        let view = View::new(&answer(&many(30)));
        let axes = Axes {
            x: Dim::Model,
            y: Dim::Role,
            z: Dim::Cost,
        };
        let points = positions(&view, axes);
        let s = scales(&view, axes);
        for (k, dim) in [(0, Dim::Model), (1, Dim::Role)] {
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
        assert!((0..view.len()).all(|i| points[i][2] == s[2].at(view.value(Dim::Cost, i))));
        // 軸ごとに、散らしは別の値。
        assert!(
            (0..view.len()).any(|i| spread(&view, i, 0) != spread(&view, i, 1)),
            "軸の印が混ざっていない"
        );
        // 無い点・無い軸は 0。
        assert_eq!(spread(&view, view.len(), 0), 0.0);
        assert_eq!(spread(&view, 0, 3), 0.0);
    }

    /// 点 `i` のまとめの鍵の字（席・時刻・モデル・手伝いの種類）。
    fn key_of(view: &View, i: usize) -> (String, i64, String, String) {
        (
            view.text(Dim::Actor, i),
            view.points()[i].t_ms,
            view.text(Dim::Model, i),
            view.text(Dim::Agent, i),
        )
    }

    #[test]
    fn 散らしは点のまとめの鍵の字で決まり_行を足しても前から在った点は動かない() {
        let rows = many(12);
        // 足す行: 前から在るモデル・役割・手伝いの種類で、新しい席。金額は 0（カテゴリの並びを変えない）。
        let extra = R {
            actor: "new.1",
            model: "m-b",
            ..BASE
        };
        let base = View::new(&answer(&rows));
        let again = View::new(&answer(&rows));
        let axes = Axes {
            x: Dim::Model,
            y: Dim::Role,
            z: Dim::Agent,
        };
        assert_eq!(
            positions(&base, axes),
            positions(&again, axes),
            "2 度作って同じ"
        );
        let front = View::new(&answer(&[&[extra][..], &rows].concat()));
        let back = View::new(&answer(&[&rows[..], &[extra]].concat()));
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

    #[test]
    fn カテゴリの目盛りは名ごとに_並びの前ほど優先() {
        let view = View::new(&answer(&many(30)));
        let axes = Axes {
            x: Dim::Model,
            y: Dim::Cost,
            z: Dim::OutputTokens,
        };
        let s = scales(&view, axes);
        let t = ticks(&view, Dim::Model, s[0]);
        assert_eq!(
            t.iter().map(|t| t.value).collect::<Vec<_>>(),
            [0.0, 1.0, 2.0]
        );
        assert_eq!(
            t.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
            view.categories(Dim::Model)
        );
        assert!(t.windows(2).all(|w| w[0].priority > w[1].priority), "{t:?}");
        assert!(t.iter().all(|t| t.at == s[0].at(t.value)));
    }

    #[test]
    fn 数の目盛り_log_の欄は_10_倍ごと_ほかは幅を_4_つに割った所() {
        let view = View::new(&answer(&many(10)));
        // 出力トークンは 10 から 100 まで（log の座標で 1 から 2）。
        let axes = Axes {
            x: Dim::OutputTokens,
            y: Dim::MaxContext,
            z: Dim::Time,
        };
        let s = scales(&view, axes);
        let t = ticks(&view, Dim::OutputTokens, s[0]);
        assert_eq!(t.iter().map(|t| t.value).collect::<Vec<_>>(), [1.0, 2.0]);
        assert_eq!(
            t.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
            ["10", "100"]
        );
        let t = ticks(&view, Dim::MaxContext, s[1]);
        assert_eq!(
            t.iter().map(|t| t.value).collect::<Vec<_>>(),
            [0.0, 225.0, 450.0, 675.0, 900.0]
        );
        assert_eq!(t[4].text, "900");
        // 目盛りはみな、箱の内。
        for dim in [Dim::OutputTokens, Dim::MaxContext] {
            let k = if dim == Dim::OutputTokens { 0 } else { 1 };
            for tick in ticks(&view, dim, s[k]) {
                assert!(tick.at.abs() <= EXTENT[k] + 1e-6, "{tick:?}");
            }
        }
    }

    #[test]
    fn 時刻の目盛りは_太い線ほど優先() {
        let view = View::new(&answer(&[
            BASE,
            R {
                t: "2026-11-29T10:05:00Z",
                actor: "se.2",
                ..BASE
            },
        ]));
        let axes = Axes {
            x: Dim::Time,
            y: Dim::Cost,
            z: Dim::Turns,
        };
        let s = scales(&view, axes);
        let t = ticks(&view, Dim::Time, s[0]);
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
        assert_eq!(t[0].text, view.tick(Dim::Time, t[0].value));
    }

    #[test]
    fn 目盛りは空の答え_数でない写しでも_panic_しない() {
        let empty = View::new(&Answer::default());
        let s = Scale {
            lo: -0.5,
            hi: 0.5,
            extent: 1.0,
        };
        assert!(ticks(&empty, Dim::Model, s).is_empty(), "名が無い");
        let bad = Scale {
            lo: f64::NAN,
            hi: f64::INFINITY,
            extent: 1.0,
        };
        for dim in Dim::ALL {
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
}
