// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترميز Base58 وSS58 — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان: `components/brave_wallet/common/encoding_utils.h`
//! و`encoding_utils.cc`، باختبارات
//! `encoding_utils_unittest.cc` منعكسة حالة بحالة أسفل
//! الملف. محلي بحت: لا وجهة شبكية ولا مفتاح خاص؛
//! المفتاح العام هنا بايتات عنوان فقط.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `Base58Encode`/`DecodeBase58` في الأصل جسر إلى
//!   bitcoin-core (`brave/third_party/bitcoin-core/src/src/base58.h`)
//!   غير الموجود في اللقطة. المقابل هنا خوارزمية Base58
//!   القياسية بأبجدية bitcoin نفسها وسلوك الجسر كما
//!   يصفه هيدر الأصل: فك يفشل عند حرف خارج الأبجدية أو
//!   عند تجاوز طول المفكوك `len`، و`strict` يفرض
//!   التساوي التام. تخطي المسافات البادئة/اللاحقة في
//!   فك bitcoin-core منقول كما هو ومختبَر من عندنا
//!   لعدم وجود اختبار أصلي له؛ أي اختلاف دقيق آخر في
//!   مكتبة الجسر عند حد الربط بها.
//! - `Ss58Address` في الأصل غير قابل للنسخ وقابل للنقل
//!   فقط (`= delete` للنسخ)؛ هنا `Clone` غير مشتق
//!   فالنقل هو الأصل كما Rust، ولا نسخ ضمني.
//! - `DCHECK(ret)` و`DCHECK_EQ(remaining, checksum)`:
//!   `debug_assert!` كما الأصل (بند 19).

use crate::hash_utils::{blake2b_hash_array, double_sha256_hash};

/// يقابل `kSs58PublicKeySize`: حجم مفاتيح Ed25519/Sr25519
/// العامة.
pub const K_SS58_PUBLIC_KEY_SIZE: usize = 32;

// Prefix is added a public key to calculate blake2b hash.
const K_SS58_HASH_PREFIX: &[u8] = b"SS58PRE";
const K_SS58_HASH_CHECKSUM_SIZE: usize = 2;
// Prefix may be 1 or 2 bytes size and first bit in every byte
// points on prefix size, so 14 bits actually used for keeping prefix value.
const K_SS58_MAX_PREFIX_VALUE: u16 = 16383;

/// أبجدية Base58 في bitcoin-core كما يستعملها الجسر.
const BASE58_ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

fn base58_value(byte: u8) -> Option<u32> {
    BASE58_ALPHABET
        .iter()
        .position(|&c| c == byte)
        .map(|index| index as u32)
}

/// يقابل `Base58Encode`: جسر `EncodeBase58` في
/// bitcoin-core. البايتات الصفرية البادئة تخرج `1`
/// لكل بايت، والفراغ يخرج فراغًا.
pub fn base58_encode(bytes: &[u8]) -> String {
    let zeroes = bytes.iter().take_while(|&&byte| byte == 0).count();
    // تحويل base256 إلى base58 بأرقام صغيرة الأهمية أولًا.
    let mut digits: Vec<u8> = Vec::new();
    for &byte in &bytes[zeroes..] {
        let mut carry = byte as u32;
        for digit in digits.iter_mut() {
            carry += 256 * (*digit as u32);
            *digit = (carry % 58) as u8;
            carry /= 58;
        }
        while carry > 0 {
            digits.push((carry % 58) as u8);
            carry /= 58;
        }
    }
    let mut result = String::with_capacity(zeroes + digits.len());
    for _ in 0..zeroes {
        result.push('1');
    }
    for &digit in digits.iter().rev() {
        result.push(BASE58_ALPHABET[digit as usize] as char);
    }
    result
}

/// يقابل `Base58EncodeWithCheck`: إلحاق أول 4 بايتات من
/// `DoubleSHA256Hash` ثم [`base58_encode`].
pub fn base58_encode_with_check(bytes: &[u8]) -> String {
    let mut with_checksum = bytes.to_vec();
    with_checksum.extend_from_slice(&double_sha256_hash(bytes)[..4]);
    base58_encode(&with_checksum)
}

/// يقابل `Base58Decode(str, ret, len, strict)`: جسر
/// `DecodeBase58` في bitcoin-core. يمسح `ret` أولًا كما
/// الأصل، ويفشل عند حرف خارج الأبجدية أو تجاوز طول
/// المفكوك `len`، ومع `strict` عند عدم تساويه تمامًا.
/// عند الفشل يبقى `ret` فارغًا (انظر حد الربط في رأس
/// الوحدة). `len` سالب يفشل دائمًا لأن طول المفكوك
/// غير سالب يتجاوزه.
pub fn base58_decode_into(input: &str, ret: &mut Vec<u8>, len: i32, strict: bool) -> bool {
    ret.clear();
    let bytes = input.as_bytes();
    // تخطي المسافات البادئة كما DecodeBase58.
    let mut start = 0;
    while start < bytes.len() && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    let mut end = bytes.len();
    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    let trimmed = &bytes[start..end];
    let zeroes = trimmed.iter().take_while(|&&byte| byte == b'1').count();
    // تحويل base58 إلى base256 بأرقام صغيرة الأهمية أولًا.
    let mut digits: Vec<u8> = Vec::new();
    for &byte in &trimmed[zeroes..] {
        let Some(mut carry) = base58_value(byte) else {
            return false;
        };
        for digit in digits.iter_mut() {
            carry += 58 * (*digit as u32);
            *digit = (carry % 256) as u8;
            carry /= 256;
        }
        while carry > 0 {
            digits.push((carry % 256) as u8);
            carry /= 256;
        }
    }
    // إسقاط الأصفار العليا من التحويل؛ الأصفار البادئة
    // من '1' تبقى كما هي.
    while digits.last() == Some(&0) {
        digits.pop();
    }
    let decoded_len = zeroes + digits.len();
    if len < 0 || decoded_len > len as usize {
        return false;
    }
    if strict && decoded_len != len as usize {
        return false;
    }
    ret.resize(zeroes, 0);
    ret.extend(digits.iter().rev());
    true
}

/// يقابل صيغة `Base58Decode(str, len, strict)` الراجعة
/// بـ`std::optional`.
pub fn base58_decode(input: &str, len: i32, strict: bool) -> Option<Vec<u8>> {
    let mut result = Vec::new();
    if base58_decode_into(input, &mut result, len, strict) {
        Some(result)
    } else {
        None
    }
}

/// يقابل `Ss58Address`: ترميز مفتاح Ed25519 أو Sr25519
/// العام بإضافة بادئة خاصة ومجموع تحقق.
#[derive(Debug, PartialEq, Eq)]
pub struct Ss58Address {
    pub prefix: u16,
    // ed25519 or sr25519 public key.
    pub public_key: [u8; K_SS58_PUBLIC_KEY_SIZE],
}

impl Default for Ss58Address {
    fn default() -> Self {
        Ss58Address {
            prefix: 0,
            public_key: [0; K_SS58_PUBLIC_KEY_SIZE],
        }
    }
}

impl Ss58Address {
    /// يقابل `Ss58Address::Encode` (مرجع الأصل تنفيذ
    /// gear-tech ss58). بادئة فوق [`K_SS58_MAX_PREFIX_VALUE`]
    /// ترجع `None` كما `std::nullopt`.
    pub fn encode(&self) -> Option<String> {
        if self.prefix > K_SS58_MAX_PREFIX_VALUE {
            return None;
        }
        const K_MAX_SIZE: usize = 2 + K_SS58_PUBLIC_KEY_SIZE + K_SS58_HASH_CHECKSUM_SIZE;
        let mut storage = [0u8; K_MAX_SIZE];
        let offset = if self.prefix < 64 { 1 } else { 2 };
        let buff_len = offset + K_SS58_PUBLIC_KEY_SIZE + K_SS58_HASH_CHECKSUM_SIZE;
        if offset == 1 {
            storage[0] = self.prefix as u8;
        } else {
            storage[0] = (((self.prefix & 0b1111_1100) >> 2) | 0b0100_0000) as u8;
            storage[1] = ((self.prefix >> 8) | ((self.prefix & 0b11) << 6)) as u8;
        }
        storage[offset..offset + K_SS58_PUBLIC_KEY_SIZE].copy_from_slice(&self.public_key);
        debug_assert_eq!(
            buff_len - (offset + K_SS58_PUBLIC_KEY_SIZE),
            K_SS58_HASH_CHECKSUM_SIZE
        );
        let hash = blake2b_hash_array::<64>(
            &[
                K_SS58_HASH_PREFIX,
                &storage[..offset + K_SS58_PUBLIC_KEY_SIZE],
            ],
            None,
        );
        storage[offset + K_SS58_PUBLIC_KEY_SIZE..buff_len]
            .copy_from_slice(&hash[..K_SS58_HASH_CHECKSUM_SIZE]);
        Some(base58_encode(&storage[..buff_len]))
    }

    /// يقابل `Ss58Address::Decode` (مرجع الأصل تنفيذ
    /// gear-tech ss58): فك Base58 غير صارم بحد الحجم
    /// الأقصى، ثم فحص البادئة والحجم ومجموع تحقق
    /// Blake2b، وأي فشل `None`.
    pub fn decode(input: &str) -> Option<Ss58Address> {
        let result = base58_decode(
            input,
            (K_SS58_HASH_CHECKSUM_SIZE + K_SS58_PUBLIC_KEY_SIZE + 2) as i32,
            false,
        )?;
        if result.len() < K_SS58_HASH_CHECKSUM_SIZE + K_SS58_PUBLIC_KEY_SIZE + 1 {
            return None;
        }
        let address_type = result[0];
        let (offset, prefix) = if address_type < 64 {
            (1usize, address_type as u16)
        } else if address_type < 128 {
            let address_type_1 = result[1];
            let lower = (address_type << 2) | (address_type_1 >> 6);
            let upper = address_type_1 & 0b0011_1111;
            (2usize, lower as u16 | ((upper as u16) << 8))
        } else {
            return None;
        };
        if result.len() != offset + K_SS58_PUBLIC_KEY_SIZE + K_SS58_HASH_CHECKSUM_SIZE {
            return None;
        }
        let hash = blake2b_hash_array::<64>(
            &[
                K_SS58_HASH_PREFIX,
                &result[..offset + K_SS58_PUBLIC_KEY_SIZE],
            ],
            None,
        );
        if hash[..K_SS58_HASH_CHECKSUM_SIZE] != result[result.len() - K_SS58_HASH_CHECKSUM_SIZE..] {
            return None;
        }
        let mut public_key = [0u8; K_SS58_PUBLIC_KEY_SIZE];
        public_key.copy_from_slice(&result[offset..offset + K_SS58_PUBLIC_KEY_SIZE]);
        Some(Ss58Address { prefix, public_key })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_utils::{prefixed_hex_string_to_bytes, to_hex_bytes};

    fn hex_bytes(input: &str) -> Vec<u8> {
        prefixed_hex_string_to_bytes(input.as_bytes()).expect("valid hex")
    }

    /// يعكس `TEST(EncodingUtilsUnitTest, Base58Encode)`.
    #[test]
    fn base58_encode_matches_upstream() {
        assert_eq!(base58_encode(&hex_bytes("0x61")), "2g");
        assert_eq!(base58_encode(&hex_bytes("0x626262")), "a3gV");
        assert_eq!(base58_encode(&hex_bytes("0x636363")), "aPEr");
        assert_eq!(
            base58_encode(&hex_bytes("0x73696d706c792061206c6f6e6720737472696e67")),
            "2cFupjhnEsSn59qHXstmK2ffpLv2"
        );
        assert_eq!(base58_encode(&hex_bytes("0x516b6fcd0f")), "ABnLTmg");
        assert_eq!(base58_encode(&hex_bytes("0x5643312234")), "AjUL4MR");
    }

    /// يعكس `TEST(EncodingUtilsUnitTest, Base58Decode)`.
    #[test]
    fn base58_decode_matches_upstream() {
        let mut bytes = Vec::new();
        assert!(base58_decode_into("2g", &mut bytes, 1, true));
        assert_eq!(to_hex_bytes(&bytes), "0x61");
        assert!(base58_decode_into("a3gV", &mut bytes, 3, true));
        assert_eq!(to_hex_bytes(&bytes), "0x626262");
        assert!(base58_decode_into("aPEr", &mut bytes, 3, true));
        assert_eq!(to_hex_bytes(&bytes), "0x636363");
        assert!(base58_decode_into(
            "2cFupjhnEsSn59qHXstmK2ffpLv2",
            &mut bytes,
            20,
            true
        ));
        assert_eq!(
            to_hex_bytes(&bytes),
            "0x73696d706c792061206c6f6e6720737472696e67"
        );
    }

    /// يعكس `TEST(EncodingUtilsUnitTest, Base58EncodeWithCheck)`.
    #[test]
    fn base58_encode_with_check_matches_upstream() {
        assert_eq!(
            base58_encode_with_check(&hex_bytes("0x0065a16059864a2fdbc7c99a4723a8395bc6f188eb")),
            "1AGNa15ZQXAZUgFiqJ2i7Z2DPU2J6hW62i"
        );
        assert_eq!(
            base58_encode_with_check(&hex_bytes("0x0574f209f6ea907e2ea48f74fae05782ae8a665257")),
            "3CMNFxN1oHBc4R1EpboAL5yzHGgE611Xou"
        );
        assert_eq!(
            base58_encode_with_check(&hex_bytes("0x6f53c0307d6851aa0ce7825ba883c6bd9ad242b486")),
            "mo9ncXisMeAoXwqcV5EWuyncbmCcQN4rVs"
        );
        assert_eq!(
            base58_encode_with_check(&hex_bytes("0xc46349a418fc4578d10a372b54b45c280cc8c4382f")),
            "2N2JD6wb56AfK4tfmM6PwdVmoYk2dCKf4Br"
        );
        assert_eq!(
            base58_encode_with_check(&hex_bytes(
                "0x80eddbdc1168f1daeadbd3e44c1e3f8f5a284c2029f78ad26af98583a499de5b19"
            )),
            "5Kd3NBUAdUnhyzenEwVLy9pBKxSwXvE9FMPyR4UKZvpe6E3AgLr"
        );
    }

    fn ss58_addr(prefix: u16) -> Ss58Address {
        let mut public_key = [0u8; K_SS58_PUBLIC_KEY_SIZE];
        public_key.copy_from_slice(&hex_bytes(
            "0xd43593c715fdd31c61141abd04a99fd6822c8558854ccde39a5684e7a56da27d",
        ));
        Ss58Address { prefix, public_key }
    }

    /// يعكس `TEST(EncodingUtilsUnitTest, Ss58Encode)`:
    /// متجهات محسوبة بـss58.org كما في الأصل، بادئة
    /// بايت واحد وبايتين وحدود الفشل الثلاثة. ملحوظة
    /// الأصل: حالة البادئة 200 ترمّز ثم تفك عنوان
    /// البادئة 42 (كما هو مكتوب في الاختبار الأصلي)
    /// وتتحقق منه؛ منقولة كما هي.
    #[test]
    fn ss58_encode_decode_matches_upstream() {
        // Single-byte prefix
        for (prefix, encoded) in [
            (0u16, "15oF4uVJwmo4TdGW7VfQxNLavjCXviqxT9S1MgbjMNHr6Sp5"),
            (42, "5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY"),
            (63, "7NPoMQbiA6trJKkjB35uk96MeJD4PGWkLQLH7k7hXEkZpiba"),
            // Two-bytes prefix
            (64, "cEaNSpz4PxFcZ7nT1VEKrKewH67rfx6MfcM6yKojyyPz7qaqp"),
            (16383, "yNa8JpqfFB3q8A29rCwSgxvdU94ufJw2yKKxDgznS5m1PoFvn"),
        ] {
            let addr = ss58_addr(prefix);
            assert_eq!(addr.encode().as_deref(), Some(encoded), "prefix {prefix}");
            let decoded = Ss58Address::decode(encoded).expect("decodes");
            assert_eq!(decoded.public_key, addr.public_key);
            assert_eq!(decoded.prefix, prefix);
        }
        // حالة 200 كما الأصل حرفيًا: ترميز 200 وفك عنوان 42.
        let addr = ss58_addr(200);
        assert_eq!(
            addr.encode().as_deref(),
            Some("sD4TrgAhf8c8tYheiyKQb19jvTWY5fGx3TD1nK1Ue61WHRnT4")
        );
        let decoded = Ss58Address::decode("5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY")
            .expect("decodes");
        assert_eq!(decoded.public_key, addr.public_key);
        assert_eq!(decoded.prefix, 42);

        // Wrong prefix encode
        assert_eq!(ss58_addr(16384).encode(), None);
        // Wrong prefix decode
        assert_eq!(
            Ss58Address::decode("HHrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY"),
            None
        );
        // Wrong addr size
        assert_eq!(
            Ss58Address::decode("0Na8JpqfFB3q8A29rCwSgxvdU94ufJw2yKKxDgznS5m1PoFvn"),
            None
        );
        // Wrong checksum
        assert_eq!(
            Ss58Address::decode("5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQa"),
            None
        );
    }

    /// من عندنا لحدود جسر bitcoin-core غير المغطاة في
    /// اختبار الأصل: أصفار بادئة وفراغ وحرف فاسد وطول
    /// صارم/غير صارم ومسافات محيطة.
    #[test]
    fn base58_bridge_edges() {
        assert_eq!(base58_encode(&[]), "");
        assert_eq!(base58_encode(&[0, 0, 0]), "111");
        assert_eq!(base58_encode(&[0, 0x61]), "12g");
        assert_eq!(base58_decode("111", 3, true), Some(vec![0, 0, 0]));
        assert_eq!(base58_decode("", 0, true), Some(vec![]));
        assert_eq!(base58_decode("0", 1, true), None); // '0' خارج الأبجدية
        assert_eq!(base58_decode("2g", 2, true), None); // strict: الطول لا يساوي
        assert_eq!(base58_decode("2g", 2, false), Some(vec![0x61]));
        assert_eq!(base58_decode("2g", 0, false), None); // تجاوز len
        assert_eq!(base58_decode(" 2g ", 1, true), Some(vec![0x61]));
        assert_eq!(base58_decode("2 g", 2, false), None); // مسافة داخلية
        let mut ret = vec![9u8, 9];
        assert!(!base58_decode_into("0", &mut ret, 1, true));
        assert!(ret.is_empty());
    }
}
