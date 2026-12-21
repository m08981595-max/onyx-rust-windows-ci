// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات جداول قاعدة بيانات Ads — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_ads/core/internal/common/database/database_table_util.h`
//! - `components/brave_ads/core/internal/common/database/database_table_util.cc`
//!
//! نصوص SQL ومسافاتها كما الأصل حرفيًا (بما فيها
//! الأسطر الجديدة والمسافات البادئة في القوالب
//! الخام). لا اختبار أصلي مباشر لهذه الوحدة في
//! اللقطة؛ اختبارات أسفل الملف من عندنا على منطق
//! الأصل كما هو. بناء أفعال معاملة محلي فقط.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `CHECK` على أسماء فارغة/أعمدة فارغة/تساوي
//!   مصدر وهدف واختلاف عددي الأعمدة إيقاف فوري كما
//!   الأصل (بند 19).

use crate::brave_ads_mojom_db::DbTransactionInfo;
use crate::database_transaction_util::execute_with_subst;

pub fn create_table_index(
    transaction: &mut DbTransactionInfo,
    table_name: &str,
    columns: &[String],
) {
    assert!(!table_name.is_empty(), "CHECK(!table_name.empty())");
    assert!(!columns.is_empty(), "CHECK(!columns.empty())");

    execute_with_subst(
        transaction,
        "\n            CREATE INDEX IF NOT EXISTS\n              $1_$2_index ON $3 ($4)",
        &[
            table_name.to_string(),
            columns.join("_"),
            table_name.to_string(),
            columns.join(", "),
        ],
    );
}

pub fn drop_table_index(transaction: &mut DbTransactionInfo, index_name: &str) {
    assert!(!index_name.is_empty(), "CHECK(!index_name.empty())");

    execute_with_subst(
        transaction,
        "DROP INDEX IF EXISTS $1",
        &[index_name.to_string()],
    );
}

pub fn drop_table(transaction: &mut DbTransactionInfo, table_name: &str) {
    assert!(!table_name.is_empty(), "CHECK(!table_name.empty())");

    execute_with_subst(
        transaction,
        "\n            DROP TABLE IF EXISTS\n              $1",
        &[table_name.to_string()],
    );
}

pub fn delete_table(transaction: &mut DbTransactionInfo, table_name: &str) {
    assert!(!table_name.is_empty(), "CHECK(!table_name.empty())");

    execute_with_subst(
        transaction,
        "\n            DELETE FROM\n              $1",
        &[table_name.to_string()],
    );
}

pub fn copy_table_columns(
    transaction: &mut DbTransactionInfo,
    from: &str,
    to: &str,
    from_columns: &[String],
    to_columns: &[String],
    should_drop: bool,
) {
    assert!(!from.is_empty(), "CHECK(!from.empty())");
    assert!(!to.is_empty(), "CHECK(!to.empty())");
    assert_ne!(from, to, "CHECK_NE(from, to)");
    assert!(!from_columns.is_empty(), "CHECK(!from_columns.empty())");
    assert!(!to_columns.is_empty(), "CHECK(!to_columns.empty())");
    assert_eq!(
        from_columns.len(),
        to_columns.len(),
        "CHECK_EQ(from_columns.size(), to_columns.size())"
    );

    execute_with_subst(
        transaction,
        "\n            INSERT INTO $1 (\n              $2\n            )\n            SELECT\n              $3\n            FROM\n              $4",
        &[
            to.to_string(),
            to_columns.join(", "),
            from_columns.join(", "),
            from.to_string(),
        ],
    );

    if should_drop {
        drop_table(transaction, from);
    }
}

/// صيغة الأعمدة الواحدة في الأصل (overload).
pub fn copy_table_columns_same(
    transaction: &mut DbTransactionInfo,
    from: &str,
    to: &str,
    columns: &[String],
    should_drop: bool,
) {
    copy_table_columns(transaction, from, to, columns, columns, should_drop)
}

pub fn rename_table(transaction: &mut DbTransactionInfo, from: &str, to: &str) {
    assert!(!from.is_empty(), "CHECK(!from.empty())");
    assert!(!to.is_empty(), "CHECK(!to.empty())");
    assert_ne!(from, to, "CHECK_NE(from, to)");

    execute_with_subst(
        transaction,
        "\n            ALTER TABLE\n              $1 RENAME TO $2",
        &[from.to_string(), to.to_string()],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sqls(transaction: &DbTransactionInfo) -> Vec<&str> {
        transaction
            .actions
            .iter()
            .map(|action| action.sql.as_deref().expect("sql"))
            .collect()
    }

    #[test]
    fn table_actions_sql_matches_upstream_templates() {
        let mut transaction = DbTransactionInfo::default();
        create_table_index(
            &mut transaction,
            "ads",
            &["uuid".to_string(), "type".to_string()],
        );
        drop_table_index(&mut transaction, "ads_uuid_index");
        delete_table(&mut transaction, "ads");
        rename_table(&mut transaction, "ads", "ads_v2");
        drop_table(&mut transaction, "ads_v2");

        assert_eq!(
            sqls(&transaction),
            vec![
                "\n            CREATE INDEX IF NOT EXISTS\n              ads_uuid_type_index ON ads (uuid, type)",
                "DROP INDEX IF EXISTS ads_uuid_index",
                "\n            DELETE FROM\n              ads",
                "\n            ALTER TABLE\n              ads RENAME TO ads_v2",
                "\n            DROP TABLE IF EXISTS\n              ads_v2",
            ]
        );
    }

    #[test]
    fn copy_table_columns_with_and_without_drop() {
        let mut transaction = DbTransactionInfo::default();
        copy_table_columns(
            &mut transaction,
            "old_ads",
            "new_ads",
            &["uuid".to_string()],
            &["id".to_string()],
            true,
        );
        assert_eq!(
            sqls(&transaction),
            vec![
                "\n            INSERT INTO new_ads (\n              id\n            )\n            SELECT\n              uuid\n            FROM\n              old_ads",
                "\n            DROP TABLE IF EXISTS\n              old_ads",
            ]
        );

        let mut transaction = DbTransactionInfo::default();
        copy_table_columns_same(
            &mut transaction,
            "old_ads",
            "new_ads",
            &["uuid".to_string(), "type".to_string()],
            false,
        );
        assert_eq!(transaction.actions.len(), 1);
    }

    #[test]
    #[should_panic(expected = "CHECK_NE(from, to)")]
    fn rename_same_table_checks() {
        let mut transaction = DbTransactionInfo::default();
        rename_table(&mut transaction, "ads", "ads");
    }
}
