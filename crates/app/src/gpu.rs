//! 空間の点を GPU で描く描き手（wasm の時だけ）。eframe の wgpu（WebGPU。無ければ WebGL2）に、egui の paint callback で描く。
use eframe::egui_wgpu;

use crate::space::{Renderer, Scene};

/// 深さの buffer の bit の数（eframe の `WebOptions::depth_buffer` と、点の pipeline の深さの形）。
pub(crate) const DEPTH_BITS: u8 = 24;

/// GPU の描き手。
#[derive(Debug)]
pub(crate) struct Gpu {}

impl Gpu {
    /// eframe の wgpu の描き手（`CreationContext::wgpu_render_state`）に、点の pipeline と buffer を作って置く。
    pub(crate) fn new(_state: &egui_wgpu::RenderState) -> Self {
        Self {}
    }
}

impl Renderer for Gpu {
    fn draw(&mut self, _painter: &egui::Painter, _scene: Scene<'_>) {}
}
