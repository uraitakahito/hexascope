//! 画面の割り（egui_tiles）。中央を 3 枚に割る: 散布図・空間・表。
//!
//! 表を出した時の割り: 上（高さの 3 分の 2）に、散布図と空間の tab の箱。下（3 分の 1）に、表。初めは、表をしまって始める
//! （散布図と空間の tab の箱が、中央をみな使う）。どの枚も tab を持つ
//! （tab を引いて、横に並べる・上下に並べる・別の箱へ移す。境の線を引いて、広さを替える。egui_tiles の操作のまま）。
//! 割りは覚えない（開き直すと初めの割り。読み直しと答えの替わりでは保つ）。URL にも書かない。
//!
//! 表は、しまえる（表の枚を隠す。egui_tiles の隠した印のまま持ち、出ているかは木から読む）。しまうと、残りの枚が空いた所を
//! 分ける。出すと、しまう前の割合に戻る（egui_tiles は隠した枚の割合も持つ）。初めは、しまって始める。
//!
//! 見えている枚: tab の箱の中で開いている枚（どの枚も、いつも tab の箱の中に在る）。しまった表は見えていない。
//!
//! frame の手がかりの `views` が許さない図の枚は、隠す（表をしまうのと同じ egui_tiles の隠した印。tab も出さない）。
use egui_tiles::{Container, Linear, LinearDir, SimplificationOptions, Tile, Tiles, Tree};

use crate::i18n::t;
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
    pub(crate) fn title(self) -> String {
        match self {
            Pane::Scatter => t("pane-scatter"),
            Pane::Space => t("pane-space"),
            Pane::Table => t("pane-table"),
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
    /// 初めの割り。`screen` の tab を開いておき、表はしまっておく。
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
        layout.shut_sheet(screen);
        layout
    }

    /// 表が出ているか（表の枚が隠れていないか）。
    pub(crate) fn sheet_open(&self) -> bool {
        self.sheet().is_some_and(|id| self.tree.is_visible(id))
    }

    /// 表を出し、その tab を開く。
    pub(crate) fn show_sheet(&mut self) {
        if let Some(id) = self.sheet() {
            self.tree.set_visible(id, true);
        }
        self.activate(Pane::Table);
    }

    /// 表をしまう（表の枚を隠す）。表と同じ tab の箱に `screen` の図の枚が在れば、その箱はその図の tab を開く（表を図の
    /// tab の箱へ移してあった時。開かなければ、egui_tiles は箱の初めの見えている tab を開く）。ほかの箱の開いた tab は替えない。
    pub(crate) fn shut_sheet(&mut self, screen: Screen) {
        let Some(id) = self.sheet() else {
            return;
        };
        self.tree.set_visible(id, false);
        let figure = self.tree.tiles.find_pane(&Pane::of(screen));
        if let Some(figure) = figure
            && let Some(parent) = self.tree.tiles.parent_of(id)
            && let Some(Tile::Container(Container::Tabs(tabs))) = self.tree.tiles.get_mut(parent)
            && tabs.children.contains(&figure)
        {
            tabs.set_active(figure);
        }
    }

    /// 図の枚のうち、`screens` に無い物を隠し、在る物を出す（frame の手がかりの `views`）。
    pub(crate) fn allow(&mut self, screens: &[Screen]) {
        for screen in Screen::ALL {
            if let Some(id) = self.tree.tiles.find_pane(&Pane::of(screen)) {
                self.tree.set_visible(id, screens.contains(&screen));
            }
        }
    }

    /// 表の枚の tile。
    fn sheet(&self) -> Option<egui_tiles::TileId> {
        self.tree.tiles.find_pane(&Pane::Table)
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
    fn 初めの割りは_散布図だけで表はしまってある_空間で始めれば空間だけ() {
        assert_eq!(Layout::new(Screen::Scatter).text(), "scatter");
        assert_eq!(Layout::new(Screen::Space).text(), "space");
        let mut layout = Layout::default();
        assert!(!layout.sheet_open());
        layout.activate(Pane::Space);
        assert_eq!(layout.visible(), vec![Pane::Space]);
    }

    #[test]
    fn 表を出すと見え_しまうとまた隠れる() {
        let mut layout = Layout::default();
        layout.show_sheet();
        assert!(layout.sheet_open());
        assert_eq!(layout.text(), "scatter,table");
        layout.shut_sheet(Screen::Scatter);
        assert!(!layout.sheet_open());
        assert_eq!(layout.text(), "scatter");
    }

    #[test]
    fn 許さない図の枚は隠し_許せばまた出す() {
        let mut layout = Layout::default();
        layout.allow(&[Screen::Space]);
        layout.activate(Pane::Space);
        assert_eq!(layout.visible(), vec![Pane::Space]);
        layout.allow(&Screen::ALL);
        layout.activate(Pane::Scatter);
        assert_eq!(layout.visible(), vec![Pane::Scatter]);
    }

    #[test]
    fn 表が自分の箱に在る時は_しまっても図の箱の開いた_tab_を替えない() {
        let mut layout = Layout::default();
        layout.show_sheet();
        // 図の箱は空間を開き、最後に触った図は散布図のまま（tab を引いている間に、指の下の tab が開いた時など）。
        layout.activate(Pane::Space);
        layout.shut_sheet(Screen::Scatter);
        assert_eq!(layout.visible(), vec![Pane::Space]);
    }
}
