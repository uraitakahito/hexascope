//! 受け渡しの frame（`hexascope/1`。`docs/src/protocol.md`）を読み、確かめて、型のある値にする純な計算と、その値を書く物。
//!
//! データソース（データの持ち主）が返す JSON の frame 1 つを、[`Frame::parse`] で読む。書くのは [`Frame`] の `Serialize`（server の `/api/frame`）。
//! 外に触らず、async でもない。
//! server（データソースに聞く側）と、画面（WebAssembly）の両方が使う。
//!
//! 誤り（[`FrameError`]。そのデータソースだけを「読めない」にする）と、捨てる物を分ける:
//! - 誤り: JSON の object でない・版が `hexascope/1` でない・要る欄の欠け・名の字の誤り・同じ列の名・
//!   時刻の役の列が 2 つ以上・時刻の役の列が `datetime` でない・`unit` と `currency` の両方・正でない `floor`・
//!   0 から 12 の桁でない `decimals`・時刻の列でない `bucket`・読めない `bucket`・`dimension` でない `key`・役に合わない `agg`・
//!   形の崩れた比・無い列か `measure` でない列か自分か比の列を指す比・数の役（`measure`）の列が数の型でない・
//!   `fields` と `values` の数の違い・列の長さの違い・列の型に合わない値。知っている欄の値の JSON の型が違う時も誤り。
//! - 列ごと捨てる（frame は読む）: `type`・`role`・`agg` に知らない語のある列（後の版で足す語）と、捨てた列を指す比の列。知らない語の列は、名と values の長さのほかは見ない。
//!   捨てた列は [`Frame::fields`] にも [`Frame::columns`] にも残さない（列の番号は、残した列の中の位置）。
//! - 捨てる: 知らない欄（後の版で足す欄）と、手がかり（`hints`）のうち、知らない語・無い列・役の合わない列を指す物。
//!   列の `entity` のうち、名の欄でない列・字か整数でない列・形の違う名・同じ名の 2 つ目の物（`entity` だけ）。手がかりの `joined` の
//!   うち、形の悪い結びと、自分の表を含まない結びと、中身の違う同じ `id` の結び（その結びだけ）。
//!   `bucket` の暦の長さ（週・月・年）は、決めるまで受けず、`bucket` の無い列として読む。
use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::de::{self, Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};
use serde_json::value::RawValue;
use serde_json::{Map, Value};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// 受ける版。
pub const PROTOCOL: &str = "hexascope/1";

/// 読んで確かめた frame。列の記述（[`Frame::fields`]）と値（[`Frame::columns`]）は同じ並び。
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// 答えたデータソース。
    pub source: Source,
    /// 表の名（英小文字・数字・`-`）。無ければデータソースの既定の表。
    pub table: Option<String>,
    /// 問いの窓の始め（RFC 3339。データソースがそろえた字のまま）。
    pub from: String,
    /// 問いの窓の終わり（RFC 3339。データソースがそろえた字のまま）。
    pub to: String,
    /// データソースが答えた時刻（RFC 3339）。
    pub as_of: Option<String>,
    /// 列の記述。
    pub fields: Vec<Field>,
    /// 列ごとの値。どの列も同じ長さ。
    pub columns: Vec<Column>,
    /// 次の頁の印。無ければ、これが終わりの頁。
    pub next: Option<String>,
    /// データソースが自分の上限で切ったか。
    pub truncated: bool,
    /// 切った訳の手がかり。
    pub truncated_by: Option<String>,
    /// 見せ方の手がかり（無い列などを捨てた後）。
    pub hints: Hints,
}

/// 行を途中までで切った訳のうち、画面が言い分ける物（[`Frame::truncated_by`] の字 `pages`・`time`・`size`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cut {
    /// 読む頁の上限に当たった。
    Pages,
    /// データソースを読む全体の期限が来た。
    Time,
    /// データソースの頁を継いだ大きさの上限に当たった。
    Size,
}

/// 答えたデータソースの名と、見せる名。
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    /// データソースの名（英小文字・数字・`-`。設定のデータソースの名と同じ）。
    pub name: String,
    /// 見せる名。
    pub title: Text,
}

/// 見せる字の日本語と英語。どちらも無いことがある（無ければ、画面が名などで埋める）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Text {
    /// 日本語。
    pub ja: Option<String>,
    /// 英語。
    pub en: Option<String>,
}

/// 列の型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    /// 時刻（RFC 3339 の字）。
    Datetime,
    /// 字。
    String,
    /// 整数。
    Integer,
    /// 数。
    Number,
}

/// 列の役。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// 時刻（1 つの frame に 1 つまで）。
    Time,
    /// 名の欄（色・カテゴリの軸）。
    Dimension,
    /// 数の欄。
    Measure,
}

/// 束ねる時のまとめ方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agg {
    /// 足す（`measure` の既定）。
    Sum,
    /// 大きい方。
    Max,
    /// 小さい方。
    Min,
    /// 時刻の遅い行の値（`dimension` の既定。時刻の列と、鍵の列も、これにしておく）。
    Latest,
    /// 束ねない数。束ねが起きた点では値を出さない。
    Median,
    /// 束ねた後に、分子 ÷ 分母で出す。番号は [`Frame::fields`] の中の位置。この列は値を持たない。
    Ratio {
        /// 分子の列の番号。
        numerator: usize,
        /// 分母の列の番号。
        denominator: usize,
    },
}

/// 列の記述。
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// 列の id（英字で始まり、英字・数字・`_`）。
    pub name: String,
    /// 型。
    pub kind: FieldType,
    /// 役。
    pub role: Role,
    /// 見せる名。
    pub label: Text,
    /// 1 行の説明。
    pub description: Text,
    /// 用語の項（用語集の項の画面の URL と、見せる host）。受ける形でない URL は捨ててある。
    pub term: Option<Term>,
    /// 値から記録へ結ぶ link の型（4 つまで）。受ける形でない項は捨ててある。
    pub links: Vec<Link>,
    /// 単位（UCUM の字）。
    pub unit: Option<String>,
    /// 金額の通貨（ISO 4217）。`unit` と両方は持たない。
    pub currency: Option<String>,
    /// 既定で log の軸にするか。
    pub log: bool,
    /// log の軸の下の端（正の数。無ければ 1）。
    pub floor: f64,
    /// 点と表の字の小数の桁。無ければ型の既定。
    pub decimals: Option<Decimals>,
    /// 時刻の列を束ねる枠の長さ（ミリ秒。UTC の 1970-01-01 から数える）。時刻の列だけが持つ。
    pub bucket_ms: Option<i64>,
    /// 束ねる時の鍵か（`dimension` の列だけ）。
    pub key: bool,
    /// 列の値が何の鍵か（結びの `on` の名。`dimension` で `string`・`integer` の列だけ。1 つの frame で同じ名は前の列だけ）。
    pub entity: Option<String>,
    /// 画面の欄の選び・絞り・表に出さないか（束ねと結びの鍵には使う。名で重なりうる物の id など）。
    pub hidden: bool,
    /// まとめ方（書かれなければ役の既定）。
    pub agg: Agg,
}

/// 列の用語の項（`term`）。画面は URL を新しい tab で開くだけで、先を読まない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    /// 項の画面の絶対 URL（scheme は小文字の `http` か `https`）。
    pub url: String,
    /// URL の host（と port）。開く前に字で見せる。
    pub host: String,
}

/// 列の値から、その値の記録の画面へ結ぶ link（`links` の項）。画面は、型の置き字に点の値を埋めて新しい tab で開くだけで、先を読まない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// 値を埋める URL の型（`{列の名}` が置き字）。
    pub url: String,
    /// 型の host（と port）。開く前に字で見せる。置き字は host に置けないので、値に依らない。
    pub host: String,
    /// link の名。
    pub label: Text,
    /// link を出さない値の字（置き字のどれかの値が、これと同じなら出さない）。
    pub except: Vec<String>,
}

/// 1 つの列の link の数の上限（越えた分は、並びの後ろから捨てる）。
pub const MAX_LINKS: usize = 4;

/// 1 つの link の、出さない値の字の数の上限（越えれば、その項を捨てる）。
pub const MAX_EXCEPT: usize = 16;

impl Link {
    /// 型の置き字の列の名（型の並びの順。同じ名が 2 度出ることもある）。
    pub fn slots(&self) -> impl Iterator<Item = &str> {
        slots(&self.url).unwrap_or_default().into_iter()
    }

    /// 型の置き字に、点の値（`value` が列の名から返す字。整数の列は [`link_number`] の字）を埋めた URL。
    ///
    /// 値は URL の 1 段として逃がす（英数字と `-` `.` `_` `~` のほかは、UTF-8 の % の形。`/`・`?`・`#`・`%` も）。
    /// 置き字の値が 1 つでも無い・空の字・`.`・`..`（ブラウザが path を詰めて別の所を開く）・`except` の字（逃がす前の字で照らす）なら、
    /// link を出さない（`None`）。埋めた URL にも [`term`] の確かめを掛け、host が型の host と同じ時だけ返す（置き字は host に
    /// 置けないので、値で開く host は替わらない。二重の守り）。
    pub fn fill(&self, value: impl Fn(&str) -> Option<String>) -> Option<String> {
        let mut out = String::with_capacity(self.url.len());
        let mut rest = self.url.as_str();
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            let close = after.find('}')?;
            let v = value(&after[..close])?;
            if v.is_empty() || v == "." || v == ".." || self.except.contains(&v) {
                return None;
            }
            escape(&v, &mut out);
            rest = &after[close + 1..];
        }
        out.push_str(rest);
        (term(&out)?.host == self.host).then_some(out)
    }
}

/// 整数の列の値を、置き字に埋める字にする（小数の無い字。整数でない値・2^53 を越える値は `None`）。
pub fn link_number(n: f64) -> Option<String> {
    const LIMIT: f64 = 9_007_199_254_740_992.0;
    (n.is_finite() && n.fract() == 0.0 && n.abs() <= LIMIT).then(|| format!("{}", n as i64))
}

/// 値を URL の 1 段として逃がす（英数字と `-` `.` `_` `~` のほかは、UTF-8 の % の形）。
fn escape(value: &str, out: &mut String) {
    use fmt::Write as _;
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
}

/// 型の置き字（`{列の名}`）の名を、型の並びの順に取り出す。`{`・`}` が置き字の形でなければ `None`。
fn slots(url: &str) -> Option<Vec<&str>> {
    let mut names = Vec::new();
    let mut rest = url;
    while let Some(i) = rest.find(['{', '}']) {
        if rest[i..].starts_with('}') {
            return None;
        }
        let after = &rest[i + 1..];
        let close = after.find('}')?;
        let name = &after[..close];
        if !field_name(name) {
            return None;
        }
        names.push(name);
        rest = &after[close + 1..];
    }
    Some(names)
}

/// 小数の桁（0 から 12）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decimals {
    /// いつも、この桁。
    Fixed(u8),
    /// `min` 桁から始め、値が小さい間は 2 桁ずつ増やし、`max` 桁で止める（`min` ≤ `max`）。
    Range {
        /// 始めの桁。
        min: u8,
        /// 止める桁。
        max: u8,
    },
}

/// 列ごとの値。値の無い所は `None`。
///
/// 数は、`integer` の列も `number` の列も `f64` で持つ。画面の計算（座標・足し算・比）はみな `f64` で、
/// 整数の列を別に持っても、使う所で `f64` に移すだけになるため。`integer` の列は、読む時に整数の値であることを確かめる
/// （2^53 を超える整数は丸まる。使用量の数はそこまで大きくならない）。
#[derive(Debug, Clone, PartialEq)]
pub enum Column {
    /// 時刻（`datetime`）。UNIX の時刻のミリ秒。
    Time(Vec<Option<i64>>),
    /// 字（`string`）。
    Text(Vec<Option<String>>),
    /// 数（`integer`・`number`）。比の列は、送られた値を捨て、みな `None`。
    Number(Vec<Option<f64>>),
}

impl Column {
    /// 行の数。
    pub fn len(&self) -> usize {
        match self {
            Self::Time(v) => v.len(),
            Self::Text(v) => v.len(),
            Self::Number(v) => v.len(),
        }
    }

    /// 行が無いか。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// 見せ方の手がかり（初めの見え方だけを決める）。無い列・役の合わない列・知らない語は捨ててある。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hints {
    /// 散布図の初めの割り当て（`z` は使わない）。
    pub scatter: Slots,
    /// 空間の初めの割り当て。
    pub space: Slots,
    /// 主の量（隠していない `measure` の列の番号）。
    pub primary: Option<usize>,
    /// 名の欄に結ぶ解説。
    pub explain: Option<Explain>,
    /// 出してよい画面。無ければ両方。
    pub views: Option<Vec<ViewName>>,
    /// 名を付けた結び（形の悪い物と、自分の表を含まない物は捨ててある）。同じ `id` の結びは片づけず、書かれたまま持つ
    /// （ほかの frame の結びと合わせて、[`crate::join::gather`] が 1 度だけ片づける）。
    pub joined: Vec<Joined>,
    /// データソースの表の一覧（並びの初めが既定の表）。書かれていなければ空。形の悪い項と、2 度目の名は捨ててある。
    pub tables: Vec<SourceTable>,
}

/// データソースの表 1 つ（手がかりの `tables` の項）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceTable {
    /// 表の名（frame の `table` と同じ字）。
    pub name: String,
    /// 見せる名。
    pub label: Text,
}

impl SourceTable {
    /// 表 1 つの JSON（手がかりの `tables` と `/api/sources` の `tables` の項の形。見せる名は、在る言語だけ。無ければ書かない）。
    pub fn json(&self) -> Value {
        let mut item = serde_json::json!({"name": self.name});
        if !self.label.is_empty() {
            item["label"] = serde_json::json!(TextOut(&self.label));
        }
        item
    }
}

/// 画面の割り当ての場所ごとの、列の番号。`size` は `measure` の列だけ。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Slots {
    /// 横。
    pub x: Option<usize>,
    /// 縦。
    pub y: Option<usize>,
    /// 奥（空間だけ）。
    pub z: Option<usize>,
    /// 色。
    pub color: Option<usize>,
    /// 大きさ。
    pub size: Option<usize>,
}

/// 名の欄（`dimension` の列）に結ぶ解説。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explain {
    /// 名の欄の列の番号。
    pub field: usize,
    /// 解説の JSON の URL（データソースが書いたまま）。
    pub docs: String,
}

impl Explain {
    /// 解説の URL が、hexascope の設定で許した URL と同じか（字がそのまま同じ時だけ。設定が無ければ使わない）。
    pub fn allowed(&self, configured: Option<&str>) -> bool {
        configured == Some(self.docs.as_str())
    }
}

/// 名を付けた結び（手がかりの `joined` の 1 つ）。形は確かめてある。結ぶ計算は [`crate::join`]。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    /// 結びの id（英小文字で始まり、英小文字・数字・`-`）。
    pub id: String,
    /// 見せる名。
    pub label: Text,
    /// 結ぶ表の並び（2 つ以上。同じ表は 2 度並ばない）。
    pub tables: Vec<JoinTable>,
    /// 結ぶ鍵の `entity` の名。
    pub on: String,
    /// どの鍵を点にするか。
    pub require: Require,
}

/// 結ぶ表の 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinTable {
    /// データソースの名。
    pub source: String,
    /// 表の名。無ければ、そのデータソースの既定の表。
    pub table: Option<String>,
    /// 期間の絞りの列の名（その表の `datetime` の列。在るかは結ぶ時に見る）。
    pub within: Option<String>,
}

/// どの鍵を点にするか（結びの `require`）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Require {
    /// どの表にも在る鍵だけ（無ければ、これ）。
    #[default]
    All,
    /// どれかの表に在る鍵。
    Any,
    /// `tables` の n 番目の表に在る鍵をみな残す。
    Left(usize),
}

impl JoinTable {
    /// この項が、データソース `source` の表 `table`（frame の `table`）を指すか。表の名は字で照らす。どちらも無ければ既定の表どうしで
    /// 等しい。片方だけ無ければ、データソースの表の一覧 `tables` の初めの名で埋めて照らし、一覧が無ければ違う表とする。
    pub fn names(&self, source: &str, table: Option<&str>, tables: Option<&[String]>) -> bool {
        if self.source != source {
            return false;
        }
        let first = || tables.and_then(|list| list.first()).map(String::as_str);
        match (self.table.as_deref(), table) {
            (None, None) => true,
            (Some(a), Some(b)) => a == b,
            (Some(a), None) | (None, Some(a)) => first() == Some(a),
        }
    }
}

impl Joined {
    /// 表の名を書かない項を、データソースの表の一覧の初めの名で埋めると、同じ表が 2 度並ぶか（一覧を持たないデータソースの、表の名を書かない
    /// 項は、ほかの項と違う表とみなす）。`tables_of` は [`Joined::known`] と同じ。
    pub fn repeated<'a>(&self, tables_of: impl Fn(&str) -> Option<Option<&'a [String]>>) -> bool {
        let names: Vec<(&str, Option<&str>)> = self
            .tables
            .iter()
            .map(|t| {
                let first = || {
                    tables_of(&t.source)
                        .flatten()
                        .and_then(|list| list.first())
                        .map(String::as_str)
                };
                (t.source.as_str(), t.table.as_deref().or_else(first))
            })
            .collect();
        names
            .iter()
            .enumerate()
            .any(|(i, a)| names[..i].contains(a))
    }

    /// 結びの表がみな、hexascope の知っている表か。`tables_of(データソースの名)` は、データソースの一覧に無いデータソースなら `None`、在れば
    /// そのデータソースの表の一覧（`/api/sources` の `tables`。一覧を持たないデータソースなら `None`）。一覧を持つデータソースの既定の表（`table` を
    /// 書かない項）は、一覧の初めの表なので、知っている表とする。
    pub fn known<'a>(&self, tables_of: impl Fn(&str) -> Option<Option<&'a [String]>>) -> bool {
        self.tables.iter().all(|t| match tables_of(&t.source) {
            None => false,
            Some(None) => true,
            Some(Some(list)) => match &t.table {
                None => !list.is_empty(),
                Some(name) => list.contains(name),
            },
        })
    }
}

/// 出してよい画面の名。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewName {
    /// 散布図。
    Scatter,
    /// 空間。
    Space,
}

/// frame を読めない訳。どれも、そのデータソースだけを「読めない」にする。`at` は欄の在り処（`fields[2].log` など）、`field` は列の名。
#[derive(Debug, Clone, PartialEq)]
pub enum FrameError {
    /// JSON として読めない。
    Json(String),
    /// 頭が JSON の object でない。
    NotObject,
    /// 版が `hexascope/1` でない（見えた版。無ければ `None`）。
    Protocol(Option<String>),
    /// 要る欄が無い。
    Missing(String),
    /// 知っている欄の値の JSON の型が違う。
    Type {
        /// 欄の在り処。
        at: String,
        /// 欲しい型。
        want: &'static str,
    },
    /// RFC 3339 の時刻として読めない。
    Timestamp {
        /// 欄の在り処。
        at: String,
        /// 見えた字。
        value: String,
    },
    /// データソース・表の名が、英小文字・数字・`-` でない。
    Slug {
        /// 欄の在り処。
        at: String,
        /// 見えた字。
        value: String,
    },
    /// 列の名が、英字で始まる英字・数字・`_` でない。
    FieldName(String),
    /// 同じ名の列が 2 つある。
    DuplicateField(String),
    /// 時刻の役の列が 2 つ目（その列の名）。
    SecondTime(String),
    /// 時刻の役の列が `datetime` でない。
    TimeNotDatetime(String),
    /// 数の役の列が `integer`・`number` でない。
    MeasureNotNumber(String),
    /// `unit` と `currency` の両方がある。
    UnitAndCurrency(String),
    /// `floor` が正の数でない。
    Floor(String),
    /// `decimals` が 0 から 12 の桁でないか、`min` が `max` より大きい。
    Decimals(String),
    /// 時刻の列でない列に `bucket` がある。
    BucketNotTime(String),
    /// `bucket` を長さとして読めない。
    Bucket {
        /// 列の名。
        field: String,
        /// 見えた字。
        value: String,
    },
    /// `dimension` でない列に、真の `key` がある。
    KeyNotDimension(String),
    /// `agg` の形が崩れている（字でも object でもない・比が 2 つの名の並びでない）。
    BadAgg(String),
    /// `agg` が、列の役に使えない。
    AggRole {
        /// 列の名。
        field: String,
        /// まとめ方の名。
        agg: &'static str,
    },
    /// 比の分子・分母が、無い列か、`measure` でない列か、自分か、比の列を指す。
    Ratio {
        /// 比の列の名。
        field: String,
        /// 指した列の名。
        to: String,
    },
    /// `fields` と `values` の数が違う。
    Count {
        /// 列の記述の数。
        fields: usize,
        /// 値の配列の数。
        values: usize,
    },
    /// 列の長さが、初めの列と違う。
    Length {
        /// 列の名。
        field: String,
        /// その列の長さ。
        len: usize,
        /// 初めの列の長さ。
        want: usize,
    },
    /// 値が、列の型に合わない。
    Value {
        /// 列の名。
        field: String,
        /// 行の番号（0 から）。
        row: usize,
        /// 欲しい値。
        want: &'static str,
    },
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "JSON として読めない: {e}"),
            Self::NotObject => write!(f, "frame が JSON の object でない"),
            Self::Protocol(Some(seen)) => {
                write!(f, "受けない版の frame（{seen}。受けるのは {PROTOCOL}）")
            }
            Self::Protocol(None) => write!(f, "frame に版（protocol）が無い"),
            Self::Missing(at) => write!(f, "要る欄 {at} が無い"),
            Self::Type { at, want } => write!(f, "{at} の値の型が違う（要るのは {want}）"),
            Self::Timestamp { at, value } => write!(f, "{at} が RFC 3339 の時刻でない: {value}"),
            Self::Slug { at, value } => {
                write!(f, "{at} が英小文字・数字・- の名でない: {value:?}")
            }
            Self::FieldName(name) => {
                write!(
                    f,
                    "列の名が、英字で始まる英字・数字・_ の字でない: {name:?}"
                )
            }
            Self::DuplicateField(name) => write!(f, "同じ名の列が 2 つある: {name}"),
            Self::SecondTime(name) => write!(f, "時刻の役の列が 2 つある（2 つ目は {name}）"),
            Self::TimeNotDatetime(name) => write!(f, "時刻の役の列 {name} が datetime でない"),
            Self::MeasureNotNumber(name) => {
                write!(f, "数の役の列 {name} が integer・number でない")
            }
            Self::UnitAndCurrency(name) => write!(f, "列 {name} に unit と currency の両方がある"),
            Self::Floor(name) => write!(f, "列 {name} の floor が正の数でない"),
            Self::Decimals(name) => write!(f, "列 {name} の decimals が 0 から 12 の桁でない"),
            Self::BucketNotTime(name) => write!(f, "時刻の役でない列 {name} に bucket がある"),
            Self::Bucket { field, value } => {
                write!(f, "列 {field} の bucket を長さとして読めない: {value:?}")
            }
            Self::KeyNotDimension(name) => {
                write!(f, "名の項目でない列 {name} が鍵（key）になっている")
            }
            Self::BadAgg(name) => write!(f, "列 {name} の agg の形が崩れている"),
            Self::AggRole { field, agg } => {
                write!(f, "列 {field} の役に、まとめ方 {agg} は使えない")
            }
            Self::Ratio { field, to } => write!(
                f,
                "比の列 {field} が、比にできない列を指す: {to}（数の役の、比でない、ほかの列だけを指せる）"
            ),
            Self::Count { fields, values } => {
                write!(f, "列の記述が {fields} つなのに、値の列が {values} つある")
            }
            Self::Length { field, len, want } => {
                write!(
                    f,
                    "列 {field} の長さ {len} が、ほかの列の長さ {want} と違う"
                )
            }
            Self::Value { field, row, want } => {
                write!(
                    f,
                    "列 {field} の {row} 行目の値の型が違う（要るのは {want}）"
                )
            }
        }
    }
}

impl std::error::Error for FrameError {}

impl Frame {
    /// 答えの本文（JSON）を読み、確かめる。
    ///
    /// 値の列（`values`）は、JSON の木（[`Value`]）にせず、本文の字のまま列ごとに読む（行の多い frame でも、
    /// 一時に持つのは読んでいる値 1 つ分。木にすると、本文の数倍の memory を持つ）。
    pub fn parse(body: &str) -> Result<Self, FrameError> {
        let Ok(Top { rest: top, values }) = serde_json::from_str::<Top>(body) else {
            // 誤りの字は、今までどおり木に読んだ時の物（JSON でない・object でない）。
            return Err(match serde_json::from_str::<Value>(body) {
                Err(e) => FrameError::Json(e.to_string()),
                Ok(_) => FrameError::NotObject,
            });
        };
        match get(&top, "protocol") {
            Some(Value::String(seen)) if seen == PROTOCOL => {}
            Some(Value::String(seen)) => return Err(FrameError::Protocol(Some(seen.clone()))),
            Some(seen) => return Err(FrameError::Protocol(Some(seen.to_string()))),
            None => return Err(FrameError::Protocol(None)),
        }

        let source = object(&top, "source", "source")?
            .ok_or_else(|| FrameError::Missing("source".into()))?;
        let name = required(source, "name", "source.name")?;
        if !slug(&name) {
            return Err(FrameError::Slug {
                at: "source.name".into(),
                value: name,
            });
        }
        let title = text(source, "title", "source.title")?;
        let table = string(&top, "table", "table")?;
        if let Some(table) = &table
            && !slug(table)
        {
            return Err(FrameError::Slug {
                at: "table".into(),
                value: table.clone(),
            });
        }
        let from = required(&top, "from", "from")?;
        let to = required(&top, "to", "to")?;
        let as_of = string(&top, "asOf", "asOf")?;
        for (at, value) in [
            ("from", Some(&from)),
            ("to", Some(&to)),
            ("asOf", as_of.as_ref()),
        ] {
            if let Some(value) = value {
                timestamp(value).ok_or_else(|| FrameError::Timestamp {
                    at: at.into(),
                    value: value.clone(),
                })?;
            }
        }

        let fields = array(&top, "fields")?;
        let values = match values.map(RawValue::get) {
            None | Some("null") => return Err(FrameError::Missing("values".into())),
            Some(text) => {
                serde_json::from_str::<Vec<&RawValue>>(text).map_err(|_| FrameError::Type {
                    at: "values".into(),
                    want: "配列",
                })?
            }
        };
        let drafts = drafts(fields)?;
        if drafts.len() != values.len() {
            return Err(FrameError::Count {
                fields: drafts.len(),
                values: values.len(),
            });
        }
        // 列ごとの値の数（値は読まずに数える）。
        let mut lists: Vec<(&RawValue, usize)> = Vec::with_capacity(values.len());
        for (i, (draft, list)) in drafts.iter().zip(values).enumerate() {
            let Ok(Count(len)) = serde_json::from_str(list.get()) else {
                return Err(FrameError::Type {
                    at: format!("values[{i}]"),
                    want: "配列",
                });
            };
            if let Some(&(_, first)) = lists.first()
                && len != first
            {
                return Err(FrameError::Length {
                    field: draft.field.name.clone(),
                    len,
                    want: first,
                });
            }
            lists.push((list, len));
        }
        let (mut fields, kept) = resolve(drafts)?;
        // 同じ entity の列が 2 つ以上なら、前の列だけを鍵にする。
        let mut entities = HashSet::new();
        for field in &mut fields {
            if field
                .entity
                .as_ref()
                .is_some_and(|e| !entities.insert(e.clone()))
            {
                field.entity = None;
            }
        }
        // link の置き字は、残した列のうち名の欄（dimension）の字か整数の列だけ（隠した列も）。量の列は、束ねた点では足した数などに
        // なり、記録の id にならないので受けない。ほかの列を置き字にした項は捨て、4 つまで残す。
        let kinds: HashMap<String, FieldType> = fields
            .iter()
            .filter(|field| field.role == Role::Dimension)
            .map(|field| (field.name.clone(), field.kind))
            .collect();
        for field in &mut fields {
            field.links.retain(|link| {
                link.slots().all(|name| {
                    matches!(
                        kinds.get(name),
                        Some(FieldType::String | FieldType::Integer)
                    )
                })
            });
            field.links.truncate(MAX_LINKS);
        }
        let columns = fields
            .iter()
            .zip(kept.iter().map(|&i| lists[i]))
            .map(|(field, (list, len))| column(field, list, len))
            .collect::<Result<Vec<_>, _>>()?;
        let hints = hints(top.get("hints"), &fields, &name, table.as_deref());

        Ok(Self {
            source: Source { name, title },
            table,
            from,
            to,
            as_of,
            fields,
            columns,
            next: string(&top, "next", "next")?,
            truncated: boolean(&top, "truncated", "truncated")?,
            truncated_by: string(&top, "truncatedBy", "truncatedBy")?,
            hints,
        })
    }

    /// 名の列の番号。
    pub fn index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|field| field.name == name)
    }

    /// 行の数（どの列も同じ）。
    pub fn rows(&self) -> usize {
        self.columns.first().map_or(0, Column::len)
    }

    /// 受け渡しの JSON の値にする（[`Serialize`] で書いた物。object の欄の並びは serde_json の `Map` の並び）。
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

/// 受け渡しの JSON（`docs/src/protocol.md` の形）に書く。[`Frame::parse`] で読み戻すと、同じ frame になる。
///
/// - 列は値の配列（列ごと）。時刻は UTC のミリ秒の RFC 3339（`2026-12-04T10:03:00.000Z`）、数は JSON の数（小数の無い値は
///   小数点を付けない）、無い値は `null`。比の列は、みな `null`。
/// - 無い任意の欄（`table`・`asOf`・`truncatedBy`・空の見せる字・空の手がかり）は書かない。`next` は `null` でも書く。
/// - 列の記述は、既定と同じ欄（偽の `log`・`key`・`hidden`、1 の `floor`、役の既定の `agg`）を書かない。
/// - `bucket` は日・時・分・秒の長さ（`PT10M`・`P1DT2H`）。秒で割り切れない長さは書けないので書かない（[`length`] は秒までしか読まない）。
///
/// 値を 1 度 [`Value`] の木にせず、そのまま書き出す（行の多い frame でも、JSON の木の分の memory を持たない）。
impl Serialize for Frame {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("protocol", PROTOCOL)?;
        map.serialize_entry("source", &SourceOut(&self.source))?;
        if let Some(table) = &self.table {
            map.serialize_entry("table", table)?;
        }
        map.serialize_entry("from", &self.from)?;
        map.serialize_entry("to", &self.to)?;
        if let Some(as_of) = &self.as_of {
            map.serialize_entry("asOf", as_of)?;
        }
        map.serialize_entry("fields", &FieldsOut(&self.fields))?;
        map.serialize_entry("values", &ValuesOut(self))?;
        map.serialize_entry("next", &self.next)?;
        map.serialize_entry("truncated", &self.truncated)?;
        if let Some(by) = &self.truncated_by {
            map.serialize_entry("truncatedBy", by)?;
        }
        if self.hints != Hints::default() {
            map.serialize_entry("hints", &HintsOut(&self.hints, &self.fields))?;
        }
        map.end()
    }
}

/// 書くデータソース。
struct SourceOut<'a>(&'a Source);

impl Serialize for SourceOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("name", &self.0.name)?;
        if !self.0.title.is_empty() {
            map.serialize_entry("title", &TextOut(&self.0.title))?;
        }
        map.end()
    }
}

impl Text {
    /// 日本語も英語も無いか。
    pub fn is_empty(&self) -> bool {
        self.ja.is_none() && self.en.is_none()
    }
}

/// 書く見せる字（在る言語だけ）。
struct TextOut<'a>(&'a Text);

impl Serialize for TextOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        if let Some(ja) = &self.0.ja {
            map.serialize_entry("ja", ja)?;
        }
        if let Some(en) = &self.0.en {
            map.serialize_entry("en", en)?;
        }
        map.end()
    }
}

/// 書く列の記述（比の列の番号を名にするので、ほかの列も持つ）。
struct FieldsOut<'a>(&'a [Field]);

impl Serialize for FieldsOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
        for field in self.0 {
            seq.serialize_element(&FieldOut(field, self.0))?;
        }
        seq.end()
    }
}

struct FieldOut<'a>(&'a Field, &'a [Field]);

impl Serialize for FieldOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (field, fields) = (self.0, self.1);
        let name = |i: usize| fields.get(i).map(|f| f.name.as_str());
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("name", &field.name)?;
        let kind = match field.kind {
            FieldType::Datetime => "datetime",
            FieldType::String => "string",
            FieldType::Integer => "integer",
            FieldType::Number => "number",
        };
        map.serialize_entry("type", kind)?;
        let role = match field.role {
            Role::Time => "time",
            Role::Dimension => "dimension",
            Role::Measure => "measure",
        };
        map.serialize_entry("role", role)?;
        if !field.label.is_empty() {
            map.serialize_entry("label", &TextOut(&field.label))?;
        }
        if !field.description.is_empty() {
            map.serialize_entry("description", &TextOut(&field.description))?;
        }
        if let Some(term) = &field.term {
            map.serialize_entry("term", &term.url)?;
        }
        if !field.links.is_empty() {
            let links: Vec<Value> = field
                .links
                .iter()
                .map(|link| {
                    let mut item = Map::new();
                    item.insert("url".into(), Value::String(link.url.clone()));
                    if !link.label.is_empty() {
                        let label =
                            serde_json::to_value(TextOut(&link.label)).unwrap_or(Value::Null);
                        item.insert("label".into(), label);
                    }
                    if !link.except.is_empty() {
                        item.insert("except".into(), serde_json::json!(link.except));
                    }
                    Value::Object(item)
                })
                .collect();
            map.serialize_entry("links", &links)?;
        }
        if let Some(unit) = &field.unit {
            map.serialize_entry("unit", unit)?;
        }
        if let Some(currency) = &field.currency {
            map.serialize_entry("currency", currency)?;
        }
        match field.agg {
            Agg::Ratio {
                numerator,
                denominator,
            } => {
                let pair = [name(numerator), name(denominator)];
                map.serialize_entry("agg", &serde_json::json!({ "ratio": pair }))?;
            }
            // 役の既定（`measure` は足す、ほかは遅い行）は書かない。
            Agg::Sum if field.role == Role::Measure => {}
            Agg::Latest if field.role != Role::Measure => {}
            agg => {
                let word = match agg {
                    Agg::Sum => "sum",
                    Agg::Max => "max",
                    Agg::Min => "min",
                    Agg::Latest => "latest",
                    Agg::Median => "median",
                    Agg::Ratio { .. } => unreachable!("比は上で書いた"),
                };
                map.serialize_entry("agg", word)?;
            }
        }
        if field.log {
            map.serialize_entry("log", &true)?;
        }
        if field.floor != 1.0 {
            map.serialize_entry("floor", &field.floor)?;
        }
        match field.decimals {
            None => {}
            Some(Decimals::Fixed(n)) => map.serialize_entry("decimals", &n)?,
            Some(Decimals::Range { min, max }) => {
                map.serialize_entry("decimals", &serde_json::json!({"min": min, "max": max}))?;
            }
        }
        if let Some(bucket) = field.bucket_ms.and_then(iso_length) {
            map.serialize_entry("bucket", &bucket)?;
        }
        if field.key {
            map.serialize_entry("key", &true)?;
        }
        if let Some(entity) = &field.entity {
            map.serialize_entry("entity", entity)?;
        }
        if field.hidden {
            map.serialize_entry("hidden", &true)?;
        }
        map.end()
    }
}

/// ミリ秒の長さを、ISO 8601 の日・時・分・秒の字にする（[`length`] が読む形）。正でない長さと、秒で割り切れない長さは書けない。
fn iso_length(ms: i64) -> Option<String> {
    if ms <= 0 || ms % 1000 != 0 {
        return None;
    }
    let s = ms / 1000;
    let (days, hours, minutes, seconds) = (s / 86_400, s % 86_400 / 3600, s % 3600 / 60, s % 60);
    let mut out = String::from("P");
    if days > 0 {
        out += &format!("{days}D");
    }
    if hours + minutes + seconds > 0 {
        out.push('T');
        for (n, unit) in [(hours, 'H'), (minutes, 'M'), (seconds, 'S')] {
            if n > 0 {
                out += &format!("{n}{unit}");
            }
        }
    }
    Some(out)
}

/// 書く値（列ごとの配列）。
struct ValuesOut<'a>(&'a Frame);

impl Serialize for ValuesOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let frame = self.0;
        let mut seq = serializer.serialize_seq(Some(frame.columns.len()))?;
        for (field, column) in frame.fields.iter().zip(&frame.columns) {
            seq.serialize_element(&ColumnOut(field, column))?;
        }
        seq.end()
    }
}

struct ColumnOut<'a>(&'a Field, &'a Column);

impl Serialize for ColumnOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (field, column) = (self.0, self.1);
        let mut seq = serializer.serialize_seq(Some(column.len()))?;
        match column {
            Column::Time(values) => {
                for value in values {
                    seq.serialize_element(&value.and_then(datetime))?;
                }
            }
            Column::Text(values) => {
                for value in values {
                    seq.serialize_element(value)?;
                }
            }
            // 比の列は値を持たない。
            Column::Number(values) if matches!(field.agg, Agg::Ratio { .. }) => {
                for _ in values {
                    seq.serialize_element(&())?;
                }
            }
            Column::Number(values) => {
                for value in values {
                    seq.serialize_element(&value.map(NumberOut))?;
                }
            }
        }
        seq.end()
    }
}

/// 書く数。小数の無い値は、小数点を付けない（整数の列を `1200.0` でなく `1200` と書く。f64 が整数を正しく持てる幅の内だけ）。
/// 有限でない数は `null`。
struct NumberOut(f64);

impl Serialize for NumberOut {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        const EXACT: f64 = 9_007_199_254_740_992.0; // 2^53
        let n = self.0;
        if !n.is_finite() {
            serializer.serialize_unit()
        } else if n.fract() == 0.0 && n.abs() < EXACT {
            serializer.serialize_i64(n as i64)
        } else {
            serializer.serialize_f64(n)
        }
    }
}

/// UNIX の時刻のミリ秒を、UTC のミリ秒の RFC 3339 の字にする。年が 0 から 9999 に収まらなければ無い。
fn datetime(ms: i64) -> Option<String> {
    let t = OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).ok()?;
    let year = t.year();
    (0..=9999).contains(&year).then(|| {
        format!(
            "{year:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
            u8::from(t.month()),
            t.day(),
            t.hour(),
            t.minute(),
            t.second(),
            t.millisecond()
        )
    })
}

/// 書く手がかり（列の番号を名にする）。
struct HintsOut<'a>(&'a Hints, &'a [Field]);

impl Serialize for HintsOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (hints, fields) = (self.0, self.1);
        let name = |i: Option<usize>| i.and_then(|i| fields.get(i)).map(|f| f.name.as_str());
        let mut map = serializer.serialize_map(None)?;
        let slots = |slots: &Slots| {
            [
                ("x", slots.x),
                ("y", slots.y),
                ("z", slots.z),
                ("color", slots.color),
                ("size", slots.size),
            ]
            .into_iter()
            .filter_map(|(slot, i)| Some((slot, name(i)?)))
            .collect::<Vec<_>>()
        };
        let mut defaults = Vec::new();
        for (screen, chosen) in [("scatter", &hints.scatter), ("space", &hints.space)] {
            let chosen = slots(chosen);
            if !chosen.is_empty() {
                defaults.push((screen, SlotsOut(chosen)));
            }
        }
        if !defaults.is_empty() {
            map.serialize_entry("defaults", &DefaultsOut(defaults))?;
        }
        if let Some(primary) = name(hints.primary) {
            map.serialize_entry("primary", primary)?;
        }
        if let Some(explain) = &hints.explain
            && let Some(field) = name(Some(explain.field))
        {
            map.serialize_entry(
                "explain",
                &serde_json::json!({"field": field, "docs": explain.docs}),
            )?;
        }
        if let Some(views) = &hints.views {
            let views: Vec<&str> = views
                .iter()
                .map(|view| match view {
                    ViewName::Scatter => "scatter",
                    ViewName::Space => "space",
                })
                .collect();
            map.serialize_entry("views", &views)?;
        }
        if !hints.joined.is_empty() {
            let joined: Vec<Value> = hints.joined.iter().map(joined_json).collect();
            map.serialize_entry("joined", &joined)?;
        }
        if !hints.tables.is_empty() {
            let tables: Vec<Value> = hints.tables.iter().map(SourceTable::json).collect();
            map.serialize_entry("tables", &tables)?;
        }
        map.end()
    }
}

/// 結び 1 つの JSON（既定の `require` の `all` と、無い任意の欄は書かない）。
fn joined_json(joined: &Joined) -> Value {
    let mut obj = Map::new();
    obj.insert("id".into(), joined.id.clone().into());
    if !joined.label.is_empty() {
        obj.insert(
            "label".into(),
            serde_json::to_value(TextOut(&joined.label)).unwrap_or_default(),
        );
    }
    let tables: Vec<Value> = joined
        .tables
        .iter()
        .map(|t| {
            let mut item = Map::new();
            item.insert("source".into(), t.source.clone().into());
            if let Some(table) = &t.table {
                item.insert("table".into(), table.clone().into());
            }
            if let Some(within) = &t.within {
                item.insert("within".into(), within.clone().into());
            }
            Value::Object(item)
        })
        .collect();
    obj.insert("tables".into(), tables.into());
    obj.insert("on".into(), joined.on.clone().into());
    match joined.require {
        Require::All => {}
        Require::Any => {
            obj.insert("require".into(), "any".into());
        }
        Require::Left(n) => {
            obj.insert("require".into(), serde_json::json!({ "left": n }));
        }
    }
    Value::Object(obj)
}

/// 画面ごとの初めの割り当て（`x`・`y`・`z`・`color`・`size` の順）。
struct DefaultsOut<'a>(Vec<(&'static str, SlotsOut<'a>)>);

impl Serialize for DefaultsOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (screen, slots) in &self.0 {
            map.serialize_entry(screen, slots)?;
        }
        map.end()
    }
}

/// 割り当ての場所と列の名（入れた順に書く）。
struct SlotsOut<'a>(Vec<(&'static str, &'a str)>);

impl Serialize for SlotsOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (slot, name) in &self.0 {
            map.serialize_entry(slot, name)?;
        }
        map.end()
    }
}

/// 読めた ISO 8601 の長さ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    /// 決まった長さ（日・時・分・秒だけ。ミリ秒）。
    Fixed(i64),
    /// 暦の長さ（年・月・週を含む）。今は受けない。
    Calendar,
}

/// ISO 8601 の長さ（`PnYnMnWnDTnHnMnS` の整数だけ）を読む。字の崩れた物と、0 の長さは読めない（`None`）。
pub fn length(text: &str) -> Option<Length> {
    let rest = text.strip_prefix('P')?;
    let (date, time) = match rest.split_once('T') {
        Some((date, time)) => (date, Some(time)),
        None => (rest, None),
    };
    let date = parts(date, &['Y', 'M', 'W', 'D'])?;
    let time = match time {
        Some(time) => parts(time, &['H', 'M', 'S']).filter(|p| p.iter().any(Option::is_some))?,
        None => vec![None; 3],
    };
    if date.iter().chain(&time).all(Option::is_none) {
        return None;
    }
    // 暦の長さも、みな 0 なら、0 の長さと同じく読まない。
    if date[..3].iter().any(Option::is_some) {
        let zero = date.iter().chain(&time).all(|n| n.unwrap_or(0) == 0);
        return (!zero).then_some(Length::Calendar);
    }
    let ms = [
        (date[3], 86_400_000),
        (time[0], 3_600_000),
        (time[1], 60_000),
        (time[2], 1000),
    ]
    .into_iter()
    .try_fold(0_i64, |sum, (n, unit)| {
        sum.checked_add(n.unwrap_or(0).checked_mul(unit)?)
    })?;
    (ms > 0).then_some(Length::Fixed(ms))
}

/// 長さの日付か時刻の側（`1D`・`2H30M` など）を、単位ごとの数にする。単位は `units` の順にしか並べない。
fn parts(text: &str, units: &[char]) -> Option<Vec<Option<i64>>> {
    let mut found = vec![None; units.len()];
    let mut from = 0;
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| !c.is_ascii_digit())
            .filter(|&end| end > 0)?;
        let n = rest[..end].parse().ok()?;
        let unit = rest[end..].chars().next()?;
        let k = from + units[from..].iter().position(|&u| u == unit)?;
        found[k] = Some(n);
        from = k + 1;
        rest = &rest[end + unit.len_utf8()..];
    }
    Some(found)
}

type Object = Map<String, Value>;

/// 列の記述を読んだ途中の物（比の名を番号にする前）。
struct Draft {
    field: Field,
    /// 比の分子と分母の名。
    ratio: Option<(String, String)>,
    /// `type`・`role`・`agg` の語をみな知っているか（知らなければ、列ごと捨てる）。
    known: bool,
}

/// `agg` の語。
enum AggWord {
    Absent,
    Named(&'static str, Agg),
    Ratio(String, String),
    Unknown,
}

/// 列の記述をみな読み、1 つずつ確かめる。
fn drafts(fields: &[Value]) -> Result<Vec<Draft>, FrameError> {
    let mut names = HashSet::new();
    let mut time = false;
    let mut drafts = Vec::with_capacity(fields.len());
    for (i, value) in fields.iter().enumerate() {
        let at = format!("fields[{i}]");
        let Value::Object(obj) = value else {
            return Err(FrameError::Type { at, want: "object" });
        };
        let name = required(obj, "name", &format!("{at}.name"))?;
        if !field_name(&name) {
            return Err(FrameError::FieldName(name));
        }
        if !names.insert(name.clone()) {
            return Err(FrameError::DuplicateField(name));
        }
        let kind = match required(obj, "type", &format!("{at}.type"))?.as_str() {
            "datetime" => Some(FieldType::Datetime),
            "string" => Some(FieldType::String),
            "integer" => Some(FieldType::Integer),
            "number" => Some(FieldType::Number),
            _ => None,
        };
        let role = match required(obj, "role", &format!("{at}.role"))?.as_str() {
            "time" => Some(Role::Time),
            "dimension" => Some(Role::Dimension),
            "measure" => Some(Role::Measure),
            _ => None,
        };
        // 知らない語のある列は、ほかの欄を見ずに捨てる（後の版の語の列は、ほかの欄の意味も違いうる）。
        let (Some(kind), Some(role)) = (kind, role) else {
            drafts.push(Draft::dropped(name));
            continue;
        };
        let agg = agg_word(get(obj, "agg"), &name)?;
        if matches!(agg, AggWord::Unknown) {
            drafts.push(Draft::dropped(name));
            continue;
        }
        let unit = string(obj, "unit", &format!("{at}.unit"))?;
        let currency = string(obj, "currency", &format!("{at}.currency"))?;
        if unit.is_some() && currency.is_some() {
            return Err(FrameError::UnitAndCurrency(name));
        }
        let floor = match get(obj, "floor") {
            None => 1.0,
            Some(Value::Number(n)) => n
                .as_f64()
                .filter(|f| f.is_finite() && *f > 0.0)
                .ok_or_else(|| FrameError::Floor(name.clone()))?,
            Some(_) => {
                return Err(FrameError::Type {
                    at: format!("{at}.floor"),
                    want: "数",
                });
            }
        };
        let decimals = match get(obj, "decimals") {
            None => None,
            Some(value) => Some(decimals(value).ok_or_else(|| FrameError::Decimals(name.clone()))?),
        };
        let log = boolean(obj, "log", &format!("{at}.log"))?;
        let key = boolean(obj, "key", &format!("{at}.key"))?;
        let hidden = boolean(obj, "hidden", &format!("{at}.hidden"))?;
        let bucket = string(obj, "bucket", &format!("{at}.bucket"))?;
        let label = text(obj, "label", &format!("{at}.label"))?;
        let description = text(obj, "description", &format!("{at}.description"))?;
        let term = string(obj, "term", &format!("{at}.term"))?.and_then(|url| term(&url));
        // 値からの link。形の悪い項は、その項だけを捨てる（置き字の列は、列をみな読んだ後に [`Frame::parse`] が照らす）。
        let links = match get(obj, "links") {
            None => Vec::new(),
            Some(Value::Array(items)) => items.iter().filter_map(link).collect(),
            Some(_) => {
                return Err(FrameError::Type {
                    at: format!("{at}.links"),
                    want: "配列",
                });
            }
        };
        // 何の鍵か。名の欄で、字か整数の列の、形の合う名だけ（ほかは entity だけを捨てる）。
        let entity = match get(obj, "entity") {
            Some(Value::String(e))
                if entity_name(e)
                    && role == Role::Dimension
                    && matches!(kind, FieldType::String | FieldType::Integer) =>
            {
                Some(e.clone())
            }
            _ => None,
        };
        match role {
            Role::Time if time => return Err(FrameError::SecondTime(name)),
            Role::Time if kind != FieldType::Datetime => {
                return Err(FrameError::TimeNotDatetime(name));
            }
            Role::Time => time = true,
            Role::Measure if !matches!(kind, FieldType::Integer | FieldType::Number) => {
                return Err(FrameError::MeasureNotNumber(name));
            }
            _ => {}
        }
        let bucket_ms = match bucket {
            None => None,
            Some(_) if role != Role::Time => return Err(FrameError::BucketNotTime(name)),
            Some(value) => match length(&value) {
                Some(Length::Fixed(ms)) => Some(ms),
                Some(Length::Calendar) => None,
                None => return Err(FrameError::Bucket { field: name, value }),
            },
        };
        if key && role != Role::Dimension {
            return Err(FrameError::KeyNotDimension(name));
        }
        let (agg, ratio) = match (agg, role) {
            (AggWord::Absent, Role::Measure) => (Agg::Sum, None),
            (AggWord::Absent, _) => (Agg::Latest, None),
            (AggWord::Named(_, agg), Role::Measure) => (agg, None),
            (AggWord::Named(_, Agg::Latest), Role::Dimension) => (Agg::Latest, None),
            (AggWord::Named(word, _), _) => {
                return Err(FrameError::AggRole {
                    field: name,
                    agg: word,
                });
            }
            (AggWord::Ratio(num, den), Role::Measure) => (Agg::Latest, Some((num, den))),
            (AggWord::Ratio(..), _) => {
                return Err(FrameError::AggRole {
                    field: name,
                    agg: "ratio",
                });
            }
            (AggWord::Unknown, _) => unreachable!("知らない agg の列は上で捨てた"),
        };
        drafts.push(Draft {
            field: Field {
                name,
                kind,
                role,
                label,
                description,
                term,
                links,
                unit,
                currency,
                log,
                floor,
                decimals,
                bucket_ms,
                key,
                entity,
                hidden,
                agg,
            },
            ratio,
            known: true,
        });
    }
    Ok(drafts)
}

impl Draft {
    /// 知らない語のある列（名と、values の長さだけを確かめ、後で捨てる）。
    fn dropped(name: String) -> Self {
        Self {
            field: Field {
                name,
                kind: FieldType::String,
                role: Role::Dimension,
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
                agg: Agg::Latest,
            },
            ratio: None,
            known: false,
        }
    }
}

/// `agg` の値を語にする。知らない名と、`ratio` でない object は、後の版の語として捨てる側に回す。
fn agg_word(value: Option<&Value>, name: &str) -> Result<AggWord, FrameError> {
    let bad = || FrameError::BadAgg(name.into());
    Ok(match value {
        None => AggWord::Absent,
        Some(Value::String(word)) => match word.as_str() {
            "sum" => AggWord::Named("sum", Agg::Sum),
            "max" => AggWord::Named("max", Agg::Max),
            "min" => AggWord::Named("min", Agg::Min),
            "latest" => AggWord::Named("latest", Agg::Latest),
            "median" => AggWord::Named("median", Agg::Median),
            _ => AggWord::Unknown,
        },
        Some(Value::Object(obj)) => match obj.get("ratio") {
            None => AggWord::Unknown,
            Some(Value::Array(pair)) => match &pair[..] {
                [Value::String(num), Value::String(den)] => {
                    AggWord::Ratio(num.clone(), den.clone())
                }
                _ => return Err(bad()),
            },
            Some(_) => return Err(bad()),
        },
        Some(_) => return Err(bad()),
    })
}

/// `decimals` の値（0 から 12 の小数の無い数か、`{"min": m, "max": M}` で `m` ≤ `M`）。
fn decimals(value: &Value) -> Option<Decimals> {
    let digits = |value: Option<&Value>| {
        // 2.0 のような、小数の無い数も読む。
        let n = value?
            .as_f64()
            .filter(|n| n.fract() == 0.0 && (0.0..=12.0).contains(n))?;
        u8::try_from(n as i64).ok()
    };
    match value {
        Value::Object(obj) => {
            let (min, max) = (digits(obj.get("min"))?, digits(obj.get("max"))?);
            (min <= max).then_some(Decimals::Range { min, max })
        }
        _ => digits(Some(value)).map(Decimals::Fixed),
    }
}

/// 比の名を、残す列の中の番号にし、捨てる列を除く。返すのは、残す列と、その元の位置。
fn resolve(mut drafts: Vec<Draft>) -> Result<(Vec<Field>, Vec<usize>), FrameError> {
    let by_name: HashMap<String, usize> = drafts
        .iter()
        .enumerate()
        .map(|(i, draft)| (draft.field.name.clone(), i))
        .collect();
    for i in 0..drafts.len() {
        let Some((num, den)) = drafts[i].ratio.clone() else {
            continue;
        };
        for to in [&num, &den] {
            let fit = by_name.get(to).copied().filter(|&j| {
                let target = &drafts[j];
                j != i
                    && target.ratio.is_none()
                    && (!target.known || target.field.role == Role::Measure)
            });
            let Some(j) = fit else {
                let field = drafts[i].field.name.clone();
                return Err(FrameError::Ratio {
                    field,
                    to: to.clone(),
                });
            };
            if !drafts[j].known {
                drafts[i].known = false;
            }
        }
    }
    let kept: Vec<usize> = (0..drafts.len()).filter(|&i| drafts[i].known).collect();
    let index: HashMap<String, usize> = kept
        .iter()
        .enumerate()
        .map(|(new, &old)| (drafts[old].field.name.clone(), new))
        .collect();
    let mut fields = Vec::with_capacity(kept.len());
    for &old in &kept {
        let draft = &mut drafts[old];
        if let Some((num, den)) = draft.ratio.take() {
            draft.field.agg = Agg::Ratio {
                numerator: index[&num],
                denominator: index[&den],
            };
        }
        fields.push(draft.field.clone());
    }
    Ok((fields, kept))
}

/// 本文のいちばん外の object。値の列（`values`）だけは、木にせず、本文の字を借りたまま持つ。
struct Top<'a> {
    rest: Object,
    values: Option<&'a RawValue>,
}

impl<'de: 'a, 'a> Deserialize<'de> for Top<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Top<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut top = Top {
                    rest: Object::new(),
                    values: None,
                };
                while let Some(key) = map.next_key::<String>()? {
                    // 同じ欄が 2 度あれば、後ろの物（木に読む時と同じ）。
                    if key == "values" {
                        top.values = Some(map.next_value()?);
                    } else {
                        top.rest.insert(key, map.next_value()?);
                    }
                }
                Ok(top)
            }
        }
        deserializer.deserialize_map(Read)
    }
}

/// 配列の値の数（値は読み捨てる）。
struct Count(usize);

impl<'de> Deserialize<'de> for Count {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Count;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("array")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut len = 0;
                while seq.next_element::<IgnoredAny>()?.is_some() {
                    len += 1;
                }
                Ok(Count(len))
            }
        }
        deserializer.deserialize_seq(Read)
    }
}

/// 列 1 つの値の配列を、頭から 1 つずつ読んで `read`（行の番号・値）に渡す。`read` が `None` を返した行（型の違う値）で止める。
struct Cells<'f, T>(&'f mut dyn FnMut(usize, Value) -> Option<T>, usize);

impl<'de, T> de::DeserializeSeed<'de> for Cells<'_, T> {
    /// 読めた値か、型の違う値の行の番号。
    type Value = Result<Vec<T>, usize>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de, T> Visitor<'de> for Cells<'_, T> {
    type Value = Result<Vec<T>, usize>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("array")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut out = Vec::with_capacity(self.1);
        let mut wrong = None;
        while let Some(value) = seq.next_element::<Value>()? {
            if wrong.is_some() {
                continue;
            }
            match (self.0)(out.len(), value) {
                Some(cell) => out.push(cell),
                None => wrong = Some(out.len()),
            }
        }
        Ok(wrong.map_or(Ok(out), Err))
    }
}

/// 列の値（本文の字。`len` つの配列）を、型に合わせて読む。比の列は、送られた値を捨てる。
fn column(field: &Field, list: &RawValue, len: usize) -> Result<Column, FrameError> {
    if matches!(field.agg, Agg::Ratio { .. }) {
        return Ok(Column::Number(vec![None; len]));
    }
    let want = match field.kind {
        FieldType::Datetime => "RFC 3339 の時刻",
        FieldType::String => "字",
        FieldType::Integer => "整数",
        FieldType::Number => "数",
    };
    let wrong = |row| FrameError::Value {
        field: field.name.clone(),
        row,
        want,
    };
    /// 無い値（`null`）はそのまま、ほかは `read` で読む。
    fn cells<T>(
        list: &RawValue,
        len: usize,
        mut read: impl FnMut(&Value) -> Option<T>,
    ) -> Result<Vec<Option<T>>, usize> {
        let mut cell = |_, value: Value| match value {
            Value::Null => Some(None),
            value => read(&value).map(Some),
        };
        let mut de = serde_json::Deserializer::from_str(list.get());
        // 配列であることと値の数は、もう確かめてある。
        de::DeserializeSeed::deserialize(Cells(&mut cell, len), &mut de).unwrap_or(Err(0))
    }
    Ok(match field.kind {
        FieldType::Datetime => {
            Column::Time(cells(list, len, |v| v.as_str().and_then(timestamp)).map_err(wrong)?)
        }
        FieldType::String => {
            Column::Text(cells(list, len, |v| v.as_str().map(str::to_owned)).map_err(wrong)?)
        }
        FieldType::Integer | FieldType::Number => {
            let integer = field.kind == FieldType::Integer;
            Column::Number(
                cells(list, len, |v| {
                    v.as_f64().filter(|n| !integer || n.fract() == 0.0)
                })
                .map_err(wrong)?,
            )
        }
    })
}

/// 手がかりを読む。形の違う物・知らない語・無い列・役の合わない列は捨てる。
/// `joined` は、形の悪い結びと、自分の表（データソース `source` の表 `table`）を含まない結びを捨てる（同じ `id` の結びは片づけない）。
fn hints(value: Option<&Value>, fields: &[Field], source: &str, table: Option<&str>) -> Hints {
    let Some(Value::Object(obj)) = value else {
        return Hints::default();
    };
    let find = |value: Option<&Value>, role: Option<Role>| {
        let name = value?.as_str()?;
        let i = fields.iter().position(|f| f.name == name)?;
        role.is_none_or(|role| fields[i].role == role).then_some(i)
    };
    let slots = |screen: &str, space: bool| {
        let mut slots = Slots::default();
        let Some(Value::Object(defaults)) = obj.get("defaults") else {
            return slots;
        };
        let Some(Value::Object(chosen)) = defaults.get(screen) else {
            return slots;
        };
        for (slot, value) in chosen {
            let value = Some(value);
            match slot.as_str() {
                "x" => slots.x = find(value, None),
                "y" => slots.y = find(value, None),
                "z" if space => slots.z = find(value, None),
                "color" => slots.color = find(value, None),
                "size" => slots.size = find(value, Some(Role::Measure)),
                _ => {}
            }
        }
        slots
    };
    let explain = match obj.get("explain") {
        Some(Value::Object(explain)) => find(explain.get("field"), Some(Role::Dimension))
            .zip(explain.get("docs").and_then(Value::as_str))
            .map(|(field, docs)| Explain {
                field,
                docs: docs.to_owned(),
            }),
        _ => None,
    };
    let views = match obj.get("views") {
        Some(Value::Array(names)) => {
            let mut views = Vec::new();
            for name in names {
                let view = match name.as_str() {
                    Some("scatter") => ViewName::Scatter,
                    Some("space") => ViewName::Space,
                    _ => continue,
                };
                if !views.contains(&view) {
                    views.push(view);
                }
            }
            // みな捨てたなら、書かれなかったのと同じ（両方）。
            (!views.is_empty()).then_some(views)
        }
        _ => None,
    };
    Hints {
        scatter: slots("scatter", false),
        space: slots("space", true),
        // 主の量は、隠していない measure の列（時の帯・カテゴリの並び・表の並べ替えが同じ列を使う。表に出ない列で並べない）。
        primary: find(obj.get("primary"), Some(Role::Measure)).filter(|i| !fields[*i].hidden),
        explain,
        views,
        joined: match obj.get("joined") {
            // 同じ id の結びは、ここでは片づけない（ほかの frame の結びと合わせて、集める時に 1 度だけ片づける）。
            Some(Value::Array(list)) => list
                .iter()
                .filter_map(joined)
                // 項か frame の片方だけが表の名を書かない時は、自分の表かもしれないので残す（データソースの表の一覧で照らすのは、
                // 集める時の [`crate::join::gather`]）。
                .filter(|j| {
                    j.tables.iter().any(|t| {
                        t.source == source
                            && match (t.table.as_deref(), table) {
                                (Some(a), Some(b)) => a == b,
                                _ => true,
                            }
                    })
                })
                .collect(),
            _ => Vec::new(),
        },
        tables: source_tables(obj.get("tables")),
    }
}

/// 手がかりの `tables`（データソースの表の一覧）を読む。並びでなければ空。名（[`slug`] の形）の無い項と、2 度目の名は捨てる。見せる名は、
/// 字で書かれた言語だけを取る（形が違っても、表は残す）。
fn source_tables(value: Option<&Value>) -> Vec<SourceTable> {
    let Some(Value::Array(list)) = value else {
        return Vec::new();
    };
    let mut tables: Vec<SourceTable> = Vec::new();
    for item in list {
        let Some(Value::String(name)) = item.get("name") else {
            continue;
        };
        if !item.is_object() || !slug(name) || tables.iter().any(|table| &table.name == name) {
            continue;
        }
        let text = |key: &str| match item.get("label")?.get(key)? {
            Value::String(s) => Some(s.clone()),
            _ => None,
        };
        tables.push(SourceTable {
            name: name.clone(),
            label: Text {
                ja: text("ja"),
                en: text("en"),
            },
        });
    }
    tables
}

/// 結び 1 つを読む。形が違えば無い（その結びだけを捨てる）。結びの中の知らない欄は捨てる。
fn joined(value: &Value) -> Option<Joined> {
    let obj = value.as_object()?;
    // 任意の字の欄（無いか null なら無い。字でなければ形の誤り）。
    let optional = |obj: &Object, key: &str| match get(obj, key) {
        None => Some(None),
        Some(Value::String(s)) => Some(Some(s.clone())),
        Some(_) => None,
    };
    let id = optional(obj, "id")?.filter(|id| entity_name(id))?;
    let label = match get(obj, "label") {
        None => Text::default(),
        Some(Value::Object(label)) => Text {
            ja: optional(label, "ja")?,
            en: optional(label, "en")?,
        },
        Some(_) => return None,
    };
    let Some(Value::Array(items)) = get(obj, "tables") else {
        return None;
    };
    let mut tables: Vec<JoinTable> = Vec::with_capacity(items.len());
    for item in items {
        let item = item.as_object()?;
        let source = optional(item, "source")?.filter(|s| slug(s))?;
        let table = optional(item, "table")?;
        if table.as_deref().is_some_and(|t| !slug(t)) {
            return None;
        }
        let within = optional(item, "within")?;
        if tables
            .iter()
            .any(|t| t.source == source && t.table == table)
        {
            return None;
        }
        tables.push(JoinTable {
            source,
            table,
            within,
        });
    }
    if tables.len() < 2 {
        return None;
    }
    let on = optional(obj, "on")?.filter(|on| entity_name(on))?;
    let require = match get(obj, "require") {
        None => Require::All,
        Some(Value::String(word)) => match word.as_str() {
            "all" => Require::All,
            "any" => Require::Any,
            _ => return None,
        },
        Some(Value::Object(left)) => {
            let n = left.get("left")?.as_u64()?;
            let n = usize::try_from(n).ok().filter(|n| *n < tables.len())?;
            Require::Left(n)
        }
        Some(_) => return None,
    };
    Some(Joined {
        id,
        label,
        tables,
        on,
        require,
    })
}

/// 同じ `id` の結びを、中身（見せる名も含めて、みな）が同じなら 1 つにし、違えば、その `id` の結びをみな捨てる
/// （どれが先に届いたかで、結びが変わらないように）。並びは、`id` が初めて出た順。
pub(crate) fn distinct(list: Vec<Joined>) -> Vec<Joined> {
    let mut out: Vec<Joined> = Vec::with_capacity(list.len());
    let mut differ = HashSet::new();
    for j in list {
        match out.iter().find(|seen| seen.id == j.id) {
            Some(seen) if *seen != j => {
                differ.insert(j.id);
            }
            Some(_) => {}
            None => out.push(j),
        }
    }
    out.retain(|j| !differ.contains(&j.id));
    out
}

/// 欄の値（無いか `null` なら無い）。
fn get<'a>(obj: &'a Object, key: &str) -> Option<&'a Value> {
    obj.get(key).filter(|v| !v.is_null())
}

/// 字の欄（任意）。
fn string(obj: &Object, key: &str, at: &str) -> Result<Option<String>, FrameError> {
    match get(obj, key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(FrameError::Type {
            at: at.into(),
            want: "字",
        }),
    }
}

/// 字の欄（要る）。
fn required(obj: &Object, key: &str, at: &str) -> Result<String, FrameError> {
    string(obj, key, at)?.ok_or_else(|| FrameError::Missing(at.into()))
}

/// 真偽の欄（無ければ偽）。
fn boolean(obj: &Object, key: &str, at: &str) -> Result<bool, FrameError> {
    match get(obj, key) {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(FrameError::Type {
            at: at.into(),
            want: "真偽",
        }),
    }
}

/// object の欄（任意）。
fn object<'a>(obj: &'a Object, key: &str, at: &str) -> Result<Option<&'a Object>, FrameError> {
    match get(obj, key) {
        None => Ok(None),
        Some(Value::Object(o)) => Ok(Some(o)),
        Some(_) => Err(FrameError::Type {
            at: at.into(),
            want: "object",
        }),
    }
}

/// 配列の欄（頭の、要る欄）。
fn array<'a>(obj: &'a Object, key: &str) -> Result<&'a Vec<Value>, FrameError> {
    match get(obj, key) {
        None => Err(FrameError::Missing(key.into())),
        Some(Value::Array(list)) => Ok(list),
        Some(_) => Err(FrameError::Type {
            at: key.into(),
            want: "配列",
        }),
    }
}

/// 列の `links` の項 1 つを、受ける形の時だけ読む（受けなければ `None`。その項だけを捨てる）。
///
/// 型（`url`）は、置き字（`{列の名}`）の形を確かめ、**置き字を除かずに素の型**へ [`term`] を掛ける。[`term`] は最初の `/`・`?`・`#`
/// までを host と読み、host の字の組は `{` を受けないので、host の中・直後・port の置き字は落ちる（置き字は path・query・fragment
/// だけに置ける）。名（`label`）は `ja`・`en` の字、出さない値（`except`）は字の配列で [`MAX_EXCEPT`] まで。
pub(crate) fn link(value: &Value) -> Option<Link> {
    let Value::Object(obj) = value else {
        return None;
    };
    let Some(Value::String(url)) = get(obj, "url") else {
        return None;
    };
    slots(url)?;
    let host = term(url)?.host;
    let label = match get(obj, "label") {
        None => Text::default(),
        Some(Value::Object(text)) => {
            let part = |key: &str| match get(text, key) {
                None => Some(None),
                Some(Value::String(s)) => Some(Some(s.clone())),
                Some(_) => None,
            };
            Text {
                ja: part("ja")?,
                en: part("en")?,
            }
        }
        Some(_) => return None,
    };
    let except = match get(obj, "except") {
        None => Vec::new(),
        Some(Value::Array(list)) if list.len() <= MAX_EXCEPT => list
            .iter()
            .map(|v| v.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()?,
        Some(_) => return None,
    };
    Some(Link {
        url: url.clone(),
        host,
        label,
        except,
    })
}

/// 見せる字の欄（任意。`ja`・`en`）。
fn text(obj: &Object, key: &str, at: &str) -> Result<Text, FrameError> {
    let Some(text) = object(obj, key, at)? else {
        return Ok(Text::default());
    };
    Ok(Text {
        ja: string(text, "ja", &format!("{at}.ja"))?,
        en: string(text, "en", &format!("{at}.en"))?,
    })
}

/// 列の `term` を、受ける形の時だけ読む（受けなければ `None`。列も frame も読む）。
///
/// 受けるのは、scheme が小文字の `http://` か `https://` で、host の在る絶対 URL。画面は host を開く前に字で見せるので、
/// 見せる host と開く host がずれる物は受けない:
/// - host（と port）は ASCII の字だけ: 名は `A-Z a-z 0-9 . -`、IPv6 は `[` `]` の内の 16 進の字・`:`・`.`、port は `:` と数字。
///   国際化した domain は、データソースが punycode（`xn--`）で書く（`https://gооgle.com/` の `о` のような、似た別の字を見せないため）。
///   利用者の名（`@`。`https://127.0.0.1:8808@evil.example/`）・`%`（host で戻される）も、この字の組の外なので受けない。
/// - URL のどこにも、空白・制御の字（Cc）・見えない書式の字（Cf の主な物: U+200B〜U+200F・U+202A〜U+202E・U+2060〜U+2064・
///   U+2066〜U+2069・U+FEFF）・`\`（ブラウザは http・https の `\` を `/` と読む）を含まない。path の ASCII でない字（日本語の
///   目印など）は受ける。
///
/// JSON Schema（`docs/src/protocol/hexascope-1.schema.json`）の `term` の型は、同じ決まりを正規表現で書いた物（試験が突き合わせる）。
pub(crate) fn term(url: &str) -> Option<Term> {
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\\' || invisible(c))
    {
        return None;
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    if !authority(host) {
        return None;
    }
    Some(Term {
        url: url.to_owned(),
        host: host.to_owned(),
    })
}

/// 見えない書式の字（Unicode の Cf の主な物。字の並びを逆さに描かせる・幅の無い字）。
fn invisible(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

/// URL の host と port（`名[:port]` か `[IPv6][:port]`）が、ASCII の受ける字だけで書かれているか。
fn authority(text: &str) -> bool {
    let port = if let Some(rest) = text.strip_prefix('[') {
        let Some((inner, port)) = rest.split_once(']') else {
            return false;
        };
        if inner.is_empty()
            || !inner
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
        {
            return false;
        }
        port
    } else {
        let (name, port) = text.split_at(text.find(':').unwrap_or(text.len()));
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return false;
        }
        port
    };
    match port.strip_prefix(':') {
        None => port.is_empty(),
        Some(digits) => !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()),
    }
}

/// RFC 3339 の時刻を、UNIX の時刻のミリ秒にする。
pub(crate) fn timestamp(text: &str) -> Option<i64> {
    let t = OffsetDateTime::parse(text, &Rfc3339).ok()?;
    // 1970 年より前も、切り下げる（`/` は 0 の側に丸める）。
    i64::try_from(t.unix_timestamp_nanos().div_euclid(1_000_000)).ok()
}

/// データソースと表の名（英小文字・数字で始まり、英小文字・数字・`-`）。server が、設定のデータソースの名と、問いの `table` を確かめるのにも使う。
pub fn slug(name: &str) -> bool {
    let lower = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    name.starts_with(lower) && name.chars().all(|c| lower(c) || c == '-')
}

/// `entity` と結びの `id`・`on` の名（英小文字で始まり、英小文字・数字・`-`）。
fn entity_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase()) && slug(name)
}

/// 列の名（英字で始まり、英字・数字・`_`）。
fn field_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const EXAMPLE: &str = include_str!("../../../docs/src/protocol/example-usage.json");
    const DOCS: &str = "https://uraitakahito.github.io/roster/agents.json";

    fn read(v: Value) -> Result<Frame, FrameError> {
        Frame::parse(&v.to_string())
    }

    const MINIMAL: &str = include_str!("../../../docs/src/protocol/example-minimal.json");

    /// データソースを作る手引き（docs/src/sources.md）の、いちばん小さい frame。
    fn minimal() -> Value {
        serde_json::from_str(MINIMAL).unwrap()
    }

    /// 小さい frame の列を 1 つ足した物（誤りの試験の台）。
    fn with_field(field: Value, values: Value) -> Value {
        let mut v = minimal();
        v["fields"].as_array_mut().unwrap().push(field);
        v["values"].as_array_mut().unwrap().push(values);
        v
    }

    fn err(v: Value) -> FrameError {
        match read(v) {
            Ok(frame) => panic!("読めてしまった: {frame:?}"),
            Err(e) => e,
        }
    }

    #[test]
    fn 例の使用量の_frame_を読める() {
        let frame = Frame::parse(EXAMPLE).unwrap();
        assert_eq!(frame.source.name, "castlist");
        assert_eq!(frame.source.title.ja.as_deref(), Some("AI の記録"));
        assert_eq!(frame.source.title.en.as_deref(), Some("AI records"));
        assert_eq!(frame.table.as_deref(), Some("usage"));
        assert_eq!(frame.from, "2026-12-04T00:00:00.000Z");
        assert_eq!(frame.to, "2026-12-05T00:00:00.000Z");
        assert_eq!(frame.as_of.as_deref(), Some("2026-12-04T20:00:00.123Z"));
        assert_eq!(frame.next, None);
        assert!(!frame.truncated);
        let names: Vec<&str> = frame.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "time",
                "model",
                "role",
                "key",
                "compactWindow",
                "session",
                "sessionId",
                "agent",
                "cost",
                "costPerResponse",
                "cacheReadCost",
                "cacheWriteCost",
                "outputCost",
                "inputCost",
                "inputTokens",
                "outputTokens",
                "cacheReadTokens",
                "cacheWriteTokens",
                "apiRequestCount",
                "peakTotalInputTokens",
                "totalInputTokens",
                "totalInputTokensPerRequest",
            ]
        );
        assert_eq!(frame.columns.len(), 22);
        assert_eq!(frame.rows(), 2);
        let at = |name: &str| &frame.fields[frame.index(name).unwrap()];

        let time = at("time");
        assert_eq!((time.kind, time.role), (FieldType::Datetime, Role::Time));
        assert_eq!(time.bucket_ms, Some(10 * 60 * 1000));
        for name in ["model", "sessionId", "agent"] {
            assert!(at(name).key, "{name}");
            assert_eq!(at(name).role, Role::Dimension, "{name}");
        }
        // セッションは id で束ね（画面には出さない）、名は遅い行の物を見せる。
        assert!(at("sessionId").hidden);
        assert!(!at("session").hidden);
        for name in ["role", "key", "session"] {
            assert!(!at(name).key, "{name}");
            assert_eq!(at(name).agg, Agg::Latest, "{name}");
        }
        assert_eq!(at("peakTotalInputTokens").agg, Agg::Max);
        assert_eq!(at("peakTotalInputTokens").unit.as_deref(), Some("{token}"));
        assert!(!at("peakTotalInputTokens").log);
        let cost = at("cost");
        assert_eq!(
            (cost.kind, cost.role, cost.agg),
            (FieldType::Number, Role::Measure, Agg::Sum)
        );
        assert_eq!(cost.currency.as_deref(), Some("USD"));
        assert!(cost.log);
        assert_eq!(cost.label, Text::default());
        assert_eq!(cost.floor, 0.001);
        assert_eq!(cost.decimals, Some(Decimals::Range { min: 2, max: 4 }));
        let per = at("costPerResponse");
        assert_eq!(
            (per.floor, per.decimals),
            (0.0001, Some(Decimals::Range { min: 3, max: 4 }))
        );
        for name in ["cacheReadCost", "cacheWriteCost", "outputCost", "inputCost"] {
            assert_eq!(at(name).floor, 0.000_001, "{name}");
            assert_eq!(
                at(name).decimals,
                Some(Decimals::Range { min: 2, max: 6 }),
                "{name}"
            );
        }
        assert_eq!(
            (at("apiRequestCount").floor, at("apiRequestCount").decimals),
            (1.0, None)
        );
        assert_eq!(at("apiRequestCount").kind, FieldType::Integer);
        assert_eq!(
            at("costPerResponse").agg,
            Agg::Ratio {
                numerator: frame.index("cost").unwrap(),
                denominator: frame.index("apiRequestCount").unwrap(),
            }
        );

        let column = |name: &str| &frame.columns[frame.index(name).unwrap()];
        assert_eq!(column("costPerResponse"), &Column::Number(vec![None, None]));
        assert_eq!(
            column("time"),
            &Column::Time(vec![Some(1_796_378_580_000), Some(1_796_378_850_000)])
        );
        assert_eq!(
            column("model"),
            &Column::Text(vec![
                Some("claude-opus-5-5".into()),
                Some("claude-haiku-5-5".into())
            ])
        );
        assert_eq!(
            column("peakTotalInputTokens"),
            &Column::Number(vec![Some(182_000.0), Some(11_000.0)])
        );

        let i = |name: &str| frame.index(name);
        assert_eq!(
            frame.hints.scatter,
            Slots {
                x: i("time"),
                y: i("cost"),
                z: None,
                color: i("model"),
                size: i("outputTokens")
            }
        );
        assert_eq!(
            frame.hints.space,
            Slots {
                x: i("model"),
                y: i("role"),
                z: i("outputTokens"),
                color: i("cost"),
                size: i("apiRequestCount"),
            }
        );
        assert_eq!(frame.hints.primary, i("cost"));
        assert_eq!(
            frame.hints.explain,
            Some(Explain {
                field: i("agent").unwrap(),
                docs: DOCS.into()
            })
        );
        assert_eq!(
            frame.hints.views,
            Some(vec![ViewName::Scatter, ViewName::Space])
        );
    }

    #[test]
    fn 手引きの小さい_frame_を読め_まとめ方は役の既定() {
        let frame = read(minimal()).unwrap();
        assert_eq!(frame.source.name, "ci-runs");
        assert_eq!(frame.source.title.ja.as_deref(), Some("CI の回"));
        assert_eq!(frame.table, None);
        assert_eq!(frame.as_of, None);
        assert_eq!(frame.rows(), 2);
        let [time, repo, minutes] = &frame.fields[..] else {
            panic!("列が 3 つでない: {:?}", frame.fields);
        };
        assert_eq!((time.role, time.bucket_ms), (Role::Time, None));
        assert_eq!(
            (repo.role, repo.key, repo.agg),
            (Role::Dimension, false, Agg::Latest)
        );
        assert_eq!((minutes.role, minutes.agg), (Role::Measure, Agg::Sum));
        assert_eq!(minutes.unit.as_deref(), Some("min"));
        assert!(minutes.log);
        assert_eq!(minutes.label, Text::default());
        assert_eq!((minutes.floor, minutes.decimals), (1.0, None));
        assert_eq!(
            frame.columns[2],
            Column::Number(vec![Some(12.5), Some(4.0)])
        );
        assert_eq!(frame.hints, Hints::default());
    }

    #[test]
    fn 手引きの頁の小さい_frame_は_file_と同じ() {
        let page = include_str!("../../../docs/src/sources.md");
        let start = page.find("```json\n").unwrap() + "```json\n".len();
        let end = start + page[start..].find("```").unwrap();
        let shown: Value = serde_json::from_str(&page[start..end]).unwrap();
        assert_eq!(shown, minimal());
    }

    #[test]
    fn 版が_null_なら版が無いのと同じ() {
        let mut v = minimal();
        v["protocol"] = Value::Null;
        let e = err(v);
        assert_eq!(e, FrameError::Protocol(None));
        assert!(e.to_string().contains("版"), "{e}");
    }

    #[test]
    fn 知らない語の列は_ほかの欄を見ずに捨てる() {
        for word in [
            json!({"type": "boolean", "role": "measure"}),
            json!({"type": "number", "role": "label"}),
            json!({"type": "number", "role": "measure", "agg": "count"}),
        ] {
            let mut field = json!({
                "name": "b", "decimals": 20, "unit": "min", "currency": "USD", "floor": -1,
                "log": "yes", "key": true, "bucket": "nope", "label": 3, "description": [1]
            });
            for (k, val) in word.as_object().unwrap() {
                field[k] = val.clone();
            }
            let frame = read(with_field(field.clone(), json!([1, 2])))
                .unwrap_or_else(|e| panic!("{field}: {e}"));
            assert_eq!(frame.fields.len(), 3, "{field}");
            assert_eq!(frame.index("b"), None, "{field}");
        }
    }

    /// 芯が受ける term と、取り出す host（JSON Schema の型の試験も、同じ表を使う）。
    const TERMS_OK: &[(&str, &str)] = &[
        (
            "https://uraitakahito.github.io/castlist/glossary.html#api-request",
            "uraitakahito.github.io",
        ),
        (
            "http://127.0.0.1:8808/glossary/castlist.api-request",
            "127.0.0.1:8808",
        ),
        ("https://example.com", "example.com"),
        ("https://example.com?x=1", "example.com"),
        ("http://[::1]:8808/x", "[::1]:8808"),
        (
            "https://uraitakahito.github.io/castlist/glossary.html#文脈の長さ",
            "uraitakahito.github.io",
        ),
        ("https://xn--fsq.example/", "xn--fsq.example"),
    ];

    /// 芯が捨てる term（JSON Schema の型も断る）。
    const TERMS_NG: &[&str] = &[
        "javascript:alert(1)",
        "/glossary/castlist.api-request",
        "glossary.html#x",
        "HTTP://example.com/",
        "Https://example.com/",
        "ftp://example.com/x",
        "https://127.0.0.1:8808@evil.example/",
        "https://user@example.com/",
        "https://exa mple.com/",
        "https://example.com/a b",
        "https://example.com/\u{7}",
        "https://",
        "https:///x",
        "https:example.com",
        "",
        "https://g\u{043E}\u{043E}gle.com/",
        "https://example.com\u{202E}moc.elgoog/",
        "https://exa\u{200B}mple.com/",
        "https://example.com/\u{FEFF}x",
        "https://evil.example\\.good.example/",
        "https://example.com/a\\b",
        "https://ex%61mple.com/",
        "https://example.com:/",
        "https://example.com:80a/",
        "https://[::1/",
        "https://[]/",
        "https://[::1]x/",
    ];

    #[test]
    fn json_schema_の_term_の型は_芯と同じ字を受け_断る() {
        let schema: Value = serde_json::from_str(include_str!(
            "../../../docs/src/protocol/hexascope-1.schema.json"
        ))
        .unwrap();
        let pattern = schema["properties"]["fields"]["items"]["properties"]["term"]["pattern"]
            .as_str()
            .expect("Schema の term に pattern が無い");
        let re = regex::Regex::new(pattern).unwrap();
        for &(url, _) in TERMS_OK {
            assert!(re.is_match(url), "Schema が受けない: {url:?}");
        }
        for &url in TERMS_NG {
            assert!(!re.is_match(url), "Schema が受けてしまう: {url:?}");
        }
    }

    /// 結びの例（docs/src/protocol.md の「表と結び」。課題の表と出来事の表）。
    const ISSUES: &str = include_str!("../../../docs/src/protocol/example-issues.json");
    const EVENTS: &str = include_str!("../../../docs/src/protocol/example-events.json");

    #[test]
    fn 結びの例は今の芯で読め_json_schema_の_entity_と_joined_の型に合う() {
        let schema: Value = serde_json::from_str(include_str!(
            "../../../docs/src/protocol/hexascope-1.schema.json"
        ))
        .unwrap();
        let pattern = |at: &Value, what: &str| {
            regex::Regex::new(
                at["pattern"]
                    .as_str()
                    .unwrap_or_else(|| panic!("Schema の {what} に pattern が無い")),
            )
            .unwrap()
        };
        let entity = pattern(
            &schema["properties"]["fields"]["items"]["properties"]["entity"],
            "列の entity",
        );
        let joined = &schema["properties"]["hints"]["properties"]["joined"]["items"];
        let id = pattern(&joined["properties"]["id"], "joined の id");
        let on = pattern(&joined["properties"]["on"], "joined の on");
        let required = joined["required"]
            .as_array()
            .expect("Schema の joined に required が無い");
        let words = joined["properties"]["require"]["oneOf"][0]["enum"]
            .as_array()
            .expect("Schema の joined の require に語の一覧が無い");
        // entity の列の型（Schema の if/then）と、tables の項の source・table・within の pattern。
        let entity_types =
            schema["properties"]["fields"]["items"]["then"]["properties"]["type"]["enum"]
                .as_array()
                .expect("Schema の entity の列の型の一覧が無い");
        let item = &joined["properties"]["tables"]["items"]["properties"];
        let source = pattern(&item["source"], "tables の source");
        let table = pattern(&item["table"], "tables の table");
        let within = pattern(&item["within"], "tables の within");
        let (mut entities, mut joins) = (0, 0);
        for example in [ISSUES, EVENTS] {
            // 芯は entity と joined を読む（画面はまだ結ばない）。
            Frame::parse(example).unwrap();
            let v: Value = serde_json::from_str(example).unwrap();
            for field in v["fields"].as_array().unwrap() {
                if let Some(e) = field.get("entity") {
                    assert!(entity.is_match(e.as_str().unwrap()), "{e}");
                    assert_eq!(field["role"], "dimension", "{e}");
                    assert!(entity_types.contains(&field["type"]), "{e} の列の型");
                    entities += 1;
                }
            }
            for join in v["hints"]["joined"].as_array().into_iter().flatten() {
                for key in required {
                    assert!(join.get(key.as_str().unwrap()).is_some(), "{key} が無い");
                }
                assert!(id.is_match(join["id"].as_str().unwrap()));
                assert!(on.is_match(join["on"].as_str().unwrap()));
                // 結びを述べる frame は、自分の表を含み、結ぶ鍵の列を持つ。
                let tables = join["tables"].as_array().unwrap();
                assert!(tables.len() >= 2);
                for t in tables {
                    assert!(source.is_match(t["source"].as_str().unwrap()), "{t}");
                    for (key, re) in [("table", &table), ("within", &within)] {
                        if let Some(value) = t.get(key) {
                            assert!(re.is_match(value.as_str().unwrap()), "{t} の {key}");
                        }
                    }
                }
                assert!(
                    tables
                        .iter()
                        .any(|t| t["source"] == v["source"]["name"] && t["table"] == v["table"])
                );
                assert!(
                    v["fields"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|f| f["entity"] == join["on"])
                );
                match &join["require"] {
                    Value::String(word) => assert!(words.contains(&json!(word)), "{word}"),
                    Value::Object(left) => {
                        assert!(left["left"].as_u64().unwrap() < tables.len() as u64)
                    }
                    other => panic!("require の形が違う: {other}"),
                }
                joins += 1;
            }
        }
        assert!(entities >= 2 && joins >= 1, "例に entity と joined が無い");
    }

    #[test]
    fn 列の_entity_を読む() {
        let issues = Frame::parse(ISSUES).unwrap();
        let entity =
            |frame: &Frame, name: &str| frame.fields[frame.index(name).unwrap()].entity.clone();
        assert_eq!(entity(&issues, "issue").as_deref(), Some("issue"));
        assert_eq!(entity(&issues, "status"), None);
        // 整数の名の列にも書ける。
        let frame = read(with_field(
            json!({"name": "num", "type": "integer", "role": "dimension", "entity": "pull-request"}),
            json!([7, 8]),
        ))
        .unwrap();
        assert_eq!(entity(&frame, "num").as_deref(), Some("pull-request"));
    }

    #[test]
    fn 名の欄でない列_型の合わない列_字でない物_形の違う名の_entity_は_entity_だけを捨てる() {
        for (field, value) in [
            (
                json!({"name": "x", "type": "number", "role": "measure", "entity": "issue"}),
                json!(1),
            ),
            (
                json!({"name": "x", "type": "datetime", "role": "dimension", "entity": "issue"}),
                json!("2026-12-04T10:00:00Z"),
            ),
            (
                json!({"name": "x", "type": "number", "role": "dimension", "entity": "issue"}),
                json!(1.5),
            ),
            (
                json!({"name": "x", "type": "string", "role": "dimension", "entity": 7}),
                json!("a"),
            ),
            (
                json!({"name": "x", "type": "string", "role": "dimension", "entity": "Issue"}),
                json!("a"),
            ),
            (
                json!({"name": "x", "type": "string", "role": "dimension", "entity": "7up"}),
                json!("a"),
            ),
            (
                json!({"name": "x", "type": "string", "role": "dimension", "entity": "a_b"}),
                json!("a"),
            ),
        ] {
            let frame = read(with_field(field.clone(), json!([value, value])))
                .unwrap_or_else(|e| panic!("{field}: {e}"));
            let x = frame
                .index("x")
                .unwrap_or_else(|| panic!("{field}: 列ごと捨てた"));
            assert_eq!(frame.fields[x].entity, None, "{field}");
        }
    }

    #[test]
    fn 同じ_entity_を_2_つの列に書けば_前の列だけを鍵にする() {
        let mut v = with_field(
            json!({"name": "a", "type": "string", "role": "dimension", "entity": "issue"}),
            json!(["x", "x"]),
        );
        v["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "b", "type": "string", "role": "dimension", "entity": "issue"}));
        v["values"].as_array_mut().unwrap().push(json!(["y", "y"]));
        let frame = read(v).unwrap();
        assert_eq!(
            frame.fields[frame.index("a").unwrap()].entity.as_deref(),
            Some("issue")
        );
        assert_eq!(frame.fields[frame.index("b").unwrap()].entity, None);
    }

    /// 結びの例の課題の表に、手がかりの joined を `joined` に替えた物。
    fn issues_with(joined: Value) -> Value {
        let mut v: Value = serde_json::from_str(ISSUES).unwrap();
        v["hints"]["joined"] = joined;
        v
    }

    /// 例の結び（課題の表と出来事の表）の JSON。
    fn issue_events() -> Value {
        let v: Value = serde_json::from_str(ISSUES).unwrap();
        v["hints"]["joined"][0].clone()
    }

    #[test]
    fn 手がかりの_joined_を確かめた形で読む() {
        let frame = Frame::parse(ISSUES).unwrap();
        assert_eq!(
            frame.hints.joined,
            [Joined {
                id: "issue-events".into(),
                label: Text {
                    ja: Some("課題ごとの見積もりと出来事".into()),
                    en: Some("Estimates and events by issue".into()),
                },
                tables: vec![
                    JoinTable {
                        source: "tracker".into(),
                        table: Some("issues".into()),
                        within: Some("createdAt".into()),
                    },
                    JoinTable {
                        source: "tracker".into(),
                        table: Some("events".into()),
                        within: None,
                    },
                ],
                on: "issue".into(),
                require: Require::Left(0),
            }]
        );
        // require は、無ければ all。語の all・any も読む。結びの中の知らない欄は捨てる。
        for (require, want) in [
            (None, Require::All),
            (Some(json!("all")), Require::All),
            (Some(json!("any")), Require::Any),
            (Some(json!({"left": 1})), Require::Left(1)),
        ] {
            let mut j = issue_events();
            j["note"] = json!("後の版の欄");
            match require {
                Some(r) => j["require"] = r,
                None => {
                    j.as_object_mut().unwrap().remove("require");
                }
            }
            let frame = read(issues_with(json!([j]))).unwrap();
            assert_eq!(frame.hints.joined.len(), 1, "{want:?}");
            assert_eq!(frame.hints.joined[0].require, want);
        }
    }

    #[test]
    fn 悪い結び_自分の表を含まない結びは_その結びだけを捨てる() {
        let good = issue_events();
        let bad = |edit: &dyn Fn(&mut Value)| {
            let mut j = issue_events();
            j["id"] = json!("bad");
            edit(&mut j);
            j
        };
        let cases: Vec<(&str, Value)> = vec![
            (
                "id が無い",
                bad(&|j| {
                    j.as_object_mut().unwrap().remove("id");
                }),
            ),
            ("id の形", bad(&|j| j["id"] = json!("Bad"))),
            ("id が数", bad(&|j| j["id"] = json!(7))),
            (
                "tables が無い",
                bad(&|j| {
                    j.as_object_mut().unwrap().remove("tables");
                }),
            ),
            (
                "tables が 1 つ",
                bad(&|j| {
                    j["tables"].as_array_mut().unwrap().pop();
                }),
            ),
            (
                "同じ表を 2 度",
                bad(&|j| j["tables"][1] = j["tables"][0].clone()),
            ),
            (
                "表が object でない",
                bad(&|j| j["tables"][1] = json!("events")),
            ),
            (
                "表の source が無い",
                bad(&|j| {
                    j["tables"][1].as_object_mut().unwrap().remove("source");
                }),
            ),
            (
                "表の source の形",
                bad(&|j| j["tables"][1]["source"] = json!("Tracker")),
            ),
            (
                "表の table の形",
                bad(&|j| j["tables"][1]["table"] = json!(3)),
            ),
            (
                "within が字でない",
                bad(&|j| j["tables"][0]["within"] = json!(true)),
            ),
            (
                "on が無い",
                bad(&|j| {
                    j.as_object_mut().unwrap().remove("on");
                }),
            ),
            ("on の形", bad(&|j| j["on"] = json!("Issue"))),
            (
                "require の知らない語",
                bad(&|j| j["require"] = json!("right")),
            ),
            (
                "require の left が外",
                bad(&|j| j["require"] = json!({"left": 2})),
            ),
            (
                "require の left が負",
                bad(&|j| j["require"] = json!({"left": -1})),
            ),
            (
                "require の知らない形",
                bad(&|j| j["require"] = json!({"right": 0})),
            ),
            ("label の形", bad(&|j| j["label"] = json!("課題"))),
            (
                "自分の表を含まない",
                bad(&|j| j["tables"][0]["table"] = json!("comments")),
            ),
            ("結びが object でない", json!("issue-events")),
        ];
        for (what, j) in cases {
            let frame = read(issues_with(json!([good.clone(), j.clone()])))
                .unwrap_or_else(|e| panic!("{what}: frame を読めない: {e}"));
            let ids: Vec<&str> = frame.hints.joined.iter().map(|j| j.id.as_str()).collect();
            assert_eq!(ids, ["issue-events"], "{what}: {j}");
        }
        // 自分のデータソースの、表の名を書かない項は、自分の表（既定の表）かもしれないので、読む時は捨てない（照らすのは集める時）。
        let mut j = issue_events();
        j["id"] = json!("maybe");
        j["tables"][0].as_object_mut().unwrap().remove("table");
        let frame = read(issues_with(json!([j]))).unwrap();
        assert_eq!(frame.hints.joined.len(), 1);
        // joined が配列でなければ、みな捨てる（frame は読む）。
        let frame = read(issues_with(json!({"id": "x"}))).unwrap();
        assert!(frame.hints.joined.is_empty());
    }

    #[test]
    fn 同じ_frame_の同じ_id_の結びは_読む時は片づけずに素のまま持つ() {
        // 同じ id の片づけは、ほかの frame の結びと合わせて 1 度だけ（crate::join::gather）。
        let frame = read(issues_with(json!([issue_events(), issue_events()]))).unwrap();
        assert_eq!(frame.hints.joined.len(), 2);
        let mut other = issue_events();
        other["require"] = json!("all");
        let frame = read(issues_with(json!([issue_events(), other]))).unwrap();
        assert_eq!(frame.hints.joined.len(), 2);
        assert_eq!(frame.hints.joined[1].require, Require::All);
    }

    #[test]
    fn 結びの表が_hexascope_の知っている表か() {
        let mut all = Frame::parse(ISSUES).unwrap().hints.joined;
        assert_eq!(all.len(), 1);
        let joined = all.remove(0);
        let both = ["issues".to_owned(), "events".to_owned()];
        let issues_only = ["issues".to_owned()];
        // 表の一覧を持たないデータソースは、どの表も聞く。
        assert!(joined.known(|name| (name == "tracker").then_some(None)));
        assert!(joined.known(|name| (name == "tracker").then_some(Some(&both[..]))));
        // 一覧に無い表・一覧に無いデータソース。
        assert!(!joined.known(|name| (name == "tracker").then_some(Some(&issues_only[..]))));
        assert!(!joined.known(|_| None));
        // 表を書かない項は、一覧の初めの表（既定の表）。
        let mut default = joined.clone();
        default.tables[1].table = None;
        assert!(default.known(|name| (name == "tracker").then_some(Some(&issues_only[..]))));
    }

    #[test]
    fn 結びの項と_frame_の表の名は字で照らし_片方だけ無ければ一覧の初めの名で埋める() {
        let item = |table: Option<&str>| JoinTable {
            source: "tracker".into(),
            table: table.map(Into::into),
            within: None,
        };
        let list = ["issues".to_owned(), "events".to_owned()];
        let list = Some(&list[..]);
        assert!(item(Some("issues")).names("tracker", Some("issues"), None));
        assert!(!item(Some("issues")).names("tracker", Some("events"), list));
        assert!(!item(Some("issues")).names("other", Some("issues"), None));
        assert!(item(None).names("tracker", None, None));
        assert!(item(None).names("tracker", Some("issues"), list));
        assert!(item(Some("issues")).names("tracker", None, list));
        assert!(!item(None).names("tracker", Some("events"), list));
        assert!(!item(None).names("tracker", Some("issues"), None));
        assert!(!item(Some("issues")).names("tracker", None, None));
    }

    #[test]
    fn 結びの例の_entity_と_joined_を書き_読み戻せる() {
        let issues = Frame::parse(ISSUES).unwrap();
        let json = issues.to_json();
        assert_eq!(json["fields"][2]["entity"], "issue");
        assert_eq!(json["hints"]["joined"][0]["require"], json!({"left": 0}));
        round_trip(&issues);
        round_trip(&Frame::parse(EVENTS).unwrap());
    }

    #[test]
    fn 列の_term_を読み_host_を取り出す() {
        for &(url, host) in TERMS_OK {
            let mut v = minimal();
            v["fields"][2]["term"] = json!(url);
            let frame = read(v).unwrap_or_else(|e| panic!("{url}: {e}"));
            assert_eq!(
                frame.fields[2].term,
                Some(Term {
                    url: url.into(),
                    host: host.into()
                }),
                "{url}"
            );
        }
        // 書かなければ無い。
        assert_eq!(read(minimal()).unwrap().fields[2].term, None);
    }

    #[test]
    fn 受ける形でない_term_は_term_だけを捨てる() {
        for &url in TERMS_NG {
            let mut v = minimal();
            v["fields"][2]["term"] = json!(url);
            let frame = read(v).unwrap_or_else(|e| panic!("{url:?}: {e}"));
            assert_eq!(frame.fields.len(), 3, "{url:?}");
            assert_eq!(frame.fields[2].term, None, "{url:?}");
        }
    }

    #[test]
    fn 字でない_term_は型の誤り() {
        let mut v = minimal();
        v["fields"][2]["term"] = json!({"url": "https://example.com"});
        assert_eq!(
            err(v),
            FrameError::Type {
                at: "fields[2].term".into(),
                want: "字"
            }
        );
    }

    #[test]
    fn 列の_term_を書き_読み戻せる() {
        let mut v = minimal();
        v["fields"][2]["term"] = json!("http://127.0.0.1:8808/glossary/castlist.api-request");
        let frame = read(v).unwrap();
        let json = frame.to_json();
        assert_eq!(
            json["fields"][2]["term"],
            "http://127.0.0.1:8808/glossary/castlist.api-request"
        );
        round_trip(&frame);
        // term の無い列は書かない。
        assert_eq!(
            read(minimal()).unwrap().to_json()["fields"][2].get("term"),
            None
        );
    }

    /// 芯が受ける link の型と、取り出す host（JSON Schema の型の試験も、同じ表を使う）。置き字の列は、小さい frame の `repo`。
    const LINKS_OK: &[(&str, &str)] = &[
        ("https://tracker.example/repos/{repo}", "tracker.example"),
        ("http://127.0.0.1:9/items/{repo}?tab=log#top", "127.0.0.1:9"),
        ("https://tracker.example/search?q={repo}", "tracker.example"),
        ("https://tracker.example/r#{repo}", "tracker.example"),
        ("https://tracker.example/{repo}/{repo}", "tracker.example"),
        ("https://tracker.example/すべて", "tracker.example"),
        ("http://[::1]:9/{repo}", "[::1]:9"),
    ];

    /// 芯が捨てる link の型（JSON Schema の型も断る）。host・port の所の置き字と、置き字の形の悪い物。
    const LINKS_NG: &[&str] = &[
        "https://tracker.example{repo}/x",
        "https://tracker.example{repo}",
        "https://{repo}.tracker.example/",
        "https://tracker.example:{repo}/",
        "https://{repo}/",
        "https://tracker.example/{repo",
        "https://tracker.example/repo}",
        "https://tracker.example/{}",
        "https://tracker.example/{1repo}",
        "https://tracker.example/{re-po}",
        "https://tracker.example/{{repo}}",
        "https://127.0.0.1:9@evil.example/{repo}",
        "https://tracker.example/a b/{repo}",
        "https://tracker.example\\.evil.example/{repo}",
        "javascript:alert('{repo}')",
        "/items/{repo}",
        "HTTPS://tracker.example/{repo}",
        "",
    ];

    /// 小さい frame の名の欄（`repo`）に links を書いた物。
    fn with_links(links: Value) -> Value {
        let mut v = minimal();
        v["fields"][1]["links"] = links;
        v
    }

    fn links_of(v: Value) -> Vec<Link> {
        let frame = read(v).unwrap_or_else(|e| panic!("{e}"));
        frame.fields[1].links.clone()
    }

    #[test]
    fn 列の_links_を読み_型と_host_と名と出さない値を持つ() {
        for &(url, host) in LINKS_OK {
            let links = links_of(with_links(json!([{"url": url}])));
            assert_eq!(links.len(), 1, "{url}");
            assert_eq!(links[0].url, url, "{url}");
            assert_eq!(links[0].host, host, "{url}");
            assert_eq!(links[0].label, Text::default(), "{url}");
            assert!(links[0].except.is_empty(), "{url}");
        }
        let links = links_of(with_links(json!([{
            "url": "https://tracker.example/repos/{repo}",
            "label": {"ja": "repo の記録", "en": "Repo history"},
            "except": ["（無し）", "-"]
        }])));
        assert_eq!(
            links,
            vec![Link {
                url: "https://tracker.example/repos/{repo}".into(),
                host: "tracker.example".into(),
                label: Text {
                    ja: Some("repo の記録".into()),
                    en: Some("Repo history".into())
                },
                except: vec!["（無し）".into(), "-".into()],
            }]
        );
        // 書かなければ無い。
        assert!(links_of(minimal()).is_empty());
    }

    #[test]
    fn 受ける形でない_link_の型は_その項だけを捨てる() {
        for &url in LINKS_NG {
            let v = with_links(json!([{"url": url}, {"url": "https://tracker.example/{repo}"}]));
            let frame = read(v).unwrap_or_else(|e| panic!("{url:?}: {e}"));
            assert_eq!(frame.fields.len(), 3, "{url:?}");
            assert_eq!(frame.fields[1].links.len(), 1, "{url:?}");
            assert_eq!(
                frame.fields[1].links[0].url, "https://tracker.example/{repo}",
                "{url:?}"
            );
        }
    }

    #[test]
    fn 置き字の列は_同じ_frame_の名の欄の字か整数の列だけ_隠した列も使える() {
        let mut v = minimal();
        v["fields"].as_array_mut().unwrap().push(
            json!({"name": "repoId", "type": "integer", "role": "dimension", "hidden": true}),
        );
        v["values"].as_array_mut().unwrap().push(json!([7, 8]));
        // 量の整数の列（束ねた点では足した数になる）は、置き字に受けない。
        v["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "count", "type": "integer", "role": "measure"}));
        v["values"].as_array_mut().unwrap().push(json!([1, 2]));
        v["fields"][1]["links"] = json!([
            {"url": "https://tracker.example/ids/{repoId}"},
            {"url": "https://tracker.example/{nothing}"},
            {"url": "https://tracker.example/{minutes}"},
            {"url": "https://tracker.example/{time}"},
            {"url": "https://tracker.example/count/{count}"}
        ]);
        let frame = read(v).unwrap();
        let urls: Vec<&str> = frame.fields[1]
            .links
            .iter()
            .map(|l| l.url.as_str())
            .collect();
        assert_eq!(urls, ["https://tracker.example/ids/{repoId}"]);
    }

    #[test]
    fn 捨てた列を置き字にした型は捨てる() {
        // 知らない語の列（後の版の型）は捨てるので、それを置き字にした link も捨てる。
        let mut v = minimal();
        v["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "later", "type": "uuid", "role": "dimension"}));
        v["values"].as_array_mut().unwrap().push(json!(["a", "b"]));
        v["fields"][1]["links"] = json!([{"url": "https://tracker.example/{later}"}]);
        assert!(read(v).unwrap().fields[1].links.is_empty());
    }

    #[test]
    fn 一つの列の_link_は_4_つまで() {
        let items: Vec<Value> = (0..6)
            .map(|i| json!({"url": format!("https://tracker.example/{i}/{{repo}}")}))
            .collect();
        let links = links_of(with_links(json!(items)));
        let urls: Vec<&str> = links.iter().map(|l| l.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://tracker.example/0/{repo}",
                "https://tracker.example/1/{repo}",
                "https://tracker.example/2/{repo}",
                "https://tracker.example/3/{repo}",
            ]
        );
    }

    #[test]
    fn 形の悪い名と出さない値の項は_その項だけを捨てる() {
        let sixteen: Vec<String> = (0..16).map(|i| i.to_string()).collect();
        let seventeen: Vec<String> = (0..17).map(|i| i.to_string()).collect();
        for (bad, why) in [
            (json!({"url": 3}), "url が字でない"),
            (json!({}), "url が無い"),
            (
                json!("https://tracker.example/{repo}"),
                "項が object でない",
            ),
            (
                json!({"url": "https://tracker.example/{repo}", "label": "名"}),
                "label が object でない",
            ),
            (
                json!({"url": "https://tracker.example/{repo}", "label": {"ja": 1}}),
                "label の字が字でない",
            ),
            (
                json!({"url": "https://tracker.example/{repo}", "except": "（無し）"}),
                "except が配列でない",
            ),
            (
                json!({"url": "https://tracker.example/{repo}", "except": [1]}),
                "except に字でない項",
            ),
            (
                json!({"url": "https://tracker.example/{repo}", "except": seventeen}),
                "except が 16 を越える",
            ),
        ] {
            let v = with_links(json!([bad, {"url": "https://tracker.example/ok/{repo}"}]));
            let links = links_of(v);
            assert_eq!(links.len(), 1, "{why}");
            assert_eq!(links[0].url, "https://tracker.example/ok/{repo}", "{why}");
        }
        let links = links_of(with_links(
            json!([{"url": "https://tracker.example/{repo}", "except": sixteen}]),
        ));
        assert_eq!(links[0].except.len(), 16);
    }

    #[test]
    fn 配列でない_links_は型の誤り() {
        assert_eq!(
            err(with_links(json!({"url": "https://tracker.example/{repo}"}))),
            FrameError::Type {
                at: "fields[1].links".into(),
                want: "配列"
            }
        );
    }

    fn link(url: &str, except: &[&str]) -> Link {
        let links = links_of(with_links(json!([{"url": url, "except": except}])));
        links
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("受けない: {url}"))
    }

    #[test]
    fn 値を_url_の_1_段として逃がして埋める() {
        let l = link("https://tracker.example/repos/{repo}?from={repo}", &[]);
        let fill = |value: &str| l.fill(|name| (name == "repo").then(|| value.to_owned()));
        assert_eq!(
            fill("t-ytmq").as_deref(),
            Some("https://tracker.example/repos/t-ytmq?from=t-ytmq")
        );
        assert_eq!(
            fill("a/b?c#d%e f").as_deref(),
            Some("https://tracker.example/repos/a%2Fb%3Fc%23d%25e%20f?from=a%2Fb%3Fc%23d%25e%20f")
        );
        assert_eq!(
            fill("課題").as_deref(),
            Some("https://tracker.example/repos/%E8%AA%B2%E9%A1%8C?from=%E8%AA%B2%E9%A1%8C")
        );
        // 英数字と - . _ ~ は逃がさない。
        assert_eq!(
            fill("a.b_c-d~e").as_deref(),
            Some("https://tracker.example/repos/a.b_c-d~e?from=a.b_c-d~e")
        );
    }

    #[test]
    fn 値が無い_空_点_点点_出さない値なら_link_を出さない() {
        let l = link("https://tracker.example/repos/{repo}", &["（無し）"]);
        for value in [None, Some(""), Some("."), Some(".."), Some("（無し）")] {
            assert_eq!(l.fill(|_| value.map(str::to_owned)), None, "{value:?}");
        }
        // 照らすのは逃がす前の字。
        assert_eq!(
            l.fill(|_| Some("（無し）x".into())).as_deref(),
            Some("https://tracker.example/repos/%EF%BC%88%E7%84%A1%E3%81%97%EF%BC%89x")
        );
        // 置き字が 2 つなら、どれか 1 つでも無ければ出さない。
        let two = Link {
            url: "https://tracker.example/{repo}/{repoId}".into(),
            host: "tracker.example".into(),
            label: Text::default(),
            except: Vec::new(),
        };
        assert_eq!(
            two.fill(|name| (name == "repo").then(|| "a".to_owned())),
            None
        );
    }

    #[test]
    fn 埋めた_url_の_host_が型の_host_と違えば出さない() {
        // 読む道からは作れない Link（欄は pub）でも、fill の 2 度目の照らしが止める。
        let odd = Link {
            url: "https://tracker.example/{repo}".into(),
            host: "other.example".into(),
            label: Text::default(),
            except: Vec::new(),
        };
        assert_eq!(odd.fill(|_| Some("a".into())), None);
    }

    #[test]
    fn 置き字の無い型は_そのまま開く() {
        let l = link("https://tracker.example/help", &[]);
        assert_eq!(
            l.fill(|_| None).as_deref(),
            Some("https://tracker.example/help")
        );
    }

    #[test]
    fn 整数の値は小数の無い字にする() {
        assert_eq!(link_number(7.0).as_deref(), Some("7"));
        assert_eq!(link_number(-12.0).as_deref(), Some("-12"));
        assert_eq!(link_number(7.5), None);
        assert_eq!(link_number(f64::NAN), None);
    }

    #[test]
    fn 列の_links_を書き_読み戻せる() {
        let frame = read(with_links(json!([{
            "url": "https://tracker.example/repos/{repo}",
            "label": {"ja": "repo の記録"},
            "except": ["（無し）"]
        }, {"url": "https://tracker.example/r/{repo}"}])))
        .unwrap();
        let json = frame.to_json();
        assert_eq!(
            json["fields"][1]["links"],
            json!([
                {"url": "https://tracker.example/repos/{repo}", "label": {"ja": "repo の記録"}, "except": ["（無し）"]},
                {"url": "https://tracker.example/r/{repo}"}
            ])
        );
        round_trip(&frame);
        // links の無い列は書かない。
        assert_eq!(
            read(minimal()).unwrap().to_json()["fields"][1].get("links"),
            None
        );
    }

    #[test]
    fn json_schema_の_links_の型は_芯と同じ字を受け_断る() {
        let schema: Value = serde_json::from_str(include_str!(
            "../../../docs/src/protocol/hexascope-1.schema.json"
        ))
        .unwrap();
        let links = &schema["properties"]["fields"]["items"]["properties"]["links"];
        assert_eq!(links["type"], "array", "Schema の links が配列でない");
        assert_eq!(links["maxItems"], MAX_LINKS);
        let item = &links["items"];
        assert_eq!(item["required"], json!(["url"]));
        let pattern = item["properties"]["url"]["pattern"]
            .as_str()
            .expect("Schema の links の url に pattern が無い");
        let re = regex::Regex::new(pattern).unwrap();
        for &(url, _) in LINKS_OK {
            assert!(re.is_match(url), "Schema が受けない: {url:?}");
        }
        for &url in LINKS_NG {
            assert!(!re.is_match(url), "Schema が受けてしまう: {url:?}");
        }
        // term で断る字は、link の型でも断る（置き字の無い型として）。
        for &url in TERMS_NG {
            assert!(!re.is_match(url), "Schema が受けてしまう: {url:?}");
        }
        let except = &item["properties"]["except"];
        assert_eq!(except["type"], "array");
        assert_eq!(except["items"]["type"], "string");
        assert_eq!(except["maxItems"], 16);
    }

    #[test]
    fn 結びの例の課題の列は_link_を持つ() {
        let issues = Frame::parse(ISSUES).unwrap();
        let i = issues.index("issue").unwrap();
        assert_eq!(issues.fields[i].links.len(), 1);
        assert_eq!(issues.fields[i].links[0].host, "tracker.example");
        assert_eq!(
            issues.fields[i].links[0]
                .fill(|name| (name == "issue").then(|| "t-101".to_owned()))
                .as_deref(),
            Some("https://tracker.example/issues/t-101")
        );
    }

    #[test]
    fn 小数の無い数の_decimals_を読む() {
        for (decimals, want) in [
            (json!(2.0), Decimals::Fixed(2)),
            (
                json!({"min": 2.0, "max": 6.0}),
                Decimals::Range { min: 2, max: 6 },
            ),
        ] {
            let mut v = minimal();
            v["fields"][2]["decimals"] = decimals.clone();
            assert_eq!(
                read(v).unwrap().fields[2].decimals,
                Some(want),
                "{decimals}"
            );
        }
        for decimals in [json!(12.5), json!(13.0), json!({"min": 6.0, "max": 2.0})] {
            let mut v = minimal();
            v["fields"][2]["decimals"] = decimals.clone();
            assert_eq!(err(v), FrameError::Decimals("minutes".into()), "{decimals}");
        }
    }

    #[test]
    fn 暦の長さも_0_なら読めない() {
        for text in ["P0Y", "P0M", "P0W", "P0Y0M", "P0MT0S"] {
            assert_eq!(length(text), None, "{text}");
        }
        assert_eq!(length("P0Y1M"), Some(Length::Calendar));
    }

    #[test]
    fn _1970_年より前の時刻は_ミリ秒を切り下げる() {
        let mut v = minimal();
        v["values"][0] = json!(["1969-12-31T23:59:59.9995Z", "1969-12-31T23:59:58.500Z"]);
        let frame = read(v).unwrap();
        assert_eq!(frame.columns[0], Column::Time(vec![Some(-1), Some(-1500)]));
    }

    #[test]
    fn 知らない欄は捨てて読む() {
        let mut v = minimal();
        v["entity"] = json!("later");
        v["source"]["icon"] = json!("x");
        v["fields"][1]["entity"] = json!({"of": "repo"});
        v["hints"] = json!({"joined": [1, 2], "defaults": {"table": {"x": "time"}}});
        let frame = read(v).unwrap();
        assert_eq!(frame.fields.len(), 3);
        assert_eq!(frame.hints, Hints::default());
    }

    #[test]
    fn 値の無い所は_どの型の列でも_null_でよい() {
        let mut v = with_field(
            json!({"name": "n", "type": "integer", "role": "measure"}),
            json!([null, 3]),
        );
        v["values"][0][0] = Value::Null;
        v["values"][1][1] = Value::Null;
        v["values"][2][0] = Value::Null;
        let frame = read(v).unwrap();
        assert_eq!(
            frame.columns[0],
            Column::Time(vec![None, Some(1_796_117_400_000)])
        );
        assert_eq!(
            frame.columns[1],
            Column::Text(vec![Some("uraitakahito/hexascope".into()), None])
        );
        assert_eq!(frame.columns[2], Column::Number(vec![None, Some(4.0)]));
        assert_eq!(frame.columns[3], Column::Number(vec![None, Some(3.0)]));
    }

    #[test]
    fn 整数の列は_小数の無い数を読み_小数のある数は誤り() {
        let field = json!({"name": "n", "type": "integer", "role": "measure"});
        let frame = read(with_field(field.clone(), json!([7, 4.0]))).unwrap();
        assert_eq!(frame.columns[3], Column::Number(vec![Some(7.0), Some(4.0)]));
        assert!(matches!(
            err(with_field(field, json!([7, 4.5]))),
            FrameError::Value { ref field, row: 1, .. } if field == "n"
        ));
    }

    #[test]
    fn 比の列は_送られた値を捨てる() {
        let field = json!({"name": "per", "type": "number", "role": "measure", "agg": {"ratio": ["minutes", "minutes2"]}});
        let mut v = with_field(
            json!({"name": "minutes2", "type": "number", "role": "measure"}),
            json!([1, 2]),
        );
        v["fields"].as_array_mut().unwrap().push(field);
        v["values"].as_array_mut().unwrap().push(json!([3.5, "字"]));
        let frame = read(v).unwrap();
        assert_eq!(frame.columns[4], Column::Number(vec![None, None]));
        assert_eq!(
            frame.fields[4].agg,
            Agg::Ratio {
                numerator: 2,
                denominator: 3
            }
        );
    }

    #[test]
    fn 手がかりの_無い列_役の合わない列_知らない語は捨てる() {
        let mut v = minimal();
        v["hints"] = json!({
            "defaults": {
                "scatter": {"x": "time", "y": "nothing", "z": "minutes", "color": "repo", "size": "repo", "shape": "repo"},
                "space": {"x": 3, "y": "minutes", "size": "minutes"}
            },
            "primary": "repo",
            "explain": {"field": "minutes", "docs": DOCS},
            "views": ["table", "space", "space"]
        });
        let frame = read(v).unwrap();
        assert_eq!(
            frame.hints.scatter,
            Slots {
                x: Some(0),
                color: Some(1),
                ..Slots::default()
            }
        );
        assert_eq!(
            frame.hints.space,
            Slots {
                y: Some(2),
                size: Some(2),
                ..Slots::default()
            }
        );
        assert_eq!(frame.hints.primary, None);
        assert_eq!(frame.hints.explain, None);
        assert_eq!(frame.hints.views, Some(vec![ViewName::Space]));
    }

    #[test]
    fn 手がかりの_primary_が隠した_measure_の列なら捨てる() {
        let mut v = with_field(
            json!({"name": "secret", "type": "number", "role": "measure", "hidden": true}),
            json!([1.0, 2.0]),
        );
        v["hints"] = json!({"primary": "secret"});
        assert_eq!(read(v.clone()).unwrap().hints.primary, None);
        // 隠していなければ使う。
        v["fields"][3]["hidden"] = json!(false);
        assert_eq!(read(v).unwrap().hints.primary, Some(3));
    }

    #[test]
    fn 手がかりの形が違っても捨てて読む() {
        for hints in [
            json!("scatter"),
            json!({"defaults": [1], "primary": 3, "explain": "agent", "views": "scatter"}),
            json!({"explain": {"field": "repo"}}),
            json!({"views": [1, "nope"]}),
        ] {
            let mut v = minimal();
            v["hints"] = hints.clone();
            let frame = read(v).unwrap_or_else(|e| panic!("{hints}: {e}"));
            assert_eq!(frame.hints, Hints::default(), "{hints}");
        }
    }

    #[test]
    fn 手がかりの_tables_はデータソースの表の一覧で_形の悪い項と_2_度目の名を捨てて読む() {
        let table = |name: &str, ja: Option<&str>, en: Option<&str>| SourceTable {
            name: name.to_owned(),
            label: Text {
                ja: ja.map(str::to_owned),
                en: en.map(str::to_owned),
            },
        };
        let mut v = minimal();
        v["hints"] = json!({"tables": [
            {"name": "usage", "label": {"ja": "使用量", "en": "Usage"}},
            {"name": "events", "label": {"en": "Events"}, "rows": 3},
            {"name": "work"},
            // 捨てる項: 名の形が違う・名が無い・項が物でない・2 度目の名。
            {"name": "Bad"},
            {"label": {"ja": "名の無い表"}},
            "usage",
            {"name": "usage", "label": {"ja": "2 度目"}},
            // 見せる名の形が違えば、見せる名だけを捨てる（表は残す）。
            {"name": "odd", "label": "Odd"},
            {"name": "half", "label": {"ja": 1, "en": "Half"}},
        ]});
        let frame = read(v).unwrap();
        assert_eq!(
            frame.hints.tables,
            vec![
                table("usage", Some("使用量"), Some("Usage")),
                table("events", None, Some("Events")),
                table("work", None, None),
                table("odd", None, None),
                table("half", None, Some("Half")),
            ]
        );
        // 書いた frame を読み直しても同じ（見せる名の無い表は、`label` を書かない）。
        let written = serde_json::to_value(&frame).unwrap();
        assert_eq!(
            written["hints"]["tables"][0],
            json!({"name": "usage", "label": {"ja": "使用量", "en": "Usage"}})
        );
        assert_eq!(written["hints"]["tables"][2], json!({"name": "work"}));
        assert_eq!(read(written).unwrap().hints.tables, frame.hints.tables);

        // 並びでない・みな捨てた・書かれていない時は、空（表の一覧を述べないデータソース）。
        for tables in [
            json!("usage"),
            json!({"name": "usage"}),
            json!([1, {"name": "Bad"}]),
        ] {
            let mut v = minimal();
            v["hints"] = json!({"tables": tables.clone()});
            assert_eq!(read(v).unwrap().hints, Hints::default(), "{tables}");
        }
        assert_eq!(read(minimal()).unwrap().hints.tables, vec![]);
    }

    #[test]
    fn json_schema_の手がかりの_tables_の型は_芯と同じ名を受け_断る() {
        let schema: Value = serde_json::from_str(include_str!(
            "../../../docs/src/protocol/hexascope-1.schema.json"
        ))
        .unwrap();
        let tables = &schema["properties"]["hints"]["properties"]["tables"];
        assert_eq!(tables["type"], "array", "Schema の hints に tables が無い");
        let item = &tables["items"];
        assert_eq!(item["required"], json!(["name"]));
        let pattern = item["properties"]["name"]["pattern"]
            .as_str()
            .expect("Schema の tables の name に pattern が無い");
        let re = regex::Regex::new(pattern).unwrap();
        for name in ["usage", "runs-2", "2026", "a"] {
            assert!(slug(name) && re.is_match(name), "{name}");
        }
        for name in ["", "Usage", "-usage", "usage_events", "使用量", "a b"] {
            assert!(!slug(name) && !re.is_match(name), "{name:?}");
        }
        // 見せる名は、結びの見せる名と同じ形（`ja`・`en` の字）。
        assert_eq!(
            item["properties"]["label"],
            schema["properties"]["hints"]["properties"]["joined"]["items"]["properties"]["label"]
        );
    }

    #[test]
    fn 解説の_url_は設定と同じ字の時だけ使う() {
        let explain = Explain {
            field: 0,
            docs: DOCS.into(),
        };
        assert!(explain.allowed(Some(DOCS)));
        assert!(!explain.allowed(Some("https://uraitakahito.github.io/roster/agents.json?x")));
        assert!(!explain.allowed(Some("https://example.com/agents.json")));
        assert!(!explain.allowed(None));
    }

    #[test]
    fn 長さは日_時_分_秒を読み_暦の長さは分けて返す() {
        let fixed = [
            ("PT10M", 600_000),
            ("PT1H", 3_600_000),
            ("P1D", 86_400_000),
            ("PT30S", 30_000),
            ("P1DT2H3M4S", 93_784_000),
            ("PT90M", 5_400_000),
        ];
        for (text, ms) in fixed {
            assert_eq!(length(text), Some(Length::Fixed(ms)), "{text}");
        }
        for text in ["P1W", "P1M", "P2Y", "P1Y2M3D", "P1MT10M"] {
            assert_eq!(length(text), Some(Length::Calendar), "{text}");
        }
        for text in [
            "", "P", "PT", "PT0S", "P0D", "10M", "PT1.5S", "PT-1M", "P1DT", "PT1M1H", "PT1H1H",
            "pt10m", "PT10", "P1H", "P1D1Y", "PTM", "P1DT1D",
        ] {
            assert_eq!(length(text), None, "{text}");
        }
    }

    #[test]
    fn 本文と頭の誤り() {
        assert!(matches!(
            Frame::parse("not json").unwrap_err(),
            FrameError::Json(_)
        ));
        assert!(matches!(
            Frame::parse("[1]").unwrap_err(),
            FrameError::NotObject
        ));

        let mut v = minimal();
        v["protocol"] = json!("hexascope/2");
        let e = err(v);
        assert_eq!(e, FrameError::Protocol(Some("hexascope/2".into())));
        assert!(e.to_string().contains("hexascope/2"), "{e}");

        let mut v = minimal();
        v.as_object_mut().unwrap().remove("protocol");
        assert_eq!(err(v), FrameError::Protocol(None));

        let mut v = minimal();
        v["protocol"] = json!(1);
        assert_eq!(err(v), FrameError::Protocol(Some("1".into())));
    }

    #[test]
    fn 要る欄の欠け() {
        for at in ["source.name", "from", "to", "fields", "values"] {
            let mut v = minimal();
            match at.split_once('.') {
                Some((outer, key)) => v[outer].as_object_mut().unwrap().remove(key),
                None => v.as_object_mut().unwrap().remove(at),
            };
            assert_eq!(err(v), FrameError::Missing(at.into()), "{at}");
        }
        let mut v = minimal();
        v.as_object_mut().unwrap().remove("source");
        assert_eq!(err(v), FrameError::Missing("source".into()));
        let mut v = minimal();
        v["fields"][0].as_object_mut().unwrap().remove("type");
        assert_eq!(err(v), FrameError::Missing("fields[0].type".into()));
    }

    #[test]
    fn 知っている欄の_json_の型の違い() {
        let cases: [(&str, Value, &str); 7] = [
            ("from", json!(1), "from"),
            ("next", json!(3), "next"),
            ("truncated", json!("yes"), "truncated"),
            ("truncatedBy", json!(false), "truncatedBy"),
            ("fields", json!({}), "fields"),
            ("values", json!("x"), "values"),
            ("source", json!("castlist"), "source"),
        ];
        for (key, value, at) in cases {
            let mut v = minimal();
            v[key] = value;
            assert!(
                matches!(err(v), FrameError::Type { at: ref got, .. } if got == at),
                "{key}"
            );
        }
        let mut v = minimal();
        v["fields"][2]["log"] = json!("true");
        assert!(matches!(err(v), FrameError::Type { ref at, .. } if at == "fields[2].log"));
        let mut v = minimal();
        v["fields"][2]["label"] = json!({"ja": 1});
        assert!(matches!(err(v), FrameError::Type { ref at, .. } if at == "fields[2].label.ja"));
        let mut v = minimal();
        v["from"] = json!("2026-12-01");
        assert!(matches!(err(v), FrameError::Timestamp { ref at, .. } if at == "from"));
    }

    #[test]
    fn データソースと表の名の字の誤り() {
        for name in ["CI", "ci_runs", "", "-ci", "ci runs"] {
            let mut v = minimal();
            v["source"]["name"] = json!(name);
            assert_eq!(
                err(v),
                FrameError::Slug {
                    at: "source.name".into(),
                    value: name.into()
                },
                "{name}"
            );
            let mut v = minimal();
            v["table"] = json!(name);
            assert_eq!(
                err(v),
                FrameError::Slug {
                    at: "table".into(),
                    value: name.into()
                },
                "{name}"
            );
        }
    }

    #[test]
    fn 列の名の誤りと重なり() {
        for name in ["1st", "_x", "a-b", "", "名"] {
            assert_eq!(
                err(with_field(
                    json!({"name": name, "type": "number", "role": "measure"}),
                    json!([1, 2])
                )),
                FrameError::FieldName(name.into()),
                "{name}"
            );
        }
        assert_eq!(
            err(with_field(
                json!({"name": "repo", "type": "string", "role": "dimension"}),
                json!(["a", "b"])
            )),
            FrameError::DuplicateField("repo".into())
        );
    }

    #[test]
    fn 知らない型_役_まとめ方の列は捨て_ほかの列で読む() {
        for field in [
            json!({"name": "b", "type": "boolean", "role": "dimension"}),
            json!({"name": "b", "type": "string", "role": "label"}),
            json!({"name": "b", "type": "number", "role": "measure", "agg": "count"}),
            json!({"name": "b", "type": "number", "role": "measure", "agg": {"quantile": 0.9}}),
        ] {
            let mut v = minimal();
            v["fields"].as_array_mut().unwrap().insert(1, field.clone());
            v["values"]
                .as_array_mut()
                .unwrap()
                .insert(1, json!([true, {"x": 1}]));
            v["hints"] = json!({"defaults": {"scatter": {"x": "b", "y": "minutes", "color": "repo"}}, "primary": "minutes"});
            let frame = read(v).unwrap_or_else(|e| panic!("{field}: {e}"));
            let names: Vec<&str> = frame.fields.iter().map(|f| f.name.as_str()).collect();
            assert_eq!(names, ["time", "repo", "minutes"], "{field}");
            assert_eq!(frame.columns.len(), 3, "{field}");
            assert_eq!(
                frame.columns[2],
                Column::Number(vec![Some(12.5), Some(4.0)]),
                "{field}"
            );
            // 列の番号は、残した列の中の位置。
            assert_eq!(
                frame.hints.scatter,
                Slots {
                    y: Some(2),
                    color: Some(1),
                    ..Slots::default()
                },
                "{field}"
            );
            assert_eq!(frame.hints.primary, Some(2), "{field}");
        }
    }

    #[test]
    fn 捨てた列を指す比の列も捨てる() {
        let mut v = with_field(
            json!({"name": "runs", "type": "count", "role": "measure"}),
            json!([1, 2]),
        );
        v["fields"].as_array_mut().unwrap().push(
            json!({"name": "per", "type": "number", "role": "measure", "agg": {"ratio": ["minutes", "runs"]}}),
        );
        v["values"]
            .as_array_mut()
            .unwrap()
            .push(json!([null, null]));
        v["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "minutes2", "type": "number", "role": "measure", "agg": "max"}));
        v["values"].as_array_mut().unwrap().push(json!([1, 2]));
        let frame = read(v).unwrap();
        let names: Vec<&str> = frame.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["time", "repo", "minutes", "minutes2"]);
        assert_eq!(frame.columns[3], Column::Number(vec![Some(1.0), Some(2.0)]));
    }

    #[test]
    fn 捨てる列でも_名と_values_の長さは確かめる() {
        assert_eq!(
            err(with_field(
                json!({"name": "repo", "type": "boolean", "role": "dimension"}),
                json!([1, 2])
            )),
            FrameError::DuplicateField("repo".into())
        );
        assert_eq!(
            err(with_field(
                json!({"name": "b", "type": "boolean", "role": "dimension"}),
                json!([1])
            )),
            FrameError::Length {
                field: "b".into(),
                len: 1,
                want: 2
            }
        );
    }

    #[test]
    fn 時刻の役の列の誤り() {
        assert_eq!(
            err(with_field(
                json!({"name": "end", "type": "datetime", "role": "time"}),
                json!([null, null])
            )),
            FrameError::SecondTime("end".into())
        );
        let mut v = minimal();
        v["fields"][0]["type"] = json!("string");
        assert_eq!(err(v), FrameError::TimeNotDatetime("time".into()));
    }

    #[test]
    fn 単位と通貨の両方は誤り() {
        let mut v = minimal();
        v["fields"][2]["currency"] = json!("USD");
        assert_eq!(err(v), FrameError::UnitAndCurrency("minutes".into()));
    }

    #[test]
    fn 正でない_floor_と_桁の外の_decimals_は誤り() {
        for floor in [json!(0), json!(-1), json!(0.0)] {
            let mut v = minimal();
            v["fields"][2]["floor"] = floor.clone();
            assert_eq!(err(v), FrameError::Floor("minutes".into()), "{floor}");
        }
        let mut v = minimal();
        v["fields"][2]["floor"] = json!("1");
        assert!(matches!(err(v), FrameError::Type { ref at, .. } if at == "fields[2].floor"));
        for decimals in [
            json!(13),
            json!(-1),
            json!(1.5),
            json!("2"),
            json!({"min": 4, "max": 2}),
            json!({"min": 2}),
            json!({"min": 0, "max": 13}),
        ] {
            let mut v = minimal();
            v["fields"][2]["decimals"] = decimals.clone();
            assert_eq!(err(v), FrameError::Decimals("minutes".into()), "{decimals}");
        }
        for (decimals, want) in [
            (json!(0), Decimals::Fixed(0)),
            (json!(12), Decimals::Fixed(12)),
            (
                json!({"min": 3, "max": 3}),
                Decimals::Range { min: 3, max: 3 },
            ),
        ] {
            let mut v = minimal();
            v["fields"][2]["decimals"] = decimals.clone();
            assert_eq!(
                read(v).unwrap().fields[2].decimals,
                Some(want),
                "{decimals}"
            );
        }
    }

    #[test]
    fn 束ねる枠の誤り() {
        let mut v = minimal();
        v["fields"][2]["bucket"] = json!("PT10M");
        assert_eq!(err(v), FrameError::BucketNotTime("minutes".into()));
        for bucket in ["10m", "PT0S", "PT1.5S"] {
            let mut v = minimal();
            v["fields"][0]["bucket"] = json!(bucket);
            assert_eq!(
                err(v),
                FrameError::Bucket {
                    field: "time".into(),
                    value: bucket.into()
                },
                "{bucket}"
            );
        }
        // 暦の長さは、決めるまで受けず、bucket の無い列として読む。
        for bucket in ["P1W", "P1M", "P1Y"] {
            let mut v = minimal();
            v["fields"][0]["bucket"] = json!(bucket);
            assert_eq!(read(v).unwrap().fields[0].bucket_ms, None, "{bucket}");
        }
        let mut v = minimal();
        v["fields"][0]["bucket"] = json!("P1D");
        assert_eq!(read(v).unwrap().fields[0].bucket_ms, Some(86_400_000));
    }

    #[test]
    fn 隠す列を読む_無ければ隠さない() {
        let mut v = minimal();
        v["fields"][1]["hidden"] = json!(true);
        v["fields"][1]["key"] = json!(true);
        let frame = read(v).unwrap();
        assert!(frame.fields[1].hidden);
        assert!(frame.fields[1].key);
        assert!(!frame.fields[0].hidden);
        assert!(!frame.fields[2].hidden);
        let mut v = minimal();
        v["fields"][1]["hidden"] = json!("yes");
        assert_eq!(
            err(v),
            FrameError::Type {
                at: "fields[1].hidden".into(),
                want: "真偽",
            }
        );
    }

    #[test]
    fn 名の欄でない鍵は誤り() {
        let mut v = minimal();
        v["fields"][2]["key"] = json!(true);
        assert_eq!(err(v), FrameError::KeyNotDimension("minutes".into()));
        let mut v = minimal();
        v["fields"][0]["key"] = json!(true);
        assert_eq!(err(v), FrameError::KeyNotDimension("time".into()));
        // 偽の鍵は、どの役でも書いてよい。
        let mut v = minimal();
        v["fields"][2]["key"] = json!(false);
        assert!(read(v).is_ok());
    }

    #[test]
    fn 役に合わないまとめ方と形の崩れたまとめ方() {
        for (i, agg) in [
            (1, json!("sum")),
            (1, json!("max")),
            (1, json!("min")),
            (1, json!("median")),
            (1, json!({"ratio": ["minutes", "minutes"]})),
            (0, json!("latest")),
            (0, json!("sum")),
        ] {
            let mut v = minimal();
            v["fields"][i]["agg"] = agg.clone();
            assert!(matches!(err(v), FrameError::AggRole { .. }), "{i} {agg}");
        }
        for agg in [
            json!(3),
            json!(["sum"]),
            json!({"ratio": ["minutes"]}),
            json!({"ratio": ["minutes", 1]}),
            json!({"ratio": "minutes"}),
        ] {
            let mut v = minimal();
            v["fields"][2]["agg"] = agg.clone();
            assert_eq!(err(v), FrameError::BadAgg("minutes".into()), "{agg}");
        }
        // measure は、どのまとめ方も使え、名の欄は latest を使える。
        for agg in ["sum", "max", "min", "latest", "median"] {
            let mut v = minimal();
            v["fields"][2]["agg"] = json!(agg);
            assert!(read(v).is_ok(), "{agg}");
        }
        let mut v = minimal();
        v["fields"][1]["agg"] = json!("latest");
        assert!(read(v).is_ok());
    }

    #[test]
    fn 比の誤り() {
        let ratio = |num: &str, den: &str| {
            with_field(
                json!({"name": "per", "type": "number", "role": "measure", "agg": {"ratio": [num, den]}}),
                json!([null, null]),
            )
        };
        for (num, den) in [
            ("nothing", "minutes"),
            ("minutes", "nothing"),
            ("repo", "minutes"),
            ("minutes", "time"),
            ("per", "minutes"),
            ("minutes", "per"),
        ] {
            assert!(
                matches!(err(ratio(num, den)), FrameError::Ratio { ref field, .. } if field == "per"),
                "{num} {den}"
            );
        }
        // 比を指す比も読まない（値を持たない列で割れない）。
        let mut v = ratio("minutes", "minutes");
        v["fields"].as_array_mut().unwrap().push(
            json!({"name": "per2", "type": "number", "role": "measure", "agg": {"ratio": ["per", "minutes"]}}),
        );
        v["values"]
            .as_array_mut()
            .unwrap()
            .push(json!([null, null]));
        assert!(matches!(err(v), FrameError::Ratio { ref field, .. } if field == "per2"));
    }

    #[test]
    fn 数の役の列は数の型() {
        assert_eq!(
            err(with_field(
                json!({"name": "s", "type": "string", "role": "measure"}),
                json!(["a", "b"])
            )),
            FrameError::MeasureNotNumber("s".into())
        );
    }

    #[test]
    fn 列の数と長さの違い() {
        let mut v = minimal();
        v["values"].as_array_mut().unwrap().pop();
        assert_eq!(
            err(v),
            FrameError::Count {
                fields: 3,
                values: 2
            }
        );
        let mut v = minimal();
        v["values"][1].as_array_mut().unwrap().pop();
        assert_eq!(
            err(v),
            FrameError::Length {
                field: "repo".into(),
                len: 1,
                want: 2
            }
        );
        let mut v = minimal();
        v["values"][2] = json!(12.5);
        assert!(matches!(err(v), FrameError::Type { ref at, .. } if at == "values[2]"));
    }

    #[test]
    fn 列の型に合わない値() {
        for (i, value) in [
            (0, json!("2026-12-01 09:00")),
            (0, json!(1_764_581_400_000_i64)),
            (1, json!(3)),
            (2, json!("12.5")),
            (2, json!(true)),
        ] {
            let mut v = minimal();
            v["values"][i][1] = value.clone();
            let name = ["time", "repo", "minutes"][i];
            assert!(
                matches!(err(v), FrameError::Value { ref field, row: 1, .. } if field == name),
                "{i} {value}"
            );
        }
    }

    /// 書いて読み戻すと、同じ frame になる。
    fn round_trip(frame: &Frame) {
        // server が答えを書く道（serde で、そのまま字に書く）。
        let text = serde_json::to_string(frame).unwrap();
        let back = Frame::parse(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
        assert_eq!(&back, frame, "{text}");
        // JSON の値にしても、同じ中身。
        assert_eq!(
            serde_json::from_str::<Value>(&text).unwrap(),
            frame.to_json()
        );
    }

    #[test]
    fn 書いて読み戻すと同じ_例の使用量の_frame_と手引きの小さい_frame() {
        round_trip(&Frame::parse(EXAMPLE).unwrap());
        round_trip(&read(minimal()).unwrap());
    }

    #[test]
    fn 書いた_json_は決まりの形_列は配列_時刻は_utc_のミリ秒_整数は整数_無い値は_null() {
        let frame = Frame::parse(EXAMPLE).unwrap();
        let json = frame.to_json();
        // 頭の欄は、決まりの表の順に書く（字の上の位置で見る。値の `Map` は名の順に並べ直す）。
        let text = serde_json::to_string(&frame).unwrap();
        let top = [
            "protocol",
            "source",
            "table",
            "from",
            "to",
            "asOf",
            "fields",
            "values",
            "next",
            "truncated",
            "hints",
        ];
        let at: Vec<usize> = top
            .iter()
            .map(|key| text.find(&format!("\"{key}\":")).unwrap())
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{text}");
        assert_eq!(json.as_object().unwrap().len(), top.len(), "{json}");
        assert_eq!(json["protocol"], PROTOCOL);
        assert_eq!(
            json["source"],
            json!({"name": "castlist", "title": {"ja": "AI の記録", "en": "AI records"}})
        );
        assert_eq!(json["next"], Value::Null);
        assert_eq!(json["truncated"], false);
        let field = |name: &str| json["fields"][frame.index(name).unwrap()].clone();
        let values = |name: &str| json["values"][frame.index(name).unwrap()].clone();
        // 役の既定のまとめ方と、偽の真偽と、1 の floor は書かない。
        assert_eq!(
            field("time"),
            json!({"name": "time", "type": "datetime", "role": "time", "bucket": "PT10M"})
        );
        assert_eq!(
            field("sessionId"),
            json!({"name": "sessionId", "type": "string", "role": "dimension", "key": true, "entity": "session", "hidden": true})
        );
        assert_eq!(
            field("role"),
            json!({"name": "role", "type": "string", "role": "dimension"})
        );
        assert_eq!(
            field("cost"),
            json!({
                "name": "cost", "type": "number", "role": "measure", "currency": "USD", "log": true,
                "floor": 0.001, "decimals": {"min": 2, "max": 4},
            })
        );
        assert_eq!(
            field("costPerResponse")["agg"],
            json!({"ratio": ["cost", "apiRequestCount"]})
        );
        // 説明（`description`）は、言語ごとの字の object で書く。
        let mut peak_total_input_tokens = field("peakTotalInputTokens");
        let description = peak_total_input_tokens
            .as_object_mut()
            .and_then(|map| map.remove("description"))
            .expect("説明");
        assert!(description["ja"].is_string() && description["en"].is_string());
        assert_eq!(
            peak_total_input_tokens,
            json!({"name": "peakTotalInputTokens", "type": "integer", "role": "measure", "unit": "{token}", "agg": "max"})
        );
        assert_eq!(
            values("time"),
            json!(["2026-12-04T10:03:00.000Z", "2026-12-04T10:07:30.000Z"])
        );
        // 整数の列は、小数点の無い数（1200.0 でなく 1200）。
        assert_eq!(values("inputTokens"), json!([1200, 800]));
        assert_eq!(values("cost"), json!([1.25, 0.0031]));
        assert_eq!(values("costPerResponse"), json!([null, null]));
        assert_eq!(
            json["hints"],
            json!({
                "defaults": {
                    "scatter": {"x": "time", "y": "cost", "color": "model", "size": "outputTokens"},
                    "space": {"x": "model", "y": "role", "z": "outputTokens", "color": "cost", "size": "apiRequestCount"},
                },
                "primary": "cost",
                "explain": {"field": "agent", "docs": DOCS},
                "views": ["scatter", "space"],
                // 既定の require（all）でない結びは、require を書く。
                "joined": [{
                    "id": "usage-events",
                    "label": {"ja": "セッションごとの使用量と出来事の数", "en": "Usage and event count by session"},
                    "tables": [
                        {"source": "castlist", "table": "usage"},
                        {"source": "castlist", "table": "events"},
                    ],
                    "on": "session",
                    "require": {"left": 0},
                }, {
                    "id": "usage-work",
                    "label": {"ja": "セッションごとの使用量と仕事", "en": "Usage and work by session"},
                    "tables": [
                        {"source": "castlist", "table": "usage"},
                        {"source": "castlist", "table": "work"},
                    ],
                    "on": "session",
                    "require": {"left": 0},
                }],
            })
        );
    }

    #[test]
    fn 無い欄は書かず_見せる字と切った訳と比の列と_1970_年より前の時刻も読み戻せる() {
        let mut frame = read(minimal()).unwrap();
        frame.next = Some("p-2".into());
        frame.truncated = true;
        frame.truncated_by = Some("pages".into());
        frame.fields[0].label = Text {
            ja: Some("時刻".into()),
            en: None,
        };
        frame.fields[0].description = Text {
            ja: None,
            en: Some("When".into()),
        };
        frame.columns[0] = Column::Time(vec![Some(-1), None]);
        let json = frame.to_json();
        assert_eq!(json["next"], "p-2");
        assert_eq!(json["truncatedBy"], "pages");
        assert_eq!(json["fields"][0]["label"], json!({"ja": "時刻"}));
        assert_eq!(json["fields"][0]["description"], json!({"en": "When"}));
        assert_eq!(json["values"][0], json!(["1969-12-31T23:59:59.999Z", null]));
        round_trip(&frame);

        // 表の名・答えた時刻・手がかりの無い frame は、その欄を書かない。
        let mut bare = read(minimal()).unwrap();
        bare.hints = Hints::default();
        let json = bare.to_json();
        for key in ["table", "asOf", "truncatedBy", "hints"] {
            assert_eq!(json.get(key), None, "{key}: {json}");
        }
        round_trip(&bare);
    }

    #[test]
    fn 束ねる枠の長さは_iso_8601_の日_時_分_秒で書く() {
        for (bucket, ms) in [
            ("PT10M", 600_000),
            ("PT45S", 45_000),
            ("PT1H30M", 5_400_000),
            ("P1D", 86_400_000),
            ("P2DT3H4M5S", 183_845_000),
        ] {
            let mut v = minimal();
            v["fields"][0]["bucket"] = json!(bucket);
            let frame = read(v).unwrap();
            assert_eq!(frame.fields[0].bucket_ms, Some(ms), "{bucket}");
            assert_eq!(frame.to_json()["fields"][0]["bucket"], bucket);
            round_trip(&frame);
        }
    }

    #[test]
    fn 誤りの字は日本語で訳を言う() {
        let e = FrameError::Count {
            fields: 3,
            values: 2,
        };
        assert!(
            e.to_string().contains('3') && e.to_string().contains('2'),
            "{e}"
        );
        let e = FrameError::Value {
            field: "minutes".into(),
            row: 1,
            want: "数",
        };
        assert!(e.to_string().contains("minutes"), "{e}");
    }
}
