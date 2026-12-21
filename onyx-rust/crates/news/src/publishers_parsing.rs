// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تحليل قوائم ناشري News — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/browser/publishers_parsing.h`
//! - `components/brave_news/browser/publishers_parsing.cc`
//!
//! وحقول `api/publisher.idl` كما هي، باختبارات
//! `publishers_parsing_unittest.cc` منعكسة حالة بحالة
//! أسفل الملف. تحليل محلي لقيمة وصلت أصلًا؛ جلب قائمة
//! الناشرين من خادمنا المقابل فعل خدمي لا يحدث هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `api::feed::Publisher::FromValue` المولّد من IDL
//!   يقابله فكّ الحقول هنا؛ أي ناشر فاسد يُبطل القائمة
//!   كلها (`nullopt`) كما الأصل، بينما رابط موقع فاسد
//!   يتخطى ناشره فقط — اختلاف الأصل نفسه محفوظ.
//! - `GURL` حدّه في [`crate::brave_news_mojom::Gurl`]؛
//!   `feed_source`/favicon/cover غير الصالحة تبقى
//!   فارغة/غائبة كما الأصل.

use std::collections::HashSet;

use crate::brave_news_mojom::{
    idl_dict, idl_optional_bool, idl_optional_long, idl_optional_string, idl_required_string,
    idl_string_list, Gurl, LocaleInfo, Publisher, Publishers, Value,
};
use crate::channel_migrator::get_migrated_channel;
use crate::locales_helper::UserEnabled;
use crate::signal_calculator::PublisherType;
use crate::subscriptions_snapshot::DirectFeed;

/// حقول `api::feed::Locale` من IDL.
struct ApiLocale {
    locale: String,
    channels: Vec<String>,
    rank: Option<i32>,
}

/// حقول `api::feed::Publisher` من IDL بترتيبها.
struct ApiPublisher {
    enabled: Option<bool>,
    publisher_name: String,
    category: String,
    site_url: String,
    feed_url: String,
    favicon_url: Option<String>,
    cover_url: Option<String>,
    background_color: Option<String>,
    publisher_id: String,
    locales: Option<Vec<ApiLocale>>,
}

fn api_publisher_from_value(value: &Value) -> Result<ApiPublisher, String> {
    let dict = idl_dict(value)?;
    let locales = match dict.find("locales") {
        None | Some(Value::Null) => None,
        Some(Value::List(items)) => Some(
            items
                .iter()
                .map(|item| {
                    let locale_dict = idl_dict(item)?;
                    Ok(ApiLocale {
                        locale: idl_required_string(locale_dict, "locale")?,
                        channels: match locale_dict.find("channels") {
                            Some(channels) => idl_string_list(channels, "channels")?,
                            None => {
                                return Err(
                                    "Missing or invalid required field: channels".to_string()
                                )
                            }
                        },
                        rank: idl_optional_long(locale_dict, "rank")?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?,
        ),
        _ => return Err("Invalid optional field: locales".to_string()),
    };
    Ok(ApiPublisher {
        enabled: idl_optional_bool(dict, "enabled")?,
        publisher_name: idl_required_string(dict, "publisher_name")?,
        category: idl_required_string(dict, "category")?,
        site_url: idl_required_string(dict, "site_url")?,
        feed_url: idl_required_string(dict, "feed_url")?,
        favicon_url: idl_optional_string(dict, "favicon_url")?,
        cover_url: idl_optional_string(dict, "cover_url")?,
        background_color: idl_optional_string(dict, "background_color")?,
        publisher_id: idl_required_string(dict, "publisher_id")?,
        locales,
    })
}

/// يقابل `ParseCombinedPublisherList`.
pub fn parse_combined_publisher_list(value: &Value) -> Option<Publishers> {
    if !value.is_list() {
        return None;
    }

    let mut result = Publishers::new();

    for publisher_value in value.get_list() {
        let entry = api_publisher_from_value(publisher_value).ok()?;

        let site_url = if entry.site_url.starts_with("https://") {
            Gurl::new(&entry.site_url)
        } else {
            Gurl::new(&format!("https://{}", entry.site_url))
        };

        if !site_url.is_valid() {
            continue;
        }

        let mut publisher = Publisher {
            site_url,
            publisher_id: entry.publisher_id.clone(),
            publisher_type: PublisherType::CombinedSource,
            publisher_name: entry.publisher_name.clone(),
            category_name: entry.category.clone(),
            is_enabled: entry.enabled.unwrap_or(true),
            ..Publisher::default()
        };
        let feed_source = Gurl::new(&entry.feed_url);
        if feed_source.is_valid() {
            publisher.feed_source = feed_source;
        }

        if let Some(locales) = &entry.locales {
            for locale in locales {
                let mut locale_info = LocaleInfo {
                    locale: locale.locale.clone(),
                    rank: locale.rank.unwrap_or(0) as u32,
                    channels: Vec::new(),
                };

                // With migrations, it's possible we'll end up with duplicate channels,
                // so filter them out with a set. (تعليق الأصل حرفيًا)
                let mut seen: HashSet<String> = HashSet::new();
                for channel in &locale.channels {
                    let transformed = get_migrated_channel(channel);
                    if seen.contains(&transformed) {
                        continue;
                    }
                    seen.insert(transformed.clone());
                    locale_info.channels.push(transformed);
                }

                publisher.locales.push(locale_info);
            }
        }

        if let Some(favicon_url) = &entry.favicon_url {
            let favicon_url = Gurl::new(favicon_url);
            if favicon_url.is_valid() {
                publisher.favicon_url = Some(favicon_url);
            }
        }

        if let Some(cover_url) = &entry.cover_url {
            let cover_url = Gurl::new(cover_url);
            if cover_url.is_valid() {
                publisher.cover_url = Some(cover_url);
            }
        }

        if let Some(background_color) = &entry.background_color {
            publisher.background_color = Some(background_color.clone());
        }

        // TODO(petemill): Validate (تعليق الأصل حرفيًا)
        result.insert(entry.publisher_id.clone(), publisher);
    }
    Some(result)
}

/// يقابل `ParseDirectPublisherList`: إلحاق ناشر مباشر
/// لكل خلاصة مشترك فيها محليًا.
pub fn parse_direct_publisher_list(direct_feeds: &[DirectFeed], publishers: &mut Vec<Publisher>) {
    for feed in direct_feeds {
        let publisher = Publisher {
            feed_source: Gurl::new(&feed.url),
            publisher_id: feed.id.clone(),
            publisher_name: feed.title.clone(),
            publisher_type: PublisherType::DirectSource,
            // This is always true for direct feeds, reserved property for
            // "combined source" feeds, and perhaps marking a direct feed
            // as "bad". (تعليق الأصل حرفيًا)
            is_enabled: true,
            user_enabled_status: UserEnabled::NotModified,
            ..Publisher::default()
        };
        publishers.push(publisher);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_news_mojom::DictValue;

    fn publisher_value(
        publisher_id: &str,
        publisher_name: &str,
        category: &str,
        enabled: bool,
        site_url: &str,
        feed_url: &str,
    ) -> Value {
        let mut dict = DictValue::new();
        dict.set("publisher_id", Value::String(publisher_id.to_string()));
        dict.set("publisher_name", Value::String(publisher_name.to_string()));
        dict.set("category", Value::String(category.to_string()));
        dict.set("enabled", Value::Bool(enabled));
        dict.set("site_url", Value::String(site_url.to_string()));
        dict.set("feed_url", Value::String(feed_url.to_string()));
        Value::Dict(dict)
    }

    fn three_publishers() -> Value {
        Value::List(vec![
            publisher_value(
                "111",
                "Test Publisher 1",
                "Tech",
                false,
                "https://one.example.com",
                "https://one.example.com/feed",
            ),
            publisher_value(
                "222",
                "Test Publisher 2",
                "Sports",
                true,
                "https://two.example.com",
                "https://two.example.com/feed",
            ),
            publisher_value(
                "333",
                "Test Publisher 3",
                "Design",
                true,
                "https://three.example.com",
                "https://three.example.com/feed",
            ),
        ])
    }

    // ParsePublisherList في الأصل.
    #[test]
    fn parse_publisher_list() {
        let publisher_list =
            parse_combined_publisher_list(&three_publishers()).expect("publisher list");
        assert_eq!(publisher_list.len(), 3);
        assert!(publisher_list.contains_key("111"));
        let first = &publisher_list["111"];
        assert_eq!(first.publisher_id, "111");
        assert_eq!(first.publisher_name, "Test Publisher 1");
        assert!(publisher_list.contains_key("222"));
        assert!(publisher_list.contains_key("333"));
        assert!(!publisher_list.contains_key("444"));
    }

    // PublisherListWithNoneValuesInOptionalFields في الأصل.
    #[test]
    fn publisher_list_with_none_values_in_optional_fields() {
        let mut value = three_publishers();
        if let Value::List(items) = &mut value {
            if let Value::Dict(dict) = &mut items[1] {
                dict.set("favicon_url", Value::Null);
                dict.set("cover_url", Value::Null);
                dict.set("background_color", Value::Null);
            }
        }
        let publisher_list = parse_combined_publisher_list(&value).expect("publisher list");
        assert_eq!(publisher_list.len(), 3);
    }

    // ChannelsAreMigrated في الأصل.
    #[test]
    fn channels_are_migrated() {
        let mut dict = DictValue::new();
        dict.set("publisher_id", Value::String("111".to_string()));
        dict.set(
            "publisher_name",
            Value::String("Test Publisher 1".to_string()),
        );
        dict.set("category", Value::String(String::new()));
        let locale = |name: &str, channels: &[&str]| {
            let mut locale_dict = DictValue::new();
            locale_dict.set("locale", Value::String(name.to_string()));
            locale_dict.set(
                "channels",
                Value::List(
                    channels
                        .iter()
                        .map(|channel| Value::String((*channel).to_string()))
                        .collect(),
                ),
            );
            Value::Dict(locale_dict)
        };
        dict.set(
            "locales",
            Value::List(vec![
                locale("en_US", &["Tech News", "Tech Reviews", "Technology"]),
                locale("en_NZ", &["Sport", "Stuff"]),
                locale("en_AU", &["Celebrity News"]),
            ]),
        );
        dict.set("enabled", Value::Bool(false));
        dict.set(
            "site_url",
            Value::String("https://one.example.com".to_string()),
        );
        dict.set(
            "feed_url",
            Value::String("https://one.example.com/feed".to_string()),
        );

        let publisher_list = parse_combined_publisher_list(&Value::List(vec![Value::Dict(dict)]))
            .expect("publisher list");
        assert_eq!(publisher_list.len(), 1);

        let publisher = &publisher_list["111"];
        assert_eq!(publisher.locales.len(), 3);

        let en_us = &publisher.locales[0];
        assert_eq!(en_us.locale, "en_US");
        assert_eq!(en_us.channels.len(), 1);
        assert_eq!(en_us.channels[0], "Technology");

        let en_nz = &publisher.locales[1];
        assert_eq!(en_nz.locale, "en_NZ");
        assert_eq!(en_nz.channels.len(), 2);
        assert_eq!(en_nz.channels[0], "Sports");
        assert_eq!(en_nz.channels[1], "Stuff");

        let en_au = &publisher.locales[2];
        assert_eq!(en_au.locale, "en_AU");
        assert_eq!(en_au.channels.len(), 1);
        assert_eq!(en_au.channels[0], "Celebrities");
    }

    // فروع الأصل الباقية من عندنا: غير القائمة وناشر فاسد
    // يبطلان الكل، موقع بلا مخطط يُكمل https، ومباشرون
    // يُلحقون مفعّلين دائمًا.
    #[test]
    fn invalid_and_direct_branches() {
        assert!(parse_combined_publisher_list(&Value::String("x".to_string())).is_none());
        let mut broken = three_publishers();
        if let Value::List(items) = &mut broken {
            if let Value::Dict(dict) = &mut items[0] {
                dict.0.retain(|(name, _)| name != "publisher_id");
            }
        }
        assert!(parse_combined_publisher_list(&broken).is_none());

        let bare = Value::List(vec![publisher_value(
            "9",
            "Bare",
            "Tech",
            true,
            "bare.example.com",
            "not a url",
        )]);
        let list = parse_combined_publisher_list(&bare).expect("list");
        assert_eq!(list["9"].site_url.spec(), "https://bare.example.com");
        assert!(list["9"].feed_source.is_empty());

        let mut publishers = Vec::new();
        parse_direct_publisher_list(
            &[DirectFeed {
                id: "direct-1".to_string(),
                url: "https://example.com/feed.xml".to_string(),
                title: "Direct".to_string(),
            }],
            &mut publishers,
        );
        assert_eq!(publishers.len(), 1);
        assert_eq!(publishers[0].publisher_type, PublisherType::DirectSource);
        assert!(publishers[0].is_enabled);
        assert_eq!(publishers[0].user_enabled_status, UserEnabled::NotModified);
    }
}
