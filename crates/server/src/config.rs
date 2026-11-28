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
        // 空の実装（試験を先に書くための形）: 聞く先は、確かめずに、そのまま持つ。
        let castlist = get("USAGESCOPE_CASTLIST_URL").unwrap_or_default();
        Ok(Self {
            listen: get("USAGESCOPE_LISTEN").unwrap_or_else(|| DEFAULT_LISTEN.to_owned()),
            castlist,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pairs: &[(&str, &str)]) -> Settings {
        Settings::read(|name| {
            pairs
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        })
        .unwrap()
    }

    #[test]
    fn 何も書かなければ既定() {
        assert_eq!(read(&[]).listen, "0.0.0.0:8080");
        assert_eq!(DEFAULT_LISTEN, "0.0.0.0:8080");
    }

    #[test]
    fn 書いた値を使い_空の値は無いのと同じ() {
        assert_eq!(
            read(&[("USAGESCOPE_LISTEN", "127.0.0.1:18814")]).listen,
            "127.0.0.1:18814"
        );
        assert_eq!(read(&[("USAGESCOPE_LISTEN", "")]).listen, "0.0.0.0:8080");
    }
}
