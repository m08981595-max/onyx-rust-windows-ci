// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من
//! `components/ai_chat/core/browser/model_validator.{h,cc}`
//! (موجة 10 C) مع ثابتي الاحتياط من
//! `core/browser/constants.h` ومساعد
//! `net/base/url_util.{h,cc}` (`IsHTTPSOrLocalhostURL`)
//! الذي يستدعيه الأصل، واختبارات تعكس
//! `model_validator_unittest.cc` حالة بحالة.
//!
//! حدود الربط الصريحة:
//! - تحليل الرابط وتطبيعه حد Chromium (`GURL`) كما في
//!   [`crate::common::UrlParts`]: المدخل مكوّنات محللة
//!   (`is_valid`/`scheme`/`host`) لا نص رابط خام. مضيف
//!   IPv6 يقبل بأقواس `GURL::host()` أو بلا أقواس.
//! - `net::IsLocalhost` و`net::IPAddress`
//!   (`IsLoopback`/`IsLinkLocal`/`IsUniqueLocalIPv6`/
//!   `IsPubliclyRoutable`) و`ParseURLHostnameToAddress`
//!   حدود Chromium؛ قراراتها فوق المضيف المحلل مترجمة
//!   هنا بـ`std::net` وجدول نطاقات IPv4 غير العامة
//!   الصريح أدناه. تحليل المضيف كعنوان IP صارم هنا
//!   (صيغ IPv4 المختصرة/الثمانية التي قد يطبّعها
//!   `GURL` قبل وصولها لا تُقبل خامًا) — عيب مطابقة
//!   معلن عند حد التحليل لا في قرار التحقق نفسه.
//! - علم `kAllowPrivateIPs` مدخل صريح
//!   (`allow_private_ips_feature`) كما يقرأه الأصل من
//!   [`crate::is_allow_private_ips_enabled`] عند حد
//!   الربط؛ لا حالة عالمية هنا.
//! - حالة اختبار الأصل لمضيف بحث Brave
//!   وجهة Brave: لا تُضمَّن (قرار local-only)؛ يقابلها
//!   في الاختبارات مضيف HTTPS عام محايد بنفس الحكم
//!   (HTTPS صالح دائمًا) — انحراف معلن في بيانات
//!   الاختبار فقط لا في المنطق.
//! - لا شبكة ولا مفتاح ولا وجهة هنا: تحقق من نموذج
//!   المستخدم الخاص (BYOM) فقط، والتنفيذ عند المضيف.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::common::UrlParts;

/// `kReservedTokensForPrompt` من `constants.h`.
pub const RESERVED_TOKENS_FOR_PROMPT: usize = 300;
/// `kReservedTokensForMaxNewTokens` من `constants.h`.
pub const RESERVED_TOKENS_FOR_MAX_NEW_TOKENS: usize = 400;

/// `kMinCustomModelContextSize`: الحجم المعلن يجب أن
/// يتسع للاحتياطين المتوقعين (prompt + max new tokens).
pub const MIN_CUSTOM_MODEL_CONTEXT_SIZE: usize =
    RESERVED_TOKENS_FOR_MAX_NEW_TOKENS + RESERVED_TOKENS_FOR_PROMPT;
/// `kMaxCustomModelContextSize`.
pub const MAX_CUSTOM_MODEL_CONTEXT_SIZE: usize = 2_000_000;
/// `kDefaultCustomModelContextSize`.
pub const DEFAULT_CUSTOM_MODEL_CONTEXT_SIZE: usize = 4000;

/// يقابل `ModelValidationResult` بترتيب الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModelValidationResult {
    Success,
    InvalidContextSize,
    InvalidUrl,
}

/// خيارات النموذج المخصص كما يقرأها المحقق من
/// `mojom::CustomModelOptions` (الحقلان المستعملان في
/// الأصل فقط؛ بقية حقول mojom خارج هذه الوحدة).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomModelOptions<'a> {
    pub context_size: Option<i32>,
    pub endpoint: UrlParts<'a>,
}

/// يقابل `ModelValidator::IsValidContextSize`: غياب
/// القيمة باطل، والسالب يفيض `CheckedNumeric<size_t>`
/// فيبطل، ثم النطاق المغلق [الحد الأدنى، الحد الأقصى].
/// (تعليق الأصل «1 to 50,000,000» قديم لا يطابق كوده؛
/// الكود هو المترجم.)
pub fn is_valid_context_size(size: Option<i32>) -> bool {
    let Some(size) = size else {
        return false;
    };
    let Ok(size) = usize::try_from(size) else {
        return false;
    };
    (MIN_CUSTOM_MODEL_CONTEXT_SIZE..=MAX_CUSTOM_MODEL_CONTEXT_SIZE).contains(&size)
}

/// يقابل `ModelValidator::HasValidContextSize`.
pub fn has_valid_context_size(options: &CustomModelOptions<'_>) -> bool {
    is_valid_context_size(options.context_size)
}

/// مضيف بلا أقواس IPv6 وبلا نقطة أخيرة وبحروف صغيرة،
/// كما يسلّمه تطبيع `GURL` عادة؛ التخفيض هنا يجعل
/// قرار المضيف لا يعتمد على حالة أحرف المدخل.
fn normalized_host(host: &str) -> String {
    let host = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(host);
    host.trim_end_matches('.').to_ascii_lowercase()
}

/// يقابل `ParseURLHostnameToAddress` + `IsValid`:
/// المضيف عنوان IP حرفي صالح الشكل أو لا شيء.
fn parse_host_ip(host: &str) -> Option<IpAddr> {
    normalized_host(host).parse::<IpAddr>().ok()
}

/// يقابل `net::IsLocalhost(url)` فوق مضيف محلل:
/// `localhost` أو نطاق فرعي منه أو عنوان loopback.
fn is_localhost_host(host: &str) -> bool {
    let host = normalized_host(host);
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    parse_host_ip(&host).is_some_and(|ip| ip.is_loopback())
}

/// يقابل `net::IsHTTPSOrLocalhostURL` حرفيًا: رابط
/// صالح و(HTTPS أو localhost عبر HTTP). HTTPS لمضيف
/// فارغ/باطل لا يمر لأن `is_valid` عند حد التحليل
/// يحسمه، وهنا مضيف فارغ مرفوض صراحة كذلك.
pub fn is_https_or_localhost_url(url: UrlParts<'_>) -> bool {
    url.is_valid
        && !url.host.is_empty()
        && (url.scheme == "https" || (is_localhost_host(url.host) && url.scheme == "http"))
}

/// نطاقات IPv4 غير القابلة للتوجيه العام كما يحسمها
/// `net::IPAddress::IsPubliclyRoutable` (RFC 6890
/// وأخواتها): «خاص» عند الأصل هو نفيها بعد استبعاد
/// loopback/link-local بفحصيهما السابقين.
fn ipv4_is_publicly_routable(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !matches!(
        (a, b, c),
        (0, _, _)            // 0.0.0.0/8 "this network"
        | (10, _, _)         // 10.0.0.0/8 private
        | (100, 64..=127, _) // 100.64.0.0/10 CGNAT
        | (127, _, _)        // 127.0.0.0/8 loopback
        | (169, 254, _)      // 169.254.0.0/16 link-local
        | (172, 16..=31, _)  // 172.16.0.0/12 private
        | (192, 0, 0)        // 192.0.0.0/24 IETF special
        | (192, 0, 2)        // 192.0.2.0/24 TEST-NET-1
        | (192, 31, 196)     // 192.31.196.0/24 AS112
        | (192, 52, 193)     // 192.52.193.0/24 AMT
        | (192, 88, 99)      // 192.88.99.0/24 6to4 relay (deprecated)
        | (192, 168, _)      // 192.168.0.0/16 private
        | (192, 175, 48)     // 192.175.48.0/24 direct delegation AS112
        | (198, 18..=19, _)  // 198.18.0.0/15 benchmarking
        | (198, 51, 100)     // 198.51.100.0/24 TEST-NET-2
        | (203, 0, 113)      // 203.0.113.0/24 TEST-NET-3
        | (240..=255, _, _) // 240.0.0.0/4 reserved + broadcast
    )
}

/// يقابل `IsValidPrivateIPAddress` بفروعها وترتيبها:
/// loopback، ثم link-local، ثم unique-local IPv6،
/// ثم IPv4 غير عام التوجيه. اسم مضيف غير IP باطل.
fn is_valid_private_ip_address(endpoint: UrlParts<'_>) -> bool {
    let Some(ip) = parse_host_ip(endpoint.host) else {
        return false;
    };
    if ip.is_loopback() {
        return true;
    }
    let is_link_local = match ip {
        IpAddr::V4(v4) => v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_unicast_link_local(),
    };
    if is_link_local {
        return true;
    }
    if let IpAddr::V6(v6) = ip {
        if v6.is_unique_local() {
            return true;
        }
    }
    if let IpAddr::V4(v4) = ip {
        if !ipv4_is_publicly_routable(v4) {
            return true;
        }
    }
    false
}

/// يقابل `ModelValidator::IsValidEndpoint`: HTTPS أو
/// localhost دائمًا؛ وغيرهما لا يمر إلا بعنوان IP
/// خاص حين يطلب المستدعي صراحة
/// (`check_as_private_ip = Some(true)`) أو حين علم
/// `kAllowPrivateIPs` مفعّل عند غياب الطلب الصريح —
/// و`Some(false)` يمنع حتى مع العلم، كما الأصل حرفيًا.
pub fn is_valid_endpoint(
    endpoint: UrlParts<'_>,
    check_as_private_ip: Option<bool>,
    allow_private_ips_feature: bool,
) -> bool {
    if is_https_or_localhost_url(endpoint) {
        return true;
    }
    if check_as_private_ip.unwrap_or(allow_private_ips_feature)
        && endpoint.is_valid
        && is_valid_private_ip_address(endpoint)
    {
        return true;
    }
    false
}

/// يقابل `ModelValidator::ValidateCustomModelOptions`
/// بترتيب فحصيه: حجم السياق أولًا ثم نقطة النهاية
/// (بلا طلب صريح، أي بعلم `kAllowPrivateIPs`).
pub fn validate_custom_model_options(
    options: &CustomModelOptions<'_>,
    allow_private_ips_feature: bool,
) -> ModelValidationResult {
    if !has_valid_context_size(options) {
        return ModelValidationResult::InvalidContextSize;
    }
    if !is_valid_endpoint(options.endpoint, None, allow_private_ips_feature) {
        return ModelValidationResult::InvalidUrl;
    }
    ModelValidationResult::Success
}

/// عنوان IPv6 كما يقرأه حد التحليل (للمستهلك الذي
/// يحتاج تمييز العائلة دون إعادة تحليل).
pub fn endpoint_ip(endpoint: UrlParts<'_>) -> Option<IpAddr> {
    parse_host_ip(endpoint.host)
}

/// هل المضيف IPv6 unique-local (`fc00::/7`)؟
pub fn is_unique_local_ipv6(ip: Ipv6Addr) -> bool {
    ip.is_unique_local()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// مكوّنات رابط كما يسلّمها حد تحليل `GURL` في
    /// اختبارات الأصل (نص الرابط نفسه لا يُحلَّل هنا).
    fn parts<'a>(scheme: &'a str, host: &'a str) -> UrlParts<'a> {
        UrlParts {
            is_valid: !host.is_empty(),
            scheme,
            host,
            path: "/",
            fragment: "",
        }
    }

    #[test]
    fn is_valid_context_size_matches_original_cases() {
        // حالات `IsValidContextSize` في الأصل حرفيًا.
        let cases: [(Option<i32>, bool); 6] = [
            (Some(1000), true),
            (Some(MIN_CUSTOM_MODEL_CONTEXT_SIZE as i32), true),
            (None, false),
            (Some(0), false),
            (Some(MAX_CUSTOM_MODEL_CONTEXT_SIZE as i32), true),
            (Some(MAX_CUSTOM_MODEL_CONTEXT_SIZE as i32 + 1), false),
        ];
        for (size, expected) in cases {
            assert_eq!(is_valid_context_size(size), expected, "size={size:?}");
        }
        // حدود إضافية من كود الأصل نفسه: تحت الأدنى
        // بواحد، وسالب يفيض التحويل إلى size_t.
        assert!(!is_valid_context_size(Some(
            MIN_CUSTOM_MODEL_CONTEXT_SIZE as i32 - 1
        )));
        assert!(!is_valid_context_size(Some(-1)));
        assert_eq!(MIN_CUSTOM_MODEL_CONTEXT_SIZE, 700);
        assert_eq!(DEFAULT_CUSTOM_MODEL_CONTEXT_SIZE, 4000);
    }

    #[test]
    fn has_valid_context_size_matches_original_cases() {
        let valid = CustomModelOptions {
            context_size: Some(5000),
            endpoint: parts("https", "valid-url.com"),
        };
        assert!(has_valid_context_size(&valid));
        let invalid = CustomModelOptions {
            context_size: Some(0),
            endpoint: parts("https", "valid-url.com"),
        };
        assert!(!has_valid_context_size(&invalid));
    }

    #[test]
    fn validate_model_matches_original_cases() {
        let valid = CustomModelOptions {
            context_size: Some(5000),
            endpoint: parts("https", "valid-url.com"),
        };
        assert_eq!(
            validate_custom_model_options(&valid, false),
            ModelValidationResult::Success
        );
        let invalid_context = CustomModelOptions {
            context_size: Some(0),
            endpoint: parts("https", "valid-url.com"),
        };
        assert_eq!(
            validate_custom_model_options(&invalid_context, false),
            ModelValidationResult::InvalidContextSize
        );
        let invalid_endpoint = CustomModelOptions {
            context_size: Some(5000),
            endpoint: parts("http", "invalid-url.com"),
        };
        assert_eq!(
            validate_custom_model_options(&invalid_endpoint, false),
            ModelValidationResult::InvalidUrl
        );
        // ترتيب الأصل: السياق الباطل يسبق الرابط الباطل.
        let both_invalid = CustomModelOptions {
            context_size: Some(0),
            endpoint: parts("http", "invalid-url.com"),
        };
        assert_eq!(
            validate_custom_model_options(&both_invalid, true),
            ModelValidationResult::InvalidContextSize
        );
    }

    #[test]
    fn is_valid_endpoint_matches_original_parameterized_cases() {
        // جدول `ModelValidatorEndpointTest` كاملًا:
        // (scheme, host, مع private IPs, بدونها). حالة
        // مضيف بحث Brave في الأصل مستبدلة بمضيف HTTPS
        // عام محايد (انحراف بيانات معلن في الرأس).
        let cases: [(&str, &str, bool, bool); 35] = [
            // Legacy scenarios
            ("https", "valid-url.com", true, true),
            ("https", "localhost", true, true),
            ("https", "", false, false),
            ("https", "search.example.com", true, true),
            // Localhost
            ("http", "localhost", true, true),
            ("https", "localhost", true, true),
            ("http", "127.0.0.1", true, true),
            ("https", "127.0.0.1", true, true),
            ("http", "[::1]", true, true),
            ("https", "[::1]", true, true),
            // Private IPv4 Addresses
            ("http", "192.168.0.1", true, false),
            ("http", "172.16.0.1", true, false),
            ("http", "10.0.0.1", true, false),
            ("http", "169.254.0.1", true, false),
            ("https", "192.168.0.1", true, true),
            ("https", "172.16.0.1", true, true),
            // Private IPv6 Addresses
            ("http", "[fe80::1]", true, false),
            ("http", "[fc00::1]", true, false),
            ("https", "[fe80::1]", true, true),
            ("https", "[fc00::1]", true, true),
            // Public IP Addresses
            ("http", "8.8.8.8", false, false),
            ("https", "8.8.8.8", true, true),
            ("http", "1.2.3.4", false, false),
            // Invalid Addresses: حد التحليل يعلّم
            // 999.999.999.999 باطلًا؛ هنا المضيف نفسه
            // لا يُحلَّل IP فلا يمر خاصًا ولا localhost.
            ("http", "999.999.999.999", false, false),
            ("http", "invalid-url", false, false),
            // Edge Cases - Boundary IPs
            ("http", "192.168.0.0", true, false),
            ("http", "192.168.255.255", true, false),
            ("http", "172.16.0.0", true, false),
            ("http", "172.31.255.255", true, false),
            ("http", "10.0.0.0", true, false),
            ("http", "10.255.255.255", true, false),
            ("http", "169.254.0.0", true, false),
            ("http", "169.254.255.255", true, false),
            ("http", "[fe80::]", true, false),
            (
                "http",
                "[febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff]",
                true,
                false,
            ),
        ];
        for (scheme, host, with_private, without_private) in cases {
            let endpoint = parts(scheme, host);
            assert_eq!(
                is_valid_endpoint(endpoint, None, true),
                with_private,
                "{scheme}://{host} private-ips enabled"
            );
            assert_eq!(
                is_valid_endpoint(endpoint, None, false),
                without_private,
                "{scheme}://{host} private-ips disabled"
            );
        }
    }

    #[test]
    fn explicit_private_ip_request_overrides_feature_both_ways() {
        let private = parts("http", "192.168.0.1");
        // طلب صريح true يمر حتى والعلم مطفأ، وfalse
        // يمنع حتى والعلم مفعّل (تعليق الأصل حرفيًا).
        assert!(is_valid_endpoint(private, Some(true), false));
        assert!(!is_valid_endpoint(private, Some(false), true));
        // HTTPS/localhost لا يتأثران بالطلب الصريح.
        assert!(is_valid_endpoint(
            parts("https", "valid-url.com"),
            Some(false),
            false
        ));
        assert!(is_valid_endpoint(
            parts("http", "localhost"),
            Some(false),
            false
        ));
        // رابط باطل عند حد التحليل لا يمر خاصًا.
        let invalid = UrlParts {
            is_valid: false,
            ..private
        };
        assert!(!is_valid_endpoint(invalid, Some(true), true));
    }
}
