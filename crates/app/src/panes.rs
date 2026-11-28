//! 画面の割り（egui_tiles）。中央を 3 枚に割る: 散布図・空間・表。
//!
//! 初めの割り: 上（高さの 3 分の 2）に、散布図と空間の tab の箱。下（3 分の 1）に、表。どの枚も tab を持つ
//! （tab を引いて、横に並べる・上下に並べる・別の箱へ移す。境の線を引いて、広さを替える。egui_tiles の操作のまま）。
//! 割りは覚えない（開き直すと初めの割り。読み直しと答えの替わりでは保つ）。URL にも書かない。
//!
//! 見えている枚: tab の箱の中で開いている枚（どの枚も、いつも tab の箱の中に在る）。
use egui_tiles::{Container, Linear, LinearDir, SimplificationOptions, Tile, Tiles, Tree};

use crate::state::Screen;

/// 割りの 1 枚。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pane {
    Scatter,
    Space,
    Table,
}

impl Pane {
    /// `data-panes` に書く順。
    pub(crate) const ALL: [Pane; 3] = [Pane::Scatter, Pane::Space, Pane::Table];

    /// `data-panes` に書く id。
    pub(crate) fn id(self) -> &'static str {
        match self {
            Pane::Scatter => "scatter",
            Pane::Space => "space",
            Pane::Table => "table",
        }
    }

    /// tab の名（上の帯の切り替えの名とは違う字にする。部品を名で引く試験が、どちらかを選べるように）。
    pub(crate) fn title(self) -> &'static str {
        match self {
            Pane::Scatter => "散布図（2D）",
            Pane::Space => "空間（3D）",
            Pane::Table => "表",
        }
    }

    /// 画面（散布図・空間）の枚。
    pub(crate) fn of(screen: Screen) -> Self {
        match screen {
            Screen::Scatter => Pane::Scatter,
            Screen::Space => Pane::Space,
        }
    }

    /// 枚の画面（表は画面でない）。
    pub(crate) fn screen(self) -> Option<Screen> {
        match self {
            Pane::Scatter => Some(Screen::Scatter),
            Pane::Space => Some(Screen::Space),
            Pane::Table => None,
        }
    }
}

/// 下の表の、高さの割合。
const TABLE_SHARE: f32 = 1.0 / 3.0;

/// 割りの決まり: どの枚も tab の箱の中に置く（tab を引いて動かせるように）。ほかは egui_tiles の既定（空の箱と、子が 1 つの
/// 横・縦の箱は畳む）。
pub(crate) fn simplification() -> SimplificationOptions {
    SimplificationOptions {
        all_panes_must_have_tabs: true,
        ..SimplificationOptions::default()
    }
}

/// 画面の割り。
#[derive(Debug)]
pub(crate) struct Layout {
    pub(crate) tree: Tree<Pane>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new(Screen::Scatter)
    }
}

impl Layout {
    /// 初めの割り。`screen` の tab を開いておく。
    pub(crate) fn new(screen: Screen) -> Self {
        let mut tiles = Tiles::default();
        let scatter = tiles.insert_pane(Pane::Scatter);
        let space = tiles.insert_pane(Pane::Space);
        let table = tiles.insert_pane(Pane::Table);
        let views = tiles.insert_tab_tile(vec![scatter, space]);
        let below = tiles.insert_tab_tile(vec![table]);
        let root = tiles.insert_container(Container::Linear(Linear::new_binary(
            LinearDir::Vertical,
            [views, below],
            1.0 - TABLE_SHARE,
        )));
        let mut layout = Self {
            tree: Tree::new(egui::Id::unique("panes"), root, tiles),
        };
        layout.activate(Pane::of(screen));
        layout
    }

    /// 枚 `pane` の tab を開く（その枚が在る tab の箱で）。
    pub(crate) fn activate(&mut self, pane: Pane) {
        self.tree
            .make_active(|_, tile| matches!(tile, Tile::Pane(p) if *p == pane));
    }

    /// 見えている枚（[`Pane::ALL`] の順）。
    pub(crate) fn visible(&self) -> Vec<Pane> {
        let active = self.tree.active_tiles();
        Pane::ALL
            .into_iter()
            .filter(|pane| {
                self.tree
                    .tiles
                    .find_pane(pane)
                    .is_some_and(|id| active.contains(&id))
            })
            .collect()
    }

    /// `data-panes` の字（見えている枚の id を `,` でつなぐ）。
    pub(crate) fn text(&self) -> String {
        self.visible()
            .into_iter()
            .map(Pane::id)
            .collect::<Vec<_>>()
            .join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 初めの割りは_散布図と表_空間で始めれば空間と表() {
        assert_eq!(Layout::new(Screen::Scatter).text(), "scatter,table");
        assert_eq!(Layout::new(Screen::Space).text(), "space,table");
        let mut layout = Layout::default();
        layout.activate(Pane::Space);
        assert_eq!(layout.visible(), vec![Pane::Space, Pane::Table]);
    }
}
