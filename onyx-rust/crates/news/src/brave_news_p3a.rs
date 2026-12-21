// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قياسات News (P3A) — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/browser/brave_news_p3a.h`
//! - `components/brave_news/browser/brave_news_p3a.cc`
//!
//! أسماء الـhistograms ودلاؤها وترتيب التسجيل كما
//! الأصل حرفيًا. التسجيل عندنا محلي فقط ولا يُرسل
//! لأي وجهة (SPEC بند 40-ج: P3A يُسجَّل ويُجمَّع
//! ويُعرض ويُحذف على جهاز المستخدم وحده)؛ أسماء
//! `Brave.Today.*` مفاتيح تسجيل محلية من الأصل لا
//! وجهات شبكية. اختبارات أسفل الملف تعكس حالات
//! `brave_news_p3a_unittest.cc` على مستوى القرار
//! (دلاء/عتبات/ترتيب) بحدّ تسجيل مسجِّل.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService` و`BraveNewsPrefManager` و
//!   `WeeklyStorage` و`p3a_utils` حدود في
//!   [`NewsMetricsBoundary`]: prefs أسبوعية وbool
//!   ووقت آخر جلسة وقرارات استعمال الميزة
//!   (`RecordFeatureUsage`/`LastUsageTime`/
//!   `NewUserReturning` من `p3a_utils/feature_usage`
//!   غير مترجمة في هذا الكريت) تصل من المضيف،
//!   والـhistograms تخرج إليه بفهرس دلو محسوب هنا
//!   كما `p3a_utils::BucketIndex` (lower_bound).
//! - `base::Time::Now()` مدخل `now_unix_secs`، و
//!   `WallClockTimer` اليومي أثر مرجع من
//!   [`NewsMetrics::record_at_init`] (ثواني حتى
//!   التقرير التالي) يجدوله المضيف.
//! - فرق عدد الخلاصات المباشرة في الأصل طرح
//!   `size_t` يلتف عند النقصان ثم يتحول إلى `int`؛
//!   هنا فرق `i64` بنفس القيمة العملية (±1 عادة)
//!   بلا التفاف، وهو اختلاف موثق لا سلوك مقصود
//!   في الأصل.

use std::collections::BTreeMap;

use crate::p3a_pref_names;
use crate::subscriptions_snapshot::SubscriptionsSnapshot;

/// يقابل `brave_news::p3a::ActionType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionType {
    CardView,
    CardVisit,
    SidebarFilterUsage,
}

/// يقابل `brave_news::p3a::SubscribeType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubscribeType {
    Channels,
    Publishers,
}

pub const K_WEEKLY_SESSION_COUNT_HISTOGRAM_NAME: &str = "Brave.Today.WeeklySessionCount";
pub const K_TOTAL_CARD_VIEWS_HISTOGRAM_NAME: &str = "Brave.Today.WeeklyTotalCardViews";
pub const K_DIRECT_FEEDS_TOTAL_HISTOGRAM_NAME: &str = "Brave.Today.DirectFeedsTotal.3";
pub const K_WEEKLY_ADDED_DIRECT_FEEDS_HISTOGRAM_NAME: &str =
    "Brave.Today.WeeklyAddedDirectFeedsCount";
pub const K_LAST_USAGE_TIME_HISTOGRAM_NAME: &str = "Brave.Today.LastUsageTime";
pub const K_NEW_USER_RETURNING_HISTOGRAM_NAME: &str = "Brave.Today.NewUserReturning";
pub const K_TOTAL_CARD_CLICKS_HISTOGRAM_NAME: &str = "Brave.Today.WeeklyTotalCardClicks";
pub const K_SIDEBAR_FILTER_USAGE_HISTOGRAM_NAME: &str = "Brave.Today.SidebarFilterUsages";
pub const K_CLICK_CARD_DEPTH_HISTOGRAM_NAME: &str = "Brave.Today.ClickCardDepth";
pub const K_CHANNEL_COUNT_HISTOGRAM_NAME: &str = "Brave.Today.ChannelCount.2";
pub const K_PUBLISHER_COUNT_HISTOGRAM_NAME: &str = "Brave.Today.PublisherCount.2";
pub const K_IS_ENABLED_HISTOGRAM_NAME: &str = "Brave.Today.IsEnabled";
pub const K_ENABLED_SETTING_HISTOGRAM_NAME: &str = "Brave.Today.EnabledSetting";
pub const K_USAGE_MONTHLY_HISTOGRAM_NAME: &str = "Brave.Today.UsageMonthly";
pub const K_USAGE_DAILY_HISTOGRAM_NAME: &str = "Brave.Today.UsageDaily";

const K_CARD_VIEW_BUCKETS: [i32; 7] = [0, 1, 10, 20, 40, 80, 100];
const K_CARD_CLICK_BUCKETS: [i32; 6] = [2, 5, 10, 15, 20, 25];
const K_SIDEBAR_FILTER_USAGE_BUCKETS: [i32; 4] = [1, 4, 7, 10];
const K_CLICK_CARD_DEPTH_BUCKETS: [i32; 5] = [3, 6, 10, 15, 20];
const K_SUBSCRIPTION_COUNT_BUCKETS: [i32; 5] = [0, 1, 4, 8, 13];
const K_CARD_CLICK_DEPTH_METRIC_THRESHOLD: u64 = 5;
const K_MONTHLY_USER_TIME_THRESHOLD_SECS: i64 = 30 * 24 * 60 * 60;
const K_REPORT_INTERVAL_SECS: i64 = 24 * 60 * 60;

const K_ALL_ACTION_TYPES: [ActionType; 3] = [
    ActionType::CardView,
    ActionType::CardVisit,
    ActionType::SidebarFilterUsage,
];
const K_ALL_SUBSCRIPTION_TYPES: [SubscribeType; 2] =
    [SubscribeType::Channels, SubscribeType::Publishers];

/// يقابل `p3a_utils::BucketIndex`: أول دلو أكبر من أو
/// يساوي القيمة (lower_bound).
pub fn bucket_index(buckets: &[i32], value: i32) -> i32 {
    debug_assert!(value >= 0, "DCHECK_GE(value, 0)");
    buckets.partition_point(|&bucket| bucket < value) as i32
}

/// حد المضيف: prefs ومدير اشتراكات وتخزين أسبوعي
/// وتسجيل histograms محلي (انظر رأس الوحدة).
pub trait NewsMetricsBoundary {
    /// `pref_manager_->IsEnabled()`.
    fn is_enabled(&self) -> bool;
    /// `pref_manager_->GetSubscriptions()`.
    fn subscriptions(&self) -> SubscriptionsSnapshot;
    /// `WeeklyStorage::AddDelta`.
    fn weekly_add_delta(&mut self, pref_name: &str, delta: u64);
    /// `WeeklyStorage::SubDelta`.
    fn weekly_sub_delta(&mut self, pref_name: &str, delta: u64);
    /// `WeeklyStorage::GetWeeklySum`.
    fn weekly_sum(&self, pref_name: &str) -> u64;
    /// `prefs_->GetBoolean`.
    fn get_boolean(&self, pref_name: &str) -> bool;
    /// `prefs_->SetBoolean`.
    fn set_boolean(&mut self, pref_name: &str, value: bool);
    /// `prefs_->GetTime(kBraveNewsLastSessionTime)`
    /// بثواني Unix؛ الصفر هو الوقت الفارغ في الأصل.
    fn last_session_time_unix_secs(&self) -> i64;
    /// `p3a_utils::RecordFeatureUsage(prefs,
    /// kBraveNewsFirstSessionTime,
    /// kBraveNewsLastSessionTime)`.
    fn record_feature_usage(&mut self);
    /// `p3a_utils::RecordFeatureLastUsageTimeMetric`.
    fn record_last_usage_time(&mut self, histogram_name: &str);
    /// `p3a_utils::RecordFeatureNewUserReturning`.
    fn record_new_user_returning(&mut self, histogram_name: &str);
    /// `UMA_HISTOGRAM_BOOLEAN` محليًا.
    fn record_histogram_boolean(&mut self, histogram_name: &str, value: bool);
    /// `base::UmaHistogramExactLinear(name, index,
    /// buckets + 1)` محليًا؛ الفهرس محسوب هنا.
    fn record_histogram_exact_linear(
        &mut self,
        histogram_name: &str,
        index: i32,
        exclusive_max: i32,
    );
}

fn record_to_histogram_bucket(
    boundary: &mut dyn NewsMetricsBoundary,
    histogram_name: &str,
    buckets: &[i32],
    value: i32,
) {
    boundary.record_histogram_exact_linear(
        histogram_name,
        bucket_index(buckets, value),
        buckets.len() as i32 + 1,
    );
}

fn record_general_usage(boundary: &mut dyn NewsMetricsBoundary) {
    boundary.record_histogram_boolean(K_USAGE_MONTHLY_HISTOGRAM_NAME, true);
    boundary.record_histogram_boolean(K_USAGE_DAILY_HISTOGRAM_NAME, true);
}

/// يقابل `brave_news::p3a::NewsMetrics`.
#[derive(Debug, Clone)]
pub struct NewsMetrics {
    was_enabled: bool,
    direct_feed_count: usize,
    subscription_counts: BTreeMap<SubscribeType, usize>,
}

impl NewsMetrics {
    /// `was_enabled` وعدد الخلاصات المباشرة من حد
    /// المضيف كما منشئ الأصل.
    pub fn new(boundary: &dyn NewsMetricsBoundary) -> Self {
        Self {
            was_enabled: boundary.is_enabled(),
            direct_feed_count: boundary.subscriptions().direct_feeds().len(),
            subscription_counts: BTreeMap::new(),
        }
    }

    /// يقابل `RecordAtInit`؛ يرجع ثواني حتى التقرير
    /// التالي (`kReportInterval` يوم) ليجدوله المضيف.
    pub fn record_at_init(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        now_unix_secs: i64,
    ) -> i64 {
        boundary.record_histogram_boolean(K_ENABLED_SETTING_HISTOGRAM_NAME, boundary.is_enabled());

        self.record_last_usage_time(boundary);
        self.record_new_user_returning(boundary);

        self.record_direct_feeds_total(boundary, now_unix_secs);
        self.record_weekly_added_direct_feeds_count(boundary, 0);
        self.record_weekly_session_count(boundary, false);

        for action in K_ALL_ACTION_TYPES {
            self.record_total_action_count(boundary, action, 0);
        }
        self.record_visit_card_depth(boundary, 0);

        if boundary.is_enabled() {
            boundary.set_boolean(p3a_pref_names::BRAVE_NEWS_WAS_EVER_ENABLED, true);
        }

        K_REPORT_INTERVAL_SECS
    }

    pub fn record_at_session_start(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        now_unix_secs: i64,
    ) {
        boundary.record_feature_usage();

        self.record_last_usage_time(boundary);
        self.record_new_user_returning(boundary);
        record_general_usage(boundary);
        self.record_direct_feeds_total(boundary, now_unix_secs);

        for subscribe_type in K_ALL_SUBSCRIPTION_TYPES {
            self.record_total_subscribed_count(boundary, subscribe_type, None, now_unix_secs);
        }

        self.record_weekly_session_count(boundary, true);
    }

    pub fn record_total_action_count(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        action: ActionType,
        count_delta: u64,
    ) {
        let pref_name = match action {
            ActionType::CardView => p3a_pref_names::BRAVE_NEWS_TOTAL_CARD_VIEWS,
            ActionType::CardVisit => p3a_pref_names::BRAVE_NEWS_TOTAL_CARD_VISITS,
            ActionType::SidebarFilterUsage => {
                p3a_pref_names::BRAVE_NEWS_TOTAL_SIDEBAR_FILTER_USAGES
            }
        };

        boundary.weekly_add_delta(pref_name, count_delta);
        let total = boundary.weekly_sum(pref_name);

        if total == 0 && action != ActionType::CardView {
            // Only report 0 for the card views metric.
            return;
        }

        match action {
            ActionType::CardView => record_to_histogram_bucket(
                boundary,
                K_TOTAL_CARD_VIEWS_HISTOGRAM_NAME,
                &K_CARD_VIEW_BUCKETS,
                total as i32,
            ),
            ActionType::CardVisit => record_to_histogram_bucket(
                boundary,
                K_TOTAL_CARD_CLICKS_HISTOGRAM_NAME,
                &K_CARD_CLICK_BUCKETS,
                total as i32,
            ),
            ActionType::SidebarFilterUsage => record_to_histogram_bucket(
                boundary,
                K_SIDEBAR_FILTER_USAGE_HISTOGRAM_NAME,
                &K_SIDEBAR_FILTER_USAGE_BUCKETS,
                total as i32,
            ),
        }
    }

    pub fn record_visit_card_depth(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        new_visit_card_depth: u32,
    ) {
        let total_visits = boundary.weekly_sum(p3a_pref_names::BRAVE_NEWS_TOTAL_CARD_VISITS);

        if new_visit_card_depth > 0 {
            boundary.weekly_add_delta(
                p3a_pref_names::BRAVE_NEWS_VISIT_DEPTH_SUM,
                u64::from(new_visit_card_depth),
            );
        }

        if total_visits < K_CARD_CLICK_DEPTH_METRIC_THRESHOLD {
            // Do not report if below defined threshold in
            // the question.
            return;
        }

        let depth_sum = boundary.weekly_sum(p3a_pref_names::BRAVE_NEWS_VISIT_DEPTH_SUM);
        let average = (depth_sum as f64 / total_visits as f64) as i32;

        record_to_histogram_bucket(
            boundary,
            K_CLICK_CARD_DEPTH_HISTOGRAM_NAME,
            &K_CLICK_CARD_DEPTH_BUCKETS,
            average,
        );
    }

    /// يقابل `OnConfigChanged`.
    pub fn on_config_changed(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        now_unix_secs: i64,
    ) {
        if self.was_enabled == boundary.is_enabled() {
            return;
        }
        self.was_enabled = boundary.is_enabled();
        self.record_feature_enabled_change(boundary);

        // Get initial publisher count, which should be 0.
        self.on_publishers_changed(boundary, now_unix_secs);
    }

    /// يقابل `OnPublishersChanged`.
    pub fn on_publishers_changed(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        now_unix_secs: i64,
    ) {
        let subscriptions = boundary.subscriptions();
        self.record_total_subscribed_count(
            boundary,
            SubscribeType::Publishers,
            Some(subscriptions.enabled_publishers().len()),
            now_unix_secs,
        );

        // If the number of direct publishers has changed,
        // record the total and the delta.
        let direct_publishers_delta =
            subscriptions.direct_feeds().len() as i64 - self.direct_feed_count as i64;
        if direct_publishers_delta != 0 {
            self.record_direct_feeds_total(boundary, now_unix_secs);
            self.record_weekly_added_direct_feeds_count(boundary, direct_publishers_delta as i32);
            self.direct_feed_count =
                (self.direct_feed_count as i64 + direct_publishers_delta) as usize;
        }
    }

    /// يقابل `OnChannelsChanged`.
    pub fn on_channels_changed(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        now_unix_secs: i64,
    ) {
        let subscriptions = boundary.subscriptions();
        let mut distinct_channels = std::collections::BTreeSet::new();
        for channels in subscriptions.channels().values() {
            distinct_channels.extend(channels.iter().cloned());
        }
        self.record_total_subscribed_count(
            boundary,
            SubscribeType::Channels,
            Some(distinct_channels.len()),
            now_unix_secs,
        );
    }

    fn record_feature_enabled_change(&mut self, boundary: &mut dyn NewsMetricsBoundary) {
        let enabled = boundary.is_enabled();
        boundary.record_histogram_boolean(K_ENABLED_SETTING_HISTOGRAM_NAME, enabled);

        let was_ever_enabled = boundary.get_boolean(p3a_pref_names::BRAVE_NEWS_WAS_EVER_ENABLED);
        if !enabled && !was_ever_enabled {
            // If the user clicked "no thanks" on the NTP,
            // then we don't want to record this as an
            // opt-out, since they were never opted in.
            return;
        }

        boundary.set_boolean(p3a_pref_names::BRAVE_NEWS_WAS_EVER_ENABLED, true);
        boundary.record_histogram_boolean(K_IS_ENABLED_HISTOGRAM_NAME, enabled);
    }

    fn record_total_subscribed_count(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        subscribe_type: SubscribeType,
        total: Option<usize>,
        now_unix_secs: i64,
    ) {
        if let Some(total) = total {
            self.subscription_counts.insert(subscribe_type, total);
        }

        let histogram_name = match subscribe_type {
            SubscribeType::Channels => K_CHANNEL_COUNT_HISTOGRAM_NAME,
            SubscribeType::Publishers => K_PUBLISHER_COUNT_HISTOGRAM_NAME,
        };

        if !self.is_monthly_active_user(boundary, now_unix_secs) {
            // Only report for active users in the past month.
            return;
        }

        if let Some(&count) = self.subscription_counts.get(&subscribe_type) {
            record_to_histogram_bucket(
                boundary,
                histogram_name,
                &K_SUBSCRIPTION_COUNT_BUCKETS,
                count as i32,
            );
        }
    }

    fn record_direct_feeds_total(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        now_unix_secs: i64,
    ) {
        if !self.is_monthly_active_user(boundary, now_unix_secs) {
            // Only report for active users in the past month.
            return;
        }

        let feed_count = boundary.subscriptions().direct_feeds().len();
        record_to_histogram_bucket(
            boundary,
            K_DIRECT_FEEDS_TOTAL_HISTOGRAM_NAME,
            &K_SUBSCRIPTION_COUNT_BUCKETS,
            feed_count as i32,
        );
    }

    fn record_weekly_added_direct_feeds_count(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        change: i32,
    ) {
        const K_BUCKETS: [i32; 7] = [0, 1, 2, 3, 4, 5, 10];
        let weekly_total = self.add_to_weekly_storage_and_get_sum(
            boundary,
            p3a_pref_names::BRAVE_NEWS_WEEKLY_ADDED_DIRECT_FEEDS_COUNT,
            change,
        );

        record_to_histogram_bucket(
            boundary,
            K_WEEKLY_ADDED_DIRECT_FEEDS_HISTOGRAM_NAME,
            &K_BUCKETS,
            weekly_total as i32,
        );
    }

    fn add_to_weekly_storage_and_get_sum(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        pref_name: &str,
        change: i32,
    ) -> u64 {
        if change > 0 {
            boundary.weekly_add_delta(pref_name, 1);
        } else if change < 0 {
            boundary.weekly_sub_delta(pref_name, 1);
        }
        boundary.weekly_sum(pref_name)
    }

    fn is_monthly_active_user(
        &self,
        boundary: &dyn NewsMetricsBoundary,
        now_unix_secs: i64,
    ) -> bool {
        now_unix_secs - boundary.last_session_time_unix_secs() < K_MONTHLY_USER_TIME_THRESHOLD_SECS
    }

    fn record_last_usage_time(&mut self, boundary: &mut dyn NewsMetricsBoundary) {
        boundary.record_last_usage_time(K_LAST_USAGE_TIME_HISTOGRAM_NAME);
    }

    fn record_new_user_returning(&mut self, boundary: &mut dyn NewsMetricsBoundary) {
        boundary.record_new_user_returning(K_NEW_USER_RETURNING_HISTOGRAM_NAME);
    }

    fn record_weekly_session_count(
        &mut self,
        boundary: &mut dyn NewsMetricsBoundary,
        is_add: bool,
    ) {
        // Track how many times in the past week user has
        // scrolled to Brave News.
        const K_BUCKETS: [i32; 8] = [0, 1, 3, 7, 12, 18, 25, 1000];
        let total_session_count = self.add_to_weekly_storage_and_get_sum(
            boundary,
            p3a_pref_names::BRAVE_NEWS_WEEKLY_SESSION_COUNT,
            i32::from(is_add),
        );
        record_to_histogram_bucket(
            boundary,
            K_WEEKLY_SESSION_COUNT_HISTOGRAM_NAME,
            &K_BUCKETS,
            total_session_count as i32,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    #[derive(Default)]
    struct RecordingBoundary {
        enabled: bool,
        subscriptions: SubscriptionsSnapshot,
        weekly: BTreeMap<String, u64>,
        booleans: BTreeMap<String, bool>,
        last_session: i64,
        records: Vec<String>,
    }

    impl NewsMetricsBoundary for RecordingBoundary {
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
            self.last_session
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

    fn boundary(enabled: bool, now: i64) -> RecordingBoundary {
        RecordingBoundary {
            enabled,
            last_session: now,
            ..Default::default()
        }
    }

    /// دلاء `p3a_utils::BucketIndex` كما الأصل.
    #[test]
    fn bucket_index_is_lower_bound() {
        assert_eq!(bucket_index(&K_CARD_VIEW_BUCKETS, 0), 0);
        assert_eq!(bucket_index(&K_CARD_VIEW_BUCKETS, 1), 1);
        assert_eq!(bucket_index(&K_CARD_VIEW_BUCKETS, 2), 2);
        assert_eq!(bucket_index(&K_CARD_VIEW_BUCKETS, 100), 6);
        assert_eq!(bucket_index(&K_CARD_VIEW_BUCKETS, 101), 7);
    }

    /// يعكس `TestWeeklySessionCountBasic` و
    /// `TestGeneralUsage`: بدء جلسة يسجل الاستعمال
    /// العام وعدد الجلسات الأسبوعي بدلوه.
    #[test]
    fn session_start_records_general_usage_and_weekly_count() {
        let now = 1_767_225_600;
        let mut boundary = boundary(true, now);
        let mut metrics = NewsMetrics::new(&boundary);
        metrics.record_at_session_start(&mut boundary, now);
        assert!(boundary
            .records
            .contains(&format!("bool:{K_USAGE_MONTHLY_HISTOGRAM_NAME}=true")));
        assert!(boundary
            .records
            .contains(&format!("bool:{K_USAGE_DAILY_HISTOGRAM_NAME}=true")));
        // جلسة واحدة: دلاء [0,1,3,...] فهرس 1 من 9.
        assert!(boundary.records.contains(&format!(
            "bucket:{K_WEEKLY_SESSION_COUNT_HISTOGRAM_NAME}=1/9"
        )));
    }

    /// يعكس `TestTotalCardsViewed`: صفر المشاهدات
    /// يُسجَّل، وصفر النقرات/المرشح لا يُسجَّل.
    #[test]
    fn total_action_count_zero_rules() {
        let now = 1_767_225_600;
        let mut boundary = boundary(true, now);
        let mut metrics = NewsMetrics::new(&boundary);
        metrics.record_total_action_count(&mut boundary, ActionType::CardView, 0);
        metrics.record_total_action_count(&mut boundary, ActionType::CardVisit, 0);
        metrics.record_total_action_count(&mut boundary, ActionType::SidebarFilterUsage, 0);
        assert_eq!(
            boundary.records,
            vec![format!("bucket:{K_TOTAL_CARD_VIEWS_HISTOGRAM_NAME}=0/8")]
        );
        metrics.record_total_action_count(&mut boundary, ActionType::CardView, 10);
        assert!(boundary
            .records
            .contains(&format!("bucket:{K_TOTAL_CARD_VIEWS_HISTOGRAM_NAME}=2/8")));
    }

    /// عتبة عمق النقر: أقل من 5 زيارات لا تسجيل،
    /// وبعدها متوسط العمق بدلوه.
    #[test]
    fn visit_card_depth_threshold() {
        let now = 1_767_225_600;
        let mut boundary = boundary(true, now);
        let mut metrics = NewsMetrics::new(&boundary);
        metrics.record_visit_card_depth(&mut boundary, 4);
        assert!(boundary.records.is_empty());
        boundary
            .weekly
            .insert(p3a_pref_names::BRAVE_NEWS_TOTAL_CARD_VISITS.to_string(), 5);
        metrics.record_visit_card_depth(&mut boundary, 6);
        // مجموع العمق 10 على 5 زيارات = متوسط 2، دلاء
        // [3,6,10,15,20] فهرس 0.
        assert_eq!(
            boundary.records,
            vec![format!("bucket:{K_CLICK_CARD_DEPTH_HISTOGRAM_NAME}=0/6")]
        );
    }

    /// يعكس `TestIsEnabled`: إطفاء قبل أي تفعيل لا
    /// يُسجَّل opt-out، والتفعيل ثم الإطفاء يُسجَّلان.
    #[test]
    fn is_enabled_change_rules() {
        let now = 1_767_225_600;
        let mut boundary = boundary(true, now);
        let mut metrics = NewsMetrics::new(&boundary);
        boundary.enabled = false;
        metrics.on_config_changed(&mut boundary, now);
        assert!(boundary
            .records
            .contains(&format!("bool:{K_ENABLED_SETTING_HISTOGRAM_NAME}=false")));
        assert!(!boundary
            .records
            .iter()
            .any(|r| r.starts_with(&format!("bool:{K_IS_ENABLED_HISTOGRAM_NAME}"))));

        boundary.enabled = true;
        metrics.on_config_changed(&mut boundary, now);
        assert!(boundary
            .records
            .contains(&format!("bool:{K_IS_ENABLED_HISTOGRAM_NAME}=true")));
        boundary.enabled = false;
        metrics.on_config_changed(&mut boundary, now);
        assert!(boundary
            .records
            .contains(&format!("bool:{K_IS_ENABLED_HISTOGRAM_NAME}=false")));
    }

    /// يعكس `TestDirectFeedsTotal` و
    /// `TestWeeklyAddedDirectFeedsCount`: غير النشط
    /// شهريًا لا يُسجَّل له إجمالي، وزيادة خلاصة
    /// مباشرة تسجل الإجمالي والمضاف أسبوعيًا.
    #[test]
    fn direct_feeds_total_and_weekly_added() {
        let now = 1_767_225_600;
        let mut boundary = boundary(true, now - K_MONTHLY_USER_TIME_THRESHOLD_SECS);
        let mut metrics = NewsMetrics::new(&boundary);
        metrics.record_at_init(&mut boundary, now);
        assert!(!boundary
            .records
            .iter()
            .any(|r| r.contains(K_DIRECT_FEEDS_TOTAL_HISTOGRAM_NAME)));

        boundary.last_session = now;
        boundary.subscriptions = SubscriptionsSnapshot::new(
            BTreeSet::new(),
            BTreeSet::new(),
            vec![crate::subscriptions_snapshot::DirectFeed {
                id: "direct-1".to_string(),
                url: "https://direct.example.com/feed.xml".to_string(),
                title: "Direct".to_string(),
            }],
            BTreeMap::new(),
        );
        metrics.on_publishers_changed(&mut boundary, now);
        // خلاصة واحدة: دلاء اشتراك [0,1,4,8,13] فهرس 1.
        assert!(boundary
            .records
            .contains(&format!("bucket:{K_DIRECT_FEEDS_TOTAL_HISTOGRAM_NAME}=1/6")));
        assert!(boundary.records.contains(&format!(
            "bucket:{K_WEEKLY_ADDED_DIRECT_FEEDS_HISTOGRAM_NAME}=1/8"
        )));
    }

    /// قنوات مكررة عبر لغات تُحسب مميزة كما الأصل.
    #[test]
    fn channels_counted_distinct_across_locales() {
        let now = 1_767_225_600;
        let mut boundary = boundary(true, now);
        boundary.subscriptions = SubscriptionsSnapshot::new(
            BTreeSet::new(),
            BTreeSet::new(),
            Vec::new(),
            BTreeMap::from([
                (
                    "en_US".to_string(),
                    vec!["Tech".to_string(), "Sports".to_string()],
                ),
                ("ar_EG".to_string(), vec!["Tech".to_string()]),
            ]),
        );
        let mut metrics = NewsMetrics::new(&boundary);
        metrics.on_channels_changed(&mut boundary, now);
        // قناتان مميزتان: فهرس 2 في [0,1,4,8,13].
        assert_eq!(
            boundary.records,
            vec![format!("bucket:{K_CHANNEL_COUNT_HISTOGRAM_NAME}=2/6")]
        );
    }
}
