// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! استخراج روابط الخلاصات من مستند HTML — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/browser/html_parsing.{h,cc}`
//!
//! باختبار يعكس `html_parsing_unittest.cc` بحالته
//! (مقتطفات عينة الأصل الحاسمة، لا نصها الكامل).
//! تحليل محلي لنص وصل أصلًا؛ لا جلب ولا وجهة هنا.
//!
//! ## حدود الربط
//! - `base::ConvertToUtf8AndNormalize(raw_body, charset)`
//!   حد ICU عند المضيف: المدخل هنا `Option<&str>`،
//!   و`None` يقابل فشل التحويل فيرجع فارغًا كما الأصل.
//! - أنماط RE2 الأربعة في الأصل تُنفذ بمسح حرفي
//!   مكافئ لصيغها الثابتة (`(?i)(<\s*link [^>]+>)` ثم
//!   `rel=`/`type=`/`href=` بقيم مقتبسة مزدوجًا)، بلا
//!   محرك regex؛ المطابقة الجزئية الأولى كما
//!   `PartialMatch`، وقيم `rel`/`type` حساسة لحالة
//!   الأحرف في مجموعتي الدعم كما الأصل.
//! - `GURL::Resolve` و`is_valid` حد مضيف محقون
//!   (`resolve`)؛ و[`resolve_relative_url`] حلّال
//!   محلي بسيط للحالات الشائعة (مطلق/جذري/نسبي) لا
//!   يُدّعى أنه GURL كامل.

/// مقابل `kSupportedFeedTypes` بترتيب الأصل.
pub const SUPPORTED_FEED_TYPES: [&str; 5] = [
    "application/atom+xml",
    "application/json",
    "application/rss+atom",
    "application/rss+xml",
    "application/xml",
];

/// مقابل `kSupportedRels` بترتيب الأصل.
pub const SUPPORTED_RELS: [&str; 2] = ["alternate", "service.feed"];

/// يقابل نمط `(?i)(<\s*link [^>]+>)`: يعيد (نص الرابط،
/// موضع ما بعده) لأول مطابقة من `from`.
fn find_link_element(html: &str, from: usize) -> Option<(&str, usize)> {
    let bytes = html.as_bytes();
    let mut i = from;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        // `link ` حرفيًا مع مسافة أخيرة، بلا حساسية حالة.
        if j + 5 <= bytes.len()
            && bytes[j..j + 4].eq_ignore_ascii_case(b"link")
            && bytes[j + 4] == b' '
        {
            let rest = &html[j + 5..];
            if let Some(gt) = rest.find('>') {
                if gt > 0 {
                    let end = j + 5 + gt + 1;
                    return Some((&html[i..end], end));
                }
            }
        }
        i += 1;
    }
    None
}

/// يقابل `(?i)name="([^"]*)"` أو `([^"]+)` بمطابقة جزئية
/// أولى داخل نص الرابط.
fn extract_attribute<'a>(link_text: &'a str, name: &str, allow_empty: bool) -> Option<&'a str> {
    let bytes = link_text.as_bytes();
    let needle_len = name.len() + 2; // name + ="
    if bytes.len() < needle_len {
        return None;
    }
    for i in 0..=bytes.len() - needle_len {
        if bytes[i..i + name.len()].eq_ignore_ascii_case(name.as_bytes())
            && bytes[i + name.len()] == b'='
            && bytes[i + name.len() + 1] == b'"'
        {
            let value_start = i + needle_len;
            let rest = &link_text[value_start..];
            if let Some(end) = rest.find('"') {
                let value = &rest[..end];
                if allow_empty || !value.is_empty() {
                    return Some(value);
                }
                // RE2 يجرب الموضع التالي عند فشل `+`.
                continue;
            }
            return None;
        }
    }
    None
}

/// مقابل `GetFeedURLsFromHTMLDocument`: روابط خلاصات
/// عناصر `<link>` المدعومة بترتيب ظهورها، محلولة ضد
/// رابط المستند بحد `resolve` (انظر رأس الوحدة).
pub fn get_feed_urls_from_html_document(
    converted_html_body: Option<&str>,
    html_url: &str,
    resolve: &dyn Fn(&str, &str) -> Option<String>,
) -> Vec<String> {
    let Some(html_body) = converted_html_body else {
        return Vec::new();
    };

    let mut results = Vec::new();
    // Find most `<link` elements from most types of html documents
    // (تعليق الأصل)
    let mut from = 0;
    while let Some((link_text, next)) = find_link_element(html_body, from) {
        from = next;
        let Some(rel) = extract_attribute(link_text, "rel", true) else {
            continue;
        };
        if !rel.is_ascii() || !SUPPORTED_RELS.contains(&rel) {
            continue;
        }
        let Some(content_type) = extract_attribute(link_text, "type", false) else {
            continue;
        };
        if !content_type.is_ascii() || !SUPPORTED_FEED_TYPES.contains(&content_type) {
            continue;
        }
        let Some(href) = extract_attribute(link_text, "href", false) else {
            continue;
        };
        if href.is_empty() || !href.is_ascii() {
            continue;
        }
        let Some(feed_url) = resolve(html_url, href) else {
            continue;
        };
        results.push(feed_url);
    }
    results
}

/// حلّال محلي بسيط لحد `GURL::Resolve` (انظر رأس
/// الوحدة): مطلق بمخطط، أو `//host`، أو جذري `/`، أو
/// نسبي يُدمج في مجلد الأساس مع طي `.`/`..` البسيط.
/// يعيد `None` لما لا مخطط صالح له أو فيه مسافات/تحكم.
pub fn resolve_relative_url(base: &str, href: &str) -> Option<String> {
    if href.chars().any(|c| c.is_control() || c == ' ') {
        return None;
    }
    if let Some(colon) = href.find(':') {
        let scheme = &href[..colon];
        let valid_scheme = !scheme.is_empty()
            && scheme
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        // مخطط قبل أي `/`/`?`/`#` يعني رابطًا مطلقًا.
        if valid_scheme && !scheme.contains(['/', '?', '#']) && colon + 1 < href.len() {
            return Some(href.to_string());
        }
    }
    let (base_scheme, base_rest) = base.split_once("://")?;
    let (base_host, base_path) = match base_rest.find('/') {
        Some(idx) => (&base_rest[..idx], &base_rest[idx..]),
        None => (base_rest, "/"),
    };
    if base_host.is_empty() {
        return None;
    }
    if let Some(rest) = href.strip_prefix("//") {
        if rest.is_empty() {
            return None;
        }
        return Some(format!("{base_scheme}://{rest}"));
    }
    if href.starts_with('/') {
        return Some(format!("{base_scheme}://{base_host}{href}"));
    }
    if href.starts_with('?') || href.starts_with('#') {
        let path = base_path.split(['?', '#']).next().unwrap_or("/");
        return Some(format!("{base_scheme}://{base_host}{path}{href}"));
    }
    let dir = match base_path.rfind('/') {
        Some(idx) => &base_path[..=idx],
        None => "/",
    };
    let mut segments: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    let (href_path, suffix) = match href.find(['?', '#']) {
        Some(idx) => (&href[..idx], &href[idx..]),
        None => (href, ""),
    };
    for segment in href_path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    Some(format!(
        "{base_scheme}://{base_host}/{}{suffix}",
        segments.join("/")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    // عينة `html_parsing_unittest.cc` بمقتطفاتها الحاسمة:
    // ثلاثة عناصر link، اثنان فقط خلاصتان صالحتان.
    fn get_html() -> &'static str {
        r#"
    <script data-schema="Organization" type="application/ld+json">
            {"name":"The Guardian","url":"http://www.theguardian.com/"}
        </script>
        < link extra="hi" rel="alternate" href="ios-app://409128287/gnmguardian/us?contenttype=front&amp;source=google" />
    <meta name="robots" content="max-image-preview:large">
    <link rel="alternate" href="https://www.theguardian.com/us/rss" title="RSS" type="application/rss+xml" >
    <link rel="petemill" href="everywhere" />
    <link rel="service.feed" type="application/json" href="/rss-relative-test" />
    "#
    }

    #[test]
    fn get_feed_urls_from_html() {
        let feed_urls = get_feed_urls_from_html_document(
            Some(get_html()),
            "https://www.example.com/page",
            &resolve_relative_url,
        );
        // There are 3 <link> elements in the sample.
        // But only 2 should be treated as valid pointers to potential feeds.
        // (تعليق الأصل؛ العينة هنا مقتطعة وعناصرها أكثر عددًا
        // لكن الصالح منها اثنان كما الأصل)
        assert_eq!(feed_urls.len(), 2);
        assert_eq!(feed_urls[0], "https://www.theguardian.com/us/rss");
        assert_eq!(feed_urls[1], "https://www.example.com/rss-relative-test");
    }

    // من عندنا: فروع الرفض في الأصل.
    #[test]
    fn rejects_unsupported_and_malformed_links() {
        let html = concat!(
            // rel بحالة أحرف مختلفة: المجموعة حساسة للحالة.
            r#"<link rel="Alternate" type="application/rss+xml" href="/a">"#,
            // type غير مدعوم.
            r#"<link rel="alternate" type="text/html" href="/b">"#,
            // href فارغ لا يطابق `+`.
            r#"<link rel="alternate" type="application/atom+xml" href="">"#,
            // بلا rel.
            r#"<link type="application/atom+xml" href="/d">"#,
            // صالح: أسماء سمات بحالة مختلفة (النمط (?i)).
            r#"<LINK REL="alternate" TYPE="application/atom+xml" HREF="feed.xml">"#,
        );
        let urls = get_feed_urls_from_html_document(
            Some(html),
            "https://example.com/news/index.html",
            &resolve_relative_url,
        );
        assert_eq!(urls, ["https://example.com/news/feed.xml"]);

        // فشل تحويل الترميز عند المضيف = فارغ كما الأصل.
        assert!(get_feed_urls_from_html_document(
            None,
            "https://example.com/",
            &resolve_relative_url
        )
        .is_empty());
    }

    #[test]
    fn resolve_relative_url_cases() {
        let base = "https://example.com/a/b/page.html?x=1";
        assert_eq!(
            resolve_relative_url(base, "../feed").as_deref(),
            Some("https://example.com/a/feed")
        );
        assert_eq!(
            resolve_relative_url(base, "//cdn.example.com/f").as_deref(),
            Some("https://cdn.example.com/f")
        );
        assert_eq!(
            resolve_relative_url(base, "?y=2").as_deref(),
            Some("https://example.com/a/b/page.html?y=2")
        );
        assert_eq!(resolve_relative_url(base, "has space"), None);
        assert_eq!(resolve_relative_url("not a url", "/f"), None);
    }
}
