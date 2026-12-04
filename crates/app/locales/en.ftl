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
period-week = 7d
period-month = 31d
period-quarter = 90d
period-year = 1y

## 知らせの帯と、読めない時の画面

notice-failure = { $title } ({ $text }). Showing rows read at { $time }.
notice-cut-pages = Partial: stopped at the page limit. Shorten the period to read all rows.
notice-cut-time = Partial: stopped at the castlist time limit. Shorten the period or reload later.
failure-castlist-title = Cannot reach castlist
failure-connect-title = Cannot connect to the server
failure-busy-title = Cannot read now
failure-unreadable-title = Cannot read
failure-connect = Cannot connect to the hexascope server
failure-castlist = The server cannot ask castlist
failure-busy = The server is busy or took too long
failure-status = The server answered { $status }
failure-unreadable = Cannot read the server's answer
failure-four-keys-title = Cannot reach four-keys
failure-four-keys = The server cannot ask four-keys
retry = Retry
center-loading = Loading castlist rows…
center-empty = No usage rows in this period.

## 左の盤

side-fields = Fields
side-fields-hint = Pick fields for axes, color, size
side-no-plot = No plot visible
side-no-plot-hint = Open a Scatter or Space tab to pick fields
slot-x = X axis
slot-y = Y axis
slot-z = Z axis
slot-color = Color
slot-size = Size
slot-spacing-hover = { $slot } scale: { $spacing }
spacing-log = log
spacing-linear = linear
align-title = Same scale
align-hover = Align the { $axis } axis
align-why-not-number = Not a numeric field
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

## 点の種類と、課題の点（左の盤・散布図・表・右の盤）

side-points = Points
points-usage = Usage
points-issues = Tasks
issues-off = four-keys is not configured
issues-loading = Loading four-keys
issues-failed = Cannot read four-keys ({ $text })
issues-space = Task points are in Scatter and Table only (not in Space)
issues-empty = No task in this period has both changes and cost.
issues-cut = Too many changes: the answer was cut (task change counts and lead times use the changes read)
issues-unlinked = Not linked: cost { $cost-no-key } (seats without a key) · { $cost-no-changes } (tasks without changes) · changes { $changes-no-cost } (tasks without cost) · { $changes-no-key } (changes without a key)
issues-cost-note = Cost counts only rows with a cost breakdown (castlist 2.3.0 and later)
issues-no-lead = { $count ->
        [one] 1 task without a lead time is
       *[other] { $count } tasks without a lead time are
    } not plotted (see the table)
issues-count = { $count ->
        [one] 1 task
       *[other] { $count } tasks
    }
issue-field-changes = Changes
issue-field-lead-time = Median lead time (h)
issue-field-cost = Cost (USD)
issue-field-repos = Repos touched
issue-col-key = Key
issue-col-repos = Repos
# Durations (lead time): minutes under 1 hour, hours under 48 hours, days beyond (the same rule as callboard).
duration-under-minute = under 1 min
duration-minutes = { $n } min
duration-hours = { $n } h
duration-days = { $n } d
issue-hover =
    { $key }
    { $changes ->
        [one] 1 change
       *[other] { $changes } changes
    } · { $repos ->
        [one] 1 repo
       *[other] { $repos } repos
    }
    Median lead time { $lead }
    Cost { $cost }
issue-chosen = Selected task
issue-changes = Changes ({ $count })
issue-change = { $repo } #{ $number } · { $lead } · { $deployed }
issue-not-deployed = not deployed yet
issue-link = Open the task thread in callboard ↗

## 週の数の行（時の帯の下）と、左の盤の「記した物だけ」

weeks-partial = { " " }(partial)
weeks-deploys = deploys { $count }
weeks-deploys-inferred = { " " }(inferred { $count })
weeks-rate = change failure rate { $rate }
weeks-rate-inferred = { " " }(inferred { $count })
weeks-lead = lead time { $lead }
weeks-sep = { " · " }
weeks-hover = { $week } (7 days from Monday { $monday }, UTC)
weeks-hover-partial = { $week } (7 days from Monday { $monday }, UTC). At the edge of the period, so the counts are partial
weeks-empty = No four-keys weekly numbers in this period
side-recorded = Recorded only
side-recorded-note = Affects the weekly row only (task points stay the same: changes have no recorded-only read)

## 欄の名と、名の無い印

dim-time = Time
dim-model = Model
dim-role = Role
dim-key = Task
dim-actor = Seat
dim-agent = Agent type
dim-cost = Cost (USD)
dim-cost-per-response = Cost/turn (USD)
dim-cache-read-cost = Cache read cost (USD)
dim-cache-write-cost = Cache write cost (USD)
dim-output-cost = Output cost (USD)
dim-input-cost = Input cost (USD)
dim-input-tokens = Input tokens
dim-output-tokens = Output tokens
dim-cache-read-tokens = Cache read tokens
dim-cache-write-tokens = Cache write tokens
dim-turns = Turns
dim-max-context = Context length
name-none = (none)

## 散布図

pane-scatter = Scatter (2D)
pane-space = Space (3D)
pane-table = Table
axis-side-x = X
axis-side-y = Y
axis-name = { $side }: { $dim }
axis-name-cell = { $side }: { $dim }  1 cell = { $unit }
unit-month = 1 mo
unit-week = 1 wk
unit-day = 1 d
unit-six-hours = 6 h
unit-tenfold = ×10
point-hover =
    { $time }
    { $model } · { $agent }
    { $actor } · { $role } · { $key }
    { $cost } · turns { $turns } · { $cost-per-response }/turn
    In { $input } · Out { $output }
    Cache read { $cache-read } · write { $cache-write }
    Cost: cache read { $cost-cache-read } · write { $cost-cache-write } · out { $cost-output } · in { $cost-input }
    Context { $context }

## 空間

space-axis = { $axis }: { $dim }
space-axis-cell = { $axis }: { $dim } ({ $unit }/cell)
space-hint = Drag: rotate · Wheel: zoom · Double-click: reset · Click: select
space-canvas = Space plot
space-arrow = { $axis } { $dim }
space-origin = Origin
space-chosen = Selected point
space-chosen-hint = Click a point to show it here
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
strip-days = { $count ->
        [one] 1 day
       *[other] { $count } days
    }
strip-hours = { $count ->
        [one] 1 hour
       *[other] { $count } hours
    }
