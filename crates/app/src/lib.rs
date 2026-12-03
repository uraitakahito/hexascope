//! hexascope の画面（egui）。WebAssembly にして、server が配る。
//!
//! 画面の計算（行のまとめ・欄・写し）は芯（`hexascope-core`）に在る。ここは、描く所と、`/api/rows` を読む薄い層。
//! - [`state`]: 画面の状態のうち、描かない物（期間・画面・割り当て・選んだ点の鍵・初めの状態・次に読む問い・読めなかった訳・`data-` の欄に書く今の状態）。
//! - [`app`]: 画面（[`App`]）。HTTP を持たない: 読めた答えと読めなかった訳は、外から渡す（[`App::loaded`]・[`App::failed`]）。
//!   「今の時刻」も、外から渡す（[`App::poll`]）。
//! - `panes`: 中央の割り（散布図・空間・表の tab。egui_tiles）。
//! - `space`: 空間の画面（3D。軸の箱を egui の Painter で描き、目を回す・寄る・点を選ぶ）。点を描くのは、渡された描き手
//!   （[`Renderer`]）。渡されていなければ、点も Painter で描く。
//! - `gpu`（wasm の時だけ）: 空間の点を GPU で描く描き手（eframe の wgpu の callback）。
//! - `strip`: 中央の下の時の帯（期間を分けた棒の金額・時の窓を引いて作る・動かす・端を動かす・再生）。
//! - `table`: 表の枚（点の一覧・並べ替え・行を押して選ぶ・絞りの字の欄。egui_table）。
//! - `issue_pane`: 課題の点（点の種類「課題」）の散布図・表・右の盤。
//! - `weeks`: 時の帯の下の週の数の行（four-keys の週ごとの数）。
//! - [`theme`]: 色と、egui の見た目の決まり。
//! - [`i18n`]: 画面の字（訳の file `locales/*.ftl` を Fluent で、鍵から引く）。
//! - `web`（wasm の時だけ）: ブラウザの入口。URL の `#` の引数から初めの状態を決め、`/api/rows` を読んで画面に渡し、
//!   今の状態を `document.body` の `data-` の欄に書く。
pub mod app;
#[cfg(target_arch = "wasm32")]
mod gpu;
pub mod i18n;
mod issue_pane;
mod panes;
mod space;
pub mod state;
mod strip;
mod table;
pub mod theme;
#[cfg(target_arch = "wasm32")]
mod web;
mod weeks;

pub use app::App;
pub use i18n::Lang;
pub use space::{Dots, EDGE, FILL, Renderer, Scene};
pub use state::{
    Aligned, Aligns, Chosen, Config, Docs, Failure, FourKeysRead, FourKeysState, IssueField,
    IssueSlots, Period, Points, REFRESH_MS, Request, Screen, Slots, SpaceSlots, Spacings, Start,
    Status, hash_with_lang, letters, read, read_config, read_docs, read_four_keys, scale_id,
    task_link,
};

// 試験（tests/）が使う。
#[cfg(all(test, not(target_arch = "wasm32")))]
use egui_kittest as _;
