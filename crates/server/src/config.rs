//! 設定（環境変数）。起きる時に 1 度読み、形が違えば起きない。
//!
//! | 名 | 中身 | 既定 |
//! |---|---|---|
//! | `HEXASCOPE_LISTEN` | 待ち受ける所 | `0.0.0.0:8080` |
//! | `HEXASCOPE_CASTLIST_URL` | castlist に聞く先（組み込みの翻訳が読む） | 無い（要る。`HEXASCOPE_SOURCES` に名 `castlist` を書けば、要らない） |
//! | `HEXASCOPE_AGENT_DOCS_URL` | agent type の解説の JSON（roster の docs の `agents.json`）の URL | 無い（解説を出さない） |
//! | `HEXASCOPE_CASTLIST_GLOSSARY_URL` | castlist の列を説明する用語集の道具（OpenMetadata）の URL（`http(s)://<host>[:<port>]`）。castlist の翻訳が、列の `term` を `<URL>/glossary/<項>` で書く | 無い（`term` を書かない） |
//! | `HEXASCOPE_CASTLIST_LINKS` | castlist の列の値からの link（列の id → 受け渡しの `links` の項の配列、の JSON の object）。castlist の翻訳が、その列を持つ表の frame の列に `links` を書く（置き字の値が名の無い印「（無し）」なら出さない）。形が違えば起きない | 無い（`links` を書かない） |
//! | `HEXASCOPE_SOURCES` | 外のデータソース（frame をそのまま返す物）の一覧。`名=http://<host>:<port>/<path>` を `,` で並べる | 無い（データソースは castlist だけ） |
//! |  | 名 `castlist` を書くと、castlist も外のデータソースとして読む（`source` の無い問いと `source=castlist` の問いを、組み込みの翻訳でなく、書いた先に中継する。castlist 5.1.0 からの `/api/frames/usage`） |  |
//! | `HEXASCOPE_SOURCE_HOSTS` | 外のデータソースに送る `Host` の字。`名=<host>[:<port>]` を `,` で並べる（名は `HEXASCOPE_SOURCES` に在る物） | 無い（どのデータソースにも、聞く先の `<host>:<port>` のまま送る） |
//! | `HEXASCOPE_SOURCE_ALIASES` | 外のデータソースの前の名（別名）。`前の名=今の名` を `,` で並べる（今の名は `HEXASCOPE_SOURCES` に在る物）。画面は、URL の前の名を今の名と読む | 無い（別名は無い） |
//!
//! ここに無い名（前の版が読んだ `HEXASCOPE_FOUR_KEYS_URL`・`HEXASCOPE_CALLBOARD_LINK_URL` など）は読まない（書いてあっても起きる）。
//!
//! 聞く先（castlist）は `http://<host>:<port>` の形だけを受ける（callboard が castlist の居場所を読む決まりと同じ）。
//! 解説の JSON の URL は、画面（ブラウザ）が直に読む先で、CSP の `connect-src` にもそのまま書く。だから字を限る:
//! `https://<host>[:<port>]/<path>`（試験のために `http://127.0.0.1:<port>/<path>`・`http://localhost:<port>/<path>` も）で、
//! path は英数字と `/`・`-`・`_`・`.`・`~` だけ・`/` で終わらない（CSP の source は、`/` で終わらない path ならその URL だけに当たる）。
//! `?`・`#`・`;`・`,`・空白・利用者の名は受けない。ブラウザが読む URL と字のまま同じになるよう、host の大文字・書かなくてよい port
//! （`https` の `:443`・`http` の `:80`）・path の `.`・`..`・空の段（`//`）も受けない（受けると、画面の比べと CSP が黙って合わない）。
//! 外のデータソースの聞く先は、server だけが読む先（画面は読まず、CSP にも書かない）。castlist と同じ `http://<host>:<port>` に、
//! 道（英数字と `/`・`-`・`_`・`.`・`~`。段に `.`・`..`・空（`//`）は置かない）を付けてよい形だけを受ける。
//! 送る `Host` は、書かなければ聞く先の `<host>:<port>`。`Host` で名を確かめる先（castlist の写しの frame の口など）には、
//! `HEXASCOPE_SOURCE_HOSTS` で、その先が受ける字（例 `127.0.0.1`）を書く（castlist の翻訳が `Host: 127.0.0.1` で送るのと同じ考え）。

/// 待ち受ける所の既定（container の中）。
pub const DEFAULT_LISTEN: &str = "0.0.0.0:8080";

/// 読んだ設定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub listen: String,
    /// castlist に聞く先（`http://<host>:<port>`。後ろの `/` は無い）。組み込みの翻訳が読む。無いのは、名 `castlist` を
    /// 外のデータソース（[`Settings::sources`]）に書いた時だけ（その時、組み込みの翻訳は使わない）。
    pub castlist: Option<String>,
    /// agent type の解説の JSON の URL（[`parse_docs_url`] で確かめた字）。無ければ、画面は解説を出さない。
    pub agent_docs: Option<String>,
    /// castlist の列を説明する用語集の道具の URL（[`parse_glossary_url`] で確かめた字）。無ければ、翻訳は `term` を書かない。
    pub castlist_glossary: Option<String>,
    /// castlist の列の値からの link（`HEXASCOPE_CASTLIST_LINKS`。列の id ごと）。無ければ、翻訳は `links` を書かない。
    pub castlist_links: hexascope_core::CastlistLinks,
    /// 外のデータソース（`HEXASCOPE_SOURCES`。書いた順）。無ければ、データソースは castlist だけ。名 `castlist` が在れば、
    /// castlist も、組み込みの翻訳でなく、この先から読む。
    pub sources: Vec<Source>,
    /// 外のデータソースの前の名（`HEXASCOPE_SOURCE_ALIASES`。書いた順の `(前の名, 今の名)`）。無ければ空。
    pub aliases: Vec<(String, String)>,
}

/// 既定のデータソース（`source` の無い問いが読む物）の名。外のデータソースにこの名が無ければ、組み込みの翻訳（castlist の
/// 翻訳）が答える。
pub const CASTLIST_SOURCE: &str = "castlist";

/// 外のデータソース 1 つ（`HEXASCOPE_SOURCES` の 1 項目）。frame（`hexascope/1`）をそのまま返す。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// 名（英小文字・数字・`-`。英小文字か数字で始まる。frame の `source.name` と同じ決まり）。
    pub name: String,
    /// つなぐ先（`<host>:<port>`）。
    pub authority: String,
    /// 聞く道（`/` で始まる。書かなければ `/`）。
    pub path: String,
    /// 送る `Host` の字（`HEXASCOPE_SOURCE_HOSTS`。書かなければ [`Source::authority`] と同じ）。
    pub host: String,
}

impl Source {
    /// 聞く先の URL（記録に書く字）。
    pub fn url(&self) -> String {
        format!("http://{}{}", self.authority, self.path)
    }
}

impl Settings {
    /// 環境変数から読む。形が違えば、その訳。
    pub fn from_env() -> Result<Self, String> {
        Self::read(|name| std::env::var(name).ok())
    }

    /// 名から値を引く関数で読む（試験は環境変数を使わずに呼ぶ）。空の値は、無いのと同じ。
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let get = |name: &str| get(name).filter(|v| !v.is_empty());
        let name = "HEXASCOPE_CASTLIST_URL";
        let castlist = get(name)
            .map(|value| parse_base(&value).map_err(|rule| format!("{name} は {rule}")))
            .transpose()?;
        let name = "HEXASCOPE_AGENT_DOCS_URL";
        let agent_docs = get(name)
            .map(|value| parse_docs_url(&value).map_err(|rule| format!("{name} は {rule}")))
            .transpose()?;
        let name = "HEXASCOPE_CASTLIST_GLOSSARY_URL";
        let castlist_glossary = get(name)
            .map(|value| parse_glossary_url(&value).map_err(|rule| format!("{name} は {rule}")))
            .transpose()?;
        let mut sources = get("HEXASCOPE_SOURCES")
            .map(|value| parse_sources(&value))
            .transpose()?
            .unwrap_or_default();
        // castlist を読む道は、どちらかが要る: 組み込みの翻訳の聞く先か、外のデータソースの名 castlist。
        if castlist.is_none() && !sources.iter().any(|s| s.name == CASTLIST_SOURCE) {
            return Err(format!(
                "HEXASCOPE_CASTLIST_URL が無い（聞く先を http://<host>:<port> の形で書く。HEXASCOPE_SOURCES に名 {CASTLIST_SOURCE} を書けば、要らない）"
            ));
        }
        if let Some(value) = get("HEXASCOPE_SOURCE_HOSTS") {
            apply_source_hosts(&mut sources, &value)?;
        }
        let name = "HEXASCOPE_CASTLIST_LINKS";
        let castlist_links = get(name)
            .map(|value| {
                hexascope_core::parse_castlist_links(&value)
                    .map_err(|rule| format!("{name} は {rule}"))
            })
            .transpose()?
            .unwrap_or_default();
        Ok(Self {
            listen: get("HEXASCOPE_LISTEN").unwrap_or_else(|| DEFAULT_LISTEN.to_owned()),
            castlist,
            agent_docs,
            castlist_glossary,
            castlist_links,
            aliases: get("HEXASCOPE_SOURCE_ALIASES")
                .map(|value| parse_aliases(&sources, &value))
                .transpose()?
                .unwrap_or_default(),
            sources,
        })
    }
}

/// 用語集の道具の URL を確かめる（`http(s)://<host>[:<port>]`。path・`/` の終わり・利用者の名・大文字の scheme は受けない）。
/// 確かめた字をそのまま返す（翻訳が `<URL>/glossary/<項>` を作る）。
pub fn parse_glossary_url(url: &str) -> Result<String, String> {
    let rule = || {
        format!(
            "http(s)://<host>[:<port>] の形で、host は小文字・path と / の終わりと利用者の名が無い（{url}）"
        )
    };
    let authority = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(rule)?;
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (authority, None),
    };
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
    // port は 1〜65535 の数（0 や範囲の外は、どの link も開けない URL になる）。
    let port_ok = port.is_none_or(|p| {
        p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok_and(|n| n > 0)
    });
    if host_ok && port_ok {
        Ok(url.to_owned())
    } else {
        Err(rule())
    }
}

/// 解説の JSON の URL を確かめる（字の決まりは、この file の頭）。確かめた字をそのまま返す（CSP に書く字と、画面に渡す字）。
pub fn parse_docs_url(url: &str) -> Result<String, String> {
    let rule = || {
        format!(
            "https://<host>/<path> の形で、host は小文字、path は英数字と / - _ . ~ だけ・/ で終わらない・. と .. と空の段が無い（{url}）"
        )
    };
    let (rest, loopback_only) = if let Some(rest) = url.strip_prefix("https://") {
        (rest, false)
    } else if let Some(rest) = url.strip_prefix("http://") {
        (rest, true)
    } else {
        return Err(rule());
    };
    let (authority, path) = rest.split_once('/').ok_or_else(rule)?;
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (authority, None),
    };
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
    let default_port = if loopback_only { "80" } else { "443" };
    let port_ok = port.is_none_or(|p| {
        p != default_port
            && !p.is_empty()
            && p.bytes().all(|b| b.is_ascii_digit())
            && p.parse::<u16>().is_ok_and(|p| p > 0)
    });
    // 試験のための http は、この機械の中（loopback）で、port を書いた時だけ。
    let scheme_ok = !loopback_only || (matches!(host, "127.0.0.1" | "localhost") && port.is_some());
    let path_ok = !path.is_empty()
        && !path.ends_with('/')
        && path.split('/').all(|seg| !matches!(seg, "" | "." | ".."))
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~'));
    if host_ok && port_ok && scheme_ok && path_ok {
        Ok(url.to_owned())
    } else {
        Err(rule())
    }
}

/// 外のデータソースの一覧（`名=http://<host>:<port>/<path>` を `,` で並べた字）を読む。形が違えば、訳（`HEXASCOPE_SOURCES` の名から始まる）。
/// 名は frame の `source.name` と同じ決まり（[`hexascope_core::frame::slug`]）で、重ならない。名 `castlist` も書ける（castlist を、組み込みの
/// 翻訳でなく、この先から読む）。
fn parse_sources(value: &str) -> Result<Vec<Source>, String> {
    const NAME: &str = "HEXASCOPE_SOURCES";
    let mut sources: Vec<Source> = Vec::new();
    for item in value.split(',') {
        let (name, url) = item
            .split_once('=')
            .filter(|(name, url)| !name.is_empty() && !url.is_empty())
            .ok_or_else(|| {
                format!("{NAME} は 名=http://<host>:<port>/<path> を , で並べた形（{item}）")
            })?;
        if !hexascope_core::frame::slug(name) {
            return Err(format!(
                "{NAME} の名は 英小文字・数字・- だけで、英小文字か数字で始まる（{name}）"
            ));
        }
        if sources.iter().any(|source| source.name == name) {
            return Err(format!("{NAME} の名 {name} が 2 度ある"));
        }
        let (authority, path) = parse_source_url(url).ok_or_else(|| {
            format!(
                "{NAME} の {name} は http://<host>:<port>/<path> の形で、path は無くてよく、英数字と / - _ . ~ だけで、. と .. と空の段（//）が無い（{url}）"
            )
        })?;
        sources.push(Source {
            name: name.to_owned(),
            host: authority.clone(),
            authority,
            path,
        });
    }
    Ok(sources)
}

/// 外のデータソースに送る `Host` の字（`名=<host>[:<port>]` を `,` で並べた字）を読み、名の合うデータソースの [`Source::host`] に書く。
/// 名は `HEXASCOPE_SOURCES` に在る物だけで、重ならない。host は英数字と `.`・`-`、port は書かなくてよく、書くなら 1〜65535。
/// 形が違えば、訳（`HEXASCOPE_SOURCE_HOSTS` の名から始まる）。
fn apply_source_hosts(sources: &mut [Source], value: &str) -> Result<(), String> {
    const NAME: &str = "HEXASCOPE_SOURCE_HOSTS";
    let mut seen: Vec<&str> = Vec::new();
    for item in value.split(',') {
        let (name, host) = item
            .split_once('=')
            .filter(|(name, host)| !name.is_empty() && !host.is_empty())
            .ok_or_else(|| format!("{NAME} は 名=<host>[:<port>] を , で並べた形（{item}）"))?;
        if !hexascope_core::frame::slug(name) {
            return Err(format!(
                "{NAME} の名は 英小文字・数字・- だけで、英小文字か数字で始まる（{name}）"
            ));
        }
        if seen.contains(&name) {
            return Err(format!("{NAME} の名 {name} が 2 度ある"));
        }
        seen.push(name);
        let source = sources
            .iter_mut()
            .find(|source| source.name == name)
            .ok_or_else(|| format!("{NAME} の名 {name} は、HEXASCOPE_SOURCES に無い"))?;
        if !host_or_host_port(host) {
            return Err(format!(
                "{NAME} の {name} は <host>[:<port>] の形で、host は英数字と . - だけ、port は 1〜65535（{host}）"
            ));
        }
        source.host = host.to_owned();
    }
    Ok(())
}

/// 外のデータソースの前の名（`前の名=今の名` を `,` で並べた字）を読む。今の名は `HEXASCOPE_SOURCES` に在る名だけ。前の名は
/// データソースの名の字の決まりで、`HEXASCOPE_SOURCES` に在る名・既定のデータソース（castlist）の名を使えず、重ならず、
/// 今の名にもならない（別名の先を、また別名の元にしない）。形が違えば、訳（`HEXASCOPE_SOURCE_ALIASES` の名から始まる）。
fn parse_aliases(sources: &[Source], value: &str) -> Result<Vec<(String, String)>, String> {
    const NAME: &str = "HEXASCOPE_SOURCE_ALIASES";
    let mut aliases: Vec<(String, String)> = Vec::new();
    for item in value.split(',') {
        let (alias, target) = item
            .split_once('=')
            .filter(|(alias, target)| !alias.is_empty() && !target.is_empty())
            .ok_or_else(|| format!("{NAME} は 前の名=今の名 を , で並べた形（{item}）"))?;
        for name in [alias, target] {
            if !hexascope_core::frame::slug(name) {
                return Err(format!(
                    "{NAME} の名は 英小文字・数字・- だけで、英小文字か数字で始まる（{name}）"
                ));
            }
        }
        if alias == CASTLIST_SOURCE || sources.iter().any(|source| source.name == alias) {
            return Err(format!(
                "{NAME} の前の名 {alias} は、今あるデータソースの名と重なる"
            ));
        }
        if aliases.iter().any(|(seen, _)| seen == alias) {
            return Err(format!("{NAME} の前の名 {alias} が 2 度ある"));
        }
        if !sources.iter().any(|source| source.name == target) {
            return Err(format!(
                "{NAME} の今の名 {target} は、HEXASCOPE_SOURCES に無い"
            ));
        }
        aliases.push((alias.to_owned(), target.to_owned()));
    }
    Ok(aliases)
}

/// `<host>` か `<host>:<port>` の形か（host は英数字と `.`・`-`、port は 1〜65535）。
fn host_or_host_port(value: &str) -> bool {
    if value.contains(':') {
        return host_port(value);
    }
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
}

/// 外のデータソースの聞く先 `http://<host>:<port>[/<path>]` を、つなぐ先（`<host>:<port>`）と道（無ければ `/`）に分ける。
/// host と port は castlist に聞く先と同じ決まり。path は英数字と `/`・`-`・`_`・`.`・`~` だけ（`?`・`#`・`%`・空白は受けない）で、
/// 段に `.`・`..`・空（`//`）が無い。
/// 利用者の名（`user@`）は host の字に入らないので、受けない。
fn parse_source_url(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("http://")?;
    let (authority, path) = match rest.find('/') {
        Some(at) => rest.split_at(at),
        None => (rest, "/"),
    };
    let chars_ok = path
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~'));
    // 段に `.`・`..`・空（`//`）を置かない（解説の JSON の URL と同じ決まり）。`/` だけの道と、後ろの `/` 1 つは受ける。
    let inner = &path[1..];
    let inner = inner.strip_suffix('/').unwrap_or(inner);
    let segments_ok = path == "/"
        || (!inner.is_empty() && inner.split('/').all(|seg| !matches!(seg, "" | "." | "..")));
    (host_port(authority) && chars_ok && segments_ok)
        .then(|| (authority.to_owned(), path.to_owned()))
}

/// `<host>:<port>` の形か（host は英数字と `.`・`-`、port は 1〜65535）。
fn host_port(authority: &str) -> bool {
    let Some((host, port)) = authority.rsplit_once(':') else {
        return false;
    };
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
    let port_ok =
        port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|p| p > 0);
    host_ok && port_ok
}

/// `http://<host>:<port>`（後ろの `/` は無くてよい）を、後ろの `/` の無い形にそろえる。path・利用者の名・`https://` は受けない。
fn parse_base(url: &str) -> Result<String, String> {
    let rule = || format!("http://<host>:<port> の形（{url}）");
    let addr = url
        .strip_prefix("http://")
        .map(|rest| rest.strip_suffix('/').unwrap_or(rest))
        .ok_or_else(rule)?;
    if !host_port(addr) {
        return Err(rule());
    }
    Ok(format!("http://{addr}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pairs: &[(&str, &str)]) -> Result<Settings, String> {
        Settings::read(|name| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    const CASTLIST: (&str, &str) = ("HEXASCOPE_CASTLIST_URL", "http://castlist.box:8080/");

    #[test]
    fn 聞く先だけを書けば_ほかは既定() {
        let settings = read(&[CASTLIST]).unwrap();
        assert_eq!(settings.listen, "0.0.0.0:8080");
        assert_eq!(DEFAULT_LISTEN, "0.0.0.0:8080");
        // 後ろの / は落とす。
        assert_eq!(
            settings.castlist.as_deref(),
            Some("http://castlist.box:8080")
        );
    }

    #[test]
    fn 書いた値を使い_空の値は無いのと同じ() {
        let settings = read(&[
            ("HEXASCOPE_LISTEN", "127.0.0.1:18814"),
            ("HEXASCOPE_CASTLIST_URL", "http://127.0.0.1:8802"),
        ])
        .unwrap();
        assert_eq!(settings.listen, "127.0.0.1:18814");
        assert_eq!(settings.castlist.as_deref(), Some("http://127.0.0.1:8802"));
        assert_eq!(
            read(&[("HEXASCOPE_LISTEN", ""), CASTLIST]).unwrap().listen,
            "0.0.0.0:8080"
        );
    }

    #[test]
    fn 聞く先が無ければ_名を書いて断る() {
        for pairs in [
            &[][..],
            &[("HEXASCOPE_LISTEN", "127.0.0.1:18814")][..],
            &[("HEXASCOPE_CASTLIST_URL", "")][..],
        ] {
            assert_eq!(
                read(pairs).unwrap_err(),
                "HEXASCOPE_CASTLIST_URL が無い（聞く先を http://<host>:<port> の形で書く。HEXASCOPE_SOURCES に名 castlist を書けば、要らない）"
            );
        }
    }

    #[test]
    fn データソースに_castlist_の名を書ける_その時は_聞く先が無くても起きる() {
        let sources = (
            "HEXASCOPE_SOURCES",
            "castlist=http://castlist.box:8080/api/frames/usage,ci=http://h:1/x",
        );
        let hosts = ("HEXASCOPE_SOURCE_HOSTS", "castlist=127.0.0.1");
        // 聞く先（組み込みの翻訳）を書いても書かなくても起きる。
        for pairs in [&[sources, hosts][..], &[CASTLIST, sources, hosts][..]] {
            let settings = read(pairs).unwrap();
            let names: Vec<&str> = settings.sources.iter().map(|s| s.name.as_str()).collect();
            assert_eq!(names, ["castlist", "ci"]);
            assert_eq!(
                settings.sources[0].url(),
                "http://castlist.box:8080/api/frames/usage"
            );
            assert_eq!(settings.sources[0].host, "127.0.0.1");
        }
        // 名 castlist が外のデータソースに無ければ、聞く先が要る。
        assert_eq!(
            read(&[("HEXASCOPE_SOURCES", "ci=http://h:1/x")]).unwrap_err(),
            "HEXASCOPE_CASTLIST_URL が無い（聞く先を http://<host>:<port> の形で書く。HEXASCOPE_SOURCES に名 castlist を書けば、要らない）"
        );
        // 前の名（別名）には、今も使えない。
        assert_eq!(
            read(&[sources, ("HEXASCOPE_SOURCE_ALIASES", "castlist=ci")]).unwrap_err(),
            "HEXASCOPE_SOURCE_ALIASES の前の名 castlist は、今あるデータソースの名と重なる"
        );
    }

    #[test]
    fn 形の違う値は_名と値を書いて断る() {
        for value in [
            "https://castlist.box:8080",
            "http://castlist.box",
            "http://castlist.box:8080/api",
            "http://user@castlist.box:8080",
            "http://castlist.box:0",
            "http://castlist.box:99999",
            "http://:8080",
            "castlist.box:8080",
            "なんでも",
        ] {
            assert_eq!(
                read(&[("HEXASCOPE_CASTLIST_URL", value)]).unwrap_err(),
                format!("HEXASCOPE_CASTLIST_URL は http://<host>:<port> の形（{value}）")
            );
        }
    }

    #[test]
    fn link_の設定は_書かなければ無く_書けば列の_id_ごとの並び() {
        assert!(read(&[CASTLIST]).unwrap().castlist_links.is_empty());
        let links = read(&[
            CASTLIST,
            (
                "HEXASCOPE_CASTLIST_LINKS",
                r#"{"key": [{"url": "https://tracker.example/tasks/{key}"}]}"#,
            ),
        ])
        .unwrap()
        .castlist_links;
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].0, "key");
        assert_eq!(links[0].1[0].url, "https://tracker.example/tasks/{key}");
    }

    #[test]
    fn link_の設定の形が違えば起きない() {
        for value in [
            "{",
            r#"{"nothing": [{"url": "https://tracker.example/{nothing}"}]}"#,
            r#"{"key": [{"url": "https://{key}.tracker.example/"}]}"#,
        ] {
            let err = read(&[CASTLIST, ("HEXASCOPE_CASTLIST_LINKS", value)]).unwrap_err();
            assert!(
                err.starts_with("HEXASCOPE_CASTLIST_LINKS は "),
                "{value}: {err}"
            );
        }
    }

    #[test]
    fn 用語集の_url_は_書かなければ無く_書けば確かめた字() {
        assert_eq!(read(&[CASTLIST]).unwrap().castlist_glossary, None);
        for value in [
            "http://127.0.0.1:8808",
            "https://glossary.example",
            "http://localhost:8808",
        ] {
            assert_eq!(
                read(&[CASTLIST, ("HEXASCOPE_CASTLIST_GLOSSARY_URL", value)])
                    .unwrap()
                    .castlist_glossary
                    .as_deref(),
                Some(value),
                "{value}"
            );
        }
    }

    #[test]
    fn 用語集の_url_の形が違えば起きない() {
        for value in [
            "http://127.0.0.1:8808/",
            "http://127.0.0.1:8808/x",
            "HTTP://127.0.0.1:8808",
            "ftp://127.0.0.1:8808",
            "http://user@127.0.0.1:8808",
            "http://127.0.0.1:",
            "http://127.0.0.1:80a",
            "http://127.0.0.1:0",
            "http://127.0.0.1:99999",
            "http://127.0.0.1:+80",
            "http://",
            "http://Example.com",
            "http://exa mple.com",
            "http://127.0.0.1:8808?x",
            "http://127.0.0.1:8808#x",
        ] {
            let e = read(&[CASTLIST, ("HEXASCOPE_CASTLIST_GLOSSARY_URL", value)])
                .err()
                .unwrap_or_else(|| panic!("受けてしまった: {value}"));
            assert!(e.starts_with("HEXASCOPE_CASTLIST_GLOSSARY_URL は "), "{e}");
        }
    }

    #[test]
    fn 解説の_json_の_url_は_書かなければ無く_書けば確かめた字() {
        assert_eq!(read(&[CASTLIST]).unwrap().agent_docs, None);
        assert_eq!(
            read(&[CASTLIST, ("HEXASCOPE_AGENT_DOCS_URL", "")])
                .unwrap()
                .agent_docs,
            None
        );
        for value in [
            "https://uraitakahito.github.io/roster/agents.json",
            "https://docs.example:8443/a/b-c_d.e~f",
            "http://127.0.0.1:18899/agents.json",
            "http://localhost:18899/x/agents.json",
        ] {
            assert_eq!(
                read(&[CASTLIST, ("HEXASCOPE_AGENT_DOCS_URL", value)])
                    .unwrap()
                    .agent_docs
                    .as_deref(),
                Some(value)
            );
        }
    }

    #[test]
    fn 解説の_json_の_url_の形が違えば_名と値を書いて断る() {
        for value in [
            "http://uraitakahito.github.io/roster/agents.json",
            "http://127.0.0.1/agents.json",
            "https://uraitakahito.github.io",
            "https://uraitakahito.github.io/",
            "https://uraitakahito.github.io/roster/",
            "https://uraitakahito.github.io/roster/agents.json?x=1",
            "https://uraitakahito.github.io/roster/agents.json#a",
            "https://uraitakahito.github.io/a;b",
            "https://uraitakahito.github.io/a,b",
            "https://uraitakahito.github.io/a b",
            "https://uraitakahito.github.io/a'b",
            "https://user@uraitakahito.github.io/agents.json",
            "https://Uraitakahito.github.io/roster/agents.json",
            "https://uraitakahito.github.io:443/roster/agents.json",
            "http://127.0.0.1:80/agents.json",
            "https://uraitakahito.github.io/a/../agents.json",
            "https://uraitakahito.github.io/./agents.json",
            "https://uraitakahito.github.io//agents.json",
            "https://uraitakahito.github.io:0/agents.json",
            "https://:443/agents.json",
            "javascript:alert(1)",
            "なんでも",
        ] {
            let error = read(&[CASTLIST, ("HEXASCOPE_AGENT_DOCS_URL", value)]).unwrap_err();
            assert!(
                error.starts_with("HEXASCOPE_AGENT_DOCS_URL は https://<host>/<path> の形"),
                "{value}: {error}"
            );
            assert!(error.ends_with(&format!("（{value}）")), "{value}: {error}");
        }
    }

    fn source(name: &str, authority: &str, path: &str) -> Source {
        Source {
            name: name.to_owned(),
            authority: authority.to_owned(),
            path: path.to_owned(),
            host: authority.to_owned(),
        }
    }

    #[test]
    fn データソースの一覧は_書かなければ空で_書けば書いた順の名と聞く先() {
        assert_eq!(read(&[CASTLIST]).unwrap().sources, []);
        assert_eq!(
            read(&[CASTLIST, ("HEXASCOPE_SOURCES", "")])
                .unwrap()
                .sources,
            []
        );
        let settings = read(&[
            CASTLIST,
            (
                "HEXASCOPE_SOURCES",
                "ci-runs=http://127.0.0.1:18900/frames/ci,b2=http://Source.box:8080,x=http://localhost:1/a/b-c_d.e~f/,y=http://h:2/.well-known/a..b/",
            ),
        ])
        .unwrap();
        assert_eq!(
            settings.sources,
            [
                source("ci-runs", "127.0.0.1:18900", "/frames/ci"),
                // path を書かなければ /。
                source("b2", "Source.box:8080", "/"),
                source("x", "localhost:1", "/a/b-c_d.e~f/"),
                // 字の内の . は、段そのものでなければ受ける。
                source("y", "h:2", "/.well-known/a..b/"),
            ]
        );
        assert_eq!(
            settings.sources[0].url(),
            "http://127.0.0.1:18900/frames/ci"
        );
        assert_eq!(settings.sources[1].url(), "http://Source.box:8080/");
    }

    #[test]
    fn データソースの一覧の項目の形が違えば_項目を書いて断る() {
        for (value, item) in [
            ("ci", "ci"),
            ("=http://h:1", "=http://h:1"),
            (",", ""),
            ("ci=http://h:1,", ""),
            ("ci=http://h:1,,b=http://h:2", ""),
            ("ci=", "ci="),
        ] {
            assert_eq!(
                read(&[CASTLIST, ("HEXASCOPE_SOURCES", value)]).unwrap_err(),
                format!(
                    "HEXASCOPE_SOURCES は 名=http://<host>:<port>/<path> を , で並べた形（{item}）"
                ),
                "{value}"
            );
        }
    }

    #[test]
    fn データソースの名の字が違えば_名を書いて断る() {
        for name in ["CI", "c_i", "-ci", "c i", "c.i", "名"] {
            assert_eq!(
                read(&[
                    CASTLIST,
                    ("HEXASCOPE_SOURCES", &format!("{name}=http://h:1/x"))
                ])
                .unwrap_err(),
                format!(
                    "HEXASCOPE_SOURCES の名は 英小文字・数字・- だけで、英小文字か数字で始まる（{name}）"
                ),
                "{name}"
            );
        }
    }

    #[test]
    fn データソースの名が重なれば_断る() {
        assert_eq!(
            read(&[
                CASTLIST,
                (
                    "HEXASCOPE_SOURCES",
                    "a=http://h:1/x,b=http://h:2,a=http://h:3"
                )
            ])
            .unwrap_err(),
            "HEXASCOPE_SOURCES の名 a が 2 度ある"
        );
    }

    #[test]
    fn データソースの聞く先の形が違えば_名と値を書いて断る() {
        for url in [
            "https://h:1/x",
            "ftp://h:1/x",
            "h:1/x",
            "http://h/x",
            "http://h",
            "http://h:/x",
            "http://h:0/x",
            "http://h:99999/x",
            "http://:1/x",
            "http://h:1/x?y=1",
            "http://h:1/x#a",
            "http://h:1?y",
            "http://u@h:1/x",
            "http://u:p@h:1/x",
            "http://h:1/a b",
            "http://h:1/a%20b",
            "http://h_1:1/x",
            "http://h:1//",
            "http://h:1//x",
            "http://h:1/a//b",
            "http://h:1/.",
            "http://h:1/./x",
            "http://h:1/a/..",
            "http://h:1/a/../b",
            "http://h:1/a/./",
        ] {
            assert_eq!(
                read(&[CASTLIST, ("HEXASCOPE_SOURCES", &format!("ci={url}"))]).unwrap_err(),
                format!(
                    "HEXASCOPE_SOURCES の ci は http://<host>:<port>/<path> の形で、path は無くてよく、英数字と / - _ . ~ だけで、. と .. と空の段（//）が無い（{url}）"
                ),
                "{url}"
            );
        }
    }

    #[test]
    fn 前の版の_four_keys_と_callboard_の名は_読めない値でも読まない() {
        let settings = read(&[
            CASTLIST,
            ("HEXASCOPE_FOUR_KEYS_URL", "https://four-keys.box:8080"),
            ("HEXASCOPE_CALLBOARD_LINK_URL", "http://Callboard.box:8080"),
        ])
        .unwrap();
        assert_eq!(settings, read(&[CASTLIST]).unwrap());
    }

    #[test]
    fn 送る_host_は_書かなければ聞く先のままで_書けば名の合うデータソースだけに当たる() {
        const SOURCES: (&str, &str) = (
            "HEXASCOPE_SOURCES",
            "a=http://castlist.box:8080/api/frames/x,b=http://h:2",
        );
        let settings = read(&[CASTLIST, SOURCES]).unwrap();
        assert_eq!(settings.sources[0].host, "castlist.box:8080");
        assert_eq!(settings.sources[1].host, "h:2");
        // 空の値は、無いのと同じ。
        let settings = read(&[CASTLIST, SOURCES, ("HEXASCOPE_SOURCE_HOSTS", "")]).unwrap();
        assert_eq!(settings.sources[0].host, "castlist.box:8080");
        let settings =
            read(&[CASTLIST, SOURCES, ("HEXASCOPE_SOURCE_HOSTS", "a=127.0.0.1")]).unwrap();
        assert_eq!(settings.sources[0].host, "127.0.0.1");
        // つなぐ先は替えない。
        assert_eq!(settings.sources[0].authority, "castlist.box:8080");
        assert_eq!(
            settings.sources[0].url(),
            "http://castlist.box:8080/api/frames/x"
        );
        assert_eq!(settings.sources[1].host, "h:2");
        let settings = read(&[
            CASTLIST,
            SOURCES,
            ("HEXASCOPE_SOURCE_HOSTS", "b=localhost:65535,a=Other-1.box"),
        ])
        .unwrap();
        assert_eq!(settings.sources[0].host, "Other-1.box");
        assert_eq!(settings.sources[1].host, "localhost:65535");
    }

    #[test]
    fn 送る_host_の形が違えば_訳を書いて断る() {
        const SOURCES: (&str, &str) = ("HEXASCOPE_SOURCES", "a=http://h:1,b=http://h:2");
        let refused = |value: &str| {
            read(&[CASTLIST, SOURCES, ("HEXASCOPE_SOURCE_HOSTS", value)]).unwrap_err()
        };
        for (value, item) in [
            ("a", "a"),
            ("=h", "=h"),
            ("a=", "a="),
            ("a=h,", ""),
            (",", ""),
        ] {
            assert_eq!(
                refused(value),
                format!("HEXASCOPE_SOURCE_HOSTS は 名=<host>[:<port>] を , で並べた形（{item}）"),
                "{value}"
            );
        }
        assert_eq!(
            refused("a=h,a=g"),
            "HEXASCOPE_SOURCE_HOSTS の名 a が 2 度ある"
        );
        // 項目の間の空白は、名の字の誤りとして断る（無い名とは言わない）。
        for name in [" b", "A", "-a"] {
            assert_eq!(
                refused(&format!("a=h,{name}=g")),
                format!(
                    "HEXASCOPE_SOURCE_HOSTS の名は 英小文字・数字・- だけで、英小文字か数字で始まる（{name}）"
                ),
                "{name}"
            );
        }
        assert_eq!(
            refused("c=h"),
            "HEXASCOPE_SOURCE_HOSTS の名 c は、HEXASCOPE_SOURCES に無い"
        );
        assert_eq!(
            refused("castlist=127.0.0.1"),
            "HEXASCOPE_SOURCE_HOSTS の名 castlist は、HEXASCOPE_SOURCES に無い"
        );
        for host in [
            "h:0", "h:65536", "h:", ":1", "h:x", "h h", "h/x", "u@h", "h_1", "名",
        ] {
            assert_eq!(
                refused(&format!("a={host}")),
                format!(
                    "HEXASCOPE_SOURCE_HOSTS の a は <host>[:<port>] の形で、host は英数字と . - だけ、port は 1〜65535（{host}）"
                ),
                "{host}"
            );
        }
        // データソースが無ければ、どの名も無い。
        assert_eq!(
            read(&[CASTLIST, ("HEXASCOPE_SOURCE_HOSTS", "a=h")]).unwrap_err(),
            "HEXASCOPE_SOURCE_HOSTS の名 a は、HEXASCOPE_SOURCES に無い"
        );
    }

    #[test]
    fn 前の名は_書かなければ空で_書けば書いた順の前の名と今の名() {
        const SOURCES: (&str, &str) = ("HEXASCOPE_SOURCES", "a=http://h:1,b=http://h:2");
        assert_eq!(read(&[CASTLIST, SOURCES]).unwrap().aliases, []);
        assert_eq!(
            read(&[CASTLIST, SOURCES, ("HEXASCOPE_SOURCE_ALIASES", "")])
                .unwrap()
                .aliases,
            []
        );
        assert_eq!(
            read(&[
                CASTLIST,
                SOURCES,
                ("HEXASCOPE_SOURCE_ALIASES", "old-a=a,old-b=b,older-a=a")
            ])
            .unwrap()
            .aliases,
            [
                ("old-a".to_owned(), "a".to_owned()),
                ("old-b".to_owned(), "b".to_owned()),
                ("older-a".to_owned(), "a".to_owned()),
            ]
        );
    }

    #[test]
    fn 前の名の形が違えば_訳を書いて断る() {
        const SOURCES: (&str, &str) = ("HEXASCOPE_SOURCES", "a=http://h:1,b=http://h:2");
        let refused = |value: &str| {
            read(&[CASTLIST, SOURCES, ("HEXASCOPE_SOURCE_ALIASES", value)]).unwrap_err()
        };
        for (value, item) in [
            ("x", "x"),
            ("=a", "=a"),
            ("x=", "x="),
            ("x=a,", ""),
            (",", ""),
        ] {
            assert_eq!(
                refused(value),
                format!("HEXASCOPE_SOURCE_ALIASES は 前の名=今の名 を , で並べた形（{item}）"),
                "{value}"
            );
        }
        for (value, name) in [("X=a", "X"), ("x=A", "A"), ("-x=a", "-x"), (" x=a", " x")] {
            assert_eq!(
                refused(value),
                format!(
                    "HEXASCOPE_SOURCE_ALIASES の名は 英小文字・数字・- だけで、英小文字か数字で始まる（{name}）"
                ),
                "{value}"
            );
        }
        // 今の名は HEXASCOPE_SOURCES に在る物だけ（castlist も別名の先にしない）。
        for target in ["c", "castlist"] {
            assert_eq!(
                refused(&format!("x={target}")),
                format!("HEXASCOPE_SOURCE_ALIASES の今の名 {target} は、HEXASCOPE_SOURCES に無い")
            );
        }
        // 前の名は、今あるデータソースの名（castlist も）を使えない。別名の先を、また別名の元にもしない。
        for alias in ["b", "castlist"] {
            assert_eq!(
                refused(&format!("{alias}=a")),
                format!(
                    "HEXASCOPE_SOURCE_ALIASES の前の名 {alias} は、今あるデータソースの名と重なる"
                )
            );
        }
        assert_eq!(
            refused("x=a,x=b"),
            "HEXASCOPE_SOURCE_ALIASES の前の名 x が 2 度ある"
        );
        // データソースが無ければ、どの今の名も無い。
        assert_eq!(
            read(&[CASTLIST, ("HEXASCOPE_SOURCE_ALIASES", "x=a")]).unwrap_err(),
            "HEXASCOPE_SOURCE_ALIASES の今の名 a は、HEXASCOPE_SOURCES に無い"
        );
    }
}
