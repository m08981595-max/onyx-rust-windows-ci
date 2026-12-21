// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ترجمة حرفية إلى Rust من
//! `components/brave_new_tab_ui/helpers/colorUtil.ts`
//! وأنواع الخلفية من `components/definitions/newTab.d.ts`
//! (موجة 10 C)، باختبارات تعكس `colorUtil.test.ts`
//! حالة بحالة.
//!
//! حدود الربط والفروق البنيوية المعلنة:
//! - كاش الإضاءة static وعتبة القراءة متغير وحدة في
//!   الأصل؛ هنا حالة صريحة يملكها المستدعي
//!   ([`LuminanceCache`] ووسيط `threshold`) بنفس
//!   القيم والحساب، فلا حالة عالمية تتسرب بين
//!   البروفايلات/الاختبارات. الافتراضي
//!   [`DEFAULT_THRESHOLD_FOR_READABILITY`] هو قيمة
//!   الأصل الابتدائية 1.5.
//! - تعبيرا `rgbMatcher`/`hexMatcher` غير مرسّخين في
//!   الأصل (بحث داخل النص، وrgb يُفحص قبل hex دائمًا)؛
//!   البحث اليدوي هنا بنفس الترتيب والدلالة، بما فيها
//!   قبول مكوّنات rgb فوق 255 كما `parseInt`، وقصّ
//!   hex الطويل عند 6 أو 3 كما التناوب في التعبير.
//! - `console.error` في الأصل حد عرض؛ هنا لا طباعة،
//!   والحكم نفسه (إضاءة 0 للباطل، وقابلية قراءة
//!   true لخلفية غير لونية/باطلة).
//! - عيبا أصل محفوظان وموثقان: فحص الكاش
//!   `if (cachedLuminance)` يجعل 0.0 (الأسود) إخفاق
//!   كاش يعيد الحساب بنفس الناتج، واختبار الأصل
//!   `expect(...hasCachedLuminance).toBeTruthy()` بلا
//!   استدعاء فلا يثبت شيئًا — اختبارنا يستدعي فعلًا.
//! - ألوان الإحصاءات الثلاثة في
//!   `isReadableOnBackground` قيم أصل حرفية (أبيض
//!   ولونا interactive قديمان)؛ لا وجهة ولا هوية هنا.

use std::collections::HashMap;
use std::fmt;

/// يقابل `ColorType` بترتيب الأصل وقيمه الضمنية.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ColorType {
    None = 0,
    Hex = 1,
    Rgb = 2,
    LinearGradient = 3,
    RadialGradient = 4,
}

/// كاش الإضاءة static في الأصل، مملوكًا للمستدعي
/// هنا: يبدأ بالأسود 0.0 والأبيض 1.0 بمفتاحيهما.
#[derive(Debug, Clone)]
pub struct LuminanceCache {
    entries: HashMap<u64, f64>,
}

impl Default for LuminanceCache {
    fn default() -> Self {
        Self::new()
    }
}

impl LuminanceCache {
    pub fn new() -> Self {
        let mut entries = HashMap::new();
        entries.insert(0, 0.0); // black
        entries.insert(255_255_255, 1.0); // white
        Self { entries }
    }

    /// يقابل `ColorData.clearCacheForTesting`.
    pub fn clear_for_testing(&mut self) {
        *self = Self::new();
    }

    pub fn get(&self, key: u64) -> Option<f64> {
        self.entries.get(&key).copied()
    }

    pub fn contains(&self, key: u64) -> bool {
        self.entries.contains_key(&key)
    }

    pub fn insert(&mut self, key: u64, luminance: f64) {
        self.entries.insert(key, luminance);
    }
}

/// يقابل `ColorData`: نص اللون كما هو ونوعه ومكوّناته
/// (`None` حيث `undefined` في الأصل للنوع الباطل).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorData {
    pub color_type: ColorType,
    pub value: String,
    pub r: Option<u32>,
    pub g: Option<u32>,
    pub b: Option<u32>,
}

/// بحث `rgbMatcher` ‏`/rgb\((\d+),\s*(\d+),\s*(\d+)\)/`:
/// أول تطابق داخل النص، بلا ترسيخ.
fn find_rgb(value: &str) -> Option<(u32, u32, u32)> {
    let bytes = value.as_bytes();
    let mut start = 0;
    while let Some(offset) = value[start..].find("rgb(") {
        let mut pos = start + offset + 4;
        let mut components = [0u32; 3];
        let mut matched = true;
        for (index, component) in components.iter_mut().enumerate() {
            if index > 0 {
                if bytes.get(pos) != Some(&b',') {
                    matched = false;
                    break;
                }
                pos += 1;
                while bytes
                    .get(pos)
                    .is_some_and(|byte| byte.is_ascii_whitespace())
                {
                    pos += 1;
                }
            }
            let digits_start = pos;
            let mut number: u64 = 0;
            while let Some(byte) = bytes.get(pos).filter(|byte| byte.is_ascii_digit()) {
                number = number
                    .saturating_mul(10)
                    .saturating_add(u64::from(byte - b'0'));
                pos += 1;
            }
            if pos == digits_start {
                matched = false;
                break;
            }
            *component = u32::try_from(number).unwrap_or(u32::MAX);
        }
        if matched && bytes.get(pos) == Some(&b')') {
            return Some((components[0], components[1], components[2]));
        }
        start += offset + 1;
    }
    None
}

/// بحث `hexMatcher` ‏`/#([0-9a-f]{6}|[0-9a-f]{3})/i`:
/// أول `#` يتبعه 6 أرقام hex أو 3، والستة تُفضَّل
/// عند توفرها كما تناوب التعبير.
fn find_hex(value: &str) -> Option<(u32, u32, u32)> {
    let bytes = value.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'#' {
            continue;
        }
        let digits: Vec<u8> = bytes[index + 1..]
            .iter()
            .take_while(|byte| byte.is_ascii_hexdigit())
            .copied()
            .collect();
        if digits.len() >= 6 {
            let parse = |pair: &[u8]| {
                u32::from_str_radix(std::str::from_utf8(pair).unwrap_or("0"), 16).unwrap_or(0)
            };
            return Some((
                parse(&digits[0..2]),
                parse(&digits[2..4]),
                parse(&digits[4..6]),
            ));
        }
        if digits.len() >= 3 {
            // short-hand hex: كل رقم يتضاعف.
            let parse = |digit: u8| {
                let doubled = [digit, digit];
                u32::from_str_radix(std::str::from_utf8(&doubled).unwrap_or("0"), 16).unwrap_or(0)
            };
            return Some((parse(digits[0]), parse(digits[1]), parse(digits[2])));
        }
    }
    None
}

impl ColorData {
    pub fn new(value: &str) -> Self {
        if let Some((r, g, b)) = find_rgb(value) {
            return Self {
                color_type: ColorType::Rgb,
                value: value.to_string(),
                r: Some(r),
                g: Some(g),
                b: Some(b),
            };
        }
        if let Some((r, g, b)) = find_hex(value) {
            return Self {
                color_type: ColorType::Hex,
                value: value.to_string(),
                r: Some(r),
                g: Some(g),
                b: Some(b),
            };
        }
        // TODO(sko) linear-gradient, radial-gradient — كما الأصل.
        Self {
            color_type: ColorType::None,
            value: value.to_string(),
            r: None,
            g: None,
            b: None,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.color_type != ColorType::None
    }

    /// يقابل `luminanceCacheKey`؛ `None` حيث NaN في
    /// الأصل لمكوّنات غائبة.
    pub fn luminance_cache_key(&self) -> Option<u64> {
        Some(u64::from(self.r?) * 1_000_000 + u64::from(self.g?) * 1_000 + u64::from(self.b?))
    }

    pub fn cached_luminance(&self, cache: &LuminanceCache) -> Option<f64> {
        cache.get(self.luminance_cache_key()?)
    }

    pub fn has_cached_luminance(&self, cache: &LuminanceCache) -> bool {
        self.luminance_cache_key()
            .is_some_and(|key| cache.contains(key))
    }

    /// يقابل `getRelativeLuminance` بخطواته الثلاث
    /// وثوابته، وفحص كاشه الفضفاض (`if (cached)`:
    /// الصفر إخفاق) محفوظ كما هو.
    pub fn get_relative_luminance(&self, cache: &mut LuminanceCache) -> f64 {
        if !self.is_valid() {
            return 0.0;
        }
        let (Some(r), Some(g), Some(b)) = (self.r, self.g, self.b) else {
            return 0.0;
        };
        if let Some(cached) = self.cached_luminance(cache) {
            if cached != 0.0 {
                return cached;
            }
        }
        // Step 1. Lerp each channel to a value between 0 and 1.
        // Step 2. Adjust each channel's value.
        let adjust = |channel: u32| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        let (r, g, b) = (adjust(r), adjust(g), adjust(b));
        // Step 3. Get Luminance.
        let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if let Some(cache_key) = self.luminance_cache_key() {
            cache.insert(cache_key, luminance);
        }
        luminance
    }
}

impl fmt::Display for ColorData {
    /// يقابل `toString`: ‏`ColorData{value}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ColorData{{{}}}", self.value)
    }
}

/// يقابل `getContrastRatio`.
pub fn get_contrast_ratio(a: &ColorData, b: &ColorData, cache: &mut LuminanceCache) -> f64 {
    let a_luminance = a.get_relative_luminance(cache);
    let b_luminance = b.get_relative_luminance(cache);
    let (lighter, darker) = if a_luminance > b_luminance {
        (a_luminance, b_luminance)
    } else {
        (b_luminance, a_luminance)
    };
    (lighter + 0.05) / (darker + 0.05)
}

/// قيمة `thresholdForReadability` الابتدائية في
/// الأصل: أقل بكثير من WCAG 2.0 بقرار فريق UX عندهم.
pub const DEFAULT_THRESHOLD_FOR_READABILITY: f64 = 1.5;

/// يقابل `isReadable` بعتبة صريحة (متغير الوحدة في
/// الأصل يضبطها `setThresholdForReadability`).
pub fn is_readable(
    background: &ColorData,
    foreground: &ColorData,
    threshold: f64,
    cache: &mut LuminanceCache,
) -> bool {
    get_contrast_ratio(background, foreground, cache) >= threshold
}

/// يقابل `NewTab.BackgroundWallpaper` من
/// `newTab.d.ts` بأنواعه الثلاثة وحقولها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackgroundWallpaper {
    Color {
        wallpaper_color: String,
        random: Option<bool>,
    },
    Image {
        wallpaper_image_url: String,
        random: Option<bool>,
    },
    Brave {
        wallpaper_image_url: String,
        author: String,
        link: Option<String>,
        original_url: Option<String>,
        license: Option<String>,
        random: Option<bool>,
    },
}

/// يقابل التصدير الافتراضي `isReadableOnBackground`:
/// غير اللوني/الغائب/الباطل قابل للقراءة، واللوني
/// يجب أن تُقرأ عليه الألوان الثلاثة كلها.
pub fn is_readable_on_background(
    background: Option<&BackgroundWallpaper>,
    threshold: f64,
    cache: &mut LuminanceCache,
) -> bool {
    let Some(BackgroundWallpaper::Color {
        wallpaper_color, ..
    }) = background
    else {
        // Consider other cases readable. We can't determine the color from images.
        return true;
    };
    let background_data = ColorData::new(wallpaper_color);
    if !background_data.is_valid() {
        return true;
    }
    is_readable(&background_data, &ColorData::new("#fff"), threshold, cache)
        && is_readable(
            &background_data,
            &ColorData::new("#FB542B"), // --color.legacy.interactive1
            threshold,
            cache,
        )
        && is_readable(
            &background_data,
            &ColorData::new("#A0A5EB"), // --color.legacy.interactive8
            threshold,
            cache,
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_from_hex_color() {
        let color = ColorData::new("#123456");
        assert_eq!(color.color_type, ColorType::Hex);
        assert_eq!(color.r, Some(0x12));
        assert_eq!(color.g, Some(0x34));
        assert_eq!(color.b, Some(0x56));
    }

    #[test]
    fn constructor_from_hex_shorthand_color() {
        let color = ColorData::new("#123");
        assert_eq!(color.color_type, ColorType::Hex);
        assert_eq!(color.r, Some(0x11));
        assert_eq!(color.g, Some(0x22));
        assert_eq!(color.b, Some(0x33));
    }

    #[test]
    fn constructor_from_rgb() {
        let color = ColorData::new("rgb(1, 2, 3)");
        assert_eq!(color.color_type, ColorType::Rgb);
        assert_eq!((color.r, color.g, color.b), (Some(1), Some(2), Some(3)));

        let color = ColorData::new("rgb(0, 0, 0)");
        assert_eq!((color.r, color.g, color.b), (Some(0), Some(0), Some(0)));

        let color = ColorData::new("rgb(255, 255, 255)");
        assert_eq!(
            (color.r, color.g, color.b),
            (Some(255), Some(255), Some(255))
        );
    }

    #[test]
    fn get_relative_luminance_original_values() {
        let mut cache = LuminanceCache::new();
        assert_eq!(
            ColorData::new("rgb(0, 0, 0)").get_relative_luminance(&mut cache),
            0.0
        );
        assert_eq!(
            ColorData::new("rgb(255, 255, 255)").get_relative_luminance(&mut cache),
            1.0
        );
        assert_eq!(
            ColorData::new("rgb(255, 0, 0)").get_relative_luminance(&mut cache),
            0.2126
        );
        assert_eq!(
            ColorData::new("rgb(0, 255, 0)").get_relative_luminance(&mut cache),
            0.7152
        );
        assert_eq!(
            ColorData::new("rgb(0, 0, 255)").get_relative_luminance(&mut cache),
            0.0722
        );
    }

    #[test]
    fn luminance_cache_original_cases() {
        let mut cache = LuminanceCache::new();
        cache.clear_for_testing();
        assert!(ColorData::new("rgb(255, 255, 255)").has_cached_luminance(&cache));
        assert!(ColorData::new("#ffffff").has_cached_luminance(&cache));
        assert!(ColorData::new("rgb(0, 0, 0)").has_cached_luminance(&cache));
        assert!(ColorData::new("#000").has_cached_luminance(&cache));

        cache.clear_for_testing();
        let color = ColorData::new("rgb(255, 0, 0)");
        assert!(!color.has_cached_luminance(&cache));
        color.get_relative_luminance(&mut cache);
        assert!(color.has_cached_luminance(&cache));
        // اختبار الأصل هنا بلا استدعاء (موثق في الرأس)؛
        // الاستدعاء الفعلي يثبت مشاركة الكاش.
        assert!(ColorData::new("#ff0000").has_cached_luminance(&cache));
    }

    #[test]
    fn get_contrast_ratio_original_values() {
        let mut cache = LuminanceCache::new();
        assert_eq!(
            get_contrast_ratio(
                &ColorData::new("rgb(0, 0, 0)"),
                &ColorData::new("#000"),
                &mut cache
            ),
            1.0
        );
        assert_eq!(
            get_contrast_ratio(&ColorData::new("#fff"), &ColorData::new("#000"), &mut cache),
            21.0
        );
        assert_eq!(
            get_contrast_ratio(&ColorData::new("#f00"), &ColorData::new("#0f0"), &mut cache),
            2.9139375476009137
        );
        assert_eq!(
            get_contrast_ratio(&ColorData::new("#0f0"), &ColorData::new("#00f"), &mut cache),
            6.261865793780687
        );
        assert_eq!(
            get_contrast_ratio(&ColorData::new("#00f"), &ColorData::new("#f00"), &mut cache),
            2.148936170212766
        );
    }

    #[test]
    fn is_readable_original_cases() {
        let mut cache = LuminanceCache::new();
        let threshold = DEFAULT_THRESHOLD_FOR_READABILITY;
        // When background is black, stats are visible.
        let background = ColorData::new("#000");
        assert!(is_readable(
            &background,
            &ColorData::new("#FB542B"),
            threshold,
            &mut cache
        ));
        assert!(is_readable(
            &background,
            &ColorData::new("#A0A5EB"),
            threshold,
            &mut cache
        ));
        assert!(is_readable(
            &background,
            &ColorData::new("#FFFFFF"),
            threshold,
            &mut cache
        ));
        // When background is #F0CB44, stats are not visible.
        let background = ColorData::new("#F0CB44");
        assert!(is_readable(
            &background,
            &ColorData::new("#FB542B"),
            threshold,
            &mut cache
        ));
        assert!(!is_readable(
            &background,
            &ColorData::new("#A0A5EB"),
            threshold,
            &mut cache
        ));
        assert!(is_readable(
            &background,
            &ColorData::new("#FFFFFF"),
            threshold,
            &mut cache
        ));
        // When background is #2197F9 stats are not visible.
        let background = ColorData::new("#2197F9");
        assert!(!is_readable(
            &background,
            &ColorData::new("#FB542B"),
            threshold,
            &mut cache
        ));
        assert!(!is_readable(
            &background,
            &ColorData::new("#A0A5EB"),
            threshold,
            &mut cache
        ));
        assert!(is_readable(
            &background,
            &ColorData::new("#FFFFFF"),
            threshold,
            &mut cache
        ));
    }

    #[test]
    fn readable_on_background_and_unanchored_matching_from_code() {
        // لا اختبار أصل للتصدير الافتراضي؛ الحالات من
        // كوده وفروعه.
        let mut cache = LuminanceCache::new();
        let threshold = DEFAULT_THRESHOLD_FOR_READABILITY;
        assert!(is_readable_on_background(None, threshold, &mut cache));
        let image = BackgroundWallpaper::Image {
            wallpaper_image_url: "chrome://custom-wallpaper/image".to_string(),
            random: None,
        };
        assert!(is_readable_on_background(
            Some(&image),
            threshold,
            &mut cache
        ));
        let invalid = BackgroundWallpaper::Color {
            wallpaper_color: "not-a-color".to_string(),
            random: None,
        };
        assert!(is_readable_on_background(
            Some(&invalid),
            threshold,
            &mut cache
        ));
        let black = BackgroundWallpaper::Color {
            wallpaper_color: "#000".to_string(),
            random: Some(false),
        };
        assert!(is_readable_on_background(
            Some(&black),
            threshold,
            &mut cache
        ));
        // #F0CB44 يفشل بلون واحد من الثلاثة.
        let yellow = BackgroundWallpaper::Color {
            wallpaper_color: "#F0CB44".to_string(),
            random: None,
        };
        assert!(!is_readable_on_background(
            Some(&yellow),
            threshold,
            &mut cache
        ));

        // التعبيران غير مرسّخين وrgb يسبق hex.
        let embedded = ColorData::new("background: #123456; color: rgb(1, 2, 3)");
        assert_eq!(embedded.color_type, ColorType::Rgb);
        assert_eq!(embedded.r, Some(1));
        let long_hex = ColorData::new("#1234567");
        assert_eq!(
            (long_hex.r, long_hex.g, long_hex.b),
            (Some(0x12), Some(0x34), Some(0x56))
        );
        let invalid = ColorData::new("linear-gradient(red, blue)");
        assert_eq!(invalid.color_type, ColorType::None);
        assert!(!invalid.is_valid());
        assert_eq!(invalid.get_relative_luminance(&mut cache), 0.0);
        assert_eq!(invalid.to_string(), "ColorData{linear-gradient(red, blue)}");
    }
}
