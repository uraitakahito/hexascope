//! memory の測り: 本物の binary の `/api/frame` を、偽のデータソースに向けて呼び、その process の memory の山（peak RSS）を出す。
//! 1 つは、答えの上限ちょうど（4 MiB に近い）の frame を 1 度で返すデータソースの中継を、続けて呼んだ時の山。
//! もう 1 つは、頁（`next`）で返すデータソースを hexascope が上限まで辿った時の山（行の上限に届く小さな行・継いだ大きさの
//! 上限に届く大きな行・使用量の 22 列の行の 3 つの形）。
//!
//! 遅いので、ふだんの `cargo test` と CI では流さない（`#[ignore]`）。流し方（出す binary と同じ release の作りで測る）:
//!
//! ```sh
//! cargo test --locked --release -p hexascope --test rows_memory -- --ignored --nocapture --exact 上限ちょうどの_frame_を返すデータソースを続けて読んだ時の_memory_の山
//! cargo test --locked --release -p hexascope --test rows_memory -- --ignored --nocapture --exact 頁で返すデータソースを上限まで辿った時の_memory_の山
//! ```
//!
//! 偽のデータソースは、この試験の process の中に立てる（測る binary とは別の process なので、偽のデータソースの memory は数に入らない）。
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

/// セッションの数。
const SESSIONS: usize = 40;

/// 31 日の期間（2026-10-29T00:00:00Z から）の内の、`n` 番目の行の時刻（26 秒おき。ミリ秒つき）。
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

/// 起こした本物の binary（pid・待ち受けた port・起きた直後の RSS（KiB））。
struct Served {
    pid: u32,
    port: u16,
    before: u64,
}

/// 本物の binary を起こす（`sources` は設定 `HEXASCOPE_SOURCES`）。止めるのは [`stop`]。
// 子は std の wait でなく wait4 で待つ（その子だけの memory の山を読むため）。
#[allow(clippy::zombie_processes)]
fn start(sources: &str) -> Served {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hexascope-server"));
    for (name, _) in std::env::vars() {
        if name.starts_with("HEXASCOPE_") {
            command.env_remove(name);
        }
    }
    command
        .env("HEXASCOPE_LISTEN", "127.0.0.1:0")
        .env("HEXASCOPE_SOURCES", sources);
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

/// データソースの答えの上限（`hexascope::SOURCE_MAX_BYTES`）。
const SOURCE_LIMIT: usize = 4 * 1024 * 1024;

/// データソースの名。
const SOURCE: &str = "big-frames";

/// 問いの期間（31 日）。データソースの frame の `from`・`to` も、この字。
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

/// 中継を続けて呼ぶ度数（1 度は 20 ms ほどで終わるので、山が落ち着くまで重ねる）。
const RELAYS: usize = 50;

/// 上限ちょうどの frame を 1 度で返すデータソースの中継の山。データソースを読むのは 1 度に 1 つなので、前の答えを読み終えてから次を投げる。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "memory の測り。遅いので、手で流す（file の頭の命令）"]
async fn 上限ちょうどの_frame_を返すデータソースを続けて読んだ時の_memory_の山() {
    assert_eq!(hexascope::SOURCE_MAX_BYTES, SOURCE_LIMIT);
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
    let sources = format!("{SOURCE}={}/frames/big", source.url());

    let expected = big;
    let (pid, before, slowest, body, peak) = tokio::task::spawn_blocking(move || {
        let served = start(&sources);
        let mut slowest = Duration::ZERO;
        let mut last = Vec::new();
        for n in 1..=RELAYS {
            // `source` を書かない問いも、既定（ただ 1 つのデータソース）へ回る。
            let (took, body) = fetch(served.port, &path());
            slowest = slowest.max(took);
            // 本文は、どの度も、データソースが返した字のまま。
            assert_eq!(body, expected.as_bytes(), "{n} 度目の中継");
            last = body;
        }
        let peak = stop(served.pid);
        (served.pid, served.before, slowest, last, peak)
    })
    .await
    .unwrap();

    assert_eq!(
        Frame::parse(std::str::from_utf8(&body).unwrap())
            .unwrap()
            .rows(),
        rows
    );

    println!("hexascope-server (pid {pid})");
    println!(
        "  中継: {rows} 行・{:.2} MiB（{} byte。上限 {SOURCE_LIMIT} byte）・{RELAYS} 度（いちばん長い 1 度は {slowest:.2?}）",
        mib(body.len() as u64),
        body.len()
    );
    println!("  起きた直後の RSS: {:.1} MiB", mib(before * 1024));
    println!("  memory の山（peak RSS）: {:.1} MiB", mib(peak));
    // 8804 の container の memory は 200 MiB なので、余りを残して 150 MiB で止める（頁を辿る試験と同じ線）。
    assert!(
        mib(peak) < 150.0,
        "memory の山が 150 MiB を越えた: {:.1} MiB",
        mib(peak)
    );
}

/// 頁の印の置き字（偽のデータソースが、頁ごとに次の印へ書き替える）。
const NEXT: &str = "@next@";

/// 使用量の行の 1 頁の大きさ（3.5 MiB。使用量の frame を出すデータソースが頁を切る所）。
const USAGE_PAGE: usize = 3_670_016;

/// 使用量の、22 列の `n` 行の frame（値は本物に近い長さ）。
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
    /// 6 列の行。セッションの名に、この数の字を足す（データソースの答えの上限 [`SOURCE_LIMIT`] までの頁）。
    Padded(usize),
    /// 使用量の 22 列の行（1 頁 [`USAGE_PAGE`] までの頁）。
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
            Self::Usage => USAGE_PAGE,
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

/// どこまでも次の頁を返す偽のデータソース（どの頁も `page` の行。印は `p<頁の番号>`）。聞かれた頁の数を数える。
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

/// 中継の問い（`source` は書かない。既定のデータソースへ回る）。
fn path() -> String {
    format!("/api/frame?from={}&to={}", WINDOW.0, WINDOW.1)
}

/// 頁で返すデータソースの 3 つの形: 小さな行（行の上限 10 万に先に届く）・大きな行（継いだ大きさの上限に先に届く）・
/// 使用量の 22 列の行（3.5 MiB の頁で返す）。返すのは、形の名・行の形・切れる訳。
/// 使用量の行（1 行 266 byte ほど）は、継いだ大きさの上限より先に、行の上限 10 万に届く（8 頁・109,600 行・27.9 MiB）。
/// 2026-12-12 に測った山は、小さな行 21.1 MiB・大きな行（12 頁・47.6 MiB を継ぐ）64.0 MiB・使用量の行 42.3 MiB。
const SHAPES: [(&str, Shape, &str); 3] = [
    ("小さな行", Shape::Padded(0), "pages"),
    ("大きな行", Shape::Padded(2000), "size"),
    ("使用量の行", Shape::Usage, "pages"),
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

/// 頁を辿る中継の山。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "memory の測り。遅いので、手で流す（file の頭の命令）"]
async fn 頁で返すデータソースを上限まで辿った時の_memory_の山() {
    assert_eq!(hexascope::SOURCE_MAX_BYTES, SOURCE_LIMIT);
    for (name, shape, by) in SHAPES {
        let (per_page, page) = page_at_limit(shape);
        let page_bytes = page.len();
        let (source, asked) = endless(page).await;
        let sources = format!("{SOURCE}={}/frames/paged", source.url());
        let (pid, before, took, body, peak) = tokio::task::spawn_blocking(move || {
            let served = start(&sources);
            let (took, body) = fetch(served.port, &path());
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
        // 8804 の container の memory は 200 MiB なので、余りを残して 150 MiB で止める（中継を続けて呼ぶ試験と同じ線）。
        assert!(
            mib(peak) < 150.0,
            "{name}: memory の山が 150 MiB を越えた: {:.1} MiB",
            mib(peak)
        );
    }
}
