//! そろえる軸: 同じ単位で同じ刻み方の数の軸どうしを、1 単位（log なら 1 桁）が同じ長さになるように描く選び。
//!
//! 図の軸（散布図は X・Y の 2 本、空間は X・Y・Z の 3 本）を、並びの順の配列で受ける。軸の番号は、その配列の位置。
//! 画面（egui）を持たない純な計算で、どの入力でも panic しない。描き方（散布図の縦横比・空間の辺）は、散布図は画面が、
//! 空間は [`crate::space::edges`] が決める。
//!
//! そろえられる軸は、単位（[`View::unit`]。列の `unit` か `currency`）と刻み方（[`Spacing`]）がどちらも同じ数の軸が
//! 2 本以上ある組の軸だけ（`unit` の列と `currency` の列は、そろえない）。
//! 軸は 3 本までなので、そういう組は図に 1 つしか無い（2 組できるには 4 本要る）。
use crate::dim::{Axis, Kind, Spacing, Unit};
use crate::view::View;

/// 潰れるとみなす幅の比。組の中で、ある軸の座標の幅が、いちばん広い軸の幅のこれより狭い時、そろえると、その軸は
/// 図の上で 1/20 より短くなる。既定では、その軸をそろえない（[`defaults`]）。
pub const SQUASH: f64 = 1.0 / 20.0;

/// 軸の単位と刻み方の組（単位の在る数の列でなければ無い）。
fn class(view: &View, axis: Axis) -> Option<(Unit<'_>, Spacing)> {
    view.unit(axis.column).map(|unit| (unit, axis.spacing))
}

/// 軸ごとに、そろえられるか（単位と刻み方が同じ軸が、ほかに 1 本以上ある）。
pub fn eligible(view: &View, axes: &[Axis]) -> Vec<bool> {
    axes.iter()
        .enumerate()
        .map(|(k, &a)| {
            class(view, a).is_some_and(|c| {
                axes.iter()
                    .enumerate()
                    .any(|(j, &b)| j != k && class(view, b) == Some(c))
            })
        })
        .collect()
}

/// そろえられない訳。画面に出す字は、画面（`hexascope-app` の `i18n`）が引く。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unaligned {
    /// 数の欄でない。
    NotNumber,
    /// 数の欄だが、単位（`unit`・`currency`）が無い。
    NoUnit,
    /// 同じ単位の軸は在るが、刻み方が違う。
    Spacing,
    /// 同じ単位の軸が無い。
    Unit,
}

/// そろえられない訳（そろえられる軸なら無い）。チェックを灰にした時に、指を乗せると出す。
pub fn why_not(view: &View, axes: &[Axis], k: usize) -> Option<Unaligned> {
    let axis = *axes.get(k)?;
    if eligible(view, axes).get(k).copied().unwrap_or(false) {
        return None;
    }
    let Some(unit) = view.unit(axis.column) else {
        return Some(if view.kind(axis.column) == Some(Kind::Number) {
            Unaligned::NoUnit
        } else {
            Unaligned::NotNumber
        });
    };
    // 同じ単位の軸は在るが、刻み方が違う。
    let same_unit = axes
        .iter()
        .enumerate()
        .any(|(j, b)| j != k && view.unit(b.column) == Some(unit));
    Some(if same_unit {
        Unaligned::Spacing
    } else {
        Unaligned::Unit
    })
}

/// 軸の座標の幅（[`View::range`] の上 − 下。等間隔は値の幅、log は桁の数）。数でない・幅の無い時は 0。
pub fn width(view: &View, axis: Axis) -> f64 {
    let (lo, hi) = view.range(axis);
    let w = hi - lo;
    if w.is_finite() && w > 0.0 { w } else { 0.0 }
}

/// 印の付いた軸の幅のうち、いちばん広い物（印が無ければ 0）。
fn widest(view: &View, axes: &[Axis], marks: &[bool]) -> f64 {
    axes.iter()
        .zip(marks)
        .filter(|(_, m)| **m)
        .map(|(a, _)| width(view, *a))
        .fold(0.0, f64::max)
}

/// 軸 `k` が、印の付いた軸の中で潰れるか（幅の比が [`SQUASH`] より小さい）。
fn squashed(view: &View, axes: &[Axis], marks: &[bool], k: usize) -> bool {
    let top = widest(view, axes, marks);
    top > 0.0 && width(view, axes[k]) / top < SQUASH
}

/// 2 本以上残らなければ、どれも外す（そろえるには 2 本要る）。
fn at_least_two(mut marks: Vec<bool>) -> Vec<bool> {
    if marks.iter().filter(|m| **m).count() < 2 {
        marks.iter_mut().for_each(|m| *m = false);
    }
    marks
}

/// 人がまだチェックに触っていない時のチェック: そろえられる軸をみなチェックし、潰れる軸は外す。外した後に 2 本残らなければ、
/// どれもチェックしない。
pub fn defaults(view: &View, axes: &[Axis]) -> Vec<bool> {
    let can = eligible(view, axes);
    let marks = (0..axes.len())
        .map(|k| can[k] && !squashed(view, axes, &can, k))
        .collect();
    at_least_two(marks)
}

/// 効いている軸: チェックしてあって、そろえられる軸。2 本に満たなければ、どれも効かない。
pub fn effective(view: &View, axes: &[Axis], checks: &[bool]) -> Vec<bool> {
    let can = eligible(view, axes);
    at_least_two(
        (0..axes.len())
            .map(|k| can[k] && checks.get(k).copied().unwrap_or(false))
            .collect(),
    )
}

/// そろえの状態（チェックの下の 1 行の種類）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    /// そろえている（効いている軸が 2 本以上）。
    Aligned,
    /// そろえられるが、そろえていない。
    Free,
    /// そろえていないのは、そろえると軸 `axis` が潰れるため（`ratio` はその軸の幅 ÷ いちばん広い軸の幅）。
    Squashed { axis: usize, ratio: f64 },
    /// そろえられる軸が無い（単位と刻み方が同じ数の軸が 2 本無い）。
    Unavailable,
}

impl Note {
    /// id（`data-align-note` に書く）。
    pub fn id(self) -> &'static str {
        match self {
            Note::Aligned => "aligned",
            Note::Free => "free",
            Note::Squashed { .. } => "squashed",
            Note::Unavailable => "none",
        }
    }
}

/// 効いている軸 `on`（[`effective`]）の時の状態。
pub fn note(view: &View, axes: &[Axis], on: &[bool]) -> Note {
    let can = eligible(view, axes);
    if !can.iter().any(|c| *c) {
        return Note::Unavailable;
    }
    if on.iter().filter(|m| **m).count() >= 2 {
        return Note::Aligned;
    }
    // 「潰れるので伸ばしている」のは、既定で潰れる軸を外すと 2 本残らない時（既定がどれもそろえない時）だけ。人が
    // チェックを外した時・ほかの軸でまだそろえられる時は、そろえていないだけ。
    if defaults(view, axes).iter().any(|m| *m) {
        return Note::Free;
    }
    let top = widest(view, axes, &can);
    let narrowest = (0..axes.len())
        .filter(|&k| can[k] && squashed(view, axes, &can, k))
        .map(|k| (k, width(view, axes[k]) / top))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    match narrowest {
        Some((axis, ratio)) => Note::Squashed { axis, ratio },
        None => Note::Free,
    }
}

/// `min` 以上で、いちばん小さい 1・2・5 に 10 の冪を掛けた数（目盛りの刻み）。`min` が 0 より大きい数でなければ 1。
pub fn step_at_least(min: f64) -> f64 {
    if !(min.is_finite() && min > 0.0) {
        return 1.0;
    }
    let power = 10f64.powf(min.log10().floor());
    for f in [1.0, 2.0, 5.0, 10.0] {
        // 割り算の丸めの余裕（2.0000000001 を 2 と読む）。
        if f * power >= min * (1.0 - 1e-9) {
            return f * power;
        }
    }
    10.0 * power
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::Answer;

    const LOG: Spacing = Spacing::Log;
    const LIN: Spacing = Spacing::Linear;

    /// 使用量の frame の列（行は無い）。軸の単位を引く。
    fn u() -> View {
        View::of_answer(&Answer::default())
    }

    /// 使用量の frame の、id の列の軸。
    fn ax(id: &str, spacing: Spacing) -> Axis {
        Axis::new(u().index(id).unwrap(), spacing)
    }

    /// 入力・出力・cache 読み・最大の total input tokens・金額・リクエスト数を、点ごとに渡して答えを組む（セッションは点ごとに違う名）。
    /// 値は (入力, 出力, cache 読み, 最大の total input tokens, 金額（マイクロ USD）, リクエスト数)。
    fn view(points: &[(i64, i64, i64, i64, i64, i64)]) -> View {
        let mut a = Answer::default();
        a.models.push("m".to_owned());
        a.roles.push("se".to_owned());
        a.keys.push("t-1".to_owned());
        a.agents.push("main".to_owned());
        for (k, &(input, output, read, context, cost, turns)) in points.iter().enumerate() {
            a.sessions.push(format!("a.{k}"));
            a.rows.t.push("2026-11-22T10:05:00Z".to_owned());
            a.rows.session.push(u32::try_from(k).unwrap());
            a.rows.model.push(0);
            a.rows.role.push(0);
            a.rows.key.push(0);
            a.rows.agent.push(0);
            a.rows.cost_micro_usd.push(cost);
            a.rows.input_tokens.push(input);
            a.rows.output_tokens.push(output);
            a.rows.cache_read_tokens.push(read);
            a.rows.cache_write_tokens.push(0);
            a.rows.cache_read_cost_micro_usd.push(0);
            a.rows.cache_write_cost_micro_usd.push(0);
            a.rows.output_cost_micro_usd.push(0);
            a.rows.input_cost_micro_usd.push(0);
            a.rows.api_request_count.push(turns);
            a.rows.peak_total_input_tokens.push(context);
        }
        View::of_answer(&a)
    }

    /// 入力 0〜640・出力 0〜340k（等間隔だと横が 1/500 に潰れる組）・cache 読み 1k〜1M・最大の total input tokens 10k〜100k。
    fn sample() -> View {
        view(&[
            (2, 100, 1_000, 10_000, 1_000, 1),
            (640, 340_000, 1_000_000, 100_000, 2_000_000, 300),
        ])
    }

    #[test]
    fn そろえられるのは_単位と刻み方が同じ数の軸だけ() {
        let t = |d| ax(d, LOG);
        // 2 本: トークンどうし（log）・トークンと USD・時刻とトークン・刻み方が違うトークンどうし。
        assert_eq!(
            eligible(&u(), &[t("inputTokens"), t("outputTokens")]),
            [true, true]
        );
        assert_eq!(
            eligible(&u(), &[t("inputTokens"), t("cost")]),
            [false, false]
        );
        assert_eq!(
            eligible(&u(), &[ax("time", LIN), t("outputTokens")]),
            [false, false]
        );
        assert_eq!(
            eligible(&u(), &[ax("inputTokens", LIN), t("outputTokens")]),
            [false, false]
        );
        // 同じ欄どうしも、そろえられる。
        assert_eq!(eligible(&u(), &[t("cost"), t("cost")]), [true, true]);
        // 金額の内訳は USD: 内訳どうし・金額とはそろえられ、同じ物のトークンとはそろえられない。
        assert_eq!(
            eligible(&u(), &[ax("cacheReadCost", LIN), ax("cacheWriteCost", LIN)]),
            [true, true]
        );
        assert_eq!(
            eligible(&u(), &[t("outputCost"), t("inputCost"), t("cost")]),
            [true, true, true]
        );
        assert_eq!(
            eligible(&u(), &[t("cacheReadCost"), t("cacheReadTokens")]),
            [false, false]
        );
        // 3 本: 3 本とも・2 本だけ（Z が USD）・無い（カテゴリ）。
        assert_eq!(
            eligible(
                &u(),
                &[
                    ax("cacheWriteTokens", LIN),
                    ax("peakTotalInputTokens", LIN),
                    ax("outputTokens", LIN)
                ]
            ),
            [true, true, true]
        );
        assert_eq!(
            eligible(&u(), &[t("inputTokens"), t("outputTokens"), t("cost")]),
            [true, true, false]
        );
        assert_eq!(
            eligible(
                &u(),
                &[ax("model", LIN), ax("role", LIN), t("outputTokens")]
            ),
            [false, false, false]
        );
        // 時刻とカテゴリの欄は、刻み方の値に因らず単位が無い。
        assert_eq!(
            eligible(&u(), &[ax("time", LOG), ax("time", LOG)]),
            [false, false]
        );
    }

    #[test]
    fn 単位の字か通貨が同じ軸どうしだけ_unit_と_currency_は字が同じでもそろえない() {
        let frame = serde_json::json!({
            "protocol": "hexascope/1", "source": {"name": "s"},
            "from": "2026-12-01T00:00:00Z", "to": "2026-12-02T00:00:00Z",
            "fields": [
                {"name": "a", "type": "number", "role": "measure", "unit": "USD"},
                {"name": "b", "type": "number", "role": "measure", "unit": "USD"},
                {"name": "c", "type": "number", "role": "measure", "currency": "USD"},
                {"name": "d", "type": "number", "role": "measure", "currency": "USD"},
                {"name": "e", "type": "number", "role": "measure"},
                {"name": "f", "type": "number", "role": "measure", "unit": "min"}
            ],
            "values": [[1.0], [2.0], [3.0], [4.0], [5.0], [6.0]]
        });
        let v = View::from_frame(&crate::Frame::parse(&frame.to_string()).unwrap());
        let ax = |id: &str| v.axis((id, LIN));
        assert_eq!(eligible(&v, &[ax("a"), ax("b")]), [true, true]);
        assert_eq!(eligible(&v, &[ax("c"), ax("d")]), [true, true]);
        assert_eq!(eligible(&v, &[ax("a"), ax("c")]), [false, false]);
        assert_eq!(eligible(&v, &[ax("a"), ax("f")]), [false, false]);
        // 単位の無い数の列は、そろえない。訳は「数の欄でない」でなく「単位の無い欄」（review-24）。
        assert_eq!(eligible(&v, &[ax("e"), ax("e")]), [false, false]);
        assert_eq!(why_not(&v, &[ax("e"), ax("a")], 0), Some(Unaligned::NoUnit));
        assert_eq!(why_not(&v, &[ax("a"), ax("c")], 0), Some(Unaligned::Unit));
    }

    #[test]
    fn そろえられない訳() {
        let axes = [
            ax("inputTokens", LIN),
            ax("outputTokens", LOG),
            ax("model", LIN),
        ];
        assert_eq!(why_not(&u(), &axes, 0), Some(Unaligned::Spacing));
        assert_eq!(why_not(&u(), &axes, 2), Some(Unaligned::NotNumber));
        let axes = [ax("inputTokens", LOG), ax("cost", LOG)];
        assert_eq!(why_not(&u(), &axes, 0), Some(Unaligned::Unit));
        let axes = [ax("inputTokens", LOG), ax("outputTokens", LOG)];
        assert_eq!(why_not(&u(), &axes, 0), None);
        assert_eq!(why_not(&u(), &axes, 5), None, "無い軸は訳も無い");
    }

    #[test]
    fn 既定は_そろえられる軸をみなチェックし_潰れる軸は外す() {
        let v = sample();
        // log どうし: 入力 2〜640（2.5 桁）と出力 100〜340k（3.5 桁）は潰れない。
        let axes = [ax("inputTokens", LOG), ax("outputTokens", LOG)];
        assert_eq!(defaults(&v, &axes), [true, true]);
        // 等間隔どうし: 入力 638 と出力 339,900 は 1/500 ほどで潰れる。外すと 1 本なので、どれもチェックしない。
        let axes = [ax("inputTokens", LIN), ax("outputTokens", LIN)];
        assert_eq!(defaults(&v, &axes), [false, false]);
        // 3 本: 入力は潰れて外れ、出力と cache 読み（等間隔の 999k）は残る。
        let axes = [
            ax("inputTokens", LIN),
            ax("outputTokens", LIN),
            ax("cacheReadTokens", LIN),
        ];
        assert_eq!(defaults(&v, &axes), [false, true, true]);
        // そろえられない組は、どれもチェックしない。
        let axes = [ax("inputTokens", LOG), ax("cost", LOG)];
        assert_eq!(defaults(&v, &axes), [false, false]);
    }

    #[test]
    fn log_どうしの潰れは_値でなく桁の数で比べる() {
        // cache 読み 1k〜1M（3 桁）と最大の total input tokens 10k〜100k（1 桁）: 値の幅の比は 90k ÷ 999k ≒ 1/11 だが、log で
        // そろえるのは 1 桁の長さなので、桁の数の比（1/3）で比べ、潰れない。最大の total input tokens が 10k〜11k なら、桁の数は
        // 0.04 桁 ÷ 3 桁 ≒ 1/72 で潰れる。
        let v = sample();
        let axes = [ax("cacheReadTokens", LOG), ax("peakTotalInputTokens", LOG)];
        assert_eq!(defaults(&v, &axes), [true, true], "3 桁と 1 桁は潰れない");
        let narrow = view(&[(1, 1, 1_000, 10_000, 1, 1), (1, 1, 1_000_000, 11_000, 1, 1)]);
        assert_eq!(defaults(&narrow, &axes), [false, false]);
        assert!(matches!(
            note(&narrow, &axes, &[false, false]),
            Note::Squashed { axis: 1, ratio } if ratio < SQUASH
        ));
    }

    #[test]
    fn 効くのは_チェックしてあって_そろえられる軸が_2_本以上の時だけ() {
        let axes = [
            ax("inputTokens", LOG),
            ax("outputTokens", LOG),
            ax("cost", LOG),
        ];
        assert_eq!(
            effective(&u(), &axes, &[true, true, false]),
            [true, true, false]
        );
        // そろえられない軸のチェックは効かない（印は人の物として残してよい）。
        assert_eq!(
            effective(&u(), &axes, &[true, true, true]),
            [true, true, false]
        );
        // 1 本だけでは、そろえない。
        assert_eq!(
            effective(&u(), &axes, &[true, false, true]),
            [false, false, false]
        );
        // 刻み方を片方だけ替えると、組から外れて効かなくなる（印は残っている）。
        let changed = [ax("inputTokens", LIN), ax("outputTokens", LOG)];
        assert_eq!(effective(&u(), &changed, &[true, true]), [false, false]);
        // チェックの配列が短くても、panic しない。
        assert_eq!(effective(&u(), &axes, &[true]), [false, false, false]);
    }

    #[test]
    fn 状態の種類() {
        let v = sample();
        let log = [ax("inputTokens", LOG), ax("outputTokens", LOG)];
        assert_eq!(note(&v, &log, &[true, true]), Note::Aligned);
        assert_eq!(note(&v, &log, &[false, false]), Note::Free);
        let lin = [ax("inputTokens", LIN), ax("outputTokens", LIN)];
        match note(&v, &lin, &[false, false]) {
            Note::Squashed { axis, ratio } => {
                assert_eq!(axis, 0);
                assert!((ratio - 638.0 / 339_900.0).abs() < 1e-9, "{ratio}");
            }
            other => panic!("{other:?}"),
        }
        // 人が潰れる組をそろえた時は、そろえている。
        assert_eq!(note(&v, &lin, &[true, true]), Note::Aligned);
        // 3 本で、既定は出力と cache 読みをそろえる。人がみな外しても、潰れるせいではないので「そろえていない」。
        let three = [
            ax("inputTokens", LIN),
            ax("outputTokens", LIN),
            ax("cacheReadTokens", LIN),
        ];
        assert_eq!(note(&v, &three, &[false, false, false]), Note::Free);
        let none = [ax("time", LIN), ax("cost", LOG)];
        assert_eq!(note(&v, &none, &[false, false]), Note::Unavailable);
        assert_eq!(
            [
                Note::Aligned,
                Note::Free,
                Note::Squashed {
                    axis: 0,
                    ratio: 0.1
                },
                Note::Unavailable
            ]
            .map(Note::id),
            ["aligned", "free", "squashed", "none"]
        );
    }

    #[test]
    fn 点が無い時と幅の無い時も_panic_しない() {
        let empty = view(&[]);
        let axes = [ax("inputTokens", LIN), ax("outputTokens", LIN)];
        assert_eq!(defaults(&empty, &axes), [true, true], "幅は 0〜1 で同じ");
        let one = view(&[(5, 5, 5, 5, 5, 5)]);
        assert_eq!(defaults(&one, &axes), [true, true], "幅は 1 で同じ");
        assert_eq!(eligible(&u(), &[]), Vec::<bool>::new());
        assert_eq!(note(&one, &[], &[]), Note::Unavailable);
    }

    #[test]
    fn 刻みは_1_2_5_のいちばん小さい物() {
        assert_eq!(step_at_least(1.0), 1.0);
        assert_eq!(step_at_least(1.1), 2.0);
        assert_eq!(step_at_least(3.0), 5.0);
        assert_eq!(step_at_least(6.0), 10.0);
        assert_eq!(step_at_least(0.03), 0.05);
        assert_eq!(step_at_least(120_000.0), 200_000.0);
        assert_eq!(step_at_least(2.0000000001), 2.0);
        assert_eq!(step_at_least(0.0), 1.0);
        assert_eq!(step_at_least(f64::NAN), 1.0);
    }
}
