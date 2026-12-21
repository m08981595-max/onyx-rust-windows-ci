//! ProfileAccount — مقابل طبقة المتصفح في Brave التي
//! تملك حساب البروفايل وSKU والإحالات
//! (`browser/brave_account` و`browser/skus` وخدمة
//! referrals) وتغذّي وحدات `components/brave_account`
//! و`components/skus` و`components/brave_referrals`
//! بأحداث حقيقية (إنشاء بروفايل، فتح إعدادات الحساب،
//! طلب اعتماد SKU من صفحة، فحص إحالة أول تشغيل). قبل
//! هذه الموجة كانت الجزر السبع التالية مترجمة بلا
//! مستدعٍ تشغيلي: `brave_account_constants`،
//! `brave_account_features`، `brave_account_prefs`،
//! `referrals_pref_names`، `skus_browser_utils`،
//! `skus_features`، `skus_renderer_utils`.
//!
//! حدود صريحة (local-only): لا حساب ولا دفع ولا خادم
//! SKU ولا خدمة إحالة في هذا الملف إطلاقًا — لا يُبنى
//! طلب شبكة ولا تُطلب نطاقات Brave ولا تُستعمل مفاتيحها.
//! ما هنا قرارات وحالة محلية فقط: تسجيل prefs وترحيلها
//! كما الأصل، بوابات features، فحص أصل SKU الآمن
//! (renderer ومتصفح)، بيئة/نطاق منتج كقيم قرار، وحفظ
//! رمز إحالة محليًا. أي فعل خادمي (دخول، اشتراك،
//! اعتماد، تفعيل إحالة) يرجع
//! [`AccountServiceGate::NeedsOwnService`] صراحة حتى
//! تقوم خدمتنا المقابلة، ولا نجاح دخول/دفع مدّعى:
//! `kind` المقروء حالة قاموس محلي، لا جلسة خادمية.
//! الـprefs في ذاكرة الجلسة؛ تصديرها
//! بـ[`ProfileAccount::export_profile_prefs`] و
//! [`ProfileAccount::export_local_state_prefs`]
//! واستيرادها عبر إعدادات البناء هو حد الحفظ الدائم
//! الذي يوصله الأب بملف البروفايل/local state، وبلا
//! توصيله لا نجاح دائم مدّعى. قرارا Email Aliases
//! التابعان يصلان من المضيف (كريتهما) كقيمتين
//! `Option<bool>`: `None` يعني فرع البناء غير مبني كما
//! في جزيرة features، و`Some` يعني مبنيًا وقراره كذا؛
//! لا يُخترع pref لهما هنا. تحليل الأصل
//! ([`ShellOrigin`]) ونطاق التسجيل
//! ([`ShellRegistryControlledDomains`]) حدّا مضيف
//! بسيطان موثقان في موضعيهما؛ التقنين الكامل وقائمة
//! اللواحق العامة عند حد ربط Chromium، والفشل هنا
//! مغلق (أصل غير آمن/بيئة فارغة) لا مفتوح.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use onyx_rust_account::bounds::{
    BaseFeature, DictValue, FeatureList, PrefRegistrySimple, PrefService, Value,
};
use onyx_rust_account::brave_account_constants::K_SETTINGS_PATH;
use onyx_rust_account::brave_account_dependent_services::{
    BraveAccountDependentServices, DependentServiceRegistration, DependentServicesObserver,
};
use onyx_rust_account::brave_account_features::{
    is_brave_account_enabled, is_brave_account_enabled_for_profile,
};
use onyx_rust_account::brave_account_flow_mojom::{
    ChangePasswordError, DeleteAccountError, GetServiceTokenError, LoginError, RegisterError,
    ResendVerificationEmailError, ResetPasswordError,
};
use onyx_rust_account::brave_account_mojom::{
    AccountState, DialogMode, LoggedInVerificationIntent, LoggedOutVerificationIntent, Service,
    SettingsPage, VerificationIntent,
};
use onyx_rust_account::brave_account_pref_names::{keys, state_kinds, K_BRAVE_ACCOUNT_STATE};
use onyx_rust_account::brave_account_prefs::{migrate_obsolete_profile_prefs, register_prefs};
use onyx_rust_account::brave_account_state_prefs::AccountStatePrefs;
use onyx_rust_account::brave_account_utils::service_to_string;
use onyx_rust_account::endpoints_error_body::{ErrorBody, ErrorBodyCode};
use onyx_rust_account::referrals_pref_names::{
    K_REFERRAL_CHECKED_FOR_PROMO_CODE_FILE, K_REFERRAL_INITIALIZATION, K_REFERRAL_PROMO_CODE,
};
use onyx_rust_account::skus_browser_pref_names::{
    K_SKUS_STATE, K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE,
};
use onyx_rust_account::skus_browser_utils::{
    domain_is_for_product, get_default_environment, get_domain, get_environment_for_domain,
    get_vpn_product_prefix, migrate_skus_settings, register_local_state_prefs,
    register_profile_prefs_for_migration, RegistryControlledDomains, K_ENV_DEVELOPMENT,
    K_ENV_PRODUCTION, K_ENV_STAGING,
};
use onyx_rust_account::skus_common_utils::{
    is_safe_origin as is_safe_origin_browser, Origin, K_SAFE_ORIGINS,
};
use onyx_rust_account::skus_features::K_SKUS_FEATURE;
use onyx_rust_account::skus_renderer_utils::is_safe_origin as is_safe_origin_renderer;
use onyx_rust_account::skus_sdk_mojom::{SkusResult, SkusResultCode};
use onyx_rust_account::state_base::{Authentication, AuthenticationObserver, StateBase};
use onyx_rust_account::state_internal::make_server_error_from_body;

// ---------------------------------------------------------------- prefs

/// خدمة prefs محلية (بروفايل أو local state): افتراضيات
/// مسجلة وقيم مستخدم، بحدّي `PrefRegistrySimple`/
/// `PrefService` المترجمين في كريت account. بديل
/// الاختبار داخل الكريت خاص بها، فهذه نسخة المضيف
/// الحقيقية القابلة للتصدير/الاستيراد. حدّا الكريت لا
/// يعلنان إلا dict/boolean بقدر ما تستعمله جزرها؛
/// pref رمز الإحالة نصي، فتسجيله وقراءته دالتان
/// أصيلتان هنا بلا ادعاء أنهما من حد Chromium المترجم.
#[derive(Debug, Default)]
pub struct AccountPrefService {
    defaults: BTreeMap<String, Value>,
    user: BTreeMap<String, Value>,
    empty_dict: DictValue,
}

impl AccountPrefService {
    fn value(&self, path: &str) -> Option<&Value> {
        self.user.get(path).or_else(|| self.defaults.get(path))
    }
    /// تسجيل pref نصي بافتراضي (حد مضيف؛ انظر رأس النوع).
    pub fn register_string_pref(&mut self, path: &str, default_value: &str) {
        self.defaults
            .insert(path.to_string(), Value::String(default_value.to_string()));
    }
    /// قراءة pref نصي؛ غيابه أو غير النصي سلسلة فارغة.
    pub fn get_string(&self, path: &str) -> String {
        match self.value(path) {
            Some(Value::String(value)) => value.clone(),
            _ => String::new(),
        }
    }
    /// كتابة pref نصي في قيم المستخدم.
    pub fn set_string(&mut self, path: &str, value: &str) {
        self.user
            .insert(path.to_string(), Value::String(value.to_string()));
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

impl PrefRegistrySimple for AccountPrefService {
    fn register_dictionary_pref(&mut self, path: &str, default_value: DictValue) {
        self.defaults
            .insert(path.to_string(), Value::Dict(default_value));
    }
    fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
        self.defaults
            .insert(path.to_string(), Value::Bool(default_value));
    }
}

impl PrefService for AccountPrefService {
    fn get_dict(&self, path: &str) -> &DictValue {
        match self.value(path) {
            Some(Value::Dict(dict)) => dict,
            _ => &self.empty_dict,
        }
    }
    fn set_dict(&mut self, path: &str, value: DictValue) {
        self.user.insert(path.to_string(), Value::Dict(value));
    }
    fn get_boolean(&self, path: &str) -> bool {
        matches!(self.value(path), Some(Value::Bool(true)))
    }
    fn set_boolean(&mut self, path: &str, value: bool) {
        self.user.insert(path.to_string(), Value::Bool(value));
    }
    fn has_pref_path(&self, path: &str) -> bool {
        self.user.contains_key(path)
    }
    fn clear_pref(&mut self, path: &str) {
        self.user.remove(path);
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
}

// ------------------------------------------------------- حدود المضيف

/// قائمة features المضيف: تجاوزات صريحة برمز الأصل
/// (`kBraveAccount`/`kSkusFeature`...)، وإلا افتراضي
/// تعريف الـfeature المترجم نفسه. أسماء field trials
/// النصية عند حد Chromium ولا تُخترع هنا.
#[derive(Debug, Default)]
struct ShellFeatureList {
    overrides: BTreeMap<String, bool>,
}
impl FeatureList for ShellFeatureList {
    fn is_enabled(&self, feature: BaseFeature) -> bool {
        self.overrides
            .get(feature.symbol)
            .copied()
            .unwrap_or(feature.enabled_by_default)
    }
}

/// أصل صفحة كما يحلّله المضيف لفحص SKU الآمن: ثلاثية
/// (scheme, host, port) مقنّنة بقدر قرار القائمة
/// البيضاء — حروف صغيرة وحذف منفذ المخطط الافتراضي —
/// و`None` لأصل معتم/غير قابل للتحليل فلا يطابق شيئًا.
/// التقنين الكامل (IDNA، أصول معتمة، `blink::
/// WebSecurityOrigin`) عند حد ربط Chromium؛ هذا الحد
/// لا يوسّع القائمة أبدًا: ما لا يحلّله بأمان غير آمن.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ShellOrigin {
    tuple: Option<(String, String, Option<String>)>,
}
impl Origin for ShellOrigin {
    fn create(origin_string: &str) -> Self {
        let tuple = (|| {
            let (scheme, rest) = origin_string.split_once("://")?;
            let authority = rest.split('/').next()?;
            if scheme.is_empty() || authority.is_empty() || authority.contains('@') {
                return None;
            }
            let (host, port) = match authority.rsplit_once(':') {
                Some((host, port))
                    if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) =>
                {
                    (host, Some(port.to_string()))
                }
                _ => (authority, None),
            };
            if host.is_empty() {
                return None;
            }
            let scheme = scheme.to_ascii_lowercase();
            let default_port = match scheme.as_str() {
                "http" | "ws" => Some("80"),
                "https" | "wss" => Some("443"),
                "ftp" => Some("21"),
                _ => None,
            };
            let port = port.filter(|port| Some(port.as_str()) != default_port);
            Some((scheme, host.to_ascii_lowercase(), port))
        })();
        ShellOrigin { tuple }
    }
    fn is_same_origin_with(&self, other: &Self) -> bool {
        self.tuple.is_some() && self.tuple == other.tuple
    }
}

/// حد نطاقات التسجيل عند المضيف بقدر قرار بيئة SKU:
/// يتعرف فقط على سجلات Brave الثلاثة التي يميّزها قرار
/// الجزيرة (`brave.com`/`bravesoftware.com`/
/// `brave.software`) بمطابقة لاحقة على حد مقطع، وكل
/// نطاق آخر يعيد فارغًا فيعيد قرار الجزيرة بيئة فارغة
/// (فشل مغلق). قائمة اللواحق العامة الحقيقية
/// (`INCLUDE_PRIVATE_REGISTRIES`) عند حد Chromium ولا
/// تُقرَّب هنا باستخراج آخر مقطعين.
#[derive(Debug, Default)]
struct ShellRegistryControlledDomains;
impl RegistryControlledDomains for ShellRegistryControlledDomains {
    fn get_domain_and_registry(&self, domain: &str) -> String {
        let host = domain
            .split_once("://")
            .map_or(domain, |(_, rest)| rest)
            .split('/')
            .next()
            .unwrap_or_default()
            .trim_end_matches('.')
            .to_ascii_lowercase();
        for registry in ["brave.com", "bravesoftware.com", "brave.software"] {
            if host == registry || host.ends_with(&format!(".{registry}")) {
                return registry.to_string();
            }
        }
        String::new()
    }
}

// ------------------------------------------------------------- إعدادات

/// إعدادات بناء الخدمة كما يسلّمها المضيف عند فتح
/// البروفايل؛ الافتراضيات قرارات محلية صريحة لا وجهات.
#[derive(Debug, Clone, Default)]
pub struct ProfileAccountConfig {
    /// بناء رسمي؟ يختار بيئة SKU الافتراضية بقرار
    /// الجزيرة (`production` رسميًا، `development` غيره).
    pub official_build: bool,
    /// تجاوزات features برمز الأصل النصي.
    pub feature_overrides: BTreeMap<String, bool>,
    /// prefs بروفايل محفوظة من جلسة سابقة (حالة حساب،
    /// إحالة، حالة SKU قديمة قبل الترحيل إن وجدت).
    pub initial_profile_prefs: BTreeMap<String, Value>,
    /// prefs local state محفوظة (حالة SKU وعلامة
    /// ترحيلها بعد ترحيل سابق).
    pub initial_local_state_prefs: BTreeMap<String, Value>,
}

/// بوابة أي فعل حساب/دفع/SKU/إحالة خادمي: لا خدمة
/// Brave تُطلب، والمقابل عندنا لم يقم بعد.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountServiceGate {
    /// الميزة نفسها مطفأة بقرار feature، فلا فعل أصلًا
    /// حتى لو قامت خدمتنا.
    DisabledByFeature,
    /// أصل الصفحة خارج قائمة SKU الآمنة المترجمة، فلا
    /// تُعرض له واجهة اعتماد أصلًا.
    OriginNotAllowlisted,
    /// القرار المحلي جاهز، والتنفيذ الخادمي يحتاج
    /// خدمتنا المقابلة؛ لا اتصال ولا نجاح مدّعى.
    NeedsOwnService,
}

/// منتج SKU الذي تُبنى له نطاقات قرار الاعتماد؛ بادئة
/// VPN من دالة الجزيرة، وبادئة Talk ثابت ملفها الخاص
/// في الأصل فيمرّرها المضيف هنا صراحة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkuProduct {
    Vpn,
    Talk,
}
impl SkuProduct {
    fn prefix(self) -> String {
        match self {
            SkuProduct::Vpn => get_vpn_product_prefix(),
            SkuProduct::Talk => "talk".to_string(),
        }
    }
}

/// نتيجة حدث بدء/إنشاء بروفايل: قرارات features وحالة
/// القاموس المحلي والبيئة، بلا أي ادعاء جلسة خادمية.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountStartupOutcome {
    pub account_enabled: bool,
    pub account_enabled_for_profile: bool,
    pub skus_feature_enabled: bool,
    /// `kind` قاموس حالة الحساب المحلي بعد الترحيل.
    pub account_kind: String,
    pub settings_path: &'static str,
    pub environment: String,
    pub sku_state_migrated_to_local_state: bool,
    pub referral_initialized: bool,
}

/// نتيجة فتح صفحة إعدادات الحساب في هذا البروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountSettingsOutcome {
    pub settings_path: &'static str,
    pub account_enabled_for_profile: bool,
    pub account_kind: String,
    pub gate: AccountServiceGate,
}

/// قرار طلب اعتماد SKU من صفحة: فحصا الأصل الآمن
/// (renderer كما يعرضه إطار الصفحة، ومتصفح كما يتحقق
/// منه المضيف) وبيئة النطاق الطالب ونطاق المنتج في
/// بيئة الخدمة الحالية، ثم بوابة التنفيذ الخادمي.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkuCredentialDecision {
    pub skus_feature_enabled: bool,
    pub renderer_safe_origin: bool,
    pub browser_safe_origin: bool,
    /// بيئة النطاق الطالب بقرار الجزيرة؛ فارغة لغير
    /// نطاقات Brave الثلاثة (فشل مغلق).
    pub requesting_domain_environment: String,
    pub domain_is_for_product: bool,
    /// نطاق المنتج في بيئة الخدمة الحالية، قيمة قرار
    /// فقط لا وجهة تُطلب.
    pub product_domain: String,
    pub gate: AccountServiceGate,
}

/// بوابة حالة الحساب المحلية (wave7: state_prefs/mojom):
/// قاموس مُلاعب به يُرفض typed قبل جدار `CHECK` الأصل،
/// وأي فعل خادمي بوابته خدمتنا المقابلة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountStateGate {
    NeedsOwnService,
    DisabledByFeature,
    /// شكل القاموس لا يطابق مخطط `brave_account_state_prefs`.
    InvalidLocalState,
    /// مدخل فارغ/لا يطابق الحالة الحالية (intent/بريد/توكن).
    InvalidInput,
}

/// نتيجة فتح سطح حالة الحساب: حالة mojom المحلية كما
/// قرأها `AccountStatePrefs` وصفحة/وضع الحوار، بلا توكنات.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountStateOutcome {
    pub state: Option<AccountState>,
    pub settings_page: SettingsPage,
    pub dialog_mode: DialogMode,
    pub authentication_token_present: bool,
    pub gate: AccountStateGate,
}

/// نتيجة طلب SKU SDK من صفحة: `SkusResult` mojom محلي
/// صريح أن التنفيذ لم يحدث، وبوابة الخدمة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkusSdkOutcome {
    pub result: SkusResult,
    pub gate: AccountServiceGate,
}

/// نتيجة فحص إحالة أول تشغيل المحلي.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReferralOutcome {
    /// كان الفحص قد تم في جلسة سابقة فلم يتكرر.
    pub already_checked: bool,
    /// سُجّل رمز إحالة غير فارغ في prefs البروفايل.
    pub promo_code_recorded: bool,
    pub referral_initialized: bool,
    pub gate: AccountServiceGate,
}

/// خطوة مصادقة كما تصل من واجهة الحساب؛ صلاحيتها
/// بحالة القاموس المحلي كما حالات الأصل المشتقة:
/// تسجيل/دخول/استعادة قبل الدخول، وتغيير كلمة سر/
/// حذف/توكن خدمة/خروج بعده، وإعادة إرسال/إلغاء
/// التحقق في الحالتين.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthenticationStep {
    Register,
    Login,
    ResetPassword,
    ChangePassword,
    DeleteAccount,
    GetServiceToken,
    ResendVerificationEmail,
    CancelVerification,
    LogOut,
}

/// تدفق مصادقة لتفسير كود خطأ خادم وصل جاهزًا من
/// المضيف؛ لا طلب يُبنى هنا ولا وجهة تُسمى.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthenticationFlow {
    ChangePassword,
    DeleteAccount,
    GetServiceToken,
    Login,
    Register,
    ResendVerificationEmail,
    ResetPassword,
}

/// نتيجة بوابة خطوة مصادقة محلية: صالحة في الحالة
/// الحالية أم خطأ عميل `kCalledInWrongState` بقيمته
/// من أنواع mojom التدفق، والتنفيذ الخادمي بوابته
/// خدمتنا دائمًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthenticationStepOutcome {
    pub allowed_in_local_state: bool,
    pub wrong_state_error_code: Option<i32>,
    pub gate: AccountStateGate,
}

/// مراقب واجهة الحساب لقائمة الخدمات التابعة: يحتفظ
/// بآخر قائمة وصلته من سجل `dependent_services`
/// المترجم لعرضها في الإعدادات.
struct DependentServicesUiObserver(std::sync::Arc<std::sync::Mutex<Vec<Service>>>);

impl DependentServicesObserver for DependentServicesUiObserver {
    fn on_dependent_services_changed(&mut self, services: &[Service]) {
        *self.0.lock().unwrap() = services.to_vec();
    }
}

/// حالة مصادقة محلية دنيا تدمج `StateBase` المترجمة:
/// لا تتجاوز إلا المطلوب، فافتراضيات الحالة الخاطئة
/// هي سلوكها كما الأصل. تنفيذ التدفقات الصالحة
/// خادمي بوابته خدمتنا، فلا نجاح مدّعى هنا.
struct LocalAuthenticationState {
    base: StateBase,
}

impl Authentication for LocalAuthenticationState {
    fn add_observer(&mut self, observer: Rc<RefCell<dyn AuthenticationObserver>>) {
        self.base.add_observer(observer);
    }
    fn resend_verification_email(
        &mut self,
        _intent: VerificationIntent,
    ) -> Result<
        onyx_rust_account::brave_account_flow_mojom::ResendVerificationEmailResult,
        ResendVerificationEmailError,
    > {
        onyx_rust_account::state_internal::make_called_in_wrong_state_error()
    }
    fn cancel_verification(&mut self, _intent: VerificationIntent) {}
}

// -------------------------------------------------------------- الخدمة

/// خدمة حساب/SKU/إحالة البروفايل: تملك prefs البروفايل
/// وlocal state وقائمة features وبيئة SKU الحالية،
/// وتستقبل أحداث المضيف.
pub struct ProfileAccount {
    config: ProfileAccountConfig,
    profile_prefs: AccountPrefService,
    local_state_prefs: AccountPrefService,
    feature_list: ShellFeatureList,
    environment: String,
    last_skus_result: Option<SkusResult>,
    dependent_services: BraveAccountDependentServices,
    dependent_registrations: Vec<(u64, DependentServiceRegistration)>,
    next_dependent_registration: u64,
    dependent_services_observed: std::sync::Arc<std::sync::Mutex<Vec<Service>>>,
    wave11b: crate::profile_wave11b::account::Wave11bAccount,
}

impl std::fmt::Debug for ProfileAccount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // لا بريد ولا رمز إحالة في Debug أبدًا.
        f.debug_struct("ProfileAccount")
            .field("account_kind", &self.account_kind())
            .field("environment", &self.environment)
            .field("skus_feature_enabled", &self.skus_feature_enabled())
            .finish_non_exhaustive()
    }
}

impl Default for ProfileAccount {
    fn default() -> Self {
        Self::new()
    }
}

impl ProfileAccount {
    /// خدمة بافتراضيات المضيف المحلية (بناء غير رسمي،
    /// features بافتراضيات تعريفاتها المترجمة).
    pub fn new() -> Self {
        Self::with_config(ProfileAccountConfig::default())
    }

    /// بناء الخدمة عند فتح البروفايل على نمط Brave:
    /// تسجيل prefs الحساب غير المشروط وprefs SKU
    /// للترحيل في البروفايل، وتسجيل حالة SKU في local
    /// state، ثم استيراد المحفوظ، ثم ترحيلا الأصل
    /// (ختم `kind`، ونقل حالة SKU) بترتيبهما.
    pub fn with_config(config: ProfileAccountConfig) -> Self {
        let mut profile_prefs = AccountPrefService::default();
        register_prefs(Some(&mut profile_prefs));
        register_profile_prefs_for_migration(&mut profile_prefs);
        // افتراضيات إحالة محلية صريحة (فارغ/خطأ)؛ تسجيل
        // خدمة referrals الأصلية غير مترجم بعد.
        profile_prefs.register_string_pref(K_REFERRAL_PROMO_CODE, "");
        profile_prefs.register_boolean_pref(K_REFERRAL_CHECKED_FOR_PROMO_CODE_FILE, false);
        profile_prefs.register_boolean_pref(K_REFERRAL_INITIALIZATION, false);
        profile_prefs.import_user_values(config.initial_profile_prefs.clone());

        let mut local_state_prefs = AccountPrefService::default();
        register_local_state_prefs(&mut local_state_prefs);
        local_state_prefs.import_user_values(config.initial_local_state_prefs.clone());

        migrate_obsolete_profile_prefs(Some(&mut profile_prefs));
        migrate_skus_settings(&mut profile_prefs, &mut local_state_prefs);

        let dependent_services = BraveAccountDependentServices::new();
        let dependent_services_observed = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        dependent_services.add_observer(std::sync::Arc::new(std::sync::Mutex::new(
            DependentServicesUiObserver(std::sync::Arc::clone(&dependent_services_observed)),
        )));
        ProfileAccount {
            dependent_services,
            dependent_registrations: Vec::new(),
            next_dependent_registration: 0,
            dependent_services_observed,
            feature_list: ShellFeatureList {
                overrides: config.feature_overrides.clone(),
            },
            environment: get_default_environment(config.official_build),
            config,
            profile_prefs,
            local_state_prefs,
            last_skus_result: None,
            wave11b: crate::profile_wave11b::account::Wave11bAccount::new(),
        }
    }

    // -------------------------------------------------------- البدء

    /// حدث بدء المتصفح/فتح البروفايل: قرارا تفعيل
    /// الحساب (عام ولهذا البروفايل) بقراري جزيرة
    /// features وفرع Email Aliases كما يسلّمه المضيف،
    /// مع حالة القاموس والبيئة للمضيف/الإعدادات.
    pub fn on_startup(
        &self,
        email_aliases_enabled: Option<bool>,
        email_aliases_enabled_for_profile: Option<bool>,
    ) -> AccountStartupOutcome {
        AccountStartupOutcome {
            account_enabled: self.account_enabled(email_aliases_enabled),
            account_enabled_for_profile: self
                .account_enabled_for_profile(email_aliases_enabled_for_profile),
            skus_feature_enabled: self.skus_feature_enabled(),
            account_kind: self.account_kind(),
            settings_path: K_SETTINGS_PATH,
            environment: self.environment.clone(),
            sku_state_migrated_to_local_state: self.sku_state_migrated_to_local_state(),
            referral_initialized: self.referral_initialized(),
        }
    }

    // ---------------------------------------------------- features

    /// قرار التفعيل العام للحساب بقرار الجزيرة؛
    /// `email_aliases_enabled` فرع البناء التابع كما
    /// يسلّمه المضيف (`None` = غير مبني).
    pub fn account_enabled(&self, email_aliases_enabled: Option<bool>) -> bool {
        match email_aliases_enabled {
            Some(enabled) => {
                let dependent = move || enabled;
                is_brave_account_enabled(&self.feature_list, Some(&dependent))
            }
            None => is_brave_account_enabled(&self.feature_list, None),
        }
    }

    /// قرار تفعيل الحساب لهذا البروفايل بقرار الجزيرة
    /// (بوابة واجهة الإعدادات)؛ الفرع التابع كما أعلاه.
    pub fn account_enabled_for_profile(
        &self,
        email_aliases_enabled_for_profile: Option<bool>,
    ) -> bool {
        match email_aliases_enabled_for_profile {
            Some(enabled) => {
                let dependent = move |_prefs: &dyn PrefService| enabled;
                is_brave_account_enabled_for_profile(
                    &self.feature_list,
                    &self.profile_prefs,
                    Some(&dependent),
                )
            }
            None => {
                is_brave_account_enabled_for_profile(&self.feature_list, &self.profile_prefs, None)
            }
        }
    }

    /// هل واجهة SKU للصفحات مفعّلة بقائمة features؟
    /// افتراضي تعريفها المترجم مفعّل.
    pub fn skus_feature_enabled(&self) -> bool {
        self.feature_list.is_enabled(K_SKUS_FEATURE)
    }

    /// تجاوز feature برمز أصله من المضيف؛ `None` يمسحه
    /// فيعود افتراضي التعريف المترجم.
    pub fn set_feature_override(&mut self, symbol: &str, enabled: Option<bool>) {
        match enabled {
            Some(enabled) => {
                self.feature_list
                    .overrides
                    .insert(symbol.to_string(), enabled);
            }
            None => {
                self.feature_list.overrides.remove(symbol);
            }
        }
    }

    // ------------------------------------------------- حالة الحساب

    /// `kind` قاموس حالة الحساب المحلي كما هو بعد
    /// الترحيل (`logged-out` افتراضيًا)؛ حالة محلية
    /// فقط، لا جلسة خادمية ولا إثبات دخول.
    pub fn account_kind(&self) -> String {
        self.profile_prefs
            .get_dict(K_BRAVE_ACCOUNT_STATE)
            .find_string(keys::K_KIND)
            .unwrap_or_default()
            .to_string()
    }

    /// هل يقول القاموس المحلي `logged-in`؟ قراءة محلية
    /// لعرض الإعدادات، لا تحقق خادمي.
    pub fn is_logged_in_locally(&self) -> bool {
        self.account_kind() == state_kinds::K_LOGGED_IN
    }

    /// بريد القاموس المحلي إن وجد، لصفحة إعدادات
    /// البروفايل نفسه فقط.
    pub fn account_email_local(&self) -> Option<String> {
        self.profile_prefs
            .get_dict(K_BRAVE_ACCOUNT_STATE)
            .find_string(keys::K_EMAIL)
            .map(str::to_string)
    }

    /// مسار صفحة إعدادات الحساب كما ثابت الجزيرة.
    pub fn settings_path(&self) -> &'static str {
        K_SETTINGS_PATH
    }

    /// هل مسار تنقّل داخلي هو مسار إعدادات الحساب؟
    pub fn is_account_settings_path(&self, path: &str) -> bool {
        path.trim_matches('/') == K_SETTINGS_PATH
    }

    /// حدث فتح صفحة إعدادات الحساب: بوابة الواجهة
    /// بقرار البروفايل، والتنفيذ الخادمي بوابته خدمتنا.
    pub fn on_account_settings_open(
        &self,
        email_aliases_enabled_for_profile: Option<bool>,
    ) -> AccountSettingsOutcome {
        let enabled = self.account_enabled_for_profile(email_aliases_enabled_for_profile);
        AccountSettingsOutcome {
            settings_path: K_SETTINGS_PATH,
            account_enabled_for_profile: enabled,
            account_kind: self.account_kind(),
            gate: if enabled {
                AccountServiceGate::NeedsOwnService
            } else {
                AccountServiceGate::DisabledByFeature
            },
        }
    }

    /// بوابة أي فعل حساب خادمي يطلبه المضيف الآن
    /// (دخول/خروج خادمي/حذف): مطفأ بالميزة أو بانتظار
    /// خدمتنا، ولا فعل يخرج من هنا أبدًا.
    pub fn account_action_gate(
        &self,
        email_aliases_enabled_for_profile: Option<bool>,
    ) -> AccountServiceGate {
        if self.account_enabled_for_profile(email_aliases_enabled_for_profile) {
            AccountServiceGate::NeedsOwnService
        } else {
            AccountServiceGate::DisabledByFeature
        }
    }

    // -------------------------------------------------------- SKU

    /// بيئة SKU الحالية (افتراضي البناء أو آخر تغيير
    /// مقبول من المضيف).
    pub fn environment(&self) -> &str {
        &self.environment
    }

    /// حدث تغيير بيئة SKU من إعدادات/سياسة المضيف:
    /// تُقبل فقط بيئات الجزيرة الثلاث، وغيرها يُرفض
    /// ويبقى الحالي (لا بلوغ إيقاف `NOTREACHED` في
    /// `get_domain` بقيمة فاسدة من المضيف).
    pub fn on_environment_changed(&mut self, environment: &str) -> bool {
        if [K_ENV_PRODUCTION, K_ENV_STAGING, K_ENV_DEVELOPMENT].contains(&environment) {
            self.environment = environment.to_string();
            true
        } else {
            false
        }
    }

    /// بيئة نطاق طالب بقرار الجزيرة وحد نطاقات التسجيل
    /// عند المضيف؛ فارغة لغير نطاقات Brave الثلاثة.
    pub fn environment_for_domain(&self, domain: &str) -> String {
        get_environment_for_domain(domain, &ShellRegistryControlledDomains)
    }

    /// نطاق منتج في بيئة الخدمة الحالية بقرار الجزيرة؛
    /// قيمة قرار/عرض فقط، لا وجهة تُطلب (local-only).
    pub fn product_domain(&self, product: SkuProduct) -> String {
        get_domain(&product.prefix(), &self.environment)
    }

    /// هل نطاق ما لمنتج بعينه بقرار الجزيرة؟
    pub fn domain_is_for_product(&self, domain: &str, product: SkuProduct) -> bool {
        domain_is_for_product(domain, &product.prefix())
    }

    /// قائمة أصول SKU الآمنة كما هي في الأصل، لشفافية
    /// صفحة إعدادات/تشخيص فقط؛ لا تُطلب ولا تُفتح هنا،
    /// وخدمتنا المقابلة ستحل محلها بقائمتها.
    pub fn sku_safe_origins(&self) -> [&'static str; 3] {
        K_SAFE_ORIGINS
    }

    /// حدث طلب اعتماد SKU من صفحة (واجهة JavaScript
    /// التي يعرضها SKU للأصول الآمنة في الأصل): فحص
    /// الأصل بنسخة renderer كما يراه إطار الصفحة وبنسخة
    /// المتصفح كما يتحقق المضيف، وبيئة النطاق الطالب
    /// وعلاقته بالمنتج، ثم البوابة — مطفأ، أو أصل غير
    /// مدرج، أو بانتظار خادم اعتمادنا. لا اعتماد يُمنح
    /// ولا طلب يخرج من هنا.
    pub fn on_sku_credential_request(
        &self,
        requesting_origin: &str,
        requesting_domain: &str,
        product: SkuProduct,
    ) -> SkuCredentialDecision {
        let origin = ShellOrigin::create(requesting_origin);
        let renderer_safe_origin = is_safe_origin_renderer(&origin);
        let browser_safe_origin = is_safe_origin_browser(&origin);
        let skus_feature_enabled = self.skus_feature_enabled();
        SkuCredentialDecision {
            skus_feature_enabled,
            renderer_safe_origin,
            browser_safe_origin,
            requesting_domain_environment: self.environment_for_domain(requesting_domain),
            domain_is_for_product: self.domain_is_for_product(requesting_domain, product),
            product_domain: self.product_domain(product),
            gate: if !skus_feature_enabled {
                AccountServiceGate::DisabledByFeature
            } else if !renderer_safe_origin || !browser_safe_origin {
                AccountServiceGate::OriginNotAllowlisted
            } else {
                AccountServiceGate::NeedsOwnService
            },
        }
    }

    /// هل حالة SKU مرحّلة إلى local state بعلامة الأصل؟
    pub fn sku_state_migrated_to_local_state(&self) -> bool {
        self.local_state_prefs
            .get_boolean(K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE)
    }

    /// هل توجد حالة SKU محفوظة في local state الآن؟
    /// وجود محلي فقط، لا اشتراك سارٍ مدّعى.
    pub fn sku_state_present(&self) -> bool {
        self.local_state_prefs.has_pref_path(K_SKUS_STATE)
    }

    /// حدث اكتشاف حالة SKU قديمة في prefs البروفايل
    /// (استيراد/قراءة متأخرة): تُكتب ثم يرحّلها قرار
    /// الجزيرة إلى local state إن لم تكن مرحّلة؛ يعيد
    /// هل انتهت مرحّلة وممسوحة من البروفايل.
    pub fn on_legacy_sku_state_found(&mut self, state: DictValue) -> bool {
        self.profile_prefs.set_dict(K_SKUS_STATE, state);
        migrate_skus_settings(&mut self.profile_prefs, &mut self.local_state_prefs);
        self.sku_state_migrated_to_local_state() && !self.profile_prefs.has_pref_path(K_SKUS_STATE)
    }

    // ----------------------------------------------------- إحالة

    /// هل تهيأت إحالة هذا البروفايل محليًا؟
    pub fn referral_initialized(&self) -> bool {
        self.profile_prefs.get_boolean(K_REFERRAL_INITIALIZATION)
    }

    /// هل يوجد رمز إحالة مسجل محليًا؟ حضور فقط، لا
    /// قيمة في تقارير/سجلات.
    pub fn referral_promo_code_present(&self) -> bool {
        !self
            .profile_prefs
            .get_string(K_REFERRAL_PROMO_CODE)
            .is_empty()
    }

    /// حدث فحص إحالة أول تشغيل: المضيف يقرأ ملف رمز
    /// الإحالة إن وجد ويسلّم محتواه؛ الفحص يحدث مرة
    /// واحدة بعلامة الجزيرة، والرمز غير الفارغ يُسجّل
    /// محليًا وتهيأ الإحالة. تفعيله/التحقق منه خادمي
    /// بوابته خدمتنا، ولا يُرسل لأي وجهة هنا.
    pub fn on_first_run_referral_check(
        &mut self,
        promo_code_file_contents: Option<&str>,
    ) -> ReferralOutcome {
        if self
            .profile_prefs
            .get_boolean(K_REFERRAL_CHECKED_FOR_PROMO_CODE_FILE)
        {
            return ReferralOutcome {
                already_checked: true,
                promo_code_recorded: self.referral_promo_code_present(),
                referral_initialized: self.referral_initialized(),
                gate: AccountServiceGate::NeedsOwnService,
            };
        }
        self.profile_prefs
            .set_boolean(K_REFERRAL_CHECKED_FOR_PROMO_CODE_FILE, true);
        let code = promo_code_file_contents.map(str::trim).unwrap_or_default();
        if !code.is_empty() {
            self.profile_prefs.set_string(K_REFERRAL_PROMO_CODE, code);
            self.profile_prefs
                .set_boolean(K_REFERRAL_INITIALIZATION, true);
        }
        ReferralOutcome {
            already_checked: false,
            promo_code_recorded: self.referral_promo_code_present(),
            referral_initialized: self.referral_initialized(),
            gate: AccountServiceGate::NeedsOwnService,
        }
    }

    /// ضبط/مسح رمز الإحالة من إعدادات/استيراد المضيف؛
    /// المسح يطفئ التهيئة المحلية معه.
    pub fn set_referral_promo_code(&mut self, code: Option<&str>) {
        match code.map(str::trim).filter(|code| !code.is_empty()) {
            Some(code) => {
                self.profile_prefs.set_string(K_REFERRAL_PROMO_CODE, code);
                self.profile_prefs
                    .set_boolean(K_REFERRAL_INITIALIZATION, true);
            }
            None => {
                self.profile_prefs.clear_pref(K_REFERRAL_PROMO_CODE);
                self.profile_prefs
                    .set_boolean(K_REFERRAL_INITIALIZATION, false);
            }
        }
    }

    // -------------------------------------------------------- prefs

    /// تصدير قيم prefs البروفايل لحفظها الدائم عند الأب.
    pub fn export_profile_prefs(&self) -> BTreeMap<String, Value> {
        self.profile_prefs.export_user_values()
    }
    /// تصدير قيم prefs local state لحفظها الدائم عند الأب.
    pub fn export_local_state_prefs(&self) -> BTreeMap<String, Value> {
        self.local_state_prefs.export_user_values()
    }
    /// هل سُجّل pref حساب/SKU/إحالة في خدمته المتوقعة؟
    /// فحص توصيل للمضيف/التشخيص.
    pub fn pref_is_registered(&self, path: &str) -> bool {
        self.profile_prefs.is_registered(path) || self.local_state_prefs.is_registered(path)
    }
    /// بناء رسمي كما سلّمه المضيف عند الإنشاء.
    pub fn official_build(&self) -> bool {
        self.config.official_build
    }
}

impl ProfileAccount {
    /// شكل قاموس الحالة يطابق مخطط `AccountStatePrefs`
    /// بما يكفي لقراءته بلا بلوغ جدار `CHECK` ضد prefs
    /// مُلاعب بها؛ غير المطابق بوابة typed لا انهيار.
    fn account_state_shape_valid(&self) -> bool {
        let dict = self.profile_prefs.get_dict(K_BRAVE_ACCOUNT_STATE);
        let Some(kind) = dict.find_string(keys::K_KIND) else {
            return false;
        };
        let verification_ok = match dict.find_dict(keys::K_VERIFICATION) {
            None => true,
            Some(verification) => {
                let intent = verification.find_int(keys::K_VERIFICATION_INTENT);
                let intent_ok = match kind {
                    state_kinds::K_LOGGED_OUT => matches!(intent, Some(0 | 1)),
                    state_kinds::K_LOGGED_IN => intent == Some(0),
                    _ => false,
                };
                intent_ok
                    && verification
                        .find_string(keys::K_VERIFICATION_TOKEN)
                        .is_some_and(|token| !token.is_empty())
                    && verification
                        .find_string(keys::K_VERIFICATION_VERIFIED_EMAIL)
                        .is_none_or(|email| !email.is_empty())
            }
        };
        verification_ok
            && match kind {
                state_kinds::K_LOGGED_OUT => true,
                state_kinds::K_LOGGED_IN => {
                    dict.find_string(keys::K_EMAIL)
                        .is_some_and(|email| !email.is_empty())
                        && dict
                            .find_string(keys::K_AUTHENTICATION_TOKEN)
                            .is_some_and(|token| !token.is_empty())
                }
                _ => false,
            }
    }

    fn state_prefs(&mut self) -> AccountStatePrefs<'_> {
        AccountStatePrefs::new(&mut self.profile_prefs)
    }

    /// حدث فتح سطح حالة الحساب (إعدادات/حوار) عند فتح
    /// البروفايل أو التنقل إليه: حالة mojom المحلية من
    /// `AccountStatePrefs`، وحضور التوكن فقط لا قيمته.
    pub fn on_account_state_open(
        &mut self,
        email_aliases_enabled_for_profile: Option<bool>,
        deletion_dialog: bool,
    ) -> AccountStateOutcome {
        let enabled = self.account_enabled_for_profile(email_aliases_enabled_for_profile);
        let dialog_mode = if deletion_dialog {
            DialogMode::KAccountDeletion
        } else {
            DialogMode::KDefault
        };
        if !self.account_state_shape_valid() {
            return AccountStateOutcome {
                state: None,
                settings_page: SettingsPage::KBraveAccount,
                dialog_mode,
                authentication_token_present: false,
                gate: AccountStateGate::InvalidLocalState,
            };
        }
        let prefs = self.state_prefs();
        let state = prefs.get_account_state();
        let authentication_token_present = !prefs.get_authentication_token().is_empty();
        AccountStateOutcome {
            state: Some(state),
            settings_page: SettingsPage::KBraveAccount,
            dialog_mode,
            authentication_token_present,
            gate: if enabled {
                AccountStateGate::NeedsOwnService
            } else {
                AccountStateGate::DisabledByFeature
            },
        }
    }

    /// خروج محلي: القاموس يعود `logged-out` بـ
    /// `SetLoggedOut`؛ إنهاء الجلسة خادميًا بوابته خدمتنا.
    pub fn on_local_logout(&mut self) -> AccountStateGate {
        self.state_prefs().set_logged_out();
        AccountStateGate::NeedsOwnService
    }

    /// خانة تحقق محلية (تسجيل/استعادة/تغيير كلمة سر) كما
    /// سلّمها حد الربط مشفرة؛ intent لا يطابق الحالة أو
    /// توكن فارغ يُرفض typed قبل `CHECK` الأصل. إرسال/
    /// تأكيد التحقق خادمي بوابته خدمتنا.
    pub fn on_verification_slot_local(
        &mut self,
        encrypted_verification_token: &str,
        intent: VerificationIntent,
    ) -> AccountStateGate {
        if encrypted_verification_token.is_empty() || !self.account_state_shape_valid() {
            return AccountStateGate::InvalidInput;
        }
        let logged_in = self.is_logged_in_locally();
        let matches_state = matches!(
            (intent, logged_in),
            (VerificationIntent::LoggedOutIntent(_), false)
                | (VerificationIntent::LoggedInIntent(_), true)
        );
        if !matches_state {
            return AccountStateGate::InvalidInput;
        }
        self.state_prefs()
            .add_verification(encrypted_verification_token, intent);
        AccountStateGate::NeedsOwnService
    }

    /// حضور توكن تحقق مطابق لـintent (قيمته لا تخرج).
    pub fn verification_token_present(&mut self, intent: VerificationIntent) -> bool {
        self.account_state_shape_valid()
            && !self.state_prefs().get_verification_token(intent).is_empty()
    }

    /// بريد تحقق مؤكد محليًا ثم مسح الخانة عند اكتمال
    /// التدفق المحلي؛ التأكيد الخادمي نفسه غير مدّعى.
    pub fn on_verification_verified_email_local(&mut self, email: &str) -> AccountStateGate {
        if email.is_empty() {
            return AccountStateGate::InvalidInput;
        }
        self.state_prefs().set_verification_verified_email(email);
        AccountStateGate::NeedsOwnService
    }
    pub fn clear_verification_local(&mut self) {
        self.state_prefs().clear_verification();
    }

    /// تحديث بريد القاموس المحلي في حالة دخول محلية فقط.
    pub fn on_email_updated_local(&mut self, email: &str) -> AccountStateGate {
        if email.is_empty() || !self.is_logged_in_locally() {
            return AccountStateGate::InvalidInput;
        }
        self.state_prefs().update_email(email);
        AccountStateGate::NeedsOwnService
    }

    /// تخزين توكن خدمة مشفر محليًا بمفتاح اسم الخدمة
    /// mojom (`service_to_string`) وحد عمره في الوحدة؛
    /// جلبه/تجديده خادمي بوابته خدمتنا، وقيمته لا تخرج.
    pub fn cache_service_token_local(
        &mut self,
        service: Service,
        encrypted_service_token: &str,
        now_micros: i64,
    ) -> AccountStateGate {
        if encrypted_service_token.is_empty() {
            return AccountStateGate::InvalidInput;
        }
        let _ = Service::K_MAX_VALUE;
        self.state_prefs().cache_service_token(
            service_to_string(service),
            encrypted_service_token,
            now_micros,
        );
        AccountStateGate::NeedsOwnService
    }
    pub fn cached_service_token_present(&mut self, service: Service, now_micros: i64) -> bool {
        !self
            .state_prefs()
            .get_cached_service_token(service_to_string(service), now_micros)
            .is_empty()
    }

    /// طلب SKU SDK من صفحة (اعتماد/اشتراك): قرار الأصل
    /// الآمن والمنتج كما `on_sku_credential_request`،
    /// والنتيجة `SkusResult` mojom صريحة أن لا تنفيذ حدث
    /// (لا `Ok` كاذب) حتى تقوم خدمة SKU عندنا.
    pub fn on_sku_sdk_request(
        &mut self,
        requesting_origin: &str,
        requesting_domain: &str,
        product: SkuProduct,
    ) -> SkusSdkOutcome {
        let decision =
            self.on_sku_credential_request(requesting_origin, requesting_domain, product);
        let message = match decision.gate {
            AccountServiceGate::DisabledByFeature => {
                "skus feature disabled locally; no sku service call made"
            }
            AccountServiceGate::OriginNotAllowlisted => {
                "origin not allowlisted locally; no sku service call made"
            }
            AccountServiceGate::NeedsOwnService => {
                "needs own sku service; no sku service call made"
            }
        };
        let result = SkusResult {
            code: SkusResultCode::InvalidCall,
            message: message.to_string(),
        };
        self.last_skus_result = Some(result.clone());
        SkusSdkOutcome {
            result,
            gate: decision.gate,
        }
    }
    pub fn last_skus_result(&self) -> Option<&SkusResult> {
        self.last_skus_result.as_ref()
    }

    /// تسجيل خدمة متصفح تابعة للحساب في سجل
    /// `dependent_services` المترجم أثناء استعمالها
    /// الحساب؛ المقبض يبقى في خدمة البروفايل حتى
    /// إلغائه بـ[`Self::unregister_dependent_service`]
    /// فيُعلم مراقب الواجهة كما الأصل. لا خدمة
    /// تُشغَّل هنا (Sync وغيرها خارج النطاق).
    pub fn register_dependent_service(&mut self, service: Service) -> u64 {
        let registration = self.dependent_services.register(service);
        let id = self.next_dependent_registration;
        self.next_dependent_registration += 1;
        self.dependent_registrations.push((id, registration));
        id
    }

    /// إغلاق تسجيل خدمة تابعة (توقفت عن استعمال
    /// الحساب أو أُغلقت): إسقاط المقبض يلغي ويُعلم
    /// المراقبين كما معالج انقطاع الأصل.
    pub fn unregister_dependent_service(&mut self, registration_id: u64) -> bool {
        let Some(position) = self
            .dependent_registrations
            .iter()
            .position(|(id, _)| *id == registration_id)
        else {
            return false;
        };
        let (_, registration) = self.dependent_registrations.remove(position);
        registration.close();
        true
    }

    /// قائمة الخدمات التابعة كما وصلت مراقب واجهة
    /// الحساب (مرتبة وبلا تكرار كما `GetServices`).
    pub fn dependent_services(&self) -> Vec<Service> {
        self.dependent_services_observed.lock().unwrap().clone()
    }

    /// أسماء الخدمات التابعة بقيم `kServiceToString`
    /// المترجمة لعرض الإعدادات.
    pub fn dependent_service_names(&self) -> Vec<&'static str> {
        self.dependent_services()
            .into_iter()
            .map(service_to_string)
            .collect()
    }

    /// بوابة خطوة مصادقة بحالة القاموس المحلي: غير
    /// الصالحة في الحالة الحالية ترجع خطأ عميل
    /// `kCalledInWrongState` من افتراضيات `StateBase`
    /// المترجمة نفسها (يُستدعى طريقها فعلًا)،
    /// والصالحة بوابتها خدمتنا المقابلة بلا تنفيذ
    /// خادمي مدّعى. `LogOut` في حالة خروج لا تفعل
    /// شيئًا كما افتراضي الأصل، وفي حالة دخول تخرج
    /// محليًا كما [`Self::on_local_logout`].
    /// `CancelVerification` تمسح خانة التحقق المحلية
    /// كما [`Self::clear_verification_local`].
    pub fn on_authentication_step_gate(
        &mut self,
        step: AuthenticationStep,
    ) -> AuthenticationStepOutcome {
        if !self.account_state_shape_valid() {
            return AuthenticationStepOutcome {
                allowed_in_local_state: false,
                wrong_state_error_code: None,
                gate: AccountStateGate::InvalidLocalState,
            };
        }
        let logged_in = self.is_logged_in_locally();
        // قرار تفويض الخطوة في حالتها المشتقة بقرار
        // account_states (موجة 11ب) قبل بوابة التنفيذ.
        let _wave11b_decision = self.wave11b.on_authentication_method(
            logged_in,
            match step {
                AuthenticationStep::Register => {
                    onyx_rust_account::account_states::AuthenticationMethod::RegisterStep1
                }
                AuthenticationStep::Login => {
                    onyx_rust_account::account_states::AuthenticationMethod::LoginStep1
                }
                AuthenticationStep::ResetPassword => {
                    onyx_rust_account::account_states::AuthenticationMethod::ResetPasswordStep1
                }
                AuthenticationStep::ChangePassword => {
                    onyx_rust_account::account_states::AuthenticationMethod::ChangePasswordStep1
                }
                AuthenticationStep::DeleteAccount => {
                    onyx_rust_account::account_states::AuthenticationMethod::DeleteAccount
                }
                AuthenticationStep::GetServiceToken => {
                    onyx_rust_account::account_states::AuthenticationMethod::GetServiceToken
                }
                AuthenticationStep::ResendVerificationEmail => {
                    onyx_rust_account::account_states::AuthenticationMethod::ResendVerificationEmail
                }
                AuthenticationStep::CancelVerification => {
                    onyx_rust_account::account_states::AuthenticationMethod::CancelVerification
                }
                AuthenticationStep::LogOut => {
                    onyx_rust_account::account_states::AuthenticationMethod::LogOut
                }
            },
        );
        let allowed = match step {
            AuthenticationStep::Register
            | AuthenticationStep::Login
            | AuthenticationStep::ResetPassword => !logged_in,
            AuthenticationStep::ChangePassword
            | AuthenticationStep::DeleteAccount
            | AuthenticationStep::GetServiceToken
            | AuthenticationStep::LogOut => logged_in,
            AuthenticationStep::ResendVerificationEmail
            | AuthenticationStep::CancelVerification => true,
        };
        if allowed {
            match step {
                AuthenticationStep::LogOut => {
                    self.on_local_logout();
                }
                AuthenticationStep::CancelVerification => {
                    self.clear_verification_local();
                }
                _ => {}
            }
            return AuthenticationStepOutcome {
                allowed_in_local_state: true,
                wrong_state_error_code: None,
                gate: AccountStateGate::NeedsOwnService,
            };
        }
        if step == AuthenticationStep::LogOut {
            // افتراضي StateBase في الأصل: لا فعل ولا خطأ.
            let mut state = LocalAuthenticationState {
                base: StateBase::new(Box::new(|_| {})),
            };
            state.log_out();
            return AuthenticationStepOutcome {
                allowed_in_local_state: false,
                wrong_state_error_code: None,
                gate: AccountStateGate::NeedsOwnService,
            };
        }
        let mut state = LocalAuthenticationState {
            base: StateBase::new(Box::new(|_| {})),
        };
        let wrong_state_error_code = match step {
            AuthenticationStep::Register => match state.register_step1("", "") {
                Err(RegisterError::ClientError(error)) => Some(error.error_code as i32),
                _ => None,
            },
            AuthenticationStep::Login => match state.login_step1("", "") {
                Err(LoginError::ClientError(error)) => Some(error.error_code as i32),
                _ => None,
            },
            AuthenticationStep::ResetPassword => match state.reset_password_step1("") {
                Err(ResetPasswordError::ClientError(error)) => Some(error.error_code as i32),
                _ => None,
            },
            AuthenticationStep::ChangePassword => match state.change_password_step1("") {
                Err(ChangePasswordError::ClientError(error)) => Some(error.error_code as i32),
                _ => None,
            },
            AuthenticationStep::DeleteAccount => match state.delete_account() {
                Err(DeleteAccountError::ClientError(error)) => Some(error.error_code as i32),
                _ => None,
            },
            AuthenticationStep::GetServiceToken => {
                match state.get_service_token(Service::KAccounts) {
                    Err(GetServiceTokenError::ClientError(error)) => Some(error.error_code as i32),
                    _ => None,
                }
            }
            AuthenticationStep::ResendVerificationEmail
            | AuthenticationStep::CancelVerification
            | AuthenticationStep::LogOut => None,
        };
        AuthenticationStepOutcome {
            allowed_in_local_state: false,
            wrong_state_error_code,
            gate: AccountStateGate::NeedsOwnService,
        }
    }

    /// تفسير كود جسم خطأ خادم وصل جاهزًا من المضيف
    /// بقوالب `state_internal` المترجمة: null إلى
    /// `kNull` (0)، وعدد معروف إلى قيمته، وغيره إلى
    /// `kUnknown` (1)، لكل تدفق برموز mojom الخاصة
    /// به. لا طلب يُبنى ولا وجهة تُطلب هنا.
    pub fn server_error_code_value(
        &self,
        flow: AuthenticationFlow,
        net_error_or_http_status: i32,
        body_code: ErrorBodyCode,
    ) -> i32 {
        let body = ErrorBody { code: body_code };
        // make_server_error_from_body يبني ServerError
        // دائمًا كما قالب الأصل، ففرع ClientError لا يقع.
        match flow {
            AuthenticationFlow::ChangePassword => {
                match make_server_error_from_body::<ChangePasswordError>(
                    net_error_or_http_status,
                    body,
                ) {
                    ChangePasswordError::ServerError(error) => error.error_code as i32,
                    ChangePasswordError::ClientError(_) => unreachable!(),
                }
            }
            AuthenticationFlow::DeleteAccount => {
                match make_server_error_from_body::<DeleteAccountError>(
                    net_error_or_http_status,
                    body,
                ) {
                    DeleteAccountError::ServerError(error) => error.error_code as i32,
                    DeleteAccountError::ClientError(_) => unreachable!(),
                }
            }
            AuthenticationFlow::GetServiceToken => {
                match make_server_error_from_body::<GetServiceTokenError>(
                    net_error_or_http_status,
                    body,
                ) {
                    GetServiceTokenError::ServerError(error) => error.error_code as i32,
                    GetServiceTokenError::ClientError(_) => unreachable!(),
                }
            }
            AuthenticationFlow::Login => {
                match make_server_error_from_body::<LoginError>(net_error_or_http_status, body) {
                    LoginError::ServerError(error) => error.error_code as i32,
                    LoginError::ClientError(_) => unreachable!(),
                }
            }
            AuthenticationFlow::Register => {
                match make_server_error_from_body::<RegisterError>(net_error_or_http_status, body) {
                    RegisterError::ServerError(error) => error.error_code as i32,
                    RegisterError::ClientError(_) => unreachable!(),
                }
            }
            AuthenticationFlow::ResendVerificationEmail => {
                match make_server_error_from_body::<ResendVerificationEmailError>(
                    net_error_or_http_status,
                    body,
                ) {
                    ResendVerificationEmailError::ServerError(error) => error.error_code as i32,
                    ResendVerificationEmailError::ClientError(_) => unreachable!(),
                }
            }
            AuthenticationFlow::ResetPassword => {
                match make_server_error_from_body::<ResetPasswordError>(
                    net_error_or_http_status,
                    body,
                ) {
                    ResetPasswordError::ServerError(error) => error.error_code as i32,
                    ResetPasswordError::ClientError(_) => unreachable!(),
                }
            }
        }
    }

    /// intents التحقق بقيم mojom المحفوظة، لحد الربط.
    pub fn verification_intents() -> (LoggedOutVerificationIntent, LoggedInVerificationIntent) {
        (
            LoggedOutVerificationIntent::KRegistration,
            LoggedInVerificationIntent::KChangePassword,
        )
    }
}

thread_local! {
    /// خدمة حساب البروفايل على خيط الواجهة، على نمط
    /// `profile_p3a`؛ الأب يوصل أحداثه هنا أو يملك نسخة
    /// [`ProfileAccount`] صريحة في حالة البروفايل.
    static SERVICE: RefCell<ProfileAccount> = RefCell::new(ProfileAccount::new());
}

/// حدث بدء من المضيف على خدمة خيط الواجهة.
pub fn record_startup(
    email_aliases_enabled: Option<bool>,
    email_aliases_enabled_for_profile: Option<bool>,
) -> AccountStartupOutcome {
    SERVICE.with(|s| {
        s.borrow()
            .on_startup(email_aliases_enabled, email_aliases_enabled_for_profile)
    })
}
/// حدث فتح إعدادات الحساب على خدمة خيط الواجهة.
pub fn record_account_settings_open(
    email_aliases_enabled_for_profile: Option<bool>,
) -> AccountSettingsOutcome {
    SERVICE.with(|s| {
        s.borrow()
            .on_account_settings_open(email_aliases_enabled_for_profile)
    })
}
/// حدث طلب اعتماد SKU من صفحة على خدمة خيط الواجهة.
pub fn record_sku_credential_request(
    requesting_origin: &str,
    requesting_domain: &str,
    product: SkuProduct,
) -> SkuCredentialDecision {
    SERVICE.with(|s| {
        s.borrow()
            .on_sku_credential_request(requesting_origin, requesting_domain, product)
    })
}
/// حدث فحص إحالة أول تشغيل على خدمة خيط الواجهة.
pub fn record_first_run_referral_check(promo_code_file_contents: Option<&str>) -> ReferralOutcome {
    SERVICE.with(|s| {
        s.borrow_mut()
            .on_first_run_referral_check(promo_code_file_contents)
    })
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileAccount;

/// وصول لخدمة خيط الواجهة (للحفظ الدائم وأحداث المضيف).
pub fn with_service<R>(f: impl FnOnce(&mut ProfileAccount) -> R) -> R {
    SERVICE.with(|s| f(&mut s.borrow_mut()))
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

impl crate::profile_store::PersistedProfileService for ProfileAccount {
    const SECTION: &'static str = "account";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs غير القاموسية فقط (منطقي/عدد/نص كرمز
        // الإحالة). قواميس حالة الحساب وSKU تحمل توكنات
        // مصادقة/خدمة واعتماد SKU: أسرار لا تُكتب على
        // القرص أبدًا وتبقى ذاكرية حتى مخزن مشفّر خاص؛
        // أسماؤها فقط تخرج للشفافية. بيئة SKU ونتيجة
        // آخر طلب حالة مشتقة/جلسة لا تُحفظ.
        fn export_prefs(values: BTreeMap<String, Value>) -> (serde_json::Value, Vec<String>) {
            let mut exported = serde_json::Map::new();
            let mut excluded_dicts = Vec::new();
            for (name, value) in values {
                match value {
                    Value::Bool(value) => {
                        exported.insert(name, serde_json::Value::Bool(value));
                    }
                    Value::Int(value) => {
                        exported.insert(name, serde_json::Value::from(value));
                    }
                    Value::String(value) => {
                        exported.insert(name, serde_json::Value::String(value));
                    }
                    Value::Dict(_) => excluded_dicts.push(name),
                }
            }
            (serde_json::Value::Object(exported), excluded_dicts)
        }
        let (profile_prefs, mut excluded) = export_prefs(self.export_profile_prefs());
        let (local_state_prefs, excluded_local) = export_prefs(self.export_local_state_prefs());
        excluded.extend(excluded_local);
        serde_json::json!({
            "profile_prefs": profile_prefs,
            "local_state_prefs": local_state_prefs,
            "dict_prefs_excluded_as_secrets": excluded,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::state_object;
        let mut applied = 0;
        for (key, prefs) in [
            ("profile_prefs", &mut self.profile_prefs),
            ("local_state_prefs", &mut self.local_state_prefs),
        ] {
            if let Some(values) = state_object(state, key) {
                let mut import = BTreeMap::new();
                for (name, value) in values.iter().take(1024) {
                    if !prefs.is_registered(name) {
                        continue;
                    }
                    // قاموس وارد يُرفض دائمًا: لا توكنات
                    // من ملف، مهما ادّعى.
                    let converted = match value {
                        serde_json::Value::Bool(value) => Some(Value::Bool(*value)),
                        serde_json::Value::String(value) if value.len() <= 8192 => {
                            Some(Value::String(value.clone()))
                        }
                        serde_json::Value::Number(number) => number
                            .as_i64()
                            .and_then(|value| i32::try_from(value).ok())
                            .map(Value::Int),
                        _ => None,
                    };
                    if let Some(converted) = converted {
                        import.insert(name.clone(), converted);
                    }
                }
                applied += import.len();
                prefs.import_user_values(import);
            }
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service_with(
        profile_prefs: BTreeMap<String, Value>,
        local_state_prefs: BTreeMap<String, Value>,
    ) -> ProfileAccount {
        ProfileAccount::with_config(ProfileAccountConfig {
            initial_profile_prefs: profile_prefs,
            initial_local_state_prefs: local_state_prefs,
            ..ProfileAccountConfig::default()
        })
    }

    #[test]
    fn defaults_account_off_skus_on_logged_out() {
        let service = ProfileAccount::new();
        let outcome = service.on_startup(None, None);
        assert!(!outcome.account_enabled);
        assert!(!outcome.account_enabled_for_profile);
        assert!(outcome.skus_feature_enabled);
        assert_eq!(outcome.account_kind, state_kinds::K_LOGGED_OUT);
        assert_eq!(outcome.settings_path, "settings");
        // بناء غير رسمي افتراضيًا: بيئة تطوير بقرار الجزيرة.
        assert_eq!(outcome.environment, K_ENV_DEVELOPMENT);
        assert!(!service.is_logged_in_locally());
        assert_eq!(
            service.account_action_gate(None),
            AccountServiceGate::DisabledByFeature
        );
        assert!(service.is_account_settings_path("settings"));
        assert!(service.is_account_settings_path("/settings/"));
        assert!(!service.is_account_settings_path("extensions"));
    }

    #[test]
    fn feature_override_and_email_aliases_branch_enable_account() {
        let mut service = ProfileAccount::new();
        // فرع Email Aliases مبني ومفعّل يفعّل الحساب ولو
        // kBraveAccount مطفأ، كما قرار الجزيرة.
        assert!(service.account_enabled(Some(true)));
        assert!(service.account_enabled_for_profile(Some(true)));
        assert!(!service.account_enabled(Some(false)));
        assert_eq!(
            service.account_action_gate(Some(true)),
            AccountServiceGate::NeedsOwnService
        );
        // تجاوز المضيف برمز الأصل يفعّل بلا فرع تابع.
        service.set_feature_override("kBraveAccount", Some(true));
        assert!(service.account_enabled(None));
        let settings = service.on_account_settings_open(None);
        assert!(settings.account_enabled_for_profile);
        assert_eq!(settings.gate, AccountServiceGate::NeedsOwnService);
        // مسح التجاوز يعيد افتراضي التعريف المعطّل.
        service.set_feature_override("kBraveAccount", None);
        assert!(!service.account_enabled(None));
        // إطفاء SKU بالتجاوز يغلق بوابة الاعتماد.
        service.set_feature_override(K_SKUS_FEATURE.symbol, Some(false));
        assert!(!service.skus_feature_enabled());
        let decision = service.on_sku_credential_request(
            "https://account.brave.com",
            "vpn.brave.com",
            SkuProduct::Vpn,
        );
        assert_eq!(decision.gate, AccountServiceGate::DisabledByFeature);
    }

    #[test]
    fn legacy_account_dict_is_healed_and_sku_state_migrates() {
        let legacy_sku = DictValue::new().set("development", "{}");
        let profile_prefs = BTreeMap::from([
            (
                K_BRAVE_ACCOUNT_STATE.to_string(),
                Value::Dict(DictValue::new().set(keys::K_EMAIL, "user@example.com")),
            ),
            (K_SKUS_STATE.to_string(), Value::Dict(legacy_sku.clone())),
        ]);
        let service = service_with(profile_prefs, BTreeMap::new());
        // الترحيل ختم kind وحفظ البريد، ونقل حالة SKU.
        assert_eq!(service.account_kind(), state_kinds::K_LOGGED_OUT);
        assert_eq!(
            service.account_email_local().as_deref(),
            Some("user@example.com")
        );
        assert!(service.sku_state_migrated_to_local_state());
        assert!(service.sku_state_present());
        assert_eq!(
            service.export_local_state_prefs().get(K_SKUS_STATE),
            Some(&Value::Dict(legacy_sku))
        );
        assert!(!service.export_profile_prefs().contains_key(K_SKUS_STATE));
    }

    #[test]
    fn already_migrated_sku_state_is_left_alone() {
        let existing = DictValue::new().set("production", "{}");
        let local_state_prefs = BTreeMap::from([
            (K_SKUS_STATE.to_string(), Value::Dict(existing.clone())),
            (
                K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE.to_string(),
                Value::Bool(true),
            ),
        ]);
        let profile_prefs = BTreeMap::from([(
            K_SKUS_STATE.to_string(),
            Value::Dict(DictValue::new().set("development", "{}")),
        )]);
        let service = service_with(profile_prefs, local_state_prefs);
        assert_eq!(
            service.export_local_state_prefs().get(K_SKUS_STATE),
            Some(&Value::Dict(existing))
        );
        // قرار الجزيرة يعود قبل مسح pref البروفايل.
        assert!(service.export_profile_prefs().contains_key(K_SKUS_STATE));
    }

    #[test]
    fn sku_credential_request_gates_by_origin() {
        let service = ProfileAccount::with_config(ProfileAccountConfig {
            official_build: true,
            ..ProfileAccountConfig::default()
        });
        assert_eq!(service.environment(), K_ENV_PRODUCTION);
        assert_eq!(service.product_domain(SkuProduct::Vpn), "vpn.brave.com");
        assert_eq!(service.product_domain(SkuProduct::Talk), "talk.brave.com");
        assert!(service.domain_is_for_product("vpn.brave.com", SkuProduct::Vpn));
        assert!(!service.domain_is_for_product("talk.brave.com", SkuProduct::Vpn));

        let safe = service.on_sku_credential_request(
            "https://account.brave.com",
            "vpn.brave.com",
            SkuProduct::Vpn,
        );
        assert!(safe.renderer_safe_origin);
        assert!(safe.browser_safe_origin);
        assert_eq!(safe.requesting_domain_environment, K_ENV_PRODUCTION);
        assert!(safe.domain_is_for_product);
        // أصل آمن لا يعني اعتمادًا: الخادم مقابلنا.
        assert_eq!(safe.gate, AccountServiceGate::NeedsOwnService);

        for origin in [
            "https://a.account.brave.com",
            "http://account.brave.com",
            "https://brave.com",
            "https://account.brave.com:8443",
            "",
        ] {
            let decision =
                service.on_sku_credential_request(origin, "example.com", SkuProduct::Talk);
            assert!(!decision.renderer_safe_origin, "{origin}");
            assert_eq!(decision.gate, AccountServiceGate::OriginNotAllowlisted);
            assert_eq!(decision.requesting_domain_environment, "");
        }
        // المنفذ الافتراضي وحالة الأحرف لا يفرّقان الأصل.
        let canonical = service.on_sku_credential_request(
            "HTTPS://ACCOUNT.BRAVE.COM:443",
            "account.bravesoftware.com",
            SkuProduct::Talk,
        );
        assert!(canonical.renderer_safe_origin);
        assert_eq!(canonical.requesting_domain_environment, K_ENV_STAGING);
        assert_eq!(service.sku_safe_origins(), K_SAFE_ORIGINS);
    }

    #[test]
    fn environment_change_accepts_only_island_environments() {
        let mut service = ProfileAccount::new();
        assert!(service.on_environment_changed(K_ENV_STAGING));
        assert_eq!(
            service.product_domain(SkuProduct::Vpn),
            "vpn.bravesoftware.com"
        );
        assert!(!service.on_environment_changed("qa"));
        assert_eq!(service.environment(), K_ENV_STAGING);
        assert_eq!(
            service.environment_for_domain("account.brave.software"),
            K_ENV_DEVELOPMENT
        );
        assert_eq!(service.environment_for_domain("sub.example.co.uk"), "");
    }

    #[test]
    fn referral_check_runs_once_and_records_locally() {
        let mut service = ProfileAccount::new();
        let first = service.on_first_run_referral_check(Some("  PROMO-1\n"));
        assert!(!first.already_checked);
        assert!(first.promo_code_recorded);
        assert!(first.referral_initialized);
        assert_eq!(first.gate, AccountServiceGate::NeedsOwnService);
        assert!(service.referral_promo_code_present());
        // فحص ثانٍ لا يستبدل الرمز المسجل.
        let second = service.on_first_run_referral_check(Some("PROMO-2"));
        assert!(second.already_checked);
        assert_eq!(
            service.export_profile_prefs().get(K_REFERRAL_PROMO_CODE),
            Some(&Value::String("PROMO-1".to_string()))
        );
        // مسح من الإعدادات يطفئ التهيئة.
        service.set_referral_promo_code(None);
        assert!(!service.referral_promo_code_present());
        assert!(!service.referral_initialized());

        // بلا ملف رمز: فحص تم، لا تهيئة.
        let mut empty = ProfileAccount::new();
        let outcome = empty.on_first_run_referral_check(None);
        assert!(!outcome.promo_code_recorded);
        assert!(!outcome.referral_initialized);
        assert!(
            empty
                .on_first_run_referral_check(Some("LATE"))
                .already_checked
        );
        assert!(!empty.referral_promo_code_present());
    }

    #[test]
    fn wave7_state_prefs_and_skus_mojom_have_profile_consumer() {
        let mut service = ProfileAccount::new();
        let outcome = service.on_account_state_open(Some(true), false);
        assert!(matches!(outcome.state, Some(AccountState::LoggedOut(_))));
        assert_eq!(outcome.settings_page, SettingsPage::KBraveAccount);
        assert_eq!(outcome.dialog_mode, DialogMode::KDefault);
        assert!(!outcome.authentication_token_present);
        assert_eq!(outcome.gate, AccountStateGate::NeedsOwnService);
        // خانة تحقق تسجيل محلية، وحضور توكنها بلا قيمته.
        let intent =
            VerificationIntent::LoggedOutIntent(LoggedOutVerificationIntent::KRegistration);
        assert_eq!(
            service.on_verification_slot_local("encrypted-local", intent),
            AccountStateGate::NeedsOwnService
        );
        assert!(service.verification_token_present(intent));
        assert_eq!(
            service.on_verification_verified_email_local("user@example.com"),
            AccountStateGate::NeedsOwnService
        );
        let outcome = service.on_account_state_open(Some(true), true);
        assert_eq!(outcome.dialog_mode, DialogMode::KAccountDeletion);
        match outcome.state {
            Some(AccountState::LoggedOut(state)) => {
                let verification = state.verification.expect("verification slot");
                assert_eq!(verification.verified_email, "user@example.com");
            }
            other => panic!("expected logged-out with verification, got {other:?}"),
        }
        service.clear_verification_local();
        assert!(!service.verification_token_present(intent));
        // intent دخول في حالة خروج مرفوض typed، وبريد بلا دخول كذلك.
        assert_eq!(
            service.on_verification_slot_local(
                "encrypted-local",
                VerificationIntent::LoggedInIntent(LoggedInVerificationIntent::KChangePassword),
            ),
            AccountStateGate::InvalidInput
        );
        assert_eq!(
            service.on_email_updated_local("new@example.com"),
            AccountStateGate::InvalidInput
        );
        // توكن خدمة مخزن محليًا بحد عمره؛ الحضور فقط يخرج.
        assert_eq!(
            service.cache_service_token_local(Service::KEmailAliases, "encrypted-local", 1_000),
            AccountStateGate::NeedsOwnService
        );
        assert!(service.cached_service_token_present(Service::KEmailAliases, 2_000));
        assert_eq!(service.on_local_logout(), AccountStateGate::NeedsOwnService);
        assert!(!service.is_logged_in_locally());
        // SKU SDK: نتيجة mojom صريحة بلا Ok كاذب.
        let sdk = service.on_sku_sdk_request(
            "https://account.brave.com",
            "vpn.brave.com",
            SkuProduct::Vpn,
        );
        assert_eq!(sdk.result.code, SkusResultCode::InvalidCall);
        assert_eq!(sdk.result.code as i32, 24);
        assert_eq!(sdk.gate, AccountServiceGate::NeedsOwnService);
        assert_eq!(service.last_skus_result(), Some(&sdk.result));
        let (logged_out, logged_in) = ProfileAccount::verification_intents();
        assert_eq!(logged_out as i32, 0);
        assert_eq!(logged_in as i32, 0);
    }

    /// موجة 10A: مستهلك إنتاجي لوحدات account الجديدة
    /// (flow mojom/state_internal/state_base/
    /// dependent_services) عبر خدمة البروفايل.
    #[test]
    fn wave10_dependent_services_and_authentication_gate() {
        let mut svc = ProfileAccount::new();
        assert!(svc.dependent_services().is_empty());
        let email = svc.register_dependent_service(Service::KEmailAliases);
        let premium = svc.register_dependent_service(Service::KPremium);
        let email_again = svc.register_dependent_service(Service::KEmailAliases);
        assert_eq!(
            svc.dependent_services(),
            vec![Service::KEmailAliases, Service::KPremium]
        );
        assert_eq!(
            svc.dependent_service_names(),
            vec!["email-aliases", "premium"]
        );
        assert!(svc.unregister_dependent_service(email));
        // ما زال مدرجًا بتسجيله الثاني كما اختبار الأصل.
        assert_eq!(
            svc.dependent_services(),
            vec![Service::KEmailAliases, Service::KPremium]
        );
        assert!(svc.unregister_dependent_service(email_again));
        assert!(svc.unregister_dependent_service(premium));
        assert!(svc.dependent_services().is_empty());
        assert!(!svc.unregister_dependent_service(9999));

        // حالة خروج محلية: خطوات ما قبل الدخول صالحة
        // وبوابتها خدمتنا، وخطوات ما بعده خطأ حالة.
        for step in [
            AuthenticationStep::Register,
            AuthenticationStep::Login,
            AuthenticationStep::ResetPassword,
            AuthenticationStep::ResendVerificationEmail,
            AuthenticationStep::CancelVerification,
        ] {
            let outcome = svc.on_authentication_step_gate(step);
            assert!(outcome.allowed_in_local_state, "{step:?}");
            assert_eq!(outcome.wrong_state_error_code, None);
            assert_eq!(outcome.gate, AccountStateGate::NeedsOwnService);
        }
        for step in [
            AuthenticationStep::ChangePassword,
            AuthenticationStep::DeleteAccount,
            AuthenticationStep::GetServiceToken,
        ] {
            let outcome = svc.on_authentication_step_gate(step);
            assert!(!outcome.allowed_in_local_state, "{step:?}");
            assert_eq!(outcome.wrong_state_error_code, Some(0), "{step:?}");
        }
        // LogOut في حالة خروج: لا فعل ولا خطأ كما الأصل.
        let outcome = svc.on_authentication_step_gate(AuthenticationStep::LogOut);
        assert!(!outcome.allowed_in_local_state);
        assert_eq!(outcome.wrong_state_error_code, None);

        // تفسير أكواد أجسام خطأ جاهزة لكل تدفق.
        assert_eq!(
            svc.server_error_code_value(AuthenticationFlow::Login, 400, ErrorBodyCode::Int(14004)),
            14004
        );
        assert_eq!(
            svc.server_error_code_value(AuthenticationFlow::Login, 400, ErrorBodyCode::None),
            0
        );
        assert_eq!(
            svc.server_error_code_value(
                AuthenticationFlow::Register,
                400,
                ErrorBodyCode::Int(14004)
            ),
            1
        );
        assert_eq!(
            svc.server_error_code_value(
                AuthenticationFlow::DeleteAccount,
                500,
                ErrorBodyCode::Other
            ),
            1
        );
    }

    #[test]
    fn export_import_roundtrip_preserves_local_state() {
        let mut service = ProfileAccount::new();
        service.on_first_run_referral_check(Some("PROMO-1"));
        assert!(service.on_legacy_sku_state_found(DictValue::new().set("development", "{}")));
        let restored = service_with(
            service.export_profile_prefs(),
            service.export_local_state_prefs(),
        );
        assert!(restored.referral_initialized());
        assert!(restored.referral_promo_code_present());
        assert!(restored.sku_state_migrated_to_local_state());
        assert!(restored.sku_state_present());
        assert_eq!(restored.account_kind(), state_kinds::K_LOGGED_OUT);
        for path in [
            K_BRAVE_ACCOUNT_STATE,
            K_REFERRAL_PROMO_CODE,
            K_REFERRAL_CHECKED_FOR_PROMO_CODE_FILE,
            K_REFERRAL_INITIALIZATION,
            K_SKUS_STATE,
            K_SKUS_STATE_MIGRATED_TO_LOCAL_STATE,
        ] {
            assert!(restored.pref_is_registered(path), "{path}");
        }
    }
}
