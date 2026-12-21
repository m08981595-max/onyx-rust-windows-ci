// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات أعمدة قاعدة بيانات Ads — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_ads/core/internal/common/database/database_column_util.h`
//! - `components/brave_ads/core/internal/common/database/database_column_util.cc`
//! - ومعها `database_row_util.{h,cc}` (`CreateRow`)
//!   لأنها الطرف المقابل لقراءة الأعمدة نفسها.
//!
//! لا اختبار أصلي مباشر لهاتين الوحدتين في اللقطة؛
//! اختبارات أسفل الملف من عندنا على منطق الأصل كما
//! هو. ربط/قراءة قيم محلية فقط، لا SQL يُنفَّذ هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `sql::Statement` حدّ [`SqlStatementBoundary`]
//!   بعمليات الربط والقراءة السبع كما الأصل؛
//!   `base::Time`/`TimeDelta` إسقاطا
//!   [`DbTime`]/[`DbTimeDelta`] بميكروثوانيهما.
//! - `CHECK`/`CHECK_LT`/`CHECK_EQ` إيقاف فوري كما
//!   الأصل (بند 19): عدد أعمدة/صفوف صفر، وعمود خارج
//!   الصف أو بنوع مخالف، لا قيم افتراضية صامتة.

use crate::brave_ads_mojom_db::{
    DbActionInfo, DbBindColumnInfo, DbBindColumnType, DbColumnValueUnion, DbRowInfo, DbTime,
    DbTimeDelta,
};
use crate::database_transaction_util::replace_string_placeholders;

/// حد `sql::Statement` عند المضيف.
pub trait SqlStatementBoundary {
    fn bind_int(&mut self, index: i32, value: i32);
    fn bind_int64(&mut self, index: i32, value: i64);
    fn bind_double(&mut self, index: i32, value: f64);
    fn bind_bool(&mut self, index: i32, value: bool);
    fn bind_string(&mut self, index: i32, value: &str);
    fn bind_time(&mut self, index: i32, value: DbTime);
    fn bind_time_delta(&mut self, index: i32, value: DbTimeDelta);
    fn column_int(&self, column: i32) -> i32;
    fn column_int64(&self, column: i32) -> i64;
    fn column_double(&self, column: i32) -> f64;
    fn column_bool(&self, column: i32) -> bool;
    fn column_string(&self, column: i32) -> String;
    fn column_time(&self, column: i32) -> DbTime;
    fn column_time_delta(&self, column: i32) -> DbTimeDelta;
}

pub fn build_bind_column_placeholder(column_count: usize) -> String {
    assert_ne!(0, column_count, "CHECK_NE(0U, column_count)");

    let bind_column_placeholders = vec!["?".to_string(); column_count];

    replace_string_placeholders("($1)", &[bind_column_placeholders.join(", ")])
}

pub fn build_bind_column_placeholders(column_count: usize, row_count: usize) -> String {
    assert_ne!(0, column_count, "CHECK_NE(0U, column_count)");
    assert_ne!(0, row_count, "CHECK_NE(0U, row_count)");

    let bind_column_placeholder = build_bind_column_placeholder(column_count);
    if row_count == 1 {
        return bind_column_placeholder;
    }

    let bind_column_placeholders = vec![bind_column_placeholder; row_count];

    bind_column_placeholders.join(", ")
}

pub fn bind_column(statement: &mut dyn SqlStatementBoundary, bind_column: &DbBindColumnInfo) {
    match &bind_column.value_union {
        DbColumnValueUnion::IntValue(value) => {
            statement.bind_int(bind_column.index, *value);
        }
        DbColumnValueUnion::Int64Value(value) => {
            statement.bind_int64(bind_column.index, *value);
        }
        DbColumnValueUnion::DoubleValue(value) => {
            statement.bind_double(bind_column.index, *value);
        }
        DbColumnValueUnion::BoolValue(value) => {
            statement.bind_bool(bind_column.index, *value);
        }
        DbColumnValueUnion::StringValue(value) => {
            statement.bind_string(bind_column.index, value);
        }
        DbColumnValueUnion::TimeValue(value) => {
            statement.bind_time(bind_column.index, *value);
        }
        DbColumnValueUnion::TimeDeltaValue(value) => {
            statement.bind_time_delta(bind_column.index, *value);
        }
    }
}

fn column_value(row: &DbRowInfo, column: usize) -> &DbColumnValueUnion {
    assert!(
        column < row.column_values_union.len(),
        "CHECK_LT(column, mojom_db_row->column_values_union.size())"
    );
    &row.column_values_union[column]
}

pub fn bind_column_int(action: &mut DbActionInfo, index: i32, value: i32) {
    action.bind_columns.push(DbBindColumnInfo {
        index,
        value_union: DbColumnValueUnion::IntValue(value),
    });
}

pub fn column_int(row: &DbRowInfo, column: usize) -> i32 {
    match column_value(row, column) {
        DbColumnValueUnion::IntValue(value) => *value,
        _ => panic!("CHECK_EQ(mojom::DBColumnValueUnion::Tag::kIntValue, which())"),
    }
}

pub fn bind_column_int64(action: &mut DbActionInfo, index: i32, value: i64) {
    action.bind_columns.push(DbBindColumnInfo {
        index,
        value_union: DbColumnValueUnion::Int64Value(value),
    });
}

pub fn column_int64(row: &DbRowInfo, column: usize) -> i64 {
    match column_value(row, column) {
        DbColumnValueUnion::Int64Value(value) => *value,
        _ => panic!("CHECK_EQ(mojom::DBColumnValueUnion::Tag::kInt64Value, which())"),
    }
}

pub fn bind_column_double(action: &mut DbActionInfo, index: i32, value: f64) {
    action.bind_columns.push(DbBindColumnInfo {
        index,
        value_union: DbColumnValueUnion::DoubleValue(value),
    });
}

pub fn column_double(row: &DbRowInfo, column: usize) -> f64 {
    match column_value(row, column) {
        DbColumnValueUnion::DoubleValue(value) => *value,
        _ => panic!("CHECK_EQ(mojom::DBColumnValueUnion::Tag::kDoubleValue, which())"),
    }
}

pub fn bind_column_bool(action: &mut DbActionInfo, index: i32, value: bool) {
    action.bind_columns.push(DbBindColumnInfo {
        index,
        value_union: DbColumnValueUnion::BoolValue(value),
    });
}

pub fn column_bool(row: &DbRowInfo, column: usize) -> bool {
    match column_value(row, column) {
        DbColumnValueUnion::BoolValue(value) => *value,
        _ => panic!("CHECK_EQ(mojom::DBColumnValueUnion::Tag::kBoolValue, which())"),
    }
}

pub fn bind_column_string(action: &mut DbActionInfo, index: i32, value: &str) {
    action.bind_columns.push(DbBindColumnInfo {
        index,
        value_union: DbColumnValueUnion::StringValue(value.to_string()),
    });
}

pub fn column_string(row: &DbRowInfo, column: usize) -> String {
    match column_value(row, column) {
        DbColumnValueUnion::StringValue(value) => value.clone(),
        _ => panic!("CHECK_EQ(mojom::DBColumnValueUnion::Tag::kStringValue, which())"),
    }
}

pub fn bind_column_time(action: &mut DbActionInfo, index: i32, value: DbTime) {
    action.bind_columns.push(DbBindColumnInfo {
        index,
        value_union: DbColumnValueUnion::TimeValue(value),
    });
}

pub fn column_time(row: &DbRowInfo, column: usize) -> DbTime {
    match column_value(row, column) {
        DbColumnValueUnion::TimeValue(value) => *value,
        _ => panic!("CHECK_EQ(mojom::DBColumnValueUnion::Tag::kTimeValue, which())"),
    }
}

pub fn bind_column_time_delta(action: &mut DbActionInfo, index: i32, value: DbTimeDelta) {
    action.bind_columns.push(DbBindColumnInfo {
        index,
        value_union: DbColumnValueUnion::TimeDeltaValue(value),
    });
}

pub fn column_time_delta(row: &DbRowInfo, column: usize) -> DbTimeDelta {
    match column_value(row, column) {
        DbColumnValueUnion::TimeDeltaValue(value) => *value,
        _ => panic!("CHECK_EQ(mojom::DBColumnValueUnion::Tag::kTimeDeltaValue, which())"),
    }
}

/// يقابل `database::CreateRow` من `database_row_util.cc`.
pub fn create_row(
    statement: &dyn SqlStatementBoundary,
    bind_column_types: &[DbBindColumnType],
) -> DbRowInfo {
    let mut row = DbRowInfo::default();

    for (column, bind_column_type) in (0_i32..).zip(bind_column_types) {
        let value_union = match bind_column_type {
            DbBindColumnType::String => {
                DbColumnValueUnion::StringValue(statement.column_string(column))
            }
            DbBindColumnType::Int => DbColumnValueUnion::IntValue(statement.column_int(column)),
            DbBindColumnType::Int64 => {
                DbColumnValueUnion::Int64Value(statement.column_int64(column))
            }
            DbBindColumnType::Double => {
                DbColumnValueUnion::DoubleValue(statement.column_double(column))
            }
            DbBindColumnType::Bool => DbColumnValueUnion::BoolValue(statement.column_bool(column)),
            DbBindColumnType::Time => DbColumnValueUnion::TimeValue(statement.column_time(column)),
            DbBindColumnType::TimeDelta => {
                DbColumnValueUnion::TimeDeltaValue(statement.column_time_delta(column))
            }
        };

        row.column_values_union.push(value_union);
    }

    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingStatement {
        bound: Vec<String>,
    }

    impl SqlStatementBoundary for RecordingStatement {
        fn bind_int(&mut self, index: i32, value: i32) {
            self.bound.push(format!("int:{index}={value}"));
        }
        fn bind_int64(&mut self, index: i32, value: i64) {
            self.bound.push(format!("int64:{index}={value}"));
        }
        fn bind_double(&mut self, index: i32, value: f64) {
            self.bound.push(format!("double:{index}={value}"));
        }
        fn bind_bool(&mut self, index: i32, value: bool) {
            self.bound.push(format!("bool:{index}={value}"));
        }
        fn bind_string(&mut self, index: i32, value: &str) {
            self.bound.push(format!("string:{index}={value}"));
        }
        fn bind_time(&mut self, index: i32, value: DbTime) {
            self.bound
                .push(format!("time:{index}={}", value.internal_value));
        }
        fn bind_time_delta(&mut self, index: i32, value: DbTimeDelta) {
            self.bound
                .push(format!("timedelta:{index}={}", value.microseconds));
        }
        fn column_int(&self, column: i32) -> i32 {
            column * 10
        }
        fn column_int64(&self, column: i32) -> i64 {
            i64::from(column) * 100
        }
        fn column_double(&self, column: i32) -> f64 {
            f64::from(column) + 0.5
        }
        fn column_bool(&self, column: i32) -> bool {
            column % 2 == 0
        }
        fn column_string(&self, column: i32) -> String {
            format!("col{column}")
        }
        fn column_time(&self, column: i32) -> DbTime {
            DbTime {
                internal_value: i64::from(column),
            }
        }
        fn column_time_delta(&self, column: i32) -> DbTimeDelta {
            DbTimeDelta {
                microseconds: i64::from(column) * 2,
            }
        }
    }

    #[test]
    fn placeholders() {
        assert_eq!(build_bind_column_placeholder(1), "(?)");
        assert_eq!(build_bind_column_placeholder(3), "(?, ?, ?)");
        assert_eq!(build_bind_column_placeholders(2, 1), "(?, ?)");
        assert_eq!(
            build_bind_column_placeholders(2, 3),
            "(?, ?), (?, ?), (?, ?)"
        );
    }

    #[test]
    #[should_panic(expected = "CHECK_NE(0U, column_count)")]
    fn placeholder_zero_columns_checks() {
        build_bind_column_placeholder(0);
    }

    #[test]
    fn bind_and_read_all_types() {
        let mut action = DbActionInfo::default();
        bind_column_int(&mut action, 0, 7);
        bind_column_int64(&mut action, 1, 8);
        bind_column_double(&mut action, 2, 1.5);
        bind_column_bool(&mut action, 3, true);
        bind_column_string(&mut action, 4, "ad");
        bind_column_time(&mut action, 5, DbTime { internal_value: 42 });
        bind_column_time_delta(&mut action, 6, DbTimeDelta { microseconds: 43 });
        assert_eq!(action.bind_columns.len(), 7);

        let mut statement = RecordingStatement::default();
        for column in &action.bind_columns {
            bind_column(&mut statement, column);
        }
        assert_eq!(
            statement.bound,
            vec![
                "int:0=7",
                "int64:1=8",
                "double:2=1.5",
                "bool:3=true",
                "string:4=ad",
                "time:5=42",
                "timedelta:6=43",
            ]
        );

        let row = DbRowInfo {
            column_values_union: action
                .bind_columns
                .iter()
                .map(|c| c.value_union.clone())
                .collect(),
        };
        assert_eq!(column_int(&row, 0), 7);
        assert_eq!(column_int64(&row, 1), 8);
        assert_eq!(column_double(&row, 2), 1.5);
        assert!(column_bool(&row, 3));
        assert_eq!(column_string(&row, 4), "ad");
        assert_eq!(column_time(&row, 5).internal_value, 42);
        assert_eq!(column_time_delta(&row, 6).microseconds, 43);
    }

    #[test]
    #[should_panic(expected = "kIntValue")]
    fn column_type_mismatch_checks() {
        let row = DbRowInfo {
            column_values_union: vec![DbColumnValueUnion::StringValue("x".to_string())],
        };
        column_int(&row, 0);
    }

    #[test]
    fn create_row_reads_in_order() {
        let statement = RecordingStatement::default();
        let row = create_row(
            &statement,
            &[
                DbBindColumnType::String,
                DbBindColumnType::Int,
                DbBindColumnType::Bool,
                DbBindColumnType::TimeDelta,
            ],
        );
        assert_eq!(
            row.column_values_union,
            vec![
                DbColumnValueUnion::StringValue("col0".to_string()),
                DbColumnValueUnion::IntValue(10),
                DbColumnValueUnion::BoolValue(true),
                DbColumnValueUnion::TimeDeltaValue(DbTimeDelta { microseconds: 6 }),
            ]
        );
    }
}
