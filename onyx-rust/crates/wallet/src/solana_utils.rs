// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات ترميز Solana — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_wallet/common/solana_utils.h`
//! - `components/brave_wallet/common/solana_utils.cc`
//!
//! باختبارات `solana_utils_unittest.cc` منعكسة حالة بحالة
//! أسفل الملف (حالة Base58Decode هناك تختبر
//! `encoding_utils` المترجم أصلًا فتُعاد هنا بمدخلاتها
//! نفسها، وDeathTest المؤشر الفارغ لا مقابل له في Rust
//! الآمن). محلي بحت: ترميز/فك بايتات ونصوص فقط، لا
//! إرسال معاملة ولا وجهة RPC ولا مفتاح خاص.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::SpanReader<const uint8_t>` (Chromium خارج
//!   اللقطة) يقابله مؤشر شريحة `&mut &[u8]` يتقدم بقدر
//!   ما قرأ الأصل؛ عند فشل `CompactU16Decode` في منتصف
//!   القراءة يبقى تقدم القارئ كما الأصل (قرأ البايتات
//!   فعلًا) ولا يُرجع، و`remaining` طول الشريحة الباقية.
//! - `base::DictValue` في `GetUint8FromStringDict` حدّه
//!   هنا أزواج `(مفتاح، قيمة نصية)` لأن الأصل لا يقرأ
//!   إلا `FindString`؛ قيمة غير نصية عند المضيف تعني
//!   غياب الزوج هنا و`None` في الحالتين.
//! - `mojom::BlockchainTokenPtr` في `IsSPLToken` إسقاطه
//!   [`BlockchainToken`] بحقليه المقروءين فقط (`coin`
//!   و`contract_address`)، و`CoinType` بقيم
//!   `brave_wallet_common.mojom` كما هي.
//! - `base::SplitStringPiece` بمحددات `[,]` وقصّ مسافات
//!   و`SPLIT_WANT_NONEMPTY` و`base::StringToUint`
//!   (عشري بلا إشارة/مسافات داخلية) منقولان بسلوكهما
//!   الظاهر في اختبار الأصل.

use crate::brave_wallet_constants::K_SOLANA_SIGNATURE_SIZE;

/// يقابل `mojom::CoinType` في
/// `common/mojom/brave_wallet_common.mojom` بقيمه كما هي.
// https://github.com/satoshilabs/slips/blob/master/slip-0044.md
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum CoinType {
    Btc = 0,
    Zec = 133,
    Eth = 60,
    Fil = 461,
    Sol = 501,
    Ada = 1815,
    Dot = 354,
}

/// إسقاط حقلي `mojom::BlockchainToken` اللذين يقرأهما
/// [`is_spl_token`] فقط.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlockchainToken {
    pub contract_address: String,
    pub coin: Option<CoinType>,
}

// Adds `signatures_count` empty signatures to the bytes vector.
// (تعليق الأصل حرفيًا)
/// يقابل `ExtendWithEmptySignatures`.
pub fn extend_with_empty_signatures(bytes: &mut Vec<u8>, signatures_count: u8) {
    bytes.resize(
        bytes.len() + usize::from(signatures_count) * K_SOLANA_SIGNATURE_SIZE,
        0,
    );
}

// Encode uint16_t value into 1-3 bytes compact-u16.
// See
// https://docs.solana.com/developing/programming-model/transactions#compact-u16-format
// (تعليق الأصل حرفيًا)
/// يقابل `CompactU16Encode`.
pub fn compact_u16_encode(u16_value: u16) -> Vec<u8> {
    let mut compact_u16 = Vec::new();
    let mut u16_val = u16_value;
    loop {
        let elem = (u16_val & 0x7f) as u8;
        u16_val >>= 7;
        if u16_val == 0 {
            compact_u16.push(elem);
            return compact_u16;
        }
        compact_u16.push(elem | 0x80);
    }
}

/// يقابل `CompactU16Decode` بأخطائه الأربعة المسماة في
/// تعليقات الأصل (TooLong ميت في الأصل نفسه لأن الحلقة
/// تقف عند 3، وByteThreeContinues/Alias/Overflow).
pub fn compact_u16_decode(reader: &mut &[u8]) -> Option<u16> {
    let mut val: u32 = 0;
    for i in 0..3usize {
        let (&elem, rest) = reader.split_first()?;
        *reader = rest;
        let elem_val = u32::from(elem & 0x7f);
        let elem_done = (elem & 0x80) == 0;

        if i == 2 && !elem_done {
            // ByteThreeContinues error.
            return None;
        }

        // Alias error.
        if elem == 0 && i != 0 {
            return None;
        }

        val |= elem_val << (i * 7);

        // Overflow error.
        if val > u32::from(u16::MAX) {
            return None;
        }

        if elem_done {
            return Some(val as u16);
        }
    }

    None
}

/// مقابل `base::StringToUint` لقطعة واحدة: عشري غير
/// فارغ بلا إشارة ولا مسافات، وفيض u32 فشل.
fn string_to_uint(item: &str) -> Option<u32> {
    if item.is_empty() || !item.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    item.parse::<u32>().ok()
}

/// يقابل `Uint8ArrayDecode`: يمسح `ret` أولًا كما الأصل
/// ويتركه فارغًا عند أي فشل.
pub fn uint8_array_decode(input: &str, ret: &mut Vec<u8>, len: usize) -> bool {
    if !input.starts_with('[') || !input.ends_with(']') {
        return false;
    }
    ret.clear();
    // SplitStringPiece(str, "[,]", TRIM_WHITESPACE,
    // SPLIT_WANT_NONEMPTY) كما الأصل.
    for item in input
        .split(['[', ',', ']'])
        .map(str::trim)
        .filter(|item| !item.is_empty())
    {
        let Some(item_int) = string_to_uint(item) else {
            ret.clear();
            return false;
        };
        if item_int > u32::from(u8::MAX) {
            ret.clear();
            return false;
        }
        ret.push(item_int as u8);
    }
    if ret.is_empty() || ret.len() != len {
        ret.clear();
        return false;
    }
    true
}

// A compact-array is serialized as the array length, followed by each array
// item. (تعليق الأصل حرفيًا)
/// يقابل `CompactArrayDecode`.
pub fn compact_array_decode(reader: &mut &[u8]) -> Option<Vec<u8>> {
    // Decode length.
    let length = usize::from(compact_u16_decode(reader)?);

    let data = reader.get(..length)?;
    let result = data.to_vec();
    *reader = &reader[length..];
    Some(result)
}

/// يقابل `GetUint8FromStringDict` بحدّ القاموس الموثق في
/// رأس الوحدة.
pub fn get_uint8_from_string_dict(dict: &[(&str, &str)], key: &str) -> Option<u8> {
    let string_value = dict.iter().find(|(name, _)| *name == key)?.1;
    let val = string_to_uint(string_value)?;
    if val > u32::from(u8::MAX) {
        return None;
    }
    Some(val as u8)
}

/// يقابل `IsValidCommitmentString`.
pub fn is_valid_commitment_string(commitment: &str) -> bool {
    commitment == "processed" || commitment == "confirmed" || commitment == "finalized"
}

/// يقابل `IsValidEncodingString`.
pub fn is_valid_encoding_string(encoding: &str) -> bool {
    encoding == "base58" || encoding == "base64" || encoding == "jsonParsed"
}

/// يقابل `IsSPLToken` بإسقاط الرمز الموثق في رأس الوحدة.
pub fn is_spl_token(token: &BlockchainToken) -> bool {
    token.coin == Some(CoinType::Sol) && !token.contract_address.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_wallet_constants::{K_SOLANA_HASH_SIZE, K_SOLANA_PUBKEY_SIZE};
    use crate::encoding_utils::{base58_decode, base58_encode};

    // ExtendWithEmptySignatures في الأصل.
    #[test]
    fn extend_with_empty_signatures_cases() {
        let mut bytes: Vec<u8> = Vec::new();
        extend_with_empty_signatures(&mut bytes, 0);
        assert!(bytes.is_empty());
        extend_with_empty_signatures(&mut bytes, 1);
        assert_eq!(bytes, vec![0; 64]);
        extend_with_empty_signatures(&mut bytes, 3);
        assert_eq!(bytes, vec![0; 256]);

        bytes = vec![1, 2, 3];
        extend_with_empty_signatures(&mut bytes, 2);
        assert_eq!(&bytes[..3], [1, 2, 3]);
        assert_eq!(&bytes[3..], vec![0; 128].as_slice());
    }

    // CompactU16Encode في الأصل.
    #[test]
    fn compact_u16_encode_cases() {
        let input_output_map: [(u16, &[u8]); 9] = [
            (0x0, &[0x0]),
            (0x7f, &[0x7f]),
            (0x80, &[0x80, 0x01]),
            (0xff, &[0xff, 0x01]),
            (0x100, &[0x80, 0x02]),
            (0x3fff, &[0xff, 0x7f]),
            (0x4000, &[0x80, 0x80, 0x01]),
            (0x7fff, &[0xff, 0xff, 0x01]),
            (0xffff, &[0xff, 0xff, 0x03]),
        ];
        for (input, output) in input_output_map {
            assert_eq!(compact_u16_encode(input), output, "{input:#x}");
        }
    }

    // CompactU16Decode في الأصل؛ حالاته من
    // https://github.com/solana-labs/solana/blob/79df1954eb5e8d951d2dd2b5ea094475d18551db/sdk/program/src/short_vec.rs#L312
    #[test]
    fn compact_u16_decode_cases() {
        let valid_cases: [(u16, &[u8]); 9] = [
            (0x0000, &[0x00]),
            (0x007f, &[0x7f]),
            (0x0080, &[0x80, 0x01]),
            (0x00ff, &[0xff, 0x01]),
            (0x0100, &[0x80, 0x02]),
            (0x07ff, &[0xff, 0x0f]),
            (0x3fff, &[0xff, 0x7f]),
            (0x4000, &[0x80, 0x80, 0x01]),
            (0xffff, &[0xff, 0xff, 0x03]),
        ];
        for (expected_value, payload) in valid_cases {
            let mut reader = payload;
            assert_eq!(compact_u16_decode(&mut reader), Some(expected_value));
            assert_eq!(reader.len(), 0);
        }

        let invalid_cases: [&[u8]; 14] = [
            &[0x80, 0x00],
            &[0x80, 0x80, 0x00],
            &[0xff, 0x00],
            &[0xff, 0x80, 0x00],
            &[0x80, 0x81, 0x00],
            &[0xff, 0x81, 0x00],
            &[0x80, 0x82, 0x00],
            &[0xff, 0x8f, 0x00],
            &[0xff, 0xff, 0x00],
            // too short
            &[],
            &[0x80],
            // too long
            &[0x80, 0x80, 0x80, 0x00],
            // too large
            &[0x80, 0x80, 0x04],
            &[0x80, 0x80, 0x06],
        ];
        for (i, payload) in invalid_cases.iter().enumerate() {
            let mut reader = *payload;
            assert_eq!(compact_u16_decode(&mut reader), None, "{i}");
        }
    }

    // Base58Decode في اختبار solana_utils الأصلي (يختبر
    // encoding_utils بمدخلات Solana؛ kSolanaSystemProgramId
    // في الأصل سلسلة الأصفار Base58 نفسها).
    #[test]
    fn base58_decode_cases() {
        let account = "3Lu176FQzbQJCc8iL9PnmALbpMPhZeknoturApnXRDJw";
        let program = "11111111111111111111111111111111";
        let recent_blockhash = "9sHcv6xwn9YkB8nxTUGKDwPwNnmqVp5oAXxU8Fdkm4J6";

        assert_eq!(
            base58_decode(account, K_SOLANA_PUBKEY_SIZE as i32, true),
            Some(vec![
                34, 208, 53, 54, 75, 46, 112, 55, 123, 15, 232, 9, 45, 178, 252, 196, 62, 64, 169,
                213, 66, 87, 192, 16, 152, 108, 254, 148, 183, 39, 51, 192
            ])
        );
        assert_eq!(
            base58_decode(program, K_SOLANA_PUBKEY_SIZE as i32, true),
            Some(vec![0; 32])
        );
        assert_eq!(
            base58_decode(recent_blockhash, K_SOLANA_HASH_SIZE as i32, true),
            Some(vec![
                131, 191, 83, 201, 108, 193, 222, 255, 176, 67, 136, 209, 219, 42, 6, 169, 240,
                137, 142, 185, 169, 6, 17, 87, 123, 6, 42, 55, 162, 64, 120, 91
            ])
        );

        // Only exact length should return true with strict default to true.
        let two_bytes_encoded = base58_encode(&[0, 0]);
        assert!(base58_decode(&two_bytes_encoded, 2, true).is_some());
        assert!(base58_decode(&two_bytes_encoded, 1, true).is_none());
        assert!(base58_decode(&two_bytes_encoded, 3, true).is_none());

        // Len would be treated as max_len when strict is false.
        assert!(base58_decode(&two_bytes_encoded, 3, false).is_some());
    }

    // Uint8ArrayDecode في الأصل بحالاته الصالحة والباطلة.
    #[test]
    fn uint8_array_decode_cases() {
        let valid_cases: [(&str, usize, &[u8]); 3] = [
            (
                "[34,  208, 53,  54,  75,  46,  112, 55]",
                8,
                &[34, 208, 53, 54, 75, 46, 112, 55],
            ),
            ("[0, 0, 0, 0]", 4, &[0, 0, 0, 0]),
            (
                concat!(
                    "[34,  208, 53,  54,  75,  46,  112, 55, 123, 15,  232, ",
                    "9,   45,  178, 252, 196, 62,  64,  169, 213, 66,  87,  ",
                    "192, 16, 152, 108, 254, 148, 183, 39,  51,  192]"
                ),
                K_SOLANA_PUBKEY_SIZE,
                &[
                    34, 208, 53, 54, 75, 46, 112, 55, 123, 15, 232, 9, 45, 178, 252, 196, 62, 64,
                    169, 213, 66, 87, 192, 16, 152, 108, 254, 148, 183, 39, 51, 192,
                ],
            ),
        ];
        for (input, len, output) in valid_cases {
            let mut bytes = Vec::new();
            assert!(uint8_array_decode(input, &mut bytes, len), "{input}");
            assert_eq!(bytes, output, "{input}");
        }

        let invalid_cases: [(&str, usize); 13] = [
            ("[]", 0),
            ("[,]", 0),
            ("", 0),
            ("[", 0),
            ("]", 0),
            ("[34]", 0),
            ("[34}", 1),
            ("{34]", 1),
            ("[34:208:53]", 3),
            ("[34, HELLO]", 2),
            ("[34, 256]", 2),
            ("[34, 208, 53, 43]", 8),
            ("44, [34, 208, 53, 43]", 5),
        ];
        for (input, len) in invalid_cases {
            let mut bytes = Vec::new();
            assert!(!uint8_array_decode(input, &mut bytes, len), "{input}");
            assert!(bytes.is_empty(), "{input}");
        }
    }

    // CompactArrayDecode في الأصل.
    #[test]
    fn compact_array_decode_cases() {
        let bytes = [0, 1, 2, 5, 4, 6, 7, 8];
        let mut reader = &bytes[2..];
        assert_eq!(compact_array_decode(&mut reader), Some(vec![5, 4]));
        assert_eq!(reader.len(), 3);

        // Test out-of-bound, array length is 6 but only two bytes {7, 8} left.
        let mut reader2 = &bytes[5..];
        assert_eq!(compact_array_decode(&mut reader2), None);
    }

    // GetUint8FromStringDict في الأصل.
    #[test]
    fn get_uint8_from_string_dict_cases() {
        let dict = [
            ("valid", "255"),
            ("too_big", "256"),
            ("not_a_number", "HELLO"),
        ];
        assert_eq!(get_uint8_from_string_dict(&dict, "valid"), Some(u8::MAX));
        assert_eq!(get_uint8_from_string_dict(&dict, "too_big"), None);
        assert_eq!(get_uint8_from_string_dict(&dict, "not_a_number"), None);
        assert_eq!(get_uint8_from_string_dict(&dict, "missing"), None);
    }

    // لا اختبار أصلي مباشر لهذه الثلاثة في اللقطة؛ حالات
    // من عندنا على منطق الأصل كما هو.
    #[test]
    fn commitment_encoding_and_spl_token() {
        for valid in ["processed", "confirmed", "finalized"] {
            assert!(is_valid_commitment_string(valid), "{valid}");
        }
        for invalid in ["", "finalised", "Processed", "max"] {
            assert!(!is_valid_commitment_string(invalid), "{invalid}");
        }
        for valid in ["base58", "base64", "jsonParsed"] {
            assert!(is_valid_encoding_string(valid), "{valid}");
        }
        for invalid in ["", "base64+zstd", "json"] {
            assert!(!is_valid_encoding_string(invalid), "{invalid}");
        }
        assert!(is_spl_token(&BlockchainToken {
            contract_address: "mint".to_string(),
            coin: Some(CoinType::Sol),
        }));
        assert!(!is_spl_token(&BlockchainToken {
            contract_address: String::new(),
            coin: Some(CoinType::Sol),
        }));
        assert!(!is_spl_token(&BlockchainToken {
            contract_address: "0xabc".to_string(),
            coin: Some(CoinType::Eth),
        }));
    }
}
