//! 週の数の行（時の帯の下）。four-keys の週ごとの数（[`hexascope_core::weeks()`]）を、週ごとに 1 つの字で横に並べる:
//! `W48 デプロイ 164（推 12）・変更障害率 5%（推し量り 9）・リードタイム 0.5 時間`。
//!
//! - 端の週（答えの期間に収まりきらない週。[`WeekTotal::partial`]）は、週の名の後に「（途中）」。
//! - 週の名は年を落とす（`W48`）。期間が ISO の年をまたぎ、同じ週の番号が 2 つ在る時（1 年の期間の初めと終わり）だけ、
//!   どの週にも年を付ける（`2025-W48`。[`dated`]）。
//! - 推し量りを含む数（デプロイ・変更障害率）は黄（[`INFERRED`]）で、字でも「推」「推し量り」と書く。記した物だけ
//!   （`recorded`）の時は [`WeekTotal::recorded`] で描くので、推し量りの印も字も無い。
//! - 額は出さない（時の帯の棒が額）。復元時間も出さない（中央は repo をまたいで足せない）。
//! - 週が多くて行に入らない時は、行の内で横に送る（初めは右の端。いちばん新しい週が見える）。週の数は限らない
//!   （1 年でも 53 週）。字は折り返さない（行の高さ [`HEIGHT`] は 1 行の分）。
use egui::text::{LayoutJob, TextFormat};
use std::collections::HashSet;

use egui::{FontId, Label, ScrollArea, TextWrapMode};
use hexascope_core::WeekTotal;

use crate::app::mute;
use crate::i18n::{t, t_args};
use crate::issue_pane::hours;
use crate::theme::{FG, INFERRED};

/// 行の高さ（画面の点の単位。時の帯の高さ [`crate::strip::HEIGHT`] とは別に足す）。
pub(crate) const HEIGHT: f32 = 26.0;

/// 字の大きさ。
const SIZE: f32 = 12.0;

/// 行の右の端に空ける幅（入口の HTML が canvas の右下の隅に重ねる「licenses」の link（`web-src/app.css` の `#licenses`）の
/// 下に、いちばん新しい週の字を置かない）。
const CORNER: f32 = 48.0;

/// 週の名に年を付けるか（同じ週の番号が 2 つの ISO の年に在る時。週は月曜ごとに 1 つなので、番号が重なれば年が違う）。
pub(crate) fn dated(weeks: &[WeekTotal]) -> bool {
    let mut numbers = HashSet::new();
    !weeks.iter().all(|w| numbers.insert(number(&w.week)))
}

/// 週の番号（`2026-W48` → `W48`）。
fn number(week: &str) -> &str {
    week.rsplit_once('-').map_or(week, |(_, w)| w)
}

/// 週 1 つの字の切れ（字と、推し量りを含む数か）。つなぐと週の字になる。`dated` なら週の名に年を付ける（[`dated`]）。
pub(crate) fn pieces(total: &WeekTotal, recorded: bool, dated: bool) -> Vec<(String, bool)> {
    let numbers = if recorded {
        &total.recorded
    } else {
        &total.all
    };
    // `2026-W48` → `W48`（年は、吹き出しの字に書く。番号が重なる時だけ `2026-W48` のまま）。
    let name = if dated {
        total.week.as_str()
    } else {
        number(&total.week)
    };
    let head = if total.partial {
        format!("{name}{} ", t("weeks-partial"))
    } else {
        format!("{name} ")
    };
    let mut deploys = t_args("weeks-deploys", &[("count", numbers.deployments.into())]);
    if numbers.inferred_deployments > 0 {
        deploys += &t_args(
            "weeks-deploys-inferred",
            &[("count", numbers.inferred_deployments.into())],
        );
    }
    let rate = numbers
        .change_failure_rate
        .map_or_else(|| "—".to_owned(), |r| format!("{:.0}%", r * 100.0));
    let mut rate = t_args("weeks-rate", &[("rate", rate.into())]);
    if numbers.inferred_failed_deployments > 0 {
        rate += &t_args(
            "weeks-rate-inferred",
            &[("count", numbers.inferred_failed_deployments.into())],
        );
    }
    let lead = t_args(
        "weeks-lead",
        &[("lead", hours(numbers.lead_time_hours).into())],
    );
    let sep = t("weeks-sep");
    vec![
        (head, false),
        (deploys, numbers.inferred_deployments > 0),
        (sep.clone(), false),
        (rate, numbers.inferred_failed_deployments > 0),
        (sep, false),
        (lead, false),
    ]
}

/// 推し量りのデプロイの和（記した物だけなら 0。`data-inferred`）。
pub(crate) fn inferred(weeks: &[WeekTotal], recorded: bool) -> i64 {
    if recorded {
        return 0;
    }
    weeks.iter().map(|w| w.all.inferred_deployments).sum()
}

/// 週 1 つの字（推し量りを含む数は黄）。
fn job(total: &WeekTotal, recorded: bool, dated: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (text, inferred) in pieces(total, recorded, dated) {
        let color = if inferred { INFERRED } else { FG };
        job.append(
            &text,
            0.0,
            TextFormat::simple(FontId::proportional(SIZE), color),
        );
    }
    job
}

/// 行を描く（`weeks` は月曜の順。無ければ、その訳）。
pub(crate) fn show(ui: &mut egui::Ui, weeks: &[WeekTotal], recorded: bool) {
    if weeks.is_empty() {
        ui.label(mute(&t("weeks-empty")));
        return;
    }
    let dated = dated(weeks);
    ScrollArea::horizontal()
        .id_salt("weeks")
        .stick_to_right(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, total) in weeks.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    let (week, monday) = (total.week.clone(), total.monday.clone());
                    let hover = if total.partial {
                        t_args(
                            "weeks-hover-partial",
                            &[("week", week.into()), ("monday", monday.into())],
                        )
                    } else {
                        t_args(
                            "weeks-hover",
                            &[("week", week.into()), ("monday", monday.into())],
                        )
                    };
                    ui.add(Label::new(job(total, recorded, dated)).wrap_mode(TextWrapMode::Extend))
                        .on_hover_text(hover);
                }
                ui.add_space(CORNER);
            });
        });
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
        let all = pieces(&total(), false, false);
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
        let only = pieces(&total(), true, false);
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
            joined(&pieces(&week, false, false)),
            "W47（途中） デプロイ 0・変更障害率 —・リードタイム —"
        );
        i18n::set(Lang::En);
        assert_eq!(
            joined(&pieces(&total(), false, false)),
            "W47 deploys 5 (inferred 2) · change failure rate 20% (inferred 1) · lead time 0.5 h"
        );
        assert_eq!(
            joined(&pieces(&week, false, false)),
            "W47 (partial) deploys 0 · change failure rate — · lead time —"
        );
        i18n::set(Lang::Ja);
    }

    #[test]
    fn 同じ週の番号が_2_つの年に在る時だけ_週の名に年を付ける_英語も同じ() {
        let at = |week: &str| WeekTotal {
            week: week.to_owned(),
            ..total()
        };
        assert!(dated(&[at("2025-W48"), at("2026-W01"), at("2026-W48")]));
        assert!(!dated(&[at("2025-W52"), at("2026-W01")]));
        assert!(!dated(&[at("2026-W47")]));
        i18n::set(Lang::En);
        assert_eq!(
            joined(&pieces(&at("2025-W48"), true, true)),
            "2025-W48 deploys 3 · change failure rate 0% · lead time 0.5 h"
        );
        i18n::set(Lang::Ja);
    }
}
