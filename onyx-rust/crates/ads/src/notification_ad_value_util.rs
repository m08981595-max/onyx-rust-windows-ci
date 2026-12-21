// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! تحويل إعلان الإشعار من/إلى قاموس القيم المحفوظ — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/public/ad_units/notification_ad/notification_ad_value_util.h`
//! - `components/brave_ads/core/internal/ad_units/notification_ad/notification_ad_value_util.cc`
//! - اختباره `notification_ad_value_util_unittest.cc` (حالاته
//!   الأربع منعكسة أسفل الملف بنفس البيانات؛ رابط الهدف في
//!   بيانات الاختبار الأصلية وجهة Brave، فاستُبدل هنا بنطاق
//!   مثال محلي التزامًا بقاعدة local-only بلا وجهات Brave —
//!   منطق التحويل لا يقرأ الرابط أصلًا إلا نصًا).
//! - مفاتيح القاموس العشرة مترجمة أصلًا في [`crate::features`]
//!   من `notification_ad_constants.h` وتُعاد استعمالها هنا،
//!   وتحويل النوع في [`crate::ad_type`].
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::DictValue`/`ListValue` (Chromium، ليست في اللقطة):
//!   النموذج المحلي هنا [`Value`] بأصناف ما يقرأه هذا المنطق
//!   فقط — سلسلة، قاموس، قائمة، و`NonString` لأي صنف آخر
//!   لأن `FindString`/`GetIfDict` في الأصل يتخطيان ما ليس
//!   سلسلة/قاموسًا دون قراءة قيمته. التسلسل إلى JSON نفسه
//!   حدّ ربط لم يُترجم هنا.
//! - `GURL(*value)` عند القراءة: تحليل الرابط حدّ ربط يصل
//!   كدالة [`TargetUrl`] من النص، ولا تحليل مخترع هنا. عند
//!   الكتابة يُحفظ `target_url.spec` كما `spec()` في الأصل.
//! - `base::circular_deque` في الأصل حاوية ترتيبها تسلسلي
//!   لهذا الاستعمال؛ هنا `Vec` بنفس الترتيب.
//! - غياب مفتاح أو كونه غير سلسلة يترك الحقل على افتراضيه
//!   كما في الأصل تمامًا، ونوع غير معروف في القاموس يوقف
//!   فورًا عبر [`crate::ad_type::to_mojom_ad_type`] كما
//!   `NOTREACHED()` الأصلي، لا يُبتلع.

use std::collections::BTreeMap;

use crate::ad_info::{NotificationAdInfo, TargetUrl};
use crate::ad_type::{to_mojom_ad_type, to_string};
use crate::features::{
    NOTIFICATION_AD_ADVERTISER_ID_KEY, NOTIFICATION_AD_BODY_KEY, NOTIFICATION_AD_CAMPAIGN_ID_KEY,
    NOTIFICATION_AD_CREATIVE_INSTANCE_ID_KEY, NOTIFICATION_AD_CREATIVE_SET_ID_KEY,
    NOTIFICATION_AD_PLACEMENT_ID_KEY, NOTIFICATION_AD_SEGMENT_KEY, NOTIFICATION_AD_TARGET_URL_KEY,
    NOTIFICATION_AD_TITLE_KEY, NOTIFICATION_AD_TYPE_KEY,
};

/// نموذج محلي لأصناف `base::Value` التي يميزها هذا المنطق
/// فقط (انظر رأس الوحدة): `FindString` يقرأ [`Value::String`]
/// ويتخطى الباقي، و`GetIfDict` يقرأ [`Value::Dict`] ويتخطى
/// الباقي.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    String(String),
    Dict(BTreeMap<String, Value>),
    List(Vec<Value>),
    /// أي صنف آخر (عدد/منطقي/خالٍ...) لا يقرأه هذا المنطق.
    NonString,
}

/// مقابل `NotificationAdToDict`: المفاتيح العشرة كلها دائمًا
/// حاضرة وبنفس قيم الأصل، حتى لو فارغة؛ النوع بسلسلته
/// المحفوظة والرابط بنصه.
pub fn notification_ad_to_dict(ad: &NotificationAdInfo) -> BTreeMap<String, Value> {
    let mut dict = BTreeMap::new();
    let mut set = |key: &str, value: &str| {
        dict.insert(key.to_string(), Value::String(value.to_string()));
    };
    set(NOTIFICATION_AD_TYPE_KEY, to_string(ad.base.ad_type));
    set(NOTIFICATION_AD_PLACEMENT_ID_KEY, &ad.base.placement_id);
    set(
        NOTIFICATION_AD_CREATIVE_INSTANCE_ID_KEY,
        &ad.base.creative_instance_id,
    );
    set(
        NOTIFICATION_AD_CREATIVE_SET_ID_KEY,
        &ad.base.creative_set_id,
    );
    set(NOTIFICATION_AD_CAMPAIGN_ID_KEY, &ad.base.campaign_id);
    set(NOTIFICATION_AD_ADVERTISER_ID_KEY, &ad.base.advertiser_id);
    set(NOTIFICATION_AD_SEGMENT_KEY, &ad.base.segment);
    set(NOTIFICATION_AD_TITLE_KEY, &ad.title);
    set(NOTIFICATION_AD_BODY_KEY, &ad.body);
    set(NOTIFICATION_AD_TARGET_URL_KEY, &ad.base.target_url.spec);
    dict
}

/// مقابل `NotificationAdsToList`: قاموس لكل إعلان بنفس
/// الترتيب.
pub fn notification_ads_to_list(ads: &[NotificationAdInfo]) -> Vec<Value> {
    ads.iter()
        .map(|ad| Value::Dict(notification_ad_to_dict(ad)))
        .collect()
}

fn find_string<'a>(dict: &'a BTreeMap<String, Value>, key: &str) -> Option<&'a str> {
    match dict.get(key) {
        Some(Value::String(value)) => Some(value),
        _ => None,
    }
}

/// مقابل `NotificationAdFromDict`: يبدأ من الافتراضي ويملأ
/// كل حقل موجود كسلسلة فقط، بنفس ترتيب الأصل؛ `parse_url`
/// حدّ ربط `GURL` (انظر رأس الوحدة).
pub fn notification_ad_from_dict(
    dict: &BTreeMap<String, Value>,
    parse_url: impl Fn(&str) -> TargetUrl,
) -> NotificationAdInfo {
    let mut ad = NotificationAdInfo::default();

    if let Some(value) = find_string(dict, NOTIFICATION_AD_TYPE_KEY) {
        ad.base.ad_type = to_mojom_ad_type(value);
    }
    if let Some(value) = find_string(dict, NOTIFICATION_AD_PLACEMENT_ID_KEY) {
        ad.base.placement_id = value.to_string();
    }
    if let Some(value) = find_string(dict, NOTIFICATION_AD_CREATIVE_INSTANCE_ID_KEY) {
        ad.base.creative_instance_id = value.to_string();
    }
    if let Some(value) = find_string(dict, NOTIFICATION_AD_CREATIVE_SET_ID_KEY) {
        ad.base.creative_set_id = value.to_string();
    }
    if let Some(value) = find_string(dict, NOTIFICATION_AD_CAMPAIGN_ID_KEY) {
        ad.base.campaign_id = value.to_string();
    }
    if let Some(value) = find_string(dict, NOTIFICATION_AD_ADVERTISER_ID_KEY) {
        ad.base.advertiser_id = value.to_string();
    }
    if let Some(value) = find_string(dict, NOTIFICATION_AD_SEGMENT_KEY) {
        ad.base.segment = value.to_string();
    }
    if let Some(value) = find_string(dict, NOTIFICATION_AD_TITLE_KEY) {
        ad.title = value.to_string();
    }
    if let Some(value) = find_string(dict, NOTIFICATION_AD_BODY_KEY) {
        ad.body = value.to_string();
    }
    if let Some(value) = find_string(dict, NOTIFICATION_AD_TARGET_URL_KEY) {
        ad.base.target_url = parse_url(value);
    }

    ad
}

/// مقابل `NotificationAdsFromList`: العناصر غير القاموسية
/// تُتخطى كما `GetIfDict` في الأصل، والباقي بنفس الترتيب.
pub fn notification_ads_from_list(
    list: &[Value],
    parse_url: impl Fn(&str) -> TargetUrl,
) -> Vec<NotificationAdInfo> {
    list.iter()
        .filter_map(|value| match value {
            Value::Dict(dict) => Some(notification_ad_from_dict(dict, &parse_url)),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ad_info::{AdInfo, AdType};

    // بيانات اختبار الأصل نفسها (معرّفاته وعنوانه ونصه)،
    // عدا رابط الهدف: نطاق مثال محلي بدل وجهة Brave في
    // الأصل (قاعدة local-only؛ انظر رأس الوحدة).
    fn test_ad() -> NotificationAdInfo {
        NotificationAdInfo {
            base: AdInfo {
                ad_type: AdType::NotificationAd,
                placement_id: "9bac9ae4-693c-4569-9b3e-300e357780cf".to_string(),
                creative_instance_id: "546fe7b0-5047-4f28-a11c-81f14edcf0f6".to_string(),
                creative_set_id: "c2ba3e7d-f688-4bc4-a053-cbe7ac1e6123".to_string(),
                campaign_id: "84197fc8-830a-4a8e-8339-7a70c2bfa104".to_string(),
                advertiser_id: "5484a63f-eb99-4ba5-a3b0-8c25d3c0e4b2".to_string(),
                segment: "untargeted".to_string(),
                target_url: TargetUrl::valid("https://example.com/"),
            },
            title: "Test Ad Title".to_string(),
            body: "Test Ad Body".to_string(),
        }
    }

    fn test_dict() -> BTreeMap<String, Value> {
        [
            ("advertiser_id", "5484a63f-eb99-4ba5-a3b0-8c25d3c0e4b2"),
            ("body", "Test Ad Body"),
            ("campaign_id", "84197fc8-830a-4a8e-8339-7a70c2bfa104"),
            (
                "creative_instance_id",
                "546fe7b0-5047-4f28-a11c-81f14edcf0f6",
            ),
            ("creative_set_id", "c2ba3e7d-f688-4bc4-a053-cbe7ac1e6123"),
            ("segment", "untargeted"),
            ("target_url", "https://example.com/"),
            ("title", "Test Ad Title"),
            ("type", "ad_notification"),
            ("uuid", "9bac9ae4-693c-4569-9b3e-300e357780cf"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), Value::String(v.to_string())))
        .collect()
    }

    fn parse_valid(spec: &str) -> TargetUrl {
        TargetUrl::valid(spec)
    }

    // مرآة `NotificationAdToDict`.
    #[test]
    fn notification_ad_to_dict_matches_original() {
        assert_eq!(notification_ad_to_dict(&test_ad()), test_dict());
    }

    // مرآة `NotificationAdsToList`.
    #[test]
    fn notification_ads_to_list_matches_original() {
        let ad = test_ad();
        assert_eq!(
            notification_ads_to_list(&[ad.clone(), ad]),
            vec![Value::Dict(test_dict()), Value::Dict(test_dict())]
        );
    }

    // مرآة `NotificationAdFromDict`.
    #[test]
    fn notification_ad_from_dict_matches_original() {
        assert_eq!(
            notification_ad_from_dict(&test_dict(), parse_valid),
            test_ad()
        );
    }

    // مرآة `NotificationAdsFromList`.
    #[test]
    fn notification_ads_from_list_matches_original() {
        let list = vec![Value::Dict(test_dict()), Value::Dict(test_dict())];
        assert_eq!(
            notification_ads_from_list(&list, parse_valid),
            vec![test_ad(), test_ad()]
        );
    }

    #[test]
    fn missing_and_non_string_fields_keep_defaults() {
        let mut dict = test_dict();
        dict.remove("title");
        dict.insert("body".to_string(), Value::NonString);
        dict.insert("unknown_key".to_string(), Value::String("x".to_string()));
        let ad = notification_ad_from_dict(&dict, parse_valid);
        assert_eq!(ad.title, "");
        assert_eq!(ad.body, "");
        assert_eq!(ad.base.placement_id, test_ad().base.placement_id);
        assert!(!ad.is_valid());
    }

    #[test]
    fn non_dict_list_entries_are_skipped() {
        let list = vec![
            Value::NonString,
            Value::Dict(test_dict()),
            Value::String("ad".to_string()),
            Value::List(vec![]),
        ];
        assert_eq!(
            notification_ads_from_list(&list, parse_valid),
            vec![test_ad()]
        );
    }

    #[test]
    fn empty_dict_is_default_ad_and_default_round_trips() {
        let ad = notification_ad_from_dict(&BTreeMap::new(), parse_valid);
        assert_eq!(ad, NotificationAdInfo::default());
        // الافتراضي يُكتب بالمفاتيح العشرة كلها فارغة/نوع فارغ.
        let dict = notification_ad_to_dict(&ad);
        assert_eq!(dict.len(), 10);
        assert_eq!(
            dict.get("type"),
            Some(&Value::String(String::new())),
            "undefined type persists as empty string"
        );
    }
}
