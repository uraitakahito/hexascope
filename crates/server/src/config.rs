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
