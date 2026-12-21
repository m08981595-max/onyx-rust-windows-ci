// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! أنواع خرائط الناشرين ونسخها — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/common/types.{h,cc}`
//!
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا. نسخ محلي خالص لخرائط وصلت أصلًا؛
//! لا جلب ناشرين ولا وجهة هنا.
//!
//! ## حدود الربط
//! - `mojom::PublisherPtr` و`Clone()` عليه: نوع عام `T:
//!   Clone` بموضعه، فنمذجة الـmojom نفسها لم تُترجم بعد
//!   وكل قيمة تُنسخ نسخًا عميقًا بقدر `Clone` نوعها كما
//!   `value.Clone()` في الأصل.
//! - `absl::flat_hash_map` تجوالها غير مرتب و
//!   `base::flat_map` مرتبة بالمفتاح؛ هنا `HashMap` و
//!   `BTreeMap` بنفس العقدين. بناء الأصل من أزواج دفعة
//!   واحدة O(N log N) لا إدخال متكرر — هنا جمع مباشر
//!   للمخرجات المرتبة.

use std::collections::{BTreeMap, HashMap};

// A set of publishers, keyed by publisher ID. (تعليق الأصل)
/// مقابل `Publishers`.
pub type Publishers<T> = HashMap<String, T>;

// A mojo-compatible set of publishers, keyed by publisher
// ID. Prefer `Publishers` for performance concerns.
// (تعليق الأصل حرفيًا)
/// مقابل `MojomPublishers`.
pub type MojomPublishers<T> = BTreeMap<String, T>;

/// مقابل `ConvertToMojomPublishers`: نسخ كل قيمة إلى
/// خريطة مرتبة بالمفتاح.
pub fn convert_to_mojom_publishers<T: Clone>(publishers: &Publishers<T>) -> MojomPublishers<T> {
    publishers
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// مقابل `ClonePublishers`: نسخ عميق للخريطة كلها.
pub fn clone_publishers<T: Clone>(publishers: &Publishers<T>) -> Publishers<T> {
    let mut publishers_copy = Publishers::with_capacity(publishers.len());
    for (key, value) in publishers {
        publishers_copy.insert(key.clone(), value.clone());
    }
    publishers_copy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convert_and_clone_copy_every_publisher() {
        let mut publishers: Publishers<Vec<String>> = HashMap::new();
        publishers.insert("two".to_string(), vec!["b".to_string()]);
        publishers.insert("one".to_string(), vec!["a".to_string()]);

        let mojom = convert_to_mojom_publishers(&publishers);
        // مرتبة بالمفتاح كما flat_map في الأصل.
        assert_eq!(
            mojom.keys().cloned().collect::<Vec<_>>(),
            ["one".to_string(), "two".to_string()]
        );
        assert_eq!(mojom["one"], ["a".to_string()]);

        let mut cloned = clone_publishers(&publishers);
        assert_eq!(cloned, publishers);
        // النسخ عميق: تعديل النسخة لا يمس الأصل.
        cloned.get_mut("one").unwrap().push("x".to_string());
        assert_eq!(publishers["one"], ["a".to_string()]);
        assert_eq!(mojom["one"], ["a".to_string()]);

        let empty: Publishers<i32> = HashMap::new();
        assert!(convert_to_mojom_publishers(&empty).is_empty());
        assert!(clone_publishers(&empty).is_empty());
    }
}
