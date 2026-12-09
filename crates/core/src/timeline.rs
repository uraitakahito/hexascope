//! 時の帯の計算: 期間を棒に分けて額を足す（[`bars`]）・時の窓（[`Window`]）の内外と、引く・動かす・端を動かす・再生の 1 歩。
//!
//! 時刻はみな UNIX の時刻のミリ秒。期間も窓も `[始め, 終わり)`（始めを含み、終わりを含まない）。
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// 棒の数の上限。期間をこれより多くの棒に分けない（帯の 1 本が細くなりすぎる）。
pub const BARS_MAX: usize = 400;

/// 棒の幅の候補（分）。短い方から試し、棒が [`BARS_MAX`] 本を超えない、いちばん短い物を取る。いちばん短い 10 分は、
/// 使用量の点の時の枠と同じ長さ（1 時間・1 日の期間でも、棒が細かく分かれる）。
pub const BAR_MINUTES: [i64; 6] = [10, 60, 180, 360, 720, 1440];

/// 再生で、期間の初めから終わりまでを渡る時間（ミリ秒）。
pub const PLAY_MS: i64 = 20_000;

/// 窓の幅の下限（ミリ秒。10 分）。画面の決まりで、frame の時刻の列の枠（`bucket`）には依らない（枠の無い frame・
/// 時刻の列の無い frame でも同じ。使用量の frame の枠も 10 分）。
pub const WINDOW_MIN_MS: i64 = 10 * 60 * 1000;

/// 再生を、窓の無い所から始める時の窓の幅の候補（ミリ秒。10 分・1 時間・1 日）。期間の 1/[`PLAY_PARTS`] を越えない、
/// いちばん広い物を取る（[`play_width`]）。
pub const PLAY_WIDTHS_MS: [i64; 3] = [10 * 60 * 1000, 3600 * 1000, 24 * 3600 * 1000];

/// 再生の初めの窓が、期間の何分の 1 までか（[`play_width`]）。
pub const PLAY_PARTS: i64 = 6;

/// 期間 `[from_ms, to_ms)`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from_ms: i64,
    pub to_ms: i64,
}

/// 棒に足す点 1 つ（[`crate::View::bars`] が、束ねた点から作る）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    /// 時刻（UNIX の時刻。ミリ秒）。
    pub t_ms: i64,
    /// 主の量の 100 万分の 1 の整数（使用量の frame なら金額の µ$。主の量の無い frame は、1 点が 1,000,000）。
    pub cost_micro_usd: i64,
}

/// 期間を分けた棒。棒 k は `[start_ms + k * width_ms, start_ms + (k + 1) * width_ms)`。`start_ms` は棒の幅の UTC の区切り
/// なので、期間の始まりより前になりうる（初めの棒と終わりの棒は、期間に半分だけかかりうる）。`cost_micro_usd[k]` は、
/// 棒 k の範囲と期間の重なり（[`Bars::range`]）の中の点の額の合計。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bars {
    pub start_ms: i64,
    pub width_ms: i64,
    pub cost_micro_usd: Vec<i64>,
}

impl Bars {
    /// 棒 k の、期間 `span` の中の部分 `[始め, 終わり)`（描く範囲）。両端の棒は期間で切る。
    pub fn range(&self, k: usize, span: Span) -> (i64, i64) {
        let from = self.start_ms + self.width_ms * k as i64;
        (
            from.max(span.from_ms),
            (from + self.width_ms).min(span.to_ms),
        )
    }
}

/// 棒の幅（ミリ秒）。[`BAR_MINUTES`] の短い方から、期間を覆う棒（初めを幅の区切りに下げた数。[`bars`]）が [`BARS_MAX`] 本
/// 以下に収まる物。1 日でも収まらなければ 1 日。
pub fn bar_ms(span: Span) -> i64 {
    BAR_MINUTES
        .iter()
        .map(|m| m * MINUTE_MS)
        .find(|w| count(span.to_ms - floor(span.from_ms, *w), *w) <= BARS_MAX)
        .unwrap_or(BAR_MINUTES[BAR_MINUTES.len() - 1] * MINUTE_MS)
}

/// 時刻 `t_ms` を、幅 `width` の UTC の区切りへ下げる。幅の候補はみな 1 日を割り切り、UNIX の時刻の 0 は UTC の 0 時なので、
/// 区切りは UTC の 0 時から数えた所（10 分の棒は :00・:10・…、1 日の棒は UTC の 0 時）。
fn floor(t_ms: i64, width: i64) -> i64 {
    t_ms.div_euclid(width) * width
}

const MINUTE_MS: i64 = 60_000;

/// 窓の無い所から再生を始める時の窓の幅（ミリ秒）。[`PLAY_WIDTHS_MS`] のうち、期間の 1/[`PLAY_PARTS`] を越えない、いちばん
/// 広い物（1 時間の期間は 10 分・1 日は 1 時間・7 日から上は 1 日）。どれも越えるほど短い期間は、いちばん狭い物（期間より
/// 広ければ、[`play_from`] が期間の幅に切る）。
pub fn play_width(span: Span) -> i64 {
    PLAY_WIDTHS_MS
        .iter()
        .rev()
        .copied()
        .find(|w| w * PLAY_PARTS <= span.len())
        .unwrap_or(PLAY_WIDTHS_MS[0])
}

/// 長さ `length` を幅 `width` の棒に分けた時の数（最後の棒は短くてよい）。
fn count(length: i64, width: i64) -> usize {
    usize::try_from((length.max(0) + width - 1) / width).unwrap_or(usize::MAX)
}

impl Span {
    /// 答えの期間（`from`・`to`。RFC 3339）を読む。読めない・始めが終わりより後か同じなら無い。
    pub fn parse(from: &str, to: &str) -> Option<Self> {
        let span = Self {
            from_ms: rfc3339_ms(from)?,
            to_ms: rfc3339_ms(to)?,
        };
        (span.from_ms < span.to_ms).then_some(span)
    }

    /// 長さ（ミリ秒）。
    pub fn len(&self) -> i64 {
        self.to_ms - self.from_ms
    }

    /// 長さが 0 以下か。
    pub fn is_empty(&self) -> bool {
        self.len() <= 0
    }
}

/// 期間を [`bar_ms`] の幅の棒に分け、棒ごとに点の額を足す。棒の境は幅の UTC の区切りに置く（初めの棒は、期間の始まりを
/// 含む区切りから）。期間の外の点は数えない（両端の棒も、期間の中の部分の点だけ）。
pub fn bars(span: Span, points: &[Point]) -> Bars {
    let width = bar_ms(span);
    let start = floor(span.from_ms, width);
    let mut cost = vec![0; count(span.to_ms - start, width)];
    for p in points {
        if p.t_ms < span.from_ms || p.t_ms >= span.to_ms {
            continue;
        }
        if let Some(c) = usize::try_from((p.t_ms - start) / width)
            .ok()
            .and_then(|k| cost.get_mut(k))
        {
            *c += p.cost_micro_usd;
        }
    }
    Bars {
        start_ms: start,
        width_ms: width,
        cost_micro_usd: cost,
    }
}

/// RFC 3339 の時刻を、UNIX の時刻のミリ秒にする。読めなければ無い。
fn rfc3339_ms(t: &str) -> Option<i64> {
    let t = OffsetDateTime::parse(t, &Rfc3339).ok()?;
    i64::try_from(t.unix_timestamp_nanos() / 1_000_000).ok()
}

/// 時の窓 `[from_ms, to_ms)`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub from_ms: i64,
    pub to_ms: i64,
}

/// 窓の端。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

impl Window {
    /// `<始め>/<終わり>`（RFC 3339 を `/` でつないだ字）を読む。読めない・始めが終わりより後なら無い。
    pub fn parse(text: &str) -> Option<Self> {
        let (from, to) = text.split_once('/')?;
        let window = Self {
            from_ms: rfc3339_ms(from)?,
            to_ms: rfc3339_ms(to)?,
        };
        (window.from_ms < window.to_ms).then_some(window)
    }

    /// `<始め>/<終わり>`（RFC 3339。UTC）の字。
    pub fn text(&self) -> String {
        let at = |ms: i64| {
            OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
                .ok()
                .and_then(|t| t.format(&Rfc3339).ok())
                .unwrap_or_default()
        };
        format!("{}/{}", at(self.from_ms), at(self.to_ms))
    }

    /// 時刻 `t_ms` が窓の中か。
    pub fn contains(&self, t_ms: i64) -> bool {
        self.from_ms <= t_ms && t_ms < self.to_ms
    }

    /// 幅（ミリ秒）。
    pub fn width(&self) -> i64 {
        self.to_ms - self.from_ms
    }

    /// 帯の上で `a_ms` から `b_ms` まで引いて作る窓（向きは問わない）。期間の中に収め、幅は [`WINDOW_MIN_MS`] 以上。
    pub fn drawn(span: Span, a_ms: i64, b_ms: i64) -> Self {
        if span.is_empty() {
            // 空か逆さの期間: 期間の初めの所の、空の窓。
            return Self {
                from_ms: span.from_ms,
                to_ms: span.from_ms,
            };
        }
        let from = a_ms.min(b_ms).clamp(span.from_ms, span.to_ms);
        let to = a_ms.max(b_ms).clamp(span.from_ms, span.to_ms);
        if to - from >= WINDOW_MIN_MS {
            return Self {
                from_ms: from,
                to_ms: to,
            };
        }
        // 狭すぎる窓は、始めから広げる。期間の終わりに当たれば、前へ広げる。
        let to = (from + WINDOW_MIN_MS).min(span.to_ms);
        Self {
            from_ms: (to - WINDOW_MIN_MS).max(span.from_ms),
            to_ms: to,
        }
    }

    /// 幅を保ったまま `d_ms` 動かす。期間の外へは出ない。
    pub fn moved(self, span: Span, d_ms: i64) -> Self {
        // 期間より広い窓は、期間の幅に切る。
        let width = self.width().min(span.len().max(0));
        let from =
            (self.from_ms + d_ms).clamp(span.from_ms, (span.to_ms - width).max(span.from_ms));
        Self {
            from_ms: from,
            to_ms: from + width,
        }
    }

    /// 端 `edge` を `t_ms` へ動かす。期間の中に収め、幅は [`WINDOW_MIN_MS`] 以上（もう一方の端は動かさない）。
    pub fn edged(self, span: Span, edge: Edge, t_ms: i64) -> Self {
        match edge {
            // 限りは、下が上を越えないように作る（狭い窓・短い期間でも、clamp が panic しない）。
            Edge::Start => {
                let hi = (self.to_ms - WINDOW_MIN_MS).max(span.from_ms);
                Self {
                    from_ms: t_ms.clamp(span.from_ms, hi),
                    ..self
                }
            }
            Edge::End => {
                let lo = (self.from_ms + WINDOW_MIN_MS).min(span.to_ms);
                Self {
                    to_ms: t_ms.clamp(lo, span.to_ms.max(lo)),
                    ..self
                }
            }
        }
    }

    /// 期間が替わった時（読み直し）: 時刻のまま保ち、期間の外へ出た分は縮める。みな外なら無い。
    pub fn kept(self, span: Span) -> Option<Self> {
        let kept = Self {
            from_ms: self.from_ms.max(span.from_ms),
            to_ms: self.to_ms.min(span.to_ms),
        };
        (kept.width() >= WINDOW_MIN_MS).then_some(kept)
    }
}

/// 再生を始める窓。窓が無いか（期間の外の窓も）、期間の終わりまで来ていれば、期間の初めから（幅は今の窓か [`play_width`]）。
/// そうでなければ今の窓から。
pub fn play_from(window: Option<Window>, span: Span) -> Window {
    // 期間の外へ出た分は縮め、みな外なら窓は無い物として扱う。
    let window = window.and_then(|w| w.kept(span));
    match window {
        Some(w) if w.to_ms < span.to_ms => w,
        _ => {
            let width = window
                .map_or(play_width(span), |w| w.width())
                .min(span.len());
            Window {
                from_ms: span.from_ms,
                to_ms: span.from_ms + width,
            }
        }
    }
}

/// 再生の 1 歩。`elapsed_ms` 経た分（期間の長さ × `elapsed_ms` / [`PLAY_MS`]）窓を進める。終わりに着けば、窓を期間の
/// 終わりに合わせ、`true`（止める）を返す。
pub fn step(window: Window, span: Span, elapsed_ms: i64) -> (Window, bool) {
    // 期間の長さ × 経た時 / 再生の長さ。i128 で掛けて、あふれさせない。
    let d = i128::from(span.len()) * i128::from(elapsed_ms.max(0)) / i128::from(PLAY_MS);
    let d = i64::try_from(d).unwrap_or(i64::MAX);
    let width = window.width();
    let to = window.to_ms.saturating_add(d);
    if to >= span.to_ms {
        return (
            Window {
                from_ms: span.to_ms - width,
                to_ms: span.to_ms,
            },
            true,
        );
    }
    (
        Window {
            from_ms: to - width,
            to_ms: to,
        },
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const M: i64 = 60_000;
    const H: i64 = 60 * M;
    const D: i64 = 24 * H;
    /// 2026-11-01T00:00:00Z。
    const T0: i64 = 1_793_491_200_000;

    fn span(days: i64) -> Span {
        Span {
            from_ms: T0,
            to_ms: T0 + days * D,
        }
    }

    fn point(t_ms: i64, cost: i64) -> Point {
        Point {
            t_ms,
            cost_micro_usd: cost,
        }
    }

    fn win(from_ms: i64, to_ms: i64) -> Window {
        Window { from_ms, to_ms }
    }

    #[test]
    fn 棒の幅は_400_本を超えない_いちばん短い物() {
        // 1 時間は 10 分の棒 6 本、1 日は 10 分の棒 144 本。
        for (length, width, count) in [(H, 10 * M, 6), (D, 10 * M, 144)] {
            let s = Span {
                from_ms: T0,
                to_ms: T0 + length,
            };
            assert_eq!(bar_ms(s), width, "{length}");
            assert_eq!(bars(s, &[]).cost_micro_usd.len(), count, "{length}");
        }
        for (days, hours, count) in [
            (7, 1, 168),
            (31, 3, 248),
            (90, 6, 360),
            (365, 24, 365),
            (366, 24, 366),
        ] {
            let w = bar_ms(span(days));
            assert_eq!(w, hours * H, "{days} 日");
            assert_eq!(
                bars(span(days), &[]).cost_micro_usd.len(),
                count,
                "{days} 日の棒の数"
            );
        }
        // 1 日でも 400 本を超える長さは、1 日のまま（期間は 366 日までなので、ふつうは起きない）。
        assert_eq!(bar_ms(span(500)), D);
        // 端数の時間: 7 日と 1 分は、1 時間の棒 169 本（最後の棒は短い）。
        let odd = Span {
            from_ms: T0,
            to_ms: T0 + 7 * D + 60_000,
        };
        assert_eq!(bar_ms(odd), H);
        assert_eq!(bars(odd, &[]).cost_micro_usd.len(), 169);
    }

    #[test]
    fn 棒の境は_幅の_utc_の区切り_両端は期間で切る() {
        // 1 時間の期間（11:34:56〜12:34:56 UTC）。10 分の棒は 11:30 から 7 本。
        let from = T0 + 11 * H + 34 * M + 56_000;
        let s = Span {
            from_ms: from,
            to_ms: from + H,
        };
        // 11:30 の点は、初めの棒の範囲だが期間の外なので数えない。初めの細い棒（11:34:56〜11:40）は、この例では点が無く空。
        let points = [
            point(T0 + 11 * H + 30 * M, 1_000),
            point(T0 + 11 * H + 40 * M, 3),
            point(T0 + 12 * H + 20 * M, 5),
            point(T0 + 12 * H + 30 * M, 7),
        ];
        let b = bars(s, &points);
        assert_eq!(b.start_ms, T0 + 11 * H + 30 * M);
        assert_eq!(b.width_ms, 10 * M);
        assert_eq!(b.cost_micro_usd, [0, 3, 0, 0, 0, 5, 7]);
        // 期間の中の、初めの細い棒の点は数える。
        assert_eq!(bars(s, &[point(from, 11)]).cost_micro_usd[0], 11);
        assert_eq!(
            b.range(0, s),
            (from, T0 + 11 * H + 40 * M),
            "初めは期間で切る"
        );
        assert_eq!(b.range(1, s), (T0 + 11 * H + 40 * M, T0 + 11 * H + 50 * M));
        assert_eq!(b.range(6, s), (T0 + 12 * H + 30 * M, s.to_ms), "終わりも");

        // 7 日（1 時間の棒）は毎時 0 分、1 年（1 日の棒）は UTC の 0 時に境が乗る。初めの棒にも期間の中の点が入る。
        for (length, width, count) in [(7 * D, H, 169), (365 * D, D, 366)] {
            let s = Span {
                from_ms: from,
                to_ms: from + length,
            };
            let b = bars(s, &[point(from + 1, 2)]);
            assert_eq!(b.width_ms, width);
            assert_eq!(b.start_ms.rem_euclid(width), 0);
            assert!(b.start_ms <= from && from < b.start_ms + width);
            assert_eq!(b.cost_micro_usd.len(), count);
            assert_eq!(b.cost_micro_usd[0], 2);
            assert_eq!(b.range(count - 1, s).1, s.to_ms);
        }

        // 区切りに乗った期間は、今までと同じ（両端の細い棒が出ない）。
        let b = bars(span(7), &[]);
        assert_eq!((b.start_ms, b.cost_micro_usd.len()), (T0, 168));
        assert_eq!(b.range(0, span(7)), (T0, T0 + H));
    }

    #[test]
    fn 棒の幅の選びは_区切りに下げた数で_400_本を見る() {
        // 66 時間 40 分は、区切りに乗れば 10 分の棒 400 本ちょうど。長さを保って 1 秒ずらすと 401 本なので 1 時間に上がる。
        let length = 400 * 10 * M;
        let on = Span {
            from_ms: T0,
            to_ms: T0 + length,
        };
        assert_eq!(bar_ms(on), 10 * M);
        assert_eq!(bars(on, &[]).cost_micro_usd.len(), 400);
        let off = Span {
            from_ms: T0 + 1_000,
            to_ms: T0 + length + 1_000,
        };
        assert_eq!(bar_ms(off), H);
        assert_eq!(
            bars(off, &[]).cost_micro_usd.len(),
            67,
            "0 時〜66 時の 67 本"
        );
    }

    #[test]
    fn 棒の合計は_期間の中の点の額の合計() {
        let s = span(7);
        let points = [
            point(T0, 5),              // 初めの棒の始めちょうど（含む）
            point(T0 + H - 1, 7),      // 初めの棒の終わりの手前
            point(T0 + H, 11),         // 2 本目の始め
            point(T0 + 7 * D - 1, 13), // 最後の棒
            point(T0 + 7 * D, 1_000),  // 期間の終わりちょうど（含まない）
            point(T0 - 1, 1_000),      // 期間の前
        ];
        let b = bars(s, &points);
        assert_eq!(b.start_ms, T0);
        assert_eq!(b.width_ms, H);
        assert_eq!(b.cost_micro_usd[0], 12);
        assert_eq!(b.cost_micro_usd[1], 11);
        assert_eq!(*b.cost_micro_usd.last().unwrap(), 13);
        assert_eq!(b.cost_micro_usd.iter().sum::<i64>(), 5 + 7 + 11 + 13);
    }

    #[test]
    fn 窓の境_始めは含み_終わりは含まない() {
        let w = win(T0 + H, T0 + 2 * H);
        assert!(!w.contains(T0 + H - 1));
        assert!(w.contains(T0 + H));
        assert!(w.contains(T0 + 2 * H - 1));
        assert!(!w.contains(T0 + 2 * H));
    }

    #[test]
    fn 引いて作る窓は_向きを問わず_期間に収まり_幅は_10_分以上() {
        let s = span(7);
        assert_eq!(
            Window::drawn(s, T0 + 2 * H, T0 + H),
            win(T0 + H, T0 + 2 * H)
        );
        assert_eq!(
            Window::drawn(s, T0 - D, T0 + H),
            win(T0, T0 + H),
            "前へはみ出す"
        );
        assert_eq!(
            Window::drawn(s, T0 + 6 * D, T0 + 9 * D),
            win(T0 + 6 * D, T0 + 7 * D),
            "後ろへはみ出す"
        );
        // 狭すぎる窓は、始めから 10 分に広げる。期間の終わりに当たれば、前へ広げる。
        assert_eq!(
            Window::drawn(s, T0 + H, T0 + H + 1),
            win(T0 + H, T0 + H + WINDOW_MIN_MS)
        );
        assert_eq!(
            Window::drawn(s, T0 + 7 * D - 1, T0 + 7 * D),
            win(T0 + 7 * D - WINDOW_MIN_MS, T0 + 7 * D)
        );
    }

    #[test]
    fn 動かす窓は_幅を保ち_期間の外へ出ない() {
        let s = span(7);
        let w = win(T0 + D, T0 + 2 * D);
        assert_eq!(w.moved(s, H), win(T0 + D + H, T0 + 2 * D + H));
        assert_eq!(w.moved(s, -10 * D), win(T0, T0 + D));
        assert_eq!(w.moved(s, 10 * D), win(T0 + 6 * D, T0 + 7 * D));
    }

    #[test]
    fn 端を動かすと_もう一方は動かず_幅は_10_分以上() {
        let s = span(7);
        let w = win(T0 + D, T0 + 2 * D);
        assert_eq!(w.edged(s, Edge::Start, T0 + H), win(T0 + H, T0 + 2 * D));
        assert_eq!(w.edged(s, Edge::End, T0 + 3 * D), win(T0 + D, T0 + 3 * D));
        assert_eq!(
            w.edged(s, Edge::Start, T0 - D),
            win(T0, T0 + 2 * D),
            "期間の前へは出ない"
        );
        assert_eq!(
            w.edged(s, Edge::End, T0 + 9 * D),
            win(T0 + D, T0 + 7 * D),
            "期間の後ろへは出ない"
        );
        // 端を越えて引いても、10 分の幅は残す。
        assert_eq!(
            w.edged(s, Edge::Start, T0 + 5 * D),
            win(T0 + 2 * D - WINDOW_MIN_MS, T0 + 2 * D)
        );
        assert_eq!(
            w.edged(s, Edge::End, T0),
            win(T0 + D, T0 + D + WINDOW_MIN_MS)
        );
    }

    #[test]
    fn 読み直しで期間が進んでも_窓は時刻のまま_外へ出た分は縮める() {
        let moved = Span {
            from_ms: T0 + H,
            to_ms: T0 + 7 * D + H,
        };
        assert_eq!(
            win(T0 + D, T0 + 2 * D).kept(moved),
            Some(win(T0 + D, T0 + 2 * D))
        );
        assert_eq!(
            win(T0, T0 + 2 * H).kept(moved),
            Some(win(T0 + H, T0 + 2 * H)),
            "前が外へ出た"
        );
        assert_eq!(win(T0, T0 + H).kept(moved), None, "みな外");
        // 残りが 10 分より狭ければ、外す。
        assert_eq!(win(T0, T0 + H + 60_000).kept(moved), None);
    }

    #[test]
    fn 再生は_窓が無ければ初めから_1_日の幅で始める() {
        let s = span(7);
        assert_eq!(play_from(None, s), win(T0, T0 + D));
        let w = win(T0 + D, T0 + D + 6 * H);
        assert_eq!(play_from(Some(w), s), w, "途中の窓からは、そのまま");
        let end = win(T0 + 7 * D - 6 * H, T0 + 7 * D);
        assert_eq!(
            play_from(Some(end), s),
            win(T0, T0 + 6 * H),
            "終わりの窓は、幅を保って初めへ"
        );
    }

    #[test]
    fn 再生の_1_歩は_期間を_20_秒で渡り_終わりで止まる() {
        let s = span(20);
        let w = win(T0, T0 + D);
        // 20 日を 20 秒で渡るので、1 秒で 1 日。
        assert_eq!(step(w, s, 1_000), (win(T0 + D, T0 + 2 * D), false));
        assert_eq!(step(w, s, 0), (w, false));
        // 終わりを越える歩は、終わりに合わせて止める。
        let late = win(T0 + 18 * D, T0 + 19 * D);
        assert_eq!(step(late, s, 5_000), (win(T0 + 19 * D, T0 + 20 * D), true));
        // ちょうど終わりに着く歩も止める。
        assert_eq!(step(late, s, 1_000), (win(T0 + 19 * D, T0 + 20 * D), true));
    }

    #[test]
    fn 窓の字は_rfc_3339_を斜線でつなぐ() {
        let w = win(T0, T0 + D + 30 * 60_000);
        assert_eq!(w.text(), "2026-11-01T00:00:00Z/2026-11-02T00:30:00Z");
        assert_eq!(Window::parse(&w.text()), Some(w));
        assert_eq!(
            Window::parse("2026-11-01T09:00:00+09:00/2026-11-01T10:00:00+09:00"),
            Some(win(T0, T0 + H))
        );
        for bad in [
            "",
            "2026-11-01T00:00:00Z",
            "x/y",
            "2026-11-02T00:00:00Z/2026-11-01T00:00:00Z",
            "2026-11-01T00:00:00Z/2026-11-01T00:00:00Z",
        ] {
            assert_eq!(Window::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn 狭い窓_短い期間_逆さの期間でも_落ちない() {
        let s = span(7);
        let m = 5 * 60_000;
        // 10 分より狭い窓（URL から入りうる）を、期間の両端に置いて、両方の端を引く。
        let head = win(T0, T0 + m);
        assert_eq!(
            head.edged(s, Edge::Start, T0 + H),
            head,
            "始めは、終わりの 10 分前より後へ行かない（期間の初めで止まる）"
        );
        assert_eq!(head.edged(s, Edge::End, T0), win(T0, T0 + WINDOW_MIN_MS));
        let tail = win(T0 + 7 * D - m, T0 + 7 * D);
        assert_eq!(
            tail.edged(s, Edge::Start, T0 + 7 * D),
            win(T0 + 7 * D - WINDOW_MIN_MS, T0 + 7 * D)
        );
        assert_eq!(
            tail.edged(s, Edge::End, T0),
            tail,
            "終わりは、始めの 10 分後より前へ行かない（期間の終わりで止まる）"
        );
        // 5 分の期間: 引くと期間の全体、端を引いても期間の全体のまま。
        let short = Span {
            from_ms: T0,
            to_ms: T0 + m,
        };
        let all = win(T0, T0 + m);
        assert_eq!(Window::drawn(short, T0, T0 + 60_000), all);
        assert_eq!(all.edged(short, Edge::Start, T0 + m), all);
        assert_eq!(all.edged(short, Edge::End, T0), all);
        // 逆さの期間: 空の窓（期間の初めの所）。
        let reversed = Span {
            from_ms: T0 + D,
            to_ms: T0,
        };
        assert_eq!(Window::drawn(reversed, T0, T0 + H), win(T0 + D, T0 + D));
    }

    #[test]
    fn 期間より広い窓を動かすと_期間に合わせる() {
        let s = span(7);
        assert_eq!(win(T0 - D, T0 + 9 * D).moved(s, H), win(T0, T0 + 7 * D));
    }

    #[test]
    fn 答えの期間を読む_読めない_逆さ_空の期間は無い() {
        assert_eq!(
            Span::parse("2026-11-01T00:00:00Z", "2026-11-08T00:00:00Z"),
            Some(span(7))
        );
        assert_eq!(
            Span::parse("2026-11-01T09:00:00+09:00", "2026-11-01T10:00:00.5+09:00"),
            Some(Span {
                from_ms: T0,
                to_ms: T0 + H + 500
            })
        );
        for (from, to) in [
            ("x", "2026-11-08T00:00:00Z"),
            ("2026-11-01T00:00:00Z", ""),
            ("2026-11-08T00:00:00Z", "2026-11-01T00:00:00Z"),
            ("2026-11-01T00:00:00Z", "2026-11-01T00:00:00Z"),
        ] {
            assert_eq!(Span::parse(from, to), None, "{from:?}・{to:?}");
        }
    }

    #[test]
    fn 期間の外の窓からの再生は_初めから() {
        let s = span(7);
        assert_eq!(
            play_from(Some(win(T0 - 3 * D, T0 - 2 * D)), s),
            win(T0, T0 + D)
        );
    }

    #[test]
    fn 再生の初めの窓は_期間の_6_分の_1_を越えない_10_分_1_時間_1_日のいちばん広い物() {
        for (length, width) in [
            (H, 10 * M),
            (D, H),
            (7 * D, D),
            (31 * D, D),
            (365 * D, D),
            // 1 時間より短い期間は 10 分（期間より広ければ、期間の幅に切る）。
            (30 * M, 10 * M),
            (5 * M, 10 * M),
        ] {
            let s = Span {
                from_ms: T0,
                to_ms: T0 + length,
            };
            assert_eq!(play_width(s), width, "{length}");
            assert_eq!(
                play_from(None, s),
                win(T0, T0 + width.min(length)),
                "{length}"
            );
        }
        // 1 時間の期間の再生は、10 分の窓で動く（窓が期間の全部にならない）。
        let hour = Span {
            from_ms: T0,
            to_ms: T0 + H,
        };
        let (w, done) = step(play_from(None, hour), hour, 1_000);
        assert!(!done);
        assert_eq!(w.width(), 10 * M);
        assert!(w.from_ms > T0);
    }
}
