# 変えたこと

版ごとに、画面と、呼ぶ先（castlist）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。

## 0.3.0

まだ出していない。

- **時の帯**（散布図と空間の下）: 期間を棒に分けた金額（USD）と、時の窓と、再生の ▶/■。帯の上で引いて窓を作る・窓の中を引いて動かす・端を引いて端を動かす・2 度押しか Esc で外す。▶ か Space で、期間を 20 秒で渡る速さで窓を進め、終わりで止める。窓の外の点は、どちらの図でも灰で薄く描き、指を乗せても枠を出さず、押しても選ばない（前に選んだ点は残す）。空間の GPU は、点ごとの時刻と、毎枚の窓の値で内外を決めるので、窓を動かしても点を送り直さない。読み直しでは窓を保ち（期間の外へ出た分は縮める）、期間の選び替えでは外す。
  - 入口の URL の `#` の引数に `window`（`<始め>/<終わり>`。RFC 3339）と `play`（`1` で再生）を足した（例 `/#view=space&window=2026-11-27T00:00:00Z/2026-11-28T00:00:00Z&play=1`）。
  - `data-` の欄に `data-window`・`data-playing`・`data-inside`（窓の内の点の数）・`data-probe-outside`（窓の外のいちばん手前の点の中心）を足した。`data-probe` は、窓の内のいちばん手前の点にした（窓が無ければ今までどおり）。
  - Esc は、窓が在れば窓を外し、空間の選びは外さない（窓が無ければ、今までどおり選びを外す）。Space と Esc を画面が取るのは、部品に focus が無く、選びが開いていない時だけ。
  - 窓の外の灰の点は、空間でも奥の点を隠さない（GPU でも深さを書かない）。

## 0.2.0

3D の空間の画面を足した版。散布図（2D）に加えて、X 軸・Y 軸・Z 軸・色・大きさの 5 つの欄を選んで、回せる空間で見る。空間の点は GPU で描く。時の窓・表は、まだ無い。

- **3D の空間の計算**（芯。画面はまだ変わらない）: 目（向き・距離）とその行列・点を画面に写す・指に近い点を選ぶ・欄の割り当てから点の 3D の位置を作る（カテゴリの欄の散らしは、点のまとめの鍵の字から決め、読み直しで行が増えても替わらない。箱の中の位置そのものは、帯の順と軸の幅が答えに依るので、読み直しで動きうる）・軸の目盛りと、重なる字の間引き。
- **空間の画面**（3D）: 上の帯で「散布図」と「空間」を切り替える。空間は X 軸・Y 軸・Z 軸・色・大きさの 5 つの欄（初めは モデル・役割・出力トークン・金額・回の数）で、軸の箱と格子・3 本の軸の目盛り（重なる字は間引く）を egui の Painter で、点（遠い点ほど小さい）を GPU で描く（下の「空間の点を GPU で描く」）。引いて回す・輪で寄る・2 度押して目を戻す・点に指を乗せると中身の枠・押して選ぶと右の盤に中身。
  - 欄の割り当ては画面ごとに持つ（行き来しても、それぞれの画面で選んだ割り当てが残る）。
  - 空間の目は、空間の欄を替えた時だけ既定に戻し、読み直しと期間の替わりでは保つ（散布図の範囲は、今までどおり答えごとに戻す）。
  - 選んだ点は、まとめの鍵（席・10 分の枠・モデル・手伝いの種類）で持つ。読み直しで点の並びがずれても同じ点を選んだまま、その点が無くなれば選びを外す。
  - `data-` の欄に `data-view`（`scatter`・`space`）・`data-z`・`data-selected`・`data-renderer`（ブラウザでは `gpu`）・`data-drawn`（描いた点の数）・`data-probe`（いちばん手前に描いた点の中心）を足した。`data-x` などは、今の画面の割り当て。
  - 入口の URL の `#` の引数に `view`（`scatter`・`space`）と `z` を足した（例 `/#view=space&z=turns&x=role`）。`x`・`y`・`color`・`size` は、`view` で開く画面の割り当てに効く。
- **空間の点を GPU で描く**（WebGPU。使えなければ WebGL2）: 点を GPU に送るのは答えか割り当てが替わった時だけで、目を回す間は目の行列だけを送る。5 万行（4.9 万点）でも、回し続けて 60 枚/秒（点も egui の Painter で描いた時は 15〜20 枚/秒。どちらも、点の重なりを描く順に依らなくした 2 度の描きの前に、手元の Chrome で測った数）。軸・字・枠は今までどおり Painter。依存に `bytemuck`（画面の wasm の時だけ）。wasm は 7.9 MB（gzip 後 2.4 MB）。
- **選び**: 押して選ぶのは、押した所に点が在る時だけ。点の無い所の押しと 2 度押しでは、選びを外さない（外すのは Esc）。
- **依存**: 生成した castlist の client の、使っていない TLS の features を外した（古い `rustls` が `Cargo.lock` から消え、GitHub の弱点の知らせも閉じた。build の中身は変わらない）。
- **呼ぶ先の要る版**: 変わらない（castlist は 2.1.0 から）。
- **動かし方**: 変わらない（image を `ghcr.io/uraitakahito/usagescope:v0.2.0` にして起こし直す。設定・口・data は 0.1.0 と同じ。data が無いので、写しも移行も要らない）。

## 0.1.0

初めの版。AI の使用量（トークンと額）を、見る人が選んだ 4 つの欄（X 軸・Y 軸・色・大きさ）の 2D の散布図で見る画面と、それを配るサーバー。画面は Rust と egui（WebAssembly）で作り、データは、聞かれるたびに castlist の使用量の行（`ListUsage`）を読んで、小さな形で中継する。data は持たない（DB も volume も無い）。3D・時の窓・表は、まだ無い。

- **サーバーの骨**: binary `usagescope-server`。設定は環境変数 `USAGESCOPE_LISTEN`（待ち受ける所。既定は `0.0.0.0:8080`）と `USAGESCOPE_CASTLIST_URL`（castlist に聞く先。`http://<host>:<port>` の形。**要る**。無い・形が違うなら、訳を出して起きない）。`GET /healthz`（生きているかと版と今の時刻と、埋め込んだ画面が build した物（`"web": "built"`）か代わりの物（`"placeholder"`）かの JSON）。止める合図（SIGTERM・SIGINT）で、走っている物を終えてから閉じる。
- **守り**: castlist・pagetray・callboard と同じ（`Host` が `127.0.0.1`・`localhost` だけ・`Origin` の付いた書く要求は 403・時間切れ 5 秒（`/api/rows` だけ 20 秒）・本文 2 MiB・`nosniff`・`no-referrer`・画面の応答に CSP）。書く道を持たないので、`GET`・`HEAD` のほかの method は 405。CSP の `script-src` は `'self' 'wasm-unsafe-eval'`（画面を WebAssembly で配るため。JavaScript の `eval` は許さない）。
- **画面**（`GET /`）: Rust と egui（WebAssembly）の画面。直近 31 日（7 日・31 日・90 日・1 年から選べる）の使用量の行を、見る人が選んだ 4 つの欄（X 軸・Y 軸・色・大きさ。初めは 時刻・金額・モデル・出力トークン）の 2D の散布図にする。欄は 13（時刻・モデル・役割・課題・席・手伝いの種類・金額・入力・出力・cache 読み・cache 書きのトークン・回の数・文脈の長さ）。
  - 同じ席・同じ 10 分（UTC）・同じモデル・同じ手伝いの種類の行は、1 つの点にまとめる（数は足し、文脈の長さは大きい方）。金額・トークン・回の数は log の軸。カテゴリは、金額の合計が大きい順。
  - 「読み直す」と、10 分おきの自動の読み直し（画面を描いている間だけ）。答えが途中までなら帯を出す。castlist に届かない時は、前に読めた行を出したまま、帯に訳と最後に読めた時刻を出す。
  - 画面の file（`/app.css`・`/boot.js`・`/favicon.svg`・`/usagescope.js`・`/usagescope_bg.wasm`）は binary に埋め込み、`Cache-Control: no-cache` と `ETag`（合えば 304）を付けて配る。入口の HTML に inline の script・style は無い（CSP は変えていない）。`Accept-Encoding: gzip` の問いには、画面の file と `/api/rows` を gzip で返す。
  - 入口の URL の `#` の引数で、初めの期間と欄の割り当てを渡せる（例 `/#days=7&x=model&y=cost&color=role&size=turns`。`days` は 7・31・90・365、ほかは欄の id。知らない名・値は読み飛ばす）。その画面への link を渡せる。
  - 画面は canvas 1 枚なので、ブラウザのページ内の検索と読み上げは効かない。今の状態は `document.body` の `data-` の欄（`data-state` など）に書く。
- **使用量の行の中継**: `GET /api/rows?from=<RFC 3339>&to=<RFC 3339>`。castlist の `ListUsage` を、聞かれるたびに読んで、小さな形（列ごとの配列の JSON。席・model・役割・課題・手伝いの種類は、名の表への番号）で返す。何も覚えない（控えも cache も持たない）。画面が読む、ただ 1 つの API。
  - 役割はアクターのラベル `tpm.role`、課題は `tpm.subject`（無ければ `tpm.key`）で引く（callboard の使用量の画面と同じ）。
  - 上限: 期間は 366 日まで（超えれば 400）。castlist には 31 日までの窓に分けて、1 頁 1,000 行で聞き、頁は合わせて 100 まで。castlist への 1 回の問いは 3 秒、読む全体は 15 秒。頁の上限か 15 秒の期限で切れた時は、そこまでの行に `truncated: true` と `truncatedBy`（`"pages"`・`"time"`）を付けて 200 で返す。
  - castlist を読むのは 1 度に 1 つ。後の問いは並んで待ち、待ちが 4 つを超えたら 503。並んで待つ内に期限が来て、1 頁も読めなかった時も 503。castlist に聞けない時は 502。
- **まだ無い物**: 3D・時の窓・表。
- **呼ぶ先の要る版**: castlist は 2.1.0 から（`ListUsage`）。それより古い castlist に向けると、usagescope は起きるが、`/api/rows` が 502 になる。
- **動かし方**: image は `ghcr.io/uraitakahito/usagescope:v0.1.0`（arm64。中身は binary `usagescope-server` 1 つで、画面はその中に埋め込んである）。host の `127.0.0.1:8804` に出し、castlist に聞く先を `USAGESCOPE_CASTLIST_URL` で渡す（`container run -d --name usagescope -p 127.0.0.1:8804:8080 -m 200M -c 1 -e USAGESCOPE_CASTLIST_URL=http://castlist.box:8080 ghcr.io/uraitakahito/usagescope:v0.1.0`。本の「動かす」）。data も volume も持たないので、止めても、起こし直しても、失う物は無い。`/healthz` の `web` が `built` なら、画面の入った image。
