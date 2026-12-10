//! hexascope の芯: 受け渡しの frame（`hexascope/1`）と、castlist の使用量の行を frame にする翻訳（server の `/api/frame`）と、それを組む純な計算と、画面の計算。
//!
//! 画面を持たず、async でもなく、外にも触らない。server（答えを組む側）と、画面（答えを読む側。`crates/app`）の両方が使う。
//! - [`agent_docs`]: agent type の解説（roster の docs の `agents.json`）を確かめて、名で引く表にする（[`AgentDocs`]）。解説の文は持たない。
//! - [`frame`]: 受け渡しの frame（`hexascope/1`。どのデータソースの行も同じ形で受ける）を読んで確かめ、型のある列にする（[`Frame`]）。
//! - [`join`]: 名を付けた結び（手がかりの `joined`）で、いくつかの表の frame を、鍵ごとに束ねてから結ぶ（[`join::join`]）。
//!   結んだ表は 1 つの [`Frame`] で、画面の計算は [`View::from_join`] で作る。
//! - [`points`]: frame の行を、列の印（`bucket`・`key`・`agg`）のとおりに束ねて点にする、一般のまとめ方（[`points::merge`]・[`Merged`]）。
//! - [`bridge`]: 答え（[`Answer`]）を、castlist の使用量の frame にする翻訳（[`usage_frame`]。server の `/api/frame` が使う）と、
//!   出来事の表・仕事の表の翻訳（[`events_frame`]・[`work_frame`]）。
//!   frame は [`Frame`] の `Serialize` で受け渡しの JSON に書く。
//! - [`rows`]: 答えの形（[`Answer`]）と、行を列に移していく [`Builder`]、ラベルの引き方（[`role`]・[`key`]・[`compact_window`]）。
//! - [`window`]: 期間を、castlist が 1 度に受ける長さ（31 日）までの窓に分ける（[`windows`]）。
//! - [`dim`] は、欄（frame の列）の画面の上の扱いの決まり: 種類（[`Kind`]）・単位（[`Unit`]）・軸の刻み方（[`Spacing`]）と、
//!   軸 1 本（[`Axis`]）。
//! - [`align`] は、同じ単位・同じ刻み方の軸を、1 単位が同じ長さになるようにそろえる選び（[`align::eligible`] など）。
//! - [`view`] は、画面の計算。frame の行を束ねた点（[`points::merge`]）を、列の記述のとおりに、図の上の座標・目盛りの字・
//!   色・大きさに写す（[`View`]。列は番号か id で引く）。
//! - [`timeline`] は、時の帯の計算。期間を棒に分けて額を足す（[`bars`]）・時の窓（[`Window`]）の内外と操作・再生の 1 歩（[`step`]）。
//! - [`space`] は、3D の空間の計算。目（[`Eye`]）と、その行列・点を画面に写す（[`project`]）・指に近い点を選ぶ（[`pick`]）・
//!   点の 3D の位置（[`positions`]）・軸の写し（[`Scale`]）と目盛りの字の間引き（[`labels`]）・そろえた軸の箱の辺（[`edges`]）と、
//!   刻みを決めた目盛り（[`ticks_by`]）。
pub mod agent_docs;
pub mod align;
pub mod bridge;
pub mod dim;
pub mod frame;
pub mod join;
pub mod points;
pub mod rows;
pub mod space;
pub mod timeline;
pub mod view;
pub mod window;

pub use agent_docs::{AgentDoc, AgentDocs};
pub use bridge::{
    CASTLIST_TERMS, CastlistLinks, Event, Events, Work, Works, castlist_links, castlist_terms,
    events_frame, parse_castlist_links, usage_frame, work_frame,
};
pub use dim::{Axis, Kind, Spacing, Unit};
pub use frame::{Frame, FrameError};
pub use points::{Merged, MergedColumn};
pub use rows::{
    Answer, Builder, Columns, Costs, Cut, MAIN, Meta, NO_NAME, Row, Session, compact_window, key,
    role,
};
pub use space::{
    Axes, EDGE_MIN, Eye, Label, Matrix, ORIGIN, Rect, Scale, Spot, Tick, edges, even_step, labels,
    origin, pick, pick_by, positions, positions_in, project, scales, scales_in, spread, ticks,
    ticks_by,
};
pub use timeline::{
    BAR_MINUTES, BARS_MAX, Bars, Edge, PLAY_MS, PLAY_PARTS, PLAY_WIDTHS_MS, Point, Span,
    WINDOW_MIN_MS, Window, bar_ms, bars, play_from, play_width, step,
};
pub use view::{
    AxisRef, COST_FLOOR, COUNT_FLOOR, ColumnRef, Key, MARKS_MAX, Mark, Matcher, PALETTE,
    PER_RESPONSE_FLOOR, RADIUS_MAX, RADIUS_MIN, Rgb, View, human, radius, ramp, stepped,
};
pub use window::{WINDOW_DAYS, windows};
