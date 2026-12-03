//! 画面に渡す設定の道 `/api/config` と、設定から組む CSP。
//! - `/api/config` は、手伝いの種類の解説の JSON の URL（`HEXASCOPE_AGENT_DOCS_URL`。無ければ `null`）・four-keys に聞く先が
//!   在るか（`HEXASCOPE_FOUR_KEYS_URL`。聞く先の字は出さない）・callboard への link の頭（`HEXASCOPE_CALLBOARD_LINK_URL`）を返すだけ。
//! - URL があれば、画面（HTML）の CSP の `connect-src` に、その URL だけを足す（画面が直に読むため）。無ければ今の CSP のまま。
mod common;

use axum::Router;
use axum::http::{StatusCode, header};
use common::{get, send, settings};
use serde_json::{Value, json};

const DOCS: &str = "https://uraitakahito.github.io/roster/agents.json";

fn app(agent_docs: Option<&str>) -> Router {
    let mut settings = settings("http://127.0.0.1:9");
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
        assert_eq!(
            body,
            json!({ "agentDocs": want, "fourKeys": false, "callboardLink": "http://127.0.0.1:8803" })
        );
    }
}

#[tokio::test]
async fn 設定の道は_four_keys_の有無と_callboard_の_link_の頭を返す() {
    let mut settings = settings("http://127.0.0.1:9");
    settings.four_keys = Some("http://four-keys.box:8080".to_owned());
    settings.callboard_link = "http://callboard.box:8080".to_owned();
    let (status, _, body) = send(&hexascope::app(&settings), get("/api/config")).await;
    assert_eq!(status, StatusCode::OK);
    let body: Value = serde_json::from_str(&body).unwrap();
    // 聞く先の字は画面に渡さない（在るかだけ）。
    assert_eq!(
        body,
        json!({ "agentDocs": null, "fourKeys": true, "callboardLink": "http://callboard.box:8080" })
    );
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
