//! 画面の色と、egui の見た目の決まり（暗い地・青の強調）。
use egui::{Color32, Stroke, Vec2, vec2};

/// 地（図の後ろ）。
pub const BG: Color32 = Color32::from_rgb(13, 16, 22);
/// 盤（上の帯・左の盤）。
pub const PANEL: Color32 = Color32::from_rgb(20, 24, 32);
/// 部品と、点に指を乗せた時の枠。
pub const CARD: Color32 = Color32::from_rgb(28, 33, 44);
/// 線。
pub const LINE: Color32 = Color32::from_rgb(48, 56, 72);
/// 控えめな字。
pub const MUTE: Color32 = Color32::from_rgb(138, 148, 166);
/// 字。
pub const FG: Color32 = Color32::from_rgb(226, 232, 242);
/// 強調。
pub const ACCENT: Color32 = Color32::from_rgb(86, 168, 255);
/// 知らせの帯（途中まで・届かない）の地と字。
pub const NOTICE_BG: Color32 = Color32::from_rgb(64, 48, 16);
pub const NOTICE_FG: Color32 = Color32::from_rgb(255, 214, 128);

/// 芯の色（赤・緑・青）を、egui の色にする。
pub fn color(rgb: usagescope_core::Rgb) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// 見た目を決める（起こす時に 1 度）。
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.extreme_bg_color = BG;
        visuals.override_text_color = Some(FG);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        visuals.widgets.inactive.weak_bg_fill = CARD;
        visuals.widgets.inactive.bg_fill = CARD;
        visuals.selection.bg_fill = ACCENT.gamma_multiply(0.45);
        style.spacing.item_spacing = Vec2::splat(8.0);
        style.spacing.button_padding = vec2(8.0, 4.0);
    });
}
