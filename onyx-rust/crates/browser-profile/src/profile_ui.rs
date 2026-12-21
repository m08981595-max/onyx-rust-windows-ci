//! ProfileUi — خدمة واجهة/NTP لبروفايل واحد عندنا: تصل
//! جزيرتي `ntp_service` و`ntp_wallpapers` من `crates/ui`
//! بحالة بروفايل وأحداث ونتائج typed، على نمط بقية
//! `profile_*`. الأنواع المساندة من `ntp_common`/
//! `ntp_data`/`view_counter_model` مستوردة فقط لأن توقيعات
//! الجزيرتين تحملها.
//!
//! حدود صريحة: لا سيرفر محتوى مموّل ولا مكوّن صور من
//! Brave ولا وجهاتها — تسجيل مكوّن sponsored وتحديثه
//! وtakeover والمواقع المموّلة كلها تُحسم بخطط الجزيرة
//! الأصلية ثم تُرفض تنفيذًا بنتيجة typed (`executed:
//! false`) حتى يقوم مقابلنا. الخلفيات محلية فقط: صورة
//! مستخدم محلية، لون/تدرج، أو بيانات خلفيات محلية يسلّمها
//! المضيف JSON من قرصه (لا `handle_component_data` هنا
//! لأنه يوقف العملية عند غياب الملف كما الأصل؛ المضيف
//! يقرأ ويسلّم النص، والفشل يرجع خطة مفاتيح انهيار
//! `Issue50267` typed بدل إيقاف).

use onyx_rust_ui::new_tab_takeover_disclosure::{
    NewTabTakeoverDisclosurePrefs, INFOBAR_REMAINING_DISPLAY_COUNT_PREF, REWARDS_ENABLED_PREF,
};
use onyx_rust_ui::ntp_color_util::{
    is_readable_on_background, BackgroundWallpaper, LuminanceCache,
    DEFAULT_THRESHOLD_FOR_READABILITY,
};
use onyx_rust_ui::ntp_common::{
    PrefDefault, PrefWrite, NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD,
};
use onyx_rust_ui::ntp_data::{DictValue, NtpBackgroundImagesData, OrderedDict};
use onyx_rust_ui::ntp_grid_stack::{
    grid_sites_reducer, handle_widget_prefs_change, initial_grid_sites_state, load_grid_sites,
    stack_widget_reducer, GridSitesAction, GridSitesEffect, GridSitesState, GridSitesStorageEffect,
    StackWidget, StackWidgetAction, StackWidgetState,
};
use onyx_rust_ui::ntp_service::{
    exclude_dynamic_creatives, filter_campaigns_callback_notifications, get_background_images_data,
    get_new_tab_takeover_is_available, get_sponsored_images_component_id,
    get_sponsored_sites_data_is_available, init_decision, issue50267_crash_keys,
    maybe_check_for_sponsored_component_update_step, maybe_get_sponsored_site_image_file_path,
    migrate_obsolete_local_state_prefs, on_component_ready_steps, on_get_component_json_data,
    on_sponsored_content_component_did_unregister_steps,
    on_sponsored_new_tab_takeover_content_did_update_decision,
    on_sponsored_site_content_did_update_decision, register_local_state_prefs_for_migration,
    register_sponsored_images_component_decision, reset_sponsored_content_data_notifications,
    sponsored_site_image_url_prefix, start_tear_down_steps,
    unregister_sponsored_images_component_steps, ComponentDidUnregisterStep, CrashKeyEntry,
    CrashKeyValue, InitStep, NtpBackgroundImagesServiceObserver, ObserverNotification,
    RegisterSponsoredStep, SponsoredComponentUpdateStep, SponsoredContentUpdateDecision,
    SponsoredImagesOptedInProfiles, SponsoredSiteUpdateDecision, StartTearDownStep, UnregisterStep,
    WallpaperType, DVLOG_INIT_OVERRIDE_PREFIX, NTP_MANIFEST_FILE,
    VLOG_BACKGROUND_IMAGES_COMPONENT_READY, VLOG_REGISTERING_BACKGROUND_IMAGES_COMPONENT,
};
use onyx_rust_ui::ntp_sponsored_content_util::{
    maybe_get_file_path_for_request_path, read_file_to_string, SponsoredCampaign,
};
use onyx_rust_ui::ntp_wallpapers::{
    is_gradient_color, NtpBraveBackgroundWallpaperProvider, NtpCustomBackgroundDelegate,
    NtpGradientWallpaperProvider, NtpSolidColorWallpaperProvider, NtpUseYourOwnWallpaperProvider,
    NtpWallpaperProvider, NtpWallpaperProviderSelector, SelectedWallpaperProvider,
    WALLPAPER_TYPE_COLOR, WALLPAPER_TYPE_IMAGE,
};
use onyx_rust_ui::view_counter_model::ViewCounterModel;

/// مدخلات حد الربط عند إنشاء خدمة واجهة البروفايل.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileUiConfig {
    /// إظهار خلفية NTP أصلًا.
    pub show_background_image: bool,
    /// مسار مكوّن محلي بديل عند المضيف للاختبار/التطوير
    /// (`ntp-sponsored-images-component-path` في الأصل)؛
    /// فارغ = لا مكوّن، ولا تسجيل خادمي عندنا.
    pub local_override_component_path: String,
    /// `brave.rewards.enabled` كما قرأه المضيف لقرار
    /// إفصاح takeover (wave7).
    pub rewards_enabled: bool,
    /// عدّاد عروض إفصاح takeover المتبقي المحفوظ؛
    /// افتراضيه عتبة `ntp_common` المترجمة.
    pub disclosure_remaining_display_count: i32,
    /// عتبة قابلية قراءة إحصاءات NTP على خلفية لونية
    /// (`thresholdForReadability` في colorUtil؛ افتراضيها
    /// قيمة الأصل الابتدائية).
    pub readability_threshold: f64,
}

impl Default for ProfileUiConfig {
    fn default() -> Self {
        Self {
            show_background_image: true,
            local_override_component_path: String::new(),
            rewards_enabled: false,
            disclosure_remaining_display_count:
                NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD,
            readability_threshold: DEFAULT_THRESHOLD_FOR_READABILITY,
        }
    }
}

/// بوابة وحدتي ui (wave7): محتوى مموّل بلا سيرفر مقابل،
/// وتجاوز مسار/مسار إبداع فاسد/ملف محلي مفقود مرفوض typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiWave7Gate {
    NeedsOwnService,
    BlockedTraversal,
    InvalidCreativePath,
    MissingLocalFile,
    ProfileClosed,
}

/// نتيجة حدث تبويب جديد فيه takeover محلي: قرارا الإفصاح
/// وعدّادهما المشترك كما الأصل، وأسماء prefيهما.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TakeoverDisclosureOutcome {
    pub show_infobar: bool,
    pub show_tooltip: bool,
    pub remaining_display_count: i32,
    pub rewards_enabled_pref: &'static str,
    pub remaining_count_pref: &'static str,
    pub gate: UiWave7Gate,
}

/// نتيجة طلب ملف محتوى مموّل محلي محصور في مجلد إبداعه.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsoredContentRequestOutcome {
    pub resolved_path: Option<String>,
    pub gate: UiWave7Gate,
}

/// قيمة خلفية typed كما خرجت من قاموس المزوّد.
#[derive(Debug, Clone, PartialEq)]
pub enum WallpaperValue {
    Null,
    Bool(bool),
    Int(i32),
    Double(f64),
    Text(String),
    List(Vec<WallpaperValue>),
    Dict(Vec<(String, WallpaperValue)>),
}

impl From<&DictValue> for WallpaperValue {
    fn from(value: &DictValue) -> Self {
        match value {
            DictValue::Null => WallpaperValue::Null,
            DictValue::Bool(value) => WallpaperValue::Bool(*value),
            DictValue::Int(value) => WallpaperValue::Int(*value),
            DictValue::Double(value) => WallpaperValue::Double(*value),
            DictValue::String(value) => WallpaperValue::Text(value.clone()),
            DictValue::List(values) => {
                WallpaperValue::List(values.iter().map(WallpaperValue::from).collect())
            }
            DictValue::Dict(entries) => WallpaperValue::Dict(
                entries
                    .iter()
                    .map(|(key, value)| (key.clone(), WallpaperValue::from(value)))
                    .collect(),
            ),
        }
    }
}

/// أي مزوّد خلفية اختاره selector الجزيرة؛ خانة
/// `BraveBackground` عندنا خلفيات محلية فقط بلا سيرفر.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WallpaperProviderKind {
    UseYourOwn,
    Gradient,
    SolidColor,
    LocalBackgrounds,
}

impl From<SelectedWallpaperProvider> for WallpaperProviderKind {
    fn from(selected: SelectedWallpaperProvider) -> Self {
        match selected {
            SelectedWallpaperProvider::UseYourOwn => WallpaperProviderKind::UseYourOwn,
            SelectedWallpaperProvider::Gradient => WallpaperProviderKind::Gradient,
            SelectedWallpaperProvider::SolidColor => WallpaperProviderKind::SolidColor,
            SelectedWallpaperProvider::BraveBackground => WallpaperProviderKind::LocalBackgrounds,
        }
    }
}

/// قرار خلفية NTP typed.
#[derive(Debug, Clone, PartialEq)]
pub enum WallpaperDecision {
    /// إظهار الخلفية معطّل في البروفايل.
    Hidden,
    /// المزوّد المختار بلا خلفية متاحة محليًا.
    NoneAvailable { provider: WallpaperProviderKind },
    Selected {
        provider: WallpaperProviderKind,
        /// قيمة مفتاح `type` في قاموس المزوّد إن وُجدت
        /// (`image`/`color` من ثوابت الجزيرة أو نوع
        /// البيانات المحلية).
        wallpaper_type: Option<String>,
        color: Option<String>,
        image_url: Option<String>,
        random: Option<bool>,
        entries: Vec<(String, WallpaperValue)>,
    },
}

/// حدث بروفايل تستقبله الخدمة من المضيف/المستخدم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileUiEvent {
    SetShowBackgroundImage {
        show: bool,
    },
    /// صورة مستخدم محلية: رابط `chrome://custom-wallpaper/`
    /// ومسار ملف محلي؛ الروابط الشبكية مرفوضة.
    SetCustomImage {
        url: String,
        local_file_path: String,
    },
    ClearCustomImage,
    /// لون صلب `#rrggbb` أو تدرج CSS كما تصنّفه الجزيرة.
    SetColor {
        color: String,
    },
    ClearColor,
    SetRandomWallpaper {
        random: bool,
    },
    /// تثبيت خلفية محلية مفضلة بمدخلات نصية.
    PinPreferredBackground {
        entries: Vec<(String, String)>,
    },
    ClearPreferredBackground,
    /// بيانات خلفيات محلية: نص manifest ‏(`photo.json`)
    /// قرأه المضيف من قرصه ومجلد تثبيته المحلي.
    LoadLocalBackgroundManifest {
        manifest_json: String,
        installed_dir: String,
    },
    ClearLocalBackgrounds,
    /// فتح تبويب جديد: عدّاد العرض يدور محليًا.
    NewTabOpened,
    ProfileClosed,
}

/// أخطاء الخدمة typed — فشل مغلق بلا بديل صامت.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileUiError {
    /// صورة خلفية برابط شبكي/غير محلي.
    RemoteCustomImageForbidden,
    InvalidColor,
    EmptyPreferredBackground,
    /// manifest محلي بلا خلفيات صالحة.
    InvalidLocalBackgroundManifest,
    ProfileClosed,
}

/// نتيجة حدث ناجح typed.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileUiOutcome {
    ShowBackgroundImageChanged {
        show: bool,
    },
    CustomImageChanged,
    CustomImageCleared,
    ColorChanged {
        color: String,
        is_gradient: bool,
    },
    ColorCleared,
    RandomWallpaperChanged {
        random: bool,
    },
    PreferredBackgroundPinned {
        entries: usize,
    },
    PreferredBackgroundCleared,
    LocalBackgroundsLoaded {
        backgrounds: usize,
    },
    LocalBackgroundsCleared,
    NewTabOpened {
        views: u64,
        current_wallpaper_image_index: i32,
    },
    Closed {
        tear_down_steps: [StartTearDownStep; 2],
    },
}

/// خطة تهيئة الخدمة كما تحسمها الجزيرة، مع ما نُفّذ
/// عندنا فعلًا (لا تسجيل مكوّن خادمي أبدًا).
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileUiInitPlan {
    pub original_steps: Vec<InitStep>,
    pub manifest_file: &'static str,
    /// سطر سجل الأصل المقابل للمسار.
    pub original_log_line: String,
    pub sponsored_component_registered: bool,
}

/// سطر ترحيل prefs مهجورة من خطتي الجزيرة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationEntry {
    pub name: &'static str,
    pub default_kind: &'static str,
    pub cleared_by_migration: bool,
}

/// حالة سطح المحتوى المموّل: كله مغلق بلا سيرفر مقابل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsoredStatus {
    pub opted_in_profiles: usize,
    pub takeover_available: bool,
    pub sites_data_available: bool,
    pub component_id: Option<String>,
    /// بادئة صور المواقع المموّلة الداخلية كما في الجزيرة؛
    /// لا تُخدم عندنا بلا بيانات مواقع.
    pub site_image_url_prefix: String,
    pub has_sponsored_server_counterpart: bool,
}

/// طلب سطح مموّل: خطة الأصل محسومة والتنفيذ مرفوض.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsoredRequestOutcome<T> {
    pub original_plan: T,
    pub executed: bool,
}

/// نتيجة وصول مكوّن خلفيات محلي من المضيف.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalComponentReadyOutcome {
    pub original_steps: [onyx_rust_ui::ntp_service::OnComponentReadyStep; 4],
    pub original_log_line: &'static str,
    pub backgrounds: usize,
    pub notification: ObserverNotification,
    /// خطة مفاتيح انهيار `Issue50267` عند manifest غير
    /// صالح، بدل إيقاف العملية كما `handle_component_data`.
    pub crash_keys: Vec<CrashKeyEntry>,
}

/// حالة delegate الخلفية المخصصة عندنا، تنفّذ trait
/// الجزيرة كما يسألها المزوّدون الأربعة.
#[derive(Debug, Default)]
struct ShellCustomBackgroundDelegate {
    custom_image_enabled: bool,
    custom_image_url: String,
    custom_image_local_file_path: String,
    color_enabled: bool,
    color: String,
    random: bool,
    preferred_background: Option<OrderedDict>,
}

impl NtpCustomBackgroundDelegate for ShellCustomBackgroundDelegate {
    fn is_custom_image_background_enabled(&self) -> bool {
        self.custom_image_enabled
    }
    fn get_custom_background_image_local_file_path(&self, url: &str) -> String {
        if url == self.custom_image_url {
            self.custom_image_local_file_path.clone()
        } else {
            String::new()
        }
    }
    fn get_custom_background_image_url(&self) -> String {
        self.custom_image_url.clone()
    }
    fn is_color_background_enabled(&self) -> bool {
        self.color_enabled
    }
    fn get_color(&self) -> String {
        self.color.clone()
    }
    fn should_use_random_value(&self) -> bool {
        self.random
    }
    fn has_preferred_brave_background(&self) -> bool {
        self.preferred_background.is_some()
    }
    fn get_preferred_brave_background(&self) -> OrderedDict {
        self.preferred_background.clone().unwrap_or_default()
    }
}

/// مراقب إشعارات NTP محلي يعدّ ما وصل فعلًا، بتنفيذ
/// trait مراقب الجزيرة.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LocalNtpObserver {
    pub background_images_updates: u64,
    pub sponsored_content_updates: u64,
    pub deprecated_sponsored_content_updates: u64,
    pub sponsored_sites_updates: u64,
}

impl NtpBackgroundImagesServiceObserver for LocalNtpObserver {
    fn on_background_images_data_did_update(&mut self, _data: Option<&NtpBackgroundImagesData>) {
        self.background_images_updates += 1;
    }
    fn deprecated_on_sponsored_content_did_update(&mut self, _data: Option<&OrderedDict>) {
        self.deprecated_sponsored_content_updates += 1;
    }
    fn on_sponsored_content_did_update(&mut self, _data: &OrderedDict) {
        self.sponsored_content_updates += 1;
    }
    fn on_sponsored_sites_data_did_update(&mut self) {
        self.sponsored_sites_updates += 1;
    }
}

/// خدمة واجهة/NTP بروفايل واحد: خلفيات محلية وبوابة
/// sponsored مغلقة وحالة وأحداث ونتائج typed.
pub struct ProfileUi {
    config: ProfileUiConfig,
    closed: bool,
    delegate: ShellCustomBackgroundDelegate,
    background_data: Option<NtpBackgroundImagesData>,
    view_counter: ViewCounterModel,
    sponsored_opted_in: SponsoredImagesOptedInProfiles,
    observer: LocalNtpObserver,
    new_tab_views: u64,
    events: Vec<ProfileUiEvent>,
    disclosure: NewTabTakeoverDisclosurePrefs,
    sponsored_campaigns: Vec<SponsoredCampaign>,
    luminance_cache: LuminanceCache,
    grid_sites: GridSitesState,
    stack_widgets: StackWidgetState,
    wave11b: crate::profile_wave11b::ui::Wave11bUi,
}

impl std::fmt::Debug for ProfileUi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileUi")
            .field("closed", &self.closed)
            .field("new_tab_views", &self.new_tab_views)
            .field(
                "local_backgrounds",
                &self.background_data.as_ref().map(|d| d.backgrounds.len()),
            )
            .finish_non_exhaustive()
    }
}

impl Default for ProfileUi {
    fn default() -> Self {
        Self::new(ProfileUiConfig::default())
    }
}

impl ProfileUi {
    pub fn new(config: ProfileUiConfig) -> Self {
        let mut view_counter = ViewCounterModel::new(true);
        // لا takeover مموّل عندنا أبدًا بلا سيرفر مقابل.
        view_counter.set_show_new_tab_takeover_wallpaper(false);
        view_counter.set_show_wallpaper(config.show_background_image);
        let disclosure = NewTabTakeoverDisclosurePrefs {
            rewards_enabled: config.rewards_enabled,
            infobar_remaining_display_count: config.disclosure_remaining_display_count,
        };
        Self {
            config,
            closed: false,
            delegate: ShellCustomBackgroundDelegate::default(),
            background_data: None,
            view_counter,
            sponsored_opted_in: SponsoredImagesOptedInProfiles::new(),
            observer: LocalNtpObserver::default(),
            new_tab_views: 0,
            events: Vec::new(),
            disclosure,
            sponsored_campaigns: Vec::new(),
            luminance_cache: LuminanceCache::new(),
            grid_sites: initial_grid_sites_state(),
            stack_widgets: StackWidgetState::default(),
            wave11b: crate::profile_wave11b::ui::Wave11bUi::default(),
        }
    }

    /// خطة التهيئة كما تحسمها الجزيرة لمسار override
    /// المحلي أو غيابه؛ تسجيل المكوّن الخادمي لا يُنفَّذ.
    pub fn init_plan(&self) -> ProfileUiInitPlan {
        let override_path = &self.config.local_override_component_path;
        let original_log_line = if override_path.is_empty() {
            VLOG_REGISTERING_BACKGROUND_IMAGES_COMPONENT.to_string()
        } else {
            format!("{DVLOG_INIT_OVERRIDE_PREFIX}{override_path}")
        };
        ProfileUiInitPlan {
            original_steps: init_decision(override_path, false),
            manifest_file: NTP_MANIFEST_FILE,
            original_log_line,
            sponsored_component_registered: false,
        }
    }

    /// خطة ترحيل prefs المحلية المهجورة من جزيرة الخدمة:
    /// التسجيل للترحيل ومسحها بترتيب الأصل.
    pub fn migration_plan() -> Vec<MigrationEntry> {
        let cleared: Vec<&'static str> = migrate_obsolete_local_state_prefs()
            .into_iter()
            .map(|write| match write {
                PrefWrite::ClearPref(name) => name,
                PrefWrite::SetBoolean(name, _) => name,
            })
            .collect();
        register_local_state_prefs_for_migration()
            .into_iter()
            .map(|registration| MigrationEntry {
                name: registration.name,
                default_kind: match registration.default {
                    PrefDefault::Boolean(_) => "boolean",
                    PrefDefault::Integer(_) => "integer",
                    PrefDefault::List => "list",
                    PrefDefault::Dictionary => "dictionary",
                    PrefDefault::String(_) => "string",
                },
                cleared_by_migration: cleared.contains(&registration.name),
            })
            .collect()
    }

    /// حسم خلفية NTP الحالية بمزوّدي الجزيرة وselectorها
    /// بأولوية الأصل، وبيانات محلية فقط في الخانة الأخيرة.
    pub fn wallpaper(&self) -> WallpaperDecision {
        if !self.config.show_background_image {
            return WallpaperDecision::Hidden;
        }
        let use_your_own = NtpUseYourOwnWallpaperProvider::new(&self.delegate);
        let gradient = NtpGradientWallpaperProvider::new(&self.delegate);
        let solid = NtpSolidColorWallpaperProvider::new(&self.delegate);
        let get_data = || get_background_images_data(self.background_data.as_ref());
        let local_backgrounds =
            NtpBraveBackgroundWallpaperProvider::new(&self.delegate, &get_data, &self.view_counter);
        let selector =
            NtpWallpaperProviderSelector::new(&use_your_own, &gradient, &solid, &local_backgrounds);
        let provider = WallpaperProviderKind::from(selector.get_wallpaper_provider());
        let Some(dict) = NtpWallpaperProvider::maybe_get_wallpaper(selector.selected_provider())
        else {
            return WallpaperDecision::NoneAvailable { provider };
        };
        let text = |key: &str| match dict.get(key) {
            Some(DictValue::String(value)) => Some(value.clone()),
            _ => None,
        };
        let wallpaper_type = text("type");
        // ثوابت نوع الخلفية في الجزيرة هي مرجع التحقق
        // لصور/ألوان المستخدم؛ نوع البيانات المحلية يمر
        // كما هو من قاموسها.
        debug_assert!(
            wallpaper_type.as_deref() != Some(WALLPAPER_TYPE_IMAGE)
                || provider == WallpaperProviderKind::UseYourOwn
        );
        debug_assert!(
            wallpaper_type.as_deref() != Some(WALLPAPER_TYPE_COLOR)
                || matches!(
                    provider,
                    WallpaperProviderKind::Gradient | WallpaperProviderKind::SolidColor
                )
        );
        WallpaperDecision::Selected {
            provider,
            wallpaper_type,
            color: text("wallpaperColor"),
            image_url: text("wallpaperImageUrl"),
            random: match dict.get("random") {
                Some(DictValue::Bool(value)) => Some(*value),
                _ => None,
            },
            entries: dict
                .entries()
                .iter()
                .map(|(key, value)| (key.clone(), WallpaperValue::from(value)))
                .collect(),
        }
    }

    pub fn observer(&self) -> LocalNtpObserver {
        self.observer
    }

    pub fn new_tab_views(&self) -> u64 {
        self.new_tab_views
    }

    /// حالة سطح sponsored: مغلق كله بلا مقابل خادمي.
    pub fn sponsored_status(&self) -> SponsoredStatus {
        SponsoredStatus {
            opted_in_profiles: self.sponsored_opted_in.count(),
            takeover_available: get_new_tab_takeover_is_available(true, None, None)
                || get_new_tab_takeover_is_available(false, None, None),
            sites_data_available: get_sponsored_sites_data_is_available(None),
            component_id: get_sponsored_images_component_id(None).map(str::to_string),
            site_image_url_prefix: sponsored_site_image_url_prefix(),
            has_sponsored_server_counterpart: false,
        }
    }

    /// طلب تسجيل مكوّن sponsored: خطة الأصل محسومة
    /// والتنفيذ مرفوض، ولا بروفايل يُعدّ مختارًا.
    pub fn request_sponsored_registration(&self) -> SponsoredRequestOutcome<RegisterSponsoredStep> {
        SponsoredRequestOutcome {
            original_plan: register_sponsored_images_component_decision(false),
            executed: false,
        }
    }

    /// طلب فحص تحديث مكوّن sponsored (عادي/قسرّي): خطة
    /// الأصل محسومة والتنفيذ مرفوض.
    pub fn request_sponsored_component_update(
        &self,
        force: bool,
    ) -> SponsoredRequestOutcome<SponsoredComponentUpdateStep> {
        SponsoredRequestOutcome {
            original_plan: if force {
                onyx_rust_ui::ntp_service::force_sponsored_component_update_step()
            } else {
                maybe_check_for_sponsored_component_update_step()
            },
            executed: false,
        }
    }

    /// قرار وصول محتوى takeover من الجزيرة؛ بلا قاموس
    /// إعادة ضبط وإشعاراتها، وبقاموس فلترة حملات تُستبعد
    /// منها الديناميكية ثم إشعارا الأصل — وكلها محلية
    /// العدّ فقط، لا محتوى يُعرض.
    pub fn on_sponsored_takeover_update(
        &mut self,
        campaigns: Option<Vec<Vec<WallpaperType>>>,
    ) -> (SponsoredContentUpdateDecision, Vec<Vec<WallpaperType>>) {
        let decision =
            on_sponsored_new_tab_takeover_content_did_update_decision(campaigns.is_some());
        match decision {
            SponsoredContentUpdateDecision::InvalidateAndReset => {
                for notification in reset_sponsored_content_data_notifications() {
                    self.notify_observer(notification);
                }
                (decision, Vec::new())
            }
            SponsoredContentUpdateDecision::FilterCampaignsInBackground => {
                let filtered = exclude_dynamic_creatives(campaigns.unwrap_or_default());
                for notification in filter_campaigns_callback_notifications() {
                    self.notify_observer(notification);
                }
                (decision, filtered)
            }
        }
    }

    /// قرار وصول بيانات مواقع مموّلة؛ صورة موقع لا تُخدم
    /// أبدًا بلا مجلد مكوّن وبيانات صالحة عندنا.
    pub fn on_sponsored_sites_update(
        &mut self,
        has_dict: bool,
        request_path: &str,
    ) -> (SponsoredSiteUpdateDecision, Option<String>) {
        let decision = on_sponsored_site_content_did_update_decision(has_dict);
        if decision == SponsoredSiteUpdateDecision::InvalidateResetAndNotify {
            self.notify_observer(ObserverNotification::SponsoredSitesDataDidUpdate);
        }
        let file_path = maybe_get_sponsored_site_image_file_path(None, false, &[], request_path);
        (decision, file_path)
    }

    /// خطط إلغاء مكوّن sponsored كما في الجزيرة (يدوي/
    /// من المكوّن)؛ تُرجع typed ولا تُنفَّذ على خادم.
    pub fn sponsored_unregister_plans(
        &self,
    ) -> (
        SponsoredRequestOutcome<[UnregisterStep; 7]>,
        SponsoredRequestOutcome<[ComponentDidUnregisterStep; 6]>,
    ) {
        (
            SponsoredRequestOutcome {
                original_plan: unregister_sponsored_images_component_steps(),
                executed: false,
            },
            SponsoredRequestOutcome {
                original_plan: on_sponsored_content_component_did_unregister_steps(),
                executed: false,
            },
        )
    }

    /// وصول مكوّن خلفيات محلي من المضيف: خطوات الأصل
    /// وبناء البيانات من manifest محلي وإشعار المراقب؛
    /// manifest بلا خلفيات يرجع خطة مفاتيح `Issue50267`.
    pub fn on_local_component_ready(
        &mut self,
        manifest_json: &str,
        installed_dir: &str,
    ) -> LocalComponentReadyOutcome {
        let (data, notification) = on_get_component_json_data(manifest_json, installed_dir);
        let backgrounds = data.backgrounds.len();
        let crash_keys = if data.is_valid() {
            self.view_counter.set_total_image_count(backgrounds as i32);
            self.background_data = Some(data);
            Vec::new()
        } else {
            issue50267_crash_keys(
                false,
                manifest_json.is_empty(),
                !installed_dir.is_empty(),
                NTP_MANIFEST_FILE,
            )
            .into_iter()
            .collect()
        };
        self.notify_observer(notification);
        LocalComponentReadyOutcome {
            original_steps: on_component_ready_steps(),
            original_log_line: VLOG_BACKGROUND_IMAGES_COMPONENT_READY,
            backgrounds,
            notification,
            crash_keys,
        }
    }

    fn notify_observer(&mut self, notification: ObserverNotification) {
        match notification {
            ObserverNotification::BackgroundImagesDataDidUpdate => {
                let data = get_background_images_data(self.background_data.as_ref());
                self.observer.on_background_images_data_did_update(data);
            }
            ObserverNotification::SponsoredContentDidUpdateEmptyDict => {
                self.observer
                    .on_sponsored_content_did_update(&OrderedDict::new());
            }
            ObserverNotification::DeprecatedSponsoredContentDidUpdateNull => {
                self.observer
                    .deprecated_on_sponsored_content_did_update(None);
            }
            ObserverNotification::SponsoredSitesDataDidUpdate => {
                self.observer.on_sponsored_sites_data_did_update();
            }
            ObserverNotification::SponsoredContentDidUpdateDict => {
                self.observer
                    .on_sponsored_content_did_update(&OrderedDict::new());
            }
            ObserverNotification::DeprecatedSponsoredContentDidUpdateData => {
                self.observer
                    .deprecated_on_sponsored_content_did_update(Some(&OrderedDict::new()));
            }
        }
    }

    /// أحداث ناجحة منذ آخر سحب.
    pub fn drain_events(&mut self) -> Vec<ProfileUiEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn handle_event(
        &mut self,
        event: ProfileUiEvent,
    ) -> Result<ProfileUiOutcome, ProfileUiError> {
        if self.closed {
            return Err(ProfileUiError::ProfileClosed);
        }
        let outcome = match &event {
            ProfileUiEvent::SetShowBackgroundImage { show } => {
                self.config.show_background_image = *show;
                self.view_counter.set_show_wallpaper(*show);
                ProfileUiOutcome::ShowBackgroundImageChanged { show: *show }
            }
            ProfileUiEvent::SetCustomImage {
                url,
                local_file_path,
            } => {
                if !url.starts_with("chrome://custom-wallpaper/")
                    || local_file_path.trim().is_empty()
                {
                    return Err(ProfileUiError::RemoteCustomImageForbidden);
                }
                self.delegate.custom_image_enabled = true;
                self.delegate.custom_image_url = url.clone();
                self.delegate.custom_image_local_file_path = local_file_path.clone();
                ProfileUiOutcome::CustomImageChanged
            }
            ProfileUiEvent::ClearCustomImage => {
                self.delegate.custom_image_enabled = false;
                self.delegate.custom_image_url.clear();
                self.delegate.custom_image_local_file_path.clear();
                ProfileUiOutcome::CustomImageCleared
            }
            ProfileUiEvent::SetColor { color } => {
                let gradient = is_gradient_color(color);
                if !gradient && !is_hex_color(color) {
                    return Err(ProfileUiError::InvalidColor);
                }
                if gradient && !color.trim_end().ends_with(')') {
                    return Err(ProfileUiError::InvalidColor);
                }
                self.delegate.color_enabled = true;
                self.delegate.color = color.clone();
                ProfileUiOutcome::ColorChanged {
                    color: color.clone(),
                    is_gradient: gradient,
                }
            }
            ProfileUiEvent::ClearColor => {
                self.delegate.color_enabled = false;
                self.delegate.color.clear();
                ProfileUiOutcome::ColorCleared
            }
            ProfileUiEvent::SetRandomWallpaper { random } => {
                self.delegate.random = *random;
                ProfileUiOutcome::RandomWallpaperChanged { random: *random }
            }
            ProfileUiEvent::PinPreferredBackground { entries } => {
                if entries.is_empty() {
                    return Err(ProfileUiError::EmptyPreferredBackground);
                }
                let mut dict = OrderedDict::new();
                for (key, value) in entries {
                    dict.set_in_place(key, DictValue::String(value.clone()));
                }
                let count = dict.entries().len();
                self.delegate.preferred_background = Some(dict);
                ProfileUiOutcome::PreferredBackgroundPinned { entries: count }
            }
            ProfileUiEvent::ClearPreferredBackground => {
                self.delegate.preferred_background = None;
                ProfileUiOutcome::PreferredBackgroundCleared
            }
            ProfileUiEvent::LoadLocalBackgroundManifest {
                manifest_json,
                installed_dir,
            } => {
                let outcome = self.on_local_component_ready(manifest_json, installed_dir);
                if outcome.backgrounds == 0 {
                    return Err(ProfileUiError::InvalidLocalBackgroundManifest);
                }
                ProfileUiOutcome::LocalBackgroundsLoaded {
                    backgrounds: outcome.backgrounds,
                }
            }
            ProfileUiEvent::ClearLocalBackgrounds => {
                self.background_data = None;
                self.view_counter.set_total_image_count(0);
                ProfileUiOutcome::LocalBackgroundsCleared
            }
            ProfileUiEvent::NewTabOpened => {
                self.view_counter.register_page_view();
                // قرارات عدّاد المشاهدات (موجة 11ب) على
                // الحدث نفسه؛ لا مموّل بلا خدمة مقابلنا.
                let _wave11b_outcome = self.wave11b.on_new_tab_page_view(
                    &onyx_rust_ui::view_counter_service::ViewCounterInputs {
                        show_background_image: self.config.show_background_image,
                        sponsored_enabled: false,
                        ads_enabled: true,
                        is_android: false,
                        custom_background_supported: false,
                        should_show_custom_background: false,
                    },
                    false,
                    self.background_data.is_some(),
                    false,
                );
                self.new_tab_views += 1;
                ProfileUiOutcome::NewTabOpened {
                    views: self.new_tab_views,
                    current_wallpaper_image_index: self
                        .view_counter
                        .current_wallpaper_image_index(),
                }
            }
            ProfileUiEvent::ProfileClosed => {
                self.wave11b.on_profile_closed();
                self.closed = true;
                ProfileUiOutcome::Closed {
                    tear_down_steps: start_tear_down_steps(),
                }
            }
        };
        self.events.push(event);
        Ok(outcome)
    }
}

impl ProfileUi {
    /// حدث تبويب جديد ظهر فيه takeover محلي: قرارا
    /// `new_tab_takeover_disclosure` على عدّادهما المشترك
    /// كما الأصل؛ العرض الفعلي ينقّص العدّاد مرة واحدة،
    /// والمحتوى المموّل نفسه بوابته خدمتنا المقابلة.
    pub fn on_new_tab_takeover_disclosure(
        &mut self,
        rewards_enabled: bool,
        takeover_present: bool,
    ) -> TakeoverDisclosureOutcome {
        self.disclosure.rewards_enabled = rewards_enabled;
        self.config.rewards_enabled = rewards_enabled;
        let show_infobar = takeover_present && self.disclosure.should_display_infobar();
        let show_tooltip =
            takeover_present && self.disclosure.should_auto_display_disclosure_tooltip();
        if show_infobar && !self.closed {
            self.disclosure.record_infobar_was_displayed();
        }
        TakeoverDisclosureOutcome {
            show_infobar: show_infobar && !self.closed,
            show_tooltip: show_tooltip && !self.closed,
            remaining_display_count: self.disclosure.infobar_remaining_display_count,
            rewards_enabled_pref: REWARDS_ENABLED_PREF,
            remaining_count_pref: INFOBAR_REMAINING_DISPLAY_COUNT_PREF,
            gate: if self.closed {
                UiWave7Gate::ProfileClosed
            } else {
                UiWave7Gate::NeedsOwnService
            },
        }
    }

    /// عرض تلميح الإفصاح فعلًا: ينقّص العدّاد المشترك
    /// بقرار الوحدة، ولا يُستدعى إلا إن كان القرار إظهارًا
    /// (عدّاد موجب) فلا يبلغ `CHECK_GT` الأصل.
    pub fn on_takeover_tooltip_displayed(&mut self) -> bool {
        if self.closed || !self.disclosure.should_auto_display_disclosure_tooltip() {
            return false;
        }
        self.disclosure.record_disclosure_tooltip_was_displayed();
        true
    }

    /// كتم إفصاح takeover من المستخدم (شريطًا وتلميحًا؛
    /// عدّاد واحد مشترك كما الأصل).
    pub fn suppress_takeover_disclosure(&mut self) -> i32 {
        self.disclosure.suppress_infobar();
        self.disclosure.suppress_disclosure_tooltip();
        self.disclosure.infobar_remaining_display_count
    }
    pub fn disclosure_remaining_display_count(&self) -> i32 {
        self.disclosure.infobar_remaining_display_count
    }

    /// حملات محتوى مموّل محلية سلّمها المضيف من مكوّن
    /// على القرص؛ مسار إبداع يشير للأب يُرفض typed قبل
    /// `CHECK` الأصل في حارس المسار.
    pub fn set_sponsored_campaigns_local(
        &mut self,
        campaigns: Vec<SponsoredCampaign>,
    ) -> Result<usize, UiWave7Gate> {
        if self.closed {
            return Err(UiWave7Gate::ProfileClosed);
        }
        if campaigns
            .iter()
            .flat_map(|c| &c.creatives)
            .any(|creative| creative.file_path.split('/').any(|part| part == ".."))
        {
            return Err(UiWave7Gate::InvalidCreativePath);
        }
        let count = campaigns.len();
        self.sponsored_campaigns = campaigns;
        Ok(count)
    }

    /// طلب ملف محتوى مموّل من صفحة التبويب الجديد:
    /// حارس `ntp_sponsored_content_util` يحصره في مجلد
    /// إبداع حملة محلية أو أبنائه؛ تجاوز المسار مرفوض،
    /// وبلا حملات محلية لا محتوى يُخترع.
    pub fn on_sponsored_content_request(
        &self,
        request_path: &str,
    ) -> SponsoredContentRequestOutcome {
        if self.closed {
            return SponsoredContentRequestOutcome {
                resolved_path: None,
                gate: UiWave7Gate::ProfileClosed,
            };
        }
        if request_path.split('/').any(|part| part == "..") {
            return SponsoredContentRequestOutcome {
                resolved_path: None,
                gate: UiWave7Gate::BlockedTraversal,
            };
        }
        let resolved =
            maybe_get_file_path_for_request_path(request_path, &self.sponsored_campaigns);
        SponsoredContentRequestOutcome {
            gate: if resolved.is_some() {
                UiWave7Gate::NeedsOwnService
            } else {
                UiWave7Gate::BlockedTraversal
            },
            resolved_path: resolved,
        }
    }

    /// قراءة ملف محتوى مموّل محلي حسمه الحارس؛ المفقود
    /// بوابة typed قبل إيقاف `DUMP_WILL_BE_NOTREACHED`.
    pub fn read_sponsored_content_file_local(
        &self,
        resolved_path: &std::path::Path,
    ) -> Result<String, UiWave7Gate> {
        if self.closed {
            return Err(UiWave7Gate::ProfileClosed);
        }
        if !resolved_path.exists() {
            return Err(UiWave7Gate::MissingLocalFile);
        }
        read_file_to_string(resolved_path).ok_or(UiWave7Gate::MissingLocalFile)
    }
}

impl ProfileUi {
    /// قابلية قراءة إحصاءات NTP على الخلفية الحالية
    /// بقرار `colorUtil.isReadableOnBackground` (موجة
    /// 10 C): لون صلب مفعّل يُحكم بألوان الإحصاءات
    /// الثلاثة، وصورة محلية/لا خلفية قابلة للقراءة كما
    /// الأصل. التدرج لون غير صالح عند الوحدة فيرجع
    /// قابلًا كما حكمها للباطل.
    pub fn background_stats_readable(&mut self) -> bool {
        let background = if self.delegate.color_enabled {
            Some(BackgroundWallpaper::Color {
                wallpaper_color: self.delegate.color.clone(),
                random: Some(self.delegate.random),
            })
        } else if self.delegate.custom_image_enabled {
            Some(BackgroundWallpaper::Image {
                wallpaper_image_url: self.delegate.custom_image_url.clone(),
                random: Some(self.delegate.random),
            })
        } else {
            None
        };
        is_readable_on_background(
            background.as_ref(),
            self.config.readability_threshold,
            &mut self.luminance_cache,
        )
    }

    /// حكم حاوية NTP في الأصل: تظليل الإحصاءات يلزم
    /// فقط بلا خلفية مموّلة وخلفية لونية غير مقروءة.
    pub fn background_stats_need_scrim(&mut self, branded_wallpaper_present: bool) -> bool {
        !branded_wallpaper_present
            && self.delegate.color_enabled
            && !self.background_stats_readable()
    }

    /// ضبط عتبة القراءة (`setThresholdForReadability`)؛
    /// قيمة غير منتهية/سالبة مرفوضة typed.
    pub fn set_readability_threshold(&mut self, threshold: f64) -> Result<f64, ProfileUiError> {
        if self.closed {
            return Err(ProfileUiError::ProfileClosed);
        }
        if !threshold.is_finite() || threshold < 0.0 {
            return Err(ProfileUiError::InvalidColor);
        }
        self.config.readability_threshold = threshold;
        Ok(threshold)
    }

    /// تحميل حالة شبكة المواقع بقرار
    /// `grid_sites_storage.load` (موجة 10 C): تنظيف
    /// المفاتيح القديمة آثارًا للمضيف، والحالة المحللة
    /// عنده تصبح حالة البروفايل.
    pub fn load_grid_sites_state(
        &mut self,
        old_key_present: bool,
        super_referral_key_present: bool,
        stored_state: Option<GridSitesState>,
    ) -> Result<Vec<GridSitesStorageEffect>, ProfileUiError> {
        if self.closed {
            return Err(ProfileUiError::ProfileClosed);
        }
        let (state, effects) =
            load_grid_sites(old_key_present, super_referral_key_present, stored_state);
        self.grid_sites = state;
        Ok(effects)
    }

    pub fn grid_sites_state(&self) -> &GridSitesState {
        &self.grid_sites
    }

    /// تطبيق فعل شبكة مواقع بـreducer الأصل؛ الآثار
    /// (حذف/إعادة ترتيب/استعادة/تراجع/حفظ مؤجل) يرجعها
    /// للمضيف لينفذها بترتيبها، فلا رسائل Chromium هنا.
    pub fn apply_grid_sites_action(
        &mut self,
        action: GridSitesAction,
    ) -> Result<Vec<GridSitesEffect>, ProfileUiError> {
        if self.closed {
            return Err(ProfileUiError::ProfileClosed);
        }
        let initial = initial_grid_sites_state();
        let current = std::mem::replace(&mut self.grid_sites, initial.clone());
        let (state, effects) = grid_sites_reducer(Some(current), initial, action);
        self.grid_sites = state;
        Ok(effects)
    }

    pub fn stack_widget_state(&self) -> &StackWidgetState {
        &self.stack_widgets
    }

    /// تقديم ودجت مكدس بـreducer الأصل.
    pub fn set_foreground_stack_widget(
        &mut self,
        widget: StackWidget,
    ) -> Result<&StackWidgetState, ProfileUiError> {
        if self.closed {
            return Err(ProfileUiError::ProfileClosed);
        }
        let current = std::mem::take(&mut self.stack_widgets);
        self.stack_widgets = stack_widget_reducer(
            current,
            StackWidgetAction::SetForegroundStackWidget { widget },
        );
        Ok(&self.stack_widgets)
    }

    /// تغيّر تفضيلات إظهار الودجتات بحكم
    /// `handleWidgetPrefsChange`: إظهار جديد يقدّم
    /// الودجت وإخفاء جديد يزيله من المكدس.
    pub fn on_stack_widget_prefs_change(
        &mut self,
        show_rewards: bool,
        show_brave_talk: bool,
        show_brave_vpn: bool,
        show_bitcoin_dot_com: bool,
    ) -> Result<&StackWidgetState, ProfileUiError> {
        if self.closed {
            return Err(ProfileUiError::ProfileClosed);
        }
        let old_state = self.stack_widgets.clone();
        let mut new_state = old_state.clone();
        new_state.show_rewards = show_rewards;
        new_state.show_brave_talk = show_brave_talk;
        new_state.show_brave_vpn = show_brave_vpn;
        new_state.show_bitcoin_dot_com = show_bitcoin_dot_com;
        self.stack_widgets = handle_widget_prefs_change(new_state, &old_state);
        Ok(&self.stack_widgets)
    }
}

/// لون صلب سداسي `#rgb`/`#rrggbb`/`#rrggbbaa`.
fn is_hex_color(color: &str) -> bool {
    let Some(hex) = color.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

/// قيمة مفتاح انهيار كنص للعرض عند حد الربط.
pub fn crash_key_value_text(value: &CrashKeyValue) -> String {
    match value {
        CrashKeyValue::Bool(value) => value.to_string(),
        CrashKeyValue::String64(value) => value.clone(),
    }
}

thread_local! {
    /// خدمة UI على خيط الواجهة: عدّاد العرض المترجم
    /// `Rc` فلا تدخل حالة `Send` عامة (نمط PSST).
    static SERVICE: std::cell::RefCell<ProfileUi> =
        std::cell::RefCell::new(ProfileUi::default());
}

/// تشغيل دالة على خدمة UI الخيطية الحالية.
pub fn with_service<R>(f: impl FnOnce(&mut ProfileUi) -> R) -> R {
    SERVICE.with(|service| f(&mut service.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL_MANIFEST: &str = r#"{
        "schemaVersion": 1,
        "images": [
            {"source": "onyx-a.jpg", "author": "Local", "link": "onyx://credits"},
            {"source": "onyx-b.jpg", "author": "Local", "link": "onyx://credits"}
        ]
    }"#;

    #[test]
    fn default_has_no_wallpaper_and_no_sponsored_server() {
        let service = ProfileUi::default();
        assert_eq!(
            service.wallpaper(),
            WallpaperDecision::NoneAvailable {
                provider: WallpaperProviderKind::LocalBackgrounds
            }
        );
        let sponsored = service.sponsored_status();
        assert_eq!(sponsored.opted_in_profiles, 0);
        assert!(!sponsored.takeover_available);
        assert!(!sponsored.sites_data_available);
        assert_eq!(sponsored.component_id, None);
        assert!(!sponsored.has_sponsored_server_counterpart);
        let registration = service.request_sponsored_registration();
        assert!(!registration.executed);
        assert_eq!(registration.original_plan, RegisterSponsoredStep::Observe);
        assert!(!service.request_sponsored_component_update(true).executed);
        let (manual, from_component) = service.sponsored_unregister_plans();
        assert!(!manual.executed && !from_component.executed);
        assert_eq!(manual.original_plan.len(), 7);
        assert_eq!(from_component.original_plan.len(), 6);
    }

    #[test]
    fn init_and_migration_plans_are_typed_and_gated() {
        let service = ProfileUi::default();
        let plan = service.init_plan();
        assert_eq!(
            plan.original_steps,
            [InitStep::RegisterBackgroundImagesComponent]
        );
        assert_eq!(plan.manifest_file, "photo.json");
        assert!(!plan.sponsored_component_registered);

        let local = ProfileUi::new(ProfileUiConfig {
            local_override_component_path: "/local/ntp-component".into(),
            ..Default::default()
        });
        let local_plan = local.init_plan();
        assert!(local_plan
            .original_steps
            .contains(&InitStep::LoadComponentFromOverridePath));
        assert!(local_plan
            .original_log_line
            .contains("/local/ntp-component"));

        let migration = ProfileUi::migration_plan();
        assert_eq!(migration.len(), 4);
        assert!(migration.iter().all(|entry| entry.cleared_by_migration));
    }

    #[test]
    fn wallpaper_priority_custom_then_gradient_then_solid() {
        let mut service = ProfileUi::default();
        service
            .handle_event(ProfileUiEvent::SetColor {
                color: "#112233".into(),
            })
            .unwrap();
        match service.wallpaper() {
            WallpaperDecision::Selected {
                provider,
                wallpaper_type,
                color,
                ..
            } => {
                assert_eq!(provider, WallpaperProviderKind::SolidColor);
                assert_eq!(wallpaper_type.as_deref(), Some(WALLPAPER_TYPE_COLOR));
                assert_eq!(color.as_deref(), Some("#112233"));
            }
            other => panic!("expected solid color, got {other:?}"),
        }

        let outcome = service
            .handle_event(ProfileUiEvent::SetColor {
                color: "linear-gradient(160deg,#000,#333)".into(),
            })
            .unwrap();
        assert_eq!(
            outcome,
            ProfileUiOutcome::ColorChanged {
                color: "linear-gradient(160deg,#000,#333)".into(),
                is_gradient: true,
            }
        );
        assert!(matches!(
            service.wallpaper(),
            WallpaperDecision::Selected {
                provider: WallpaperProviderKind::Gradient,
                ..
            }
        ));

        assert_eq!(
            service.handle_event(ProfileUiEvent::SetCustomImage {
                url: "https://example.com/wallpaper.jpg".into(),
                local_file_path: "/tmp/wallpaper.jpg".into(),
            }),
            Err(ProfileUiError::RemoteCustomImageForbidden)
        );
        service
            .handle_event(ProfileUiEvent::SetCustomImage {
                url: "chrome://custom-wallpaper/foo.jpg".into(),
                local_file_path: "/home/user/foo.jpg".into(),
            })
            .unwrap();
        match service.wallpaper() {
            WallpaperDecision::Selected {
                provider,
                wallpaper_type,
                image_url,
                ..
            } => {
                assert_eq!(provider, WallpaperProviderKind::UseYourOwn);
                assert_eq!(wallpaper_type.as_deref(), Some(WALLPAPER_TYPE_IMAGE));
                assert_eq!(
                    image_url.as_deref(),
                    Some("chrome://custom-wallpaper/foo.jpg")
                );
            }
            other => panic!("expected custom image, got {other:?}"),
        }

        assert_eq!(
            service.handle_event(ProfileUiEvent::SetColor {
                color: "not-a-color".into(),
            }),
            Err(ProfileUiError::InvalidColor)
        );
        service
            .handle_event(ProfileUiEvent::SetShowBackgroundImage { show: false })
            .unwrap();
        assert_eq!(service.wallpaper(), WallpaperDecision::Hidden);
    }

    #[test]
    fn local_manifest_loads_backgrounds_and_invalid_gives_crash_keys() {
        let mut service = ProfileUi::default();
        let outcome = service.on_local_component_ready(LOCAL_MANIFEST, "/local/bg");
        assert_eq!(outcome.backgrounds, 2);
        assert!(outcome.crash_keys.is_empty());
        assert_eq!(
            outcome.notification,
            ObserverNotification::BackgroundImagesDataDidUpdate
        );
        assert_eq!(service.observer().background_images_updates, 1);
        match service.wallpaper() {
            WallpaperDecision::Selected {
                provider,
                image_url,
                ..
            } => {
                assert_eq!(provider, WallpaperProviderKind::LocalBackgrounds);
                assert!(image_url
                    .as_deref()
                    .unwrap_or_default()
                    .starts_with("chrome://background-wallpaper/"));
            }
            other => panic!("expected local background, got {other:?}"),
        }

        let mut invalid = ProfileUi::default();
        let outcome = invalid.on_local_component_ready("{}", "/local/bg");
        assert_eq!(outcome.backgrounds, 0);
        assert_eq!(outcome.crash_keys.len(), 5);
        assert_eq!(outcome.crash_keys[0].group, "Issue50267");
        assert_eq!(crash_key_value_text(&outcome.crash_keys[0].value), "false");
        assert_eq!(
            invalid.handle_event(ProfileUiEvent::LoadLocalBackgroundManifest {
                manifest_json: "{}".into(),
                installed_dir: "/local/bg".into(),
            }),
            Err(ProfileUiError::InvalidLocalBackgroundManifest)
        );
    }

    #[test]
    fn sponsored_updates_filter_dynamic_and_notify_locally() {
        let mut service = ProfileUi::default();
        let (decision, filtered) = service.on_sponsored_takeover_update(Some(vec![
            vec![
                WallpaperType::StaticNewTabTakeover,
                WallpaperType::DynamicNewTabTakeover,
            ],
            vec![WallpaperType::DynamicNewTabTakeover],
        ]));
        assert_eq!(
            decision,
            SponsoredContentUpdateDecision::FilterCampaignsInBackground
        );
        assert_eq!(filtered, vec![vec![WallpaperType::StaticNewTabTakeover]]);
        assert_eq!(service.observer().sponsored_content_updates, 1);
        assert_eq!(service.observer().deprecated_sponsored_content_updates, 1);

        let (decision, file_path) = service.on_sponsored_sites_update(false, "campaign/image.webp");
        assert_eq!(
            decision,
            SponsoredSiteUpdateDecision::InvalidateResetAndNotify
        );
        assert_eq!(file_path, None);
        assert_eq!(service.observer().sponsored_sites_updates, 1);
    }

    #[test]
    fn wave7_ui_units_have_profile_consumer() {
        use onyx_rust_ui::ntp_sponsored_content_util::SponsoredCreative;
        let mut service = ProfileUi::default();
        assert_eq!(service.disclosure_remaining_display_count(), 5);
        let outcome = service.on_new_tab_takeover_disclosure(false, true);
        assert!(outcome.show_infobar && outcome.show_tooltip);
        assert_eq!(outcome.remaining_display_count, 4);
        assert_eq!(outcome.rewards_enabled_pref, "brave.rewards.enabled");
        assert_eq!(outcome.gate, UiWave7Gate::NeedsOwnService);
        // Rewards مفعّلة: لا إفصاح ولا تنقيص.
        let outcome = service.on_new_tab_takeover_disclosure(true, true);
        assert!(!outcome.show_infobar && outcome.remaining_display_count == 4);
        let _ = service.on_new_tab_takeover_disclosure(false, false);
        assert!(service.on_takeover_tooltip_displayed());
        assert_eq!(service.disclosure_remaining_display_count(), 3);
        assert_eq!(service.suppress_takeover_disclosure(), 0);
        assert!(!service.on_takeover_tooltip_displayed());
        // حملة محلية وحارس مسارها.
        assert_eq!(
            service.set_sponsored_campaigns_local(vec![SponsoredCampaign {
                creatives: vec![SponsoredCreative {
                    file_path: "path/to/creative/index.html".into(),
                }],
            }]),
            Ok(1)
        );
        let resolved = service.on_sponsored_content_request("creative/index.html");
        assert_eq!(
            resolved.resolved_path.as_deref(),
            Some("path/to/creative/index.html")
        );
        assert_eq!(
            service.on_sponsored_content_request("../secret.txt").gate,
            UiWave7Gate::BlockedTraversal
        );
        assert_eq!(
            service.set_sponsored_campaigns_local(vec![SponsoredCampaign {
                creatives: vec![SponsoredCreative {
                    file_path: "../evil/index.html".into(),
                }],
            }]),
            Err(UiWave7Gate::InvalidCreativePath)
        );
        // ملف محلي موجود يُقرأ، والمفقود بوابة لا إيقاف.
        let file =
            std::env::temp_dir().join(format!("onyx-wave7-sponsored-{}", std::process::id()));
        std::fs::write(&file, "local").unwrap();
        assert_eq!(
            service.read_sponsored_content_file_local(&file).unwrap(),
            "local"
        );
        let _ = std::fs::remove_file(&file);
        assert_eq!(
            service.read_sponsored_content_file_local(&file),
            Err(UiWave7Gate::MissingLocalFile)
        );
    }

    #[test]
    fn new_tab_views_and_closed_profile() {
        let mut service = ProfileUi::default();
        service
            .handle_event(ProfileUiEvent::LoadLocalBackgroundManifest {
                manifest_json: LOCAL_MANIFEST.into(),
                installed_dir: "/local/bg".into(),
            })
            .unwrap();
        let outcome = service.handle_event(ProfileUiEvent::NewTabOpened).unwrap();
        assert!(matches!(
            outcome,
            ProfileUiOutcome::NewTabOpened { views: 1, .. }
        ));
        let closed = service.handle_event(ProfileUiEvent::ProfileClosed).unwrap();
        assert!(matches!(
            closed,
            ProfileUiOutcome::Closed { tear_down_steps } if tear_down_steps.len() == 2
        ));
        assert_eq!(
            service.handle_event(ProfileUiEvent::NewTabOpened),
            Err(ProfileUiError::ProfileClosed)
        );
    }

    #[test]
    fn wave10c_color_readability_grid_and_stack_widgets() {
        let mut service = ProfileUi::default();
        // بلا خلفية: مقروءة ولا تظليل.
        assert!(service.background_stats_readable());
        assert!(!service.background_stats_need_scrim(false));
        // لون أصفر #F0CB44 يفشل بلون إحصاءة واحد.
        service
            .handle_event(ProfileUiEvent::SetColor {
                color: "#F0CB44".to_string(),
            })
            .expect("set color");
        assert!(!service.background_stats_readable());
        assert!(service.background_stats_need_scrim(false));
        assert!(!service.background_stats_need_scrim(true));
        // عتبة 1.0 تجعل كل تباين مقروءًا، والباطلة مرفوضة.
        assert_eq!(service.set_readability_threshold(1.0), Ok(1.0));
        assert!(service.background_stats_readable());
        assert_eq!(
            service.set_readability_threshold(f64::NAN),
            Err(ProfileUiError::InvalidColor)
        );

        // شبكة مواقع: تحميل ينظف القديم، وإزالة بأثر حذف.
        let effects = service
            .load_grid_sites_state(true, false, None)
            .expect("load grid");
        assert_eq!(effects.len(), 1);
        let effects = service
            .apply_grid_sites_action(GridSitesAction::TileRemoved {
                url: "https://a.example/".to_string(),
            })
            .expect("remove tile");
        assert!(matches!(
            effects[0],
            GridSitesEffect::DeleteMostVisitedTile { .. }
        ));
        assert!(
            service
                .grid_sites_state()
                .should_show_site_removed_notification
        );

        // مكدس ودجتات: إظهار يقدّم وإخفاء يزيل.
        service
            .on_stack_widget_prefs_change(true, false, false, false)
            .expect("show rewards");
        assert_eq!(
            service.stack_widget_state().widget_stack_order,
            vec![StackWidget::Rewards]
        );
        service
            .set_foreground_stack_widget(StackWidget::BraveTalk)
            .expect("foreground talk");
        service
            .on_stack_widget_prefs_change(false, false, false, false)
            .expect("hide rewards");
        assert_eq!(
            service.stack_widget_state().removed_stack_widgets,
            vec![StackWidget::Rewards]
        );
    }
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileUi;

// ------------------------------------------- حفظ دائم (موجة 9-B)

fn ui_dict_to_json(value: &DictValue) -> serde_json::Value {
    match value {
        DictValue::Null => serde_json::Value::Null,
        DictValue::Bool(v) => serde_json::json!(v),
        DictValue::Int(v) => serde_json::json!(v),
        DictValue::Double(v) if v.is_finite() => serde_json::json!(v),
        DictValue::Double(_) => serde_json::Value::Null,
        DictValue::String(v) => serde_json::json!(v),
        DictValue::List(items) => {
            serde_json::Value::Array(items.iter().map(ui_dict_to_json).collect())
        }
        DictValue::Dict(pairs) => serde_json::Value::Object(
            pairs
                .iter()
                .map(|(key, item)| (key.clone(), ui_dict_to_json(item)))
                .collect(),
        ),
    }
}

fn ui_dict_from_json(value: &serde_json::Value, depth: usize) -> Option<DictValue> {
    if depth > 32 {
        return None;
    }
    Some(match value {
        serde_json::Value::Null => DictValue::Null,
        serde_json::Value::Bool(v) => DictValue::Bool(*v),
        serde_json::Value::Number(number) => {
            if let Some(int) = number.as_i64().and_then(|v| i32::try_from(v).ok()) {
                DictValue::Int(int)
            } else if let Some(double) = number.as_f64().filter(|v| v.is_finite()) {
                DictValue::Double(double)
            } else {
                return None;
            }
        }
        serde_json::Value::String(v) => {
            if v.len() > 65_536 {
                return None;
            }
            DictValue::String(v.clone())
        }
        serde_json::Value::Array(items) => DictValue::List(
            items
                .iter()
                .take(4096)
                .filter_map(|item| ui_dict_from_json(item, depth + 1))
                .collect(),
        ),
        serde_json::Value::Object(map) => DictValue::Dict(
            map.iter()
                .take(4096)
                .filter_map(|(key, item)| {
                    ui_dict_from_json(item, depth + 1).map(|converted| (key.clone(), converted))
                })
                .collect(),
        ),
    })
}

impl crate::profile_store::PersistedProfileService for ProfileUi {
    const SECTION: &'static str = "ui";

    fn export_persisted_state(&self) -> serde_json::Value {
        // خلفية NTP المخصصة (صورة/لون/عشوائي/مفضلة)،
        // بيانات الخلفيات المحلية، prefs إفصاح
        // takeover، عدّاد عروض التبويب الجديد وعدّادات
        // المراقب وحملات sponsored المحلية. أحداث
        // الجلسة وحالة الإغلاق وعدّاد view_counter
        // الداخلي (بلا واجهة استعادة) وعدد البروفايلات
        // المشتركة sponsored (بلا واجهة ضبط) ذاكرية.
        serde_json::json!({
            "custom_background": {
                "image_enabled": self.delegate.custom_image_enabled,
                "image_url": self.delegate.custom_image_url,
                "image_local_file_path": self.delegate.custom_image_local_file_path,
                "color_enabled": self.delegate.color_enabled,
                "color": self.delegate.color,
                "random": self.delegate.random,
                "preferred": self.delegate.preferred_background.as_ref().map(|dict| {
                    dict.entries().iter()
                        .map(|(key, value)| (key.clone(), ui_dict_to_json(value)))
                        .collect::<serde_json::Map<_, _>>()
                }),
            },
            "background_data": self.background_data.as_ref().map(|data| {
                serde_json::json!({
                    "url_prefix": data.url_prefix,
                    "backgrounds": data.backgrounds.iter().take(1024).map(|bg| {
                        serde_json::json!({
                            "file_path": bg.file_path,
                            "author": bg.author,
                            "link": bg.link,
                        })
                    }).collect::<Vec<_>>(),
                })
            }),
            "disclosure": {
                "rewards_enabled": self.disclosure.rewards_enabled,
                "infobar_remaining_display_count":
                    self.disclosure.infobar_remaining_display_count,
            },
            "new_tab_views": self.new_tab_views,
            "observer": {
                "background_images_updates": self.observer.background_images_updates,
                "sponsored_content_updates": self.observer.sponsored_content_updates,
                "deprecated_sponsored_content_updates":
                    self.observer.deprecated_sponsored_content_updates,
                "sponsored_sites_updates": self.observer.sponsored_sites_updates,
            },
            "sponsored_campaigns": self.sponsored_campaigns.iter().take(256)
                .map(|campaign| {
                    campaign.creatives.iter().take(256)
                        .map(|creative| creative.file_path.clone())
                        .collect::<Vec<_>>()
                }).collect::<Vec<_>>(),
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_array, state_bool, state_i64, state_str, state_u64};
        let mut applied = 0;
        if let Some(bg) = state.get("custom_background") {
            if let Some(value) = state_bool(bg, "image_enabled") {
                self.delegate.custom_image_enabled = value;
                applied += 1;
            }
            for (key, field) in [
                ("image_url", &mut self.delegate.custom_image_url),
                (
                    "image_local_file_path",
                    &mut self.delegate.custom_image_local_file_path,
                ),
                ("color", &mut self.delegate.color),
            ] {
                if let Some(value) = state_str(bg, key) {
                    if value.len() <= 8192 {
                        *field = value.to_string();
                        applied += 1;
                    }
                }
            }
            if let Some(value) = state_bool(bg, "color_enabled") {
                self.delegate.color_enabled = value;
                applied += 1;
            }
            if let Some(value) = state_bool(bg, "random") {
                self.delegate.random = value;
                applied += 1;
            }
            if let Some(preferred) = bg.get("preferred") {
                self.delegate.preferred_background = match preferred {
                    serde_json::Value::Object(map) => {
                        let mut dict = OrderedDict::new();
                        for (key, value) in map.iter().take(4096) {
                            if let Some(converted) = ui_dict_from_json(value, 0) {
                                dict.set_in_place(key, converted);
                            }
                        }
                        Some(dict)
                    }
                    _ => None,
                };
                applied += 1;
            }
        }
        if let Some(data) = state.get("background_data") {
            self.background_data = if data.is_null() {
                None
            } else {
                let backgrounds = state_array(data, "backgrounds")
                    .map(|items| {
                        items
                            .iter()
                            .take(1024)
                            .filter_map(|item| {
                                Some(onyx_rust_ui::ntp_data::Background {
                                    file_path: state_str(item, "file_path")?.to_string(),
                                    author: state_str(item, "author")
                                        .unwrap_or_default()
                                        .to_string(),
                                    link: state_str(item, "link").unwrap_or_default().to_string(),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                Some(NtpBackgroundImagesData {
                    backgrounds,
                    url_prefix: state_str(data, "url_prefix")
                        .unwrap_or_default()
                        .to_string(),
                })
            };
            applied += 1;
        }
        if let Some(disclosure) = state.get("disclosure") {
            if let Some(value) = state_bool(disclosure, "rewards_enabled") {
                self.disclosure.rewards_enabled = value;
                applied += 1;
            }
            if let Some(value) = state_i64(disclosure, "infobar_remaining_display_count")
                .and_then(|v| i32::try_from(v).ok())
            {
                self.disclosure.infobar_remaining_display_count = value;
                applied += 1;
            }
        }
        if let Some(views) = state_u64(state, "new_tab_views") {
            self.new_tab_views = views;
            applied += 1;
        }
        if let Some(observer) = state.get("observer") {
            for (key, field) in [
                (
                    "background_images_updates",
                    &mut self.observer.background_images_updates,
                ),
                (
                    "sponsored_content_updates",
                    &mut self.observer.sponsored_content_updates,
                ),
                (
                    "deprecated_sponsored_content_updates",
                    &mut self.observer.deprecated_sponsored_content_updates,
                ),
                (
                    "sponsored_sites_updates",
                    &mut self.observer.sponsored_sites_updates,
                ),
            ] {
                if let Some(count) = state_u64(observer, key) {
                    *field = count;
                    applied += 1;
                }
            }
        }
        if let Some(campaigns) = state_array(state, "sponsored_campaigns") {
            self.sponsored_campaigns = campaigns
                .iter()
                .take(256)
                .filter_map(|campaign| {
                    let creatives = campaign.as_array()?;
                    Some(SponsoredCampaign {
                        creatives: creatives
                            .iter()
                            .take(256)
                            .filter_map(serde_json::Value::as_str)
                            .filter(|path| path.len() <= 8192)
                            .map(|path| {
                                onyx_rust_ui::ntp_sponsored_content_util::SponsoredCreative {
                                    file_path: path.to_string(),
                                }
                            })
                            .collect(),
                    })
                })
                .collect();
            applied += 1;
        }
        applied
    }
}
