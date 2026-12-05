# 受け渡し（hexascope/1）

hexascope は、どのデータ源（以下「源」）の行でも、同じ形で受け取って描く。この頁は、その形（以下「frame」）と、源に聞く道の決まりを定める。源を作る人向けの手引きは [源を作る](sources.md)。

> [!IMPORTANT]
> **hexascope はデータを持たない**（[概要](index.md) の頭の決まり）。値と、その意味（欄の名・単位・まとめ方）と、見せ方の手がかりは、源（持ち主）が frame に書いて渡す。hexascope は、開いている間だけ読んで描き、覚えない。

- 版: `hexascope/1`（frame の `protocol` の欄）。決まりの変え方は、下の「版」。
- 形を機械で確かめる JSON Schema: [`protocol/hexascope-1.schema.json`](protocol/hexascope-1.schema.json)。
- 例: [`protocol/example-usage.json`](protocol/example-usage.json)（AI の使用量の行。hexascope の中の castlist の翻訳が出す形）。

## 道

源は、HTTP の `GET` を 1 つ持つ（道の path は源が決め、hexascope の設定に書く）。

```text
GET <源の道>?from=<RFC 3339>&to=<RFC 3339>[&next=<頁の印>][&table=<表の名>]
```

- `from`・`to`: 時刻の窓 `[from, to)`（始めは含み、終わりは含まない）。hexascope は UTC のミリ秒にそろえて送る。源は、その窓に入る行を返す（どの時刻の列で窓に入れるかは源が決め、`time` の役の列に書く）。
- `next`: 前の答えの `next`（頁の印）。中身は源が決め、hexascope は読まずにそのまま返す。
- `table`: 源が表をいくつか持つ時の、表の名。無ければ源の既定の表。答えの frame の `table` で名乗る。
- 答え: `200` と `Content-Type: application/json`（引数 `; charset=…` は可）の frame 1 つ。誤りは `2xx` でない答え（本文は問わない。hexascope は `200` のほかの答えと、型の違う答えを、みな読めないとする）。frame は問いに合わせる: `source.name` は設定の源の名、`from`・`to` は問いの `from`・`to` と同じ時刻（字は源がそろえてよい）、問いに `table` があれば frame の `table` も同じ名。合わなければ、hexascope はその答えを読めないとする。hexascope は `GET` しか送らず、`Origin` と browser から来た header は渡さない。`Host` は、設定に書いた聞く先の `<host>:<port>` のまま。
- 守り（hexascope の側）: 時間・同時に読む数（外の源みなで 1 つ）・答えの大きさ（源ごと）の上限を持ち、超えればその源だけを「読めない」（502・503）にする。外の源の答えは 1 度で読み切り、hexascope は切らない（切るのは源の側で、`truncated` で知らせる）。castlist の翻訳だけは、castlist の頁を辿るので、頁の数・行の数でも切る（`truncated`）。上限の数は [概要](index.md) の「上限」と「外の源」。

## frame

```json
{
  "protocol": "hexascope/1",
  "source": {"name": "castlist", "title": {"ja": "AI の使用量", "en": "AI usage"}},
  "table": "usage",
  "from": "2026-12-01T00:00:00.000Z",
  "to": "2026-12-05T00:00:00.000Z",
  "asOf": "2026-12-05T06:00:00.123Z",
  "fields": [
    {"name": "time",  "type": "datetime", "role": "time", "bucket": "PT10M"},
    {"name": "model", "type": "string",   "role": "dimension", "key": true},
    {"name": "cost",  "type": "number",   "role": "measure", "currency": "USD", "agg": "sum"}
  ],
  "values": [
    ["2026-12-01T10:00:00.000Z", "2026-12-01T10:05:00.000Z"],
    ["claude-opus-5-5", "claude-haiku-5-5"],
    [1.2, 0.003]
  ],
  "next": null,
  "truncated": false,
  "hints": {"defaults": {"scatter": {"x": "time", "y": "cost", "color": "model"}}}
}
```

| 欄 | 要るか | 中身 |
|---|---|---|
| `protocol` | 要る | `"hexascope/1"`。hexascope は、受ける版の一覧に無い frame を読まない（その源だけを「読めない」にする） |
| `source` | 要る | `name`（英小文字・数字・`-`。設定の源の名と同じ）・`title`（見せる名。`ja`・`en`。どちらかが無ければ、ある方か `name`） |
| `table` | 任意 | 表の名（英小文字・数字・`-`）。無ければ既定の表 |
| `from`・`to` | 要る | 問いの窓（RFC 3339）。源がそろえた字でよい |
| `asOf` | 任意 | 源が答えた時刻（RFC 3339）。画面の「◯◯ に読めた」に出す |
| `fields` | 要る | 列の記述の並び（下の「列」）。並びは `values` と同じ |
| `values` | 要る | 列ごとの値の配列の配列。どの列も同じ長さ。値の無い所は `null` |
| `next` | 任意 | 次の頁の印（字）。無いか `null` なら、これが終わりの頁 |
| `truncated`・`truncatedBy` | 任意 | 源が自分の上限で切ったか（`truncatedBy` は字。画面に出す訳の手がかり） |
| `hints` | 任意 | 見せ方の手がかり（下の「手がかり」） |

知らない欄は捨てる（下の「版」）。

## 列

```json
{"name": "costPerResponse", "type": "number", "role": "measure", "currency": "USD",
 "agg": {"ratio": ["cost", "turns"]},
 "label": {"ja": "1 リクエストあたりの金額 (USD)", "en": "Cost per request (USD)"}, "log": true}
```

| 欄 | 要るか | 中身 |
|---|---|---|
| `name` | 要る | 列の id（英字で始まり、英字・数字・`_`）。URL の `#x=…` などと `data-` の欄に書く字。frame の中で重ならない |
| `type` | 要る | `datetime`（RFC 3339 の字）・`string`・`integer`・`number` |
| `role` | 要る | `time`（時刻。1 つの frame に 1 つまで。`type` は `datetime`）・`dimension`（名の欄。色・カテゴリの軸）・`measure`（数の欄。`type` は `integer`・`number` だけで、`string` などは誤り。frame を読めない） |
| `label` | 任意 | 見せる名（`ja`・`en`）。画面の言語の字が無ければ、ほかの言語の字、どちらも無ければ画面の訳の file の名、それも無ければ `name` |
| `description` | 任意 | 1 行の説明（`ja`・`en`）。左の盤の欄の選びと大きさの凡例の名に、指を乗せた時に出す（[画面](ui.md) の「凡例の注と欄の説明」） |
| `term` | 任意 | 列の意味を説明する用語の項の画面の絶対 URL（例 `http://127.0.0.1:8808/glossary/castlist.api-request`）。scheme は小文字の `http` か `https`。画面は host を開く前に字で見せるので、見せる host と開く host がずれる物は受けず、`term` だけを捨てる（列は読む）: host（と port）は ASCII の字だけ（名は `A-Z a-z 0-9 . -`、IPv6 は `[…]`、port は数字。国際化した domain は punycode の `xn--` で書く。利用者の名の `@` と `%` も受けない）・URL のどこにも空白・制御の字・見えない書式の字（U+200B〜U+200F・U+202A〜U+202E・U+2060〜U+2064・U+2066〜U+2069・U+FEFF）・`\` を含まない。path の ASCII でない字（日本語の目印など）は受ける。画面は link を新しい tab で開くだけで、先を読まない（CSP は変わらない。結びは源が持つ。[源を作る](sources.md) の「用語集と結ぶ」） |
| `unit` | 任意 | 単位（[UCUM](https://ucum.org/) の字。例 `h`・`min`・`{token}`・`{turn}`）。同じ単位の数の軸どうしは、1 単位の長さをそろえられる |
| `currency` | 任意 | 金額の通貨（ISO 4217。例 `USD`）。UCUM に通貨は無いので、`unit` とは別に書く（両方は書かない）。目盛りと点の字に通貨の印を付ける。同じ通貨の数の軸どうしも、1 単位の長さをそろえられる（`unit` の列と `currency` の列どうしは、そろえない） |
| `log` | 任意 | 既定で log の軸にするか（数の欄だけ。無ければ偽） |
| `floor` | 任意 | log の軸の下の端（正の数）。これより小さい値（0 と負も）は、log の軸ではここに寄せる。無ければ 1 |
| `decimals` | 任意 | 点と表の字の、小数の桁。数 `n`（いつも `n` 桁）か、幅 `{"min": m, "max": M}`（`m` 桁から始め、値の大きさが `10^-桁` より小さい間は 2 桁ずつ増やし、`M` で止める。値が 0 なら `m` 桁。例 `{"min": 2, "max": 6}` は `$1.25`・`$0.0031`・`$0.000004`・`$0.00`）。無ければ、`integer` は 0 桁で 3 桁ごとに区切り、`number` は短い字（`12k`・`3.4M`・`0.0015`） |
| `bucket` | 任意 | `time` の列だけ。点に束ねる時の枠（ISO 8601 の長さ。例 `PT10M`）。無ければ束ねない |
| `key` | 任意 | `dimension` の列だけ。真なら、束ねる時の鍵（同じ鍵の行を 1 つの点にする）。画面が点を見分ける（読み直しで同じ点を選んだままにする）のにも使う。鍵の列も時刻の列の `bucket` も無い frame では、行ごとに 1 点で、同じ時刻の点（時刻の列も無ければ、どの点も）は見分けられない |
| `hidden` | 任意 | 真なら、束ねと結びの鍵には使うが、画面の欄の選び・絞り・表には出さない（無ければ偽）。名で重なりうる物の id など（例の `actorId`: 席の名は出し手の違うアクターで重なりうるので、席は id で束ね、名は `latest` で見せる） |
| `agg` | 任意 | 束ねる時のまとめ方（下の「まとめ方」） |

### まとめ方

hexascope は、`bucket` の枠と `key` の列がみな同じ行を、1 つの点に束ねる（`bucket` も `key` も無ければ、行ごとに 1 点）。列ごとのまとめ方は `agg` で決める。`time` の列には `agg` を書かない（時刻は下の決まりで取る。知っている語なら `latest` でも誤りで、frame を読めない。知らない語は、ほかの列と同じく列ごと捨てる。下の「版」）。

| `agg` | 使える役 | 束ねた値 |
|---|---|---|
| `sum` | `measure` | 足す（無ければ、これ） |
| `max`・`min` | `measure` | 大きい方・小さい方 |
| `latest` | `dimension`・`measure` | 時刻の遅い行の値（`dimension` で `key` でない列は、無ければ、これ） |
| `median` | `measure` | 束ねない数（中央値のような、足せない数）。束ねが起きた点では値を出さない（`null`）。足せない数を束ねるのは源の仕事 |
| `{"ratio": ["<分子の列>", "<分母の列>"]}` | `measure` | 束ねた後に、分子 ÷ 分母で出す（分子か分母が `null` か、分母が 0 なら `null`。画面は「—」と書き、log の軸では下の端に置く）。分子と分母は、ほかの、比でない `measure` の列だけ（無い列・`measure` でない列・自分・比の列を指せば誤りで、frame を読めない）。**値を持たない**（`values` のその列は `null` の並びでよく、送られても捨てる） |

- `bucket` の枠は、UTC の `1970-01-01T00:00:00Z` から数える（問いの `from` からではない。`PT10M` なら、どの時の 0・10・20…分で区切る）。日を越える長さ（`P1D` など）も、同じく 1970-01-01 から数える。週・月のような暦の長さ（`P1W`・`P1M`）は、決めるまで受けない（`bucket` の無い列として読む）。
- 時刻の列は、束ねた点のうち遅い時刻を取る。`latest` は、その遅い時刻の行の値。同じ時刻の行が 2 つ以上なら、先に来た行（`values` の前の方）の値。

## 手がかり

見せ方の手がかりは、**初めの見え方だけ**を決める。見る人の選び（左の盤）と、入口の URL の `#` の引数が、いつも手がかりに勝つ。知らない語は捨てる。

```json
"hints": {
  "defaults": {
    "scatter": {"x": "time", "y": "cost", "color": "model", "size": "outputTokens"},
    "space": {"x": "model", "y": "role", "z": "outputTokens", "color": "cost", "size": "turns"}
  },
  "primary": "cost",
  "explain": {"field": "agent", "docs": "https://uraitakahito.github.io/roster/agents.json"},
  "views": ["scatter", "space"]
}
```

| 欄 | 中身 |
|---|---|
| `defaults` | 画面ごとの初めの割り当て（`scatter`: `x`・`y`・`color`・`size`。`space`: `x`・`y`・`z`・`color`・`size`）。値は列の `name`。`size` は `measure` の列だけ、`x`・`y`・`z`・`color` はどの役の列も（`dimension` も `time` も）指せる。無い列・役の合わない列（`size` に `measure` でない列）は捨て、画面は隠した列（`hidden`）も当てない。捨てた置き場は、hexascope の一般の決め方（時刻の列・初めの `measure`・初めの `dimension`）で埋める。画面の URL（`#`）で書いた欄が先で、初めの答えにだけ効く（読み直しでは人の選びを保つ） |
| `primary` | 主の量（隠していない `measure` の列）。隠した列・`measure` でない列・無い列なら捨てる（書かれなかったのと同じ）。時の帯の棒と、カテゴリの並び（大きい順）に使う。無ければ点の数。表の初めの並べ替え（大きい順）にも使い、無ければ表は並べ替えない（frame の行の順） |
| `explain` | 名の欄に解説を結ぶ: `field`（`dimension` の列）・`docs`（解説の JSON の URL。形は [画面](ui.md) の「手伝いの種類の解説」）。**hexascope の設定で許した URL（`HEXASCOPE_AGENT_DOCS_URL`）と同じ時だけ使い、違えば捨てる**（ブラウザが読む先を源に決めさせない。CSP は変わらない） |
| `views` | 出してよい画面（`scatter`・`space`）。無ければ両方。知らない語は捨て、みな捨てられたら書かれなかったのと同じ（両方）。時の帯と表は、どの画面にも付く部品なので、ここには書かない |

## 版

- `hexascope/1` の中では、**任意の欄と、決まった欄の語を足すだけ**にする。hexascope は知らない欄を捨て、列の `type`・`role`・`agg` に知らない語があれば**その列だけを捨てる**（frame は読む。`agg` の比が捨てた列を指せば、比の列も捨てる）。捨てる列も、`name`（字と重なり）と `values` の長さ（ほかの列と同じか）は確かめ、合わなければ誤り（frame を読めない）。ほかの欄は見ない。手がかりの知らない語も捨てる。だから、古い hexascope も新しい源を読め、新しい hexascope も古い源を読める。
- JSON Schema は、今の版の語で閉じてある（源の作り手が、今の hexascope が読む形かを確かめるため）。語を足した時は、Schema も一緒に足す。
- 欄の意味を替える・欄を要る物にする・答えの頭の形を替える（1 つの答えに frame をいくつも入れる など）時は、`hexascope/2` にする。hexascope は受ける版の一覧を持ち、受けない版の源だけを「読めない」にする。
- 後の版で足す見込みの語（今は捨てる）: 列の `entity`（何の鍵か）と、手がかりの `joined`（源と源の結び）。

## hexascope の中の翻訳

castlist は、この形で答えない。hexascope の server の中の翻訳が、castlist の `ListUsage` の行を、この形（表 `usage`）にして画面に渡す（例: [`protocol/example-usage.json`](protocol/example-usage.json)）。castlist の repo は変えない。

server は、その frame を `GET /api/frame?from=<RFC 3339>&to=<RFC 3339>` で返す（[概要](index.md) の「`/api/frame`」。`?source=<名>` を付けると、設定 `HEXASCOPE_SOURCES` の外の源の frame を、確かめてからそのまま返す。[概要](index.md) の「外の源」）。castlist の読み方（窓・頁）と上限は、[概要](index.md) の「`/api/frame`」と「上限」。席の id（`actorId`）は castlist のアクターの id、解説の結び（`hints.explain`）は hexascope の設定 `HEXASCOPE_AGENT_DOCS_URL` の URL（設定が無ければ書かない）。
