// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! عنوان Solana — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان: `components/brave_wallet/common/solana_address.h`
//! و`solana_address.cc`، باختبارات
//! `solana_address_unittest.cc` منعكسة حالة بحالة أسفل
//! الملف. محلي بحت: مفتاح عام 32 بايتًا بصيغة Base58،
//! لا وجهة شبكية ولا مفتاح خاص.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::SpanReader<const uint8_t>` في `ReadFrom`
//!   (Chromium خارج اللقطة) يقابله هنا مؤشر شريحة
//!   `&mut &[u8]` يتقدم عند نجاح القراءة فقط، و`remaining`
//!   في اختبار الأصل يقابلها طول الشريحة الباقية؛ سلوك
//!   `Read<32>` عند نقص البايتات (فشل بلا تقدم) منقول
//!   كما استعمال الأصل واختباره.
//! - `Base58Decode`/`Base58Encode` من [`crate::encoding_utils`]
//!   المترجمة في هذا الـcrate، بحدّ جسر bitcoin-core
//!   الموثق هناك؛ `strict` افتراضيه `true` في هيدر
//!   الأصل فهو المستعمل هنا حرفيًا.

use crate::brave_wallet_constants::K_SOLANA_PUBKEY_SIZE;
use crate::encoding_utils::{base58_decode, base58_encode};

/// يقابل `SolanaAddress`: بايتات مفتاح عام ثابتة الحجم.
/// المنشئ الافتراضي محذوف في الأصل (`= delete`)؛ هنا لا
/// `Default`، والبناء من بايتات ثابتة أو `zero_address`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SolanaAddress {
    bytes: [u8; K_SOLANA_PUBKEY_SIZE],
}

impl SolanaAddress {
    /// يقابل المنشئ الصريح من
    /// `base::span<const uint8_t, kSolanaPubkeySize>`.
    pub fn new(bytes: [u8; K_SOLANA_PUBKEY_SIZE]) -> Self {
        Self { bytes }
    }

    /// يقابل `ReadFrom`: قراءة 32 بايتًا من القارئ وتقدمه
    /// عند النجاح، و`None` بلا تقدم عند النقص.
    pub fn read_from(reader: &mut &[u8]) -> Option<Self> {
        let bytes = reader.get(..K_SOLANA_PUBKEY_SIZE)?;
        let address = Self::new(bytes.try_into().expect("fixed extent"));
        *reader = &reader[K_SOLANA_PUBKEY_SIZE..];
        Some(address)
    }

    /// يقابل `FromBytes`: يقبل الحجم الثابت فقط
    /// (`to_fixed_extent<kSolanaPubkeySize>`).
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let fixed: &[u8; K_SOLANA_PUBKEY_SIZE] = bytes.try_into().ok()?;
        Some(Self::new(*fixed))
    }

    /// يقابل `FromBase58`: فك Base58 بطول صارم 32 بايتًا.
    pub fn from_base58(base58_string: &str) -> Option<Self> {
        let bytes = base58_decode(
            base58_string,
            K_SOLANA_PUBKEY_SIZE as i32,
            // strict = true افتراضي هيدر الأصل.
            true,
        )?;
        Self::from_bytes(&bytes)
    }

    /// يقابل `ZeroAddress`.
    pub fn zero_address() -> Self {
        Self::new([0; K_SOLANA_PUBKEY_SIZE])
    }

    /// يقابل `bytes()`.
    pub fn bytes(&self) -> &[u8; K_SOLANA_PUBKEY_SIZE] {
        &self.bytes
    }

    /// يقابل `ToBase58`.
    pub fn to_base58(&self) -> String {
        base58_encode(&self.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `kAccountBytes` و`GetAccountString` من اختبار الأصل.
    const K_ACCOUNT_BYTES: [u8; K_SOLANA_PUBKEY_SIZE] = [
        34, 208, 53, 54, 75, 46, 112, 55, 123, 15, 232, 9, 45, 178, 252, 196, 62, 64, 169, 213, 66,
        87, 192, 16, 152, 108, 254, 148, 183, 39, 51, 192,
    ];

    fn account_string() -> &'static str {
        "3Lu176FQzbQJCc8iL9PnmALbpMPhZeknoturApnXRDJw"
    }

    /// يعكس `TEST(SolanaAddressUnitTest, FromBytes)`.
    #[test]
    fn from_bytes_matches_upstream() {
        assert!(SolanaAddress::from_bytes(&[]).is_none());

        let address = SolanaAddress::from_bytes(&K_ACCOUNT_BYTES).expect("valid");
        assert_eq!(account_string(), address.to_base58());
    }

    /// يعكس `TEST(SolanaAddressUnitTest, ReadFrom)`.
    #[test]
    fn read_from_matches_upstream() {
        let mut reader: &[u8] = &[];
        assert!(SolanaAddress::read_from(&mut reader).is_none());

        let mut reader: &[u8] = &K_ACCOUNT_BYTES;
        let address = SolanaAddress::read_from(&mut reader).expect("valid");
        assert_eq!(account_string(), address.to_base58());
        assert_eq!(0, reader.len());
    }

    /// يعكس `TEST(SolanaAddressUnitTest, FromBase58)`.
    #[test]
    fn from_base58_matches_upstream() {
        assert!(SolanaAddress::from_base58("").is_none());
        assert!(SolanaAddress::from_base58("123").is_none());

        let address = SolanaAddress::from_base58(account_string()).expect("valid");
        assert_eq!(&K_ACCOUNT_BYTES, address.bytes());
    }

    /// يعكس `TEST(SolanaAddressUnitTest, ZeroAddress)`.
    #[test]
    fn zero_address_matches_upstream() {
        assert_eq!(
            SolanaAddress::zero_address().to_base58(),
            "11111111111111111111111111111111"
        );
    }
}
