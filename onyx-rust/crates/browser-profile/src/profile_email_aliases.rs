//! ProfileEmailAliases — طبقة المتصفح التي تملك مكوّن
//! email_aliases في البروفايل وتغذّيه بأحداث حقيقية
//! (حالة حساب، فتح إعدادات، إنشاء/تحديث/حذف اسم، نسخ
//! اسم). قبل هذه الموجة كانت جزر الإنتاج الثلاث
//! `buildflags` و`email_aliases_auth` و
//! `email_aliases_service` مترجمة بلا مستدعٍ تشغيلي في
//! shell (خريطة Graphify 2026-12-21). وحدة `test_utils`
//! اختبارية في الأصل فلا تُوصَل بالإنتاج هنا إطلاقًا.
//!
//! حدود صريحة (local-only): لا شبكة ولا وجهات Brave ولا
//! مفاتيحها في هذا الملف إطلاقًا — مفتاح خدمات Brave
//! الذي يمرر لمنشئ الخدمة المترجمة فارغ عمدًا، وأي
//! `EndpointRequest` تبنيه قرارات الخدمة يُسقَط عند
//! [`LocalOnlyRequestGate`] قبل أي إرسال ولا يخرج
//! للمنادي (ترويساته تحمل توكنًا فلا تُعرَض ولا
//! تُسجَّل). حد المصادقة المحلي
//! ([`LocalOnlyAuthentication`]) يحمل حالة الحساب التي
//! يبلّغها المضيف ويرجع خطأ توكن صريحًا لأن خدمة
//! حسابنا لم تقم بعد؛ فكل فعل خادمي (إنعاش/إنشاء/
//! تحديث/حذف) يرجع
//! [`EmailAliasesGate::NeedsOwnService`] بعد مرور
//! قرارات الجزيرتين فعلًا، بلا نجاح مدّعى وبلا اسم
//! مخترع. «مصادق» هنا حالة بريد محلية بلّغها المضيف،
//! لا جلسة خادمية مثبتة. الـprefs والـhistograms
//! والمخزن الأسبوعي في ذاكرة الجلسة؛ تصدير الـprefs
//! بـ[`ProfileEmailAliases::export_user_prefs`]
//! واستيرادها هو حد الحفظ الدائم الذي يوصله الأب بملف
//! البروفايل، وبلا توصيله لا نجاح دائم مدّعى. هذا
//! توصيل قرارات وحالة، لا ادعاء توأم: واجهة WebUI
//! ونقل mojo وخدمة الحساب وسيرفر الأسماء عيوب باقية.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use onyx_rust_email_aliases::bounds::{
    AccountState, DictValue, GetServiceTokenClientError, GetServiceTokenClientErrorCode,
    GetServiceTokenError, LoggedInState, LoggedOutState, PrefRegistrySimple, PrefService,
    PrefValue, ScopedDictPrefUpdate, Service, TokenResult, UmaHistogram, WeeklyStorage,
};
use onyx_rust_email_aliases::buildflags::enable_email_aliases;
use onyx_rust_email_aliases::email_aliases_auth::{
    Authentication, EmailAliasesAuth, GetServiceTokenCallback,
};
use onyx_rust_email_aliases::email_aliases_metrics::SettingsPageMethod;
use onyx_rust_email_aliases::email_aliases_mojom::{
    AliasUpdateData, AliasesAccountUpdate, AliasesUpdate, EmailAliasesServiceObserver,
};
use onyx_rust_email_aliases::email_aliases_service::{
    EmailAliasesService, EndpointRequest, RefreshDecision, UpdateAliasDecision,
};
use onyx_rust_email_aliases::pref_names;

/// مدخلات حد الربط لخدمة أسماء البروفايل المستعارة:
/// مدخلا بناء `buildflags` وقيمة feature الحالية عند
/// المضيف (`FeatureList` ربط Chromium؛ افتراضية
/// `kEmailAliases` مطفأة في الأصل فلا تُخترع هنا).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileEmailAliasesConfig {
    /// `is_ios` في `buildflags.gni`.
    pub is_ios: bool,
    /// `is_brave_origin_branded` في `buildflags.gni`.
    pub is_brave_origin_branded: bool,
    /// `FeatureList::IsEnabled(kEmailAliases)` الحالية.
    pub feature_enabled: bool,
}

// `is_ios` من `cfg!` لا افتراضية منطقية، فالاشتقاق
// كان سيكذب على بناء iOS.
#[allow(clippy::derivable_impls)]
impl Default for ProfileEmailAliasesConfig {
    fn default() -> Self {
        Self {
            is_ios: cfg!(target_os = "ios"),
            is_brave_origin_branded: false,
            feature_enabled: false,
        }
    }
}

/// بوابة كل فعل في هذه الخدمة: ما اكتمل محليًا، وما
/// حُجب وسبب حجبه، بلا نجاح خادمي مدّعى.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailAliasesGate {
    /// اكتمل القرار/الفعل محليًا بالكامل.
    LocalOnly,
    /// اشتقاق `enable_email_aliases` أطفأ المكوّن في
    /// هذا البناء؛ لا خدمة ولا مصادقة أصلًا.
    BuildDisabled,
    /// الـfeature مطفأة؛ منشئ الخدمة المترجمة يشترطها
    /// (`CHECK`) فلا تُبنى حتى تُفعَّل.
    FeatureDisabled,
    /// pref البروفايل `brave.email_aliases.enabled`
    /// مطفأ؛ الحالة المحلية تبقى والفعل الخادمي محجوب.
    PrefDisabled,
    /// لا بريد مصادقة محلي مبلغ من المضيف.
    NotAuthenticated,
    /// القرار مرّ بالجزيرتين والتنفيذ الخادمي يحتاج
    /// خدمة حساب/أسماء عندنا؛ لا اتصال بـBrave أبدًا.
    NeedsOwnService,
    /// بعد [`ProfileEmailAliases::shutdown`].
    Stopped,
}

/// نتيجة فعل واحد: البوابة وخطأ الخدمة المترجمة إن
/// أصدرته ونجاح فوري محلي إن قررته، بلا طلب شبكة
/// وبلا توكن في أي حقل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailAliasesOutcome {
    pub gate: EmailAliasesGate,
    /// رسالة خطأ كما أصدرتها قرارات الخدمة المترجمة.
    pub error: Option<String>,
    /// رد نجاح فوري قررته الخدمة محليًا (لا شيء
    /// يُحدَّث، أو تحديث ملاحظة بلا طلب) — لا يعني
    /// نجاحًا خادميًا حين البوابة `NeedsOwnService`.
    pub immediate_success: bool,
}

impl EmailAliasesOutcome {
    fn gated(gate: EmailAliasesGate) -> Self {
        Self {
            gate,
            error: None,
            immediate_success: false,
        }
    }
}

/// اسم مستعار مخزن محليًا كما يقرأه المضيف من pref
/// التخزين وملاحظاته، بلا ادعاء أنه من سيرفر حي.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailAliasSnapshot {
    pub email: String,
    pub note: Option<String>,
    pub domains: Option<Vec<String>>,
}

/// لقطة حالة الخدمة للمضيف/صفحة الإعدادات.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEmailAliasesSnapshot {
    pub build_enabled: bool,
    pub feature_enabled: bool,
    pub pref_enabled: bool,
    /// بريد محلي مبلغ من المضيف؛ فارغ = غير مصادق.
    pub auth_email: String,
    pub authenticated: bool,
    pub should_show_promo: bool,
    pub settings_opened: bool,
    /// عدد الأسماء في pref التخزين المحلي.
    pub cached_alias_count: usize,
    /// آخر تحديث بلّغه مراقب الخدمة (أسماء أو خطأ).
    pub last_update: Option<AliasesUpdate>,
    /// آخر حد أقصى بلّغه مراقب الحساب.
    pub max_aliases_count: Option<u32>,
    /// طلبات بنتها الخدمة وأسقطتها البوابة المحلية.
    pub blocked_requests: usize,
    /// طلبات توكن وصلت حد المصادقة المحلي.
    pub token_requests: usize,
    /// عينات histograms المحلية (اسم، عينة) بترتيبها؛
    /// لا رفع UMA/P3A.
    pub histogram_samples: Vec<(String, i32)>,
}

// ------------------------------------------------------------ حدود المضيف

/// خدمة prefs البروفايل المحلية بحدّي
/// `PrefRegistrySimple`/`PrefService` المترجمين في
/// كريت email-aliases: افتراضيات مسجلة وقيم مستخدم
/// قابلة للتصدير/الاستيراد. نظير الاختبار داخل الكريت
/// خاص باختباراته، فهذه نسخة المضيف الحقيقية.
#[derive(Debug, Default)]
pub struct EmailAliasesPrefService {
    defaults: BTreeMap<String, PrefValue>,
    user: BTreeMap<String, PrefValue>,
}

impl EmailAliasesPrefService {
    fn value(&self, path: &str) -> Option<&PrefValue> {
        self.user.get(path).or_else(|| self.defaults.get(path))
    }
    /// قيم المستخدم فقط، للحفظ الدائم عند المضيف.
    pub fn export_user_values(&self) -> BTreeMap<String, PrefValue> {
        self.user.clone()
    }
    /// استيراد قيم مستخدم محفوظة سابقًا.
    pub fn import_user_values(&mut self, values: BTreeMap<String, PrefValue>) {
        self.user.extend(values);
    }
}

impl PrefRegistrySimple for EmailAliasesPrefService {
    fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
        self.defaults
            .entry(path.to_string())
            .or_insert(PrefValue::Boolean(default_value));
    }
    fn register_list_pref(&mut self, path: &str) {
        self.defaults
            .entry(path.to_string())
            .or_insert(PrefValue::List(Vec::new()));
    }
    fn register_dictionary_pref(&mut self, path: &str, _syncable: bool) {
        self.defaults
            .entry(path.to_string())
            .or_insert(PrefValue::Dict(DictValue::new()));
    }
}

impl PrefService for EmailAliasesPrefService {
    fn get_boolean(&self, path: &str) -> bool {
        matches!(self.value(path), Some(PrefValue::Boolean(true)))
    }
    fn set_boolean(&mut self, path: &str, value: bool) {
        self.user
            .insert(path.to_string(), PrefValue::Boolean(value));
    }
    fn get_dict(&self, path: &str) -> DictValue {
        match self.value(path) {
            Some(PrefValue::Dict(dict)) => dict.clone(),
            _ => DictValue::new(),
        }
    }
    fn set_dict(&mut self, path: &str, value: DictValue) {
        self.user.insert(path.to_string(), PrefValue::Dict(value));
    }
    fn get_list(&self, path: &str) -> Vec<PrefValue> {
        match self.value(path) {
            Some(PrefValue::List(list)) => list.clone(),
            _ => Vec::new(),
        }
    }
    fn set_list(&mut self, path: &str, value: Vec<PrefValue>) {
        self.user.insert(path.to_string(), PrefValue::List(value));
    }
    fn clear_pref(&mut self, path: &str) {
        self.user.remove(path);
    }
    fn scoped_dict_pref_update(&mut self, path: &str) -> ScopedDictPrefUpdate<'_, Self> {
        ScopedDictPrefUpdate::new(self, path)
    }
}

/// مسجّل histograms محلي بمقبض مشترك: الخدمة المترجمة
/// تملك نسخة والمضيف يقرأ العينات من المقبض نفسه،
/// بلا أي وجهة إرسال.
#[derive(Debug, Clone, Default)]
pub struct LocalEmailAliasesHistogram {
    samples: Rc<RefCell<Vec<(String, i32)>>>,
}

impl UmaHistogram for LocalEmailAliasesHistogram {
    fn uma_histogram_enumeration(&mut self, name: &str, sample: i32) {
        self.samples.borrow_mut().push((name.to_string(), sample));
    }
    fn uma_histogram_exact_linear(&mut self, name: &str, sample: i32, _boundary: i32) {
        self.samples.borrow_mut().push((name.to_string(), sample));
    }
}

/// مخزن نسخ أسبوعي بمقبض مشترك يعيش عبر إعادة بناء
/// الخدمة عند قلب الـfeature. مجموع جلسة فقط: النافذة
/// الزمنية والحفظ في pref ربط مكوّن مجاور لم يقم،
/// فلا ادعاء أسبوع حقيقي.
#[derive(Debug, Clone, Default)]
struct LocalWeeklyStorage {
    sum: Rc<RefCell<u64>>,
}

impl WeeklyStorage for LocalWeeklyStorage {
    fn add_delta(&mut self, delta: u64) {
        *self.sum.borrow_mut() += delta;
    }
    fn get_weekly_sum(&self) -> u64 {
        *self.sum.borrow()
    }
}

#[derive(Debug, Default)]
struct AuthBoundaryState {
    observers_added: usize,
    token_requests: Vec<Service>,
}

/// حد `brave_account::mojom::Authentication` عند
/// المضيف: مربوط محليًا ليحمل حالة الحساب المبلغة،
/// وطلب التوكن يرجع خطأ عميل `kUnexpected` صريحًا —
/// نفس فرع جزيرة المصادقة عند غياب الارتباط — لأن
/// خدمة حسابنا لم تقم؛ لا توكن مخترع ولا خدمة Brave
/// تُطلب. الرد متزامن هنا؛ حد mojo غير المتزامن عيب
/// ربط باقٍ.
struct LocalOnlyAuthentication {
    bound: bool,
    state: Rc<RefCell<AuthBoundaryState>>,
}

impl Authentication for LocalOnlyAuthentication {
    fn is_bound(&self) -> bool {
        self.bound
    }
    fn add_observer(&mut self) {
        self.state.borrow_mut().observers_added += 1;
    }
    fn get_service_token(&mut self, service: Service, callback: GetServiceTokenCallback) {
        self.state.borrow_mut().token_requests.push(service);
        callback(Err(GetServiceTokenError::ClientError(
            GetServiceTokenClientError {
                error_code: GetServiceTokenClientErrorCode::Unexpected,
            },
        )));
    }
}

/// بوابة الطلبات المحلية: تستقبل ما تبنيه قرارات
/// الخدمة المترجمة وتسقطه فورًا. وجودها هو ما يجعل
/// حضور «مصنع تحميل» عند منشئ الخدمة صادقًا بمعنى
/// حد مضيف يستقبل الطلب، لا بمعنى شبكة: لا إرسال ولا
/// وجهة ولا مفتاح Brave، والطلب لا يُحفظ ولا يُسجَّل
/// لأن ترويساته تحمل توكنًا.
#[derive(Debug, Default)]
struct LocalOnlyRequestGate {
    blocked_requests: usize,
}

impl LocalOnlyRequestGate {
    fn block<Body>(&mut self, request: EndpointRequest<Body>) -> EmailAliasesGate {
        drop(request);
        self.blocked_requests += 1;
        EmailAliasesGate::NeedsOwnService
    }
}

#[derive(Debug, Default)]
struct ObserverState {
    last_update: Option<AliasesUpdate>,
    max_aliases_count: Option<u32>,
    updates: usize,
}

/// مراقب خدمة المضيف: آخر تحديثات الخدمة المترجمة
/// كما بلّغتها، لصفحة الإعدادات/اللقطة.
struct ShellAliasesObserver(Rc<RefCell<ObserverState>>);

impl EmailAliasesServiceObserver for ShellAliasesObserver {
    fn on_aliases_updated(&mut self, update: AliasesUpdate) {
        let mut state = self.0.borrow_mut();
        state.updates += 1;
        state.last_update = Some(update);
    }
    fn on_aliases_account_updated(&mut self, update: AliasesAccountUpdate) {
        self.0.borrow_mut().max_aliases_count = Some(update.max_aliases_count);
    }
}

type ShellEmailAliasesService =
    EmailAliasesService<EmailAliasesPrefService, LocalEmailAliasesHistogram, LocalWeeklyStorage>;

// ------------------------------------------------------------ خدمة البروفايل

/// خدمة أسماء البروفايل المستعارة: تملك جزيرتي
/// المصادقة والخدمة وحالتهما، وتستقبل أحداث المضيف.
/// تُبنى الخدمة والمصادقة معًا فقط حين اشتقاق البناء
/// والـfeature مفعّلان كما يشترط منشئ الأصل؛ قلب
/// الـfeature يهدمهما ويعيد بناءهما مع حفظ الـprefs.
pub struct ProfileEmailAliases {
    config: ProfileEmailAliasesConfig,
    stopped: bool,
    /// prefs بانتظار بناء الخدمة (feature مطفأة) أو
    /// مسترجعة بعد هدمها.
    pending_prefs: Option<EmailAliasesPrefService>,
    service: Option<ShellEmailAliasesService>,
    auth: Option<EmailAliasesAuth<LocalOnlyAuthentication>>,
    auth_boundary: Rc<RefCell<AuthBoundaryState>>,
    /// عدّاد نداءات `on_changed` من جزيرة المصادقة؛
    /// المضيف يقارنه قبل الحدث وبعده ليغذّي الخدمة
    /// بـ`on_auth_changed` كما يفعل ربط الأصل.
    auth_changes: Rc<RefCell<usize>>,
    histogram: LocalEmailAliasesHistogram,
    weekly: LocalWeeklyStorage,
    request_gate: LocalOnlyRequestGate,
    observer_state: Rc<RefCell<ObserverState>>,
    settings_opened: bool,
    /// تسجيل الخدمة التابعة عند هذا المضيف (حد
    /// `dependent_service_registrar`): سجل محلي فقط.
    dependent_service_registered: bool,
}

impl std::fmt::Debug for ProfileEmailAliases {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileEmailAliases")
            .field("config", &self.config)
            .field("service_present", &self.service.is_some())
            .field("settings_opened", &self.settings_opened)
            .finish_non_exhaustive()
    }
}

impl Default for ProfileEmailAliases {
    fn default() -> Self {
        Self::new(ProfileEmailAliasesConfig::default())
    }
}

impl ProfileEmailAliases {
    pub fn new(config: ProfileEmailAliasesConfig) -> Self {
        let mut profile = Self {
            config,
            stopped: false,
            pending_prefs: None,
            service: None,
            auth: None,
            auth_boundary: Rc::new(RefCell::new(AuthBoundaryState::default())),
            auth_changes: Rc::new(RefCell::new(0)),
            histogram: LocalEmailAliasesHistogram::default(),
            weekly: LocalWeeklyStorage::default(),
            request_gate: LocalOnlyRequestGate::default(),
            observer_state: Rc::new(RefCell::new(ObserverState::default())),
            settings_opened: false,
            dependent_service_registered: false,
        };
        profile.ensure_service();
        profile
    }

    /// اشتقاق جزيرة `buildflags` على مدخلي البناء.
    pub fn build_enabled(&self) -> bool {
        enable_email_aliases(self.config.is_ios, self.config.is_brave_origin_branded)
    }

    fn gate_without_service(&self) -> EmailAliasesGate {
        if self.stopped {
            EmailAliasesGate::Stopped
        } else if !self.build_enabled() {
            EmailAliasesGate::BuildDisabled
        } else {
            EmailAliasesGate::FeatureDisabled
        }
    }

    /// بناء المصادقة والخدمة إن سمح البناء والـfeature
    /// ولم يكونا مبنيين. حضور الحدود عند المنشئ صادق
    /// بمعانيها المحلية الموثقة في رأس الملف: مصادقة
    /// محلية مربوطة، مسجّل خدمة تابعة هو هذا المضيف،
    /// وبوابة طلبات تسقط ولا ترسل؛ ومفتاح خدمات Brave
    /// فارغ عمدًا.
    fn ensure_service(&mut self) {
        if self.stopped || self.service.is_some() {
            return;
        }
        if !self.build_enabled() || !self.config.feature_enabled {
            return;
        }
        if self.auth.is_none() {
            let changes = Rc::clone(&self.auth_changes);
            self.auth = Some(EmailAliasesAuth::new(
                Some(LocalOnlyAuthentication {
                    bound: true,
                    state: Rc::clone(&self.auth_boundary),
                }),
                Some(Box::new(move || {
                    *changes.borrow_mut() += 1;
                })),
            ));
        }
        let mut prefs = self.pending_prefs.take().unwrap_or_default();
        ShellEmailAliasesService::register_profile_prefs(&mut prefs);
        self.dependent_service_registered = true;
        self.service = Some(EmailAliasesService::new(
            self.config.feature_enabled,
            self.auth.is_some(),
            self.dependent_service_registered,
            true, // LocalOnlyRequestGate present; never sends.
            prefs,
            self.histogram.clone(),
            self.weekly.clone(),
            String::new(), // No Brave services key, ever.
        ));
    }

    /// هدم الخدمة والمصادقة مع استرجاع الـprefs
    /// (تصدير ثم إعادة استيراد) حتى لا يضيع التخزين
    /// المحلي عند قلب الـfeature أو الإيقاف.
    fn teardown_service(&mut self) {
        if let Some(mut service) = self.service.take() {
            service.shutdown();
            let exported = service.pref_service().export_user_values();
            let mut prefs = EmailAliasesPrefService::default();
            ShellEmailAliasesService::register_profile_prefs(&mut prefs);
            prefs.import_user_values(exported);
            self.pending_prefs = Some(prefs);
        }
        self.auth = None;
        self.settings_opened = false;
        self.dependent_service_registered = false;
    }

    /// حدث قلب الـfeature عند المضيف.
    pub fn set_feature_enabled(&mut self, enabled: bool) -> EmailAliasesOutcome {
        if self.stopped {
            return EmailAliasesOutcome::gated(EmailAliasesGate::Stopped);
        }
        self.config.feature_enabled = enabled;
        if enabled {
            self.ensure_service();
            if self.service.is_some() {
                EmailAliasesOutcome::gated(EmailAliasesGate::LocalOnly)
            } else {
                EmailAliasesOutcome::gated(self.gate_without_service())
            }
        } else {
            self.teardown_service();
            EmailAliasesOutcome::gated(EmailAliasesGate::FeatureDisabled)
        }
    }

    /// إيقاف خدمة البروفايل (`Shutdown` في الأصل:
    /// مسح المراقبين والـreceivers وتسجيل الخدمة
    /// التابعة) مع حفظ الـprefs للتصدير.
    pub fn shutdown(&mut self) {
        self.teardown_service();
        self.stopped = true;
    }

    // ------------------------------------------------ prefs محلية

    fn pref_service(&self) -> Option<&EmailAliasesPrefService> {
        match &self.service {
            Some(service) => Some(service.pref_service()),
            None => self.pending_prefs.as_ref(),
        }
    }

    /// هل pref البروفايل مفعّل (افتراضيته `true` في
    /// تسجيل الخدمة المترجمة قبل بنائها أيضًا).
    pub fn pref_enabled(&self) -> bool {
        match self.pref_service() {
            Some(prefs) => prefs.get_boolean(pref_names::EMAIL_ALIASES_ENABLED),
            None => true,
        }
    }

    /// حدث قلب مفتاح الإعدادات في البروفايل.
    pub fn set_pref_enabled(&mut self, enabled: bool) {
        if let Some(service) = &mut self.service {
            service
                .pref_service_mut()
                .set_boolean(pref_names::EMAIL_ALIASES_ENABLED, enabled);
        } else {
            let prefs = self.pending_prefs.get_or_insert_with(|| {
                let mut prefs = EmailAliasesPrefService::default();
                ShellEmailAliasesService::register_profile_prefs(&mut prefs);
                prefs
            });
            prefs.set_boolean(pref_names::EMAIL_ALIASES_ENABLED, enabled);
        }
    }

    /// تصدير قيم prefs المستخدم للحفظ الدائم عند الأب.
    pub fn export_user_prefs(&self) -> BTreeMap<String, PrefValue> {
        self.pref_service()
            .map(|prefs| prefs.export_user_values())
            .unwrap_or_default()
    }

    /// استيراد قيم prefs محفوظة (قبل بناء الخدمة أو
    /// بعده على حد سواء).
    pub fn import_user_prefs(&mut self, values: BTreeMap<String, PrefValue>) {
        if let Some(service) = &mut self.service {
            service.pref_service_mut().import_user_values(values);
        } else {
            let prefs = self.pending_prefs.get_or_insert_with(|| {
                let mut prefs = EmailAliasesPrefService::default();
                ShellEmailAliasesService::register_profile_prefs(&mut prefs);
                prefs
            });
            prefs.import_user_values(values);
        }
    }

    // ------------------------------------------------ مصادقة محلية

    /// حدث تغير حالة الحساب من المضيف: يغذّي جزيرة
    /// المصادقة، ونداء `on_changed` منها يغذّي الخدمة
    /// بـ`on_auth_changed` (مسح التخزين عند الخروج،
    /// تعليم الـpromo عند الدخول) ثم قرار الإنعاش.
    pub fn on_account_state_changed(&mut self, state: AccountState) -> EmailAliasesOutcome {
        let Some(auth) = &mut self.auth else {
            return EmailAliasesOutcome::gated(self.gate_without_service());
        };
        let before = *self.auth_changes.borrow();
        auth.on_account_state_changed(Some(state));
        self.after_auth_changed(before)
    }

    /// راحة للمضيف: دخول محلي مبلغ ببريد.
    pub fn on_logged_in(&mut self, email: &str) -> EmailAliasesOutcome {
        self.on_account_state_changed(AccountState::LoggedIn(LoggedInState {
            email: email.to_string(),
            has_verification: false,
        }))
    }

    /// راحة للمضيف: خروج محلي مبلغ.
    pub fn on_logged_out(&mut self) -> EmailAliasesOutcome {
        self.on_account_state_changed(AccountState::LoggedOut(LoggedOutState::default()))
    }

    /// حدث انفصال حد المصادقة (`OnDisconnect` في
    /// الجزيرة: مسح البريد وإشعار التغير).
    pub fn on_authentication_disconnected(&mut self) -> EmailAliasesOutcome {
        let Some(auth) = &mut self.auth else {
            return EmailAliasesOutcome::gated(self.gate_without_service());
        };
        let before = *self.auth_changes.borrow();
        auth.on_disconnect();
        self.after_auth_changed(before)
    }

    /// حدث عودة حد المصادقة بعد انفصال: جزيرة مصادقة
    /// جديدة بلا بريد حتى يبلّغ المضيف حالة الحساب.
    pub fn on_authentication_reconnected(&mut self) -> EmailAliasesOutcome {
        if self.service.is_none() {
            return EmailAliasesOutcome::gated(self.gate_without_service());
        }
        let changes = Rc::clone(&self.auth_changes);
        self.auth = Some(EmailAliasesAuth::new(
            Some(LocalOnlyAuthentication {
                bound: true,
                state: Rc::clone(&self.auth_boundary),
            }),
            Some(Box::new(move || {
                *changes.borrow_mut() += 1;
            })),
        ));
        EmailAliasesOutcome::gated(EmailAliasesGate::LocalOnly)
    }

    fn after_auth_changed(&mut self, changes_before: usize) -> EmailAliasesOutcome {
        if *self.auth_changes.borrow() == changes_before {
            return EmailAliasesOutcome::gated(EmailAliasesGate::LocalOnly);
        }
        let auth_email = self
            .auth
            .as_ref()
            .map(|auth| auth.get_auth_email().to_string())
            .unwrap_or_default();
        let Some(service) = &mut self.service else {
            return EmailAliasesOutcome::gated(self.gate_without_service());
        };
        let decision = service.on_auth_changed(&auth_email);
        self.drive_refresh(decision)
    }

    pub fn auth_email(&self) -> &str {
        self.auth
            .as_ref()
            .map(|auth| auth.get_auth_email())
            .unwrap_or("")
    }

    pub fn is_authenticated(&self) -> bool {
        self.auth
            .as_ref()
            .is_some_and(|auth| auth.is_authenticated())
    }

    /// طلب توكن عبر جزيرة المصادقة؛ الرد المحلي
    /// متزامن، وغيابه (حد مستقبلي غير متزامن) يقرأ
    /// `None` فيحجب الفعل بـ`NeedsOwnService`.
    fn request_token(&mut self) -> Option<TokenResult> {
        let auth = self.auth.as_mut()?;
        let sink: Rc<RefCell<Option<TokenResult>>> = Rc::new(RefCell::new(None));
        let capture = Rc::clone(&sink);
        auth.get_service_token(Box::new(move |result| {
            *capture.borrow_mut() = Some(result);
        }));
        let result = sink.borrow_mut().take();
        result
    }

    // ------------------------------------------------ أفعال الخدمة

    /// تنفيذ قرار إنعاش أصدرته الخدمة: بلا مراقبين
    /// اكتمل محليًا؛ بطلب توكن يمر بجزيرة المصادقة ثم
    /// `refresh_aliases_with_token`، وخطأ التوكن يبلّغ
    /// المراقبين كما الأصل، وأي طلب مبني تسقطه
    /// البوابة. الـpref المطفأ يحجب قبل التوكن.
    fn drive_refresh(&mut self, decision: RefreshDecision) -> EmailAliasesOutcome {
        match decision {
            RefreshDecision::NoObservers => EmailAliasesOutcome::gated(EmailAliasesGate::LocalOnly),
            RefreshDecision::RequestToken => {
                if !self.pref_enabled() {
                    return EmailAliasesOutcome::gated(EmailAliasesGate::PrefDisabled);
                }
                let Some(token) = self.request_token() else {
                    return EmailAliasesOutcome::gated(EmailAliasesGate::NeedsOwnService);
                };
                let Some(service) = &mut self.service else {
                    return EmailAliasesOutcome::gated(self.gate_without_service());
                };
                match service.refresh_aliases_with_token(token) {
                    Some(request) => EmailAliasesOutcome::gated(self.request_gate.block(request)),
                    None => EmailAliasesOutcome::gated(EmailAliasesGate::NeedsOwnService),
                }
            }
        }
    }

    /// حدث فتح صفحة إعدادات الأسماء: ربط الواجهة
    /// وإضافة مراقب المضيف مرة واحدة (إضافته تنعش كما
    /// الأصل) وتسجيل طريقة الوصول في المقاييس المحلية.
    pub fn on_settings_opened(&mut self, method: SettingsPageMethod) -> EmailAliasesOutcome {
        if self.service.is_none() {
            return EmailAliasesOutcome::gated(self.gate_without_service());
        }
        if !self.pref_enabled() {
            return EmailAliasesOutcome::gated(EmailAliasesGate::PrefDisabled);
        }
        let first_open = !self.settings_opened;
        self.settings_opened = true;
        let decision = {
            let service = self.service.as_mut().expect("service checked above");
            service.bind_interface();
            if first_open {
                service.add_observer(Box::new(ShellAliasesObserver(Rc::clone(
                    &self.observer_state,
                ))))
            } else {
                service.refresh_aliases()
            }
        };
        // مقياس طريقة الوصول مرة واحدة بقرار الجزيرة؛
        // الـprefs والـhistogram بمقابض منفصلة عن
        // الخدمة حتى لا تتزاحم الاستعارات.
        let mut histogram = self.histogram.clone();
        if let Some(service) = &mut self.service {
            let mut prefs = EmailAliasesPrefService::default();
            std::mem::swap(&mut prefs, service.pref_service_mut());
            service
                .metrics()
                .record_settings_page_navigation(&mut prefs, &mut histogram, method);
            std::mem::swap(&mut prefs, service.pref_service_mut());
        }
        self.drive_refresh(decision)
    }

    /// حدث إنعاش صريح من صفحة الإعدادات/المضيف.
    pub fn refresh_aliases(&mut self) -> EmailAliasesOutcome {
        let Some(service) = &self.service else {
            return EmailAliasesOutcome::gated(self.gate_without_service());
        };
        let decision = service.refresh_aliases();
        self.drive_refresh(decision)
    }

    fn server_action_gate(&self) -> Option<EmailAliasesGate> {
        if self.service.is_none() {
            Some(self.gate_without_service())
        } else if !self.pref_enabled() {
            Some(EmailAliasesGate::PrefDisabled)
        } else if !self.is_authenticated() {
            Some(EmailAliasesGate::NotAuthenticated)
        } else {
            None
        }
    }

    /// حدث طلب إنشاء اسم: قرار التوكن ثم بناء الطلب
    /// في الخدمة المترجمة؛ لا اسم يرجع أبدًا حتى تقوم
    /// خدمتنا، فالنتيجة بوابة وخطأ الخدمة إن أصدرته.
    pub fn generate_alias(&mut self) -> EmailAliasesOutcome {
        if let Some(gate) = self.server_action_gate() {
            return EmailAliasesOutcome::gated(gate);
        }
        let Some(token) = self.request_token() else {
            return EmailAliasesOutcome::gated(EmailAliasesGate::NeedsOwnService);
        };
        let Some(service) = &self.service else {
            return EmailAliasesOutcome::gated(self.gate_without_service());
        };
        match service.generate_alias_with_token(token) {
            Ok(request) => EmailAliasesOutcome::gated(self.request_gate.block(request)),
            Err(error) => EmailAliasesOutcome {
                gate: EmailAliasesGate::NeedsOwnService,
                error: Some(error),
                immediate_success: false,
            },
        }
    }

    /// حدث تحديث اسم (حالة/ملاحظة/نطاقات): «لا شيء
    /// يُحدَّث» نجاح محلي فوري بقرار الخدمة؛ غيره يمر
    /// بالتوكن كما الأصل — ومنه كتابة الملاحظة المحلية
    /// مقترنة بنجاح التوكن في الأصل، فبلا خدمتنا لا
    /// تُكتب ولا يُدّعى كتابتها.
    pub fn update_alias(
        &mut self,
        alias_email: &str,
        active: Option<bool>,
        note: Option<String>,
        domains: Option<Vec<String>>,
    ) -> EmailAliasesOutcome {
        if let Some(gate) = self.server_action_gate() {
            return EmailAliasesOutcome::gated(gate);
        }
        let update_data = AliasUpdateData {
            active,
            note,
            domains,
        };
        let decision = {
            let Some(service) = &self.service else {
                return EmailAliasesOutcome::gated(self.gate_without_service());
            };
            service.update_alias(&update_data)
        };
        if decision == UpdateAliasDecision::NothingToUpdate {
            return EmailAliasesOutcome {
                gate: EmailAliasesGate::LocalOnly,
                error: None,
                immediate_success: true,
            };
        }
        let Some(token) = self.request_token() else {
            return EmailAliasesOutcome::gated(EmailAliasesGate::NeedsOwnService);
        };
        let outcome = {
            let Some(service) = &mut self.service else {
                return EmailAliasesOutcome::gated(self.gate_without_service());
            };
            service.update_alias_with_token(alias_email, &update_data, token)
        };
        if let Some(request) = outcome.request {
            self.request_gate.block(request);
        }
        if let Some(decision) = outcome.refresh {
            self.drive_refresh(decision);
        }
        EmailAliasesOutcome {
            gate: EmailAliasesGate::NeedsOwnService,
            error: outcome.error,
            immediate_success: outcome.immediate_success,
        }
    }

    /// حدث حذف اسم: يمر بالتوكن كما الأصل؛ حذف
    /// الملاحظة المحلية مقترن بنجاح التوكن هناك فلا
    /// يحدث بلا خدمتنا.
    pub fn delete_alias(&mut self, alias_email: &str) -> EmailAliasesOutcome {
        if let Some(gate) = self.server_action_gate() {
            return EmailAliasesOutcome::gated(gate);
        }
        let Some(token) = self.request_token() else {
            return EmailAliasesOutcome::gated(EmailAliasesGate::NeedsOwnService);
        };
        let result = {
            let Some(service) = &mut self.service else {
                return EmailAliasesOutcome::gated(self.gate_without_service());
            };
            service.delete_alias_with_token(alias_email, token)
        };
        match result {
            Ok(request) => EmailAliasesOutcome::gated(self.request_gate.block(request)),
            Err(error) => EmailAliasesOutcome {
                gate: EmailAliasesGate::NeedsOwnService,
                error: Some(error),
                immediate_success: false,
            },
        }
    }

    // ------------------------------------------------ حالة محلية ومقاييس

    /// الأسماء المخزنة محليًا بملاحظاتها بقرار الخدمة
    /// المترجمة؛ فارغة بلا خدمة مبنية.
    pub fn cached_aliases(&mut self) -> Vec<EmailAliasSnapshot> {
        let Some(service) = &mut self.service else {
            return Vec::new();
        };
        service
            .get_cached_aliases()
            .into_iter()
            .map(|alias| EmailAliasSnapshot {
                email: alias.email,
                note: alias.note,
                domains: alias.domains,
            })
            .collect()
    }

    pub fn should_show_promo(&self) -> bool {
        self.service
            .as_ref()
            .is_some_and(|service| service.should_show_promo())
    }

    /// حدث ظهور الـpromo للمستخدم.
    pub fn mark_promo_shown(&mut self) {
        if let Some(service) = &mut self.service {
            service.mark_promo_shown();
        }
    }

    /// حدث نسخ اسم للحافظة: مقياس محلي فقط.
    pub fn on_alias_copied(&mut self) {
        let mut histogram = self.histogram.clone();
        if let Some(service) = &mut self.service {
            service.metrics().on_alias_copied(&mut histogram);
        }
    }

    /// لقطة الحالة للمضيف.
    pub fn snapshot(&self) -> ProfileEmailAliasesSnapshot {
        let cached_alias_count = self
            .pref_service()
            .map(|prefs| {
                prefs
                    .get_list(pref_names::CACHED_ALIASES)
                    .iter()
                    .filter(|value| value.get_if_string().is_some())
                    .count()
            })
            .unwrap_or(0);
        let observer = self.observer_state.borrow();
        ProfileEmailAliasesSnapshot {
            build_enabled: self.build_enabled(),
            feature_enabled: self.config.feature_enabled,
            pref_enabled: self.pref_enabled(),
            auth_email: self.auth_email().to_string(),
            authenticated: self.is_authenticated(),
            should_show_promo: self.should_show_promo(),
            settings_opened: self.settings_opened,
            cached_alias_count,
            last_update: observer.last_update.clone(),
            max_aliases_count: observer.max_aliases_count,
            blocked_requests: self.request_gate.blocked_requests,
            token_requests: self.auth_boundary.borrow().token_requests.len(),
            histogram_samples: self.histogram.samples.borrow().clone(),
        }
    }
}

thread_local! {
    /// خدمة بروفايل على خيط الواجهة: حدودها المترجمة `Rc`
    /// فلا تدخل حالة `Send` العامة في `LinkedCrates`.
    static SERVICE: RefCell<ProfileEmailAliases> = RefCell::new(ProfileEmailAliases::default());
}

/// وصول خدمة خيط الواجهة من `LinkedCrates`/المضيف.
pub fn with_service<R>(f: impl FnOnce(&mut ProfileEmailAliases) -> R) -> R {
    SERVICE.with(|service| f(&mut service.borrow_mut()))
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileEmailAliases;

// ------------------------------------------- حفظ دائم (موجة 9-B)

fn email_pref_value_to_json(value: &PrefValue) -> serde_json::Value {
    match value {
        PrefValue::Boolean(value) => serde_json::Value::Bool(*value),
        PrefValue::String(value) => serde_json::Value::String(value.clone()),
        PrefValue::List(items) => {
            serde_json::Value::Array(items.iter().map(email_pref_value_to_json).collect())
        }
        PrefValue::Dict(dict) => serde_json::Value::Object(
            dict.iter()
                .map(|(key, value)| (key.clone(), email_pref_value_to_json(value)))
                .collect(),
        ),
        PrefValue::Other => serde_json::Value::Null,
    }
}

fn email_pref_value_from_json(value: &serde_json::Value) -> PrefValue {
    match value {
        serde_json::Value::Bool(value) => PrefValue::Boolean(*value),
        serde_json::Value::String(value) => PrefValue::String(value.clone()),
        serde_json::Value::Array(items) => PrefValue::List(
            items
                .iter()
                .take(100_000)
                .map(email_pref_value_from_json)
                .collect(),
        ),
        serde_json::Value::Object(map) => {
            let mut dict = DictValue::new();
            for (key, child) in map.iter().take(100_000) {
                dict.set(key.clone(), email_pref_value_from_json(child));
            }
            PrefValue::Dict(dict)
        }
        _ => PrefValue::Other,
    }
}

impl crate::profile_store::PersistedProfileService for ProfileEmailAliases {
    const SECTION: &'static str = "email_aliases";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs (منها الأسماء المخزنة محليًا) وعينات
        // histograms ومجموع الأسبوع وعدّادات البوابة.
        // حالة المصادقة/البريد جلسة حساب لا تُحفظ،
        // ولا توكن عندنا أصلًا.
        serde_json::json!({
            "prefs": self.export_user_prefs().iter()
                .map(|(name, value)| (name.clone(), email_pref_value_to_json(value)))
                .collect::<serde_json::Map<_, _>>(),
            "histogram_samples": self.histogram.samples.borrow().clone(),
            "weekly_sum": *self.weekly.sum.borrow(),
            "settings_opened": self.settings_opened,
            "max_aliases_count": self.observer_state.borrow().max_aliases_count,
            "blocked_requests": self.request_gate.blocked_requests,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_array, state_bool, state_object, state_u64};
        let mut applied = 0;
        if let Some(prefs) = state_object(state, "prefs") {
            let values: BTreeMap<String, PrefValue> = prefs
                .iter()
                .take(4096)
                .map(|(name, value)| (name.clone(), email_pref_value_from_json(value)))
                .collect();
            applied += values.len();
            self.import_user_prefs(values);
        }
        if let Some(samples) = state_array(state, "histogram_samples") {
            *self.histogram.samples.borrow_mut() = samples
                .iter()
                .take(100_000)
                .filter_map(|sample| {
                    let pair = sample.as_array()?;
                    Some((
                        pair.first()?.as_str()?.to_string(),
                        i32::try_from(pair.get(1)?.as_i64()?).ok()?,
                    ))
                })
                .collect();
            applied += 1;
        }
        if let Some(sum) = state_u64(state, "weekly_sum") {
            *self.weekly.sum.borrow_mut() = sum;
            applied += 1;
        }
        if let Some(opened) = state_bool(state, "settings_opened") {
            self.settings_opened = opened;
            applied += 1;
        }
        if state.get("max_aliases_count").is_some() {
            self.observer_state.borrow_mut().max_aliases_count =
                state_u64(state, "max_aliases_count").and_then(|value| u32::try_from(value).ok());
            applied += 1;
        }
        if let Some(blocked) = state_u64(state, "blocked_requests") {
            if let Ok(blocked) = usize::try_from(blocked) {
                self.request_gate.blocked_requests = blocked;
                applied += 1;
            }
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled_profile() -> ProfileEmailAliases {
        ProfileEmailAliases::new(ProfileEmailAliasesConfig {
            is_ios: false,
            is_brave_origin_branded: false,
            feature_enabled: true,
        })
    }

    #[test]
    fn buildflags_gate_blocks_service_construction() {
        for config in [
            ProfileEmailAliasesConfig {
                is_ios: true,
                is_brave_origin_branded: false,
                feature_enabled: true,
            },
            ProfileEmailAliasesConfig {
                is_ios: false,
                is_brave_origin_branded: true,
                feature_enabled: true,
            },
        ] {
            let mut profile = ProfileEmailAliases::new(config);
            assert!(!profile.build_enabled());
            assert_eq!(
                profile.on_logged_in("user@example.com").gate,
                EmailAliasesGate::BuildDisabled
            );
            assert_eq!(
                profile.generate_alias().gate,
                EmailAliasesGate::BuildDisabled
            );
            assert!(!profile.snapshot().authenticated);
        }
    }

    #[test]
    fn feature_disabled_until_host_enables_it() {
        let mut profile = ProfileEmailAliases::new(ProfileEmailAliasesConfig {
            feature_enabled: false,
            ..ProfileEmailAliasesConfig::default()
        });
        assert_eq!(
            profile.on_logged_in("user@example.com").gate,
            EmailAliasesGate::FeatureDisabled
        );
        // الـprefs تُضبط قبل بناء الخدمة وتبقى بعدها.
        profile.set_pref_enabled(false);
        assert_eq!(
            profile.set_feature_enabled(true).gate,
            EmailAliasesGate::LocalOnly
        );
        assert!(!profile.pref_enabled());
        assert_eq!(
            profile
                .on_settings_opened(SettingsPageMethod::ManualNavigation)
                .gate,
            EmailAliasesGate::PrefDisabled
        );
        profile.set_pref_enabled(true);
        assert!(profile.pref_enabled());
    }

    #[test]
    fn auth_events_drive_service_state_and_promo() {
        let mut profile = enabled_profile();
        assert!(profile.should_show_promo());
        // دخول بلا مراقبين: قرار الإنعاش محلي، والـpromo
        // تُعلَّم ظاهرة بقرار الخدمة المترجمة.
        let outcome = profile.on_logged_in("user@example.com");
        assert_eq!(outcome.gate, EmailAliasesGate::LocalOnly);
        assert!(profile.is_authenticated());
        assert_eq!(profile.auth_email(), "user@example.com");
        assert!(!profile.should_show_promo());
        // خروج يمسح التخزين المحلي.
        profile.import_user_prefs(BTreeMap::from([(
            pref_names::CACHED_ALIASES.to_string(),
            PrefValue::List(vec![PrefValue::String("alias@example.com".to_string())]),
        )]));
        assert_eq!(profile.cached_aliases().len(), 1);
        let outcome = profile.on_logged_out();
        assert_eq!(outcome.gate, EmailAliasesGate::LocalOnly);
        assert!(!profile.is_authenticated());
        assert!(profile.cached_aliases().is_empty());
    }

    #[test]
    fn server_actions_need_own_service_without_network() {
        let mut profile = enabled_profile();
        assert_eq!(
            profile.generate_alias().gate,
            EmailAliasesGate::NotAuthenticated
        );
        profile.on_logged_in("user@example.com");
        // فتح الإعدادات يضيف المراقب وينعش: التوكن يفشل
        // محليًا فيبلّغ المراقب خطأ كما الأصل.
        let outcome = profile.on_settings_opened(SettingsPageMethod::AppMenu);
        assert_eq!(outcome.gate, EmailAliasesGate::NeedsOwnService);
        let snapshot = profile.snapshot();
        assert!(snapshot.settings_opened);
        assert!(matches!(
            snapshot.last_update,
            Some(AliasesUpdate::Error(_))
        ));
        assert_eq!(snapshot.blocked_requests, 0);
        assert!(snapshot.token_requests >= 1);
        // إنشاء/تحديث/حذف: قرارات الخدمة تمر والتنفيذ
        // محجوب بخطئها، بلا اسم مخترع.
        let generate = profile.generate_alias();
        assert_eq!(generate.gate, EmailAliasesGate::NeedsOwnService);
        assert!(generate.error.is_some());
        let update =
            profile.update_alias("alias@example.com", None, Some("note".to_string()), None);
        assert_eq!(update.gate, EmailAliasesGate::NeedsOwnService);
        assert!(update.error.is_some());
        assert!(!update.immediate_success);
        let delete = profile.delete_alias("alias@example.com");
        assert_eq!(delete.gate, EmailAliasesGate::NeedsOwnService);
        assert!(delete.error.is_some());
        // «لا شيء يُحدَّث» نجاح محلي فوري بقرار الخدمة.
        let nothing = profile.update_alias("alias@example.com", None, None, None);
        assert_eq!(nothing.gate, EmailAliasesGate::LocalOnly);
        assert!(nothing.immediate_success);
    }

    #[test]
    fn disconnect_clears_auth_and_reconnect_waits_for_state() {
        let mut profile = enabled_profile();
        profile.on_logged_in("user@example.com");
        let outcome = profile.on_authentication_disconnected();
        assert_eq!(outcome.gate, EmailAliasesGate::LocalOnly);
        assert!(!profile.is_authenticated());
        assert_eq!(profile.auth_email(), "");
        assert_eq!(
            profile.on_authentication_reconnected().gate,
            EmailAliasesGate::LocalOnly
        );
        assert!(!profile.is_authenticated());
        profile.on_logged_in("user@example.com");
        assert!(profile.is_authenticated());
    }

    #[test]
    fn prefs_and_metrics_survive_feature_toggle() {
        let mut profile = enabled_profile();
        profile.on_logged_in("user@example.com");
        profile.import_user_prefs(BTreeMap::from([(
            pref_names::CACHED_ALIASES.to_string(),
            PrefValue::List(vec![PrefValue::String("alias@example.com".to_string())]),
        )]));
        profile.on_alias_copied();
        let exported = profile.export_user_prefs();
        assert!(exported.contains_key(pref_names::CACHED_ALIASES));
        profile.set_feature_enabled(false);
        assert_eq!(
            profile.refresh_aliases().gate,
            EmailAliasesGate::FeatureDisabled
        );
        profile.set_feature_enabled(true);
        assert_eq!(profile.cached_aliases().len(), 1);
        assert!(
            profile
                .snapshot()
                .histogram_samples
                .iter()
                .any(|(name, _)| name.contains("ClipboardCopyCount")),
            "copy metric must be recorded locally: {:?}",
            profile.snapshot().histogram_samples
        );
        profile.shutdown();
        assert_eq!(profile.refresh_aliases().gate, EmailAliasesGate::Stopped);
        assert!(profile
            .export_user_prefs()
            .contains_key(pref_names::CACHED_ALIASES));
    }
}
