# 開発

## 道具

Rust は `rustup` で入れる（Homebrew の `rust` は `rust-toolchain.toml` を読まない）。版は `rust-toolchain.toml` が決め、この repo の中で `cargo` を打つと、その版と、画面を WebAssembly にする時の target（`wasm32-unknown-unknown`）が入って使われる。

依存の crate は、公開から 2 日たっていない版を新しく選ばない（`.cargo/config.toml`。`Cargo.lock` にある版は、そのまま使う）。

画面のブラウザの試験（`e2e/`）だけは Node を使う。版は `e2e/.node-version`、pnpm の版は `e2e/package.json` の `packageManager`、Playwright の版は `e2e/pnpm-lock.yaml` が決める（公開から 2 日たっていない版は入れない。`e2e/pnpm-workspace.yaml`）。設定は `e2e/playwright.config.ts`。Node と Playwright は binary に入らない（下の「ブラウザの試験」）。

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown -p hexascope-app -- -D warnings   # wasm の時だけ build する code（ブラウザの入口）
cargo test --locked                                                # 画面（wasm）は build せず、代わりの物を埋め込んだ server で流す
ci/check-wording.sh                                                # 公開する字と答えの字に、1 台の機械や人の手元を指す言い方と、兄弟の画面でやめた呼び方と、値からの link の行き先が無いか
ci/test-check-wording.sh                                           # 上の見張りが、悪い例を当てるか
ci/test-check-release-version.sh                                   # release の tag と版の突き合わせの試験
cargo deny check advisories licenses                               # 依存の弱点と license（cargo-deny が要る。CI の job advisories）
ci/build-web.sh                                                    # 画面を WebAssembly にして、server が埋め込む置き場に置く（下の「画面を build する」）
(cd e2e && pnpm test)                                              # 画面を、データソースの代わり（e2e/frame-stub.mjs）を相手に、本物のブラウザで見る（先に ci/build-web.sh。下の「ブラウザの試験」）
HEXASCOPE_LISTEN=127.0.0.1:18814 HEXASCOPE_SOURCES=castlist=http://127.0.0.1:8802/api/frames/usage cargo run --bin hexascope-server   # 手元で起こす（止めるのは Ctrl-C。データソースは読むだけ。例は、手元の castlist の frame の口）
mdbook build docs                                                  # この本を作る
uvx --from check-jsonschema check-jsonschema --schemafile docs/src/protocol/hexascope-1.schema.json docs/src/protocol/example-*.json   # 受け渡しの例を JSON Schema でみな確かめる（CI では流さない。CI の frame.rs の試験は、Schema の pattern・型・語の一覧だけを例と照らす）
shellcheck ci/*.sh                                                 # ci/ の script の書き方
cargo test --locked --release -p hexascope --test rows_memory -- --ignored --nocapture --exact 上限ちょうどの_frame_を返すデータソースを続けて読んだ時の_memory_の山   # /api/frame が上限ちょうどの frame を中継した時の memory の山を測る（CI では流さない）
cargo test --locked --release -p hexascope --test rows_memory -- --ignored --nocapture --exact 頁で返すデータソースを上限まで辿った時の_memory_の山   # データソースの頁を上限まで辿った時の memory の山を測る（CI では流さない）
```

設定は環境変数 6 つ。形が違えば、訳を出して起きない。

| 名 | 中身 | 既定 |
|---|---|---|
| `HEXASCOPE_LISTEN` | 待ち受ける所。port を `0` にすると、空いた port を OS が選び、起きた時の記録の行（`hexascope <版> listen=… agent_docs=… sources=… default=…`）に出る | `0.0.0.0:8080` |
| `HEXASCOPE_SOURCES` | データソースの一覧。`名=http://<host>:<port>/<path>` を `,` で並べる（名は英小文字・数字・`-` で、英小文字か数字で始まり、重ならない。道は無くてよく、英数字と `/`・`-`・`_`・`.`・`~` だけで、段に `.`・`..`・空（`//`）が無い。`https://`・`?`・`#`・利用者の名は受けない）。server だけが読み、画面にも CSP にも出さない | 無い（**要る**。1 つは書く） |
| `HEXASCOPE_DEFAULT_SOURCE` | 既定のデータソースの名（`source` の無い問いが読み、画面が初めに開く物）。`HEXASCOPE_SOURCES` に在る名だけ（前の名（別名）は書けない。空の値は無いのと同じ）。`/api/sources` の `default` で画面に渡す | `HEXASCOPE_SOURCES` の初めの名 |
| `HEXASCOPE_SOURCE_HOSTS` | データソースに送る `Host` の字。`名=<host>[:<port>]` を `,` で並べる（名は `HEXASCOPE_SOURCES` に在り、重ならない。host は英数字と `.`・`-`、port は無くてよく、書くなら 1〜65535） | 無い（聞く先の `<host>:<port>` のまま送る） |
| `HEXASCOPE_SOURCE_ALIASES` | データソースの前の名（別名）。`前の名=今の名` を `,` で並べる（名はどちらも英小文字・数字・`-` で、英小文字か数字で始まる。今の名は `HEXASCOPE_SOURCES` に在り、前の名は `HEXASCOPE_SOURCES` に無く、重ならない。空の値は無いのと同じ）。`/api/sources` の `aliases` で画面に渡し、画面が `#source=<前の名>` を今の名で開く。server は前の名で中継しない | 無い（別名は無い） |
| `HEXASCOPE_AGENT_DOCS_URL` | agent type の解説の JSON（roster の docs の `agents.json`。8804 では `https://uraitakahito.github.io/roster/agents.json`）。`https://<host>[:<port>]/<path>` の形だけ（試験のために `http://127.0.0.1:<port>/<path>`・`http://localhost:<port>/<path>` も）。host は小文字、path は英数字と `/`・`-`・`_`・`.`・`~` だけで、`/` で終わらず、`.`・`..`・空の段（`//`）が無い。書かなくてよい port（`https` の `:443`・`http` の `:80`）も書かない（CSP の `connect-src` にそのまま書き、画面がブラウザの読む URL と字のまま比べるため。`?`・`#`・`;`・`,`・空白・利用者の名は受けない）。画面の `/api/config` が返し、CSP の `connect-src` に足す | 無い（解説を出さない） |

0.31.x まで読んだ `HEXASCOPE_CASTLIST_URL`・`HEXASCOPE_CASTLIST_GLOSSARY_URL`・`HEXASCOPE_CASTLIST_LINKS` は読まない（値の形も見ない。環境に在れば、起きる時に stderr に「読まない」と 1 行ずつ出す。[動かす](run.md) の「0.31.x から上げる」）。列の用語の項（`term`）・値からの link（`links`）・解説の結び（`hints.explain`）は、データソースが frame に書く（[受け渡しの形](protocol.md)）。

## 置き場所

| 所 | 中身 |
|---|---|
| `crates/server/` | server（package `hexascope`・binary `hexascope-server`）。`src/config.rs` 設定・`src/guard.rs` 入口の守り・`src/errors.rs` 断る答えの形・`src/lib.rs` 道（`/healthz` と、層の重ね方）・`src/web.rs` 画面を配る道・`src/rows.rs` frame の道の入口（`/api/frame`。引数の形・期間の確かめ・読む順の並び）・`src/sources.rs` データソースの一覧（`/api/sources`）と中継（データソースに聞く・頁を辿る・上限）・`src/licenses.rs` 許しの文の道・`build.rs` build した画面（無ければ代わりの物）を埋め込む支度 |
| `crates/server/web-src/` | 画面の入口の HTML・style・起こす script・tab の印（`index.html`・`app.css`・`boot.js`・`favicon.svg`）。inline の script・style は書かない（CSP が断る） |
| `crates/server/web/` | build した画面（`hexascope.js`・`hexascope_bg.wasm`）。`ci/build-web.sh` が置く。**git には入れない** |
| `crates/app/` | 画面（package `hexascope-app`。egui）。`src/app.rs` 画面（`App`。HTTP を持たない）・`src/space.rs` 空間の画面（3D。軸の箱を Painter で描き、目を回す・寄る・点を選ぶ。点は渡された描き手が描き、無ければ Painter）・`src/gpu.rs` 空間の点を GPU で描く描き手（wasm の時だけ。eframe の wgpu の paint callback と WGSL の shader）・`src/state.rs` 描かない状態（期間・画面・割り当て・選んだ点の鍵・URL の `#` の引数で渡す初めの状態・次に読む問い・読めなかった訳・`data-` の欄に書く状態）・`src/theme.rs` 色・`src/i18n.rs` 画面の字（訳の file を鍵で引く。下の「画面の字」）・`locales/<言語>.ftl` 訳の file・`src/web.rs` ブラウザの入口（wasm の時だけ。URL の `#` の引数を読み、`/api/frame` を読んで frame を画面に渡す。開いた時と読み直しの時に、`/api/config` と、そこにある agent type の解説の JSON（roster の docs）を読んで渡す）。native でも build・test でき、eframe・ehttp・wasm-bindgen・bytemuck は wasm の時だけの依存 |
| `crates/core/` | 芯（package `hexascope-core`）。受け渡しの frame（`src/frame.rs` 読んで確かめる・書く・`src/points.rs` frame の行を列の印のとおりに束ねて点にする一般のまとめ方・`src/join.rs` 名を付けた結びで、いくつかの表の frame を鍵ごとに束ねてから結び、1 つの frame にする）と、画面の計算（`src/dim.rs` 項目と単位・`src/align.rs` 同じ単位・同じ刻み方の軸をそろえる選び・`src/view.rs` 行をまとめる・点を座標と目盛りの字と色と大きさに写す・`src/timeline.rs` 時の帯の計算・`src/agent_docs.rs` agent type の解説を確かめて名で引く表にする）と、試験の見本の frame の作り手（`src/sample.rs`。試験と、feature `sample` を有効にした時だけ。本番の build には入らない）。画面を持たず、async でもない。server と画面の両方が使う |
| `crates/core/src/space.rs` | 3D の空間の計算（芯の内）。目（向き・距離と、引いて回す・輪で寄る量の決まり）と、その行列（CPU の写しと GPU の shader が同じ物を使う）・点を画面の位置と深さに写す・指に近い点を選ぶ・項目の割り当てから点の 3D の位置を作る（カテゴリの項目は、点のまとめの鍵の字から決まる散らし）・軸の写しと目盛り・重なる目盛りの字の間引き・そろえた軸の箱の辺（`edges`。今の箱を越えない）と、刻みを決めた目盛り（`ticks_by`）。画面（`crates/app`）が呼ぶ |
| `e2e/` | 画面のブラウザの試験（Playwright）。`playwright.config.ts` 相手の代わりの物と hexascope の起こし方・`frame-stub.mjs` データソースの代わり（見本の行を持つ）・`docs-stub.mjs` roster の docs の代わり・`tests/ready.setup.ts` 画面が build した物かの確かめ・`tests/helpers.ts` 道具・`tests/*.spec.ts` 試験 |
| `Containerfile`・`.dockerignore` | image の作り方（build の段で画面と binary と許しの文の一覧を作り、空の image に binary 1 つと `/licenses` を置く）と、build の中に入れる物（名指した物だけ） |
| `.github/workflows/` | `ci.yml`（PR と main の確かめ）・`docs.yml`（本）・`release.yml`（tag で image を出す。[release を出す](release.md)） |
| `ci/` | 画面の build（`build-web.sh`）と、公開する字の見張り（`check-wording.sh`。見るのは README・CHANGELOG・本と、`crates/server/src`・`crates/core/src`・`crates/app/src`・`crates/app/locales`・`crates/server/web-src`・`e2e/tests`）と、release の tag と版の突き合わせ（`check-release-version.sh`）と、それぞれの試験と、出す image に入ってよい物だけが入っているか（`check-image.sh`・`image-contents.txt`・`scan-binary.sh`・`strings-deny.txt`・`strings-allow.txt`）・動くか（`smoke-image.sh`）を見る script（下の「image を作って確かめる」） |
| `docs/` | この本（mdBook。日本語だけ） |

## 画面を build する

画面（`crates/app`）は、WebAssembly にして server に埋め込む。

```sh
ci/build-web.sh        # crates/server/web/ に hexascope.js と hexascope_bg.wasm を置き、大きさ（byte と gzip 後）を出す
HEXASCOPE_LISTEN=127.0.0.1:18814 HEXASCOPE_SOURCES=castlist=http://127.0.0.1:8802/api/frames/usage cargo run --bin hexascope-server
# ブラウザで http://127.0.0.1:18814/ を開く
```

- `ci/build-web.sh` は、`cargo build --release --locked --target wasm32-unknown-unknown -p hexascope-app` の後、`wasm-bindgen --target web` で、JavaScript から読む形にする。`wasm-opt` は掛けない。release の profile は `strip = true` だが、それだと wasm-bindgen が読む節（`target_features`）まで落ちるので、この build だけ strip を `debuginfo` にし、名の節は wasm-bindgen に落とさせる。
- server の `build.rs` は、`crates/server/web/` の 2 つが在れば埋め込み、無ければ代わりの物（「画面はまだ build されていません（ci/build-web.sh を流す）」と書いた小さな JavaScript と、中身の無い wasm）を埋め込む。だから `cargo test`・`cargo clippy` は、wasm の道具が無くても通る。どちらを埋め込んだかは `/healthz` の `web` の欄（`built`・`placeholder`）。`ci/build-web.sh` の後に `cargo build`・`cargo run` を打てば、build した物に替わる（`build.rs` が `web/` を見張る）。
- **wasm-bindgen の CLI は、`Cargo.lock` の crate の `wasm-bindgen` と同じ版でなければ動かない。** `ci/build-web.sh` は、版を `Cargo.lock` から読み、その版の release の binary を、script の中の表（版 × target の SHA-256）と突き合わせて `~/.cache/hexascope-wasm-bindgen/` に取る。表に無い組は、取らずに止まる。
  - 取る target は、動かす機械で決まる: macOS arm64 は `aarch64-apple-darwin`、Linux x86_64 は `x86_64-unknown-linux-musl`、Linux arm64 は `aarch64-unknown-linux-gnu`（alpine など libc が musl なら `aarch64-unknown-linux-musl`）。
  - **image の build**（`Containerfile` の build の段。alpine で、libc は musl）が取るのは、CI と release の機械（arm64）では `aarch64-unknown-linux-musl`。x86_64 の機械で image を作る時は `x86_64-unknown-linux-musl`。どちらも表に在る。
  - 環境変数 `WASM_BINDGEN` に CLI の path を渡すと、取りに行かずにそれを使う（版が違えば止まる）。
- **依存の版上げで crate の `wasm-bindgen` だけが上がった PR は、表を足すまで、CI の job `web`・`e2e`・`image` が赤くなる**（`Cargo.lock の wasm-bindgen が <版> に上がった。ci/build-web.sh の表に <版> × <target> の checksum を足す` と出る）。足し方: その版の release（`https://github.com/wasm-bindgen/wasm-bindgen/releases/tag/<版>`）から、上の 4 つの target の `wasm-bindgen-<版>-<target>.tar.gz` を取り、`shasum -a 256` で量って（release に並ぶ `.sha256sum` と同じことを見て）、`sha_for` の表に足す。量った日も書き替える。
- 画面の中身（部品・項目・`data-` の欄）は [画面](ui.md)。

## 画面の字

画面（`crates/app`）に出す字は、コードに直に書かず、訳の file（`crates/app/locales/<言語>.ftl`。[Fluent](https://projectfluent.org/) の書き方）に鍵と一緒に持ち、`src/i18n.rs` の `t("鍵")`・`t_args("鍵", &[("名", 値)])` で引く。file は wasm に埋め込む（`include_str!`。画面は file を読まない）。言語は日本語（`ja.ftl`）と英語（`en.ftl`）。今の言語は画面（`App`）が持ち、描く前に `i18n::set` で置く（言語の選び方は [画面](ui.md) の「言語」）。

```text
# crates/app/locales/ja.ftl
top-reload = 読み直す
top-read-at = { $time } に読めた ・ { $rows } 行 ・ { $points } 点
```

```rust
ui.button(t("top-reload"));
ui.label(t_args("top-read-at", &[("time", time.into()), ("rows", rows.into()), ("points", points.into())]));
```

- **字を足す時**: 鍵（`<所>-<名>`。英小文字・数字・`-`）を決め、どの言語の file にも同じ鍵で書き、コードは鍵を字で書いて引く。鍵を変数や `format!` で組み立てない。項目の名のように族を成す字は、族ごとの `match` の腕で字の鍵を引く（`i18n::label` の列の id の名・`i18n::spacing` など）。
- **差し込む値**: 数え上げ（行の数・点の数・日の数など）は数のまま渡す（Fluent の複数の選び `{ $n -> [one] … *[other] … }` は、値が数の時だけ効く）。形を芯が決める値（`12k`・`$0.106`・時刻）は、芯の書き方で字にしてから渡す（言語で形を変えない）。言語で替わる約物（「・」「　」「〜」）は訳の file の側に書く。言語に依らない記号（表の頭の ▼▲・そろえの行の ` : `・`×`・空の値の `—`）は、コードに残してよい。
- **芯（`crates/core`）は字を持たない**: 項目の名・刻み方の名・そろえられない訳は、芯は列の記述や種類（frame の列・`Spacing`・`align::Unaligned`）だけを返し、画面が `i18n::label`（列の `label`、無ければ訳の file の名、それも無ければ列の id）・`i18n::spacing`・`i18n::unaligned` で字にする。名の無い印「（無し）」（`NO_NAME`）は `/api/frame` の答えの値なので替えず、画面に出す所で `i18n::name` を通す。
- **引けない鍵**: 試験と手元（`debug_assertions`）では panic する。本番では鍵の字をそのまま出し、ブラウザの console に 1 度だけ書く。
- **試験** `crates/app/tests/locales.rs`: コードが引く鍵がどの file にも在る（抜け）・file の鍵をコードが引く（余り）・鍵を字で書いている・渡す変数の名と file の字の変数の名が同じ、を見る（コードを読んで `t(`・`t_args(` を拾う。字の外の `//` から後の注釈と、file の終わりの試験 `#[cfg(test)] mod tests` から後は見ない。`#[cfg(test)]` を、終わりの `mod tests` のほかに置くと試験が落ちる）。
- 英語の字は短く選ぶ（左の盤は幅 236・上の帯は高さ 40 で、言語で替えない）。複数形は Fluent の選びで書く。
- **試験** `crates/app/tests/english.rs`: 上の帯の切り替え・数え上げの複数形・名の無い印・英語の字のはみ出し（部品の枠が盤の幅・上の帯・中央の枚を越えない、1280 と 900 の窓で。上の帯は 880 から 640 も、狭い窓の言語の切り替えの詰め方は 720・640・450 も。空間は、上の行が折り返しても箱を描く枠が中央の枚に収まり、操作の字が名に重ならない。絞りの欄の薄字は、字の幅を量って欄の幅と比べる）。枠は Painter で描く字（空間の軸の端の名・「原点」・目盛り）を捉えないので、それは写しで目で見る（枠の内へ寄せる計算は `space.rs` の試験が見る）。英字は試験の font でも本番と同じ幅に量れる（日本語は試験の font に無く、量れない）。`tests/locales.rs` は、日本語でない言語の file にかな・漢字が無いことも見る。
- 言語を足す時: `i18n::Lang` に足し、`locales/<言語>.ftl` を足す（鍵と変数は `ja.ftl` と同じ。試験が突き合わせる）。`boot.js` の言語の決めと、起こせない時の字にも足す。
- 画面に出ない字（GPU の label・console の log）は、訳の file に入れない。

## ブラウザの試験

`e2e/` の試験（Playwright）は、データソースの代わり（`e2e/frame-stub.mjs`。受け渡しの frame を返す小さな server）と、同じ commit の hexascope を、それぞれが自分で取った port（`127.0.0.1:0`。取れた port は、起きた行の `listen=` から読む）で起こして、画面を Chromium で開く。ほかのサービスも DB も要らない。画面は canvas 1 枚（egui）で DOM を持たないので、見るのは `document.body` の `data-` の欄（[画面](ui.md) の「`data-` の欄」）・canvas の写しの色の数・console・HTTP の答え。canvas の中の部品（期間の選び・項目の選び・「読み直す」）は DOM から押せないので、期間と項目は、入口の URL の `#` の引数（[画面](ui.md) の「URL の引数」）で替える。絵の比べはしない。

要る道具は、Rust（上の「道具」）と、Node・pnpm（版は `e2e/.node-version` と `e2e/package.json` の `packageManager`）。

```sh
ci/build-web.sh                                    # 試験が開くのは、build した画面（代わりの物を埋め込んだ server では、初めの確かめ tests/ready.setup.ts で止まる）
cd e2e
pnpm install --frozen-lockfile                     # 初めに 1 度
pnpm exec playwright install --only-shell chromium # 初めに 1 度（Playwright の Chromium。版は lock の Playwright の版で決まる）
pnpm test
```

| 環境変数 | 中身 |
|---|---|
| `HEXASCOPE_E2E_SERVER` | 起こす hexascope-server の binary。無ければ、`cargo build --locked --bin hexascope-server` してから `target/debug/hexascope-server` を起こす |
| `HEXASCOPE_E2E_CHANNEL` | Playwright の Chromium の代わりに、その機械に入っているブラウザを使う時の名（`chrome` など） |

- **起こす物**（`e2e/playwright.config.ts`。port は、流すたびに空いた物を取る）: roster の docs の代わり（`e2e/docs-stub.mjs`。agent type の解説の JSON を `Access-Control-Allow-Origin: *` で返す）と、データソースの代わり（`e2e/frame-stub.mjs`）と、hexascope を 5 つ。試験が終われば、どれも止まる。動いているサービスには触らない。
- **データソースの代わり**（`e2e/frame-stub.mjs`。待ち受ける所は環境変数 `FRAME_STUB_LISTEN`。既定は `127.0.0.1:0`）は、道ごとにデータソースを 3 つ返す。知らない道・知らない表・読めない `from` と `to` は 404。
  - 道 `/records` と `/records-configured`（データソースの名は `records`）: 使用量の見本。表は 3 つ（`usage` が既定の表。`?table=events`・`?table=work`）。列と手がかり（表の一覧・初めの割り当て・図・結び `usage-events` と `usage-work`）は、AI の使用量の記録を持つデータソースが frame の口で返す形。`/records` は、用語の項も値からの link も解説の結びも持たない。`/records-configured` は、同じ行に、列の用語の項（`term`）と、課題の列（`key`）の値からの link（`links`）と、agent type の解説の結び（`hints.explain`）を足した形（これらは hexascope の設定でなく、データソースの frame が持つ）。
  - 道 `/`（名は `e2e`）: 既定の表は、使用量でない形の frame（CI の回）で、問いの窓の中の 5 行（4 点）。`?table=usage` は、課題（`entity: issue`）を持つ使用量の形の表。
  - 道 `/tracker`（名は `tracker`）: 課題の見積もりの表を返し、その手がかりの `joined` に、自分の表と `e2e` の `usage` の表の結び `issue-cost` を書く。
- **hexascope の 5 つ**: どれも `HEXASCOPE_SOURCES` の初め（既定のデータソース）が `records`。
  - `/records` に向けた物（データソースは 1 つ。多くの試験が開く）。
  - だれも待ち受けていない port（`127.0.0.1:1`）に向けた物（データソースに届かない時の画面を見る。`e2e/tests/unreachable.spec.ts`）。
  - `/records-configured` に向け、解説の JSON の URL（`HEXASCOPE_AGENT_DOCS_URL`）に docs の代わりを設定した物（`e2e/tests/docs.spec.ts`・`e2e/tests/terms.spec.ts`・`e2e/tests/links.spec.ts`。用語集と link の行き先は起こさない。画面は link を出すだけ）。
  - `records` に続けて `e2e` を書いた物（`HEXASCOPE_SOURCES=records=…/records,e2e=…/`。前の名 `HEXASCOPE_SOURCE_ALIASES=e2e-old=e2e` も書く。`e2e/tests/sources.spec.ts`）。
  - `records` に続けて `e2e` と `tracker` を書いた物（データソースをまたぐ結びを見る。`e2e/tests/joins.spec.ts`）。
- **見本の行**（`e2e/frame-stub.mjs` の `records`。起きた時の「今」から 1 度だけ決める。初めの確かめ `e2e/tests/ready.setup.ts` が、ほかの試験より先に、数える形かを見る）: セッションは 3 つ（役割と課題の在る `se.1`・`tpm.1` と、どちらも無い `other.1`）、モデルは 2 つ、行は 8 つ。6 行は 2 時間前の時（UTC）の内（うち 2 行は、同じセッション・同じ 10 分の枠・同じモデル・同じ agent type で、画面で 1 点にまとまる）、1 行は 10 日前、1 行は 40 日前。だから画面の数は、直近 7 日が 6 行・5 点、31 日が 7 行・6 点、90 日が 8 行・7 点。
- **console と CSP**: どの試験も、console の誤り（error）・script の例外・CSP の違反（`securitypolicyviolation`）を集め、1 つも無いことを見る。警告（egui の `Canvas2D … willReadFrequently` や、software で描く時の知らせ）は数えない。データソースに届かない時の試験だけは、ブラウザが書く「502 の答え」の 1 行を許す。
- **描く道**: 画面は wgpu で描き、WebGPU が使えなければ WebGL2 に替わる。headless の Chromium は WebGPU の adapter を持たない（macOS で流した時は、console に `No available adapters.` と出て、WebGL2 の software の描き手になった）。CI の Linux でも同じ見込みで、この試験が見るのは WebGL2 の道。WebGPU の道は、この試験では見ない。
- やり直し（retry）はしない。試験は 1 本ずつ順に流す。落ちた時の写しと記録は `e2e/test-results/`（CI では `e2e/playwright-report/` と一緒に artifact `e2e-report`）。Node の依存の弱点は、CI の job `advisories` が `pnpm audit` で見る（手元では `cd e2e && pnpm audit`）。

## image を作って確かめる

出す image は、release の workflow が作る（[release を出す](release.md)）。PR では、CI の job `image` が同じ `Containerfile` で作り、同じ確かめを流す。手元で同じことをする時:

```sh
docker build --provenance=false --sbom=false -t hexascope:dev -f Containerfile .
ci/check-image.sh hexascope:dev     # 中身の一覧・設定・秘密の走査
ci/smoke-image.sh hexascope:dev     # 空の image の中で起こし、データソースの代わり（e2e/frame-stub.mjs）を相手に見る
ci/scan-binary.sh <binary>           # binary の中の字だけを見る（image は要らない）
```

- `Containerfile` の build の段は、`ci/build-web.sh` で画面を WebAssembly にしてから、それを埋め込んだ server を build する（`cargo build --release --locked -p hexascope`）。build の段の image（`rust:<版>-alpine`）の Rust は rustup で入れた物で、wasm の target（`wasm32-unknown-unknown`）は `rustup target add` で足す。足す道具は `musl-dev`・`bash`・`curl`（`ci/build-web.sh` が使う `tar`・`gzip`・`sha256sum`・`awk` は、alpine に初めから在る）。build の段の image の版は `rust-toolchain.toml` と合わせ、digest で固める。
- **build には memory が要る**: 画面（egui・wgpu）の wasm と、server の release の build（LTO）を、cache 無しで初めから流す。memory の小さい builder（2 GiB ほど）では、compile の途中で空回りして進まなくなった（1 時間を超えて、出力が止まったまま）。手元で作るなら、memory の大きい builder で流す。CI の runner では通る。
- build の中に入るのは、`.dockerignore` が名指した物だけ。`crates/server/web/`（手元で build した画面）は入れず、image の中で作り直す。
- script は `docker` の命令を呼ぶ（CI の機械に在る物）。`ci/check-image.sh` は、GNU の `find`・`tar` と bash 4（`mapfile`）と `jq`・`strings`・`gitleaks` が要るので、Linux で流す。`ci/smoke-image.sh` は `jq`・`curl`・Node（データソースの代わりを起こす）が要る。
- `ci/smoke-image.sh` は、データソースの代わり（`e2e/frame-stub.mjs`）を container の外に起こし（port は `SMOKE_SOURCE_PORT`。既定 `18815`）、image を `HEXASCOPE_SOURCES=records=http://host.docker.internal:<port>/records` で起こす。container の名は `smoke-hexascope`、port は `127.0.0.1:18814`（`SMOKE_NAME`・`SMOKE_PORT` で替えられる）。終われば、どれも止めて消す。動いている hexascope の container には触らない。
- `ci/scan-binary.sh` を手元の build に掛けると、home の path が当たって落ちる（build した人の home の下の path が binary に入るため。だから、出す image は workflow だけが作る）。

## 試験を先に書く

どの PR も、先に試験だけの commit を作り、落ちることを見てから、通る実装を足す（castlist・pagetray・callboard と同じ決まり）。

1. 試験だけの commit（`test: … を先に書く（まだ落ちる）`）。型と関数の形は先に置き、build が通らないだけの落ち方にしない（「期待と違う」で落ちるようにする）。
2. 通るまでの最小の実装を、次の commit にする。そのあと形を整える（試験は替えない）。
3. PR の本文に「先に書いた試験」の節を置き、落ちた写しと通った写しを載せる。

試験の層:

| 層 | 中身 | 在り処 |
|---|---|---|
| 受け入れ | 本物の binary を空いた port で起こし、HTTP で叩く（起きる・設定の誤りで起きない（データソースが 1 つも無い・既定の名が一覧に無い）・待ち受けられなければ起きない・起きた時の行（データソースの名と既定の名）・前の版の設定を読まずに起き、読まないと知らせる・守りが断った要求を記録に残す・止める合図で終わる） | `crates/server/tests/server.rs` |
| 道筋 | データソースの代わりに、決めた答えを返す偽の server を process の中に立て、Router を直に呼ぶ。偽の server が受けた要求（method・path・引数・header）も見る | `crates/server/tests/` の `guard.rs`（守りの層・無い道）・`health.rs`・`web.rs`（画面を配る道: 型・`ETag` と 304・gzip・`HEAD`・入口の HTML に inline の script と style が無い。build した画面でも代わりの物でも通り、`HEXASCOPE_EXPECT_WEB=built` を付けると、build した物であることも見る。CI の job `web`）・`frame.rs`（frame の道の入口: 引数の誤りと 366 日を超える期間の 400・答えの header・前の道 `/api/rows` が無い・時間切れ。既定のデータソースで見る）・`sources.rs`（データソース: `/api/sources` の形（書いた順の名・既定の名 `default`・読めた frame の題 `title` と表の一覧 `tables`・前の名 `aliases`）・`source` の無い問いが既定のデータソースへ回る・中継で引数が届き本文がそのまま返る・`Host` はデータソースの host のまま（書けばその字）・形の悪い答え・答えの型・問いと合わない答え（データソースの名・期間・表）・期限・データソースみなで 1 つの並び・大きすぎる答え・データソースが 4xx で断った時（`errors.source.refused`）・知らないデータソースの名・データソースが落ちている時）・`source_pages.rs`（データソースの頁を辿る: 列ごとに継ぐ・続きの頁の確かめ・行と頁と継いだ大きさの上限と期限で止める印・流し終えるまで次を読まない・並んで待った問いの 503）・`config.rs`（`/api/config` の形と CSP・前の版で外した設定の名と道が無いこと）・`licenses.rs`（許しの文の道）・`nowhere.rs`（試験の道具の「だれも待っていない所」が使えるか）（道具は `crates/server/tests/common/`） |
| 単体 | 外に触らない純な関数（設定の読み方 `crates/server/src/config.rs`・受け渡しの frame を読んで確かめる・書く `crates/core/src/frame.rs`・frame の行を束ねて点にする `crates/core/src/points.rs`・表を鍵で束ねてから結ぶ `crates/core/src/join.rs`・項目 `crates/core/src/dim.rs`・行のまとめと写し `crates/core/src/view.rs`・3D の空間 `crates/core/src/space.rs`・画面の描かない状態と URL の `#` の引数の読み方 `crates/app/src/state.rs`・`ETag` `crates/server/src/web.rs`）と、データソースを読む順の並び（`crates/server/src/rows.rs`） | 各 file の `#[cfg(test)]` |
| 画面 | 画面（`App`）を egui_kittest の枠に載せ、部品を名で引いて見る（項目の選び替え・行が 0・届かない時・途中までの帯・期間・10 分おきの読み直し・「読み直す」・散布図と空間の切り替えと画面ごとの割り当て・空間の目（引く・輪・2 度押し）とその決まり・押した点の盤と鍵で持つ選び）。空間の点は、画面が最後に描いた位置（`App::spot`）を指で押す。HTTP は使わず、読めた答え・読めなかった訳・今の時刻を、試験が画面に渡す。絵の比べはしない。日本語の字は試験の font に無いので、描けない字を許して流す（`allow_missing_glyphs`）。入力の部品に名が無ければ、egui_kittest が誤りにする | `crates/app/tests/screen.rs` |
| ブラウザ | データソースの代わり（`e2e/frame-stub.mjs`）と、同じ commit の hexascope（build した画面を埋め込んだ物）を、それぞれが自分で取った port（`127.0.0.1:0`）で起こし、Chromium で開く。`data-` の欄（状態・行と点の数・割り当て・途中までの印）・console の誤りと CSP の違反が 0・canvas が窓の幅と、下の licenses の link の行（高さ 18）を除いた高さで 1 色でない・licenses の link が canvas の下の行に在って重ならない（散布図と空間・2 つの窓の大きさ）・wasm の型と CSP と gzip・データソースに届かない時の `error`・URL の `#` の引数（期間と画面と項目）・空間の画面の印（`data-view`・`data-z`・`data-renderer`）を見る | `e2e/`（Playwright。CI の job `e2e`。Node の依存の弱点は job `advisories` の `pnpm audit`） |
| image | 空の image の中で起き、埋め込んだ画面が build した物（`/healthz` の `web` が `built`・wasm が本物）で、container の外のデータソースの代わりに届いて `/api/sources` と `/api/frame` が答え、データソースの代わりを止めると 502 を返し、断るべき物を断り、止める合図で終わって起こし直せる | `ci/smoke-image.sh <image>`（CI の job `image`） |
| memory の測り | 偽のデータソースに向けて、本物の binary の `/api/frame` を呼び、memory の山（peak RSS）を出す（答えの上限ちょうどの frame を続けて中継した時と、頁を上限まで辿った時）。CI では流さない（`#[ignore]`） | `crates/server/tests/rows_memory.rs` |
| release の版 | tag と `Cargo.toml` の版・`CHANGELOG.md` の節の突き合わせを、通る形と落ちる形で打つ | `ci/test-check-release-version.sh`（CI の job `test`） |

## 待たせない書き方

並列に来る問い合わせを、互いに待たせない。

- handler はみな `async`。tokio の糸を塞ぐ呼び出し（`std::thread::sleep`・`std::fs` の読み書き・同期の `TcpStream::connect` など）は、`clippy.toml` の `disallowed-methods` で断る（`cargo clippy` が誤りにする）。
- 鍵を握ったままの `await`（`clippy::await_holding_lock`）も誤りにする。
- 試験の道具のうち同期で書く物（`crates/server/tests/server.rs`・`rows_memory.rs`）は、その file の頭で `disallowed_methods` の断りを外している。`crates/server/src/` では外さない。
- データソースを待つ長さは、自分の時間切れより短くする: 読む全体（並んで待つ間も数える）は `SOURCE_BUDGET`（15 秒）で、`/api/frame` の時間切れ `ROWS_TIMEOUT`（20 秒）より短い。時間切れは道ごとに決める（`guard::Timeouts`。`/api/frame` のほかは `REQUEST_TIMEOUT` の 5 秒）。
- データソースを読むのは、データソースみなで 1 度に 1 つ（`crates/server/src/rows.rs` の `Queue`。待てるのは `SOURCE_MAX_WAITING` の 8 つまで）。大きな答えを同時にいくつも持たない（memory を抑える）。
