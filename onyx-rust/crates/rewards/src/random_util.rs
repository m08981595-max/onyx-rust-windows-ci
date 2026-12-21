// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! عشوائية وPKCE محلية — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفان:
//! - `components/brave_rewards/core/engine/util/random_util.{h,cc}`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا بمتجهات قياسية. توليد محلي خالص
//! لمحقِّق/تحدي PKCE؛ لا وجهة OAuth ولا مفتاح هنا، وأين
//! يُستعملان قرار مضيف بوابته خدمتنا المقابلة.
//!
//! ## حدود الربط
//! - `crypto::RandBytes` (Chromium) حدّ محقون يملأ 32
//!   بايتًا؛ لا مولّد عشوائي مخترع هنا، وجودة العشوائية
//!   مسؤولية حد الربط كما كانت مسؤولية Chromium.
//! - `base::HexEncode` أحرف كبيرة كما Chromium، و
//!   `base::Base64UrlEncode(OMIT_PADDING)` أبجدية URL بلا
//!   حشو — منفَّذتان هنا بلا تبعيات.
//! - `crypto::hash::Sha256` إعادة استعمال تنفيذ
//!   `hash_prefix_store` المترجم في هذا الـcrate نفسه.
//! - ملاحظة أصلية محفوظة: المحقِّق ترميز Base64URL لسلسلة
//!   hex نفسها (64 حرفًا ASCII) لا للبايتات الخام، فطوله
//!   86 حرفًا؛ لا «تصحيح» هنا.

use crate::hash_prefix_store::sha256;

/// `kLengthHexString` في الأصل: 32 بايتًا.
const LENGTH_HEX_STRING: usize = 32;

/// `base::HexEncode` في Chromium: أحرف سداسية كبيرة.
fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        result.push(HEX[(byte >> 4) as usize] as char);
        result.push(HEX[(byte & 0x0f) as usize] as char);
    }
    result
}

/// `EncodeStringForPKCE` في الأصل:
/// `Base64UrlEncode(data, OMIT_PADDING)`.
fn encode_string_for_pkce(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut result = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        result.push(ALPHABET[(triple >> 18) as usize & 0x3f] as char);
        result.push(ALPHABET[(triple >> 12) as usize & 0x3f] as char);
        if chunk.len() > 1 {
            result.push(ALPHABET[(triple >> 6) as usize & 0x3f] as char);
        }
        if chunk.len() > 2 {
            result.push(ALPHABET[triple as usize & 0x3f] as char);
        }
    }
    result
}

// Generates a random 32-byte hex string. (تعليق الأصل)
/// مقابل `GenerateRandomHexString`؛ `rand_bytes` حدّ
/// `crypto::RandBytes` المحقون.
pub fn generate_random_hex_string(rand_bytes: &dyn Fn(&mut [u8])) -> String {
    let mut bytes = [0u8; LENGTH_HEX_STRING];
    rand_bytes(&mut bytes);
    hex_encode(&bytes)
}

// Generates a PKCE-compatible code verifier. (تعليق الأصل)
/// مقابل `GeneratePKCECodeVerifier`.
pub fn generate_pkce_code_verifier(rand_bytes: &dyn Fn(&mut [u8])) -> String {
    encode_string_for_pkce(generate_random_hex_string(rand_bytes).as_bytes())
}

// Generates a PKCE-compatible code challenge based on
// |code_verifier|. (تعليق الأصل)
/// مقابل `GeneratePKCECodeChallenge`: Base64URL بلا حشو
/// لبصمة SHA-256 للمحقِّق.
pub fn generate_pkce_code_challenge(code_verifier: &str) -> String {
    encode_string_for_pkce(&sha256(code_verifier.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_pkce_encoding_match_chromium() {
        // بايتات 0..32 بحدّ حتمي: hex كبير 64 حرفًا.
        let sequential = |bytes: &mut [u8]| {
            for (index, byte) in bytes.iter_mut().enumerate() {
                *byte = index as u8;
            }
        };
        let hex = generate_random_hex_string(&sequential);
        assert_eq!(hex.len(), 64);
        assert!(hex.starts_with("000102030405060708090A0B0C0D0E0F"));
        assert!(hex.ends_with("1E1F"));

        // المحقِّق ترميز سلسلة hex نفسها: 86 حرفًا بلا حشو
        // ولا + أو /.
        let verifier = generate_pkce_code_verifier(&sequential);
        assert_eq!(verifier.len(), 86);
        assert!(!verifier.contains(['+', '/', '=']));

        // متجه RFC 7636 القياسي للمحقِّق/التحدي.
        assert_eq!(
            generate_pkce_code_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        // ترميز بلا حشو لأطوال 1 و2 و3 بايتات.
        assert_eq!(encode_string_for_pkce(b"f"), "Zg");
        assert_eq!(encode_string_for_pkce(b"fo"), "Zm8");
        assert_eq!(encode_string_for_pkce(b"foo"), "Zm9v");
        assert_eq!(encode_string_for_pkce(&[0xfb, 0xff]), "-_8");
    }
}
