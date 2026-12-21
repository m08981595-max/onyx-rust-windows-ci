// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات قاعدة بيانات Rewards المحلية — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_rewards/core/engine/database/database_util.{h,cc}`
//! - تعداداتها من `core/mojom/rewards.mojom` و
//!   `core/mojom/rewards_engine_internal.mojom` و
//!   `DBValue`/`DBCommand`/`DBRecord`/`DBCommandResponse`
//!   من `core/mojom/rewards_database.mojom` بقيمها كما هي
//! - اختباره `database_util_unittest.cc` (حالة
//!   `GenerateStringInCase` منعكسة أسفل الملف ببياناتها).
//!
//! منطق محلي خالص: روابط أوامر، قراءة أعمدة، تحويل أعداد
//! محفوظة إلى تعدادات بافتراضي آمن لكل منها. لا قاعدة
//! بيانات تُفتح ولا خادم هنا؛ تنفيذ SQL حدّ مضيف لاحق.
//!
//! ## حدود الربط وأمانة سلوكية
//! - `DBCommand` يُسقَط إلى `bindings` وحدها (الحقل
//!   الوحيد الذي تلمسه دوال الربط)؛ `command: Option<&mut
//!   _>` مقابل مؤشر الأصل القابل للفراغ، والفارغ لا يفعل
//!   شيئًا كما الأصل.
//! - حرّاس الأعمدة في الأصل `size < index` لا `<=`: فهرس
//!   يساوي الحجم أو سالب يبلغ `fields.at(index)` ويرمي —
//!   محفوظ هنا إيقافًا فوريًا بنفس المواضع، لا «إصلاحًا»
//!   صامتًا يغيّر العقد. النوع المخالف والفهرس الأكبر من
//!   الحجم يعيدان صفر النوع كما الأصل.
//! - `GenerateStringInCase` يلصق العناصر بين علامتي
//!   اقتباس بلا أي هروب كما الأصل حرفيًا؛ لا يُمرَّر له
//!   مدخل غير موثوق عند المضيف (قائمة معرّفات محلية).
//! - تحويلات `*FromInt`: القيم المعدودة في كل دالة وحدها
//!   مقبولة، وما عداها افتراضي الدالة — ومنه قيم مهجورة
//!   في الـmojom (`GEMINI_*`) تسقط للافتراضي كما الأصل.
//! - `OnResultCallback`: غياب الرد أو حالة غير
//!   `RESPONSE_OK` يعني `FAILED`، وغيره `OK`.

use crate::contribution_util::{ContributionProcessor, RewardsType};

/// `kBatchLimit` في رأس الأصل.
pub const BATCH_LIMIT: usize = 999;
const CURRENT_VERSION_NUMBER: i32 = 42;
const COMPATIBLE_VERSION_NUMBER: i32 = 1;

/// مقابل اتحاد `mojom::DBValue` بترتيب الـmojom.
#[derive(Clone, Debug, PartialEq)]
pub enum DbValue {
    IntValue(i32),
    Int64Value(i64),
    DoubleValue(f64),
    BoolValue(bool),
    StringValue(String),
    NullValue(i8),
}

/// مقابل `mojom::DBCommandBinding`.
#[derive(Clone, Debug, PartialEq)]
pub struct DbCommandBinding {
    pub index: i32,
    pub value: DbValue,
}

/// إسقاط `mojom::DBCommand` إلى روابطه (انظر رأس الوحدة).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DbCommand {
    pub bindings: Vec<DbCommandBinding>,
}

/// مقابل `mojom::DBRecord`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DbRecord {
    pub fields: Vec<DbValue>,
}

/// مقابل `mojom::DBCommandResponse::Status` بقيم الـmojom
/// الضمنية وترتيبها.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum DbCommandResponseStatus {
    #[default]
    ResponseOk = 0,
    InitializationError = 1,
    TransactionError = 2,
    CommandError = 3,
    ResponseError = 4,
}

/// إسقاط `mojom::DBCommandResponse` إلى حالته (الحقل
/// الوحيد الذي يقرأه `OnResultCallback`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DbCommandResponse {
    pub status: DbCommandResponseStatus,
}

/// مقابل `mojom::Result` بقيم الـmojom وفجواتها.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum RewardsResult {
    Ok = 0,
    Failed = 1,
    NoPublisherState = 2,
    NoLegacyState = 3,
    InvalidPublisherState = 4,
    CaptchaFailed = 6,
    NoPublisherList = 7,
    TooManyResults = 8,
    NotFound = 9,
}

fn bind(command: Option<&mut DbCommand>, index: i32, value: DbValue) {
    let Some(command) = command else {
        return;
    };
    command.bindings.push(DbCommandBinding { index, value });
}

/// مقابل `BindNull`: قيمة فراغها `0` كما الأصل.
pub fn bind_null(command: Option<&mut DbCommand>, index: i32) {
    bind(command, index, DbValue::NullValue(0));
}

/// مقابل `BindInt`.
pub fn bind_int(command: Option<&mut DbCommand>, index: i32, value: i32) {
    bind(command, index, DbValue::IntValue(value));
}

/// مقابل `BindInt64`.
pub fn bind_int64(command: Option<&mut DbCommand>, index: i32, value: i64) {
    bind(command, index, DbValue::Int64Value(value));
}

/// مقابل `BindDouble`.
pub fn bind_double(command: Option<&mut DbCommand>, index: i32, value: f64) {
    bind(command, index, DbValue::DoubleValue(value));
}

/// مقابل `BindBool`.
pub fn bind_bool(command: Option<&mut DbCommand>, index: i32, value: bool) {
    bind(command, index, DbValue::BoolValue(value));
}

/// مقابل `BindString`.
pub fn bind_string(command: Option<&mut DbCommand>, index: i32, value: &str) {
    bind(command, index, DbValue::StringValue(value.to_string()));
}

/// مقابل `GetCurrentVersion`.
pub fn get_current_version() -> i32 {
    CURRENT_VERSION_NUMBER
}

/// مقابل `GetCompatibleVersion`.
pub fn get_compatible_version() -> i32 {
    COMPATIBLE_VERSION_NUMBER
}

/// مقابل `OnResultCallback`: يمرر النتيجة إلى رد النداء.
pub fn on_result_callback(
    callback: impl FnOnce(RewardsResult),
    response: Option<&DbCommandResponse>,
) {
    match response {
        None => callback(RewardsResult::Failed),
        Some(response) if response.status != DbCommandResponseStatus::ResponseOk => {
            callback(RewardsResult::Failed)
        }
        Some(_) => callback(RewardsResult::Ok),
    }
}

/// حارس الأصل الحرفي `size < index` ثم `at(index)` (انظر
/// رأس الوحدة): `None` للسجل الغائب أو الفهرس الأكبر من
/// الحجم، وإيقاف فوري عند الفهرس المساوي/السالب.
fn field_at(record: Option<&DbRecord>, index: i32) -> Option<&DbValue> {
    let record = record?;
    if (record.fields.len() as i32) < index {
        return None;
    }
    Some(
        record
            .fields
            .get(index as usize)
            .expect("fields.at(index) في الأصل يرمي عند index == size أو سالب"),
    )
}

/// مقابل `GetIntColumn`.
pub fn get_int_column(record: Option<&DbRecord>, index: i32) -> i32 {
    match field_at(record, index) {
        Some(DbValue::IntValue(value)) => *value,
        _ => 0,
    }
}

/// مقابل `GetInt64Column`.
pub fn get_int64_column(record: Option<&DbRecord>, index: i32) -> i64 {
    match field_at(record, index) {
        Some(DbValue::Int64Value(value)) => *value,
        _ => 0,
    }
}

/// مقابل `GetDoubleColumn`.
pub fn get_double_column(record: Option<&DbRecord>, index: i32) -> f64 {
    match field_at(record, index) {
        Some(DbValue::DoubleValue(value)) => *value,
        _ => 0.0,
    }
}

/// مقابل `GetBoolColumn`.
pub fn get_bool_column(record: Option<&DbRecord>, index: i32) -> bool {
    match field_at(record, index) {
        Some(DbValue::BoolValue(value)) => *value,
        _ => false,
    }
}

/// مقابل `GetStringColumn`.
pub fn get_string_column(record: Option<&DbRecord>, index: i32) -> String {
    match field_at(record, index) {
        Some(DbValue::StringValue(value)) => value.clone(),
        _ => String::new(),
    }
}

/// مقابل `GenerateStringInCase`: `'a', 'b'` بلا هروب كما
/// الأصل (انظر رأس الوحدة).
pub fn generate_string_in_case(items: &[String]) -> String {
    if items.is_empty() {
        return String::new();
    }
    format!("'{}'", items.join("', '"))
}

/// مقابل `mojom::PublisherStatus` بقيم الـmojom، ومنها
/// المهجورة.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum PublisherStatus {
    #[default]
    NotVerified = 0,
    UpholdVerified = 2,
    BitflyerVerified = 3,
    GeminiVerifiedDeprecated = 4,
    Web3Enabled = 5,
}

/// مقابل `PublisherStatusFromInt`.
pub fn publisher_status_from_int(value: i32) -> PublisherStatus {
    match value {
        0 => PublisherStatus::NotVerified,
        2 => PublisherStatus::UpholdVerified,
        3 => PublisherStatus::BitflyerVerified,
        5 => PublisherStatus::Web3Enabled,
        _ => PublisherStatus::NotVerified,
    }
}

/// مقابل `mojom::PublisherExclude` بقيم الـmojom وتعليقاتها.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum PublisherExclude {
    All = -1,
    // user did not manually changed exclude state (تعليق الأصل)
    #[default]
    Default = 0,
    // user manually changed it to exclude (تعليق الأصل)
    Excluded = 1,
    // user manually changed it to include and is overriding
    // server (تعليق الأصل)
    Included = 2,
}

/// مقابل `PublisherExcludeFromInt`: الافتراضي `INCLUDED`.
pub fn publisher_exclude_from_int(value: i32) -> PublisherExclude {
    match value {
        -1 => PublisherExclude::All,
        0 => PublisherExclude::Default,
        1 => PublisherExclude::Excluded,
        2 => PublisherExclude::Included,
        _ => PublisherExclude::Included,
    }
}

/// مقابل `RewardsTypeFromInt`: الافتراضي `ONE_TIME_TIP`.
pub fn rewards_type_from_int(value: i32) -> RewardsType {
    match value {
        2 => RewardsType::AutoContribute,
        8 => RewardsType::OneTimeTip,
        16 => RewardsType::RecurringTip,
        17 => RewardsType::Transfer,
        18 => RewardsType::Payment,
        _ => RewardsType::OneTimeTip,
    }
}

/// مقابل `mojom::ContributionStep` بقيم الـmojom السالبة
/// والموجبة.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ContributionStep {
    StepRetryCount = -7,
    StepAcOff = -6,
    StepRewardsOff = -5,
    StepAcTableEmpty = -4,
    StepNotEnoughFunds = -3,
    StepFailed = -2,
    StepCompleted = -1,
    StepNo = 0,
    StepStart = 1,
    StepPrepare = 2,
    StepReserve = 3,
    StepExternalTransaction = 4,
    StepCreds = 5,
}

/// مقابل `ContributionStepFromInt`: الافتراضي `STEP_FAILED`.
pub fn contribution_step_from_int(value: i32) -> ContributionStep {
    match value {
        -7 => ContributionStep::StepRetryCount,
        -6 => ContributionStep::StepAcOff,
        -5 => ContributionStep::StepRewardsOff,
        -4 => ContributionStep::StepAcTableEmpty,
        -3 => ContributionStep::StepNotEnoughFunds,
        -2 => ContributionStep::StepFailed,
        -1 => ContributionStep::StepCompleted,
        0 => ContributionStep::StepNo,
        1 => ContributionStep::StepStart,
        2 => ContributionStep::StepPrepare,
        3 => ContributionStep::StepReserve,
        4 => ContributionStep::StepExternalTransaction,
        5 => ContributionStep::StepCreds,
        _ => ContributionStep::StepFailed,
    }
}

/// مقابل `ContributionProcessorFromInt`: المهجورة 5 تسقط
/// إلى `NONE` كما الأصل.
pub fn contribution_processor_from_int(value: i32) -> ContributionProcessor {
    match value {
        0 => ContributionProcessor::None,
        1 => ContributionProcessor::BraveTokens,
        2 => ContributionProcessor::Uphold,
        4 => ContributionProcessor::Bitflyer,
        _ => ContributionProcessor::None,
    }
}

/// مقابل `mojom::CredsBatchType` بقيم الـmojom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum CredsBatchType {
    #[default]
    None = 0,
    Sku = 2,
}

/// مقابل `CredsBatchTypeFromInt`.
pub fn creds_batch_type_from_int(value: i32) -> CredsBatchType {
    match value {
        0 => CredsBatchType::None,
        2 => CredsBatchType::Sku,
        _ => CredsBatchType::None,
    }
}

/// مقابل `mojom::CredsBatchStatus` بقيم الـmojom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum CredsBatchStatus {
    #[default]
    None = 0,
    Blinded = 1,
    Claimed = 2,
    Signed = 3,
    Finished = 4,
    Corrupted = 5,
}

/// مقابل `CredsBatchStatusFromInt`.
pub fn creds_batch_status_from_int(value: i32) -> CredsBatchStatus {
    match value {
        0 => CredsBatchStatus::None,
        1 => CredsBatchStatus::Blinded,
        2 => CredsBatchStatus::Claimed,
        3 => CredsBatchStatus::Signed,
        4 => CredsBatchStatus::Finished,
        5 => CredsBatchStatus::Corrupted,
        _ => CredsBatchStatus::None,
    }
}

/// مقابل `mojom::SKUOrderStatus` بقيم الـmojom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum SkuOrderStatus {
    #[default]
    None = 0,
    Pending = 1,
    Paid = 2,
    Fulfilled = 3,
    Canceled = 4,
}

/// مقابل `SKUOrderStatusFromInt`.
pub fn sku_order_status_from_int(value: i32) -> SkuOrderStatus {
    match value {
        0 => SkuOrderStatus::None,
        1 => SkuOrderStatus::Pending,
        2 => SkuOrderStatus::Paid,
        3 => SkuOrderStatus::Fulfilled,
        4 => SkuOrderStatus::Canceled,
        _ => SkuOrderStatus::None,
    }
}

/// مقابل `mojom::SKUOrderItemType` بقيم الـmojom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum SkuOrderItemType {
    #[default]
    None = 0,
    SingleUse = 1,
}

/// مقابل `SKUOrderItemTypeFromInt`.
pub fn sku_order_item_type_from_int(value: i32) -> SkuOrderItemType {
    match value {
        0 => SkuOrderItemType::None,
        1 => SkuOrderItemType::SingleUse,
        _ => SkuOrderItemType::None,
    }
}

/// مقابل `mojom::SKUTransactionStatus` بقيم الـmojom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum SkuTransactionStatus {
    #[default]
    None = 0,
    Created = 1,
    Completed = 2,
}

/// مقابل `SKUTransactionStatusFromInt`.
pub fn sku_transaction_status_from_int(value: i32) -> SkuTransactionStatus {
    match value {
        0 => SkuTransactionStatus::None,
        1 => SkuTransactionStatus::Created,
        2 => SkuTransactionStatus::Completed,
        _ => SkuTransactionStatus::None,
    }
}

/// مقابل `mojom::SKUTransactionType` بقيم الـmojom، ومنها
/// المهجورة.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum SkuTransactionType {
    #[default]
    None = 0,
    Uphold = 1,
    Tokens = 3,
    GeminiDeprecated = 4,
}

/// مقابل `SKUTransactionTypeFromInt`: المهجورة 4 تسقط إلى
/// `NONE` كما الأصل.
pub fn sku_transaction_type_from_int(value: i32) -> SkuTransactionType {
    match value {
        0 => SkuTransactionType::None,
        1 => SkuTransactionType::Uphold,
        3 => SkuTransactionType::Tokens,
        _ => SkuTransactionType::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    // مرآة database_util_unittest.cc ببياناته.
    #[test]
    fn generate_string_in_case_matches_original() {
        assert_eq!(generate_string_in_case(&[]), "");
        assert_eq!(generate_string_in_case(&["id_1".to_string()]), "'id_1'");
        assert_eq!(
            generate_string_in_case(&["id_1".to_string(), "id_2".to_string(), "id_3".to_string()]),
            "'id_1', 'id_2', 'id_3'"
        );
    }

    #[test]
    fn bindings_versions_and_result_callback() {
        assert_eq!(BATCH_LIMIT, 999);
        assert_eq!(get_current_version(), 42);
        assert_eq!(get_compatible_version(), 1);

        let mut command = DbCommand::default();
        bind_null(Some(&mut command), 0);
        bind_int(Some(&mut command), 1, -3);
        bind_int64(Some(&mut command), 2, 9_000_000_000);
        bind_double(Some(&mut command), 3, 1.5);
        bind_bool(Some(&mut command), 4, true);
        bind_string(Some(&mut command), 5, "publisher");
        assert_eq!(
            command.bindings,
            vec![
                DbCommandBinding {
                    index: 0,
                    value: DbValue::NullValue(0)
                },
                DbCommandBinding {
                    index: 1,
                    value: DbValue::IntValue(-3)
                },
                DbCommandBinding {
                    index: 2,
                    value: DbValue::Int64Value(9_000_000_000)
                },
                DbCommandBinding {
                    index: 3,
                    value: DbValue::DoubleValue(1.5)
                },
                DbCommandBinding {
                    index: 4,
                    value: DbValue::BoolValue(true)
                },
                DbCommandBinding {
                    index: 5,
                    value: DbValue::StringValue("publisher".to_string())
                },
            ]
        );
        // أمر فارغ لا يفعل شيئًا ولا يوقف.
        bind_int(None, 0, 1);

        let seen = Cell::new(RewardsResult::NotFound);
        on_result_callback(|r| seen.set(r), None);
        assert_eq!(seen.get(), RewardsResult::Failed);
        on_result_callback(
            |r| seen.set(r),
            Some(&DbCommandResponse {
                status: DbCommandResponseStatus::TransactionError,
            }),
        );
        assert_eq!(seen.get(), RewardsResult::Failed);
        on_result_callback(|r| seen.set(r), Some(&DbCommandResponse::default()));
        assert_eq!(seen.get(), RewardsResult::Ok);
    }

    #[test]
    fn column_readers_default_on_absent_or_wrong_type() {
        let record = DbRecord {
            fields: vec![
                DbValue::IntValue(7),
                DbValue::Int64Value(8),
                DbValue::DoubleValue(2.5),
                DbValue::BoolValue(true),
                DbValue::StringValue("x".to_string()),
            ],
        };
        assert_eq!(get_int_column(Some(&record), 0), 7);
        assert_eq!(get_int64_column(Some(&record), 1), 8);
        assert_eq!(get_double_column(Some(&record), 2), 2.5);
        assert!(get_bool_column(Some(&record), 3));
        assert_eq!(get_string_column(Some(&record), 4), "x");
        // نوع مخالف وفهرس أكبر من الحجم وسجل غائب: صفر النوع.
        assert_eq!(get_int_column(Some(&record), 4), 0);
        assert_eq!(get_string_column(Some(&record), 0), "");
        assert_eq!(get_int_column(Some(&record), 99), 0);
        assert_eq!(get_int_column(None, 0), 0);
        assert!(!get_bool_column(None, 0));
    }

    #[test]
    #[should_panic(expected = "fields.at(index)")]
    fn column_index_equal_to_size_hits_at() {
        let record = DbRecord {
            fields: vec![DbValue::IntValue(7)],
        };
        // حارس الأصل `size < index` لا يوقف عند المساواة.
        let _ = get_int_column(Some(&record), 1);
    }

    #[test]
    fn from_int_conversions_and_defaults_match_original() {
        assert_eq!(
            publisher_status_from_int(2),
            PublisherStatus::UpholdVerified
        );
        assert_eq!(
            publisher_status_from_int(3),
            PublisherStatus::BitflyerVerified
        );
        assert_eq!(publisher_status_from_int(5), PublisherStatus::Web3Enabled);
        // المهجورة والمجهول إلى NOT_VERIFIED.
        assert_eq!(publisher_status_from_int(4), PublisherStatus::NotVerified);
        assert_eq!(publisher_status_from_int(99), PublisherStatus::NotVerified);

        assert_eq!(publisher_exclude_from_int(-1), PublisherExclude::All);
        assert_eq!(publisher_exclude_from_int(0), PublisherExclude::Default);
        assert_eq!(publisher_exclude_from_int(1), PublisherExclude::Excluded);
        assert_eq!(publisher_exclude_from_int(99), PublisherExclude::Included);

        assert_eq!(rewards_type_from_int(2), RewardsType::AutoContribute);
        assert_eq!(rewards_type_from_int(18), RewardsType::Payment);
        assert_eq!(rewards_type_from_int(0), RewardsType::OneTimeTip);

        assert_eq!(
            contribution_step_from_int(-7),
            ContributionStep::StepRetryCount
        );
        assert_eq!(contribution_step_from_int(5), ContributionStep::StepCreds);
        assert_eq!(contribution_step_from_int(6), ContributionStep::StepFailed);

        assert_eq!(
            contribution_processor_from_int(4),
            ContributionProcessor::Bitflyer
        );
        assert_eq!(
            contribution_processor_from_int(5),
            ContributionProcessor::None
        );

        assert_eq!(creds_batch_type_from_int(2), CredsBatchType::Sku);
        assert_eq!(creds_batch_type_from_int(1), CredsBatchType::None);
        assert_eq!(creds_batch_status_from_int(5), CredsBatchStatus::Corrupted);
        assert_eq!(creds_batch_status_from_int(6), CredsBatchStatus::None);
        assert_eq!(sku_order_status_from_int(4), SkuOrderStatus::Canceled);
        assert_eq!(sku_order_status_from_int(5), SkuOrderStatus::None);
        assert_eq!(sku_order_item_type_from_int(1), SkuOrderItemType::SingleUse);
        assert_eq!(sku_order_item_type_from_int(2), SkuOrderItemType::None);
        assert_eq!(
            sku_transaction_status_from_int(2),
            SkuTransactionStatus::Completed
        );
        assert_eq!(
            sku_transaction_status_from_int(3),
            SkuTransactionStatus::None
        );
        assert_eq!(sku_transaction_type_from_int(3), SkuTransactionType::Tokens);
        assert_eq!(sku_transaction_type_from_int(4), SkuTransactionType::None);
    }
}
