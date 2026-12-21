// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تفكيك كود تقسيم فرعي — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! `components/brave_ads/core/internal/common/subdivision/subdivision_util.h`
//! و`subdivision_util.cc`، باختبارات
//! `subdivision_util_unittest.cc` منعكسة حالة بحالة أسفل
//! الملف. محلي بحت: لا كشف موقع ولا وجهة هنا.
//!
//! ## حدود الربط
//! - `base::SplitString(subdivision, "-", TRIM_WHITESPACE,
//!   SPLIT_WANT_NONEMPTY)` (Chromium خارج اللقطة): تقسيم
//!   على `-` مع قصّ بياض ASCII حول كل مكوّن وإسقاط
//!   الفارغ، بنفس دلالة استعمال الأصل؛ بياض غير ASCII
//!   حدّ موثق لا يُقصّ هنا.

/// يقابل `SplitComponents` الداخلي في الأصل.
fn split_components(subdivision: &str) -> Vec<String> {
    subdivision
        .split('-')
        .map(|component| component.trim_matches(|c: char| c.is_ascii_whitespace()))
        .filter(|component| !component.is_empty())
        .map(str::to_string)
        .collect()
}

/// يقابل `GetSubdivisionCountryCode`: مكوّنان بالضبط
/// وإلا `None`، والأول هو كود الدولة.
pub fn get_subdivision_country_code(subdivision: &str) -> Option<String> {
    let components = split_components(subdivision);
    if components.len() != 2 {
        return None;
    }
    components.into_iter().next()
}

/// يقابل `GetSubdivisionCode`: مكوّنان بالضبط وإلا
/// `None`، والأخير هو كود التقسيم.
pub fn get_subdivision_code(subdivision: &str) -> Option<String> {
    let components = split_components(subdivision);
    if components.len() != 2 {
        return None;
    }
    components.into_iter().last()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// يعكس `GetSubdivisionCountryCode` و`DoNotGet...`.
    #[test]
    fn country_code_matches_upstream() {
        assert_eq!(
            Some("US".to_string()),
            get_subdivision_country_code("US-CA")
        );
        assert_eq!(None, get_subdivision_country_code(""));
    }

    /// يعكس `GetSubdivisionCode` و`DoNotGet...`.
    #[test]
    fn subdivision_code_matches_upstream() {
        assert_eq!(Some("CA".to_string()), get_subdivision_code("US-CA"));
        assert_eq!(None, get_subdivision_code(""));
    }
}
