//! 期間を、castlist の `ListUsage` が 1 度に受ける長さまでの窓に分ける。
use time::{Duration, OffsetDateTime};

/// 窓 1 つの長さの上限（日）。castlist の `ListUsage` は、`to - from` が 31 日を越える問いを断る。
pub const WINDOW_DAYS: i64 = 31;

/// 期間 `[from, to)` を、[`WINDOW_DAYS`] 日までの窓 `[始め, 終わり)` に、前から順に分ける。
/// - 隣り合う窓は境で重ならない（前の窓の終わりが、次の窓の始め。castlist は始めを含み、終わりを含まない）。
/// - 最後の窓は短くてよい。
/// - `from >= to` は窓 0 個。
pub fn windows(from: OffsetDateTime, to: OffsetDateTime) -> Vec<(OffsetDateTime, OffsetDateTime)> {
    let mut out = Vec::new();
    let mut start = from;
    while start < to {
        // 時刻の型の端を越える足し算は、期間の終わりで止める。
        let end = start
            .checked_add(Duration::days(WINDOW_DAYS))
            .map_or(to, |end| end.min(to));
        out.push((start, end));
        start = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use time::format_description::well_known::Rfc3339;

    use super::*;

    fn at(text: &str) -> OffsetDateTime {
        OffsetDateTime::parse(text, &Rfc3339).unwrap()
    }

    fn split(from: &str, to: &str) -> Vec<(OffsetDateTime, OffsetDateTime)> {
        windows(at(from), at(to))
    }

    #[test]
    fn 窓の上限は_31_日() {
        assert_eq!(WINDOW_DAYS, 31);
    }

    #[test]
    fn ちょうど_31_日までは_窓_1_つ() {
        for (from, to) in [
            ("2026-11-01T00:00:00Z", "2026-11-01T00:00:00.001Z"),
            ("2026-11-01T00:00:00Z", "2026-11-02T00:00:00Z"),
            ("2026-10-29T00:00:00Z", "2026-11-29T00:00:00Z"),
        ] {
            assert_eq!(split(from, to), [(at(from), at(to))], "{from} {to}");
        }
    }

    #[test]
    fn 窓を_1_ミリ秒でも越えれば_2_つ目の窓は残りだけ() {
        assert_eq!(
            split("2026-10-29T00:00:00Z", "2026-11-29T00:00:00.001Z"),
            [
                (at("2026-10-29T00:00:00Z"), at("2026-11-29T00:00:00Z")),
                (at("2026-11-29T00:00:00Z"), at("2026-11-29T00:00:00.001Z")),
            ]
        );
    }

    #[test]
    fn 隣り合う窓は境で重ならず_合わせると期間の全部_どの窓も_31_日まで() {
        let (from, to) = (
            at("2025-11-28T03:04:05.678Z"),
            at("2026-11-29T03:04:05.678Z"),
        );
        let got = windows(from, to);
        // 366 日は、31 日の窓 11 個と、残りの 25 日。
        assert_eq!(got.len(), 12);
        assert_eq!(got.first().unwrap().0, from);
        assert_eq!(got.last().unwrap().1, to);
        for pair in got.windows(2) {
            assert_eq!(pair[0].1, pair[1].0, "前の窓の終わりが、次の窓の始め");
        }
        for (start, end) in &got[..11] {
            assert_eq!(*end - *start, Duration::days(31));
        }
        let (start, end) = got[11];
        assert_eq!(end - start, Duration::days(25));
    }

    #[test]
    fn 始めが終わりより前でなければ_窓は_0_個() {
        assert_eq!(split("2026-11-29T00:00:00Z", "2026-11-29T00:00:00Z"), []);
        assert_eq!(split("2026-11-29T00:00:00Z", "2026-11-28T00:00:00Z"), []);
    }

    #[test]
    fn 時刻の帯が違っても_同じ時なら同じ窓() {
        assert_eq!(
            split("2026-11-01T09:00:00+09:00", "2026-11-02T00:00:00Z"),
            [(at("2026-11-01T00:00:00Z"), at("2026-11-02T00:00:00Z"))]
        );
    }
}
