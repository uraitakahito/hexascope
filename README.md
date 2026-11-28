# usagescope

AI の使用量（トークンと額）を、見る人が選んだ欄（次元）で見る画面。Rust と egui（WebAssembly）で作る。データは castlist（アクターの台帳）から読む。data は持たない。

v0.2.0 を出した（image は `ghcr.io/uraitakahito/usagescope:v0.2.0`。3D の空間の画面を足した版）。今あるのは: 選んだ 4 つの欄（X 軸・Y 軸・色・大きさ）の 2D の散布図と、5 つの欄（X 軸・Y 軸・Z 軸・色・大きさ）の回せる 3D の空間（点は GPU で描く）の画面（`GET /`）と、それを配るサーバー（入口の守り・`/healthz`・castlist の使用量の行を小さな形で返す中継 `GET /api/rows`）。時の窓・表は、まだ無い。要る castlist の版は 2.1.0 から（`ListUsage`）。変えたことは [CHANGELOG.md](CHANGELOG.md)。

- 本: https://uraitakahito.github.io/usagescope/ （release の後に出る。原文は [docs/src/](docs/src/)。概要 [docs/src/index.md](docs/src/index.md)・動かす [docs/src/run.md](docs/src/run.md)・画面 [docs/src/ui.md](docs/src/ui.md)・release を出す [docs/src/release.md](docs/src/release.md)・開発 [docs/src/development.md](docs/src/development.md)）
- license: MIT（[LICENSE](LICENSE)）
