//! castlist の `ListUsage` の行から組んだ答え（server の `/api/frame` の翻訳の元）の形と、行をその形（列ごとの配列）に移す計算。
//!
//! 答えは、行ごとの object ではなく、列ごとの配列で持つ（行の数は、どの列も同じ）。セッション・model・役割・課題・
//! 圧縮の窓・agent type は、名の表（[`Answer::models`] など）への番号で持つ（同じ名を行ごとに繰り返さない）。
//! ラベルの引き方は callboard の使用量の画面と同じ: 役割は `tpm.role`、課題は `tpm.subject`、無ければ `tpm.key`。
//! 圧縮の窓は `tpm.compact-window`（値の字のまま。読み解かない）。
use std::collections::HashMap;

use serde::Deserialize;

/// 役割と課題を読むラベルの鍵。課題は `tpm.subject` を先に見て、無ければ `tpm.key`。
const ROLE: &str = "tpm.role";
const SUBJECT: &str = "tpm.subject";
const KEY: &str = "tpm.key";

/// 圧縮の窓を読むラベルの鍵（roster がセッションに付ける、文脈を圧縮する窓の設定）。
const COMPACT_WINDOW: &str = "tpm.compact-window";

/// 役割・課題・圧縮の窓のラベルが無い行の、名の表の字（callboard の画面の「（無し）」と同じ字）。
pub const NO_NAME: &str = "（無し）";

/// main の API リクエスト（行に `agent` の欄が無い）の、agent type の表の字。
pub const MAIN: &str = "main";

/// 役割の名（ラベル `tpm.role`）。無ければ無い。
pub fn role(labels: &HashMap<String, String>) -> Option<&str> {
    labels.get(ROLE).map(String::as_str)
}

/// 課題の名（ラベル `tpm.subject`。無ければ `tpm.key`）。どちらも無ければ無い。
pub fn key(labels: &HashMap<String, String>) -> Option<&str> {
    labels
        .get(SUBJECT)
        .or_else(|| labels.get(KEY))
        .map(String::as_str)
}

/// 圧縮の窓（ラベル `tpm.compact-window`）。無ければ無い。
pub fn compact_window(labels: &HashMap<String, String>) -> Option<&str> {
    labels.get(COMPACT_WINDOW).map(String::as_str)
}

/// 行を、途中までで切った訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cut {
    /// 読む頁の上限に当たった。
    Pages,
    /// castlist を読む全体の期限が来た。
    Time,
    /// 外のデータソースの頁を継いだ大きさの上限に当たった（castlist の翻訳は、この訳を書かない）。
    Size,
}

/// castlist の行から組んだ答え（server の `/api/frame` の翻訳の元。[`crate::usage_frame`]）。
///
/// JSON には書かない。JSON から読めるのは、試験が見本の答えを組むため（ここに無い鍵は読み捨てる）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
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
    /// 名の表（行に初めて出た順）。[`Columns`] の同じ名の列が、ここへの番号を持つ。
    /// `sessions` はセッションの名（castlist の `<接頭辞>.<番号>`）。番号はセッションの id ごとに振るので、
    /// 同じ名が 2 度出うる（出し手の違うセッション）。
    pub sessions: Vec<String>,
    /// セッションの id の表（[`Answer::sessions`] と同じ並び。castlist のセッションの id。`/api/frame` の列 `sessionId`）。
    /// JSON からは読まない（読んだ答えでは空）。
    #[serde(skip)]
    pub session_ids: Vec<String>,
    pub models: Vec<String>,
    pub roles: Vec<String>,
    pub keys: Vec<String>,
    /// 圧縮の窓の名の表（ラベル `tpm.compact-window` の字。無いセッションは [`NO_NAME`]）。JSON に無ければ空。
    #[serde(default)]
    pub compact_windows: Vec<String>,
    pub agents: Vec<String>,
    pub rows: Columns,
}

/// 行（列ごとの配列。行の数は、どの列も同じ）。並びは castlist が返した順（窓の順、窓の内は受けた順）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Columns {
    /// 区間の終わりの時刻（castlist の行の `toAt`。RFC 3339）。
    pub t: Vec<String>,
    /// 名の表（[`Answer::sessions`]・`models`・`roles`・`keys`・`agents`）への番号。
    pub session: Vec<u32>,
    pub model: Vec<u32>,
    pub role: Vec<u32>,
    pub key: Vec<u32>,
    /// 圧縮の窓の名の表（[`Answer::compact_windows`]）への番号。JSON に無ければ空（[`crate::bridge::usage_frame`] は、足りない所を
    /// 値の無い所として読む）。
    #[serde(default)]
    pub compact_window: Vec<u32>,
    pub agent: Vec<u32>,
    /// 額（100 万分の 1 ドル）。
    pub cost_micro_usd: Vec<i64>,
    pub input_tokens: Vec<i64>,
    pub output_tokens: Vec<i64>,
    pub cache_read_tokens: Vec<i64>,
    /// cache に書いたトークン（5 分の物と 1 時間の物の和）。
    pub cache_write_tokens: Vec<i64>,
    /// 額の内訳（100 万分の 1 ドル）: cache 読み・cache 書き・出力・入力。castlist の行の内訳の写し（[`Costs`]）。
    /// cache 書きは、5 分の物と 1 時間の物の和。
    pub cache_read_cost_micro_usd: Vec<i64>,
    pub cache_write_cost_micro_usd: Vec<i64>,
    pub output_cost_micro_usd: Vec<i64>,
    pub input_cost_micro_usd: Vec<i64>,
    /// 区間の API リクエストの数（castlist の行の `apiRequestCount`）。
    pub api_request_count: Vec<i64>,
    /// 区間で最大の total input tokens（castlist の行の `peakTotalInputTokens`）。
    pub peak_total_input_tokens: Vec<i64>,
    /// 区間の total input tokens の和（castlist の行の `totalInputTokens`。castlist 2.4.0 から。無い行は `None`）。
    /// JSON に無ければ空（[`crate::bridge::usage_frame`] は、足りない所を値の無い所として読む）。
    #[serde(default)]
    pub total_input_tokens: Vec<Option<i64>>,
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
    pub session_id: &'a str,
    pub model: &'a str,
    /// agent type の名。main の API リクエストなら無い。
    pub agent: Option<&'a str>,
    /// 区間の終わりの時刻（`toAt`。RFC 3339）。
    pub t: String,
    pub cost_micro_usd: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_5m_tokens: i64,
    pub cache_write_1h_tokens: i64,
    pub api_request_count: i64,
    pub peak_total_input_tokens: i64,
    /// 区間の total input tokens の和。castlist 2.4.0 より前の castlist の答えには無い。
    pub total_input_tokens: Option<i64>,
    /// 額の内訳。castlist 2.3.0 より前に送った行には無い（無い行は [`Builder::page`] が足さない）。
    pub costs: Option<Costs>,
}

/// castlist の行の額の内訳（100 万分の 1 ドル）。roster が API リクエストごとに値段の表で出して送った物で、5 つの和は行の額。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Costs {
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write_5m: i64,
    pub cache_write_1h: i64,
}

/// 頁に付いてきたセッション（役割・課題・圧縮の窓を、ラベルから引く）。
#[derive(Clone, Copy, Debug)]
pub struct Session<'a> {
    pub id: &'a str,
    /// 名（`<接頭辞>.<番号>`）。
    pub name: &'a str,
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
    /// castlist に聞いた回数（答えの返った頁の数）。答えには書かない（server が、読めたかの判定と記録に使う）。
    pub castlist_calls: u32,
}

/// 名の表（初めて出た順に番号を振る）。
#[derive(Debug, Default)]
struct Table {
    names: Vec<String>,
    index: HashMap<String, u32>,
}

impl Table {
    fn number(&mut self, name: &str) -> u32 {
        if let Some(n) = self.index.get(name) {
            return *n;
        }
        let n = u32::try_from(self.names.len()).unwrap_or(u32::MAX);
        self.names.push(name.to_owned());
        self.index.insert(name.to_owned(), n);
        n
    }
}

/// セッションの名の表。番号は、セッションの id ごとに振る（初めて出た順）。同じ名でも、id が違えば別の番号。
#[derive(Debug, Default)]
struct SessionNames {
    names: Vec<String>,
    /// 番号ごとの id（`names` と同じ並び）。
    ids: Vec<String>,
    index: HashMap<String, u32>,
}

impl SessionNames {
    /// id の番号。初めての id なら、`name` で表に足す。
    fn number(&mut self, id: &str, name: &str) -> u32 {
        if let Some(n) = self.index.get(id) {
            return *n;
        }
        let n = u32::try_from(self.names.len()).unwrap_or(u32::MAX);
        self.names.push(name.to_owned());
        self.ids.push(id.to_owned());
        self.index.insert(id.to_owned(), n);
        n
    }
}

/// 行を足していく物。頁を受けるたびに、行を列に移す（元の行は持たない）。
#[derive(Debug, Default)]
pub struct Builder {
    sessions: SessionNames,
    models: Table,
    roles: Table,
    keys: Table,
    compact_windows: Table,
    agents: Table,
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

    /// castlist の 1 頁（行と、その頁の行に出てきたセッション）を足す。castlist は、頁ごとに、その頁のセッションを付けるので、
    /// セッションは頁をまたいで持たない（セッションの番号だけは、id ごとに、頁をまたいで同じ）。`sessions` に無いセッションの行は、
    /// セッションの名も役割も課題も圧縮の窓も [`NO_NAME`]。ラベルの無い行は、役割も課題も圧縮の窓も [`NO_NAME`]。
    /// 額の内訳の無い行（castlist 2.3.0 より前に送った行）は足さない。
    pub fn page<'a>(&mut self, rows: impl IntoIterator<Item = Row<'a>>, sessions: &[Session<'a>]) {
        // この頁のセッション → （セッションの名, 役割, 課題, 圧縮の窓）。番号は、行が初めて指した時に振る（行の無いセッションの名を、
        // 表に入れない）。
        let names: HashMap<&str, (&str, &str, &str, &str)> = sessions
            .iter()
            .map(|session| {
                (
                    session.id,
                    (
                        session.name,
                        role(session.labels).unwrap_or(NO_NAME),
                        key(session.labels).unwrap_or(NO_NAME),
                        compact_window(session.labels).unwrap_or(NO_NAME),
                    ),
                )
            })
            .collect();
        for row in rows {
            let Some(costs) = row.costs else {
                continue;
            };
            let (name, role, key, window) = names
                .get(row.session_id)
                .copied()
                .unwrap_or((NO_NAME, NO_NAME, NO_NAME, NO_NAME));
            let number = self.sessions.number(row.session_id, name);
            let (role, key) = (self.roles.number(role), self.keys.number(key));
            let window = self.compact_windows.number(window);
            let columns = &mut self.rows;
            columns.t.push(row.t);
            columns.session.push(number);
            columns.model.push(self.models.number(row.model));
            columns.role.push(role);
            columns.key.push(key);
            columns.compact_window.push(window);
            columns
                .agent
                .push(self.agents.number(row.agent.unwrap_or(MAIN)));
            columns.cost_micro_usd.push(row.cost_micro_usd);
            columns.input_tokens.push(row.input_tokens);
            columns.output_tokens.push(row.output_tokens);
            columns.cache_read_tokens.push(row.cache_read_tokens);
            columns.cache_write_tokens.push(
                row.cache_write_5m_tokens
                    .saturating_add(row.cache_write_1h_tokens),
            );
            columns.cache_read_cost_micro_usd.push(costs.cache_read);
            columns
                .cache_write_cost_micro_usd
                .push(costs.cache_write_5m.saturating_add(costs.cache_write_1h));
            columns.output_cost_micro_usd.push(costs.output);
            columns.input_cost_micro_usd.push(costs.input);
            columns.api_request_count.push(row.api_request_count);
            columns
                .peak_total_input_tokens
                .push(row.peak_total_input_tokens);
            columns.total_input_tokens.push(row.total_input_tokens);
        }
    }

    /// 答えにする。
    pub fn finish(self, meta: Meta) -> Answer {
        Answer {
            as_of: meta.as_of,
            from: meta.from,
            to: meta.to,
            truncated: meta.cut.is_some(),
            truncated_by: meta.cut,
            sessions: self.sessions.names,
            session_ids: self.sessions.ids,
            models: self.models.names,
            roles: self.roles.names,
            keys: self.keys.names,
            compact_windows: self.compact_windows.names,
            agents: self.agents.names,
            rows: self.rows,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    fn row<'a>(session_id: &'a str, model: &'a str, agent: Option<&'a str>, t: &str) -> Row<'a> {
        Row {
            session_id,
            model,
            agent,
            t: t.to_owned(),
            cost_micro_usd: 1,
            input_tokens: 2,
            output_tokens: 3,
            cache_read_tokens: 4,
            cache_write_5m_tokens: 5,
            cache_write_1h_tokens: 6,
            api_request_count: 7,
            peak_total_input_tokens: 8,
            total_input_tokens: Some(17),
            costs: Some(Costs::default()),
        }
    }

    #[test]
    fn 役割は_tpm_role_無ければ無い() {
        assert_eq!(role(&labels(&[("tpm.role", "se")])), Some("se"));
        assert_eq!(role(&labels(&[("tpm.key", "t-1")])), None);
        // 鍵が同じ字で始まるだけの物は、役割ではない。
        assert_eq!(role(&labels(&[("tpm.roles", "x")])), None);
        assert_eq!(role(&labels(&[])), None);
    }

    #[test]
    fn 課題は_tpm_subject_が在ればそれ_無ければ_tpm_key_どちらも無ければ無い() {
        // tpm.subject が在る時: tpm.key が在っても、subject を取る。
        assert_eq!(
            key(&labels(&[("tpm.subject", "t-new"), ("tpm.key", "t-old")])),
            Some("t-new")
        );
        assert_eq!(key(&labels(&[("tpm.subject", "t-new")])), Some("t-new"));
        // tpm.subject が無い時: tpm.key。
        assert_eq!(key(&labels(&[("tpm.key", "t-old")])), Some("t-old"));
        assert_eq!(key(&labels(&[("tpm.role", "se")])), None);
    }

    #[test]
    fn 圧縮の窓は_tpm_compact_window_無ければ無い() {
        assert_eq!(
            compact_window(&labels(&[("tpm.compact-window", "200k")])),
            Some("200k")
        );
        assert_eq!(compact_window(&labels(&[("tpm.role", "se")])), None);
        assert_eq!(compact_window(&labels(&[])), None);
    }

    #[test]
    fn 行の無い答えは_空の列と空の表() {
        let answer = Builder::new().finish(Meta {
            from: "2026-11-29T00:00:00Z".to_owned(),
            to: "2026-11-29T00:00:00Z".to_owned(),
            ..Meta::default()
        });
        assert!(answer.rows.is_empty());
        assert_eq!(answer.rows.len(), 0);
        assert!(!answer.truncated);
        assert_eq!(
            answer,
            Answer {
                from: "2026-11-29T00:00:00Z".to_owned(),
                to: "2026-11-29T00:00:00Z".to_owned(),
                ..Answer::default()
            }
        );
    }

    #[test]
    fn 行を列に移す_名は表への番号_agent_の無い行は_main_cache_に書いた数は和() {
        let se = labels(&[
            ("tpm.role", "se"),
            ("tpm.subject", "t-1"),
            ("tpm.key", "x"),
            ("tpm.compact-window", "200k"),
        ]);
        let tpm = labels(&[("tpm.role", "tpm"), ("tpm.key", "t-2")]);
        let bare = labels(&[("project", "castlist")]);
        let sessions = [
            Session {
                id: "a",
                name: "se.1",
                labels: &se,
            },
            Session {
                id: "b",
                name: "tpm.1",
                labels: &tpm,
            },
            Session {
                id: "c",
                name: "x.1",
                labels: &bare,
            },
        ];
        let mut builder = Builder::new();
        assert!(builder.is_empty());
        builder.page(
            [
                row("a", "claude-opus-5-5", None, "2026-11-22T22:18:20.906Z"),
                row(
                    "b",
                    "claude-sonnet-5",
                    Some("Explore"),
                    "2026-11-22T22:20:00Z",
                ),
                row(
                    "a",
                    "claude-opus-5-5",
                    Some("Explore"),
                    "2026-11-22T22:30:00Z",
                ),
                row("c", "claude-opus-5-5", None, "2026-11-22T22:40:00Z"),
                // 頁のセッションに無い行。
                row("z", "claude-haiku-5", None, "2026-11-22T22:50:00Z"),
            ],
            &sessions,
        );
        assert_eq!(builder.len(), 5);
        let answer = builder.finish(Meta {
            as_of: Some("2026-11-23T00:00:00Z".to_owned()),
            from: "2026-11-22T00:00:00Z".to_owned(),
            to: "2026-11-23T00:00:00Z".to_owned(),
            cut: None,
            castlist_calls: 1,
        });
        assert_eq!(
            answer.models,
            ["claude-opus-5-5", "claude-sonnet-5", "claude-haiku-5"]
        );
        assert_eq!(answer.roles, ["se", "tpm", "（無し）"]);
        assert_eq!(answer.keys, ["t-1", "t-2", "（無し）"]);
        // 圧縮の窓のラベルが無いセッション・頁のセッションに無い行は「（無し）」（役割と同じ）。
        assert_eq!(answer.compact_windows, ["200k", "（無し）"]);
        assert_eq!(answer.agents, ["main", "Explore"]);
        // セッションの名。頁のセッションに無い行（z）は「（無し）」。
        assert_eq!(answer.sessions, ["se.1", "tpm.1", "x.1", "（無し）"]);
        let rows = &answer.rows;
        assert_eq!(rows.session, [0, 1, 0, 2, 3]);
        assert_eq!(
            rows.t,
            [
                "2026-11-22T22:18:20.906Z",
                "2026-11-22T22:20:00Z",
                "2026-11-22T22:30:00Z",
                "2026-11-22T22:40:00Z",
                "2026-11-22T22:50:00Z",
            ]
        );
        assert_eq!(rows.model, [0, 1, 0, 0, 2]);
        assert_eq!(rows.role, [0, 1, 0, 2, 2]);
        assert_eq!(rows.key, [0, 1, 0, 2, 2]);
        assert_eq!(rows.compact_window, [0, 1, 0, 1, 1]);
        assert_eq!(rows.agent, [0, 1, 1, 0, 0]);
        assert_eq!(rows.cost_micro_usd, [1; 5]);
        assert_eq!(rows.input_tokens, [2; 5]);
        assert_eq!(rows.output_tokens, [3; 5]);
        assert_eq!(rows.cache_read_tokens, [4; 5]);
        // 5 分の物（5）と 1 時間の物（6）の和。
        assert_eq!(rows.cache_write_tokens, [11; 5]);
        assert_eq!(rows.api_request_count, [7; 5]);
        assert_eq!(rows.peak_total_input_tokens, [8; 5]);
        assert_eq!(NO_NAME, "（無し）");
        assert_eq!(MAIN, "main");
    }

    #[test]
    fn 額の内訳は行の物を写し_cache_書きは_2_つの和_内訳の無い行は足さない() {
        let mut builder = Builder::new();
        let with = |model, costs| Row {
            costs,
            ..row("a", model, None, "2026-12-01T00:00:00Z")
        };
        let costs = Costs {
            input: 1,
            output: 20,
            cache_read: 300,
            cache_write_5m: 4_000,
            cache_write_1h: 50_000,
        };
        builder.page(
            [
                with("m1", Some(costs)),
                // 2.3.0 より前に送った行（内訳が無い）。名の表にも入らない。
                with("m-old", None),
                with("m1", None),
                with("m2", Some(Costs::default())),
            ],
            &[],
        );
        assert_eq!(builder.len(), 2);
        let answer = builder.finish(Meta::default());
        assert_eq!(answer.models, ["m1", "m2"]);
        let rows = &answer.rows;
        assert_eq!(rows.model, [0, 1]);
        assert_eq!(rows.cache_read_cost_micro_usd, [300, 0]);
        assert_eq!(rows.cache_write_cost_micro_usd, [54_000, 0]);
        assert_eq!(rows.output_cost_micro_usd, [20, 0]);
        assert_eq!(rows.input_cost_micro_usd, [1, 0]);
    }

    #[test]
    fn 名の表は_行に初めて出た順で_行の無いセッションの名は入らない() {
        let se = labels(&[("tpm.role", "se"), ("tpm.key", "t-1")]);
        let tpm = labels(&[("tpm.role", "tpm"), ("tpm.key", "t-2")]);
        let idle = labels(&[("tpm.role", "auditor"), ("tpm.key", "t-9")]);
        let mut builder = Builder::new();
        // セッションの並びは idle・tpm・se。行は se が先で、idle の行は無い。
        builder.page(
            [
                row("a", "m1", None, "2026-11-22T00:00:00Z"),
                row("b", "m1", None, "2026-11-22T01:00:00Z"),
            ],
            &[
                Session {
                    id: "c",
                    name: "session-c",
                    labels: &idle,
                },
                Session {
                    id: "b",
                    name: "session-b",
                    labels: &tpm,
                },
                Session {
                    id: "a",
                    name: "session-a",
                    labels: &se,
                },
            ],
        );
        let answer = builder.finish(Meta::default());
        assert_eq!(answer.roles, ["se", "tpm"]);
        assert_eq!(answer.keys, ["t-1", "t-2"]);
        assert_eq!(answer.rows.role, [0, 1]);
        assert_eq!(answer.rows.key, [0, 1]);
        // セッションの表も同じ（行の無いセッション c は入らない）。
        assert_eq!(answer.sessions, ["session-a", "session-b"]);
        assert_eq!(answer.rows.session, [0, 1]);
    }

    #[test]
    fn 頁をまたいでも_表の番号は続き_セッションは頁ごとの物で引く() {
        let se = labels(&[("tpm.role", "se"), ("tpm.key", "t-1")]);
        let tpm = labels(&[("tpm.role", "tpm"), ("tpm.key", "t-1")]);
        let mut builder = Builder::new();
        builder.page(
            [row("a", "m1", None, "2026-11-22T00:00:00Z")],
            &[Session {
                id: "a",
                name: "se.1",
                labels: &se,
            }],
        );
        // 2 頁目: 同じセッションがまた付く。新しいセッションも出る。
        builder.page(
            [
                row("b", "m2", None, "2026-11-22T01:00:00Z"),
                row("a", "m1", None, "2026-11-22T02:00:00Z"),
            ],
            &[
                Session {
                    id: "b",
                    name: "tpm.1",
                    labels: &tpm,
                },
                Session {
                    id: "a",
                    name: "se.1",
                    labels: &se,
                },
            ],
        );
        // 行の無い頁。
        builder.page([], &[]);
        let answer = builder.finish(Meta {
            cut: Some(Cut::Pages),
            castlist_calls: 3,
            ..Meta::default()
        });
        assert_eq!(answer.models, ["m1", "m2"]);
        // 2 頁目にまた付いたセッション（a）は、同じ番号。
        assert_eq!(answer.sessions, ["se.1", "tpm.1"]);
        assert_eq!(answer.rows.session, [0, 1, 0]);
        assert_eq!(answer.roles, ["se", "tpm"]);
        assert_eq!(answer.keys, ["t-1"]);
        assert_eq!(answer.rows.model, [0, 1, 0]);
        assert_eq!(answer.rows.role, [0, 1, 0]);
        assert_eq!(answer.rows.key, [0, 0, 0]);
        assert_eq!(answer.rows.len(), 3);
        assert!(answer.truncated);
        assert_eq!(answer.truncated_by, Some(Cut::Pages));
    }

    #[test]
    fn セッションの番号は_セッションの_id_ごと_同じ名でも_id_が違えば別の番号() {
        let none = labels(&[]);
        let mut builder = Builder::new();
        builder.page(
            [
                row("a", "m1", None, "2026-11-22T00:00:00Z"),
                row("b", "m1", None, "2026-11-22T00:10:00Z"),
                row("a", "m1", None, "2026-11-22T00:20:00Z"),
                // 頁のセッションに無い行は、id ごとに「（無し）」。
                row("y", "m1", None, "2026-11-22T00:30:00Z"),
                row("z", "m1", None, "2026-11-22T00:40:00Z"),
                row("y", "m1", None, "2026-11-22T00:50:00Z"),
            ],
            &[
                // 出し手の違うセッションは、同じ名を持ちうる。
                Session {
                    id: "a",
                    name: "se.1",
                    labels: &none,
                },
                Session {
                    id: "b",
                    name: "se.1",
                    labels: &none,
                },
            ],
        );
        let answer = builder.finish(Meta::default());
        assert_eq!(answer.sessions, ["se.1", "se.1", "（無し）", "（無し）"]);
        assert_eq!(answer.rows.session, [0, 1, 0, 2, 3, 2]);
        // セッションの id の表は、名の表と同じ並び（頁のセッションに無い行も、行の id）。
        assert_eq!(answer.session_ids, ["a", "b", "y", "z"]);
    }

    #[test]
    fn json_から読む_切った訳は_pages_か_time_か_size_の字_id_の表と知らない鍵は読み捨てる() {
        for (word, cut) in [
            ("pages", Cut::Pages),
            ("time", Cut::Time),
            ("size", Cut::Size),
        ] {
            let json = serde_json::json!({
                "asOf": "2026-11-23T00:00:00Z", "from": "2026-11-22T00:00:00Z", "to": "2026-11-23T00:00:00Z",
                "truncated": true, "truncatedBy": word,
                // 前の答えに在った鍵と、id の表は読まない。
                "windows": 1, "castlistCalls": 2, "withoutCosts": 3, "sessionIds": ["a"],
                "sessions": ["se.1"], "models": ["m"], "roles": ["se"], "keys": ["t-1"], "agents": ["main"],
                "rows": {
                    "t": ["2026-11-22T01:00:00Z"], "session": [0], "model": [0], "role": [0], "key": [0], "agent": [0],
                    "costMicroUsd": [1], "inputTokens": [2], "outputTokens": [3], "cacheReadTokens": [4],
                    "cacheWriteTokens": [5], "cacheReadCostMicroUsd": [6], "cacheWriteCostMicroUsd": [7],
                    "outputCostMicroUsd": [8], "inputCostMicroUsd": [9], "apiRequestCount": [10], "peakTotalInputTokens": [11],
                },
            });
            let answer: Answer = serde_json::from_value(json).unwrap();
            assert!(answer.truncated);
            assert_eq!(answer.truncated_by, Some(cut));
            assert!(answer.session_ids.is_empty());
            assert_eq!(answer.sessions, ["se.1"]);
            assert_eq!(answer.rows.len(), 1);
            assert_eq!(answer.rows.peak_total_input_tokens, [11]);
        }
    }
}
