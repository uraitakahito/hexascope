//! 設定（環境変数）。起きる時に 1 度読む。

/// 待ち受ける所の既定（container の中）。
pub const DEFAULT_LISTEN: &str = "0.0.0.0:8080";

/// 読んだ設定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub listen: String,
}

impl Settings {
    /// 環境変数から読む。
    pub fn from_env() -> Self {
        Self::read(|name| std::env::var(name).ok())
    }

    /// 名から値を引く関数で読む（試験は環境変数を使わずに呼ぶ）。
    pub fn read(_get: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            listen: String::new(),
        }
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
