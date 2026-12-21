use super::*;

/// قيمة pref بروفايل كما يحفظها المضيف ويعيدها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemainingPrefValue {
    Null,
    Bool(bool),
    Int(i64),
    String(String),
    StringList(Vec<String>),
    Dict(Vec<(String, RemainingPrefValue)>),
}

impl RemainingPrefValue {
    pub(crate) fn as_bool(&self) -> Option<bool> {
        match self {
            RemainingPrefValue::Bool(value) => Some(*value),
            _ => None,
        }
    }
    pub(crate) fn as_int(&self) -> Option<i64> {
        match self {
            RemainingPrefValue::Int(value) => Some(*value),
            _ => None,
        }
    }
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            RemainingPrefValue::String(value) => Some(value),
            _ => None,
        }
    }
    pub(crate) fn as_list(&self) -> Option<&[String]> {
        match self {
            RemainingPrefValue::StringList(values) => Some(values),
            _ => None,
        }
    }
}

/// مدخلات حد الربط: ما كان في Brave قرارات بناء/سياسة/
/// تغليف/إعداد خدمة، مداخل صريحة هنا لا قيم مخترعة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileRemainingConfig {
    /// منصة البناء: أسماء prefs الـAndroid الستة في
    /// `ai-chat/pref_names` لا توجد خارج Android أصلًا.
    pub is_android: bool,
    /// `is_brave_origin_branded` لاشتقاق `enable_playlist`.
    pub is_brave_origin_branded: bool,
    /// `toolkit_views` لاشتقاق `enable_playlist_webui`.
    pub toolkit_views: bool,
    /// تجاوز `declare_args` لقيمة `enable_playlist` إن حضر.
    pub playlist_override: Option<bool>,
    /// تجاوز `declare_args` لقيمة `enable_playlist_webui`.
    pub playlist_webui_override: Option<bool>,
    /// قيمة pref السياسة `ENABLED_BY_POLICY` الابتدائية:
    /// `false` يعني سياسة أطفأت مساعد AI فلا تفعيل.
    pub ai_chat_enabled_by_policy: bool,
    /// علم `kAllowPrivateIPs` الحالي عند حد الربط
    /// (افتراضيه في الأصل مطفأ): يسمح بنقطة نهاية
    /// نموذج مخصص على IP خاص عبر HTTP.
    pub ai_chat_allow_private_ips: bool,
    /// اسم إضافتنا المدمجة عند التغليف؛ غيابه أو مساواته
    /// اسم Brave المرجعي يحجب التسجيل.
    pub own_extension_name: Option<String>,
    /// مفتاح توقيع إضافتنا العام عند التغليف؛ غيابه أو
    /// مساواته مفتاح Brave المرجعي يحجب التسجيل.
    pub own_extension_public_key: Option<String>,
    /// قيمة وسيط البناء `safebrowsing_api_endpoint` إن
    /// مرّرها البناء؛ غيابها يعني الافتراضي Brave المحجوب.
    pub safebrowsing_build_arg_override: Option<String>,
    /// نقطة SafeBrowsing لخدمتنا المقابلة (مضيف أو رابط
    /// HTTPS) حين تقوم؛ هي البديل الصريح الوحيد عن
    /// الافتراضي المحجوب، ووجهة Brave فيها محجوبة كذلك.
    pub own_safebrowsing_endpoint: Option<String>,
    /// قيمة feature خدمة استثناءات webcompat الحالية.
    pub webcompat_exceptions_feature_enabled: bool,
    /// قناة/منصة/معمارية حزمة التحديث المطلوبة حرفيًا.
    pub updater_channel: String,
    pub updater_platform: String,
    pub updater_arch: String,
    /// المفتاح العام Ed25519 المثبّت للتحقق من المانيفست.
    pub updater_public_key: [u8; 32],
    /// الإصدار الشغال وآخر تسلسل مانيفست مقبول عند البدء.
    pub current_version: String,
    pub last_update_sequence: u64,
    /// حد حجم حزمة التحديث المقبول.
    pub max_artifact_bytes: u64,
    /// مالك/مستودع GitHub Releases لواصف أساس التحديث إن
    /// كانت الاستضافة هناك؛ الواصف فقط، لا جلب هنا.
    pub updater_github_owner_repo: Option<(String, String)>,
}

impl Default for ProfileRemainingConfig {
    fn default() -> Self {
        Self {
            is_android: false,
            is_brave_origin_branded: false,
            toolkit_views: true,
            playlist_override: None,
            playlist_webui_override: None,
            ai_chat_enabled_by_policy: true,
            ai_chat_allow_private_ips: false,
            own_extension_name: None,
            own_extension_public_key: None,
            safebrowsing_build_arg_override: None,
            own_safebrowsing_endpoint: None,
            webcompat_exceptions_feature_enabled: true,
            updater_channel: "stable".to_string(),
            updater_platform: "windows".to_string(),
            updater_arch: "x86_64".to_string(),
            updater_public_key: [0u8; 32],
            current_version: "0.0.0".to_string(),
            last_update_sequence: 0,
            max_artifact_bytes: 512 * 1024 * 1024,
            updater_github_owner_repo: None,
        }
    }
}

/// خطأ خدمة البروفايل: كل رفض مغلق ومسمّى، لا نجاح كاذب.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileRemainingError {
    /// اسم pref ليس من أسماء الجزر المعروفة.
    UnknownPref(String),
    /// pref خاص بـAndroid على بناء غير Android.
    AndroidOnlyPref(String),
    /// pref مادة اعتماد: لا يُخزَّن في هذه الخدمة أصلًا.
    SensitivePrefRefused(String),
    /// سياسة أطفأت مساعد AI.
    AiChatDisabledByPolicy,
    /// تفعيل تخزين/ذاكرة قبل قبول إخلاء المسؤولية.
    DisclaimerNotAccepted,
    /// قيمة غير صالحة لحدثها، بسبب ثابت قابل للعرض.
    InvalidValue(&'static str),
    /// Playlist معطلة بأعلام البناء.
    PlaylistDisabled,
    /// واجهة Playlist معطلة بأعلام البناء.
    PlaylistWebUiDisabled,
    /// عنصر Playlist بمعرّف موجود أصلًا.
    DuplicatePlaylistItem(String),
    /// عنصر Playlist غير موجود.
    PlaylistItemNotFound(String),
}

/// حدث بروفايل مسجل بترتيبه؛ المضيف يستهلكه للواجهة/
/// الحفظ، ولا يحمل أسرارًا ولا نصوص ترجمة ولا مفاتيح.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemainingEvent {
    pub sequence: u64,
    pub kind: RemainingEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemainingEventKind {
    AiChatDisclaimerAccepted {
        at_unix: i64,
    },
    AiChatPrefChanged {
        name: &'static str,
    },
    AiChatUsageRecorded {
        counter_pref: &'static str,
        total: i64,
    },
    AiChatCustomModelConfigured {
        context_size: i32,
    },
    AiChatCustomModelCleared,
    TorPrefChanged {
        name: &'static str,
    },
    TorObsoletePrefsMigrated {
        cleared: Vec<&'static str>,
    },
    PlaylistItemAdded {
        id: String,
    },
    PlaylistItemRemoved {
        id: String,
    },
    ExtensionManifestAudited {
        ready_to_register: bool,
    },
    ShieldsRuleAdded {
        kind: ShieldsRuleKind,
    },
    ShieldsRulesCleared,
    SafeBrowsingGateEvaluated {
        gate: SafeBrowsingGate,
    },
    TranslateConsentChanged {
        granted: bool,
    },
    TranslateRequestPrepared {
        billed_chars: u64,
    },
    TranslateExecutionConfirmed {
        chars_used_this_month: u64,
    },
    UpdateManifestChecked {
        version: String,
        verified: bool,
    },
    UpdateInstallConfirmed {
        version: String,
    },
}

/// هل الوجهة Brave؟ أي مضيف `brave.com`/`bravesoftware.com`
/// أو نطاق فرعي منهما، في رابط أو مضيف مجرد. وجهات Brave
/// محجوبة في كل بوابات هذه الوحدة.
pub fn is_brave_destination(destination: &str) -> bool {
    let host = host_of(destination).unwrap_or_else(|| {
        destination
            .trim()
            .trim_end_matches('.')
            .to_ascii_lowercase()
    });
    host == "brave.com"
        || host.ends_with(".brave.com")
        || host == "bravesoftware.com"
        || host.ends_with(".bravesoftware.com")
}

/// مضيف رابط `scheme://[userinfo@]host[:port][/...]`، أو
/// `None` لغير الرابط المطلق.
pub(crate) fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit('@').next()?;
    let host = match authority.strip_prefix('[') {
        Some(rest) => rest.split(']').next()?,
        None => authority.split(':').next()?,
    };
    if host.is_empty() {
        None
    } else {
        Some(host.trim_end_matches('.').to_ascii_lowercase())
    }
}

/// مضيف صالح كنقطة خدمة: حروف/أرقام/شرطات ونقاط، بلا
/// مسافات ولا شرطة سفلية ولا بداية/نهاية بنقطة أو شرطة.
pub(crate) fn is_valid_service_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 253
        && host.contains('.')
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

/// حالة مساعد AI كما تقرأها الواجهة من prefs البروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiChatStatus {
    pub enabled_by_policy: bool,
    pub disclaimer_accepted_at: Option<i64>,
    pub storage_enabled: bool,
    pub autocomplete_provider_enabled: bool,
    pub context_menu_enabled: bool,
    pub show_toolbar_button: bool,
    pub toolbar_button_opens_full_page: bool,
    pub tab_organization_enabled: bool,
    pub tab_organization_send_page_content: bool,
    pub user_customization_enabled: bool,
    pub user_memory_enabled: bool,
    pub skills: Vec<String>,
    pub ollama_fetch_enabled: bool,
    pub workspace_creation_enabled: bool,
    pub ntp_input_day_zero_enabled: bool,
    pub dictation_locale: Option<String>,
    pub remote_models_cached_at: Option<i64>,
    pub user_dismissed_premium_prompt: bool,
    pub user_dismissed_storage_notice: bool,
    /// عدد أسماء prefs المعروفة كلها في الجزيرة (63).
    pub known_pref_names: usize,
}

/// نموذج مستخدم خاص (BYOM) مقبول بتحقق
/// `model_validator` (موجة 10 C): مخطط ومضيف نقطة
/// النهاية كما حللهما حد الربط وحجم السياق؛ لا مفتاح
/// يُحفظ هنا أصلًا ولا وجهة Brave تُقبل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiChatCustomModel {
    pub endpoint_scheme: String,
    pub endpoint_host: String,
    pub context_size: i32,
}

/// حدث استعمال مساعد AI يُعدّ محليًا في pref عدّاده؛
/// العدّادات محلية فقط ولا تُرفع لأي خدمة من هنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiChatUsageKind {
    Chat,
    Prompt,
    OmniboxOpen,
    Sidebar,
    ContextMenu,
    EntryPoint,
}

impl AiChatUsageKind {
    pub(crate) fn counter_pref(self) -> &'static str {
        match self {
            AiChatUsageKind::Chat => AI_CHAT_P3A_CHAT_COUNT_WEEKLY_STORAGE,
            AiChatUsageKind::Prompt => AI_CHAT_P3A_PROMPT_COUNT_WEEKLY_STORAGE,
            AiChatUsageKind::OmniboxOpen => AI_CHAT_P3A_OMNIBOX_OPEN_WEEKLY_STORAGE,
            AiChatUsageKind::Sidebar => AI_CHAT_P3A_SIDEBAR_USAGES,
            AiChatUsageKind::ContextMenu => AI_CHAT_P3A_CONTEXT_MENU_USAGES,
            AiChatUsageKind::EntryPoint => AI_CHAT_P3A_ENTRY_POINT_USAGES,
        }
    }
}

/// نتيجة كتابة pref مساعد AI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiChatPrefOutcome {
    pub name: String,
    pub value: RemainingPrefValue,
}

/// وضع بروكسي Tor: عملية مضمّنة أو SOCKS خاص بالمستخدم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TorProxyMode {
    EmbeddedTor,
    CustomProxy { address: String, port: u16 },
}

/// حالة Tor كما تقرأها الواجهة من prefs المسجلة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorStatus {
    pub tor_disabled: bool,
    pub auto_onion_redirect: bool,
    pub proxy_mode: TorProxyMode,
    pub bridges_configured: bool,
    pub builtin_bridges_request_time: Option<i64>,
    pub profile_id: &'static str,
    pub profile_dir: &'static str,
}

/// قرار تنقّل لنطاق onion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnionNavigationOutcome {
    /// ليس onion: يبقى في النافذة الحالية.
    StayInCurrentWindow,
    /// onion والتوجيه التلقائي مفعّل: نافذة Tor ببروفايلها.
    OpenInTorWindow {
        profile_id: &'static str,
        profile_dir: &'static str,
    },
    /// onion لكن التوجيه التلقائي مطفأ: قرار مستخدم صريح.
    NeedsExplicitTorWindow,
    /// Tor معطّل بالـpref: لا نافذة Tor أصلًا.
    BlockedTorDisabled,
}
