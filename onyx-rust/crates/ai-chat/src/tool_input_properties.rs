// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من
//! `components/ai_chat/core/browser/tools/tool_input_properties.{h,cc}`
//! و`tool_utils.{h,cc}` (موجة 10 C): بناة خصائص مخطط
//! JSON لمدخلات الأدوات، وكتل محتوى نص/صورة، باختبارات
//! تعكس `tool_input_properties_unittest.cc` حالة بحالة
//! (16 حالة؛ `tool_utils` بلا اختبار أصل فحالاته هنا
//! من كوده نفسه ومسماة كذلك).
//!
//! حدود الربط الصريحة:
//! - `base::DictValue`/`ListValue` حد Chromium؛ هنا
//!   [`DictValue`] قاموس مرتب بترتيب الإدخال وقيمه
//!   الأنواع الثلاثة التي يبنيها الأصل فقط (نص/قائمة/
//!   قاموس). مساواته دلالية بلا ترتيب مفاتيح كما
//!   `base::test::IsJson` في اختبارات الأصل، وكتابة
//!   مفتاح موجود تستبدل قيمته كما `DictValue::Set`.
//!   التسلسل إلى JSON عند حد الربط بالمضيف.
//! - `mojom::ContentBlock` حد mojom؛ هنا
//!   [`ContentBlock`] بنوعيه المستعملين في الأصل
//!   (نص/صورة) ورابط الصورة مكوّنات محللة
//!   [`crate::common::UrlParts`] مملوكة النصوص عند
//!   المستدعي — لا جلب صورة ولا شبكة هنا.
//! - لا أداة تُنفَّذ هنا ولا وجهة نموذج: بناء مخطط
//!   وكتل فقط، والتنفيذ عند المضيف بنموذج المستخدم.

use crate::common::UrlParts;

/// قيمة قاموس كما يبنيها الأصل في مخططات الأدوات.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DictEntryValue {
    String(String),
    List(Vec<DictEntryValue>),
    Dict(DictValue),
}

impl DictEntryValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            DictEntryValue::String(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[DictEntryValue]> {
        match self {
            DictEntryValue::List(values) => Some(values),
            _ => None,
        }
    }

    pub fn as_dict(&self) -> Option<&DictValue> {
        match self {
            DictEntryValue::Dict(dict) => Some(dict),
            _ => None,
        }
    }
}

/// يقابل `base::DictValue` في حدود ما يبنيه الأصل:
/// مفاتيح نصية فريدة، `set` يستبدل الموجود، والترتيب
/// ترتيب أول إدخال للمفتاح.
#[derive(Debug, Clone, Default, Eq)]
pub struct DictValue {
    entries: Vec<(String, DictEntryValue)>,
}

impl DictValue {
    pub fn new() -> Self {
        Self::default()
    }

    /// يقابل `DictValue::Set`.
    pub fn set(&mut self, key: &str, value: DictEntryValue) {
        if let Some(entry) = self.entries.iter_mut().find(|(k, _)| k == key) {
            entry.1 = value;
        } else {
            self.entries.push((key.to_string(), value));
        }
    }

    pub fn get(&self, key: &str) -> Option<&DictEntryValue> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| value)
    }

    pub fn entries(&self) -> &[(String, DictEntryValue)] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// مساواة دلالية بلا ترتيب مفاتيح، كما يحكم
/// `base::test::IsJson` في اختبارات الأصل.
impl PartialEq for DictValue {
    fn eq(&self, other: &Self) -> bool {
        self.entries.len() == other.entries.len()
            && self
                .entries
                .iter()
                .all(|(key, value)| other.get(key) == Some(value))
    }
}

fn typed_property(type_name: &str, description: &str) -> DictValue {
    let mut property = DictValue::new();
    property.set("type", DictEntryValue::String(type_name.to_string()));
    if !description.is_empty() {
        property.set(
            "description",
            DictEntryValue::String(description.to_string()),
        );
    }
    property
}

/// يقابل `StringProperty`: وصف فارغ يُحذف، وقيم enum
/// حاضرة غير فارغة فقط تُكتب قائمة نصوص.
pub fn string_property(description: &str, enum_values: Option<&[&str]>) -> DictValue {
    let mut property = typed_property("string", description);
    if let Some(enum_values) = enum_values {
        if !enum_values.is_empty() {
            let enum_list = enum_values
                .iter()
                .map(|value| DictEntryValue::String((*value).to_string()))
                .collect();
            property.set("enum", DictEntryValue::List(enum_list));
        }
    }
    property
}

/// يقابل `ArrayProperty`.
pub fn array_property(description: &str, items: DictValue) -> DictValue {
    let mut property = typed_property("array", description);
    property.set("items", DictEntryValue::Dict(items));
    property
}

/// يقابل `ObjectProperty`: خصائص متداخلة بقاموس
/// `properties` حتى لو فارغة، كما الأصل.
pub fn object_property(
    description: &str,
    properties: impl IntoIterator<Item = (String, DictValue)>,
) -> DictValue {
    let mut property = typed_property("object", description);
    let mut properties_dict = DictValue::new();
    for (key, value) in properties {
        properties_dict.set(&key, DictEntryValue::Dict(value));
    }
    property.set("properties", DictEntryValue::Dict(properties_dict));
    property
}

/// يقابل `BooleanProperty`.
pub fn boolean_property(description: &str) -> DictValue {
    typed_property("boolean", description)
}

/// يقابل `NumberProperty` (عدد صحيح أو عشري).
pub fn number_property(description: &str) -> DictValue {
    typed_property("number", description)
}

/// يقابل `IntegerProperty` (عدد صحيح فقط).
pub fn integer_property(description: &str) -> DictValue {
    typed_property("integer", description)
}

/// يقابل `CreateInputProperties`: قاموس خصائص مدخلات
/// الأداة كما هو، بلا غلاف مخطط إضافي.
pub fn create_input_properties(
    properties: impl IntoIterator<Item = (String, DictValue)>,
) -> DictValue {
    let mut input_properties = DictValue::new();
    for (key, value) in properties {
        input_properties.set(&key, DictEntryValue::Dict(value));
    }
    input_properties
}

/// يقابل `mojom::ContentBlock` بنوعيه في `tool_utils`:
/// نص، أو صورة برابطها المحلل عند حد الربط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentBlock<'a> {
    Text { text: String },
    Image { image_url: UrlParts<'a> },
}

/// يقابل `CreateContentBlocksForText`: كتلة نص واحدة
/// دائمًا، حتى للنص الفارغ، كما الأصل.
pub fn create_content_blocks_for_text(text: &str) -> Vec<ContentBlock<'static>> {
    vec![ContentBlock::Text {
        text: text.to_string(),
    }]
}

/// يقابل `CreateContentBlocksForImage`: كتلة صورة
/// واحدة برابطها كما هو؛ لا تحقق ولا جلب هنا.
pub fn create_content_blocks_for_image<'a>(image_url: UrlParts<'a>) -> Vec<ContentBlock<'a>> {
    vec![ContentBlock::Image { image_url }]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// قاموس متوقع من أزواج نصية/قيم كما في `IsJson`
    /// باختبارات الأصل.
    fn dict(entries: Vec<(&str, DictEntryValue)>) -> DictValue {
        let mut dict = DictValue::new();
        for (key, value) in entries {
            dict.set(key, value);
        }
        dict
    }

    fn s(value: &str) -> DictEntryValue {
        DictEntryValue::String(value.to_string())
    }

    fn prop(entries: Vec<(&str, DictEntryValue)>) -> DictEntryValue {
        DictEntryValue::Dict(dict(entries))
    }

    #[test]
    fn string_property_with_description() {
        assert_eq!(
            string_property("A location for weather data", None),
            dict(vec![
                ("type", s("string")),
                ("description", s("A location for weather data")),
            ])
        );
    }

    #[test]
    fn string_property_with_empty_description() {
        assert_eq!(string_property("", None), dict(vec![("type", s("string"))]));
    }

    #[test]
    fn string_property_with_enum_values() {
        assert_eq!(
            string_property(
                "Temperature unit",
                Some(&["celsius", "fahrenheit", "kelvin"])
            ),
            dict(vec![
                ("type", s("string")),
                ("description", s("Temperature unit")),
                (
                    "enum",
                    DictEntryValue::List(vec![s("celsius"), s("fahrenheit"), s("kelvin")]),
                ),
            ])
        );
    }

    #[test]
    fn string_property_with_empty_description_and_enum_values() {
        assert_eq!(
            string_property("", Some(&["option1", "option2"])),
            dict(vec![
                ("type", s("string")),
                (
                    "enum",
                    DictEntryValue::List(vec![s("option1"), s("option2")]),
                ),
            ])
        );
    }

    #[test]
    fn string_property_with_empty_enum_values() {
        assert_eq!(
            string_property("Test description", Some(&[])),
            dict(vec![
                ("type", s("string")),
                ("description", s("Test description")),
            ])
        );
    }

    #[test]
    fn array_property_with_description() {
        assert_eq!(
            array_property(
                "List of locations",
                string_property("A single location", None)
            ),
            dict(vec![
                ("type", s("array")),
                ("description", s("List of locations")),
                (
                    "items",
                    prop(vec![
                        ("type", s("string")),
                        ("description", s("A single location")),
                    ]),
                ),
            ])
        );
    }

    #[test]
    fn array_property_with_empty_description() {
        assert_eq!(
            array_property("", boolean_property("A boolean item")),
            dict(vec![
                ("type", s("array")),
                (
                    "items",
                    prop(vec![
                        ("type", s("boolean")),
                        ("description", s("A boolean item")),
                    ]),
                ),
            ])
        );
    }

    #[test]
    fn object_property_with_description() {
        assert_eq!(
            object_property(
                "Configuration object",
                [
                    (
                        "enabled".to_string(),
                        boolean_property("Enable the feature")
                    ),
                    ("count".to_string(), integer_property("Number of items")),
                ]
            ),
            dict(vec![
                ("type", s("object")),
                ("description", s("Configuration object")),
                (
                    "properties",
                    prop(vec![
                        (
                            "enabled",
                            prop(vec![
                                ("type", s("boolean")),
                                ("description", s("Enable the feature")),
                            ]),
                        ),
                        (
                            "count",
                            prop(vec![
                                ("type", s("integer")),
                                ("description", s("Number of items")),
                            ]),
                        ),
                    ]),
                ),
            ])
        );
    }

    #[test]
    fn object_property_with_empty_description() {
        assert_eq!(
            object_property(
                "",
                [("name".to_string(), string_property("User name", None))]
            ),
            dict(vec![
                ("type", s("object")),
                (
                    "properties",
                    prop(vec![(
                        "name",
                        prop(vec![("type", s("string")), ("description", s("User name")),]),
                    )]),
                ),
            ])
        );
    }

    #[test]
    fn boolean_property_with_description() {
        assert_eq!(
            boolean_property("Enable debugging mode"),
            dict(vec![
                ("type", s("boolean")),
                ("description", s("Enable debugging mode")),
            ])
        );
    }

    #[test]
    fn boolean_property_with_empty_description() {
        assert_eq!(boolean_property(""), dict(vec![("type", s("boolean"))]));
    }

    #[test]
    fn number_property_with_description() {
        assert_eq!(
            number_property("Temperature in degrees"),
            dict(vec![
                ("type", s("number")),
                ("description", s("Temperature in degrees")),
            ])
        );
    }

    #[test]
    fn number_property_with_empty_description() {
        assert_eq!(number_property(""), dict(vec![("type", s("number"))]));
    }

    #[test]
    fn integer_property_with_description() {
        assert_eq!(
            integer_property("Number of retries"),
            dict(vec![
                ("type", s("integer")),
                ("description", s("Number of retries")),
            ])
        );
    }

    #[test]
    fn integer_property_with_empty_description() {
        assert_eq!(integer_property(""), dict(vec![("type", s("integer"))]));
    }

    #[test]
    fn complex_nested_structure() {
        let result = object_property(
            "Weather request",
            [
                (
                    "locations".to_string(),
                    array_property(
                        "List of locations",
                        object_property(
                            "Geographic location",
                            [
                                ("lat".to_string(), number_property("Latitude coordinate")),
                                ("lng".to_string(), number_property("Longitude coordinate")),
                                ("name".to_string(), string_property("Location name", None)),
                            ],
                        ),
                    ),
                ),
                (
                    "unit".to_string(),
                    string_property("Temperature unit", Some(&["celsius", "fahrenheit"])),
                ),
                (
                    "detailed".to_string(),
                    boolean_property("Include detailed forecast"),
                ),
            ],
        );
        let locations = result
            .get("properties")
            .and_then(DictEntryValue::as_dict)
            .and_then(|properties| properties.get("locations"))
            .and_then(DictEntryValue::as_dict)
            .expect("locations property");
        assert_eq!(
            locations.get("type").and_then(DictEntryValue::as_str),
            Some("array")
        );
        let items = locations
            .get("items")
            .and_then(DictEntryValue::as_dict)
            .expect("items schema");
        assert_eq!(
            items.get("type").and_then(DictEntryValue::as_str),
            Some("object")
        );
        let item_properties = items
            .get("properties")
            .and_then(DictEntryValue::as_dict)
            .expect("item properties");
        assert_eq!(item_properties.len(), 3);
        assert_eq!(
            item_properties
                .get("lat")
                .and_then(DictEntryValue::as_dict)
                .and_then(|lat| lat.get("type"))
                .and_then(DictEntryValue::as_str),
            Some("number")
        );
        // المساواة الدلالية كاملة كما IsJson في الأصل.
        assert_eq!(
            result,
            dict(vec![
                ("type", s("object")),
                ("description", s("Weather request")),
                (
                    "properties",
                    prop(vec![
                        (
                            "detailed",
                            prop(vec![
                                ("type", s("boolean")),
                                ("description", s("Include detailed forecast")),
                            ]),
                        ),
                        (
                            "unit",
                            prop(vec![
                                ("type", s("string")),
                                ("description", s("Temperature unit")),
                                (
                                    "enum",
                                    DictEntryValue::List(vec![s("celsius"), s("fahrenheit")]),
                                ),
                            ]),
                        ),
                        (
                            "locations",
                            prop(vec![
                                ("type", s("array")),
                                ("description", s("List of locations")),
                                (
                                    "items",
                                    prop(vec![
                                        ("type", s("object")),
                                        ("description", s("Geographic location")),
                                        (
                                            "properties",
                                            prop(vec![
                                                (
                                                    "name",
                                                    prop(vec![
                                                        ("type", s("string")),
                                                        ("description", s("Location name")),
                                                    ]),
                                                ),
                                                (
                                                    "lng",
                                                    prop(vec![
                                                        ("type", s("number")),
                                                        ("description", s("Longitude coordinate"),),
                                                    ]),
                                                ),
                                                (
                                                    "lat",
                                                    prop(vec![
                                                        ("type", s("number")),
                                                        ("description", s("Latitude coordinate")),
                                                    ]),
                                                ),
                                            ]),
                                        ),
                                    ]),
                                ),
                            ]),
                        ),
                    ]),
                ),
            ])
        );
    }

    #[test]
    fn create_input_properties_and_content_blocks_from_code() {
        // لا اختبار أصل لـCreateInputProperties في
        // الملف ولا لـtool_utils؛ الحالات من الكود.
        let input = create_input_properties([
            ("query".to_string(), string_property("Search query", None)),
            ("limit".to_string(), integer_property("")),
        ]);
        assert_eq!(input.len(), 2);
        assert_eq!(
            input
                .get("query")
                .and_then(DictEntryValue::as_dict)
                .and_then(|query| query.get("type"))
                .and_then(DictEntryValue::as_str),
            Some("string")
        );
        // مفتاح مكرر يستبدل كما DictValue::Set.
        let replaced = create_input_properties([
            ("query".to_string(), string_property("first", None)),
            ("query".to_string(), boolean_property("second")),
        ]);
        assert_eq!(replaced.len(), 1);
        assert_eq!(
            replaced
                .get("query")
                .and_then(DictEntryValue::as_dict)
                .and_then(|query| query.get("type"))
                .and_then(DictEntryValue::as_str),
            Some("boolean")
        );

        assert_eq!(
            create_content_blocks_for_text("hello"),
            vec![ContentBlock::Text {
                text: "hello".to_string()
            }]
        );
        assert_eq!(
            create_content_blocks_for_text(""),
            vec![ContentBlock::Text {
                text: String::new()
            }]
        );
        let image_url = UrlParts {
            is_valid: true,
            scheme: "https",
            host: "example.com",
            path: "/image.png",
            fragment: "",
        };
        assert_eq!(
            create_content_blocks_for_image(image_url),
            vec![ContentBlock::Image { image_url }]
        );
    }
}
