//! memory の測り: 上限ちょうど（100 頁 × 1,000 行）を返す偽の castlist に向けて、本物の binary の `/api/frame` を
//! 1 度呼び、その process の memory の山（peak RSS）を出す。もう 1 つは、その castlist の翻訳を 1 度呼び、それが返るまで、
//! 上限ちょうど（4 MiB に近い）の frame を返す外のデータソースの中継を 1 度に 1 つずつ呼び続けた時の山を出す（中継は 20 ms ほどで終わるので、
//! 1 度だけでは castlist の山と重ならない。review-34）。
//! 外のデータソースへ投げた度数も、`--nocapture` の出力に出す。
//! 残りの 2 つは、頁（`next`）で返す外のデータソースを hexascope が上限まで辿った時の山（行の上限に届く小さな行・継いだ大きさの
//! 上限に届く大きな行・castlist の使用量と同じ 22 列の行の 3 つの形）と、castlist の翻訳が返るまで、その頁を辿る中継を呼び続けた時の山。
//!
//! 遅いので、ふだんの `cargo test` と CI では流さない（`#[ignore]`）。流し方（出す binary と同じ release の作りで測る）:
//!
//! ```sh
//! cargo test --locked --release -p hexascope --test rows_memory -- --ignored --nocapture --exact 上限ちょうどの行を_frame_で_1_度返した時の_memory_の山
//! cargo test --locked --release -p hexascope --test rows_memory -- --ignored --nocapture --exact 上限ちょうどの_castlist_と外のデータソースを同時に読んだ時の_memory_の山
//! cargo test --locked --release -p hexascope --test rows_memory -- --ignored --nocapture --exact 頁で返す外のデータソースを上限まで辿った時の_memory_の山
//! cargo test --locked --release -p hexascope --test rows_memory -- --ignored --nocapture --exact 上限ちょうどの_castlist_と_頁を辿る外のデータソースを同時に読んだ時の_memory_の山
//! ```
//!
//! 偽の castlist と偽の外のデータソースは、この試験の process の中に立てる（測る binary とは別の process なので、偽のデータソースの memory は数に入らない）。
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
/// セッションの数。役割は 5 つ、課題は 12 個。
const SESSIONS: usize = 40;

/// 31 日の窓（2026-10-29T00:00:00Z から）の内の、`n` 番目の行の時刻（26 秒おき。ミリ秒つき）。
fn at(n: usize) -> String {
    let t = time::macros::datetime!(2026-10-29 00:00:00 UTC)
        + time::Duration::seconds(i64::try_from(n).unwrap() * 26)
        + time::Duration::milliseconds(i64::try_from(n % 1000).unwrap());
    t.format(&time::format_description::well_known::Rfc3339)
        .unwrap()
}

fn session_id(n: usize) -> String {
    format!("019a0000-0000-7000-8000-{:012x}", n % SESSIONS)
}

/// 本物に近い 1 行（Usage）。
fn row(n: usize) -> Value {
    let t = at(n);
    let model = ["claude-opus-5-5", "claude-sonnet-5", "claude-haiku-5"][n % 3];
    let mut row = json!({
        // 送り手の id（roster の物に近い長さ）。
        "id": format!("usage:{}:{}:{t}:{n:08}:0123456789abcdef0123456789abcdef", session_id(n), ["main", "Explore"][n % 2]),
        "sessionId": session_id(n),
        "model": model,
        "speed": "standard", "serviceTier": "standard",
        "fromAt": t, "toAt": t, "apiRequestCount": 12 + n % 7,
        "inputTokens": 1234 + n, "outputTokens": 45678 + n, "cacheReadTokens": 9_876_543 + n,
        "cacheWrite5mTokens": 123_456 + n, "cacheWrite1hTokens": 654_321 + n,
        "webSearchRequests": 2, "webFetchRequests": 5, "costMicroUsd": 12_345_678 + n, "peakTotalInputTokens": 187_654 + n,
        // 額の内訳（castlist 2.3.0 から。和は costMicroUsd。無い行は答えに入らない）。
        "inputCostMicroUsd": 1_000, "outputCostMicroUsd": 2_000_000, "cacheReadCostMicroUsd": 3_000_000,
        "cacheWrite5mCostMicroUsd": 1_344_678 + n, "cacheWrite1hCostMicroUsd": 6_000_000,
        "buckets": [
            {"bucket": 1, "apiRequestCount": 4, "costMicroUsd": 2_345_678},
            {"bucket": 4, "apiRequestCount": 5, "costMicroUsd": 4_000_000},
            {"bucket": 7, "apiRequestCount": 3 + n % 7, "costMicroUsd": 6_000_000 + n},
        ],
        "sentAt": t, "receivedAt": t, "clockSkew": false,
    });
    if n % 2 == 1 {
        row["agent"] = json!("Explore");
    }
    row
}

fn session(n: usize) -> Value {
    let role = [
        "software-engineer",
        "staff-engineer",
        "tpm",
        "devops-engineer",
        "auditor",
    ][n % 5];
    json!({
        "id": session_id(n), "name": format!("se.{n}"),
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
    let sessions: Vec<Value> = (0..SESSIONS).map(session).collect();
    let mut page = json!({"asOf": "2026-11-29T00:00:00Z", "usage": rows, "sessions": sessions});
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

fn mib(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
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

/// 起こした本物の binary（pid・待ち受けた port・起きた直後の RSS（KiB））。
struct Served {
    pid: u32,
    port: u16,
    before: u64,
}

/// 本物の binary を起こす（`sources` は設定 `HEXASCOPE_SOURCES`）。止めるのは [`stop`]。
// 子は std の wait でなく wait4 で待つ（その子だけの memory の山を読むため）。
#[allow(clippy::zombie_processes)]
fn start(castlist: &str, agent_docs: Option<&str>, sources: Option<&str>) -> Served {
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
    if let Some(sources) = sources {
        command.env("HEXASCOPE_SOURCES", sources);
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
    Served {
        pid,
        port,
        before: rss_now(pid),
    }
}

/// `path` を 1 度呼び、かかった時間と本文を返す（200 でなければ落ちる）。
fn fetch(port: u16, path: &str) -> (Duration, Vec<u8>) {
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
    assert!(head.starts_with("HTTP/1.1 200"), "{path}: {head}");
    let body = answer.split_off(split + 4);
    (took, body)
}

/// 止めて、その子だけを待ち、その子の memory の山（byte）を読む（ほかの試験の子の山を混ぜない）。
fn stop(pid: u32) -> u64 {
    let status = Command::new("kill")
        .arg(pid.to_string())
        .status()
        .expect("kill");
    assert!(status.success());
    // SAFETY: `usage` と `code` は、この関数が持つ値。wait4 は、`pid`（[`start`] が起こした子。std の wait はまだ呼んでいない）を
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
    if cfg!(target_os = "macos") {
        max
    } else {
        max * 1024
    }
}

/// 本物の binary を起こし、`path` を 1 度呼んで止める。返すのは、pid・起きた直後の RSS（KiB）・かかった時間・本文・
/// その子の memory の山（byte）。
fn serve_once(
    castlist: &str,
    agent_docs: Option<&str>,
    path: &str,
) -> (u32, u64, Duration, Vec<u8>, u64) {
    let served = start(castlist, agent_docs, None);
    let (took, body) = fetch(served.port, path);
    let peak = stop(served.pid);
    (served.pid, served.before, took, body, peak)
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
    assert_eq!(frame.fields.len(), 22);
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
    // （2026-12-12 に 3 度測った山は 108.0〜110.4 MiB。2026-12-05 は 94.8 MiB。review-21）。
    assert!(
        mib(peak) < 150.0,
        "memory の山が 150 MiB を越えた: {:.1} MiB",
        mib(peak)
    );
}

/// 外のデータソースの答えの上限（`hexascope::SOURCE_MAX_BYTES`）。
const SOURCE_LIMIT: usize = 4 * 1024 * 1024;

/// 外のデータソースの名。
const SOURCE: &str = "big-frames";

/// castlist と同じ期間（31 日）。外のデータソースの frame の `from`・`to` も、この字。
const WINDOW: (&str, &str) = ("2026-10-29T00:00:00Z", "2026-11-29T00:00:00Z");

/// `n` 行の frame（時刻・セッション・model・agent type・額・トークン。数の多い列ばかりの、小さな行）。
fn big_frame(n: usize) -> String {
    frame_of(n, 0, None)
}

/// `n` 行の frame。`pad` はセッションの名に足す字の数（行を大きくする）、`next` は次の頁の印。
fn frame_of(n: usize, pad: usize, next: Option<&str>) -> String {
    let pad = "x".repeat(pad);
    let values = json!([
        (0..n).map(at).collect::<Vec<_>>(),
        (0..n)
            .map(|i| format!("se.{}{pad}", i % SESSIONS))
            .collect::<Vec<_>>(),
        (0..n)
            .map(|i| ["claude-opus-5-5", "claude-sonnet-5", "claude-haiku-5"][i % 3])
            .collect::<Vec<_>>(),
        (0..n)
            .map(|i| ["main", "Explore", "Plan"][i % 3])
            .collect::<Vec<_>>(),
        (0..n)
            .map(|i| 0.000_001 * (12_345 + i) as f64)
            .collect::<Vec<_>>(),
        (0..n).map(|i| 45_678 + i).collect::<Vec<_>>(),
    ]);
    json!({
        "protocol": "hexascope/1",
        "source": {"name": SOURCE, "title": {"ja": "大きなデータソース", "en": "Big data source"}},
        "from": WINDOW.0,
        "to": WINDOW.1,
        "fields": [
            {"name": "time", "type": "datetime", "role": "time"},
            {"name": "session", "type": "string", "role": "dimension", "key": true},
            {"name": "model", "type": "string", "role": "dimension"},
            {"name": "agent", "type": "string", "role": "dimension"},
            {"name": "cost", "type": "number", "role": "measure", "currency": "USD"},
            {"name": "tokens", "type": "integer", "role": "measure"},
        ],
        "values": values,
        "next": next,
    })
    .to_string()
}

/// 上限（[`SOURCE_LIMIT`]）を越えない、いちばん多い行（1,000 行きざみ）の frame。
fn frame_at_limit() -> (usize, String) {
    let sample = big_frame(1000).len() - big_frame(0).len();
    let mut n = (SOURCE_LIMIT - big_frame(0).len()) / sample * 1000;
    let mut body = big_frame(n);
    while body.len() > SOURCE_LIMIT {
        n -= 1000;
        body = big_frame(n);
    }
    (n, body)
}

/// castlist の翻訳（答えの列と frame を同時に持つ終わりの方が山）と、外のデータソースの中継の山を重ねて測る。中継は 20 ms ほどで終わるので、
/// castlist への問いが返るまで、外のデータソースへの問いを投げ続ける（外のデータソースの並びは外のデータソースみなで 1 つなので、1 度に 1 つずつ。前の答えを
/// 読み終えてから次を投げる）。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "memory の測り。遅いので、手で流す（file の頭の命令）"]
async fn 上限ちょうどの_castlist_と外のデータソースを同時に読んだ時の_memory_の山() {
    assert_eq!(hexascope::SOURCE_MAX_BYTES, SOURCE_LIMIT);
    let (castlist, _) = castlist_at_limit().await;
    let (rows, big) = frame_at_limit();
    let big = Arc::new(big);
    let answer = big.clone();
    let source = Fake::start(Router::new().route(
        "/frames/big",
        get(move || {
            let body = answer.clone();
            async move { json(StatusCode::OK, &body) }
        }),
    ))
    .await;
    let castlist = castlist.url();
    let sources = format!("{SOURCE}={}/frames/big", source.url());

    let expected = big;
    let (pid, before, (castlist_took, castlist_body), relays, slowest, source_body, peak) =
        tokio::task::spawn_blocking(move || {
            let served = start(&castlist, Some(DOCS), Some(&sources));
            let port = served.port;
            // castlist の翻訳は別の糸で 1 度呼ぶ（castlist の翻訳と外のデータソースの中継は、並びが別なので、同時に読む）。
            let castlist = std::thread::spawn(move || {
                fetch(
                    port,
                    &format!("/api/frame?from={}&to={}", WINDOW.0, WINDOW.1),
                )
            });
            // その糸が終わるまで、外のデータソースを 1 度に 1 つずつ呼び続ける（少なくとも 1 度。糸が落ちても、終われば止まる）。
            let mut relays = 0_usize;
            let mut slowest = Duration::ZERO;
            let source_body = loop {
                let (took, body) = fetch(
                    port,
                    &format!(
                        "/api/frame?source={SOURCE}&from={}&to={}",
                        WINDOW.0, WINDOW.1
                    ),
                );
                relays += 1;
                slowest = slowest.max(took);
                // 外のデータソースの本文は、どの度も、データソースが返した字のまま。
                assert_eq!(body, expected.as_bytes(), "{relays} 度目の中継");
                if castlist.is_finished() {
                    break body;
                }
            };
            let castlist = castlist.join().unwrap();
            let peak = stop(served.pid);
            (
                served.pid,
                served.before,
                castlist,
                relays,
                slowest,
                source_body,
                peak,
            )
        })
        .await
        .unwrap();

    let frame = Frame::parse(std::str::from_utf8(&castlist_body).unwrap()).unwrap();
    assert_eq!(frame.rows(), PAGES * PER_PAGE);
    assert!(!frame.truncated);
    assert_eq!(
        Frame::parse(std::str::from_utf8(&source_body).unwrap())
            .unwrap()
            .rows(),
        rows
    );

    println!("hexascope-server (pid {pid})");
    println!(
        "  castlist の翻訳: {} 行・{:.1} MiB・{castlist_took:.2?}",
        PAGES * PER_PAGE,
        mib(castlist_body.len() as u64)
    );
    println!(
        "  外のデータソースの中継: {rows} 行・{:.2} MiB（{} byte。上限 {SOURCE_LIMIT} byte）・{relays} 度（castlist の翻訳が返るまで。いちばん長い 1 度は {slowest:.2?}）",
        mib(source_body.len() as u64),
        source_body.len()
    );
    println!("  起きた直後の RSS: {:.1} MiB", mib(before * 1024));
    println!("  memory の山（peak RSS）: {:.1} MiB", mib(peak));
    // 8804 の container の memory は 200 MiB なので、余りを残して 150 MiB で止める（1 つ目の試験と同じ線。review-33。castlist が返るまで外のデータソースを読み続けて測った山は、2026-12-12 の 3 度で 130.1〜132.6 MiB。2026-12-05 は 124.1〜136.1 MiB）。
    assert!(
        mib(peak) < 150.0,
        "memory の山が 150 MiB を越えた: {:.1} MiB",
        mib(peak)
    );
}

/// 頁の印の置き字（偽のデータソースが、頁ごとに次の印へ書き替える）。
const NEXT: &str = "@next@";

/// castlist の 1 頁の大きさ（3.5 MiB。castlist の `GetUsageFrame` が頁を切る所）。
const CASTLIST_PAGE: usize = 3_670_016;

/// castlist の使用量の frame と同じ 22 列の、`n` 行の frame（列の名と型は castlist の `usage_fields`。値は本物に近い長さ）。
fn usage_frame_of(n: usize, next: Option<&str>) -> String {
    let strings = |f: &dyn Fn(usize) -> String| json!((0..n).map(f).collect::<Vec<_>>());
    let numbers = |f: &dyn Fn(usize) -> f64| json!((0..n).map(f).collect::<Vec<_>>());
    let counts = |f: &dyn Fn(usize) -> usize| json!((0..n).map(f).collect::<Vec<_>>());
    let roles = [
        "software-engineer",
        "staff-engineer",
        "tpm",
        "devops-engineer",
        "auditor",
    ];
    let short = ["swe", "staff", "tpm", "devops", "audit"];
    let columns: Vec<(&str, &str, &str, Value)> = vec![
        ("time", "datetime", "time", strings(&at)),
        (
            "model",
            "string",
            "dimension",
            strings(&|i| {
                ["claude-opus-5-5", "claude-sonnet-5", "claude-haiku-5"][i % 3].to_owned()
            }),
        ),
        (
            "role",
            "string",
            "dimension",
            strings(&|i| roles[i % 5].to_owned()),
        ),
        (
            "key",
            "string",
            "dimension",
            strings(&|i| format!("t-{:04}", i % 12)),
        ),
        (
            "compactWindow",
            "string",
            "dimension",
            strings(&|i| ["200000", "（無し）"][i % 2].to_owned()),
        ),
        (
            "session",
            "string",
            "dimension",
            strings(&|i| format!("t-{:04}-{}.{}", i % 12, short[i % 5], i % 3 + 1)),
        ),
        ("sessionId", "string", "dimension", strings(&session_id)),
        (
            "agent",
            "string",
            "dimension",
            strings(&|i| ["main", "Explore", "Plan"][i % 3].to_owned()),
        ),
        (
            "cost",
            "number",
            "measure",
            numbers(&|i| 0.000_001 * (12_345_678 + i) as f64),
        ),
        (
            "costPerResponse",
            "number",
            "measure",
            numbers(&|i| 0.000_001 * (1_028_806 + i) as f64),
        ),
        (
            "cacheReadCost",
            "number",
            "measure",
            numbers(&|i| 0.000_001 * (3_000_000 + i) as f64),
        ),
        (
            "cacheWriteCost",
            "number",
            "measure",
            numbers(&|i| 0.000_001 * (7_344_678 + i) as f64),
        ),
        (
            "outputCost",
            "number",
            "measure",
            numbers(&|i| 0.000_001 * (2_000_000 + i) as f64),
        ),
        (
            "inputCost",
            "number",
            "measure",
            numbers(&|i| 0.000_001 * (1_000 + i % 9_000) as f64),
        ),
        (
            "inputTokens",
            "integer",
            "measure",
            counts(&|i| 1_234 + i % 9_000),
        ),
        (
            "outputTokens",
            "integer",
            "measure",
            counts(&|i| 45_678 + i % 9_000),
        ),
        (
            "cacheReadTokens",
            "integer",
            "measure",
            counts(&|i| 9_876_543 + i),
        ),
        (
            "cacheWriteTokens",
            "integer",
            "measure",
            counts(&|i| 777_777 + i),
        ),
        (
            "apiRequestCount",
            "integer",
            "measure",
            counts(&|i| 12 + i % 7),
        ),
        (
            "peakTotalInputTokens",
            "integer",
            "measure",
            counts(&|i| 187_654 + i),
        ),
        (
            "totalInputTokens",
            "integer",
            "measure",
            counts(&|i| 10_655_554 + i),
        ),
        (
            "totalInputTokensPerRequest",
            "integer",
            "measure",
            counts(&|i| 887_962 + i),
        ),
    ];
    assert_eq!(columns.len(), 22);
    let fields: Vec<Value> = columns
        .iter()
        .map(|(name, kind, role, _)| json!({"name": name, "type": kind, "role": role}))
        .collect();
    let values: Vec<&Value> = columns.iter().map(|(_, _, _, values)| values).collect();
    json!({
        "protocol": "hexascope/1",
        "source": {"name": SOURCE, "title": {"ja": "大きなデータソース", "en": "Big data source"}},
        "from": WINDOW.0,
        "to": WINDOW.1,
        "fields": fields,
        "values": values,
        "next": next,
    })
    .to_string()
}

/// 頁で返す外のデータソースの行の形。
#[derive(Clone, Copy)]
enum Shape {
    /// 6 列の行。セッションの名に、この数の字を足す（外のデータソースの答えの上限 [`SOURCE_LIMIT`] までの頁）。
    Padded(usize),
    /// castlist の使用量の frame と同じ 22 列の行（castlist の 1 頁 [`CASTLIST_PAGE`] までの頁）。
    Usage,
}

impl Shape {
    fn frame(self, n: usize) -> String {
        match self {
            Self::Padded(pad) => frame_of(n, pad, Some(NEXT)),
            Self::Usage => usage_frame_of(n, Some(NEXT)),
        }
    }

    fn limit(self) -> usize {
        match self {
            Self::Padded(_) => SOURCE_LIMIT,
            Self::Usage => CASTLIST_PAGE,
        }
    }
}

/// 上限（[`Shape::limit`]）を越えない、いちばん多い行（100 行きざみ）の、次の頁の印を持つ頁（行の数と本文）。
fn page_at_limit(shape: Shape) -> (usize, String) {
    let limit = shape.limit();
    let sample = shape.frame(100).len() - shape.frame(0).len();
    let mut n = (limit - shape.frame(0).len()) / sample * 100;
    let mut body = shape.frame(n);
    // 印は、置き字より長くなる（`p` と頁の番号。8 桁まで）。
    while body.len() + 8 > limit {
        n -= 100;
        body = shape.frame(n);
    }
    (n, body)
}

/// どこまでも次の頁を返す偽の外のデータソース（どの頁も `page` の行。印は `p<頁の番号>`）。聞かれた頁の数を数える。
async fn endless(page: String) -> (Fake, Arc<AtomicUsize>) {
    let page = Arc::new(page);
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    let routes = Router::new().route(
        "/frames/paged",
        get(
            move |axum::extract::RawQuery(query): axum::extract::RawQuery| {
                let n = query
                    .as_deref()
                    .and_then(|q| q.split('&').find_map(|p| p.strip_prefix("next=p")))
                    .map_or(0, |n| n.parse::<usize>().unwrap());
                counted.fetch_add(1, Ordering::SeqCst);
                let body = page.replacen(NEXT, &format!("p{}", n + 1), 1);
                async move { json(StatusCode::OK, &body) }
            },
        ),
    );
    (Fake::start(routes).await, asked)
}

/// 頁を辿る中継の問い。
fn paged_path() -> String {
    format!(
        "/api/frame?source={SOURCE}&from={}&to={}",
        WINDOW.0, WINDOW.1
    )
}

/// 頁で返す外のデータソースの 3 つの形: 小さな行（行の上限 10 万に先に届く）・大きな行（継いだ大きさの上限に先に届く）・
/// castlist の使用量と同じ 22 列の行（castlist の 1 頁の大きさで返す）。返すのは、形の名・行の形・切れる訳。
/// castlist の使用量の行（1 行 266 byte ほど）は、行の上限 10 万より先に、継いだ大きさの上限に届く（6 頁・82,200 行・20.9 MiB。
/// 2026-12-12 に 3 度測った山は、頁を辿るだけで 36.0〜40.0 MiB、castlist の翻訳と同時で 136.3〜142.0 MiB）。
const SHAPES: [(&str, Shape, &str); 3] = [
    ("小さな行", Shape::Padded(0), "pages"),
    ("大きな行", Shape::Padded(2000), "size"),
    ("castlist の使用量の行", Shape::Usage, "size"),
];

/// 継いだ答えを確かめ、行の数を返す: hexascope が上限で切り、次の頁の印を付けている。
fn cut_rows(body: &[u8], per_page: usize, by: &str) -> usize {
    let frame = Frame::parse(std::str::from_utf8(body).unwrap()).unwrap();
    assert!(frame.truncated);
    assert_eq!(frame.truncated_by.as_deref(), Some(by));
    assert!(frame.next.is_some());
    assert_eq!(frame.rows() % per_page, 0, "切るのは頁の境");
    match by {
        "pages" => assert!(frame.rows() >= hexascope::SOURCE_MAX_ROWS),
        _ => assert!(
            body.len() + SOURCE_LIMIT > hexascope::SOURCE_MAX_JOINED - SOURCE_LIMIT,
            "継いだ大きさの上限の近くまで読む: {} byte",
            body.len()
        ),
    }
    frame.rows()
}

/// 頁を辿る中継だけの山。castlist は呼ばない（偽の castlist は、起こすために立てるだけ）。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "memory の測り。遅いので、手で流す（file の頭の命令）"]
async fn 頁で返す外のデータソースを上限まで辿った時の_memory_の山() {
    assert_eq!(hexascope::SOURCE_MAX_BYTES, SOURCE_LIMIT);
    let (castlist, _) = castlist_at_limit().await;
    let castlist = castlist.url();
    for (name, shape, by) in SHAPES {
        let (per_page, page) = page_at_limit(shape);
        let page_bytes = page.len();
        let (source, asked) = endless(page).await;
        let sources = format!("{SOURCE}={}/frames/paged", source.url());
        let castlist = castlist.clone();
        let (pid, before, took, body, peak) = tokio::task::spawn_blocking(move || {
            let served = start(&castlist, Some(DOCS), Some(&sources));
            let (took, body) = fetch(served.port, &paged_path());
            let peak = stop(served.pid);
            (served.pid, served.before, took, body, peak)
        })
        .await
        .unwrap();
        let rows = cut_rows(&body, per_page, by);

        println!("hexascope-server (pid {pid})・{name}");
        println!(
            "  頁: {per_page} 行・{:.2} MiB（{page_bytes} byte。1 行 {} byte ほど）を {} 頁",
            mib(page_bytes as u64),
            page_bytes / per_page,
            asked.load(Ordering::SeqCst)
        );
        println!(
            "  継いだ答え: {rows} 行・{:.1} MiB（{} byte）・切れた訳 {by}・{took:.2?}",
            mib(body.len() as u64),
            body.len()
        );
        println!("  起きた直後の RSS: {:.1} MiB", mib(before * 1024));
        println!("  memory の山（peak RSS）: {:.1} MiB", mib(peak));
        // 8804 の container の memory は 200 MiB なので、余りを残して 150 MiB で止める（ほかの試験と同じ線）。
        assert!(
            mib(peak) < 150.0,
            "{name}: memory の山が 150 MiB を越えた: {:.1} MiB",
            mib(peak)
        );
    }
}

/// castlist の翻訳の山と、頁を辿る中継の山を重ねて測る。castlist への問いが返るまで、頁を辿る中継を 1 度に 1 つずつ呼び続ける。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "memory の測り。遅いので、手で流す（file の頭の命令）"]
async fn 上限ちょうどの_castlist_と_頁を辿る外のデータソースを同時に読んだ時の_memory_の山() {
    assert_eq!(hexascope::SOURCE_MAX_BYTES, SOURCE_LIMIT);
    for (name, shape, by) in SHAPES {
        let (castlist, _) = castlist_at_limit().await;
        let castlist = castlist.url();
        let (per_page, page) = page_at_limit(shape);
        let (source, _) = endless(page).await;
        let sources = format!("{SOURCE}={}/frames/paged", source.url());
        let (pid, before, (castlist_took, castlist_body), relays, slowest, body, peak) =
            tokio::task::spawn_blocking(move || {
                let served = start(&castlist, Some(DOCS), Some(&sources));
                let port = served.port;
                let castlist = std::thread::spawn(move || {
                    fetch(
                        port,
                        &format!("/api/frame?from={}&to={}", WINDOW.0, WINDOW.1),
                    )
                });
                let mut relays = 0_usize;
                let mut slowest = Duration::ZERO;
                let body = loop {
                    let (took, body) = fetch(port, &paged_path());
                    relays += 1;
                    slowest = slowest.max(took);
                    if castlist.is_finished() {
                        break body;
                    }
                };
                let castlist = castlist.join().unwrap();
                let peak = stop(served.pid);
                (
                    served.pid,
                    served.before,
                    castlist,
                    relays,
                    slowest,
                    body,
                    peak,
                )
            })
            .await
            .unwrap();

        let frame = Frame::parse(std::str::from_utf8(&castlist_body).unwrap()).unwrap();
        assert_eq!(frame.rows(), PAGES * PER_PAGE);
        assert!(!frame.truncated);
        let rows = cut_rows(&body, per_page, by);

        println!("hexascope-server (pid {pid})・{name}");
        println!(
            "  castlist の翻訳: {} 行・{:.1} MiB・{castlist_took:.2?}",
            PAGES * PER_PAGE,
            mib(castlist_body.len() as u64)
        );
        println!(
            "  頁を辿る中継: {rows} 行・{:.1} MiB（{} byte）・切れた訳 {by}・{relays} 度（castlist の翻訳が返るまで。いちばん長い 1 度は {slowest:.2?}）",
            mib(body.len() as u64),
            body.len()
        );
        println!("  起きた直後の RSS: {:.1} MiB", mib(before * 1024));
        println!("  memory の山（peak RSS）: {:.1} MiB", mib(peak));
        assert!(
            mib(peak) < 150.0,
            "{name}: memory の山が 150 MiB を越えた: {:.1} MiB",
            mib(peak)
        );
    }
}
