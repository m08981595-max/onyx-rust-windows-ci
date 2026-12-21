//! ProfilePsst — طبقة بروفايل المتصفح على نمط طبقة
//! `browser/psst/` في Brave: تملك وحدات
//! `components/psst` المترجمة في `onyx-rust-psst`
//! وتغذّيها بأحداث متصفح حقيقية (إنشاء بروفايل، جاهزية
//! مكوّن، تنقّل، إنشاء سياق سكربت، infobar، فشل مهام
//! سياسة). قبل هذه الموجة كانت وحدات `buildflags` و
//! `features` و`psst_component_installer` و
//! `psst_log_service` و`psst_render_frame_observer` و
//! `psst_reporter_service` و`psst_settings_service`
//! جزرًا مترجمة بلا مستدعٍ تشغيلي (خريطة Graphify
//! 2026-12-21)؛ هنا كل واحدة مملوكة ومستعملة في مسار
//! حدث، لا إعادة تصدير.
//!
//! حدود صريحة لا تُخفى:
//! - لا وجهة إبلاغ Brave ولا أي شبكة: رافع تقارير
//!   الأخطاء هنا محلي فقط، يضع التقرير الذي بنته
//!   `PsstReporterService` المترجمة في قائمة ذاكرية
//!   ويرجع بوابة [`PsstReportGate::QueuedLocallyNeedsOwnService`]
//!   حتى يقوم سيرفر إبلاغ مقابل عندنا (عيب PSST-07).
//!   لا مفتاح API ولا endpoint يُقرأ أو يُستعمل هنا.
//! - تحديث المكوّن نفسه (تنزيل CRX من خادم) ليس هنا:
//!   خدمة محدّث المكونات المحلية تسجّل السياسة المترجمة
//!   وتستقبل `EnsureInstalled`، و`ComponentReady` يصل
//!   من المضيف بمجلد مكوّن محلي جاهز؛ جلب المكوّن من
//!   خدمتنا المقابلة عيب باقٍ، لا نجاح مدّعى.
//! - `FeatureList` و`PrefService` و`HostContentSettingsMap`
//!   وعالم V8 المعزول حدود Chromium: قيمة الـfeature
//!   ومعرّف العالم يصلان من المضيف في
//!   [`ProfilePsstConfig`]/الأحداث، والـprefs وإعدادات
//!   المواقع مخزنة ذاكريًا في هذه الطبقة حتى تُربط
//!   بمخازن البروفايل الدائمة عند المضيف، فلا ادعاء
//!   حفظ على القرص.
//! - اسم المكوّن وهاش مفتاحه في السياسة المترجمة
//!   حرفيان من Brave؛ مقابل هويتنا ومفتاحنا عيب
//!   PSST-08، ويظهر في [`PsstComponentInfo`] كما هو
//!   بدل إخفائه.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use onyx_rust_psst::bounds::{DictValue, GUrl, ListValue, Origin, Time, Value};
use onyx_rust_psst::buildflags::enable_psst;
use onyx_rust_psst::features::{
    is_psst_enabled as feature_list_is_psst_enabled, ENABLE_PSST_ENABLED_BY_DEFAULT,
};
use onyx_rust_psst::pref_names::{
    register_profile_prefs, PrefRegistrySimple, PrefService, K_PSST_ENABLED,
};
use onyx_rust_psst::psst_component_installer::{
    register_psst_component, ComponentUpdateService, CrxInstallerResult, InstallerAttributes,
    PsstComponentInstallerPolicy, RegisterCallback, K_PSST_COMPONENT_NAME,
    K_PSST_COMPONENT_PUBLIC_KEY_SHA256,
};
use onyx_rust_psst::psst_js_handler::{bootstrap_script_source, InstallDecision};
use onyx_rust_psst::psst_log_service::{
    Observer as PsstLogObserver, ObserverPtr as PsstLogObserverPtr, PsstLogService,
};
use onyx_rust_psst::psst_metadata_schema::{
    ConsentStatus, PsstWebsiteSettings, PsstWebsiteSettingsExtended,
};
use onyx_rust_psst::psst_render_frame_observer::PsstRenderFrameObserver;
use onyx_rust_psst::psst_report_uploader::PsstErrorReportUploader;
use onyx_rust_psst::psst_reporter_service::{
    PolicyTaskCompare, PolicyTasksSet, PsstReporterService,
};
use onyx_rust_psst::psst_rule_registry::{PsstRuleRegistry, PsstRuleRegistryImpl};
use onyx_rust_psst::psst_script_responses::PolicyTask;
use onyx_rust_psst::psst_settings_service::{
    ContentSetting, ContentSettingsType, HostContentSettingsMap, PrefObserver, PrefObserverPtr,
    PsstSettingsService,
};
use onyx_rust_psst::psst_ui_common::{PsstLogEntry, PsstLogLevel, PsstLogSource};

pub use onyx_rust_psst::psst_js_handler::InstallDecision as PsstInstallDecision;
pub use onyx_rust_psst::psst_metadata_schema::ConsentStatus as PsstConsentStatus;
pub use onyx_rust_psst::psst_script_responses::PolicyTask as PsstPolicyTask;
pub use onyx_rust_psst::psst_ui_common::PsstLogLevel as PsstLogLevelKind;

/// مدخلات حد الربط لخدمة PSST في البروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfilePsstConfig {
    /// `is_brave_origin_branded` في `buildflags.gni`؛
    /// بناءنا ليس Brave Origin فالافتراضي `false`،
    /// ويبقى مدخلًا حتى يظل اشتقاق `enable_psst`
    /// المترجم هو الحاكم لا قيمة مكتوبة هنا.
    pub is_brave_origin_branded: bool,
    /// قيمة `FeatureList::IsEnabled(kEnablePsst)` كما
    /// يسلّمها المضيف؛ افتراضيها في الأصل مطفأة
    /// (`FEATURE_DISABLED_BY_DEFAULT`) فلا تعمل PSST
    /// حتى يفعّلها المضيف صراحة.
    pub feature_list_enabled: bool,
    /// بروفايل off-the-record: خدمات PSST في الأصل لا
    /// تُنشأ له، فتبقى الخدمة هنا خاملة تمامًا.
    pub off_the_record: bool,
    /// معرّف العالم المعزول الذي يخصّصه Chromium
    /// لسكربتَي PSST؛ المضيف يمرر قيمته الحقيقية عند
    /// الربط، والافتراضي هنا مجرد موضع حدّي.
    pub isolated_world_id: i32,
    /// اسم قناة الإصدار لنداء `ChannelNameCallback`
    /// في خدمة المُبلّغ (مثل "stable").
    pub channel_name: String,
    /// إصدار منتجنا لحد `version_info` في خدمة
    /// المُبلّغ؛ لا يُدّعى أنه إصدار Brave.
    pub product_version: String,
}

impl Default for ProfilePsstConfig {
    fn default() -> Self {
        Self {
            is_brave_origin_branded: false,
            feature_list_enabled: ENABLE_PSST_ENABLED_BY_DEFAULT,
            off_the_record: false,
            isolated_world_id: 1,
            channel_name: "stable".to_string(),
            product_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

/// prefs بروفايل محلية ذاكرية: تُسجَّل افتراضياتها
/// بـ`register_profile_prefs` المترجمة نفسها، وتقرأها
/// خدمة الإعدادات عبر حد `PrefService`. الحفظ الدائم
/// على القرص عند مخزن بروفايل المضيف (عيب موثق أعلى
/// الملف)، فلا تُدّعى هنا.
#[derive(Default)]
struct LocalPsstPrefs {
    booleans: BTreeMap<String, bool>,
    integers: BTreeMap<String, i32>,
    times: BTreeMap<String, Time>,
}

impl PrefRegistrySimple for LocalPsstPrefs {
    fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
        self.booleans
            .entry(path.to_string())
            .or_insert(default_value);
    }
    fn register_integer_pref(&mut self, path: &str, default_value: i32) {
        self.integers
            .entry(path.to_string())
            .or_insert(default_value);
    }
    fn register_time_pref(&mut self, path: &str, default_value: Time) {
        self.times.entry(path.to_string()).or_insert(default_value);
    }
}

impl PrefService for LocalPsstPrefs {
    fn get_boolean(&self, path: &str) -> bool {
        self.booleans.get(path).copied().unwrap_or(false)
    }
    fn set_boolean(&mut self, path: &str, value: bool) {
        self.booleans.insert(path.to_string(), value);
    }
    fn get_time(&self, path: &str) -> Time {
        self.times.get(path).copied().unwrap_or(Time::NULL)
    }
    fn set_time(&mut self, path: &str, value: Time) {
        self.times.insert(path.to_string(), value);
    }
}

/// خريطة إعدادات مواقع محلية ذاكرية بحد
/// `HostContentSettingsMap` المترجم: قيمة لكل رابط
/// أصل، وأنماط أولية بصيغة `scheme://host/*` كما
/// `ContentSettingsPattern::ToString()` في الأصل.
/// التخزين الدائم عند المضيف كما الـprefs أعلاه.
#[derive(Default)]
struct LocalHostContentSettingsMap {
    settings: BTreeMap<String, Value>,
}

impl HostContentSettingsMap for LocalHostContentSettingsMap {
    fn get_website_setting(
        &self,
        primary_url: &GUrl,
        _secondary_url: &GUrl,
        _content_settings_type: ContentSettingsType,
    ) -> Value {
        self.settings
            .get(primary_url.spec())
            .cloned()
            .unwrap_or(Value::Null)
    }
    fn set_website_setting_default_scope(
        &mut self,
        primary_url: &GUrl,
        _secondary_url: &GUrl,
        _content_settings_type: ContentSettingsType,
        value: Value,
    ) {
        self.settings.insert(primary_url.spec().to_string(), value);
    }
    fn get_settings_for_one_type(
        &self,
        _content_settings_type: ContentSettingsType,
    ) -> Vec<ContentSetting> {
        self.settings
            .iter()
            .map(|(spec, value)| {
                let url = GUrl::new(spec);
                ContentSetting {
                    primary_pattern: format!("{}://{}/*", url.scheme(), url.host()),
                    setting_value: value.clone(),
                }
            })
            .collect()
    }
}

/// حالة تسجيل المكوّن عند محدّث المكونات المحلي.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PsstComponentRegistrationState {
    /// أسماء السياسات المسجلة بترتيب تسجيلها.
    pub registered_policy_names: Vec<String>,
    /// معرّفات المكونات التي طُلب `EnsureInstalled`
    /// لها بعد التسجيل، كما نداء الأصل الراجع.
    pub ensure_installed_ids: Vec<String>,
}

/// حد `component_updater::ComponentUpdateService`
/// محليًا: يسجّل سياسة PSST المترجمة ويشغّل نداء ما
/// بعد التسجيل كما الأصل، بلا أي جلب شبكي؛ تنزيل
/// المكوّن من خدمتنا المقابلة لم يقم بعد.
struct LocalComponentUpdateService {
    state: Rc<RefCell<PsstComponentRegistrationState>>,
}

impl ComponentUpdateService for LocalComponentUpdateService {
    fn register_component_installer(
        &mut self,
        policy: PsstComponentInstallerPolicy,
        callback: RegisterCallback,
    ) {
        self.state
            .borrow_mut()
            .registered_policy_names
            .push(policy.get_name());
        // النداء الراجع في الأصل يعمل بعد Register
        // وينادي EnsureInstalled بمعرّف المكوّن.
        callback(self);
    }
    fn ensure_installed(&mut self, component_id: &str) {
        self.state
            .borrow_mut()
            .ensure_installed_ids
            .push(component_id.to_string());
    }
}

/// تقرير أخطاء PSST بنته خدمة المُبلّغ المترجمة
/// وبقي محليًا: لا وجهة ولا مفتاح ولا شبكة.
#[derive(Debug, Clone, PartialEq)]
pub struct QueuedPsstReport {
    pub component_version: Option<String>,
    pub script_version: i32,
    pub product_version: String,
    pub channel: Option<String>,
    /// مهام السياسة الفاشلة ذات الوصف كما جمعتها
    /// خدمة المُبلّغ (`ListValue` حدّي).
    pub failed_tasks: ListValue,
}

/// رافع محلي فقط بحد `PsstErrorReportUploader`
/// المترجم: يحتفظ بالتقرير في الذاكرة ويشغّل النداء
/// الراجع، ولا يفتح أي اتصال. التنفيذ الشبكي
/// (`NetworkPsstErrorReportUploader`) لا يُبنى هنا
/// أصلًا حتى لا توجد وجهة Brave يمكن أن تتسرب.
struct LocalOnlyReportUploader {
    queue: Rc<RefCell<Vec<QueuedPsstReport>>>,
}

impl PsstErrorReportUploader for LocalOnlyReportUploader {
    fn upload(
        &mut self,
        psst_component_version: Option<String>,
        script_version: i32,
        brave_version: &str,
        channel: Option<String>,
        failed_tasks: ListValue,
        callback: Box<dyn FnOnce()>,
    ) {
        self.queue.borrow_mut().push(QueuedPsstReport {
            component_version: psst_component_version,
            script_version,
            product_version: brave_version.to_string(),
            channel,
            failed_tasks,
        });
        callback();
    }
}

/// عدّادات مراقبَي السجل والـprefs، لإثبات أن
/// إشعارات الوحدتين المترجمتين تصل طبقة البروفايل.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PsstObserverState {
    pub log_entries_added: usize,
    pub log_cleared: usize,
    /// قيم `OnPsstEnableChange` بترتيب وصولها.
    pub enable_changes: Vec<bool>,
    pub prefs_changes: usize,
    /// عدد المواقع في آخر `OnPsstPrefsChange`.
    pub last_prefs_sites: usize,
}

struct ProfileLogObserver {
    state: Rc<RefCell<PsstObserverState>>,
}

impl PsstLogObserver for ProfileLogObserver {
    fn on_psst_log_entry_added(&mut self, _entry: &PsstLogEntry) {
        self.state.borrow_mut().log_entries_added += 1;
    }
    fn on_psst_log_cleared(&mut self) {
        self.state.borrow_mut().log_cleared += 1;
    }
}

struct ProfilePrefObserver {
    state: Rc<RefCell<PsstObserverState>>,
}

impl PrefObserver for ProfilePrefObserver {
    fn on_psst_enable_change(&mut self, new_value: bool) {
        self.state.borrow_mut().enable_changes.push(new_value);
    }
    fn on_psst_prefs_change(
        &mut self,
        psst_websites_settings: &BTreeMap<String, PsstWebsiteSettingsExtended>,
    ) {
        let mut state = self.state.borrow_mut();
        state.prefs_changes += 1;
        state.last_prefs_sites = psst_websites_settings.len();
    }
}

/// نتيجة إنشاء البروفايل/بدء الخدمة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsstStartupOutcome {
    /// اشتقاق `enable_psst` المترجم لمنصة البناء.
    pub build_enabled: bool,
    /// قيمة الـfeature كما سلّمها المضيف.
    pub feature_enabled: bool,
    /// pref المستخدم `kPsstEnabled` (افتراضيه `true`
    /// بالتسجيل المترجم).
    pub user_enabled: bool,
    /// هل سُجّلت سياسة المكوّن عند محدّث المكونات
    /// المحلي في هذا البدء.
    pub component_registered: bool,
    pub registration: PsstComponentRegistrationState,
}

/// هوية مكوّن PSST كما تقرأها السياسة المترجمة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsstComponentInfo {
    pub name: String,
    /// هاش المفتاح العام حرفيًا (عيب PSST-08: مقابل
    /// هويتنا لم يقم بعد).
    pub public_key_sha256: Vec<u8>,
    pub relative_install_dir: PathBuf,
    pub supports_group_policy_enabled_component_updates: bool,
    pub requires_network_encryption: bool,
    pub is_brave_component: bool,
    pub installer_attributes: InstallerAttributes,
}

/// نتيجة وصول مكوّن PSST جاهز من المضيف.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsstComponentReadyOutcome {
    /// الخدمة نشطة فقبلت المكوّن وحمّلت قواعده في
    /// السجل المترجم؛ خاملة فلم تلمس السجل أصلًا
    /// (في الأصل `ComponentReady` لا يُستدعى عند
    /// إطفاء الـfeature، و`LoadRules` عنده CHECK).
    pub accepted: bool,
    pub verified: bool,
    /// رمز `OnCustomInstall` (الصفر نجاح كما الأصل).
    pub install_result: Option<i32>,
    pub component_version: Option<String>,
}

/// قاعدة PSST مطابقة جاهزة للحقن عند المضيف: نصا
/// السكربتين كما قرأهما السجل المترجم. التنفيذ في
/// الصفحة فعل مضيف/CEF لم يقم بعد، فلا ادعاء تنفيذ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsstMatchedRule {
    pub name: String,
    pub version: i32,
    pub user_script: String,
    pub policy_script: String,
}

/// قرار infobar عند تنقّل مطابق.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsstInfobarDecision {
    /// لا قاعدة مطابقة، فلا infobar.
    NotApplicable,
    /// اعرض infobar؛ المضيف يؤكد العرض الفعلي بـ
    /// [`ProfilePsst::on_infobar_shown`] فيزيد العدّاد.
    Show,
    /// مكبوت 30 يومًا بعد صرف سابق بقرار خدمة
    /// الإعدادات المترجمة.
    SuppressedByDismissal,
    /// PSST خاملة (بناء/feature/OTR) أو أطفأها
    /// المستخدم بالـpref.
    Disabled,
}

/// نتيجة حدث تنقّل واحد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsstNavigationOutcome {
    pub active: bool,
    pub user_enabled: bool,
    pub matched_rule: Option<PsstMatchedRule>,
    pub infobar: PsstInfobarDecision,
    pub infobar_shown_count: i32,
    pub infobar_declined_count: i32,
    pub infobar_review_suggestions_count: i32,
    pub dismissal_suppressed: bool,
}

/// نتيجة إنشاء سياق سكربت في إطار عرض.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsstScriptContextOutcome {
    /// قرار مراقب الإطار المترجم؛ `None` إن اختلف
    /// العالم عن المعزول أو غاب الإطار أو خدمتنا
    /// خاملة.
    pub decision: Option<InstallDecision>,
    /// نص سكربت الإقلاع عند قرار التثبيت، لينفّذه
    /// المضيف في V8؛ بلا قرار تثبيت لا نص.
    pub bootstrap_script: Option<String>,
}

/// بوابة تقرير أخطاء PSST.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsstReportGate {
    /// لا مهام فاشلة ذات وصف، فلا تقرير أصلًا كما
    /// فرع خدمة المُبلّغ المترجمة.
    NothingToReport,
    /// التقرير مبني ومحفوظ محليًا فقط؛ إرساله يحتاج
    /// سيرفر إبلاغ مقابلًا عندنا، ولا وجهة Brave
    /// تُستعمل أبدًا.
    QueuedLocallyNeedsOwnService,
    /// PSST خاملة فلا خدمة مُبلّغ تُستدعى.
    Disabled,
}

/// نتيجة حدث فشل مهام سياسة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PsstReportOutcome {
    pub gate: PsstReportGate,
    /// مهام مكررة الـuid أسقطتها مجموعة المُبلّغ
    /// المترجمة قبل البناء.
    pub duplicate_tasks_dropped: usize,
    pub queued_reports_total: usize,
    pub callback_ran: bool,
}

/// خدمة PSST لبروفايل واحد: تملك الوحدات السبع
/// المترجمة وسجل القواعد الذي تصل إليه عبر سياسة
/// المكوّن، وتستقبل أحداث المتصفح من
/// `LinkedCrates`/المضيف. مبنية على `Rc` كما حدودها
/// المترجمة، فتعيش على خيط الواجهة (انظر
/// [`with_service`]) أو مملوكة مباشرة في حالة
/// البروفايل.
pub struct ProfilePsst {
    config: ProfilePsstConfig,
    build_enabled: bool,
    settings: PsstSettingsService,
    log: PsstLogService,
    reporter: PsstReporterService,
    component_policy: PsstComponentInstallerPolicy,
    rule_registry: PsstRuleRegistryImpl,
    render_frame_observer: PsstRenderFrameObserver,
    component_update_service: LocalComponentUpdateService,
    prefs: Rc<RefCell<LocalPsstPrefs>>,
    content_settings_map: Rc<RefCell<LocalHostContentSettingsMap>>,
    registration_state: Rc<RefCell<PsstComponentRegistrationState>>,
    component_registration_attempted: bool,
    component_version: Rc<RefCell<Option<String>>>,
    queued_reports: Rc<RefCell<Vec<QueuedPsstReport>>>,
    observer_state: Rc<RefCell<PsstObserverState>>,
    shutdown: bool,
}

impl std::fmt::Debug for ProfilePsst {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfilePsst")
            .field("build_enabled", &self.build_enabled)
            .field("feature_enabled", &self.config.feature_list_enabled)
            .field("off_the_record", &self.config.off_the_record)
            .field("queued_reports", &self.queued_reports.borrow().len())
            .field("shutdown", &self.shutdown)
            .finish_non_exhaustive()
    }
}

impl Default for ProfilePsst {
    fn default() -> Self {
        Self::new(ProfilePsstConfig::default())
    }
}

impl ProfilePsst {
    pub fn new(config: ProfilePsstConfig) -> Self {
        // اشتقاق buildflags المترجم بمداخل منصة البناء
        // الحقيقية وعلم البراند من المضيف.
        let build_enabled = enable_psst(
            cfg!(target_os = "android"),
            cfg!(target_os = "ios"),
            config.is_brave_origin_branded,
        );

        let prefs = Rc::new(RefCell::new(LocalPsstPrefs::default()));
        register_profile_prefs(&mut *prefs.borrow_mut());
        let content_settings_map = Rc::new(RefCell::new(LocalHostContentSettingsMap::default()));
        let mut settings = PsstSettingsService::new(
            Rc::clone(&content_settings_map) as Rc<RefCell<dyn HostContentSettingsMap>>,
            Some(Rc::clone(&prefs) as Rc<RefCell<dyn PrefService>>),
        );

        let observer_state = Rc::new(RefCell::new(PsstObserverState::default()));
        let pref_observer: PrefObserverPtr = Rc::new(RefCell::new(ProfilePrefObserver {
            state: Rc::clone(&observer_state),
        }));
        settings.add_observer(pref_observer);

        let mut log = PsstLogService::new();
        let log_observer: PsstLogObserverPtr = Rc::new(RefCell::new(ProfileLogObserver {
            state: Rc::clone(&observer_state),
        }));
        log.add_observer(log_observer);

        let component_version = Rc::new(RefCell::new(None));
        let queued_reports = Rc::new(RefCell::new(Vec::new()));
        let channel_name = config.channel_name.clone();
        let reporter_component_version = Rc::clone(&component_version);
        let reporter = PsstReporterService::new(
            Some(Box::new(move || channel_name.clone())),
            Some(Box::new(move || {
                reporter_component_version.borrow().clone()
            })),
            Box::new(LocalOnlyReportUploader {
                queue: Rc::clone(&queued_reports),
            }),
            config.product_version.clone(),
        );

        let registration_state = Rc::new(RefCell::new(PsstComponentRegistrationState::default()));
        ProfilePsst {
            render_frame_observer: PsstRenderFrameObserver::new(config.isolated_world_id),
            config,
            build_enabled,
            settings,
            log,
            reporter,
            component_policy: PsstComponentInstallerPolicy::new(),
            rule_registry: PsstRuleRegistryImpl::new(),
            component_update_service: LocalComponentUpdateService {
                state: Rc::clone(&registration_state),
            },
            prefs,
            content_settings_map,
            registration_state,
            component_registration_attempted: false,
            component_version,
            queued_reports,
            observer_state,
            shutdown: false,
        }
    }

    /// هل PSST نشطة بنيويًا: علم البناء المترجم وقيمة
    /// الـfeature من المضيف وبروفايل غير OTR وغير
    /// مُغلق. pref المستخدم بوابة منفصلة
    /// ([`Self::user_enabled`]) كما الأصل.
    pub fn is_active(&self) -> bool {
        self.build_enabled
            && feature_list_is_psst_enabled(self.config.feature_list_enabled)
            && !self.config.off_the_record
            && !self.shutdown
    }

    /// pref المستخدم `kPsstEnabled` عبر خدمة
    /// الإعدادات المترجمة.
    pub fn user_enabled(&self) -> bool {
        self.settings.is_psst_enabled()
    }

    /// تحديث قيمة الـfeature من المضيف (حد
    /// `FeatureList`)؛ التسجيل نفسه يحدث في
    /// [`Self::on_profile_created`] كما بدء الأصل.
    pub fn set_feature_list_enabled(&mut self, enabled: bool) {
        self.config.feature_list_enabled = enabled;
    }

    /// تبديل pref المستخدم من واجهة الإعدادات: كتابة
    /// عبر خدمة الإعدادات ثم إشعار
    /// `OnPreferenceChanged` كما يفعل
    /// `PrefChangeRegistrar` في الأصل.
    pub fn set_user_enabled(&mut self, enabled: bool) {
        self.settings.set_psst_enabled(enabled);
        self.settings.on_preference_changed(K_PSST_ENABLED);
        self.log_native(
            None,
            "",
            PsstLogLevel::KInfo,
            if enabled {
                "psst enabled by user preference"
            } else {
                "psst disabled by user preference"
            },
        );
    }

    /// إنشاء البروفايل: تسجيل مكوّن PSST عند محدّث
    /// المكونات المحلي بدالة المترجم نفسها، التي تعود
    /// مبكرًا عند إطفاء الـfeature كما الأصل؛ وعلم
    /// البناء وOTR يغلقان الباب قبلها. التسجيل مرة
    /// واحدة لكل بروفايل كما بدء المتصفح.
    pub fn on_profile_created(&mut self) -> PsstStartupOutcome {
        self.shutdown = false;
        let before = self
            .registration_state
            .borrow()
            .registered_policy_names
            .len();
        if !self.component_registration_attempted {
            let gate = self.build_enabled
                && feature_list_is_psst_enabled(self.config.feature_list_enabled)
                && !self.config.off_the_record;
            // الخمول لا يستهلك محاولة التسجيل الوحيدة:
            // تفعيل الـfeature لاحقًا من المضيف ثم بدء
            // جديد يسجّل فعلًا، والتسجيل الناجح وحده
            // يُغلق الباب.
            if gate {
                self.component_registration_attempted = true;
            }
            register_psst_component(Some(&mut self.component_update_service), gate);
        }
        let registration = self.registration_state.borrow().clone();
        let component_registered = registration.registered_policy_names.len() > before;
        if component_registered {
            self.log_native(
                None,
                "",
                PsstLogLevel::KInfo,
                "psst component registered with local component updater",
            );
        }
        PsstStartupOutcome {
            build_enabled: self.build_enabled,
            feature_enabled: self.config.feature_list_enabled,
            user_enabled: self.user_enabled(),
            component_registered,
            registration,
        }
    }

    /// هوية المكوّن من السياسة المترجمة وثوابتها.
    pub fn component_info(&self) -> PsstComponentInfo {
        let mut hash = Vec::new();
        self.component_policy.get_hash(&mut hash);
        debug_assert_eq!(hash, K_PSST_COMPONENT_PUBLIC_KEY_SHA256.to_vec());
        debug_assert_eq!(self.component_policy.get_name(), K_PSST_COMPONENT_NAME);
        PsstComponentInfo {
            name: self.component_policy.get_name(),
            public_key_sha256: hash,
            relative_install_dir: self.component_policy.get_relative_install_dir(),
            supports_group_policy_enabled_component_updates: self
                .component_policy
                .supports_group_policy_enabled_component_updates(),
            requires_network_encryption: self.component_policy.requires_network_encryption(),
            is_brave_component: self.component_policy.is_brave_component(),
            installer_attributes: self.component_policy.get_installer_attributes(),
        }
    }

    /// وصول مكوّن جاهز بمجلد محلي من المضيف: تحقق
    /// السياسة المترجمة وتثبيتها المخصص ثم
    /// `ComponentReady` الذي يحمّل القواعد في السجل.
    /// عند الخمول لا يُلمس السجل (CHECK الأصل في
    /// `LoadRules` لا يُستفز من طبقة البروفايل).
    pub fn on_component_ready(
        &mut self,
        version: &str,
        install_dir: &Path,
        manifest: DictValue,
    ) -> PsstComponentReadyOutcome {
        if !self.is_active() {
            return PsstComponentReadyOutcome {
                accepted: false,
                verified: false,
                install_result: None,
                component_version: self.component_version.borrow().clone(),
            };
        }
        let verified = self
            .component_policy
            .verify_installation(&manifest, install_dir);
        let install: CrxInstallerResult = self
            .component_policy
            .on_custom_install(&manifest, install_dir);
        self.component_policy.component_ready(
            version,
            install_dir,
            manifest,
            &mut self.rule_registry,
            feature_list_is_psst_enabled(self.config.feature_list_enabled),
        );
        *self.component_version.borrow_mut() = Some(version.to_string());
        self.log_native(
            None,
            "",
            PsstLogLevel::KInfo,
            &format!("psst component ready, version {version}"),
        );
        PsstComponentReadyOutcome {
            accepted: true,
            verified,
            install_result: Some(install.0),
            component_version: Some(version.to_string()),
        }
    }

    /// إلغاء تثبيت المكوّن كما حدث المضيف.
    pub fn on_component_uninstalled(&mut self) {
        self.component_policy.on_custom_uninstall();
        *self.component_version.borrow_mut() = None;
    }

    /// حدث تنقّل: مطابقة قواعد السجل المترجم (أول
    /// قاعدة فقط كما الأصل) وقرار infobar من خدمة
    /// الإعدادات وعدّاداتها. لا تنفيذ سكربت هنا؛
    /// النصان يرجعان للمضيف.
    pub fn on_navigation(&mut self, tab_id: Option<i32>, url: &str) -> PsstNavigationOutcome {
        let gurl = GUrl::new(url);
        let origin = Origin::create(&gurl);
        let active = self.is_active();
        let user_enabled = self.user_enabled();
        let dismissal_suppressed = self.settings.is_infobar_dismissal_suppressed();
        let counts = (
            self.settings.get_infobar_shown_count(&origin),
            self.settings.get_infobar_declined_count(&origin),
            self.settings.get_infobar_review_suggestions_count(&origin),
        );
        if !active || !user_enabled {
            return PsstNavigationOutcome {
                active,
                user_enabled,
                matched_rule: None,
                infobar: PsstInfobarDecision::Disabled,
                infobar_shown_count: counts.0,
                infobar_declined_count: counts.1,
                infobar_review_suggestions_count: counts.2,
                dismissal_suppressed,
            };
        }

        let matched_slot: Rc<RefCell<Option<PsstMatchedRule>>> = Rc::new(RefCell::new(None));
        let matched_capture = Rc::clone(&matched_slot);
        self.rule_registry.check_if_match(
            &gurl,
            Box::new(move |matched| {
                *matched_capture.borrow_mut() = matched.map(|rule| PsstMatchedRule {
                    name: rule.name().to_string(),
                    version: rule.version(),
                    user_script: rule.user_script().to_string(),
                    policy_script: rule.policy_script().to_string(),
                });
            }),
            Box::new(|| {}),
        );
        let matched_rule = matched_slot.borrow().clone();
        let infobar = match &matched_rule {
            None => PsstInfobarDecision::NotApplicable,
            Some(_) if dismissal_suppressed => PsstInfobarDecision::SuppressedByDismissal,
            Some(_) => PsstInfobarDecision::Show,
        };
        if let Some(rule) = &matched_rule {
            self.log_native(
                tab_id,
                url,
                PsstLogLevel::KInfo,
                &format!("psst rule matched: {}", rule.name),
            );
        }
        PsstNavigationOutcome {
            active,
            user_enabled,
            matched_rule,
            infobar,
            infobar_shown_count: counts.0,
            infobar_declined_count: counts.1,
            infobar_review_suggestions_count: counts.2,
            dismissal_suppressed,
        }
    }

    /// تأكيد المضيف عرض infobar فعليًا فيزيد عدّاد
    /// خدمة الإعدادات المترجمة لهذا الأصل.
    pub fn on_infobar_shown(&mut self, url: &str) -> i32 {
        let origin = Origin::create(&GUrl::new(url));
        self.settings.increment_infobar_shown_count(&origin);
        self.settings.get_infobar_shown_count(&origin)
    }

    /// رفض المستخدم infobar لهذا الأصل.
    pub fn on_infobar_declined(&mut self, url: &str) -> i32 {
        let origin = Origin::create(&GUrl::new(url));
        self.settings.increment_infobar_decline_count(&origin);
        self.settings.get_infobar_declined_count(&origin)
    }

    /// فتح المستخدم مراجعة الاقتراحات لهذا الأصل.
    pub fn on_infobar_review_suggestions(&mut self, url: &str) -> i32 {
        let origin = Origin::create(&GUrl::new(url));
        self.settings
            .increment_infobar_review_suggestions_count(&origin);
        self.settings.get_infobar_review_suggestions_count(&origin)
    }

    /// صرف infobar دون مراجعة: كبت 30 يومًا لكل
    /// الأصول بقرار خدمة الإعدادات المترجمة.
    pub fn on_infobar_dismissed(&mut self) -> bool {
        self.settings.record_infobar_dismissed();
        self.settings.is_infobar_dismissal_suppressed()
    }

    /// حفظ إعدادات موقع بعد قرار موافقة المستخدم،
    /// عبر خدمة الإعدادات المترجمة (أصل غير https لا
    /// عملية كما الأصل).
    pub fn set_website_settings(
        &mut self,
        url: &str,
        consent_status: ConsentStatus,
        script_version: i32,
        user_id: &str,
        uids_to_perform: Vec<String>,
    ) {
        let origin = Origin::create(&GUrl::new(url));
        let uids: ListValue = uids_to_perform.into_iter().map(Value::String).collect();
        self.settings.set_psst_website_settings(
            &origin,
            consent_status,
            script_version,
            user_id,
            uids,
        );
    }

    /// إعدادات موقع محفوظة لزوج (أصل، مستخدم).
    pub fn website_settings(&self, url: &str, user_id: &str) -> Option<PsstWebsiteSettings> {
        let origin = Origin::create(&GUrl::new(url));
        self.settings.get_psst_website_settings(&origin, user_id)
    }

    /// كل إعدادات المواقع وعدّاداتها، لصفحة internals
    /// عند المضيف.
    pub fn all_website_settings(&self) -> BTreeMap<String, PsstWebsiteSettingsExtended> {
        self.settings.get_all_psst_websites_settings()
    }

    /// إنشاء سياق سكربت في إطار عرض: قرار مراقب
    /// الإطار المترجم، ونص الإقلاع عند التثبيت فقط.
    /// مداخل السياق الحدّية (وجود الإطار وفراغه
    /// وتعريف الكائن الأصلي ونجاح DefineProperty)
    /// يسلّمها مضيف V8.
    #[allow(clippy::too_many_arguments)]
    pub fn on_script_context_created(
        &mut self,
        tab_id: Option<i32>,
        url: &str,
        world_id: i32,
        render_frame_present: bool,
        context_is_empty: bool,
        native_object_already_defined: bool,
        define_property_succeeds: bool,
    ) -> PsstScriptContextOutcome {
        if !self.is_active() || !self.user_enabled() {
            return PsstScriptContextOutcome {
                decision: None,
                bootstrap_script: None,
            };
        }
        let decision = self.render_frame_observer.did_create_script_context(
            render_frame_present,
            world_id,
            context_is_empty,
            native_object_already_defined,
            define_property_succeeds,
        );
        let bootstrap_script = match decision {
            Some(InstallDecision::InstallAndRunBootstrap) => Some(bootstrap_script_source()),
            _ => None,
        };
        if let Some(decision) = decision {
            self.log_native(
                tab_id,
                url,
                PsstLogLevel::KInfo,
                &format!("psst script context decision: {decision:?}"),
            );
        }
        PsstScriptContextOutcome {
            decision,
            bootstrap_script,
        }
    }

    /// إدخال سجل من سكربت محقون عبر مصرف السجل
    /// (مصدره `kScript` كما الأصل).
    pub fn on_script_log(
        &mut self,
        tab_id: Option<i32>,
        url: &str,
        level: PsstLogLevel,
        message: &str,
        data: Option<DictValue>,
    ) {
        if !self.is_active() {
            return;
        }
        self.log.add_entry(
            PsstLogSource::KScript,
            level,
            tab_id,
            &GUrl::new(url),
            message,
            data,
        );
    }

    fn log_native(&mut self, tab_id: Option<i32>, url: &str, level: PsstLogLevel, message: &str) {
        if !self.is_active() {
            return;
        }
        self.log
            .add_native_entry(level, tab_id, &GUrl::new(url), message, None);
    }

    /// خط زمن تشخيص PSST المحلي، الأقدم أولًا؛ لا
    /// يُحفظ ولا يُرسل خارج الجهاز كما الأصل.
    pub fn log_entries(&self) -> Vec<PsstLogEntry> {
        self.log.get_entries()
    }

    /// مسح خط الزمن مع إشعار المراقبين كما الأصل.
    pub fn clear_log(&mut self) {
        self.log.clear();
    }

    /// فشل مهام سياسة من حوار الموافقة: إزالة مكررات
    /// الـuid بمقارن المُبلّغ المترجم ومجموعته، ثم
    /// بناء التقرير بخدمة المُبلّغ وحفظه محليًا فقط
    /// ببوابة صريحة. لا شبكة ولا وجهة Brave.
    pub fn on_policy_tasks_failed(
        &mut self,
        failed_tasks: Vec<PolicyTask>,
        script_version: i32,
    ) -> PsstReportOutcome {
        if !self.is_active() {
            return PsstReportOutcome {
                gate: PsstReportGate::Disabled,
                duplicate_tasks_dropped: 0,
                queued_reports_total: self.queued_reports.borrow().len(),
                callback_ran: false,
            };
        }
        let compare = PolicyTaskCompare;
        let mut task_set = PolicyTasksSet::new();
        let mut duplicate_tasks_dropped = 0usize;
        for task in failed_tasks {
            let duplicate = task_set.iter().any(|existing| {
                !compare.compare(existing, &task) && !compare.compare(&task, existing)
            });
            if duplicate || !task_set.insert(task) {
                duplicate_tasks_dropped += 1;
            }
        }
        let has_reportable = task_set.iter().any(|task| task.error_description.is_some());
        let callback_ran = Rc::new(Cell::new(false));
        let callback_capture = Rc::clone(&callback_ran);
        self.reporter.submit_psst_errors_report(
            Some(task_set),
            script_version,
            Box::new(move || callback_capture.set(true)),
        );
        let queued_reports_total = self.queued_reports.borrow().len();
        if has_reportable {
            self.log_native(
                None,
                "",
                PsstLogLevel::KWarn,
                "psst error report queued locally; own reporting service required",
            );
        }
        PsstReportOutcome {
            gate: if has_reportable {
                PsstReportGate::QueuedLocallyNeedsOwnService
            } else {
                PsstReportGate::NothingToReport
            },
            duplicate_tasks_dropped,
            queued_reports_total,
            callback_ran: callback_ran.get(),
        }
    }

    /// التقارير المحفوظة محليًا بانتظار خدمتنا
    /// المقابلة، بترتيب بنائها.
    pub fn queued_reports(&self) -> Vec<QueuedPsstReport> {
        self.queued_reports.borrow().clone()
    }

    /// حالة مراقبَي السجل والـprefs.
    pub fn observer_state(&self) -> PsstObserverState {
        self.observer_state.borrow().clone()
    }

    /// إغلاق البروفايل: إسقاط خط الزمن وإبطال مراجع
    /// خدمة السجل الضعيفة كما `Shutdown` الأصل،
    /// وخمول الخدمة حتى بدء جديد.
    pub fn shutdown(&mut self) {
        self.log.shutdown();
        self.shutdown = true;
    }
}

thread_local! {
    /// خدمة PSST على خيط الواجهة: حدودها المترجمة
    /// `Rc` كما profile_misc_metrics، فلا تدخل حالة
    /// `Send` عامة.
    static SERVICE: RefCell<ProfilePsst> = RefCell::new(ProfilePsst::default());
}

/// وصول خدمة PSST خيط الواجهة من `LinkedCrates`/
/// المضيف.
pub fn with_service<R>(f: impl FnOnce(&mut ProfilePsst) -> R) -> R {
    SERVICE.with(|service| f(&mut service.borrow_mut()))
}

/// تهيئة خدمة خيط الواجهة بمداخل المضيف الحقيقية
/// (قيمة الـfeature ومعرّف العالم المعزول والقناة)
/// قبل أحداث البروفايل؛ تستبدل الخدمة الافتراضية
/// الخاملة كاملة فلا حالة قديمة تتسرب.
pub fn configure_service(config: ProfilePsstConfig) {
    SERVICE.with(|service| *service.borrow_mut() = ProfilePsst::new(config));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn active_config() -> ProfilePsstConfig {
        ProfilePsstConfig {
            feature_list_enabled: true,
            isolated_world_id: 7,
            ..ProfilePsstConfig::default()
        }
    }

    fn component_dir(test_name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "onyx-profile-psst-{test_name}-{}",
            std::process::id()
        ));
        let scripts = dir.join("scripts").join("r1");
        std::fs::create_dir_all(&scripts).unwrap();
        std::fs::write(
            dir.join("psst.json"),
            r#"[{"include":["https://*.example.com/*"],"name":"r1","user_script":"user.js","policy_script":"policy.js","version":3}]"#,
        )
        .unwrap();
        std::fs::write(scripts.join("user.js"), "user();").unwrap();
        std::fs::write(scripts.join("policy.js"), "policy();").unwrap();
        dir
    }

    #[test]
    fn disabled_by_default_registers_nothing_and_matches_nothing() {
        // افتراضية الـfeature مطفأة كما الأصل، فلا
        // تسجيل مكوّن ولا مطابقة ولا تقرير.
        let mut service = ProfilePsst::default();
        let startup = service.on_profile_created();
        assert!(startup.build_enabled);
        assert!(!startup.feature_enabled);
        assert!(startup.user_enabled);
        assert!(!startup.component_registered);
        assert!(startup.registration.registered_policy_names.is_empty());

        let navigation = service.on_navigation(Some(1), "https://sub.example.com/");
        assert_eq!(navigation.infobar, PsstInfobarDecision::Disabled);
        assert!(navigation.matched_rule.is_none());

        let context = service.on_script_context_created(
            Some(1),
            "https://sub.example.com/",
            1,
            true,
            false,
            false,
            true,
        );
        assert_eq!(context.decision, None);
        assert!(context.bootstrap_script.is_none());

        let report = service.on_policy_tasks_failed(
            vec![PolicyTask {
                uid: "u1".to_string(),
                url: "https://sub.example.com/".to_string(),
                description: "d".to_string(),
                error_description: Some("boom".to_string()),
            }],
            3,
        );
        assert_eq!(report.gate, PsstReportGate::Disabled);
        assert!(service.queued_reports().is_empty());
        assert!(service.log_entries().is_empty());
    }

    #[test]
    fn active_flow_component_navigation_settings_infobar_and_log() {
        let mut service = ProfilePsst::new(active_config());
        let startup = service.on_profile_created();
        assert!(startup.component_registered);
        assert_eq!(
            startup.registration.registered_policy_names,
            vec![K_PSST_COMPONENT_NAME.to_string()]
        );
        assert_eq!(
            startup.registration.ensure_installed_ids,
            vec!["bchfnigamfmpeanhekjggkphjfobpipo".to_string()]
        );

        let dir = component_dir("active-flow");
        let ready = service.on_component_ready("1.2.3", &dir, DictValue::new());
        assert!(ready.accepted);
        assert!(ready.verified);
        assert_eq!(ready.install_result, Some(0));
        assert_eq!(ready.component_version.as_deref(), Some("1.2.3"));

        let navigation = service.on_navigation(Some(4), "https://sub.example.com/page");
        let matched = navigation.matched_rule.expect("rule must match");
        assert_eq!(matched.name, "r1");
        assert_eq!(matched.version, 3);
        assert_eq!(matched.user_script, "user();");
        assert_eq!(matched.policy_script, "policy();");
        assert_eq!(navigation.infobar, PsstInfobarDecision::Show);
        assert_eq!(navigation.infobar_shown_count, 0);

        assert_eq!(service.on_infobar_shown("https://sub.example.com/"), 1);
        assert_eq!(service.on_infobar_declined("https://sub.example.com/"), 1);
        assert_eq!(
            service.on_infobar_review_suggestions("https://sub.example.com/"),
            1
        );

        service.set_website_settings(
            "https://sub.example.com/",
            ConsentStatus::KAllow,
            3,
            "user-1",
            vec!["uid-a".to_string()],
        );
        let saved = service
            .website_settings("https://sub.example.com/", "user-1")
            .expect("settings saved through translated service");
        assert_eq!(saved.consent_status, ConsentStatus::KAllow);
        assert_eq!(saved.uids_to_perform, vec!["uid-a".to_string()]);
        let all = service.all_website_settings();
        let extended = all.get("sub.example.com").expect("site listed");
        assert_eq!(extended.infobar_shown_counter, 1);
        assert_eq!(extended.website_settings.len(), 1);

        // عالم معزول مطابق يثبّت، ومختلف لا شيء كما
        // مراقب الإطار المترجم.
        let context = service.on_script_context_created(
            Some(4),
            "https://sub.example.com/",
            7,
            true,
            false,
            false,
            true,
        );
        assert_eq!(
            context.decision,
            Some(InstallDecision::InstallAndRunBootstrap)
        );
        assert!(context
            .bootstrap_script
            .as_deref()
            .is_some_and(|script| script.contains("psstLog")));
        let wrong_world = service.on_script_context_created(
            Some(4),
            "https://sub.example.com/",
            8,
            true,
            false,
            false,
            true,
        );
        assert_eq!(wrong_world.decision, None);

        service.on_script_log(
            Some(4),
            "https://sub.example.com/",
            PsstLogLevel::KWarn,
            "script warning",
            None,
        );
        let entries = service.log_entries();
        assert!(entries.iter().any(|entry| {
            entry.source == PsstLogSource::KScript
                && entry.site == "sub.example.com"
                && entry.message == "script warning"
        }));
        assert!(entries
            .iter()
            .any(|entry| entry.message.contains("psst rule matched: r1")));
        let observers = service.observer_state();
        assert!(observers.log_entries_added >= entries.len());
        assert!(observers.prefs_changes > 0);

        // صرف infobar يكبته بقرار الثلاثين يومًا.
        assert!(service.on_infobar_dismissed());
        let suppressed = service.on_navigation(Some(4), "https://sub.example.com/");
        assert_eq!(
            suppressed.infobar,
            PsstInfobarDecision::SuppressedByDismissal
        );
        assert!(suppressed.dismissal_suppressed);

        service.clear_log();
        assert!(service.log_entries().is_empty());
        assert_eq!(service.observer_state().log_cleared, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reporter_queues_locally_with_dedup_and_no_network_gate() {
        let mut service = ProfilePsst::new(active_config());
        service.on_profile_created();
        let dir = component_dir("reporter");
        service.on_component_ready("9.9", &dir, DictValue::new());

        let task = |uid: &str, error: Option<&str>| PolicyTask {
            uid: uid.to_string(),
            url: "https://sub.example.com/".to_string(),
            description: "setting".to_string(),
            error_description: error.map(str::to_string),
        };
        let outcome = service.on_policy_tasks_failed(
            vec![
                task("u1", Some("boom")),
                task("u1", Some("duplicate")),
                task("u2", None),
            ],
            3,
        );
        assert_eq!(outcome.gate, PsstReportGate::QueuedLocallyNeedsOwnService);
        assert_eq!(outcome.duplicate_tasks_dropped, 1);
        assert_eq!(outcome.queued_reports_total, 1);
        assert!(outcome.callback_ran);

        let queued = service.queued_reports();
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0].component_version.as_deref(), Some("9.9"));
        assert_eq!(queued[0].script_version, 3);
        assert_eq!(queued[0].channel.as_deref(), Some("stable"));
        // مهمة واحدة ذات وصف فقط في التقرير المبني.
        assert_eq!(queued[0].failed_tasks.len(), 1);

        let empty = service.on_policy_tasks_failed(vec![task("u3", None)], 3);
        assert_eq!(empty.gate, PsstReportGate::NothingToReport);
        assert_eq!(empty.queued_reports_total, 1);
        assert!(empty.callback_ran);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn user_preference_observer_and_component_info() {
        let mut service = ProfilePsst::new(active_config());
        service.on_profile_created();
        service.set_user_enabled(false);
        assert!(!service.user_enabled());
        assert_eq!(service.observer_state().enable_changes, vec![false]);
        let navigation = service.on_navigation(None, "https://sub.example.com/");
        assert_eq!(navigation.infobar, PsstInfobarDecision::Disabled);
        service.set_user_enabled(true);
        assert_eq!(service.observer_state().enable_changes, vec![false, true]);

        let info = service.component_info();
        assert_eq!(info.name, K_PSST_COMPONENT_NAME);
        assert_eq!(info.public_key_sha256.len(), 32);
        assert_eq!(
            info.relative_install_dir,
            PathBuf::from("bchfnigamfmpeanhekjggkphjfobpipo")
        );
        assert!(info.supports_group_policy_enabled_component_updates);
        assert!(!info.requires_network_encryption);
        assert!(info.installer_attributes.is_empty());

        service.shutdown();
        assert!(!service.is_active());
        assert!(service.log_entries().is_empty());
    }
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfilePsst;

// ------------------------------------------- حفظ دائم (موجة 9-B)

fn psst_value_to_json(value: &Value) -> serde_json::Value {
    match value {
        Value::Null => serde_json::Value::Null,
        Value::Bool(v) => serde_json::json!(v),
        Value::Int(v) => serde_json::json!(v),
        Value::Double(v) if v.is_finite() => serde_json::json!(v),
        Value::Double(_) => serde_json::Value::Null,
        Value::String(v) => serde_json::json!(v),
        Value::List(items) => {
            serde_json::Value::Array(items.iter().map(psst_value_to_json).collect())
        }
        Value::Dict(dict) => serde_json::Value::Object(
            dict.iter()
                .map(|(key, value)| (key.clone(), psst_value_to_json(value)))
                .collect(),
        ),
    }
}

fn psst_value_from_json(value: &serde_json::Value, depth: usize) -> Option<Value> {
    if depth > 32 {
        return None;
    }
    Some(match value {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(v) => Value::Bool(*v),
        serde_json::Value::Number(number) => {
            if let Some(int) = number.as_i64().and_then(|v| i32::try_from(v).ok()) {
                Value::Int(int)
            } else if let Some(double) = number.as_f64().filter(|v| v.is_finite()) {
                Value::Double(double)
            } else {
                return None;
            }
        }
        serde_json::Value::String(v) => {
            if v.len() > 65_536 {
                return None;
            }
            Value::String(v.clone())
        }
        serde_json::Value::Array(items) => Value::List(
            items
                .iter()
                .take(4096)
                .filter_map(|item| psst_value_from_json(item, depth + 1))
                .collect(),
        ),
        serde_json::Value::Object(map) => Value::Dict(
            map.iter()
                .take(4096)
                .filter_map(|(key, item)| {
                    psst_value_from_json(item, depth + 1).map(|converted| (key.clone(), converted))
                })
                .collect(),
        ),
    })
}

impl crate::profile_store::PersistedProfileService for ProfilePsst {
    const SECTION: &'static str = "psst";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs الإعدادات وخريطة إعدادات المواقع
        // والتقارير المعلّقة محليًا وحالة المراقبين/
        // التسجيل وإصدار المكوّن. سجل PSST نفسه
        // (timeline) ذاكري: إعادة إدخاله تفقد الطابع
        // الزمني الأصلي فلا تُدّعى استعادته. القواعد/
        // السياسة بيانات مكوّن تُحمَّل من المضيف.
        if self.config.off_the_record {
            return serde_json::json!({ "off_the_record": true });
        }
        let prefs = self.prefs.borrow();
        let observer = self.observer_state.borrow();
        let registration = self.registration_state.borrow();
        serde_json::json!({
            "pref_booleans": prefs.booleans,
            "pref_integers": prefs.integers,
            "pref_times_micros": prefs.times.iter()
                .map(|(name, time)| (name.clone(), serde_json::json!(time.0)))
                .collect::<serde_json::Map<_, _>>(),
            "site_settings": self.content_settings_map.borrow().settings.iter()
                .take(4096)
                .map(|(origin, value)| (origin.clone(), psst_value_to_json(value)))
                .collect::<serde_json::Map<_, _>>(),
            "queued_reports": self.queued_reports.borrow().iter().take(256).map(|report| {
                serde_json::json!({
                    "component_version": report.component_version,
                    "script_version": report.script_version,
                    "product_version": report.product_version,
                    "channel": report.channel,
                    "failed_tasks": report.failed_tasks.iter()
                        .map(psst_value_to_json).collect::<Vec<_>>(),
                })
            }).collect::<Vec<_>>(),
            "observer": {
                "log_entries_added": observer.log_entries_added,
                "log_cleared": observer.log_cleared,
                "enable_changes": observer.enable_changes,
                "prefs_changes": observer.prefs_changes,
                "last_prefs_sites": observer.last_prefs_sites,
            },
            "registered_policy_names": registration.registered_policy_names,
            "ensure_installed_ids": registration.ensure_installed_ids,
            "component_registration_attempted": self.component_registration_attempted,
            "component_version": self.component_version.borrow().clone(),
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{
            state_array, state_bool, state_object, state_string_list, state_u64,
        };
        if self.config.off_the_record {
            return 0;
        }
        let mut applied = 0;
        {
            let mut prefs = self.prefs.borrow_mut();
            if let Some(booleans) = state_object(state, "pref_booleans") {
                for (name, value) in booleans.iter().take(1024) {
                    if let Some(value) = value.as_bool() {
                        prefs.booleans.insert(name.clone(), value);
                        applied += 1;
                    }
                }
            }
            if let Some(integers) = state_object(state, "pref_integers") {
                for (name, value) in integers.iter().take(1024) {
                    if let Some(value) = value.as_i64().and_then(|v| i32::try_from(v).ok()) {
                        prefs.integers.insert(name.clone(), value);
                        applied += 1;
                    }
                }
            }
            if let Some(times) = state_object(state, "pref_times_micros") {
                for (name, value) in times.iter().take(1024) {
                    if value.is_null() || value.as_i64().is_some() {
                        prefs.times.insert(name.clone(), Time(value.as_i64()));
                        applied += 1;
                    }
                }
            }
        }
        if let Some(sites) = state_object(state, "site_settings") {
            let mut map = self.content_settings_map.borrow_mut();
            for (origin, value) in sites.iter().take(4096) {
                if origin.len() <= 2048 {
                    if let Some(converted) = psst_value_from_json(value, 0) {
                        map.settings.insert(origin.clone(), converted);
                        applied += 1;
                    }
                }
            }
        }
        if let Some(reports) = state_array(state, "queued_reports") {
            let mut restored = Vec::new();
            for report in reports.iter().take(256) {
                let Some(script_version) = report
                    .get("script_version")
                    .and_then(serde_json::Value::as_i64)
                    .and_then(|v| i32::try_from(v).ok())
                else {
                    continue;
                };
                let failed_tasks = report
                    .get("failed_tasks")
                    .and_then(serde_json::Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .take(4096)
                            .filter_map(|item| psst_value_from_json(item, 0))
                            .collect()
                    })
                    .unwrap_or_default();
                restored.push(QueuedPsstReport {
                    component_version: report
                        .get("component_version")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string),
                    script_version,
                    product_version: report
                        .get("product_version")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    channel: report
                        .get("channel")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string),
                    failed_tasks,
                });
            }
            applied += restored.len();
            *self.queued_reports.borrow_mut() = restored;
        }
        if let Some(observer) = state.get("observer") {
            let mut target = self.observer_state.borrow_mut();
            if let Some(count) = state_u64(observer, "log_entries_added") {
                target.log_entries_added = usize::try_from(count).unwrap_or(usize::MAX);
                applied += 1;
            }
            if let Some(count) = state_u64(observer, "log_cleared") {
                target.log_cleared = usize::try_from(count).unwrap_or(usize::MAX);
                applied += 1;
            }
            if let Some(count) = state_u64(observer, "prefs_changes") {
                target.prefs_changes = usize::try_from(count).unwrap_or(usize::MAX);
                applied += 1;
            }
            if let Some(count) = state_u64(observer, "last_prefs_sites") {
                target.last_prefs_sites = usize::try_from(count).unwrap_or(usize::MAX);
                applied += 1;
            }
            if let Some(changes) = state_array(observer, "enable_changes") {
                target.enable_changes = changes
                    .iter()
                    .take(4096)
                    .filter_map(serde_json::Value::as_bool)
                    .collect();
                applied += 1;
            }
        }
        {
            let mut registration = self.registration_state.borrow_mut();
            if let Some(names) = state_string_list(state, "registered_policy_names", 256) {
                applied += names.len();
                registration.registered_policy_names = names;
            }
            if let Some(ids) = state_string_list(state, "ensure_installed_ids", 256) {
                applied += ids.len();
                registration.ensure_installed_ids = ids;
            }
        }
        if let Some(attempted) = state_bool(state, "component_registration_attempted") {
            self.component_registration_attempted = attempted;
            applied += 1;
        }
        if let Some(version) = state.get("component_version") {
            *self.component_version.borrow_mut() = version.as_str().map(str::to_string);
            applied += 1;
        }
        applied
    }
}
