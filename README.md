# hexascope

多次元のデータを、見る人が選んだ項目（軸・色・大きさ）の散布図と 3D の空間で見て、探る画面。データは持たず、データソースが受け渡しの形（hexascope/1）で渡す物を、開いている間だけ読む。たとえば、castlist（セッションの台帳）の AI の使用量（トークンと額）・出来事・仕事を、セッションや model ごとに比べる。Rust と WebAssemblyで作る。データは castlist（セッションの台帳）から読む。data は持たない。

v0.31.0 を出した（image は `ghcr.io/uraitakahito/hexascope:v0.31.0`）。版ごとに変えたことは [CHANGELOG.md](CHANGELOG.md)。今あるのは: 選んだ項目で見る 2D の散布図と回せる 3D の空間（点は GPU で描く）・時の帯（窓と再生）・点の表と字の絞りの画面（`GET /`）と、それを配るサーバー（入口の守り・`/healthz`・castlist の使用量・出来事・仕事の行を受け渡しの frame（`hexascope/1`）にして返す翻訳と、外のデータソースの frame の中継 `GET /api/frame`・データソースの一覧 `GET /api/sources`・画面に渡す設定 `GET /api/config`・画面と一緒に配る物の許しの文 `GET /licenses/<名>`）。要る castlist の版は 4.1.0 から（答えのセッションの欄 `sessionId`・`sessionName`・`sessions`。ほかに `ListUsage` と、行の額の内訳と、使用量の欄の名 `apiRequestCount`・`peakTotalInputTokens`、仕事の表の `ListWork`）。

- 本: https://uraitakahito.github.io/hexascope/ （release の後か、docs の workflow を手で起こした時に出る。原文は [docs/src/](docs/src/)。概要 [docs/src/index.md](docs/src/index.md)・動かす [docs/src/run.md](docs/src/run.md)・版を上げる [docs/src/run.md#版を上げる](docs/src/run.md#版を上げる)・画面 [docs/src/ui.md](docs/src/ui.md)・release を出す [docs/src/release.md](docs/src/release.md)・開発 [docs/src/development.md](docs/src/development.md)）
- license: MIT（[LICENSE](LICENSE)）
