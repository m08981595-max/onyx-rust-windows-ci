// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من منطق شبكة المواقع وودجتات
//! المكدس في `components/brave_new_tab_ui/` (موجة 10 C):
//! `constants/grid_sites_types.ts` و
//! `constants/stack_widget_types.ts` و
//! `state/gridSitesState.ts` و
//! `storage/grid_sites_storage.ts` و
//! `reducers/grid_sites_reducer.ts` و
//! `reducers/stack_widget_reducer.ts`، وأنواع
//! `Site`/`GridSitesState`/`StackWidget` من
//! `components/definitions/newTab.d.ts`. لا اختبارات
//! أصل لهذه الملفات؛ الحالات هنا من كودها وفروعها
//! ومسماة كذلك.
//!
//! حدود الربط والفروق البنيوية المعلنة:
//! - Redux و`window.localStorage/sessionStorage`
//!   و`api/topSites` (رسائل Chromium) و`array-move`
//!   حدود مضيف؛ هنا قرار نقي: الحالة الجديدة وآثار
//!   typed ([`GridSitesEffect`]) ينفذها المضيف
//!   بترتيبها، فلا حذف/إعادة ترتيب/حفظ فعلي هنا.
//! - مقارنة `JSON.stringify(state)` للحفظ تصبح مساواة
//!   بنيوية للحالة (نفس الحكم للحقول المترجمة).
//! - تحليل JSON المخزن حد مضيف: [`load_grid_sites`]
//!   يقرر تنظيف المفاتيح القديمة واعتماد الحالة
//!   المحللة فوق الافتراضية كما `load()`، وغيابها أو
//!   فشل تحليلها عند المضيف يعني الافتراضية كما
//!   `catch` الأصل.
//! - معرّفا الودجت `braveTalk`/`braveVPN` قيم حالة
//!   أصل حرفية (مفاتيح ترتيب محفوظة) لا وجهات ولا
//!   مفاتيح خدمة؛ لا خدمة Talk/VPN تُستدعى هنا.
//! - `removeStackWidget` في الأصل يعدّل مصفوفة الحالة
//!   المدخلة في مكانها قبل النسخ؛ هنا الحالة مملوكة
//!   فالناتج نفسه بلا أثر جانبي على مدخل المستدعي.

/// يقابل `types` في `grid_sites_types.ts` بقيمها.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GridSitesActionType {
    TilesUpdated,
    TileRemoved,
    TilesReordered,
    RestoreDefaultTiles,
    ShowTilesRemovedNotice,
    UndoRemoveTile,
}

impl GridSitesActionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            GridSitesActionType::TilesUpdated => "@@topSites/TILES_UPDATED",
            GridSitesActionType::TileRemoved => "@@topSites/TILE_REMOVED",
            GridSitesActionType::TilesReordered => "@@topSites/TILES_REORDERED",
            GridSitesActionType::RestoreDefaultTiles => "@@topSites/RESTORE_DEFAULT_TILES",
            GridSitesActionType::ShowTilesRemovedNotice => "@@topSites/SHOW_TILES_REMOVED_NOTICE",
            GridSitesActionType::UndoRemoveTile => "@@topSites/UNDO_REMOVE_TILE",
        }
    }
}

/// يقابل `types` في `stack_widget_types.ts` بقيمها.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StackWidgetActionType {
    SetForegroundStackWidget,
    SaveWidgetStackOrder,
}

impl StackWidgetActionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            StackWidgetActionType::SetForegroundStackWidget => {
                "@@stack_widget/SET_FOREGROUND_STACK_WIDGET"
            }
            StackWidgetActionType::SaveWidgetStackOrder => "@@stack_widget/SAVE_WIDGET_STACK_ORDER",
        }
    }
}

/// يقابل `NewTab.Site` بحقولها (`undefined` تصبح
/// `None`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub id: String,
    pub url: String,
    pub title: String,
    pub favicon: String,
    pub letter: String,
    pub pinned_index: Option<i64>,
    pub default_sr_top_site: Option<bool>,
}

/// يقابل `NewTab.GridSitesState`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridSitesState {
    pub removed_sites: Vec<Site>,
    pub grid_sites: Vec<Site>,
    pub should_show_site_removed_notification: bool,
}

/// يقابل `initialGridSitesState`.
pub fn initial_grid_sites_state() -> GridSitesState {
    GridSitesState {
        grid_sites: Vec::new(),
        removed_sites: Vec::new(),
        should_show_site_removed_notification: false,
    }
}

/// مفاتيح تخزين `grid_sites_storage.ts` حرفيًا.
pub const GRID_SITES_OLD_KEY_NAME: &str = "grid-sites-data-v1";
pub const GRID_SITES_NEW_KEY_NAME: &str = "grid-sites-data-v2";
pub const DEFAULT_SUPER_REFERRAL_TOP_SITES_KEY_NAME: &str = "default-super-referral-top-sites";
/// تأخير `debouncedSave` في الأصل (50ms).
pub const GRID_SITES_SAVE_DEBOUNCE_MS: u64 = 50;

/// أثر تخزين يقرره [`load_grid_sites`] وينفذه المضيف.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridSitesStorageEffect {
    RemoveLocalStorageKey(&'static str),
}

/// يقابل `load()`: تنظيف المفتاحين القديمين من
/// localStorage إن حضرا، ثم الحالة المخزنة المحللة
/// عند المضيف فوق الافتراضية (حقولها تحل محلها)،
/// وغيابها/فشل تحليلها (`None`) يبقي الافتراضية.
pub fn load_grid_sites(
    old_key_present: bool,
    super_referral_key_present: bool,
    stored_state: Option<GridSitesState>,
) -> (GridSitesState, Vec<GridSitesStorageEffect>) {
    let mut effects = Vec::new();
    if old_key_present {
        effects.push(GridSitesStorageEffect::RemoveLocalStorageKey(
            GRID_SITES_OLD_KEY_NAME,
        ));
    }
    if super_referral_key_present {
        effects.push(GridSitesStorageEffect::RemoveLocalStorageKey(
            DEFAULT_SUPER_REFERRAL_TOP_SITES_KEY_NAME,
        ));
    }
    let state = stored_state.unwrap_or_else(initial_grid_sites_state);
    (state, effects)
}

/// يقابل `tilesUpdated`.
pub fn tiles_updated(state: GridSitesState, sites_data: Vec<Site>) -> GridSitesState {
    GridSitesState {
        grid_sites: sites_data,
        ..state
    }
}

/// يقابل `showTilesRemovedNotice`.
pub fn show_tiles_removed_notice(state: GridSitesState, should_show: bool) -> GridSitesState {
    GridSitesState {
        should_show_site_removed_notification: should_show,
        ..state
    }
}

/// حمولة فعل شبكة المواقع كما يقرأها الـreducer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridSitesAction {
    TilesUpdated {
        grid_sites: Vec<Site>,
    },
    TileRemoved {
        url: String,
    },
    TilesReordered {
        grid_sites: Vec<Site>,
        old_pos: usize,
        new_pos: usize,
    },
    RestoreDefaultTiles,
    ShowTilesRemovedNotice {
        should_show: bool,
    },
    UndoRemoveTile,
}

impl GridSitesAction {
    pub fn action_type(&self) -> GridSitesActionType {
        match self {
            GridSitesAction::TilesUpdated { .. } => GridSitesActionType::TilesUpdated,
            GridSitesAction::TileRemoved { .. } => GridSitesActionType::TileRemoved,
            GridSitesAction::TilesReordered { .. } => GridSitesActionType::TilesReordered,
            GridSitesAction::RestoreDefaultTiles => GridSitesActionType::RestoreDefaultTiles,
            GridSitesAction::ShowTilesRemovedNotice { .. } => {
                GridSitesActionType::ShowTilesRemovedNotice
            }
            GridSitesAction::UndoRemoveTile => GridSitesActionType::UndoRemoveTile,
        }
    }
}

/// آثار `api/topSites` والحفظ التي يطلقها الـreducer
/// في الأصل، بترتيب إطلاقها، لينفذها المضيف.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridSitesEffect {
    /// `deleteMostVisitedTile(url)`.
    DeleteMostVisitedTile { url: String },
    /// `reorderMostVisitedTile(url, newPos - offset)`.
    ReorderMostVisitedTile { url: String, new_pos: i64 },
    /// `restoreMostVisitedDefaults()`.
    RestoreMostVisitedDefaults,
    /// `undoMostVisitedTileAction()`.
    UndoMostVisitedTileAction,
    /// `storage.debouncedSave(state)` عند تغير الحالة.
    DebouncedSave { state: GridSitesState },
}

/// يقابل `arrayMove` من مكتبة `array-move`: نقل عنصر
/// من موضع لآخر مع إزاحة ما بينهما.
fn array_move<T>(mut items: Vec<T>, old_pos: usize, new_pos: usize) -> Vec<T> {
    if old_pos >= items.len() || new_pos >= items.len() || old_pos == new_pos {
        return items;
    }
    let item = items.remove(old_pos);
    items.insert(new_pos, item);
    items
}

/// يقابل `gridSitesReducer`: حالة `None` تبدأ من
/// `initialState` المحملة عند حد الربط (وسيط
/// `initial_state`)، وكل فعل بحكمه وآثاره، والحفظ
/// المؤجل أخيرًا إن تغيرت الحالة عن بدايتها.
/// إعادة ترتيب بموضع خارج القائمة في الأصل ترمي
/// (`gridSites[oldPos].url`)؛ هنا فعل بلا أثر ولا
/// تغيير — فرق معلن لصالح عدم الانهيار.
pub fn grid_sites_reducer(
    state: Option<GridSitesState>,
    initial_state: GridSitesState,
    action: GridSitesAction,
) -> (GridSitesState, Vec<GridSitesEffect>) {
    let state = state.unwrap_or(initial_state);
    let starting_state = state.clone();
    let mut effects = Vec::new();
    let state = match action {
        GridSitesAction::TilesUpdated { grid_sites } => tiles_updated(state, grid_sites),
        GridSitesAction::TileRemoved { url } => {
            effects.push(GridSitesEffect::DeleteMostVisitedTile { url });
            show_tiles_removed_notice(state, true)
        }
        GridSitesAction::TilesReordered {
            grid_sites,
            old_pos,
            new_pos,
        } => {
            if old_pos >= grid_sites.len() || new_pos >= grid_sites.len() {
                state
            } else {
                // "Super referral" entries (if present) are always at the
                // beginning; skip these indices for Chromium's position.
                let mut offset: i64 = 0;
                for site in &grid_sites {
                    if site.default_sr_top_site != Some(true) {
                        break;
                    }
                    offset += 1;
                }
                effects.push(GridSitesEffect::ReorderMostVisitedTile {
                    url: grid_sites[old_pos].url.clone(),
                    new_pos: new_pos as i64 - offset,
                });
                // Change the order that user sees before Chromium
                // overwrites it, avoiding a flicker.
                let reordered = array_move(grid_sites, old_pos, new_pos);
                tiles_updated(state, reordered)
            }
        }
        GridSitesAction::RestoreDefaultTiles => {
            effects.push(GridSitesEffect::RestoreMostVisitedDefaults);
            show_tiles_removed_notice(state, false)
        }
        GridSitesAction::ShowTilesRemovedNotice { should_show } => {
            show_tiles_removed_notice(state, should_show)
        }
        GridSitesAction::UndoRemoveTile => {
            effects.push(GridSitesEffect::UndoMostVisitedTileAction);
            show_tiles_removed_notice(state, false)
        }
    };
    if state != starting_state {
        effects.push(GridSitesEffect::DebouncedSave {
            state: state.clone(),
        });
    }
    (state, effects)
}

/// يقابل `NewTab.StackWidget` بقيمه الحرفية.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StackWidget {
    Rewards,
    BraveTalk,
    BraveVpn,
    BitcoinDotCom,
    Empty,
}

impl StackWidget {
    pub fn as_str(&self) -> &'static str {
        match self {
            StackWidget::Rewards => "rewards",
            StackWidget::BraveTalk => "braveTalk",
            StackWidget::BraveVpn => "braveVPN",
            StackWidget::BitcoinDotCom => "bitcoinDotCom",
            StackWidget::Empty => "",
        }
    }

    pub fn from_widget_id(value: &str) -> Option<Self> {
        match value {
            "rewards" => Some(StackWidget::Rewards),
            "braveTalk" => Some(StackWidget::BraveTalk),
            "braveVPN" => Some(StackWidget::BraveVpn),
            "bitcoinDotCom" => Some(StackWidget::BitcoinDotCom),
            "" => Some(StackWidget::Empty),
            _ => None,
        }
    }
}

/// حقول `NewTab.State` التي يقرأها/يكتبها
/// `stack_widget_reducer` فقط: مفاتيح الإظهار
/// الأربعة وقائمتا المكدس.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StackWidgetState {
    pub show_rewards: bool,
    pub show_brave_talk: bool,
    pub show_brave_vpn: bool,
    pub show_bitcoin_dot_com: bool,
    pub removed_stack_widgets: Vec<StackWidget>,
    pub widget_stack_order: Vec<StackWidget>,
}

impl StackWidgetState {
    /// قيمة مفتاح الإظهار المقابل للودجت في سجل
    /// `widgets`؛ الفارغ مفتاحه `undefined` في الأصل
    /// فقيمته غائبة دائمًا.
    fn show_value(&self, widget: StackWidget) -> Option<bool> {
        match widget {
            StackWidget::Rewards => Some(self.show_rewards),
            StackWidget::BraveTalk => Some(self.show_brave_talk),
            StackWidget::BraveVpn => Some(self.show_brave_vpn),
            StackWidget::BitcoinDotCom => Some(self.show_bitcoin_dot_com),
            StackWidget::Empty => None,
        }
    }
}

/// سجل `widgets` بترتيب إدخاله في الأصل (ترتيب
/// تكرار `handleWidgetPrefsChange`).
pub const STACK_WIDGETS_IN_ORDER: [StackWidget; 5] = [
    StackWidget::Rewards,
    StackWidget::BraveTalk,
    StackWidget::BraveVpn,
    StackWidget::BitcoinDotCom,
    StackWidget::Empty,
];

/// يقابل `removeStackWidget`: ترتيب فارغ يعني لا
/// تغيير أصلًا، وغيره يضيف للمحذوفة إن غابت.
pub fn remove_stack_widget(widget: StackWidget, mut state: StackWidgetState) -> StackWidgetState {
    if state.widget_stack_order.is_empty() {
        return state;
    }
    if !state.removed_stack_widgets.contains(&widget) {
        state.removed_stack_widgets.push(widget);
    }
    state
}

/// يقابل `setForegroundStackWidget`: حذف كل حضور
/// سابق ثم دفع في النهاية (حتى لو غائبًا/محذوفًا).
pub fn set_foreground_stack_widget(
    widget: StackWidget,
    mut state: StackWidgetState,
) -> StackWidgetState {
    state
        .widget_stack_order
        .retain(|stack_widget| *stack_widget != widget);
    state.widget_stack_order.push(widget);
    state
}

/// يقابل `handleWidgetPrefsChange`: لكل ودجت بترتيب
/// السجل، إظهار جديد يقدّمه وإخفاء جديد يزيله؛
/// الفارغ قيمتاه غائبتان فلا حكم له أبدًا.
pub fn handle_widget_prefs_change(
    mut state: StackWidgetState,
    old_state: &StackWidgetState,
) -> StackWidgetState {
    for widget in STACK_WIDGETS_IN_ORDER {
        let new_show_value = state.show_value(widget);
        let old_show_value = old_state.show_value(widget);
        if old_show_value != Some(true) && new_show_value == Some(true) {
            state = set_foreground_stack_widget(widget, state);
        } else if old_show_value == Some(true) && new_show_value != Some(true) {
            state = remove_stack_widget(widget, state);
        }
    }
    state
}

/// فعل مكدس الودجت كما يقرأه الـreducer؛ غير
/// `SetForegroundStackWidget` يمر بلا تغيير (`default`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackWidgetAction {
    SetForegroundStackWidget { widget: StackWidget },
    Other,
}

/// يقابل `stackWidgetReducer`.
pub fn stack_widget_reducer(
    state: StackWidgetState,
    action: StackWidgetAction,
) -> StackWidgetState {
    match action {
        StackWidgetAction::SetForegroundStackWidget { widget } => {
            set_foreground_stack_widget(widget, state)
        }
        StackWidgetAction::Other => state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(url: &str, default_sr_top_site: Option<bool>) -> Site {
        Site {
            id: url.to_string(),
            url: url.to_string(),
            title: url.to_string(),
            favicon: String::new(),
            letter: String::new(),
            pinned_index: None,
            default_sr_top_site,
        }
    }

    #[test]
    fn action_type_strings_match_original() {
        assert_eq!(
            GridSitesActionType::TilesUpdated.as_str(),
            "@@topSites/TILES_UPDATED"
        );
        assert_eq!(
            GridSitesActionType::UndoRemoveTile.as_str(),
            "@@topSites/UNDO_REMOVE_TILE"
        );
        assert_eq!(
            StackWidgetActionType::SetForegroundStackWidget.as_str(),
            "@@stack_widget/SET_FOREGROUND_STACK_WIDGET"
        );
        assert_eq!(
            StackWidgetActionType::SaveWidgetStackOrder.as_str(),
            "@@stack_widget/SAVE_WIDGET_STACK_ORDER"
        );
        assert_eq!(StackWidget::BraveTalk.as_str(), "braveTalk");
        assert_eq!(
            StackWidget::from_widget_id("bitcoinDotCom"),
            Some(StackWidget::BitcoinDotCom)
        );
        assert_eq!(StackWidget::from_widget_id("unknown"), None);
    }

    #[test]
    fn load_cleans_legacy_keys_and_falls_back() {
        let (state, effects) = load_grid_sites(true, true, None);
        assert_eq!(state, initial_grid_sites_state());
        assert_eq!(
            effects,
            vec![
                GridSitesStorageEffect::RemoveLocalStorageKey(GRID_SITES_OLD_KEY_NAME),
                GridSitesStorageEffect::RemoveLocalStorageKey(
                    DEFAULT_SUPER_REFERRAL_TOP_SITES_KEY_NAME
                ),
            ]
        );
        let stored = GridSitesState {
            removed_sites: vec![site("https://removed.example/", None)],
            grid_sites: vec![site("https://example.com/", None)],
            should_show_site_removed_notification: true,
        };
        let (state, effects) = load_grid_sites(false, false, Some(stored.clone()));
        assert_eq!(state, stored);
        assert!(effects.is_empty());
    }

    #[test]
    fn grid_sites_reducer_tiles_updated_and_notice() {
        let sites = vec![site("https://a.example/", None)];
        let (state, effects) = grid_sites_reducer(
            None,
            initial_grid_sites_state(),
            GridSitesAction::TilesUpdated {
                grid_sites: sites.clone(),
            },
        );
        assert_eq!(state.grid_sites, sites);
        assert_eq!(
            effects,
            vec![GridSitesEffect::DebouncedSave {
                state: state.clone()
            }]
        );
        // تحديث بنفس الحالة: لا حفظ كما مقارنة JSON.
        let (same, effects) = grid_sites_reducer(
            Some(state.clone()),
            initial_grid_sites_state(),
            GridSitesAction::TilesUpdated { grid_sites: sites },
        );
        assert_eq!(same, state);
        assert!(effects.is_empty());

        let (state, effects) = grid_sites_reducer(
            Some(state),
            initial_grid_sites_state(),
            GridSitesAction::ShowTilesRemovedNotice { should_show: true },
        );
        assert!(state.should_show_site_removed_notification);
        assert_eq!(effects.len(), 1);
    }

    #[test]
    fn grid_sites_reducer_remove_restore_undo_effects() {
        let (state, effects) = grid_sites_reducer(
            Some(initial_grid_sites_state()),
            initial_grid_sites_state(),
            GridSitesAction::TileRemoved {
                url: "https://a.example/".to_string(),
            },
        );
        assert!(state.should_show_site_removed_notification);
        assert_eq!(
            effects[0],
            GridSitesEffect::DeleteMostVisitedTile {
                url: "https://a.example/".to_string()
            }
        );

        let (state, effects) = grid_sites_reducer(
            Some(state),
            initial_grid_sites_state(),
            GridSitesAction::UndoRemoveTile,
        );
        assert!(!state.should_show_site_removed_notification);
        assert_eq!(effects[0], GridSitesEffect::UndoMostVisitedTileAction);

        let (state, effects) = grid_sites_reducer(
            Some(show_tiles_removed_notice(state, true)),
            initial_grid_sites_state(),
            GridSitesAction::RestoreDefaultTiles,
        );
        assert!(!state.should_show_site_removed_notification);
        assert_eq!(effects[0], GridSitesEffect::RestoreMostVisitedDefaults);
    }

    #[test]
    fn grid_sites_reducer_reorder_skips_super_referral_prefix() {
        let sites = vec![
            site("https://sr1.example/", Some(true)),
            site("https://sr2.example/", Some(true)),
            site("https://a.example/", None),
            site("https://b.example/", Some(false)),
            site("https://c.example/", None),
        ];
        let (state, effects) = grid_sites_reducer(
            Some(initial_grid_sites_state()),
            initial_grid_sites_state(),
            GridSitesAction::TilesReordered {
                grid_sites: sites,
                old_pos: 4,
                new_pos: 2,
            },
        );
        // موضع Chromium = 2 - offset(2) = 0.
        assert_eq!(
            effects[0],
            GridSitesEffect::ReorderMostVisitedTile {
                url: "https://c.example/".to_string(),
                new_pos: 0
            }
        );
        let urls: Vec<&str> = state
            .grid_sites
            .iter()
            .map(|site| site.url.as_str())
            .collect();
        assert_eq!(
            urls,
            vec![
                "https://sr1.example/",
                "https://sr2.example/",
                "https://c.example/",
                "https://a.example/",
                "https://b.example/",
            ]
        );
        // موضع خارج القائمة: لا أثر ولا تغيير (فرق معلن).
        let (same, effects) = grid_sites_reducer(
            Some(state.clone()),
            initial_grid_sites_state(),
            GridSitesAction::TilesReordered {
                grid_sites: state.grid_sites.clone(),
                old_pos: 99,
                new_pos: 0,
            },
        );
        assert_eq!(same, state);
        assert!(effects.is_empty());
    }

    #[test]
    fn stack_widget_foreground_and_remove() {
        let state = StackWidgetState {
            widget_stack_order: vec![StackWidget::Rewards, StackWidget::BraveTalk],
            ..StackWidgetState::default()
        };
        let state = stack_widget_reducer(
            state,
            StackWidgetAction::SetForegroundStackWidget {
                widget: StackWidget::Rewards,
            },
        );
        assert_eq!(
            state.widget_stack_order,
            vec![StackWidget::BraveTalk, StackWidget::Rewards]
        );
        // فعل آخر يمر كما هو.
        assert_eq!(
            stack_widget_reducer(state.clone(), StackWidgetAction::Other),
            state
        );
        // إزالة تضيف مرة واحدة، وترتيب فارغ يمنعها.
        let state = remove_stack_widget(StackWidget::BraveTalk, state);
        let state = remove_stack_widget(StackWidget::BraveTalk, state);
        assert_eq!(state.removed_stack_widgets, vec![StackWidget::BraveTalk]);
        let empty = remove_stack_widget(StackWidget::Rewards, StackWidgetState::default());
        assert!(empty.removed_stack_widgets.is_empty());
    }

    #[test]
    fn handle_widget_prefs_change_original_branches() {
        let old = StackWidgetState {
            show_rewards: true,
            widget_stack_order: vec![StackWidget::Rewards],
            ..StackWidgetState::default()
        };
        // إخفاء rewards وإظهار talk معًا بترتيب السجل:
        // rewards أولًا (إزالة) ثم talk (تقديم).
        let new = StackWidgetState {
            show_brave_talk: true,
            widget_stack_order: vec![StackWidget::Rewards],
            ..StackWidgetState::default()
        };
        let state = handle_widget_prefs_change(new, &old);
        assert_eq!(state.removed_stack_widgets, vec![StackWidget::Rewards]);
        assert_eq!(
            state.widget_stack_order,
            vec![StackWidget::Rewards, StackWidget::BraveTalk]
        );
        // بلا تغيير إظهار: لا حكم.
        let unchanged = handle_widget_prefs_change(old.clone(), &old);
        assert_eq!(unchanged, old);
    }
}
