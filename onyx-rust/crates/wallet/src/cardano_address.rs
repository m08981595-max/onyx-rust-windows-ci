// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! عنوان Cardano (CIP-0019) — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_wallet/common/cardano_address.h`
//! - `components/brave_wallet/common/cardano_address.cc`
//! - `validate_byron_address` من
//!   `components/brave_wallet/common/lib.rs` (Rust الأصل
//!   نفسه خلف جسر cxx؛ نُقل منطقها كما هو).
//!
//! باختبارات `cardano_address_unittest.cc` منعكسة أسفل
//! الملف (متجهات CIP-19 العشرون Shelly ومتجها Byron
//! وحالات الإدخال الفاسد). محلي بحت: فك/ترميز عنوان
//! فقط، لا إرسال ولا رصيد ولا وجهة RPC ولا مفتاح.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - مكتبتا الأصل `ciborium` (فك CBOR) و`crc32fast`
//!   خارج اللقطة وبلا اعتماديات في هذا الكريت؛ مفكك
//!   CBOR الأدنى وCRC32-IEEE القياسيان مكتوبان هنا
//!   بسلوك `validate_byron_address_impl` الظاهر نفسه:
//!   قبول ما يقبله ورفض ما يرفضه في بنية Byron، بلا
//!   ادعاء مطابقة `ciborium` في CBOR عام خارجها (أنواع
//!   لا تظهر في البنية تُرفض هنا كما تُرفض هناك بفشل
//!   المطابقة، وفائض بايتات بعد القيمة يرفضه
//!   `from_reader` هناك ويُرفض هنا صراحة).
//! - `CHECK(!IsByronAddress())` في `GetNetworkTag`/
//!   `GetHrp` إيقاف فوري كما الأصل (بند 19)؛ لا يُستدعى
//!   من مسار عام إلا بعد فحص Byron كما الأصل.

use crate::bech32::{self, Encoding};
use crate::encoding_utils::{base58_decode, base58_encode};

pub const K_CARDANO_KEY_HASH_LENGTH: u32 = 28;

// https://cips.cardano.org/cip/CIP-0019#shelley-addresses
const K_MAINNET_HRP: &str = "addr";
const K_TESTNET_HRP: &str = "addr_test";
const K_STAKE_MAINNET_HRP: &str = "stake";
const K_STAKE_TESTNET_HRP: &str = "stake_test";
const K_BYRON_ADDRESS_SIZE_LIMIT: i32 = 128;

/// يقابل `CardanoAddress::AddressType` بقيمه كما هي.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum AddressType {
    PaymentKeyHashStakeKeyHash = 0b0000,
    ScriptHashStakeKeyHash = 0b0001,
    PaymentKeyHashScriptHash = 0b0010,
    ScriptHashScriptHash = 0b0011,
    PaymentKeyHashPointer = 0b0100,
    ScriptHashPointer = 0b0101,
    PaymentKeyHashNoDelegation = 0b0110,
    ScriptHashNoDelegation = 0b0111,
    NoPaymentStakeHash = 0b1110,
    NoPaymentScriptHash = 0b1111,
    ByronAddress = 0b1000,
}

impl AddressType {
    fn from_header_nibble(value: u8) -> Option<Self> {
        Some(match value {
            0b0000 => Self::PaymentKeyHashStakeKeyHash,
            0b0001 => Self::ScriptHashStakeKeyHash,
            0b0010 => Self::PaymentKeyHashScriptHash,
            0b0011 => Self::ScriptHashScriptHash,
            0b0100 => Self::PaymentKeyHashPointer,
            0b0101 => Self::ScriptHashPointer,
            0b0110 => Self::PaymentKeyHashNoDelegation,
            0b0111 => Self::ScriptHashNoDelegation,
            0b1110 => Self::NoPaymentStakeHash,
            0b1111 => Self::NoPaymentScriptHash,
            0b1000 => Self::ByronAddress,
            _ => return None,
        })
    }
}

/// يقابل `CardanoAddress::NetworkTag` بقيمه كما هي.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum NetworkTag {
    Testnets = 0b0000,
    Mainnet = 0b0001,
}

fn make_header_byte(address_type: AddressType, network_tag: NetworkTag) -> u8 {
    (address_type as u8) << 4 | (network_tag as u8)
}

fn get_network_tag_from_header_byte(header: u8) -> Option<NetworkTag> {
    match header & 0b0000_1111 {
        0b0000 => Some(NetworkTag::Testnets),
        0b0001 => Some(NetworkTag::Mainnet),
        _ => None,
    }
}

fn get_address_type_from_header_byte(header: u8) -> Option<AddressType> {
    AddressType::from_header_nibble(header >> 4)
}

fn is_payment_and_delegation_address_type(address_type: AddressType) -> bool {
    matches!(
        address_type,
        AddressType::PaymentKeyHashStakeKeyHash
            | AddressType::ScriptHashStakeKeyHash
            | AddressType::PaymentKeyHashScriptHash
            | AddressType::ScriptHashScriptHash
    )
}

fn is_payment_and_pointer_address_type(address_type: AddressType) -> bool {
    matches!(
        address_type,
        AddressType::PaymentKeyHashPointer | AddressType::ScriptHashPointer
    )
}

fn is_payment_only_address_type(address_type: AddressType) -> bool {
    matches!(
        address_type,
        AddressType::PaymentKeyHashNoDelegation | AddressType::ScriptHashNoDelegation
    )
}

fn is_delegation_only_address_type(address_type: AddressType) -> bool {
    matches!(
        address_type,
        AddressType::NoPaymentStakeHash | AddressType::NoPaymentScriptHash
    )
}

fn validate_shelly_payload_size(address_type: AddressType, payload: &[u8]) -> bool {
    if is_payment_and_delegation_address_type(address_type) {
        return payload.len() == 2 * K_CARDANO_KEY_HASH_LENGTH as usize;
    }

    if is_payment_only_address_type(address_type) || is_delegation_only_address_type(address_type) {
        return payload.len() == K_CARDANO_KEY_HASH_LENGTH as usize;
    }

    if is_payment_and_pointer_address_type(address_type) {
        // Pointer part has varying length.
        return payload.len() > K_CARDANO_KEY_HASH_LENGTH as usize;
    }

    false
}

/// Cardano address wrapper based on
/// https://cips.cardano.org/cip/CIP-0019
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CardanoAddress {
    bytes: Vec<u8>,
}

impl CardanoAddress {
    fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    /// Create CardanoAddress from string. Supports Shelly
    /// and Byron style addresses.
    pub fn from_string(sv: &str) -> Option<Self> {
        let Some(decoded) = bech32::decode(sv) else {
            // Try to decode as a Byron address.
            let byron_address = base58_decode(sv, K_BYRON_ADDRESS_SIZE_LIMIT, false)?;
            let address = Self::from_cbor_bytes(&byron_address);
            if let Some(address) = &address {
                if !address.is_byron_address() {
                    return None;
                }
            }
            return address;
        };

        if decoded.encoding != Encoding::Bech32 {
            return None;
        }

        let address = Self::from_cbor_bytes(&decoded.data)?;

        if address.is_byron_address() {
            return None;
        }

        if address.get_hrp() != decoded.hrp {
            return None;
        }

        Some(address)
    }

    /// Create Shelly style address.
    pub fn from_shelly_payload(
        address_type: AddressType,
        network_tag: NetworkTag,
        payload: &[u8],
    ) -> Option<Self> {
        if address_type == AddressType::ByronAddress {
            return None;
        }

        if !validate_shelly_payload_size(address_type, payload) {
            return None;
        }

        let mut address_bytes = Vec::with_capacity(1 + payload.len());
        address_bytes.push(make_header_byte(address_type, network_tag));
        address_bytes.extend_from_slice(payload);

        Some(Self::new(address_bytes))
    }

    /// Raw bytes address. Usually to be included into a
    /// transaction.
    pub fn to_cbor_bytes(&self) -> Vec<u8> {
        self.bytes.clone()
    }

    /// Create address from raw bytes. Usually comes from
    /// parsed tx.
    pub fn from_cbor_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.is_empty() {
            return None;
        }

        let address_type = get_address_type_from_header_byte(bytes[0])?;
        if address_type == AddressType::ByronAddress {
            if !validate_byron_address(bytes) {
                return None;
            }
            return Some(Self::new(bytes.to_vec()));
        }

        let network_tag = get_network_tag_from_header_byte(bytes[0])?;

        Self::from_shelly_payload(address_type, network_tag, &bytes[1..])
    }

    /// True if it is a stake only address. Such address
    /// could not be used as payment destination.
    pub fn is_stake_only_address(&self) -> bool {
        let address_type = self.get_address_type();
        address_type == AddressType::NoPaymentStakeHash
            || address_type == AddressType::NoPaymentScriptHash
    }

    fn is_byron_address(&self) -> bool {
        self.get_address_type() == AddressType::ByronAddress
    }

    fn get_network_tag(&self) -> NetworkTag {
        assert!(!self.is_byron_address(), "CHECK(!IsByronAddress())");

        get_network_tag_from_header_byte(self.bytes[0])
            .expect("network tag validated at construction")
    }

    fn get_address_type(&self) -> AddressType {
        get_address_type_from_header_byte(self.bytes[0])
            .expect("address type validated at construction")
    }

    fn get_hrp(&self) -> &'static str {
        assert!(!self.is_byron_address(), "CHECK(!IsByronAddress())");

        let is_testnet = self.get_network_tag() == NetworkTag::Testnets;

        if self.is_stake_only_address() {
            return if is_testnet {
                K_STAKE_TESTNET_HRP
            } else {
                K_STAKE_MAINNET_HRP
            };
        }
        if is_testnet {
            K_TESTNET_HRP
        } else {
            K_MAINNET_HRP
        }
    }
}

/// Returns user visible address (`ToString` في
/// الأصل؛ هنا `Display` حتى يعمل `to_string()`).
impl std::fmt::Display for CardanoAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_byron_address() {
            return f.write_str(&base58_encode(&self.bytes));
        }
        f.write_str(&bech32::encode(
            &self.bytes,
            self.get_hrp(),
            Encoding::Bech32,
        ))
    }
}

// --- validate_byron_address من lib.rs الأصل ---

const BYRON_ADDRESS_ROOT_SIZE: usize = 28;
const BYRON_CBOR_TAG_EMBEDDED: u64 = 24;

/// إسقاط `ciborium::Value` بالأنواع التي تظهر في بنية
/// Byron فقط؛ غيرها يفشل الفك كما تفشل مطابقته هناك.
#[derive(Debug, Clone, PartialEq)]
enum CborValue {
    Integer(i128),
    Bytes(Vec<u8>),
    Array(Vec<CborValue>),
    Map(Vec<(CborValue, CborValue)>),
    Tag(u64, Box<CborValue>),
}

struct CborReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> CborReader<'a> {
    fn read_byte(&mut self) -> Result<u8, ()> {
        let byte = *self.bytes.get(self.pos).ok_or(())?;
        self.pos += 1;
        Ok(byte)
    }

    fn read_exact(&mut self, len: usize) -> Result<&'a [u8], ()> {
        let end = self.pos.checked_add(len).ok_or(())?;
        let slice = self.bytes.get(self.pos..end).ok_or(())?;
        self.pos = end;
        Ok(slice)
    }

    fn read_argument(&mut self, info: u8) -> Result<u64, ()> {
        match info {
            0..=23 => Ok(u64::from(info)),
            24 => Ok(u64::from(self.read_byte()?)),
            25 => {
                let b = self.read_exact(2)?;
                Ok(u64::from(u16::from_be_bytes([b[0], b[1]])))
            }
            26 => {
                let b = self.read_exact(4)?;
                Ok(u64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]])))
            }
            27 => {
                let b = self.read_exact(8)?;
                Ok(u64::from_be_bytes(b.try_into().map_err(|_| ())?))
            }
            // 28..=30 محجوزة و31 طول غير محدد: لا تظهر في
            // بنية Byron ويرفضها فك الأصل في هذا الموضع.
            _ => Err(()),
        }
    }

    fn read_value(&mut self, depth: usize) -> Result<CborValue, ()> {
        // حد عمق يحمي المكدس؛ بنية Byron عمقها 4 كحد أقصى.
        if depth > 16 {
            return Err(());
        }
        let initial = self.read_byte()?;
        let major = initial >> 5;
        let info = initial & 0x1f;
        match major {
            0 => Ok(CborValue::Integer(i128::from(self.read_argument(info)?))),
            1 => {
                let n = self.read_argument(info)?;
                Ok(CborValue::Integer(-1 - i128::from(n)))
            }
            2 => {
                let len = usize::try_from(self.read_argument(info)?).map_err(|_| ())?;
                Ok(CborValue::Bytes(self.read_exact(len)?.to_vec()))
            }
            4 => {
                let len = usize::try_from(self.read_argument(info)?).map_err(|_| ())?;
                if len > self.bytes.len() {
                    return Err(());
                }
                let mut items = Vec::with_capacity(len);
                for _ in 0..len {
                    items.push(self.read_value(depth + 1)?);
                }
                Ok(CborValue::Array(items))
            }
            5 => {
                let len = usize::try_from(self.read_argument(info)?).map_err(|_| ())?;
                if len > self.bytes.len() {
                    return Err(());
                }
                let mut pairs = Vec::with_capacity(len);
                for _ in 0..len {
                    let key = self.read_value(depth + 1)?;
                    let value = self.read_value(depth + 1)?;
                    pairs.push((key, value));
                }
                Ok(CborValue::Map(pairs))
            }
            6 => {
                let tag = self.read_argument(info)?;
                let inner = self.read_value(depth + 1)?;
                Ok(CborValue::Tag(tag, Box::new(inner)))
            }
            _ => Err(()),
        }
    }
}

fn cbor_from_reader(bytes: &[u8]) -> Result<CborValue, ()> {
    let mut reader = CborReader { bytes, pos: 0 };
    let value = reader.read_value(0)?;
    if reader.pos != bytes.len() {
        return Err(());
    }
    Ok(value)
}

/// CRC32-IEEE كما `crc32fast::Hasher` في الأصل.
fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

/// Validates raw bytes of a Byron address per the CDDL
/// spec. Expects the raw bytes obtained after
/// Base58-decoding a Byron address string. Checks CBOR
/// structure, CRC32 integrity, payload shape (28-byte
/// root, attributes map, address type 0 or 2).
pub fn validate_byron_address(bytes: &[u8]) -> bool {
    validate_byron_address_impl(bytes).is_ok()
}

fn validate_byron_address_impl(bytes: &[u8]) -> Result<(), ()> {
    let cbor = cbor_from_reader(bytes)?;

    let arr = match &cbor {
        CborValue::Array(a) if a.len() == 2 => a,
        _ => return Err(()),
    };

    let payload_encoded = match &arr[0] {
        CborValue::Tag(BYRON_CBOR_TAG_EMBEDDED, inner) => match inner.as_ref() {
            CborValue::Bytes(b) => b,
            _ => return Err(()),
        },
        _ => return Err(()),
    };

    let stored_crc = match &arr[1] {
        CborValue::Integer(i) => {
            let v = u64::try_from(*i).map_err(|_| ())?;
            v as u32
        }
        _ => return Err(()),
    };

    // CRC32 of the BYRON_ADDRESS_PAYLOAD must match
    // BYRON_ADDRESS last item.
    if crc32_ieee(payload_encoded) != stored_crc {
        return Err(());
    }

    let payload = cbor_from_reader(payload_encoded)?;
    // BYRON_ADDRESS_PAYLOAD is an array of 3 elements.
    let payload_arr = match &payload {
        CborValue::Array(a) if a.len() == 3 => a,
        _ => return Err(()),
    };

    // 0-element is 28 bytes hash.
    match &payload_arr[0] {
        CborValue::Bytes(b) if b.len() == BYRON_ADDRESS_ROOT_SIZE => {}
        _ => return Err(()),
    }

    // 1-element is BYRON_ADDRESS_ATTRIBUTES.
    let attrs = match &payload_arr[1] {
        CborValue::Map(m) => m.as_slice(),
        _ => return Err(()),
    };
    validate_byron_address_attributes(attrs)?;

    // 2-element is either 0 or 2 integer.
    let addr_type = match &payload_arr[2] {
        CborValue::Integer(i) => u64::try_from(*i).map_err(|_| ())?,
        _ => return Err(()),
    };
    if addr_type != 0 && addr_type != 2 {
        return Err(());
    }

    Ok(())
}

/// Validates BYRON_ADDRESS_ATTRIBUTES map: only keys 1
/// and 2 allowed. Key 1: inner CBOR = bytes.size 28.
/// Key 2: inner CBOR = uint32.
fn validate_byron_address_attributes(attrs: &[(CborValue, CborValue)]) -> Result<(), ()> {
    for (k, v) in attrs {
        let key_u64 = match k {
            CborValue::Integer(i) => u64::try_from(*i).map_err(|_| ())?,
            _ => return Err(()),
        };
        let inner = match v {
            CborValue::Bytes(b) => cbor_from_reader(b)?,
            _ => return Err(()),
        };
        match (key_u64, &inner) {
            (1, CborValue::Bytes(b)) if b.len() == BYRON_ADDRESS_ROOT_SIZE => {}
            (2, CborValue::Integer(i)) => {
                u32::try_from(*i).map_err(|_| ())?;
            }
            _ => return Err(()),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_utils::{from_hex_unprefixed_or_prefixed, to_hex_unprefixed};

    const K_PAYMENT_PART_HASH: &str = "9493315CD92EB5D8C4304E67B7E16AE36D61D34502694657811A2C8E";
    const K_STAKE_PART_HASH: &str = "337B62CFFF6403A06A3ACBC34F8C46003C69FE79A3628CEFA9C47251";
    const K_SCRIPT_PART_HASH: &str = "C37B1B5DC0669F1D3C61A6FDDB2E8FDE96BE87B881C60BCE8E8D542F";
    const K_POINTER: &str = "8198BD431B03";

    struct ShellyTestCase {
        address: &'static str,
        address_type: AddressType,
        network_tag: NetworkTag,
        hex_cbor_header: &'static str,
        hex_part1: &'static str,
        hex_part2: &'static str,
        is_stake_only: bool,
    }

    /// يعكس `TEST(CardanoAddress, TestVectors)` بمتجهات
    /// CIP-19 كما في الأصل.
    #[test]
    fn test_vectors() {
        assert_eq!(CardanoAddress::from_string(""), None);

        let shelly_test_cases = [
            ShellyTestCase {
                address: "addr1qx2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzer3n0d3vllmyqwsx5wktcd8cc3sq835lu7drv2xwl2wywfgse35a3x",
                address_type: AddressType::PaymentKeyHashStakeKeyHash,
                network_tag: NetworkTag::Mainnet,
                hex_cbor_header: "01",
                hex_part1: K_PAYMENT_PART_HASH,
                hex_part2: K_STAKE_PART_HASH,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr1z8phkx6acpnf78fuvxn0mkew3l0fd058hzquvz7w36x4gten0d3vllmyqwsx5wktcd8cc3sq835lu7drv2xwl2wywfgs9yc0hh",
                address_type: AddressType::ScriptHashStakeKeyHash,
                network_tag: NetworkTag::Mainnet,
                hex_cbor_header: "11",
                hex_part1: K_SCRIPT_PART_HASH,
                hex_part2: K_STAKE_PART_HASH,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr1yx2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzerkr0vd4msrxnuwnccdxlhdjar77j6lg0wypcc9uar5d2shs2z78ve",
                address_type: AddressType::PaymentKeyHashScriptHash,
                network_tag: NetworkTag::Mainnet,
                hex_cbor_header: "21",
                hex_part1: K_PAYMENT_PART_HASH,
                hex_part2: K_SCRIPT_PART_HASH,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr1x8phkx6acpnf78fuvxn0mkew3l0fd058hzquvz7w36x4gt7r0vd4msrxnuwnccdxlhdjar77j6lg0wypcc9uar5d2shskhj42g",
                address_type: AddressType::ScriptHashScriptHash,
                network_tag: NetworkTag::Mainnet,
                hex_cbor_header: "31",
                hex_part1: K_SCRIPT_PART_HASH,
                hex_part2: K_SCRIPT_PART_HASH,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr1gx2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzer5pnz75xxcrzqf96k",
                address_type: AddressType::PaymentKeyHashPointer,
                network_tag: NetworkTag::Mainnet,
                hex_cbor_header: "41",
                hex_part1: K_PAYMENT_PART_HASH,
                hex_part2: K_POINTER,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr128phkx6acpnf78fuvxn0mkew3l0fd058hzquvz7w36x4gtupnz75xxcrtw79hu",
                address_type: AddressType::ScriptHashPointer,
                network_tag: NetworkTag::Mainnet,
                hex_cbor_header: "51",
                hex_part1: K_SCRIPT_PART_HASH,
                hex_part2: K_POINTER,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr1vx2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzers66hrl8",
                address_type: AddressType::PaymentKeyHashNoDelegation,
                network_tag: NetworkTag::Mainnet,
                hex_cbor_header: "61",
                hex_part1: K_PAYMENT_PART_HASH,
                hex_part2: "",
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr1w8phkx6acpnf78fuvxn0mkew3l0fd058hzquvz7w36x4gtcyjy7wx",
                address_type: AddressType::ScriptHashNoDelegation,
                network_tag: NetworkTag::Mainnet,
                hex_cbor_header: "71",
                hex_part1: K_SCRIPT_PART_HASH,
                hex_part2: "",
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "stake1uyehkck0lajq8gr28t9uxnuvgcqrc6070x3k9r8048z8y5gh6ffgw",
                address_type: AddressType::NoPaymentStakeHash,
                network_tag: NetworkTag::Mainnet,
                hex_cbor_header: "E1",
                hex_part1: K_STAKE_PART_HASH,
                hex_part2: "",
                is_stake_only: true,
            },
            ShellyTestCase {
                address: "stake178phkx6acpnf78fuvxn0mkew3l0fd058hzquvz7w36x4gtcccycj5",
                address_type: AddressType::NoPaymentScriptHash,
                network_tag: NetworkTag::Mainnet,
                hex_cbor_header: "F1",
                hex_part1: K_SCRIPT_PART_HASH,
                hex_part2: "",
                is_stake_only: true,
            },
            ShellyTestCase {
                address: "addr_test1qz2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzer3n0d3vllmyqwsx5wktcd8cc3sq835lu7drv2xwl2wywfgs68faae",
                address_type: AddressType::PaymentKeyHashStakeKeyHash,
                network_tag: NetworkTag::Testnets,
                hex_cbor_header: "00",
                hex_part1: K_PAYMENT_PART_HASH,
                hex_part2: K_STAKE_PART_HASH,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr_test1zrphkx6acpnf78fuvxn0mkew3l0fd058hzquvz7w36x4gten0d3vllmyqwsx5wktcd8cc3sq835lu7drv2xwl2wywfgsxj90mg",
                address_type: AddressType::ScriptHashStakeKeyHash,
                network_tag: NetworkTag::Testnets,
                hex_cbor_header: "10",
                hex_part1: K_SCRIPT_PART_HASH,
                hex_part2: K_STAKE_PART_HASH,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr_test1yz2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzerkr0vd4msrxnuwnccdxlhdjar77j6lg0wypcc9uar5d2shsf5r8qx",
                address_type: AddressType::PaymentKeyHashScriptHash,
                network_tag: NetworkTag::Testnets,
                hex_cbor_header: "20",
                hex_part1: K_PAYMENT_PART_HASH,
                hex_part2: K_SCRIPT_PART_HASH,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr_test1xrphkx6acpnf78fuvxn0mkew3l0fd058hzquvz7w36x4gt7r0vd4msrxnuwnccdxlhdjar77j6lg0wypcc9uar5d2shs4p04xh",
                address_type: AddressType::ScriptHashScriptHash,
                network_tag: NetworkTag::Testnets,
                hex_cbor_header: "30",
                hex_part1: K_SCRIPT_PART_HASH,
                hex_part2: K_SCRIPT_PART_HASH,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr_test1gz2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzer5pnz75xxcrdw5vky",
                address_type: AddressType::PaymentKeyHashPointer,
                network_tag: NetworkTag::Testnets,
                hex_cbor_header: "40",
                hex_part1: K_PAYMENT_PART_HASH,
                hex_part2: K_POINTER,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr_test12rphkx6acpnf78fuvxn0mkew3l0fd058hzquvz7w36x4gtupnz75xxcryqrvmw",
                address_type: AddressType::ScriptHashPointer,
                network_tag: NetworkTag::Testnets,
                hex_cbor_header: "50",
                hex_part1: K_SCRIPT_PART_HASH,
                hex_part2: K_POINTER,
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr_test1vz2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzerspjrlsz",
                address_type: AddressType::PaymentKeyHashNoDelegation,
                network_tag: NetworkTag::Testnets,
                hex_cbor_header: "60",
                hex_part1: K_PAYMENT_PART_HASH,
                hex_part2: "",
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "addr_test1wrphkx6acpnf78fuvxn0mkew3l0fd058hzquvz7w36x4gtcl6szpr",
                address_type: AddressType::ScriptHashNoDelegation,
                network_tag: NetworkTag::Testnets,
                hex_cbor_header: "70",
                hex_part1: K_SCRIPT_PART_HASH,
                hex_part2: "",
                is_stake_only: false,
            },
            ShellyTestCase {
                address: "stake_test1uqehkck0lajq8gr28t9uxnuvgcqrc6070x3k9r8048z8y5gssrtvn",
                address_type: AddressType::NoPaymentStakeHash,
                network_tag: NetworkTag::Testnets,
                hex_cbor_header: "E0",
                hex_part1: K_STAKE_PART_HASH,
                hex_part2: "",
                is_stake_only: true,
            },
            ShellyTestCase {
                address: "stake_test17rphkx6acpnf78fuvxn0mkew3l0fd058hzquvz7w36x4gtcljw6kf",
                address_type: AddressType::NoPaymentScriptHash,
                network_tag: NetworkTag::Testnets,
                hex_cbor_header: "F0",
                hex_part1: K_SCRIPT_PART_HASH,
                hex_part2: "",
                is_stake_only: true,
            },
        ];

        for test_case in &shelly_test_cases {
            let addr = CardanoAddress::from_string(test_case.address)
                .unwrap_or_else(|| panic!("valid: {}", test_case.address));
            assert_eq!(addr.get_network_tag(), test_case.network_tag);
            assert_eq!(addr.to_string(), test_case.address);
            assert_eq!(
                to_hex_unprefixed(&addr.to_cbor_bytes()).to_uppercase(),
                format!(
                    "{}{}{}",
                    test_case.hex_cbor_header, test_case.hex_part1, test_case.hex_part2
                )
            );

            let payload = from_hex_unprefixed_or_prefixed(&format!(
                "{}{}",
                test_case.hex_part1, test_case.hex_part2
            ))
            .expect("payload hex");
            let payload_addr = CardanoAddress::from_shelly_payload(
                test_case.address_type,
                test_case.network_tag,
                &payload,
            )
            .expect("payload address");
            assert_eq!(addr.to_string(), payload_addr.to_string());

            assert_eq!(addr.is_stake_only_address(), test_case.is_stake_only);
        }

        let byron_test_cases = [
            (
                "Ae2tdPwUPEZFRbyhz3cpfC2CumGzNkFBN2L42rcUc2yjQpEkxDbkPodpMAi",
                "82D818582183581CBA970AD36654D8DD8F74274B733452DDEAB9A62A397746BE3C42CCDDA0001A9026DA5B",
            ),
            (
                "37btjrVyb4KEB2STADSsj3MYSAdj52X5FrFWpw2r7Wmj2GDzXjFRsHWuZqrw7zSkwopv8Ci3VWeg6bisU9dgJxW5hb2MZYeduNKbQJrqz3zVBsu9nT",
                "82D818584983581C9C708538A763FF27169987A489E35057EF3CD3778C05E96F7BA9450EA201581E581C9C1722F7E446689256E1A30260F3510D558D99D0C391F2BA89CB697702451A4170CB17001A6979126C",
            ),
        ];

        for (address, hex_raw_bytes) in byron_test_cases {
            let addr = CardanoAddress::from_string(address)
                .unwrap_or_else(|| panic!("valid byron: {address}"));
            assert_eq!(addr.to_string(), address);
            assert_eq!(
                to_hex_unprefixed(&addr.to_cbor_bytes()).to_uppercase(),
                hex_raw_bytes
            );
            assert!(!addr.is_stake_only_address());
        }
    }

    /// يعكس `TEST(CardanoAddress, InvalidInput)`.
    #[test]
    fn invalid_input() {
        let invalid_cases = [
            "",
            "1",
            "a",
            "addr2qx2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzer3n0d3vllmyqwsx5wktcd8cc3sq835lu7drv2xwl2wywfgse35a3x",
            "addr1qx2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzer3n0d3vllmyqwsx5wktcd8cc3sq835lu7drv2xwl2wywfgse35a3xse35a3x",
            "Ae2tdPwUPEZFRbyhz3cpfC2CumGzNkFBN2L42rcUc2yjQpEkxDbkPodpMAi1",
            "Ae2tdPwUPEZFRbyhz3cpfC2CumGzNkFBN2L42rcUc2yjQpEkxDbkPodpMAI",
            "Ae2tdPwUPEZFRbyhz3cpfC2CumGzNkFBN2L42rcUc2yj",
        ];

        for address in invalid_cases {
            assert_eq!(CardanoAddress::from_string(address), None, "{address}");
        }

        let payload =
            from_hex_unprefixed_or_prefixed(&format!("{K_PAYMENT_PART_HASH}{K_STAKE_PART_HASH}"))
                .expect("payload hex");
        assert!(CardanoAddress::from_shelly_payload(
            AddressType::PaymentKeyHashStakeKeyHash,
            NetworkTag::Mainnet,
            &payload,
        )
        .is_some());
        assert_eq!(
            CardanoAddress::from_shelly_payload(
                AddressType::ByronAddress,
                NetworkTag::Mainnet,
                &payload,
            ),
            None
        );
    }
}
