# 開発

## 道具

Rust は `rustup` で入れる（Homebrew の `rust` は `rust-toolchain.toml` を読まない）。版は `rust-toolchain.toml` が決め、この repo の中で `cargo` を打つと、その版が入って使われる。

依存の crate は、公開から 2 日たっていない版を新しく選ばない（`.cargo/config.toml`。`Cargo.lock` にある版は、そのまま使う）。

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked -p castlist_client                             # 定義の例から作った、生成した crate の中の試験（protocol の試験）
ci/check-wording.sh                                                # 公開する字と答えの字に、1 台の機械や人の手元を指す言い方と、兄弟の画面でやめた呼び方が無いか
ci/test-check-wording.sh                                           # 上の見張りが、悪い例を当てるか
ci/test-check-release-version.sh                                   # release の tag と版の突き合わせの試験
cargo deny check advisories licenses                               # 依存の弱点と license（cargo-deny が要る。CI の job advisories）
USAGESCOPE_LISTEN=127.0.0.1:18814 USAGESCOPE_CASTLIST_URL=http://127.0.0.1:8802 cargo run --bin usagescope-server   # 手元で起こす（止めるのは Ctrl-C。castlist は読むだけ）
mdbook build docs                                                  # この本を作る
ci/gen.sh                                                          # castlist の定義を tag から取り直し、呼ぶ側の crate を作り直す
ci/gen.sh --check                                                  # 取った定義と、作り直した物が、入れてある物と同じか（CI の job model）
cargo test --locked --release -p usagescope --test rows_memory -- --ignored --nocapture   # /api/rows が上限ちょうどの行を読んだ時の memory の山を測る（CI では流さない）
```

設定は環境変数 2 つ。形が違えば、訳を出して起きない。

| 名 | 中身 | 既定 |
|---|---|---|
| `USAGESCOPE_LISTEN` | 待ち受ける所。port を `0` にすると、空いた port を OS が選び、起きた時の記録の行（`usagescope <版> listen=… castlist=…`）に出る | `0.0.0.0:8080` |
| `USAGESCOPE_CASTLIST_URL` | castlist に聞く先。`http://<host>:<port>` の形だけ（path・`https://` は受けない） | 無い（要る） |

## 置き場所

| 所 | 中身 |
|---|---|
| `crates/server/` | server（package `usagescope`・binary `usagescope-server`）。`src/config.rs` 設定・`src/guard.rs` 入口の守り・`src/errors.rs` 断る答えの形・`src/lib.rs` 道（`/`・`/healthz`）・`src/rows.rs` 中継の道（`/api/rows`）・`src/upstream.rs` castlist を呼ぶ所 |
| `crates/core/` | 芯（package `usagescope-core`）。`/api/rows` の答えの形と、それを組む純な計算（`src/window.rs` 期間を窓に分ける・`src/rows.rs` 行を列に移す・ラベルを引く）。画面を持たず、async でもない。server と、後で足す画面（WebAssembly）の両方が使う |
| `crates/castlist-client/` | castlist の定義から作った、呼ぶ側の crate。**手で直さない** |
| `model/` | castlist の release の tag から取った定義（`model/castlist/`）と、生成器の設定（`smithy-build.json`） |
| `ci/` | 生成（`gen.sh`）と、呼ぶ先の image の固定（`upstream.env`。まだ、どの script も読まない）と、公開する字の見張り（`check-wording.sh`。見るのは README・CHANGELOG・本と、`crates/server/src`・`crates/core/src`・`crates/app/src`・`crates/server/web-src`）と、release の tag と版の突き合わせ（`check-release-version.sh`）と、それぞれの試験 |
| `docs/` | この本（mdBook。日本語だけ） |

## 定義と生成

usagescope は自分の API の定義を持たない。castlist の定義（Smithy）を、castlist の repo の release の tag から取り、呼ぶ側の crate を作る（callboard と同じやり方）。

- 取る版は `ci/gen.sh` の頭（`CASTLIST_TAG` と、file ごとの digest）に固めてある。`ci/gen.sh` は、取った file の digest が合わなければ何も替えない。
- 生成した crate（`crates/castlist-client/`）は repo に入れ、**手で直さない**。workspace の member だが、既定の命令（`default-members`）の外で、clippy は掛けない（server の crate が引くので `cargo clippy` も見るが、`ci/gen.sh` が `lib.rs` の頭に `#![allow(clippy::all)]` を足す）。中の protocol の試験は `cargo test --locked -p castlist_client` で流す。fmt は生成器が `rust-toolchain.toml` の rustfmt で整えた物を、`cargo fmt --all --check` が見る。
- 生成器の版は `model/smithy-build.json`（Maven の物）と `ci/gen.sh`（Smithy の CLI と digest）に書く。CLI と trait の package の版は揃える。`smithy-build.json` に名指した Maven の物は、公開から 2 日たっていなければ `ci/gen.sh` が断る。
- `ci/gen.sh` が要る物: `curl`・`unzip`・`jq`・`shasum` か `sha256sum`・`rustfmt`（Smithy の CLI は JRE を同梱しているので、Java は要らない）。CI の job `model` が `ci/gen.sh --check` を流す。

### castlist の版を上げる時

1. `ci/gen.sh` の tag と digest を替える（digest は、その tag の `model/model/` の file の SHA-256）。`ci/upstream.env` の、castlist の image の digest と版も、一緒に替える。
2. `ci/gen.sh` を流し、取った定義と作り直した crate を、同じ commit に入れる。
3. 動いている castlist が、その版より古くないことを見る（新しい操作を呼ぶと、古い server は 404 を返す）。

## 試験を先に書く

どの PR も、先に試験だけの commit を作り、落ちることを見てから、通る実装を足す（castlist・pagetray・callboard と同じ決まり）。

1. 試験だけの commit（`test: … を先に書く（まだ落ちる）`）。型と関数の形は先に置き、build が通らないだけの落ち方にしない（「期待と違う」で落ちるようにする）。
2. 通るまでの最小の実装を、次の commit にする。そのあと形を整える（試験は替えない）。
3. PR の本文に「先に書いた試験」の節を置き、落ちた写しと通った写しを載せる。

試験の層:

| 層 | 中身 | 在り処 |
|---|---|---|
| 受け入れ | 本物の binary を空いた port で起こし、HTTP で叩く（起きる・設定の誤りで起きない・待ち受けられなければ起きない・守りが断った要求を記録に残す・止める合図で終わる） | `crates/server/tests/server.rs` |
| 道筋 | castlist の代わりに、決めた答えを返す偽の server を process の中に立て、Router を直に呼ぶ。偽の server が受けた要求（method・path・引数・header）も見る | `crates/server/tests/` の `guard.rs`（守りの層・入口・無い道）・`health.rs`・`rows.rs`（中継の道: 頁をまたぐ・窓に分ける・上限で切れた印・並び・castlist に聞けない時）（道具は `crates/server/tests/common/`） |
| 単体 | 外に触らない純な関数（設定の読み方 `crates/server/src/config.rs`・期間を窓に分ける `crates/core/src/window.rs`・行を列に移す・ラベルを引く `crates/core/src/rows.rs`）と、castlist を読む順の並び（`crates/server/src/rows.rs`） | 各 file の `#[cfg(test)]` |
| 生成した crate | 定義の例（`@httpRequestTests`・`@httpResponseTests`）から作った protocol の試験 | `cargo test --locked -p castlist_client`（CI の job `test`） |
| memory の測り | 上限ちょうど（100 頁 × 1,000 行）を返す偽の castlist に向けて、本物の binary の `/api/rows` を 1 度呼び、memory の山（peak RSS）を出す。CI では流さない（`#[ignore]`） | `crates/server/tests/rows_memory.rs` |
| release の版 | tag と `Cargo.toml` の版・`CHANGELOG.md` の節の突き合わせを、通る形と落ちる形で打つ | `ci/test-check-release-version.sh`（CI の job `test`） |

## 待たせない書き方

並列に来る問い合わせを、互いに待たせない。

- handler はみな `async`。tokio の糸を塞ぐ呼び出し（`std::thread::sleep`・`std::fs` の読み書き・同期の `TcpStream::connect` など）は、`clippy.toml` の `disallowed-methods` で断る（`cargo clippy` が誤りにする）。
- 鍵を握ったままの `await`（`clippy::await_holding_lock`）も誤りにする。
- 試験の道具のうち同期で書く物（`crates/server/tests/server.rs`・`rows_memory.rs`）は、その file の頭で `disallowed_methods` の断りを外している。`crates/server/src/` では外さない。
- 呼ぶ先（castlist）を待つ長さは、自分の時間切れより短くする: 1 回の問いは `UPSTREAM_TIMEOUT`（3 秒）、読む全体は `UPSTREAM_BUDGET`（15 秒）で、`/api/rows` の時間切れ `ROWS_TIMEOUT`（20 秒）より短い。時間切れは道ごとに決める（`guard::Timeouts`。`/api/rows` のほかは `REQUEST_TIMEOUT` の 5 秒）。
- castlist を読むのは 1 度に 1 つ（`crates/server/src/rows.rs` の `Queue`）。大きな答えを同時にいくつも組まない（memory を抑える）。
