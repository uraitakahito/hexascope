#!/usr/bin/env bash
# image が、空の image の中で起き、/healthz に答え（埋め込んだ画面が build した物で）、外の Host と browser からの書き込みを断り、
# 入口の HTML が CSP の決まりどおりに出て、画面の wasm が本物で、画面と一緒に配る物の許しの文が /licenses/ で読めて、/api/config が設定を返し、
# four-keys に聞く先を設定しない時に /api/four-keys が 404（NotFound）で、castlist に名で届いて /api/rows が castlist の API を通して動き、
# castlist を止めると 502 を返し、止める合図で自分から終わり、起こし直しても答えるかを見る。four-keys に聞く先を設定した 2 つ目の
# hexascope では、/api/config の fourKeys が真で、four-keys に名で届いて /api/four-keys が JSON を返し、four-keys を止めると 502 を返すかを見る。
# 呼ぶ先は、出した版の castlist と four-keys の image（ghcr.io の物を digest で取る。ci/upstream.env）を、同じ network に起こす。
# 使い方: ci/smoke-image.sh <image>
# container の名は smoke-hexascope で始める（hexascope・castlist の設定の守りの match（--name hexascope など）に当てないため）。
# 手元で流す時は、名と port を SMOKE_NAME・SMOKE_PORT・SMOKE_FOUR_KEYS_PORT で替えられる（既定は smoke-hexascope と 18814・18815。
# 動いている pagetray・castlist・callboard・hexascope・four-keys の port（8801〜8804・8807）とは別の port にする）。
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
# four-keys に聞く先を設定した hexascope（$name-fk）。
fk_port=${SMOKE_FOUR_KEYS_PORT:-18815}
fk_url=http://127.0.0.1:$fk_port
tmp=${RUNNER_TEMP:-/tmp}
here=$(cd "$(dirname "$0")" && pwd)
# 呼ぶ先（出した版の image と版。ci/upstream.env）。版は、定義を取った tag（ci/gen.sh）と同じにする（下で突き合わせる）。
# upstream.env は shellcheck に渡す file（ci/*.sh）の外なので、中を追わせない。
# shellcheck disable=SC1091
. "$here/upstream.env"
# 定義を取った版と、ここで起こす image の版がずれていないか（片方だけ上げると、古い image を相手に通ってしまう）。
tag=$(sed -n 's/^CASTLIST_TAG=v\(.*\)$/\1/p' "$here/gen.sh")
if [ "$tag" != "$CASTLIST_VERSION" ]; then
  echo "NG: ci/gen.sh の CASTLIST_TAG（v${tag}）と、ci/upstream.env の版（${CASTLIST_VERSION}）が違う" >&2
  exit 1
fi
tag=$(sed -n 's/^FOURKEYS_TAG=v\(.*\)$/\1/p' "$here/gen.sh")
if [ "$tag" != "$FOURKEYS_VERSION" ]; then
  echo "NG: ci/gen.sh の FOURKEYS_TAG（v${tag}）と、ci/upstream.env の four-keys の版（${FOURKEYS_VERSION}）が違う" >&2
  exit 1
fi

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
# 後片付け: container と network を消す（落ちた時は、消す前に log を出す）。
cleanup() {
  for c in "$name" "$name-fk" "$name-castlist" "$name-four-keys"; do
    if docker inspect "$c" >/dev/null 2>&1; then docker logs "$c" || true; fi
    docker rm -f -v "$c" >/dev/null 2>&1 || true
  done
  docker network rm "$name-net" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# 同じ network の container は、名で引ける。castlist と four-keys は host に出さない（hexascope だけが聞く）。
docker network create "$name-net" >/dev/null
docker run -d --name "$name-castlist" --network "$name-net" "$CASTLIST_IMAGE"
docker run -d --name "$name-four-keys" --network "$name-net" "$FOURKEYS_IMAGE"
docker run -d --name "$name" --network "$name-net" -p "127.0.0.1:$port:8080" \
  -e "HEXASCOPE_CASTLIST_URL=http://$name-castlist:8080" \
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
# 断る答えは、castlist・pagetray・callboard の誤りと同じ restJson1 の形（header に型の名・本文は JSON の message）。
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

# 画面に渡す設定（/api/config）: JSON で、手伝いの種類の解説の JSON の URL（ここでは設定しないので null）・four-keys に聞く先が在るか
# （設定しないので false）・callboard への link の頭（既定）を返す。
curl -fsS -D "$tmp/config-head.txt" -o "$tmp/config.json" "$url/api/config"
tr -d '\r' <"$tmp/config-head.txt" | grep -qix 'content-type: application/json' || ng "/api/config の型が application/json でない"
jq -e '.agentDocs == null and .fourKeys == false and .callboardLink == "http://127.0.0.1:8803"' "$tmp/config.json" >/dev/null || ng "/api/config が設定の無い時の形でない: $(cat "$tmp/config.json")"
# four-keys に聞く先を設定しないので、/api/four-keys は 404（restJson1 の形の NotFound）。
curl -s -D "$tmp/four-keys-head.txt" -o "$tmp/four-keys.json" "$url/api/four-keys?from=2026-11-23T00:00:00Z&to=2026-11-30T00:00:00Z"
tr -d '\r' <"$tmp/four-keys-head.txt" | grep -qix 'x-amzn-errortype: notfound' || ng "/api/four-keys が設定の無い時に NotFound でない: $(cat "$tmp/four-keys.json")"
grep -qF 'href="licenses/hexascope-web.third-party.txt"' "$tmp/index.html" || ng "入口が許しの文の一覧を指していない"

# 中継の道: castlist に container の名で届き、Host: 127.0.0.1 で聞けている（castlist は、ほかの Host を断る）。
# 直近 1 日の窓。空の台帳なので、行は 0 でよい。時刻の作り方は、GNU の date と BSD の date の両方で通る形にする。
to=$(date -u +%Y-%m-%dT%H:%M:%SZ)
from=$(date -u -d '1 day ago' +%Y-%m-%dT%H:%M:%SZ 2>/dev/null || date -u -v-1d +%Y-%m-%dT%H:%M:%SZ)
rows="$url/api/rows?from=$from&to=$to"
# castlist が起きるまで、少し待つ（それまでは 502）。
status=000
for _ in $(seq 1 40); do
  status=$(curl -s -D "$tmp/rows-head.txt" -o "$tmp/rows.json" -w '%{http_code}' "$rows")
  if [ "$status" = 200 ]; then break; fi
  sleep 0.5
done
test "$status" = 200 || ng "/api/rows が $status を返した（castlist に届いていない）: $(cat "$tmp/rows.json")"
tr -d '\r' <"$tmp/rows-head.txt" | grep -qix 'content-type: application/json'
tr -d '\r' <"$tmp/rows-head.txt" | grep -qix 'cache-control: no-store'
jq -e '.truncated == false and .castlistCalls >= 1 and (.asOf | length > 0) and (.rows.t | type == "array") and (.actors | type == "array")' "$tmp/rows.json" >/dev/null
# 引数の誤りは 400（castlist には聞かない）。
test "$(code "$url/api/rows")" = 400

# 止める合図（SIGTERM）で、自分から終わるか（PID 1 は受け口が無いと合図を無視し、docker が 10 秒後に SIGKILL で落とす:
# 終わりの code が 137 になる）。起こし直しても答える。
docker stop "$name"
test "$(docker inspect -f '{{.State.ExitCode}}' "$name")" = 0
docker start "$name"
up | tee "$tmp/healthz.json"
jq -e '.status == "ok" and .web == "built"' "$tmp/healthz.json" >/dev/null
# 起きた時の行に、版と聞く先が出る（grep -q に pipe でつながない: grep が先に終わると、書く側が SIGPIPE で落ちる）。
logs=$(mktemp)
docker logs "$name" >"$logs" 2>&1
grep -q "hexascope .* listen=0.0.0.0:8080 castlist=http://$name-castlist:8080" "$logs"
grep -q 'signal SIGTERM' "$logs"
rm -f "$logs"

# four-keys に聞く先を設定した hexascope: /api/config の fourKeys が真で、four-keys（空の記録）に container の名で届き、
# Host: 127.0.0.1 で聞けている（four-keys は、ほかの Host を断る）。/api/four-keys は 200 で、変更と週の数の JSON。
docker run -d --name "$name-fk" --network "$name-net" -p "127.0.0.1:$fk_port:8080" \
  -e "HEXASCOPE_CASTLIST_URL=http://$name-castlist:8080" \
  -e "HEXASCOPE_FOUR_KEYS_URL=http://$name-four-keys:8080" \
  "$image"
for _ in $(seq 1 40); do
  if curl -fsS -o /dev/null "$fk_url/healthz"; then break; fi
  sleep 0.5
done
curl -fsS -o "$tmp/fk-config.json" "$fk_url/api/config"
jq -e '.fourKeys == true and .callboardLink == "http://127.0.0.1:8803"' "$tmp/fk-config.json" >/dev/null || ng "/api/config の fourKeys が真でない: $(cat "$tmp/fk-config.json")"
four_keys="$fk_url/api/four-keys?from=$from&to=$to"
# four-keys が起きるまで、少し待つ（それまでは 502）。
status=000
for _ in $(seq 1 40); do
  status=$(curl -s -D "$tmp/fk-head.txt" -o "$tmp/fk.json" -w '%{http_code}' "$four_keys")
  if [ "$status" = 200 ]; then break; fi
  sleep 0.5
done
test "$status" = 200 || ng "/api/four-keys が $status を返した（four-keys に届いていない）: $(cat "$tmp/fk.json")"
tr -d '\r' <"$tmp/fk-head.txt" | grep -qix 'content-type: application/json'
tr -d '\r' <"$tmp/fk-head.txt" | grep -qix 'cache-control: no-store'
jq -e '(.from | length > 0) and (.to | length > 0) and (.asOf | length > 0) and .truncated == false and (.changes | type == "array") and (.weeks | type == "array")' "$tmp/fk.json" >/dev/null || ng "/api/four-keys の答えの形が違う: $(cat "$tmp/fk.json")"
logs=$(mktemp)
docker logs "$name-fk" >"$logs" 2>&1
grep -q "four_keys=http://$name-four-keys:8080" "$logs" || ng "起きた行に four-keys の聞く先が無い"
rm -f "$logs"
# four-keys を止めると、/api/four-keys は 502（restJson1 の形の BadGateway）。hexascope は生きている。
docker stop "$name-four-keys" >/dev/null
curl -fsS "$fk_url/healthz" >/dev/null
test "$(curl -s -D "$tmp/fk-head.txt" -o "$tmp/fk.json" -w '%{http_code}' --max-time 25 "$four_keys")" = 502 || ng "four-keys を止めても /api/four-keys が 502 でない"
tr -d '\r' <"$tmp/fk-head.txt" | grep -qix 'x-amzn-errortype: badgateway'
jq -e '.message | length > 0' "$tmp/fk.json" >/dev/null

# castlist を止めても、hexascope は生きていると答え、入口は出る。中継の道は 502（restJson1 の形の BadGateway）。
docker stop "$name-castlist" >/dev/null
curl -fsS "$url/healthz" >/dev/null
curl -fsS -o /dev/null "$url/"
test "$(curl -s -D "$tmp/rows-head.txt" -o "$tmp/rows.json" -w '%{http_code}' --max-time 25 "$rows")" = 502
tr -d '\r' <"$tmp/rows-head.txt" | grep -qix 'x-amzn-errortype: badgateway'
jq -e '.message | length > 0' "$tmp/rows.json" >/dev/null
echo "image は動く: ${image}"
