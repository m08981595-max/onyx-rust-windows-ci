// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ثوابت محرك Rewards — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_rewards/core/engine/constants.h`
//! - `components/brave_rewards/core/engine/global_constants.h`
//!
//! الثوابت كلها بترتيب الأصل وقيمها؛ نطاقا الأصل
//! (`brave_rewards::internal::constant` في الملفين) وحدتان
//! فرعيتان هنا. أسماء مزودي المحافظ معرّفات محلية في
//! البيانات، لا وجهات شبكية، ولا يُتصل بأي منها هنا.
//! لا اختبار أصلي؛ اختبار أسفل الملف على القيم كما هي.
//!
//! ## حدود الربط
//! - `base::Time::kHoursPerDay`/`kSecondsPerHour` (Chromium)
//!   قيمتاهما 24 و3600 كما في تعبيرات الأصل نفسها.

/// يقابل `brave_rewards::internal::constant` في `constants.h`.
pub mod constant {
    /// `kClearFavicon`
    pub const CLEAR_FAVICON: &str = "clear";
    /// `kIgnorePublisherBlob`
    pub const IGNORE_PUBLISHER_BLOB: &str = "ignore";
    /// `kReconcileInterval = 30 * kHoursPerDay * kSecondsPerHour` (ثوانٍ)
    pub const RECONCILE_INTERVAL: u64 = 30 * 24 * 3600;
    /// `kPromotionRefreshInterval = kHoursPerDay * kSecondsPerHour` (ثوانٍ)
    pub const PROMOTION_REFRESH_INTERVAL: u64 = 24 * 3600;
    /// `kPendingContributionExpirationInterval = 90 * kHoursPerDay * kSecondsPerHour` (ثوانٍ)
    pub const PENDING_CONTRIBUTION_EXPIRATION_INTERVAL: u64 = 90 * 24 * 3600;
    /// `kVotePrice`
    pub const VOTE_PRICE: f64 = 0.25;
    /// `kMinVisitTime`
    pub const MIN_VISIT_TIME: i32 = 8;
}

/// يقابل `brave_rewards::internal::constant` في `global_constants.h`.
pub mod global_constant {
    /// `kWalletUphold`
    pub const WALLET_UPHOLD: &str = "uphold";
    /// `kWalletUnBlinded`
    pub const WALLET_UN_BLINDED: &str = "blinded";
    /// `kWalletBitflyer`
    pub const WALLET_BITFLYER: &str = "bitflyer";
    /// `kWalletZebPay`
    pub const WALLET_ZEB_PAY: &str = "zebpay";
    /// `kWalletSolana`
    pub const WALLET_SOLANA: &str = "solana";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_values_in_order() {
        assert_eq!(constant::CLEAR_FAVICON, "clear");
        assert_eq!(constant::IGNORE_PUBLISHER_BLOB, "ignore");
        assert_eq!(constant::RECONCILE_INTERVAL, 2_592_000);
        assert_eq!(constant::PROMOTION_REFRESH_INTERVAL, 86_400);
        assert_eq!(
            constant::PENDING_CONTRIBUTION_EXPIRATION_INTERVAL,
            7_776_000
        );
        assert_eq!(constant::VOTE_PRICE, 0.25);
        assert_eq!(constant::MIN_VISIT_TIME, 8);
        assert_eq!(
            [
                global_constant::WALLET_UPHOLD,
                global_constant::WALLET_UN_BLINDED,
                global_constant::WALLET_BITFLYER,
                global_constant::WALLET_ZEB_PAY,
                global_constant::WALLET_SOLANA,
            ],
            ["uphold", "blinded", "bitflyer", "zebpay", "solana"]
        );
    }
}
