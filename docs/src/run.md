# 動かす

Apple Container（`container` CLI）で、release の image を動かす。host（hexascope を動かす機械）の `127.0.0.1` だけに出し、LAN にもインターネットにも開かない。

| 物 | 値 |
|---|---|
| image | `ghcr.io/uraitakahito/hexascope:v<version>`（release に digest がある。arm64） |
| container | `hexascope`（`127.0.0.1:8804` → 中の 8080。メモリは Apple Container の下限の 200 MiB、CPU は 1） |
| URL | host のブラウザから `http://127.0.0.1:8804/`（画面） |
| data | 無い（DB も volume も持たない） |
| 記録 | `container logs hexascope`（stdout だけ。起きた時の行・止める合図・castlist や外のデータソースに聞けなかった時の行・守りが断った要求の行・castlist を読み終えた時の行（`castlist を読んだ`。表・頁の数・行の数・長さ。[概要](index.md) の「castlist を読んだ記録」）。ほかの問い合わせごとの行は出さない） |

## 設定

環境変数で渡す。起きる時に 1 度読み、形が違えば、訳を出して起きない。

| 名 | 中身 | 既定 |
|---|---|---|
| `HEXASCOPE_LISTEN` | 待ち受ける所 | `0.0.0.0:8080`（image の既定のままでよい） |
| `HEXASCOPE_CASTLIST_URL` | castlist に聞く先（組み込みの castlist の翻訳が読む） | 無い（要る。`HEXASCOPE_SOURCES` に名 `castlist` を書けば、要らない） |
| `HEXASCOPE_AGENT_DOCS_URL` | agent type の解説の JSON（roster の docs の `agents.json`）の URL。画面（ブラウザ）が直に読む | 無い（解説を出さない） |
| `HEXASCOPE_CASTLIST_GLOSSARY_URL` | castlist の列を説明する用語集の道具（OpenMetadata）の URL（`http(s)://<host>[:<port>]`。例 8804 では `http://127.0.0.1:8808`）。castlist の翻訳が、列の `term` を `<URL>/glossary/<項>` で書き、画面の項目の ℹ と右の盤に用語集への link が出る。読むのは見る人のブラウザ（link を開く時）で、server も画面も先を読まない | 無い（`term` を書かない） |
| `HEXASCOPE_CASTLIST_LINKS` | castlist の列の値からの link（列の id → 受け渡しの `links` の項の配列、の JSON の object。例 `{"key":[{"url":"https://tracker.example/tasks/{key}","label":{"ja":"課題の記録","en":"Task history"}}]}`）。castlist の翻訳が、その列を持つ表の frame の列に `links` を書き、選んだ点の右の盤の、その項目の値の下に link が出る。読むのは見る人のブラウザ（link を開く時）で、server も画面も先を読まない。形が違えば起きない | 無い（`links` を書かない） |
| `HEXASCOPE_SOURCES` | 外のデータソース（受け渡しの frame をそのまま返す物）の一覧。`名=http://<host>:<port>/<path>` を `,` で並べる（例 `ci-runs=http://ci-frames.box:8080/frames/ci,deploys=http://deploys.box:9000`）。server が読み、`/api/frame?source=<名>` で中継する。名 `castlist` を書くと、castlist も外のデータソースとして読む（下の「castlist を外のデータソースとして読む」） | 無い（データソースは castlist だけ） |
| `HEXASCOPE_SOURCE_HOSTS` | 外のデータソースに送る `Host` の字。`名=<host>[:<port>]` を `,` で並べる（例 `request-intervals=127.0.0.1`）。名は `HEXASCOPE_SOURCES` に在る物。`Host` で名を確かめる先（castlist の frame の口など）に、その先が受ける字を書く。つなぐ先は替えない | 無い（聞く先の `<host>:<port>` のまま送る） |
| `HEXASCOPE_SOURCE_ALIASES` | 外のデータソースの前の名（別名）。`前の名=今の名` を `,` で並べる（例 `castlist-cache=request-intervals`）。今の名は `HEXASCOPE_SOURCES` に在る物。データソースの名を替えた後も、前の名を書いた URL（`#source=<前の名>`）を画面が今の名で開く。server は前の名で中継しない（`/api/frame?source=<前の名>` は 404） | 無い（別名は無い） |

- 聞く先は `http://<host>:<port>` の形だけを受ける（path・`https://` は受けない）。
- hexascope は container の中から聞くので、聞く先は同じ network の container の名で書く（container の中の `127.0.0.1` は container 自身で、host の port には届かない）。
- castlist へは、つなぐ先に関わらず `Host: 127.0.0.1` で送る（castlist は、`Host` が `127.0.0.1`・`localhost` でない要求を断る）。castlist には `GET` しか送らない。
- 解説の JSON の URL は `https://<host>[:<port>]/<path>` の形だけ（字の決まりは [開発](development.md) の設定の表）。
- 外のデータソースの決まり（違えば、訳を出して起きない）:
  - 名は英小文字・数字・`-` だけで、英小文字か数字で始まる（frame の `source.name` と同じ決まり）。同じ名を 2 度書かない。名 `castlist` は、castlist を外のデータソースとして読む時にだけ書く（下の「castlist を外のデータソースとして読む」）。
  - 聞く先は `http://<host>:<port>` に道を付けた形（道は無くてよく、無ければ `/`。英数字と `/`・`-`・`_`・`.`・`~` だけで、段に `.`・`..`・空（`//`）を置かない。後ろの `/` 1 つはよい）。`https://`・port の無い形・`?`（引数）・`#`・利用者の名（`user@`）は受けない。
  - 項の間に空白を入れない。末尾の `,` も誤り。
  - `HEXASCOPE_SOURCE_HOSTS` の名は `HEXASCOPE_SOURCES` に在る物だけで、同じ名を 2 度書かない。host は英数字と `.`・`-` だけで、port は書かなくてよい（書くなら 1〜65535）。項の間の空白と末尾の `,` は、同じく誤り。
  - `HEXASCOPE_SOURCE_ALIASES` の名は、前の名も今の名も、データソースの名と同じ字の決まり（英小文字・数字・`-` だけで、英小文字か数字で始まる）。今の名は `HEXASCOPE_SOURCES` に在る物だけ。前の名は、`HEXASCOPE_SOURCES` に在る名と `castlist` を使えず、同じ前の名を 2 度書かない。空の値は、別名が無いのと同じ。項の間の空白と末尾の `,` は、同じく誤り。
- **castlist を外のデータソースとして読む**: castlist 5.1.0 からは、castlist が自分で frame を返す（`GET /api/frames/usage`）。`HEXASCOPE_SOURCES` に名 `castlist` を書くと（例 `castlist=http://castlist.box:8080/api/frames/usage`）、`source` の無い問いと `source=castlist` の問いを、組み込みの翻訳でなく、書いた先に中継する（`table`・`next` も渡す）。castlist は `Host` で名を確かめるので、`HEXASCOPE_SOURCE_HOSTS` に `castlist=127.0.0.1` も書く。その時、`HEXASCOPE_CASTLIST_URL` は書かなくてよく（書いても、組み込みの翻訳は castlist の問いに使わない）、`HEXASCOPE_CASTLIST_GLOSSARY_URL`・`HEXASCOPE_CASTLIST_LINKS` は効かない（用語集と link は、castlist の側の設定で castlist が frame に書く）。agent type の解説の結びも castlist が frame に書くので、castlist の `CASTLIST_FRAME_AGENT_DOCS_URL` は、`HEXASCOPE_AGENT_DOCS_URL` と同じ字にする（違えば、画面は frame の結びを捨てる）。`/api/sources` の castlist の項の `kind` は `external` になり、表の一覧と題は、ほかの外のデータソースと同じく、読めた frame から覚える（初めの frame が届くまで、画面は castlist の表の一覧を知らない）。名を書かなければ、今までどおり組み込みの翻訳が読む（戻す時は、名 `castlist` の項を消して起こし直す）。
- 外のデータソースへも container の中から聞くので、castlist と同じく、同じ network の container の名で書く。`Host` は、`HEXASCOPE_SOURCE_HOSTS` に書いた字で送る。書かなければ、聞く先の `<host>:<port>` のまま送る（castlist の翻訳のように、つなぐ先に関わらず `127.0.0.1` に替えはしない）。外のデータソースにも `GET` しか送らない。
- 外のデータソースの聞く先は画面に出さない（`/api/sources` は名と種類と、読めた frame の題と、前の名だけ）。画面は外のデータソースを直に読まないので、CSP も変わらない。
- 外のデータソースは、外のデータソースみなで 1 度に 1 つずつ読む（並んで待てるのは 8 つまで。castlist の翻訳の並びとは別）。データソースの答えは、頁 1 つが 4 MiB まで（越えれば 502）、頁を継いだ全体が 24 MiB まで（越える前に止め、「途中まで」で返す。継いだ答えは、画面へ流し終えるまで次の問いを読み始めない）。データソースをいくつ書いても、server が同時に持つ外のデータソースの答えは 1 つ分なので、container の memory（200 MiB）は替えなくてよい（[概要](index.md) の「外のデータソース」）。
- 0.16.x まで読んだ `HEXASCOPE_FOUR_KEYS_URL`・`HEXASCOPE_CALLBOARD_LINK_URL` は読まない（書いたままの起こし方の行でも起きる。消してよい）。

## 起こす

```sh
container image pull ghcr.io/uraitakahito/hexascope:v<version>
container run -d --name hexascope -p 127.0.0.1:8804:8080 -m 200M -c 1 -e HEXASCOPE_CASTLIST_URL=http://castlist.box:8080 -e HEXASCOPE_AGENT_DOCS_URL=https://uraitakahito.github.io/roster/agents.json -e HEXASCOPE_CASTLIST_GLOSSARY_URL=http://127.0.0.1:8808 ghcr.io/uraitakahito/hexascope:v<version>
```

外のデータソースも見せる時は、`-e HEXASCOPE_SOURCES=…` を足す（例 `-e HEXASCOPE_SOURCES=ci-runs=http://ci-frames.box:8080/frames/ci`。データソースの作り方は [データソースを作る](sources.md)）。書かなければ、データソースは castlist だけ（今までと同じ）。`Host` が `127.0.0.1`・`localhost` でない要求を断るデータソース（castlist の frame の口など）には、`-e HEXASCOPE_SOURCE_HOSTS=<名>=127.0.0.1` も足す（例 `-e HEXASCOPE_SOURCES=request-intervals=http://castlist.box:8080/api/frames/request-intervals -e HEXASCOPE_SOURCE_HOSTS=request-intervals=127.0.0.1`。castlist 4.0.0 で、この frame の口の名は `cache-gaps` から `request-intervals` に替わり、前の道は 404 になった。前の名で書いた URL を開けるようにするなら、`-e HEXASCOPE_SOURCE_ALIASES=castlist-cache=request-intervals` も足す）。

- castlist は container の名 `castlist.box` で届く（既定の network では、Apple Container の DNS が domain `box` の名を答える。domain の付かない名では届かない）。
- `HEXASCOPE_CASTLIST_GLOSSARY_URL` は、用語集の道具（OpenMetadata）の口。開くのは見る人のブラウザなので、host の口（`127.0.0.1:8808`）で書く（container の名ではない）。OpenMetadata が起きていない機械では書かない（書くと、開けない link が出る）。
- `HEXASCOPE_CASTLIST_LINKS` は、値から、その値の記録の画面（課題のやりとりなど）へ結ぶ link の型。開くのは見る人のブラウザなので、型の host は host の口で書く（container の名ではない）。値は JSON なので、起こす行では `'…'` で囲む（`-e 'HEXASCOPE_CASTLIST_LINKS={"key":[…]}'`）。行き先の画面が起きていない機械では書かない（書くと、開けない link が出る）。
- `HEXASCOPE_AGENT_DOCS_URL` は、agent type の解説（roster の docs の `agents.json`）。読むのは画面（ブラウザ）で、container は読まない（[画面](ui.md) の「agent type の解説」）。書かなければ、解説を出さないだけで、ほかは同じ（0.15.0 から）。
- **castlist は 4.1.0 から**（答えのセッションを、4.1.0 で足した新しい名の欄 `sessionId`・`sessionName`・`sessions` で読む。0.29.x までは 2.5.0 から）。4.1.0 より古い castlist に向けると、hexascope は起きるが、castlist の表の `/api/frame` はどれも 502 になり、画面は「castlist に届きません」と出す。

> [!WARNING]
> `-p` には必ず `127.0.0.1:` を書く。`-p 8804:8080` と書くと LAN に開く。

## 止める・起こし直す

```sh
container stop hexascope
container start hexascope
```

- host の機械を起こし直すと止まったままになる。`container system start` の後に `container start hexascope` を打ち、「確かめる」をする。castlist より先に起こしてもよい（castlist が答えなくても起き、画面は「castlist に届きません」と出す。castlist が起きた後に「読み直す」（初めて開いた画面なら「もう 1 度」）を押すか、10 分おきの読み直しを待てば、行が出る）。

## 版を上げる

新しい版は、GitHub の [release](https://github.com/uraitakahito/hexascope/releases) に出る（README にも「v<版> を出した」と書く）。data を持たないので、写しも移行も要らない。止めてから起こすまでの間は、画面が開けない。

1. 今の版を見る: `curl -s http://127.0.0.1:8804/healthz` の `version`。
2. [CHANGELOG.md](https://github.com/uraitakahito/hexascope/blob/main/CHANGELOG.md) の、今の版より後から上げる版までの節を読む。各節の「動かし方」の行に、その版に上げる時に替える物（image・設定（環境変数）・container の名・口）を書いてある（節の頭の 1 文にも、castlist の要る版と、前と同じ物を書いてある）。替える物があれば、6 の命令をそれに合わせる。
3. castlist が、上げる版の要る版より古ければ、先に castlist を上げる（古い castlist に向けると、hexascope は起きるが `/api/frame` が 502 になる）。
4. image を取り、digest を見る:

   ```sh
   container image pull ghcr.io/uraitakahito/hexascope:v<version>
   container image inspect ghcr.io/uraitakahito/hexascope:v<version> | grep -o '"digest" *: *"sha256:[0-9a-f]*"'   # release の digest がこの中にあるか
   ```

   release の digest は、`container image inspect` の `variants` の中の `digest` に出る（`container image list` に出る digest は、Apple Container が付ける別の値）。無ければ、起こさない。
5. 止めて消す:

   ```sh
   container stop hexascope
   container delete hexascope
   ```

6. 新しい版で、「起こす」の `container run` を打つ（版のほかは同じ）。
7. 「確かめる」の 1〜6 をする。2 の `version` が上げた版なら、上がっている。
8. 開いたままのブラウザの画面を読み込み直す（画面の file は `ETag` で確かめるので、読み込み直せば新しい版になる）。

0.4.0 以前（前の名 usagescope）から上げる時は、5 を前の名で打ち（`container stop usagescope`・`container delete usagescope`）、6 は今の「起こす」のとおり、名 `hexascope` と設定 `HEXASCOPE_CASTLIST_URL` で起こす（0.5.0 で、image・設定・container の名を替えた。host の口は同じ。CHANGELOG の 0.5.0）。

## 戻す

前の版で、「版を上げる」の 4〜8 をする（data を持たないので、戻す物は無い）。6 の「新しい版」と 7 の「上げた版」は、戻す先の版と読む。

0.5.0 から 0.4.0 以前へ戻す時は、前の名で起こす: image は `ghcr.io/uraitakahito/usagescope:v<version>`（package を消した後は、手元の image の倉にある物。`container image ls` で見る）、設定は `USAGESCOPE_CASTLIST_URL`、container の名は `usagescope`。

## 確かめる

1. `container list` で `hexascope` が `running`。
2. `curl -s http://127.0.0.1:8804/healthz` が `{"status":"ok","version":"<version>","now":"…","web":"built"}` の中身を返す（`version` が起こした版。**`web` が `built`**: 埋め込んだ画面が build した物。`placeholder` なら、画面の入っていない image）。これは hexascope 自身が生きているかで、castlist には聞かない。
3. `lsof -nP -iTCP:8804 -sTCP:LISTEN` が `127.0.0.1:8804` だけを出す（`*:` で始まる行があれば LAN に開いている）。
4. ブラウザで `http://127.0.0.1:8804/` を開き、散布図の画面が出る（[画面](ui.md)）。「castlist に届きません」と出た時は、 `container logs hexascope` の `呼ぶ先に聞けない` の行（`upstream=` 呼ぶ先・`api=` 聞く先・`error=` 詳しい訳。名が引けないのか、port が違うのか、castlist が古い（404）のかは、ここで分かる）を読む。外のデータソースを書いた時は、`curl -s 'http://127.0.0.1:8804/api/frame?source=<名>&from=<RFC 3339>&to=<RFC 3339>'` が frame を返すかを見る。502 なら、`container logs hexascope` の `データソースに聞けない`・`データソースの答えを frame として読めない`・`データソースの答えが問いと合わない` の行（`source=` データソースの名・`api=` 聞く先・`error=` 詳しい訳）を読む。
5. 画面が 403 になる時は、`container logs hexascope` の `refused` の行（`reason="host"` は `Host` が `127.0.0.1`・`localhost` でない、`reason="origin"` は `Origin` の付いた書く要求、`reason="method"` は `GET`・`HEAD` のほかの method）を読む。
6. `container logs hexascope` の頭の行が `hexascope <version> listen=0.0.0.0:8080 castlist=<聞く先> agent_docs=<解説の JSON の URL> castlist_glossary=<用語集の道具の URL> castlist_links=<link を書いた列の id> sources=<外のデータソースの名>` で終わる（`HEXASCOPE_AGENT_DOCS_URL` を書かなければ `agent_docs=-`、`HEXASCOPE_CASTLIST_GLOSSARY_URL` を書かなければ `castlist_glossary=-`。`castlist_links=` は `HEXASCOPE_CASTLIST_LINKS` に書いた列の id を書いた順に `,` でつないだ物で、型の URL は出さない。書かなければ `castlist_links=-`。`sources=` は外のデータソースの名を書いた順に `,` でつないだ物で、聞く先は出さない（`HEXASCOPE_SOURCE_HOSTS` で送る Host を替えた物は `名(host=<字>)`。例 `sources=request-intervals(host=127.0.0.1)`）。`HEXASCOPE_SOURCES` を書かなければ `sources=-`）。
