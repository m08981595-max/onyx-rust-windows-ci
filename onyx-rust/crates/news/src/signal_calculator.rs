// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! حساب إشارات الترتيب من الاشتراكات وزيارات السجل —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_news/browser/signal_calculator.{h,cc}`
//!   (قلب `OnGotHistory` و`GetSubscribedWeight`؛ جلب السجل
//!   غير المتزامن حدّ ربط)
//! - `Signal` و`PublisherType` و`LocaleInfo` من
//!   `components/brave_news/common/brave_news.mojom`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على منطق الأصل كما هو. حساب محلي خالص:
//! عدّ مقالات كل ناشر/قناة، زيارات مضيف كل ناشر من سجل
//! محلي سلّمه المضيف، تطبيع بمجموع يبدأ من 1، وأوزان
//! اشتراك. لا جلب ناشرين/خلاصات ولا وجهة هنا.
//!
//! ## حدود الربط وأمانة سلوكية
//! - المتحكمات (`PublishersController`/`ChannelsController`/
//!   `BackgroundHistoryQuerier`) حدود: الناشرون واللغة
//!   الأخيرة وقنوات الاشتراك ونتائج السجل تصل مدخلات.
//!   `site_url.host()`/`feed_source.host()` مضيفان محللان
//!   عند المضيف (`GURL` في الأصل)، وزيارات السجل أزواج
//!   (مضيف، نص رابط) كما يقرأها الأصل.
//! - بارامترا الدفع يصلان قيمتين (`features` المترجمة
//!   تحمل افتراضييهما 1.0/1.0) كما `FeatureParam::Get`.
//! - عدّ المقالات يمر على كل `LocaleInfo` مطابقة للغة بلا
//!   كسر، بينما زيارات القنوات تكسر عند أول مطابقة —
//!   اختلاف الأصل نفسه محفوظ.
//! - ناشر بلا زيارات مضيف: يُسجَّل فارغًا ويُتخطى لقنواته
//!   (لا زيارات قناة منه) كما `continue` الأصل.
//! - `publisher_visits.at(publisher->publisher_id)` في
//!   الأصل يرمي إن خالف مفتاح الخريطة حقل المعرّف؛ هنا
//!   إيقاف فوري بنفس المعنى لا قيمة افتراضية.
//! - مجاميع الزيارات `uint32_t` تبدأ من 1 وتلتف عند
//!   الفيض كما الأصل؛ `article_counts[...]` الافتراضي 0.
//! - خريطة الناشرين في الأصل غير مرتبة التجوال وخريطة
//!   الإشارات مرتبة بالمفتاح؛ هنا `BTreeMap` للاثنين
//!   فالنتيجة مرتبة وحتمية والمحتوى هو العقد.

use std::collections::BTreeMap;

use crate::locales_helper::UserEnabled;
use crate::subscriptions_snapshot::SubscriptionsSnapshot;

/// مقابل `mojom::PublisherType` بقيم الـmojom الضمنية.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum PublisherType {
    // Remote single feed of feed items combinging all
    // default-provided feeds. (تعليق الأصل، بإملائه)
    #[default]
    CombinedSource = 0,
    // User-chosen additional feed which is fetched directly
    // by the browser individually. (تعليق الأصل)
    DirectSource = 1,
}

/// إسقاط `mojom::LocaleInfo` بقدر ما يُقرأ.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocaleInfo {
    pub locale: String,
    pub channels: Vec<String>,
}

/// إسقاط حقول `mojom::Publisher` التي يقرأها هذا المنطق؛
/// المضيفان محللان عند حد الربط (انظر رأس الوحدة).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignalPublisher {
    pub publisher_id: String,
    pub publisher_type: PublisherType,
    pub user_enabled_status: UserEnabled,
    pub locales: Vec<LocaleInfo>,
    /// `site_url.host()` في الأصل.
    pub site_url_host: String,
    /// `feed_source.host()` في الأصل.
    pub feed_source_host: String,
}

impl Default for SignalPublisher {
    fn default() -> Self {
        Self {
            publisher_id: String::new(),
            publisher_type: PublisherType::CombinedSource,
            user_enabled_status: UserEnabled::NotModified,
            locales: Vec::new(),
            site_url_host: String::new(),
            feed_source_host: String::new(),
        }
    }
}

/// مقابل `mojom::Signal` بحقوله وتعليقاته.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signal {
    // Indicates that articles from this source should never
    // be shown. (تعليق الأصل)
    pub disabled: bool,
    // The weight to be shared among all articles within this
    // Signal. (تعليق الأصل)
    pub subscribed_weight: f64,
    // The normalized weighting of the users visits to this
    // source. (تعليق الأصل)
    pub visit_weight: f64,
    // The number of articles encompassed by this signal.
    // (تعليق الأصل)
    pub article_count: u32,
}

/// مقابل `Signals`: خريطة مرتبة بالمفتاح (اسم قناة أو
/// معرّف ناشر).
pub type Signals = BTreeMap<String, Signal>;

/// مقابل `GetSubscribedWeight`: معطَّل = 0، ومباشر أو
/// مفعَّل صراحة = دفع المصدر، وغيره 0.
pub fn get_subscribed_weight(publisher: &SignalPublisher, source_subscribed_boost: f64) -> f64 {
    let enabled = publisher.user_enabled_status;
    // Disabled sources should never show up in the feed
    // (تعليق الأصل)
    if enabled == UserEnabled::Disabled {
        return 0.0;
    }
    if publisher.publisher_type == PublisherType::DirectSource || enabled == UserEnabled::Enabled {
        source_subscribed_boost
    } else {
        0.0
    }
}

/// مقابل قلب `OnGotHistory`: إشارات الناشرين والقنوات من
/// مدخلات حد الربط. `article_publisher_ids` معرّفات مقالات
/// الخلاصة بترتيبها (غير المقالات صفّاها المضيف كما
/// `GetArticles` في الأصل)، و`channel_names` مفاتيح قنوات
/// المتحكم، و`history_visits` أزواج (مضيف، نص رابط).
#[allow(clippy::too_many_arguments)]
pub fn calculate_signals(
    locale: &str,
    subscriptions: &SubscriptionsSnapshot,
    article_publisher_ids: &[String],
    publishers: &BTreeMap<String, SignalPublisher>,
    channel_names: &[String],
    history_visits: &[(String, String)],
    source_subscribed_boost: f64,
    channel_subscribed_boost: f64,
) -> Signals {
    // Work out how many articles we have in each
    // publisher/channel. We'll use these values to normalize
    // the boost we apply to articles within those
    // publishers/channels so we don't overwhelm the user
    // with articles from certain areas. (تعليق الأصل)
    let mut article_counts: BTreeMap<String, u32> = BTreeMap::new();
    for publisher_id in article_publisher_ids {
        let Some(publisher) = publishers.get(publisher_id) else {
            continue;
        };
        *article_counts.entry(publisher_id.clone()).or_insert(0) += 1;
        for locale_info in &publisher.locales {
            if locale_info.locale != locale {
                continue;
            }
            for channel in &locale_info.channels {
                *article_counts.entry(channel.clone()).or_insert(0) += 1;
            }
        }
    }

    let mut origin_visits: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (host, spec) in history_visits {
        origin_visits
            .entry(host.clone())
            .or_default()
            .push(spec.clone());
    }

    // Start at one - it'll make the calculations very
    // slightly off but it also means we'll never divide by
    // zero, and it will be consistent. (تعليق الأصل)
    let mut total_publisher_visits: u32 = 1;
    let mut total_channel_visits: u32 = 1;

    let mut publisher_visits: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut channel_visits: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (publisher_id, publisher) in publishers {
        let mut host = publisher.site_url_host.as_str();
        // Direct feeds don't get a site_url, just a source,
        // so fallback to that. (تعليق الأصل)
        if host.is_empty() {
            host = publisher.feed_source_host.as_str();
        }

        let Some(visits) = origin_visits.get(host) else {
            publisher_visits.insert(publisher_id.clone(), Vec::new());
            continue;
        };

        publisher_visits
            .entry(publisher_id.clone())
            .or_default()
            .extend(visits.iter().cloned());
        total_publisher_visits = total_publisher_visits.wrapping_add(visits.len() as u32);

        for locale_info in &publisher.locales {
            if locale_info.locale != locale {
                continue;
            }
            for channel in &locale_info.channels {
                total_channel_visits = total_channel_visits.wrapping_add(visits.len() as u32);
                channel_visits
                    .entry(channel.clone())
                    .or_default()
                    .extend(visits.iter().cloned());
            }
            break;
        }
    }

    let mut signals = Signals::new();

    // Add publisher signals (تعليق الأصل)
    for (id, publisher) in publishers {
        let visits = publisher_visits
            .get(&publisher.publisher_id)
            .expect("publisher_visits.at(publisher_id) في الأصل يرمي عند غياب المفتاح");
        let disabled = publisher.user_enabled_status == UserEnabled::Disabled;
        signals.insert(
            id.clone(),
            Signal {
                disabled,
                subscribed_weight: get_subscribed_weight(publisher, source_subscribed_boost),
                visit_weight: visits.len() as f64 / f64::from(total_publisher_visits),
                article_count: article_counts.get(id).copied().unwrap_or(0),
            },
        );
    }

    // Add channel signals (تعليق الأصل)
    for channel in channel_names {
        let visit_count = channel_visits.get(channel).map_or(0, Vec::len);
        signals.insert(
            channel.clone(),
            Signal {
                disabled: false,
                subscribed_weight: if subscriptions.get_channel_subscribed(locale, channel) {
                    channel_subscribed_boost
                } else {
                    0.0
                },
                visit_weight: visit_count as f64 / f64::from(total_channel_visits),
                article_count: article_counts.get(channel).copied().unwrap_or(0),
            },
        );
    }

    signals
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn publisher(
        id: &str,
        publisher_type: PublisherType,
        status: UserEnabled,
        host: &str,
        channels: &[&str],
    ) -> SignalPublisher {
        SignalPublisher {
            publisher_id: id.to_string(),
            publisher_type,
            user_enabled_status: status,
            locales: vec![LocaleInfo {
                locale: "en_US".to_string(),
                channels: channels.iter().map(|c| c.to_string()).collect(),
            }],
            site_url_host: host.to_string(),
            feed_source_host: String::new(),
        }
    }

    fn subscriptions() -> SubscriptionsSnapshot {
        let mut channels = BTreeMap::new();
        channels.insert("en_US".to_string(), vec!["Tech".to_string()]);
        SubscriptionsSnapshot::new(BTreeSet::new(), BTreeSet::new(), vec![], channels)
    }

    #[test]
    fn subscribed_weight_decision_matches_original() {
        let direct = publisher(
            "d",
            PublisherType::DirectSource,
            UserEnabled::NotModified,
            "",
            &[],
        );
        assert_eq!(get_subscribed_weight(&direct, 2.5), 2.5);
        let enabled = publisher(
            "e",
            PublisherType::CombinedSource,
            UserEnabled::Enabled,
            "",
            &[],
        );
        assert_eq!(get_subscribed_weight(&enabled, 2.5), 2.5);
        let plain = publisher(
            "p",
            PublisherType::CombinedSource,
            UserEnabled::NotModified,
            "",
            &[],
        );
        assert_eq!(get_subscribed_weight(&plain, 2.5), 0.0);
        // المعطَّل صفر حتى لو مباشرًا.
        let disabled = publisher(
            "x",
            PublisherType::DirectSource,
            UserEnabled::Disabled,
            "",
            &[],
        );
        assert_eq!(get_subscribed_weight(&disabled, 2.5), 0.0);
    }

    #[test]
    fn signals_normalize_visits_and_count_articles() {
        let mut publishers = BTreeMap::new();
        publishers.insert(
            "one".to_string(),
            publisher(
                "one",
                PublisherType::CombinedSource,
                UserEnabled::Enabled,
                "one.example",
                &["Tech"],
            ),
        );
        publishers.insert(
            "two".to_string(),
            publisher(
                "two",
                PublisherType::CombinedSource,
                UserEnabled::Disabled,
                "two.example",
                &["Tech", "Sports"],
            ),
        );
        let articles = vec![
            "one".to_string(),
            "one".to_string(),
            "two".to_string(),
            "missing".to_string(),
        ];
        let history = vec![
            (
                "one.example".to_string(),
                "https://one.example/a".to_string(),
            ),
            (
                "one.example".to_string(),
                "https://one.example/b".to_string(),
            ),
            (
                "one.example".to_string(),
                "https://one.example/c".to_string(),
            ),
            (
                "other.example".to_string(),
                "https://other.example/".to_string(),
            ),
        ];
        let signals = calculate_signals(
            "en_US",
            &subscriptions(),
            &articles,
            &publishers,
            &["Tech".to_string(), "Sports".to_string()],
            &history,
            1.0,
            0.5,
        );
        // مجموع الناشرين 1+3=4، والقنوات 1+3 (Tech من one
        // فقط؛ two بلا زيارات فيُتخطى) =4.
        let one = signals["one"];
        assert!(!one.disabled);
        assert_eq!(one.subscribed_weight, 1.0);
        assert_eq!(one.visit_weight, 0.75);
        assert_eq!(one.article_count, 2);
        let two = signals["two"];
        assert!(two.disabled);
        assert_eq!(two.subscribed_weight, 0.0);
        assert_eq!(two.visit_weight, 0.0);
        assert_eq!(two.article_count, 1);
        let tech = signals["Tech"];
        assert!(!tech.disabled);
        assert_eq!(tech.subscribed_weight, 0.5);
        assert_eq!(tech.visit_weight, 0.75);
        // عدّ مقالات Tech: مقالا one ومقال two.
        assert_eq!(tech.article_count, 3);
        let sports = signals["Sports"];
        assert_eq!(sports.subscribed_weight, 0.0);
        assert_eq!(sports.visit_weight, 0.0);
        assert_eq!(sports.article_count, 1);
    }

    #[test]
    fn direct_feed_host_fallback_and_empty_inputs() {
        let mut direct = publisher(
            "direct",
            PublisherType::DirectSource,
            UserEnabled::NotModified,
            "",
            &[],
        );
        direct.feed_source_host = "feed.example".to_string();
        let mut publishers = BTreeMap::new();
        publishers.insert("direct".to_string(), direct);
        let history = vec![(
            "feed.example".to_string(),
            "https://feed.example/rss".to_string(),
        )];
        let signals = calculate_signals(
            "en_US",
            &subscriptions(),
            &[],
            &publishers,
            &[],
            &history,
            1.0,
            1.0,
        );
        assert_eq!(signals["direct"].visit_weight, 0.5);
        assert_eq!(signals["direct"].subscribed_weight, 1.0);
        assert_eq!(signals["direct"].article_count, 0);

        let empty = calculate_signals(
            "en_US",
            &subscriptions(),
            &[],
            &BTreeMap::new(),
            &[],
            &[],
            1.0,
            1.0,
        );
        assert!(empty.is_empty());
    }

    #[test]
    #[should_panic(expected = "publisher_visits.at")]
    fn mismatched_publisher_key_hits_at() {
        let mut publishers = BTreeMap::new();
        publishers.insert(
            "key".to_string(),
            publisher(
                "different-id",
                PublisherType::CombinedSource,
                UserEnabled::Enabled,
                "x.example",
                &[],
            ),
        );
        let _ = calculate_signals(
            "en_US",
            &subscriptions(),
            &[],
            &publishers,
            &[],
            &[],
            1.0,
            1.0,
        );
    }
}
