// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أهلية إيداع تأكيد إعلان — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! `components/brave_ads/core/internal/account/account_util.h`
//! و`account_util.cc`، باختبارات
//! `account_util_unittest.cc` منعكسة حالة بحالة أسفل
//! الملف. قرار محلي فقط: الإيداع نفسه فعل خادمي بوابته
//! خدمتنا المقابلة (NeedsOwnService عند المستدعي)، لا
//! وجهة/مفتاح Brave هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `ShouldReportMetric` (`internal/ads_core/ads_core_util`)
//!   و`UserHasJoinedBraveRewards`/`IsNewTabPageAdsEnabled`
//!   (`internal/settings/settings`) لم تُترجم بعد؛ حدود
//!   محقونة بأسماء أصولها في [`AccountUtilBoundary`]،
//!   وقيمها عندنا قرارات بروفايل محلية لا حالة Brave.
//! - تعدادا الـmojom من [`crate::ad_info::AdType`] و
//!   [`crate::confirmation_type::ConfirmationType`]
//!   المترجمين بقيمهما.
//! - `NOTREACHED` لنوع `kUndefined` عند غير مستخدم
//!   Rewards: إيقاف فوري كما الأصل؛ المستدعي عندنا
//!   يرفض النوع غير المعرف typed قبل بلوغه.

use crate::ad_info::AdType;
use crate::confirmation_type::ConfirmationType;

/// حد ما يقرأه الأصل من AdsCore والإعدادات، بدوال
/// بأسماء أصولها.
pub trait AccountUtilBoundary {
    /// `ShouldReportMetric(creative_instance_id)`.
    fn should_report_metric(&self, creative_instance_id: &str) -> bool;
    /// `UserHasJoinedBraveRewards()` — عندنا: انضم
    /// المستخدم لخدمة مكافآتنا المقابلة محليًا.
    fn user_has_joined_rewards(&self) -> bool;
    /// `IsNewTabPageAdsEnabled()`.
    fn is_new_tab_page_ads_enabled(&self) -> bool;
}

/// يقابل `IsAllowedToDeposit` بترتيب فروعه حرفيًا.
pub fn is_allowed_to_deposit(
    boundary: &dyn AccountUtilBoundary,
    creative_instance_id: &str,
    mojom_ad_type: AdType,
    mojom_confirmation_type: ConfirmationType,
) -> bool {
    if mojom_ad_type == AdType::NewTabPageAd && !boundary.should_report_metric(creative_instance_id)
    {
        // Do not allow deposits for new tab page ads if we should not report
        // metrics for the given creative instance.
        return false;
    }

    if boundary.user_has_joined_rewards() {
        // Always allow deposits for Rewards users.
        return true;
    }

    // Evaluate deposit eligibility for non-Rewards users based on ad type and
    // other conditions.
    match mojom_ad_type {
        AdType::NewTabPageAd => {
            // Only allow deposits for non-Rewards users who have new tab page ads
            // enabled.
            boundary.is_new_tab_page_ads_enabled()
        }
        AdType::NotificationAd => {
            // Never allow deposits because notification ads cannot be enabled
            // without joining Brave Rewards.
            false
        }
        AdType::SearchResultAd => {
            // Only allow conversion deposits for non-Rewards users.
            mojom_confirmation_type == ConfirmationType::Conversion
        }
        AdType::Undefined => {
            panic!(
                "NOTREACHED: Unexpected value for mojom::AdType: {}",
                mojom_ad_type as i32
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `test::kCreativeInstanceId` قيمة ثابتة في اختبار
    // الأصل؛ حدّنا لا يقرأها إلا عبر should_report_metric.
    const CREATIVE_INSTANCE_ID: &str = "creative-instance-id";

    struct TestBoundary {
        should_report_metric: bool,
        joined_rewards: bool,
        new_tab_page_ads_enabled: bool,
    }

    impl AccountUtilBoundary for TestBoundary {
        fn should_report_metric(&self, _creative_instance_id: &str) -> bool {
            self.should_report_metric
        }
        fn user_has_joined_rewards(&self) -> bool {
            self.joined_rewards
        }
        fn is_new_tab_page_ads_enabled(&self) -> bool {
            self.new_tab_page_ads_enabled
        }
    }

    // حلقات الأصل: `i < kMaxValue` تستبعد آخر قيمة من
    // كل تعداد؛ الأنواع هنا بقيم الـmojom نفسها.
    const AD_TYPES_BELOW_MAX: [AdType; 3] = [
        AdType::Undefined,
        AdType::NotificationAd,
        AdType::NewTabPageAd,
    ];
    const CONFIRMATION_TYPES_BELOW_MAX: [ConfirmationType; 14] = [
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
    ];

    fn boundary(joined: bool, ntp_enabled: bool, report: bool) -> TestBoundary {
        TestBoundary {
            should_report_metric: report,
            joined_rewards: joined,
            new_tab_page_ads_enabled: ntp_enabled,
        }
    }

    /// يعكس `AlwaysAllowDepositsForRewardsUser` بحلقتيه.
    #[test]
    fn always_allow_for_rewards_user() {
        let boundary = boundary(true, true, true);
        for ad_type in AD_TYPES_BELOW_MAX {
            for confirmation_type in CONFIRMATION_TYPES_BELOW_MAX {
                assert!(is_allowed_to_deposit(
                    &boundary,
                    CREATIVE_INSTANCE_ID,
                    ad_type,
                    confirmation_type
                ));
            }
        }
    }

    /// يعكس `AllowNewTabPageAdDepositsForNonRewardsUser`.
    #[test]
    fn allow_new_tab_page_for_non_rewards_user() {
        // DisableBraveRewards في الأصل.
        let boundary = boundary(false, true, true);
        for confirmation_type in CONFIRMATION_TYPES_BELOW_MAX {
            assert!(is_allowed_to_deposit(
                &boundary,
                CREATIVE_INSTANCE_ID,
                AdType::NewTabPageAd,
                confirmation_type
            ));
        }
    }

    /// يعكس حالتي تعطيل خلفيات التبويب الجديد/المموّل:
    /// كلتاهما تجعل `IsNewTabPageAdsEnabled` كاذبة.
    #[test]
    fn do_not_allow_new_tab_page_when_disabled() {
        let boundary = boundary(false, false, true);
        for confirmation_type in CONFIRMATION_TYPES_BELOW_MAX {
            assert!(!is_allowed_to_deposit(
                &boundary,
                CREATIVE_INSTANCE_ID,
                AdType::NewTabPageAd,
                confirmation_type
            ));
        }
    }

    /// يعكس
    /// `DoNotAllowNewTabPageAdDepositsForNonRewardsUserWhenMetricTypeIsDisabled`.
    #[test]
    fn do_not_allow_new_tab_page_when_metric_disabled() {
        let boundary = boundary(false, true, false);
        for confirmation_type in CONFIRMATION_TYPES_BELOW_MAX {
            assert!(!is_allowed_to_deposit(
                &boundary,
                CREATIVE_INSTANCE_ID,
                AdType::NewTabPageAd,
                confirmation_type
            ));
        }
    }

    /// يعكس `DoNotAllowNotificationAdDepositsForNonRewardsUser`.
    #[test]
    fn do_not_allow_notification_for_non_rewards_user() {
        let boundary = boundary(false, true, true);
        for confirmation_type in CONFIRMATION_TYPES_BELOW_MAX {
            assert!(!is_allowed_to_deposit(
                &boundary,
                CREATIVE_INSTANCE_ID,
                AdType::NotificationAd,
                confirmation_type
            ));
        }
    }

    /// يعكس `OnlyAllowSearchResultAdConversionDepositForNonRewardsUser`.
    #[test]
    fn only_search_result_conversion_for_non_rewards_user() {
        let boundary = boundary(false, true, true);
        for confirmation_type in CONFIRMATION_TYPES_BELOW_MAX {
            assert_eq!(
                is_allowed_to_deposit(
                    &boundary,
                    CREATIVE_INSTANCE_ID,
                    AdType::SearchResultAd,
                    confirmation_type
                ),
                confirmation_type == ConfirmationType::Conversion
            );
        }
    }
}
