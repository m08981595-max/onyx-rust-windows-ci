// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! لقطة اشتراكات Brave News وفروقها — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_news/common/subscriptions_snapshot.h`
//! - `components/brave_news/common/subscriptions_snapshot.cc`
//! - اختباره `subscriptions_snapshot_unittest.cc` (حالاته
//!   الأربع منعكسة أسفل الملف بنفس البيانات).
//!
//! ## حدود الربط وأمانة سلوكية
//! - `absl::flat_hash_set` في الأصل ترتيب تجوالها غير
//!   محدد، و`base::flat_map` للقنوات مرتبة بالمفتاح؛ هنا
//!   `BTreeSet`/`BTreeMap` فنتائج الفروق والقوائم مرتبة
//!   وحتمية، والمحتوى كمجموعات هو نفسه عقد الأصل (اختبارات
//!   الأصل نفسها تتحقق بالعضوية والحجم لا بالترتيب).
//! - `DirectFeed.url` في الأصل `GURL` (Chromium): هنا نص
//!   الرابط كما سلّمه حد الربط؛ هذا المنطق لا يقرأ الرابط
//!   أصلًا (الفروق بالمعرّف وحده)، ولا جلب ولا وجهة هنا.
//! - فروق الناشرين والقنوات «تغيّر حالة» لا حذف كما تعليقات
//!   اختبارات الأصل: كلها في `changed`، و`removed` للخلاصات
//!   المباشرة المحذوفة وحدها. تكرار قناة داخل لغة أو عبر
//!   لغات يُحفظ في [`SubscriptionsSnapshot::get_channels_from_all_locales`]
//!   ويُزال في فرق القنوات (مجموعة)، كما في الأصل تمامًا.
//! - `SubscriptionsDiff` في الأصل غير قابل للنسخ (نقل فقط)؛
//!   هنا بلا `Clone` بنفس القصد.

use std::collections::{BTreeMap, BTreeSet};

// Represents a DirectFeed that the user has subscribed to. These are store
// differently to normal publishers, as we need to store the URL and title of
// the feed, rather than just an Id. (تعليق الأصل حرفيًا)
/// مقابل `DirectFeed` بحقوله وترتيبه.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirectFeed {
    pub id: String,
    /// نص رابط الخلاصة كما سلّمه حد الربط (`GURL` في الأصل؛
    /// انظر رأس الوحدة).
    pub url: String,
    pub title: String,
}

// Represents a change in the set of subscriptions. This is used to generate
// change notifications for the front end (probably Java or JavaScript).
// (تعليق الأصل حرفيًا)
/// مقابل `SubscriptionsDiff`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SubscriptionsDiff {
    // The added or updated subscriptions. (تعليق الأصل)
    pub changed: Vec<String>,
    // The removed subscriptions. (تعليق الأصل)
    pub removed: Vec<String>,
}

impl SubscriptionsDiff {
    /// مقابل `IsEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.removed.is_empty()
    }
}

// A snapshot of the Brave News subscriptions at a point in time. Useful for
// posting work to a background thread. All methods on this class refer to the
// point in time the snapshot was made. (تعليق الأصل حرفيًا)
/// مقابل `SubscriptionsSnapshot`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubscriptionsSnapshot {
    enabled_publishers: BTreeSet<String>,
    disabled_publishers: BTreeSet<String>,
    direct_feeds: Vec<DirectFeed>,
    channels: BTreeMap<String, Vec<String>>,
}

// Calculate set difference A - B and append results to output vector
// (تعليق الأصل حرفيًا)
fn set_difference(a: &BTreeSet<String>, b: &BTreeSet<String>, output: &mut Vec<String>) {
    for item in a {
        if !b.contains(item) {
            output.push(item.clone());
        }
    }
}

// Calculate symmetric difference (A - B) ∪ (B - A) and append results to output
// vector (تعليق الأصل حرفيًا)
fn symmetric_difference(a: &BTreeSet<String>, b: &BTreeSet<String>, output: &mut Vec<String>) {
    set_difference(a, b, output);
    set_difference(b, a, output);
}

impl SubscriptionsSnapshot {
    pub fn new(
        enabled_publishers: BTreeSet<String>,
        disabled_publishers: BTreeSet<String>,
        direct_feeds: Vec<DirectFeed>,
        channels: BTreeMap<String, Vec<String>>,
    ) -> Self {
        Self {
            enabled_publishers,
            disabled_publishers,
            direct_feeds,
            channels,
        }
    }

    // Get all the locales that the user has subscribed to channels in.
    // (تعليق الأصل حرفيًا)
    pub fn get_channel_locales(&self) -> Vec<String> {
        self.channels.keys().cloned().collect()
    }

    // Get all the locales that the user is subscribed to |channel| in.
    // (تعليق الأصل حرفيًا)
    pub fn get_channel_locales_for_channel(&self, channel: &str) -> Vec<String> {
        self.channels
            .iter()
            .filter(|(_, locale_channels)| locale_channels.iter().any(|c| c == channel))
            .map(|(locale, _)| locale.clone())
            .collect()
    }

    // Determine whether the user is subscribed to |channel| in |locale|.
    // (تعليق الأصل حرفيًا)
    pub fn get_channel_subscribed(&self, locale: &str, channel: &str) -> bool {
        match self.channels.get(locale) {
            Some(locale_channels) => locale_channels.iter().any(|c| c == channel),
            None => false,
        }
    }

    pub fn get_channels_from_all_locales(&self) -> Vec<String> {
        let mut result = Vec::new();
        for channels in self.channels.values() {
            result.extend(channels.iter().cloned());
        }
        result
    }

    // Get the changes to the publisher subscriptions between two snapshots.
    // Useful for notifying the front end of publisher changes.
    // (تعليق الأصل حرفيًا)
    pub fn diff_publishers(&self, old: &SubscriptionsSnapshot) -> SubscriptionsDiff {
        let mut result = SubscriptionsDiff::default();

        symmetric_difference(
            &self.enabled_publishers,
            &old.enabled_publishers,
            &mut result.changed,
        );
        symmetric_difference(
            &self.disabled_publishers,
            &old.disabled_publishers,
            &mut result.changed,
        );

        let direct_feed_ids: BTreeSet<String> = self
            .direct_feeds
            .iter()
            .map(|feed| feed.id.clone())
            .collect();
        let old_direct_feed_ids: BTreeSet<String> = old
            .direct_feeds
            .iter()
            .map(|feed| feed.id.clone())
            .collect();

        // New direct feeds should be added to the changed set.
        // (تعليق الأصل حرفيًا)
        set_difference(&direct_feed_ids, &old_direct_feed_ids, &mut result.changed);

        // Removed direct feeds should be marked as removed.
        // (تعليق الأصل حرفيًا)
        set_difference(&old_direct_feed_ids, &direct_feed_ids, &mut result.removed);

        result
    }

    // Get the changes to the channel subscriptions between two snapshots. Useful
    // for notifying the front end of channel changes. (تعليق الأصل حرفيًا)
    pub fn diff_channels(&self, other: &SubscriptionsSnapshot) -> SubscriptionsDiff {
        let mut result = SubscriptionsDiff::default();

        let channel_ids: BTreeSet<String> = self
            .channels
            .values()
            .flat_map(|subscriptions| subscriptions.iter().cloned())
            .collect();
        let other_channel_ids: BTreeSet<String> = other
            .channels
            .values()
            .flat_map(|subscriptions| subscriptions.iter().cloned())
            .collect();

        symmetric_difference(&channel_ids, &other_channel_ids, &mut result.changed);

        result
    }

    // List of enabled publisher_ids (تعليق الأصل)
    pub fn enabled_publishers(&self) -> &BTreeSet<String> {
        &self.enabled_publishers
    }

    // List of disabled publisher_ids (تعليق الأصل)
    pub fn disabled_publishers(&self) -> &BTreeSet<String> {
        &self.disabled_publishers
    }

    // All subscribed DirectFeeds. Direct feeds are deleted when they're
    // unsubscribed from. (تعليق الأصل حرفيًا)
    pub fn direct_feeds(&self) -> &[DirectFeed] {
        &self.direct_feeds
    }

    // A map of |locale ==> channels[]| representing the channels subscribed to in
    // different locales. (تعليق الأصل حرفيًا)
    pub fn channels(&self) -> &BTreeMap<String, Vec<String>> {
        &self.channels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn channels(entries: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
        entries
            .iter()
            .map(|(locale, chans)| {
                (
                    locale.to_string(),
                    chans.iter().map(|c| c.to_string()).collect(),
                )
            })
            .collect()
    }

    fn feed(id: &str) -> DirectFeed {
        DirectFeed {
            id: id.to_string(),
            url: format!("https://{id}.com"),
            title: id.to_string(),
        }
    }

    // مرآة `DirectFeedsAreDiffed` ببيانات الأصل نفسها.
    #[test]
    fn direct_feeds_are_diffed() {
        let one = SubscriptionsSnapshot::new(
            set(&[]),
            set(&[]),
            vec![
                DirectFeed {
                    id: "one".to_string(),
                    url: "https://one.com".to_string(),
                    title: "One".to_string(),
                },
                DirectFeed {
                    id: "two".to_string(),
                    url: "https://two.com".to_string(),
                    title: "Two".to_string(),
                },
            ],
            channels(&[]),
        );
        let two = SubscriptionsSnapshot::new(
            set(&[]),
            set(&[]),
            vec![
                DirectFeed {
                    id: "one".to_string(),
                    url: "https://one.com".to_string(),
                    title: "One".to_string(),
                },
                DirectFeed {
                    id: "three".to_string(),
                    url: "https://three.com".to_string(),
                    title: "Three".to_string(),
                },
            ],
            channels(&[]),
        );

        let diff = two.diff_publishers(&one);
        assert_eq!(diff.changed, ["three"]);
        assert_eq!(diff.removed, ["two"]);
        assert!(!diff.is_empty());
    }

    // مرآة `ChannelsAreDiffed`: القنوات لا تُحذف بل تتغير
    // حالتها، فالفرقان في `changed`.
    #[test]
    fn channels_are_diffed() {
        let one = SubscriptionsSnapshot::new(
            set(&[]),
            set(&[]),
            vec![],
            channels(&[("en_US", &["One", "Two"])]),
        );
        let two = SubscriptionsSnapshot::new(
            set(&[]),
            set(&[]),
            vec![],
            channels(&[("en_US", &["One", "Three"])]),
        );

        let diff = two.diff_channels(&one);
        assert_eq!(diff.changed.len(), 2);
        assert!(diff.changed.contains(&"Two".to_string()));
        assert!(diff.changed.contains(&"Three".to_string()));
        assert!(diff.removed.is_empty());
    }

    // مرآة `PublishersAreDiffed`.
    #[test]
    fn publishers_are_diffed() {
        let one = SubscriptionsSnapshot::new(
            set(&["One", "Two"]),
            set(&["Three", "Four"]),
            vec![],
            channels(&[]),
        );
        let two = SubscriptionsSnapshot::new(
            set(&["One", "Five"]),
            set(&["Three", "Six"]),
            vec![],
            channels(&[]),
        );

        let diff = two.diff_publishers(&one);
        assert_eq!(diff.changed.len(), 4);
        for expected in ["Five", "Six", "Two", "Four"] {
            assert!(diff.changed.contains(&expected.to_string()));
        }
        assert!(diff.removed.is_empty());
    }

    // مرآة `NoopHasNoDiff`.
    #[test]
    fn noop_has_no_diff() {
        let one = SubscriptionsSnapshot::new(
            set(&["One", "Two"]),
            set(&["Three", "Four"]),
            vec![DirectFeed {
                id: "direct".to_string(),
                url: "https://direct.com".to_string(),
                title: "Direct".to_string(),
            }],
            channels(&[("en_US", &["c1", "c2"])]),
        );
        let diff_publishers = one.diff_publishers(&one);
        assert!(diff_publishers.is_empty());
        let diff_channels = one.diff_channels(&one);
        assert!(diff_channels.is_empty());
    }

    #[test]
    fn channel_locale_queries_match_original() {
        let snapshot = SubscriptionsSnapshot::new(
            set(&[]),
            set(&[]),
            vec![],
            channels(&[
                ("ja_JP", &["Business", "Top News"]),
                ("en_US", &["Top News", "Technology"]),
            ]),
        );
        // مفاتيح flat_map في الأصل مرتبة؛ هنا نفس الترتيب.
        assert_eq!(snapshot.get_channel_locales(), ["en_US", "ja_JP"]);
        assert_eq!(
            snapshot.get_channel_locales_for_channel("Top News"),
            ["en_US", "ja_JP"]
        );
        assert_eq!(
            snapshot.get_channel_locales_for_channel("Business"),
            ["ja_JP"]
        );
        assert!(snapshot
            .get_channel_locales_for_channel("Missing")
            .is_empty());
        assert!(snapshot.get_channel_subscribed("en_US", "Technology"));
        assert!(!snapshot.get_channel_subscribed("en_US", "Business"));
        assert!(!snapshot.get_channel_subscribed("fr_FR", "Top News"));
        // التكرار عبر اللغات محفوظ وبترتيب اللغات المرتب.
        assert_eq!(
            snapshot.get_channels_from_all_locales(),
            ["Top News", "Technology", "Business", "Top News"]
        );
    }

    #[test]
    fn empty_snapshot_and_accessors() {
        let snapshot = SubscriptionsSnapshot::default();
        assert!(snapshot.enabled_publishers().is_empty());
        assert!(snapshot.disabled_publishers().is_empty());
        assert!(snapshot.direct_feeds().is_empty());
        assert!(snapshot.channels().is_empty());
        assert!(snapshot.get_channel_locales().is_empty());
        assert!(SubscriptionsDiff::default().is_empty());

        let with_feed = SubscriptionsSnapshot::new(
            set(&["One"]),
            set(&[]),
            vec![feed("direct")],
            channels(&[]),
        );
        assert_eq!(with_feed.direct_feeds()[0].id, "direct");
        assert!(with_feed.enabled_publishers().contains("One"));
    }
}
