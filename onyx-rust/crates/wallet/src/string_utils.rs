// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات سلاسل 256 بت — ترجمة إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_wallet/common/string_utils.h`
//! - `components/brave_wallet/common/string_utils.cc`
//! - اختباراتها: `components/brave_wallet/common/string_utils_unittest.cc`
//!   بحالاتها نفسها.
//!
//! محلي بحت: تحويل عشري فقط، بلا أي وجهة شبكية.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - الأصل يفوّض إلى Chromium
//!   (`base::internal::StringToIntImpl` و`IntToStringT`،
//!   ليستا في اللقطة) على `_BitInt(256)`؛ هنا الحساب على
//!   بايتات [`Uint256`] الكبيرة الترتيب بلا تبعيات. ما يغطيه
//!   اختبار الأصل مثبت حرفيًا (حدا النوعين والفيض بعدهما
//!   بخطوة والأصفار البادئة ورفض `0xB`). خارج الاختبار:
//!   الفراغ و`+`/`-` وحدهما والإشارة لغير الموقّع تُرفض،
//!   و`+` بادئة تُقبل، والفراغات لا تُقصّ — من عقد
//!   Chromium الظاهر لا من اختبار أصلي.
//! - مدخل الأصل `std::string_view` بايتات خام؛ هنا `&[u8]`
//!   بنفس المجال كما في [`crate::hex_utils`].

use crate::brave_wallet_types::{Int256, Uint256};

/// ضرب قيمة 32 بايت كبيرة الترتيب في 10 وإضافة رقم؛
/// `None` عند الفيض فوق 2^256-1.
fn mul10_add(bytes: &mut [u8; 32], digit: u8) -> Option<()> {
    let mut carry = u32::from(digit);
    for byte in bytes.iter_mut().rev() {
        let value = u32::from(*byte) * 10 + carry;
        *byte = (value & 0xff) as u8;
        carry = value >> 8;
    }
    if carry == 0 {
        Some(())
    } else {
        None
    }
}

/// مقدار عشري بلا إشارة إلى بايتات كبيرة الترتيب.
fn parse_magnitude(digits: &[u8]) -> Option<[u8; 32]> {
    if digits.is_empty() || !digits.iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut bytes = [0u8; 32];
    for &digit in digits {
        mul10_add(&mut bytes, digit - b'0')?;
    }
    Some(bytes)
}

/// يقابل `Base10ValueToUint256(input)`.
pub fn base10_value_to_uint256(input: &[u8]) -> Option<Uint256> {
    let digits = input.strip_prefix(b"+").unwrap_or(input);
    Some(Uint256::from_be_bytes(parse_magnitude(digits)?))
}

/// يقابل `Base10ValueToInt256(input)`: المقدار حتى 2^255-1
/// موجبًا وحتى 2^255 سالبًا (حدا `int256_t`).
pub fn base10_value_to_int256(input: &[u8]) -> Option<Int256> {
    let (negative, digits) = match input.first() {
        Some(b'-') => (true, &input[1..]),
        Some(b'+') => (false, &input[1..]),
        _ => (false, input),
    };
    let magnitude = parse_magnitude(digits)?;
    // حد المقدار: 2^255-1 موجبًا، 2^255 سالبًا.
    let limit: [u8; 32] = {
        let mut limit = [0xffu8; 32];
        limit[0] = if negative { 0x80 } else { 0x7f };
        if negative {
            limit[1..].fill(0);
        }
        limit
    };
    if magnitude > limit {
        return None;
    }
    if !negative {
        return Some(Uint256::from_be_bytes(magnitude).to_int256_bits());
    }
    // متمم اثنين: عكس البتات + 1 (الصفر يبقى صفرًا).
    let mut bytes = magnitude;
    let mut carry = 1u32;
    for byte in bytes.iter_mut().rev() {
        let value = u32::from(!*byte) + carry;
        *byte = (value & 0xff) as u8;
        carry = value >> 8;
    }
    Some(Uint256::from_be_bytes(bytes).to_int256_bits())
}

/// يقابل `Uint256ValueToBase10(input)`.
pub fn uint256_value_to_base10(input: Uint256) -> String {
    let mut bytes = input.to_be_bytes();
    if bytes.iter().all(|&b| b == 0) {
        return "0".to_string();
    }
    let mut digits_rev: Vec<u8> = Vec::with_capacity(78);
    while bytes.iter().any(|&b| b != 0) {
        let mut remainder = 0u32;
        for byte in bytes.iter_mut() {
            let value = (remainder << 8) | u32::from(*byte);
            *byte = (value / 10) as u8;
            remainder = value % 10;
        }
        digits_rev.push(b'0' + remainder as u8);
    }
    digits_rev.reverse();
    String::from_utf8(digits_rev).expect("decimal digits are ASCII")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_wallet_types::{K_MAX_256_BIT_INT, K_MIN_256_BIT_INT};

    // حالات string_utils_unittest.cc نفسها.
    #[test]
    fn base10_value_to_uint256_cases() {
        assert_eq!(base10_value_to_uint256(b"0"), Some(Uint256::ZERO));
        assert_eq!(base10_value_to_uint256(b"1"), Some(Uint256::from_u64(1)));
        assert_eq!(
            base10_value_to_uint256(b"12345678910"),
            Some(Uint256::from_u64(12345678910))
        );
        assert_eq!(
            base10_value_to_uint256(
                b"1157920892373161954235709850086879078532699\
                  84665640564039457584007913129639935"
            ),
            Some(Uint256::MAX)
        );
        assert_eq!(
            base10_value_to_uint256(
                b"115792089237316195423570985008687907853269\
                  984665640564039457584007913129639936"
            ),
            None
        );
        assert_eq!(base10_value_to_uint256(b"0xB"), None);
        assert_eq!(
            base10_value_to_uint256(b"0000000000000000000000010"),
            Some(Uint256::from_u64(10))
        );
    }

    #[test]
    fn base10_value_to_int256_cases() {
        assert_eq!(base10_value_to_int256(b"0"), Some(Int256::ZERO));
        assert_eq!(base10_value_to_int256(b"1"), Some(Int256::from_i64(1)));
        assert_eq!(base10_value_to_int256(b"-1"), Some(Int256::from_i64(-1)));
        assert_eq!(
            base10_value_to_int256(b"12345678910"),
            Some(Int256::from_i64(12345678910))
        );
        assert_eq!(
            base10_value_to_int256(b"-12345678910"),
            Some(Int256::from_i64(-12345678910))
        );
        assert_eq!(
            base10_value_to_int256(
                b"5789604461865809771178549250434395392663499233282028\
                  2019728792003956564819967"
            ),
            Some(K_MAX_256_BIT_INT)
        );
        assert_eq!(
            base10_value_to_int256(
                b"-5789604461865809771178549250434395392663499233282028\
                  2019728792003956564819968"
            ),
            Some(K_MIN_256_BIT_INT)
        );
        assert_eq!(
            base10_value_to_int256(
                b"5789604461865809771178549250434395392663499233282028\
                  2019728792003956564819968"
            ),
            None
        );
        assert_eq!(
            base10_value_to_int256(
                b"-5789604461865809771178549250434395392663499233282028\
                  2019728792003956564819969"
            ),
            None
        );
        assert_eq!(base10_value_to_int256(b"0xB"), None);
        assert_eq!(
            base10_value_to_int256(b"0000000000000000000000010"),
            Some(Int256::from_i64(10))
        );
    }

    #[test]
    fn uint256_value_to_base10_cases() {
        assert_eq!(uint256_value_to_base10(Uint256::ZERO), "0");
        assert_eq!(uint256_value_to_base10(Uint256::from_u64(1)), "1");
        assert_eq!(uint256_value_to_base10(Uint256::from_u64(10)), "10");
        assert_eq!(
            uint256_value_to_base10(Uint256::from_u64(12345678910)),
            "12345678910"
        );
        assert_eq!(
            uint256_value_to_base10(Uint256::MAX),
            "115792089237316195423570985008687907853269984665640564039457584007\
             913129639935"
        );
        let mut shifted_255 = [0u8; 32];
        shifted_255[0] = 0x80;
        assert_eq!(
            uint256_value_to_base10(Uint256::from_be_bytes(shifted_255)),
            "578960446186580977117854925043439539266349923328202820197287920039\
             56564819968"
        );
        let mut shifted_128 = [0u8; 32];
        shifted_128[15] = 1;
        assert_eq!(
            uint256_value_to_base10(Uint256::from_be_bytes(shifted_128)),
            "340282366920938463463374607431768211456"
        );
    }

    #[test]
    fn rejects_malformed_input() {
        for input in [&b""[..], b"-", b"+", b"-1", b" 1", b"1 ", b"1a"] {
            assert_eq!(base10_value_to_uint256(input), None, "{input:?}");
        }
        for input in [&b""[..], b"-", b"+", b" 1", b"--1"] {
            assert_eq!(base10_value_to_int256(input), None, "{input:?}");
        }
        assert_eq!(base10_value_to_int256(b"-0"), Some(Int256::ZERO));
    }
}
