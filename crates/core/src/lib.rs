//! hexascope の芯: 受け渡しの frame（`hexascope/1`）と、画面の計算。
//!
//! 画面を持たず、async でもなく、外にも触らない。server（frame を確かめて渡す側）と、画面（frame を読む側。`crates/app`）の両方が使う。
//! - [`agent_docs`]: agent type の解説（roster の docs の `agents.json`）を確かめて、名で引く表にする（[`AgentDocs`]）。解説の文は持たない。
//! - [`frame`]: 受け渡しの frame（`hexascope/1`。どのデータソースの行も同じ形で受ける）を読んで確かめ、型のある列にする（[`Frame`]）。
//! - [`join`]: 名を付けた結び（手がかりの `joined`）で、いくつかの表の frame を、鍵ごとに束ねてから結ぶ（[`join::join`]）。
//!   結んだ表は 1 つの [`Frame`] で、画面の計算は [`View::from_join`] で作る。
//! - [`points`]: frame の行を、列の印（`bucket`・`key`・`agg`）のとおりに束ねて点にする、一般のまとめ方（[`points::merge`]・[`Merged`]）。
//! - [`dim`] は、欄（frame の列）の画面の上の扱いの決まり: 種類（[`Kind`]）・単位（[`Unit`]）・軸の刻み方（[`Spacing`]）と、
//!   軸 1 本（[`Axis`]）。
//! - [`align`] は、同じ単位・同じ刻み方の軸を、1 単位が同じ長さになるようにそろえる選び（[`align::eligible`] など）。
//! - [`view`] は、画面の計算。frame の行を束ねた点（[`points::merge`]）を、列の記述のとおりに、図の上の座標・目盛りの字・
//!   色・大きさに写す（[`View`]。列は番号か id で引く）。
//! - [`timeline`] は、時の帯の計算。期間を棒に分けて額を足す（[`bars`]）・時の窓（[`Window`]）の内外と操作・再生の 1 歩（[`step`]）。
//! - [`space`] は、3D の空間の計算。目（[`Eye`]）と、その行列・点を画面に写す（[`project`]）・指に近い点を選ぶ（[`pick`]）・
//!   点の 3D の位置（[`positions`]）・軸の写し（[`Scale`]）と目盛りの字の間引き（[`labels`]）・そろえた軸の箱の辺（[`edges`]）と、
//!   刻みを決めた目盛り（[`ticks_by`]）。
//! - `sample` は、試験の見本の frame の作り手（試験と、feature `sample` を有効にした時だけ。本番の build には入らない）。
pub mod agent_docs;
pub mod align;
pub mod dim;
pub mod frame;
pub mod join;
pub mod points;
#[cfg(any(test, feature = "sample"))]
pub mod sample;
pub mod space;
pub mod timeline;
pub mod view;

pub use agent_docs::{AgentDoc, AgentDocs};
pub use dim::{Axis, Kind, Spacing, Unit};
pub use frame::{Cut, Frame, FrameError};
pub use points::{Merged, MergedColumn, NO_NAME};
#[cfg(any(test, feature = "sample"))]
pub use sample::{Answer, Columns, Event, Events, events_frame, usage_frame};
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
