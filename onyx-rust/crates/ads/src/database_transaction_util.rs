// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات معاملة قاعدة بيانات Ads — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_ads/core/internal/common/database/database_transaction_util.h`
//! - `components/brave_ads/core/internal/common/database/database_transaction_util.cc`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛
//! اختبارات أسفل الملف من عندنا على منطق الأصل كما
//! هو. بناء معاملة محلي فقط: لا قاعدة تُفتح ولا SQL
//! يُنفَّذ هنا، ولا وجهة خادمية.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `RunTransaction` يسلّم المعاملة لمدير قاعدة
//!   البيانات عند المضيف (`GlobalState`/
//!   `DatabaseManager` غير مترجمين بعد)؛ هنا حدّ
//!   [`RunTransactionBoundary`] يستقبل المعاملة
//!   ويرجع النتيجة، وقرار النجاح/الفشل للرد الثاني
//!   كما الأصل. تتبع `TRACE_EVENT` حدّ مضيف لا
//!   يُدّعى هنا.
//! - `base::ReplaceStringPlaceholders` بمواضع
//!   `$1`..`$9` أحادية الرقم كما استعمالات الأصل
//!   هنا؛ موضع خارج عدد البدائل يبقى حرفيًا.

use crate::brave_ads_mojom_db::{
    DbActionInfo, DbActionType, DbTransactionInfo, DbTransactionResultInfo, DbTransactionStatusCode,
};

/// حد تنفيذ المعاملة عند المضيف.
pub trait RunTransactionBoundary {
    /// `DatabaseManager::RunTransaction` عند المضيف؛
    /// `None` يقابل نتيجة `nullptr` في الأصل.
    fn run_transaction(
        &mut self,
        transaction: DbTransactionInfo,
    ) -> Option<DbTransactionResultInfo>;
}

/// يقابل `base::ReplaceStringPlaceholders(sql, subst,
/// nullptr)` بمواضع أحادية الرقم.
pub(crate) fn replace_string_placeholders(template: &str, subst: &[String]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut chars = template.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '$' {
            if let Some(&(_, next)) = chars.peek() {
                if let Some(digit) = next.to_digit(10) {
                    let index = digit as usize;
                    if (1..=subst.len()).contains(&index) {
                        chars.next();
                        out.push_str(&subst[index - 1]);
                        continue;
                    }
                }
            }
        }
        out.push_str(&template[i..i + c.len_utf8()]);
    }
    out
}

/// Returns true if the transaction result is a success.
pub fn is_transaction_successful(result: Option<&DbTransactionResultInfo>) -> bool {
    matches!(
        result,
        Some(result)
            if result.status_code == DbTransactionStatusCode::Success
    )
}

/// Run a database transaction. The callback takes one
/// argument containing the info of the transaction.
/// هنا ترجع النتيجة نفسها لمن يستدعي حد المضيف.
pub fn run_transaction(
    boundary: &mut dyn RunTransactionBoundary,
    transaction: DbTransactionInfo,
) -> Option<DbTransactionResultInfo> {
    boundary.run_transaction(transaction)
}

/// Run a database transaction (صيغة `ResultCallback`
/// في الأصل): نجاح/فشل فقط.
pub fn run_transaction_for_success_or_failure(
    boundary: &mut dyn RunTransactionBoundary,
    transaction: DbTransactionInfo,
) -> bool {
    let result = boundary.run_transaction(transaction);
    is_transaction_successful(result.as_ref())
}

/// Raze the database. This must be done before any
/// other actions are run. All tables must be recreated
/// after the raze operation is completed.
pub fn raze(transaction: &mut DbTransactionInfo) {
    transaction.should_raze = true;
}

/// Execute a SQL statement.
pub fn execute(transaction: &mut DbTransactionInfo, sql: &str) {
    transaction.actions.push(DbActionInfo {
        action_type: DbActionType::Execute,
        sql: Some(sql.to_string()),
        ..Default::default()
    });
}

/// Execute a SQL statement with placeholders.
pub fn execute_with_subst(transaction: &mut DbTransactionInfo, sql: &str, subst: &[String]) {
    transaction.actions.push(DbActionInfo {
        action_type: DbActionType::Execute,
        sql: Some(replace_string_placeholders(sql, subst)),
        ..Default::default()
    });
}

/// Vacuum the database. This must be done after any
/// other actions are run.
pub fn vacuum(transaction: &mut DbTransactionInfo) {
    transaction.should_vacuum = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeBoundary(Option<DbTransactionResultInfo>);

    impl RunTransactionBoundary for FakeBoundary {
        fn run_transaction(
            &mut self,
            _transaction: DbTransactionInfo,
        ) -> Option<DbTransactionResultInfo> {
            self.0.take()
        }
    }

    #[test]
    fn build_transaction_actions() {
        let mut transaction = DbTransactionInfo::default();
        raze(&mut transaction);
        execute(&mut transaction, "CREATE TABLE t (id INTEGER)");
        execute_with_subst(
            &mut transaction,
            "DROP TABLE IF EXISTS $1",
            &["old_table".to_string()],
        );
        vacuum(&mut transaction);

        assert!(transaction.should_raze);
        assert!(transaction.should_vacuum);
        assert_eq!(transaction.actions.len(), 2);
        assert_eq!(transaction.actions[0].action_type, DbActionType::Execute);
        assert_eq!(
            transaction.actions[0].sql.as_deref(),
            Some("CREATE TABLE t (id INTEGER)")
        );
        assert_eq!(
            transaction.actions[1].sql.as_deref(),
            Some("DROP TABLE IF EXISTS old_table")
        );
    }

    #[test]
    fn transaction_success_decision() {
        assert!(!is_transaction_successful(None));
        let success = DbTransactionResultInfo {
            status_code: DbTransactionStatusCode::Success,
            ..Default::default()
        };
        assert!(is_transaction_successful(Some(&success)));
        let failure = DbTransactionResultInfo {
            status_code: DbTransactionStatusCode::TransactionError,
            ..Default::default()
        };
        assert!(!is_transaction_successful(Some(&failure)));

        let mut boundary = FakeBoundary(Some(success));
        assert!(run_transaction_for_success_or_failure(
            &mut boundary,
            DbTransactionInfo::default()
        ));
        let mut boundary = FakeBoundary(None);
        assert!(!run_transaction_for_success_or_failure(
            &mut boundary,
            DbTransactionInfo::default()
        ));
    }

    #[test]
    fn placeholders_out_of_range_stay_literal() {
        assert_eq!(
            replace_string_placeholders("a $1 b $2 c $9", &["x".to_string()]),
            "a x b $2 c $9"
        );
    }
}
