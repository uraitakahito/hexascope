//! usagescope の画面（egui）。WebAssembly にして、server が配る。
//!
//! 画面の計算（行のまとめ・欄・写し）は芯（`usagescope-core`）に在る。ここは、描く所と、`/api/rows` を読む薄い層。
//! - [`state`]: 画面の状態のうち、描かない物（期間・画面・割り当て・選んだ点の鍵・初めの状態・次に読む問い・読めなかった訳・`data-` の欄に書く今の状態）。
//! - [`app`]: 画面（[`App`]）。HTTP を持たない: 読めた答えと読めなかった訳は、外から渡す（[`App::loaded`]・[`App::failed`]）。
//!   「今の時刻」も、外から渡す（[`App::poll`]）。
//! - `space`: 空間の画面（3D。軸の箱と点を egui の Painter で描き、目を回す・寄る・点を選ぶ）。
//! - [`theme`]: 色と、egui の見た目の決まり。
//! - `web`（wasm の時だけ）: ブラウザの入口。URL の `#` の引数から初めの状態を決め、`/api/rows` を読んで画面に渡し、
//!   今の状態を `document.body` の `data-` の欄に書く。
pub mod app;
mod space;
pub mod state;
pub mod theme;
#[cfg(target_arch = "wasm32")]
mod web;

pub use app::App;
pub use state::{
    Chosen, Failure, Period, REFRESH_MS, Request, Screen, Slots, SpaceSlots, Start, Status, read,
};

// 試験（tests/）が使う。
#[cfg(all(test, not(target_arch = "wasm32")))]
use egui_kittest as _;
