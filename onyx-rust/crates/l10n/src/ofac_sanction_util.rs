// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/l10n/common/ofac_sanction_util.{h,cc}`
//! وقائمتيها
//! `ofac_sanctioned_iso_3166_1_country_code_constants.h`
//! و`ofac_sanctioned_un_m49_code_constants.h` بعناصرهما
//! وترتيبهما. اختبارات أسفل الملف تعكس حالات
//! `ofac_sanction_util_unittest.cc` في الدولة والعقوبة
//! (تحليل locale نفسه في [`crate::locale_subtag_parser_util`]).

/// يقابل `kOFACSactionedISO31661CountryCodes` (الاسم
/// بإملاء الأصل نفسه). القائمة مشتقة من الفئة 3 في
/// مرجع الأصل المذكور في الترويسة.
pub const OFAC_SANCTIONED_ISO_3166_1_COUNTRY_CODES: &[&str] = &[
    // ISO 3166-1 alpha-2
    "BY", // Belarus
    "CU", // Cuba
    "IR", // Iran
    "KP", // North Korea
    "MD", // Moldova
    "RU", // Russia
    "TZ", // Tanzania
    "UA", // Ukraine (includes Crimea, Donetsk, and Luhansk regions)
    "VE", // Venezuela
    // ISO 3166-1 alpha-3
    "BLR", // Belarus
    "CUB", // Cuba
    "IRN", // Iran
    "MDA", // Moldova
    "PRK", // North Korea
    "RUS", // Russia
    "TZA", // Tanzania
    "UKR", // Ukraine (includes Crimea, Donetsk, and Luhansk regions)
    "VEN", // Venezuela
    // ISO 3166-1 numeric-3
    "112", // Belarus
    "192", // Cuba
    "364", // Iran
    "408", // North Korea
    "498", // Moldova
    "643", // Russia
    "804", // Ukraine (includes Crimea, Donetsk, and Luhansk regions)
    "834", // Tanzania
    "862", // Venezuela
];

/// يقابل `kOFACSactionedUnM49Codes` (الاسم بإملاء الأصل).
/// عقوبة رمز UN M.49 تحجب كل دوله كما تحذير الأصل.
pub const OFAC_SANCTIONED_UN_M49_CODES: &[&str] = &[
    "001", // World which includes sanctioned countries.
    "005", // South America which includes sanctioned Venezuela.
    "014", // Eastern Africa which includes Tanzania.
    "029", // Caribbean which includes sanctioned Cuba.
    "030", // Eastern Asia which includes sanctioned North Korea.
    "034", // Southern Asia which includes sanctioned Iran.
    "151", // Eastern Europe (including Northern Asia) which includes
           // sanctioned Belarus, Moldova, Russia, and Ukraine.
];

/// يقابل `brave_l10n::IsISOCountryCodeOFACSanctioned`:
/// يدعم alpha-2 وalpha-3 وnumeric-3، والمقارنة بعد
/// رفع ASCII كما `base::ToUpperASCII` في الأصل.
pub fn is_iso_country_code_ofac_sanctioned(country_code: &str) -> bool {
    OFAC_SANCTIONED_ISO_3166_1_COUNTRY_CODES.contains(&country_code.to_ascii_uppercase().as_str())
}

/// يقابل `brave_l10n::IsUNM49CodeOFACSanctioned`:
/// مقارنة حرفية بلا رفع حالة كما الأصل.
pub fn is_un_m49_code_ofac_sanctioned(code: &str) -> bool {
    OFAC_SANCTIONED_UN_M49_CODES.contains(&code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_locale_subtags;

    /// حالات `ofac_sanction_util_unittest.cc`: locale ->
    /// (دولة، معاقبة ISO، معاقبة عند تفعيل UN M.49).
    #[test]
    fn original_unittest_locale_cases() {
        let cases: &[(&str, &str, bool, bool)] = &[
            ("", "", false, false),
            ("en", "", false, false),
            ("en_US", "US", false, false),
            ("en_BY", "BY", true, true),
            ("en_CU", "CU", true, true),
            ("en_IR", "IR", true, true),
            ("en_MD", "MD", true, true),
            ("en_KP", "KP", true, true),
            ("en_RU", "RU", true, true),
            ("en_SY", "SY", false, false),
            ("en_UA", "UA", true, true),
            ("en_840", "840", false, false),
            ("en_112", "112", true, true),
            ("en_192", "192", true, true),
            ("en_364", "364", true, true),
            ("en_498", "498", true, true),
            ("en_408", "408", true, true),
            ("en_643", "643", true, true),
            ("en_760", "760", false, false),
            ("en_804", "804", true, true),
            ("en_001", "001", false, true),
            ("en_029", "029", false, true),
            ("en_030", "030", false, true),
            ("en_034", "034", false, true),
            ("en_145", "145", false, false),
            ("en_151", "151", false, true),
        ];
        for (locale, country, iso, with_m49) in cases {
            let parsed = parse_locale_subtags(locale);
            assert_eq!(parsed.country, *country, "{locale}");
            let sanctioned = is_iso_country_code_ofac_sanctioned(&parsed.country);
            assert_eq!(sanctioned, *iso, "{locale}");
            let sanctioned_m49 = sanctioned || is_un_m49_code_ofac_sanctioned(&parsed.country);
            assert_eq!(sanctioned_m49, *with_m49, "{locale}");
        }
    }

    #[test]
    fn alpha3_and_case_insensitive_iso_only() {
        assert!(is_iso_country_code_ofac_sanctioned("cub"));
        assert!(is_iso_country_code_ofac_sanctioned("VEN"));
        assert!(is_iso_country_code_ofac_sanctioned("834"));
        assert!(!is_iso_country_code_ofac_sanctioned("EG"));
        assert!(!is_iso_country_code_ofac_sanctioned(""));
        // UN M.49 حرفي بلا رفع ولا قصّ.
        assert!(is_un_m49_code_ofac_sanctioned("005"));
        assert!(!is_un_m49_code_ofac_sanctioned("5"));
        assert!(!is_un_m49_code_ofac_sanctioned("840"));
    }
}
