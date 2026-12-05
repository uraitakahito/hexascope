# 源を作る

hexascope に、新しいデータ源（以下「源」）を見せたい人向けの手引き。形の決まりは [受け渡し](protocol.md)。ここには、作り方と確かめ方を置く。

> [!NOTE]
> 源を足す設定（源の一覧）は、hexascope の次の版で足す（t-uh32 の段 2）。今の版が読む源は castlist だけ（hexascope の中の翻訳で読む）。

## いちばん小さい源

時刻・名の欄 1 つ・数の欄 1 つの源。`GET` に、窓 `[from, to)` の行を frame で返すだけでよい。

```json
{
  "protocol": "hexascope/1",
  "source": {"name": "ci-runs", "title": {"ja": "CI の回", "en": "CI runs"}},
  "from": "2026-12-01T00:00:00.000Z",
  "to": "2026-12-08T00:00:00.000Z",
  "fields": [
    {"name": "time", "type": "datetime", "role": "time"},
    {"name": "repo", "type": "string", "role": "dimension"},
    {"name": "minutes", "type": "number", "role": "measure", "unit": "min", "log": true}
  ],
  "values": [
    ["2026-12-01T09:00:00.000Z", "2026-12-01T09:30:00.000Z"],
    ["uraitakahito/hexascope", "uraitakahito/roster"],
    [12.5, 4.0]
  ]
}
```

同じ物: [`protocol/example-minimal.json`](protocol/example-minimal.json)

- これで、散布図（横 = 時刻・縦 = 分・色 = repo）と、空間・時の帯・表・字の絞りが、そのまま使える。
- `hints` を書かなければ、hexascope の一般の決め方で初めの割り当てを選ぶ。

## 列の意味の選び方

| 列の中身 | 書き方 |
|---|---|
| 時刻（窓に入れる時刻） | `"role": "time"`。行を枠で束ねたいなら `"bucket": "PT10M"` など |
| 名（誰・何・どこ） | `"role": "dimension"`。束ねる時に分けたい名は `"key": true`、束ねた点で遅い行の名を出せばよい物は書かない（`latest`） |
| 足せる数（金額・回数・トークン・時間の和） | `"role": "measure", "agg": "sum"`（既定） |
| 最大・最小に意味がある数（最大の total input tokens など） | `"agg": "max"`・`"min"` |
| 比（1 リクエストあたりの金額・失敗率） | 分子と分母を足せる数の列で送り、比の列は `"agg": {"ratio": ["分子", "分母"]}`。比の列の値は送らない（`null`） |
| 足せない数（中央値・分位） | `"agg": "median"`。hexascope は束ねが起きた点で値を出さないので、要る細かさで源が出す |
| 金額 | `"currency": "USD"`（`unit` は書かない） |
| ほかの単位 | `"unit"` に UCUM の字（`h`・`min`・`By`・`{token}` など）。同じ字の数の軸どうしは、1 単位の長さをそろえられる |
| 裾の長い数 | `"log": true`（初めの軸を log に） |

見せる名は `label`（`ja`・`en`）に書く。意味は源が持つ（hexascope はデータも意味も持たない）。

## 手がかりの書き方

```json
"hints": {
  "defaults": {"scatter": {"x": "time", "y": "minutes", "color": "repo"}},
  "primary": "minutes",
  "views": ["scatter", "space"]
}
```

- 初めの見え方だけを決める。見る人の選びと URL の `#` が、いつも勝つ。
- `explain`（名の欄の解説）は、hexascope の設定で許した解説の URL と同じ時だけ使う。

## 頁と上限

- 行が多ければ、答えに `next`（頁の印）を付け、hexascope が `&next=<印>` で次の頁を聞く。印の中身は源が決める。
- hexascope は、時間・頁の数・行の数・答えの大きさに上限を持つ。超えた分は読まずに「途中まで」と出す。上限の数は [概要](index.md) の「上限」。
- 源が自分の上限で切った時は、`"truncated": true` を付ける。

## 守り

- 源は `GET` だけを受ければよい（hexascope は書き込まない）。
- hexascope は、源の答えを覚えない（控えも cache も持たない）。開いている間だけ読む。
- 答えに秘密（token・個人の情報）を入れない。画面に出る物は、見る人みなが見る。

## 確かめ方

1. frame が形に合うかを、JSON Schema（[`protocol/hexascope-1.schema.json`](protocol/hexascope-1.schema.json)）で確かめる。例: `check-jsonschema --schemafile hexascope-1.schema.json answer.json`。
2. 列の数と `values` の数、各列の長さが同じかを見る（JSON Schema では書けないので、hexascope が確かめ、合わなければ「読めない」にする）。
3. 手元の hexascope に向けて、画面で見る（源の一覧の設定は、次の版から）。
