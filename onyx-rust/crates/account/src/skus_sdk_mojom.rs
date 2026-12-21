// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أنواع SKU SDK mojom — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف: `components/skus/common/skus_sdk.mojom`
//! (module `skus.mojom`). المترجم تعريفات الأنواع فقط
//! بترتيب الأصل؛ واجهة `SkusService` (طلبات الشبكة
//! والاعتمادات) عند حد الربط ولم تُترجم، فلا قدرة خدمة
//! تُدّعى من هذه الوحدة ولا وجهة شبكية فيها.
//! لا اختبار أصلي؛ اختبار أسفل الملف على القيم بترتيبها.

/// يقابل `SkusResultCode`؛ بلا قيم صريحة في الأصل فالقيم
/// ضمنية بترتيب الإعلان 0..=24.
// A Skus Result Code from //components/skus/browser/rs/cxx/src/lib.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum SkusResultCode {
    Ok,
    RequestFailed,
    InternalServer,
    BadRequest,
    UnhandledStatus,
    RetryLater,
    NotFound,
    SerializationFailed,
    InvalidResponse,
    InvalidProof,
    QueryError,
    OutOfCredentials,
    StorageWriteFailed,
    StorageReadFailed,
    OrderUnpaid,
    UnhandledVariant,
    OrderLocationMismatch,
    OrderMisconfiguration,
    ItemCredentialsMissing,
    ItemCredentialsExpired,
    InvalidMerchantOrSku,
    UnknownError,
    BorrowFailed,
    FutureCancelled,
    InvalidCall,
}

/// يقابل struct `SkusResult` بحقليه بترتيب الأصل.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SkusResult {
    pub code: SkusResultCode,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_code_values_in_declaration_order() {
        let codes = [
            SkusResultCode::Ok,
            SkusResultCode::RequestFailed,
            SkusResultCode::InternalServer,
            SkusResultCode::BadRequest,
            SkusResultCode::UnhandledStatus,
            SkusResultCode::RetryLater,
            SkusResultCode::NotFound,
            SkusResultCode::SerializationFailed,
            SkusResultCode::InvalidResponse,
            SkusResultCode::InvalidProof,
            SkusResultCode::QueryError,
            SkusResultCode::OutOfCredentials,
            SkusResultCode::StorageWriteFailed,
            SkusResultCode::StorageReadFailed,
            SkusResultCode::OrderUnpaid,
            SkusResultCode::UnhandledVariant,
            SkusResultCode::OrderLocationMismatch,
            SkusResultCode::OrderMisconfiguration,
            SkusResultCode::ItemCredentialsMissing,
            SkusResultCode::ItemCredentialsExpired,
            SkusResultCode::InvalidMerchantOrSku,
            SkusResultCode::UnknownError,
            SkusResultCode::BorrowFailed,
            SkusResultCode::FutureCancelled,
            SkusResultCode::InvalidCall,
        ];
        for (index, code) in codes.iter().enumerate() {
            assert_eq!(*code as i32, index as i32);
        }
        let result = SkusResult {
            code: SkusResultCode::Ok,
            message: String::new(),
        };
        assert_eq!(result.code, SkusResultCode::Ok);
    }
}
