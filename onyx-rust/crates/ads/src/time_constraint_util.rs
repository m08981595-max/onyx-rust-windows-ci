// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قيد زمني متدحرج على سجل — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! `components/brave_ads/core/internal/common/time/time_constraint_util.h`
//! و`time_constraint_util.cc`، باختبارات
//! `time_constraint_util_unittest.cc` منعكسة حالة بحالة
//! أسفل الملف. محلي بحت.
//!
//! ## حدود الربط
//! - `base::Time::Now()` (Chromium) حدّ محقون: الآن
//!   ميكروثواني Unix يسلّمها المضيف، والسجل والقيد
//!   بالوحدة نفسها؛ ترتيب الفحص العكسي وحدّ العتبة
//!   (`<=` يكسر) منقولان حرفيًا. ساعة اختبار الأصل
//!   (`AdvanceClockBy`) يقابلها إزاحة الآن المحقون.

/// يقابل `DoesHistoryRespectRollingTimeConstraint`:
/// يفترض السجل مرتبًا زمنيًا كما تعليق هيدر الأصل.
/// `cap` صفر يعني لا قيد زمنيًا أصلًا.
pub fn does_history_respect_rolling_time_constraint(
    history_unix_micros: &[i64],
    time_constraint_micros: i64,
    cap: usize,
    now_unix_micros: i64,
) -> bool {
    if cap == 0 {
        // If the cap is set to 0, then there is no time constraint.
        return true;
    }

    let threshold = now_unix_micros - time_constraint_micros;
    let mut cap = cap;

    for &time in history_unix_micros.iter().rev() {
        if time <= threshold {
            // If the time point is less than or equal to the threshold, the cap has
            // not been reached.
            break;
        }

        cap -= 1;
        if cap == 0 {
            // If the cap is hit, the limit has been reached.
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY_MICROS: i64 = 24 * 60 * 60 * 1_000_000;
    // `test::Now()` في اختبار الأصل: لحظة ثابتة أيًا كانت.
    const NOW: i64 = 1_700_000_000_000_000;

    fn respects(history: &[i64], cap: usize, now: i64) -> bool {
        does_history_respect_rolling_time_constraint(history, DAY_MICROS, cap, now)
    }

    /// يعكس `DoesRespectIfNoHistory`.
    #[test]
    fn no_history() {
        assert!(respects(&[], 1, NOW));
    }

    /// يعكس `DoNotRespectTimeConstraintIfCapIsZero` —
    /// رغم الاسم، الأصل يؤكد `true` (لا قيد).
    #[test]
    fn cap_zero_means_no_constraint() {
        assert!(respects(&[], 0, NOW));
    }

    /// يعكس `DoesRespectTimeConstraintIfNotExceededCap`.
    #[test]
    fn not_exceeded_cap() {
        assert!(respects(&[NOW], 2, NOW));
    }

    /// يعكس `DoesNotRespectTimeConstraintIfExceededCap`.
    #[test]
    fn exceeded_cap() {
        assert!(!respects(&[NOW, NOW], 2, NOW));
    }

    /// يعكس `DoesRespectTimeConstraintIfTimeConstraintHasPassed`.
    #[test]
    fn constraint_has_passed() {
        assert!(respects(&[NOW], 1, NOW + DAY_MICROS));
    }

    /// يعكس `DoesRespectTimeConstraintOnCuspIfNotExceededCap`.
    #[test]
    fn on_cusp_not_exceeded() {
        assert!(respects(&[NOW], 2, NOW + DAY_MICROS - 1_000));
    }

    /// يعكس `DoesNotRespectTimeConstraintOnCuspIfExceededCap`.
    #[test]
    fn on_cusp_exceeded() {
        assert!(!respects(&[NOW], 1, NOW + DAY_MICROS - 1_000));
    }

    /// يعكس
    /// `DoesRespectTimeConstraintIfHistorySizeIsHigherThanRemainingCapAndTimeConstraintHasPassed`.
    #[test]
    fn history_higher_than_cap_but_passed() {
        assert!(respects(&[NOW, NOW], 1, NOW + DAY_MICROS));
    }

    /// يعكس
    /// `DoesNotRespectTimeConstraintIfHistorySizeIsHigherThanRemainingCap`.
    #[test]
    fn history_higher_than_cap() {
        assert!(!respects(&[NOW, NOW], 1, NOW));
    }
}
