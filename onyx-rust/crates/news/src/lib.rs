// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! Brave News في صفحة التبويب الجديد — ترجمة جزئية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//!
//! المترجم حتى الآن من `components/brave_news/`:
//! - `common/locales_helper.{h,cc}` → [`locales_helper`]:
//!   لغات الناشرين، أصغر مجموعة لغات جشعة للقنوات والمشترك
//!   فيهم صراحة، وقرار التفعيل الافتراضي حسب لغة/بلد
//!   المستخدم، باختبارات تعكس `locales_helper_unittest.cc`.
//! - `common/pref_names.{h,cc}` → [`pref_names`]: الثوابت
//!   الـ15 وجدول التسجيل و`IsEnabled` وترحيل صيغة
//!   الاشتراكات القديمة، باختبارات تعكس
//!   `pref_names_unittest.cc`؛ و`common/p3a_pref_names.{h,cc}`
//!   → [`p3a_pref_names`]: ثوابت القياس الـ11 وتسجيلها
//!   ومسح المهجور.
//! - `common/features.{h,cc}` → [`features`]: افتراضيات
//!   الـfeatures الخمسة والبارامترات السبعة المعرّفة (الثامن
//!   معلَن بلا تعريف في الأصل ومسجل كعيب)، و
//!   `common/switches.h` → [`switches`].
//! - `common/subscriptions_snapshot.{h,cc}` →
//!   [`subscriptions_snapshot`]: لقطة الاشتراكات وفروق
//!   الناشرين/القنوات/الخلاصات المباشرة.
//! - `browser/feed_sampling.{h,cc}` → [`feed_sampling`]:
//!   اختيار المقالات (أول/عجلة حظ/عشوائي/طبيعي التوزيع)
//!   بحدّ عشوائية محقون.
//! - موجة 10-B: `common/types.{h,cc}` → [`types`]، و
//!   `browser/peeking_card.{h,cc}` → [`peeking_card`]، و
//!   قلب `browser/signal_calculator.{h,cc}` →
//!   [`signal_calculator`] بحدود متحكمات/سجل محقونة.
//! - موجة 11ب: `browser/feed_generation_info.{h,cc}` →
//!   [`feed_generation_info`] (وزن المقالات واختيارها
//!   واستهلاكها)، و`browser/html_parsing.{h,cc}` →
//!   [`html_parsing`] (روابط خلاصات `<link>`)،
//!   باختبارات الأصل.
//!
//! - موجة 12: `common/brave_news.mojom` →
//!   [`brave_news_mojom`] (إسقاط الأنواع المستعملة وحدّا
//!   Value/GURL)، و`browser/channel_migrator.{h,cc}` →
//!   [`channel_migrator`]، و`browser/combined_feed_parsing`
//!   → [`combined_feed_parsing`]، و
//!   `browser/publishers_parsing` → [`publishers_parsing`]،
//!   وقلب `browser/channels_controller` النقي →
//!   [`channels_controller`]، و`browser/feed_building` →
//!   [`feed_building`] (عرض/فرز/صفحات وبطاقات)،
//!   باختبارات الأصل.
//! - موجة 13أ: `browser/initialization_promise` →
//!   [`initialization_promise`] (قرار التهيئة
//!   وإعاداتها بآثار مضيف صريحة)، و
//!   `browser/brave_news_p3a` → [`brave_news_p3a`]
//!   (قياسات محلية فقط بلا إرسال، بند 40-ج).
//! - موجة 14أ: `browser/brave_news_pref_manager` →
//!   [`brave_news_pref_manager`] (إعداد/اشتراكات/
//!   خلاصات مباشرة/قنوات بمراقبين، تخزين محلي فقط).
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: واجهة
//! React في `browser/resources/`، جلب/تحليل الخلاصات
//! والناشرين والقنوات، بقية `browser/` (المحرك والمتحكمات
//! وبناء الخلاصة وP3A نفسه)، وربط Mojo.
//! مصادر/خلاصات News تأتي من سيرفرات ليست في السورس أصلًا
//! (SPEC-AR.md بند 6)؛ العميل فقط هو ميدان الترجمة، ومحرك
//! Chromium يبقى تحت كما هو بقرار عبد الله (بند 14). حدود
//! ربط الوحدة المترجمة موثقة في [`locales_helper`]، والتفصيل
//! في `docs/WAVE3-NEWS-AR.md`.

#![forbid(unsafe_code)]

pub mod brave_news_mojom;
pub mod brave_news_p3a;
pub mod brave_news_pref_manager;
pub mod channel_migrator;
pub mod channels_controller;
pub mod combined_feed_parsing;
pub mod features;
pub mod feed_building;
pub mod feed_generation_info;
pub mod feed_sampling;
pub mod html_parsing;
pub mod initialization_promise;
pub mod locales_helper;
pub mod p3a_pref_names;
pub mod peeking_card;
pub mod pref_names;
pub mod publishers_parsing;
pub mod signal_calculator;
pub mod subscriptions_snapshot;
pub mod switches;
pub mod types;

pub use locales_helper::{
    get_minimal_locales_set, get_publisher_locales, is_user_in_default_enabled_locale,
    is_user_in_default_enabled_locale_with, Publisher, UserEnabled,
};
