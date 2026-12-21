//! ProfileMiscMetrics — مقابل `browser/misc_metrics/
//! profile_misc_metrics_service.{h,cc}` في Brave: طبقة
//! المتصفح التي تملك وحدات `components/misc_metrics`
//! وتغذّيها بأحداث حقيقية (تبويب، قائمة، صفحة بداية،
//! لغة، dapp...). قبل هذه الموجة كانت تلك الوحدات جزرًا
//! مترجمة بلا مستدعٍ (خريطة Graphify 2026-12-21).
//!
//! حدود صريحة: التسجيل محلي فقط — لا رفع P3A/UMA ولا
//! شبكة (قرار local-only)؛ الـhistograms تُحفظ في ذاكرة
//! الجلسة وتُقرأ بـ[`ProfileMiscMetrics::recorded_samples`].
//! مخازن الفترة ذاكرية (`DailyValues` المترجمة) لا
//! تُحفظ على القرص بعد؛ الحفظ الدائم عبر prefs البروفايل
//! عيب باقٍ موثق في تقرير Graphify، لا نجاح كاذب.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use onyx_rust_misc_metrics::autofill_metrics::{AutofillMetrics, PersonalDataManagerBoundary};
use onyx_rust_misc_metrics::bounds::{
    Clock, ClockHandle, CustomAttributesHandle, FakeIsoWeeklyStorage, FakeMonthlyStorage,
    FakeWallClockTimer, FakeWeeklyStorage, Gurl, HistogramHandle, PrefHandle,
    TestEventRelayObserver, TestingPrefService, Time, TimeDelta, TimerHandle, UmaHistogramBoundary,
};
use onyx_rust_misc_metrics::brave_search_metrics::TemplateUrlServiceBoundary;
use onyx_rust_misc_metrics::features::K_FINGERPRINT_INPUT_METRICS;
use onyx_rust_misc_metrics::general_browser_usage::GeneralBrowserUsage;
use onyx_rust_misc_metrics::image_metadata_stripper_metrics::{
    ImageMetadataStripperMetrics, StrippingClient,
};
use onyx_rust_misc_metrics::language_metrics::LanguageMetrics;
use onyx_rust_misc_metrics::menu_metrics::{MenuGroup, MenuMetrics};
use onyx_rust_misc_metrics::misc_metrics_mojom::Web3MetricsMojom;
use onyx_rust_misc_metrics::new_tab_metrics::NewTabMetrics;
use onyx_rust_misc_metrics::page_metrics::{
    BookmarkCounterBoundary, ControlType, HistoryServiceBoundary, HttpsEvent,
    HttpsUpgradeControlBoundary, InterstitialDecision, PageMetrics,
};
use onyx_rust_misc_metrics::privacy_hub_metrics::PrivacyHubMetrics;
use onyx_rust_misc_metrics::quick_search_metrics::QuickSearchMetrics;
use onyx_rust_misc_metrics::renderer::web3_metrics_render_frame_observer::{
    RenderFrameBoundary, Web3MetricsRenderFrameObserver, Web3MetricsRenderFrameObserverDelegate,
};
use onyx_rust_misc_metrics::split_view_metrics::SplitViewMetrics;
use onyx_rust_misc_metrics::tab_metrics::TabMetrics;
use onyx_rust_misc_metrics::uptime_monitor::UptimeMonitor;
use onyx_rust_misc_metrics::web3_metrics::Web3Metrics;

/// ساعة النظام الحقيقية (مقابل `base::Time::Now()`).
struct SystemClock;
impl Clock for SystemClock {
    fn now(&self) -> Time {
        let micros = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_micros() as i64)
            .unwrap_or(0);
        Time::from_micros_since_unix_epoch(micros)
    }
}

/// مسجّل histograms محلي: يحتفظ بالعينات بترتيبها،
/// بلا أي وجهة إرسال.
#[derive(Debug, Default)]
pub struct LocalHistogramRecorder {
    samples: BTreeMap<String, Vec<i32>>,
}
impl LocalHistogramRecorder {
    fn record(&mut self, name: &str, sample: i32) {
        self.samples
            .entry(name.to_string())
            .or_default()
            .push(sample);
    }
}
impl UmaHistogramBoundary for LocalHistogramRecorder {
    fn uma_histogram_boolean(&mut self, name: &str, value: bool) {
        self.record(name, i32::from(value));
    }
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, _boundary: i32) {
        self.record(name, sample);
    }
    fn uma_histogram_enumeration(&mut self, name: &str, sample: i32, _boundary: i32) {
        self.record(name, sample);
    }
}

/// حالة بيانات الملء التلقائي كما يراها الحد المترجم:
/// محمّلة؟ وبطاقات فارغة؟ يحدّثها المضيف عند تغيّر
/// بيانات الدفع، بلا قراءة بيانات بطاقة حقيقية هنا.
#[derive(Debug, Clone, Copy, Default)]
pub struct AutofillDataState {
    pub loaded: bool,
    pub credit_cards_empty: bool,
}
struct ShellPersonalDataManager(Rc<RefCell<AutofillDataState>>);
impl PersonalDataManagerBoundary for ShellPersonalDataManager {
    fn is_data_loaded(&self) -> bool {
        self.0.borrow().loaded
    }
    fn credit_cards_empty(&self) -> bool {
        self.0.borrow().credit_cards_empty
    }
}

/// محرك البحث الافتراضي عند حد shell: DuckDuckGo
/// بقرار عبد الله الأولي؛ يحدّثه المضيف عند تغييره.
struct ShellTemplateUrlService;
impl TemplateUrlServiceBoundary for ShellTemplateUrlService {
    fn get_default_search_provider_engine_type(
        &self,
    ) -> Option<onyx_rust_misc_metrics::engine_ids::SearchEngineType> {
        Some(onyx_rust_misc_metrics::engine_ids::SearchEngineType::Duckduckgo)
    }
    fn get_default_search_provider_keyword(&self) -> Option<String> {
        Some(":d".to_string())
    }
}
struct ShellHttpsUpgradeControl;
impl HttpsUpgradeControlBoundary for ShellHttpsUpgradeControl {
    fn get_https_upgrade_control_type(&self) -> ControlType {
        ControlType::Default
    }
}
/// تاريخ/علامات محليان: لا قراءة تاريخ حقيقية بعد من
/// المضيف، فالنتيجة فارغة صريحة لا أرقام مخترعة.
struct ShellHistoryService;
impl HistoryServiceBoundary for ShellHistoryService {
    fn get_domain_diversity(&self) -> Vec<Option<i32>> {
        Vec::new()
    }
    fn get_history_count(&self, _frame_start: Time, _now: Time) -> (bool, i32) {
        (false, 0)
    }
}
struct ShellBookmarkCounter;
impl BookmarkCounterBoundary for ShellBookmarkCounter {
    fn restart(&mut self) -> Option<i64> {
        None
    }
}
/// مراقب زمن تشغيل الجلسة (تنفيذ UptimeMonitor عند
/// طبقة المتصفح كما Brave): يبدأ عند إنشاء الخدمة.
pub struct ShellUptimeMonitor {
    started: std::time::Instant,
    in_use: std::cell::Cell<bool>,
}
impl ShellUptimeMonitor {
    fn new() -> Self {
        ShellUptimeMonitor {
            started: std::time::Instant::now(),
            in_use: std::cell::Cell::new(true),
        }
    }
    pub fn set_in_use(&self, in_use: bool) {
        self.in_use.set(in_use);
    }
}
impl UptimeMonitor for ShellUptimeMonitor {
    fn get_used_time_in_week(&self) -> TimeDelta {
        TimeDelta::seconds(self.started.elapsed().as_secs() as i64)
    }
    fn get_weak_ptr(&self) -> std::rc::Weak<dyn UptimeMonitor> {
        // لا ملكية Rc ذاتية هنا؛ الضعيف الفارغ صريح
        // حتى يملكه المضيف بـRc (حد موثق).
        std::rc::Weak::<ShellUptimeMonitor>::new()
    }
    fn is_in_use(&self) -> bool {
        self.in_use.get()
    }
}
struct ShellWeb3Delegate(std::rc::Rc<std::cell::Cell<bool>>);
impl Web3MetricsRenderFrameObserverDelegate for ShellWeb3Delegate {
    fn is_web3_enabled(&self) -> bool {
        self.0.get()
    }
}
struct ShellRenderFrame {
    origin: Gurl,
    secure: bool,
    provisional: bool,
}
impl RenderFrameBoundary for ShellRenderFrame {
    fn security_origin_url(&self) -> Gurl {
        self.origin.clone()
    }
    fn is_secure_context(&self) -> bool {
        self.secure
    }
    fn is_provisional(&self) -> bool {
        self.provisional
    }
}
/// جسر mojom Web3 إلى وحدة المقاييس نفسها.
struct ShellWeb3Mojom(Web3Metrics);
impl Web3MetricsMojom for ShellWeb3Mojom {
    fn record_dapp_visit(&mut self) {
        self.0.record_dapp_visit();
    }
}

/// خدمة مقاييس البروفايل: تملك الوحدات المترجمة
/// وتستقبل أحداث المتصفح من `LinkedCrates`/المضيف.
pub struct ProfileMiscMetrics {
    tab: TabMetrics,
    menu: MenuMetrics,
    new_tab: NewTabMetrics,
    privacy_hub: PrivacyHubMetrics,
    split_view: SplitViewMetrics,
    web3: Web3Metrics,
    language: LanguageMetrics,
    autofill: AutofillMetrics,
    autofill_state: Rc<RefCell<AutofillDataState>>,
    image_stripper: ImageMetadataStripperMetrics,
    general_usage: GeneralBrowserUsage,
    page: PageMetrics,
    quick_search: QuickSearchMetrics,
    uptime: ShellUptimeMonitor,
    web3_observer: Web3MetricsRenderFrameObserver,
    web3_enabled: std::rc::Rc<std::cell::Cell<bool>>,
    recorder: Rc<RefCell<LocalHistogramRecorder>>,
    local_state_prefs: Rc<RefCell<TestingPrefService>>,
    profile_prefs: Rc<RefCell<TestingPrefService>>,
}

impl std::fmt::Debug for ProfileMiscMetrics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileMiscMetrics")
            .field("histograms", &self.recorder.borrow().samples.len())
            .finish_non_exhaustive()
    }
}

impl Default for ProfileMiscMetrics {
    fn default() -> Self {
        Self::new()
    }
}

impl ProfileMiscMetrics {
    pub fn new() -> Self {
        let clock: ClockHandle = Rc::new(SystemClock);
        let recorder = Rc::new(RefCell::new(LocalHistogramRecorder::default()));
        let histogram: HistogramHandle = recorder.clone();
        let timer: TimerHandle = Rc::new(RefCell::new(FakeWallClockTimer::default()));
        let mut registry = TestingPrefService::new();
        TabMetrics::register_prefs(&mut registry);
        MenuMetrics::register_prefs(&mut registry);
        NewTabMetrics::register_prefs(&mut registry);
        PrivacyHubMetrics::register_prefs(&mut registry);
        SplitViewMetrics::register_prefs(&mut registry);
        ImageMetadataStripperMetrics::register_prefs(&mut registry);
        GeneralBrowserUsage::register_prefs(&mut registry);
        PageMetrics::register_prefs(&mut registry);
        QuickSearchMetrics::register_prefs(Some(&mut registry));
        let local_state_prefs = Rc::new(RefCell::new(registry));
        let local_state: PrefHandle = Rc::clone(&local_state_prefs) as PrefHandle;
        let profile_prefs_concrete = Rc::new(RefCell::new(TestingPrefService::new()));
        let profile_prefs: PrefHandle = Rc::clone(&profile_prefs_concrete) as PrefHandle;
        let weekly = |name: &str| {
            Box::new(FakeWeeklyStorage::new(clock.clone(), name))
                as Box<dyn onyx_rust_misc_metrics::bounds::WeeklyStorageBoundary>
        };
        let monthly = |name: &str| {
            Box::new(FakeMonthlyStorage::new(clock.clone(), name))
                as Box<dyn onyx_rust_misc_metrics::bounds::MonthlyStorageBoundary>
        };
        let autofill_state = Rc::new(RefCell::new(AutofillDataState {
            loaded: false,
            credit_cards_empty: true,
        }));
        let web3_enabled = std::rc::Rc::new(std::cell::Cell::new(false));
        let web3_observer = Web3MetricsRenderFrameObserver::new(
            Some(Box::new(ShellRenderFrame {
                origin: Gurl::default(),
                secure: false,
                provisional: false,
            })),
            Box::new(ShellWeb3Delegate(web3_enabled.clone())),
            Box::new(ShellWeb3Mojom(Web3Metrics::new(histogram.clone()))),
        );
        ProfileMiscMetrics {
            tab: TabMetrics::new(
                clock.clone(),
                histogram.clone(),
                timer.clone(),
                weekly("misc_metrics.tab_switcher_new_tabs"),
                weekly("misc_metrics.total_new_tabs"),
                weekly("misc_metrics.new_tab_location_bar_entries"),
                weekly("misc_metrics.total_location_bar_entries"),
            ),
            menu: MenuMetrics::new(
                local_state.clone(),
                clock.clone(),
                histogram.clone(),
                timer.clone(),
                weekly("misc_metrics.menu_shown"),
                weekly("misc_metrics.menu_dismiss"),
            ),
            new_tab: NewTabMetrics::new(
                clock.clone(),
                histogram.clone(),
                timer.clone(),
                false,
                weekly("misc_metrics.ntp_search_usage"),
            ),
            privacy_hub: PrivacyHubMetrics::new(
                clock.clone(),
                histogram.clone(),
                timer.clone(),
                monthly("misc_metrics.privacy_hub_views"),
            ),
            split_view: SplitViewMetrics::new(
                local_state.clone(),
                clock.clone(),
                histogram.clone(),
                timer.clone(),
                monthly("misc_metrics.split_view_usage"),
            ),
            web3: Web3Metrics::new(histogram.clone()),
            language: LanguageMetrics::new(profile_prefs.clone(), histogram.clone()),
            autofill: AutofillMetrics::new(
                Some(Box::new(ShellPersonalDataManager(autofill_state.clone()))),
                histogram.clone(),
            ),
            autofill_state,
            image_stripper: ImageMetadataStripperMetrics::new(
                Some(local_state.clone()),
                clock.clone(),
                histogram.clone(),
                timer.clone(),
            ),
            general_usage: GeneralBrowserUsage::new(
                local_state.clone(),
                clock.clone(),
                histogram.clone(),
                Rc::new(RefCell::new(TestEventRelayObserver::new())) as CustomAttributesHandle,
                timer.clone(),
                false,
                Box::new(FakeIsoWeeklyStorage::new(
                    clock.clone(),
                    "misc_metrics.browser_usage",
                )),
                None,
                false,
                Time::NULL,
            ),
            page: PageMetrics::new(
                local_state.clone(),
                profile_prefs.clone(),
                Box::new(ShellHttpsUpgradeControl),
                Box::new(ShellHistoryService),
                Some(Box::new(ShellBookmarkCounter)),
                Rc::new(RefCell::new(None)),
                Box::new(ShellTemplateUrlService),
                Box::new(|| Time::NULL),
                clock.clone(),
                histogram.clone(),
                Rc::new(RefCell::new(TestEventRelayObserver::new())) as CustomAttributesHandle,
                timer.clone(),
                timer.clone(),
                Box::new({
                    let clock = clock.clone();
                    move |name: &str| {
                        Box::new(FakeWeeklyStorage::new(clock.clone(), name))
                            as Box<dyn onyx_rust_misc_metrics::bounds::WeeklyStorageBoundary>
                    }
                }),
                false,
            ),
            quick_search: QuickSearchMetrics::new(
                local_state,
                clock.clone(),
                histogram.clone(),
                timer,
                Some(Box::new(ShellTemplateUrlService)),
                Box::new(move |key: &str| {
                    Box::new(FakeWeeklyStorage::with_dict_key(
                        clock.clone(),
                        "misc_metrics.quick_search_action_storage",
                        key,
                    ))
                        as Box<dyn onyx_rust_misc_metrics::bounds::WeeklyStorageBoundary>
                }),
            ),
            uptime: ShellUptimeMonitor::new(),
            web3_enabled,
            web3_observer,
            recorder,
            local_state_prefs,
            profile_prefs: profile_prefs_concrete,
        }
    }

    /// هل مقاييس بصمة الإدخال مفعّلة بقرار الـfeature
    /// المترجم (بوابة قبل أي تسجيل من ذلك النوع).
    pub fn fingerprint_input_metrics_enabled(&self) -> bool {
        K_FINGERPRINT_INPUT_METRICS.enabled_by_default
    }

    pub fn on_location_bar_change(&mut self, is_new_tab: bool) {
        self.tab.record_location_bar_change(is_new_tab);
    }
    pub fn on_app_menu_new_tab(&mut self) {
        self.tab.record_app_menu_new_tab();
    }
    pub fn on_menu_shown(&mut self) {
        self.menu.record_menu_shown();
    }
    pub fn on_menu_dismiss(&mut self) {
        self.menu.record_menu_dismiss();
    }
    pub fn on_menu_group_action(&mut self, group: MenuGroup) {
        self.menu.record_menu_group_action(group);
    }
    pub fn on_ntp_search_usage(&mut self, prepopulate_id: i64) {
        self.new_tab.report_ntp_search_usage(prepopulate_id);
    }
    pub fn on_privacy_hub_view(&mut self) {
        self.privacy_hub.record_view();
    }
    pub fn on_split_view_usage(&mut self) {
        self.split_view.report_split_view_usage();
    }
    pub fn on_dapp_visit(&self) {
        self.web3.record_dapp_visit();
    }
    pub fn on_language_changed(&self) {
        self.language.record_language_metric();
    }
    pub fn on_personal_data_changed(&self, state: AutofillDataState) {
        *self.autofill_state.borrow_mut() = state;
        self.autofill.on_personal_data_changed();
    }
    pub fn on_image_metadata_stripped(&self, client: StrippingClient) {
        self.image_stripper.record_fbmd(client);
    }

    pub fn on_profile_count(&mut self, count: usize) {
        self.general_usage.report_profile_count(count);
        self.general_usage.update();
    }
    pub fn on_page_loaded(&mut self, is_reload: bool, is_otr: bool) {
        self.page.increment_pages_loaded_count(is_reload, is_otr);
    }
    pub fn on_omnibox_query(&mut self) {
        self.page.record_omnibox_query();
    }
    pub fn on_https_event(&mut self, upgrade_failed: bool) {
        self.page.on_https_navigation_event(if upgrade_failed {
            HttpsEvent::UpgradeFailed
        } else {
            HttpsEvent::Other
        });
    }
    pub fn on_interstitial_decision(&mut self, proceed: bool) {
        self.page.on_interstitial_decision_event(if proceed {
            InterstitialDecision::Proceed
        } else {
            InterstitialDecision::Other
        });
    }
    pub fn report_page_metrics(&mut self) {
        self.page.report_all_metrics();
    }
    pub fn on_quick_search(&mut self, is_leo: bool, keyword: &str) {
        self.quick_search.record_quick_search(is_leo, keyword);
    }
    pub fn browser_in_use(&self) -> bool {
        self.uptime.is_in_use()
    }
    pub fn set_browser_in_use(&self, in_use: bool) {
        self.uptime.set_in_use(in_use);
    }
    pub fn used_time_this_week_micros(&self) -> i64 {
        self.uptime.get_used_time_in_week().in_microseconds()
    }
    /// تنقّل إطار: قرار حقن وكيل Web3 من المراقب
    /// المترجم؛ تنفيذ V8 عند المضيف (حد صريح).
    pub fn on_frame_navigation(&mut self, url: &str, web3_enabled: bool) -> bool {
        self.web3_enabled.set(web3_enabled);
        self.web3_observer.did_start_navigation(Gurl::new(url));
        self.web3_observer.did_clear_window_object()
    }
    pub fn on_web3_called(&mut self) {
        self.web3_observer.on_web3_called();
    }

    /// العينات المسجلة محليًا (اسم histogram ← عينات).
    pub fn recorded_samples(&self) -> BTreeMap<String, Vec<i32>> {
        self.recorder.borrow().samples.clone()
    }
}

thread_local! {
    /// خدمة مقاييس البروفايل على خيط الواجهة (وحدات
    /// misc_metrics مبنية على Rc كما حدودها المترجمة،
    /// فلا تعيش داخل حالة Send عامة).
    static SERVICE: RefCell<ProfileMiscMetrics> =
        RefCell::new(ProfileMiscMetrics::new());
}

/// حدث قائمة ظهرت من المضيف/LinkedCrates.
pub fn record_menu_shown() {
    SERVICE.with(|s| s.borrow_mut().on_menu_shown());
}
/// حدث تبويب جديد (من قائمة التطبيق أو شريط العنوان).
pub fn record_new_tab(from_app_menu: bool) {
    SERVICE.with(|s| {
        let mut s = s.borrow_mut();
        if from_app_menu {
            s.on_app_menu_new_tab();
        }
        s.on_location_bar_change(true);
    });
}
/// العينات المسجلة محليًا حتى الآن.
pub fn recorded_samples() -> BTreeMap<String, Vec<i32>> {
    SERVICE.with(|s| s.borrow().recorded_samples())
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileMiscMetrics;

/// وصول لخدمة خيط الواجهة (للحفظ الدائم وأحداث المضيف).
pub fn with_service<R>(f: impl FnOnce(&mut ProfileMiscMetrics) -> R) -> R {
    SERVICE.with(|s| f(&mut s.borrow_mut()))
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

fn misc_dict_to_json(dict: &onyx_rust_misc_metrics::bounds::DictValue) -> serde_json::Value {
    use onyx_rust_misc_metrics::bounds::Value as MiscValue;
    serde_json::Value::Object(
        dict.iter()
            .take(4096)
            .map(|(key, value)| {
                let converted = match value {
                    MiscValue::Int(v) => serde_json::json!(v),
                    MiscValue::Bool(v) => serde_json::json!(v),
                    MiscValue::Double(v) if v.is_finite() => serde_json::json!(v),
                    MiscValue::Double(_) => serde_json::Value::Null,
                    MiscValue::Dict(inner) => misc_dict_to_json(inner),
                };
                (key.clone(), converted)
            })
            .collect(),
    )
}

fn misc_dict_from_json(
    value: &serde_json::Value,
    depth: usize,
) -> Option<onyx_rust_misc_metrics::bounds::DictValue> {
    use onyx_rust_misc_metrics::bounds::{DictValue, Value as MiscValue};
    if depth > 32 {
        return None;
    }
    let map = value.as_object()?;
    let mut dict = DictValue::new();
    for (key, item) in map.iter().take(4096) {
        let converted = match item {
            serde_json::Value::Bool(v) => MiscValue::Bool(*v),
            serde_json::Value::Number(number) => {
                if let Some(int) = number.as_i64().and_then(|v| i32::try_from(v).ok()) {
                    MiscValue::Int(int)
                } else if let Some(double) = number.as_f64().filter(|v| v.is_finite()) {
                    MiscValue::Double(double)
                } else {
                    continue;
                }
            }
            serde_json::Value::Object(_) => match misc_dict_from_json(item, depth + 1) {
                Some(inner) => MiscValue::Dict(inner),
                None => continue,
            },
            // نوع القاموس هنا لا يحمل نصوصًا/قوائم.
            _ => continue,
        };
        dict.set(key, converted);
    }
    Some(dict)
}

fn misc_export_prefs(service: &TestingPrefService) -> serde_json::Value {
    use onyx_rust_misc_metrics::bounds::PrefService as _;
    let mut registered: BTreeMap<&str, &'static str> = BTreeMap::new();
    for (name, kind) in &service.registrations {
        registered.entry(name.as_str()).or_insert(kind);
    }
    let mut out = serde_json::Map::new();
    for (name, kind) in registered {
        if !service.has_pref_path(name) {
            continue;
        }
        // prefs القوائم نوعها حدّي بلا محتوى
        // (`PrefValue::List` وحدة) فلا تُدّعى.
        let value = match kind {
            "boolean" => serde_json::json!({
                "kind": kind, "value": service.get_boolean(name),
            }),
            "string" => serde_json::json!({
                "kind": kind, "value": service.get_string(name),
            }),
            "time" => serde_json::json!({
                "kind": kind,
                "value": service.get_time(name).in_microseconds_since_unix_epoch(),
            }),
            "time_delta" => serde_json::json!({
                "kind": kind,
                "value": service.get_time_delta(name).in_microseconds(),
            }),
            "dictionary" => serde_json::json!({
                "kind": kind, "value": misc_dict_to_json(&service.get_dict(name)),
            }),
            _ => continue,
        };
        out.insert(name.to_string(), value);
    }
    serde_json::Value::Object(out)
}

fn misc_import_prefs(service: &mut TestingPrefService, value: &serde_json::Value) -> usize {
    use onyx_rust_misc_metrics::bounds::PrefService as _;
    let Some(map) = value.as_object() else {
        return 0;
    };
    let mut registered: BTreeMap<String, &'static str> = BTreeMap::new();
    for (name, kind) in &service.registrations {
        registered.entry(name.clone()).or_insert(kind);
    }
    let mut applied = 0;
    for (name, entry) in map.iter().take(4096) {
        let Some(kind) = registered.get(name) else {
            continue;
        };
        if entry.get("kind").and_then(serde_json::Value::as_str) != Some(kind) {
            continue;
        }
        let Some(raw) = entry.get("value") else {
            continue;
        };
        let done = match *kind {
            "boolean" => raw.as_bool().map(|v| service.set_boolean(name, v)),
            "string" => raw
                .as_str()
                .filter(|text| text.len() <= 65_536)
                .map(|v| service.set_string(name, v)),
            "time" => raw
                .as_i64()
                .map(|v| service.set_time(name, Time::from_micros_since_unix_epoch(v))),
            // لا بنّاء ميكروثانية مباشر في الحد؛ فرق
            // وقتين يعيد القيمة كاملة الدقة.
            "time_delta" => raw.as_i64().map(|v| {
                service.set_time_delta(name, Time::from_micros_since_unix_epoch(v) - Time::NULL)
            }),
            "dictionary" => misc_dict_from_json(raw, 0).map(|dict| service.set_dict(name, dict)),
            _ => None,
        };
        if done.is_some() {
            applied += 1;
        }
    }
    applied
}

impl crate::profile_store::PersistedProfileService for ProfileMiscMetrics {
    const SECTION: &'static str = "misc_metrics";

    fn export_persisted_state(&self) -> serde_json::Value {
        use onyx_rust_misc_metrics::bounds::PrefService as _;
        // prefs local-state المسجلة ذات قيم مستخدم
        // (bool/string/time/time_delta/dict)، وpref
        // لغات البروفايل، وعينات histograms المحلية،
        // وحالة autofill وWeb3. مخازن الفترات
        // (weekly/monthly) بلا واجهة تصدير/استعادة
        // لسلالها اليومية فتبقى ذاكرية، وprefs القوائم
        // نوعها بلا محتوى فلا تُدّعى.
        let profile = self.profile_prefs.borrow();
        let accept_languages = if profile.has_pref_path("intl.accept_languages") {
            serde_json::json!(profile.get_string("intl.accept_languages"))
        } else {
            serde_json::Value::Null
        };
        drop(profile);
        let autofill = self.autofill_state.borrow();
        serde_json::json!({
            "local_state_prefs":
                misc_export_prefs(&self.local_state_prefs.borrow()),
            "profile_prefs": misc_export_prefs(&self.profile_prefs.borrow()),
            "accept_languages": accept_languages,
            "histograms": self.recorder.borrow().samples.iter().take(1024)
                .map(|(name, samples)| {
                    (name.clone(), serde_json::json!(
                        samples.iter().take(4096).collect::<Vec<_>>()))
                }).collect::<serde_json::Map<_, _>>(),
            "autofill": {
                "loaded": autofill.loaded,
                "credit_cards_empty": autofill.credit_cards_empty,
            },
            "web3_enabled": self.web3_enabled.get(),
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_bool, state_object, state_str};
        use onyx_rust_misc_metrics::bounds::PrefService as _;
        let mut applied = 0;
        if let Some(prefs) = state.get("local_state_prefs") {
            applied += misc_import_prefs(&mut self.local_state_prefs.borrow_mut(), prefs);
        }
        if let Some(prefs) = state.get("profile_prefs") {
            applied += misc_import_prefs(&mut self.profile_prefs.borrow_mut(), prefs);
        }
        if let Some(languages) = state_str(state, "accept_languages") {
            if languages.len() <= 8192 {
                self.profile_prefs
                    .borrow_mut()
                    .set_string("intl.accept_languages", languages);
                applied += 1;
            }
        }
        if let Some(histograms) = state_object(state, "histograms") {
            let mut recorder = self.recorder.borrow_mut();
            for (name, samples) in histograms.iter().take(1024) {
                if name.len() > 512 {
                    continue;
                }
                if let Some(samples) = samples.as_array() {
                    recorder.samples.insert(
                        name.clone(),
                        samples
                            .iter()
                            .take(4096)
                            .filter_map(serde_json::Value::as_i64)
                            .filter_map(|v| i32::try_from(v).ok())
                            .collect(),
                    );
                    applied += 1;
                }
            }
        }
        if let Some(autofill) = state.get("autofill") {
            let mut target = self.autofill_state.borrow_mut();
            if let Some(value) = state_bool(autofill, "loaded") {
                target.loaded = value;
                applied += 1;
            }
            if let Some(value) = state_bool(autofill, "credit_cards_empty") {
                target.credit_cards_empty = value;
                applied += 1;
            }
        }
        if let Some(enabled) = state_bool(state, "web3_enabled") {
            self.web3_enabled.set(enabled);
            applied += 1;
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_reach_translated_metric_units() {
        let mut metrics = ProfileMiscMetrics::new();
        metrics.on_menu_shown();
        metrics.on_menu_group_action(MenuGroup::TabWindow);
        metrics.on_app_menu_new_tab();
        metrics.on_location_bar_change(true);
        metrics.on_dapp_visit();
        metrics.on_privacy_hub_view();
        metrics.on_split_view_usage();
        metrics.on_ntp_search_usage(1);
        metrics.on_image_metadata_stripped(StrippingClient::DownloadManager);
        // الوحدات اشتغلت بلا انهيار؛ التسجيل المحلي
        // يحتفظ بما أصدرته فعلًا (بعضها يجمّع أسبوعيًا
        // قبل الإصدار، فلا نفرض عينة لكل حدث).
        metrics.on_personal_data_changed(AutofillDataState {
            loaded: true,
            credit_cards_empty: false,
        });
        let samples = metrics.recorded_samples();
        assert_eq!(
            samples.get("Brave.Autofill.PaymentMethodPresent"),
            Some(&vec![1]),
            "autofill unit must emit through local recorder: {samples:?}"
        );
        let _ = metrics.fingerprint_input_metrics_enabled();
        metrics.on_profile_count(1);
        metrics.on_page_loaded(false, false);
        metrics.on_page_loaded(true, false);
        metrics.on_omnibox_query();
        metrics.on_https_event(true);
        metrics.on_interstitial_decision(true);
        metrics.report_page_metrics();
        metrics.on_quick_search(false, ":d");
        assert!(metrics.browser_in_use());
        metrics.set_browser_in_use(false);
        assert!(!metrics.browser_in_use());
        assert!(metrics.used_time_this_week_micros() >= 0);
        // Web3 مطفأ: لا حقن. مفعّل على https آمن
        // ظاهريًا لكن إطارنا الافتراضي غير آمن: لا حقن
        // أيضًا بلا انهيار.
        assert!(!metrics.on_frame_navigation("https://example.com/", false));
        assert!(!metrics.on_frame_navigation("https://example.com/", true));
    }
}
