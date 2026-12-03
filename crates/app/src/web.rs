//! ブラウザの入口（wasm の時だけ）。JavaScript（`boot.js`）が [`WebHandle`] を作り、canvas を渡して起こす。
//!
//! ここは薄い層: 初めの状態（期間・画面・欄の割り当て）を URL の `#` の引数から決め、空間の点の GPU の描き手を画面に渡し、
//! 今の時刻を画面に渡し（再生は、その時刻の差で進む）、求められたら `/api/rows` を読み、答えか訳を画面に渡す。
//! 画面の今の状態は、`document.body` の `data-` の欄に書く（状態が変わった時だけ）。
//! 言語は、入口の `boot.js` が決めて `<html lang>` に書いた物を、起きた時に読む（決めは `boot.js` の 1 か所だけ）。
//! 画面で言語を替えたら、`<html lang>` と、URL の `#` の `lang=` を書き替える（読み直さない・戻るの履歴を増やさない）。
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hexascope_core::Answer;
use wasm_bindgen::prelude::*;

use crate::gpu::{DEPTH_BITS, Gpu};
use crate::i18n::Lang;
use crate::state::{Failure, Request, Start, Status, hash_with_lang, read};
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
                    // 訳の字は、起こせない時に boot.js の「画面を起こせません: 」の後ろに出る。ブラウザの誤りの字と同じく
                    // 技術の字として英語で書き、言語では替えない（訳の file に入れない）。
                    let state = cc
                        .wgpu_render_state
                        .as_ref()
                        .ok_or("eframe did not provide a wgpu render state")?;
                    Ok(Box::new(Shell {
                        app: App::starting(start())
                            .with_lang(lang())
                            .with_renderer(Box::new(Gpu::new(state))),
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

/// 初めの言語。`boot.js` が `<html lang>` に書いた物（`ja`・`en`）。読めなければ日本語。
fn lang() -> Lang {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element())
        .and_then(|html| html.get_attribute("lang"))
        .and_then(|id| Lang::parse(&id))
        .unwrap_or_default()
}

/// 言語を替えた: `<html lang>` と、URL の `#` の `lang=` を書き替える。
fn relang(lang: Lang) {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Some(html) = window.document().and_then(|d| d.document_element())
        && let Err(error) = html.set_attribute("lang", lang.id())
    {
        log::warn!("<html lang> を書けない: {error:?}");
    }
    let hash = window.location().hash().unwrap_or_default();
    let url = hash_with_lang(&hash, lang);
    if let Err(error) = window
        .history()
        .and_then(|history| history.replace_state_with_url(&JsValue::NULL, "", Some(&url)))
    {
        log::warn!("URL の #lang を書けない: {error:?}");
    }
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
        // 言語を替えた時だけ（初めの言語は boot.js が書いてある。開いた時に URL へ #lang を足さない）。
        if let Some(written) = &self.written
            && written.lang != status.lang
        {
            relang(self.app.lang());
        }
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
/// `data-probe-outside`・`data-origin`・`data-window`・`data-playing`・`data-inside`・`data-listed`・`data-filter`・`data-panes`・`data-sheet`・`data-truncated`・`data-as-of`・`data-lang`）。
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
        ("lang", status.lang.to_owned()),
    ] {
        if let Err(error) = data.set(name, &value) {
            log::warn!("data-{name} を書けない: {error:?}");
        }
    }
}
