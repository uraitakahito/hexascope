//! frame（[`Frame`]）の行を、列の印（`bucket`・`key`・`agg`）のとおりに束ねて点にする、一般のまとめ方。
//!
//! 決まりは `docs/src/protocol.md` の「まとめ方」: `bucket` の枠（UTC の 1970-01-01 から数える）と `key` の列がみな同じ行を
//! 1 つの点にし（どちらも無ければ行ごとに 1 点）、列ごとに `agg` でまとめる。点の時刻は、束ねた行のうち遅い時刻。
//! 点の並びは、鍵が初めて出た順。
//!
//! 時刻の列を持つ frame で、時刻の無い（`null` の）行は捨てる（時の軸に置けず、どの枠にも入らない。今の画面のまとめ方が、
//! 読めない時刻の行を捨てるのと同じ）。時刻の列の無い frame では、点の時刻はみな無く、`latest` は先に来た行の値になる。
use std::collections::HashMap;

use crate::frame::{Agg, Column, Frame, Role};

/// 名の列の、値の無い行の名（名の無い印。画面は、この字だけをその言語の字にして出す）。
pub const NO_NAME: &str = "（無し）";

/// 束ねた点の表（列ごとの配列。点の数は、どの列も同じ）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merged {
    /// 点の時刻（UNIX の時刻のミリ秒。束ねた行のうち遅い方）。時刻の列の無い frame では、みな無い。
    pub t_ms: Vec<Option<i64>>,
    /// 列の名（[`Frame::fields`] と同じ並び）。
    pub names: Vec<String>,
    /// 列ごとの束ねた値（[`Frame::fields`] と同じ並び）。時刻の役の列は [`Merged::t_ms`] と同じ値の [`MergedColumn::Time`]。
    pub columns: Vec<MergedColumn>,
}

/// 束ねた列の値。値の無い所は `None`。
#[derive(Clone, Debug, PartialEq)]
pub enum MergedColumn {
    /// 時刻（`datetime` の列）。UNIX の時刻のミリ秒。
    Time(Vec<Option<i64>>),
    /// 数（`integer`・`number` の列）。
    Number(Vec<Option<f64>>),
    /// 名（`string` の列）。`names` は、frame の行に初めて出た順の名の表（束ねて消えた行の名も入る）。
    /// 値の無い行は [`NO_NAME`] の名にする。`index` は、点ごとの、`names` への番号。
    Category {
        /// 名の表。
        names: Vec<String>,
        /// 点ごとの、名の表への番号。
        index: Vec<u32>,
    },
}

impl Merged {
    /// 点の数。
    pub fn len(&self) -> usize {
        self.t_ms.len()
    }

    /// 点が無いか。
    pub fn is_empty(&self) -> bool {
        self.t_ms.is_empty()
    }

    /// 名の列の番号（[`Frame::index`] と同じ）。
    pub fn index(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    /// 名の列の束ねた値。
    pub fn column(&self, name: &str) -> Option<&MergedColumn> {
        self.columns.get(self.index(name)?)
    }
}

/// frame の行を束ねて点にする（決まりは、この file の頭）。
///
/// 列ごとのまとめ方（[`Agg`]）: `sum` は足し、`max`・`min` は大きい方・小さい方（どれも、値の無い行は見ず、みな無ければ無い）。
/// `latest` は時刻の遅い行の値（同じ時刻なら先に来た行の値）。`median` は束ねが起きた点では無い。
/// 比は、束ねた後の分子 ÷ 分母（分子か分母が無いか、分母が 0 なら無い）。名の列と、時刻の役でない時刻の列は、
/// `latest` の行の値（鍵の列は、どの行も同じ値）。
pub fn merge(frame: &Frame) -> Merged {
    merge_rows(frame, false)
}

/// [`merge`] と同じだが、時刻の無い行も捨てない（結んだ表（[`crate::join`]）の、時刻の無い点のため。結んだ表は鍵ごとに
/// 1 行で `bucket` を持たないので、時刻の無い行も、鍵だけで 1 点になる）。
pub(crate) fn merge_timeless(frame: &Frame) -> Merged {
    merge_rows(frame, true)
}

fn merge_rows(frame: &Frame, timeless: bool) -> Merged {
    let fields = &frame.fields;
    let time = fields.iter().position(|field| field.role == Role::Time);
    let times = time.and_then(|i| match frame.columns.get(i) {
        Some(Column::Time(values)) => Some(values.as_slice()),
        _ => None,
    });
    let bucket = time.and_then(|i| fields[i].bucket_ms).filter(|ms| *ms > 0);
    // 名の列ごとの、名の表と、行ごとの番号。
    let tables: Vec<Option<(Vec<String>, Vec<u32>)>> = frame
        .columns
        .iter()
        .map(|column| match column {
            Column::Text(values) => Some(table(values)),
            _ => None,
        })
        .collect();
    let keys: Vec<usize> = (0..fields.len()).filter(|i| fields[*i].key).collect();

    // 点ごとの、束ねた行の番号（行の順）。並びは、鍵が初めて出た順。
    let mut groups: Vec<Vec<usize>> = Vec::new();
    // 鍵（枠の番号・鍵の列の値）→ `groups` の中の位置。
    let mut seen: HashMap<(Option<i64>, Vec<Cell>), usize> = HashMap::new();
    for row in 0..frame.rows() {
        let t = times.map(|times| times[row]);
        if t == Some(None) && !timeless {
            continue;
        }
        if bucket.is_none() && keys.is_empty() {
            groups.push(vec![row]);
            continue;
        }
        let at = bucket.zip(t.flatten()).map(|(ms, t)| t.div_euclid(ms));
        let key = keys
            .iter()
            .map(|i| cell(&frame.columns[*i], tables[*i].as_ref(), row))
            .collect();
        let n = *seen.entry((at, key)).or_insert(groups.len());
        match groups.get_mut(n) {
            Some(group) => group.push(row),
            None => groups.push(vec![row]),
        }
    }

    let t_ms: Vec<Option<i64>> = groups
        .iter()
        .map(|group| times.and_then(|times| group.iter().filter_map(|r| times[*r]).max()))
        .collect();
    // 点ごとの、時刻の遅い行（同じ時刻なら先に来た行。時刻の列が無ければ初めの行）。
    let latest: Vec<usize> = groups
        .iter()
        .map(|group| {
            group.iter().copied().fold(group[0], |best, r| {
                if times.is_some_and(|times| times[r] > times[best]) {
                    r
                } else {
                    best
                }
            })
        })
        .collect();

    let mut columns: Vec<MergedColumn> = fields
        .iter()
        .zip(&frame.columns)
        .zip(tables)
        .enumerate()
        .map(|(i, ((field, column), table))| match column {
            _ if Some(i) == time => MergedColumn::Time(t_ms.clone()),
            Column::Time(values) => MergedColumn::Time(latest.iter().map(|r| values[*r]).collect()),
            Column::Text(_) => {
                let (names, index) = table.unwrap_or_default();
                MergedColumn::Category {
                    index: latest.iter().map(|r| index[*r]).collect(),
                    names,
                }
            }
            Column::Number(values) => MergedColumn::Number(
                groups
                    .iter()
                    .zip(&latest)
                    .map(|(group, last)| number(field.agg, values, group, *last))
                    .collect(),
            ),
        })
        .collect();
    // 比は、束ねた後の分子と分母から出す（比の列は比の列を指さないので、どの順に出してもよい）。
    for (i, field) in fields.iter().enumerate() {
        let Agg::Ratio {
            numerator,
            denominator,
        } = field.agg
        else {
            continue;
        };
        let values = match (&columns[numerator], &columns[denominator]) {
            (MergedColumn::Number(n), MergedColumn::Number(d)) => n
                .iter()
                .zip(d)
                .map(|(n, d)| match (n, d) {
                    (Some(n), Some(d)) if *d != 0.0 => Some(n / d),
                    _ => None,
                })
                .collect(),
            _ => vec![None; groups.len()],
        };
        columns[i] = MergedColumn::Number(values);
    }

    Merged {
        t_ms,
        names: fields.iter().map(|field| field.name.clone()).collect(),
        columns,
    }
}

/// 束ねる鍵の列の、行 1 つの値（名は名の表の番号、数は bit の並び）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Cell {
    None,
    Name(u32),
    Number(u64),
    Time(i64),
}

/// 鍵の列 `column` の、`row` 行目の値。
fn cell(column: &Column, table: Option<&(Vec<String>, Vec<u32>)>, row: usize) -> Cell {
    match column {
        Column::Text(_) => table.map_or(Cell::None, |(_, index)| Cell::Name(index[row])),
        // -0 と 0 は同じ鍵にする（JSON の数に NaN は無い）。
        Column::Number(values) => {
            values[row].map_or(Cell::None, |n| Cell::Number((n + 0.0).to_bits()))
        }
        Column::Time(values) => values[row].map_or(Cell::None, Cell::Time),
    }
}

/// 名の列の、名の表（行に初めて出た順。値の無い行は [`NO_NAME`]）と、行ごとの番号。
fn table(values: &[Option<String>]) -> (Vec<String>, Vec<u32>) {
    let mut names: Vec<String> = Vec::new();
    let mut seen: HashMap<&str, u32> = HashMap::new();
    let index = values
        .iter()
        .map(|value| {
            let name = value.as_deref().unwrap_or(NO_NAME);
            *seen.entry(name).or_insert_with(|| {
                names.push(name.to_owned());
                u32::try_from(names.len() - 1).unwrap_or(u32::MAX)
            })
        })
        .collect();
    (names, index)
}

/// 数の列の、点 1 つの値（`group` は束ねた行、`last` は時刻の遅い行）。比は後で出すので、ここでは無い。
pub(crate) fn number(
    agg: Agg,
    values: &[Option<f64>],
    group: &[usize],
    last: usize,
) -> Option<f64> {
    let present = || group.iter().filter_map(|r| values[*r]);
    match agg {
        Agg::Sum => present().reduce(|a, b| a + b),
        Agg::Max => present().reduce(f64::max),
        Agg::Min => present().reduce(f64::min),
        Agg::Latest => values[last],
        Agg::Median => match group {
            [only] => values[*only],
            _ => None,
        },
        Agg::Ratio { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn frame(fields: Value, values: Value) -> Frame {
        Frame::parse(
            &json!({
                "protocol": "hexascope/1",
                "source": {"name": "test"},
                "from": "2026-12-01T00:00:00Z",
                "to": "2026-12-02T00:00:00Z",
                "fields": fields,
                "values": values,
            })
            .to_string(),
        )
        .unwrap()
    }

    fn numbers<'a>(m: &'a Merged, name: &str) -> &'a [Option<f64>] {
        match m.column(name) {
            Some(MergedColumn::Number(v)) => v,
            other => panic!("{name} は数の列でない: {other:?}"),
        }
    }

    /// 点ごとの名（番号を名の表で引いた字）。
    fn names(m: &Merged, name: &str) -> Vec<String> {
        match m.column(name) {
            Some(MergedColumn::Category { names, index }) => {
                index.iter().map(|i| names[*i as usize].clone()).collect()
            }
            other => panic!("{name} は名の列でない: {other:?}"),
        }
    }

    fn table<'a>(m: &'a Merged, name: &str) -> &'a [String] {
        match m.column(name) {
            Some(MergedColumn::Category { names, .. }) => names,
            other => panic!("{name} は名の列でない: {other:?}"),
        }
    }

    fn ms(t: &str) -> i64 {
        let t =
            time::OffsetDateTime::parse(t, &time::format_description::well_known::Rfc3339).unwrap();
        i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap()
    }

    /// 枠 10 分・鍵 `model` で、列ごとのまとめ方を 1 つずつ持つ frame。
    fn every_agg(values: Value) -> Frame {
        frame(
            json!([
                {"name": "time", "type": "datetime", "role": "time", "bucket": "PT10M"},
                {"name": "model", "type": "string", "role": "dimension", "key": true},
                {"name": "role", "type": "string", "role": "dimension"},
                {"name": "cost", "type": "number", "role": "measure"},
                {"name": "turns", "type": "integer", "role": "measure", "agg": "sum"},
                {"name": "peak", "type": "integer", "role": "measure", "agg": "max"},
                {"name": "low", "type": "number", "role": "measure", "agg": "min"},
                {"name": "last", "type": "number", "role": "measure", "agg": "latest"},
                {"name": "p50", "type": "number", "role": "measure", "agg": "median"},
                {"name": "per", "type": "number", "role": "measure", "agg": {"ratio": ["cost", "turns"]}}
            ]),
            values,
        )
    }

    #[test]
    fn 枠と鍵の同じ行を束ね_列ごとのまとめ方でまとめる() {
        let m = merge(&every_agg(json!([
            [
                "2026-12-01T10:00:00Z",
                "2026-12-01T10:09:59.999Z",
                "2026-12-01T10:10:00Z",
                "2026-12-01T10:05:00Z",
                "2026-12-01T10:03:00Z"
            ],
            ["a", "a", "a", "b", "a"],
            ["se", "tpm", "se", "se", "pm"],
            [1.0, 2.0, 4.0, 8.0, null],
            [1, 2, 1, 0, 1],
            [5, 9, 1, 1, 7],
            [3.0, 1.5, 2.0, 2.0, null],
            [10.0, 20.0, 30.0, 40.0, 50.0],
            [0.5, 0.6, 0.7, 0.8, 0.9],
            [99.0, 99.0, 99.0, 99.0, 99.0]
        ])));
        // 0・1・4 が 1 点（10:00〜10:10 の a）。2 は次の枠、3 は鍵が違う。並びは鍵が初めて出た順。
        assert_eq!(m.len(), 3, "{m:#?}");
        assert!(!m.is_empty());
        assert_eq!(
            m.t_ms,
            [
                Some(ms("2026-12-01T10:09:59.999Z")),
                Some(ms("2026-12-01T10:10:00Z")),
                Some(ms("2026-12-01T10:05:00Z")),
            ]
        );
        assert_eq!(names(&m, "model"), ["a", "a", "b"]);
        // latest: いちばん遅い行（1）の値。
        assert_eq!(names(&m, "role"), ["tpm", "se", "se"]);
        assert_eq!(numbers(&m, "last"), [Some(20.0), Some(30.0), Some(40.0)]);
        // sum: 無い値は足さない。
        assert_eq!(numbers(&m, "cost"), [Some(3.0), Some(4.0), Some(8.0)]);
        assert_eq!(numbers(&m, "turns"), [Some(4.0), Some(1.0), Some(0.0)]);
        // max・min: 無い値は見ない。
        assert_eq!(numbers(&m, "peak"), [Some(9.0), Some(1.0), Some(1.0)]);
        assert_eq!(numbers(&m, "low"), [Some(1.5), Some(2.0), Some(2.0)]);
        // median: 束ねが起きた点では無い。
        assert_eq!(numbers(&m, "p50"), [None, Some(0.7), Some(0.8)]);
        // ratio: 束ねた後の分子 ÷ 分母（送られた値は捨てる）。分母が 0 なら無い。
        assert_eq!(numbers(&m, "per"), [Some(0.75), Some(4.0), None]);
        // 時刻の役の列は、点の時刻。
        assert_eq!(m.column("time"), Some(&MergedColumn::Time(m.t_ms.clone())));
        // 名の表は、frame の行に初めて出た順（束ねて消えた行の名も入る）。
        assert_eq!(table(&m, "role"), ["se", "tpm", "pm"]);
        assert_eq!(m.index("cost"), Some(3));
        assert_eq!(m.names.len(), 10);
        assert_eq!(m.column("nothing"), None);
    }

    #[test]
    fn 無い値の和と大小は無い_分母の無い比も無い() {
        let m = merge(&every_agg(json!([
            ["2026-12-01T10:00:00Z", "2026-12-01T10:01:00Z"],
            ["a", "a"],
            [null, null],
            [null, null],
            [null, 3],
            [null, null],
            [null, null],
            [null, null],
            [null, null],
            [null, null]
        ])));
        assert_eq!(m.len(), 1);
        assert_eq!(numbers(&m, "cost"), [None]);
        assert_eq!(numbers(&m, "turns"), [Some(3.0)]);
        assert_eq!(numbers(&m, "peak"), [None]);
        assert_eq!(numbers(&m, "low"), [None]);
        assert_eq!(numbers(&m, "last"), [None]);
        assert_eq!(numbers(&m, "per"), [None]);
        // 値の無い名は「（無し）」の名にする。
        assert_eq!(names(&m, "role"), [NO_NAME]);
        assert_eq!(table(&m, "role"), [NO_NAME]);
    }

    #[test]
    fn 同じ時刻の行なら_latest_は先に来た行の値() {
        let m = merge(&every_agg(json!([
            [
                "2026-12-01T10:00:00Z",
                "2026-12-01T10:05:00Z",
                "2026-12-01T10:05:00Z",
                "2026-12-01T10:01:00Z"
            ],
            ["a", "a", "a", "a"],
            ["se", "tpm", "pm", "sre"],
            [1, 1, 1, 1],
            [1, 1, 1, 1],
            [1, 1, 1, 1],
            [1, 1, 1, 1],
            [1, 2, 3, 4],
            [1, 1, 1, 1],
            [null, null, null, null]
        ])));
        assert_eq!(m.len(), 1);
        assert_eq!(m.t_ms, [Some(ms("2026-12-01T10:05:00Z"))]);
        assert_eq!(names(&m, "role"), ["tpm"]);
        assert_eq!(numbers(&m, "last"), [Some(2.0)]);
        assert_eq!(numbers(&m, "per"), [Some(1.0)]);
    }

    #[test]
    fn 枠は_1970_年から数える_前の時刻も() {
        let m = merge(&frame(
            json!([
                {"name": "time", "type": "datetime", "role": "time", "bucket": "PT1H"},
                {"name": "n", "type": "integer", "role": "measure"}
            ]),
            json!([
                [
                    "1969-12-31T23:30:00Z",
                    "1969-12-31T23:59:59Z",
                    "1970-01-01T00:00:00Z",
                    "2026-12-01T10:59:00Z",
                    "2026-12-01T10:00:00Z"
                ],
                [1, 2, 4, 8, 16]
            ]),
        ));
        // 鍵の列が無ければ、枠だけで束ねる。
        assert_eq!(numbers(&m, "n"), [Some(3.0), Some(4.0), Some(24.0)]);
        assert_eq!(
            m.t_ms,
            [
                Some(ms("1969-12-31T23:59:59Z")),
                Some(ms("1970-01-01T00:00:00Z")),
                Some(ms("2026-12-01T10:59:00Z")),
            ]
        );
    }

    #[test]
    fn 枠も鍵も無ければ行ごとに_1_点_時刻の無い行は捨てる() {
        let m = merge(&frame(
            json!([
                {"name": "time", "type": "datetime", "role": "time"},
                {"name": "repo", "type": "string", "role": "dimension"},
                {"name": "minutes", "type": "number", "role": "measure", "agg": "median"}
            ]),
            json!([
                ["2026-12-01T09:00:00Z", null, "2026-12-01T09:00:00Z"],
                ["x", "y", "x"],
                [12.5, 1.0, 4.0]
            ]),
        ));
        assert_eq!(m.len(), 2);
        assert_eq!(numbers(&m, "minutes"), [Some(12.5), Some(4.0)]);
        assert_eq!(names(&m, "repo"), ["x", "x"]);
        // 捨てた行の名も、名の表には入る（行に初めて出た順）。
        assert_eq!(table(&m, "repo"), ["x", "y"]);
    }

    #[test]
    fn 枠が無く鍵が在れば鍵だけで束ねる() {
        let m = merge(&frame(
            json!([
                {"name": "time", "type": "datetime", "role": "time"},
                {"name": "repo", "type": "string", "role": "dimension", "key": true},
                {"name": "minutes", "type": "number", "role": "measure"}
            ]),
            json!([
                [
                    "2026-12-01T09:00:00Z",
                    "2026-12-03T09:00:00Z",
                    "2026-12-02T09:00:00Z",
                    "2026-12-02T09:00:00Z"
                ],
                ["x", "x", null, null],
                [1.0, 2.0, 4.0, 8.0]
            ]),
        ));
        assert_eq!(names(&m, "repo"), ["x", NO_NAME]);
        assert_eq!(numbers(&m, "minutes"), [Some(3.0), Some(12.0)]);
        assert_eq!(
            m.t_ms,
            [
                Some(ms("2026-12-03T09:00:00Z")),
                Some(ms("2026-12-02T09:00:00Z"))
            ]
        );
    }

    #[test]
    fn 時刻の列の無い_frame_は_時刻の無い点で_数の鍵でも束ねる() {
        let m = merge(&frame(
            json!([
                {"name": "size", "type": "integer", "role": "dimension", "key": true},
                {"name": "label", "type": "string", "role": "dimension"},
                {"name": "n", "type": "number", "role": "measure"}
            ]),
            json!([
                [1, 2, 1, null, 0],
                ["a", "b", "c", "d", "e"],
                [1.0, 2.0, 4.0, 8.0, 16.0]
            ]),
        ));
        assert_eq!(m.t_ms, [None, None, None, None]);
        assert_eq!(numbers(&m, "size"), [Some(1.0), Some(2.0), None, Some(0.0)]);
        assert_eq!(
            numbers(&m, "n"),
            [Some(5.0), Some(2.0), Some(8.0), Some(16.0)]
        );
        // 時刻が無ければ、latest は先に来た行の値。
        assert_eq!(names(&m, "label"), ["a", "b", "d", "e"]);

        // 鍵も無ければ、行ごとに 1 点。
        let m = merge(&frame(
            json!([{"name": "n", "type": "number", "role": "measure"}]),
            json!([[1.0, 1.0]]),
        ));
        assert_eq!(m.len(), 2);
        assert_eq!(m.t_ms, [None, None]);
    }

    #[test]
    fn 行の無い_frame_は点が無い() {
        let m = merge(&every_agg(json!([[], [], [], [], [], [], [], [], [], []])));
        assert!(m.is_empty());
        assert_eq!(m.len(), 0);
        assert_eq!(m.names.len(), 10);
        assert_eq!(numbers(&m, "cost"), [] as [Option<f64>; 0]);
        assert_eq!(table(&m, "role"), [] as [String; 0]);
    }
}
