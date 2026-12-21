// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! مدير تفضيلات Brave News — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_news/browser/brave_news_pref_manager.h`
//! - `components/brave_news/browser/brave_news_pref_manager.cc`
//! - `mojom::Configuration` من
//!   `components/brave_news/common/brave_news.mojom`
//!
//! باختبارات تعكس حالات `brave_news_pref_manager_
//! unittest.cc` (إضافة خلاصة مباشرة وتكرارها وعنوانها
//! الفارغ، تبديل قناة وناشر، حذف خلاصة مباشرة، ترحيل
//! أسماء القنوات، تسجيل `changed_at`). تخزين محلي
//! فقط: لا جلب خلاصات ولا وجهة خادمية هنا (بند 40:
//! الأخبار ملغاة كخدمة والمنطق المحلي خلف بوابة).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService`/`PrefChangeRegistrar`/
//!   `ScopedDictPrefUpdate` حدود مضيف في
//!   [`NewsPrefsBoundary`]: قراءة/كتابة bool وقاموس،
//!   وتحديث قاموس واحد ذريًا كما `ScopedDictPrefUpdate`.
//!   تسجيلات المنشئ الستة (pref ← إشعار) محفوظة هنا
//!   بترتيبها في [`BraveNewsPrefManager::notify_for_pref`]
//!   وتُستدعى بعد كل كتابة كما يفعل المسجِّل في الأصل.
//! - `base::Time::Now()` و`TimeToValue` و
//!   `Uuid::GenerateRandomV4` حدود مضيف
//!   (`now_value`/`generate_uuid`)؛ قيمة `changed_at`
//!   تُحفظ كما سلّمها المضيف بلا تفسير.
//! - `GURL` نص الرابط كما في [`DirectFeed`] القائمة؛
//!   مساواة الخلاصة المكررة مساواة نصية للرابط.
//! - `GetDirectFeeds` في الأصل يفك `FindString` بلا
//!   فحص (`*...`) فينهار على مدخل ناقص؛ محفوظ هنا
//!   إيقافًا فوريًا بنفس الموضع لا تخطيًا صامتًا.
//! - المراقبون `ObserverList<PrefObserver>` قائمة
//!   كائنات مملوكة هنا؛ الإضافة/الإزالة بالمعرّف
//!   الذي يعيده المضيف عند الإضافة.

use std::collections::{BTreeMap, BTreeSet};

use crate::channel_migrator::get_migrated_channel;
use crate::locales_helper::UserEnabled;
use crate::pref_names::{
    is_enabled, PrefDict, PrefValue, BRAVE_NEWS_CHANNELS, BRAVE_NEWS_CHANNELS_KEY_SUBSCRIBED,
    BRAVE_NEWS_DIRECT_FEEDS, BRAVE_NEWS_DIRECT_FEEDS_KEY_SOURCE, BRAVE_NEWS_DIRECT_FEEDS_KEY_TITLE,
    BRAVE_NEWS_KEY_CHANGED_AT, BRAVE_NEWS_OPEN_ARTICLES_IN_NEW_TAB, BRAVE_NEWS_OPTED_IN,
    BRAVE_NEWS_SOURCES, BRAVE_NEWS_SOURCES_KEY_ENABLED, NEW_TAB_PAGE_SHOW_TODAY,
};
use crate::subscriptions_snapshot::{DirectFeed, SubscriptionsSnapshot};

/// يقابل `mojom::Configuration` بحقوله الثلاثة.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Configuration {
    pub is_opted_in: bool,
    pub show_on_ntp: bool,
    pub open_articles_in_new_tab: bool,
}

/// يقابل `BraveNewsPrefManager::PrefObserver`.
pub trait PrefObserver {
    fn on_config_changed(&mut self) {}
    fn on_publishers_changed(&mut self) {}
    fn on_channels_changed(&mut self) {}
}

/// حدّ المضيف: `PrefService` والوقت والـUUID.
pub trait NewsPrefsBoundary {
    fn get_boolean(&self, pref_name: &str) -> bool;
    fn set_boolean(&mut self, pref_name: &str, value: bool);
    fn get_dict(&self, pref_name: &str) -> PrefDict;
    /// يقابل `ScopedDictPrefUpdate`: تعديل القاموس
    /// ثم إشعار المسجِّل عند الخروج من النطاق.
    fn update_dict(&mut self, pref_name: &str, update: &mut dyn FnMut(&mut PrefDict));
    /// `IsManagedPreference(kBraveNewsDisabledByPolicy)`
    /// كما يقرأه `brave_news::IsEnabled`.
    fn disabled_by_policy_is_managed(&self) -> bool;
    fn disabled_by_policy(&self) -> bool;
    /// يقابل `base::TimeToValue(base::Time::Now())`.
    fn now_value(&self) -> PrefValue;
    /// يقابل `base::Uuid::GenerateRandomV4()
    /// .AsLowercaseString()`.
    fn generate_uuid(&mut self) -> String;
}

// Helper class providing a consistent interface for interacting with Brave News
// storage and provides utilities for change notifications.
// Currently this backs onto PrefService. (تعليق الأصل حرفيًا)
/// يقابل `BraveNewsPrefManager`.
pub struct BraveNewsPrefManager<B: NewsPrefsBoundary> {
    prefs: B,
    observers: Vec<(u64, Box<dyn PrefObserver + Send + Sync>)>,
    next_observer_id: u64,
}

impl<B: NewsPrefsBoundary> BraveNewsPrefManager<B> {
    pub fn new(prefs: B) -> Self {
        // تسجيلات PrefChangeRegistrar الستة في منشئ
        // الأصل محفوظة في notify_for_pref بترتيبها.
        Self {
            prefs,
            observers: Vec::new(),
            next_observer_id: 0,
        }
    }

    pub fn prefs(&self) -> &B {
        &self.prefs
    }

    pub fn prefs_mut(&mut self) -> &mut B {
        &mut self.prefs
    }

    /// يقابل `AddObserver`؛ يعيد معرّف الإزالة.
    pub fn add_observer(&mut self, observer: Box<dyn PrefObserver + Send + Sync>) -> u64 {
        let id = self.next_observer_id;
        self.next_observer_id += 1;
        self.observers.push((id, observer));
        id
    }

    pub fn remove_observer(&mut self, observer_id: u64) {
        self.observers.retain(|(id, _)| *id != observer_id);
    }

    /// خريطة تسجيلات المنشئ: pref ← إشعار، بترتيب
    /// الأصل (channels، direct feeds، sources،
    /// opted-in، show-today، open-in-new-tab).
    fn notify_for_pref(&mut self, pref_name: &str) {
        match pref_name {
            BRAVE_NEWS_CHANNELS => self.notify_channels_changed(),
            BRAVE_NEWS_DIRECT_FEEDS | BRAVE_NEWS_SOURCES => self.notify_publishers_changed(),
            BRAVE_NEWS_OPTED_IN | NEW_TAB_PAGE_SHOW_TODAY | BRAVE_NEWS_OPEN_ARTICLES_IN_NEW_TAB => {
                self.notify_config_changed()
            }
            _ => {}
        }
    }

    fn set_boolean(&mut self, pref_name: &str, value: bool) {
        self.prefs.set_boolean(pref_name, value);
        self.notify_for_pref(pref_name);
    }

    fn update_dict(&mut self, pref_name: &str, update: &mut dyn FnMut(&mut PrefDict)) {
        self.prefs.update_dict(pref_name, update);
        self.notify_for_pref(pref_name);
    }

    pub fn is_enabled(&self) -> bool {
        is_enabled(
            self.prefs.disabled_by_policy_is_managed(),
            self.prefs.disabled_by_policy(),
            self.prefs.get_boolean(NEW_TAB_PAGE_SHOW_TODAY),
            self.prefs.get_boolean(BRAVE_NEWS_OPTED_IN),
        )
    }

    pub fn get_config(&self) -> Configuration {
        Configuration {
            is_opted_in: self.prefs.get_boolean(BRAVE_NEWS_OPTED_IN),
            show_on_ntp: self.prefs.get_boolean(NEW_TAB_PAGE_SHOW_TODAY),
            open_articles_in_new_tab: self.prefs.get_boolean(BRAVE_NEWS_OPEN_ARTICLES_IN_NEW_TAB),
        }
    }

    pub fn set_config(&mut self, config: Configuration) {
        self.set_boolean(BRAVE_NEWS_OPTED_IN, config.is_opted_in);
        self.set_boolean(NEW_TAB_PAGE_SHOW_TODAY, config.show_on_ntp);
        self.set_boolean(
            BRAVE_NEWS_OPEN_ARTICLES_IN_NEW_TAB,
            config.open_articles_in_new_tab,
        );
    }

    // Get everything teh user is subscribed to. (تعليق الأصل)
    pub fn get_subscriptions(&self) -> SubscriptionsSnapshot {
        let mut disabled_publishers = BTreeSet::new();
        let mut enabled_publishers = BTreeSet::new();
        let subscriptions = self.prefs.get_dict(BRAVE_NEWS_SOURCES);
        for (publisher_id, entry) in &subscriptions {
            let PrefValue::Dict(entry_dict) = entry else {
                continue;
            };
            let Some(PrefValue::Bool(enabled)) = entry_dict.get(BRAVE_NEWS_SOURCES_KEY_ENABLED)
            else {
                continue;
            };
            if *enabled {
                enabled_publishers.insert(publisher_id.clone());
            } else {
                disabled_publishers.insert(publisher_id.clone());
            }
        }
        SubscriptionsSnapshot::new(
            enabled_publishers,
            disabled_publishers,
            self.get_direct_feeds(),
            self.get_channels(),
        )
    }

    // Enables/disables/resets a publisher. When a direct feed is set to a
    // non-enabled state it is deleted. (تعليق الأصل)
    pub fn set_publisher_subscribed(&mut self, publisher_id: &str, enabled: UserEnabled) {
        let is_direct_feed = self
            .get_direct_feeds()
            .iter()
            .any(|direct_feed| direct_feed.id == publisher_id);

        if is_direct_feed && enabled == UserEnabled::Disabled {
            let publisher_id = publisher_id.to_string();
            self.update_dict(BRAVE_NEWS_DIRECT_FEEDS, &mut |update| {
                update.remove(&publisher_id);
            });
        } else if !is_direct_feed {
            let publisher_id = publisher_id.to_string();
            let now = self.prefs.now_value();
            self.update_dict(BRAVE_NEWS_SOURCES, &mut |update| {
                if enabled == UserEnabled::NotModified {
                    update.remove(&publisher_id);
                } else {
                    let mut entry = PrefDict::new();
                    entry.insert(
                        BRAVE_NEWS_SOURCES_KEY_ENABLED.to_string(),
                        PrefValue::Bool(enabled == UserEnabled::Enabled),
                    );
                    entry.insert(BRAVE_NEWS_KEY_CHANGED_AT.to_string(), now.clone());
                    update.insert(publisher_id.clone(), PrefValue::Dict(entry));
                }
            });
        }
    }

    // Adds a new entry for a DirectFeed. Direct feeds have a separate entry
    // point for adding new entries because we need to record the |url| and
    // |title| of the feed in order to retrieve it. (تعليق الأصل)
    pub fn add_direct_publisher(&mut self, url: &str, title: &str) -> String {
        let direct_feeds = self.get_direct_feeds();
        if let Some(matched) = direct_feeds.iter().find(|feed| feed.url == url) {
            return matched.id.clone();
        }

        // UUID for each entry as feed url might change via redirects etc
        let entry_id = self.prefs.generate_uuid();
        let entry_title = if title.is_empty() { url } else { title }.to_string();

        // The entire entry is removed if a user unsubscribes from a user feed.
        let now = self.prefs.now_value();
        let url = url.to_string();
        let id = entry_id.clone();
        self.update_dict(BRAVE_NEWS_DIRECT_FEEDS, &mut |update| {
            let mut value = PrefDict::new();
            value.insert(
                BRAVE_NEWS_DIRECT_FEEDS_KEY_SOURCE.to_string(),
                PrefValue::Other(url.clone()),
            );
            value.insert(
                BRAVE_NEWS_DIRECT_FEEDS_KEY_TITLE.to_string(),
                PrefValue::Other(entry_title.clone()),
            );
            value.insert(BRAVE_NEWS_KEY_CHANGED_AT.to_string(), now.clone());
            // SetByDottedPath بمعرّف UUID بلا نقاط = إدخال مباشر.
            update.insert(id.clone(), PrefValue::Dict(value));
        });

        entry_id
    }

    // Handles managing subscription to a channel in a locale. (تعليق الأصل)
    pub fn set_channel_subscribed(&mut self, locale: &str, channel: &str, subscribed: bool) {
        let locale = locale.to_string();
        let channel = channel.to_string();
        let now = self.prefs.now_value();
        self.update_dict(BRAVE_NEWS_CHANNELS, &mut |update| {
            let dict = update
                .entry(locale.clone())
                .or_insert_with(|| PrefValue::Dict(PrefDict::new()));
            let PrefValue::Dict(dict) = dict else {
                return;
            };
            if !subscribed {
                dict.remove(&channel);
            } else {
                let mut entry = PrefDict::new();
                entry.insert(
                    BRAVE_NEWS_CHANNELS_KEY_SUBSCRIBED.to_string(),
                    PrefValue::Bool(true),
                );
                entry.insert(BRAVE_NEWS_KEY_CHANGED_AT.to_string(), now.clone());
                dict.insert(channel.clone(), PrefValue::Dict(entry));
            }
        });
    }

    fn get_direct_feeds(&self) -> Vec<DirectFeed> {
        let mut result = Vec::new();
        let direct_feeds = self.prefs.get_dict(BRAVE_NEWS_DIRECT_FEEDS);
        for (key, value) in &direct_feeds {
            // Non dict values will be flagged as an issue elsewhere.
            let PrefValue::Dict(dict) = value else {
                continue;
            };
            // فك بلا فحص كما الأصل (انظر رأس الوحدة).
            let source = match dict.get(BRAVE_NEWS_DIRECT_FEEDS_KEY_SOURCE) {
                Some(PrefValue::Other(source)) => source.clone(),
                _ => panic!("FindString(kBraveNewsDirectFeedsKeySource) deref"),
            };
            let title = match dict.get(BRAVE_NEWS_DIRECT_FEEDS_KEY_TITLE) {
                Some(PrefValue::Other(title)) => title.clone(),
                _ => panic!("FindString(kBraveNewsDirectFeedsKeyTitle) deref"),
            };
            result.push(DirectFeed {
                id: key.clone(),
                url: source,
                title,
            });
        }
        result
    }

    // Clears all Brave News related preferences. (تعليق الأصل)
    pub fn clear_prefs(&mut self) {
        self.update_dict(BRAVE_NEWS_CHANNELS, &mut |update| update.clear());
        self.update_dict(BRAVE_NEWS_DIRECT_FEEDS, &mut |update| update.clear());
        self.update_dict(BRAVE_NEWS_SOURCES, &mut |update| update.clear());
    }

    fn get_channels(&self) -> BTreeMap<String, Vec<String>> {
        let mut result = BTreeMap::new();
        let pref = self.prefs.get_dict(BRAVE_NEWS_CHANNELS);
        for (locale, channels) in &pref {
            let PrefValue::Dict(entries) = channels else {
                continue;
            };
            let mut subscribed = Vec::new();
            for (channel, entry) in entries {
                if let PrefValue::Dict(entry_dict) = entry {
                    let is_subscribed = matches!(
                        entry_dict.get(BRAVE_NEWS_CHANNELS_KEY_SUBSCRIBED),
                        Some(PrefValue::Bool(true))
                    );
                    if is_subscribed {
                        subscribed.push(get_migrated_channel(channel));
                    }
                }
            }
            if !subscribed.is_empty() {
                result.insert(locale.clone(), subscribed);
            }
        }
        result
    }

    fn notify_channels_changed(&mut self) {
        for (_, observer) in &mut self.observers {
            observer.on_channels_changed();
        }
    }

    fn notify_publishers_changed(&mut self) {
        for (_, observer) in &mut self.observers {
            observer.on_publishers_changed();
        }
    }

    fn notify_config_changed(&mut self) {
        for (_, observer) in &mut self.observers {
            observer.on_config_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct FakePrefs {
        booleans: BTreeMap<String, bool>,
        dicts: BTreeMap<String, PrefDict>,
        uuid_counter: u64,
    }

    impl NewsPrefsBoundary for FakePrefs {
        fn get_boolean(&self, pref_name: &str) -> bool {
            self.booleans.get(pref_name).copied().unwrap_or(false)
        }
        fn set_boolean(&mut self, pref_name: &str, value: bool) {
            self.booleans.insert(pref_name.to_string(), value);
        }
        fn get_dict(&self, pref_name: &str) -> PrefDict {
            self.dicts.get(pref_name).cloned().unwrap_or_default()
        }
        fn update_dict(&mut self, pref_name: &str, update: &mut dyn FnMut(&mut PrefDict)) {
            let dict = self.dicts.entry(pref_name.to_string()).or_default();
            update(dict);
        }
        fn disabled_by_policy_is_managed(&self) -> bool {
            false
        }
        fn disabled_by_policy(&self) -> bool {
            false
        }
        fn now_value(&self) -> PrefValue {
            PrefValue::Other("2026-12-21T00:00:00Z".to_string())
        }
        fn generate_uuid(&mut self) -> String {
            self.uuid_counter += 1;
            format!("00000000-0000-4000-8000-{:012}", self.uuid_counter)
        }
    }

    #[derive(Default)]
    struct CountingObserver {
        counts: Arc<Mutex<(u64, u64, u64)>>,
    }

    impl PrefObserver for CountingObserver {
        fn on_config_changed(&mut self) {
            self.counts.lock().expect("counts").0 += 1;
        }
        fn on_publishers_changed(&mut self) {
            self.counts.lock().expect("counts").1 += 1;
        }
        fn on_channels_changed(&mut self) {
            self.counts.lock().expect("counts").2 += 1;
        }
    }

    fn manager() -> BraveNewsPrefManager<FakePrefs> {
        BraveNewsPrefManager::new(FakePrefs::default())
    }

    #[test]
    fn can_add_direct_feed_and_no_duplicate() {
        let mut manager = manager();
        let id = manager.add_direct_publisher("https://example.com/feed", "Example");
        let subscriptions = manager.get_subscriptions();
        assert_eq!(subscriptions.direct_feeds().len(), 1);
        assert_eq!(subscriptions.direct_feeds()[0].id, id);
        assert_eq!(subscriptions.direct_feeds()[0].title, "Example");
        // CantAddDuplicateFeed
        let again = manager.add_direct_publisher("https://example.com/feed", "Other");
        assert_eq!(again, id);
        assert_eq!(manager.get_subscriptions().direct_feeds().len(), 1);
    }

    #[test]
    fn empty_title_falls_back_to_feed_source() {
        let mut manager = manager();
        manager.add_direct_publisher("https://example.com/feed", "");
        assert_eq!(
            manager.get_subscriptions().direct_feeds()[0].title,
            "https://example.com/feed"
        );
    }

    #[test]
    fn direct_feed_can_be_inspected_and_removed() {
        let mut manager = manager();
        let id = manager.add_direct_publisher("https://example.com/feed", "Example");
        manager.set_publisher_subscribed(&id, UserEnabled::Disabled);
        assert!(manager.get_subscriptions().direct_feeds().is_empty());
    }

    #[test]
    fn publisher_toggle_and_reset() {
        let mut manager = manager();
        manager.set_publisher_subscribed("pub-1", UserEnabled::Enabled);
        manager.set_publisher_subscribed("pub-2", UserEnabled::Disabled);
        let subscriptions = manager.get_subscriptions();
        assert!(subscriptions.enabled_publishers().contains("pub-1"));
        assert!(subscriptions.disabled_publishers().contains("pub-2"));
        manager.set_publisher_subscribed("pub-1", UserEnabled::NotModified);
        assert!(!manager
            .get_subscriptions()
            .enabled_publishers()
            .contains("pub-1"));
    }

    #[test]
    fn can_toggle_channel_subscribed_with_migration() {
        let mut manager = manager();
        manager.set_channel_subscribed("en_US", "Tech News", true);
        let subscriptions = manager.get_subscriptions();
        assert_eq!(
            subscriptions.channels().get("en_US"),
            Some(&vec!["Technology".to_string()])
        );
        manager.set_channel_subscribed("en_US", "Tech News", false);
        assert!(manager.get_subscriptions().channels().is_empty());
    }

    #[test]
    fn config_round_trip_and_notifications() {
        let mut manager = manager();
        let counts = Arc::new(Mutex::new((0, 0, 0)));
        let observer_id = manager.add_observer(Box::new(CountingObserver {
            counts: counts.clone(),
        }));
        manager.set_config(Configuration {
            is_opted_in: true,
            show_on_ntp: true,
            open_articles_in_new_tab: false,
        });
        assert_eq!(
            manager.get_config(),
            Configuration {
                is_opted_in: true,
                show_on_ntp: true,
                open_articles_in_new_tab: false,
            }
        );
        assert!(manager.is_enabled());
        // ثلاث كتابات config = ثلاثة إشعارات كما المسجِّل.
        assert_eq!(counts.lock().expect("counts").0, 3);
        manager.set_channel_subscribed("en_US", "Top News", true);
        assert_eq!(counts.lock().expect("counts").2, 1);
        manager.remove_observer(observer_id);
        manager.set_channel_subscribed("en_US", "Top News", false);
        assert_eq!(counts.lock().expect("counts").2, 1);
    }

    #[test]
    fn clear_prefs_empties_subscriptions() {
        let mut manager = manager();
        manager.add_direct_publisher("https://example.com/feed", "Example");
        manager.set_publisher_subscribed("pub-1", UserEnabled::Enabled);
        manager.set_channel_subscribed("en_US", "Top News", true);
        manager.clear_prefs();
        let subscriptions = manager.get_subscriptions();
        assert!(subscriptions.direct_feeds().is_empty());
        assert!(subscriptions.enabled_publishers().is_empty());
        assert!(subscriptions.channels().is_empty());
    }
}
