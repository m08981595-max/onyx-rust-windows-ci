// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تحليل الخلاصة المدمجة إلى عناصر News — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/browser/combined_feed_parsing.h`
//! - `components/brave_news/browser/combined_feed_parsing.cc`
//!
//! وحقول `api/combined_feed.idl` كما هي، باختبارات
//! `combined_feed_parsing_unittest.cc` منعكسة حالة بحالة
//! أسفل الملف. تحليل محلي لقيمة وصلت أصلًا؛ جلب الخلاصة
//! من خادمنا المقابل فعل خدمي لا يحدث هنا ولا عند Brave.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `api::combined_feed::Item::FromValue` المولّد من IDL
//!   يقابله فكّ الحقول هنا بمساعدات
//!   [`crate::brave_news_mojom`]؛ نص رسالة الخطأ حدّ
//!   موثق هناك، والعقد نجاح/فشل كل عنصر وتخطيه.
//! - `base::FeatureList::IsEnabled(kBraveNewsFeedUpdate)`
//!   و`base::Time::Now()` ووصف الوقت النسبي المترجم
//!   (`ui::TimeFormat` ‏FORMAT_ELAPSED/LENGTH_LONG) حدود
//!   مضيف في [`CombinedFeedParseContext`]: قيمة feature
//!   ووقت الآن ودالة وصف يسلّمها المضيف؛ لا لغة واجهة
//!   مخترعة هنا.
//! - `base::Time::FromUTCString` يقابله
//!   [`parse_utc_string`] بصيغة IDL المعلنة
//!   `YYYY-MM-DD HH:MM:SS` (وقبول `T` فاصلًا وكسور
//!   ثانية)؛ صيغ Chromium الأخرى الممكنة خارج هذا
//!   الحدّ وتُعامل كوقت فاسد كما فرع الأصل.
//! - `GURL` حدّه في [`crate::brave_news_mojom::Gurl`].

use crate::brave_news_mojom::{
    idl_dict, idl_optional_double, idl_optional_string, idl_optional_string_list,
    idl_required_string, Article, Deal, FeedItem, FeedItemMetadata, Gurl, Image, Value,
};
use crate::channel_migrator::get_migrated_channel;

/// حدود مضيف تحليل الخلاصة (انظر رأس الوحدة).
pub struct CombinedFeedParseContext<'a> {
    /// `IsEnabled(kBraveNewsFeedUpdate)` عند المضيف.
    pub feed_update_enabled: bool,
    /// `base::Time::Now()` بثواني Unix.
    pub now_unix_secs: i64,
    /// وصف الوقت النسبي المترجم لفارق ثوانٍ (الآن − النشر).
    pub relative_time_description: &'a dyn Fn(i64) -> String,
}

/// حقول `api::combined_feed::Item` من IDL بترتيبها.
struct CombinedFeedItem {
    url: String,
    padded_img: String,
    publisher_id: String,
    category: String,
    channels: Option<Vec<String>>,
    title: String,
    description: String,
    publisher_name: String,
    score: Option<f64>,
    pop_score: Option<f64>,
    publish_time: String,
    content_type: String,
    #[allow(dead_code)]
    creative_instance_id: Option<String>,
    offers_category: Option<String>,
}

fn combined_feed_item_from_value(value: &Value) -> Result<CombinedFeedItem, String> {
    let dict = idl_dict(value)?;
    Ok(CombinedFeedItem {
        url: idl_required_string(dict, "url")?,
        padded_img: idl_required_string(dict, "padded_img")?,
        publisher_id: idl_required_string(dict, "publisher_id")?,
        category: idl_required_string(dict, "category")?,
        channels: idl_optional_string_list(dict, "channels")?,
        title: idl_required_string(dict, "title")?,
        description: idl_required_string(dict, "description")?,
        publisher_name: idl_required_string(dict, "publisher_name")?,
        score: idl_optional_double(dict, "score")?,
        pop_score: idl_optional_double(dict, "pop_score")?,
        publish_time: idl_required_string(dict, "publish_time")?,
        content_type: idl_required_string(dict, "content_type")?,
        creative_instance_id: idl_optional_string(dict, "creative_instance_id")?,
        offers_category: idl_optional_string(dict, "offers_category")?,
    })
}

/// مقابل `base::Time::FromUTCString` بحدّ الصيغة الموثق
/// في رأس الوحدة؛ يرجع ثواني Unix.
pub fn parse_utc_string(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    let digit = |index: usize| -> Option<i64> {
        bytes
            .get(index)
            .filter(|byte| byte.is_ascii_digit())
            .map(|byte| i64::from(byte - b'0'))
    };
    let pair = |index: usize| -> Option<i64> { Some(digit(index)? * 10 + digit(index + 1)?) };
    let year = pair(0)? * 100 + pair(2)?;
    if bytes[4] != b'-' || bytes[7] != b'-' || !matches!(bytes[10], b' ' | b'T') {
        return None;
    }
    if bytes[13] != b':' || bytes[16] != b':' {
        return None;
    }
    // كسر ثانية اختياري بعد الثواني، وغيره رفض.
    if bytes.len() > 19
        && (bytes[19] != b'.' || !bytes[20..].iter().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    let month = pair(5)?;
    let day = pair(8)?;
    let hour = pair(11)?;
    let minute = pair(14)?;
    let second = pair(17)?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    // أيام من مدني (خوارزمية Howard Hinnant) بلا مكتبة وقت.
    let adjusted_year = if month <= 2 { year - 1 } else { year };
    let era = if adjusted_year >= 0 {
        adjusted_year
    } else {
        adjusted_year - 399
    } / 400;
    let year_of_era = adjusted_year - era * 400;
    let month_prime = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    // تحقق يوم الشهر الفعلي بإعادة التحويل العكسي للشهر/اليوم.
    if day > days_in_month(year, month) {
        return None;
    }
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn parse_feed_item(
    value: &Value,
    context: &CombinedFeedParseContext<'_>,
) -> Result<FeedItem, String> {
    let feed_item = combined_feed_item_from_value(value)
        .map_err(|error| format!("Failed to parse feed item. {error}"))?;

    let url = Gurl::new(&feed_item.url);
    if url.is_empty() || !url.has_host() {
        return Err(format!(
            "Found feed item with an invalid url value. title={}, url={}",
            feed_item.title, feed_item.url
        ));
    }

    if !url.scheme_is_http_or_https() {
        return Err(format!(
            "Item url was not HTTP or HTTPS: url={}",
            url.spec()
        ));
    }

    // FeedV2 supports articles with no images, such as the ones from Brave Blog.
    if !context.feed_update_enabled && feed_item.padded_img.is_empty() {
        return Err(format!(
            "Found feed item with missing image. url={}",
            feed_item.url
        ));
    }

    if feed_item.publisher_id.is_empty() {
        return Err(format!(
            "Found feed item with missing publisher id. url={}",
            feed_item.url
        ));
    }

    if feed_item.title.is_empty() {
        return Err(format!(
            "Found feed item with missing title. url={}",
            feed_item.url
        ));
    }

    // غياب score تحذير فقط في الأصل (حقل اختياري).

    let mut metadata = FeedItemMetadata {
        category_name: get_migrated_channel(&feed_item.category),
        channels: feed_item
            .channels
            .as_ref()
            .map(|channels| {
                channels
                    .iter()
                    .map(|channel| get_migrated_channel(channel))
                    .collect()
            })
            .unwrap_or_default(),
        title: feed_item.title.clone(),
        description: feed_item.description.clone(),
        publisher_id: feed_item.publisher_id.clone(),
        publisher_name: feed_item.publisher_name.clone(),
        image: Image::PaddedImageUrl(Gurl::new(&feed_item.padded_img)),
        url,
        // Further weight according to history (تعليق الأصل)
        score: feed_item.score.unwrap_or(20.0),
        pop_score: feed_item.pop_score.unwrap_or(0.0),
        ..FeedItemMetadata::default()
    };

    // Extract time (تعليق الأصل)
    if let Some(publish_time) = parse_utc_string(&feed_item.publish_time) {
        metadata.publish_time_unix_secs = publish_time;
        // Successful, get language-specific relative time
        // (تعليق الأصل؛ الوصف نفسه حدّ مضيف مترجم)
        let relative_time_delta = context.now_unix_secs - publish_time;
        metadata.relative_time_description =
            (context.relative_time_description)(relative_time_delta);
    }
    // وقت فاسد: سجل فقط في الأصل ويبقى الحقلان افتراضيين.

    // Detect type (تعليق الأصل)
    if feed_item.content_type == "product" {
        let mut item = Deal {
            data: metadata,
            ..Deal::default()
        };
        if let Some(offers_category) = &feed_item.offers_category {
            item.offers_category = offers_category.clone();
        }
        return Ok(FeedItem::Deal(item));
    } else if feed_item.content_type == "article" {
        return Ok(FeedItem::Article(Article {
            data: metadata,
            is_discover: false,
        }));
    }

    // An unknown content_type could be something introduced for future use.
    Err(format!(
        "Feed item of unknown content type. content_type={}",
        feed_item.content_type
    ))
}

// Convert from the "combined feed" hosted remotely to Brave News mojom items.
// (تعليق الأصل حرفيًا؛ الاستضافة عندنا مقابلها خدمتنا)
/// يقابل `ParseFeedItems`: غير القائمة قائمة فارغة، وكل
/// عنصر فاشل يُتخطى كما الأصل.
pub fn parse_feed_items(value: &Value, context: &CombinedFeedParseContext<'_>) -> Vec<FeedItem> {
    let mut items = Vec::new();
    if !value.is_list() {
        return items;
    }
    for feed_item in value.get_list() {
        if let Ok(item) = parse_feed_item(feed_item, context) {
            items.push(item);
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_news_mojom::DictValue;

    fn context() -> CombinedFeedParseContext<'static> {
        CombinedFeedParseContext {
            feed_update_enabled: false,
            now_unix_secs: 1_667_000_000,
            relative_time_description: &|delta| format!("{delta}s ago"),
        }
    }

    fn get_item(url: &str) -> Value {
        let mut item = DictValue::new();
        item.set("content_type", Value::String("article".to_string()));
        item.set("url", Value::String(url.to_string()));
        item.set(
            "padded_img",
            Value::String("https://example.com/img.jpg.pad".to_string()),
        );
        item.set("publisher_id", Value::String("Id1".to_string()));
        item.set("publisher_name", Value::String("Publisher1".to_string()));
        item.set("title", Value::String("Title".to_string()));
        item.set("description", Value::String("Description".to_string()));
        item.set("category", Value::String("Category1".to_string()));
        item.set("score", Value::Double(1.0));
        item.set(
            "publish_time",
            Value::String("2022-11-07 09:00:09".to_string()),
        );
        Value::Dict(item)
    }

    // Success في الأصل.
    #[test]
    fn success() {
        let json_value = Value::List(vec![get_item("https://www.hello.com")]);
        let feed_items = parse_feed_items(&json_value, &context());
        assert_eq!(feed_items.len(), 1);
        let data = feed_items[0].data();
        assert_eq!(data.title, "Title");
        assert_eq!(data.score, 1.0);
        assert_eq!(data.pop_score, 0.0);
        assert_eq!(data.publish_time_unix_secs, 1_667_811_609);
        assert!(!data.relative_time_description.is_empty());
    }

    // GetItemWithChannels في الأصل.
    #[test]
    fn get_item_with_channels() {
        let Value::Dict(mut item) = get_item("https://www.hello.com") else {
            panic!("dict");
        };
        item.set(
            "channels",
            Value::List(vec![
                Value::String("One".to_string()),
                Value::String("Two".to_string()),
                Value::String("Three".to_string()),
            ]),
        );
        let json_value = Value::List(vec![Value::Dict(item)]);
        let feed_items = parse_feed_items(&json_value, &context());
        assert_eq!(feed_items.len(), 1);
        assert!(feed_items[0].is_article());
        let channels = &feed_items[0].data().channels;
        assert_eq!(channels.len(), 3);
        assert!(channels.iter().any(|channel| channel == "One"));
        assert!(channels.iter().any(|channel| channel == "Two"));
        assert!(channels.iter().any(|channel| channel == "Three"));
    }

    // FailBadProtocol في الأصل: chrome: غير مسموح.
    #[test]
    fn fail_bad_protocol() {
        let json_value = Value::List(vec![get_item("chrome://settings")]);
        let feed_items = parse_feed_items(&json_value, &context());
        assert_eq!(feed_items.len(), 0);
    }

    // فروع رفض الأصل الباقية من عندنا على منطقه كما هو:
    // صورة مفقودة بلا FeedV2 وتُقبل معه، ناشر/عنوان
    // فارغ، نوع مجهول، score غائب يأخذ 20، منتج يصير
    // Deal بفئته، وغير القائمة فارغ.
    #[test]
    fn rejection_branches_and_defaults() {
        let mut no_image = get_item("https://www.hello.com");
        if let Value::Dict(dict) = &mut no_image {
            dict.set("padded_img", Value::String(String::new()));
        }
        let list = Value::List(vec![no_image.clone()]);
        assert!(parse_feed_items(&list, &context()).is_empty());
        let feed_v2 = CombinedFeedParseContext {
            feed_update_enabled: true,
            ..context()
        };
        assert_eq!(parse_feed_items(&list, &feed_v2).len(), 1);

        for (key, value) in [
            ("publisher_id", Value::String(String::new())),
            ("title", Value::String(String::new())),
            ("content_type", Value::String("video".to_string())),
        ] {
            let mut item = get_item("https://www.hello.com");
            if let Value::Dict(dict) = &mut item {
                dict.set(key, value);
            }
            assert!(
                parse_feed_items(&Value::List(vec![item]), &context()).is_empty(),
                "{key}"
            );
        }

        let mut product = get_item("https://www.hello.com");
        if let Value::Dict(dict) = &mut product {
            dict.set("content_type", Value::String("product".to_string()));
            dict.set("offers_category", Value::String("Tech".to_string()));
            dict.0.retain(|(name, _)| name != "score");
        }
        let items = parse_feed_items(&Value::List(vec![product]), &context());
        assert_eq!(items.len(), 1);
        match &items[0] {
            FeedItem::Deal(deal) => {
                assert_eq!(deal.offers_category, "Tech");
                assert_eq!(deal.data.score, 20.0);
            }
            FeedItem::Article(_) => panic!("deal expected"),
        }

        assert!(parse_feed_items(&Value::String("nope".to_string()), &context()).is_empty());
        assert_eq!(parse_utc_string("2022-02-29 00:00:00"), None);
        assert_eq!(parse_utc_string("2024-02-29 00:00:00"), Some(1_709_164_800));
        assert_eq!(parse_utc_string("garbage"), None);
    }
}
