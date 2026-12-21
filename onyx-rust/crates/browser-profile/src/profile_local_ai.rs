//! ProfileLocalAi — طبقة المتصفح التي تملك مكوّن
//! local_ai في البروفايل/الحالة المحلية وتغذّيه
//! بأحداث حقيقية (بدء، قلب المفتاح الرئيسي، تفعيل
//! تضمينات التاريخ أو نموذج كلام، جاهزية مكوّن محلي،
//! رد عامل الكلام). قبل هذه الموجة كانت جزر الإنتاج
//! الأربع `buildflags` و`local_models_updater` و
//! `no_network_connection_allowlist_throttle` و
//! `on_device_speech_models_component_installer`
//! مترجمة بلا مستدعٍ تشغيلي في shell (خريطة Graphify
//! 2026-12-21).
//!
//! حدود صريحة (local-only): لا خدمة تحديث مكوّنات
//! Brave ولا تنزيل نماذج ولا وجهاتها ولا مفاتيحها في
//! هذا الملف إطلاقًا — هاشات مفاتيح المكونات المترجمة
//! لا تُقرأ هنا، ومعرفات مكونات Brave التي تحملها
//! أفعال المسجّلات تُسقَط عند تفسيرها ولا تخرج
//! للمنادي. المسجّلات تُبدَأ بلا
//! `ComponentUpdateService` (`cus_present = false`)
//! لأن مقابلنا لم يقم؛ فقراراتها المحلية (مسح pref
//! النموذج المفعّل، مسح مجلد التثبيت المنشور، جواب
//! طلبات التثبيت بالفشل) تُنفَّذ فعلًا، وأي تسجيل/
//! تنزيل/إلغاء تثبيت ملفات يرجع
//! [`LocalAiGate::NeedsOwnService`] صراحة بلا نجاح
//! مدّعى وبلا حذف ملفات مستخدم. ما يصل محليًا أصلًا
//! (مجلد نموذج على القرص يبلّغه المضيف) يمر بسياستي
//! المثبّت المترجمتين ويُنشر في حالتي المحدّث
//! والكلام ومراقبيهما. الـprefs في ذاكرة الجلسة؛
//! تصديرها واستيرادها حد الحفظ الدائم عند الأب. هذا
//! توصيل قرارات وحالة، لا ادعاء توأم: عامل الكلام
//! ORT-Web ونقل mojo وخدمة تحديث المكونات عيوب باقية.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use onyx_rust_local_ai::buildflags::enable_local_ai;
use onyx_rust_local_ai::features::{
    BRAVE_ON_DEVICE_SPEECH_MULTILINGUAL_ENABLED_BY_DEFAULT,
    BRAVE_ON_DEVICE_SPEECH_RECOGNITION_ENABLED_BY_DEFAULT,
};
use onyx_rust_local_ai::local_models_updater::{
    manage_local_models_component_registration, set_history_embeddings_enabled_for_profile,
    shutdown_local_models_component_registration, LocalModelsComponentInstallerPolicy,
    LocalModelsComponentRegistrar, LocalModelsRegistrarAction, LocalModelsUpdaterState,
    LocalModelsUpdaterStateObserver,
};
use onyx_rust_local_ai::no_network_connection_allowlist_throttle::{
    NoNetworkConnectionAllowlistThrottle, WebRtcBehavior,
};
use onyx_rust_local_ai::on_device_speech_models_component_installer::{
    clear_enabled_model_pref, manage_on_device_speech_models_component_registration,
    maybe_register_on_device_speech_models_component,
    shutdown_on_device_speech_models_component_registration, speech_registrar_inputs,
    OnDeviceSpeechModelsComponentInstallerPolicy, OnDeviceSpeechModelsComponentRegistrar,
    SpeechRegistrarAction,
};
use onyx_rust_local_ai::on_device_speech_models_state::{
    Observer as SpeechModelsObserver, OnDeviceSpeechModelsState,
};
use onyx_rust_local_ai::on_device_speech_recognition::OnDeviceSpeechModel;
use onyx_rust_local_ai::pref_names::{
    self, migrate_obsolete_local_state_prefs, register_local_state_prefs,
    register_local_state_prefs_for_migration, register_profile_prefs, PrefRegistrySimple,
    PrefService, PrefValue,
};
use onyx_rust_local_ai::update_client::InstallError;
use onyx_rust_local_ai::utils::{
    can_offer_on_device_speech, enable_on_device_speech_model, get_enabled_on_device_speech_model,
};

/// مدخلات حد الربط لخدمة الذكاء المحلي: مدخلا بناء
/// `buildflags` وقيم الـfeatures الحالية عند المضيف
/// (`FeatureList` ربط Chromium؛ الافتراضيات المترجمة
/// مطفأة فلا تُخترع قيم حية هنا) واسم أساس البروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileLocalAiConfig {
    /// `is_android` في `buildflags.gni`.
    pub is_android: bool,
    /// `is_brave_origin_branded` في `buildflags.gni`.
    pub is_brave_origin_branded: bool,
    /// `kBraveOnDeviceSpeechRecognition` الحالية.
    pub speech_recognition_enabled: bool,
    /// `kBraveOnDeviceSpeechMultilingual` الحالية.
    pub speech_multilingual_enabled: bool,
    /// `history_embeddings::kHistoryEmbeddings` الحالية.
    pub history_embeddings_enabled: bool,
    /// `network::features::kConnectionAllowlists` الحالية.
    pub connection_allowlists_enabled: bool,
    /// اسم أساس البروفايل في قائمة البروفايلات المفعّلة.
    pub profile_name: String,
}

impl Default for ProfileLocalAiConfig {
    fn default() -> Self {
        Self {
            is_android: cfg!(target_os = "android"),
            is_brave_origin_branded: false,
            speech_recognition_enabled: BRAVE_ON_DEVICE_SPEECH_RECOGNITION_ENABLED_BY_DEFAULT,
            speech_multilingual_enabled: BRAVE_ON_DEVICE_SPEECH_MULTILINGUAL_ENABLED_BY_DEFAULT,
            history_embeddings_enabled: false,
            connection_allowlists_enabled: false,
            profile_name: "Default".to_string(),
        }
    }
}

/// نموذج كلام عند حد المضيف، بلا قيم mojom الخام.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeechModel {
    English,
    Multilingual,
}

impl SpeechModel {
    fn island(self) -> OnDeviceSpeechModel {
        match self {
            SpeechModel::English => OnDeviceSpeechModel::K_ENGLISH,
            SpeechModel::Multilingual => OnDeviceSpeechModel::K_MULTILINGUAL,
        }
    }
    fn from_island(model: OnDeviceSpeechModel) -> Option<Self> {
        match model {
            OnDeviceSpeechModel::K_ENGLISH => Some(SpeechModel::English),
            OnDeviceSpeechModel::K_MULTILINGUAL => Some(SpeechModel::Multilingual),
            _ => None,
        }
    }
}

/// بوابة فعل/حدث: اكتمل محليًا، أو حُجب وسببه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalAiGate {
    /// اكتمل محليًا بالكامل.
    LocalOnly,
    /// اشتقاق `enable_local_ai` أطفأ المكوّن في هذا
    /// البناء؛ المسجّلات لا تُبدَأ أصلًا.
    BuildDisabled,
    /// بعد الإيقاف وقبل بدء جديد.
    Stopped,
    /// القرار مرّ بالمسجّلات والتنفيذ (تسجيل/تنزيل/
    /// إلغاء تثبيت ملفات) يحتاج خدمة مكونات عندنا؛
    /// لا اتصال بـBrave أبدًا.
    NeedsOwnService,
}

/// فعل مسجّل مترجم عند حد المضيف، بلا معرفات مكونات
/// Brave وبلا هاشات مفاتيح.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalAiAction {
    RegisterLocalModelsComponent,
    EnsureLocalModelsInstalled,
    UnregisterLocalModelsComponent,
    ClearLocalModelsInstallDir,
    UninstallLocalModelsComponent,
    RegisterSpeechModel(SpeechModel),
    EnsureSpeechModelInstalled,
    ObserveSpeechComponentUpdateService(SpeechModel),
    StopObservingSpeechComponentUpdateService(SpeechModel),
    UnregisterSpeechModel(SpeechModel),
    CancelSpeechModelUpdate,
    ClearSpeechInstallDir(SpeechModel),
    UninstallSpeechModel(SpeechModel),
    ClearEnabledSpeechModelPref,
    AnswerSpeechInstallRequest {
        model: SpeechModel,
        answered: usize,
        success: bool,
    },
}

/// فعل واحد وبوابته بعد تفسيره عند المضيف.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalAiActionOutcome {
    pub action: LocalAiAction,
    pub gate: LocalAiGate,
}

/// نتيجة حدث: بوابة إجمالية وأفعال المسجّلات
/// المفسرة بترتيبها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileLocalAiOutcome {
    pub gate: LocalAiGate,
    pub actions: Vec<LocalAiActionOutcome>,
}

impl ProfileLocalAiOutcome {
    fn gated(gate: LocalAiGate) -> Self {
        Self {
            gate,
            actions: Vec::new(),
        }
    }
    fn from_actions(actions: Vec<LocalAiActionOutcome>) -> Self {
        let gate = if actions
            .iter()
            .any(|outcome| outcome.gate == LocalAiGate::NeedsOwnService)
        {
            LocalAiGate::NeedsOwnService
        } else {
            LocalAiGate::LocalOnly
        };
        Self { gate, actions }
    }
}

/// نتيجة جاهزية مكوّن محلي أبلغها المضيف.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentReadyOutcome {
    pub gate: LocalAiGate,
    /// تحقق سياسة المثبّت المترجمة من مجلد التثبيت.
    pub verified: bool,
    /// نُشر المجلد في الحالة (قرار السياسة والـprefs).
    pub published: bool,
}

/// نتيجة معالجة رد عامل الكلام بالـthrottle المترجم.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkerResponseOutcome {
    /// قائمة الاتصال المفروضة فارغة (`Connection-
    /// Allowlist: ()` ضُبطت في الهيدرات).
    pub enforced_allowlist_empty: bool,
    /// سلوك WebRTC حجب كما قرره الـthrottle.
    pub webrtc_blocked: bool,
}

/// حدث مراقب حالة بلّغته الحالتان المترجمتان.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileLocalAiEvent {
    LocalModelsReady {
        install_dir: PathBuf,
    },
    LocalModelsUnavailable,
    SpeechModelDirChanged {
        model: SpeechModel,
        model_dir: PathBuf,
    },
}

/// لقطة سياسة مثبّت مترجمة للتشخيص؛ الاسم هوية
/// المكوّن في الأصل لا ادعاء أنه مكوّننا، ولا هاش
/// مفتاح فيها أبدًا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallerPolicySnapshot {
    pub name: String,
    pub relative_install_dir: PathBuf,
    pub supports_group_policy_enabled_component_updates: bool,
    pub requires_network_encryption: bool,
    pub installer_attributes_empty: bool,
    pub is_brave_component: bool,
}

/// لقطة حالة الخدمة للمضيف/الإعدادات.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileLocalAiSnapshot {
    pub build_enabled: bool,
    pub started: bool,
    pub local_ai_enabled: bool,
    pub history_embeddings_enabled_for_profile: bool,
    pub enabled_speech_model: Option<SpeechModel>,
    pub can_offer_speech: bool,
    pub local_models_install_dir: PathBuf,
    pub embedding_gemma_litert_dir: PathBuf,
    pub speech_english_install_dir: PathBuf,
    pub speech_multilingual_install_dir: PathBuf,
    pub installed_speech_model: Option<SpeechModel>,
    pub events: Vec<ProfileLocalAiEvent>,
}

// ------------------------------------------------------------ حدود المضيف

#[derive(Debug, Clone, PartialEq, Eq)]
enum LocalPrefValue {
    Boolean(bool),
    Integer(i32),
    List(Vec<PrefValue>),
}

/// قيم prefs المستخدم القابلة للتصدير/الاستيراد.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalAiPrefValues {
    pub booleans: BTreeMap<String, bool>,
    pub integers: BTreeMap<String, i32>,
    pub lists: BTreeMap<String, Vec<PrefValue>>,
}

/// خدمة prefs محلية (حالة محلية أو بروفايل) بحدّي
/// `PrefRegistrySimple`/`PrefService` المترجمين في
/// كريت local-ai. نظير الاختبار داخل الكريت خاص
/// باختباراته، فهذه نسخة المضيف الحقيقية؛ وكتابة
/// boolean دالة أصيلة لأن حد الكريت لا يعلنها بقدر
/// استعمال جزرها.
#[derive(Debug, Default)]
pub struct LocalAiPrefService {
    defaults: BTreeMap<String, LocalPrefValue>,
    user: BTreeMap<String, LocalPrefValue>,
}

impl LocalAiPrefService {
    fn value(&self, path: &str) -> Option<&LocalPrefValue> {
        self.user.get(path).or_else(|| self.defaults.get(path))
    }
    /// كتابة pref منطقي في قيم المستخدم (حد مضيف).
    pub fn set_boolean(&mut self, path: &str, value: bool) {
        self.user
            .insert(path.to_string(), LocalPrefValue::Boolean(value));
    }
    /// قيم المستخدم فقط، للحفظ الدائم عند المضيف.
    pub fn export_user_values(&self) -> LocalAiPrefValues {
        let mut values = LocalAiPrefValues::default();
        for (path, value) in &self.user {
            match value {
                LocalPrefValue::Boolean(value) => {
                    values.booleans.insert(path.clone(), *value);
                }
                LocalPrefValue::Integer(value) => {
                    values.integers.insert(path.clone(), *value);
                }
                LocalPrefValue::List(value) => {
                    values.lists.insert(path.clone(), value.clone());
                }
            }
        }
        values
    }
    /// استيراد قيم مستخدم محفوظة سابقًا.
    pub fn import_user_values(&mut self, values: LocalAiPrefValues) {
        for (path, value) in values.booleans {
            self.user.insert(path, LocalPrefValue::Boolean(value));
        }
        for (path, value) in values.integers {
            self.user.insert(path, LocalPrefValue::Integer(value));
        }
        for (path, value) in values.lists {
            self.user.insert(path, LocalPrefValue::List(value));
        }
    }
}

impl PrefRegistrySimple for LocalAiPrefService {
    fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
        self.defaults
            .entry(path.to_string())
            .or_insert(LocalPrefValue::Boolean(default_value));
    }
    fn register_list_pref(&mut self, path: &str) {
        self.defaults
            .entry(path.to_string())
            .or_insert(LocalPrefValue::List(Vec::new()));
    }
    fn register_integer_pref(&mut self, path: &str, default_value: i32) {
        self.defaults
            .entry(path.to_string())
            .or_insert(LocalPrefValue::Integer(default_value));
    }
}

impl PrefService for LocalAiPrefService {
    fn get_boolean(&self, path: &str) -> bool {
        matches!(self.value(path), Some(LocalPrefValue::Boolean(true)))
    }
    fn get_integer(&self, path: &str) -> i32 {
        match self.value(path) {
            Some(LocalPrefValue::Integer(value)) => *value,
            _ => 0,
        }
    }
    fn get_list(&self, path: &str) -> Vec<PrefValue> {
        match self.value(path) {
            Some(LocalPrefValue::List(list)) => list.clone(),
            _ => Vec::new(),
        }
    }
    fn set_integer(&mut self, path: &str, value: i32) {
        self.user
            .insert(path.to_string(), LocalPrefValue::Integer(value));
    }
    fn clear_pref(&mut self, path: &str) {
        self.user.remove(path);
    }
    fn scoped_list_pref_update(&mut self, path: &str) -> &mut Vec<PrefValue> {
        let entry =
            self.user
                .entry(path.to_string())
                .or_insert_with(|| match self.defaults.get(path) {
                    Some(LocalPrefValue::List(list)) => LocalPrefValue::List(list.clone()),
                    _ => LocalPrefValue::List(Vec::new()),
                });
        if !matches!(entry, LocalPrefValue::List(_)) {
            *entry = LocalPrefValue::List(Vec::new());
        }
        match entry {
            LocalPrefValue::List(list) => list,
            _ => unreachable!("list pref just ensured"),
        }
    }
}

/// مراقب حالة النماذج المحلية عند المضيف: يسجل
/// أحداث الجاهزية/الذهاب لصفحة الإعدادات/اللقطة.
struct ShellLocalModelsObserver(Rc<RefCell<Vec<ProfileLocalAiEvent>>>);

impl LocalModelsUpdaterStateObserver for ShellLocalModelsObserver {
    fn on_local_models_ready(&self, install_dir: &Path) {
        self.0
            .borrow_mut()
            .push(ProfileLocalAiEvent::LocalModelsReady {
                install_dir: install_dir.to_path_buf(),
            });
    }
    fn on_local_models_unavailable(&self) {
        self.0
            .borrow_mut()
            .push(ProfileLocalAiEvent::LocalModelsUnavailable);
    }
}

/// مراقب حالة نماذج الكلام عند المضيف.
struct ShellSpeechObserver(Rc<RefCell<Vec<ProfileLocalAiEvent>>>);

impl SpeechModelsObserver for ShellSpeechObserver {
    fn on_speech_model_dir_changed(&self, model: OnDeviceSpeechModel, model_dir: &Path) {
        if let Some(model) = SpeechModel::from_island(model) {
            self.0
                .borrow_mut()
                .push(ProfileLocalAiEvent::SpeechModelDirChanged {
                    model,
                    model_dir: model_dir.to_path_buf(),
                });
        }
    }
}

// ------------------------------------------------------------ خدمة البروفايل

/// خدمة الذكاء المحلي للبروفايل: تملك المسجّلين
/// والحالتين والسياسات والـprefs، وتستقبل أحداث
/// المضيف. المسجّلات بلا خدمة تحديث مكوّنات حتى
/// تقوم خدمتنا (رأس الملف).
pub struct ProfileLocalAi {
    config: ProfileLocalAiConfig,
    started: bool,
    stopped: bool,
    local_state: LocalAiPrefService,
    profile_prefs: LocalAiPrefService,
    local_models_registrar: LocalModelsComponentRegistrar,
    local_models_state: LocalModelsUpdaterState,
    local_models_policy: LocalModelsComponentInstallerPolicy,
    speech_registrar: OnDeviceSpeechModelsComponentRegistrar,
    speech_state: OnDeviceSpeechModelsState,
    events: Rc<RefCell<Vec<ProfileLocalAiEvent>>>,
}

impl std::fmt::Debug for ProfileLocalAi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileLocalAi")
            .field("config", &self.config)
            .field("started", &self.started)
            .finish_non_exhaustive()
    }
}

impl Default for ProfileLocalAi {
    fn default() -> Self {
        Self::new(ProfileLocalAiConfig::default())
    }
}

impl ProfileLocalAi {
    pub fn new(config: ProfileLocalAiConfig) -> Self {
        let mut local_state = LocalAiPrefService::default();
        register_local_state_prefs(&mut local_state);
        register_local_state_prefs_for_migration(&mut local_state);
        let mut profile_prefs = LocalAiPrefService::default();
        register_profile_prefs(&mut profile_prefs);
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut local_models_state = LocalModelsUpdaterState::new();
        local_models_state.add_observer(Rc::new(ShellLocalModelsObserver(Rc::clone(&events))));
        let mut speech_state = OnDeviceSpeechModelsState::new();
        // إضافة مراقب الكلام تطلق فورًا بمجلدَي النموذجين
        // الحاليين كما الأصل؛ حدثان فارغان عند البدء.
        speech_state.add_observer(Rc::new(ShellSpeechObserver(Rc::clone(&events))));
        Self {
            config,
            started: false,
            stopped: false,
            local_state,
            profile_prefs,
            local_models_registrar: LocalModelsComponentRegistrar::new(),
            local_models_state,
            local_models_policy: LocalModelsComponentInstallerPolicy,
            speech_registrar: OnDeviceSpeechModelsComponentRegistrar::new(),
            speech_state,
            events,
        }
    }

    /// اشتقاق جزيرة `buildflags` على مدخلي البناء.
    pub fn build_enabled(&self) -> bool {
        enable_local_ai(self.config.is_android, self.config.is_brave_origin_branded)
    }

    fn blocked_gate(&self) -> Option<LocalAiGate> {
        if !self.build_enabled() {
            Some(LocalAiGate::BuildDisabled)
        } else if self.stopped {
            Some(LocalAiGate::Stopped)
        } else {
            None
        }
    }

    // ------------------------------------------------ بدء/إيقاف

    /// حدث بدء المتصفح: ترحيل prefs المهملة ثم إدارة
    /// تسجيل المكونات بالدالتين المترجمتين، بلا خدمة
    /// تحديث مكوّنات (`cus_present = false`) حتى تقوم
    /// خدمتنا. `profile_names` أسماء أساس البروفايلات
    /// الموجودة لتنظيف قائمة المفعّلة كما الأصل.
    pub fn on_startup(&mut self, profile_names: Option<HashSet<String>>) -> ProfileLocalAiOutcome {
        if !self.build_enabled() {
            return ProfileLocalAiOutcome::gated(LocalAiGate::BuildDisabled);
        }
        if self.started {
            return ProfileLocalAiOutcome::gated(LocalAiGate::LocalOnly);
        }
        self.stopped = false;
        migrate_obsolete_local_state_prefs(&mut self.local_state);
        let mut actions = Vec::new();
        let local_models_actions = manage_local_models_component_registration(
            &mut self.local_models_registrar,
            false,
            Some(&mut self.local_state),
            profile_names.as_ref(),
            self.config.history_embeddings_enabled,
        );
        actions.extend(self.interpret_local_models(local_models_actions));
        let english_inputs = self.speech_inputs(SpeechModel::English);
        let multilingual_inputs = self.speech_inputs(SpeechModel::Multilingual);
        let speech_actions = manage_on_device_speech_models_component_registration(
            &mut self.speech_registrar,
            false,
            true,
            english_inputs,
            multilingual_inputs,
        );
        let (speech_outcomes, cleared_pref) = self.interpret_speech(speech_actions);
        actions.extend(speech_outcomes);
        self.started = true;
        if cleared_pref {
            actions.extend(self.sync_speech_actions());
        }
        let mut outcome = ProfileLocalAiOutcome::from_actions(actions);
        if self.local_models_wanted() {
            outcome.gate = LocalAiGate::NeedsOwnService;
        }
        outcome
    }

    /// حدث إيقاف المتصفح: إسقاط مراجع المسجّلين
    /// بالدالتين المترجمتين؛ بدء جديد بعده ممكن.
    pub fn on_shutdown(&mut self) -> ProfileLocalAiOutcome {
        if !self.started {
            self.stopped = true;
            return ProfileLocalAiOutcome::gated(LocalAiGate::LocalOnly);
        }
        shutdown_local_models_component_registration(&mut self.local_models_registrar);
        let english_installed = self
            .speech_state
            .is_model_installed(SpeechModel::English.island());
        let multilingual_installed = self
            .speech_state
            .is_model_installed(SpeechModel::Multilingual.island());
        let speech_actions = shutdown_on_device_speech_models_component_registration(
            &mut self.speech_registrar,
            english_installed,
            multilingual_installed,
        );
        let (actions, _cleared) = self.interpret_speech(speech_actions);
        self.started = false;
        self.stopped = true;
        ProfileLocalAiOutcome::from_actions(actions)
    }

    // ------------------------------------------------ تفسير الأفعال

    /// هل النموذج المحلي مطلوب على القرص بقرار
    /// المسجّل (مفتاح رئيسي وبروفايل مفعّل وfeature)
    /// بينما لا خدمة مكوّنات تنزّله.
    fn local_models_wanted(&self) -> bool {
        self.local_state
            .get_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED)
            && !self
                .local_state
                .get_list(pref_names::HISTORY_EMBEDDINGS_ENABLED_PROFILES)
                .is_empty()
            && self.config.history_embeddings_enabled
    }

    /// تفسير أفعال مسجّل النماذج المحلية: المحلي
    /// يُنفَّذ (مسح مجلد منشور، استكمال إلغاء تسجيل
    /// لم يكن مسجلًا عند أي خدمة)، والخادمي يُحجب
    /// بلا معرفات Brave. إلغاء تثبيت بلا مجلد منشور
    /// لا شيء محلي؛ بمجلد منشور حذف الملفات محجوب.
    fn interpret_local_models(
        &mut self,
        actions: Vec<LocalModelsRegistrarAction>,
    ) -> Vec<LocalAiActionOutcome> {
        let was_published = !self
            .local_models_state
            .get_install_dir()
            .as_os_str()
            .is_empty();
        let mut queue: VecDeque<LocalModelsRegistrarAction> = actions.into();
        let mut outcomes = Vec::new();
        while let Some(action) = queue.pop_front() {
            let outcome = match action {
                LocalModelsRegistrarAction::RegisterComponent { .. } => LocalAiActionOutcome {
                    action: LocalAiAction::RegisterLocalModelsComponent,
                    gate: LocalAiGate::NeedsOwnService,
                },
                LocalModelsRegistrarAction::EnsureInstalled { .. } => LocalAiActionOutcome {
                    action: LocalAiAction::EnsureLocalModelsInstalled,
                    gate: LocalAiGate::NeedsOwnService,
                },
                LocalModelsRegistrarAction::UnregisterComponent { .. } => {
                    // لم يُسجَّل عند أي خدمة أصلًا، فالنتيجة
                    // الصادقة «لم يكن مسجلًا» تكمل الآلة.
                    let follow_up = self.local_models_registrar.on_unregistered(false);
                    queue.extend(follow_up);
                    LocalAiActionOutcome {
                        action: LocalAiAction::UnregisterLocalModelsComponent,
                        gate: LocalAiGate::LocalOnly,
                    }
                }
                LocalModelsRegistrarAction::ClearInstallDir => {
                    self.local_models_state.set_install_dir(Path::new(""));
                    LocalAiActionOutcome {
                        action: LocalAiAction::ClearLocalModelsInstallDir,
                        gate: LocalAiGate::LocalOnly,
                    }
                }
                LocalModelsRegistrarAction::UninstallComponent { .. } => {
                    self.local_models_policy.on_custom_uninstall();
                    LocalAiActionOutcome {
                        action: LocalAiAction::UninstallLocalModelsComponent,
                        gate: if was_published {
                            LocalAiGate::NeedsOwnService
                        } else {
                            LocalAiGate::LocalOnly
                        },
                    }
                }
            };
            outcomes.push(outcome);
        }
        outcomes
    }

    fn speech_inputs(
        &self,
        model: SpeechModel,
    ) -> onyx_rust_local_ai::on_device_speech_models_component_installer::SpeechRegistrarInputs
    {
        speech_registrar_inputs(
            self.config.speech_recognition_enabled,
            self.config.speech_multilingual_enabled,
            Some(&self.local_state),
            &self.speech_state,
            model.island(),
        )
    }

    /// تفسير أفعال مسجّلات الكلام بنفس قاعدة النماذج
    /// المحلية؛ يرجع أيضًا هل مُسح pref النموذج
    /// المفعّل فيلزم تزامن ثانٍ كما إشعار الـpref في
    /// الأصل.
    fn interpret_speech(
        &mut self,
        actions: Vec<SpeechRegistrarAction>,
    ) -> (Vec<LocalAiActionOutcome>, bool) {
        let was_published = [
            self.speech_state
                .is_model_installed(SpeechModel::English.island()),
            self.speech_state
                .is_model_installed(SpeechModel::Multilingual.island()),
        ];
        let mut queue: VecDeque<SpeechRegistrarAction> = actions.into();
        let mut outcomes = Vec::new();
        let mut cleared_pref = false;
        while let Some(action) = queue.pop_front() {
            let outcome = match action {
                SpeechRegistrarAction::RegisterComponent { model, .. } => LocalAiActionOutcome {
                    action: LocalAiAction::RegisterSpeechModel(
                        SpeechModel::from_island(model).unwrap_or(SpeechModel::English),
                    ),
                    gate: LocalAiGate::NeedsOwnService,
                },
                SpeechRegistrarAction::EnsureInstalled { .. } => LocalAiActionOutcome {
                    action: LocalAiAction::EnsureSpeechModelInstalled,
                    gate: LocalAiGate::NeedsOwnService,
                },
                SpeechRegistrarAction::ObserveComponentUpdateService { model } => {
                    LocalAiActionOutcome {
                        action: LocalAiAction::ObserveSpeechComponentUpdateService(
                            SpeechModel::from_island(model).unwrap_or(SpeechModel::English),
                        ),
                        gate: LocalAiGate::LocalOnly,
                    }
                }
                SpeechRegistrarAction::StopObservingComponentUpdateService { model } => {
                    LocalAiActionOutcome {
                        action: LocalAiAction::StopObservingSpeechComponentUpdateService(
                            SpeechModel::from_island(model).unwrap_or(SpeechModel::English),
                        ),
                        gate: LocalAiGate::LocalOnly,
                    }
                }
                SpeechRegistrarAction::UnregisterComponent { model, .. } => {
                    let follow_up = self.speech_registrar.on_unregistered(model, false);
                    queue.extend(follow_up);
                    LocalAiActionOutcome {
                        action: LocalAiAction::UnregisterSpeechModel(
                            SpeechModel::from_island(model).unwrap_or(SpeechModel::English),
                        ),
                        gate: LocalAiGate::LocalOnly,
                    }
                }
                SpeechRegistrarAction::CancelComponentUpdate { .. } => LocalAiActionOutcome {
                    action: LocalAiAction::CancelSpeechModelUpdate,
                    gate: LocalAiGate::NeedsOwnService,
                },
                SpeechRegistrarAction::ClearInstallDir { model } => {
                    self.speech_state.set_install_dir(model, Path::new(""));
                    LocalAiActionOutcome {
                        action: LocalAiAction::ClearSpeechInstallDir(
                            SpeechModel::from_island(model).unwrap_or(SpeechModel::English),
                        ),
                        gate: LocalAiGate::LocalOnly,
                    }
                }
                SpeechRegistrarAction::UninstallComponent { model, .. } => {
                    let speech_model =
                        SpeechModel::from_island(model).unwrap_or(SpeechModel::English);
                    OnDeviceSpeechModelsComponentInstallerPolicy::new(model).on_custom_uninstall();
                    let published = match speech_model {
                        SpeechModel::English => was_published[0],
                        SpeechModel::Multilingual => was_published[1],
                    };
                    LocalAiActionOutcome {
                        action: LocalAiAction::UninstallSpeechModel(speech_model),
                        gate: if published {
                            LocalAiGate::NeedsOwnService
                        } else {
                            LocalAiGate::LocalOnly
                        },
                    }
                }
                SpeechRegistrarAction::ClearEnabledModelPref => {
                    clear_enabled_model_pref(&mut self.local_state);
                    cleared_pref = true;
                    LocalAiActionOutcome {
                        action: LocalAiAction::ClearEnabledSpeechModelPref,
                        gate: LocalAiGate::LocalOnly,
                    }
                }
                SpeechRegistrarAction::AnswerPendingRequests {
                    model,
                    answered,
                    success,
                } => {
                    let speech_model =
                        SpeechModel::from_island(model).unwrap_or(SpeechModel::English);
                    // فشل بينما النموذج مطلوب سببه غياب
                    // خدمة المكونات؛ فشل لغير مطلوب قرار
                    // محلي مكتمل.
                    let gate = if !success && self.speech_inputs(speech_model).should_install {
                        LocalAiGate::NeedsOwnService
                    } else {
                        LocalAiGate::LocalOnly
                    };
                    LocalAiActionOutcome {
                        action: LocalAiAction::AnswerSpeechInstallRequest {
                            model: speech_model,
                            answered: answered.len(),
                            success,
                        },
                        gate,
                    }
                }
            };
            outcomes.push(outcome);
        }
        (outcomes, cleared_pref)
    }

    fn sync_local_models_actions(&mut self) -> Vec<LocalAiActionOutcome> {
        if !self.started {
            return Vec::new();
        }
        let actions = self.local_models_registrar.sync(
            Some(&self.local_state),
            self.config.history_embeddings_enabled,
        );
        self.interpret_local_models(actions)
    }

    fn sync_speech_actions(&mut self) -> Vec<LocalAiActionOutcome> {
        if !self.started {
            return Vec::new();
        }
        let mut outcomes = Vec::new();
        // مسح pref النموذج المفعّل يشغّل تزامنًا ثانيًا
        // في الأصل (إشعار pref)؛ جولات محدودة حتى يستقر.
        for _ in 0..4 {
            let english_inputs = self.speech_inputs(SpeechModel::English);
            let mut actions = self
                .speech_registrar
                .sync(SpeechModel::English.island(), english_inputs);
            let multilingual_inputs = self.speech_inputs(SpeechModel::Multilingual);
            actions.extend(
                self.speech_registrar
                    .sync(SpeechModel::Multilingual.island(), multilingual_inputs),
            );
            let (round, cleared_pref) = self.interpret_speech(actions);
            outcomes.extend(round);
            if !cleared_pref {
                break;
            }
        }
        outcomes
    }

    fn sync_outcome(&mut self, mut actions: Vec<LocalAiActionOutcome>) -> ProfileLocalAiOutcome {
        let mut outcome = ProfileLocalAiOutcome::from_actions(std::mem::take(&mut actions));
        if self.started && self.local_models_wanted() {
            outcome.gate = LocalAiGate::NeedsOwnService;
        }
        outcome
    }

    // ------------------------------------------------ أحداث prefs/features

    pub fn local_ai_enabled(&self) -> bool {
        self.local_state
            .get_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED)
    }

    /// حدث قلب المفتاح الرئيسي للذكاء المحلي: يكتب
    /// الـpref ويزامن المسجّلين كما إشعارات الـprefs
    /// في الأصل.
    pub fn set_local_ai_enabled(&mut self, enabled: bool) -> ProfileLocalAiOutcome {
        if let Some(gate) = self.blocked_gate() {
            return ProfileLocalAiOutcome::gated(gate);
        }
        self.local_state
            .set_boolean(pref_names::BRAVE_LOCAL_AI_ENABLED, enabled);
        let mut actions = self.sync_local_models_actions();
        actions.extend(self.sync_speech_actions());
        self.sync_outcome(actions)
    }

    /// حدث قلب «Semantic history search» لبروفايل هذا
    /// المضيف.
    pub fn set_history_embeddings_enabled(&mut self, enabled: bool) -> ProfileLocalAiOutcome {
        let profile_name = self.config.profile_name.clone();
        self.set_history_embeddings_enabled_for_profile(&profile_name, enabled)
    }

    /// حدث قلب تضمينات التاريخ لبروفايل باسمه: تسجيل
    /// القائمة بالدالة المترجمة ثم تزامن المسجّل.
    pub fn set_history_embeddings_enabled_for_profile(
        &mut self,
        profile_name: &str,
        enabled: bool,
    ) -> ProfileLocalAiOutcome {
        if let Some(gate) = self.blocked_gate() {
            return ProfileLocalAiOutcome::gated(gate);
        }
        set_history_embeddings_enabled_for_profile(&mut self.local_state, profile_name, enabled);
        if profile_name == self.config.profile_name {
            self.profile_prefs
                .set_boolean(pref_names::BRAVE_HISTORY_EMBEDDINGS_ENABLED, enabled);
        }
        let actions = self.sync_local_models_actions();
        self.sync_outcome(actions)
    }

    /// حدث طلب صريح لتثبيت النماذج المحلية (فتح سطح
    /// تضمينات التاريخ مثلًا): تزامن المسجّل وبوابته.
    pub fn request_local_models_install(&mut self) -> ProfileLocalAiOutcome {
        if let Some(gate) = self.blocked_gate() {
            return ProfileLocalAiOutcome::gated(gate);
        }
        let actions = self.sync_local_models_actions();
        self.sync_outcome(actions)
    }

    /// حدث قلب feature تضمينات التاريخ عند المضيف.
    pub fn on_history_embeddings_feature_changed(
        &mut self,
        enabled: bool,
    ) -> ProfileLocalAiOutcome {
        self.config.history_embeddings_enabled = enabled;
        if let Some(gate) = self.blocked_gate() {
            return ProfileLocalAiOutcome::gated(gate);
        }
        let actions = self.sync_local_models_actions();
        self.sync_outcome(actions)
    }

    /// حدث قلب featureَي الكلام عند المضيف.
    pub fn on_speech_features_changed(
        &mut self,
        recognition_enabled: bool,
        multilingual_enabled: bool,
    ) -> ProfileLocalAiOutcome {
        self.config.speech_recognition_enabled = recognition_enabled;
        self.config.speech_multilingual_enabled = multilingual_enabled;
        if let Some(gate) = self.blocked_gate() {
            return ProfileLocalAiOutcome::gated(gate);
        }
        let actions = self.sync_speech_actions();
        ProfileLocalAiOutcome::from_actions(actions)
    }

    /// حدث تفعيل نموذج كلام أو إلغاء تفعيله من
    /// الإعدادات: كتابة الـpref ثم تزامن المسجّلين.
    pub fn enable_speech_model(&mut self, model: Option<SpeechModel>) -> ProfileLocalAiOutcome {
        if let Some(gate) = self.blocked_gate() {
            return ProfileLocalAiOutcome::gated(gate);
        }
        match model {
            Some(model) => enable_on_device_speech_model(&mut self.local_state, model.island()),
            None => clear_enabled_model_pref(&mut self.local_state),
        }
        let actions = self.sync_speech_actions();
        ProfileLocalAiOutcome::from_actions(actions)
    }

    pub fn enabled_speech_model(&self) -> Option<SpeechModel> {
        get_enabled_on_device_speech_model(Some(&self.local_state))
            .and_then(SpeechModel::from_island)
    }

    /// حدث طلب تثبيت نموذج كلام صريح
    /// (`MaybeRegisterOnDeviceSpeechModelsComponent`):
    /// بلا خدمة مكوّنات يُجاب الطلب بالفشل وبوابة
    /// `NeedsOwnService` حين النموذج مطلوب.
    pub fn request_speech_model_install(&mut self, model: SpeechModel) -> ProfileLocalAiOutcome {
        if let Some(gate) = self.blocked_gate() {
            return ProfileLocalAiOutcome::gated(gate);
        }
        let inputs = self.speech_inputs(model);
        let actions = maybe_register_on_device_speech_models_component(
            &mut self.speech_registrar,
            model.island(),
            inputs,
        );
        let (actions, cleared_pref) = self.interpret_speech(actions);
        let mut all = actions;
        if cleared_pref {
            all.extend(self.sync_speech_actions());
        }
        ProfileLocalAiOutcome::from_actions(all)
    }

    /// هل يُعرض التعرف على الكلام بقرار الـfeature
    /// والمفتاح الرئيسي.
    pub fn can_offer_speech(&self) -> bool {
        self.build_enabled()
            && can_offer_on_device_speech(
                self.config.speech_recognition_enabled,
                Some(&self.local_state),
            )
    }

    /// مفتاح «اسأل قبل تنزيل نموذج الكلام» في البروفايل.
    pub fn ask_enable_speech_model(&self) -> bool {
        self.profile_prefs
            .get_boolean(pref_names::ASK_ENABLE_ON_DEVICE_SPEECH_MODEL)
    }

    pub fn set_ask_enable_speech_model(&mut self, ask: bool) {
        self.profile_prefs
            .set_boolean(pref_names::ASK_ENABLE_ON_DEVICE_SPEECH_MODEL, ask);
    }

    // ------------------------------------------------ جاهزية محلية وthrottle

    /// حدث جاهزية مكوّن النماذج المحلية على القرص
    /// (مجلد بلّغه المضيف): تحقق وتثبيت مخصص ونشر
    /// بسياسة المثبّت المترجمة؛ لا تنزيل هنا.
    pub fn on_local_models_component_ready(&mut self, install_dir: &Path) -> ComponentReadyOutcome {
        if let Some(gate) = self.blocked_gate() {
            return ComponentReadyOutcome {
                gate,
                verified: false,
                published: false,
            };
        }
        let verified = self.local_models_policy.verify_installation(install_dir);
        let custom_install = self.local_models_policy.on_custom_install(install_dir);
        if verified && custom_install.error == InstallError::None {
            self.local_models_policy.component_ready(
                Some(&self.local_state),
                &mut self.local_models_state,
                install_dir,
            );
        }
        ComponentReadyOutcome {
            gate: LocalAiGate::LocalOnly,
            verified,
            published: !install_dir.as_os_str().is_empty()
                && self.local_models_state.get_install_dir() == install_dir,
        }
    }

    /// حدث جاهزية مكوّن نموذج كلام على القرص: التحقق
    /// يفحص مجلد النموذج الفرعي فعلًا كما الأصل،
    /// والنشر بقرار السياسة والـprefs والـfeatures.
    pub fn on_speech_component_ready(
        &mut self,
        model: SpeechModel,
        install_dir: &Path,
    ) -> ComponentReadyOutcome {
        if let Some(gate) = self.blocked_gate() {
            return ComponentReadyOutcome {
                gate,
                verified: false,
                published: false,
            };
        }
        let policy = OnDeviceSpeechModelsComponentInstallerPolicy::new(model.island());
        let verified = policy.verify_installation(install_dir);
        let custom_install = policy.on_custom_install();
        if verified && custom_install.error == InstallError::None {
            policy.component_ready(
                self.config.speech_recognition_enabled,
                self.config.speech_multilingual_enabled,
                Some(&self.local_state),
                &mut self.speech_state,
                install_dir,
            );
        }
        ComponentReadyOutcome {
            gate: LocalAiGate::LocalOnly,
            verified,
            published: !install_dir.as_os_str().is_empty()
                && self.speech_state.get_install_dir(model.island()) == install_dir,
        }
    }

    /// حدث قلب feature قوائم اتصال الشبكة عند المضيف.
    pub fn on_connection_allowlists_feature_changed(&mut self, enabled: bool) {
        self.config.connection_allowlists_enabled = enabled;
    }

    /// حدث رد من origin عامل الكلام: إنشاء الـthrottle
    /// المترجم ومعالجة الهيدرات به؛ `None` لأي origin
    /// آخر أو والـfeature مطفأة، فلا قائمة تُفرض.
    pub fn on_worker_response(
        &self,
        url_scheme: &str,
        url_host: &str,
        headers: &mut Vec<(String, String)>,
    ) -> Option<WorkerResponseOutcome> {
        if !self.build_enabled() || self.stopped {
            return None;
        }
        let throttle = NoNetworkConnectionAllowlistThrottle::maybe_create_throttle_for(
            self.config.connection_allowlists_enabled,
            url_scheme,
            url_host,
        )?;
        let parsed = throttle.will_process_response(Some(headers), true);
        let enforced = parsed.enforced?;
        Some(WorkerResponseOutcome {
            enforced_allowlist_empty: enforced.allowlist.is_empty(),
            webrtc_blocked: enforced.webrtc_behavior == WebRtcBehavior::KBlock,
        })
    }

    // ------------------------------------------------ لقطات وprefs

    pub fn local_models_policy_snapshot(&self) -> InstallerPolicySnapshot {
        InstallerPolicySnapshot {
            name: self.local_models_policy.get_name(),
            relative_install_dir: self.local_models_policy.get_relative_install_dir(),
            supports_group_policy_enabled_component_updates: self
                .local_models_policy
                .supports_group_policy_enabled_component_updates(),
            requires_network_encryption: self.local_models_policy.requires_network_encryption(),
            installer_attributes_empty: self
                .local_models_policy
                .get_installer_attributes()
                .attributes
                .is_empty(),
            is_brave_component: self.local_models_policy.is_brave_component(),
        }
    }

    pub fn speech_policy_snapshot(&self, model: SpeechModel) -> InstallerPolicySnapshot {
        let policy = OnDeviceSpeechModelsComponentInstallerPolicy::new(model.island());
        InstallerPolicySnapshot {
            name: policy.get_name(),
            relative_install_dir: policy.get_relative_install_dir(),
            supports_group_policy_enabled_component_updates: policy
                .supports_group_policy_enabled_component_updates(),
            requires_network_encryption: policy.requires_network_encryption(),
            installer_attributes_empty: policy.get_installer_attributes().attributes.is_empty(),
            is_brave_component: policy.is_brave_component(),
        }
    }

    /// تصدير prefs الحالة المحلية للحفظ الدائم عند الأب.
    pub fn export_local_state_prefs(&self) -> LocalAiPrefValues {
        self.local_state.export_user_values()
    }

    pub fn import_local_state_prefs(&mut self, values: LocalAiPrefValues) {
        self.local_state.import_user_values(values);
    }

    /// تصدير prefs البروفايل للحفظ الدائم عند الأب.
    pub fn export_profile_prefs(&self) -> LocalAiPrefValues {
        self.profile_prefs.export_user_values()
    }

    pub fn import_profile_prefs(&mut self, values: LocalAiPrefValues) {
        self.profile_prefs.import_user_values(values);
    }

    /// لقطة الحالة للمضيف.
    pub fn snapshot(&self) -> ProfileLocalAiSnapshot {
        ProfileLocalAiSnapshot {
            build_enabled: self.build_enabled(),
            started: self.started,
            local_ai_enabled: self.local_ai_enabled(),
            history_embeddings_enabled_for_profile: self
                .local_state
                .get_list(pref_names::HISTORY_EMBEDDINGS_ENABLED_PROFILES)
                .iter()
                .any(|value| value.is_string() && value.get_string() == self.config.profile_name),
            enabled_speech_model: self.enabled_speech_model(),
            can_offer_speech: self.can_offer_speech(),
            local_models_install_dir: self.local_models_state.get_install_dir().to_path_buf(),
            embedding_gemma_litert_dir: self
                .local_models_state
                .get_embedding_gemma_litert_dir()
                .to_path_buf(),
            speech_english_install_dir: self
                .speech_state
                .get_install_dir(SpeechModel::English.island())
                .to_path_buf(),
            speech_multilingual_install_dir: self
                .speech_state
                .get_install_dir(SpeechModel::Multilingual.island())
                .to_path_buf(),
            installed_speech_model: self
                .speech_state
                .get_installed_model()
                .and_then(SpeechModel::from_island),
            events: self.events.borrow().clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onyx_rust_local_ai::on_device_speech_models_state::get_model_dir_name;
    use onyx_rust_local_ai::url_constants::ON_DEVICE_SPEECH_RECOGNITION_WORKER_HOST;

    fn enabled_config() -> ProfileLocalAiConfig {
        ProfileLocalAiConfig {
            is_android: false,
            is_brave_origin_branded: false,
            speech_recognition_enabled: true,
            speech_multilingual_enabled: true,
            history_embeddings_enabled: true,
            connection_allowlists_enabled: true,
            profile_name: "Default".to_string(),
        }
    }

    #[test]
    fn buildflags_gate_blocks_registrars() {
        for config in [
            ProfileLocalAiConfig {
                is_android: true,
                ..enabled_config()
            },
            ProfileLocalAiConfig {
                is_brave_origin_branded: true,
                ..enabled_config()
            },
        ] {
            let mut profile = ProfileLocalAi::new(config);
            assert!(!profile.build_enabled());
            assert_eq!(profile.on_startup(None).gate, LocalAiGate::BuildDisabled);
            assert_eq!(
                profile.enable_speech_model(Some(SpeechModel::English)).gate,
                LocalAiGate::BuildDisabled
            );
            assert!(!profile.snapshot().started);
            assert!(!profile.can_offer_speech());
        }
    }

    #[test]
    fn speech_install_needs_own_service_and_feature_off_clears_pref() {
        let mut profile = ProfileLocalAi::new(enabled_config());
        let startup = profile.on_startup(Some(HashSet::from(["Default".to_string()])));
        assert_eq!(startup.gate, LocalAiGate::LocalOnly);
        assert!(profile.snapshot().started);
        // تفعيل النموذج: طلب التسجيل يُجاب بالفشل بلا
        // خدمة مكوّنات، والـpref يبقى كما الأصل.
        let outcome = profile.enable_speech_model(Some(SpeechModel::English));
        assert_eq!(outcome.gate, LocalAiGate::NeedsOwnService);
        assert!(outcome.actions.iter().any(|outcome| matches!(
            outcome.action,
            LocalAiAction::AnswerSpeechInstallRequest {
                model: SpeechModel::English,
                success: false,
                ..
            }
        )));
        assert_eq!(profile.enabled_speech_model(), Some(SpeechModel::English));
        assert!(profile.can_offer_speech());
        // طلب صريح ثانٍ نفس البوابة.
        assert_eq!(
            profile
                .request_speech_model_install(SpeechModel::English)
                .gate,
            LocalAiGate::NeedsOwnService
        );
        // إطفاء الـfeature يمسح النموذج المفعّل ويزامن
        // ثانية حتى الإزالة المحلية.
        let outcome = profile.on_speech_features_changed(false, true);
        assert!(outcome
            .actions
            .iter()
            .any(|outcome| outcome.action == LocalAiAction::ClearEnabledSpeechModelPref));
        assert_eq!(profile.enabled_speech_model(), None);
        assert!(!profile.can_offer_speech());
    }

    #[test]
    fn local_models_wanted_but_no_component_service() {
        let mut profile = ProfileLocalAi::new(enabled_config());
        profile.on_startup(Some(HashSet::from([
            "Default".to_string(),
            "Profile 1".to_string(),
        ])));
        // بروفايل مفعّل ومفتاح رئيسي وfeature: النموذج
        // مطلوب ولا خدمة تنزّله.
        let outcome = profile.set_history_embeddings_enabled(true);
        assert_eq!(outcome.gate, LocalAiGate::NeedsOwnService);
        assert!(profile.snapshot().history_embeddings_enabled_for_profile);
        assert_eq!(
            profile.request_local_models_install().gate,
            LocalAiGate::NeedsOwnService
        );
        // إطفاء المفتاح الرئيسي ينهي الطلب محليًا.
        let outcome = profile.set_local_ai_enabled(false);
        assert_eq!(outcome.gate, LocalAiGate::LocalOnly);
        assert!(!profile.local_ai_enabled());
        // بروفايل محذوف يُنظَّف من القائمة عند بدء جديد.
        profile.set_local_ai_enabled(true);
        profile.on_shutdown();
        profile.on_startup(Some(HashSet::from(["Profile 1".to_string()])));
        assert!(!profile.snapshot().history_embeddings_enabled_for_profile);
    }

    #[test]
    fn locally_present_components_publish_and_uninstall_is_gated() {
        let root =
            std::env::temp_dir().join(format!("onyx-profile-local-ai-test-{}", std::process::id()));
        let speech_dir = root.join("speech");
        std::fs::create_dir_all(speech_dir.join(get_model_dir_name(SpeechModel::English.island())))
            .expect("create speech model dir");
        let local_models_dir = root.join("local-models");
        std::fs::create_dir_all(&local_models_dir).expect("create local models dir");

        let mut profile = ProfileLocalAi::new(enabled_config());
        profile.on_startup(Some(HashSet::from(["Default".to_string()])));
        profile.enable_speech_model(Some(SpeechModel::English));
        let ready = profile.on_speech_component_ready(SpeechModel::English, &speech_dir);
        assert!(ready.verified);
        assert!(ready.published);
        assert_eq!(
            profile.snapshot().installed_speech_model,
            Some(SpeechModel::English)
        );
        profile.set_history_embeddings_enabled(true);
        let ready = profile.on_local_models_component_ready(&local_models_dir);
        assert!(ready.verified);
        assert!(ready.published);
        assert_eq!(
            profile.snapshot().embedding_gemma_litert_dir,
            local_models_dir.join("embeddinggemma-300m").join("litert")
        );
        assert!(profile
            .snapshot()
            .events
            .iter()
            .any(|event| matches!(event, ProfileLocalAiEvent::LocalModelsReady { .. })));
        // إطفاء المفتاح الرئيسي: مسح النشر محليًا وحذف
        // الملفات محجوب بلا خدمة مكوّنات.
        let outcome = profile.set_local_ai_enabled(false);
        assert_eq!(outcome.gate, LocalAiGate::NeedsOwnService);
        assert!(outcome.actions.iter().any(|outcome| {
            outcome.action == LocalAiAction::UninstallSpeechModel(SpeechModel::English)
                && outcome.gate == LocalAiGate::NeedsOwnService
        }));
        let snapshot = profile.snapshot();
        assert_eq!(snapshot.installed_speech_model, None);
        assert!(snapshot.local_models_install_dir.as_os_str().is_empty());
        // الملفات نفسها لم تُحذف.
        assert!(speech_dir
            .join(get_model_dir_name(SpeechModel::English.island()))
            .is_dir());
        std::fs::remove_dir_all(&root).expect("cleanup test dirs");
    }

    #[test]
    fn worker_response_gets_empty_allowlist_only_for_worker_origin() {
        let mut profile = ProfileLocalAi::new(enabled_config());
        profile.on_startup(None);
        let mut headers = vec![(
            "Cross-Origin-Embedder-Policy".to_string(),
            "require-corp".to_string(),
        )];
        let outcome = profile
            .on_worker_response(
                "chrome-untrusted",
                ON_DEVICE_SPEECH_RECOGNITION_WORKER_HOST,
                &mut headers,
            )
            .expect("worker origin throttled");
        assert!(outcome.enforced_allowlist_empty);
        assert!(outcome.webrtc_blocked);
        assert!(headers
            .iter()
            .any(|(name, value)| name == "Connection-Allowlist" && value == "()"));
        // Origin آخر وscheme آخر: لا throttle.
        let mut other = Vec::new();
        assert!(profile
            .on_worker_response("chrome-untrusted", "other-page", &mut other)
            .is_none());
        assert!(profile
            .on_worker_response(
                "https",
                ON_DEVICE_SPEECH_RECOGNITION_WORKER_HOST,
                &mut other
            )
            .is_none());
        // الـfeature مطفأة: لا throttle.
        profile.on_connection_allowlists_feature_changed(false);
        assert!(profile
            .on_worker_response(
                "chrome-untrusted",
                ON_DEVICE_SPEECH_RECOGNITION_WORKER_HOST,
                &mut other
            )
            .is_none());
    }

    #[test]
    fn prefs_export_import_and_policy_snapshots() {
        let mut profile = ProfileLocalAi::new(enabled_config());
        profile.set_ask_enable_speech_model(false);
        assert!(!profile.ask_enable_speech_model());
        let exported = profile.export_profile_prefs();
        let mut restored = ProfileLocalAi::new(enabled_config());
        restored.import_profile_prefs(exported);
        assert!(!restored.ask_enable_speech_model());
        let local_policy = profile.local_models_policy_snapshot();
        assert!(!local_policy.relative_install_dir.as_os_str().is_empty());
        assert!(local_policy.installer_attributes_empty);
        assert!(!local_policy.requires_network_encryption);
        let speech_policy = profile.speech_policy_snapshot(SpeechModel::Multilingual);
        assert!(!speech_policy.name.is_empty());
        assert!(speech_policy.is_brave_component);
    }
}

thread_local! {
    /// خدمة بروفايل على خيط الواجهة: حدودها المترجمة `Rc`
    /// فلا تدخل حالة `Send` العامة في `LinkedCrates`.
    static SERVICE: RefCell<ProfileLocalAi> = RefCell::new(ProfileLocalAi::default());
}

/// وصول خدمة خيط الواجهة من `LinkedCrates`/المضيف.
pub fn with_service<R>(f: impl FnOnce(&mut ProfileLocalAi) -> R) -> R {
    SERVICE.with(|service| f(&mut service.borrow_mut()))
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileLocalAi;

// ------------------------------------------- حفظ دائم (موجة 9-B)

fn local_ai_pref_values_to_json(values: &LocalAiPrefValues) -> serde_json::Value {
    serde_json::json!({
        "booleans": values.booleans,
        "integers": values.integers,
        "lists": values.lists.iter()
            .map(|(name, items)| {
                (
                    name.clone(),
                    serde_json::Value::Array(
                        items.iter()
                            .map(|item| match item {
                                PrefValue::String(text) => {
                                    serde_json::Value::String(text.clone())
                                }
                                PrefValue::Other => serde_json::Value::Null,
                            })
                            .collect(),
                    ),
                )
            })
            .collect::<serde_json::Map<_, _>>(),
    })
}

fn local_ai_pref_values_from_json(state: &serde_json::Value) -> Option<LocalAiPrefValues> {
    use crate::profile_store::state_object;
    let mut values = LocalAiPrefValues::default();
    if let Some(booleans) = state_object(state, "booleans") {
        for (name, value) in booleans.iter().take(4096) {
            if let Some(value) = value.as_bool() {
                values.booleans.insert(name.clone(), value);
            }
        }
    }
    if let Some(integers) = state_object(state, "integers") {
        for (name, value) in integers.iter().take(4096) {
            if let Some(value) = value.as_i64().and_then(|value| i32::try_from(value).ok()) {
                values.integers.insert(name.clone(), value);
            }
        }
    }
    if let Some(lists) = state_object(state, "lists") {
        for (name, items) in lists.iter().take(4096) {
            if let Some(items) = items.as_array() {
                values.lists.insert(
                    name.clone(),
                    items
                        .iter()
                        .take(100_000)
                        .map(|item| match item.as_str() {
                            Some(text) => PrefValue::String(text.to_string()),
                            None => PrefValue::Other,
                        })
                        .collect(),
                );
            }
        }
    }
    Some(values)
}

impl crate::profile_store::PersistedProfileService for ProfileLocalAi {
    const SECTION: &'static str = "local_ai";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs الحالة المحلية والبروفايل (تفعيل ذكاء
        // محلي/كلام/قوائم سماح اتصال)؛ المسجّلون
        // وحالات المكوّنات والأحداث جلسة/مضيف.
        serde_json::json!({
            "local_state_prefs":
                local_ai_pref_values_to_json(&self.export_local_state_prefs()),
            "profile_prefs":
                local_ai_pref_values_to_json(&self.export_profile_prefs()),
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        let mut applied = 0;
        if let Some(values) = state.get("local_state_prefs") {
            if let Some(values) = local_ai_pref_values_from_json(values) {
                applied += values.booleans.len() + values.integers.len() + values.lists.len();
                self.import_local_state_prefs(values);
            }
        }
        if let Some(values) = state.get("profile_prefs") {
            if let Some(values) = local_ai_pref_values_from_json(values) {
                applied += values.booleans.len() + values.integers.len() + values.lists.len();
                self.import_profile_prefs(values);
            }
        }
        applied
    }
}
