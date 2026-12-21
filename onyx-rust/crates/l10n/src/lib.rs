// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `components/l10n/common` — القطع الناقصة فقط التي
//! ثبت غيابها أثناء ربط Ads/Rewards (موجة 15ج، قاعدة
//! عبد الله: الربط على الشبكتين والناقص فقط أثناء الربط):
//! حدود `ads_util`/`rewards_util` المترجمة كانت تستشير
//! `brave_l10n::IsISOCountryCodeOFACSanctioned` بلا أي
//! تنفيذ، وبلد المضيف كان يصل فارغًا لأن تحليل locale
//! (`ParseLocaleSubtags`) غير موجود. المترجم هنا حرفيًا:
//! - `locale_subtag_info.{h,cc}` → [`locale_subtag_info`]
//! - `locale_subtag_parser_util.{h,cc}` →
//!   [`locale_subtag_parser_util`] (بلا ذاكرة الأصل
//!   المؤقتة لآخر locale — تحسين أداء لا سلوك؛ النتيجة
//!   نفسها لكل مدخل، موثق في رأس الوحدة)
//! - `ofac_sanction_util.{h,cc}` + ثابتا القائمتين →
//!   [`ofac_sanction_util`]
//!
//! بقية `components/l10n` (default_locale/prefs/…) لم
//! تُترجم ولا يُدّعى غير ذلك. لا وجهات شبكية هنا.

#![forbid(unsafe_code)]

pub mod locale_subtag_info;
pub mod locale_subtag_parser_util;
pub mod ofac_sanction_util;

pub use locale_subtag_info::LocaleSubtagInfo;
pub use locale_subtag_parser_util::parse_locale_subtags;
pub use ofac_sanction_util::{is_iso_country_code_ofac_sanctioned, is_un_m49_code_ofac_sanctioned};
