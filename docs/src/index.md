# hexascope

AI の使用量（トークンと額）を、見る人が選んだ欄（次元）で見る画面。

> [!IMPORTANT]
> **hexascope はデータを持たない**（表示と分析に特化する。Product Manager の決まり、2026-12-04）。hexascope が持つのは、画面の言葉（`crates/app/locales/*.ftl`）・計算の仕方・URL の設定だけ。値とその意味（使用量の行・手伝いの種類の解説など）は、ほかの持ち主（castlist・roster の docs）から、開いている間だけ読んで出す（控えも cache も写しも持たない）。新しい欄や解説を足す時も、この決まりを守る（持ち主の側に置き、hexascope は読む）。

- 画面は Rust と WebAssemblyで作り、hexascope のサーバーが配る。
- データは castlist（アクターの台帳）から読む。hexascope は data を持たない（DB も volume も無い）。止めても、起こし直しても、失う物は無い。

今あるのは:

- 画面（`GET /`）: 選んだ 4 つの欄（X 軸・Y 軸・色・大きさ）の 2D の散布図と、5 つの欄（X 軸・Y 軸・Z 軸・色・大きさ）の回せる 3D の空間（点は GPU で描く）・時の帯（窓と再生）・点の表と字の絞り・four-keys を読めた時は点の種類「課題」と時の帯の下の週の数の行（[画面](ui.md)）。
- 入口の守り（下の「守り」）。
- 生きているかを答える道（`GET /healthz`。`{"status":"ok","version":…,"now":…,"web":…}`。`web` は、埋め込んだ画面が build した物（`built`）か、代わりの物（`placeholder`）か）。
- `GET /api/rows`（castlist の使用量の行の中継。下の「`/api/rows`」）。
- `GET /api/four-keys`（four-keys の変更と週の数の中継。下の「`/api/four-keys`」）。
- `GET /api/config`（画面に渡す設定。下の「`/api/config`」）。
- 手伝いの種類の解説（点の吹き出しと右の盤。[画面](ui.md) の「手伝いの種類の解説」）。解説の文は roster の docs の頁「[手伝いの種類](https://uraitakahito.github.io/roster/agents/)」が持ち、画面が、その `agents.json` を直に読む。
- 画面と一緒に配る物（wasm に入る crate・font・Rust の std）の許しの文（`GET /licenses/<名>`。[画面](ui.md) の「配る file と CSP」）。

要る castlist の版は 2.3.0 から（`ListUsage` と、行の額の内訳。下の「額の内訳」）。castlist に聞く先は、環境変数 `HEXASCOPE_CASTLIST_URL` に書く（無ければ起きない）。

## `/api/rows`

`GET /api/rows?from=<RFC 3339>&to=<RFC 3339>`。castlist の `ListUsage`（`GET /api/usage`）を、聞かれるたびに読んで、小さな形で返す。hexascope は何も覚えない（控えも cache も持たない）。castlist には `GET` しか送らない。

- `from`・`to` は、行の区間の終わりの時刻（`toAt`）の窓（`from ≤ toAt < to`。始めは含み、終わりは含まない）。どちらも要る。時刻の帯（`+09:00` など）を付ける時は、URL では `+` を `%2B` と書く。
- `from` が `to` より前でなければ、空の答え（castlist は呼ばない）。
- 行をまとめない・並べ替えない（castlist が返した順: 窓の順で、窓の内は castlist が受けた順）。同じアクター・同じ時・同じ種類の行は、2 つ以上在りうる（まとめるのは読む側。画面のまとめ方は [画面](ui.md) の「行のまとめ」）。

```json
{
  "asOf": "2026-11-29T00:00:01.234Z", "from": "2026-10-29T00:00:00Z", "to": "2026-11-29T00:00:00Z",
  "truncated": false, "truncatedBy": null,
  "windows": 1, "castlistCalls": 2,
  "actors": ["se.1"], "models": ["claude-opus-5-5"], "roles": ["software-engineer", "（無し）"], "keys": ["t-0001"], "agents": ["main", "Explore"],
  "withoutCosts": 0,
  "rows": {
    "t": ["2026-11-22T22:18:20.906Z"], "actor": [0], "model": [0], "role": [0], "key": [0], "agent": [0],
    "costMicroUsd": [74120], "inputTokens": [30], "outputTokens": [1200], "cacheReadTokens": [90000],
    "cacheWriteTokens": [4000], "cacheReadCostMicroUsd": [18000], "cacheWriteCostMicroUsd": [32000],
    "outputCostMicroUsd": [24000], "inputCostMicroUsd": [120], "turns": [3], "maxContext": [61000]
  }
}
```

| 欄 | 中身 |
|---|---|
| `asOf` | castlist が答えた時刻（最後に読んだ頁の `asOf`）。castlist を 1 度も読まなかった答えでは `null` |
| `from`・`to` | 聞かれた期間（UTC に直した物） |
| `truncated`・`truncatedBy` | 行が期間の全部でない時に `true` と、その訳（`"pages"`・`"time"`。下の「上限」）。全部なら `false` と `null` |
| `windows`・`castlistCalls` | 期間を分けた窓の数と、castlist に聞いた回数（答えの返った頁の数） |
| `actors`・`models`・`roles`・`keys`・`agents` | 名の表（行に出た順）。`rows` の `actor`・`model`・`role`・`key`・`agent` が、ここへの番号を持つ。`actors` は席（アクター）の名で、番号はアクターの id ごとに振る（出し手の違うアクターは同じ名を持ちうるので、同じ名が 2 度出うる） |
| `withoutCosts` | 額の内訳が無いので、`rows` に入れなかった行の数（castlist 2.3.0 より前に送った行。下の「額の内訳」）。無ければ 0 |
| `rows` | 行。列ごとの配列で、行の数はどの列も同じ（例の行は、書きがみな 1 時間の物）。`t` は行の `toAt`、`cacheWriteTokens` は 5 分の物と 1 時間の物の和。額は 100 万分の 1 ドル。`cacheReadCostMicroUsd`・`cacheWriteCostMicroUsd`・`outputCostMicroUsd`・`inputCostMicroUsd` は額の内訳（下の「額の内訳」） |

名の引き方は、callboard の使用量の画面と同じ: 役割（`roles`）はアクターのラベル `tpm.role`、課題（`keys`）は `tpm.subject`、無ければ `tpm.key`。どれも無ければ「（無し）」。席（`actors`）はアクターの名（castlist の `<接頭辞>.<番号>`）で、castlist の答えにアクターが付いていない行は「（無し）」。手伝い（subagent）の種類（`agents`）は行の `agent` で、本体の回（`agent` の無い行）は `main`。

### 額の内訳

額の内訳（cache 読み・cache 書き・出力・入力）は、castlist の行の物を写す。castlist は 2.3.0 から、行に額の内訳の 5 つ（`inputCostMicroUsd`・`outputCostMicroUsd`・`cacheReadCostMicroUsd`・`cacheWrite5mCostMicroUsd`・`cacheWrite1hCostMicroUsd`）を持つ。内訳は roster が送る物で、roster が回ごとに、自分の値段の表で計算する。5 つの和は、行の額（`costMicroUsd`）に合う。hexascope は値段の表を持たず、計算もしない。

- `cacheWriteCostMicroUsd` は、5 分の物と 1 時間の物の和。ほかの 3 つは、そのまま写す。
- **内訳の無い行（castlist 2.3.0 より前に送った行）は、`rows` に入れない。** 名の表にも入らない。数だけを `withoutCosts` に入れる（画面は、この数を出さない）。
- castlist 2.3.0 より古い castlist に向けると、行はどれも内訳を持たないので、`rows` は空で、行の数はみな `withoutCosts` に入る。

### 上限

| 上限 | 数 | 当たった時 |
|---|---|---|
| castlist に 1 度に聞く窓 | 31 日（castlist の `ListUsage` の上限） | 期間を、31 日までの窓に分けて聞く（窓の境で行は重ならない） |
| 1 度に聞ける期間（`to − from`） | 366 日 | 400 `ValidationException` |
| 1 頁の行 | 1,000 行（castlist に `maxResults=1000` を付けて聞く） | 次の頁を読む |
| 読む頁（窓をまたいで合わせた数） | 100 頁（行は多くて 10 万行） | そこまでの行を、`truncated: true`・`truncatedBy: "pages"` を付けて 200 で返す |
| castlist への 1 回の問い | 3 秒 | 502 `BadGateway` |
| castlist を読む全体（並んで待つ時間も含む） | 15 秒 | そこまでの行を、`truncated: true`・`truncatedBy: "time"` を付けて 200 で返す |
| `/api/rows` の 1 つの問い合わせ | 20 秒（ほかの道は 5 秒） | 503 `Unavailable` |
| 同時に castlist を読む問い | 1 度に 1 つ（後の問いは、並んで待つ） | 並んだ順に読む。並んで待つ時間も期限（15 秒）の内に数え、期限までに 1 頁も読めなければ 503 `Unavailable`（行が無いのでなく、読めなかったので、「途中まで」の空の答えにはしない） |
| 並んで待つ問い | 4 つ | 5 つ目は、待たせずに 503 `Unavailable` |

- 切れた答え（`truncated: true`）は、誤りではない。行は、前の窓から順に読めた所まで（窓の内は castlist が受けた順なので、切れた窓の行は、時刻の順に揃っているとは限らない）。期間を狭めて聞き直せば、全部が読める。
- castlist に聞けない時（つながらない・答えない・2xx でない答え・読めない答え）は 502 `BadGateway`。途中まで読めていても、行は返さない。訳は記録（stdout）に 1 行残し、答えには castlist の誤りの字を出さない。
- 引数の誤り（`from`・`to` が無い・RFC 3339 として読めない・UTC に直すと年が 0〜9999 に収まらない・366 日を超える）は 400 `ValidationException`。
- `from`・`to` は、UTC のミリ秒にそろえてから castlist に聞く（ミリ秒より下は切る。castlist が比べる細かさと同じ）。答えの `from`・`to` も、そろえた後の字。
- 答えは `application/json` で、`Cache-Control: no-store` を付ける。`Accept-Encoding: gzip` の問いには、gzip で返す。

## `/api/four-keys`

`GET /api/four-keys?from=<RFC 3339>&to=<RFC 3339>`。four-keys の `ListChanges`（`GET /api/changes`）・`GetMetrics`（`GET /api/metrics`。既定と `recordedOnly=true` の 2 度）の 3 つを、聞かれるたびに同じ `to` で並べて読み、画面が使う欄だけを写して返す。`from` は、`GetMetrics` の 2 度には問いのまま、`ListChanges` には問いの `from` の 4 週前を渡す（`ListChanges` は merge の時で切るので、窓の前に merge して窓の内にデプロイした変更も、週のリードタイムに入れるため。0.16.1 から。t-9gxu）。答えの `from`・`to` は問いのまま。hexascope は何も覚えない。four-keys には `GET` しか送らず、`repo` を付けない（どの repo もみな読む）。課題で束ねる・週を足すなどの計算はしない（画面の側でする）。

```json
{
  "from": "2026-11-23T00:00:00Z", "to": "2026-12-07T00:00:00Z", "asOf": "2026-12-04T06:00:00.123456789Z", "truncated": false,
  "changes": [
    {"repo": "uraitakahito/hexascope", "number": 54, "issueKey": "t-fz5e", "leadTimeHours": 4.5,
     "mergedAt": "2026-11-24T01:00:00Z", "deployedAt": "2026-11-24T03:30:00Z"}
  ],
  "weeks": [
    {"repo": "uraitakahito/hexascope", "week": "2026-W48", "monday": "2026-11-23",
     "deployments": 5, "failedDeployments": 2, "inferredFailedDeployments": 1,
     "recordedDeployments": 4, "recordedFailedDeployments": 1}
  ]
}
```

- `changes` は `ListChanges` の順（merge した順）。`from` の 4 週前からの変更なので、`mergedAt` が `from` より前の変更も在る（画面は、週のリードタイムにだけ使い、課題の点には入れない。[画面](ui.md) の「課題の点と週の数（計算）」）。`issueKey`・`leadTimeHours`・`deployedAt` は、four-keys に無ければ `null`。
- `weeks` は既定の `GetMetrics` の repo ごと・ISO の週（UTC）ごとの数で、`recordedDeployments`・`recordedFailedDeployments` は `recordedOnly=true` の答えの同じ repo・週の値（無ければ 0）。推し量ったデプロイの数は、おおむね `deployments − recordedDeployments`（`--deploy container` の repo は同じ版の起こし直しを数えないので、ずれうる。four-keys の「[数え方](https://uraitakahito.github.io/four-keys/metrics.html)」。画面の計算は、repo ごとに引いて負なら 0。[画面](ui.md) の「課題の点と週の数（計算）」）。
- `asOf` は hexascope が four-keys を読み終えた時刻（UTC。秒の下は 9 桁まで）。four-keys の答えは、数がいつの取り込みまでの物かを持たないので、数の新しさではない（数の新しさは callboard で見る）。
- 聞く先（`HEXASCOPE_FOUR_KEYS_URL`）が無ければ 404 `NotFound`（`code` は `errors.fourKeys.notConfigured`）。
- 引数の読み方と誤り（400 `ValidationException`）は `/api/rows` と同じ（UTC のミリ秒にそろえる・366 日まで）。期間は窓に分けない（中央値は足せないので 1 度で聞く）。`from >= to` なら、four-keys を呼ばずに空の答え。
- 3 つのどれかに聞けなければ（つながらない・答えない・2xx でない・読めない答え）502 `BadGateway`。何も返さない。1 つが落ちれば、残りの答えは待たない。

| 上限 | 数 | 当たった時 |
|---|---|---|
| four-keys への 1 回の問い | 4 秒（送り直さない） | 502 `BadGateway` |
| 同時に four-keys を読む問い | 2 つ（`/api/rows` の並びとは別） | 後の問いは待つ |
| 読む順を待つ長さ | 0.5 秒 | 503 `Unavailable` |
| 答えの変更の数 | 20,000（`ListChanges` は頁送りも件数の上限も無い。4 週前に広げて読んだ分のうち、デプロイも `from` より前（かデプロイ前）の変更は、週にも課題の点にも使えないので先に捨て、上限は残りの数に掛かる） | 4 秒の内に読めた時、前から 20,000 までを、`truncated: true` を付けて 200 で返す（週の数は切らない）。上限が抑えるのは答えの大きさだけで、読む時間は抑えない（読みきれなければ 502） |
| 1 つの問い合わせ | 5 秒（ほかの道と同じ。待つ 0.5 秒と問いの 4 秒は、この内に収まる） | 503 `Unavailable` |

答えは `application/json` で、`Cache-Control: no-store` を付ける。

## `/api/config`

`GET /api/config`。画面に渡す設定を返す: `{"agentDocs": "<手伝いの種類の解説の JSON の URL>", "fourKeys": <bool>, "callboardLink": "<callboard への link の頭>"}`。`agentDocs` は環境変数 `HEXASCOPE_AGENT_DOCS_URL`（無ければ `null`）、`fourKeys` は four-keys に聞く先（`HEXASCOPE_FOUR_KEYS_URL`）が在るか（聞く先の字は出さない）、`callboardLink` は `HEXASCOPE_CALLBOARD_LINK_URL`（既定 `http://127.0.0.1:8803`。後ろの `/` は無い）。hexascope は解説を中継も保存もしない。画面が、この URL（roster の docs の `agents.json`。GitHub Pages は `Access-Control-Allow-Origin: *` を返す）をブラウザから直に読む。画面は、`fourKeys` が真の時だけ `/api/four-keys` を読んで点の種類「課題」を選べ、`callboardLink` を課題の筋への link の頭にする（[画面](ui.md) の「課題の点」）。`application/json` で、`Cache-Control: no-store`。

## 守り

castlist・pagetray・callboard と同じ守りを、hexascope の入口に持つ。

- `Host` が `127.0.0.1`・`localhost`（port は問わない）でない要求は 403（外の site が名前を付け替えて届ける要求を断る物）。
- hexascope は書く道を持たない。`GET`・`HEAD` のほかの要求は、`Origin` が付いていれば 403（browser で開いたほかのページからの書き込みを断る物）、付いていなくても 405。
- 画面（HTML）の応答には Content-Security-Policy を付け、hexascope 自身が配る script と style だけを許す（inline の script と style も断る。入口の HTML は、配る file を指すだけ）。`script-src` には `'wasm-unsafe-eval'` を足してある。画面を WebAssembly で配るためで、wasm を組んで動かすことだけを許し、JavaScript の `eval` は許さない。`connect-src` は `'self'` で、`HEXASCOPE_AGENT_DOCS_URL` を設定した時だけ、その URL 1 つを足す（画面が手伝いの種類の解説の JSON を直に読むため。path が `/` で終わらない URL なので、その URL だけに当たり、同じ host のほかの頁には広がらない。URL の字は起きる時に確かめ、`;`・`,`・空白などは受けない）。許しの文の `/licenses/rust-std-COPYRIGHT.html`（外から来た HTML）だけは、より狭い `default-src 'none'` を付ける（何も読ませない）。
- どの答えにも、型の推し量りを止める header（`X-Content-Type-Options: nosniff`）と、referrer を送らせない header（`Referrer-Policy: no-referrer`）を付ける。
- 1 つの問い合わせは 5 秒まで（`/api/rows` だけは 20 秒まで。過ぎれば 503）、本文は 2 MiB まで（超えれば 413）。
- 断る答えは、castlist・pagetray・callboard と同じ形の JSON（header `X-Amzn-Errortype` に型の名、本文に `message`・`code`・`values`）。`Host`・`Origin`・method で断った要求は、記録（stdout）に 1 行残す。
- 動かす時は、host（hexascope を動かす機械）の `127.0.0.1` だけに出す（[動かす](run.md)）。container を起こす・止める・版を上げるのは、roster では DevOps Engineer 担当だけ（repo の設定の `infra.hexascope` は `tpm`）。
