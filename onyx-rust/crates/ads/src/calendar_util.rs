// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أيام الشهر — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! `components/brave_ads/core/internal/common/calendar/calendar_util.h`
//! و`calendar_util.cc`، باختبارات
//! `calendar_util_unittest.cc` منعكسة حالة بحالة أسفل
//! الملف. محلي بحت.

/// يقابل `IsLeapYear` الداخلي في الأصل: كل رابعة كبيسة،
/// وكل مئوية ليست، وكل أربع مئوية كبيسة (تعليق الأصل).
fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// يقابل `DaysInMonth`: شهر 1-الأساس (1 = يناير)،
//  و`CHECK` الأصل على النطاق إيقاف فوري هنا.
pub fn days_in_month(year: i32, month: i32) -> i32 {
    assert!(
        (1..=12).contains(&month),
        "CHECK(month >= 1 && month <= 12)"
    );
    match month {
        // February: short by design, occasionally less so.
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        // April, June, September, November.
        4 | 6 | 9 | 11 => 30,
        // January, March, May, July, August, October, December.
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // جدولا اختبار الأصل حرفيًا.
    const K_DAYS_IN_NON_LEAP_YEAR: [i32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    const K_DAYS_IN_LEAP_YEAR: [i32; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

    fn assert_year(year: i32, expected: [i32; 12]) {
        for (i, days) in expected.iter().enumerate() {
            assert_eq!(*days, days_in_month(year, i as i32 + 1));
        }
    }

    /// يعكس `TEST(BraveAdsCalendarUtilTest, DaysInMonth)`.
    #[test]
    fn days_in_month_non_leap() {
        assert_year(2021, K_DAYS_IN_NON_LEAP_YEAR);
    }

    /// يعكس `DaysInMonthForLeapYear`.
    #[test]
    fn days_in_month_leap() {
        assert_year(2020, K_DAYS_IN_LEAP_YEAR);
    }

    /// يعكس `DaysInMonthForCenturyNonLeapYear`.
    #[test]
    fn days_in_month_century_non_leap() {
        assert_year(2100, K_DAYS_IN_NON_LEAP_YEAR);
    }

    /// يعكس `DaysInMonthForQuadricentennialLeapYear`.
    #[test]
    fn days_in_month_quadricentennial_leap() {
        assert_year(2000, K_DAYS_IN_LEAP_YEAR);
    }
}
