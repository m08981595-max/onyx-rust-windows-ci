// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية من
//! `components/l10n/common/locale_subtag_info.{h,cc}`.

/// يقابل `brave_l10n::LocaleSubtagInfo` بحقولها وترتيبها.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct LocaleSubtagInfo {
    /// رمز لغة ISO 639-1 صغير الحروف، مثل "es"/"en"/"fr".
    pub language: String,
    /// رمز خط ISO 15924 اختياري بحالة جملة، مثل "Latn"
    /// في "en_Latn_US".
    pub script: String,
    /// رمز دولة ISO 3166-1 alpha-2 كبير الحروف أو رمز
    /// UN M.49، مثل "ES"/"MX"/"001".
    pub country: String,
    /// محدد charset اختياري، مثل "en_US.UTF-8".
    pub charset: String,
    /// متغير اختياري، مثل "en_IE@currency=IEP".
    pub variant: String,
}
