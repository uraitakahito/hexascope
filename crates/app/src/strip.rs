//! 時の帯（中央の下）。期間を棒に分けた金額（芯の [`bars`](usagescope_core::bars)）と、時の窓（[`Window`]）と、
//! 再生の ▶/■。
//!
//! 形だけ（中身は後の commit）。
use egui::{Rect, Sense};
use usagescope_core::{Bars, Dim, Span, Window};

use crate::app::mute;

/// 帯の高さ（画面の点の単位）。
pub(crate) const HEIGHT: f32 = 72.0;

/// 再生の button の字（止めている時・再生している時）。
pub(crate) const PLAY: &str = "▶ 再生";
pub(crate) const STOP: &str = "■ 止める";

/// 時の帯の状態（窓・再生）。
#[derive(Debug, Default)]
pub(crate) struct Strip {
    pub(crate) window: Option<Window>,
    pub(crate) playing: bool,
    /// 最後に描いた棒の枠（画面の点の単位。試験が、帯の上の所を時刻から決める）。
    pub(crate) rect: Option<Rect>,
    /// 初めの状態の窓と再生（入口の URL の `window`・`play`）。初めの答えが届いた時に効かせる。
    start: Option<(Option<Window>, bool)>,
}

impl Strip {
    /// 初めの状態の窓と再生で始める（効くのは初めの答えが届いた時）。
    pub(crate) fn starting(window: Option<Window>, play: bool) -> Self {
        Self {
            start: Some((window, play)),
            ..Self::default()
        }
    }

    /// 新しい答え（期間 `span`。読めなければ無い）。形だけ。
    pub(crate) fn answered(&mut self, _span: Option<Span>) {
        self.start.take();
    }

    /// 窓を外し、再生を止める。形だけ。
    pub(crate) fn clear(&mut self) {}

    /// 再生する・止める。形だけ。
    pub(crate) fn toggle(&mut self, _span: Span) {}

    /// 再生している間、`elapsed_ms` 経た分だけ窓を進める。形だけ。
    pub(crate) fn tick(&mut self, _span: Span, _elapsed_ms: i64) {}

    /// 鍵（Space・Esc）。形だけ。
    pub(crate) fn keys(&mut self, _ui: &mut egui::Ui, _span: Span) {}

    /// 帯を描く。形だけ（▶/■ と棒の字と、棒の枠を取るだけ）。
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, span: Span, bars: &Bars) {
        ui.horizontal(|ui| {
            if ui.button(if self.playing { STOP } else { PLAY }).clicked() {
                self.toggle(span);
            }
            ui.label(mute(&format!(
                "棒: {}・1 本 {}",
                Dim::Cost.label(),
                width_text(bars.width_ms)
            )));
        });
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "時の帯"));
        self.rect = Some(rect);
    }
}

/// 棒の幅の字（`1 時間`・`3 時間`・`1 日`）。形だけ。
fn width_text(_ms: i64) -> String {
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 棒の幅の字() {
        let hour = 3_600_000;
        assert_eq!(width_text(hour), "1 時間");
        assert_eq!(width_text(3 * hour), "3 時間");
        assert_eq!(width_text(24 * hour), "1 日");
    }
}
