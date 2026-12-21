// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! تحويل نوع الإعلان من/إلى سلسلته المحفوظة — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_ads/core/internal/ad_units/ad_type.h`
//! - `components/brave_ads/core/internal/ad_units/ad_type.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الجدولين كما هما. تعليق الأصل منقول:
//! لا تُغيَّر القيم النصية لأنها تُستخدم لحفظ الحالة
//! واستعادتها.
//!
//! ## حدود الربط
//! - `NOTREACHED()` في الأصل عند قيمة غير متوقعة يحتفظ
//!   بالإيقاف الفوري كما الأصل (بند 19 في SPEC-AR.md) لا قيمة
//!   افتراضية آمنة: [`to_mojom_ad_type`] يوقف فورًا بنفس رسالة
//!   الأصل عند سلسلة خارج الجدول. أما [`to_string`] فمدخله
//!   تعداد مغلق قيمه الأربع كلها في الجدول، ففرع `NOTREACHED`
//!   فيه مستحيل الوصول من Rust الآمن ولا يُمثَّل بواجهة خام.
//! - `base::MakeFixedFlatMap` (Chromium) بحثه هنا مطابقة
//!   مباشرة على القيم الأربع؛ النتيجة نفسها بلا تخصيص.

use crate::ad_info::AdType;

// Do not change the following string values as they are used for persisting and
// restoring state. (تعليق الأصل حرفيًا)
/// `kUndefinedType` في الأصل: سلسلة فارغة.
pub const UNDEFINED_TYPE: &str = "";
/// `kNotificationAdType`
pub const NOTIFICATION_AD_TYPE: &str = "ad_notification";
/// `kNewTabPageAdType`
pub const NEW_TAB_PAGE_AD_TYPE: &str = "new_tab_page_ad";
/// `kSearchResultAdType`
pub const SEARCH_RESULT_AD_TYPE: &str = "search_result_ad";

/// مقابل `ToMojomAdType`: القيمة من جدول الأصل، وأي سلسلة
/// أخرى إيقاف فوري برسالة الأصل كما `NOTREACHED()`.
///
/// # Panics
/// يوقف فورًا عند قيمة خارج الجدول، كما الأصل.
pub fn to_mojom_ad_type(value: &str) -> AdType {
    match value {
        UNDEFINED_TYPE => AdType::Undefined,
        NOTIFICATION_AD_TYPE => AdType::NotificationAd,
        NEW_TAB_PAGE_AD_TYPE => AdType::NewTabPageAd,
        SEARCH_RESULT_AD_TYPE => AdType::SearchResultAd,
        _ => panic!("Unexpected value for mojom::AdType: {value}"),
    }
}

/// مقابل `ToString(mojom::AdType)`: السلسلة المحفوظة من
/// جدول الأصل. كل قيم التعداد المغلق مغطاة، فلا فرع
/// `NOTREACHED` قابل للوصول هنا (انظر رأس الوحدة).
pub fn to_string(value: AdType) -> &'static str {
    match value {
        AdType::Undefined => UNDEFINED_TYPE,
        AdType::NotificationAd => NOTIFICATION_AD_TYPE,
        AdType::NewTabPageAd => NEW_TAB_PAGE_AD_TYPE,
        AdType::SearchResultAd => SEARCH_RESULT_AD_TYPE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_values_match_original_table() {
        assert_eq!(UNDEFINED_TYPE, "");
        assert_eq!(NOTIFICATION_AD_TYPE, "ad_notification");
        assert_eq!(NEW_TAB_PAGE_AD_TYPE, "new_tab_page_ad");
        assert_eq!(SEARCH_RESULT_AD_TYPE, "search_result_ad");
    }

    #[test]
    fn round_trip_every_ad_type() {
        for ad_type in [
            AdType::Undefined,
            AdType::NotificationAd,
            AdType::NewTabPageAd,
            AdType::SearchResultAd,
        ] {
            assert_eq!(to_mojom_ad_type(to_string(ad_type)), ad_type);
        }
        assert_eq!(to_mojom_ad_type(""), AdType::Undefined);
        assert_eq!(to_string(AdType::Undefined), "");
    }

    #[test]
    #[should_panic(expected = "Unexpected value for mojom::AdType: banner")]
    fn unknown_string_hits_notreached() {
        let _ = to_mojom_ad_type("banner");
    }
}
