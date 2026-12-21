// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات ترميز/فك Ethereum ABI — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_wallet/common/eth_abi_utils.h`
//! - `components/brave_wallet/common/eth_abi_utils.cc`
//!
//! باختبارات تعكس حالات `eth_abi_utils_unittest.cc`
//! (متجه OffchainLookup ‏EIP-3668 كاملًا وفكّه وتغيير
//! كل بايت، واستخراج العنوان/البايتات/النص/المصفوفات،
//! وترميز `TupleEncoder`). محلي بحت: ترميز وفك بايتات
//! فقط، لا إرسال ولا وجهة RPC ولا مفتاح.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `uint256_t` عندنا تمثيل بتات [`Uint256`] كما في
//!   [`crate::brave_wallet_types`]؛ التحويل من/إلى صف
//!   32 بايتًا big-endian كما `Uint256ToSpan`/
//!   `BytesToUint256` في الأصل حرفيًا.
//! - `CHECK(fixed_size > 0 && fixed_size <= 32)` و
//!   `CHECK` في `Uint(m)`/`Bytes(m)` إيقاف فوري كما
//!   الأصل (بند 19)؛ `DCHECK` في `AddFixedBytes`/
//!   `AddAddress`/`EncodeWithSelector` حدود تصحيح في
//!   الأصل تتحقق هنا بأنواع Rust (`[u8; 4]` للمنتقي)
//!   أو `debug_assert` بنفس الشروط.
//! - `ExtractString` في الأصل يعيد `std::string` بايتات
//!   خام؛ هنا `String` فيُرفض غير UTF-8 — حدّ موثق:
//!   النصوص ABI الصالحة UTF-8 أصلًا، والبايتات الخام
//!   تمر عبر `extract_bytes`.
//! - دوال `AppendRow`/`AppendBytes`/`EncodeTuple`/
//!   `EncodeCall` في `.cc` بلا تصريح في الرأس (رموز
//!   داخلية الاستعمال فعليًا)؛ تُرجمت بخصائصها كما هي
//!   لأن اختبار الأصل و`TupleEncoder` يبنيان عليها.

use crate::brave_wallet_types::Uint256;
use crate::eth_address::EthAddress;

pub const K_ROW_LENGTH: usize = 32;
pub const K_SELECTOR_LENGTH: usize = 4;

pub type Bytes4 = [u8; K_SELECTOR_LENGTH];
pub type Bytes32 = [u8; K_ROW_LENGTH];

fn uint256_to_span(value: Uint256, destination: &mut [u8; K_ROW_LENGTH]) {
    *destination = value.to_be_bytes();
}

fn padding(bytes_size: usize) -> usize {
    let row_pad = bytes_size % K_ROW_LENGTH;
    if row_pad != 0 {
        K_ROW_LENGTH - row_pad
    } else {
        0
    }
}

fn padded_row_count(bytes_size: usize) -> usize {
    (bytes_size + padding(bytes_size)) / K_ROW_LENGTH
}

fn extend_with_zeros(destination: &mut Vec<u8>, count: usize) {
    destination.resize(destination.len() + count, 0);
}

fn bytes_to_uint256(data: &[u8; K_ROW_LENGTH]) -> Uint256 {
    Uint256::from_be_bytes(*data)
}

fn bytes_to_bool(data: &[u8; K_ROW_LENGTH]) -> bool {
    !bytes_to_uint256(data).is_zero()
}

fn bytes_to_size(data: &[u8; K_ROW_LENGTH]) -> Option<usize> {
    let result = bytes_to_uint256(data);
    if result > Uint256::from_u64(usize::MAX as u64) && usize::BITS < 64 {
        return None;
    }
    // على منصات 64 بت حدّ size_t هو u64::MAX؛ ما فوقه
    // يرفضه الأصل بمقارنته مع numeric_limits<size_t>.
    if result > Uint256::from_u64(u64::MAX) {
        return None;
    }
    let bytes = result.to_be_bytes();
    let mut value = 0usize;
    for b in &bytes[24..] {
        value = (value << 8) | *b as usize;
    }
    Some(value)
}

fn extract_rows(data: &[u8], row: usize, row_count: usize) -> &[u8] {
    if !data.len().is_multiple_of(K_ROW_LENGTH) {
        return &[];
    }
    let total_rows = data.len() / K_ROW_LENGTH;
    if total_rows < row_count {
        return &[];
    }
    if row > total_rows - row_count {
        return &[];
    }
    &data[row * K_ROW_LENGTH..(row + row_count) * K_ROW_LENGTH]
}

fn extract_row(data: &[u8], row: usize) -> Option<&[u8; K_ROW_LENGTH]> {
    extract_rows(data, row, 1).try_into().ok()
}

fn check_padding(data: &[u8], padded_data_size: usize) -> bool {
    if data.len() < padded_data_size {
        return false;
    }
    data[padded_data_size..].iter().all(|b| *b == 0)
}

fn extract_head_from_tuple(data: &[u8], tuple_pos: usize) -> Option<&[u8; K_ROW_LENGTH]> {
    extract_row(data, tuple_pos)
}

fn extract_address_row(address_encoded: &[u8; K_ROW_LENGTH]) -> EthAddress {
    let mut bytes = [0u8; 20];
    bytes.copy_from_slice(&address_encoded[12..]);
    EthAddress::from_bytes(&bytes)
}

/// يقابل `internal::ExtractFixedBytesRowFromTuple`.
pub fn extract_fixed_bytes_row_from_tuple(
    data: &[u8],
    fixed_size: usize,
    tuple_pos: usize,
) -> Option<&[u8; K_ROW_LENGTH]> {
    assert!(fixed_size > 0 && fixed_size <= 32);
    // Head contains bytes itself.
    let head = extract_head_from_tuple(data, tuple_pos)?;
    if !check_padding(head, fixed_size) {
        return None;
    }
    Some(head)
}

pub fn extract_function_selector_and_args_from_call(
    data: &[u8],
) -> Option<(&[u8; K_SELECTOR_LENGTH], &[u8])> {
    if data.len() < K_SELECTOR_LENGTH {
        return None;
    }
    if !(data.len() - K_SELECTOR_LENGTH).is_multiple_of(K_ROW_LENGTH) {
        return None;
    }
    let (selector, args) = data.split_at(K_SELECTOR_LENGTH);
    Some((selector.try_into().expect("4 bytes"), args))
}

fn extract_array_info(data: &[u8]) -> (Option<usize>, &[u8]) {
    let Some(array_size_row) = extract_row(data, 0) else {
        return (None, &[]);
    };
    if data.len() < K_ROW_LENGTH {
        return (None, &[]);
    }
    (bytes_to_size(array_size_row), &data[K_ROW_LENGTH..])
}

pub fn extract_address(address_encoded: &[u8]) -> Option<EthAddress> {
    let span32: &[u8; K_ROW_LENGTH] = address_encoded.try_into().ok()?;
    Some(extract_address_row(span32))
}

pub fn extract_address_from_tuple(data: &[u8], tuple_pos: usize) -> Option<EthAddress> {
    // Address is placed in tuple head.
    let address_head = extract_head_from_tuple(data, tuple_pos)?;
    Some(extract_address_row(address_head))
}

pub fn extract_bytes(bytes_encoded: &[u8]) -> Option<Vec<u8>> {
    // uint256 size followed by padded bytes.
    let bytes_len_row = extract_row(bytes_encoded, 0)?;
    let bytes_len = bytes_to_size(bytes_len_row)?;
    if bytes_len == 0 {
        return Some(Vec::new());
    }
    let padded_bytes_data = extract_rows(bytes_encoded, 1, padded_row_count(bytes_len));
    if bytes_len > padded_bytes_data.len() {
        return None;
    }
    if !check_padding(padded_bytes_data, bytes_len) {
        return None;
    }
    Some(padded_bytes_data[..bytes_len].to_vec())
}

pub fn extract_string(string_encoded: &[u8]) -> Option<String> {
    // uint256 size followed by padded string bytes.
    let string_len_row = extract_row(string_encoded, 0)?;
    let string_len = bytes_to_size(string_len_row)?;
    if string_len == 0 {
        return Some(String::new());
    }
    let padded_string_data = extract_rows(string_encoded, 1, padded_row_count(string_len));
    if string_len > padded_string_data.len() {
        return None;
    }
    if !check_padding(padded_string_data, string_len) {
        return None;
    }
    // حدّ UTF-8 موثق في رأس الوحدة.
    String::from_utf8(padded_string_data[..string_len].to_vec()).ok()
}

pub fn extract_string_array(string_array: &[u8]) -> Option<Vec<String>> {
    // Array is stored as size row and tuple of that size.
    let (tuple_size, tuple_header) = extract_array_info(string_array);
    let tuple_size = tuple_size?;
    // Row count in array is reasonable upper limit.
    if tuple_size > padded_row_count(string_array.len()) {
        return None;
    }
    if tuple_size == 0 {
        return Some(Vec::new());
    }
    let mut result = Vec::with_capacity(tuple_size);
    for i in 0..tuple_size {
        // Each tuple head row contains offset to encoded string.
        let tuple_element_head = extract_head_from_tuple(tuple_header, i)?;
        let tuple_element_offset = bytes_to_size(tuple_element_head)?;
        if tuple_element_offset > tuple_header.len() {
            return None;
        }
        let string = extract_string(&tuple_header[tuple_element_offset..])?;
        result.push(string);
    }
    Some(result)
}

pub fn extract_bool_and_bytes(data: &[u8]) -> Option<(bool, Vec<u8>)> {
    let bool_row = extract_row(data, 0)?;
    let bytes = extract_bytes_from_tuple(data, 1)?;
    Some((bytes_to_bool(bool_row), bytes))
}

pub fn extract_bool_bytes_array_from_tuple(
    data: &[u8],
    tuple_pos: usize,
) -> Option<Vec<(bool, Vec<u8>)>> {
    // Head row contains offset to (bool, bytes)[] start.
    let array_head = extract_head_from_tuple(data, tuple_pos)?;
    let array_offset = bytes_to_size(array_head)?;
    if array_offset > data.len() {
        return None;
    }
    extract_bool_bytes_array(&data[array_offset..])
}

pub fn extract_bool_bytes_array(tuple_array: &[u8]) -> Option<Vec<(bool, Vec<u8>)>> {
    // Array is stored as size row and tuple of that size.
    let (tuple_size, tuple_header) = extract_array_info(tuple_array);
    let tuple_size = tuple_size?;
    // Row count in array is reasonable upper limit.
    if tuple_size > padded_row_count(tuple_array.len()) {
        return None;
    }
    if tuple_size == 0 {
        return Some(Vec::new());
    }
    let mut result = Vec::with_capacity(tuple_size);
    for i in 0..tuple_size {
        // Each tuple head row contains offset to encoded tuple.
        let tuple_element_head = extract_head_from_tuple(tuple_header, i)?;
        let tuple_element_offset = bytes_to_size(tuple_element_head)?;
        if tuple_element_offset > tuple_header.len() {
            return None;
        }
        let bool_bytes = extract_bool_and_bytes(&tuple_header[tuple_element_offset..])?;
        result.push(bool_bytes);
    }
    Some(result)
}

pub fn extract_string_from_tuple(data: &[u8], tuple_pos: usize) -> Option<String> {
    // Head contains offset to string start.
    let head = extract_head_from_tuple(data, tuple_pos)?;
    let offset = bytes_to_size(head)?;
    if offset > data.len() {
        return None;
    }
    extract_string(&data[offset..])
}

pub fn extract_string_array_from_tuple(data: &[u8], tuple_pos: usize) -> Option<Vec<String>> {
    // Head contains offset to string[] start.
    let head = extract_head_from_tuple(data, tuple_pos)?;
    let offset = bytes_to_size(head)?;
    if offset > data.len() {
        return None;
    }
    extract_string_array(&data[offset..])
}

pub fn extract_bytes_from_tuple(data: &[u8], tuple_pos: usize) -> Option<Vec<u8>> {
    // Head contains offset to bytes start.
    let head = extract_head_from_tuple(data, tuple_pos)?;
    let offset = bytes_to_size(head)?;
    if offset > data.len() {
        return None;
    }
    extract_bytes(&data[offset..])
}

/// يقابل قالب `ExtractFixedBytesFromTuple<N>`؛ شرط
/// `N > 0 && N <= 32` في الأصل قيد قالب، وهنا
/// `debug_assert` مع `CHECK` الصف الداخلي.
pub fn extract_fixed_bytes_from_tuple<const N: usize>(
    data: &[u8],
    tuple_pos: usize,
) -> Option<[u8; N]> {
    debug_assert!(N > 0 && N <= 32);
    let head = extract_fixed_bytes_row_from_tuple(data, N, tuple_pos)?;
    let mut result = [0u8; N];
    result.copy_from_slice(&head[..N]);
    Some(result)
}

fn append_empty_row(destination: &mut Vec<u8>) -> usize {
    extend_with_zeros(destination, K_ROW_LENGTH);
    K_ROW_LENGTH
}

fn append_row_uint256(destination: &mut Vec<u8>, value: Uint256) -> usize {
    extend_with_zeros(destination, K_ROW_LENGTH);
    let start = destination.len() - K_ROW_LENGTH;
    let mut row = [0u8; K_ROW_LENGTH];
    uint256_to_span(value, &mut row);
    destination[start..].copy_from_slice(&row);
    K_ROW_LENGTH
}

fn append_row_bytes32(destination: &mut Vec<u8>, value: &Bytes32) -> usize {
    destination.extend_from_slice(value);
    K_ROW_LENGTH
}

fn append_bytes_with_padding(destination: &mut Vec<u8>, bytes: &[u8]) -> usize {
    let pad = padding(bytes.len());
    destination.reserve(pad);
    destination.extend_from_slice(bytes);
    extend_with_zeros(destination, pad);
    bytes.len() + pad
}

fn append_bytes(destination: &mut Vec<u8>, bytes: &[u8]) -> usize {
    let mut total_added_bytes = 0;
    total_added_bytes += append_row_uint256(destination, Uint256::from_u64(bytes.len() as u64));
    total_added_bytes += append_bytes_with_padding(destination, bytes);
    total_added_bytes
}

pub fn encode_tuple(destination: &mut Vec<u8>, bytes_0: &[u8], bytes_1: &[u8]) {
    let tuple_base = destination.len();
    let mut bytes_added = 0;
    bytes_added += append_empty_row(destination); // bytes_0 offset placeholder
    bytes_added += append_empty_row(destination); // bytes_1 offset placeholder

    // fill bytes_0 offset placeholder
    let mut row = [0u8; K_ROW_LENGTH];
    uint256_to_span(Uint256::from_u64(bytes_added as u64), &mut row);
    destination[tuple_base..tuple_base + K_ROW_LENGTH].copy_from_slice(&row);

    bytes_added += append_bytes(destination, bytes_0);

    // fill bytes_1 offset placeholder
    uint256_to_span(Uint256::from_u64(bytes_added as u64), &mut row);
    destination[tuple_base + K_ROW_LENGTH..tuple_base + 2 * K_ROW_LENGTH].copy_from_slice(&row);

    append_bytes(destination, bytes_1);
}

pub fn encode_call(function_selector: &[u8], bytes_0: &[u8], bytes_1: &[u8]) -> Vec<u8> {
    let mut destination = function_selector.to_vec();
    encode_tuple(&mut destination, bytes_0, bytes_1);
    destination
}

pub fn encode_call_arg0(function_selector: &[u8], arg_0: &Bytes32) -> Vec<u8> {
    let mut destination = function_selector.to_vec();
    append_row_bytes32(&mut destination, arg_0);
    destination
}

/// يقابل `TupleEncoder` في الأصل.
#[derive(Default)]
pub struct TupleEncoder {
    elements: Vec<Element>,
}

#[derive(Default)]
struct Element {
    head: [u8; K_ROW_LENGTH],
    tail: Vec<u8>,
}

impl TupleEncoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_address(&mut self, address: &EthAddress) -> &mut Self {
        let element = self.append_element();
        let address_bytes = address.bytes();
        debug_assert!(element.head.len() >= address_bytes.len());
        // Address is uint160 which should be right aligned in 32 bytes row.
        let start = element.head.len() - address_bytes.len();
        element.head[start..].copy_from_slice(address_bytes);
        self
    }

    pub fn add_uint256(&mut self, val: Uint256) -> &mut Self {
        let element = self.append_element();
        uint256_to_span(val, &mut element.head);
        self
    }

    pub fn add_fixed_bytes(&mut self, bytes: &[u8]) -> &mut Self {
        debug_assert!(!bytes.is_empty());
        debug_assert!(bytes.len() <= K_ROW_LENGTH);
        let element = self.append_element();
        // Copy bytes at the beginning of head. Remaining bytes are padded with 0.
        element.head[..bytes.len()].copy_from_slice(bytes);
        self
    }

    pub fn add_bytes(&mut self, bytes: &[u8]) -> &mut Self {
        let element = self.append_element();
        append_bytes(&mut element.tail, bytes);
        self
    }

    pub fn add_string(&mut self, string: &str) -> &mut Self {
        let element = self.append_element();
        append_bytes(&mut element.tail, string.as_bytes());
        self
    }

    pub fn add_string_array(&mut self, string_array: &[String]) -> &mut Self {
        let element = self.append_element();
        // Encoded as tuple size.
        append_row_uint256(
            &mut element.tail,
            Uint256::from_u64(string_array.len() as u64),
        );
        // And then tuple itself.
        let mut string_tuple = TupleEncoder::new();
        for string in string_array {
            string_tuple.add_string(string);
        }
        string_tuple.encode_to(&mut element.tail);
        self
    }

    fn append_element(&mut self) -> &mut Element {
        self.elements.push(Element::default());
        self.elements.last_mut().expect("just pushed")
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut result = Vec::new();
        self.encode_to(&mut result);
        result
    }

    pub fn encode_with_selector(&self, selector: &Bytes4) -> Vec<u8> {
        let mut result = selector.to_vec();
        self.encode_to(&mut result);
        result
    }

    pub fn encode_to(&self, destination: &mut Vec<u8>) {
        let tuple_base = destination.len();
        let mut bytes_added = 0;
        // Fills head rows with in-place values or with empty offset placeholders.
        for element in &self.elements {
            bytes_added += append_row_bytes32(destination, &element.head);
        }
        for (i, element) in self.elements.iter().enumerate() {
            if element.tail.is_empty() {
                continue;
            }
            // Fills offset placeholder with current bytes offset.
            let mut row = [0u8; K_ROW_LENGTH];
            uint256_to_span(Uint256::from_u64(bytes_added as u64), &mut row);
            let start = tuple_base + i * K_ROW_LENGTH;
            destination[start..start + K_ROW_LENGTH].copy_from_slice(&row);
            bytes_added += append_bytes_with_padding(destination, &element.tail);
        }
    }
}

/// يقابل `TypeKind` بقيمه كما هي.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TypeKind {
    Address = 0,
    // uint<M> where 0 < M <= 256 and M % 8 == 0
    // uint is an alias for uint256.
    UintM = 1,
    Bool = 2,
    Bytes = 3,
    String = 4,
    Array = 5,
    Tuple = 6,
}

/// يقابل `Type` في الأصل (ملكية `Box` مقابل
/// `unique_ptr`، و`Vec` مقابل `std::vector`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type {
    pub kind: TypeKind,
    // Indicates bit length for fixed-size types if applicable.
    pub m: Option<usize>,
    // Indicates the type of the array elements, if kind is kArray.
    pub array_type: Option<Box<Type>>,
    // Indicates the types of the tuple elements, if kind is kTuple.
    pub tuple_types: Vec<Type>,
}

impl Type {
    pub fn new(kind: TypeKind) -> Self {
        Self {
            kind,
            m: None,
            array_type: None,
            tuple_types: Vec::new(),
        }
    }

    pub fn with_m(kind: TypeKind, m: usize) -> Self {
        Self {
            kind,
            m: Some(m),
            array_type: None,
            tuple_types: Vec::new(),
        }
    }
}

/// يقابل `TypeBuilder` في الأصل.
pub struct TypeBuilder {
    type_: Type,
}

impl TypeBuilder {
    pub fn new(kind: TypeKind) -> Self {
        Self {
            type_: Type::new(kind),
        }
    }

    pub fn with_m(kind: TypeKind, m: usize) -> Self {
        Self {
            type_: Type::with_m(kind, m),
        }
    }

    pub fn set_array_type(&mut self, array_type: Type) -> &mut Self {
        self.type_.array_type = Some(Box::new(array_type));
        self
    }

    pub fn add_tuple_type(&mut self, tuple_type: Type) -> &mut Self {
        self.type_.tuple_types.push(tuple_type);
        self
    }

    pub fn build(self) -> Type {
        self.type_
    }
}

pub fn address_type() -> Type {
    Type::new(TypeKind::Address)
}

pub fn uint_type(m: usize) -> Type {
    assert!(
        m > 0 && m <= 256 && m.is_multiple_of(8),
        "Invalid M for uint<M> type: {m}"
    );
    Type::with_m(TypeKind::UintM, m)
}

pub fn uint256_type() -> Type {
    Type::with_m(TypeKind::UintM, 256)
}

pub fn bool_type() -> Type {
    Type::new(TypeKind::Bool)
}

pub fn bytes_type() -> Type {
    Type::new(TypeKind::Bytes)
}

pub fn fixed_bytes_type(m: usize) -> Type {
    assert!(m > 0 && m <= 32, "Invalid M for bytes<M> type: {m}");
    Type::with_m(TypeKind::Bytes, m)
}

pub fn string_type() -> Type {
    Type::new(TypeKind::String)
}

pub fn array_builder() -> TypeBuilder {
    TypeBuilder::new(TypeKind::Array)
}

pub fn fixed_array_builder(m: usize) -> TypeBuilder {
    TypeBuilder::with_m(TypeKind::Array, m)
}

pub fn tuple_builder() -> TypeBuilder {
    TypeBuilder::new(TypeKind::Tuple)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_utils::prefixed_hex_string_to_bytes;

    // Captured response of `error OffchainLookup(address sender,
    // string[] urls, bytes callData, bytes4 callbackFunction,
    // bytes extraData)` for offchainexample.eth (EIP-3668),
    // as in the original unittest.
    const OFFCHAIN_LOOKUP_RESPONSE: &str = concat!(
        "556f1830",
        "000000000000000000000000c1735677a60884abbcf72295e88d47764beda282",
        "00000000000000000000000000000000000000000000000000000000000000a0",
        "0000000000000000000000000000000000000000000000000000000000000160",
        "f4d4d2f800000000000000000000000000000000000000000000000000000000",
        "0000000000000000000000000000000000000000000000000000000000000280",
        "0000000000000000000000000000000000000000000000000000000000000001",
        "0000000000000000000000000000000000000000000000000000000000000020",
        "0000000000000000000000000000000000000000000000000000000000000047",
        "68747470733a2f2f6f6666636861696e2d7265736f6c7665722d6578616d706c",
        "652e75632e722e61707073706f742e636f6d2f7b73656e6465727d2f7b646174",
        "617d2e6a736f6e00000000000000000000000000000000000000000000000000",
        "00000000000000000000000000000000000000000000000000000000000000e4",
        "9061b92300000000000000000000000000000000000000000000000000000000",
        "0000004000000000000000000000000000000000000000000000000000000000",
        "0000008000000000000000000000000000000000000000000000000000000000",
        "000000150f6f6666636861696e6578616d706c65036574680000000000000000",
        "0000000000000000000000000000000000000000000000000000000000000000",
        "000000243b3b57de42041b0018edd29d7c17154b0c671acc0502ea0b3693cafb",
        "eadf58e6beaaa16c000000000000000000000000000000000000000000000000",
        "0000000000000000000000000000000000000000000000000000000000000000",
        "00000000000000000000000000000000000000000000000000000000000000e4",
        "9061b92300000000000000000000000000000000000000000000000000000000",
        "0000004000000000000000000000000000000000000000000000000000000000",
        "0000008000000000000000000000000000000000000000000000000000000000",
        "000000150f6f6666636861696e6578616d706c65036574680000000000000000",
        "0000000000000000000000000000000000000000000000000000000000000000",
        "000000243b3b57de42041b0018edd29d7c17154b0c671acc0502ea0b3693cafb",
        "eadf58e6beaaa16c000000000000000000000000000000000000000000000000",
        "0000000000000000000000000000000000000000000000000000000000000000",
    );

    fn to_bytes(hex: &str) -> Vec<u8> {
        prefixed_hex_string_to_bytes(format!("0x{hex}").as_bytes()).expect("hex")
    }

    fn to_hex(bytes: &[u8]) -> String {
        let mut out = String::from("0x");
        for b in bytes {
            out.push_str(&format!("{b:02x}"));
        }
        out
    }

    #[test]
    fn offchain_lookup() {
        let bytes = to_bytes(OFFCHAIN_LOOKUP_RESPONSE);
        let (selector, args) = extract_function_selector_and_args_from_call(&bytes).expect("call");
        assert_eq!(to_hex(selector), "0x556f1830");
        let address = extract_address_from_tuple(args, 0).expect("address");
        assert_eq!(
            address.to_hex(),
            "0xc1735677a60884abbcf72295e88d47764beda282"
        );
        assert_eq!(
            extract_string_array_from_tuple(args, 1),
            Some(vec![
                "https://offchain-resolver-example.uc.r.appspot.com/{sender}/{data}.json"
                    .to_string()
            ])
        );
        let call_data = extract_bytes_from_tuple(args, 2).expect("call data");
        assert!(to_hex(&call_data).starts_with("0x9061b923"));
        assert_eq!(
            extract_fixed_bytes_from_tuple::<4>(args, 3),
            Some([0xf4, 0xd4, 0xd2, 0xf8])
        );
        let extra_data = extract_bytes_from_tuple(args, 4).expect("extra data");
        assert_eq!(extra_data, call_data);
    }

    #[test]
    fn offchain_lookup_by_1_no_crash() {
        let bytes_base = to_bytes(OFFCHAIN_LOOKUP_RESPONSE);
        for i in 0..bytes_base.len() {
            for d in [-1i16, 1] {
                let mut bytes = bytes_base.clone();
                bytes[i] = bytes[i].wrapping_add(d as u8);
                let (_, args) = extract_function_selector_and_args_from_call(&bytes).expect("call");
                let _ = extract_address_from_tuple(args, 0);
                let _ = extract_string_array_from_tuple(args, 1);
                let _ = extract_bytes_from_tuple(args, 2);
                let _ = extract_fixed_bytes_from_tuple::<4>(args, 3);
                let _ = extract_bytes_from_tuple(args, 4);
            }
        }
    }

    #[test]
    fn selector_and_args_edges() {
        let bytes = [0x01, 0x02, 0x03, 0x04];
        let (selector, args) = extract_function_selector_and_args_from_call(&bytes).expect("call");
        assert_eq!(selector, &bytes);
        assert!(args.is_empty());
        assert!(extract_function_selector_and_args_from_call(&[1, 2, 3]).is_none());
        assert!(extract_function_selector_and_args_from_call(&[1, 2, 3, 4, 5]).is_none());
        assert!(extract_function_selector_and_args_from_call(&[]).is_none());
    }

    #[test]
    fn extract_address_edges() {
        let bytes = to_bytes("000000000000000000000000c1735677a60884abbcf72295e88d47764beda282");
        assert_eq!(
            extract_address(&bytes).expect("address").to_hex(),
            "0xc1735677a60884abbcf72295e88d47764beda282"
        );
        let missing = to_bytes("0000000000000000000000c1735677a60884abbcf72295e88d47764beda282");
        assert!(extract_address(&missing).is_none());
        let extra = to_bytes("000000000000000000000000c1735677a60884abbcf72295e88d47764beda28200");
        assert!(extract_address(&extra).is_none());
        assert!(extract_address(&[]).is_none());
    }

    #[test]
    fn tuple_encoder_round_trip() {
        let address =
            EthAddress::from_0x_hex("0xc1735677a60884abbcf72295e88d47764beda282").expect("address");
        let mut encoder = TupleEncoder::new();
        encoder
            .add_address(&address)
            .add_uint256(Uint256::from_u64(0xa0))
            .add_string("hello")
            .add_string_array(&["a".to_string(), "bc".to_string()])
            .add_bytes(&[1, 2, 3])
            .add_fixed_bytes(&[0xf4, 0xd4, 0xd2, 0xf8]);
        let encoded = encoder.encode_with_selector(&[0x55, 0x6f, 0x18, 0x30]);
        let (selector, args) =
            extract_function_selector_and_args_from_call(&encoded).expect("call");
        assert_eq!(selector, &[0x55, 0x6f, 0x18, 0x30]);
        assert_eq!(
            extract_address_from_tuple(args, 0)
                .expect("address")
                .to_hex(),
            address.to_hex()
        );
        assert_eq!(
            extract_string_from_tuple(args, 2),
            Some("hello".to_string())
        );
        assert_eq!(
            extract_string_array_from_tuple(args, 3),
            Some(vec!["a".to_string(), "bc".to_string()])
        );
        assert_eq!(extract_bytes_from_tuple(args, 4), Some(vec![1, 2, 3]));
        assert_eq!(
            extract_fixed_bytes_from_tuple::<4>(args, 5),
            Some([0xf4, 0xd4, 0xd2, 0xf8])
        );
    }

    #[test]
    fn bool_bytes_array_round_trip_via_encode_tuple() {
        // (bool, bytes) tuple as ExtractBoolAndBytes reads it:
        // bool row, offset row, bytes tail.
        let mut data = Vec::new();
        append_row_uint256(&mut data, Uint256::from_u64(1));
        append_row_uint256(&mut data, Uint256::from_u64(64));
        append_bytes(&mut data, &[9, 8, 7]);
        assert_eq!(extract_bool_and_bytes(&data), Some((true, vec![9, 8, 7])));

        let call = encode_call(&[0x01, 0x02, 0x03, 0x04], b"ab", b"cde");
        let (_, args) = extract_function_selector_and_args_from_call(&call).expect("call");
        assert_eq!(extract_bytes_from_tuple(args, 0), Some(b"ab".to_vec()));
        assert_eq!(extract_bytes_from_tuple(args, 1), Some(b"cde".to_vec()));
    }

    #[test]
    fn type_builders() {
        assert_eq!(address_type().kind, TypeKind::Address);
        assert_eq!(uint_type(8).m, Some(8));
        assert_eq!(uint256_type().m, Some(256));
        assert_eq!(bool_type().kind, TypeKind::Bool);
        assert_eq!(bytes_type().m, None);
        assert_eq!(fixed_bytes_type(4).m, Some(4));
        assert_eq!(string_type().kind, TypeKind::String);
        let mut array = array_builder();
        array.set_array_type(string_type());
        let array = array.build();
        assert_eq!(array.kind, TypeKind::Array);
        assert_eq!(array.array_type.expect("elem").kind, TypeKind::String);
        assert_eq!(fixed_array_builder(3).build().m, Some(3));
        let mut tuple = tuple_builder();
        tuple.add_tuple_type(address_type());
        tuple.add_tuple_type(uint256_type());
        assert_eq!(tuple.build().tuple_types.len(), 2);
    }

    #[test]
    #[should_panic(expected = "Invalid M for uint<M> type: 7")]
    fn uint_type_rejects_bad_m() {
        let _ = uint_type(7);
    }
}
