// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! مفاتيح سطر أوامر Brave News — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف `components/brave_news/common/switches.h` (ثابته
//! الوحيد حرفيًا). قراءة سطر الأوامر نفسها حدّ ربط لم
//! تُترجم هنا، ولا وجهة خارجية في هذه الوحدة.

// Allow overriding the region for Brave News feeds (e.g. ja, en_US ect.)
// (تعليق الأصل حرفيًا، بخطئه الإملائي كما هو)
/// `kBraveNewsRegion`
pub const BRAVE_NEWS_REGION_SWITCH: &str = "brave-news-region";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_matches_original() {
        assert_eq!(BRAVE_NEWS_REGION_SWITCH, "brave-news-region");
    }
}
