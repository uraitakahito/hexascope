//! agent type の解説（roster の docs の `agents.json`）を読み、確かめる純な計算。
//!
//! hexascope は解説の文を持たない（データを持たない決まり）。画面が、設定の URL（`HEXASCOPE_AGENT_DOCS_URL`）から JSON を直に
//! 読み、ここで確かめてから、点の吹き出しと右の盤に出す。覚えない（開き直し・読み直しで取り直す）。
//!
//! JSON の形（roster の `docs-site/src/pages/agents.json.ts` が出す）:
//! `{"version": 1, "page": "<頁の URL>", "agents": [{"name": "…", "url": "<頁の節の URL>", "summary": "…"}]}`
//!
//! 確かめる物:
//! - `version` が 1（違えば、みな使わない）。
//! - `url` と `page` は、設定の URL と同じ origin（scheme と host と port）の物だけ（違う行は捨てる。`page` が違えば頁への link を出さない）。
//!   link になる字なので、`javascript:` などは、ここで落ちる。
//! - 要約は 1 行にし（改行と制御の字を空白に）、[`SUMMARY_MAX`] 字で切る。空の要約の行は捨てる。
//! - 同じ名は、先の行を使う。形の合わない行（欄の欠け・字でない値）は捨て、ほかの行は使う。
//! - 本文の大きさの上限は [`BODY_MAX`]（読む側が、読み切った後に、これを超える本文を捨てる）。
use std::collections::HashMap;

use serde::Deserialize;
use serde::de::IgnoredAny;

/// 読む本文の大きさの上限（バイト）。
pub const BODY_MAX: usize = 256 * 1024;

/// 要約の字の数の上限（docs は 60 字までに書く。崩れた答えでも吹き出しを広げすぎない）。
pub const SUMMARY_MAX: usize = 200;

/// 読んだ答えの形（確かめる前）。
#[derive(Debug, Deserialize)]
pub struct Raw {
    #[serde(default)]
    version: Option<IgnoredOr<u64>>,
    #[serde(default)]
    page: Option<IgnoredOr<String>>,
    #[serde(default)]
    agents: Option<IgnoredOr<Vec<IgnoredOr<RawEntry>>>>,
}

/// 型の合わない値を、全体を落とさずに捨てるための包み。
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum IgnoredOr<T> {
    Value(T),
    Ignored(IgnoredAny),
}

impl<T> IgnoredOr<T> {
    fn value(self) -> Option<T> {
        match self {
            Self::Value(v) => Some(v),
            Self::Ignored(_) => None,
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawEntry {
    name: String,
    url: String,
    summary: String,
}

/// 種類 1 つの解説。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentDoc {
    /// docs の頁の節の URL（設定の URL と同じ origin）。
    pub url: String,
    /// 1 行の要約。
    pub summary: String,
}

/// 確かめた解説の表（名で引く）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentDocs {
    /// 読んだ設定の URL（frame の手がかりの `explain.docs` と比べる。[`crate::frame::Explain::allowed`]）。
    source: String,
    page: Option<String>,
    entries: HashMap<String, AgentDoc>,
}

impl AgentDocs {
    /// 設定の URL（`source`。server が確かめた字）から読んだ答えを確かめる。`version` が 1 でなければ、誤りの訳。
    pub fn from_raw(source: &str, raw: Raw) -> Result<Self, String> {
        let version = raw.version.and_then(IgnoredOr::value);
        if version != Some(1) {
            return Err(format!("version が 1 でない（{version:?}）"));
        }
        let origin = origin(source).ok_or_else(|| format!("設定の URL の形が違う（{source}）"))?;
        let same = |url: &str| origin_of_same(url, origin);
        let page = raw.page.and_then(IgnoredOr::value).filter(|p| same(p));
        let mut entries = HashMap::new();
        for entry in raw
            .agents
            .and_then(IgnoredOr::value)
            .unwrap_or_default()
            .into_iter()
            .filter_map(IgnoredOr::value)
        {
            let summary = one_line(&entry.summary);
            if entry.name.is_empty() || summary.is_empty() || !same(&entry.url) {
                continue;
            }
            entries.entry(entry.name).or_insert(AgentDoc {
                url: entry.url,
                summary,
            });
        }
        Ok(Self {
            source: source.to_owned(),
            page,
            entries,
        })
    }

    /// 読んだ設定の URL。
    pub fn source(&self) -> &str {
        &self.source
    }

    /// 名の解説。無ければ無い。
    pub fn get(&self, name: &str) -> Option<&AgentDoc> {
        self.entries.get(name)
    }

    /// 頁の URL（同じ origin の時だけ）。
    pub fn page(&self) -> Option<&str> {
        self.page.as_deref()
    }

    /// 解説の数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 解説が 1 つも無い。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// URL の origin（`<scheme>://<host>[:<port>]` の字）。scheme は `https` か `http` だけ。
fn origin(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let end = rest.find('/')?;
    let authority = &rest[..end];
    if authority.is_empty()
        || !authority
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':'))
    {
        return None;
    }
    Some(&url[..url.len() - rest.len() + end])
}

/// `url` が `origin` と同じ origin で、その下の path を指すか。
fn origin_of_same(url: &str, origin_want: &str) -> bool {
    origin(url) == Some(origin_want) && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// 改行と制御の字を空白にして 1 行にし、前後の空白を落とし、[`SUMMARY_MAX`] 字で切る（切った時は `…` を足す）。
fn one_line(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if flat.chars().count() > SUMMARY_MAX {
        let mut cut: String = flat.chars().take(SUMMARY_MAX).collect();
        cut.push('…');
        cut
    } else {
        flat
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const SOURCE: &str = "https://uraitakahito.github.io/roster/agents.json";
    const PAGE: &str = "https://uraitakahito.github.io/roster/agents/";

    fn read(body: Value) -> Result<AgentDocs, String> {
        AgentDocs::from_raw(SOURCE, serde_json::from_value(body).unwrap())
    }

    fn entry(name: &str, url: &str, summary: &str) -> Value {
        json!({ "name": name, "url": url, "summary": summary })
    }

    #[test]
    fn 正しい答えは_名で引け_頁の_url_も使える() {
        let docs = read(json!({
            "version": 1, "page": PAGE,
            "agents": [
                entry("main", &format!("{PAGE}#main"), "セッションの本体の会話。"),
                entry("Explore", &format!("{PAGE}#explore"), "読むだけの探し役。"),
            ]
        }))
        .unwrap();
        assert_eq!(docs.len(), 2);
        assert_eq!(docs.page(), Some(PAGE));
        assert_eq!(
            docs.get("Explore"),
            Some(&AgentDoc {
                url: format!("{PAGE}#explore"),
                summary: "読むだけの探し役。".to_owned()
            })
        );
        // 名は字のまま引く（大文字と小文字を区別する）。
        assert_eq!(docs.get("explore"), None);
        assert_eq!(docs.get("fork"), None);
    }

    #[test]
    fn version_が_1_でなければ_使わない() {
        for version in [json!(2), json!("1"), Value::Null] {
            assert!(read(json!({ "version": version, "page": PAGE, "agents": [] })).is_err());
        }
        assert!(read(json!({ "page": PAGE, "agents": [] })).is_err());
        // 形の合わない欄があっても、全体は落とさない（version が 1 なら、ほかを見る）。
        let docs = read(json!({ "version": 1, "page": 3, "agents": "x" })).unwrap();
        assert!(docs.is_empty());
        assert_eq!(docs.page(), None);
    }

    #[test]
    fn 別の_origin_の_url_と頁は捨てる() {
        let docs = read(json!({
            "version": 1, "page": "https://evil.example/agents/",
            "agents": [
                entry("a", "javascript:alert(1)", "x"),
                entry("b", "https://evil.example/agents/#b", "x"),
                entry("c", "http://uraitakahito.github.io/roster/agents/#c", "x"),
                entry("d", "https://uraitakahito.github.io.evil.example/#d", "x"),
                entry("e", "https://uraitakahito.github.io:8443/roster/#e", "x"),
                entry("f", "https://uraitakahito.github.io/roster/agents/#f g", "x"),
                entry("g", "https://uraitakahito.github.io", "x"),
                entry("ok", &format!("{PAGE}#ok"), "x"),
            ]
        }))
        .unwrap();
        assert_eq!(docs.page(), None);
        assert_eq!(docs.len(), 1, "{docs:?}");
        assert!(docs.get("ok").is_some());
    }

    #[test]
    fn 試験の_loopback_の_http_の設定でも_同じ_origin_だけを受ける() {
        let source = "http://127.0.0.1:18899/agents.json";
        let raw = serde_json::from_value(json!({
            "version": 1, "page": "http://127.0.0.1:18899/agents/",
            "agents": [
                entry("a", "http://127.0.0.1:18899/agents/#a", "x"),
                entry("b", "http://127.0.0.1:18898/agents/#b", "x"),
            ]
        }))
        .unwrap();
        let docs = AgentDocs::from_raw(source, raw).unwrap();
        assert!(docs.get("a").is_some());
        assert!(docs.get("b").is_none());
        assert_eq!(docs.page(), Some("http://127.0.0.1:18899/agents/"));
    }

    #[test]
    fn 要約は_1_行にし_長ければ切り_空なら捨てる() {
        let long = "あ".repeat(SUMMARY_MAX + 5);
        let docs = read(json!({
            "version": 1, "page": PAGE,
            "agents": [
                entry("a", &format!("{PAGE}#a"), "1 行目\n2 行目\t\u{7}ここ  "),
                entry("b", &format!("{PAGE}#b"), &long),
                entry("c", &format!("{PAGE}#c"), " \n "),
            ]
        }))
        .unwrap();
        assert_eq!(docs.get("a").unwrap().summary, "1 行目 2 行目 ここ");
        let b = &docs.get("b").unwrap().summary;
        assert_eq!(b.chars().count(), SUMMARY_MAX + 1);
        assert!(b.ends_with('…'));
        assert!(docs.get("c").is_none());
    }

    #[test]
    fn 形の合わない行は捨て_同じ名は先の行を使う() {
        let docs = read(json!({
            "version": 1, "page": PAGE,
            "agents": [
                { "name": "a", "url": format!("{PAGE}#a") },
                { "name": 1, "url": format!("{PAGE}#b"), "summary": "x" },
                "なんでも",
                entry("", &format!("{PAGE}#e"), "x"),
                entry("d", &format!("{PAGE}#d1"), "先"),
                entry("d", &format!("{PAGE}#d2"), "後"),
            ]
        }))
        .unwrap();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs.get("d").unwrap().summary, "先");
    }
}
