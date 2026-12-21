// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات وقت Rewards — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_rewards/core/engine/util/time_util.{h,cc}`
//! - تعداد `ActivityMonth` من
//!   `components/brave_rewards/core/mojom/rewards.mojom`
//!   بقيمه كما هي
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على منطق الأصل. جدولة محلية خالصة؛
//! لا خادم ولا وجهة هنا.
//!
//! ## حدود الربط وأمانة سلوكية
//! - `base::Time::Now()` و`LocalExplode` (Chromium) حدود:
//!   الشهر/السنة الحاليان يصلان مفككين محليًا من المضيف،
//!   والطابع الحالي ثوانٍ Unix عشرية كما
//!   `InSecondsFSinceUnixEpoch` ثم قصّ `uint64_t` في
//!   الأصل (سالب/فيض يقصّ كما تحويل C++؛ هنا تشبّع `as`
//!   عند السالب إلى 0 — عيب حدّي مسجل لزمن قبل 1970).
//! - `brave_base::random::Geometric` (vendor، ليست في
//!   اللقطة) حدّ محقون بعقدها: تأخير بالثواني العشرية إلى
//!   ثوانٍ صحيحة `uint64_t`، ثم `base::Seconds` يقصّ إلى
//!   `int64_t` كما الأصل.
//! - التراجع: `delay *= 1 << min(backoff_count, 24)` ثم
//!   الأصغر مع السقف قبل العشوائية، بترتيب الأصل. عدّ
//!   سالب إزاحته سلوك غير معرّف في C++؛ هنا إيقاف فوري
//!   صريح بدل اختراع معنى. ضرب `TimeDelta` في الأصل
//!   يُشبَع عند الفيض؛ هنا تشبّع مماثل بالثوانٍ العشرية.

use std::time::Duration;

/// مقابل `mojom::ActivityMonth` بقيم الـmojom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ActivityMonth {
    Any = -1,
    January = 1,
    February = 2,
    March = 3,
    April = 4,
    May = 5,
    June = 6,
    July = 7,
    August = 8,
    September = 9,
    October = 10,
    November = 11,
    December = 12,
}

/// وقت محلي مفكك بقدر ما يقرأه هذا المنطق
/// (`base::Time::Exploded` في الأصل: شهر 1..=12 وسنة).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalExploded {
    pub year: i32,
    pub month: i32,
}

/// مقابل `GetMonth`: صبّ الشهر المفكك إلى التعداد كما
/// `(mojom::ActivityMonth)exploded.month` في الأصل؛ شهر
/// خارج 1..=12 لا ينتجه `LocalExplode`، وهنا إيقاف فوري
/// بدل قيمة تعداد مخترعة.
pub fn get_month(time: LocalExploded) -> ActivityMonth {
    match time.month {
        1 => ActivityMonth::January,
        2 => ActivityMonth::February,
        3 => ActivityMonth::March,
        4 => ActivityMonth::April,
        5 => ActivityMonth::May,
        6 => ActivityMonth::June,
        7 => ActivityMonth::July,
        8 => ActivityMonth::August,
        9 => ActivityMonth::September,
        10 => ActivityMonth::October,
        11 => ActivityMonth::November,
        12 => ActivityMonth::December,
        month => panic!("Exploded month out of range: {month}"),
    }
}

/// مقابل `GetCurrentMonth`: `now` مفككًا محليًا عند حد
/// الربط.
pub fn get_current_month(now_local: LocalExploded) -> ActivityMonth {
    get_month(now_local)
}

/// مقابل `GetYear`: صبّ السنة المفككة إلى `uint32_t` كما
/// الأصل (سالبة تلتف كما تحويل C++).
pub fn get_year(time: LocalExploded) -> u32 {
    time.year as u32
}

/// مقابل `GetCurrentYear`.
pub fn get_current_year(now_local: LocalExploded) -> u32 {
    get_year(now_local)
}

/// مقابل `GetCurrentTimeStamp`: ثوانٍ Unix العشرية عند
/// حد الربط مقصوصة إلى `uint64_t` كما الأصل.
pub fn get_current_time_stamp(now_unix_seconds_f: f64) -> u64 {
    now_unix_seconds_f as u64
}

/// مقابل `GetRandomizedDelay`: `geometric` حدّ
/// `brave_base::random::Geometric` المحقون.
pub fn get_randomized_delay(delay: Duration, geometric: &dyn Fn(f64) -> u64) -> Duration {
    let seconds = geometric(delay.as_secs_f64());
    // base::Seconds(int64_t) في الأصل: قصّ عند تجاوز int64.
    Duration::from_secs(seconds.min(i64::MAX as u64))
}

/// مقابل `GetRandomizedDelayWithBackoff`.
pub fn get_randomized_delay_with_backoff(
    delay: Duration,
    max_delay: Duration,
    backoff_count: i32,
    geometric: &dyn Fn(f64) -> u64,
) -> Duration {
    assert!(
        backoff_count >= 0,
        "1 << backoff_count سالبًا سلوك غير معرّف في الأصل"
    );
    let factor = 1u64 << backoff_count.min(24);
    let scaled = delay.checked_mul(factor as u32).unwrap_or(Duration::MAX);
    get_randomized_delay(scaled.min(max_delay), geometric)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn month_year_and_timestamp_match_original() {
        let months = [
            ActivityMonth::January,
            ActivityMonth::February,
            ActivityMonth::March,
            ActivityMonth::April,
            ActivityMonth::May,
            ActivityMonth::June,
            ActivityMonth::July,
            ActivityMonth::August,
            ActivityMonth::September,
            ActivityMonth::October,
            ActivityMonth::November,
            ActivityMonth::December,
        ];
        for (index, month) in months.iter().enumerate() {
            let exploded = LocalExploded {
                year: 2026,
                month: index as i32 + 1,
            };
            assert_eq!(get_month(exploded), *month);
            assert_eq!(*month as i32, index as i32 + 1);
        }
        assert_eq!(ActivityMonth::Any as i32, -1);
        let now = LocalExploded {
            year: 2026,
            month: 12,
        };
        assert_eq!(get_current_month(now), ActivityMonth::December);
        assert_eq!(get_year(now), 2026);
        assert_eq!(get_current_year(now), 2026);
        assert_eq!(get_current_time_stamp(1_727_740_800.9), 1_727_740_800);
        assert_eq!(get_current_time_stamp(0.5), 0);
    }

    #[test]
    #[should_panic(expected = "Exploded month out of range: 13")]
    fn exploded_month_out_of_range_panics() {
        let _ = get_month(LocalExploded {
            year: 2026,
            month: 13,
        });
    }

    #[test]
    fn randomized_delay_and_backoff_order_match_original() {
        // حدّ هندسي حتمي: نصف التأخير مقتطعًا، ويسجل مدخله.
        let seen = Cell::new(0.0f64);
        let geometric = |seconds: f64| {
            seen.set(seconds);
            (seconds / 2.0) as u64
        };
        assert_eq!(
            get_randomized_delay(Duration::from_secs(100), &geometric),
            Duration::from_secs(50)
        );
        assert_eq!(seen.get(), 100.0);

        // تراجع 3: ‏10*8=80 دون سقف 1000.
        assert_eq!(
            get_randomized_delay_with_backoff(
                Duration::from_secs(10),
                Duration::from_secs(1000),
                3,
                &geometric
            ),
            Duration::from_secs(40)
        );
        assert_eq!(seen.get(), 80.0);
        // سقف يسبق العشوائية: ‏10*8 مقصوص إلى 60.
        assert_eq!(
            get_randomized_delay_with_backoff(
                Duration::from_secs(10),
                Duration::from_secs(60),
                3,
                &geometric
            ),
            Duration::from_secs(30)
        );
        assert_eq!(seen.get(), 60.0);
        // عدّ فوق 24 يُقصّ إلى 24 كما min في الأصل.
        let _ = get_randomized_delay_with_backoff(
            Duration::from_secs(1),
            Duration::from_secs(u64::MAX / 2),
            100,
            &geometric,
        );
        assert_eq!(seen.get(), (1u64 << 24) as f64);
    }

    #[test]
    #[should_panic(expected = "سلوك غير معرّف في الأصل")]
    fn negative_backoff_count_panics() {
        let _ = get_randomized_delay_with_backoff(
            Duration::from_secs(1),
            Duration::from_secs(10),
            -1,
            &|_| 0,
        );
    }
}
