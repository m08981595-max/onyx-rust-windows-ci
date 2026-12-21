// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! إسقاط أنواع قاعدة بيانات `brave_ads.mojom` — ترجمة
//! حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف `components/brave_ads/core/mojom/brave_ads.mojom`
//! (أنواع `DB*` فقط، بترتيب الحقول وقيم التعداد كما هي).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - ربط Mojo نفسه (تسلسل/نقل عبر عملية) حدّ مضيف؛
//!   هنا الأنواع وقيمها الافتراضية كما الـmojom.
//! - `mojo_base.mojom.Time`/`TimeDelta` إسقاطهما
//!   ميكروثواني `i64` كما تعريفهما في Mojo
//!   (`internal_value` ميكروثواني منذ epoch للوقت
//!   ومدة للفارق)؛ تحويل `base::Time` عند المضيف.

/// إسقاط `mojo_base.mojom.Time` بميكروثوانيه.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DbTime {
    pub internal_value: i64,
}

/// إسقاط `mojo_base.mojom.TimeDelta` بميكروثوانيه.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DbTimeDelta {
    pub microseconds: i64,
}

/// يقابل `DBTransactionInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DbTransactionInfo {
    // Raze the database. This must be done before any
    // other actions are run. All tables must be recreated
    // after the raze action has completed.
    pub should_raze: bool,
    // The list of actions to run within the transaction
    // such as creating or opening the database, executing
    // a statement, or migrating the database.
    pub actions: Vec<DbActionInfo>,
    // Vacuum the database. This must be done after any
    // other actions are run. The database is configured
    // to auto-vacuum with some limitations, but it is
    // good practice to run this action manually.
    pub should_vacuum: bool,
}

/// يقابل `DBSqliteResultInfo`: يعكس
/// `sql::Database::GetErrorCode/GetDiagnosticInfo`،
/// ولا يحمل بيانات صفوف ولا قيم ربط أبدًا.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DbSqliteResultInfo {
    pub code: i32,
    pub diagnostic_info: String,
}

/// يقابل `DBTransactionResultInfo::StatusCode` بقيمه
/// الضمنية كما هي.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum DbTransactionStatusCode {
    #[default]
    Success = 0, // No error.
    DatabaseNotInitialized = 1,
    FailedToRazeDatabase = 2,
    FailedToInitializeMetaTable = 3,
    FailedToOpenDatabase = 4,
    MigrationError = 5,
    TransactionError = 6,
    StatementError = 7,
}

/// يقابل `DBTransactionResultInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DbTransactionResultInfo {
    pub status_code: DbTransactionStatusCode,
    pub rows_union: Option<DbRowsUnion>,
    // Set whenever `status_code` is not `kSuccess`,
    // reflecting the last SQLite result at the point of
    // failure.
    pub sqlite_result: Option<DbSqliteResultInfo>,
}

/// يقابل `DBBindColumnType` بقيمه الضمنية كما هي.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum DbBindColumnType {
    Int = 0,
    Int64 = 1,
    Double = 2,
    Bool = 3,
    String = 4,
    Time = 5,
    TimeDelta = 6,
}

/// يقابل `DBColumnValueUnion`.
#[derive(Debug, Clone, PartialEq)]
pub enum DbColumnValueUnion {
    IntValue(i32),
    Int64Value(i64),
    DoubleValue(f64),
    BoolValue(bool),
    StringValue(String),
    TimeValue(DbTime),
    TimeDeltaValue(DbTimeDelta),
}

/// يقابل `DBBindColumnInfo`.
#[derive(Debug, Clone, PartialEq)]
pub struct DbBindColumnInfo {
    pub index: i32,
    pub value_union: DbColumnValueUnion,
}

/// يقابل `DBRowInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DbRowInfo {
    pub column_values_union: Vec<DbColumnValueUnion>,
}

/// يقابل `DBRowsUnion`.
#[derive(Debug, Clone, PartialEq)]
pub enum DbRowsUnion {
    Rows(Vec<DbRowInfo>),
    ColumnValueUnion(DbColumnValueUnion),
}

/// يقابل `DBActionInfo::Type` بقيمه الضمنية كما هي.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum DbActionType {
    // Initialize the database table.
    #[default]
    Initialize = 0,
    // Execute a SQL statement without any parameter
    // bindings that does not return any records.
    Execute = 1,
    // Execute a SQL statement with parameter bindings
    // that does not return any records.
    ExecuteWithBindings = 2,
    // Execute a SQL statement with parameter bindings
    // that returns records.
    ExecuteQueryWithBindings = 3,
    // Migrate the database.
    Migrate = 4,
}

/// يقابل `DBActionInfo`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DbActionInfo {
    // The action type.
    pub action_type: DbActionType,
    // The SQL statement to execute.
    pub sql: Option<String>,
    // The SQL statement's bound column types. This is
    // only used for `kExecuteQueryWithBindings`.
    pub bind_column_types: Vec<DbBindColumnType>,
    // The SQL statement's bound columns. This is only
    // used for `kExecuteWithBindings` and
    // `kExecuteQueryWithBindings`.
    pub bind_columns: Vec<DbBindColumnInfo>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// قيم التعدادات الضمنية وافتراضيات الحقول كما
    /// الـmojom حرفيًا.
    #[test]
    fn mojom_values_and_defaults() {
        assert_eq!(DbTransactionStatusCode::Success as i32, 0);
        assert_eq!(DbTransactionStatusCode::StatementError as i32, 7);
        assert_eq!(DbBindColumnType::Int as i32, 0);
        assert_eq!(DbBindColumnType::TimeDelta as i32, 6);
        assert_eq!(DbActionType::Initialize as i32, 0);
        assert_eq!(DbActionType::Migrate as i32, 4);

        let transaction = DbTransactionInfo::default();
        assert!(!transaction.should_raze);
        assert!(!transaction.should_vacuum);
        assert!(transaction.actions.is_empty());

        let action = DbActionInfo::default();
        assert_eq!(action.action_type, DbActionType::Initialize);
        assert_eq!(action.sql, None);
    }
}
