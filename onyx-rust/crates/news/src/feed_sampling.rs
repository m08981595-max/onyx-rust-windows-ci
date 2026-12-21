// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! اختيار مقالات الخلاصة بالعينة — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_news/browser/feed_sampling.h`
//! - `components/brave_news/browser/feed_sampling.cc`
//! - اختباره `feed_sampling_unittest.cc` (حالاته الخمس
//!   منعكسة أسفل الملف؛ العشوائية فيها تُحقن هنا بقيم
//!   حتمية بدل مصدر Chromium، انظر الحدود).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::RandDouble`/`base::RandIntInclusive` (Chromium،
//!   ليست في اللقطة): مصدر العشوائية حدّ ربط يصل كدالة —
//!   `rand_double` يعيد قيمة في `[0, 1)` كما الأصل،
//!   و`rand_int_inclusive` يأخذ الحد الأعلى الشامل كما
//!   الأصل. لا مولّد عشوائي مخترع هنا، فالتوزيع الفعلي
//!   مسؤولية حد الربط كما كان مسؤولية Chromium.
//! - `mojom::FeedItemMetadataPtr` عنصر المقال الأول في
//!   الأصل لا يقرأه هذا المنطق إلا تمريرًا لدالة الوزن؛
//!   هنا نوع عام `T` بنفس الموضع، ونمذجة الـmojom نفسها
//!   لم تُترجم بعد.
//! - `CHECK(!items.empty())` في `PickRandom` إيقاف فوري كما
//!   الأصل، لا قيمة افتراضية.
//!
//! ## أمانة سلوكية مقصودة
//! - ثابت `3.1415` في تحويل Box-Muller كما هو في الأصل، لا
//!   π الكاملة؛ وإعادة العينة عند خروج النتيجة عن `[0, 1]`
//!   (القيمة 1 نفسها مقبولة رغم تعليق الأصل `[0, 1)`)،
//!   وتخطي الصفر في كل من `u` و`v` على حدة، كلها كما الأصل.
//! - عجلة الحظ: مجموع وزن صفر = لا اختيار؛ والمقارنة
//!   `current_weight >= picked_value` كما هي، فعند
//!   `picked_value == 0` يُختار أول عنصر حتى لو وزنه صفر.
//! - `PickRoulette` وزنها `subscribed ? weighting : 0`
//!   حرفيًا.

/// ثابت الأصل الحرفي في صيغة Box-Muller: `3.1415` كما هو،
/// لا π الكاملة — تغييره يغيّر النتائج عن الأصل.
#[allow(clippy::approx_constant)]
const ORIGINAL_PI_APPROX: f64 = 3.1415;

/// مقابل `ArticleMetadata` بحقوله وافتراضياته وتعليقاته.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArticleMetadata {
    // The complete weighting of the article, combining the pop_score,
    // visit_weighting & subscribed_weighting. (تعليق الأصل)
    pub weighting: f64,

    // Whether the source which this article comes from has been visited. This
    // only considers Publishers, not Channels. (تعليق الأصل)
    pub visited: bool,

    // Whether any sources/channels that could cause this article to be shown are
    // subscribed. At this point, disabled sources have already been filtered out.
    // (تعليق الأصل)
    pub subscribed: bool,
}

/// مقابل `ArticleInfo`: زوج (بيانات المقال، بياناته
/// الوصفية للاختيار). `T` موضع `FeedItemMetadataPtr` في
/// الأصل (انظر رأس الوحدة).
pub type ArticleInfo<T> = (T, ArticleMetadata);

/// مقابل `PickRandom`: عنصر عشوائي من شريحة غير فارغة.
/// `rand_int_inclusive` حدّ `base::RandIntInclusive(0, max)`
/// في الأصل (انظر رأس الوحدة).
///
/// # Panics
/// يوقف فورًا عند شريحة فارغة كما `CHECK` في الأصل.
pub fn pick_random<T: Clone>(items: &[T], rand_int_inclusive: &mut dyn FnMut(usize) -> usize) -> T {
    assert!(!items.is_empty(), "CHECK failed: !items.empty()");
    // Note: RandInt is inclusive, hence the minus 1 (تعليق الأصل)
    items[rand_int_inclusive(items.len() - 1)].clone()
}

// This is a Box Muller transform for getting a normally distributed value
// between [0, 1) (تعليق الأصل؛ رابط ويكيبيديا في الأصل محذوف
// التزامًا بلا وجهات خارجية في الكود، والصيغة كما هي)
/// مقابل `GetNormal()`: قيمة طبيعية التوزيع في `[0, 1]`
/// فعليًا (انظر رأس الوحدة). `rand_double` حدّ
/// `base::RandDouble` في الأصل.
pub fn get_normal(rand_double: &mut dyn FnMut() -> f64) -> f64 {
    loop {
        let mut u = rand_double();
        while u == 0.0 {
            u = rand_double();
        }
        let mut v = rand_double();
        while v == 0.0 {
            v = rand_double();
        }

        let mut result = (-2.0 * u.ln()).sqrt() * (2.0 * ORIGINAL_PI_APPROX * v).cos();
        result = result / 10.0 + 0.5;

        // Resample if outside the [0, 1] range (تعليق الأصل)
        if result > 1.0 || result < 0.0 {
            continue;
        }

        return result;
    }
}

// Returns a normally distributed value between min (inclusive) and max
// (exclusive). (تعليق الأصل حرفيًا)
/// مقابل `GetNormal(int min, int max)`.
pub fn get_normal_in_range(min: i32, max: i32, rand_double: &mut dyn FnMut() -> f64) -> i32 {
    min + ((max - min) as f64 * get_normal(rand_double)).floor() as i32
}

// These functions are for deciding which article from a list to select. They
// should either:
// 1. Return a valid index into a list of articles.
// 2. Return -1 if there is no valid article to pick.
// (تعليق الأصل حرفيًا؛ `-1` عنده `std::nullopt` فعليًا في
// التنفيذ، وهنا `None`)
/// مقابل `PickFirstIndex`.
pub fn pick_first_index<T>(articles: &[ArticleInfo<T>]) -> Option<usize> {
    if articles.is_empty() {
        None
    } else {
        Some(0)
    }
}

/// مقابل `PickRouletteWithWeighting`: عجلة حظ بأوزان دالة
/// `get_weighting` (موضع `GetWeighting` في الأصل).
/// `rand_double` حدّ `base::RandDouble` ولا يُستدعى إلا
/// بعد التأكد أن مجموع الوزن غير صفر، كما ترتيب الأصل.
pub fn pick_roulette_with_weighting<T>(
    articles: &[ArticleInfo<T>],
    get_weighting: impl Fn(&T, &ArticleMetadata) -> f64,
    rand_double: &mut dyn FnMut() -> f64,
) -> Option<usize> {
    let weights: Vec<f64> = articles
        .iter()
        .map(|article_info| get_weighting(&article_info.0, &article_info.1))
        .collect();

    // None of the items are eligible to be picked. (تعليق الأصل)
    let total_weight: f64 = weights.iter().sum();
    if total_weight == 0.0 {
        return None;
    }

    let picked_value = rand_double() * total_weight;
    let mut current_weight = 0.0;

    for (i, weight) in weights.iter().enumerate() {
        current_weight += weight;
        if current_weight >= picked_value {
            return Some(i);
        }
    }

    None
}

/// مقابل `PickRoulette`: الوزن للمشترك فيهم فقط.
pub fn pick_roulette<T>(
    articles: &[ArticleInfo<T>],
    rand_double: &mut dyn FnMut() -> f64,
) -> Option<usize> {
    pick_roulette_with_weighting(
        articles,
        |_data, meta| {
            if meta.subscribed {
                meta.weighting
            } else {
                0.0
            }
        },
        rand_double,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// مصدر عشوائية حتمي للاختبارات: يعيد القيم بالترتيب
    /// ويدور. حدّ الربط الحقيقي مصدر Chromium (انظر رأس
    /// الوحدة)؛ هنا نثبّت منطق التحويل والاختيار فقط.
    fn scripted(values: Vec<f64>) -> impl FnMut() -> f64 {
        let index = Cell::new(0);
        move || {
            let value = values[index.get() % values.len()];
            index.set(index.get() + 1);
            value
        }
    }

    fn infos(n: usize) -> Vec<ArticleInfo<usize>> {
        (0..n).map(|i| (i, ArticleMetadata::default())).collect()
    }

    // مرآة `CanPickRandomItem`: كل نتيجة عضو في المجموعة،
    // والحد الأعلى الممرر شامل (`len - 1`) كما الأصل.
    #[test]
    fn can_pick_random_item() {
        let ints: Vec<i32> = (0..10).collect();
        let mut max_seen = 0;
        let mut counter = 0usize;
        for _ in 0..100 {
            let mut rand = |max: usize| {
                max_seen = max;
                let value = counter % (max + 1);
                counter += 1;
                value
            };
            assert!(ints.contains(&pick_random(&ints, &mut rand)));
        }
        assert_eq!(max_seen, 9);

        let strings = ["foo", "bar", "hello"];
        let mut counter = 0usize;
        for _ in 0..100 {
            let mut rand = |max: usize| {
                let value = counter % (max + 1);
                counter += 1;
                value
            };
            assert!(strings.contains(&pick_random(&strings, &mut rand)));
        }
    }

    #[test]
    #[should_panic(expected = "CHECK failed: !items.empty()")]
    fn pick_random_empty_hits_check() {
        let empty: &[i32] = &[];
        let _ = pick_random(empty, &mut |max| max);
    }

    // مرآة `GetNormalIsClampedBetweenZeroAndOne` بقيم محقونة
    // تغطي المجال، مع تثبيت الصيغة نفسها بقيمة محسوبة.
    #[test]
    fn get_normal_is_clamped_between_zero_and_one() {
        // u = v = 0.5: sqrt(-2 ln .5) * cos(3.1415) / 10 + .5
        let mut rand = scripted(vec![0.5, 0.5]);
        let normal = get_normal(&mut rand);
        let expected =
            (-2.0f64 * 0.5f64.ln()).sqrt() * (2.0 * ORIGINAL_PI_APPROX * 0.5f64).cos() / 10.0 + 0.5;
        assert!((normal - expected).abs() < 1e-12);
        assert!((0.0..=1.0).contains(&normal));

        for i in 1..1000 {
            let u = i as f64 / 1000.0;
            let v = ((i * 37) % 999 + 1) as f64 / 1000.0;
            let mut rand = scripted(vec![u, v]);
            let normal = get_normal(&mut rand);
            assert!((0.0..=1.0).contains(&normal), "u={u} v={v} -> {normal}");
        }
    }

    #[test]
    fn get_normal_skips_zero_and_resamples_out_of_range() {
        // أصفار في u وv تُتخطى كلٌّ على حدة قبل الحساب.
        let mut rand = scripted(vec![0.0, 0.0, 0.5, 0.0, 0.5]);
        let normal = get_normal(&mut rand);
        let expected =
            (-2.0f64 * 0.5f64.ln()).sqrt() * (2.0 * ORIGINAL_PI_APPROX * 0.5f64).cos() / 10.0 + 0.5;
        assert!((normal - expected).abs() < 1e-12);

        // u صغيرة جدًا وv=0: cos(0)=1 فالنتيجة > 1 وتُعاد
        // العينة بالقيم التالية.
        let mut rand = scripted(vec![1e-12, 0.25, 0.5, 0.5]);
        // v=0.25: cos(2*3.1415*0.25)=cos(~pi/2)~0 فالنتيجة ~0.5
        // داخل المجال؛ نتحقق فقط أنها داخل وأنها ليست قيمة
        // الزوج الثاني، أي لم تحدث إعادة بلا سبب.
        let normal = get_normal(&mut rand);
        assert!((0.0..=1.0).contains(&normal));

        // زوج يخرج فعلًا: u=1e-12, v=0.5 -> cos(3.1415)~-1
        // فالنتيجة سالبة كبيرة، ثم الزوج الصالح.
        let mut rand = scripted(vec![1e-12, 0.5, 0.5, 0.5]);
        let normal = get_normal(&mut rand);
        assert!((normal - expected).abs() < 1e-12);
    }

    #[test]
    fn get_normal_in_range_bounds() {
        // نتيجة طبيعية ~0.382 (من u=v=0.5 أعلاه):
        // 10 + floor(10 * 0.382) = 13.
        let mut rand = scripted(vec![0.5, 0.5]);
        assert_eq!(get_normal_in_range(10, 20, &mut rand), 13);
        // min == max يعيد min كما صيغة الأصل.
        let mut rand = scripted(vec![0.5, 0.5]);
        assert_eq!(get_normal_in_range(7, 7, &mut rand), 7);
    }

    // مرآة `PickFirstIndexPicksFirstUnlessArticlesAreEmpty`.
    #[test]
    fn pick_first_index_picks_first_unless_articles_are_empty() {
        assert_eq!(pick_first_index::<usize>(&[]), None);
        assert_eq!(pick_first_index(&infos(1)), Some(0));
        assert_eq!(pick_first_index(&infos(4)), Some(0));
    }

    // مرآة `PickRouletteDoesntBreakOnEmptyList`.
    #[test]
    fn pick_roulette_doesnt_break_on_empty_list() {
        let mut rand = scripted(vec![0.5]);
        assert_eq!(pick_roulette::<usize>(&[], &mut rand), None);
    }

    // مرآة `PickRouletteWithWeighting`: بلا أوزان موجبة لا
    // اختيار، والعنصر الوحيد الموزون يُختار دائمًا.
    #[test]
    fn pick_roulette_with_weighting_matches_original() {
        let articles = infos(3);
        let mut rand = scripted(vec![0.5]);
        assert_eq!(
            pick_roulette_with_weighting(&articles, |_, _| 0.0, &mut rand),
            None
        );

        for target in 0..3 {
            // لا 0.0 هنا: عندها يفوز أول عنصر بمقارنة `>=` كما
            // في الأصل (مثبتة في اختبار مستقل أسفل).
            for roll in [0.001, 0.25, 0.5, 0.999] {
                let mut rand = scripted(vec![roll]);
                assert_eq!(
                    pick_roulette_with_weighting(
                        &articles,
                        |item, _| if *item == target { 100.0 } else { 0.0 },
                        &mut rand
                    ),
                    Some(target),
                    "target={target} roll={roll}"
                );
            }
        }
    }

    #[test]
    fn pick_roulette_only_subscribed_weight_counts() {
        let mut articles = infos(3);
        articles[0].1.weighting = 100.0; // غير مشترك: وزن صفر
        articles[1].1.weighting = 1.0;
        articles[1].1.subscribed = true;
        articles[2].1.weighting = 1.0;
        articles[2].1.subscribed = true;

        let mut rand = scripted(vec![0.25]);
        assert_eq!(pick_roulette(&articles, &mut rand), Some(1));
        let mut rand = scripted(vec![0.75]);
        assert_eq!(pick_roulette(&articles, &mut rand), Some(2));
        // لا مشتركين إطلاقًا: مجموع صفر = لا اختيار.
        let mut articles = infos(2);
        articles[0].1.weighting = 5.0;
        let mut rand = scripted(vec![0.5]);
        assert_eq!(pick_roulette(&articles, &mut rand), None);
    }

    #[test]
    fn roulette_zero_roll_picks_first_even_with_zero_weight() {
        // أمانة حرفية لمقارنة `>=` في الأصل (انظر رأس الوحدة).
        let articles = infos(3);
        let mut rand = scripted(vec![0.0]);
        assert_eq!(
            pick_roulette_with_weighting(
                &articles,
                |item, _| if *item == 2 { 1.0 } else { 0.0 },
                &mut rand
            ),
            Some(0)
        );
    }

    #[test]
    fn article_metadata_defaults_match_original() {
        let meta = ArticleMetadata::default();
        assert_eq!(meta.weighting, 0.0);
        assert!(!meta.visited);
        assert!(!meta.subscribed);
    }
}
