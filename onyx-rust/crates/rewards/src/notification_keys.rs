// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مفاتيح إشعارات Rewards — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! `components/brave_rewards/core/engine/notifications/notification_keys.h`
//! بثابتيه بترتيب الأصل وقيمتيهما. مفاتيح محلية فقط:
//! عرض الإشعار قرار مضيف، ولا خدمة محفظة خارجية هنا.

/// يقابل `kWalletDisconnected`.
pub const K_WALLET_DISCONNECTED: &str = "wallet_disconnected";
/// يقابل `kSelfCustodyAvailable`.
pub const K_SELF_CUSTODY_AVAILABLE: &str = "self_custody_available";

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذا الهيدر؛ تثبيت القيمتين.
    #[test]
    fn keys_match_upstream_header() {
        assert_eq!(K_WALLET_DISCONNECTED, "wallet_disconnected");
        assert_eq!(K_SELF_CUSTODY_AVAILABLE, "self_custody_available");
    }
}
