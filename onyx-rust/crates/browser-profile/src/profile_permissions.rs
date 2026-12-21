//! ProfilePermissions — طبقة بروفايل المتصفح
//! للأذونات: تملك وحدات `onyx-rust-permissions`
//! المترجمة التي كانت جزرًا بلا مستدعٍ تشغيلي
//! (خريطة Graphify 2026-12-21) وتغذّيها بأحداث
//! متصفح حقيقية: طلب إذن من صفحة، تقييم سياقي
//! Google Sign-In وOpenAI Chat عند التنقّل/الطلب،
//! تجهيز حوار Android، قرار مستخدم، وإغلاق
//! بروفايل. كل جزيرة مستعملة في مسار حدث:
//! - `android_permission_dialog`: حالة
//!   `BravePermissionDialogDelegate` هي حالة
//!   الحوار الجاري، وقرار النموذج وثوابته تخرج
//!   في نتيجة التجهيز.
//! - `brave_google_sign_in_permission_context`:
//!   نوع الإعداد وعدم التقييد بالأصول الآمنة
//!   يحكمان تقييم Google Sign-In.
//! - `brave_open_ai_chat_permission_context`:
//!   `get_content_setting_status_internal` يحكم
//!   تقييم OpenAI Chat (حظر ما عدا بحث Brave).
//! - `permission_widevine_utils`:
//!   `has_widevine_permission_request` يصنّف طلب
//!   Widevine المنفرد قبل بناء الحوار.
//!
//! حدود صريحة لا تُخفى:
//! - **Android حدّ صريح**: بناء واجهة الحوار
//!   الفعلي (View/RadioGroup/CustomTab وموارد
//!   النصوص) في Java عند حد الربط؛ هنا حالة
//!   الـdelegate وقرارات النموذج النقية فقط،
//!   وعلى غير Android ترجع بوابة
//!   [`AndroidDialogGate::NotAndroidPlatform`]
//!   بدل ادعاء حوار.
//! - **Widevine بلا ادعاء DRM**: تصنيف الطلب
//!   وحوار إذنه شيء، ووحدة فكّ التشفير (CDM)
//!   وتشغيل المحتوى المحمي شيء آخر غير موجود
//!   هنا؛ كل نتيجة Widevine تحمل بوابة
//!   [`WidevineGate::PromptOnlyNoDrmModule`]،
//!   وموافقة المستخدم على الإذن لا تعني أن
//!   المحتوى سيعمل.
//! - قاعدة `ContentSettingPermissionContextBase`
//!   و`HostContentSettingsMap` حدود Chromium:
//!   الحالة الأساسية (`base_status`) تصل من
//!   المضيف، والقرارات المحفوظة هنا ذاكرية
//!   لجلسة البروفايل (ودائمة الاختيار تُعلَّم
//!   بـ`dont_ask_again` فقط) حتى تُربط بمخزن
//!   إعدادات محتوى البروفايل عند المضيف، فلا
//!   ادعاء حفظ على القرص.
//! - رابط تعلّم Widevine ونطاق بحث Brave حرفيان
//!   من Brave في الوحدات المترجمة؛ مقابل هويتنا
//!   عيب باقٍ يظهر كما هو بدل إخفائه.

use std::collections::BTreeMap;

use onyx_rust_permissions::android_permission_dialog::{
    permission_dialog_model_kind, BravePermissionDialogDelegate, PermissionDialogModelKind,
    DEFAULT_CHECKED_RADIO_ID, GEOLOCATION_ACCURACY_OPTION_IDS,
    GEOLOCATION_ACCURACY_RADIO_MARGINS_DP, LIFETIME_OPTIONS_TEXT_MARGINS_DP,
    URL_WIDEVINE_LEARN_MORE, WIDEVINE_FILTER_TOUCH_FOR_SECURITY,
};
use onyx_rust_permissions::bounds::{
    ContentSetting, ContentSettingsType, Gurl, PermissionRequest, RequestType,
};
use onyx_rust_permissions::brave_google_sign_in_permission_context::BraveGoogleSignInPermissionContext;
use onyx_rust_permissions::brave_open_ai_chat_permission_context::BraveOpenAiChatPermissionContext;
use onyx_rust_permissions::permission_widevine_utils::has_widevine_permission_request;

/// منصة المضيف كما تخصّ حوار الأذونات: حوار
/// Android المترجم لا يُبنى إلا على Android.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfilePermissionsPlatform {
    Android,
    /// سطح مكتب/غيره: حوار الأذونات عند المضيف،
    /// وحالة الـdelegate هنا للتصنيف فقط.
    Other,
}

/// مدخلات حد الربط لخدمة أذونات البروفايل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfilePermissionsConfig {
    pub platform: ProfilePermissionsPlatform,
    /// بروفايل off-the-record: القرارات جلسة فقط
    /// ولا تُعلَّم دائمة مهما اختار المستخدم.
    pub off_the_record: bool,
}

impl Default for ProfilePermissionsConfig {
    fn default() -> Self {
        Self {
            platform: ProfilePermissionsPlatform::Other,
            off_the_record: false,
        }
    }
}

/// قيمة إعداد محتوى كما تخرج للمضيف، مقابل
/// `ContentSetting` في الحد المترجم.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfilePermissionSetting {
    Default,
    Allow,
    Block,
    Ask,
    SessionOnly,
}

impl From<ContentSetting> for ProfilePermissionSetting {
    fn from(setting: ContentSetting) -> Self {
        match setting {
            ContentSetting::CONTENT_SETTING_ALLOW => Self::Allow,
            ContentSetting::CONTENT_SETTING_BLOCK => Self::Block,
            ContentSetting::CONTENT_SETTING_ASK => Self::Ask,
            ContentSetting::CONTENT_SETTING_SESSION_ONLY => Self::SessionOnly,
            _ => Self::Default,
        }
    }
}

impl From<ProfilePermissionSetting> for ContentSetting {
    fn from(setting: ProfilePermissionSetting) -> Self {
        match setting {
            ProfilePermissionSetting::Default => ContentSetting::CONTENT_SETTING_DEFAULT,
            ProfilePermissionSetting::Allow => ContentSetting::CONTENT_SETTING_ALLOW,
            ProfilePermissionSetting::Block => ContentSetting::CONTENT_SETTING_BLOCK,
            ProfilePermissionSetting::Ask => ContentSetting::CONTENT_SETTING_ASK,
            ProfilePermissionSetting::SessionOnly => ContentSetting::CONTENT_SETTING_SESSION_ONLY,
        }
    }
}

/// نوع طلب إذن وارد من صفحة/مكوّن، بقدر ما
/// تصنّفه الوحدات المترجمة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfilePermissionRequestKind {
    Widevine,
    BraveOpenAiChat,
    BraveGoogleSignIn,
    GeolocationWithOptions,
    Other,
}

/// طلب إذن واحد كما يسلّمه المضيف عند حدث طلب.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfilePermissionRequestInput {
    pub kind: ProfilePermissionRequestKind,
    pub requesting_origin: String,
    /// جدول `SupportsLifetime` في Chromium عند
    /// المضيف؛ هنا قيمة صريحة منه.
    pub supports_lifetime: bool,
}

/// بوابة Widevine الصريحة: إذن فقط، لا DRM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidevineGate {
    /// صُنّف الطلب وبُني نموذج حواره؛ وحدة CDM
    /// وتشغيل المحتوى المحمي غير موجودين هنا.
    PromptOnlyNoDrmModule,
}

/// بوابة حوار Android الصريحة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AndroidDialogGate {
    /// حالة الـdelegate وقرار النموذج جاهزان لبناء
    /// واجهة Android عند حد الربط (Java).
    ReadyForAndroidView,
    /// المنصة ليست Android: لا حوار Android،
    /// والحالة للتصنيف فقط.
    NotAndroidPlatform,
}

/// نتيجة حدث طلب إذن: تصنيف الحوار الجاري.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionPromptOutcome {
    /// نموذج الحوار من قرار الوحدة المترجمة.
    pub model_kind: PermissionDialogModelKind,
    pub is_widevine_request: bool,
    /// رابط التعلّم حرفي من الأصل، حاضر فقط في
    /// طلب Widevine.
    pub widevine_learn_more_url: Option<&'static str>,
    /// `FILTER_TOUCH_FOR_SECURITY` لنموذج Widevine.
    pub widevine_filter_touch_for_security: bool,
    /// بوابة DRM: حاضرة فقط في طلب Widevine.
    pub widevine_gate: Option<WidevineGate>,
    pub android_dialog_gate: AndroidDialogGate,
    pub request_count: usize,
}

/// تقييم سياق إذن لأصل: القيمة الحاكمة ومصدرها.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionContextEvaluation {
    /// `ContentSettingsType` العددي من السياق
    /// المترجم نفسه.
    pub content_settings_type: i32,
    pub restricted_to_secure_origins: bool,
    pub setting: ProfilePermissionSetting,
    /// هل القيمة من قرار محفوظ في هذه الجلسة
    /// بدل حالة القاعدة التي سلّمها المضيف؟
    pub from_saved_decision: bool,
}

/// نتيجة تجهيز حوار Android من حالة الـdelegate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AndroidDialogOutcome {
    pub gate: AndroidDialogGate,
    pub model_kind: PermissionDialogModelKind,
    pub lifetime_options_text: Option<String>,
    pub lifetime_options: Option<Vec<String>>,
    pub selected_lifetime_option: i32,
    pub dont_ask_again: bool,
    pub is_geolocation_with_options: bool,
    /// 0 = Precise، 1 = Approximate كما الأصل.
    pub selected_geolocation_accuracy: i32,
    pub geolocation_accuracy_option_ids: [i32; 2],
    pub default_checked_radio_id: i32,
    pub lifetime_options_text_margins_dp: (i32, i32, i32, i32),
    pub geolocation_accuracy_radio_margins_dp: (i32, i32, i32, i32),
    pub widevine_learn_more_url: Option<&'static str>,
    pub widevine_gate: Option<WidevineGate>,
}

/// قرار مستخدم على الحوار الجاري كما يسلّمه
/// المضيف من واجهته.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionUserDecision {
    pub setting: ProfilePermissionSetting,
    pub dont_ask_again: bool,
    /// فهرس خيار العمر المختار، أو -1 بلا اختيار.
    pub selected_lifetime_option: i32,
    /// 0 = Precise، 1 = Approximate.
    pub selected_geolocation_accuracy: i32,
}

/// نتيجة تطبيق قرار المستخدم.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionDecisionOutcome {
    /// كم طلبًا في الحوار الجاري طُبّق عليه القرار.
    pub applied_to_requests: usize,
    /// هل عُلّم القرار دائمًا (`dont_ask_again`
    /// وبروفايل غير off-the-record)؟
    pub marked_persistent: bool,
    /// بوابة DRM إن كان الحوار Widevine: الموافقة
    /// على الإذن لا تشغّل محتوى محميًا.
    pub widevine_gate: Option<WidevineGate>,
}

/// قرار محفوظ في جلسة البروفايل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SavedDecision {
    setting: ProfilePermissionSetting,
    persistent: bool,
}

/// خدمة أذونات بروفايل واحد: تملك السياقين
/// المترجمين وحالة حوار Android والقرارات
/// الذاكرية، وتستقبل أحداث المتصفح.
#[derive(Debug)]
pub struct ProfilePermissions {
    config: ProfilePermissionsConfig,
    google_sign_in_context: BraveGoogleSignInPermissionContext,
    open_ai_chat_context: BraveOpenAiChatPermissionContext,
    /// حالة حوار Android الجاري (الوحدة المترجمة).
    dialog_delegate: BravePermissionDialogDelegate,
    /// طلبات الحوار الجاري بصيغة الحد المترجم.
    current_requests: Vec<PermissionRequest>,
    /// (نوع إعداد المحتوى، أصل) ← قرار.
    saved_decisions: BTreeMap<(i32, String), SavedDecision>,
}

impl ProfilePermissions {
    pub fn new(config: ProfilePermissionsConfig) -> Self {
        Self {
            config,
            google_sign_in_context: BraveGoogleSignInPermissionContext::new(),
            open_ai_chat_context: BraveOpenAiChatPermissionContext::new(),
            dialog_delegate: BravePermissionDialogDelegate::new(),
            current_requests: Vec::new(),
            saved_decisions: BTreeMap::new(),
        }
    }

    /// حدث طلب إذن من صفحة: يُصنَّف Widevine
    /// بالدالة المترجمة، وتُضبط حالة الـdelegate،
    /// ويخرج نموذج الحوار وبواباته الصريحة.
    pub fn on_permission_requests(
        &mut self,
        requests: &[ProfilePermissionRequestInput],
    ) -> PermissionPromptOutcome {
        self.current_requests = requests
            .iter()
            .map(|input| self.to_permission_request(input))
            .collect();
        let is_widevine = has_widevine_permission_request(&self.current_requests);
        self.dialog_delegate
            .set_is_widevine_permission_request(is_widevine);
        self.dialog_delegate.set_is_geolocation_with_options(
            requests
                .iter()
                .any(|r| r.kind == ProfilePermissionRequestKind::GeolocationWithOptions),
        );
        // اختيارا المستخدم يبدآن من افتراضيي الأصل
        // عند كل حوار جديد.
        self.dialog_delegate.set_selected_lifetime_option(-1);
        self.dialog_delegate.set_dont_ask_again(false);
        self.dialog_delegate
            .set_selected_geolocation_accuracy(DEFAULT_CHECKED_RADIO_ID);
        PermissionPromptOutcome {
            model_kind: permission_dialog_model_kind(&self.dialog_delegate),
            is_widevine_request: is_widevine,
            widevine_learn_more_url: is_widevine.then_some(URL_WIDEVINE_LEARN_MORE),
            widevine_filter_touch_for_security: is_widevine && WIDEVINE_FILTER_TOUCH_FOR_SECURITY,
            widevine_gate: is_widevine.then_some(WidevineGate::PromptOnlyNoDrmModule),
            android_dialog_gate: self.android_dialog_gate(),
            request_count: self.current_requests.len(),
        }
    }

    /// تقييم Google Sign-In لأصل: النوع وعدم
    /// التقييد بالأصول الآمنة من السياق المترجم؛
    /// قرار محفوظ يغلب حالة قاعدة المضيف.
    pub fn evaluate_google_sign_in(
        &self,
        requesting_origin: &str,
        base_status: ProfilePermissionSetting,
    ) -> PermissionContextEvaluation {
        let content_settings_type = self.google_sign_in_context.content_settings_type();
        let saved = self.saved_decision(content_settings_type, requesting_origin);
        PermissionContextEvaluation {
            content_settings_type: content_settings_type.0,
            restricted_to_secure_origins: self
                .google_sign_in_context
                .is_restricted_to_secure_origins(),
            setting: saved.unwrap_or(base_status),
            from_saved_decision: saved.is_some(),
        }
    }

    /// تقييم OpenAI Chat لأصل: السياق المترجم
    /// يحظر ما عدا أصل بحث Brave الآمن ويفوّض
    /// ما عداه لقاعدة المضيف؛ قرار محفوظ لا
    /// يتجاوز حظر السياق.
    pub fn evaluate_open_ai_chat(
        &self,
        requesting_origin: &str,
        base_status: ProfilePermissionSetting,
    ) -> PermissionContextEvaluation {
        let content_settings_type = self.open_ai_chat_context.content_settings_type();
        let origin = Gurl::new(requesting_origin);
        let context_status = self
            .open_ai_chat_context
            .get_content_setting_status_internal(&origin, base_status.into());
        let context_setting = ProfilePermissionSetting::from(context_status);
        let saved = self.saved_decision(content_settings_type, requesting_origin);
        let (setting, from_saved_decision) = match (context_setting, saved) {
            // حظر السياق حاكم حتى على قرار محفوظ.
            (ProfilePermissionSetting::Block, _) => (ProfilePermissionSetting::Block, false),
            (_, Some(saved)) => (saved, true),
            (_, None) => (context_setting, false),
        };
        PermissionContextEvaluation {
            content_settings_type: content_settings_type.0,
            restricted_to_secure_origins: self
                .open_ai_chat_context
                .is_restricted_to_secure_origins(),
            setting,
            from_saved_decision,
        }
    }

    /// حدث تنقّل: تقييما السياقين للأصل الجديد
    /// بحالة قاعدة `Ask` ما لم يسلّم المضيف غيرها
    /// عبر التقييمين المفردين.
    pub fn on_navigation(
        &self,
        requesting_origin: &str,
    ) -> (PermissionContextEvaluation, PermissionContextEvaluation) {
        (
            self.evaluate_google_sign_in(requesting_origin, ProfilePermissionSetting::Ask),
            self.evaluate_open_ai_chat(requesting_origin, ProfilePermissionSetting::Ask),
        )
    }

    /// تجهيز حوار Android: نص/خيارات العمر من
    /// المضيف (موارد Android عنده) تدخل حالة
    /// الـdelegate، وتخرج قرارات النموذج وثوابته.
    /// على غير Android البوابة صريحة.
    pub fn prepare_android_dialog(
        &mut self,
        lifetime_options_text: Option<String>,
        lifetime_options: Option<Vec<String>>,
    ) -> AndroidDialogOutcome {
        self.dialog_delegate
            .set_lifetime_options_text(lifetime_options_text);
        self.dialog_delegate.set_lifetime_options(lifetime_options);
        let is_widevine = self.dialog_delegate.get_is_widevine_permission_request();
        AndroidDialogOutcome {
            gate: self.android_dialog_gate(),
            model_kind: permission_dialog_model_kind(&self.dialog_delegate),
            lifetime_options_text: self
                .dialog_delegate
                .get_lifetime_options_text()
                .map(str::to_string),
            lifetime_options: self
                .dialog_delegate
                .get_lifetime_options()
                .map(<[String]>::to_vec),
            selected_lifetime_option: self.dialog_delegate.get_selected_lifetime_option(),
            dont_ask_again: self.dialog_delegate.get_dont_ask_again(),
            is_geolocation_with_options: self.dialog_delegate.get_is_geolocation_with_options(),
            selected_geolocation_accuracy: self.dialog_delegate.get_selected_geolocation_accuracy(),
            geolocation_accuracy_option_ids: GEOLOCATION_ACCURACY_OPTION_IDS,
            default_checked_radio_id: DEFAULT_CHECKED_RADIO_ID,
            lifetime_options_text_margins_dp: LIFETIME_OPTIONS_TEXT_MARGINS_DP,
            geolocation_accuracy_radio_margins_dp: GEOLOCATION_ACCURACY_RADIO_MARGINS_DP,
            widevine_learn_more_url: is_widevine.then_some(URL_WIDEVINE_LEARN_MORE),
            widevine_gate: is_widevine.then_some(WidevineGate::PromptOnlyNoDrmModule),
        }
    }

    /// حدث قرار مستخدم على الحوار الجاري: تُضبط
    /// حالة الـdelegate ويُحفظ القرار لكل طلب
    /// بنوع إعداده وأصله، ثم يُغلق الحوار.
    pub fn on_user_decision(
        &mut self,
        decision: PermissionUserDecision,
    ) -> PermissionDecisionOutcome {
        self.dialog_delegate
            .set_dont_ask_again(decision.dont_ask_again);
        self.dialog_delegate
            .set_selected_lifetime_option(decision.selected_lifetime_option);
        self.dialog_delegate
            .set_selected_geolocation_accuracy(decision.selected_geolocation_accuracy);
        let marked_persistent = decision.dont_ask_again && !self.config.off_the_record;
        let is_widevine = self.dialog_delegate.get_is_widevine_permission_request();
        let applied_to_requests = self.current_requests.len();
        for request in &self.current_requests {
            self.saved_decisions.insert(
                (
                    request.get_content_settings_type().0,
                    request.requesting_origin.spec().to_string(),
                ),
                SavedDecision {
                    setting: decision.setting,
                    persistent: marked_persistent,
                },
            );
        }
        self.current_requests.clear();
        PermissionDecisionOutcome {
            applied_to_requests,
            marked_persistent,
            widevine_gate: is_widevine.then_some(WidevineGate::PromptOnlyNoDrmModule),
        }
    }

    /// قرار محفوظ لنوع إعداد وأصل، إن وُجد.
    pub fn saved_setting(
        &self,
        content_settings_type: i32,
        requesting_origin: &str,
    ) -> Option<ProfilePermissionSetting> {
        self.saved_decisions
            .get(&(
                content_settings_type,
                Gurl::new(requesting_origin).spec().to_string(),
            ))
            .map(|decision| decision.setting)
    }

    /// هل القرار المحفوظ معلَّم دائمًا؟ الحفظ
    /// الفعلي على القرص عند المضيف (رأس الملف).
    pub fn saved_is_persistent(&self, content_settings_type: i32, requesting_origin: &str) -> bool {
        self.saved_decisions
            .get(&(
                content_settings_type,
                Gurl::new(requesting_origin).spec().to_string(),
            ))
            .is_some_and(|decision| decision.persistent)
    }

    pub fn current_request_count(&self) -> usize {
        self.current_requests.len()
    }

    /// حدث إغلاق البروفايل: إسقاط الحوار الجاري
    /// والقرارات الذاكرية وإعادة الـdelegate
    /// لافتراضيات الأصل.
    pub fn on_profile_shutdown(&mut self) {
        self.current_requests.clear();
        self.saved_decisions.clear();
        self.dialog_delegate = BravePermissionDialogDelegate::new();
    }

    fn android_dialog_gate(&self) -> AndroidDialogGate {
        match self.config.platform {
            ProfilePermissionsPlatform::Android => AndroidDialogGate::ReadyForAndroidView,
            ProfilePermissionsPlatform::Other => AndroidDialogGate::NotAndroidPlatform,
        }
    }

    fn saved_decision(
        &self,
        content_settings_type: ContentSettingsType,
        requesting_origin: &str,
    ) -> Option<ProfilePermissionSetting> {
        self.saved_setting(content_settings_type.0, requesting_origin)
    }

    fn to_permission_request(&self, input: &ProfilePermissionRequestInput) -> PermissionRequest {
        let (request_type, content_settings_type) = match input.kind {
            ProfilePermissionRequestKind::Widevine => {
                (RequestType::KWidevine, ContentSettingsType::DEFAULT)
            }
            ProfilePermissionRequestKind::BraveOpenAiChat => (
                RequestType::KBraveOpenAiChat,
                self.open_ai_chat_context.content_settings_type(),
            ),
            ProfilePermissionRequestKind::BraveGoogleSignIn => (
                RequestType::KOther,
                self.google_sign_in_context.content_settings_type(),
            ),
            ProfilePermissionRequestKind::GeolocationWithOptions => {
                (RequestType::KOther, ContentSettingsType::GEOLOCATION)
            }
            ProfilePermissionRequestKind::Other => {
                (RequestType::KOther, ContentSettingsType::DEFAULT)
            }
        };
        PermissionRequest::new(
            input.supports_lifetime,
            request_type,
            Gurl::new(&input.requesting_origin),
            content_settings_type,
        )
    }
}

impl Default for ProfilePermissions {
    fn default() -> Self {
        Self::new(ProfilePermissionsConfig::default())
    }
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

impl crate::profile_store::PersistedProfileService for ProfilePermissions {
    const SECTION: &'static str = "permissions";

    fn export_persisted_state(&self) -> serde_json::Value {
        // القرارات المعلَّمة دائمة فقط؛ قرارات الجلسة
        // والحوار الجاري لا تُحفظ، وبروفايل
        // off-the-record لا يحفظ شيئًا إطلاقًا.
        let decisions: Vec<serde_json::Value> = if self.config.off_the_record {
            Vec::new()
        } else {
            self.saved_decisions
                .iter()
                .filter(|(_, decision)| decision.persistent)
                .map(|((kind, origin), decision)| {
                    serde_json::json!({
                        "content_settings_type": kind,
                        "origin": origin,
                        "setting": match decision.setting {
                            ProfilePermissionSetting::Default => "default",
                            ProfilePermissionSetting::Allow => "allow",
                            ProfilePermissionSetting::Block => "block",
                            ProfilePermissionSetting::Ask => "ask",
                            ProfilePermissionSetting::SessionOnly => "session_only",
                        },
                    })
                })
                .collect()
        };
        serde_json::json!({ "decisions": decisions })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::state_array;
        if self.config.off_the_record {
            return 0;
        }
        let Some(decisions) = state_array(state, "decisions") else {
            return 0;
        };
        let mut applied = 0;
        for entry in decisions.iter().take(4096) {
            let (Some(kind), Some(origin), Some(setting)) = (
                entry
                    .get("content_settings_type")
                    .and_then(serde_json::Value::as_i64),
                entry.get("origin").and_then(serde_json::Value::as_str),
                entry.get("setting").and_then(serde_json::Value::as_str),
            ) else {
                continue;
            };
            let Ok(kind) = i32::try_from(kind) else {
                continue;
            };
            if origin.is_empty() || origin.len() > 2048 {
                continue;
            }
            let setting = match setting {
                "default" => ProfilePermissionSetting::Default,
                "allow" => ProfilePermissionSetting::Allow,
                "block" => ProfilePermissionSetting::Block,
                "ask" => ProfilePermissionSetting::Ask,
                // session_only لا يُستعاد دائمًا بطبيعته.
                _ => continue,
            };
            self.saved_decisions.insert(
                (kind, origin.to_string()),
                SavedDecision {
                    setting,
                    persistent: true,
                },
            );
            applied += 1;
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn android_service() -> ProfilePermissions {
        ProfilePermissions::new(ProfilePermissionsConfig {
            platform: ProfilePermissionsPlatform::Android,
            off_the_record: false,
        })
    }

    fn request(kind: ProfilePermissionRequestKind, origin: &str) -> ProfilePermissionRequestInput {
        ProfilePermissionRequestInput {
            kind,
            requesting_origin: origin.to_string(),
            supports_lifetime: true,
        }
    }

    #[test]
    fn single_widevine_request_classified_with_drm_gate() {
        let mut service = android_service();
        let outcome = service.on_permission_requests(&[request(
            ProfilePermissionRequestKind::Widevine,
            "https://video.example",
        )]);
        assert!(outcome.is_widevine_request);
        assert_eq!(
            outcome.model_kind,
            PermissionDialogModelKind::WidevineRequest
        );
        assert_eq!(
            outcome.widevine_learn_more_url,
            Some(URL_WIDEVINE_LEARN_MORE)
        );
        assert!(outcome.widevine_filter_touch_for_security);
        assert_eq!(
            outcome.widevine_gate,
            Some(WidevineGate::PromptOnlyNoDrmModule)
        );
        assert_eq!(
            outcome.android_dialog_gate,
            AndroidDialogGate::ReadyForAndroidView
        );

        // Widevine مع غيره ليس طلب Widevine منفردًا
        // كما قاعدة الوحدة المترجمة.
        let grouped = service.on_permission_requests(&[
            request(
                ProfilePermissionRequestKind::Widevine,
                "https://video.example",
            ),
            request(ProfilePermissionRequestKind::Other, "https://video.example"),
        ]);
        assert!(!grouped.is_widevine_request);
        assert_eq!(
            grouped.model_kind,
            PermissionDialogModelKind::FactoryWithLifetimeOptions
        );
        assert_eq!(grouped.widevine_gate, None);
    }

    #[test]
    fn google_sign_in_not_restricted_and_saved_decision_wins() {
        let mut service = android_service();
        // حتى أصل غير آمن: السياق المترجم لا يقيّد.
        let evaluation =
            service.evaluate_google_sign_in("http://example.com", ProfilePermissionSetting::Ask);
        assert!(!evaluation.restricted_to_secure_origins);
        assert_eq!(
            evaluation.content_settings_type,
            ContentSettingsType::BRAVE_GOOGLE_SIGN_IN.0
        );
        assert_eq!(evaluation.setting, ProfilePermissionSetting::Ask);
        assert!(!evaluation.from_saved_decision);

        service.on_permission_requests(&[request(
            ProfilePermissionRequestKind::BraveGoogleSignIn,
            "https://example.com",
        )]);
        let outcome = service.on_user_decision(PermissionUserDecision {
            setting: ProfilePermissionSetting::Allow,
            dont_ask_again: true,
            selected_lifetime_option: 0,
            selected_geolocation_accuracy: 0,
        });
        assert_eq!(outcome.applied_to_requests, 1);
        assert!(outcome.marked_persistent);
        assert_eq!(service.current_request_count(), 0);

        let after =
            service.evaluate_google_sign_in("https://example.com", ProfilePermissionSetting::Ask);
        assert_eq!(after.setting, ProfilePermissionSetting::Allow);
        assert!(after.from_saved_decision);
        assert!(service.saved_is_persistent(
            ContentSettingsType::BRAVE_GOOGLE_SIGN_IN.0,
            "https://example.com"
        ));
    }

    #[test]
    fn open_ai_chat_blocks_non_brave_search_even_with_saved_allow() {
        let mut service = android_service();
        let blocked =
            service.evaluate_open_ai_chat("https://brave.com", ProfilePermissionSetting::Ask);
        assert_eq!(blocked.setting, ProfilePermissionSetting::Block);
        assert!(blocked.restricted_to_secure_origins);
        assert_eq!(
            blocked.content_settings_type,
            ContentSettingsType::BRAVE_OPEN_AI_CHAT.0
        );
        // أصل بحث Brave الآمن يفوّض لقاعدة المضيف.
        let delegated = service
            .evaluate_open_ai_chat("https://search.brave.com", ProfilePermissionSetting::Ask);
        assert_eq!(delegated.setting, ProfilePermissionSetting::Ask);
        // غير الآمن محظور ولو كان المضيف.
        assert_eq!(
            service
                .evaluate_open_ai_chat("http://search.brave.com", ProfilePermissionSetting::Allow)
                .setting,
            ProfilePermissionSetting::Block
        );

        // قرار محفوظ بالسماح لا يتجاوز حظر السياق.
        service.on_permission_requests(&[request(
            ProfilePermissionRequestKind::BraveOpenAiChat,
            "https://brave.com",
        )]);
        service.on_user_decision(PermissionUserDecision {
            setting: ProfilePermissionSetting::Allow,
            dont_ask_again: true,
            selected_lifetime_option: -1,
            selected_geolocation_accuracy: 0,
        });
        assert_eq!(
            service
                .evaluate_open_ai_chat("https://brave.com", ProfilePermissionSetting::Ask)
                .setting,
            ProfilePermissionSetting::Block
        );
    }

    #[test]
    fn android_dialog_preparation_carries_delegate_and_constants() {
        let mut service = android_service();
        service.on_permission_requests(&[request(
            ProfilePermissionRequestKind::GeolocationWithOptions,
            "https://maps.example",
        )]);
        let outcome = service.prepare_android_dialog(
            Some("Lifetime".to_string()),
            Some(vec!["24 hours".to_string(), "1 week".to_string()]),
        );
        assert_eq!(outcome.gate, AndroidDialogGate::ReadyForAndroidView);
        assert_eq!(
            outcome.model_kind,
            PermissionDialogModelKind::FactoryWithLifetimeOptions
        );
        assert_eq!(outcome.lifetime_options_text.as_deref(), Some("Lifetime"));
        assert_eq!(
            outcome.lifetime_options.as_deref(),
            Some(&["24 hours".to_string(), "1 week".to_string()][..])
        );
        assert_eq!(outcome.selected_lifetime_option, -1);
        assert!(outcome.is_geolocation_with_options);
        assert_eq!(outcome.selected_geolocation_accuracy, 0);
        assert_eq!(outcome.geolocation_accuracy_option_ids, [0, 1]);
        assert_eq!(outcome.default_checked_radio_id, 0);
        assert_eq!(outcome.lifetime_options_text_margins_dp, (0, 16, 0, 8));
        assert_eq!(outcome.geolocation_accuracy_radio_margins_dp, (0, 0, 0, 16));
        assert_eq!(outcome.widevine_gate, None);
    }

    #[test]
    fn non_android_platform_gate_is_explicit() {
        let mut service = ProfilePermissions::new(ProfilePermissionsConfig::default());
        let outcome = service.on_permission_requests(&[request(
            ProfilePermissionRequestKind::Other,
            "https://example.com",
        )]);
        assert_eq!(
            outcome.android_dialog_gate,
            AndroidDialogGate::NotAndroidPlatform
        );
        assert_eq!(
            service.prepare_android_dialog(None, None).gate,
            AndroidDialogGate::NotAndroidPlatform
        );
    }

    #[test]
    fn widevine_decision_still_carries_no_drm_gate() {
        let mut service = android_service();
        service.on_permission_requests(&[request(
            ProfilePermissionRequestKind::Widevine,
            "https://video.example",
        )]);
        let outcome = service.on_user_decision(PermissionUserDecision {
            setting: ProfilePermissionSetting::Allow,
            dont_ask_again: false,
            selected_lifetime_option: -1,
            selected_geolocation_accuracy: 0,
        });
        assert_eq!(
            outcome.widevine_gate,
            Some(WidevineGate::PromptOnlyNoDrmModule)
        );
        assert!(!outcome.marked_persistent);
    }

    #[test]
    fn off_the_record_decision_never_persistent_and_shutdown_clears() {
        let mut service = ProfilePermissions::new(ProfilePermissionsConfig {
            platform: ProfilePermissionsPlatform::Android,
            off_the_record: true,
        });
        service.on_permission_requests(&[request(
            ProfilePermissionRequestKind::BraveGoogleSignIn,
            "https://example.com",
        )]);
        let outcome = service.on_user_decision(PermissionUserDecision {
            setting: ProfilePermissionSetting::Block,
            dont_ask_again: true,
            selected_lifetime_option: 0,
            selected_geolocation_accuracy: 1,
        });
        assert!(!outcome.marked_persistent);
        assert_eq!(
            service.saved_setting(
                ContentSettingsType::BRAVE_GOOGLE_SIGN_IN.0,
                "https://example.com"
            ),
            Some(ProfilePermissionSetting::Block)
        );
        service.on_profile_shutdown();
        assert_eq!(
            service.saved_setting(
                ContentSettingsType::BRAVE_GOOGLE_SIGN_IN.0,
                "https://example.com"
            ),
            None
        );
        assert_eq!(service.current_request_count(), 0);
        let (google, open_ai) = service.on_navigation("https://example.com");
        assert_eq!(google.setting, ProfilePermissionSetting::Ask);
        assert_eq!(open_ai.setting, ProfilePermissionSetting::Block);
    }
}
