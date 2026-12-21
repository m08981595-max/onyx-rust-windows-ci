//! موجة 13أ: توصيل إنتاجي لوحدات wallet/news/ads/
//! ai-chat الجديدة (cardano_address/f4_jumble و
//! initialization_promise/brave_news_p3a ووحدات قاعدة
//! بيانات ads وrandom/string_conversions وثوابت/
//! أدوات/أنواع متصفح المساعد) عبر خدمة بروفايل
//! خاصة بالموجة بأحداث حقيقية من LinkedCrates.
//! قرارات محلية فقط؛ أي فعل خادمي (رصيد/إرسال
//! Cardano، جلب لغة/خلاصات News، تنفيذ قاعدة بيانات
//! Ads عند مديرها، نموذج/بحث المساعد الخادمي)
//! بوابته NeedsOwnService، بلا وجهات/مفاتيح Brave،
//! وبلا VPN/Sync/News server (SPEC بند 40: الأخبار
//! ملغاة كخدمة والمنطق المحلي خلف بوابة، وP3A
//! تسجيل محلي لا يُرسل).

use std::collections::BTreeMap;

use onyx_rust_ai_chat::browser_utils::AiChatPrefsBoundary;
use onyx_rust_news::brave_news_p3a::{NewsMetrics, NewsMetricsBoundary};
use onyx_rust_news::initialization_promise::InitializationPromise;
use onyx_rust_news::subscriptions_snapshot::SubscriptionsSnapshot;

/// بوابة typed لوحدات موجة 13أ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave13aGate {
    /// القرار المحلي جاهز والفعل الخادمي بلا مقابل
    /// عندنا بعد.
    NeedsOwnService,
    /// الميزة مطفأة بقرار/سياسة فلا فعل أصلًا.
    DisabledByDecision,
    /// مدخل محلي فاسد رفضته الوحدة المترجمة.
    InvalidInput,
}

/// حد قياسات News المحلي: prefs أسبوعية وbool وسجل
/// histograms على الجهاز فقط (بند 40-ج)، لا إرسال.
#[derive(Debug, Default)]
pub struct NewsLocalBoundary {
    pub enabled: bool,
    pub subscriptions: SubscriptionsSnapshot,
    weekly: BTreeMap<String, u64>,
    booleans: BTreeMap<String, bool>,
    pub last_session_unix_secs: i64,
    pub records: Vec<String>,
}

impl NewsMetricsBoundary for NewsLocalBoundary {
    fn is_enabled(&self) -> bool {
        self.enabled
    }
    fn subscriptions(&self) -> SubscriptionsSnapshot {
        self.subscriptions.clone()
    }
    fn weekly_add_delta(&mut self, pref_name: &str, delta: u64) {
        *self.weekly.entry(pref_name.to_string()).or_default() += delta;
    }
    fn weekly_sub_delta(&mut self, pref_name: &str, delta: u64) {
        let value = self.weekly.entry(pref_name.to_string()).or_default();
        *value = value.saturating_sub(delta);
    }
    fn weekly_sum(&self, pref_name: &str) -> u64 {
        self.weekly.get(pref_name).copied().unwrap_or(0)
    }
    fn get_boolean(&self, pref_name: &str) -> bool {
        self.booleans.get(pref_name).copied().unwrap_or(false)
    }
    fn set_boolean(&mut self, pref_name: &str, value: bool) {
        self.booleans.insert(pref_name.to_string(), value);
    }
    fn last_session_time_unix_secs(&self) -> i64 {
        self.last_session_unix_secs
    }
    fn record_feature_usage(&mut self) {
        self.records.push("feature_usage".to_string());
    }
    fn record_last_usage_time(&mut self, histogram_name: &str) {
        self.records.push(format!("last_usage:{histogram_name}"));
    }
    fn record_new_user_returning(&mut self, histogram_name: &str) {
        self.records.push(format!("new_user:{histogram_name}"));
    }
    fn record_histogram_boolean(&mut self, histogram_name: &str, value: bool) {
        self.records.push(format!("bool:{histogram_name}={value}"));
    }
    fn record_histogram_exact_linear(
        &mut self,
        histogram_name: &str,
        index: i32,
        exclusive_max: i32,
    ) {
        self.records
            .push(format!("bucket:{histogram_name}={index}/{exclusive_max}"));
    }
}

/// حد prefs المساعد المحلي.
#[derive(Debug, Default, Clone, Copy)]
pub struct AiChatLocalPrefs {
    pub enabled_by_policy_managed: bool,
    pub enabled_by_policy: bool,
    pub last_accepted_disclaimer_unix_secs: Option<i64>,
}

impl AiChatPrefsBoundary for AiChatLocalPrefs {
    fn is_enabled_by_policy_managed(&self) -> bool {
        self.enabled_by_policy_managed
    }
    fn enabled_by_policy(&self) -> bool {
        self.enabled_by_policy
    }
    fn last_accepted_disclaimer_unix_secs(&self) -> Option<i64> {
        self.last_accepted_disclaimer_unix_secs
    }
    fn set_last_accepted_disclaimer_unix_secs(&mut self, now_unix_secs: i64) {
        self.last_accepted_disclaimer_unix_secs = Some(now_unix_secs);
    }
    fn clear_last_accepted_disclaimer(&mut self) {
        self.last_accepted_disclaimer_unix_secs = None;
    }
}

/// حالة موجة 13أ داخل البروفايل: وعد تهيئة News
/// وقياساته المحلية وprefs المساعد وعدّادات فحص؛
/// لا أسرار ولا وجهات.
pub struct ProfileWave13a {
    pub wallet_checks: u64,
    pub news_events: u64,
    pub ads_events: u64,
    pub ai_chat_events: u64,
    news_initialization: InitializationPromise,
    news_metrics: Option<NewsMetrics>,
    pub news_boundary: NewsLocalBoundary,
    pub ai_chat_prefs: AiChatLocalPrefs,
}

impl Default for ProfileWave13a {
    fn default() -> Self {
        Self {
            wallet_checks: 0,
            news_events: 0,
            ads_events: 0,
            ai_chat_events: 0,
            // حد إعادة المحاولة كما اختبار الأصل (3).
            news_initialization: InitializationPromise::new(3),
            news_metrics: None,
            news_boundary: NewsLocalBoundary::default(),
            ai_chat_prefs: AiChatLocalPrefs::default(),
        }
    }
}

impl std::fmt::Debug for ProfileWave13a {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileWave13a")
            .field("wallet_checks", &self.wallet_checks)
            .field("news_events", &self.news_events)
            .field("ads_events", &self.ads_events)
            .field("ai_chat_events", &self.ai_chat_events)
            .field("news_records", &self.news_boundary.records.len())
            .finish_non_exhaustive()
    }
}

impl ProfileWave13a {
    /// قياسات News تُبنى كسولًا من حد البروفايل كما
    /// منشئ الأصل (was_enabled وعدد الخلاصات).
    pub(crate) fn news_metrics(&mut self) -> &mut NewsMetrics {
        if self.news_metrics.is_none() {
            self.news_metrics = Some(NewsMetrics::new(&self.news_boundary));
        }
        self.news_metrics.as_mut().expect("just built")
    }
}

mod ads_ai;
mod wallet_news;

pub use ads_ai::*;
pub use wallet_news::*;

#[cfg(test)]
mod tests;

// حفظ دائم (موجة 15ج): عدّادات الأحداث وحالة
// إخلاء مسؤولية المساعد وآخر جلسة News؛ وعد التهيئة
// وقياسات الجلسة حالة جلسة لا تُحفظ.
impl crate::profile_store::PersistedProfileService for ProfileWave13a {
    const SECTION: &'static str = "wave13a";

    fn export_persisted_state(&self) -> serde_json::Value {
        serde_json::json!({
            "wallet_checks": self.wallet_checks,
            "news_events": self.news_events,
            "ads_events": self.ads_events,
            "ai_chat_events": self.ai_chat_events,
            "ai_chat_enabled_by_policy_managed":
                self.ai_chat_prefs.enabled_by_policy_managed,
            "ai_chat_enabled_by_policy": self.ai_chat_prefs.enabled_by_policy,
            "ai_chat_last_accepted_disclaimer_unix_secs":
                self.ai_chat_prefs.last_accepted_disclaimer_unix_secs,
            "news_last_session_unix_secs":
                self.news_boundary.last_session_unix_secs,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_bool, state_i64, state_u64};
        let mut applied = 0;
        for (key, field) in [
            ("wallet_checks", &mut self.wallet_checks),
            ("news_events", &mut self.news_events),
            ("ads_events", &mut self.ads_events),
            ("ai_chat_events", &mut self.ai_chat_events),
        ] {
            if let Some(value) = state_u64(state, key) {
                *field = value;
                applied += 1;
            }
        }
        for (key, field) in [
            (
                "ai_chat_enabled_by_policy_managed",
                &mut self.ai_chat_prefs.enabled_by_policy_managed,
            ),
            (
                "ai_chat_enabled_by_policy",
                &mut self.ai_chat_prefs.enabled_by_policy,
            ),
        ] {
            if let Some(value) = state_bool(state, key) {
                *field = value;
                applied += 1;
            }
        }
        if state
            .get("ai_chat_last_accepted_disclaimer_unix_secs")
            .is_some()
        {
            self.ai_chat_prefs.last_accepted_disclaimer_unix_secs =
                state_i64(state, "ai_chat_last_accepted_disclaimer_unix_secs");
            applied += 1;
        }
        if let Some(value) = state_i64(state, "news_last_session_unix_secs") {
            self.news_boundary.last_session_unix_secs = value;
            applied += 1;
        }
        applied
    }
}
