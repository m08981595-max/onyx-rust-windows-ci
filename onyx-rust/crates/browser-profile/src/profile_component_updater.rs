//! ProfileComponentUpdater — طبقة browser/component_updater
//! وbrowser/updater عندنا: خدمة بروفايل تملك
//! `BraveComponentUpdaterDelegate` و
//! `LocalDataFilesService` و`BraveConfigurator` وقرارات
//! features/DAT/updater_p3a/Omaha Android المترجمة،
//! وتستدعيها من أحداث بدء/جاهزية مكوّن/تشغيل.
//!
//! حدود صريحة: لا اتصال بسيرفرات Brave أبدًا؛ روابط
//! go-updater المترجمة قرار تصنيف فقط ويُحجب تنفيذها
//! حتى يقوم مقابلنا، وروابط configurator فارغة حتى
//! تُضبط وجهة تحديثنا. التثبيت الفعلي لمكوّنات CRX
//! عند حد ربط Chromium/CEF غير القائم بعد؛ هنا
//! التسجيل والسياسات والجاهزية والملفات المحلية.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use onyx_rust_updater::base_value::{DictValue, Value};
use onyx_rust_updater::brave_component::{
    BraveComponentDelegate, ComponentObserver, GenerateIdFromHash, SequencedTaskRunner,
};
use onyx_rust_updater::brave_component_installer::{
    BraveComponentInstallerPolicy, ComponentInstallerPolicy, Version,
};
use onyx_rust_updater::brave_component_updater_delegate::{
    BraveComponentUpdaterDelegate, ComponentInstaller, ComponentUpdateService,
};
use onyx_rust_updater::brave_component_updater_features::{
    get_update_url_host, UPDATER_DEV_ENDPOINT, UPDATER_PROD_ENDPOINT,
    USE_DEV_UPDATER_URL_ENABLED_BY_DEFAULT, USE_GO_UPDATE_DEV_SWITCH,
};
use onyx_rust_updater::brave_configurator::{
    BraveConfigurator, Configurator, ConfiguratorFactories, ConfiguratorImpl, CrxCache,
    CrxDownloaderFactory, NetworkFetcherFactory, PatcherFactory, PersistedData,
    SharedUrlLoaderFactory, TimeDeltaSeconds, UnzipperFactory, UpdaterStateProvider,
    COMPONENT_UPDATE_INTERVAL_IN_SEC_SWITCH,
};
use onyx_rust_updater::brave_on_demand_updater::{
    BraveOnDemandUpdater, Callback, Error as OnDemandError, OnDemandUpdater, Priority,
};
use onyx_rust_updater::dat_file_util::{get_dat_file_as_string, read_dat_file_data};
use onyx_rust_updater::local_data_files::{
    local_data_files_service_factory, LocalDataFilesObserver, LocalDataFilesService,
    LOCAL_DATA_FILES_COMPONENT_NAME,
};
use onyx_rust_updater::omaha_android::{BraveUpdateStatusHelper, OmahaPrefStore};
use onyx_rust_updater::pref_service::{PrefRegistrySimple, PrefService};
use onyx_rust_updater::update_client::{
    ProtocolHandlerFactory, ProtocolParser, ProtocolRequest, ProtocolSerializer,
};
use onyx_rust_updater::updater_p3a::{
    register_local_state_prefs, report_launch as updater_report_launch, UpdateStatus,
    UPDATE_STATUS_HISTOGRAM_NAME,
};

/// مدخلات حد الربط لخدمة محدّث مكونات البروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileComponentUpdaterConfig {
    pub locale: String,
    pub user_data_dir: Option<PathBuf>,
    pub browser_version: String,
    pub os_long_name: String,
    pub device_form_factor: String,
    /// قيمة switch فترة فحص المكونات إن حضر.
    pub component_update_interval_switch_value: Option<String>,
    /// هل حضر switch رابط التطوير، وقيمة feature.
    pub has_use_go_update_dev_switch: bool,
    pub use_dev_updater_url_enabled: bool,
    /// تعطيل تحديث المكونات وswitch السماح كما الأصل.
    pub component_update_disabled: bool,
    pub allow_brave_component_update_switch: bool,
    pub is_connection_metered: bool,
}

impl Default for ProfileComponentUpdaterConfig {
    fn default() -> Self {
        Self {
            locale: "en-US".to_string(),
            user_data_dir: None,
            browser_version: env!("CARGO_PKG_VERSION").to_string(),
            os_long_name: std::env::consts::OS.to_string(),
            device_form_factor: "desktop".to_string(),
            component_update_interval_switch_value: None,
            has_use_go_update_dev_switch: false,
            use_dev_updater_url_enabled: USE_DEV_UPDATER_URL_ENABLED_BY_DEFAULT,
            component_update_disabled: false,
            allow_brave_component_update_switch: false,
            is_connection_metered: false,
        }
    }
}

/// لقطة configurator كما يقرأها عميل التحديث؛ الروابط
/// فارغة صراحة حتى تُضبط وجهة تحديثنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentUpdaterConfiguratorSnapshot {
    pub initial_delay: TimeDeltaSeconds,
    pub next_check_delay: TimeDeltaSeconds,
    pub on_demand_delay: TimeDeltaSeconds,
    pub update_delay: TimeDeltaSeconds,
    pub update_urls: Vec<String>,
    pub ping_urls: Vec<String>,
    pub prod_id: String,
    pub browser_version: String,
    pub channel: String,
    pub lang: String,
    pub os_long_name: String,
    pub device_form_factor: String,
    pub extra_request_params: Vec<(String, String)>,
    pub download_preference: String,
    pub enabled_background_downloader: bool,
    pub enabled_cup_signing: bool,
    pub is_per_user_install: bool,
    pub is_machine_externally_managed: Option<bool>,
    pub crx_cache: Rc<CrxCache>,
    pub is_connection_metered: bool,
    pub interval_switch: &'static str,
    pub serialized_protocol_request: String,
}

/// تصنيف رابط تحديث المكونات المترجم؛ التنفيذ محجوب
/// لأنه وجهة Brave، لا وجهتنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentUpdateEndpointDecision {
    /// القرار المترجم اختار رابط الإنتاج؛ محجوب.
    BraveProductionBlockedNeedsOwnService,
    /// القرار المترجم اختار رابط التطوير؛ محجوب.
    BraveDevelopmentBlockedNeedsOwnService,
}

/// عيّنة updater_p3a المحلية؛ لا إرسال UMA/P3A.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdaterLaunchReport {
    pub histogram_name: &'static str,
    pub status: Option<UpdateStatus>,
    pub sample_value: Option<i32>,
    pub max_value: i32,
}

#[derive(Default)]
struct LocalPrefs {
    strings: HashMap<String, String>,
    booleans: HashMap<String, bool>,
    times: HashMap<String, Option<i64>>,
}

impl PrefRegistrySimple for LocalPrefs {
    fn register_string_pref(&mut self, name: &str, default_value: &str) {
        self.strings
            .entry(name.to_string())
            .or_insert_with(|| default_value.to_string());
    }
    fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
        self.booleans
            .entry(name.to_string())
            .or_insert(default_value);
    }
    fn register_time_pref(&mut self, name: &str, default_value: Option<i64>) {
        self.times.entry(name.to_string()).or_insert(default_value);
    }
}

impl PrefService for LocalPrefs {
    fn get_string(&self, name: &str) -> String {
        self.strings.get(name).cloned().unwrap_or_default()
    }
    fn set_string(&mut self, name: &str, value: &str) {
        self.strings.insert(name.to_string(), value.to_string());
    }
    fn get_boolean(&self, name: &str) -> bool {
        self.booleans.get(name).copied().unwrap_or_default()
    }
    fn set_boolean(&mut self, name: &str, value: bool) {
        self.booleans.insert(name.to_string(), value);
    }
    fn get_time(&self, name: &str) -> Option<i64> {
        self.times.get(name).copied().flatten()
    }
    fn set_time(&mut self, name: &str, value: Option<i64>) {
        self.times.insert(name.to_string(), value);
    }
}

#[derive(Default)]
struct LocalComponentUpdateService {
    unregistered: Vec<String>,
    observers_added: usize,
    observers_removed: usize,
}

impl ComponentUpdateService for LocalComponentUpdateService {
    fn unregister_component(&mut self, component_id: &str) -> bool {
        self.unregistered.push(component_id.to_string());
        true
    }
    fn add_observer(&mut self, _observer: &dyn ComponentObserver) {
        self.observers_added += 1;
    }
    fn remove_observer(&mut self, _observer: &dyn ComponentObserver) {
        self.observers_removed += 1;
    }
}

struct LocalTaskRunner;
impl SequencedTaskRunner for LocalTaskRunner {}

#[derive(Default)]
struct RecordingOnDemandUpdater {
    calls: Mutex<Vec<String>>,
}

impl OnDemandUpdater for RecordingOnDemandUpdater {
    fn ensure_installed(&self, id: &str, callback: Callback) {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(format!("ensure_installed:{id}"));
        callback(OnDemandError::None);
    }
    fn on_demand_update(&self, id: &str, priority: Priority, callback: Callback) {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(format!(
                "on_demand_update:{id}:{}",
                priority == Priority::FOREGROUND
            ));
        callback(OnDemandError::None);
    }
    fn on_demand_update_ids(&self, ids: &[String], priority: Priority, callback: Callback) {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(format!(
                "on_demand_update_ids:{}:{}",
                ids.join(","),
                priority == Priority::FOREGROUND
            ));
        callback(OnDemandError::None);
    }
}

type PolicyRegistry = Rc<RefCell<Vec<BraveComponentInstallerPolicy>>>;
/// كولباكات تسجيل مؤجلة لما بعد فك استعارة delegate:
/// في الأصل C++ إعادة الدخول متزامنة مسموحة، وهنا
/// RefCell يمنعها، فتُرحَّل كما تُرحَّل مهمة على
/// SequencedTaskRunner وتُفرَّغ بعد اكتمال التسجيل.
type PendingRegisteredCallbacks = Rc<RefCell<Vec<Box<dyn FnOnce()>>>>;

struct LocalComponentInstaller {
    policy: BraveComponentInstallerPolicy,
    registry: PolicyRegistry,
    log: Rc<RefCell<Vec<String>>>,
    pending_registered: PendingRegisteredCallbacks,
}

impl ComponentInstaller for LocalComponentInstaller {
    fn register(
        &mut self,
        _component_updater: &mut dyn ComponentUpdateService,
        registered_callback: Box<dyn FnOnce()>,
    ) {
        self.log.borrow_mut().push(format!(
            "register:{}:{}",
            self.policy.get_name(),
            self.policy.get_relative_install_dir().display()
        ));
        // السياسة تبقى حية عندنا حتى حدث الجاهزية، كما
        // يبقيها ComponentInstaller في الأصل.
        let policy = std::mem::replace(
            &mut self.policy,
            BraveComponentInstallerPolicy::new(
                "",
                &[0; 32],
                Box::new(|_, _| {}),
                Rc::new(|_| String::new()),
            ),
        );
        self.registry.borrow_mut().push(policy);
        // لا استدعاء متزامن هنا: الكولباك يستدعي
        // delegate.ensure_installed وdelegate مستعار الآن.
        self.pending_registered
            .borrow_mut()
            .push(registered_callback);
    }
}

#[derive(Default)]
struct RecordingLocalDataObserver {
    ready: RefCell<Vec<(String, PathBuf, String)>>,
    destroyed: RefCell<usize>,
}

impl LocalDataFilesObserver for RecordingLocalDataObserver {
    fn on_component_ready(&self, component_id: &str, install_dir: &Path, manifest: &str) {
        self.ready.borrow_mut().push((
            component_id.to_string(),
            install_dir.to_path_buf(),
            manifest.to_string(),
        ));
    }
    fn on_local_data_files_service_destroyed(&self) {
        *self.destroyed.borrow_mut() += 1;
    }
}

struct MarkerNetworkFetcherFactory;
impl NetworkFetcherFactory for MarkerNetworkFetcherFactory {}
struct MarkerCrxDownloaderFactory;
impl CrxDownloaderFactory for MarkerCrxDownloaderFactory {}
struct MarkerUnzipperFactory;
impl UnzipperFactory for MarkerUnzipperFactory {}
struct MarkerPatcherFactory;
impl PatcherFactory for MarkerPatcherFactory {}
struct MarkerSharedUrlLoaderFactory;
impl SharedUrlLoaderFactory for MarkerSharedUrlLoaderFactory {}
struct MarkerPersistedData;
impl PersistedData for MarkerPersistedData {}
struct MarkerUpdaterStateProvider;
impl UpdaterStateProvider for MarkerUpdaterStateProvider {}

struct LocalProtocolParser;
impl ProtocolParser for LocalProtocolParser {}
struct LocalProtocolSerializer;
impl ProtocolSerializer for LocalProtocolSerializer {
    fn serialize(&self, _request: &ProtocolRequest) -> String {
        // حد ربط محلي: طلب فارغ بلا حقول بصمة؛
        // serializer الخصوصية المترجم يغلّفه.
        "{}".to_string()
    }
}
struct LocalProtocolHandlerFactory;
impl ProtocolHandlerFactory for LocalProtocolHandlerFactory {
    fn create_parser(&self) -> Box<dyn ProtocolParser> {
        Box::new(LocalProtocolParser)
    }
    fn create_serializer(&self) -> Box<dyn ProtocolSerializer> {
        Box::new(LocalProtocolSerializer)
    }
}

struct LocalConfiguratorImpl {
    browser_version: String,
    os_long_name: String,
    device_form_factor: String,
    is_connection_metered: bool,
}

impl ConfiguratorImpl for LocalConfiguratorImpl {
    fn initial_delay(&self) -> TimeDeltaSeconds {
        60
    }
    fn next_check_delay(&self) -> TimeDeltaSeconds {
        5 * 60 * 60
    }
    fn on_demand_delay(&self) -> TimeDeltaSeconds {
        0
    }
    fn update_delay(&self) -> TimeDeltaSeconds {
        60 * 60
    }
    fn update_url(&self) -> Vec<String> {
        // لا وجهة Brave؛ فارغ حتى مقابلنا.
        Vec::new()
    }
    fn ping_url(&self) -> Vec<String> {
        Vec::new()
    }
    fn get_browser_version(&self) -> Version {
        Version(self.browser_version.clone())
    }
    fn get_os_long_name(&self) -> String {
        self.os_long_name.clone()
    }
    fn get_device_form_factor(&self) -> String {
        self.device_form_factor.clone()
    }
    fn extra_request_params(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn get_protocol_handler_factory(&self) -> Rc<dyn ProtocolHandlerFactory> {
        Rc::new(LocalProtocolHandlerFactory)
    }
    fn get_updater_state_provider(&self) -> Rc<dyn UpdaterStateProvider> {
        Rc::new(MarkerUpdaterStateProvider)
    }
    fn is_connection_metered(&self) -> bool {
        self.is_connection_metered
    }
}

#[derive(Default)]
struct LocalOmahaPrefs {
    latest_version: Option<String>,
    market_url: Option<String>,
    applies: usize,
}

impl OmahaPrefStore for LocalOmahaPrefs {
    fn put_latest_version(&mut self, value: &str) {
        self.latest_version = Some(value.to_string());
    }
    fn put_market_url(&mut self, value: &str) {
        self.market_url = Some(value.to_string());
    }
    fn remove_latest_version(&mut self) {
        self.latest_version = None;
    }
    fn apply(&mut self) {
        self.applies += 1;
    }
}

/// توليد معرّف محلي عند حد الربط من بصمة المفتاح؛
/// خوارزمية Chromium ليست في اللقطة فلا تُدّعى.
fn local_generate_id_from_hash() -> GenerateIdFromHash {
    Rc::new(|hash| {
        let mut id = String::from("component-");
        for byte in &hash[..8] {
            id.push_str(&format!("{byte:02x}"));
        }
        id
    })
}

/// خدمة محدّث مكونات بروفايل واحد.
pub struct ProfileComponentUpdater {
    config: ProfileComponentUpdaterConfig,
    prefs: Rc<RefCell<LocalPrefs>>,
    component_service: Rc<RefCell<LocalComponentUpdateService>>,
    on_demand: Arc<BraveOnDemandUpdater>,
    on_demand_recording: Arc<RecordingOnDemandUpdater>,
    delegate: Rc<RefCell<BraveComponentUpdaterDelegate>>,
    local_data_files: Box<LocalDataFilesService<BraveComponentUpdaterDelegate>>,
    local_data_observer: Rc<RecordingLocalDataObserver>,
    configurator: BraveConfigurator,
    policies: PolicyRegistry,
    pending_registered: PendingRegisteredCallbacks,
    installer_log: Rc<RefCell<Vec<String>>>,
    omaha_prefs: LocalOmahaPrefs,
}

impl std::fmt::Debug for ProfileComponentUpdater {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileComponentUpdater")
            .field("locale", &self.config.locale)
            .field(
                "local_data_initialized",
                &self.local_data_files.is_initialized(),
            )
            .field("policies", &self.policies.borrow().len())
            .finish_non_exhaustive()
    }
}

impl Default for ProfileComponentUpdater {
    fn default() -> Self {
        Self::new(ProfileComponentUpdaterConfig::default())
    }
}

impl ProfileComponentUpdater {
    pub fn new(config: ProfileComponentUpdaterConfig) -> Self {
        let prefs = Rc::new(RefCell::new(LocalPrefs::default()));
        register_local_state_prefs(&mut *prefs.borrow_mut());
        let component_service = Rc::new(RefCell::new(LocalComponentUpdateService::default()));
        let on_demand = Arc::new(BraveOnDemandUpdater::new());
        let on_demand_recording = Arc::new(RecordingOnDemandUpdater::default());
        on_demand.register_on_demand_updater(
            config.component_update_disabled,
            Some(Arc::clone(&on_demand_recording) as Arc<dyn OnDemandUpdater>),
            config.allow_brave_component_update_switch,
        );
        let policies: PolicyRegistry = Rc::new(RefCell::new(Vec::new()));
        let installer_log = Rc::new(RefCell::new(Vec::new()));
        let pending_registered: PendingRegisteredCallbacks = Rc::new(RefCell::new(Vec::new()));
        let factory_policies = Rc::clone(&policies);
        let factory_log = Rc::clone(&installer_log);
        let factory_pending = Rc::clone(&pending_registered);
        let delegate = Rc::new(RefCell::new(BraveComponentUpdaterDelegate::new(
            Rc::clone(&component_service) as Rc<RefCell<dyn ComponentUpdateService>>,
            Rc::clone(&prefs) as Rc<RefCell<dyn PrefService>>,
            &config.locale,
            Rc::new(LocalTaskRunner),
            Arc::clone(&on_demand),
            Box::new(move |policy| {
                Box::new(LocalComponentInstaller {
                    policy,
                    registry: Rc::clone(&factory_policies),
                    log: Rc::clone(&factory_log),
                    pending_registered: Rc::clone(&factory_pending),
                }) as Box<dyn ComponentInstaller>
            }),
            local_generate_id_from_hash(),
        )));
        let local_data_files =
            local_data_files_service_factory(Rc::clone(&delegate), local_generate_id_from_hash());
        let configurator = BraveConfigurator::new(
            Box::new(LocalConfiguratorImpl {
                browser_version: config.browser_version.clone(),
                os_long_name: config.os_long_name.clone(),
                device_form_factor: config.device_form_factor.clone(),
                is_connection_metered: config.is_connection_metered,
            }),
            Rc::clone(&prefs) as Rc<RefCell<dyn PrefService>>,
            Rc::new(MarkerPersistedData),
            Rc::new(MarkerSharedUrlLoaderFactory),
            ConfiguratorFactories {
                network_fetcher_factory: Box::new(|_| Rc::new(MarkerNetworkFetcherFactory)),
                crx_downloader_factory: Box::new(|_| Rc::new(MarkerCrxDownloaderFactory)),
                unzipper_factory: Box::new(|| Rc::new(MarkerUnzipperFactory)),
                patcher_factory: Box::new(|| Rc::new(MarkerPatcherFactory)),
            },
            config.component_update_interval_switch_value.clone(),
            config.user_data_dir.clone(),
        );
        Self {
            config,
            prefs,
            component_service,
            on_demand,
            on_demand_recording,
            delegate,
            local_data_files,
            local_data_observer: Rc::new(RecordingLocalDataObserver::default()),
            configurator,
            policies,
            pending_registered,
            installer_log,
            omaha_prefs: LocalOmahaPrefs::default(),
        }
    }

    /// بدء خدمة ملفات البيانات المحلية كما
    /// `LocalDataFilesService::Start` (تسجيل مرة واحدة).
    pub fn start_local_data_files(&mut self) -> bool {
        let observer = Rc::clone(&self.local_data_observer) as Rc<dyn LocalDataFilesObserver>;
        self.local_data_files.add_observer(&observer);
        let started = self.local_data_files.start();
        // تفريغ كولباكات التسجيل المؤجلة بعد فك كل
        // الاستعارات: كل كولباك يستدعي ensure_installed
        // عبر delegate كما في OnComponentRegistered.
        let pending: Vec<Box<dyn FnOnce()>> =
            std::mem::take(&mut *self.pending_registered.borrow_mut());
        for callback in pending {
            callback();
        }
        started
    }

    pub fn local_data_files_initialized(&self) -> bool {
        self.local_data_files.is_initialized()
    }

    pub fn local_data_component_name(&self) -> &'static str {
        LOCAL_DATA_FILES_COMPONENT_NAME
    }

    pub fn installer_log(&self) -> Vec<String> {
        self.installer_log.borrow().clone()
    }

    pub fn on_demand_calls(&self) -> Vec<String> {
        self.on_demand_recording
            .calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn component_update_disabled(&self) -> bool {
        self.on_demand.is_component_update_disabled()
    }

    /// حدث جاهزية مكوّن من حد الربط: يمر بسياسة
    /// المثبّت المترجمة إلى مراقبي LocalDataFiles.
    pub fn on_component_ready(
        &mut self,
        component_name: &str,
        version: &str,
        install_dir: &Path,
    ) -> bool {
        let mut policies = self.policies.borrow_mut();
        let Some(policy) = policies
            .iter_mut()
            .find(|policy| policy.get_name() == component_name)
        else {
            return false;
        };
        let mut manifest = DictValue::new();
        manifest.set("name", Value::String(component_name.to_string()));
        manifest.set("version", Value::String(version.to_string()));
        policy.component_ready(&Version(version.to_string()), install_dir, manifest);
        true
    }

    pub fn local_data_ready_events(&self) -> Vec<(String, PathBuf, String)> {
        self.local_data_observer.ready.borrow().clone()
    }

    /// إلغاء تسجيل مكوّن ومراقبيه عبر delegate.
    pub fn unregister_component(&mut self, component_id: &str) -> bool {
        let removed = self.delegate.borrow_mut().unregister(component_id);
        let observer = Rc::clone(&self.local_data_observer) as Rc<dyn LocalDataFilesObserver>;
        self.local_data_files.remove_observer(&observer);
        removed
    }

    pub fn unregistered_components(&self) -> Vec<String> {
        self.component_service.borrow().unregistered.clone()
    }

    /// قراءة ملف DAT من مجلد تثبيت مكوّن محلي.
    pub fn read_local_data_file(&self, install_dir: &Path, file_name: &str) -> (Vec<u8>, String) {
        let path = install_dir.join(file_name);
        (read_dat_file_data(&path), get_dat_file_as_string(&path))
    }

    /// قرار رابط تحديث المكونات المترجم، محجوب التنفيذ.
    pub fn component_update_endpoint_decision(&self) -> ComponentUpdateEndpointDecision {
        debug_assert_eq!(USE_GO_UPDATE_DEV_SWITCH, "use-dev-goupdater-url");
        let host = get_update_url_host(
            self.config.has_use_go_update_dev_switch,
            self.config.use_dev_updater_url_enabled,
        );
        if host == UPDATER_DEV_ENDPOINT {
            ComponentUpdateEndpointDecision::BraveDevelopmentBlockedNeedsOwnService
        } else {
            debug_assert_eq!(host, UPDATER_PROD_ENDPOINT);
            ComponentUpdateEndpointDecision::BraveProductionBlockedNeedsOwnService
        }
    }

    /// لقطة configurator مع إنشاء المصانع الكسولة
    /// ومصنع البروتوكول الحافظ للخصوصية.
    pub fn configurator_snapshot(&mut self) -> ComponentUpdaterConfiguratorSnapshot {
        let _network = self.configurator.get_network_fetcher_factory();
        let _crx = self.configurator.get_crx_downloader_factory();
        let _unzip = self.configurator.get_unzipper_factory();
        let _patch = self.configurator.get_patcher_factory();
        let _persisted = self.configurator.get_persisted_data();
        let _state = self.configurator.get_updater_state_provider();
        let _prefs = self.configurator.get_pref_service();
        let protocol_factory = self.configurator.get_protocol_handler_factory();
        let _parser = protocol_factory.create_parser();
        let serialized = protocol_factory
            .create_serializer()
            .serialize(&ProtocolRequest);
        ComponentUpdaterConfiguratorSnapshot {
            initial_delay: self.configurator.initial_delay(),
            next_check_delay: self.configurator.next_check_delay(),
            on_demand_delay: self.configurator.on_demand_delay(),
            update_delay: self.configurator.update_delay(),
            update_urls: self.configurator.update_url(),
            ping_urls: self.configurator.ping_url(),
            prod_id: self.configurator.get_prod_id(),
            browser_version: self.configurator.get_browser_version().0,
            channel: self.configurator.get_channel(),
            lang: self.configurator.get_lang(),
            os_long_name: self.configurator.get_os_long_name(),
            device_form_factor: self.configurator.get_device_form_factor(),
            extra_request_params: self.configurator.extra_request_params(),
            download_preference: self.configurator.get_download_preference(),
            enabled_background_downloader: self.configurator.enabled_background_downloader(),
            enabled_cup_signing: self.configurator.enabled_cup_signing(),
            is_per_user_install: self.configurator.is_per_user_install(),
            is_machine_externally_managed: self.configurator.is_machine_externally_managed(),
            crx_cache: self.configurator.get_crx_cache(),
            is_connection_metered: self.configurator.is_connection_metered(),
            interval_switch: COMPONENT_UPDATE_INTERVAL_IN_SEC_SWITCH,
            serialized_protocol_request: serialized,
        }
    }

    /// `ReportLaunch` عند تشغيل المتصفح؛ العيّنة
    /// محلية فقط.
    pub fn report_launch(
        &mut self,
        current_version: &str,
        is_using_omaha4: bool,
        now_seconds: i64,
    ) -> UpdaterLaunchReport {
        let status = updater_report_launch(
            current_version,
            is_using_omaha4,
            &mut *self.prefs.borrow_mut(),
            now_seconds,
        );
        UpdaterLaunchReport {
            histogram_name: UPDATE_STATUS_HISTOGRAM_NAME,
            status,
            sample_value: status.map(UpdateStatus::sample_value),
            max_value: UpdateStatus::MAX_VALUE.sample_value(),
        }
    }

    /// حالة تحديث Android/Omaha في prefs محلية؛
    /// لا Play Store ولا Omaha فعلي هنا.
    pub fn set_android_latest_version(&mut self, version_code: i32, package_name: &str) {
        BraveUpdateStatusHelper::set_latest_version_code(
            version_code,
            package_name,
            &mut self.omaha_prefs,
        );
    }

    pub fn clear_android_latest_version(&mut self) {
        BraveUpdateStatusHelper::clear_latest_version(&mut self.omaha_prefs);
    }

    pub fn android_update_state(&self) -> (Option<String>, Option<String>, usize) {
        (
            self.omaha_prefs.latest_version.clone(),
            self.omaha_prefs.market_url.clone(),
            self.omaha_prefs.applies,
        )
    }
}

thread_local! {
    /// خدمة خيط الواجهة: حدود updater المترجمة Rc
    /// (delegate/observer) كما profile_p3a، فلا تدخل
    /// LinkedCrates العالمي Sync.
    static SERVICE: RefCell<ProfileComponentUpdater> =
        RefCell::new(ProfileComponentUpdater::default());
}

/// وصول خدمة محدّث مكونات خيط الواجهة.
pub fn with_service<R>(f: impl FnOnce(&mut ProfileComponentUpdater) -> R) -> R {
    SERVICE.with(|service| f(&mut service.borrow_mut()))
}

pub fn start_local_data_files() -> bool {
    with_service(|service| service.start_local_data_files())
}

pub fn report_launch(
    current_version: &str,
    is_using_omaha4: bool,
    now_seconds: i64,
) -> UpdaterLaunchReport {
    with_service(|service| service.report_launch(current_version, is_using_omaha4, now_seconds))
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileComponentUpdater;

// ------------------------------------------- حفظ دائم (موجة 9-B)

impl crate::profile_store::PersistedProfileService for ProfileComponentUpdater {
    const SECTION: &'static str = "component_updater";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs المكوّنات (نصوص/منطقيات/أوقات) وحالة
        // Omaha المحلية وسجل المثبّت وإلغاءات التسجيل.
        // لا وجهات تحديث Brave ولا جلب هنا أصلًا؛
        // configurator مشتق من إعداد المضيف.
        let prefs = self.prefs.borrow();
        serde_json::json!({
            "pref_strings": prefs.strings,
            "pref_booleans": prefs.booleans,
            "pref_times": prefs.times,
            "omaha_latest_version": self.omaha_prefs.latest_version,
            "omaha_market_url": self.omaha_prefs.market_url,
            "omaha_applies": self.omaha_prefs.applies,
            "installer_log": self.installer_log.borrow().clone(),
            "unregistered_components":
                self.component_service.borrow().unregistered.clone(),
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_array, state_object, state_str, state_u64};
        let mut applied = 0;
        {
            let mut prefs = self.prefs.borrow_mut();
            if let Some(strings) = state_object(state, "pref_strings") {
                for (name, value) in strings.iter().take(4096) {
                    if let Some(value) = value.as_str().filter(|v| v.len() <= 8192) {
                        prefs.strings.insert(name.clone(), value.to_string());
                        applied += 1;
                    }
                }
            }
            if let Some(booleans) = state_object(state, "pref_booleans") {
                for (name, value) in booleans.iter().take(4096) {
                    if let Some(value) = value.as_bool() {
                        prefs.booleans.insert(name.clone(), value);
                        applied += 1;
                    }
                }
            }
            if let Some(times) = state_object(state, "pref_times") {
                for (name, value) in times.iter().take(4096) {
                    prefs.times.insert(name.clone(), value.as_i64());
                    applied += 1;
                }
            }
        }
        if state.get("omaha_latest_version").is_some() {
            self.omaha_prefs.latest_version =
                state_str(state, "omaha_latest_version").map(str::to_string);
            applied += 1;
        }
        if state.get("omaha_market_url").is_some() {
            self.omaha_prefs.market_url = state_str(state, "omaha_market_url").map(str::to_string);
            applied += 1;
        }
        if let Some(applies) = state_u64(state, "omaha_applies") {
            if let Ok(applies) = usize::try_from(applies) {
                self.omaha_prefs.applies = applies;
                applied += 1;
            }
        }
        if let Some(log) = state_array(state, "installer_log") {
            *self.installer_log.borrow_mut() = log
                .iter()
                .take(100_000)
                .filter_map(|entry| entry.as_str().map(str::to_string))
                .collect();
            applied += 1;
        }
        if let Some(unregistered) = state_array(state, "unregistered_components") {
            self.component_service.borrow_mut().unregistered = unregistered
                .iter()
                .take(100_000)
                .filter_map(|entry| entry.as_str().map(str::to_string))
                .collect();
            applied += 1;
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onyx_rust_updater::brave_on_demand_updater::Priority;
    use onyx_rust_updater::mock_on_demand_updater::{MockCall, MockOnDemandUpdater};

    #[test]
    fn local_data_service_registers_and_ready_flows_to_observer() {
        let mut service = ProfileComponentUpdater::new(ProfileComponentUpdaterConfig {
            user_data_dir: Some(PathBuf::from("/profile")),
            component_update_interval_switch_value: Some("123".into()),
            ..Default::default()
        });
        assert!(service.start_local_data_files());
        assert!(service.local_data_files_initialized());
        assert_eq!(
            service.local_data_component_name(),
            "Brave Local Data Updater"
        );
        assert_eq!(service.installer_log().len(), 1);
        assert_eq!(service.on_demand_calls().len(), 1);
        assert!(service.on_component_ready(
            LOCAL_DATA_FILES_COMPONENT_NAME,
            "1.0",
            Path::new("/install")
        ));
        let events = service.local_data_ready_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].1, PathBuf::from("/install"));
        assert!(events[0].2.contains("Brave Local Data Updater"));

        let snapshot = service.configurator_snapshot();
        assert_eq!(snapshot.next_check_delay, 123);
        assert!(snapshot.update_urls.is_empty());
        assert_eq!(snapshot.prod_id, "BraveComponentUpdater");
        assert_eq!(
            snapshot.crx_cache.path,
            Some(PathBuf::from("/profile/component_crx_cache"))
        );
        assert_eq!(
            service.component_update_endpoint_decision(),
            ComponentUpdateEndpointDecision::BraveProductionBlockedNeedsOwnService
        );
    }

    #[test]
    fn launch_report_dat_and_android_state_are_local() {
        let mut service = ProfileComponentUpdater::default();
        assert_eq!(service.report_launch("1.0", false, 0).status, None);
        let updated = service.report_launch("1.1", false, 86_400);
        assert_eq!(updated.status, Some(UpdateStatus::UpdatedWithLegacy));
        assert_eq!(updated.sample_value, Some(2));

        let dir = std::env::temp_dir().join(format!("onyx-profile-updater-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("data.dat"), b"dat").unwrap();
        assert_eq!(
            service.read_local_data_file(&dir, "data.dat"),
            (b"dat".to_vec(), "dat".to_string())
        );
        let _ = std::fs::remove_dir_all(&dir);

        service.set_android_latest_version(42, "com.example.browser");
        assert_eq!(
            service.android_update_state(),
            (
                Some("0.0.0.42".into()),
                Some("market://details?id=com.example.browser".into()),
                1
            )
        );
        service.clear_android_latest_version();
        assert_eq!(service.android_update_state().0, None);
    }

    #[test]
    fn mock_on_demand_updater_is_test_support_only() {
        // مقابل testonly في Brave: مستهلك اختبار فقط،
        // لا مسار إنتاج. المفرد العام يُستعاد عند drop.
        let mock = MockOnDemandUpdater::new(false);
        BraveOnDemandUpdater::get_instance().ensure_installed(
            "component-id",
            onyx_rust_updater::brave_on_demand_updater::do_nothing_callback(),
        );
        BraveOnDemandUpdater::get_instance().on_demand_update(
            "component-id",
            Priority::FOREGROUND,
            onyx_rust_updater::brave_on_demand_updater::do_nothing_callback(),
        );
        assert_eq!(
            mock.calls(),
            vec![
                MockCall::EnsureInstalled("component-id".into()),
                MockCall::OnDemandUpdate("component-id".into(), Priority::FOREGROUND),
            ]
        );
    }
}
