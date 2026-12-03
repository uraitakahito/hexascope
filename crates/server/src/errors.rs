//! 画面でない答えの誤りの形。
use axum::http::{HeaderName, StatusCode, header};
use axum::response::{IntoResponse, Response};

/// 断る訳の字（鍵と、差し込む数）。日本語の字は、鍵の字（[`ja`]）の `{{n}}` に数を入れた物。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    key: &'static str,
    n: Option<u64>,
}

impl Text {
    pub const fn new(key: &'static str) -> Self {
        Self { key, n: None }
    }

    /// 字の `{{n}}` に入れる数を付ける。
    pub const fn with_n(mut self, n: u64) -> Self {
        self.n = Some(n);
        self
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = ja(self.key);
        match self.n {
            Some(n) => f.write_str(&text.replace("{{n}}", &n.to_string())),
            None => f.write_str(text),
        }
    }
}

/// 鍵の日本語の字（守りの層の鍵は、callboard の同じ鍵の字と同じ。`errors.method` と、中継の道の鍵
/// （`errors.rows.…`・`errors.upstream`・`errors.fourKeys.…`）は hexascope の物）。
fn ja(key: &'static str) -> &'static str {
    match key {
        "errors.host" => "Host は 127.0.0.1 か localhost だけを受ける",
        "errors.origin" => "browser の中のページからは書けない",
        "errors.method" => "GET と HEAD だけを受ける",
        "errors.tooSlow.seconds" => "時間がかかりすぎた（{{n}} 秒）。少し待ってから送り直す",
        "errors.tooSlow.ms" => "時間がかかりすぎた（{{n}} ms）。少し待ってから送り直す",
        "errors.tooLarge" => "本文は {{n}} MiB まで",
        "errors.unreadableBody" => "本文を読めない",
        "errors.rows.missing" => "from と to がどちらも要る（RFC 3339 の時刻）",
        "errors.rows.time" => "from と to は RFC 3339 の時刻（2026-11-28T00:00:00Z の形）",
        "errors.rows.tooLong" => "期間は {{n}} 日まで",
        "errors.rows.busy" => "castlist を読む問いが並びすぎている。少し待ってから送り直す",
        "errors.rows.waited" => {
            "castlist を読む順が、期限までに回ってこなかった。少し待ってから送り直す"
        }
        "errors.upstream" => "castlist に聞けない",
        "errors.fourKeys.notConfigured" => {
            "four-keys に聞く先が設定されていない（HEXASCOPE_FOUR_KEYS_URL）"
        }
        "errors.fourKeys.missing" => "from と to がどちらも要る（RFC 3339 の時刻）",
        "errors.fourKeys.time" => "from と to は RFC 3339 の時刻（2026-11-28T00:00:00Z の形）",
        "errors.fourKeys.tooLong" => "期間は {{n}} 日まで",
        "errors.fourKeys.busy" => "four-keys を読む問いが込んでいる。少し待ってから送り直す",
        "errors.fourKeys.upstream" => "four-keys に聞けない",
        _ => key,
    }
}

/// 守りの層と、中継の道（`/api/rows`・`/api/four-keys`）が返す誤りの答え。castlist・pagetray・callboard の誤りと同じ restJson1 の形にする:
/// header `X-Amzn-Errortype` に型の名（`kind`）、本文は JSON の `{"message":…,"code":…,"values":{…}}`。
/// `message` は日本語の字、`code` はその字の鍵、`values` は差し込む値。
pub fn reply(status: StatusCode, kind: &'static str, message: &Text) -> Response {
    let values = match message.n {
        Some(n) => serde_json::json!({ "n": n }),
        None => serde_json::json!({}),
    };
    (
        status,
        [
            (header::CONTENT_TYPE, "application/json"),
            (HeaderName::from_static("x-amzn-errortype"), kind),
        ],
        serde_json::json!({
            "message": message.to_string(),
            "code": message.key,
            "values": values,
        })
        .to_string(),
    )
        .into_response()
}
