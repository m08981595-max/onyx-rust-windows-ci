// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! مكافآت Rewards — ترجمة جزئية حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، وفق SPEC-AR.md بنود 14 و15 و16 و17: المحرك
//! Chromium يبقى تحت كما هو، وكل طبقة Brave تُترجم مكوّنًا
//! بمكوّن بلا تقريب ولا اختراع، وما لا يُترجم حرفيًا يُسجَّل
//! عيب مطابقة صريحًا.
//!
//! المترجم حتى الآن من `components/brave_rewards/core/`
//! (الموجة الخامسة):
//! - `publisher_utils.{h,cc}` → [`publisher_utils`]: منصات
//!   الناشرين الاجتماعية ومعرّف الناشر من الرابط، باختبارات
//!   تعكس `publisher_utils_unittest.cc` بنفس البيانات.
//! - `rewards_flags.{h,cc}` → [`rewards_flags`]: تحليل
//!   `--rewards=...` بفروعه وترتيبه وتخزينه المؤقت.
//! - `rewards_util.{h,cc}` → [`rewards_util`]: قرار الدعم
//!   (سياسة/feature أندرويد/منطقة OFAC) ودعم المساهمة
//!   التلقائية بحسب الدولة.
//! - `pref_names.h` → [`pref_names`]: الثوابت الـ63 كلها
//!   بترتيب الأصل وقيمها حرفيًا.
//! - `features.{h,cc}` → [`features`]: الـfeatures الستة
//!   بافتراضياتها وشروط منصاتها وأسمائها الصريحة الخمسة.
//! - `core/engine/constants.h` و`global_constants.h` →
//!   [`engine_constants`] بثوابتهما كلها.
//! - `core/engine/hash_prefix_iterator.h` →
//!   [`hash_prefix_iterator`] (مع تسجيل عيب `PrefixAt`).
//! - `core/engine/hash_prefix_store.{h,cc}` →
//!   [`hash_prefix_store`]: صيغة الملف والبحث الثنائي
//!   وSHA-256 محلي، باختبارات الأصل نفسها. ملف محلي فقط.
//! - `core/pref_registry.{h,cc}` → [`pref_registry`]:
//!   التسجيلات الـ49+9 بترتيبها وافتراضياتها.
//! - موجة 10-B: `core/engine/contribution/contribution_util.*`
//!   → [`contribution_util`]، و
//!   `core/engine/database/database_util.*` →
//!   [`database_util`]، و`core/engine/util/time_util.*` →
//!   [`time_util`]، و`core/engine/util/random_util.*` →
//!   [`random_util`] بحدّ عشوائية محقون.
//!
//! - موجة 11أ: `core/engine/publisher/prefix_util.*` →
//!   [`prefix_util`]، و`core/engine/publisher/media/helper.*`
//!   → [`media_helper`]، و`core/engine/logging/event_log_*`
//!   → [`event_log`]، و
//!   `core/engine/notifications/notification_keys.h` →
//!   [`notification_keys`]، والجزء النقي من
//!   `core/engine/parameters/rewards_parameters_provider.*`
//!   → [`rewards_parameters_provider`] باختبار
//!   `DictToParameters` الأصلي؛ الجلب خادمي بلا مقابل.
//! - موجة 14أ: `core/engine/publisher/prefix_list_reader`
//!   → [`prefix_list_reader`]، و`publisher_status_helper`
//!   → [`publisher_status_helper`]، و
//!   `core/engine/initialization_manager` →
//!   [`initialization_manager`].
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: محرك
//! Rewards (`core/engine`)، تسجيل الـprefs
//! (`pref_registry`)، الـmojom، محتوى `content/` وموارد
//! `resources/`، وواجهة Rewards كلها. سيرفرات Rewards
//! (المحافظ والمطالبات وقائمة الناشرين) ليست في السورس
//! وتحتاج مقابلًا عندنا (بند 6)؛ حدود Chromium
//! (`GURL` ونطاقات التسجيل و`PrefService` و`FeatureList`
//! وسطر الأوامر) وحد `components/l10n` موثقة كعيوب مطابقة
//! صريحة في رؤوس الوحدات، والتفصيل وخريطة الملفات في
//! `docs/WAVE5-REWARDS-AR.md`. `brave_ads` مكوّن منفصل في
//! الأصل وليس جزءًا من هذا الـcrate.

#![forbid(unsafe_code)]

pub mod contribution_util;
pub mod database_util;
pub mod engine_constants;
pub mod event_log;
pub mod features;
pub mod hash_prefix_iterator;
pub mod initialization_manager;
pub mod hash_prefix_store;
pub mod media_helper;
pub mod notification_keys;
pub mod pref_names;
pub mod pref_registry;
pub mod prefix_list_reader;
pub mod prefix_util;
pub mod publisher_status_helper;
pub mod publisher_utils;
pub mod random_util;
pub mod rewards_flags;
pub mod rewards_parameters_provider;
pub mod rewards_util;
pub mod time_util;

pub use features::{Platform, RewardsFeatures};
pub use publisher_utils::{
    get_media_platform_from_publisher_id, get_publisher_domain_from_url, get_publisher_id_from_url,
    is_media_platform_url, RegistryControlledDomainsBoundary, UrlParts,
};
pub use rewards_flags::{CommandLineBoundary, Environment, RewardsFlags};
pub use rewards_util::{
    is_auto_contribute_supported_for_country, is_supported, is_unsupported_region,
    IsSupportedOptions, RewardsUtilBoundary,
};

// لا ثوابت هيكل مخترعة هنا (REFERENCE_PATHS/
// REFERENCE_SUBDIRECTORIES/TRANSLATION_STATUS أزيلت في
// المراجعة المستقلة 2، عيب-46، على نمط عيب-22 في المراجعة
// 1: لا مقابل أصلي لها في brave_rewards، وحالة الترجمة
// مكانها الوثائق لا واجهة برمجية مخترعة. بنية المكوّن
// باللقطة content/core/resources بلا browser/ كما هو موثق
// في رأس الملف.)
