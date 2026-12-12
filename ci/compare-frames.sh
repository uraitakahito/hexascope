#!/usr/bin/env bash
# 2 つの hexascope が返す castlist の表の frame を、並べて比べる（HEXASCOPE-9）。
# 組み込みの翻訳（HEXASCOPE_CASTLIST_URL）と、castlist が自分で返す frame を中継する外の道
# （HEXASCOPE_SOURCES の castlist=…/api/frames/usage）が、同じ中身を返すかを見る。読むだけ（GET しか送らない）。
#
# 使い方: ci/compare-frames.sh <基準の hexascope の URL> <比べる hexascope の URL>
#   例: ci/compare-frames.sh http://127.0.0.1:8805 http://127.0.0.1:8806
#   COMPARE_TO       窓の終わり（UTC の秒まで。例 2026-12-12T10:00:00Z）。既定は 1 時間前の正時
#   COMPARE_TIMEOUT  1 つの問いを待つ秒。既定は 120
#
# 聞く物: 表 3 つ（usage・events・work）× 窓 3 つ（終わりまでの 1 日・31 日・366 日）を、source=castlist を付けた問いと
# source の無い問いの両方で（合わせて 18 個）。
# 比べる物: 列の記述（fields。名・型・役・ラベル・単位・term・links など、書かれた欄はみな）・手がかり（hints。既定の軸・結び・解説）・
# データソースの名と題・表の名・期間・行（values は列ごとの並びなので、行ごとに直してから比べる）。
# 比べない物:
#   - asOf（答えた時刻）と行の順（行は並べ替えてから比べる）。数の書き方（0 と 0.0）も比べない（値で比べる）。
#   - hints.tables（表の一覧）。castlist が自分で返す frame だけが持つ（組み込みの翻訳は書かず、hexascope が
#     /api/sources で述べる）。在る側で、聞いた表の名が入っているかだけを見る。
#   - 途中までの答え（truncated が true か、next が在る）の行の数。片方だけが途中までなら、途中までの側の行が、
#     全部読めた側にみな在るか（読めた所までが同じか）で比べ、そう比べたと出す（両方が途中までなら、行の少ない側の行が、
#     みな相手に在るか）。1 行も読めていない途中までの答えは、違いとする。
# 終わり方: 0 = みな同じ・1 = 違う問いが在る（違う所を出す）・2 = 使い方の誤りか、読めない問いが在る。
set -euo pipefail

if [ $# -ne 2 ]; then
  echo "使い方: ci/compare-frames.sh <基準の hexascope の URL> <比べる hexascope の URL>" >&2
  exit 2
fi
base=${1%/}
other=${2%/}
for tool in curl jq; do
  command -v "$tool" >/dev/null || {
    echo "NG: ${tool} が要る" >&2
    exit 2
  }
done

if [ -n "${COMPARE_TO:-}" ]; then
  to=$(jq -nr --arg t "$COMPARE_TO" '$t | fromdate' 2>/dev/null) || {
    echo "NG: COMPARE_TO は UTC の秒までの時刻で書く（例 2026-12-12T10:00:00Z）: ${COMPARE_TO}" >&2
    exit 2
  }
else
  to=$(jq -nr 'now | floor | . - 3600 | . - (. % 3600)')
fi
to_text=$(jq -nr --argjson to "$to" '$to | todate')

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# $1 の URL を $2 に読む。200 でなければ、訳を出して 1。
fetch() {
  local status
  status=$(curl -sS --max-time "${COMPARE_TIMEOUT:-120}" -o "$2" -w '%{http_code}' "$1" 2>"$work/curl.txt") || {
    echo "  NG: 読めない: ${1}（$(tr '\n' ' ' <"$work/curl.txt")）"
    return 1
  }
  if [ "$status" != 200 ]; then
    echo "  NG: ${status} を返した: ${1}（$(head -c 200 "$2" | tr '\n' ' ')）"
    return 1
  fi
  jq -e 'type == "object"' "$2" >/dev/null 2>&1 || {
    echo "  NG: JSON の object でない: ${1}"
    return 1
  }
}

# 2 つの frame（$a が基準、$b が比べる側）を比べて、行を出す。「違う\t…」の行が 1 つでも在れば、違う。
# shellcheck disable=SC2016  # jq の式（$ は jq の変数）
compare='
def leaf: if type == "object" or type == "array" then length == 0 else true end;
def head:
  del(.asOf, .values, .next, .truncated, .truncatedBy)
  | if (.hints | type) == "object" then .hints |= del(.tables) else . end
  | if .hints == {} then del(.hints) else . end;
def cut: .truncated == true or (.next != null);
def why: if cut then "途中まで（" + (.truncatedBy // "next が在る") + "）" else "全部" end;
# frame は値を列ごとに持つ（values[列][行]）。行ごとの並びに直す。
def rows: (.values // []) | if type == "array" and all(.[]; type == "array") then transpose else [] end;
# 数は、値で比べる（jq は 0 と 0.0 を書かれた字のまま出すので、足し算を通して字をそろえる）。
def counts: reduce .[] as $r ({}; .[$r | map(if type == "number" then . + 0 else . end) | tojson] += 1);
# 入力の数え（counts）に在って、$other の数えに足りない行（多くて 3 つ）。
def lacking($other): [to_entries[] | select((.value) > ($other[.key] // 0)) | .key] | .[:3];
def tables($side; $frame):
  $frame.hints.tables?
  | select(type == "array")
  | select(any(.[]; .name == $table) | not)
  | "違う\t\($side)の hints.tables に、聞いた表 \($table) が無い: \(map(.name) | join("・"))";

($a | head) as $ha | ($b | head) as $hb
| ([($ha, $hb) | paths(leaf)] | unique) as $paths
| [$paths[] | . as $p
    | {p: $p, a: (try ($ha | getpath($p)) catch "(無い)"), b: (try ($hb | getpath($p)) catch "(無い)")}
    | select(.a != .b)] as $heads
| ($heads[:20][] | "違う\t\(.p | map(tostring) | join(".")): 基準 \(.a | tojson) / 比べる側 \(.b | tojson)"),
  (if ($heads | length) > 20 then "違う\t行のほかの所の違いが、ほかに \(($heads | length) - 20) 個" else empty end),
  tables("基準"; $a), tables("比べる側"; $b),
  (($a | rows | counts) as $ca | ($b | rows | counts) as $cb
   | ($a | rows | length) as $na | ($b | rows | length) as $nb
   | if ($a | cut) or ($b | cut) then
       # 片方だけが途中までなら、途中までの側の行が、全部読めた側（窓の行をみな持つ）にみな在るかを見る。
       # 両方が途中までなら、行の少ない側の行が、みな相手に在るかを見る。
       (if ($a | cut) and ($b | cut) then
          (if $na <= $nb then {part: $ca, whole: $cb, n: $na, name: "基準"} else {part: $cb, whole: $ca, n: $nb, name: "比べる側"} end)
          + {how: "行の少ない側の行が、みな相手に在るかで比べた"}
        elif ($a | cut) then {part: $ca, whole: $cb, n: $na, name: "基準", how: "途中までの側の行が、みな全部読めた側に在るかで比べた"}
        else {part: $cb, whole: $ca, n: $nb, name: "比べる側", how: "途中までの側の行が、みな全部読めた側に在るかで比べた"} end) as $s
       | "注\t途中までの答えが在る（基準 \($a | why) \($na) 行 / 比べる側 \($b | why) \($nb) 行）。\($s.how)",
         (if $s.n == 0 and $na != $nb then "違う\t\($s.name)は、途中までで 1 行も読めていない" else empty end),
         ($s.part | lacking($s.whole) | .[] | "違う\t\($s.name)だけに在る行: \(.)")
     else
       (if $na != $nb then "違う\t行の数: 基準 \($na) / 比べる側 \($nb)" else empty end),
       ($ca | lacking($cb) | .[] | "違う\t基準だけに在る行: \(.)"),
       ($cb | lacking($ca) | .[] | "違う\t比べる側だけに在る行: \(.)")
     end),
  "行\t\($a | rows | length)"
'

asks=0
differ=0
unread=0
for source in castlist ''; do
  for table in usage events work; do
    for days in 1 31 366; do
      asks=$((asks + 1))
      from_text=$(jq -nr --argjson to "$to" --argjson days "$days" '$to - $days * 86400 | todate')
      query="table=$table&from=${from_text}&to=${to_text}"
      name="source 無し table=$table $days 日"
      if [ -n "$source" ]; then
        query="source=$source&$query"
        name="source=$source table=$table $days 日"
      fi
      if ! fetch "${base}/api/frame?$query" "$work/a.json" || ! fetch "${other}/api/frame?$query" "$work/b.json"; then
        echo "読めない: ${name}"
        unread=$((unread + 1))
        continue
      fi
      jq -nr --slurpfile a "$work/a.json" --slurpfile b "$work/b.json" --arg table "$table" \
        '$a[0] as $a | $b[0] as $b | '"$compare" >"$work/out.txt"
      rows=$(awk -F'\t' '$1 == "行" { print $2 }' "$work/out.txt")
      if grep -q '^違う' "$work/out.txt"; then
        echo "違う: ${name}（${from_text} 〜 ${to_text}）"
        differ=$((differ + 1))
      else
        echo "同じ: ${name}（${rows} 行）"
      fi
      awk -F'\t' '$1 == "違う" || $1 == "注" { print "  " $1 ": " $2 }' "$work/out.txt"
    done
  done
done

echo "並べ比べ: 問い ${asks} 個のうち、違う ${differ} 個・読めない ${unread} 個（基準 ${base} / 比べる側 ${other}。窓の終わり ${to_text}）"
if [ "${differ}" -gt 0 ]; then exit 1; fi
if [ "${unread}" -gt 0 ]; then exit 2; fi
