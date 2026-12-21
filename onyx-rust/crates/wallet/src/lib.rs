// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! محفظة العملات الرقمية — ترجمة جزئية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1).
//!
//! المترجم حتى الآن من `components/brave_wallet/`:
//! - `common/hex_utils.{h,cc}` → [`hex_utils`]: تحقق صيغة
//!   hex وحشو ودمج وتحويلات 256 بت وبايتات، باختبارات تعكس
//!   `hex_utils_unittest.cc` حالة بحالة.
//! - نوعا 256 بت وثابتا حديهما فقط من
//!   `common/brave_wallet_types.h` → [`brave_wallet_types`].
//! - `common/bech32.{h,cc}` → [`bech32`]: Bech32/Bech32m
//!   ترميزًا وفكًا وBitcoin witness، بمتجهات BIP-173/350
//!   من اختبار الأصل. محلي بحت بلا وجهات شبكية.
//! - `common/string_utils.{h,cc}` → [`string_utils`]:
//!   تحويل عشري من/إلى 256 بت بحدي النوعين.
//! - `common/hash_utils.{h,cc}` → [`hash_utils`]:
//!   Keccak-256 وfunction hash وnamehash (EIP-137) و
//!   DoubleSHA256 وHash160 وBlake2b بمخصِّص، باختبارات
//!   الأصل؛ الخوارزميات القياسية مكتوبة في الكريت لأن
//!   مكتبات الأصل (ethash/Chromium/bitcoin-core/argon2)
//!   خارج اللقطة وبلا اعتماديات هنا.
//! - `common/encoding_utils.{h,cc}` →
//!   [`encoding_utils`]: Base58 ترميزًا وفكًا وبمجموع
//!   تحقق، وSS58 بمفتاح عام 32 بايتًا وبادئة حتى 14
//!   بتًا، باختبارات الأصل.
//! - `common/eth_address.{h,cc}` → [`eth_address`]:
//!   عنوان Ethereum من مفتاح عام/بايتات/hex، وفحص
//!   EIP-55، وchecksum ‏EIP-55/EIP-1191، باختبارات
//!   الأصل.
//! - موجة 11أ: `common/brave_wallet_constants.h` →
//!   [`brave_wallet_constants`] بثوابته الأحد عشر، و
//!   `common/solana_address.{h,cc}` → [`solana_address`]
//!   باختبارات الأصل، و`common/fil_address.{h,cc}` →
//!   [`fil_address`] (SECP256K1/BLS/مفوَّض f410 وFEVM)
//!   باختبارات الأصل وحدّ Base32 موثق.
//! - موجة 12: `common/bitcoin_utils.{h,cc}` →
//!   [`bitcoin_utils`] (فك عنوان Bitcoin ‏Bech32/Base58Check
//!   وSegwit من مفتاح ورسم بسقف)، و
//!   `common/btc_like_serializer_stream.{h,cc}` →
//!   [`btc_like_serializer_stream`] (دفعات LE وCompactSize)،
//!   و`common/solana_utils.{h,cc}` → [`solana_utils`]
//!   (compact-u16/مصفوفات/التزام/ترميز/SPL) باختبارات الأصل.
//! - موجة 13أ: `common/cardano_address.{h,cc}` →
//!   [`cardano_address`] (Shelly/Byron بمتجهات CIP-19،
//!   و`validate_byron_address` من `common/lib.rs`)، و
//!   `common/f4_jumble.{h,cc}` → [`f4_jumble`]
//!   (ZIP-0316 بمتجهات الأصل).
//! - موجة 14أ: `common/eth_abi_utils.{h,cc}` →
//!   [`eth_abi_utils`] (ترميز/فك ABI و`TupleEncoder`
//!   وأنواعه، بمتجه OffchainLookup من اختبار الأصل).
//! - دالتا جسر ONYX (بند 22، ليستا ترجمة):
//!   [`to_hex_unprefixed`] و
//!   [`from_hex_unprefixed_or_prefixed`] لصيغة خزنة shell
//!   بلا بادئة، بدل مكررها المحلي الذي ينهار على غير
//!   ASCII (REV4-01)؛ التفصيل في [`hex_utils`].
//!
//! بقية المكوّن لم تُترجم بعد ولا يُدّعى غير ذلك: بقية
//! `common/` (الشبكات والمفاتيح والعناوين والتشفير) و
//! `browser/` و`api/` والواجهة وربط Mojo. خدمات الشبكات
//! الخارجية (RPC وغيرها) ليست في السورس أصلًا وتحتاج
//! مقابلات عندنا (SPEC-AR.md بند 6)؛ العميل فقط هو ميدان
//! الترجمة، ومحرك Chromium يبقى تحت كما هو بقرار عبد الله
//! (بند 14)، والترجمة حرفية مكوّنًا بمكوّن (بند 15) وعيوب
//! المطابقة مسجلة صراحة في [`hex_utils`] و
//! `docs/WAVE4-WALLET-AR.md`.

#![forbid(unsafe_code)]

pub mod bech32;
pub mod bitcoin_utils;
pub mod cardano_address;
pub mod brave_wallet_constants;
pub mod brave_wallet_types;
pub mod btc_like_serializer_stream;
pub mod encoding_utils;
pub mod eth_abi_utils;
pub mod eth_address;
pub mod f4_jumble;
pub mod fil_address;
pub mod hash_utils;
pub mod hex_utils;
pub mod solana_address;
pub mod solana_utils;
pub mod string_utils;

pub use brave_wallet_types::{Int256, Uint256, K_MAX_256_BIT_INT, K_MIN_256_BIT_INT};
pub use hex_utils::{
    concat_hex_strings, concat_hex_strings_many, from_hex_unprefixed_or_prefixed,
    hex_value_to_int256, hex_value_to_int256_into, hex_value_to_uint256, hex_value_to_uint256_into,
    is_valid_hex_string, pad_hex_encoded_parameter, prefixed_hex_string_to_bytes,
    prefixed_hex_string_to_bytes_into, prefixed_hex_string_to_fixed, to_hex, to_hex_bytes,
    to_hex_unprefixed, uint256_value_to_hex,
};

/// جسر دمج shell (فريق C6-WALLET، بند 22) — انظر رأس الوحدة.
pub mod shell_bridge;
