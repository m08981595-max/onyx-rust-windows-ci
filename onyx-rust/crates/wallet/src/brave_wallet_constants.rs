// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ثوابت أحجام Solana وSr25519 — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/brave_wallet/common/brave_wallet_constants.h`
//! بثوابته الأحد عشر كلها بترتيب الأصل وقيمها. أحجام
//! بايتات فقط: لا مفاتيح ولا وجهات هنا، والمفتاح الخاص
//! في الأصل حجمٌ معلن لا قيمة.

/// يقابل `kSolanaKeypairSize`.
pub const K_SOLANA_KEYPAIR_SIZE: usize = 64;
/// يقابل `kSolanaSignatureSize`.
pub const K_SOLANA_SIGNATURE_SIZE: usize = 64;
/// يقابل `kSolanaPrikeySize`.
pub const K_SOLANA_PRIKEY_SIZE: usize = 32;
/// يقابل `kSolanaPubkeySize`.
pub const K_SOLANA_PUBKEY_SIZE: usize = 32;
/// يقابل `kSolanaHashSize`.
pub const K_SOLANA_HASH_SIZE: usize = 32;
// 1232 = 1280(IPv6 minimum MTU) - 40(size of the IPv6 header) - 8(size of the
// fragment header) — تعليق الأصل حرفيًا.
/// يقابل `kSolanaMaxTxSize`.
pub const K_SOLANA_MAX_TX_SIZE: usize = 1232;

// https://docs.rs/schnorrkel/0.11.4/schnorrkel/keys/index.html#constants
// — رابط مرجع الأصل كما هو، لا يُطلب من هنا.
/// يقابل `kSr25519SeedSize`.
pub const K_SR25519_SEED_SIZE: usize = 32;
/// يقابل `kSr25519SecretKeySize`.
pub const K_SR25519_SECRET_KEY_SIZE: usize = 64;
/// يقابل `kSr25519PublicKeySize`.
pub const K_SR25519_PUBLIC_KEY_SIZE: usize = 32;
/// يقابل `kSr25519SignatureSize`.
pub const K_SR25519_SIGNATURE_SIZE: usize = 64;
/// يقابل `kSr25519Pkcs8Size`.
pub const K_SR25519_PKCS8_SIZE: usize = 117;

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي لهذا الهيدر؛ تثبيت القيم الحرفية
    /// من عندنا حتى لا تنحرف الترجمة صامتًا.
    #[test]
    fn constants_match_upstream_header() {
        assert_eq!(K_SOLANA_KEYPAIR_SIZE, 64);
        assert_eq!(K_SOLANA_SIGNATURE_SIZE, 64);
        assert_eq!(K_SOLANA_PRIKEY_SIZE, 32);
        assert_eq!(K_SOLANA_PUBKEY_SIZE, 32);
        assert_eq!(K_SOLANA_HASH_SIZE, 32);
        assert_eq!(K_SOLANA_MAX_TX_SIZE, 1280 - 40 - 8);
        assert_eq!(K_SR25519_SEED_SIZE, 32);
        assert_eq!(K_SR25519_SECRET_KEY_SIZE, 64);
        assert_eq!(K_SR25519_PUBLIC_KEY_SIZE, 32);
        assert_eq!(K_SR25519_SIGNATURE_SIZE, 64);
        assert_eq!(K_SR25519_PKCS8_SIZE, 117);
    }
}
