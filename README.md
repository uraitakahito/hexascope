# hexascope

AI の使用量（トークンと額）を、見る人が選んだ欄（次元）で見る画面。Rust と WebAssemblyで作る。データは castlist（アクターの台帳）から読む。data は持たない。

v0.13.1 を出した（image は `ghcr.io/uraitakahito/hexascope:v0.13.1`。金額の内訳（cache 読み・cache 書き・出力・入力の金額）を欄として選べる版に、狭い窓の空間・上の帯・欄の一覧・右の盤の崩れの直しと、そろえる軸の値段の注を足した版）。今あるのは: 選んだ欄で見る 2D の散布図と回せる 3D の空間（点は GPU で描く）・時の帯（窓と再生）・点の表と字の絞りの画面（`GET /`）と、それを配るサーバー（入口の守り・`/healthz`・castlist の使用量の行を小さな形で返す中継 `GET /api/rows`・画面と一緒に配る物の許しの文 `GET /licenses/<名>`）。要る castlist の版は 2.3.0 から（`ListUsage` と、行の額の内訳）。変えたことは [CHANGELOG.md](CHANGELOG.md)。

- 本: https://uraitakahito.github.io/hexascope/ （release の後か、docs の workflow を手で起こした時に出る。原文は [docs/src/](docs/src/)。概要 [docs/src/index.md](docs/src/index.md)・動かす [docs/src/run.md](docs/src/run.md)・版を上げる [docs/src/run.md#版を上げる](docs/src/run.md#版を上げる)・画面 [docs/src/ui.md](docs/src/ui.md)・release を出す [docs/src/release.md](docs/src/release.md)・開発 [docs/src/development.md](docs/src/development.md)）
- license: MIT（[LICENSE](LICENSE)）
