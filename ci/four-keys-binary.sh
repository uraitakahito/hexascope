#!/usr/bin/env bash
# 出した版の four-keys の image（ci/upstream.env）から、server の binary（image の中の /four-keys-server）を取り出す。
# ブラウザの試験（e2e/）が、この binary を一時の DB で起こして、hexascope の相手にする（CI の job e2e）。
# image は arm64 の Linux の静的な binary なので、同じ種類の機械（CI の ubuntu-24.04-arm）でだけ動く。
# ほかの機械（macOS など）では、four-keys の同じ版の tag を build した binary を使う（docs/src/development.md）。
# 使い方: ci/four-keys-binary.sh <置く path>
set -euo pipefail

out=${1:?使い方: ci/four-keys-binary.sh <置く path>}
here=$(cd "$(dirname "$0")" && pwd)
# upstream.env は shellcheck に渡す file（ci/*.sh）の外なので、中を追わせない。
# shellcheck disable=SC1091
. "$here/upstream.env"

id=$(docker create "$FOURKEYS_IMAGE")
trap 'docker rm -f "$id" >/dev/null' EXIT
docker cp "$id:/four-keys-server" "$out"
chmod +x "$out"
echo "取り出した: $out（four-keys $FOURKEYS_VERSION）"
