//! 時の帯の計算: 期間を棒に分けて額を足す（[`bars`]）・時の窓（[`Window`]）の内外と、引く・動かす・端を動かす・再生の 1 歩。
//!
//! 時刻はみな UNIX の時刻のミリ秒。期間も窓も `[始め, 終わり)`（始めを含み、終わりを含まない）。
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::view::{FRAME_SECONDS, Point};

/// 棒の数の上限。期間をこれより多くの棒に分けない（帯の 1 本が細くなりすぎる）。
pub const BARS_MAX: usize = 400;

/// 棒の幅の候補（時間）。短い方から試し、棒が [`BARS_MAX`] 本を超えない、いちばん短い物を取る。
pub const BAR_HOURS: [i64; 5] = [1, 3, 6, 12, 24];

/// 再生で、期間の初めから終わりまでを渡る時間（ミリ秒）。
pub const PLAY_MS: i64 = 20_000;

/// 窓の幅の下限（ミリ秒）。点の時の枠（10 分）より狭くしない。
pub const WINDOW_MIN_MS: i64 = FRAME_SECONDS * 1000;

/// 再生を、窓の無い所から始める時の窓の幅（ミリ秒。1 日）。
pub const PLAY_WIDTH_MS: i64 = 24 * 3600 * 1000;

/// 期間 `[from_ms, to_ms)`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from_ms: i64,
    pub to_ms: i64,
}

/// 期間を分けた棒。`cost_micro_usd[k]` は、`[start_ms + k * width_ms, start_ms + (k + 1) * width_ms)` の点の額の合計。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bars {
    pub start_ms: i64,
    pub width_ms: i64,
    pub cost_micro_usd: Vec<i64>,
}

/// 棒の幅（ミリ秒）。[`BAR_HOURS`] の短い方から、期間が [`BARS_MAX`] 本以下に収まる物。1 日でも収まらなければ 1 日。
pub fn bar_ms(span: Span) -> i64 {
    let _ = span;
    0
}

/// 期間を [`bar_ms`] の幅の棒に分け、棒ごとに点の額を足す。期間の外の点は数えない。
pub fn bars(span: Span, points: &[Point]) -> Bars {
    let _ = (span, points);
    Bars::default()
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
        let _ = (text, OffsetDateTime::parse("", &Rfc3339).ok());
        None
    }

    /// `<始め>/<終わり>`（RFC 3339。UTC）の字。
    pub fn text(&self) -> String {
        String::new()
    }

    /// 時刻 `t_ms` が窓の中か。
    pub fn contains(&self, t_ms: i64) -> bool {
        let _ = t_ms;
        false
    }

    /// 帯の上で `a_ms` から `b_ms` まで引いて作る窓（向きは問わない）。期間の中に収め、幅は [`WINDOW_MIN_MS`] 以上。
    pub fn drawn(span: Span, a_ms: i64, b_ms: i64) -> Self {
        let _ = (span, a_ms, b_ms);
        Self {
            from_ms: 0,
            to_ms: 0,
        }
    }

    /// 幅を保ったまま `d_ms` 動かす。期間の外へは出ない。
    pub fn moved(self, span: Span, d_ms: i64) -> Self {
        let _ = (span, d_ms);
        self
    }

    /// 端 `edge` を `t_ms` へ動かす。期間の中に収め、幅は [`WINDOW_MIN_MS`] 以上（もう一方の端は動かさない）。
    pub fn edged(self, span: Span, edge: Edge, t_ms: i64) -> Self {
        let _ = (span, edge, t_ms);
        self
    }

    /// 期間が替わった時（読み直し）: 時刻のまま保ち、期間の外へ出た分は縮める。みな外なら無い。
    pub fn kept(self, span: Span) -> Option<Self> {
        let _ = span;
        Some(self)
    }
}

/// 再生を始める窓。窓が無いか、期間の終わりまで来ていれば、期間の初めから（幅は今の窓か [`PLAY_WIDTH_MS`]）。
/// そうでなければ今の窓から。
pub fn play_from(window: Option<Window>, span: Span) -> Window {
    let _ = span;
    window.unwrap_or(Window {
        from_ms: 0,
        to_ms: 0,
    })
}

/// 再生の 1 歩。`elapsed_ms` 経た分（期間の長さ × `elapsed_ms` / [`PLAY_MS`]）窓を進める。終わりに着けば、窓を期間の
/// 終わりに合わせ、`true`（止める）を返す。
pub fn step(window: Window, span: Span, elapsed_ms: i64) -> (Window, bool) {
    let _ = (span, elapsed_ms);
    (window, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: i64 = 3_600_000;
    const D: i64 = 24 * H;
    /// 2026-11-01T00:00:00Z。
    const T0: i64 = 1_761_955_200_000;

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
            ..Point::default()
        }
    }

    fn win(from_ms: i64, to_ms: i64) -> Window {
        Window { from_ms, to_ms }
    }

    #[test]
    fn 棒の幅は_400_本を超えない_いちばん短い物() {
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
        assert_eq!(play_from(None, s), win(T0, T0 + PLAY_WIDTH_MS));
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
}
