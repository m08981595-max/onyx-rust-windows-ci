// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! قياسات مهارات المساعد (P3A) — ترجمة حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/ai_chat/core/browser/skills_metrics.h`
//! - `components/ai_chat/core/browser/skills_metrics.cc`
//!
//! باختبارات تعكس حالات `skills_metrics_unittest.cc`
//! (جلسات أسبوعية، نقطة دخول، متوسط مطالبات، نسبة
//! محادثات، مطالبات شهرية، مدة جلسة، عدد مهارات
//! ومستعملها). تسجيل محلي فقط بلا إرسال (بند 40-ج)؛
//! لا نموذج ولا وجهة خادمية هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `WeeklyStorage`/`MonthlyStorage` و`PrefService`
//!   و`p3a_utils` وUMA حدود مضيف في
//!   [`SkillsMetricsBoundary`] بأسماء prefs المترجمة
//!   سابقًا في [`crate::pref_names`] (بأسمائها
//!   `onyx.*` المعلنة هناك)؛ الدلاء وترتيب التسجيل
//!   وقرارات التخطي عند الصفر هنا حرفية، وفهرس
//!   الدلو محسوب كما `RecordToHistogramBucket`.
//! - `mojom::ConversationTurn` إسقاطه المستعمل:
//!   اختصار المهارة أو غيابها (`entry->skill`).
//! - `delegate_` في الأصل `CHECK` غير فارغ؛ هنا
//!   حدّ إلزامي في المنشئ بنفس القصد.
//! - طرح الضمني `prompt_count - explicit_count` في
//!   الأصل غير موقّع؛ محفوظ التفافًا صريحًا.

use std::collections::BTreeMap;

use crate::pref_names::{
    AI_CHAT_P3A_SESSION_DURATION_WITH_SKILL_STORAGE, AI_CHAT_P3A_SKILLS_EXPLICIT_SELECTION_STORAGE,
    AI_CHAT_P3A_SKILLS_LAST_ENGAGEMENT_TIME, AI_CHAT_P3A_SKILLS_PROMPT_COUNT_STORAGE,
    AI_CHAT_P3A_SKILLS_USED_STORAGE, AI_CHAT_P3A_SKILLS_WEEKLY_SESSIONS_STORAGE, AI_CHAT_SKILLS,
};

pub const K_SKILLS_WEEKLY_SESSIONS_HISTOGRAM_NAME: &str = "Brave.AIChat.SkillsWeeklySessions";
pub const K_SKILLS_ENTRY_POINT_HISTOGRAM_NAME: &str = "Brave.AIChat.SkillsEntryPoint";
pub const K_SKILL_AVG_PROMPTS_HISTOGRAM_NAME: &str = "Brave.AIChat.SkillAvgPrompts";
pub const K_PERCENT_CHATS_WITH_SKILL_HISTOGRAM_NAME: &str = "Brave.AIChat.PercentChatsWithSkill";
pub const K_SKILL_MONTHLY_PROMPTS_HISTOGRAM_NAME: &str = "Brave.AIChat.SkillMonthlyPrompts";
pub const K_SESSION_DURATION_WITH_SKILL_HISTOGRAM_NAME: &str =
    "Brave.AIChat.SessionDurationWithSkill";
pub const K_SKILLS_LAST_ENGAGEMENT_TIME_HISTOGRAM_NAME: &str =
    "Brave.AIChat.SkillsLastEngagementTime";
pub const K_SKILLS_COUNT_HISTOGRAM_NAME: &str = "Brave.AIChat.SkillsCount";
pub const K_SKILLS_USED_HISTOGRAM_NAME: &str = "Brave.AIChat.SkillsUsed";

/// يقابل تعداد `SkillsEntryPoint` الداخلي بقيمه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum SkillsEntryPoint {
    Implicit = 1,
    Explicit = 2,
}

const K_SKILLS_WEEKLY_SESSIONS_BUCKETS: &[i64] = &[0, 1, 5, 10, 20];
const K_SKILL_AVG_PROMPTS_BUCKETS: &[i64] = &[0, 3, 10, 20];
const K_PERCENT_CHATS_WITH_SKILL_BUCKETS: &[i64] = &[0, 25, 50, 75, 100];
const K_SKILL_MONTHLY_PROMPTS_BUCKETS: &[i64] = &[0, 1, 3, 10];
const K_SESSION_DURATION_WITH_SKILL_BUCKETS: &[i64] = &[1, 3, 10, 20];
const K_SKILLS_COUNT_BUCKETS: &[i64] = &[0, 3, 10, 20];
const K_SKILLS_USED_BUCKETS: &[i64] = &[0, 3, 10, 20];

/// تسجيلات `RegisterPrefs` بترتيب الأصل: نوع كل pref.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillsPrefKind {
    List,
    Time,
    Dictionary,
}

pub fn register_prefs() -> [(&'static str, SkillsPrefKind); 6] {
    [
        (
            AI_CHAT_P3A_SKILLS_WEEKLY_SESSIONS_STORAGE,
            SkillsPrefKind::List,
        ),
        (
            AI_CHAT_P3A_SKILLS_EXPLICIT_SELECTION_STORAGE,
            SkillsPrefKind::List,
        ),
        (
            AI_CHAT_P3A_SKILLS_PROMPT_COUNT_STORAGE,
            SkillsPrefKind::List,
        ),
        (
            AI_CHAT_P3A_SESSION_DURATION_WITH_SKILL_STORAGE,
            SkillsPrefKind::List,
        ),
        (
            AI_CHAT_P3A_SKILLS_LAST_ENGAGEMENT_TIME,
            SkillsPrefKind::Time,
        ),
        (AI_CHAT_P3A_SKILLS_USED_STORAGE, SkillsPrefKind::Dictionary),
    ]
}

/// إسقاط `mojom::ConversationTurn` المستعمل هنا.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConversationTurnSkill {
    pub skill_shortcut: Option<String>,
}

/// حدّ المضيف: تخزين فترات وprefs وتسجيل محلي ومفوَّض.
pub trait SkillsMetricsBoundary {
    /// يقابل `Delegate::GetWeekChatCount`.
    fn week_chat_count(&self) -> u64;
    /// يقابل `Delegate::GetConversationStartTime`
    /// بمللي Unix.
    fn conversation_start_time_unix_ms(&self, conversation_uuid: &str) -> i64;
    fn now_unix_ms(&self) -> i64;
    /// يقابل `now.LocalMidnight()`.
    fn local_midnight_unix_ms(&self, unix_ms: i64) -> i64;
    /// يقابل `now.LocalMidnightWithOffset(days)`.
    fn local_midnight_with_offset_unix_ms(&self, unix_ms: i64, days: i64) -> i64;
    /// يقابل `WeeklyStorage::AddDelta`/`MonthlyStorage::AddDelta`.
    fn storage_add_delta(&mut self, pref_name: &str, delta: u64);
    /// يقابل `WeeklyStorage::SubDelta`.
    fn storage_sub_delta(&mut self, pref_name: &str, delta: u64);
    /// يقابل `WeeklyStorage::GetWeeklySum`.
    fn storage_weekly_sum(&self, pref_name: &str) -> u64;
    /// يقابل `MonthlyStorage::GetMonthlySum`.
    fn storage_monthly_sum(&self, pref_name: &str) -> u64;
    /// يقابل `GetPeriodSumInTimeRange`.
    fn storage_period_sum(&self, pref_name: &str, from_unix_ms: i64, to_unix_ms: i64) -> u64;
    /// قاموس المهارات المستعملة: اختصار ← وقت أو
    /// قيمة غير زمنية (`ValueToTime` يفشل).
    fn skills_used_dict(&self) -> BTreeMap<String, Option<i64>>;
    fn set_skills_used(&mut self, shortcut: &str, now_unix_ms: i64);
    fn remove_skills_used(&mut self, shortcut: &str);
    /// حجم قاموس مهارات البروفايل `kBraveAIChatSkills`.
    fn skills_count(&self) -> usize;
    fn set_last_engagement_time(&mut self, now_unix_ms: i64);
    /// يقابل `p3a_utils::RecordFeatureLastUsageTimeMetric`
    /// بتسجيل محلي فقط.
    fn record_feature_last_usage_time(&mut self, pref_name: &str, histogram_name: &str);
    /// يقابل `RecordToHistogramBucket` بفهرس محسوب هنا.
    fn record_histogram_bucket(
        &mut self,
        histogram_name: &str,
        bucket_index: i64,
        exclusive_max: i64,
    );
    /// يقابل `UMA_HISTOGRAM_ENUMERATION` محليًا.
    fn record_histogram_enumeration(&mut self, histogram_name: &str, value: i32);
}

fn record_to_histogram_bucket<B: SkillsMetricsBoundary>(
    boundary: &mut B,
    histogram_name: &str,
    buckets: &[i64],
    value: i64,
) {
    let bucket_index = buckets.partition_point(|&bucket| bucket < value) as i64;
    boundary.record_histogram_bucket(histogram_name, bucket_index, buckets.len() as i64 + 1);
}

/// يقابل `SkillsMetrics`.
pub struct SkillsMetrics<B: SkillsMetricsBoundary> {
    boundary: B,
    clicked_skill_shortcut: Option<String>,
    // Map of conversation UUID to session durations (تعليق الأصل)
    conversations_with_skill: BTreeMap<String, i64>,
}

impl<B: SkillsMetricsBoundary> SkillsMetrics<B> {
    pub fn new(boundary: B) -> Self {
        // CHECK(delegate_) في الأصل: الحدّ إلزامي هنا.
        Self {
            boundary,
            clicked_skill_shortcut: None,
            conversations_with_skill: BTreeMap::new(),
        }
    }

    pub fn boundary(&self) -> &B {
        &self.boundary
    }

    pub fn boundary_mut(&mut self) -> &mut B {
        &mut self.boundary
    }

    pub fn maybe_record_new_prompt(
        &mut self,
        entry: &ConversationTurnSkill,
        conversation_uuid: &str,
        is_new_chat: bool,
    ) {
        let conversation_known = self
            .conversations_with_skill
            .contains_key(conversation_uuid);
        if conversation_known {
            // Update session duration of conversation that used a skill
            // previously or currently (تعليق الأصل)
            self.update_cached_session_duration(conversation_uuid);
        }

        let Some(shortcut) = &entry.skill_shortcut else {
            if is_new_chat {
                self.report_skill_chat_percentage();
            }
            if conversation_known {
                self.report_session_duration_with_skill();
            }
            self.clicked_skill_shortcut = None;
            return;
        };

        if !conversation_known {
            self.boundary
                .storage_add_delta(AI_CHAT_P3A_SKILLS_WEEKLY_SESSIONS_STORAGE, 1);
            self.update_cached_session_duration(conversation_uuid);
        }

        self.boundary
            .storage_add_delta(AI_CHAT_P3A_SKILLS_PROMPT_COUNT_STORAGE, 1);

        if self.clicked_skill_shortcut.as_deref() == Some(shortcut.as_str()) {
            self.boundary
                .storage_add_delta(AI_CHAT_P3A_SKILLS_EXPLICIT_SELECTION_STORAGE, 1);
        }

        if !shortcut.is_empty() {
            let now = self.boundary.now_unix_ms();
            self.boundary.set_skills_used(shortcut, now);
        }

        self.clicked_skill_shortcut = None;

        let now = self.boundary.now_unix_ms();
        self.boundary.set_last_engagement_time(now);

        self.report_all_metrics();
    }

    fn update_cached_session_duration(&mut self, conversation_uuid: &str) {
        let start_time = self
            .boundary
            .conversation_start_time_unix_ms(conversation_uuid);
        let new_duration_secs = (self.boundary.now_unix_ms() - start_time) / 1000;
        let old_duration_secs = self
            .conversations_with_skill
            .get(conversation_uuid)
            .copied()
            .unwrap_or(0);

        self.boundary.storage_sub_delta(
            AI_CHAT_P3A_SESSION_DURATION_WITH_SKILL_STORAGE,
            old_duration_secs.max(0) as u64,
        );
        self.boundary.storage_add_delta(
            AI_CHAT_P3A_SESSION_DURATION_WITH_SKILL_STORAGE,
            new_duration_secs.max(0) as u64,
        );
        self.conversations_with_skill
            .insert(conversation_uuid.to_string(), new_duration_secs);
    }

    pub fn record_skill_click(&mut self, skill_shortcut: &str) {
        self.clicked_skill_shortcut = Some(skill_shortcut.to_string());
    }

    pub fn record_conversation_unload(&mut self, conversation_uuid: &str) {
        self.conversations_with_skill.remove(conversation_uuid);
    }

    pub fn report_all_metrics(&mut self) {
        self.report_weekly_sessions();
        self.report_skill_chat_percentage();
        self.report_monthly_prompts();
        self.report_session_duration_with_skill();
        self.boundary.record_feature_last_usage_time(
            AI_CHAT_P3A_SKILLS_LAST_ENGAGEMENT_TIME,
            K_SKILLS_LAST_ENGAGEMENT_TIME_HISTOGRAM_NAME,
        );
        self.report_skills_count();
        self.report_skills_used();
    }

    pub fn notify_skill_change(&mut self) {
        self.report_skills_count();
    }

    fn report_weekly_sessions(&mut self) {
        let now = self.boundary.now_unix_ms();
        let today_midnight = self.boundary.local_midnight_unix_ms(now);
        let one_week_ago = self.boundary.local_midnight_with_offset_unix_ms(now, -6);

        let prompt_count = self.boundary.storage_period_sum(
            AI_CHAT_P3A_SKILLS_PROMPT_COUNT_STORAGE,
            one_week_ago,
            today_midnight,
        );

        if prompt_count == 0 {
            return;
        }

        let sessions_count = self
            .boundary
            .storage_weekly_sum(AI_CHAT_P3A_SKILLS_WEEKLY_SESSIONS_STORAGE);
        record_to_histogram_bucket(
            &mut self.boundary,
            K_SKILLS_WEEKLY_SESSIONS_HISTOGRAM_NAME,
            K_SKILLS_WEEKLY_SESSIONS_BUCKETS,
            sessions_count as i64,
        );

        let explicit_count = self
            .boundary
            .storage_weekly_sum(AI_CHAT_P3A_SKILLS_EXPLICIT_SELECTION_STORAGE);
        let implicit_count = prompt_count.wrapping_sub(explicit_count);

        let entry_point = if explicit_count > implicit_count {
            SkillsEntryPoint::Explicit
        } else {
            SkillsEntryPoint::Implicit
        };
        self.boundary
            .record_histogram_enumeration(K_SKILLS_ENTRY_POINT_HISTOGRAM_NAME, entry_point as i32);

        if sessions_count > 0 {
            let avg_prompts = (prompt_count as f64 / sessions_count as f64).ceil() as i64;
            record_to_histogram_bucket(
                &mut self.boundary,
                K_SKILL_AVG_PROMPTS_HISTOGRAM_NAME,
                K_SKILL_AVG_PROMPTS_BUCKETS,
                avg_prompts,
            );
        }
    }

    fn report_skill_chat_percentage(&mut self) {
        let chat_count = self.boundary.week_chat_count();
        if chat_count == 0 {
            return;
        }
        let chat_with_skill_count = self
            .boundary
            .storage_weekly_sum(AI_CHAT_P3A_SKILLS_WEEKLY_SESSIONS_STORAGE);
        let percentage = (100.0 * chat_with_skill_count as f64 / chat_count as f64).round() as i64;
        record_to_histogram_bucket(
            &mut self.boundary,
            K_PERCENT_CHATS_WITH_SKILL_HISTOGRAM_NAME,
            K_PERCENT_CHATS_WITH_SKILL_BUCKETS,
            percentage,
        );
    }

    fn report_monthly_prompts(&mut self) {
        let prompt_count = self
            .boundary
            .storage_monthly_sum(AI_CHAT_P3A_SKILLS_PROMPT_COUNT_STORAGE);
        if prompt_count == 0 {
            return;
        }
        record_to_histogram_bucket(
            &mut self.boundary,
            K_SKILL_MONTHLY_PROMPTS_HISTOGRAM_NAME,
            K_SKILL_MONTHLY_PROMPTS_BUCKETS,
            prompt_count as i64,
        );
    }

    fn report_session_duration_with_skill(&mut self) {
        let total_duration_seconds = self
            .boundary
            .storage_weekly_sum(AI_CHAT_P3A_SESSION_DURATION_WITH_SKILL_STORAGE);
        let sessions_count = self
            .boundary
            .storage_weekly_sum(AI_CHAT_P3A_SKILLS_WEEKLY_SESSIONS_STORAGE);
        if sessions_count == 0 {
            return;
        }
        let avg_duration_minutes =
            (total_duration_seconds as f64 / sessions_count as f64 / 60.0).ceil() as i64;
        record_to_histogram_bucket(
            &mut self.boundary,
            K_SESSION_DURATION_WITH_SKILL_HISTOGRAM_NAME,
            K_SESSION_DURATION_WITH_SKILL_BUCKETS,
            avg_duration_minutes,
        );
    }

    fn report_skills_count(&mut self) {
        let _ = AI_CHAT_SKILLS;
        let skills_count = self.boundary.skills_count();
        if skills_count == 0 {
            return;
        }
        record_to_histogram_bucket(
            &mut self.boundary,
            K_SKILLS_COUNT_HISTOGRAM_NAME,
            K_SKILLS_COUNT_BUCKETS,
            skills_count as i64,
        );
    }

    fn report_skills_used(&mut self) {
        let one_week_ago = self.boundary.now_unix_ms() - 7 * 24 * 60 * 60 * 1000;
        let skills_dict = self.boundary.skills_used_dict();
        let mut keys_to_remove = Vec::new();
        for (shortcut, timestamp) in &skills_dict {
            match timestamp {
                Some(timestamp) if *timestamp >= one_week_ago => {}
                _ => keys_to_remove.push(shortcut.clone()),
            }
        }
        for shortcut in &keys_to_remove {
            self.boundary.remove_skills_used(shortcut);
        }
        let unique_skills_count = skills_dict.len() - keys_to_remove.len();
        if unique_skills_count == 0 {
            return;
        }
        record_to_histogram_bucket(
            &mut self.boundary,
            K_SKILLS_USED_HISTOGRAM_NAME,
            K_SKILLS_USED_BUCKETS,
            unique_skills_count as i64,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeBoundary {
        now_ms: i64,
        week_chat_count: u64,
        storage: BTreeMap<String, u64>,
        period_prompt_count: Option<u64>,
        skills_used: BTreeMap<String, Option<i64>>,
        skills_count: usize,
        records: Vec<String>,
        last_engagement: Option<i64>,
    }

    impl SkillsMetricsBoundary for FakeBoundary {
        fn week_chat_count(&self) -> u64 {
            self.week_chat_count
        }
        fn conversation_start_time_unix_ms(&self, _uuid: &str) -> i64 {
            self.now_ms - 120_000
        }
        fn now_unix_ms(&self) -> i64 {
            self.now_ms
        }
        fn local_midnight_unix_ms(&self, unix_ms: i64) -> i64 {
            unix_ms - unix_ms.rem_euclid(86_400_000)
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
            self.period_prompt_count
                .unwrap_or_else(|| self.storage.get(pref_name).copied().unwrap_or(0))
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
            self.last_engagement = Some(now_unix_ms);
        }
        fn record_feature_last_usage_time(&mut self, _pref: &str, histogram_name: &str) {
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

    fn metrics() -> SkillsMetrics<FakeBoundary> {
        SkillsMetrics::new(FakeBoundary {
            now_ms: 1_767_225_600_000,
            week_chat_count: 4,
            skills_count: 2,
            ..Default::default()
        })
    }

    fn skill(shortcut: &str) -> ConversationTurnSkill {
        ConversationTurnSkill {
            skill_shortcut: Some(shortcut.to_string()),
        }
    }

    #[test]
    fn register_prefs_order() {
        let prefs = register_prefs();
        assert_eq!(prefs.len(), 6);
        assert_eq!(prefs[4].1, SkillsPrefKind::Time);
        assert_eq!(prefs[5].1, SkillsPrefKind::Dictionary);
    }

    #[test]
    fn new_prompt_records_session_and_reports() {
        let mut metrics = metrics();
        metrics.record_skill_click("/summarize");
        metrics.maybe_record_new_prompt(&skill("/summarize"), "conv-1", true);
        let boundary = metrics.boundary();
        assert_eq!(
            boundary.storage[AI_CHAT_P3A_SKILLS_WEEKLY_SESSIONS_STORAGE],
            1
        );
        assert_eq!(boundary.storage[AI_CHAT_P3A_SKILLS_PROMPT_COUNT_STORAGE], 1);
        assert_eq!(
            boundary.storage[AI_CHAT_P3A_SKILLS_EXPLICIT_SELECTION_STORAGE],
            1
        );
        assert!(boundary.skills_used.contains_key("/summarize"));
        assert_eq!(boundary.last_engagement, Some(1_767_225_600_000));
        // جلسة واحدة: دلو {0,1,5,10,20} فهرسه 1.
        assert!(boundary.records.iter().any(|record| {
            record == &format!("bucket:{K_SKILLS_WEEKLY_SESSIONS_HISTOGRAM_NAME}=1/6")
        }));
        // صريح 1 > ضمني 0.
        assert!(boundary
            .records
            .iter()
            .any(|record| { record == &format!("enum:{K_SKILLS_ENTRY_POINT_HISTOGRAM_NAME}=2") }));
        // نسبة 1/4 = 25: دلو {0,25,50,75,100} فهرسه 1.
        assert!(boundary.records.iter().any(|record| {
            record == &format!("bucket:{K_PERCENT_CHATS_WITH_SKILL_HISTOGRAM_NAME}=1/6")
        }));
    }

    #[test]
    fn no_skill_new_chat_reports_percentage_only() {
        let mut metrics = metrics();
        metrics.maybe_record_new_prompt(&ConversationTurnSkill::default(), "conv-1", true);
        let boundary = metrics.boundary();
        assert_eq!(boundary.records.len(), 1);
        assert!(boundary.records[0].contains(K_PERCENT_CHATS_WITH_SKILL_HISTOGRAM_NAME));
    }

    #[test]
    fn skills_used_prunes_old_and_invalid() {
        let mut metrics = metrics();
        let now = metrics.boundary().now_ms;
        metrics
            .boundary_mut()
            .skills_used
            .insert("/fresh".to_string(), Some(now - 1000));
        metrics
            .boundary_mut()
            .skills_used
            .insert("/old".to_string(), Some(now - 8 * 86_400_000));
        metrics
            .boundary_mut()
            .skills_used
            .insert("/invalid".to_string(), None);
        metrics.report_all_metrics();
        let boundary = metrics.boundary();
        assert_eq!(boundary.skills_used.len(), 1);
        assert!(boundary.skills_used.contains_key("/fresh"));
    }

    #[test]
    fn zero_counts_skip_reports() {
        let mut metrics = SkillsMetrics::new(FakeBoundary::default());
        metrics.report_all_metrics();
        // لا مطالبات/جلسات/مهارات: يبقى تسجيل آخر استعمال فقط.
        assert_eq!(metrics.boundary().records.len(), 1);
        assert!(metrics.boundary().records[0].contains("last_usage"));
        metrics.notify_skill_change();
        assert_eq!(metrics.boundary().records.len(), 1);
    }
}
