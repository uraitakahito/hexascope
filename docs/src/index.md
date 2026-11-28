# usagescope

AI の使用量（トークンと額）を、見る人が選んだ欄（次元）で見る画面。

- 画面は Rust と egui（WebAssembly）で作り、usagescope のサーバーが配る。
- データは castlist（アクターの台帳）から読む。usagescope は data を持たない（DB も volume も無い）。止めても、起こし直しても、失う物は無い。

まだ release は無い。今あるのは、サーバーの骨だけ: 入口の守りと、生きているかを答える道（`GET /healthz`）と、画面がまだ無いことを書いた入口（`GET /`）。画面も、castlist を読む所も、まだ無い（段ごとに足す。変えたことは repo の `CHANGELOG.md`）。

## 守り

castlist・pagetray・callboard と同じ守りを、usagescope の入口に持つ。

- `Host` が `127.0.0.1`・`localhost`（port は問わない）でない要求は 403（外の site が名前を付け替えて届ける要求を断る物）。
- usagescope は書く道を持たない。`GET`・`HEAD` のほかの要求は、`Origin` が付いていれば 403（browser で開いたほかのページからの書き込みを断る物）、付いていなくても 405。
- 画面（HTML）の応答には Content-Security-Policy を付け、usagescope 自身が配る script と style だけを許す（inline の script と style も断る）。`script-src` には `'wasm-unsafe-eval'` を足してある。画面を WebAssembly で配るためで、wasm を組んで動かすことだけを許し、JavaScript の `eval` は許さない。
- どの答えにも、型の推し量りを止める header（`X-Content-Type-Options: nosniff`）と、referrer を送らせない header（`Referrer-Policy: no-referrer`）を付ける。
- 1 つの問い合わせは 5 秒まで（過ぎれば 503）、本文は 2 MiB まで（超えれば 413）。
- 断る答えは、castlist・pagetray・callboard と同じ形の JSON（header `X-Amzn-Errortype` に型の名、本文に `message`・`code`・`values`）。`Host`・`Origin`・method で断った要求は、記録（stdout）に 1 行残す。
