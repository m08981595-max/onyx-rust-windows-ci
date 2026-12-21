// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! قارئ قائمة بادئات الناشرين — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_rewards/core/engine/publisher/prefix_list_reader.h`
//! - `components/brave_rewards/core/engine/publisher/prefix_list_reader.cc`
//! - رسالة `PublisherPrefixList` من
//!   `.../publisher/protos/publisher_prefix_list.proto`
//!
//! باختبارات تعكس حالات `prefix_list_reader_unittest.cc`
//! (مدخل صالح، أخطاء الحجم/الضغط/الترتيب، Brotli عبر
//! حدّ). تحليل ملف محلي بحت؛ جلب القائمة من خادم
//! بوابته خدمتنا الخاصة، لا وجهة هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - مكتبة protobuf خارج اللقطة؛ مفكك wire أدنى
//!   لحقول الرسالة الأربعة (varint ‏1/2/3 وبايتات 4)
//!   مع تخطي الحقول المجهولة كما proto3، ورفض
//!   البنية الفاسدة بـ`InvalidProtobufMessage`.
//! - فك Brotli (`DecodeBrotliString`) حدّ مضيف
//!   محقون؛ بلا مفكك يُرفض المضغوط بـ
//!   `UnableToDecompress` كما فشل الفك في الأصل.
//! - فحص الترتيب في الأصل لأول خمس مقارنات فقط؛
//!   محفوظ حرفيًا لا فحص كامل.

use crate::hash_prefix_iterator::HashPrefixIterator;
use crate::prefix_util::{K_MAX_PREFIX_SIZE, K_MIN_PREFIX_SIZE};

// Parses publisher prefix list files and exposes iterators over the
// prefixes stored in the list (تعليق الأصل حرفيًا)
/// يقابل `PrefixListReader`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixListReader {
    prefix_size: usize,
    prefixes: Vec<u8>,
}

/// يقابل `PrefixListReader::ParseError` بقيمه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ParseError {
    None = 0,
    InvalidProtobufMessage = 1,
    InvalidPrefixSize = 2,
    InvalidUncompressedSize = 3,
    UnknownCompressionType = 4,
    UnableToDecompress = 5,
    PrefixesNotSorted = 6,
}

/// حدّ فك Brotli عند المضيف.
pub type BrotliDecoder<'a> = dyn FnMut(&[u8], usize) -> Option<Vec<u8>> + 'a;

impl Default for PrefixListReader {
    fn default() -> Self {
        Self::new()
    }
}

impl PrefixListReader {
    pub fn new() -> Self {
        Self {
            prefix_size: K_MIN_PREFIX_SIZE,
            prefixes: Vec::new(),
        }
    }

    // Parses a publisher list message and returns a value indicating
    // whether the message was valid (تعليق الأصل حرفيًا).
    /// يقابل `Parse`؛ `decode_brotli` حدّ المضيف
    /// (مدخل مضغوط وحجم متوقع ← مفكوك أو فشل).
    pub fn parse(
        &mut self,
        contents: &[u8],
        decode_brotli: &mut BrotliDecoder<'_>,
    ) -> ParseError {
        let Some(message) = parse_prefix_list_message(contents) else {
            return ParseError::InvalidProtobufMessage;
        };

        let prefix_size = message.prefix_size as usize;
        if !(K_MIN_PREFIX_SIZE..=K_MAX_PREFIX_SIZE).contains(&prefix_size) {
            return ParseError::InvalidPrefixSize;
        }

        let uncompressed_size = message.uncompressed_size as usize;
        if uncompressed_size == 0 {
            return ParseError::InvalidUncompressedSize;
        }

        let uncompressed = match message.compression_type {
            // NO_COMPRESSION
            0 => message.prefixes,
            // BROTLI_COMPRESSION
            1 => {
                let Some(decoded) = decode_brotli(&message.prefixes, uncompressed_size) else {
                    return ParseError::UnableToDecompress;
                };
                decoded
            }
            _ => return ParseError::UnknownCompressionType,
        };

        if uncompressed.len() % prefix_size != 0 {
            return ParseError::InvalidUncompressedSize;
        }

        self.prefixes = uncompressed;
        self.prefix_size = prefix_size;

        // Perform a quick sanity check that the first few prefixes are in
        // order. (تعليق الأصل حرفيًا)
        let count = self.size();
        if count > 0 {
            for i in 0..5 {
                if i + 1 >= count {
                    break;
                }
                let current = &self.prefixes[i * prefix_size..(i + 1) * prefix_size];
                let next = &self.prefixes[(i + 1) * prefix_size..(i + 2) * prefix_size];
                if current > next {
                    self.prefixes = Vec::new();
                    return ParseError::PrefixesNotSorted;
                }
            }
        }

        ParseError::None
    }

    pub fn begin(&self) -> HashPrefixIterator<'_> {
        HashPrefixIterator::new(&self.prefixes, 0, self.prefix_size)
    }

    pub fn end(&self) -> HashPrefixIterator<'_> {
        HashPrefixIterator::new(&self.prefixes, self.size(), self.prefix_size)
    }

    // Returns the hash prefix size. (تعليق الأصل)
    pub fn prefix_size(&self) -> usize {
        self.prefix_size
    }

    // Returns the entire raw prefix list. (تعليق الأصل)
    pub fn prefixes(&self) -> &[u8] {
        &self.prefixes
    }

    // Returns the number of prefixes in the list (تعليق الأصل)
    pub fn size(&self) -> usize {
        self.prefixes.len() / self.prefix_size
    }

    // Returns true if the prefix list is empty (تعليق الأصل)
    pub fn empty(&self) -> bool {
        self.size() == 0
    }
}

struct PrefixListMessage {
    prefix_size: u32,
    compression_type: i32,
    uncompressed_size: u32,
    prefixes: Vec<u8>,
}

fn read_varint(contents: &[u8], pos: &mut usize) -> Option<u64> {
    let mut result = 0u64;
    let mut shift = 0;
    loop {
        let byte = *contents.get(*pos)?;
        *pos += 1;
        result |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(result);
        }
        shift += 7;
        if shift >= 64 {
            return None;
        }
    }
}

/// مفكك wire أدنى لرسالة `PublisherPrefixList`
/// (انظر رأس الوحدة).
fn parse_prefix_list_message(contents: &[u8]) -> Option<PrefixListMessage> {
    let mut message = PrefixListMessage {
        prefix_size: 0,
        compression_type: 0,
        uncompressed_size: 0,
        prefixes: Vec::new(),
    };
    let mut pos = 0;
    while pos < contents.len() {
        let tag = read_varint(contents, &mut pos)?;
        let field = tag >> 3;
        let wire_type = tag & 0x7;
        match (field, wire_type) {
            (1, 0) => message.prefix_size = read_varint(contents, &mut pos)? as u32,
            (2, 0) => message.compression_type = read_varint(contents, &mut pos)? as i32,
            (3, 0) => message.uncompressed_size = read_varint(contents, &mut pos)? as u32,
            (4, 2) => {
                let len = read_varint(contents, &mut pos)? as usize;
                let end = pos.checked_add(len)?;
                message.prefixes = contents.get(pos..end)?.to_vec();
                pos = end;
            }
            // حقول مجهولة تُتخطى كما proto3.
            (_, 0) => {
                read_varint(contents, &mut pos)?;
            }
            (_, 2) => {
                let len = read_varint(contents, &mut pos)? as usize;
                pos = pos.checked_add(len)?;
                if pos > contents.len() {
                    return None;
                }
            }
            (_, 1) => pos = pos.checked_add(8)?,
            (_, 5) => pos = pos.checked_add(4)?,
            _ => return None,
        }
        if pos > contents.len() {
            return None;
        }
    }
    Some(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_message(
        prefix_size: u32,
        compression_type: u32,
        uncompressed_size: u32,
        prefixes: &[u8],
    ) -> Vec<u8> {
        fn varint(out: &mut Vec<u8>, mut value: u64) {
            loop {
                let byte = (value & 0x7f) as u8;
                value >>= 7;
                if value == 0 {
                    out.push(byte);
                    break;
                }
                out.push(byte | 0x80);
            }
        }
        let mut out = Vec::new();
        out.push(0x08);
        varint(&mut out, u64::from(prefix_size));
        out.push(0x10);
        varint(&mut out, u64::from(compression_type));
        out.push(0x18);
        varint(&mut out, u64::from(uncompressed_size));
        out.push(0x22);
        varint(&mut out, prefixes.len() as u64);
        out.extend_from_slice(prefixes);
        out
    }

    fn no_brotli() -> impl FnMut(&[u8], usize) -> Option<Vec<u8>> {
        |_, _| None
    }

    #[test]
    fn valid_input() {
        let prefixes: Vec<u8> = (0..12u8).collect();
        let contents = encode_message(4, 0, 12, &prefixes);
        let mut reader = PrefixListReader::new();
        assert!(reader.empty());
        assert_eq!(reader.parse(&contents, &mut no_brotli()), ParseError::None);
        assert_eq!(reader.prefix_size(), 4);
        assert_eq!(reader.size(), 3);
        assert_eq!(reader.prefixes(), prefixes.as_slice());
    }

    #[test]
    fn invalid_inputs() {
        let mut reader = PrefixListReader::new();
        // protobuf فاسد
        assert_eq!(
            reader.parse(&[0xff], &mut no_brotli()),
            ParseError::InvalidProtobufMessage
        );
        // حجم بادئة خارج [4, 32]
        assert_eq!(
            reader.parse(&encode_message(3, 0, 3, &[1, 2, 3]), &mut no_brotli()),
            ParseError::InvalidPrefixSize
        );
        assert_eq!(
            reader.parse(&encode_message(33, 0, 33, &[0; 33]), &mut no_brotli()),
            ParseError::InvalidPrefixSize
        );
        // حجم مفكوك صفر
        assert_eq!(
            reader.parse(&encode_message(4, 0, 0, &[]), &mut no_brotli()),
            ParseError::InvalidUncompressedSize
        );
        // طول لا يقبل القسمة على حجم البادئة
        assert_eq!(
            reader.parse(&encode_message(4, 0, 5, &[1, 2, 3, 4, 5]), &mut no_brotli()),
            ParseError::InvalidUncompressedSize
        );
        // نوع ضغط مجهول
        assert_eq!(
            reader.parse(&encode_message(4, 7, 4, &[1, 2, 3, 4]), &mut no_brotli()),
            ParseError::UnknownCompressionType
        );
        // غير مرتب في أول خمس مقارنات
        let unsorted = [9, 9, 9, 9, 1, 1, 1, 1];
        assert_eq!(
            reader.parse(&encode_message(4, 0, 8, &unsorted), &mut no_brotli()),
            ParseError::PrefixesNotSorted
        );
        assert!(reader.empty());
    }

    #[test]
    fn brotli_via_boundary() {
        let contents = encode_message(4, 1, 8, &[0xaa, 0xbb]);
        let mut reader = PrefixListReader::new();
        // فشل الفك
        assert_eq!(
            reader.parse(&contents, &mut no_brotli()),
            ParseError::UnableToDecompress
        );
        // نجاح الفك عند المضيف
        let mut decoder = |input: &[u8], size: usize| {
            assert_eq!(input, [0xaa, 0xbb]);
            assert_eq!(size, 8);
            Some(vec![1, 2, 3, 4, 5, 6, 7, 8])
        };
        assert_eq!(reader.parse(&contents, &mut decoder), ParseError::None);
        assert_eq!(reader.size(), 2);
    }
}
