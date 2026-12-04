//! 欄（frame の列）の、画面の上の扱いの決まり: 種類（[`Kind`]）・単位（[`Unit`]）・軸の刻み方（[`Spacing`]）と、
//! 軸 1 本（列と刻み方。[`Axis`]）。
//!
//! 欄そのもの（id・名・単位・既定の刻み方）は、frame の列の記述（[`crate::frame::Field`]）が持つ。列ごとの値は
//! [`crate::View`] が引く（[`crate::View::kind`]・[`crate::View::unit`]・[`crate::View::spacing`]）。
//! 画面に出す名は、画面（`hexascope-app` の `i18n`）が、列の `label` か言語ごとの訳の file から引く（芯は言語を知らない）。

/// 欄の種類（列の値の形から決まる: 時刻の列は時刻・字の列はカテゴリ・数の列は数。frame の役で言えば、`time` は時刻・
/// `dimension` はカテゴリ（字の列）・`measure` は数）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 時刻（連なる値。目盛りは日と時）。
    Time,
    /// カテゴリ（名の集まり。図の上では番号）。
    Category,
    /// 数。
    Number,
}

/// 数の欄の単位（列の `unit` か `currency`）。同じ単位の軸どうしは、そろえて 1 単位を同じ長さにできる
/// （[`crate::align`]）。`unit` の列と `currency` の列は、字が同じでも、違う単位とみなす。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit<'a> {
    /// 単位（UCUM の字。`{token}`・`min` など）。
    Ucum(&'a str),
    /// 金額の通貨（ISO 4217。`USD` など）。
    Currency(&'a str),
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

    /// id から（知らない id は無い）。
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
}

/// 軸 1 本の、列（frame の列の並びの番号）と刻み方。列の既定の刻み方の軸は [`crate::View::axis`] で作る。
/// 列の数より大きい番号は「無い列」（どの写しも、無い列の値（0・空の字など）を返す）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Axis {
    pub column: usize,
    pub spacing: Spacing,
}

impl Axis {
    /// 列と刻み方。
    pub fn new(column: usize, spacing: Spacing) -> Self {
        Self { column, spacing }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 刻み方は_log_と等間隔() {
        assert_eq!(Spacing::ALL.map(Spacing::id), ["log", "linear"]);
        for s in Spacing::ALL {
            assert_eq!(Spacing::parse(s.id()), Some(s));
        }
        assert_eq!(Spacing::parse("Log"), None);
        assert_eq!(Spacing::parse(""), None);
    }
}
