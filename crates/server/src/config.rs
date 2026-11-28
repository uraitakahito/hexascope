//! 設定（環境変数）。起きる時に 1 度読み、形が違えば起きない。
//!
//! | 名 | 中身 | 既定 |
//! |---|---|---|
//! | `USAGESCOPE_LISTEN` | 待ち受ける所 | `0.0.0.0:8080` |
//! | `USAGESCOPE_CASTLIST_URL` | castlist に聞く先 | 無い（要る） |
//!
//! 聞く先は `http://<host>:<port>` の形だけを受ける（callboard が castlist の居場所を読む決まりと同じ）。

/// 待ち受ける所の既定（container の中）。
pub const DEFAULT_LISTEN: &str = "0.0.0.0:8080";

/// 読んだ設定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub listen: String,
    /// castlist に聞く先（`http://<host>:<port>`。後ろの `/` は無い）。
    pub castlist: String,
}

impl Settings {
    /// 環境変数から読む。形が違えば、その訳。
    pub fn from_env() -> Result<Self, String> {
        Self::read(|name| std::env::var(name).ok())
    }

    /// 名から値を引く関数で読む（試験は環境変数を使わずに呼ぶ）。空の値は、無いのと同じ。
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let get = |name: &str| get(name).filter(|v| !v.is_empty());
        let name = "USAGESCOPE_CASTLIST_URL";
        let value = get(name)
            .ok_or_else(|| format!("{name} が無い（聞く先を http://<host>:<port> の形で書く）"))?;
        let castlist = parse_base(&value).map_err(|rule| format!("{name} は {rule}"))?;
        Ok(Self {
            listen: get("USAGESCOPE_LISTEN").unwrap_or_else(|| DEFAULT_LISTEN.to_owned()),
            castlist,
        })
    }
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

    const CASTLIST: (&str, &str) = ("USAGESCOPE_CASTLIST_URL", "http://castlist.box:8080/");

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
            ("USAGESCOPE_LISTEN", "127.0.0.1:18814"),
            ("USAGESCOPE_CASTLIST_URL", "http://127.0.0.1:8802"),
        ])
        .unwrap();
        assert_eq!(settings.listen, "127.0.0.1:18814");
        assert_eq!(settings.castlist, "http://127.0.0.1:8802");
        assert_eq!(
            read(&[("USAGESCOPE_LISTEN", ""), CASTLIST]).unwrap().listen,
            "0.0.0.0:8080"
        );
    }

    #[test]
    fn 聞く先が無ければ_名を書いて断る() {
        for pairs in [
            &[][..],
            &[("USAGESCOPE_LISTEN", "127.0.0.1:18814")][..],
            &[("USAGESCOPE_CASTLIST_URL", "")][..],
        ] {
            assert_eq!(
                read(pairs).unwrap_err(),
                "USAGESCOPE_CASTLIST_URL が無い（聞く先を http://<host>:<port> の形で書く）"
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
                read(&[("USAGESCOPE_CASTLIST_URL", value)]).unwrap_err(),
                format!("USAGESCOPE_CASTLIST_URL は http://<host>:<port> の形（{value}）")
            );
        }
    }
}
