#!/bin/sh
# 起こした server が待ち受けた port を、OS（lsof）に聞いて、stdout に 1 行（listen=127.0.0.1:<port>）で出す。
# 出した版の castlist-server（2.1.1）は、port を 0 にして待ち受けさせると、起きた行の listen= に
# 設定の字（127.0.0.1:0）を出し、取れた port を出さない。その間、この script が、server の代わりに port を知らせる
# （playwright.config.ts の webServer の wait が、この行から port を読む）。
# 出した版の castlist が、起きた行に取れた port を出すようになったら（まだ。pagetray は t-x36a の pagetray#91 で出すようにした）、
# この script を外して、castlist を直に起こす。今の版（castlist 2.1.1）は出さない。
# 止めるのは、Playwright の既定のとおり、組ごと（process group に SIGKILL）。この script だけに合図が来た時は、server に渡す。
# 使い方: listen-port.sh <server の binary> [引数…]（環境変数で 127.0.0.1:0 を渡して起こす）
set -eu

command -v lsof >/dev/null || { echo "listen-port.sh: lsof が無い" >&2; exit 1; }
"$@" &
pid=$!
trap 'kill -TERM "$pid" 2>/dev/null' TERM INT
while :; do
  port=$(lsof -nP -a -p "$pid" -iTCP -sTCP:LISTEN -Fn 2>/dev/null | sed -n 's/^n127\.0\.0\.1:\([0-9][0-9]*\)$/\1/p' | head -n 1)
  [ -n "$port" ] && break
  # 待ち受ける前に終わった（DB を開けないなど）。server の終わりの code で終わる。
  if ! kill -0 "$pid" 2>/dev/null; then
    wait "$pid"
    exit $?
  fi
  # 待つ長さは、Playwright の webServer の timeout に任せる（ここでは数えない）。
  sleep 0.1
done
echo "listen-port.sh listen=127.0.0.1:$port"
wait "$pid"
