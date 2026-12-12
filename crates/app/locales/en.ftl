# hexascope の画面の字（英語）。鍵と変数の名は ja.ftl と同じ（crates/app/tests/locales.rs が見る）。
# 左の盤は幅 236 px・上の帯は高さ 40 px に決めてあるので、字は短く選ぶ（盤の幅は変えない）。
# 数え上げ（$rows・$points・$count）は数で渡るので、複数形は Fluent の選び（[one]・*[other]）で書く。

## 上の帯

top-period = Period
top-reload = Reload
top-read-at = Read { $time } · { $rows ->
        [one] 1 row
       *[other] { $rows } rows
    } · { $points ->
        [one] 1 pt
       *[other] { $points } pts
    }
top-counts = { $rows ->
        [one] 1 row
       *[other] { $rows } rows
    } · { $points ->
        [one] 1 pt
       *[other] { $points } pts
    }
top-loading = Loading
screen-scatter = Scatter
screen-space = Space
period-hour = 1h
period-day = 1d
period-week = 7d
period-month = 31d
period-quarter = 90d
period-year = 1y

## 知らせの帯と、読めない時の画面

notice-failure = { $title } ({ $text }). Showing rows read at { $time }.
# 既定のデータソースを言う字（名をまだ知らない時と、知っている時）。
source-default = the default data source
source-default-named = the default data source ({ $name })
notice-source-unlisted = Cannot read the data source list, so showing { $default } instead of { $source } from #source. Reload to read the list again.
notice-source-dropped = { $source } from #source is not in the data source list, so showing { $default }.
notice-cut-pages = Partial: stopped at the page limit. Shorten the period to read all rows.
notice-cut-time = Partial: stopped at the { $source } time limit. Shorten the period or reload later.
notice-cut-size = Partial: stopped at the size limit. Shorten the period to read all rows.
notice-cut-joined = Partial: the data source cut table { $table } short (keys without a partner and unmatched counts may grow).
notice-joined-failure = { $title }: { $text }
notice-points-missing = No table describes the #points join "{ $join }", so the data source's own rows are shown.
joined-failure-title = Cannot draw the join "{ $join }"
joined-failure-read = Cannot read table { $table } ({ $why })
joined-failure-entity = Table { $table } has no { $on } key column
joined-failure-within = Table { $table } has no period column { $field }, or it is not a time column
joined-failure-table = The answer for table { $table } does not match the join's table
joined-failure-count = The number of tables read does not match the join
joined-failure-gone = None of the tables read describes this join any more
joined-failure-unsearched = Could not read { $sources }, so the search for the join is incomplete
failure-source-title = Cannot reach { $source }
failure-source-unreadable-title = Cannot read the { $source } answer
failure-source-refused-title = { $source } refused this request ({ $status })
failure-connect-title = Cannot connect to the server
failure-busy-title = Cannot read now
failure-unreadable-title = Cannot read
failure-connect = Cannot connect to the hexascope server
failure-source = The server cannot ask { $source }
failure-source-unreadable = The server rejected the { $source } answer (shape, type, size, or mismatch)
failure-source-refused = Some data sources refuse long periods. Read again with a shorter period
failure-busy = The server is busy or took too long
failure-status = The server answered { $status }
failure-unreadable = Cannot read the server's answer
retry = Retry
center-loading = Loading { $source } rows…
center-empty = No rows in this period.
center-empty-source = No { $source } rows in this period.
center-seeking = Looking for the join "{ $join }"…
center-loading-joined = Reading the tables of the join "{ $join }"…
center-empty-joined = No points of the join "{ $join }" in this period.

## 左の盤

side-source = Data source
# 切り替えの button: ほかのデータソースと題が重なった時の字。
side-source-named = { $title } ({ $name })
side-kind = Points
side-kind-source = Data source rows
side-unit-keys-bucket = 1 point = { $bucket } (UTC) per { $keys }
side-unit-keys = 1 point = per { $keys }
side-unit-bucket = 1 point = { $bucket } (UTC)
side-unit-row = 1 point = 1 row
side-unit-join = {", "}
side-unit-hidden-key = hidden key
side-unmatched = Not joined
side-unmatched-line = { $table }: rows without a key { $keyless } · keys without a partner { $partnerless } ({ $by })
side-unmatched-sum = sum of { $field }
side-unmatched-rows = row count
joined-table = { $title } · { $table }
joined-column = { $label } ({ $table })
side-fields = Fields
side-fields-hint = Pick fields for axes, color, size
side-no-plot = No plot visible
side-no-plot-hint = Open a Scatter or Space tab to pick fields
slot-x = X axis
slot-y = Y axis
slot-z = Z axis
slot-color = Color
slot-size = Size
term-info = About { $slot }
term-open = Read in the glossary ↗
term-open-for = Read { $dim } in the glossary
term-none = No glossary entry
link-open = Open ↗
link-named = { $name } ↗
link-open-for = Open { $name } for { $dim }
link-open-unnamed-for = Open the link ({ $host }) for { $dim }
slot-spacing-hover = { $slot } scale: { $spacing }
spacing-log = log
spacing-linear = linear
align-title = Same scale
align-hover = Align the { $axis } axis
align-why-not-number = Not a numeric field
align-why-no-unit = Field without a unit
align-why-spacing = Different scale
align-why-unit = Different unit
align-stretched = { " · " }{ $axis } stretched
align-squashed = { " · " }{ $axis } squashed to { $ratio }
align-squashed-price = Gaps along a squashed axis look small. Token prices differ by field (cache writes cost more than reads), so its effect on cost may not be small. Uncheck that axis to see its effect on cost.
align-free = All axes stretched (not aligned)
align-squash-free = Aligning would squash { $axis } to { $ratio }, so stretched
align-none = Nothing to align (needs 2 same-unit axes)
legend-color = Color: { $dim }
legend-size = Size: { $dim }
legend-more = { $count } more
legend-range = { $low } – { $high }
legend-size-max = Largest in the point (not a sum)
legend-size-min = Smallest in the point (not a sum)
legend-size-far = Farther points are drawn smaller

## 欄の名と、名の無い印

dim-time = Time
dim-model = Model
dim-role = Role
dim-key = Task
dim-session = Session
dim-agent = Agent type
dim-cost = Cost (USD)
dim-cost-per-response = Cost/request (USD)
dim-cache-read-cost = Cache read cost (USD)
dim-cache-write-cost = Cache write cost (USD)
dim-output-cost = Output cost (USD)
dim-input-cost = Input cost (USD)
dim-input-tokens = Input tokens
dim-output-tokens = Output tokens
dim-cache-read-tokens = Cache read tokens
dim-cache-write-tokens = Cache write tokens
dim-api-request-count = Requests
dim-peak-total-input-tokens = Max total input tokens
dim-total-input-tokens = Sum of total input tokens
dim-total-input-tokens-per-request = Total input tokens per request
name-none = (none)

## 散布図

pane-scatter = Scatter (2D)
pane-space = Space (3D)
pane-table = Table
axis-side-x = X
axis-side-y = Y
axis-name = { $side }: { $dim }
axis-name-cell = { $side }: { $dim }  1 cell = { $unit }
axis-name-spread = { $side }: { $dim } (jittered)
unit-month = 1 mo
unit-week = 1 wk
unit-day = 1 d
unit-six-hours = 6 h
unit-hour = 1 h
unit-ten-minutes = 10 min
unit-tenfold = ×10
point-hover =
    { $time }
    { $model } · { $agent }
    { $session } · { $role } · { $key }
    { $cost } · requests { $api-request-count } · { $cost-per-response }/request
    In { $input } · Out { $output }
    Cache read { $cache-read } · write { $cache-write }
    Cost: cache read { $cost-cache-read } · write { $cost-cache-write } · out { $cost-output } · in { $cost-input }
    Max total input tokens { $context }
    Sum of total input tokens { $total-input } · per request { $per-request }
point-hover-line = { $name }: { $value }

## 空間

space-axis = { $axis }: { $dim }
space-axis-cell = { $axis }: { $dim } ({ $unit }/cell)
space-axis-spread = { $axis }: { $dim } (jittered)
space-hint = Drag: rotate · Wheel: zoom · Double-click: reset · Click: select
space-canvas = Space plot
space-arrow = { $axis } { $dim }
space-origin = Origin
space-chosen = Selected point
space-chosen-hint = Click a point to show it here
space-raw = Raw rows
space-raw-none = No rows
space-raw-more = { $rows ->
    [one] 1 more row
   *[other] { $rows } more rows
}
agent-docs-link = Read in the docs (Japanese) ↗
agent-docs-none = Not in the docs
agent-docs-page = Glossary page (Japanese) ↗

## 表と、しまった帯

table-filter = Filter
table-filter-hint = Filter by name
table-shut = ▼ Hide
table-open = ▲ Show table
table-count = { $count ->
        [one] 1 pt
       *[other] { $count } pts
    }
table-sort = Sort: { $dim }

## 時の帯

strip-play = ▶ Play
strip-stop = ■ Stop
strip-canvas = Time strip
strip-bars = Bars: { $dim } · { $width } each
strip-bars-points = Bars: points · { $width } each
strip-days = { $count ->
        [one] 1 day
       *[other] { $count } days
    }
strip-hours = { $count ->
        [one] 1 hour
       *[other] { $count } hours
    }
strip-minutes = { $count ->
        [one] 1 minute
       *[other] { $count } minutes
    }
strip-seconds = { $count ->
        [one] 1 second
       *[other] { $count } seconds
    }
strip-millis = { $count ->
        [one] 1 millisecond
       *[other] { $count } milliseconds
    }
