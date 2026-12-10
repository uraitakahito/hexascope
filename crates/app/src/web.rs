//! ブラウザの入口（wasm の時だけ）。JavaScript（`boot.js`）が [`WebHandle`] を作り、canvas を渡して起こす。
//!
//! ここは薄い層: 初めの状態（期間・画面・欄の割り当て・データソース・点の種類）を URL の `#` の引数から決め、開いた時に `/api/sources`
//! を読んでデータソースの一覧を渡し（読めなければ、画面が求めた時（読み直し）に読み直す）、空間の点の GPU の描き手を画面に渡し、
//! 今の時刻を画面に渡し（再生は、その時刻の差で進む）、求められたら `/api/frame`（外のデータソースなら `?source=<名>` を、結びの
//! 既定でない表なら `&table=<名>` を付けて）を読み、frame か訳を画面に渡す（結びの表は、画面が 1 つずつ求める）。
//! agent type の解説は、開いた時と読み直しの時に、`/api/config` の URL（roster の docs の `agents.json`）から直に読んで渡す
//! （hexascope は解説を持たない。読めなければ解説を出さないだけで、図は妨げない）。
//! 画面の今の状態は、`document.body` の `data-` の欄に書く（状態が変わった時だけ）。
//! 言語は、入口の `boot.js` が決めて `<html lang>` に書いた物を、起きた時に読む（決めは `boot.js` の 1 か所だけ）。
//! 画面で言語を替えたら、`<html lang>` を書き替える。
//! 画面で条件（期間・図・欄・データソース・時の窓・絞り・言語など）を替えたら、落ち着いてから URL の `#` を今の条件に
//! 書き替える（[`Rewrite`]。読み直さない・戻るの履歴を増やさない）。読み込み直すと、その `#` を読んで同じ条件で開く。
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hexascope_core::Frame;
use wasm_bindgen::prelude::*;

use crate::gpu::{DEPTH_BITS, Gpu};
use crate::i18n::Lang;
use crate::state::{
    Docs, Failure, Listing, Request, Rewrite, Status, Step, read, read_config, read_docs,
    read_sources,
};
use crate::{App, theme};

/// 画面を描いている間、次の読み直しの時を見るために、描き直す間。
const TICK: Duration = Duration::from_secs(5);

/// 読んだ結果の置き場（読み終えた側が置き、描く側が取る）。
type Inbox = Arc<Mutex<Option<Result<Frame, Failure>>>>;

/// 解説の読みの結果の置き場。
type DocsInbox = Arc<Mutex<Option<Docs>>>;

/// データソースの一覧の読みの結果の置き場（読めなければ `None` を置く）。
type SourcesInbox = Arc<Mutex<Option<Option<Listing>>>>;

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
                        app: App::starting(&hash())
                            .with_lang(lang())
                            .with_renderer(Box::new(Gpu::new(state))),
                        ..Shell::default()
                    }))
                }),
            )
            .await
    }
}

/// 入口の URL の `#` から後ろの字（`location.hash`）。開いた時に 1 度だけ読む（初めの状態は、これで決める。
/// [`App::starting`]）。読めなければ空（既定）。
fn hash() -> String {
    web_sys::window()
        .and_then(|window| window.location().hash().ok())
        .unwrap_or_default()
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

/// 言語を替えた: `<html lang>` を書き替える（URL の `lang=` は、ほかの条件と一緒に [`rewrite`] が書く）。
fn relang(lang: Lang) {
    if let Some(html) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|d| d.document_element())
        && let Err(error) = html.set_attribute("lang", lang.id())
    {
        log::warn!("<html lang> を書けない: {error:?}");
    }
}

/// URL の `#` から後ろを `hash`（頭に `#`。空なら `#` ごと消す）に書き替える。履歴を増やさない（「戻る」は今のまま）。
fn rewrite(hash: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let location = window.location();
    let url = format!(
        "{}{}{hash}",
        location.pathname().unwrap_or_default(),
        location.search().unwrap_or_default()
    );
    if let Err(error) = window
        .history()
        .and_then(|history| history.replace_state_with_url(&JsValue::NULL, "", Some(&url)))
    {
        log::warn!("URL の # を書けない: {error:?}");
    }
}

/// 画面と、それを外につなぐ物。
#[derive(Default)]
struct Shell {
    app: App,
    inbox: Inbox,
    docs: DocsInbox,
    sources: SourcesInbox,
    /// `data-` の欄に書いてある状態。
    written: Option<Status>,
    /// URL の `#` の書き替えの決め。
    rewrite: Rewrite,
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let result = self.inbox.lock().ok().and_then(|mut inbox| inbox.take());
        match result {
            Some(Ok(frame)) => self.app.loaded(&frame),
            Some(Err(why)) => self.app.failed(why),
            None => {}
        }
        match self.sources.lock().ok().and_then(|mut names| names.take()) {
            Some(Some(listing)) => self.app.listing_loaded(listing),
            Some(None) => self.app.sources_failed(),
            None => {}
        }
        if self.app.sources_request() {
            fetch_sources(self.sources.clone(), ui.ctx().clone());
        }
        if let Some(docs) = self.docs.lock().ok().and_then(|mut docs| docs.take()) {
            self.app.docs_loaded(docs);
        }
        if self.app.docs_request() {
            fetch_docs(self.docs.clone(), ui.ctx().clone());
        }
        // 今の時刻（UNIX の時刻。ミリ秒）。小数は切り捨てる。
        let now_ms = web_sys::js_sys::Date::now() as i64;
        if let Some(request) = self.app.poll(now_ms) {
            fetch(&request, self.inbox.clone(), ui.ctx().clone());
        }
        self.app.ui(ui);
        for url in self.app.take_opens() {
            open(&url);
        }
        // URL の `#`: 何も引いておらず（3D・時の窓・散布図・割りの境）、再生もしていない時に、落ち着いた条件を書く。
        let ctx = ui.ctx().clone();
        let still = !self.app.playing()
            && ctx.dragged_id().is_none()
            && !ctx.input(|i| i.pointer.any_down());
        match self
            .rewrite
            .step(self.app.url(), self.app.url_base(), still, now_ms)
        {
            Step::Write(hash) => rewrite(&hash),
            Step::Wait(ms) => ctx.request_repaint_after(Duration::from_millis(ms.max(1) as u64)),
            Step::Idle => {}
        }
        let status = self.app.status();
        // 言語を替えた時だけ（初めの言語は boot.js が書いてある）。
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

/// 用語の項と agent type の解説の URL を新しい tab で開く。opener も referrer も渡さない（`noopener,noreferrer`。開いた頁が `window.opener` で
/// この tab を動かせないように）。egui の link の開き方（`window.open(url, "_blank")`）は opener を渡すので使わない。
/// URL はどのデータソースも書ける字なので、芯が受ける形に絞ってある（用語の項は `frame.rs` の `term`、解説は `agent_docs.rs` の、設定と同じ origin）。
fn open(url: &str) {
    if let Some(window) = web_sys::window() {
        // noopener の時、ブラウザは null を返す（開けたかは分からない）。
        let _ =
            window.open_with_url_and_target_and_features(url, "_blank", crate::app::OPEN_FEATURES);
    }
}

/// `/api/frame` を読み、結果を `inbox` に置いて、描き直しを求める。
fn fetch(request: &Request, inbox: Inbox, ctx: egui::Context) {
    ehttp::fetch(ehttp::Request::get(request.path()), move |response| {
        let result = match response {
            Ok(response) => read(response.status, &response.bytes),
            Err(error) => {
                log::warn!("/api/frame を読めない: {error}");
                Err(Failure::Connect)
            }
        };
        if let Ok(mut inbox) = inbox.lock() {
            *inbox = Some(result);
        }
        ctx.request_repaint();
    });
}

/// `/api/sources` を読み、データソースの一覧（名の並びと前の名の読み替え。読めなければ無い。訳は console の警告に 1 行）を `inbox` に置いて、
/// 描き直しを求める。
fn fetch_sources(inbox: SourcesInbox, ctx: egui::Context) {
    ehttp::fetch(ehttp::Request::get("/api/sources"), move |response| {
        let listing = response
            .map_err(|e| e.to_string())
            .and_then(|r| read_sources(r.status, &r.bytes))
            .inspect_err(|error| {
                log::warn!("データソースの一覧を読めない（読み直しの時に読み直す）: {error}")
            })
            .ok();
        if let Ok(mut inbox) = inbox.lock() {
            *inbox = Some(listing);
        }
        ctx.request_repaint();
    });
}

/// `/api/config` を読み、解説の JSON の URL があれば、それを直に読む（CSP の `connect-src` が、その URL だけを許す）。
/// 結果を `inbox` に置いて、描き直しを求める。
fn fetch_docs(inbox: DocsInbox, ctx: egui::Context) {
    let put = move |docs: Docs, ctx: &egui::Context| {
        if let Ok(mut inbox) = inbox.lock() {
            *inbox = Some(docs);
        }
        ctx.request_repaint();
    };
    ehttp::fetch(ehttp::Request::get("/api/config"), move |response| {
        let config = response
            .map_err(|e| e.to_string())
            .and_then(|r| read_config(r.status, &r.bytes));
        let url = match config.map(|c| c.agent_docs) {
            Ok(Some(url)) => url,
            Ok(None) => return put(Docs::Off, &ctx),
            Err(error) => {
                log::warn!("解説の設定を読めない: {error}");
                return put(Docs::Failed, &ctx);
            }
        };
        let source = url.clone();
        ehttp::fetch(ehttp::Request::get(&url), move |response| {
            let docs = response
                .map_err(|e| e.to_string())
                .and_then(|r| read_docs(&source, r.status, &r.bytes));
            match docs {
                Ok(docs) => put(Docs::Ready(docs), &ctx),
                Err(error) => {
                    log::warn!("agent type の解説を読めない: {error}");
                    put(Docs::Failed, &ctx);
                }
            }
        });
    });
}

/// 今の状態を、`document.body` の `data-` の欄に書く（`data-state`・`data-rows`・`data-points`・`data-view`・`data-x`・
/// `data-y`・`data-z`・`data-x-scale`・`data-y-scale`・`data-z-scale`・`data-align`・`data-align-note`・`data-bands`・`data-scatter-bands`・`data-color`・`data-size`・`data-selected`・`data-renderer`・`data-drawn`・`data-probe`・
/// `data-probe-outside`・`data-origin`・`data-window`・`data-playing`・`data-inside`・`data-listed`・`data-filter`・`data-panes`・`data-sheet`・`data-truncated`・`data-as-of`・`data-lang`・`data-docs`・
/// `data-source`・`data-sources`・`data-sources-at`・`data-kind`・`data-joined`・`data-kinds`・`data-kinds-at`・`data-unmatched`・
/// `data-raw-rows`・`data-join-failure`）。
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
        ("x", status.x.clone()),
        ("y", status.y.clone()),
        ("z", status.z.clone()),
        // `xScale` などは、属性の名では `data-x-scale` など。
        ("xScale", status.x_scale.to_owned()),
        ("yScale", status.y_scale.to_owned()),
        ("zScale", status.z_scale.to_owned()),
        ("align", status.align.clone()),
        ("bands", status.bands.clone()),
        // `scatterBands` は、属性の名では `data-scatter-bands`。
        ("scatterBands", status.scatter_bands.clone()),
        // `alignNote` は、属性の名では `data-align-note`。
        ("alignNote", status.align_note.to_owned()),
        ("color", status.color.clone()),
        ("size", status.size.clone()),
        ("selected", status.selected.clone()),
        ("terms", status.terms.clone()),
        ("links", status.links.clone()),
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
        ("sort", status.sort.clone()),
        ("eye", status.eye.clone()),
        ("listed", status.listed.to_string()),
        ("filter", status.filter.clone()),
        ("truncated", status.truncated.to_owned()),
        // `asOf` は、属性の名では `data-as-of`。
        ("asOf", status.as_of.clone()),
        ("lang", status.lang.to_owned()),
        ("docs", status.docs.to_owned()),
        ("source", status.source.clone()),
        ("sources", status.sources.clone()),
        // `sourcesAt` は、属性の名では `data-sources-at`。
        ("sourcesAt", status.sources_at.clone()),
        ("kind", status.kind.to_owned()),
        ("joined", status.joined.clone()),
        ("kinds", status.kinds.clone()),
        // `kindsAt` は、属性の名では `data-kinds-at`。
        ("kindsAt", status.kinds_at.clone()),
        ("unmatched", status.unmatched.clone()),
        // `rawRows` は、属性の名では `data-raw-rows`。
        ("rawRows", status.raw_rows.clone()),
        // `joinFailure` は、属性の名では `data-join-failure`。
        ("joinFailure", status.join_failure.to_owned()),
    ] {
        if let Err(error) = data.set(name, &value) {
            log::warn!("data-{name} を書けない: {error:?}");
        }
    }
}
