//! memory の測り: 上限ちょうど（100 頁 × 1,000 行）を返す偽の castlist に向けて、本物の binary の `/api/rows`（と `/api/frame`）を
//! 1 度呼び、その process の memory の山（peak RSS）を出す。
//!
//! 遅いので、ふだんの `cargo test` と CI では流さない（`#[ignore]`）。流し方（出す binary と同じ release の作りで測る）。
//! 2 つは別々に流す（`/api/rows` の測りは、この試験の process が待った子のどれもの山を読むので、同じ process で
//! `/api/frame` の子も待つと、その山が混じる）:
//!
//! ```sh
//! cargo test --locked --release -p hexascope --test rows_memory -- --ignored --nocapture --exact 上限ちょうどの行を_1_度読んだ時の_memory_の山
//! cargo test --locked --release -p hexascope --test rows_memory -- --ignored --nocapture --exact 上限ちょうどの行を_frame_で_1_度返した時の_memory_の山
//! ```
//!
//! 偽の castlist は、この試験の process の中に立てる（測る binary とは別の process なので、偽の castlist の memory は数に入らない）。
//! 行は、本物に近い大きさ（1 行およそ 950 byte の JSON。段（`buckets`）を 3 つと、額の内訳の 5 つを持つ）。
// 試験の道具は同期で書く（塞ぐ所は、塞いでよい糸に出す）。
#![allow(clippy::disallowed_methods)]
mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use common::{Fake, json};
use hexascope_core::frame::Frame;
use serde_json::{Value, json};

const PAGES: usize = 100;
const PER_PAGE: usize = 1000;
/// 席（アクター）の数。役割は 5 つ、課題は 12 個。
const SEATS: usize = 40;

/// 31 日の窓（2026-10-29T00:00:00Z から）の内の、`n` 番目の行の時刻（26 秒おき。ミリ秒つき）。
fn at(n: usize) -> String {
    let t = time::macros::datetime!(2026-10-29 00:00:00 UTC)
        + time::Duration::seconds(i64::try_from(n).unwrap() * 26)
        + time::Duration::milliseconds(i64::try_from(n % 1000).unwrap());
    t.format(&time::format_description::well_known::Rfc3339)
        .unwrap()
}

fn seat(n: usize) -> String {
    format!("019a0000-0000-7000-8000-{:012x}", n % SEATS)
}

/// 本物に近い 1 行（Usage）。
fn row(n: usize) -> Value {
    let t = at(n);
    let model = ["claude-opus-5-5", "claude-sonnet-5", "claude-haiku-5"][n % 3];
    let mut row = json!({
        // 送り手の id（roster の物に近い長さ）。
        "id": format!("usage:{}:{}:{t}:{n:08}:0123456789abcdef0123456789abcdef", seat(n), ["main", "Explore"][n % 2]),
        "actorId": seat(n),
        "model": model,
        "speed": "standard", "serviceTier": "standard",
        "fromAt": t, "toAt": t, "turns": 12 + n % 7,
        "inputTokens": 1234 + n, "outputTokens": 45678 + n, "cacheReadTokens": 9_876_543 + n,
        "cacheWrite5mTokens": 123_456 + n, "cacheWrite1hTokens": 654_321 + n,
        "webSearchRequests": 2, "webFetchRequests": 5, "costMicroUsd": 12_345_678 + n, "maxContext": 187_654 + n,
        // 額の内訳（castlist 2.3.0 から。和は costMicroUsd。無い行は答えに入らない）。
        "inputCostMicroUsd": 1_000, "outputCostMicroUsd": 2_000_000, "cacheReadCostMicroUsd": 3_000_000,
        "cacheWrite5mCostMicroUsd": 1_344_678 + n, "cacheWrite1hCostMicroUsd": 6_000_000,
        "buckets": [
            {"bucket": 1, "turns": 4, "costMicroUsd": 2_345_678},
            {"bucket": 4, "turns": 5, "costMicroUsd": 4_000_000},
            {"bucket": 7, "turns": 3 + n % 7, "costMicroUsd": 6_000_000 + n},
        ],
        "sentAt": t, "receivedAt": t, "clockSkew": false,
    });
    if n % 2 == 1 {
        row["agent"] = json!("Explore");
    }
    row
}

fn actor(n: usize) -> Value {
    let role = [
        "software-engineer",
        "staff-engineer",
        "tpm",
        "devops-engineer",
        "auditor",
    ][n % 5];
    json!({
        "id": seat(n), "name": format!("se.{n}"),
        "labels": {
            "tpm.role": role,
            "tpm.subject": format!("t-{:04}", n % 12), "tpm.key": format!("t-{:04}.{n}", n % 12),
            "tpm.launch": format!("0f8f5700-639d-411f-b170-{n:012x}"), "project": "hexascope",
        },
    })
}

/// `n` 頁目（0 から数える）の答え。最後の頁には、次の頁の印が無い（上限ちょうどで読み終える）。
fn page(n: usize) -> String {
    let rows: Vec<Value> = (0..PER_PAGE).map(|i| row(n * PER_PAGE + i)).collect();
    let actors: Vec<Value> = (0..SEATS).map(actor).collect();
    let mut page = json!({"asOf": "2026-11-29T00:00:00Z", "usage": rows, "actors": actors});
    if n + 1 < PAGES {
        page["nextToken"] = json!(format!("p{}", n + 1));
    }
    page.to_string()
}

/// その process の、今の RSS（KiB）。
fn rss_now(pid: u32) -> u64 {
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .expect("ps の rss")
}

/// 終わるのを待った子の process の、memory の山（byte）。
fn peak_of_children() -> u64 {
    // SAFETY: `usage` は、この関数が持つ、0 で埋めた rusage。getrusage は、そこに書くだけ。
    let usage = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        assert_eq!(libc::getrusage(libc::RUSAGE_CHILDREN, &raw mut usage), 0);
        usage
    };
    let max = u64::try_from(usage.ru_maxrss).unwrap();
    // macOS は byte、Linux は KiB で返す。
    if cfg!(target_os = "macos") {
        max
    } else {
        max * 1024
    }
}

fn mib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "memory の測り。遅いので、手で流す（file の頭の命令）"]
async fn 上限ちょうどの行を_1_度読んだ時の_memory_の山() {
    let sent = Arc::new(AtomicUsize::new(0));
    let counted = sent.clone();
    let routes = Router::new().route(
        "/api/usage",
        get(
            move |axum::extract::RawQuery(query): axum::extract::RawQuery| {
                let n = query
                    .as_deref()
                    .and_then(|q| q.split('&').find_map(|p| p.strip_prefix("nextToken=p")))
                    .map_or(0, |n| n.parse::<usize>().unwrap());
                let body = page(n);
                counted.fetch_add(body.len(), Ordering::SeqCst);
                async move { json(StatusCode::OK, &body) }
            },
        ),
    );
    let fake = Fake::start(routes).await;
    let castlist = fake.url();
    let row_bytes = row(12_345).to_string().len();
    assert!(
        (910..=990).contains(&row_bytes),
        "1 行はおよそ 950 byte: {row_bytes}"
    );

    let (pid, before, took, body) = tokio::task::spawn_blocking(move || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_hexascope-server"));
        for (name, _) in std::env::vars() {
            if name.starts_with("HEXASCOPE_") {
                command.env_remove(name);
            }
        }
        let mut child = command
            .env("HEXASCOPE_LISTEN", "127.0.0.1:0")
            .env("HEXASCOPE_CASTLIST_URL", castlist)
            .stdout(Stdio::piped())
            .spawn()
            .expect("hexascope-server を起こす");
        let mut lines = BufReader::new(child.stdout.take().expect("stdout")).lines();
        let line = lines.next().expect("起きた時の行").expect("stdout を読む");
        let port: u16 = line
            .split_whitespace()
            .find_map(|word| word.strip_prefix("listen=127.0.0.1:"))
            .and_then(|port| port.parse().ok())
            .unwrap_or_else(|| panic!("待ち受けの行に port が無い: {line}"));
        // 残りの行は読み捨てる（pipe を詰まらせない）。
        std::thread::spawn(move || for _ in lines.map_while(Result::ok) {});
        let before = rss_now(child.id());

        let started = Instant::now();
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("つなぐ");
        stream
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        stream
            .write_all(
                b"GET /api/rows?from=2026-10-29T00:00:00Z&to=2026-11-29T00:00:00Z HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).expect("答えを読む");
        let took = started.elapsed();
        let split = answer
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("頭と本文の境");
        let head = String::from_utf8_lossy(&answer[..split]).into_owned();
        assert!(head.starts_with("HTTP/1.1 200"), "{head}");
        let body = answer.split_off(split + 4);

        // 止めて、終わるのを待つ（待った後で、memory の山が読める）。
        let pid = child.id();
        let status = Command::new("kill")
            .arg(pid.to_string())
            .status()
            .expect("kill");
        assert!(status.success());
        assert!(child.wait().expect("wait").success());
        (pid, before, took, body)
    })
    .await
    .unwrap();
    let peak = peak_of_children();

    let answer: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        answer["rows"]["t"].as_array().unwrap().len(),
        PAGES * PER_PAGE
    );
    assert_eq!(answer["castlistCalls"], PAGES);
    assert_eq!(answer["truncated"], false);
    assert_eq!(answer["roles"].as_array().unwrap().len(), 5);
    assert_eq!(answer["keys"].as_array().unwrap().len(), 12);

    println!("hexascope-server (pid {pid})");
    println!(
        "  行: {} 行（{PAGES} 頁 × {PER_PAGE} 行。1 行 {row_bytes} byte ほど）",
        PAGES * PER_PAGE
    );
    println!(
        "  castlist が返した本文の計: {:.1} MiB",
        mib(sent.load(Ordering::SeqCst) as u64)
    );
    println!(
        "  /api/rows の答え: {:.1} MiB（{} byte）",
        mib(body.len() as u64),
        body.len()
    );
    println!("  かかった時間: {took:.2?}");
    println!("  起きた直後の RSS: {:.1} MiB", mib(before * 1024));
    println!("  memory の山（peak RSS）: {:.1} MiB", mib(peak));
    assert!(
        mib(peak) < 200.0,
        "memory の山が 200 MiB を越えた: {:.1} MiB",
        mib(peak)
    );
}

/// 解説の JSON の URL（`/api/frame` の `hints.explain` に書く。本物の設定と同じ字）。
const DOCS: &str = "https://uraitakahito.github.io/roster/agents.json";

/// 上限ちょうどの頁を返す偽の castlist（返した本文の計を数える）。
async fn castlist_at_limit() -> (Fake, Arc<AtomicUsize>) {
    let sent = Arc::new(AtomicUsize::new(0));
    let counted = sent.clone();
    let routes = Router::new().route(
        "/api/usage",
        get(
            move |axum::extract::RawQuery(query): axum::extract::RawQuery| {
                let n = query
                    .as_deref()
                    .and_then(|q| q.split('&').find_map(|p| p.strip_prefix("nextToken=p")))
                    .map_or(0, |n| n.parse::<usize>().unwrap());
                let body = page(n);
                counted.fetch_add(body.len(), Ordering::SeqCst);
                async move { json(StatusCode::OK, &body) }
            },
        ),
    );
    (Fake::start(routes).await, sent)
}

/// 本物の binary を起こし、`path` を 1 度呼んで止める。返すのは、pid・起きた直後の RSS（KiB）・かかった時間・本文・
/// その子の memory の山（byte。`wait4` で、その子だけの物を読む）。
// 子は std の wait でなく wait4 で待つ（その子だけの memory の山を読むため）。
#[allow(clippy::zombie_processes)]
fn serve_once(
    castlist: &str,
    agent_docs: Option<&str>,
    path: &str,
) -> (u32, u64, Duration, Vec<u8>, u64) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hexascope-server"));
    for (name, _) in std::env::vars() {
        if name.starts_with("HEXASCOPE_") {
            command.env_remove(name);
        }
    }
    command
        .env("HEXASCOPE_LISTEN", "127.0.0.1:0")
        .env("HEXASCOPE_CASTLIST_URL", castlist);
    if let Some(docs) = agent_docs {
        command.env("HEXASCOPE_AGENT_DOCS_URL", docs);
    }
    let mut child = command
        .stdout(Stdio::piped())
        .spawn()
        .expect("hexascope-server を起こす");
    let mut lines = BufReader::new(child.stdout.take().expect("stdout")).lines();
    let line = lines.next().expect("起きた時の行").expect("stdout を読む");
    let port: u16 = line
        .split_whitespace()
        .find_map(|word| word.strip_prefix("listen=127.0.0.1:"))
        .and_then(|port| port.parse().ok())
        .unwrap_or_else(|| panic!("待ち受けの行に port が無い: {line}"));
    // 残りの行は読み捨てる（pipe を詰まらせない）。
    std::thread::spawn(move || for _ in lines.map_while(Result::ok) {});
    let pid = child.id();
    let before = rss_now(pid);

    let started = Instant::now();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("つなぐ");
    stream
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).expect("答えを読む");
    let took = started.elapsed();
    let split = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("頭と本文の境");
    let head = String::from_utf8_lossy(&answer[..split]).into_owned();
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let body = answer.split_off(split + 4);

    // 止めて、その子だけを待ち、その子の memory の山を読む（ほかの試験の子の山を混ぜない）。
    let status = Command::new("kill")
        .arg(pid.to_string())
        .status()
        .expect("kill");
    assert!(status.success());
    // SAFETY: `usage` と `code` は、この関数が持つ値。wait4 は、`pid`（この関数が起こした子。std の wait はまだ呼んでいない）を
    // 待って、そこに書くだけ。
    let (code, usage) = unsafe {
        let mut code: libc::c_int = 0;
        let mut usage: libc::rusage = std::mem::zeroed();
        let waited = libc::wait4(
            i32::try_from(pid).unwrap(),
            &raw mut code,
            0,
            &raw mut usage,
        );
        assert_eq!(waited, i32::try_from(pid).unwrap());
        (code, usage)
    };
    assert!(
        libc::WIFEXITED(code) && libc::WEXITSTATUS(code) == 0,
        "止める合図で 0 で終わる: {code}"
    );
    let max = u64::try_from(usage.ru_maxrss).unwrap();
    // macOS は byte、Linux は KiB で返す。
    let peak = if cfg!(target_os = "macos") {
        max
    } else {
        max * 1024
    };
    (pid, before, took, body, peak)
}

fn gzip_len(body: &[u8]) -> usize {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(body).unwrap();
    encoder.finish().unwrap().len()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "memory の測り。遅いので、手で流す（file の頭の命令）"]
async fn 上限ちょうどの行を_frame_で_1_度返した時の_memory_の山() {
    let (fake, sent) = castlist_at_limit().await;
    let castlist = fake.url();
    let row_bytes = row(12_345).to_string().len();

    let (pid, before, took, body, peak) = tokio::task::spawn_blocking(move || {
        serve_once(
            &castlist,
            Some(DOCS),
            "/api/frame?from=2026-10-29T00:00:00Z&to=2026-11-29T00:00:00Z",
        )
    })
    .await
    .unwrap();

    let frame = Frame::parse(std::str::from_utf8(&body).unwrap()).unwrap();
    assert_eq!(frame.rows(), PAGES * PER_PAGE);
    assert_eq!(frame.fields.len(), 19);
    assert!(!frame.truncated);
    assert!(frame.hints.explain.is_some());

    println!("hexascope-server (pid {pid})");
    println!(
        "  行: {} 行（{PAGES} 頁 × {PER_PAGE} 行。1 行 {row_bytes} byte ほど）",
        PAGES * PER_PAGE
    );
    println!(
        "  castlist が返した本文の計: {:.1} MiB",
        mib(sent.load(Ordering::SeqCst) as u64)
    );
    println!(
        "  /api/frame の答え: {:.1} MiB（{} byte。gzip の水準 6 で縮めると {} byte）",
        mib(body.len() as u64),
        body.len(),
        gzip_len(&body)
    );
    println!("  かかった時間: {took:.2?}");
    println!("  起きた直後の RSS: {:.1} MiB", mib(before * 1024));
    println!("  memory の山（peak RSS）: {:.1} MiB", mib(peak));
    // 答えの列と frame を同時に持つ間が山。8804 の container の memory は 200 MiB なので、余りを残して 150 MiB で止める
    // （2026-12-05 に測った山は 94.8 MiB。review-21）。
    assert!(
        mib(peak) < 150.0,
        "memory の山が 150 MiB を越えた: {:.1} MiB",
        mib(peak)
    );
}
