# hexascope

AI の使用量（トークンと額）を、見る人が選んだ欄（次元）で見る画面。Rust と WebAssemblyで作る。データは castlist（アクターの台帳）から読む。data は持たない。

v0.23.0 を出した（image は `ghcr.io/uraitakahito/hexascope:v0.23.0`。欄「アクター」の ℹ を castlist の用語集の項 アクターに結んだ版（t-a2h6。使用量と出来事の両方の表）。0.22.0 で、castlist のアクターの呼び名を「アクター」にそろえ（castlist・callboard と同じ）、点の種類の名を「アクターごとの使用量と出来事の数」にし（t-65wy）、呼ぶ先の castlist の client を 3.0.0 の定義で作り直した版（t-m4kv。castlist 2.5.0 が要る）。0.21.0 で、データを渡す相手の呼び名を「データソース」にそろえた版（t-tbj5）。0.20.0 で、castlist の使用量の欄の新しい名に合わせ、欄の id を `apiRequestCount`・`peakTotalInputTokens` に替えた版（t-m4kv。前の URL の id も読む）と、欄「agent type」の用語集の link（t-4c67）・licenses の link の置き場の直し（t-xkc3）。0.19.0 で、外のデータソースを足し、データソースを選び、データソースが名を付けた結びを画面で結ぶ版（t-uh32）。0.21.0 までは castlist 2.3.0 が要る（足した 2 欄は 2.4.0 から））。今あるのは: 選んだ欄で見る 2D の散布図と回せる 3D の空間（点は GPU で描く）・時の帯（窓と再生）・点の表と字の絞りの画面（`GET /`）と、それを配るサーバー（入口の守り・`/healthz`・castlist の使用量と出来事の行を受け渡しの frame（`hexascope/1`）にして返す翻訳と、外のデータソースの frame の中継 `GET /api/frame`・データソースの一覧 `GET /api/sources`・画面に渡す設定 `GET /api/config`・画面と一緒に配る物の許しの文 `GET /licenses/<名>`）。要る castlist の版は 2.5.0 から（`ListUsage` と、行の額の内訳と、使用量の欄の新しい名 `apiRequestCount`・`peakTotalInputTokens`）。変えたことは [CHANGELOG.md](CHANGELOG.md)。

- 本: https://uraitakahito.github.io/hexascope/ （release の後か、docs の workflow を手で起こした時に出る。原文は [docs/src/](docs/src/)。概要 [docs/src/index.md](docs/src/index.md)・動かす [docs/src/run.md](docs/src/run.md)・版を上げる [docs/src/run.md#版を上げる](docs/src/run.md#版を上げる)・画面 [docs/src/ui.md](docs/src/ui.md)・release を出す [docs/src/release.md](docs/src/release.md)・開発 [docs/src/development.md](docs/src/development.md)）
- license: MIT（[LICENSE](LICENSE)）
