//! ブラウザの入口（wasm の時だけ）。JavaScript（`boot.js`）が [`WebHandle`] を作り、canvas を渡して起こす。
//!
//! ここは薄い層: 初めの状態（期間・画面・欄の割り当て）を URL の `#` の引数から決め、空間の点の GPU の描き手を画面に渡し、
//! 今の時刻を画面に渡し（再生は、その時刻の差で進む）、求められたら `/api/rows` を読み、答えか訳を画面に渡す。
//! 画面の今の状態は、`document.body` の `data-` の欄に書く（状態が変わった時だけ）。
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hexascope_core::Answer;
use wasm_bindgen::prelude::*;

use crate::gpu::{DEPTH_BITS, Gpu};
use crate::state::{Failure, Request, Start, Status, read};
use crate::{App, theme};

/// 画面を描いている間、次の読み直しの時を見るために、描き直す間。
const TICK: Duration = Duration::from_secs(5);

/// 読んだ結果の置き場（読み終えた側が置き、描く側が取る）。
type Inbox = Arc<Mutex<Option<Result<Answer, Failure>>>>;

/// JavaScript から起こす取っ手。
#[wasm_bindgen]
pub struct WebHandle {
    runner: eframe::WebRunner,
}

#[wasm_bindgen]
impl WebHandle {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        // 誤りを、ブラウザの console に出す（2 度目の初めは、何もしない）。
        eframe::WebLogger::init(log::LevelFilter::Info).ok();
        Self {
            runner: eframe::WebRunner::new(),
        }
    }

    /// canvas に画面を出す。
    #[wasm_bindgen]
    pub async fn start(&self, canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
        self.runner
            .start(
                canvas,
                eframe::WebOptions {
                    depth_buffer: DEPTH_BITS,
                    ..eframe::WebOptions::default()
                },
                Box::new(|cc| {
                    theme::apply(&cc.egui_ctx);
                    // eframe の wgpu は、描き手を取れなければ画面そのものを起こさない。だから wasm では、いつも在る
                    // （無ければ起こさない。点を Painter で描く道は、描き手の無い native の試験だけ）。
                    let state = cc
                        .wgpu_render_state
                        .as_ref()
                        .ok_or("eframe が wgpu の描き手を渡さなかった")?;
                    Ok(Box::new(Shell {
                        app: App::starting(start()).with_renderer(Box::new(Gpu::new(state))),
                        ..Shell::default()
                    }))
                }),
            )
            .await
    }
}

/// 初めの状態。入口の URL の `#` の引数（`location.hash`）を、開いた時に 1 度だけ読む。読めなければ既定。
fn start() -> Start {
    let hash = web_sys::window()
        .and_then(|window| window.location().hash().ok())
        .unwrap_or_default();
    Start::parse(&hash)
}

/// 画面と、それを外につなぐ物。
#[derive(Default)]
struct Shell {
    app: App,
    inbox: Inbox,
    /// `data-` の欄に書いてある状態。
    written: Option<Status>,
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let result = self.inbox.lock().ok().and_then(|mut inbox| inbox.take());
        match result {
            Some(Ok(answer)) => self.app.loaded(answer),
            Some(Err(why)) => self.app.failed(why),
            None => {}
        }
        // 今の時刻（UNIX の時刻。ミリ秒）。小数は切り捨てる。
        let now_ms = web_sys::js_sys::Date::now() as i64;
        if let Some(request) = self.app.poll(now_ms) {
            fetch(&request, self.inbox.clone(), ui.ctx().clone());
        }
        self.app.ui(ui);
        let status = self.app.status();
        if self.written.as_ref() != Some(&status) {
            write(&status);
            self.written = Some(status);
        }
        // 画面を描いている間だけ、次の読み直しの時を見る（隠れた tab では、ブラウザが描くのを止める）。
        // 再生している間は、すぐ描き直す（窓を進める時刻は、次の枚の poll で渡る）。
        if self.app.playing() {
            ui.ctx().request_repaint();
        } else {
            ui.ctx().request_repaint_after(TICK);
        }
    }
}

/// `/api/rows` を読み、結果を `inbox` に置いて、描き直しを求める。
fn fetch(request: &Request, inbox: Inbox, ctx: egui::Context) {
    ehttp::fetch(ehttp::Request::get(request.path()), move |response| {
        let result = match response {
            Ok(response) => read(response.status, &response.bytes),
            Err(error) => {
                log::warn!("/api/rows を読めない: {error}");
                Err(Failure::Connect)
            }
        };
        if let Ok(mut inbox) = inbox.lock() {
            *inbox = Some(result);
        }
        ctx.request_repaint();
    });
}

/// 今の状態を、`document.body` の `data-` の欄に書く（`data-state`・`data-rows`・`data-points`・`data-view`・`data-x`・
/// `data-y`・`data-z`・`data-x-scale`・`data-y-scale`・`data-z-scale`・`data-align`・`data-align-note`・`data-color`・`data-size`・`data-selected`・`data-renderer`・`data-drawn`・`data-probe`・
/// `data-probe-outside`・`data-origin`・`data-window`・`data-playing`・`data-inside`・`data-listed`・`data-filter`・`data-panes`・`data-sheet`・`data-truncated`・`data-as-of`）。
fn write(status: &Status) {
    let Some(body) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.body())
    else {
        return;
    };
    let data = body.dataset();
    for (name, value) in [
        ("state", status.state.to_owned()),
        ("rows", status.rows.to_string()),
        ("points", status.points.to_string()),
        ("view", status.view.to_owned()),
        ("x", status.x.to_owned()),
        ("y", status.y.to_owned()),
        ("z", status.z.to_owned()),
        // `xScale` などは、属性の名では `data-x-scale` など。
        ("xScale", status.x_scale.to_owned()),
        ("yScale", status.y_scale.to_owned()),
        ("zScale", status.z_scale.to_owned()),
        ("align", status.align.clone()),
        // `alignNote` は、属性の名では `data-align-note`。
        ("alignNote", status.align_note.to_owned()),
        ("color", status.color.to_owned()),
        ("size", status.size.to_owned()),
        ("selected", status.selected.clone()),
        ("renderer", status.renderer.to_owned()),
        ("drawn", status.drawn.to_string()),
        ("probe", status.probe.clone()),
        // `probeOutside` は、属性の名では `data-probe-outside`。
        ("probeOutside", status.probe_outside.clone()),
        ("origin", status.origin.clone()),
        ("window", status.window.clone()),
        ("playing", status.playing.to_string()),
        ("inside", status.inside.to_string()),
        ("panes", status.panes.clone()),
        ("sheet", status.sheet.to_owned()),
        ("listed", status.listed.to_string()),
        ("filter", status.filter.clone()),
        ("truncated", status.truncated.to_owned()),
        // `asOf` は、属性の名では `data-as-of`。
        ("asOf", status.as_of.clone()),
    ] {
        if let Err(error) = data.set(name, &value) {
            log::warn!("data-{name} を書けない: {error:?}");
        }
    }
}
