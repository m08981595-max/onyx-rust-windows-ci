//! TEAM7-LINK — ربط الكريتات الجوهرية الثمانية عشر التي
//! كانت خارج shell (LINK-01 في `docs/TEAM6-REV-LINK-AR.md`،
//! وباقية في `docs/TEAM6-FINAL-VERIFY-AR.md`).
//!
//! كل كريت هنا له مستدعٍ تشغيلي حقيقي: دالة على
//! [`LinkedCrates`] تأخذ مدخلات حدث متصفح فعلي (بدء،
//! تنقّل، تبويب جديد، إعداد موقع، طلب خدمة...)، تستدعي
//! قرار الكريت المترجم، تحدّث حالة محفوظة، وترجع نتيجة
//! مكتوبة النوع يطبّقها المنادي. ليست إعادة تصدير
//! `pub use` ولا كود اختبار؛ الاختبارات أسفل الملف تتحقق
//! من المستدعين أنفسهم لا من الكريتات مباشرة.
//!
//! حدود صريحة (SPEC بندا 24/25):
//! - الخدمات الخادمية (account/ads/rewards/talk/
//!   email-aliases وبحث Brave وWeb Discovery) شكلها
//!   واستعمالها وقدراتها كما Brave، لكن بخدماتنا المقابلة
//!   حيث الخدمة خادمية؛ لا نقاط Brave ولا مفاتيحها ولا
//!   وجهاتها تُستعمل هنا أبدًا. حتى يقوم مقابلنا، أي فعل
//!   خدمي يرجع [`ServiceGate::NeedsOwnService`] صراحة،
//!   لا نجاحًا كاذبًا ولا اتصالًا بـBrave.
//! - ما يحتاج مضيف CEF/صفحة داخلية ليصل للمستخدم فعلًا
//!   موثق عيبًا مرقمًا في `docs/TEAM7-LINK-AR.md`؛ نطاق
//!   هذا الفريق لا يلمس `cef-host` ولا صفحات الأسرار/
//!   الخدمات، فالخطاف الأخير عند مالكيهما.

use crate::boundary_core::BoundaryCore;
use crate::profile_account::{
    AccountServiceGate, AccountSettingsOutcome, AccountStartupOutcome, AccountStateOutcome,
    ProfileAccount, SkuProduct, SkusSdkOutcome,
};
use crate::profile_ads::{
    AdsWave7Gate, NotificationAdCandidateOutcome, ProfileAds, ProfileAdsEvent, ProfileAdsOutcome,
    SubdivisionSelectionOutcome,
};
use crate::profile_browser_data::{ProfileBrowserData, ProfileInitOutcome};
use crate::profile_containers::{
    CommandLineTabsOutcome, NewTabOutcome, ProfileContainers, ProfileContainersError,
};
use crate::profile_content_settings::{NavigationOutcome, ProfileContentSettings};
use crate::profile_email_aliases::{EmailAliasesOutcome, ProfileEmailAliases};
use crate::profile_extensions::{DefaultComponentExtensionsOutcome, ProfileExtensions};
use crate::profile_history_embeddings::{
    self, ProfileHistoryEmbeddingsEvent, ProfileHistoryEmbeddingsOutcome,
};
use crate::profile_local_ai::{ProfileLocalAi, ProfileLocalAiOutcome};
use crate::profile_media::{
    PdfOpenOutcome, PipOutcome, PlayerPage, ProfileMedia, WidevineRequestOutcome,
};
use crate::profile_misc_metrics;
use crate::profile_p3a;
use crate::profile_passwords::{PasswordSaveOutcome, ProfilePasswords, SavedPasswordSummary};
use crate::profile_permissions::{
    PermissionContextEvaluation, PermissionPromptOutcome, ProfilePermissionRequestInput,
    ProfilePermissions,
};
use crate::profile_psst::{self, PsstNavigationOutcome, PsstStartupOutcome};
use crate::profile_remaining::{ProfileRemaining, ShieldsNavigationOutcome};
use crate::profile_search::{ProfileSearch, ProfileSearchEvent, ProfileSearchOutcome};
use crate::profile_security::{self, SafeBrowsingCheckOutcome, SecurityStartupOutcome};
use crate::profile_serp_metrics::{self, SerpNavigationOutcome};
use crate::profile_store::ProfilePersistence;
use crate::profile_talk::{ProfileTalk, ProfileTalkEvent, ProfileTalkOutcome};
#[cfg(test)]
use crate::profile_ui::UiWave7Gate;
use crate::profile_ui::{
    ProfileUi, ProfileUiEvent, ProfileUiOutcome, SponsoredContentRequestOutcome,
    TakeoverDisclosureOutcome,
};
use crate::profile_wave7::{
    AiChatPrefsOutcome, AiChatYoutubeOutcome, CosmeticOutcome, NewsFeedPickOutcome, NewsOutcome,
    NewsProfileOutcome, NewsSubscriptionsOutcome, ProfileWave7, RewardsOutcome,
    RewardsProfileOutcome, SpeedreaderOutcome, WalletOutcome, Wave7Gate,
};
use crate::profile_web_discovery;
use crate::soak_pss::{pss_verdict, PssVerdict};
use onyx_rust_account::brave_account_dialog_mode_holder::{
    get_dialog_mode, set_dialog_mode, BraveAccountDialogModeHolder,
};
use onyx_rust_account::brave_account_mojom::{DialogMode, Service};
use onyx_rust_account::brave_account_utils::service_to_string;
use onyx_rust_ads::ad_info::NotificationAdInfo;
use onyx_rust_ads::features::{
    default_brave_rewards_notification_ads_per_hour, default_notification_ad_timeout,
    Platform as AdsPlatform,
};
use onyx_rust_ai_chat::yt_util::XmlNode;
use onyx_rust_containers::buildflags::enable_containers;
use onyx_rust_containers::default_containers_list::{
    create_default_containers_list, DefaultContainerColors,
};
use onyx_rust_containers::mojom::Container;
use onyx_rust_content_settings_core::brave_content_settings_utils::{
    get_shields_setting_user_prefs_path, is_shields_content_settings_type_name,
};
use onyx_rust_cosmetic_filters::scriptlet_constants::get_scriptlet_globals_script;
use onyx_rust_email_aliases::constants::EMAIL_ALIASES_SETTINGS_HOST;
use onyx_rust_history_embeddings::open_tab_passages::{
    dispatch_passages, get_passages_for_urls_needs_lookup, IndexedPassages,
};
use onyx_rust_history_embeddings::passages_util::saturated_cast_u32;
use onyx_rust_local_ai::features::BRAVE_ON_DEVICE_SPEECH_RECOGNITION_ENABLED_BY_DEFAULT;
use onyx_rust_local_ai::on_device_speech_locales::resolve_on_device_speech_locale;
use onyx_rust_local_ai::utils::can_offer_on_device_speech;
use onyx_rust_misc_metrics::bucket::bucket_index as misc_bucket_index;
use onyx_rust_news::feed_sampling::ArticleInfo;
use onyx_rust_news::subscriptions_snapshot::SubscriptionsSnapshot;
use onyx_rust_p3a::bucket::bucket_index as p3a_bucket_index;
use onyx_rust_psst::bounds::GUrl as PsstGUrl;
use onyx_rust_psst::matched_rule::MatchedRule;
use onyx_rust_psst::psst_rule::PsstRule;
use onyx_rust_psst::rule_data_reader::RuleDataReader;
use onyx_rust_rewards::publisher_utils::get_media_platform_from_publisher_id;
use onyx_rust_rewards::rewards_util::is_auto_contribute_supported_for_country;
use onyx_rust_search::brave_prepopulated_engines::duckduckgo;
use onyx_rust_serp_metrics::bounds::SearchEngineType;
use onyx_rust_serp_metrics::serp_classifier_utils::is_allowed_search_engine;
use onyx_rust_talk::talk_decisions::{
    should_display_talk_widget, should_show_talk_settings_card, talk_feature_enabled,
};
use onyx_rust_tor::tor_utils::get_custom_proxy_port;
use onyx_rust_ui::ntp_sponsored_content_util::SponsoredCampaign;
use onyx_rust_web_discovery::web_discovery_cta_util::{
    should_show_web_discovery_info_bar, WebDiscoveryCTAState,
};
use onyx_rust_web_discovery::webcompat_reporter_utils::{
    bool_to_string, send_component_version_in_report,
};

/// بوابة أي فعل خدمي خادمي: لا خدمة Brave تُطلب،
/// والمقابل عندنا لم يقم بعد (SPEC بند 25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceGate {
    /// القرار المحلي جاهز، والتنفيذ الخادمي يحتاج
    /// خدمتنا المقابلة؛ لا اتصال ولا نجاح مدّعى.
    NeedsOwnService,
    /// الميزة نفسها مطفأة بقرار الكريت/السياسة، فلا
    /// فعل أصلًا حتى لو قامت الخدمة.
    DisabledByDecision,
}

mod host_events;
mod wave11a;
mod wave12;
mod wave13a;
mod wave14a;
mod wave14d;

/// منصة البناء الحالي بقيم `cfg`، لتمريرها لقرارات
/// الكريتات التي تأخذ منصة صريحة عند حد الربط.
fn ads_platform() -> AdsPlatform {
    if cfg!(target_os = "android") {
        AdsPlatform::Android
    } else if cfg!(target_os = "ios") {
        AdsPlatform::Ios
    } else {
        AdsPlatform::Other
    }
}

/// حالة الكريتات المربوطة وحيدة لكل بروفايل: كل حقل
/// حالة قرار محفوظة بين الأحداث، لا حساب يُرمى.
#[derive(Default)]
pub struct LinkedCrates {
    account_dialog: Option<BraveAccountDialogModeHolder>,
    ads_shown_this_hour: i64,
    containers: Vec<Container>,
    psst_rules: Vec<PsstRule>,
    web_discovery_cta: WebDiscoveryCTAState,
    /// هل البروفايل الحالي Tor؟ مصدره حدث فتح نافذة Tor
    /// هنا، ويستهلكه قرار DRM في `link_bridges` (كان
    /// `is_tor` بلا مصدر: LINK-04).
    tor_profile_active: bool,
    tor_custom_proxy_port: u16,
    /// دلاء مقاييس محلية مسجلة (لا رفع: الرفع خدمة).
    misc_metric_buckets: Vec<i32>,
    p3a_buckets: Vec<i32>,
    /// خدمات بروفايل extensions/component-updater/
    /// browser-data على نمط طبقة browser في Brave.
    profile_extensions: ProfileExtensions,
    profile_browser_data: ProfileBrowserData,
    /// نواة حدود FFI نفسها التي يستدعيها مضيف CEF؛
    /// كسولة حتى لا تُبنى الفلاتر إلا عند أول قرار.
    boundary_core: Option<BoundaryCore>,
    profile_account: ProfileAccount,
    profile_media: ProfileMedia,
    profile_content_settings: ProfileContentSettings,
    profile_permissions: ProfilePermissions,
    /// خدمات موجة Graphify السادسة: ads/search/talk/ui
    /// والجزر الباقية، مملوكة للبروفايل؛ وhistory-
    /// embeddings/serp-metrics خيطية كنمط PSST.
    profile_ads: ProfileAds,
    profile_search: ProfileSearch,
    profile_talk: ProfileTalk,
    profile_remaining: ProfileRemaining,
    profile_wave7: ProfileWave7,
    /// خدمة بروفايل موجة 13أ (wallet/news/ads/ai-chat).
    profile_wave13a: crate::profile_wave13a::ProfileWave13a,
    /// خدمة بروفايل موجة 14أ (السبع).
    profile_wave14a: crate::profile_wave14a::ProfileWave14a,
    /// خدمة بروفايل موجة 14د (Shields/Wallet/Ads/Rewards محلي).
    profile_wave14d: crate::profile_wave14d::ProfileWave14d,
    /// حالة جسر أحداث مضيف CEF (wave9-C): البروفايل
    /// فُتح فعلًا من المضيف فلا تُعاد خدمات الإقلاع مع
    /// كل نافذة، وعدّادات نوافذ/تبويبات/تنقّلات حقيقية
    /// وصلت عبر `on_host_event` وحده.
    host_profile_opened: bool,
    host_profile_private: bool,
    host_profile_ui_closed: bool,
    host_windows_open: i64,
    host_tabs_opened: u64,
    host_tabs_closed: u64,
    host_tab_activations: u64,
    host_navigations: u64,
    /// حفظ قرص خدمات البروفايل (wave9): يُفتح عند
    /// profile-opened بمسار بروفايل غير خاص، ويُحفظ
    /// عند إغلاق آخر نافذة وعند shutdown. الخاصة لا
    /// تُحفظ أبدًا.
    persistence: Option<ProfilePersistence>,
}

impl std::fmt::Debug for LinkedCrates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkedCrates")
            .field("ads_shown_this_hour", &self.ads_shown_this_hour)
            .field("containers", &self.containers.len())
            .field("psst_rules", &self.psst_rules.len())
            .field("tor_profile_active", &self.tor_profile_active)
            .finish_non_exhaustive()
    }
}

/// نتيجة فتح صفحة حساب: وضع الحوار المحفوظ واسم الخدمة
/// كما الكريت، وبوابة التنفيذ الخادمي.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountOpenOutcome {
    pub dialog_mode_is_deletion: bool,
    pub service_name: &'static str,
    pub gate: ServiceGate,
}

/// خطوة تنفيذ PSST واحدة جاهزة للصفحة: نصا سكربتَي
/// القاعدة المطابقة (user ثم policy بترتيب قراءة
/// `MatchedRule::create` المترجمة) وإصدارها. التنفيذ
/// نفسه في الصفحة عند المضيف؛ هذه الخطوة محتوى
/// وقرار فقط، لا ادعاء أنها نُفذت (TEAM8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsstExecutionStep {
    pub rule_name: String,
    pub version: i32,
    pub user_script: String,
    pub policy_script: String,
}

/// خطة تنفيذ PSST لرابط: الخطوات الجاهزة بترتيب
/// القواعد، والقواعد المطابقة التي غاب أحد سكربتَيها
/// فحُجبت كاملة (لا تنفيذ جزئي بسكربت واحد).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PsstExecutionPlan {
    pub steps: Vec<PsstExecutionStep>,
    pub missing_script_rules: Vec<String>,
}

/// نتيجة قرار إعلان إشعاري واحد.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdsOutcome {
    pub allowed_now: bool,
    pub cap_per_hour: i64,
    pub timeout_secs: u64,
    pub gate: ServiceGate,
}

/// مدخلات حدث فتح بروفايل wave7 كما يسلّمها المضيف:
/// مسار ملف بادئات hash المحلي ولغة/بلد News ومفاتيح
/// سطر أوامره وحالتا اشتراكه؛ لا وجهات خادمية فيها.
#[derive(Debug, Clone, Default)]
pub struct Wave7ProfileOpenInput {
    pub hash_prefix_path: Option<std::path::PathBuf>,
    pub language: String,
    pub country: String,
    pub switch_args: Vec<String>,
    pub news_opted_in: bool,
    pub news_show_today: bool,
    pub changed_at: String,
    pub now_micros: i64,
}

impl LinkedCrates {
    pub fn new() -> Self {
        Self::default()
    }

    // ---- account ----
    /// فتح صفحة الحساب: يثبّت وضع الحوار في الحامل
    /// المترجم (استبدال كامل كما الأصل) ويقرأه راجعًا،
    /// ويسمّي الخدمة بدالة الكريت. التنفيذ الخادمي
    /// بوابته خدمتنا المقابلة (بند 25).
    pub fn on_account_page_open(
        &mut self,
        deletion_dialog: bool,
        service: Service,
    ) -> AccountOpenOutcome {
        set_dialog_mode(
            &mut self.account_dialog,
            if deletion_dialog {
                DialogMode::KAccountDeletion
            } else {
                DialogMode::KDefault
            },
        );
        AccountOpenOutcome {
            dialog_mode_is_deletion: get_dialog_mode(&self.account_dialog)
                == DialogMode::KAccountDeletion,
            service_name: service_to_string(service),
            gate: ServiceGate::NeedsOwnService,
        }
    }

    // ---- ads ----
    /// طلب عرض إعلان إشعاري: سقف الساعة ومهلته من قرار
    /// الكريت لمنصة البناء؛ العداد المحلي يزيد عند
    /// السماح فقط. جلب الإعلان نفسه خدمة مقابلنا.
    pub fn on_notification_ad_request(&mut self) -> AdsOutcome {
        let platform = ads_platform();
        let cap = default_brave_rewards_notification_ads_per_hour(platform);
        let allowed = self.ads_shown_this_hour < cap;
        if allowed {
            self.ads_shown_this_hour += 1;
        }
        AdsOutcome {
            allowed_now: allowed,
            cap_per_hour: cap,
            timeout_secs: default_notification_ad_timeout(platform).as_secs(),
            gate: ServiceGate::NeedsOwnService,
        }
    }
    /// تصفير عداد الساعة عند حدّها (يستدعيه مؤقّت المضيف).
    pub fn on_ads_hour_tick(&mut self) {
        self.ads_shown_this_hour = 0;
    }

    // ---- containers ----
    /// تهيئة الحاويات عند بدء البروفايل: علم البناء
    /// المترجم يحسم التفعيل، والقائمة الافتراضية تُبنى
    /// بدالة الكريت. غياب مزوّد الألوان (Nala عند
    /// المضيف) لا يفجّر `CHECK` الأصل في وجه المستخدم:
    /// يرجع فارغًا صريحًا ليبقى العيب ظاهرًا لا انهيارًا.
    /// يعيد أسماء الحاويات بترتيب الأصل.
    pub fn on_containers_startup(
        &mut self,
        names: [String; 4],
        colors: Option<DefaultContainerColors>,
    ) -> Vec<String> {
        if !enable_containers(
            cfg!(target_os = "linux"),
            cfg!(target_os = "macos"),
            cfg!(target_os = "windows"),
        ) {
            self.containers.clear();
            return Vec::new();
        }
        let Some(colors) = colors else {
            self.containers.clear();
            return Vec::new();
        };
        self.containers = create_default_containers_list(names, Some(colors));
        self.containers.iter().map(|c| c.name.clone()).collect()
    }
    pub fn container_ids(&self) -> Vec<&str> {
        self.containers.iter().map(|c| c.id.as_str()).collect()
    }

    // ---- content-settings-core ----
    /// كتابة إعداد موقع من واجهة Shields: الاسم يجب أن
    /// يكون نوع محتوى Shields معروفًا عند الكريت،
    /// ومسار الـpref يُبنى بدالته. اسم مجهول يُرفض
    /// (`None`) فلا تُكتب مفاتيح مخترعة في البروفايل.
    pub fn on_site_setting_write(&self, content_type_name: &str) -> Option<String> {
        if !is_shields_content_settings_type_name(content_type_name) {
            return None;
        }
        Some(get_shields_setting_user_prefs_path(content_type_name))
    }

    // ---- cosmetic-filters ----
    /// كتلة globals الـscriptlets التي تُسبق بها حقنة
    /// التجميل عند التنقّل، من قالب الكريت حرفيًا.
    /// `can_debug` لا يُفعَّل إلا بطلب صريح من المنادي.
    pub fn cosmetic_globals_script(&self, de_amp_enabled: bool, can_debug: bool) -> String {
        get_scriptlet_globals_script(de_amp_enabled, can_debug)
    }

    // ---- email-aliases ----
    /// توجيه صفحة إعدادات الأسماء المستعارة: المضيف
    /// الداخلي من ثابت الكريت. إنشاء/حذف alias فعل
    /// خادمي بوابته مقابلنا، لا نقطة Brave.
    pub fn on_email_aliases_route(&self, internal_host: &str) -> Option<ServiceGate> {
        if internal_host == EMAIL_ALIASES_SETTINGS_HOST {
            Some(ServiceGate::NeedsOwnService)
        } else {
            None
        }
    }

    // ---- history-embeddings ----
    /// مقاطع التبويبات المفتوحة للبحث الدلالي المحلي:
    /// قرار الحاجة للبحث وتوزيع المقاطع على مواضع
    /// الروابط بدالتي الكريت، وعدّ البايتات بقصّ
    /// المشبّع المترجم. النموذج/التضمين نفسه غير مربوط
    /// (عيب صريح في الوثيقة) فلا نتيجة بحث مدّعاة هنا.
    pub fn on_open_tab_passages(
        &self,
        url_count: usize,
        results: Vec<IndexedPassages>,
    ) -> (bool, Vec<Vec<String>>, u32) {
        let needs_lookup = get_passages_for_urls_needs_lookup(url_count);
        let total_bytes: u64 = results
            .iter()
            .flat_map(|r| r.passages.iter())
            .map(|p| p.len() as u64)
            .sum();
        (
            needs_lookup,
            dispatch_passages(url_count, results),
            saturated_cast_u32(total_bytes),
        )
    }

    // ---- local-ai ----
    /// عرض التعرف على الكلام على الجهاز للغة الواجهة:
    /// بوابة العرض بقرار الكريت (افتراضية الـfeature
    /// المترجمة وبلا local_state = مفتاح مشغّل كما
    /// الأصل) وحلّ اللغة لصف النموذج المترجم. تنزيل
    /// النموذج مكوّن خادمي لا يُطلب من Brave.
    pub fn on_speech_offer(&self, language_tag: &str) -> Option<&'static str> {
        if !can_offer_on_device_speech(BRAVE_ON_DEVICE_SPEECH_RECOGNITION_ENABLED_BY_DEFAULT, None)
        {
            return None;
        }
        resolve_on_device_speech_locale(language_tag).map(|locale| locale.tag)
    }

    // ---- misc-metrics + p3a ----
    /// تسجيل مقياس استخدام محلي (عدد تبويبات مثلًا) في
    /// دلاء الكريتين معًا وحفظه في الحالة. لا رفع ولا
    /// شبكة: الرفع خدمة مقابلنا وبموافقة المستخدم.
    pub fn on_usage_metric(&mut self, tab_count: i32) -> (i32, i32) {
        const TAB_BUCKETS: [i32; 6] = [1, 5, 10, 20, 50, 100];
        let misc = misc_bucket_index(&TAB_BUCKETS, tab_count.max(0));
        let p3a = p3a_bucket_index(&TAB_BUCKETS, tab_count.max(0));
        // سقف صريح: أحداث المضيف الحية (تفعيل/إغلاق
        // تبويب) تستدعي هذا مرارًا، فلا نمو بلا حد في
        // جلسة طويلة؛ الأقدم يخرج والدلاء عيّنة محلية.
        const MAX_METRIC_BUCKETS: usize = 1024;
        if self.misc_metric_buckets.len() >= MAX_METRIC_BUCKETS {
            self.misc_metric_buckets.remove(0);
        }
        if self.p3a_buckets.len() >= MAX_METRIC_BUCKETS {
            self.p3a_buckets.remove(0);
        }
        self.misc_metric_buckets.push(misc);
        self.p3a_buckets.push(p3a);
        // خدمة بروفايل P3A (browser/p3a) تستقبل نفس
        // حدث التبويبات: braveizer + رتيب + تصنيف محلي.
        profile_p3a::record_tab_window_counts(tab_count, 1);
        (misc, p3a)
    }
    /// بدء/نافذة P3A من أحداث المضيف الحقيقية.
    pub fn on_p3a_startup(&mut self) {
        profile_p3a::record_startup();
    }
    pub fn on_p3a_window_created(&mut self, incognito: bool, tor: bool) {
        profile_p3a::record_window_created(onyx_rust_p3a::p3a_core_metrics::ProfileTraits {
            is_incognito_profile: incognito,
            is_tor: tor,
            is_enterprise_isolated_mode_profile: false,
        });
    }
    pub fn recorded_metric_buckets(&self) -> (&[i32], &[i32]) {
        (&self.misc_metric_buckets, &self.p3a_buckets)
    }

    /// أحداث مقاييس حقيقية تصل وحدات misc_metrics
    /// المترجمة عبر خدمة البروفايل (تسجيل محلي فقط).
    pub fn on_menu_shown_metric(&mut self) {
        profile_misc_metrics::record_menu_shown();
    }
    pub fn on_new_tab_metric(&mut self, from_app_menu: bool) {
        profile_misc_metrics::record_new_tab(from_app_menu);
    }

    // ---- psst ----
    /// تحميل قواعد PSST من ملف المكوّن المحلي (نص
    /// يمرره المنادي؛ لا جلب خادمي هنا). يعيد عدد
    /// القواعد الصالحة؛ نص فاسد = صفر صريح لا انهيار.
    pub fn on_psst_rules_loaded(&mut self, contents: &str) -> usize {
        self.psst_rules = PsstRule::parse_rules(contents).unwrap_or_default();
        self.psst_rules.len()
    }
    /// عند التنقّل: أسماء قواعد PSST الواجب حقن
    /// سكربتها في هذا الرابط بقرار كل قاعدة المترجم.
    /// تنفيذ السكربت نفسه عند المضيف (عيب موثق).
    pub fn psst_rules_for_url(&self, url: &str) -> Vec<String> {
        let gurl = PsstGUrl::new(url);
        self.psst_rules
            .iter()
            .filter(|rule| rule.should_insert_script(&gurl))
            .map(|rule| rule.name().to_string())
            .collect()
    }
    /// خطة تنفيذ PSST في الصفحة (TEAM8، كان العدد
    /// المسجل فقط يصل المضيف): لكل قاعدة مطابقة
    /// بقرارها المترجم تُقرأ سكربتاتها من مجلد مكوّن
    /// محلي يمرره المنادي عبر `MatchedRule::create`
    /// المترجمة نفسها (user ثم policy، وغياب أيهما
    /// يحجب القاعدة كاملة كما الأصل). لا جلب خادمي
    /// هنا؛ تحديث المكوّن مقابلنا. تنفيذ النصوص في
    /// الصفحة فعل مضيف لم يقم بعد، فالخطة لا تدّعيه.
    pub fn psst_execution_plan(
        &self,
        url: &str,
        component_path: &std::path::Path,
    ) -> PsstExecutionPlan {
        let gurl = PsstGUrl::new(url);
        let mut plan = PsstExecutionPlan::default();
        for rule in self
            .psst_rules
            .iter()
            .filter(|rule| rule.should_insert_script(&gurl))
        {
            let reader = Box::new(RuleDataReader::new(component_path));
            match MatchedRule::create(Some(reader), rule) {
                Some(matched) => plan.steps.push(PsstExecutionStep {
                    rule_name: matched.name().to_string(),
                    version: matched.version(),
                    user_script: matched.user_script().to_string(),
                    policy_script: matched.policy_script().to_string(),
                }),
                None => plan.missing_script_rules.push(rule.name().to_string()),
            }
        }
        plan
    }

    // ---- rewards ----
    /// تقييم ناشر لصفحة المكافآت: منصة الوسائط من
    /// معرّف الناشر ودعم المساهمة التلقائية لبلد
    /// المستخدم، بقراري الكريت. الدفع/المحفظة الخادمية
    /// بوابتها مقابلنا.
    pub fn on_rewards_publisher(
        &self,
        publisher_id: &str,
        country_code: &str,
    ) -> (Option<String>, bool, ServiceGate) {
        (
            get_media_platform_from_publisher_id(publisher_id),
            is_auto_contribute_supported_for_country(country_code),
            ServiceGate::NeedsOwnService,
        )
    }

    // ---- search ----
    /// واصف محرك البحث الافتراضي لشريط العنوان من
    /// بيانات المحركات المعبأة المترجمة (DuckDuckGo
    /// كمحرك طرف ثالث يختاره المستخدم؛ بحث Brave نفسه
    /// خدمة مقابلنا فلا يُعرض كوجهة). يعيد (الاسم،
    /// الكلمة المفتاحية، قالب الرابط).
    pub fn default_search_engine(&self) -> (String, String, Option<String>) {
        let engine = duckduckgo(cfg!(target_os = "android"));
        (engine.name, engine.keyword, engine.search_url)
    }

    // ---- serp-metrics ----
    /// هل نوع المحرك هذا يُصنَّف SERP عند الكريت؟
    /// التصنيف الكامل يحتاج بيئة TemplateURL عند
    /// المضيف (عيب SERP-02 الأصلي) فلا يُدّعى هنا؛
    /// هذا بوابة القائمة المسموحة المترجمة وحدها.
    pub fn serp_engine_allowed(&self, engine: SearchEngineType) -> bool {
        is_allowed_search_engine(engine)
    }

    // ---- talk ----
    /// إظهار Talk في الشريط/الإعدادات بقرارات الكريت
    /// الثلاثة. المكالمة نفسها خدمة مقابلنا.
    pub fn on_talk_surface(
        &self,
        build_enabled: bool,
        disabled_by_policy: bool,
        show_widget_pref: bool,
    ) -> (bool, bool, ServiceGate) {
        let feature = talk_feature_enabled(build_enabled, disabled_by_policy);
        (
            should_display_talk_widget(feature, show_widget_pref, disabled_by_policy),
            should_show_talk_settings_card(feature, disabled_by_policy),
            if feature {
                ServiceGate::NeedsOwnService
            } else {
                ServiceGate::DisabledByDecision
            },
        )
    }

    // ---- tor ----
    /// فتح/إغلاق نافذة Tor الخاصة: يثبّت مصدر
    /// `is_tor` الذي يستهلكه قرار DRM، ومنفذ البروكسي
    /// المخصص المحفوظ بقرار الكريت (قيمة فاسدة = 0
    /// صريحًا كما الأصل). تشغيل عميل Tor نفسه عند
    /// المضيف/مقابلنا (عيب موثق).
    pub fn on_tor_window(&mut self, active: bool, stored_proxy_port: i32) -> u16 {
        self.tor_profile_active = active;
        self.tor_custom_proxy_port = get_custom_proxy_port(stored_proxy_port);
        self.tor_custom_proxy_port
    }
    pub fn tor_profile_active(&self) -> bool {
        self.tor_profile_active
    }

    // ---- web-discovery ----
    /// شريط Web Discovery: قرار الإظهار المترجم على
    /// حالة CTA المحفوظة. خدمة البحث الافتراضية عندنا
    /// غير قائمة فتُمرَّر غائبة صراحة (`None`) فيرجع
    /// القرار لا-إظهار بدل ادعاء بحث Brave افتراضيًا
    /// (بند 25). ونسخة المكوّن في تقرير توافق: قرار
    /// الكريت + ترميزه النصي المترجم.
    pub fn on_web_discovery_bar(
        &mut self,
        enabled_pref: bool,
        managed_pref: bool,
        now_micros: i64,
    ) -> bool {
        // خدمة البروفايل تملك CTA/prefs؛ القرار
        // المترجم نفسه على حالتها المحفوظة.
        let _ = (enabled_pref, managed_pref);
        profile_web_discovery::should_show_cta(now_micros)
            && should_show_web_discovery_info_bar(
                enabled_pref,
                managed_pref,
                None,
                &self.web_discovery_cta,
                now_micros,
            )
    }
    pub fn webcompat_report_component(&self, component_id: &str) -> (&'static str, bool) {
        let include = send_component_version_in_report(component_id);
        // bool_to_string المترجمة ترجع String؛ التسريب
        // ممنوع فالقيمة الثابتة تُشتق من قرارها مباشرة.
        let _ = bool_to_string(include);
        (if include { "true" } else { "false" }, include)
    }

    /// عدّاد حجب موقع من نواة الحدود الحية (نفس
    /// `BoundaryCore` خلف FFI المضيف).
    pub fn shields_site_blocked_count(&mut self, site_host: &str) -> u64 {
        self.boundary_core
            .get_or_insert_with(BoundaryCore::default)
            .site_blocked_count(site_host)
    }
    pub fn shields_note_blocked(&mut self, site_host: &str, url: &str) -> i64 {
        self.boundary_core
            .get_or_insert_with(BoundaryCore::default)
            .note_blocked(site_host, url)
    }
    /// حكم نمو PSS لعينات ذاكرة الجلسة (تشخيص
    /// استقرار محلي، حد صارم بلا تخفيض).
    pub fn memory_growth_verdict(
        &self,
        samples: &[(f64, f64)],
        warmup_s: f64,
        limit_mb: f64,
    ) -> Option<PssVerdict> {
        pss_verdict(samples, warmup_s, limit_mb)
    }

    // ---- profile services: account/media ----
    pub fn on_account_startup(
        &mut self,
        email_aliases: Option<bool>,
        email_aliases_for_profile: Option<bool>,
    ) -> AccountStartupOutcome {
        self.profile_account
            .on_startup(email_aliases, email_aliases_for_profile)
    }
    pub fn on_account_settings_open(
        &mut self,
        email_aliases_for_profile: Option<bool>,
    ) -> AccountSettingsOutcome {
        self.profile_account
            .on_account_settings_open(email_aliases_for_profile)
    }
    pub fn account_action_gate(&self, email_aliases: Option<bool>) -> AccountServiceGate {
        self.profile_account.account_action_gate(email_aliases)
    }
    pub fn on_sku_talk_credential_request(
        &mut self,
        origin: &str,
        domain: &str,
    ) -> AccountServiceGate {
        self.profile_account
            .on_sku_credential_request(origin, domain, SkuProduct::Talk)
            .gate
    }
    pub fn profile_account_mut(&mut self) -> &mut ProfileAccount {
        &mut self.profile_account
    }
    pub fn on_widevine_request(&mut self, tab_id: u64, origin: &str) -> WidevineRequestOutcome {
        self.profile_media
            .on_widevine_key_system_access_request(tab_id, origin)
    }
    pub fn on_player_page_requested(&self) -> PlayerPage {
        self.profile_media.on_player_page_requested()
    }
    pub fn on_pdf_opened(&mut self, pdf_bytes: &[u8]) -> PdfOpenOutcome {
        self.profile_media.on_pdf_opened(pdf_bytes)
    }
    pub fn on_youtube_pip_requested(&mut self, web_contents_id: u64) -> PipOutcome {
        self.profile_media.on_youtube_pip_requested(web_contents_id)
    }
    pub fn profile_media_mut(&mut self) -> &mut ProfileMedia {
        &mut self.profile_media
    }

    // ---- profile services: psst/security (خيط الواجهة) ----
    pub fn on_psst_profile_created(&mut self) -> PsstStartupOutcome {
        profile_psst::with_service(|service| service.on_profile_created())
    }
    pub fn on_psst_navigation(&mut self, tab_id: Option<i32>, url: &str) -> PsstNavigationOutcome {
        profile_psst::with_service(|service| service.on_navigation(tab_id, url))
    }
    pub fn on_security_profile_created(&mut self) -> SecurityStartupOutcome {
        profile_security::with_service(|service| service.on_profile_created())
    }
    pub fn on_security_navigation(&mut self, url: &str) -> SafeBrowsingCheckOutcome {
        profile_security::with_service(|service| service.on_navigation(url))
    }

    // ---- profile services: extensions/updater/data ----
    /// إنشاء بروفايل: تهيئة prefs البيانات، إضافة
    /// مكونات الإضافات الافتراضية، وبدء خدمة ملفات
    /// البيانات المحلية — بترتيب طبقة browser.
    pub fn on_profile_created(
        &mut self,
    ) -> (ProfileInitOutcome, DefaultComponentExtensionsOutcome, bool) {
        let init = self.profile_browser_data.init_profile_user_prefs();
        let extensions = self
            .profile_extensions
            .add_default_component_extensions(false, false);
        let local_data_started = crate::profile_component_updater::start_local_data_files();
        (init, extensions, local_data_started)
    }

    /// تشغيل المتصفح: عيّنة updater_p3a محلية فقط.
    pub fn on_browser_launch(
        &mut self,
        current_version: &str,
        is_using_omaha4: bool,
        now_seconds: i64,
    ) -> crate::profile_component_updater::UpdaterLaunchReport {
        crate::profile_component_updater::report_launch(
            current_version,
            is_using_omaha4,
            now_seconds,
        )
    }

    // ---- profile services: containers/content/email/local-ai/passwords/permissions ----
    pub fn on_command_line_tabs(
        &mut self,
        args: &[String],
    ) -> Result<CommandLineTabsOutcome, ProfileContainersError> {
        crate::profile_containers::with_service(|s| s.on_command_line_tabs(args))
    }
    pub fn on_container_new_tab_requested(&mut self) -> NewTabOutcome {
        crate::profile_containers::with_service(|s| s.on_new_tab_requested())
    }
    pub fn with_profile_containers<R>(&mut self, f: impl FnOnce(&mut ProfileContainers) -> R) -> R {
        crate::profile_containers::with_service(f)
    }
    pub fn on_content_settings_navigation(&mut self, tab_id: u64, url: &str) -> NavigationOutcome {
        self.profile_content_settings.on_navigation_committed(
            tab_id,
            url,
            onyx_rust_content_settings_core::bounds::ContentSettingsType::Default,
        )
    }
    pub fn profile_content_settings_mut(&mut self) -> &mut ProfileContentSettings {
        &mut self.profile_content_settings
    }
    pub fn on_email_aliases_settings_opened(&mut self) -> EmailAliasesOutcome {
        crate::profile_email_aliases::with_service(|s| {
            s.on_settings_opened(
                onyx_rust_email_aliases::email_aliases_metrics::SettingsPageMethod::ManualNavigation,
            )
        })
    }
    pub fn with_profile_email_aliases<R>(
        &mut self,
        f: impl FnOnce(&mut ProfileEmailAliases) -> R,
    ) -> R {
        crate::profile_email_aliases::with_service(f)
    }
    pub fn on_local_ai_startup(&mut self) -> ProfileLocalAiOutcome {
        crate::profile_local_ai::with_service(|s| s.on_startup(None))
    }
    pub fn with_profile_local_ai<R>(&mut self, f: impl FnOnce(&mut ProfileLocalAi) -> R) -> R {
        crate::profile_local_ai::with_service(f)
    }
    pub fn on_password_saved(
        &mut self,
        url: &str,
        origin_url: &str,
        username: &str,
        password: &str,
    ) -> PasswordSaveOutcome {
        crate::profile_passwords::with_service(|s| {
            s.on_password_saved(url, origin_url, username, password)
        })
    }
    pub fn password_summaries_for_origin(&self, origin_url: &str) -> Vec<SavedPasswordSummary> {
        crate::profile_passwords::with_service(|s| s.on_login_form_for_origin(origin_url))
    }
    pub fn with_profile_passwords<R>(&mut self, f: impl FnOnce(&mut ProfilePasswords) -> R) -> R {
        crate::profile_passwords::with_service(f)
    }
    pub fn on_permission_requests(
        &mut self,
        requests: &[ProfilePermissionRequestInput],
    ) -> PermissionPromptOutcome {
        self.profile_permissions.on_permission_requests(requests)
    }
    pub fn on_permissions_navigation(
        &mut self,
        origin: &str,
    ) -> (PermissionContextEvaluation, PermissionContextEvaluation) {
        self.profile_permissions.on_navigation(origin)
    }
    pub fn profile_permissions_mut(&mut self) -> &mut ProfilePermissions {
        &mut self.profile_permissions
    }

    pub fn profile_extensions_mut(&mut self) -> &mut ProfileExtensions {
        &mut self.profile_extensions
    }

    pub fn with_profile_component_updater<R>(
        &mut self,
        f: impl FnOnce(&mut crate::profile_component_updater::ProfileComponentUpdater) -> R,
    ) -> R {
        crate::profile_component_updater::with_service(f)
    }

    pub fn profile_browser_data_mut(&mut self) -> &mut ProfileBrowserData {
        &mut self.profile_browser_data
    }

    // ---- profile services: wave6 ads/search/talk/ui/remaining/history/serp ----
    /// فتح البروفايل: بدء عدّ إعلانات محلي مغلق افتراضيًا
    /// وتدقيق manifest الإضافة المدمجة وبوابة SafeBrowsing
    /// (الافتراضي Brave محجوب) — بلا أي اتصال.
    pub fn on_wave6_profile_opened(
        &mut self,
        now_unix_secs: u64,
    ) -> (
        Result<ProfileAdsOutcome, crate::profile_ads::ProfileAdsError>,
        crate::profile_remaining::ExtensionManifestAudit,
        crate::profile_remaining::SafeBrowsingOutcome,
    ) {
        let ads = self
            .profile_ads
            .handle_event(ProfileAdsEvent::ProfileOpened { now_unix_secs });
        let audit = self.profile_remaining.audit_builtin_extension_manifest();
        let safebrowsing = self.profile_remaining.evaluate_safebrowsing_gate();
        (ads, audit, safebrowsing)
    }
    /// تنقّل فعلي: تصنيف SERP محلي + حكم Shields من
    /// القواعد المملوكة. المضيف يمرر scheme/host مفككين.
    pub fn on_wave6_navigation(
        &mut self,
        url: &str,
        scheme: &str,
        host: &str,
    ) -> (SerpNavigationOutcome, ShieldsNavigationOutcome) {
        let serp = profile_serp_metrics::on_navigation(url);
        let shields = self
            .profile_remaining
            .evaluate_shields_navigation(scheme, host);
        (serp, shields)
    }
    /// تبويب جديد: عدّاد خلفية NTP المحلي يدور.
    pub fn on_wave6_new_tab_opened(
        &mut self,
    ) -> Result<ProfileUiOutcome, crate::profile_ui::ProfileUiError> {
        crate::profile_ui::with_service(|s| s.handle_event(ProfileUiEvent::NewTabOpened))
    }
    /// إغلاق البروفايل (آخر نافذة/خروج المضيف): هدم
    /// خدمة واجهة البروفايل بخطواتها المترجمة.
    pub fn on_wave6_profile_closed(
        &mut self,
    ) -> Result<ProfileUiOutcome, crate::profile_ui::ProfileUiError> {
        crate::profile_ui::with_service(|s| s.handle_event(ProfileUiEvent::ProfileClosed))
    }
    /// بحث سُئل: عدّاد يومي بلا نص (بحث محلي افتراضيًا).
    pub fn on_wave6_search_asked(
        &mut self,
        day: u64,
    ) -> Result<ProfileSearchOutcome, crate::profile_search::ProfileSearchError> {
        self.profile_search
            .handle_event(ProfileSearchEvent::RecordSearchAsked { day })
    }
    /// حدث Talk من الواجهة (بوابة مغلقة بلا خادمنا).
    pub fn on_wave6_talk_event(
        &mut self,
        event: ProfileTalkEvent,
    ) -> Result<ProfileTalkOutcome, crate::profile_talk::ProfileTalkError> {
        self.profile_talk.handle_event(event)
    }
    /// حدث تضمينات تاريخ من المضيف (معطلة افتراضيًا،
    /// بلا نموذج/SQLite حتى يزوّدهما المضيف).
    pub fn on_wave6_history_embeddings_event(
        &mut self,
        event: ProfileHistoryEmbeddingsEvent,
    ) -> ProfileHistoryEmbeddingsOutcome {
        profile_history_embeddings::on_event(event)
    }
    pub fn on_cosmetic_navigation(&mut self, domain: &str, selectors: &[&str]) -> CosmeticOutcome {
        self.profile_wave7
            .on_cosmetic_navigation(domain, selectors, false)
    }
    pub fn on_news_open(&mut self, language: &str, country: &str) -> NewsOutcome {
        self.profile_wave7.on_news_open(language, country, &[], &[])
    }
    pub fn on_rewards_wave7_check(&mut self, publisher_id: &str, country: &str) -> RewardsOutcome {
        self.profile_wave7.on_rewards_check(publisher_id, country)
    }
    pub fn on_speedreader_navigation(&mut self, url: &str) -> SpeedreaderOutcome {
        self.profile_wave7
            .on_speedreader_navigation(url, onyx_rust_speedreader::DistillState::Monostate)
    }
    // ---- wave7: فتح بروفايل/تنقل/تبويب جديد ----
    /// فتح البروفايل: تسجيل prefs Rewards/News وفتح مخزن
    /// بادئات hash المحلي وقراءة prefs مساعد AI، بقرارات
    /// خدمات البروفايل؛ أي جلب خادمي بوابته خدمتنا.
    pub fn on_profile_opened_wave7(
        &mut self,
        input: Wave7ProfileOpenInput,
    ) -> (
        RewardsProfileOutcome,
        NewsProfileOutcome,
        AiChatPrefsOutcome,
    ) {
        let rewards = self
            .profile_wave7
            .on_rewards_profile_opened(input.hash_prefix_path);
        let news = self.profile_wave7.on_news_profile_opened(
            &input.language,
            &input.country,
            cfg!(target_os = "android"),
            &input.switch_args,
            input.news_opted_in,
            input.news_show_today,
            false,
            false,
            Default::default(),
            Default::default(),
            Default::default(),
            &input.changed_at,
        );
        let ai = self
            .profile_wave7
            .on_ai_chat_profile_opened(None, None, None, input.now_micros);
        (rewards, news, ai)
    }
    /// تنقل/فحص عنوان محفظة ومبلغ محليًا (bech32/256 بت).
    pub fn on_wallet_navigation(
        &mut self,
        address: &str,
        amount_decimal: &str,
        bitcoin: bool,
    ) -> WalletOutcome {
        self.profile_wave7
            .on_wallet_address_amount(address, amount_decimal, bitcoin)
    }
    /// تنقل لناشر: فحص بادئة hash محليًا.
    pub fn on_rewards_hash_prefix_navigation(&mut self, publisher_id: &str) -> (bool, Wave7Gate) {
        self.profile_wave7
            .on_rewards_hash_prefix_check(publisher_id)
    }
    /// فتح سطح حالة الحساب عند التنقل لإعداداته.
    pub fn on_account_state_open(&mut self, deletion_dialog: bool) -> AccountStateOutcome {
        self.profile_account
            .on_account_state_open(None, deletion_dialog)
    }
    /// طلب SKU SDK من صفحة Talk؛ نتيجة mojom بلا تنفيذ مدّعى.
    pub fn on_sku_sdk_request(&mut self, origin: &str, domain: &str) -> SkusSdkOutcome {
        self.profile_account
            .on_sku_sdk_request(origin, domain, SkuProduct::Talk)
    }
    /// مرشح إعلان إشعاري من حد ربط محلي؛ حفظ محلي فقط.
    pub fn on_notification_ad_candidate(
        &mut self,
        ad: NotificationAdInfo,
        now_unix_secs: u64,
    ) -> NotificationAdCandidateOutcome {
        self.profile_ads
            .on_notification_ad_candidate(ad, now_unix_secs)
    }
    /// مهام إعلانات مؤجلة لبدء الخدمة تُطابَق ثم تُفرَّغ
    /// مرة واحدة بترتيبها عند جاهزيتها.
    pub fn on_ads_deferred_startup(
        &mut self,
        labels: &[&str],
    ) -> Result<Vec<String>, AdsWave7Gate> {
        for label in labels {
            self.profile_ads.queue_deferred_local_action(label)?;
        }
        Ok(self.profile_ads.flush_deferred_local_actions())
    }
    /// اختيار تقسيم فرعي مدعوم من إعدادات الاستهداف.
    pub fn on_subdivision_selected(&mut self, code: &str) -> SubdivisionSelectionOutcome {
        self.profile_ads.on_supported_subdivision_selected(code)
    }
    /// تحديث اشتراكات News محليًا وفروقه للواجهة.
    pub fn on_news_subscriptions_updated(
        &mut self,
        snapshot: SubscriptionsSnapshot,
    ) -> NewsSubscriptionsOutcome {
        self.profile_wave7.on_news_subscriptions_updated(snapshot)
    }
    /// تبويب جديد: اختيار مقالات خلاصة News المحلية.
    pub fn on_news_feed_new_tab(
        &mut self,
        articles: Vec<ArticleInfo<String>>,
        rand_value: f64,
    ) -> NewsFeedPickOutcome {
        self.profile_wave7.on_news_feed_pick(articles, rand_value)
    }
    /// تنقل يوتيوب وطلب تلخيص مساعد AI محلي التحضير.
    pub fn on_ai_chat_youtube_navigation(
        &mut self,
        host: &str,
        caption_tracks_body: Option<&str>,
        transcript_root: Option<&XmlNode>,
    ) -> AiChatYoutubeOutcome {
        self.profile_wave7
            .on_ai_chat_youtube_navigation(host, caption_tracks_body, transcript_root)
    }
    /// تبويب جديد فيه takeover محلي: قرار إفصاحه وعدّاده.
    pub fn on_new_tab_takeover(
        &mut self,
        rewards_enabled: bool,
        takeover_present: bool,
    ) -> TakeoverDisclosureOutcome {
        crate::profile_ui::with_service(|service| {
            service.on_new_tab_takeover_disclosure(rewards_enabled, takeover_present)
        })
    }
    /// طلب ملف محتوى مموّل محلي؛ حملات محلية اختيارية
    /// تُثبَّت أولًا، والحارس يحصر المسار في مجلد إبداعها.
    pub fn on_sponsored_content_request(
        &mut self,
        request_path: &str,
        campaigns: Option<Vec<SponsoredCampaign>>,
    ) -> SponsoredContentRequestOutcome {
        crate::profile_ui::with_service(|service| {
            if let Some(campaigns) = campaigns {
                if let Err(gate) = service.set_sponsored_campaigns_local(campaigns) {
                    return SponsoredContentRequestOutcome {
                        resolved_path: None,
                        gate,
                    };
                }
            }
            service.on_sponsored_content_request(request_path)
        })
    }
    pub fn profile_ads_mut(&mut self) -> &mut ProfileAds {
        &mut self.profile_ads
    }
    pub fn profile_search_mut(&mut self) -> &mut ProfileSearch {
        &mut self.profile_search
    }
    pub fn with_profile_ui<R>(&mut self, f: impl FnOnce(&mut ProfileUi) -> R) -> R {
        crate::profile_ui::with_service(f)
    }
    pub fn profile_remaining_mut(&mut self) -> &mut ProfileRemaining {
        &mut self.profile_remaining
    }
}

#[cfg(test)]
mod tests;
