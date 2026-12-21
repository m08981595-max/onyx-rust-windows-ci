//! موجة 14أ: توصيل إنتاجي لوحدات wallet/news/ads/
//! ai-chat/rewards/account/ui الجديدة (eth_abi_utils
//! وbrave_news_pref_manager ووحدات وقت/مؤقّت Ads
//! وskills_metrics وقارئ بادئات/حالات/تهيئة Rewards
//! وتشفير/تدفقات الحساب وبيانات محتوى NTP المموّل)
//! عبر خدمة بروفايل خاصة بالموجة بأحداث حقيقية من
//! LinkedCrates. قرارات محلية فقط؛ أي فعل خادمي
//! (إرسال معاملة، جلب خلاصات/قائمة ناشرين، نموذج
//! مساعد، طلبات حساب، جلب مكوّن مموّل) بوابته
//! NeedsOwnService، بلا وجهات/مفاتيح Brave، وبلا
//! VPN/Sync/News server.

use std::collections::{BTreeMap, BTreeSet};

use onyx_rust_account::account_flow_helpers::AccountFlowBoundary;
use onyx_rust_account::brave_account_encryption::{AccountEncryptor, BraveAccountEncryption};
use onyx_rust_account::brave_account_mojom::VerificationIntent;
use onyx_rust_ads::time_formatting_util::AdsTimeFormattingBoundary;
use onyx_rust_ads::time_util::{AdsTimeBoundary, Exploded};
use onyx_rust_ads::timer::{AdsTimerBoundary, BackoffTimer};
use onyx_rust_ai_chat::skills_metrics::{SkillsMetrics, SkillsMetricsBoundary};
use onyx_rust_news::brave_news_pref_manager::{BraveNewsPrefManager, NewsPrefsBoundary};
use onyx_rust_news::pref_names::{PrefDict, PrefValue};
use onyx_rust_rewards::database_util::{PublisherStatus, RewardsResult};
use onyx_rust_rewards::initialization_manager::{
    InitializationBoundary, InitializationManager, InitializeHelperStep,
};
use onyx_rust_rewards::publisher_status_helper::PublisherStatusBoundary;
use onyx_rust_ui::ntp_sponsored_content_data::SponsoredContentBoundary;

/// بوابة typed لوحدات موجة 14أ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave14aGate {
    NeedsOwnService,
    DisabledByDecision,
    InvalidInput,
}

/// حدّ prefs News المحلي في البروفايل.
#[derive(Debug, Default)]
pub struct NewsLocalPrefs {
    booleans: BTreeMap<String, bool>,
    dicts: BTreeMap<String, PrefDict>,
    uuid_counter: u64,
    pub now_value: String,
}

impl NewsPrefsBoundary for NewsLocalPrefs {
    fn get_boolean(&self, pref_name: &str) -> bool {
        self.booleans.get(pref_name).copied().unwrap_or(false)
    }
    fn set_boolean(&mut self, pref_name: &str, value: bool) {
        self.booleans.insert(pref_name.to_string(), value);
    }
    fn get_dict(&self, pref_name: &str) -> PrefDict {
        self.dicts.get(pref_name).cloned().unwrap_or_default()
    }
    fn update_dict(&mut self, pref_name: &str, update: &mut dyn FnMut(&mut PrefDict)) {
        update(self.dicts.entry(pref_name.to_string()).or_default());
    }
    fn disabled_by_policy_is_managed(&self) -> bool {
        false
    }
    fn disabled_by_policy(&self) -> bool {
        false
    }
    fn now_value(&self) -> PrefValue {
        PrefValue::Other(self.now_value.clone())
    }
    fn generate_uuid(&mut self) -> String {
        self.uuid_counter += 1;
        format!("00000000-0000-4000-8000-{:012}", self.uuid_counter)
    }
}

/// حدّ وقت/تنسيق/مؤقّت Ads المحلي (UTC حتى يصل
/// حدّ منطقة المضيف الزمنية؛ القرارات نفسها).
#[derive(Debug, Default)]
pub struct AdsLocalBoundary {
    pub now_ms: i64,
    pub scheduled_fire_times: Vec<i64>,
}

fn explode_utc(unix_ms: i64) -> Exploded {
    let days = unix_ms.div_euclid(86_400_000);
    let mut rem = unix_ms.rem_euclid(86_400_000);
    let hour = rem / 3_600_000;
    rem %= 3_600_000;
    let minute = rem / 60_000;
    rem %= 60_000;
    let second = rem / 1000;
    let millisecond = rem % 1000;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    Exploded {
        year: year as i32,
        month: month as i32,
        day_of_month: day as i32,
        hour: hour as i32,
        minute: minute as i32,
        second: second as i32,
        millisecond: millisecond as i32,
    }
}

impl AdsTimeBoundary for AdsLocalBoundary {
    fn now_unix_ms(&self) -> i64 {
        self.now_ms
    }
    fn local_explode(&self, unix_ms: i64) -> Exploded {
        explode_utc(unix_ms)
    }
    fn utc_explode(&self, unix_ms: i64) -> Exploded {
        explode_utc(unix_ms)
    }
    fn local_midnight(&self, unix_ms: i64) -> i64 {
        unix_ms.div_euclid(86_400_000) * 86_400_000
    }
}

impl AdsTimeFormattingBoundary for AdsLocalBoundary {
    fn format_friendly_date_and_time(&self, unix_ms: i64) -> String {
        let exploded = explode_utc(unix_ms);
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            exploded.year,
            exploded.month,
            exploded.day_of_month,
            exploded.hour,
            exploded.minute,
            exploded.second
        )
    }
    fn format_duration_with_seconds(&self, delta: std::time::Duration) -> Option<String> {
        let secs = delta.as_secs();
        Some(format!(
            "{} hours, {} minutes, {} seconds",
            secs / 3600,
            (secs % 3600) / 60,
            secs % 60
        ))
    }
    fn format_time_of_day_with_milliseconds(&self, unix_ms: i64) -> String {
        let exploded = explode_utc(unix_ms);
        format!(
            "{:02}:{:02}:{:02}.{:03}",
            exploded.hour, exploded.minute, exploded.second, exploded.millisecond
        )
    }
}

impl AdsTimerBoundary for AdsLocalBoundary {
    fn now_unix_ms(&self) -> i64 {
        self.now_ms
    }
    fn rand_double(&mut self) -> f64 {
        // حدّ محلي حتمي حتى يصل مصدر عشوائية المضيف:
        // عامل اهتزاز 1.0.
        0.5
    }
    fn schedule(&mut self, fire_at_unix_ms: i64, _task: Box<dyn FnOnce()>) {
        self.scheduled_fire_times.push(fire_at_unix_ms);
    }
    fn cancel(&mut self) {}
}

/// حدّ قياسات مهارات المساعد المحلي.
#[derive(Debug, Default)]
pub struct SkillsLocalBoundary {
    pub now_ms: i64,
    pub week_chat_count: u64,
    pub skills_count: usize,
    storage: BTreeMap<String, u64>,
    skills_used: BTreeMap<String, Option<i64>>,
    pub records: Vec<String>,
    pub last_engagement_ms: Option<i64>,
}

impl SkillsMetricsBoundary for SkillsLocalBoundary {
    fn week_chat_count(&self) -> u64 {
        self.week_chat_count
    }
    fn conversation_start_time_unix_ms(&self, _conversation_uuid: &str) -> i64 {
        self.now_ms - 120_000
    }
    fn now_unix_ms(&self) -> i64 {
        self.now_ms
    }
    fn local_midnight_unix_ms(&self, unix_ms: i64) -> i64 {
        unix_ms.div_euclid(86_400_000) * 86_400_000
    }
    fn local_midnight_with_offset_unix_ms(&self, unix_ms: i64, days: i64) -> i64 {
        self.local_midnight_unix_ms(unix_ms) + days * 86_400_000
    }
    fn storage_add_delta(&mut self, pref_name: &str, delta: u64) {
        *self.storage.entry(pref_name.to_string()).or_default() += delta;
    }
    fn storage_sub_delta(&mut self, pref_name: &str, delta: u64) {
        let value = self.storage.entry(pref_name.to_string()).or_default();
        *value = value.saturating_sub(delta);
    }
    fn storage_weekly_sum(&self, pref_name: &str) -> u64 {
        self.storage.get(pref_name).copied().unwrap_or(0)
    }
    fn storage_monthly_sum(&self, pref_name: &str) -> u64 {
        self.storage.get(pref_name).copied().unwrap_or(0)
    }
    fn storage_period_sum(&self, pref_name: &str, _from: i64, _to: i64) -> u64 {
        self.storage.get(pref_name).copied().unwrap_or(0)
    }
    fn skills_used_dict(&self) -> BTreeMap<String, Option<i64>> {
        self.skills_used.clone()
    }
    fn set_skills_used(&mut self, shortcut: &str, now_unix_ms: i64) {
        self.skills_used
            .insert(shortcut.to_string(), Some(now_unix_ms));
    }
    fn remove_skills_used(&mut self, shortcut: &str) {
        self.skills_used.remove(shortcut);
    }
    fn skills_count(&self) -> usize {
        self.skills_count
    }
    fn set_last_engagement_time(&mut self, now_unix_ms: i64) {
        self.last_engagement_ms = Some(now_unix_ms);
    }
    fn record_feature_last_usage_time(&mut self, _pref_name: &str, histogram_name: &str) {
        self.records.push(format!("last_usage:{histogram_name}"));
    }
    fn record_histogram_bucket(
        &mut self,
        histogram_name: &str,
        bucket_index: i64,
        exclusive_max: i64,
    ) {
        self.records.push(format!(
            "bucket:{histogram_name}={bucket_index}/{exclusive_max}"
        ));
    }
    fn record_histogram_enumeration(&mut self, histogram_name: &str, value: i32) {
        self.records.push(format!("enum:{histogram_name}={value}"));
    }
}

/// حدّ تهيئة/حالات Rewards المحلي.
#[derive(Debug, Default)]
pub struct RewardsLocalBoundary {
    pub events: Vec<String>,
    pub expired_before: u64,
    pub prefix_store: BTreeSet<String>,
    pub server_status: Option<PublisherStatus>,
}

impl InitializationBoundary for RewardsLocalBoundary {
    fn log_error(&mut self, message: &str) {
        self.events.push(format!("error:{message}"));
    }
    fn database_initialize(&mut self) -> RewardsResult {
        self.events.push("database_initialize".to_string());
        RewardsResult::Ok
    }
    fn migrate_prefs(&mut self) {
        self.events.push("migrate_prefs".to_string());
    }
    fn initialize_helper(&mut self, step: InitializeHelperStep) {
        self.events.push(format!("helper:{step:?}"));
    }
    fn clear_all_notifications(&mut self) {
        self.events.push("clear_notifications".to_string());
    }
    fn finish_all_in_progress_contributions(&mut self) -> RewardsResult {
        self.events.push("finish_contributions".to_string());
        RewardsResult::Ok
    }
    fn database_close(&mut self) -> RewardsResult {
        self.events.push("database_close".to_string());
        RewardsResult::Ok
    }
}

impl PublisherStatusBoundary for RewardsLocalBoundary {
    fn should_fetch_server_publisher_info(
        &self,
        _status: PublisherStatus,
        updated_at: u64,
    ) -> bool {
        updated_at < self.expired_before
    }
    fn creator_prefix_store_contains(&mut self, publisher_key: &str) -> bool {
        self.prefix_store.contains(publisher_key)
    }
    fn get_server_publisher_status(&mut self, publisher_key: &str) -> PublisherStatus {
        self.events.push(format!("fetch_status:{publisher_key}"));
        self.server_status.unwrap_or(PublisherStatus::NotVerified)
    }
}

/// مشفّر حدّ محلي: عكس بايتات فقط لإثبات قرار
/// التغليف Base64؛ مشفّر نظام التشغيل الحقيقي عند
/// المضيف ولا يُدّعى تشفير هنا.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalBoundaryEncryptor;

impl AccountEncryptor for LocalBoundaryEncryptor {
    fn encrypt_string(&self, plain_text: &str) -> Option<Vec<u8>> {
        Some(plain_text.bytes().rev().collect())
    }
    fn decrypt_string(&self, encrypted: &[u8]) -> Option<String> {
        String::from_utf8(encrypted.iter().rev().copied().collect()).ok()
    }
}

/// حدّ تدفقات حساب محلي: إشعارات خادمية تُعدّ
/// مبوّبة ولا تُرسل، وكتابات حالة تُسجَّل بترتيبها.
#[derive(Debug, Default)]
pub struct AccountLocalBoundary {
    pub encrypted_auth_token: String,
    pub encrypted_verification_token: String,
    pub gated_notifications: u64,
    pub state_writes: Vec<String>,
}

impl AccountFlowBoundary for AccountLocalBoundary {
    fn encrypted_authentication_token(&self) -> String {
        self.encrypted_auth_token.clone()
    }
    fn encrypted_verification_token(&self, _intent: VerificationIntent) -> String {
        self.encrypted_verification_token.clone()
    }
    fn decrypt(&self, encrypted: &str) -> String {
        encrypted.strip_prefix("enc:").unwrap_or("").to_string()
    }
    fn send_unowned_logout_notification(&mut self, _bearer_token: &str) {
        // بوابة NeedsOwnService: لا إرسال هنا.
        self.gated_notifications += 1;
    }
    fn send_unowned_cancel_verification_notification(&mut self, _bearer_token: &str) {
        self.gated_notifications += 1;
    }
    fn set_logged_out(&mut self) {
        self.state_writes.push("set_logged_out".to_string());
    }
    fn clear_verification(&mut self) {
        self.state_writes.push("clear_verification".to_string());
    }
}

/// حدّ محتوى مموّل محلي.
#[derive(Debug, Default)]
pub struct SponsoredLocalBoundary {
    pub existing_paths: BTreeSet<String>,
    uuid_counter: u64,
    pub dumps: u64,
}

impl SponsoredContentBoundary for SponsoredLocalBoundary {
    fn path_exists(&self, path: &str) -> bool {
        self.existing_paths.contains(path)
    }
    fn generate_uuid(&mut self) -> String {
        self.uuid_counter += 1;
        format!("00000000-0000-4000-8000-{:012}", self.uuid_counter)
    }
    fn dump_will_be_not_reached(&mut self, _reason: &str) {
        self.dumps += 1;
    }
}

/// حالة موجة 14أ داخل البروفايل.
pub struct ProfileWave14a {
    pub wallet_events: u64,
    pub news_events: u64,
    pub ads_events: u64,
    pub ai_chat_events: u64,
    pub rewards_events: u64,
    pub account_events: u64,
    pub ui_events: u64,
    pub news_pref_manager: BraveNewsPrefManager<NewsLocalPrefs>,
    pub ads_boundary: AdsLocalBoundary,
    pub ads_backoff_timer: BackoffTimer<AdsLocalBoundary>,
    pub skills_metrics: SkillsMetrics<SkillsLocalBoundary>,
    pub rewards_initialization: InitializationManager<RewardsLocalBoundary>,
    pub account_encryption: BraveAccountEncryption<LocalBoundaryEncryptor>,
    pub account_boundary: AccountLocalBoundary,
    pub sponsored_boundary: SponsoredLocalBoundary,
}

impl Default for ProfileWave14a {
    fn default() -> Self {
        Self {
            wallet_events: 0,
            news_events: 0,
            ads_events: 0,
            ai_chat_events: 0,
            rewards_events: 0,
            account_events: 0,
            ui_events: 0,
            news_pref_manager: BraveNewsPrefManager::new(NewsLocalPrefs::default()),
            ads_boundary: AdsLocalBoundary::default(),
            ads_backoff_timer: BackoffTimer::new(AdsLocalBoundary::default()),
            skills_metrics: SkillsMetrics::new(SkillsLocalBoundary::default()),
            rewards_initialization: InitializationManager::new(RewardsLocalBoundary::default()),
            account_encryption: BraveAccountEncryption::new(LocalBoundaryEncryptor),
            account_boundary: AccountLocalBoundary::default(),
            sponsored_boundary: SponsoredLocalBoundary::default(),
        }
    }
}

impl std::fmt::Debug for ProfileWave14a {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileWave14a")
            .field("wallet_events", &self.wallet_events)
            .field("news_events", &self.news_events)
            .field("ads_events", &self.ads_events)
            .field("ai_chat_events", &self.ai_chat_events)
            .field("rewards_events", &self.rewards_events)
            .field("account_events", &self.account_events)
            .field("ui_events", &self.ui_events)
            .finish_non_exhaustive()
    }
}

mod ai_rewards_account_ui;
mod wallet_news_ads;

pub use ai_rewards_account_ui::*;
pub use wallet_news_ads::*;

#[cfg(test)]
mod tests;

// حفظ دائم (موجة 15ج): عدّادات أحداث الخدمة؛ حدود
// المؤقّتات/التهيئة حالة جلسة تُبنى من جديد عند
// الفتح فلا تُحفظ ولا تُدّعى مستعادة.
impl crate::profile_store::PersistedProfileService for ProfileWave14a {
    const SECTION: &'static str = "wave14a";

    fn export_persisted_state(&self) -> serde_json::Value {
        serde_json::json!({
            "wallet_events": self.wallet_events,
            "news_events": self.news_events,
            "ads_events": self.ads_events,
            "ai_chat_events": self.ai_chat_events,
            "rewards_events": self.rewards_events,
            "account_events": self.account_events,
            "ui_events": self.ui_events,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::state_u64;
        let mut applied = 0;
        for (key, field) in [
            ("wallet_events", &mut self.wallet_events),
            ("news_events", &mut self.news_events),
            ("ads_events", &mut self.ads_events),
            ("ai_chat_events", &mut self.ai_chat_events),
            ("rewards_events", &mut self.rewards_events),
            ("account_events", &mut self.account_events),
            ("ui_events", &mut self.ui_events),
        ] {
            if let Some(value) = state_u64(state, key) {
                *field = value;
                applied += 1;
            }
        }
        applied
    }
}
