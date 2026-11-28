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

#[cfg(test)]
mod tests {
    use super::*;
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
    fn 数の短い字() {
        for (x, text) in [
            (0.0, "0"),
            (0.001, "0.001"),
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
}
