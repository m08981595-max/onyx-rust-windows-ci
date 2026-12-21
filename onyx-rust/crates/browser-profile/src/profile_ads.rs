//! ProfileAds — خدمة إعلانات بروفايل واحد عندنا: تصل
//! جزيرتي `ads_constants` و`pref_names` من `crates/ads`
//! (كانتا ثوابت مترجمة بلا مستدعٍ في shell) بحالة بروفايل
//! وأحداث ونتائج typed، على نمط بقية `profile_*`.
//!
//! حدود صريحة (local-only): لا كتالوج ولا مُصدِرون ولا
//! تأكيدات ولا OHTTP ولا أي وجهة/مفتاح Brave — تلك خدمات
//! خادمية ليست في السورس وتحتاج مقابلنا الخاص (SPEC بند
//! 25)، فطلب تحديث الكتالوج يفشل مغلقًا بنتيجة typed ولا
//! يُرسل شيء. ما يعمل هنا هو حالة التفضيلات المحلية فقط:
//! تفعيل صريح بموافقة، سقف إعلانات/ساعة، استهداف تقسيم
//! فرعي باختيار المستخدم، تفاعلات محلية، ومسح بيانات
//! يحفظ الاستثناءين الموثقين في الأصل (`SPONSORED_ENABLED`
//! يُستعاد بعد المسح، وpref إشعار نتيجة البحث خارج بادئة
//! المسح قصدًا). أهلية إشعار تُحسب محليًا ولا تُعرض إعلانات
//! فعلية بلا كتالوج مقابل.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use onyx_rust_ads::ad_info::{
    AdInfo, AdType, NewTabPageAdInfo, NotificationAdInfo, SearchResultAdInfo, TargetUrl,
};
use onyx_rust_ads::ad_type::{
    to_mojom_ad_type, to_string as ad_type_to_string, NEW_TAB_PAGE_AD_TYPE, NOTIFICATION_AD_TYPE,
    SEARCH_RESULT_AD_TYPE, UNDEFINED_TYPE,
};
use onyx_rust_ads::ads_constants::{CLIENT_JSON_FILENAME, DATABASE_FILENAME, TRACE_EVENT_CATEGORY};
use onyx_rust_ads::ads_util::{is_staging_environment, is_supported_region, AdsUtilBoundary};
use onyx_rust_ads::condition_matcher::{
    match_condition, match_conditions, ConditionMatchResult, ConditionMatcherMap,
};
use onyx_rust_ads::confirmation_type::{
    to_mojom_confirmation_type, to_string as confirmation_type_to_string, ConfirmationType,
    CLICKED_TYPE, CONVERSION_TYPE, DISLIKED_AD_TYPE, DISMISSED_TYPE, INTERACTION_TYPE, LANDED_TYPE,
    LIKED_AD_TYPE, MARK_AD_AS_INAPPROPRIATE_TYPE, MEDIA_100_TYPE, MEDIA_25_TYPE, MEDIA_PLAY_TYPE,
    SAVED_AD_TYPE, SERVED_IMPRESSION_TYPE, UNDEFINED_TYPE as CONFIRMATION_UNDEFINED_TYPE,
    VIEWED_IMPRESSION_TYPE,
};
use onyx_rust_ads::environment::RewardsEnvironment;
use onyx_rust_ads::exclusion_rule_util::{
    does_respect_campaign_cap, does_respect_creative_cap, does_respect_creative_set_cap,
    AdEventInfo, CreativeAdInfo,
};
use onyx_rust_ads::features::Platform as AdsPlatform;
use onyx_rust_ads::locale_util::{
    current_country_code, current_language_code, LocaleBoundary, DEFAULT_LANGUAGE_CODE,
};
use onyx_rust_ads::notification_ad_value_util::{
    notification_ad_from_dict, notification_ad_to_dict, notification_ads_from_list,
    notification_ads_to_list, Value as NotificationAdValue,
};
use onyx_rust_ads::once_closure_task_queue::OnceClosureTaskQueue;
use onyx_rust_ads::pref_names::{
    AD_REACTIONS, BROWSER_VERSION_NUMBER, CATALOG_ID, CATALOG_LAST_UPDATED, CATALOG_PING,
    CATALOG_VERSION, DIAGNOSTIC_ID, ENABLED_FOR_LAST_PROFILE, EVER_ENABLED_FOR_ANY_PROFILE,
    FIRST_RUN_AT, GRACE_PERIOD, ISSUERS, ISSUER_PING, MARKED_AS_INAPPROPRIATE,
    MAXIMUM_NOTIFICATION_ADS_PER_HOUR, NEXT_PAYMENT_TOKEN_REDEMPTION_AT, NOTIFICATIONS_ENABLED,
    NOTIFICATION_ADS, OBLIVIOUS_HTTP_KEY_CONFIG, OBLIVIOUS_HTTP_KEY_CONFIG_EXPIRES_AT,
    ORDER_EXTRACTION_PATTERNS_CONFIG, SAVE_ADS, SEGMENT_REACTIONS, SERVE_AD_AT,
    SHOULD_ALLOW_SUBDIVISION_TARGETING, SHOULD_SHOW_ONBOARDING_NOTIFICATION,
    SHOULD_SHOW_SEARCH_RESULT_AD_CLICKED_INFO_BAR, SPONSORED_ENABLED,
    SUBDIVISION_TARGETING_AUTO_DETECTED_SUBDIVISION,
    SUBDIVISION_TARGETING_USER_SELECTED_SUBDIVISION,
};
use onyx_rust_ads::supported_subdivisions::get_supported_subdivisions;

/// سقف محلي صارم لعدد إشعارات الإعلانات في الساعة عندنا؛
/// ليس قيمة Brave (الجزيرة تحمل اسم الـpref فقط)، ويُرفض
/// ما فوقه بدل قصّه صامتًا.
pub const MAX_LOCAL_NOTIFICATION_ADS_PER_HOUR: u32 = 10;

/// مدخلات حد الربط عند إنشاء خدمة إعلانات البروفايل، كما
/// يقرأها المضيف من prefs/الإعداد، بلا قيم مخترعة من
/// Chromium وبلا أي وجهة خادمية.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileAdsConfig {
    /// رقم إصدار المتصفح كما يُحفظ في
    /// `BROWSER_VERSION_NUMBER`؛ فارغ = لم يُضبط بعد.
    pub browser_version_number: String,
    /// فترة سماح أول تشغيل بالثواني (`GRACE_PERIOD`)؛
    /// صفر = بلا فترة سماح.
    pub grace_period_secs: u64,
    /// هل يُعرض إشعار التهيئة أول مرة
    /// (`SHOULD_SHOW_ONBOARDING_NOTIFICATION`).
    pub show_onboarding_notification: bool,
}

impl Default for ProfileAdsConfig {
    fn default() -> Self {
        Self {
            browser_version_number: String::new(),
            grace_period_secs: 0,
            show_onboarding_notification: true,
        }
    }
}

/// قيمة pref محلية typed كما تُقرأ في لقطة التسجيل؛
/// `Unset` لما لا مقابل خادميًا له عندنا بعد (كتالوج/
/// مُصدِرون/OHTTP/تشخيص) فلا تُخترع له قيمة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdsPrefValue {
    Bool(bool),
    Int(u64),
    Text(String),
    TextList(Vec<String>),
    Unset,
}

/// سطر واحد في لقطة prefs الإعلانات: الاسم الحرفي من
/// الجزيرة وقيمته المحلية الحالية، وهل يمسحه مسح بيانات
/// الإعلانات (قاعدة البادئة واستثناءاها في الأصل).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdsPrefEntry {
    pub name: &'static str,
    pub value: AdsPrefValue,
    pub cleared_with_ads_data: bool,
}

/// نوع تفاعل المستخدم مع إعلان، مقابل prefs التفاعلات
/// الثلاثة في الجزيرة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdReactionKind {
    /// `AD_REACTIONS`
    Reacted,
    /// `SEGMENT_REACTIONS` (المفتاح معرّف شريحة لا إعلان)
    SegmentReacted,
    /// `SAVE_ADS`
    Saved,
    /// `MARKED_AS_INAPPROPRIATE`
    MarkedInappropriate,
}

/// حدث بروفايل تستقبله الخدمة من المضيف. التفعيل يحمل
/// موافقة صريحة؛ بلا موافقة لا يتغير شيء.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileAdsEvent {
    /// فتح البروفايل في وقت `now_unix_secs`.
    ProfileOpened { now_unix_secs: u64 },
    /// تفعيل/تعطيل إشعارات الإعلانات (`NOTIFICATIONS_ENABLED`).
    SetNotificationsEnabled {
        enabled: bool,
        explicit_consent: bool,
    },
    /// تفعيل/تعطيل المحتوى المموّل (`SPONSORED_ENABLED`)؛
    /// اختيار يعيش بعد مسح بيانات الإعلانات كما الأصل.
    SetSponsoredEnabled {
        enabled: bool,
        explicit_consent: bool,
    },
    /// سقف الإشعارات في الساعة
    /// (`MAXIMUM_NOTIFICATION_ADS_PER_HOUR`)، 1..=السقف المحلي.
    SetMaximumNotificationAdsPerHour { per_hour: u32 },
    /// استهداف التقسيم الفرعي: سماح + كود مختار يدويًا
    /// (مثل `EG-C`؛ لا كشف تلقائي عندنا فلا يُملأ
    /// `SUBDIVISION_TARGETING_AUTO_DETECTED_SUBDIVISION`).
    SetSubdivisionTargeting {
        allowed: bool,
        user_selected_code: Option<String>,
    },
    /// تفاعل محلي مع إعلان/شريحة بمعرّف غير فارغ.
    RecordReaction { kind: AdReactionKind, id: String },
    /// إخفاء إشعار التهيئة بعد عرضه.
    DismissOnboardingNotification,
    /// إظهار/إخفاء شريط معلومة نقر إعلان نتيجة البحث؛
    /// pref خارج بادئة المسح فيعيش بعد المسح.
    SetSearchResultAdClickedInfoBar { show: bool },
    /// طلب تحديث الكتالوج/المُصدِرين: يفشل مغلقًا دائمًا
    /// حتى يقوم مقابلنا الخادمي، ولا يُرسل شيء.
    RequestCatalogRefresh,
    /// مسح بيانات الإعلانات المحلية مع حفظ الاستثناءين.
    ClearAdsData,
    /// إغلاق البروفايل؛ بعده تُرفض الأحداث.
    ProfileClosed,
}

/// أخطاء الخدمة typed — فشل مغلق بلا بديل صامت.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileAdsError {
    /// التفعيل بلا موافقة صريحة من المستخدم.
    ExplicitConsentRequired,
    /// سقف ساعة خارج 1..=السقف المحلي.
    InvalidMaximumPerHour,
    /// كود تقسيم فرعي غير صالح الشكل.
    InvalidSubdivisionCode,
    /// معرّف إعلان/شريحة فارغ.
    EmptyReactionId,
    /// لا خادم إعلانات مقابل عندنا بعد؛ لا وجهة Brave.
    NoAdsServerCounterpart,
    /// البروفايل مغلق.
    ProfileClosed,
}

/// نتيجة حدث ناجح typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileAdsOutcome {
    Opened {
        first_run: bool,
        onboarding_notification_pending: bool,
    },
    NotificationsEnabledChanged {
        enabled: bool,
    },
    SponsoredEnabledChanged {
        enabled: bool,
    },
    MaximumPerHourChanged {
        per_hour: u32,
    },
    SubdivisionTargetingChanged {
        allowed: bool,
        user_selected_code: Option<String>,
    },
    ReactionRecorded {
        kind: AdReactionKind,
        total_for_kind: usize,
    },
    OnboardingDismissed,
    SearchResultAdClickedInfoBarChanged {
        show: bool,
    },
    AdsDataCleared {
        /// ما نجا من المسح بالاستثناء الموثق.
        preserved_sponsored_enabled: bool,
        preserved_search_result_info_bar: bool,
    },
    Closed,
}

/// سبب منع أهلية إشعار إعلان محليًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationBlocked {
    /// انضمام Rewards غير مفعّل (`brave.rewards.enabled`
    /// في الأصل): إعلانات الإشعار تحتاجه مع إعداد
    /// الإشعارات معًا (`IsNotificationAdsEnabled`).
    RewardsNotOptedIn,
    NotificationsDisabled,
    SponsoredDisabled,
    InGracePeriod,
    HourlyCapReached,
    /// دولة locale على قائمة OFAC المترجمة
    /// (`IsSupportedRegion` في الأصل، موجة 15ج).
    UnsupportedRegion,
}

/// نتيجة ربط locale/بيئة Ads عند فتح البروفايل
/// (موجة 15ج): قرارات `ads_util`/`environment`/
/// `locale_util` المترجمة منفذة على حد محلي حقيقي،
/// والفعل الخادمي (كتالوج/تأكيد) بوابته خدمتنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdsEnvironmentOutcome {
    pub language_code: String,
    /// فارغ = locale بلا دولة؛ لا يُخترع بلد (لا
    /// fallback ‏US عندنا، خلاف `GetISOCountryCode`
    /// في الأصل — قرار محلي موثق في تقرير الموجة).
    pub country_code: String,
    pub staging_environment: bool,
    /// `None` = دولة مجهولة فالدعم مجهول، لا ادعاء.
    pub supported_region: Option<bool>,
    pub gate: AdsWave7Gate,
}

/// حد `ads_util` المحلي: لغة/دولة locale المضيف،
/// بيئة Rewards من سطر الأوامر، وpref الخادم التجريبي
/// (لا يُستشار إلا Android كما الأصل)، وOFAC من
/// `onyx-rust-l10n` المترجم في هذه الموجة.
struct LocalAdsBoundary {
    language_code: String,
    country_code: String,
    rewards_environment: Option<RewardsEnvironment>,
    use_staging_server_pref: bool,
}

impl LocaleBoundary for LocalAdsBoundary {
    fn current_language_code(&self) -> String {
        self.language_code.clone()
    }
    fn current_country_code(&self) -> String {
        self.country_code.clone()
    }
}

impl AdsUtilBoundary for LocalAdsBoundary {
    fn get_boolean(&self, _name: &str) -> bool {
        self.use_staging_server_pref
    }
    fn rewards_flags_environment(&self) -> Option<RewardsEnvironment> {
        self.rewards_environment
    }
    fn is_iso_country_code_ofac_sanctioned(&self, country_code: &str) -> bool {
        onyx_rust_l10n::is_iso_country_code_ofac_sanctioned(country_code)
    }
}

/// قرار أهلية إشعار في لحظة معينة؛ الأهلية لا تعني عرض
/// إعلان فعلي (لا كتالوج عندنا)، بل بوابة التفضيلات فقط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationEligibility {
    Eligible { remaining_this_hour: u32 },
    Blocked(NotificationBlocked),
}

/// لقطة حالة الخدمة كما يقرأها المضيف/الإعدادات.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileAdsSnapshot {
    /// انضمام Rewards كما سلّمه حد تسجيل الإعدادات
    /// (موجة 18ب)؛ افتراضيه مطفأ.
    pub rewards_opted_in: bool,
    pub notifications_enabled: bool,
    pub sponsored_enabled: bool,
    pub maximum_notification_ads_per_hour: u32,
    pub subdivision_targeting_allowed: bool,
    pub user_selected_subdivision: Option<String>,
    pub first_run_at_unix_secs: Option<u64>,
    pub grace_period_secs: u64,
    pub onboarding_notification_pending: bool,
    pub show_search_result_ad_clicked_info_bar: bool,
    pub enabled_for_last_profile: bool,
    pub ever_enabled_for_any_profile: bool,
    pub saved_ads: usize,
    pub marked_inappropriate: usize,
    /// ملفات الحالة المحلية بأسماء الجزيرة الحرفية.
    pub database_filename: &'static str,
    pub client_json_filename: &'static str,
    pub trace_event_category: &'static str,
    /// لا كتالوج/مُصدِر/OHTTP عندنا؛ دائمًا `false` حتى
    /// يقوم المقابل الخادمي، لا قيمة مخترعة.
    pub has_ads_server_counterpart: bool,
    /// لغة/دولة locale كما ربطها المضيف (موجة 15ج)؛
    /// الدولة فارغة = مجهولة.
    pub language_code: String,
    pub country_code: String,
    pub staging_environment: bool,
    pub supported_region: Option<bool>,
}

/// بوابة/نتيجة وحدات ads الخمس (wave7) في خدمة البروفايل:
/// القرار المحلي جاهز، والجلب/العرض الخادمي بلا مقابل عندنا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdsWave7Gate {
    /// صالح محليًا ومحفوظ، لكن لا كتالوج/مُصدِر عندنا
    /// لجلبه أو عرضه؛ لا وجهة Brave تُطلب.
    NeedsOwnService,
    /// إعلان غير صالح بقرار `IsValid` المترجم أو نوعه لا
    /// يطابق وحدته؛ يُرفض ولا يُحفظ.
    InvalidAd,
    /// سلسلة نوع محفوظة خارج جدول `ad_type`؛ تُرفض typed
    /// قبل بلوغ `NOTREACHED` الأصل في `to_mojom_ad_type`.
    InvalidAdTypeString,
    /// تقسيم خارج جدول US/CA المدعوم المترجم.
    UnsupportedSubdivision,
    /// طابور المهام المؤجلة أُوقف بالتفريغ؛ الإضافة بعده
    /// تُرفض typed بدل `CHECK` الأصل.
    QueueStopped,
    /// سلسلة نوع تأكيد محفوظة خارج جدول `confirmation_type`؛
    /// تُرفض typed قبل بلوغ `NOTREACHED` الأصل.
    InvalidConfirmationTypeString,
    /// شروط الاستهداف المحلية لم تتطابق كلها (أو فيها
    /// مشوّه)؛ لا أهلية محلية ولا عرض.
    ConditionsNotMatched,
    /// سقف تكرار حملة/مجموعة/إبداعي بلغ حدّه محليًا.
    FrequencyCapExceeded,
    ProfileClosed,
}

/// نتيجة تقييم شروط استهداف مرشح محليًا (موجة 10-B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConditionMatchersOutcome {
    pub matched: bool,
    pub gate: AdsWave7Gate,
}

/// نتيجة فحص سقوف تكرار مرشح إبداعي على أحداث البروفايل
/// المحلية (موجة 10-B).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrequencyCapOutcome {
    pub campaign_respected: bool,
    pub creative_set_respected: bool,
    pub creative_respected: bool,
    pub gate: AdsWave7Gate,
}

/// نتيجة مرشح إعلان إشعاري وصل من حد الربط المحلي.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationAdCandidateOutcome {
    pub accepted_locally: bool,
    pub ad_type_string: &'static str,
    pub pending_count: usize,
    pub eligibility: NotificationEligibility,
    pub gate: AdsWave7Gate,
}

/// نتيجة اختيار تقسيم فرعي من الجدول المدعوم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubdivisionSelectionOutcome {
    pub code: String,
    pub supported_name: Option<&'static str>,
    pub gate: AdsWave7Gate,
}

/// إعدادات Ads المسجلة بافتراضيات الأصل كما يسلّمها
/// حد المضيف عند فتح البروفايل (موجة 18ب): مصدرها
/// الواحد إعدادات البروفايل التي تكتبها صفحة
/// الإعدادات، لا حالة ثانية داخل الخدمة. انضمام
/// Rewards هنا لأنه بوابة إعلانات الإشعار في الأصل،
/// لا إعداد Ads نفسه.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredAdsSettings {
    pub rewards_opted_in: bool,
    pub notifications_enabled: bool,
    pub sponsored_enabled: bool,
    pub maximum_per_hour: u32,
    pub subdivision_allowed: bool,
    /// `None` = تلقائي (`AUTO` في تسجيل الأصل).
    pub user_selected_subdivision: Option<String>,
    pub show_onboarding_notification: bool,
    pub show_search_result_info_bar: bool,
}

/// خدمة إعلانات بروفايل واحد: حالة محلية وأحداث ونتائج
/// typed، بلا شبكة وبلا وجهات/مفاتيح Brave.
pub struct ProfileAds {
    config: ProfileAdsConfig,
    closed: bool,
    rewards_opted_in: bool,
    first_run_at: Option<u64>,
    notifications_enabled: bool,
    sponsored_enabled: bool,
    maximum_per_hour: u32,
    subdivision_allowed: bool,
    user_selected_subdivision: Option<String>,
    onboarding_pending: bool,
    show_search_result_info_bar: bool,
    enabled_for_last_profile: bool,
    ever_enabled_for_any_profile: bool,
    reacted: BTreeSet<String>,
    segment_reacted: BTreeSet<String>,
    saved: BTreeSet<String>,
    marked_inappropriate: BTreeSet<String>,
    /// أوقات إشعارات محلية عُدّت أهليتها فاستُعملت،
    /// لنافذة الساعة؛ لا محتوى إعلان يُحفظ.
    served_at: Vec<u64>,
    next_serve_at: Option<u64>,
    events: Vec<ProfileAdsEvent>,
    /// مرشحون إشعاريون صالحون محفوظون محليًا (wave7:
    /// ad_info/notification_ad_value_util)؛ لا يُعرضون بلا
    /// كتالوج مقابل.
    pending_notification_ads: Vec<NotificationAdInfo>,
    supported_subdivision_name: Option<&'static str>,
    /// مهام محلية مؤجلة لبدء الخدمة (wave7) تُفرَّغ مرة
    /// واحدة عبر `once_closure_task_queue` عند التفريغ؛
    /// تُحفظ عناوينها هنا لأن إغلاقات الطابور غير `Send`
    /// وخدمة البروفايل تعيش في حالة `Send` عند المضيف،
    /// فتُبنى الإغلاقات لحظة التفريغ بترتيب الإضافة نفسه.
    deferred_labels: Vec<String>,
    deferred_accepting: bool,
    deferred_log: Arc<Mutex<Vec<String>>>,
    deferred_queued: usize,
    /// أحداث إعلانات محلية مسجلة لسقوف التكرار (موجة
    /// 10-B)؛ لا تُرسل لأي خادم تأكيدات.
    ad_events: Vec<AdEventInfo>,
    /// لقطة قيم prefs المحلية التي سلّمها المضيف لمطابقة
    /// الشروط؛ الحلّ خارجها مجهول كما عقد الأصل.
    condition_pref_values: BTreeMap<String, String>,
    /// ربط locale/البيئة (موجة 15ج): آخر قرار
    /// `ads_util` منفذ عند فتح البروفايل.
    language_code: String,
    country_code: String,
    staging_environment: bool,
    supported_region: Option<bool>,
}

impl std::fmt::Debug for ProfileAds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileAds")
            .field("closed", &self.closed)
            .field("notifications_enabled", &self.notifications_enabled)
            .field(
                "pending_notification_ads",
                &self.pending_notification_ads.len(),
            )
            .field("deferred_queued", &self.deferred_queued)
            .finish_non_exhaustive()
    }
}

impl Default for ProfileAds {
    fn default() -> Self {
        Self::new(ProfileAdsConfig::default())
    }
}

impl ProfileAds {
    pub fn new(config: ProfileAdsConfig) -> Self {
        let onboarding_pending = config.show_onboarding_notification;
        Self {
            config,
            closed: false,
            rewards_opted_in: false,
            first_run_at: None,
            // مغلق افتراضيًا: التفعيل قرار مستخدم صريح.
            notifications_enabled: false,
            sponsored_enabled: false,
            maximum_per_hour: 1,
            subdivision_allowed: false,
            user_selected_subdivision: None,
            onboarding_pending,
            show_search_result_info_bar: true,
            enabled_for_last_profile: false,
            ever_enabled_for_any_profile: false,
            reacted: BTreeSet::new(),
            segment_reacted: BTreeSet::new(),
            saved: BTreeSet::new(),
            marked_inappropriate: BTreeSet::new(),
            served_at: Vec::new(),
            next_serve_at: None,
            events: Vec::new(),
            pending_notification_ads: Vec::new(),
            supported_subdivision_name: None,
            deferred_labels: Vec::new(),
            deferred_accepting: true,
            deferred_log: Arc::new(Mutex::new(Vec::new())),
            deferred_queued: 0,
            ad_events: Vec::new(),
            condition_pref_values: BTreeMap::new(),
            language_code: String::new(),
            country_code: String::new(),
            staging_environment: false,
            supported_region: None,
        }
    }

    /// ربط locale/بيئة Ads عند فتح البروفايل (موجة
    /// 15ج): ينفّذ `is_staging_environment` و
    /// `is_supported_region` المترجمتين على حد محلي
    /// (لغة/دولة المضيف، بيئة Rewards من سطر الأوامر،
    /// OFAC من l10n) ويحفظ القرار في حالة البروفايل
    /// فتقرأه الأهلية واللقطة والحفظ. دولة فارغة =
    /// دعم مجهول `None` لا ادعاء، ولا وجهة خادمية
    /// تُطلب في أي فرع.
    pub fn on_locale_environment(
        &mut self,
        language_code: &str,
        country_code: &str,
        rewards_environment: Option<RewardsEnvironment>,
        platform: AdsPlatform,
        official_build: bool,
        use_staging_server_pref: bool,
    ) -> AdsEnvironmentOutcome {
        let boundary = LocalAdsBoundary {
            language_code: if language_code.is_empty() {
                DEFAULT_LANGUAGE_CODE.to_string()
            } else {
                language_code.to_string()
            },
            country_code: country_code.to_string(),
            rewards_environment,
            use_staging_server_pref,
        };
        self.language_code = current_language_code(&boundary);
        self.country_code = current_country_code(&boundary);
        self.staging_environment = is_staging_environment(&boundary, platform, official_build);
        self.supported_region = if self.country_code.is_empty() {
            None
        } else {
            Some(is_supported_region(&boundary))
        };
        AdsEnvironmentOutcome {
            language_code: self.language_code.clone(),
            country_code: self.country_code.clone(),
            staging_environment: self.staging_environment,
            supported_region: self.supported_region,
            gate: AdsWave7Gate::NeedsOwnService,
        }
    }

    /// تطبيق إعدادات Ads المسجلة كما يقرأها المضيف من
    /// مصدر إعدادات البروفايل الواحد عند فتحه (موجة
    /// 18ب): هذه قيم prefs بافتراضيات تسجيل الأصل، لا
    /// أحداث مستخدم، فلا تُخترع موافقة لافتراضي
    /// المموّلة المفعّل أصلًا ولا يُبعث إشعار تهيئة
    /// أُخفي من قبل (قيمة `true` للتهيئة لا تعيد
    /// `onboarding_pending`، و`false` وحدها تخفيه).
    /// التحقق كله قبل أي تغيير: سقف خارج
    /// 1..=السقف المحلي أو رمز تقسيم مشوّه أو بروفايل
    /// مغلق = رفض بلا مساس بالحالة.
    pub fn apply_registered_settings(
        &mut self,
        settings: &RegisteredAdsSettings,
    ) -> Result<(), ProfileAdsError> {
        if self.closed {
            return Err(ProfileAdsError::ProfileClosed);
        }
        if settings.maximum_per_hour == 0
            || settings.maximum_per_hour > MAX_LOCAL_NOTIFICATION_ADS_PER_HOUR
        {
            return Err(ProfileAdsError::InvalidMaximumPerHour);
        }
        let subdivision = match &settings.user_selected_subdivision {
            Some(raw) => Some(
                validate_subdivision_code(raw).ok_or(ProfileAdsError::InvalidSubdivisionCode)?,
            ),
            None => None,
        };
        self.rewards_opted_in = settings.rewards_opted_in;
        self.notifications_enabled = settings.notifications_enabled;
        self.sponsored_enabled = settings.sponsored_enabled;
        self.maximum_per_hour = settings.maximum_per_hour;
        self.subdivision_allowed = settings.subdivision_allowed;
        self.user_selected_subdivision = if settings.subdivision_allowed {
            subdivision
        } else {
            None
        };
        if !settings.show_onboarding_notification {
            self.onboarding_pending = false;
        }
        self.show_search_result_info_bar = settings.show_search_result_info_bar;
        self.note_enabled_state();
        Ok(())
    }

    /// أسماء prefs الثلاثون بترتيب الجزيرة الحرفي.
    pub fn pref_names() -> [&'static str; 30] {
        [
            FIRST_RUN_AT,
            GRACE_PERIOD,
            DIAGNOSTIC_ID,
            NOTIFICATIONS_ENABLED,
            MAXIMUM_NOTIFICATION_ADS_PER_HOUR,
            SPONSORED_ENABLED,
            SHOULD_ALLOW_SUBDIVISION_TARGETING,
            SUBDIVISION_TARGETING_USER_SELECTED_SUBDIVISION,
            SUBDIVISION_TARGETING_AUTO_DETECTED_SUBDIVISION,
            CATALOG_ID,
            CATALOG_VERSION,
            CATALOG_PING,
            CATALOG_LAST_UPDATED,
            ORDER_EXTRACTION_PATTERNS_CONFIG,
            ISSUER_PING,
            ISSUERS,
            NOTIFICATION_ADS,
            SERVE_AD_AT,
            NEXT_PAYMENT_TOKEN_REDEMPTION_AT,
            AD_REACTIONS,
            SEGMENT_REACTIONS,
            SAVE_ADS,
            MARKED_AS_INAPPROPRIATE,
            BROWSER_VERSION_NUMBER,
            SHOULD_SHOW_ONBOARDING_NOTIFICATION,
            ENABLED_FOR_LAST_PROFILE,
            EVER_ENABLED_FOR_ANY_PROFILE,
            OBLIVIOUS_HTTP_KEY_CONFIG,
            OBLIVIOUS_HTTP_KEY_CONFIG_EXPIRES_AT,
            SHOULD_SHOW_SEARCH_RESULT_AD_CLICKED_INFO_BAR,
        ]
    }

    /// هل يمسح مسحُ بيانات الإعلانات هذا الـpref؟ قاعدة
    /// الأصل: بادئة `brave.brave_ads` تُمسح، و
    /// `SPONSORED_ENABLED` استثناء يُستعاد، وpref شريط
    /// نتيجة البحث خارج البادئة قصدًا فينجو.
    pub fn cleared_with_ads_data(name: &str) -> bool {
        name.starts_with("brave.brave_ads.") && name != SPONSORED_ENABLED
    }

    pub fn snapshot(&self) -> ProfileAdsSnapshot {
        ProfileAdsSnapshot {
            rewards_opted_in: self.rewards_opted_in,
            notifications_enabled: self.notifications_enabled,
            sponsored_enabled: self.sponsored_enabled,
            maximum_notification_ads_per_hour: self.maximum_per_hour,
            subdivision_targeting_allowed: self.subdivision_allowed,
            user_selected_subdivision: self.user_selected_subdivision.clone(),
            first_run_at_unix_secs: self.first_run_at,
            grace_period_secs: self.config.grace_period_secs,
            onboarding_notification_pending: self.onboarding_pending,
            show_search_result_ad_clicked_info_bar: self.show_search_result_info_bar,
            enabled_for_last_profile: self.enabled_for_last_profile,
            ever_enabled_for_any_profile: self.ever_enabled_for_any_profile,
            saved_ads: self.saved.len(),
            marked_inappropriate: self.marked_inappropriate.len(),
            database_filename: DATABASE_FILENAME,
            client_json_filename: CLIENT_JSON_FILENAME,
            trace_event_category: TRACE_EVENT_CATEGORY,
            has_ads_server_counterpart: false,
            language_code: self.language_code.clone(),
            country_code: self.country_code.clone(),
            staging_environment: self.staging_environment,
            supported_region: self.supported_region,
        }
    }

    /// لقطة prefs الثلاثين بقيمها المحلية الحالية وبترتيب
    /// الجزيرة؛ ما لا مقابل خادميًا له `Unset` صراحة.
    pub fn pref_entries(&self) -> Vec<AdsPrefEntry> {
        let values: [AdsPrefValue; 30] = [
            self.first_run_at
                .map_or(AdsPrefValue::Unset, AdsPrefValue::Int),
            AdsPrefValue::Int(self.config.grace_period_secs),
            // لا معرّف تشخيص يُولَّد ولا يُرسل محليًا.
            AdsPrefValue::Unset,
            AdsPrefValue::Bool(self.notifications_enabled),
            AdsPrefValue::Int(u64::from(self.maximum_per_hour)),
            AdsPrefValue::Bool(self.sponsored_enabled),
            AdsPrefValue::Bool(self.subdivision_allowed),
            self.user_selected_subdivision
                .clone()
                .map_or(AdsPrefValue::Unset, AdsPrefValue::Text),
            // لا كشف تلقائي للموقع عندنا.
            AdsPrefValue::Unset,
            AdsPrefValue::Unset,                // CATALOG_ID: لا كتالوج مقابل
            AdsPrefValue::Unset,                // CATALOG_VERSION
            AdsPrefValue::Unset,                // CATALOG_PING
            AdsPrefValue::Unset,                // CATALOG_LAST_UPDATED
            AdsPrefValue::Text(String::new()),  // ORDER_EXTRACTION_PATTERNS_CONFIG
            AdsPrefValue::Unset,                // ISSUER_PING: لا مُصدِر مقابل
            AdsPrefValue::TextList(Vec::new()), // ISSUERS
            AdsPrefValue::TextList(Vec::new()), // NOTIFICATION_ADS: لا محتوى محفوظ
            self.next_serve_at
                .map_or(AdsPrefValue::Unset, AdsPrefValue::Int),
            AdsPrefValue::Unset, // NEXT_PAYMENT_TOKEN_REDEMPTION_AT: لا دفعات
            AdsPrefValue::TextList(self.reacted.iter().cloned().collect()),
            AdsPrefValue::TextList(self.segment_reacted.iter().cloned().collect()),
            AdsPrefValue::TextList(self.saved.iter().cloned().collect()),
            AdsPrefValue::TextList(self.marked_inappropriate.iter().cloned().collect()),
            AdsPrefValue::Text(self.config.browser_version_number.clone()),
            AdsPrefValue::Bool(self.onboarding_pending),
            AdsPrefValue::Bool(self.enabled_for_last_profile),
            AdsPrefValue::Bool(self.ever_enabled_for_any_profile),
            AdsPrefValue::Unset, // OBLIVIOUS_HTTP_KEY_CONFIG: لا مفتاح Brave/غيره
            AdsPrefValue::Unset, // OBLIVIOUS_HTTP_KEY_CONFIG_EXPIRES_AT
            AdsPrefValue::Bool(self.show_search_result_info_bar),
        ];
        Self::pref_names()
            .into_iter()
            .zip(values)
            .map(|(name, value)| AdsPrefEntry {
                name,
                value,
                cleared_with_ads_data: Self::cleared_with_ads_data(name),
            })
            .collect()
    }

    /// بوابة أهلية إشعار في لحظة `now_unix_secs` بلا
    /// استهلاك؛ الاستهلاك بـ[`Self::record_notification_served`].
    pub fn notification_eligibility(&self, now_unix_secs: u64) -> NotificationEligibility {
        if self.supported_region == Some(false) {
            return NotificationEligibility::Blocked(NotificationBlocked::UnsupportedRegion);
        }
        if !self.notifications_enabled {
            return NotificationEligibility::Blocked(NotificationBlocked::NotificationsDisabled);
        }
        if !self.rewards_opted_in {
            return NotificationEligibility::Blocked(NotificationBlocked::RewardsNotOptedIn);
        }
        if !self.sponsored_enabled {
            return NotificationEligibility::Blocked(NotificationBlocked::SponsoredDisabled);
        }
        if let Some(first_run_at) = self.first_run_at {
            if now_unix_secs < first_run_at.saturating_add(self.config.grace_period_secs) {
                return NotificationEligibility::Blocked(NotificationBlocked::InGracePeriod);
            }
        }
        let used = self.served_in_last_hour(now_unix_secs);
        if used >= self.maximum_per_hour {
            return NotificationEligibility::Blocked(NotificationBlocked::HourlyCapReached);
        }
        NotificationEligibility::Eligible {
            remaining_this_hour: self.maximum_per_hour - used,
        }
    }

    /// تسجيل استهلاك أهلية إشعار واحد محليًا؛ يفشل
    /// مغلقًا إن لم يكن مؤهلًا، ويحدّث `SERVE_AD_AT`
    /// التالي تقديرًا محليًا (بعد ساعة من الآن).
    pub fn record_notification_served(
        &mut self,
        now_unix_secs: u64,
    ) -> Result<u32, NotificationBlocked> {
        match self.notification_eligibility(now_unix_secs) {
            NotificationEligibility::Blocked(reason) => Err(reason),
            NotificationEligibility::Eligible {
                remaining_this_hour,
            } => {
                self.served_at.push(now_unix_secs);
                self.next_serve_at = Some(now_unix_secs.saturating_add(3600));
                Ok(remaining_this_hour - 1)
            }
        }
    }

    fn served_in_last_hour(&self, now_unix_secs: u64) -> u32 {
        self.served_at
            .iter()
            .filter(|&&at| at <= now_unix_secs && now_unix_secs - at < 3600)
            .count() as u32
    }

    /// أحداث ناجحة منذ آخر سحب، بترتيب وصولها.
    pub fn drain_events(&mut self) -> Vec<ProfileAdsEvent> {
        std::mem::take(&mut self.events)
    }

    /// معالجة حدث بروفايل واحد؛ الناجح يُسجَّل في سجل
    /// الأحداث، والفاشل لا يغير حالة ولا يُسجَّل.
    pub fn handle_event(
        &mut self,
        event: ProfileAdsEvent,
    ) -> Result<ProfileAdsOutcome, ProfileAdsError> {
        // موجة 17ب: خدمة Ads في الأصل تُهدم مع البروفايل
        // وتُبنى من جديد عند فتحه؛ حاملنا واحد يعيش عبر
        // إغلاق/فتح المضيف، ففتح بروفايل جديد وحده يعيد
        // الخدمة، وبقية الأحداث بعد الإغلاق مرفوضة كما هي.
        if self.closed && !matches!(event, ProfileAdsEvent::ProfileOpened { .. }) {
            return Err(ProfileAdsError::ProfileClosed);
        }
        let outcome = match &event {
            ProfileAdsEvent::ProfileOpened { now_unix_secs } => {
                self.closed = false;
                let first_run = self.first_run_at.is_none();
                if first_run {
                    self.first_run_at = Some(*now_unix_secs);
                }
                ProfileAdsOutcome::Opened {
                    first_run,
                    onboarding_notification_pending: self.onboarding_pending,
                }
            }
            ProfileAdsEvent::SetNotificationsEnabled {
                enabled,
                explicit_consent,
            } => {
                if *enabled && !explicit_consent {
                    return Err(ProfileAdsError::ExplicitConsentRequired);
                }
                self.notifications_enabled = *enabled;
                self.note_enabled_state();
                ProfileAdsOutcome::NotificationsEnabledChanged { enabled: *enabled }
            }
            ProfileAdsEvent::SetSponsoredEnabled {
                enabled,
                explicit_consent,
            } => {
                if *enabled && !explicit_consent {
                    return Err(ProfileAdsError::ExplicitConsentRequired);
                }
                self.sponsored_enabled = *enabled;
                self.note_enabled_state();
                ProfileAdsOutcome::SponsoredEnabledChanged { enabled: *enabled }
            }
            ProfileAdsEvent::SetMaximumNotificationAdsPerHour { per_hour } => {
                if *per_hour == 0 || *per_hour > MAX_LOCAL_NOTIFICATION_ADS_PER_HOUR {
                    return Err(ProfileAdsError::InvalidMaximumPerHour);
                }
                self.maximum_per_hour = *per_hour;
                ProfileAdsOutcome::MaximumPerHourChanged {
                    per_hour: *per_hour,
                }
            }
            ProfileAdsEvent::SetSubdivisionTargeting {
                allowed,
                user_selected_code,
            } => {
                let code = match user_selected_code {
                    Some(raw) => Some(
                        validate_subdivision_code(raw)
                            .ok_or(ProfileAdsError::InvalidSubdivisionCode)?,
                    ),
                    None => None,
                };
                self.subdivision_allowed = *allowed;
                self.user_selected_subdivision = if *allowed { code.clone() } else { None };
                ProfileAdsOutcome::SubdivisionTargetingChanged {
                    allowed: *allowed,
                    user_selected_code: self.user_selected_subdivision.clone(),
                }
            }
            ProfileAdsEvent::RecordReaction { kind, id } => {
                let id = id.trim();
                if id.is_empty() {
                    return Err(ProfileAdsError::EmptyReactionId);
                }
                let set = match kind {
                    AdReactionKind::Reacted => &mut self.reacted,
                    AdReactionKind::SegmentReacted => &mut self.segment_reacted,
                    AdReactionKind::Saved => &mut self.saved,
                    AdReactionKind::MarkedInappropriate => &mut self.marked_inappropriate,
                };
                set.insert(id.to_string());
                ProfileAdsOutcome::ReactionRecorded {
                    kind: *kind,
                    total_for_kind: set.len(),
                }
            }
            ProfileAdsEvent::DismissOnboardingNotification => {
                self.onboarding_pending = false;
                ProfileAdsOutcome::OnboardingDismissed
            }
            ProfileAdsEvent::SetSearchResultAdClickedInfoBar { show } => {
                self.show_search_result_info_bar = *show;
                ProfileAdsOutcome::SearchResultAdClickedInfoBarChanged { show: *show }
            }
            ProfileAdsEvent::RequestCatalogRefresh => {
                return Err(ProfileAdsError::NoAdsServerCounterpart);
            }
            ProfileAdsEvent::ClearAdsData => {
                let preserved_sponsored_enabled = self.sponsored_enabled;
                let preserved_search_result_info_bar = self.show_search_result_info_bar;
                self.first_run_at = None;
                self.notifications_enabled = false;
                self.maximum_per_hour = 1;
                self.subdivision_allowed = false;
                self.user_selected_subdivision = None;
                self.onboarding_pending = self.config.show_onboarding_notification;
                self.enabled_for_last_profile = false;
                self.ever_enabled_for_any_profile = false;
                self.reacted.clear();
                self.segment_reacted.clear();
                self.saved.clear();
                self.marked_inappropriate.clear();
                self.served_at.clear();
                self.next_serve_at = None;
                self.pending_notification_ads.clear();
                self.supported_subdivision_name = None;
                self.ad_events.clear();
                self.condition_pref_values.clear();
                // الاستثناءان الموثقان ينجوان من المسح.
                self.sponsored_enabled = preserved_sponsored_enabled;
                self.show_search_result_info_bar = preserved_search_result_info_bar;
                ProfileAdsOutcome::AdsDataCleared {
                    preserved_sponsored_enabled,
                    preserved_search_result_info_bar,
                }
            }
            ProfileAdsEvent::ProfileClosed => {
                self.closed = true;
                ProfileAdsOutcome::Closed
            }
        };
        self.events.push(event);
        Ok(outcome)
    }

    fn note_enabled_state(&mut self) {
        let enabled = self.notifications_enabled || self.sponsored_enabled;
        self.enabled_for_last_profile = enabled;
        if enabled {
            self.ever_enabled_for_any_profile = true;
        }
    }
}

impl ProfileAds {
    /// سلسلة نوع محفوظة إلى `AdType` بجدول `ad_type`
    /// المترجم؛ خارج الجدول بوابة typed قبل `NOTREACHED`.
    pub fn ad_type_from_persisted(&self, value: &str) -> Result<AdType, AdsWave7Gate> {
        if ![
            UNDEFINED_TYPE,
            NOTIFICATION_AD_TYPE,
            NEW_TAB_PAGE_AD_TYPE,
            SEARCH_RESULT_AD_TYPE,
        ]
        .contains(&value)
        {
            return Err(AdsWave7Gate::InvalidAdTypeString);
        }
        Ok(to_mojom_ad_type(value))
    }

    /// حدث مرشح إعلان إشعاري من حد الربط المحلي (لا جلب
    /// خادمي هنا): صلاحية `ad_info` ونوعه وسلسلته المحفوظة
    /// وأهلية البروفايل تحسم الحفظ المحلي؛ العرض نفسه
    /// بوابته خدمتنا المقابلة.
    pub fn on_notification_ad_candidate(
        &mut self,
        ad: NotificationAdInfo,
        now_unix_secs: u64,
    ) -> NotificationAdCandidateOutcome {
        let eligibility = self.notification_eligibility(now_unix_secs);
        let ad_type_string = ad_type_to_string(ad.base.ad_type);
        let valid = ad.is_valid()
            && ad.base.ad_type == AdType::NotificationAd
            && self.ad_type_from_persisted(ad_type_string) == Ok(AdType::NotificationAd);
        if self.closed || !valid {
            return NotificationAdCandidateOutcome {
                accepted_locally: false,
                ad_type_string,
                pending_count: self.pending_notification_ads.len(),
                eligibility,
                gate: if self.closed {
                    AdsWave7Gate::ProfileClosed
                } else {
                    AdsWave7Gate::InvalidAd
                },
            };
        }
        self.pending_notification_ads.push(ad);
        NotificationAdCandidateOutcome {
            accepted_locally: true,
            ad_type_string,
            pending_count: self.pending_notification_ads.len(),
            eligibility,
            gate: AdsWave7Gate::NeedsOwnService,
        }
    }

    /// مرشح إعلان تبويب جديد/نتيجة بحث: صلاحية وحدته
    /// ونوعه فقط؛ لا حفظ ولا عرض بلا كتالوج مقابل.
    pub fn on_new_tab_ad_candidate(&self, ad: &NewTabPageAdInfo) -> AdsWave7Gate {
        self.classify_ad(&ad.base, AdType::NewTabPageAd, ad.is_valid())
    }
    pub fn on_search_result_ad_candidate(&self, ad: &SearchResultAdInfo) -> AdsWave7Gate {
        self.classify_ad(&ad.base, AdType::SearchResultAd, ad.is_valid())
    }
    fn classify_ad(&self, base: &AdInfo, expected: AdType, valid: bool) -> AdsWave7Gate {
        if self.closed {
            AdsWave7Gate::ProfileClosed
        } else if valid
            && base.ad_type == expected
            && self.ad_type_from_persisted(ad_type_to_string(base.ad_type)) == Ok(expected)
        {
            AdsWave7Gate::NeedsOwnService
        } else {
            AdsWave7Gate::InvalidAd
        }
    }

    /// تصدير المرشحين المحفوظين قواميسَ محفوظة بصيغة
    /// `notification_ad_value_util` (قائمة وقاموس مفرد).
    pub fn export_pending_notification_ads(&self) -> Vec<NotificationAdValue> {
        notification_ads_to_list(&self.pending_notification_ads)
    }
    pub fn export_first_pending_notification_ad(
        &self,
    ) -> Option<BTreeMap<String, NotificationAdValue>> {
        self.pending_notification_ads
            .first()
            .map(notification_ad_to_dict)
    }

    /// استعادة مرشحين من قائمة محفوظة عند فتح البروفايل:
    /// نوع خارج الجدول يُرفض كله typed قبل `NOTREACHED`،
    /// وغير الصالح بقرار `IsValid` يُسقط؛ تحليل الرابط حد
    /// مضيف محلي (http/https بمضيف غير فارغ) لا وجهة تُطلب.
    pub fn restore_pending_notification_ads(
        &mut self,
        list: &[NotificationAdValue],
    ) -> Result<usize, AdsWave7Gate> {
        if self.closed {
            return Err(AdsWave7Gate::ProfileClosed);
        }
        for value in list {
            if let NotificationAdValue::Dict(dict) = value {
                if let Some(NotificationAdValue::String(kind)) = dict.get("type") {
                    self.ad_type_from_persisted(kind)?;
                }
            }
        }
        let restored = notification_ads_from_list(list, parse_local_target_url)
            .into_iter()
            .filter(|ad| ad.is_valid() && ad.base.ad_type == AdType::NotificationAd)
            .collect::<Vec<_>>();
        // قاموس مفرد يمر بالمسار نفسه إثباتًا للتحويلين.
        if let Some(first) = restored.first() {
            let dict = notification_ad_to_dict(first);
            debug_assert_eq!(
                notification_ad_from_dict(&dict, parse_local_target_url),
                *first
            );
        }
        self.pending_notification_ads = restored;
        Ok(self.pending_notification_ads.len())
    }

    /// تقسيمات دولة من جدول `supported_subdivisions`
    /// المترجم (US/CA فقط)؛ غيرها فارغ صريح.
    pub fn supported_subdivisions_for(&self, country: &str) -> Vec<(&'static str, &'static str)> {
        get_supported_subdivisions()
            .iter()
            .find(|(code, _)| *code == country)
            .map(|(_, subdivisions)| subdivisions.to_vec())
            .unwrap_or_default()
    }

    /// اختيار المستخدم تقسيمًا: لا يُحفظ إلا إن كان في
    /// الجدول المدعوم، واسمه يرجع من الجدول نفسه.
    pub fn on_supported_subdivision_selected(&mut self, code: &str) -> SubdivisionSelectionOutcome {
        let normalized = code.trim().to_ascii_uppercase();
        let found = get_supported_subdivisions()
            .iter()
            .flat_map(|(_, subdivisions)| subdivisions.iter())
            .find(|(candidate, _)| *candidate == normalized)
            .map(|(_, name)| *name);
        match found {
            Some(name) if !self.closed => {
                self.user_selected_subdivision = Some(normalized.clone());
                self.supported_subdivision_name = Some(name);
                SubdivisionSelectionOutcome {
                    code: normalized,
                    supported_name: Some(name),
                    gate: AdsWave7Gate::NeedsOwnService,
                }
            }
            _ => SubdivisionSelectionOutcome {
                code: normalized,
                supported_name: None,
                gate: if self.closed {
                    AdsWave7Gate::ProfileClosed
                } else {
                    AdsWave7Gate::UnsupportedSubdivision
                },
            },
        }
    }
    pub fn supported_subdivision_name(&self) -> Option<&'static str> {
        self.supported_subdivision_name
    }

    /// مهمة محلية مؤجلة لبدء خدمة الإعلانات (فحص تهيئة/
    /// تفاعلات محفوظة)؛ بعد التفريغ تُرفض typed بدل
    /// `CHECK` الأصل في طابور المهام.
    pub fn queue_deferred_local_action(&mut self, label: &str) -> Result<usize, AdsWave7Gate> {
        if self.closed {
            return Err(AdsWave7Gate::ProfileClosed);
        }
        if !self.deferred_accepting {
            return Err(AdsWave7Gate::QueueStopped);
        }
        self.deferred_labels.push(label.to_string());
        self.deferred_queued += 1;
        Ok(self.deferred_queued)
    }

    /// تفريغ المهام المؤجلة مرة واحدة بترتيب الإضافة عند
    /// جاهزية الخدمة عبر `OnceClosureTaskQueue` المترجم:
    /// إغلاق لكل مهمة يدوّن تنفيذها، والتفريغ يوقف القبول
    /// قبل التنفيذ كما الأصل. يرجع ما نُفذ فعلًا بترتيبه.
    pub fn flush_deferred_local_actions(&mut self) -> Vec<String> {
        let mut queue = OnceClosureTaskQueue::new();
        for label in std::mem::take(&mut self.deferred_labels) {
            let log = Arc::clone(&self.deferred_log);
            queue.add(move || {
                if let Ok(mut log) = log.lock() {
                    log.push(label);
                }
            });
        }
        debug_assert!(queue.should_queue());
        queue.flush_and_stop_queueing();
        debug_assert!(queue.empty() && !queue.should_queue());
        self.deferred_accepting = false;
        self.deferred_log
            .lock()
            .map(|mut log| std::mem::take(&mut *log))
            .unwrap_or_default()
    }
    pub fn deferred_queue_accepting(&self) -> bool {
        self.deferred_accepting
    }

    /// سلسلة نوع تأكيد محفوظة إلى `ConfirmationType` بجدول
    /// `confirmation_type` المترجم؛ خارج الجدول بوابة typed
    /// قبل `NOTREACHED`.
    pub fn confirmation_type_from_persisted(
        &self,
        value: &str,
    ) -> Result<ConfirmationType, AdsWave7Gate> {
        if ![
            CONFIRMATION_UNDEFINED_TYPE,
            CLICKED_TYPE,
            DISMISSED_TYPE,
            VIEWED_IMPRESSION_TYPE,
            SERVED_IMPRESSION_TYPE,
            LANDED_TYPE,
            SAVED_AD_TYPE,
            MARK_AD_AS_INAPPROPRIATE_TYPE,
            LIKED_AD_TYPE,
            DISLIKED_AD_TYPE,
            CONVERSION_TYPE,
            INTERACTION_TYPE,
            MEDIA_PLAY_TYPE,
            MEDIA_25_TYPE,
            MEDIA_100_TYPE,
        ]
        .contains(&value)
        {
            return Err(AdsWave7Gate::InvalidConfirmationTypeString);
        }
        Ok(to_mojom_confirmation_type(value))
    }

    /// تسجيل حدث إعلان محلي (مشاهدة/نقر/…) لسقوف التكرار؛
    /// نوعه بسلسلته المحفوظة المترجمة، ولا يُرسل تأكيد
    /// لأي خادم. يرجع مجموع الأحداث المحلية.
    pub fn record_ad_event(
        &mut self,
        confirmation_type: &str,
        creative_instance_id: &str,
        creative_set_id: &str,
        campaign_id: &str,
        created_at_unix_micros: i64,
    ) -> Result<usize, AdsWave7Gate> {
        if self.closed {
            return Err(AdsWave7Gate::ProfileClosed);
        }
        let confirmation_type = self.confirmation_type_from_persisted(confirmation_type)?;
        self.ad_events.push(AdEventInfo {
            confirmation_type,
            creative_instance_id: creative_instance_id.to_string(),
            creative_set_id: creative_set_id.to_string(),
            campaign_id: campaign_id.to_string(),
            created_at_unix_micros: Some(created_at_unix_micros),
        });
        Ok(self.ad_events.len())
    }

    pub fn ad_events_len(&self) -> usize {
        self.ad_events.len()
    }

    /// موجة 11أ: حالة الإغلاق وسجل أوقات الإشعارات
    /// المحلية لخدمة `profile_ads_wave11a` في الـcrate
    /// نفسه؛ لا حالة جديدة هنا.
    pub(crate) fn wave11a_is_closed(&self) -> bool {
        self.closed
    }

    pub(crate) fn wave11a_served_history_secs(&self) -> &[u64] {
        &self.served_at
    }

    /// فحص سقوف تكرار مرشح إبداعي على أحداث البروفايل:
    /// كل سقف (قيد زمني بالميكروثانية أو `None` بلا قيد،
    /// وحدّ) بقرار `exclusion_rule_util` المترجم. احترام
    /// الكل أهلية محلية فقط؛ العرض بوابته خدمتنا.
    #[allow(clippy::too_many_arguments)]
    pub fn on_creative_candidate_caps(
        &self,
        creative: &CreativeAdInfo,
        confirmation_type: ConfirmationType,
        campaign_cap: (Option<i64>, usize),
        creative_set_cap: (Option<i64>, usize),
        creative_cap: (Option<i64>, usize),
        now_unix_micros: i64,
    ) -> FrequencyCapOutcome {
        let campaign_respected = does_respect_campaign_cap(
            creative,
            &self.ad_events,
            confirmation_type,
            campaign_cap.0,
            campaign_cap.1,
            now_unix_micros,
        );
        let creative_set_respected = does_respect_creative_set_cap(
            creative,
            &self.ad_events,
            confirmation_type,
            creative_set_cap.0,
            creative_set_cap.1,
            now_unix_micros,
        );
        let creative_respected = does_respect_creative_cap(
            creative,
            &self.ad_events,
            confirmation_type,
            creative_cap.0,
            creative_cap.1,
            now_unix_micros,
        );
        let gate = if self.closed {
            AdsWave7Gate::ProfileClosed
        } else if campaign_respected && creative_set_respected && creative_respected {
            AdsWave7Gate::NeedsOwnService
        } else {
            AdsWave7Gate::FrequencyCapExceeded
        };
        FrequencyCapOutcome {
            campaign_respected,
            creative_set_respected,
            creative_respected,
            gate,
        }
    }

    /// تحديث لقطة قيم prefs المحلية لمطابقة الشروط كما
    /// قرأها المضيف من بروفايله؛ لا قراءة prefs هنا ولا
    /// قيم افتراضية مخترعة.
    pub fn set_condition_pref_values(&mut self, values: BTreeMap<String, String>) {
        self.condition_pref_values = values;
    }

    /// تقييم شروط استهداف مرشح على لقطة prefs المحلية
    /// بقرار `condition_matcher` المترجم: الكل يطابق أهلية
    /// محلية بوابتها خدمتنا، وأي فشل/تشوّه رفض محلي.
    /// شروط regex بلا محرك RE2 عندنا لا تطابق أبدًا (حدّ
    /// مسجل في الوحدة) فتفشل مغلقة.
    pub fn on_condition_matchers_evaluated(
        &self,
        condition_matchers: &ConditionMatcherMap,
        now_unix_micros: i64,
    ) -> ConditionMatchersOutcome {
        if self.closed {
            return ConditionMatchersOutcome {
                matched: false,
                gate: AdsWave7Gate::ProfileClosed,
            };
        }
        let pref_value = |path: &str| self.condition_pref_values.get(path).cloned();
        let no_regex = |_: &str, _: &str| false;
        // شرط مفرد يمر بمسار التشخيص نفسه إثباتًا للتمييز
        // بين NoMatch وInvalid عند أول شرط.
        if let Some((pref_path, condition)) = condition_matchers.first() {
            let _ = match_condition(
                &pref_value,
                &no_regex,
                now_unix_micros,
                pref_path,
                condition,
                None,
            );
        }
        let matched = match_conditions(&pref_value, &no_regex, now_unix_micros, condition_matchers);
        ConditionMatchersOutcome {
            matched,
            gate: if matched {
                AdsWave7Gate::NeedsOwnService
            } else {
                AdsWave7Gate::ConditionsNotMatched
            },
        }
    }

    /// نتيجة شرط مفرد للتشخيص كما يعرضها ads-internals في
    /// الأصل: Match/NoMatch/Invalid بلا طيّ.
    pub fn diagnose_condition(
        &self,
        pref_path: &str,
        condition: &str,
        now_unix_micros: i64,
    ) -> ConditionMatchResult {
        let pref_value = |path: &str| self.condition_pref_values.get(path).cloned();
        match_condition(
            &pref_value,
            &|_: &str, _: &str| false,
            now_unix_micros,
            pref_path,
            condition,
            None,
        )
    }
}

/// حد تحليل `GURL` عند المضيف بقدر قرار الصحة المحلي:
/// http/https ومضيف غير فارغ بلا مسافات؛ لا طلب شبكة.
fn parse_local_target_url(spec: &str) -> TargetUrl {
    let host = spec
        .strip_prefix("https://")
        .or_else(|| spec.strip_prefix("http://"))
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .unwrap_or_default();
    if !host.is_empty() && !host.contains(char::is_whitespace) {
        TargetUrl::valid(spec)
    } else {
        TargetUrl::invalid(spec)
    }
}

/// كود تقسيم فرعي مختار يدويًا: بلد من حرفين كبيرين
/// واختياريًا `-` ثم 1..=3 أحرف/أرقام كبيرة (شكل
/// ISO 3166-2 العام)؛ يُطبَّع للحروف الكبيرة.
fn validate_subdivision_code(raw: &str) -> Option<String> {
    let code = raw.trim().to_ascii_uppercase();
    let (country, subdivision) = match code.split_once('-') {
        Some((country, subdivision)) => (country, Some(subdivision)),
        None => (code.as_str(), None),
    };
    if country.len() != 2 || !country.bytes().all(|b| b.is_ascii_uppercase()) {
        return None;
    }
    if let Some(subdivision) = subdivision {
        if subdivision.is_empty()
            || subdivision.len() > 3
            || !subdivision
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            return None;
        }
    }
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enable_both(service: &mut ProfileAds) {
        // موجة 18ب: أهلية الإشعار تشترط انضمام
        // Rewards كما الأصل.
        service.rewards_opted_in = true;
        service
            .handle_event(ProfileAdsEvent::SetNotificationsEnabled {
                enabled: true,
                explicit_consent: true,
            })
            .unwrap();
        service
            .handle_event(ProfileAdsEvent::SetSponsoredEnabled {
                enabled: true,
                explicit_consent: true,
            })
            .unwrap();
    }

    #[test]
    fn defaults_are_closed_and_local_only() {
        let mut service = ProfileAds::default();
        let snapshot = service.snapshot();
        assert!(!snapshot.notifications_enabled);
        assert!(!snapshot.sponsored_enabled);
        assert!(!snapshot.has_ads_server_counterpart);
        assert_eq!(snapshot.database_filename, "database.sqlite");
        assert_eq!(snapshot.client_json_filename, "client.json");
        assert_eq!(snapshot.trace_event_category, "brave.ads");
        assert_eq!(
            service.notification_eligibility(1_000),
            NotificationEligibility::Blocked(NotificationBlocked::NotificationsDisabled)
        );
        assert_eq!(
            service.handle_event(ProfileAdsEvent::RequestCatalogRefresh),
            Err(ProfileAdsError::NoAdsServerCounterpart)
        );
        // حدث فاشل لا يُسجَّل.
        assert!(service.drain_events().is_empty());
    }

    #[test]
    fn locale_environment_wiring_ofac_and_staging() {
        // موجة 15ج: ads_util/environment/locale_util
        // منفذة على حد محلي وOFAC من l10n.
        let mut service = ProfileAds::default();
        let outcome = service.on_locale_environment(
            "ar",
            "EG",
            Some(RewardsEnvironment::Staging),
            AdsPlatform::Other,
            true,
            false,
        );
        assert_eq!(outcome.language_code, "ar");
        assert_eq!(outcome.country_code, "EG");
        assert!(outcome.staging_environment);
        assert_eq!(outcome.supported_region, Some(true));
        assert_eq!(outcome.gate, AdsWave7Gate::NeedsOwnService);
        assert_eq!(service.snapshot().supported_region, Some(true));

        // دولة معاقبة: الأهلية محجوبة بالمنطقة قبل
        // أي تفضيل، ولو فُعّل كل شيء بموافقة.
        enable_both(&mut service);
        let outcome = service.on_locale_environment(
            "en",
            "CU",
            Some(RewardsEnvironment::Production),
            AdsPlatform::Other,
            true,
            false,
        );
        assert!(!outcome.staging_environment);
        assert_eq!(outcome.supported_region, Some(false));
        assert_eq!(
            service.notification_eligibility(1_000),
            NotificationEligibility::Blocked(NotificationBlocked::UnsupportedRegion)
        );

        // دولة مجهولة: حكم مجهول لا ادعاء دعم.
        let outcome = service.on_locale_environment("", "", None, AdsPlatform::Other, false, false);
        assert_eq!(outcome.language_code, "en");
        assert_eq!(outcome.supported_region, None);
        assert!(outcome.staging_environment);
    }

    #[test]
    fn enabling_requires_explicit_consent() {
        let mut service = ProfileAds::default();
        assert_eq!(
            service.handle_event(ProfileAdsEvent::SetNotificationsEnabled {
                enabled: true,
                explicit_consent: false,
            }),
            Err(ProfileAdsError::ExplicitConsentRequired)
        );
        assert_eq!(
            service.handle_event(ProfileAdsEvent::SetSponsoredEnabled {
                enabled: true,
                explicit_consent: false,
            }),
            Err(ProfileAdsError::ExplicitConsentRequired)
        );
        assert!(!service.snapshot().notifications_enabled);
        assert!(!service.snapshot().ever_enabled_for_any_profile);
    }

    #[test]
    fn eligibility_respects_grace_period_and_hourly_cap() {
        let mut service = ProfileAds::new(ProfileAdsConfig {
            grace_period_secs: 600,
            ..Default::default()
        });
        service
            .handle_event(ProfileAdsEvent::ProfileOpened {
                now_unix_secs: 1_000,
            })
            .unwrap();
        enable_both(&mut service);
        assert_eq!(
            service.notification_eligibility(1_300),
            NotificationEligibility::Blocked(NotificationBlocked::InGracePeriod)
        );
        service
            .handle_event(ProfileAdsEvent::SetMaximumNotificationAdsPerHour { per_hour: 2 })
            .unwrap();
        assert_eq!(service.record_notification_served(1_600), Ok(1));
        assert_eq!(service.record_notification_served(1_700), Ok(0));
        assert_eq!(
            service.record_notification_served(1_800),
            Err(NotificationBlocked::HourlyCapReached)
        );
        // بعد ساعة من أول استهلاك تعود أهلية واحدة.
        assert_eq!(
            service.notification_eligibility(1_600 + 3600),
            NotificationEligibility::Eligible {
                remaining_this_hour: 1
            }
        );
        assert_eq!(
            service.handle_event(ProfileAdsEvent::SetMaximumNotificationAdsPerHour {
                per_hour: MAX_LOCAL_NOTIFICATION_ADS_PER_HOUR + 1,
            }),
            Err(ProfileAdsError::InvalidMaximumPerHour)
        );
    }

    #[test]
    fn pref_entries_cover_all_thirty_in_order_with_clear_rules() {
        let service = ProfileAds::default();
        let entries = service.pref_entries();
        assert_eq!(entries.len(), 30);
        assert_eq!(entries[0].name, "brave.brave_ads.first_run_at");
        assert_eq!(
            entries[29].name,
            "brave.search.search_result_ad.should_show_clicked_infobar"
        );
        let sponsored = entries
            .iter()
            .find(|entry| entry.name == SPONSORED_ENABLED)
            .unwrap();
        assert!(!sponsored.cleared_with_ads_data);
        assert!(!entries[29].cleared_with_ads_data);
        assert_eq!(
            entries.iter().filter(|e| e.cleared_with_ads_data).count(),
            28
        );
        // لا كتالوج/OHTTP مخترع.
        for name in [CATALOG_ID, OBLIVIOUS_HTTP_KEY_CONFIG, DIAGNOSTIC_ID] {
            let entry = entries.iter().find(|e| e.name == name).unwrap();
            assert_eq!(entry.value, AdsPrefValue::Unset, "{name}");
        }
    }

    #[test]
    fn clear_preserves_documented_exceptions_only() {
        let mut service = ProfileAds::default();
        enable_both(&mut service);
        service
            .handle_event(ProfileAdsEvent::SetSearchResultAdClickedInfoBar { show: false })
            .unwrap();
        service
            .handle_event(ProfileAdsEvent::RecordReaction {
                kind: AdReactionKind::Saved,
                id: "ad-1".into(),
            })
            .unwrap();
        let outcome = service.handle_event(ProfileAdsEvent::ClearAdsData).unwrap();
        assert_eq!(
            outcome,
            ProfileAdsOutcome::AdsDataCleared {
                preserved_sponsored_enabled: true,
                preserved_search_result_info_bar: false,
            }
        );
        let snapshot = service.snapshot();
        assert!(snapshot.sponsored_enabled);
        assert!(!snapshot.show_search_result_ad_clicked_info_bar);
        assert!(!snapshot.notifications_enabled);
        assert_eq!(snapshot.saved_ads, 0);
    }

    #[test]
    fn subdivision_and_reaction_validation() {
        let mut service = ProfileAds::default();
        let outcome = service
            .handle_event(ProfileAdsEvent::SetSubdivisionTargeting {
                allowed: true,
                user_selected_code: Some("eg-c".into()),
            })
            .unwrap();
        assert_eq!(
            outcome,
            ProfileAdsOutcome::SubdivisionTargetingChanged {
                allowed: true,
                user_selected_code: Some("EG-C".into()),
            }
        );
        assert_eq!(
            service.handle_event(ProfileAdsEvent::SetSubdivisionTargeting {
                allowed: true,
                user_selected_code: Some("Egypt".into()),
            }),
            Err(ProfileAdsError::InvalidSubdivisionCode)
        );
        assert_eq!(
            service.handle_event(ProfileAdsEvent::RecordReaction {
                kind: AdReactionKind::Saved,
                id: "  ".into(),
            }),
            Err(ProfileAdsError::EmptyReactionId)
        );
    }

    #[test]
    fn wave7_ads_units_have_profile_consumer() {
        let mut service = ProfileAds::default();
        enable_both(&mut service);
        let ad = NotificationAdInfo {
            base: AdInfo {
                ad_type: AdType::NotificationAd,
                placement_id: "p".into(),
                creative_instance_id: "ci".into(),
                creative_set_id: "cs".into(),
                campaign_id: "c".into(),
                advertiser_id: "a".into(),
                segment: "untargeted".into(),
                target_url: TargetUrl::valid("https://example.com/"),
            },
            title: "t".into(),
            body: "b".into(),
        };
        let outcome = service.on_notification_ad_candidate(ad.clone(), 1_000);
        assert!(outcome.accepted_locally);
        assert_eq!(outcome.ad_type_string, "ad_notification");
        assert_eq!(outcome.gate, AdsWave7Gate::NeedsOwnService);
        assert_eq!(service.export_pending_notification_ads().len(), 1);
        assert!(service.export_first_pending_notification_ad().is_some());
        // استعادة من الصيغة المحفوظة، ونوع مجهول مرفوض typed.
        let exported = service.export_pending_notification_ads();
        let mut restored = ProfileAds::default();
        assert_eq!(restored.restore_pending_notification_ads(&exported), Ok(1));
        let bad = vec![NotificationAdValue::Dict(BTreeMap::from([(
            "type".to_string(),
            NotificationAdValue::String("banner".into()),
        )]))];
        assert_eq!(
            restored.restore_pending_notification_ads(&bad),
            Err(AdsWave7Gate::InvalidAdTypeString)
        );
        assert_eq!(
            service.ad_type_from_persisted("banner"),
            Err(AdsWave7Gate::InvalidAdTypeString)
        );
        // إعلان غير صالح لا يُحفظ.
        let invalid = service.on_notification_ad_candidate(NotificationAdInfo::default(), 1_000);
        assert!(!invalid.accepted_locally && invalid.gate == AdsWave7Gate::InvalidAd);
        // وحدتا التبويب الجديد/نتيجة البحث.
        let mut base = ad.base.clone();
        base.ad_type = AdType::NewTabPageAd;
        assert_eq!(
            service.on_new_tab_ad_candidate(&NewTabPageAdInfo {
                base: base.clone(),
                company_name: "co".into(),
                alt: "alt".into(),
            }),
            AdsWave7Gate::NeedsOwnService
        );
        base.ad_type = AdType::SearchResultAd;
        assert_eq!(
            service.on_search_result_ad_candidate(&SearchResultAdInfo {
                base,
                headline_text: "h".into(),
                description: "d".into(),
            }),
            AdsWave7Gate::NeedsOwnService
        );
        // تقسيمات مدعومة US/CA فقط.
        assert_eq!(service.supported_subdivisions_for("US").len(), 50);
        assert!(service.supported_subdivisions_for("EG").is_empty());
        let selected = service.on_supported_subdivision_selected("us-ny");
        assert_eq!(selected.supported_name, Some("New York"));
        assert_eq!(service.supported_subdivision_name(), Some("New York"));
        assert_eq!(
            service.on_supported_subdivision_selected("EG-C").gate,
            AdsWave7Gate::UnsupportedSubdivision
        );
        // طابور مؤجل: FIFO مرة واحدة ثم رفض typed.
        assert_eq!(service.queue_deferred_local_action("first"), Ok(1));
        assert_eq!(service.queue_deferred_local_action("second"), Ok(2));
        assert_eq!(
            service.flush_deferred_local_actions(),
            vec!["first", "second"]
        );
        assert!(!service.deferred_queue_accepting());
        assert_eq!(
            service.queue_deferred_local_action("late"),
            Err(AdsWave7Gate::QueueStopped)
        );
    }

    #[test]
    fn wave10_ads_units_have_profile_consumer() {
        use crate::profile_store::PersistedProfileService;
        let mut service = ProfileAds::default();
        // نوع تأكيد محفوظ: صالح ومجهول typed.
        assert_eq!(
            service.confirmation_type_from_persisted("view"),
            Ok(ConfirmationType::ViewedImpression)
        );
        assert_eq!(
            service.confirmation_type_from_persisted("hover"),
            Err(AdsWave7Gate::InvalidConfirmationTypeString)
        );
        // حدثان مشاهدة لنفس الحملة داخل ساعة.
        let now = 10_000_000_000i64;
        assert_eq!(
            service.record_ad_event("view", "ci", "cs", "c", now - 1_000_000),
            Ok(1)
        );
        assert_eq!(
            service.record_ad_event("view", "ci2", "cs", "c", now - 2_000_000),
            Ok(2)
        );
        assert_eq!(
            service.record_ad_event("hover", "ci", "cs", "c", now),
            Err(AdsWave7Gate::InvalidConfirmationTypeString)
        );
        let creative = CreativeAdInfo {
            creative_instance_id: "ci".into(),
            creative_set_id: "cs".into(),
            campaign_id: "c".into(),
        };
        // سقف حملة 2 بلغ حدّه، وإبداعي 2 لم يبلغه.
        let caps = service.on_creative_candidate_caps(
            &creative,
            ConfirmationType::ViewedImpression,
            (Some(3_600_000_000), 2),
            (Some(3_600_000_000), 3),
            (None, 2),
            now,
        );
        assert!(!caps.campaign_respected && caps.creative_set_respected && caps.creative_respected);
        assert_eq!(caps.gate, AdsWave7Gate::FrequencyCapExceeded);
        let caps = service.on_creative_candidate_caps(
            &creative,
            ConfirmationType::ViewedImpression,
            (Some(3_600_000_000), 3),
            (Some(3_600_000_000), 3),
            (None, 2),
            now,
        );
        assert_eq!(caps.gate, AdsWave7Gate::NeedsOwnService);

        // شروط استهداف على لقطة prefs محلية.
        service.set_condition_pref_values(BTreeMap::from([
            ("foo.bar".to_string(), "7".to_string()),
            ("lang".to_string(), "de".to_string()),
        ]));
        let matched = service.on_condition_matchers_evaluated(
            &vec![
                ("foo.bar".to_string(), "[R>]:3".to_string()),
                ("lang".to_string(), "de".to_string()),
                ("[!]:missing".to_string(), String::new()),
            ],
            now,
        );
        assert!(matched.matched && matched.gate == AdsWave7Gate::NeedsOwnService);
        let unmatched = service.on_condition_matchers_evaluated(
            &vec![("foo.bar".to_string(), "[R>]:30".to_string())],
            now,
        );
        assert!(!unmatched.matched && unmatched.gate == AdsWave7Gate::ConditionsNotMatched);
        assert_eq!(
            service.diagnose_condition("foo.bar", "[T>=]:2", now),
            ConditionMatchResult::Invalid
        );

        // الأحداث تعيش في الحفظ الدائم وتعود، والمسح يزيلها.
        let exported = service.export_persisted_state();
        let mut restored = ProfileAds::default();
        restored.import_persisted_state(&exported);
        assert_eq!(restored.ad_events_len(), 2);
        service.handle_event(ProfileAdsEvent::ClearAdsData).unwrap();
        assert_eq!(service.ad_events_len(), 0);
    }

    #[test]
    fn wave18_registered_settings_single_source() {
        // موجة 18ب: إعدادات صفحة الإعدادات (بافتراضيات
        // تسجيل الأصل) هي مصدر حالة الخدمة عند فتح
        // البروفايل، لا حالة ثانية منفصلة.
        let mut service = ProfileAds::default();
        service
            .handle_event(ProfileAdsEvent::DismissOnboardingNotification)
            .unwrap();
        let settings = RegisteredAdsSettings {
            rewards_opted_in: false,
            notifications_enabled: true,
            sponsored_enabled: true,
            maximum_per_hour: 3,
            subdivision_allowed: true,
            user_selected_subdivision: Some("EG-C".into()),
            show_onboarding_notification: true,
            show_search_result_info_bar: false,
        };
        service.apply_registered_settings(&settings).unwrap();
        let snap = service.snapshot();
        assert!(snap.notifications_enabled && snap.sponsored_enabled);
        assert_eq!(snap.maximum_notification_ads_per_hour, 3);
        assert_eq!(snap.user_selected_subdivision.as_deref(), Some("EG-C"));
        assert!(!snap.show_search_result_ad_clicked_info_bar);
        // تهيئة أُخفيت لا تُبعث بقيمة pref المفعّلة.
        assert!(!snap.onboarding_notification_pending);
        // بلا انضمام Rewards لا أهلية إشعار كما الأصل.
        assert_eq!(
            service.notification_eligibility(1_000),
            NotificationEligibility::Blocked(NotificationBlocked::RewardsNotOptedIn)
        );
        let joined = RegisteredAdsSettings {
            rewards_opted_in: true,
            ..settings.clone()
        };
        service.apply_registered_settings(&joined).unwrap();
        assert_eq!(
            service.notification_eligibility(1_000),
            NotificationEligibility::Eligible {
                remaining_this_hour: 3
            }
        );
        // رفض مشوّه بلا مساس بالحالة القائمة.
        let bad = RegisteredAdsSettings {
            maximum_per_hour: MAX_LOCAL_NOTIFICATION_ADS_PER_HOUR + 1,
            ..joined.clone()
        };
        assert_eq!(
            service.apply_registered_settings(&bad),
            Err(ProfileAdsError::InvalidMaximumPerHour)
        );
        assert_eq!(service.snapshot().maximum_notification_ads_per_hour, 3);
        // الانضمام يعيش في الحفظ الدائم ويعود.
        let exported = service.export_persisted_state();
        let mut restored = ProfileAds::default();
        restored.import_persisted_state(&exported);
        assert!(restored.snapshot().rewards_opted_in);
    }

    #[test]
    fn closed_profile_rejects_events() {
        let mut service = ProfileAds::default();
        assert_eq!(
            service.handle_event(ProfileAdsEvent::ProfileClosed),
            Ok(ProfileAdsOutcome::Closed)
        );
        assert_eq!(
            service.handle_event(ProfileAdsEvent::DismissOnboardingNotification),
            Err(ProfileAdsError::ProfileClosed)
        );
        assert_eq!(service.drain_events().len(), 1);
    }

    #[test]
    fn wave17_reopened_profile_revives_ads_service() {
        // موجة 17ب: إغلاق ثم فتح بروفايل جديد في
        // العملية نفسها يعيد الخدمة كما بناء الأصل
        // من جديد؛ أحداث ما بينهما مرفوضة.
        let mut service = ProfileAds::default();
        assert!(service
            .handle_event(ProfileAdsEvent::ProfileOpened {
                now_unix_secs: 1_700_000_000
            })
            .is_ok());
        assert_eq!(
            service.handle_event(ProfileAdsEvent::ProfileClosed),
            Ok(ProfileAdsOutcome::Closed)
        );
        assert_eq!(
            service.handle_event(ProfileAdsEvent::DismissOnboardingNotification),
            Err(ProfileAdsError::ProfileClosed)
        );
        let reopened = service.handle_event(ProfileAdsEvent::ProfileOpened {
            now_unix_secs: 1_700_000_100,
        });
        assert!(matches!(
            reopened,
            Ok(ProfileAdsOutcome::Opened {
                first_run: false,
                ..
            })
        ));
        assert!(service
            .handle_event(ProfileAdsEvent::DismissOnboardingNotification)
            .is_ok());
    }
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

fn notification_ad_value_to_json(value: &NotificationAdValue) -> serde_json::Value {
    match value {
        NotificationAdValue::String(text) => serde_json::Value::String(text.clone()),
        NotificationAdValue::Dict(dict) => serde_json::Value::Object(
            dict.iter()
                .map(|(key, value)| (key.clone(), notification_ad_value_to_json(value)))
                .collect(),
        ),
        NotificationAdValue::List(items) => {
            serde_json::Value::Array(items.iter().map(notification_ad_value_to_json).collect())
        }
        NotificationAdValue::NonString => serde_json::Value::Null,
    }
}

fn notification_ad_value_from_json(value: &serde_json::Value) -> NotificationAdValue {
    match value {
        serde_json::Value::String(text) => NotificationAdValue::String(text.clone()),
        serde_json::Value::Object(map) => NotificationAdValue::Dict(
            map.iter()
                .map(|(key, value)| (key.clone(), notification_ad_value_from_json(value)))
                .collect(),
        ),
        serde_json::Value::Array(items) => {
            NotificationAdValue::List(items.iter().map(notification_ad_value_from_json).collect())
        }
        _ => NotificationAdValue::NonString,
    }
}

impl crate::profile_store::PersistedProfileService for ProfileAds {
    const SECTION: &'static str = "ads";

    fn export_persisted_state(&self) -> serde_json::Value {
        // تفضيلات وتفاعلات ومرشحو إشعار بصيغتهم المحفوظة
        // المترجمة؛ الأحداث وطابور المهام المؤجلة حالة
        // جلسة، ولا معرّف تشخيص/كتالوج عندنا أصلًا.
        serde_json::json!({
            "first_run_at": self.first_run_at,
            "rewards_opted_in": self.rewards_opted_in,
            "notifications_enabled": self.notifications_enabled,
            "sponsored_enabled": self.sponsored_enabled,
            "maximum_per_hour": self.maximum_per_hour,
            "subdivision_allowed": self.subdivision_allowed,
            "user_selected_subdivision": self.user_selected_subdivision,
            "onboarding_pending": self.onboarding_pending,
            "show_search_result_info_bar": self.show_search_result_info_bar,
            "enabled_for_last_profile": self.enabled_for_last_profile,
            "ever_enabled_for_any_profile": self.ever_enabled_for_any_profile,
            "reacted": self.reacted.iter().collect::<Vec<_>>(),
            "segment_reacted": self.segment_reacted.iter().collect::<Vec<_>>(),
            "saved": self.saved.iter().collect::<Vec<_>>(),
            "marked_inappropriate":
                self.marked_inappropriate.iter().collect::<Vec<_>>(),
            "served_at": self.served_at,
            "next_serve_at": self.next_serve_at,
            "ad_events": self.ad_events.iter().map(|event| serde_json::json!({
                "confirmation_type": confirmation_type_to_string(event.confirmation_type),
                "creative_instance_id": event.creative_instance_id,
                "creative_set_id": event.creative_set_id,
                "campaign_id": event.campaign_id,
                "created_at_unix_micros": event.created_at_unix_micros,
            })).collect::<Vec<_>>(),
            "pending_notification_ads": self
                .export_pending_notification_ads()
                .iter()
                .map(notification_ad_value_to_json)
                .collect::<Vec<_>>(),
            "language_code": self.language_code,
            "country_code": self.country_code,
            "staging_environment": self.staging_environment,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{
            state_array, state_bool, state_str, state_string_list, state_u64, state_u64_list,
        };
        let mut applied = 0;
        if state.get("first_run_at").is_some() {
            self.first_run_at = state_u64(state, "first_run_at");
            applied += 1;
        }
        for (key, slot) in [
            ("rewards_opted_in", &mut self.rewards_opted_in),
            ("notifications_enabled", &mut self.notifications_enabled),
            ("sponsored_enabled", &mut self.sponsored_enabled),
            ("subdivision_allowed", &mut self.subdivision_allowed),
            ("onboarding_pending", &mut self.onboarding_pending),
            (
                "show_search_result_info_bar",
                &mut self.show_search_result_info_bar,
            ),
            (
                "enabled_for_last_profile",
                &mut self.enabled_for_last_profile,
            ),
            (
                "ever_enabled_for_any_profile",
                &mut self.ever_enabled_for_any_profile,
            ),
        ] {
            if let Some(value) = state_bool(state, key) {
                *slot = value;
                applied += 1;
            }
        }
        if let Some(per_hour) = state_u64(state, "maximum_per_hour") {
            if let Ok(per_hour) = u32::try_from(per_hour) {
                self.maximum_per_hour = per_hour;
                applied += 1;
            }
        }
        if state.get("user_selected_subdivision").is_some() {
            // إعادة تحقق عبر جدول التقسيمات المدعومة:
            // قيمة غريبة لا تُزرع.
            self.user_selected_subdivision = None;
            self.supported_subdivision_name = None;
            if let Some(code) = state_str(state, "user_selected_subdivision") {
                let code = code.to_string();
                self.on_supported_subdivision_selected(&code);
            }
            applied += 1;
        }
        for (key, slot) in [
            ("reacted", &mut self.reacted),
            ("segment_reacted", &mut self.segment_reacted),
            ("saved", &mut self.saved),
            ("marked_inappropriate", &mut self.marked_inappropriate),
        ] {
            if let Some(values) = state_string_list(state, key, 100_000) {
                *slot = values.into_iter().collect();
                applied += 1;
            }
        }
        if let Some(served) = state_u64_list(state, "served_at", 100_000) {
            self.served_at = served;
            applied += 1;
        }
        if state.get("next_serve_at").is_some() {
            self.next_serve_at = state_u64(state, "next_serve_at");
            applied += 1;
        }
        if let Some(events) = state_array(state, "ad_events") {
            // أحداث محلية بسلسلة نوعها المحفوظة؛ الغريب
            // يُسقط ولا يُزرع، وبلا وقت إنشاء يُسقط لأن
            // سقوف التكرار تشترطه CHECK في الأصل.
            self.ad_events = events
                .iter()
                .take(100_000)
                .filter_map(|event| {
                    let confirmation_type = self
                        .confirmation_type_from_persisted(event.get("confirmation_type")?.as_str()?)
                        .ok()?;
                    Some(AdEventInfo {
                        confirmation_type,
                        creative_instance_id: event
                            .get("creative_instance_id")?
                            .as_str()?
                            .to_string(),
                        creative_set_id: event.get("creative_set_id")?.as_str()?.to_string(),
                        campaign_id: event.get("campaign_id")?.as_str()?.to_string(),
                        created_at_unix_micros: Some(
                            event.get("created_at_unix_micros")?.as_i64()?,
                        ),
                    })
                })
                .collect();
            applied += 1;
        }
        if let Some(pending) = state_array(state, "pending_notification_ads") {
            let list: Vec<NotificationAdValue> = pending
                .iter()
                .take(4096)
                .map(notification_ad_value_from_json)
                .collect();
            // مسار الاستعادة المترجم نفسه يتحقق ويرفض
            // الأنواع الغريبة؛ الفشل يترك القائمة كما هي.
            if self.restore_pending_notification_ads(&list).is_ok() {
                applied += 1;
            }
        }
        if let Some(language) = state_str(state, "language_code") {
            if language.len() <= 35 {
                self.language_code = language.to_string();
                applied += 1;
            }
        }
        if let Some(country) = state_str(state, "country_code") {
            if country.len() <= 3 {
                self.country_code = country.to_ascii_uppercase();
                // الدعم يُعاد حسابه من قائمة OFAC
                // المترجمة، لا يُزرع من الملف.
                self.supported_region = if self.country_code.is_empty() {
                    None
                } else {
                    Some(!onyx_rust_l10n::is_iso_country_code_ofac_sanctioned(
                        &self.country_code,
                    ))
                };
                applied += 1;
            }
        }
        if let Some(staging) = state_bool(state, "staging_environment") {
            self.staging_environment = staging;
            applied += 1;
        }
        applied
    }
}
