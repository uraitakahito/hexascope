//! usagescope の画面（egui）。WebAssembly にして、server が配る。
//!
//! 画面の計算（行のまとめ・欄・写し）は芯（`usagescope-core`）に在る。ここは、描く所と、`/api/rows` を読む薄い層。
//! 中身は、まだ無い（依存だけを置いた）。
// 依存は、先に置く（使う code は、次から足す）。
#[cfg(all(test, not(target_arch = "wasm32")))]
use egui_kittest as _;
#[cfg(target_arch = "wasm32")]
use {
    eframe as _, ehttp as _, log as _, wasm_bindgen as _, wasm_bindgen_futures as _, web_sys as _,
};
use {egui as _, egui_plot as _, serde_json as _, usagescope_core as _};
