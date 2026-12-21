//! ProfileP3a — مقابل طبقة المتصفح في Brave التي تملك
//! `browser/p3a` و`browser/brave_stats` و`browser/metrics`
//! وتغذّي وحدات `components/p3a` و`components/p3a_utils`
//! بأحداث حقيقية (بدء، نافذة، ميزة، usage ping). قبل هذه
//! الموجة كانت الجزر الإحدى عشرة التالية مترجمة بلا
//! مستدعٍ تشغيلي: `brave_stats_updater`،
//! `brave_stats_updater_params`، `custom_attributes`،
//! `feature_usage`، `first_run_util`،
//! `histograms_braveizer`، `metric_config_utils`،
//! `metrics_reporting_util`، `p3a_core_metrics`،
//! `p3a_features`، `utils`.
//!
//! حدود صريحة (local-only): لا شبكة ولا رفع ولا وجهة
//! Brave في هذا الملف إطلاقًا — لا يُبنى رابط إرسال ولا
//! تُستعمل ثوابت وجهة Brave أو ترويسة مفتاحها. الـusage
//! ping يُجهَّز كـsnapshot محلي (معاينة نصية ببادئة
//! `onyx://` لا تُطلب أبدًا) ويُحفظ في prefs المحلية عند
//! إتمامه محليًا أو عند إبلاغ المضيف عن إتمام خدمة
//! مستقبلية خاصة بنا؛ حتى تقوم تلك الخدمة لا يخرج شيء.
//! الـhistograms والـprefs في ذاكرة الجلسة؛ تصدير الـprefs
//! بـ[`ProfileP3a::export_prefs`] واستيرادها عبر
//! [`ProfileP3aConfig::initial_prefs`] هو حد الحفظ الدائم
//! الذي يوصله الأب بملف البروفايل، وبلا توصيله لا نجاح
//! دائم مدّعى. مخزنا أيام الميزة (شهري/أسبوعي) تنفيذان
//! محليان بسيطان لحدّي `feature_usage` (أيام متميزة في
//! نافذة 30/7 أيام)، لا ترجمة `time_period_storage`
//! الأصلي؛ ووقت أول تشغيل على سطح المكتب يصل من المضيف
//! (ملف sentinel عنده)، وعلى Android من pref كما الأصل.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

use onyx_rust_p3a::bounds::{
    BaseFeature, Clock, CommandLine, DictValue, FeatureList, ListValue, PrefRegistrySimple,
    PrefService, Time, UmaHistogramBoundary, Value,
};
use onyx_rust_p3a::brave_stats_updater::{
    anonymous_stats_annotation, enable_brave_stats_updater, migrate_obsolete_local_state_prefs,
    on_server_ping_timer_fired_decision, on_simple_loader_complete_should_save_prefs,
    register_local_state_prefs, register_local_state_prefs_for_migration,
    BraveStatsUpdaterObserver, ServerPingTimerDecision,
    K_UPDATE_SERVER_PERIODIC_PING_FREQUENCY_SECONDS, K_UPDATE_SERVER_STARTUP_PING_DELAY_SECONDS,
};
use onyx_rust_p3a::brave_stats_updater_params::{
    is_headless_or_automation_mode, BraveStatsUpdaterParams, SerpMetricType,
    SerpMetricsAllProfilesAggregator,
};
use onyx_rust_p3a::custom_attributes::set_custom_attribute;
use onyx_rust_p3a::event_relay::{EventRelay, EventRelayObserver};
use onyx_rust_p3a::feature_usage::{
    maybe_record_feature_existing_usage_timestamp, record_feature_days_in_month_used,
    record_feature_days_in_month_used_at, record_feature_days_in_week_used,
    record_feature_last_usage_time_metric, record_feature_new_user_returning, record_feature_usage,
    record_feature_usage_at, register_feature_usage_prefs, MonthlyStorage, WeeklyStorage,
};
use onyx_rust_p3a::first_run_util::{
    get_first_run_time, is_first_run, AndroidFirstRunState, FirstRunSentinel,
    K_REFERRAL_ANDROID_FIRST_RUN_TIMESTAMP,
};
use onyx_rust_p3a::histograms_braveizer::{do_histogram_bravetization, K_BRAVEZATION_HISTOGRAMS};
use onyx_rust_p3a::metric_config::MetricConfig;
use onyx_rust_p3a::metric_config_utils::{get_base_log_type_for_histogram, get_base_metric_config};
use onyx_rust_p3a::metric_log_type::MetricLogType;
use onyx_rust_p3a::metrics_reporting_util::{
    get_default_pref_value_for_metrics_reporting, should_show_crash_report_permission_ask_dialog,
    Channel, K_DONT_ASK_FOR_CRASH_REPORTING,
};
use onyx_rust_p3a::p3a_core_metrics::{
    get_pref_name_for_profile, on_browser_activated, on_browser_created, register_prefs,
    update_p3a_values, window_usage_bucket, BraveWindowTrackerInstance, ProfileTraits,
    WindowUsageStats, K_WINDOW_USAGE_P3A_INTERVAL_MINUTES,
};
use onyx_rust_p3a::p3a_features::is_constellation_enclave_attestation_enabled;
use onyx_rust_p3a::utils::record_value_if_greater;

/// اسم pref رمز الإحالة كما يقرأه
/// `brave_stats_updater_params`؛ التسجيل والضبط هنا حتى
/// يصل المضيف لقيمته بلا لمس داخل الجزيرة.
const K_REFERRAL_PROMO_CODE: &str = "brave.referral.promo_code";
/// اسم pref آخر فحص يومي كما يكتبه `save_prefs` في
/// جزيرة المعاملات؛ قراءته هنا لقرار مؤقت الـping.
const K_LAST_CHECK_YMD: &str = "brave.stats.last_check_ymd";

// ---------------------------------------------------------------- prefs

/// خدمة prefs محلية للبروفايل: افتراضيات مسجلة وقيم
/// مستخدم، بحدّي `PrefRegistrySimple`/`PrefService`
/// المترجمين. بديل الاختبار داخل كريت p3a خاص بها،
/// فهذه نسخة المضيف الحقيقية القابلة للتصدير/الاستيراد.
#[derive(Debug, Default)]
pub struct LocalPrefService {
    defaults: BTreeMap<String, Value>,
    user: BTreeMap<String, Value>,
    empty_dict: DictValue,
}

impl LocalPrefService {
    fn value(&self, path: &str) -> Option<&Value> {
        self.user.get(path).or_else(|| self.defaults.get(path))
    }
    /// هل سُجّل الـpref (بافتراضي) في هذه الخدمة؟
    pub fn is_registered(&self, path: &str) -> bool {
        self.defaults.contains_key(path)
    }
    /// قيم المستخدم فقط، للحفظ الدائم عند المضيف.
    pub fn export_user_values(&self) -> BTreeMap<String, Value> {
        self.user.clone()
    }
    /// استيراد قيم مستخدم محفوظة سابقًا.
    pub fn import_user_values(&mut self, values: BTreeMap<String, Value>) {
        self.user.extend(values);
    }
}

impl PrefRegistrySimple for LocalPrefService {
    fn register_dictionary_pref(&mut self, path: &str, default_value: DictValue) {
        self.defaults
            .insert(path.to_string(), Value::Dict(default_value));
    }
    fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
        self.defaults
            .insert(path.to_string(), Value::Bool(default_value));
    }
    fn register_string_pref(&mut self, path: &str, default_value: &str) {
        self.defaults
            .insert(path.to_string(), Value::String(default_value.to_string()));
    }
    fn register_integer_pref(&mut self, path: &str, default_value: i32) {
        self.defaults
            .insert(path.to_string(), Value::Int(i64::from(default_value)));
    }
    fn register_time_pref(&mut self, path: &str, default_value: Time) {
        self.defaults
            .insert(path.to_string(), Value::Time(default_value));
    }
    fn register_list_pref(&mut self, path: &str) {
        self.defaults
            .insert(path.to_string(), Value::List(ListValue::new()));
    }
}

impl PrefService for LocalPrefService {
    fn get_dict(&self, path: &str) -> &DictValue {
        match self.value(path) {
            Some(Value::Dict(dict)) => dict,
            _ => &self.empty_dict,
        }
    }
    fn get_boolean(&self, path: &str) -> bool {
        matches!(self.value(path), Some(Value::Bool(true)))
    }
    fn set_boolean(&mut self, path: &str, value: bool) {
        self.user.insert(path.to_string(), Value::Bool(value));
    }
    fn get_string(&self, path: &str) -> String {
        match self.value(path) {
            Some(Value::String(value)) => value.clone(),
            _ => String::new(),
        }
    }
    fn set_string(&mut self, path: &str, value: &str) {
        self.user
            .insert(path.to_string(), Value::String(value.to_string()));
    }
    fn get_integer(&self, path: &str) -> i32 {
        match self.value(path) {
            Some(Value::Int(value)) => i32::try_from(*value).unwrap_or(i32::MAX),
            _ => 0,
        }
    }
    fn set_integer(&mut self, path: &str, value: i32) {
        self.user
            .insert(path.to_string(), Value::Int(i64::from(value)));
    }
    fn get_time(&self, path: &str) -> Time {
        match self.value(path) {
            Some(Value::Time(value)) => *value,
            _ => Time::NULL,
        }
    }
    fn set_time(&mut self, path: &str, value: Time) {
        self.user.insert(path.to_string(), Value::Time(value));
    }
    fn has_pref_path(&self, path: &str) -> bool {
        self.user.contains_key(path)
    }
    fn scoped_dict_pref_update(&mut self, path: &str) -> &mut DictValue {
        if !matches!(self.user.get(path), Some(Value::Dict(_))) {
            let default = match self.defaults.get(path) {
                Some(Value::Dict(dict)) => dict.clone(),
                _ => DictValue::new(),
            };
            self.user.insert(path.to_string(), Value::Dict(default));
        }
        match self.user.get_mut(path) {
            Some(Value::Dict(dict)) => dict,
            _ => unreachable!("dict pref just inserted"),
        }
    }
    fn clear_pref(&mut self, path: &str) {
        self.user.remove(path);
    }
}

// ------------------------------------------------------------ histogram

/// مسجّل histograms محلي: يحتفظ بالعينات بترتيبها وحدّ
/// كل مقياس، بلا أي وجهة إرسال.
#[derive(Debug, Default)]
pub struct LocalHistogramRecorder {
    samples: BTreeMap<String, Vec<i32>>,
    exclusive_max: BTreeMap<String, i32>,
}

impl LocalHistogramRecorder {
    /// العينات المسجلة محليًا (اسم histogram ← عينات).
    pub fn recorded_samples(&self) -> BTreeMap<String, Vec<i32>> {
        self.samples.clone()
    }
}

impl UmaHistogramBoundary for LocalHistogramRecorder {
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, exclusive_max: i32) {
        self.samples
            .entry(name.to_string())
            .or_default()
            .push(sample);
        self.exclusive_max.insert(name.to_string(), exclusive_max);
    }
}

// ------------------------------------------------------- حدود المضيف

/// ساعة الخدمة: نظام حقيقية، أو وقت مضبوط يمرره المضيف
/// (مؤقتات/اختبارات) بدل قراءة ساعة النظام.
#[derive(Debug, Clone, Copy)]
enum ServiceClock {
    System,
    Fixed(Time),
}
impl Clock for ServiceClock {
    fn now(&self) -> Time {
        match self {
            ServiceClock::System => Time::now(),
            ServiceClock::Fixed(now) => *now,
        }
    }
}

/// قائمة features المضيف: تجاوزات صريحة بالاسم، وإلا
/// افتراضي تعريف الـfeature المترجم نفسه.
#[derive(Debug, Default)]
struct ShellFeatureList {
    overrides: BTreeMap<String, bool>,
}
impl FeatureList for ShellFeatureList {
    fn is_enabled(&self, feature: &BaseFeature) -> bool {
        self.overrides
            .get(feature.name)
            .copied()
            .unwrap_or(feature.enabled_by_default)
    }
}

/// سطر أوامر المضيف بقدر مفاتيحه التي تقرأها الجزر.
#[derive(Debug, Default)]
struct ShellCommandLine {
    switches: BTreeMap<String, String>,
}
impl CommandLine for ShellCommandLine {
    fn has_switch(&self, name: &str) -> bool {
        self.switches.contains_key(name)
    }
    fn get_switch_value_ascii(&self, name: &str) -> String {
        self.switches.get(name).cloned().unwrap_or_default()
    }
}

/// sentinel أول تشغيل سطح المكتب كما يسلّمه المضيف
/// (وقت إنشاء ملف الـsentinel في مجلد البروفايل).
#[derive(Debug, Clone, Copy)]
struct ShellFirstRunSentinel {
    creation_time: Time,
    is_first_run: bool,
}
impl FirstRunSentinel for ShellFirstRunSentinel {
    fn get_first_run_sentinel_creation_time(&self) -> Time {
        self.creation_time
    }
    fn is_chrome_first_run(&self) -> bool {
        self.is_first_run
    }
}

/// مخزن السمات المخصصة: مراقب `EventRelay` الدائم في
/// الخدمة؛ المسح بقيمة فارغة يخزّن فارغًا كما الأصل.
#[derive(Debug, Default)]
struct CustomAttributeStore {
    attributes: BTreeMap<String, Option<String>>,
}
impl EventRelayObserver for CustomAttributeStore {
    fn on_custom_attribute_set(&mut self, attribute_name: &str, attribute_value: Option<&str>) {
        self.attributes.insert(
            attribute_name.to_string(),
            attribute_value.map(str::to_string),
        );
    }
}

/// مراقب إتمام الـusage ping داخل الخدمة: عدّاد مرات
/// الإتمام المحلي/المبلَّغ، بواجهة المراقب المترجمة.
#[derive(Debug, Default)]
struct UsagePingObserver {
    fired_count: usize,
}
impl BraveStatsUpdaterObserver for UsagePingObserver {
    fn on_stats_ping_fired(&mut self) {
        self.fired_count += 1;
    }
}

/// عدّات بحث الأمس/الفترة البائتة كما يسلّمها المضيف
/// من مجمّع SERP؛ بلا تسليم تبقى صفرًا ولا تُضمَّن إلا
/// إن فعّل المضيف تضمينها في الإعدادات.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SearchCounts {
    pub brave: usize,
    pub google: usize,
    pub other: usize,
    pub stale: usize,
}
struct ShellSerpAggregator(SearchCounts);
impl SerpMetricsAllProfilesAggregator for ShellSerpAggregator {
    fn get_search_count_for_yesterday(
        &self,
        metric_type: SerpMetricType,
        _last_reported_at: Option<Time>,
    ) -> usize {
        match metric_type {
            SerpMetricType::KBrave => self.0.brave,
            SerpMetricType::KGoogle => self.0.google,
            SerpMetricType::KOther => self.0.other,
            SerpMetricType::KUndefined => 0,
        }
    }
    fn get_search_count_for_stale_period(&self, _last_reported_at: Option<Time>) -> usize {
        self.0.stale
    }
}

/// مخزن أيام متميزة محلي لحدّي التخزين الشهري/الأسبوعي
/// في `feature_usage` (انظر حدود رأس الملف).
#[derive(Debug, Default)]
struct DayWindowStorage {
    days: BTreeMap<Time, u64>,
}
impl DayWindowStorage {
    fn replace_if_greater(&mut self, date: Time, value: u64) {
        let day = date.local_midnight();
        let entry = self.days.entry(day).or_insert(0);
        if value > *entry {
            *entry = value;
        }
    }
    fn sum_within_days(&self, now: Time, window_days: i64) -> u64 {
        self.days
            .iter()
            .filter(|(day, _)| {
                let age = (now - **day).in_days();
                (0..window_days).contains(&age)
            })
            .map(|(_, value)| *value)
            .sum()
    }
}
impl MonthlyStorage for DayWindowStorage {
    fn replace_if_greater_for_date(&mut self, date: Time, value: u64) {
        self.replace_if_greater(date, value);
    }
    fn get_monthly_sum(&self, now: Time) -> u64 {
        self.sum_within_days(now, 30)
    }
}
impl WeeklyStorage for DayWindowStorage {
    fn replace_todays_value_if_greater(&mut self, now: Time, value: u64) {
        self.replace_if_greater(now, value);
    }
    fn get_weekly_sum(&self, now: Time) -> u64 {
        self.sum_within_days(now, 7)
    }
}

// ------------------------------------------------------------- إعدادات

/// إعدادات بناء الخدمة كما يسلّمها المضيف عند فتح
/// البروفايل؛ الافتراضيات قرارات محلية صريحة لا وجهات.
#[derive(Debug, Clone)]
pub struct ProfileP3aConfig {
    /// قناة البناء لقرار افتراضي تقارير المقاييس.
    pub channel: Channel,
    /// علامة Brave Origin (تطفئ المحدّث والافتراضي).
    pub is_brave_origin_branded: bool,
    /// هل حوار إذن تقارير الأعطال مبني في هذه المنصة؟
    pub enable_crash_dialog: bool,
    /// هل سياسة مؤسسية تدير تقارير المقاييس؟
    pub metrics_reporting_policy_managed: bool,
    /// قيمة إعداد تقارير المقاييس إن ضبطها المستخدم؛
    /// `None` تعني افتراضي القناة المترجم.
    pub metrics_reporting_enabled: Option<bool>,
    /// إعداد الإحصاءات (usage ping) من صفحة الإعدادات.
    pub stats_reporting_enabled: bool,
    /// معرّف المنصة النصي لمعاملات الـping المحلية.
    pub platform_id: String,
    /// اسم القناة النصي لمعاملات الـping المحلية.
    pub channel_name: String,
    /// إصدار المتصفح الكامل لمعاملات الـping المحلية.
    pub version: String,
    /// وضع headless كما يعرفه المضيف.
    pub headless_mode: bool,
    /// مفاتيح سطر الأوامر (اسم ← قيمة).
    pub switches: BTreeMap<String, String>,
    /// تجاوزات features بالاسم النصي.
    pub feature_overrides: BTreeMap<String, bool>,
    /// وقت sentinel أول تشغيل (سطح المكتب)؛ الفارغ يعني
    /// بروفايل جديدًا يبدأ الآن.
    pub first_run_sentinel_time: Time,
    /// هل هذا أول تشغيل بحسب sentinel المضيف؟
    pub is_first_run_sentinel: bool,
    /// فرع Android لأول تشغيل (pref بدل sentinel).
    pub android: bool,
    /// تسجيل/ترحيل pref محفظة Brave المهجور.
    pub enable_brave_wallet_migration: bool,
    /// تضمين عدّات SERP في snapshot الـping المحلي.
    pub serp_metrics_enabled: bool,
    /// prefs مستخدم محفوظة من جلسة سابقة.
    pub initial_prefs: BTreeMap<String, Value>,
    /// وقت مضبوط بدل ساعة النظام (مؤقتات/اختبارات).
    pub now_override: Option<Time>,
}

impl Default for ProfileP3aConfig {
    fn default() -> Self {
        ProfileP3aConfig {
            channel: Channel::Stable,
            is_brave_origin_branded: false,
            enable_crash_dialog: !cfg!(target_os = "android"),
            metrics_reporting_policy_managed: false,
            metrics_reporting_enabled: None,
            stats_reporting_enabled: true,
            platform_id: std::env::consts::OS.to_string(),
            channel_name: "stable".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            headless_mode: false,
            switches: BTreeMap::new(),
            feature_overrides: BTreeMap::new(),
            first_run_sentinel_time: Time::NULL,
            is_first_run_sentinel: false,
            android: cfg!(target_os = "android"),
            enable_brave_wallet_migration: true,
            serp_metrics_enabled: false,
            initial_prefs: BTreeMap::new(),
            now_override: None,
        }
    }
}

/// مواصفة مقاييس استعمال ميزة واحدة: أسماء prefs
/// وhistograms كما يعرّفها صاحب الميزة في المضيف
/// (ثوابت عنده)، والخدمة تسجّل وتغذّي جزيرة
/// `feature_usage` بها.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureUsageSpec {
    pub key: &'static str,
    pub first_use_pref: &'static str,
    pub last_use_pref: &'static str,
    pub used_second_day_pref: &'static str,
    pub days_in_month_pref: &'static str,
    pub days_in_week_pref: &'static str,
    pub new_user_returning_histogram: &'static str,
    pub days_in_month_histogram: &'static str,
    pub days_in_week_histogram: &'static str,
    pub last_usage_histogram: &'static str,
}

/// نتيجة حدث بدء المتصفح.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartupOutcome {
    pub is_first_run: bool,
    pub first_run_time: Time,
    pub metrics_reporting_enabled: bool,
    pub metrics_reporting_default: bool,
    pub should_ask_crash_reporting: bool,
    pub constellation_enclave_attestation_enabled: bool,
}

/// Snapshot usage ping محلي مجهَّز: معاملات الجزيرة
/// بقيمها، ومعاينة نصية ببادئة داخلية لا تُطلب أبدًا،
/// وسمات مخصصة وقت التجهيز. لا وجهة إرسال فيه.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsagePingSnapshot {
    pub prepared_at: Time,
    pub daily: String,
    pub weekly: String,
    pub monthly: String,
    pub first_check: String,
    pub week_of_installation: String,
    pub date_of_installation: String,
    pub referral_code: String,
    pub reference_time: Time,
    pub local_preview: String,
    pub custom_attributes: BTreeMap<String, Option<String>>,
}

/// نتيجة مؤقت usage ping (بدء بعد التأخير أو دوري).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsagePingOutcome {
    /// سُجّل فحص اليوم محليًا من قبل؛ لا شيء جديد.
    AlreadyRecordedToday,
    /// الإحصاءات معطلة بالإعداد؛ لا snapshot ولا حفظ.
    ReportingDisabled,
    /// المحدّث نفسه معطّل بشرط البناء (Brave Origin).
    UpdaterDisabled,
    /// جُهّز snapshot محلي بانتظار إتمام محلي/خدمتنا.
    PreparedLocalSnapshot,
}

/// تصنيف مقياس بحسب جداول الإعداد الأساسية المترجمة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetricClassification {
    pub log_type: Option<MetricLogType>,
    pub config: Option<MetricConfig>,
}

/// مدخل تقرير المقاييس المحلي لصفحة إعدادات/تشخيص.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalMetricEntry {
    pub name: String,
    pub samples: Vec<i32>,
    pub exclusive_max: i32,
    pub log_type: Option<MetricLogType>,
    pub config: Option<MetricConfig>,
}

// -------------------------------------------------------------- الخدمة

/// خدمة P3A/إحصاءات البروفايل: تملك الـprefs ومسجّل
/// الـhistograms وحالة النوافذ والميزات والـping
/// المعلّق، وتستقبل أحداث المضيف.
pub struct ProfileP3a {
    config: ProfileP3aConfig,
    clock: ServiceClock,
    prefs: LocalPrefService,
    histogram: LocalHistogramRecorder,
    feature_list: ShellFeatureList,
    command_line: ShellCommandLine,
    android_first_run: AndroidFirstRunState,
    first_run_time: Time,
    is_first_run: bool,
    metrics_reporting_enabled: bool,
    window_tracker: BraveWindowTrackerInstance,
    custom_attributes: CustomAttributeStore,
    monthly_storage: BTreeMap<String, DayWindowStorage>,
    weekly_storage: BTreeMap<String, DayWindowStorage>,
    registered_features: Vec<&'static str>,
    search_counts: SearchCounts,
    pending_params: Option<BraveStatsUpdaterParams>,
    pending_snapshot: Option<UsagePingSnapshot>,
    last_snapshot: Option<UsagePingSnapshot>,
    ping_observer: UsagePingObserver,
}

impl std::fmt::Debug for ProfileP3a {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileP3a")
            .field("is_first_run", &self.is_first_run)
            .field("histograms", &self.histogram.samples.len())
            .field("pending_ping", &self.pending_snapshot.is_some())
            .finish_non_exhaustive()
    }
}

impl Default for ProfileP3a {
    fn default() -> Self {
        Self::new()
    }
}

impl ProfileP3a {
    /// خدمة بافتراضيات المضيف المحلية وساعة النظام.
    pub fn new() -> Self {
        Self::with_config(ProfileP3aConfig::default())
    }

    /// بناء الخدمة عند فتح البروفايل: تسجيل prefs
    /// الجزر كلها بترتيبها، استيراد المحفوظ، ترحيل
    /// المهجور، وحسم أول تشغيل بفرع المنصة.
    pub fn with_config(config: ProfileP3aConfig) -> Self {
        let clock = match config.now_override {
            Some(now) => ServiceClock::Fixed(now),
            None => ServiceClock::System,
        };
        let now = clock.now();
        let mut prefs = LocalPrefService::default();
        register_local_state_prefs(&mut prefs);
        register_local_state_prefs_for_migration(&mut prefs, config.enable_brave_wallet_migration);
        register_prefs(&mut prefs);
        prefs.register_boolean_pref(K_DONT_ASK_FOR_CRASH_REPORTING, false);
        prefs.register_time_pref(K_REFERRAL_ANDROID_FIRST_RUN_TIMESTAMP, Time::NULL);
        prefs.register_string_pref(K_REFERRAL_PROMO_CODE, "");
        prefs.import_user_values(config.initial_prefs.clone());
        migrate_obsolete_local_state_prefs(&mut prefs, config.enable_brave_wallet_migration);

        let mut android_first_run = AndroidFirstRunState::default();
        let (first_run_time, is_first_run) = if config.android {
            let time = android_first_run.get_first_run_time_android(Some(&mut prefs), now);
            let first = android_first_run.is_first_run_android(&mut prefs, now);
            (time, first)
        } else {
            let sentinel = ShellFirstRunSentinel {
                creation_time: if config.first_run_sentinel_time.is_null() {
                    now
                } else {
                    config.first_run_sentinel_time
                },
                is_first_run: config.is_first_run_sentinel
                    || config.first_run_sentinel_time.is_null(),
            };
            (get_first_run_time(&sentinel), is_first_run(&sentinel))
        };

        let metrics_reporting_enabled = config.metrics_reporting_enabled.unwrap_or_else(|| {
            get_default_pref_value_for_metrics_reporting(
                config.channel,
                config.is_brave_origin_branded,
            )
        });

        ProfileP3a {
            feature_list: ShellFeatureList {
                overrides: config.feature_overrides.clone(),
            },
            command_line: ShellCommandLine {
                switches: config.switches.clone(),
            },
            config,
            clock,
            prefs,
            histogram: LocalHistogramRecorder::default(),
            android_first_run,
            first_run_time,
            is_first_run,
            metrics_reporting_enabled,
            window_tracker: BraveWindowTrackerInstance::default(),
            custom_attributes: CustomAttributeStore::default(),
            monthly_storage: BTreeMap::new(),
            weekly_storage: BTreeMap::new(),
            registered_features: Vec::new(),
            search_counts: SearchCounts::default(),
            pending_params: None,
            pending_snapshot: None,
            last_snapshot: None,
            ping_observer: UsagePingObserver::default(),
        }
    }

    fn now(&self) -> Time {
        self.clock.now()
    }

    /// ضبط وقت الخدمة (مؤقت المضيف/اختبار) بدل ساعة
    /// النظام؛ `None` يعيد ساعة النظام.
    pub fn set_now_override(&mut self, now: Option<Time>) {
        self.clock = match now {
            Some(now) => ServiceClock::Fixed(now),
            None => ServiceClock::System,
        };
    }

    // -------------------------------------------------- جدولة المؤقتات

    /// تأخير ping البدء بالثواني كما ثابت الجزيرة؛
    /// المضيف يجدول `on_usage_ping_timer` بعده.
    pub fn startup_ping_delay_seconds() -> i32 {
        K_UPDATE_SERVER_STARTUP_PING_DELAY_SECONDS
    }
    /// فاصل فحص الـping الدوري بالثواني كما ثابت الجزيرة.
    pub fn periodic_ping_interval_seconds() -> i32 {
        K_UPDATE_SERVER_PERIODIC_PING_FREQUENCY_SECONDS
    }
    /// فاصل تحديث مقاييس استعمال النوافذ بالدقائق.
    pub fn window_usage_interval_minutes() -> usize {
        K_WINDOW_USAGE_P3A_INTERVAL_MINUTES
    }

    // -------------------------------------------------------- البدء

    /// حدث بدء المتصفح: إنشاء متعقب النوافذ وتسجيل
    /// قيم P3A الأساسية فورًا كما منشئ الأصل، وإرجاع
    /// قرارات البدء للمضيف (أول تشغيل/تقارير/حوار).
    pub fn on_startup(&mut self) -> StartupOutcome {
        if !self.window_tracker.has_instance() {
            self.window_tracker.create_instance();
        }
        self.on_window_usage_timer();
        StartupOutcome {
            is_first_run: self.is_first_run,
            first_run_time: self.first_run_time,
            metrics_reporting_enabled: self.metrics_reporting_enabled,
            metrics_reporting_default: self.metrics_reporting_default(),
            should_ask_crash_reporting: self.should_ask_crash_reporting(),
            constellation_enclave_attestation_enabled: self
                .constellation_enclave_attestation_enabled(),
        }
    }

    /// حدث إغلاق المتصفح: مسح مفردة متعقب النوافذ إن
    /// وجدت (بلا بلوغ فحص الجزيرة الصارم بلا مفردة).
    pub fn on_shutdown(&mut self) -> bool {
        if self.window_tracker.has_instance() {
            self.window_tracker.clear_instance();
            true
        } else {
            false
        }
    }

    pub fn is_first_run(&self) -> bool {
        self.is_first_run
    }
    pub fn first_run_time(&self) -> Time {
        self.first_run_time
    }
    /// إعادة حسم أول تشغيل Android من الـpref (بعد
    /// استيراد prefs مثلًا)؛ على سطح المكتب تعيد قيمة
    /// الـsentinel المحسومة عند البناء.
    pub fn refresh_android_first_run(&mut self) -> bool {
        if self.config.android {
            let now = self.now();
            self.is_first_run = self
                .android_first_run
                .is_first_run_android(&mut self.prefs, now);
            self.first_run_time = self
                .android_first_run
                .get_first_run_time_android(Some(&mut self.prefs), now);
        }
        self.is_first_run
    }

    // ------------------------------------------- تقارير المقاييس/أعطال

    /// افتراضي تقارير المقاييس لقناة البناء الحالية.
    pub fn metrics_reporting_default(&self) -> bool {
        get_default_pref_value_for_metrics_reporting(
            self.config.channel,
            self.config.is_brave_origin_branded,
        )
    }
    pub fn metrics_reporting_enabled(&self) -> bool {
        self.metrics_reporting_enabled
    }
    /// حدث تغيير إعداد تقارير المقاييس من الإعدادات.
    pub fn set_metrics_reporting_enabled(&mut self, enabled: bool) {
        self.metrics_reporting_enabled = enabled;
    }
    /// هل يُعرض حوار إذن تقارير الأعطال الآن؟ بقرار
    /// الجزيرة وفحوصه بترتيبها.
    pub fn should_ask_crash_reporting(&self) -> bool {
        should_show_crash_report_permission_ask_dialog(
            self.config.enable_crash_dialog,
            self.prefs.get_boolean(K_DONT_ASK_FOR_CRASH_REPORTING),
            self.config.metrics_reporting_policy_managed,
            self.metrics_reporting_enabled,
        )
    }
    /// حدث إغلاق حوار الأعطال؛ «لا تسأل مجددًا» تُحفظ
    /// في pref الجزيرة نفسه.
    pub fn on_crash_reporting_ask_dismissed(&mut self, dont_ask_again: bool) {
        if dont_ask_again {
            self.prefs.set_boolean(K_DONT_ASK_FOR_CRASH_REPORTING, true);
        }
    }

    // ---------------------------------------------------- features

    /// هل تحقق Constellation مفعّل بقائمة features
    /// المضيف؟ بوابة أي رفع مستقبلي لخدمتنا؛ محليًا
    /// لا رفع فيبقى قرارًا معروضًا للمضيف/الإعدادات.
    pub fn constellation_enclave_attestation_enabled(&self) -> bool {
        is_constellation_enclave_attestation_enabled(&self.feature_list)
    }
    /// تجاوز feature بالاسم من المضيف؛ `None` يمسحه
    /// فيعود افتراضي التعريف المترجم.
    pub fn set_feature_override(&mut self, name: &str, enabled: Option<bool>) {
        match enabled {
            Some(enabled) => {
                self.feature_list
                    .overrides
                    .insert(name.to_string(), enabled);
            }
            None => {
                self.feature_list.overrides.remove(name);
            }
        }
    }

    // ------------------------------------------------------ نوافذ

    /// حدث إنشاء نافذة/بروفايل بصفاته (incognito/
    /// enterprise/Tor) كما مراقب الأصل.
    pub fn on_window_created(&mut self, profile: ProfileTraits) {
        let clock = self.clock;
        on_browser_created(&clock, &mut self.prefs, profile);
    }
    /// حدث تفعيل نافذة بصفات بروفايلها.
    pub fn on_window_activated(&mut self, profile: ProfileTraits) {
        let clock = self.clock;
        on_browser_activated(&clock, &mut self.prefs, profile);
    }
    /// مؤقت استعمال النوافذ: تسجيل قيمتي incognito/Tor
    /// الأساسيتين في المسجّل المحلي.
    pub fn on_window_usage_timer(&mut self) {
        let clock = self.clock;
        update_p3a_values(&clock, &mut self.histogram, &self.prefs);
    }
    /// دلو آخر استعمال incognito الحالي بقرار الجزيرة.
    pub fn last_incognito_usage_bucket(&self) -> WindowUsageStats {
        let traits = ProfileTraits {
            is_incognito_profile: true,
            is_enterprise_isolated_mode_profile: false,
            is_tor: false,
        };
        let time = get_pref_name_for_profile(traits)
            .map(|pref| self.prefs.get_time(pref))
            .unwrap_or(Time::NULL);
        window_usage_bucket(time, self.now())
    }

    /// حدث histogram من محرك Chromium: إن كان من قائمة
    /// التحويل المترجمة حُوّل لمقياس Brave المحلي
    /// وأعيد `true`، وإلا تُرك وأعيد `false`.
    pub fn on_chromium_histogram(&mut self, name: &str, sample: i32) -> bool {
        if !K_BRAVEZATION_HISTOGRAMS.contains(&name) {
            return false;
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        name.hash(&mut hasher);
        do_histogram_bravetization(&mut self.histogram, name, hasher.finish(), sample);
        true
    }
    /// حدث تغيّر عدد النوافذ.
    pub fn on_window_count_changed(&mut self, count: i32) {
        self.on_chromium_histogram("Tabs.WindowCount", count);
    }
    /// حدث تغيّر عدد التبويبات.
    pub fn on_tab_count_changed(&mut self, count: i32) {
        self.on_chromium_histogram("Tabs.TabCount", count);
    }
    /// حدث تحميل تبويبات بعددها (صيغة per-load).
    pub fn on_tab_count_per_load(&mut self, count: i32) {
        self.on_chromium_histogram("Tabs.TabCountPerLoad", count);
    }
    /// حدث تغيّر عدد الإضافات المحمّلة.
    pub fn on_extension_count_changed(&mut self, count: i32) {
        self.on_chromium_histogram("Extensions.LoadExtension", count);
    }

    // -------------------------------------------------------- ميزات

    fn ensure_feature_registered(&mut self, spec: FeatureUsageSpec) {
        if !self.registered_features.contains(&spec.key) {
            register_feature_usage_prefs(
                &mut self.prefs,
                Some(spec.first_use_pref),
                Some(spec.last_use_pref),
                Some(spec.used_second_day_pref),
                Some(spec.days_in_month_pref),
                Some(spec.days_in_week_pref),
            );
            self.registered_features.push(spec.key);
        }
        self.monthly_storage
            .entry(spec.key.to_string())
            .or_default();
        self.weekly_storage.entry(spec.key.to_string()).or_default();
    }

    /// حدث استعمال ميزة الآن: تحديث أول/آخر استعمال
    /// وإضافة اليوم لمخزني الأيام، بلا إصدار histogram
    /// (الإصدار دوري بـ[`ProfileP3a::record_feature_metrics`]).
    pub fn on_feature_used(&mut self, spec: FeatureUsageSpec) {
        self.ensure_feature_registered(spec);
        let clock = self.clock;
        record_feature_usage(
            &clock,
            &mut self.prefs,
            Some(spec.first_use_pref),
            spec.last_use_pref,
        );
        let monthly = self
            .monthly_storage
            .get_mut(spec.key)
            .expect("storage ensured");
        record_feature_days_in_month_used(
            &clock,
            &mut self.histogram,
            monthly,
            &mut self.prefs,
            true,
            spec.last_use_pref,
            spec.days_in_month_pref,
            spec.days_in_month_histogram,
            false,
        );
        let weekly = self
            .weekly_storage
            .get_mut(spec.key)
            .expect("storage ensured");
        // إضافة اليوم للمخزن الأسبوعي بلا إصدار: الدالة
        // تصدر إن المجموع موجب، فنضيف مباشرة عبر حدّها
        // ونترك الإصدار للدوري.
        weekly.replace_todays_value_if_greater(clock.now(), 1);
    }

    /// حدث استعمال ميزة بوقت خارجي (استيراد/تأريخ):
    /// صيغة الوقت الصريح من الجزيرة للمخزن الشهري أيضًا.
    pub fn on_feature_used_at(&mut self, spec: FeatureUsageSpec, used_at: Time) {
        self.ensure_feature_registered(spec);
        record_feature_usage_at(
            &mut self.prefs,
            Some(spec.first_use_pref),
            spec.last_use_pref,
            used_at,
        );
        let clock = self.clock;
        let monthly = self
            .monthly_storage
            .get_mut(spec.key)
            .expect("storage ensured");
        record_feature_days_in_month_used_at(
            &clock,
            &mut self.histogram,
            monthly,
            &mut self.prefs,
            used_at,
            spec.last_use_pref,
            spec.days_in_month_pref,
            spec.days_in_month_histogram,
            false,
        );
        let weekly = self
            .weekly_storage
            .get_mut(spec.key)
            .expect("storage ensured");
        weekly.replace_todays_value_if_greater(used_at, 1);
    }

    /// ترحيل طابع استعمال خارجي سابق لوجود هذه الأداة.
    pub fn on_feature_existing_usage(&mut self, spec: FeatureUsageSpec, external_last_use: Time) {
        self.ensure_feature_registered(spec);
        maybe_record_feature_existing_usage_timestamp(
            &mut self.prefs,
            spec.first_use_pref,
            spec.last_use_pref,
            external_last_use,
        );
    }

    /// إصدار مقاييس استعمال ميزة دوريًا: عودة مستخدم
    /// جديد، أيام الشهر، أيام الأسبوع، آخر استعمال —
    /// كلها في المسجّل المحلي بفروع الجزيرة.
    pub fn record_feature_metrics(&mut self, spec: FeatureUsageSpec) {
        self.ensure_feature_registered(spec);
        let clock = self.clock;
        record_feature_new_user_returning(
            &clock,
            &mut self.histogram,
            &mut self.prefs,
            spec.first_use_pref,
            spec.last_use_pref,
            spec.used_second_day_pref,
            spec.new_user_returning_histogram,
            true,
            false,
        );
        let monthly = self
            .monthly_storage
            .get_mut(spec.key)
            .expect("storage ensured");
        record_feature_days_in_month_used(
            &clock,
            &mut self.histogram,
            monthly,
            &mut self.prefs,
            false,
            spec.last_use_pref,
            spec.days_in_month_pref,
            spec.days_in_month_histogram,
            true,
        );
        let weekly = self
            .weekly_storage
            .get_mut(spec.key)
            .expect("storage ensured");
        record_feature_days_in_week_used(
            &clock,
            &mut self.histogram,
            weekly,
            false,
            spec.days_in_week_pref,
            spec.days_in_week_histogram,
        );
        record_feature_last_usage_time_metric(
            &clock,
            &mut self.histogram,
            &mut self.prefs,
            spec.last_use_pref,
            spec.last_usage_histogram,
            false,
        );
    }

    // ------------------------------------------- سمات/مقاييس رتيبة

    /// ضبط/مسح سمة مخصصة عبر مرحّل الأحداث لمراقب
    /// الخدمة؛ تدخل snapshot الـping المحلي التالي.
    pub fn set_custom_attribute(&mut self, name: &str, value: Option<&str>) {
        let mut relay = EventRelay::new();
        relay.add_observer(&mut self.custom_attributes);
        set_custom_attribute(&mut relay, name, value);
    }
    /// السمات المخصصة الحالية (الممسوحة فارغة القيمة).
    pub fn custom_attributes(&self) -> BTreeMap<String, Option<String>> {
        self.custom_attributes.attributes.clone()
    }

    /// تسجيل قيمة رتيبة لا تُسجَّل إلا إن فاقت آخر قيمة
    /// محفوظة في prefها (أداة `utils` كما يستدعيها
    /// أصحاب المقاييس في الأصل)؛ يعيد هل سُجّلت عينة.
    pub fn record_monotonic_metric(
        &mut self,
        histogram_name: &str,
        pref_name: &str,
        value: i32,
        enumeration_size: i32,
    ) -> bool {
        if !self.prefs.is_registered(pref_name) {
            self.prefs.register_integer_pref(pref_name, 0);
        }
        let before = self
            .histogram
            .samples
            .get(histogram_name)
            .map_or(0, Vec::len);
        record_value_if_greater(
            &mut self.histogram,
            value,
            enumeration_size,
            histogram_name,
            pref_name,
            Some(&mut self.prefs),
        );
        self.histogram
            .samples
            .get(histogram_name)
            .map_or(0, Vec::len)
            > before
    }

    // ------------------------------------------------- تصنيف/تقرير

    /// تصنيف مقياس من جداول الإعداد الأساسية: نوع
    /// سجلّه وإعداده إن وجدا.
    pub fn metric_classification(&self, histogram_name: &str) -> MetricClassification {
        MetricClassification {
            log_type: get_base_log_type_for_histogram(histogram_name),
            config: get_base_metric_config(histogram_name).copied(),
        }
    }
    /// هل المقياس من المقاييس المجموعة في الجداول؟
    pub fn is_collected_metric(&self, histogram_name: &str) -> bool {
        get_base_log_type_for_histogram(histogram_name).is_some()
    }
    /// العينات المسجلة محليًا حتى الآن.
    pub fn recorded_samples(&self) -> BTreeMap<String, Vec<i32>> {
        self.histogram.recorded_samples()
    }
    /// تقرير المقاييس المحلي مصنّفًا لصفحة تشخيص.
    pub fn local_metric_report(&self) -> Vec<LocalMetricEntry> {
        self.histogram
            .samples
            .iter()
            .map(|(name, samples)| {
                let classification = self.metric_classification(name);
                LocalMetricEntry {
                    name: name.clone(),
                    samples: samples.clone(),
                    exclusive_max: self.histogram.exclusive_max.get(name).copied().unwrap_or(0),
                    log_type: classification.log_type,
                    config: classification.config,
                }
            })
            .collect()
    }

    // -------------------------------------------------- usage ping

    /// حدث تغيير إعداد الإحصاءات من الإعدادات.
    pub fn set_stats_reporting_enabled(&mut self, enabled: bool) {
        self.config.stats_reporting_enabled = enabled;
    }
    /// ضبط رمز إحالة البروفايل الذي تقرأه المعاملات.
    pub fn set_referral_promo_code(&mut self, code: &str) {
        self.prefs.set_string(K_REFERRAL_PROMO_CODE, code);
    }
    /// تسليم عدّات بحث SERP من مجمّع المضيف.
    pub fn on_search_counts_updated(&mut self, counts: SearchCounts) {
        self.search_counts = counts;
    }
    /// وصف حركة الـping المترجم لصفحة شفافية؛ نصّه
    /// الأصلي يذكر وجهة Brave، ولا يُستعمل هنا وجهةً
    /// ولا يخرج أي طلب (local-only).
    pub fn usage_ping_annotation(&self) -> (&'static str, &'static str) {
        let tag = anonymous_stats_annotation();
        (tag.name, tag.annotation)
    }
    /// snapshot المعلّق بانتظار إتمام، إن وجد.
    pub fn pending_usage_ping(&self) -> Option<&UsagePingSnapshot> {
        self.pending_snapshot.as_ref()
    }
    /// آخر snapshot أُتمّ محليًا/بإبلاغ المضيف.
    pub fn last_usage_ping(&self) -> Option<&UsagePingSnapshot> {
        self.last_snapshot.as_ref()
    }
    /// عدد مرات إتمام الـping كما رآها مراقب الخدمة.
    pub fn usage_ping_fired_count(&self) -> usize {
        self.ping_observer.fired_count
    }

    /// مؤقت usage ping (بدء/دوري): قرار الجزيرة بفروعه
    /// — سُجّل اليوم، أو الإحصاءات معطلة، أو تجهيز
    /// snapshot محلي من معاملات الجزيرة. لا شبكة هنا.
    pub fn on_usage_ping_timer(&mut self) -> UsagePingOutcome {
        if !enable_brave_stats_updater(self.config.is_brave_origin_branded) {
            return UsagePingOutcome::UpdaterDisabled;
        }
        if self.pending_snapshot.is_some() {
            return UsagePingOutcome::PreparedLocalSnapshot;
        }
        let now = self.now();
        let exploded = now.local_explode();
        let today_ymd = format!(
            "{}-{:02}-{:02}",
            exploded.year, exploded.month, exploded.day_of_month
        );
        let last_check_ymd = self.prefs.get_string(K_LAST_CHECK_YMD);
        match on_server_ping_timer_fired_decision(
            &today_ymd,
            &last_check_ymd,
            self.config.stats_reporting_enabled,
        ) {
            ServerPingTimerDecision::AlreadyPingedToday => UsagePingOutcome::AlreadyRecordedToday,
            ServerPingTimerDecision::ReportInvalidUrlForTesting => {
                // في الأصل يُبلَّغ رابط غير صالح لرد اختبار؛
                // محليًا لا وجهة تُبلَّغ، النتيجة فقط.
                UsagePingOutcome::ReportingDisabled
            }
            ServerPingTimerDecision::SendServerPing => {
                let params =
                    BraveStatsUpdaterParams::new_current(&self.prefs, self.first_run_time, now);
                let headless_or_automation =
                    is_headless_or_automation_mode(self.config.headless_mode, &self.command_line);
                let aggregator = ShellSerpAggregator(self.search_counts);
                let local_preview = params.get_update_url(
                    "onyx://local-usage-ping",
                    &self.config.platform_id,
                    &self.config.channel_name,
                    &self.config.version,
                    self.config
                        .serp_metrics_enabled
                        .then_some(&aggregator as &dyn SerpMetricsAllProfilesAggregator),
                    now,
                    headless_or_automation,
                    &self.feature_list,
                );
                let snapshot = UsagePingSnapshot {
                    prepared_at: now,
                    daily: params.get_daily_param(),
                    weekly: params.get_weekly_param(),
                    monthly: params.get_monthly_param(),
                    first_check: params.get_first_check_made_param(),
                    week_of_installation: params.get_week_of_installation_param().to_string(),
                    date_of_installation: params.get_date_of_installation_param(now),
                    referral_code: params
                        .get_referral_code_param(headless_or_automation, &self.feature_list),
                    reference_time: params.get_reference_time(now),
                    local_preview,
                    custom_attributes: self.custom_attributes(),
                };
                self.pending_params = Some(params);
                self.pending_snapshot = Some(snapshot);
                UsagePingOutcome::PreparedLocalSnapshot
            }
        }
    }

    /// إبلاغ المضيف عن إتمام محاولة إرسال لخدمتنا
    /// المستقبلية: حفظ الـprefs فقط إن قررت الجزيرة
    /// (نجاح شبكة وكود 2xx)؛ الفشل يلغي المعلّق
    /// فيعيد المؤقت التالي التجهيز من جديد.
    pub fn on_usage_ping_completed(
        &mut self,
        net_error_is_ok: bool,
        headers_response_code: Option<i32>,
    ) -> bool {
        let Some(params) = self.pending_params.take() else {
            return false;
        };
        let snapshot = self.pending_snapshot.take();
        if !on_simple_loader_complete_should_save_prefs(net_error_is_ok, headers_response_code) {
            return false;
        }
        let now = self.now();
        params.save_prefs(&mut self.prefs, now);
        self.last_snapshot = snapshot;
        self.ping_observer.on_stats_ping_fired();
        true
    }

    /// إتمام الـping في السجل المحلي فقط (local-only):
    /// حفظ prefs آخر فحص حتى يعمل منع تكرار اليوم،
    /// بلا أي ادعاء إرسال أو شبكة.
    pub fn commit_local_usage_ping(&mut self) -> bool {
        self.on_usage_ping_completed(true, Some(200))
    }

    // -------------------------------------------------------- prefs

    /// تصدير قيم prefs المستخدم لحفظها في البروفايل.
    pub fn export_prefs(&self) -> BTreeMap<String, Value> {
        self.prefs.export_user_values()
    }
    /// قراءة pref منطقي مسجل (لصفحة إعدادات المضيف).
    pub fn pref_boolean(&self, path: &str) -> bool {
        self.prefs.get_boolean(path)
    }
    /// قراءة pref نصي مسجل.
    pub fn pref_string(&self, path: &str) -> String {
        self.prefs.get_string(path)
    }
}

thread_local! {
    /// خدمة P3A البروفايل على خيط الواجهة، على نمط
    /// `profile_misc_metrics`؛ الأب يوصل أحداثه هنا أو
    /// يملك نسخة [`ProfileP3a`] صريحة في حالة البروفايل.
    static SERVICE: RefCell<ProfileP3a> = RefCell::new(ProfileP3a::new());
}

/// حدث بدء من المضيف على خدمة خيط الواجهة.
pub fn record_startup() -> StartupOutcome {
    SERVICE.with(|s| s.borrow_mut().on_startup())
}
/// حدث إنشاء نافذة بصفات بروفايلها.
pub fn record_window_created(profile: ProfileTraits) {
    SERVICE.with(|s| s.borrow_mut().on_window_created(profile));
}
/// حدث تفعيل نافذة بصفات بروفايلها.
pub fn record_window_activated(profile: ProfileTraits) {
    SERVICE.with(|s| s.borrow_mut().on_window_activated(profile));
}
/// حدث تغيّر عدد التبويبات/النوافذ من المضيف.
pub fn record_tab_window_counts(tab_count: i32, window_count: i32) {
    SERVICE.with(|s| {
        let mut s = s.borrow_mut();
        s.on_tab_count_changed(tab_count);
        s.on_window_count_changed(window_count);
    });
}
/// حدث استعمال ميزة بمواصفتها من صاحبها في المضيف.
pub fn record_feature_used(spec: FeatureUsageSpec) {
    SERVICE.with(|s| s.borrow_mut().on_feature_used(spec));
}
/// مؤقت usage ping من المضيف (بدء/دوري)؛ محلي فقط.
pub fn record_usage_ping_timer() -> UsagePingOutcome {
    SERVICE.with(|s| s.borrow_mut().on_usage_ping_timer())
}
/// العينات المسجلة محليًا حتى الآن.
pub fn recorded_samples() -> BTreeMap<String, Vec<i32>> {
    SERVICE.with(|s| s.borrow().recorded_samples())
}
/// تقرير المقاييس المحلي مصنّفًا.
pub fn local_metric_report() -> Vec<LocalMetricEntry> {
    SERVICE.with(|s| s.borrow().local_metric_report())
}

#[cfg(test)]
mod tests {
    use super::*;
    use onyx_rust_p3a::bounds::{Exploded, TimeDelta};

    fn fixed_time(year: i32, month: i32, day: i32) -> Time {
        Time::from_utc_exploded(&Exploded {
            year,
            month,
            day_of_month: day,
            ..Exploded::default()
        })
        .unwrap()
    }

    fn config_at(now: Time) -> ProfileP3aConfig {
        ProfileP3aConfig {
            now_override: Some(now),
            first_run_sentinel_time: now - TimeDelta::days(10),
            ..ProfileP3aConfig::default()
        }
    }

    const FEATURE: FeatureUsageSpec = FeatureUsageSpec {
        key: "test-feature",
        first_use_pref: "onyx.test_feature.first_use",
        last_use_pref: "onyx.test_feature.last_use",
        used_second_day_pref: "onyx.test_feature.used_second_day",
        days_in_month_pref: "onyx.test_feature.days_in_month",
        days_in_week_pref: "onyx.test_feature.days_in_week",
        new_user_returning_histogram: "Onyx.TestFeature.NewUserReturning",
        days_in_month_histogram: "Onyx.TestFeature.DaysInMonthUsed",
        days_in_week_histogram: "Onyx.TestFeature.DaysInWeekUsed",
        last_usage_histogram: "Onyx.TestFeature.LastUsageTime",
    };

    fn traits(incognito: bool, tor: bool) -> ProfileTraits {
        ProfileTraits {
            is_incognito_profile: incognito,
            is_enterprise_isolated_mode_profile: false,
            is_tor: tor,
        }
    }

    #[test]
    fn startup_window_and_braveizer_events_record_locally() {
        let now = fixed_time(2026, 3, 31);
        let mut service = ProfileP3a::with_config(config_at(now));
        let startup = service.on_startup();
        assert!(!startup.is_first_run);
        assert_eq!(startup.first_run_time, now - TimeDelta::days(10));
        // stable: افتراضي تقارير المقاييس مطفأ، والحوار
        // يُعرض ما لم يُمنع.
        assert!(!startup.metrics_reporting_default);
        assert!(startup.should_ask_crash_reporting);
        assert!(!startup.constellation_enclave_attestation_enabled);
        assert_eq!(ProfileP3a::startup_ping_delay_seconds(), 3);
        assert_eq!(ProfileP3a::periodic_ping_interval_seconds(), 300);
        assert_eq!(ProfileP3a::window_usage_interval_minutes(), 10);

        // قيم البدء: incognito لم يُستعمل قط، وTor لا.
        let samples = service.recorded_samples();
        assert_eq!(
            samples.get("Brave.Core.LastTimeIncognitoUsed"),
            Some(&vec![4])
        );
        assert_eq!(samples.get("Brave.Core.TorEverUsed"), Some(&vec![1]));

        service.on_window_created(traits(true, false));
        service.on_window_created(traits(false, true));
        service.on_window_activated(traits(false, false));
        service.on_window_usage_timer();
        assert_eq!(
            service.last_incognito_usage_bucket(),
            WindowUsageStats::KUsedIn24h
        );
        let samples = service.recorded_samples();
        assert_eq!(
            samples.get("Brave.Core.LastTimeIncognitoUsed"),
            Some(&vec![4, 0])
        );
        assert_eq!(samples.get("Brave.Core.TorEverUsed"), Some(&vec![1, 0]));

        // تحويل histograms المحرك لدلاء Brave المحلية.
        service.on_tab_count_changed(7);
        service.on_tab_count_per_load(1);
        service.on_window_count_changed(3);
        service.on_extension_count_changed(5);
        assert!(!service.on_chromium_histogram("Tabs.Unknown", 1));
        let samples = service.recorded_samples();
        assert_eq!(samples.get("Brave.Core.TabCount"), Some(&vec![2, 0]));
        assert_eq!(samples.get("Brave.Core.WindowCount.2"), Some(&vec![2]));
        assert_eq!(samples.get("Brave.Core.NumberOfExtensions"), Some(&vec![3]));

        // تصنيف من جداول الإعداد الأساسية.
        let classification = service.metric_classification("Brave.Core.TabCount");
        assert_eq!(classification.log_type, Some(MetricLogType::KTypical));
        assert_eq!(classification.config, None);
        assert!(service.is_collected_metric("Brave.Core.UsageDaily"));
        assert!(!service.is_collected_metric("Onyx.Unknown"));
        assert!(service
            .local_metric_report()
            .iter()
            .any(|entry| entry.name == "Brave.Core.TabCount" && entry.exclusive_max == 4));

        assert!(service.on_shutdown());
        assert!(!service.on_shutdown());
    }

    #[test]
    fn feature_usage_across_days_emits_periodic_metrics() {
        let day0 = fixed_time(2026, 3, 30);
        let mut service = ProfileP3a::with_config(config_at(day0));
        service.on_feature_used(FEATURE);
        // نفس اليوم ثانية لا يضيف يومًا جديدًا.
        service.on_feature_used(FEATURE);
        service.set_now_override(Some(day0 + TimeDelta::days(1)));
        service.on_feature_used(FEATURE);
        service.record_feature_metrics(FEATURE);
        let samples = service.recorded_samples();
        // أول استعمال أمس وعاد اليوم: إجابة 3.
        assert_eq!(
            samples.get(FEATURE.new_user_returning_histogram),
            Some(&vec![3])
        );
        // يومان في الشهر: دلو 2؛ ويومان في الأسبوع: دلو 1.
        assert_eq!(samples.get(FEATURE.days_in_month_histogram), Some(&vec![2]));
        assert_eq!(samples.get(FEATURE.days_in_week_histogram), Some(&vec![1]));
        assert_eq!(samples.get(FEATURE.last_usage_histogram), Some(&vec![1]));

        // ترحيل استعمال خارجي لميزة أخرى ووقت صريح.
        const OTHER: FeatureUsageSpec = FeatureUsageSpec {
            key: "other-feature",
            first_use_pref: "onyx.other.first_use",
            last_use_pref: "onyx.other.last_use",
            used_second_day_pref: "onyx.other.used_second_day",
            days_in_month_pref: "onyx.other.days_in_month",
            days_in_week_pref: "onyx.other.days_in_week",
            new_user_returning_histogram: "Onyx.Other.NewUserReturning",
            days_in_month_histogram: "Onyx.Other.DaysInMonthUsed",
            days_in_week_histogram: "Onyx.Other.DaysInWeekUsed",
            last_usage_histogram: "Onyx.Other.LastUsageTime",
        };
        service.on_feature_existing_usage(OTHER, day0 - TimeDelta::days(100));
        service.record_feature_metrics(OTHER);
        let samples = service.recorded_samples();
        // مستخدم قديم لا جديد هذا الأسبوع: إجابة 1،
        // وآخر استعمال قبل 101 يوم: إجابة 6.
        assert_eq!(
            samples.get(OTHER.new_user_returning_histogram),
            Some(&vec![1])
        );
        assert_eq!(samples.get(OTHER.last_usage_histogram), Some(&vec![6]));

        service.on_feature_used_at(FEATURE, day0 + TimeDelta::days(2));
        service.set_now_override(Some(day0 + TimeDelta::days(2)));
        service.record_feature_metrics(FEATURE);
        let samples = service.recorded_samples();
        // ثلاثة أيام متميزة الآن: دلو 3 (من 3 إلى 5).
        assert_eq!(
            samples.get(FEATURE.days_in_month_histogram),
            Some(&vec![2, 3])
        );
    }

    #[test]
    fn usage_ping_is_local_snapshot_with_daily_dedup() {
        let now = fixed_time(2026, 3, 31);
        let mut config = config_at(now);
        config.serp_metrics_enabled = true;
        config.headless_mode = true;
        let mut service = ProfileP3a::with_config(config);
        service.on_search_counts_updated(SearchCounts {
            brave: 4,
            google: 2,
            other: 1,
            stale: 9,
        });
        service.set_custom_attribute("channel-tier", Some("local"));
        assert_eq!(
            service.on_usage_ping_timer(),
            UsagePingOutcome::PreparedLocalSnapshot
        );
        let snapshot = service.pending_usage_ping().unwrap().clone();
        assert_eq!(snapshot.daily, "true");
        assert_eq!(snapshot.first_check, "true");
        // headless وfeature الافتراضية مفعلة: رمز الجزيرة.
        assert_eq!(snapshot.referral_code, "HED001");
        assert_eq!(snapshot.reference_time, now - TimeDelta::days(1));
        assert!(snapshot
            .local_preview
            .starts_with("onyx://local-usage-ping?"));
        assert!(snapshot.local_preview.contains("braveSearch=4"));
        assert!(snapshot.local_preview.contains("staleSearch=9"));
        assert!(!snapshot.local_preview.contains("brave.com"));
        assert_eq!(
            snapshot.custom_attributes.get("channel-tier"),
            Some(&Some("local".to_string()))
        );
        assert_eq!(service.usage_ping_annotation().0, "brave_stats_updater");

        // فشل إتمام مبلَّغ لا يحفظ prefs ويلغي المعلّق.
        assert!(!service.on_usage_ping_completed(false, Some(200)));
        assert!(service.pending_usage_ping().is_none());
        assert_eq!(service.pref_string(K_LAST_CHECK_YMD), "");

        // تجهيز جديد ثم إتمام محلي: حفظ ومنع تكرار اليوم.
        assert_eq!(
            service.on_usage_ping_timer(),
            UsagePingOutcome::PreparedLocalSnapshot
        );
        assert!(service.commit_local_usage_ping());
        assert_eq!(service.usage_ping_fired_count(), 1);
        assert_eq!(service.pref_string(K_LAST_CHECK_YMD), "2026-03-31");
        assert!(service.last_usage_ping().is_some());
        assert_eq!(
            service.on_usage_ping_timer(),
            UsagePingOutcome::AlreadyRecordedToday
        );

        // اليوم التالي: فحص جديد وfirst لم تعد أول مرة.
        service.set_now_override(Some(now + TimeDelta::days(1)));
        assert_eq!(
            service.on_usage_ping_timer(),
            UsagePingOutcome::PreparedLocalSnapshot
        );
        let snapshot = service.pending_usage_ping().unwrap();
        assert_eq!(snapshot.daily, "true");
        assert_eq!(snapshot.first_check, "false");
    }

    #[test]
    fn usage_ping_gates_and_reporting_decisions() {
        let now = fixed_time(2026, 3, 31);

        // إحصاءات معطلة: لا snapshot.
        let mut config = config_at(now);
        config.stats_reporting_enabled = false;
        let mut service = ProfileP3a::with_config(config);
        assert_eq!(
            service.on_usage_ping_timer(),
            UsagePingOutcome::ReportingDisabled
        );
        assert!(service.pending_usage_ping().is_none());
        service.set_stats_reporting_enabled(true);
        assert_eq!(
            service.on_usage_ping_timer(),
            UsagePingOutcome::PreparedLocalSnapshot
        );
        // رمز إحالة مضبوط يظهر بدل none عند غياب headless.
        assert_eq!(service.pending_usage_ping().unwrap().referral_code, "none");

        // Brave Origin: المحدّث معطّل وافتراضي التقارير
        // مطفأ حتى على beta.
        let mut config = config_at(now);
        config.channel = Channel::Beta;
        config.is_brave_origin_branded = true;
        let mut branded = ProfileP3a::with_config(config);
        assert_eq!(
            branded.on_usage_ping_timer(),
            UsagePingOutcome::UpdaterDisabled
        );
        assert!(!branded.metrics_reporting_default());

        // beta بلا علامة: الافتراضي مفعّل فيخفي حوار
        // الأعطال، وإطفاؤه يظهره، و«لا تسأل» يخفيه.
        let mut config = config_at(now);
        config.channel = Channel::Beta;
        let mut beta = ProfileP3a::with_config(config);
        assert!(beta.metrics_reporting_default());
        assert!(beta.metrics_reporting_enabled());
        assert!(!beta.should_ask_crash_reporting());
        beta.set_metrics_reporting_enabled(false);
        assert!(beta.should_ask_crash_reporting());
        beta.on_crash_reporting_ask_dismissed(true);
        assert!(!beta.should_ask_crash_reporting());
        assert!(beta.pref_boolean(K_DONT_ASK_FOR_CRASH_REPORTING));

        // تجاوز feature الـConstellation من المضيف.
        assert!(!beta.constellation_enclave_attestation_enabled());
        beta.set_feature_override("BraveP3AConstellationEnclaveAttestation", Some(true));
        assert!(beta.constellation_enclave_attestation_enabled());
        beta.set_feature_override("BraveP3AConstellationEnclaveAttestation", None);
        assert!(!beta.constellation_enclave_attestation_enabled());
    }

    #[test]
    fn custom_attributes_monotonic_and_android_first_run_persist() {
        let now = fixed_time(2026, 3, 31);
        let mut config = config_at(now);
        config.android = true;
        config.first_run_sentinel_time = Time::NULL;
        let mut service = ProfileP3a::with_config(config.clone());
        assert!(service.is_first_run());
        assert_eq!(service.first_run_time(), now);
        assert!(service.refresh_android_first_run());

        service.set_custom_attribute("color", Some("blue"));
        service.set_custom_attribute("color", None);
        assert_eq!(
            service.custom_attributes().get("color"),
            Some(&None),
            "clear stores empty as the island observer does"
        );

        // قيمة رتيبة: تسجيل عند الزيادة فقط.
        assert!(service.record_monotonic_metric("Onyx.Test.MaxTabs", "onyx.test.max_tabs", 3, 5));
        assert!(!service.record_monotonic_metric("Onyx.Test.MaxTabs", "onyx.test.max_tabs", 3, 5));
        assert!(!service.record_monotonic_metric("Onyx.Test.MaxTabs", "onyx.test.max_tabs", 1, 5));
        assert!(service.record_monotonic_metric("Onyx.Test.MaxTabs", "onyx.test.max_tabs", 4, 5));
        assert_eq!(
            service.recorded_samples().get("Onyx.Test.MaxTabs"),
            Some(&vec![3, 4])
        );

        // جلسة ثانية بالـprefs المصدّرة: لم يعد أول
        // تشغيل Android ووقته نفسه.
        config.initial_prefs = service.export_prefs();
        config.now_override = Some(now + TimeDelta::days(1));
        let second = ProfileP3a::with_config(config);
        assert!(!second.is_first_run());
        assert_eq!(second.first_run_time(), now);
    }
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileP3a;

/// وصول لخدمة خيط الواجهة (للحفظ الدائم وأحداث المضيف).
pub fn with_service<R>(f: impl FnOnce(&mut ProfileP3a) -> R) -> R {
    SERVICE.with(|s| f(&mut s.borrow_mut()))
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

/// قيمة pref بصيغة JSON أمينة النوع: الوقت موسوم
/// `$time_ms` حتى لا يختلط بعدد صحيح (الدقة ميلي
/// ثانية، وهي دقة prefs الوقت هنا؛ ما دونها لا
/// يُدّعى حفظه).
fn p3a_value_to_json(value: &Value) -> serde_json::Value {
    match value {
        Value::Bool(value) => serde_json::Value::Bool(*value),
        Value::Int(value) => serde_json::Value::from(*value),
        Value::String(value) => serde_json::Value::String(value.clone()),
        Value::List(list) => serde_json::Value::Array(list.iter().map(p3a_value_to_json).collect()),
        Value::Dict(dict) => serde_json::Value::Object(
            dict.keys()
                .filter_map(|key| {
                    dict.find(key)
                        .map(|value| (key.to_string(), p3a_value_to_json(value)))
                })
                .collect(),
        ),
        Value::Time(time) => serde_json::json!({
            "$time_ms": if time.is_null() {
                serde_json::Value::Null
            } else {
                serde_json::Value::from(time.in_milliseconds_since_unix_epoch())
            }
        }),
    }
}

fn p3a_value_from_json(value: &serde_json::Value) -> Option<Value> {
    match value {
        serde_json::Value::Bool(value) => Some(Value::Bool(*value)),
        serde_json::Value::String(value) if value.len() <= 65_536 => {
            Some(Value::String(value.clone()))
        }
        serde_json::Value::Number(number) => number.as_i64().map(Value::Int),
        serde_json::Value::Array(items) => {
            let mut list = ListValue::new();
            for item in items.iter().take(10_000) {
                list = list.append(p3a_value_from_json(item)?);
            }
            Some(Value::List(list))
        }
        serde_json::Value::Object(map) => {
            if map.len() == 1 {
                if let Some(time_ms) = map.get("$time_ms") {
                    return Some(Value::Time(match time_ms.as_i64() {
                        Some(ms) => Time::from_milliseconds_since_unix_epoch(ms),
                        None if time_ms.is_null() => Time::NULL,
                        None => return None,
                    }));
                }
            }
            let mut dict = DictValue::new();
            for (key, child) in map.iter().take(10_000) {
                dict.set_in_place(key, p3a_value_from_json(child)?);
            }
            Some(Value::Dict(dict))
        }
        _ => None,
    }
}

impl crate::profile_store::PersistedProfileService for ProfileP3a {
    const SECTION: &'static str = "p3a";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs (فيها آخر فحص usage ping لمنع تكرار
        // اليوم)، عينات histograms وحدودها، مخزنا أيام
        // الميزات، سمات مخصصة، عدّات بحث، أول تشغيل،
        // وعدّاد إتمام ping. لقطات ping المعلقة ومتعقب
        // النوافذ حالة جلسة؛ لا رفع ولا وجهة هنا.
        let days = |storage: &BTreeMap<String, DayWindowStorage>| {
            serde_json::Value::Object(
                storage
                    .iter()
                    .map(|(key, window)| {
                        (
                            key.clone(),
                            serde_json::Value::Object(
                                window
                                    .days
                                    .iter()
                                    .map(|(day, value)| {
                                        (
                                            day.in_milliseconds_since_unix_epoch().to_string(),
                                            serde_json::Value::from(*value),
                                        )
                                    })
                                    .collect(),
                            ),
                        )
                    })
                    .collect(),
            )
        };
        serde_json::json!({
            "prefs": self.export_prefs().iter()
                .map(|(name, value)| (name.clone(), p3a_value_to_json(value)))
                .collect::<serde_json::Map<_, _>>(),
            "histogram_samples": self.histogram.samples,
            "histogram_exclusive_max": self.histogram.exclusive_max,
            "monthly_storage": days(&self.monthly_storage),
            "weekly_storage": days(&self.weekly_storage),
            "custom_attributes": self.custom_attributes.attributes,
            "search_counts": {
                "brave": self.search_counts.brave,
                "google": self.search_counts.google,
                "other": self.search_counts.other,
                "stale": self.search_counts.stale,
            },
            "first_run_time_ms": if self.first_run_time.is_null() {
                serde_json::Value::Null
            } else {
                serde_json::Value::from(
                    self.first_run_time.in_milliseconds_since_unix_epoch(),
                )
            },
            "is_first_run": self.is_first_run,
            "metrics_reporting_enabled": self.metrics_reporting_enabled,
            "ping_fired_count": self.ping_observer.fired_count,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_bool, state_object, state_u64};
        let mut applied = 0;
        if let Some(prefs) = state_object(state, "prefs") {
            let mut import = BTreeMap::new();
            for (name, value) in prefs.iter().take(4096) {
                if let Some(converted) = p3a_value_from_json(value) {
                    import.insert(name.clone(), converted);
                }
            }
            applied += import.len();
            self.prefs.import_user_values(import);
        }
        if let Some(samples) = state_object(state, "histogram_samples") {
            let mut restored: BTreeMap<String, Vec<i32>> = BTreeMap::new();
            for (name, values) in samples.iter().take(4096) {
                if let Some(values) = values.as_array() {
                    restored.insert(
                        name.clone(),
                        values
                            .iter()
                            .filter_map(serde_json::Value::as_i64)
                            .filter_map(|value| i32::try_from(value).ok())
                            .take(100_000)
                            .collect(),
                    );
                }
            }
            self.histogram.samples = restored;
            applied += 1;
        }
        if let Some(maxima) = state_object(state, "histogram_exclusive_max") {
            self.histogram.exclusive_max = maxima
                .iter()
                .take(4096)
                .filter_map(|(name, value)| {
                    value
                        .as_i64()
                        .and_then(|value| i32::try_from(value).ok())
                        .map(|value| (name.clone(), value))
                })
                .collect();
            applied += 1;
        }
        for (key, slot) in [
            ("monthly_storage", &mut self.monthly_storage),
            ("weekly_storage", &mut self.weekly_storage),
        ] {
            if let Some(storage) = state_object(state, key) {
                let mut restored: BTreeMap<String, DayWindowStorage> = BTreeMap::new();
                for (name, window) in storage.iter().take(1024) {
                    let Some(window) = window.as_object() else {
                        continue;
                    };
                    let mut days = BTreeMap::new();
                    for (day_ms, value) in window.iter().take(366) {
                        if let (Ok(day_ms), Some(value)) = (day_ms.parse::<i64>(), value.as_u64()) {
                            days.insert(Time::from_milliseconds_since_unix_epoch(day_ms), value);
                        }
                    }
                    restored.insert(name.clone(), DayWindowStorage { days });
                }
                *slot = restored;
                applied += 1;
            }
        }
        if let Some(attributes) = state_object(state, "custom_attributes") {
            self.custom_attributes.attributes = attributes
                .iter()
                .take(1024)
                .map(|(name, value)| (name.clone(), value.as_str().map(str::to_string)))
                .collect();
            applied += 1;
        }
        if let Some(counts) = state_object(state, "search_counts") {
            let counts = serde_json::Value::Object(counts.clone());
            let read = |key: &str| {
                state_u64(&counts, key)
                    .and_then(|value| usize::try_from(value).ok())
                    .unwrap_or(0)
            };
            self.search_counts = SearchCounts {
                brave: read("brave"),
                google: read("google"),
                other: read("other"),
                stale: read("stale"),
            };
            applied += 1;
        }
        if let Some(first_run_ms) = state.get("first_run_time_ms") {
            self.first_run_time = match first_run_ms.as_i64() {
                Some(ms) => Time::from_milliseconds_since_unix_epoch(ms),
                None => Time::NULL,
            };
            applied += 1;
        }
        if let Some(value) = state_bool(state, "is_first_run") {
            self.is_first_run = value;
            applied += 1;
        }
        if let Some(value) = state_bool(state, "metrics_reporting_enabled") {
            self.metrics_reporting_enabled = value;
            applied += 1;
        }
        if let Some(value) = state_u64(state, "ping_fired_count") {
            if let Ok(value) = usize::try_from(value) {
                self.ping_observer.fired_count = value;
                applied += 1;
            }
        }
        applied
    }
}
