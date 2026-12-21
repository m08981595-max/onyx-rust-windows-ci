// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! إسقاط أنواع `brave_news.mojom` التي تقرأها وحدات موجة
//! 12 (combined_feed_parsing/publishers_parsing/
//! channels_controller/feed_building) — ترجمة إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف `components/brave_news/common/brave_news.mojom`
//! بحقول الأنواع المستعملة وتعليقاتها وترتيبها، وحدّا
//! ربط `base::Value` و`GURL` اللذان تمرّ عبرهما تلك
//! الوحدات. لا ربط Mojo/IPC هنا ولا وجهة شبكية؛ القيم
//! وصلت أصلًا من حدّ خدمتنا المقابلة أو من ملف محلي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `publish_time` ‏`mojo_base.mojom.Time` يقابله ثواني
//!   Unix ‏`i64`، و0 تعني غير مضبوط في هذا الإسقاط
//!   (الأصل `base::Time()` فارغ). تحويل نص UTC في
//!   [`crate::combined_feed_parsing`].
//! - `Publishers` في الأصل `absl::flat_hash_map` تجوالها
//!   غير مرتب، و`Channels` ‏`base::flat_map` مرتبة
//!   بالمفتاح؛ هنا `BTreeMap` للاثنين فالنتيجة حتمية
//!   والمحتوى هو العقد (كما `signal_calculator`).
//! - [`Gurl`] حدّ `url::GURL` (Chromium خارج اللقطة):
//!   صحة/مضيف/مخطط بسلوك ظاهر من استعمال الأصل
//!   واختباراته، و`spec` النص كما وصل بلا تطبيع
//!   Chromium الكامل (ترميز مئوي/IDN/حذف منفذ افتراضي/
//!   تطبيع مسار) — اختلاف موثق قد يظهر في dedupe/hash
//!   لروابط غير مطبعة.
//! - [`Value`]/[`DictValue`] حدّ `base::Value` بأنواعه
//!   المستعملة في تحليل الخلاصة/الناشرين فقط.

use std::collections::BTreeMap;

use crate::locales_helper::UserEnabled;
use crate::signal_calculator::PublisherType;

/// يقابل `mojom::CardType` بنفس الترتيب.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum CardType {
    #[default]
    Headline,
    HeadlinePaired,
    CategoryGroup,
    PublisherGroup,
    Deals,
}

// Items either have a padded or an unpadded image url
// (تعليق الأصل حرفيًا)
/// يقابل `mojom::Image`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Image {
    PaddedImageUrl(Gurl),
    ImageUrl(Gurl),
}

impl Default for Image {
    fn default() -> Self {
        Image::PaddedImageUrl(Gurl::default())
    }
}

/// يقابل `mojom::FeedItemMetadata` بحقوله وترتيبها.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeedItemMetadata {
    pub category_name: String,
    pub channels: Vec<String>,
    /// `publish_time` بثواني Unix؛ 0 = غير مضبوط هنا.
    pub publish_time_unix_secs: i64,
    pub title: String,
    pub description: String,
    pub url: Gurl,
    pub url_hash: String,
    pub image: Image,
    pub publisher_id: String,
    pub publisher_name: String,
    pub score: f64,
    pub pop_score: f64,
    pub relative_time_description: String,
}

/// يقابل `mojom::Article`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Article {
    pub data: FeedItemMetadata,
    pub is_discover: bool,
}

/// يقابل `mojom::Deal`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Deal {
    pub data: FeedItemMetadata,
    pub offers_category: String,
}

/// يقابل `mojom::FeedItem`.
#[derive(Debug, Clone, PartialEq)]
pub enum FeedItem {
    Article(Article),
    Deal(Deal),
}

impl FeedItem {
    /// بيانات العنصر أيًا كان نوعه (`MetadataFromFeedItem`
    /// في feed_building الأصلي بموضعه هنا للاستعمالين).
    pub fn data(&self) -> &FeedItemMetadata {
        match self {
            FeedItem::Article(article) => &article.data,
            FeedItem::Deal(deal) => &deal.data,
        }
    }

    /// مقابل `is_article` في اختبارات الأصل.
    pub fn is_article(&self) -> bool {
        matches!(self, FeedItem::Article(_))
    }
}

/// يقابل `mojom::FeedPageItem`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeedPageItem {
    pub card_type: CardType,
    // Each UI must validate if the items array
    // contains enough content to support the card_type.
    // (تعليق الأصل حرفيًا)
    pub items: Vec<FeedItem>,
}

/// يقابل `mojom::FeedPage`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeedPage {
    pub items: Vec<FeedPageItem>,
}

/// يقابل `mojom::Feed`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Feed {
    pub hash: String,
    pub pages: Vec<FeedPage>,
    pub featured_item: Option<FeedItem>,
}

/// يقابل `mojom::Channel`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Channel {
    pub channel_name: String,
    pub subscribed_locales: Vec<String>,
}

/// يقابل `mojom::LocaleInfo` بحقوله (بما فيها `rank`
/// الذي لا يحمله إسقاط `signal_calculator`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocaleInfo {
    pub locale: String,

    // The ranking of the source.
    // Mojo doesn't support nullable primitives, so we consider a rank of 0 to be
    // unranked. (تعليق الأصل حرفيًا)
    pub rank: u32,
    pub channels: Vec<String>,
}

/// يقابل `mojom::Publisher` بحقوله وتعليقاتها وترتيبها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publisher {
    pub publisher_id: String,
    pub publisher_type: PublisherType,
    pub publisher_name: String,
    pub category_name: String,
    pub is_enabled: bool,

    // Information about the locales this source is in.
    // (تعليق الأصل حرفيًا)
    pub locales: Vec<LocaleInfo>,

    // Only really used for direct feeds, though this information would
    // be useful for combined-source feeds so that the user doesn't add
    // a direct feed for a data source already contained in the combined-source
    // feed. (تعليق الأصل حرفيًا)
    pub feed_source: Gurl,

    // The favicon url for this publisher. (تعليق الأصل)
    pub favicon_url: Option<Gurl>,

    // The cover url for this publisher. (تعليق الأصل)
    pub cover_url: Option<Gurl>,

    // The background color for this publisher (in hex).
    // (تعليق الأصل حرفيًا)
    pub background_color: Option<String>,

    // The url of the site. Used to determine whether the user is subscribed to
    // a site when viewing a webcontents. (تعليق الأصل حرفيًا)
    pub site_url: Gurl,

    // Identifies whether the user has manually set the publisher on and off,
    // so that we may know if the source should follow the `is_enabled`
    // remote-provided value (which may change), or not.
    // (تعليق الأصل حرفيًا؛ افتراضيه NOT_MODIFIED في الـmojom)
    pub user_enabled_status: UserEnabled,
}

impl Default for Publisher {
    fn default() -> Self {
        Self {
            publisher_id: String::new(),
            publisher_type: PublisherType::CombinedSource,
            publisher_name: String::new(),
            category_name: String::new(),
            is_enabled: false,
            locales: Vec::new(),
            feed_source: Gurl::default(),
            favicon_url: None,
            cover_url: None,
            background_color: None,
            site_url: Gurl::default(),
            user_enabled_status: UserEnabled::NotModified,
        }
    }
}

/// مقابل `Publishers` في هذا السياق (انظر حد الترتيب في
/// رأس الوحدة).
pub type Publishers = BTreeMap<String, Publisher>;

/// مقابل `Channels` (`base::flat_map` مرتبة بالمفتاح).
pub type Channels = BTreeMap<String, Channel>;

/// حدّ `url::GURL` (انظر رأس الوحدة): نص الرابط كما وصل
/// وقرارات صحة/مضيف/مخطط محلية.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Gurl {
    spec: String,
}

impl Gurl {
    /// يقابل منشئ `GURL(std::string)`.
    pub fn new(spec: &str) -> Self {
        Self {
            spec: spec.to_string(),
        }
    }

    /// يقابل `spec()` بلا تطبيع (حدّ موثق في رأس الوحدة).
    pub fn spec(&self) -> &str {
        &self.spec
    }

    /// يقابل `is_empty()`.
    pub fn is_empty(&self) -> bool {
        self.spec.is_empty()
    }

    fn scheme(&self) -> Option<&str> {
        let (scheme, _) = self.spec.split_once(':')?;
        let mut chars = scheme.chars();
        if !chars.next().is_some_and(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
            return None;
        }
        Some(scheme)
    }

    /// يقابل `SchemeIsHTTPOrHTTPS()`.
    pub fn scheme_is_http_or_https(&self) -> bool {
        self.scheme().is_some_and(|scheme| {
            scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
        })
    }

    /// يقابل `host()`: مضيف بأحرف صغيرة بلا مستخدم/منفذ،
    /// وفارغ لغير ذي المضيف.
    pub fn host(&self) -> String {
        let Some((_, rest)) = self.spec.split_once("://") else {
            return String::new();
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host_port = authority.rsplit('@').next().unwrap_or("");
        if let Some(stripped) = host_port.strip_prefix('[') {
            // IPv6 literal: المضيف داخل القوسين.
            return stripped
                .split(']')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
        }
        host_port
            .split(':')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    }

    /// يقابل `has_host()`.
    pub fn has_host(&self) -> bool {
        !self.host().is_empty()
    }

    /// يقابل `is_valid()` بسلوك حدّ الربط الموثق.
    pub fn is_valid(&self) -> bool {
        if self.spec.is_empty() || self.spec.chars().any(|c| c.is_control() || c == ' ') {
            return false;
        }
        let Some(scheme) = self.scheme() else {
            return false;
        };
        let rest = &self.spec[scheme.len() + 1..];
        if rest.is_empty() {
            return false;
        }
        let scheme_lower = scheme.to_ascii_lowercase();
        if matches!(
            scheme_lower.as_str(),
            "http" | "https" | "ws" | "wss" | "ftp"
        ) {
            if !rest.starts_with("//") || !self.has_host() {
                return false;
            }
            // منفذ غير رقمي يبطل الرابط كما GURL.
            let authority = rest[2..].split(['/', '?', '#']).next().unwrap_or("");
            let host_port = authority.rsplit('@').next().unwrap_or("");
            if !host_port.starts_with('[') {
                if let Some((_, port)) = host_port.split_once(':') {
                    if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                        return false;
                    }
                }
            }
        }
        true
    }
}

impl From<&str> for Gurl {
    fn from(spec: &str) -> Self {
        Self::new(spec)
    }
}

impl PartialEq<&str> for Gurl {
    fn eq(&self, other: &&str) -> bool {
        self.spec == *other
    }
}

/// حدّ `base::Value` بأنواعه المستعملة في تحليل
/// الخلاصة/الناشرين.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i32),
    Double(f64),
    String(String),
    List(Vec<Value>),
    Dict(DictValue),
}

impl Value {
    /// يقابل `is_list()`.
    pub fn is_list(&self) -> bool {
        matches!(self, Value::List(_))
    }

    /// يقابل `GetList()` (يُستدعى بعد `is_list` كما الأصل).
    pub fn get_list(&self) -> &[Value] {
        match self {
            Value::List(list) => list,
            _ => &[],
        }
    }

    /// يقابل `type()` لرسائل السجل فقط.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "NONE",
            Value::Bool(_) => "BOOLEAN",
            Value::Int(_) => "INTEGER",
            Value::Double(_) => "DOUBLE",
            Value::String(_) => "STRING",
            Value::List(_) => "LIST",
            Value::Dict(_) => "DICTIONARY",
        }
    }
}

/// حدّ `base::DictValue`: أزواج مفتاح/قيمة بترتيب
/// الإدخال؛ البحث بالأول المطابق.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DictValue(pub Vec<(String, Value)>);

impl DictValue {
    pub fn new() -> Self {
        Self::default()
    }

    /// يقابل `DictValue::Find`.
    pub fn find(&self, key: &str) -> Option<&Value> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    /// يقابل `DictValue::Set`: استبدال أو إضافة.
    pub fn set(&mut self, key: &str, value: Value) {
        if let Some(slot) = self.0.iter_mut().find(|(name, _)| name == key) {
            slot.1 = value;
        } else {
            self.0.push((key.to_string(), value));
        }
    }
}

/// مساعدات `FromValue` المولّدة من IDL ‏`api/*.idl`
/// (`generate_error_messages, none_as_absent_optional`):
/// الحقل الإلزامي الغائب/غير النوع خطأ، والاختياري
/// الغائب أو `null` يعني `None` وغير النوع خطأ، والمفاتيح
/// المجهولة تُتجاهل. نص رسالة الخطأ حدّ ربط (الأصل
/// UTF-16 من مولّد Chromium)؛ العقد هو نجاح/فشل التحليل.
pub(crate) fn idl_required_string(dict: &DictValue, key: &str) -> Result<String, String> {
    match dict.find(key) {
        Some(Value::String(value)) => Ok(value.clone()),
        _ => Err(format!("Missing or invalid required field: {key}")),
    }
}

pub(crate) fn idl_optional_string(dict: &DictValue, key: &str) -> Result<Option<String>, String> {
    match dict.find(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        _ => Err(format!("Invalid optional field: {key}")),
    }
}

pub(crate) fn idl_optional_double(dict: &DictValue, key: &str) -> Result<Option<f64>, String> {
    match dict.find(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Double(value)) => Ok(Some(*value)),
        Some(Value::Int(value)) => Ok(Some(f64::from(*value))),
        _ => Err(format!("Invalid optional field: {key}")),
    }
}

pub(crate) fn idl_optional_bool(dict: &DictValue, key: &str) -> Result<Option<bool>, String> {
    match dict.find(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        _ => Err(format!("Invalid optional field: {key}")),
    }
}

pub(crate) fn idl_optional_long(dict: &DictValue, key: &str) -> Result<Option<i32>, String> {
    match dict.find(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Int(value)) => Ok(Some(*value)),
        _ => Err(format!("Invalid optional field: {key}")),
    }
}

pub(crate) fn idl_string_list(value: &Value, key: &str) -> Result<Vec<String>, String> {
    match value {
        Value::List(items) => items
            .iter()
            .map(|item| match item {
                Value::String(text) => Ok(text.clone()),
                _ => Err(format!("Invalid optional field: {key}")),
            })
            .collect(),
        _ => Err(format!("Invalid optional field: {key}")),
    }
}

pub(crate) fn idl_optional_string_list(
    dict: &DictValue,
    key: &str,
) -> Result<Option<Vec<String>>, String> {
    match dict.find(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => idl_string_list(value, key).map(Some),
    }
}

pub(crate) fn idl_dict(value: &Value) -> Result<&DictValue, String> {
    match value {
        Value::Dict(dict) => Ok(dict),
        _ => Err("Expected dictionary".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // لا اختبار أصلي مباشر لإسقاط الـmojom؛ حالات حدّ GURL
    // من عندنا على استعمال الوحدات المستهلكة واختباراتها.
    #[test]
    fn gurl_boundary_cases() {
        let url = Gurl::new("https://www.hello.com");
        assert!(url.is_valid());
        assert!(url.has_host());
        assert_eq!(url.host(), "www.hello.com");
        assert!(url.scheme_is_http_or_https());
        assert_eq!(url.spec(), "https://www.hello.com");

        let chrome = Gurl::new("chrome://settings");
        assert!(chrome.is_valid());
        assert!(chrome.has_host());
        assert!(!chrome.scheme_is_http_or_https());

        for invalid in [
            "",
            "example.com",
            "https://",
            "https://exa mple.com",
            "https://example.com:abc/",
        ] {
            assert!(!Gurl::new(invalid).is_valid(), "{invalid}");
        }
        assert!(Gurl::default().is_empty());
        assert_eq!(
            Gurl::new("https://user@Example.COM:8443/feed").host(),
            "example.com"
        );
    }
}
