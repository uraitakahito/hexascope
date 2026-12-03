//! 週の数の行（時の帯の下）。four-keys の週ごとの数（[`hexascope_core::weeks()`]）を、週ごとに 1 つの字で並べる。
use hexascope_core::WeekTotal;

/// 行の高さ（画面の点の単位）。
pub(crate) const HEIGHT: f32 = 24.0;

/// 週 1 つの字の切れ（字と、推し量りを含む数か）。
pub(crate) fn pieces(total: &WeekTotal, recorded: bool) -> Vec<(String, bool)> {
    let _ = (total, recorded);
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{self, Lang};
    use hexascope_core::Numbers;

    fn total() -> WeekTotal {
        WeekTotal {
            week: "2026-W47".to_owned(),
            monday: "2026-11-16".to_owned(),
            partial: false,
            all: Numbers {
                deployments: 5,
                inferred_deployments: 2,
                failed_deployments: 1,
                inferred_failed_deployments: 1,
                change_failure_rate: Some(0.2),
                lead_time_hours: Some(0.5),
            },
            recorded: Numbers {
                deployments: 3,
                inferred_deployments: 0,
                failed_deployments: 0,
                inferred_failed_deployments: 0,
                change_failure_rate: Some(0.0),
                lead_time_hours: Some(0.5),
            },
        }
    }

    fn joined(pieces: &[(String, bool)]) -> String {
        pieces.iter().map(|(text, _)| text.as_str()).collect()
    }

    #[test]
    fn 週の字は_推し量りを含む数だけに印が付き_記した物だけでは印も推し量りの字も無い() {
        i18n::set(Lang::Ja);
        let all = pieces(&total(), false);
        assert_eq!(
            joined(&all),
            "W47 デプロイ 5（推 2）・変更障害率 20%（推し量り 1）・リードタイム 0.5 時間"
        );
        let marked: Vec<&str> = all
            .iter()
            .filter(|(_, inferred)| *inferred)
            .map(|(text, _)| text.as_str())
            .collect();
        assert_eq!(
            marked,
            ["デプロイ 5（推 2）", "変更障害率 20%（推し量り 1）"]
        );
        let only = pieces(&total(), true);
        assert_eq!(
            joined(&only),
            "W47 デプロイ 3・変更障害率 0%・リードタイム 0.5 時間"
        );
        assert!(only.iter().all(|(_, inferred)| !inferred));
    }

    #[test]
    fn 端の週は途中と書き_デプロイの無い週の率と変更の無い週のリードタイムは_ダッシュ() {
        i18n::set(Lang::Ja);
        let mut week = total();
        week.partial = true;
        week.all = Numbers::default();
        assert_eq!(
            joined(&pieces(&week, false)),
            "W47（途中） デプロイ 0・変更障害率 —・リードタイム —"
        );
        i18n::set(Lang::En);
        assert_eq!(
            joined(&pieces(&total(), false)),
            "W47 deploys 5 (inferred 2) · change failure rate 20% (inferred 1) · lead time 0.5 h"
        );
        assert_eq!(
            joined(&pieces(&week, false)),
            "W47 (partial) deploys 0 · change failure rate — · lead time —"
        );
        i18n::set(Lang::Ja);
    }
}
