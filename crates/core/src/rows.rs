//! `/api/rows` の答えの形と、castlist の `ListUsage` の行を、その形（列ごとの配列）に移す計算。
//!
//! 答えは、行ごとの object ではなく、列ごとの配列で持つ（行の数は、どの列も同じ）。model・役割・課題・手伝いの種類は、
//! 名の表（[`Answer::models`] など）への番号で持つ（同じ名を行ごとに繰り返さない）。
//! ラベルの引き方は callboard の使用量の画面と同じ: 役割は `tpm.role`、課題は `tpm.subject`、無ければ `tpm.key`。
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// 役割・課題のラベルが無い行の、名の表の字（callboard の画面の「（無し）」と同じ字）。
pub const NO_NAME: &str = "（無し）";

/// 本体の回（行に `agent` の欄が無い）の、手伝いの種類の表の字。
pub const MAIN: &str = "main";

/// 役割の名（ラベル `tpm.role`）。無ければ無い。
pub fn role(labels: &HashMap<String, String>) -> Option<&str> {
    // 空の実装（試験を先に書くための形）。
    let _ = labels;
    None
}

/// 課題の名（ラベル `tpm.subject`。無ければ `tpm.key`）。どちらも無ければ無い。
pub fn key(labels: &HashMap<String, String>) -> Option<&str> {
    // 空の実装（試験を先に書くための形）。
    let _ = labels;
    None
}

/// 行を、途中までで切った訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cut {
    /// 読む頁の上限に当たった。
    Pages,
    /// castlist を読む全体の期限が来た。
    Time,
}

/// `/api/rows` の答え。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// castlist が答えた時刻（最後に読んだ頁の `asOf`。RFC 3339）。castlist を 1 度も読まなかった答えでは無い。
    pub as_of: Option<String>,
    /// 聞かれた期間 `[from, to)`（RFC 3339）。
    pub from: String,
    pub to: String,
    /// 行が、期間の全部でない（途中までで切った）。訳は `truncated_by`。
    pub truncated: bool,
    pub truncated_by: Option<Cut>,
    /// 期間を分けた窓の数。
    pub windows: u32,
    /// castlist に聞いた回数（答えの返った頁の数）。
    pub castlist_calls: u32,
    /// 名の表（行に初めて出た順）。[`Columns`] の同じ名の列が、ここへの番号を持つ。
    pub models: Vec<String>,
    pub roles: Vec<String>,
    pub keys: Vec<String>,
    pub agents: Vec<String>,
    pub rows: Columns,
}

/// 行（列ごとの配列。行の数は、どの列も同じ）。並びは castlist が返した順（窓の順、窓の内は受けた順）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Columns {
    /// 区間の終わりの時刻（castlist の行の `toAt`。RFC 3339）。
    pub t: Vec<String>,
    /// 名の表（[`Answer::models`]・`roles`・`keys`・`agents`）への番号。
    pub model: Vec<u32>,
    pub role: Vec<u32>,
    pub key: Vec<u32>,
    pub agent: Vec<u32>,
    /// 額（100 万分の 1 ドル）。
    pub cost_micro_usd: Vec<i64>,
    pub input_tokens: Vec<i64>,
    pub output_tokens: Vec<i64>,
    pub cache_read_tokens: Vec<i64>,
    /// cache に書いたトークン（5 分の物と 1 時間の物の和）。
    pub cache_write_tokens: Vec<i64>,
    pub turns: Vec<i64>,
    /// 区間の内でいちばん長い文脈（トークン）。
    pub max_context: Vec<i64>,
}

impl Columns {
    /// 行の数。
    pub fn len(&self) -> usize {
        self.t.len()
    }

    pub fn is_empty(&self) -> bool {
        self.t.is_empty()
    }
}

/// castlist の行 1 つ（[`Builder::page`] に渡す。要る欄だけ）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<'a> {
    pub actor_id: &'a str,
    pub model: &'a str,
    /// 手伝い（subagent）の種類の名。本体の回なら無い。
    pub agent: Option<&'a str>,
    /// 区間の終わりの時刻（`toAt`。RFC 3339）。
    pub t: String,
    pub cost_micro_usd: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_5m_tokens: i64,
    pub cache_write_1h_tokens: i64,
    pub turns: i64,
    pub max_context: i64,
}

/// 頁に付いてきたアクター（役割と課題を、ラベルから引く）。
#[derive(Clone, Copy, Debug)]
pub struct Actor<'a> {
    pub id: &'a str,
    pub labels: &'a HashMap<String, String>,
}

/// 答えの、行と名の表のほかの欄（[`Builder::finish`] に渡す）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meta {
    pub as_of: Option<String>,
    pub from: String,
    pub to: String,
    /// 途中までで切ったなら、その訳。
    pub cut: Option<Cut>,
    pub windows: u32,
    pub castlist_calls: u32,
}

/// 行を足していく物。頁を受けるたびに、行を列に移す（元の行は持たない）。
#[derive(Debug, Default)]
pub struct Builder {
    rows: Columns,
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }

    /// ここまでに足した行の数。
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// castlist の 1 頁（行と、その頁の行に出てきたアクター）を足す。castlist は、頁ごとに、その頁のアクターを付けるので、
    /// アクターは頁をまたいで持たない。`actors` に無いアクターの行と、ラベルの無い行は、役割も課題も [`NO_NAME`]。
    pub fn page<'a>(&mut self, rows: impl IntoIterator<Item = Row<'a>>, actors: &[Actor<'a>]) {
        // 空の実装（試験を先に書くための形）。
        let _ = (rows.into_iter().count(), actors);
    }

    /// 答えにする。
    pub fn finish(self, meta: Meta) -> Answer {
        // 空の実装（試験を先に書くための形）。
        let _ = meta;
        Answer::default()
    }
}
