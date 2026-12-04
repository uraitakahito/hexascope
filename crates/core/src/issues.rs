//! 課題の点と週の数の計算（画面が `/api/rows` と `/api/four-keys` の 2 つの答えから組む。外に触らない）。
//!
//! - [`issues`]: 課題の Key で、`/api/rows` の行の額と、four-keys の変更を結ぶ。点 1 つが課題の Key 1 つで、変更と額の
//!   両方がある課題だけを点にする。結べなかった額と変更は数える（[`Unlinked`]）。変更は merge の時が答えの期間
//!   `[from, to)` の内の物だけ（中継が `ListChanges` の from を広げて読んだ、窓の前の merge は除く）。
//! - [`issue_key`]: 席の課題の名（名の表 `keys` の値。`tpm.subject`、無ければ `tpm.key`）を、課題の Key にする
//!   （`.` の前で切る。`CAPTURE-509.staff` → `CAPTURE-509`）。切るのはこの計算の中だけで、`/api/rows` の名の表は変えない。
//! - [`weeks`]: repo ごと・ISO の週（UTC）ごとの数を、週ごとに足す（[`WeekTotal`]）。リードタイムは、その週に
//!   デプロイした変更（デプロイの時が答えの期間の内。窓の前に merge した変更も入る）の中央。
use std::collections::{BTreeMap, BTreeSet};

use time::format_description::well_known::Rfc3339;
use time::{Date, Duration, Month, OffsetDateTime, UtcOffset};

use crate::four_keys::{Change, FourKeys};
use crate::rows::{Answer, NO_NAME};

/// 課題の点 1 つ（課題の Key 1 つ）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Issue {
    /// 課題の Key（`AI-55`・`t-x7k2`）。
    pub key: String,
    /// 変更の数。
    pub changes: u32,
    /// リードタイム（時間）の中央。リードタイムの有る変更が無ければ無い。
    pub lead_time_hours: Option<f64>,
    /// 額（100 万分の 1 ドル）。この Key の席の行の額の和。
    pub cost_micro_usd: i64,
    /// 触った repo（`owner/name`。字の順。重ならない）。
    pub repos: Vec<String>,
    /// 変更の一覧（four-keys の答えの順。merge した順）。
    pub items: Vec<IssueChange>,
}

impl Issue {
    /// 触った repo の数。
    pub fn repo_count(&self) -> u32 {
        u32::try_from(self.repos.len()).unwrap_or(u32::MAX)
    }
}

/// 課題の点の変更 1 つ。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IssueChange {
    /// `owner/name`。
    pub repo: String,
    /// PR の番号。
    pub number: i64,
    /// リードタイム（時間）。まだ数えたデプロイに入っていなければ無い。
    pub lead_time_hours: Option<f64>,
    /// デプロイした時刻（RFC 3339）。まだなら無い。
    pub deployed_at: Option<String>,
}

/// 結べなかった物の数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unlinked {
    /// 額のうち、課題の Key の無い席（名の表の値が「（無し）」）の分（100 万分の 1 ドル）。
    pub cost_without_key_micro_usd: i64,
    /// 額のうち、変更の無い課題の分（100 万分の 1 ドル）。
    pub cost_without_changes_micro_usd: i64,
    /// 変更のうち、額の無い課題の分（数）。
    pub changes_without_cost: u32,
    /// 変更のうち、課題の Key の無い物（four-keys が Key を読めなかった変更。数）。
    pub changes_without_key: u32,
}

/// 課題の点と、結べなかった物。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Issues {
    /// 課題の点（Key の字の順）。
    pub points: Vec<Issue>,
    pub unlinked: Unlinked,
}

/// 週 1 つの、8 つの repo を足した数。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeekTotal {
    /// ISO の週（`2026-W49`。UTC）。
    pub week: String,
    /// 週の初めの月曜（`2026-11-30`）。
    pub monday: String,
    /// 週が答えの期間 `[from, to)` に収まりきらない（月曜 0 時が `from` より前か、次の月曜 0 時が `to` より後）。
    /// four-keys は期間の中だけを数えるので、数は途中まで。
    pub partial: bool,
    /// 推し量りを含む数（既定）。
    pub all: Numbers,
    /// 記した物だけの数（`recordedOnly=true`。推し量りは 0）。
    pub recorded: Numbers,
}

/// 週 1 つの数。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Numbers {
    /// デプロイ。
    pub deployments: i64,
    /// デプロイのうち推し量りの物（repo ごとに `deployments − recordedDeployments`、負なら 0 を足す。おおむねの数）。
    pub inferred_deployments: i64,
    /// 障害が結ばれたデプロイ。
    pub failed_deployments: i64,
    /// 障害が結ばれたデプロイのうち、推し量りの障害だけが結ばれた物。
    pub inferred_failed_deployments: i64,
    /// 変更障害率（障害 ÷ デプロイ。0〜1）。デプロイが 0 なら無い。
    pub change_failure_rate: Option<f64>,
    /// その週にデプロイした変更（`deployedAt` がその週で、答えの期間 `[from, to)` の内）のリードタイム（時間）の中央。
    /// 窓の前に merge した変更も入る。無ければ無い。
    pub lead_time_hours: Option<f64>,
}

/// 席の課題の名を、課題の Key にする（`.` の前で切る）。「（無し）」・空なら無い。
pub fn issue_key(name: &str) -> Option<&str> {
    if name == NO_NAME {
        return None;
    }
    name.split('.').next().filter(|key| !key.is_empty())
}

/// 中央の値（偶数なら真ん中の 2 つの平均）。無ければ無い。
pub fn median(values: impl IntoIterator<Item = f64>) -> Option<f64> {
    let mut values: Vec<f64> = values.into_iter().collect();
    values.sort_by(f64::total_cmp);
    let n = values.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(values[n / 2]),
        _ => Some((values[n / 2 - 1] + values[n / 2]) / 2.0),
    }
}

/// 課題の点（課題の Key で、行の額と変更を結ぶ）。
pub fn issues(rows: &Answer, four_keys: &FourKeys) -> Issues {
    let mut unlinked = Unlinked::default();
    let span = span(four_keys);

    // 課題の Key → 額。
    let mut costs: BTreeMap<&str, i64> = BTreeMap::new();
    let columns = &rows.rows;
    for (key, cost) in columns.key.iter().zip(&columns.cost_micro_usd) {
        let name = usize::try_from(*key).ok().and_then(|k| rows.keys.get(k));
        match name.and_then(|name| issue_key(name)) {
            Some(key) => {
                let sum = costs.entry(key).or_default();
                *sum = sum.saturating_add(*cost);
            }
            None => {
                unlinked.cost_without_key_micro_usd =
                    unlinked.cost_without_key_micro_usd.saturating_add(*cost);
            }
        }
    }

    // 課題の Key → 変更（答えの順）。merge の時が期間の外の変更（広げて読んだ分）は、点にも結べなかった数にも入れない。
    let mut changes: BTreeMap<&str, Vec<&Change>> = BTreeMap::new();
    for change in four_keys
        .changes
        .iter()
        .filter(|c| inside(&c.merged_at, span))
    {
        match change.issue_key.as_deref().filter(|key| !key.is_empty()) {
            Some(key) => changes.entry(key).or_default().push(change),
            None => unlinked.changes_without_key = unlinked.changes_without_key.saturating_add(1),
        }
    }

    let mut points = Vec::new();
    for (key, items) in &changes {
        let count = u32::try_from(items.len()).unwrap_or(u32::MAX);
        let Some(cost) = costs.get(key) else {
            unlinked.changes_without_cost = unlinked.changes_without_cost.saturating_add(count);
            continue;
        };
        let repos: BTreeSet<&str> = items.iter().map(|c| c.repo.as_str()).collect();
        points.push(Issue {
            key: (*key).to_owned(),
            changes: count,
            lead_time_hours: median(items.iter().filter_map(|c| c.lead_time_hours)),
            cost_micro_usd: *cost,
            repos: repos.into_iter().map(str::to_owned).collect(),
            items: items
                .iter()
                .map(|c| IssueChange {
                    repo: c.repo.clone(),
                    number: c.number,
                    lead_time_hours: c.lead_time_hours,
                    deployed_at: c.deployed_at.clone(),
                })
                .collect(),
        });
    }
    unlinked.cost_without_changes_micro_usd = costs
        .iter()
        .filter(|(key, _)| !changes.contains_key(*key))
        .fold(0_i64, |sum, (_, cost)| sum.saturating_add(*cost));

    Issues { points, unlinked }
}

/// 週ごとに、repo を足した数（月曜の順）。
pub fn weeks(four_keys: &FourKeys) -> Vec<WeekTotal> {
    let span = span(four_keys);
    let (from, to) = span;

    // 月曜（`2026-11-30`。字の順が日の順）→ 週。
    let mut totals: BTreeMap<&str, WeekTotal> = BTreeMap::new();
    for week in &four_keys.weeks {
        let total = totals
            .entry(week.monday.as_str())
            .or_insert_with(|| WeekTotal {
                week: week.week.clone(),
                monday: week.monday.clone(),
                partial: partial(&week.monday, from, to),
                ..WeekTotal::default()
            });
        let (deployments, recorded) = (
            i64::from(week.deployments),
            i64::from(week.recorded_deployments),
        );
        let all = &mut total.all;
        all.deployments += deployments;
        all.inferred_deployments += (deployments - recorded).max(0);
        all.failed_deployments += i64::from(week.failed_deployments);
        all.inferred_failed_deployments += i64::from(week.inferred_failed_deployments);
        let only = &mut total.recorded;
        only.deployments += recorded;
        only.failed_deployments += i64::from(week.recorded_failed_deployments);
    }

    // 月曜 → その週にデプロイした変更のリードタイム。週の数（`GetMetrics`）は期間の内のデプロイを数えるので、デプロイの時が
    // 期間の外の変更は入れない（期間が週の途中から始まる時の、from より前のデプロイ）。
    let mut leads: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for change in &four_keys.changes {
        let (Some(deployed_at), Some(lead)) = (&change.deployed_at, change.lead_time_hours) else {
            continue;
        };
        if !inside(deployed_at, span) {
            continue;
        }
        if let Some(monday) = monday_of(deployed_at) {
            leads.entry(monday).or_default().push(lead);
        }
    }

    totals
        .into_values()
        .map(|mut total| {
            let lead = leads
                .get(&total.monday)
                .and_then(|leads| median(leads.iter().copied()));
            for numbers in [&mut total.all, &mut total.recorded] {
                numbers.change_failure_rate = rate(numbers.failed_deployments, numbers.deployments);
                // 変更（`ListChanges`）は記した物だけの読みを持たないので、どちらも同じ中央。
                numbers.lead_time_hours = lead;
            }
            total
        })
        .collect()
}

/// 答えの期間（`from`・`to`）。読めなければ無い。
fn span(four_keys: &FourKeys) -> (Option<OffsetDateTime>, Option<OffsetDateTime>) {
    let parse = |t: &str| OffsetDateTime::parse(t, &Rfc3339).ok();
    (parse(&four_keys.from), parse(&four_keys.to))
}

/// 時刻（RFC 3339）が、期間 `[from, to)` の外とは言えないか（時刻か期間の端が読めなければ、外とは言えないので内）。
fn inside(t: &str, (from, to): (Option<OffsetDateTime>, Option<OffsetDateTime>)) -> bool {
    let Ok(t) = OffsetDateTime::parse(t, &Rfc3339) else {
        return true;
    };
    from.is_none_or(|from| from <= t) && to.is_none_or(|to| t < to)
}

/// 障害 ÷ デプロイ。デプロイが 0 なら無い。
fn rate(failed: i64, deployments: i64) -> Option<f64> {
    (deployments > 0).then(|| failed as f64 / deployments as f64)
}

/// 時刻（RFC 3339）の、UTC の ISO の週の月曜（`2026-11-30`）。読めなければ無い。
fn monday_of(t: &str) -> Option<String> {
    let date = OffsetDateTime::parse(t, &Rfc3339)
        .ok()?
        .to_offset(UtcOffset::UTC)
        .date();
    let monday = date.checked_sub(Duration::days(i64::from(
        date.weekday().number_days_from_monday(),
    )))?;
    Some(format!(
        "{:04}-{:02}-{:02}",
        monday.year(),
        u8::from(monday.month()),
        monday.day()
    ))
}

/// 月曜（`2026-11-30`）の週が、期間 `[from, to)` に収まりきらないか。月曜・期間が読めなければ、収まるとは言えないので途中。
fn partial(monday: &str, from: Option<OffsetDateTime>, to: Option<OffsetDateTime>) -> bool {
    let (Some(start), Some(from), Some(to)) = (date(monday), from, to) else {
        return true;
    };
    let start = start.midnight().assume_utc();
    start < from || start + Duration::weeks(1) > to
}

/// `YYYY-MM-DD` の日。
fn date(text: &str) -> Option<Date> {
    let mut parts = text.splitn(3, '-');
    let year = parts.next()?.parse().ok()?;
    let month = Month::try_from(parts.next()?.parse::<u8>().ok()?).ok()?;
    let day = parts.next()?.parse().ok()?;
    Date::from_calendar_date(year, month, day).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::four_keys::Week;
    use crate::rows::Columns;

    /// 名の表 `keys` と、行ごとの（`keys` の番号, 額）から、`/api/rows` の答えを作る。
    fn answer(keys: &[&str], rows: &[(u32, i64)]) -> Answer {
        Answer {
            keys: keys.iter().map(|k| (*k).to_owned()).collect(),
            rows: Columns {
                t: rows
                    .iter()
                    .map(|_| "2026-12-04T00:10:00Z".to_owned())
                    .collect(),
                key: rows.iter().map(|(k, _)| *k).collect(),
                cost_micro_usd: rows.iter().map(|(_, c)| *c).collect(),
                ..Columns::default()
            },
            ..Answer::default()
        }
    }

    fn change(
        repo: &str,
        number: i64,
        key: Option<&str>,
        lead: Option<f64>,
        deployed_at: Option<&str>,
    ) -> Change {
        Change {
            repo: repo.to_owned(),
            number,
            issue_key: key.map(str::to_owned),
            lead_time_hours: lead,
            merged_at: "2026-12-01T00:00:00Z".to_owned(),
            deployed_at: deployed_at.map(str::to_owned),
        }
    }

    fn four_keys(from: &str, to: &str, changes: Vec<Change>, weeks: Vec<Week>) -> FourKeys {
        FourKeys {
            from: from.to_owned(),
            to: to.to_owned(),
            as_of: "2026-12-04T00:00:00Z".to_owned(),
            truncated: false,
            changes,
            weeks,
        }
    }

    /// repo の週 1 つ（デプロイ・障害・推し量りの障害・記したデプロイ・記した障害）。
    fn week(repo: &str, week: &str, monday: &str, n: [i32; 5]) -> Week {
        Week {
            repo: repo.to_owned(),
            week: week.to_owned(),
            monday: monday.to_owned(),
            deployments: n[0],
            failed_deployments: n[1],
            inferred_failed_deployments: n[2],
            recorded_deployments: n[3],
            recorded_failed_deployments: n[4],
        }
    }

    #[test]
    fn 課題の_key_は_点の前で切る_点の無い名はそのまま_無しと空は無い() {
        // subject（`tpm.subject` の値）の形。
        assert_eq!(issue_key("CAPTURE-509.staff"), Some("CAPTURE-509"));
        // key（`tpm.key` の値。担当の印まで付いた形）。
        assert_eq!(issue_key("t-9gxu.swe.1"), Some("t-9gxu"));
        // `.` の無い key。
        assert_eq!(issue_key("AI-55"), Some("AI-55"));
        // 名の無い席・空・`.` から始まる名。
        assert_eq!(issue_key(NO_NAME), None);
        assert_eq!(issue_key(""), None);
        assert_eq!(issue_key(".staff"), None);
    }

    #[test]
    fn 中央は_奇数なら真ん中_偶数なら真ん中の_2_つの平均_無ければ無い() {
        assert_eq!(median([5.0, 1.0, 3.0]), Some(3.0));
        assert_eq!(median([4.0, 1.0, 3.0, 2.0]), Some(2.5));
        assert_eq!(median([7.0]), Some(7.0));
        assert_eq!(median([]), None);
    }

    #[test]
    fn 課題の点は_変更と額の両方がある課題_額は席の_key_を切って足す() {
        let rows = answer(
            &["AI-55.staff", "AI-55", "t-x7k2.swe.1", NO_NAME, "AI-63"],
            &[(0, 100), (1, 20), (2, 3), (3, 4000), (4, 50_000), (0, 1)],
        );
        let fk = four_keys(
            "2026-11-30T00:00:00Z",
            "2026-12-07T00:00:00Z",
            vec![
                change(
                    "o/b",
                    7,
                    Some("AI-55"),
                    Some(10.0),
                    Some("2026-12-02T00:00:00Z"),
                ),
                change(
                    "o/a",
                    3,
                    Some("AI-55"),
                    Some(2.0),
                    Some("2026-12-01T00:00:00Z"),
                ),
                change("o/a", 4, Some("AI-55"), None, None),
                change(
                    "o/c",
                    1,
                    Some("t-x7k2"),
                    Some(1.5),
                    Some("2026-12-01T00:00:00Z"),
                ),
                change("o/c", 2, Some("AI-99"), Some(1.0), None),
                change("o/c", 5, Some("AI-99"), None, None),
                change("o/c", 6, None, Some(1.0), None),
            ],
            vec![],
        );
        let got = issues(&rows, &fk);
        assert_eq!(
            got.points,
            vec![
                Issue {
                    key: "AI-55".to_owned(),
                    changes: 3,
                    lead_time_hours: Some(6.0),
                    cost_micro_usd: 121,
                    repos: vec!["o/a".to_owned(), "o/b".to_owned()],
                    items: vec![
                        IssueChange {
                            repo: "o/b".to_owned(),
                            number: 7,
                            lead_time_hours: Some(10.0),
                            deployed_at: Some("2026-12-02T00:00:00Z".to_owned()),
                        },
                        IssueChange {
                            repo: "o/a".to_owned(),
                            number: 3,
                            lead_time_hours: Some(2.0),
                            deployed_at: Some("2026-12-01T00:00:00Z".to_owned()),
                        },
                        IssueChange {
                            repo: "o/a".to_owned(),
                            number: 4,
                            lead_time_hours: None,
                            deployed_at: None,
                        },
                    ],
                },
                Issue {
                    key: "t-x7k2".to_owned(),
                    changes: 1,
                    lead_time_hours: Some(1.5),
                    cost_micro_usd: 3,
                    repos: vec!["o/c".to_owned()],
                    items: vec![IssueChange {
                        repo: "o/c".to_owned(),
                        number: 1,
                        lead_time_hours: Some(1.5),
                        deployed_at: Some("2026-12-01T00:00:00Z".to_owned()),
                    }],
                },
            ]
        );
        assert_eq!(got.points[0].repo_count(), 2);
        assert_eq!(
            got.unlinked,
            Unlinked {
                cost_without_key_micro_usd: 4000,
                cost_without_changes_micro_usd: 50_000,
                changes_without_cost: 2,
                changes_without_key: 1,
            }
        );
    }

    #[test]
    fn リードタイムの有る変更が無い課題は_中央が無い() {
        let rows = answer(&["AI-1"], &[(0, 10)]);
        let fk = four_keys(
            "2026-11-30T00:00:00Z",
            "2026-12-07T00:00:00Z",
            vec![change("o/a", 1, Some("AI-1"), None, None)],
            vec![],
        );
        let got = issues(&rows, &fk);
        assert_eq!(got.points.len(), 1);
        assert_eq!(got.points[0].lead_time_hours, None);
        assert_eq!(got.points[0].changes, 1);
    }

    #[test]
    fn 週は_repo_を足し_推し量りのデプロイは_repo_ごとの差で_負なら_0() {
        let fk = four_keys(
            "2026-11-23T00:00:00Z",
            "2026-12-07T00:00:00Z",
            vec![],
            vec![
                // 差 3。
                week("o/a", "2026-W48", "2026-11-23", [5, 1, 1, 2, 0]),
                // 差は負（記した方が多い）なので 0。足すと 0 を下回らない。
                week("o/b", "2026-W48", "2026-11-23", [1, 0, 0, 2, 0]),
                week("o/a", "2026-W49", "2026-11-30", [0, 0, 0, 0, 0]),
            ],
        );
        let got = weeks(&fk);
        assert_eq!(got.len(), 2);
        let w48 = &got[0];
        assert_eq!(
            (w48.week.as_str(), w48.monday.as_str()),
            ("2026-W48", "2026-11-23")
        );
        assert_eq!(w48.all.deployments, 6);
        assert_eq!(w48.all.inferred_deployments, 3);
        assert_eq!(w48.all.failed_deployments, 1);
        assert_eq!(w48.all.inferred_failed_deployments, 1);
        assert_eq!(w48.all.change_failure_rate, Some(1.0 / 6.0));
        // 記した物だけ。
        assert_eq!(w48.recorded.deployments, 4);
        assert_eq!(w48.recorded.inferred_deployments, 0);
        assert_eq!(w48.recorded.failed_deployments, 0);
        assert_eq!(w48.recorded.inferred_failed_deployments, 0);
        assert_eq!(w48.recorded.change_failure_rate, Some(0.0));
        // デプロイ 0 の週は、変更障害率が無い。
        let w49 = &got[1];
        assert_eq!(w49.week, "2026-W49");
        assert_eq!(w49.all.change_failure_rate, None);
        assert_eq!(w49.recorded.change_failure_rate, None);
    }

    #[test]
    fn 週のリードタイムは_その週にデプロイした変更の中央_境は月曜_0_時_utc() {
        let fk = four_keys(
            "2026-11-23T00:00:00Z",
            "2026-12-07T00:00:00Z",
            vec![
                // 日曜 23:59 の UTC は前の週（W48）。
                change("o/a", 1, None, Some(1.0), Some("2026-11-29T23:59:00Z")),
                change("o/a", 2, None, Some(3.0), Some("2026-11-29T23:59:59.999Z")),
                // 月曜 0:00 の UTC は次の週（W49）。
                change("o/a", 3, None, Some(10.0), Some("2026-11-30T00:00:00Z")),
                // 日本時間の月曜 8:30 は、UTC では日曜（W48）。
                change("o/a", 4, None, Some(2.0), Some("2026-11-30T08:30:00+09:00")),
                // デプロイしていない・リードタイムの無い変更は入れない。
                change("o/a", 5, None, Some(99.0), None),
                change("o/a", 6, None, None, Some("2026-11-30T01:00:00Z")),
                // 答えの週の外。
                change("o/a", 7, None, Some(50.0), Some("2026-12-08T00:00:00Z")),
            ],
            vec![
                week("o/a", "2026-W48", "2026-11-23", [1, 0, 0, 1, 0]),
                week("o/a", "2026-W49", "2026-11-30", [1, 0, 0, 1, 0]),
            ],
        );
        let got = weeks(&fk);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].all.lead_time_hours, Some(2.0));
        assert_eq!(got[1].all.lead_time_hours, Some(10.0));
        // 変更は記した物だけの読みを持たないので、記した物だけの時も同じ中央。
        assert_eq!(got[0].recorded.lead_time_hours, Some(2.0));
        assert_eq!(got[1].recorded.lead_time_hours, Some(10.0));
    }

    #[test]
    fn 窓の前に_merge_して初めの週にデプロイした変更は_週の中央に入り_課題の点には入らない() {
        // 中継は ListChanges の from を窓の 4 週前に広げるので、窓の前に merge した変更も答えに在る。
        let early = |number, key, lead, merged_at: &str, deployed_at: &str| Change {
            merged_at: merged_at.to_owned(),
            ..change("o/a", number, Some(key), Some(lead), Some(deployed_at))
        };
        // 初めの週（W48）の水曜 0 時から。
        let fk = four_keys(
            "2026-11-25T00:00:00Z",
            "2026-12-07T00:00:00Z",
            vec![
                // 窓の前（W46）に merge し、初めの週の窓の内にデプロイした変更。
                early(
                    1,
                    "AI-1",
                    200.0,
                    "2026-11-15T00:00:00Z",
                    "2026-11-26T00:00:00Z",
                ),
                // 窓の内に merge し、初めの週にデプロイした変更。
                early(
                    2,
                    "AI-2",
                    2.0,
                    "2026-11-25T01:00:00Z",
                    "2026-11-25T03:00:00Z",
                ),
                early(
                    3,
                    "AI-2",
                    4.0,
                    "2026-11-25T02:00:00Z",
                    "2026-11-25T06:00:00Z",
                ),
                // 窓の前に merge し、同じ週の窓の前（from より前）にデプロイした変更。週の数（GetMetrics）は from から
                // 数えるので、週の中央にも入れない。
                early(
                    4,
                    "AI-1",
                    500.0,
                    "2026-11-01T00:00:00Z",
                    "2026-11-24T23:00:00Z",
                ),
            ],
            vec![week("o/a", "2026-W48", "2026-11-23", [3, 0, 0, 3, 0])],
        );
        let got = weeks(&fk);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].all.lead_time_hours, Some(4.0));
        assert_eq!(got[0].recorded.lead_time_hours, Some(4.0));

        // 課題の点は、merge の時が答えの from〜to の内の変更だけ（AI-1 の変更は窓の前の merge だけなので、点も無い）。
        let rows = answer(&["AI-1", "AI-2"], &[(0, 10), (1, 20)]);
        let got = issues(&rows, &fk);
        assert_eq!(
            got.points
                .iter()
                .map(|p| p.key.as_str())
                .collect::<Vec<_>>(),
            ["AI-2"]
        );
        assert_eq!(got.points[0].changes, 2);
        assert_eq!(got.points[0].lead_time_hours, Some(3.0));
        // 窓の前の変更は、結べなかった数にも入れない（AI-1 の額は、変更の無い課題の額）。
        assert_eq!(
            got.unlinked,
            Unlinked {
                cost_without_key_micro_usd: 0,
                cost_without_changes_micro_usd: 10,
                changes_without_cost: 0,
                changes_without_key: 0,
            }
        );
    }

    #[test]
    fn 端の週は途中_期間が月曜_0_時から月曜_0_時なら途中は無い() {
        let rows = vec![
            week("o/a", "2026-W47", "2026-11-16", [1, 0, 0, 1, 0]),
            week("o/a", "2026-W48", "2026-11-23", [1, 0, 0, 1, 0]),
            week("o/a", "2026-W49", "2026-11-30", [1, 0, 0, 1, 0]),
        ];
        // 月曜 0 時（UTC）から次の月曜 0 時まで。
        let whole = weeks(&four_keys(
            "2026-11-16T00:00:00Z",
            "2026-12-07T00:00:00Z",
            vec![],
            rows.clone(),
        ));
        assert_eq!(
            whole.iter().map(|w| w.partial).collect::<Vec<_>>(),
            [false, false, false]
        );
        // 「今から 3 週」のように、週の途中から途中まで。
        let cut = weeks(&four_keys(
            "2026-11-18T05:00:00Z",
            "2026-12-04T07:00:00Z",
            vec![],
            rows.clone(),
        ));
        assert_eq!(
            cut.iter().map(|w| w.partial).collect::<Vec<_>>(),
            [true, false, true]
        );
        // 日本時間の月曜 0 時は、UTC では日曜 15 時（週の途中）。four-keys は from の週（W46）から並べる。
        let mut jst_rows = vec![week("o/a", "2026-W46", "2026-11-09", [0, 0, 0, 0, 0])];
        jst_rows.extend(rows);
        let jst = weeks(&four_keys(
            "2026-11-16T00:00:00+09:00",
            "2026-12-07T00:00:00+09:00",
            vec![],
            jst_rows,
        ));
        assert_eq!(
            jst.iter().map(|w| w.partial).collect::<Vec<_>>(),
            [true, false, false, true]
        );
    }
}
