// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! معلومات توليد الخلاصة ووزن المقالات — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/browser/feed_generation_info.{h,cc}`
//!
//! باختبارات تعكس `feed_generation_info_unittest.cc`
//! بحالاته الثماني. نسخ محلي خالص لبيانات وصلت أصلًا؛
//! لا جلب خلاصات ولا وجهة هنا.
//!
//! ## حدود الربط
//! - `mojom::FeedItemMetadataPtr` إسقاطه هنا
//!   [`FeedItemMetadata`] بقدر ما يُقرأ (الناشر/الرابط/
//!   `pop_score`/`publish_time`)، و`FeedItemPtr` القابل
//!   للفراغ [`FeedItem`] داخل `Option`، وغير المقال
//!   (Deal وغيره) بديل واحد [`FeedItem::Other`] لأن
//!   الأصل لا يقرأ منه شيئًا هنا.
//! - `Publishers` خريطة [`SignalPublisher`] مرتبة كما
//!   بقية وحدات الكريت، و`TopicsResult` إسقاط
//!   [`TopicAndArticles`] من [`crate::peeking_card`].
//! - `base::Time::Now()` وبارامترات الـfeatures الثلاثة
//!   (`kBraveNewsPopScoreHalfLife`/`kBraveNewsPopScoreMin`/
//!   `kBraveNewsSourceVisitsMin`) مدخلات صريحة
//!   [`FeedWeightingParams`] بافتراضيات
//!   [`crate::features`]؛ `dt.InHours()` في الأصل عدد
//!   صحيح من الساعات مقطوع نحو الصفر، ويُحاكى حرفيًا.
//! - `CHECK`/`CHECK_LT` إيقاف فوري (`panic!`) كما
//!   الأصل (SPEC بند 19).

use std::collections::{BTreeMap, HashSet};

use crate::features::{
    BRAVE_NEWS_POP_SCORE_HALF_LIFE_DEFAULT, BRAVE_NEWS_POP_SCORE_MIN_DEFAULT,
    BRAVE_NEWS_SOURCE_VISITS_MIN_DEFAULT,
};
use crate::feed_sampling::{ArticleInfo, ArticleMetadata};
use crate::peeking_card::TopicAndArticles;
use crate::signal_calculator::{Signal, SignalPublisher, Signals};
use crate::subscriptions_snapshot::SubscriptionsSnapshot;

/// إسقاط حقول `mojom::FeedItemMetadata` التي يقرأها هذا
/// المنطق.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FeedItemMetadata {
    pub publisher_id: String,
    /// نص الرابط (`url.spec()` في الأصل).
    pub url: String,
    pub pop_score: f64,
    /// `publish_time` بثوانٍ Unix.
    pub publish_time_unix_secs: i64,
}

/// مقابل `mojom::FeedItem` بقدر ما يُقرأ: مقال ببياناته
/// أو أي بديل آخر لا يُقرأ.
#[derive(Clone, Debug, PartialEq)]
pub enum FeedItem {
    Article(FeedItemMetadata),
    Other,
}

/// مقابل `FeedItems`: عناصر قابلة للفراغ كما مؤشرات
/// الأصل.
pub type FeedItems = Vec<Option<FeedItem>>;

/// مقابل `Publishers` في هذا السياق: ناشرون بمفتاح
/// معرّفهم.
pub type FeedPublishers = BTreeMap<String, SignalPublisher>;

/// مقابل `ArticleInfos`.
pub type ArticleInfos = Vec<ArticleInfo<FeedItemMetadata>>;

/// بارامترات الوزن ووقت الآن عند حد الربط (انظر رأس
/// الوحدة).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedWeightingParams {
    pub now_unix_secs: i64,
    pub pop_score_half_life_hours: f64,
    pub pop_score_min: f64,
    pub source_visits_min: f64,
}

impl FeedWeightingParams {
    /// افتراضيات الـfeatures في الأصل لوقت معطى.
    pub fn with_feature_defaults(now_unix_secs: i64) -> Self {
        Self {
            now_unix_secs,
            pop_score_half_life_hours: BRAVE_NEWS_POP_SCORE_HALF_LIFE_DEFAULT,
            pop_score_min: BRAVE_NEWS_POP_SCORE_MIN_DEFAULT,
            source_visits_min: BRAVE_NEWS_SOURCE_VISITS_MIN_DEFAULT,
        }
    }
}

fn get_subscribed_weight(signals: &[&Signal]) -> f64 {
    signals.iter().fold(0.0, |prev, signal| {
        prev + signal.subscribed_weight / f64::from(signal.article_count)
    })
}

fn get_pop_recency(article: &FeedItemMetadata, params: &FeedWeightingParams) -> f64 {
    let popularity = article.pop_score.min(100.0) / 100.0 + params.pop_score_min;
    let multiplier = if article.publish_time_unix_secs > params.now_unix_secs - 5 * 3600 {
        2.0
    } else {
        1.0
    };
    // `dt.InHours()`: ساعات كاملة مقطوعة نحو الصفر.
    let dt_hours = (params.now_unix_secs - article.publish_time_unix_secs) / 3600;
    multiplier * popularity * 0.5f64.powf(dt_hours as f64 / params.pop_score_half_life_hours)
}

// Gets all relevant signals for an article.
// **Note:** Importantly, this function returns the Signal from the publisher
// first, and |GetArticleWeight| depends on this to determine whether the
// Publisher has been visited. (تعليق الأصل حرفيًا)
fn get_signals<'a>(
    locale: &str,
    article: &FeedItemMetadata,
    publishers: &FeedPublishers,
    signals: &'a Signals,
) -> Vec<&'a Signal> {
    let mut result = Vec::new();
    if let Some(signal) = signals.get(&article.publisher_id) {
        result.push(signal);
    }

    let Some(publisher) = publishers.get(&article.publisher_id) else {
        return result;
    };

    for locale_info in &publisher.locales {
        if locale_info.locale != locale {
            continue;
        }
        for channel in &locale_info.channels {
            if let Some(signal_match) = signals.get(channel) {
                result.push(signal_match);
            }
        }
    }
    result
}

fn get_article_metadata(
    article: &FeedItemMetadata,
    signals: &[&Signal],
    params: &FeedWeightingParams,
) -> ArticleMetadata {
    // We should have at least one |Signal| from the |Publisher| for this source.
    // (تعليق الأصل)
    assert!(!signals.is_empty(), "CHECK failed: !signals.empty()");

    let subscribed_weight = get_subscribed_weight(signals);
    let source_visits_projected =
        params.source_visits_min + signals[0].visit_weight * (1.0 - params.source_visits_min);
    let pop_recency = get_pop_recency(article, params);

    ArticleMetadata {
        weighting: (source_visits_projected + subscribed_weight) * pop_recency,
        visited: signals[0].visit_weight != 0.0,
        subscribed: subscribed_weight != 0.0,
    }
}

fn get_article_infos(
    locale: &str,
    feed_items: &FeedItems,
    publishers: &FeedPublishers,
    signals: &Signals,
    params: &FeedWeightingParams,
) -> ArticleInfos {
    let mut articles = Vec::new();
    let mut seen_articles: HashSet<&str> = HashSet::new();

    for item in feed_items {
        let Some(FeedItem::Article(article)) = item else {
            continue;
        };
        // Because we download feeds from multiple locales, it's possible there
        // will be duplicate articles, which we should filter out.
        // (تعليق الأصل)
        if seen_articles.contains(article.url.as_str()) {
            continue;
        }
        seen_articles.insert(article.url.as_str());

        let article_signals = get_signals(locale, article, publishers, signals);

        // If we don't have any signals for this article, or the source this
        // article comes from has been disabled then filter it out.
        // (تعليق الأصل)
        if article_signals.is_empty() || article_signals.iter().any(|signal| signal.disabled) {
            continue;
        }

        let meta = get_article_metadata(article, &article_signals, params);
        articles.push((article.clone(), meta));
    }

    articles
}

/// مقابل `FeedGenerationInfo`: لقطة مملوكة لمدخلات توليد
/// خلاصة واحدة، ووزن مقالاتها يُحسب كسولًا عند أول طلب
/// كما الأصل. المنشئ في الأصل ينسخ كل مدخل نسخًا
/// عميقًا؛ هنا الملكية المنقولة بالناتج نفسه.
pub struct FeedGenerationInfo {
    subscriptions: SubscriptionsSnapshot,
    locale: String,
    publishers: FeedPublishers,
    feed_items: FeedItems,
    suggested_publisher_ids: Vec<String>,
    signals: Signals,
    topics: Vec<TopicAndArticles>,
    article_infos: Option<ArticleInfos>,
}

impl FeedGenerationInfo {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        subscriptions: SubscriptionsSnapshot,
        locale: String,
        feed_items: FeedItems,
        publishers: FeedPublishers,
        signals: Signals,
        suggested_publisher_ids: Vec<String>,
        topics: Vec<TopicAndArticles>,
    ) -> Self {
        Self {
            subscriptions,
            locale,
            publishers,
            feed_items,
            suggested_publisher_ids,
            signals,
            topics,
            article_infos: None,
        }
    }

    /// مقابل `GetArticleInfos`: حساب كسول مرة واحدة ثم
    /// المرجع نفسه.
    pub fn get_article_infos(&mut self, params: &FeedWeightingParams) -> &ArticleInfos {
        if self.article_infos.is_none() {
            self.article_infos = Some(get_article_infos(
                &self.locale,
                &self.feed_items,
                &self.publishers,
                &self.signals,
                params,
            ));
        }
        self.article_infos.as_ref().expect("just computed")
    }

    // Picks an article and removes it from the list of available articles.
    // (تعليق الأصل)
    /// مقابل `PickAndConsume`.
    ///
    /// # Panics
    /// يوقف فورًا إن لم تُحسب المقالات بعد أو أعاد
    /// المختار فهرسًا خارجها، كما `CHECK`/`CHECK_LT`
    /// في الأصل.
    pub fn pick_and_consume(
        &mut self,
        picker: &mut dyn FnMut(&ArticleInfos) -> Option<usize>,
    ) -> Option<FeedItemMetadata> {
        assert!(
            self.article_infos.is_some(),
            "CHECK failed: article_infos_.has_value()"
        );
        let articles = self.article_infos.as_mut().expect("checked above");
        // There won't be an index if there were no eligible articles.
        // (تعليق الأصل)
        let index = picker(articles)?;
        assert!(
            index < articles.len(),
            "CHECK_LT failed: index {} vs size {}",
            index,
            articles.len()
        );
        Some(articles.remove(index).0)
    }

    pub fn subscriptions(&self) -> &SubscriptionsSnapshot {
        &self.subscriptions
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    pub fn publishers(&self) -> &FeedPublishers {
        &self.publishers
    }

    // Returns a pointer to the set of raw feed_items (تعليق الأصل)
    pub fn raw_feed_items(&mut self) -> &mut FeedItems {
        &mut self.feed_items
    }

    // A modifiable span of the available topics. (تعليق الأصل)
    pub fn topics(&mut self) -> &mut [TopicAndArticles] {
        &mut self.topics
    }

    // A modifiable span (تعليق الأصل)
    pub fn suggested_publisher_ids(&mut self) -> &mut [String] {
        &mut self.suggested_publisher_ids
    }
}

/// مقابل `GetArticleInfosForTesting`.
pub fn get_article_infos_for_testing(
    locale: &str,
    feed_items: &FeedItems,
    publishers: &FeedPublishers,
    signals: &Signals,
    params: &FeedWeightingParams,
) -> ArticleInfos {
    get_article_infos(locale, feed_items, publishers, signals, params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::locales_helper::UserEnabled;
    use crate::signal_calculator::LocaleInfo;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // حالات `feed_generation_info_unittest.cc` في الأصل.
    const FOO_CHANNEL: &str = "Foo";
    const TOP_NEWS_CHANNEL: &str = "Top News";
    const PUBLISHER_1: &str = "one";
    const PUBLISHER_2: &str = "two";
    const PUBLISHER_DISABLED: &str = "disabled";

    fn publisher(id: &str, enabled: UserEnabled, locales: Vec<LocaleInfo>) -> SignalPublisher {
        SignalPublisher {
            publisher_id: id.to_string(),
            user_enabled_status: enabled,
            locales,
            ..SignalPublisher::default()
        }
    }

    fn mock_fetched_data() -> (String, FeedItems, FeedPublishers, Signals) {
        let mut publishers = FeedPublishers::new();
        publishers.insert(
            PUBLISHER_1.to_string(),
            publisher(
                PUBLISHER_1,
                UserEnabled::Enabled,
                vec![
                    LocaleInfo {
                        locale: "en_NZ".to_string(),
                        channels: vec![TOP_NEWS_CHANNEL.to_string(), FOO_CHANNEL.to_string()],
                    },
                    LocaleInfo {
                        locale: "en_AU".to_string(),
                        channels: vec![FOO_CHANNEL.to_string()],
                    },
                ],
            ),
        );
        publishers.insert(
            PUBLISHER_2.to_string(),
            publisher(
                PUBLISHER_2,
                UserEnabled::NotModified,
                vec![LocaleInfo {
                    locale: "en_NZ".to_string(),
                    channels: vec![FOO_CHANNEL.to_string()],
                }],
            ),
        );
        publishers.insert(
            PUBLISHER_DISABLED.to_string(),
            publisher(
                PUBLISHER_DISABLED,
                UserEnabled::Disabled,
                vec![LocaleInfo {
                    locale: "en_NZ".to_string(),
                    channels: vec![TOP_NEWS_CHANNEL.to_string()],
                }],
            ),
        );

        let signal = |disabled, subscribed_weight, visit_weight, article_count| Signal {
            disabled,
            subscribed_weight,
            visit_weight,
            article_count,
        };
        let mut signals = Signals::new();
        signals.insert(PUBLISHER_1.to_string(), signal(false, 5.0, 0.8, 5));
        signals.insert(PUBLISHER_2.to_string(), signal(false, 0.0, 0.0, 100));
        signals.insert(FOO_CHANNEL.to_string(), signal(false, 10.0, 0.3, 100));
        signals.insert(TOP_NEWS_CHANNEL.to_string(), signal(false, 10.0, 0.3, 100));
        signals.insert(PUBLISHER_DISABLED.to_string(), signal(true, 10.0, 0.1, 100));

        ("en_NZ".to_string(), Vec::new(), publishers, signals)
    }

    fn make_article_item(publisher_id: &str) -> Option<FeedItem> {
        static GENERATED: AtomicUsize = AtomicUsize::new(0);
        let n = GENERATED.fetch_add(1, Ordering::SeqCst);
        Some(FeedItem::Article(FeedItemMetadata {
            publisher_id: publisher_id.to_string(),
            url: format!("https://{publisher_id}.com/{n}"),
            ..FeedItemMetadata::default()
        }))
    }

    fn params() -> FeedWeightingParams {
        FeedWeightingParams::with_feature_defaults(1_700_000_000)
    }

    #[test]
    fn can_create_feed_generation_info() {
        let (_locale, mut feed_items, publishers, signals) = mock_fetched_data();
        feed_items.push(make_article_item(PUBLISHER_1));
        feed_items.push(make_article_item(PUBLISHER_2));
        feed_items.push(make_article_item(PUBLISHER_DISABLED));
        let mut info = FeedGenerationInfo::new(
            SubscriptionsSnapshot::default(),
            "en_NZ".to_string(),
            feed_items,
            publishers,
            signals,
            Vec::new(),
            Vec::new(),
        );
        // Articles from disabled publisher should be removed (تعليق الأصل)
        assert_eq!(2, info.get_article_infos(&params()).len());
    }

    #[test]
    fn pick_and_consume_removes_article() {
        let (_locale, mut feed_items, publishers, signals) = mock_fetched_data();
        feed_items.push(make_article_item(PUBLISHER_1));
        feed_items.push(make_article_item(PUBLISHER_2));
        let mut info = FeedGenerationInfo::new(
            SubscriptionsSnapshot::default(),
            "en_NZ".to_string(),
            feed_items,
            publishers,
            signals,
            Vec::new(),
            Vec::new(),
        );
        assert_eq!(2, info.get_article_infos(&params()).len());

        let mut pick_p1 = |articles: &ArticleInfos| {
            articles
                .iter()
                .position(|(article, _)| article.publisher_id == PUBLISHER_1)
        };
        let picked = info.pick_and_consume(&mut pick_p1).expect("picked");
        assert_eq!(PUBLISHER_1, picked.publisher_id);

        // The picked article should no longer be available. (تعليق الأصل)
        let remaining = info.get_article_infos(&params());
        assert_eq!(1, remaining.len());
        assert_eq!(PUBLISHER_2, remaining[0].0.publisher_id);
        assert!(info.pick_and_consume(&mut pick_p1).is_none());
    }

    #[test]
    fn get_article_infos_skips_null() {
        let (locale, mut items, publishers, signals) = mock_fetched_data();
        items.push(None);
        assert_eq!(
            0,
            get_article_infos_for_testing(&locale, &items, &publishers, &signals, &params()).len()
        );
    }

    #[test]
    fn get_article_infos_skips_non_articles() {
        let (locale, mut items, publishers, signals) = mock_fetched_data();
        items.push(make_article_item("one"));
        items.push(make_article_item("two"));
        items.push(Some(FeedItem::Other));
        assert_eq!(
            2,
            get_article_infos_for_testing(&locale, &items, &publishers, &signals, &params()).len()
        );
    }

    #[test]
    fn get_article_infos_duplicates_excluded() {
        let (locale, mut items, publishers, signals) = mock_fetched_data();
        let item = make_article_item("one");
        items.push(item.clone());
        items.push(item);
        assert_eq!(
            1,
            get_article_infos_for_testing(&locale, &items, &publishers, &signals, &params()).len()
        );
    }

    #[test]
    fn get_article_infos_unknown_publishers_skipped() {
        let (locale, mut items, publishers, signals) = mock_fetched_data();
        items.push(make_article_item("one"));
        items.push(make_article_item("not-a-real-publisher"));
        assert_eq!(
            1,
            get_article_infos_for_testing(&locale, &items, &publishers, &signals, &params()).len()
        );
    }

    #[test]
    fn get_article_infos_disabled_articles_excluded() {
        let (locale, mut items, publishers, signals) = mock_fetched_data();
        items.push(make_article_item("disabled"));
        items.push(make_article_item("one"));
        assert_eq!(
            1,
            get_article_infos_for_testing(&locale, &items, &publishers, &signals, &params()).len()
        );
    }

    #[test]
    fn get_article_infos_uses_correct_signals() {
        let (locale, mut items, publishers, signals) = mock_fetched_data();
        items.push(make_article_item("disabled"));
        items.push(make_article_item("one"));
        items.push(make_article_item("two"));
        items.push(make_article_item("not-a-real-publisher"));

        let infos =
            get_article_infos_for_testing(&locale, &items, &publishers, &signals, &params());
        assert_eq!(2, infos.len());

        let (article0, weight0) = &infos[0];
        assert_eq!("one", article0.publisher_id);
        assert!(weight0.visited);
        assert!(weight0.subscribed);

        let (article1, weight1) = &infos[1];
        assert_eq!("two", article1.publisher_id);
        assert!(!weight1.visited);
        assert!(weight1.subscribed);
    }

    // من عندنا: حساب الوزن نفسه (الأصل لا يثبّت قيمته).
    #[test]
    fn weighting_combines_visits_subscription_and_pop_recency() {
        let (_locale, mut items, publishers, signals) = mock_fetched_data();
        let now = 1_700_000_000i64;
        items.push(Some(FeedItem::Article(FeedItemMetadata {
            publisher_id: PUBLISHER_1.to_string(),
            url: "https://one.com/fresh".to_string(),
            pop_score: 50.0,
            publish_time_unix_secs: now - 3600,
        })));
        let infos = get_article_infos_for_testing(
            "en_NZ",
            &items,
            &publishers,
            &signals,
            &FeedWeightingParams::with_feature_defaults(now),
        );
        // subscribed = 5/5 + 10/100 + 10/100 = 1.2 (قناتا en_NZ فقط)
        // visits = 0.2 + 0.8*0.8 = 0.84؛ pop = 2*(0.5+0.5)*0.5^(1/18)
        let expected = (0.84 + 1.2) * 2.0 * 0.5f64.powf(1.0 / 18.0);
        assert!((infos[0].1.weighting - expected).abs() < 1e-12);
    }
}
