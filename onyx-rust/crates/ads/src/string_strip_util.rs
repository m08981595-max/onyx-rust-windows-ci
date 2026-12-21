// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تجريد نص من غير الحروف/الأرقام — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! `components/brave_ads/core/internal/common/strings/string_strip_util.h`
//! و`string_strip_util.cc`، باختبارات
//! `string_strip_util_unittest.cc` منعكسة حالة بحالة
//! (بانغراماتها نفسها) أسفل الملف. محلي بحت: تنقية نص
//! صفحة للاستهداف المحلي، لا إرسال ولا وجهة.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - RE2 (خارج اللقطة) بنمطي الأصل حرفيًا:
//!   `[[:cntrl:]]|\\(t|n|v|f|r)|[\t\n\v\f\r]|\\x[[:xdigit:]][[:xdigit:]]|[punct]`
//!   وللأبجدي يزيد `|\S*\d+\S*` أخيرًا. المقابل هنا
//!   ماسح يطبق البدائل بترتيبها عند كل موضع (أيسر
//!   تطابق، والبديل الأسبق عند الموضع نفسه): تحكم
//!   ASCII، هروب حرفي، `\xHH`، ترقيم المجموعة
//!   الحرفية، ثم — أبجديًا فقط — أي مقطع غير بياضي
//!   (بياض RE2: مسافة و`\t\n\f\r`) فيه رقم ASCII
//!   يُستبدل كله بمسافة. `\d`/`[[:cntrl:]]` ASCII كما
//!   RE2، والحروف غير ASCII تبقى كما اختبار الأصل.
//! - `base::CollapseWhitespace(UTF16, trim_sequences_with_line_breaks=true)`
//!   (Chromium): مقابلها طيّ أي تتابع بياض Unicode إلى
//!   مسافة واحدة وقصّ الطرفين؛ بعد الاستبدال لا فواصل
//!   أسطر ASCII باقية أصلًا، وجدول بياض Unicode هنا
//!   جدول Rust لا جدول Chromium — حدّ موثق.
//! - `UTF8ToUTF16` على بايتات فاسدة في الأصل فقدي؛
//!   مدخلنا `&str` صالح دائمًا.

/// مجموعة ترقيم الأصل الحرفية قبل `RE2::QuoteMeta`.
const PUNCTUATION: &str = "!\"#$%&'()*+,-./:<=>?@\\[]^_`{|}~";

fn is_re2_whitespace(c: char) -> bool {
    // بياض `\s` في RE2: [\t\n\f\r ] (بلا \v).
    matches!(c, ' ' | '\t' | '\n' | '\u{000c}' | '\r')
}

/// يقابل `Strip` الداخلي: استبدال كل تطابق بمسافة ثم
/// طيّ البياض. `strip_digit_tokens` هو بديل
/// `\S*\d+\S*` الإضافي في النمط الأبجدي فقط.
fn strip(value: &str, strip_digit_tokens: bool) -> String {
    if value.is_empty() {
        return String::new();
    }

    let chars: Vec<char> = value.chars().collect();
    let mut stripped = String::with_capacity(value.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // [[:cntrl:]] ويشمل [\t\n\v\f\r] البديل الثالث.
        if c.is_ascii_control() {
            stripped.push(' ');
            i += 1;
            continue;
        }
        // \\(t|n|v|f|r) هروب حرفي في النص.
        if c == '\\' && i + 1 < chars.len() && matches!(chars[i + 1], 't' | 'n' | 'v' | 'f' | 'r') {
            stripped.push(' ');
            i += 2;
            continue;
        }
        // \\x[[:xdigit:]][[:xdigit:]]
        if c == '\\'
            && i + 3 < chars.len()
            && chars[i + 1] == 'x'
            && chars[i + 2].is_ascii_hexdigit()
            && chars[i + 3].is_ascii_hexdigit()
        {
            stripped.push(' ');
            i += 4;
            continue;
        }
        // [punct] مجموعة الأصل الحرفية.
        if PUNCTUATION.contains(c) {
            stripped.push(' ');
            i += 1;
            continue;
        }
        // \S*\d+\S*: مقطع غير بياضي فيه رقم يُستبدل كله.
        if strip_digit_tokens && !is_re2_whitespace(c) {
            let mut end = i;
            let mut has_digit = false;
            while end < chars.len() && !is_re2_whitespace(chars[end]) {
                has_digit |= chars[end].is_ascii_digit();
                end += 1;
            }
            if has_digit {
                stripped.push(' ');
                i = end;
                continue;
            }
        }
        stripped.push(c);
        i += 1;
    }

    // CollapseWhitespace: تتابع بياض واحد وقصّ الطرفين.
    let mut result = String::with_capacity(stripped.len());
    let mut pending_space = false;
    for c in stripped.chars() {
        if c.is_whitespace() {
            pending_space = !result.is_empty();
        } else {
            if pending_space {
                result.push(' ');
                pending_space = false;
            }
            result.push(c);
        }
    }
    result
}

/// يقابل `StripNonAlphaCharacters`: ترقيم وتحكم وهروب
/// وأي مقطع فيه رقم، كلها إلى مسافات مطوية.
pub fn strip_non_alpha_characters(value: &str) -> String {
    strip(value, true)
}

/// يقابل `StripNonAlphaNumericCharacters`: كالسابق بلا
/// بديل المقاطع الرقمية، فالأرقام تبقى.
pub fn strip_non_alpha_numeric_characters(value: &str) -> String {
    strip(value, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    // محتوى اختبار الأصل حرفيًا ببانغراماته.
    fn content() -> String {
        concat!(
            "  The quick brown fox jumps over the lazy dog. ",
            "$123,000.0 !\"#$%&'()*+,-./:<=>?@\\[]^_`{|}~ 0123456789 \t\n\u{000b}\u{000c}\r ",
            "0x7F x123x a1b2c3 Les naïfs ægithales hâtifs pondant à Noël où il ",
            "gèle sont sûrs d'être déçus en voyant leurs drôles d'œufs abîmés. ",
            "Falsches Üben von Xylophonmusik quält jeden größeren Zwerg. ξεσκεπάζω ",
            "την ψυχοφθόρα \\t\\n\\v\\f\\r βδελυγμία. いろはにほへど　ちりぬるを ",
            "わがよたれぞ　つねならむ うゐのおくやま　けふこえて あさきゆめみじ　",
            "ゑひもせず  "
        )
        .to_string()
    }

    /// يعكس `StripNonAlphaCharactersFromEmptyContent`
    /// و`...FromWhitespace`.
    #[test]
    fn strip_non_alpha_empty_and_whitespace() {
        assert!(strip_non_alpha_characters("").is_empty());
        assert!(strip_non_alpha_characters("   ").is_empty());
    }

    /// يعكس `StripNonAlphaCharacters` بناتجه الحرفي.
    #[test]
    fn strip_non_alpha_matches_upstream() {
        let expected = concat!(
            "The quick brown fox jumps over the lazy dog Les naïfs ægithales hâtifs ",
            "pondant à Noël où il gèle sont sûrs d être déçus en voyant leurs drôles ",
            "d œufs abîmés Falsches Üben von Xylophonmusik quält jeden größeren ",
            "Zwerg ξεσκεπάζω την ψυχοφθόρα βδελυγμία いろはにほへど ちりぬるを ",
            "わがよたれぞ つねならむ うゐのおくやま けふこえて あさきゆめみじ ",
            "ゑひもせず"
        );
        assert_eq!(expected, strip_non_alpha_characters(&content()));
    }

    /// يعكس `StripNonAlphaNumericCharactersFromEmptyContent`
    /// و`...FromWhitespace`.
    #[test]
    fn strip_non_alpha_numeric_empty_and_whitespace() {
        assert!(strip_non_alpha_numeric_characters("").is_empty());
        assert!(strip_non_alpha_numeric_characters("   ").is_empty());
    }

    /// يعكس `StripNonAlphaNumericCharacters` بناتجه الحرفي.
    #[test]
    fn strip_non_alpha_numeric_matches_upstream() {
        let expected = concat!(
            "The quick brown fox jumps over the lazy dog 123 000 0 0123456789 0x7F ",
            "x123x a1b2c3 Les naïfs ægithales hâtifs pondant à Noël où il gèle sont ",
            "sûrs d être déçus en voyant leurs drôles d œufs abîmés Falsches Üben ",
            "von Xylophonmusik quält jeden größeren Zwerg ξεσκεπάζω την ψυχοφθόρα ",
            "βδελυγμία いろはにほへど ちりぬるを わがよたれぞ つねならむ ",
            "うゐのおくやま けふこえて あさきゆめみじ ゑひもせず"
        );
        assert_eq!(expected, strip_non_alpha_numeric_characters(&content()));
    }
}
