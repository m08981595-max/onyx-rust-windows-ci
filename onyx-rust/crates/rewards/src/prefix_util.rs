// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! بادئة hash لمفتاح ناشر — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! `components/brave_rewards/core/engine/publisher/prefix_util.h`
//! و`prefix_util.cc`. لا اختبار أصلي مباشر لهذه الوحدة
//! في اللقطة؛ اختبارات أسفل الملف من عندنا بمتجهات
//! SHA-256 القياسية. محلي بحت: البادئة تُقارن بقائمة
//! محلية، لا طلب خادمي هنا.
//!
//! ## حدود الربط
//! - `crypto::hash::Sha256` إعادة استعمال تنفيذ
//!   [`crate::hash_prefix_store`] المترجم في هذا الـcrate.
//! - `base::HexEncode` أحرف كبيرة كما Chromium.
//! - `DCHECK(!publisher_key.empty())` و
//!   `DCHECK(prefix_size > 0 && prefix_size <= kMaxPrefixSize)`:
//!   `debug_assert!` كما الأصل (بند 19)؛ فوق 32 في
//!   release الأصل يمدّ السلسلة بأصفار `resize`، وهنا
//!   قصّ عند 32 — انحراف حدّي مسجل لمدخل يمنعه DCHECK.

use crate::hash_prefix_store::sha256;

/// يقابل `kMinPrefixSize`.
pub const K_MIN_PREFIX_SIZE: usize = 4;
/// يقابل `kMaxPrefixSize`.
pub const K_MAX_PREFIX_SIZE: usize = 32;

// Returns a hash prefix for the specified publisher key
// (تعليق هيدر الأصل).
/// يقابل `GetHashPrefixRaw`: أول `prefix_size` بايت من
/// SHA-256 لمفتاح الناشر.
pub fn get_hash_prefix_raw(publisher_key: &str, prefix_size: usize) -> Vec<u8> {
    debug_assert!(!publisher_key.is_empty());
    debug_assert!(prefix_size > 0 && prefix_size <= K_MAX_PREFIX_SIZE);
    let hash = sha256(publisher_key.as_bytes());
    hash[..prefix_size.min(K_MAX_PREFIX_SIZE)].to_vec()
}

// Retuns a hash prefix as a hex string for the specified publisher key
// (تعليق هيدر الأصل بإملائه كما هو).
/// يقابل `GetHashPrefixInHex`.
pub fn get_hash_prefix_in_hex(publisher_key: &str, prefix_size: usize) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let raw = get_hash_prefix_raw(publisher_key, prefix_size);
    let mut result = String::with_capacity(raw.len() * 2);
    for byte in raw {
        result.push(HEX[(byte >> 4) as usize] as char);
        result.push(HEX[(byte & 0x0f) as usize] as char);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// متجه SHA-256 القياسي لـ"abc" مقصوصًا ببادئات
    /// الأصل الدنيا والقصوى.
    #[test]
    fn hash_prefix_matches_sha256_vectors() {
        // SHA256("abc") = ba7816bf8f01cfea414140de5dae2223
        // b00361a396177a9cb410ff61f20015ad
        assert_eq!(
            get_hash_prefix_raw("abc", K_MIN_PREFIX_SIZE),
            vec![0xba, 0x78, 0x16, 0xbf]
        );
        assert_eq!(get_hash_prefix_in_hex("abc", K_MIN_PREFIX_SIZE), "BA7816BF");
        assert_eq!(
            get_hash_prefix_in_hex("abc", K_MAX_PREFIX_SIZE),
            "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
        );
        assert_eq!(get_hash_prefix_raw("abc", 1), vec![0xba]);
    }
}
