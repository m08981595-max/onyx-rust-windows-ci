//! ProfileRemaining — خدمة بروفايل shell للجزر المترجمة
//! الباقية بلا مستدعٍ تشغيلي (خريطة Graphify 2026-12-21):
//! `ai-chat/pref_names`، `extensions/brave_extension_manifest`،
//! `playlist/buildflags`، `security/safebrowsing_buildflags`،
//! `shields/rules`، `tor/pref_names`،
//! `translate/google_official`، `updater/releases`.
//! و`email-aliases/test_utils` في اختبارات هذا الملف فقط،
//! لا في كود الإنتاج أبدًا (أداة اختبار في الأصل).
//!
//! كل جزيرة موصولة استعمالًا فعليًا لا شكليًا: أسماء prefs
//! مفاتيح تخزين وحالة، أعلام البناء بوابات أحداث Playlist،
//! مانيفست الإضافة المدمجة يُدقَّق ويُبوَّب بهويتنا، قواعد
//! Shields تُخزَّن مملوكة وتُقيَّم على تنقّل، prefs Tor
//! تُسجَّل بخطط التسجيل المترجمة وتُرحَّل، ترجمة Google
//! الرسمية تُجهَّز بموافقة ومفتاح مستخدم فقط، ومانيفست
//! التحديث يُتحقق توقيعه وبصمة حزمته من بايتات يزوّدها
//! المضيف. الحالة والأحداث والنتائج كلها typed.
//!
//! حدود صريحة (SPEC بندا 24/25، قرار local-only):
//! - لا شبكة في هذه الوحدة إطلاقًا، ولا وجهات Brave أبدًا.
//!   نقطة SafeBrowsing الافتراضية في buildflags هي وجهة
//!   Brave حرفيًا: محجوبة ببوابة صريحة
//!   ([`SafeBrowsingGate::BlockedBraveDefault`]) لا تُستعمل
//!   ولا تُعاد للمضيف كوجهة؛ البديل الوحيد نقطة خدمتنا
//!   المقابلة حين يزوّدها المضيف صراحة، وأي تجاوز بناء
//!   يشير لمضيف Brave محجوب كذلك.
//! - Translate: لا إرسال هنا؛ طلب مُجهَّز فقط بعد موافقة
//!   صريحة وإقرار بالإسناد ومفتاح يجلبه المستخدم نفسه
//!   (لا مفتاح مدمج ولا وجهة غير الرسمية)، والتنفيذ عند
//!   المضيف بناقله، وعدّاد الأحرف يُحدَّث بتأكيده.
//! - Updater: فحص manifest/hash من بايتات محلية/مجلوبة عند
//!   المضيف؛ لا جلب ولا تثبيت ولا تنفيذ هنا، والاختبارات
//!   بلا شبكة (fixture موقّع مضمّن).
//! - الإضافة المدمجة: اسمها ومفتاحها في المانيفست المترجم
//!   هوية Brave المرجعية؛ التسجيل محجوب حتى يزوّد المضيف
//!   اسمنا ومفتاح توقيعنا عند التغليف، فلا تُثبَّت بهوية
//!   Brave ولا تُدَّعى جاهزة قبلها.
//! - prefs ذاكرية تملكها الخدمة؛ الحفظ الدائم عند المضيف
//!   عبر [`ProfileRemaining::export_prefs`] و
//!   [`ProfileRemaining::import_prefs`]. مواد الاعتماد
//!   (كاش اعتماد AI premium، توكن شراء Android، إعدادات
//!   مفاتيح OHTTP) لا تُخزَّن هنا أصلًا: كتابتها مرفوضة
//!   صراحة ولا تخرج في التصدير.

use std::collections::BTreeMap;
use std::net::IpAddr;

use onyx_rust_ai_chat::common::UrlParts;
use onyx_rust_ai_chat::model_validator::{
    validate_custom_model_options, CustomModelOptions, ModelValidationResult,
    DEFAULT_CUSTOM_MODEL_CONTEXT_SIZE,
};
use onyx_rust_ai_chat::pref_names::{
    AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED, AI_CHAT_CONTEXT_MENU_ENABLED,
    AI_CHAT_CONVERSATION_SHARES, AI_CHAT_DICTATION_LOCALE, AI_CHAT_OBLIVIOUS_HTTP_KEY_CONFIGS,
    AI_CHAT_OLLAMA_FETCH_ENABLED, AI_CHAT_P3A_CHAT_COUNT_WEEKLY_STORAGE,
    AI_CHAT_P3A_CONTEXT_MENU_USAGES, AI_CHAT_P3A_ENTRY_POINT_USAGES, AI_CHAT_P3A_FIRST_USAGE_TIME,
    AI_CHAT_P3A_LAST_USAGE_TIME, AI_CHAT_P3A_OMNIBOX_OPEN_WEEKLY_STORAGE,
    AI_CHAT_P3A_PROMPT_COUNT_WEEKLY_STORAGE, AI_CHAT_P3A_SIDEBAR_USAGES,
    AI_CHAT_PREMIUM_CREDENTIAL_CACHE, AI_CHAT_PURCHASE_TOKEN_ANDROID, AI_CHAT_SHOW_TOOLBAR_BUTTON,
    AI_CHAT_SKILLS, AI_CHAT_STORAGE_ENABLED, AI_CHAT_SUBSCRIPTION_ACTIVE_ANDROID,
    AI_CHAT_TAB_ORGANIZATION_ENABLED, AI_CHAT_TAB_ORGANIZATION_SEND_PAGE_CONTENT,
    AI_CHAT_TOOLBAR_BUTTON_OPENS_FULL_PAGE, AI_CHAT_USER_CUSTOMIZATIONS,
    AI_CHAT_USER_CUSTOMIZATION_ENABLED, AI_CHAT_USER_MEMORIES, AI_CHAT_USER_MEMORY_ENABLED,
    AI_CHAT_WORKSPACE_CREATION_ENABLED, ALL_PREF_NAMES, ENABLED_BY_POLICY,
    LAST_ACCEPTED_DISCLAIMER, NTP_INPUT_DAY_ZERO_ENABLED, REMOTE_MODELS_CACHED_AT,
    USER_DISMISSED_PREMIUM_PROMPT, USER_DISMISSED_STORAGE_NOTICE,
};
use onyx_rust_ai_chat::tool_input_properties::{
    boolean_property, create_content_blocks_for_image, create_content_blocks_for_text,
    create_input_properties, integer_property, string_property, ContentBlock, DictValue,
};
use onyx_rust_extensions::brave_extension_manifest::{
    CONTENT_SCRIPT_ALL_FRAMES, CONTENT_SCRIPT_JS, CONTENT_SCRIPT_MATCHES, CONTENT_SCRIPT_RUN_AT,
    CONTENT_SECURITY_POLICY, DEFAULT_LOCALE, DESCRIPTION, ICONS, INCOGNITO, KEY, MANIFEST_VERSION,
    MAYBE_BACKGROUND_PERSISTENT, MAYBE_BACKGROUND_SCRIPTS, NAME, PERMISSIONS, VERSION,
};
use onyx_rust_playlist::buildflags::{
    enable_playlist, enable_playlist_arg, enable_playlist_webui, enable_playlist_webui_arg,
};
use onyx_rust_security::safebrowsing_buildflags::{
    safebrowsing_endpoint, BUILD_FLAGS_HEADER, BUILD_FLAGS_TARGET, BUILD_GN_IMPORTS,
    SAFEBROWSING_API_ENDPOINT_ARG, SAFEBROWSING_API_ENDPOINT_DEFAULT, SAFEBROWSING_ENDPOINT,
    SAFEBROWSING_TARGET,
};
use onyx_rust_shields::rules::{
    convert_settings_source, fp_content_setting_from_rules,
    setting_count_from_cosmetic_filtering_rules, setting_count_from_rules,
    webcompat_content_setting_from_rules, ContentSettingRule, ContentSettingSource,
    CosmeticFilteringRule, SettingSource, ShieldsSettingCounts, BALANCED_RULE_PATTERN,
};
use onyx_rust_shields::site::{ContentPattern, ContentSetting, HostPattern, SiteUrl};
use onyx_rust_tor::pref_names::{
    PrefRegistration as TorPrefRegistration, AUTO_ONION_REDIRECT, BRIDGES_CONFIG,
    BUILTIN_BRIDGES_REQUEST_TIME, CUSTOM_PROXY_ADDRESS, CUSTOM_PROXY_PORT,
    LOCAL_STATE_PREF_REGISTRATIONS, MIGRATE_OBSOLETE_PROFILE_PREFS_CLEAR,
    OBSOLETE_ONION_ONLY_IN_TOR_WINDOWS, PROFILE_PREF_REGISTRATIONS,
    PROFILE_PREF_REGISTRATIONS_FOR_MIGRATION, TOR_DISABLED, TOR_PROFILE_DIR, TOR_PROFILE_ID,
};
use onyx_rust_translate::google_official::{
    estimated_monthly_cost_cents, is_official_endpoint, ApiKey, GoogleTranslateConfig,
    PreparedTranslateRequest, TranslateBlocked, TranslateProvider,
    ADVANCED_MAX_CODE_POINTS_PER_REQUEST, BASIC_MAX_REQUEST_BYTES, CONSENT_DISCLOSURE_AR,
    FREE_CHARS_PER_MONTH, GOOGLE_CLOUD_TRANSLATE_BASIC_ENDPOINT, QUOTA_CHARS_PER_MINUTE,
    RECOMMENDED_MAX_CHARS_PER_REQUEST, USD_PER_MILLION_CHARS,
};
use onyx_rust_updater::releases::{
    github_releases_base, sha256_hex, validate_https_url, verify_and_parse_manifest, Artifact,
    Manifest, ReleaseError, Version, MANIFEST_NAME, MANIFEST_SCHEMA, MAX_MANIFEST_BYTES,
    MAX_SIGNATURE_BYTES, PRODUCT, SIGNATURE_NAME,
};

// تقسيم وحدات فرعية (خفض عقدة الملف في Graphify): المسارات العامة كما هي عبر إعادة التصدير.
mod types;
pub use types::*;
mod types_more;
pub use types_more::*;
mod core;
pub use core::*;
mod ai_chat;
mod extension_shields;
mod safebrowsing_translate;
#[cfg(test)]
mod tests;
mod tor_playlist;
mod updater;

mod persistence;
