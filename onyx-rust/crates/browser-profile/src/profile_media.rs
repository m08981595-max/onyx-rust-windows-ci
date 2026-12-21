//! ProfileMedia — مقابل طبقة المتصفح في Brave التي
//! تملك الوسائط وDRM والمشغّل وPDF وPiP
//! (`browser/widevine` و`browser/media` وخدمة
//! الطباعة) وتغذّي وحدات `components/brave_drm`
//! و`components/brave_player` و`components/permissions`
//! و`services/printing` بأحداث حقيقية (طلب مفتاح
//! Widevine من تبويب، قرار فقاعة إذن، فتح صفحة
//! مشغّل، فتح PDF وطلب مصغّرة صفحة، جلسة YouTube
//! PiP). قبل هذه الموجة كانت الجزر السبع التالية
//! مترجمة بلا مستدعٍ تشغيلي: `brave_drm_mojom`،
//! `brave_player`، `pdf_to_bitmap_converter`،
//! `permission_widevine_utils`،
//! `widevine_permission_request`، `widevine_signing`،
//! `youtube_picture_in_picture_host`.
//!
//! حدود صريحة (local-only): لا ثنائي Widevine ولا
//! توقيع `.sig` ولا خادم مكونات ولا ادعاء DRM في هذا
//! الملف إطلاقًا — موافقة المستخدم على إذن Widevine
//! تُسجَّل رضًا محليًا فقط، ولا يُضبط pref التفعيل ولا
//! يُثبَّت شيء ولا يُعاد تشغيل المتصفح من هنا؛ طلب
//! إعادة التشغيل يرجع للمضيف كقيمة. صفحة المشغّل
//! هيكل بثوابت بنية الأصل وعنوان ONYX ومواردنا
//! المطلوبة صراحة، بلا هوية Brave وبلا حزمة واجهة
//! مدّعاة. محوّل PDF يعمل فقط فوق محرك يسلّمه المضيف
//! بحد `ChromePdf` المترجم؛ بلا محرك النتيجة
//! [`PdfStatus::EngineUnavailable`] صراحة، ولا محرك
//! PDF مخترع هنا. الـprefs في ذاكرة الجلسة؛ تصديرها
//! واستيرادها عبر إعدادات البناء حد الحفظ الدائم الذي
//! يوصله الأب، وبلا توصيله لا نجاح دائم مدّعى.

use std::cell::RefCell;
use std::collections::BTreeMap;

use onyx_rust_media::bounds::{
    Bitmap, BuildFlags, ErrorLog, PermissionDecision, PrefRegistrySimple, PrefService,
    ReadOnlySharedMemoryRegion, RequestType, WidevineResourceId,
};
use onyx_rust_media::brave_drm_mojom::BraveDrm;
use onyx_rust_media::brave_player::{
    PlayerSvgEllipse, PlayerSvgFilter, PLAYER_BODY_CSS, PLAYER_HTML_CHARSET, PLAYER_HTML_LANG,
    PLAYER_HTML_SCRIPT, PLAYER_HTML_STYLESHEETS, PLAYER_HTML_STYLESHEET_REL, PLAYER_HTML_VIEWPORT,
    PLAYER_HTML_VIEWPORT_NAME, PLAYER_ROOT_CSS, PLAYER_ROOT_ID, PLAYER_SVG_BACKGROUND_FILL,
    PLAYER_SVG_BACKGROUND_PATH_D, PLAYER_SVG_BLEND_IN, PLAYER_SVG_BLEND_IN2,
    PLAYER_SVG_BLEND_RESULT, PLAYER_SVG_BLUR_RESULT, PLAYER_SVG_BLUR_STD_DEVIATION,
    PLAYER_SVG_CLIP_PATH_FILL, PLAYER_SVG_CLIP_PATH_ID, PLAYER_SVG_COLOR_INTERPOLATION_FILTERS,
    PLAYER_SVG_CSS, PLAYER_SVG_ELLIPSES, PLAYER_SVG_FILL, PLAYER_SVG_FILTERS,
    PLAYER_SVG_FILTER_UNITS, PLAYER_SVG_FLOOD_OPACITY, PLAYER_SVG_FLOOD_RESULT,
    PLAYER_SVG_GROUP_CLIP_PATH, PLAYER_SVG_GROUP_OPACITY, PLAYER_SVG_VIEW_BOX, PLAYER_SVG_XMLNS,
};
use onyx_rust_media::pdf_to_bitmap_converter::{ChromePdf, PdfToBitmapConverter};
use onyx_rust_media::pdf_to_bitmap_converter_mojom::PdfToBitmapConverterMojom;
use onyx_rust_media::permission_widevine_utils::has_widevine_permission_request;
use onyx_rust_media::pref_names::{
    K_ASK_ENABLE_WIDVINE, K_ASK_ENABLE_WIDVINE_DEFAULT, K_WIDEVINE_ENABLED,
};
use onyx_rust_media::widevine_permission_request::{
    PermissionDecidedEffects, WidevinePermissionRequest,
};
use onyx_rust_media::widevine_signing::{ENABLE_WIDEVINE_DEFAULT, WIDEVINE_SIGN_FILES};
use onyx_rust_media::youtube_picture_in_picture_host::{WebContents, YouTubePictureInPictureHost};

// ---------------------------------------------------------------- prefs

/// خدمة prefs منطقية محلية (بروفايل أو local state)
/// بحدّي `PrefService`/`PrefRegistrySimple` المترجمين
/// في كريت media؛ بديل الاختبار داخل الكريت خاص بها،
/// فهذه نسخة المضيف القابلة للتصدير/الاستيراد.
#[derive(Debug, Default)]
pub struct MediaPrefService {
    defaults: BTreeMap<String, bool>,
    user: BTreeMap<String, bool>,
}

impl MediaPrefService {
    /// هل سُجّل الـpref (بافتراضي) في هذه الخدمة؟
    pub fn is_registered(&self, name: &str) -> bool {
        self.defaults.contains_key(name)
    }
    /// قيم المستخدم فقط، للحفظ الدائم عند المضيف.
    pub fn export_user_values(&self) -> BTreeMap<String, bool> {
        self.user.clone()
    }
    /// استيراد قيم مستخدم محفوظة سابقًا.
    pub fn import_user_values(&mut self, values: BTreeMap<String, bool>) {
        self.user.extend(values);
    }
}

impl PrefRegistrySimple for MediaPrefService {
    fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
        self.defaults.insert(name.to_string(), default_value);
    }
}

impl PrefService for MediaPrefService {
    fn get_boolean(&self, name: &str) -> bool {
        self.user
            .get(name)
            .or_else(|| self.defaults.get(name))
            .copied()
            .unwrap_or(false)
    }
    fn set_boolean(&mut self, name: &str, value: bool) {
        self.user.insert(name.to_string(), value);
    }
}

// ------------------------------------------------------- حدود المضيف

/// مستقبِل إشعارات DRM لتبويب واحد بتنفيذ واجهة
/// `BraveDRM` المترجمة: يعدّ طلبات
/// `requestMediaKeySystemAccess` التي يبلّغها العارض،
/// والخدمة تقرر فوقه عرض فقاعة الإذن أو كتمها.
#[derive(Debug, Default)]
struct DrmTabReceiver {
    key_system_access_requests: usize,
}
impl BraveDrm for DrmTabReceiver {
    fn on_widevine_key_system_access_request(&mut self) {
        self.key_system_access_requests += 1;
    }
}

/// آثار قرار إذن Widevine كما يراها المضيف: عدّادات
/// طلب تفعيل/إعادة تشغيل فقط. لا تفعيل CDM فعلي هنا
/// (لا ثنائي) ولا إعادة تشغيل من الخدمة؛ المضيف
/// يقرأ العدّادات في نتيجة القرار ويتصرّف ببوابته.
#[derive(Debug, Default)]
struct MediaPermissionEffects {
    enable_requests: usize,
    relaunch_requests: usize,
}
impl PermissionDecidedEffects for MediaPermissionEffects {
    fn enable_widevine_cdm(&mut self) {
        self.enable_requests += 1;
    }
    fn post_attempt_relaunch(&mut self) {
        self.relaunch_requests += 1;
    }
}

/// سجل أخطاء debug لمحوّل PDF: يجمع رسائل `DLOG(ERROR)`
/// بترتيبها لتشخيص المضيف؛ وجهتها النهائية عنده.
#[derive(Debug, Default)]
struct MediaErrorLog {
    messages: Vec<String>,
}
impl ErrorLog for MediaErrorLog {
    fn dlog_error(&mut self, message: &str) {
        self.messages.push(message.to_string());
    }
}

/// جلسة YouTube PiP واحدة بتنفيذ واجهة المضيف
/// المترجمة: نشطة من الطلب حتى فشل الدخول أو إنهاء
/// المضيف الجلسة (خروج PiP/تدمير النشاط عنده، لا
/// دالة لها في الواجهة الأصلية)، والمقاطعة وفتح
/// تبويب جديد يعدّان ولا ينهيانها كما تعليقات الأصل.
#[derive(Debug, Default)]
struct YoutubePipSession {
    active: bool,
    web_contents: Option<WebContents>,
    enter_failures: usize,
    fullscreen_interruptions: usize,
    new_tabs: usize,
}
impl YouTubePictureInPictureHost for YoutubePipSession {
    fn on_youtube_picture_in_picture_requested(&mut self, web_contents: WebContents) {
        self.active = true;
        self.web_contents = Some(web_contents);
    }
    fn on_youtube_picture_in_picture_enter_failed(&mut self) {
        self.active = false;
        self.enter_failures += 1;
    }
    fn is_youtube_picture_in_picture_active(&self) -> bool {
        self.active
    }
    fn on_youtube_picture_in_picture_fullscreen_interrupted(&mut self) {
        self.fullscreen_interruptions += 1;
    }
    fn on_youtube_picture_in_picture_new_tab(&mut self) {
        self.new_tabs += 1;
    }
}

// ------------------------------------------------------------- إعدادات

/// إعدادات بناء الخدمة كما يسلّمها المضيف عند فتح
/// البروفايل؛ الافتراضيات منصة البناء الحالي وبلا
/// مكوّن Widevine (لا ثنائي عندنا).
#[derive(Debug, Clone)]
pub struct ProfileMediaConfig {
    /// أعلام بناء المنصة لقرارات نص إذن Widevine
    /// وإعادة تشغيله؛ افتراضيًا منصة هذا البناء وبلا
    /// مكوّن CDM مفعّل/مضمّن.
    pub build_flags: BuildFlags,
    /// هل البروفايل الحالي Tor؟ مصدره حدث نافذة Tor
    /// عند المضيف؛ طلبات Widevine تُكتم فيه.
    pub is_tor_profile: bool,
    /// prefs بروفايل محفوظة (سؤال تفعيل Widevine).
    pub initial_profile_prefs: BTreeMap<String, bool>,
    /// prefs local state محفوظة (اختيار تفعيل Widevine).
    pub initial_local_state_prefs: BTreeMap<String, bool>,
}

impl Default for ProfileMediaConfig {
    fn default() -> Self {
        ProfileMediaConfig {
            build_flags: BuildFlags {
                is_linux: cfg!(target_os = "linux"),
                is_android: cfg!(target_os = "android"),
                arch_cpu_x86_64: cfg!(target_arch = "x86_64"),
                // لا ثنائي ولا خادم مكونات عندنا؛ تفعيل
                // علم البناء وحده لا يخلق DRM.
                enable_widevine_cdm_component: false,
                bundle_widevine_cdm: false,
            },
            is_tor_profile: false,
            initial_profile_prefs: BTreeMap::new(),
            initial_local_state_prefs: BTreeMap::new(),
        }
    }
}

/// بوابة أي فعل Widevine/DRM خادمي أو ثنائي: لا شيء
/// يُثبَّت أو يُوقَّع أو يُطلب هنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaServiceGate {
    /// رضا المستخدم سُجّل محليًا، والتفعيل الفعلي
    /// يحتاج ثنائي Widevine واتفاقه وخادم مكوناتنا؛
    /// لا DRM مدّعى حتى تقوم.
    NeedsWidevineBinaryAndComponentServer,
    /// حزمة واجهة المشغّل ومواردها عندنا لم تُبنَ بعد؛
    /// الهيكل وحده لا يشغّل وسائط.
    NeedsOwnPlayerBundle,
}

/// سبب كتم فقاعة إذن Widevine عن تبويب.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidevinePromptSuppression {
    /// بروفايل Tor: لا طلب Widevine أصلًا.
    TorProfile,
    /// pref السؤال مطفأ (رفض سابق مع «لا تسأل مجددًا»).
    AskPrefDisabled,
    /// فقاعة معلّقة لهذا التبويب لم تُحسم بعد.
    PromptAlreadyPending,
}

/// فقاعة إذن Widevine جاهزة للعرض عند المضيف: أصل
/// طالب وموارد نص الأصل بمعرّفاتها؛ ترجمتها وتنسيق
/// الأصل للعرض الأمني عند حد ربط الواجهة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidevinePrompt {
    pub requesting_origin: String,
    pub message_resource: WidevineResourceId,
    pub explanatory_resource: WidevineResourceId,
    pub for_restart: bool,
}

/// نتيجة طلب مفتاح Widevine من تبويب.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidevineRequestOutcome {
    pub tab_id: u64,
    /// عدّ طلبات هذا التبويب التراكمي كما رآه مستقبِل
    /// واجهة `BraveDRM`.
    pub key_system_access_requests: usize,
    pub prompt: Option<WidevinePrompt>,
    pub suppression: Option<WidevinePromptSuppression>,
}

/// نتيجة حسم فقاعة إذن Widevine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidevineDecisionOutcome {
    pub tab_id: u64,
    /// كان ثمة طلب معلّق حُسم فعلًا.
    pub had_pending_prompt: bool,
    /// طلب قرار الأصل تفعيل CDM؛ سُجّل رضًا محليًا
    /// فقط ولم يُفعَّل شيء (انظر البوابة).
    pub enable_requested: bool,
    /// طلب قرار الأصل جدولة إعادة تشغيل؛ التنفيذ عند
    /// المضيف وحده وبقراره.
    pub relaunch_requested: bool,
    /// pref سؤال التفعيل بعد القرار كما كتبه الأصل.
    pub ask_enable_widevine: bool,
    pub gate: MediaServiceGate,
}

/// حالة توقيع/ثنائي Widevine كما هي عندنا صراحة:
/// أهداف توقيع الأصل بأسمائها للشفافية، ولا ثنائي ولا
/// ملف `.sig` ولا خادم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidevineSigningStatus {
    /// افتراضي علم بناء الأصل كما ثابت الجزيرة؛ علم
    /// بناء لا يعني ثنائيًا حاضرًا.
    pub enable_widevine_default: bool,
    pub sign_file_targets: Vec<&'static str>,
    pub binary_present: bool,
    pub signature_present: bool,
    pub gate: MediaServiceGate,
}

/// صفحة مشغّل جاهزة الهيكل عند المضيف: بنية الأصل
/// بثوابتها، عنوان ONYX، ومواردنا المطلوبة بأسمائها
/// عندنا (لا مسارات Brave)، وبوابة حزمة الواجهة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerPage {
    pub title: &'static str,
    pub lang: &'static str,
    pub charset: &'static str,
    pub viewport_name: &'static str,
    pub viewport: &'static str,
    pub stylesheet_rel: &'static str,
    /// موارد CSS المطلوبة من عندنا بترتيب بنية الأصل؛
    /// وجودها الفعلي عند المضيف، لا ادعاء هنا.
    pub stylesheets: Vec<&'static str>,
    pub script: &'static str,
    pub root_id: &'static str,
    pub root_css: &'static str,
    pub body_css: &'static str,
    pub svg_css: &'static str,
    pub svg_view_box: &'static str,
    pub svg_ellipses: [PlayerSvgEllipse; 3],
    pub svg_filters: [PlayerSvgFilter; 3],
    pub gate: MediaServiceGate,
}

/// حالة عملية PDF عند حد المحرك الصريح.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfStatus {
    /// لا محرك PDF سلّمه المضيف بعد؛ لا تحويل مدّعى.
    EngineUnavailable,
    /// المحرك حاضر لكن العملية فشلت بفرع من فروع
    /// المحوّل المترجمة (رسائلها في سجل الأخطاء).
    ConversionFailed,
    /// نجحت العملية فوق محرك المضيف.
    Converted,
}

/// نتيجة فتح PDF: عدد صفحاته إن عرفه المحرك.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PdfOpenOutcome {
    pub page_count: Option<u32>,
    pub status: PdfStatus,
}

/// نتيجة طلب مصغّرة صفحة PDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfThumbnailOutcome {
    pub bitmap: Bitmap,
    pub status: PdfStatus,
}

/// لقطة جلسة YouTube PiP بعد حدث.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipOutcome {
    pub active: bool,
    pub web_contents_id: Option<u64>,
    pub enter_failures: usize,
    pub fullscreen_interruptions: usize,
    pub new_tabs: usize,
}

/// حالة وسائط تبويب واحد: مستقبِل DRM وطلب إذنه
/// المعلّق إن وجد.
#[derive(Debug, Default)]
struct TabMediaState {
    drm_receiver: DrmTabReceiver,
    pending_prompt: Option<WidevinePermissionRequest>,
}

// -------------------------------------------------------------- الخدمة

/// خدمة وسائط البروفايل: تملك prefs البروفايل وlocal
/// state وحالات تبويبات DRM وجلسة PiP وحد محرك PDF
/// وسجل أخطائه، وتستقبل أحداث المضيف.
pub struct ProfileMedia {
    config: ProfileMediaConfig,
    profile_prefs: MediaPrefService,
    local_state_prefs: MediaPrefService,
    tabs: BTreeMap<u64, TabMediaState>,
    pip_session: YoutubePipSession,
    pdf_engine: Option<Box<dyn ChromePdf + Send>>,
    pdf_error_log: MediaErrorLog,
    skia_renderer_policy: Option<bool>,
    widevine_consent_recorded: bool,
}

impl std::fmt::Debug for ProfileMedia {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileMedia")
            .field("tabs", &self.tabs.len())
            .field("pip_active", &self.pip_session.active)
            .field("pdf_engine_present", &self.pdf_engine.is_some())
            .field("widevine_consent_recorded", &self.widevine_consent_recorded)
            .finish_non_exhaustive()
    }
}

impl Default for ProfileMedia {
    fn default() -> Self {
        Self::new()
    }
}

impl ProfileMedia {
    /// خدمة بافتراضيات المضيف المحلية وبلا محرك PDF.
    pub fn new() -> Self {
        Self::with_config(ProfileMediaConfig::default())
    }

    /// بناء الخدمة عند فتح البروفايل: تسجيل pref سؤال
    /// Widevine في البروفايل وpref اختياره في local
    /// state بافتراضييهما المترجمين، ثم استيراد
    /// المحفوظ فوقهما.
    pub fn with_config(config: ProfileMediaConfig) -> Self {
        let mut profile_prefs = MediaPrefService::default();
        profile_prefs.register_boolean_pref(K_ASK_ENABLE_WIDVINE, K_ASK_ENABLE_WIDVINE_DEFAULT);
        profile_prefs.import_user_values(config.initial_profile_prefs.clone());
        let mut local_state_prefs = MediaPrefService::default();
        local_state_prefs.register_boolean_pref(K_WIDEVINE_ENABLED, false);
        local_state_prefs.import_user_values(config.initial_local_state_prefs.clone());
        ProfileMedia {
            config,
            profile_prefs,
            local_state_prefs,
            tabs: BTreeMap::new(),
            pip_session: YoutubePipSession::default(),
            pdf_engine: None,
            pdf_error_log: MediaErrorLog::default(),
            skia_renderer_policy: None,
            widevine_consent_recorded: false,
        }
    }

    // ------------------------------------------------- Widevine/DRM

    /// حدث تغيّر طبيعة البروفايل (نافذة Tor/عادية).
    pub fn set_tor_profile(&mut self, is_tor_profile: bool) {
        self.config.is_tor_profile = is_tor_profile;
    }

    /// هل يُسأل المستخدم عن تفعيل Widevine؟ pref
    /// البروفايل كما يكتبه رفض الفقاعة.
    pub fn ask_enable_widevine(&self) -> bool {
        self.profile_prefs.get_boolean(K_ASK_ENABLE_WIDVINE)
    }

    /// ضبط pref السؤال من صفحة إعدادات المضيف.
    pub fn set_ask_enable_widevine(&mut self, ask: bool) {
        self.profile_prefs.set_boolean(K_ASK_ENABLE_WIDVINE, ask);
    }

    /// هل pref اختيار Widevine في local state مضبوط؟
    /// قراءة محلية فقط؛ هذه الخدمة لا تضبطه أبدًا بلا
    /// ثنائي، فصوابه يعني قيمة مستوردة/خارجية لا DRM
    /// عاملًا مدّعى هنا.
    pub fn widevine_opted_in_pref(&self) -> bool {
        self.local_state_prefs.get_boolean(K_WIDEVINE_ENABLED)
    }

    /// هل سُجّل رضا مستخدم على تفعيل Widevine في هذه
    /// الجلسة؟ رضا محلي بانتظار الثنائي والخادم.
    pub fn widevine_consent_recorded(&self) -> bool {
        self.widevine_consent_recorded
    }

    /// هل دفعة طلبات أذونات هي طلب Widevine وحيد بقرار
    /// جزيرة الأذونات؟ بوابة تجميع الفقاعة عند المضيف:
    /// Widevine لا يُجمَّع مع غيره كما تعليق الأصل.
    pub fn permission_batch_is_widevine_only(&self, request_types: &[RequestType]) -> bool {
        has_widevine_permission_request(request_types)
    }

    /// حدث طلب موقع `requestMediaKeySystemAccess` في
    /// تبويب: يُبلَّغ مستقبِل واجهة `BraveDRM` للتبويب
    /// أولًا كما الأصل، ثم قرار عرض الفقاعة — كتم في
    /// Tor، أو pref سؤال مطفأ، أو فقاعة معلّقة — وإلا
    /// يُبنى طلب إذن الأصل ويُحفظ معلّقًا وتُعاد
    /// فقاعته للعرض. `for_restart` على Android فقط
    /// هنا؛ فقاعة إعادة تشغيل Linux في الأصل تأتي بعد
    /// تثبيت لا يحدث عندنا بلا ثنائي.
    pub fn on_widevine_key_system_access_request(
        &mut self,
        tab_id: u64,
        requesting_origin: &str,
    ) -> WidevineRequestOutcome {
        let is_tor_profile = self.config.is_tor_profile;
        let ask_enable_widevine = self.ask_enable_widevine();
        let tab = self.tabs.entry(tab_id).or_default();
        tab.drm_receiver.on_widevine_key_system_access_request();
        let requests = tab.drm_receiver.key_system_access_requests;
        let suppression = if is_tor_profile {
            Some(WidevinePromptSuppression::TorProfile)
        } else if !ask_enable_widevine {
            Some(WidevinePromptSuppression::AskPrefDisabled)
        } else if tab.pending_prompt.is_some() {
            Some(WidevinePromptSuppression::PromptAlreadyPending)
        } else {
            None
        };
        if let Some(suppression) = suppression {
            return WidevineRequestOutcome {
                tab_id,
                key_system_access_requests: requests,
                prompt: None,
                suppression: Some(suppression),
            };
        }
        let request = WidevinePermissionRequest::new(
            Some(&self.profile_prefs),
            requesting_origin.to_string(),
            self.config.build_flags.is_android,
        );
        // فقاعة Widevine لا تُعرض إلا طلبًا وحيدًا نوعه
        // Widevine بقرار جزيرة الأذونات.
        debug_assert!(has_widevine_permission_request(&[request.request_type()]));
        let prompt = WidevinePrompt {
            requesting_origin: request.requesting_origin().to_string(),
            message_resource: if self.config.build_flags.is_android {
                request
                    .get_dialog_annotated_message_text(self.config.build_flags, requesting_origin)
                    .0
            } else {
                request.get_message_text_fragment(self.config.build_flags)
            },
            explanatory_resource: request.get_explanatory_message_text(),
            for_restart: request.for_restart(),
        };
        self.tabs.entry(tab_id).or_default().pending_prompt = Some(request);
        WidevineRequestOutcome {
            tab_id,
            key_system_access_requests: requests,
            prompt: Some(prompt),
            suppression: None,
        }
    }

    /// حدث حسم فقاعة إذن Widevine في تبويب: قرار الأصل
    /// بفروعه (منح/رفض/إلغاء) فوق prefs البروفايل وآثار
    /// عدّ فقط؛ المنح يسجّل رضًا محليًا ولا يفعّل CDM
    /// ولا يضبط pref الاختيار، وطلب إعادة التشغيل
    /// يرجع للمضيف. بلا طلب معلّق لا شيء يحدث.
    pub fn on_widevine_permission_decided(
        &mut self,
        tab_id: u64,
        decision: PermissionDecision,
        dont_ask_again: bool,
    ) -> WidevineDecisionOutcome {
        let pending = self
            .tabs
            .get_mut(&tab_id)
            .and_then(|tab| tab.pending_prompt.take());
        let Some(request) = pending else {
            return WidevineDecisionOutcome {
                tab_id,
                had_pending_prompt: false,
                enable_requested: false,
                relaunch_requested: false,
                ask_enable_widevine: self.ask_enable_widevine(),
                gate: MediaServiceGate::NeedsWidevineBinaryAndComponentServer,
            };
        };
        let mut effects = MediaPermissionEffects::default();
        request.permission_decided(
            decision,
            dont_ask_again,
            self.config.build_flags,
            &mut self.profile_prefs,
            &mut effects,
        );
        if effects.enable_requests > 0 {
            self.widevine_consent_recorded = true;
        }
        WidevineDecisionOutcome {
            tab_id,
            had_pending_prompt: true,
            enable_requested: effects.enable_requests > 0,
            relaunch_requested: effects.relaunch_requests > 0,
            ask_enable_widevine: self.ask_enable_widevine(),
            gate: MediaServiceGate::NeedsWidevineBinaryAndComponentServer,
        }
    }

    /// حدث تنقّل تبويب لصفحة جديدة: فقاعته المعلّقة
    /// تسقط (طلب الصفحة السابقة لا يلاحق الجديدة)،
    /// وعدّ طلبات DRM التراكمي يبقى للتشخيص.
    pub fn on_tab_navigated(&mut self, tab_id: u64) {
        if let Some(tab) = self.tabs.get_mut(&tab_id) {
            tab.pending_prompt = None;
        }
    }

    /// حدث إغلاق تبويب: حالة DRM وفقاعته تُنسى معه.
    pub fn on_tab_closed(&mut self, tab_id: u64) {
        self.tabs.remove(&tab_id);
    }

    /// عدّ طلبات مفتاح Widevine التراكمي لتبويب.
    pub fn tab_key_system_access_requests(&self, tab_id: u64) -> usize {
        self.tabs
            .get(&tab_id)
            .map_or(0, |tab| tab.drm_receiver.key_system_access_requests)
    }

    /// حالة توقيع/ثنائي Widevine للشفافية في إعدادات/
    /// تشخيص: أهداف الأصل بأسمائها، ولا ثنائي ولا
    /// توقيع ولا خادم عندنا.
    pub fn widevine_signing_status(&self) -> WidevineSigningStatus {
        WidevineSigningStatus {
            enable_widevine_default: ENABLE_WIDEVINE_DEFAULT,
            sign_file_targets: WIDEVINE_SIGN_FILES.iter().map(|file| file.target).collect(),
            binary_present: false,
            signature_present: false,
            gate: MediaServiceGate::NeedsWidevineBinaryAndComponentServer,
        }
    }

    /// حدث فحص تحديث مكوّن Widevine عند المضيف: بوابة
    /// صريحة، لا خادم يُطلب ولا تحديث يُدّعى.
    pub fn on_widevine_component_update_check(&self) -> WidevineSigningStatus {
        self.widevine_signing_status()
    }

    // ------------------------------------------------------ مشغّل

    /// حدث فتح صفحة المشغّل: هيكل بنية الأصل بثوابته،
    /// عنوان ONYX بدل هوية Brave، وموارد CSS بأسماء
    /// عندنا بعدد وترتيب بنية الأصل (لا مسارات
    /// `chrome://resources/brave/...`)، وبوابة حزمة
    /// الواجهة غير المبنية بعد.
    pub fn on_player_page_requested(&self) -> PlayerPage {
        // عدد موارد بنية الأصل وترتيبها (خطان ثم نظام
        // تصميم)؛ أسماؤها عندنا لأن موارد Brave لا
        // تُستعمل بهويتها ولا تُطلب.
        debug_assert_eq!(PLAYER_HTML_STYLESHEETS.len(), 3);
        PlayerPage {
            title: "ONYX Player",
            lang: PLAYER_HTML_LANG,
            charset: PLAYER_HTML_CHARSET,
            viewport_name: PLAYER_HTML_VIEWPORT_NAME,
            viewport: PLAYER_HTML_VIEWPORT,
            stylesheet_rel: PLAYER_HTML_STYLESHEET_REL,
            stylesheets: vec![
                "onyx://resources/fonts/poppins.css",
                "onyx://resources/fonts/inter.css",
                "onyx://resources/css/nala.css",
            ],
            script: PLAYER_HTML_SCRIPT,
            root_id: PLAYER_ROOT_ID,
            root_css: PLAYER_ROOT_CSS,
            body_css: PLAYER_BODY_CSS,
            svg_css: PLAYER_SVG_CSS,
            svg_view_box: PLAYER_SVG_VIEW_BOX,
            svg_ellipses: PLAYER_SVG_ELLIPSES,
            svg_filters: PLAYER_SVG_FILTERS,
            gate: MediaServiceGate::NeedsOwnPlayerBundle,
        }
    }

    /// هيكل HTML صفحة المشغّل مرسومًا من ثوابت بنية
    /// الأصل كلها (خلفية SVG بقطوعها ومرشحاتها) وعنوان
    /// ONYX ومواردنا؛ سكربت الواجهة يبقى مرجعًا لحزمة
    /// غير مبنية بعد (انظر بوابة [`PlayerPage`])، فلا
    /// تشغيل وسائط مدّعى بهذا الهيكل وحده.
    pub fn render_player_html(&self) -> String {
        let page = self.on_player_page_requested();
        let mut html = String::new();
        html.push_str(&format!(
            "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"{}\">\n",
            page.lang, page.charset
        ));
        html.push_str(&format!(
            "<meta name=\"{}\" content=\"{}\">\n<title>{}</title>\n",
            page.viewport_name, page.viewport, page.title
        ));
        for stylesheet in &page.stylesheets {
            html.push_str(&format!(
                "<link rel=\"{}\" href=\"{}\">\n",
                page.stylesheet_rel, stylesheet
            ));
        }
        html.push_str(&format!(
            "<style>body {{ {} }} #{} {{ {} }} svg {{ {} }}</style>\n</head>\n<body>\n",
            page.body_css, page.root_id, page.root_css, page.svg_css
        ));
        html.push_str(&format!(
            "<svg viewBox=\"{}\" fill=\"{}\" xmlns=\"{}\">\n",
            page.svg_view_box, PLAYER_SVG_FILL, PLAYER_SVG_XMLNS
        ));
        html.push_str(&format!(
            "<g opacity=\"{}\" clip-path=\"{}\">\n<rect width=\"1432\" height=\"930\" fill=\"{}\"/>\n",
            PLAYER_SVG_GROUP_OPACITY, PLAYER_SVG_GROUP_CLIP_PATH, PLAYER_SVG_BACKGROUND_FILL
        ));
        for ellipse in &page.svg_ellipses {
            html.push_str(&format!(
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" transform=\"{}\" fill=\"{}\" filter=\"{}\"/>\n",
                ellipse.cx,
                ellipse.cy,
                ellipse.rx,
                ellipse.ry,
                ellipse.transform,
                ellipse.fill,
                ellipse.filter
            ));
        }
        html.push_str("</g>\n<defs>\n");
        html.push_str(&format!(
            "<clipPath id=\"{}\"><path d=\"{}\" fill=\"{}\"/></clipPath>\n",
            PLAYER_SVG_CLIP_PATH_ID, PLAYER_SVG_BACKGROUND_PATH_D, PLAYER_SVG_CLIP_PATH_FILL
        ));
        for filter in &page.svg_filters {
            html.push_str(&format!(
                "<filter id=\"{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" filterUnits=\"{}\" color-interpolation-filters=\"{}\">",
                filter.id,
                filter.x,
                filter.y,
                filter.width,
                filter.height,
                PLAYER_SVG_FILTER_UNITS,
                PLAYER_SVG_COLOR_INTERPOLATION_FILTERS
            ));
            html.push_str(&format!(
                "<feFlood flood-opacity=\"{}\" result=\"{}\"/>",
                PLAYER_SVG_FLOOD_OPACITY, PLAYER_SVG_FLOOD_RESULT
            ));
            html.push_str(&format!(
                "<feBlend in=\"{}\" in2=\"{}\" result=\"{}\"/>",
                PLAYER_SVG_BLEND_IN, PLAYER_SVG_BLEND_IN2, PLAYER_SVG_BLEND_RESULT
            ));
            html.push_str(&format!(
                "<feGaussianBlur stdDeviation=\"{}\" result=\"{}\"/></filter>\n",
                PLAYER_SVG_BLUR_STD_DEVIATION, PLAYER_SVG_BLUR_RESULT
            ));
        }
        html.push_str(&format!(
            "</defs>\n</svg>\n<div id=\"{}\"></div>\n<script src=\"{}\"></script>\n</body>\n</html>\n",
            page.root_id, page.script
        ));
        html
    }

    // -------------------------------------------------------- PDF

    /// تسليم محرك PDF من المضيف بحد `ChromePdf`
    /// المترجم (PDFium/Skia عنده)؛ سياسة عارض Skia
    /// المعلّقة تُطبَّق عليه فورًا إن ضبطها المضيف قبل
    /// وصول المحرك.
    pub fn set_pdf_engine(&mut self, engine: Box<dyn ChromePdf + Send>) {
        self.pdf_engine = Some(engine);
        if let Some(use_skia) = self.skia_renderer_policy {
            self.apply_skia_renderer_policy(use_skia);
        }
    }

    /// هل سلّم المضيف محرك PDF؟ بلا محرك كل تحويل
    /// [`PdfStatus::EngineUnavailable`] صراحة.
    pub fn pdf_engine_present(&self) -> bool {
        self.pdf_engine.is_some()
    }

    fn apply_skia_renderer_policy(&mut self, use_skia: bool) -> bool {
        match self.pdf_engine.as_deref_mut() {
            Some(engine) => {
                let mut converter = PdfToBitmapConverter::new(engine, &mut self.pdf_error_log);
                converter.set_use_skia_renderer_policy(use_skia);
                true
            }
            None => false,
        }
    }

    /// حدث ضبط سياسة عارض Skia لPDF من سياسة مؤسسية
    /// عند المضيف: تُحفظ وتُمرَّر للمحوّل المترجم إن
    /// حضر المحرك؛ يعيد هل طُبّقت فعلًا الآن.
    pub fn set_use_skia_renderer_policy(&mut self, use_skia: bool) -> bool {
        self.skia_renderer_policy = Some(use_skia);
        self.apply_skia_renderer_policy(use_skia)
    }

    /// حدث فتح PDF: عدد صفحاته بمحوّل الأصل فوق محرك
    /// المضيف وذاكرة بايتاته المشتركة؛ بلا محرك حالة
    /// صريحة لا عدد مخترع.
    pub fn on_pdf_opened(&mut self, pdf_bytes: &[u8]) -> PdfOpenOutcome {
        match self.pdf_engine.as_deref_mut() {
            Some(engine) => {
                let mut converter = PdfToBitmapConverter::new(engine, &mut self.pdf_error_log);
                let page_count =
                    converter.get_pdf_page_count(ReadOnlySharedMemoryRegion::from_bytes(pdf_bytes));
                PdfOpenOutcome {
                    page_count,
                    status: if page_count.is_some() {
                        PdfStatus::Converted
                    } else {
                        PdfStatus::ConversionFailed
                    },
                }
            }
            None => PdfOpenOutcome {
                page_count: None,
                status: PdfStatus::EngineUnavailable,
            },
        }
    }

    /// حدث طلب مصغّرة صفحة PDF (معاينة/طباعة): bitmap
    /// المحوّل المترجم بحجم 300dpi فوق محرك المضيف؛
    /// كل فشل bitmap فارغة كما الأصل، وبلا محرك فارغة
    /// بحالة صريحة.
    pub fn on_pdf_page_thumbnail_requested(
        &mut self,
        pdf_bytes: &[u8],
        page_index: u32,
    ) -> PdfThumbnailOutcome {
        match self.pdf_engine.as_deref_mut() {
            Some(engine) => {
                let mut converter = PdfToBitmapConverter::new(engine, &mut self.pdf_error_log);
                let bitmap = converter.get_bitmap(
                    ReadOnlySharedMemoryRegion::from_bytes(pdf_bytes),
                    page_index,
                );
                PdfThumbnailOutcome {
                    status: if bitmap.is_empty() {
                        PdfStatus::ConversionFailed
                    } else {
                        PdfStatus::Converted
                    },
                    bitmap,
                }
            }
            None => PdfThumbnailOutcome {
                bitmap: Bitmap::empty(),
                status: PdfStatus::EngineUnavailable,
            },
        }
    }

    /// رسائل أخطاء محوّل PDF المسجلة بترتيبها للتشخيص.
    pub fn pdf_error_messages(&self) -> &[String] {
        &self.pdf_error_log.messages
    }

    // -------------------------------------------------------- PiP

    fn pip_outcome(&self) -> PipOutcome {
        PipOutcome {
            active: self.pip_session.is_youtube_picture_in_picture_active(),
            web_contents_id: self.pip_session.web_contents.map(|contents| contents.id),
            enter_failures: self.pip_session.enter_failures,
            fullscreen_interruptions: self.pip_session.fullscreen_interruptions,
            new_tabs: self.pip_session.new_tabs,
        }
    }

    /// حدث طلب دخول YouTube PiP لفيديو تبويب: الجلسة
    /// تصبح نشطة بواجهة المضيف المترجمة قبل الدخول.
    pub fn on_youtube_pip_requested(&mut self, web_contents_id: u64) -> PipOutcome {
        self.pip_session
            .on_youtube_picture_in_picture_requested(WebContents {
                id: web_contents_id,
            });
        self.pip_outcome()
    }

    /// حدث فشل دخول PiP المطلوب: الجلسة تنتهي.
    pub fn on_youtube_pip_enter_failed(&mut self) -> PipOutcome {
        self.pip_session
            .on_youtube_picture_in_picture_enter_failed();
        self.pip_outcome()
    }

    /// هل جلسة YouTube PiP نشطة الآن بقرار الواجهة؟
    pub fn is_youtube_pip_active(&self) -> bool {
        self.pip_session.is_youtube_picture_in_picture_active()
    }

    /// حدث خروج فيديو الجلسة من ملء الشاشة والشاشة
    /// مطفأة/مقفلة: يعدّ ولا ينهي الجلسة.
    pub fn on_youtube_pip_fullscreen_interrupted(&mut self) -> PipOutcome {
        self.pip_session
            .on_youtube_picture_in_picture_fullscreen_interrupted();
        self.pip_outcome()
    }

    /// حدث فتح تبويب جديد أثناء جلسة PiP: يعدّ ولا
    /// ينهي الجلسة.
    pub fn on_youtube_pip_new_tab_opened(&mut self) -> PipOutcome {
        self.pip_session.on_youtube_picture_in_picture_new_tab();
        self.pip_outcome()
    }

    /// حدث إنهاء المضيف جلسة PiP (خروج/تدمير نشاط):
    /// لا دالة لها في واجهة الأصل، فالإنهاء حد مضيف
    /// صريح هنا يعيد الجلسة غير نشطة.
    pub fn on_youtube_pip_session_ended(&mut self) -> PipOutcome {
        self.pip_session.active = false;
        self.pip_session.web_contents = None;
        self.pip_outcome()
    }

    // -------------------------------------------------------- prefs

    /// تصدير قيم prefs البروفايل لحفظها الدائم عند الأب.
    pub fn export_profile_prefs(&self) -> BTreeMap<String, bool> {
        self.profile_prefs.export_user_values()
    }
    /// تصدير قيم prefs local state لحفظها الدائم عند الأب.
    pub fn export_local_state_prefs(&self) -> BTreeMap<String, bool> {
        self.local_state_prefs.export_user_values()
    }
    /// أعلام بناء المنصة كما سلّمها المضيف عند الإنشاء.
    pub fn build_flags(&self) -> BuildFlags {
        self.config.build_flags
    }
}

thread_local! {
    /// خدمة وسائط البروفايل على خيط الواجهة، على نمط
    /// `profile_p3a`؛ الأب يوصل أحداثه هنا أو يملك نسخة
    /// [`ProfileMedia`] صريحة في حالة البروفايل.
    static SERVICE: RefCell<ProfileMedia> = RefCell::new(ProfileMedia::new());
}

/// حدث طلب مفتاح Widevine من تبويب على خدمة خيط الواجهة.
pub fn record_widevine_key_system_access_request(
    tab_id: u64,
    requesting_origin: &str,
) -> WidevineRequestOutcome {
    SERVICE.with(|s| {
        s.borrow_mut()
            .on_widevine_key_system_access_request(tab_id, requesting_origin)
    })
}
/// حدث حسم فقاعة إذن Widevine على خدمة خيط الواجهة.
pub fn record_widevine_permission_decided(
    tab_id: u64,
    decision: PermissionDecision,
    dont_ask_again: bool,
) -> WidevineDecisionOutcome {
    SERVICE.with(|s| {
        s.borrow_mut()
            .on_widevine_permission_decided(tab_id, decision, dont_ask_again)
    })
}
/// حدث فتح صفحة المشغّل على خدمة خيط الواجهة.
pub fn record_player_page_requested() -> PlayerPage {
    SERVICE.with(|s| s.borrow().on_player_page_requested())
}
/// حدث طلب YouTube PiP على خدمة خيط الواجهة.
pub fn record_youtube_pip_requested(web_contents_id: u64) -> PipOutcome {
    SERVICE.with(|s| s.borrow_mut().on_youtube_pip_requested(web_contents_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use onyx_rust_media::bounds::{Size, SizeF};
    use onyx_rust_media::pdf_to_bitmap_converter::RenderOptions;

    fn desktop_service() -> ProfileMedia {
        ProfileMedia::with_config(ProfileMediaConfig {
            build_flags: BuildFlags {
                is_linux: false,
                is_android: false,
                arch_cpu_x86_64: true,
                enable_widevine_cdm_component: false,
                bundle_widevine_cdm: false,
            },
            ..ProfileMediaConfig::default()
        })
    }

    #[test]
    fn widevine_prompt_then_grant_records_consent_without_enabling() {
        let mut service = desktop_service();
        assert!(service.ask_enable_widevine());
        assert!(!service.widevine_opted_in_pref());
        let outcome = service.on_widevine_key_system_access_request(1, "https://example.com");
        assert_eq!(outcome.key_system_access_requests, 1);
        let prompt = outcome.prompt.expect("prompt shown");
        assert_eq!(prompt.requesting_origin, "https://example.com");
        assert_eq!(
            prompt.message_resource,
            WidevineResourceId::PermissionRequestTextFragment
        );
        assert_eq!(
            prompt.explanatory_resource,
            WidevineResourceId::InstallMessage
        );
        assert!(!prompt.for_restart);
        // طلب ثانٍ أثناء التعليق يُكتم ويعدّ.
        let duplicate = service.on_widevine_key_system_access_request(1, "https://example.com");
        assert_eq!(duplicate.key_system_access_requests, 2);
        assert_eq!(
            duplicate.suppression,
            Some(WidevinePromptSuppression::PromptAlreadyPending)
        );

        let decision = service.on_widevine_permission_decided(1, PermissionDecision::Allow, false);
        assert!(decision.had_pending_prompt);
        assert!(decision.enable_requested);
        assert!(!decision.relaunch_requested);
        assert_eq!(
            decision.gate,
            MediaServiceGate::NeedsWidevineBinaryAndComponentServer
        );
        // رضا محلي فقط: pref الاختيار لم يُضبط ولا DRM.
        assert!(service.widevine_consent_recorded());
        assert!(!service.widevine_opted_in_pref());
        assert!(service.export_local_state_prefs().is_empty());
    }

    #[test]
    fn widevine_deny_writes_ask_pref_and_cancel_does_nothing() {
        let mut service = desktop_service();
        service.on_widevine_key_system_access_request(2, "https://example.com");
        let denied = service.on_widevine_permission_decided(2, PermissionDecision::Deny, true);
        assert!(denied.had_pending_prompt);
        assert!(!denied.enable_requested);
        assert!(!denied.ask_enable_widevine);
        // pref مطفأ يكتم أي فقاعة لاحقة.
        let suppressed = service.on_widevine_key_system_access_request(3, "https://example.com");
        assert_eq!(
            suppressed.suppression,
            Some(WidevinePromptSuppression::AskPrefDisabled)
        );
        // إعادة السؤال من الإعدادات، ثم إلغاء لا يغيّر شيئًا.
        service.set_ask_enable_widevine(true);
        service.on_widevine_key_system_access_request(3, "https://example.com");
        let cancelled = service.on_widevine_permission_decided(3, PermissionDecision::Other, true);
        assert!(cancelled.had_pending_prompt);
        assert!(!cancelled.enable_requested);
        assert!(cancelled.ask_enable_widevine);
        // حسم بلا معلّق لا يخترع قرارًا.
        let none = service.on_widevine_permission_decided(3, PermissionDecision::Allow, false);
        assert!(!none.had_pending_prompt);
        assert!(!service.widevine_consent_recorded());
    }

    #[test]
    fn widevine_suppressed_in_tor_and_batch_rule() {
        let mut service = desktop_service();
        service.set_tor_profile(true);
        let outcome = service.on_widevine_key_system_access_request(4, "https://example.com");
        assert_eq!(
            outcome.suppression,
            Some(WidevinePromptSuppression::TorProfile)
        );
        assert!(outcome.prompt.is_none());
        assert_eq!(service.tab_key_system_access_requests(4), 1);
        service.on_tab_closed(4);
        assert_eq!(service.tab_key_system_access_requests(4), 0);

        assert!(service.permission_batch_is_widevine_only(&[RequestType::Widevine]));
        assert!(!service
            .permission_batch_is_widevine_only(&[RequestType::Widevine, RequestType::Other]));
        assert!(!service.permission_batch_is_widevine_only(&[]));
    }

    #[test]
    fn android_prompt_and_restart_decision() {
        let mut service = ProfileMedia::with_config(ProfileMediaConfig {
            build_flags: BuildFlags {
                is_android: true,
                ..BuildFlags::BRAVE_COMPONENT_CONFIG
            },
            ..ProfileMediaConfig::default()
        });
        let outcome = service.on_widevine_key_system_access_request(5, "https://example.com");
        let prompt = outcome.prompt.expect("android prompt");
        assert!(prompt.for_restart);
        assert_eq!(
            prompt.message_resource,
            WidevineResourceId::PermissionRequestTextFragmentAndroid
        );
        let decision = service.on_widevine_permission_decided(5, PermissionDecision::Allow, false);
        // قرار الأصل على Android: تفعيل وجدولة إعادة تشغيل؛
        // عندنا عدّ ورضا محلي وبوابة صريحة فقط.
        assert!(decision.enable_requested);
        assert!(decision.relaunch_requested);
        assert!(!service.widevine_opted_in_pref());
    }

    #[test]
    fn signing_status_is_explicitly_absent() {
        let service = desktop_service();
        let status = service.on_widevine_component_update_check();
        assert!(status.enable_widevine_default);
        assert_eq!(
            status.sign_file_targets,
            ["brave_exe_sig", "chrome_dll_sig"]
        );
        assert!(!status.binary_present);
        assert!(!status.signature_present);
        assert_eq!(
            status.gate,
            MediaServiceGate::NeedsWidevineBinaryAndComponentServer
        );
    }

    #[test]
    fn player_page_has_onyx_identity_and_structure() {
        let service = desktop_service();
        let page = service.on_player_page_requested();
        assert_eq!(page.title, "ONYX Player");
        assert_eq!(page.lang, "en");
        assert_eq!(page.root_id, "root");
        assert_eq!(page.script, "/player.bundle.js");
        assert_eq!(page.stylesheets.len(), PLAYER_HTML_STYLESHEETS.len());
        assert!(page
            .stylesheets
            .iter()
            .all(|sheet| sheet.starts_with("onyx://resources/")));
        assert_eq!(page.gate, MediaServiceGate::NeedsOwnPlayerBundle);

        let html = service.render_player_html();
        assert!(html.contains("<title>ONYX Player</title>"));
        assert!(!html.contains("Brave"));
        assert!(!html.contains("chrome://resources/brave"));
        assert!(html.contains("id=\"root\""));
        assert!(html.contains("viewBox=\"0 0 1432 930\""));
        assert!(html.contains("stdDeviation=\"150\""));
        for ellipse in PLAYER_SVG_ELLIPSES {
            assert!(html.contains(ellipse.fill), "{}", ellipse.fill);
        }
        for filter in PLAYER_SVG_FILTERS {
            assert!(html.contains(&format!("id=\"{}\"", filter.id)));
        }
    }

    /// محرك PDF بديل اختبار بحد `ChromePdf` المترجم:
    /// صفحتان بحجم Letter ورسم يملأ البكسلات.
    #[derive(Default)]
    struct FakeChromePdf {
        skia_policy: std::sync::Arc<std::sync::Mutex<Option<bool>>>,
        fail_render: bool,
    }
    impl ChromePdf for FakeChromePdf {
        fn get_pdf_doc_info(&mut self, pdf_buffer: &[u8]) -> Option<i32> {
            (!pdf_buffer.is_empty()).then_some(2)
        }
        fn get_pdf_page_size_by_index(
            &mut self,
            _pdf_buffer: &[u8],
            page_index: u32,
        ) -> Option<SizeF> {
            (page_index < 2).then_some(SizeF {
                width: 612.0,
                height: 792.0,
            })
        }
        fn try_alloc_bitmap(&mut self, size: Size) -> Option<Bitmap> {
            Some(Bitmap {
                width: size.width,
                height: size.height,
                pixels: vec![0; (size.width * size.height * 4) as usize],
            })
        }
        fn render_pdf_page_to_bitmap(
            &mut self,
            _pdf_buffer: &[u8],
            _page_index: u32,
            bitmap: &mut Bitmap,
            _size: Size,
            dpi: Size,
            options: RenderOptions,
        ) -> bool {
            assert_eq!(
                dpi,
                Size {
                    width: 300,
                    height: 300
                }
            );
            assert!(options.keep_aspect_ratio && options.use_color);
            if self.fail_render {
                return false;
            }
            bitmap.pixels.fill(0xFF);
            true
        }
        fn set_use_skia_renderer_policy(&mut self, use_skia: bool) {
            *self.skia_policy.lock().unwrap() = Some(use_skia);
        }
    }

    #[test]
    fn pdf_without_engine_is_explicitly_unavailable() {
        let mut service = desktop_service();
        assert!(!service.pdf_engine_present());
        let opened = service.on_pdf_opened(b"%PDF-fake");
        assert_eq!(opened.page_count, None);
        assert_eq!(opened.status, PdfStatus::EngineUnavailable);
        let thumbnail = service.on_pdf_page_thumbnail_requested(b"%PDF-fake", 0);
        assert!(thumbnail.bitmap.is_empty());
        assert_eq!(thumbnail.status, PdfStatus::EngineUnavailable);
        // سياسة Skia تُحفظ قبل المحرك ولا تُدّعى مطبقة.
        assert!(!service.set_use_skia_renderer_policy(true));
    }

    #[test]
    fn pdf_with_host_engine_converts_through_island() {
        let mut service = desktop_service();
        service.set_use_skia_renderer_policy(true);
        let engine = FakeChromePdf::default();
        let skia_policy = engine.skia_policy.clone();
        service.set_pdf_engine(Box::new(engine));
        assert!(service.pdf_engine_present());
        // السياسة المعلّقة طُبّقت على المحرك عند وصوله.
        assert_eq!(*skia_policy.lock().unwrap(), Some(true));
        let opened = service.on_pdf_opened(b"%PDF-fake");
        assert_eq!(opened.page_count, Some(2));
        assert_eq!(opened.status, PdfStatus::Converted);
        // Letter بالنقاط مكبّرًا 72→300dpi بقرار المحوّل.
        let thumbnail = service.on_pdf_page_thumbnail_requested(b"%PDF-fake", 1);
        assert_eq!(thumbnail.status, PdfStatus::Converted);
        assert_eq!(thumbnail.bitmap.width, 2550);
        assert_eq!(thumbnail.bitmap.height, 3300);
        assert!(thumbnail.bitmap.pixels.iter().all(|byte| *byte == 0xFF));
        // صفحة خارج النطاق فشل تحويل صريح لا انهيار.
        let missing = service.on_pdf_page_thumbnail_requested(b"%PDF-fake", 9);
        assert!(missing.bitmap.is_empty());
        assert_eq!(missing.status, PdfStatus::ConversionFailed);
        let empty = service.on_pdf_opened(b"");
        assert_eq!(empty.page_count, None);
        assert_eq!(empty.status, PdfStatus::ConversionFailed);
    }

    #[test]
    fn youtube_pip_session_lifecycle() {
        let mut service = desktop_service();
        assert!(!service.is_youtube_pip_active());
        let requested = service.on_youtube_pip_requested(7);
        assert!(requested.active);
        assert_eq!(requested.web_contents_id, Some(7));
        let interrupted = service.on_youtube_pip_fullscreen_interrupted();
        assert!(interrupted.active);
        assert_eq!(interrupted.fullscreen_interruptions, 1);
        let new_tab = service.on_youtube_pip_new_tab_opened();
        assert!(new_tab.active);
        assert_eq!(new_tab.new_tabs, 1);
        let ended = service.on_youtube_pip_session_ended();
        assert!(!ended.active);
        assert_eq!(ended.web_contents_id, None);

        service.on_youtube_pip_requested(8);
        let failed = service.on_youtube_pip_enter_failed();
        assert!(!failed.active);
        assert_eq!(failed.enter_failures, 1);
    }

    #[test]
    fn prefs_export_import_roundtrip() {
        let mut service = desktop_service();
        service.on_widevine_key_system_access_request(9, "https://example.com");
        service.on_widevine_permission_decided(9, PermissionDecision::Deny, true);
        let restored = ProfileMedia::with_config(ProfileMediaConfig {
            initial_profile_prefs: service.export_profile_prefs(),
            initial_local_state_prefs: service.export_local_state_prefs(),
            ..ProfileMediaConfig::default()
        });
        assert!(!restored.ask_enable_widevine());
        assert!(!restored.widevine_opted_in_pref());
        assert!(restored.profile_prefs.is_registered(K_ASK_ENABLE_WIDVINE));
        assert!(restored.local_state_prefs.is_registered(K_WIDEVINE_ENABLED));
    }
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم.
pub type ServiceType = ProfileMedia;

/// وصول لخدمة خيط الواجهة (للحفظ الدائم وأحداث المضيف).
pub fn with_service<R>(f: impl FnOnce(&mut ProfileMedia) -> R) -> R {
    SERVICE.with(|s| f(&mut s.borrow_mut()))
}

impl crate::profile_store::PersistedProfileService for ProfileMedia {
    const SECTION: &'static str = "media";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs المستخدم (بروفايل + local state) وموافقة
        // Widevine وسياسة Skia؛ التبويبات وجلسة PiP
        // وسجل أخطاء PDF حالة جلسة لا تُحفظ.
        serde_json::json!({
            "profile_prefs": self.export_profile_prefs(),
            "local_state_prefs": self.export_local_state_prefs(),
            "widevine_consent_recorded": self.widevine_consent_recorded,
            "skia_renderer_policy": self.skia_renderer_policy,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_bool, state_object};
        let mut applied = 0;
        for (key, prefs) in [
            ("profile_prefs", &mut self.profile_prefs),
            ("local_state_prefs", &mut self.local_state_prefs),
        ] {
            if let Some(values) = state_object(state, key) {
                let mut import = BTreeMap::new();
                for (name, value) in values.iter().take(1024) {
                    // المسجل فقط: pref غريب من ملف مُلاعب
                    // به لا يدخل حالة الخدمة.
                    if prefs.is_registered(name) {
                        if let Some(value) = value.as_bool() {
                            import.insert(name.clone(), value);
                        }
                    }
                }
                applied += import.len();
                prefs.import_user_values(import);
            }
        }
        if let Some(consent) = state_bool(state, "widevine_consent_recorded") {
            self.widevine_consent_recorded = consent;
            applied += 1;
        }
        if let Some(policy) = state.get("skia_renderer_policy") {
            self.skia_renderer_policy = policy.as_bool();
            applied += 1;
        }
        applied
    }
}
