# usagescope

AI の使用量（トークンと額）を、見る人が選んだ欄（次元）で見る画面。Rust と egui（WebAssembly）で作る。データは castlist（アクターの台帳）から読む。data は持たない。

まだ release は無い。今あるのは、サーバーだけ: 入口の守りと、`/healthz` と、castlist の使用量の行を小さな形で返す中継（`GET /api/rows`。後で足す画面が読む API）。画面は、まだ無い。要る castlist の版は 2.1.0 から（`ListUsage`）。変えたことは [CHANGELOG.md](CHANGELOG.md)。

- 本: https://uraitakahito.github.io/usagescope/ （release の後に出る。原文は [docs/src/](docs/src/)。概要 [docs/src/index.md](docs/src/index.md)・開発 [docs/src/development.md](docs/src/development.md)）
- license: MIT（[LICENSE](LICENSE)）
