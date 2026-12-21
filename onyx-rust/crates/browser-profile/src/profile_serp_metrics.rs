//! ProfileSerpMetrics — طبقة البروفايل التي تملك مكوّن
//! serp_metrics وتغذّيه بأحداث تنقّل حقيقية: تصنيف رابط
//! كل تنقّل بالمصنّف المترجم، وتسجيل البحث في خدمة
//! المقاييس المترجمة عند كونه صفحة نتائج محرك بحث.
//! قبل هذه الموجة كانت جزر `serp_classifier` و
//! `serp_metrics_service` مترجمة بلا مستدعٍ تشغيلي في
//! shell (خريطة Graphify 2026-12-21).
//!
//! حدود صريحة (local-only): لا شبكة ولا وجهات Brave ولا
//! رفع P3A/UMA في هذا الملف إطلاقًا؛ عدّادات أمس والفترة
//! القديمة تُقرأ محليًا فقط، وطلب تقرير P3A يرجع بوابة
//! [`SerpMetricsGate::LocalOnlyNoReporting`] مع الأعداد
//! بلا إرسال. بيانات المحركات المعبأة مسبقًا وقوالب
//! `TemplateURL` في Chromium غير موجودة هنا (عيب
//! SERP-02): جدول القوالب أسفل مطابقة نصية محلية
//! (مضيف/مسار/بارامتر بحث) للمحركات الثمانية المسموحة
//! في المصنّف المترجم + Ask Brave Search، يبلّغه المضيف
//! أو يستبدله، ولا اتصال بأي مضيف منها — التصنيف على
//! رابط زاره المستخدم أصلًا. الـprefs ذاكرية لجلسة
//! البروفايل (تصدير/استيراد typed للحفظ الدائم عند
//! الأب)؛ اسم مخزن الفترة اسم محلي خاص بنا لا اسم
//! Brave المهجور، وأسماء prefs الأصل الباقية تُستعمل
//! كما هي لأن قرارات المكوّن المترجمة تقرأها.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use onyx_rust_serp_metrics::bounds::{
    get_value_for_key_in_query, ClassifierEnvironment, DictValue, GUrl, ListValue, PrefService,
    PrepopulatedEngine, SearchEngineType, StarterPackId, TemplateUrl, TemplateUrlData, Time, Value,
};
use onyx_rust_serp_metrics::pref_names::{
    K_DEPRECATED_SERP_METRICS_TIME_PERIOD_STORAGE, K_LAST_REPORTED_AT, K_P3A_LAST_REPORTED_AT_DICT,
};
use onyx_rust_serp_metrics::serp_classifier::{is_same_search_query, maybe_classify_search_engine};
use onyx_rust_serp_metrics::serp_classifier_utils::{
    is_allowed_search_engine, is_google_web_search,
};
use onyx_rust_serp_metrics::serp_metric_type::SerpMetricType;
use onyx_rust_serp_metrics::serp_metrics_feature::{
    K_SERP_METRICS_FEATURE, K_SERP_METRICS_P3A, K_SERP_METRICS_TIME_PERIOD_IN_DAYS,
};
use onyx_rust_serp_metrics::serp_metrics_migration::K_LAST_CHECK_YMD;
use onyx_rust_serp_metrics::serp_metrics_service::SerpMetricsService;
use onyx_rust_serp_metrics::time_period_storage::serp_metrics_pref_time_period_store_factory::SerpMetricsPrefTimePeriodStoreFactory;

/// اسم مخزن الفترة المحلي الخاص بنا داخل prefs الجلسة؛
/// ليس اسم Brave المهجور (`brave.stats.serp_metrics`)
/// ولا يُدّعى توافق مع ملف prefs في Brave.
pub const LOCAL_TIME_PERIOD_STORAGE_PREF: &str = "onyx.serp_metrics.time_period_storage";

/// قالب محرك بحث محلي للمطابقة النصية: مضيف ومسار
/// وبارامتر مصطلحات البحث، بلا أي اتصال بالمضيف.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchEngineTemplate {
    /// معرف محلي ثابت يمر عبر `TemplateUrlData` المعتم.
    pub id: String,
    pub engine_type: SearchEngineType,
    pub host: String,
    pub path: String,
    pub query_param: String,
    pub starter_pack_id: StarterPackId,
}

impl SearchEngineTemplate {
    fn new(
        id: &str,
        engine_type: SearchEngineType,
        host: &str,
        path: &str,
        query_param: &str,
    ) -> Self {
        Self {
            id: id.to_string(),
            engine_type,
            host: host.to_string(),
            path: path.to_string(),
            query_param: query_param.to_string(),
            starter_pack_id: StarterPackId::None,
        }
    }
}

/// جدول القوالب المحلي الافتراضي: المحركات الثمانية
/// المسموحة في المصنّف المترجم بعناوين نتائجها العامة،
/// ثم Ask Brave Search كحزمة بداية. بيانات مطابقة
/// محلية قابلة للاستبدال من المضيف، لا بيانات محركات
/// Chromium المعبأة مسبقًا (عيب SERP-02).
pub fn local_default_templates() -> Vec<SearchEngineTemplate> {
    let mut ask = SearchEngineTemplate::new(
        "ask_brave_search",
        SearchEngineType::StarterPackAskBraveSearch,
        "search.brave.com",
        "/ask",
        "q",
    );
    ask.starter_pack_id = StarterPackId::AskBraveSearch;
    vec![
        SearchEngineTemplate::new(
            "bing",
            SearchEngineType::Bing,
            "www.bing.com",
            "/search",
            "q",
        ),
        SearchEngineTemplate::new(
            "google",
            SearchEngineType::Google,
            "www.google.com",
            "/search",
            "q",
        ),
        SearchEngineTemplate::new(
            "yahoo",
            SearchEngineType::Yahoo,
            "search.yahoo.com",
            "/search",
            "p",
        ),
        SearchEngineTemplate::new(
            "duckduckgo",
            SearchEngineType::Duckduckgo,
            "duckduckgo.com",
            "/",
            "q",
        ),
        SearchEngineTemplate::new("qwant", SearchEngineType::Qwant, "www.qwant.com", "/", "q"),
        SearchEngineTemplate::new(
            "ecosia",
            SearchEngineType::Ecosia,
            "www.ecosia.org",
            "/search",
            "q",
        ),
        SearchEngineTemplate::new(
            "brave",
            SearchEngineType::Brave,
            "search.brave.com",
            "/search",
            "q",
        ),
        SearchEngineTemplate::new(
            "startpage",
            SearchEngineType::Startpage,
            "www.startpage.com",
            "/do/search",
            "query",
        ),
        ask,
    ]
}

/// ترميز مصطلحات بحث عند إعادة بناء رابط مطبّع للمقارنة.
fn encode_query_component(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// `TemplateURL` محلي من قالب جدولنا: مطابقة
/// مضيف/مسار/بارامتر غير فارغ، وإبقاء مصطلحات البحث
/// وحدها عند التطبيع كما عقد المصنّف المترجم.
struct ShellTemplateUrl(SearchEngineTemplate);
impl TemplateUrl for ShellTemplateUrl {
    fn is_search_url(&self, url: &GUrl) -> bool {
        url.is_valid()
            && url.host() == self.0.host
            && url.path() == self.0.path
            && get_value_for_key_in_query(url, &self.0.query_param)
                .is_some_and(|terms| !terms.is_empty())
    }
    fn keep_search_terms_in_url(&self, url: &GUrl) -> GUrl {
        match get_value_for_key_in_query(url, &self.0.query_param) {
            Some(terms) => GUrl::new(&format!(
                "https://{}{}?{}={}",
                self.0.host,
                self.0.path,
                self.0.query_param,
                encode_query_component(&terms)
            )),
            None => url.clone(),
        }
    }
    fn starter_pack_id(&self) -> StarterPackId {
        self.0.starter_pack_id.clone()
    }
    fn get_engine_type(&self) -> SearchEngineType {
        self.0.engine_type
    }
}

/// قالب لا يطابق شيئًا: غياب Ask Brave Search من جدول
/// المضيف يعني لا تصنيف له، لا قالب مخترع.
struct NoMatchTemplateUrl;
impl TemplateUrl for NoMatchTemplateUrl {
    fn is_search_url(&self, _url: &GUrl) -> bool {
        false
    }
    fn keep_search_terms_in_url(&self, url: &GUrl) -> GUrl {
        url.clone()
    }
    fn starter_pack_id(&self) -> StarterPackId {
        StarterPackId::None
    }
    fn get_engine_type(&self) -> SearchEngineType {
        SearchEngineType::Max
    }
}

/// بيئة المصنّف عند حد shell: جدول قوالب المضيف
/// بترتيب بحث المصنّف المترجم (محركات عامة، ثم Brave،
/// ثم Ask Brave Search).
struct ShellClassifierEnvironment {
    templates: Vec<SearchEngineTemplate>,
}
impl ClassifierEnvironment for ShellClassifierEnvironment {
    fn all_prepopulated_engines(&self) -> Vec<PrepopulatedEngine> {
        self.templates
            .iter()
            .filter(|template| template.starter_pack_id == StarterPackId::None)
            .map(|template| PrepopulatedEngine {
                engine_type: template.engine_type,
                template_url_data: TemplateUrlData::new(&template.id),
            })
            .collect()
    }
    fn brave_engines(&self) -> Vec<PrepopulatedEngine> {
        self.templates
            .iter()
            .filter(|template| {
                template.engine_type == SearchEngineType::Brave
                    && template.starter_pack_id == StarterPackId::None
            })
            .map(|template| PrepopulatedEngine {
                engine_type: template.engine_type,
                template_url_data: TemplateUrlData::new(&template.id),
            })
            .collect()
    }
    fn ask_brave_search_data(&self) -> TemplateUrlData {
        match self
            .templates
            .iter()
            .find(|template| template.starter_pack_id == StarterPackId::AskBraveSearch)
        {
            Some(template) => TemplateUrlData::new(&template.id),
            None => TemplateUrlData::new(""),
        }
    }
    fn build_template_url(&self, data: &TemplateUrlData) -> Box<dyn TemplateUrl> {
        match self
            .templates
            .iter()
            .find(|template| template.id == data.opaque)
        {
            Some(template) => Box::new(ShellTemplateUrl(template.clone())),
            None => Box::new(NoMatchTemplateUrl),
        }
    }
}

/// prefs جلسة ذاكرية بحد `PrefService` المترجم؛
/// افتراضيات مسجلة لأسماء يقرأها المكوّن، وقراءة غير
/// المسجل ترجع قيمة فارغة صريحة بلا إيقاف (ربط
/// PrefService على القرص عيب SERP-05).
#[derive(Clone, Debug, Default)]
pub struct LocalSerpPrefService {
    values: BTreeMap<String, Value>,
    defaults: BTreeMap<String, Value>,
}

impl LocalSerpPrefService {
    pub fn new(storage_pref_name: &str) -> Self {
        let mut prefs = Self::default();
        prefs
            .defaults
            .insert(storage_pref_name.to_string(), Value::Dict(DictValue::new()));
        prefs.defaults.insert(
            K_LAST_REPORTED_AT.to_string(),
            Value::Double(Time::NULL.in_seconds_f_since_unix_epoch()),
        );
        prefs
            .defaults
            .insert(K_LAST_CHECK_YMD.to_string(), Value::String(String::new()));
        prefs.defaults.insert(
            K_P3A_LAST_REPORTED_AT_DICT.to_string(),
            Value::Dict(DictValue::new()),
        );
        prefs
    }

    fn effective(&self, path: &str) -> Option<Value> {
        self.values
            .get(path)
            .cloned()
            .or_else(|| self.defaults.get(path).cloned())
    }

    /// تصدير قيم الجلسة للحفظ الدائم عند الأب.
    pub fn export_values(&self) -> BTreeMap<String, Value> {
        self.values.clone()
    }

    /// استيراد قيم محفوظة؛ يرجع عدد المدخلات.
    pub fn import_values(&mut self, values: BTreeMap<String, Value>) -> usize {
        let count = values.len();
        self.values = values;
        count
    }
}

impl PrefService for LocalSerpPrefService {
    fn get_string(&self, path: &str) -> String {
        match self.effective(path) {
            Some(Value::String(value)) => value,
            _ => String::new(),
        }
    }
    fn set_string(&mut self, path: &str, value: &str) {
        self.values
            .insert(path.to_string(), Value::String(value.to_string()));
    }
    fn get_time(&self, path: &str) -> Time {
        match self.effective(path) {
            Some(Value::Double(seconds)) => Time::from_seconds_since_unix_epoch(seconds),
            Some(Value::Int(seconds)) => Time::from_seconds_since_unix_epoch(seconds as f64),
            _ => Time::NULL,
        }
    }
    fn set_time(&mut self, path: &str, value: Time) {
        self.values.insert(
            path.to_string(),
            Value::Double(value.in_seconds_f_since_unix_epoch()),
        );
    }
    fn get_value(&self, path: &str) -> Value {
        self.effective(path).unwrap_or(Value::Null)
    }
    fn get_dict(&self, path: &str) -> DictValue {
        match self.effective(path) {
            Some(Value::Dict(dict)) => dict,
            _ => DictValue::new(),
        }
    }
    fn set_user_pref(&mut self, path: &str, value: Value) {
        self.values.insert(path.to_string(), value);
    }
    fn scoped_dict_pref_update_set(&mut self, path: &str, key: &str, value: Value) {
        let mut dict = self.get_dict(path);
        dict.insert(key, value);
        self.values.insert(path.to_string(), Value::Dict(dict));
    }
    fn scoped_dict_pref_update_remove(&mut self, path: &str, key: &str) {
        let mut dict = self.get_dict(path);
        dict.remove(key);
        self.values.insert(path.to_string(), Value::Dict(dict));
    }
}

/// إعداد خدمة مقاييس SERP للبروفايل كما يبلّغه المضيف.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileSerpMetricsConfig {
    /// تفعيل الـfeature؛ الافتراضي قرار الأصل
    /// (`FEATURE_ENABLED_BY_DEFAULT`).
    pub feature_enabled: bool,
    /// فترة الاحتفاظ بالأيام؛ الافتراضي بارامتر الأصل.
    pub time_period_in_days: usize,
    /// علم P3A في بارامترات الأصل؛ الإبلاغ نفسه محلي
    /// فقط هنا فلا يفتح هذا العلم أي إرسال.
    pub p3a_enabled: bool,
    /// اسم مخزن الفترة داخل prefs الجلسة.
    pub storage_pref_name: String,
    /// جدول قوالب التصنيف المحلي.
    pub templates: Vec<SearchEngineTemplate>,
}

impl Default for ProfileSerpMetricsConfig {
    fn default() -> Self {
        Self {
            feature_enabled: K_SERP_METRICS_FEATURE.enabled_by_default,
            time_period_in_days: K_SERP_METRICS_TIME_PERIOD_IN_DAYS.default_value,
            p3a_enabled: K_SERP_METRICS_P3A.default_value,
            storage_pref_name: LOCAL_TIME_PERIOD_STORAGE_PREF.to_string(),
            templates: local_default_templates(),
        }
    }
}

/// بوابة صريحة تفسّر نتيجة حدث؛ لا نجاح كاذب.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SerpMetricsGate {
    /// الفعل تمّ فعلًا في الحالة المحلية.
    Applied,
    /// الـfeature معطّلة؛ خدمة المقاييس المترجمة فارغة
    /// (`Get` يعيد nullptr في الأصل) فلا تسجيل.
    FeatureDisabled,
    /// الرابط ليس صفحة نتائج محرك بحث مصنّفة.
    NotSerp,
    /// نفس استعلام البحث السابق مباشرة؛ لا عدّ مكرر
    /// لإعادة تحميل/تنقّل داخل النتائج نفسها.
    DuplicateSameQuery,
    /// الإبلاغ الخارجي غير موجود بقرار local-only.
    LocalOnlyNoReporting,
}

/// عدّادات بحث بأنواع مقياس الأصل الثلاثة.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SerpSearchCounts {
    pub brave: usize,
    pub google: usize,
    pub other: usize,
}

impl SerpSearchCounts {
    fn record(&mut self, metric_type: SerpMetricType) {
        match metric_type {
            SerpMetricType::Brave => self.brave += 1,
            SerpMetricType::Google => self.google += 1,
            SerpMetricType::Other => self.other += 1,
            SerpMetricType::Undefined => {}
        }
    }
    pub fn total(&self) -> usize {
        self.brave + self.google + self.other
    }
}

/// نتيجة تنقّل واحد: تصنيف وتسجيل typed.
#[derive(Clone, Debug, PartialEq)]
pub struct SerpNavigationOutcome {
    pub gate: SerpMetricsGate,
    pub url: String,
    /// نوع المحرك المصنّف إن كان الرابط SERP.
    pub engine_type: Option<SearchEngineType>,
    /// نوع مقياس الأصل المقابل (Undefined بلا تصنيف).
    pub metric_type: SerpMetricType,
    /// هل سُجّل البحث فعلًا في خدمة المقاييس.
    pub recorded: bool,
    /// لمحرك Google: هل هو بحث ويب عادي لا عمودي
    /// (قرار أدوات المصنّف المترجم)؛ معلومة للمضيف
    /// لا بوابة تسجيل من عندنا.
    pub google_web_search: Option<bool>,
}

/// حدث بروفايل يغذّي الخدمة.
#[derive(Clone, Debug, PartialEq)]
pub enum ProfileSerpMetricsEvent {
    Navigation { url: String },
    ClearHistory,
    LastReportedAtUpdated { time: Time },
    P3aReportRequested,
    PrefsImported { values: BTreeMap<String, Value> },
}

/// نتيجة حدث واحد typed.
#[derive(Clone, Debug, PartialEq)]
pub enum ProfileSerpMetricsOutcome {
    Navigation(SerpNavigationOutcome),
    ClearHistory {
        gate: SerpMetricsGate,
        cleared_session_counts: SerpSearchCounts,
    },
    LastReportedAt {
        gate: SerpMetricsGate,
        time: Time,
    },
    P3aReport {
        gate: SerpMetricsGate,
        yesterday_counts: SerpSearchCounts,
        stale_period_count: usize,
    },
    PrefsImported {
        gate: SerpMetricsGate,
        entries: usize,
    },
}

/// لقطة حالة الخدمة كما يقرأها المضيف/التقارير.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileSerpMetricsSnapshot {
    pub feature_name: &'static str,
    pub feature_enabled: bool,
    pub time_period_in_days: usize,
    pub p3a_enabled: bool,
    pub storage_pref_name: String,
    pub deprecated_storage_pref_name: &'static str,
    pub last_reported_at_pref_name: &'static str,
    pub p3a_last_reported_at_dict_pref_name: &'static str,
    pub template_count: usize,
    pub navigations_seen: usize,
    pub searches_recorded: usize,
    pub session_counts: SerpSearchCounts,
    pub yesterday_counts: SerpSearchCounts,
    pub stale_period_count: usize,
    pub last_serp_url: Option<String>,
    pub last_reported_at: Time,
}

/// خدمة مقاييس SERP للبروفايل: تملك خدمة المقاييس
/// المترجمة وبيئة المصنّف المحلية وprefs الجلسة.
pub struct ProfileSerpMetrics {
    config: ProfileSerpMetricsConfig,
    environment: ShellClassifierEnvironment,
    prefs: Rc<RefCell<LocalSerpPrefService>>,
    service: SerpMetricsService,
    session_counts: SerpSearchCounts,
    navigations_seen: usize,
    searches_recorded: usize,
    last_serp_url: Option<GUrl>,
}

impl std::fmt::Debug for ProfileSerpMetrics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileSerpMetrics")
            .field("feature_enabled", &self.config.feature_enabled)
            .field("navigations_seen", &self.navigations_seen)
            .field("searches_recorded", &self.searches_recorded)
            .finish_non_exhaustive()
    }
}

impl Default for ProfileSerpMetrics {
    fn default() -> Self {
        Self::new(ProfileSerpMetricsConfig::default())
    }
}

impl ProfileSerpMetrics {
    pub fn new(config: ProfileSerpMetricsConfig) -> Self {
        let mut config = config;
        // فترة صفر تلفّ في حسابات المخزن المترجم؛ الحد
        // الأدنى الفعلي يوم واحد صراحة في اللقطة.
        config.time_period_in_days = config.time_period_in_days.max(1);
        if config.storage_pref_name.is_empty() {
            config.storage_pref_name = LOCAL_TIME_PERIOD_STORAGE_PREF.to_string();
        }
        let prefs = Rc::new(RefCell::new(LocalSerpPrefService::new(
            &config.storage_pref_name,
        )));
        let service = Self::build_service(&config, &prefs);
        Self {
            environment: ShellClassifierEnvironment {
                templates: config.templates.clone(),
            },
            config,
            prefs,
            service,
            session_counts: SerpSearchCounts::default(),
            navigations_seen: 0,
            searches_recorded: 0,
            last_serp_url: None,
        }
    }

    /// بناء خدمة المقاييس المترجمة بمصنع مخزن prefs
    /// المترجم؛ قرار الـfeature داخل الخدمة نفسها.
    fn build_service(
        config: &ProfileSerpMetricsConfig,
        prefs: &Rc<RefCell<LocalSerpPrefService>>,
    ) -> SerpMetricsService {
        let prefs_dyn: Rc<RefCell<dyn PrefService>> = prefs.clone();
        let factory = SerpMetricsPrefTimePeriodStoreFactory::new(
            prefs_dyn.clone(),
            &config.storage_pref_name,
        );
        SerpMetricsService::new(
            prefs_dyn,
            &factory,
            config.feature_enabled,
            config.time_period_in_days,
        )
    }

    /// نوع مقياس الأصل لنوع محرك مصنّف.
    fn metric_type(engine_type: SearchEngineType) -> SerpMetricType {
        match engine_type {
            SearchEngineType::Brave => SerpMetricType::Brave,
            SearchEngineType::Google => SerpMetricType::Google,
            _ => SerpMetricType::Other,
        }
    }

    /// حدث تنقّل: تصنيف بالمصنّف المترجم، منع عدّ نفس
    /// الاستعلام المتتالي، وتسجيل في خدمة المقاييس.
    pub fn on_navigation(&mut self, url: &str) -> SerpNavigationOutcome {
        self.navigations_seen += 1;
        let gurl = GUrl::new(url);
        let engine_type = maybe_classify_search_engine(&self.environment, &gurl);
        let mut outcome = SerpNavigationOutcome {
            gate: SerpMetricsGate::Applied,
            url: url.to_string(),
            engine_type,
            metric_type: SerpMetricType::Undefined,
            recorded: false,
            google_web_search: None,
        };
        let Some(engine_type) = engine_type else {
            // تنقّل غير SERP يقطع تتالي منع التكرار:
            // عودة لاحقة لنفس النتائج بحث جديد عندنا.
            self.last_serp_url = None;
            outcome.gate = SerpMetricsGate::NotSerp;
            return outcome;
        };
        outcome.metric_type = Self::metric_type(engine_type);
        if engine_type == SearchEngineType::Google {
            outcome.google_web_search = Some(is_google_web_search(&gurl));
        }
        // المصنّف المترجم لا يصنّف إلا المسموح أو Ask
        // Brave Search؛ فحص صريح يوثّق العقد ولا يغيّره.
        debug_assert!(
            is_allowed_search_engine(engine_type) || engine_type == SearchEngineType::Brave
        );
        if let Some(previous) = &self.last_serp_url {
            if is_same_search_query(&self.environment, previous, &gurl) {
                outcome.gate = SerpMetricsGate::DuplicateSameQuery;
                return outcome;
            }
        }
        self.last_serp_url = Some(gurl);
        match self.service.get() {
            Some(metrics) => {
                metrics.record_search(outcome.metric_type);
                self.session_counts.record(outcome.metric_type);
                self.searches_recorded += 1;
                outcome.recorded = true;
            }
            None => {
                outcome.gate = SerpMetricsGate::FeatureDisabled;
            }
        }
        outcome
    }

    /// مسح سجل المقاييس كما `ClearHistory` في الأصل.
    pub fn clear_history(&mut self) -> (SerpMetricsGate, SerpSearchCounts) {
        let cleared = self.session_counts;
        match self.service.get() {
            Some(metrics) => {
                metrics.clear_history();
                self.session_counts = SerpSearchCounts::default();
                self.last_serp_url = None;
                (SerpMetricsGate::Applied, cleared)
            }
            None => (SerpMetricsGate::FeatureDisabled, cleared),
        }
    }

    /// تحديث وقت آخر إبلاغ في prefs الجلسة؛ يقطع
    /// عدّادات أمس/الفترة القديمة بقرارات المكوّن.
    pub fn on_last_reported_at_updated(&mut self, time: Time) -> SerpMetricsGate {
        self.prefs.borrow_mut().set_time(K_LAST_REPORTED_AT, time);
        SerpMetricsGate::Applied
    }

    /// عدّادات أمس بأنواعها من خدمة المقاييس المترجمة.
    pub fn yesterday_counts(&mut self) -> SerpSearchCounts {
        match self.service.get() {
            Some(metrics) => SerpSearchCounts {
                brave: metrics.get_search_count_for_yesterday(SerpMetricType::Brave, None),
                google: metrics.get_search_count_for_yesterday(SerpMetricType::Google, None),
                other: metrics.get_search_count_for_yesterday(SerpMetricType::Other, None),
            },
            None => SerpSearchCounts::default(),
        }
    }

    /// عدّ الفترة القديمة الكلي من خدمة المقاييس.
    pub fn stale_period_count(&mut self) -> usize {
        match self.service.get() {
            Some(metrics) => metrics.get_search_count_for_stale_period(None),
            None => 0,
        }
    }

    /// طلب تقرير P3A: أعداد محلية وبوابة لا إرسال.
    pub fn on_p3a_report_requested(&mut self) -> (SerpMetricsGate, SerpSearchCounts, usize) {
        let yesterday = self.yesterday_counts();
        let stale = self.stale_period_count();
        (SerpMetricsGate::LocalOnlyNoReporting, yesterday, stale)
    }

    /// تصدير prefs الجلسة للحفظ عند الأب.
    pub fn export_prefs(&self) -> BTreeMap<String, Value> {
        self.prefs.borrow().export_values()
    }

    /// استيراد prefs محفوظة وإعادة بناء خدمة المقاييس
    /// حتى تحمل مخازن الفترة قيمها عند الإنشاء كما
    /// الأصل؛ عدّادات الجلسة عندنا لا تتأثر.
    pub fn import_prefs(&mut self, values: BTreeMap<String, Value>) -> usize {
        let entries = self.prefs.borrow_mut().import_values(values);
        self.service = Self::build_service(&self.config, &self.prefs);
        entries
    }

    /// توزيع حدث بروفايل على مساره typed.
    pub fn on_event(&mut self, event: ProfileSerpMetricsEvent) -> ProfileSerpMetricsOutcome {
        match event {
            ProfileSerpMetricsEvent::Navigation { url } => {
                ProfileSerpMetricsOutcome::Navigation(self.on_navigation(&url))
            }
            ProfileSerpMetricsEvent::ClearHistory => {
                let (gate, cleared_session_counts) = self.clear_history();
                ProfileSerpMetricsOutcome::ClearHistory {
                    gate,
                    cleared_session_counts,
                }
            }
            ProfileSerpMetricsEvent::LastReportedAtUpdated { time } => {
                ProfileSerpMetricsOutcome::LastReportedAt {
                    gate: self.on_last_reported_at_updated(time),
                    time,
                }
            }
            ProfileSerpMetricsEvent::P3aReportRequested => {
                let (gate, yesterday_counts, stale_period_count) = self.on_p3a_report_requested();
                ProfileSerpMetricsOutcome::P3aReport {
                    gate,
                    yesterday_counts,
                    stale_period_count,
                }
            }
            ProfileSerpMetricsEvent::PrefsImported { values } => {
                ProfileSerpMetricsOutcome::PrefsImported {
                    gate: SerpMetricsGate::Applied,
                    entries: self.import_prefs(values),
                }
            }
        }
    }

    pub fn snapshot(&mut self) -> ProfileSerpMetricsSnapshot {
        let yesterday_counts = self.yesterday_counts();
        let stale_period_count = self.stale_period_count();
        ProfileSerpMetricsSnapshot {
            feature_name: K_SERP_METRICS_FEATURE.name,
            feature_enabled: self.config.feature_enabled,
            time_period_in_days: self.config.time_period_in_days,
            p3a_enabled: self.config.p3a_enabled,
            storage_pref_name: self.config.storage_pref_name.clone(),
            deprecated_storage_pref_name: K_DEPRECATED_SERP_METRICS_TIME_PERIOD_STORAGE,
            last_reported_at_pref_name: K_LAST_REPORTED_AT,
            p3a_last_reported_at_dict_pref_name: K_P3A_LAST_REPORTED_AT_DICT,
            template_count: self.environment.templates.len(),
            navigations_seen: self.navigations_seen,
            searches_recorded: self.searches_recorded,
            session_counts: self.session_counts,
            yesterday_counts,
            stale_period_count,
            last_serp_url: self
                .last_serp_url
                .as_ref()
                .map(|url| url.spec().to_string()),
            last_reported_at: self.prefs.borrow().get_time(K_LAST_REPORTED_AT),
        }
    }
}

thread_local! {
    /// خدمة مقاييس SERP للبروفايل على خيط الواجهة
    /// (خدمة المقاييس وprefs مبنية على Rc كما حدودها
    /// المترجمة، فلا تعيش داخل حالة Send عامة).
    static SERVICE: RefCell<ProfileSerpMetrics> =
        RefCell::new(ProfileSerpMetrics::default());
}

/// ضبط خدمة البروفايل الخيطية بإعداد المضيف (feature
/// وفترة وقوالب)؛ يستبدل الخدمة كلها فلا يبقى حالة من
/// إعداد سابق، وprefs محفوظة تُستورد بعده بحدثها.
pub fn configure(config: ProfileSerpMetricsConfig) {
    SERVICE.with(|service| {
        *service.borrow_mut() = ProfileSerpMetrics::new(config);
    });
}

/// تشغيل دالة على خدمة البروفايل الخيطية.
pub fn with_service<R>(f: impl FnOnce(&mut ProfileSerpMetrics) -> R) -> R {
    SERVICE.with(|service| f(&mut service.borrow_mut()))
}

/// حدث تنقّل من المضيف/LinkedCrates.
pub fn on_navigation(url: &str) -> SerpNavigationOutcome {
    with_service(|service| service.on_navigation(url))
}

/// حدث بروفايل إلى الخدمة الخيطية.
pub fn on_event(event: ProfileSerpMetricsEvent) -> ProfileSerpMetricsOutcome {
    with_service(|service| service.on_event(event))
}

/// لقطة الخدمة الخيطية الحالية.
pub fn snapshot() -> ProfileSerpMetricsSnapshot {
    with_service(|service| service.snapshot())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigations_classify_record_and_deduplicate() {
        let mut service = ProfileSerpMetrics::default();
        let google = service.on_navigation("https://www.google.com/search?q=rust&t=web");
        assert_eq!(google.gate, SerpMetricsGate::Applied);
        assert_eq!(google.engine_type, Some(SearchEngineType::Google));
        assert_eq!(google.metric_type, SerpMetricType::Google);
        assert!(google.recorded);
        assert_eq!(google.google_web_search, Some(true));
        // نفس الاستعلام ببارامترات إضافية: تكرار لا عدّ.
        let duplicate = service.on_navigation("https://www.google.com/search?t=web&q=rust");
        assert_eq!(duplicate.gate, SerpMetricsGate::DuplicateSameQuery);
        assert!(!duplicate.recorded);
        // بحث عمودي Google يصنّف ويُعلَّم غير ويب عادي.
        let vertical = service.on_navigation("https://www.google.com/search?q=cats&udm=2");
        assert_eq!(vertical.google_web_search, Some(false));
        assert!(vertical.recorded);
        let brave = service.on_navigation("https://search.brave.com/search?q=rust");
        assert_eq!(brave.metric_type, SerpMetricType::Brave);
        assert!(brave.recorded);
        let duck = service.on_navigation("https://duckduckgo.com/?q=rust");
        assert_eq!(duck.metric_type, SerpMetricType::Other);
        assert!(duck.recorded);
        let plain = service.on_navigation("https://example.com/");
        assert_eq!(plain.gate, SerpMetricsGate::NotSerp);
        assert_eq!(plain.engine_type, None);
        assert!(!plain.recorded);
        let snapshot = service.snapshot();
        assert_eq!(snapshot.feature_name, "SerpMetricsFeature");
        assert_eq!(snapshot.time_period_in_days, 28);
        assert_eq!(snapshot.navigations_seen, 6);
        assert_eq!(snapshot.searches_recorded, 4);
        assert_eq!(
            snapshot.session_counts,
            SerpSearchCounts {
                brave: 1,
                google: 2,
                other: 1
            }
        );
        // مسجلة اليوم: أمس والفترة القديمة صفر.
        assert_eq!(snapshot.yesterday_counts.total(), 0);
        assert_eq!(snapshot.stale_period_count, 0);
    }

    #[test]
    fn ask_brave_and_startpage_classify_through_translated_classifier() {
        let mut service = ProfileSerpMetrics::default();
        let ask = service.on_navigation("https://search.brave.com/ask?q=rust");
        assert_eq!(ask.engine_type, Some(SearchEngineType::Brave));
        assert_eq!(ask.metric_type, SerpMetricType::Brave);
        assert!(ask.recorded);
        // Startpage بمسارها الجديد fallback المصنّف،
        // وتكرارها لا يُمنع بقرار is_same في الأصل.
        let startpage = service.on_navigation("https://www.startpage.com/sp/search");
        assert_eq!(startpage.engine_type, Some(SearchEngineType::Startpage));
        assert_eq!(startpage.metric_type, SerpMetricType::Other);
        let again = service.on_navigation("https://www.startpage.com/sp/search");
        assert!(again.recorded);
        // بلا مصطلحات لا تصنيف.
        let empty = service.on_navigation("https://www.google.com/search?q=");
        assert_eq!(empty.gate, SerpMetricsGate::NotSerp);
    }

    #[test]
    fn disabled_feature_classifies_but_never_records() {
        let mut service = ProfileSerpMetrics::new(ProfileSerpMetricsConfig {
            feature_enabled: false,
            ..ProfileSerpMetricsConfig::default()
        });
        let outcome = service.on_navigation("https://www.bing.com/search?q=rust");
        assert_eq!(outcome.gate, SerpMetricsGate::FeatureDisabled);
        assert_eq!(outcome.engine_type, Some(SearchEngineType::Bing));
        assert!(!outcome.recorded);
        assert_eq!(service.snapshot().searches_recorded, 0);
        let (gate, _) = service.clear_history();
        assert_eq!(gate, SerpMetricsGate::FeatureDisabled);
    }

    #[test]
    fn clear_history_and_p3a_local_only_gate() {
        let mut service = ProfileSerpMetrics::default();
        service.on_navigation("https://www.ecosia.org/search?q=rust");
        let (gate, yesterday, stale) = service.on_p3a_report_requested();
        assert_eq!(gate, SerpMetricsGate::LocalOnlyNoReporting);
        assert_eq!(yesterday.total(), 0);
        assert_eq!(stale, 0);
        let outcome = service.on_event(ProfileSerpMetricsEvent::ClearHistory);
        assert!(matches!(
            outcome,
            ProfileSerpMetricsOutcome::ClearHistory {
                gate: SerpMetricsGate::Applied,
                cleared_session_counts: SerpSearchCounts { other: 1, .. }
            }
        ));
        assert_eq!(service.snapshot().session_counts.total(), 0);
        // بعد المسح نفس الرابط يسجل من جديد.
        let again = service.on_navigation("https://www.ecosia.org/search?q=rust");
        assert!(again.recorded);
    }

    #[test]
    fn prefs_export_import_round_trip_rebuilds_service() {
        let mut service = ProfileSerpMetrics::default();
        service.on_navigation("https://www.qwant.com/?q=rust");
        let reported = Time::from_seconds_since_unix_epoch(1_700_000_000.0);
        assert_eq!(
            service.on_last_reported_at_updated(reported),
            SerpMetricsGate::Applied
        );
        let exported = service.export_prefs();
        assert!(exported.contains_key(LOCAL_TIME_PERIOD_STORAGE_PREF));
        assert!(exported.contains_key(K_LAST_REPORTED_AT));
        let mut restored = ProfileSerpMetrics::default();
        let entries = restored.import_prefs(exported);
        assert!(entries >= 2);
        let snapshot = restored.snapshot();
        assert_eq!(snapshot.last_reported_at, reported);
        // عدّادات جلسة المستعيد لم تُخترع من الاستيراد.
        assert_eq!(snapshot.session_counts.total(), 0);
        // والخدمة المعاد بناؤها تسجل فوق المخزن المستورد.
        let outcome = restored.on_navigation("https://search.yahoo.com/search?p=rust");
        assert!(outcome.recorded);
    }

    #[test]
    fn custom_templates_replace_local_table() {
        let mut service = ProfileSerpMetrics::new(ProfileSerpMetricsConfig {
            templates: vec![SearchEngineTemplate::new(
                "custom",
                SearchEngineType::Duckduckgo,
                "search.example.org",
                "/find",
                "query",
            )],
            ..ProfileSerpMetricsConfig::default()
        });
        let custom = service.on_navigation("https://search.example.org/find?query=rust");
        assert!(custom.recorded);
        assert_eq!(custom.metric_type, SerpMetricType::Other);
        // جدول المضيف وحده: Google الافتراضي غائب.
        let google = service.on_navigation("https://www.google.com/search?q=rust");
        assert_eq!(google.gate, SerpMetricsGate::NotSerp);
        assert_eq!(service.snapshot().template_count, 1);
    }
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileSerpMetrics;

// ------------------------------------------- حفظ دائم (موجة 9-B)

fn serp_value_to_json(value: &Value) -> serde_json::Value {
    match value {
        Value::Null => serde_json::Value::Null,
        Value::Bool(value) => serde_json::Value::Bool(*value),
        Value::Int(value) => serde_json::Value::from(*value),
        Value::Double(value) => serde_json::Number::from_f64(*value)
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        Value::String(value) => serde_json::Value::String(value.clone()),
        Value::List(list) => {
            serde_json::Value::Array(list.0.iter().map(serp_value_to_json).collect())
        }
        Value::Dict(dict) => serde_json::Value::Object(
            dict.0
                .iter()
                .map(|(key, value)| (key.clone(), serp_value_to_json(value)))
                .collect(),
        ),
    }
}

fn serp_value_from_json(value: &serde_json::Value) -> Value {
    match value {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(value) => Value::Bool(*value),
        serde_json::Value::String(value) => Value::String(value.clone()),
        serde_json::Value::Number(number) => match number.as_i64() {
            Some(value) => Value::Int(value),
            None => Value::Double(number.as_f64().unwrap_or(0.0)),
        },
        serde_json::Value::Array(items) => Value::List(ListValue(
            items
                .iter()
                .take(100_000)
                .map(serp_value_from_json)
                .collect(),
        )),
        serde_json::Value::Object(map) => Value::Dict(DictValue(
            map.iter()
                .take(100_000)
                .map(|(key, value)| (key.clone(), serp_value_from_json(value)))
                .collect(),
        )),
    }
}

impl crate::profile_store::PersistedProfileService for ProfileSerpMetrics {
    const SECTION: &'static str = "serp_metrics";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs الفترة (مخزن أيام البحث وآخر إبلاغ)
        // عبر تصدير الخدمة الموجود، وعدّادات الجلسة
        // وآخر رابط SERP لمنع التكرار بعد إعادة التشغيل.
        serde_json::json!({
            "prefs": self.export_prefs().iter()
                .map(|(name, value)| (name.clone(), serp_value_to_json(value)))
                .collect::<serde_json::Map<_, _>>(),
            "session_counts": {
                "brave": self.session_counts.brave,
                "google": self.session_counts.google,
                "other": self.session_counts.other,
            },
            "navigations_seen": self.navigations_seen,
            "searches_recorded": self.searches_recorded,
            "last_serp_url": self.last_serp_url.as_ref().map(|url| url.spec().to_string()),
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_object, state_str, state_u64};
        let mut applied = 0;
        if let Some(prefs) = state_object(state, "prefs") {
            let values: BTreeMap<String, Value> = prefs
                .iter()
                .take(4096)
                .map(|(name, value)| (name.clone(), serp_value_from_json(value)))
                .collect();
            // import_prefs يعيد بناء خدمة المقاييس حتى
            // تحمل مخازن الفترة قيمها كما الأصل.
            applied += self.import_prefs(values);
        }
        if let Some(counts) = state_object(state, "session_counts") {
            let counts = serde_json::Value::Object(counts.clone());
            let read = |key: &str| {
                state_u64(&counts, key)
                    .and_then(|value| usize::try_from(value).ok())
                    .unwrap_or(0)
            };
            self.session_counts = SerpSearchCounts {
                brave: read("brave"),
                google: read("google"),
                other: read("other"),
            };
            applied += 1;
        }
        if let Some(value) = state_u64(state, "navigations_seen") {
            if let Ok(value) = usize::try_from(value) {
                self.navigations_seen = value;
                applied += 1;
            }
        }
        if let Some(value) = state_u64(state, "searches_recorded") {
            if let Ok(value) = usize::try_from(value) {
                self.searches_recorded = value;
                applied += 1;
            }
        }
        if state.get("last_serp_url").is_some() {
            self.last_serp_url = state_str(state, "last_serp_url")
                .filter(|url| url.len() <= 8192)
                .map(GUrl::new);
            applied += 1;
        }
        applied
    }
}
