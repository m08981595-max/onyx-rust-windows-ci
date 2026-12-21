//! قرارات كوكيز Shields على طلب/ردّ بعينه (موجة 14د).
//!
//! الفجوة التي يسدّها: عندنا كان تجريد ترويسة `Cookie`
//! من الطلب فقط (`strip_cookie_header` في محرك
//! الواجهة)، وبلا أي معالجة لردّ `Set-Cookie` — أي أن
//! متعقّب طرف ثالث كان يُمنع من *إرسال* كوكيزه لكنه
//! يستطيع *زرعها* من الردّ فتعود في طلب طرف أول لاحق.
//! هنا القراران معًا بمستوى `CookieBlockMode` المترجم
//! نفسه، نقيًا بلا شبكة: المضيف يطبّق على ترويسات CEF
//! الحقيقية.
//!
//! قواعد كما سلوك حجب كوكيز الطرف الثالث في Chromium/
//! Brave عندنا: `CrossSiteBlocked` يجرّد/يسقط الطرف
//! الثالث فقط، و`Blocked` الكل، و`Allow` لا شيء.
//! استثناء CHIPS: كوكي `Partitioned` مع `Secure`
//! مقسّمة بمفتاح الطرف الأول فلا تصلح تتبعًا عبر
//! المواقع، فتمرّ حتى عبر المواقع (سلوك Chromium
//! الحالي). وكوكي `SameSite=None` بلا `Secure` غير
//! صالحة أصلًا في Chromium فتُسقَط في كل الأوضاع عدا
//! أن قرارنا لا يغيّر `Allow` — الإسقاط هنا قرار
//! Shields لا تحقق صحة عام، فلا نمسّ `Allow`.

use crate::CookieBlockMode;

/// هل تُجرَّد ترويسة `Cookie` من هذا الطلب؟
/// `is_third_party` محسومة من المضيف/المحرك (PSL عنده).
pub const fn should_strip_cookie_header(mode: CookieBlockMode, is_third_party: bool) -> bool {
    match mode {
        CookieBlockMode::Allow => false,
        CookieBlockMode::Blocked => true,
        CookieBlockMode::CrossSiteBlocked => is_third_party,
    }
}

/// سمات `Set-Cookie` التي يقرأها القرار فقط.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SetCookieAttrs {
    pub secure: bool,
    pub partitioned: bool,
    pub same_site_none: bool,
}

/// تحليل سمات ترويسة `Set-Cookie` واحدة (بلا حساسية
/// حالة، سمات مفصولة بـ`;` بعد زوج الاسم/القيمة).
pub fn parse_set_cookie_attrs(header: &str) -> SetCookieAttrs {
    let mut attrs = SetCookieAttrs::default();
    for part in header.split(';').skip(1) {
        let part = part.trim();
        let (name, value) = match part.split_once('=') {
            Some((name, value)) => (name.trim(), value.trim()),
            None => (part, ""),
        };
        if name.eq_ignore_ascii_case("secure") {
            attrs.secure = true;
        } else if name.eq_ignore_ascii_case("partitioned") {
            attrs.partitioned = true;
        } else if name.eq_ignore_ascii_case("samesite") && value.eq_ignore_ascii_case("none") {
            attrs.same_site_none = true;
        }
    }
    attrs
}

/// اسم كوكي `Set-Cookie` (قبل أول `=` في الجزء الأول)،
/// أو `None` لترويسة بلا زوج اسم/قيمة.
pub fn set_cookie_name(header: &str) -> Option<&str> {
    let first = header.split(';').next()?.trim();
    let (name, _) = first.split_once('=')?;
    let name = name.trim();
    (!name.is_empty()).then_some(name)
}

/// هل تُسقَط هذه الكوكي من ردّ هذا الطلب؟
pub fn should_drop_set_cookie(mode: CookieBlockMode, is_third_party: bool, header: &str) -> bool {
    match mode {
        CookieBlockMode::Allow => false,
        CookieBlockMode::Blocked => true,
        CookieBlockMode::CrossSiteBlocked => {
            if !is_third_party {
                return false;
            }
            let attrs = parse_set_cookie_attrs(header);
            // CHIPS: مقسّمة + آمنة = معزولة بالطرف الأول.
            !(attrs.partitioned && attrs.secure)
        }
    }
}

/// نتيجة تصفية ترويسات `Set-Cookie` ردّ واحد.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetCookieFilter {
    /// الترويسات الباقية بترتيبها الأصلي.
    pub kept: Vec<String>,
    /// أسماء الكوكيز المسقَطة بترتيب إسقاطها (للوحة).
    pub dropped_names: Vec<String>,
}

/// تصفية كل `Set-Cookie` في ردّ: الباقي يصل مخزن
/// الكوكيز، والمسقَط يُعدّ ويُسمّى للوحة Shields.
pub fn filter_set_cookie_headers(
    mode: CookieBlockMode,
    is_third_party: bool,
    headers: &[String],
) -> SetCookieFilter {
    let mut out = SetCookieFilter::default();
    for header in headers {
        if should_drop_set_cookie(mode, is_third_party, header) {
            out.dropped_names
                .push(set_cookie_name(header).unwrap_or("").to_string());
        } else {
            out.kept.push(header.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_header_by_mode_and_party() {
        assert!(!should_strip_cookie_header(CookieBlockMode::Allow, true));
        assert!(should_strip_cookie_header(CookieBlockMode::Blocked, false));
        assert!(should_strip_cookie_header(
            CookieBlockMode::CrossSiteBlocked,
            true
        ));
        assert!(!should_strip_cookie_header(
            CookieBlockMode::CrossSiteBlocked,
            false
        ));
    }

    #[test]
    fn cross_site_drops_third_party_set_cookie() {
        // الفجوة الأصلية: زرع كوكي من ردّ طرف ثالث.
        assert!(should_drop_set_cookie(
            CookieBlockMode::CrossSiteBlocked,
            true,
            "tracker=abc; Domain=tracker.example; Path=/"
        ));
        assert!(!should_drop_set_cookie(
            CookieBlockMode::CrossSiteBlocked,
            false,
            "session=abc; Path=/; HttpOnly"
        ));
        assert!(should_drop_set_cookie(
            CookieBlockMode::Blocked,
            false,
            "session=abc; Path=/"
        ));
        assert!(!should_drop_set_cookie(
            CookieBlockMode::Allow,
            true,
            "tracker=abc; Path=/"
        ));
    }

    #[test]
    fn partitioned_secure_cookie_survives_cross_site() {
        assert!(!should_drop_set_cookie(
            CookieBlockMode::CrossSiteBlocked,
            true,
            "chips=1; Secure; Partitioned; SameSite=None; Path=/"
        ));
        // Partitioned بلا Secure لا تُقبل مقسّمة في
        // Chromium، فلا استثناء لها هنا.
        assert!(should_drop_set_cookie(
            CookieBlockMode::CrossSiteBlocked,
            true,
            "chips=1; Partitioned; SameSite=None; Path=/"
        ));
        // سمات بلا حساسية حالة ومسافات زائدة.
        assert!(!should_drop_set_cookie(
            CookieBlockMode::CrossSiteBlocked,
            true,
            "chips=1;  secure ; PARTITIONED ; Path=/"
        ));
    }

    #[test]
    fn filter_keeps_order_and_names_dropped() {
        let headers = vec![
            "a=1; Path=/".to_string(),
            "b=2; Secure; Partitioned; SameSite=None".to_string(),
            "c=3; Path=/".to_string(),
        ];
        let out = filter_set_cookie_headers(CookieBlockMode::CrossSiteBlocked, true, &headers);
        assert_eq!(out.kept, vec![headers[1].clone()]);
        assert_eq!(out.dropped_names, vec!["a".to_string(), "c".to_string()]);
        // طرف أول: الكل يبقى.
        let out = filter_set_cookie_headers(CookieBlockMode::CrossSiteBlocked, false, &headers);
        assert_eq!(out.kept.len(), 3);
        assert!(out.dropped_names.is_empty());
    }

    #[test]
    fn attrs_and_name_parsing() {
        let attrs = parse_set_cookie_attrs("id=42; Secure; SameSite=None; Partitioned");
        assert!(attrs.secure && attrs.partitioned && attrs.same_site_none);
        assert_eq!(set_cookie_name(" id =42; Path=/"), Some("id"));
        assert_eq!(set_cookie_name("no-equals; Path=/"), None);
        assert_eq!(set_cookie_name("=42; Path=/"), None);
        // قيمة فيها = و; داخل الاسم الأول لا تكسر الاسم.
        assert_eq!(set_cookie_name("tok=a=b=c; Secure"), Some("tok"));
    }
}
