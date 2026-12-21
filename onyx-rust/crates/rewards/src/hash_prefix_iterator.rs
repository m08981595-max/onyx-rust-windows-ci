// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! مكرِّر بادئات hash — ترجمة إلى Rust من brave-core
//! (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملف:
//! - `components/brave_rewards/core/engine/hash_prefix_iterator.h`
//!
//! مكرِّر عشوائي الوصول فوق بادئات ثابتة الحجم في قائمة
//! غير مضغوطة، صالح للبحث الثنائي كما في تعليق الأصل.
//! محلي بحت فوق بايتات في الذاكرة.
//!
//! ## عيب مطابقة صريح
//! - `PrefixAt(index)` في الأصل يتجاهل وسيطه ويستعمل
//!   `index_` دائمًا، فـ`operator[]` في الأصل يعيد بادئة
//!   الموضع الحالي مهما كان الإزاحة. هذا عيب في الأصل لا
//!   سلوك مقصود (لا مستدعٍ لـ`operator[]` في اللقطة؛
//!   الاستعمال الوحيد بحث ثنائي بـ`operator*` و`operator-`
//!   والمقارنات في `hash_prefix_store.cc`). هنا
//!   [`HashPrefixIterator::prefix_at`] يحترم وسيطه،
//!   والانحراف مسجل صراحة لا مخفي.
//! - تجاوز حدود البيانات في الأصل سلوك غير معرّف
//!   (`string_view::substr` يرمي/ينهار)؛ هنا شرائح Rust
//!   تنهار بفحص حدود عند القراءة خارج النطاق.

use std::cmp::Ordering;

/// يقابل `brave_rewards::internal::HashPrefixIterator`.
#[derive(Debug, Clone, Copy)]
pub struct HashPrefixIterator<'a> {
    data: &'a [u8],
    index: usize,
    size: usize,
}

impl<'a> HashPrefixIterator<'a> {
    /// يقابل المنشئ `(data, index, size)`.
    pub fn new(data: &'a [u8], index: usize, size: usize) -> Self {
        Self { data, index, size }
    }

    /// موضع المكرِّر الحالي (`index_`).
    pub fn index(&self) -> usize {
        self.index
    }

    /// حجم البادئة الواحدة (`size_`).
    pub fn prefix_size(&self) -> usize {
        self.size
    }

    /// يقابل `PrefixAt(index)` مع إصلاح تجاهل الوسيط
    /// (انظر رأس الملف).
    pub fn prefix_at(&self, index: usize) -> &'a [u8] {
        &self.data[index * self.size..(index + 1) * self.size]
    }

    /// يقابل `operator*`.
    pub fn current(&self) -> &'a [u8] {
        self.prefix_at(self.index)
    }

    /// يقابل `operator[](rhs)`.
    pub fn offset(&self, rhs: isize) -> &'a [u8] {
        self.prefix_at(self.index.wrapping_add_signed(rhs))
    }

    /// يقابل `operator+=(rhs)` / `operator-=(rhs)` بإشارة.
    pub fn advance(&mut self, rhs: isize) {
        self.index = self.index.wrapping_add_signed(rhs);
    }
}

impl<'a> Iterator for HashPrefixIterator<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        if self.size == 0 || (self.index + 1) * self.size > self.data.len() {
            return None;
        }
        let item = self.current();
        self.index += 1;
        Some(item)
    }
}

impl std::ops::Add<isize> for HashPrefixIterator<'_> {
    type Output = Self;
    /// يقابل `operator+(int)`.
    fn add(self, rhs: isize) -> Self {
        Self {
            index: self.index.wrapping_add_signed(rhs),
            ..self
        }
    }
}

impl std::ops::Sub<isize> for HashPrefixIterator<'_> {
    type Output = Self;
    /// يقابل `operator-(int)`.
    fn sub(self, rhs: isize) -> Self {
        self + (-rhs)
    }
}

impl std::ops::Sub for HashPrefixIterator<'_> {
    type Output = isize;
    /// يقابل `operator-(HashPrefixIterator)`: فرق الموضعين.
    fn sub(self, rhs: Self) -> isize {
        self.index as isize - rhs.index as isize
    }
}

// المقارنات في الأصل على `index_` وحده.
impl PartialEq for HashPrefixIterator<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}
impl Eq for HashPrefixIterator<'_> {}
impl PartialOrd for HashPrefixIterator<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for HashPrefixIterator<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.index.cmp(&other.index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iterates_fixed_size_prefixes() {
        let data = b"aaaabbbbcccc";
        let it = HashPrefixIterator::new(data, 0, 4);
        assert_eq!(it.current(), b"aaaa");
        assert_eq!(it.offset(2), b"cccc");
        assert_eq!(it.prefix_at(1), b"bbbb");
        assert_eq!(
            it.collect::<Vec<_>>(),
            vec![&b"aaaa"[..], &b"bbbb"[..], &b"cccc"[..]]
        );
    }

    #[test]
    fn arithmetic_and_ordering_on_index() {
        let data = b"aaaabbbbcccc";
        let begin = HashPrefixIterator::new(data, 0, 4);
        let end = HashPrefixIterator::new(data, 3, 4);
        assert_eq!(end - begin, 3);
        assert!(begin < end && end > begin && begin <= begin && begin >= begin);
        assert_eq!(begin + 2, HashPrefixIterator::new(data, 2, 4));
        assert_eq!(end - 1, HashPrefixIterator::new(data, 2, 4));
        let mut it = begin;
        it.advance(1);
        assert_eq!(it.current(), b"bbbb");
        it.advance(-1);
        assert_eq!(it, begin);
    }

    #[test]
    fn binary_search_over_iterator_range() {
        // الاستعمال الأصلي الوحيد: بحث ثنائي في قائمة مرتبة.
        let data = b"\x00\x00\x00\x01\x00\x00\x00\x02\x00\x00\x00\x03";
        let count = data.len() / 4;
        let found = |needle: &[u8]| {
            let (mut lo, mut hi) = (0usize, count);
            while lo < hi {
                let mid = (lo + hi) / 2;
                match HashPrefixIterator::new(data, mid, 4).current().cmp(needle) {
                    Ordering::Less => lo = mid + 1,
                    Ordering::Greater => hi = mid,
                    Ordering::Equal => return true,
                }
            }
            false
        };
        assert!(found(&[0, 0, 0, 2]));
        assert!(!found(&[0, 0, 0, 9]));
    }
}
