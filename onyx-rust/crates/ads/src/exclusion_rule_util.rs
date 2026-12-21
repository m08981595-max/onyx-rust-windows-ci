// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! قواعد استبعاد سقوف التكرار — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/internal/serving/eligible_ads/exclusion_rules/exclusion_rule_util.{h,cc}`
//! - `components/brave_ads/core/internal/common/algorithm/count_if_until_util.h`
//!   (تحميلاه)
//! - الحقول المقروءة فقط من
//!   `components/brave_ads/core/internal/creatives/creative_ad_info.h`
//!   و`components/brave_ads/core/internal/user_engagement/ad_events/ad_event_info.h`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على منطق الأصل كما هو. قرار محلي خالص:
//! عدّ أحداث سابقة مطابقة للنوع والمعرّف داخل قيد زمني،
//! والسقف يُحترم إن كان العدّ دون السقف. لا كتالوج ولا
//! خادم هنا.
//!
//! ## حدود الربط وأمانة سلوكية
//! - `base::Time::Now()` يصل `now_unix_micros` محقونًا،
//!   و`created_at` ميكروثوانٍ Unix، وقيد الوقت
//!   `time_constraint_micros`؛ التحميل بلا قيد في الأصل
//!   (`TimeDelta::FiniteMax()`) هو `None` هنا. المقارنة
//!   `now - created_at < constraint` حرفية، فحدث مستقبلي
//!   فرقه سالب ويُعدّ داخل أي قيد موجب كما الأصل.
//! - قيد صفر أو سقف صفر يعني «يُحترم دائمًا» (`true`) كما
//!   `ShouldAlwaysRespectCap` في الأصل، قبل أي عدّ — فلا
//!   يُفحص `created_at` أصلًا في هذا الفرع.
//! - `CHECK(ad_event.created_at)` في الأصل أول ما في
//!   المتنبئ: حدث بلا وقت إنشاء يوقف فورًا عند زيارته حتى
//!   لو لم يطابق النوع/المعرّف، ما لم يتوقف العدّ قبله
//!   ببلوغ السقف (`count_if_until` يفحص التوقف قبل
//!   المتنبئ). كلاهما محفوظ هنا.
//! - بقية حقول `CreativeAdInfo`/`AdEventInfo` (قيم،
//!   dayparts، geo targets، target URL…) لا يقرأها هذا
//!   المنطق فلا تُنمذج هنا؛ نمذجتها الكاملة لم تُترجم بعد.

use crate::confirmation_type::ConfirmationType;

/// إسقاط حقول `CreativeAdInfo` التي يقرأها هذا المنطق.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreativeAdInfo {
    pub creative_instance_id: String,
    pub creative_set_id: String,
    pub campaign_id: String,
}

/// إسقاط حقول `AdEventInfo` التي يقرأها هذا المنطق.
/// `created_at_unix_micros` مقابل `std::optional<base::Time>`
/// في الأصل.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdEventInfo {
    pub confirmation_type: ConfirmationType,
    pub creative_instance_id: String,
    pub creative_set_id: String,
    pub campaign_id: String,
    pub created_at_unix_micros: Option<i64>,
}

impl Default for AdEventInfo {
    fn default() -> Self {
        Self {
            confirmation_type: ConfirmationType::Undefined,
            creative_instance_id: String::new(),
            creative_set_id: String::new(),
            campaign_id: String::new(),
            created_at_unix_micros: None,
        }
    }
}

/// مقابل `AdEventList`.
pub type AdEventList = Vec<AdEventInfo>;

/// مقابل `count_if_until` بتحميل عدد التوقف: يعدّ المطابق
/// ويتوقف قبل فحص العنصر التالي متى بلغ العدّ `stop_count`
/// (فحص التوقف قبل المتنبئ كما الأصل).
pub fn count_if_until<T>(
    container: &[T],
    predicate: impl Fn(&T) -> bool,
    stop_count: usize,
) -> usize {
    let mut count = 0;
    for element in container {
        if count == stop_count {
            break;
        }
        if predicate(element) {
            count += 1;
        }
    }
    count
}

/// مقابل `count_if_until` بتحميل متنبئ التوقف.
pub fn count_if_until_stop<T>(
    container: &[T],
    predicate: impl Fn(&T) -> bool,
    stop_predicate: impl Fn(usize) -> bool,
) -> usize {
    let mut count = 0;
    for element in container {
        if stop_predicate(count) {
            break;
        }
        if predicate(element) {
            count += 1;
        }
    }
    count
}

/// مقابل `ShouldAlwaysRespectCap` في الأصل.
fn should_always_respect_cap(time_constraint_micros: Option<i64>, cap: usize) -> bool {
    time_constraint_micros == Some(0) || cap == 0
}

fn does_respect_cap(
    ad_events: &AdEventList,
    confirmation_type: ConfirmationType,
    time_constraint_micros: Option<i64>,
    cap: usize,
    now_unix_micros: i64,
    id_matches: impl Fn(&AdEventInfo) -> bool,
) -> bool {
    if should_always_respect_cap(time_constraint_micros, cap) {
        return true;
    }
    let count = count_if_until(
        ad_events,
        |ad_event| {
            // CHECK(ad_event.created_at) أول المتنبئ كما الأصل.
            let created_at = ad_event
                .created_at_unix_micros
                .expect("CHECK failed: ad_event.created_at");
            ad_event.confirmation_type == confirmation_type
                && id_matches(ad_event)
                && time_constraint_micros
                    .is_none_or(|constraint| now_unix_micros - created_at < constraint)
        },
        cap,
    );
    count < cap
}

/// مقابل `DoesRespectCampaignCap` بتحميليه؛ `None` قيدًا هو
/// تحميل `FiniteMax` بلا قيد زمني.
pub fn does_respect_campaign_cap(
    creative_ad: &CreativeAdInfo,
    ad_events: &AdEventList,
    confirmation_type: ConfirmationType,
    time_constraint_micros: Option<i64>,
    cap: usize,
    now_unix_micros: i64,
) -> bool {
    does_respect_cap(
        ad_events,
        confirmation_type,
        time_constraint_micros,
        cap,
        now_unix_micros,
        |ad_event| ad_event.campaign_id == creative_ad.campaign_id,
    )
}

/// مقابل `DoesRespectCreativeSetCap` بتحميليه.
pub fn does_respect_creative_set_cap(
    creative_ad: &CreativeAdInfo,
    ad_events: &AdEventList,
    confirmation_type: ConfirmationType,
    time_constraint_micros: Option<i64>,
    cap: usize,
    now_unix_micros: i64,
) -> bool {
    does_respect_cap(
        ad_events,
        confirmation_type,
        time_constraint_micros,
        cap,
        now_unix_micros,
        |ad_event| ad_event.creative_set_id == creative_ad.creative_set_id,
    )
}

/// مقابل `DoesRespectCreativeCap` بتحميليه.
pub fn does_respect_creative_cap(
    creative_ad: &CreativeAdInfo,
    ad_events: &AdEventList,
    confirmation_type: ConfirmationType,
    time_constraint_micros: Option<i64>,
    cap: usize,
    now_unix_micros: i64,
) -> bool {
    does_respect_cap(
        ad_events,
        confirmation_type,
        time_constraint_micros,
        cap,
        now_unix_micros,
        |ad_event| ad_event.creative_instance_id == creative_ad.creative_instance_id,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000_000_000;
    const HOUR: i64 = 3_600_000_000;

    fn creative() -> CreativeAdInfo {
        CreativeAdInfo {
            creative_instance_id: "instance-1".to_string(),
            creative_set_id: "set-1".to_string(),
            campaign_id: "campaign-1".to_string(),
        }
    }

    fn event(
        confirmation_type: ConfirmationType,
        instance: &str,
        set: &str,
        campaign: &str,
        age_micros: i64,
    ) -> AdEventInfo {
        AdEventInfo {
            confirmation_type,
            creative_instance_id: instance.to_string(),
            creative_set_id: set.to_string(),
            campaign_id: campaign.to_string(),
            created_at_unix_micros: Some(NOW - age_micros),
        }
    }

    #[test]
    fn count_if_until_stops_before_predicate() {
        let numbers: Vec<i32> = (1..=10).collect();
        // مثال رأس الأصل نفسه: زوجي حتى 5.
        assert_eq!(count_if_until(&numbers, |n| n % 2 == 0, 5), 5);
        assert_eq!(count_if_until(&numbers, |n| n % 2 == 0, 0), 0);
        assert_eq!(
            count_if_until_stop(&numbers, |n| n % 2 == 0, |count| count == 5),
            5
        );
        // التوقف يسبق المتنبئ: عنصر بعد بلوغ السقف لا يُفحص.
        let visited = std::cell::Cell::new(0);
        let count = count_if_until(
            &numbers,
            |_| {
                visited.set(visited.get() + 1);
                true
            },
            3,
        );
        assert_eq!(count, 3);
        assert_eq!(visited.get(), 3);
    }

    #[test]
    fn caps_count_only_matching_type_id_and_window() {
        let ad = creative();
        let viewed = ConfirmationType::ViewedImpression;
        let events = vec![
            event(viewed, "instance-1", "set-1", "campaign-1", HOUR / 2),
            event(viewed, "instance-2", "set-1", "campaign-1", HOUR / 2),
            event(
                ConfirmationType::Clicked,
                "instance-1",
                "set-1",
                "campaign-1",
                HOUR / 2,
            ),
            // خارج نافذة الساعة: لا يُعدّ بقيد، ويُعدّ بلا قيد.
            event(viewed, "instance-1", "set-1", "campaign-1", 2 * HOUR),
            event(viewed, "instance-9", "set-9", "campaign-9", HOUR / 2),
        ];
        // حملة: حدثان داخل النافذة.
        assert!(!does_respect_campaign_cap(
            &ad,
            &events,
            viewed,
            Some(HOUR),
            2,
            NOW
        ));
        assert!(does_respect_campaign_cap(
            &ad,
            &events,
            viewed,
            Some(HOUR),
            3,
            NOW
        ));
        // مجموعة: حدثان كذلك. إبداعي: حدث واحد داخل النافذة.
        assert!(!does_respect_creative_set_cap(
            &ad,
            &events,
            viewed,
            Some(HOUR),
            2,
            NOW
        ));
        assert!(does_respect_creative_cap(
            &ad,
            &events,
            viewed,
            Some(HOUR),
            2,
            NOW
        ));
        assert!(!does_respect_creative_cap(
            &ad,
            &events,
            viewed,
            Some(HOUR),
            1,
            NOW
        ));
        // بلا قيد زمني (FiniteMax): القديم يُعدّ أيضًا.
        assert!(!does_respect_creative_cap(
            &ad, &events, viewed, None, 2, NOW
        ));
        // حد النافذة صارم `<`: عمر يساوي القيد لا يُعدّ.
        let boundary = vec![event(viewed, "instance-1", "set-1", "campaign-1", HOUR)];
        assert!(does_respect_campaign_cap(
            &ad,
            &boundary,
            viewed,
            Some(HOUR),
            1,
            NOW
        ));
        // حدث مستقبلي فرقه سالب فيُعدّ كما الأصل.
        let future = vec![event(viewed, "instance-1", "set-1", "campaign-1", -HOUR)];
        assert!(!does_respect_campaign_cap(
            &ad,
            &future,
            viewed,
            Some(HOUR),
            1,
            NOW
        ));
    }

    #[test]
    fn zero_constraint_or_cap_always_respects_without_checking_events() {
        let ad = creative();
        // حدث بلا وقت إنشاء: فرع الاحترام الدائم لا يزوره.
        let events = vec![AdEventInfo::default()];
        assert!(does_respect_campaign_cap(
            &ad,
            &events,
            ConfirmationType::ViewedImpression,
            Some(0),
            5,
            NOW
        ));
        assert!(does_respect_creative_cap(
            &ad,
            &events,
            ConfirmationType::ViewedImpression,
            Some(HOUR),
            0,
            NOW
        ));
    }

    #[test]
    #[should_panic(expected = "CHECK failed: ad_event.created_at")]
    fn missing_created_at_hits_check_even_when_type_differs() {
        let ad = creative();
        let events = vec![AdEventInfo {
            confirmation_type: ConfirmationType::Clicked,
            ..AdEventInfo::default()
        }];
        let _ = does_respect_campaign_cap(
            &ad,
            &events,
            ConfirmationType::ViewedImpression,
            Some(HOUR),
            5,
            NOW,
        );
    }
}
