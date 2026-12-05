//! 名を付けた結び（[`Joined`]。`docs/src/protocol.md` の「表と結び」）で、いくつかの表（[`Frame`]）を結ぶ純な計算。
use std::fmt;

use crate::frame::{Frame, Joined};

/// 結んだ表の、表 `table`（結びの `tables` の番号）の列 `name` の id（`<番号>.<名>`）。
pub fn column_name(table: usize, name: &str) -> String {
    format!("{table}.{name}")
}

/// 結んだ物。
#[derive(Debug, Clone, PartialEq)]
pub struct Join {
    /// 結んだ表。
    pub frame: Frame,
    /// 点（結んだ表の行）ごと・表ごとの、素の行の番号。
    rows: Vec<Vec<Vec<usize>>>,
    /// 結んだ表の列ごとの、どの表の列か（鍵の列は無い）。
    tables: Vec<Option<usize>>,
    /// 表ごとの、結べなかった物。
    pub unmatched: Vec<Unmatched>,
}

impl Join {
    /// 点 `point` に入った、表 `table` の素の行の番号（その表の frame の行の番号。行の順）。
    pub fn rows(&self, point: usize, table: usize) -> &[usize] {
        self.rows
            .get(point)
            .and_then(|tables| tables.get(table))
            .map_or(&[], Vec::as_slice)
    }

    /// 結んだ表の列 `column` が、どの表（結びの `tables` の番号）の列か。鍵の列と、外の番号は無い。
    pub fn table_of(&self, column: usize) -> Option<usize> {
        self.tables.get(column).copied().flatten()
    }
}

/// 表 1 つの、結べなかった物の数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unmatched {
    /// 鍵の無い行。
    pub keyless: f64,
    /// 相手の無い鍵。
    pub partnerless: f64,
    /// 何で数えたか。
    pub by: Measure,
}

/// 結べなかった物の数え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// 表の主の量の和（その表の frame の列の番号）。
    Primary(usize),
    /// 行の数。
    Rows,
}

/// 結びを描けない訳。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinError {
    /// 渡した frame の数が、結びの表の数と違う。
    Count {
        /// 結びの表の数。
        tables: usize,
        /// 渡した frame の数。
        frames: usize,
    },
    /// 渡した frame が、結びの表（源の名と表の名）と違う。
    Table(usize),
    /// 表の frame に、`on` の `entity` の列が無い。
    Entity(usize),
    /// 表の frame に、`within` の列が無いか、`datetime` でない。
    Within {
        /// 表の番号。
        table: usize,
        /// 列の名。
        field: String,
    },
}

impl fmt::Display for JoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for JoinError {}

/// 結ぶ。`frames` は、結びの `tables` と同じ並びの表の frame。`tables_of` は [`Joined::known`] と同じ。
pub fn join<'a>(
    joined: &Joined,
    frames: &[&Frame],
    tables_of: impl Fn(&str) -> Option<Option<&'a [String]>>,
) -> Result<Join, JoinError> {
    let _ = (joined, tables_of);
    Ok(Join {
        frame: frames[0].clone(),
        rows: Vec::new(),
        tables: Vec::new(),
        unmatched: vec![
            Unmatched {
                keyless: 0.0,
                partnerless: 0.0,
                by: Measure::Rows,
            };
            frames.len()
        ],
    })
}

/// いくつかの frame の結びを集める。
pub fn gather<'a, 'b>(
    frames: impl IntoIterator<Item = &'a Frame>,
    tables_of: impl Fn(&str) -> Option<Option<&'b [String]>>,
) -> Vec<Joined> {
    let _ = (frames.into_iter(), tables_of);
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Column, FieldType, JoinTable, Require, Role};
    use crate::view::View;
    use serde_json::{Value, json};

    const ISSUES: &str = include_str!("../../../docs/src/protocol/example-issues.json");
    const EVENTS: &str = include_str!("../../../docs/src/protocol/example-events.json");

    /// 源 `test` の表 `table`（窓は 2026-12-01 から 2026-12-08）。
    fn table(table: &str, fields: Value, values: Value, hints: Value) -> Frame {
        Frame::parse(
            &json!({
                "protocol": "hexascope/1",
                "source": {"name": "test"},
                "table": table,
                "from": "2026-12-01T00:00:00Z",
                "to": "2026-12-08T00:00:00Z",
                "fields": fields,
                "values": values,
                "hints": hints,
            })
            .to_string(),
        )
        .unwrap()
    }

    /// 鍵 `issue`（字）と、数の列 `name`（足す）の表（表の名も `name`）。`primary` を真にすると、主の量にする。
    fn simple(name: &str, keys: Value, numbers: Value, primary: bool) -> Frame {
        table(
            name,
            json!([
                {"name": "issue", "type": "string", "role": "dimension", "entity": "issue"},
                {"name": name, "type": "number", "role": "measure"}
            ]),
            json!([keys, numbers]),
            if primary {
                json!({"primary": name})
            } else {
                json!({})
            },
        )
    }

    /// 源 `test` の表 `names` を `on` の `issue` で結ぶ結び。
    fn spec(names: &[&str], require: Require) -> Joined {
        Joined {
            id: "j".into(),
            label: Default::default(),
            tables: names
                .iter()
                .map(|name| JoinTable {
                    source: "test".into(),
                    table: Some((*name).into()),
                    within: None,
                })
                .collect(),
            on: "issue".into(),
            require,
        }
    }

    fn numbers(frame: &Frame, name: &str) -> Vec<Option<f64>> {
        match frame.index(name).map(|i| &frame.columns[i]) {
            Some(Column::Number(v)) => v.clone(),
            other => panic!("{name} は数の列でない: {other:?}"),
        }
    }

    fn texts(frame: &Frame, name: &str) -> Vec<Option<String>> {
        match frame.index(name).map(|i| &frame.columns[i]) {
            Some(Column::Text(v)) => v.clone(),
            other => panic!("{name} は字の列でない: {other:?}"),
        }
    }

    fn times(frame: &Frame, name: &str) -> Vec<Option<i64>> {
        match frame.index(name).map(|i| &frame.columns[i]) {
            Some(Column::Time(v)) => v.clone(),
            other => panic!("{name} は時刻の列でない: {other:?}"),
        }
    }

    /// 鍵の列の字（字の鍵だけ）。
    fn keys(join: &Join) -> Vec<String> {
        texts(&join.frame, "issue")
            .into_iter()
            .map(Option::unwrap)
            .collect()
    }

    /// 例の結び（課題の表の手がかりの joined と同じ物）。
    fn example() -> Joined {
        let item = |table: &str, within: Option<&str>| JoinTable {
            source: "tracker".into(),
            table: Some(table.into()),
            within: within.map(Into::into),
        };
        Joined {
            id: "issue-events".into(),
            label: crate::frame::Text {
                ja: Some("課題ごとの見積もりと出来事".into()),
                en: Some("Estimates and events by issue".into()),
            },
            tables: vec![item("issues", Some("createdAt")), item("events", None)],
            on: "issue".into(),
            require: Require::Left(0),
        }
    }

    /// どの源も表の一覧を持たない（源の一覧には在る）。
    fn open(_: &str) -> Option<Option<&'static [String]>> {
        Some(None)
    }

    fn ms(t: &str) -> i64 {
        crate::frame::timestamp(t).unwrap()
    }

    #[test]
    fn 多対多の組でも_表ごとに鍵で束ねてから結ぶので_数を二重に足さない() {
        let a = simple(
            "cost",
            json!(["a", "a", "b"]),
            json!([1.0, 2.0, 4.0]),
            false,
        );
        let b = simple(
            "n",
            json!(["a", "a", "b"]),
            json!([10.0, 20.0, 40.0]),
            false,
        );
        let j = join(&spec(&["cost", "n"], Require::All), &[&a, &b], open).unwrap();
        // 素の行どうしを結べば、a は 2 × 2 の 4 行になり、cost が 6・n が 60 になる。
        assert_eq!(keys(&j), ["a", "b"]);
        assert_eq!(j.frame.rows(), 2);
        assert_eq!(numbers(&j.frame, "0.cost"), [Some(3.0), Some(4.0)]);
        assert_eq!(numbers(&j.frame, "1.n"), [Some(30.0), Some(40.0)]);
        // 画面の計算に渡すと、点は結んだ表の行と同じ並び・同じ数。
        let view = View::from_frame(&j.frame);
        assert_eq!(view.len(), 2);
        assert_eq!(view.number("0.cost", 0), Some(3.0));
        assert_eq!(view.number("1.n", 1), Some(40.0));
    }

    #[test]
    fn require_の_all_は両方に在る鍵_any_はどれかに在る鍵_left_は_n_番目の表の鍵() {
        let a = simple("cost", json!(["a", "b"]), json!([1.0, 2.0]), false);
        let b = simple("n", json!(["b", "c"]), json!([10.0, 20.0]), false);
        let run = |require| join(&spec(&["cost", "n"], require), &[&a, &b], open).unwrap();

        let all = run(Require::All);
        assert_eq!(keys(&all), ["b"]);
        assert_eq!(numbers(&all.frame, "0.cost"), [Some(2.0)]);
        assert_eq!(numbers(&all.frame, "1.n"), [Some(10.0)]);

        // 鍵の無い表の列は null（足す列も 0 でなく null）。並びは、表の並びの順に、鍵が初めて出た順。
        let any = run(Require::Any);
        assert_eq!(keys(&any), ["a", "b", "c"]);
        assert_eq!(numbers(&any.frame, "0.cost"), [Some(1.0), Some(2.0), None]);
        assert_eq!(numbers(&any.frame, "1.n"), [None, Some(10.0), Some(20.0)]);

        let left = run(Require::Left(1));
        assert_eq!(keys(&left), ["b", "c"]);
        assert_eq!(numbers(&left.frame, "0.cost"), [Some(2.0), None]);
        assert_eq!(numbers(&left.frame, "1.n"), [Some(10.0), Some(20.0)]);

        let left = run(Require::Left(0));
        assert_eq!(keys(&left), ["a", "b"]);
        assert_eq!(numbers(&left.frame, "1.n"), [None, Some(10.0)]);
    }

    #[test]
    fn 結べなかった物を表ごとに_鍵の無い行と相手の無い鍵で数える() {
        // a の表は主の量（足す）で、b の表は主の量が無いので行の数で数える。
        let a = simple(
            "cost",
            json!(["a", "b", null, "b"]),
            json!([1.0, 2.0, 5.0, null]),
            true,
        );
        let b = simple(
            "n",
            json!(["b", "c", "c", null]),
            json!([1, 1, 1, 1]),
            false,
        );
        let run = |require| join(&spec(&["cost", "n"], require), &[&a, &b], open).unwrap();

        let all = run(Require::All);
        assert_eq!(
            all.unmatched,
            [
                Unmatched {
                    keyless: 5.0,
                    partnerless: 1.0,
                    by: Measure::Primary(1)
                },
                Unmatched {
                    keyless: 1.0,
                    partnerless: 2.0,
                    by: Measure::Rows
                },
            ]
        );
        // any では、相手の無い鍵は無い（鍵の無い行は数える）。
        let any = run(Require::Any);
        assert_eq!(
            [any.unmatched[0].partnerless, any.unmatched[1].partnerless],
            [0.0, 0.0]
        );
        assert_eq!(
            [any.unmatched[0].keyless, any.unmatched[1].keyless],
            [5.0, 1.0]
        );
        // left の 0 では、0 番目の表の鍵は、みな点になる。
        let left = run(Require::Left(0));
        assert_eq!(
            [left.unmatched[0].partnerless, left.unmatched[1].partnerless],
            [0.0, 2.0]
        );
    }

    #[test]
    fn 主の量が足す列でなければ_結べなかった物は行の数で数える() {
        let a = table(
            "a",
            json!([
                {"name": "issue", "type": "string", "role": "dimension", "entity": "issue"},
                {"name": "peak", "type": "number", "role": "measure", "agg": "max"}
            ]),
            json!([["a", null, null], [7.0, 8.0, 9.0]]),
            json!({"primary": "peak"}),
        );
        let b = simple("n", json!(["a"]), json!([1]), false);
        let j = join(&spec(&["a", "n"], Require::All), &[&a, &b], open).unwrap();
        assert_eq!(
            j.unmatched[0],
            Unmatched {
                keyless: 2.0,
                partnerless: 0.0,
                by: Measure::Rows
            }
        );
    }

    #[test]
    fn median_は_2_行以上を束ねた鍵で_null_で_1_行なら値() {
        let a = table(
            "a",
            json!([
                {"name": "issue", "type": "string", "role": "dimension", "entity": "issue"},
                {"name": "p50", "type": "number", "role": "measure", "agg": "median"}
            ]),
            json!([["a", "a", "b"], [1.0, 2.0, 3.0]]),
            json!({}),
        );
        let b = simple("n", json!(["a", "b"]), json!([1, 1]), false);
        let j = join(&spec(&["a", "n"], Require::All), &[&a, &b], open).unwrap();
        assert_eq!(numbers(&j.frame, "0.p50"), [None, Some(3.0)]);
        assert_eq!(View::from_frame(&j.frame).number("0.p50", 1), Some(3.0));
    }

    #[test]
    fn 比は結んだ後に_鍵ごとに束ねた分子と分母で出す() {
        let a = table(
            "a",
            json!([
                {"name": "issue", "type": "string", "role": "dimension", "entity": "issue"},
                {"name": "cost", "type": "number", "role": "measure"},
                {"name": "turns", "type": "integer", "role": "measure"},
                {"name": "per", "type": "number", "role": "measure", "agg": {"ratio": ["cost", "turns"]}}
            ]),
            json!([
                ["a", "a", "b"],
                [1.0, 9.0, 4.0],
                [1, 3, 0],
                [null, null, null]
            ]),
            json!({}),
        );
        let b = simple("n", json!(["a", "b"]), json!([1, 1]), false);
        let j = join(&spec(&["a", "n"], Require::All), &[&a, &b], open).unwrap();
        let per = j.frame.index("0.per").unwrap();
        let (cost, turns) = (
            j.frame.index("0.cost").unwrap(),
            j.frame.index("0.turns").unwrap(),
        );
        assert_eq!(
            j.frame.fields[per].agg,
            crate::frame::Agg::Ratio {
                numerator: cost,
                denominator: turns
            }
        );
        // 行ごとの比（1 と 3）を均した 2 でなく、(1 + 9) ÷ (1 + 3)。分母が 0 なら null。
        let view = View::from_frame(&j.frame);
        assert_eq!(view.number("0.per", 0), Some(2.5));
        assert_eq!(view.number("0.per", 1), None);
    }

    #[test]
    fn within_は窓の外と_null_の行を外し_外した行は結べなかった物にも数えない() {
        let a = table(
            "a",
            json!([
                {"name": "time", "type": "datetime", "role": "time"},
                {"name": "createdAt", "type": "datetime", "role": "dimension"},
                {"name": "issue", "type": "string", "role": "dimension", "entity": "issue"},
                {"name": "cost", "type": "number", "role": "measure"}
            ]),
            json!([
                [
                    "2026-12-02T00:00:00Z",
                    "2026-12-02T00:00:00Z",
                    "2026-12-02T00:00:00Z",
                    "2026-12-02T00:00:00Z",
                    "2026-12-02T00:00:00Z"
                ],
                // 始めは含み、終わりは含まない。
                [
                    "2026-12-01T00:00:00Z",
                    "2026-12-08T00:00:00Z",
                    "2026-11-30T00:00:00Z",
                    null,
                    "2026-12-07T23:59:59.999Z"
                ],
                ["a", "b", null, "c", "d"],
                [1.0, 2.0, 4.0, 8.0, 16.0]
            ]),
            json!({"primary": "cost"}),
        );
        let b = simple("n", json!(["a", "b", "c"]), json!([1, 1, 1]), false);
        let mut s = spec(&["a", "n"], Require::Left(0));
        s.tables[0].within = Some("createdAt".into());
        let j = join(&s, &[&a, &b], open).unwrap();
        assert_eq!(keys(&j), ["a", "d"]);
        assert_eq!(numbers(&j.frame, "0.cost"), [Some(1.0), Some(16.0)]);
        // a の表の鍵の無い行は窓の外なので数えない。b と c は、a の表で外したので、b の表の相手の無い鍵。
        assert_eq!(j.unmatched[0].keyless, 0.0);
        assert_eq!(j.unmatched[0].partnerless, 0.0);
        assert_eq!(j.unmatched[1].partnerless, 2.0);
        // 素の行の番号は、絞る前の frame の番号。
        assert_eq!(j.rows(1, 0), [4]);
    }

    #[test]
    fn 鍵は型まで同じ物だけが等しい() {
        let text = simple("cost", json!(["7"]), json!([1.0]), false);
        let integer = table(
            "n",
            json!([
                {"name": "issue", "type": "integer", "role": "dimension", "entity": "issue"},
                {"name": "n", "type": "number", "role": "measure"}
            ]),
            json!([[7], [1]]),
            json!({}),
        );
        let all = join(
            &spec(&["cost", "n"], Require::All),
            &[&text, &integer],
            open,
        )
        .unwrap();
        assert_eq!(all.frame.rows(), 0);
        assert_eq!(all.unmatched[0].partnerless, 1.0);
        assert_eq!(all.unmatched[1].partnerless, 1.0);

        // any では 2 点。型の混ざった鍵の列は字の列にし、同じ字でも 1 点にまとまらないように、束ねの鍵にしない。
        let any = join(
            &spec(&["cost", "n"], Require::Any),
            &[&text, &integer],
            open,
        )
        .unwrap();
        assert_eq!(any.frame.rows(), 2);
        let key = &any.frame.fields[any.frame.index("issue").unwrap()];
        assert_eq!(key.kind, FieldType::String);
        assert!(!key.key);
        assert_eq!(View::from_frame(&any.frame).len(), 2);

        // 整数どうしは、整数の鍵の列で結び、束ねの鍵にする。
        let other = table(
            "m",
            json!([
                {"name": "issue", "type": "integer", "role": "dimension", "entity": "issue"},
                {"name": "m", "type": "number", "role": "measure"}
            ]),
            json!([[7, 8], [2, 3]]),
            json!({}),
        );
        let ints = join(&spec(&["n", "m"], Require::All), &[&integer, &other], open).unwrap();
        assert_eq!(numbers(&ints.frame, "issue"), [Some(7.0)]);
        let key = &ints.frame.fields[ints.frame.index("issue").unwrap()];
        assert_eq!(key.kind, FieldType::Integer);
        assert!(key.key);
    }

    #[test]
    fn 点ごとに_各表のどの素の行から来たかを引ける() {
        let a = simple(
            "cost",
            json!(["b", "a", "b"]),
            json!([1.0, 2.0, 4.0]),
            false,
        );
        let b = simple("n", json!([null, "b", "c"]), json!([1, 1, 1]), false);
        let j = join(&spec(&["cost", "n"], Require::Any), &[&a, &b], open).unwrap();
        assert_eq!(keys(&j), ["b", "a", "c"]);
        assert_eq!(j.rows(0, 0), [0, 2]);
        assert_eq!(j.rows(0, 1), [1]);
        assert_eq!(j.rows(1, 0), [1]);
        assert!(j.rows(1, 1).is_empty());
        assert!(j.rows(2, 0).is_empty());
        assert_eq!(j.rows(2, 1), [2]);
        // 外の番号は空。
        assert!(j.rows(3, 0).is_empty());
        assert!(j.rows(0, 2).is_empty());
    }

    #[test]
    fn 結べない表は訳を返す() {
        let a = simple("cost", json!(["a"]), json!([1.0]), false);
        let b = simple("n", json!(["a"]), json!([1]), false);
        let s = spec(&["cost", "n"], Require::All);
        assert_eq!(
            join(&s, &[&a], open),
            Err(JoinError::Count {
                tables: 2,
                frames: 1
            })
        );
        // 並びが結びの表と違う。
        assert_eq!(join(&s, &[&b, &a], open), Err(JoinError::Table(0)));
        // on の entity の列が無い。
        let mut other = s.clone();
        other.on = "actor".into();
        assert_eq!(join(&other, &[&a, &b], open), Err(JoinError::Entity(0)));
        // within の列が無いか、datetime でない。
        for field in ["nothing", "cost"] {
            let mut other = s.clone();
            other.tables[1].within = Some(field.into());
            assert_eq!(
                join(&other, &[&a, &b], open),
                Err(JoinError::Within {
                    table: 1,
                    field: field.into()
                })
            );
        }
        // 表の名を書かない項（既定の表）と、表を名乗る frame は、源の表の一覧の初めの名で照らす。一覧が無ければ違う表。
        let mut other = s.clone();
        other.tables[0].table = None;
        assert_eq!(join(&other, &[&a, &b], open), Err(JoinError::Table(0)));
        let list = ["cost".to_owned(), "n".to_owned()];
        assert!(join(&other, &[&a, &b], |_| Some(Some(&list[..]))).is_ok());
        let list = ["n".to_owned(), "cost".to_owned()];
        assert_eq!(
            join(&other, &[&a, &b], |_| Some(Some(&list[..]))),
            Err(JoinError::Table(0))
        );
    }

    #[test]
    fn 例の課題の表と出来事の表を結ぶ() {
        let issues = Frame::parse(ISSUES).unwrap();
        let events = Frame::parse(EVENTS).unwrap();
        let joined = gather([&issues, &events], open);
        assert_eq!(joined, [example()]);
        let j = join(&joined[0], &[&issues, &events], open).unwrap();
        let f = &j.frame;
        // 鍵の列（id は on の名）が初め。続いて表ごとに、鍵でない列を `<番号>.<名>` で。
        let names: Vec<&str> = f.fields.iter().map(|field| field.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "issue",
                "0.time",
                "0.createdAt",
                "0.status",
                "0.points",
                "1.time",
                "1.kind",
                "1.events"
            ]
        );
        // 点の時刻は left の表（課題）の時刻。出来事の表の時刻の列は、時刻の名の列。
        let role = |name: &str| f.fields[f.index(name).unwrap()].role;
        assert_eq!(role("0.time"), Role::Time);
        assert_eq!(role("1.time"), Role::Dimension);
        // 鍵の列は、束ねの鍵で、entity を持つ（ほかの列は持たない）。label は初めの表の鍵の列の label。
        assert!(f.fields[0].key);
        assert_eq!(f.fields[0].entity.as_deref(), Some("issue"));
        assert!(
            f.fields[1..]
                .iter()
                .all(|field| !field.key && field.entity.is_none())
        );
        assert_eq!(f.fields[0].label.ja.as_deref(), Some("課題"));
        assert_eq!(
            f.fields[f.index("0.points").unwrap()].label.ja.as_deref(),
            Some("見積もりの点数")
        );
        assert_eq!(
            f.fields[f.index("0.points").unwrap()].unit.as_deref(),
            Some("{point}")
        );
        // どの表の列か。
        let tables: Vec<Option<usize>> = (0..f.fields.len()).map(|c| j.table_of(c)).collect();
        assert_eq!(
            tables,
            [
                None,
                Some(0),
                Some(0),
                Some(0),
                Some(0),
                Some(1),
                Some(1),
                Some(1)
            ]
        );
        assert_eq!(j.table_of(8), None);
        assert_eq!(f.source.name, "issue-events");
        assert_eq!(
            f.source.title.ja.as_deref(),
            Some("課題ごとの見積もりと出来事")
        );
        // t-087 は 11-20 に作った課題なので、within（createdAt）で外れる。left の 0 なので、課題の表の鍵がみな点。
        assert_eq!(keys(&j), ["t-101", "t-102"]);
        assert_eq!(numbers(f, "0.points"), [Some(3.0), Some(2.0)]);
        assert_eq!(numbers(f, "1.events"), [Some(2.0), Some(1.0)]);
        // 出来事の表の t-101 は、時刻の遅い行（review）の値。時刻は束ねた行の遅い方。
        assert_eq!(
            texts(f, "1.kind"),
            [Some("review".into()), Some("comment".into())]
        );
        assert_eq!(
            times(f, "1.time"),
            [
                Some(ms("2026-12-02T09:30:00Z")),
                Some(ms("2026-12-04T11:00:00Z"))
            ]
        );
        assert_eq!(
            texts(f, "0.status"),
            [Some("done".into()), Some("open".into())]
        );
        // 出来事の表の鍵の無い行（主の量 events で 1）。相手の無い鍵は無い。
        assert_eq!(
            j.unmatched,
            [
                Unmatched {
                    keyless: 0.0,
                    partnerless: 0.0,
                    by: Measure::Primary(issues.index("points").unwrap())
                },
                Unmatched {
                    keyless: 1.0,
                    partnerless: 0.0,
                    by: Measure::Primary(events.index("events").unwrap())
                },
            ]
        );
        assert_eq!(j.rows(0, 0), [0]);
        assert_eq!(j.rows(0, 1), [0, 1]);
        assert_eq!(j.rows(1, 1), [2]);
        // 主の量は、left の表の主の量。
        assert_eq!(f.hints.primary, f.index("0.points"));
        assert!(!f.truncated);
        // 結んだ表は、画面の計算に渡せる。点の時刻は課題の表の更新の時刻。
        let view = View::from_frame(f);
        assert_eq!(view.len(), 2);
        assert_eq!(view.number("1.events", 0), Some(2.0));
        assert_eq!(view.t_ms(1), Some(ms("2026-12-04T11:00:00Z")));
    }

    #[test]
    fn 集めた結びは_同じ_id_の中身が同じなら_1_つで_違えばみな捨てる() {
        let issues = Frame::parse(ISSUES).unwrap();
        // 出来事の表も、同じ結びを述べる。
        let mut v: Value = serde_json::from_str(EVENTS).unwrap();
        let same: Value = serde_json::from_str::<Value>(ISSUES).unwrap()["hints"]["joined"].clone();
        v["hints"]["joined"] = same.clone();
        let events = Frame::parse(&v.to_string()).unwrap();
        assert_eq!(gather([&issues, &events], open).len(), 1);
        // 中身（見せる名も）が違えば、その id の結びをみな捨てる（届いた順で、結びが変わらない）。
        v["hints"]["joined"][0]["label"]["ja"] = json!("別の名");
        let events = Frame::parse(&v.to_string()).unwrap();
        assert!(gather([&issues, &events], open).is_empty());
        assert!(gather([&events, &issues], open).is_empty());
        // ほかの id の結びは残す。
        v["hints"]["joined"][0]["id"] = json!("other");
        let events = Frame::parse(&v.to_string()).unwrap();
        let ids: Vec<String> = gather([&issues, &events], open)
            .into_iter()
            .map(|j| j.id)
            .collect();
        assert_eq!(ids, ["issue-events", "other"]);
    }

    /// 鍵 `issue` と、時刻の列（`time` の役。名は `at`）と、数の列 `n` の表（表の名は `name`）。主の量は `n`。
    fn timed(name: &str, keys: Value, times: Value) -> Frame {
        table(
            name,
            json!([
                {"name": "at", "type": "datetime", "role": "time", "bucket": "PT10M"},
                {"name": "issue", "type": "string", "role": "dimension", "entity": "issue"},
                {"name": "n", "type": "number", "role": "measure"}
            ]),
            json!([times, keys, [1, 1]]),
            json!({"primary": "n"}),
        )
    }

    #[test]
    fn 点の時刻は_left_ならその表の_ほかは初めに時刻の列を持つ表の_遅い方の時刻() {
        let plain = simple("cost", json!(["a", "b"]), json!([1.0, 2.0]), true);
        let early = timed(
            "p",
            json!(["a", "b"]),
            json!(["2026-12-02T00:00:00Z", "2026-12-03T00:00:00Z"]),
        );
        let late = timed(
            "q",
            json!(["a", "a"]),
            json!(["2026-12-04T00:00:00Z", "2026-12-05T00:00:00Z"]),
        );
        let time = |f: &Frame| {
            f.fields
                .iter()
                .find(|field| field.role == Role::Time)
                .map(|field| field.name.clone())
        };

        // all: 時刻の列を初めに持つのは 1 番目の表。主の量も、その表の主の量。
        let j = join(
            &spec(&["cost", "q", "p"], Require::All),
            &[&plain, &late, &early],
            open,
        )
        .unwrap();
        assert_eq!(time(&j.frame).as_deref(), Some("1.at"));
        assert_eq!(times(&j.frame, "1.at"), [Some(ms("2026-12-05T00:00:00Z"))]);
        assert_eq!(
            j.frame.fields[j.frame.index("2.at").unwrap()].role,
            Role::Dimension
        );
        assert_eq!(j.frame.hints.primary, j.frame.index("1.n"));
        // 結んだ点は鍵ごとに 1 つなので、時刻の枠（bucket）では束ねない。
        assert!(j.frame.fields.iter().all(|field| field.bucket_ms.is_none()));

        // left の 2: その表の時刻。
        let j = join(
            &spec(&["cost", "q", "p"], Require::Left(2)),
            &[&plain, &late, &early],
            open,
        )
        .unwrap();
        assert_eq!(time(&j.frame).as_deref(), Some("2.at"));
        assert_eq!(j.frame.hints.primary, j.frame.index("2.n"));
        let view = View::from_frame(&j.frame);
        assert_eq!(view.t_ms(0), Some(ms("2026-12-02T00:00:00Z")));

        // どの表にも時刻の列が無ければ、時刻の無い点。
        let other = simple("n", json!(["a"]), json!([1]), false);
        let j = join(&spec(&["cost", "n"], Require::All), &[&plain, &other], open).unwrap();
        assert_eq!(time(&j.frame), None);
    }

    #[test]
    fn どれかの表が途中までなら_結んだ表も途中まで_どの表かが分かる字で() {
        let mut v: Value = serde_json::from_str(EVENTS).unwrap();
        v["truncated"] = json!(true);
        v["truncatedBy"] = json!("limit");
        let issues = Frame::parse(ISSUES).unwrap();
        let events = Frame::parse(&v.to_string()).unwrap();
        let j = join(&example(), &[&issues, &events], open).unwrap();
        assert!(j.frame.truncated);
        assert_eq!(j.frame.truncated_by.as_deref(), Some("1.limit"));
    }

    #[test]
    fn 集めた結びから_自分の表を含まない結びと知らない表の結びを捨てる() {
        let issues = Frame::parse(ISSUES).unwrap();
        let events = Frame::parse(EVENTS).unwrap();
        // 源 tracker が表の一覧を持ち、その一覧に events が無ければ捨てる。源の一覧に無い源でも捨てる。
        let only = ["issues".to_owned()];
        assert!(gather([&issues, &events], |_| Some(Some(&only[..]))).is_empty());
        assert!(gather([&issues, &events], |_| None).is_empty());
        let both = ["issues".to_owned(), "events".to_owned()];
        assert_eq!(gather([&issues], |_| Some(Some(&both[..]))).len(), 1);
        // 自分の項に表の名を書かない結び: frame の表の名と、源の表の一覧の初めの名で照らす。
        let mut v: Value = serde_json::from_str(ISSUES).unwrap();
        v["hints"]["joined"][0]["tables"][0]
            .as_object_mut()
            .unwrap()
            .remove("table");
        let defaulted = Frame::parse(&v.to_string()).unwrap();
        assert_eq!(
            defaulted.hints.joined.len(),
            1,
            "読む時は、自分の表かもしれない項を捨てない"
        );
        assert_eq!(gather([&defaulted], |_| Some(Some(&both[..]))).len(), 1);
        let reversed = ["events".to_owned(), "issues".to_owned()];
        assert!(gather([&defaulted], |_| Some(Some(&reversed[..]))).is_empty());
        assert!(gather([&defaulted], open).is_empty());
    }
}
