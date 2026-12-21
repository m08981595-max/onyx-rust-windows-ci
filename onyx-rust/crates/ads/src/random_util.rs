// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! اهتزاز زمني عشوائي — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_ads/core/internal/common/random/random_util.h`
//! - `components/brave_ads/core/internal/common/random/random_util.cc`
//!
//! باختبارات `random_util_unittest.cc` منعكسة أسفل
//! الملف (قيمة مقيدة للاختبار ونطاق [0.5, 1.5)).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::RandDouble` حدّ محقون (`rand_double` في
//!   [0, 1))؛ لا مصدر عشوائية في هذا الكريت.
//! - قيمة الاختبار العالمية في الأصل
//!   (`g_rand_time_delta_with_jitter_for_testing` مع
//!   `CHECK_IS_TEST`) مدخل صريح هنا
//!   (`for_testing`) بدل حالة عالمية، بنفس القرار:
//!   إن وُجدت رُجعت كما هي.

use std::time::Duration;

const K_MIN_RANDOM_FACTOR: f64 = 0.5;

/// Jitters a time delta by a random factor in
/// [0.5, 1.5). Used to prevent thundering-herd effects
/// when scheduling ads-related timers.
pub fn rand_time_delta_with_jitter(
    time_delta: Duration,
    rand_double: &mut dyn FnMut() -> f64,
    for_testing: Option<Duration>,
) -> Duration {
    if let Some(for_testing) = for_testing {
        return for_testing;
    }

    let random_factor = K_MIN_RANDOM_FACTOR + rand_double();

    Duration::from_secs_f64(time_delta.as_secs_f64() * random_factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// يعكس `ReturnsScopedValueWhenOverrideIsSet`.
    #[test]
    fn returns_scoped_value_when_override_is_set() {
        let mut rand_double = || panic!("override must short-circuit");
        assert_eq!(
            Duration::from_secs(7),
            rand_time_delta_with_jitter(
                Duration::from_secs(42 * 60),
                &mut rand_double,
                Some(Duration::from_secs(7)),
            )
        );
    }

    /// يعكس `ReturnsValueInExpectedRangeWithoutOverride`
    /// و`ScopedOverrideIsRestoredAfterDestruction` عند
    /// طرفي عامل العشوائية.
    #[test]
    fn returns_value_in_expected_range_without_override() {
        let mut low = || 0.0;
        assert_eq!(
            rand_time_delta_with_jitter(Duration::from_secs(100), &mut low, None),
            Duration::from_secs(50)
        );
        let mut high = || 0.999_999;
        let jittered = rand_time_delta_with_jitter(Duration::from_secs(100), &mut high, None);
        assert!(jittered >= Duration::from_secs(50));
        assert!(jittered < Duration::from_secs(150));
    }
}
