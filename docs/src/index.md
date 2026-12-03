# hexascope

AI の使用量（トークンと額）を、見る人が選んだ欄（次元）で見る画面。

- 画面は Rust と WebAssemblyで作り、hexascope のサーバーが配る。
- データは castlist（アクターの台帳）から読む。hexascope は data を持たない（DB も volume も無い）。止めても、起こし直しても、失う物は無い。

今あるのは:

- 画面（`GET /`）: 選んだ 4 つの欄（X 軸・Y 軸・色・大きさ）の 2D の散布図と、5 つの欄（X 軸・Y 軸・Z 軸・色・大きさ）の回せる 3D の空間（点は GPU で描く）・時の帯（窓と再生）・点の表と字の絞り（[画面](ui.md)）。
- 入口の守り（下の「守り」）。
- 生きているかを答える道（`GET /healthz`。`{"status":"ok","version":…,"now":…,"web":…}`。`web` は、埋め込んだ画面が build した物（`built`）か、代わりの物（`placeholder`）か）。
- `GET /api/rows`（castlist の使用量の行の中継。下の「`/api/rows`」）。画面が読む、ただ 1 つの API。
- 画面と一緒に配る物（wasm に入る crate・font・Rust の std）の許しの文（`GET /licenses/<名>`。[画面](ui.md) の「配る file と CSP」）。

要る castlist の版は 2.1.0 から（`ListUsage`）。castlist に聞く先は、環境変数 `HEXASCOPE_CASTLIST_URL` に書く（無ければ起きない）。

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
  "unpricedModels": [], "mispricedModels": [],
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
| `unpricedModels` | 値段の表（下の「額の内訳」）に無い model の名（行に出た順）。その model の行の額の内訳は 4 つとも 0。無ければ空 |
| `mispricedModels` | 値段の表の額が、記録の額 `costMicroUsd` に丸めの内で合わなかった model の名（行に出た順。表が古い見込み。下の「額の内訳」）。無ければ空 |
| `rows` | 行。列ごとの配列で、行の数はどの列も同じ（例の行は、Opus 5.5 の値段の表どおりの額で、書きはみな 1 時間の物）。`t` は行の `toAt`、`cacheWriteTokens` は 5 分の物と 1 時間の物の和。額は 100 万分の 1 ドル。`cacheReadCostMicroUsd`・`cacheWriteCostMicroUsd`・`outputCostMicroUsd`・`inputCostMicroUsd` は額の内訳（下の「額の内訳」） |

名の引き方は、callboard の使用量の画面と同じ: 役割（`roles`）はアクターのラベル `tpm.role`、課題（`keys`）は `tpm.subject`、無ければ `tpm.key`。どれも無ければ「（無し）」。席（`actors`）はアクターの名（castlist の `<接頭辞>.<番号>`）で、castlist の答えにアクターが付いていない行は「（無し）」。手伝い（subagent）の種類（`agents`）は行の `agent` で、本体の回（`agent` の無い行）は `main`。

### 額の内訳

castlist の行は、合計の額（`costMicroUsd`）だけを持つ。額は roster が席の記録から数えて送る物で、roster の値段の表（`cli/src/usage.ts` の `PRICES`）で回ごとに計算した和。hexascope は同じ値段の表の写し（`crates/core/src/price.rs`）を持ち、行ごとに、記録の額を 4 つ（cache 読み・cache 書き・出力・入力）に割り振る。

- 割り振り方: 行のトークンに値段を掛けた 4 つの素の額（cache 書きは、5 分の物と 1 時間の物を別の値段で足す）の割合で、記録の額を整数で割る。端数は余りの大きい順に 1 µ$ ずつ足し、余りが同じなら cache 読み・cache 書き・出力・入力の順。**4 つの和は、`costMicroUsd` にぴったり合う。**
- 値段は、行の model（名の頭で合わせる）と、行の日（`toAt` の UTC の日）で引く。値段が替わる日の前の行は、前の値段で割る。
- 割増（Haiku 5.5 の長い文脈の 5 倍・速い回の 2 倍）は、1 行の回にみな同じに掛かる（roster は model・速さごとに行を分ける）ので、割合に効かない。ただし Haiku 5.5 で、1 行に、文脈が 10 万を越えた回と越えない回が混ざると、割合は目安になる（合計は合う）。
- **値段の表に無い model の行は、4 つとも 0 で、和は `costMicroUsd` に合わない。** その名を `unpricedModels` に入れる。
- 記録の額が 0 の行（roster が回を数えた時に、roster の値段の表に model が無かった回。roster は額を 0 で送る）は、4 つとも 0（和は合う）。見張らない（hexascope の表のずれではないため）。
- 割り振れない行（トークンが無いのに額が在る・額が負・大きすぎて計算が溢れる。roster の送る行では起きない）は、4 つとも 0 で、和は合わない。その名を `mispricedModels` に入れる。
- 値段のずれの見張り: 行ごとに、値段の表の額（速い回は 2 倍。Haiku 5.5 は 1 倍から 5 倍までの幅）と記録の額を比べ、回ごとの丸めの幅（回の数 × 0.5 µ$ + 1 µ$）を越えて違えば、その model の名を `mispricedModels` に入れる（roster の側で値段が替わり、写しを替え忘れた見込み。その行の内訳は、表の割合で割ったまま）。
- 値段の表は、roster の表と同じに保つ。値段が替わったら、前の行は消さずに、新しい効き始める日の行を足す（roster と同じ決まり）。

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

## 守り

castlist・pagetray・callboard と同じ守りを、hexascope の入口に持つ。

- `Host` が `127.0.0.1`・`localhost`（port は問わない）でない要求は 403（外の site が名前を付け替えて届ける要求を断る物）。
- hexascope は書く道を持たない。`GET`・`HEAD` のほかの要求は、`Origin` が付いていれば 403（browser で開いたほかのページからの書き込みを断る物）、付いていなくても 405。
- 画面（HTML）の応答には Content-Security-Policy を付け、hexascope 自身が配る script と style だけを許す（inline の script と style も断る。入口の HTML は、配る file を指すだけ）。`script-src` には `'wasm-unsafe-eval'` を足してある。画面を WebAssembly で配るためで、wasm を組んで動かすことだけを許し、JavaScript の `eval` は許さない。許しの文の `/licenses/rust-std-COPYRIGHT.html`（外から来た HTML）だけは、より狭い `default-src 'none'` を付ける（何も読ませない）。
- どの答えにも、型の推し量りを止める header（`X-Content-Type-Options: nosniff`）と、referrer を送らせない header（`Referrer-Policy: no-referrer`）を付ける。
- 1 つの問い合わせは 5 秒まで（`/api/rows` だけは 20 秒まで。過ぎれば 503）、本文は 2 MiB まで（超えれば 413）。
- 断る答えは、castlist・pagetray・callboard と同じ形の JSON（header `X-Amzn-Errortype` に型の名、本文に `message`・`code`・`values`）。`Host`・`Origin`・method で断った要求は、記録（stdout）に 1 行残す。
- 動かす時は、host（hexascope を動かす機械）の `127.0.0.1` だけに出す（[動かす](run.md)）。container を起こす・止める・版を上げるのは、roster では DevOps Engineer 担当だけ（repo の設定の `infra.hexascope` は `tpm`）。
