// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قلب قرارات خدمة عدّاد مشاهدات صفحة التبويب الجديد —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/ntp_background_images/browser/
//!   view_counter_service.{h,cc}`
//!
//! باختبارات تعكس حالات `view_counter_service_
//! unittest.cc` القرارية (إظهار/حجب الخلفية والاستيلاء،
//! تسجيل المكوّن وإلغاؤه، هيستوجرام اليومي). قرارات
//! محلية خالصة؛ لا خدمة إعلانات ولا مكوّن يُجلب هنا،
//! وأفعال المضيف آثار typed بترتيب الأصل.
//!
//! ## حدود الربط
//! - `PrefService`/`HostContentSettingsMap`/خدمتا
//!   الخلفية والإعلانات والتخزين الأسبوعي/اليومي
//!   والمؤقتات حدود مضيف: المدخلات [`ViewCounterInputs`]
//!   والآثار [`ViewCounterEffect`]، ونموذج العدّاد
//!   نفسه [`ViewCounterModel`] المترجم سابقًا مملوك هنا
//!   كما الأصل.
//! - أعلام البناء (`ENABLE_BRAVE_ADS`/
//!   `ENABLE_CUSTOM_BACKGROUND`/`IS_ANDROID`) مدخلات
//!   صريحة في [`ViewCounterInputs`]؛ بلا إعلانات لا
//!   استيلاء أبدًا كما فرع الأصل.
//! - أسماء prefs الإعلانات/المكافآت قيم حرفية لازمة
//!   لمطابقة `OnPreferenceChanged` فقط؛ لا كريت
//!   ads/rewards يُلمس ولا خدمة تُستدعى.
//! - `RecordToHistogramBucket` من `p3a_utils/bucket.h`
//!   منطقها هنا (أول حد أكبر من أو يساوي القيمة)؛
//!   التسجيل الفعلي عند المضيف.

use std::time::Duration;

use crate::ntp_common::prefs::NEW_TAB_PAGE_SHOW_BACKGROUND_IMAGE;
use crate::view_counter_model::ViewCounterModel;

/// مقابل `kNewTabsCreatedDailyHistogramName`.
pub const NEW_TABS_CREATED_DAILY_HISTOGRAM_NAME: &str = "Brave.NTP.NewTabsCreatedDaily";
/// مقابل `kNewTabsCreatedHistogramName`.
pub const NEW_TABS_CREATED_HISTOGRAM_NAME: &str = "Brave.NTP.NewTabsCreated.3";
/// مقابل `kNewTabsCreatedMetricBuckets`.
pub const NEW_TABS_CREATED_METRIC_BUCKETS: [i32; 7] = [0, 1, 2, 3, 4, 8, 15];
/// مقابل `kSponsoredNewTabsHistogramName`.
pub const SPONSORED_NEW_TABS_HISTOGRAM_NAME: &str = "Brave.NTP.SponsoredNewTabsCreated.2";
/// مقابل `kSponsoredNewTabsBuckets`.
pub const SPONSORED_NEW_TABS_BUCKETS: [i32; 6] = [0, 10, 20, 30, 40, 50];
/// مقابل `kP3AReportInterval`.
pub const P3A_REPORT_INTERVAL: Duration = Duration::from_secs(6 * 3600);

/// قيمة `brave_rewards::prefs::kEnabled` لمطابقة تغير
/// الـpref فقط (انظر رأس الوحدة).
pub const REWARDS_ENABLED_PREF: &str = "brave.rewards.enabled";
/// قيمة `brave_ads::prefs::kSponsoredEnabled` لمطابقة
/// تغير الـpref فقط (انظر رأس الوحدة).
pub const SPONSORED_ENABLED_PREF: &str = "brave.brave_ads.sponsored.enabled";

/// مدخلات المضيف لقرارات الخدمة (انظر رأس الوحدة).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewCounterInputs {
    /// `prefs::kNewTabPageShowBackgroundImage`.
    pub show_background_image: bool,
    /// `brave_ads::prefs::kSponsoredEnabled`.
    pub sponsored_enabled: bool,
    /// `BUILDFLAG(ENABLE_BRAVE_ADS)`.
    pub ads_enabled: bool,
    /// `BUILDFLAG(IS_ANDROID)`.
    pub is_android: bool,
    /// `BUILDFLAG(ENABLE_CUSTOM_BACKGROUND)` ووجود خدمة
    /// الخلفية المخصصة معًا.
    pub custom_background_supported: bool,
    /// `ShouldShowCustomBackground()` عند المضيف.
    pub should_show_custom_background: bool,
}

/// أثر مضيف بترتيب حدوثه في الأصل.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewCounterEffect {
    AddSponsoredImagesOptedInProfile,
    RemoveSponsoredImagesOptedInProfile,
    RegisterSponsoredImagesComponent,
    ForceSponsoredComponentUpdate,
    ResetNotificationState,
    RecordSponsoredImagesEnabledP3a,
    ResetModel,
    AddNewTabCountDelta,
    RecordNewTabDailyValue,
    UpdateP3aValues,
    MaybeCheckForSponsoredComponentUpdate,
    AddNewTabTakeoverCountDelta,
    TriggerViewedImpression,
    TriggerClicked,
    DumpWithoutCrashing,
}

/// عينة هيستوجرام محسومة للتسجيل عند المضيف.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistogramSample {
    pub name: &'static str,
    pub bucket_index: i32,
    pub bucket_count: i32,
}

/// قرار خلفية العرض الحالية.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurrentWallpaperDecision {
    None,
    CustomBackground,
    BackgroundAt { index: i32, random: bool },
}

/// قرار خلفية العرض التالية/الحالية مع السماح
/// بالمحتوى المموّل.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallpaperForDisplayDecision {
    NewTabTakeover,
    NextWallpaper,
}

/// قرار فحص ملف إبداع الاستيلاء.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreativeFileDecision {
    ShowWallpaper,
    NextWallpaper,
    None,
}

fn bucket_index(buckets: &[i32], value: i32) -> i32 {
    debug_assert!(value >= 0);
    buckets.partition_point(|bucket| *bucket < value) as i32
}

fn histogram_sample(name: &'static str, buckets: &[i32], value: i32) -> HistogramSample {
    HistogramSample {
        name,
        bucket_index: bucket_index(buckets, value),
        bucket_count: buckets.len() as i32 + 1,
    }
}

/// مقابل قلب `ViewCounterService` القراري: حالة
/// التسجيل والنموذج، بلا حدود مضيف مملوكة.
pub struct ViewCounterService {
    is_supported_locale: bool,
    is_sponsored_images_component_registered: bool,
    model: ViewCounterModel,
}

impl ViewCounterService {
    pub fn new(is_supported_locale: bool) -> Self {
        Self {
            is_supported_locale,
            is_sponsored_images_component_registered: false,
            model: ViewCounterModel::new(true),
        }
    }

    pub fn is_sponsored_images_component_registered(&self) -> bool {
        self.is_sponsored_images_component_registered
    }

    pub fn model(&self) -> &ViewCounterModel {
        &self.model
    }

    /// مقابل `IsShowBackgroundImageOptedIn`.
    pub fn is_show_background_image_opted_in(&self, inputs: &ViewCounterInputs) -> bool {
        inputs.show_background_image
    }

    /// مقابل `CanShowNewTabTakeoverWallpaper`.
    pub fn can_show_new_tab_takeover_wallpaper(&self, inputs: &ViewCounterInputs) -> bool {
        inputs.ads_enabled && inputs.sponsored_enabled && self.is_supported_locale
    }

    /// مقابل `CanShowNewTabTakeover`: بيانات استيلاء
    /// موجودة (ديناميكية إن سُمح بجافاسكربت عند
    /// المضيف) واختيار الخلفية والاستيلاء مفعّلان.
    pub fn can_show_new_tab_takeover(
        &self,
        has_takeover_data: bool,
        inputs: &ViewCounterInputs,
    ) -> bool {
        if !has_takeover_data {
            return false;
        }
        if !self.is_show_background_image_opted_in(inputs) {
            return false;
        }
        self.can_show_new_tab_takeover_wallpaper(inputs)
    }

    /// مقابل `ShouldShowNewTabTakeover`.
    pub fn should_show_new_tab_takeover(
        &self,
        has_takeover_data: bool,
        inputs: &ViewCounterInputs,
    ) -> bool {
        self.can_show_new_tab_takeover(has_takeover_data, inputs)
            && self.model.should_show_new_tab_takeover()
    }

    /// مقابل `ShouldShowCustomBackgroundImages`.
    pub fn should_show_custom_background_images(&self, inputs: &ViewCounterInputs) -> bool {
        inputs.custom_background_supported && inputs.should_show_custom_background
    }

    /// مقابل `CanShowBackgroundImages`.
    pub fn can_show_background_images(
        &self,
        has_background_images_data: bool,
        inputs: &ViewCounterInputs,
    ) -> bool {
        if !inputs.is_android && !self.is_show_background_image_opted_in(inputs) {
            return false;
        }
        has_background_images_data || self.should_show_custom_background_images(inputs)
    }

    /// مقابل `UpdateSponsoredImagesComponentRegistration`:
    /// عدّ التسجيل متوازن، فلا أثر عند ثبات القرار.
    pub fn update_sponsored_images_component_registration(
        &mut self,
        inputs: &ViewCounterInputs,
    ) -> Option<ViewCounterEffect> {
        let should_register = self.can_show_new_tab_takeover_wallpaper(inputs)
            && self.is_show_background_image_opted_in(inputs);
        if should_register == self.is_sponsored_images_component_registered {
            return None;
        }
        self.is_sponsored_images_component_registered = should_register;
        Some(if should_register {
            ViewCounterEffect::AddSponsoredImagesOptedInProfile
        } else {
            ViewCounterEffect::RemoveSponsoredImagesOptedInProfile
        })
    }

    /// مقابل `OnDidInitializeAdsService` بتعليقاته:
    /// إعادة تسجيل فقط إن كان مسجلًا قبل إعادة تشغيل
    /// خدمة الإعلانات.
    pub fn on_did_initialize_ads_service(
        &mut self,
        inputs: &ViewCounterInputs,
    ) -> Vec<ViewCounterEffect> {
        let was_already_registered = self.is_sponsored_images_component_registered;
        let mut effects = Vec::new();
        if let Some(effect) = self.update_sponsored_images_component_registration(inputs) {
            effects.push(effect);
        }
        if was_already_registered
            && self.can_show_new_tab_takeover_wallpaper(inputs)
            && self.is_show_background_image_opted_in(inputs)
        {
            effects.push(ViewCounterEffect::RegisterSponsoredImagesComponent);
        }
        effects
    }

    /// مقابل قرار المنشئ: خدمة إعلانات مهيأة قبل
    /// التسجيل مراقبًا تستدعي `OnDidInitializeAdsService`
    /// صراحة.
    pub fn constructor_ads_decision(ads_service_present: bool, ads_initialized: bool) -> bool {
        ads_service_present && ads_initialized
    }

    /// مقابل `OnDidClearAdsServiceData`: لا إعادة تسجيل
    /// ضد رغبة بروفايل انسحب.
    pub fn on_did_clear_ads_service_data(&self) -> Option<ViewCounterEffect> {
        if !self.is_sponsored_images_component_registered {
            return None;
        }
        Some(ViewCounterEffect::ForceSponsoredComponentUpdate)
    }

    /// مقابل `Shutdown` بقدر أثره القراري.
    pub fn shutdown(&mut self) -> Option<ViewCounterEffect> {
        if !self.is_sponsored_images_component_registered {
            return None;
        }
        self.is_sponsored_images_component_registered = false;
        Some(ViewCounterEffect::RemoveSponsoredImagesOptedInProfile)
    }

    /// مقابل `ResetModel`: إعادة النموذج وضبط علميه
    /// وعدّات الحملات/الصور إن وُجدت بياناتها.
    pub fn reset_model(
        &mut self,
        inputs: &ViewCounterInputs,
        campaigns_creative_counts: Option<&[usize]>,
        total_image_count: Option<i32>,
    ) {
        self.model.reset();
        self.model
            .set_show_new_tab_takeover_wallpaper(self.can_show_new_tab_takeover_wallpaper(inputs));
        self.model
            .set_show_wallpaper(self.is_show_background_image_opted_in(inputs));
        if let Some(counts) = campaigns_creative_counts {
            self.model
                .set_campaigns_total_new_tab_takeover_creative_count(counts);
        }
        if let Some(count) = total_image_count {
            self.model.set_total_image_count(count);
        }
    }

    /// مقابل `OnContentSettingChanged`: تغير جافاسكربت
    /// وحده يعيد النموذج.
    pub fn on_content_setting_changed(javascript_changed: bool) -> Option<ViewCounterEffect> {
        javascript_changed.then_some(ViewCounterEffect::ResetModel)
    }

    /// مقابل `OnPreferenceChanged` بترتيب آثاره؛ تغير
    /// مكافآت يعيد حالة الإشعار ويرجع فورًا بلا إعادة
    /// نموذج كما الأصل.
    pub fn on_preference_changed(
        &mut self,
        pref_name: &str,
        inputs: &ViewCounterInputs,
    ) -> Vec<ViewCounterEffect> {
        if pref_name == REWARDS_ENABLED_PREF {
            return vec![ViewCounterEffect::ResetNotificationState];
        }
        let mut effects = Vec::new();
        if inputs.ads_enabled
            && (pref_name == SPONSORED_ENABLED_PREF
                || pref_name == NEW_TAB_PAGE_SHOW_BACKGROUND_IMAGE)
        {
            effects.push(ViewCounterEffect::RecordSponsoredImagesEnabledP3a);
            if let Some(effect) = self.update_sponsored_images_component_registration(inputs) {
                effects.push(effect);
            }
        }
        effects.push(ViewCounterEffect::ResetModel);
        effects
    }

    /// مقابل `RegisterPageView` بترتيب آثاره وتسجيل
    /// النموذج فعليًا.
    pub fn register_page_view(&mut self) -> [ViewCounterEffect; 4] {
        self.model.register_page_view();
        [
            ViewCounterEffect::AddNewTabCountDelta,
            ViewCounterEffect::RecordNewTabDailyValue,
            ViewCounterEffect::UpdateP3aValues,
            // This will be no-op when component is not ready. (تعليق الأصل)
            ViewCounterEffect::MaybeCheckForSponsoredComponentUpdate,
        ]
    }

    /// مقابل `RecordViewedAdEvent` بقدر آثاره.
    pub fn record_viewed_ad_event(&self) -> [ViewCounterEffect; 3] {
        [
            ViewCounterEffect::AddNewTabTakeoverCountDelta,
            ViewCounterEffect::UpdateP3aValues,
            ViewCounterEffect::TriggerViewedImpression,
        ]
    }

    /// مقابل `RecordClickedAdEvent` بقدر أثره.
    pub fn record_clicked_ad_event(&self) -> ViewCounterEffect {
        ViewCounterEffect::TriggerClicked
    }

    /// مقابل `GetCurrentWallpaperForDisplay` قراريًا.
    pub fn get_current_wallpaper_for_display_decision(
        &self,
        allow_sponsored_content: bool,
        has_takeover_data: bool,
        inputs: &ViewCounterInputs,
    ) -> WallpaperForDisplayDecision {
        if allow_sponsored_content && self.should_show_new_tab_takeover(has_takeover_data, inputs) {
            return WallpaperForDisplayDecision::NewTabTakeover;
        }
        WallpaperForDisplayDecision::NextWallpaper
    }

    /// مقابل `GetNextWallpaperForDisplay`: تدوير فهرس
    /// النموذج ثم قرار الحالية.
    pub fn get_next_wallpaper_for_display_decision(
        &mut self,
        has_background_images_data: bool,
        has_custom_background: bool,
        inputs: &ViewCounterInputs,
    ) -> CurrentWallpaperDecision {
        self.model.rotate_background_wallpaper_image_index();
        self.get_current_wallpaper_decision(
            has_background_images_data,
            has_custom_background,
            inputs,
        )
    }

    /// مقابل `GetCurrentWallpaper` قراريًا.
    pub fn get_current_wallpaper_decision(
        &self,
        has_background_images_data: bool,
        has_custom_background: bool,
        inputs: &ViewCounterInputs,
    ) -> CurrentWallpaperDecision {
        if !self.can_show_background_images(has_background_images_data, inputs) {
            return CurrentWallpaperDecision::None;
        }
        if self.should_show_custom_background_images(inputs) && has_custom_background {
            return CurrentWallpaperDecision::CustomBackground;
        }
        if !has_background_images_data {
            return CurrentWallpaperDecision::None;
        }
        CurrentWallpaperDecision::BackgroundAt {
            index: self.model.current_wallpaper_image_index(),
            random: true,
        }
    }

    /// مقابل `OnGetNewTabTakeoverWallpaper`: غياب
    /// خلفية الاستيلاء يرجع للتالية.
    pub fn on_get_new_tab_takeover_wallpaper(has_takeover_wallpaper: bool) -> CreativeFileDecision {
        if !has_takeover_wallpaper {
            return CreativeFileDecision::NextWallpaper;
        }
        CreativeFileDecision::ShowWallpaper
    }

    /// مقابل فحص ملف الإبداع: مسار مفقود أو ملف غائب
    /// = لا خلفية (مع `DUMP_WILL_BE_NOTREACHED` عند
    /// المضيف)، وموجود = عرضها.
    pub fn check_creative_file_decision(
        file_path_present: bool,
        file_exists: bool,
    ) -> CreativeFileDecision {
        if !file_path_present || !file_exists {
            return CreativeFileDecision::None;
        }
        CreativeFileDecision::ShowWallpaper
    }

    /// مقابل `ParseAndSaveNewTabPageAdsCallback`.
    pub fn parse_and_save_ads_callback(success: bool) -> Option<ViewCounterEffect> {
        (!success).then_some(ViewCounterEffect::DumpWithoutCrashing)
    }

    /// مقابل `UpdateP3AValues`: عينات الهيستوجرامات
    /// الثلاثة من عدّات التخزين عند المضيف، ونسبة
    /// المموّل مقطوعة لعدد صحيح كما الأصل.
    pub fn update_p3a_values(
        new_tab_count: u64,
        new_tab_daily_count: u64,
        new_tab_takeover_count: u64,
    ) -> [HistogramSample; 3] {
        let sponsored = if new_tab_takeover_count == 0 || new_tab_count == 0 {
            HistogramSample {
                name: SPONSORED_NEW_TABS_HISTOGRAM_NAME,
                bucket_index: 0,
                bucket_count: SPONSORED_NEW_TABS_BUCKETS.len() as i32 + 1,
            }
        } else {
            let ratio = (new_tab_takeover_count as f64 / new_tab_count as f64) * 100.0;
            histogram_sample(
                SPONSORED_NEW_TABS_HISTOGRAM_NAME,
                &SPONSORED_NEW_TABS_BUCKETS,
                ratio as i32,
            )
        };
        [
            histogram_sample(
                NEW_TABS_CREATED_HISTOGRAM_NAME,
                &NEW_TABS_CREATED_METRIC_BUCKETS,
                new_tab_count as i32,
            ),
            histogram_sample(
                NEW_TABS_CREATED_DAILY_HISTOGRAM_NAME,
                &NEW_TABS_CREATED_METRIC_BUCKETS,
                new_tab_daily_count as i32,
            ),
            sponsored,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // حالات `view_counter_service_unittest.cc` القرارية.
    fn opted_in() -> ViewCounterInputs {
        ViewCounterInputs {
            show_background_image: true,
            sponsored_enabled: true,
            ads_enabled: true,
            is_android: false,
            custom_background_supported: false,
            should_show_custom_background: false,
        }
    }

    #[test]
    fn can_show_new_tab_takeover_and_opt_outs() {
        let service = ViewCounterService::new(true);
        assert!(service.can_show_new_tab_takeover(true, &opted_in()));
        // CannotShowSponsoredContentIfOptedOut
        let mut inputs = opted_in();
        inputs.sponsored_enabled = false;
        assert!(!service.can_show_new_tab_takeover(true, &inputs));
        // CannotShowSponsoredContentIfUninitialized/Malformed:
        // لا بيانات استيلاء.
        assert!(!service.can_show_new_tab_takeover(false, &opted_in()));
        // ActiveOptedInWithNTPBackgoundOption: خلفية مغلقة.
        inputs = opted_in();
        inputs.show_background_image = false;
        assert!(!service.can_show_new_tab_takeover(true, &inputs));
        // لغة غير مدعومة أو بلا إعلانات: لا استيلاء.
        assert!(!ViewCounterService::new(false).can_show_new_tab_takeover(true, &opted_in()));
        inputs = opted_in();
        inputs.ads_enabled = false;
        assert!(!service.can_show_new_tab_takeover(true, &inputs));
    }

    #[test]
    fn can_show_background_images_and_android_exception() {
        let service = ViewCounterService::new(true);
        assert!(service.can_show_background_images(true, &opted_in()));
        assert!(!service.can_show_background_images(false, &opted_in()));
        let mut inputs = opted_in();
        inputs.show_background_image = false;
        // CannotShowBackgroundImagesIfOptedOut (غير أندرويد)
        assert!(!service.can_show_background_images(true, &inputs));
        inputs.is_android = true;
        assert!(service.can_show_background_images(true, &inputs));
        // خلفية مخصصة وحدها تكفي عند دعمها.
        inputs = opted_in();
        inputs.custom_background_supported = true;
        inputs.should_show_custom_background = true;
        assert!(service.can_show_background_images(false, &inputs));
        assert_eq!(
            service.get_current_wallpaper_decision(false, true, &inputs),
            CurrentWallpaperDecision::CustomBackground
        );
    }

    #[test]
    fn registration_balance_shutdown_and_ads_restart() {
        let mut service = ViewCounterService::new(true);
        // RegistersSponsoredImagesComponentWhenAdsServiceIsInitialized
        assert_eq!(
            service.on_did_initialize_ads_service(&opted_in()),
            [ViewCounterEffect::AddSponsoredImagesOptedInProfile]
        );
        assert!(service.is_sponsored_images_component_registered());
        // ثبات القرار: لا أثر مكرر.
        assert_eq!(
            service.update_sponsored_images_component_registration(&opted_in()),
            None
        );
        // إعادة تشغيل خدمة الإعلانات وهو مسجل: إعادة تسجيل.
        assert_eq!(
            service.on_did_initialize_ads_service(&opted_in()),
            [ViewCounterEffect::RegisterSponsoredImagesComponent]
        );
        // مسح بيانات الإعلانات وهو مسجل: تحديث قسري.
        assert_eq!(
            service.on_did_clear_ads_service_data(),
            Some(ViewCounterEffect::ForceSponsoredComponentUpdate)
        );
        // انسحاب ثم مسح: لا إعادة تسجيل ضد رغبته.
        let mut inputs = opted_in();
        inputs.show_background_image = false;
        assert_eq!(
            service.update_sponsored_images_component_registration(&inputs),
            Some(ViewCounterEffect::RemoveSponsoredImagesOptedInProfile)
        );
        assert_eq!(service.on_did_clear_ads_service_data(), None);
        // DoesNotUnregister...WhenNeverOptedIn
        assert_eq!(service.shutdown(), None);

        // UnregistersSponsoredImagesComponentOnShutdownWhenOptedIn
        let mut service = ViewCounterService::new(true);
        service.on_did_initialize_ads_service(&opted_in());
        assert_eq!(
            service.shutdown(),
            Some(ViewCounterEffect::RemoveSponsoredImagesOptedInProfile)
        );
        assert!(!service.is_sponsored_images_component_registered());
    }

    #[test]
    fn preference_change_effects_match_original_order() {
        let mut service = ViewCounterService::new(true);
        assert_eq!(
            service.on_preference_changed(REWARDS_ENABLED_PREF, &opted_in()),
            [ViewCounterEffect::ResetNotificationState]
        );
        assert_eq!(
            service.on_preference_changed(SPONSORED_ENABLED_PREF, &opted_in()),
            [
                ViewCounterEffect::RecordSponsoredImagesEnabledP3a,
                ViewCounterEffect::AddSponsoredImagesOptedInProfile,
                ViewCounterEffect::ResetModel,
            ]
        );
        assert_eq!(
            service.on_preference_changed("unrelated.pref", &opted_in()),
            [ViewCounterEffect::ResetModel]
        );
        assert_eq!(
            ViewCounterService::on_content_setting_changed(true),
            Some(ViewCounterEffect::ResetModel)
        );
        assert_eq!(ViewCounterService::on_content_setting_changed(false), None);
    }

    #[test]
    fn page_view_and_p3a_histogram_buckets() {
        let mut service = ViewCounterService::new(true);
        assert_eq!(
            service.register_page_view(),
            [
                ViewCounterEffect::AddNewTabCountDelta,
                ViewCounterEffect::RecordNewTabDailyValue,
                ViewCounterEffect::UpdateP3aValues,
                ViewCounterEffect::MaybeCheckForSponsoredComponentUpdate,
            ]
        );
        // NewTabsCreatedDailyHistogram: حدود [0,1,2,3,4,8,15]
        // بأول حد >= القيمة.
        for (count, bucket) in [(0, 0), (1, 1), (2, 2), (4, 4), (5, 5), (16, 7)] {
            let samples = ViewCounterService::update_p3a_values(count, count, 0);
            assert_eq!(samples[1].name, NEW_TABS_CREATED_DAILY_HISTOGRAM_NAME);
            assert_eq!(samples[1].bucket_index, bucket, "count {count}");
            assert_eq!(samples[1].bucket_count, 8);
            // لا استيلاء: عينة النسبة صفر دائمًا.
            assert_eq!(samples[2].bucket_index, 0);
        }
        // نسبة 25% تقع في حد 30 (فهرس 3).
        let samples = ViewCounterService::update_p3a_values(4, 4, 1);
        assert_eq!(samples[2].bucket_index, 3);
        assert_eq!(P3A_REPORT_INTERVAL, Duration::from_secs(6 * 3600));
    }

    #[test]
    fn wallpaper_display_and_creative_file_decisions() {
        let mut service = ViewCounterService::new(true);
        service.reset_model(&opted_in(), Some(&[2, 1]), Some(3));
        assert!(service.model().show_wallpaper_for_testing());
        assert!(service
            .model()
            .show_new_tab_takeover_wallpaper_for_testing());
        assert_eq!(
            service.get_current_wallpaper_decision(true, false, &opted_in()),
            CurrentWallpaperDecision::BackgroundAt {
                index: service.model().current_wallpaper_image_index(),
                random: true,
            }
        );
        assert_eq!(
            ViewCounterService::on_get_new_tab_takeover_wallpaper(false),
            CreativeFileDecision::NextWallpaper
        );
        assert_eq!(
            ViewCounterService::check_creative_file_decision(false, true),
            CreativeFileDecision::None
        );
        assert_eq!(
            ViewCounterService::check_creative_file_decision(true, false),
            CreativeFileDecision::None
        );
        assert_eq!(
            ViewCounterService::check_creative_file_decision(true, true),
            CreativeFileDecision::ShowWallpaper
        );
        assert_eq!(
            ViewCounterService::parse_and_save_ads_callback(false),
            Some(ViewCounterEffect::DumpWithoutCrashing)
        );
        assert_eq!(ViewCounterService::parse_and_save_ads_callback(true), None);
        assert!(ViewCounterService::constructor_ads_decision(true, true));
        assert!(!ViewCounterService::constructor_ads_decision(true, false));
    }
}
