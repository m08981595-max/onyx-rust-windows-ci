// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مفاتيح سجل أحداث Rewards وربط نتيجة الربط بها —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_rewards/core/engine/logging/event_log_keys.h`
//!   بثوابته التسعة عشر كلها بترتيب الأصل وقيمها
//! - `components/brave_rewards/core/engine/logging/event_log_util.h`
//! - `components/brave_rewards/core/engine/logging/event_log_util.cc`
//! - تعداد `ConnectExternalWalletResult` من
//!   `core/mojom/rewards.mojom` بقيمه الضمنية بترتيبه
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛
//! اختبارات أسفل الملف من عندنا على جدول الأصل. سجل
//! محلي فقط: الربط بمحفظة خارجية فعل خادمي بوابته
//! خدمتنا، والمفتاح هنا اسم حدث لا يُرسل لأي وجهة.

/// يقابل `log::kACAddedToQueue`.
pub const K_AC_ADDED_TO_QUEUE: &str = "ac_added_to_queue";
/// يقابل `log::kDatabaseMigrated`.
pub const K_DATABASE_MIGRATED: &str = "database_migrated";
/// يقابل `log::kDeviceLimitReached`.
pub const K_DEVICE_LIMIT_REACHED: &str = "device_limit_reached";
/// يقابل `log::kFlaggedWallet`.
pub const K_FLAGGED_WALLET: &str = "flagged_wallet";
/// يقابل `log::kKYCRequired`.
pub const K_KYC_REQUIRED: &str = "kyc_required";
/// يقابل `log::kMismatchedCountries`.
pub const K_MISMATCHED_COUNTRIES: &str = "mismatched_countries";
/// يقابل `log::kMismatchedProviderAccounts`.
pub const K_MISMATCHED_PROVIDER_ACCOUNTS: &str = "mismatched_provider_accounts";
/// يقابل `log::kPromotionVBATDrained`.
pub const K_PROMOTION_VBAT_DRAINED: &str = "promotion_vbat_drained";
/// يقابل `log::kProviderUnavailable`.
pub const K_PROVIDER_UNAVAILABLE: &str = "provider_unavailable";
/// يقابل `log::kRecurringTipAdded`.
pub const K_RECURRING_TIP_ADDED: &str = "recurring_tip_added";
/// يقابل `log::kRecurringTipRemoved`.
pub const K_RECURRING_TIP_REMOVED: &str = "recurring_tip_removed";
/// يقابل `log::kRegionNotSupported`.
pub const K_REGION_NOT_SUPPORTED: &str = "region_not_supported";
/// يقابل `log::kRequestSignatureVerificationFailure`.
pub const K_REQUEST_SIGNATURE_VERIFICATION_FAILURE: &str = "request_signature_verification_failure";
/// يقابل `log::kTransactionVerificationFailure`.
pub const K_TRANSACTION_VERIFICATION_FAILURE: &str = "transaction_verification_failure";
/// يقابل `log::kWalletConnected`.
pub const K_WALLET_CONNECTED: &str = "wallet_connected";
/// يقابل `log::kWalletCorrupted`.
pub const K_WALLET_CORRUPTED: &str = "wallet_corrupted";
/// يقابل `log::kWalletDisconnected`.
pub const K_WALLET_DISCONNECTED: &str = "wallet_disconnected";
/// يقابل `log::kWalletStatusChange`.
pub const K_WALLET_STATUS_CHANGE: &str = "wallet_status_change";
/// يقابل `log::kWalletVerified`.
pub const K_WALLET_VERIFIED: &str = "wallet_verified";

/// يقابل `mojom::ConnectExternalWalletResult` بقيم
/// الـmojom الضمنية بترتيب إعلانه.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ConnectExternalWalletResult {
    Success = 0,
    DeviceLimitReached = 1,
    FlaggedWallet = 2,
    KycRequired = 3,
    MismatchedCountries = 4,
    MismatchedProviderAccounts = 5,
    ProviderUnavailable = 6,
    RegionNotSupported = 7,
    RequestSignatureVerificationFailure = 8,
    Unexpected = 9,
    UpholdBatNotAllowed = 10,
    UpholdInsufficientCapabilities = 11,
    UpholdTransactionVerificationFailure = 12,
}

/// يقابل `GetEventLogKeyForLinkingResult` بجدوله حرفيًا:
/// تسع نتائج لها مفتاح، والباقي فارغ كما `default`.
pub fn get_event_log_key_for_linking_result(result: ConnectExternalWalletResult) -> &'static str {
    match result {
        ConnectExternalWalletResult::DeviceLimitReached => K_DEVICE_LIMIT_REACHED,
        ConnectExternalWalletResult::FlaggedWallet => K_FLAGGED_WALLET,
        ConnectExternalWalletResult::MismatchedCountries => K_MISMATCHED_COUNTRIES,
        ConnectExternalWalletResult::MismatchedProviderAccounts => K_MISMATCHED_PROVIDER_ACCOUNTS,
        ConnectExternalWalletResult::KycRequired => K_KYC_REQUIRED,
        ConnectExternalWalletResult::ProviderUnavailable => K_PROVIDER_UNAVAILABLE,
        ConnectExternalWalletResult::RegionNotSupported => K_REGION_NOT_SUPPORTED,
        ConnectExternalWalletResult::RequestSignatureVerificationFailure => {
            K_REQUEST_SIGNATURE_VERIFICATION_FAILURE
        }
        ConnectExternalWalletResult::UpholdTransactionVerificationFailure => {
            K_TRANSACTION_VERIFICATION_FAILURE
        }
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linking_result_keys_match_upstream_table() {
        for (result, expected) in [
            (
                ConnectExternalWalletResult::DeviceLimitReached,
                "device_limit_reached",
            ),
            (ConnectExternalWalletResult::FlaggedWallet, "flagged_wallet"),
            (
                ConnectExternalWalletResult::MismatchedCountries,
                "mismatched_countries",
            ),
            (
                ConnectExternalWalletResult::MismatchedProviderAccounts,
                "mismatched_provider_accounts",
            ),
            (ConnectExternalWalletResult::KycRequired, "kyc_required"),
            (
                ConnectExternalWalletResult::ProviderUnavailable,
                "provider_unavailable",
            ),
            (
                ConnectExternalWalletResult::RegionNotSupported,
                "region_not_supported",
            ),
            (
                ConnectExternalWalletResult::RequestSignatureVerificationFailure,
                "request_signature_verification_failure",
            ),
            (
                ConnectExternalWalletResult::UpholdTransactionVerificationFailure,
                "transaction_verification_failure",
            ),
            // default في الأصل: فارغ.
            (ConnectExternalWalletResult::Success, ""),
            (ConnectExternalWalletResult::Unexpected, ""),
            (ConnectExternalWalletResult::UpholdBatNotAllowed, ""),
            (
                ConnectExternalWalletResult::UpholdInsufficientCapabilities,
                "",
            ),
        ] {
            assert_eq!(get_event_log_key_for_linking_result(result), expected);
        }
    }

    #[test]
    fn keys_match_upstream_header() {
        assert_eq!(K_AC_ADDED_TO_QUEUE, "ac_added_to_queue");
        assert_eq!(K_DATABASE_MIGRATED, "database_migrated");
        assert_eq!(K_PROMOTION_VBAT_DRAINED, "promotion_vbat_drained");
        assert_eq!(K_RECURRING_TIP_ADDED, "recurring_tip_added");
        assert_eq!(K_RECURRING_TIP_REMOVED, "recurring_tip_removed");
        assert_eq!(K_WALLET_CONNECTED, "wallet_connected");
        assert_eq!(K_WALLET_CORRUPTED, "wallet_corrupted");
        assert_eq!(K_WALLET_DISCONNECTED, "wallet_disconnected");
        assert_eq!(K_WALLET_STATUS_CHANGE, "wallet_status_change");
        assert_eq!(K_WALLET_VERIFIED, "wallet_verified");
    }
}
