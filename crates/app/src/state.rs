//! 画面の状態のうち、描かない物: 期間・欄の割り当て・次に読む問い・読めなかった訳・`data-` の欄に書く今の状態。
use usagescope_core::{Answer, Dim};

/// 自動で読み直す間（ミリ秒）。10 分。前に読み始めた時から数える。
pub const REFRESH_MS: i64 = 600_000;

/// 見る期間（今から遡る長さ）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Period {
    Week,
    /// 初めの期間。
    #[default]
    Month,
    Quarter,
    Year,
}

impl Period {
    /// 選べる期間（画面に出す順）。
    pub const ALL: [Period; 4] = [Period::Week, Period::Month, Period::Quarter, Period::Year];

    /// 長さ（日）。
    pub fn days(self) -> i64 {
        0
    }

    /// 画面に出す名。
    pub fn label(self) -> &'static str {
        ""
    }
}

/// 欄の割り当て（X 軸・Y 軸・色・大きさ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slots {
    pub x: Dim,
    pub y: Dim,
    pub color: Dim,
    pub size: Dim,
}

impl Default for Slots {
    /// 既定の割り当て。
    fn default() -> Self {
        Self {
            x: Dim::Time,
            y: Dim::Time,
            color: Dim::Time,
            size: Dim::Time,
        }
    }
}

/// 次に読む問い（`/api/rows` の期間。RFC 3339 の UTC の字）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub from: String,
    pub to: String,
}

impl Request {
    /// 今（UNIX の時刻。ミリ秒）から `days` 日遡る期間。秒より下は切り捨てる。
    pub fn back(now_ms: i64, days: i64) -> Self {
        let _ = (now_ms, days);
        Self {
            from: String::new(),
            to: String::new(),
        }
    }

    /// 読む先の path と引数（`/api/rows?from=…&to=…`）。
    pub fn path(&self) -> String {
        String::new()
    }
}

/// 読めなかった訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// usagescope のサーバーにつながらない。
    Connect,
    /// サーバーが castlist に聞けなかった（502）。
    Castlist,
    /// サーバーが混んでいるか、時間がかかりすぎた（503）。
    Busy,
    /// ほかの状態の答え。
    Status(u16),
    /// 答えを読めない（JSON の形が違う）。
    Unreadable,
}

impl Failure {
    /// 画面に出す訳の字。
    pub fn text(self) -> String {
        String::new()
    }
}

/// `/api/rows` の答え（状態と本文）を、答えか、読めなかった訳にする。
pub fn read(status: u16, body: &[u8]) -> Result<Answer, Failure> {
    let _ = (status, body);
    Err(Failure::Unreadable)
}

/// 画面の今の状態（wasm の時、`document.body` の `data-` の欄に書く。e2e の試験が読む）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// `loading`（初めの読みの間）・`ready`（行を出している）・`error`（初めの読みで届かなかった）。
    pub state: &'static str,
    /// まとめる前の行の数。
    pub rows: usize,
    /// 点（まとめた行）の数。
    pub points: usize,
    /// 割り当てた欄の id。
    pub x: &'static str,
    pub y: &'static str,
    pub color: &'static str,
    pub size: &'static str,
    /// 途中までなら、その訳（`pages`・`time`）。全部なら `false`。
    pub truncated: &'static str,
    /// 最後に読めた時刻（答えの `asOf`）。まだ読めていなければ空。
    pub as_of: String,
}
