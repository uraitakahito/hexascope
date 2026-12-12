//! 画面に渡す設定の道 `/api/config` と、設定から組む CSP。
//! - `/api/config` は、agent type の解説の JSON の URL（`HEXASCOPE_AGENT_DOCS_URL`。無ければ `null`）を返すだけ。
//!   前の版が読んだ `HEXASCOPE_FOUR_KEYS_URL`・`HEXASCOPE_CALLBOARD_LINK_URL` は読まない（`/api/four-keys` も無い）。
//! - URL があれば、画面（HTML）の CSP の `connect-src` に、その URL だけを足す（画面が直に読むため）。無ければ今の CSP のまま。
mod common;

use axum::Router;
use axum::http::{StatusCode, header};
use common::{get, send, settings};
use hexascope::config::Settings;
use serde_json::{Value, json};

const DOCS: &str = "https://uraitakahito.github.io/roster/agents.json";

fn app(agent_docs: Option<&str>) -> Router {
    let mut settings = settings("spare=http://127.0.0.1:9");
    settings.agent_docs = agent_docs.map(str::to_owned);
    hexascope::app(&settings)
}

#[tokio::test]
async fn 設定の道は_解説の_json_の_url_を返し_無ければ_null() {
    for (agent_docs, want) in [(Some(DOCS), json!(DOCS)), (None, Value::Null)] {
        let (status, headers, body) = send(&app(agent_docs), get("/api/config")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            headers.get(header::CONTENT_TYPE).unwrap(),
            "application/json"
        );
        assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
        // JSON の答えには CSP を付けない（HTML だけ）。
        assert!(!headers.contains_key(header::CONTENT_SECURITY_POLICY));
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(body, json!({ "agentDocs": want }));
    }
}

/// 環境変数の代わりの名と値から設定を読み、Router を組む。
fn app_from(pairs: &[(&str, &str)]) -> Router {
    let settings = Settings::read(|name| {
        pairs
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| (*v).to_owned())
    })
    .unwrap();
    hexascope::app(&settings)
}

/// データソース 1 つと、前の版が読んだ four-keys に聞く先（だれも待っていない所）と callboard への link の頭（今は読まない）。
const OLD: [(&str, &str); 3] = [
    ("HEXASCOPE_SOURCES", "spare=http://127.0.0.1:9"),
    ("HEXASCOPE_FOUR_KEYS_URL", "http://127.0.0.1:1"),
    ("HEXASCOPE_CALLBOARD_LINK_URL", "http://callboard.box:8080"),
];

#[tokio::test]
async fn 設定の道は_four_keys_と_callboard_の欄を返さない() {
    // 前の版の設定を書いて起こしても、解説の URL だけを返す。
    let (status, _, body) = send(&app_from(&OLD), get("/api/config")).await;
    assert_eq!(status, StatusCode::OK);
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body, json!({ "agentDocs": null }));
}

#[tokio::test]
async fn four_keys_の道は_無い() {
    // four-keys に聞く先を書いても、`/api/four-keys` は無い道（404）。
    let (status, _, body) = send(
        &app_from(&OLD),
        get("/api/four-keys?from=2026-11-01T00:00:00Z&to=2026-11-08T00:00:00Z"),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test]
async fn 入口の_csp_は_設定があれば_connect_src_に_その_url_だけを足す() {
    let (_, headers, _) = send(&app(Some(DOCS)), get("/")).await;
    let csp = headers
        .get(header::CONTENT_SECURITY_POLICY)
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(csp, hexascope::csp(Some(DOCS)));
    assert_eq!(
        csp,
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; \
         connect-src 'self' https://uraitakahito.github.io/roster/agents.json; frame-ancestors 'none'; \
         base-uri 'none'; form-action 'self'"
    );
    // 設定が無ければ、今の CSP のまま。
    let (_, headers, _) = send(&app(None), get("/")).await;
    assert_eq!(
        headers.get(header::CONTENT_SECURITY_POLICY).unwrap(),
        hexascope::CSP
    );
    assert_eq!(hexascope::csp(None), hexascope::CSP);
}

#[tokio::test]
async fn 設定の道も_守りの層を通る() {
    // 外の Host は断る（ほかの道と同じ）。
    let (status, _, _) = send(
        &app(Some(DOCS)),
        common::with_host("GET", "/api/config", "evil.example"),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // 書く method は断る。
    let (status, _, _) = send(
        &app(Some(DOCS)),
        common::with_host("POST", "/api/config", "127.0.0.1:8804"),
    )
    .await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}
