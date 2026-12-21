// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! عنوان Filecoin — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان: `components/brave_wallet/common/fil_address.h`
//! و`fil_address.cc`، مع تعداد `FilecoinAddressProtocol`
//! وثابتي الشبكة من `common/brave_wallet.mojom` بقيمهما،
//! وباختبارات `fil_address_unittest.cc` منعكسة حالة بحالة
//! أسفل الملف. محلي بحت: ترميز/فك عنوان ومجموع تحقق
//! Blake2b، لا وجهة شبكية ولا مفتاح خاص.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `components/base32/base32.h` (Chromium خارج اللقطة):
//!   مقابلها هنا Base32 القياسي RFC 4648 بأبجدية
//!   `A-Z2-7`، ترميز بلا حشو كما سياسة الأصل
//!   `OMIT_PADDING`، وفك يرجع فارغًا عند حرف خارج
//!   الأبجدية (إشارة فشل واجهة الأصل نفسها)؛ بتات
//!   متبقية دون بايت في آخر الفك تُهمل، و`IsValidAddress`
//!   بإعادة الترميز والمقارنة يحسم اللاقانوني كما الأصل.
//! - `Blake2bHash<T>` من [`crate::hash_utils`] المترجمة.
//! - `NOTREACHED` في `FromPayload` لبروتوكول خارج
//!   التعداد: التعداد هنا لا يحمل قيمة غريبة أصلًا،
//!   و`FromBytes` ببايت بروتوكول خارج {1,3,4} يرجع
//!   عنوانًا فارغًا typed قبل بلوغ الإيقاف (نمط بوابات
//!   المشروع) بدل إيقاف العملية — انحراف حدّي مسجل.
//! - `DCHECK(IsValidNetwork)` في المنشئ الخاص:
//!   `debug_assert!` كما الأصل (بند 19).
//! - نصوص الأصل بايتات `std::string`؛ الفك هنا على
//!   بايتات النص و`ToUpperASCII` ASCII فقط، فغير ASCII
//!   يفشل في Base32 ويرجع فارغًا كما مسار الأصل.

use crate::eth_address::EthAddress;
use crate::hash_utils::blake2b_hash_array;

/// يقابل `mojom::kFilecoinTestnet`.
pub const K_FILECOIN_TESTNET: &str = "t";
/// يقابل `mojom::kFilecoinMainnet`.
pub const K_FILECOIN_MAINNET: &str = "f";

/// يقابل `mojom::FilecoinAddressProtocol` بقيم الـmojom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum FilecoinAddressProtocol {
    /// Represents the address SECP256K1 protocol (تعليق الأصل).
    Secp256k1 = 1,
    /// Represents the address BLS protocol (تعليق الأصل).
    Bls = 3,
    Delegated = 4,
}

const K_CHECKSUM_SIZE: usize = 4;
const K_HASH_LENGTH_SECP256K: usize = 20;
const K_ADDRESS_SIZE_SECP256K: usize = 41;
const K_PUBLIC_KEY_SIZE_BLS: usize = 48;
const K_ADDRESS_SIZE_BLS: usize = 86;
// Only f410 is supported (تعليق الأصل).
const K_ADDRESS_SIZE_DELEGATED_F410: usize = 44;
const K_PAYLOAD_SIZE_DELEGATED_F410: usize = 20;

fn is_valid_network(network: &str) -> bool {
    network == K_FILECOIN_TESTNET || network == K_FILECOIN_MAINNET
}

fn to_protocol(input: u8) -> Option<FilecoinAddressProtocol> {
    if i32::from(input) - i32::from(b'0') == FilecoinAddressProtocol::Bls as i32 {
        Some(FilecoinAddressProtocol::Bls)
    } else if i32::from(input) - i32::from(b'0') == FilecoinAddressProtocol::Secp256k1 as i32 {
        Some(FilecoinAddressProtocol::Secp256k1)
    } else if i32::from(input) - i32::from(b'0') == FilecoinAddressProtocol::Delegated as i32 {
        Some(FilecoinAddressProtocol::Delegated)
    } else {
        None
    }
}

/// أبجدية Base32 في RFC 4648 كما `components/base32`.
const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// يقابل `base32::Base32Encode(OMIT_PADDING)`.
fn base32_encode_omit_padding(data: &[u8]) -> String {
    let mut result = String::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in data {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            result.push(BASE32_ALPHABET[((buffer >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        result.push(BASE32_ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize] as char);
    }
    result
}

/// يقابل `base32::Base32Decode`: فارغ عند حرف خارج
/// الأبجدية (انظر حدود الربط أعلى الملف).
fn base32_decode(input: &[u8]) -> Vec<u8> {
    let mut result = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in input {
        let Some(value) = BASE32_ALPHABET.iter().position(|&c| c == byte) else {
            return Vec::new();
        };
        buffer = (buffer << 5) | value as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            result.push((buffer >> bits) as u8);
        }
    }
    result
}

/// يقابل `FilAddress`. الافتراضي كما مهيئات أعضاء الأصل:
/// بروتوكول SECP256K1 وشبكة testnet وبايتات فارغة.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilAddress {
    protocol: FilecoinAddressProtocol,
    network: String,
    bytes: Vec<u8>,
}

impl Default for FilAddress {
    fn default() -> Self {
        Self {
            protocol: FilecoinAddressProtocol::Secp256k1,
            network: K_FILECOIN_TESTNET.to_string(),
            bytes: Vec::new(),
        }
    }
}

impl FilAddress {
    fn new(bytes: &[u8], protocol: FilecoinAddressProtocol, network: &str) -> Self {
        debug_assert!(is_valid_network(network));
        Self {
            protocol,
            network: network.to_string(),
            bytes: bytes.to_vec(),
        }
    }

    /// يقابل `GetProtocolFromAddress`: لاحظ أن الأصل لا
    /// يعرف هنا إلا `1` و`3`، فالمفوَّض `4` يرجع `None`
    /// كما اختباره حرفيًا.
    pub fn get_protocol_from_address(address: &str) -> Option<FilecoinAddressProtocol> {
        if address.len() < 2 {
            return None;
        }
        let protocol_symbol = address.as_bytes()[1];
        match protocol_symbol {
            b'1' => Some(FilecoinAddressProtocol::Secp256k1),
            b'3' => Some(FilecoinAddressProtocol::Bls),
            _ => None,
        }
    }

    /// يقابل `FromAddress` بجدول الأصل في تعليقه:
    /// شبكة | بروتوكول | payload | مجموع تحقق، وللمفوَّض
    /// شبكة | `4` | `10` | `f` | payload | مجموع تحقق.
    pub fn from_address(address: &str) -> Self {
        if address.len() != K_ADDRESS_SIZE_BLS
            && address.len() != K_ADDRESS_SIZE_SECP256K
            && address.len() != K_ADDRESS_SIZE_DELEGATED_F410
        {
            return Self::default();
        }

        let Some(protocol) = to_protocol(address.as_bytes()[1]) else {
            return Self::default();
        };

        let network = &address[..1];
        if !is_valid_network(network) {
            return Self::default();
        }

        let payload_part: &[u8] = if protocol == FilecoinAddressProtocol::Delegated {
            if &address.as_bytes()[2..5] != b"10f" {
                return Self::default();
            }
            &address.as_bytes()[5..]
        } else {
            &address.as_bytes()[2..]
        };
        // `ToUpperASCII` قبل الفك كما الأصل.
        let upper: Vec<u8> = payload_part.iter().map(u8::to_ascii_uppercase).collect();
        let mut payload_decoded = base32_decode(&upper);

        if payload_decoded.len() < K_CHECKSUM_SIZE {
            return Self::default();
        }

        payload_decoded.truncate(payload_decoded.len() - K_CHECKSUM_SIZE);
        Self::from_payload(&payload_decoded, protocol, network)
    }

    /// يقابل `FromBytes`: أول بايت هو البروتوكول.
    pub fn from_bytes(chain_id: &str, bytes: &[u8]) -> Self {
        if !is_valid_network(chain_id) {
            return Self::default();
        }
        if bytes.is_empty() {
            return Self::default();
        }
        // صبّ الأصل إلى التعداد؛ الغريب هنا فارغ typed
        // قبل `NOTREACHED` (انظر حدود الربط).
        let protocol = match bytes[0] {
            1 => FilecoinAddressProtocol::Secp256k1,
            3 => FilecoinAddressProtocol::Bls,
            4 => FilecoinAddressProtocol::Delegated,
            _ => return Self::default(),
        };

        Self::from_payload(&bytes[1..], protocol, chain_id)
    }

    /// يقابل `FromUncompressedPublicKey`: SECP256K1 فقط،
    /// وpayload هو Blake2b-160 للمفتاح غير المضغوط.
    pub fn from_uncompressed_public_key(
        uncompressed_public_key: &[u8],
        protocol: FilecoinAddressProtocol,
        network: &str,
    ) -> Self {
        if protocol != FilecoinAddressProtocol::Secp256k1 {
            return Self::default();
        }
        if uncompressed_public_key.is_empty() {
            return Self::default();
        }
        Self::from_payload(
            &blake2b_hash_array::<K_HASH_LENGTH_SECP256K>(&[uncompressed_public_key], None),
            protocol,
            network,
        )
    }

    /// يقابل `FromFEVMAddress`.
    pub fn from_fevm_address(is_mainnet: bool, fevm_address: &EthAddress) -> Self {
        let mut payload = fevm_address.bytes().to_vec();
        payload.extend_from_slice(&blake2b_hash_array::<K_CHECKSUM_SIZE>(
            &[&[4, 10], fevm_address.bytes()],
            None,
        ));

        let encoded = base32_encode_omit_padding(&payload).to_ascii_lowercase();
        Self::from_address(&format!(
            "{}{}",
            if is_mainnet { "f410f" } else { "t410f" },
            encoded
        ))
    }

    /// يقابل `FromPayload` بأحجام payload لكل بروتوكول.
    pub fn from_payload(payload: &[u8], protocol: FilecoinAddressProtocol, network: &str) -> Self {
        if !is_valid_network(network) {
            return Self::default();
        }
        match protocol {
            FilecoinAddressProtocol::Secp256k1 => {
                if payload.len() != K_HASH_LENGTH_SECP256K {
                    return Self::default();
                }
            }
            FilecoinAddressProtocol::Bls => {
                if payload.len() != K_PUBLIC_KEY_SIZE_BLS {
                    return Self::default();
                }
            }
            FilecoinAddressProtocol::Delegated => {
                if payload.len() != K_PAYLOAD_SIZE_DELEGATED_F410 {
                    return Self::default();
                }
            }
        }
        Self::new(payload, protocol, network)
    }

    /// يقابل `IsValidAddress`: إعادة ترميز ومقارنة حرفية.
    pub fn is_valid_address(input: &str) -> bool {
        !input.is_empty() && Self::from_address(input).encode_as_string() == input
    }

    /// يقابل `IsEmpty`.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// يقابل `protocol()`.
    pub fn protocol(&self) -> FilecoinAddressProtocol {
        self.protocol
    }

    /// يقابل `network()`.
    pub fn network(&self) -> &str {
        &self.network
    }

    /// يقابل `EncodeAsString`: مجموع التحقق Blake2b-4
    /// على البروتوكول (و`0x0A` للمفوَّض) ثم payload،
    /// والكل Base32 صغير الأحرف بلا حشو.
    pub fn encode_as_string(&self) -> String {
        if self.bytes.is_empty() {
            return String::new();
        }

        let mut checksum_payload = vec![self.protocol as u8];
        if self.protocol == FilecoinAddressProtocol::Delegated {
            checksum_payload.push(0x0a /* Agent id is 10 */);
        }
        checksum_payload.extend_from_slice(&self.bytes);

        let mut payload_hash = self.bytes.clone();
        payload_hash.extend_from_slice(&blake2b_hash_array::<K_CHECKSUM_SIZE>(
            &[&checksum_payload],
            None,
        ));

        let encoded_output = base32_encode_omit_padding(&payload_hash).to_ascii_lowercase();
        if self.protocol == FilecoinAddressProtocol::Delegated {
            format!(
                "{}{}10f{}",
                self.network, self.protocol as i32, encoded_output
            )
        } else {
            format!("{}{}{}", self.network, self.protocol as i32, encoded_output)
        }
    }

    /// يقابل `GetBytes`: بايت البروتوكول ثم payload.
    pub fn get_bytes(&self) -> Vec<u8> {
        let mut result = vec![self.protocol as u8];
        result.extend_from_slice(&self.bytes);
        result
    }

    /// يقابل `GetBytesForCbor`: وللمفوَّض بايت `0x0a`
    /// بعد البروتوكول.
    pub fn get_bytes_for_cbor(&self) -> Vec<u8> {
        let mut result = vec![self.protocol as u8];
        if self.protocol == FilecoinAddressProtocol::Delegated {
            result.push(0x0a);
        }
        result.extend_from_slice(&self.bytes);
        result
    }

    /// يقابل `IsMainNet`.
    pub fn is_main_net(&self) -> bool {
        self.network == K_FILECOIN_MAINNET
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_utils::{prefixed_hex_string_to_bytes, to_hex_bytes};

    fn hex_bytes(hex: &str) -> Vec<u8> {
        prefixed_hex_string_to_bytes(format!("0x{hex}").as_bytes()).expect("hex")
    }

    /// يقابل `ValidatePayload` في اختبار الأصل.
    fn validate_payload(
        payload_hex: &str,
        protocol: FilecoinAddressProtocol,
        network: &str,
        expected_address: &str,
    ) -> bool {
        let payload = hex_bytes(payload_hex);
        let address = FilAddress::from_payload(&payload, protocol, network);
        assert!(!address.is_empty());
        assert_eq!(address.encode_as_string(), expected_address);
        FilAddress::is_valid_address(&address.encode_as_string())
    }

    const BLS_ADDRESS: &str =
        "t3wv3u6pmfi3j6pf3fhjkch372pkyg2tgtlb3jpu3eo6mnt7ttsft6x2xr54ct7fl2oz4o4tpa4mvigcrayh4a";
    const BLS_PAYLOAD_HEX: &str = "B5774F3D8546D3E797653A5423EFFA7AB06D4CD3587697D3647798D9FE739167EBEAF1EF053F957A7678EE4DE0E32A83";

    /// يعكس `TEST(FilAddressUnitTest, From)`.
    #[test]
    fn from_address_matches_upstream() {
        for (address, protocol) in [
            (
                "t1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
                FilecoinAddressProtocol::Secp256k1,
            ),
            (
                "f1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
                FilecoinAddressProtocol::Secp256k1,
            ),
            (BLS_ADDRESS, FilecoinAddressProtocol::Bls),
            (
                "f3wv3u6pmfi3j6pf3fhjkch372pkyg2tgtlb3jpu3eo6mnt7ttsft6x2xr54ct7fl2oz4o4tpa4mvigcrayh4a",
                FilecoinAddressProtocol::Bls,
            ),
            (
                "f410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y",
                FilecoinAddressProtocol::Delegated,
            ),
            (
                "t410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y",
                FilecoinAddressProtocol::Delegated,
            ),
        ] {
            let fil_address = FilAddress::from_address(address);
            assert_eq!(fil_address.encode_as_string(), address);
            assert!(!fil_address.is_empty());
            assert_eq!(fil_address.protocol(), protocol);
        }

        let address = "t3yaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaby2smx7a";
        assert_eq!(
            FilAddress::from_address(address).encode_as_string(),
            address
        );

        // wrong size for SECP256K1 account / BLS account /
        // broken key / wrong delegated agent (تعليقات الأصل).
        for address in [
            "f1wv3u6pmfi3j6pf3fhjkch372pkyg2tgtlb3jpu3eo6mnt7ttsft6x2xr54ct7fl2oz4o4tpa4mvigcrayh4a",
            "t3h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
            "t1h3n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
            "f420frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y",
        ] {
            assert_ne!(FilAddress::from_address(address).encode_as_string(), address);
        }

        assert_eq!(FilAddress::from_address("").encode_as_string(), "");
        assert!(FilAddress::from_address("").is_empty());
    }

    /// يعكس `TEST(FilAddressUnitTest, IsValidAddress)`.
    #[test]
    fn is_valid_address_matches_upstream() {
        for address in [
            "t1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
            BLS_ADDRESS,
            "f1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
            "t3yaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaby2smx7a",
            "f410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y",
            "t410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y",
        ] {
            assert!(FilAddress::is_valid_address(address), "{address}");
        }
        for address in [
            "f1wv3u6pmfi3j6pf3fhjkch372pkyg2tgtlb3jpu3eo6mnt7ttsft6x2xr54ct7fl2oz4o4tpa4mvigcrayh4a",
            "t3h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
            "t1h3n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
            "",
            "f420frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y",
        ] {
            assert!(!FilAddress::is_valid_address(address), "{address}");
        }
    }

    /// يعكس `TEST(FilAddressUnitTest, FromPayload)`.
    #[test]
    fn from_payload_matches_upstream() {
        assert!(validate_payload(
            "3F666D84EFEC7BEA64C90135BFEF2D9A3D834380",
            FilecoinAddressProtocol::Secp256k1,
            K_FILECOIN_TESTNET,
            "t1h5tg3bhp5r56uzgjae2373znti6ygq4agkx4hzq",
        ));
        assert!(validate_payload(
            "3F666D84EFEC7BEA64C90135BFEF2D9A3D834380",
            FilecoinAddressProtocol::Secp256k1,
            K_FILECOIN_MAINNET,
            "f1h5tg3bhp5r56uzgjae2373znti6ygq4agkx4hzq",
        ));
        assert!(validate_payload(
            BLS_PAYLOAD_HEX,
            FilecoinAddressProtocol::Bls,
            K_FILECOIN_TESTNET,
            BLS_ADDRESS,
        ));
        assert!(validate_payload(
            BLS_PAYLOAD_HEX,
            FilecoinAddressProtocol::Bls,
            K_FILECOIN_MAINNET,
            "f3wv3u6pmfi3j6pf3fhjkch372pkyg2tgtlb3jpu3eo6mnt7ttsft6x2xr54ct7fl2oz4o4tpa4mvigcrayh4a",
        ));
        assert!(validate_payload(
            "8C60A3A9530DDD22F44C0B9C219E55E693335B51",
            FilecoinAddressProtocol::Delegated,
            K_FILECOIN_MAINNET,
            "f410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y",
        ));

        for (protocol, network) in [
            (FilecoinAddressProtocol::Secp256k1, K_FILECOIN_TESTNET),
            (FilecoinAddressProtocol::Secp256k1, K_FILECOIN_MAINNET),
            (FilecoinAddressProtocol::Bls, K_FILECOIN_MAINNET),
            (FilecoinAddressProtocol::Bls, K_FILECOIN_TESTNET),
        ] {
            let empty_address = FilAddress::from_payload(&[], protocol, network);
            assert_eq!(empty_address.encode_as_string(), "");
            assert!(empty_address.is_empty());
        }

        // wrong key/protocol pair bls / secp / delegated.
        let public_bls_key = hex_bytes(BLS_PAYLOAD_HEX);
        let public_secp_key = hex_bytes("3F666D84EFEC7BEA64C90135BFEF2D9A3D834380");
        for (payload, protocol) in [
            (&public_bls_key, FilecoinAddressProtocol::Secp256k1),
            (&public_secp_key, FilecoinAddressProtocol::Bls),
            (&public_bls_key, FilecoinAddressProtocol::Delegated),
        ] {
            let empty_address = FilAddress::from_payload(payload, protocol, K_FILECOIN_TESTNET);
            assert_eq!(empty_address.encode_as_string(), "");
            assert!(empty_address.is_empty());
        }

        let short_payload = &public_secp_key[..19];
        assert_eq!(short_payload.len(), 19);
        let empty_address = FilAddress::from_payload(
            short_payload,
            FilecoinAddressProtocol::Delegated,
            K_FILECOIN_MAINNET,
        );
        assert!(empty_address.is_empty());

        let mut long_payload = public_secp_key.clone();
        long_payload.push(0);
        assert_eq!(long_payload.len(), 21);
        let empty_address = FilAddress::from_payload(
            &long_payload,
            FilecoinAddressProtocol::Delegated,
            K_FILECOIN_MAINNET,
        );
        assert!(empty_address.is_empty());
    }

    /// يعكس `TEST(FilAddressUnitTest, FromUncompressedPublicKey)`.
    #[test]
    fn from_uncompressed_public_key_matches_upstream() {
        let public_secp_key = hex_bytes(
            "04E11EE1369349B470BD324C27F2BE177929B258B1B1302E15E6D0A0DCD4BB7C9219405BB1B40835A4249D28CD6B98F649034A7D5A5E8F1C9A0F557C532BE08EAA",
        );
        assert_eq!(
            FilAddress::from_uncompressed_public_key(
                &public_secp_key,
                FilecoinAddressProtocol::Secp256k1,
                K_FILECOIN_TESTNET,
            )
            .encode_as_string(),
            "t1lqarsh4nkg545ilaoqdsbtj4uofplt6sto26ziy"
        );
        assert_eq!(
            FilAddress::from_uncompressed_public_key(
                &public_secp_key,
                FilecoinAddressProtocol::Secp256k1,
                K_FILECOIN_MAINNET,
            )
            .encode_as_string(),
            "f1lqarsh4nkg545ilaoqdsbtj4uofplt6sto26ziy"
        );
        let empty = FilAddress::from_uncompressed_public_key(
            &public_secp_key,
            FilecoinAddressProtocol::Bls,
            K_FILECOIN_TESTNET,
        );
        assert_eq!(empty.encode_as_string(), "");
        assert!(empty.is_empty());
        let empty = FilAddress::from_uncompressed_public_key(
            &[],
            FilecoinAddressProtocol::Secp256k1,
            K_FILECOIN_TESTNET,
        );
        assert_eq!(empty.encode_as_string(), "");
        assert!(empty.is_empty());
    }

    /// يعكس `TEST(FilAddressUnitTest, Comparison)`.
    #[test]
    fn comparison_matches_upstream() {
        assert_eq!(
            FilAddress::from_address("t1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q"),
            FilAddress::from_address("t1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q")
        );
        for (left, right) in [
            (
                "t1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
                "f1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
            ),
            (
                "t1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
                "t3h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q",
            ),
            ("t1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q", BLS_ADDRESS),
            (
                "t1wv3u6pmfi3j6pf3fhjkch372pkyg2tgtlb3jpu3eo6mnt7ttsft6x2xr54ct7fl2oz4o4tpa4mvigcrayh4a",
                BLS_ADDRESS,
            ),
            (
                "f3wv3u6pmfi3j6pf3fhjkch372pkyg2tgtlb3jpu3eo6mnt7ttsft6x2xr54ct7fl2oz4o4tpa4mvigcrayh4a",
                BLS_ADDRESS,
            ),
        ] {
            assert_ne!(
                FilAddress::from_address(left),
                FilAddress::from_address(right)
            );
        }
        assert_eq!(
            FilAddress::from_address(BLS_ADDRESS),
            FilAddress::from_address(BLS_ADDRESS)
        );
        assert_eq!(
            FilAddress::from_address("f410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y"),
            FilAddress::from_address("f410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y")
        );
    }

    /// يعكس `TEST(FilAddressUnitTest, GetBytes)` و
    /// `GetBytesForCbor` و`FromBytes` و`ConvertFEVMtoFVM`
    /// و`GetProtocolFromAddress`.
    #[test]
    fn bytes_and_protocol_matches_upstream() {
        let fil_address = FilAddress::from_address(BLS_ADDRESS);
        assert_eq!(
            to_hex_bytes(&fil_address.get_bytes()),
            format!("0x03{}", BLS_PAYLOAD_HEX.to_ascii_lowercase())
        );
        assert!(validate_payload(
            BLS_PAYLOAD_HEX,
            FilecoinAddressProtocol::Bls,
            K_FILECOIN_TESTNET,
            BLS_ADDRESS,
        ));

        assert_eq!(
            to_hex_bytes(
                &FilAddress::from_address("t1h5tg3bhp5r56uzgjae2373znti6ygq4agkx4hzq")
                    .get_bytes_for_cbor()
            ),
            "0x013f666d84efec7bea64c90135bfef2d9a3d834380"
        );
        assert_eq!(
            to_hex_bytes(&fil_address.get_bytes_for_cbor()),
            format!("0x03{}", BLS_PAYLOAD_HEX.to_ascii_lowercase())
        );
        assert_eq!(
            to_hex_bytes(
                &FilAddress::from_address("t410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y")
                    .get_bytes_for_cbor()
            ),
            "0x040a8c60a3a9530ddd22f44c0b9c219e55e693335b51"
        );

        assert_eq!(
            fil_address,
            FilAddress::from_bytes(
                K_FILECOIN_TESTNET,
                &hex_bytes(&format!("03{BLS_PAYLOAD_HEX}")),
            )
        );
        assert_eq!(
            FilAddress::from_address(
                "f3wv3u6pmfi3j6pf3fhjkch372pkyg2tgtlb3jpu3eo6mnt7ttsft6x2xr54ct7fl2oz4o4tpa4mvigcrayh4a"
            ),
            FilAddress::from_bytes(
                K_FILECOIN_MAINNET,
                &hex_bytes(&format!("03{BLS_PAYLOAD_HEX}")),
            )
        );
        assert_eq!(
            FilAddress::from_address("t1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q"),
            FilAddress::from_bytes(
                K_FILECOIN_TESTNET,
                &hex_bytes("013f1bf8bce258596c244ff262345965152c18baf8"),
            )
        );

        let fevm = EthAddress::from_0x_hex("0x8C60a3A9530dDD22F44C0B9c219E55E693335b51")
            .expect("eth address");
        assert_eq!(
            "f410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y",
            FilAddress::from_fevm_address(true, &fevm).encode_as_string()
        );
        assert_eq!(
            "t410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y",
            FilAddress::from_fevm_address(false, &fevm).encode_as_string()
        );

        assert_eq!(
            Some(FilecoinAddressProtocol::Bls),
            FilAddress::get_protocol_from_address(BLS_ADDRESS)
        );
        assert_eq!(
            Some(FilecoinAddressProtocol::Secp256k1),
            FilAddress::get_protocol_from_address("t1h5tg3bhp5r56uzgjae2373znti6ygq4agkx4hzq")
        );
        assert_eq!(
            None,
            FilAddress::get_protocol_from_address("t410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y")
        );
    }
}
