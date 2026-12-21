// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تيار تسلسل معاملات Bitcoin-like — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_wallet/common/btc_like_serializer_stream.h`
//! - `components/brave_wallet/common/btc_like_serializer_stream.cc`
//!
//! باختبارات `btc_like_serializer_stream_unittest.cc`
//! منعكسة حالة بحالة أسفل الملف. محلي بحت: بناء بايتات
//! معاملة في الذاكرة فقط، لا توقيع ولا بثّ ولا وجهة شبكية.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `Push16/32/64` في الأصل `base::byte_span_from_ref`
//!   أي ترتيب بايتات المضيف الأصلي؛ اختبارات الأصل نفسها
//!   مسماة `AsLE` وتفترض مضيفًا little-endian. هنا
//!   `to_le_bytes` صراحة بنفس عقد الاختبارات على أي مضيف
//!   — اختلاف عن الأصل على مضيف big-endian افتراضي فقط،
//!   وهو ما تريده صيغة Bitcoin أصلًا.
//! - `Take() &&` يقابلها [`BtcLikeSerializerStream::take`]
//!   باستهلاك `self` كما الأصل.

/// يقابل `brave_wallet::BtcLikeSerializerStream`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BtcLikeSerializerStream {
    data: Vec<u8>,
}

impl BtcLikeSerializerStream {
    /// يقابل المنشئ الافتراضي.
    pub fn new() -> Self {
        Self::default()
    }

    /// يقابل `Push8`.
    pub fn push8(&mut self, i: u8) {
        self.push_bytes(&[i]);
    }

    /// يقابل `Push16` (little-endian؛ انظر رأس الوحدة).
    pub fn push16(&mut self, i: u16) {
        self.push_bytes(&i.to_le_bytes());
    }

    /// يقابل `Push32` (little-endian؛ انظر رأس الوحدة).
    pub fn push32(&mut self, i: u32) {
        self.push_bytes(&i.to_le_bytes());
    }

    /// يقابل `Push64` (little-endian؛ انظر رأس الوحدة).
    pub fn push64(&mut self, i: u64) {
        self.push_bytes(&i.to_le_bytes());
    }

    // https://developer.bitcoin.org/reference/transactions.html#compactsize-unsigned-integers
    /// يقابل `PushCompactSize` بحدوده الأربعة كما الأصل.
    pub fn push_compact_size(&mut self, i: u64) {
        if i < 0xfd {
            self.push8(i as u8);
        } else if i <= 0xffff {
            self.push8(0xfd);
            self.push16(i as u16);
        } else if i <= 0xffff_ffff {
            self.push8(0xfe);
            self.push32(i as u32);
        } else {
            self.push8(0xff);
            self.push64(i);
        }
    }

    /// يقابل `PushSizeAndBytes`.
    pub fn push_size_and_bytes(&mut self, bytes: &[u8]) {
        self.push_compact_size(bytes.len() as u64);
        self.push_bytes(bytes);
    }

    /// يقابل `PushBytes`.
    pub fn push_bytes(&mut self, bytes: &[u8]) {
        self.data.extend_from_slice(bytes);
    }

    /// يقابل `PushBytesReversed`.
    pub fn push_bytes_reversed(&mut self, bytes: &[u8]) {
        self.data.extend(bytes.iter().rev().copied());
    }

    /// يقابل `Take() &&`: أخذ البايتات باستهلاك التيار.
    pub fn take(self) -> Vec<u8> {
        self.data
    }

    /// يقابل `data()`.
    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_utils::to_hex_unprefixed;

    fn hex(stream: &BtcLikeSerializerStream) -> String {
        to_hex_unprefixed(stream.data()).to_uppercase()
    }

    // Push8AsLE في الأصل.
    #[test]
    fn push8_as_le() {
        let mut stream = BtcLikeSerializerStream::new();
        stream.push8(0xab);
        assert_eq!(hex(&stream), "AB");
        stream.push8(0x12);
        assert_eq!(hex(&stream), "AB12");
        assert_eq!(stream.data().len(), 2);
    }

    // Push16AsLE في الأصل.
    #[test]
    fn push16_as_le() {
        let mut stream = BtcLikeSerializerStream::new();
        stream.push16(0xab);
        assert_eq!(hex(&stream), "AB00");
        stream.push16(0x1234);
        assert_eq!(hex(&stream), "AB003412");
        assert_eq!(stream.data().len(), 4);
    }

    // Push32AsLE في الأصل.
    #[test]
    fn push32_as_le() {
        let mut stream = BtcLikeSerializerStream::new();
        stream.push32(0xabcd);
        assert_eq!(hex(&stream), "CDAB0000");
        stream.push32(0x1234_5678);
        assert_eq!(hex(&stream), "CDAB000078563412");
        assert_eq!(stream.data().len(), 8);
    }

    // Push64AsLE في الأصل.
    #[test]
    fn push64_as_le() {
        let mut stream = BtcLikeSerializerStream::new();
        stream.push64(0xabcd);
        assert_eq!(hex(&stream), "CDAB000000000000");
        stream.push64(0x1234_5678_90ab_cdef);
        assert_eq!(hex(&stream), "CDAB000000000000EFCDAB9078563412");
        assert_eq!(stream.data().len(), 16);
    }

    // PushCompactSize في الأصل.
    #[test]
    fn push_compact_size() {
        let mut stream = BtcLikeSerializerStream::new();
        stream.push_compact_size(0xab);
        assert_eq!(hex(&stream), "AB");
        stream.push_compact_size(0xabcd);
        assert_eq!(hex(&stream), "ABFDCDAB");
        stream.push_compact_size(0xabcd_ef01);
        assert_eq!(hex(&stream), "ABFDCDABFE01EFCDAB");
        stream.push_compact_size(0xabcd_ef01_2345_6789);
        assert_eq!(hex(&stream), "ABFDCDABFE01EFCDABFF8967452301EFCDAB");
        assert_eq!(stream.data().len(), 18);
    }

    // PushCompactSizeBoundaries في الأصل.
    #[test]
    fn push_compact_size_boundaries() {
        let cases: [(u64, &str); 8] = [
            (0, "00"),
            (0xfc, "FC"),
            (0xfd, "FDFD00"),
            (0xfe, "FDFE00"),
            (0xffff, "FDFFFF"),
            (0x1_0000, "FE00000100"),
            (0xffff_ffff, "FEFFFFFFFF"),
            (0x1_0000_0000, "FF0000000001000000"),
        ];
        for (value, expected_hex) in cases {
            let mut stream = BtcLikeSerializerStream::new();
            stream.push_compact_size(value);
            assert_eq!(hex(&stream), expected_hex, "{value}");
        }
    }

    // PushSizeAndBytesBoundaries في الأصل.
    #[test]
    fn push_size_and_bytes_boundaries() {
        let cases: [(usize, &str); 4] = [
            (0, "00"),
            (0xfc, "FC"),
            (0xfd, "FDFD00"),
            (0xffff, "FDFFFF"),
        ];
        for (size, expected_prefix_hex) in cases {
            let bytes = vec![0xab; size];
            let mut stream = BtcLikeSerializerStream::new();
            stream.push_size_and_bytes(&bytes);
            let prefix_size = expected_prefix_hex.len() / 2;
            assert_eq!(stream.data().len(), prefix_size + size, "{size}");
            assert_eq!(
                to_hex_unprefixed(&stream.data()[..prefix_size]).to_uppercase(),
                expected_prefix_hex,
                "{size}"
            );
            assert!(
                stream.data()[prefix_size..].iter().all(|c| *c == 0xab),
                "{size}"
            );
        }
    }

    // PushSizeAndBytes في الأصل بحالاته الثلاث.
    #[test]
    fn push_size_and_bytes() {
        let mut stream = BtcLikeSerializerStream::new();
        stream.push_size_and_bytes(&vec![0xab; 10]);
        assert_eq!(stream.data().len(), 11);
        assert_eq!(to_hex_unprefixed(&stream.data()[..1]).to_uppercase(), "0A");
        assert!(stream.data()[1..].iter().all(|c| *c == 0xab));

        let mut stream = BtcLikeSerializerStream::new();
        stream.push_size_and_bytes(&vec![0xcd; 300]);
        assert_eq!(stream.data().len(), 303);
        assert_eq!(
            to_hex_unprefixed(&stream.data()[..3]).to_uppercase(),
            "FD2C01"
        );
        assert!(stream.data()[3..].iter().all(|c| *c == 0xcd));

        let mut stream = BtcLikeSerializerStream::new();
        stream.push_size_and_bytes(&vec![0xef; 0x10000]);
        assert_eq!(stream.data().len(), 65541);
        assert_eq!(
            to_hex_unprefixed(&stream.data()[..5]).to_uppercase(),
            "FE00000100"
        );
        assert!(stream.data()[5..].iter().all(|c| *c == 0xef));
    }

    // PushBytes في الأصل.
    #[test]
    fn push_bytes() {
        let mut stream = BtcLikeSerializerStream::new();
        stream.push_bytes(&[0x01, 0x02, 0xab, 0xcd, 0xef]);
        assert_eq!(hex(&stream), "0102ABCDEF");
        assert_eq!(stream.data().len(), 5);
    }

    // PushBytesReversed في الأصل.
    #[test]
    fn push_bytes_reversed() {
        let mut stream = BtcLikeSerializerStream::new();
        stream.push_bytes_reversed(&[0x01, 0x02, 0xab, 0xcd, 0xef]);
        assert_eq!(hex(&stream), "EFCDAB0201");
        assert_eq!(stream.data().len(), 5);
    }

    // NoVectorInCtor في الأصل، مع take الاستهلاكي في آخره.
    #[test]
    fn no_vector_in_ctor() {
        let mut stream = BtcLikeSerializerStream::new();
        let bytes = [0x01, 0x02, 0xab, 0xcd, 0xef];
        stream.push8(0xab);
        assert_eq!(stream.data().len(), 1);
        stream.push16(0xab);
        assert_eq!(stream.data().len(), 3);
        stream.push32(0x1234_5678);
        assert_eq!(stream.data().len(), 7);
        stream.push64(0xabcd);
        assert_eq!(stream.data().len(), 15);
        stream.push_bytes(&bytes);
        assert_eq!(stream.data().len(), 20);
        stream.push_bytes_reversed(&bytes);
        assert_eq!(stream.data().len(), 25);
        stream.push_size_and_bytes(&bytes);
        assert_eq!(stream.data().len(), 31);
        stream.push_compact_size(0xabcd_ef01);
        assert_eq!(stream.data().len(), 36);
        assert_eq!(stream.take().len(), 36);
    }
}
