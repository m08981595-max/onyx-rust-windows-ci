// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! تنسيق وقت ودود لعرض Ads الداخلي — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/internal/common/time/time_formatting_util.h`
//! - `components/brave_ads/core/internal/common/time/time_formatting_util.cc`
//!
//! باختبارات تعكس حالات `time_formatting_util_
//! unittest.cc` (ISO حافظ للخصوصية، مدة تقريبية
//! بوحداتها، أسلوب الجملة). تنسيق محلي بحت؛ لا خدمة
//! ولا وجهة هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - تنسيقات ICU في الأصل (`TimeFormatFriendlyDate
//!   AndTime`/`TimeDurationFormatWithSeconds`/
//!   `TimeFormatTimeOfDayWithMilliseconds`) حدود مضيف
//!   في [`AdsTimeFormattingBoundary`]؛ قرارات الاختيار
//!   والبادئات والقالب `$1$2 at $3` هنا حرفية، وفشل
//!   تنسيق المدة يرجع للطويل كما الأصل.
//! - `base::Time::Now` حدّ [`AdsTimeBoundary`] من
//!   [`crate::time_util`] بمللي Unix.

use std::time::Duration;

use crate::time_util::AdsTimeBoundary;

/// حدّ مضيف لتنسيقات ICU.
pub trait AdsTimeFormattingBoundary: AdsTimeBoundary {
    /// يقابل `base::TimeFormatFriendlyDateAndTime`.
    fn format_friendly_date_and_time(&self, unix_ms: i64) -> String;
    /// يقابل `base::TimeDurationFormatWithSeconds`
    /// بعرض `DURATION_WIDTH_WIDE`؛ `None` عند فشله.
    fn format_duration_with_seconds(&self, delta: Duration) -> Option<String>;
    /// يقابل `base::TimeFormatTimeOfDayWithMilliseconds`.
    fn format_time_of_day_with_milliseconds(&self, unix_ms: i64) -> String;
}

// Returns a long human-readable date and time, e.g., "on Tuesday, 5 May 2020
// at 2:44:30 PM". If `use_sentence_style` is false, omits the leading "on ".
// (تعليق الأصل حرفيًا)
pub fn long_friendly_date_and_time<B: AdsTimeFormattingBoundary>(
    boundary: &B,
    time_ms: i64,
    use_sentence_style: bool,
) -> String {
    let friendly_date_and_time = boundary.format_friendly_date_and_time(time_ms);
    // Show date and time as "on Tuesday, 5 May 2020 at 2:44:30 PM" if over
    // 1 day
    format!(
        "{}{}",
        if use_sentence_style { "on " } else { "" },
        friendly_date_and_time
    )
}

// Returns a human-readable date and time. If `time` is more than a day away,
// delegates to `LongFriendlyDateAndTime`. Otherwise returns a duration-style
// string, e.g., "in 0 hours, 21 minutes, 58 seconds at 15:07:30.568". If
// `use_sentence_style` is false, omits the leading "in ".
pub fn friendly_date_and_time<B: AdsTimeFormattingBoundary>(
    boundary: &B,
    time_ms: i64,
    use_sentence_style: bool,
) -> String {
    let delta_ms = time_ms - boundary.now_unix_ms();
    let delta_ms = if delta_ms < 0 { 0 } else { delta_ms };

    if delta_ms / (24 * 60 * 60 * 1000) > 0 {
        return long_friendly_date_and_time(boundary, time_ms, use_sentence_style);
    }

    // Show date and time as "in 0 hours, 21 minutes, 58 seconds at
    // 15:07:30.568"
    let Some(time_duration) =
        boundary.format_duration_with_seconds(Duration::from_millis(delta_ms as u64))
    else {
        return long_friendly_date_and_time(boundary, time_ms, true);
    };

    let time_of_day = boundary.format_time_of_day_with_milliseconds(time_ms);

    format!(
        "{}{} at {}",
        if use_sentence_style { "in " } else { "" },
        time_duration,
        time_of_day
    )
}

// Formats a time compliant with ISO 8601 in UTC, e.g.,
// "2020-12-31T23:00:00.000Z", with fixed values for minutes, seconds,
// milliseconds, and time zone. (تعليق الأصل حرفيًا)
pub fn time_to_privacy_preserving_iso8601<B: AdsTimeBoundary>(
    boundary: &B,
    time_ms: i64,
) -> String {
    let exploded = boundary.utc_explode(time_ms);
    format!(
        "{:04}-{:02}-{:02}T{:02}:00:00.000Z",
        exploded.year, exploded.month, exploded.day_of_month, exploded.hour
    )
}

// Returns the single largest applicable unit of `delta`, e.g., "3 days",
// "1 hour", "5 minutes", or "less than a minute". (تعليق الأصل حرفيًا)
pub fn format_approximate_duration(delta: Duration) -> String {
    let days = delta.as_secs() / (24 * 60 * 60);
    if days >= 1 {
        return format!("{} day{}", days, if days == 1 { "" } else { "s" });
    }
    let hours = delta.as_secs() / (60 * 60);
    if hours >= 1 {
        return format!("{} hour{}", hours, if hours == 1 { "" } else { "s" });
    }
    let minutes = delta.as_secs() / 60;
    if minutes >= 1 {
        return format!("{} minute{}", minutes, if minutes == 1 { "" } else { "s" });
    }
    "less than a minute".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time_util::test_boundary::{unix_ms, UtcBoundary};
    use crate::time_util::Exploded;

    struct FormattingBoundary {
        inner: UtcBoundary,
        duration_ok: bool,
    }

    impl AdsTimeBoundary for FormattingBoundary {
        fn now_unix_ms(&self) -> i64 {
            self.inner.now_unix_ms()
        }
        fn local_explode(&self, unix_ms: i64) -> Exploded {
            self.inner.local_explode(unix_ms)
        }
        fn utc_explode(&self, unix_ms: i64) -> Exploded {
            self.inner.utc_explode(unix_ms)
        }
        fn local_midnight(&self, unix_ms: i64) -> i64 {
            self.inner.local_midnight(unix_ms)
        }
    }

    impl AdsTimeFormattingBoundary for FormattingBoundary {
        fn format_friendly_date_and_time(&self, _unix_ms: i64) -> String {
            "Tuesday, 5 May 2020 at 2:44:30 PM".to_string()
        }
        fn format_duration_with_seconds(&self, _delta: Duration) -> Option<String> {
            if self.duration_ok {
                Some("0 hours, 21 minutes, 58 seconds".to_string())
            } else {
                None
            }
        }
        fn format_time_of_day_with_milliseconds(&self, _unix_ms: i64) -> String {
            "15:07:30.568".to_string()
        }
    }

    fn make_boundary(now_ms: i64, duration_ok: bool) -> FormattingBoundary {
        FormattingBoundary {
            inner: UtcBoundary { now_ms },
            duration_ok,
        }
    }

    #[test]
    fn privacy_preserving_iso8601_truncates_to_hour() {
        let boundary = make_boundary(0, true);
        assert_eq!(
            time_to_privacy_preserving_iso8601(&boundary, unix_ms(2020, 12, 31, 23, 59, 59)),
            "2020-12-31T23:00:00.000Z"
        );
    }

    #[test]
    fn approximate_duration_units() {
        assert_eq!(
            format_approximate_duration(Duration::from_secs(24 * 60 * 60)),
            "1 day"
        );
        assert_eq!(
            format_approximate_duration(Duration::from_secs(3 * 24 * 60 * 60)),
            "3 days"
        );
        assert_eq!(
            format_approximate_duration(Duration::from_secs(3600)),
            "1 hour"
        );
        assert_eq!(
            format_approximate_duration(Duration::from_secs(5 * 3600)),
            "5 hours"
        );
        assert_eq!(
            format_approximate_duration(Duration::from_secs(60)),
            "1 minute"
        );
        assert_eq!(
            format_approximate_duration(Duration::from_secs(5 * 60)),
            "5 minutes"
        );
        assert_eq!(
            format_approximate_duration(Duration::from_secs(59)),
            "less than a minute"
        );
    }

    #[test]
    fn friendly_sentence_style_and_fallbacks() {
        let now = unix_ms(2020, 5, 5, 14, 44, 30);
        let boundary = make_boundary(now, true);
        // أكثر من يوم: الصيغة الطويلة ببادئة on.
        assert_eq!(
            friendly_date_and_time(&boundary, now + 2 * 24 * 3600 * 1000, true),
            "on Tuesday, 5 May 2020 at 2:44:30 PM"
        );
        assert_eq!(
            long_friendly_date_and_time(&boundary, now, false),
            "Tuesday, 5 May 2020 at 2:44:30 PM"
        );
        // داخل اليوم: مدة + وقت.
        assert_eq!(
            friendly_date_and_time(&boundary, now + 21 * 60 * 1000, true),
            "in 0 hours, 21 minutes, 58 seconds at 15:07:30.568"
        );
        assert_eq!(
            friendly_date_and_time(&boundary, now + 21 * 60 * 1000, false),
            "0 hours, 21 minutes, 58 seconds at 15:07:30.568"
        );
        // ماضٍ: delta تُصفَّر فلا صيغة طويلة.
        assert!(friendly_date_and_time(&boundary, now - 1000, true).starts_with("in "));
        // فشل تنسيق المدة: رجوع للطويل بأسلوب جملة دائمًا.
        let failing = make_boundary(now, false);
        assert_eq!(
            friendly_date_and_time(&failing, now + 60_000, false),
            "on Tuesday, 5 May 2020 at 2:44:30 PM"
        );
    }
}
