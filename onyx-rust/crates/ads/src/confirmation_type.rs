// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! نوع التأكيد من/إلى سلسلته المحفوظة — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/internal/account/confirmations/confirmation_type.h`
//! - `components/brave_ads/core/internal/account/confirmations/confirmation_type.cc`
//! - تعداد `ConfirmationType` من
//!   `components/brave_ads/core/mojom/brave_ads.mojom`
//!   (قيمه وترتيبه كما هما؛ لاحظ أن ترتيب الـmojom يضع
//!   `kMarkAdAsInappropriate` قبل `kSavedAd` بينما جدول
//!   السلاسل في الـcc يعكسهما — كلا الترتيبين محفوظ في
//!   موضعه هنا).
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الجدولين كما هما. تعليق الأصل منقول:
//! لا تُغيَّر القيم النصية لأنها تُستخدم لحفظ الحالة
//! واستعادتها. لا خادم تأكيدات هنا؛ تحويل محلي فقط.
//!
//! ## حدود الربط
//! - `NOTREACHED()` في الأصل عند قيمة غير متوقعة يحتفظ
//!   بالإيقاف الفوري كما الأصل لا قيمة افتراضية آمنة:
//!   [`to_mojom_confirmation_type`] يوقف فورًا بنفس رسالة
//!   الأصل عند سلسلة خارج الجدول. أما [`to_string`] فمدخله
//!   تعداد مغلق قيمه الخمس عشرة كلها في الجدول، ففرع
//!   `NOTREACHED` فيه مستحيل الوصول من Rust الآمن.
//! - `base::MakeFixedFlatMap` (Chromium) بحثه هنا مطابقة
//!   مباشرة؛ النتيجة نفسها بلا تخصيص.

/// مقابل `mojom::ConfirmationType` بقيم الـmojom وترتيبها.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ConfirmationType {
    #[default]
    Undefined = 0,
    // Clicked is when the user clicks on an ad. (تعليق الأصل)
    Clicked = 1,
    // Dismissed is when the user dismisses an ad. (تعليق الأصل)
    Dismissed = 2,
    // Viewed impression is when the ad is shown to the user.
    ViewedImpression = 3,
    // Served impression is when the ad is served. (تعليق الأصل)
    ServedImpression = 4,
    // Landed is when the user lands on the ad's landing page.
    Landed = 5,
    // When the user marks an ad as inappropriate. (تعليق الأصل)
    MarkAdAsInappropriate = 6,
    // When the user saves an ad. (تعليق الأصل)
    SavedAd = 7,
    // When the user likes an ad. (تعليق الأصل)
    LikedAd = 8,
    // When the user dislikes an ad. (تعليق الأصل)
    DislikedAd = 9,
    // When the user converts on an ad. (تعليق الأصل)
    Conversion = 10,
    // When the user interacts on a new tab page ad. (تعليق الأصل)
    Interaction = 11,
    // When a new tab page video ad begins playing. (تعليق الأصل)
    MediaPlay = 12,
    // When 25% of a new tab page video ad has been played.
    Media25 = 13,
    // When 100% of a new tab page video ad has been played.
    Media100 = 14,
}

// Do not change the following string values as they are used for
// persisting and restoring state. (تعليق الأصل حرفيًا، وبترتيب
// ثوابت الـcc نفسه)
/// `kUndefinedType` في الأصل: سلسلة فارغة.
pub const UNDEFINED_TYPE: &str = "";
/// `kClickedType`
pub const CLICKED_TYPE: &str = "click";
/// `kDismissedType`
pub const DISMISSED_TYPE: &str = "dismiss";
/// `kViewedImpressionType`
pub const VIEWED_IMPRESSION_TYPE: &str = "view";
/// `kServedImpressionType`
pub const SERVED_IMPRESSION_TYPE: &str = "served";
/// `kLandedType`
pub const LANDED_TYPE: &str = "landed";
/// `kSavedAdType`
pub const SAVED_AD_TYPE: &str = "bookmark";
/// `kMarkAdAsInappropriateType`
pub const MARK_AD_AS_INAPPROPRIATE_TYPE: &str = "flag";
/// `kLikedAdType`
pub const LIKED_AD_TYPE: &str = "upvote";
/// `kDislikedAdType`
pub const DISLIKED_AD_TYPE: &str = "downvote";
/// `kConversionType`
pub const CONVERSION_TYPE: &str = "conversion";
/// `kInteractionType`
pub const INTERACTION_TYPE: &str = "interaction";
/// `kMediaPlayType`
pub const MEDIA_PLAY_TYPE: &str = "media_play";
/// `kMedia25Type`
pub const MEDIA_25_TYPE: &str = "media_25";
/// `kMedia100Type`
pub const MEDIA_100_TYPE: &str = "media_100";

/// مقابل `ToMojomConfirmationType`: القيمة من جدول الأصل،
/// وأي سلسلة أخرى إيقاف فوري برسالة الأصل كما `NOTREACHED()`.
///
/// # Panics
/// يوقف فورًا عند قيمة خارج الجدول، كما الأصل.
pub fn to_mojom_confirmation_type(value: &str) -> ConfirmationType {
    match value {
        UNDEFINED_TYPE => ConfirmationType::Undefined,
        CLICKED_TYPE => ConfirmationType::Clicked,
        DISMISSED_TYPE => ConfirmationType::Dismissed,
        VIEWED_IMPRESSION_TYPE => ConfirmationType::ViewedImpression,
        SERVED_IMPRESSION_TYPE => ConfirmationType::ServedImpression,
        LANDED_TYPE => ConfirmationType::Landed,
        SAVED_AD_TYPE => ConfirmationType::SavedAd,
        MARK_AD_AS_INAPPROPRIATE_TYPE => ConfirmationType::MarkAdAsInappropriate,
        LIKED_AD_TYPE => ConfirmationType::LikedAd,
        DISLIKED_AD_TYPE => ConfirmationType::DislikedAd,
        CONVERSION_TYPE => ConfirmationType::Conversion,
        INTERACTION_TYPE => ConfirmationType::Interaction,
        MEDIA_PLAY_TYPE => ConfirmationType::MediaPlay,
        MEDIA_25_TYPE => ConfirmationType::Media25,
        MEDIA_100_TYPE => ConfirmationType::Media100,
        _ => panic!("Unexpected value for mojom::ConfirmationType: {value}"),
    }
}

/// مقابل `ToString(mojom::ConfirmationType)`: السلسلة
/// المحفوظة من جدول الأصل. كل قيم التعداد المغلق مغطاة، فلا
/// فرع `NOTREACHED` قابل للوصول هنا (انظر رأس الوحدة).
pub fn to_string(value: ConfirmationType) -> &'static str {
    match value {
        ConfirmationType::Undefined => UNDEFINED_TYPE,
        ConfirmationType::Clicked => CLICKED_TYPE,
        ConfirmationType::Dismissed => DISMISSED_TYPE,
        ConfirmationType::ViewedImpression => VIEWED_IMPRESSION_TYPE,
        ConfirmationType::ServedImpression => SERVED_IMPRESSION_TYPE,
        ConfirmationType::Landed => LANDED_TYPE,
        ConfirmationType::SavedAd => SAVED_AD_TYPE,
        ConfirmationType::MarkAdAsInappropriate => MARK_AD_AS_INAPPROPRIATE_TYPE,
        ConfirmationType::LikedAd => LIKED_AD_TYPE,
        ConfirmationType::DislikedAd => DISLIKED_AD_TYPE,
        ConfirmationType::Conversion => CONVERSION_TYPE,
        ConfirmationType::Interaction => INTERACTION_TYPE,
        ConfirmationType::MediaPlay => MEDIA_PLAY_TYPE,
        ConfirmationType::Media25 => MEDIA_25_TYPE,
        ConfirmationType::Media100 => MEDIA_100_TYPE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mojom_values_and_string_table_match_original() {
        // ترتيب الـmojom وقيمه الضمنية من صفر.
        let all = [
            ConfirmationType::Undefined,
            ConfirmationType::Clicked,
            ConfirmationType::Dismissed,
            ConfirmationType::ViewedImpression,
            ConfirmationType::ServedImpression,
            ConfirmationType::Landed,
            ConfirmationType::MarkAdAsInappropriate,
            ConfirmationType::SavedAd,
            ConfirmationType::LikedAd,
            ConfirmationType::DislikedAd,
            ConfirmationType::Conversion,
            ConfirmationType::Interaction,
            ConfirmationType::MediaPlay,
            ConfirmationType::Media25,
            ConfirmationType::Media100,
        ];
        for (index, value) in all.iter().enumerate() {
            assert_eq!(*value as i32, index as i32);
            assert_eq!(to_mojom_confirmation_type(to_string(*value)), *value);
        }
        assert_eq!(ConfirmationType::default(), ConfirmationType::Undefined);
        // جدول السلاسل بترتيب ثوابت الـcc (saved قبل flag).
        assert_eq!(
            [
                UNDEFINED_TYPE,
                CLICKED_TYPE,
                DISMISSED_TYPE,
                VIEWED_IMPRESSION_TYPE,
                SERVED_IMPRESSION_TYPE,
                LANDED_TYPE,
                SAVED_AD_TYPE,
                MARK_AD_AS_INAPPROPRIATE_TYPE,
                LIKED_AD_TYPE,
                DISLIKED_AD_TYPE,
                CONVERSION_TYPE,
                INTERACTION_TYPE,
                MEDIA_PLAY_TYPE,
                MEDIA_25_TYPE,
                MEDIA_100_TYPE,
            ],
            [
                "",
                "click",
                "dismiss",
                "view",
                "served",
                "landed",
                "bookmark",
                "flag",
                "upvote",
                "downvote",
                "conversion",
                "interaction",
                "media_play",
                "media_25",
                "media_100",
            ]
        );
    }

    #[test]
    #[should_panic(expected = "Unexpected value for mojom::ConfirmationType: hover")]
    fn unknown_string_hits_notreached() {
        let _ = to_mojom_confirmation_type("hover");
    }
}
