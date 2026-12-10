//! 受け入れの試験: 本物の binary（hexascope-server）を空いた port で起こし、生の HTTP/1.1 で叩く。
//! castlist を読む道（`/api/frame`）の中身は、偽の castlist を process の中に立てる道筋の試験（`frame.rs`・`events.rs`）で見る。
//! ここで見るのは、castlist を読んだ時の記録の行だけ。
// 試験の道具は同期で書く（async の中ではないので、糸を塞いでも困らない）。
#![allow(clippy::disallowed_methods)]
mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 起こす binary。
fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_hexascope-server")
}

/// 設定の環境変数を付けた命令（外の `HEXASCOPE_…` は渡さない）。
fn command(env: &[(&str, &str)]) -> Command {
    let mut command = Command::new(binary());
    for (name, _) in std::env::vars() {
        if name.starts_with("HEXASCOPE_") {
            command.env_remove(name);
        }
    }
    command.envs(env.iter().copied());
    command
}

/// castlist に聞く先の、試験の値。`env` に castlist に聞く先が無い試験は `/api/frame` を呼ばないので、書くだけで、つながない。
const CASTLIST: (&str, &str) = ("HEXASCOPE_CASTLIST_URL", "http://127.0.0.1:9");

/// 起こした hexascope-server。落とす時に止める。
struct Server {
    child: Child,
    port: u16,
    /// 起きた時の 1 行（`hexascope <版> listen=…`）。
    line: String,
    /// その後に stdout に出た行。
    lines: Arc<Mutex<Vec<String>>>,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Server {
    /// port を 0 にして起こし（空いた port を OS に選ばせる）、stdout に出た待ち受けの行から、取れた port を読む。
    fn start() -> Self {
        Self::start_with(&[])
    }

    /// 待ち受ける所と castlist に聞く先（`env` に無ければ [`CASTLIST`]）に、`env` を足して起こす。
    fn start_with(env: &[(&str, &str)]) -> Self {
        let mut env = env.to_vec();
        env.push(("HEXASCOPE_LISTEN", "127.0.0.1:0"));
        if !env.iter().any(|(name, _)| *name == CASTLIST.0) {
            env.push(CASTLIST);
        }
        let mut child = command(&env)
            .stdout(Stdio::piped())
            .spawn()
            .expect("hexascope-server を起こす");
        let mut lines = BufReader::new(child.stdout.take().expect("stdout")).lines();
        let line = lines
            .next()
            .expect("起きた時の行が出る")
            .expect("stdout を読む");
        let port = line
            .split_whitespace()
            .find_map(|word| word.strip_prefix("listen=127.0.0.1:"))
            .and_then(|port| port.parse().ok())
            .unwrap_or_else(|| panic!("待ち受けの行に port が無い: {line}"));
        // 残りの行は読み続けて残す（pipe を詰まらせない）。
        let rest: Arc<Mutex<Vec<String>>> = Arc::default();
        let sink = rest.clone();
        std::thread::spawn(move || {
            for line in lines.map_while(Result::ok) {
                sink.lock().unwrap().push(line);
            }
        });
        Self {
            child,
            port,
            line,
            lines: rest,
        }
    }

    /// 生の要求を送り、状態と、答えの全部（頭と本文）を読む。
    fn send(&self, request: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).expect("つなぐ");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).expect("答えを読む");
        let status = answer
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| panic!("状態が読めない: {answer}"));
        (status, answer)
    }

    fn get(&self, path: &str, host: &str) -> (u16, String) {
        self.send(&format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        ))
    }

    /// stdout に、`words` をみな含む行が出るまで待つ（2 秒まで）。出なければ、出た行を付けて落とす。
    fn logged(&self, words: &[&str]) -> String {
        let started = Instant::now();
        loop {
            let lines = self.lines.lock().unwrap().clone();
            if let Some(line) = lines.iter().find(|l| words.iter().all(|w| l.contains(w))) {
                return line.clone();
            }
            assert!(
                started.elapsed() < Duration::from_secs(2),
                "{words:?} の行が記録に無い: {lines:#?}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// 止める合図（SIGTERM か SIGINT）を送り、終わるのを待つ。
    fn signal(mut self, name: &str) -> ExitStatus {
        let status = Command::new("kill")
            .arg(format!("-{name}"))
            .arg(self.child.id().to_string())
            .status()
            .expect("kill");
        assert!(status.success());
        let started = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().expect("try_wait") {
                return status;
            }
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "止める合図の後、10 秒で終わらない"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[test]
fn 起きて_healthz_に答え_外の_host_を断り_止める合図で自分から終わる() {
    let server = Server::start();
    // 起きた時の行に、版と、待ち受けた所と、castlist に聞く先と、解説の JSON の URL（無ければ -）と、外のデータソースの名（無ければ -）が出る。
    assert!(
        server
            .line
            .contains(&format!("hexascope {} listen=", env!("CARGO_PKG_VERSION"))),
        "{}",
        server.line
    );
    assert!(
        server
            .line
            .ends_with(" castlist=http://127.0.0.1:9 agent_docs=- castlist_glossary=- castlist_links=- sources=-"),
        "{}",
        server.line
    );

    let (status, answer) = server.get("/healthz", "127.0.0.1");
    assert_eq!(status, 200, "{answer}");
    assert!(answer.contains(r#""status":"ok""#), "{answer}");

    let (status, answer) = server.get("/healthz", "evil.example");
    assert_eq!(status, 403, "{answer}");
    assert!(
        answer
            .to_ascii_lowercase()
            .contains("x-amzn-errortype: forbidden"),
        "{answer}"
    );

    // 入口の画面には CSP が付く。
    let (status, answer) = server.get("/", "localhost");
    assert_eq!(status, 200, "{answer}");
    assert!(
        answer.contains("<script type=\"module\" src=\"boot.js\"></script>"),
        "{answer}"
    );
    assert!(
        answer.to_ascii_lowercase().contains(
            "content-security-policy: default-src 'none'; script-src 'self' 'wasm-unsafe-eval';"
        ),
        "{answer}"
    );

    // 本物の接続でも、HEAD は本文なしで、GET と同じ Content-Length。
    let (status, answer) =
        server.send("HEAD / HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    assert_eq!(status, 200, "{answer}");
    assert!(answer.ends_with("\r\n\r\n"), "{answer}");
    assert!(
        answer.to_ascii_lowercase().contains("content-length: "),
        "{answer}"
    );

    let status = server.signal("TERM");
    assert_eq!(status.code(), Some(0), "{status:?}");
}

#[test]
fn ctrl_c_の合図でも_自分から終わる() {
    let server = Server::start();
    let (status, _) = server.get("/healthz", "127.0.0.1");
    assert_eq!(status, 200);
    let status = server.signal("INT");
    assert_eq!(status.code(), Some(0), "{status:?}");
}

#[test]
fn 守りが断った要求を_記録に残す() {
    let server = Server::start();
    // 守りが断った要求は、訳と Host と道を 1 行に残す。
    let (status, _) = server.get("/x/y", "evil.example");
    assert_eq!(status, 403);
    let line = server.logged(&["refused", "evil.example"]);
    assert!(line.contains("reason=\"host\""), "{line}");
    assert!(line.contains("/x/y"), "{line}");
    let (status, _) = server.send(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://evil.example\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );
    assert_eq!(status, 403);
    let line = server.logged(&["refused", "reason=\"origin\""]);
    assert!(line.contains("http://evil.example"), "{line}");
    let (status, answer) = server.send(
        "DELETE /healthz HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );
    assert_eq!(status, 405, "{answer}");
    let line = server.logged(&["refused", "reason=\"method\""]);
    assert!(line.contains("DELETE"), "{line}");
    // 断らない要求は、行を残さない。
    let (status, _) = server.get("/healthz", "127.0.0.1");
    assert_eq!(status, 200);
    let lines = server.lines.lock().unwrap().clone();
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("path=/healthz") && l.contains("method=GET")),
        "{lines:#?}"
    );
}

/// 起こして、自分から終わるのを待ち、終わった時の状態と stdout を返す。5 秒で終わらなければ（起きてしまった）、止めて落とす。
fn refuses(env: &[(&str, &str)]) -> (Option<i32>, String) {
    let mut child = command(env)
        .stdout(Stdio::piped())
        .spawn()
        .expect("hexascope-server を起こす");
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            break status;
        }
        if started.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("起きないはずの設定で起きた: {env:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut out = String::new();
    child
        .stdout
        .take()
        .expect("stdout")
        .read_to_string(&mut out)
        .expect("stdout を読む");
    (status.code(), out)
}

#[test]
fn 待ち受ける所が読めない値なら_訳を出して起きない() {
    for listen in ["なんでも", "127.0.0.1", "127.0.0.1:99999"] {
        let (code, out) = refuses(&[("HEXASCOPE_LISTEN", listen), CASTLIST]);
        assert_eq!(code, Some(1), "{listen}");
        assert!(out.contains("ERROR"), "{listen}: {out}");
        assert!(out.contains("HEXASCOPE_LISTEN"), "{listen}: {out}");
        assert!(out.contains(listen), "{listen}: {out}");
        assert!(!out.contains(" listen="), "{out}");
    }
}

#[test]
fn castlist_に聞く先が無ければ_訳を出して起きない() {
    for env in [
        &[("HEXASCOPE_LISTEN", "127.0.0.1:0")][..],
        &[
            ("HEXASCOPE_LISTEN", "127.0.0.1:0"),
            ("HEXASCOPE_CASTLIST_URL", ""),
        ][..],
    ] {
        let (code, out) = refuses(env);
        assert_eq!(code, Some(1), "{env:?}: {out}");
        assert!(out.contains("ERROR"), "{out}");
        assert!(
            out.contains(
                "HEXASCOPE_CASTLIST_URL が無い（聞く先を http://<host>:<port> の形で書く）"
            ),
            "{out}"
        );
        assert!(!out.contains(" listen="), "{out}");
    }
}

#[test]
fn castlist_に聞く先が読めない値なら_訳を出して起きない() {
    for url in [
        "なんでも",
        "127.0.0.1:8802",
        "https://127.0.0.1:8802",
        "http://127.0.0.1",
        "http://127.0.0.1:8802/api",
    ] {
        let (code, out) = refuses(&[
            ("HEXASCOPE_LISTEN", "127.0.0.1:0"),
            ("HEXASCOPE_CASTLIST_URL", url),
        ]);
        assert_eq!(code, Some(1), "{url}: {out}");
        assert!(out.contains("ERROR"), "{url}: {out}");
        assert!(
            out.contains(&format!(
                "HEXASCOPE_CASTLIST_URL は http://<host>:<port> の形（{url}）"
            )),
            "{url}: {out}"
        );
        assert!(!out.contains(" listen="), "{out}");
    }
}

#[test]
fn link_の設定を書けば_起きた時の行に_列の_id_が出て_url_は出さない() {
    let server = Server::start_with(&[(
        "HEXASCOPE_CASTLIST_LINKS",
        r#"{"key": [{"url": "https://tracker.example/tasks/{key}"}], "session": [{"url": "https://tracker.example/people/{sessionId}"}]}"#,
    )]);
    assert!(
        server.line.ends_with(
            " castlist=http://127.0.0.1:9 agent_docs=- castlist_glossary=- castlist_links=key,session sources=-"
        ),
        "{}",
        server.line
    );
    assert!(!server.line.contains("tracker.example"), "{}", server.line);
}

#[test]
fn 外のデータソースを書けば_起きた時の行に_書いた順の名が出て_聞く先は出さない() {
    let server = Server::start_with(&[(
        "HEXASCOPE_SOURCES",
        "ci-runs=http://127.0.0.1:9/frames/ci,b2=http://localhost:9",
    )]);
    assert!(
        server.line.ends_with(
            " castlist=http://127.0.0.1:9 agent_docs=- castlist_glossary=- castlist_links=- sources=ci-runs,b2"
        ),
        "{}",
        server.line
    );
    assert!(!server.line.contains("/frames/ci"), "{}", server.line);
    // 送る Host を替えたデータソースだけ、名に host を添える（聞く先は出さない）。
    let hosts = Server::start_with(&[
        (
            "HEXASCOPE_SOURCES",
            "ci-runs=http://ci-frames.box:9/frames/ci,b2=http://localhost:9",
        ),
        ("HEXASCOPE_SOURCE_HOSTS", "ci-runs=127.0.0.1"),
    ]);
    assert!(
        hosts.line.ends_with(" sources=ci-runs(host=127.0.0.1),b2"),
        "{}",
        hosts.line
    );
    assert!(!hosts.line.contains("ci-frames.box"), "{}", hosts.line);
    let (status, answer) = server.get("/api/sources", "127.0.0.1");
    assert_eq!(status, 200, "{answer}");
    let (_, body) = answer.split_once("\r\n\r\n").expect("頭と本文");
    let body: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"sources": [
            {"name": "castlist", "kind": "builtin", "tables": [
                {"name": "usage", "label": {"ja": "使用量", "en": "Usage"}},
                {"name": "events", "label": {"ja": "出来事", "en": "Events"}},
                {"name": "work", "label": {"ja": "仕事", "en": "Work"}},
            ]},
            {"name": "ci-runs", "kind": "external"},
            {"name": "b2", "kind": "external"},
        ]})
    );
}

#[test]
fn 外のデータソースの一覧が読めない値なら_訳を出して起きない() {
    for (value, want) in [
        (
            "ci",
            "HEXASCOPE_SOURCES は 名=http://<host>:<port>/<path> を , で並べた形（ci）",
        ),
        (
            "CI=http://127.0.0.1:9",
            "HEXASCOPE_SOURCES の名は 英小文字・数字・- だけで、英小文字か数字で始まる（CI）",
        ),
        (
            "castlist=http://127.0.0.1:9",
            "HEXASCOPE_SOURCES の名 castlist は、組み込みのデータソース（castlist）の名と重なる",
        ),
        (
            "a=http://127.0.0.1:9,a=http://127.0.0.1:10",
            "HEXASCOPE_SOURCES の名 a が 2 度ある",
        ),
        (
            "ci=https://127.0.0.1:9/x",
            "HEXASCOPE_SOURCES の ci は http://<host>:<port>/<path> の形で、path は無くてよく、英数字と / - _ . ~ だけで、. と .. と空の段（//）が無い（https://127.0.0.1:9/x）",
        ),
    ] {
        let (code, out) = refuses(&[
            ("HEXASCOPE_LISTEN", "127.0.0.1:0"),
            CASTLIST,
            ("HEXASCOPE_SOURCES", value),
        ]);
        assert_eq!(code, Some(1), "{value}: {out}");
        assert!(out.contains("ERROR"), "{value}: {out}");
        assert!(out.contains(want), "{value}: {out}");
        assert!(!out.contains(" listen="), "{out}");
    }
}

#[test]
fn 引数を付けると_使い方を出して_2_で終わる() {
    let output = command(&[]).arg("serve").output().expect("起こす");
    assert_eq!(output.status.code(), Some(2));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("使い方: hexascope-server"), "{err}");
}

#[test]
fn 前の版の_four_keys_と_callboard_の設定は_読まずに起きる() {
    // 前の版が読んだ名は、読めない値を書いても読まない（前の起こし方の行のままでも起きる）。起きた時の行にも出さない。
    let mut child = command(&[
        ("HEXASCOPE_LISTEN", "127.0.0.1:0"),
        CASTLIST,
        ("HEXASCOPE_FOUR_KEYS_URL", "https://127.0.0.1:8807"),
        ("HEXASCOPE_CALLBOARD_LINK_URL", "http://Callboard.box:8803"),
    ])
    .stdout(Stdio::piped())
    .spawn()
    .expect("hexascope-server を起こす");
    let mut out = String::new();
    BufReader::new(child.stdout.take().expect("stdout"))
        .read_line(&mut out)
        .expect("stdout を読む");
    let _ = child.kill();
    let _ = child.wait();
    assert!(out.contains(" listen=127.0.0.1:"), "{out}");
    assert!(!out.contains("four_keys="), "{out}");
    assert!(!out.contains("callboard_link="), "{out}");
}

#[test]
fn castlist_を読んだ時に_表と頁の数と行の数と時間を記録に残す() {
    use common::castlist::{Ledger, SE, event_row, row_at, usage_routes};
    // 偽の castlist は、この試験の糸の外（tokio の糸）で動かす。1 頁 2 行。
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let ledger = Ledger::new(vec![row_at("u-1", "2026-11-22T01:00:00Z")])
        .events(
            (1..=3)
                .map(|n| {
                    event_row(
                        &format!("e-{n}"),
                        SE,
                        "se.1",
                        "entered",
                        &format!("2026-11-22T0{n}:00:00Z"),
                    )
                })
                .collect(),
        )
        .cap(2);
    let fake = runtime.block_on(common::Fake::start(usage_routes(ledger).0));
    let url = fake.url();
    let server = Server::start_with(&[("HEXASCOPE_CASTLIST_URL", &url)]);
    let window = "from=2026-11-22T00:00:00Z&to=2026-11-23T00:00:00Z";

    let (status, answer) = server.get(&format!("/api/frame?table=events&{window}"), "127.0.0.1");
    assert_eq!(status, 200, "{answer}");
    // 出来事の表: 2 頁・3 行を読んだ。並んで待った長さと、読んだ長さ（ms）も出す。
    let line = server.logged(&["castlist を読んだ", "table=events", "pages=2", "rows=3"]);
    for word in [
        " wait_ms=",
        " read_ms=",
        " from=2026-11-22T00:00:00Z",
        " to=2026-11-23T00:00:00Z",
        " truncated_by=-",
    ] {
        assert!(line.contains(word), "{word}: {line}");
    }
    assert!(line.contains(" INFO "), "{line}");

    let (status, answer) = server.get(&format!("/api/frame?{window}"), "127.0.0.1");
    assert_eq!(status, 200, "{answer}");
    server.logged(&["castlist を読んだ", "table=usage", "pages=1", "rows=1"]);
}
