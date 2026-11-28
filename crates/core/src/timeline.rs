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
