//! usagescope の画面（egui）。WebAssembly にして、server が配る。
//!
//! 画面の計算（行のまとめ・欄・写し）は芯（`usagescope-core`）に在る。ここは、描く所と、`/api/rows` を読む薄い層。
//! - [`state`]: 画面の状態のうち、描かない物（期間・次に読む問い・読めなかった訳・`data-` の欄に書く今の状態）。
//! - [`app`]: 画面（[`App`]）。HTTP を持たない: 読めた答えと読めなかった訳は、外から渡す（[`App::loaded`]・[`App::failed`]）。
//!   「今の時刻」も、外から渡す（[`App::poll`]）。
pub mod app;
pub mod state;

pub use app::App;
pub use state::{Failure, Period, REFRESH_MS, Request, Slots, Status, read};

// 画面の中身で使う依存（使う code は、次から足す）。
use {egui_plot as _, serde_json as _, time as _};
// ブラウザに出す時だけの依存（wasm の入口は、後で足す）。
#[cfg(target_arch = "wasm32")]
use {
    eframe as _, ehttp as _, log as _, wasm_bindgen as _, wasm_bindgen_futures as _, web_sys as _,
};
// 試験（tests/）が使う。
#[cfg(all(test, not(target_arch = "wasm32")))]
use egui_kittest as _;
