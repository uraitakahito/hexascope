# hexascope

多次元のデータを、見る人が選んだ項目（軸・色・大きさ）の散布図と 3D の空間で見て、探る画面。データは持たず、データソースが受け渡しの形（hexascope/1）で渡す物を、開いている間だけ読む。

たとえば、castlist（セッションの台帳）の AI の使用量（トークンと額）・出来事・仕事を、セッションや model ごとに比べる。

> [!IMPORTANT]
> **hexascope はデータを持たない**（表示と分析に特化する。Product Manager の決まり、2026-12-04）。hexascope が持つのは、画面の言葉（`crates/app/locales/*.ftl`）・計算の仕方・URL の設定だけ。値とその意味（使用量の行・agent type の解説など）は、ほかの持ち主（castlist・roster の docs）から、開いている間だけ読んで出す（控えも cache も写しも持たない）。新しい項目や解説を足す時も、この決まりを守る（持ち主の側に置き、hexascope は読む）。

- 画面は Rust と WebAssemblyで作り、hexascope のサーバーが配る。
- データは castlist（セッションの台帳）から読む。設定で、受け渡しの frame をそのまま返す外のデータソースも足せる（下の「外のデータソース」）。hexascope は data を持たない（DB も volume も無い）。止めても、起こし直しても、失う物は無い。

今あるのは:

- 画面（`GET /`）: 選んだ 4 つの項目（X 軸・Y 軸・色・大きさ）の 2D の散布図と、5 つの項目（X 軸・Y 軸・Z 軸・色・大きさ）の回せる 3D の空間（点は GPU で描く）・時の帯（窓と再生）・点の表と字の絞り（[画面](ui.md)）。
- 入口の守り（下の「守り」）。
- 生きているかを答える道（`GET /healthz`。`{"status":"ok","version":…,"now":…,"web":…}`。`web` は、埋め込んだ画面が build した物（`built`）か、代わりの物（`placeholder`）か）。
- `GET /api/frame`（castlist の使用量の行を、受け渡しの frame にして返す castlist の翻訳。画面が読む。下の「`/api/frame`」）。`?table=events` を付ければ、castlist の出来事の表（下の「出来事の表」）、`?table=work` なら仕事の表（下の「仕事の表」）。`?source=<名>` を付ければ、外のデータソースの frame の中継（下の「外のデータソース」）。
- `GET /api/sources`（データソースの一覧と、castlist の表の一覧と、外のデータソースの読めた frame の題と前の名。画面が開いた時に読み、データソースが 2 つ以上なら左の盤でデータソースを切り替えられる。下の「`/api/sources`」）。
- `GET /api/config`（画面に渡す設定。下の「`/api/config`」）。
- agent type の解説（点の吹き出しと右の盤。[画面](ui.md) の「agent type の解説」）。解説の文は roster の docs の頁「[agent type](https://uraitakahito.github.io/roster/agents/)」が持ち、画面が、その `agents.json` を直に読む。
- 画面と一緒に配る物（wasm に入る crate・font・Rust の std）の許しの文（`GET /licenses/<名>`。[画面](ui.md) の「配る file と CSP」）。

要る castlist の版は 4.1.0 から（答えのセッションを、4.1.0 で足した新しい名の欄 `sessionId`・`sessionName`・`sessions` で読む。t-2gjz。0.29.x までは 2.5.0 から）。4.1.0 より前の castlist はこれらの欄を返さないので、どの表も読めない答えとして 502 になる。ほかに使う物: `ListUsage` と、行の額の内訳（2.3.0 から。下の「額の内訳」）と、欄の名 `apiRequestCount`・`peakTotalInputTokens`（2.5.0 から。t-m4kv）、項目「total input tokens の和」と「1 リクエストあたりの total input tokens」の行の `totalInputTokens`（2.4.0 から）、仕事の表（`?table=work`）の `ListWork`（3.1.0 から）。castlist に聞く先は、環境変数 `HEXASCOPE_CASTLIST_URL` に書く（無ければ起きない）。

## `/api/frame`

`GET /api/frame?from=<RFC 3339>&to=<RFC 3339>`。castlist の `ListUsage`（`GET /api/usage`）を、聞かれるたびに読んで、受け渡しの frame（[受け渡し](protocol.md) の `hexascope/1`。表 `usage`）にして返す、castlist の翻訳。画面は、これを読む。hexascope は何も覚えない（控えも cache も持たない）。castlist には `GET` しか送らない。列と手がかりは [`protocol/example-usage.json`](protocol/example-usage.json) と同じ。

- `from`・`to` は、行の区間の終わりの時刻（`toAt`）の窓（`from ≤ toAt < to`。始めは含み、終わりは含まない）。どちらも要る。時刻の帯（`+09:00` など）を付ける時は、URL では `+` を `%2B` と書く。
- `from` が `to` より前でなければ、行の無い frame（castlist は呼ばない）。
- 行をまとめない・並べ替えない（castlist が返した順: 窓の順で、窓の内は castlist が受けた順）。同じセッション・同じ時・同じ種類の行は、2 つ以上在りうる（束ねるのは読む側。画面の束ね方は [画面](ui.md) の「行のまとめ」）。
- frame の頭: `from`・`to` は、UTC のミリ秒にそろえた期間。`asOf` は、castlist が答えた時刻（最後に読んだ頁の物。castlist を 1 度も読まなかった答えでは書かない）。`next` は `null`（hexascope は 1 度の答えで読み切る）。行が期間の全部でない時は `truncated: true` と、その訳 `truncatedBy`（`"pages"`・`"time"`。下の「上限」）。全部なら `truncated: false`（`truncatedBy` は書かない）。
- 値は、castlist の行の写し: 時刻（`time`）は行の `toAt` を UTC のミリ秒の字に、名は字に、セッションの id（`sessionId`。隠した列）は castlist のセッションの id、額は USD（100 万分の 1 ドルを 1 ドルに）、`cacheWriteTokens`・`cacheWriteCost` は 5 分の物と 1 時間の物の和。`totalInputTokens` は castlist の行の物の写し（無い行は `null`）。1 リクエストあたりの金額（`costPerResponse`）と 1 リクエストあたりの total input tokens（`totalInputTokensPerRequest`）は値を持たない（みな `null`。読む側が束ねた後に、比の宣言のとおりに出す）。額の内訳の無い行は入れない（下の「額の内訳」）。
- `hints.explain`（agent type の解説を、列 `agent` に結ぶ）は、`HEXASCOPE_AGENT_DOCS_URL` を設定した時だけ、その URL で書く。
- 列の `term`（用語集の項の URL）は、`HEXASCOPE_CASTLIST_GLOSSARY_URL` を設定した時だけ、表 `CASTLIST_TERMS` の列（`peakTotalInputTokens`・`totalInputTokens`・`totalInputTokensPerRequest` → `castlist.total-input-tokens`、`apiRequestCount` → `castlist.api-request`、`inputTokens`・`cacheReadTokens`・`cacheWriteTokens`・`outputTokens` → それぞれの項、agent type の `agent` → `castlist.agent-type`、セッションの名の `session` → `castlist.session`）に `<URL>/glossary/<項>` で書く（出来事の表・仕事の表にも同じ表を当てる。下の「出来事の表」・「仕事の表」）。表に無い列（金額・1 リクエストあたりの金額・ほかの名の列）には書かない。castlist が自分で frame を返す日に、この表は castlist へ移す。
- 列の `links`（値から、その値の記録の画面へ結ぶ link の型。[受け渡し](protocol.md) の「列」）は、`HEXASCOPE_CASTLIST_LINKS` を設定した時だけ、設定に書いた列の id の列に書く（使用量・出来事・仕事のうち、その列を持つ表の frame に。例 課題の列 `key` は使用量の表と仕事の表）。型と名は設定の値のままで、hexascope は行き先を知らない。置き字の値が名の無い印「（無し）」（課題のラベルの無い行など）なら link を出さないよう、翻訳が各項の `except` に足す。castlist が自分で frame を返す日に、この設定の中身は castlist へ移す。
- 答えは `application/json` で、`Cache-Control: no-store`。`Accept-Encoding: gzip` の問いには、gzip で返す。
- 大きさ: 名を行ごとに書くので、同じ字が多く、gzip でよく縮む。見本の 1,000 行（セッション 12・model 3・agent type 4）で 216 KB（gzip 37 KB）。上限の 10 万行なら、縮めずに 22 MB ほど、gzip で 4 MB ほど（`crates/server/tests/frame.rs` の大きさの試験）。
- 前の中継の道 `GET /api/rows`（castlist の行を、名の表への番号の形で返していた物）は無い（404）。

- 引数 `table` は表を選ぶ。書かないか `usage` なら使用量の表（ここに書いた物）、`events` なら出来事の表（下の「出来事の表」）、`work` なら仕事の表（下の「仕事の表」）。ほかの名は 404 `NotFound`（`code` は `errors.table.unknown`）、英小文字・数字・`-` の名でなければ 400 `ValidationException`（`errors.source.table`）。どちらも castlist に聞かない。
- セッションの id の列 `sessionId` は `entity: "session"`（セッションの鍵）を持ち、手がかりの `joined` に、出来事の表とセッションで結ぶ結び `usage-events`（下の「出来事の表」）と、仕事の表とセッションで結ぶ結び `usage-work`（下の「仕事の表」）を書く。

名の引き方は、callboard の使用量の画面と同じ: 役割（`role`）はセッションのラベル `tpm.role`、課題（`key`）は `tpm.subject`、無ければ `tpm.key`。圧縮の窓（`compactWindow`。項目の名「圧縮の窓」）はラベル `tpm.compact-window` の字のまま（読み解かない）。どれも無ければ「（無し）」。セッション（`session`）はセッションの名（castlist の `<接頭辞>.<番号>`）で、castlist の答えにセッションが付いていない行は「（無し）」。出し手の違うセッションは同じ名を持ちうるので、セッションは隠した列 `sessionId` で束ねる（[画面](ui.md) の「行のまとめ」）。agent type（`agent`）は行の `agent` で、`agent` の無い行（subagent でない、セッションの本体の回）は `main` と出す。

### 額の内訳

額の内訳（cache 読み・cache 書き・出力・入力）は、castlist の行の物を写す。castlist は 2.3.0 から、行に額の内訳の 5 つ（`inputCostMicroUsd`・`outputCostMicroUsd`・`cacheReadCostMicroUsd`・`cacheWrite5mCostMicroUsd`・`cacheWrite1hCostMicroUsd`）を持つ。内訳は roster が送る物で、roster が回ごとに、自分の値段の表で計算する。5 つの和は、行の額（`cost`）に合う。hexascope は値段の表を持たず、計算もしない。

- `cacheWriteCost` は、5 分の物と 1 時間の物の和。ほかの 3 つ（`cacheReadCost`・`outputCost`・`inputCost`）は、そのまま写す。
- **内訳の無い行（castlist 2.3.0 より前に送った行）は、frame に入れない。** その行の名（モデル・セッションなど）も出ない。数もどこにも書かない。
- castlist 2.3.0 より古い castlist に向けると、行はどれも内訳を持たないので、frame の行は 0。

### 上限

| 上限 | 数 | 当たった時 |
|---|---|---|
| castlist に 1 度に聞く窓 | 31 日（castlist の `ListUsage` の上限） | 期間を、31 日までの窓に分けて聞く（窓の境で行は重ならない） |
| 1 度に聞ける期間（`to − from`） | 366 日 | 400 `ValidationException` |
| 1 頁の行 | 1,000 行（castlist に `maxResults=1000` を付けて聞く） | 次の頁を読む |
| 読む頁（窓をまたいで合わせた数） | 100 頁（行は多くて 10 万行） | そこまでの行を、`truncated: true`・`truncatedBy: "pages"` を付けて 200 で返す |
| castlist への 1 回の問い | 3 秒 | 502 `BadGateway` |
| castlist を読む全体（並んで待つ時間も含む） | 15 秒 | そこまでの行を、`truncated: true`・`truncatedBy: "time"` を付けて 200 で返す |
| `/api/frame` の 1 つの問い合わせ | 20 秒（ほかの道は 5 秒） | 503 `Unavailable` |
| 同時に castlist を読む問い | 1 度に 1 つ（後の問いは、並んで待つ） | 並んだ順に読む。並んで待つ時間も期限（15 秒）の内に数え、期限までに 1 頁も読めなければ 503 `Unavailable`（行が無いのでなく、読めなかったので、「途中まで」の空の答えにはしない） |
| 並んで待つ問い | 4 つ | 5 つ目は、待たせずに 503 `Unavailable` |

- 切れた答え（`truncated: true`）は、誤りではない。行は、前の窓から順に読めた所まで（窓の内は castlist が受けた順なので、切れた窓の行は、時刻の順に揃っているとは限らない）。期間を狭めて聞き直せば、全部が読める。
- castlist に聞けない時（つながらない・答えない・2xx でない答え・読めない答え）は 502 `BadGateway`。セッションの欄（行の `sessionId`、行が在る頁の `sessions`。出来事の表は行の `sessionId`・`sessionName` も）が無い・空の答えも、読めない答えとする（castlist 4.1.0 より前の答えも。前の名の `actorId` などは読まない）。途中まで読めていても、行は返さない。訳は記録（stdout）に 1 行残し、答えには castlist の誤りの字を出さない。
- 引数の誤り（`from`・`to` が無い・RFC 3339 として読めない・UTC に直すと年が 0〜9999 に収まらない・366 日を超える）は 400 `ValidationException`。
- `from`・`to` は、UTC のミリ秒にそろえてから castlist に聞く（ミリ秒より下は切る。castlist が比べる細かさと同じ）。答えの `from`・`to` も、そろえた後の字。

### 出来事の表

`GET /api/frame?table=events&from=<RFC 3339>&to=<RFC 3339>`。castlist の出来事（`ListEvents`。`GET /api/events`。セッションの出来事を、セッションをまたいで探す道）を、聞かれるたびに読んで、受け渡しの frame（表 `events`）にして返す。使用量の表と、セッションで結ぶ相手。覚えないのも、`GET` しか送らないのも、使用量の表と同じ。

- 窓は、castlist が出来事を受けた時刻（`receivedAt`）の `[from, to)`。castlist の `ListEvents` の窓は両端を含むので、hexascope は終わりを `to` の 1 ms 前にして聞く（castlist はミリ秒で比べる）。窓の長さに上限は無いので、期間を分けずに 1 つの窓で、頁の印が無くなるまで頁を読む。種類・セッションなどの絞りは付けない。
- 行は castlist が受けた順のまま、1 行が出来事 1 つ。列:

  | 列 | 型 | 中身 |
  |---|---|---|
  | `time` | `datetime`（`time` の役。`bucket` は 10 分） | castlist が受けた時刻（UTC のミリ秒の字） |
  | `session` | `string` | セッションの名（遅い行の名を見せる）。`HEXASCOPE_CASTLIST_GLOSSARY_URL` を設定した時は、使用量の表と同じく `term` に用語集の項 `castlist.session` の URL を書く |
  | `sessionId` | `string`（鍵・隠す・`entity: "session"`） | castlist のセッションの id。使用量の表と同じく、名の同じ別のセッションを分ける |
  | `type` | `string`（鍵） | 出来事の種類（`entered`・`compacted`・`cleared`・`exited`・`closed` など。castlist の字のまま） |
  | `events` | `integer`（`measure`・`sum`・単位 `{event}`） | 出来事の数。どの行も 1（束ねた点では出来事の数）。主の量 |

- 手がかり: 散布図は X = 時刻・Y = セッション・色 = 種類・大きさ = 数、空間は X = 種類・Y = セッション・Z = 数・色 = 種類・大きさ = 数。`joined` に、使用量の表と同じ結び `usage-events` を書く（同じ `id`・同じ中身なので、画面は 1 つの結びとして読む）:

  ```json
  {"id": "usage-events", "label": {"ja": "セッションごとの使用量と出来事の数", "en": "Usage and event count by session"},
   "tables": [{"source": "castlist", "table": "usage"}, {"source": "castlist", "table": "events"}],
   "on": "session", "require": {"left": 0}}
  ```

  使用量のセッションをみな残し、セッションごとの出来事の数を付ける。鍵はセッションの id（セッションの名は、出し手の違うセッションで重なりうるので、名では結ばない）。
- `from` が `to` より前でなければ、行の無い frame（castlist は呼ばない）。引数の誤り（`from`・`to` が無い・読めない・366 日を超える）は、使用量の表と同じ 400。castlist に聞けない時は 502 `BadGateway`（途中まで読めていても行は返さない）。
- 大きさ: 1 行が小さい（字の列 3 つと数）ので、上限の 2 万行でも、縮めずに 1.7 MB ほどの見込み。

| 上限 | 数 | 当たった時 |
|---|---|---|
| 1 頁の行 | 1,000 行（castlist に `maxResults=1000` を付けて聞く。`ListEvents` が受ける上限） | 次の頁を読む |
| 読む頁 | 20 頁 | そこまでの行を、`truncated: true`・`truncatedBy: "pages"` を付けて 200 で返す |
| 行 | 2 万行（頁ごとに、残りの数までしか頼まない） | そこまでの行を、`truncatedBy: "pages"` を付けて 200 で返す |
| castlist への 1 回の問い | 3 秒（使用量と同じ） | 502 `BadGateway` |
| 出来事の表を読む全体（並んで待つ時間も含む） | 5 秒（使用量の 15 秒とは別の枠） | そこまでの行を、`truncatedBy: "time"` を付けて 200 で返す。1 頁も読めなければ 503 `Unavailable` |
| 同時に castlist を読む問い・並んで待つ問い | 使用量の表と分け合う（1 度に 1 つ。並ぶのは合わせて 4 つ） | 使用量と同じ |

数を決めた訳:

- **1 頁 1,000 行**: castlist は頁ごとに検索を 1 度走らせる（窓の中を、受けた順に `limit` で切る）。1 頁を大きくして、聞く回数を減らす。1,000 は `ListEvents` が受ける上限。
- **20 頁・2 万行**: 出来事の表は、使用量の表に結ぶ相手（セッションごとの出来事の数）で、行を 1 つずつ見る表ではない。1 つの問いで castlist に投げる検索を 20 までにし、答えと memory を、使用量の表（100 頁・10 万行）より 1 桁小さく抑える。行の上限は、castlist が頁をどう切っても効く守り（今は 20 頁 × 1,000 行と同じ数）。
- **5 秒の枠**: castlist を読む順（1 度に 1 つ）を使用量の表と分け合うので、出来事の表が順を握る長さを短くする。出来事の表の後ろに並んだ使用量の問いにも、自分の枠（15 秒）の 2/3 が残る。
- **上限ちょうど**: 頁の上限か行の上限にちょうど当たった時、castlist が次の頁の印を返していれば、次の頁が空でも切れたとみなす（`truncatedBy: "pages"`。使用量の表も同じ）。
- 31 日・1 年の期間で、20 頁と 5 秒が足りるかは、出す前に、動いている castlist への重さを測って決める（下の「castlist を読んだ記録」）。足りなければ、切れた印の付いた答えになる（黙って欠けない）。

### 仕事の表

`GET /api/frame?table=work&from=<RFC 3339>&to=<RFC 3339>`。castlist の仕事の出来事（`ListWork`。`GET /api/work`。castlist 3.1.0 から。roster がセッションの仕事（レビュー・終えた・merge・台帳の件）を送る道）を、聞かれるたびに読んで、受け渡しの frame（表 `work`）にして返す。使用量の表と、セッションで結ぶ相手。覚えないのも、`GET` しか送らないのも、使用量の表と同じ。数の列は、castlist の行の種類と答えを 1 と 0 に書き換えただけで、hexascope は値を持たない（比は読む側が束ねた後に出す）。

- 窓は、出来事の起きた時刻（`occurredAt`。送り手の時計）の `[from, to)`。castlist の `ListWork` の窓も同じ形で、1 度に 31 日までなので、使用量の表と同じく、期間を 31 日までの窓に分け、窓ごとに頁の印が無くなるまで頁を読む。ラベル・セッション・種類の絞りは付けない。
- 行は castlist が返した順のまま（窓の順、窓の内は受けた順）、1 行が仕事の出来事 1 つ。セッションの名と圧縮の窓は、頁に付いてきたセッション（名とラベル）から引く（頁に無いセッションは名も圧縮の窓も「（無し）」、ラベルの無いセッションの圧縮の窓も「（無し）」）。列:

  | 列 | 型 | 中身 |
  |---|---|---|
  | `time` | `datetime`（`time` の役。`bucket` は 10 分） | 出来事の起きた時刻（UTC のミリ秒の字） |
  | `session` | `string` | セッションの名（遅い行の名を見せる）。用語集の設定が在れば、使用量の表と同じく `term` を書く |
  | `sessionId` | `string`（鍵・隠す・`entity: "session"`） | castlist のセッションの id |
  | `compactWindow` | `string` | 圧縮の窓（セッションのラベル `tpm.compact-window`。使用量の表と同じ列） |
  | `key` | `string` | 課題（行の `key`。課題の Key） |
  | `kind` | `string`（鍵） | 仕事の種類（`review`・`done`・`merged`・`incident`。castlist の字のまま） |
  | `verdict` | `string` | レビューの答え（`approve`・`concerns`・`reject`・`not-assessed`）。レビューでない行は `null` |
  | `targetKind` | `string` | レビューや merge の先の種類（`page`・`pr`）。送られた時だけ（無ければ `null`） |
  | `work` | `integer`（`measure`・`sum`・単位 `{event}`） | 仕事の数。どの行も 1。主の量 |
  | `reviews` | `integer`（`sum`・`{review}`） | 種類が `review` なら 1、ほかは 0 |
  | `rejects` | `integer`（`sum`・`{review}`） | 答えが `reject` なら 1、ほかは 0 |
  | `concerns` | `integer`（`sum`・`{review}`） | 答えが `concerns` なら 1、ほかは 0 |
  | `dones` | `integer`（`sum`・`{event}`） | 種類が `done` なら 1、ほかは 0 |
  | `merges` | `integer`（`sum`・`{event}`） | 種類が `merged` なら 1、ほかは 0 |
  | `incidents` | `integer`（`sum`・`{incident}`） | 種類が `incident` なら 1、ほかは 0 |
  | `rounds` | `integer`（`sum`・`{round}`） | レビューの行の `round`（何回目のレビューか）。`round` の無いレビューと、レビューでない行は 0 |
  | `rejectRate` | `number`（比 `rejects ÷ reviews`・小数 2 桁） | 差し戻しの率。値は送らない（`null`）。レビューの無い点では無い |
  | `roundsPerReview` | `number`（比 `rounds ÷ reviews`・`{round}`・小数 2 桁） | レビュー 1 つあたりの回。値は送らない（`null`） |

- 手がかり: 散布図は X = 時刻・Y = セッション・色 = 種類・大きさ = 仕事の数、空間は X = 種類・Y = セッション・Z = 仕事の数・色 = レビューの答え・大きさ = 仕事の数。`joined` に、使用量の表と同じ結び `usage-work` を書く（同じ `id`・同じ中身なので、画面は 1 つの結びとして読む）:

  ```json
  {"id": "usage-work", "label": {"ja": "セッションごとの使用量と仕事", "en": "Usage and work by session"},
   "tables": [{"source": "castlist", "table": "usage"}, {"source": "castlist", "table": "work"}],
   "on": "session", "require": {"left": 0}}
  ```

  使用量のセッションをみな残し、セッションごとの仕事の数と比を付ける。結んだ点では、使用量の列（例 `0.cost`）と仕事の比（例 `1.rejectRate`）を、同じ点の横と縦に置ける（比は、点の分子と分母の和から出す。仕事の無いセッションの比は無く、画面は下の端に置き「—」と書く）。
- `from` が `to` より前でなければ、行の無い frame（castlist は呼ばない）。引数の誤りは、使用量の表と同じ 400。castlist に聞けない時（3.1.0 より前の castlist の 404 も）は 502 `BadGateway`（途中まで読めていても行は返さない）。
- 上限は、出来事の表と同じ値（どちらも使用量の表に結ぶ相手の表）: 1 頁 1,000 行・20 頁（窓をまたいで合わせた数）・2 万行・読む全体 5 秒・castlist への 1 回の問い 3 秒。読む順と並びは、使用量の表・出来事の表と分け合う。切れた時の印と 503 も、出来事の表と同じ。

### castlist を読んだ記録

`/api/frame` が castlist を読み終えるたびに（使用量の表も出来事の表も仕事の表も）、記録（stdout）に 1 行残す:

```text
INFO hexascope::rows: castlist を読んだ table=events pages=12 rows=11873 wait_ms=0 read_ms=2140 from=2026-11-04T00:00:00Z to=2026-12-05T00:00:00Z truncated_by=- path="/api/frame"
```

`table` は表（`usage`・`events`・`work`）、`pages` は答えの返った頁の数（castlist に投げた検索の数）、`rows` は frame の行の数、`wait_ms` は読む順を並んで待った長さ、`read_ms` は castlist を読んだ長さ（どの頁も合わせて）、`truncated_by` は切れた訳（`pages`・`time`。切れていなければ `-`）。castlist を呼ばない答え（`from >= to`・引数の誤り）と、並びで断った答えでは出さない。`pages=0 rows=0 truncated_by=time` の行は、1 頁も読めずに枠が尽きて 503 で返した答え（200 の空の途中までではない）。castlist に聞けなかった時は、この行でなく `呼ぶ先に聞けない` の行が出る。

castlist への重さの測り方（出す前に 1 度）: hexascope を動かしている所で、画面を開かずに（並ぶ問いが無い時に）、期間を替えて出来事の表を 1 度ずつ読み、記録の行を読む。

```sh
now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
for days in 1 7 31 366; do
  from=$(date -u -v-"${days}"d +%Y-%m-%dT%H:%M:%SZ)   # GNU date なら: date -u -d "-${days} days" +%Y-%m-%dT%H:%M:%SZ
  curl -s -o /dev/null -w "${days}d %{http_code} %{size_download}B %{time_total}s\n" \
    "http://127.0.0.1:8804/api/frame?table=events&from=$from&to=$now"
done
container logs hexascope | grep 'castlist を読んだ table=events' | tail -n 4
```

`pages` と `rows` は castlist に投げた検索の数と読んだ行、`read_ms` は castlist がそれに使った長さ（その間、castlist を読むほかの問いは待つ）。31 日と 366 日（期間の上限）で `truncated_by=time`・`truncated_by=pages` が出れば、上限で切れている。比べに、同じ期間の使用量の表（`table` を書かない）の行も読む。

## 外のデータソース

設定 `HEXASCOPE_SOURCES` に書いたデータソース（受け渡しの frame をそのまま返す物。作り方は [データソースを作る](sources.md)、設定の書き方は [動かす](run.md) の「設定」）を、`GET /api/frame?source=<名>&from=<RFC 3339>&to=<RFC 3339>[&table=<表の名>][&next=<頁の印>]` で中継する。`source` が無いか `castlist` なら、今までどおり castlist の翻訳（上の「`/api/frame`」）。

- hexascope は、聞かれるたびにデータソースへ `GET <データソースの道>?from=…&to=…[&table=…][&next=…]` を送る（答えに `next` があれば、続きの頁も。下の「頁を辿る」）。`from`・`to` は UTC のミリ秒にそろえた字、`table`・`next` は問いに書かれた時だけ、もらった字のまま渡す。送る header は `Host`（聞く先の `<host>:<port>` のまま。設定 `HEXASCOPE_SOURCE_HOSTS` にそのデータソースの字があれば、その字）と `Accept` だけで、browser から来た header（`Origin`・`Cookie` など）は渡さない。移した先（3xx）へは、ついて行かない。
- 返った本文は、型が `application/json`（`; charset=utf-8` などの引数は可）で、受け渡しの形（`hexascope/1`）として読め、問いと合う（frame の `source.name` が設定の名と同じ・`from`・`to` が問いと同じ時刻（字でなく時刻で比べる。`+09:00` の字やミリ秒を書かない字でもよい）・問いに `table` を書いた時は frame の `table` が同じ）かを確かめてから、字を変えずに返す（頁を継いだ時は、列の値の字を変えずに継ぐ。`application/json`・`Cache-Control: no-store`。`Accept-Encoding: gzip` の問いには gzip）。行は覚えない（控えも cache も持たない）。覚えるのは、データソースごとに最後に読めた（問いと合った）、題の在る frame の題 `source.title` だけで（題の無い frame を読んでも前の題を消さない）、下の「`/api/sources`」の `title` に出す（memory に持つだけで、起こし直すと消える）。
- 引数の誤り（`from`・`to` が無い・読めない・366 日を超える）は、castlist の翻訳と同じ 400 `ValidationException`。`table` が英小文字・数字・`-` の名でなければ 400。どちらもデータソースには聞かない。
- 知らないデータソースの名は 404 `NotFound`（`code` は `errors.source.unknown`。データソースに聞かない）。設定 `HEXASCOPE_SOURCE_ALIASES` の前の名も、知らない名（server は前の名を今の名に読み替えない。読み替えるのは画面）。
- データソースに聞けない時（つながらない・期限までに読み終えない（1 頁目で期限が来ても、並んだ長さの方が長ければ 503。下の表）・`200` でない答え。404・410・401・403・429 などの 4xx も）は 502 `BadGateway`（`code` は `errors.source.upstream`）、データソースが問いの中身を断る番号（400・413・414・422）で答えれば、問いを断ったとして 502（`errors.source.refused`。`values.n` はデータソースの答えた状態の番号。長い期間を断るデータソースがある。道が無い・守り・混みの 4xx は、短い期間では直らないので含めない）、答えが大きすぎれば 502（`errors.source.tooLarge`）、型が `application/json` でなければ 502（`errors.source.type`）、frame として読めなければ 502（`errors.source.invalid`）、問いと合わなければ 502（`errors.source.mismatch`）。訳は記録（stdout）に 1 行残し、答えにはデータソースの字（誤りの字・聞く先）を出さない。
- 画面は、外のデータソースを直に読まない（読むのは server）。だから CSP は変わらない。

| 上限 | 数 | 当たった時 |
|---|---|---|
| データソースを読む全体（並んで待つ時間・つなぐ・どの頁も読み終えるまで。問いを受けた時から数える） | 15 秒（castlist を読む全体と同じ） | 1 頁目なら 502 `BadGateway`（並ぶ内に期限が来れば 503 `Unavailable`。1 頁目を読む内に来ても、並んで待った長さが読んだ長さより長ければ、期限を使ったのは並びなので 503）。続きの頁なら、読めた頁までを `truncatedBy: "time"` で返す |
| 頁 1 つの本文 | 4 MiB（データソースごと。読みながら数える。大きさを言う答えは読む前に断る） | 502 `BadGateway` |
| 継ぐ行 | 10 万（castlist の翻訳と同じ。頁の境で数える） | そこまでの行を `truncatedBy: "pages"` で返す |
| 辿る頁 | 64 | 行と同じ |
| 継いだ本文の大きさ | 24 MiB（次の頁が 4 MiB でも越えない時だけ、続きを読む）。列の多い行は、行の上限より先にここに届く（castlist の使用量と同じ 22 列・1 行 266 byte ほど・1 頁 3.5 MiB なら、6 頁・8 万 2 千行ほど） | そこまでの行を `truncatedBy: "size"` で返す |
| 同時に外のデータソースを読む問い | 外のデータソースみなで 1 度に 1 つ（どのデータソースへの問いも、1 つの並びで待つ。頁を辿る問いは、みな読み終えるまで順を握り、継いだ答えは、画面へ流し終えるまで握る。castlist の翻訳の並びとは別なので、castlist と外のデータソース 1 つは同時に読む） | 並んだ順に読む |
| 継いだ答えを送り先が読み終えるまで | 5 秒（継ぎ終えた時から数える） | 本文を途中で切り（接続を誤りで終える）、持っていた頁を捨てて、順を次の問いへ回す。読まずに止まった送り先が、外のデータソースへの問いをみな止め続けないため |
| 並んで待つ問い | 外のデータソースみなで 8 つ（頁を辿る問いが順を長く握るので、castlist の翻訳の 4 つより多い） | 9 つ目は、どのデータソースへの問いでも、待たせずに 503 `Unavailable` |

並びを外のデータソースみなで 1 つにし、答えを 4 MiB までにするのは、server の memory を抑えるため（同時に持つ外のデータソースの答えと、それを確かめるために読んだ frame は 1 つ分だけ。castlist の翻訳の上限ちょうどの答えと同時でも、container の memory 200 MiB に余りを残す。試験 `rows_memory` の `上限ちょうどの_castlist_と外のデータソースを同時に読んだ時の_memory_の山` で測る。castlist の翻訳が返るまで外のデータソースを読み続けて、2 つの山を重ねる。2026-12-12 に 3 度測った山は 130.1〜132.6 MiB（外のデータソースを 26〜28 度読んだ間）で、castlist の翻訳だけの時は 108.0〜110.4 MiB。頁を辿って継ぐ外のデータソースと同時の時は、試験 `上限ちょうどの_castlist_と_頁を辿る外のデータソースを同時に読んだ時の_memory_の山` で測り、小さな行（行の上限で切れる）が 122.4〜132.6 MiB、大きな行（継いだ大きさの上限 24 MiB で切れる）が 129.7〜148.0 MiB、castlist の使用量と同じ 22 列の行（82,200 行・20.9 MiB で継いだ大きさの上限に届く）が 136.3〜142.0 MiB。頁を辿る中継だけの時は 22.8〜46.0 MiB。継いだ大きさの上限を上げると、この山が 150 MiB に届くので、0.31.0 は 24 MiB のままにする。山の大半は castlist の翻訳なので、翻訳を外した後に測り直して上げる）。

`/api/frame` の 1 つの問い合わせの時間切れ（20 秒）は、外のデータソースの中継にも同じに掛かる。

### 頁を辿る

答えに `next`（頁の印）があれば、hexascope は同じ問い（`from`・`to`・`table`）に `next` を付けて続きを聞き、`next` の無い頁まで辿って、列ごとに継いだ 1 つの frame を返す（画面は頁を知らない）。辿るかどうかの設定は無い。

- 頁ごとに、上の確かめ（型・受け渡しの形・問いと合うか）をする。2 頁目からは、列の記述（本文に書かれたままの `fields`。hexascope の知らない型の列も含む）と表の名（`table`。問いに書かれていない時も）が 1 頁目と同じかも見る。続きの頁が読めない・合わない・聞けない時は、1 頁目と同じ 502（読めた頁の行も返さない。切れた印の無い途中までを見せないため）。
- 継いだ frame の題・列・手がかり・`asOf` などは 1 頁目の物。値は、頁の本文の列の中身の字を、変えずに頁の順に並べる（数の字の書き方も、そのまま）。`next` の無い 1 頁だけの答えは、今までどおり本文をそのまま返す。継ぐ頁の本文に `values` が 2 度書かれていれば、列を切り出せないので 502。
- 上限（上の表の行・頁・継いだ大きさ・全体の時間）に届いたら、頁の境で止める（読んだ頁は捨てず、頁の途中では切らない）。答えは 200 で、`truncated: true`・`truncatedBy`（`pages`・`size`・`time`）と、最後に読めた頁の `next`（続きの頁の印）を付ける。
- データソースが自分で切った頁（`truncated: true`）に当たったら、そこで止め、その印・訳・`next` をそのまま返す。
- 問いに `next` を書けば、その頁から辿る。
- 2 頁以上読んだ時と、hexascope が切った時は、記録（stdout）に 1 行残す（`データソースの頁を辿った`。`source`・`pages`・`rows`・`bytes`・`end`）。

## `/api/sources`

`GET /api/sources`。データソースの一覧を返す:

```json
{"sources": [
  {"name": "castlist", "kind": "builtin", "tables": [
    {"name": "usage", "label": {"ja": "使用量", "en": "Usage"}},
    {"name": "events", "label": {"ja": "出来事", "en": "Events"}},
    {"name": "work", "label": {"ja": "仕事", "en": "Work"}}
  ]},
  {"name": "<名>", "kind": "external", "title": {"ja": "<題>", "en": "<title>"}}
], "aliases": {"<前の名>": "<今の名>"}}
```

castlist（組み込みのデータソース。`kind` は `builtin`）が先で、外のデータソース（`external`）は設定に書いた順。聞く先の URL は出さない（画面はデータソースを直に読まないので要らず、中の host と port を外に見せない）。`application/json` で、`Cache-Control: no-store`。`tables` はデータソースの表の一覧（形は [受け渡し](protocol.md) の「表と結び」。並びの初めが既定の表）で、castlist だけが持つ（使用量の表 `usage` が既定、出来事の表 `events` が 2 つ目、仕事の表 `work` が 3 つ目）。外のデータソースの表は hexascope が知らないので書かない。

外のデータソースの `title` は、server がそのデータソースから最後に読めた（問いと合った）、題の在る frame の題（`source.title`。字の在る言語だけ）。まだ読めていないデータソースと、題の無い frame しか読めていないデータソースには書かない。memory に持つだけで、起こし直すと消える。castlist の項には書かない。画面は、切り替えの button に題を出す（[画面](ui.md) の「データソース」）。`aliases` は設定 `HEXASCOPE_SOURCE_ALIASES` の前の名から今の名への組（`{"前の名": "今の名", …}`）で、設定が無ければ書かない。server は前の名で中継しない（`/api/frame?source=<前の名>` は 404 `errors.source.unknown`）。画面が、入口の URL の `#source=<前の名>` を今の名で開く。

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
- 動かす時は、host（hexascope を動かす機械）の `127.0.0.1` だけに出す（[動かす](run.md)）。container を起こす・止める・版を上げるのは、roster では DevOps Engineer メンバーだけ（repo の設定の `infra.hexascope` は `tpm`）。
