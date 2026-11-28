# 開発

## 道具

Rust は `rustup` で入れる（Homebrew の `rust` は `rust-toolchain.toml` を読まない）。版は `rust-toolchain.toml` が決め、この repo の中で `cargo` を打つと、その版が入って使われる。

依存の crate は、公開から 2 日たっていない版を新しく選ばない（`.cargo/config.toml`。`Cargo.lock` にある版は、そのまま使う）。

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
ci/check-wording.sh                                                # 公開する字と答えの字に、1 台の機械や人の手元を指す言い方と、兄弟の画面でやめた呼び方が無いか
ci/test-check-wording.sh                                           # 上の見張りが、悪い例を当てるか
ci/test-check-release-version.sh                                   # release の tag と版の突き合わせの試験
cargo deny check advisories licenses                               # 依存の弱点と license（cargo-deny が要る。CI の job advisories）
USAGESCOPE_LISTEN=127.0.0.1:18814 cargo run --bin usagescope-server   # 手元で起こす（止めるのは Ctrl-C）
mdbook build docs                                                  # この本を作る
```

設定は環境変数 1 つ: `USAGESCOPE_LISTEN`（待ち受ける所。既定は `0.0.0.0:8080`）。port を `0` にすると、空いた port を OS が選び、起きた時の記録の行（`usagescope <版> listen=…`）に出る。

## 置き場所

| 所 | 中身 |
|---|---|
| `crates/server/` | server（package `usagescope`・binary `usagescope-server`）。`src/config.rs` 設定・`src/guard.rs` 入口の守り・`src/errors.rs` 断る答えの形・`src/lib.rs` 道（`/`・`/healthz`） |
| `ci/` | 公開する字の見張り（`check-wording.sh`。見るのは README・CHANGELOG・本と、`crates/server/src`。画面の crate を足す時は、その `src` も足す）と、release の tag と版の突き合わせ（`check-release-version.sh`）と、それぞれの試験 |
| `docs/` | この本（mdBook。日本語だけ） |

## 試験を先に書く

どの PR も、先に試験だけの commit を作り、落ちることを見てから、通る実装を足す（castlist・pagetray・callboard と同じ決まり）。

1. 試験だけの commit（`test: … を先に書く（まだ落ちる）`）。型と関数の形は先に置き、build が通らないだけの落ち方にしない（「期待と違う」で落ちるようにする）。
2. 通るまでの最小の実装を、次の commit にする。そのあと形を整える（試験は替えない）。
3. PR の本文に「先に書いた試験」の節を置き、落ちた写しと通った写しを載せる。

試験の層:

| 層 | 中身 | 在り処 |
|---|---|---|
| 受け入れ | 本物の binary を空いた port で起こし、HTTP で叩く（起きる・待ち受けられなければ起きない・守りが断った要求を記録に残す・止める合図で終わる） | `crates/server/tests/server.rs` |
| 道筋 | Router を直に呼ぶ | `crates/server/tests/` の `guard.rs`（守りの層・入口・無い道）・`health.rs`（道具は `crates/server/tests/common/`） |
| 単体 | 外に触らない純な関数（設定の読み方 `src/config.rs`） | 各 file の `#[cfg(test)]` |
| release の版 | tag と `Cargo.toml` の版・`CHANGELOG.md` の節の突き合わせを、通る形と落ちる形で打つ | `ci/test-check-release-version.sh`（CI の job `test`） |

## 待たせない書き方

並列に来る問い合わせを、互いに待たせない。

- handler はみな `async`。tokio の糸を塞ぐ呼び出し（`std::thread::sleep`・`std::fs` の読み書き・同期の `TcpStream::connect` など）は、`clippy.toml` の `disallowed-methods` で断る（`cargo clippy` が誤りにする）。
- 鍵を握ったままの `await`（`clippy::await_holding_lock`）も誤りにする。
- 試験の道具のうち同期で書く物（`crates/server/tests/server.rs`）は、その file の頭で `disallowed_methods` の断りを外している。`crates/server/src/` では外さない。
