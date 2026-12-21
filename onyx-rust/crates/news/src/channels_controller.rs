// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قلب قنوات News النقي — ترجمة حرفية جزئية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/browser/channels_controller.h`
//! - `components/brave_news/browser/channels_controller.cc`
//!
//! المترجم هنا: الثابتان و`GetChannelsForPublisher` و
//! الدالة الساكنة `GetChannelsFromPublishers` التي
//! يستدعيها `feed_building`، بتعليقات الأصل. بقية
//! المتحكم (`GetAllChannels` عبر PublishersController
//! وجلب الناشرين) لم تُترجم ولا يُدّعى غير ذلك؛ جلب
//! الناشرين من خادمنا المقابل فعل خدمي لا يحدث هنا.
//! لا اختبار أصلي مباشر لهذا القلب في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على منطق الأصل كما هو، بما فيه
//! بقاء `channel_name` بالاسم قبل الترحيل بينما المفتاح
//! مرحَّل (سلوك الأصل نفسه).

use std::collections::BTreeSet;

use crate::brave_news_mojom::{Channel, Channels, Publisher, Publishers};
use crate::channel_migrator::get_migrated_channel;
use crate::subscriptions_snapshot::SubscriptionsSnapshot;

/// يقابل `kTopSourcesChannel`.
pub const K_TOP_SOURCES_CHANNEL: &str = "Top Sources";
/// يقابل `kTopNewsChannel`.
pub const K_TOP_NEWS_CHANNEL: &str = "Top News";

// Get all the channels for a publisher in a specific locale.
// (تعليق الأصل حرفيًا)
/// يقابل `GetChannelsForPublisher`؛ مجموعة الأصل
/// `flat_hash_set` غير مرتبة وهنا `BTreeSet` حتمية
/// والمحتوى هو العقد.
pub fn get_channels_for_publisher(locale: &str, publisher: &Publisher) -> BTreeSet<String> {
    let mut result = BTreeSet::new();
    for locale_info in &publisher.locales {
        if locale_info.locale != locale {
            continue;
        }
        for channel in &locale_info.channels {
            result.insert(channel.clone());
        }
    }
    result
}

/// يقابل `ChannelsController::GetChannelsFromPublishers`
/// الساكنة بمرورتيها وتعليقاتهما كما الأصل.
pub fn get_channels_from_publishers(
    publishers: &Publishers,
    subscriptions: &SubscriptionsSnapshot,
) -> Channels {
    let mut channels = Channels::new();
    for publisher in publishers.values() {
        // Collect all channels from all locales first...
        for locale_info in &publisher.locales {
            for channel_id in &locale_info.channels {
                let migrated_channel_id = get_migrated_channel(channel_id);
                channels
                    .entry(migrated_channel_id)
                    .or_insert_with(|| Channel {
                        channel_name: channel_id.clone(),
                        subscribed_locales: Vec::new(),
                    });
            }
        }
        // ...and then check subscription statuses.
        // We iterate twice (once above, and once here),
        // just in case the user is subscribed to a channel
        // that does not have sources for their locale. In that case,
        // the channel struct could be created via occurence in another
        // locale, which would result in potential missing subscription statuses
        // if we only iterated once. (تعليقات الأصل حرفيًا)
        for locale_info in &publisher.locales {
            for (channel_id, channel) in channels.iter_mut() {
                // We already know we're subscribed to this channel in this locale.
                if channel.subscribed_locales.contains(&locale_info.locale) {
                    continue;
                }

                let subscribed_in_locale =
                    subscriptions.get_channel_subscribed(&locale_info.locale, channel_id);
                if subscribed_in_locale {
                    channel.subscribed_locales.push(locale_info.locale.clone());
                }
            }
        }
    }
    channels
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_news_mojom::LocaleInfo;
    use std::collections::{BTreeMap, BTreeSet};

    fn publisher(id: &str, locales: Vec<(&str, Vec<&str>)>) -> Publisher {
        Publisher {
            publisher_id: id.to_string(),
            locales: locales
                .into_iter()
                .map(|(locale, channels)| LocaleInfo {
                    locale: locale.to_string(),
                    rank: 0,
                    channels: channels.iter().map(|c| (*c).to_string()).collect(),
                })
                .collect(),
            ..Publisher::default()
        }
    }

    #[test]
    fn channels_for_publisher_by_locale() {
        let publisher = publisher(
            "111",
            vec![
                ("en_US", vec!["Top News", "Top Sources"]),
                ("en_GB", vec!["Sports"]),
                ("en_US", vec!["Technology"]),
            ],
        );
        assert_eq!(
            get_channels_for_publisher("en_US", &publisher),
            BTreeSet::from([
                "Technology".to_string(),
                "Top News".to_string(),
                "Top Sources".to_string()
            ])
        );
        assert!(get_channels_for_publisher("fr_FR", &publisher).is_empty());
    }

    #[test]
    fn channels_from_publishers_migrates_keys_and_marks_subscriptions() {
        let mut publishers = Publishers::new();
        publishers.insert(
            "111".to_string(),
            publisher(
                "111",
                vec![("en_US", vec!["Tech News", K_TOP_SOURCES_CHANNEL])],
            ),
        );
        publishers.insert(
            "222".to_string(),
            publisher("222", vec![("en_GB", vec!["Technology", "Sport"])]),
        );
        let subscriptions = SubscriptionsSnapshot::new(
            BTreeSet::new(),
            BTreeSet::new(),
            Vec::new(),
            BTreeMap::from([(
                "en_US".to_string(),
                vec!["Technology".to_string(), K_TOP_SOURCES_CHANNEL.to_string()],
            )]),
        );

        let channels = get_channels_from_publishers(&publishers, &subscriptions);
        assert_eq!(channels.len(), 3);
        // المفتاح مرحَّل والاسم أول ما ظهر قبل الترحيل.
        assert_eq!(channels["Technology"].channel_name, "Tech News");
        assert_eq!(channels["Sports"].channel_name, "Sport");
        // اشتراك en_US وصل حتى لقناة ظهرت من ناشر en_GB
        // لأن المرور الثاني يفحص كل القنوات لكل لغة.
        assert_eq!(channels["Technology"].subscribed_locales, ["en_US"]);
        assert_eq!(
            channels[K_TOP_SOURCES_CHANNEL].subscribed_locales,
            ["en_US"]
        );
        assert!(channels["Sports"].subscribed_locales.is_empty());
    }
}
