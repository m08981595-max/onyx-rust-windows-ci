// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! إعلانات Ads — ترجمة جزئية حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، وفق SPEC-AR.md بنود 14 و15 و16 و17 و18:
//! المحرك Chromium يبقى تحت كما هو، وكل طبقة Brave تُترجم
//! مكوّنًا بمكوّن بلا تقريب ولا اختراع، والنجاح الاحتفاظ
//! بكل قدرات الأصل والسرعة مكسب إضافي بعدها، وما لا
//! يُترجم حرفيًا يُسجَّل عيب مطابقة صريحًا.
//!
//! المترجم حتى الآن من `components/brave_ads/core/`
//! (الموجة السادسة)، وحدات صغيرة نقية الحدود اختيرت لأن
//! لها اختبارًا أصليًا أو ثوابت قابلة للتحقق الآلي:
//! - `public/ads_util.h` + `internal/ads_util.cc` →
//!   [`ads_util`]: بيئة staging ودعم المنطقة، باختبارات
//!   تعكس `ads_util_unittest.cc` بنفس البيانات والترتيب.
//! - تعداد `EnvironmentType` من `mojom/brave_ads.mojom` +
//!   `internal/command_line_switches/command_line_switches_constants.h`
//!     + `internal/command_line_switches/environment/environment_command_line_switch_parser_util.{h,cc}`
//!       → [`environment`].
//! - `public/ads_constants.h` → [`ads_constants`]: الثوابت
//!   الثلاثة حرفيًا.
//! - `public/prefs/pref_names.h` → [`pref_names`]: الثوابت
//!   الـ30 كلها بترتيب الأصل وقيمها حرفيًا.
//! - خمسة features من `public/` مع تعريفاتها في
//!   `internal/` وثوابت إعلانات الإشعارات → [`features`]:
//!   افتراضياتها وبارامتراتها وشروط منصاتها.
//! - `public/common/locale/locale_util.h` →
//!   [`locale_util`]: الثابتان وحدّ الدالتين.
//! - تعداد `AdType` من الـmojom + `public/ad_units/ad_info.h`
//!   وأنواع الإشعار/التبويب الجديد/نتيجة البحث مع
//!   `IsValid` لكل منها → [`ad_info`]، وتحويل النوع
//!   من/إلى سلسلته المحفوظة (`internal/ad_units/ad_type.*`)
//!   → [`ad_type`]، وتحويل إعلان الإشعار من/إلى قاموس
//!   القيم المحفوظ → [`notification_ad_value_util`].
//! - `public/common/functional/once_closure_task_queue.h`
//!   وتنفيذه → [`once_closure_task_queue`]: طابور مهام
//!   FIFO يُفرَّغ مرة ويوقف القبول قبل التنفيذ.
//! - `public/targeting/geographical/subdivision/supported_subdivisions.h`
//!   وتنفيذه → [`supported_subdivisions`]: جدول US/CA
//!   الـ63 زوجًا حرفيًا.
//! - موجة 10-B: `internal/account/confirmations/confirmation_type.*`
//!   وتعداد الـmojom → [`confirmation_type`]، ومطابقات
//!   الشروط `internal/serving/targeting/condition_matcher/`
//!   (epoch/numerical/pattern وحدّا pref/RE2) →
//!   [`condition_matcher`]، وسقوف الاستبعاد
//!   `internal/serving/eligible_ads/exclusion_rules/` مع
//!   `count_if_until` → [`exclusion_rule_util`].
//!
//! - موجة 11أ: `internal/common/algorithm/split_vector_util.h`
//!   → [`split_vector_util`]، و`internal/common/calendar/`
//!   → [`calendar_util`]، و`internal/common/net/http/`
//!   → [`http_status_code_util`]، و
//!   `internal/common/subdivision/subdivision_util.*` →
//!   [`subdivision_util`]، و`internal/common/strings/`
//!   `string_strip_util.*` → [`string_strip_util`] بحدّ
//!   RE2 موثق، و`internal/common/time/time_constraint_util.*`
//!   → [`time_constraint_util`]، و`internal/account/`
//!   `account_util.*` → [`account_util`] بحدود إعدادات
//!   محقونة — كلها باختبارات الأصل منعكسة.
//! - موجة 13أ: أنواع قاعدة بيانات الـmojom →
//!   [`brave_ads_mojom_db`]، و
//!   `internal/common/database/` →
//!   [`database_column_util`] (ومعها `CreateRow`) و
//!   [`database_table_util`] و
//!   [`database_transaction_util`]، و
//!   `internal/common/random/random_util` →
//!   [`random_util`]، و
//!   `internal/common/strings/string_conversions_util`
//!   → [`string_conversions_util`].
//! - موجة 14أ: `internal/common/time/` → [`time_util`]
//!   و[`time_formatting_util`]، و`internal/common/timer/`
//!   → [`timer`] (أحادي وتراجع أسي)، و
//!   `database_statement_util` → [`database_statement_util`].
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: محرك
//! Ads كله (`internal/` عدا الوحدات أعلاه: الحساب
//! والتأكيدات والكتالوج والتقديم والاستهداف وقاعدة
//! البيانات وغيرها)، و`browser/` و`mojom` عدا تعداد
//! البيئة، وواجهة Ads. سيرفرات Ads (الكتالوج والمُصدِرون
//! والتأكيدات والدفعات) ليست في السورس وتحتاج مقابلًا
//! عندنا (بند 6)؛ حدود Chromium (`PrefService` و
//! `FeatureList` وسطر الأوامر) وحدّا `components/l10n`
//! و`Locale` موثقة كعيوب مطابقة صريحة في رؤوس الوحدات،
//! والتفصيل وخريطة الملفات في `docs/WAVE6-ADS-AR.md`.

#![forbid(unsafe_code)]

pub mod account_util;
pub mod ad_info;
pub mod ad_type;
pub mod ads_constants;
pub mod ads_util;
pub mod brave_ads_mojom_db;
pub mod calendar_util;
pub mod condition_matcher;
pub mod confirmation_type;
pub mod database_column_util;
pub mod database_statement_util;
pub mod database_table_util;
pub mod database_transaction_util;
pub mod environment;
pub mod exclusion_rule_util;
pub mod features;
pub mod http_status_code_util;
pub mod locale_util;
pub mod notification_ad_value_util;
pub mod once_closure_task_queue;
pub mod pref_names;
pub mod random_util;
pub mod split_vector_util;
pub mod string_conversions_util;
pub mod string_strip_util;
pub mod subdivision_util;
pub mod supported_subdivisions;
pub mod time_constraint_util;
pub mod time_formatting_util;
pub mod time_util;
pub mod timer;

pub use ad_info::{
    AdInfo, AdType, NewTabPageAdInfo, NotificationAdInfo, SearchResultAdInfo, TargetUrl,
};
pub use ads_util::{is_staging_environment, is_supported_region, AdsUtilBoundary};
pub use environment::{
    default_environment_type, parse_environment_command_line_switch, EnvironmentType,
    RewardsEnvironment,
};
pub use features::Platform;
pub use locale_util::{current_country_code, current_language_code, LocaleBoundary};
