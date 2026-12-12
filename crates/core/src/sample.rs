//! 試験の見本の作り手: 使用量の表と出来事の表の見本の frame を、手で組んだ答え（[`Answer`]・[`Events`]）から作る
//! （[`usage_frame`]・[`events_frame`]）。
//!
//! 本番の build には入らない（芯の試験と、feature `sample` を有効にした側（画面の試験）だけが使う）。見本のデータソースの名は
//! `castlist`、表は `usage`・`events` で、使用量の表とほかの表をセッションで結ぶ結び（`usage-events`・`usage-work`）を手がかりに書く。
use serde::Deserialize;

use crate::frame::{
    Agg, Column, Cut, Decimals, Explain, Field, FieldType, Frame, Hints, JoinTable, Joined,
    Require, Role, Slots, Source, Text, ViewName, timestamp,
};

/// 使用量の表の見本の答え（[`usage_frame`] の元）。試験が、手か JSON で組む（JSON のここに無い鍵は読み捨てる）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// データソースが答えた時刻（frame の `asOf`。RFC 3339）。
    pub as_of: Option<String>,
    /// 聞かれた期間 `[from, to)`（RFC 3339）。
    pub from: String,
    pub to: String,
    /// 行が、期間の全部でない（途中までで切った）。訳は `truncated_by`。
    pub truncated: bool,
    pub truncated_by: Option<Cut>,
    /// 名の表（行に初めて出た順）。[`Columns`] の同じ名の列が、ここへの番号を持つ。
    /// `sessions` はセッションの名（`<接頭辞>.<番号>`）。番号はセッションの id ごとに振るので、
    /// 同じ名が 2 度出うる（出し手の違うセッション）。
    pub sessions: Vec<String>,
    /// セッションの id の表（[`Answer::sessions`] と同じ並び。frame の列 `sessionId`）。
    /// JSON からは読まない（読んだ答えでは空）。
    #[serde(skip)]
    pub session_ids: Vec<String>,
    pub models: Vec<String>,
    pub roles: Vec<String>,
    pub keys: Vec<String>,
    /// 圧縮の窓の名の表（無いセッションは [`crate::NO_NAME`]）。JSON に無ければ空。
    #[serde(default)]
    pub compact_windows: Vec<String>,
    pub agents: Vec<String>,
    pub rows: Columns,
}

/// 行（列ごとの配列。行の数は、どの列も同じ）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Columns {
    /// 区間の終わりの時刻（RFC 3339）。
    pub t: Vec<String>,
    /// 名の表（[`Answer::sessions`]・`models`・`roles`・`keys`・`agents`）への番号。
    pub session: Vec<u32>,
    pub model: Vec<u32>,
    pub role: Vec<u32>,
    pub key: Vec<u32>,
    /// 圧縮の窓の名の表（[`Answer::compact_windows`]）への番号。JSON に無ければ空（[`usage_frame`] は、足りない所を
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
    /// 額の内訳（100 万分の 1 ドル）: cache 読み・cache 書き・出力・入力。
    pub cache_read_cost_micro_usd: Vec<i64>,
    pub cache_write_cost_micro_usd: Vec<i64>,
    pub output_cost_micro_usd: Vec<i64>,
    pub input_cost_micro_usd: Vec<i64>,
    /// 区間の API リクエストの数。
    pub api_request_count: Vec<i64>,
    /// 区間で最大の total input tokens。
    pub peak_total_input_tokens: Vec<i64>,
    /// 区間の total input tokens の和（無い行は `None`）。
    /// JSON に無ければ空（[`usage_frame`] は、足りない所を値の無い所として読む）。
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

/// 時の枠の長さ（10 分。ミリ秒）。
const BUCKET_MS: i64 = 10 * 60 * 1000;

/// 見本の答えを、使用量の表の見本の frame にする。
/// 解説の結び（`hints.explain`）は、`agent_docs`（解説の JSON の URL）が在る時だけ、列 `agent` に結ぶ。
///
/// 値: 時刻は RFC 3339 の字をミリ秒に（読めない字は無い値）、名は名の表の字に（表に無い番号は無い値）、額は 100 万分の 1 ドルを
/// USD に、数は `f64` にする。セッションの id（`sessionId`）は、答えがセッションの id の表（[`Answer::session_ids`]）を持てば
/// その id、持たなければセッションの名の表の番号を字にした物（番号はセッションの id ごとに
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
        // 圧縮の窓の列の無い答えは、足りない所を値の無い所にする。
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
        // この列の無い答えは、足りない所を値の無い所にする。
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

/// 見本の frame のデータソース（使用量の表も出来事の表も同じ）。題は表でなく、データソースの全体を指す字にする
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

/// 使用量の表の名（見本のデータソースの既定の表）。
pub const USAGE: &str = "usage";

/// 出来事の表の名。
pub const EVENTS: &str = "events";

/// 仕事の表の名（結び `usage-work` が指すだけで、見本の frame は作らない）。
pub const WORK: &str = "work";

/// セッションの鍵の `entity` の名（使用量の表・出来事の表の、セッションの id の列）。
const SESSION: &str = "session";

/// 出来事の表の見本の 1 行。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Event {
    /// 出来事の時刻（RFC 3339）。
    pub t: String,
    /// セッションの id。
    pub session_id: String,
    /// セッションの名。
    pub session: String,
    /// 出来事の種類。
    pub kind: String,
}

/// 出来事の表の見本の答え（[`events_frame`] の元）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Events {
    pub as_of: Option<String>,
    pub from: String,
    pub to: String,
    /// 途中までで切ったなら、その訳。
    pub cut: Option<Cut>,
    /// frame の行の順。
    pub rows: Vec<Event>,
}

/// 見本の答えを、出来事の表の見本の frame（表 `events`）にする。行は答えの順のまま、1 行が出来事 1 つ。
///
/// 列: 時刻（`time`。使用量と同じ 10 分の枠）・セッションの名（`session`。遅い行の名）・セッションの id（`sessionId`。鍵。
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

/// 圧縮の窓の列（`compactWindow`。セッションのラベルの字）。ラベルの無いセッションは [`crate::NO_NAME`]（役割・課題と同じ）。束ねの鍵にはしない（セッションの値で、点ごとに 1 つ）。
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

/// 使用量の表の見本の列。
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
    // 名だけでは読み違えやすい列の 1 行の説明。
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
