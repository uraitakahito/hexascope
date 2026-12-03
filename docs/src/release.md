# release を出す

image は public で、だれでも取って中を見られる。**出すのは release の workflow（`.github/workflows/release.yml`）だけ**で、手元から `push` しない（手元の build には、commit していない file と、自分の home の path が入りうる）。hexascope に CLI は無いので、release に付ける file も無い。

1. `Cargo.toml` の `[workspace.package]` の `version` を上げ（`Cargo.lock` の `hexascope`・`hexascope-app`・`hexascope-core` の版も替わる）、`CHANGELOG.md` に `## <version>` の節を足し、`README.md` の「v<版> を出した」の字を替える PR を merge する（tag は打ち直さないので、tag の前に替える）。節には、呼ぶ先（castlist）の要る版を書く。
2. main のその commit に tag を打って push する: `git tag v<version>` を打ち、別の回に `roster push --tag v<version>` で push する（roster の担当は素の `git push` を打たない。`roster push --tag` は tag の commit が origin の main に在る時だけ push する）。roster を使わない時は、`git tag v<version>` の後に `git push origin v<version>`。
3. workflow の `check`（書き込みの権限が無い）が、tag が `Cargo.toml` の初めの `version = "…"` と合い CHANGELOG.md にその節があるか（`ci/check-release-version.sh`）・tag が main の上にあるか・image の中身の一覧・設定・秘密の走査（下の「image に入る物」）・動くか（`ci/smoke-image.sh`）を見る。**1 つでも落ちれば、`push` は動かず、image は出ない。**
4. `push`（`packages: write` と、release を書くための `contents: write`）が、確かめたその image（作り直さない）を `ghcr.io/uraitakahito/hexascope:v<version>` に置き、release に digest と中身の一覧を書く。同じ tag がもう ghcr.io にあれば置かない。
5. release の中身の一覧が「`hexascope-server` と `licenses`（file 6 つ。下の「image に入る物」）だけ」であることを見る（この時、image はもう public。違っていたら、すぐ下の「機微な物が出てしまった時」をする）。
6. 同じ tag の push で、docs の workflow（`.github/workflows/docs.yml`）が本を GitHub Pages（https://uraitakahito.github.io/hexascope/）に出す。出たのを見る。
7. roster で、`.hexascope-version` を新しい版にする PR を出す（DevOps Engineer 担当が、この版で起こす。roster の docs の「開発」）。
8. DevOps Engineer 担当に、[動かす](run.md) の「版を上げる」を頼む（roster では `roster ask devops`）。castlist の版も上げる release なら、先に castlist を上げてから hexascope を上げる（新しい操作を呼ぶ hexascope を、古い castlist に向けると、`/api/rows` が 502 になる）。

- 出した tag は打ち直さない（digest が変わり、書き留めた値と合わなくなる）。直す時は、次の版を出す。
- **rc**: tag に `-rc.` の付く物（`v<版>-rc.<n>`。`Cargo.toml` の版も `CHANGELOG.md` の節も `<版>-rc.<n>`）は、GitHub の pre-release にする。作り方と確かめは、ほかの tag と同じ。
- image は `Containerfile` で作る（build の段で、画面を WebAssembly にし（`ci/build-web.sh`）、それを埋め込んだ server の crate `crates/server`（package `hexascope`）の binary `hexascope-server` を作って、`/hexascope-server` に置く）。確かめは `ci/smoke-image.sh <image>`。
- **戻す時**: 前の版の image で起こし直すだけ（data を持たないので、戻す物は無い）。roster の `.hexascope-version` を先に戻す（新しい版のままだと、次に起こし直す時に、また新しい版で起こしてしまう）。0.4.0 以前（前の名 usagescope の版）へ戻す時は、[動かす](run.md) の「戻す」の、前の名で起こす手順による。
- **機微な物が出てしまった時**: GitHub の package の画面で、その版を消す。秘密なら、すぐ替える（消しても、pull した人の手元には残る前提で動く）。直して次の版を出し、`ci/` の決まりに、同じ物を止める形を足す。
- **置いた時から public**: この repo は public で、image に repo を指す label を付けて置くので、package は初めの release から、だれでも pull できる見込み（castlist・pagetray・callboard はそうだった）。人が見られるのは、tag を打つ前だけ。だから、3 の確かめを push の前に置いてあり、決まりを緩める PR（`ci/` の file・`.dockerignore`・`Containerfile`）は、よく見てから merge する。

## GitHub の側で 1 度だけ要る設定

初めの release の前に、repo の設定を見る（workflow の file だけでは決まらない物）。

| 設定 | 所 | 無いと |
|---|---|---|
| GitHub Pages を GitHub Actions から出す | Settings → Pages → Build and deployment → Source を「GitHub Actions」に | docs の workflow の job `deploy` が落ち、本が出ない |
| `github-pages` の環境に、tag `v*` からの deploy を許す | Settings → Environments → `github-pages` → Deployment branches and tags に、tag の決まり `v*` を足す（初めは main の branch だけが許されている） | tag の push で動いた job `deploy` が、環境の決まりで断られる（main からの手動の起動は通る） |
| ghcr.io の package が公開か | 初めの release の後に、repo の Packages → `hexascope` → Package settings の visibility を見る（上の「置いた時から public」の見込みどおりか）。private なら public に替える | `container image pull` が、login の無い機械で断られる |

- release の workflow が要る権限（`packages: write`・`contents: write`）は、workflow の file が job ごとに書いている。repo の設定で足す物は無い。
- main を守る ruleset に必須の check を足す時は、CI の job の名（`test`・`web`・`e2e`・`model`・`image`・`docs`）で選ぶ。

## image に入る物

image は外に出す物なので、入ってよい物を決めてあり、CI（job `image` と release の `check`。どちらも `ci/check-image.sh`）が毎回確かめる。1 つでも違えば落ちる。

| 見る物 | 決まり | 書いてある所 |
|---|---|---|
| build の中に入る物 | 名指した source と、画面を build する script だけ（履歴・CI の設定・ブラウザの試験・手元で build した画面・手元の file は入れない） | `.dockerignore` |
| image の file | binary 1 つ（`hexascope-server`）と、許しの文の `/licenses`（file 6 つ）だけ。layer は 2 枚 | `ci/image-contents.txt` |
| 許しの文（`/licenses`） | 第三者の crate の一覧（server の `hexascope-server.third-party.txt` と、画面の wasm の `hexascope-web.third-party.txt`。cargo-about が build の段で `Cargo.lock` から作る）・Rust の std とその依存の `rust-std-COPYRIGHT.html`（toolchain の `COPYRIGHT-library.html`）・static に入る musl libc の `musl-COPYRIGHT`・LICENSE の file も authors も持たない crate の著作権の行の `third-party-holders.txt`・hexascope の `hexascope-LICENSE`。型どおりの文の crate が、みな authors か著作権の行を持つ。画面の一覧と std の HTML は、server が `/licenses/` の道で browser にも返す（[画面](ui.md) の「配る file と CSP」） | `about.toml`・`about.hbs`・`licenses/`・`ci/check-licenses.sh` |
| 設定 | 環境変数は待ち受けの 1 つだけ（聞く先は、動かす時に渡す）。label は `org.opencontainers.image.source`・`version`・`revision` だけ。開ける port は 8080 だけ | `ci/check-image.sh` の頭 |
| binary の中の字 | home の path・mail の形・秘密の鍵や token の頭が無い。gitleaks も掛ける（source にも）。埋め込んだ画面（wasm）の中の字も、binary の字として一緒に見る | `ci/scan-binary.sh`・`ci/strings-deny.txt`・`ci/strings-allow.txt` |
| 動くか | 空の image の中で起き、`/healthz` の `web` が `built`（埋め込んだ画面が build した物）で、画面の wasm が本物（型・頭の印・1 MB より大きい）で、入口の HTML に CSP が付き、外の Host と browser からの書き込みを断り（断る答えは restJson1 の形）、画面と一緒に配る物の許しの文が `/licenses/` で読めて（決めた名のほかは 404）、`/api/config` が設定（解説の JSON の URL。ここでは `null`・four-keys の有無は `false`・callboard の link の頭は既定）を返し、four-keys に聞く先を設定しないので `/api/four-keys` が 404（`NotFound`）で、出した版の castlist の image に名で届いて `/api/rows` が 200 を返し、止める合図で終わって起こし直せ、castlist を止めると 502 を返す。four-keys に聞く先を設定した 2 つ目の hexascope（出した版の four-keys の image を同じ network に起こす）では、`/api/config` の `fourKeys` が `true` で、four-keys に名で届いて `/api/four-keys` が 200（`no-store` の JSON。`changes`・`weeks` の配列）を返し、起きた行に `four_keys=` が出て、four-keys を止めると 502（`BadGateway`）を返す | `ci/smoke-image.sh <image>` |

- binary には、画面（入口の HTML・style・起こす script・tab の印と、build した `hexascope.js`・`hexascope_bg.wasm`）が埋め込まれる。wasm には、egui の持つ font が入る。Node と Playwright（ブラウザの試験）は入らない。
- 画面を build しないで作った binary には、代わりの物が埋め込まれる（`/healthz` の `web` が `placeholder`）。`Containerfile` は、server の build の前に `ci/build-web.sh` を流し、`ci/smoke-image.sh` が `built` であることを見るので、代わりの物を出す image は release に通らない。
- build の段は、wasm-bindgen の CLI を GitHub の release から取る（`ci/build-web.sh` が、版と target ごとの digest を固め、合わなければ使わない）。build の段の物は、出す image には入らない（入るのは binary 1 つと `/licenses`）。
- 許しの文の一覧は、build の段で `cargo about generate --frozen --fail` が作る（cargo-about は release の binary を digest で確かめて取る）。許しの式を読めない crate・`about.toml` の clarify の checksum と違う file があれば、build が落ちる。`ci/check-licenses.sh` が落ちたら、その crate の LICENSE の file が crate の中に在れば `about.toml` に clarify を足し、無ければ upstream の LICENSE の著作権の行を `licenses/third-party-holders.txt` に足す。`deny.toml` に許しを足したら、`about.toml` の `accepted` にも足す。
- static に入る musl libc は、Rust の self-contained の musl（Rust の版で決まる。Rust の source の `src/ci/docker/scripts/musl.sh` の `MUSL=`。今は 1.2.5）で、build の段の image（Alpine）の musl は link されない。Rust の版（`rust-toolchain.toml` と build の段の image）を替える時は、その版の `musl.sh` を見るか、build の段で `cargo rustc --release --locked … -- --print link-args` を 1 度流して `crt1.o`・`-lc` が `…/lib/self-contained/` から来るのを見て、版が替わっていれば `licenses/musl-COPYRIGHT` をその版の COPYRIGHT に替える。
- build に秘密は要らない。`Containerfile` に `ARG` を書かず、`--build-arg`・`--secret` を使わない。label は、release の workflow が `--label` で付ける 3 つだけ。
- 出どころの記録（provenance・SBOM）は付けない。付ける時は、中身を見てから。
- release の workflow は、確かめる job（書き込みの権限が無い）と、置く job（`packages: write`・`contents: write`）に分かれている。置く job は、確かめた image の file を受け取り、checksum を見てから、そのまま置く。
- 決まりを変える時（file を足す・通す字を足す）は、PR で見える形で上の file を直す。
