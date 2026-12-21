// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at http://mozilla.org/MPL/2.0/.

//! واجهة المستخدم وصفحة التبويب الجديد — ترجمة جزئية حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)، وفق
//! SPEC-AR.md بنود 13–17: المحرك Chromium يبقى تحت كما هو
//! (بند 14)، والترجمة مكوّنًا بمكوّن بلا تقريب ولا اختراع
//! (بند 15)، وما لا يُترجم حرفيًا عيب مطابقة صريح.
//!
//! المترجم حتى الآن (الموجة الخامسة) من
//! `components/ntp_background_images/`:
//! - `common/` كاملة → [`ntp_common`]: الثوابت وأسماء الـprefs
//!   السبعة و`view_counter_pref_registry` بتسجيلاته وترحيله.
//! - ثوابت وقرارات `browser/` الصغيرة → [`ntp_browser`]:
//!   `features` و`switches` و`url_constants` و`ntp_p3a_util`
//!   و`component_ready_callback` وعلم بناء الخلفية المخصصة.
//! - `browser/ntp_background_images_data.{h,cc}` → [`ntp_data`].
//! - `browser/view_counter_model.{h,cc}` → [`view_counter_model`]
//!   باختبارات تعكس اختبارات الأصل التسعة.
//! - منطق قرارات `browser/ntp_background_images_service.{h,cc}`
//!   النقي → [`ntp_service`].
//! - `browser/wallpapers/` عدا مزوّد New Tab Takeover →
//!   [`ntp_wallpapers`]: المزوّدون الأربعة والـselector والـutil.
//! - `browser/sponsored_content/ntp_sponsored_content_source_
//!   util.{h,cc}` → [`ntp_sponsored_content_util`]: حارس مسار
//!   طلب المحتوى المموّل ضد تجاوز المسار، محلي فقط.
//! - `browser/sponsored_content/new_tab_takeover/new_tab_
//!   takeover_{infobar,disclosure_tooltip}_util.{h,cc}` →
//!   [`new_tab_takeover_disclosure`]: قرارا الإفصاح وعدّادهما
//!   المشترك كما في الأصل حرفيًا.
//! - `brave_new_tab_ui/helpers/colorUtil.ts` (موجة 10 C) →
//!   [`ntp_color_util`]: تحليل لون الخلفية وإضاءته
//!   النسبية ونسبة التباين وقابلية القراءة باختبارات
//!   الأصل، بكاش/عتبة حالة صريحة.
//! - `browser/view_counter_service.{h,cc}` (موجة 11ب) →
//!   [`view_counter_service`]: قلب قرارات عدّاد
//!   المشاهدات (إظهار الخلفية/الاستيلاء، توازن تسجيل
//!   المكوّن، هيستوجرامات P3A) بآثار typed للمضيف.
//! - `brave_new_tab_ui` شبكة المواقع/مكدس الودجت
//!   (موجة 10 C) → [`ntp_grid_stack`]: أنواع الأفعال
//!   وحالة الشبكة وتخزينها وreducerاها بآثار typed
//!   للمضيف، بلا Redux ولا تخزين متصفح هنا.
//! - `browser/sponsored_content/new_tab_takeover/
//!   ntp_sponsored_content_data.{h,cc}` (موجة 14أ) →
//!   [`ntp_sponsored_content_data`]: تحليل حملات/
//!   creatives وتصفية ملفات مفقودة وحراس مسار،
//!   محلي فقط وجلب المكوّن بوابته خدمتنا.
//!
//! بقية الواجهة لم تُترجم بعد ولا يُدّعى غير ذلك: بقية
//! `ntp_background_images` (بيانات المحتوى المموّل ومواقعه
//! ومصادره عدا حارس المسار وعدّاد الإفصاح،
//! مثبّت المكوّن، خدمة الخلفية
//! المخصصة، الـmojom)، و`browser/ui/` و`ui/` كاملتين
//! (نوافذ وتبويبات وأشرطة أدوات ورسم). سيرفرات صور/مكوّنات
//! Brave ليست في السورس وتحتاج مقابلًا عندنا (بند 6)؛ حدود
//! Chromium وعيوب المطابقة الصريحة موثقة في رأس كل وحدة،
//! والتفصيل وخريطة الملفات في `docs/WAVE5-NTP-AR.md`.

#![forbid(unsafe_code)]

pub mod new_tab_takeover_disclosure;
pub mod ntp_browser;
pub mod ntp_color_util;
pub mod ntp_common;
pub mod ntp_data;
pub mod ntp_grid_stack;
pub mod ntp_service;
pub mod ntp_sponsored_content_data;
pub mod ntp_sponsored_content_util;
pub mod ntp_wallpapers;
pub mod view_counter_model;
pub mod view_counter_service;
