//! ProfileSecurity — طبقة بروفايل المتصفح على نمط
//! طبقة `browser/safe_browsing/` وخدمات الأمان في
//! Brave: تملك وحدات `onyx-rust-security` المترجمة
//! وتغذّيها بأحداث متصفح حقيقية (إنشاء بروفايل، ربط
//! صفحة إعدادات Safe Browsing، فحص رابط عند التنقّل،
//! صفحة بينية أمنية، تحميل سكربت بـsafe builtins).
//! قبل هذه الموجة كانت وحدات
//! `brave_radio_button_group_safe_browsing_preference`
//! و`brave_safe_browsing_api_handler` و
//! `interstitial_common_css` و`safe_builtins_helpers`
//! جزرًا مترجمة بلا مستدعٍ تشغيلي (خريطة Graphify
//! 2026-12-21)؛ هنا كل واحدة مملوكة ومستعملة في مسار
//! حدث، لا إعادة تصدير.
//!
//! حدود صريحة لا تُخفى:
//! - لا خادم Brave ولا SafetyNet فعلي ولا مفتاح API:
//!   عميل الفحص هنا محلي رافض للشبكة، يرجع خطأ صريحًا
//!   لمعالج Safe Browsing المترجم فتخرج النتيجة
//!   [`SafeBrowsingVerdict::UnavailableNeedsOwnService`]
//!   — لا «آمن» مدّعى ولا طلب يخرج. قيام خدمة فحص
//!   مقابلنا هو ما يحوّل هذا الحد إلى فحص حقيقي.
//! - وحدة تفضيل أزرار الراديو أصلها Android Java؛
//!   قرارها المترجم (إخفاء الحماية المحسّنة ووضع وصف
//!   عدم الحماية) يُستهلك هنا لحالة صف إعدادات سطح
//!   المكتب، ونص الوصف المحلّي يصل من المضيف كما
//!   مورد النص في الأصل، فلا نص Brave يُخترع.
//! - `client_side_detection_service_factory_browsertest`
//!   ملف اختبار متصفح (`testonly = true` في الأصل):
//!   لا يُوصَل بالإنتاج لأجل الرقم. توقّعه البنيوي —
//!   لا مصنع ولا خدمة كشف من جهة العميل في Brave —
//!   موثق هنا ويظهر في نتيجة التنقّل كغياب صريح،
//!   واستعماله الفعلي في اختبارات هذا الملف فقط
//!   (`#[cfg(test)]`) كما بنيته الأصلية.
//! - `generate_root_cert_list` أداة بناء تولّد قائمة
//!   جذور وقت البناء، لا خدمة بروفايل: لا تدخل مسار
//!   قرار ثقة TLS في الإنتاج. استعمالها الصحيح هنا
//!   فحص توليد محلي عند الطلب الصريح
//!   ([`ProfileSecurity::verify_root_cert_list_generation`])
//!   على مداخل يمررها المنادي، بلا كتابة ملف وبلا
//!   ادعاء أن نتيجتها تُستعمل في التحقق من الشهادات؛
//!   مخزن جذور Chromium هو صاحب ذلك القرار عند الربط.
//! - تنفيذ JS/V8 نفسه حد مضيف: قرارات safe builtins
//!   المترجمة تُستهلك بنتائج سياق يسلّمها المضيف،
//!   فلا ادعاء تشغيل سكربت هنا.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use onyx_rust_security::bounds::{
    Activity, BuildConfig, CommonStatusCodes, EnhancedProtectionButton, Log, LookupResult,
    NoProtectionButton, Observer, PreferenceViewHolder, SafetyNetClient, SafetyNetError, UrlUtil,
    ViewVisibility,
};
use onyx_rust_security::brave_radio_button_group_safe_browsing_preference::{
    BraveRadioButtonGroupSafeBrowsingPreference, ENHANCED_PROTECTION_VIEW_ID,
    NO_PROTECTION_SUMMARY_STRING_RESOURCE, NO_PROTECTION_VIEW_ID,
};
use onyx_rust_security::brave_safe_browsing_api_handler::{
    BraveSafeBrowsingApiHandler, BraveSafeBrowsingApiHandlerDelegate, MissingObserverError,
    SAFE_BROWSING_INIT_INTERVAL_MS, TAG as SAFE_BROWSING_HANDLER_TAG,
};
use onyx_rust_security::brave_safe_browsing_utils::safe_browsing_java_threat_type;
use onyx_rust_security::generate_root_cert_list::{
    merge as merge_root_cert_list, render as render_root_cert_list, MAIN_REQUIRED_ARGS,
    MAX_HISTOGRAM_ID, ROOT_CERT_LIST_GENERATED_TARGET, ROOT_CERT_LIST_INPUTS,
    ROOT_CERT_LIST_OUTPUT, ROOT_CERT_LIST_SCRIPT,
};
use onyx_rust_security::interstitial_common_css::INTERSTITIAL_COMMON_CSS;
use onyx_rust_security::safe_builtins_helpers::{
    create_exception_string, load_script_decision, load_script_with_safe_builtins,
    run_script_decision, safe_call_decision, wrap_source, LoadScriptBoundary, LoadScriptDecision,
    RunScriptDecision, SafeCallDecision, BAD_SOURCE_MESSAGE, SAFE_CALL_ARG_ORDER,
};

// ملف اختبار متصفح في الأصل: استيراده واستعماله في
// الاختبارات فقط، لا في مسار إنتاج (انظر رأس الملف).
#[cfg(test)]
use onyx_rust_security::client_side_detection_service_factory_browsertest::{
    no_factory_or_service, ClientSideDetectionServiceFactory, Profile as BrowsertestProfile,
    BROWSER_TESTS_DEPS, BROWSER_TESTS_SOURCES, BROWSER_TESTS_TESTONLY,
};

/// مدخلات حد الربط لخدمة أمان البروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSecurityConfig {
    /// نص وصف «عدم الحماية» المحلّي كما يحلّه المضيف
    /// من مورد `brave_safe_browsing_no_protection_summary`؛
    /// فارغ حتى يمرره المضيف، فلا نص مخترع.
    pub no_protection_summary: String,
    /// اختيار المستخدم الابتدائي في إعدادات Safe
    /// Browsing كما يقرأه المضيف من prefs البروفايل.
    pub initial_choice: SafeBrowsingChoice,
}

impl Default for ProfileSecurityConfig {
    fn default() -> Self {
        Self {
            no_protection_summary: String::new(),
            initial_choice: SafeBrowsingChoice::StandardProtection,
        }
    }
}

/// اختيار Safe Browsing المعروض للمستخدم؛ الحماية
/// المحسّنة مخفية بقرار وحدة التفضيل المترجمة كما
/// Brave، فليست اختيارًا هنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafeBrowsingChoice {
    StandardProtection,
    NoProtection,
}

/// حالة صف إعدادات Safe Browsing بعد ربط وحدة
/// التفضيل المترجمة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeBrowsingSettingsRowState {
    /// هل نادى الربط تنفيذ الأب أولًا كما الأصل.
    pub super_bound: bool,
    /// الحماية المحسّنة مخفية (`View.GONE`) بقرار
    /// الوحدة المترجمة.
    pub enhanced_protection_visible: bool,
    /// وصف زر عدم الحماية بعد الربط.
    pub no_protection_description: Option<String>,
    pub enhanced_protection_view_id: &'static str,
    pub no_protection_view_id: &'static str,
    pub no_protection_summary_resource: &'static str,
    pub choice: SafeBrowsingChoice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SettingsRowShared {
    super_bound: bool,
    enhanced_protection_visible: bool,
    no_protection_description: Option<String>,
}

impl Default for SettingsRowShared {
    fn default() -> Self {
        Self {
            super_bound: false,
            enhanced_protection_visible: true,
            no_protection_description: None,
        }
    }
}

struct ShellEnhancedProtectionButton {
    shared: Rc<RefCell<SettingsRowShared>>,
}

impl EnhancedProtectionButton for ShellEnhancedProtectionButton {
    fn set_visibility(&self, visibility: ViewVisibility) {
        self.shared.borrow_mut().enhanced_protection_visible = visibility != ViewVisibility::Gone;
    }
}

struct ShellNoProtectionButton {
    shared: Rc<RefCell<SettingsRowShared>>,
}

impl NoProtectionButton for ShellNoProtectionButton {
    fn set_description_text(&self, text: &str) {
        self.shared.borrow_mut().no_protection_description = Some(text.to_string());
    }
}

/// حامل عرض صف الإعدادات بحد `PreferenceViewHolder`
/// المترجم، على حالة سطح مكتب محلية.
struct ShellPreferenceViewHolder {
    enhanced: ShellEnhancedProtectionButton,
    no_protection: ShellNoProtectionButton,
}

impl PreferenceViewHolder for ShellPreferenceViewHolder {
    fn find_enhanced_protection(&self) -> Option<&dyn EnhancedProtectionButton> {
        Some(&self.enhanced)
    }
    fn find_no_protection(&self) -> Option<&dyn NoProtectionButton> {
        Some(&self.no_protection)
    }
}

/// حالة عميل الفحص المحلي الرافض للشبكة.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LocalSafetyNetState {
    pub init_calls: usize,
    pub shutdown_calls: usize,
    pub lookup_attempts: usize,
    /// أنواع التهديد في آخر محاولة كما حوّلها
    /// المعالج المترجم.
    pub last_threat_types: Vec<i32>,
    /// هل وصل مفتاح API أصلًا؛ يجب أن يبقى `false`
    /// دائمًا في هذه الطبقة.
    pub api_key_present: bool,
}

/// حد `SafetyNetClient` محليًا: لا شبكة ولا مفتاح
/// ولا خدمة Brave/GMS؛ كل فحص يفشل صراحة فيحوّله
/// المعالج المترجم إلى رد فشل، وتقرأه طبقة
/// البروفايل «غير متاح» لا «آمن».
struct LocalOnlySafetyNetClient {
    state: Rc<RefCell<LocalSafetyNetState>>,
}

impl SafetyNetClient for LocalOnlySafetyNetClient {
    fn lookup_uri(
        &self,
        _uri: &str,
        api_key: Option<&str>,
        threat_types: &[i32],
    ) -> Result<Vec<i32>, SafetyNetError> {
        let mut state = self.state.borrow_mut();
        state.lookup_attempts += 1;
        state.last_threat_types = threat_types.to_vec();
        state.api_key_present = api_key.is_some();
        Err(SafetyNetError::Other {
            message: Some(
                "own safe browsing service is not available; no network request was made"
                    .to_string(),
            ),
        })
    }
    fn init_safe_browsing(&self) {
        self.state.borrow_mut().init_calls += 1;
    }
    fn shutdown_safe_browsing(&self) {
        self.state.borrow_mut().shutdown_calls += 1;
    }
}

/// حد `URLUtil` بفحص scheme الرابط فقط، كما يستعمله
/// حارس المعالج المترجم.
struct ShellUrlUtil;

impl UrlUtil for ShellUrlUtil {
    fn is_https_url(&self, uri: &str) -> bool {
        has_scheme(uri, "https")
    }
    fn is_http_url(&self, uri: &str) -> bool {
        has_scheme(uri, "http")
    }
}

fn has_scheme(uri: &str, scheme: &str) -> bool {
    uri.split_once("://")
        .is_some_and(|(actual, _)| actual.eq_ignore_ascii_case(scheme))
}

/// سجل محلي بحد `Log` المترجم.
struct ShellLog {
    entries: Rc<RefCell<Vec<(String, String)>>>,
}

impl Log for ShellLog {
    fn d(&self, tag: &str, message: &str) {
        self.entries
            .borrow_mut()
            .push((tag.to_string(), message.to_string()));
    }
}

/// حد `CommonStatusCodes`؛ لا يصله مسارنا لأن عميلنا
/// المحلي لا يرجع `ApiException` أصلًا، ويبقى
/// تنفيذًا صريحًا للحد لا قيمة GMS مخترعة.
struct ShellCommonStatusCodes;

impl CommonStatusCodes for ShellCommonStatusCodes {
    fn get_status_code_string(&self, status_code: i32) -> String {
        format!("status {status_code}")
    }
}

/// حالة مفوَّض المعالج المشتركة مع طبقة البروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DelegateShared {
    enabled: bool,
    turned_off_by_handler: bool,
    shown_errors: Vec<String>,
    activity_requests: usize,
}

/// مفوَّض `BraveSafeBrowsingApiHandlerDelegate`
/// المترجم على حالة البروفايل: التفعيل من اختيار
/// المستخدم، وأخطاء الخدمة تُحفظ للعرض بدل ابتلاعها.
struct ShellSafeBrowsingDelegate {
    shared: Rc<RefCell<DelegateShared>>,
}

impl BraveSafeBrowsingApiHandlerDelegate for ShellSafeBrowsingDelegate {
    fn turn_safe_browsing_off(&self) {
        let mut shared = self.shared.borrow_mut();
        shared.enabled = false;
        shared.turned_off_by_handler = true;
    }
    fn is_safe_browsing_enabled(&self) -> bool {
        self.shared.borrow().enabled
    }
    fn maybe_show_safe_browsing_error(&self, error: &str) {
        self.shared
            .borrow_mut()
            .shown_errors
            .push(error.to_string());
    }
    fn get_activity(&self) -> Activity {
        self.shared.borrow_mut().activity_requests += 1;
        Activity
    }
}

/// رد فحص رابط واحد كما سلّمه المعالج المترجم
/// لمراقبه.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlCheckDone {
    pub callback_id: i64,
    pub result: LookupResult,
    pub threat_type: i32,
    pub threat_attributes: Vec<i32>,
    pub response_status: i32,
    pub check_delta: i64,
}

struct ShellUrlCheckObserver {
    checks: Rc<RefCell<Vec<UrlCheckDone>>>,
}

impl Observer for ShellUrlCheckObserver {
    fn on_url_check_done(
        &self,
        callback_id: i64,
        result: LookupResult,
        threat_type: i32,
        threat_attributes: &[i32],
        response_status: i32,
        check_delta: i64,
    ) {
        self.checks.borrow_mut().push(UrlCheckDone {
            callback_id,
            result,
            threat_type,
            threat_attributes: threat_attributes.to_vec(),
            response_status,
            check_delta,
        });
    }
}

/// حكم فحص رابط عند التنقّل كما تقرأه طبقة
/// البروفايل؛ لا حكم «آمن» بلا خدمة فحص حقيقية.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafeBrowsingVerdict {
    /// الخدمة لم تُبدأ لهذا البروفايل بعد.
    NotStarted,
    /// أطفأ المستخدم الحماية باختياره، فحارس
    /// المعالج المترجم ردّ بلا فحص.
    DisabledByUser,
    /// الرابط ليس http/https فلا فحص كما حارس
    /// المعالج المترجم.
    NotHttpOrHttps,
    /// الفحص مطلوب ومفعّل لكن خدمتنا المقابلة لم
    /// تقم؛ لا شبكة خرجت ولا أمان مدّعى.
    UnavailableNeedsOwnService,
    /// خدمة فحص حقيقية أبلغت تهديدًا (لا يحدث مع
    /// العميل المحلي الحالي، ويبقى الحكم جاهزًا
    /// لربط خدمتنا).
    ThreatDetected { threat_type: i32 },
    /// خدمة فحص حقيقية أبلغت غياب تهديد (نفس حد
    /// الحكم السابق).
    NoThreatReported,
}

/// نتيجة حدث تنقّل واحد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeBrowsingCheckOutcome {
    pub verdict: SafeBrowsingVerdict,
    pub choice: SafeBrowsingChoice,
    /// رد المعالج المترجم لمراقبه إن وصل.
    pub observer_reply: Option<UrlCheckDone>,
    /// محاولات الفحص المحلية حتى الآن؛ كلها بلا
    /// شبكة وبلا مفتاح.
    pub local_lookup_attempts: usize,
    pub api_key_present: bool,
    /// كشف التصيد من جهة العميل غائب بنيويًا كما
    /// يوثق اختبار المتصفح في الأصل (لا مصنع ولا
    /// خدمة)، فلا حماية مدّعاة منه.
    pub client_side_detection_available: bool,
    /// خطأ غياب مراقب من المعالج إن وقع؛ مراقبنا
    /// مثبّت دائمًا فغيابه عيب ربط يُبلَّغ لا يُبتلع.
    pub missing_observer_error: Option<String>,
}

/// نتيجة إنشاء البروفايل/بدء الخدمة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityStartupOutcome {
    pub settings_row: SafeBrowsingSettingsRowState,
    /// فترة تهيئة Safe Browsing كما ثابت المعالج
    /// المترجم، لجدولة المضيف.
    pub init_interval_ms: i64,
    pub handler_tag: &'static str,
    pub local_safety_net: LocalSafetyNetState,
}

/// سطح صفحة بينية أمنية عند حجب تنقّل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityInterstitialOutcome {
    pub url: String,
    pub threat_type: i32,
    /// ورقة أنماط الصفحات البينية المترجمة حرفيًا،
    /// يركّبها المضيف فوق أنماط Chromium.
    pub common_css: &'static str,
}

/// نتيجة تحميل سكربت بـsafe builtins عند حد V8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeBuiltinsLoadOutcome {
    pub wrapped_source: String,
    pub decision: LoadScriptDecision,
    /// رسالة وحدة التحكم عند مصدر فاسد كما ثابت
    /// الوحدة المترجمة.
    pub console_error: Option<String>,
    /// ترتيب وسائط الاستدعاء الآمن عند نجاح التحميل.
    pub safe_call_arg_order: Option<[String; 4]>,
    pub safe_call_argc: Option<usize>,
}

/// حد تحميل safe builtins على حالة محلية: نتيجة
/// تشغيل المصدر المغلّف يسلّمها مضيف V8، والأفعال
/// (رسالة تحكم/استدعاء آمن) تُسجَّل هنا.
struct ShellLoadScriptBoundary {
    run_outcome: (bool, bool),
    wrapped_sources: RefCell<Vec<String>>,
    console_errors: RefCell<Vec<String>>,
    safe_calls: RefCell<Vec<([String; 4], usize)>>,
}

impl LoadScriptBoundary for ShellLoadScriptBoundary {
    fn run_wrapped_source(&self, wrapped_source: &str) -> (bool, bool) {
        self.wrapped_sources
            .borrow_mut()
            .push(wrapped_source.to_string());
        self.run_outcome
    }
    fn add_console_error(&self, message: &str) {
        self.console_errors.borrow_mut().push(message.to_string());
    }
    fn safe_call(&self, arg_order: [&str; 4], argc: usize) {
        self.safe_calls
            .borrow_mut()
            .push((arg_order.map(str::to_string), argc));
    }
}

/// نتيجة تشغيل سكربت واستدعائه الآمن عند حد V8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeBuiltinsRunOutcome {
    pub run_decision: RunScriptDecision,
    pub safe_call_decision: SafeCallDecision,
    /// نص الاستثناء بصيغة الوحدة المترجمة عند فشل
    /// التجميع/التشغيل.
    pub exception_string: Option<String>,
}

/// معلومات أداة توليد قائمة الجذور وقت البناء،
/// للتشخيص فقط لا لمسار إنتاج.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootCertListToolInfo {
    pub generated_target: &'static str,
    pub script: &'static str,
    pub inputs: [&'static str; 3],
    pub output: &'static str,
    pub main_required_args: [&'static str; 5],
}

/// نتيجة فحص توليد قائمة جذور محلي عند الطلب.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootCertListVerification {
    pub entries: usize,
    pub rendered_len: usize,
    /// كل معرّفات histogram داخل حد الأداة المترجمة.
    pub histogram_ids_in_range: bool,
    /// النص المولّد نفسه ليراجعه المنادي؛ لا يُكتب
    /// ملفًا ولا يدخل قرار ثقة.
    pub rendered: String,
}

/// خدمة أمان لبروفايل واحد: تملك معالج Safe
/// Browsing ووحدة تفضيل الإعدادات المترجمتين،
/// وتستقبل أحداث المتصفح من `LinkedCrates`/المضيف.
/// مبنية على `Rc` كما حدودها المترجمة، فتعيش على
/// خيط الواجهة (انظر [`with_service`]) أو مملوكة
/// مباشرة في حالة البروفايل.
pub struct ProfileSecurity {
    config: ProfileSecurityConfig,
    preference: BraveRadioButtonGroupSafeBrowsingPreference,
    settings_row_shared: Rc<RefCell<SettingsRowShared>>,
    handler: BraveSafeBrowsingApiHandler,
    delegate_shared: Rc<RefCell<DelegateShared>>,
    safety_net_state: Rc<RefCell<LocalSafetyNetState>>,
    url_checks: Rc<RefCell<Vec<UrlCheckDone>>>,
    log_entries: Rc<RefCell<Vec<(String, String)>>>,
    started: bool,
    next_callback_id: i64,
}

impl std::fmt::Debug for ProfileSecurity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileSecurity")
            .field("choice", &self.safe_browsing_choice())
            .field("started", &self.started)
            .field("url_checks", &self.url_checks.borrow().len())
            .finish_non_exhaustive()
    }
}

impl Default for ProfileSecurity {
    fn default() -> Self {
        Self::new(ProfileSecurityConfig::default())
    }
}

impl ProfileSecurity {
    pub fn new(config: ProfileSecurityConfig) -> Self {
        let settings_row_shared = Rc::new(RefCell::new(SettingsRowShared::default()));
        let super_shared = Rc::clone(&settings_row_shared);
        let preference = BraveRadioButtonGroupSafeBrowsingPreference::new(
            config.no_protection_summary.clone(),
            Box::new(move |_holder| {
                super_shared.borrow_mut().super_bound = true;
            }),
        );

        let delegate_shared = Rc::new(RefCell::new(DelegateShared {
            enabled: config.initial_choice == SafeBrowsingChoice::StandardProtection,
            turned_off_by_handler: false,
            shown_errors: Vec::new(),
            activity_requests: 0,
        }));
        let safety_net_state = Rc::new(RefCell::new(LocalSafetyNetState::default()));
        let url_checks = Rc::new(RefCell::new(Vec::new()));
        let log_entries = Rc::new(RefCell::new(Vec::new()));
        let mut handler = BraveSafeBrowsingApiHandler::new(
            Box::new(LocalOnlySafetyNetClient {
                state: Rc::clone(&safety_net_state),
            }),
            Box::new(ShellUrlUtil),
            Box::new(ShellLog {
                entries: Rc::clone(&log_entries),
            }),
            Box::new(ShellCommonStatusCodes),
            BuildConfig {
                enable_asserts: cfg!(debug_assertions),
            },
        );
        // لا مفتاح API أبدًا في هذه الطبقة: المفوَّض
        // يثبَّت بمفتاح غائب صراحة كما حد الأصل.
        handler.set_delegate(
            None,
            Some(Box::new(ShellSafeBrowsingDelegate {
                shared: Rc::clone(&delegate_shared),
            })),
        );
        handler.set_observer(Some(Box::new(ShellUrlCheckObserver {
            checks: Rc::clone(&url_checks),
        })));

        ProfileSecurity {
            config,
            preference,
            settings_row_shared,
            handler,
            delegate_shared,
            safety_net_state,
            url_checks,
            log_entries,
            started: false,
            next_callback_id: 1,
        }
    }

    /// اختيار المستخدم الحالي؛ إطفاء المعالج نفسه
    /// للحماية (فرع غياب GMS في الأصل) ينعكس هنا
    /// عدمَ حماية بدل بقاء اختيار كاذب.
    pub fn safe_browsing_choice(&self) -> SafeBrowsingChoice {
        if self.delegate_shared.borrow().enabled {
            SafeBrowsingChoice::StandardProtection
        } else {
            SafeBrowsingChoice::NoProtection
        }
    }

    /// تبديل اختيار المستخدم من صفحة الإعدادات؛
    /// يصل مفوَّض المعالج المترجم فيحكم حارسه.
    pub fn set_safe_browsing_choice(&mut self, choice: SafeBrowsingChoice) {
        self.config.initial_choice = choice;
        let mut shared = self.delegate_shared.borrow_mut();
        shared.enabled = choice == SafeBrowsingChoice::StandardProtection;
        if shared.enabled {
            shared.turned_off_by_handler = false;
        }
    }

    /// ربط صف إعدادات Safe Browsing بوحدة التفضيل
    /// المترجمة على حامل سطح المكتب المحلي، وإرجاع
    /// حالته بعد الربط (حماية محسّنة مخفية ووصف عدم
    /// الحماية مضبوط كما Brave).
    pub fn bind_safe_browsing_settings_row(&self) -> SafeBrowsingSettingsRowState {
        let holder = ShellPreferenceViewHolder {
            enhanced: ShellEnhancedProtectionButton {
                shared: Rc::clone(&self.settings_row_shared),
            },
            no_protection: ShellNoProtectionButton {
                shared: Rc::clone(&self.settings_row_shared),
            },
        };
        self.preference.on_bind_view_holder(&holder);
        let shared = self.settings_row_shared.borrow();
        SafeBrowsingSettingsRowState {
            super_bound: shared.super_bound,
            enhanced_protection_visible: shared.enhanced_protection_visible,
            no_protection_description: shared.no_protection_description.clone(),
            enhanced_protection_view_id: ENHANCED_PROTECTION_VIEW_ID,
            no_protection_view_id: NO_PROTECTION_VIEW_ID,
            no_protection_summary_resource: NO_PROTECTION_SUMMARY_STRING_RESOURCE,
            choice: self.safe_browsing_choice(),
        }
    }

    /// إنشاء البروفايل: إعادة تثبيت المفوَّض بلا
    /// مفتاح (إغلاق سابق يصفّره في المعالج المترجم)،
    /// تهيئة المعالج، وربط صف الإعدادات. التهيئة
    /// محلية بلا شبكة كما حد عميلنا.
    pub fn on_profile_created(&mut self) -> SecurityStartupOutcome {
        self.handler.set_delegate(
            None,
            Some(Box::new(ShellSafeBrowsingDelegate {
                shared: Rc::clone(&self.delegate_shared),
            })),
        );
        self.handler.init_safe_browsing();
        self.started = true;
        SecurityStartupOutcome {
            settings_row: self.bind_safe_browsing_settings_row(),
            init_interval_ms: SAFE_BROWSING_INIT_INTERVAL_MS,
            handler_tag: SAFE_BROWSING_HANDLER_TAG,
            local_safety_net: self.safety_net_state.borrow().clone(),
        }
    }

    /// إغلاق البروفايل كما `shutdownSafeBrowsing`
    /// المترجمة؛ فحص بعده يرجع `NotStarted` صراحة.
    pub fn on_profile_shutdown(&mut self) {
        self.handler.shutdown_safe_browsing();
        self.started = false;
    }

    /// فحص رابط عند التنقّل بأنواع التهديد الافتراضية
    /// من ثوابت الوحدة المترجمة، ومعرّف رد متسلسل.
    pub fn on_navigation(&mut self, url: &str) -> SafeBrowsingCheckOutcome {
        let callback_id = self.next_callback_id;
        self.next_callback_id += 1;
        self.on_navigation_url_check(
            callback_id,
            url,
            &[
                safe_browsing_java_threat_type::SOCIAL_ENGINEERING,
                safe_browsing_java_threat_type::UNWANTED_SOFTWARE,
                safe_browsing_java_threat_type::POTENTIALLY_HARMFUL_APPLICATION,
                safe_browsing_java_threat_type::BILLING,
            ],
        )
    }

    /// فحص رابط بأنواع تهديد ومعرّف رد يمررهما
    /// المضيف، عبر معالج Safe Browsing المترجم
    /// نفسه: حارسه وتحويلاته ورد مراقبه، وعميلنا
    /// المحلي الرافض للشبكة خلفه.
    pub fn on_navigation_url_check(
        &mut self,
        callback_id: i64,
        url: &str,
        threat_types: &[i32],
    ) -> SafeBrowsingCheckOutcome {
        let choice = self.safe_browsing_choice();
        if !self.started {
            return SafeBrowsingCheckOutcome {
                verdict: SafeBrowsingVerdict::NotStarted,
                choice,
                observer_reply: None,
                local_lookup_attempts: self.safety_net_state.borrow().lookup_attempts,
                api_key_present: self.safety_net_state.borrow().api_key_present,
                client_side_detection_available: false,
                missing_observer_error: None,
            };
        }
        let checks_before = self.url_checks.borrow().len();
        let lookup: Result<(), MissingObserverError> =
            self.handler
                .start_uri_lookup(callback_id, url, threat_types, 0);
        let observer_reply = {
            let checks = self.url_checks.borrow();
            if checks.len() > checks_before {
                checks.last().cloned()
            } else {
                None
            }
        };
        let verdict = if choice == SafeBrowsingChoice::NoProtection {
            SafeBrowsingVerdict::DisabledByUser
        } else if !has_scheme(url, "https") && !has_scheme(url, "http") {
            SafeBrowsingVerdict::NotHttpOrHttps
        } else {
            match &observer_reply {
                Some(reply)
                    if reply.result == LookupResult::Success
                        && reply.threat_type != safe_browsing_java_threat_type::NO_THREAT =>
                {
                    SafeBrowsingVerdict::ThreatDetected {
                        threat_type: reply.threat_type,
                    }
                }
                Some(reply) if reply.result == LookupResult::Success => {
                    SafeBrowsingVerdict::NoThreatReported
                }
                _ => SafeBrowsingVerdict::UnavailableNeedsOwnService,
            }
        };
        let safety_net = self.safety_net_state.borrow();
        SafeBrowsingCheckOutcome {
            verdict,
            choice,
            observer_reply,
            local_lookup_attempts: safety_net.lookup_attempts,
            api_key_present: safety_net.api_key_present,
            client_side_detection_available: false,
            missing_observer_error: lookup.err().map(|error| error.to_string()),
        }
    }

    /// ردود فحص الروابط كما وصلت مراقب المعالج
    /// المترجم، بترتيبها.
    pub fn url_checks(&self) -> Vec<UrlCheckDone> {
        self.url_checks.borrow().clone()
    }

    /// أخطاء خدمة الفحص التي طلب المعالج عرضها عبر
    /// المفوَّض، ليعرضها المضيف بدل ابتلاعها.
    pub fn shown_service_errors(&self) -> Vec<String> {
        self.delegate_shared.borrow().shown_errors.clone()
    }

    /// حالة عميل الفحص المحلي (محاولات بلا شبكة
    /// وبلا مفتاح).
    pub fn local_safety_net_state(&self) -> LocalSafetyNetState {
        self.safety_net_state.borrow().clone()
    }

    /// سجل المعالج المحلي بوسومه.
    pub fn log_entries(&self) -> Vec<(String, String)> {
        self.log_entries.borrow().clone()
    }

    /// ورقة أنماط الصفحات البينية الأمنية المترجمة
    /// حرفيًا، ليركّبها المضيف عند حجب تنقّل.
    pub fn interstitial_common_css(&self) -> &'static str {
        INTERSTITIAL_COMMON_CSS
    }

    /// حدث صفحة بينية أمنية لتنقّل محجوب: الرابط
    /// ونوع التهديد وورقة الأنماط المترجمة. منطق
    /// الحجب/التجاوز نفسه عند Chromium والمضيف، فلا
    /// ادعاء قرار هنا.
    pub fn on_security_interstitial(
        &self,
        url: &str,
        threat_type: i32,
    ) -> SecurityInterstitialOutcome {
        SecurityInterstitialOutcome {
            url: url.to_string(),
            threat_type,
            common_css: INTERSTITIAL_COMMON_CSS,
        }
    }

    /// تغليف مصدر سكربت بقرار safe builtins المترجم
    /// قبل تسليمه مضيف V8.
    pub fn wrap_safe_builtins_source(&self, script: &str) -> String {
        wrap_source(script)
    }

    /// تحميل سكربت بـsafe builtins: تغليف وتشغيل
    /// وقرار مصدر فاسد/استدعاء آمن بدالة الوحدة
    /// المترجمة نفسها، ونتيجة التشغيل (`IsEmpty` و
    /// `IsUndefined`) يسلّمها مضيف V8.
    pub fn on_load_script_with_safe_builtins(
        &self,
        script: &str,
        func_is_empty: bool,
        func_is_undefined: bool,
    ) -> SafeBuiltinsLoadOutcome {
        let boundary = ShellLoadScriptBoundary {
            run_outcome: (func_is_empty, func_is_undefined),
            wrapped_sources: RefCell::new(Vec::new()),
            console_errors: RefCell::new(Vec::new()),
            safe_calls: RefCell::new(Vec::new()),
        };
        load_script_with_safe_builtins(&boundary, script);
        let decision = load_script_decision(func_is_empty, func_is_undefined);
        let wrapped_source = boundary
            .wrapped_sources
            .borrow()
            .first()
            .cloned()
            .unwrap_or_else(|| wrap_source(script));
        let console_error = boundary.console_errors.borrow().first().cloned();
        debug_assert_eq!(
            console_error.as_deref(),
            match decision {
                LoadScriptDecision::BadSource => Some(BAD_SOURCE_MESSAGE),
                LoadScriptDecision::SafeCall => None,
            }
        );
        let safe_call = boundary.safe_calls.borrow().first().cloned();
        SafeBuiltinsLoadOutcome {
            wrapped_source,
            decision,
            console_error,
            safe_call_argc: safe_call.as_ref().map(|(_, argc)| *argc),
            safe_call_arg_order: safe_call.map(|(order, _)| order),
        }
    }

    /// نتيجة تجميع/تشغيل سكربت واستدعائه الآمن عند
    /// حد V8، بقرارات الوحدة المترجمة ونص استثنائها.
    pub fn on_safe_builtins_run_result(
        &self,
        compiled: bool,
        ran: bool,
        has_web_frame: bool,
        exception_resource_name: Option<&str>,
        exception_message: Option<&str>,
        exception_line_number: Option<i32>,
    ) -> SafeBuiltinsRunOutcome {
        let run_decision = run_script_decision(compiled, ran);
        let exception_string = match run_decision {
            RunScriptDecision::ReturnResult => None,
            _ => Some(create_exception_string(
                true,
                exception_resource_name,
                exception_message,
                exception_line_number,
            )),
        };
        SafeBuiltinsRunOutcome {
            run_decision,
            safe_call_decision: safe_call_decision(has_web_frame),
            exception_string,
        }
    }

    /// ترتيب وسائط الاستدعاء الآمن كما ثابت الوحدة
    /// المترجمة، لمطابقة مضيف V8.
    pub fn safe_call_arg_order(&self) -> [&'static str; 4] {
        SAFE_CALL_ARG_ORDER
    }

    /// معلومات أداة توليد قائمة الجذور وقت البناء،
    /// للتشخيص ومراجعة الربط فقط.
    pub fn root_cert_list_tool_info(&self) -> RootCertListToolInfo {
        RootCertListToolInfo {
            generated_target: ROOT_CERT_LIST_GENERATED_TARGET,
            script: ROOT_CERT_LIST_SCRIPT,
            inputs: ROOT_CERT_LIST_INPUTS,
            output: ROOT_CERT_LIST_OUTPUT,
            main_required_args: MAIN_REQUIRED_ARGS,
        }
    }

    /// فحص توليد قائمة جذور محلي عند الطلب الصريح:
    /// دمج ورسم بدالتي الأداة المترجمة على مداخل
    /// المنادي، بلا كتابة ملف وبلا استعمال النتيجة
    /// في قرار ثقة TLS (أداة بناء لا خدمة بروفايل،
    /// انظر رأس الملف).
    pub fn verify_root_cert_list_generation(
        &self,
        root_stores_json: &str,
        chrome_root_store_textproto: &str,
        chrome_root_store_certs_pem: &str,
    ) -> Result<RootCertListVerification, String> {
        let merged: BTreeMap<String, i64> = merge_root_cert_list(
            root_stores_json,
            chrome_root_store_textproto,
            chrome_root_store_certs_pem,
        )?;
        let rendered = render_root_cert_list(&merged)?;
        Ok(RootCertListVerification {
            entries: merged.len(),
            rendered_len: rendered.len(),
            histogram_ids_in_range: merged.values().all(|id| *id <= MAX_HISTOGRAM_ID),
            rendered,
        })
    }
}

thread_local! {
    /// خدمة أمان البروفايل على خيط الواجهة: حدودها
    /// المترجمة `Rc` كما profile_misc_metrics، فلا
    /// تدخل حالة `Send` عامة.
    static SERVICE: RefCell<ProfileSecurity> = RefCell::new(ProfileSecurity::default());
}

/// وصول خدمة أمان خيط الواجهة من `LinkedCrates`/
/// المضيف.
pub fn with_service<R>(f: impl FnOnce(&mut ProfileSecurity) -> R) -> R {
    SERVICE.with(|service| f(&mut service.borrow_mut()))
}

/// تهيئة خدمة خيط الواجهة بمداخل المضيف الحقيقية
/// (نص وصف عدم الحماية المحلّي واختيار المستخدم)
/// قبل أحداث البروفايل؛ تستبدل الخدمة الافتراضية
/// كاملة فلا حالة قديمة تتسرب.
pub fn configure_service(config: ProfileSecurityConfig) {
    SERVICE.with(|service| *service.borrow_mut() = ProfileSecurity::new(config));
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileSecurity;

// ------------------------------------------- حفظ دائم (موجة 9-B)

impl crate::profile_store::PersistedProfileService for ProfileSecurity {
    const SECTION: &'static str = "security";

    fn export_persisted_state(&self) -> serde_json::Value {
        // اختيار Safe Browsing وحالة المفوَّض وعدّادات
        // عميل الفحص المحلي وسجل الفحوصات/الأخطاء.
        // `started` وصف الإعدادات حالة جلسة/مشتقة،
        // و`api_key_present` لا يُصدَّر: لا مفتاح هنا أبدًا.
        let delegate = self.delegate_shared.borrow();
        let safety = self.safety_net_state.borrow();
        serde_json::json!({
            "choice": match self.safe_browsing_choice() {
                SafeBrowsingChoice::StandardProtection => "standard",
                SafeBrowsingChoice::NoProtection => "none",
            },
            "turned_off_by_handler": delegate.turned_off_by_handler,
            "shown_errors": delegate.shown_errors.iter().take(256).collect::<Vec<_>>(),
            "activity_requests": delegate.activity_requests,
            "safety_net": {
                "init_calls": safety.init_calls,
                "shutdown_calls": safety.shutdown_calls,
                "lookup_attempts": safety.lookup_attempts,
                "last_threat_types": safety.last_threat_types,
            },
            "url_checks": self.url_checks.borrow().iter().take(1024).map(|check| {
                serde_json::json!({
                    "callback_id": check.callback_id,
                    "result": match check.result {
                        LookupResult::Success => "success",
                        LookupResult::FailureApiCallTimeout => "failure_api_call_timeout",
                    },
                    "threat_type": check.threat_type,
                    "threat_attributes": check.threat_attributes,
                    "response_status": check.response_status,
                    "check_delta": check.check_delta,
                })
            }).collect::<Vec<_>>(),
            "log_entries": self.log_entries.borrow().iter().take(1024)
                .map(|(level, message)| serde_json::json!([level, message]))
                .collect::<Vec<_>>(),
            "next_callback_id": self.next_callback_id,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{
            state_array, state_bool, state_i64, state_str, state_string_list, state_u64,
        };
        let mut applied = 0;
        if let Some(choice) = state_str(state, "choice") {
            let choice = match choice {
                "standard" => Some(SafeBrowsingChoice::StandardProtection),
                "none" => Some(SafeBrowsingChoice::NoProtection),
                _ => None,
            };
            if let Some(choice) = choice {
                self.set_safe_browsing_choice(choice);
                applied += 1;
            }
        }
        {
            let mut delegate = self.delegate_shared.borrow_mut();
            if let Some(value) = state_bool(state, "turned_off_by_handler") {
                delegate.turned_off_by_handler = value;
                applied += 1;
            }
            if let Some(errors) = state_string_list(state, "shown_errors", 256) {
                applied += errors.len();
                delegate.shown_errors = errors;
            }
            if let Some(count) = state_u64(state, "activity_requests") {
                delegate.activity_requests = usize::try_from(count).unwrap_or(usize::MAX);
                applied += 1;
            }
        }
        if let Some(safety) = state.get("safety_net") {
            let mut target = self.safety_net_state.borrow_mut();
            if let Some(count) = state_u64(safety, "init_calls") {
                target.init_calls = usize::try_from(count).unwrap_or(usize::MAX);
                applied += 1;
            }
            if let Some(count) = state_u64(safety, "shutdown_calls") {
                target.shutdown_calls = usize::try_from(count).unwrap_or(usize::MAX);
                applied += 1;
            }
            if let Some(count) = state_u64(safety, "lookup_attempts") {
                target.lookup_attempts = usize::try_from(count).unwrap_or(usize::MAX);
                applied += 1;
            }
            if let Some(types) = state_array(safety, "last_threat_types") {
                target.last_threat_types = types
                    .iter()
                    .take(256)
                    .filter_map(serde_json::Value::as_i64)
                    .filter_map(|value| i32::try_from(value).ok())
                    .collect();
                applied += 1;
            }
            // لا مفتاح API يُقرأ من ملف أبدًا.
            target.api_key_present = false;
        }
        if let Some(checks) = state_array(state, "url_checks") {
            let mut restored = Vec::new();
            for check in checks.iter().take(1024) {
                let result = match state_str(check, "result") {
                    Some("success") => LookupResult::Success,
                    Some("failure_api_call_timeout") => LookupResult::FailureApiCallTimeout,
                    _ => continue,
                };
                let Some(callback_id) = state_i64(check, "callback_id") else {
                    continue;
                };
                restored.push(UrlCheckDone {
                    callback_id,
                    result,
                    threat_type: state_i64(check, "threat_type")
                        .and_then(|value| i32::try_from(value).ok())
                        .unwrap_or(0),
                    threat_attributes: state_array(check, "threat_attributes")
                        .map(|items| {
                            items
                                .iter()
                                .take(256)
                                .filter_map(serde_json::Value::as_i64)
                                .filter_map(|value| i32::try_from(value).ok())
                                .collect()
                        })
                        .unwrap_or_default(),
                    response_status: state_i64(check, "response_status")
                        .and_then(|value| i32::try_from(value).ok())
                        .unwrap_or(0),
                    check_delta: state_i64(check, "check_delta").unwrap_or(0),
                });
            }
            applied += restored.len();
            *self.url_checks.borrow_mut() = restored;
        }
        if let Some(entries) = state_array(state, "log_entries") {
            let restored: Vec<(String, String)> = entries
                .iter()
                .take(1024)
                .filter_map(|entry| {
                    let pair = entry.as_array()?;
                    let level = pair.first()?.as_str()?;
                    let message = pair.get(1)?.as_str()?;
                    if level.len() > 256 || message.len() > 8192 {
                        return None;
                    }
                    Some((level.to_string(), message.to_string()))
                })
                .collect();
            applied += restored.len();
            *self.log_entries.borrow_mut() = restored;
        }
        if let Some(next) = state_i64(state, "next_callback_id") {
            self.next_callback_id = next;
            applied += 1;
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started_service() -> ProfileSecurity {
        let mut service = ProfileSecurity::new(ProfileSecurityConfig {
            no_protection_summary: "no protection summary".to_string(),
            initial_choice: SafeBrowsingChoice::StandardProtection,
        });
        service.on_profile_created();
        service
    }

    #[test]
    fn startup_binds_preference_hiding_enhanced_protection() {
        let mut service = ProfileSecurity::new(ProfileSecurityConfig {
            no_protection_summary: "no protection summary".to_string(),
            initial_choice: SafeBrowsingChoice::StandardProtection,
        });
        let startup = service.on_profile_created();
        assert!(startup.settings_row.super_bound);
        assert!(!startup.settings_row.enhanced_protection_visible);
        assert_eq!(
            startup.settings_row.no_protection_description.as_deref(),
            Some("no protection summary")
        );
        assert_eq!(
            startup.settings_row.enhanced_protection_view_id,
            "enhanced_protection"
        );
        assert_eq!(startup.settings_row.no_protection_view_id, "no_protection");
        assert_eq!(
            startup.settings_row.no_protection_summary_resource,
            "brave_safe_browsing_no_protection_summary"
        );
        assert_eq!(startup.init_interval_ms, 30000);
        assert_eq!(startup.handler_tag, "BraveSBApiHandler");
        assert_eq!(startup.local_safety_net.init_calls, 1);
        assert!(!startup.local_safety_net.api_key_present);
    }

    #[test]
    fn navigation_check_is_unavailable_without_own_service_never_safe() {
        let mut service = started_service();
        let outcome = service.on_navigation("https://example.com/page");
        assert_eq!(
            outcome.verdict,
            SafeBrowsingVerdict::UnavailableNeedsOwnService
        );
        assert_eq!(outcome.local_lookup_attempts, 1);
        assert!(!outcome.api_key_present);
        assert!(!outcome.client_side_detection_available);
        assert_eq!(outcome.missing_observer_error, None);
        let reply = outcome.observer_reply.expect("handler must reply");
        assert_eq!(reply.result, LookupResult::FailureApiCallTimeout);
        assert_eq!(reply.threat_type, safe_browsing_java_threat_type::NO_THREAT);
        // أنواع التهديد حُوّلت بمعالج الوحدة المترجمة
        // قبل وصول العميل المحلي.
        assert_eq!(
            service.local_safety_net_state().last_threat_types,
            vec![5, 3, 4, 15]
        );
        // خطأ الخدمة وصل المفوَّض للعرض بدل ابتلاعه.
        assert!(service
            .shown_service_errors()
            .iter()
            .any(|error| error.contains("no network request was made")));
        assert_eq!(service.url_checks().len(), 1);
    }

    #[test]
    fn disabled_choice_and_non_http_skip_lookup_through_handler_guard() {
        let mut service = started_service();
        service.set_safe_browsing_choice(SafeBrowsingChoice::NoProtection);
        let disabled = service.on_navigation("https://example.com/");
        assert_eq!(disabled.verdict, SafeBrowsingVerdict::DisabledByUser);
        assert_eq!(disabled.local_lookup_attempts, 0);
        assert!(disabled.observer_reply.is_some());

        service.set_safe_browsing_choice(SafeBrowsingChoice::StandardProtection);
        let local_page = service.on_navigation("onyx://settings/security");
        assert_eq!(local_page.verdict, SafeBrowsingVerdict::NotHttpOrHttps);
        assert_eq!(local_page.local_lookup_attempts, 0);

        service.on_profile_shutdown();
        let after_shutdown = service.on_navigation("https://example.com/");
        assert_eq!(after_shutdown.verdict, SafeBrowsingVerdict::NotStarted);
        assert_eq!(service.local_safety_net_state().shutdown_calls, 1);
    }

    #[test]
    fn interstitial_css_and_safe_builtins_decisions() {
        let service = started_service();
        let interstitial = service.on_security_interstitial(
            "https://bad.example/",
            safe_browsing_java_threat_type::SOCIAL_ENGINEERING,
        );
        assert!(interstitial
            .common_css
            .contains("--primary-color: #4a46e0;"));
        assert_eq!(service.interstitial_common_css(), interstitial.common_css);

        let loaded = service.on_load_script_with_safe_builtins("return 1", false, false);
        assert_eq!(loaded.decision, LoadScriptDecision::SafeCall);
        assert_eq!(
            loaded.wrapped_source,
            "(function($, $Object, $Function, $Array) {'use strict'; return return 1\n;})"
        );
        assert_eq!(
            loaded.safe_call_arg_order,
            Some(["$", "Object", "Function", "Array"].map(str::to_string))
        );
        assert_eq!(loaded.safe_call_argc, Some(4));
        assert_eq!(loaded.console_error, None);
        assert_eq!(
            service.safe_call_arg_order(),
            ["$", "Object", "Function", "Array"]
        );
        assert_eq!(
            service.wrap_safe_builtins_source("x"),
            "(function($, $Object, $Function, $Array) {'use strict'; return x\n;})"
        );

        let bad = service.on_load_script_with_safe_builtins("x", false, true);
        assert_eq!(bad.decision, LoadScriptDecision::BadSource);
        assert_eq!(bad.console_error.as_deref(), Some("Bad source"));
        assert_eq!(bad.safe_call_arg_order, None);

        let failed = service.on_safe_builtins_run_result(
            false,
            false,
            false,
            Some("a.js"),
            Some("boom"),
            Some(42),
        );
        assert_eq!(
            failed.run_decision,
            RunScriptDecision::CompileFailedLogAndUndefined
        );
        assert_eq!(failed.safe_call_decision, SafeCallDecision::EmptyMaybeLocal);
        assert_eq!(failed.exception_string.as_deref(), Some("a.js:42: boom"));
        let ok = service.on_safe_builtins_run_result(true, true, true, None, None, None);
        assert_eq!(ok.run_decision, RunScriptDecision::ReturnResult);
        assert_eq!(
            ok.safe_call_decision,
            SafeCallDecision::ExecuteMethodAndReturnValue
        );
        assert_eq!(ok.exception_string, None);
    }

    #[test]
    fn root_cert_list_generation_verified_locally_on_demand_only() {
        let service = started_service();
        let info = service.root_cert_list_tool_info();
        assert_eq!(info.generated_target, "root_cert_list_generated");
        assert_eq!(info.script, "generate_root_cert_list.py");
        assert_eq!(info.inputs.len(), 3);
        assert!(info.main_required_args.contains(&"--output"));

        let spki = "ab".repeat(32);
        let root_stores = format!(r#"{{"spkis":{{"{spki}":{{"id":7}}}}}}"#);
        let verified = service
            .verify_root_cert_list_generation(&root_stores, "", "")
            .expect("local generation check must succeed");
        assert_eq!(verified.entries, 1);
        assert!(verified.histogram_ids_in_range);
        assert!(verified.rendered.contains("kRootCerts"));
        assert_eq!(verified.rendered_len, verified.rendered.len());

        // مدخل فاسد خطأ صريح لا قائمة فارغة صامتة.
        assert!(service
            .verify_root_cert_list_generation("not json", "", "")
            .is_err());
    }

    // استعمال ملف اختبار المتصفح في موضعه البنيوي
    // وحده: اختبار، لا مسار إنتاج. توقّعه أن لا مصنع
    // ولا خدمة كشف من جهة العميل، وهو ما تعكسه
    // نتيجة التنقّل أعلاه غيابًا صريحًا.
    struct AbsentFactory;
    impl ClientSideDetectionServiceFactory for AbsentFactory {
        type Service = ();
        fn get_instance(&self) -> Option<&Self> {
            None
        }
        fn get_for_profile(&self, _profile: &dyn BrowsertestProfile) -> Option<&Self::Service> {
            None
        }
    }
    struct FakeBrowsertestProfile;
    impl BrowsertestProfile for FakeBrowsertestProfile {}

    #[test]
    fn client_side_detection_browsertest_stays_test_only() {
        assert!(std::hint::black_box(BROWSER_TESTS_TESTONLY));
        assert_eq!(
            BROWSER_TESTS_SOURCES,
            ["client_side_detection_service_factory_browsertest.cc"]
        );
        assert_eq!(BROWSER_TESTS_DEPS.len(), 5);
        assert!(no_factory_or_service(
            &AbsentFactory,
            &FakeBrowsertestProfile
        ));
    }
}
