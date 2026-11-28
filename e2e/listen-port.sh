#!/bin/sh
# 起こした server が待ち受けた port を、OS（lsof）に聞いて、stdout に 1 行（listen=127.0.0.1:<port>）で出す。
# 出した版の castlist-server（2.1.1）は、port を 0 にして待ち受けさせると、起きた行の listen= に
# 設定の字（127.0.0.1:0）を出し、取れた port を出さない。その間、この script が、server の代わりに port を知らせる
# （playwright.config.ts の webServer の wait が、この行から port を読む）。
# 使い方: listen-port.sh <server の binary> [引数…]（環境変数で 127.0.0.1:0 を渡して起こす）
set -eu

command -v lsof >/dev/null || { echo "listen-port.sh: lsof が無い" >&2; exit 1; }
"$@" &
pid=$!
tries=0
while :; do
  port=$(lsof -nP -a -p "$pid" -iTCP -sTCP:LISTEN -Fn 2>/dev/null | sed -n 's/^n127\.0\.0\.1:\([0-9][0-9]*\)$/\1/p' | head -n 1)
  [ -n "$port" ] && break
  # 待ち受ける前に終わった（DB を開けないなど）。server の終わりの code で終わる。
  if ! kill -0 "$pid" 2>/dev/null; then
    wait "$pid"
    exit $?
  fi
  tries=$((tries + 1))
  if [ "$tries" -gt 600 ]; then
    echo "listen-port.sh: 60 秒の内に待ち受けない: $1" >&2
    kill "$pid"
    exit 1
  fi
  sleep 0.1
done
echo "listen-port.sh listen=127.0.0.1:$port "
wait "$pid"
