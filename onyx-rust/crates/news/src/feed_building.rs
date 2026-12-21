// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! بناء خلاصة News صفحاتٍ وبطاقات — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/browser/feed_building.h`
//! - `components/brave_news/browser/feed_building.cc`
//!
//! باختبارات `feed_building_unittest.cc` منعكسة حالة
//! بحالة أسفل الملف (بيانات خلاصتها نفسها مبنية مباشرة
//! بدل JSON لأن تحليلها وحدة [`crate::combined_feed_parsing`]
//! المترجمة باختباراتها). بناء محلي من عناصر وناشرين
//! واشتراكات وصلت أصلًا؛ جلب أيٍّ منها من خادمنا
//! المقابل فعل خدمي لا يحدث هنا ولا عند Brave.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::RandomShuffle` و`base::Time::Now()` و
//!   `std::hash<std::string>` حدود مضيف في
//!   [`BuildFeedContext`]: خلط ووقت الآن ودالة hash
//!   يسلّمها المضيف؛ قيمة `feed.hash` بذلك تعتمد hash
//!   المضيف لا libstdc++ الأصل، وعقدها تغيّرها مع
//!   العناصر المعروضة بترتيبها.
//! - ملكية العناصر: الأصل يستقبل `const vector<Ptr>&`
//!   وينقل منها تاركًا مؤشرات فارغة ويعدّل بياناتها؛
//!   هنا `Vec<FeedItem>` بالملكية فلا عناصر فارغة بعد
//!   البناء عند المستدعي.
//! - فرز الفئات `std::sort` غير مستقر في الأصل فترتيب
//!   التعادل غير معرّف؛ هنا فرز مستقر حتمي. فرز
//!   المقالات/العروض `list::sort` مستقر في الأصل
//!   ويقابله فرز مستقر هنا.
//! - `history_hosts` مجموعة مضيفين محللين عند المضيف
//!   (`url.host()` حدّ [`crate::brave_news_mojom::Gurl`]).

use std::collections::HashSet;

use crate::brave_news_mojom::{
    Article, CardType, Channels, Deal, Feed, FeedItem, FeedPage, FeedPageItem, Publishers,
};
use crate::channels_controller::get_channels_from_publishers;
use crate::locales_helper::UserEnabled;
use crate::signal_calculator::PublisherType;
use crate::subscriptions_snapshot::SubscriptionsSnapshot;

// This controls the order to display "card" and content types on every
// platform. Each "page" of content is a repeat of
// `page_content_order + random_content_order`
// (تعليق الأصل حرفيًا؛ متجهاه العامان ثابتان هنا)
const G_PAGE_CONTENT_ORDER: [CardType; 14] = [
    CardType::Headline,
    CardType::Headline,
    CardType::HeadlinePaired,
    CardType::CategoryGroup,
    CardType::Headline,
    CardType::Headline,
    CardType::HeadlinePaired,
    CardType::HeadlinePaired,
    CardType::Headline,
    CardType::Headline,
    CardType::PublisherGroup,
    CardType::HeadlinePaired,
    CardType::Headline,
    CardType::Deals,
];

const G_RANDOM_CONTENT_ORDER: [CardType; 2] = [CardType::Headline, CardType::HeadlinePaired];

/// حدود مضيف بناء الخلاصة (انظر رأس الوحدة).
pub struct BuildFeedContext<'a> {
    /// `base::Time::Now()` بثواني Unix.
    pub now_unix_secs: i64,
    /// `base::RandomShuffle` على مؤشرات المطابقين.
    pub shuffle: &'a mut dyn FnMut(&mut Vec<usize>),
    /// `std::hash<std::string>` عند المضيف.
    pub hash_string: &'a dyn Fn(&str) -> u64,
}

fn from_article(article: Article) -> FeedItem {
    FeedItem::Article(article)
}

fn from_deal(deal: Deal) -> FeedItem {
    FeedItem::Deal(deal)
}

fn matches_deals_category(category_name: &str, deal: &Deal) -> bool {
    deal.offers_category == category_name
}

// Removes {count} items from a list and places them in a vector,
// optionally filtering via {predicate}. Wraps item in a FeedItem
// which, since it is a union type, must be created via {create}.
// (تعليق الأصل حرفيًا؛ القائمة هنا خانات Option بترتيبها)
fn take<T>(
    count: usize,
    articles: &mut [Option<T>],
    results: &mut Vec<FeedItem>,
    create: fn(T) -> FeedItem,
    predicate: &dyn Fn(&T) -> bool,
) -> bool {
    for slot in articles.iter_mut() {
        if results.len() >= count {
            break;
        }
        let should_take = slot.as_ref().is_some_and(predicate);
        if should_take {
            let item = slot.take().expect("checked present");
            results.push(create(item));
        }
    }
    results.len() == count
}

// Like Take<T> except selects randomly instead of in order.
// (تعليق الأصل حرفيًا)
fn take_random<T>(
    count: usize,
    articles: &mut [Option<T>],
    results: &mut Vec<FeedItem>,
    create: fn(T) -> FeedItem,
    predicate: &dyn Fn(&T) -> bool,
    shuffle: &mut dyn FnMut(&mut Vec<usize>),
) {
    let mut matching_indices: Vec<usize> = articles
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.as_ref().is_some_and(predicate))
        .map(|(index, _)| index)
        .collect();

    shuffle(&mut matching_indices);
    if matching_indices.len() > count {
        matching_indices.truncate(count);
    }
    for index in matching_indices {
        if let Some(item) = articles[index].take() {
            results.push(create(item));
        }
    }
}

// Decides which content to take for a specific item in the feed.
// Items approximately correspond to "cards" in the UI, although an item
// could be 2 cards (e.g. HEADLINE_PAIRED) or multiple
// articles (e.g. CATEGORY_GROUP). (تعليق الأصل حرفيًا)
#[allow(clippy::too_many_arguments)]
fn build_feed_page_item(
    articles: &mut [Option<Article>],
    deals: &mut [Option<Deal>],
    deal_category_name: &str,
    article_category_name: &str,
    is_random: bool,
    page_item: &mut FeedPageItem,
    context: &mut BuildFeedContext<'_>,
) {
    if is_random {
        // Additional difference for is_random is that we only consider items from
        // the last 48hrs. (تعليق الأصل حرفيًا)
        let time_limit = context.now_unix_secs - 2 * 24 * 3600;
        let match_is_recent = |article: &Article| article.data.publish_time_unix_secs >= time_limit;
        match page_item.card_type {
            CardType::Headline => {
                take_random(
                    1,
                    articles,
                    &mut page_item.items,
                    from_article,
                    &match_is_recent,
                    context.shuffle,
                );
            }
            CardType::HeadlinePaired => {
                take_random(
                    2,
                    articles,
                    &mut page_item.items,
                    from_article,
                    &match_is_recent,
                    context.shuffle,
                );
            }
            _ => {}
        }
    }
    // Not having enough articles is the only real reason to abandon a page.
    // (تعليق الأصل حرفيًا)
    match page_item.card_type {
        CardType::Headline => {
            take(1, articles, &mut page_item.items, from_article, &|_| true);
        }
        CardType::HeadlinePaired => {
            take(2, articles, &mut page_item.items, from_article, &|_| true);
        }
        CardType::CategoryGroup => {
            take(
                3,
                articles,
                &mut page_item.items,
                from_article,
                &|article: &Article| article.data.category_name == article_category_name,
            );
        }
        CardType::PublisherGroup => {
            // Choose the first publisher available (تعليق الأصل)
            let mut publisher_id = String::new();
            for article in articles.iter().flatten() {
                if article.data.publisher_id.is_empty() {
                    continue;
                }
                publisher_id = article.data.publisher_id.clone();
                break;
            }
            take(
                3,
                articles,
                &mut page_item.items,
                from_article,
                &|article: &Article| article.data.publisher_id == publisher_id,
            );
        }
        CardType::Deals => {
            take(3, deals, &mut page_item.items, from_deal, &|deal: &Deal| {
                matches_deals_category(deal_category_name, deal)
            });
            if page_item.items.len() < 3 {
                // Supplement with deals from other categories
                // (تعليق الأصل حرفيًا)
                let remaining_deals = deals.iter().filter(|slot| slot.is_some()).count();
                let supplemental_count = (3 - page_item.items.len()).min(remaining_deals);
                // أصل الأصل يمرر supplemental_count هدفًا
                // لحجم النتائج في Take لا عددًا إضافيًا؛
                // محفوظ كما هو (انظر اختبار العروض).
                take(
                    supplemental_count,
                    deals,
                    &mut page_item.items,
                    from_deal,
                    &|_| true,
                );
            }
        }
    }
}

/// يقابل `ShouldDisplayFeedItem` بترتيب فلاتره كما الأصل.
pub fn should_display_feed_item(
    feed_item: &FeedItem,
    publishers: &Publishers,
    channels: &Channels,
) -> bool {
    // Filter out articles from publishers we're ignoring
    // (تعليق الأصل حرفيًا)
    let data = feed_item.data();
    let Some(publisher) = publishers.get(&data.publisher_id) else {
        return false;
    };
    if publisher.user_enabled_status == UserEnabled::Disabled {
        return false;
    }

    // Direct publishers should be shown, even though they aren't in any locales,
    // and their enabled status is |NOT_MODIFIED|.
    // (تعليق الأصل حرفيًا)
    if publisher.publisher_type == PublisherType::DirectSource {
        return true;
    }

    if publisher.user_enabled_status == UserEnabled::NotModified {
        // If the publisher is NOT_MODIFIED then display it if any of the channels
        // it belongs to are subscribed to. (تعليق الأصل حرفيًا)
        for locale_info in &publisher.locales {
            for channel_id in &locale_info.channels {
                if let Some(channel) = channels.get(channel_id) {
                    if channel.subscribed_locales.contains(&locale_info.locale) {
                        return true;
                    }
                }
            }
        }

        // The publisher isn't in a subscribed channel, and the user hasn't
        // enabled it, so it must be hidden. (تعليق الأصل حرفيًا)
        return false;
    }

    // None of the filters match, we can display (تعليق الأصل)
    true
}

/// يقابل `BuildFeed` بخطواته وترتيبها كما الأصل.
pub fn build_feed(
    feed_items: Vec<FeedItem>,
    history_hosts: &HashSet<String>,
    publishers: &Publishers,
    feed: &mut Feed,
    subscriptions: &SubscriptionsSnapshot,
    context: &mut BuildFeedContext<'_>,
) -> bool {
    let channels = get_channels_from_publishers(publishers, subscriptions);

    let mut articles: Vec<Article> = Vec::new();
    let mut deals: Vec<Deal> = Vec::new();
    let mut seen_articles: HashSet<String> = HashSet::new();

    for mut item in feed_items {
        if !should_display_feed_item(&item, publishers, &channels) {
            continue;
        }
        let (url_spec, url_host, publisher_id) = {
            let data = item.data();
            (
                data.url.spec().to_string(),
                data.url.host(),
                data.publisher_id.clone(),
            )
        };
        if seen_articles.contains(&url_spec) {
            continue;
        }

        seen_articles.insert(url_spec.clone());
        // ShouldDisplayFeedItem should already have returned false
        // if publishers doesn't have this publisher_id.
        // (تعليق الأصل حرفيًا)
        let publisher = &publishers[&publisher_id];
        let data = match &mut item {
            FeedItem::Article(article) => &mut article.data,
            FeedItem::Deal(deal) => &mut deal.data,
        };
        // Verify publisher_name field, this is still required for android.
        // TODO(petemill): Have android use publisher_id field and lookup publisher
        // name from its publisher list, so that we can avoid sending this
        // repetitive data over IPC. (تعليقات الأصل حرفيًا)
        if data.publisher_name.is_empty() {
            data.publisher_name = publisher.publisher_name.clone();
        }
        // Adjust score to consider profile's browsing history
        // (تعليق الأصل حرفيًا)
        if history_hosts.contains(&url_host) {
            data.score -= 5.0;
        }

        // Adjust score to consider an explicit follow of the source, vs a
        // channel-based follow (تعليق الأصل حرفيًا)
        if publisher.user_enabled_status == UserEnabled::Enabled {
            data.score -= 10.0;
        }

        // Get hash at this point since we have a flat list, and our algorithm
        // will only change sorting which can be re-applied on the next
        // feed update. (تعليق الأصل حرفيًا)
        feed.hash = (context.hash_string)(&format!("{}{}", feed.hash, url_spec)).to_string();
        match item {
            FeedItem::Article(article) => articles.push(article),
            FeedItem::Deal(deal) => deals.push(deal),
        }
    }
    // Sort by score, ascending (تعليق الأصل حرفيًا)
    articles.sort_by(|a, b| {
        a.data
            .score
            .partial_cmp(&b.data.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    deals.sort_by(|a, b| {
        a.data
            .score
            .partial_cmp(&b.data.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    // Get unique categories present with article counts
    // (تعليق الأصل حرفيًا)
    let mut category_counts: std::collections::BTreeMap<String, i32> =
        std::collections::BTreeMap::new();
    for article in &articles {
        let category = &article.data.category_name;
        if !category.is_empty() && category != "Top News" {
            *category_counts.entry(category.clone()).or_insert(0) += 1;
        }
    }
    // Ordered by # of occurrences (تعليق الأصل حرفيًا)
    let mut category_names_by_priority: Vec<String> = category_counts
        .keys()
        .filter(|category| *category != "Top News")
        .cloned()
        .collect();
    category_names_by_priority.sort_by(|a, b| category_counts[a].cmp(&category_counts[b]));
    // Top News is always first category
    // TODO(petemill): handle translated version in non-english feeds
    // (تعليقا الأصل حرفيًا)
    category_names_by_priority.insert(0, "Top News".to_string());
    // Get unique deals categories present (تعليق الأصل حرفيًا)
    let mut deal_category_counts: std::collections::BTreeMap<String, i32> =
        std::collections::BTreeMap::new();
    for deal in &deals {
        let category = &deal.offers_category;
        if !category.is_empty() {
            *deal_category_counts.entry(category.clone()).or_insert(0) += 1;
        }
    }
    // Ordered by # of occurrences (تعليق الأصل حرفيًا)
    let mut deal_category_names_by_priority: Vec<String> =
        deal_category_counts.keys().cloned().collect();
    deal_category_names_by_priority
        .sort_by(|a, b| deal_category_counts[a].cmp(&deal_category_counts[b]));

    let mut articles: Vec<Option<Article>> = articles.into_iter().map(Some).collect();
    let mut deals: Vec<Option<Deal>> = deals.into_iter().map(Some).collect();

    // Get first headline (تعليق الأصل حرفيًا)
    let mut featured_article_index = articles.iter().position(|slot| {
        slot.as_ref()
            .is_some_and(|article| article.data.category_name == "Top News")
    });
    if featured_article_index.is_none() {
        // If there was no matching "news" article,
        // get the highest score article. (تعليق الأصل حرفيًا)
        featured_article_index = articles.iter().position(|slot| slot.is_some());
    }
    // When we have no articles, do not set a featured item
    // (تعليق الأصل حرفيًا)
    if let Some(index) = featured_article_index {
        if let Some(article) = articles[index].take() {
            feed.featured_item = Some(FeedItem::Article(article));
        }
    }

    // Generate as many pages of content as possible
    // Make the pages (تعليقا الأصل حرفيًا)
    let mut cur_page = 0;
    let max_pages = 4000;
    let mut category_index = 0usize;
    let mut deal_category_index = 0usize;
    loop {
        cur_page += 1;
        if cur_page > max_pages {
            break;
        }
        if articles.iter().all(|slot| slot.is_none()) {
            // No more pages of content (تعليق الأصل حرفيًا)
            break;
        }
        let deal_category_name = deal_category_names_by_priority
            .get(deal_category_index)
            .cloned()
            .unwrap_or_default();
        let article_category_name = category_names_by_priority
            .get(category_index)
            .cloned()
            .unwrap_or_default();
        let mut feed_page = FeedPage::default();
        for card_type in G_PAGE_CONTENT_ORDER {
            let mut feed_page_item = FeedPageItem {
                card_type,
                items: Vec::new(),
            };
            build_feed_page_item(
                &mut articles,
                &mut deals,
                &deal_category_name,
                &article_category_name,
                false,
                &mut feed_page_item,
                context,
            );
            feed_page.items.push(feed_page_item);
        }
        for card_type in G_RANDOM_CONTENT_ORDER {
            let mut feed_page_item = FeedPageItem {
                card_type,
                items: Vec::new(),
            };
            build_feed_page_item(
                &mut articles,
                &mut deals,
                &deal_category_name,
                &article_category_name,
                true,
                &mut feed_page_item,
                context,
            );
            feed_page.items.push(feed_page_item);
        }
        feed.pages.push(feed_page);
        if !deal_category_name.is_empty() {
            deal_category_index += 1;
        }
        if !article_category_name.is_empty() {
            category_index += 1;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_news_mojom::{FeedItemMetadata, Gurl, Image, LocaleInfo, Publisher};
    use std::collections::{BTreeMap, BTreeSet};

    fn create_locales(locales: &[&str], channels: &[&str]) -> Vec<LocaleInfo> {
        locales
            .iter()
            .map(|locale| LocaleInfo {
                locale: (*locale).to_string(),
                rank: 0,
                channels: channels.iter().map(|c| (*c).to_string()).collect(),
            })
            .collect()
    }

    fn populate_publishers() -> Publishers {
        let mut publisher_list = Publishers::new();
        for (id, name, category, is_enabled, locales, status) in [
            (
                "111",
                "First Publisher",
                "Top News",
                true,
                create_locales(&["en_US"], &["Top News", "Top Sources"]),
                UserEnabled::NotModified,
            ),
            (
                "222",
                "Second Publisher",
                "Top News",
                true,
                create_locales(&["en_US"], &["Top News", "Top Sources"]),
                UserEnabled::NotModified,
            ),
            (
                "333",
                "Third Publisher",
                "Top News",
                true,
                create_locales(&["en_US"], &["Top News"]),
                UserEnabled::NotModified,
            ),
            (
                "444",
                "Fourth Publisher",
                "f",
                false,
                create_locales(&[], &[]),
                UserEnabled::Enabled,
            ),
        ] {
            publisher_list.insert(
                id.to_string(),
                Publisher {
                    publisher_id: id.to_string(),
                    publisher_type: PublisherType::CombinedSource,
                    publisher_name: name.to_string(),
                    category_name: category.to_string(),
                    is_enabled,
                    locales,
                    feed_source: Gurl::new("https://example.com/feed.xml"),
                    site_url: Gurl::new("https://www.example.com"),
                    user_enabled_status: status,
                    ..Publisher::default()
                },
            );
        }
        publisher_list
    }

    fn article_item(
        category: &str,
        publish_time_unix_secs: i64,
        url: &str,
        title: &str,
        publisher_id: &str,
        publisher_name: &str,
        score: f64,
    ) -> FeedItem {
        FeedItem::Article(Article {
            data: FeedItemMetadata {
                category_name: category.to_string(),
                publish_time_unix_secs,
                title: title.to_string(),
                description: "Description".to_string(),
                url: Gurl::new(url),
                image: Image::PaddedImageUrl(Gurl::new("https://example.com/img.jpg.pad")),
                publisher_id: publisher_id.to_string(),
                publisher_name: publisher_name.to_string(),
                score,
                ..FeedItemMetadata::default()
            },
            is_discover: false,
        })
    }

    // عناصر GetFeedJson في الأصل بحقولها المؤثرة ودرجاتها.
    fn get_feed_items() -> Vec<FeedItem> {
        vec![
            article_item(
                "Technology",
                1_630_478_488,
                "https://www.example.com/an-article/",
                "Expecting Third",
                "222",
                "Digital Trends",
                13.931_609_898_106_95,
            ),
            article_item(
                "",
                1_598_942_488,
                "https://fourth.example.com/an-article/",
                "Expecting Fourth",
                "444",
                "Fourth Publisher",
                22.931_609_898_106_95,
            ),
            article_item(
                "Technology",
                1_630_478_672,
                "https://www.espn.com/soccer/blog-transfer-talk/story/4465789/live-transfer-deadline-day-will-real-madrid-land-psg-star-mbappe",
                "Expecting First",
                "111",
                "ESPN - Football",
                14.525_910_905_005_045,
            ),
            article_item(
                "Top News",
                1_630_478_458,
                "https://foreignpolicy.com/2021/09/01/africa-youth-protests-senegal-sudan-ghana-eswatini/",
                "Expecting Featured",
                "333",
                "Foreign Policy",
                13.967_995_924_321_92,
            ),
            article_item(
                "Top News",
                1_630_478_488,
                "https://www.digitaltrends.com/computing/logi-bolt-secure-wireless-connectivity/",
                "Expecting Second",
                "222",
                "Digital Trends",
                13.971_609_898_106_95,
            ),
        ]
    }

    fn subscriptions_top_sources() -> SubscriptionsSnapshot {
        SubscriptionsSnapshot::new(
            BTreeSet::new(),
            BTreeSet::new(),
            Vec::new(),
            BTreeMap::from([("en_US".to_string(), vec!["Top Sources".to_string()])]),
        )
    }

    fn reverse_shuffle(indices: &mut Vec<usize>) {
        indices.reverse();
    }

    fn test_hash(text: &str) -> u64 {
        text.bytes().fold(0u64, |acc, byte| {
            acc.wrapping_mul(31).wrapping_add(u64::from(byte))
        })
    }

    // BuildFeed في الأصل.
    #[test]
    fn build_feed_case() {
        let publisher_list = populate_publishers();
        let history_hosts = HashSet::from(["www.espn.com".to_string()]);
        let mut feed = Feed::default();

        assert!(build_feed(
            get_feed_items(),
            &history_hosts,
            &publisher_list,
            &mut feed,
            &subscriptions_top_sources(),
            &mut BuildFeedContext {
                now_unix_secs: 1_630_500_000,
                shuffle: &mut reverse_shuffle,
                hash_string: &test_hash,
            },
        ));
        assert_eq!(feed.pages.len(), 1);
        // Validate featured article is top news
        let featured = feed.featured_item.as_ref().expect("featured");
        assert!(featured.is_article());
        assert_eq!(
            featured.data().url.spec(),
            "https://www.digitaltrends.com/computing/logi-bolt-secure-wireless-connectivity/"
        );
        // Validate sorted by score descending (تعليق الأصل)
        assert!(feed.pages[0].items.len() >= 3);
        assert_eq!(feed.pages[0].items[0].items.len(), 1);
        assert_eq!(
            feed.pages[0].items[0].items[0].data().url,
            "https://www.espn.com/soccer/blog-transfer-talk/story/4465789/live-transfer-deadline-day-will-real-madrid-land-psg-star-mbappe"
        );
        // "444" publisher item should be ahead of others since although it has a
        // worse score, it is directly followed and so its score gets bumped to be
        // more highly ranked. (تعليق الأصل حرفيًا)
        assert_eq!(feed.pages[0].items[1].items.len(), 1);
        assert_eq!(
            feed.pages[0].items[1].items[0].data().url,
            "https://fourth.example.com/an-article/"
        );
        assert_eq!(feed.pages[0].items[2].items.len(), 1);
        assert_eq!(
            feed.pages[0].items[2].items[0].data().url,
            "https://www.example.com/an-article/"
        );
        let direct_follow_score = feed.pages[0].items[1].items[0].data().score;
        let channel_follow_score = feed.pages[0].items[2].items[0].data().score;
        // Lower score means higher ranked (تعليق الأصل)
        assert!(direct_follow_score < channel_follow_score);
        assert!(!feed.hash.is_empty());
    }

    // DirectFeedsShouldAlwaysBeDisplayed في الأصل.
    #[test]
    fn direct_feeds_should_always_be_displayed() {
        let channels = Channels::new();
        let mut publisher_list = populate_publishers();
        {
            let publisher = publisher_list.get_mut("111").expect("publisher");
            publisher.publisher_type = PublisherType::DirectSource;
            publisher.user_enabled_status = UserEnabled::NotModified;
        }
        let feed_item = article_item(
            "Technology",
            1_630_500_000,
            "https://example.com/article",
            "Title",
            "111",
            "Source",
            10.0,
        );
        assert!(should_display_feed_item(
            &feed_item,
            &publisher_list,
            &channels
        ));

        publisher_list.get_mut("111").expect("publisher").locales = Vec::new();
        assert!(should_display_feed_item(
            &feed_item,
            &publisher_list,
            &channels
        ));
    }

    // RemovesUserDisabledItems في الأصل.
    #[test]
    fn removes_user_disabled_items() {
        let mut publisher_list = populate_publishers();
        let publisher_id_to_hide = "333";
        {
            let publisher = publisher_list
                .get_mut(publisher_id_to_hide)
                .expect("publisher");
            publisher.is_enabled = true;
            publisher.user_enabled_status = UserEnabled::Disabled;
        }
        let feed_item = article_item(
            "Technology",
            1_630_500_000,
            "https://www.espn.com/soccer/blog-transfer-talk/story/4465789/live-transfer-deadline-day-will-real-madrid-land-psg-star-mbappe",
            "Expecting First",
            publisher_id_to_hide,
            "ESPN - Football",
            14.525_910_905_005_045,
        );
        assert!(!should_display_feed_item(
            &feed_item,
            &publisher_list,
            &Channels::new()
        ));
    }

    // IncludesUserEnabledItems في الأصل.
    #[test]
    fn includes_user_enabled_items() {
        let mut publisher_list = populate_publishers();
        let publisher_id_to_hide = "333";
        {
            let publisher = publisher_list
                .get_mut(publisher_id_to_hide)
                .expect("publisher");
            publisher.is_enabled = false;
            publisher.user_enabled_status = UserEnabled::Enabled;
        }
        let feed_item = article_item(
            "Technology",
            1_630_500_000,
            "https://www.espn.com/soccer/blog-transfer-talk/story/4465789/live-transfer-deadline-day-will-real-madrid-land-psg-star-mbappe",
            "Expecting First",
            publisher_id_to_hide,
            "ESPN - Football",
            14.525_910_905_005_045,
        );
        assert!(should_display_feed_item(
            &feed_item,
            &publisher_list,
            &Channels::new()
        ));
    }

    // ChannelIsUsed في الأصل بحالاته الخمس.
    #[test]
    fn channel_is_used() {
        let mut publisher_list = populate_publishers();
        let mut channels = Channels::new();
        channels.insert(
            "Top News".to_string(),
            crate::brave_news_mojom::Channel {
                channel_name: "Top News".to_string(),
                subscribed_locales: vec!["en_US".to_string()],
            },
        );
        let feed_item = article_item(
            "Technology",
            1_630_500_000,
            "https://example.com/article",
            "Title",
            "111",
            "Source",
            10.0,
        );

        // Publisher: NOT_MODIFIED, Channel: Subscribed, Should display.
        assert!(should_display_feed_item(
            &feed_item,
            &publisher_list,
            &channels
        ));

        // Publisher: NOT_MODIFIED, Channel: Not subscribed in any locale, Should not
        // display.
        channels
            .get_mut("Top News")
            .expect("channel")
            .subscribed_locales = Vec::new();
        assert!(!should_display_feed_item(
            &feed_item,
            &publisher_list,
            &channels
        ));

        // Publisher: ENABLED, Channel: Not subscribed, Should display.
        publisher_list
            .get_mut("111")
            .expect("publisher")
            .user_enabled_status = UserEnabled::Enabled;
        assert!(should_display_feed_item(
            &feed_item,
            &publisher_list,
            &channels
        ));

        // Publisher: Disabled, Channel: Not subscribed, Should not display.
        publisher_list
            .get_mut("111")
            .expect("publisher")
            .user_enabled_status = UserEnabled::Disabled;
        assert!(!should_display_feed_item(
            &feed_item,
            &publisher_list,
            &channels
        ));

        // Publisher: DISABLED, Channel: Subscribed in en_US, Should not display.
        channels
            .get_mut("Top News")
            .expect("channel")
            .subscribed_locales = vec!["en_US".to_string()];
        assert!(!should_display_feed_item(
            &feed_item,
            &publisher_list,
            &channels
        ));
    }

    // DuplicateItemsAreNotIncluded في الأصل.
    #[test]
    fn duplicate_items_are_not_included() {
        let publisher_list = populate_publishers();
        let history_hosts = HashSet::from(["www.espn.com".to_string()]);
        // Parse the feed items twice so we get two copies of everything.
        // (تعليق الأصل حرفيًا)
        let mut feed_items = get_feed_items();
        feed_items.extend(get_feed_items());
        let mut feed = Feed::default();

        assert!(build_feed(
            feed_items,
            &history_hosts,
            &publisher_list,
            &mut feed,
            &subscriptions_top_sources(),
            &mut BuildFeedContext {
                now_unix_secs: 1_630_500_000,
                shuffle: &mut reverse_shuffle,
                hash_string: &test_hash,
            },
        ));
        assert_eq!(feed.pages.len(), 1);
        // 14 items in `g_page_content_order` + 2 in `g_random_content_order`.
        assert_eq!(feed.pages[0].items.len(), 16);
    }
}
