// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! التقسيمات الفرعية المدعومة للاستهداف الجغرافي — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_ads/core/public/targeting/geographical/subdivision/supported_subdivisions.h`
//! - `components/brave_ads/core/internal/targeting/geographical/subdivision/supported_subdivisions.cc`
//!   (الدولتان وكل الأزواج الـ63 بترتيب الأصل وقيمه حرفيًا؛
//!   وُلّد الجدول آليًا من ملف الأصل وتحققت الاختبارات من
//!   العدد والترتيب والفرادة).
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات أسفل
//! الملف من عندنا على الجدول كما هو. تعليق صيغة الأصل: رمز
//! دولة ISO ثم تقسيماتها كما في ISO 3166-2.
//!
//! ## حدود الربط
//! - الأصل `absl::flat_hash_map` متداخلة خلف `NoDestructor`
//!   ثابت؛ هنا شرائح ثابتة مرتبة بترتيب إدخال الأصل نفسه
//!   (ترتيب تجوال خريطة التجزئة في الأصل غير محدد أصلًا،
//!   فالمحتوى هو العقد لا ترتيب التجوال). لا تخصيص ولا
//!   تهيئة كسولة.
//! - هذه بيانات محلية فقط: كشف تقسيم المستخدم وجلب أي شيء
//!   من الشبكة خارج هذه الوحدة ولم يُترجما هنا، ولا وجهات
//!   خارجية فيها.

/// مقابل `SubdivisionMap`: أزواج (رمز التقسيم، الاسم).
pub type SubdivisionMap = [(&'static str, &'static str)];

/// مقابل `SupportedSubdivisionMap`: أزواج (رمز الدولة،
/// تقسيماتها) بترتيب إدخال الأصل: US ثم CA.
pub type SupportedSubdivisionMap = [(&'static str, &'static SubdivisionMap)];

static SUPPORTED_SUBDIVISIONS: &SupportedSubdivisionMap = &[
    (
        "US",
        &[
            // United States of America states.
            ("US-AL", "Alabama"),
            ("US-AK", "Alaska"),
            ("US-AZ", "Arizona"),
            ("US-AR", "Arkansas"),
            ("US-CA", "California"),
            ("US-CO", "Colorado"),
            ("US-CT", "Connecticut"),
            ("US-DE", "Delaware"),
            ("US-FL", "Florida"),
            ("US-GA", "Georgia"),
            ("US-HI", "Hawaii"),
            ("US-ID", "Idaho"),
            ("US-IL", "Illinois"),
            ("US-IN", "Indiana"),
            ("US-IA", "Iowa"),
            ("US-KS", "Kansas"),
            ("US-KY", "Kentucky"),
            ("US-LA", "Louisiana"),
            ("US-ME", "Maine"),
            ("US-MD", "Maryland"),
            ("US-MA", "Massachusetts"),
            ("US-MI", "Michigan"),
            ("US-MN", "Minnesota"),
            ("US-MS", "Mississippi"),
            ("US-MO", "Missouri"),
            ("US-MT", "Montana"),
            ("US-NE", "Nebraska"),
            ("US-NV", "Nevada"),
            ("US-NH", "New Hampshire"),
            ("US-NJ", "New Jersey"),
            ("US-NM", "New Mexico"),
            ("US-NY", "New York"),
            ("US-NC", "North Carolina"),
            ("US-ND", "North Dakota"),
            ("US-OH", "Ohio"),
            ("US-OK", "Oklahoma"),
            ("US-OR", "Oregon"),
            ("US-PA", "Pennsylvania"),
            ("US-RI", "Rhode Island"),
            ("US-SC", "South Carolina"),
            ("US-SD", "South Dakota"),
            ("US-TN", "Tennessee"),
            ("US-TX", "Texas"),
            ("US-UT", "Utah"),
            ("US-VT", "Vermont"),
            ("US-VA", "Virginia"),
            ("US-WA", "Washington"),
            ("US-WV", "West Virginia"),
            ("US-WI", "Wisconsin"),
            ("US-WY", "Wyoming"),
        ] as &SubdivisionMap,
    ),
    (
        "CA",
        &[
            // Canadian provinces.
            ("CA-AB", "Alberta"),
            ("CA-BC", "British Columbia"),
            ("CA-MB", "Manitoba"),
            ("CA-NB", "New Brunswick"),
            ("CA-NL", "Newfoundland and Labrador"),
            ("CA-NS", "Nova Scotia"),
            ("CA-NT", "Northwest Territories"),
            ("CA-NU", "Nunavut"),
            ("CA-ON", "Ontario"),
            ("CA-PE", "Prince Edward Island"),
            ("CA-QC", "Quebec"),
            ("CA-SK", "Saskatchewan"),
            ("CA-YT", "Yukon"),
        ] as &SubdivisionMap,
    ),
];

/// مقابل `GetSupportedSubdivisions()`: مرجع للجدول الثابت
/// نفسه كل مرة، كما `NoDestructor` في الأصل.
pub fn get_supported_subdivisions() -> &'static SupportedSubdivisionMap {
    SUPPORTED_SUBDIVISIONS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn countries_and_counts_match_original() {
        let map = get_supported_subdivisions();
        assert_eq!(map.len(), 2);
        assert_eq!(map[0].0, "US");
        assert_eq!(map[0].1.len(), 50);
        assert_eq!(map[1].0, "CA");
        assert_eq!(map[1].1.len(), 13);
    }

    #[test]
    fn boundary_entries_match_original_order() {
        let map = get_supported_subdivisions();
        assert_eq!(map[0].1[0], ("US-AL", "Alabama"));
        assert_eq!(map[0].1[49], ("US-WY", "Wyoming"));
        assert_eq!(map[1].1[0], ("CA-AB", "Alberta"));
        assert_eq!(map[1].1[12], ("CA-YT", "Yukon"));
        // عينة وسطية من كل دولة كما في الأصل.
        assert!(map[0].1.contains(&("US-NY", "New York")));
        assert!(map[1].1.contains(&("CA-NL", "Newfoundland and Labrador")));
    }

    #[test]
    fn codes_are_unique_and_carry_country_prefix() {
        let mut seen = BTreeSet::new();
        for (country, subdivisions) in get_supported_subdivisions() {
            for (code, name) in *subdivisions {
                assert!(seen.insert(*code), "duplicate subdivision code");
                assert!(code.starts_with(country));
                assert_eq!(&code[2..3], "-");
                assert!(!name.is_empty());
            }
        }
        assert_eq!(seen.len(), 63);
    }

    #[test]
    fn same_static_table_every_call() {
        assert!(std::ptr::eq(
            get_supported_subdivisions(),
            get_supported_subdivisions()
        ));
    }
}
