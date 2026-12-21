// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تصنيف كود حالة HTTP وتقليصه — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/internal/common/net/http/http_status_code_class_types.h`
//! - `components/brave_ads/core/internal/common/net/http/http_status_code_util.h`
//! - `components/brave_ads/core/internal/common/net/http/http_status_code_util.cc`
//!
//! باختبارات `http_status_code_util_unittest.cc` منعكسة
//! حالة بحالة أسفل الملف. تقليص بيانات محلي: لا طلب
//! شبكي هنا ولا وجهة، الكود يصل من حد الربط فقط.
//!
//! ## حدود الربط
//! - `net::HTTP_STATUS_CODE_MAX` في اختبار الأصل
//!   (Chromium خارج اللقطة) قيمته 599 في تعداد
//!   `net::HttpStatusCode`؛ حلقة الاختبار هنا حتى 599
//!   بهذا الحد الموثق.
//! - `absl::StrFormat("%dxx")` و`base::NumberToString`
//!   تنسيق عشري مباشر بنفس الناتج.

/// يقابل `HttpStatusCodeClassType` بقيمه.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum HttpStatusCodeClassType {
    Nonsensical = 0,
    /// 1xx
    InformationalResponse = 1,
    /// 2xx
    Success = 2,
    /// 3xx
    Redirection = 3,
    /// 4xx
    ClientError = 4,
    /// 5xx
    ServerError = 5,
}

/// قائمة `kAllowedHttpStatusCodes` في الأصل حرفيًا:
/// أكواد تُحفظ كما هي، وغيرها يُقلَّص إلى فئته.
const K_ALLOWED_HTTP_STATUS_CODES: [i32; 12] = [
    400, // Bad Request.
    401, // Unauthorized.
    403, // Forbidden.
    404, // Not Found.
    407, // Proxy Authentication Required.
    408, // Request Timeout.
    429, // Too Many Requests.
    451, // Unavailable For Legal Reasons.
    500, // Internal Server Error.
    502, // Bad Gateway.
    503, // Service Unavailable.
    504, // Gateway Timeout.
];

/// يقابل `HttpStatusCodeClassToString` الداخلي.
fn http_status_code_class_to_string(
    http_status_code_class: HttpStatusCodeClassType,
) -> Option<String> {
    if http_status_code_class == HttpStatusCodeClassType::Nonsensical {
        return None;
    }
    Some(format!("{}xx", http_status_code_class as i32))
}

/// يقابل `HttpStatusCodeClass`: قسمة صحيحة على 100 كما
/// الأصل (السالب يقصّ نحو الصفر في اللغتين).
pub fn http_status_code_class(http_status_code: i32) -> HttpStatusCodeClassType {
    match http_status_code / 100 {
        1 => HttpStatusCodeClassType::InformationalResponse,
        2 => HttpStatusCodeClassType::Success,
        3 => HttpStatusCodeClassType::Redirection,
        4 => HttpStatusCodeClassType::ClientError,
        5 => HttpStatusCodeClassType::ServerError,
        _ => HttpStatusCodeClassType::Nonsensical,
    }
}

/// يقابل `IsSuccessfulHttpStatusCode`: نجاح أو إعادة
/// توجيه، بترتيب فحص الأصل نفسه.
pub fn is_successful_http_status_code(http_status_code: i32) -> bool {
    http_status_code_class(http_status_code) == HttpStatusCodeClassType::Success
        || http_status_code_class(http_status_code) == HttpStatusCodeClassType::Redirection
}

/// يقابل `HttpStatusCodeToString`: المسموح كما هو،
/// وغيره فئته `Nxx` تقليصًا للبيانات، والعبثي `None`.
pub fn http_status_code_to_string(http_status_code: i32) -> Option<String> {
    let http_status_code_class = http_status_code_class(http_status_code);

    // Check if the HTTP status code is in the allowed list of codes.
    if K_ALLOWED_HTTP_STATUS_CODES.contains(&http_status_code) {
        // If the HTTP status code is allowed, return it as a string.
        return Some(http_status_code.to_string());
    }

    // Return a data minimization status code corresponding to the class of the
    // original HTTP status code if the original code is not allowed.
    http_status_code_class_to_string(http_status_code_class)
}

#[cfg(test)]
mod tests {
    use super::*;

    // `net::HTTP_STATUS_CODE_MAX` بحدّ الربط أعلى الملف.
    const HTTP_STATUS_CODE_MAX: i32 = 599;

    /// يعكس `TEST(BraveAdsHttpStatusCodeUtilTest, HttpStatusCodeClass)`.
    #[test]
    fn http_status_code_class_matches_upstream() {
        assert_eq!(
            HttpStatusCodeClassType::InformationalResponse,
            http_status_code_class(100)
        );
        assert_eq!(
            HttpStatusCodeClassType::Success,
            http_status_code_class(/*200*/ 200)
        );
        assert_eq!(
            HttpStatusCodeClassType::Redirection,
            http_status_code_class(/*304*/ 304)
        );
        assert_eq!(
            HttpStatusCodeClassType::ClientError,
            http_status_code_class(/*404*/ 404)
        );
        assert_eq!(
            HttpStatusCodeClassType::ServerError,
            http_status_code_class(/*500*/ 500)
        );
        assert_eq!(
            HttpStatusCodeClassType::Nonsensical,
            http_status_code_class(600)
        );
        assert_eq!(
            HttpStatusCodeClassType::Nonsensical,
            http_status_code_class(99)
        );
        assert_eq!(
            HttpStatusCodeClassType::Nonsensical,
            http_status_code_class(-1)
        );
    }

    /// يعكس `IsSuccessfulHttpStatusCode` بحلقته.
    #[test]
    fn is_successful_matches_upstream() {
        for i in /*200*/ 200..HTTP_STATUS_CODE_MAX {
            assert_eq!(is_successful_http_status_code(i), i < /*400*/ 400);
        }
    }

    /// يعكس `HttpStatusCodeToString` بحلقته وقائمته.
    #[test]
    fn to_string_matches_upstream() {
        for i in 0..=HTTP_STATUS_CODE_MAX {
            let Some(http_status_code) = http_status_code_to_string(i) else {
                // Nonsensical HTTP status code.
                continue;
            };
            if K_ALLOWED_HTTP_STATUS_CODES.contains(&i) {
                assert_eq!(i.to_string(), http_status_code);
            } else {
                assert_eq!(format!("{}xx", i / 100), http_status_code);
            }
        }
    }
}
