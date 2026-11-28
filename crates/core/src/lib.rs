//! usagescope の芯: `/api/rows`（castlist の使用量の行の中継）の答えの形と、それを組む純な計算。
//!
//! 画面を持たず、async でもなく、外にも触らない。server（答えを組む側）と、後で足す画面（答えを読む側）の両方が使う。
//! - [`rows`]: 答えの形（[`Answer`]）と、行を列に移していく [`Builder`]、ラベルの引き方（[`role`]・[`key`]）。
//! - [`window`]: 期間を、castlist が 1 度に受ける長さ（31 日）までの窓に分ける（[`windows`]）。
pub mod rows;
pub mod window;

pub use rows::{Actor, Answer, Builder, Columns, Cut, MAIN, Meta, NO_NAME, Row, key, role};
pub use window::{WINDOW_DAYS, windows};
