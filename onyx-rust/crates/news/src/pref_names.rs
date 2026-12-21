// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أسماء prefs Brave News وتسجيلها وترحيل اشتراكاتها —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_news/common/pref_names.h` (الثوابت الـ15
//!   كلها بترتيب الأصل وقيمها حرفيًا، بتعليقات تجميعه)
//! - `components/brave_news/common/pref_names.cc`
//!   (`RegisterProfilePrefs` و`MigrateProfilePrefs` و`IsEnabled`)
//! - اختباره `pref_names_unittest.cc` (حالات الترحيل الخمس
//!   منعكسة أسفل الملف بنفس البيانات).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService`/`PrefRegistrySimple`/`ScopedDictPrefUpdate`
//!   (Chromium، ليست في اللقطة): التسجيل هنا جدول
//!   [`register_profile_prefs`] بنفس الترتيب والأنواع
//!   والافتراضيات يطبّقه حد الربط، وافتراضي
//!   `kNewTabPageShowToday` يصل كمدخل لأنه في الأصل نتيجة
//!   `IsUserInDefaultEnabledLocale()` المترجمة في
//!   [`crate::locales_helper`]. تسجيل prefs القياس في آخر
//!   الأصل مترجم في [`crate::p3a_pref_names`].
//! - `kBraveNewsIntroDismissed` معرّف في الأصل لكنه غير
//!   مسجَّل في `RegisterProfilePrefs`؛ يُحفظ هنا كما هو ولا
//!   يُخترع له تسجيل.
//! - قيم القواميس نموذج محلي [`PrefValue`] بالأصناف التي
//!   يميزها الترحيل فقط (منطقي/قاموس/غيرهما)؛ `changed_at`
//!   في الأصل `base::TimeToValue(base::Time::Now())` فيصل
//!   كقيمة معتمة تُنسخ كما هي، ولا ساعة ولا تسلسل مخترع هنا.
//! - فحص «هل يوجد legacy؟» قبل التحديث في الأصل يمنع إعادة
//!   كتابة pref على كل بدء (وإنشاء قيمة مستخدم من افتراضي)؛
//!   هنا [`migrate_profile_prefs`] يعيد لكل pref هل حدث
//!   تحديث فعلًا، فلا يكتب حد الربط إلا ما تغيّر — وبهذا
//!   يبقى اختبار الأصل `EmptyPrefsAreUnchanged` ممثلًا:
//!   قواميس فارغة = لا تحديث لأي pref.
//! - لا شبكة هنا: أسماء محلية وترحيل محلي فقط، وروابط
//!   الخلاصات المباشرة بيانات مستخدم لا تُقرأ ولا تُجلب.

use std::collections::BTreeMap;

/// `kNewTabPageShowToday`
pub const NEW_TAB_PAGE_SHOW_TODAY: &str = "brave.new_tab_page.show_brave_news";
/// `kBraveNewsSources`
pub const BRAVE_NEWS_SOURCES: &str = "brave.today.sources";
/// `kBraveNewsChannels`
pub const BRAVE_NEWS_CHANNELS: &str = "brave.news.channels";
/// `kBraveNewsDirectFeeds`
pub const BRAVE_NEWS_DIRECT_FEEDS: &str = "brave.today.userfeeds";
/// `kBraveNewsIntroDismissed` (معرّف غير مسجَّل في الأصل؛
/// انظر رأس الوحدة).
pub const BRAVE_NEWS_INTRO_DISMISSED: &str = "brave.today.intro_dismissed";
/// `kBraveNewsOptedIn`
pub const BRAVE_NEWS_OPTED_IN: &str = "brave.today.opted_in";
// Set when a user is automatically opted in by the kBraveNewsNewUserOptIn
// feature. Cleared 30 days post-install. (تعليق الأصل حرفيًا)
/// `kBraveNewsOptInTrial`
pub const BRAVE_NEWS_OPT_IN_TRIAL: &str = "brave.news.opt_in_trial";
/// `kShouldShowToolbarButton`
pub const SHOULD_SHOW_TOOLBAR_BUTTON: &str = "brave.today.should_show_toolbar_button";
/// `kBraveNewsOpenArticlesInNewTab`
pub const BRAVE_NEWS_OPEN_ARTICLES_IN_NEW_TAB: &str = "brave.news.open-articles-in-new-tab";

// Used to enable/disable Brave News via a policy. (تعليق الأصل)
/// `kBraveNewsDisabledByPolicy`
pub const BRAVE_NEWS_DISABLED_BY_POLICY: &str = "brave.news.disabled_by_policy";

// Dictionary value keys (تعليق الأصل)
/// `kBraveNewsDirectFeedsKeyTitle`
pub const BRAVE_NEWS_DIRECT_FEEDS_KEY_TITLE: &str = "title";
/// `kBraveNewsDirectFeedsKeySource`
pub const BRAVE_NEWS_DIRECT_FEEDS_KEY_SOURCE: &str = "source";

// Subscription entries are stored as dictionaries:
//   kBraveNewsSources:     {<publisher_id>: {enabled: bool, changed_at: time}}
//   kBraveNewsDirectFeeds: {<id>: {source: url, title: str, changed_at: time}}
//   kBraveNewsChannels:    {<locale>: {<channel>: {subscribed: bool,
//                                                  changed_at: time}}}
// `changed_at` is serialized with base::TimeToValue().
// (تعليق الأصل حرفيًا)
/// `kBraveNewsKeyChangedAt`
pub const BRAVE_NEWS_KEY_CHANGED_AT: &str = "changed_at";
/// `kBraveNewsSourcesKeyEnabled`
pub const BRAVE_NEWS_SOURCES_KEY_ENABLED: &str = "enabled";
/// `kBraveNewsChannelsKeySubscribed`
pub const BRAVE_NEWS_CHANNELS_KEY_SUBSCRIBED: &str = "subscribed";

/// نوع pref كما يسجّله الأصل وافتراضيه.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrefRegistration {
    Boolean { name: &'static str, default: bool },
    Dictionary { name: &'static str },
}

/// مقابل `RegisterProfilePrefs` بترتيب الأصل نفسه (تسجيل
/// prefs القياس الذي يليه في الأصل في
/// [`crate::p3a_pref_names::register_profile_news_metrics_prefs`]).
/// `default_enabled_locale` هو نتيجة
/// `IsUserInDefaultEnabledLocale()` عند حد الربط.
pub fn register_profile_prefs(default_enabled_locale: bool) -> [PrefRegistration; 9] {
    use PrefRegistration::{Boolean, Dictionary};
    [
        Boolean {
            name: SHOULD_SHOW_TOOLBAR_BUTTON,
            default: true,
        },
        Boolean {
            name: NEW_TAB_PAGE_SHOW_TODAY,
            default: default_enabled_locale,
        },
        Boolean {
            name: BRAVE_NEWS_OPTED_IN,
            default: false,
        },
        Boolean {
            name: BRAVE_NEWS_OPT_IN_TRIAL,
            default: false,
        },
        Dictionary {
            name: BRAVE_NEWS_SOURCES,
        },
        Dictionary {
            name: BRAVE_NEWS_CHANNELS,
        },
        Dictionary {
            name: BRAVE_NEWS_DIRECT_FEEDS,
        },
        Boolean {
            name: BRAVE_NEWS_OPEN_ARTICLES_IN_NEW_TAB,
            default: true,
        },
        Boolean {
            name: BRAVE_NEWS_DISABLED_BY_POLICY,
            default: false,
        },
    ]
}

/// مقابل `brave_news::IsEnabled(PrefService*)` بقيمه الأربع
/// كما يقرأها الأصل وبنفس ترتيب الشروط: سياسة مُدارة
/// معطِّلة تسقط كل شيء، وإلا يلزم إظهار اليوم والاشتراك
/// الاختياري معًا.
pub fn is_enabled(
    disabled_by_policy_is_managed: bool,
    disabled_by_policy: bool,
    new_tab_page_show_today: bool,
    opted_in: bool,
) -> bool {
    if disabled_by_policy_is_managed && disabled_by_policy {
        return false;
    }
    new_tab_page_show_today && opted_in
}

/// نموذج محلي لأصناف `base::Value` التي يميزها الترحيل فقط
/// (انظر رأس الوحدة).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrefValue {
    Bool(bool),
    Dict(BTreeMap<String, PrefValue>),
    /// أي صنف آخر (عدد/سلسلة/قائمة...) يتركه الترحيل كما هو.
    Other(String),
}

/// قاموس pref واحد كما في `base::DictValue`.
pub type PrefDict = BTreeMap<String, PrefValue>;

/// أيّ prefs الاشتراكات الثلاثة حدث فيها تحديث فعلًا في
/// [`migrate_profile_prefs`] (انظر رأس الوحدة).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MigrationOutcome {
    pub sources_updated: bool,
    pub channels_updated: bool,
    pub direct_feeds_updated: bool,
}

// Checked before migrating, because a ScopedDictPrefUpdate always reports the
// pref as changed (and turns a default value into a user value), so updating
// unconditionally would rewrite the prefs on every startup.
// (تعليق الأصل حرفيًا)
fn has_legacy_bool_entries(dict: &PrefDict) -> bool {
    dict.values()
        .any(|value| matches!(value, PrefValue::Bool(_)))
}

// Converts `{key: bool}` entries into `{key: {<value_key>: bool, changed_at}}`.
// (تعليق الأصل حرفيًا)
fn migrate_legacy_bool_entries(dict: &mut PrefDict, value_key: &str, changed_at: &PrefValue) {
    for value in dict.values_mut() {
        if let PrefValue::Bool(enabled) = *value {
            *value = PrefValue::Dict(BTreeMap::from([
                (value_key.to_string(), PrefValue::Bool(enabled)),
                (BRAVE_NEWS_KEY_CHANGED_AT.to_string(), changed_at.clone()),
            ]));
        }
    }
}

fn migrate_sources(sources: &mut PrefDict, changed_at: &PrefValue) -> bool {
    if !has_legacy_bool_entries(sources) {
        return false;
    }
    migrate_legacy_bool_entries(sources, BRAVE_NEWS_SOURCES_KEY_ENABLED, changed_at);
    true
}

fn migrate_channels(channels: &mut PrefDict, changed_at: &PrefValue) -> bool {
    let any_legacy = channels.values().any(|locale| match locale {
        PrefValue::Dict(locale_channels) => has_legacy_bool_entries(locale_channels),
        _ => false,
    });
    if !any_legacy {
        return false;
    }
    for locale_channels in channels.values_mut() {
        if let PrefValue::Dict(locale_channels) = locale_channels {
            migrate_legacy_bool_entries(
                locale_channels,
                BRAVE_NEWS_CHANNELS_KEY_SUBSCRIBED,
                changed_at,
            );
        }
    }
    true
}

fn migrate_direct_feeds(direct_feeds: &mut PrefDict, changed_at: &PrefValue) -> bool {
    fn missing_changed_at(feed: &PrefValue) -> bool {
        match feed {
            PrefValue::Dict(feed) => !feed.contains_key(BRAVE_NEWS_KEY_CHANGED_AT),
            _ => false,
        }
    }

    if !direct_feeds.values().any(missing_changed_at) {
        return false;
    }
    for feed in direct_feeds.values_mut() {
        if missing_changed_at(feed) {
            if let PrefValue::Dict(feed) = feed {
                feed.insert(BRAVE_NEWS_KEY_CHANGED_AT.to_string(), changed_at.clone());
            }
        }
    }
    true
}

/// مقابل `MigrateProfilePrefs`: يرحّل صيغة الاشتراكات
/// القديمة (منطقيات عارية وخلاصات مباشرة بلا `changed_at`)
/// إلى الصيغة الموثقة أعلى الثوابت، والمدخلات المرحَّلة
/// تأخذ `changed_at` الممرَّر (في الأصل وقت الآن). الترتيب
/// كما الأصل: مصادر ثم قنوات ثم خلاصات مباشرة.
pub fn migrate_profile_prefs(
    sources: &mut PrefDict,
    channels: &mut PrefDict,
    direct_feeds: &mut PrefDict,
    changed_at: &PrefValue,
) -> MigrationOutcome {
    // Added 2026-11: record `changed_at` on subscription entries.
    // (تعليق الأصل حرفيًا)
    MigrationOutcome {
        sources_updated: migrate_sources(sources, changed_at),
        channels_updated: migrate_channels(channels, changed_at),
        direct_feeds_updated: migrate_direct_feeds(direct_feeds, changed_at),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bool_dict(entries: &[(&str, bool)]) -> PrefDict {
        entries
            .iter()
            .map(|(k, v)| (k.to_string(), PrefValue::Bool(*v)))
            .collect()
    }

    fn entry(value_key: &str, value: bool, changed_at: &PrefValue) -> PrefValue {
        PrefValue::Dict(BTreeMap::from([
            (value_key.to_string(), PrefValue::Bool(value)),
            (BRAVE_NEWS_KEY_CHANGED_AT.to_string(), changed_at.clone()),
        ]))
    }

    fn now() -> PrefValue {
        PrefValue::Other("2026-11-01T00:00:00Z".to_string())
    }

    #[test]
    fn constants_match_original_in_order() {
        assert_eq!(
            [
                NEW_TAB_PAGE_SHOW_TODAY,
                BRAVE_NEWS_SOURCES,
                BRAVE_NEWS_CHANNELS,
                BRAVE_NEWS_DIRECT_FEEDS,
                BRAVE_NEWS_INTRO_DISMISSED,
                BRAVE_NEWS_OPTED_IN,
                BRAVE_NEWS_OPT_IN_TRIAL,
                SHOULD_SHOW_TOOLBAR_BUTTON,
                BRAVE_NEWS_OPEN_ARTICLES_IN_NEW_TAB,
                BRAVE_NEWS_DISABLED_BY_POLICY,
                BRAVE_NEWS_DIRECT_FEEDS_KEY_TITLE,
                BRAVE_NEWS_DIRECT_FEEDS_KEY_SOURCE,
                BRAVE_NEWS_KEY_CHANGED_AT,
                BRAVE_NEWS_SOURCES_KEY_ENABLED,
                BRAVE_NEWS_CHANNELS_KEY_SUBSCRIBED,
            ],
            [
                "brave.new_tab_page.show_brave_news",
                "brave.today.sources",
                "brave.news.channels",
                "brave.today.userfeeds",
                "brave.today.intro_dismissed",
                "brave.today.opted_in",
                "brave.news.opt_in_trial",
                "brave.today.should_show_toolbar_button",
                "brave.news.open-articles-in-new-tab",
                "brave.news.disabled_by_policy",
                "title",
                "source",
                "changed_at",
                "enabled",
                "subscribed",
            ]
        );
    }

    #[test]
    fn registration_order_types_and_defaults_match_original() {
        use PrefRegistration::{Boolean, Dictionary};
        assert_eq!(
            register_profile_prefs(true),
            [
                Boolean {
                    name: SHOULD_SHOW_TOOLBAR_BUTTON,
                    default: true
                },
                Boolean {
                    name: NEW_TAB_PAGE_SHOW_TODAY,
                    default: true
                },
                Boolean {
                    name: BRAVE_NEWS_OPTED_IN,
                    default: false
                },
                Boolean {
                    name: BRAVE_NEWS_OPT_IN_TRIAL,
                    default: false
                },
                Dictionary {
                    name: BRAVE_NEWS_SOURCES
                },
                Dictionary {
                    name: BRAVE_NEWS_CHANNELS
                },
                Dictionary {
                    name: BRAVE_NEWS_DIRECT_FEEDS
                },
                Boolean {
                    name: BRAVE_NEWS_OPEN_ARTICLES_IN_NEW_TAB,
                    default: true
                },
                Boolean {
                    name: BRAVE_NEWS_DISABLED_BY_POLICY,
                    default: false
                },
            ]
        );
        // افتراضي الإظهار وحده يتبع لغة المستخدم.
        assert_eq!(
            register_profile_prefs(false)[1],
            Boolean {
                name: NEW_TAB_PAGE_SHOW_TODAY,
                default: false
            }
        );
        // `kBraveNewsIntroDismissed` غير مسجَّل في الأصل.
        assert!(!register_profile_prefs(true).iter().any(|r| matches!(
            r,
            Boolean { name, .. } | Dictionary { name } if *name == BRAVE_NEWS_INTRO_DISMISSED
        )));
    }

    #[test]
    fn is_enabled_matches_original_logic() {
        // سياسة مُدارة معطِّلة تسقط كل شيء.
        assert!(!is_enabled(true, true, true, true));
        // قيمة سياسة غير مُدارة لا تؤثر.
        assert!(is_enabled(false, true, true, true));
        assert!(is_enabled(true, false, true, true));
        // يلزم الشرطان معًا.
        assert!(!is_enabled(false, false, false, true));
        assert!(!is_enabled(false, false, true, false));
        assert!(!is_enabled(false, false, false, false));
    }

    // مرآة `MigratesLegacyPrefs` ببيانات الأصل نفسها.
    #[test]
    fn migrates_legacy_prefs() {
        let mut sources = bool_dict(&[("enabled_publisher", true), ("disabled_publisher", false)]);
        let mut channels = PrefDict::from([
            (
                "en_US".to_string(),
                PrefValue::Dict(bool_dict(&[("Top News", true), ("Technology", true)])),
            ),
            (
                "ja_JP".to_string(),
                PrefValue::Dict(bool_dict(&[("Business", true)])),
            ),
        ]);
        let mut direct_feeds = PrefDict::from([(
            "feed_id".to_string(),
            PrefValue::Dict(BTreeMap::from([
                (
                    "source".to_string(),
                    PrefValue::Other("https://example.com/feed".to_string()),
                ),
                ("title".to_string(), PrefValue::Other("Example".to_string())),
            ])),
        )]);

        let outcome = migrate_profile_prefs(&mut sources, &mut channels, &mut direct_feeds, &now());
        assert_eq!(
            outcome,
            MigrationOutcome {
                sources_updated: true,
                channels_updated: true,
                direct_feeds_updated: true
            }
        );
        assert_eq!(
            sources,
            PrefDict::from([
                (
                    "enabled_publisher".to_string(),
                    entry("enabled", true, &now())
                ),
                (
                    "disabled_publisher".to_string(),
                    entry("enabled", false, &now())
                ),
            ])
        );
        assert_eq!(
            channels,
            PrefDict::from([
                (
                    "en_US".to_string(),
                    PrefValue::Dict(BTreeMap::from([
                        ("Top News".to_string(), entry("subscribed", true, &now())),
                        ("Technology".to_string(), entry("subscribed", true, &now())),
                    ]))
                ),
                (
                    "ja_JP".to_string(),
                    PrefValue::Dict(BTreeMap::from([(
                        "Business".to_string(),
                        entry("subscribed", true, &now())
                    )]))
                ),
            ])
        );
        let feed = match &direct_feeds["feed_id"] {
            PrefValue::Dict(feed) => feed,
            other => panic!("expected dict, got {other:?}"),
        };
        assert_eq!(feed.get("changed_at"), Some(&now()));
        assert_eq!(
            feed.get("source"),
            Some(&PrefValue::Other("https://example.com/feed".to_string()))
        );
    }

    // مرآة `MigrationIsIdempotent`: تشغيل ثانٍ بعد يوم لا
    // يرفع `changed_at` ولا يحدّث شيئًا.
    #[test]
    fn migration_is_idempotent() {
        let mut sources = bool_dict(&[("publisher", true)]);
        let mut channels = PrefDict::from([(
            "en_US".to_string(),
            PrefValue::Dict(bool_dict(&[("Top News", true)])),
        )]);
        let mut direct_feeds = PrefDict::from([(
            "feed_id".to_string(),
            PrefValue::Dict(BTreeMap::from([(
                "source".to_string(),
                PrefValue::Other("https://example.com/feed".to_string()),
            )])),
        )]);
        migrate_profile_prefs(&mut sources, &mut channels, &mut direct_feeds, &now());
        let (s, c, d) = (sources.clone(), channels.clone(), direct_feeds.clone());

        let later = PrefValue::Other("2026-11-02T00:00:00Z".to_string());
        let outcome = migrate_profile_prefs(&mut sources, &mut channels, &mut direct_feeds, &later);
        assert_eq!(outcome, MigrationOutcome::default());
        assert_eq!((sources, channels, direct_feeds), (s, c, d));
    }

    // مرآة `MigratesOnlyLegacyEntries`.
    #[test]
    fn migrates_only_legacy_entries() {
        let earlier = PrefValue::Other("earlier".to_string());
        let mut sources = PrefDict::from([
            ("legacy".to_string(), PrefValue::Bool(true)),
            ("current".to_string(), entry("enabled", false, &earlier)),
        ]);
        let mut channels = PrefDict::from([(
            "en_US".to_string(),
            PrefValue::Dict(BTreeMap::from([
                ("Legacy".to_string(), PrefValue::Bool(true)),
                ("Current".to_string(), entry("subscribed", true, &earlier)),
            ])),
        )]);
        let mut direct_feeds = PrefDict::from([
            (
                "legacy".to_string(),
                PrefValue::Dict(BTreeMap::from([(
                    "source".to_string(),
                    PrefValue::Other("https://a.com/".to_string()),
                )])),
            ),
            (
                "current".to_string(),
                PrefValue::Dict(BTreeMap::from([
                    (
                        "source".to_string(),
                        PrefValue::Other("https://b.com/".to_string()),
                    ),
                    ("changed_at".to_string(), earlier.clone()),
                ])),
            ),
        ]);

        migrate_profile_prefs(&mut sources, &mut channels, &mut direct_feeds, &now());
        assert_eq!(sources["legacy"], entry("enabled", true, &now()));
        assert_eq!(sources["current"], entry("enabled", false, &earlier));
        let en_us = match &channels["en_US"] {
            PrefValue::Dict(d) => d,
            other => panic!("expected dict, got {other:?}"),
        };
        assert_eq!(en_us["Legacy"], entry("subscribed", true, &now()));
        assert_eq!(en_us["Current"], entry("subscribed", true, &earlier));
        let legacy_feed = match &direct_feeds["legacy"] {
            PrefValue::Dict(d) => d,
            other => panic!("expected dict, got {other:?}"),
        };
        assert_eq!(legacy_feed.get("changed_at"), Some(&now()));
        let current_feed = match &direct_feeds["current"] {
            PrefValue::Dict(d) => d,
            other => panic!("expected dict, got {other:?}"),
        };
        assert_eq!(current_feed.get("changed_at"), Some(&earlier));
    }

    // مرآة `MalformedEntriesAreLeftAlone`.
    #[test]
    fn malformed_entries_are_left_alone() {
        let mut sources = PrefDict::from([
            ("publisher".to_string(), PrefValue::Bool(true)),
            ("not_a_bool".to_string(), PrefValue::Other("1".to_string())),
        ]);
        let mut channels = PrefDict::from([
            (
                "en_US".to_string(),
                PrefValue::Dict(bool_dict(&[("Top News", true)])),
            ),
            ("not_a_dict".to_string(), PrefValue::Other("1".to_string())),
        ]);
        let mut direct_feeds = PrefDict::from([
            (
                "feed_id".to_string(),
                PrefValue::Dict(BTreeMap::from([
                    (
                        "source".to_string(),
                        PrefValue::Other("https://example.com/feed".to_string()),
                    ),
                    ("title".to_string(), PrefValue::Other("Example".to_string())),
                ])),
            ),
            (
                "not_a_dict".to_string(),
                PrefValue::Other("https://example.com/other".to_string()),
            ),
        ]);

        migrate_profile_prefs(&mut sources, &mut channels, &mut direct_feeds, &now());
        assert!(matches!(sources["publisher"], PrefValue::Dict(_)));
        assert_eq!(sources["not_a_bool"], PrefValue::Other("1".to_string()));
        assert_eq!(channels["not_a_dict"], PrefValue::Other("1".to_string()));
        assert_eq!(
            direct_feeds["not_a_dict"],
            PrefValue::Other("https://example.com/other".to_string())
        );
    }

    // مرآة `EmptyPrefsAreUnchanged`: لا تحديث لأي pref، فلا
    // يُنشأ مسار pref عند حد الربط.
    #[test]
    fn empty_prefs_are_unchanged() {
        let (mut s, mut c, mut d) = (PrefDict::new(), PrefDict::new(), PrefDict::new());
        let outcome = migrate_profile_prefs(&mut s, &mut c, &mut d, &now());
        assert_eq!(outcome, MigrationOutcome::default());
        assert!(s.is_empty() && c.is_empty() && d.is_empty());
    }
}
