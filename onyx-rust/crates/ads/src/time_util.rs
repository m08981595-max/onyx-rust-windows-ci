// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! أدوات وقت محلي لحدود الشهر — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/internal/common/time/time_util.h`
//! - `components/brave_ads/core/internal/common/time/time_util.cc`
//!
//! باختبارات تعكس حالات `time_util_unittest.cc`
//! (دقائق منذ منتصف الليل، بدايات/نهايات الشهر الحالي
//! والسابق، سنة كبيسة وعادية) على حدّ زمني UTC ثابت.
//! حساب محلي بحت؛ لا خدمة ولا وجهة هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::Time`/`LocalExplode`/`LocalMidnight`/
//!   `Time::Now` حدود مضيف في [`AdsTimeBoundary`]
//!   بمللي ثانية Unix؛ المنطقة الزمنية والتوقيت
//!   الصيفي عند المضيف كما في الأصل تمامًا، والحساب
//!   هنا (طرح/جمع أيام ثم سناب لمنتصف الليل) حرفي.
//! - `DaysInMonth` من [`crate::calendar_util`]
//!   المترجمة سابقًا.

use crate::calendar_util::days_in_month;

/// يقابل `base::Time::Exploded` بالحقول التي تلمسها
/// هذه الوحدة ووحدة التنسيق.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Exploded {
    pub year: i32,
    pub month: i32,
    pub day_of_month: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
    pub millisecond: i32,
}

/// حدّ المضيف الزمني.
pub trait AdsTimeBoundary {
    /// يقابل `base::Time::Now()` بمللي Unix.
    fn now_unix_ms(&self) -> i64;
    /// يقابل `time.LocalExplode(&exploded)`.
    fn local_explode(&self, unix_ms: i64) -> Exploded;
    /// يقابل `time.UTCExplode(&exploded)`.
    fn utc_explode(&self, unix_ms: i64) -> Exploded;
    /// يقابل `time.LocalMidnight()`.
    fn local_midnight(&self, unix_ms: i64) -> i64;
}

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

// Returns the number of minutes elapsed since local midnight for `time`.
// (تعليق الأصل حرفيًا)
pub fn minutes_elapsed_since_local_midnight<B: AdsTimeBoundary>(boundary: &B, time_ms: i64) -> i64 {
    // Explode into local time so the hour and minute fields reflect the wall
    // clock in the device's timezone. Seconds and milliseconds are
    // intentionally excluded; elapsed minutes are truncated, not rounded.
    let exploded = boundary.local_explode(time_ms);
    i64::from(exploded.hour) * 60 + i64::from(exploded.minute)
}

// Returns midnight on the first day of the current calendar month in local
// time, e.g., 2020-11-01 00:00:00.000 local when now is in November 2020.
pub fn local_time_at_beginning_of_this_month<B: AdsTimeBoundary>(boundary: &B) -> i64 {
    // Subtract enough days to rewind to day 1, then snap to local midnight.
    // Arithmetic is done on the raw wall-clock time so that `LocalMidnight`
    // resolves any daylight saving time offset on the target date.
    let now = boundary.now_unix_ms();
    let exploded = boundary.local_explode(now);
    let days_elapsed_this_month = i64::from(exploded.day_of_month - 1);
    boundary.local_midnight(now - days_elapsed_this_month * DAY_MS)
}

// Returns 23:59:59.999 on the last day of the current calendar month in
// local time, e.g., 2020-11-30 23:59:59.999 local when now is in
// November 2020.
pub fn local_time_at_end_of_this_month<B: AdsTimeBoundary>(boundary: &B) -> i64 {
    // Advance to the first moment of next month, snap to local midnight, then
    // step back 1 millisecond to land at 23:59:59.999 on the last day of
    // this month. Crossing into next month before snapping ensures
    // `LocalMidnight` handles any daylight saving time transition on the
    // last day correctly.
    let now = boundary.now_unix_ms();
    let exploded = boundary.local_explode(now);
    let days_remaining_in_month =
        days_in_month(exploded.year, exploded.month) - exploded.day_of_month;
    let days_to_start_of_next_month = i64::from(days_remaining_in_month + 1);
    boundary.local_midnight(now + days_to_start_of_next_month * DAY_MS) - 1
}

// Returns midnight on the first day of the previous calendar month in local
// time, e.g., 2020-10-01 00:00:00.000 local when now is in November 2020.
pub fn local_time_at_beginning_of_previous_month<B: AdsTimeBoundary>(boundary: &B) -> i64 {
    // Derive the previous month's year and day count from the
    // already-computed beginning of this month, then subtract that many days
    // and snap to local midnight. Anchoring the subtraction to a known
    // midnight (day 1 of this month) keeps the arithmetic simple and
    // daylight saving time safe.
    let beginning_of_this_month = local_time_at_beginning_of_this_month(boundary);
    let mut exploded = boundary.local_explode(beginning_of_this_month);
    exploded.month -= 1;
    if exploded.month == 0 {
        exploded.month = 12;
        exploded.year -= 1;
    }
    let days_in_previous_month = i64::from(days_in_month(exploded.year, exploded.month));
    boundary.local_midnight(beginning_of_this_month - days_in_previous_month * DAY_MS)
}

// Returns 23:59:59.999 on the last day of the previous calendar month in
// local time, e.g., 2020-10-31 23:59:59.999 local when now is in
// November 2020.
pub fn local_time_at_end_of_previous_month<B: AdsTimeBoundary>(boundary: &B) -> i64 {
    // The millisecond before the beginning of this month is the last moment
    // of the previous month.
    local_time_at_beginning_of_this_month(boundary) - 1
}

#[cfg(test)]
pub(crate) mod test_boundary {
    use super::*;

    /// حدّ UTC ثابت للاختبار: تفكيك تقويمي قياسي.
    pub struct UtcBoundary {
        pub now_ms: i64,
    }

    pub fn unix_ms(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> i64 {
        // أيام منذ Unix epoch بخوارزمية civil-from-days العكسية.
        let y = if month <= 2 { year - 1 } else { year };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let mp = (month + 9) % 12;
        let doy = (153 * mp + 2) / 5 + day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146097 + doe - 719468;
        ((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000
    }

    fn explode(unix_ms_value: i64) -> Exploded {
        let days = unix_ms_value.div_euclid(DAY_MS);
        let mut rem = unix_ms_value.rem_euclid(DAY_MS);
        let hour = rem / 3_600_000;
        rem %= 3_600_000;
        let minute = rem / 60_000;
        rem %= 60_000;
        let second = rem / 1000;
        let millisecond = rem % 1000;
        // civil-from-days (Howard Hinnant).
        let z = days + 719468;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if month <= 2 { y + 1 } else { y };
        Exploded {
            year: year as i32,
            month: month as i32,
            day_of_month: day as i32,
            hour: hour as i32,
            minute: minute as i32,
            second: second as i32,
            millisecond: millisecond as i32,
        }
    }

    impl AdsTimeBoundary for UtcBoundary {
        fn now_unix_ms(&self) -> i64 {
            self.now_ms
        }
        fn local_explode(&self, unix_ms: i64) -> Exploded {
            explode(unix_ms)
        }
        fn utc_explode(&self, unix_ms: i64) -> Exploded {
            explode(unix_ms)
        }
        fn local_midnight(&self, unix_ms: i64) -> i64 {
            unix_ms.div_euclid(DAY_MS) * DAY_MS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_boundary::{unix_ms, UtcBoundary};
    use super::*;

    #[test]
    fn minutes_elapsed_since_local_midnight_cases() {
        let boundary = UtcBoundary { now_ms: 0 };
        assert_eq!(
            minutes_elapsed_since_local_midnight(&boundary, unix_ms(2020, 11, 5, 0, 0, 0)),
            0
        );
        assert_eq!(
            minutes_elapsed_since_local_midnight(&boundary, unix_ms(2020, 11, 5, 14, 44, 30)),
            14 * 60 + 44
        );
        assert_eq!(
            minutes_elapsed_since_local_midnight(&boundary, unix_ms(2020, 11, 5, 23, 59, 59)),
            23 * 60 + 59
        );
    }

    #[test]
    fn month_boundaries_november_2020() {
        let boundary = UtcBoundary {
            now_ms: unix_ms(2020, 11, 15, 12, 30, 0),
        };
        assert_eq!(
            local_time_at_beginning_of_this_month(&boundary),
            unix_ms(2020, 11, 1, 0, 0, 0)
        );
        assert_eq!(
            local_time_at_end_of_this_month(&boundary),
            unix_ms(2020, 12, 1, 0, 0, 0) - 1
        );
        assert_eq!(
            local_time_at_beginning_of_previous_month(&boundary),
            unix_ms(2020, 10, 1, 0, 0, 0)
        );
        assert_eq!(
            local_time_at_end_of_previous_month(&boundary),
            unix_ms(2020, 11, 1, 0, 0, 0) - 1
        );
    }

    #[test]
    fn month_boundaries_january_and_leap_february() {
        let january = UtcBoundary {
            now_ms: unix_ms(2021, 1, 1, 0, 0, 0),
        };
        assert_eq!(
            local_time_at_beginning_of_previous_month(&january),
            unix_ms(2020, 12, 1, 0, 0, 0)
        );
        // سنة كبيسة: فبراير 2020 نهايته 29.
        let leap = UtcBoundary {
            now_ms: unix_ms(2020, 2, 10, 8, 0, 0),
        };
        assert_eq!(
            local_time_at_end_of_this_month(&leap),
            unix_ms(2020, 3, 1, 0, 0, 0) - 1
        );
        // سنة عادية: فبراير 2021 نهايته 28.
        let common = UtcBoundary {
            now_ms: unix_ms(2021, 2, 10, 8, 0, 0),
        };
        assert_eq!(
            local_time_at_end_of_this_month(&common),
            unix_ms(2021, 3, 1, 0, 0, 0) - 1
        );
        assert_eq!(
            local_time_at_end_of_previous_month(&common),
            unix_ms(2021, 2, 1, 0, 0, 0) - 1
        );
    }
}
