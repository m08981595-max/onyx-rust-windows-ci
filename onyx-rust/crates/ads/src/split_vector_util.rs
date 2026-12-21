// Copyright (c) 2019 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تقسيم متجه إلى قطع — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف:
//! `components/brave_ads/core/internal/common/algorithm/split_vector_util.h`
//! باختبارات `split_vector_util_unittest.cc` منعكسة حالة
//! بحالة أسفل الملف. محلي بحت بلا وجهات.
//!
//! ## حدود الربط
//! - `CHECK_NE(0, chunk_size)` إيقاف فوري كما الأصل؛
//!   حجم قطعة سالب في الأصل سلوكه غير معرّف عمليًا
//!   (حجز ضخم/مسافة سالبة)، هنا إيقاف صريح أيضًا بدل
//!   اختراع معنى — انحراف حدّي مسجل لمدخل لا ينتجه
//!   مستدعو الأصل.

/// يقابل `SplitVector`: قطع متتالية بحجم `chunk_size`
/// والأخيرة بالباقي، والفارغ يرجع فارغًا.
pub fn split_vector<T: Clone>(elements: &[T], chunk_size: i32) -> Vec<Vec<T>> {
    assert_ne!(0, chunk_size, "CHECK_NE(0, chunk_size)");
    assert!(chunk_size > 0, "chunk_size سالب: لا معنى له في الأصل");
    let chunk_size = chunk_size as usize;

    let mut result = Vec::with_capacity(elements.len().div_ceil(chunk_size));
    let mut begin = 0;
    while begin < elements.len() {
        let next = if elements.len() - begin >= chunk_size {
            begin + chunk_size
        } else {
            elements.len()
        };
        result.push(elements[begin..next].to_vec());
        begin = next;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(count: usize) -> Vec<String> {
        (1..=count).map(|i| format!("item {i}")).collect()
    }

    /// يعكس `SplitVectorIntoSingleChunk`.
    #[test]
    fn split_into_single_chunk() {
        let elements = split_vector(&items(6), 6);
        assert_eq!(elements.len(), 1);
    }

    /// يعكس
    /// `SplitVectorIntoSingleChunkWhenChunkSizeIsLargerThanVectorSize`.
    #[test]
    fn split_into_single_chunk_when_chunk_larger() {
        let element = items(6);
        assert_eq!(vec![element.clone()], split_vector(&element, 7));
    }

    /// يعكس `SplitVectorIntoMultipleEvenChunks`.
    #[test]
    fn split_into_multiple_even_chunks() {
        let expected: Vec<Vec<String>> = vec![
            items(3),
            vec![
                "item 4".to_string(),
                "item 5".to_string(),
                "item 6".to_string(),
            ],
        ];
        assert_eq!(expected, split_vector(&items(6), 3));
    }

    /// يعكس `SplitVectorIntoMultipleUnevenChunks`.
    #[test]
    fn split_into_multiple_uneven_chunks() {
        let expected: Vec<Vec<String>> =
            vec![items(3), vec!["item 4".to_string(), "item 5".to_string()]];
        assert_eq!(expected, split_vector(&items(5), 3));
    }

    /// يعكس `SplitEmptyVector`.
    #[test]
    fn split_empty_vector() {
        let element: Vec<String> = Vec::new();
        assert!(split_vector(&element, 5).is_empty());
    }
}
