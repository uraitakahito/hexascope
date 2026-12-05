//! 今の答え（[`Answer`]）を、受け渡しの frame（castlist の使用量の表 `usage`）にする翻訳。
//!
//! server の `/api/frame` が、castlist から組んだ答えを、これで frame にして返す（[`usage_frame`]。段 1-7）。画面は、まだ
//! `/api/rows` の答えを、これで frame にする（[`frame_of`]。仮の橋。画面が `/api/frame` を読むようになる段 1-8 で消す）。
//! 一般のまとめ方（[`crate::points::merge`]）を今の答えで試し、段 1-3a までの画面のまとめ方の写し（`legacy`。試験の時だけ）と
//! 同じ点になることを確かめるのにも使う。列の記述と手がかりは、ここ 1 つが持つ（`docs/src/protocol/example-usage.json` と同じ）。
use crate::frame::{
    Agg, Column, Decimals, Explain, Field, FieldType, Frame, Hints, Role, Slots, Source, Text,
    ViewName, timestamp,
};
use crate::rows::{Answer, Cut};

/// 時の枠の長さ（10 分。ミリ秒）。
const BUCKET_MS: i64 = 10 * 60 * 1000;

/// 今の答えを、castlist の使用量の frame（`docs/src/protocol/example-usage.json` と同じ列と手がかり）にする。
/// 解説の結び（`hints.explain`）は、`agent_docs`（server の設定 `HEXASCOPE_AGENT_DOCS_URL`）が在る時だけ、列 `agent` に結ぶ。
///
/// 値: 時刻は RFC 3339 の字をミリ秒に（読めない字は無い値）、名は名の表の字に（表に無い番号は無い値）、額は 100 万分の 1 ドルを
/// USD に、数は `f64` にする。席の id（`actorId`）は、答えが席の id の表（[`Answer::actor_ids`]。server が組んだ答え）を持てば
/// castlist のアクターの id、持たなければ（`/api/rows` から読んだ答え）席の名の表の番号を字にした物（番号はアクターの id ごとに
/// 振るので、同じ答えの中では id と 1 対 1）。1 回あたりの金額（比の列）は値を持たない
/// （束ねた点の比は、回の数が 0 なら無い。今の画面は、その点を下の端に置き「—」と書くので、写す側で無い値をそう見せる）。列の長さが足りない行は、今の画面のまとめ方と同じく捨てる
/// （どの列も、いちばん短い列の長さまで）。
pub fn usage_frame(answer: &Answer, agent_docs: Option<&str>) -> Frame {
    let fields = fields();
    let r = &answer.rows;
    let n = [
        r.t.len(),
        r.actor.len(),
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
        r.turns.len(),
        r.max_context.len(),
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
        names(&answer.actors, &r.actor),
        if answer.actor_ids.is_empty() {
            Column::Text(r.actor[..n].iter().map(|i| Some(i.to_string())).collect())
        } else {
            names(&answer.actor_ids, &r.actor)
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
        count(&r.turns),
        count(&r.max_context),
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
            size: at("turns"),
        },
        primary: at("cost"),
        explain: agent_docs.and_then(|docs| {
            Some(Explain {
                field: at("agent")?,
                docs: docs.to_owned(),
            })
        }),
        views: Some(vec![ViewName::Scatter, ViewName::Space]),
    };
    Frame {
        source: Source {
            name: "castlist".to_owned(),
            title: Text {
                ja: Some("AI の使用量".to_owned()),
                en: Some("AI usage".to_owned()),
            },
        },
        table: Some("usage".to_owned()),
        from: answer.from.clone(),
        to: answer.to.clone(),
        as_of: answer.as_of.clone(),
        fields,
        columns,
        next: None,
        truncated: answer.truncated,
        truncated_by: answer.truncated_by.map(|cut| {
            match cut {
                Cut::Pages => "pages",
                Cut::Time => "time",
            }
            .to_owned()
        }),
        hints,
    }
}

/// 画面が読んだ `/api/rows` の答えを、frame にする仮の橋（解説の結びは持たない。画面は解説の URL を `/api/config` から別に読む）。
///
/// 段 1-8 で消す（画面が `/api/frame` を読む）。
pub fn frame_of(answer: &Answer) -> Frame {
    usage_frame(answer, None)
}

/// 使用量の表の列（`docs/src/protocol/example-usage.json` と同じ並び・同じ記述）。
///
/// 席は、id の列 `actorId`（鍵。画面には出さない）で束ね、名の列 `actor` は遅い行の名を見せる（出し手の違うアクターは
/// 同じ名を持ちうるので、名で束ねると、今の画面のまとめ方と違う点になる）。
fn fields() -> Vec<Field> {
    let base = |name: &str, kind: FieldType, role: Role| Field {
        name: name.to_owned(),
        kind,
        role,
        label: Text::default(),
        description: Text::default(),
        unit: None,
        currency: None,
        log: false,
        floor: 1.0,
        decimals: None,
        bucket_ms: None,
        key: false,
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
        base("actor", FieldType::String, Role::Dimension),
        Field {
            hidden: true,
            ..key("actorId")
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
        count("turns", "{turn}"),
        Field {
            agg: Agg::Max,
            log: false,
            ..count("maxContext", "{token}")
        },
    ];
    // 1 回あたりの金額は、金額 ÷ 回の数（比の列は、分子と分母の列を名で引く）。
    let at = |name: &str| fields.iter().position(|field| field.name == name);
    if let (Some(per), Some(numerator), Some(denominator)) =
        (at("costPerResponse"), at("cost"), at("turns"))
    {
        fields[per].agg = Agg::Ratio {
            numerator,
            denominator,
        };
    }
    fields
}

/// 段 1-3a までの画面のまとめ方（`view::merge` と、決まった欄の点 `Point`）の写し。一般のまとめ方と画面の写しが、
/// 今までと同じ点を作ることを比べる試験だけが使う（段 1-8 で、橋と一緒に消す）。
#[cfg(test)]
pub(crate) mod legacy {
    use std::collections::HashMap;

    use time::OffsetDateTime;
    use time::format_description::well_known::Rfc3339;

    use crate::rows::Answer;

    /// 時の枠の長さ（秒）。10 分（UTC の分の十の位まで）。
    pub const FRAME_SECONDS: i64 = 600;

    /// まとめた行（図の点 1 つ）。名の欄は、答えの名の表への番号。
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Point {
        /// 時刻（UNIX の時刻。ミリ秒）。まとめた行のうち、遅い方。
        pub t_ms: i64,
        pub actor: u32,
        pub model: u32,
        pub role: u32,
        pub key: u32,
        pub agent: u32,
        pub cost_micro_usd: i64,
        pub input_tokens: i64,
        pub output_tokens: i64,
        pub cache_read_tokens: i64,
        pub cache_write_tokens: i64,
        /// 金額の内訳（100 万分の 1 ドル）: cache 読み・cache 書き・出力・入力。
        pub cache_read_cost_micro_usd: i64,
        pub cache_write_cost_micro_usd: i64,
        pub output_cost_micro_usd: i64,
        pub input_cost_micro_usd: i64,
        pub turns: i64,
        pub max_context: i64,
    }

    /// 答えの `i` 行目を、点にする。時刻を読めない行と、列の長さが足りない行は無い。
    fn point(answer: &Answer, i: usize) -> Option<Point> {
        let rows = &answer.rows;
        let t = OffsetDateTime::parse(rows.t.get(i)?, &Rfc3339).ok()?;
        Some(Point {
            t_ms: i64::try_from(t.unix_timestamp_nanos() / 1_000_000).ok()?,
            actor: *rows.actor.get(i)?,
            model: *rows.model.get(i)?,
            role: *rows.role.get(i)?,
            key: *rows.key.get(i)?,
            agent: *rows.agent.get(i)?,
            cost_micro_usd: *rows.cost_micro_usd.get(i)?,
            input_tokens: *rows.input_tokens.get(i)?,
            output_tokens: *rows.output_tokens.get(i)?,
            cache_read_tokens: *rows.cache_read_tokens.get(i)?,
            cache_write_tokens: *rows.cache_write_tokens.get(i)?,
            cache_read_cost_micro_usd: *rows.cache_read_cost_micro_usd.get(i)?,
            cache_write_cost_micro_usd: *rows.cache_write_cost_micro_usd.get(i)?,
            output_cost_micro_usd: *rows.output_cost_micro_usd.get(i)?,
            input_cost_micro_usd: *rows.input_cost_micro_usd.get(i)?,
            turns: *rows.turns.get(i)?,
            max_context: *rows.max_context.get(i)?,
        })
    }

    /// 行をまとめる。同じ席・同じ時の枠（[`FRAME_SECONDS`]）・同じモデル・同じ手伝いの種類の行を 1 つにし、数は足し、
    /// `maxContext` は大きい方、時刻は遅い方（役割と課題は、その遅い方の行の物）を取る。並びは、鍵が初めて出た順。
    /// 時刻を読めない行と、列の長さが足りない行は捨てる。
    pub fn merge(answer: &Answer) -> Vec<Point> {
        let mut points: Vec<Point> = Vec::new();
        // 鍵（席・時の枠・モデル・手伝いの種類）→ `points` の中の位置。
        let mut seen: HashMap<(u32, i64, u32, u32), usize> = HashMap::new();
        for i in 0..answer.rows.len() {
            let Some(row) = point(answer, i) else {
                continue;
            };
            let frame = row.t_ms.div_euclid(FRAME_SECONDS * 1000);
            let at = *seen
                .entry((row.actor, frame, row.model, row.agent))
                .or_insert(points.len());
            let Some(p) = points.get_mut(at) else {
                points.push(row);
                continue;
            };
            if row.t_ms > p.t_ms {
                p.t_ms = row.t_ms;
                p.role = row.role;
                p.key = row.key;
            }
            p.cost_micro_usd = p.cost_micro_usd.saturating_add(row.cost_micro_usd);
            p.input_tokens = p.input_tokens.saturating_add(row.input_tokens);
            p.output_tokens = p.output_tokens.saturating_add(row.output_tokens);
            p.cache_read_tokens = p.cache_read_tokens.saturating_add(row.cache_read_tokens);
            p.cache_write_tokens = p.cache_write_tokens.saturating_add(row.cache_write_tokens);
            p.cache_read_cost_micro_usd = p
                .cache_read_cost_micro_usd
                .saturating_add(row.cache_read_cost_micro_usd);
            p.cache_write_cost_micro_usd = p
                .cache_write_cost_micro_usd
                .saturating_add(row.cache_write_cost_micro_usd);
            p.output_cost_micro_usd = p
                .output_cost_micro_usd
                .saturating_add(row.output_cost_micro_usd);
            p.input_cost_micro_usd = p
                .input_cost_micro_usd
                .saturating_add(row.input_cost_micro_usd);
            p.turns = p.turns.saturating_add(row.turns);
            p.max_context = p.max_context.max(row.max_context);
        }
        points
    }
}

#[cfg(test)]
mod tests {
    use super::legacy::{self, Point};
    use super::*;
    use crate::frame::{Column, Explain};
    use crate::points::{Merged, MergedColumn, merge};
    use crate::rows::{Cut, NO_NAME};

    const EXAMPLE: &str = include_str!("../../../docs/src/protocol/example-usage.json");

    /// 試験の行 1 つ（名は字で書く。表への番号は [`answer`] が振る）。`view.rs` の試験の行と同じ形。
    #[derive(Clone, Copy)]
    struct R {
        t: &'static str,
        actor: &'static str,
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
        turns: i64,
        context: i64,
    }

    const BASE: R = R {
        t: "2026-11-22T10:05:00Z",
        actor: "se.1",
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
        turns: 1,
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
            a.rows.actor.push(number(&mut a.actors, r.actor));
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
            a.rows.turns.push(r.turns);
            a.rows.max_context.push(r.context);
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

    fn close(a: Option<f64>, b: f64, what: &str) {
        let a = a.unwrap_or_else(|| panic!("{what} が無い"));
        assert!((a - b).abs() < 1e-9, "{what}: {a} と {b}");
    }

    /// 一般のまとめ方（橋を通した frame）が、今の画面のまとめ方と、点ごと・列ごとに同じことを確かめる。
    fn same(a: &Answer) {
        let points: Vec<Point> = legacy::merge(a);
        let m = merge(&frame_of(a));
        assert_eq!(m.len(), points.len(), "{m:#?}\n{points:#?}");
        let names = |table: &[String], n: u32| table[n as usize].clone();
        for (i, p) in points.iter().enumerate() {
            assert_eq!(m.t_ms[i], Some(p.t_ms), "点 {i} の時刻");
            for (field, table, n) in [
                ("actor", &a.actors, p.actor),
                ("model", &a.models, p.model),
                ("role", &a.roles, p.role),
                ("key", &a.keys, p.key),
                ("agent", &a.agents, p.agent),
            ] {
                let (got, index) = category(&m, field);
                assert_eq!(names(got, index[i]), names(table, n), "点 {i} の {field}");
            }
            for (field, micro) in [
                ("cost", p.cost_micro_usd),
                ("cacheReadCost", p.cache_read_cost_micro_usd),
                ("cacheWriteCost", p.cache_write_cost_micro_usd),
                ("outputCost", p.output_cost_micro_usd),
                ("inputCost", p.input_cost_micro_usd),
            ] {
                close(numbers(&m, field)[i], micro as f64 / 1e6, field);
            }
            for (field, n) in [
                ("inputTokens", p.input_tokens),
                ("outputTokens", p.output_tokens),
                ("cacheReadTokens", p.cache_read_tokens),
                ("cacheWriteTokens", p.cache_write_tokens),
                ("turns", p.turns),
                ("maxContext", p.max_context),
            ] {
                assert_eq!(numbers(&m, field)[i], Some(n as f64), "点 {i} の {field}");
            }
            // 1 回あたりの金額: 今の画面は、回の数が 0 の点を値の無い物として書く（字は「—」）。
            let per = numbers(&m, "costPerResponse")[i];
            if p.turns > 0 {
                close(
                    per,
                    p.cost_micro_usd as f64 / 1e6 / p.turns as f64,
                    "costPerResponse",
                );
            } else {
                assert_eq!(per, None, "点 {i} の costPerResponse");
            }
        }
    }

    #[test]
    fn 橋の列と手がかりは_docs_の例と同じ() {
        let example = Frame::parse(EXAMPLE).unwrap();
        let frame = frame_of(&Answer::default());
        assert_eq!(frame.fields, example.fields);
        assert_eq!(frame.source, example.source);
        assert_eq!(frame.table, example.table);
        // 解説の URL は server の設定から来るので、橋は持たない。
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
    fn 橋の値は_時刻をミリ秒_名を字_額を_usd_にする() {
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
                turns: 5,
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
        let frame = frame_of(&a);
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
            col("actor"),
            &Column::Text(vec![Some("se.1".to_owned()), Some("se.1".to_owned())])
        );
        // 席の id は、答えの席の名の表の番号（答えは席の番号を id ごとに振る）を字にした物。
        assert_eq!(
            frame.index("actorId").map(|i| &frame.columns[i]),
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
        assert_eq!(col("turns"), &Column::Number(vec![Some(5.0), Some(1.0)]));
        assert_eq!(
            col("maxContext"),
            &Column::Number(vec![Some(182_000.0), Some(0.0)])
        );
        // 比の列は値を持たない。
        assert_eq!(col("costPerResponse"), &Column::Number(vec![None, None]));
    }

    #[test]
    fn 橋は_列の長さが足りない行と_名の表に無い番号を_今のまとめ方と同じに扱う() {
        let mut a = answer(&[
            BASE,
            R {
                actor: "se.2",
                ..BASE
            },
        ]);
        // 2 行目だけ、数の列が 1 つ足りない（今のまとめ方は、その行を捨てる）。
        a.rows.turns.pop();
        assert_eq!(frame_of(&a).rows(), 1);
        same(&a);
        // 名の表に無い番号は、名の無い行（束ねた点では「（無し）」）。
        let mut a = answer(&[BASE]);
        a.rows.role[0] = 9;
        let frame = frame_of(&a);
        assert_eq!(
            frame.columns[frame.index("role").unwrap()],
            Column::Text(vec![None])
        );
        let m = merge(&frame);
        let (names, index) = category(&m, "role");
        assert_eq!(names[index[0] as usize], NO_NAME);
    }

    #[test]
    fn 今のまとめ方と同じ_席_枠_モデル_手伝いの種類で束ね_数は足し_文脈は大きい方_時刻は遅い方() {
        // view.rs の試験と同じ行。
        let full = R {
            cost: 100,
            input: 1,
            output: 2,
            cache_read: 3,
            cache_write: 4,
            parts: [40, 30, 20, 10],
            turns: 1,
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
                turns: 2,
                ..full
            },
            R {
                t: "2026-11-22T10:10:00Z",
                ..full
            },
            R {
                t: "2026-11-22T10:05:00Z",
                actor: "se.2",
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
        assert_eq!(legacy::merge(&a).len(), 5);
        same(&a);
    }

    #[test]
    fn 今のまとめ方と同じ_日をまたぐ枠と_読めない時刻の行と_行の無い答え() {
        same(&answer(&[
            R {
                t: "2026-11-22T23:59:59Z",
                ..BASE
            },
            R {
                t: "2026-11-23T00:00:00Z",
                ..BASE
            },
            R {
                t: "2026-11-23T00:09:00Z",
                ..BASE
            },
        ]));
        same(&answer(&[
            BASE,
            R {
                t: "きのう",
                actor: "se.2",
                ..BASE
            },
            R {
                actor: "se.3",
                ..BASE
            },
        ]));
        let empty = Answer::default();
        assert!(legacy::merge(&empty).is_empty());
        assert!(merge(&frame_of(&empty)).is_empty());
        same(&empty);
    }

    #[test]
    fn 今のまとめ方と同じ_1_つの枠に席_モデル_手伝いの種類がいくつも() {
        let mut rows = Vec::new();
        let times = [
            "2026-11-22T10:00:00Z",
            "2026-11-22T10:04:00Z",
            "2026-11-22T10:09:00Z",
            "2026-11-22T10:10:00Z",
        ];
        let mut n: i64 = 0;
        for (i, &t) in times.iter().enumerate() {
            for actor in ["se.1", "tpm.1"] {
                for model in ["m1", "m2"] {
                    for agent in ["main", "Explore"] {
                        n += 1;
                        rows.push(R {
                            t,
                            actor,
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
                            turns: n % 4,
                            context: (n * 7919) % 1000,
                        });
                    }
                }
            }
        }
        let a = answer(&rows);
        // 10:00〜10:10 の 8 つの鍵と、10:10〜10:20 の 8 つの鍵。
        assert_eq!(legacy::merge(&a).len(), 16);
        same(&a);
    }

    #[test]
    fn 今のまとめ方と同じ_同じ時刻の行の役割と課題は先に来た行の物_回の数が_0_の比は無い() {
        let a = answer(&[
            R {
                t: "2026-11-22T10:01:00Z",
                role: "se",
                key: "t-1",
                turns: 0,
                cost: 300,
                ..BASE
            },
            R {
                t: "2026-11-22T10:05:00Z",
                role: "tpm",
                key: "t-2",
                turns: 0,
                cost: 100,
                ..BASE
            },
            R {
                t: "2026-11-22T10:05:00Z",
                role: "pm",
                key: "t-3",
                turns: 0,
                cost: 200,
                ..BASE
            },
            R {
                t: "2026-11-22T10:02:00Z",
                role: "sre",
                key: "t-4",
                turns: 0,
                ..BASE
            },
            // 別の点: 回の数が 0 の 1 行。
            R {
                t: "2026-11-22T10:15:00Z",
                turns: 0,
                cost: 50,
                ..BASE
            },
        ]);
        let points = legacy::merge(&a);
        assert_eq!(points.len(), 2);
        assert_eq!(a.roles[points[0].role as usize], "tpm");
        assert_eq!(a.keys[points[0].key as usize], "t-2");
        same(&a);
        let m = merge(&frame_of(&a));
        assert_eq!(numbers(&m, "costPerResponse"), [None, None]);
    }

    #[test]
    fn 今のまとめ方と同じ_同じ名の別の席は別の点() {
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
        // 出し手の違う 2 つのアクターが、同じ名 se.1 を持つ（答えは id ごとに番号を振る）。
        a.actors.push("se.1".to_owned());
        a.rows.actor[1] = 1;
        assert_eq!(a.actors, ["se.1", "se.1"]);
        let points = legacy::merge(&a);
        assert_eq!(points.len(), 2);
        same(&a);
        let m = merge(&frame_of(&a));
        assert_eq!(numbers(&m, "cost"), [Some(0.0005), Some(0.0002)]);
        // 席の名の列は鍵でなく、遅い行の名を見せる。id の列は画面に出さない。
        let frame = frame_of(&a);
        let actor = &frame.fields[frame.index("actor").unwrap()];
        assert!(!actor.key && !actor.hidden);
        let id = &frame.fields[frame.index("actorId").unwrap()];
        assert!(id.key && id.hidden);
    }

    #[test]
    fn 席の_id_の表があれば_席の_id_の列は_castlist_の_id_無ければ番号() {
        let mut a = answer(&[
            BASE,
            R {
                actor: "tpm.1",
                ..BASE
            },
            BASE,
        ]);
        // 読んだ答え（`/api/rows`）は id の表を持たない: 番号の字。
        let frame = frame_of(&a);
        let ids = |frame: &Frame| frame.columns[frame.index("actorId").unwrap()].clone();
        assert_eq!(
            ids(&frame),
            Column::Text(vec![Some("0".into()), Some("1".into()), Some("0".into())])
        );
        // server が組んだ答えは、名の表と同じ並びの id の表を持つ: 本当の id。
        a.actor_ids = vec!["019a-se".into(), "019a-tpm".into()];
        let frame = usage_frame(&a, None);
        assert_eq!(
            ids(&frame),
            Column::Text(vec![
                Some("019a-se".into()),
                Some("019a-tpm".into()),
                Some("019a-se".into())
            ])
        );
        assert_eq!(frame, frame_of(&a));
        // 束ね方は、番号の時と同じ。
        same(&a);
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
                turns: 5,
                context: 182_000,
                ..BASE
            },
            R {
                t: "読めない",
                actor: "se.2",
                agent: "Explore",
                cost: 7,
                ..BASE
            },
        ]);
        a.rows.role[1] = 9;
        a.actor_ids = vec!["id-1".into(), "id-2".into()];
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
        assert_eq!(json["values"][5], serde_json::json!(["id-1", "id-2"]));
        assert_eq!(json["values"][7], serde_json::json!([1.25, 0.000007]));
        assert_eq!(json["values"][13], serde_json::json!([1200, 0]));
        assert_eq!(json["values"][8], serde_json::json!([null, null]));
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
                actor: "pm.1",
                model: "m-a",
                ..BASE
            },
        ]);
        let m = merge(&frame_of(&a));
        assert_eq!(category(&m, "actor").0, a.actors);
        assert_eq!(category(&m, "model").0, a.models);
        // 束ねて消えた行の役割（tpm）も、表には残る（今の画面のカテゴリの並びと同じ）。
        assert_eq!(category(&m, "role").0, a.roles);
        assert_eq!(category(&m, "key").0, a.keys);
        assert_eq!(category(&m, "agent").0, a.agents);
        same(&a);
    }
}
