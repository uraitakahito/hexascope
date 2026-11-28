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
