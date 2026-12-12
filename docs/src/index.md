# hexascope

多次元のデータを、見る人が選んだ項目（軸・色・大きさ）の散布図と 3D の空間で見て、探る画面。データは持たず、データソースが受け渡しの形（hexascope/1）で渡す物を、開いている間だけ読む。

たとえば、castlist（セッションの台帳）の frame の口をデータソースにして、AI の使用量（トークンと額）・出来事・仕事を、セッションや model ごとに比べる。

> [!IMPORTANT]
> **hexascope はデータを持たない**（表示と分析に特化する）。hexascope が持つのは、画面の言葉（`crates/app/locales/*.ftl`）・計算の仕方・URL の設定だけ。値とその意味（使用量の行・agent type の解説など）は、ほかの持ち主（データソース・roster の docs）から、開いている間だけ読んで出す（控えも cache も写しも持たない）。新しい項目や解説を足す時も、この決まりを守る（持ち主の側に置き、hexascope は読む）。

- 画面は Rust と WebAssemblyで作り、hexascope のサーバーが配る。
- データは、設定に書いたデータソース（受け渡しの frame を返す口。作り方は [データソースを作る](sources.md)）から読む。hexascope が初めから持つデータソースは無い（設定に 1 つは書く。[動かす](run.md) の「設定」）。hexascope は data を持たない（DB も volume も無い）。止めても、起こし直しても、失う物は無い。

今あるのは:

- 画面（`GET /`）: 選んだ 4 つの項目（X 軸・Y 軸・色・大きさ）の 2D の散布図と、5 つの項目（X 軸・Y 軸・Z 軸・色・大きさ）の回せる 3D の空間（点は GPU で描く）・時の帯（窓と再生）・点の表と字の絞り（[画面](ui.md)）。
- 入口の守り（下の「守り」）。
- 生きているかを答える道（`GET /healthz`。`{"status":"ok","version":…,"now":…,"web":…}`。`web` は、埋め込んだ画面が build した物（`built`）か、代わりの物（`placeholder`）か）。
- `GET /api/frame`（データソースの frame の中継。画面が読む。`?source=<名>` でデータソースを選び（無ければ既定のデータソース）、`?table=<表の名>` で表を選ぶ。下の「`/api/frame`」）。
- `GET /api/sources`（データソースの一覧と、既定のデータソースの名と、読めた frame の題・表の一覧と、前の名。画面が開いた時に読み、データソースが 2 つ以上なら左の盤でデータソースを切り替えられる。下の「`/api/sources`」）。
- `GET /api/config`（画面に渡す設定。下の「`/api/config`」）。
- agent type の解説（点の吹き出しと右の盤。[画面](ui.md) の「agent type の解説」）。解説の文は roster の docs の頁「[agent type](https://uraitakahito.github.io/roster/agents/)」が持ち、画面が、その `agents.json` を直に読む。
- 画面と一緒に配る物（wasm に入る crate・font・Rust の std）の許しの文（`GET /licenses/<名>`。[画面](ui.md) の「配る file と CSP」）。

## `/api/frame`

`GET /api/frame?from=<RFC 3339>&to=<RFC 3339>[&source=<名>][&table=<表の名>][&next=<頁の印>]`。設定 `HEXASCOPE_SOURCES` に書いたデータソース（受け渡しの frame をそのまま返す物。作り方は [データソースを作る](sources.md)、設定の書き方は [動かす](run.md) の「設定」）を、聞かれるたびに読んで、その frame（[受け渡し](protocol.md) の `hexascope/1`）を中継する。画面は、これを読む。hexascope は行を作らず、覚えない（控えも cache も持たない）。

- `source` はデータソースの名。無ければ、既定のデータソース（設定 `HEXASCOPE_DEFAULT_SOURCE` の名。設定が無ければ `HEXASCOPE_SOURCES` に初めに書いた名）へ回す。
- `from`・`to` は時刻の窓 `[from, to)`（始めは含み、終わりは含まない）。どちらも要る。どの時刻の列で窓に入れるかは、データソースが決める。時刻の帯（`+09:00` など）を付ける時は、URL では `+` を `%2B` と書く。
- hexascope は、聞かれるたびにデータソースへ `GET <データソースの道>?from=…&to=…[&table=…][&next=…]` を送る（答えに `next` があれば、続きの頁も。下の「頁を辿る」）。`from`・`to` は UTC のミリ秒にそろえた字（ミリ秒より下は切る）、`table`・`next` は問いに書かれた時だけ、もらった字のまま渡す。送る header は `Host`（聞く先の `<host>:<port>` のまま。設定 `HEXASCOPE_SOURCE_HOSTS` にそのデータソースの字があれば、その字）と `Accept` だけで、browser から来た header（`Origin`・`Cookie` など）は渡さない。移した先（3xx）へは、ついて行かない。データソースには `GET` しか送らない。
- 返った本文は、型が `application/json`（`; charset=utf-8` などの引数は可）で、受け渡しの形（`hexascope/1`）として読め、問いと合う（frame の `source.name` が設定の名と同じ・`from`・`to` が問いと同じ時刻（字でなく時刻で比べる。`+09:00` の字やミリ秒を書かない字でもよい）・問いに `table` を書いた時は frame の `table` が同じ）かを確かめてから、字を変えずに返す（頁を継いだ時は、列の値の字を変えずに継ぐ。`application/json`・`Cache-Control: no-store`。`Accept-Encoding: gzip` の問いには gzip）。行は覚えない。覚えるのは、データソースごとに最後に読めた（問いと合った）frame の題 `source.title` と表の一覧（手がかりの `tables`）だけで（題や一覧の無い frame を読んでも、前の物を消さない）、下の「`/api/sources`」の `title`・`tables` に出す（memory に持つだけで、起こし直すと消える）。
- 列・手がかり・用語の項（列の `term`）・値からの link（列の `links`）・解説の結び（`hints.explain`）は、みなデータソースの frame が持つ（hexascope の設定では足さない）。`hints.explain` の `docs` は、設定 `HEXASCOPE_AGENT_DOCS_URL` の URL と同じ時だけ画面が使う（[受け渡し](protocol.md) の「手がかり」）。
- 知らないデータソースの名は 404 `NotFound`（`code` は `errors.source.unknown`。データソースに聞かない。引数の誤りより先に見る）。設定 `HEXASCOPE_SOURCE_ALIASES` の前の名も、知らない名（server は前の名を今の名に読み替えない。読み替えるのは画面）。
- 引数の誤り（`from`・`to` が無い・RFC 3339 として読めない・UTC に直すと年が 0〜9999 に収まらない・366 日を超える）は 400 `ValidationException`。`table` が英小文字・数字・`-` の名でなければ 400（`errors.source.table`）。どちらもデータソースには聞かない。
- データソースに聞けない時（つながらない・期限までに読み終えない（1 頁目で期限が来ても、並んだ長さの方が長ければ 503。下の「上限」）・`200` でない答え。404・410・401・403・429 などの 4xx も）は 502 `BadGateway`（`code` は `errors.source.upstream`）、データソースが問いの中身を断る番号（400・413・414・422）で答えれば、問いを断ったとして 502（`errors.source.refused`。`values.n` はデータソースの答えた状態の番号。長い期間を断るデータソースがある。道が無い・守り・混みの 4xx は、短い期間では直らないので含めない）、答えが大きすぎれば 502（`errors.source.tooLarge`）、型が `application/json` でなければ 502（`errors.source.type`）、frame として読めなければ 502（`errors.source.invalid`）、問いと合わなければ 502（`errors.source.mismatch`）。訳は記録に 1 行残し、答えにはデータソースの字（誤りの字・聞く先）を出さない。
- 画面は、データソースを直に読まない（読むのは server）。だから CSP は変わらない。
- 前の道 `GET /api/rows` は無い（404）。

### 上限

| 上限 | 数 | 当たった時 |
|---|---|---|
| 1 度に聞ける期間（`to − from`） | 366 日 | 400 `ValidationException`（`errors.rows.tooLong`） |
| データソースを読む全体（並んで待つ時間・つなぐ・どの頁も読み終えるまで。問いを受けた時から数える） | 15 秒 | 1 頁目なら 502 `BadGateway`（並ぶ内に期限が来れば 503 `Unavailable`（`errors.source.waited`）。1 頁目を読む内に来ても、並んで待った長さが読んだ長さより長ければ、期限を使ったのは並びなので 503）。続きの頁なら、読めた頁までを `truncatedBy: "time"` で返す |
| `/api/frame` の 1 つの問い合わせ | 20 秒（ほかの道は 5 秒） | 503 `Unavailable` |
| 頁 1 つの本文 | 4 MiB（データソースごと。読みながら数える。大きさを言う答えは読む前に断る） | 502 `BadGateway` |
| 継ぐ行 | 10 万（頁の境で数える） | そこまでの行を `truncatedBy: "pages"` で返す |
| 辿る頁 | 64 | 行と同じ |
| 継いだ本文の大きさ | 48 MiB（次の頁が 4 MiB でも越えない時だけ、続きを読む）。1 行の長いデータソースは、行の上限より先にここに届く（1 行 2 KiB ほどなら 2 万 4 千行ほど。22 列・1 行 266 byte ほど・1 頁 3.5 MiB の行は、8 頁・109,600 行・27.9 MiB で、先に行の上限に届く） | そこまでの行を `truncatedBy: "size"` で返す |
| 同時にデータソースを読む問い | データソースみなで 1 度に 1 つ（どのデータソースへの問いも、1 つの並びで待つ。頁を辿る問いは、みな読み終えるまで順を握り、継いだ答えは、画面へ流し終えるまで握る） | 並んだ順に読む |
| 継いだ答えを送り先が読み終えるまで | 5 秒（継ぎ終えた時から数える） | 本文を途中で切り（接続を誤りで終える）、持っていた頁を捨てて、順を次の問いへ回す。読まずに止まった送り先が、データソースへの問いをみな止め続けないため |
| 並んで待つ問い | データソースみなで 8 つ | 9 つ目は、どのデータソースへの問いでも、待たせずに 503 `Unavailable`（`errors.source.busy`） |

- 切れた答え（`truncated: true`）は、誤りではない。期間を狭めて聞き直せば、全部が読める。
- 並びをデータソースみなで 1 つにし、頁 1 つを 4 MiB までにするのは、server の memory を抑えるため（同時に持つデータソースの答えと、それを確かめるために読んだ frame は 1 つ分だけ）。memory の山は、試験 `rows_memory` の 2 つ（`上限ちょうどの_frame_を返すデータソースを続けて読んだ時の_memory_の山`・`頁で返すデータソースを上限まで辿った時の_memory_の山`）で測る（流し方は [開発](development.md) の「道具」）。2026-12-12 に測った山は、上限ちょうどの frame を続けて読んだ時で 18.8 MiB、頁を上限まで辿った時で 64.0 MiB（12 頁・47.6 MiB を継いだ時。22 列の行を行の上限まで読んだ時は 42.3 MiB）。container の memory 200 MiB に余りを残す。

### 頁を辿る

答えに `next`（頁の印）があれば、hexascope は同じ問い（`from`・`to`・`table`）に `next` を付けて続きを聞き、`next` の無い頁まで辿って、列ごとに継いだ 1 つの frame を返す（画面は頁を知らない）。辿るかどうかの設定は無い。

- 頁ごとに、上の確かめ（型・受け渡しの形・問いと合うか）をする。2 頁目からは、列の記述（本文に書かれたままの `fields`。hexascope の知らない型の列も含む）と表の名（`table`。問いに書かれていない時も）が 1 頁目と同じかも見る。続きの頁が読めない・合わない・聞けない時は、1 頁目と同じ 502（読めた頁の行も返さない。切れた印の無い途中までを見せないため）。
- 継いだ frame の題・列・手がかり・`asOf` などは 1 頁目の物。値は、頁の本文の列の中身の字を、変えずに頁の順に並べる（数の字の書き方も、そのまま）。`next` の無い 1 頁だけの答えは、今までどおり本文をそのまま返す。継ぐ頁の本文に `values` が 2 度書かれていれば、列を切り出せないので 502。
- 上限（上の表の行・頁・継いだ大きさ・全体の時間）に届いたら、頁の境で止める（読んだ頁は捨てず、頁の途中では切らない）。答えは 200 で、`truncated: true`・`truncatedBy`（`pages`・`size`・`time`）と、最後に読めた頁の `next`（続きの頁の印）を付ける。
- データソースが自分で切った頁（`truncated: true`）に当たったら、そこで止め、その印・訳・`next` をそのまま返す。
- 問いに `next` を書けば、その頁から辿る。
- 2 頁以上読んだ時と、hexascope が切った時は、記録に 1 行残す（`データソースの頁を辿った`。`source`・`pages`・`rows`・`bytes`・`end`）。

## `/api/sources`

`GET /api/sources`。データソースの一覧を返す:

```json
{"sources": [
  {"name": "<名>", "kind": "external", "title": {"ja": "<題>", "en": "<title>"}, "tables": [
    {"name": "<表の名>", "label": {"ja": "<表の題>", "en": "<label>"}}
  ]},
  {"name": "<名>", "kind": "external"}
], "default": "<既定のデータソースの名>", "aliases": {"<前の名>": "<今の名>"}}
```

- `sources` は、設定 `HEXASCOPE_SOURCES` に書いた順。`kind` はどれも `external`（0.31.x までの `builtin` は無い）。聞く先の URL は出さない（画面はデータソースを直に読まないので要らず、中の host と port を外に見せない）。`application/json` で、`Cache-Control: no-store`。
- `default` は、既定のデータソースの名（`source` の無い `/api/frame` が回る先。設定 `HEXASCOPE_DEFAULT_SOURCE`。無ければ `sources` の初めの名）。いつも書く。
- `tables` はデータソースの表の一覧（形は [受け渡し](protocol.md) の「表と結び」。並びの初めが既定の表）。設定に書かず、データソースが frame の手がかり `tables` で述べる: server がそのデータソースから最後に読めた（問いと合った）、表の一覧を述べた frame の物を書く。まだ読めていないデータソースと、表の一覧を述べないデータソースには書かない。
- `title` は、server がそのデータソースから最後に読めた（問いと合った）、題の在る frame の題（`source.title`。字の在る言語だけ）。まだ読めていないデータソースと、題の無い frame しか読めていないデータソースには書かない。画面は、切り替えの button に題を出す（[画面](ui.md) の「データソース」）。`title` も `tables` も memory に持つだけで、起こし直すと消える。
- `aliases` は設定 `HEXASCOPE_SOURCE_ALIASES` の前の名から今の名への組（`{"前の名": "今の名", …}`）で、設定が無ければ書かない。server は前の名で中継しない（`/api/frame?source=<前の名>` は 404 `errors.source.unknown`）。画面が、入口の URL の `#source=<前の名>` を今の名で開く。

## `/api/config`

`GET /api/config`。画面に渡す設定を返す: `{"agentDocs": "<agent type の解説の JSON の URL>"}`（環境変数 `HEXASCOPE_AGENT_DOCS_URL`。無ければ `null`）。hexascope は解説を中継も保存もしない。画面が、この URL（roster の docs の `agents.json`。GitHub Pages は `Access-Control-Allow-Origin: *` を返す）をブラウザから直に読む。`application/json` で、`Cache-Control: no-store`。

## 守り

castlist・pagetray・callboard と同じ守りを、hexascope の入口に持つ。

- `Host` が `127.0.0.1`・`localhost`（port は問わない）でない要求は 403（外の site が名前を付け替えて届ける要求を断る物）。
- hexascope は書く道を持たない。`GET`・`HEAD` のほかの要求は、`Origin` が付いていれば 403（browser で開いたほかのページからの書き込みを断る物）、付いていなくても 405。
- 画面（HTML）の応答には Content-Security-Policy を付け、hexascope 自身が配る script と style だけを許す（inline の script と style も断る。入口の HTML は、配る file を指すだけ）。`script-src` には `'wasm-unsafe-eval'` を足してある。画面を WebAssembly で配るためで、wasm を組んで動かすことだけを許し、JavaScript の `eval` は許さない。`connect-src` は `'self'` で、`HEXASCOPE_AGENT_DOCS_URL` を設定した時だけ、その URL 1 つを足す（画面が agent type の解説の JSON を直に読むため。path が `/` で終わらない URL なので、その URL だけに当たり、同じ host のほかの頁には広がらない。URL の字は起きる時に確かめ、`;`・`,`・空白などは受けない）。許しの文の `/licenses/rust-std-COPYRIGHT.html`（外から来た HTML）だけは、より狭い `default-src 'none'` を付ける（何も読ませない）。
- どの答えにも、型の推し量りを止める header（`X-Content-Type-Options: nosniff`）と、referrer を送らせない header（`Referrer-Policy: no-referrer`）を付ける。
- 1 つの問い合わせは 5 秒まで（`/api/frame` だけは 20 秒まで。過ぎれば 503）、本文は 2 MiB まで（超えれば 413）。
- 断る答えは、castlist・pagetray・callboard と同じ形の JSON（header `X-Amzn-Errortype` に型の名、本文に `message`・`code`・`values`）。`Host`・`Origin`・method で断った要求は、記録（stdout）に 1 行残す。
- 動かす時は、host（hexascope を動かす機械）の `127.0.0.1` だけに出す（[動かす](run.md)）。
