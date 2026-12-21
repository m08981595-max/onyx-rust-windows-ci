//! ProfileWebDiscovery — طبقة البروفايل في shell مقابل
//! `browser/web_discovery` + `browser/webcompat` في Brave:
//! الخدمة التي تملك وحدات `crates/web-discovery` المترجمة
//! وتغذّيها بأحداث حقيقية (prefs، CTA، patterns، استثناءات
//! webcompat، استخراج DOM، طابور تقارير محلي، بناء تقرير
//! webcompat). قبل هذه الموجة كانت تلك الوحدات جزرًا مترجمة
//! بلا مستدعٍ في shell (عدا `web_discovery_cta_util` في
//! `link_crates`) — خريطة Graphify 2026-12-21.
//!
//! الجزر العشرة الموصولة هنا استعمالًا حقيقيًا لا شكليًا:
//! `web_discovery_features` (بوابة native + `patterns_path`)،
//! `web_discovery_mojom` (أنواع الاستخراج + trait
//! `DocumentExtractor` منفذًا على لقطة DOM)،
//! `web_discovery_pref_names` (أسماء prefs الثمانية كلها
//! مفاتيح تخزين فعلية)، `web_discovery_util` (backoff،
//! بناء نقاط النهاية، فك/استخراج الاستعلام، تاريخ الخادم،
//! سقف حجم الرد)، `webcompat_exceptions_service` (تحميل
//! القواعد و`get_patterns` ومطابقة المضيف)،
//! `webcompat_features` (بوابة خدمة الاستثناءات)،
//! `webcompat_reporter_buildflags` (حارس حجب نقطة Brave)،
//! `webcompat_reporter_fields` (أسماء حقول التقرير كلها +
//! تحويل وضعَي الحجب والبصمة)، `webcompat_reporter_mojom`
//! (`ReportInfo`/الفئات + trait المُبلِّغ منفذًا على مقبض)،
//! `webcompat_reporter_pref_names` (تسجيل prefs الاتصال
//! وقراءتها وكتابتها). وCTA من `web_discovery_cta_util`
//! الموصولة أصلًا تُدار هنا كحالة بروفايل كاملة.
//!
//! حدود صريحة (SPEC بندا 24/25، قرار local-only):
//! - لا شبكة هنا أبدًا: لا جلب patterns ولا إرسال تقارير
//!   ولا double-fetch. ما يُبنى واصفات طلب وطابور محلي
//!   مجدول بـbackoff؛ التنفيذ الخادمي يحتاج مقابلنا الخاص
//!   فيرجع [`ServiceGate::NeedsOwnService`] حتى يزوّد
//!   المضيف نطاق خدمتنا، ووجهة Brave الصريحة (نقطة
//!   `webcompat_reporter_buildflags` أو أي مضيف `brave.com`)
//!   محجوبة بـ[`ServiceGate::BlockedBraveEndpoint`] لا
//!   تُطلب ولا تُكتب في الطابور كوجهة.
//! - prefs وطابور وعدّادات في ذاكرة الخدمة؛ الحفظ الدائم
//!   عند المضيف عبر [`ProfileWebDiscovery::export_prefs`]
//!   و[`ProfileWebDiscovery::import_prefs`] وتصدير الطابور
//!   بمفاتيح أسماء prefs نفسها. مواد الاعتماد المجهولة
//!   (`rsa_priv_key`/`anon_creds`) لا تُولَّد هنا ولا
//!   تُعرض: تُحفظ كما زوّدها المضيف إن زوّدها، وتُحجب من
//!   التصدير العادي ومن `Debug`.
//! - لقطة DOM يزوّدها المضيف (CEF لاحقًا)؛ محددات CSS
//!   المدعومة مجموعة فرعية موثقة عند [`DomSnapshotExtractor`]
//!   لا محرك محددات كاملًا. تحليل `ContentSettingsPattern`
//!   الكامل عند حد الربط كما في الوحدة المترجمة؛ المطابقة
//!   هنا مضيف/[*.]مضيف فقط.
//! - خدمة الاستثناءات المترجمة لا تعرض إدخال قواعد إلا
//!   `set_rules_for_testing` وبناء مسار الملف؛ التحميل هنا
//!   عبرهما بصراحة حتى يصل حد `LocalDataFilesService`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use onyx_rust_web_discovery::web_discovery_cta_util::{
    get_web_discovery_cta_state, get_web_discovery_current_cta_id,
    set_web_discovery_cta_state_to_prefs, should_show_web_discovery_info_bar,
    PrefValue as CtaPrefValue, WebDiscoveryCTAState, K_WEB_DISCOVERY_CTA_STATE,
};
use onyx_rust_web_discovery::web_discovery_features::{
    k_brave_web_discovery_native, k_patterns_path, BaseFeature, FeatureParam,
};
use onyx_rust_web_discovery::web_discovery_mojom::{
    AttributeResult, DocumentExtractor, SelectAttributeRequest, SelectRequest,
};
use onyx_rust_web_discovery::web_discovery_pref_names::{
    RequestQueuePrefName, K_ANONYMOUS_CREDENTIALS_DICT, K_CREDENTIAL_RSA_PRIVATE_KEY,
    K_PAGE_COUNTS, K_PATTERNS_RETRIEVAL_TIME, K_SCHEDULED_DOUBLE_FETCHES, K_SCHEDULED_REPORTS,
    K_USED_BASENAME_COUNTS, K_WEB_DISCOVERY_ENABLED,
};
use onyx_rust_web_discovery::web_discovery_util::{
    create_resource_request, decode_url_component, extract_value_from_query_string,
    format_server_date, get_anonymous_hpn_host, get_direct_hpn_host, get_patterns_endpoint,
    get_quorum_host, transform_to_alphanumeric, ResourceRequest, ServicesDomain, K_BACKOFF_POLICY,
    K_COLLECTOR_HOST_SWITCH, K_CURRENT_VERSION, K_MAX_RESPONSE_SIZE, K_PATTERNS_URL_SWITCH,
    K_VERSION_HEADER,
};
use onyx_rust_web_discovery::webcompat_exceptions_service::{
    ContentSettingsType, WebcompatExceptionsService, K_WEBCOMPAT_NAMES_TO_TYPE,
    WEBCOMPAT_EXCEPTIONS_JSON_FILE,
};
use onyx_rust_web_discovery::webcompat_features::K_BRAVE_WEBCOMPAT_EXCEPTIONS_SERVICE;
use onyx_rust_web_discovery::webcompat_reporter_buildflags::WEBCOMPAT_REPORT_API_ENDPOINT;
use onyx_rust_web_discovery::webcompat_reporter_fields::{
    get_ad_block_mode_string, get_fingerprint_mode_string, AdBlockMode, FingerprintMode,
    K_ADBLOCK_ONLY_MODE_ENABLED_FIELD, K_AD_BLOCK_COMPONENTS_VERSION_FIELD, K_AD_BLOCK_LISTS_FIELD,
    K_AD_BLOCK_SETTING_FIELD, K_API_KEY_FIELD, K_BLOCK_SCRIPTS_FIELD, K_BRAVE_VPN_ENABLED_FIELD,
    K_CATEGORY_FIELD, K_CHANNEL_FIELD, K_COMPONENTS, K_CONTACT_FIELD,
    K_CONTACT_INFO_SAVE_FLAG_FIELD, K_COOKIE_POLICY_FIELD, K_DETAILS_FIELD, K_DOMAIN_FIELD,
    K_FP_BLOCK_SETTING_FIELD, K_IS_ERROR_PAGE, K_LANGUAGES_FIELD, K_LANGUAGE_FARBLING_FIELD,
    K_SHIELDS_ENABLED_FIELD, K_SITE_URL_FIELD, K_UI_SOURCE_FIELD, K_VERSION_FIELD,
    K_WEBCOMPAT_REPORT_ERRORS_FIELD,
};
use onyx_rust_web_discovery::webcompat_reporter_mojom::{
    ComponentInfo, ReportInfo, WebcompatCategory, WebcompatCategoryItem, WebcompatReporterHandler,
};
use onyx_rust_web_discovery::webcompat_reporter_pref_names::{
    register_profile_prefs as register_reporter_profile_prefs, PrefRegistrySimple,
    K_CONTACT_INFO_PREFS, K_CONTACT_INFO_SAVE_FLAG_PREFS,
};
use onyx_rust_web_discovery::webcompat_reporter_utils::send_component_version_in_report;

/// بوابة أي فعل خادمي: القرار المحلي جاهز دائمًا، والتنفيذ
/// يحتاج خدمتنا المقابلة؛ وجهة Brave محجوبة صراحة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceGate {
    /// نطاق/نقطة خدمتنا مزوّدة وغير Brave: الواصف جاهز
    /// ليُنفَّذ عند المضيف (لا شبكة في هذه الوحدة).
    ReadyForOwnService,
    /// لا مقابل عندنا بعد: يبقى العمل في الطابور المحلي.
    NeedsOwnService,
    /// الوجهة المزوّدة هي Brave نفسها: محجوبة، لا تُطلب.
    BlockedBraveEndpoint,
    /// الميزة/الـpref مطفأة فلا فعل أصلًا.
    DisabledByDecision,
}

/// قيمة pref بروفايل كما يحفظها المضيف ويعيدها؛ القاموس
/// أزواج مرتبة كما حدود الوحدات المترجمة.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfilePrefValue {
    Null,
    Bool(bool),
    String(String),
    Int(i64),
    Dict(Vec<(String, ProfilePrefValue)>),
    List(Vec<ProfilePrefValue>),
}

impl ProfilePrefValue {
    fn as_bool(&self) -> Option<bool> {
        match self {
            ProfilePrefValue::Bool(value) => Some(*value),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            ProfilePrefValue::String(value) => Some(value),
            _ => None,
        }
    }
    fn as_int(&self) -> Option<i64> {
        match self {
            ProfilePrefValue::Int(value) => Some(*value),
            _ => None,
        }
    }
}

/// سجل prefs محلي: ينفذ حد `PrefRegistrySimple` المترجم
/// (تسجيل webcompat reporter) ويملك قيم البروفايل كلها.
/// التسجيل لا يطغى على قيمة موجودة كما `PrefService`.
#[derive(Debug, Default)]
pub struct LocalPrefRegistry {
    values: BTreeMap<String, ProfilePrefValue>,
}

impl LocalPrefRegistry {
    fn register(&mut self, name: &str, default: ProfilePrefValue) {
        self.values.entry(name.to_string()).or_insert(default);
    }
    fn get(&self, name: &str) -> Option<&ProfilePrefValue> {
        self.values.get(name)
    }
    fn set(&mut self, name: &str, value: ProfilePrefValue) {
        self.values.insert(name.to_string(), value);
    }
}

impl PrefRegistrySimple for LocalPrefRegistry {
    fn register_boolean_pref(&mut self, name: &str, default_value: bool) {
        self.register(name, ProfilePrefValue::Bool(default_value));
    }
    fn register_string_pref(&mut self, name: &str, default_value: &str) {
        self.register(name, ProfilePrefValue::String(default_value.to_string()));
    }
}

/// تهيئة المضيف: ما كان في Brave قرارات بناء/FeatureList/
/// سياسة/مزوّد بحث/نطاق خدمات، مداخل صريحة هنا.
#[derive(Debug, Clone, Default)]
pub struct WebDiscoveryConfig {
    /// منصة البناء لفرعَي `kBraveWebDiscoveryNative` و
    /// `kPatternsPath` (شرط Android وقت الترجمة في الأصل).
    pub is_android: bool,
    /// قيمة FeatureList الحالية إن زوّدها المضيف؛ غيابها
    /// يعني افتراضي التعريف المترجم.
    pub native_feature_override: Option<bool>,
    /// قيمة FeatureList لخدمة استثناءات webcompat.
    pub exceptions_feature_override: Option<bool>,
    /// `IsManagedPreference(kWebDiscoveryEnabled)`: سياسة
    /// تدير الـpref فلا CTA ولا تغيير من المستخدم.
    pub web_discovery_managed: bool,
    /// هل مزوّد البحث الافتراضي هو مزوّد CTA المطلوب؟
    /// `None` غياب مزوّد افتراضي (حد CTA المترجم).
    pub default_search_provider_matches_cta: Option<bool>,
    /// لاحقة نطاق خدمتنا المقابلة (مثل `wdp.onyx.example`)
    /// تُركَّب عليها بادئات collector/quorum/patterns
    /// المترجمة. غيابها = `NeedsOwnService`، وأي لاحقة
    /// Brave محجوبة.
    pub own_services_domain_suffix: Option<String>,
    /// قيمة `--wdp-collector-host` إن مرّرها المضيف.
    pub collector_host_switch: Option<String>,
    /// قيمة `--wdp-patterns-url` إن مرّرها المضيف.
    pub patterns_url_switch: Option<String>,
    /// نقطة نهاية webcompat لخدمتنا إن قامت؛ غيابها طابور
    /// محلي، وقيمة Brave محجوبة.
    pub own_webcompat_endpoint: Option<String>,
    /// قناة/إصدار البناء لحقول التقرير الافتراضية.
    pub channel: Option<String>,
    pub version: Option<String>,
}

impl WebDiscoveryConfig {
    /// بناء التهيئة من مفاتيح سطر أوامر المضيف بأسماء
    /// المفاتيح المترجمة نفسها (`wdp-collector-host` و
    /// `wdp-patterns-url`)؛ بقية الحقول افتراضية تُضبط بعدها.
    pub fn from_switches(switches: &BTreeMap<String, String>) -> Self {
        WebDiscoveryConfig {
            collector_host_switch: switches.get(K_COLLECTOR_HOST_SWITCH).cloned(),
            patterns_url_switch: switches.get(K_PATTERNS_URL_SWITCH).cloned(),
            ..WebDiscoveryConfig::default()
        }
    }

    /// أسماء مفاتيح سطر الأوامر كما في الوحدة المترجمة.
    pub fn switch_names() -> [&'static str; 2] {
        [K_COLLECTOR_HOST_SWITCH, K_PATTERNS_URL_SWITCH]
    }
}

/// حد `brave_domains::GetServicesDomain` لخدمتنا: البادئة
/// المترجمة (`collector.wdp` إلخ) على لاحقة نطاقنا المزوّدة.
struct OwnServicesDomain {
    suffix: String,
}

impl ServicesDomain for OwnServicesDomain {
    fn get_services_domain(&self, prefix: &str) -> String {
        format!("{prefix}.{}", self.suffix)
    }
}

/// هل الوجهة Brave؟ نقطة buildflags حرفيًا أو أي مضيف
/// `brave.com`/`*.brave.com` في رابط أو لاحقة نطاق.
fn is_brave_destination(destination: &str) -> bool {
    if destination == WEBCOMPAT_REPORT_API_ENDPOINT {
        return true;
    }
    let host = host_of(destination).unwrap_or_else(|| destination.trim().to_ascii_lowercase());
    host == "brave.com" || host.ends_with(".brave.com")
}

/// مضيف رابط `scheme://[userinfo@]host[:port][/...]`
/// مفكوك الترميز، أو `None` لغير الرابط المطلق.
fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit('@').next()?;
    let host = authority.split(':').next()?;
    if host.is_empty() {
        return None;
    }
    Some(decode_url_component(host).to_ascii_lowercase())
}

/// مطابقة نمط مضيف: `[*.]example.com` و`*.example.com`
/// للمضيف ونطاقاته الفرعية، والنصي للمضيف حرفيًا، و`*`
/// للكل. نمط برابط يُختزل لمضيفه. (تحليل
/// `ContentSettingsPattern` الكامل حد ربط موثق أعلى.)
fn host_pattern_matches(pattern: &str, host: &str) -> bool {
    let pattern = pattern.trim().to_ascii_lowercase();
    if pattern == "*" {
        return true;
    }
    let pattern_host = host_of(&pattern).unwrap_or(pattern);
    if let Some(base) = pattern_host
        .strip_prefix("[*.]")
        .or_else(|| pattern_host.strip_prefix("*."))
    {
        host == base || host.ends_with(&format!(".{base}"))
    } else {
        host == pattern_host
    }
}

/// عقدة DOM في لقطة المضيف: وسم وسمات (منها `id`/`class`)
/// ونص، وسلسلة أسلافها من الجذر للأب لمحددات النسل.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DomNode {
    pub tag: String,
    pub attributes: Vec<(String, String)>,
    pub text: String,
    pub ancestors: Vec<DomAncestor>,
}

/// سلف واحد في سلسلة عقدة (وسم وسمات فقط).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DomAncestor {
    pub tag: String,
    pub attributes: Vec<(String, String)>,
}

impl DomNode {
    pub fn new(tag: &str) -> Self {
        DomNode {
            tag: tag.to_ascii_lowercase(),
            ..DomNode::default()
        }
    }
    pub fn attr(mut self, name: &str, value: &str) -> Self {
        self.attributes
            .push((name.to_ascii_lowercase(), value.to_string()));
        self
    }
    pub fn text(mut self, text: &str) -> Self {
        self.text = text.to_string();
        self
    }
    pub fn ancestor(mut self, tag: &str, attributes: Vec<(String, String)>) -> Self {
        self.ancestors.push(DomAncestor {
            tag: tag.to_ascii_lowercase(),
            attributes: attributes
                .into_iter()
                .map(|(name, value)| (name.to_ascii_lowercase(), value))
                .collect(),
        });
        self
    }
    fn attribute(&self, name: &str) -> Option<&str> {
        attribute_of(&self.attributes, name)
    }
}

fn attribute_of<'a>(attributes: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attributes
        .iter()
        .find(|(entry, _)| entry.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// لقطة DOM لصفحة واحدة كما يسلّمها المضيف.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DomSnapshot {
    pub url: String,
    pub elements: Vec<DomNode>,
}

/// مركّب محدد واحد: وسم اختياري و`#id`/`.class`/`[attr]`/
/// `[attr=value]` بأي ترتيب.
#[derive(Debug, Default, PartialEq, Eq)]
struct CompoundSelector {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    attributes: Vec<(String, Option<String>)>,
}

fn parse_compound(text: &str) -> Option<CompoundSelector> {
    let mut selector = CompoundSelector::default();
    let bytes = text.as_bytes();
    let mut i = 0;
    let read_name = |bytes: &[u8], start: &mut usize| -> String {
        let begin = *start;
        while *start < bytes.len()
            && (bytes[*start].is_ascii_alphanumeric() || matches!(bytes[*start], b'-' | b'_'))
        {
            *start += 1;
        }
        text[begin..*start].to_string()
    };
    if i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'*') {
        if bytes[i] == b'*' {
            i += 1;
        } else {
            selector.tag = Some(read_name(bytes, &mut i).to_ascii_lowercase());
        }
    }
    while i < bytes.len() {
        match bytes[i] {
            b'#' => {
                i += 1;
                let name = read_name(bytes, &mut i);
                if name.is_empty() {
                    return None;
                }
                selector.id = Some(name);
            }
            b'.' => {
                i += 1;
                let name = read_name(bytes, &mut i);
                if name.is_empty() {
                    return None;
                }
                selector.classes.push(name);
            }
            b'[' => {
                let close = text[i..].find(']')? + i;
                let inner = &text[i + 1..close];
                let (name, value) = match inner.split_once('=') {
                    Some((name, value)) => (
                        name.trim().to_ascii_lowercase(),
                        Some(
                            value
                                .trim()
                                .trim_matches(|c| c == '"' || c == '\'')
                                .to_string(),
                        ),
                    ),
                    None => (inner.trim().to_ascii_lowercase(), None),
                };
                if name.is_empty() {
                    return None;
                }
                selector.attributes.push((name, value));
                i = close + 1;
            }
            _ => return None,
        }
    }
    Some(selector)
}

fn compound_matches(
    selector: &CompoundSelector,
    tag: &str,
    attributes: &[(String, String)],
) -> bool {
    if let Some(expected) = &selector.tag {
        if !tag.eq_ignore_ascii_case(expected) {
            return false;
        }
    }
    if let Some(id) = &selector.id {
        if attribute_of(attributes, "id") != Some(id.as_str()) {
            return false;
        }
    }
    if !selector.classes.is_empty() {
        let classes: Vec<&str> = attribute_of(attributes, "class")
            .unwrap_or_default()
            .split_whitespace()
            .collect();
        if !selector
            .classes
            .iter()
            .all(|class| classes.contains(&class.as_str()))
        {
            return false;
        }
    }
    selector.attributes.iter().all(
        |(name, value)| match (attribute_of(attributes, name), value) {
            (Some(actual), Some(expected)) => actual == expected,
            (Some(_), None) => true,
            _ => false,
        },
    )
}

/// محدد نسل: مركّبات مفصولة بمسافات؛ الأخير للعنصر نفسه
/// وما قبله تسلسل جزئي مرتب في أسلافه. محدد مشوه لا يطابق
/// شيئًا (خطأ عادي لا إيقاف).
fn selector_matches(selector: &str, node: &DomNode) -> bool {
    let compounds: Option<Vec<CompoundSelector>> =
        selector.split_whitespace().map(parse_compound).collect();
    let Some(compounds) = compounds.filter(|list| !list.is_empty()) else {
        return false;
    };
    let (last, ancestors) = compounds.split_last().expect("non-empty checked");
    if !compound_matches(last, &node.tag, &node.attributes) {
        return false;
    }
    let mut matched = 0;
    for ancestor in &node.ancestors {
        if matched < ancestors.len()
            && compound_matches(&ancestors[matched], &ancestor.tag, &ancestor.attributes)
        {
            matched += 1;
        }
    }
    matched == ancestors.len()
}

/// منفذ `DocumentExtractor` المترجم على لقطة DOM: لكل
/// `SelectRequest` أول عنصر مطابق لجذره، ولكل طلب سمة
/// قيمتها أو `None` عند غيابها كما mojom؛ `sub_selector`
/// يبحث في عنصر لاحق في اللقطة أسلافه تحوي جذرًا مطابقًا.
/// سمة `textContent`/`innerText` تقرأ نص العقدة. مفتاح
/// مكرر: آخر قيمة تغلب (معنى خريطة mojom) بموضعه الأول.
pub struct DomSnapshotExtractor {
    snapshot: DomSnapshot,
}

impl DomSnapshotExtractor {
    pub fn new(snapshot: DomSnapshot) -> Self {
        DomSnapshotExtractor { snapshot }
    }
}

impl DocumentExtractor for DomSnapshotExtractor {
    fn query_element_attributes(&self, requests: Vec<SelectRequest>) -> Vec<AttributeResult> {
        requests
            .into_iter()
            .map(|request| {
                let root_index = self
                    .snapshot
                    .elements
                    .iter()
                    .position(|node| selector_matches(&request.root_selector, node));
                let mut attribute_values: Vec<(String, Option<String>)> = Vec::new();
                for attribute_request in &request.attribute_requests {
                    let value = root_index.and_then(|index| {
                        extract_attribute(&self.snapshot, index, &request, attribute_request)
                    });
                    if let Some(existing) = attribute_values
                        .iter_mut()
                        .find(|(key, _)| *key == attribute_request.key)
                    {
                        existing.1 = value;
                    } else {
                        attribute_values.push((attribute_request.key.clone(), value));
                    }
                }
                AttributeResult {
                    root_selector: request.root_selector,
                    attribute_values,
                }
            })
            .collect()
    }
}

fn node_attribute_value(node: &DomNode, attribute: &str) -> Option<String> {
    if attribute.eq_ignore_ascii_case("textContent") || attribute.eq_ignore_ascii_case("innerText")
    {
        return Some(node.text.clone());
    }
    node.attribute(attribute).map(str::to_string)
}

fn extract_attribute(
    snapshot: &DomSnapshot,
    root_index: usize,
    request: &SelectRequest,
    attribute_request: &SelectAttributeRequest,
) -> Option<String> {
    let root = &snapshot.elements[root_index];
    match &attribute_request.sub_selector {
        None => node_attribute_value(root, &attribute_request.attribute),
        Some(sub_selector) => snapshot.elements[root_index + 1..]
            .iter()
            .find(|node| {
                selector_matches(sub_selector, node)
                    && node.ancestors.iter().any(|ancestor| {
                        parse_compound(
                            request
                                .root_selector
                                .split_whitespace()
                                .last()
                                .unwrap_or(""),
                        )
                        .is_some_and(|compound| {
                            compound_matches(&compound, &ancestor.tag, &ancestor.attributes)
                        })
                    })
            })
            .and_then(|node| node_attribute_value(node, &attribute_request.attribute)),
    }
}

/// نمط Web Discovery محلي: مضيف وطلبات استخراج mojom.
/// صيغة JSON المحلية عند [`ProfileWebDiscovery::load_patterns_json`]
/// صيغتنا حتى يقوم مقابل patterns عندنا؛ لا تُدّعى صيغة Brave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryPattern {
    pub id: String,
    pub host_pattern: String,
    pub requests: Vec<SelectRequest>,
}

/// نوع عمل مجدول في الطابور المحلي ومفتاح pref تخزينه
/// المترجم (`scheduled_reports`/`scheduled_double_fetches`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueKind {
    DiscoveryReport,
    WebcompatReport,
    DoubleFetch,
}

impl QueueKind {
    pub fn pref_name(self) -> RequestQueuePrefName {
        match self {
            QueueKind::DiscoveryReport | QueueKind::WebcompatReport => K_SCHEDULED_REPORTS,
            QueueKind::DoubleFetch => K_SCHEDULED_DOUBLE_FETCHES,
        }
    }
}

/// عمل مجدول محليًا: حمولة أزواج مرتبة، محاولات، وموعد
/// المحاولة التالية بـbackoff المترجم. لا وجهة شبكية فيه؛
/// الوجهة تُبنى عند التنفيذ من تهيئة خدمتنا وحدها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedRequest {
    pub id: u64,
    pub kind: QueueKind,
    pub url: String,
    pub payload: Vec<(String, String)>,
    pub attempts: u32,
    pub created_ms: i64,
    pub next_attempt_ms: i64,
    /// تاريخ الخادم `YYYYMMDD` بصيغة الوحدة المترجمة.
    pub server_date: String,
}

/// واصف طلب لخدمتنا: `ResourceRequest` المترجم (بيانات
/// اعتماد محذوفة) وترويسة الإصدار وبوابة التنفيذ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnServiceRequest {
    pub resource: ResourceRequest,
    pub headers: Vec<(String, String)>,
    pub gate: ServiceGate,
}

/// نتيجة استخراج لقطة بنمط واحد وما جُدول عنها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractionOutcome {
    pub pattern_id: String,
    pub results: Vec<AttributeResult>,
    pub queued_report_id: Option<u64>,
    pub gate: ServiceGate,
}

/// قيمة حقل في حمولة تقرير webcompat المبنية بأسماء
/// الحقول المترجمة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportFieldValue {
    Text(String),
    Bool(bool),
    TextList(Vec<String>),
    Components(Vec<ComponentInfo>),
}

/// سياق بناء تقرير webcompat مما لا يحمله `ReportInfo`:
/// فئة mojom، مصدر الواجهة، صفحة خطأ، وضعا الحجب/البصمة،
/// ومفتاح API خدمتنا العابر (لا يُحفظ في الطابور أبدًا).
#[derive(Debug, Clone, Default)]
pub struct WebcompatReportContext {
    pub category: Option<WebcompatCategory>,
    pub ui_source: Option<String>,
    pub is_error_page: bool,
    pub domain: Option<String>,
    pub ad_block_mode: Option<AdBlockMode>,
    pub fingerprint_mode: Option<FingerprintMode>,
    pub own_api_key: Option<String>,
}

/// تقرير webcompat مبني ومجدول محليًا: `ReportInfo` بعد
/// إكماله، حقوله بأسماء المترجم، ومعرّف الطابور وبوابته.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltWebcompatReport {
    pub info: ReportInfo,
    pub fields: Vec<(&'static str, ReportFieldValue)>,
    pub queued_report_id: u64,
    pub gate: ServiceGate,
}

/// أخطاء عادية للخدمة (لا إيقاف فوري لأي منها).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebDiscoveryError {
    /// الـpref مدارة بسياسة فلا تغيير من المستخدم.
    ManagedByPolicy,
    /// JSON patterns/استثناءات مشوه أو ناقص الحقول.
    MalformedPatterns(String),
    /// ملف استثناءات بغير اسم المترجم.
    UnexpectedExceptionsFile(String),
    /// رد خدمتنا أكبر من سقف الوحدة المترجمة.
    ResponseTooLarge { size: usize, max: usize },
    /// لا رابط `url` في استعلام double-fetch.
    MissingDoubleFetchUrl,
}

/// تاريخ `YYYYMMDD` من ميلي ثانية Unix بصيغة الوحدة
/// المترجمة؛ تحويل مدني قياسي (خوارزمية Hinnant).
fn server_date_of_ms(now_ms: i64) -> String {
    let days = now_ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format_server_date(year as i32, month as i32, day as i32)
}

/// خدمة Web Discovery/webcompat للبروفايل: تملك prefs وCTA
/// وpatterns واستثناءات webcompat والطابور المحلي، على نمط
/// طبقة `browser/` في Brave فوق وحدات `components/`.
pub struct ProfileWebDiscovery {
    config: WebDiscoveryConfig,
    prefs: LocalPrefRegistry,
    cta_state: WebDiscoveryCTAState,
    exceptions: WebcompatExceptionsService,
    patterns: Vec<DiscoveryPattern>,
    queue: Vec<QueuedRequest>,
    next_queue_id: u64,
    last_components: Vec<ComponentInfo>,
}

impl std::fmt::Debug for ProfileWebDiscovery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // مواد الاعتماد لا تظهر هنا أبدًا؛ عدّادات فقط.
        f.debug_struct("ProfileWebDiscovery")
            .field("web_discovery_enabled", &self.web_discovery_enabled())
            .field("patterns", &self.patterns.len())
            .field("queued", &self.queue.len())
            .field("credentials_present", &self.anonymous_credentials_present())
            .finish_non_exhaustive()
    }
}

impl Default for ProfileWebDiscovery {
    fn default() -> Self {
        Self::new(WebDiscoveryConfig::default())
    }
}

impl ProfileWebDiscovery {
    /// إنشاء الخدمة وتسجيل prefs: أسماء Web Discovery
    /// الثمانية بافتراضياتها، وحالة CTA، وتسجيل webcompat
    /// reporter المترجم نفسه على سجلنا المحلي.
    pub fn new(config: WebDiscoveryConfig) -> Self {
        let mut prefs = LocalPrefRegistry::default();
        prefs.register(K_WEB_DISCOVERY_ENABLED, ProfilePrefValue::Bool(false));
        prefs.register(
            K_CREDENTIAL_RSA_PRIVATE_KEY,
            ProfilePrefValue::String(String::new()),
        );
        prefs.register(
            K_ANONYMOUS_CREDENTIALS_DICT,
            ProfilePrefValue::Dict(Vec::new()),
        );
        prefs.register(
            K_SCHEDULED_DOUBLE_FETCHES.as_str(),
            ProfilePrefValue::List(Vec::new()),
        );
        prefs.register(
            K_SCHEDULED_REPORTS.as_str(),
            ProfilePrefValue::List(Vec::new()),
        );
        prefs.register(K_USED_BASENAME_COUNTS, ProfilePrefValue::Dict(Vec::new()));
        prefs.register(K_PAGE_COUNTS, ProfilePrefValue::Dict(Vec::new()));
        prefs.register(K_PATTERNS_RETRIEVAL_TIME, ProfilePrefValue::Int(0));
        prefs.register(
            K_WEB_DISCOVERY_CTA_STATE,
            ProfilePrefValue::Dict(Vec::new()),
        );
        register_reporter_profile_prefs(&mut prefs);
        let cta_id = get_web_discovery_current_cta_id("", false).to_string();
        ProfileWebDiscovery {
            config,
            prefs,
            cta_state: WebDiscoveryCTAState {
                id: cta_id,
                ..WebDiscoveryCTAState::default()
            },
            exceptions: WebcompatExceptionsService::new(),
            patterns: Vec::new(),
            queue: Vec::new(),
            next_queue_id: 1,
            last_components: Vec::new(),
        }
    }

    pub fn config(&self) -> &WebDiscoveryConfig {
        &self.config
    }

    // ---- features ----

    /// تعريف `kBraveWebDiscoveryNative` المترجم لمنصة البناء.
    pub fn native_feature(&self) -> BaseFeature {
        k_brave_web_discovery_native(self.config.is_android)
    }

    /// هل التنفيذ الأصلي مفعّل؟ قيمة المضيف إن زوّدها وإلا
    /// افتراضي التعريف (Android مفعّل، غيره مطفأ كما الأصل).
    pub fn native_enabled(&self) -> bool {
        self.config
            .native_feature_override
            .unwrap_or_else(|| self.native_feature().enabled_by_default)
    }

    /// param `patterns_path` المترجم بقيمته الافتراضية.
    pub fn patterns_path_param(&self) -> FeatureParam<&'static str> {
        k_patterns_path(self.config.is_android)
    }

    /// مسار patterns المحسوم كما يبنيه `GetPatternsEndpoint`:
    /// قيمة param أو `patterns.gz` عند فراغها (غير Android).
    pub fn resolved_patterns_path(&self) -> &'static str {
        let param = self.patterns_path_param().default_value;
        if param.is_empty() {
            "patterns.gz"
        } else {
            param
        }
    }

    /// تعريف feature خدمة استثناءات webcompat المترجم.
    pub fn exceptions_feature(&self) -> BaseFeature {
        K_BRAVE_WEBCOMPAT_EXCEPTIONS_SERVICE
    }

    pub fn exceptions_enabled(&self) -> bool {
        self.config
            .exceptions_feature_override
            .unwrap_or(K_BRAVE_WEBCOMPAT_EXCEPTIONS_SERVICE.enabled_by_default)
    }

    // ---- prefs ----

    pub fn web_discovery_enabled(&self) -> bool {
        self.prefs
            .get(K_WEB_DISCOVERY_ENABLED)
            .and_then(ProfilePrefValue::as_bool)
            .unwrap_or(false)
    }

    /// ضبط pref التفعيل من إعدادات المستخدم؛ المدارة بسياسة
    /// تُرفض كما يمنعها قرار CTA المترجم من الظهور أصلًا.
    pub fn set_web_discovery_enabled(&mut self, enabled: bool) -> Result<(), WebDiscoveryError> {
        if self.config.web_discovery_managed {
            return Err(WebDiscoveryError::ManagedByPolicy);
        }
        self.prefs
            .set(K_WEB_DISCOVERY_ENABLED, ProfilePrefValue::Bool(enabled));
        Ok(())
    }

    /// هل مواد الاعتماد المجهولة موجودة؟ حضور فقط، لا قيمة
    /// تُعرض من هذه الواجهة.
    pub fn anonymous_credentials_present(&self) -> bool {
        let key_present = self
            .prefs
            .get(K_CREDENTIAL_RSA_PRIVATE_KEY)
            .and_then(ProfilePrefValue::as_str)
            .is_some_and(|value| !value.is_empty());
        let creds_present = matches!(
            self.prefs.get(K_ANONYMOUS_CREDENTIALS_DICT),
            Some(ProfilePrefValue::Dict(entries)) if !entries.is_empty()
        );
        key_present && creds_present
    }

    /// استلام مواد اعتماد من المضيف/خدمتنا وحفظها في
    /// prefَيها المترجمين؛ لا توليد ولا استعمال تشفيري هنا.
    pub fn store_anonymous_credentials(
        &mut self,
        rsa_private_key: String,
        credentials: Vec<(String, ProfilePrefValue)>,
    ) {
        self.prefs.set(
            K_CREDENTIAL_RSA_PRIVATE_KEY,
            ProfilePrefValue::String(rsa_private_key),
        );
        self.prefs.set(
            K_ANONYMOUS_CREDENTIALS_DICT,
            ProfilePrefValue::Dict(credentials),
        );
    }

    /// تصدير prefs للحفظ الدائم عند المضيف، محجوبة منه
    /// مواد الاعتماد؛ الطابور يُصدَّر وحده بمفاتيحه.
    pub fn export_prefs(&self) -> Vec<(String, ProfilePrefValue)> {
        self.prefs
            .values
            .iter()
            .filter(|(name, _)| {
                name.as_str() != K_CREDENTIAL_RSA_PRIVATE_KEY
                    && name.as_str() != K_ANONYMOUS_CREDENTIALS_DICT
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }

    /// استيراد prefs محفوظة؛ أسماء غير مسجلة تُقبل كما هي
    /// (حفظ المضيف أعم من هذه الخدمة) وحالة CTA تُقرأ منها.
    pub fn import_prefs(&mut self, values: impl IntoIterator<Item = (String, ProfilePrefValue)>) {
        for (name, value) in values {
            self.prefs.set(&name, value);
        }
        self.refresh_cta_state_from_prefs();
    }

    fn count_dict(&self, name: &str) -> Vec<(String, i64)> {
        match self.prefs.get(name) {
            Some(ProfilePrefValue::Dict(entries)) => entries
                .iter()
                .filter_map(|(key, value)| value.as_int().map(|count| (key.clone(), count)))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn increment_count(&mut self, name: &str, key: &str) {
        let mut counts = self.count_dict(name);
        if let Some((_, count)) = counts.iter_mut().find(|(entry, _)| entry == key) {
            *count += 1;
        } else {
            counts.push((key.to_string(), 1));
        }
        self.prefs.set(
            name,
            ProfilePrefValue::Dict(
                counts
                    .into_iter()
                    .map(|(key, count)| (key, ProfilePrefValue::Int(count)))
                    .collect(),
            ),
        );
    }

    /// عدّادات الصفحات لكل مضيف (`page_counts`).
    pub fn page_counts(&self) -> Vec<(String, i64)> {
        self.count_dict(K_PAGE_COUNTS)
    }

    /// عدّادات أسماء الملفات المستعملة أبجديًا رقميًا
    /// (`used_basename_counts`).
    pub fn used_basename_counts(&self) -> Vec<(String, i64)> {
        self.count_dict(K_USED_BASENAME_COUNTS)
    }

    // ---- CTA ----

    pub fn cta_state(&self) -> &WebDiscoveryCTAState {
        &self.cta_state
    }

    /// قراءة حالة CTA من قاموس prefها بالدالة المترجمة.
    pub fn refresh_cta_state_from_prefs(&mut self) {
        let dict: Vec<(&str, CtaPrefValue)> = match self.prefs.get(K_WEB_DISCOVERY_CTA_STATE) {
            Some(ProfilePrefValue::Dict(entries)) => entries
                .iter()
                .filter_map(|(key, value)| {
                    let converted = match (key.as_str(), value) {
                        (_, ProfilePrefValue::String(text)) => CtaPrefValue::String(text.clone()),
                        (_, ProfilePrefValue::Int(number)) => CtaPrefValue::Int(*number as i32),
                        (_, ProfilePrefValue::Bool(flag)) => CtaPrefValue::Bool(*flag),
                        _ => return None,
                    };
                    Some((key.as_str(), converted))
                })
                .collect(),
            _ => Vec::new(),
        };
        // last_displayed محفوظ Int ميكروثانية؛ الدالة المترجمة
        // تقرأه Time، فنمرره بصيغته عند وجوده.
        let mut dict = dict;
        if let Some(ProfilePrefValue::Dict(entries)) = self.prefs.get(K_WEB_DISCOVERY_CTA_STATE) {
            let stored = entries
                .iter()
                .find(|(key, _)| key == "last_displayed")
                .map(|(_, value)| value.clone());
            let time = match stored {
                Some(ProfilePrefValue::Int(micros)) => Some(CtaPrefValue::Time(Some(micros))),
                Some(ProfilePrefValue::Null) => Some(CtaPrefValue::Time(None)),
                _ => None,
            };
            if let Some(time) = time {
                // القيمة المخزنة Int/Null لم تدخل القاموس أعلاه
                // بصيغة Time؛ نضيفها بمفتاحها الثابت.
                dict.retain(|(key, _)| *key != "last_displayed");
                dict.push(("last_displayed", time));
            }
        }
        let current_id = get_web_discovery_current_cta_id("", false);
        self.cta_state = get_web_discovery_cta_state(&dict, current_id);
    }

    fn persist_cta_state(&mut self) {
        let entries = set_web_discovery_cta_state_to_prefs(&self.cta_state)
            .into_iter()
            .map(|(key, value)| {
                let converted = match value {
                    CtaPrefValue::String(text) => ProfilePrefValue::String(text),
                    CtaPrefValue::Int(number) => ProfilePrefValue::Int(i64::from(number)),
                    CtaPrefValue::Bool(flag) => ProfilePrefValue::Bool(flag),
                    CtaPrefValue::Time(Some(micros)) => ProfilePrefValue::Int(micros),
                    CtaPrefValue::Time(None) | CtaPrefValue::Other => ProfilePrefValue::Null,
                };
                (key.to_string(), converted)
            })
            .collect();
        self.prefs
            .set(K_WEB_DISCOVERY_CTA_STATE, ProfilePrefValue::Dict(entries));
    }

    /// قرار إظهار شريط CTA بالدالة المترجمة حرفيًا؛
    /// `now_micros` وقت المضيف بميكروثانية كما حدها.
    pub fn should_show_cta(&self, now_micros: i64) -> bool {
        should_show_web_discovery_info_bar(
            self.web_discovery_enabled(),
            self.config.web_discovery_managed,
            Some(self.config.default_search_provider_matches_cta),
            &self.cta_state,
            now_micros,
        )
    }

    /// تسجيل عرض CTA فعلي: عدّاد ووقت، ويُحفظ في prefه.
    pub fn record_cta_shown(&mut self, now_micros: i64) {
        self.cta_state.count += 1;
        self.cta_state.last_displayed = Some(now_micros);
        self.persist_cta_state();
    }

    /// رفض المستخدم الصريح: لا يظهر CTA بعدها.
    pub fn dismiss_cta(&mut self) {
        self.cta_state.dismissed = true;
        self.persist_cta_state();
    }

    /// قبول CTA: تفعيل pref الاكتشاف وإغلاق الشريط.
    pub fn accept_cta(&mut self) -> Result<(), WebDiscoveryError> {
        self.set_web_discovery_enabled(true)?;
        self.cta_state.dismissed = true;
        self.persist_cta_state();
        Ok(())
    }
}

impl ProfileWebDiscovery {
    // ---- patterns ----

    /// تحميل patterns محلية بصيغتنا JSON:
    /// `[{"id","host","requests":[{"root_selector",
    /// "attributes":[{"sub_selector"?,"key","attribute"}]}]}]`
    /// ويُختم وقت الاسترجاع في prefه المترجم. JSON مشوه
    /// خطأ عادي يبقي patterns السابقة كما هي.
    pub fn load_patterns_json(
        &mut self,
        json: &str,
        retrieved_at_ms: i64,
    ) -> Result<usize, WebDiscoveryError> {
        let root: serde_json::Value = serde_json::from_str(json)
            .map_err(|error| WebDiscoveryError::MalformedPatterns(error.to_string()))?;
        let items = root.as_array().ok_or_else(|| {
            WebDiscoveryError::MalformedPatterns("patterns root is not a list".to_string())
        })?;
        let mut patterns = Vec::new();
        for item in items {
            let field = |name: &str| {
                item.get(name)
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| {
                        WebDiscoveryError::MalformedPatterns(format!("pattern missing {name}"))
                    })
            };
            let mut requests = Vec::new();
            for request in item
                .get("requests")
                .and_then(serde_json::Value::as_array)
                .cloned()
                .unwrap_or_default()
            {
                let root_selector = request
                    .get("root_selector")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| {
                        WebDiscoveryError::MalformedPatterns(
                            "request missing root_selector".to_string(),
                        )
                    })?
                    .to_string();
                let mut attribute_requests = Vec::new();
                for attribute in request
                    .get("attributes")
                    .and_then(serde_json::Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                {
                    let text = |name: &str| {
                        attribute
                            .get(name)
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_string)
                    };
                    attribute_requests.push(SelectAttributeRequest {
                        sub_selector: text("sub_selector"),
                        key: text("key").ok_or_else(|| {
                            WebDiscoveryError::MalformedPatterns(
                                "attribute missing key".to_string(),
                            )
                        })?,
                        attribute: text("attribute").ok_or_else(|| {
                            WebDiscoveryError::MalformedPatterns(
                                "attribute missing attribute".to_string(),
                            )
                        })?,
                    });
                }
                requests.push(SelectRequest {
                    root_selector,
                    attribute_requests,
                });
            }
            patterns.push(DiscoveryPattern {
                id: field("id")?.to_string(),
                host_pattern: field("host")?.to_string(),
                requests,
            });
        }
        let count = patterns.len();
        self.patterns = patterns;
        self.prefs.set(
            K_PATTERNS_RETRIEVAL_TIME,
            ProfilePrefValue::Int(retrieved_at_ms),
        );
        Ok(count)
    }

    pub fn patterns(&self) -> &[DiscoveryPattern] {
        &self.patterns
    }

    /// وقت آخر استرجاع patterns من prefه (0 = لم يُسترجع).
    pub fn patterns_retrieval_time_ms(&self) -> i64 {
        self.prefs
            .get(K_PATTERNS_RETRIEVAL_TIME)
            .and_then(ProfilePrefValue::as_int)
            .unwrap_or(0)
    }

    /// هل حان تحديث patterns؟ لم تُسترجع قط أو تجاوزت عمرها.
    pub fn patterns_stale(&self, now_ms: i64, max_age_ms: i64) -> bool {
        let retrieved = self.patterns_retrieval_time_ms();
        retrieved <= 0 || now_ms.saturating_sub(retrieved) >= max_age_ms
    }

    // ---- webcompat exceptions ----

    /// مسار ملف الاستثناءات كما يبنيه الأصل
    /// (`install_dir/1/webcompat-exceptions.json`) ليقرأه
    /// المضيف ويسلّم محتواه لـ[`Self::load_exceptions_json`].
    pub fn exceptions_file_path(&self, install_dir: &Path) -> PathBuf {
        self.exceptions.on_component_ready("", install_dir, "")
    }

    /// تحميل قواعد الاستثناءات من محتوى ملفها؛ الاسم يفحص
    /// ضد ثابت الوحدة المترجمة حتى لا تُقرأ قائمة غريبة.
    pub fn load_exceptions_file(
        &mut self,
        path: &Path,
        contents: &str,
    ) -> Result<(), WebDiscoveryError> {
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if file_name != WEBCOMPAT_EXCEPTIONS_JSON_FILE {
            return Err(WebDiscoveryError::UnexpectedExceptionsFile(
                file_name.to_string(),
            ));
        }
        self.load_exceptions_json(contents);
        Ok(())
    }

    /// إدخال قواعد الاستثناءات JSON في الخدمة المترجمة
    /// (حدها الوحيد المعروض؛ انظر رأس الملف).
    pub fn load_exceptions_json(&mut self, json: &str) {
        self.exceptions.set_rules_for_testing(json);
    }

    /// أنماط استثناء بنوعه المترجم، فارغة إن أطفأت الـfeature
    /// الخدمة أو لا قواعد للنوع.
    pub fn exception_patterns(&self, webcompat_type: ContentSettingsType) -> Vec<String> {
        if !self.exceptions_enabled() {
            return Vec::new();
        }
        self.exceptions.get_patterns(webcompat_type)
    }

    /// هل ينطبق استثناء مسمى (`language`، `canvas`...) على
    /// رابط؟ الاسم يترجم بنوعه من خريطة الوحدة المترجمة،
    /// والمطابقة على مضيف الرابط بأنماط الخدمة.
    pub fn webcompat_exception_applies(&self, exception_name: &str, url: &str) -> bool {
        let Some(host) = host_of(url) else {
            return false;
        };
        let Some((_, webcompat_type)) = K_WEBCOMPAT_NAMES_TO_TYPE
            .iter()
            .find(|(name, _)| *name == exception_name)
        else {
            return false;
        };
        self.exception_patterns(*webcompat_type)
            .iter()
            .any(|pattern| host_pattern_matches(pattern, &host))
    }

    /// أسماء كل الاستثناءات المنطبقة على رابط، بترتيب خريطة
    /// الوحدة المترجمة — مدخل قرارات Shields عند المضيف.
    pub fn exceptions_for_url(&self, url: &str) -> Vec<&'static str> {
        K_WEBCOMPAT_NAMES_TO_TYPE
            .iter()
            .filter(|(name, _)| self.webcompat_exception_applies(name, url))
            .map(|(name, _)| *name)
            .collect()
    }

    // ---- extraction + queue ----

    fn enqueue(
        &mut self,
        kind: QueueKind,
        url: String,
        payload: Vec<(String, String)>,
        now_ms: i64,
    ) -> u64 {
        let id = self.next_queue_id;
        self.next_queue_id += 1;
        self.queue.push(QueuedRequest {
            id,
            kind,
            url,
            payload,
            attempts: 0,
            created_ms: now_ms,
            next_attempt_ms: now_ms,
            server_date: server_date_of_ms(now_ms),
        });
        id
    }

    /// استخراج لقطة DOM بأنماط مضيفها وجدولة تقرير اكتشاف
    /// محلي لكل نمط مطابق. بوابتان قبل أي عمل: pref التفعيل
    /// وfeature التنفيذ الأصلي؛ مطفأة أيهما لا استخراج ولا
    /// عدّ ولا جدولة. العدّادات (`page_counts` للمضيف و
    /// `used_basename_counts` لاسم ملف الرابط أبجديًا
    /// رقميًا بالدالة المترجمة) تتحدث عند الاستخراج فقط.
    pub fn extract_from_snapshot(
        &mut self,
        snapshot: DomSnapshot,
        now_ms: i64,
    ) -> Vec<ExtractionOutcome> {
        if !self.web_discovery_enabled() || !self.native_enabled() {
            return Vec::new();
        }
        let Some(host) = host_of(&snapshot.url) else {
            return Vec::new();
        };
        let matching: Vec<DiscoveryPattern> = self
            .patterns
            .iter()
            .filter(|pattern| host_pattern_matches(&pattern.host_pattern, &host))
            .cloned()
            .collect();
        if matching.is_empty() {
            return Vec::new();
        }
        self.increment_count(K_PAGE_COUNTS, &host);
        let basename = snapshot
            .url
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_string();
        let mut alphanumeric = decode_url_component(&basename);
        transform_to_alphanumeric(&mut alphanumeric);
        if !alphanumeric.is_empty() {
            self.increment_count(K_USED_BASENAME_COUNTS, &alphanumeric);
        }
        let extractor = DomSnapshotExtractor::new(snapshot.clone());
        let gate = self.own_service_gate();
        matching
            .into_iter()
            .map(|pattern| {
                let results = extractor.query_element_attributes(pattern.requests.clone());
                let mut payload = vec![
                    ("pattern_id".to_string(), pattern.id.clone()),
                    ("url".to_string(), snapshot.url.clone()),
                    ("server_date".to_string(), server_date_of_ms(now_ms)),
                ];
                for result in &results {
                    for (key, value) in &result.attribute_values {
                        if let Some(value) = value {
                            payload.push((key.clone(), value.clone()));
                        }
                    }
                }
                let queued = self.enqueue(
                    QueueKind::DiscoveryReport,
                    snapshot.url.clone(),
                    payload,
                    now_ms,
                );
                ExtractionOutcome {
                    pattern_id: pattern.id,
                    results,
                    queued_report_id: Some(queued),
                    gate,
                }
            })
            .collect()
    }

    /// جدولة double-fetch محليًا لرابط هدف؛ التنفيذ عند
    /// المضيف بعد قيام خدمتنا، والجدولة بـbackoff وحده.
    pub fn schedule_double_fetch(&mut self, target_url: &str, now_ms: i64) -> u64 {
        self.enqueue(
            QueueKind::DoubleFetch,
            target_url.to_string(),
            vec![("url".to_string(), target_url.to_string())],
            now_ms,
        )
    }

    /// جدولة double-fetch من استعلام طلب وارد: قيمة `url`
    /// تستخرج وتفك بالدالتين المترجمتين.
    pub fn schedule_double_fetch_from_query(
        &mut self,
        query_string: &str,
        now_ms: i64,
    ) -> Result<u64, WebDiscoveryError> {
        let target = extract_value_from_query_string(query_string, "url")
            .filter(|value| !value.is_empty())
            .ok_or(WebDiscoveryError::MissingDoubleFetchUrl)?;
        Ok(self.schedule_double_fetch(&target, now_ms))
    }

    /// تأخير المحاولة التالية بسياسة backoff المترجمة:
    /// أخطاء تُتجاهل أولًا، ثم ابتدائي × مضاعف^محاولات بسقف
    /// الأقصى واهتزاز حتمي من معرّف العمل (لا عشوائية هنا).
    pub fn backoff_delay_ms(attempts: u32, seed: u64) -> i64 {
        let policy = K_BACKOFF_POLICY;
        let effective = i64::from(attempts).saturating_sub(i64::from(policy.num_errors_to_ignore));
        if effective <= 0 {
            return 0;
        }
        if policy.always_use_initial_delay {
            return policy.initial_delay_ms;
        }
        let scaled = policy.initial_delay_ms as f64
            * policy
                .multiply_factor
                .powi((effective - 1).clamp(0, 30) as i32);
        let capped = scaled.min(policy.maximum_backoff_ms as f64);
        // اهتزاز حتمي في [-jitter, +jitter] من بذرة العمل.
        let hash = seed
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(attempts % 64);
        let fraction = (hash % 2001) as f64 / 1000.0 - 1.0;
        let jittered = capped * (1.0 + fraction * policy.jitter_factor);
        (jittered.round() as i64).clamp(0, policy.maximum_backoff_ms)
    }

    fn prune_expired(&mut self, now_ms: i64) {
        let lifetime = K_BACKOFF_POLICY.entry_lifetime_ms;
        if lifetime >= 0 {
            self.queue
                .retain(|entry| now_ms.saturating_sub(entry.created_ms) < lifetime);
        }
    }

    /// الأعمال المستحقة الآن بترتيب جدولة الطابور.
    pub fn due_requests(&mut self, now_ms: i64) -> Vec<QueuedRequest> {
        self.prune_expired(now_ms);
        self.queue
            .iter()
            .filter(|entry| entry.next_attempt_ms <= now_ms)
            .cloned()
            .collect()
    }

    pub fn queued_requests(&self) -> &[QueuedRequest] {
        &self.queue
    }

    /// عدّ الطابور بمفتاحَي pref التخزين المترجمين، لتصدير
    /// المضيف وحفظه باسميهما.
    pub fn queue_counts_by_pref(&self) -> Vec<(&'static str, usize)> {
        [K_SCHEDULED_REPORTS, K_SCHEDULED_DOUBLE_FETCHES]
            .into_iter()
            .map(|pref| {
                (
                    pref.as_str(),
                    self.queue
                        .iter()
                        .filter(|entry| entry.kind.pref_name() == pref)
                        .count(),
                )
            })
            .collect()
    }

    /// فشل محاولة تنفيذ عند المضيف: عدّاد وموعد تالٍ
    /// بـbackoff؛ يرجع التأخير أو `None` لمعرّف غائب.
    pub fn record_attempt_failure(&mut self, id: u64, now_ms: i64) -> Option<i64> {
        let entry = self.queue.iter_mut().find(|entry| entry.id == id)?;
        entry.attempts += 1;
        let delay = Self::backoff_delay_ms(entry.attempts, entry.id);
        entry.next_attempt_ms = now_ms.saturating_add(delay);
        Some(delay)
    }

    /// نجاح تنفيذ عند المضيف (بخدمتنا وحدها): إزالة من
    /// الطابور. لا نجاح يُدّعى من هذه الوحدة نفسها.
    pub fn record_attempt_success(&mut self, id: u64) -> bool {
        let before = self.queue.len();
        self.queue.retain(|entry| entry.id != id);
        self.queue.len() != before
    }
}

impl ProfileWebDiscovery {
    // ---- own-service request descriptors (no network) ----

    fn own_service_gate(&self) -> ServiceGate {
        match &self.config.own_services_domain_suffix {
            None => ServiceGate::NeedsOwnService,
            Some(suffix) if is_brave_destination(suffix) => ServiceGate::BlockedBraveEndpoint,
            Some(_) => ServiceGate::ReadyForOwnService,
        }
    }

    fn descriptor(&self, url: String, gate: ServiceGate) -> OwnServiceRequest {
        OwnServiceRequest {
            resource: create_resource_request(url),
            headers: vec![(K_VERSION_HEADER.to_string(), K_CURRENT_VERSION.to_string())],
            gate,
        }
    }

    fn gated_descriptor(
        &self,
        build: impl FnOnce(&OwnServicesDomain) -> String,
    ) -> OwnServiceRequest {
        match &self.config.own_services_domain_suffix {
            None => self.descriptor(String::new(), ServiceGate::NeedsOwnService),
            Some(suffix) if is_brave_destination(suffix) => {
                self.descriptor(String::new(), ServiceGate::BlockedBraveEndpoint)
            }
            Some(suffix) => {
                let domains = OwnServicesDomain {
                    suffix: suffix.clone(),
                };
                self.descriptor(build(&domains), ServiceGate::ReadyForOwnService)
            }
        }
    }

    /// واصف جلب patterns من خدمتنا: مفتاح التجاوز إن زوّده
    /// المضيف (غير Brave) وإلا نقطة patterns المترجمة على
    /// نطاقنا بمسار param المحسوم.
    pub fn patterns_request(&self) -> OwnServiceRequest {
        if let Some(switch) = &self.config.patterns_url_switch {
            if is_brave_destination(switch) {
                return self.descriptor(String::new(), ServiceGate::BlockedBraveEndpoint);
            }
            let domains = OwnServicesDomain {
                suffix: String::new(),
            };
            let url = get_patterns_endpoint(
                Some(switch),
                self.patterns_path_param().default_value,
                &domains,
            );
            return self.descriptor(url, ServiceGate::ReadyForOwnService);
        }
        let param = self.patterns_path_param().default_value;
        self.gated_descriptor(|domains| get_patterns_endpoint(None, param, domains))
    }

    /// واصف مضيف collector (HPN مجهول) لخدمتنا بالمفتاح أو
    /// النطاق، بالدالة المترجمة.
    pub fn collector_request(&self) -> OwnServiceRequest {
        if let Some(switch) = &self.config.collector_host_switch {
            if is_brave_destination(switch) {
                return self.descriptor(String::new(), ServiceGate::BlockedBraveEndpoint);
            }
            let domains = OwnServicesDomain {
                suffix: String::new(),
            };
            let url = get_anonymous_hpn_host(Some(switch), &domains);
            return self.descriptor(url, ServiceGate::ReadyForOwnService);
        }
        self.gated_descriptor(|domains| get_anonymous_hpn_host(None, domains))
    }

    /// واصف مضيف HPN المباشر لخدمتنا بالدالة المترجمة.
    pub fn direct_hpn_request(&self) -> OwnServiceRequest {
        if let Some(switch) = &self.config.collector_host_switch {
            if is_brave_destination(switch) {
                return self.descriptor(String::new(), ServiceGate::BlockedBraveEndpoint);
            }
            let domains = OwnServicesDomain {
                suffix: String::new(),
            };
            let url = get_direct_hpn_host(Some(switch), &domains);
            return self.descriptor(url, ServiceGate::ReadyForOwnService);
        }
        self.gated_descriptor(|domains| get_direct_hpn_host(None, domains))
    }

    /// واصف مضيف quorum لخدمتنا بالدالة المترجمة.
    pub fn quorum_request(&self) -> OwnServiceRequest {
        self.gated_descriptor(|domains| get_quorum_host(domains))
    }

    /// فحص حجم رد خدمتنا بسقف الوحدة المترجمة قبل تحليله.
    pub fn validate_own_service_response(&self, response: &[u8]) -> Result<(), WebDiscoveryError> {
        if response.len() > K_MAX_RESPONSE_SIZE {
            return Err(WebDiscoveryError::ResponseTooLarge {
                size: response.len(),
                max: K_MAX_RESPONSE_SIZE,
            });
        }
        Ok(())
    }

    // ---- webcompat reporter ----

    /// علم حفظ معلومات الاتصال من prefه المسجل (افتراضيه
    /// المترجم `true`).
    pub fn contact_info_save_flag(&self) -> bool {
        self.prefs
            .get(K_CONTACT_INFO_SAVE_FLAG_PREFS)
            .and_then(ProfilePrefValue::as_bool)
            .unwrap_or(true)
    }

    pub fn set_contact_info_save_flag(&mut self, value: bool) {
        self.prefs.set(
            K_CONTACT_INFO_SAVE_FLAG_PREFS,
            ProfilePrefValue::Bool(value),
        );
        if !value {
            // إطفاء الحفظ يمسح المحفوظ، لا يبقيه خاملًا.
            self.prefs.set(
                K_CONTACT_INFO_PREFS,
                ProfilePrefValue::String(String::new()),
            );
        }
    }

    /// معلومات الاتصال المحفوظة إن سمح علم الحفظ.
    pub fn saved_contact_info(&self) -> Option<String> {
        if !self.contact_info_save_flag() {
            return None;
        }
        self.prefs
            .get(K_CONTACT_INFO_PREFS)
            .and_then(ProfilePrefValue::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    }

    /// فئات webcompat بعناوينها وقيم خدمتنا؛ ترتيبها ترتيب
    /// تعداد mojom المترجم حرفيًا.
    pub fn webcompat_categories() -> Vec<WebcompatCategoryItem> {
        [
            (WebcompatCategory::Ads, "Ads", "ads"),
            (WebcompatCategory::Blank, "Blank page", "blank"),
            (WebcompatCategory::Scroll, "Scrolling", "scroll"),
            (WebcompatCategory::Form, "Form", "form"),
            (
                WebcompatCategory::CookieNotice,
                "Cookie notice",
                "cookie-notice",
            ),
            (
                WebcompatCategory::AntiAdblock,
                "Anti-adblock",
                "anti-adblock",
            ),
            (WebcompatCategory::Tracking, "Tracking", "tracking"),
            (WebcompatCategory::Newsletter, "Newsletter", "newsletter"),
            (WebcompatCategory::Social, "Social", "social"),
            (WebcompatCategory::Chat, "Chat", "chat"),
            (
                WebcompatCategory::BrowserNotSupported,
                "Browser not supported",
                "browser-not-supported",
            ),
            (WebcompatCategory::Other, "Other", "other"),
        ]
        .into_iter()
        .map(|(category, title, value)| WebcompatCategoryItem {
            category,
            localized_title: title.to_string(),
            value: value.to_string(),
        })
        .collect()
    }

    fn category_value(category: WebcompatCategory) -> String {
        Self::webcompat_categories()
            .into_iter()
            .find(|item| item.category == category)
            .map(|item| item.value)
            .unwrap_or_default()
    }

    /// بوابة إرسال تقرير webcompat: نقطة Brave المترجمة أو
    /// أي وجهة Brave محجوبة، وغياب نقطة خدمتنا طابور محلي.
    pub fn webcompat_report_gate(&self) -> ServiceGate {
        match &self.config.own_webcompat_endpoint {
            None => ServiceGate::NeedsOwnService,
            Some(endpoint) if is_brave_destination(endpoint) => ServiceGate::BlockedBraveEndpoint,
            Some(_) => ServiceGate::ReadyForOwnService,
        }
    }

    /// بناء تقرير webcompat بحقول الوحدة المترجمة كلها
    /// وجدولته محليًا دائمًا (الإرسال عند المضيف لخدمتنا
    /// وحدها). إكمالات: قناة/إصدار من التهيئة، اتصال محفوظ
    /// بعلم الحفظ (ويُحفظ الجديد إن سمح العلم)، فئة من
    /// السياق، نطاق من رابط التقرير. مفتاح API خدمتنا يظهر
    /// في حقول الواصف العابر فقط ولا يدخل الطابور.
    pub fn build_and_queue_webcompat_report(
        &mut self,
        mut info: ReportInfo,
        context: WebcompatReportContext,
        now_ms: i64,
    ) -> BuiltWebcompatReport {
        if info.channel.is_none() {
            info.channel = self.config.channel.clone();
        }
        if info.brave_version.is_none() {
            info.brave_version = self.config.version.clone();
        }
        if info.category.is_none() {
            info.category = context.category.map(Self::category_value);
        }
        if info.contact.is_none() {
            info.contact = self.saved_contact_info();
        } else if self.contact_info_save_flag() {
            if let Some(contact) = &info.contact {
                self.prefs.set(
                    K_CONTACT_INFO_PREFS,
                    ProfilePrefValue::String(contact.clone()),
                );
            }
        }
        if let Some(mode) = context.ad_block_mode {
            info.ad_block_setting = Some(get_ad_block_mode_string(mode as i32).to_string());
        }
        if let Some(mode) = context.fingerprint_mode {
            info.fp_block_setting = Some(get_fingerprint_mode_string(mode as i32).to_string());
        }
        let domain = context
            .domain
            .clone()
            .or_else(|| info.report_url.as_deref().and_then(host_of))
            .unwrap_or_default();
        let components: Vec<ComponentInfo> = info
            .ad_block_components_version
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|component| send_component_version_in_report(&component.id))
            .collect();
        self.last_components = components.clone();
        let text =
            |value: &Option<String>| ReportFieldValue::Text(value.clone().unwrap_or_default());
        let mut fields: Vec<(&'static str, ReportFieldValue)> = vec![
            (K_FP_BLOCK_SETTING_FIELD, text(&info.fp_block_setting)),
            (K_AD_BLOCK_SETTING_FIELD, text(&info.ad_block_setting)),
            (K_AD_BLOCK_LISTS_FIELD, text(&info.ad_block_list_names)),
            (
                K_AD_BLOCK_COMPONENTS_VERSION_FIELD,
                ReportFieldValue::Components(components.clone()),
            ),
            (K_SHIELDS_ENABLED_FIELD, text(&info.shields_enabled)),
            (
                K_ADBLOCK_ONLY_MODE_ENABLED_FIELD,
                text(&info.adblock_only_mode_enabled),
            ),
            (K_LANGUAGES_FIELD, text(&info.languages)),
            (K_LANGUAGE_FARBLING_FIELD, text(&info.language_farbling)),
            (K_BRAVE_VPN_ENABLED_FIELD, text(&info.brave_vpn_connected)),
            (K_CHANNEL_FIELD, text(&info.channel)),
            (K_VERSION_FIELD, text(&info.brave_version)),
            (K_COOKIE_POLICY_FIELD, text(&info.cookie_policy)),
            (K_BLOCK_SCRIPTS_FIELD, text(&info.block_scripts)),
            (
                K_WEBCOMPAT_REPORT_ERRORS_FIELD,
                ReportFieldValue::TextList(
                    info.webcompat_reporter_errors.clone().unwrap_or_default(),
                ),
            ),
            (K_SITE_URL_FIELD, text(&info.report_url)),
            (K_DOMAIN_FIELD, ReportFieldValue::Text(domain)),
            (K_CATEGORY_FIELD, text(&info.category)),
            (K_DETAILS_FIELD, text(&info.details)),
            (K_CONTACT_FIELD, text(&info.contact)),
            (
                K_CONTACT_INFO_SAVE_FLAG_FIELD,
                ReportFieldValue::Bool(self.contact_info_save_flag()),
            ),
            (
                K_COMPONENTS,
                ReportFieldValue::TextList(
                    components
                        .iter()
                        .map(|component| component.id.clone())
                        .collect(),
                ),
            ),
            (
                K_UI_SOURCE_FIELD,
                ReportFieldValue::Text(context.ui_source.clone().unwrap_or_default()),
            ),
            (
                K_IS_ERROR_PAGE,
                ReportFieldValue::Bool(context.is_error_page),
            ),
        ];
        if let Some(api_key) = &context.own_api_key {
            fields.push((K_API_KEY_FIELD, ReportFieldValue::Text(api_key.clone())));
        }
        // حمولة الطابور: الحقول النصية/المنطقية بلا مفتاح API
        // وبلا لقطة شاشة؛ الباقي في BuiltWebcompatReport.
        let payload: Vec<(String, String)> = fields
            .iter()
            .filter(|(name, _)| *name != K_API_KEY_FIELD)
            .filter_map(|(name, value)| match value {
                ReportFieldValue::Text(text) if !text.is_empty() => {
                    Some((name.to_string(), text.clone()))
                }
                ReportFieldValue::Bool(flag) => Some((name.to_string(), flag.to_string())),
                ReportFieldValue::TextList(items) if !items.is_empty() => {
                    Some((name.to_string(), items.join(",")))
                }
                _ => None,
            })
            .collect();
        let url = info.report_url.clone().unwrap_or_default();
        let queued_report_id = self.enqueue(QueueKind::WebcompatReport, url, payload, now_ms);
        BuiltWebcompatReport {
            info,
            fields,
            queued_report_id,
            gate: self.webcompat_report_gate(),
        }
    }
}

/// مقبض واجهة مُبلِّغ webcompat (mojom) على خيط الواجهة:
/// ينفذ trait المترجم فوق الخدمة نفسها — إرسال الواجهة
/// يجدول محليًا، وعلم الحفظ ومعلومات المتصفح والفئات من
/// حالة البروفايل الحقيقية.
pub struct WebcompatReporterHandle {
    service: Rc<RefCell<ProfileWebDiscovery>>,
    now_ms: Rc<dyn Fn() -> i64>,
}

impl WebcompatReporterHandle {
    pub fn new(service: Rc<RefCell<ProfileWebDiscovery>>, now_ms: Rc<dyn Fn() -> i64>) -> Self {
        WebcompatReporterHandle { service, now_ms }
    }
}

impl WebcompatReporterHandler for WebcompatReporterHandle {
    fn submit_webcompat_report(&self, report_info: ReportInfo) {
        let now_ms = (self.now_ms)();
        self.service.borrow_mut().build_and_queue_webcompat_report(
            report_info,
            WebcompatReportContext::default(),
            now_ms,
        );
    }

    fn set_contact_info_save_flag(&self, value: bool) {
        self.service.borrow_mut().set_contact_info_save_flag(value);
    }

    fn get_browser_params(&self) -> (Option<String>, bool, Vec<String>) {
        let service = self.service.borrow();
        (
            service.saved_contact_info(),
            service.contact_info_save_flag(),
            service
                .last_components
                .iter()
                .map(|component| component.id.clone())
                .collect(),
        )
    }

    fn get_webcompat_categories(&self) -> Vec<WebcompatCategoryItem> {
        ProfileWebDiscovery::webcompat_categories()
    }
}

thread_local! {
    /// خدمة Web Discovery للبروفايل على خيط الواجهة،
    /// على نمط profile_misc_metrics/profile_p3a.
    static SERVICE: std::cell::RefCell<ProfileWebDiscovery> =
        std::cell::RefCell::new(ProfileWebDiscovery::default());
}

/// قرار CTA من خدمة البروفايل المحفوظة.
pub fn should_show_cta(now_micros: i64) -> bool {
    SERVICE.with(|s| s.borrow().should_show_cta(now_micros))
}
/// تسجيل إظهار CTA في حالة البروفايل.
pub fn record_cta_shown(now_micros: i64) {
    SERVICE.with(|s| s.borrow_mut().record_cta_shown(now_micros));
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileWebDiscovery;

/// وصول لخدمة خيط الواجهة (للحفظ الدائم وأحداث المضيف).
pub fn with_service<R>(f: impl FnOnce(&mut ProfileWebDiscovery) -> R) -> R {
    SERVICE.with(|s| f(&mut s.borrow_mut()))
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

/// قيمة pref بصيغة JSON؛ القاموس أزواج موسومة
/// `$pairs` حفظًا للترتيب والتكرار كما حدّها المترجم.
fn web_discovery_pref_to_json(value: &ProfilePrefValue) -> serde_json::Value {
    match value {
        ProfilePrefValue::Null => serde_json::Value::Null,
        ProfilePrefValue::Bool(value) => serde_json::Value::Bool(*value),
        ProfilePrefValue::String(value) => serde_json::Value::String(value.clone()),
        ProfilePrefValue::Int(value) => serde_json::Value::from(*value),
        ProfilePrefValue::Dict(pairs) => serde_json::json!({
            "$pairs": pairs.iter()
                .map(|(key, value)| {
                    serde_json::json!([key, web_discovery_pref_to_json(value)])
                })
                .collect::<Vec<_>>()
        }),
        ProfilePrefValue::List(items) => {
            serde_json::Value::Array(items.iter().map(web_discovery_pref_to_json).collect())
        }
    }
}

fn web_discovery_pref_from_json(value: &serde_json::Value) -> Option<ProfilePrefValue> {
    match value {
        serde_json::Value::Null => Some(ProfilePrefValue::Null),
        serde_json::Value::Bool(value) => Some(ProfilePrefValue::Bool(*value)),
        serde_json::Value::String(value) if value.len() <= 65_536 => {
            Some(ProfilePrefValue::String(value.clone()))
        }
        serde_json::Value::Number(number) => number.as_i64().map(ProfilePrefValue::Int),
        serde_json::Value::Array(items) => {
            let mut converted = Vec::new();
            for item in items.iter().take(100_000) {
                converted.push(web_discovery_pref_from_json(item)?);
            }
            Some(ProfilePrefValue::List(converted))
        }
        serde_json::Value::String(_) => None,
        serde_json::Value::Object(map) => {
            let pairs = map.get("$pairs")?.as_array()?;
            let mut converted = Vec::new();
            for pair in pairs.iter().take(100_000) {
                let pair = pair.as_array()?;
                let key = pair.first()?.as_str()?;
                converted.push((key.to_string(), web_discovery_pref_from_json(pair.get(1)?)?));
            }
            Some(ProfilePrefValue::Dict(converted))
        }
    }
}

impl crate::profile_store::PersistedProfileService for ProfileWebDiscovery {
    const SECTION: &'static str = "web_discovery";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs عبر تصدير الخدمة الذي يحجب مواد
        // الاعتماد المجهولة (مفتاح RSA الخاص وقاموس
        // الاعتماد) صراحة — تبقى ذاكرية حتى مخزن
        // مشفّر — وطابور العمل المحلي وآخر مكوّنات.
        // patterns واستثناءات webcompat بيانات مكوّنات
        // تُعاد من ملفاتها عند المضيف لا حالة بروفايل.
        serde_json::json!({
            "prefs": self.export_prefs().iter()
                .map(|(name, value)| (name.clone(), web_discovery_pref_to_json(value)))
                .collect::<serde_json::Map<_, _>>(),
            "queue": self.queue.iter().map(|request| {
                serde_json::json!({
                    "id": request.id,
                    "kind": match request.kind {
                        QueueKind::DiscoveryReport => "discovery_report",
                        QueueKind::WebcompatReport => "webcompat_report",
                        QueueKind::DoubleFetch => "double_fetch",
                    },
                    "url": request.url,
                    "payload": request.payload,
                    "attempts": request.attempts,
                    "created_ms": request.created_ms,
                    "next_attempt_ms": request.next_attempt_ms,
                    "server_date": request.server_date,
                })
            }).collect::<Vec<_>>(),
            "next_queue_id": self.next_queue_id,
            "last_components": self.last_components.iter().map(|component| {
                serde_json::json!({
                    "name": component.name,
                    "id": component.id,
                    "version": component.version,
                })
            }).collect::<Vec<_>>(),
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_array, state_object, state_u64};
        let mut applied = 0;
        if let Some(prefs) = state_object(state, "prefs") {
            let values: Vec<(String, ProfilePrefValue)> = prefs
                .iter()
                .take(4096)
                // مواد اعتماد مزروعة في ملف تُرفض دائمًا.
                .filter(|(name, _)| {
                    name.as_str() != K_CREDENTIAL_RSA_PRIVATE_KEY
                        && name.as_str() != K_ANONYMOUS_CREDENTIALS_DICT
                })
                .filter_map(|(name, value)| {
                    web_discovery_pref_from_json(value).map(|value| (name.clone(), value))
                })
                .collect();
            applied += values.len();
            self.import_prefs(values);
        }
        if let Some(queue) = state_array(state, "queue") {
            let mut restored = Vec::new();
            for entry in queue.iter().take(10_000) {
                let (Some(id), Some(kind), Some(url)) = (
                    entry.get("id").and_then(serde_json::Value::as_u64),
                    entry.get("kind").and_then(serde_json::Value::as_str),
                    entry.get("url").and_then(serde_json::Value::as_str),
                ) else {
                    continue;
                };
                let kind = match kind {
                    "discovery_report" => QueueKind::DiscoveryReport,
                    "webcompat_report" => QueueKind::WebcompatReport,
                    "double_fetch" => QueueKind::DoubleFetch,
                    _ => continue,
                };
                if url.len() > 8192 {
                    continue;
                }
                let payload = entry
                    .get("payload")
                    .and_then(serde_json::Value::as_array)
                    .map(|pairs| {
                        pairs
                            .iter()
                            .take(1024)
                            .filter_map(|pair| {
                                let pair = pair.as_array()?;
                                Some((
                                    pair.first()?.as_str()?.to_string(),
                                    pair.get(1)?.as_str()?.to_string(),
                                ))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                restored.push(QueuedRequest {
                    id,
                    kind,
                    url: url.to_string(),
                    payload,
                    attempts: entry
                        .get("attempts")
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|value| u32::try_from(value).ok())
                        .unwrap_or(0),
                    created_ms: entry
                        .get("created_ms")
                        .and_then(serde_json::Value::as_i64)
                        .unwrap_or(0),
                    next_attempt_ms: entry
                        .get("next_attempt_ms")
                        .and_then(serde_json::Value::as_i64)
                        .unwrap_or(0),
                    server_date: entry
                        .get("server_date")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                });
            }
            self.queue = restored;
            applied += 1;
        }
        if let Some(next) = state_u64(state, "next_queue_id") {
            // لا إعادة استعمال معرّف طابور قائم.
            let max_existing = self
                .queue
                .iter()
                .map(|request| request.id)
                .max()
                .unwrap_or(0);
            self.next_queue_id = next.max(max_existing + 1).max(1);
            applied += 1;
        }
        if let Some(components) = state_array(state, "last_components") {
            self.last_components = components
                .iter()
                .take(4096)
                .filter_map(|component| {
                    Some(ComponentInfo {
                        name: component.get("name")?.as_str()?.to_string(),
                        id: component.get("id")?.as_str()?.to_string(),
                        version: component.get("version")?.as_str()?.to_string(),
                    })
                })
                .collect();
            applied += 1;
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY_MICROS: i64 = 86_400_000_000;

    fn enabled_service() -> ProfileWebDiscovery {
        let mut service = ProfileWebDiscovery::new(WebDiscoveryConfig {
            native_feature_override: Some(true),
            default_search_provider_matches_cta: Some(true),
            ..WebDiscoveryConfig::default()
        });
        service.set_web_discovery_enabled(true).expect("enable");
        service
    }

    #[test]
    fn prefs_registered_with_translated_defaults_and_redacted_export() {
        let mut service = ProfileWebDiscovery::default();
        assert!(!service.web_discovery_enabled());
        // افتراضيا webcompat reporter المترجمان: حفظ الاتصال
        // مفعّل ولا معلومات محفوظة.
        assert!(service.contact_info_save_flag());
        assert_eq!(service.saved_contact_info(), None);
        assert_eq!(service.patterns_retrieval_time_ms(), 0);
        assert!(!service.anonymous_credentials_present());
        service.store_anonymous_credentials(
            "secret-key-material".to_string(),
            vec![(
                "cred".to_string(),
                ProfilePrefValue::String("opaque".to_string()),
            )],
        );
        assert!(service.anonymous_credentials_present());
        let exported = service.export_prefs();
        let names: Vec<&str> = exported.iter().map(|(name, _)| name.as_str()).collect();
        for expected in [
            K_WEB_DISCOVERY_ENABLED,
            K_SCHEDULED_REPORTS.as_str(),
            K_SCHEDULED_DOUBLE_FETCHES.as_str(),
            K_USED_BASENAME_COUNTS,
            K_PAGE_COUNTS,
            K_PATTERNS_RETRIEVAL_TIME,
            K_CONTACT_INFO_SAVE_FLAG_PREFS,
            K_CONTACT_INFO_PREFS,
        ] {
            assert!(names.contains(&expected), "missing {expected}: {names:?}");
        }
        assert!(!names.contains(&K_CREDENTIAL_RSA_PRIVATE_KEY));
        assert!(!names.contains(&K_ANONYMOUS_CREDENTIALS_DICT));
        assert!(!format!("{service:?}").contains("secret-key-material"));
        // استيراد محفوظ يعيد القيم.
        let mut restored = ProfileWebDiscovery::default();
        restored.import_prefs(exported);
        assert!(restored.contact_info_save_flag());
    }

    #[test]
    fn managed_pref_rejects_user_change() {
        let mut service = ProfileWebDiscovery::new(WebDiscoveryConfig {
            web_discovery_managed: true,
            ..WebDiscoveryConfig::default()
        });
        assert_eq!(
            service.set_web_discovery_enabled(true),
            Err(WebDiscoveryError::ManagedByPolicy)
        );
        assert!(!service.web_discovery_enabled());
    }

    #[test]
    fn native_feature_and_patterns_path_branches() {
        let desktop = ProfileWebDiscovery::default();
        assert_eq!(desktop.native_feature().symbol, "kBraveWebDiscoveryNative");
        assert!(!desktop.native_enabled());
        assert_eq!(desktop.patterns_path_param().name, "patterns_path");
        assert_eq!(desktop.resolved_patterns_path(), "patterns.gz");
        let android = ProfileWebDiscovery::new(WebDiscoveryConfig {
            is_android: true,
            ..WebDiscoveryConfig::default()
        });
        assert!(android.native_enabled());
        assert_eq!(android.resolved_patterns_path(), "patterns-android.gz");
        assert_eq!(
            android.exceptions_feature().symbol,
            "kBraveWebcompatExceptionsService"
        );
        assert!(android.exceptions_enabled());
    }

    #[test]
    fn cta_lifecycle_persists_through_prefs() {
        let mut service = ProfileWebDiscovery::new(WebDiscoveryConfig {
            default_search_provider_matches_cta: Some(true),
            ..WebDiscoveryConfig::default()
        });
        let now = 1_000 * DAY_MICROS;
        assert!(service.should_show_cta(now));
        service.record_cta_shown(now);
        assert!(!service.should_show_cta(now));
        assert!(service.should_show_cta(now + DAY_MICROS));
        // الحالة نجت من تصدير/استيراد prefs.
        let exported = service.export_prefs();
        let mut restored = ProfileWebDiscovery::new(WebDiscoveryConfig {
            default_search_provider_matches_cta: Some(true),
            ..WebDiscoveryConfig::default()
        });
        restored.import_prefs(exported);
        assert_eq!(restored.cta_state().count, 1);
        assert_eq!(restored.cta_state().last_displayed, Some(now));
        restored.dismiss_cta();
        assert!(!restored.should_show_cta(now + 30 * DAY_MICROS));
        // القبول يفعّل الاكتشاف ويغلق الشريط.
        let mut accepting = ProfileWebDiscovery::new(WebDiscoveryConfig {
            default_search_provider_matches_cta: Some(true),
            ..WebDiscoveryConfig::default()
        });
        accepting.accept_cta().expect("accept");
        assert!(accepting.web_discovery_enabled());
        assert!(!accepting.should_show_cta(now));
    }

    fn sample_snapshot() -> DomSnapshot {
        DomSnapshot {
            url: "https://shop.example.com/item-page.html?x=1".to_string(),
            elements: vec![
                DomNode::new("div")
                    .attr("class", "product")
                    .attr("data-id", "42"),
                DomNode::new("span")
                    .attr("class", "price")
                    .text("10 USD")
                    .ancestor("div", vec![("class".to_string(), "product".to_string())]),
                DomNode::new("a")
                    .attr("href", "https://shop.example.com/buy")
                    .ancestor("div", vec![("class".to_string(), "product".to_string())]),
            ],
        }
    }

    #[test]
    fn extraction_queues_report_and_counts() {
        let mut service = enabled_service();
        let loaded = service
            .load_patterns_json(
                r#"[{"id":"shop","host":"[*.]example.com","requests":[
                    {"root_selector":"div.product","attributes":[
                        {"key":"id","attribute":"data-id"},
                        {"key":"price","attribute":"textContent","sub_selector":"span.price"},
                        {"key":"missing","attribute":"data-nope"}
                    ]}]}]"#,
                1_700_000_000_000,
            )
            .expect("patterns");
        assert_eq!(loaded, 1);
        assert_eq!(service.patterns_retrieval_time_ms(), 1_700_000_000_000);
        assert!(!service.patterns_stale(1_700_000_000_000, 86_400_000));
        assert!(service.patterns_stale(1_700_000_000_000 + 86_400_000, 86_400_000));
        let outcomes = service.extract_from_snapshot(sample_snapshot(), 1_700_000_000_000);
        assert_eq!(outcomes.len(), 1);
        assert_eq!(outcomes[0].gate, ServiceGate::NeedsOwnService);
        assert_eq!(
            outcomes[0].results[0].attribute_values,
            vec![
                ("id".to_string(), Some("42".to_string())),
                ("price".to_string(), Some("10 USD".to_string())),
                ("missing".to_string(), None),
            ]
        );
        assert_eq!(
            service.page_counts(),
            vec![("shop.example.com".to_string(), 1)]
        );
        assert_eq!(
            service.used_basename_counts(),
            vec![("itempagehtml".to_string(), 1)]
        );
        let queue = service.queued_requests();
        assert_eq!(queue.len(), 1);
        assert_eq!(queue[0].kind, QueueKind::DiscoveryReport);
        assert_eq!(queue[0].server_date, "20231114");
        assert!(queue[0]
            .payload
            .contains(&("price".to_string(), "10 USD".to_string())));
        assert_eq!(
            service.queue_counts_by_pref(),
            vec![
                (K_SCHEDULED_REPORTS.as_str(), 1),
                (K_SCHEDULED_DOUBLE_FETCHES.as_str(), 0)
            ]
        );
    }

    #[test]
    fn extraction_gated_by_pref_and_native_feature() {
        let patterns = r#"[{"id":"p","host":"example.com","requests":[
            {"root_selector":"div","attributes":[{"key":"k","attribute":"class"}]}]}]"#;
        // pref مطفأة.
        let mut off = ProfileWebDiscovery::new(WebDiscoveryConfig {
            native_feature_override: Some(true),
            ..WebDiscoveryConfig::default()
        });
        off.load_patterns_json(patterns, 1).expect("patterns");
        assert!(off.extract_from_snapshot(sample_snapshot(), 1).is_empty());
        assert!(off.queued_requests().is_empty());
        // native مطفأة (سطح مكتب بلا تجاوز).
        let mut no_native = ProfileWebDiscovery::default();
        no_native.set_web_discovery_enabled(true).expect("enable");
        no_native.load_patterns_json(patterns, 1).expect("patterns");
        assert!(no_native
            .extract_from_snapshot(sample_snapshot(), 1)
            .is_empty());
        // مضيف غير مطابق.
        let mut service = enabled_service();
        service.load_patterns_json(patterns, 1).expect("patterns");
        let mut snapshot = sample_snapshot();
        snapshot.url = "https://other.example.org/".to_string();
        assert!(service.extract_from_snapshot(snapshot, 1).is_empty());
        // JSON مشوه يبقي السابق.
        assert!(service.load_patterns_json("{nope", 2).is_err());
        assert_eq!(service.patterns().len(), 1);
    }

    #[test]
    fn exceptions_load_match_and_feature_gate() {
        let mut service = ProfileWebDiscovery::default();
        let path = service.exceptions_file_path(Path::new("/install"));
        assert_eq!(path, PathBuf::from("/install/1/webcompat-exceptions.json"));
        let json = r#"[
            {"include":["[*.]example.com"],"exceptions":["language","canvas"]},
            {"include":["exact.example.org"],"exceptions":["webgl"]}
        ]"#;
        service
            .load_exceptions_file(&path, json)
            .expect("load exceptions");
        assert!(service
            .load_exceptions_file(Path::new("/install/other.json"), json)
            .is_err());
        assert!(service.webcompat_exception_applies("language", "https://www.example.com/page"));
        assert!(service.webcompat_exception_applies("canvas", "https://example.com/"));
        assert!(!service.webcompat_exception_applies("webgl", "https://example.com/"));
        assert!(!service.webcompat_exception_applies("webgl", "https://sub.exact.example.org/"));
        assert_eq!(
            service.exceptions_for_url("https://www.example.com/"),
            vec!["canvas", "language"]
        );
        assert_eq!(
            service.exception_patterns(ContentSettingsType::BraveWebcompatLanguage),
            vec!["[*.]example.com".to_string()]
        );
        // إطفاء الـfeature يفرغ الأنماط والمطابقة.
        let mut disabled = ProfileWebDiscovery::new(WebDiscoveryConfig {
            exceptions_feature_override: Some(false),
            ..WebDiscoveryConfig::default()
        });
        disabled.load_exceptions_json(json);
        assert!(disabled
            .exception_patterns(ContentSettingsType::BraveWebcompatLanguage)
            .is_empty());
        assert!(disabled
            .exceptions_for_url("https://www.example.com/")
            .is_empty());
    }

    #[test]
    fn backoff_queue_scheduling_without_network() {
        let mut service = ProfileWebDiscovery::default();
        let id = service
            .schedule_double_fetch_from_query(
                "src=wdp&url=https%3A%2F%2Fexample.com%2Fa%20b",
                10_000,
            )
            .expect("double fetch");
        assert_eq!(
            service.schedule_double_fetch_from_query("src=wdp", 10_000),
            Err(WebDiscoveryError::MissingDoubleFetchUrl)
        );
        assert_eq!(service.due_requests(10_000).len(), 1);
        assert_eq!(service.queued_requests()[0].url, "https://example.com/a b");
        // سياسة مترجمة: ابتدائي 10ث بهامش اهتزاز 10%،
        // مضاعفة حتى سقف 600ث.
        let first = service.record_attempt_failure(id, 10_000).expect("delay");
        assert!((9_000..=11_000).contains(&first), "first delay {first}");
        assert!(service.due_requests(10_000).is_empty());
        let second = service
            .record_attempt_failure(id, 10_000 + first)
            .expect("delay");
        assert!((18_000..=22_000).contains(&second), "second delay {second}");
        for attempt in 3..12 {
            let delay = ProfileWebDiscovery::backoff_delay_ms(attempt, id);
            assert!(delay <= 600_000, "attempt {attempt} delay {delay}");
        }
        assert_eq!(ProfileWebDiscovery::backoff_delay_ms(0, id), 0);
        assert!(service.record_attempt_success(id));
        assert!(service.queued_requests().is_empty());
        assert!(!service.record_attempt_success(id));
        assert_eq!(service.record_attempt_failure(id, 0), None);
    }

    #[test]
    fn own_service_descriptors_and_brave_blocking() {
        // بلا نطاقنا: لا وجهة تُبنى.
        let bare = ProfileWebDiscovery::default();
        for request in [
            bare.patterns_request(),
            bare.collector_request(),
            bare.direct_hpn_request(),
            bare.quorum_request(),
        ] {
            assert_eq!(request.gate, ServiceGate::NeedsOwnService);
            assert!(request.resource.url.is_empty());
            assert_eq!(
                request.headers,
                vec![(K_VERSION_HEADER.to_string(), K_CURRENT_VERSION.to_string())]
            );
        }
        // بنطاقنا: بادئات مترجمة على لاحقتنا، بيانات اعتماد
        // محذوفة كما ResourceRequest الأصل.
        let own = ProfileWebDiscovery::new(WebDiscoveryConfig {
            own_services_domain_suffix: Some("onyx.example".to_string()),
            ..WebDiscoveryConfig::default()
        });
        assert_eq!(
            own.patterns_request().resource.url,
            "https://patterns.wdp.onyx.example/patterns.gz"
        );
        assert_eq!(
            own.collector_request().resource.url,
            "https://collector.wdp.onyx.example"
        );
        assert_eq!(
            own.direct_hpn_request().resource.url,
            "https://collector.wdp.onyx.example"
        );
        assert_eq!(
            own.quorum_request().resource.url,
            "https://quorum.wdp.onyx.example"
        );
        assert_eq!(own.patterns_request().gate, ServiceGate::ReadyForOwnService);
        assert_eq!(
            own.collector_request().resource.credentials_mode,
            onyx_rust_web_discovery::web_discovery_util::CredentialsMode::Omit
        );
        // نطاق Brave أو مفتاح تجاوز Brave: محجوب بلا رابط.
        let brave = ProfileWebDiscovery::new(WebDiscoveryConfig {
            own_services_domain_suffix: Some("brave.com".to_string()),
            ..WebDiscoveryConfig::default()
        });
        assert_eq!(
            brave.collector_request().gate,
            ServiceGate::BlockedBraveEndpoint
        );
        assert!(brave.collector_request().resource.url.is_empty());
        let mut switches = BTreeMap::new();
        switches.insert(
            K_COLLECTOR_HOST_SWITCH.to_string(),
            "https://collector.wdp.brave.com".to_string(),
        );
        switches.insert(
            K_PATTERNS_URL_SWITCH.to_string(),
            "https://patterns.onyx.example/custom.gz".to_string(),
        );
        let switched = ProfileWebDiscovery::new(WebDiscoveryConfig::from_switches(&switches));
        assert_eq!(
            switched.collector_request().gate,
            ServiceGate::BlockedBraveEndpoint
        );
        assert_eq!(
            switched.patterns_request().resource.url,
            "https://patterns.onyx.example/custom.gz"
        );
        assert_eq!(
            WebDiscoveryConfig::switch_names(),
            [K_COLLECTOR_HOST_SWITCH, K_PATTERNS_URL_SWITCH]
        );
        // سقف حجم الرد المترجم.
        assert!(own
            .validate_own_service_response(&vec![0u8; K_MAX_RESPONSE_SIZE])
            .is_ok());
        assert_eq!(
            own.validate_own_service_response(&vec![0u8; K_MAX_RESPONSE_SIZE + 1]),
            Err(WebDiscoveryError::ResponseTooLarge {
                size: K_MAX_RESPONSE_SIZE + 1,
                max: K_MAX_RESPONSE_SIZE,
            })
        );
    }

    #[test]
    fn webcompat_report_fields_queue_and_brave_endpoint_block() {
        let mut service = ProfileWebDiscovery::new(WebDiscoveryConfig {
            channel: Some("stable".to_string()),
            version: Some("0.1.1".to_string()),
            own_webcompat_endpoint: Some(WEBCOMPAT_REPORT_API_ENDPOINT.to_string()),
            ..WebDiscoveryConfig::default()
        });
        let info = ReportInfo {
            report_url: Some("https://broken.example.com/page".to_string()),
            shields_enabled: Some("true".to_string()),
            languages: Some("ar,en".to_string()),
            contact: Some("user@example.com".to_string()),
            ad_block_components_version: Some(vec![
                ComponentInfo {
                    name: "Brave Ad Block Updater".to_string(),
                    id: "gkboaolpopklhgplhaaiboijnklogmbc".to_string(),
                    version: "1".to_string(),
                },
                ComponentInfo {
                    name: "Unknown".to_string(),
                    id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
                    version: "9".to_string(),
                },
            ]),
            webcompat_reporter_errors: Some(vec!["screenshot-failed".to_string()]),
            screenshot_png: Some(vec![1, 2, 3]),
            ..ReportInfo::default()
        };
        let built = service.build_and_queue_webcompat_report(
            info,
            WebcompatReportContext {
                category: Some(WebcompatCategory::Blank),
                ui_source: Some("menu".to_string()),
                is_error_page: true,
                ad_block_mode: Some(AdBlockMode::Aggressive),
                fingerprint_mode: Some(FingerprintMode::StandardMode),
                own_api_key: Some("own-key".to_string()),
                ..WebcompatReportContext::default()
            },
            1_700_000_000_000,
        );
        // وجهة Brave محجوبة والتقرير في الطابور المحلي وحده.
        assert_eq!(built.gate, ServiceGate::BlockedBraveEndpoint);
        let field = |name: &str| {
            built
                .fields
                .iter()
                .find(|(entry, _)| *entry == name)
                .map(|(_, value)| value.clone())
        };
        assert_eq!(
            field(K_AD_BLOCK_SETTING_FIELD),
            Some(ReportFieldValue::Text("aggressive".to_string()))
        );
        assert_eq!(
            field(K_FP_BLOCK_SETTING_FIELD),
            Some(ReportFieldValue::Text("standard".to_string()))
        );
        assert_eq!(
            field(K_CATEGORY_FIELD),
            Some(ReportFieldValue::Text("blank".to_string()))
        );
        assert_eq!(
            field(K_DOMAIN_FIELD),
            Some(ReportFieldValue::Text("broken.example.com".to_string()))
        );
        assert_eq!(
            field(K_CHANNEL_FIELD),
            Some(ReportFieldValue::Text("stable".to_string()))
        );
        assert_eq!(
            field(K_VERSION_FIELD),
            Some(ReportFieldValue::Text("0.1.1".to_string()))
        );
        assert_eq!(
            field(K_COMPONENTS),
            Some(ReportFieldValue::TextList(vec![
                "gkboaolpopklhgplhaaiboijnklogmbc".to_string()
            ]))
        );
        assert_eq!(
            field(K_API_KEY_FIELD),
            Some(ReportFieldValue::Text("own-key".to_string()))
        );
        assert_eq!(field(K_IS_ERROR_PAGE), Some(ReportFieldValue::Bool(true)));
        // كل أسماء الحقول المترجمة حاضرة في البناء.
        for name in [
            K_FP_BLOCK_SETTING_FIELD,
            K_AD_BLOCK_SETTING_FIELD,
            K_AD_BLOCK_LISTS_FIELD,
            K_AD_BLOCK_COMPONENTS_VERSION_FIELD,
            K_SHIELDS_ENABLED_FIELD,
            K_ADBLOCK_ONLY_MODE_ENABLED_FIELD,
            K_LANGUAGES_FIELD,
            K_LANGUAGE_FARBLING_FIELD,
            K_BRAVE_VPN_ENABLED_FIELD,
            K_CHANNEL_FIELD,
            K_VERSION_FIELD,
            K_COOKIE_POLICY_FIELD,
            K_BLOCK_SCRIPTS_FIELD,
            K_WEBCOMPAT_REPORT_ERRORS_FIELD,
            K_SITE_URL_FIELD,
            K_DOMAIN_FIELD,
            K_CATEGORY_FIELD,
            K_DETAILS_FIELD,
            K_CONTACT_FIELD,
            K_API_KEY_FIELD,
            K_CONTACT_INFO_SAVE_FLAG_FIELD,
            K_COMPONENTS,
            K_UI_SOURCE_FIELD,
            K_IS_ERROR_PAGE,
        ] {
            assert!(field(name).is_some(), "missing field {name}");
        }
        // الطابور: بلا مفتاح API وبلا وجهة Brave.
        let queue = service.queued_requests();
        assert_eq!(queue.len(), 1);
        assert_eq!(queue[0].id, built.queued_report_id);
        assert_eq!(queue[0].kind, QueueKind::WebcompatReport);
        assert!(queue[0]
            .payload
            .iter()
            .all(|(name, value)| name != K_API_KEY_FIELD && value != "own-key"));
        assert!(queue[0].payload.contains(&(
            K_SITE_URL_FIELD.to_string(),
            "https://broken.example.com/page".to_string()
        )));
        // الاتصال حُفظ لأن العلم مفعّل؛ إطفاؤه يمسحه.
        assert_eq!(
            service.saved_contact_info(),
            Some("user@example.com".to_string())
        );
        service.set_contact_info_save_flag(false);
        assert_eq!(service.saved_contact_info(), None);
        // بلا نقطة خدمتنا: NeedsOwnService؛ بنقطتنا: جاهز.
        assert_eq!(
            ProfileWebDiscovery::default().webcompat_report_gate(),
            ServiceGate::NeedsOwnService
        );
        let own = ProfileWebDiscovery::new(WebDiscoveryConfig {
            own_webcompat_endpoint: Some("https://webcompat.onyx.example/1".to_string()),
            ..WebDiscoveryConfig::default()
        });
        assert_eq!(own.webcompat_report_gate(), ServiceGate::ReadyForOwnService);
    }

    #[test]
    fn reporter_handler_trait_over_service() {
        let service = Rc::new(RefCell::new(ProfileWebDiscovery::default()));
        let handle = WebcompatReporterHandle::new(service.clone(), Rc::new(|| 1_700_000_000_000));
        let categories = handle.get_webcompat_categories();
        assert_eq!(categories.len(), 12);
        assert_eq!(categories[0].category, WebcompatCategory::Ads);
        assert_eq!(categories[11].category, WebcompatCategory::Other);
        handle.submit_webcompat_report(ReportInfo {
            report_url: Some("https://example.com/".to_string()),
            contact: Some("a@b.example".to_string()),
            ..ReportInfo::default()
        });
        {
            let borrowed = service.borrow();
            assert_eq!(borrowed.queued_requests().len(), 1);
            assert_eq!(
                borrowed.queued_requests()[0].kind,
                QueueKind::WebcompatReport
            );
        }
        let (contact, flag, components) = handle.get_browser_params();
        assert_eq!(contact, Some("a@b.example".to_string()));
        assert!(flag);
        assert!(components.is_empty());
        handle.set_contact_info_save_flag(false);
        let (contact, flag, _) = handle.get_browser_params();
        assert_eq!(contact, None);
        assert!(!flag);
    }

    #[test]
    fn selector_subset_matching() {
        let snapshot = DomSnapshot {
            url: "https://example.com/".to_string(),
            elements: vec![
                DomNode::new("article")
                    .attr("id", "main")
                    .attr("class", "post featured")
                    .attr("data-kind", "news"),
                DomNode::new("h1").text("Title").ancestor(
                    "article",
                    vec![
                        ("id".to_string(), "main".to_string()),
                        ("class".to_string(), "post featured".to_string()),
                        ("data-kind".to_string(), "news".to_string()),
                    ],
                ),
            ],
        };
        let extractor = DomSnapshotExtractor::new(snapshot);
        let results = extractor.query_element_attributes(vec![
            SelectRequest {
                root_selector: "article#main.featured[data-kind=news]".to_string(),
                attribute_requests: vec![SelectAttributeRequest {
                    sub_selector: Some("h1".to_string()),
                    key: "title".to_string(),
                    attribute: "textContent".to_string(),
                }],
            },
            SelectRequest {
                root_selector: "article.missing".to_string(),
                attribute_requests: vec![SelectAttributeRequest {
                    sub_selector: None,
                    key: "x".to_string(),
                    attribute: "id".to_string(),
                }],
            },
            SelectRequest {
                root_selector: ">>>".to_string(),
                attribute_requests: vec![],
            },
        ]);
        assert_eq!(
            results[0].attribute_values,
            vec![("title".to_string(), Some("Title".to_string()))]
        );
        assert_eq!(results[1].attribute_values, vec![("x".to_string(), None)]);
        assert!(results[2].attribute_values.is_empty());
    }
}
