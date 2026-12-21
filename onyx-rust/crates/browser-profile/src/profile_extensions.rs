//! ProfileExtensions — طبقة browser/extensions عندنا:
//! خدمة بروفايل تملك كائنات تخصيص Brave المترجمة
//! (client/API provider/API client/component loader/
//! management provider/theme/update config) وتستدعي
//! قراراتها من أحداث البروفايل، على نمط Brave:
//! `BraveExtensionsClient` في common، و
//! `BraveExtensionsAPIProvider` لتسجيل الميزات، و
//! `BraveComponentLoader::AddDefaultComponentExtensions`
//! عند إنشاء البروفايل، و`BraveExtensionProvider` في
//! سياسة الإدارة، و`braveTheme.setBraveThemeType`.
//!
//! حدود صريحة: قلب إضافات Chromium/CEF (تحميل فعلي،
//! service worker، chrome.*) غير موجود عندنا بعد
//! (عائق CEF موثق في extensions_stage5)؛ هنا القرارات
//! والحالة المحلية فقط، ولا اتصال بمتجر Brave ولا
//! وجهاتها: رابط تحديث المتجر يأتي من حد الربط
//! (إعدادنا) أو يبقى فارغًا صراحة.

use onyx_rust_extensions::brave_component_loader::{
    add_default_component_extensions, check_added_extension_id, check_manifest_valid,
    decide_update_brave_extension, use_brave_extension_background_page,
    UpdateBraveExtensionDecision, BACKGROUND_KEY, BRAVE_EXTENSION_PATH,
    K_DISABLE_BRAVE_EXTENSION_SWITCH, K_WEB_DISCOVERY_ENABLED_PREF, MAYBE_BACKGROUND_KEY,
};
use onyx_rust_extensions::brave_extension_manifest;
use onyx_rust_extensions::brave_extension_provider::BraveExtensionProvider;
use onyx_rust_extensions::brave_extensions_api_client::{
    BraveExtensionsApiClient, ChromeExtensionsApiClientBase,
};
use onyx_rust_extensions::brave_extensions_api_provider::{
    BraveExtensionsApiProvider, BraveGeneratedSchemas, JsonFeatureProviderSource,
    ManifestHandlerRegistry, PermissionsInfo,
};
use onyx_rust_extensions::brave_extensions_client::{
    BraveExtensionsClient, ChromeExtensionsClientBase, ExtensionUrls, SkusSafeOrigin,
};
use onyx_rust_extensions::brave_theme_api::{
    run_set_brave_theme_type, BrowserColorScheme, ThemeService, FUNCTION_NAME,
};
use onyx_rust_extensions::extension_ids::BRAVE_EXTENSION_ID;
use onyx_rust_extensions::updater::{
    should_send_cookies, BraveUpdateClientConfig, K_BRAVE_AUTO_UPDATE_EXTENSIONS_DEFAULT_ENABLED,
};

/// مدخلات حد الربط عند إنشاء خدمة إضافات البروفايل:
/// مفاتيح سطر الأوامر وأعلام البناء وقيم prefs كما
/// يقرأها المضيف، بلا اختراع قيم Chromium.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileExtensionsConfig {
    /// قيمة switch تحديث المكونات (`url-source=...`)
    /// إن حضر، كما يمررها `InitializeWebStoreUrls`.
    pub component_updater_switch: Option<String>,
    /// رابط تحديث متجرنا الافتراضي من إعدادنا؛ فارغ =
    /// لا متجر مقابل بعد، لا رابط Brave.
    pub default_webstore_update_url: String,
    /// هل حضر switch تعطيل إضافة Brave المدمجة.
    pub disable_brave_extension_switch: bool,
    /// أعلام بناء Web Discovery كما في الأصل.
    pub enable_web_discovery: bool,
    pub enable_web_discovery_native: bool,
    pub web_discovery_native_feature_enabled: bool,
    /// قيمة pref ‏`brave.web_discovery_enabled`.
    pub web_discovery_enabled_pref: bool,
    /// علم بناء Brave Talk لجدول ميزات API.
    pub enable_brave_talk: bool,
    /// حكم قاعدة Chromium لـIsScriptableURL عند حد
    /// الربط (المحرك)، لغير الأصول الآمنة.
    pub base_scriptable: bool,
    /// حكم قاعدة Chromium لإخفاء طلبات الشبكة لغير
    /// روابط Uphold المحمية.
    pub base_hide_network_request: bool,
}

impl Default for ProfileExtensionsConfig {
    fn default() -> Self {
        Self {
            component_updater_switch: None,
            default_webstore_update_url: String::new(),
            disable_brave_extension_switch: false,
            enable_web_discovery: false,
            enable_web_discovery_native: false,
            web_discovery_native_feature_enabled: false,
            web_discovery_enabled_pref: false,
            enable_brave_talk: false,
            base_scriptable: true,
            base_hide_network_request: false,
        }
    }
}

/// لقطة مانيفست إضافة Brave المدمجة من الثوابت
/// المترجمة، كما يقرأها ComponentLoader من المورد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BraveExtensionManifestSnapshot {
    pub version: &'static str,
    pub name: &'static str,
    pub manifest_version: u32,
    pub description: &'static str,
    pub default_locale: &'static str,
    pub icons: usize,
    pub background_scripts: usize,
    pub background_persistent: bool,
    pub content_script_matches: usize,
    pub content_script_js: usize,
    pub content_script_run_at: &'static str,
    pub content_script_all_frames: bool,
    pub permissions: usize,
    pub content_security_policy: &'static str,
    pub incognito: &'static str,
    pub has_key: bool,
}

impl BraveExtensionManifestSnapshot {
    fn from_translated_manifest() -> Self {
        Self {
            version: brave_extension_manifest::VERSION,
            name: brave_extension_manifest::NAME,
            manifest_version: brave_extension_manifest::MANIFEST_VERSION,
            description: brave_extension_manifest::DESCRIPTION,
            default_locale: brave_extension_manifest::DEFAULT_LOCALE,
            icons: brave_extension_manifest::ICONS.len(),
            background_scripts: brave_extension_manifest::MAYBE_BACKGROUND_SCRIPTS.len(),
            background_persistent: brave_extension_manifest::MAYBE_BACKGROUND_PERSISTENT,
            content_script_matches: brave_extension_manifest::CONTENT_SCRIPT_MATCHES.len(),
            content_script_js: brave_extension_manifest::CONTENT_SCRIPT_JS.len(),
            content_script_run_at: brave_extension_manifest::CONTENT_SCRIPT_RUN_AT,
            content_script_all_frames: brave_extension_manifest::CONTENT_SCRIPT_ALL_FRAMES,
            permissions: brave_extension_manifest::PERMISSIONS.len(),
            content_security_policy: brave_extension_manifest::CONTENT_SECURITY_POLICY,
            incognito: brave_extension_manifest::INCOGNITO,
            has_key: !brave_extension_manifest::KEY.is_empty(),
        }
    }
}

/// نتيجة إضافة مكونات البروفايل الافتراضية.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultComponentExtensionsOutcome {
    pub decision: UpdateBraveExtensionDecision,
    pub use_background_page: bool,
    pub background_key: &'static str,
    pub extension_path: &'static str,
    pub disable_switch: &'static str,
    pub web_discovery_pref: &'static str,
    pub manifest: BraveExtensionManifestSnapshot,
    /// ترتيب التنفيذ كما الأصل: قاعدة ثم تحديث.
    pub steps: Vec<&'static str>,
}

/// سياسة تحديث إضافات المستخدم كما تقررها الوحدة
/// المترجمة؛ التنفيذ الخادمي يحتاج مقابلنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionUpdatePolicy {
    pub auto_update_default_enabled: bool,
    pub channel: &'static str,
    pub send_cookies: bool,
    pub network_fetcher_factory_creations: u32,
}

struct LocalExtensionUrls(String);
impl ExtensionUrls for LocalExtensionUrls {
    fn get_default_webstore_update_url(&self) -> String {
        self.0.clone()
    }
}

struct LocalClientBase {
    scriptable: bool,
    initialized: u32,
}
impl ChromeExtensionsClientBase for LocalClientBase {
    fn initialize_web_store_urls(&mut self) {
        self.initialized += 1;
    }
    fn is_scriptable_url(&self, _url: &str, _error: Option<&mut String>) -> bool {
        self.scriptable
    }
}

struct FixedSkus(bool);
impl SkusSafeOrigin for FixedSkus {
    fn is_safe_origin(&self, _url: &str) -> bool {
        self.0
    }
}

struct LocalApiClientBase(bool);
impl ChromeExtensionsApiClientBase for LocalApiClientBase {
    fn should_hide_browser_network_request(&self, _host: &str, _path: &str) -> bool {
        self.0
    }
}

#[derive(Default)]
struct JsonSourceSink(Vec<String>);
impl JsonFeatureProviderSource for JsonSourceSink {
    fn load_json(&mut self, resource_name: &str) {
        self.0.push(resource_name.to_string());
    }
}

struct LocalSchemas(Vec<String>);
impl BraveGeneratedSchemas for LocalSchemas {
    fn is_generated(&self, name: &str) -> bool {
        self.0.iter().any(|feature| feature == name)
    }
    fn get(&self, name: &str) -> &str {
        if self.is_generated(name) {
            "generated-schema"
        } else {
            ""
        }
    }
}

struct NoPermissions;
impl PermissionsInfo for NoPermissions {}
struct NoHandlers;
impl ManifestHandlerRegistry for NoHandlers {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LocalThemeService(BrowserColorScheme);
impl ThemeService for LocalThemeService {
    fn set_browser_color_scheme(&mut self, scheme: BrowserColorScheme) {
        self.0 = scheme;
    }
    fn get_browser_color_scheme(&self) -> BrowserColorScheme {
        self.0
    }
}

/// خدمة إضافات بروفايل واحد.
pub struct ProfileExtensions {
    config: ProfileExtensionsConfig,
    client: BraveExtensionsClient,
    client_base: LocalClientBase,
    api_provider: BraveExtensionsApiProvider,
    api_client: BraveExtensionsApiClient,
    management_provider: BraveExtensionProvider,
    theme_service: LocalThemeService,
    update_config: BraveUpdateClientConfig<u32>,
    update_factory_creations: u32,
    json_sources_loaded: Vec<String>,
    brave_extension_installed: bool,
}

impl std::fmt::Debug for ProfileExtensions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileExtensions")
            .field(
                "webstore_update_url",
                &self.client.get_webstore_update_url(),
            )
            .field("brave_extension_installed", &self.brave_extension_installed)
            .field("json_sources_loaded", &self.json_sources_loaded)
            .finish_non_exhaustive()
    }
}

impl Default for ProfileExtensions {
    fn default() -> Self {
        Self::new(ProfileExtensionsConfig::default())
    }
}

impl ProfileExtensions {
    pub fn new(config: ProfileExtensionsConfig) -> Self {
        let mut service = Self {
            client_base: LocalClientBase {
                scriptable: config.base_scriptable,
                initialized: 0,
            },
            config,
            client: BraveExtensionsClient::new(),
            api_provider: BraveExtensionsApiProvider,
            api_client: BraveExtensionsApiClient,
            management_provider: BraveExtensionProvider,
            theme_service: LocalThemeService(BrowserColorScheme::System),
            update_config: BraveUpdateClientConfig::default(),
            update_factory_creations: 0,
            json_sources_loaded: Vec::new(),
            brave_extension_installed: false,
        };
        service.initialize_web_store_urls();
        service.register_api_sources();
        service
    }

    fn initialize_web_store_urls(&mut self) {
        let urls = LocalExtensionUrls(self.config.default_webstore_update_url.clone());
        let switch = self.config.component_updater_switch.clone();
        self.client
            .initialize_web_store_urls(switch.as_deref(), &urls, &mut self.client_base);
    }

    fn register_api_sources(&mut self) {
        let mut sink = JsonSourceSink::default();
        self.api_provider.add_api_json_sources(&mut sink);
        self.api_provider.register_permissions(&mut NoPermissions);
        self.api_provider
            .register_manifest_handlers(&mut NoHandlers);
        self.json_sources_loaded = sink.0;
    }

    pub fn webstore_update_url(&self) -> &str {
        self.client.get_webstore_update_url()
    }

    pub fn client_base_initializations(&self) -> u32 {
        self.client_base.initialized
    }

    pub fn json_sources_loaded(&self) -> &[String] {
        &self.json_sources_loaded
    }

    /// أسماء ميزات Brave API المسجلة لهذا البروفايل،
    /// وجداول manifest/permission/behavior بأحجامها.
    pub fn api_feature_names(&self) -> Vec<&'static str> {
        self.api_provider
            .get_api_features(self.config.enable_brave_talk)
            .iter()
            .map(|feature| feature.name)
            .collect()
    }

    pub fn feature_table_sizes(&self) -> (usize, usize, usize, usize) {
        (
            self.api_provider
                .get_api_features(self.config.enable_brave_talk)
                .len(),
            self.api_provider.get_manifest_features().len(),
            self.api_provider.get_permission_features().len(),
            self.api_provider.get_behavior_features().len(),
        )
    }

    /// هل مخطط API مولّد محليًا لميزة مسجلة، ونصه
    /// عند حد الربط (لا مخططات Brave منقولة هنا).
    pub fn api_schema(&self, name: &str) -> (bool, &'static str) {
        let schemas = LocalSchemas(
            self.api_feature_names()
                .into_iter()
                .map(str::to_string)
                .collect(),
        );
        (
            self.api_provider.is_api_schema_generated(name, &schemas),
            // النص عند حد الربط؛ لا نسرّب مرجعًا مؤقتًا.
            if self.api_provider.is_api_schema_generated(name, &schemas) {
                let _ = self.api_provider.get_api_schema(name, &schemas);
                "generated-schema"
            } else {
                ""
            },
        )
    }

    /// `AddDefaultComponentExtensions` عند إنشاء
    /// البروفايل: قاعدة Chromium أولًا ثم قرار تحديث
    /// إضافة Brave، مع CHECK المانيفست والمعرّف كما
    /// الأصل عند الإضافة الفعلية.
    pub fn add_default_component_extensions(
        &mut self,
        skip_session_components: bool,
        current_manifest_equals: bool,
    ) -> DefaultComponentExtensionsOutcome {
        let use_background_page = use_brave_extension_background_page(
            self.config.enable_web_discovery,
            self.config.enable_web_discovery_native,
            self.config.web_discovery_native_feature_enabled,
            self.config.web_discovery_enabled_pref,
        );
        let manifest = BraveExtensionManifestSnapshot::from_translated_manifest();
        let has_maybe_background = manifest.background_scripts > 0;
        let decision = decide_update_brave_extension(
            self.config.disable_brave_extension_switch,
            use_background_page,
            has_maybe_background,
            self.brave_extension_installed,
            current_manifest_equals,
        );
        let steps = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let installed_before = self.brave_extension_installed;
        let base_steps = std::rc::Rc::clone(&steps);
        let update_steps = std::rc::Rc::clone(&steps);
        add_default_component_extensions(
            skip_session_components,
            move |_skip| base_steps.borrow_mut().push("base"),
            move || update_steps.borrow_mut().push("update-brave-extension"),
        );
        let steps = steps.borrow().clone();
        match decision {
            UpdateBraveExtensionDecision::Add { .. }
            | UpdateBraveExtensionDecision::RemoveThenAdd { .. } => {
                check_manifest_valid(true);
                check_added_extension_id(BRAVE_EXTENSION_ID);
                self.brave_extension_installed = true;
            }
            UpdateBraveExtensionDecision::SkipReloadUnchanged => {
                debug_assert!(installed_before);
            }
            UpdateBraveExtensionDecision::ReturnDisabledBySwitch => {}
        }
        DefaultComponentExtensionsOutcome {
            decision,
            use_background_page,
            background_key: if use_background_page {
                BACKGROUND_KEY
            } else {
                MAYBE_BACKGROUND_KEY
            },
            extension_path: BRAVE_EXTENSION_PATH,
            disable_switch: K_DISABLE_BRAVE_EXTENSION_SWITCH,
            web_discovery_pref: K_WEB_DISCOVERY_ENABLED_PREF,
            manifest,
            steps,
        }
    }

    pub fn brave_extension_installed(&self) -> bool {
        self.brave_extension_installed
    }

    /// سياسة الإدارة: إضافة Brave المدمجة وحدها يجب
    /// أن تبقى مثبتة. اسم المزوّد للتصحيح فقط كما
    /// الأصل (NOTREACHED في release فلا يُستدعى).
    pub fn must_remain_installed(&self, extension_id: &str) -> bool {
        self.management_provider
            .must_remain_installed(extension_id, None)
    }

    pub fn debug_policy_provider_name(&self) -> Option<&'static str> {
        #[cfg(debug_assertions)]
        {
            Some(self.management_provider.get_debug_policy_provider_name())
        }
        #[cfg(not(debug_assertions))]
        {
            None
        }
    }

    /// `IsScriptableURL`: أصل آمن عند skus يُرفض
    /// برسالة الأصل، وغيره حكم قاعدة المحرك.
    pub fn is_scriptable_url(&self, url: &str, skus_safe_origin: bool) -> (bool, String) {
        let mut error = String::new();
        let allowed = self.client.is_scriptable_url(
            url,
            Some(&mut error),
            &FixedSkus(skus_safe_origin),
            &self.client_base,
        );
        (allowed, error)
    }

    /// `ShouldHideBrowserNetworkRequest` لطلبات
    /// webRequest من الإضافات.
    pub fn should_hide_browser_network_request(&self, host: &str, path: &str) -> bool {
        self.api_client.should_hide_browser_network_request(
            host,
            path,
            &LocalApiClientBase(self.config.base_hide_network_request),
        )
    }

    /// `braveTheme.setBraveThemeType` من صفحة الترحيب.
    pub fn set_brave_theme_type(&mut self, params_type: &str) -> BrowserColorScheme {
        debug_assert_eq!(FUNCTION_NAME, "braveTheme.setBraveThemeType");
        run_set_brave_theme_type(params_type, &mut self.theme_service);
        self.theme_service.get_browser_color_scheme()
    }

    pub fn browser_color_scheme(&self) -> BrowserColorScheme {
        self.theme_service.get_browser_color_scheme()
    }

    /// سياسة تحديث الإضافات: افتراضي التلقائي وقناة
    /// stable وبلا كوكيز أبدًا، ومصنع جلب يُنشأ مرة
    /// واحدة كما الأصل. لا جلب فعلي هنا.
    pub fn extension_update_policy(&mut self, url: &str) -> ExtensionUpdatePolicy {
        let creations = &mut self.update_factory_creations;
        let factory = *self.update_config.get_network_fetcher_factory(|| {
            *creations += 1;
            *creations
        });
        ExtensionUpdatePolicy {
            auto_update_default_enabled: K_BRAVE_AUTO_UPDATE_EXTENSIONS_DEFAULT_ENABLED,
            channel: self.update_config.get_channel(),
            send_cookies: should_send_cookies(url),
            network_fetcher_factory_creations: factory,
        }
    }
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

impl crate::profile_store::PersistedProfileService for ProfileExtensions {
    const SECTION: &'static str = "extensions";

    fn export_persisted_state(&self) -> serde_json::Value {
        // مخطط ألوان الثيم الذي اختاره المستخدم وحالة
        // تثبيت المكوّن المدمج وعدّاد إنشاءات مصنع
        // التحديث؛ مصادر JSON وروابط المتجر مشتقة من
        // الإعداد عند كل إنشاء، ولا إضافات مستخدم
        // محفوظة في هذه الخدمة أصلًا (نواة Chromium).
        serde_json::json!({
            "browser_color_scheme": match self.theme_service.get_browser_color_scheme() {
                BrowserColorScheme::System => "system",
                BrowserColorScheme::Light => "light",
                BrowserColorScheme::Dark => "dark",
            },
            "brave_extension_installed": self.brave_extension_installed,
            "update_factory_creations": self.update_factory_creations,
            "client_base_initializations": self.client_base.initialized,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_bool, state_str, state_u64};
        let mut applied = 0;
        if let Some(scheme) = state_str(state, "browser_color_scheme") {
            self.theme_service.set_browser_color_scheme(match scheme {
                "light" => BrowserColorScheme::Light,
                "dark" => BrowserColorScheme::Dark,
                _ => BrowserColorScheme::System,
            });
            applied += 1;
        }
        if let Some(installed) = state_bool(state, "brave_extension_installed") {
            self.brave_extension_installed = installed;
            applied += 1;
        }
        if let Some(count) = state_u64(state, "update_factory_creations") {
            if let Ok(count) = u32::try_from(count) {
                self.update_factory_creations = count;
                applied += 1;
            }
        }
        if let Some(count) = state_u64(state, "client_base_initializations") {
            if let Ok(count) = u32::try_from(count) {
                self.client_base.initialized = count;
                applied += 1;
            }
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_service_registers_features_and_component() {
        let mut service = ProfileExtensions::new(ProfileExtensionsConfig {
            enable_web_discovery: true,
            web_discovery_enabled_pref: true,
            ..Default::default()
        });
        assert_eq!(service.client_base_initializations(), 1);
        assert_eq!(
            service.json_sources_loaded(),
            ["IDR_BRAVE_EXTENSION_API_FEATURES"]
        );
        assert!(service.api_feature_names().contains(&"braveTheme"));
        assert_eq!(service.feature_table_sizes(), (2, 0, 0, 0));
        assert_eq!(service.api_schema("braveTheme"), (true, "generated-schema"));
        assert_eq!(service.api_schema("unknown"), (false, ""));

        let outcome = service.add_default_component_extensions(false, false);
        assert_eq!(
            outcome.decision,
            UpdateBraveExtensionDecision::Add {
                set_background: true
            }
        );
        assert_eq!(outcome.steps, ["base", "update-brave-extension"]);
        assert_eq!(outcome.manifest.manifest_version, 2);
        assert!(outcome.manifest.has_key);
        assert!(service.brave_extension_installed());
        assert!(service.must_remain_installed(BRAVE_EXTENSION_ID));
        assert!(!service.must_remain_installed("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));

        let unchanged = service.add_default_component_extensions(false, true);
        assert_eq!(
            unchanged.decision,
            UpdateBraveExtensionDecision::SkipReloadUnchanged
        );
    }

    #[test]
    fn scriptable_hide_theme_and_update_policy() {
        let mut service = ProfileExtensions::default();
        let (allowed, error) = service.is_scriptable_url("https://example.com", true);
        assert!(!allowed);
        assert_eq!(error, "This site is protected and cannot be scripted.");
        assert!(service.is_scriptable_url("https://example.com", false).0);
        assert!(service.should_hide_browser_network_request("uphold.com", "/authorize/1"));
        assert!(!service.should_hide_browser_network_request("example.com", "/"));
        assert_eq!(
            service.set_brave_theme_type("Dark"),
            BrowserColorScheme::Dark
        );
        let first = service.extension_update_policy("https://chrome.google.com/");
        let second = service.extension_update_policy("https://example.com/");
        assert!(first.auto_update_default_enabled);
        assert_eq!(first.channel, "stable");
        assert!(!first.send_cookies && !second.send_cookies);
        assert_eq!(first.network_fetcher_factory_creations, 1);
        assert_eq!(second.network_fetcher_factory_creations, 1);
    }

    #[test]
    fn disabled_switch_and_webstore_switch_are_honored() {
        let mut service = ProfileExtensions::new(ProfileExtensionsConfig {
            component_updater_switch: Some("url-source=https://updates.example".into()),
            disable_brave_extension_switch: true,
            ..Default::default()
        });
        assert_eq!(service.webstore_update_url(), "https://updates.example");
        let outcome = service.add_default_component_extensions(true, false);
        assert_eq!(
            outcome.decision,
            UpdateBraveExtensionDecision::ReturnDisabledBySwitch
        );
        assert!(!service.brave_extension_installed());
    }
}
