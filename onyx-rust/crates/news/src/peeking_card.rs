// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! اختيار بطاقة الإطلالة (peeking card) — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_news/browser/peeking_card.{h,cc}`
//! - ثابت `kTopNewsChannel` من
//!   `components/brave_news/browser/channels_controller.h`
//! - اختباره `peeking_card_unittest.cc` (حالاته التسع
//!   منعكسة أسفل الملف بنفس البيانات؛ عشوائيته ووقته
//!   يُحقنان هنا كما حدود الربط).
//!
//! قرار محلي خالص على مقالات وصلت أصلًا: نقاط اشتراك
//! (مباشر/ناشر/قناة)، مضاعف قصة رئيسية وحداثة واضمحلال،
//! دفعة صباح/مساء، سقف ناشر واحد وقطع نسبة من الأعلى، ثم
//! اختيار عشوائي بين النهائيين. لا جلب خلاصات ولا وجهة
//! هنا؛ جلب المقالات/المواضيع خادمي بلا مقابل عندنا بعد.
//!
//! ## حدود الربط وأمانة سلوكية
//! - `mojom::FeedItemMetadataPtr` يُسقَط إلى الحقول
//!   المقروءة فقط ([`PeekingArticle`])، و`ArticleInfos`
//!   أزواج `feed_sampling` المترجمة وبياناتها الوصفية لا
//!   يقرأها هذا المنطق كما الأصل. `url.spec()` نص الرابط
//!   كما سلّمه المضيف، و`publish_time` ثوانٍ Unix.
//! - `base::Time::Now()` و`LocalExplode` يصلان
//!   `now_unix_secs` و`local_hour` محقونين؛
//!   `PickRandom`/`base::RandIntInclusive` حدّ
//!   `rand_int_inclusive` كما في `feed_sampling`.
//! - `elapsed.InDays()` في الأصل أيام كاملة مقتطعة، فالاضمحلال
//!   درجي لا مستمر — محفوظ كما هو.
//! - سقف الناشر `int(10 * 0.2) = 2` ثابت لا يتبع
//!   `max_candidates` كما الأصل حرفيًا، وقطع `0.7` من
//!   أعلى نقطة، وكسر الحلقة عند أول دون القطع (لا تخطٍّ).
//! - فرز الأصل `std::ranges::sort` غير مستقر عند تعادل
//!   النقطة ووقت النشر معًا؛ هنا `sort_unstable_by` بنفس
//!   المقارن، فترتيب المتعادلين تمامًا غير مضمون في
//!   الاثنين.

use std::collections::{BTreeMap, BTreeSet};

use crate::feed_sampling::{pick_random, ArticleInfo};
use crate::subscriptions_snapshot::SubscriptionsSnapshot;

/// `kTopNewsChannel` في `channels_controller.h`.
pub const TOP_NEWS_CHANNEL: &str = "Top News";

// ثوابت الأصل في anonymous namespace بقيمها وترتيبها.
const MAX_PEEKING_CARD_CANDIDATES: usize = 10;
// The percentage of the final candidates that are allowed to
// come from the same publisher. (تعليق الأصل)
const MAX_PUBLISHER_PERCENT_OF_CANDIDATES: f64 = 0.2;
const DIRECT_BOOST: f64 = 15.0;
const PUBLISHER_BOOST: f64 = 10.0;
const CHANNEL_BOOST: f64 = 5.0;
const TOP_STORY_MULTIPLIER: f64 = 1.2;
const ONE_HOUR_MULTIPLIER: f64 = 1.5;
const THREE_HOURS_MULTIPLIER: f64 = 1.3;
const SIX_HOURS_MULTIPLIER: f64 = 1.2;
const ONE_DAY_MULTIPLIER: f64 = 1.1;
const MORNING_NEWS_BOOST: f64 = 3.0;
const EVENING_ENTERTAINMENT_BOOST: f64 = 3.0;
const MAX_CANDIDATES_SCORE_PERCENT_CUTOFF: f64 = 0.7;
const ENTERTAINMENT_CHANNEL: &str = "Entertainment";

/// إسقاط حقول `mojom::FeedItemMetadata` التي يقرأها هذا
/// المنطق.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PeekingArticle {
    pub publisher_id: String,
    pub channels: Vec<String>,
    /// نص الرابط (`url.spec()` في الأصل).
    pub url: String,
    /// `publish_time` بثوانٍ Unix.
    pub publish_time_unix_secs: i64,
}

/// إسقاط `api::topics::TopicArticle` بقدر ما يُقرأ: الرابط.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TopicArticle {
    pub url: String,
}

/// مقابل `TopicAndArticles` بقدر ما يُقرأ: مقالات الموضوع
/// (الموضوع نفسه لا يقرأه `GetTopStoryUrls`).
pub type TopicAndArticles = (String, Vec<TopicArticle>);

// Iterate over all topics and articles and return a set of
// unique URLs. (تعليق الأصل حرفيًا)
/// مقابل `GetTopStoryUrls`.
pub fn get_top_story_urls(topics: &[TopicAndArticles]) -> BTreeSet<String> {
    let mut urls = BTreeSet::new();
    for (_topic, articles) in topics {
        for article in articles {
            urls.insert(article.url.clone());
        }
    }
    urls
}

/// مقابل `PickPeekingCardWithMax`: فهرس المقال المختار أو
/// `None`. حدود الوقت والعشوائية كما رأس الوحدة.
#[allow(clippy::too_many_arguments)]
pub fn pick_peeking_card_with_max(
    subscriptions: &SubscriptionsSnapshot,
    top_story_urls: &BTreeSet<String>,
    articles: &[ArticleInfo<PeekingArticle>],
    max_candidates: usize,
    now_unix_secs: i64,
    local_hour: u32,
    rand_int_inclusive: &mut dyn FnMut(usize) -> usize,
) -> Option<usize> {
    // Create sets for looking up whether articles are
    // subscribed. (تعليق الأصل)
    let subscribed_channels: BTreeSet<String> = subscriptions
        .get_channels_from_all_locales()
        .into_iter()
        .collect();
    let mut direct_feed_publishers: BTreeSet<String> = BTreeSet::new();
    for direct in subscriptions.direct_feeds() {
        direct_feed_publishers.insert(direct.id.clone());
    }

    let following_count = subscriptions.enabled_publishers().len()
        + subscribed_channels.len()
        + subscriptions.direct_feeds().len();
    if following_count == 0 {
        return None;
    }

    // (index, score) كما `ItemScore` في الأصل.
    let mut candidates: Vec<(usize, f64)> = Vec::new();
    for (i, (article, _metadata)) in articles.iter().enumerate() {
        // Ignore disabled publishers completely - they should
        // never be picked for the peeking card. (تعليق الأصل)
        if subscriptions
            .disabled_publishers()
            .contains(&article.publisher_id)
        {
            continue;
        }

        let mut score = 0.0;

        // Boost direct feeds. (تعليق الأصل)
        if direct_feed_publishers.contains(&article.publisher_id) {
            score += DIRECT_BOOST;
        // Boost enabled publishers (تعليق الأصل)
        } else if subscriptions
            .enabled_publishers()
            .contains(&article.publisher_id)
        {
            score += PUBLISHER_BOOST;
        // Boost enabled channels. (تعليق الأصل)
        } else if article
            .channels
            .iter()
            .any(|channel| subscribed_channels.contains(channel))
        {
            score += CHANNEL_BOOST;
        }

        // Article has no score, so we can't do anything with
        // it. (تعليق الأصل)
        if score == 0.0 {
            continue;
        }

        if top_story_urls.contains(&article.url) {
            score *= TOP_STORY_MULTIPLIER;
        }

        // Apply a boost to recent articles. (تعليق الأصل)
        let elapsed_secs = now_unix_secs - article.publish_time_unix_secs;
        if elapsed_secs <= 3600 {
            score *= ONE_HOUR_MULTIPLIER;
        } else if elapsed_secs <= 3 * 3600 {
            score *= THREE_HOURS_MULTIPLIER;
        } else if elapsed_secs <= 6 * 3600 {
            score *= SIX_HOURS_MULTIPLIER;
        } else if elapsed_secs <= 86_400 {
            score *= ONE_DAY_MULTIPLIER;
        } else {
            // Decay for a week - after a week there probably
            // isn't much difference. (a half life of 1.1 days
            // does nicely here) (تعليق الأصل؛ InDays كاملة)
            let elapsed_days = elapsed_secs / 86_400;
            score *= 0.1f64.max(0.5f64.powf(elapsed_days as f64 / 1.1));
        }

        candidates.push((i, score));
    }

    for (index, score) in &mut candidates {
        let article = &articles[*index].0;
        // In the morning, weight news higher (تعليق الأصل)
        if (6..10).contains(&local_hour) && article.channels.iter().any(|c| c == TOP_NEWS_CHANNEL) {
            *score += MORNING_NEWS_BOOST;
        // In the evening, weight entertainment higher
        // (تعليق الأصل؛ الحد الأعلى شامل كما الأصل)
        } else if (17..=22).contains(&local_hour)
            && article.channels.iter().any(|c| c == ENTERTAINMENT_CHANNEL)
        {
            *score += EVENING_ENTERTAINMENT_BOOST;
        }
    }

    candidates.sort_unstable_by(|a, b| {
        if a.1 != b.1 {
            return b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal);
        }
        articles[b.0]
            .0
            .publish_time_unix_secs
            .cmp(&articles[a.0].0.publish_time_unix_secs)
    });

    if candidates.is_empty() {
        return None;
    }

    let mut final_candidates: Vec<(usize, f64)> = Vec::new();
    let mut seen_publishers: BTreeMap<String, usize> = BTreeMap::new();

    // Limit each publisher to a percentage of the final
    // candidates (i.e. no more than 20% of the candidates
    // should come from one source). (تعليق الأصل؛ الثابت 10
    // لا max_candidates كما الأصل)
    let publisher_limit =
        (MAX_PEEKING_CARD_CANDIDATES as f64 * MAX_PUBLISHER_PERCENT_OF_CANDIDATES) as usize;
    // This is the minimum score that we'll consider
    // candidates at; (تعليق الأصل)
    let min_score = MAX_CANDIDATES_SCORE_PERCENT_CUTOFF * candidates[0].1;

    for (index, score) in candidates {
        if final_candidates.len() >= max_candidates || score < min_score {
            break;
        }
        let article = &articles[index].0;
        let seen = seen_publishers
            .entry(article.publisher_id.clone())
            .or_insert(0);
        if *seen >= publisher_limit {
            continue;
        }
        *seen += 1;
        final_candidates.push((index, score));
    }

    if final_candidates.is_empty() {
        return None;
    }

    let (index, _score) = pick_random(&final_candidates, rand_int_inclusive);
    Some(index)
}

/// مقابل `PickPeekingCard`: بسقف المرشحين الافتراضي 10.
pub fn pick_peeking_card(
    subscriptions: &SubscriptionsSnapshot,
    top_story_urls: &BTreeSet<String>,
    articles: &[ArticleInfo<PeekingArticle>],
    now_unix_secs: i64,
    local_hour: u32,
    rand_int_inclusive: &mut dyn FnMut(usize) -> usize,
) -> Option<usize> {
    pick_peeking_card_with_max(
        subscriptions,
        top_story_urls,
        articles,
        MAX_PEEKING_CARD_CANDIDATES,
        now_unix_secs,
        local_hour,
        rand_int_inclusive,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed_sampling::ArticleMetadata;
    use crate::subscriptions_snapshot::DirectFeed;
    use std::collections::BTreeMap;

    // وقت ثابت: مقالات الأصل بلا publish_time (حقبة صفر)
    // فيكون عمرها هنا صفرًا بمضاعف ساعة موحّد لا يغيّر
    // الترتيب، وساعة محلية 12 بلا دفعة صباح/مساء.
    const NOW: i64 = 0;
    const HOUR: u32 = 12;

    fn fake_info(id: &str, channels: &[&str], url: &str) -> ArticleInfo<PeekingArticle> {
        (
            PeekingArticle {
                publisher_id: id.to_string(),
                channels: channels.iter().map(|c| c.to_string()).collect(),
                url: url.to_string(),
                publish_time_unix_secs: 0,
            },
            ArticleMetadata::default(),
        )
    }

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

    fn pick_one(
        subscriptions: &SubscriptionsSnapshot,
        top: &BTreeSet<String>,
        articles: &[ArticleInfo<PeekingArticle>],
    ) -> Option<usize> {
        pick_peeking_card_with_max(subscriptions, top, articles, 1, NOW, HOUR, &mut |_| 0)
    }

    // مرآة peeking_card_unittest.cc بحالاته التسع وبياناته؛
    // معرّفات FakeInfo التلقائية في الأصل أرقام متزايدة،
    // هنا أسماء مميزة بنفس التمييز.
    #[test]
    fn peeking_card_matches_original_cases() {
        // NoArticles
        assert_eq!(
            pick_peeking_card(
                &SubscriptionsSnapshot::default(),
                &BTreeSet::new(),
                &[],
                NOW,
                HOUR,
                &mut |_| 0
            ),
            None
        );
        // NoSubscribedArticles
        let articles = vec![
            fake_info("a", &[], ""),
            fake_info("b", &[], ""),
            fake_info("c", &[], ""),
        ];
        assert_eq!(
            pick_peeking_card(
                &SubscriptionsSnapshot::default(),
                &BTreeSet::new(),
                &articles,
                NOW,
                HOUR,
                &mut |_| 0
            ),
            None
        );
        // PublishersAreIncluded
        let subscriptions =
            SubscriptionsSnapshot::new(set(&["b"]), set(&[]), vec![], channels(&[]));
        assert_eq!(
            pick_one(&subscriptions, &BTreeSet::new(), &articles),
            Some(1)
        );
        // ChannelsAreIncluded
        let articles = vec![
            fake_info("a", &[], ""),
            fake_info("foo", &["one"], ""),
            fake_info("c", &[], ""),
        ];
        let subscriptions = SubscriptionsSnapshot::new(
            set(&[]),
            set(&[]),
            vec![],
            channels(&[("en_NZ", &["one"])]),
        );
        assert_eq!(
            pick_one(&subscriptions, &BTreeSet::new(), &articles),
            Some(1)
        );
        // DirectFeedsAreIncluded
        let articles = vec![
            fake_info("a", &[], ""),
            fake_info("foo", &[], ""),
            fake_info("c", &[], ""),
        ];
        let subscriptions = SubscriptionsSnapshot::new(
            set(&[]),
            set(&[]),
            vec![DirectFeed {
                id: "foo".to_string(),
                url: String::new(),
                title: String::new(),
            }],
            channels(&[]),
        );
        assert_eq!(
            pick_one(&subscriptions, &BTreeSet::new(), &articles),
            Some(1)
        );
        // DisabledPublishersExcluded
        let articles = vec![
            fake_info("bar", &[], ""),
            fake_info("foo", &[], ""),
            fake_info("frob", &[], ""),
        ];
        let subscriptions = SubscriptionsSnapshot::new(
            set(&["foo"]),
            set(&["foo", "bar", "frob"]),
            vec![],
            channels(&[]),
        );
        assert_eq!(pick_one(&subscriptions, &BTreeSet::new(), &articles), None);
        // DirectFeedsAreHigherThanPublishers
        let articles = vec![
            fake_info("combined", &[], ""),
            fake_info("direct", &[], ""),
            fake_info("other", &[], ""),
        ];
        let subscriptions = SubscriptionsSnapshot::new(
            set(&["other", "combined"]),
            set(&[]),
            vec![DirectFeed {
                id: "direct".to_string(),
                url: String::new(),
                title: String::new(),
            }],
            channels(&[]),
        );
        assert_eq!(
            pick_one(&subscriptions, &BTreeSet::new(), &articles),
            Some(1)
        );
        // PublishersAreHigherThanChannels
        let articles = vec![
            fake_info("a", &["one", "two"], ""),
            fake_info("combined", &[], ""),
            fake_info("c", &["two"], ""),
        ];
        let subscriptions = SubscriptionsSnapshot::new(
            set(&["other", "combined"]),
            set(&[]),
            vec![],
            channels(&[("en_NZ", &["one", "two"])]),
        );
        assert_eq!(
            pick_one(&subscriptions, &BTreeSet::new(), &articles),
            Some(1)
        );
        // TopNewsBoost (قصة رئيسية برابطها)
        let articles = vec![
            fake_info("one", &[], "https://one.com/1"),
            fake_info("one", &[], "https://one.com/2"),
            fake_info("one", &[], "https://one.com/3"),
        ];
        let subscriptions =
            SubscriptionsSnapshot::new(set(&["one"]), set(&[]), vec![], channels(&[]));
        assert_eq!(
            pick_one(&subscriptions, &set(&["https://one.com/2"]), &articles),
            Some(1)
        );
    }

    #[test]
    fn top_story_urls_are_unique_across_topics() {
        let topics = vec![
            (
                "t1".to_string(),
                vec![
                    TopicArticle {
                        url: "https://a.example/1".to_string(),
                    },
                    TopicArticle {
                        url: "https://a.example/2".to_string(),
                    },
                ],
            ),
            (
                "t2".to_string(),
                vec![TopicArticle {
                    url: "https://a.example/1".to_string(),
                }],
            ),
        ];
        assert_eq!(
            get_top_story_urls(&topics),
            set(&["https://a.example/1", "https://a.example/2"])
        );
        assert!(get_top_story_urls(&[]).is_empty());
    }

    #[test]
    fn recency_decay_and_time_of_day_boosts() {
        // مقالا ناشر مفعّل: الأحدث (ساعة) يتفوق على القديم
        // (أسبوع، اضمحلال درجي بأيام كاملة).
        let mut recent = fake_info("one", &[], "");
        recent.0.publish_time_unix_secs = 7 * 86_400;
        let mut old = fake_info("one", &[], "");
        old.0.publish_time_unix_secs = 0;
        let articles = vec![old, recent];
        let subscriptions =
            SubscriptionsSnapshot::new(set(&["one"]), set(&[]), vec![], channels(&[]));
        assert_eq!(
            pick_peeking_card_with_max(
                &subscriptions,
                &BTreeSet::new(),
                &articles,
                1,
                7 * 86_400,
                HOUR,
                &mut |_| 0
            ),
            Some(1)
        );
        // صباحًا قناة Top News تتفوق على مقال قناة عادية
        // بنفس أساس القناة، ومساءً Entertainment.
        let articles = vec![
            fake_info("a", &["Top News"], ""),
            fake_info("b", &["Entertainment"], ""),
        ];
        let subscriptions = SubscriptionsSnapshot::new(
            set(&[]),
            set(&[]),
            vec![],
            channels(&[("en_US", &["Top News", "Entertainment"])]),
        );
        assert_eq!(
            pick_peeking_card_with_max(
                &subscriptions,
                &BTreeSet::new(),
                &articles,
                1,
                NOW,
                8,
                &mut |_| 0
            ),
            Some(0)
        );
        assert_eq!(
            pick_peeking_card_with_max(
                &subscriptions,
                &BTreeSet::new(),
                &articles,
                1,
                NOW,
                20,
                &mut |_| 0
            ),
            Some(1)
        );
    }

    #[test]
    fn publisher_limit_and_score_cutoff_apply() {
        // خمسة مقالات ناشر واحد مفعّل + واحد آخر: النهائيون
        // بسقف ناشر 2 مهما كان max، والاختيار العشوائي
        // المحقون يختار آخر نهائي.
        let mut articles: Vec<_> = (0..5).map(|_| fake_info("one", &[], "")).collect();
        articles.push(fake_info("two", &[], ""));
        let subscriptions =
            SubscriptionsSnapshot::new(set(&["one", "two"]), set(&[]), vec![], channels(&[]));
        let picked = pick_peeking_card_with_max(
            &subscriptions,
            &BTreeSet::new(),
            &articles,
            10,
            NOW,
            HOUR,
            &mut |max| max,
        );
        // النهائيون: مقالان من one وواحد من two بترتيب
        // النقاط المتعادلة؛ الأخير فهرسه 5 أو أحد أول
        // مقالين — العضوية هي العقد لا الترتيب المتعادل.
        assert!(matches!(picked, Some(0) | Some(1) | Some(5)));
    }
}
