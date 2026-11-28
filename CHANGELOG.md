# 変えたこと

版ごとに、画面と、呼ぶ先（castlist）の要る版と、動かし方（設定）が変わったかを書く。release の tag は、その版の節（`## <版>`）が無いと通らない（`ci/check-release-version.sh`）。

## 0.1.0

まだ出していない。段ごとに足す。今入っている物:

- **サーバーの骨**: binary `usagescope-server`。設定は環境変数 `USAGESCOPE_LISTEN`（待ち受ける所。既定は `0.0.0.0:8080`）。`GET /healthz`（生きているかと版と今の時刻の JSON）と、画面がまだ無いことを書いた入口（`GET /`）。止める合図（SIGTERM・SIGINT）で、走っている物を終えてから閉じる。
- **守り**: castlist・pagetray・callboard と同じ（`Host` が `127.0.0.1`・`localhost` だけ・`Origin` の付いた書く要求は 403・時間切れ 5 秒・本文 2 MiB・`nosniff`・`no-referrer`・画面の応答に CSP）。書く道を持たないので、`GET`・`HEAD` のほかの method は 405。CSP の `script-src` は `'self' 'wasm-unsafe-eval'`（画面を WebAssembly で配るため。JavaScript の `eval` は許さない）。
- 画面と、castlist を読む所は、まだ無い。
