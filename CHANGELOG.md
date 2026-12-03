# 変えたこと

版ごとに、画面と、呼ぶ先（castlist）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。

## Unreleased

four-keys（開発の 4 つの数）を読む中継と設定を足す版（t-9gxu）。server の側（段 H1）と、画面の課題の点（段 H3a）と、週の数の行と「記した物だけ」（段 H3b）。欄・`/api/rows`・URL の引数・呼ぶ先の castlist の要る版（2.3.0 から）・口（8080）は 0.15.0 と同じ。

- **口が 1 つ増えた**: `GET /api/four-keys?from&to`。four-keys の `ListChanges`・`GetMetrics`（既定と `recordedOnly=true`）の 3 つを同じ `from`・`to` で並べて読み、変更（`repo`・`number`・`issueKey`・`leadTimeHours`・`mergedAt`・`deployedAt`）と repo・週ごとの数（デプロイ・障害・推し量りの障害・記した物だけのデプロイと障害）を写して返す。覚えない。聞く先が無ければ 404、聞けなければ 502、込んでいれば 503。変更は 20,000 までで、越えれば `truncated`。
- **`/api/config` に欄が 2 つ増えた**: `fourKeys`（four-keys に聞く先が在るか）・`callboardLink`（callboard への link の頭）。
- **設定が 2 つ増えた**（どちらも任意）: `HEXASCOPE_FOUR_KEYS_URL`（four-keys に聞く先。`http://<host>:<port>`）・`HEXASCOPE_CALLBOARD_LINK_URL`（既定 `http://127.0.0.1:8803`）。起きた時の行に `four_keys=…`・`callboard_link=…` が増えた。
- **呼ぶ先の four-keys は 0.1.1 から**（定義を v0.1.1 の tag から取り、呼ぶ側の crate `crates/four-keys-client/` を作った）。four-keys を読まないなら、要らない。
- **課題の点と週の数の計算**（画面はまだ出さない。t-9gxu の段 H2）: 芯（`crates/core`）に、席の課題の Key（名の表の値を `.` の前で切る。`/api/rows` は変えない）で額と four-keys の変更を結ぶ計算と、週ごとに repo を足す計算（推し量りのデプロイ・変更障害率の出し直し・リードタイムの中央・端の週の「途中」）を足した（本の「画面」の「課題の点と週の数（計算）」）。
- **点の種類「課題」**（t-9gxu の段 H3a）: 左の盤の頭に点の種類の切り替え（使用量・課題）。課題は、`/api/config` の `fourKeys` が真で、`/api/four-keys`（行と同じ期間で読む）を読めた時だけ選べる（設定が無い・読めない時は訳を出す）。課題の点は、散布図（既定は横 = リードタイムの中央（log）・縦 = 額（log）・大きさ = 変更の数。吹き出しに Key と 4 つの欄）と、課題の欄の表（Key・変更の数・リードタイム・額・repo）に出し、空間には出さない（訳の字）。時の窓と絞りは掛けない。選びは課題の Key で、使用量の点の選びとは別に残る。右の盤に選んだ課題の中身・変更の一覧・callboard の課題の筋への link（`<callboardLink>/messages/tasks/<Key>`）。左の盤に結べなかった額と変更の 1 行・額の注・変更が上限で切れた時の印。URL の引数 `points=issues`。`data-` の欄に `data-kind`・`data-four-keys`・`data-issues`・`data-issue`（本の「画面」の「課題の点」）。
- **週の数の行と「記した物だけ」**（t-9gxu の段 H3b）: 時の帯の下（時の帯の高さ 72 は替えない）に、four-keys を読めた時だけ、週ごとの数の行（`W48 デプロイ 164（推 12）・変更障害率 5%（推し量り 9）・リードタイム 0.5 時間`。端の週は「（途中）」。推し量りを含む数は黄で、字でも書く。額と復元時間は出さない。週が多ければ行の内で横に送り、初めはいちばん新しい週）。点の種類に依らず出る。左の盤に「記した物だけ」（four-keys を読めた時だけ）: 週の数の行を `recordedOnly=true` の数で描く（課題の点は替わらない）。URL の引数 `recorded=1`。`data-` の欄に `data-weeks`・`data-recorded`・`data-inferred`・`data-issue-link`・`data-issue-probe`。推し量りの差が負の時の数は画面に出さない（本の「画面」の「週の数の行」）。
- **ブラウザの試験と image の確かめに本物の four-keys**（t-9gxu の段 H3b）: e2e は出した版の four-keys-server を起こし（`HEXASCOPE_E2E_FOUR_KEYS`。CI は `ci/four-keys-binary.sh` が image から取り出す）、見本を置いて課題の点・週の数の行・callboard の link を見る。`ci/smoke-image.sh` は four-keys の image を同じ network に起こし、`/api/config` の `fourKeys`・`/api/four-keys` の 200 と、four-keys を止めた時の 502 を見る。
