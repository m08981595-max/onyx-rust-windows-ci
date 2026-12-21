// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! عنوان Ethereum — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان: `components/brave_wallet/common/eth_address.h`
//! و`eth_address.cc`، باختبارات
//! `eth_address_unittest.cc` منعكسة حالة بحالة أسفل
//! الملف. محلي بحت: لا وجهة شبكية ولا مفتاح خاص؛
//! المفتاح العام هنا بايتات اشتقاق عنوان فقط.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::HexEncodeLower`/`HexEncode`/`ToLowerASCII`/
//!   `ToUpperASCII`/`IsAsciiDigit`/`HexDigitToInt`/
//!   `NumberToString`/`StrCat` من Chromium خارج اللقطة؛
//!   مقابلاتها هنا عمليات ASCII/hex مباشرة بنفس الناتج
//!   الظاهر من استعمال الأصل واختباره.
//! - `uint256_t` تمثيل بتات في [`crate::brave_wallet_types`]
//!   (عيب موثق هناك)؛ مقارنة سلسلة EIP-1191 بـ30/31
//!   تتم على التمثيل نفسه، ونص البادئة `"30"+"0x"`/
//!   `"31"+"0x"` هو ناتج `NumberToString` لتلك القيم
//!   تحديدًا كما فرع الأصل، لا تحويل عام مخترع.

use crate::brave_wallet_types::Uint256;
use crate::hash_utils::keccak_hash;
use crate::hex_utils::{
    hex_value_to_uint256, is_valid_hex_string, prefixed_hex_string_to_fixed, to_hex_bytes,
};

/// يقابل `kEthAddressLength`.
pub const K_ETH_ADDRESS_LENGTH: usize = 20;
/// يقابل `kEthPublicKeyLength`.
pub const K_ETH_PUBLIC_KEY_LENGTH: usize = 64;

fn has_mixed_case_letters(address_without_prefix: &[u8]) -> bool {
    address_without_prefix
        .iter()
        .any(|b| b.is_ascii_uppercase())
        && address_without_prefix
            .iter()
            .any(|b| b.is_ascii_lowercase())
}

/// يقابل `EthContractCreationAddress`: العنوان الخاص
/// الذي يمثل إنشاء عقد.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct EthContractCreationAddress;

impl EthContractCreationAddress {
    pub fn to_hex(&self) -> &'static str {
        "0x"
    }

    pub fn bytes(&self) -> &[u8] {
        &[]
    }
}

/// يقابل `EthAddress`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EthAddress {
    bytes: [u8; K_ETH_ADDRESS_LENGTH],
}

impl EthAddress {
    /// يقابل `EthAddress::FromPublicKey`: المفتاح العام
    /// يجب أن يكون غير مضغوط وبلا بايت ترويسة فطوله 64
    /// بايتًا؛ العنوان آخر 20 بايتًا من Keccak له.
    pub fn from_public_key(public_key: &[u8; K_ETH_PUBLIC_KEY_LENGTH]) -> EthAddress {
        let hash = keccak_hash(public_key);
        let mut bytes = [0u8; K_ETH_ADDRESS_LENGTH];
        bytes.copy_from_slice(&hash[hash.len() - K_ETH_ADDRESS_LENGTH..]);
        EthAddress { bytes }
    }

    /// يقابل `EthAddress::FromBytes`.
    pub fn from_bytes(bytes: &[u8; K_ETH_ADDRESS_LENGTH]) -> EthAddress {
        EthAddress { bytes: *bytes }
    }

    /// يقابل `EthAddress::From0xHex`: المدخل يجب أن يكون
    /// عنوانًا صالحًا بتمثيل hex من 20 بايتًا يبدأ بـ`0x`.
    pub fn from_0x_hex(input: &str) -> Option<EthAddress> {
        if !Self::is_valid_address(input) {
            return None;
        }
        let mut bytes = [0u8; K_ETH_ADDRESS_LENGTH];
        if !prefixed_hex_string_to_fixed(input.as_bytes(), &mut bytes) {
            return None;
        }
        Some(EthAddress { bytes })
    }

    /// يقابل `EthAddress::ZeroAddress`.
    pub fn zero_address() -> EthAddress {
        EthAddress {
            bytes: [0; K_ETH_ADDRESS_LENGTH],
        }
    }

    /// يقابل `EthAddress::IsValidAddress`: صيغة hex
    /// صالحة بطول 20 بايتًا، وفحص EIP-55 عند اختلاط
    /// حالة الحروف. تنبيه ترتيب الأصل: `input.size() - 2`
    /// بعد فحص hex الذي يفرض بادئة `0x` فلا يقل الطول
    /// عن 2 عند الوصول إليه.
    pub fn is_valid_address(input: &str) -> bool {
        if !is_valid_hex_string(input.as_bytes()) {
            return false;
        }
        if input.len() - 2 != K_ETH_ADDRESS_LENGTH * 2 {
            return false;
        }
        // Validate EIP-55.
        if has_mixed_case_letters(&input.as_bytes()[2..]) {
            let Some(decoded_addr) = EthAddress::from_0x_hex(&input.to_ascii_lowercase()) else {
                return false;
            };
            if decoded_addr.to_checksum_address(Uint256::ZERO) != input {
                return false;
            }
        }
        true
    }

    /// يقابل `EthAddress::IsZeroAddress`.
    pub fn is_zero_address(&self) -> bool {
        self.bytes.iter().all(|&byte| byte == 0)
    }

    /// يقابل `EthAddress::bytes()`.
    pub fn bytes(&self) -> &[u8; K_ETH_ADDRESS_LENGTH] {
        &self.bytes
    }

    /// يقابل `EthAddress::ToHex`.
    pub fn to_hex(&self) -> String {
        to_hex_bytes(&self.bytes)
    }

    /// يقابل `EthAddress::ToEip1191ChecksumAddress`:
    /// فراغ يرجع فراغًا، وعنوان أو معرّف سلسلة غير قابل
    /// للتحليل يرجع `None`.
    pub fn to_eip1191_checksum_address(address: &str, chain_id: &str) -> Option<String> {
        if address.is_empty() {
            return Some(String::new());
        }
        let eth_addr = EthAddress::from_0x_hex(address)?;
        let chain = hex_value_to_uint256(chain_id.as_bytes())?;
        Some(eth_addr.to_checksum_address(chain))
    }

    /// يقابل `EthAddress::ToChecksumAddress` (EIP55 +
    /// EIP1191): بادئة السلسلة `30`/`31` فقط كما فرع
    /// الأصل وتعليقه (TODO السلاسل الأكبر من `uint64_t`
    /// في الأصل نفسه).
    pub fn to_checksum_address(&self, eip1191_chaincode: Uint256) -> String {
        let prefix = if eip1191_chaincode == Uint256::from_u64(30) {
            "300x"
        } else if eip1191_chaincode == Uint256::from_u64(31) {
            "310x"
        } else {
            ""
        };
        let address_str = crate::hex_utils::to_hex_unprefixed(&self.bytes);
        let hash_input = format!("{prefix}{address_str}");
        let hash_str = crate::hex_utils::to_hex_unprefixed(&keccak_hash(hash_input.as_bytes()))
            .to_ascii_uppercase();
        let mut result = String::with_capacity(2 + address_str.len());
        result.push_str("0x");
        for (address_char, hash_char) in address_str.chars().zip(hash_str.chars()) {
            // Uppercase address letter if corresponding hash nibble ≥ 8.
            let hash_nibble = hash_char.to_digit(16).expect("hex digit");
            let should_uppercase = !address_char.is_ascii_digit() && hash_nibble >= 8;
            result.push(if should_uppercase {
                address_char.to_ascii_uppercase()
            } else {
                address_char
            });
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_utils::prefixed_hex_string_to_bytes;

    /// يعكس `TEST(EthAddressUnitTest, FromPublicKey)`.
    #[test]
    fn from_public_key_matches_upstream() {
        let public_key = prefixed_hex_string_to_bytes(
            b"0x3a443d8381a6798a70c6ff9304bdc8cb0163c23211d11628fae52ef9e0dca11a001cf0\
              66d56a8156fc201cd5df8a36ef694eecd258903fca7086c1fae7441e1d",
        )
        .expect("valid hex");
        assert_eq!(public_key.len(), 64);
        let mut fixed = [0u8; 64];
        fixed.copy_from_slice(&public_key);
        let address = EthAddress::from_public_key(&fixed);
        assert_eq!(
            address.to_hex(),
            "0x2f015c60e0be116b1f0cd534704db9c92118fb6a"
        );
    }

    /// يعكس `TEST(EthAddressUnitTest, FromHex)`.
    #[test]
    fn from_hex_matches_upstream() {
        let address = EthAddress::from_0x_hex("0x2f015c60e0be116b1f0cd534704db9c92118fb6a");
        let address2 = EthAddress::from_0x_hex("0x2f015c60e0be116b1f0cd534704db9c92118fb6a");
        let address = address.expect("valid");
        let address2 = address2.expect("valid");
        assert_eq!(
            address.to_hex(),
            "0x2f015c60e0be116b1f0cd534704db9c92118fb6a"
        );
        assert_eq!(
            address2.to_hex(),
            "0x2f015c60e0be116b1f0cd534704db9c92118fb6a"
        );
        assert_eq!(address, address2);
        let address3 =
            EthAddress::from_0x_hex("0x2f015c60e0be116b1f0cd534704db9c92118fb6b").expect("valid");
        assert_eq!(
            address3.to_hex(),
            "0x2f015c60e0be116b1f0cd534704db9c92118fb6b"
        );
        assert_ne!(address, address3);

        // checksum address
        let address4 =
            EthAddress::from_0x_hex("0x3599689E6292b81B2d85451025146515070129Bb").expect("valid");
        assert_eq!(
            address4.to_hex(),
            "0x3599689e6292b81b2d85451025146515070129bb"
        );

        assert_eq!(
            EthAddress::from_0x_hex("0x2f015c60e0be116b1f0cd534704db9c92118fb"),
            None
        );
        assert_eq!(
            EthAddress::from_0x_hex("0x2f015c60e0be116b1f0cd534704db9c92118fb6a11"),
            None
        );
        assert_eq!(EthAddress::from_0x_hex("0x123"), None);
    }

    /// يعكس `TEST(EthAddressUnitTest, IsValidAddress)`.
    #[test]
    fn is_valid_address_matches_upstream() {
        // 19 bytes
        assert!(!EthAddress::is_valid_address(
            "0x2f015c60e0be116b1f0cd534704db9c92118fb"
        ));
        // 21 bytes
        assert!(!EthAddress::is_valid_address(
            "0x2f015c60e0be116b1f0cd534704db9c92118fb6a11"
        ));
        assert!(!EthAddress::is_valid_address("0x1234"));
        // checksum address
        assert!(EthAddress::is_valid_address(
            "0x3599689E6292b81B2d85451025146515070129Bb"
        ));
        assert!(EthAddress::is_valid_address(
            "0x3599689e6292b81b2d85451025146515070129bb"
        ));
        // Checksum mismatch
        assert!(!EthAddress::is_valid_address(
            "0x3599689e6292b81B2d85451025146515070129Bb"
        ));
    }

    /// يعكس `TEST(EthAddressUnitTest, ToChecksumAddress)`:
    /// حالات EIP-55 الثماني وحالات EIP-1191 الاثنتان
    /// والخمسون (mainnet/rinkeby/rsk mainnet/rsk testnet)
    /// كما هي في الأصل.
    #[test]
    fn to_checksum_address_matches_upstream() {
        let eip55_cases = [
            // All caps
            "0x52908400098527886E0F7030069857D2E4169EE7",
            "0x8617E340B3D01FA5F11F306F4090FD50E238070D",
            // All Lower
            "0xde709f2102306220921060314715629080e2fb77",
            "0x27b1fdb04752bbc536007a920d24acb045561c26",
            // Normal
            "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed",
            "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359",
            "0xdbF03B407c01E7cD3CBea99509d93f8DDDC8C6FB",
            "0xD1220A0cf47c7B9Be7A2E6BA89F429762e7b9aDb",
        ];
        for eip55_case in eip55_cases {
            let address =
                EthAddress::from_0x_hex(&eip55_case.to_ascii_lowercase()).expect(eip55_case);
            assert_eq!(
                address.to_checksum_address(Uint256::ZERO),
                eip55_case,
                "{eip55_case}"
            );
        }

        let eip1191_cases: [(&str, u64); 52] = [
            // eth_mainnet
            ("0x27b1fdb04752bbc536007a920d24acb045561c26", 1),
            ("0x3599689E6292b81B2d85451025146515070129Bb", 1),
            ("0x42712D45473476b98452f434e72461577D686318", 1),
            ("0x52908400098527886E0F7030069857D2E4169EE7", 1),
            ("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed", 1),
            ("0x6549f4939460DE12611948b3f82b88C3C8975323", 1),
            ("0x66f9664f97F2b50F62D13eA064982f936dE76657", 1),
            ("0x8617E340B3D01FA5F11F306F4090FD50E238070D", 1),
            ("0x88021160C5C792225E4E5452585947470010289D", 1),
            ("0xD1220A0cf47c7B9Be7A2E6BA89F429762e7b9aDb", 1),
            ("0xdbF03B407c01E7cD3CBea99509d93f8DDDC8C6FB", 1),
            ("0xde709f2102306220921060314715629080e2fb77", 1),
            ("0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359", 1),
            // rinkeby
            ("0x27b1fdb04752bbc536007a920d24acb045561c26", 4),
            ("0x3599689E6292b81B2d85451025146515070129Bb", 4),
            ("0x42712D45473476b98452f434e72461577D686318", 4),
            ("0x52908400098527886E0F7030069857D2E4169EE7", 4),
            ("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed", 4),
            ("0x6549f4939460DE12611948b3f82b88C3C8975323", 4),
            ("0x66f9664f97F2b50F62D13eA064982f936dE76657", 4),
            ("0x8617E340B3D01FA5F11F306F4090FD50E238070D", 4),
            ("0x88021160C5C792225E4E5452585947470010289D", 4),
            ("0xD1220A0cf47c7B9Be7A2E6BA89F429762e7b9aDb", 4),
            ("0xdbF03B407c01E7cD3CBea99509d93f8DDDC8C6FB", 4),
            ("0xde709f2102306220921060314715629080e2fb77", 4),
            ("0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359", 4),
            // rsk_mainnet
            ("0x27b1FdB04752BBc536007A920D24ACB045561c26", 30),
            ("0x3599689E6292B81B2D85451025146515070129Bb", 30),
            ("0x42712D45473476B98452f434E72461577d686318", 30),
            ("0x52908400098527886E0F7030069857D2E4169ee7", 30),
            ("0x5aaEB6053f3e94c9b9a09f33669435E7ef1bEAeD", 30),
            ("0x6549F4939460DE12611948B3F82B88C3C8975323", 30),
            ("0x66F9664f97f2B50F62d13EA064982F936de76657", 30),
            ("0x8617E340b3D01Fa5f11f306f4090fd50E238070D", 30),
            ("0x88021160c5C792225E4E5452585947470010289d", 30),
            ("0xD1220A0Cf47c7B9BE7a2e6ba89F429762E7B9adB", 30),
            ("0xDBF03B407c01E7CD3cBea99509D93F8Dddc8C6FB", 30),
            ("0xDe709F2102306220921060314715629080e2FB77", 30),
            ("0xFb6916095cA1Df60bb79ce92cE3EA74c37c5d359", 30),
            // rsk_testnet
            ("0x27B1FdB04752BbC536007a920D24acB045561C26", 31),
            ("0x3599689e6292b81b2D85451025146515070129Bb", 31),
            ("0x42712D45473476B98452F434E72461577D686318", 31),
            ("0x52908400098527886E0F7030069857D2e4169EE7", 31),
            ("0x5aAeb6053F3e94c9b9A09F33669435E7EF1BEaEd", 31),
            ("0x6549f4939460dE12611948b3f82b88C3c8975323", 31),
            ("0x66f9664F97F2b50f62d13eA064982F936DE76657", 31),
            ("0x8617e340b3D01fa5F11f306F4090Fd50e238070d", 31),
            ("0x88021160c5C792225E4E5452585947470010289d", 31),
            ("0xd1220a0CF47c7B9Be7A2E6Ba89f429762E7b9adB", 31),
            ("0xdbF03B407C01E7cd3cbEa99509D93f8dDDc8C6fB", 31),
            ("0xDE709F2102306220921060314715629080e2Fb77", 31),
            ("0xFb6916095CA1dF60bb79CE92ce3Ea74C37c5D359", 31),
        ];
        for (address, chain_id) in eip1191_cases {
            let parsed = EthAddress::from_0x_hex(&address.to_ascii_lowercase()).expect(address);
            assert_eq!(
                parsed.to_checksum_address(Uint256::from_u64(chain_id)),
                address,
                "{address} chain {chain_id}"
            );
        }
    }

    /// يعكس `TEST(EthAddressUnitTest, ToEip1191ChecksumAddress)`.
    #[test]
    fn to_eip1191_checksum_address_matches_upstream() {
        assert_eq!(
            EthAddress::to_eip1191_checksum_address(
                "0x06012c8cf97bead5deae237070f9587f8e7a266d",
                "0x1"
            )
            .as_deref(),
            Some("0x06012c8cf97BEaD5deAe237070F9587f8E7A266d")
        );
        assert_eq!(
            EthAddress::to_eip1191_checksum_address(
                "0x06012c8cf97BEaD5deAe237070F9587f8E7A266d",
                "0x1"
            )
            .as_deref(),
            Some("0x06012c8cf97BEaD5deAe237070F9587f8E7A266d")
        );
        // RSK mainnet (chain id 30) uses a different checksum prefix.
        assert_eq!(
            EthAddress::to_eip1191_checksum_address(
                "0x27b1fdb04752bbc536007a920d24acb045561c26",
                "0x1e"
            )
            .as_deref(),
            Some("0x27b1FdB04752BBc536007A920D24ACB045561c26")
        );
        assert_eq!(
            EthAddress::to_eip1191_checksum_address(
                "0x52908400098527886e0f7030069857d2e4169ee7",
                "0x1e"
            )
            .as_deref(),
            Some("0x52908400098527886E0F7030069857D2E4169ee7")
        );
        // RSK testnet (chain id 31).
        assert_eq!(
            EthAddress::to_eip1191_checksum_address(
                "0x27b1fdb04752bbc536007a920d24acb045561c26",
                "0x1f"
            )
            .as_deref(),
            Some("0x27B1FdB04752BbC536007a920D24acB045561C26")
        );
        assert_eq!(
            EthAddress::to_eip1191_checksum_address(
                "0x52908400098527886e0f7030069857d2e4169ee7",
                "0x1f"
            )
            .as_deref(),
            Some("0x52908400098527886E0F7030069857D2e4169EE7")
        );
        // Unparsable chain ids are rejected.
        for chain_id in ["abc", "0xzz", ""] {
            assert_eq!(
                EthAddress::to_eip1191_checksum_address(
                    "0x06012c8cf97bead5deae237070f9587f8e7a266d",
                    chain_id
                ),
                None,
                "{chain_id}"
            );
        }
        assert_eq!(
            EthAddress::to_eip1191_checksum_address("", "0x1").as_deref(),
            Some("")
        );
        for address in [
            "eth",
            "ETH",
            "0x123",
            "123",
            "06012c8cf97BEaD5deAe237070F9587f8E7A266d",
        ] {
            assert_eq!(
                EthAddress::to_eip1191_checksum_address(address, "0x1"),
                None,
                "{address}"
            );
        }
    }

    /// من عندنا: صفر/إنشاء عقد بلا اختبار أصلي مباشر.
    #[test]
    fn zero_and_contract_creation() {
        let zero = EthAddress::zero_address();
        assert!(zero.is_zero_address());
        assert_eq!(zero.to_hex(), "0x0000000000000000000000000000000000000000");
        assert!(!EthAddress::from_bytes(&[1; 20]).is_zero_address());
        let creation = EthContractCreationAddress;
        assert_eq!(creation.to_hex(), "0x");
        assert!(creation.bytes().is_empty());
        assert_eq!(creation, EthContractCreationAddress);
    }
}
