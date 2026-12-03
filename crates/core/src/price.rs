//! 値段の表と、行の額（`costMicroUsd`）を 4 つの内訳（cache 読み・cache 書き・出力・入力）に按分する計算と、
//! 値段の表が記録の額と合っているかの見張り。
//!
//! 額は roster が席の記録から数えて castlist に送る（roster の `cli/src/usage.ts` の `PRICES` で回ごとに計算した和）。
//! castlist の行は合計の額しか持たないので、ここで同じ値段の表を持ち、行のトークンから 4 つの素の額を出して、
//! 記録の額をその割合で割り振る。割増（Haiku の長い文脈・速い回）は 1 行の回にみな同じに掛かる（roster は、model・
//! 速さごとに行を分ける）ので、割合に効かない。按分には使わず、見張り（[`split`] の [`Status::Mispriced`]）だけに使う。
//!
//! 値段は、100 万トークンあたりの 1/1000 ドルの整数で持つ（0.125 ドルは 125）。素の額は、トークン × 値段で、
//! 単位は 1/1000 µ$（100 万分の 1 ドルの 1/1000）。按分は整数の割り算でするので、4 つの和は、どの行でも記録の額に合う。

use crate::rows::Row;

/// model 1 つの値段（100 万トークンあたりの 1/1000 ドル）。roster の `cli/src/usage.ts` の `PRICES` の写し。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Price {
    /// model の名の頭（日付の付いた名にも当たる）。
    pub model: &'static str,
    /// この値段が効き始める日（ISO の日付。UTC）。
    pub from: &'static str,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write_5m: i64,
    pub cache_write_1h: i64,
    /// 長い文脈の割増の倍（文脈が roster の `longFrom` を越えた回だけ）。無ければ割増は無い。
    pub long_times: Option<i64>,
    /// 速い回（`speed` が `fast`）の倍。
    pub fast_times: i64,
}

/// 値段の表。**roster の `cli/src/usage.ts` の `PRICES` と同じに保つ**（値段が替わったら、前の行は消さずに新しい `from` の行を
/// 足す。どちらか一方だけを替えると、合計は合ったまま内訳の割合がずれる。ずれは [`Status::Mispriced`] で見つける）。
pub const PRICES: &[Price] = &[
    Price {
        model: "claude-fable-5-2",
        from: "2026-01-01",
        input: 8_000,
        output: 40_000,
        cache_read: 200,
        cache_write_5m: 10_000,
        cache_write_1h: 16_000,
        long_times: None,
        fast_times: 2,
    },
    Price {
        model: "claude-opus-5-5",
        from: "2026-01-01",
        input: 4_000,
        output: 20_000,
        cache_read: 200,
        cache_write_5m: 5_000,
        cache_write_1h: 8_000,
        long_times: None,
        fast_times: 2,
    },
    Price {
        model: "claude-sonnet-5-5",
        from: "2026-01-01",
        input: 2_000,
        output: 10_000,
        cache_read: 100,
        cache_write_5m: 2_500,
        cache_write_1h: 4_000,
        long_times: None,
        fast_times: 1,
    },
    Price {
        model: "claude-haiku-5-5",
        from: "2026-01-01",
        input: 100,
        output: 500,
        cache_read: 10,
        cache_write_5m: 125,
        cache_write_1h: 200,
        long_times: Some(5),
        fast_times: 1,
    },
];

/// その model の、その日（`YYYY-MM-DD`。UTC）に効いている値段。roster の `priceOf` と同じ引き方: 名の頭が合う行のうち、
/// 名の長い物、その内で `from` がその日以前の新しい物。無ければ無い。
pub fn price_of<'p>(prices: &'p [Price], model: &str, day: &str) -> Option<&'p Price> {
    prices
        .iter()
        .filter(|p| model.starts_with(p.model) && p.from <= day)
        .max_by(|a, b| a.model.len().cmp(&b.model.len()).then(a.from.cmp(b.from)))
}

/// 内訳の並び（[`Split::parts`] の位置）。
pub const PARTS: [&str; 4] = ["cacheRead", "cacheWrite", "output", "input"];

/// 行の按分の結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    /// 額の内訳（100 万分の 1 ドル）。並びは [`PARTS`]（cache 読み・cache 書き・出力・入力）。
    pub parts: [i64; 4],
    pub status: Status,
}

/// 按分した行の、値段の表との合い方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// 値段の表の額（と割増）が、記録の額に丸めの内で合った。記録の額が 0 の行も、見張らずにこれ（roster は、回を数えた
    /// 時に値段を知らなかった model の回を 0 で送る。hexascope の表のずれではない。内訳は 4 つとも 0 で、和は合う）。
    Priced,
    /// 値段の表に、その model が無い。内訳は 4 つとも 0（和は記録の額に合わない）。
    Unpriced,
    /// 値段の表の額が、記録の額に丸めの内で合わない（表が古い見込み）。内訳は表の割合で按分したまま（和は記録の額）。
    /// ただし、割り振れない行（トークンが無いのに額が在る・額が負・掛け算が i128 を溢れる）は、4 つとも 0 で、和は合わない。
    Mispriced,
}

/// 行の額を 4 つの内訳に按分する（値段の表は [`PRICES`]）。
pub fn split(row: &Row<'_>) -> Split {
    split_with(PRICES, row)
}

/// [`split`] の、値段の表を渡す形（試験のため）。
pub fn split_with(prices: &[Price], row: &Row<'_>) -> Split {
    let day = row.t.get(..10).unwrap_or("");
    let Some(p) = price_of(prices, row.model, day) else {
        return Split {
            parts: [0; 4],
            status: Status::Unpriced,
        };
    };
    let tokens = |n: i64| i128::from(n.max(0));
    let base = [
        tokens(row.cache_read_tokens) * i128::from(p.cache_read),
        tokens(row.cache_write_5m_tokens) * i128::from(p.cache_write_5m)
            + tokens(row.cache_write_1h_tokens) * i128::from(p.cache_write_1h),
        tokens(row.output_tokens) * i128::from(p.output),
        tokens(row.input_tokens) * i128::from(p.input),
    ];
    // 記録の額が 0: roster が値段を知らなかった回（か、トークンも 0）。割る物も見張る物も無い。
    if row.cost_micro_usd == 0 {
        return Split {
            parts: [0; 4],
            status: Status::Priced,
        };
    }
    match allocate(row.cost_micro_usd, base) {
        Some(parts) if fits(p, row, base.iter().sum()) => Split {
            parts,
            status: Status::Priced,
        },
        Some(parts) => Split {
            parts,
            status: Status::Mispriced,
        },
        None => Split {
            parts: [0; 4],
            status: Status::Mispriced,
        },
    }
}

/// 記録の額が、値段の表の額（素の和 × 速さの倍。長い文脈の割増の在る model は、その倍までの幅）に、丸めの内で合うか。
/// 丸めの幅は、roster が回ごとに µ$ の整数に丸める分（回の数 × 0.5 µ$）に 1 µ$ を足した物。単位は 1/1000 µ$。
fn fits(p: &Price, row: &Row<'_>, base: i128) -> bool {
    let cost = i128::from(row.cost_micro_usd) * 1000;
    let slack = i128::from(row.turns.max(0)) * 500 + 1000;
    let times = i128::from(if row.speed == "fast" { p.fast_times } else { 1 });
    let low = base.saturating_mul(times);
    let high = low.saturating_mul(i128::from(p.long_times.unwrap_or(1)));
    cost >= low - slack && cost <= high + slack
}

/// `total`（µ$）を、`base` の割合で 4 つに割り振る（最大剰余）。各々を切り捨てた後、余りの大きい順に 1 ずつ足し、余りが同じなら
/// 並びの前の物（cache 読み・cache 書き・出力・入力の順）から足す。4 つの和は `total` にぴったり合い、同じ入力はいつも同じ答え。
/// `total` が 0 なら 4 つとも 0。割り振れない時（`base` の和が 0 で `total` が 0 でない・`total` が負・掛け算が i128 を
/// 溢れる）は無い。
pub fn allocate(total: i64, base: [i128; 4]) -> Option<[i64; 4]> {
    if total == 0 {
        return Some([0; 4]);
    }
    let sum: i128 = base.iter().sum();
    if sum <= 0 || total < 0 {
        return None;
    }
    let total = i128::from(total);
    let mut parts = [0i64; 4];
    let mut rests = [0i128; 4];
    for (i, b) in base.iter().enumerate() {
        let scaled = total.checked_mul(*b)?;
        // 切り捨ては total 以下なので、i64 に収まる。
        parts[i] = i64::try_from(scaled / sum).unwrap_or(i64::MAX);
        rests[i] = scaled % sum;
    }
    let mut left = total - parts.iter().map(|&n| i128::from(n)).sum::<i128>();
    let mut order = [0usize, 1, 2, 3];
    // 余りの大きい順。同じなら位置の小さい順（sort_by は安定）。
    order.sort_by(|&a, &b| rests[b].cmp(&rests[a]));
    for i in order {
        if left <= 0 {
            break;
        }
        parts[i] += 1;
        left -= 1;
    }
    Some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row<'a>(model: &'a str, t: &str) -> Row<'a> {
        Row {
            actor_id: "a",
            model,
            agent: None,
            t: t.to_owned(),
            speed: "standard",
            cost_micro_usd: 0,
            input_tokens: 0,
            output_tokens: 0,
            cache_read_tokens: 0,
            cache_write_5m_tokens: 0,
            cache_write_1h_tokens: 0,
            turns: 1,
            max_context: 0,
        }
    }

    /// 値段の表の額（µ$。割増なし）。試験の行の記録の額を作る。
    fn priced(r: &Row<'_>, p: &Price) -> i64 {
        let milli = r.cache_read_tokens * p.cache_read
            + r.cache_write_5m_tokens * p.cache_write_5m
            + r.cache_write_1h_tokens * p.cache_write_1h
            + r.output_tokens * p.output
            + r.input_tokens * p.input;
        (milli + 500) / 1000
    }

    #[test]
    fn 表の値は_roster_の_usage_ts_の_prices_と同じ() {
        // 表を替えた PR に、必ずこの試験の差が出る（ずれを防ぐ物ではない。ずれは Status::Mispriced で見つける）。
        let rows: Vec<String> = PRICES
            .iter()
            .map(|p| {
                format!(
                    "{} {} in {} out {} read {} w5m {} w1h {} long {:?} fast {}",
                    p.model,
                    p.from,
                    p.input,
                    p.output,
                    p.cache_read,
                    p.cache_write_5m,
                    p.cache_write_1h,
                    p.long_times,
                    p.fast_times
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                "claude-fable-5-2 2026-01-01 in 8000 out 40000 read 200 w5m 10000 w1h 16000 long None fast 2",
                "claude-opus-5-5 2026-01-01 in 4000 out 20000 read 200 w5m 5000 w1h 8000 long None fast 2",
                "claude-sonnet-5-5 2026-01-01 in 2000 out 10000 read 100 w5m 2500 w1h 4000 long None fast 1",
                "claude-haiku-5-5 2026-01-01 in 100 out 500 read 10 w5m 125 w1h 200 long Some(5) fast 1",
            ]
        );
    }

    #[test]
    fn 値段は_名の頭で合い_名の長い物_その内で_from_がその日以前の新しい物() {
        let table = [
            Price {
                model: "claude-x",
                from: "2026-01-01",
                ..PRICES[1]
            },
            Price {
                model: "claude-x",
                from: "2026-12-01",
                input: 1,
                ..PRICES[1]
            },
            Price {
                model: "claude-x-mini",
                from: "2026-01-01",
                input: 2,
                ..PRICES[1]
            },
        ];
        // 替わる前の日は前の値段、当日からは新しい値段。
        assert_eq!(
            price_of(&table, "claude-x", "2026-11-30").unwrap().from,
            "2026-01-01"
        );
        assert_eq!(price_of(&table, "claude-x", "2026-12-01").unwrap().input, 1);
        // 日付の付いた名にも当たる。名の長い方（claude-x-mini）を先に取る。
        assert_eq!(
            price_of(&table, "claude-x-20261201", "2026-12-02")
                .unwrap()
                .input,
            1
        );
        assert_eq!(
            price_of(&table, "claude-x-mini-1", "2026-12-02")
                .unwrap()
                .input,
            2
        );
        // 効き始める日より前・名の合わない model は無い。
        assert!(price_of(&table, "claude-x", "2025-12-31").is_none());
        assert!(price_of(&table, "gpt-x", "2026-12-02").is_none());
    }

    #[test]
    fn 按分の和は記録の額にぴったり合い_余りの大きい順に足す() {
        // 素の額 1:1:1 で 10 を割る: 3・3・3 と余り 1。余りが同じなので、並びの前（cache 読み）に足す。
        assert_eq!(allocate(10, [1, 1, 1, 0]), Some([4, 3, 3, 0]));
        // 余りの大きい物に足す: 7 を 1:2 で割ると 2.33・4.67 → 2・5。
        assert_eq!(allocate(7, [1, 2, 0, 0]), Some([2, 5, 0, 0]));
        assert_eq!(allocate(1, [1, 1, 1, 1]), Some([1, 0, 0, 0]));
        assert_eq!(allocate(0, [1, 2, 3, 4]), Some([0; 4]));
        assert_eq!(allocate(0, [0; 4]), Some([0; 4]));
        for total in [1, 2, 3, 999, 1_000_001, 6_147_799_228] {
            for base in [
                [1, 2, 3, 4],
                [7, 0, 0, 13],
                [999_999, 1, 1, 1],
                [3, 3, 3, 3],
            ] {
                let parts = allocate(total, base).unwrap();
                assert_eq!(parts.iter().sum::<i64>(), total, "{total} {base:?}");
            }
        }
    }

    #[test]
    fn 割り振れない額は無い_素の和が_0_で額が在る_負の額_溢れる掛け算() {
        assert_eq!(allocate(5, [0; 4]), None);
        assert_eq!(allocate(-5, [1, 2, 3, 4]), None);
        assert_eq!(allocate(i64::MAX, [i128::MAX / 2, 0, 0, 0]), None);
    }

    #[test]
    fn 知っている_model_で割り振れない行は_4_つとも_0_で_mispriced() {
        // トークンが無いのに額が在る。
        let mut r = row("claude-opus-5-5", "2026-12-01T00:00:00Z");
        r.cost_micro_usd = 12_345;
        assert_eq!(
            split(&r),
            Split {
                parts: [0; 4],
                status: Status::Mispriced
            }
        );
        // 額が負。
        r.cache_read_tokens = 1_000;
        r.cost_micro_usd = -1;
        assert_eq!(split(&r).status, Status::Mispriced);
        assert_eq!(split(&r).parts, [0; 4]);
        // トークンが大きすぎて、掛け算が i128 を溢れる（落ちずに 0）。
        r.cache_read_tokens = i64::MAX;
        r.output_tokens = i64::MAX;
        r.cost_micro_usd = i64::MAX;
        assert_eq!(
            split(&r),
            Split {
                parts: [0; 4],
                status: Status::Mispriced
            }
        );
    }

    #[test]
    fn 記録の額が_0_の行は_roster_が値段を知らなかった回で_見張らずに_0_で_priced() {
        let mut r = row("claude-opus-5-5", "2026-12-01T00:00:00Z");
        r.cache_read_tokens = 1_000_000;
        r.output_tokens = 10_000;
        assert_eq!(
            split(&r),
            Split {
                parts: [0; 4],
                status: Status::Priced
            }
        );
    }

    #[test]
    fn 大きな行でも溢れずに和が合う() {
        let mut r = row("claude-fable-5-2", "2026-12-01T00:00:00Z");
        r.cache_read_tokens = 1_000_000_000;
        r.cache_write_5m_tokens = 1_000_000_000;
        r.cache_write_1h_tokens = 1_000_000_000;
        r.output_tokens = 1_000_000_000;
        r.input_tokens = 1_000_000_000;
        r.cost_micro_usd = 10_000_000_000;
        let split = split(&r);
        assert_eq!(split.parts.iter().sum::<i64>(), 10_000_000_000);
    }

    #[test]
    fn 書きは_5_分と_1_時間を別の値段で足し_表どおりの行は_priced() {
        let mut r = row("claude-opus-5-5", "2026-12-01T00:00:00Z");
        r.cache_read_tokens = 1_000_000; // $0.2
        r.cache_write_5m_tokens = 100_000; // $0.5
        r.cache_write_1h_tokens = 100_000; // $0.8
        r.output_tokens = 10_000; // $0.2
        r.input_tokens = 100; // $0.0004
        r.cost_micro_usd = priced(&r, &PRICES[1]);
        assert_eq!(r.cost_micro_usd, 1_700_400);
        let split = split(&r);
        assert_eq!(split.parts, [200_000, 1_300_000, 200_000, 400]);
        assert_eq!(split.status, Status::Priced);
    }

    #[test]
    fn 表に無い_model_は_4_つとも_0_で_unpriced() {
        let mut r = row("claude-new-6", "2026-12-01T00:00:00Z");
        r.cache_read_tokens = 1_000;
        r.cost_micro_usd = 12_345;
        assert_eq!(
            split(&r),
            Split {
                parts: [0; 4],
                status: Status::Unpriced
            }
        );
    }

    #[test]
    fn トークンも額も_0_の行は_0_で_priced() {
        let r = row("claude-opus-5-5", "2026-12-01T00:00:00Z");
        assert_eq!(
            split(&r),
            Split {
                parts: [0; 4],
                status: Status::Priced
            }
        );
    }

    #[test]
    fn 速い回は_fast_times_倍で合う() {
        let mut r = row("claude-opus-5-5", "2026-12-01T00:00:00Z");
        r.cache_read_tokens = 1_000_000;
        r.output_tokens = 10_000;
        let normal = priced(&r, &PRICES[1]);
        r.cost_micro_usd = normal * 2;
        assert_eq!(split(&r).status, Status::Mispriced);
        r.speed = "fast";
        let split = split(&r);
        assert_eq!(split.status, Status::Priced);
        // 割合は割増に依らない（4 つに同じ 2 倍）。
        assert_eq!(split.parts, [400_000, 0, 400_000, 0]);
    }

    #[test]
    fn haiku_は_1_倍から長い文脈の倍までの幅で合う() {
        let mut r = row("claude-haiku-5-5", "2026-12-01T00:00:00Z");
        r.turns = 10;
        r.cache_read_tokens = 10_000_000; // $0.1
        r.output_tokens = 200_000; // $0.1
        let base = priced(&r, &PRICES[3]);
        // 一部の回だけ 5 倍（混ざった行）: 1 倍と 5 倍の間。
        for cost in [base, base * 3, base * 5] {
            r.cost_micro_usd = cost;
            let split = split(&r);
            assert_eq!(split.status, Status::Priced, "{cost}");
            assert_eq!(split.parts.iter().sum::<i64>(), cost);
        }
        r.cost_micro_usd = base * 6;
        assert_eq!(split(&r).status, Status::Mispriced);
        r.cost_micro_usd = base / 2;
        assert_eq!(split(&r).status, Status::Mispriced);
    }

    #[test]
    fn 記録の額が表と丸めの幅を越えて違えば_mispriced_で_和は記録の額() {
        let mut r = row("claude-fable-5-2", "2026-12-01T00:00:00Z");
        r.turns = 4;
        r.cache_read_tokens = 1_000_000;
        r.output_tokens = 10_000;
        let base = priced(&r, &PRICES[0]);
        // 丸めの幅（4 回 × 0.5 µ$ + 1 µ$ = 3 µ$）の内は合う。
        r.cost_micro_usd = base + 3;
        assert_eq!(split(&r).status, Status::Priced);
        r.cost_micro_usd = base - 3;
        assert_eq!(split(&r).status, Status::Priced);
        // 越えれば合わない（roster の側で値段が替わった見込み）。
        r.cost_micro_usd = base + 4;
        let split = split(&r);
        assert_eq!(split.status, Status::Mispriced);
        assert_eq!(split.parts.iter().sum::<i64>(), base + 4);
    }
}
