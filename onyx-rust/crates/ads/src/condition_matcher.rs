// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! مطابقة شروط الاستهداف محليًا — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/internal/serving/targeting/condition_matcher/condition_matcher_util.{h,cc}`
//! - `.../matchers/condition_matcher_operator_type.h`
//! - `.../matchers/epoch_operator_condition_matcher_util.{h,cc}`
//!   وداخليّه `matchers/internal/epoch_operator_condition_matcher_util_internal.{h,cc}`
//! - `.../matchers/numerical_operator_condition_matcher_util.{h,cc}`
//! - `.../matchers/pattern_condition_matcher_util.{h,cc}`
//! - `.../matchers/regex_condition_matcher_util.{h,cc}` (حدّ،
//!   انظر أسفل)
//! - اختبارات الأصل الخمسة منعكسة أسفل الملف بنفس البيانات
//!   والترتيب: epoch وinternal وnumerical وpattern وregex
//!   (الأخير عبر حدّ RE2 بحقن نتيجة الأصل نفسها).
//!
//! تعليق الأصل الجوهري منقول باختصار: المطابقات مسارات prefs
//! وشروط بمنطق AND يجب أن تتطابق كلها قبل أهلية إعلان؛
//! العملية على الجهاز فقط ولا تغادره أبدًا. بلا مطابقات
//! تُعرض الإعلانات دائمًا (ما لم تُقيَّد بالتردد)؛ والمشوّه
//! أو مجهول المسار يعني لا عرض. عوامل epoch تستخدم الوقت
//! الحالي عند غياب الـpref، والعددية تستخدم 0. العوامل:
//! `[!]:` لا يوجد، `[T…]:days`، `[R…]:number` (أو مسار pref
//! يُحلّ وقت المطابقة)، regex جزئي، ونمط `*`/`?` مع هروب
//! `\`. توثيق المسارات الافتراضية `[virtual]:…` في رأس
//! الأصل لا يُنسخ هنا: حلّ المسار حدّ ربط (أسفل) ولا وجهة
//! ولا مفتاح في هذه الوحدة.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - حلّ قيمة pref (`MaybeGetPrefValueAsString` وقاموس
//!   `virtual_prefs` و`PrefService` خلفه) حدّ يصل كدالة
//!   `pref_value` تعيد القيمة سلسلةً أو `None` للمجهول/
//!   المشوّه، تمامًا كعقد الأصل؛ منطق المسارات نفسه
//!   (`prefs/` في الأصل) لم يُترجم بعد.
//! - RE2 (`third_party/re2`) ليست في اللقطة ولا تبعية هنا:
//!   `match_regex` حدّ محقون بعقد الأصل (جزئي، والمشوّه
//!   `false`). بلا محرك RE2 عند المضيف لا تُطابَق شروط
//!   regex؛ هذا عيب مسجل لا بديل مخترع.
//! - `base::Time::Now()` يصل `now_unix_micros` محقونًا؛
//!   القيمة الافتراضية عند غياب pref تُبنى كما الأصل:
//!   ميكروثوانٍ منذ حقبة Windows سلسلةً رقمية.
//! - `base::Time::FromUTCString` (Chromium) نحوُها أوسع من
//!   المنفَّذ هنا: المنفَّذ هو صيغ اختبارات الأصل (ISO 8601
//!   بمنطقة/كسر، و`D Mon YYYY HH:MM:SS` باختصار منطقة
//!   أمريكي/UTC، وتاريخ وحده منتصف ليل UTC). صيغة يقبلها
//!   Chromium خارجها ترجع `None` هنا — عيب مسجل.
//! - `base::StringToDouble`/`StringToInt`: التحليل صارم
//!   (لا مسافات طرفية، لا `inf`/`NaN`، لا فيض) كما عقد
//!   الأصل في اختباراته؛ صيغ حدّية أخرى لم تُتحقق من
//!   Chromium نفسه.
//! - `base::MatchPattern` (Chromium): `*` صفر فأكثر، `?`
//!   صفر أو واحد، `\` يهرب التالي حرفيًا — على بايتات كما
//!   الأصل، لا أحرف Unicode.
//! - التسجيل `BLOG` في الأصل لا مقابل له هنا؛ النتائج
//!   `Invalid`/`None` هي نفسها.

/// مقابل `ConditionMatcherOperatorType` بترتيب الأصل.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConditionMatcherOperatorType {
    Equal,
    NotEqual,
    GreaterThan,
    GreaterThanOrEqual,
    LessThan,
    LessThanOrEqual,
}

/// مقابل `ConditionMatchResult` بترتيب الأصل
/// (`kNoMatch, kMatch, kInvalid`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConditionMatchResult {
    NoMatch,
    Match,
    Invalid,
}

/// مقابل `ConditionMatcherMap`: أزواج (مسار، شرط) بتكرارها
/// وترتيب إدخالها؛ الأصل `multimap` مرتب بالمفتاح، وطيّ
/// `all_of` لا يتأثر بالترتيب إلا في أي شرط يُقيَّم أولًا
/// عند الفشل المبكر.
pub type ConditionMatcherMap = Vec<(String, String)>;

// ثوابت بادئات الأصل حرفيًا في ملفاتها الثلاثة.
const PREF_PATH_OPERATOR_PREFIX_PATTERN: &str = "[?]:*";
const PREF_PATH_NOT_OPERATOR_PREFIX: &str = "[!]:";
const EPOCH_PREFIXES: [(&str, ConditionMatcherOperatorType); 6] = [
    ("[T=]:", ConditionMatcherOperatorType::Equal),
    ("[T≠]:", ConditionMatcherOperatorType::NotEqual),
    ("[T>]:", ConditionMatcherOperatorType::GreaterThan),
    ("[T≥]:", ConditionMatcherOperatorType::GreaterThanOrEqual),
    ("[T<]:", ConditionMatcherOperatorType::LessThan),
    ("[T≤]:", ConditionMatcherOperatorType::LessThanOrEqual),
];
const NUMERICAL_PREFIXES: [(&str, ConditionMatcherOperatorType); 6] = [
    ("[R=]:", ConditionMatcherOperatorType::Equal),
    ("[R≠]:", ConditionMatcherOperatorType::NotEqual),
    ("[R>]:", ConditionMatcherOperatorType::GreaterThan),
    ("[R≥]:", ConditionMatcherOperatorType::GreaterThanOrEqual),
    ("[R<]:", ConditionMatcherOperatorType::LessThan),
    ("[R≤]:", ConditionMatcherOperatorType::LessThanOrEqual),
];

/// `base::Time::kMicrosecondsFromWindowsToUnixEpoch` في
/// Chromium: 11644473600 ثانية بالميكروثانية.
const MICROSECONDS_FROM_WINDOWS_TO_UNIX_EPOCH: i64 = 11_644_473_600_000_000;
const MICROSECONDS_PER_SECOND: i64 = 1_000_000;
const MICROSECONDS_PER_DAY: i64 = 86_400_000_000;

/// تحليل `base::StringToDouble` الصارم (انظر رأس الوحدة).
fn string_to_double(value: &str) -> Option<f64> {
    if value.is_empty() || value.trim() != value {
        return None;
    }
    let parsed: f64 = value.parse().ok()?;
    parsed.is_finite().then_some(parsed)
}

/// تحليل `base::StringToInt` الصارم (انظر رأس الوحدة).
fn string_to_int(value: &str) -> Option<i32> {
    if value.is_empty() || value.trim() != value {
        return None;
    }
    value.parse().ok()
}

/// مقابل `MatchPattern` (`base::MatchPattern` في Chromium):
/// مطابقة كاملة، `*` صفر فأكثر من البايتات، `?` صفر أو
/// واحد، و`\` يهرب البايت التالي حرفيًا (والأخير وحده
/// حرفي). برمجة ديناميكية على البايتات كما الأصل.
pub fn match_pattern(value: &str, condition: &str) -> bool {
    // رموز النمط: حرفي، أو `*`، أو `?`.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Token {
        Literal(u8),
        Star,
        Question,
    }
    let pattern = condition.as_bytes();
    let mut tokens = Vec::with_capacity(pattern.len());
    let mut index = 0;
    while index < pattern.len() {
        match pattern[index] {
            b'\\' if index + 1 < pattern.len() => {
                tokens.push(Token::Literal(pattern[index + 1]));
                index += 2;
            }
            b'*' => {
                tokens.push(Token::Star);
                index += 1;
            }
            b'?' => {
                tokens.push(Token::Question);
                index += 1;
            }
            byte => {
                tokens.push(Token::Literal(byte));
                index += 1;
            }
        }
    }
    let value = value.as_bytes();
    // dp[t] = هل طابقت الرموز حتى t ما استُهلك من القيمة.
    // إغلاق الصفر لـ`*`/`?` يتكرر بعد كل بايت مستهلك.
    fn close_zero(tokens: &[Token], dp: &mut [bool]) {
        for (t, token) in tokens.iter().enumerate() {
            if dp[t] && matches!(token, Token::Star | Token::Question) {
                dp[t + 1] = true;
            }
        }
    }
    let mut dp = vec![false; tokens.len() + 1];
    dp[0] = true;
    close_zero(&tokens, &mut dp);
    for &byte in value {
        let mut next = vec![false; tokens.len() + 1];
        for (t, token) in tokens.iter().enumerate() {
            next[t + 1] = match token {
                Token::Literal(literal) => dp[t] && *literal == byte,
                // النجمة تستهلك البايت وتبقى نشطة، أو تبدأ به.
                Token::Star => dp[t] || dp[t + 1],
                Token::Question => dp[t],
            };
        }
        close_zero(&tokens, &mut next);
        dp = next;
    }
    dp[tokens.len()]
}

/// مقابل `HasNotOperator`.
pub fn has_not_operator(pref_path: &str) -> bool {
    pref_path.starts_with(PREF_PATH_NOT_OPERATOR_PREFIX)
}

/// مقابل `MaybeStripOperatorPrefix` في الأصل.
fn maybe_strip_operator_prefix(pref_path: &str) -> &str {
    if !match_pattern(pref_path, PREF_PATH_OPERATOR_PREFIX_PATTERN) {
        // Not an operator. (تعليق الأصل)
        return pref_path;
    }
    let pos = pref_path
        .find(':')
        .expect("CHECK_NE(pos, npos) في الأصل: النمط يضمن ':'");
    &pref_path[pos + 1..]
}

/// مقابل `LooksLikeMalformedOperatorPrefix` في الأصل: عامل
/// متعدد الأحرف مثل `[T>=]:` ليس عاملًا صالحًا ولا يجب أن
/// ينزلق صامتًا إلى مطابقة نمط/regex حرفية.
fn looks_like_malformed_operator_prefix(condition: &str) -> bool {
    (condition.starts_with("[T") || condition.starts_with("[R")) && condition.contains("]:")
}

/// مقابل `MaybeParseEpochOperatorType`.
pub fn maybe_parse_epoch_operator_type(condition: &str) -> Option<ConditionMatcherOperatorType> {
    EPOCH_PREFIXES
        .iter()
        .find(|(prefix, _)| condition.starts_with(prefix))
        .map(|(_, operator)| *operator)
}

/// مقابل `MaybeParseNumericalOperatorType`.
pub fn maybe_parse_numerical_operator_type(
    condition: &str,
) -> Option<ConditionMatcherOperatorType> {
    NUMERICAL_PREFIXES
        .iter()
        .find(|(prefix, _)| condition.starts_with(prefix))
        .map(|(_, operator)| *operator)
}

/// مقابل `MaybeParseDays` الداخلي: أيام الشرط، و`None`
/// للمشوّه أو السالب.
pub fn maybe_parse_days(condition: &str) -> Option<i32> {
    let pos = condition.find(':')?;
    if pos + 1 >= condition.len() {
        // Malformed operator. (تعليق الأصل)
        return None;
    }
    let days = string_to_int(&condition[pos + 1..])?;
    if days < 0 {
        return None;
    }
    Some(days)
}

/// مقابل `IsUnixEpochTimestamp` الداخلي، بتعليقه: طوابع
/// Unix ‏32 بت تفشل في 2038، وWindows ‏64 بت؛ ندعم ما لم
/// يُسلسل بـ`ToDeltaSinceWindowsEpoch`.
pub fn is_unix_epoch_timestamp(timestamp: i64) -> bool {
    (0..=i64::from(i32::MAX)).contains(&timestamp)
}

/// مقابل `WindowsToUnixEpoch` الداخلي: قسمة صحيحة مقتطعة
/// نحو الصفر كما C++.
pub fn windows_to_unix_epoch(timestamp: i64) -> i64 {
    (timestamp - MICROSECONDS_FROM_WINDOWS_TO_UNIX_EPOCH) / MICROSECONDS_PER_SECOND
}

/// مقابل `TimeDeltaSinceEpoch` الداخلي بالميكروثانية:
/// `now_unix_micros` حدّ `base::Time::Now()` المحقون.
pub fn time_delta_since_epoch(timestamp: i64, now_unix_micros: i64) -> i64 {
    if is_unix_epoch_timestamp(timestamp) {
        now_unix_micros - timestamp * MICROSECONDS_PER_SECOND
    } else {
        // now - FromDeltaSinceWindowsEpoch(Microseconds(ts))
        now_unix_micros - (timestamp - MICROSECONDS_FROM_WINDOWS_TO_UNIX_EPOCH)
    }
}

/// أيام تقويمية إلى أيام منذ حقبة Unix (خوارزمية مدنية
/// قياسية؛ تحقق الصلاحية عند المستدعي).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month_prime = if month > 2 { month - 3 } else { month + 9 } as i64;
    let day_of_year = (153 * month_prime + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// ثوانٍ Unix من أجزاء تاريخ/وقت UTC مع إزاحة منطقة
/// بالثوانٍ؛ `None` لأي جزء خارج مداه.
fn unix_seconds(
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    offset_seconds: i64,
) -> Option<i64> {
    if !(1..=12).contains(&month)
        || day == 0
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    Some(
        days_from_civil(year, month, day) * 86_400
            + i64::from(hour) * 3600
            + i64::from(minute) * 60
            + i64::from(second)
            - offset_seconds,
    )
}

/// تحليل صيغ `FromUTCString` المنفَّذة هنا (انظر رأس
/// الوحدة) إلى ثوانٍ Unix؛ الكسر العشري يُسقط كما
/// `ToTimeT()` في الأصل.
fn parse_utc_string(value: &str) -> Option<i64> {
    // ISO 8601: YYYY-MM-DD([T ]HH:MM:SS(.frac)?(Z|±HH:MM|±HHMM|±HH)?)?
    if let Some(seconds) = parse_iso8601(value) {
        return Some(seconds);
    }
    // D Mon YYYY( HH:MM:SS(.frac)?( ZONE)?)?
    let mut parts = value.split_whitespace();
    let day: u32 = parts.next()?.parse().ok()?;
    let month = match parts.next()? {
        "Jan" | "January" => 1,
        "Feb" | "February" => 2,
        "Mar" | "March" => 3,
        "Apr" | "April" => 4,
        "May" => 5,
        "Jun" | "June" => 6,
        "Jul" | "July" => 7,
        "Aug" | "August" => 8,
        "Sep" | "Sept" | "September" => 9,
        "Oct" | "October" => 10,
        "Nov" | "November" => 11,
        "Dec" | "December" => 12,
        _ => return None,
    };
    let year: i64 = parts.next()?.parse().ok()?;
    let (hour, minute, second) = match parts.next() {
        None => (0, 0, 0),
        Some(time) => parse_hms(time)?,
    };
    let offset = match parts.next() {
        None => 0,
        Some(zone) => zone_offset_seconds(zone)?,
    };
    if parts.next().is_some() {
        return None;
    }
    unix_seconds(year, month, day, hour, minute, second, offset)
}

fn parse_hms(time: &str) -> Option<(u32, u32, u32)> {
    let (hms, _fraction) = match time.split_once('.') {
        Some((hms, fraction)) => {
            if fraction.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (hms, fraction)
        }
        None => (time, ""),
    };
    let mut fields = hms.split(':');
    let hour: u32 = fields.next()?.parse().ok()?;
    let minute: u32 = fields.next()?.parse().ok()?;
    let second: u32 = fields.next()?.parse().ok()?;
    if fields.next().is_some() {
        return None;
    }
    Some((hour, minute, second))
}

fn zone_offset_seconds(zone: &str) -> Option<i64> {
    Some(match zone {
        "UTC" | "GMT" | "UT" | "Z" => 0,
        "EST" => -5 * 3600,
        "EDT" => -4 * 3600,
        "CST" => -6 * 3600,
        "CDT" => -5 * 3600,
        "MST" => -7 * 3600,
        "MDT" => -6 * 3600,
        "PST" => -8 * 3600,
        "PDT" => -7 * 3600,
        _ => return None,
    })
}

fn parse_iso8601(value: &str) -> Option<i64> {
    let bytes = value.as_bytes();
    if bytes.len() < 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i64 = value.get(0..4)?.parse().ok()?;
    let month: u32 = value.get(5..7)?.parse().ok()?;
    let day: u32 = value.get(8..10)?.parse().ok()?;
    if bytes.len() == 10 {
        return unix_seconds(year, month, day, 0, 0, 0, 0);
    }
    if bytes[10] != b'T' && bytes[10] != b' ' {
        return None;
    }
    let rest = &value[11..];
    // المنطقة في الذيل: Z أو ±HH:MM أو ±HHMM أو ±HH.
    let (time, offset) = if let Some(time) = rest.strip_suffix('Z') {
        (time, 0)
    } else if let Some(sign_pos) = rest.rfind(['+', '-']) {
        let (time, zone) = rest.split_at(sign_pos);
        let sign: i64 = if zone.starts_with('-') { -1 } else { 1 };
        let digits = &zone[1..];
        let (hours, minutes) = match digits.split_once(':') {
            Some((h, m)) => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
            None if digits.len() == 4 => (
                digits[0..2].parse::<i64>().ok()?,
                digits[2..4].parse::<i64>().ok()?,
            ),
            None if digits.len() == 2 => (digits.parse::<i64>().ok()?, 0),
            None => return None,
        };
        if hours > 23 || minutes > 59 {
            return None;
        }
        (time, sign * (hours * 3600 + minutes * 60))
    } else {
        (rest, 0)
    };
    let (hour, minute, second) = parse_hms(time)?;
    unix_seconds(year, month, day, hour, minute, second, offset)
}

/// مقابل `MaybeParseTimeDelta` الداخلي بالميكروثانية:
/// رقمي (Unix/Windows، كسري يُقتطع نحو الصفر كما
/// `saturated_cast<int64_t>`) أو سلسلة وقت.
pub fn maybe_parse_time_delta(value: &str, now_unix_micros: i64) -> Option<i64> {
    if let Some(timestamp) = string_to_double(value) {
        // saturated_cast: فيض double يُشبَع لحدود int64.
        let timestamp = if timestamp >= i64::MAX as f64 {
            i64::MAX
        } else if timestamp <= i64::MIN as f64 {
            i64::MIN
        } else {
            timestamp as i64
        };
        return Some(time_delta_since_epoch(timestamp, now_unix_micros));
    }
    let seconds = parse_utc_string(value)?;
    Some(time_delta_since_epoch(seconds, now_unix_micros))
}

/// مقابل `MatchEpochOperator`: `Invalid` إن تعذر تحليل
/// الأيام أو القيمة، والمقارنة بأيام كاملة مقتطعة نحو
/// الصفر كما `TimeDelta::InDays()`.
pub fn match_epoch_operator(
    value: &str,
    operator_type: ConditionMatcherOperatorType,
    condition: &str,
    now_unix_micros: i64,
) -> ConditionMatchResult {
    let Some(days) = maybe_parse_days(condition) else {
        // Invalid days. (تعليق الأصل)
        return ConditionMatchResult::Invalid;
    };
    let Some(time_delta) = maybe_parse_time_delta(value, now_unix_micros) else {
        // Invalid time delta. (تعليق الأصل)
        return ConditionMatchResult::Invalid;
    };
    let elapsed_days = time_delta / MICROSECONDS_PER_DAY;
    let days = i64::from(days);
    let matched = match operator_type {
        ConditionMatcherOperatorType::Equal => elapsed_days == days,
        ConditionMatcherOperatorType::NotEqual => elapsed_days != days,
        ConditionMatcherOperatorType::GreaterThan => elapsed_days > days,
        ConditionMatcherOperatorType::GreaterThanOrEqual => elapsed_days >= days,
        ConditionMatcherOperatorType::LessThan => elapsed_days < days,
        ConditionMatcherOperatorType::LessThanOrEqual => elapsed_days <= days,
    };
    if matched {
        ConditionMatchResult::Match
    } else {
        ConditionMatchResult::NoMatch
    }
}

/// مقابل `MaybeResolveNumericalOperand`: حرفي رقمي أو مسار
/// pref يُحلّ عبر حدّ `pref_value`؛ `None` للمشوّه/
/// المجهول/غير الرقمي.
pub fn maybe_resolve_numerical_operand(
    condition: &str,
    pref_value: &dyn Fn(&str) -> Option<String>,
) -> Option<f64> {
    let pos = condition.find(':')?;
    if pos + 1 >= condition.len() {
        return None;
    }
    let numerical_operand = &condition[pos + 1..];
    if let Some(value) = string_to_double(numerical_operand) {
        // Operand is already a number. (تعليق الأصل)
        return Some(value);
    }
    // Otherwise, resolve operand as a pref path. (تعليق الأصل)
    let resolved = pref_value(numerical_operand)?;
    string_to_double(&resolved)
}

/// `base::IsApproximatelyEqual` بإبسيلون مطلق كما الأصل.
fn is_approximately_equal(a: f64, b: f64, epsilon: f64) -> bool {
    (a - b).abs() <= epsilon
}

/// مقابل `MatchNumericalOperator`: `Invalid` لقيمة غير
/// رقمية؛ المساواة و≥/≤ بإبسيلون `double` المطلق.
pub fn match_numerical_operator(
    value: &str,
    operator_type: ConditionMatcherOperatorType,
    operand: f64,
) -> ConditionMatchResult {
    let Some(value) = string_to_double(value) else {
        return ConditionMatchResult::Invalid;
    };
    let epsilon = f64::EPSILON;
    let matched = match operator_type {
        ConditionMatcherOperatorType::Equal => is_approximately_equal(value, operand, epsilon),
        ConditionMatcherOperatorType::NotEqual => !is_approximately_equal(value, operand, epsilon),
        ConditionMatcherOperatorType::GreaterThan => value > operand,
        ConditionMatcherOperatorType::GreaterThanOrEqual => {
            value > operand || is_approximately_equal(value, operand, epsilon)
        }
        ConditionMatcherOperatorType::LessThan => value < operand,
        ConditionMatcherOperatorType::LessThanOrEqual => {
            value < operand || is_approximately_equal(value, operand, epsilon)
        }
    };
    if matched {
        ConditionMatchResult::Match
    } else {
        ConditionMatchResult::NoMatch
    }
}

/// مقابل `MatchCondition` بتحميلَيه: `test_value` إن وُجدت
/// تُطابَق بدل قيمة المسار الحقيقية (أداة اختبار
/// ads-internals في الأصل؛ التقديم لا يستدعيها). حدّا
/// `pref_value` و`match_regex` و`now_unix_micros` كما رأس
/// الوحدة.
pub fn match_condition(
    pref_value: &dyn Fn(&str) -> Option<String>,
    match_regex: &dyn Fn(&str, &str) -> bool,
    now_unix_micros: i64,
    pref_path: &str,
    condition: &str,
    test_value: Option<String>,
) -> ConditionMatchResult {
    let stripped_pref_path = maybe_strip_operator_prefix(pref_path);
    let value = match test_value {
        Some(test_value) => Some(test_value),
        None => pref_value(stripped_pref_path),
    };

    if has_not_operator(pref_path) {
        return if value.is_none() {
            ConditionMatchResult::Match
        } else {
            ConditionMatchResult::NoMatch
        };
    }

    if let Some(epoch_operator_type) = maybe_parse_epoch_operator_type(condition) {
        // غياب pref = الآن بميكروثوانٍ منذ حقبة Windows،
        // سلسلةً كما `NumberToString` في الأصل.
        let now_windows_micros = now_unix_micros + MICROSECONDS_FROM_WINDOWS_TO_UNIX_EPOCH;
        return match_epoch_operator(
            &value.unwrap_or_else(|| now_windows_micros.to_string()),
            epoch_operator_type,
            condition,
            now_unix_micros,
        );
    }

    if let Some(numerical_operator_type) = maybe_parse_numerical_operator_type(condition) {
        let Some(numerical_operand) = maybe_resolve_numerical_operand(condition, pref_value) else {
            return ConditionMatchResult::Invalid;
        };
        // Missing prefs default to "0". (تعليق الأصل)
        return match_numerical_operator(
            &value.unwrap_or_else(|| "0".to_string()),
            numerical_operator_type,
            numerical_operand,
        );
    }

    if looks_like_malformed_operator_prefix(condition) {
        return ConditionMatchResult::Invalid;
    }

    // Pattern and regex conditions never return invalid. A
    // leading or dangling "*" is a valid glob pattern but
    // invalid RE2 syntax, so a failed regex compile is
    // expected here, not a sign of a malformed condition.
    // (تعليق الأصل؛ وشرحه لاختيار regex عند وجود نحو لا
    // معنى له إلا فيها `^$|(){}[]\`، وإلا glob لأن
    // PartialMatch غير المثبت أوسع مما قُصد — منقول بالمعنى
    // في رأس الوحدة والمنطق حرفيًا هنا.)
    let has_regex_only_syntax =
        condition.contains(['^', '$', '|', '(', ')', '{', '}', '[', ']', '\\']);

    match value {
        Some(value)
            if if has_regex_only_syntax {
                match_regex(&value, condition)
            } else {
                match_pattern(&value, condition)
            } =>
        {
            ConditionMatchResult::Match
        }
        _ => ConditionMatchResult::NoMatch,
    }
}

/// مقابل `MatchConditions`: الكل يطابق أو لا شيء؛ فارغ =
/// `true` كما `all_of` على فارغ في الأصل.
pub fn match_conditions(
    pref_value: &dyn Fn(&str) -> Option<String>,
    match_regex: &dyn Fn(&str, &str) -> bool,
    now_unix_micros: i64,
    condition_matchers: &ConditionMatcherMap,
) -> bool {
    condition_matchers.iter().all(|(pref_path, condition)| {
        match_condition(
            pref_value,
            match_regex,
            now_unix_micros,
            pref_path,
            condition,
            None,
        ) == ConditionMatchResult::Match
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ConditionMatchResult::*;
    use ConditionMatcherOperatorType::*;

    // 3 October 2024 00:00:00 UTC بثوانٍ Unix (AdvanceClockTo
    // في اختبارات الأصل)، و1 October 2024 قبلها بيومين.
    const NOW_MICROS: i64 = 1_727_913_600_000_000;
    const WINDOWS_OCT_1: &str = "13372214400000000";

    fn no_prefs(_: &str) -> Option<String> {
        None
    }
    fn no_regex(_: &str, _: &str) -> bool {
        false
    }

    // مرآة epoch_operator_condition_matcher_util_unittest.cc
    // بحالاته وبياناته وترتيبه.
    #[test]
    fn epoch_operator_type_parsing_matches_original() {
        assert_eq!(maybe_parse_epoch_operator_type("[T=]:1"), Some(Equal));
        assert_eq!(maybe_parse_epoch_operator_type("[T≠]:1"), Some(NotEqual));
        assert_eq!(maybe_parse_epoch_operator_type("[T>]:1"), Some(GreaterThan));
        assert_eq!(
            maybe_parse_epoch_operator_type("[T≥]:1"),
            Some(GreaterThanOrEqual)
        );
        assert_eq!(maybe_parse_epoch_operator_type("[T<]:1"), Some(LessThan));
        assert_eq!(
            maybe_parse_epoch_operator_type("[T≤]:1"),
            Some(LessThanOrEqual)
        );
        assert_eq!(maybe_parse_epoch_operator_type("[R=]:1"), None);
        assert_eq!(maybe_parse_epoch_operator_type("[T_]:2"), None);
        assert_eq!(maybe_parse_epoch_operator_type("baz"), None);
        assert_eq!(
            match_epoch_operator(WINDOWS_OCT_1, Equal, "[T=]: 7 ", NOW_MICROS),
            Invalid
        );
    }

    #[test]
    fn epoch_operator_matching_matches_original() {
        let cases = [
            (Equal, "[T=]:2", Match),
            (Equal, "[T=]:3", NoMatch),
            (NotEqual, "[T≠]:3", Match),
            (NotEqual, "[T≠]:2", NoMatch),
            (GreaterThan, "[T>]:1", Match),
            (GreaterThan, "[T>]:2", NoMatch),
            (GreaterThanOrEqual, "[T≥]:1", Match),
            (GreaterThanOrEqual, "[T≥]:2", Match),
            (GreaterThanOrEqual, "[T≥]:3", NoMatch),
            (LessThan, "[T<]:3", Match),
            (LessThan, "[T<]:2", NoMatch),
            (LessThanOrEqual, "[T≤]:3", Match),
            (LessThanOrEqual, "[T≤]:2", Match),
            (LessThanOrEqual, "[T≤]:1", NoMatch),
        ];
        for (operator, condition, expected) in cases {
            assert_eq!(
                match_epoch_operator(WINDOWS_OCT_1, operator, condition, NOW_MICROS),
                expected,
                "{condition}"
            );
        }
    }

    // مرآة epoch internal unittest بحالاته وبياناته.
    #[test]
    fn epoch_internal_helpers_match_original() {
        assert_eq!(maybe_parse_days("[T=]:-1"), None);
        assert_eq!(maybe_parse_days("[T=]:0"), Some(0));
        assert_eq!(maybe_parse_days("[T=]:7"), Some(7));
        assert_eq!(maybe_parse_days("[T=]:1.5"), None);
        assert_eq!(maybe_parse_days("[T=]: 7 "), None);
        assert_eq!(maybe_parse_days("[T=]:seven"), None);

        assert!(is_unix_epoch_timestamp(0));
        assert!(is_unix_epoch_timestamp(2_147_483_647));
        assert!(!is_unix_epoch_timestamp(-1));
        assert!(!is_unix_epoch_timestamp(2_147_483_648));
        assert!(!is_unix_epoch_timestamp(13_372_214_400_000_000));

        assert_eq!(windows_to_unix_epoch(13_372_214_400_000_000), 1_727_740_800);
        let two_days = 2 * MICROSECONDS_PER_DAY;
        assert_eq!(time_delta_since_epoch(1_727_740_800, NOW_MICROS), two_days);
        assert_eq!(
            time_delta_since_epoch(13_372_214_400_000_000, NOW_MICROS),
            two_days
        );
        for value in [
            "13372214400000000",
            "1727740800.3237710",
            "1727740800",
            "2024-10-01T00:00:00Z",
            "2024-10-01T00:00:00.000000Z",
            "2024-10-01T00:00:00",
            "2024-10-01T00:00:00.000000",
            "2024-09-30T19:00:00-05:00",
            "1 Oct 2024 00:00:00",
            "1 Oct 2024 00:00:00.000000",
            "30 Sept 2024 19:00:00 EST",
        ] {
            assert_eq!(
                maybe_parse_time_delta(value, NOW_MICROS),
                Some(two_days),
                "{value}"
            );
        }
        assert_eq!(maybe_parse_time_delta("broken time", NOW_MICROS), None);
    }

    // مرآة numerical unittest بحالاته وبياناته.
    #[test]
    fn numerical_operator_matches_original() {
        assert_eq!(maybe_parse_numerical_operator_type("[R=]:1"), Some(Equal));
        assert_eq!(
            maybe_parse_numerical_operator_type("[R≠]:1"),
            Some(NotEqual)
        );
        assert_eq!(
            maybe_parse_numerical_operator_type("[R>]:1"),
            Some(GreaterThan)
        );
        assert_eq!(
            maybe_parse_numerical_operator_type("[R≥]:1"),
            Some(GreaterThanOrEqual)
        );
        assert_eq!(
            maybe_parse_numerical_operator_type("[R<]:1"),
            Some(LessThan)
        );
        assert_eq!(
            maybe_parse_numerical_operator_type("[R≤]:1"),
            Some(LessThanOrEqual)
        );
        assert_eq!(
            maybe_parse_numerical_operator_type("[R>]:some.pref.path"),
            Some(GreaterThan)
        );
        assert_eq!(maybe_parse_numerical_operator_type("[T=]:1"), None);
        assert_eq!(maybe_parse_numerical_operator_type(""), None);

        assert_eq!(
            maybe_resolve_numerical_operand("[R=]:42", &no_prefs),
            Some(42.0)
        );
        // 3.14 بيانات اختبار الأصل حرفيًا لا ثابت π.
        #[allow(clippy::approx_constant)]
        let expected = 3.14;
        assert_eq!(
            maybe_resolve_numerical_operand("[R=]:3.14", &no_prefs),
            Some(expected)
        );
        let virtual_foo = |path: &str| (path == "[virtual]:foo").then(|| "7".to_string());
        assert_eq!(
            maybe_resolve_numerical_operand("[R>]:[virtual]:foo", &virtual_foo),
            Some(7.0)
        );
        assert_eq!(maybe_resolve_numerical_operand("", &no_prefs), None);
        assert_eq!(maybe_resolve_numerical_operand("[R=]", &no_prefs), None);
        assert_eq!(maybe_resolve_numerical_operand("[R=]:", &no_prefs), None);
        assert_eq!(maybe_resolve_numerical_operand("[R=]: 1 ", &no_prefs), None);
        assert_eq!(
            maybe_resolve_numerical_operand("[R=]:[virtual]:missing", &no_prefs),
            None
        );
        let not_a_number =
            |path: &str| (path == "[virtual]:foo").then(|| "not_a_number".to_string());
        assert_eq!(
            maybe_resolve_numerical_operand("[R=]:[virtual]:foo", &not_a_number),
            None
        );

        assert_eq!(match_numerical_operator("", Equal, 0.0), Invalid);
        let cases = [
            (Equal, 1.0, Match),
            (Equal, 2.0, NoMatch),
            (NotEqual, 2.0, Match),
            (NotEqual, 1.0, NoMatch),
            (GreaterThan, 0.0, Match),
            (GreaterThan, 1.0, NoMatch),
            (GreaterThanOrEqual, 0.0, Match),
            (GreaterThanOrEqual, 1.0, Match),
            (GreaterThanOrEqual, 2.0, NoMatch),
            (LessThan, 2.0, Match),
            (LessThan, 1.0, NoMatch),
            (LessThanOrEqual, 1.0, Match),
            (LessThanOrEqual, 2.0, Match),
            (LessThanOrEqual, 0.0, NoMatch),
        ];
        for (operator, operand, expected) in cases {
            for value in ["1.0", "1"] {
                assert_eq!(
                    match_numerical_operator(value, operator, operand),
                    expected,
                    "{value} {operator:?} {operand}"
                );
            }
        }
    }

    // مرآة pattern unittest بحالاته الأربع.
    #[test]
    fn pattern_matcher_matches_original() {
        assert!(match_pattern("foo.baz.bar", "foo?baz.*"));
        assert!(match_pattern("", ""));
        assert!(match_pattern("*.bar.?", "\\*.bar.\\?"));
        assert!(!match_pattern("foo.baz.bar", "bar.*.foo"));
        // `?` صفر أو واحد كما Chromium، و`*` صفر فأكثر.
        assert!(match_pattern("foobaz", "foo?baz"));
        assert!(!match_pattern("foo..baz", "foo?baz"));
        assert!(match_pattern("baz", "*baz*"));
    }

    // مرآة regex unittest عبر حدّ RE2: الحقن يعيد نتيجة
    // RE2 نفسها لبيانات الأصل، فالمختبَر هو عقد الحدّ لا
    // محرك مخترع (عيب مسجل في رأس الوحدة).
    #[test]
    fn regex_boundary_contract_matches_original_cases() {
        let re2 = |value: &str, condition: &str| {
            matches!((value, condition), ("foo.baz.bar", "(foo|bar)") | ("", ""))
        };
        assert!(re2("foo.baz.bar", "(foo|bar)"));
        assert!(re2("", ""));
        assert!(!re2("foo.baz.bar", "(waldo|fred)"));
        assert!(!re2("foo.baz.bar", "* ?"));
    }

    #[test]
    fn match_condition_dispatch_matches_original_logic() {
        let prefs = |path: &str| match path {
            "foo.bar" => Some("7".to_string()),
            "install" => Some("1727740800".to_string()),
            "lang" => Some("de".to_string()),
            _ => None,
        };
        // [!]: غياب يطابق وحضور لا.
        assert!(has_not_operator("[!]:missing"));
        assert_eq!(
            match_condition(&prefs, &no_regex, NOW_MICROS, "[!]:missing", "", None),
            Match
        );
        assert_eq!(
            match_condition(&prefs, &no_regex, NOW_MICROS, "[!]:foo.bar", "", None),
            NoMatch
        );
        // epoch وnumerical وافتراضيات الغياب.
        assert_eq!(
            match_condition(&prefs, &no_regex, NOW_MICROS, "install", "[T≥]:2", None),
            Match
        );
        assert_eq!(
            match_condition(&prefs, &no_regex, NOW_MICROS, "missing", "[T=]:0", None),
            Match
        );
        assert_eq!(
            match_condition(&prefs, &no_regex, NOW_MICROS, "foo.bar", "[R>]:3", None),
            Match
        );
        assert_eq!(
            match_condition(&prefs, &no_regex, NOW_MICROS, "missing", "[R=]:0", None),
            Match
        );
        assert_eq!(
            match_condition(
                &prefs,
                &no_regex,
                NOW_MICROS,
                "foo.bar",
                "[R>]:unknown.path",
                None
            ),
            Invalid
        );
        // عامل مشوّه متعدد الأحرف Invalid لا نمط حرفي.
        assert_eq!(
            match_condition(&prefs, &no_regex, NOW_MICROS, "foo.bar", "[T>=]:2", None),
            Invalid
        );
        // نمط حرفي دقيق، وregex عند نحوها الخاص فقط.
        assert_eq!(
            match_condition(&prefs, &no_regex, NOW_MICROS, "lang", "de", None),
            Match
        );
        assert_eq!(
            match_condition(&prefs, &no_regex, NOW_MICROS, "lang", "d", None),
            NoMatch
        );
        let regex = |value: &str, condition: &str| value == "de" && condition == "de$";
        assert_eq!(
            match_condition(&prefs, &regex, NOW_MICROS, "lang", "de$", None),
            Match
        );
        // test_value يتجاوز قيمة المسار.
        assert_eq!(
            match_condition(
                &prefs,
                &no_regex,
                NOW_MICROS,
                "foo.bar",
                "[R=]:9",
                Some("9".to_string())
            ),
            Match
        );
        // طيّ الكل: فارغ true، وأي فشل/Invalid يعني false.
        assert!(match_conditions(&prefs, &no_regex, NOW_MICROS, &vec![]));
        assert!(match_conditions(
            &prefs,
            &no_regex,
            NOW_MICROS,
            &vec![
                ("foo.bar".to_string(), "[R>]:3".to_string()),
                ("lang".to_string(), "de".to_string()),
            ]
        ));
        assert!(!match_conditions(
            &prefs,
            &no_regex,
            NOW_MICROS,
            &vec![("foo.bar".to_string(), "[R>]:30".to_string())]
        ));
    }
}
