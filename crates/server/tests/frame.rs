//! `GET /api/frame?from=…&to=…`: 問いの形の確かめ（400）・答えの header・時間切れ。`source` を書かない問い（既定のデータソース）で見る。
//! 偽のデータソース（`common::echo`。問いの期間を書き込んだ frame を返す）に向けて Router を直に呼び、答えと、偽のデータソースが
//! 受けた要求（`fake.seen()`）の両方を見る。中継の中身（名を書いた問い・既定の選び・502 の形）は `sources.rs` で見る。
mod common;

use std::time::{Duration, Instant};

use axum::Router;
use axum::http::{Request, StatusCode, header};
use common::{Fake, MINIMAL, Stalled, echo, get, listed, refused, send, settings, with_host};
use hexascope::Config;
use hexascope_core::frame::Frame;
use serde_json::{Value, json};

const DAY: (&str, &str) = ("2026-11-22T00:00:00Z", "2026-11-23T00:00:00Z");

/// `/api/frame` に聞く path（`source` は書かない）。
fn frame(from: &str, to: &str) -> String {
    format!("/api/frame?from={from}&to={to}")
}

/// この偽のデータソースだけを書いた Router。
fn app(fake: &Fake, config: Config) -> Router {
    hexascope::app_with(&settings(&listed(fake)), config)
}

/// 200 の答えを、読んで確かめた frame にして返す。
async fn ok(app: &Router, path: &str) -> Frame {
    let (status, _, body) = send(app, get(path)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    Frame::parse(&body).unwrap_or_else(|e| panic!("{e}: {body}"))
}

#[tokio::test]
async fn 引数が無い_読めない_期間が_366_日を超える問いは_400_で_データソースに聞かない() {
    assert_eq!(hexascope::MAX_RANGE_DAYS, 366);
    let fake = echo(Duration::ZERO).await;
    let app = app(&fake, Config::default());
    let t = DAY.0;
    let missing = "from と to がどちらも要る（RFC 3339 の時刻）";
    let unreadable = "from と to は RFC 3339 の時刻（2026-11-28T00:00:00Z の形）";
    for (path, code, message) in [
        ("/api/frame".to_owned(), "errors.rows.missing", missing),
        (
            format!("/api/frame?from={t}"),
            "errors.rows.missing",
            missing,
        ),
        (format!("/api/frame?to={t}"), "errors.rows.missing", missing),
        (
            format!("/api/frame?from=&to={t}"),
            "errors.rows.time",
            unreadable,
        ),
        (frame("yesterday", t), "errors.rows.time", unreadable),
        (frame("2026-11-21", t), "errors.rows.time", unreadable),
        (
            frame(t, "2026-11-23%2000:00:00"),
            "errors.rows.time",
            unreadable,
        ),
        // UTC に直すと年が 9999 を越える（読めた時刻でも、UTC に直せなければ断る。落ちない）。
        (
            frame("9999-12-31T23:00:00-05:00", "9999-12-31T23:00:00-05:00"),
            "errors.rows.time",
            unreadable,
        ),
        // UTC に直すと年が 0 より前になる（RFC 3339 の字にできないので断る）。
        (
            frame("0000-01-01T00:00:00%2B05:00", "0000-01-01T00:00:00%2B05:00"),
            "errors.rows.time",
            unreadable,
        ),
        // 366 日と 1 ミリ秒。
        (
            frame("2025-11-28T00:00:00Z", "2026-11-29T00:00:00.001Z"),
            "errors.rows.tooLong",
            "期間は 366 日まで",
        ),
    ] {
        let (status, headers, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        let (got_message, got_code) = refused(&headers, &body, "ValidationException");
        assert_eq!(got_code, code, "{path}");
        assert_eq!(got_message, message, "{path}");
    }
    let (_, headers, body) = send(
        &app,
        get(&frame("2025-11-28T00:00:00Z", "2026-11-29T00:00:00.001Z")),
    )
    .await;
    refused(&headers, &body, "ValidationException");
    let json: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["values"], json!({"n": 366}));
    assert_eq!(fake.seen().len(), 0, "{:#?}", fake.seen());

    // ちょうど 366 日は受ける。期間は分けずに、そのままデータソースに 1 度聞く。
    let got = ok(&app, &frame("2025-11-28T00:00:00Z", "2026-11-29T00:00:00Z")).await;
    assert_eq!(got.from, "2025-11-28T00:00:00Z");
    assert_eq!(got.to, "2026-11-29T00:00:00Z");
    assert_eq!(fake.seen().len(), 1);
    // 時刻の帯の付いた時刻も読み、データソースには UTC で聞く（`+` は URL では `%2B`）。
    let got = ok(
        &app,
        &frame("2026-11-22T09:00:00%2B09:00", "2026-11-23T09:00:00%2B09:00"),
    )
    .await;
    assert_eq!((got.from.as_str(), got.to.as_str()), DAY);
    // 期間 1 時間の問いも受ける（画面の期間の選びの「1 時間」。下の限りは無い）。
    let got = ok(&app, &frame("2026-11-22T01:30:00Z", "2026-11-22T02:30:00Z")).await;
    assert_eq!(got.from, "2026-11-22T01:30:00Z");
    assert_eq!(got.to, "2026-11-22T02:30:00Z");
    let seen = fake.seen();
    assert_eq!(seen.len(), 3, "{seen:#?}");
    assert_eq!(seen[2].query()["from"], "2026-11-22T01:30:00Z");
    assert_eq!(seen[2].query()["to"], "2026-11-22T02:30:00Z");
}

#[tokio::test]
async fn 前の行の中継の道_api_rows_は無い_404_で_データソースに聞かない() {
    let fake = echo(Duration::ZERO).await;
    let app = app(&fake, Config::default());
    for path in [
        format!("/api/rows?from={}&to={}", DAY.0, DAY.1),
        "/api/rows".to_owned(),
    ] {
        let (status, _, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {body}");
    }
    assert_eq!(fake.seen().len(), 0, "{:#?}", fake.seen());
}

#[tokio::test]
async fn 答えは_json_で_csp_は付かず_nosniff_と_no_store_が付く_書く要求と外の_host_は断る() {
    let fake = echo(Duration::ZERO).await;
    let app = app(&fake, Config::default());
    let day = frame(DAY.0, DAY.1);
    let (status, headers, body) = send(&app, get(&day)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        MINIMAL
            .replace("2026-12-01T00:00:00.000Z", DAY.0)
            .replace("2026-12-08T00:00:00.000Z", DAY.1)
    );
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
    assert_eq!(
        headers.get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
        "nosniff"
    );
    assert_eq!(headers.get(header::REFERRER_POLICY).unwrap(), "no-referrer");
    assert_eq!(headers.get(header::CONTENT_SECURITY_POLICY), None);
    // gzip は掛けない（`Accept-Encoding` の無い問い）。
    assert_eq!(headers.get(header::CONTENT_ENCODING), None);
    assert_eq!(fake.seen().len(), 1);

    // 書く要求は 405、外の Host は 403。どちらも、データソースに聞く前に断る。
    let (status, headers, body) = send(&app, with_host("POST", &day, "127.0.0.1:8804")).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "{body}");
    refused(&headers, &body, "MethodNotAllowed");
    let (status, headers, body) = send(&app, with_host("GET", &day, "evil.example")).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    refused(&headers, &body, "Forbidden");
    assert_eq!(fake.seen().len(), 1);
}

#[tokio::test]
async fn api_frame_だけは長い時間切れ_ほかの道は今の時間切れのまま() {
    assert_eq!(hexascope::REQUEST_TIMEOUT, Duration::from_secs(5));
    assert_eq!(hexascope::ROWS_TIMEOUT, Duration::from_secs(20));
    let config = Config::default();
    assert_eq!(config.timeout, hexascope::REQUEST_TIMEOUT);
    assert_eq!(config.rows_timeout, hexascope::ROWS_TIMEOUT);
    // データソースを読む全体の期限は、自分の時間切れより短い。
    assert!(hexascope::SOURCE_BUDGET < hexascope::ROWS_TIMEOUT);

    // 短くした値で見る: ほかの道は 200 ms、/api/frame は 5 秒。データソースは、どの問いにも 600 ms かかる。
    let fake = echo(Duration::from_millis(600)).await;
    let app = self::app(
        &fake,
        Config {
            timeout: Duration::from_millis(200),
            rows_timeout: Duration::from_secs(5),
            ..Config::default()
        },
    );
    let day = frame(DAY.0, DAY.1);
    // /api/frame は、ほかの道の時間切れ（200 ms）を超えても切れない。
    let started = Instant::now();
    let got = ok(&app, &day).await;
    assert!(started.elapsed() >= Duration::from_millis(600));
    assert_eq!(got.rows(), 2);
    // ほかの道（/healthz・無い道。前の /api/rows も無い道）は、200 ms で切れる。
    for path in ["/healthz", "/no/such", "/api/frame/x", "/api/rows"] {
        let request = Request::get(path)
            .header(header::HOST, "127.0.0.1:8804")
            .body(Stalled::body(Duration::from_secs(3)))
            .unwrap();
        let started = Instant::now();
        let (status, headers, body) = send(&app, request).await;
        let took = started.elapsed();
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}: {body}");
        let (_, code) = refused(&headers, &body, "Unavailable");
        assert_eq!(code, "errors.tooSlow.ms", "{path}");
        assert!(took < Duration::from_millis(1500), "{path}: {took:?}");
    }

    // /api/frame も、自分の時間切れ（ここでは 300 ms）を過ぎれば 503。
    let app = self::app(
        &fake,
        Config {
            rows_timeout: Duration::from_millis(300),
            ..Config::default()
        },
    );
    let started = Instant::now();
    let (status, headers, body) = send(&app, get(&day)).await;
    let took = started.elapsed();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let (message, code) = refused(&headers, &body, "Unavailable");
    assert_eq!(code, "errors.tooSlow.ms");
    assert_eq!(
        message,
        "時間がかかりすぎた（300 ms）。少し待ってから送り直す"
    );
    assert!(
        took >= Duration::from_millis(300) && took < Duration::from_millis(550),
        "{took:?}"
    );
}
