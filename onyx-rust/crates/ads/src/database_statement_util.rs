// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! تحويل وقت Ads إلى قيمة SQL نصية — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/internal/common/database/database_statement_util.h`
//! - `components/brave_ads/core/internal/common/database/database_statement_util.cc`
//!
//! محلي بحت: تحويل عدد إلى نص، لا قاعدة تُفتح ولا
//! خدمة هنا؛ تنفيذ SQL عند مدير قاعدة البيانات حدّ
//! مضيف كما في وحدات قاعدة بيانات موجة 13أ.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `sql::Statement::TimeToSqlValue` في Chromium
//!   يعيد ميكروثواني منذ Windows epoch ‏(1601)؛
//!   المدخل هنا ميكروثواني Unix فيُضاف فارق العصرين
//!   11644473600 ثانية كما في وحدات مترجمة سابقة،
//!   و`base::NumberToString` تنسيق عشري قياسي.

/// فارق Windows epoch ‏(1601) عن Unix epoch
/// بالميكروثانية.
pub const WINDOWS_EPOCH_OFFSET_MICROS: i64 = 11_644_473_600_000_000;

// Convert a time to a SQL value. (تعليق الأصل حرفيًا)
/// يقابل `database::TimeToSqlValueAsString` بمدخل
/// ميكروثواني Unix (انظر رأس الوحدة).
pub fn time_to_sql_value_as_string(unix_micros: i64) -> String {
    (unix_micros + WINDOWS_EPOCH_OFFSET_MICROS).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_unix_epoch_and_known_time() {
        assert_eq!(time_to_sql_value_as_string(0), "11644473600000000");
        // 2020-01-01T00:00:00Z = 1577836800 ثانية Unix.
        assert_eq!(
            time_to_sql_value_as_string(1_577_836_800_000_000),
            "13222310400000000"
        );
        // Windows epoch نفسه يعود صفرًا.
        assert_eq!(
            time_to_sql_value_as_string(-WINDOWS_EPOCH_OFFSET_MICROS),
            "0"
        );
    }
}
