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
    /// どの欄も（画面の選びに出す順。欄を書いた順と同じで、`欄 as usize` が、ここでの位置）。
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
        match self {
            Dim::Time => "time",
            Dim::Model => "model",
            Dim::Role => "role",
            Dim::Key => "key",
            Dim::Actor => "actor",
            Dim::Agent => "agent",
            Dim::Cost => "cost",
            Dim::InputTokens => "inputTokens",
            Dim::OutputTokens => "outputTokens",
            Dim::CacheReadTokens => "cacheReadTokens",
            Dim::CacheWriteTokens => "cacheWriteTokens",
            Dim::Turns => "turns",
            Dim::MaxContext => "maxContext",
        }
    }

    /// 画面に出す名。
    pub fn label(self) -> &'static str {
        match self {
            Dim::Time => "時刻",
            Dim::Model => "モデル",
            Dim::Role => "役割",
            Dim::Key => "課題",
            Dim::Actor => "席",
            Dim::Agent => "手伝いの種類",
            Dim::Cost => "金額 (USD)",
            Dim::InputTokens => "入力トークン",
            Dim::OutputTokens => "出力トークン",
            Dim::CacheReadTokens => "cache 読みトークン",
            Dim::CacheWriteTokens => "cache 書きトークン",
            Dim::Turns => "回の数",
            Dim::MaxContext => "文脈の長さ",
        }
    }

    /// 種類。
    pub fn kind(self) -> Kind {
        match self {
            Dim::Time => Kind::Time,
            Dim::Model | Dim::Role | Dim::Key | Dim::Actor | Dim::Agent => Kind::Category,
            Dim::Cost
            | Dim::InputTokens
            | Dim::OutputTokens
            | Dim::CacheReadTokens
            | Dim::CacheWriteTokens
            | Dim::Turns
            | Dim::MaxContext => Kind::Number,
        }
    }

    /// 既定で log の軸にするか（裾の長い数: 金額・トークン・回の数）。文脈の長さは、裾が長くないので、そのまま。
    pub fn log(self) -> bool {
        matches!(
            self,
            Dim::Cost
                | Dim::InputTokens
                | Dim::OutputTokens
                | Dim::CacheReadTokens
                | Dim::CacheWriteTokens
                | Dim::Turns
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 欄ごとの_id_名_種類_log_の軸() {
        // （欄, id, 画面に出す名, 種類, 既定で log の軸か）
        let table = [
            (Dim::Time, "time", "時刻", Kind::Time, false),
            (Dim::Model, "model", "モデル", Kind::Category, false),
            (Dim::Role, "role", "役割", Kind::Category, false),
            (Dim::Key, "key", "課題", Kind::Category, false),
            (Dim::Actor, "actor", "席", Kind::Category, false),
            (Dim::Agent, "agent", "手伝いの種類", Kind::Category, false),
            (Dim::Cost, "cost", "金額 (USD)", Kind::Number, true),
            (
                Dim::InputTokens,
                "inputTokens",
                "入力トークン",
                Kind::Number,
                true,
            ),
            (
                Dim::OutputTokens,
                "outputTokens",
                "出力トークン",
                Kind::Number,
                true,
            ),
            (
                Dim::CacheReadTokens,
                "cacheReadTokens",
                "cache 読みトークン",
                Kind::Number,
                true,
            ),
            (
                Dim::CacheWriteTokens,
                "cacheWriteTokens",
                "cache 書きトークン",
                Kind::Number,
                true,
            ),
            (Dim::Turns, "turns", "回の数", Kind::Number, true),
            // 文脈の長さは、裾が長くないので log にしない。
            (
                Dim::MaxContext,
                "maxContext",
                "文脈の長さ",
                Kind::Number,
                false,
            ),
        ];
        assert_eq!(table.map(|row| row.0), Dim::ALL, "選びに出す順");
        // 並びは、欄の番号の順（欄ごとの値を、この並びの配列で持つ所が在る）。
        for (n, dim) in Dim::ALL.into_iter().enumerate() {
            assert_eq!(dim as usize, n, "{dim:?}");
        }
        for (dim, id, label, kind, log) in table {
            assert_eq!(dim.id(), id, "{dim:?}");
            assert_eq!(dim.label(), label, "{dim:?}");
            assert_eq!(dim.kind(), kind, "{dim:?}");
            assert_eq!(dim.log(), log, "{dim:?}");
        }
    }
}
