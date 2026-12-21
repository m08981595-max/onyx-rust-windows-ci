//! موجة Graphify 7: خدمات بروفايل للكريتات رقيقة التوصيل
//! (cosmetic-filters/news/rewards/speedreader) على نمط
//! browser/<feature> في Brave. قرارات محلية فقط؛ أي فعل
//! خادمي NeedsOwnService، بلا وجهات Brave.

use std::cell::Cell;
use std::path::PathBuf;
use std::time::Duration;

use onyx_rust_ai_chat::prefs::AiChatPrefs;
use onyx_rust_cosmetic_filters::js_handler::{
    bound_function_names, get_platform, is_vetted_search_engine, on_is_first_party,
    should_launch_content_picker, stylesheet_from_selectors,
};
use onyx_rust_cosmetic_filters::render_frame_observer::K_SECURITY_ORIGIN;
use onyx_rust_cosmetic_filters::resources::K_COSMETIC_RESOURCES_PROCEDURAL_ACTIONS;
use onyx_rust_cosmetic_filters::scriptlet_constants::get_scriptlet_globals_script;
use onyx_rust_cosmetic_filters::{ListValue, Value};
use onyx_rust_news::features as news_features;
use onyx_rust_news::p3a_pref_names::{
    obsolete_profile_news_metrics_pref_to_clear, register_profile_news_metrics_prefs,
    register_profile_news_metrics_prefs_for_migration, NewsMetricsRegistration,
};
use onyx_rust_news::pref_names as news_pref_names;
use onyx_rust_news::subscriptions_snapshot::{SubscriptionsDiff, SubscriptionsSnapshot};
use onyx_rust_news::switches::BRAVE_NEWS_REGION_SWITCH;
use onyx_rust_news::{
    get_minimal_locales_set, get_publisher_locales, is_user_in_default_enabled_locale,
    is_user_in_default_enabled_locale_with, Publisher, UserEnabled,
};
use onyx_rust_privacy::shell_bridge::{gpc_effective, gpc_header, GPC_PREF};
use onyx_rust_privacy::K_GLOBAL_PRIVACY_CONTROL_ENABLED;
use onyx_rust_rewards::engine_constants::{constant, global_constant};
use onyx_rust_rewards::features::{Platform as RewardsPlatform, RewardsFeatures};
use onyx_rust_rewards::hash_prefix_iterator::HashPrefixIterator;
use onyx_rust_rewards::hash_prefix_store::HashPrefixStore;
use onyx_rust_rewards::pref_names::{CURRENT_USER_VERSION, ENABLED, HIDE_BUTTON, USER_VERSION};
use onyx_rust_rewards::pref_registry::{
    register_profile_prefs as register_rewards_profile_prefs,
    register_profile_prefs_for_migration as register_rewards_profile_prefs_for_migration,
    PrefRegistryBoundary,
};
use onyx_rust_rewards::publisher_utils::get_media_platform_from_publisher_id;
use onyx_rust_rewards::rewards_flags::{Environment as RewardsFlagEnvironment, RewardsFlags};
use onyx_rust_rewards::rewards_util::{
    is_auto_contribute_supported_for_country, is_unsupported_region, RewardsUtilBoundary,
};
use onyx_rust_speedreader::features::SPEEDREADER_FEATURE_NAME;
use onyx_rust_speedreader::pref_names::K_SPEEDREADER_ENABLED;
use onyx_rust_speedreader::{
    is_distillable, is_distilled, is_distilling, is_not_distillable, is_url_looks_readable,
    is_view_original, transit, DistillState, Gurl,
};

/// بوابة typed لوحدات wave7 الجديدة: قرار محلي جاهز
/// والفعل الخادمي بلا مقابل عندنا، أو مدخل/ملف محلي فاسد.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave7Gate {
    NeedsOwnService,
    DisabledByDecision,
    InvalidInput,
    MalformedCaptionTracks,
    LocalFileUnavailable,
}

#[derive(Default)]
pub struct ProfileWave7 {
    pub cosmetic_navigations: u64,
    pub news_opens: u64,
    pub rewards_checks: u64,
    pub speedreader_state: Option<DistillState>,
    pub wallet_checks: u64,
    pub ai_youtube_navigations: u64,
    rewards_registry: Vec<RewardsPrefRegistration>,
    rewards_hash_store: Option<HashPrefixStore>,
    /// موجة 17ب: هل فُتح ملف مخزن البادئات فعلًا عند
    /// فتح البروفايل (أو كُتب بتحديث محلي)؟ غياب الملف
    /// يبقى `LocalFileUnavailable` صريحًا في الفحص، لا
    /// «ناشر غير موجود» كاذبة.
    rewards_hash_store_open: bool,
    news_opted_in: bool,
    news_show_today: bool,
    news_disabled_by_policy_managed: bool,
    news_disabled_by_policy: bool,
    news_region_override: Option<String>,
    news_snapshot: Option<SubscriptionsSnapshot>,
    news_sources: news_pref_names::PrefDict,
    news_channels: news_pref_names::PrefDict,
    news_direct_feeds: news_pref_names::PrefDict,
    ai_chat_prefs: AiChatPrefs,
    wave11b: crate::profile_wave11b::Wave11bNewsAi,
    wave11a: wave11a::Wave11aState,
    wave12: wave12::Wave12State,
    /// ربط RewardsFlags/المنطقة (موجة 15ج): أعلام
    /// سطر الأوامر المحللة ودولة locale وقرار OFAC.
    rewards_flags: RewardsFlags,
    rewards_country: String,
    rewards_unsupported_region: Option<bool>,
}

impl std::fmt::Debug for ProfileWave7 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileWave7")
            .field("cosmetic_navigations", &self.cosmetic_navigations)
            .field("news_opens", &self.news_opens)
            .field("rewards_checks", &self.rewards_checks)
            .field("wallet_checks", &self.wallet_checks)
            .field("rewards_registry", &self.rewards_registry.len())
            .field("news_opted_in", &self.news_opted_in)
            .finish_non_exhaustive()
    }
}

/// سطر تسجيل pref Rewards كما سجّله `pref_registry`
/// المترجم في سجل البروفايل المحلي.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardsPrefRegistration {
    pub name: String,
    pub kind: &'static str,
    pub default_text: String,
}

struct RecordingRewardsRegistry<'a>(&'a mut Vec<RewardsPrefRegistration>);

impl PrefRegistryBoundary for RecordingRewardsRegistry<'_> {
    fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
        self.0.push(RewardsPrefRegistration {
            name: path.to_string(),
            kind: "boolean",
            default_text: default_value.to_string(),
        });
    }
    fn register_string_pref(&mut self, path: &str, default_value: &str) {
        self.0.push(RewardsPrefRegistration {
            name: path.to_string(),
            kind: "string",
            default_text: default_value.to_string(),
        });
    }
    fn register_time_delta_pref(&mut self, path: &str, default_value: Duration) {
        self.0.push(RewardsPrefRegistration {
            name: path.to_string(),
            kind: "time_delta",
            default_text: default_value.as_secs().to_string(),
        });
    }
    fn register_time_pref(&mut self, path: &str) {
        self.0.push(RewardsPrefRegistration {
            name: path.to_string(),
            kind: "time",
            default_text: String::new(),
        });
    }
    fn register_dictionary_pref(&mut self, path: &str) {
        self.0.push(RewardsPrefRegistration {
            name: path.to_string(),
            kind: "dictionary",
            default_text: String::new(),
        });
    }
    fn register_list_pref(&mut self, path: &str) {
        self.0.push(RewardsPrefRegistration {
            name: path.to_string(),
            kind: "list",
            default_text: String::new(),
        });
    }
    fn register_uint64_pref(&mut self, path: &str, default_value: u64) {
        self.0.push(RewardsPrefRegistration {
            name: path.to_string(),
            kind: "uint64",
            default_text: default_value.to_string(),
        });
    }
    fn register_integer_pref(&mut self, path: &str, default_value: i32) {
        self.0.push(RewardsPrefRegistration {
            name: path.to_string(),
            kind: "integer",
            default_text: default_value.to_string(),
        });
    }
    fn register_double_pref(&mut self, path: &str, default_value: f64) {
        self.0.push(RewardsPrefRegistration {
            name: path.to_string(),
            kind: "double",
            default_text: default_value.to_string(),
        });
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CosmeticOutcome {
    pub scriptlet_globals: String,
    pub stylesheet: String,
    pub vetted_search: bool,
    pub first_party: bool,
    pub picker_allowed: bool,
    pub bound_functions: Vec<&'static str>,
    pub platform: &'static str,
    pub origin: &'static str,
    pub procedural_key: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsOutcome {
    pub default_enabled: bool,
    pub publisher_locales: Vec<String>,
    pub minimal_locales: Vec<String>,
    pub user_enabled: UserEnabled,
    pub gate: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardsOutcome {
    pub media_platform: Option<String>,
    pub auto_contribute_supported: bool,
    pub features: RewardsFeatures,
    pub pref_names: [&'static str; 3],
    pub user_version: &'static str,
    pub gate: &'static str,
}

/// نتيجة ربط أعلام/منطقة Rewards عند فتح البروفايل
/// (موجة 15ج): `RewardsFlags` المحللة من سطر الأوامر
/// وقرار `is_unsupported_region` المترجم على OFAC
/// l10n؛ أي فعل خادمي بوابته خدمتنا المقابلة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardsEnvironmentOutcome {
    pub environment: Option<RewardsFlagEnvironment>,
    pub debug: bool,
    pub persist_logs: bool,
    pub country_code: String,
    /// `None` = دولة مجهولة فالحكم مجهول، لا ادعاء.
    pub unsupported_region: Option<bool>,
    pub gate: Wave7Gate,
}

/// حد `rewards_util` المحلي لقرار المنطقة وحده:
/// دولة locale المضيف وOFAC المترجم؛ بقية دوال الحد
/// (سياسة/feature) لا يستشيرها `is_unsupported_region`
/// في الأصل، وقيمها هنا افتراضيات معلنة لا قرارات.
struct LocalRewardsBoundary {
    country_code: String,
}

impl RewardsUtilBoundary for LocalRewardsBoundary {
    fn is_managed_preference(&self, _name: &str) -> bool {
        false
    }
    fn get_boolean(&self, _name: &str) -> bool {
        false
    }
    fn is_brave_rewards_feature_enabled(&self) -> bool {
        true
    }
    fn get_default_iso_country_code_string(&self) -> String {
        self.country_code.clone()
    }
    fn is_iso_country_code_ofac_sanctioned(&self, country_code: &str) -> bool {
        onyx_rust_l10n::is_iso_country_code_ofac_sanctioned(country_code)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeedreaderOutcome {
    pub readable_hint: bool,
    pub distillable: bool,
    pub distilling: bool,
    pub distilled: bool,
    pub view_original: bool,
    pub not_distillable: bool,
    pub feature: &'static str,
    pub pref: &'static str,
}
impl ProfileWave7 {
    /// قرار GPC لتنقل: سياسة مفروضة تحسم، وإلا مفتاح
    /// المستخدم؛ الترويسة Sec-GPC عند التفعيل فقط.
    pub fn on_privacy_navigation(
        &mut self,
        user_enabled: bool,
        policy: Option<bool>,
    ) -> (bool, Option<(&'static str, &'static str)>, &'static str) {
        let effective = gpc_effective(user_enabled, policy);
        debug_assert_eq!(GPC_PREF, K_GLOBAL_PRIVACY_CONTROL_ENABLED);
        (effective, gpc_header(effective), GPC_PREF)
    }

    pub fn on_cosmetic_navigation(
        &mut self,
        domain: &str,
        selectors: &[&str],
        provisional: bool,
    ) -> CosmeticOutcome {
        self.cosmetic_navigations += 1;
        let list = ListValue(
            selectors
                .iter()
                .map(|s| Value::String((*s).to_string()))
                .collect(),
        );
        CosmeticOutcome {
            scriptlet_globals: get_scriptlet_globals_script(false, false),
            stylesheet: stylesheet_from_selectors(&list),
            vetted_search: is_vetted_search_engine(domain, None),
            first_party: on_is_first_party(true, true),
            picker_allowed: should_launch_content_picker(provisional),
            bound_functions: bound_function_names(true),
            platform: get_platform(false),
            origin: K_SECURITY_ORIGIN,
            procedural_key: K_COSMETIC_RESOURCES_PROCEDURAL_ACTIONS,
        }
    }

    pub fn on_news_open(
        &mut self,
        language: &str,
        country: &str,
        channel_locales: &[&str],
        publishers: &[Publisher<'_>],
    ) -> NewsOutcome {
        self.news_opens += 1;
        let default_enabled = is_user_in_default_enabled_locale(language, country)
            && is_user_in_default_enabled_locale_with(language, || country);
        NewsOutcome {
            default_enabled,
            publisher_locales: get_publisher_locales(publishers)
                .into_iter()
                .map(str::to_string)
                .collect(),
            minimal_locales: get_minimal_locales_set(channel_locales, publishers)
                .into_iter()
                .map(str::to_string)
                .collect(),
            user_enabled: if default_enabled {
                UserEnabled::Enabled
            } else {
                UserEnabled::NotModified
            },
            gate: "NeedsOwnService",
        }
    }

    pub fn on_rewards_check(&mut self, publisher_id: &str, country: &str) -> RewardsOutcome {
        self.rewards_checks += 1;
        RewardsOutcome {
            media_platform: get_media_platform_from_publisher_id(publisher_id),
            auto_contribute_supported: is_auto_contribute_supported_for_country(country),
            features: RewardsFeatures::defaults(RewardsPlatform::Other, true, false),
            pref_names: [ENABLED, HIDE_BUTTON, USER_VERSION],
            user_version: CURRENT_USER_VERSION,
            gate: "NeedsOwnService",
        }
    }

    /// ربط أعلام/منطقة Rewards (موجة 15ج): يحفظ
    /// `RewardsFlags` المحللة عند حد الربط وينفّذ
    /// `is_unsupported_region` المترجمة على دولة
    /// locale وOFAC l10n. دولة فارغة = حكم مجهول.
    pub fn on_rewards_environment(
        &mut self,
        flags: RewardsFlags,
        country_code: &str,
    ) -> RewardsEnvironmentOutcome {
        self.rewards_flags = flags;
        self.rewards_country = country_code.to_ascii_uppercase();
        self.rewards_unsupported_region = if self.rewards_country.is_empty() {
            None
        } else {
            Some(is_unsupported_region(&LocalRewardsBoundary {
                country_code: self.rewards_country.clone(),
            }))
        };
        RewardsEnvironmentOutcome {
            environment: flags.environment,
            debug: flags.debug,
            persist_logs: flags.persist_logs,
            country_code: self.rewards_country.clone(),
            unsupported_region: self.rewards_unsupported_region,
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// آخر أعلام Rewards مربوطة وحكم منطقتها، لقراءة
    /// المضيف/الإعدادات بلا إعادة تحليل.
    pub fn rewards_environment_state(&self) -> (RewardsFlags, &str, Option<bool>) {
        (
            self.rewards_flags,
            &self.rewards_country,
            self.rewards_unsupported_region,
        )
    }

    pub fn on_speedreader_navigation(
        &mut self,
        url: &str,
        desired: DistillState,
    ) -> SpeedreaderOutcome {
        let mut state = self.speedreader_state.unwrap_or(DistillState::Monostate);
        transit(&mut state, &desired);
        self.speedreader_state = Some(state);
        SpeedreaderOutcome {
            readable_hint: is_url_looks_readable(&Gurl::from_boundary_parts(
                url.starts_with("http"),
                true,
                url,
                "",
            )),
            distillable: is_distillable(&state),
            distilling: is_distilling(&state),
            distilled: is_distilled(&state),
            view_original: is_view_original(&state),
            not_distillable: is_not_distillable(&state),
            feature: SPEEDREADER_FEATURE_NAME,
            pref: K_SPEEDREADER_ENABLED,
        }
    }
}

mod ai_chat;
mod news_rewards;
mod wallet;
mod wave11a;
mod wave12;

pub use ai_chat::*;
pub use news_rewards::*;
pub use wallet::*;
pub use wave11a::*;
pub use wave12::*;

mod persistence;
#[cfg(test)]
mod tests;
