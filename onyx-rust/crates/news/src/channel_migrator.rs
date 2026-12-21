// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترحيل أسماء قنوات News القديمة — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/browser/channel_migrator.h`
//! - `components/brave_news/browser/channel_migrator.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة (تغطيها
//! حالة `ChannelsAreMigrated` في publishers_parsing)؛
//! اختبارات أسفل الملف من عندنا على جدول الأصل كما هو.
//! محلي بحت: إعادة تسمية نصية فقط، لا وجهة شبكية.

/// جدول `kMigrateChannels` في الأصل حرفيًا بترتيبه.
const K_MIGRATE_CHANNELS: [(&str, &str); 5] = [
    ("Celebrity News", "Celebrities"),
    ("Entertainment News", "Entertainment"),
    ("Sport", "Sports"),
    ("Tech News", "Technology"),
    ("Tech Reviews", "Technology"),
];

/// يقابل `GetMigratedChannel`: الاسم المرحَّل إن وجد في
/// الجدول، وإلا القناة كما هي.
pub fn get_migrated_channel(channel: &str) -> String {
    K_MIGRATE_CHANNELS
        .iter()
        .find(|(old, _)| *old == channel)
        .map(|(_, migrated)| (*migrated).to_string())
        .unwrap_or_else(|| channel.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrated_channels_table() {
        assert_eq!(get_migrated_channel("Celebrity News"), "Celebrities");
        assert_eq!(get_migrated_channel("Entertainment News"), "Entertainment");
        assert_eq!(get_migrated_channel("Sport"), "Sports");
        assert_eq!(get_migrated_channel("Tech News"), "Technology");
        assert_eq!(get_migrated_channel("Tech Reviews"), "Technology");
        // غير المرحَّل يبقى كما هو، بما فيه الهدف نفسه
        // وحالة الأحرف المختلفة.
        assert_eq!(get_migrated_channel("Technology"), "Technology");
        assert_eq!(get_migrated_channel("Top News"), "Top News");
        assert_eq!(get_migrated_channel("sport"), "sport");
        assert_eq!(get_migrated_channel(""), "");
    }
}
