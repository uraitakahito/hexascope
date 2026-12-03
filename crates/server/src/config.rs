//! 設定（環境変数）。起きる時に 1 度読み、形が違えば起きない。
//!
//! | 名 | 中身 | 既定 |
//! |---|---|---|
//! | `HEXASCOPE_LISTEN` | 待ち受ける所 | `0.0.0.0:8080` |
//! | `HEXASCOPE_CASTLIST_URL` | castlist に聞く先 | 無い（要る） |
//! | `HEXASCOPE_AGENT_DOCS_URL` | 手伝いの種類の解説の JSON（roster の docs の `agents.json`）の URL | 無い（解説を出さない） |
//! | `HEXASCOPE_FOUR_KEYS_URL` | four-keys に聞く先（`/api/four-keys` の中継） | 無い（`/api/four-keys` は 404） |
//! | `HEXASCOPE_CALLBOARD_LINK_URL` | 画面が出す callboard への link の頭 | `http://127.0.0.1:8803` |
//!
//! 聞く先（castlist・four-keys）は `http://<host>:<port>` の形だけを受ける（callboard が castlist の居場所を読む決まりと同じ）。
//! callboard の link の頭は、画面（ブラウザ）に渡す字なので、もう少し狭く: `http://<host>:<port>` で、host は小文字の英数字と
//! `.`・`-` だけ・path は無い（後ろの `/` は落とす）。
//! 解説の JSON の URL は、画面（ブラウザ）が直に読む先で、CSP の `connect-src` にもそのまま書く。だから字を限る:
//! `https://<host>[:<port>]/<path>`（試験のために `http://127.0.0.1:<port>/<path>`・`http://localhost:<port>/<path>` も）で、
//! path は英数字と `/`・`-`・`_`・`.`・`~` だけ・`/` で終わらない（CSP の source は、`/` で終わらない path ならその URL だけに当たる）。
//! `?`・`#`・`;`・`,`・空白・利用者の名は受けない。ブラウザが読む URL と字のまま同じになるよう、host の大文字・書かなくてよい port
//! （`https` の `:443`・`http` の `:80`）・path の `.`・`..`・空の段（`//`）も受けない（受けると、画面の比べと CSP が黙って合わない）。

/// 待ち受ける所の既定（container の中）。
pub const DEFAULT_LISTEN: &str = "0.0.0.0:8080";

/// callboard への link の頭の既定（host の callboard）。
pub const DEFAULT_CALLBOARD_LINK: &str = "http://127.0.0.1:8803";

/// 読んだ設定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub listen: String,
    /// castlist に聞く先（`http://<host>:<port>`。後ろの `/` は無い）。
    pub castlist: String,
    /// 手伝いの種類の解説の JSON の URL（[`parse_docs_url`] で確かめた字）。無ければ、画面は解説を出さない。
    pub agent_docs: Option<String>,
    /// four-keys に聞く先（`http://<host>:<port>`。後ろの `/` は無い）。無ければ `/api/four-keys` は 404。
    pub four_keys: Option<String>,
    /// 画面が出す callboard への link の頭（[`parse_link`] で確かめた字。後ろの `/` は無い）。
    pub callboard_link: String,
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
        let value = get(name)
            .ok_or_else(|| format!("{name} が無い（聞く先を http://<host>:<port> の形で書く）"))?;
        let castlist = parse_base(&value).map_err(|rule| format!("{name} は {rule}"))?;
        let name = "HEXASCOPE_AGENT_DOCS_URL";
        let agent_docs = get(name)
            .map(|value| parse_docs_url(&value).map_err(|rule| format!("{name} は {rule}")))
            .transpose()?;
        let name = "HEXASCOPE_FOUR_KEYS_URL";
        let four_keys = get(name)
            .map(|value| parse_base(&value).map_err(|rule| format!("{name} は {rule}")))
            .transpose()?;
        let name = "HEXASCOPE_CALLBOARD_LINK_URL";
        let callboard_link = get(name)
            .map(|value| parse_link(&value).map_err(|rule| format!("{name} は {rule}")))
            .transpose()?
            .unwrap_or_else(|| DEFAULT_CALLBOARD_LINK.to_owned());
        Ok(Self {
            listen: get("HEXASCOPE_LISTEN").unwrap_or_else(|| DEFAULT_LISTEN.to_owned()),
            castlist,
            agent_docs,
            four_keys,
            callboard_link,
        })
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

/// callboard への link の頭を確かめる（字の決まりは、この file の頭）。後ろの `/` を落とした字を返す。
pub fn parse_link(url: &str) -> Result<String, String> {
    let rule = || {
        format!(
            "http://<host>:<port> の形で、host は小文字の英数字と . - だけ・path は無い（{url}）"
        )
    };
    let base = parse_base(url).map_err(|_| rule())?;
    let lower = base
        .strip_prefix("http://")
        .and_then(|addr| addr.rsplit_once(':'))
        .is_some_and(|(host, _)| !host.bytes().any(|b| b.is_ascii_uppercase()));
    if lower { Ok(base) } else { Err(rule()) }
}

/// `http://<host>:<port>`（後ろの `/` は無くてよい）を、後ろの `/` の無い形にそろえる。path・利用者の名・`https://` は受けない。
fn parse_base(url: &str) -> Result<String, String> {
    let rule = || format!("http://<host>:<port> の形（{url}）");
    let addr = url
        .strip_prefix("http://")
        .map(|rest| rest.strip_suffix('/').unwrap_or(rest))
        .ok_or_else(rule)?;
    let (host, port) = addr.rsplit_once(':').ok_or_else(rule)?;
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
    let port_ok =
        port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|p| p > 0);
    if !host_ok || !port_ok {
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
        assert_eq!(settings.castlist, "http://castlist.box:8080");
    }

    #[test]
    fn 書いた値を使い_空の値は無いのと同じ() {
        let settings = read(&[
            ("HEXASCOPE_LISTEN", "127.0.0.1:18814"),
            ("HEXASCOPE_CASTLIST_URL", "http://127.0.0.1:8802"),
        ])
        .unwrap();
        assert_eq!(settings.listen, "127.0.0.1:18814");
        assert_eq!(settings.castlist, "http://127.0.0.1:8802");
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
                "HEXASCOPE_CASTLIST_URL が無い（聞く先を http://<host>:<port> の形で書く）"
            );
        }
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

    #[test]
    fn four_keys_に聞く先は_書かなければ無く_書けば後ろの_スラッシュを落とす() {
        let settings = read(&[CASTLIST]).unwrap();
        assert_eq!(settings.four_keys, None);
        assert_eq!(
            read(&[CASTLIST, ("HEXASCOPE_FOUR_KEYS_URL", "")])
                .unwrap()
                .four_keys,
            None
        );
        for (value, want) in [
            ("http://four-keys.box:8080/", "http://four-keys.box:8080"),
            ("http://127.0.0.1:8807", "http://127.0.0.1:8807"),
        ] {
            assert_eq!(
                read(&[CASTLIST, ("HEXASCOPE_FOUR_KEYS_URL", value)])
                    .unwrap()
                    .four_keys
                    .as_deref(),
                Some(want)
            );
        }
    }

    #[test]
    fn four_keys_に聞く先の形が違えば_名と値を書いて断る() {
        for value in [
            "https://four-keys.box:8080",
            "http://four-keys.box",
            "http://four-keys.box:8080/api",
            "http://user@four-keys.box:8080",
            "http://four-keys.box:0",
            "four-keys.box:8080",
            "なんでも",
        ] {
            assert_eq!(
                read(&[CASTLIST, ("HEXASCOPE_FOUR_KEYS_URL", value)]).unwrap_err(),
                format!("HEXASCOPE_FOUR_KEYS_URL は http://<host>:<port> の形（{value}）")
            );
        }
    }

    #[test]
    fn callboard_の_link_は_既定が_8803_で_書けば後ろの_スラッシュを落とす() {
        assert_eq!(DEFAULT_CALLBOARD_LINK, "http://127.0.0.1:8803");
        assert_eq!(
            read(&[CASTLIST]).unwrap().callboard_link,
            "http://127.0.0.1:8803"
        );
        assert_eq!(
            read(&[CASTLIST, ("HEXASCOPE_CALLBOARD_LINK_URL", "")])
                .unwrap()
                .callboard_link,
            "http://127.0.0.1:8803"
        );
        for (value, want) in [
            ("http://callboard.box:8080/", "http://callboard.box:8080"),
            ("http://localhost:18803", "http://localhost:18803"),
            ("http://a-b.c9:1", "http://a-b.c9:1"),
        ] {
            assert_eq!(
                read(&[CASTLIST, ("HEXASCOPE_CALLBOARD_LINK_URL", value)])
                    .unwrap()
                    .callboard_link,
                want
            );
        }
    }

    #[test]
    fn callboard_の_link_の形が違えば_名と値を書いて断る() {
        for value in [
            "https://callboard.box:8080",
            "http://Callboard.box:8080",
            "http://callboard.box",
            "http://callboard.box:8080/messages",
            "http://callboard.box:8080//",
            "http://callboard.box:8080?x=1",
            "http://callboard.box:8080#a",
            "http://user@callboard.box:8080",
            "http://call_board.box:8080",
            "http://callboard.box:0",
            "http://callboard.box:99999",
            "http://:8080",
            "javascript:alert(1)",
            "なんでも",
        ] {
            assert_eq!(
                read(&[CASTLIST, ("HEXASCOPE_CALLBOARD_LINK_URL", value)]).unwrap_err(),
                format!(
                    "HEXASCOPE_CALLBOARD_LINK_URL は http://<host>:<port> の形で、host は小文字の英数字と . - だけ・path は無い（{value}）"
                ),
                "{value}"
            );
        }
    }
}
