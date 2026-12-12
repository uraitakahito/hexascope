//! 今の答え（[`Answer`]）を、受け渡しの frame（castlist の使用量の表 `usage`）にする翻訳と、castlist の出来事の答え
//! （[`Events`]）を、出来事の表 `events` の frame にする翻訳と、castlist の仕事の出来事の答え（[`Works`]）を、仕事の表 `work`
//! の frame にする翻訳。
//!
//! server の `/api/frame` が、castlist から組んだ答えを、これで frame にして返す（[`usage_frame`]・[`events_frame`]・
//! [`work_frame`]）。画面は、その frame を読む。試験の道具も、答えを、これで使用量の frame にする。列の記述と手がかりと、
//! castlist の表の一覧（[`TABLES`]）と、使用量の表とほかの表をセッションで結ぶ結び（`usage-events`・`usage-work`）は、ここ 1 つが
//! 持つ（使用量は `docs/src/protocol/example-usage.json` と同じ）。
use crate::frame::{
    Agg, Column, Decimals, Explain, Field, FieldType, Frame, Hints, JoinTable, Joined, Link,
    MAX_EXCEPT, MAX_LINKS, Require, Role, Slots, Source, Text, ViewName, timestamp,
};
use crate::rows::{Answer, Cut, NO_NAME};

/// castlist の列の id と、それを説明する用語集の項（`<用語集>.<項の name>`。用語集の道具 OpenMetadata の項の FQN）。
/// 1 リクエストあたりの total input tokens（比の列）も、指す量は同じ total input tokens なので同じ項に結ぶ（比の列は値を
/// 送らないが、`term` は持てる）。agent type の欄（`agent`。名の欄）も、用語集の項 agent type に結ぶ。セッションの欄（`session`。名の欄）は、
/// 使用量の表・出来事の表・仕事の表のどれにもあり、どれも用語集の項 セッション に結ぶ（列の id で引くので、どの表の frame にも当てられる）。表に無い列（金額・ほかの名の列など、まだ用語集に項の無い物）には `term` を書かない。castlist が自分で frame を返す日に、
/// この表ごと castlist へ移す（翻訳が castlist の列の名・説明を仮に持つのと同じ扱い）。
pub const CASTLIST_TERMS: [(&str, &str); 10] = [
    ("peakTotalInputTokens", "castlist.total-input-tokens"),
    ("totalInputTokens", "castlist.total-input-tokens"),
    ("totalInputTokensPerRequest", "castlist.total-input-tokens"),
    ("apiRequestCount", "castlist.api-request"),
    ("inputTokens", "castlist.input-tokens"),
    ("cacheReadTokens", "castlist.cache-read"),
    ("cacheWriteTokens", "castlist.cache-write"),
    ("outputTokens", "castlist.output-tokens"),
    ("agent", "castlist.agent-type"),
    ("session", "castlist.session"),
];

/// castlist の使用量・出来事・仕事の frame の列に、用語集の項の URL（`<glossary>/glossary/<項>`）を `term` として書く（[`CASTLIST_TERMS`]）。
/// `glossary` は server の設定 `HEXASCOPE_CASTLIST_GLOSSARY_URL`（確かめた `http(s)://<host>[:<port>]`）。画面と芯の一般の所は、
/// この表も設定も知らない（列の `term` を読むだけ）。
pub fn castlist_terms(frame: &mut Frame, glossary: &str) {
    for (column, item) in CASTLIST_TERMS {
        if let Some(i) = frame.index(column) {
            // 受ける形でない URL（設定の字を確かめているので、起きない見込み）は、芯の決まりどおり term を書かない。
            frame.fields[i].term = crate::frame::term(&format!("{glossary}/glossary/{item}"));
        }
    }
}

/// castlist の列の id ごとの、値からの link の並び（設定 `HEXASCOPE_CASTLIST_LINKS` を読んだ物）。
pub type CastlistLinks = Vec<(String, Vec<Link>)>;

/// 設定 `HEXASCOPE_CASTLIST_LINKS` の値（列の id → 受け渡しの `links` の項の配列、の JSON の object）を読み、確かめる。
///
/// この翻訳が frame を作る間は、castlist の列の link の型は、用語集の URL と同じく hexascope を起こす行の設定から、この翻訳が
/// 書く（castlist 5.1.0 からは castlist が自分でも frame を返し、その frame には castlist が自分の設定から書く。hexascope が
/// castlist を外のデータソースとして読む時は、この設定は効かない）。hexascope は行き先を知らない: 型も名も設定の値のまま。
/// 書き違いに起きる時に気づくため、受け渡しの芯が捨てる形（項の形が悪い・5 つ目から）は捨てずに誤りにし、列の id は使用量・出来事・仕事の
/// frame の列の id のどれかだけ、置き字の列は、その列を持つどの表でも名の欄（dimension）の字か整数の列だけを受ける。`except` は 15 まで（翻訳が名の無い印
/// [`NO_NAME`] を足すので、受け渡しの上限 16 に収める）。設定は人が 1 か所で書く物なので、受け渡しの芯より狭く読む: 項の知らない鍵・
/// 同じ列の id の 2 度書き・空の並びも誤り。並びは書いた順。
pub fn parse_castlist_links(text: &str) -> Result<CastlistLinks, String> {
    if !text.trim_start().starts_with('{') {
        return Err("列の id を鍵にした JSON の object で書く".to_owned());
    }
    let Entries(map) =
        serde_json::from_str(text).map_err(|e| format!("JSON として読めない（{e}）"))?;
    let mut seen = std::collections::HashSet::new();
    if let Some((column, _)) = map.iter().find(|(column, _)| !seen.insert(column.clone())) {
        return Err(format!("列 {column} を 2 度書いている（1 つにまとめる）"));
    }
    let tables = [fields(), event_fields(), work_fields()];
    let mut out = Vec::with_capacity(map.len());
    for (column, items) in map {
        let having: Vec<&Vec<Field>> = tables
            .iter()
            .filter(|table| table.iter().any(|f| f.name == column))
            .collect();
        if having.is_empty() {
            return Err(format!(
                "castlist の表に無い列 {column} を書いている（使用量・出来事・仕事の列の id で書く）"
            ));
        }
        let serde_json::Value::Array(items) = items else {
            return Err(format!("{column} の値を links の項の配列で書く"));
        };
        if items.is_empty() || items.len() > MAX_LINKS {
            return Err(format!("{column} の link は 1 つから {MAX_LINKS} つまで"));
        }
        let mut links = Vec::with_capacity(items.len());
        for (i, item) in items.iter().enumerate() {
            let n = i + 1;
            // 設定は人が 1 か所で書く物なので、受け渡しの芯が読み飛ばす知らない鍵（綴りの誤り）も誤りにする。
            if let Some(word) = unknown_key(item) {
                return Err(format!(
                    "{column} の {n} つ目の項に知らない鍵 {word} がある（項は url・label・except、label は ja・en）"
                ));
            }
            let link = crate::frame::link(item).ok_or_else(|| {
                format!(
                    "{column} の {n} つ目の項が links の形でない（url は小文字の http(s) の絶対 URL で、置き字 {{列の id}} は path・query・fragment にだけ置く。label は ja・en の字、except は字の配列）"
                )
            })?;
            if link.except.len() >= MAX_EXCEPT && !link.except.iter().any(|e| e == NO_NAME) {
                return Err(format!(
                    "{column} の {n} つ目の項の except は {} まで（翻訳が「{NO_NAME}」を足す）",
                    MAX_EXCEPT - 1
                ));
            }
            for name in link.slots() {
                let fits = having.iter().all(|table| {
                    table.iter().any(|f| {
                        f.name == name
                            && f.role == Role::Dimension
                            && matches!(f.kind, FieldType::String | FieldType::Integer)
                    })
                });
                if !fits {
                    return Err(format!(
                        "{column} の {n} つ目の項の置き字 {name} が、{column} を持つ表の名の項目の字か整数の列でない"
                    ));
                }
            }
            links.push(link);
        }
        out.push((column, links));
    }
    Ok(out)
}

/// 設定の値の頭の object を、鍵の重なりも見えるように、書いた順の (鍵, 値) の並びで読む（serde_json の object は、重なった鍵の
/// 後の方だけを残す）。
struct Entries(Vec<(String, serde_json::Value)>);

impl<'de> serde::Deserialize<'de> for Entries {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visit;
        impl<'de> serde::de::Visitor<'de> for Visit {
            type Value = Entries;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("列の id を鍵にした object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Entries, A::Error> {
                let mut out = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    out.push(entry);
                }
                Ok(Entries(out))
            }
        }
        deserializer.deserialize_map(Visit)
    }
}

/// 設定の link の項の、知らない鍵（項は `url`・`label`・`except`、`label` は `ja`・`en`）。無ければ無い。
fn unknown_key(item: &serde_json::Value) -> Option<String> {
    let item = item.as_object()?;
    if let Some(word) = item
        .keys()
        .find(|k| !matches!(k.as_str(), "url" | "label" | "except"))
    {
        return Some(word.clone());
    }
    let label = item.get("label")?.as_object()?;
    label
        .keys()
        .find(|k| !matches!(k.as_str(), "ja" | "en"))
        .map(|k| format!("label.{k}"))
}

/// castlist の frame の列に、設定の link（[`parse_castlist_links`]）を書く（列の id で引くので、どの表の frame にも当てられる）。
/// 置き字の値が名の無い印 [`NO_NAME`]（課題のラベルの無い行の「（無し）」など）なら link を出さないよう、各項の `except` に足す（設定に書いた
/// `except` の並びの後ろに。同じ字は 2 度足さない）。画面と芯の一般の所は、この設定を知らない（列の `links` を読むだけ）。
pub fn castlist_links(frame: &mut Frame, links: &[(String, Vec<Link>)]) {
    for (column, items) in links {
        if let Some(i) = frame.index(column) {
            frame.fields[i].links = items
                .iter()
                .cloned()
                .map(|mut link| {
                    if !link.except.iter().any(|e| e == NO_NAME) {
                        link.except.push(NO_NAME.to_owned());
                    }
                    link
                })
                .collect();
        }
    }
}

/// 時の枠の長さ（10 分。ミリ秒）。
const BUCKET_MS: i64 = 10 * 60 * 1000;

/// 今の答えを、castlist の使用量の frame（`docs/src/protocol/example-usage.json` と同じ列と手がかり）にする。
/// 解説の結び（`hints.explain`）は、`agent_docs`（server の設定 `HEXASCOPE_AGENT_DOCS_URL`）が在る時だけ、列 `agent` に結ぶ。
///
/// 値: 時刻は RFC 3339 の字をミリ秒に（読めない字は無い値）、名は名の表の字に（表に無い番号は無い値）、額は 100 万分の 1 ドルを
/// USD に、数は `f64` にする。セッションの id（`sessionId`）は、答えがセッションの id の表（[`Answer::session_ids`]。server が組んだ答え）を持てば
/// castlist のセッションの id、持たなければ（試験の道具が組んだ答え）セッションの名の表の番号を字にした物（番号はセッションの id ごとに
/// 振るので、同じ答えの中では id と 1 対 1）。1 リクエストあたりの金額（比の列）は値を持たない
/// （束ねた点の比は、リクエスト数が 0 なら無い。画面は、その点を下の端に置き「—」と書く）。列の長さが足りない行は捨てる
/// （どの列も、いちばん短い列の長さまで）。
pub fn usage_frame(answer: &Answer, agent_docs: Option<&str>) -> Frame {
    let fields = fields();
    let r = &answer.rows;
    let n = [
        r.t.len(),
        r.session.len(),
        r.model.len(),
        r.role.len(),
        r.key.len(),
        r.agent.len(),
        r.cost_micro_usd.len(),
        r.input_tokens.len(),
        r.output_tokens.len(),
        r.cache_read_tokens.len(),
        r.cache_write_tokens.len(),
        r.cache_read_cost_micro_usd.len(),
        r.cache_write_cost_micro_usd.len(),
        r.output_cost_micro_usd.len(),
        r.input_cost_micro_usd.len(),
        r.api_request_count.len(),
        r.peak_total_input_tokens.len(),
    ]
    .into_iter()
    .min()
    .unwrap_or(0);
    let names = |table: &[String], index: &[u32]| {
        Column::Text(
            index[..n]
                .iter()
                .map(|i| table.get(*i as usize).cloned())
                .collect(),
        )
    };
    let usd =
        |micro: &[i64]| Column::Number(micro[..n].iter().map(|m| Some(*m as f64 / 1e6)).collect());
    let count =
        |values: &[i64]| Column::Number(values[..n].iter().map(|v| Some(*v as f64)).collect());
    // `fields` と同じ並び。
    let columns = vec![
        Column::Time(r.t[..n].iter().map(|t| timestamp(t)).collect()),
        names(&answer.models, &r.model),
        names(&answer.roles, &r.role),
        names(&answer.keys, &r.key),
        // 圧縮の窓の列の無い答え（試験の道具が組んだ答え・この列の無い JSON）は、足りない所を値の無い所にする。
        Column::Text(
            (0..n)
                .map(|i| {
                    r.compact_window
                        .get(i)
                        .and_then(|w| answer.compact_windows.get(*w as usize).cloned())
                })
                .collect(),
        ),
        names(&answer.sessions, &r.session),
        if answer.session_ids.is_empty() {
            Column::Text(r.session[..n].iter().map(|i| Some(i.to_string())).collect())
        } else {
            names(&answer.session_ids, &r.session)
        },
        names(&answer.agents, &r.agent),
        usd(&r.cost_micro_usd),
        Column::Number(vec![None; n]),
        usd(&r.cache_read_cost_micro_usd),
        usd(&r.cache_write_cost_micro_usd),
        usd(&r.output_cost_micro_usd),
        usd(&r.input_cost_micro_usd),
        count(&r.input_tokens),
        count(&r.output_tokens),
        count(&r.cache_read_tokens),
        count(&r.cache_write_tokens),
        count(&r.api_request_count),
        count(&r.peak_total_input_tokens),
        // castlist 2.4.0 より前の答え（と、この列の無い JSON）は、足りない所を値の無い所にする。
        Column::Number(
            (0..n)
                .map(|i| {
                    r.total_input_tokens
                        .get(i)
                        .copied()
                        .flatten()
                        .map(|v| v as f64)
                })
                .collect(),
        ),
        Column::Number(vec![None; n]),
    ];
    let at = |name: &str| fields.iter().position(|field| field.name == name);
    let hints = Hints {
        scatter: Slots {
            x: at("time"),
            y: at("cost"),
            z: None,
            color: at("model"),
            size: at("outputTokens"),
        },
        space: Slots {
            x: at("model"),
            y: at("role"),
            z: at("outputTokens"),
            color: at("cost"),
            size: at("apiRequestCount"),
        },
        primary: at("cost"),
        explain: agent_docs.and_then(|docs| {
            Some(Explain {
                field: at("agent")?,
                docs: docs.to_owned(),
            })
        }),
        views: Some(vec![ViewName::Scatter, ViewName::Space]),
        joined: vec![usage_events(), usage_work()],
        // 表の一覧は、組み込みでは `/api/sources` の `tables`（[`TABLES`]）で渡す。
        tables: Vec::new(),
    };
    Frame {
        source: source(),
        table: Some(USAGE.to_owned()),
        from: answer.from.clone(),
        to: answer.to.clone(),
        as_of: answer.as_of.clone(),
        fields,
        columns,
        next: None,
        truncated: answer.truncated,
        truncated_by: answer.truncated_by.map(cut_name),
        hints,
    }
}

/// 切れた訳の字（frame の `truncatedBy`）。
fn cut_name(cut: Cut) -> String {
    match cut {
        Cut::Pages => "pages",
        Cut::Time => "time",
        Cut::Size => "size",
    }
    .to_owned()
}

/// castlist の frame のデータソース（使用量の表も出来事の表も同じ）。題は表でなく、データソースの全体を指す字にする
/// （切り替えの button に出る。どの表を読んでいても合う）。
fn source() -> Source {
    Source {
        name: "castlist".to_owned(),
        title: Text {
            ja: Some("AI の記録".to_owned()),
            en: Some("AI records".to_owned()),
        },
    }
}

/// 使用量の表と出来事の表を、セッションの id（`entity: "session"`）で結ぶ結び。使用量のセッションをみな残し（`{"left": 0}`）、出来事の数を
/// 付ける。どちらの表の frame の手がかりにも、同じ中身で書く（画面は、同じ `id`・同じ中身の結びを 1 つとして読む）。
///
/// セッションの名で結ばないのは、出し手の違うセッションが同じ名を持ちうるため（名で結ぶと、別のセッションを 1 つに束ねる）。
fn usage_events() -> Joined {
    by_session(
        "usage-events",
        "セッションごとの使用量と出来事の数",
        "Usage and event count by session",
        EVENTS,
    )
}

/// 使用量の表と仕事の表を、セッションの id で結ぶ結び（[`usage_events`] と同じ形）。使用量のセッションをみな残し、仕事の数と比
/// （差し戻しの率など）を付ける。どちらの表の frame の手がかりにも、同じ中身で書く。
fn usage_work() -> Joined {
    by_session(
        "usage-work",
        "セッションごとの使用量と仕事",
        "Usage and work by session",
        WORK,
    )
}

/// 使用量の表と表 `other` を、セッションの id で結び、使用量のセッションをみな残す結び。
fn by_session(id: &str, ja: &str, en: &str, other: &str) -> Joined {
    let table = |name: &str| JoinTable {
        source: "castlist".to_owned(),
        table: Some(name.to_owned()),
        within: None,
    };
    Joined {
        id: id.to_owned(),
        label: Text {
            ja: Some(ja.to_owned()),
            en: Some(en.to_owned()),
        },
        tables: vec![table(USAGE), table(other)],
        on: SESSION.to_owned(),
        require: Require::Left(0),
    }
}

/// castlist の表 1 つの名と見せる名（`/api/sources` の `tables` の項）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Table {
    pub name: &'static str,
    pub ja: &'static str,
    pub en: &'static str,
}

/// 使用量の表の名（castlist の既定の表）。
pub const USAGE: &str = "usage";

/// 出来事の表の名。
pub const EVENTS: &str = "events";

/// 仕事の表の名（castlist 3.1.0 の `ListWork`）。
pub const WORK: &str = "work";

/// セッションの鍵の `entity` の名（使用量の表・出来事の表・仕事の表の、セッションの id の列）。
const SESSION: &str = "session";

/// castlist の表の一覧（初めが既定の表）。
pub const TABLES: [Table; 3] = [
    Table {
        name: USAGE,
        ja: "使用量",
        en: "Usage",
    },
    Table {
        name: EVENTS,
        ja: "出来事",
        en: "Events",
    },
    Table {
        name: WORK,
        ja: "仕事",
        en: "Work",
    },
];

/// castlist の出来事（`ListEvents`）の 1 行のうち、表に要る欄。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Event {
    /// castlist が受けた時刻（RFC 3339）。
    pub t: String,
    /// セッションの id。
    pub session_id: String,
    /// セッションの名。
    pub session: String,
    /// 出来事の種類。
    pub kind: String,
}

/// castlist の出来事の行から組んだ答え（[`events_frame`] の元）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Events {
    pub as_of: Option<String>,
    pub from: String,
    pub to: String,
    /// 途中までで切ったなら、その訳。
    pub cut: Option<Cut>,
    /// castlist が返した順。
    pub rows: Vec<Event>,
}

/// 出来事の答えを、castlist の出来事の frame（表 `events`）にする。行は castlist が返した順のまま、1 行が出来事 1 つ。
///
/// 列: 時刻（`time`。castlist が受けた時刻。使用量と同じ 10 分の枠）・セッションの名（`session`。遅い行の名）・セッションの id（`sessionId`。鍵。
/// `entity: "session"` で使用量の表と結ぶ。使用量と同じく画面には出さない）・種類（`type`。鍵）・数（`events`。どの行も 1 で、
/// 束ねた点の値は出来事の数。主の量）。時刻は RFC 3339 の字をミリ秒に（読めない字は無い値）。
pub fn events_frame(events: &Events) -> Frame {
    let fields = event_fields();
    let rows = &events.rows;
    let text = |pick: fn(&Event) -> &String| {
        Column::Text(rows.iter().map(|row| Some(pick(row).clone())).collect())
    };
    // `event_fields` と同じ並び。
    let columns = vec![
        Column::Time(rows.iter().map(|row| timestamp(&row.t)).collect()),
        text(|row| &row.session),
        text(|row| &row.session_id),
        text(|row| &row.kind),
        Column::Number(vec![Some(1.0); rows.len()]),
    ];
    let at = |name: &str| fields.iter().position(|field| field.name == name);
    let hints = Hints {
        scatter: Slots {
            x: at("time"),
            y: at("session"),
            z: None,
            color: at("type"),
            size: at("events"),
        },
        space: Slots {
            x: at("type"),
            y: at("session"),
            z: at("events"),
            color: at("type"),
            size: at("events"),
        },
        primary: at("events"),
        explain: None,
        views: Some(vec![ViewName::Scatter, ViewName::Space]),
        joined: vec![usage_events()],
        // 表の一覧は、組み込みでは `/api/sources` の `tables`（[`TABLES`]）で渡す。
        tables: Vec::new(),
    };
    Frame {
        source: source(),
        table: Some(EVENTS.to_owned()),
        from: events.from.clone(),
        to: events.to.clone(),
        as_of: events.as_of.clone(),
        fields,
        columns,
        next: None,
        truncated: events.cut.is_some(),
        truncated_by: events.cut.map(cut_name),
        hints,
    }
}

/// 出来事の表の列。名と説明を書く列（`type`・`events`）は、画面の訳の file に名の無い列。
fn event_fields() -> Vec<Field> {
    let text = |ja: &str, en: &str| Text {
        ja: Some(ja.to_owned()),
        en: Some(en.to_owned()),
    };
    let base = |name: &str, kind: FieldType, role: Role| Field {
        name: name.to_owned(),
        kind,
        role,
        label: Text::default(),
        description: Text::default(),
        term: None,
        links: Vec::new(),
        unit: None,
        currency: None,
        log: false,
        floor: 1.0,
        decimals: None,
        bucket_ms: None,
        key: false,
        entity: None,
        hidden: false,
        agg: if role == Role::Measure {
            Agg::Sum
        } else {
            Agg::Latest
        },
    };
    vec![
        Field {
            bucket_ms: Some(BUCKET_MS),
            ..base("time", FieldType::Datetime, Role::Time)
        },
        base("session", FieldType::String, Role::Dimension),
        Field {
            key: true,
            entity: Some(SESSION.to_owned()),
            hidden: true,
            ..base("sessionId", FieldType::String, Role::Dimension)
        },
        Field {
            key: true,
            label: text("出来事の種類", "Event type"),
            description: text(
                "castlist が受けたセッションの出来事の種類（entered・compacted・cleared・exited・closed など）",
                "Kind of session event castlist received (entered, compacted, cleared, exited, closed, ...)",
            ),
            ..base("type", FieldType::String, Role::Dimension)
        },
        Field {
            unit: Some("{event}".to_owned()),
            label: text("出来事の数", "Events"),
            ..base("events", FieldType::Integer, Role::Measure)
        },
    ]
}

/// 圧縮の窓の列（`compactWindow`。セッションのラベル `tpm.compact-window` の字。使用量の表と仕事の表で同じ記述）。ラベルの無い
/// セッションは [`NO_NAME`]（役割・課題と同じ）。束ねの鍵にはしない（セッションの値で、点ごとに 1 つ）。
fn compact_window() -> Field {
    Field {
        name: "compactWindow".to_owned(),
        kind: FieldType::String,
        role: Role::Dimension,
        label: Text {
            ja: Some("圧縮の窓".to_owned()),
            en: Some("Compact window".to_owned()),
        },
        description: Text {
            ja: Some(
                "セッションのラベル tpm.compact-window の字（文脈を圧縮する窓の設定）。ラベルの無いセッションは（無し）".to_owned(),
            ),
            en: Some(
                "The session's label tpm.compact-window (the window setting for context compaction). （無し） when the session has no such label".to_owned(),
            ),
        },
        term: None,
        links: Vec::new(),
        unit: None,
        currency: None,
        log: false,
        floor: 1.0,
        decimals: None,
        bucket_ms: None,
        key: false,
        entity: None,
        hidden: false,
        agg: Agg::Latest,
    }
}

/// castlist の仕事の出来事（`ListWork`）の 1 行のうち、表に要る欄。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// 出来事の起きた時刻（`occurredAt`。RFC 3339）。
    pub t: String,
    /// セッションの id。
    pub session_id: String,
    /// セッションの名（頁のセッションに無ければ [`NO_NAME`]）。
    pub session: String,
    /// セッションのラベル `tpm.compact-window` の字。無ければ無い（frame では [`NO_NAME`]）。
    pub compact_window: Option<String>,
    /// 課題の Key。
    pub key: String,
    /// 種類（`review`・`done`・`merged`・`incident`）。
    pub kind: String,
    /// レビューの答え（`review` の行だけ。`approve`・`concerns`・`reject`・`not-assessed`）。
    pub verdict: Option<String>,
    /// 何回目のレビューか（`review` の行で、送られた時だけ）。
    pub round: Option<i32>,
    /// 出来事の先の種類（`page`・`pr`。送られた時だけ）。
    pub target_kind: Option<String>,
}

/// castlist の仕事の出来事の行から組んだ答え（[`work_frame`] の元）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Works {
    pub as_of: Option<String>,
    pub from: String,
    pub to: String,
    /// 途中までで切ったなら、その訳。
    pub cut: Option<Cut>,
    /// castlist が返した順（窓の順、窓の内は受けた順）。
    pub rows: Vec<Work>,
}

/// 仕事の答えを、castlist の仕事の frame（表 `work`）にする。行は castlist が返した順のまま、1 行が仕事の出来事 1 つ。
///
/// 列: 時刻（`time`。起きた時刻。出来事の表と同じ 10 分の枠）・セッションの名（`session`）・セッションの id（`sessionId`。鍵。
/// `entity: "session"` で使用量の表と結ぶ。画面には出さない）・圧縮の窓（`compactWindow`）・課題（`key`）・種類（`kind`。鍵）・
/// レビューの答え（`verdict`）・先の種類（`targetKind`）と、数の列（どれも足す）: 仕事（`work`。どの行も 1。主の量）・
/// レビュー（`reviews`）・差し戻し（`rejects`）・懸念（`concerns`）・終えた（`dones`）・merge（`merges`）・件（`incidents`）は、
/// 行が当たれば 1・ほかは 0、回の和（`rounds`）はレビューの行の `round`（無ければ 0）・ほかは 0。比の列（値を持たない）は、
/// 差し戻しの率（`rejectRate` ＝ 差し戻し ÷ レビュー）と、レビュー 1 つあたりの回（`roundsPerReview` ＝ 回の和 ÷ レビュー）。
/// 数を足すのは翻訳の書き換えで、hexascope は値を持たない（castlist の行を、聞かれるたびに読み直す）。
pub fn work_frame(works: &Works) -> Frame {
    let fields = work_fields();
    let rows = &works.rows;
    let n = rows.len();
    let text = |pick: fn(&Work) -> Option<String>| Column::Text(rows.iter().map(pick).collect());
    let count =
        |hit: fn(&Work) -> f64| Column::Number(rows.iter().map(|row| Some(hit(row))).collect());
    fn one(yes: bool) -> f64 {
        if yes { 1.0 } else { 0.0 }
    }
    // `work_fields` と同じ並び。
    let columns = vec![
        Column::Time(rows.iter().map(|row| timestamp(&row.t)).collect()),
        text(|row| Some(row.session.clone())),
        text(|row| Some(row.session_id.clone())),
        text(|row| {
            Some(
                row.compact_window
                    .clone()
                    .unwrap_or_else(|| NO_NAME.to_owned()),
            )
        }),
        text(|row| Some(row.key.clone())),
        text(|row| Some(row.kind.clone())),
        text(|row| row.verdict.clone()),
        text(|row| row.target_kind.clone()),
        Column::Number(vec![Some(1.0); n]),
        count(|row| one(row.kind == REVIEW)),
        count(|row| one(row.verdict.as_deref() == Some("reject"))),
        count(|row| one(row.verdict.as_deref() == Some("concerns"))),
        count(|row| one(row.kind == "done")),
        count(|row| one(row.kind == "merged")),
        count(|row| one(row.kind == "incident")),
        count(|row| {
            if row.kind == REVIEW {
                f64::from(row.round.unwrap_or(0))
            } else {
                0.0
            }
        }),
        Column::Number(vec![None; n]),
        Column::Number(vec![None; n]),
    ];
    let at = |name: &str| fields.iter().position(|field| field.name == name);
    let hints = Hints {
        scatter: Slots {
            x: at("time"),
            y: at("session"),
            z: None,
            color: at("kind"),
            size: at("work"),
        },
        space: Slots {
            x: at("kind"),
            y: at("session"),
            z: at("work"),
            color: at("verdict"),
            size: at("work"),
        },
        primary: at("work"),
        explain: None,
        views: Some(vec![ViewName::Scatter, ViewName::Space]),
        joined: vec![usage_work()],
        // 表の一覧は、組み込みでは `/api/sources` の `tables`（[`TABLES`]）で渡す。
        tables: Vec::new(),
    };
    Frame {
        source: source(),
        table: Some(WORK.to_owned()),
        from: works.from.clone(),
        to: works.to.clone(),
        as_of: works.as_of.clone(),
        fields,
        columns,
        next: None,
        truncated: works.cut.is_some(),
        truncated_by: works.cut.map(cut_name),
        hints,
    }
}

/// 仕事の種類のうち、レビュー（`verdict`・`round` を持つ行）。
const REVIEW: &str = "review";

/// 仕事の表の列。どの列にも名を書く（`time`・`session`・`key` のほかは、画面の訳の file に名の無い列）。
fn work_fields() -> Vec<Field> {
    let text = |ja: &str, en: &str| Text {
        ja: Some(ja.to_owned()),
        en: Some(en.to_owned()),
    };
    let base = |name: &str, kind: FieldType, role: Role| Field {
        name: name.to_owned(),
        kind,
        role,
        label: Text::default(),
        description: Text::default(),
        term: None,
        links: Vec::new(),
        unit: None,
        currency: None,
        log: false,
        floor: 1.0,
        decimals: None,
        bucket_ms: None,
        key: false,
        entity: None,
        hidden: false,
        agg: if role == Role::Measure {
            Agg::Sum
        } else {
            Agg::Latest
        },
    };
    let dimension = |name: &str, ja: &str, en: &str| Field {
        label: text(ja, en),
        ..base(name, FieldType::String, Role::Dimension)
    };
    let count = |name: &str, unit: &str, (ja, en): (&str, &str), (dja, den): (&str, &str)| Field {
        unit: Some(unit.to_owned()),
        label: text(ja, en),
        description: text(dja, den),
        ..base(name, FieldType::Integer, Role::Measure)
    };
    let mut fields = vec![
        Field {
            bucket_ms: Some(BUCKET_MS),
            ..base("time", FieldType::Datetime, Role::Time)
        },
        base("session", FieldType::String, Role::Dimension),
        Field {
            key: true,
            entity: Some(SESSION.to_owned()),
            hidden: true,
            ..base("sessionId", FieldType::String, Role::Dimension)
        },
        compact_window(),
        base("key", FieldType::String, Role::Dimension),
        Field {
            key: true,
            description: text(
                "castlist が受けた仕事の出来事の種類（review・done・merged・incident）",
                "Kind of work event castlist received (review, done, merged, incident)",
            ),
            ..dimension("kind", "仕事の種類", "Work kind")
        },
        Field {
            description: text(
                "レビューの答え（approve・concerns・reject・not-assessed）。レビューでない行は値が無い",
                "Review verdict (approve, concerns, reject, not-assessed). Empty for rows that are not reviews",
            ),
            ..dimension("verdict", "レビューの答え", "Verdict")
        },
        Field {
            description: text(
                "レビューや merge の先の種類（page・pr）。送られた時だけ",
                "Kind of the reviewed or merged target (page, pr). Only when sent",
            ),
            ..dimension("targetKind", "先の種類", "Target kind")
        },
        count(
            "work",
            "{event}",
            ("仕事の数", "Work"),
            (
                "仕事の出来事の数（どの種類も 1 つ）",
                "Number of work events (any kind)",
            ),
        ),
        count(
            "reviews",
            "{review}",
            ("レビューの数", "Reviews"),
            ("種類が review の行の数", "Number of rows of kind review"),
        ),
        count(
            "rejects",
            "{review}",
            ("差し戻しの数", "Rejects"),
            (
                "答えが reject のレビューの数",
                "Number of reviews with verdict reject",
            ),
        ),
        count(
            "concerns",
            "{review}",
            ("懸念の数", "Concerns"),
            (
                "答えが concerns のレビューの数",
                "Number of reviews with verdict concerns",
            ),
        ),
        count(
            "dones",
            "{event}",
            ("終えた数", "Done"),
            ("種類が done の行の数", "Number of rows of kind done"),
        ),
        count(
            "merges",
            "{event}",
            ("merge の数", "Merges"),
            ("種類が merged の行の数", "Number of rows of kind merged"),
        ),
        count(
            "incidents",
            "{incident}",
            ("件の数", "Incidents"),
            (
                "種類が incident の行の数（台帳の件）",
                "Number of rows of kind incident (ledger incidents)",
            ),
        ),
        count(
            "rounds",
            "{round}",
            ("レビューの回の和", "Review rounds"),
            (
                "レビューの行の round（何回目のレビューか）の和。round の無いレビューは 0",
                "Sum of round (which review round) over review rows. 0 for reviews without round",
            ),
        ),
        Field {
            decimals: Some(Decimals::Fixed(2)),
            label: text("差し戻しの率", "Reject rate"),
            description: text(
                "差し戻しの数 ÷ レビューの数（レビューが 0 なら無い）",
                "Rejects ÷ reviews (empty when there are no reviews)",
            ),
            ..base("rejectRate", FieldType::Number, Role::Measure)
        },
        Field {
            unit: Some("{round}".to_owned()),
            decimals: Some(Decimals::Fixed(2)),
            label: text("レビュー 1 つあたりの回", "Rounds per review"),
            description: text(
                "レビューの回の和 ÷ レビューの数（レビューが 0 なら無い）",
                "Review rounds ÷ reviews (empty when there are no reviews)",
            ),
            ..base("roundsPerReview", FieldType::Number, Role::Measure)
        },
    ];
    // 比の列は、分子と分母の列を名で引く（比の列は値を持たない）。
    for (per, numerator) in [("rejectRate", "rejects"), ("roundsPerReview", "rounds")] {
        let at = |name: &str| fields.iter().position(|field| field.name == name);
        if let (Some(per), Some(numerator), Some(denominator)) =
            (at(per), at(numerator), at("reviews"))
        {
            fields[per].agg = Agg::Ratio {
                numerator,
                denominator,
            };
        }
    }
    fields
}

/// 使用量の表の列（`docs/src/protocol/example-usage.json` と同じ並び・同じ記述）。
///
/// セッションは、id の列 `sessionId`（鍵。画面には出さない。`entity: "session"` で出来事の表と結ぶ）で束ね、名の列 `session` は遅い行の名を
/// 見せる（出し手の違うセッションは同じ名を持ちうるので、名で束ねると、別のセッションが 1 つの点になる）。
fn fields() -> Vec<Field> {
    let base = |name: &str, kind: FieldType, role: Role| Field {
        name: name.to_owned(),
        kind,
        role,
        label: Text::default(),
        description: Text::default(),
        term: None,
        links: Vec::new(),
        unit: None,
        currency: None,
        log: false,
        floor: 1.0,
        decimals: None,
        bucket_ms: None,
        key: false,
        entity: None,
        hidden: false,
        agg: if role == Role::Measure {
            Agg::Sum
        } else {
            Agg::Latest
        },
    };
    let key = |name: &str| Field {
        key: true,
        ..base(name, FieldType::String, Role::Dimension)
    };
    let usd = |name: &str, floor: f64, min: u8, max: u8| Field {
        currency: Some("USD".to_owned()),
        log: true,
        floor,
        decimals: Some(Decimals::Range { min, max }),
        ..base(name, FieldType::Number, Role::Measure)
    };
    let count = |name: &str, unit: &str| Field {
        unit: Some(unit.to_owned()),
        log: true,
        ..base(name, FieldType::Integer, Role::Measure)
    };
    let mut fields = vec![
        Field {
            bucket_ms: Some(BUCKET_MS),
            ..base("time", FieldType::Datetime, Role::Time)
        },
        key("model"),
        base("role", FieldType::String, Role::Dimension),
        base("key", FieldType::String, Role::Dimension),
        compact_window(),
        base("session", FieldType::String, Role::Dimension),
        Field {
            entity: Some(SESSION.to_owned()),
            hidden: true,
            ..key("sessionId")
        },
        key("agent"),
        usd("cost", 0.001, 2, 4),
        usd("costPerResponse", 0.0001, 3, 4),
        usd("cacheReadCost", 1e-6, 2, 6),
        usd("cacheWriteCost", 1e-6, 2, 6),
        usd("outputCost", 1e-6, 2, 6),
        usd("inputCost", 1e-6, 2, 6),
        count("inputTokens", "{token}"),
        count("outputTokens", "{token}"),
        count("cacheReadTokens", "{token}"),
        count("cacheWriteTokens", "{token}"),
        count("apiRequestCount", "{request}"),
        Field {
            agg: Agg::Max,
            log: false,
            ..count("peakTotalInputTokens", "{token}")
        },
        count("totalInputTokens", "{token}"),
        Field {
            // 型は整数: 比の値（トークンの平均）は小数を持つが、字は整数に丸めて位取りする（最大の total input tokens と
            // 同じ形・細かさで見比べる）。値は送らない列なので、型は字の形だけに効く。
            log: false,
            ..count("totalInputTokensPerRequest", "{token}")
        },
    ];
    // 名だけでは読み違えやすい列の 1 行の説明（castlist の用語集の字に合わせる）。
    let describe = |fields: &mut [Field], name: &str, ja: &str, en: &str| {
        if let Some(field) = fields.iter_mut().find(|field| field.name == name) {
            field.description = Text {
                ja: Some(ja.to_owned()),
                en: Some(en.to_owned()),
            };
        }
    };
    describe(
        &mut fields,
        "costPerResponse",
        "金額 ÷ リクエスト数",
        "Cost ÷ requests",
    );
    describe(
        &mut fields,
        "apiRequestCount",
        "API リクエストの数（model に送った頼みの数。人のプロンプトの数ではない）",
        "Number of API requests sent to the model (not the number of prompts)",
    );
    describe(
        &mut fields,
        "peakTotalInputTokens",
        "点の中で最も大きい、1 つの API リクエストの total input tokens（入力 ＋ cache 読み ＋ cache 書き。そのリクエストで送った量）。足した値ではなく、金額に沿うとは限らない（金額はリクエスト数にも依る）",
        "The largest total input tokens of a single API request in the point (input + cache read + cache write: what that request sent). Not a sum, and not necessarily in line with the cost (the cost also depends on the number of requests)",
    );
    describe(
        &mut fields,
        "totalInputTokens",
        "点の中の API リクエストの total input tokens（入力 ＋ cache 読み ＋ cache 書き）の和。値は castlist が出す（castlist 2.4.0 から。前の castlist では空）",
        "Sum of total input tokens (input + cache read + cache write) over the API requests in the point. Computed by castlist (castlist 2.4.0 and later; empty before)",
    );
    describe(
        &mut fields,
        "totalInputTokensPerRequest",
        "total input tokens の和 ÷ リクエスト数（1 つの API リクエストで送った量の平均）",
        "Sum of total input tokens ÷ requests (the average a single API request sent)",
    );
    // 1 リクエストあたりの金額は、金額 ÷ リクエスト数。1 リクエストあたりの total input tokens は、total input tokens の
    // 和 ÷ リクエスト数（比の列は、分子と分母の列を名で引く。比の列は値を持たない）。
    for (per, numerator) in [
        ("costPerResponse", "cost"),
        ("totalInputTokensPerRequest", "totalInputTokens"),
    ] {
        let at = |name: &str| fields.iter().position(|field| field.name == name);
        if let (Some(per), Some(numerator), Some(denominator)) =
            (at(per), at(numerator), at("apiRequestCount"))
        {
            fields[per].agg = Agg::Ratio {
                numerator,
                denominator,
            };
        }
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Column, Explain};
    use crate::points::{Merged, MergedColumn, merge};
    use crate::rows::{Cut, NO_NAME};

    const EXAMPLE: &str = include_str!("../../../docs/src/protocol/example-usage.json");

    /// 課題の列に、行き先でない host の型を 1 つ書いた設定の値。
    const TASK_LINKS: &str = r#"{"key": [{"url": "https://tracker.example/tasks/{key}", "label": {"ja": "課題の記録", "en": "Task history"}}]}"#;

    #[test]
    fn link_の設定を読み_列の_id_ごとの並びにする() {
        let links = parse_castlist_links(TASK_LINKS).unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].0, "key");
        assert_eq!(links[0].1.len(), 1);
        assert_eq!(links[0].1[0].url, "https://tracker.example/tasks/{key}");
        assert_eq!(links[0].1[0].host, "tracker.example");
        assert_eq!(links[0].1[0].label.ja.as_deref(), Some("課題の記録"));
        // セッションの名の欄に、隠した id の列を置き字にした型も受ける（使用量・出来事・仕事のどの表にも sessionId が在る）。
        let links = parse_castlist_links(
            r#"{"session": [{"url": "https://tracker.example/people/{sessionId}"}], "key": [{"url": "https://tracker.example/tasks/{key}"}]}"#,
        )
        .unwrap();
        assert_eq!(
            links.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>(),
            ["session", "key"]
        );
        assert_eq!(parse_castlist_links("{}").unwrap(), Vec::new());
    }

    #[test]
    fn 形の違う_link_の設定は訳を返す() {
        let five: Vec<String> = (0..5)
            .map(|i| format!(r#"{{"url": "https://tracker.example/{i}/{{key}}"}}"#))
            .collect();
        let except16: Vec<String> = (0..16).map(|i| format!(r#""{i}""#)).collect();
        for (value, want) in [
            ("{", "JSON"),
            ("[]", "object"),
            (
                r#"{"key": {"url": "https://tracker.example/{key}"}}"#,
                "key",
            ),
            (
                r#"{"nothing": [{"url": "https://tracker.example/{nothing}"}]}"#,
                "nothing",
            ),
            (
                r#"{"key": [{"url": "https://tracker.example{key}/"}]}"#,
                "key の 1 つ目",
            ),
            (
                r#"{"key": [{"url": "https://tracker.example/{key}"}, {"url": 3}]}"#,
                "key の 2 つ目",
            ),
            (
                r#"{"key": [{"url": "https://tracker.example/{nothing}"}]}"#,
                "nothing",
            ),
            (
                r#"{"key": [{"url": "https://tracker.example/{cost}"}]}"#,
                "cost",
            ),
            (&format!(r#"{{"key": [{}]}}"#, five.join(",")), "4"),
            (r#"{"key": []}"#, "1 つから"),
            (
                r#"{"key": [{"url": "https://tracker.example/{key}"}], "key": [{"url": "https://tracker.example/b/{key}"}]}"#,
                "2 度",
            ),
            (
                r#"{"key": [{"url": "https://tracker.example/{key}", "exept": ["-"]}]}"#,
                "exept",
            ),
            (
                r#"{"key": [{"url": "https://tracker.example/{key}", "label": {"jp": "名"}}]}"#,
                "label.jp",
            ),
            (
                &format!(
                    r#"{{"key": [{{"url": "https://tracker.example/{{key}}", "except": [{}]}}]}}"#,
                    except16.join(",")
                ),
                "15",
            ),
        ] {
            let err = parse_castlist_links(value).unwrap_err();
            assert!(err.contains(want), "{value}: {err}");
        }
    }

    #[test]
    fn 設定の_link_を_その列を持つ_frame_に書き_名の無い印には出さない() {
        let links = parse_castlist_links(TASK_LINKS).unwrap();
        let mut frame = usage_frame(&answer(&[BASE]), None);
        castlist_links(&mut frame, &links);
        let key = &frame.fields[frame.index("key").unwrap()];
        assert_eq!(key.links.len(), 1);
        assert_eq!(key.links[0].url, "https://tracker.example/tasks/{key}");
        // 課題のラベルの無い行は「（無し）」の字なので、その値には link を出さない。
        assert_eq!(key.links[0].except, [NO_NAME]);
        assert_eq!(key.links[0].fill(|_| Some(NO_NAME.to_owned())), None);
        assert_eq!(
            key.links[0].fill(|_| Some("t-ytmq".to_owned())).as_deref(),
            Some("https://tracker.example/tasks/t-ytmq")
        );
        // ほかの列には書かない。
        for field in &frame.fields {
            assert_eq!(
                field.links.is_empty(),
                field.name != "key",
                "{}",
                field.name
            );
        }
        // JSON にも書く（読み戻しは server の試験が /api/frame の答えで見る）。
        let json = frame.to_json();
        let i = frame.index("key").unwrap();
        assert_eq!(
            json["fields"][i]["links"][0]["except"],
            serde_json::json!([NO_NAME])
        );
        // 設定に except が在れば、その並びに足す（上書きしない。同じ字は 2 度足さない）。
        let links = parse_castlist_links(
            r#"{"key": [{"url": "https://tracker.example/{key}", "except": ["-", "（無し）"]}]}"#,
        )
        .unwrap();
        let mut frame = usage_frame(&answer(&[BASE]), None);
        castlist_links(&mut frame, &links);
        assert_eq!(
            frame.fields[frame.index("key").unwrap()].links[0].except,
            ["-", NO_NAME]
        );
        // 列の無い frame（出来事の表に課題の列は無い）には何も書かない。
        let mut events = events_frame(&Events::default());
        castlist_links(&mut events, &parse_castlist_links(TASK_LINKS).unwrap());
        assert!(events.fields.iter().all(|f| f.links.is_empty()));
    }

    #[test]
    fn castlist_の列に用語集の項の_url_を書き_表に無い列には書かない() {
        let mut frame = usage_frame(&answer(&[BASE]), None);
        castlist_terms(&mut frame, "http://127.0.0.1:8808");
        let term = |name: &str| frame.fields[frame.index(name).unwrap()].term.clone();
        assert_eq!(
            term("apiRequestCount"),
            Some(crate::frame::Term {
                url: "http://127.0.0.1:8808/glossary/castlist.api-request".into(),
                host: "127.0.0.1:8808".into(),
            })
        );
        for (column, item) in CASTLIST_TERMS {
            assert_eq!(
                term(column).map(|t| t.url),
                Some(format!("http://127.0.0.1:8808/glossary/{item}")),
                "{column}"
            );
        }
        // agent type の欄は、用語集の項 castlist.agent-type に結ぶ（名の欄も term は持てる）。
        assert_eq!(
            term("agent").map(|t| t.url).as_deref(),
            Some("http://127.0.0.1:8808/glossary/castlist.agent-type")
        );
        // セッションの欄は、用語集の項 castlist.session に結ぶ。
        assert_eq!(
            term("session").map(|t| t.url).as_deref(),
            Some("http://127.0.0.1:8808/glossary/castlist.session")
        );
        for column in ["cost", "costPerResponse", "model", "time"] {
            assert_eq!(term(column), None, "{column}");
        }
    }

    #[test]
    fn 出来事の表にも同じ表を当て_セッションの欄だけに用語集の項の_url_を書く() {
        let mut frame = events_frame(&Events::default());
        castlist_terms(&mut frame, "http://127.0.0.1:8808");
        let term = |name: &str| frame.fields[frame.index(name).unwrap()].term.clone();
        assert_eq!(
            term("session").map(|t| t.url).as_deref(),
            Some("http://127.0.0.1:8808/glossary/castlist.session")
        );
        // 出来事の表のほかの列（時刻・セッションの id・種類・数）は、表に無いので書かない。
        for column in ["time", "sessionId", "type", "events"] {
            assert_eq!(term(column), None, "{column}");
        }
    }

    #[test]
    fn 用語集の_url_を書かなければ_term_は無い() {
        let frame = usage_frame(&answer(&[BASE]), None);
        assert!(frame.fields.iter().all(|f| f.term.is_none()));
    }

    /// 試験の行 1 つ（名は字で書く。表への番号は [`answer`] が振る）。`view.rs` の試験の行と同じ形。
    #[derive(Clone, Copy)]
    struct R {
        t: &'static str,
        session: &'static str,
        model: &'static str,
        role: &'static str,
        key: &'static str,
        agent: &'static str,
        cost: i64,
        input: i64,
        output: i64,
        cache_read: i64,
        cache_write: i64,
        /// 金額の内訳（cache 読み・cache 書き・出力・入力。µ$）。
        parts: [i64; 4],
        api_request_count: i64,
        context: i64,
    }

    const BASE: R = R {
        t: "2026-11-22T10:05:00Z",
        session: "se.1",
        model: "m1",
        role: "se",
        key: "t-1",
        agent: "main",
        cost: 0,
        input: 0,
        output: 0,
        cache_read: 0,
        cache_write: 0,
        parts: [0; 4],
        api_request_count: 1,
        context: 0,
    };

    fn number(table: &mut Vec<String>, name: &str) -> u32 {
        let at = table.iter().position(|n| n == name).unwrap_or_else(|| {
            table.push(name.to_owned());
            table.len() - 1
        });
        u32::try_from(at).unwrap()
    }

    /// 行から、答えを組む（名の表は、行に初めて出た順）。
    fn answer(rows: &[R]) -> Answer {
        let mut a = Answer::default();
        for r in rows {
            a.rows.t.push(r.t.to_owned());
            a.rows.session.push(number(&mut a.sessions, r.session));
            a.rows.model.push(number(&mut a.models, r.model));
            a.rows.role.push(number(&mut a.roles, r.role));
            a.rows.key.push(number(&mut a.keys, r.key));
            a.rows.agent.push(number(&mut a.agents, r.agent));
            a.rows.cost_micro_usd.push(r.cost);
            a.rows.input_tokens.push(r.input);
            a.rows.output_tokens.push(r.output);
            a.rows.cache_read_tokens.push(r.cache_read);
            a.rows.cache_write_tokens.push(r.cache_write);
            let [read, write, output, input] = r.parts;
            a.rows.cache_read_cost_micro_usd.push(read);
            a.rows.cache_write_cost_micro_usd.push(write);
            a.rows.output_cost_micro_usd.push(output);
            a.rows.input_cost_micro_usd.push(input);
            a.rows.api_request_count.push(r.api_request_count);
            a.rows.peak_total_input_tokens.push(r.context);
        }
        a
    }

    fn numbers<'a>(m: &'a Merged, name: &str) -> &'a [Option<f64>] {
        match m.column(name) {
            Some(MergedColumn::Number(v)) => v,
            other => panic!("{name} は数の列でない: {other:?}"),
        }
    }

    fn category<'a>(m: &'a Merged, name: &str) -> (&'a [String], &'a [u32]) {
        match m.column(name) {
            Some(MergedColumn::Category { names, index }) => (names, index),
            other => panic!("{name} は名の列でない: {other:?}"),
        }
    }

    #[test]
    fn 翻訳の列と手がかりは_docs_の例と同じ() {
        let example = Frame::parse(EXAMPLE).unwrap();
        let frame = usage_frame(&Answer::default(), None);
        assert_eq!(frame.fields, example.fields);
        assert_eq!(frame.source, example.source);
        assert_eq!(frame.table, example.table);
        // 解説の URL は server の設定から来るので、渡さなければ持たない。
        assert_eq!(
            example.hints.explain,
            Some(Explain {
                field: example.index("agent").unwrap(),
                docs: "https://uraitakahito.github.io/roster/agents.json".to_owned(),
            })
        );
        assert_eq!(
            frame.hints,
            Hints {
                explain: None,
                ..example.hints
            }
        );
        assert_eq!(frame.columns.len(), frame.fields.len());
        assert_eq!(frame.rows(), 0);
    }

    #[test]
    fn 翻訳の値は_時刻をミリ秒_名を字_額を_usd_にする() {
        let mut a = answer(&[
            R {
                t: "2026-12-04T10:03:00Z",
                model: "claude-opus-5-5",
                cost: 1_250_000,
                input: 1200,
                output: 4100,
                cache_read: 180_000,
                cache_write: 20_000,
                parts: [900_000, 200_000, 100_000, 50_000],
                api_request_count: 5,
                context: 182_000,
                ..BASE
            },
            R {
                t: "読めない",
                ..BASE
            },
        ]);
        a.from = "2026-12-04T00:00:00.000Z".to_owned();
        a.to = "2026-12-05T00:00:00.000Z".to_owned();
        a.as_of = Some("2026-12-04T20:00:00.123Z".to_owned());
        a.truncated = true;
        a.truncated_by = Some(Cut::Pages);
        let frame = usage_frame(&a, None);
        assert_eq!(frame.from, a.from);
        assert_eq!(frame.to, a.to);
        assert_eq!(frame.as_of, a.as_of);
        assert!(frame.truncated);
        assert_eq!(frame.truncated_by.as_deref(), Some("pages"));
        assert_eq!(frame.next, None);
        assert_eq!(frame.rows(), 2);
        let col = |name: &str| &frame.columns[frame.index(name).unwrap()];
        let t = time::OffsetDateTime::parse(
            "2026-12-04T10:03:00Z",
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap();
        let t = i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap();
        // 読めない時刻は無い値。
        assert_eq!(col("time"), &Column::Time(vec![Some(t), None]));
        assert_eq!(
            col("model"),
            &Column::Text(vec![
                Some("claude-opus-5-5".to_owned()),
                Some("m1".to_owned())
            ])
        );
        assert_eq!(
            col("session"),
            &Column::Text(vec![Some("se.1".to_owned()), Some("se.1".to_owned())])
        );
        // セッションの id は、答えのセッションの名の表の番号（答えはセッションの番号を id ごとに振る）を字にした物。
        assert_eq!(
            frame.index("sessionId").map(|i| &frame.columns[i]),
            Some(&Column::Text(vec![
                Some("0".to_owned()),
                Some("0".to_owned())
            ]))
        );
        assert_eq!(col("cost"), &Column::Number(vec![Some(1.25), Some(0.0)]));
        assert_eq!(
            col("cacheReadCost"),
            &Column::Number(vec![Some(0.9), Some(0.0)])
        );
        assert_eq!(
            col("cacheWriteCost"),
            &Column::Number(vec![Some(0.2), Some(0.0)])
        );
        assert_eq!(
            col("outputCost"),
            &Column::Number(vec![Some(0.1), Some(0.0)])
        );
        assert_eq!(
            col("inputCost"),
            &Column::Number(vec![Some(0.05), Some(0.0)])
        );
        assert_eq!(
            col("inputTokens"),
            &Column::Number(vec![Some(1200.0), Some(0.0)])
        );
        assert_eq!(
            col("cacheReadTokens"),
            &Column::Number(vec![Some(180_000.0), Some(0.0)])
        );
        assert_eq!(
            col("apiRequestCount"),
            &Column::Number(vec![Some(5.0), Some(1.0)])
        );
        assert_eq!(
            col("peakTotalInputTokens"),
            &Column::Number(vec![Some(182_000.0), Some(0.0)])
        );
        // 比の列は値を持たない。
        assert_eq!(col("costPerResponse"), &Column::Number(vec![None, None]));
    }

    #[test]
    fn 翻訳は_列の長さが足りない行を捨て_名の表に無い番号は名の無い値にする() {
        let mut a = answer(&[
            BASE,
            R {
                session: "se.2",
                ..BASE
            },
        ]);
        // 2 行目だけ、数の列が 1 つ足りない（今のまとめ方は、その行を捨てる）。
        a.rows.api_request_count.pop();
        assert_eq!(usage_frame(&a, None).rows(), 1);
        assert_eq!(merge(&usage_frame(&a, None)).len(), 1);
        // 名の表に無い番号は、名の無い行（束ねた点では「（無し）」）。
        let mut a = answer(&[BASE]);
        a.rows.role[0] = 9;
        let frame = usage_frame(&a, None);
        assert_eq!(
            frame.columns[frame.index("role").unwrap()],
            Column::Text(vec![None])
        );
        let m = merge(&frame);
        let (names, index) = category(&m, "role");
        assert_eq!(names[index[0] as usize], NO_NAME);
    }

    #[test]
    fn セッション_枠_モデル_agent_type_で束ねる() {
        // view.rs の試験と同じ行。
        let full = R {
            cost: 100,
            input: 1,
            output: 2,
            cache_read: 3,
            cache_write: 4,
            parts: [40, 30, 20, 10],
            api_request_count: 1,
            context: 500,
            ..BASE
        };
        let a = answer(&[
            R {
                t: "2026-11-22T10:00:00Z",
                ..full
            },
            R {
                t: "2026-11-22T10:09:59.999Z",
                role: "tpm",
                key: "t-2",
                cost: 20,
                context: 900,
                api_request_count: 2,
                ..full
            },
            R {
                t: "2026-11-22T10:10:00Z",
                ..full
            },
            R {
                t: "2026-11-22T10:05:00Z",
                session: "se.2",
                ..full
            },
            R {
                t: "2026-11-22T10:05:00Z",
                model: "m2",
                ..full
            },
            R {
                t: "2026-11-22T10:05:00Z",
                agent: "Explore",
                ..full
            },
            R {
                t: "2026-11-22T19:03:00+09:00",
                context: 700,
                ..full
            },
        ]);
        // セッション・枠・モデル・agent type で束ねた点の中身は、view.rs の同じ行の試験で見る。
        assert_eq!(merge(&usage_frame(&a, None)).len(), 5);
    }

    #[test]
    fn _1_つの枠にセッション_モデル_agent_type_がいくつも在れば別の点() {
        let mut rows = Vec::new();
        let times = [
            "2026-11-22T10:00:00Z",
            "2026-11-22T10:04:00Z",
            "2026-11-22T10:09:00Z",
            "2026-11-22T10:10:00Z",
        ];
        let mut n: i64 = 0;
        for (i, &t) in times.iter().enumerate() {
            for session in ["se.1", "tpm.1"] {
                for model in ["m1", "m2"] {
                    for agent in ["main", "Explore"] {
                        n += 1;
                        rows.push(R {
                            t,
                            session,
                            model,
                            agent,
                            role: ["se", "tpm", "pm"][(n % 3) as usize],
                            key: ["t-1", "t-2"][i % 2],
                            cost: 1_234_567 * n,
                            input: n,
                            output: 2 * n,
                            cache_read: 3 * n,
                            cache_write: 4 * n,
                            parts: [n, 2 * n, 3 * n, 4 * n],
                            api_request_count: n % 4,
                            context: (n * 7919) % 1000,
                        });
                    }
                }
            }
        }
        let a = answer(&rows);
        // 10:00〜10:10 の 8 つの鍵と、10:10〜10:20 の 8 つの鍵。
        assert_eq!(merge(&usage_frame(&a, None)).len(), 16);
    }

    #[test]
    fn 同じ時刻の行の役割と課題は先に来た行の物_リクエスト数が_0_の比は無い() {
        let a = answer(&[
            R {
                t: "2026-11-22T10:01:00Z",
                role: "se",
                key: "t-1",
                api_request_count: 0,
                cost: 300,
                ..BASE
            },
            R {
                t: "2026-11-22T10:05:00Z",
                role: "tpm",
                key: "t-2",
                api_request_count: 0,
                cost: 100,
                ..BASE
            },
            R {
                t: "2026-11-22T10:05:00Z",
                role: "pm",
                key: "t-3",
                api_request_count: 0,
                cost: 200,
                ..BASE
            },
            R {
                t: "2026-11-22T10:02:00Z",
                role: "sre",
                key: "t-4",
                api_request_count: 0,
                ..BASE
            },
            // 別の点: リクエスト数が 0 の 1 行。
            R {
                t: "2026-11-22T10:15:00Z",
                api_request_count: 0,
                cost: 50,
                ..BASE
            },
        ]);
        let m = merge(&usage_frame(&a, None));
        assert_eq!(m.len(), 2);
        let (roles, index) = category(&m, "role");
        assert_eq!(roles[index[0] as usize], "tpm");
        let (keys, index) = category(&m, "key");
        assert_eq!(keys[index[0] as usize], "t-2");
        assert_eq!(numbers(&m, "costPerResponse"), [None, None]);
    }

    #[test]
    fn total_input_tokens_の和は足し_1_リクエストあたりは束ねた和をリクエスト数で割り_無い行は値の無い所()
     {
        let mut a = answer(&[
            R {
                api_request_count: 1,
                ..BASE
            },
            R {
                t: "2026-11-22T10:06:00Z",
                api_request_count: 3,
                ..BASE
            },
            // 別の点: castlist 2.4.0 より前の形（和が無い）。
            R {
                t: "2026-11-22T10:15:00Z",
                api_request_count: 2,
                ..BASE
            },
        ]);
        a.rows.total_input_tokens = vec![Some(100), Some(300), None];
        let m = merge(&usage_frame(&a, None));
        assert_eq!(m.len(), 2);
        assert_eq!(numbers(&m, "totalInputTokens"), [Some(400.0), None]);
        // 束ねた後に割る: (100 ＋ 300) ÷ (1 ＋ 3) = 100（行ごとの比 100 と 100 の平均ではない形でも同じ値になる例）。
        assert_eq!(
            numbers(&m, "totalInputTokensPerRequest"),
            [Some(100.0), None]
        );
        // 和の列が無い答え（列が短い）も、足りない所を値の無い所として読む（行は捨てない）。
        a.rows.total_input_tokens.clear();
        let m = merge(&usage_frame(&a, None));
        assert_eq!(m.len(), 2);
        assert_eq!(numbers(&m, "totalInputTokens"), [None, None]);
    }

    #[test]
    fn 同じ名の別のセッションは別の点() {
        let mut a = answer(&[
            R { cost: 100, ..BASE },
            R {
                t: "2026-11-22T10:06:00Z",
                cost: 200,
                ..BASE
            },
            R {
                t: "2026-11-22T10:07:00Z",
                cost: 400,
                ..BASE
            },
        ]);
        // 出し手の違う 2 つのセッションが、同じ名 se.1 を持つ（答えは id ごとに番号を振る）。
        a.sessions.push("se.1".to_owned());
        a.rows.session[1] = 1;
        assert_eq!(a.sessions, ["se.1", "se.1"]);
        let m = merge(&usage_frame(&a, None));
        assert_eq!(m.len(), 2);
        assert_eq!(numbers(&m, "cost"), [Some(0.0005), Some(0.0002)]);
        // セッションの名の列は鍵でなく、遅い行の名を見せる。id の列は画面に出さない。
        let frame = usage_frame(&a, None);
        let session = &frame.fields[frame.index("session").unwrap()];
        assert!(!session.key && !session.hidden);
        let id = &frame.fields[frame.index("sessionId").unwrap()];
        assert!(id.key && id.hidden);
    }

    #[test]
    fn セッションの_id_の表があれば_セッションの_id_の列は_castlist_の_id_無ければ番号() {
        let mut a = answer(&[
            BASE,
            R {
                session: "tpm.1",
                ..BASE
            },
            BASE,
        ]);
        // id の表を持たない答え（試験の道具が組んだ物）: 番号の字。
        let frame = usage_frame(&a, None);
        let ids = |frame: &Frame| frame.columns[frame.index("sessionId").unwrap()].clone();
        assert_eq!(
            ids(&frame),
            Column::Text(vec![Some("0".into()), Some("1".into()), Some("0".into())])
        );
        // server が組んだ答えは、名の表と同じ並びの id の表を持つ: 本当の id。
        a.session_ids = vec!["019a-se".into(), "019a-tpm".into()];
        let frame = usage_frame(&a, None);
        assert_eq!(
            ids(&frame),
            Column::Text(vec![
                Some("019a-se".into()),
                Some("019a-tpm".into()),
                Some("019a-se".into())
            ])
        );
        assert_eq!(frame, usage_frame(&a, None));
        // 束ね方は、番号の時と同じ。
        assert_eq!(merge(&frame).len(), merge(&usage_frame(&a, None)).len());
    }

    #[test]
    fn 解説の_url_を渡せば_agent_の列に結び_渡さなければ結ばない() {
        let a = answer(&[BASE]);
        let docs = "https://uraitakahito.github.io/roster/agents.json";
        let frame = usage_frame(&a, Some(docs));
        assert_eq!(
            frame.hints.explain,
            Some(Explain {
                field: frame.index("agent").unwrap(),
                docs: docs.to_owned(),
            })
        );
        // ほかは、渡さない時と同じ。
        let bare = usage_frame(&a, None);
        assert_eq!(bare.hints.explain, None);
        assert_eq!(
            Frame {
                hints: Hints {
                    explain: None,
                    ..frame.hints.clone()
                },
                ..frame.clone()
            },
            bare
        );
        // 解説の結びまで含めて、docs の例と同じ手がかり。
        assert_eq!(frame.hints, Frame::parse(EXAMPLE).unwrap().hints);
    }

    #[test]
    fn 翻訳の_frame_を書いて読み戻すと同じ() {
        let mut a = answer(&[
            R {
                t: "2026-12-04T10:03:00.5Z",
                cost: 1_250_000,
                input: 1200,
                parts: [900_000, 200_000, 100_000, 50_000],
                api_request_count: 5,
                context: 182_000,
                ..BASE
            },
            R {
                t: "読めない",
                session: "se.2",
                agent: "Explore",
                cost: 7,
                ..BASE
            },
        ]);
        a.rows.role[1] = 9;
        a.session_ids = vec!["id-1".into(), "id-2".into()];
        a.from = "2026-12-04T00:00:00Z".to_owned();
        a.to = "2026-12-05T00:00:00Z".to_owned();
        a.as_of = Some("2026-12-04T20:00:00.123Z".to_owned());
        a.truncated = true;
        a.truncated_by = Some(Cut::Time);
        let frame = usage_frame(&a, Some("https://docs.example/agents.json"));
        let text = serde_json::to_string(&frame).unwrap();
        assert_eq!(Frame::parse(&text).unwrap(), frame, "{text}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&text).unwrap(),
            frame.to_json()
        );
        let json = frame.to_json();
        assert_eq!(json["truncatedBy"], "time");
        assert_eq!(json["next"], serde_json::Value::Null);
        // 時刻は UTC のミリ秒の字、読めない時刻と名の表に無い番号は null。
        assert_eq!(
            json["values"][0],
            serde_json::json!(["2026-12-04T10:03:00.500Z", null])
        );
        assert_eq!(json["values"][2], serde_json::json!(["se", null]));
        assert_eq!(json["values"][6], serde_json::json!(["id-1", "id-2"]));
        assert_eq!(json["values"][8], serde_json::json!([1.25, 0.000007]));
        assert_eq!(json["values"][14], serde_json::json!([1200, 0]));
        assert_eq!(json["values"][9], serde_json::json!([null, null]));
        // 圧縮の窓の列の無い答え（試験の道具が組んだ答え）は、値の無い所。
        assert_eq!(json["values"][4], serde_json::json!([null, null]));
    }

    #[test]
    fn 名の表は_答えの名の表と同じ並び() {
        let a = answer(&[
            R {
                model: "m-b",
                role: "tpm",
                agent: "Explore",
                ..BASE
            },
            R {
                t: "2026-11-22T10:06:00Z",
                model: "m-b",
                role: "se",
                key: "t-2",
                agent: "Explore",
                ..BASE
            },
            R {
                session: "pm.1",
                model: "m-a",
                ..BASE
            },
        ]);
        let m = merge(&usage_frame(&a, None));
        assert_eq!(category(&m, "session").0, a.sessions);
        assert_eq!(category(&m, "model").0, a.models);
        // 束ねて消えた行の役割（tpm）も、表には残る。
        assert_eq!(category(&m, "role").0, a.roles);
        assert_eq!(category(&m, "key").0, a.keys);
        assert_eq!(category(&m, "agent").0, a.agents);
    }

    /// 使用量の表と出来事の表を、セッションの id で結ぶ結び（どちらの frame にも、同じ中身で書く）。
    fn usage_events() -> crate::frame::Joined {
        by(
            "usage-events",
            "セッションごとの使用量と出来事の数",
            "Usage and event count by session",
            "events",
        )
    }

    fn usage_work() -> crate::frame::Joined {
        by(
            "usage-work",
            "セッションごとの使用量と仕事",
            "Usage and work by session",
            "work",
        )
    }

    /// 使用量の表と表 `other` を、セッションで結ぶ結び（試験の側で、字で書き直した物）。
    fn by(id: &str, ja: &str, en: &str, other: &str) -> crate::frame::Joined {
        use crate::frame::{JoinTable, Joined, Require};
        let table = |name: &str| JoinTable {
            source: "castlist".to_owned(),
            table: Some(name.to_owned()),
            within: None,
        };
        Joined {
            id: id.to_owned(),
            label: Text {
                ja: Some(ja.to_owned()),
                en: Some(en.to_owned()),
            },
            tables: vec![table("usage"), table(other)],
            on: "session".to_owned(),
            require: Require::Left(0),
        }
    }

    fn event(session_id: &str, session: &str, kind: &str, t: &str) -> Event {
        Event {
            t: t.to_owned(),
            session_id: session_id.to_owned(),
            session: session.to_owned(),
            kind: kind.to_owned(),
        }
    }

    #[test]
    fn 使用量の翻訳は_セッションの_id_の列に_entity_session_を書き_出来事と結ぶ結びを書く() {
        let frame = usage_frame(
            &Answer {
                from: "2026-12-04T00:00:00.000Z".to_owned(),
                to: "2026-12-05T00:00:00.000Z".to_owned(),
                ..Answer::default()
            },
            None,
        );
        let at = |name: &str| &frame.fields[frame.index(name).unwrap()];
        assert_eq!(at("sessionId").entity.as_deref(), Some("session"));
        assert!(at("sessionId").hidden && at("sessionId").key);
        // セッションの名には書かない（出し手の違うセッションは、同じ名を持ちうる）。
        assert_eq!(at("session").entity, None);
        assert_eq!(frame.hints.joined, [usage_events(), usage_work()]);
        // 書いた JSON を読み直しても、結びは残る（自分の表 usage を含む結び）。
        let again = Frame::parse(&serde_json::to_string(&frame).unwrap()).unwrap();
        assert_eq!(again.hints.joined, [usage_events(), usage_work()]);
        assert_eq!(again.fields, frame.fields);
    }

    #[test]
    fn 出来事の翻訳の列と手がかり() {
        let frame = events_frame(&Events {
            from: "2026-12-04T00:00:00.000Z".to_owned(),
            to: "2026-12-05T00:00:00.000Z".to_owned(),
            ..Events::default()
        });
        assert_eq!(frame.source, usage_frame(&Answer::default(), None).source);
        assert_eq!(frame.table.as_deref(), Some("events"));
        assert_eq!(frame.from, "2026-12-04T00:00:00.000Z");
        assert_eq!(frame.to, "2026-12-05T00:00:00.000Z");
        assert_eq!(frame.next, None);
        assert_eq!(frame.rows(), 0);
        assert_eq!(frame.columns.len(), frame.fields.len());
        let names: Vec<&str> = frame.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["time", "session", "sessionId", "type", "events"]);
        let at = |name: &str| &frame.fields[frame.index(name).unwrap()];
        // 時刻は使用量と同じ 10 分の枠で束ねる。
        assert_eq!(at("time").kind, FieldType::Datetime);
        assert_eq!(at("time").role, Role::Time);
        assert_eq!(at("time").bucket_ms, Some(BUCKET_MS));
        // セッションの名は遅い行の名、セッションの id は鍵（隠す。結びの entity session）。
        assert_eq!(at("session").agg, Agg::Latest);
        assert!(!at("session").key);
        assert_eq!(at("sessionId").entity.as_deref(), Some("session"));
        assert!(at("sessionId").hidden && at("sessionId").key);
        // 種類は鍵で、見せる名と説明を持つ（画面の訳の file に無い列なので、データソースが名を書く）。
        assert!(at("type").key && !at("type").hidden);
        assert_eq!(at("type").label.ja.as_deref(), Some("出来事の種類"));
        assert_eq!(at("type").label.en.as_deref(), Some("Event type"));
        assert!(at("type").description.ja.is_some());
        // 数は足す量で、主の量。
        assert_eq!(at("events").kind, FieldType::Integer);
        assert_eq!(at("events").role, Role::Measure);
        assert_eq!(at("events").agg, Agg::Sum);
        assert_eq!(at("events").unit.as_deref(), Some("{event}"));
        assert_eq!(at("events").label.ja.as_deref(), Some("出来事の数"));
        let index = |name: &str| frame.index(name);
        assert_eq!(frame.hints.primary, index("events"));
        assert_eq!(frame.hints.scatter.x, index("time"));
        assert_eq!(frame.hints.scatter.y, index("session"));
        assert_eq!(frame.hints.scatter.color, index("type"));
        assert_eq!(frame.hints.scatter.size, index("events"));
        assert_eq!(frame.hints.explain, None);
        assert_eq!(
            frame.hints.views,
            Some(vec![ViewName::Scatter, ViewName::Space])
        );
        // 使用量の frame と同じ結び（同じ id・同じ中身なので、画面は 1 つの結びとして読む）。
        assert_eq!(frame.hints.joined, [usage_events()]);
        assert_eq!(
            frame.hints.joined[..],
            usage_frame(&Answer::default(), None).hints.joined[..1]
        );
    }

    #[test]
    fn 出来事の翻訳の値は_時刻をミリ秒_名と種類を字_数を_1_にし_切れた訳を写す() {
        let mut events = Events {
            as_of: Some("2026-12-04T20:00:00.123Z".to_owned()),
            from: "2026-12-04T00:00:00.000Z".to_owned(),
            to: "2026-12-05T00:00:00.000Z".to_owned(),
            cut: Some(Cut::Pages),
            rows: vec![
                event("id-1", "se.1", "entered", "2026-12-04T10:03:00Z"),
                event("id-2", "se.1", "compacted", "2026-12-04T10:04:00.250Z"),
            ],
        };
        let frame = events_frame(&events);
        assert_eq!(frame.as_of, events.as_of);
        assert!(frame.truncated);
        assert_eq!(frame.truncated_by.as_deref(), Some("pages"));
        assert_eq!(frame.rows(), 2);
        let col = |name: &str| frame.columns[frame.index(name).unwrap()].clone();
        assert_eq!(
            col("time"),
            Column::Time(vec![
                timestamp("2026-12-04T10:03:00Z"),
                timestamp("2026-12-04T10:04:00.250Z"),
            ])
        );
        let texts = |v: [&str; 2]| Column::Text(v.map(|s| Some(s.to_owned())).to_vec());
        assert_eq!(col("sessionId"), texts(["id-1", "id-2"]));
        assert_eq!(col("session"), texts(["se.1", "se.1"]));
        assert_eq!(col("type"), texts(["entered", "compacted"]));
        assert_eq!(col("events"), Column::Number(vec![Some(1.0), Some(1.0)]));
        // 書いた JSON を読み直すと、同じ frame。
        let again = Frame::parse(&serde_json::to_string(&frame).unwrap()).unwrap();
        assert_eq!(again, frame);

        events.cut = Some(Cut::Time);
        assert_eq!(events_frame(&events).truncated_by.as_deref(), Some("time"));
        events.cut = None;
        let frame = events_frame(&events);
        assert!(!frame.truncated);
        assert_eq!(frame.truncated_by, None);
    }

    #[test]
    fn 使用量と出来事の_frame_は_セッションの_id_で結べ_使用量のセッションをみな残す() {
        // 使用量: セッション A（2 行）とセッション B。出来事: セッション A に 2 つ、使用量に無いセッション C に 1 つ。
        let mut a = answer(&[
            R {
                session: "se.1",
                cost: 1_000_000,
                ..BASE
            },
            R {
                session: "se.1",
                cost: 500_000,
                ..BASE
            },
            R {
                session: "tpm.1",
                cost: 250_000,
                ..BASE
            },
        ]);
        a.session_ids = vec!["id-a".to_owned(), "id-b".to_owned()];
        let usage = usage_frame(&a, None);
        let events = events_frame(&Events {
            rows: vec![
                event("id-a", "se.1", "entered", "2026-11-22T10:00:00Z"),
                event("id-a", "se.1", "exited", "2026-11-22T10:30:00Z"),
                event("id-c", "x.1", "entered", "2026-11-22T10:10:00Z"),
            ],
            ..Events::default()
        });
        let tables = ["usage".to_owned(), "events".to_owned()];
        let tables_of = |source: &str| (source == "castlist").then_some(Some(tables.as_slice()));
        let joined = &usage.hints.joined[0];
        assert!(joined.known(tables_of));
        let got = crate::join::join(joined, &[&usage, &events], tables_of).unwrap();
        let frame = &got.frame;
        let col = |name: &str| frame.columns[frame.index(name).unwrap()].clone();
        // 点は、使用量のセッションごとに 1 つ（セッション C は使用量に無いので点にならない）。
        assert_eq!(
            col("session"),
            Column::Text(vec![Some("id-a".to_owned()), Some("id-b".to_owned())])
        );
        assert_eq!(col("0.cost"), Column::Number(vec![Some(1.5), Some(0.25)]));
        // 出来事の数は、セッションごとに足す（出来事の無いセッション B は null）。
        assert_eq!(col("1.events"), Column::Number(vec![Some(2.0), None]));
        // 相手の無い鍵（セッション C）の出来事の数は、出来事の表の主の量で数える。
        assert_eq!(got.unmatched[1].partnerless, 1.0);
        assert_eq!(got.unmatched[0].partnerless, 0.0);
    }

    /// 仕事の 1 行（試験の行。種類と答えと回のほかは、既定の値）。
    fn work(session_id: &str, kind: &str, verdict: Option<&str>, round: Option<i32>) -> Work {
        Work {
            t: "2026-11-22T10:05:00Z".to_owned(),
            session_id: session_id.to_owned(),
            session: "se.1".to_owned(),
            compact_window: None,
            key: "t-ytmq".to_owned(),
            kind: kind.to_owned(),
            verdict: verdict.map(str::to_owned),
            round,
            target_kind: None,
        }
    }

    #[test]
    fn 仕事の翻訳の列と手がかり() {
        let frame = work_frame(&Works {
            from: "2026-12-04T00:00:00.000Z".to_owned(),
            to: "2026-12-05T00:00:00.000Z".to_owned(),
            ..Works::default()
        });
        assert_eq!(frame.source, usage_frame(&Answer::default(), None).source);
        assert_eq!(frame.table.as_deref(), Some("work"));
        assert_eq!(frame.rows(), 0);
        assert_eq!(frame.columns.len(), frame.fields.len());
        let names: Vec<&str> = frame.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "time",
                "session",
                "sessionId",
                "compactWindow",
                "key",
                "kind",
                "verdict",
                "targetKind",
                "work",
                "reviews",
                "rejects",
                "concerns",
                "dones",
                "merges",
                "incidents",
                "rounds",
                "rejectRate",
                "roundsPerReview",
            ]
        );
        let at = |name: &str| &frame.fields[frame.index(name).unwrap()];
        assert_eq!(at("time").role, Role::Time);
        assert_eq!(at("time").bucket_ms, Some(BUCKET_MS));
        assert_eq!(at("sessionId").entity.as_deref(), Some("session"));
        assert!(at("sessionId").hidden && at("sessionId").key);
        // 束ねの鍵は、セッションの id と種類だけ（時の枠と合わせて）。
        let keys: Vec<&str> = frame
            .fields
            .iter()
            .filter(|f| f.key)
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(keys, ["sessionId", "kind"]);
        for name in [
            "session",
            "compactWindow",
            "key",
            "kind",
            "verdict",
            "targetKind",
        ] {
            assert_eq!(at(name).role, Role::Dimension, "{name}");
            assert_eq!(at(name).kind, FieldType::String, "{name}");
        }
        // 数の列はみな足す整数。単位は数える物ごと。
        for (name, unit) in [
            ("work", "{event}"),
            ("reviews", "{review}"),
            ("rejects", "{review}"),
            ("concerns", "{review}"),
            ("dones", "{event}"),
            ("merges", "{event}"),
            ("incidents", "{incident}"),
            ("rounds", "{round}"),
        ] {
            assert_eq!(at(name).role, Role::Measure, "{name}");
            assert_eq!(at(name).kind, FieldType::Integer, "{name}");
            assert_eq!(at(name).agg, Agg::Sum, "{name}");
            assert_eq!(at(name).unit.as_deref(), Some(unit), "{name}");
        }
        // 比の列は、分子と分母の列を指す（値は持たない）。
        let index = |name: &str| frame.index(name).unwrap();
        assert_eq!(
            at("rejectRate").agg,
            Agg::Ratio {
                numerator: index("rejects"),
                denominator: index("reviews"),
            }
        );
        assert_eq!(
            at("roundsPerReview").agg,
            Agg::Ratio {
                numerator: index("rounds"),
                denominator: index("reviews"),
            }
        );
        // 画面の訳の file に名の無い列は、みな日本語と英語の名を持つ。
        for field in &frame.fields {
            if ["time", "session", "sessionId", "key"].contains(&field.name.as_str()) {
                continue;
            }
            assert!(
                field.label.ja.is_some() && field.label.en.is_some(),
                "{}",
                field.name
            );
        }
        assert_eq!(at("compactWindow").label.ja.as_deref(), Some("圧縮の窓"));
        assert_eq!(frame.hints.primary, frame.index("work"));
        assert_eq!(frame.hints.scatter.color, frame.index("kind"));
        // 使用量の frame の 2 つ目の結びと同じ中身。
        assert_eq!(frame.hints.joined, [usage_work()]);
        assert_eq!(
            frame.hints.joined[..],
            usage_frame(&Answer::default(), None).hints.joined[1..]
        );
        // 書いて読み戻しても同じ。
        let again = Frame::parse(&serde_json::to_string(&frame).unwrap()).unwrap();
        assert_eq!(again, frame);
    }

    #[test]
    fn 仕事の翻訳の値は_種類と答えで_1_か_0_回はレビューの行だけ_ラベルの無い窓は無しの字() {
        let mut rows = vec![
            work("a", "review", Some("reject"), Some(2)),
            work("a", "review", Some("concerns"), None),
            work("a", "done", None, None),
            work("b", "merged", None, None),
            work("b", "incident", None, None),
            work("b", "review", Some("approve"), Some(1)),
        ];
        rows[0].compact_window = Some("200k".to_owned());
        rows[3].target_kind = Some("pr".to_owned());
        rows[5].t = "読めない".to_owned();
        let frame = work_frame(&Works {
            as_of: Some("2026-11-23T00:00:00Z".to_owned()),
            cut: Some(Cut::Time),
            rows,
            ..Works::default()
        });
        assert!(frame.truncated);
        assert_eq!(frame.truncated_by.as_deref(), Some("time"));
        let col = |name: &str| frame.columns[frame.index(name).unwrap()].clone();
        let n = |v: [f64; 6]| Column::Number(v.map(Some).to_vec());
        assert_eq!(col("work"), n([1.0; 6]));
        assert_eq!(col("reviews"), n([1.0, 1.0, 0.0, 0.0, 0.0, 1.0]));
        assert_eq!(col("rejects"), n([1.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
        assert_eq!(col("concerns"), n([0.0, 1.0, 0.0, 0.0, 0.0, 0.0]));
        assert_eq!(col("dones"), n([0.0, 0.0, 1.0, 0.0, 0.0, 0.0]));
        assert_eq!(col("merges"), n([0.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
        assert_eq!(col("incidents"), n([0.0, 0.0, 0.0, 0.0, 1.0, 0.0]));
        // 回の無いレビューは 0。
        assert_eq!(col("rounds"), n([2.0, 0.0, 0.0, 0.0, 0.0, 1.0]));
        assert_eq!(col("rejectRate"), Column::Number(vec![None; 6]));
        let text = |v: [Option<&str>; 6]| Column::Text(v.map(|t| t.map(str::to_owned)).to_vec());
        assert_eq!(
            col("compactWindow"),
            text([
                Some("200k"),
                Some(NO_NAME),
                Some(NO_NAME),
                Some(NO_NAME),
                Some(NO_NAME),
                Some(NO_NAME)
            ])
        );
        assert_eq!(
            col("verdict"),
            text([
                Some("reject"),
                Some("concerns"),
                None,
                None,
                None,
                Some("approve")
            ])
        );
        assert_eq!(
            col("targetKind"),
            text([None, None, None, Some("pr"), None, None])
        );
        // 読めない時刻は無い値。
        assert!(matches!(col("time"), Column::Time(t) if t[0].is_some() && t[5].is_none()));
    }

    #[test]
    fn 使用量と仕事を結ぶと_使用量の列を横に_仕事の比を縦に置ける() {
        // 使用量: セッション A・B。仕事: A のレビュー 4 つ（差し戻し 1）、B は仕事が無い。
        let mut a = answer(&[
            R {
                session: "se.1",
                cost: 2_000_000,
                ..BASE
            },
            R {
                session: "tpm.1",
                cost: 500_000,
                ..BASE
            },
        ]);
        a.session_ids = vec!["id-a".to_owned(), "id-b".to_owned()];
        let usage = usage_frame(&a, None);
        let work = work_frame(&Works {
            rows: vec![
                work("id-a", "review", Some("reject"), Some(1)),
                work("id-a", "review", Some("approve"), Some(2)),
                work("id-a", "review", Some("approve"), Some(1)),
                work("id-a", "review", Some("concerns"), Some(2)),
                work("id-a", "done", None, None),
            ],
            ..Works::default()
        });
        let tables = ["usage".to_owned(), "events".to_owned(), "work".to_owned()];
        let tables_of = |source: &str| (source == "castlist").then_some(Some(tables.as_slice()));
        let joined = crate::join::gather([&usage, &work], tables_of);
        let usage_work = joined.iter().find(|j| j.id == "usage-work").unwrap();
        let got = crate::join::join(usage_work, &[&usage, &work], tables_of).unwrap();
        let view = crate::View::from_join(&got);
        // 点はセッションごと（使用量のセッションをみな残す）。
        assert_eq!(view.len(), 2);
        let point = |id: &str| {
            (0..view.len())
                .find(|i| view.text("session", *i) == id)
                .unwrap()
        };
        let (pa, pb) = (point("id-a"), point("id-b"));
        // 横（使用量の金額）も縦（仕事の比）も、どちらも数の欄で、同じ点の上に在る。
        for column in ["0.cost", "1.rejectRate", "1.roundsPerReview"] {
            assert_eq!(view.kind(column), Some(crate::Kind::Number), "{column}");
            assert!(
                view.choices().contains(&view.index(column).unwrap()),
                "{column}"
            );
        }
        assert_eq!(view.number("0.cost", pa), Some(2.0));
        // 比は、点の分子と分母の和から: 差し戻し 1 ÷ レビュー 4、回 6 ÷ レビュー 4。
        assert_eq!(view.number("1.rejectRate", pa), Some(0.25));
        assert_eq!(view.number("1.roundsPerReview", pa), Some(1.5));
        // 仕事の無いセッションの比は無い（画面は下の端に置き「—」と書く）。
        assert_eq!(view.number("0.cost", pb), Some(0.5));
        assert_eq!(view.number("1.rejectRate", pb), None);
    }
}
