//! `/api/four-keys`（four-keys の変更と週の数の中継）の答えの形。server が書き、画面が読む。
//!
//! four-keys の `ListChanges`・`GetMetrics`（既定）・`GetMetrics`（`recordedOnly=true`）の 3 つの答えから、画面が使う欄だけを
//! 写した物。数を足す・束ねる計算はしない（課題で束ねる・週の合計は、画面の側の計算）。
use serde::{Deserialize, Serialize};

/// `/api/four-keys` の答え。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FourKeys {
    /// 聞いた期間の始め（含む。UTC の RFC 3339。ミリ秒より下は切った字）。
    pub from: String,
    /// 聞いた期間の終わり（含まない）。
    pub to: String,
    /// hexascope が four-keys を読み終えた時刻（RFC 3339）。four-keys の答えは、数がいつの取り込みまでの物かを持たないので、
    /// これは「読んだ時刻」で、数の新しさではない。
    pub as_of: String,
    /// 変更の数が上限を超え、後ろを切った。
    pub truncated: bool,
    /// merge した変更（`ListChanges` の順。merge した順）。中継は `ListChanges` の from を `from` の 4 週前に広げて読むので、
    /// `from` より前に merge した変更も在る（週のリードタイムには入れ、課題の点には入れない）。
    pub changes: Vec<Change>,
    /// repo ごと・ISO の週（UTC）ごとの数（`GetMetrics` の順）。
    pub weeks: Vec<Week>,
}

/// merge した変更 1 つ（four-keys の `ChangeLead` から写した欄）。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// `owner/name`。
    pub repo: String,
    /// PR の番号。
    pub number: i64,
    /// 課題の Key（`AI-55`・`t-x7k2`）。four-keys が読めなかった変更には無い。
    pub issue_key: Option<String>,
    /// リードタイム（時間）。まだ数えたデプロイに入っていない変更には無い。
    pub lead_time_hours: Option<f64>,
    /// merge した時刻（RFC 3339）。
    pub merged_at: String,
    /// デプロイした時刻（RFC 3339）。まだなら無い。
    pub deployed_at: Option<String>,
}

/// repo 1 つの、ISO の週 1 つの数（four-keys の `RepoNumbers` の週）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Week {
    /// `owner/name`。
    pub repo: String,
    /// ISO の週（`2026-W49`。UTC）。
    pub week: String,
    /// 週の初めの月曜（`2026-11-30`）。
    pub monday: String,
    /// 数えたデプロイ（推し量りを含む。既定の `GetMetrics`）。
    pub deployments: i32,
    /// 障害が結ばれたデプロイ（推し量りの障害を含む）。
    pub failed_deployments: i32,
    /// `failed_deployments` のうち、推し量りの障害だけが結ばれた物。
    pub inferred_failed_deployments: i32,
    /// 記した物だけで数えたデプロイ（`recordedOnly=true` の答えの、同じ repo・週の値。無ければ 0）。
    pub recorded_deployments: i32,
    /// 記した物だけで数えた、障害が結ばれたデプロイ（同じく。無ければ 0）。
    pub recorded_failed_deployments: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 答えの_json_は_camel_case_で_無い値は_null() {
        let answer = FourKeys {
            from: "2026-11-23T00:00:00Z".to_owned(),
            to: "2026-11-30T00:00:00Z".to_owned(),
            as_of: "2026-12-04T00:00:00Z".to_owned(),
            truncated: false,
            changes: vec![Change {
                repo: "uraitakahito/hexascope".to_owned(),
                number: 54,
                issue_key: None,
                lead_time_hours: None,
                merged_at: "2026-11-24T00:00:00Z".to_owned(),
                deployed_at: None,
            }],
            weeks: vec![Week {
                repo: "uraitakahito/hexascope".to_owned(),
                week: "2026-W48".to_owned(),
                monday: "2026-11-23".to_owned(),
                deployments: 3,
                failed_deployments: 1,
                inferred_failed_deployments: 1,
                recorded_deployments: 2,
                recorded_failed_deployments: 0,
            }],
        };
        let json = serde_json::to_value(&answer).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "from": "2026-11-23T00:00:00Z", "to": "2026-11-30T00:00:00Z", "asOf": "2026-12-04T00:00:00Z",
                "truncated": false,
                "changes": [{
                    "repo": "uraitakahito/hexascope", "number": 54, "issueKey": null, "leadTimeHours": null,
                    "mergedAt": "2026-11-24T00:00:00Z", "deployedAt": null,
                }],
                "weeks": [{
                    "repo": "uraitakahito/hexascope", "week": "2026-W48", "monday": "2026-11-23",
                    "deployments": 3, "failedDeployments": 1, "inferredFailedDeployments": 1,
                    "recordedDeployments": 2, "recordedFailedDeployments": 0,
                }],
            })
        );
        // 画面は同じ型で読み戻す。
        let back: FourKeys = serde_json::from_value(json).unwrap();
        assert_eq!(back, answer);
    }
}
