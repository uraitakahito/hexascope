//! 画面。上の帯（名・期間・読み直す・読めた時刻）・知らせの帯（途中まで・届かない）・左の盤（欄の割り当てと凡例）・
//! 中央（散布図）。
//!
//! HTTP を持たない。読めた答え（[`App::loaded`]）と読めなかった訳（[`App::failed`]）と今の時刻（[`App::poll`]）は、
//! 外（wasm の入口か、試験）から渡す。
use usagescope_core::Answer;

use crate::state::{Failure, Period, Request, Slots, Status};

/// 画面。
#[derive(Debug, Default)]
pub struct App {
    period: Period,
    slots: Slots,
}

impl App {
    /// 初めの画面（期間は 31 日・既定の割り当て・まだ何も読んでいない）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 読めた答えを渡す。
    pub fn loaded(&mut self, answer: Answer) {
        let _ = answer;
    }

    /// 読めなかった訳を渡す。前に読めた行は、出したままにする。
    pub fn failed(&mut self, why: Failure) {
        let _ = why;
    }

    /// 今（UNIX の時刻。ミリ秒）読むべきなら、次に読む問いを返す（返した時から、答えか訳を渡されるまでが「読んでいる間」）。
    /// 読むのは: 初め・「読み直す」か期間の選び替えの後・前に読み始めてから [`crate::REFRESH_MS`] たった時。
    /// 読んでいる間は、読まない。
    pub fn poll(&mut self, now_ms: i64) -> Option<Request> {
        let _ = now_ms;
        None
    }

    /// 読んでいる間か。
    pub fn loading(&self) -> bool {
        false
    }

    /// 選んでいる期間。
    pub fn period(&self) -> Period {
        self.period
    }

    /// 欄の割り当て。
    pub fn slots(&self) -> Slots {
        self.slots
    }

    /// 今の状態（`data-` の欄に書く物）。
    pub fn status(&self) -> Status {
        Status::default()
    }

    /// 画面を描く。
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let _ = ui;
    }
}
