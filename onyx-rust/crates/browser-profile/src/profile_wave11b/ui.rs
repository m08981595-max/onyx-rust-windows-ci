//! مستهلك وحدة `view_counter_service` داخل
//! `ProfileUi`: قرارات مشاهدة تبويب جديد وتغير prefs
//! الخلفية وإغلاق البروفايل. لا محتوى مموّل يُعرض
//! بلا خدمة مقابلنا؛ الآثار للمضيف بترتيب الأصل.

use onyx_rust_ui::view_counter_service::{
    CurrentWallpaperDecision, HistogramSample, ViewCounterEffect, ViewCounterInputs,
    ViewCounterService,
};

use super::Wave11bGate;

/// نتيجة حدث مشاهدة صفحة تبويب جديد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTabPageViewOutcome {
    pub effects: [ViewCounterEffect; 4],
    pub can_show_new_tab_takeover: bool,
    pub wallpaper: CurrentWallpaperDecision,
    pub p3a_samples: [HistogramSample; 3],
    pub gate: Wave11bGate,
}

/// مستهلك وحدة ui الجديدة داخل `ProfileUi`.
pub struct Wave11bUi {
    service: ViewCounterService,
    pub page_views: u64,
}

impl std::fmt::Debug for Wave11bUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wave11bUi")
            .field("page_views", &self.page_views)
            .finish_non_exhaustive()
    }
}

impl Default for Wave11bUi {
    fn default() -> Self {
        Self::new(true)
    }
}

impl Wave11bUi {
    pub fn new(is_supported_locale: bool) -> Self {
        Self {
            service: ViewCounterService::new(is_supported_locale),
            page_views: 0,
        }
    }

    /// حدث مشاهدة تبويب جديد حقيقي: تسجيل المشاهدة
    /// وقرارا الاستيلاء/الخلفية وعينات P3A بقرار
    /// الوحدة؛ بيانات الاستيلاء/الصور عند المضيف.
    pub fn on_new_tab_page_view(
        &mut self,
        inputs: &ViewCounterInputs,
        has_takeover_data: bool,
        has_background_images_data: bool,
        has_custom_background: bool,
    ) -> NewTabPageViewOutcome {
        self.page_views += 1;
        let effects = self.service.register_page_view();
        NewTabPageViewOutcome {
            effects,
            can_show_new_tab_takeover: self
                .service
                .can_show_new_tab_takeover(has_takeover_data, inputs),
            wallpaper: self.service.get_current_wallpaper_decision(
                has_background_images_data,
                has_custom_background,
                inputs,
            ),
            p3a_samples: ViewCounterService::update_p3a_values(self.page_views, self.page_views, 0),
            gate: Wave11bGate::NeedsOwnService,
        }
    }

    /// حدث تغير pref خلفية/مموّل من الإعدادات: آثار
    /// الوحدة بترتيبها، وإعادة النموذج عند طلبها.
    pub fn on_preference_changed(
        &mut self,
        pref_name: &str,
        inputs: &ViewCounterInputs,
    ) -> Vec<ViewCounterEffect> {
        let effects = self.service.on_preference_changed(pref_name, inputs);
        if effects.contains(&ViewCounterEffect::ResetModel) {
            self.service.reset_model(inputs, None, None);
        }
        effects
    }

    /// إغلاق البروفايل: إلغاء تسجيل مكوّن المموّل إن
    /// كان مسجلًا.
    pub fn on_profile_closed(&mut self) -> Option<ViewCounterEffect> {
        self.service.shutdown()
    }

    pub fn is_sponsored_images_component_registered(&self) -> bool {
        self.service.is_sponsored_images_component_registered()
    }
}
