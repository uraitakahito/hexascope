//! 画面を配る道: `/`（HTML）・`/app.css`・`/boot.js`・`/usagescope.js`・`/usagescope_bg.wasm`。
//!
//! 配る file は、binary に埋め込む。どれも `Cache-Control: no-cache` と、中身の写し（SHA-256 の頭）の `ETag` を付け、
//! `If-None-Match` が合えば 304 で返す（ブラウザは毎回確かめ、変わっていなければ本文を取り直さない）。

/// 配る file 1 つ。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Asset {
    /// 道（`/app.css` など）。
    pub(crate) path: &'static str,
    pub(crate) content_type: &'static str,
    pub(crate) body: &'static [u8],
}

/// 配る file（まだ無い）。
pub(crate) const ASSETS: [Asset; 0] = [];

/// 中身の写しの `ETag`（SHA-256 の頭の 8 byte を 16 進にし、`"` で囲んだ字）。
pub(crate) fn etag(body: &[u8]) -> String {
    let _ = body;
    String::new()
}

/// `If-None-Match` の値（`,` で並べた `ETag`。`*` はどれにも合う）が、`etag` に合うか。弱い印（`W/`）は外して比べる。
pub(crate) fn matches(if_none_match: &str, etag: &str) -> bool {
    let _ = (if_none_match, etag);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etag_は_中身の_sha_256_の頭の_16_字を_囲んだ字() {
        // SHA-256("") = e3b0c442 98fc1c14 …、SHA-256("abc") = ba7816bf 8f01cfea …
        assert_eq!(etag(b""), "\"e3b0c44298fc1c14\"");
        assert_eq!(etag(b"abc"), "\"ba7816bf8f01cfea\"");
    }

    #[test]
    fn if_none_match_の突き合わせ() {
        let etag = "\"ba7816bf8f01cfea\"";
        for sent in [
            "\"ba7816bf8f01cfea\"",
            "W/\"ba7816bf8f01cfea\"",
            "\"0000000000000000\", \"ba7816bf8f01cfea\"",
            "\"0000000000000000\",W/\"ba7816bf8f01cfea\"  ",
            "*",
        ] {
            assert!(matches(sent, etag), "{sent}");
        }
        for sent in [
            "",
            "\"0000000000000000\"",
            "ba7816bf8f01cfea",
            "\"ba7816bf\"",
            "\"ba7816bf8f01cfea",
        ] {
            assert!(!matches(sent, etag), "{sent}");
        }
    }
}
