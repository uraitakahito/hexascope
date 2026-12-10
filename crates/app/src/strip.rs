//! 時の帯（中央の下）。期間を棒に分けた金額（芯の [`bars`](hexascope_core::bars)）と、時の窓（[`Window`]）と、
//! 再生の ▶/■。
//!
//! - 帯の上で、窓の無い所を引くと窓を作り、窓の中を引くと動かし、窓の端の近く（[`EDGE_GRAB`] の内。狭い窓では、窓の幅の
//!   4 分の 1 の内）を引くと、その端を動かす。引き始めると、再生は止める。
//! - 帯を 2 度押すと窓を外す。Esc も、窓が在れば窓を外す（空間の選びを外すのは、窓の無い時の Esc）。外すと、再生も止める。
//! - ▶ か Space で再生し、■ か Space で止める。再生は、[`crate::App::poll`] に渡された時刻の差で進める（画面は自分で時計を
//!   読まない）。始めた後の初めの 1 歩は進めず（読むのにかかった時などを数えない）、1 歩は [`STEP_MAX_MS`] までの時の分だけ
//!   進める（隠れた tab から戻った時に、終わりへ飛ばない）。終わりに着けば止める（窓は終わりに残す）。
//! - 鍵（Space・Esc）を取るのは、どの部品にも focus が無く、選び（combo）などの popup が開いていない時だけ。
//!
//! 窓を動かす・端を動かす・再生の 1 歩の決まりは芯（`hexascope_core::timeline`）の純な計算。ここは描いて、指を渡すだけ。
use egui::{CursorIcon, Key, Modifiers, Rect, Sense, Stroke, pos2};
use hexascope_core::{Bars, Edge, Span, Window, play_from, step};

use crate::app::mute;
use crate::i18n::{t, t_args};
use crate::theme::{ACCENT, BG, LINE, OUTSIDE};

/// 帯の高さ（画面の点の単位）。
pub(crate) const HEIGHT: f32 = 72.0;

/// 窓の端を掴める、端からの距離（画面の点の単位）。狭い窓では、窓の幅の 4 分の 1 に縮める（中を掴んで動かせるように）。
pub(crate) const EDGE_GRAB: f32 = 5.0;

/// 再生の 1 歩で数える時の上限（ミリ秒）。
pub(crate) const STEP_MAX_MS: i64 = 250;

/// 再生の button の字（止めている時）。
pub(crate) fn play() -> String {
    t("strip-play")
}

/// 再生の button の字（再生している時）。
pub(crate) fn stop() -> String {
    t("strip-stop")
}

/// 引いている物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grip {
    /// 窓の無い所から引いて、窓を作る（引き始めの時刻）。
    Draw { at_ms: i64 },
    /// 窓の中を引いて、動かす（引き始めの時刻と、その時の窓）。
    Move { at_ms: i64, from: Window },
    /// 窓の端を引く。
    Edge(Edge),
}

/// 時の帯の状態（窓・再生・引いている物）。
#[derive(Debug, Default)]
pub(crate) struct Strip {
    pub(crate) window: Option<Window>,
    pub(crate) playing: bool,
    grip: Option<Grip>,
    /// 再生を始めたばかり（次の 1 歩は進めない）。
    begun: bool,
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

    /// 新しい答え（期間 `span`。読めなければ無い）。初めの答えなら、初めの状態の窓（期間に収めた物）と再生を効かせる。
    /// 後の答え（読み直し）なら、窓を時刻のまま保ち、期間の外へ出た分は縮める（みな外なら外し、再生も止める）。
    pub(crate) fn answered(&mut self, span: Option<Span>) {
        let start = self.start.take();
        let Some(span) = span else {
            self.clear();
            return;
        };
        match start {
            Some((window, play)) => {
                self.window = window.and_then(|w| w.kept(span));
                if play {
                    self.play(span);
                }
            }
            None => {
                self.window = self.window.and_then(|w| w.kept(span));
                if self.window.is_none() {
                    self.playing = false;
                }
            }
        }
    }

    /// 窓を外し、再生を止める（期間の選び替え・2 度押し・Esc）。まだ効かせていない初めの状態も捨てる。
    pub(crate) fn clear(&mut self) {
        self.window = None;
        self.playing = false;
        self.grip = None;
        self.start = None;
    }

    /// 再生を始める（[`play_from`] の窓から）。次の 1 歩は進めない。
    fn play(&mut self, span: Span) {
        self.window = Some(play_from(self.window, span));
        self.playing = true;
        self.begun = true;
    }

    /// 再生する・止める。
    pub(crate) fn toggle(&mut self, span: Span) {
        if self.playing {
            self.playing = false;
        } else {
            self.play(span);
        }
    }

    /// 再生している間、`elapsed_ms` 経た分（[`STEP_MAX_MS`] まで）だけ窓を進める。始めた後の初めの 1 歩は進めない。
    /// 終わりに着けば止める。
    pub(crate) fn tick(&mut self, span: Span, elapsed_ms: i64) {
        if !self.playing {
            return;
        }
        let elapsed = if std::mem::take(&mut self.begun) {
            0
        } else {
            elapsed_ms.min(STEP_MAX_MS)
        };
        let (window, done) = step(play_from(self.window, span), span, elapsed);
        self.window = Some(window);
        if done {
            self.playing = false;
        }
    }

    /// 鍵: Space で再生する・止める。Esc は、窓が在れば窓を外す（その Esc は、空間の選びには渡さない）。
    /// 呼ぶのは、部品に focus が無く、popup が開いていない時だけ（[`crate::app::keys_free`]。focus の在る部品は Space で
    /// 押され、開いた popup は Esc で閉じる）。
    pub(crate) fn keys(&mut self, ui: &mut egui::Ui, span: Span) {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space)) {
            self.toggle(span);
        }
        if self.window.is_some() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.clear();
        }
    }

    /// 帯を描き、指の操作を窓に渡す。上の行に ▶/■ と棒の字（`primary` は主の量の列の名。無ければ、棒は点の数）、その下に
    /// 棒と窓。
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        span: Span,
        bars: &Bars,
        primary: Option<String>,
    ) {
        ui.horizontal(|ui| {
            if ui
                .button(if self.playing { stop() } else { play() })
                .clicked()
            {
                self.toggle(span);
            }
            let width = width_text(bars.width_ms);
            let text = match primary {
                Some(dim) => t_args(
                    "strip-bars",
                    &[("dim", dim.into()), ("width", width.into())],
                ),
                None => t_args("strip-bars-points", &[("width", width.into())]),
            };
            ui.label(mute(&text));
        });
        let rect = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, t("strip-canvas")));
        self.rect = Some(rect);
        let lane = Lane { rect, span };

        if response.drag_started()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            self.grip = Some(lane.grip(self.window, origin.x));
            self.playing = false;
        }
        if response.dragged()
            && let (Some(grip), Some(at)) = (self.grip, response.interact_pointer_pos())
        {
            let t = lane.time(at.x);
            self.window = match grip {
                Grip::Draw { at_ms } => Some(Window::drawn(span, at_ms, t)),
                Grip::Move { at_ms, from } => Some(from.moved(span, t - at_ms)),
                Grip::Edge(edge) => self.window.map(|w| w.edged(span, edge, t)),
            };
        }
        if response.drag_stopped() {
            self.grip = None;
        }
        if response.double_clicked() {
            self.clear();
        }
        if let Some(at) = response.hover_pos() {
            ui.ctx()
                .set_cursor_icon(match lane.grip(self.window, at.x) {
                    Grip::Draw { .. } => CursorIcon::Crosshair,
                    Grip::Move { .. } => CursorIcon::Grab,
                    Grip::Edge(_) => CursorIcon::ResizeHorizontal,
                });
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, BG);
        let top = bars.cost_micro_usd.iter().copied().max().unwrap_or(0);
        if top > 0 {
            for (k, cost) in bars.cost_micro_usd.iter().enumerate() {
                if *cost <= 0 {
                    continue;
                }
                let (from, to) = bars.range(k, span);
                let height = rect.height() * (*cost as f32 / top as f32);
                // 細い棒も見えるよう、幅は 1 点より細くしない。
                let (left, right) = (lane.x(from), lane.x(to).max(lane.x(from) + 1.0));
                let inside = self.window.is_none_or(|w| w.from_ms < to && from < w.to_ms);
                painter.rect_filled(
                    Rect::from_min_max(
                        pos2(left, rect.bottom() - height),
                        pos2(right, rect.bottom()),
                    ),
                    0.0,
                    if inside {
                        ACCENT.gamma_multiply(0.8)
                    } else {
                        OUTSIDE
                    },
                );
            }
        }
        if let Some(w) = self.window {
            let window = Rect::from_min_max(
                pos2(lane.x(w.from_ms), rect.top()),
                pos2(lane.x(w.to_ms), rect.bottom()),
            );
            painter.rect_filled(window, 0.0, ACCENT.gamma_multiply(0.15));
            let edge = Stroke::new(2.0, ACCENT);
            for x in [window.left(), window.right()] {
                painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], edge);
            }
        }
        painter.rect_stroke(rect, 2.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
    }
}

/// 帯の上の、時刻と横の位置の写し。
#[derive(Clone, Copy, Debug)]
struct Lane {
    rect: Rect,
    span: Span,
}

impl Lane {
    /// 時刻 `t_ms` の横の位置。
    fn x(&self, t_ms: i64) -> f32 {
        let f = (t_ms - self.span.from_ms) as f64 / self.span.len().max(1) as f64;
        self.rect.left() + self.rect.width() * f as f32
    }

    /// 横の位置 `x` の時刻（期間の外にもなる。窓の操作が期間に収める）。
    fn time(&self, x: f32) -> i64 {
        let f = f64::from(x - self.rect.left()) / f64::from(self.rect.width().max(1.0));
        self.span.from_ms + (f * self.span.len() as f64).round() as i64
    }

    /// 横の位置 `x` から引き始めた時に、引く物。窓の端の近くなら近い方の端、窓の中なら窓、ほかは新しい窓。
    fn grip(&self, window: Option<Window>, x: f32) -> Grip {
        if let Some(w) = window {
            let (start, end) = ((x - self.x(w.from_ms)).abs(), (x - self.x(w.to_ms)).abs());
            // 狭い窓では、端を掴む所を窓の幅の 4 分の 1 に縮め、中を掴めるようにする。
            let grab = EDGE_GRAB.min((self.x(w.to_ms) - self.x(w.from_ms)) / 4.0);
            if start.min(end) <= grab {
                return Grip::Edge(if start <= end { Edge::Start } else { Edge::End });
            }
            if self.x(w.from_ms) < x && x < self.x(w.to_ms) {
                return Grip::Move {
                    at_ms: self.time(x),
                    from: w,
                };
            }
        }
        Grip::Draw {
            at_ms: self.time(x),
        }
    }
}

/// 棒の幅の字（`10 分`・`1 時間`・`3 時間`・`1 日`）。
pub(crate) fn width_text(ms: i64) -> String {
    const SECOND: i64 = 1_000;
    const MINUTE: i64 = 60 * SECOND;
    const HOUR: i64 = 60 * MINUTE;
    if ms % (24 * HOUR) == 0 {
        t_args("strip-days", &[("count", (ms / (24 * HOUR)).into())])
    } else if ms % HOUR == 0 {
        t_args("strip-hours", &[("count", (ms / HOUR).into())])
    } else if ms % MINUTE == 0 {
        t_args("strip-minutes", &[("count", (ms / MINUTE).into())])
    } else if ms % SECOND == 0 {
        t_args("strip-seconds", &[("count", (ms / SECOND).into())])
    } else {
        t_args("strip-millis", &[("count", ms.into())])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 棒の幅の字() {
        let hour = 3_600_000;
        assert_eq!(width_text(hour / 6), "10 分");
        assert_eq!(width_text(hour), "1 時間");
        assert_eq!(width_text(3 * hour), "3 時間");
        assert_eq!(width_text(24 * hour), "1 日");
        // データソースの枠は秒まで受ける（PT30S・PT90S）。分に割り切れなければ秒で、秒にも割り切れなければミリ秒で出す。
        assert_eq!(width_text(30_000), "30 秒");
        assert_eq!(width_text(90_000), "90 秒");
        assert_eq!(width_text(1_500), "1500 ミリ秒");
    }
}
