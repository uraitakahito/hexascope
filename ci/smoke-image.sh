#!/usr/bin/env bash
# image が、空の image の中で起き、/healthz に答え（埋め込んだ画面が build した物で）、外の Host と browser からの書き込みを断り、
# 入口の HTML が CSP の決まりどおりに出て、画面の wasm が本物で、画面と一緒に配る物の許しの文が /licenses/ で読めて、/api/config が設定を返し、
# データソースに届いて /api/frame がその frame を中継し、データソースを止めると 502 を返し、止める合図で自分から終わり、起こし直しても答えるかを見る。
# データソースは、ブラウザの試験と同じ偽の物（e2e/frame-stub.mjs。Node で動く）を、この機械（container の外）に起こす。
# container からは、名 host.docker.internal（docker の host-gateway）で届く。
# 使い方: ci/smoke-image.sh <image>
# container の名は smoke-hexascope で始める（動いている hexascope の設定の守りの match（--name hexascope など）に当てないため）。
# 手元で流す時は、名と port を SMOKE_NAME・SMOKE_PORT・SMOKE_SOURCE_PORT で替えられる（既定は smoke-hexascope と 18814・18815。
# 動いているサービスの port（8801〜8804）とは別の port にする）。
set -euo pipefail

usage='使い方: ci/smoke-image.sh <image>'
image=${1:?$usage}
if [ $# -ne 1 ]; then
  echo "$usage" >&2
  exit 2
fi
name=${SMOKE_NAME:-smoke-hexascope}
port=${SMOKE_PORT:-18814}
url=http://127.0.0.1:$port
tmp=${RUNNER_TEMP:-/tmp}
here=$(cd "$(dirname "$0")" && pwd)
# 偽のデータソース（e2e/frame-stub.mjs）の port・設定に書く名・道。
source_port=${SMOKE_SOURCE_PORT:-18815}
source_name=records
source_path=/records
stub_pid=

ng() {
  echo "NG: $*" >&2
  exit 1
}
up() {
  for _ in $(seq 1 40); do
    if curl -fsS "$url/healthz"; then return; fi
    sleep 0.5
  done
  return 1
}
# 偽のデータソースを止める（起こした pid だけ）。
stop_stub() {
  if [ -n "$stub_pid" ]; then
    kill "$stub_pid" 2>/dev/null || true
    wait "$stub_pid" 2>/dev/null || true
    stub_pid=
  fi
}
# 後片付け: container を消し、偽のデータソースを止める（落ちた時は、消す前に log を出す）。
cleanup() {
  if docker inspect "$name" >/dev/null 2>&1; then docker logs "$name" || true; fi
  docker rm -f -v "$name" >/dev/null 2>&1 || true
  stop_stub
}
trap cleanup EXIT

# 偽のデータソースを起こす。container から届くよう、どの口でも待ち受ける（この試しの間だけ。返すのは作り物の見本だけ）。
FRAME_STUB_LISTEN="0.0.0.0:$source_port" node "$here/../e2e/frame-stub.mjs" >"$tmp/frame-stub.log" 2>&1 &
stub_pid=$!
for _ in $(seq 1 40); do
  if curl -fsS -o /dev/null "http://127.0.0.1:$source_port$source_path"; then break; fi
  kill -0 "$stub_pid" 2>/dev/null || ng "偽のデータソースが起きなかった: $(cat "$tmp/frame-stub.log")"
  sleep 0.25
done
# データソースは、設定で渡す（hexascope は、設定が無ければ起きない）。host.docker.internal は、container から見たこの機械。
docker run -d --name "$name" --add-host host.docker.internal:host-gateway -p "127.0.0.1:$port:8080" \
  -e "HEXASCOPE_SOURCES=$source_name=http://host.docker.internal:$source_port$source_path" \
  "$image"
up | tee "$tmp/healthz.json"
jq -e '.status == "ok" and (.version | length > 0) and (.now | length > 0)' "$tmp/healthz.json" >/dev/null
# 埋め込んだ画面が、build した物か（画面を作らずに build すると、代わりの物が埋め込まれ、ここが placeholder になる。その image は通さない）。
jq -e '.web == "built"' "$tmp/healthz.json" >/dev/null || ng "/healthz の web が built でない（画面が埋め込まれていない image）: $(cat "$tmp/healthz.json")"

# 守り: 外の Host は 403・Origin の付いた書く要求は 403・Origin の無い書く要求は 405（hexascope は書く道を持たない）。
code() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
test "$(code -H 'Host: evil.example' "$url/healthz")" = 403
test "$(code -X POST -H 'Origin: https://evil.example' --data '{}' "$url/")" = 403
test "$(code -X POST --data '{}' "$url/")" = 405
# 断る答えは、restJson1 の形（header に型の名・本文は JSON の message）。
for header in 'Host: evil.example' 'Origin: https://evil.example'; do
  curl -s -D "$tmp/forbidden-head.txt" -o "$tmp/forbidden.json" -X POST -H "$header" --data '{}' "$url/"
  tr -d '\r' <"$tmp/forbidden-head.txt" | grep -qix 'x-amzn-errortype: forbidden'
  jq -e '.message | length > 0' "$tmp/forbidden.json" >/dev/null
done

# 入口: HTML で、CSP が付き（crates/server/src/lib.rs の CSP と同じ字）、inline の script と style が無い（script は src で読むだけ）。
csp="default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
curl -fsS -D "$tmp/head.txt" -o "$tmp/index.html" "$url/"
tr -d '\r' <"$tmp/head.txt" | grep -qi '^content-type: text/html'
tr -d '\r' <"$tmp/head.txt" | grep -qixF "content-security-policy: $csp"
tr -d '\r' <"$tmp/head.txt" | grep -qix 'x-content-type-options: nosniff'
grep -qi '<!doctype html>' "$tmp/index.html"
if grep -qiE '<style|style=' "$tmp/index.html"; then
  ng "入口に inline の style がある"
fi
test "$(grep -oiE '<script[^>]*>' "$tmp/index.html")" = '<script type="module" src="boot.js">' || ng "入口の script が、決まった 1 つでない"
grep -qF '<script type="module" src="boot.js"></script>' "$tmp/index.html" || ng "入口に中身のある（inline の）script がある"
test "$(code "$url/no/such")" = 404

# 画面の wasm: 型が application/wasm で、頭の 4 byte が wasm の印（\0asm）で、1 MB より大きい（代わりの物は 100 byte ほど）。
curl -fsS -D "$tmp/wasm-head.txt" -o "$tmp/hexascope_bg.wasm" "$url/hexascope_bg.wasm"
tr -d '\r' <"$tmp/wasm-head.txt" | grep -qix 'content-type: application/wasm'
tr -d '\r' <"$tmp/wasm-head.txt" | grep -qix 'x-content-type-options: nosniff'
magic=$(head -c 4 "$tmp/hexascope_bg.wasm" | od -An -tx1 | tr -d ' \n')
test "$magic" = 0061736d || ng "/hexascope_bg.wasm の頭が wasm の印でない（${magic}）"
size=$(wc -c <"$tmp/hexascope_bg.wasm" | tr -d ' ')
test "$size" -gt 1048576 || ng "/hexascope_bg.wasm が小さい（${size} byte。1 MB より大きいはず）"
# wasm を読む JavaScript: JavaScript の型で、代わりの物の字が無い。
curl -fsS -D "$tmp/js-head.txt" -o "$tmp/hexascope.js" "$url/hexascope.js"
tr -d '\r' <"$tmp/js-head.txt" | grep -qi '^content-type: text/javascript'
if grep -qF 'ci/build-web.sh' "$tmp/hexascope.js"; then
  ng "/hexascope.js が代わりの物"
fi

# 画面と一緒に配る物の許しの文（/licenses/<名>）: 画面の crate の一覧は text で、Rust の std の HTML は、画面より狭い CSP で返る。
# 決めた名のほか（server だけの一覧・musl の文・path の形）は 404。
licenses_csp="default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
curl -fsS -D "$tmp/lic-head.txt" -o "$tmp/web.third-party.txt" "$url/licenses/hexascope-web.third-party.txt"
tr -d '\r' <"$tmp/lic-head.txt" | grep -qix 'content-type: text/plain; charset=utf-8' || ng "/licenses/hexascope-web.third-party.txt の型が text/plain でない"
test "$(head -n 1 "$tmp/web.third-party.txt")" = "Third-party licenses" || ng "/licenses/hexascope-web.third-party.txt の頭の行が違う"
grep -q '^  - egui' "$tmp/web.third-party.txt" || ng "/licenses/hexascope-web.third-party.txt に画面の crate（egui）が無い"
curl -fsS -D "$tmp/std-head.txt" -o /dev/null "$url/licenses/rust-std-COPYRIGHT.html"
tr -d '\r' <"$tmp/std-head.txt" | grep -qi '^content-type: text/html' || ng "/licenses/rust-std-COPYRIGHT.html の型が text/html でない"
tr -d '\r' <"$tmp/std-head.txt" | grep -qixF "content-security-policy: $licenses_csp" || ng "/licenses/rust-std-COPYRIGHT.html の CSP が違う"
for lic in hexascope-server.third-party.txt musl-COPYRIGHT ..%2Fhexascope-server; do
  test "$(code "$url/licenses/$lic")" = 404 || ng "/licenses/$lic が 404 でない"
done

# 画面に渡す設定（/api/config）: JSON で、agent type の解説の JSON の URL だけを返す（ここでは設定しないので null）。
curl -fsS -D "$tmp/config-head.txt" -o "$tmp/config.json" "$url/api/config"
tr -d '\r' <"$tmp/config-head.txt" | grep -qix 'content-type: application/json' || ng "/api/config の型が application/json でない"
jq -e '. == {"agentDocs": null}' "$tmp/config.json" >/dev/null || ng "/api/config が agentDocs（null）だけの形でない: $(cat "$tmp/config.json")"
grep -qF 'href="licenses/hexascope-web.third-party.txt"' "$tmp/index.html" || ng "入口が許しの文の一覧を指していない"

# データソースの一覧（/api/sources）: 設定に書いた名が 1 つで、それが既定。
curl -fsS -o "$tmp/sources.json" "$url/api/sources"
jq -e --arg name "$source_name" '.default == $name and ([.sources[].name] == [$name])' "$tmp/sources.json" >/dev/null ||
  ng "/api/sources が、設定の名 1 つと既定の名の形でない: $(cat "$tmp/sources.json")"

# データソースを読む道（/api/frame）: source を書かない問いは、既定のデータソースへ中継する。container の外のデータソースに届く。
# 直近 1 日の窓。時刻の作り方は、GNU の date と BSD の date の両方で通る形にする。
to=$(date -u +%Y-%m-%dT%H:%M:%SZ)
from=$(date -u -d '1 day ago' +%Y-%m-%dT%H:%M:%SZ 2>/dev/null || date -u -v-1d +%Y-%m-%dT%H:%M:%SZ)
frame="$url/api/frame?from=$from&to=$to"
status=$(curl -s -D "$tmp/frame-head.txt" -o "$tmp/frame.json" -w '%{http_code}' "$frame")
test "$status" = 200 || ng "/api/frame が $status を返した（データソースに届いていない）: $(cat "$tmp/frame.json")"
tr -d '\r' <"$tmp/frame-head.txt" | grep -qix 'content-type: application/json'
tr -d '\r' <"$tmp/frame-head.txt" | grep -qix 'cache-control: no-store'
jq -e '.protocol == "hexascope/1" and .truncated == false and (.asOf | length > 0) and (.values | type == "array") and (.fields | length > 0)' "$tmp/frame.json" >/dev/null
# 名を書いた問いも、同じデータソースへ届く。一覧に無い名は 404（データソースには聞かない）。
test "$(code "$frame&source=$source_name")" = 200
test "$(code "$frame&source=nope")" = 404
# 引数の誤りは 400（データソースには聞かない）。
test "$(code "$url/api/frame")" = 400

# 止める合図（SIGTERM）で、自分から終わるか（PID 1 は受け口が無いと合図を無視し、docker が 10 秒後に SIGKILL で落とす:
# 終わりの code が 137 になる）。起こし直しても答える。
docker stop "$name"
test "$(docker inspect -f '{{.State.ExitCode}}' "$name")" = 0
docker start "$name"
up | tee "$tmp/healthz.json"
jq -e '.status == "ok" and .web == "built"' "$tmp/healthz.json" >/dev/null
# 起きた時の行に、版・待ち受ける所・データソースの名・既定の名が出る（grep -q に pipe でつながない: grep が先に終わると、書く側が SIGPIPE で落ちる）。
logs=$(mktemp)
docker logs "$name" >"$logs" 2>&1
grep -q "hexascope .* listen=0.0.0.0:8080 agent_docs=- sources=$source_name default=$source_name" "$logs"
grep -q 'signal SIGTERM' "$logs"
rm -f "$logs"

# データソースを止めても、hexascope は生きていると答え、入口は出る。データソースを読む道は 502（restJson1 の形の BadGateway）。
stop_stub
curl -fsS "$url/healthz" >/dev/null
curl -fsS -o /dev/null "$url/"
test "$(curl -s -D "$tmp/frame-head.txt" -o "$tmp/frame.json" -w '%{http_code}' --max-time 25 "$frame")" = 502
tr -d '\r' <"$tmp/frame-head.txt" | grep -qix 'x-amzn-errortype: badgateway'
jq -e '.message | length > 0' "$tmp/frame.json" >/dev/null
echo "image は動く: ${image}"
