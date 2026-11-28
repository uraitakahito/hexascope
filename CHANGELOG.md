# 変えたこと

版ごとに、画面と、呼ぶ先（castlist）の要る版と、動かし方（設定）が変わったかを書く。release の tag は、その版の節（`## <版>`）が無いと通らない（`ci/check-release-version.sh`）。

## 0.1.0

まだ出していない。段ごとに足す。今入っている物:

- **サーバーの骨**: binary `usagescope-server`。設定は環境変数 `USAGESCOPE_LISTEN`（待ち受ける所。既定は `0.0.0.0:8080`）と `USAGESCOPE_CASTLIST_URL`（castlist に聞く先。`http://<host>:<port>` の形。**要る**。無い・形が違うなら、訳を出して起きない）。`GET /healthz`（生きているかと版と今の時刻の JSON）と、画面がまだ無いことを書いた入口（`GET /`）。止める合図（SIGTERM・SIGINT）で、走っている物を終えてから閉じる。
- **守り**: castlist・pagetray・callboard と同じ（`Host` が `127.0.0.1`・`localhost` だけ・`Origin` の付いた書く要求は 403・時間切れ 5 秒（`/api/rows` だけ 20 秒）・本文 2 MiB・`nosniff`・`no-referrer`・画面の応答に CSP）。書く道を持たないので、`GET`・`HEAD` のほかの method は 405。CSP の `script-src` は `'self' 'wasm-unsafe-eval'`（画面を WebAssembly で配るため。JavaScript の `eval` は許さない）。
- **使用量の行の中継**: `GET /api/rows?from=<RFC 3339>&to=<RFC 3339>`。castlist の `ListUsage` を、聞かれるたびに読んで、小さな形（列ごとの配列の JSON。model・役割・課題・手伝いの種類は、名の表への番号）で返す。何も覚えない（控えも cache も持たない）。後で足す画面が読む、ただ 1 つの API。
  - 役割はアクターのラベル `tpm.role`、課題は `tpm.subject`（無ければ `tpm.key`）で引く（callboard の使用量の画面と同じ）。
  - 上限: 期間は 366 日まで（超えれば 400）。castlist には 31 日までの窓に分けて、1 頁 1,000 行で聞き、頁は合わせて 100 まで。castlist への 1 回の問いは 3 秒、読む全体は 15 秒。頁の上限か 15 秒の期限で切れた時は、そこまでの行に `truncated: true` と `truncatedBy`（`"pages"`・`"time"`）を付けて 200 で返す。
  - castlist を読むのは 1 度に 1 つ。後の問いは並んで待ち、待ちが 4 つを超えたら 503。並んで待つ内に期限が来て、1 頁も読めなかった時も 503。castlist に聞けない時は 502。
- **要る castlist の版**: 2.1.0 から（`ListUsage`）。
- 画面は、まだ無い。
