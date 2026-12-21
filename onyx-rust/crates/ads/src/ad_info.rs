// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! معلومات الإعلان الأساسية وأنواعه الثلاثة — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - تعداد `AdType` من `components/brave_ads/core/mojom/brave_ads.mojom`
//!   (هذا التعداد وحده من الـmojom هنا؛ بقية الـmojom لم تُترجم).
//! - `components/brave_ads/core/public/ad_units/ad_info.h`
//!   + `components/brave_ads/core/internal/ad_units/ad_info.cc`
//!   + اختباره `ad_info_unittest.cc` (حالتاه منعكستان أسفل الملف).
//! - `public/ad_units/notification_ad/notification_ad_info.h`
//!   + `internal/ad_units/notification_ad/notification_ad_info.cc`
//!   + اختباره (حالتاه منعكستان؛ بناء الإعلان الصالح في الأصل
//!     عبر `BuildNotificationAd` من creative لم يُترجم بعد، فتُبنى
//!     هنا مباشرة بنفس الحقول غير الفارغة).
//! - `public/ad_units/new_tab_page_ad/new_tab_page_ad_info.h`
//!   + `internal/ad_units/new_tab_page_ad/new_tab_page_ad_info.cc`
//!   + اختباره (بنفس ملاحظة البناء أعلاه).
//! - `internal/ad_units/search_result_ad/search_result_ad_info.{h,cc}`
//!   (لا اختبار أصلي مباشر له في اللقطة؛ اختباراته أسفل الملف
//!   من عندنا على شرط `IsValid` كما هو).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - الوراثة في الأصل (`NotificationAdInfo final : AdInfo` إلخ)
//!   ممثلة بالتركيب: حقل `base: AdInfo` بنفس الحقول والترتيب،
//!   و`IsValid` المشتقة تستدعي `base.is_valid()` أولًا كما في
//!   الأصل تمامًا (`AdInfo::IsValid() && ...` بقصر الدائرة).
//! - `target_url` في الأصل `GURL` (Chromium، ليست في اللقطة):
//!   تحليل الرابط وحساب `is_valid()` و`spec()` حدّ ربط، فالنوع
//!   هنا [`TargetUrl`] يحمل النص (`spec`) وعلم الصحة كما
//!   يسلّمهما حد الربط؛ لا تحليل روابط مخترع هنا، ولا وجهة
//!   افتراضية. الافتراضي فارغ وغير صالح كما `GURL()` الأصلي.
//! - لا شبكة ولا جلب إعلانات هنا: هذه أنواع بيانات وفحص صحة
//!   محلي فقط، كما في الأصل.

/// مقابل `mojom::AdType`، بنفس الترتيب والقيم الضمنية
/// (`kUndefined = 0` صراحة في الأصل والبقية متتابعة) ونفس
/// الافتراضي في حقل `AdInfo::type`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum AdType {
    #[default]
    Undefined = 0,
    NotificationAd = 1,
    NewTabPageAd = 2,
    SearchResultAd = 3,
}

/// حدّ `GURL` كما يسلّمه الربط: النص الكامل (`spec()`) وعلم
/// الصحة (`is_valid()`) محسوبين في طبقة Chromium، لا هنا.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TargetUrl {
    pub spec: String,
    pub is_valid: bool,
}

impl TargetUrl {
    /// رابط صالح بنصه كما سلّمه حد الربط.
    pub fn valid(spec: impl Into<String>) -> Self {
        Self {
            spec: spec.into(),
            is_valid: true,
        }
    }

    /// رابط غير صالح بنصه كما سلّمه حد الربط (النص يبقى
    /// محفوظًا كما في `GURL` غير الصالح، والصحة وحدها تسقط).
    pub fn invalid(spec: impl Into<String>) -> Self {
        Self {
            spec: spec.into(),
            is_valid: false,
        }
    }
}

/// مقابل `brave_ads::AdInfo` بحقوله وترتيبه وافتراضياته:
/// النوع `kUndefined`، وكل السلاسل فارغة، والرابط فارغ غير
/// صالح. المساواة على كل الحقول كما `operator==` الافتراضي
/// في الأصل.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AdInfo {
    pub ad_type: AdType,
    pub placement_id: String,
    pub creative_instance_id: String,
    pub creative_set_id: String,
    pub campaign_id: String,
    pub advertiser_id: String,
    pub segment: String,
    pub target_url: TargetUrl,
}

impl AdInfo {
    /// مقابل `AdInfo::IsValid()` حرفيًا وبنفس ترتيب الشروط:
    /// النوع معرّف، وكل معرّف/قطاع غير فارغ، والرابط صالح.
    pub fn is_valid(&self) -> bool {
        self.ad_type != AdType::Undefined
            && !self.placement_id.is_empty()
            && !self.creative_instance_id.is_empty()
            && !self.creative_set_id.is_empty()
            && !self.campaign_id.is_empty()
            && !self.advertiser_id.is_empty()
            && !self.segment.is_empty()
            && self.target_url.is_valid
    }
}

/// مقابل `NotificationAdInfo`: قاعدة [`AdInfo`] ثم `title`
/// و`body` بترتيب الأصل.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NotificationAdInfo {
    pub base: AdInfo,
    pub title: String,
    pub body: String,
}

impl NotificationAdInfo {
    /// مقابل `NotificationAdInfo::IsValid()`:
    /// `AdInfo::IsValid() && !title.empty() && !body.empty()`.
    pub fn is_valid(&self) -> bool {
        self.base.is_valid() && !self.title.is_empty() && !self.body.is_empty()
    }
}

/// مقابل `NewTabPageAdInfo`: قاعدة [`AdInfo`] ثم
/// `company_name` و`alt` بترتيب الأصل.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewTabPageAdInfo {
    pub base: AdInfo,
    pub company_name: String,
    pub alt: String,
}

impl NewTabPageAdInfo {
    /// مقابل `NewTabPageAdInfo::IsValid()`:
    /// `AdInfo::IsValid() && !company_name.empty() && !alt.empty()`.
    pub fn is_valid(&self) -> bool {
        self.base.is_valid() && !self.company_name.is_empty() && !self.alt.is_empty()
    }
}

/// مقابل `SearchResultAdInfo`: قاعدة [`AdInfo`] ثم
/// `headline_text` و`description` بترتيب الأصل.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchResultAdInfo {
    pub base: AdInfo,
    pub headline_text: String,
    pub description: String,
}

impl SearchResultAdInfo {
    /// مقابل `SearchResultAdInfo::IsValid()`:
    /// `AdInfo::IsValid() && !headline_text.empty() &&
    /// !description.empty()`.
    pub fn is_valid(&self) -> bool {
        self.base.is_valid() && !self.headline_text.is_empty() && !self.description.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_base(ad_type: AdType) -> AdInfo {
        AdInfo {
            ad_type,
            placement_id: "placement".to_string(),
            creative_instance_id: "creative-instance".to_string(),
            creative_set_id: "creative-set".to_string(),
            campaign_id: "campaign".to_string(),
            advertiser_id: "advertiser".to_string(),
            segment: "untargeted".to_string(),
            target_url: TargetUrl::valid("https://example.com/"),
        }
    }

    #[test]
    fn ad_type_values_match_mojom() {
        assert_eq!(AdType::Undefined as i32, 0);
        assert_eq!(AdType::NotificationAd as i32, 1);
        assert_eq!(AdType::NewTabPageAd as i32, 2);
        assert_eq!(AdType::SearchResultAd as i32, 3);
        assert_eq!(AdType::default(), AdType::Undefined);
    }

    // مرآة `BraveAdsAdInfoTest.IsValid`.
    #[test]
    fn ad_info_is_valid() {
        assert!(valid_base(AdType::NotificationAd).is_valid());
    }

    // مرآة `BraveAdsAdInfoTest.IsInvalid` (الافتراضي كله فارغ).
    #[test]
    fn ad_info_default_is_invalid() {
        assert!(!AdInfo::default().is_valid());
    }

    #[test]
    fn each_base_field_is_required() {
        let valid = valid_base(AdType::NotificationAd);

        let mut ad = valid.clone();
        ad.ad_type = AdType::Undefined;
        assert!(!ad.is_valid());

        for clear in [
            |a: &mut AdInfo| a.placement_id.clear(),
            |a: &mut AdInfo| a.creative_instance_id.clear(),
            |a: &mut AdInfo| a.creative_set_id.clear(),
            |a: &mut AdInfo| a.campaign_id.clear(),
            |a: &mut AdInfo| a.advertiser_id.clear(),
            |a: &mut AdInfo| a.segment.clear(),
        ] {
            let mut ad = valid.clone();
            clear(&mut ad);
            assert!(!ad.is_valid());
        }

        // رابط بنص غير فارغ لكن غير صالح عند حد الربط يسقط
        // الصحة وحدها، كما `target_url.is_valid()` في الأصل.
        let mut ad = valid;
        ad.target_url = TargetUrl::invalid("not a url");
        assert!(!ad.is_valid());
        assert_eq!(ad.target_url.spec, "not a url");
    }

    // مرآة `BraveAdsNotificationAdInfoTest.IsValid/IsInvalid`.
    #[test]
    fn notification_ad_info_validity() {
        let ad = NotificationAdInfo {
            base: valid_base(AdType::NotificationAd),
            title: "Test Ad Title".to_string(),
            body: "Test Ad Body".to_string(),
        };
        assert!(ad.is_valid());
        assert!(!NotificationAdInfo::default().is_valid());

        let mut no_title = ad.clone();
        no_title.title.clear();
        assert!(!no_title.is_valid());
        let mut no_body = ad;
        no_body.body.clear();
        assert!(!no_body.is_valid());
    }

    // مرآة `BraveAdsNewTabPageAdInfoTest.IsValid/IsInvalid`.
    #[test]
    fn new_tab_page_ad_info_validity() {
        let ad = NewTabPageAdInfo {
            base: valid_base(AdType::NewTabPageAd),
            company_name: "Example".to_string(),
            alt: "Example alt".to_string(),
        };
        assert!(ad.is_valid());
        assert!(!NewTabPageAdInfo::default().is_valid());

        let mut no_company = ad.clone();
        no_company.company_name.clear();
        assert!(!no_company.is_valid());
        let mut no_alt = ad;
        no_alt.alt.clear();
        assert!(!no_alt.is_valid());
    }

    #[test]
    fn search_result_ad_info_validity() {
        let ad = SearchResultAdInfo {
            base: valid_base(AdType::SearchResultAd),
            headline_text: "Headline".to_string(),
            description: "Description".to_string(),
        };
        assert!(ad.is_valid());
        assert!(!SearchResultAdInfo::default().is_valid());

        let mut no_headline = ad.clone();
        no_headline.headline_text.clear();
        assert!(!no_headline.is_valid());
        let mut no_description = ad;
        no_description.description.clear();
        assert!(!no_description.is_valid());
    }
}
