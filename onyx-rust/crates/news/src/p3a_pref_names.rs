// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs قياس P3A الخاصة بـBrave News وتسجيلها —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/common/p3a_pref_names.h`
//!   (الثوابت الـ11 كلها بترتيب الأصل وقيمها حرفيًا)
//! - `components/brave_news/common/p3a_pref_names.cc`
//!   (دوال التسجيل الثلاث ومسح المهجور)
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على الثوابت وترتيب التسجيل.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefRegistrySimple`/`PrefService` (Chromium): التسجيل
//!   هنا جداول بأنواع الأصل وترتيبه يطبّقها حد الربط، ومسح
//!   المهجور اسم الـpref الذي يمسحه الأصل.
//! - `p3a_utils::RegisterFeatureUsagePrefs` (مكوّن آخر لم
//!   يُترجم هنا): موضعه في ترتيب الأصل ممثل بعنصر
//!   [`NewsMetricsRegistration::FeatureUsage`] يحمل أسماء
//!   الـprefs الثلاثة الممررة ووسيطيه الخاليين (`nullptr`،
//!   `nullptr`) كما هما؛ أنواعها وافتراضياتها داخل ذلك
//!   المكوّن ولا تُخترع هنا.
//! - `kBraveNewsWeeklyDisplayAdViewedCount` لا يُسجَّل في
//!   التسجيل العادي أصلًا، بل في تسجيل الترحيل وحده ثم
//!   يُمسح؛ يُحفظ ذلك كما هو.
//! - أسماء محلية فقط: لا قياس يُرسل من هنا ولا وجهة خارجية؛
//!   منطق P3A نفسه (`browser/brave_news_p3a.*`) لم يُترجم
//!   بعد.

/// `kBraveNewsWeeklySessionCount`
pub const BRAVE_NEWS_WEEKLY_SESSION_COUNT: &str = "brave.today.p3a_weekly_session_count";
/// `kBraveNewsWeeklyDisplayAdViewedCount`
pub const BRAVE_NEWS_WEEKLY_DISPLAY_AD_VIEWED_COUNT: &str =
    "brave.today.p3a_weekly_display_ad_viewed_count";
/// `kBraveNewsWeeklyAddedDirectFeedsCount`
pub const BRAVE_NEWS_WEEKLY_ADDED_DIRECT_FEEDS_COUNT: &str =
    "brave.today.p3a_weekly_added_direct_feeds_count";
/// `kBraveNewsTotalCardViews`
pub const BRAVE_NEWS_TOTAL_CARD_VIEWS: &str = "brave.today.p3a_total_card_views";
/// `kBraveNewsTotalCardVisits`
pub const BRAVE_NEWS_TOTAL_CARD_VISITS: &str = "brave.today.p3a_total_card_visits";
/// `kBraveNewsVisitDepthSum`
pub const BRAVE_NEWS_VISIT_DEPTH_SUM: &str = "brave.today.p3a_card_visit_depth_sum";
/// `kBraveNewsTotalSidebarFilterUsages`
pub const BRAVE_NEWS_TOTAL_SIDEBAR_FILTER_USAGES: &str =
    "brave.today.p3a_total_sidebar_filter_usages";
/// `kBraveNewsFirstSessionTime`
pub const BRAVE_NEWS_FIRST_SESSION_TIME: &str = "brave.today.p3a_first_session_time";
/// `kBraveNewsUsedSecondDay`
pub const BRAVE_NEWS_USED_SECOND_DAY: &str = "brave.today.p3a_used_second_day";
/// `kBraveNewsLastSessionTime`
pub const BRAVE_NEWS_LAST_SESSION_TIME: &str = "brave.today.p3a_last_session_time";
/// `kBraveNewsWasEverEnabled`
pub const BRAVE_NEWS_WAS_EVER_ENABLED: &str = "brave.today.p3a_was_ever_enabled";

/// خطوة تسجيل واحدة كما في الأصل وبترتيبه.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewsMetricsRegistration {
    /// `RegisterListPref`
    List { name: &'static str },
    /// `RegisterBooleanPref` بافتراضيه.
    Boolean { name: &'static str, default: bool },
    /// `p3a_utils::RegisterFeatureUsagePrefs` بوسائطه كما هي:
    /// أول جلسة، آخر جلسة، استُخدم في اليوم الثاني، ثم
    /// وسيطان خاليان (انظر رأس الوحدة).
    FeatureUsage {
        first_session_time: &'static str,
        last_session_time: &'static str,
        used_second_day: &'static str,
        fourth: Option<&'static str>,
        fifth: Option<&'static str>,
    },
}

/// مقابل `RegisterProfileNewsMetricsPrefs` بترتيب الأصل
/// نفسه. لاحظ غياب `kBraveNewsWeeklyDisplayAdViewedCount`
/// هنا كما في الأصل.
pub fn register_profile_news_metrics_prefs() -> [NewsMetricsRegistration; 8] {
    use NewsMetricsRegistration::{Boolean, FeatureUsage, List};
    [
        List {
            name: BRAVE_NEWS_WEEKLY_SESSION_COUNT,
        },
        List {
            name: BRAVE_NEWS_WEEKLY_ADDED_DIRECT_FEEDS_COUNT,
        },
        List {
            name: BRAVE_NEWS_TOTAL_CARD_VIEWS,
        },
        List {
            name: BRAVE_NEWS_TOTAL_CARD_VISITS,
        },
        List {
            name: BRAVE_NEWS_VISIT_DEPTH_SUM,
        },
        List {
            name: BRAVE_NEWS_TOTAL_SIDEBAR_FILTER_USAGES,
        },
        FeatureUsage {
            first_session_time: BRAVE_NEWS_FIRST_SESSION_TIME,
            last_session_time: BRAVE_NEWS_LAST_SESSION_TIME,
            used_second_day: BRAVE_NEWS_USED_SECOND_DAY,
            fourth: None,
            fifth: None,
        },
        Boolean {
            name: BRAVE_NEWS_WAS_EVER_ENABLED,
            default: false,
        },
    ]
}

/// مقابل `RegisterProfileNewsMetricsPrefsForMigration`:
/// تسجيل المهجور وحده حتى يمكن مسحه. تعليق الأصل: Added
/// 11/2025.
pub fn register_profile_news_metrics_prefs_for_migration() -> [NewsMetricsRegistration; 1] {
    [NewsMetricsRegistration::List {
        name: BRAVE_NEWS_WEEKLY_DISPLAY_AD_VIEWED_COUNT,
    }]
}

/// مقابل `MigrateObsoleteProfileNewsMetricsPrefs`: اسم
/// الـpref الوحيد الذي يمسحه الأصل (`ClearPref` عند حد
/// الربط).
pub fn obsolete_profile_news_metrics_pref_to_clear() -> &'static str {
    BRAVE_NEWS_WEEKLY_DISPLAY_AD_VIEWED_COUNT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_original_in_order() {
        assert_eq!(
            [
                BRAVE_NEWS_WEEKLY_SESSION_COUNT,
                BRAVE_NEWS_WEEKLY_DISPLAY_AD_VIEWED_COUNT,
                BRAVE_NEWS_WEEKLY_ADDED_DIRECT_FEEDS_COUNT,
                BRAVE_NEWS_TOTAL_CARD_VIEWS,
                BRAVE_NEWS_TOTAL_CARD_VISITS,
                BRAVE_NEWS_VISIT_DEPTH_SUM,
                BRAVE_NEWS_TOTAL_SIDEBAR_FILTER_USAGES,
                BRAVE_NEWS_FIRST_SESSION_TIME,
                BRAVE_NEWS_USED_SECOND_DAY,
                BRAVE_NEWS_LAST_SESSION_TIME,
                BRAVE_NEWS_WAS_EVER_ENABLED,
            ],
            [
                "brave.today.p3a_weekly_session_count",
                "brave.today.p3a_weekly_display_ad_viewed_count",
                "brave.today.p3a_weekly_added_direct_feeds_count",
                "brave.today.p3a_total_card_views",
                "brave.today.p3a_total_card_visits",
                "brave.today.p3a_card_visit_depth_sum",
                "brave.today.p3a_total_sidebar_filter_usages",
                "brave.today.p3a_first_session_time",
                "brave.today.p3a_used_second_day",
                "brave.today.p3a_last_session_time",
                "brave.today.p3a_was_ever_enabled",
            ]
        );
    }

    #[test]
    fn registration_order_and_kinds_match_original() {
        use NewsMetricsRegistration::{Boolean, FeatureUsage, List};
        assert_eq!(
            register_profile_news_metrics_prefs(),
            [
                List {
                    name: BRAVE_NEWS_WEEKLY_SESSION_COUNT
                },
                List {
                    name: BRAVE_NEWS_WEEKLY_ADDED_DIRECT_FEEDS_COUNT
                },
                List {
                    name: BRAVE_NEWS_TOTAL_CARD_VIEWS
                },
                List {
                    name: BRAVE_NEWS_TOTAL_CARD_VISITS
                },
                List {
                    name: BRAVE_NEWS_VISIT_DEPTH_SUM
                },
                List {
                    name: BRAVE_NEWS_TOTAL_SIDEBAR_FILTER_USAGES
                },
                FeatureUsage {
                    first_session_time: BRAVE_NEWS_FIRST_SESSION_TIME,
                    last_session_time: BRAVE_NEWS_LAST_SESSION_TIME,
                    used_second_day: BRAVE_NEWS_USED_SECOND_DAY,
                    fourth: None,
                    fifth: None,
                },
                Boolean {
                    name: BRAVE_NEWS_WAS_EVER_ENABLED,
                    default: false
                },
            ]
        );
    }

    #[test]
    fn display_ad_count_only_in_migration_registration_and_cleared() {
        assert!(!register_profile_news_metrics_prefs().iter().any(|r| {
            matches!(r, NewsMetricsRegistration::List { name }
                if *name == BRAVE_NEWS_WEEKLY_DISPLAY_AD_VIEWED_COUNT)
        }));
        assert_eq!(
            register_profile_news_metrics_prefs_for_migration(),
            [NewsMetricsRegistration::List {
                name: BRAVE_NEWS_WEEKLY_DISPLAY_AD_VIEWED_COUNT
            }]
        );
        assert_eq!(
            obsolete_profile_news_metrics_pref_to_clear(),
            BRAVE_NEWS_WEEKLY_DISPLAY_AD_VIEWED_COUNT
        );
    }
}
