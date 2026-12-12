# hexascope の画面の字（日本語）。鍵の名は `<所>-<名>`（英小文字・数字・-）。書き方は Fluent（https://projectfluent.org/）。
# コードは鍵を字で書いて引く（crates/app/src/i18n.rs）。鍵を足す・消すときは、コードと、ほかの言語の file も一緒に直す
# （crates/app/tests/locales.rs が、コードの鍵と file の鍵を比べる）。
# 差し込む値: 数え上げ（$rows・$points・$count）は数で渡る。ほか（時刻・金額・項目の名）は字で渡る。

## 上の帯

top-period = 期間
top-reload = 読み直す
top-read-at = { $time } に読めた ・ { $rows } 行 ・ { $points } 点
top-counts = { $rows } 行 ・ { $points } 点
top-loading = 読んでいます
screen-scatter = 散布図
screen-space = 空間
period-hour = 1 時間
period-day = 1 日
period-week = 7 日
period-month = 31 日
period-quarter = 90 日
period-year = 1 年

## 知らせの帯と、読めない時の画面

notice-failure = { $title }（{ $text }）。出しているのは、{ $time } に読めた行です。
# 既定のデータソースを言う字（名をまだ知らない時と、知っている時）。
source-default = 既定のデータソース
source-default-named = 既定のデータソース（{ $name }）
notice-source-unlisted = データソースの一覧を読めないので、#source の { $source } の代わりに{ $default }を出しています。読み直すと、一覧も読み直します。
notice-source-dropped = #source の { $source } はデータソースの一覧に無いので、{ $default }を出しています。
notice-cut-pages = 途中まで: 読む頁の上限で止めました。期間を短くすると、全部を読めます。
notice-cut-time = 途中まで: { $source } を読む時間の上限で止めました。期間を短くするか、少し待って読み直します。
notice-cut-size = 途中まで: 読む大きさの上限で止めました。期間を短くすると、全部を読めます。
notice-cut-joined = 途中まで: 表 { $table } はデータソースが途中で切りました（相手の無い鍵と、結べなかった物の数が増えることがあります）。
notice-joined-failure = { $title }: { $text }
notice-points-missing = #points の結び「{ $join }」を述べた表が見つからないので、データソースのままで出しています。
joined-failure-title = 結び「{ $join }」を描けません
joined-failure-read = 表 { $table } を読めません（{ $why }）
joined-failure-entity = 表 { $table } に、鍵 { $on } の列がありません
joined-failure-within = 表 { $table } の期間の絞りの列 { $field } が無いか、時刻の列ではありません
joined-failure-table = 表 { $table } の答えが、結びの表と合いません
joined-failure-count = 結びの表の数と、読んだ表の数が合いません
joined-failure-gone = 読んだ表のどれも、この結びを述べていません
joined-failure-unsearched = { $sources } を読めず、結びを探しきれませんでした
failure-source-title = { $source } に届きません
failure-source-unreadable-title = { $source } の答えを読めません
failure-source-refused-title = { $source } が、この問いを断りました（{ $status }）
failure-connect-title = サーバーにつながりません
failure-busy-title = いまは読めません
failure-unreadable-title = 読めません
failure-connect = hexascope のサーバーにつながりません
failure-source = サーバーが { $source } に聞けません
failure-source-unreadable = サーバーが { $source } の答えを断りました（形・型・大きさ・問いとの照らしのどれか）
failure-source-refused = 長い期間を断るデータソースがあります。短い期間で読み直してください
failure-busy = サーバーが混んでいるか、時間がかかりすぎました
failure-status = サーバーの答えが { $status } でした
failure-unreadable = サーバーの答えを読めません
retry = もう 1 度
center-loading = { $source } の行を読んでいます…
center-empty = この期間に、行は有りません。
center-empty-source = この期間に、{ $source } の行は有りません。
center-seeking = 結び「{ $join }」を探しています…
center-loading-joined = 結び「{ $join }」の表を読んでいます…
center-empty-joined = この期間に、結び「{ $join }」の点は有りません。

## 左の盤

side-source = データソース
# 切り替えの button: ほかのデータソースと題が重なった時の字。
side-source-named = { $title }（{ $name }）
side-kind = 点の種類
side-kind-source = データソースのまま
side-unit-keys-bucket = 1 点 = { $keys } ごとの { $bucket }（UTC）
side-unit-keys = 1 点 = { $keys } ごと
side-unit-bucket = 1 点 = { $bucket }（UTC）
side-unit-row = 1 点 = 1 行
side-unit-join = ・
side-unit-hidden-key = 隠した鍵
side-unmatched = 結べなかった物
side-unmatched-line = { $table }: 鍵の無い行 { $keyless }・相手の無い鍵 { $partnerless }（{ $by }）
side-unmatched-sum = { $field } の和
side-unmatched-rows = 行の数
joined-table = { $title }・{ $table }
joined-column = { $label }（{ $table }）
side-fields = 項目の割り当て
side-fields-hint = 項目を選んで、軸・色・大きさに置く
side-no-plot = 図が見えていない
side-no-plot-hint = 散布図か空間の tab を開くと、ここで項目を選べる
slot-x = X 軸
slot-y = Y 軸
slot-z = Z 軸
slot-color = 色
slot-size = 大きさ
term-info = { $slot } の説明
term-open = 用語集で読む ↗
term-open-for = { $dim } を用語集で読む
term-none = 用語なし
link-open = 開く ↗
link-named = { $name } ↗
link-open-for = { $dim } の { $name } を開く
link-open-unnamed-for = { $dim } の link（{ $host }）を開く
slot-spacing-hover = { $slot }の刻み方: { $spacing }
spacing-log = log
spacing-linear = 等間隔
align-title = 同じ尺度にそろえる軸
align-hover = { $axis } 軸をそろえる
align-why-not-number = 数の項目でない
align-why-no-unit = 単位の無い項目
align-why-spacing = 刻み方が違う
align-why-unit = 単位が違う
align-stretched = ・{ $axis } は伸ばす
align-squashed = ・{ $axis } は { $ratio } に潰れる
align-squashed-price = 潰れた軸の向きの差は小さく見える。トークンの値段は項目で違う（cache の書きは読みより高い）ので、金額への効きまで小さいとは限らない。効きを見るには、その軸のチェックを外す
align-free = どの軸も伸ばす（そろえていない）
align-squash-free = そろえると { $axis } が { $ratio } に潰れるので、伸ばしています
align-none = そろえられる軸が無い（単位と刻み方が同じ数の軸が 2 本要る）
legend-color = 色: { $dim }
legend-size = 大きさ: { $dim }
legend-more = ほか { $count }
legend-range = { $low } 〜 { $high }
legend-size-max = 点の中の最大（足した値ではない）
legend-size-min = 点の中の最小（足した値ではない）
legend-size-far = 遠い点ほど小さく描く

## 項目の名と、名の無い印

dim-time = 時刻
dim-model = モデル
dim-role = 役割
dim-key = 課題
dim-session = セッション
dim-agent = agent type
dim-cost = 金額 (USD)
dim-cost-per-response = 1 リクエストあたりの金額 (USD)
dim-cache-read-cost = cache 読みの金額 (USD)
dim-cache-write-cost = cache 書きの金額 (USD)
dim-output-cost = 出力の金額 (USD)
dim-input-cost = 入力の金額 (USD)
dim-input-tokens = 入力トークン
dim-output-tokens = 出力トークン
dim-cache-read-tokens = cache 読みトークン
dim-cache-write-tokens = cache 書きトークン
dim-api-request-count = リクエスト数
dim-peak-total-input-tokens = 最大の total input tokens
dim-total-input-tokens = total input tokens の和
dim-total-input-tokens-per-request = 1 リクエストあたりの total input tokens
name-none = （無し）

## 散布図

pane-scatter = 散布図（2D）
pane-space = 空間（3D）
pane-table = 表
axis-side-x = 横
axis-side-y = 縦
axis-name = { $side }: { $dim }
axis-name-cell = { $side }: { $dim }　1 マス = { $unit }
axis-name-spread = { $side }: { $dim }（名の周りに散らす）
unit-month = 1 か月
unit-week = 1 週
unit-day = 1 日
unit-six-hours = 6 時間
unit-hour = 1 時間
unit-ten-minutes = 10 分
unit-tenfold = 10 倍
point-hover =
    { $time }
    { $model } ・ { $agent }
    { $session } ・ { $role } ・ { $key }
    { $cost } ・ { $api-request-count } リクエスト ・ 1 リクエスト { $cost-per-response }
    入力 { $input } ・ 出力 { $output }
    cache 読み { $cache-read } ・ 書き { $cache-write }
    金額の内訳: cache 読み { $cost-cache-read } ・ 書き { $cost-cache-write } ・ 出力 { $cost-output } ・ 入力 { $cost-input }
    最大の total input tokens { $context }
    total input tokens の和 { $total-input } ・ 1 リクエストあたり { $per-request }
point-hover-line = { $name }: { $value }

## 空間

space-axis = { $axis }: { $dim }
space-axis-cell = { $axis }: { $dim }（1 マス { $unit }）
space-axis-spread = { $axis }: { $dim }（名の周りに散らす）
space-hint = 引いて回す ・ 輪で寄る ・ 2 度押すと戻す ・ 押すと選ぶ
space-canvas = 空間の図
space-arrow = { $axis } { $dim }
space-origin = 原点
space-chosen = 選んだ点
space-chosen-hint = 点を押すと、ここに中身を出す
space-raw = 素の行
space-raw-none = 行なし
space-raw-more = ほか { $rows } 行
agent-docs-link = docs で読む ↗
agent-docs-none = docs に解説なし
agent-docs-page = 解説の頁 ↗

## 表と、しまった帯

table-filter = 絞り
table-filter-hint = モデル・役割・課題・セッション・agent type の名で絞る
table-shut = ▼ しまう
table-open = ▲ 表を出す
table-count = { $count } 点
table-sort = 並べる: { $dim }

## 時の帯

strip-play = ▶ 再生
strip-stop = ■ 止める
strip-canvas = 時の帯
strip-bars = 棒: { $dim }・1 本 { $width }
strip-bars-points = 棒: 点の数・1 本 { $width }
strip-days = { $count } 日
strip-hours = { $count } 時間
strip-minutes = { $count } 分
strip-seconds = { $count } 秒
strip-millis = { $count } ミリ秒
