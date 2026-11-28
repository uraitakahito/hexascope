//! 画面で選べる欄（次元）。見る人が、X 軸・Y 軸・色・大きさに割り当てる。
//!
//! 欄ごとに決まっている物: 画面に出す名・種類（時刻・カテゴリ・数）・既定で log の軸にするか・`data-` の欄や設定に書く id。

/// 欄の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 時刻（連なる値。目盛りは日と時）。
    Time,
    /// カテゴリ（名の集まり。図の上では番号）。
    Category,
    /// 数。
    Number,
}

/// 欄（次元）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dim {
    /// 時刻（まとめた行の、区間の終わりの時刻）。
    Time,
    Model,
    /// 役割（ラベル `tpm.role`）。
    Role,
    /// 課題（ラベル `tpm.subject`。無ければ `tpm.key`）。
    Key,
    /// 席（アクター）。
    Actor,
    /// 手伝い（subagent）の種類。本体の回は `main`。
    Agent,
    /// 金額（USD）。
    Cost,
    InputTokens,
    OutputTokens,
    CacheReadTokens,
    CacheWriteTokens,
    /// 回の数。
    Turns,
    /// 文脈の長さ（トークン）。
    MaxContext,
}

impl Dim {
    /// どの欄も（画面の選びに出す順）。
    pub const ALL: [Dim; 13] = [
        Dim::Time,
        Dim::Model,
        Dim::Role,
        Dim::Key,
        Dim::Actor,
        Dim::Agent,
        Dim::Cost,
        Dim::InputTokens,
        Dim::OutputTokens,
        Dim::CacheReadTokens,
        Dim::CacheWriteTokens,
        Dim::Turns,
        Dim::MaxContext,
    ];

    /// 欄の id（英字。画面が `document.body` の `data-` の欄に書く）。
    pub fn id(self) -> &'static str {
        ""
    }

    /// 画面に出す名。
    pub fn label(self) -> &'static str {
        ""
    }

    /// 種類。
    pub fn kind(self) -> Kind {
        Kind::Number
    }

    /// 既定で log の軸にするか（裾の長い数: 金額・トークン・回の数）。
    pub fn log(self) -> bool {
        false
    }
}
