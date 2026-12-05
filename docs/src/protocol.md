# 受け渡し（hexascope/1）

hexascope は、どのデータ源（以下「源」）の行でも、同じ形で受け取って描く。この頁は、その形（以下「frame」）と、源に聞く道の決まりを定める。源を作る人向けの手引きは [源を作る](sources.md)。

> [!IMPORTANT]
> **hexascope はデータを持たない**（[概要](index.md) の頭の決まり）。値と、その意味（欄の名・単位・まとめ方）と、見せ方の手がかりは、源（持ち主）が frame に書いて渡す。hexascope は、開いている間だけ読んで描き、覚えない。

- 版: `hexascope/1`（frame の `protocol` の欄）。決まりの変え方は、下の「版」。
- 形を機械で確かめる JSON Schema: [`protocol/hexascope-1.schema.json`](protocol/hexascope-1.schema.json)。
- 例: [`protocol/example-usage.json`](protocol/example-usage.json)（AI の使用量の行。hexascope の中の castlist の翻訳が出す形）。結びの例: [`protocol/example-issues.json`](protocol/example-issues.json)・[`protocol/example-events.json`](protocol/example-events.json)（1 つの源の 2 つの表。下の「表と結び」）。

## 道

源は、HTTP の `GET` を 1 つ持つ（道の path は源が決め、hexascope の設定に書く）。

```text
GET <源の道>?from=<RFC 3339>&to=<RFC 3339>[&next=<頁の印>][&table=<表の名>]
```

- `from`・`to`: 時刻の窓 `[from, to)`（始めは含み、終わりは含まない）。hexascope は UTC のミリ秒にそろえて送る。源は、その窓に入る行を返す（どの時刻の列で窓に入れるかは源が決め、`time` の役の列に書く）。
- `next`: 前の答えの `next`（頁の印）。中身は源が決め、hexascope は読まずにそのまま返す。
- `table`: 源が表をいくつか持つ時の、表の名。無ければ源の既定の表。答えの frame の `table` で名乗る（下の「表と結び」）。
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
 "agg": {"ratio": ["cost", "apiRequestCount"]},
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
| `unit` | 任意 | 単位（[UCUM](https://ucum.org/) の字。例 `h`・`min`・`{token}`・`{request}`）。同じ単位の数の軸どうしは、1 単位の長さをそろえられる |
| `currency` | 任意 | 金額の通貨（ISO 4217。例 `USD`）。UCUM に通貨は無いので、`unit` とは別に書く（両方は書かない）。目盛りと点の字に通貨の印を付ける。同じ通貨の数の軸どうしも、1 単位の長さをそろえられる（`unit` の列と `currency` の列どうしは、そろえない） |
| `log` | 任意 | 既定で log の軸にするか（数の欄だけ。無ければ偽） |
| `floor` | 任意 | log の軸の下の端（正の数）。これより小さい値（0 と負も）は、log の軸ではここに寄せる。無ければ 1 |
| `decimals` | 任意 | 点と表の字の、小数の桁。数 `n`（いつも `n` 桁）か、幅 `{"min": m, "max": M}`（`m` 桁から始め、値の大きさが `10^-桁` より小さい間は 2 桁ずつ増やし、`M` で止める。値が 0 なら `m` 桁。例 `{"min": 2, "max": 6}` は `$1.25`・`$0.0031`・`$0.000004`・`$0.00`）。無ければ、`integer` は 0 桁で 3 桁ごとに区切り、`number` は短い字（`12k`・`3.4M`・`0.0015`） |
| `bucket` | 任意 | `time` の列だけ。点に束ねる時の枠（ISO 8601 の長さ。例 `PT10M`）。無ければ束ねない |
| `key` | 任意 | `dimension` の列だけ。真なら、束ねる時の鍵（同じ鍵の行を 1 つの点にする）。画面が点を見分ける（読み直しで同じ点を選んだままにする）のにも使う。鍵の列も時刻の列の `bucket` も無い frame では、行ごとに 1 点で、同じ時刻の点（時刻の列も無ければ、どの点も）は見分けられない |
| `entity` | 任意 | `dimension` の列だけ。その列の値が何の鍵か（英小文字で始まり、英小文字・数字・`-`。例 `actor`・`issue`）。手がかりの `joined` で名を付けた結びが、同じ `entity` の列どうしで等しい値をつなぐ（下の「表と結び」）。値は字か整数（`type` が `string`・`integer`）。`dimension` でない列・`type` の合わない列・字でない物なら `entity` だけを捨てる（列は読む）。1 つの frame で同じ `entity` を 2 つ以上の列に書けば、前の列だけを鍵にし、後の列の `entity` は捨てる。束ねの鍵（`key`）とは別で、点の束ね方は変えない |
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
    "space": {"x": "model", "y": "role", "z": "outputTokens", "color": "cost", "size": "apiRequestCount"}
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
| `explain` | 名の欄に解説を結ぶ: `field`（`dimension` の列）・`docs`（解説の JSON の URL。形は [画面](ui.md) の「agent type の解説」）。**hexascope の設定で許した URL（`HEXASCOPE_AGENT_DOCS_URL`）と同じ時だけ使い、違えば捨てる**（ブラウザが読む先を源に決めさせない。CSP は変わらない） |
| `views` | 出してよい画面（`scatter`・`space`）。無ければ両方。知らない語は捨て、みな捨てられたら書かれなかったのと同じ（両方）。時の帯と表は、どの画面にも付く部品なので、ここには書かない |
| `joined` | 名を付けた結びの並び（下の「表と結び」）。初めの見え方でなく、点の種類を足す手がかり |

## 表と結び

### 表

1 つの源は、表をいくつか持てる（例: 課題の源の、課題の表 `issues` と出来事の表 `events`）。

- 答え 1 つは frame 1 つ（表 1 つ）のまま。hexascope は表ごとに道の引数 `?table=<名>` で聞き、源は frame の `table` で名乗る（上の「道」）。`?table=` の無い問いの答えが、源の既定の表。
- hexascope の server は、源の表の一覧を、`GET /api/sources` の答えの源ごとの任意の欄 `tables` で画面に渡す（今の server が書くのは castlist の表の一覧だけ。答えの形は [概要](index.md) の「`/api/sources`」）:

  ```json
  {"sources": [
    {"name": "castlist", "kind": "builtin", "tables": [{"name": "usage", "label": {"ja": "使用量", "en": "Usage"}}, {"name": "events", "label": {"ja": "出来事", "en": "Events"}}]},
    {"name": "tracker", "kind": "external"}
  ]}
  ```

  `tables` の各項は、`name`（表の名。frame の `table` と同じ字）と `label`（見せる名。`ja`・`en`。任意）。並びの初めが既定の表。`tables` の無い源は、hexascope が表の一覧を知らない源で、既定の表と、結びが名指す表を、そのまま聞く。
- 版は `hexascope/1` のまま（源の答えの頭の形は替わらない。1 つの答えに frame をいくつも入れる形は `hexascope/2`。下の「版」）。

### 結び

源は、列の `entity` で「この列の値は何の鍵か」を述べ、手がかりの `joined` で結びに名を付ける。hexascope の画面は、**名を付けた結びだけ**を結ぶ。同じ `entity` の表が在っても、名の無い組は結ばない（源が増えても、意図しない組が増えない）。「この列は何の鍵か」は源が持ち、hexascope が持つのは結び方（計算の仕方）だけ。結ぶのは画面で、hexascope は結んだ物も覚えない。

```json
"hints": {
  "joined": [
    {
      "id": "issue-cost",
      "label": {"ja": "課題ごとの見積もりと額", "en": "Estimates and cost by issue"},
      "tables": [
        {"source": "tracker", "table": "issues", "within": "createdAt"},
        {"source": "tracker", "table": "events"},
        {"source": "ai-cost", "table": "usage"}
      ],
      "on": "issue",
      "require": {"left": 0}
    }
  ]
}
```

| 欄 | 要るか | 中身 |
|---|---|---|
| `id` | 要る | 結びの id（英小文字で始まり、英小文字・数字・`-`）。画面の URL に書く字 |
| `label` | 任意 | 見せる名（`ja`・`en`）。画面の言語の字が無ければ、ほかの言語の字、どちらも無ければ `id` |
| `tables` | 要る | 結ぶ表の並び（2 つ以上）。各項は `source`（源の名）・`table`（表の名。無ければ、その源の既定の表）・`within`（任意。期間の絞りの列の名。下の「結び方」の 1）。同じ源の別の表も、別の源の表も並べられる。同じ表を 2 度は並べない |
| `on` | 要る | 結ぶ鍵の `entity` の名。どの表の frame にも、この `entity` の列が要る |
| `require` | 任意 | どの鍵を点にするか。`"all"`（どの表にも在る鍵だけ。無ければ、これ）・`"any"`（どれかの表に在る鍵）・`{"left": n}`（`tables` の n 番目（0 から数える）の表に在る鍵をみな残し、ほかの表の値は、その鍵に付けるだけ）。`left` は番号で書く（表の名は源をまたぐと重なりうるため） |

#### 結び方（束ねてから結ぶ）

1. **期間の絞り**: `within` を書いた表は、その列の値が問いの窓 `[from, to)`（その表の frame の `from`・`to`。問いと同じ時刻）に入る行だけを使う（値が `null` の行も使わない）。`within` の列は、その表の `type` が `datetime` の列（`time` の役でなくてよい）。書かない表は、源が返した行をみな使う（源は、自分の `time` の列で窓に入れて返している）。源が窓に入れる時刻と、結びで見たい時刻が違う時に書く（課題を「更新した時刻」で返すが、結びでは「この窓に作った課題」だけを見る など）。絞りで外した行は、結べなかった物にも数えない。
2. **表ごとに束ねる**: 表ごとに、`on` の列の値（鍵）が同じ行を 1 行に束ねる。列のまとめ方は、その列の `agg`（上の「まとめ方」と同じ決まり。`latest` は時刻の遅い行の値、`median` は 2 行以上を束ねた鍵で `null`）。結びでは、表の `key` の列と `bucket` は使わない（鍵は `on` の列だけ）。
3. **鍵の等しさで結ぶ**: 束ねた行どうしを、鍵の値が等しい物でつなぐ。字は字のまま比べ（大小・空白をそろえない）、型の違う値（`"7"` と `7`）は等しくない。どの表も鍵ごとに 1 行なので、多対多の組でも数が二重に足されない（素の行どうしは結ばない）。
4. **点**: `require` で残した鍵ごとに 1 点。点の数は、残した鍵の数。その鍵の無い表の列は `null`（`sum` の列も 0 でなく `null`。画面は「—」と書く）。
5. **比**: 比の列（`agg` の `ratio`）は、結んだ後に、点の分子と分母（同じ表の、鍵ごとに束ねた値）で出す（行ごとの比を均さない）。分子と分母は、今は同じ表の列だけ（表をまたぐ比は書けない）。
6. **結べなかった物**: 表ごとに、次の 2 種類を数え、画面の注に出す。
   - **鍵の無い行**: 期間の絞りの後で、`on` の列が `null` の行。
   - **相手の無い鍵**: その表に在るが、点にならなかった鍵（`"all"` なら、ほかのどれかの表に無い鍵。`{"left": n}` なら、n 番目の表に無い、ほかの表の鍵。`"any"` では無い）。

   数は、その表の主の量（その表の frame の `hints.primary`）の和。主の量が無いか、主の量の `agg` が `sum` でなければ、行の数。
7. **結んだ点の列**: 結んだ点は、次の列を持つ（画面の欄の id・URL の `#x=` などに書く字・`data-` の欄の字は、この id）。
   - **鍵の列**: `on` の列は 1 つにまとめ、id は `on` の名（例 `issue`）。label は、その鍵の列を初めに持つ表の列の label。`entity` を残すのは、この列だけ。結んだ点の鍵（束ねの鍵・画面が点を見分ける鍵）は、この列だけ（表の `key` の列と `bucket` は使わない）。表によって鍵の列の型が違う時（ある表は `string`、ある表は `integer`。`"any"` の時だけ点が混ざる）は、型の違う鍵は別の点で、鍵の列は字の列にして見せる（`"7"` と `7` は同じ字 `7` に見えるが別の点）。この時は、鍵の列を束ねの鍵にせず、型の分かる字（`s:7`・`n:7`）の隠した列 `<on>.key`（例 `issue.key`）を束ねの鍵にする（画面は、読み直しでも選んだ点を見分けられる）。源は、同じ `entity` の列の型をそろえる。
   - **ほかの列**: みな `<表の番号>.<列の名>`（番号は `tables` の並びで 0 から。例 `0.cost`・`1.count`）。表どうしで名が重なっても、id は重ならない。この id は、列の `name` の決まりの外の字（数字で始まる・`.`）をわざと使うので、源の列の名とも重ならない（画面の中と URL だけの id で、JSON の frame には書かない）。label・`hidden`・`log`・`unit`・`currency`・`decimals` は列ごとに引き継ぎ、画面は名に表の名を添える。ほかの表の `entity` の列は、ふつうの `dimension` の列になる。
   - **時刻**: 結んだ点の時刻（時の帯・時の窓・選んだ点の鍵の時刻）は、`require` が `{"left": n}` なら n 番目の表の、ほかは `tables` の並びで初めに `time` の列を持つ表の、鍵ごとに束ねた時刻（遅い方）。`left` の表に `time` の列が無ければ、`tables` の並びで初めに `time` の列を持つ表に寄せる。ほかの表の `time` の列は、`<表の番号>.<列の名>` の `datetime` の `dimension` の列として残る。どの表にも `time` の列が無ければ、時刻の無い点。
     時刻を決める表に時刻の無い点（`"any"` で、その表に鍵の無い点など）は、`tables` の並びで、時刻を決めた表のほかの、初めにその鍵と `time` の列を持つ表の、鍵ごとに束ねた時刻で埋める（時刻を決めた表より前の表も見る）。どの表にも無ければ時刻の無い点で、画面はその点を捨てない（時の帯には載らないが、点の数・結べなかった物の数と食い違わない）。
   - **主の量**: 結んだ点の主の量は、時刻を決めた表（上の「時刻」。`left` の表に `time` の列が無くて寄せた時は、寄せた先の表）の `hints.primary` の列（`<表の番号>.<列の名>`）。その表に主の量が無ければ無い。どの表にも `time` の列が無ければ、`left` の表（`left` でなければ初めの表）の主の量。
   - **答えた時刻**: 結んだ点の `asOf`（画面の「◯◯ に読めた」）は、結ぶ表の `asOf` のいちばん古い時刻。どれかの表に `asOf` が無ければ無い。
8. **途中まで**: 結びに入る表のどれかが途中まで（`truncated`）なら、結んだ点も途中まで（相手の無い鍵と、結べなかった物の数が増えうる）。画面は、どの表が途中までかを帯に出す。

#### だれが述べるか・捨てる結び

- `joined` は、その結びの `tables` に入る表の frame の手がかりに書く。どの表の frame でもよく、2 つ以上の表が同じ結びを書いてもよい。自分の表を含まない結びは捨てる（源は、ほかの源どうしの結びを述べない）。表は、源の名と表の名の字で照らす。frame の `table` と結びの項の `table` がどちらも無ければ、既定の表どうしで等しい。片方だけ無ければ、無い方を源の表の一覧（`/api/sources` の `tables`）の初めの名で埋めて照らし、一覧が無ければ違う表とみなす。
- 同じ `id` の結びが 2 つ以上届いた時（同じ frame の中でも、別の源からでも）、中身（`label` も含めて、みな）が同じなら 1 つの結び。違えば、その `id` の結びをみな捨てる（どれが先に届いたかで、結びが変わらないように）。
- 悪い結びは、**その結びだけ**を捨てる（frame は読み、ほかの結びも使う）: 要る欄（`id`・`tables`・`on`）が無いか形が違う・`label` の形が違う（object でない・`ja`・`en` が字でない）・`tables` が 2 つに足りない・同じ表を 2 度並べた（表の名を書かない項は、源の表の一覧の初めの名で埋めて照らす。一覧の無い源の、表の名を書かない項は、ほかの項と違う表とみなす）・`require` が知らない語か、`left` の番号が `tables` の外。結びの中の知らない欄は捨てる。
- 知らない表を指す結びも、その結びだけを捨てる: hexascope の源の一覧に無い源の表、または表の一覧（`/api/sources` の `tables`）を持つ源の、一覧に無い表。
- 結ぶ時に、どれかの表の frame に `on` の `entity` の列が無い・`within` の列が無いか `datetime` でない・その表を読めない時は、その結びを描かず、訳を画面に出す。

## 版

- `hexascope/1` の中では、**任意の欄と、決まった欄の語を足すだけ**にする。hexascope は知らない欄を捨て、列の `type`・`role`・`agg` に知らない語があれば**その列だけを捨てる**（frame は読む。`agg` の比が捨てた列を指せば、比の列も捨てる）。捨てる列も、`name`（字と重なり）と `values` の長さ（ほかの列と同じか）は確かめ、合わなければ誤り（frame を読めない）。ほかの欄は見ない。手がかりの知らない語も捨てる。だから、古い hexascope も新しい源を読め、新しい hexascope も古い源を読める。
- JSON Schema は、今の版の語で閉じてある（源の作り手が、今の hexascope が読む形かを確かめるため）。語を足した時は、Schema も一緒に足す。
- 欄の意味を替える・欄を要る物にする・答えの頭の形を替える（1 つの答えに frame をいくつも入れる など）時は、`hexascope/2` にする。hexascope は受ける版の一覧を持ち、受けない版の源だけを「読めない」にする。
- 列の `entity` と手がかりの `joined`（上の「表と結び」）は、`hexascope/1` に足した語。今の版の hexascope の画面は、読んだ frame が述べた結びを左の盤の点の種類に出し、選ぶと結びの表を読んで結ぶ（[画面](ui.md) の「点の種類」）。画面が手がかりを読むのは源の既定の表の frame と結びの表の frame だけ。表は、源の表の一覧（`/api/sources` の `tables`）で照らす（上の「だれが述べるか・捨てる結び」。`tables` の無い源は、表の一覧を知らない源）。hexascope の中の castlist の翻訳は、使用量の表と出来事の表の frame に書く（下の「hexascope の中の翻訳」）。後の版で足す見込みの物: 時の枠（ISO の週など）で結ぶ形・表をまたぐ比・結んだ点の初めの割り当て（今は、画面の一般の決め方で埋める）。

## hexascope の中の翻訳

castlist は、この形で答えない。hexascope の server の中の翻訳が、castlist の `ListUsage` の行を、この形（表 `usage`。castlist の既定の表）にして画面に渡す（例: [`protocol/example-usage.json`](protocol/example-usage.json)）。`?table=events` なら、castlist の `ListEvents` の出来事を表 `events` にして渡す。castlist の repo は変えない。

server は、その frame を `GET /api/frame?from=<RFC 3339>&to=<RFC 3339>` で返す（[概要](index.md) の「`/api/frame`」。`?source=<名>` を付けると、設定 `HEXASCOPE_SOURCES` の外の源の frame を、確かめてからそのまま返す。[概要](index.md) の「外の源」）。castlist の読み方（窓・頁）と上限は、[概要](index.md) の「`/api/frame`」と「上限」。席の id（`actorId`）は castlist のアクターの id、解説の結び（`hints.explain`）は hexascope の設定 `HEXASCOPE_AGENT_DOCS_URL` の URL（設定が無ければ書かない）。

castlist の 2 つの表は、席（アクター）で結べる本物の組: 使用量の表の席の id の列 `actorId` と、出来事の表の席の id の列 `actorId` は、どちらも `entity: "actor"` を持ち、どちらの frame の手がかりにも、同じ結び `usage-events`（`tables` は `castlist` の `usage` と `events`・`on` は `actor`・`require` は `{"left": 0}`。使用量の席をみな残し、席ごとの出来事の数を付ける）を書く。鍵は席の id で、席の名（`actor`）ではない（出し手の違うアクターは同じ名を持ちうるので、名で結ぶと別の席を 1 つに束ねる）。どちらも castlist の表なので、源をまたぐ結び（片方の源が落ちる など）は、この組では起きない。出来事の表の列・上限・窓は、[概要](index.md) の「出来事の表」。`/api/sources` の castlist の項は、表の一覧 `tables`（`usage`・`events`。初めが既定の表）を持つ。
