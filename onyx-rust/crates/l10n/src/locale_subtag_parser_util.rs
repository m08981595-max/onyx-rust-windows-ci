// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/l10n/common/locale_subtag_parser_util.{h,cc}`
//! بفروعها وترتيبها (variant ثم charset ثم language ثم
//! script ثم country).
//!
//! عيب مطابقة موثق: ذاكرة الأصل المؤقتة لآخر locale
//! (`CachedLocaleSubtag`/`LastLocale` بـ`NoDestructor`)
//! تحسين أداء لا يغير أي نتيجة، فلم تُترجم؛ كل استدعاء
//! يحلّل من جديد بنفس الناتج.

use crate::locale_subtag_info::LocaleSubtagInfo;

const HYPHEN_SEPARATOR: char = '-';
const UNDERSCORE_SEPARATOR: char = '_';
const CODE_SET_SEPARATOR: char = '.';
const VARIANT_SEPARATOR: char = '@';

/// يقابل `NormalizeLocale`: الشرطات قبل charset/variant
/// تصير شرطات سفلية، وما بعدهما يبقى كما هو.
fn normalize_locale(locale: &str) -> String {
    let length = locale
        .find([CODE_SET_SEPARATOR, VARIANT_SEPARATOR])
        .unwrap_or(locale.len());
    let mut normalized = String::with_capacity(locale.len());
    for (index, ch) in locale.char_indices() {
        if index < length && ch == HYPHEN_SEPARATOR {
            normalized.push(UNDERSCORE_SEPARATOR);
        } else {
            normalized.push(ch);
        }
    }
    normalized
}

/// يقابل `brave_l10n::ParseLocaleSubtags`.
pub fn parse_locale_subtags(locale: &str) -> LocaleSubtagInfo {
    let mut locale_subtag = LocaleSubtagInfo::default();

    if locale.is_empty() {
        return locale_subtag;
    }

    let mut text = normalize_locale(locale);

    // Parse variant.
    if let Some(pos) = text.find(VARIANT_SEPARATOR) {
        locale_subtag.variant = text[pos + 1..].to_string();
        text.truncate(pos);
    }

    // Parse charset.
    if let Some(pos) = text.find(CODE_SET_SEPARATOR) {
        locale_subtag.charset = text[pos + 1..].to_string();
        text.truncate(pos);
    }

    // Parse language.
    let Some(pos) = text.find(UNDERSCORE_SEPARATOR) else {
        // No script or country, so return.
        locale_subtag.language = text.to_ascii_lowercase();
        return locale_subtag;
    };
    locale_subtag.language = text[..pos].to_ascii_lowercase();

    let mut last_pos = pos + 1;

    // Parse script.
    if let Some(pos) = text[last_pos..].find(UNDERSCORE_SEPARATOR) {
        let pos = last_pos + pos;
        let script_code = &text[last_pos..pos];
        if !script_code.is_empty() {
            // Script should be sentence case, i.e. "Script".
            let mut script = script_code.to_ascii_lowercase();
            if script.is_ascii() {
                script[..1].make_ascii_uppercase();
            }
            locale_subtag.script = script;
        }
        last_pos = pos + 1;
    }

    // Parse country.
    locale_subtag.country = text[last_pos..].to_ascii_uppercase();

    locale_subtag
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_language_only() {
        assert_eq!(parse_locale_subtags(""), LocaleSubtagInfo::default());
        let info = parse_locale_subtags("EN");
        assert_eq!(info.language, "en");
        assert_eq!(info.country, "");
    }

    #[test]
    fn language_country_hyphen_and_underscore() {
        for locale in ["en_US", "en-us", "EN_US"] {
            let info = parse_locale_subtags(locale);
            assert_eq!(info.language, "en", "{locale}");
            assert_eq!(info.script, "", "{locale}");
            assert_eq!(info.country, "US", "{locale}");
        }
        let info = parse_locale_subtags("ar-EG");
        assert_eq!(info.language, "ar");
        assert_eq!(info.country, "EG");
    }

    #[test]
    fn script_charset_variant() {
        let info = parse_locale_subtags("en_Latn_US");
        assert_eq!(info.language, "en");
        assert_eq!(info.script, "Latn");
        assert_eq!(info.country, "US");

        let info = parse_locale_subtags("en_US.UTF-8");
        assert_eq!(info.country, "US");
        assert_eq!(info.charset, "UTF-8");

        let info = parse_locale_subtags("en_IE@currency=IEP");
        assert_eq!(info.country, "IE");
        assert_eq!(info.variant, "currency=IEP");

        // شرطات charset/variant لا تُطبَّع كما الأصل.
        let info = parse_locale_subtags("en-US.UTF-8");
        assert_eq!(info.language, "en");
        assert_eq!(info.country, "US");
        assert_eq!(info.charset, "UTF-8");
    }

    #[test]
    fn numeric_country_and_original_script_quirk() {
        // UN M.49 / numeric-3 يمر كما هو كبيرًا (أرقام).
        assert_eq!(parse_locale_subtags("en_001").country, "001");
        assert_eq!(parse_locale_subtags("en_840").country, "840");
        // سلوك الأصل حرفيًا: جزء ثالث يجعل الثاني script
        // ولو كان دولة (en_US_POSIX -> script Us).
        let info = parse_locale_subtags("en_US_POSIX");
        assert_eq!(info.script, "Us");
        assert_eq!(info.country, "POSIX");
    }
}
