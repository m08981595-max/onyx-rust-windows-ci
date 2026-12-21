use super::*;

/// حالة Playlist بأعلام البناء المشتقة والمجاوزة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaylistStatus {
    pub enabled: bool,
    pub webui_enabled: bool,
    /// الاشتقاقان الافتراضيان قبل أي تجاوز بناء، للعرض
    /// والتشخيص حتى لا يخفي التجاوز أصله.
    pub default_enabled: bool,
    pub default_webui_enabled: bool,
    pub item_count: usize,
}

/// عنصر Playlist محلي.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    pub id: String,
    pub title: String,
    pub url: String,
}

/// تدقيق مانيفست الإضافة المدمجة المترجم: قيمه كما هي
/// وتصنيف أذوناته، بلا ادعاء جاهزية تسجيل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionManifestAudit {
    pub version: &'static str,
    pub reference_name: &'static str,
    pub manifest_version: u32,
    pub description_key: &'static str,
    pub default_locale: &'static str,
    pub icon_sizes: Vec<&'static str>,
    pub background_scripts: Vec<&'static str>,
    pub background_persistent: bool,
    pub content_script_matches: Vec<&'static str>,
    pub content_script_js: Vec<&'static str>,
    pub content_script_run_at: &'static str,
    pub content_script_all_frames: bool,
    pub permissions: Vec<&'static str>,
    /// أذونات مضيف واسعة (`<all_urls>` ونحوها) كما هي.
    pub broad_host_permissions: Vec<&'static str>,
    /// أذونات حساسة معروفة حاضرة في القائمة.
    pub sensitive_permissions: Vec<&'static str>,
    pub content_security_policy: &'static str,
    /// هل CSP يسمح بالاتصال لأي وجهة (`connect-src *`)؟
    pub csp_allows_any_connect: bool,
    pub incognito: &'static str,
    /// المفتاح المرجعي حاضر (قيمته لا تُعاد كوجهة/هوية).
    pub has_reference_key: bool,
    /// ثوابت البنية سليمة (إصدار مانيفست، توقيت حقن،
    /// سكربتات خلفية، CSP مقيد افتراضيًا).
    pub structure_valid: bool,
}

/// نتيجة طلب تسجيل الإضافة المدمجة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionRegistrationOutcome {
    /// جاهزة للتسجيل عند المضيف بهويتنا المزوّدة.
    Ready {
        name: String,
        manifest_version: u32,
        description_key: &'static str,
        default_locale: &'static str,
        permission_count: usize,
        content_script_matches: Vec<&'static str>,
    },
    /// لا اسمنا أو لا مفتاحنا أو أحدهما هوية Brave
    /// المرجعية: لا تسجيل ولا تثبيت بهوية Brave.
    NeedsOwnIdentity { reasons: Vec<&'static str> },
    /// بنية المانيفست نفسها غير سليمة.
    InvalidManifest,
}

/// نوع قاعدة Shields المخزنة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldsRuleKind {
    Fingerprinting,
    Webcompat,
    CosmeticFiltering,
}

/// نمط مضيف مملوك لقاعدة مخزنة في البروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnedHostPattern {
    Wildcard,
    Host(String),
    DomainAndSubdomains(String),
}

impl OwnedHostPattern {
    pub(crate) fn as_host_pattern(&self) -> HostPattern<'_> {
        match self {
            OwnedHostPattern::Wildcard => HostPattern::Wildcard,
            OwnedHostPattern::Host(host) => HostPattern::Host(host),
            OwnedHostPattern::DomainAndSubdomains(domain) => HostPattern::DomainWildcard(domain),
        }
    }
    pub(crate) fn is_valid(&self) -> bool {
        match self {
            OwnedHostPattern::Wildcard => true,
            OwnedHostPattern::Host(host) | OwnedHostPattern::DomainAndSubdomains(host) => {
                !host.trim().is_empty() && !host.contains(['/', ':', ' '])
            }
        }
    }
}

/// قاعدة محتوى مملوكة (بصمة/webcompat) بمصدرها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedContentRule {
    pub scheme: String,
    pub primary: OwnedHostPattern,
    pub secondary_scheme: String,
    pub secondary: OwnedHostPattern,
    pub setting: ContentSetting,
    pub source: SettingSource,
}

impl OwnedContentRule {
    pub(crate) fn as_rule(&self) -> ContentSettingRule<'_> {
        ContentSettingRule {
            primary_pattern: ContentPattern {
                scheme: &self.scheme,
                host: self.primary.as_host_pattern(),
            },
            secondary_pattern: ContentPattern {
                scheme: &self.secondary_scheme,
                host: self.secondary.as_host_pattern(),
            },
            setting: self.setting,
        }
    }
}

/// قاعدة تصفية تجميلية مملوكة بقيمتها المخزنة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedCosmeticRule {
    pub scheme: String,
    pub primary: OwnedHostPattern,
    pub stored: Vec<(String, Option<i32>)>,
}

/// نتيجة إضافة قاعدة Shields: مصدرها محوّلًا بعدّادات
/// النوع بعد الإضافة، كما تحسبها وحدة القواعد المترجمة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldsRuleOutcome {
    pub kind: ShieldsRuleKind,
    pub converted_source: ContentSettingSource,
    pub counts: ShieldsSettingCounts,
}

/// حكم Shields على تنقّل واحد من القواعد المخزنة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldsNavigationOutcome {
    pub fingerprinting: ContentSetting,
    pub webcompat: ContentSetting,
    pub fingerprinting_counts: ShieldsSettingCounts,
    pub webcompat_counts: ShieldsSettingCounts,
    pub cosmetic_counts: ShieldsSettingCounts,
}

/// بوابة نقطة SafeBrowsing: الافتراضي Brave محجوب دائمًا،
/// والبديل خدمتنا الصريحة فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafeBrowsingGate {
    /// لا تجاوز بناء ولا نقطة خدمتنا: الافتراضي Brave
    /// محجوب ولا يُستعمل؛ يلزم مقابلنا الخاص.
    BlockedBraveDefault,
    /// تجاوز/نقطة مزوّدة تشير لمضيف Brave: محجوبة.
    BlockedBraveEndpoint,
    /// نقطة مزوّدة غير صالحة الشكل: رفض مغلق.
    InvalidEndpoint,
    /// نقطة خدمتنا مزوّدة وصالحة: واصفها جاهز للمضيف،
    /// ولا طلب يخرج من هذه الوحدة.
    ReadyForOwnService,
}

/// نتيجة تقييم بوابة SafeBrowsing مع واصف البناء المترجم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeBrowsingOutcome {
    pub gate: SafeBrowsingGate,
    /// اسم وسيط البناء كما في buildflags المترجمة.
    pub build_arg_name: &'static str,
    /// نقطة خدمتنا فقط عند الجاهزية؛ وجهة Brave لا تُعاد
    /// هنا أبدًا حتى لا تُستعمل سهوًا.
    pub own_endpoint_host: Option<String>,
    pub build_flags_header: &'static str,
    pub build_flags_target: &'static str,
    pub safebrowsing_target: &'static str,
    pub build_gn_imports: [&'static str; 2],
}

/// حكم تهديد محلي مخزن لمضيف، زوّده المضيف من خدمتنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafeBrowsingVerdict {
    Safe,
    Dangerous,
    Unknown,
}

/// قرار تنقّل من جهة SafeBrowsing المحلي.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SafeBrowsingDecision {
    /// حكم محلي مخزن يغني عن أي طلب.
    LocalVerdict(SafeBrowsingVerdict),
    /// لا حكم محلي: البوابة تحسم، ولا طلب من هنا.
    Gate(SafeBrowsingOutcome),
}

/// حالة ترجمة Google الرسمية للعرض؛ المفتاح لا يظهر أبدًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranslateStatus {
    pub provider: TranslateProvider,
    pub explicit_consent: bool,
    pub attribution_acknowledged: bool,
    pub has_user_api_key: bool,
    pub endpoint: &'static str,
    pub monthly_char_budget: u64,
    pub chars_used_this_month: u64,
    pub chars_remaining_this_month: u64,
    pub free_chars_per_month: u64,
    pub usd_per_million_chars: u64,
    pub quota_chars_per_minute: u64,
    pub recommended_max_chars_per_request: usize,
    pub basic_max_request_bytes: usize,
    pub advanced_max_code_points_per_request: usize,
    pub estimated_monthly_cost_cents: u64,
}

/// طلب ترجمة مُجهَّز ولم يُرسل؛ التنفيذ عند المضيف.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedTranslateOutcome {
    pub request: PreparedTranslateRequest,
    pub endpoint_is_official: bool,
    pub chars_remaining_after: u64,
}

/// واصف مصدر تحديثنا: أسماء/حدود المانيفست المترجمة
/// وأساس الاستضافة إن زُوّد، بلا جلب.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdaterDescriptor {
    pub product: &'static str,
    pub manifest_schema: u64,
    pub manifest_name: &'static str,
    pub signature_name: &'static str,
    pub max_manifest_bytes: u64,
    pub max_signature_bytes: u64,
    pub channel: String,
    pub platform: String,
    pub arch: String,
    pub current_version: String,
    pub last_sequence: u64,
    /// أساس HTTPS صالح وغير Brave إن زُوّد مالك/مستودع.
    pub base_url: Option<String>,
}

/// نتيجة فحص مانيفست تحديث من بايتات المضيف.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    /// نفس تسلسل المثبت وإصداره: لا جديد.
    UpToDate { current: String },
    /// مانيفست موقّع وصالِح وحزمة منصتنا معروفة، لكن
    /// بايتات الحزمة لم تُزوَّد بعد فالبصمة لم تُفحص.
    AvailableNeedsArtifact {
        manifest: Manifest,
        artifact: Artifact,
    },
    /// مانيفست وحزمة اجتازا التوقيع والحجم وSHA-256:
    /// جاهز لتثبيت المضيف، ولا تثبيت من هنا.
    VerifiedReadyToInstall {
        manifest: Manifest,
        artifact: Artifact,
    },
}

/// خطأ فحص تحديث: كل فشل مغلق ومسمّى.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckError {
    /// خطأ وحدة releases المترجمة كما هو (توقيع/مانيفست).
    Release(ReleaseError),
    ChannelMismatch {
        offered: String,
        expected: String,
    },
    Expired {
        expires_at: u64,
        now_unix: u64,
    },
    Replay {
        sequence: u64,
        last_seen: u64,
    },
    NotNewer {
        offered: String,
        current: String,
    },
    NoArtifact {
        platform: String,
        arch: String,
    },
    ArtifactTooLarge {
        size: u64,
        max: u64,
    },
    SizeMismatch {
        expected: u64,
        actual: u64,
    },
    HashMismatch,
    InvalidCurrentVersion(String),
}

impl From<ReleaseError> for UpdateCheckError {
    fn from(error: ReleaseError) -> Self {
        UpdateCheckError::Release(error)
    }
}

/// أسماء prefs مساعد AI الخاصة بـAndroid وحدها.
pub(crate) const AI_CHAT_ANDROID_ONLY_PREFS: [&str; 6] = [
    AI_CHAT_SUBSCRIPTION_ACTIVE_ANDROID,
    AI_CHAT_PURCHASE_TOKEN_ANDROID,
    "onyx.ai_chat.package_name_android",
    "onyx.ai_chat.product_id_android",
    "onyx.ai_chat.order_id_android",
    "onyx.ai_chat.subscription_link_status_android",
];

/// أسماء prefs مواد اعتماد لا تُخزَّن في هذه الخدمة.
pub(crate) const AI_CHAT_SENSITIVE_PREFS: [&str; 3] = [
    AI_CHAT_PREMIUM_CREDENTIAL_CACHE,
    AI_CHAT_PURCHASE_TOKEN_ANDROID,
    AI_CHAT_OBLIVIOUS_HTTP_KEY_CONFIGS,
];
