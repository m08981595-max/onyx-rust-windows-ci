// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات عناوين Bitcoin ورسومها — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_wallet/common/bitcoin_utils.h`
//! - `components/brave_wallet/common/bitcoin_utils.cc`
//!
//! باختبارات `bitcoin_utils_unittest.cc` منعكسة حالة بحالة
//! أسفل الملف (متجهات BIP-0173 وSparrow كما هي).
//! محلي بحت: فكّ/ترميز عناوين وحساب رسم فقط، لا بثّ
//! معاملة ولا وجهة شبكية ولا مفتاح خاص.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `DecodeBase58Check` من bitcoin-core (خارج اللقطة)
//!   يقابله هنا [`crate::encoding_utils::base58_decode`]
//!   المترجم في هذا الكريت + فحص مجموع التحقق
//!   `DoubleSHA256` بأول 4 بايتات كما عقد bitcoin-core
//!   الظاهر؛ حدّ جسر Base58 موثق في `encoding_utils`.
//! - `bech32::DecodeForBitcoin/EncodeForBitcoin` و
//!   `Hash160` من وحدتي [`crate::bech32`] و
//!   [`crate::hash_utils`] المترجمتين هنا بحدودهما
//!   الموثقة.
//! - `ApplyFeeRate` تحويل `double` إلى `uint64_t` في
//!   الأصل سلوكه غير معرّف عند السالب/NaN/تجاوز الحد؛
//!   هنا تحويل Rust المشبِع (`as`) يثبّت تلك الحالات
//!   عند 0/الحد الأقصى بدل UB — اختلاف موثق خارج
//!   حالات اختبار الأصل.

use crate::bech32::{decode_for_bitcoin, encode_for_bitcoin, Encoding};
use crate::encoding_utils::base58_decode;
use crate::hash_utils::{double_sha256_hash, hash160};

/// يقابل `kBitcoinSigHashAll`.
pub const K_BITCOIN_SIG_HASH_ALL: u8 = 1;
/// يقابل `kBitcoinReceiveIndex`.
pub const K_BITCOIN_RECEIVE_INDEX: u32 = 0;
/// يقابل `kBitcoinChangeIndex`.
pub const K_BITCOIN_CHANGE_INDEX: u32 = 1;

/// يقابل `brave_wallet::BitcoinAddressType` بنفس الترتيب.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BitcoinAddressType {
    /// `kPubkeyHash`
    PubkeyHash,
    /// `kScriptHash`
    ScriptHash,
    /// `kWitnessV0ScriptHash`
    WitnessV0ScriptHash,
    /// `kWitnessV0PubkeyHash`
    WitnessV0PubkeyHash,
    /// `kWitnessV1Taproot`
    WitnessV1Taproot,
}

/// يقابل `brave_wallet::DecodedBitcoinAddress`.
/// المنشئ الافتراضي في الأصل يترك النوع غير مهيأ فعليًا
/// (enum بلا مهيئ)؛ هنا لا `Default` حتى لا يُخترع نوع.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedBitcoinAddress {
    pub address_type: BitcoinAddressType,
    pub pubkey_hash: Vec<u8>,
    pub testnet: bool,
}

impl DecodedBitcoinAddress {
    /// يقابل المنشئ بثلاثة وسائط.
    pub fn new(address_type: BitcoinAddressType, pubkey_hash: Vec<u8>, testnet: bool) -> Self {
        Self {
            address_type,
            pubkey_hash,
            testnet,
        }
    }
}

const K_BECH32_MAINNET_HRP: &str = "bc";
const K_BECH32_TESTNET_HRP: &str = "tb";
const K_P2WPKH_LENGTH: usize = 20;
const K_P2WSH_LENGTH: usize = 32;
const K_P2TR_LENGTH: usize = 32;
const K_LEGACY_ADDRESS_LENGTH: usize = 21; // 1 byte prefix + size(ripemd160)
                                           // https://en.bitcoin.it/wiki/List_of_address_prefixes
const K_P2PKH_MAINNET_PREFIX: u8 = 0;
const K_P2PKH_TESTNET_PREFIX: u8 = 111;
const K_P2SH_MAINNET_PREFIX: u8 = 5;
const K_P2SH_TESTNET_PREFIX: u8 = 196;
const K_SEGWIT_WITNESS_VERSION: u8 = 0;
const K_TAPROOT_WITNESS_VERSION: u8 = 1;

// https://github.com/bitcoin/bips/blob/master/bip-0173.mediawiki#segwit-address-format
// https://github.com/bitcoin/bips/blob/master/bip-0350.mediawiki#addresses-for-segregated-witness-outputs
fn decode_bech32_address(address: &str) -> Option<DecodedBitcoinAddress> {
    let bech_result = decode_for_bitcoin(address)?;

    let testnet = if bech_result.hrp.eq_ignore_ascii_case(K_BECH32_TESTNET_HRP) {
        true
    } else if bech_result.hrp.eq_ignore_ascii_case(K_BECH32_MAINNET_HRP) {
        false
    } else {
        return None;
    };

    let witness_version = bech_result.witness;

    // https://github.com/bitcoin/bips/blob/master/bip-0141.mediawiki#witness-program
    if witness_version == K_SEGWIT_WITNESS_VERSION && bech_result.encoding == Encoding::Bech32 {
        if bech_result.data.len() == K_P2WPKH_LENGTH {
            return Some(DecodedBitcoinAddress::new(
                BitcoinAddressType::WitnessV0PubkeyHash,
                bech_result.data,
                testnet,
            ));
        }
        if bech_result.data.len() == K_P2WSH_LENGTH {
            return Some(DecodedBitcoinAddress::new(
                BitcoinAddressType::WitnessV0ScriptHash,
                bech_result.data,
                testnet,
            ));
        }
    } else if witness_version == K_TAPROOT_WITNESS_VERSION
        && bech_result.encoding == Encoding::Bech32m
        && bech_result.data.len() == K_P2TR_LENGTH
    {
        return Some(DecodedBitcoinAddress::new(
            BitcoinAddressType::WitnessV1Taproot,
            bech_result.data,
            testnet,
        ));
    }

    None
}

/// حدّ `DecodeBase58Check(address, decoded, 21)` في
/// bitcoin-core: فك Base58 بطول مفكوك 21+4 ومجموع تحقق
/// أول 4 بايتات من DoubleSHA256 للحمولة.
fn decode_base58_check(address: &str, payload_len: usize) -> Option<Vec<u8>> {
    let decoded = base58_decode(address, (payload_len + 4) as i32, true)?;
    let (payload, checksum) = decoded.split_at(payload_len);
    if double_sha256_hash(payload)[..4] != *checksum {
        return None;
    }
    Some(payload.to_vec())
}

fn decode_base58_address(address: &str) -> Option<DecodedBitcoinAddress> {
    let decoded = decode_base58_check(address, K_LEGACY_ADDRESS_LENGTH)?;

    if decoded.len() != K_LEGACY_ADDRESS_LENGTH {
        return None;
    }

    let pubkey_hash = decoded[1..].to_vec();
    debug_assert_eq!(pubkey_hash.len(), 20);

    match decoded[0] {
        K_P2PKH_MAINNET_PREFIX => Some(DecodedBitcoinAddress::new(
            BitcoinAddressType::PubkeyHash,
            pubkey_hash,
            false,
        )),
        K_P2PKH_TESTNET_PREFIX => Some(DecodedBitcoinAddress::new(
            BitcoinAddressType::PubkeyHash,
            pubkey_hash,
            true,
        )),
        K_P2SH_MAINNET_PREFIX => Some(DecodedBitcoinAddress::new(
            BitcoinAddressType::ScriptHash,
            pubkey_hash,
            false,
        )),
        K_P2SH_TESTNET_PREFIX => Some(DecodedBitcoinAddress::new(
            BitcoinAddressType::ScriptHash,
            pubkey_hash,
            true,
        )),
        _ => None,
    }
}

/// يقابل `DecodeBitcoinAddress`: بادئة bc/tb بلا حساسية
/// حالة تذهب Bech32، وغيرها Base58Check كما الأصل.
pub fn decode_bitcoin_address(address: &str) -> Option<DecodedBitcoinAddress> {
    let lower_prefix = address.get(..2).unwrap_or("");
    if lower_prefix.eq_ignore_ascii_case(K_BECH32_MAINNET_HRP)
        || lower_prefix.eq_ignore_ascii_case(K_BECH32_TESTNET_HRP)
    {
        return decode_bech32_address(address);
    }

    decode_base58_address(address)
}

// https://github.com/bitcoin/bips/blob/master/bip-0173.mediawiki#segwit-address-format
/// يقابل `PubkeyToSegwitAddress`.
pub fn pubkey_to_segwit_address(pubkey: &[u8], testnet: bool) -> String {
    encode_for_bitcoin(
        &hash160(pubkey),
        if testnet {
            K_BECH32_TESTNET_HRP
        } else {
            K_BECH32_MAINNET_HRP
        },
        K_SEGWIT_WITNESS_VERSION,
    )
}

/// يقابل `ApplyFeeRate` (سقف كما Bitcoin Core).
pub fn apply_fee_rate(fee_rate: f64, vbytes: u32) -> u64 {
    // Bitcoin core does ceiling here.
    // https://github.com/bitcoin/bitcoin/blob/v25.1/src/policy/feerate.cpp#L29
    (fee_rate * f64::from(vbytes)).ceil() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_utils::{from_hex_unprefixed_or_prefixed, to_hex_unprefixed};

    fn hex_upper(bytes: &[u8]) -> String {
        to_hex_unprefixed(bytes).to_uppercase()
    }

    // Bip0173TestVectors1 في الأصل.
    #[test]
    fn bip0173_test_vectors1() {
        // https://github.com/bitcoin/bips/blob/master/bip-0173.mediawiki#examples
        let pubkey = from_hex_unprefixed_or_prefixed(
            "0279BE667EF9DCBBAC55A06295CE870B07029BFCDB2DCE28D959F2815B16F81798",
        )
        .expect("hex");
        assert_eq!(
            pubkey_to_segwit_address(&pubkey, true),
            "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx"
        );
        assert_eq!(
            pubkey_to_segwit_address(&pubkey, false),
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"
        );
        // TODO(apaymyshev): support P2WSH. (تعليق الأصل)
    }

    // Bip0173TestVectors2 في الأصل بحالاته الصالحة والباطلة.
    #[test]
    fn bip0173_test_vectors2() {
        // https://github.com/bitcoin/bips/blob/master/bip-0173.mediawiki#test-vectors
        struct ValidTestCase {
            address: &'static str,
            #[allow(dead_code)]
            opcodes: &'static str, // not relevant parts of scriptpubkey.
            pubkey_hash_hex: &'static str,
            expected_type: Option<BitcoinAddressType>,
        }
        let test_cases = [
            ValidTestCase {
                address: "BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4",
                opcodes: "0014",
                pubkey_hash_hex: "751e76e8199196d454941c45d1b3a323f1433bd6",
                expected_type: Some(BitcoinAddressType::WitnessV0PubkeyHash),
            },
            ValidTestCase {
                address: "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sl5k7",
                opcodes: "0020",
                pubkey_hash_hex: "1863143c14c5166804bd19203356da136c985678cd4d27a1b8c6329604903262",
                expected_type: Some(BitcoinAddressType::WitnessV0ScriptHash),
            },
            ValidTestCase {
                address: concat!(
                    "bc1pw508d6qejxtdg4y5r3zarvary0c5xw7kw508d6qejxtdg4y5r3zarvary0c5xw7k",
                    "7grplx"
                ),
                opcodes: "5128",
                pubkey_hash_hex: concat!(
                    "751e76e8199196d454941c45d1b3a323f1433bd6751e76e8199196d454941c45d1b3",
                    "a323f1433bd6"
                ),
                // We don't support unkown witness versions
                expected_type: None,
            },
            ValidTestCase {
                address: "BC1SW50QA3JX3S",
                opcodes: "6002",
                pubkey_hash_hex: "751e",
                expected_type: None,
            },
            ValidTestCase {
                address: "bc1zw508d6qejxtdg4y5r3zarvaryvg6kdaj",
                opcodes: "5210",
                pubkey_hash_hex: "751e76e8199196d454941c45d1b3a323",
                expected_type: None,
            },
            ValidTestCase {
                address: "tb1qqqqqp399et2xygdj5xreqhjjvcmzhxw4aywxecjdzew6hylgvsesrxh6hy",
                opcodes: "0020",
                pubkey_hash_hex: "000000c4a5cad46221b2a187905e5266362b99d5e91c6ce24d165dab93e86433",
                expected_type: Some(BitcoinAddressType::WitnessV0ScriptHash),
            },
        ];

        for test_case in &test_cases {
            let testnet = test_case.address[..2].eq_ignore_ascii_case("tb");
            let pubkey_hash =
                from_hex_unprefixed_or_prefixed(test_case.pubkey_hash_hex).expect("hex");
            let decoded_address = decode_bitcoin_address(test_case.address);
            if let Some(expected_type) = test_case.expected_type {
                let decoded_address = decoded_address.expect(test_case.address);
                assert_eq!(decoded_address.testnet, testnet, "{}", test_case.address);
                assert_eq!(
                    decoded_address.pubkey_hash, pubkey_hash,
                    "{}",
                    test_case.address
                );
                assert_eq!(
                    decoded_address.address_type, expected_type,
                    "{}",
                    test_case.address
                );
            } else {
                assert!(decoded_address.is_none(), "{}", test_case.address);
            }
        }

        let invalid_test_cases = [
            "tc1qw508d6qejxtdg4y5r3zarvary0c5xw7kg3g4ty",
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5",
            "BC13W508D6QEJXTDG4Y5R3ZARVARY0C5XW7KN40WF2",
            "bc1rw5uspcuh",
            concat!(
                "bc10w508d6qejxtdg4y5r3zarvary0c5xw7kw508d6qejxtdg4y5r3zarvary0c5xw7k",
                "w5rl",
                "js",
                "90"
            ),
            "BC1QR508D6QEJXTDG4Y5R3ZARVARYV98GJ9P",
            "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3q0sL5k7",
            "bc1zw508d6qejxtdg4y5r3zarvaryvqyzf3du",
            "tb1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3pjxtptv",
            "bc1gmk9yu",
        ];
        for test_case in invalid_test_cases {
            assert!(decode_bitcoin_address(test_case).is_none(), "{test_case}");
        }
    }

    // DecodeBitcoinAddress_SparrowWalletTestVectors في الأصل.
    #[test]
    fn decode_bitcoin_address_sparrow_wallet_test_vectors() {
        // https://github.com/sparrowwallet/drongo/blob/9ae1f68dc42529085edcc8c10d9bcfdbf9639448/src/test/java/com/sparrowwallet/drongo/address/AddressTest.java#L12
        let cases: [(&str, BitcoinAddressType, &str, bool); 12] = [
            (
                "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
                BitcoinAddressType::WitnessV0PubkeyHash,
                "751E76E8199196D454941C45D1B3A323F1433BD6",
                false,
            ),
            (
                "bc1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3qccfmv3",
                BitcoinAddressType::WitnessV0ScriptHash,
                "1863143C14C5166804BD19203356DA136C985678CD4D27A1B8C6329604903262",
                false,
            ),
            (
                "19Sp9dLinHy3dKo2Xxj53ouuZWAoVGGhg8",
                BitcoinAddressType::PubkeyHash,
                "5CA2C35A3E6C0816E0B7628E2786ED404CA6DE86",
                false,
            ),
            (
                "34jnjFM4SbaB7Q8aMtNDG849RQ1gUYgpgo",
                BitcoinAddressType::ScriptHash,
                "216E9C5E38E5B0A9E7E3B0107F7BEB3F42426417",
                false,
            ),
            (
                "tb1qawkzyj2l5yck5jq4wyhkc4837x088580y9uyk8",
                BitcoinAddressType::WitnessV0PubkeyHash,
                "EBAC22495FA1316A4815712F6C54F1F19E73D0EF",
                true,
            ),
            (
                "tb1q8kdkthp5a6vfrdas84efkpv25ul3s9wpzc755cra8av48xq4a7wsjcsdma",
                BitcoinAddressType::WitnessV0ScriptHash,
                "3D9B65DC34EE9891B7B03D729B058AA73F1815C1163D4A607D3F59539815EF9D",
                true,
            ),
            (
                "mng6R5oLWBBo8iFWU9Mx4zFy5pWhrWMeW2",
                BitcoinAddressType::PubkeyHash,
                "4E836743C76D796ECBEB4B24F41A6EC950B84BDE",
                true,
            ),
            (
                "n1S1rnnZm3RdW9iuAF6Hjk3gLZWGc59zDi",
                BitcoinAddressType::PubkeyHash,
                "DA73694A73FE98752FA9CD52AC6E4EC40D6386FC",
                true,
            ),
            (
                "2NCZUtUt6gzXyBiPEQi5yQyrgR6f6F6Ki6A",
                BitcoinAddressType::ScriptHash,
                "D3DE50A7F247252146D43FDFED2F4A1C4376FD57",
                true,
            ),
            // No segnet support (تعليق الأصل؛ نفس العنوان السابق)
            (
                "2NCZUtUt6gzXyBiPEQi5yQyrgR6f6F6Ki6A",
                BitcoinAddressType::ScriptHash,
                "D3DE50A7F247252146D43FDFED2F4A1C4376FD57",
                true,
            ),
            (
                "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0",
                BitcoinAddressType::WitnessV1Taproot,
                "79BE667EF9DCBBAC55A06295CE870B07029BFCDB2DCE28D959F2815B16F81798",
                false,
            ),
            (
                "tb1pqqqqp399et2xygdj5xreqhjjvcmzhxw4aywxecjdzew6hylgvsesf3hn0c",
                BitcoinAddressType::WitnessV1Taproot,
                "000000C4A5CAD46221B2A187905E5266362B99D5E91C6CE24D165DAB93E86433",
                true,
            ),
        ];
        for (address, address_type, pubkey_hash_hex, testnet) in cases {
            let decoded = decode_bitcoin_address(address).expect(address);
            assert_eq!(decoded.address_type, address_type, "{address}");
            assert_eq!(
                hex_upper(&decoded.pubkey_hash),
                pubkey_hash_hex,
                "{address}"
            );
            assert_eq!(decoded.testnet, testnet, "{address}");
        }
    }

    // DecodeBitcoinAddress_BitcoinCoreTestVectors في الأصل:
    // متجهات bitcoin-core مغطاة فعليًا في
    // BitcoinSerializer.AddressToScriptPubkey_BitcoinCoreTestVectors
    // (غير مترجم بعد) وSUCCEED وحده هناك؛ لا حالة هنا.

    // DecodeBitcoinAddress في الأصل.
    #[test]
    fn decode_bitcoin_address_cases() {
        let decoded =
            decode_bitcoin_address("tb1q36yalctnxxznp7znt0cdlvsx4y7vs2nquwvjw8").expect("decoded");
        assert_eq!(
            hex_upper(&decoded.pubkey_hash),
            "8E89DFE173318530F8535BF0DFB206A93CC82A60"
        );
        assert!(decoded.testnet);
        assert_eq!(
            decoded.address_type,
            BitcoinAddressType::WitnessV0PubkeyHash
        );

        let decoded = decode_bitcoin_address(
            "bc1qc7slrfxkknqcq2jevvvkdgvrt8080852dfjewde450xdlk4ugp7szw5tk9",
        )
        .expect("decoded");
        assert_eq!(
            hex_upper(&decoded.pubkey_hash),
            "C7A1F1A4D6B4C1802A59631966A18359DE779E8A6A65973735A3CCDFDABC407D"
        );
        assert!(!decoded.testnet);
        assert_eq!(
            decoded.address_type,
            BitcoinAddressType::WitnessV0ScriptHash
        );

        // Unknown witness version.
        assert!(decode_bitcoin_address("tb18gg6x4mkdqy9l7pn8mq523l7ur3uzrh4ydcgzuf").is_none());
        // Invalid size for witness v0.
        assert!(decode_bitcoin_address("bc1qgg6x4mkdqy9l7pn8mq523l7ur3uzrhsvmsnvu").is_none());
    }

    // PubkeyToSegwitAddress في الأصل: المدخل هنا hash جاهز
    // 20 بايتًا فيعامله الأصل كمفتاح ويعيد Hash160 عليه.
    #[test]
    fn pubkey_to_segwit_address_cases() {
        let pubkey = from_hex_unprefixed_or_prefixed("8E89DFE173318530F8535BF0DFB206A93CC82A60")
            .expect("hex");
        assert_eq!(
            pubkey_to_segwit_address(&pubkey, false),
            "bc1qgg6x4mkdqy9l7pn8mq523l7ur3uzrh4ylkdfdz"
        );
        assert_eq!(
            pubkey_to_segwit_address(&pubkey, true),
            "tb1qgg6x4mkdqy9l7pn8mq523l7ur3uzrh4y4sk6k3"
        );
    }

    // ApplyFeeRate في الأصل.
    #[test]
    fn apply_fee_rate_cases() {
        assert_eq!(apply_fee_rate(0.0, 0), 0);
        assert_eq!(apply_fee_rate(23.123, 141), 3261);
    }
}
