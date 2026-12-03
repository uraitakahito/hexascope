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
    /// 1 回あたりの金額（USD。点の金額 ÷ 点の回の数。回の数が 0 の点は値が無い）。
    CostPerResponse,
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
    pub const ALL: [Dim; 14] = [
        Dim::Time,
        Dim::Model,
        Dim::Role,
        Dim::Key,
        Dim::Actor,
        Dim::Agent,
        Dim::Cost,
        Dim::CostPerResponse,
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
            Dim::CostPerResponse => "costPerResponse",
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
            Dim::CostPerResponse => "1 回あたりの金額 (USD)",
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
            | Dim::CostPerResponse
            | Dim::InputTokens
            | Dim::OutputTokens
            | Dim::CacheReadTokens
            | Dim::CacheWriteTokens
            | Dim::Turns
            | Dim::MaxContext => Kind::Number,
        }
    }

    /// 金額の欄か（目盛りと点の字に `$` を付ける。log の軸の下の端も、数の欄と分ける）。
    pub fn money(self) -> bool {
        matches!(self, Dim::Cost | Dim::CostPerResponse)
    }

    /// 既定で log の軸にするか（裾の長い数: 金額・1 回あたりの金額・トークン・回の数）。文脈の長さは、裾が長くないので、そのまま。
    pub fn log(self) -> bool {
        matches!(
            self,
            Dim::Cost
                | Dim::CostPerResponse
                | Dim::InputTokens
                | Dim::OutputTokens
                | Dim::CacheReadTokens
                | Dim::CacheWriteTokens
                | Dim::Turns
        )
    }

    /// 単位（数の欄だけ）。同じ単位の軸どうしは、そろえて 1 単位を同じ長さにできる（[`crate::align`]）。
    /// 時刻とカテゴリの欄は単位を持たない。
    pub fn unit(self) -> Option<Unit> {
        match self {
            Dim::InputTokens
            | Dim::OutputTokens
            | Dim::CacheReadTokens
            | Dim::CacheWriteTokens
            | Dim::MaxContext => Some(Unit::Tokens),
            Dim::Cost | Dim::CostPerResponse => Some(Unit::Usd),
            Dim::Turns => Some(Unit::Turns),
            Dim::Time | Dim::Model | Dim::Role | Dim::Key | Dim::Actor | Dim::Agent => None,
        }
    }

    /// 既定の刻み方（[`Dim::log`] の欄は log、ほかは等間隔）。見る人は、数の欄の軸で替えられる（[`Axis`]）。
    pub fn spacing(self) -> Spacing {
        if self.log() {
            Spacing::Log
        } else {
            Spacing::Linear
        }
    }
}

/// 数の欄の単位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    /// トークン（入力・出力・cache 読み・cache 書き・文脈の長さ）。
    Tokens,
    /// USD（金額・1 回あたりの金額）。
    Usd,
    /// 回（回の数）。
    Turns,
}

/// 軸の刻み方（数の欄で、見る人が軸ごとに選ぶ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spacing {
    /// 値の log10 を座標にする。
    Log,
    /// 値をそのまま座標にする（等間隔）。
    Linear,
}

impl Spacing {
    /// どの刻み方も（画面の button に出す順）。
    pub const ALL: [Spacing; 2] = [Spacing::Log, Spacing::Linear];

    /// id（URL の `#xscale=` などと、`data-x-scale` などの欄に書く）。
    pub fn id(self) -> &'static str {
        match self {
            Spacing::Log => "log",
            Spacing::Linear => "linear",
        }
    }

    /// 画面に出す名。
    pub fn label(self) -> &'static str {
        match self {
            Spacing::Log => "log",
            Spacing::Linear => "等間隔",
        }
    }

    /// id から（知らない id は無い）。
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// 軸 1 本の、欄と刻み方。欄だけから作ると（`Dim` からの `into`）、欄の既定の刻み方（[`Dim::spacing`]）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Axis {
    pub dim: Dim,
    pub spacing: Spacing,
}

impl Axis {
    /// 欄と刻み方。
    pub fn new(dim: Dim, spacing: Spacing) -> Self {
        Self { dim, spacing }
    }

    /// 座標が値の log10 か（数の欄で、刻み方が log の時だけ。時刻とカテゴリは、刻み方に依らず、いつも偽）。
    pub fn log(self) -> bool {
        self.dim.kind() == Kind::Number && self.spacing == Spacing::Log
    }
}

impl From<Dim> for Axis {
    fn from(dim: Dim) -> Self {
        Self::new(dim, dim.spacing())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 数の欄だけが単位を持ち_トークン_ドル_回に分かれる() {
        let tokens = [
            Dim::InputTokens,
            Dim::OutputTokens,
            Dim::CacheReadTokens,
            Dim::CacheWriteTokens,
            Dim::MaxContext,
        ];
        for dim in Dim::ALL {
            let want = if tokens.contains(&dim) {
                Some(Unit::Tokens)
            } else if dim.money() {
                Some(Unit::Usd)
            } else if dim == Dim::Turns {
                Some(Unit::Turns)
            } else {
                None
            };
            assert_eq!(dim.unit(), want, "{dim:?}");
            assert_eq!(dim.unit().is_some(), dim.kind() == Kind::Number, "{dim:?}");
        }
    }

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
                Dim::CostPerResponse,
                "costPerResponse",
                "1 回あたりの金額 (USD)",
                Kind::Number,
                true,
            ),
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
            // 金額の欄（`$` を付ける）は、金額と 1 回あたりの金額だけ。
            assert_eq!(
                dim.money(),
                matches!(dim, Dim::Cost | Dim::CostPerResponse),
                "{dim:?}"
            );
            assert_eq!(dim.id(), id, "{dim:?}");
            assert_eq!(dim.label(), label, "{dim:?}");
            assert_eq!(dim.kind(), kind, "{dim:?}");
            assert_eq!(dim.log(), log, "{dim:?}");
        }
    }

    #[test]
    fn 刻み方は_log_と等間隔_欄の既定は_log_の欄が_log() {
        assert_eq!(Spacing::ALL.map(Spacing::id), ["log", "linear"]);
        assert_eq!(Spacing::ALL.map(Spacing::label), ["log", "等間隔"]);
        for s in Spacing::ALL {
            assert_eq!(Spacing::parse(s.id()), Some(s));
        }
        assert_eq!(Spacing::parse("Log"), None);
        assert_eq!(Spacing::parse(""), None);
        for dim in Dim::ALL {
            let want = if dim.log() {
                Spacing::Log
            } else {
                Spacing::Linear
            };
            assert_eq!(dim.spacing(), want, "{dim:?}");
            assert_eq!(Axis::from(dim), Axis::new(dim, want), "{dim:?}");
        }
    }

    #[test]
    fn 軸の座標が_log_なのは_数の欄で刻み方が_log_の時だけ() {
        assert!(Axis::new(Dim::Cost, Spacing::Log).log());
        assert!(!Axis::new(Dim::Cost, Spacing::Linear).log());
        assert!(Axis::new(Dim::MaxContext, Spacing::Log).log());
        assert!(!Axis::new(Dim::Time, Spacing::Log).log());
        assert!(!Axis::new(Dim::Model, Spacing::Log).log());
    }
}
