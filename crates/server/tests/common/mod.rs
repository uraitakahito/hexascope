//! 試験の道具: castlist・four-keys の代わりに、決めた答えを返す偽の server を process の中に立て、hexascope の Router を直に呼ぶ。
// 試験ごとに使う物が違う。
#![allow(dead_code)]

pub mod castlist;
pub mod four_keys;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Query, Request};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use hexascope::config::Settings;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

/// 偽の server が受けた要求 1 つ。
#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    /// path と引数（`/api/usage?from=…`）。
    pub uri: String,
    pub headers: HeaderMap,
}

impl Seen {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    pub fn path(&self) -> String {
        self.uri.parse::<Uri>().unwrap().path().to_owned()
    }

    /// 引数（名 → 値。% の字を戻した物）。
    pub fn query(&self) -> HashMap<String, String> {
        Query::<HashMap<String, String>>::try_from_uri(&self.uri.parse().unwrap())
            .unwrap()
            .0
    }
}

/// 偽の castlist（か four-keys）。127.0.0.1 の空いた port で待ち、受けた要求を残す。落とすと止まる。
pub struct Fake {
    pub addr: SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Fake {
    /// この道で起こす。
    pub async fn start(routes: Router) -> Self {
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let record = seen.clone();
        let routes = routes.layer(middleware::from_fn(move |request: Request, next: Next| {
            record.lock().unwrap().push(Seen {
                method: request.method().to_string(),
                uri: request.uri().to_string(),
                headers: request.headers().clone(),
            });
            next.run(request)
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            axum::serve(listener, routes).await.unwrap();
        });
        Self { addr, seen, task }
    }

    /// 聞く先（`http://127.0.0.1:<port>`）。
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// 受けた要求（受けた順）。
    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    /// この偽の castlist に聞く hexascope の Router。
    pub fn app(&self) -> Router {
        hexascope::app(&settings(&self.url()))
    }

    pub fn app_with(&self, config: hexascope::Config) -> Router {
        hexascope::app_with(&settings(&self.url()), config)
    }

    /// この偽の four-keys に聞く hexascope の Router（castlist は、だれも待っていない所。つながない）。
    pub fn four_keys_app_with(&self, config: hexascope::Config) -> Router {
        hexascope::app_with(&four_keys_settings(Some(&self.url())), config)
    }

    pub fn four_keys_app(&self) -> Router {
        self.four_keys_app_with(hexascope::Config::default())
    }
}

/// だれも待っていない所（`127.0.0.1:1`）。
///
/// 空いた口を取って放した所にすると、並んで走る別の試験の偽の server が同じ口を取ることがあり、頼みがそこに届いて
/// 試験が揺れた（AI-56。Linux では手放した口がまた渡る）。番号 1 は、OS が `127.0.0.1:0` で渡す帯（既定で Linux は
/// 32768〜、macOS は 49152〜）の外なので、並ぶ試験の偽の server が取ることは無い。待ち受ける物が居れば、揺れでなく、
/// ここで落ちる。
pub const NOWHERE: &str = "127.0.0.1:1";

/// だれも待っていない所の URL（つなぐと、すぐ断られる）。
pub async fn nowhere() -> String {
    assert_refused(NOWHERE);
    format!("http://{NOWHERE}")
}

/// `addr` へつなぎ、すぐ断られる（ECONNREFUSED）ことを確かめる。つながった・待たされた時は、訳を書いて落ちる。
pub fn assert_refused(addr: &str) {
    let to = addr.parse().unwrap();
    match std::net::TcpStream::connect_timeout(&to, Duration::from_secs(2)) {
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {}
        Ok(_) => panic!(
            "{addr} で何かが待ち受けている。だれも待っていない所の試験は、この機械では流せない"
        ),
        Err(e) => panic!(
            "{addr} へつなぐと、断られずに {e} になった。だれも待っていない所の試験は、この機械では流せない"
        ),
    }
}

pub fn json(status: StatusCode, body: &str) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/json")],
        body.to_owned(),
    )
        .into_response()
}

pub fn settings(castlist: &str) -> Settings {
    Settings {
        listen: "127.0.0.1:0".to_owned(),
        castlist: castlist.to_owned(),
        agent_docs: None,
        four_keys: None,
        callboard_link: hexascope::config::DEFAULT_CALLBOARD_LINK.to_owned(),
    }
}

/// four-keys に聞く先を書いた設定（castlist は書くだけで、つながない）。
pub fn four_keys_settings(four_keys: Option<&str>) -> Settings {
    Settings {
        four_keys: four_keys.map(str::to_owned),
        ..settings("http://127.0.0.1:9")
    }
}

/// castlist を呼ばない道（守りの層・入口・`/healthz`）の試験の Router。聞く先は書くだけで、つながない。
pub fn app() -> Router {
    app_with(hexascope::Config::default())
}

pub fn app_with(config: hexascope::Config) -> Router {
    hexascope::app_with(&settings("http://127.0.0.1:9"), config)
}

pub async fn send(router: &Router, request: Request) -> (StatusCode, HeaderMap, String) {
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

/// host の browser からの `GET`。
pub fn get(path: &str) -> Request {
    with_host("GET", path, "127.0.0.1:8804")
}

pub fn with_host(method: &str, path: &str, host: &str) -> Request {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, host)
        .body(Body::empty())
        .unwrap()
}

/// 誤りの答えの型の名（header `X-Amzn-Errortype`）。
pub fn error_type(headers: &HeaderMap) -> &str {
    headers
        .get("x-amzn-errortype")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

/// 断る答えの形: 種類の header・JSON の本文・`message` の字・`code`（字の鍵）と `values`（差し込む値）。`message` と `code` を返す。
pub fn refused(headers: &HeaderMap, body: &str, kind: &str) -> (String, String) {
    assert_eq!(error_type(headers), kind, "{body}");
    assert_eq!(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/json"),
        "{body}"
    );
    let json: Value = serde_json::from_str(body).unwrap_or_else(|e| panic!("{e}: {body}"));
    let message = json["message"].as_str().unwrap_or_else(|| panic!("{body}"));
    let code = json["code"].as_str().unwrap_or_else(|| panic!("{body}"));
    assert!(json["values"].is_object(), "{body}");
    assert_eq!(json.as_object().unwrap().len(), 3, "{body}");
    (message.to_owned(), code.to_owned())
}

/// 決めた長さの間、何も届かない本文（送り手が本文を送り終えない形）。
pub struct Stalled(Pin<Box<tokio::time::Sleep>>);

impl Stalled {
    pub fn body(wait: Duration) -> Body {
        Body::new(Self(Box::pin(tokio::time::sleep(wait))))
    }
}

impl http_body::Body for Stalled {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        self.0.as_mut().poll(cx).map(|()| None)
    }
}
