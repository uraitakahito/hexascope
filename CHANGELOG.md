# 変えたこと

版ごとに、画面と、呼ぶ先（castlist）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。

## 0.9.0

選べる欄に「1 回あたりの金額 (USD)」を足す版（t-jyst。Product Manager の答え「hexascope でも 1 回あたりのコストを見たい」）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.8.0 と同じ。

- **欄「1 回あたりの金額 (USD)」**（id `costPerResponse`）: 点の金額 ÷ 点の回の数（回は AI（model）の返事 1 つ）。X・Y・Z の軸・色・大きさ・表の列に選べ、選びの並びは金額の隣。既定は log の軸で、下の端は 0.0001 ドル（安い model の 1 回は 0.001 ドルを下回るため。金額は 0.001 ドルのまま）。目盛りの字は `$0.0005` の形、点の字は小数 3 桁（`$0.106`。0.001 ドルより小さければ 4 桁）。回の数が 0 の点（castlist の行では起きない）は値が無く、字は「—」。
- **点の枠と右の盤**: 金額と回の数の行に「1 回 $0.122」を足した。
- **表**: 列が 14 になった。1 回あたりの金額で並べると、割った値の順（回の数が 0 の点は、いちばん小さい）。
- **URL の引数**（`#x=costPerResponse` など）と **`data-` の欄**（`data-x="costPerResponse"` など）に、新しい id が入る。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.9.0`。本の「動かす」の「版を上げる」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.8.0

数の欄の軸ごとに、log と等間隔（リニア）を選べるようにする版（HEXASCOPE-1 の段 2）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.7.0 と同じ。

- **軸の刻み方の選び**: 左の盤の、数の欄の軸（散布図の X・Y、空間の X・Y・Z）の選びの下に「log」「等間隔」の button。初めは欄の既定（金額・トークン・回の数は log、文脈の長さは等間隔）。選びは画面ごと・軸ごとに持ち、その軸の欄を選び替えると、新しい欄の既定に戻る。散布図では刻み方を替えると図の範囲が初めに戻り、空間では回した向きを保つ。色と大きさは、いつも欄の既定の刻み方。
- **等間隔の軸**: 値をそのまま座標にし、0 も下の端に寄せない。軸の幅は、log と同じく点のいちばん小さい値から（0 から始めない。空間の原点は、等間隔でも値 0 の所ではない）。目盛りの字は、刻みを書き分けられる細かさまで書く（10〜14 を 0.5 ごと → `10.5`、$1.00〜$1.10 に寄せた 0.01 ごと → `$1.01`）。金額の負の座標（散布図の下の余白）は `-$0.5` の形。
- **1 より小さい数の字**: 小数 3 桁でなく、頭の数字から 3 桁まで書く（`0.0015`。凡例の両端の字も同じ書き方になる）。
- **URL の引数** `xscale`・`yscale`・`zscale`（`log`・`linear`）と、**`data-` の欄** `data-x-scale`・`data-y-scale`・`data-z-scale` を足した。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.8.0`。本の「動かす」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.7.0

log の軸から値を読み取りやすくする版（HEXASCOPE-1 の段 1）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.6.0 と同じ。

- **log の軸の細かい目盛り**（散布図も空間も同じ決まり）: 10 倍ごとの線と字に、その間の細い線を足す。見えている幅が 4 桁まではどの 2〜9 倍にも、8 桁までは 2 倍と 5 倍だけ、越えれば 10 倍ごとだけ。字は 10 倍・2 倍・5 倍に書き（1 桁より狭い幅は 1〜9 倍のどれにも）、3・4・6〜9 倍は線だけ。字の出る目盛りが 2 つに満たない狭い幅は、前と同じ刻み。
- **散布図の log の軸の細い線**: 前は 1 桁を 10 等分した所（1.26 倍ごと）に引いていて、2 倍・5 倍の所に無かった。上の 2〜9 倍の線に替えた。
- **空間の等間隔の軸（文脈の長さ）**: 幅を 4 つに割った所（`56.2k`・`143.8k` のような半端な数）でなく、1・2・5 の刻みの切りのよい数（10 本まで）に置く。空間の log の軸の 10 倍でない所の線は、格子の線より薄く描く。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.7.0`。本の「動かす」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.6.0

空間（3D）で、原点の位置と、どの辺が X・Y・Z 軸かを見分けやすくする版（t-7zkv）。`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・設定（環境変数）・口（8080）は 0.5.0 と同じ。

- **原点の印と軸の色の矢**: 原点（3 本の軸が始まる角。どの軸も欄の幅の下の端が写る所で、値 0 の所ではない）に白い丸と「原点」の字。そこから出る 3 本の辺を、軸の色（X = 青・Y = 緑・Z = 黄）の太い線と矢じりで描き、矢の先に `X モデル` の形の軸の名を置く。名は原点の辺に留めるので、回しても別の辺へ跳ばない（前は、目から見て手前の辺の端に「X」「Y」「Z」だけを置いたので、回すと跳んだ）。
- 描く順: 濃い軸の矢は目盛りの線の後・目盛りの字と点の前。点の後に 45% の矢を重ね（点に隠れた矢の向きも見える）、原点の丸・「原点」の字・軸の名を描く（字の下に地を薄く敷く）。
- `data-` の欄に `data-origin`（空間の原点の丸の中心）を足した。
- **動かし方**: image の版を替えて起こし直す（`ghcr.io/uraitakahito/hexascope:v0.6.0`。本の「動かす」）。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.5.0

名を usagescope から hexascope に替える版（t-m4pw）。画面の振る舞い・`/api/rows`・呼ぶ先の castlist の要る版（2.1.0 から）・口（8080）は 0.4.0 と同じ。

- **名を替えた**: repo は `uraitakahito/hexascope`、image は `ghcr.io/uraitakahito/hexascope`（0.4.0 までの `ghcr.io/uraitakahito/usagescope` からは出さない）、本は https://uraitakahito.github.io/hexascope/ 。package は `hexascope`（server）・`hexascope-app`・`hexascope-core`、binary は `hexascope-server`（image の中は `/hexascope-server`）。画面の file は `/hexascope.js`・`/hexascope_bg.wasm`、許しの文は `/licenses/hexascope-web.third-party.txt` など、画面の題は「hexascope」。
- **設定（環境変数）の名を替えた**: `USAGESCOPE_LISTEN` → `HEXASCOPE_LISTEN`、`USAGESCOPE_CASTLIST_URL` → `HEXASCOPE_CASTLIST_URL`。前の名は読まない（`HEXASCOPE_CASTLIST_URL` が無ければ、訳を出して起きない）。
- **動かし方**: container の名を `hexascope` にし、image と環境変数の名を替えて起こし直す（`container run -d --name hexascope -p 127.0.0.1:8804:8080 -m 200M -c 1 -e HEXASCOPE_CASTLIST_URL=http://castlist.box:8080 ghcr.io/uraitakahito/hexascope:v0.5.0`。本の「動かす」）。host の口（`127.0.0.1:8804`）は同じ。data が無いので、写しも移行も要らない。開いている画面は読み込み直す。

## 0.4.0

image と画面に、配る時に添える許しの文を置く版（t-p9jg）。画面の振る舞い・`/api/rows`・呼ぶ先の castlist の要る版・設定（環境変数）は 0.3.0 と同じ。

- **image に `/licenses` を足す**: server の binary と画面の wasm に入る第三者の crate の一覧と許しの文（`usagescope-server.third-party.txt`・`usagescope-web.third-party.txt`。image の build の段で cargo-about が `Cargo.lock` から作る）・Rust の std とその依存（`rust-std-COPYRIGHT.html`）・static に入る musl libc（`musl-COPYRIGHT`）・LICENSE の file も authors も持たない crate の著作権の行（`third-party-holders.txt`）・usagescope 自身の MIT（`usagescope-LICENSE`）。前は、MIT・BSD-3-Clause・OFL-1.1（egui の font）などが求める許しの文を、image にも画面にも添えていなかった。image の layer は 1 枚から 2 枚になる。
- **新しい道 `GET /licenses/<名>`**: browser に届く物（画面の wasm）の許しの文を返す: `usagescope-web.third-party.txt`（`text/plain`）と `rust-std-COPYRIGHT.html`（`text/html`。画面より狭い CSP `default-src 'none'` を付ける）。ほかの名は 404。image の `/licenses` の file を読むので、image の外（手元の `cargo run`）では 404。入口の HTML の右下の隅に、一覧への link を置いた。
- 守りの層は、道が自分で CSP を付けた HTML の答えには、画面の CSP を重ねない（`/licenses/rust-std-COPYRIGHT.html` のため。ほかの答えは前と同じ）。
- **動かし方**: 変わらない（image を `ghcr.io/uraitakahito/usagescope:v0.4.0` にして起こし直す。設定・口・data は 0.3.0 と同じ。data が無いので、写しも移行も要らない）。

## 0.3.0

時の窓と再生・画面の割り・表を足した版。下の時の帯で窓を引いて時の一部だけを明るく出し、再生で窓を流して時の動きを見る。中央は散布図・空間・表の 3 枚に割り、表で点を並べ替えて図と行き来する。字で絞れる。5 万行（4.9 万点）でも、空間を回す・再生とも 60 枚/秒（1 枚の仕事 2〜3 ms。手元の Chrome で測った）。

- **止める合図の受け口を、待ち受ける前に作る**（t-q4kd）。前は起きた行を出した後に作ったので、起きた行を見てすぐ送った SIGTERM で殺されることがあった（Linux で 1200 回中 3 回）。
- **時の帯**（散布図と空間の下）: 期間を棒に分けた金額（USD）と、時の窓と、再生の ▶/■。帯の上で引いて窓を作る・窓の中を引いて動かす・端を引いて端を動かす・2 度押しか Esc で外す。▶ か Space で、期間を 20 秒で渡る速さで窓を進め、終わりで止める。窓の外の点は、どちらの図でも灰で薄く描き、指を乗せても枠を出さず、押しても選ばない（前に選んだ点は残す）。空間の GPU は、点ごとの時刻と、毎枚の窓の値で内外を決めるので、窓を動かしても点を送り直さない。読み直しでは窓を保ち（期間の外へ出た分は縮める）、期間の選び替えでは外す。
  - 入口の URL の `#` の引数に `window`（`<始め>/<終わり>`。RFC 3339）と `play`（`1` で再生）を足した（例 `/#view=space&window=2026-11-27T00:00:00Z/2026-11-28T00:00:00Z&play=1`）。
  - `data-` の欄に `data-window`・`data-playing`・`data-inside`（窓の内の点の数）・`data-probe-outside`（窓の外のいちばん手前の点の中心）を足した。`data-probe` は、窓の内のいちばん手前の点にした（窓が無ければ今までどおり）。
  - Esc は、窓が在れば窓を外し、選びは外さない（窓が無ければ、今までどおり選びを外す）。Space と Esc を画面が取るのは（選びを外す Esc も）、部品に focus が無く、選びが開いていない時だけ。
  - 窓の外の灰の点は、空間でも奥の点を隠さない（GPU でも深さを書かない）。
- **画面の割り**: 中央を、散布図・空間・表の 3 枚に割った（egui_tiles）。初めは、上（3 分の 2）に散布図と空間の tab、下（3 分の 1）に表。tab を引いて左右・上下に並べ、境の線で広さを替えられる。割りは覚えない（開き直すと初めの割り）。
  - 左の盤は「最後に触った図」（枚の中を押すか、tab を押した図）の割り当てを替える（図がどれも見えなければ「図が見えていない」）。空間の印（`data-z`・`data-drawn`・`data-probe` など）は、空間の枚が見えている時に書く（`data-selected` は、下の「表と絞り」のとおり、選んでいればいつも書く）。`data-view` は、この図を書くように意味が替わった。`data-panes`（見えている枚）を足した。
  - 依存に `egui_tiles`（0.18。画面の wasm だけ）。
- **表と絞り**: 表の枚に、点（まとめた行）の一覧を出した（時の窓の内で、絞りに合う点。13 の欄。初めは金額の大きい順、欄の名を押して並べ替え）。行を押すと点を選び、空間で選ぶと表がその行まで巻く。表の上の「絞り」の欄（モデル・役割・課題・席・手伝いの種類の名。大文字と小文字は見ない。「（無し）」には合わない）に合わない点は、図にも表にも出さない（軸と並びは作り直さない）。入口の URL の `filter` が効くようになった。
  - `data-` の欄に `data-listed`・`data-filter` を足した。`data-inside` は、窓の内で絞りに合う点の数に、`data-drawn` は、絞りに合わない点を数えないようにした。
  - 絞りは、名を欄ごとに 1 度だけ小文字にして引く（前は、点ごとに 5 つの名を小文字にしていた）。
  - 選びは画面に 1 つ: 散布図の点を押しても選ぶようにし、散布図でも選んだ点に枠を描く。右の盤は、選んでいる時と空間が見えている時に出し、`data-selected` は選んでいればいつも書く。Esc は、どちらの図でも選びを外す。
  - 依存に `egui_table`（0.11）。

- **呼ぶ先の要る版**: 変わらない（castlist は 2.1.0 から）。
- **動かし方**: 変わらない（image を `ghcr.io/uraitakahito/usagescope:v0.3.0` にして起こし直す。設定・口・data は 0.2.0 と同じ。data が無いので、写しも移行も要らない）。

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
