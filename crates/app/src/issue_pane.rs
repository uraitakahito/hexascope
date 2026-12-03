//! 課題の点（点の種類「課題」）の画面: 散布図・表・右の盤（選んだ課題の中身・変更の一覧・callboard の課題の筋への link）。
//!
//! 点は `/api/rows` と `/api/four-keys` の 2 つの答えから組んだ物（[`hexascope_core::issues()`]）。選びの鍵は課題の Key で、
//! 使用量の点の選びとは別に持つ。時の窓と絞りは掛けない。空間には出さない。
use hexascope_core::Issue;

/// 点の吹き出しの字（課題の Key と 4 つの欄）。
pub(crate) fn hover_text(issue: &Issue) -> String {
    let _ = issue;
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{self, Lang};

    #[test]
    fn 吹き出しは課題の_key_と_4_つの欄() {
        let issue = Issue {
            key: "t-1".to_owned(),
            changes: 2,
            lead_time_hours: Some(5.0),
            cost_micro_usd: 1_540_000,
            repos: vec!["o/a".to_owned(), "o/b".to_owned()],
            items: Vec::new(),
        };
        i18n::set(Lang::Ja);
        assert_eq!(
            hover_text(&issue),
            "t-1\n変更 2 ・ repo 2\nリードタイムの中央 5 時間\n額 $1.54"
        );
        let early = Issue {
            lead_time_hours: None,
            ..issue
        };
        i18n::set(Lang::En);
        assert_eq!(
            hover_text(&early),
            "t-1\n2 changes ・ 2 repos\nMedian lead time —\nCost $1.54"
        );
        i18n::set(Lang::Ja);
    }
}
