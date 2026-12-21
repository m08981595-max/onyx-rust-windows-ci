// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Features Brave News وبارامترات ترتيب الخلاصة — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/common/features.h`
//! - `components/brave_news/common/features.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على التعريفات كما هي، بتعليقات
//! الأصل التفسيرية منقولة عند كل بارامتر.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::FeatureList` و`BASE_FEATURE` و`base::FeatureParam`
//!   (Chromium، ليست في اللقطة): القيم الحالية (field trials
//!   وتجاوزات سطر الأوامر) لا تُقرأ هنا؛ المترجم التعريفات
//!   وافتراضياتها وأسماء البارامترات الصريحة فقط، والقيمة
//!   الحالية تصل كمدخل عند حد الربط.
//! - `kBraveNewsCardPeekFeature` وحده معرّف في الأصل بصيغة
//!   `BASE_FEATURE` ذات الاسم الصريح (`"BraveNewsCardPeek"`)؛
//!   الأربعة الباقون بصيغة الوسيطين فأسماؤهم النصية يولّدها
//!   ماكرو Chromium غير الموجود في اللقطة ولا تُخترع هنا.
//! - شرط `BUILDFLAG(IS_ANDROID)` في افتراضي
//!   `kBraveNewsFeedUpdate` ممثل بمدخل منطقي حتى يُختبر
//!   الفرعان على أي مضيف؛ حد الربط يمرر منصة البناء
//!   الحقيقية.
//! - `kBraveNewsSourceSubscribedMin` معلَن في `features.h`
//!   بتعليقه لكن بلا تعريف في `features.cc` وبلا استعمال في
//!   `components/brave_news/` كله في اللقطة (تحقق بالبحث):
//!   لا اسم بارامتر ولا قيمة افتراضية له في الأصل، فلا
//!   يُخترع له أيٌّ منهما هنا — عيب في الأصل مسجل كما هو،
//!   والبارامترات المعرّفة فعلًا سبعة.

/// مقابل `kBraveNewsCardPeekFeature`: الاسم الصريح الوحيد
/// في الأصل، مفعَّل افتراضيًا.
pub const BRAVE_NEWS_CARD_PEEK_FEATURE_NAME: &str = "BraveNewsCardPeek";
/// افتراضي `kBraveNewsCardPeekFeature`.
pub const BRAVE_NEWS_CARD_PEEK_FEATURE_ENABLED_BY_DEFAULT: bool = true;

/// افتراضي `kBraveNewsSidebar` (اسمه النصي من الماكرو؛
/// انظر رأس الوحدة).
pub const BRAVE_NEWS_SIDEBAR_FEATURE_ENABLED_BY_DEFAULT: bool = true;

/// افتراضي `kBraveNewsFeedUpdate`: معطَّل على Android
/// ومفعَّل في غيره، كما شرط الأصل وقت الترجمة.
pub const fn brave_news_feed_update_enabled_by_default(is_android: bool) -> bool {
    !is_android
}

// When enabled, first-run users are automatically opted into Brave News.
// (تعليق الأصل حرفيًا)
/// افتراضي `kBraveNewsNewUserOptIn`.
pub const BRAVE_NEWS_NEW_USER_OPT_IN_FEATURE_ENABLED_BY_DEFAULT: bool = false;

// Syncs Brave News subscriptions (channels, publishers and direct feeds) via
// Brave Sync, controlled by its own sync toggle. (تعليق الأصل حرفيًا)
/// افتراضي `kBraveSyncBraveNews`. المزامنة نفسها خارج هذه
/// الوحدة ولم تُترجم هنا، ولا وجهة لها فيها.
pub const BRAVE_SYNC_BRAVE_NEWS_FEATURE_ENABLED_BY_DEFAULT: bool = false;

// The minimum number of cards (following the hero) in a block.
// (تعليق الأصل حرفيًا)
/// اسم بارامتر `kBraveNewsMinBlockCards` (على feature
/// تحديث الخلاصة كما في الأصل).
pub const BRAVE_NEWS_MIN_BLOCK_CARDS_PARAM: &str = "min-block-cards";
/// افتراضي `kBraveNewsMinBlockCards`.
pub const BRAVE_NEWS_MIN_BLOCK_CARDS_DEFAULT: i32 = 1;

// The maximum number of cards (following the hero) in a block.
// (تعليق الأصل حرفيًا)
/// اسم بارامتر `kBraveNewsMaxBlockCards`.
pub const BRAVE_NEWS_MAX_BLOCK_CARDS_PARAM: &str = "max-block-cards";
/// افتراضي `kBraveNewsMaxBlockCards`.
pub const BRAVE_NEWS_MAX_BLOCK_CARDS_DEFAULT: i32 = 5;

// Every N hours the popRecency will halve. I.e, if this was 24, then every day
// the popularity score will be halved. (تعليق الأصل حرفيًا)
/// اسم بارامتر `kBraveNewsPopScoreHalfLife`.
pub const BRAVE_NEWS_POP_SCORE_HALF_LIFE_PARAM: &str = "pop-score-half-life";
/// افتراضي `kBraveNewsPopScoreHalfLife` (ساعات).
pub const BRAVE_NEWS_POP_SCORE_HALF_LIFE_DEFAULT: f64 = 18.0;

// Used as the fallback |pop_score| value for articles we
// don't have a |pop_score| for, such as articles from a direct feed, or just
// articles that Brave Search doesn't have enough information about.
// (تعليق الأصل حرفيًا)
/// اسم بارامتر `kBraveNewsPopScoreMin`.
pub const BRAVE_NEWS_POP_SCORE_MIN_PARAM: &str = "pop-score-fallback";
/// افتراضي `kBraveNewsPopScoreMin`.
pub const BRAVE_NEWS_POP_SCORE_MIN_DEFAULT: f64 = 0.5;

// The boost which is applied to sources that the user has explicitly followed.
// This also applies to direct feeds. (تعليق الأصل حرفيًا)
/// اسم بارامتر `kBraveNewsSourceSubscribedBoost`.
pub const BRAVE_NEWS_SOURCE_SUBSCRIBED_BOOST_PARAM: &str = "source-subscribed-boost";
/// افتراضي `kBraveNewsSourceSubscribedBoost`.
pub const BRAVE_NEWS_SOURCE_SUBSCRIBED_BOOST_DEFAULT: f64 = 1.0;

// The boost which is applied to sources where the user is following a channel
// containing the source. Ideally this is a smaller value than the subscribed
// boost, as that provides a stronger signal of interest.
// (تعليق الأصل حرفيًا)
/// اسم بارامتر `kBraveNewsChannelSubscribedBoost`.
pub const BRAVE_NEWS_CHANNEL_SUBSCRIBED_BOOST_PARAM: &str = "channel-subscribed-boost";
/// افتراضي `kBraveNewsChannelSubscribedBoost`.
pub const BRAVE_NEWS_CHANNEL_SUBSCRIBED_BOOST_DEFAULT: f64 = 1.0;

// The minimum visit weighting to apply to sources (i.e. unvisited sources).
// This value is used so unvisited sources still show up in the feed. Source
// visits are calculated as the normalized visit count (i.e. 0 - 1) + this
// offset. (تعليق الأصل حرفيًا)
/// اسم بارامتر `kBraveNewsSourceVisitsMin`.
pub const BRAVE_NEWS_SOURCE_VISITS_MIN_PARAM: &str = "source-visits-min";
/// افتراضي `kBraveNewsSourceVisitsMin`.
pub const BRAVE_NEWS_SOURCE_VISITS_MIN_DEFAULT: f64 = 0.2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_defaults_match_original() {
        assert_eq!(BRAVE_NEWS_CARD_PEEK_FEATURE_NAME, "BraveNewsCardPeek");
        const { assert!(BRAVE_NEWS_CARD_PEEK_FEATURE_ENABLED_BY_DEFAULT) };
        const { assert!(BRAVE_NEWS_SIDEBAR_FEATURE_ENABLED_BY_DEFAULT) };
        // فرعا Android وغيره كما شرط الأصل.
        assert!(!brave_news_feed_update_enabled_by_default(true));
        assert!(brave_news_feed_update_enabled_by_default(false));
        const { assert!(!BRAVE_NEWS_NEW_USER_OPT_IN_FEATURE_ENABLED_BY_DEFAULT) };
        const { assert!(!BRAVE_SYNC_BRAVE_NEWS_FEATURE_ENABLED_BY_DEFAULT) };
    }

    #[test]
    fn defined_params_match_original_names_and_defaults() {
        // سبعة بارامترات معرّفة فعلًا في features.cc بترتيبها؛
        // الثامن المعلَن (SourceSubscribedMin) بلا تعريف في
        // الأصل فلا يظهر هنا (انظر رأس الوحدة).
        assert_eq!(
            [
                BRAVE_NEWS_MIN_BLOCK_CARDS_PARAM,
                BRAVE_NEWS_MAX_BLOCK_CARDS_PARAM,
                BRAVE_NEWS_POP_SCORE_HALF_LIFE_PARAM,
                BRAVE_NEWS_POP_SCORE_MIN_PARAM,
                BRAVE_NEWS_SOURCE_SUBSCRIBED_BOOST_PARAM,
                BRAVE_NEWS_CHANNEL_SUBSCRIBED_BOOST_PARAM,
                BRAVE_NEWS_SOURCE_VISITS_MIN_PARAM,
            ],
            [
                "min-block-cards",
                "max-block-cards",
                "pop-score-half-life",
                "pop-score-fallback",
                "source-subscribed-boost",
                "channel-subscribed-boost",
                "source-visits-min",
            ]
        );
        assert_eq!(BRAVE_NEWS_MIN_BLOCK_CARDS_DEFAULT, 1);
        assert_eq!(BRAVE_NEWS_MAX_BLOCK_CARDS_DEFAULT, 5);
        assert_eq!(BRAVE_NEWS_POP_SCORE_HALF_LIFE_DEFAULT, 18.0);
        assert_eq!(BRAVE_NEWS_POP_SCORE_MIN_DEFAULT, 0.5);
        assert_eq!(BRAVE_NEWS_SOURCE_SUBSCRIBED_BOOST_DEFAULT, 1.0);
        assert_eq!(BRAVE_NEWS_CHANNEL_SUBSCRIBED_BOOST_DEFAULT, 1.0);
        assert_eq!(BRAVE_NEWS_SOURCE_VISITS_MIN_DEFAULT, 0.2);
    }
}
