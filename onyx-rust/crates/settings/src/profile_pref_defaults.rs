// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! افتراضيات prefs البروفايل وlocal state المباشرة
//! (TEAM16-PARITY).
//!
//! دراسة مصدر قبل إعادة بناء (SPEC بندا 22/23): في الأصل
//! `browser/brave_profile_prefs.cc` دالتان —
//! `RegisterProfilePrefs` تسجّل افتراضيات Brave المباشرة
//! وتفوّض الباقي لمسجّلات المكونات، و
//! `OverrideDefaultPrefValues` تستبدل افتراضيات upstream
//! (بحث/تنزيل/تصفح آمن/WebRTC…) بقيم Brave. و
//! `browser/brave_local_state_prefs.cc` كذلك للـlocal
//! state. لم يكن عندنا سطح واحد لهذه الافتراضيات: قيم
//! متفرقة في الخدمات وshell بلا جدول يقابل التسجيل، فأي
//! انحراف افتراضي لا يُكتشف إلا صدفة.
//!
//! هنا الجدولان حرفيًا لفرع سطح المكتب (غير Android،
//! TOOLKIT_VIEWS) بترتيب الأصل: التسجيلات المباشرة فقط.
//! ما يفوّضه الأصل لمسجّلات مكونات (Sync/News/Wallet/
//! Shields/AI Chat/Ads/Rewards/...) يبقى عند مالكيه في
//! كريتاتهم وخدماتنا ولا يُكرَّر هنا. تسجيلات الترحيل
//! (`RegisterProfilePrefsForMigration`) خارج الجدول:
//! prefs مهجورة تُمسح لا افتراضيات حية.
//!
//! حدود معلنة:
//! - أسماء upstream (`prefs::k…`) غير الموجودة في لقطة
//!   brave-core تُمثَّل رمزيًا باسم الثابت مع
//!   `upstream_symbolic=true` ولا تُخترع لها سلاسل
//!   (سابقة WAVE3-PREFS)؛ حد الربط بالمضيف يحوّل الرمز.
//! - VPN ملغي نهائيًا بقرار عبد الله (SPEC بند 38):
//!   `kNewTabPageShowBraveVPN` و`brave_vpn::` local state
//!   و`::prefs::kBraveVpnDnsConfig` (مسجل بلا شرط في
//!   الأصل) مستبعدة عمدًا ومُعلنة، لا عيب مخفي.
//! - Leo منخفض بلا خدمة (بند 37-ب): لا prefs AI Chat
//!   هنا لأنها مفوّضة لمسجّل المكوّن أصلًا.
//! - `kWebViewRoundedCorners` افتراضيه في الأصل قيمة
//!   ميزة `kBraveRoundedCornersByDefault` وهي
//!   FEATURE_DISABLED_BY_DEFAULT
//!   (`browser/brave_browser_features.cc`) فالقيمة false
//!   مع وسم `feature_derived`؛ و`kBraveDarkerMode` لا
//!   يُسجَّل إلا والميزة مفعّلة وقت التسجيل فوسمه
//!   `registration_gated`.
//! - `kShowSidePanelButton` افتراضيه
//!   `!IS_BRAVE_ORIGIN_BRANDED` أي true بهويتنا.
//! - `kNewTabPageShowsOptions` ‏`kDashboard` أول enum
//!   في `browser/new_tab/new_tab_shows_options.h` أي 0،
//!   و`kBraveDefaultSearchVersion` ‏
//!   `kBraveCurrentDataVersion` ‏= 35 في اللقطة
//!   (`components/search_engines/brave_prepopulated_engines.h`).
//! - local state: تجاوز metrics
//!   (`kMetricsReportingEnabled` بقيمة دالة
//!   `GetDefaultPrefValueForMetricsReporting` غير
//!   الموجودة في اللقطة) وP3A المفوّض لمسجّله مستبعدان
//!   بتصريح؛ P3A كما Brave حرفيًا عند خدمته (بند 36).

/// قيمة افتراضية مكتوبة النوع كما أنواع تسجيل الأصل.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PrefDefault {
    Bool(bool),
    Int(i64),
    Str(&'static str),
    /// `RegisterDictionaryPref` بلا افتراضي: قاموس فارغ.
    EmptyDict,
}

/// مصدر الافتراضي في الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefOrigin {
    /// `Register*Pref` في `RegisterProfilePrefs` /
    /// `RegisterLocalStatePrefs`.
    Registered,
    /// `SetDefaultPrefValue` فوق تسجيل upstream.
    Override,
}

/// سطر واحد من جدول الافتراضيات.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrefDefaultEntry {
    /// اسم الـpref كما في تعريفه، أو اسم الثابت رمزيًا
    /// إن كان upstream غير موجود في اللقطة.
    pub name: &'static str,
    pub default: PrefDefault,
    pub origin: PrefOrigin,
    /// الاسم رمز ثابت upstream لا سلسلة pref حقيقية.
    pub upstream_symbolic: bool,
    /// الافتراضي مشتق من ميزة لا ثابت حرفي.
    pub feature_derived: bool,
    /// التسجيل نفسه مشروط بميزة وقت التسجيل.
    pub registration_gated: bool,
}

const fn reg(name: &'static str, default: PrefDefault) -> PrefDefaultEntry {
    PrefDefaultEntry {
        name,
        default,
        origin: PrefOrigin::Registered,
        upstream_symbolic: false,
        feature_derived: false,
        registration_gated: false,
    }
}

const fn over(name: &'static str, default: PrefDefault) -> PrefDefaultEntry {
    PrefDefaultEntry {
        origin: PrefOrigin::Override,
        ..reg(name, default)
    }
}

const fn sym(name: &'static str, default: PrefDefault) -> PrefDefaultEntry {
    PrefDefaultEntry {
        upstream_symbolic: true,
        ..over(name, default)
    }
}

use PrefDefault::{Bool, EmptyDict, Int, Str};

/// تجاوزات `OverrideDefaultPrefValues` لفرع سطح المكتب
/// بترتيب الأصل (19)، ثم تسجيلات `RegisterProfilePrefs`
/// المباشرة بترتيبها (43). المجموع 62.
pub const PROFILE_PREF_DEFAULTS: &[PrefDefaultEntry] = &[
    // --- OverrideDefaultPrefValues (غير Android) ---
    sym("ntp_prefs::kNtpCustomLinksVisible", Bool(false)),
    // قيم enum upstream رمزية باسمها: لا أرقام مخترعة.
    sym(
        "bookmarks_webui::prefs::kBookmarksViewType",
        Str("side_panel::mojom::ViewType::kCompact"),
    ),
    sym(
        "prefs::kRestoreOnStartup",
        Str("SessionStartupPref::kPrefValueLast"),
    ),
    sym("prefs::kPromptForDownload", Bool(true)),
    sym("embedder_support::kAlternateErrorPagesEnabled", Bool(false)),
    sym(
        "prefs::kSafeBrowsingExtendedReportingOptInAllowed",
        Bool(false),
    ),
    sym("prefs::kSafeBrowsingScoutReportingEnabled", Bool(false)),
    sym("prefs::kSafeBrowsingDeepScanningEnabled", Bool(false)),
    // ثابت محلي في الأصل بسلسلته الحرفية.
    over("side_search.enabled", Bool(false)),
    sym("prefs::kSearchSuggestEnabled", Bool(false)),
    sym(
        "prefetch::prefs::kNetworkPredictionOptions",
        Str("prefetch::NetworkPredictionOptions::kDisabled"),
    ),
    sym("policy::policy_prefs::kHideWebStoreIcon", Bool(true)),
    sym(
        "password_manager::prefs::kPasswordsPrefWithNewLabelUsed",
        Bool(true),
    ),
    sym(
        "password_manager::prefs::kPasswordLeakDetectionEnabled",
        Bool(false),
    ),
    sym("syncer::prefs::internal::kSyncPayments", Bool(false)),
    sym("prefs::kEnableMediaRouter", Bool(true)),
    sym("omnibox::kAIModeSettings", Int(-1)),
    sym("prefs::kWebRtcEventLogCollectionAllowed", Bool(false)),
    sym("prefs::kWebRtcTextLogCollectionAllowed", Bool(false)),
    // --- RegisterProfilePrefs المباشرة ---
    reg("brave.autofill_private_windows", Bool(true)),
    reg("brave.password_manager.fill_enabled", Bool(true)),
    reg("brave.show_bookmarks_button", Bool(true)),
    // !IS_BRAVE_ORIGIN_BRANDED بهويتنا ONYX RUST.
    reg("brave.show_side_panel_button", Bool(true)),
    reg("brave.show_screenshot_button", Bool(false)),
    reg("brave.location_bar_is_wide", Bool(false)),
    reg("brave.tabs.mute_indicator_not_clickable", Bool(false)),
    reg("brave.ask_widevine_install", Bool(true)),
    reg("brave.ad_default", Bool(true)),
    reg("brave.shields.advanced_view_enabled", Bool(false)),
    reg("brave.shields.stats_badge_visible", Bool(true)),
    reg("brave.google_login_default", Bool(true)),
    reg("brave.history.retention_days", Int(90)),
    reg(
        "brave.tracking_query_parameters_filtering_enabled",
        Bool(true),
    ),
    reg("brave.global_privacy_control_enabled", Bool(true)),
    reg("brave.ad_block.developer_mode", Bool(false)),
    reg("brave.shields.disabled_count", Int(0)),
    reg(
        "brave.shields.adblock_only_mode_prompt_dismissed",
        Bool(false),
    ),
    reg("brave.wayback_machine_enabled", Bool(true)),
    reg("brave.wayback_machine_auto_check_enabled", Bool(false)),
    reg("import_dialog_extensions", Bool(true)),
    reg("import_dialog_payments", Bool(true)),
    reg("brave.new_tab_page.show_clock", Bool(false)),
    reg("brave.new_tab_page.clock_format", Str("")),
    reg("brave.new_tab_page.show_stats", Bool(true)),
    reg("brave.new_tab_page.recap_promo_dismissed_version", Int(0)),
    reg("brave.new_tab_page.show_rewards", Bool(true)),
    reg("brave.new_tab_page.show_together", Bool(true)),
    reg("brave.talk.disabled_by_policy", Bool(false)),
    // kDashboard = 0 (أول قيمة enum في الأصل).
    reg("brave.new_tab_page.shows_options", Int(0)),
    // kBraveCurrentDataVersion = 35 في اللقطة.
    reg("brave.search.default_version", Int(35)),
    reg("brave.web_discovery_enabled", Bool(false)),
    reg("brave.web_discovery.cta_state", EmptyDict),
    reg("brave.enable_window_closing_confirm", Bool(true)),
    reg("brave.enable_closing_last_tab", Bool(true)),
    reg("brave.show_fullscreen_reminder", Bool(true)),
    PrefDefaultEntry {
        feature_derived: true,
        ..reg("brave.web_view_rounded_corners", Bool(false))
    },
    reg("brave.subtle_app_menu_logo", Bool(false)),
    reg("brave.enable_media_router_on_restart", Bool(true)),
    PrefDefaultEntry {
        registration_gated: true,
        ..reg("brave.darker_mode", Bool(false))
    },
    reg("brave.pin_share_menu_button", Bool(true)),
    reg("browser.pin_pwa_install_button", Bool(true)),
    reg("brave.shields.shred_browsing_history", Bool(false)),
];

/// تسجيلات `RegisterLocalStatePrefs` المباشرة لفرع سطح
/// المكتب بترتيب الأصل (8 شاملة تجاوز internal-UI).
/// مستبعد بتصريح: VPN (بند 38)، metrics بقيمة دالة غير
/// موجودة في اللقطة، والمفوَّض لمسجّلات المكونات
/// (P3A/Tor/Wallet/AI Chat/Ads/...).
pub const LOCAL_STATE_PREF_DEFAULTS: &[PrefDefaultEntry] = &[
    reg("brave.stats.reporting_enabled", Bool(true)),
    reg("brave.enable_search_suggestions_by_default", Bool(false)),
    reg(
        "brave.sidebar.target_user_for_sidebar_enabled_test",
        Bool(false),
    ),
    reg("brave.dont_ask_for_crash_reporting", Bool(false)),
    reg("brave.brave_search.new_tab_v1_first_run", Bool(false)),
    reg("brave.brave_search.new_tab_v1_source_suffix", Str("")),
    sym("chrome_urls::kInternalOnlyUisEnabled", Bool(true)),
    reg("brave.allow_element_blocker_in_private_mode", Bool(false)),
];

/// بحث بالاسم الحرفي في جدول البروفايل.
pub fn profile_pref_default(name: &str) -> Option<&'static PrefDefaultEntry> {
    PROFILE_PREF_DEFAULTS.iter().find(|e| e.name == name)
}

/// بحث بالاسم الحرفي في جدول local state.
pub fn local_state_pref_default(name: &str) -> Option<&'static PrefDefaultEntry> {
    LOCAL_STATE_PREF_DEFAULTS.iter().find(|e| e.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn team16_profile_table_counts_and_no_duplicates() {
        assert_eq!(PROFILE_PREF_DEFAULTS.len(), 62);
        let overrides = PROFILE_PREF_DEFAULTS
            .iter()
            .filter(|e| e.origin == PrefOrigin::Override)
            .count();
        assert_eq!(overrides, 19);
        assert_eq!(LOCAL_STATE_PREF_DEFAULTS.len(), 8);
        for table in [PROFILE_PREF_DEFAULTS, LOCAL_STATE_PREF_DEFAULTS] {
            for (i, a) in table.iter().enumerate() {
                assert!(
                    table[..i].iter().all(|b| b.name != a.name),
                    "duplicate pref {}",
                    a.name
                );
            }
        }
    }

    #[test]
    fn team16_spot_defaults_match_brave_source() {
        // بحث: الاقتراحات مطفأة افتراضيًا (تجاوز) وعلم
        // local state مطفأ — كما TEAM14 من المصدر نفسه.
        assert_eq!(
            profile_pref_default("prefs::kSearchSuggestEnabled")
                .unwrap()
                .default,
            Bool(false)
        );
        assert_eq!(
            local_state_pref_default("brave.enable_search_suggestions_by_default")
                .unwrap()
                .default,
            Bool(false)
        );
        // Shields/GPC/تتبع الاستعلام مفعّلة افتراضيًا.
        for name in [
            "brave.ad_default",
            "brave.global_privacy_control_enabled",
            "brave.tracking_query_parameters_filtering_enabled",
            "brave.google_login_default",
        ] {
            assert_eq!(profile_pref_default(name).unwrap().default, Bool(true));
        }
        // Talk وWebDiscovery كما خدماتهما الحالية.
        assert_eq!(
            profile_pref_default("brave.new_tab_page.show_together")
                .unwrap()
                .default,
            Bool(true)
        );
        assert_eq!(
            profile_pref_default("brave.talk.disabled_by_policy")
                .unwrap()
                .default,
            Bool(false)
        );
        assert_eq!(
            profile_pref_default("brave.web_discovery_enabled")
                .unwrap()
                .default,
            Bool(false)
        );
        assert_eq!(
            profile_pref_default("brave.web_discovery.cta_state")
                .unwrap()
                .default,
            EmptyDict
        );
        // أرقام اللقطة حرفيًا.
        assert_eq!(
            profile_pref_default("brave.history.retention_days")
                .unwrap()
                .default,
            Int(90)
        );
        assert_eq!(
            profile_pref_default("brave.search.default_version")
                .unwrap()
                .default,
            Int(35)
        );
        assert_eq!(
            profile_pref_default("brave.new_tab_page.shows_options")
                .unwrap()
                .default,
            Int(0)
        );
        // إحصاءات الاستعمال مفعّلة افتراضيًا كما الأصل
        // (نفس روح P3A بند 36، لا انحراف خصوصية مخترع).
        assert_eq!(
            local_state_pref_default("brave.stats.reporting_enabled")
                .unwrap()
                .default,
            Bool(true)
        );
    }

    #[test]
    fn team16_vpn_absent_and_symbolic_marked() {
        // VPN ملغي (بند 38): لا اسم VPN في أي جدول.
        for table in [PROFILE_PREF_DEFAULTS, LOCAL_STATE_PREF_DEFAULTS] {
            assert!(table.iter().all(|e| !e.name.to_lowercase().contains("vpn")));
        }
        // كل رمزي موسوم وكل حقيقي غير موسوم، والرمزي
        // تجاوز upstream دائمًا في هذا الجدول.
        for e in PROFILE_PREF_DEFAULTS {
            if e.upstream_symbolic {
                assert_eq!(e.origin, PrefOrigin::Override);
                assert!(e.name.contains("::"));
            } else {
                assert!(!e.name.contains("::"), "{}", e.name);
            }
        }
        // المشتق من ميزة والمشروط تسجيله موسومان وحدهما.
        let derived: Vec<_> = PROFILE_PREF_DEFAULTS
            .iter()
            .filter(|e| e.feature_derived)
            .map(|e| e.name)
            .collect();
        assert_eq!(derived, ["brave.web_view_rounded_corners"]);
        let gated: Vec<_> = PROFILE_PREF_DEFAULTS
            .iter()
            .filter(|e| e.registration_gated)
            .map(|e| e.name)
            .collect();
        assert_eq!(gated, ["brave.darker_mode"]);
    }
}
