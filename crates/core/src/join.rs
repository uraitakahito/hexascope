//! 名を付けた結び（[`Joined`]。`docs/src/protocol.md` の「表と結び」）で、いくつかの表（[`Frame`]）を結ぶ純な計算。
//!
//! hexascope はデータを持たないので、結ぶのは、読んだ frame の上の計算だけ（結んだ物も覚えない）。順は定めのとおり:
//! 1. 期間の絞り（`within`。その表の列の値が、その表の frame の窓 `[from, to)` に入る行だけ。`null` の行も外す）。
//! 2. 表ごとに、`on` の `entity` の列の値（鍵）で束ねる（列ごとの `agg`。`latest` は表の時刻の列の遅い行、`median` は
//!    2 行以上で無い。表の `key` の列と `bucket` は使わない。鍵の無い行は束ねない）。
//! 3. 鍵の等しさで結ぶ（字は字のまま、型の違う値は等しくない）。`require` で残した鍵ごとに 1 点。鍵の無い表の列は無い。
//! 4. 結べなかった物を表ごとに数える（鍵の無い行・相手の無い鍵。表の主の量が足す列なら、その和。ほかは行の数）。
//! 5. 比は、結んだ表の上で、画面の計算（[`crate::View::from_join`]）が、点の分子と分母から出す。
//!
//! 結んだ表（[`Join::frame`]）は 1 つの [`Frame`] で、行が点（並びは、表の並びの順に、鍵が初めて出た順）。画面の計算は
//! [`crate::View::from_join`] で作る:
//! - 鍵の列: id は `on` の名。束ねの鍵（`key`）で、`entity` を持つ。型は表の鍵の列の型。見せる名・説明・用語・隠すかは、
//!   初めの表の鍵の列の物。表で型が違えば、鍵の列は見せる字（`7`）の字の列で束ねの鍵にせず、その次に、型の分かる字
//!   （`s:7`・`n:7`）の隠した鍵の列 `<on>.key` を置いて束ねの鍵にする（同じ字に見えても別の点で、点の鍵も別）。
//! - ほかの列: 表ごとに、鍵の列でない列を `<番号>.<名>`（番号は結びの `tables` の番号）で。見せる名・単位・通貨・桁・
//!   log・隠すかは列の物。`key`・`bucket`・`entity` は持たない。どの表の列かは [`Join::table_of`]。
//! - 時刻: 点の時刻（`time` の役の列）は、`require` が `left` でその表に時刻の列が在ればその表の、ほかは `tables` の並びで
//!   初めに時刻の列を持つ表の、鍵ごとの遅い時刻。ほかの表の時刻の列は、`datetime` の名の欄にする。どの表にも無ければ、
//!   時刻の無い点。点の時刻の表で時刻の無い点（`any` で鍵の無い点など）は、`tables` の並びで、時刻を決めた表のほかの、
//!   初めにその鍵と時刻の列を持つ表の遅い時刻で埋め、どれにも無ければ時刻の無い点（[`crate::View::from_join`] は、時刻の無い点も捨てない）。
//! - 主の量: 時刻を決めた表（無ければ `left` の表か初めの表）の主の量。
//! - データソースの名は結びの `id`、見せる名は結びの `label`。窓は初めの表の窓。答えた時刻（`asOf`）は、結ぶ表のいちばん古い時刻
//!   （どれかの表に無ければ無い）。どれかの表が途中まで（`truncated`）なら、
//!   結んだ表も途中までで、訳は初めの途中までの表の `<番号>.<訳>`（訳が無ければ番号）。
//!
//! 列の id の `.` は、受け渡しの JSON の列の名の字の外。結んだ表は画面の中だけで使い、JSON には書かない。
use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::frame::{
    Agg, Column, Field, FieldType, Frame, Hints, Joined, Require, Role, Source, timestamp,
};
use crate::points;

/// 結んだ表の、表 `table`（結びの `tables` の番号）の列 `name` の id（`<番号>.<名>`）。
pub fn column_name(table: usize, name: &str) -> String {
    format!("{table}.{name}")
}

/// 結んだ物。
#[derive(Debug, Clone, PartialEq)]
pub struct Join {
    /// 結んだ表（行が点）。画面の計算は [`crate::View::from_join`] で作る。
    pub frame: Frame,
    /// 点（結んだ表の行）ごと・表ごとの、素の行の番号。
    rows: Vec<Vec<Vec<usize>>>,
    /// 結んだ表の列ごとの、どの表の列か（鍵の列は無い）。
    tables: Vec<Option<usize>>,
    /// 表ごとの、結べなかった物。
    pub unmatched: Vec<Unmatched>,
}

impl Join {
    /// 点 `point` に入った、表 `table` の素の行の番号（その表の frame の行の番号。行の順）。右の盤に素の行を出すため。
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
    /// 鍵の無い行（期間の絞りの後で、`on` の列が `null` の行）。
    pub keyless: f64,
    /// 相手の無い鍵（その表に在るが、点にならなかった鍵）の行。
    pub partnerless: f64,
    /// 何で数えたか。
    pub by: Measure,
}

/// 結べなかった物の数え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// 表の主の量（`agg` が `sum`）の和（その表の frame の列の番号）。
    Primary(usize),
    /// 行の数。
    Rows,
}

/// 結びを描けない訳（画面に出す）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinError {
    /// 渡した frame の数が、結びの表の数と違う。
    Count {
        /// 結びの表の数。
        tables: usize,
        /// 渡した frame の数。
        frames: usize,
    },
    /// 渡した frame（番号）が、結びの表（データソースの名と表の名）と違う。
    Table(usize),
    /// 表（番号）の frame に、`on` の `entity` の列が無い。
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
        match self {
            Self::Count { tables, frames } => {
                write!(f, "結びの表が {tables} つなのに、frame が {frames} つある")
            }
            Self::Table(i) => write!(f, "{i} 番目の frame が、結びの表と違う"),
            Self::Entity(i) => write!(f, "{i} 番目の表に、結ぶ鍵の entity の列が無い"),
            Self::Within { table, field } => write!(
                f,
                "{table} 番目の表の期間の絞りの列 {field} が無いか、datetime でない"
            ),
        }
    }
}

impl std::error::Error for JoinError {}

/// 鍵の値（字は字のまま、整数は bit の並び。型の違う値は等しくない）。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    Text(String),
    Number(u64),
}

/// 表 1 つの、絞って鍵で束ねた物。
struct Grouped<'a> {
    frame: &'a Frame,
    /// 鍵の列の番号。
    entity: usize,
    /// 鍵ごとの素の行（行の順）。並びは、鍵が初めて出た順。
    groups: Vec<(Key, Vec<usize>)>,
    /// 鍵 → `groups` の位置。
    index: HashMap<Key, usize>,
    /// 鍵の無い行。
    keyless: Vec<usize>,
}

impl Grouped<'_> {
    /// 鍵 `key` の素の行（表に無い鍵は無い）。
    fn rows(&self, key: &Key) -> Option<&[usize]> {
        self.index.get(key).map(|&g| self.groups[g].1.as_slice())
    }

    /// 時刻の役の列の番号。
    fn time(&self) -> Option<usize> {
        self.frame.fields.iter().position(|f| f.role == Role::Time)
    }

    /// 結べなかった物の数え方（主の量が足す列なら、その和。ほかは行の数）。
    fn measure(&self) -> Measure {
        self.frame
            .hints
            .primary
            .filter(|&p| self.frame.fields[p].agg == Agg::Sum)
            .map_or(Measure::Rows, Measure::Primary)
    }

    /// 行 `rows` の量（[`Grouped::measure`] の数え方で）。
    fn amount<'r>(&self, rows: impl IntoIterator<Item = &'r usize>) -> f64 {
        match self.measure() {
            // 浮動小数の和は、行が無ければ -0 になる（字にすると「-0」）。0 を足して +0 にする。
            Measure::Primary(p) => match &self.frame.columns[p] {
                Column::Number(values) => {
                    rows.into_iter().filter_map(|r| values[*r]).sum::<f64>() + 0.0
                }
                _ => 0.0,
            },
            Measure::Rows => rows.into_iter().count() as f64,
        }
    }
}

/// 結ぶ。`frames` は、結びの `tables` と同じ並びの表の frame。`tables_of` は [`Joined::known`] と同じ（データソースの表の一覧で、
/// 表の名を照らす。[`crate::frame::JoinTable::names`]）。
pub fn join<'a>(
    joined: &Joined,
    frames: &[&Frame],
    tables_of: impl Fn(&str) -> Option<Option<&'a [String]>>,
) -> Result<Join, JoinError> {
    if frames.len() != joined.tables.len() {
        return Err(JoinError::Count {
            tables: joined.tables.len(),
            frames: frames.len(),
        });
    }
    let mut grouped = Vec::with_capacity(frames.len());
    for (i, (item, frame)) in joined.tables.iter().zip(frames).enumerate() {
        let list = tables_of(&item.source).flatten();
        if !item.names(&frame.source.name, frame.table.as_deref(), list) {
            return Err(JoinError::Table(i));
        }
        let entity = frame
            .fields
            .iter()
            .position(|f| f.entity.as_deref() == Some(joined.on.as_str()))
            .ok_or(JoinError::Entity(i))?;
        let within = match &item.within {
            None => None,
            Some(name) => {
                let wrong = || JoinError::Within {
                    table: i,
                    field: name.clone(),
                };
                let c = frame.index(name).ok_or_else(wrong)?;
                match &frame.columns[c] {
                    Column::Time(values) if frame.fields[c].kind == FieldType::Datetime => {
                        Some(values)
                    }
                    _ => return Err(wrong()),
                }
            }
        };
        // frame の窓は、読んだ時に確かめた RFC 3339 の時刻。
        let window = timestamp(&frame.from).zip(timestamp(&frame.to));
        let mut g = Grouped {
            frame,
            entity,
            groups: Vec::new(),
            index: HashMap::new(),
            keyless: Vec::new(),
        };
        for row in 0..frame.rows() {
            if let Some(values) = within {
                let inside = values[row]
                    .zip(window)
                    .is_some_and(|(t, (from, to))| from <= t && t < to);
                if !inside {
                    continue;
                }
            }
            let key = match &frame.columns[entity] {
                Column::Text(values) => values[row].clone().map(Key::Text),
                // -0 と 0 は同じ鍵にする。
                Column::Number(values) => values[row].map(|n| Key::Number((n + 0.0).to_bits())),
                Column::Time(_) => None,
            };
            let Some(key) = key else {
                g.keyless.push(row);
                continue;
            };
            let n = *g.index.entry(key.clone()).or_insert(g.groups.len());
            match g.groups.get_mut(n) {
                Some((_, rows)) => rows.push(row),
                None => g.groups.push((key, vec![row])),
            }
        }
        grouped.push(g);
    }

    // 点にする鍵（表の並びの順に、鍵が初めて出た順）。
    let mut keys: Vec<Key> = Vec::new();
    let mut seen: HashSet<&Key> = HashSet::new();
    for g in &grouped {
        for (key, _) in &g.groups {
            let kept = match joined.require {
                Require::All => grouped.iter().all(|other| other.index.contains_key(key)),
                Require::Any => true,
                Require::Left(n) => grouped[n].index.contains_key(key),
            };
            if kept && seen.insert(key) {
                keys.push(key.clone());
            }
        }
    }
    let points: HashSet<&Key> = keys.iter().collect();
    let unmatched = grouped
        .iter()
        .map(|g| Unmatched {
            keyless: g.amount(&g.keyless),
            partnerless: g.amount(
                g.groups
                    .iter()
                    .filter(|(key, _)| !points.contains(key))
                    .flat_map(|(_, rows)| rows),
            ),
            by: g.measure(),
        })
        .collect();

    let left = match joined.require {
        Require::Left(n) => Some(n),
        _ => None,
    };
    let timed = left
        .filter(|&n| grouped[n].time().is_some())
        .or_else(|| grouped.iter().position(|g| g.time().is_some()));
    let main = timed.or(left).unwrap_or(0);

    let rows: Vec<Vec<Vec<usize>>> = keys
        .iter()
        .map(|key| {
            grouped
                .iter()
                .map(|g| g.rows(key).map(<[usize]>::to_vec).unwrap_or_default())
                .collect()
        })
        .collect();

    let (mut fields, mut columns) = key_columns(joined, &grouped, &keys);
    let mut tables = vec![None; fields.len()];
    let mut primary = None;
    for (t, g) in grouped.iter().enumerate() {
        let time = g.time();
        // 表の列の番号 → 結んだ表の列の番号（比の付け替えに使う）。
        let mut moved: HashMap<usize, usize> = HashMap::new();
        let start = fields.len();
        for (c, field) in g.frame.fields.iter().enumerate() {
            if c == g.entity {
                continue;
            }
            moved.insert(c, fields.len());
            let role = match field.role {
                Role::Time if timed == Some(t) => Role::Time,
                Role::Time => Role::Dimension,
                role => role,
            };
            fields.push(Field {
                name: column_name(t, &field.name),
                role,
                bucket_ms: None,
                key: false,
                entity: None,
                ..field.clone()
            });
            tables.push(Some(t));
            let groups: Vec<Option<&[usize]>> = keys.iter().map(|key| g.rows(key)).collect();
            columns.push(values(g.frame, c, time, &groups));
        }
        for field in &mut fields[start..] {
            if let Agg::Ratio {
                numerator,
                denominator,
            } = field.agg
            {
                field.agg = Agg::Ratio {
                    numerator: moved[&numerator],
                    denominator: moved[&denominator],
                };
            }
        }
        if t == main {
            primary = g.frame.hints.primary.and_then(|p| moved.get(&p).copied());
        }
    }

    // 点の時刻の表に時刻の無い点（any で鍵の無い点など）は、tables の並びで、時刻を決めた表のほかの、初めにその鍵と時刻の
    // 列を持つ表の、鍵ごとの遅い時刻で埋める。どの表にも無ければ、時刻の無い点（View::from_join は、時刻の無い点も捨てない）。
    if let Some(timed) = timed
        && let Some(c) = fields.iter().position(|f| f.role == Role::Time)
        && let Column::Time(values) = &mut columns[c]
    {
        for (value, key) in values.iter_mut().zip(&keys) {
            if value.is_some() {
                continue;
            }
            *value = grouped
                .iter()
                .enumerate()
                .filter(|(t, _)| *t != timed)
                .find_map(|(_, g)| {
                    let Column::Time(times) = &g.frame.columns[g.time()?] else {
                        return None;
                    };
                    g.rows(key)?.iter().filter_map(|r| times[*r]).max()
                });
        }
    }

    // 値からの link（列の `links`）は、結んだ表では出さない。結んだ列の名（`0.status`）と鍵の列の名（`on`）は表の列の名と違い、
    // 型の置き字（表の列の名）を引けないため（本の「受け渡し」の `links`）。
    for field in &mut fields {
        field.links.clear();
    }
    let truncated = frames.iter().position(|f| f.truncated);
    // 結んだ表の答えた時刻は、結ぶ表のいちばん古い時刻（どれかの表に無ければ無い）。字は、その表の字のまま。
    let as_of = frames
        .iter()
        .map(|f| {
            let text = f.as_of.as_ref()?;
            Some((timestamp(text)?, text))
        })
        .collect::<Option<Vec<_>>>()
        .and_then(|list| list.into_iter().min_by_key(|(t, _)| *t))
        .map(|(_, text)| text.clone());
    let frame = Frame {
        source: Source {
            name: joined.id.clone(),
            title: joined.label.clone(),
        },
        table: None,
        from: frames[0].from.clone(),
        to: frames[0].to.clone(),
        as_of,
        fields,
        columns,
        next: None,
        truncated: truncated.is_some(),
        truncated_by: truncated.map(|t| match &frames[t].truncated_by {
            Some(by) => format!("{t}.{by}"),
            None => t.to_string(),
        }),
        hints: Hints {
            primary,
            ..Hints::default()
        },
    };
    Ok(Join {
        frame,
        rows,
        tables,
        unmatched,
    })
}

/// 鍵の列の記述と値。表で鍵の列の型が違えば、見せる鍵の列（字の列。束ねの鍵にしない）と、型の分かる字（`s:7`・`n:7`）の
/// 隠した鍵の列（`<on>.key`。束ねの鍵）の 2 つ。
fn key_columns(
    joined: &Joined,
    grouped: &[Grouped<'_>],
    keys: &[Key],
) -> (Vec<Field>, Vec<Column>) {
    let first = &grouped[0].frame.fields[grouped[0].entity];
    let mixed = grouped
        .iter()
        .any(|g| g.frame.fields[g.entity].kind != first.kind);
    let field = Field {
        name: joined.on.clone(),
        kind: if mixed { FieldType::String } else { first.kind },
        role: Role::Dimension,
        bucket_ms: None,
        key: !mixed,
        entity: Some(joined.on.clone()),
        agg: Agg::Latest,
        ..first.clone()
    };
    let text = |typed: bool| {
        Column::Text(
            keys.iter()
                .map(|key| {
                    Some(match (key, typed) {
                        (Key::Text(s), false) => s.clone(),
                        (Key::Text(s), true) => format!("s:{s}"),
                        (Key::Number(bits), false) => f64::from_bits(*bits).to_string(),
                        (Key::Number(bits), true) => format!("n:{}", f64::from_bits(*bits)),
                    })
                })
                .collect(),
        )
    };
    if !mixed {
        let column = match field.kind {
            FieldType::String => text(false),
            _ => Column::Number(
                keys.iter()
                    .map(|key| match key {
                        Key::Number(bits) => Some(f64::from_bits(*bits)),
                        Key::Text(_) => None,
                    })
                    .collect(),
            ),
        };
        return (vec![field], vec![column]);
    }
    let typed = Field {
        name: format!("{}.key", joined.on),
        key: true,
        hidden: true,
        entity: None,
        ..field.clone()
    };
    (vec![field, typed], vec![text(false), text(true)])
}

/// 表の列 `c` の、点ごとの束ねた値（`groups` は点ごとの素の行。表に鍵が無ければ無い）。`time` は表の時刻の役の列。
fn values(frame: &Frame, c: usize, time: Option<usize>, groups: &[Option<&[usize]>]) -> Column {
    let times = time.and_then(|t| match &frame.columns[t] {
        Column::Time(values) => Some(values.as_slice()),
        _ => None,
    });
    // 時刻の遅い行（同じ時刻なら先に来た行。時刻の列が無ければ初めの行）。
    let latest = |group: &[usize]| {
        group.iter().copied().fold(group[0], |best, r| {
            if times.is_some_and(|times| times[r] > times[best]) {
                r
            } else {
                best
            }
        })
    };
    let field = &frame.fields[c];
    match &frame.columns[c] {
        // 時刻の役の列は、束ねた行の遅い時刻。
        Column::Time(values) if Some(c) == time => Column::Time(
            groups
                .iter()
                .map(|g| g.and_then(|g| g.iter().filter_map(|r| values[*r]).max()))
                .collect(),
        ),
        Column::Time(values) => Column::Time(
            groups
                .iter()
                .map(|g| g.and_then(|g| values[latest(g)]))
                .collect(),
        ),
        Column::Text(values) => Column::Text(
            groups
                .iter()
                .map(|g| g.and_then(|g| values[latest(g)].clone()))
                .collect(),
        ),
        // 比は、結んだ表の上で、点の分子と分母から出す（受け渡しの frame と同じく、値を持たない）。
        Column::Number(_) if matches!(field.agg, Agg::Ratio { .. }) => {
            Column::Number(vec![None; groups.len()])
        }
        Column::Number(values) => Column::Number(
            groups
                .iter()
                .map(|g| g.and_then(|g| points::number(field.agg, values, g, latest(g))))
                .collect(),
        ),
    }
}

/// いくつかの frame の手がかりの結びを集める。frame ごとに、自分の表（データソースの表の一覧で照らす。[`crate::frame::JoinTable::names`]）を
/// 含む結びだけを取り、同じ `id` の結びは（同じ frame の中でも、別の frame からでも）中身が同じなら 1 つ・違えばみな捨て、
/// 知らない表を指す結び（[`Joined::known`]）と、表の名を一覧で埋めると同じ表が 2 度並ぶ結び（[`Joined::repeated`]）も捨てる。`tables_of` は [`Joined::known`] と同じ。
pub fn gather<'a, 'b>(
    frames: impl IntoIterator<Item = &'a Frame>,
    tables_of: impl Fn(&str) -> Option<Option<&'b [String]>>,
) -> Vec<Joined> {
    let mut list = Vec::new();
    for frame in frames {
        let tables = tables_of(&frame.source.name).flatten();
        for joined in &frame.hints.joined {
            if joined
                .tables
                .iter()
                .any(|t| t.names(&frame.source.name, frame.table.as_deref(), tables))
            {
                list.push(joined.clone());
            }
        }
    }
    crate::frame::distinct(list)
        .into_iter()
        .filter(|joined| joined.known(&tables_of) && !joined.repeated(&tables_of))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Column, FieldType, JoinTable, Require, Role};
    use crate::view::View;
    use serde_json::{Value, json};

    const ISSUES: &str = include_str!("../../../docs/src/protocol/example-issues.json");
    const EVENTS: &str = include_str!("../../../docs/src/protocol/example-events.json");

    /// データソース `test` の表 `table`（窓は 2026-12-01 から 2026-12-08）。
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

    /// データソース `test` の表 `names` を `on` の `issue` で結ぶ結び。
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

    /// 例の結びの JSON（課題の表の手がかりの joined の初め）。
    fn example_json() -> Value {
        serde_json::from_str::<Value>(ISSUES).unwrap()["hints"]["joined"][0].clone()
    }

    /// どのデータソースも表の一覧を持たない（データソースの一覧には在る）。
    fn open(_: &str) -> Option<Option<&'static [String]>> {
        Some(None)
    }

    fn ms(t: &str) -> i64 {
        crate::frame::timestamp(t).unwrap()
    }

    #[test]
    fn 結んだ表の列は_鍵の列も鍵でない列も_link_を持たない() {
        let a = table(
            "a",
            json!([
                {"name": "issue", "type": "string", "role": "dimension", "entity": "issue",
                 "links": [{"url": "https://tracker.example/issues/{issue}"}]},
                {"name": "status", "type": "string", "role": "dimension",
                 "links": [{"url": "https://tracker.example/status/{status}"}]},
                {"name": "a", "type": "number", "role": "measure"}
            ]),
            json!([["x"], ["open"], [1.0]]),
            json!({}),
        );
        assert_eq!(a.fields[0].links.len(), 1);
        assert_eq!(a.fields[1].links.len(), 1);
        let b = simple("b", json!(["x"]), json!([2.0]), false);
        let j = join(&spec(&["a", "b"], Require::All), &[&a, &b], open).unwrap();
        for field in &j.frame.fields {
            assert!(field.links.is_empty(), "{}", field.name);
        }
        // 結びの例（課題の表の鍵の列は link を持つ）でも、結んだ表には載らない。
        let issues = Frame::parse(ISSUES).unwrap();
        let events = Frame::parse(EVENTS).unwrap();
        let spec = issues.hints.joined[0].clone();
        let j = join(&spec, &[&issues, &events], open).unwrap();
        assert!(j.frame.fields.iter().all(|f| f.links.is_empty()));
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
        // 主の量の和で数える表の、行の無い和は +0（-0 だと、字が「-0」になる）。
        assert_eq!(any.unmatched[0].by, Measure::Primary(1));
        assert!(any.unmatched[0].partnerless.is_sign_positive());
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

        // any では 2 点。型の混ざった鍵は、見せる鍵の列（字の列。見せる字は 7）と、型の分かる字の隠した鍵の列
        // （`<on>.key`。束ねの鍵）にする。同じ字に見えても別の点で、点の鍵も別。
        let any = join(
            &spec(&["cost", "n"], Require::Any),
            &[&text, &integer],
            open,
        )
        .unwrap();
        assert_eq!(any.frame.rows(), 2);
        let shown = any.frame.index("issue").unwrap();
        assert_eq!(any.frame.fields[shown].kind, FieldType::String);
        assert!(!any.frame.fields[shown].key);
        assert_eq!(
            texts(&any.frame, "issue"),
            [Some("7".into()), Some("7".into())]
        );
        let typed = any
            .frame
            .index("issue.key")
            .expect("型の分かる鍵の列が無い");
        assert!(any.frame.fields[typed].key && any.frame.fields[typed].hidden);
        assert_eq!(
            texts(&any.frame, "issue.key"),
            [Some("s:7".into()), Some("n:7".into())]
        );
        assert_eq!(any.table_of(typed), None);
        let view = View::from_join(&any);
        assert_eq!(view.len(), 2);
        assert_eq!(view.text("issue", 1), "7");
        assert!(view.key(0).is_some() && view.key(1).is_some());
        assert_ne!(view.key(0), view.key(1));
        assert!(!view.choices().contains(&typed));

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
        // 型がそろえば、型の分かる鍵の列は作らない。
        assert_eq!(ints.frame.index("issue.key"), None);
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
        other.on = "session".into();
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
        // 表の名を書かない項（既定の表）と、表を名乗る frame は、データソースの表の一覧の初めの名で照らす。一覧が無ければ違う表。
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
    fn any_で時刻を決める表に鍵の無い点は_並びで次に鍵と時刻を持つ表の時刻で埋め_無ければ時刻の無い点で消さない()
     {
        let plain = simple(
            "cost",
            json!(["a", "b", "c", "d"]),
            json!([1.0, 2.0, 4.0, 8.0]),
            false,
        );
        let first = timed(
            "p",
            json!(["a", "a"]),
            json!(["2026-12-02T00:00:00Z", "2026-12-02T01:00:00Z"]),
        );
        let second = timed(
            "q",
            json!(["b", "a"]),
            json!(["2026-12-03T00:00:00Z", "2026-12-04T00:00:00Z"]),
        );
        let third = timed(
            "r",
            json!(["c", "b"]),
            json!(["2026-12-05T00:00:00Z", "2026-12-06T00:00:00Z"]),
        );
        let j = join(
            &spec(&["cost", "p", "q", "r"], Require::Any),
            &[&plain, &first, &second, &third],
            open,
        )
        .unwrap();
        assert_eq!(keys(&j), ["a", "b", "c", "d"]);
        // 時刻を決めるのは 1 番目の表。b は 2 番目、c は 3 番目の表の時刻で埋める。d はどの表にも無いので時刻が無い。
        assert_eq!(
            times(&j.frame, "1.at"),
            [
                Some(ms("2026-12-02T01:00:00Z")),
                Some(ms("2026-12-03T00:00:00Z")),
                Some(ms("2026-12-05T00:00:00Z")),
                None
            ]
        );
        // ほかの表の時刻の列は、その表の時刻のまま。
        assert_eq!(times(&j.frame, "2.at")[0], Some(ms("2026-12-04T00:00:00Z")));
        // 時刻の無い点も、画面の計算で消えない（点の数・素の行の口と食い違わない）。
        let view = View::from_join(&j);
        assert_eq!(view.len(), j.frame.rows());
        assert_eq!(view.t_ms(1), Some(ms("2026-12-03T00:00:00Z")));
        assert_eq!(view.t_ms(3), None);
        assert_eq!(view.number("0.cost", 3), Some(8.0));
        assert_eq!(j.rows(3, 0), [3]);
        assert!((1..4).all(|t| j.rows(3, t).is_empty()));
        // 結べなかった物は any なので相手の無い鍵が無く、鍵の無い行も無い。
        assert!(
            j.unmatched
                .iter()
                .all(|u| u.keyless == 0.0 && u.partnerless == 0.0)
        );
    }

    #[test]
    fn 時刻を決めた表に時刻の無い点は_ほかの表を並びの初めから見て埋める() {
        // left の 1。1 番目の表の a は時刻が null なので、並びの初めの 0 番目の表の時刻で埋める（2 番目の表ではない）。
        let before = timed(
            "p",
            json!(["a", "b"]),
            json!(["2026-12-02T00:00:00Z", "2026-12-02T00:00:00Z"]),
        );
        let main = timed(
            "q",
            json!(["a", "b"]),
            json!([null, "2026-12-03T00:00:00Z"]),
        );
        let after = timed(
            "r",
            json!(["a", "b"]),
            json!(["2026-12-05T00:00:00Z", "2026-12-05T00:00:00Z"]),
        );
        let j = join(
            &spec(&["p", "q", "r"], Require::Left(1)),
            &[&before, &main, &after],
            open,
        )
        .unwrap();
        assert_eq!(
            times(&j.frame, "1.at"),
            [
                Some(ms("2026-12-02T00:00:00Z")),
                Some(ms("2026-12-03T00:00:00Z"))
            ]
        );
    }

    #[test]
    fn 結んだ表の_as_of_は結ぶ表のいちばん古い時刻で_どれかの表に無ければ無い() {
        let with = |name: &str, as_of: Option<&str>| {
            let mut f = simple(name, json!(["a"]), json!([1]), false);
            f.as_of = as_of.map(Into::into);
            f
        };
        let a = with("cost", Some("2026-12-05T06:00:00.000+09:00"));
        let b = with("n", Some("2026-12-04T22:00:00Z"));
        let j = join(&spec(&["cost", "n"], Require::All), &[&a, &b], open).unwrap();
        // 字はその表の字のまま（+09:00 の 06:00 は UTC の前日 21:00 で、いちばん古い）。
        assert_eq!(
            j.frame.as_of.as_deref(),
            Some("2026-12-05T06:00:00.000+09:00")
        );
        let c = with("n", None);
        let j = join(&spec(&["cost", "n"], Require::All), &[&a, &c], open).unwrap();
        assert_eq!(j.frame.as_of, None);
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
    fn 集めた結びから_表の名を一覧の初めの名で埋めると同じ表を_2_度並べた結びを捨てる() {
        let mut v: Value = serde_json::from_str(ISSUES).unwrap();
        v["hints"]["joined"][0]["tables"] = json!([
            {"source": "tracker"},
            {"source": "tracker", "table": "issues"}
        ]);
        let frame = Frame::parse(&v.to_string()).unwrap();
        assert_eq!(frame.hints.joined.len(), 1);
        // 既定の表は一覧の初めの issues なので、issues を 2 度並べた結び。
        let first = ["issues".to_owned(), "events".to_owned()];
        assert!(gather([&frame], |_| Some(Some(&first[..]))).is_empty());
        // 既定の表が events なら、違う表どうし。
        let other = ["events".to_owned(), "issues".to_owned()];
        assert_eq!(gather([&frame], |_| Some(Some(&other[..]))).len(), 1);
        // 一覧を持たないデータソースは、今のまま（違う表とみなす）。
        assert_eq!(gather([&frame], open).len(), 1);
    }

    #[test]
    fn 集めた結びは_1_つの_frame_の中で食い違った_id_も_ほかの_frame_の同じ_id_もみな捨てる() {
        let base = example_json();
        let mut differ = base.clone();
        differ["require"] = json!("all");
        let mut a: Value = serde_json::from_str(ISSUES).unwrap();
        a["hints"]["joined"] = json!([base.clone(), differ]);
        let mut b: Value = serde_json::from_str(EVENTS).unwrap();
        b["hints"]["joined"] = json!([base.clone()]);
        let a = Frame::parse(&a.to_string()).unwrap();
        let b = Frame::parse(&b.to_string()).unwrap();
        assert!(gather([&a, &b], open).is_empty());
        assert!(gather([&b, &a], open).is_empty());
        // 同じ中身が 1 つの frame に 2 度でも、1 つの結び。
        let mut c: Value = serde_json::from_str(ISSUES).unwrap();
        c["hints"]["joined"] = json!([base.clone(), base]);
        let c = Frame::parse(&c.to_string()).unwrap();
        assert_eq!(gather([&c, &b], open), [example()]);
    }

    #[test]
    fn 集めた結びから_自分の表を含まない結びと知らない表の結びを捨てる() {
        let issues = Frame::parse(ISSUES).unwrap();
        let events = Frame::parse(EVENTS).unwrap();
        // データソース tracker が表の一覧を持ち、その一覧に events が無ければ捨てる。データソースの一覧に無いデータソースでも捨てる。
        let only = ["issues".to_owned()];
        assert!(gather([&issues, &events], |_| Some(Some(&only[..]))).is_empty());
        assert!(gather([&issues, &events], |_| None).is_empty());
        let both = ["issues".to_owned(), "events".to_owned()];
        assert_eq!(gather([&issues], |_| Some(Some(&both[..]))).len(), 1);
        // 自分の項に表の名を書かない結び: frame の表の名と、データソースの表の一覧の初めの名で照らす。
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
