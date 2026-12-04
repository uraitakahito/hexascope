# hexascope の画面の字（日本語）。鍵の名は `<所>-<名>`（英小文字・数字・-）。書き方は Fluent（https://projectfluent.org/）。
# コードは鍵を字で書いて引く（crates/app/src/i18n.rs）。鍵を足す・消すときは、コードと、ほかの言語の file も一緒に直す
# （crates/app/tests/locales.rs が、コードの鍵と file の鍵を比べる）。
# 差し込む値: 数え上げ（$rows・$points・$count）は数で渡る。ほか（時刻・金額・欄の名）は字で渡る。

## 上の帯

top-period = 期間
top-reload = 読み直す
top-read-at = { $time } に読めた ・ { $rows } 行 ・ { $points } 点
top-counts = { $rows } 行 ・ { $points } 点
top-loading = 読んでいます
screen-scatter = 散布図
screen-space = 空間
period-week = 7 日
period-month = 31 日
period-quarter = 90 日
period-year = 1 年

## 知らせの帯と、読めない時の画面

notice-failure = { $title }（{ $text }）。出しているのは、{ $time } に読めた行です。
notice-cut-pages = 途中まで: 読む頁の上限で止めました。期間を短くすると、全部を読めます。
notice-cut-time = 途中まで: castlist を読む時間の上限で止めました。期間を短くするか、少し待って読み直します。
failure-castlist-title = castlist に届きません
failure-connect-title = サーバーにつながりません
failure-busy-title = いまは読めません
failure-unreadable-title = 読めません
failure-connect = hexascope のサーバーにつながりません
failure-castlist = サーバーが castlist に聞けません
failure-busy = サーバーが混んでいるか、時間がかかりすぎました
failure-status = サーバーの答えが { $status } でした
failure-unreadable = サーバーの答えを読めません
failure-four-keys-title = four-keys に届きません
failure-four-keys = サーバーが four-keys に聞けません
retry = もう 1 度
center-loading = castlist の行を読んでいます…
center-empty = この期間に、使用量の行は有りません。

## 左の盤

side-fields = 欄の割り当て
side-fields-hint = 欄を選んで、軸・色・大きさに置く
side-no-plot = 図が見えていない
side-no-plot-hint = 散布図か空間の tab を開くと、ここで欄を選べる
slot-x = X 軸
slot-y = Y 軸
slot-z = Z 軸
slot-color = 色
slot-size = 大きさ
slot-spacing-hover = { $slot }の刻み方: { $spacing }
spacing-log = log
spacing-linear = 等間隔
align-title = 同じ尺度にそろえる軸
align-hover = { $axis } 軸をそろえる
align-why-not-number = 数の欄でない
align-why-spacing = 刻み方が違う
align-why-unit = 単位が違う
align-stretched = ・{ $axis } は伸ばす
align-squashed = ・{ $axis } は { $ratio } に潰れる
align-squashed-price = 潰れた軸の向きの差は小さく見える。トークンの値段は欄で違う（cache の書きは読みより高い）ので、金額への効きまで小さいとは限らない。効きを見るには、その軸のチェックを外す
align-free = どの軸も伸ばす（そろえていない）
align-squash-free = そろえると { $axis } が { $ratio } に潰れるので、伸ばしています
align-none = そろえられる軸が無い（単位と刻み方が同じ数の軸が 2 本要る）
legend-color = 色: { $dim }
legend-size = 大きさ: { $dim }
legend-more = ほか { $count }
legend-range = { $low } 〜 { $high }

## 点の種類と、課題の点（左の盤・散布図・表・右の盤）

side-points = 点の種類
points-usage = 使用量
points-issues = 課題
issues-off = four-keys の設定がありません
issues-loading = four-keys を読んでいます
issues-failed = four-keys を読めません（{ $text }）
issues-space = 課題の点は散布図と表だけ（空間には出さない）
issues-empty = この期間に、変更と額の両方が在る課題は有りません。
issues-cut = 変更が多く、途中で切れています（課題の変更の数とリードタイムは、読めた変更だけの数）
issues-unlinked = 結べなかった物: 額 { $cost-no-key }（Key の無い席）・{ $cost-no-changes }（変更の無い課題）・変更 { $changes-no-cost }（額の無い課題）・{ $changes-no-key }（Key の無い変更）
issues-cost-note = 額は、額の内訳の有る行（castlist 2.3.0 から）だけ
issues-no-lead = リードタイムの無い課題 { $count } は図に出さない（表に在る）
issues-count = { $count } 課題
issue-field-changes = 変更の数
issue-field-lead-time = リードタイムの中央（時間）
issue-field-cost = 額 (USD)
issue-field-repos = 触った repo の数
issue-col-key = Key
issue-col-repos = repo
# 長さの字（リードタイム）。1 時間未満は分・48 時間未満は時間・その先は日（callboard と同じ決まり）。
duration-under-minute = 1 分未満
duration-minutes = { $n } 分
duration-hours = { $n } 時間
duration-days = { $n } 日
issue-hover =
    { $key }
    変更 { $changes } ・ repo { $repos }
    リードタイムの中央 { $lead }
    額 { $cost }
issue-chosen = 選んだ課題
issue-changes = 変更（{ $count }）
issue-change = { $repo } #{ $number } ・ { $lead } ・ { $deployed }
issue-not-deployed = まだデプロイしていない
issue-link = callboard で課題の筋を見る ↗

## 週の数の行（時の帯の下）と、左の盤の「記した物だけ」

weeks-partial = （途中）
weeks-deploys = デプロイ { $count }
weeks-deploys-inferred = （推 { $count }）
weeks-rate = 変更障害率 { $rate }
weeks-rate-inferred = （推し量り { $count }）
weeks-lead = リードタイム { $lead }
weeks-sep = ・
weeks-hover = { $week }（{ $monday } の月曜から 7 日。UTC）
weeks-hover-partial = { $week }（{ $monday } の月曜から 7 日。UTC）。期間の端の週なので、途中までの数
weeks-empty = この期間に、four-keys の週の数は有りません
side-recorded = 記した物だけ
side-recorded-note = 週の数の行だけに効く（課題の点は替わらない。変更の読みには記した物だけが無い）

## 欄の名と、名の無い印

dim-time = 時刻
dim-model = モデル
dim-role = 役割
dim-key = 課題
dim-actor = 席
dim-agent = 手伝いの種類
dim-cost = 金額 (USD)
dim-cost-per-response = 1 回あたりの金額 (USD)
dim-cache-read-cost = cache 読みの金額 (USD)
dim-cache-write-cost = cache 書きの金額 (USD)
dim-output-cost = 出力の金額 (USD)
dim-input-cost = 入力の金額 (USD)
dim-input-tokens = 入力トークン
dim-output-tokens = 出力トークン
dim-cache-read-tokens = cache 読みトークン
dim-cache-write-tokens = cache 書きトークン
dim-turns = 回の数
dim-max-context = 文脈の長さ
name-none = （無し）

## 散布図

pane-scatter = 散布図（2D）
pane-space = 空間（3D）
pane-table = 表
axis-side-x = 横
axis-side-y = 縦
axis-name = { $side }: { $dim }
axis-name-cell = { $side }: { $dim }　1 マス = { $unit }
unit-month = 1 か月
unit-week = 1 週
unit-day = 1 日
unit-six-hours = 6 時間
unit-tenfold = 10 倍
point-hover =
    { $time }
    { $model } ・ { $agent }
    { $actor } ・ { $role } ・ { $key }
    { $cost } ・ { $turns } 回 ・ 1 回 { $cost-per-response }
    入力 { $input } ・ 出力 { $output }
    cache 読み { $cache-read } ・ 書き { $cache-write }
    金額の内訳: cache 読み { $cost-cache-read } ・ 書き { $cost-cache-write } ・ 出力 { $cost-output } ・ 入力 { $cost-input }
    文脈 { $context }

## 空間

space-axis = { $axis }: { $dim }
space-axis-cell = { $axis }: { $dim }（1 マス { $unit }）
space-hint = 引いて回す ・ 輪で寄る ・ 2 度押すと戻す ・ 押すと選ぶ
space-canvas = 空間の図
space-arrow = { $axis } { $dim }
space-origin = 原点
space-chosen = 選んだ点
space-chosen-hint = 点を押すと、ここに中身を出す
agent-docs-link = docs で読む ↗
agent-docs-none = docs に解説なし
agent-docs-page = 解説の頁 ↗

## 表と、しまった帯

table-filter = 絞り
table-filter-hint = モデル・役割・課題・席・手伝いの種類の名で絞る
table-shut = ▼ しまう
table-open = ▲ 表を出す
table-count = { $count } 点
table-sort = 並べる: { $dim }

## 時の帯

strip-play = ▶ 再生
strip-stop = ■ 止める
strip-canvas = 時の帯
strip-bars = 棒: { $dim }・1 本 { $width }
strip-days = { $count } 日
strip-hours = { $count } 時間
