//! أحداث ai-chat/rewards/account/ui في موجة 14أ.

use onyx_rust_account::account_flow_helpers::{
    cancel_verification, delete_account_on_response, delete_account_request, log_out,
    resend_verification_email_on_response, resend_verification_email_request, FlowResponse,
    HTTP_NO_CONTENT,
};
use onyx_rust_account::brave_account_mojom::{LoggedOutVerificationIntent, VerificationIntent};
use onyx_rust_ai_chat::skills_metrics::ConversationTurnSkill;
use onyx_rust_rewards::initialization_manager::InitializationState;
use onyx_rust_rewards::prefix_list_reader::{ParseError, PrefixListReader};
use onyx_rust_rewards::publisher_status_helper::{refresh_publisher_status, PublisherInfo};
use onyx_rust_ui::ntp_data::DictValue;
use onyx_rust_ui::ntp_sponsored_content_data::{
    filter_campaigns, NewTabPageAdInfo, NtpSponsoredContentData,
};

use super::{ProfileWave14a, Wave14aGate};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillsOutcome {
    pub new_records: Vec<String>,
    pub total_records: usize,
    pub gate: Wave14aGate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewardsOutcome {
    pub prefix_parse_error: ParseError,
    pub prefix_count: usize,
    pub initialization_state: InitializationState,
    pub refreshed_statuses: Vec<String>,
    pub gate: Wave14aGate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountFlowOutcome {
    pub encryption_round_trip: bool,
    pub delete_request_ready: bool,
    pub resend_request_ready: bool,
    pub gated_notifications: u64,
    pub state_writes: Vec<String>,
    pub gate: Wave14aGate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsoredContentOutcome {
    pub valid: bool,
    pub campaign_count: usize,
    pub background_keys: usize,
    pub gate: Wave14aGate,
}

impl ProfileWave14a {
    /// مطالبة مهارة مساعد: قياسات محلية فقط، وتوليد
    /// النموذج خادمي بوابته خدمتنا.
    pub fn on_ai_chat_skill_prompt(
        &mut self,
        skill_shortcut: Option<&str>,
        conversation_uuid: &str,
        is_new_chat: bool,
        now_ms: i64,
        week_chat_count: u64,
        skills_count: usize,
    ) -> SkillsOutcome {
        self.ai_chat_events += 1;
        {
            let boundary = self.skills_metrics.boundary_mut();
            boundary.now_ms = now_ms;
            boundary.week_chat_count = week_chat_count;
            boundary.skills_count = skills_count;
        }
        if let Some(shortcut) = skill_shortcut {
            self.skills_metrics.record_skill_click(shortcut);
        }
        let before = self.skills_metrics.boundary().records.len();
        self.skills_metrics.maybe_record_new_prompt(
            &ConversationTurnSkill {
                skill_shortcut: skill_shortcut.map(str::to_string),
            },
            conversation_uuid,
            is_new_chat,
        );
        let records = &self.skills_metrics.boundary().records;
        SkillsOutcome {
            new_records: records[before..].to_vec(),
            total_records: records.len(),
            gate: Wave14aGate::NeedsOwnService,
        }
    }

    /// قائمة بادئات وتهيئة وتحديث حالات Rewards
    /// محليًا؛ جلب القائمة/الحالات خادمي بوابته
    /// خدمتنا، وفك Brotli عند المضيف (غيابه هنا
    /// يرفض المضغوط كما فشل الفك).
    #[allow(clippy::too_many_arguments)]
    pub fn on_rewards_event(
        &mut self,
        prefix_list_contents: &[u8],
        initialize: bool,
        publishers: Vec<PublisherInfo>,
        expired_before: u64,
        prefix_store_keys: &[String],
    ) -> RewardsOutcome {
        self.rewards_events += 1;

        let mut reader = PrefixListReader::new();
        let prefix_parse_error = reader.parse(prefix_list_contents, &mut |_, _| None);

        let mut initialization_result = Vec::new();
        if initialize {
            self.rewards_initialization
                .initialize(&mut |ok| initialization_result.push(ok));
        } else {
            self.rewards_initialization
                .shutdown(&mut |ok| initialization_result.push(ok));
        }
        let _ = initialization_result;

        {
            let boundary = self.rewards_initialization.boundary_mut();
            boundary.expired_before = expired_before;
            boundary.prefix_store = prefix_store_keys.iter().cloned().collect();
        }
        // حدّ حالات منفصل بنفس إعدادات البروفايل حتى
        // لا يتداخل مع حالة التهيئة.
        let mut status_boundary = super::RewardsLocalBoundary {
            expired_before,
            prefix_store: prefix_store_keys.iter().cloned().collect(),
            server_status: Some(onyx_rust_rewards::database_util::PublisherStatus::Web3Enabled),
            ..Default::default()
        };
        let refreshed = refresh_publisher_status(&mut status_boundary, publishers);

        RewardsOutcome {
            prefix_parse_error,
            prefix_count: reader.size(),
            initialization_state: self.rewards_initialization.state(),
            refreshed_statuses: refreshed
                .iter()
                .map(|info| format!("{:?}", info.status))
                .collect(),
            gate: Wave14aGate::NeedsOwnService,
        }
    }

    /// إيقاف تهيئة Rewards عند إغلاق المضيف (موجة
    /// 17ب): إن كانت جاهزة تُوقَف بترتيب الأصل
    /// (إشعارات/مساهمات/قاعدة بيانات عند الحد المحلي)
    /// وترجع نتيجتها؛ غير الجاهزة `None` صريحة بلا
    /// ادعاء إيقاف لتهيئة لم تحدث.
    pub fn on_rewards_shutdown_if_ready(&mut self) -> Option<bool> {
        if self.rewards_initialization.state() != InitializationState::Ready {
            return None;
        }
        let mut result = Vec::new();
        self.rewards_initialization
            .shutdown(&mut |ok| result.push(ok));
        result.into_iter().next()
    }

    /// تدفقات حساب محلية القرار: تشفير تغليفي وخروج
    /// وإلغاء تحقق وحذف/إعادة إرسال؛ كل طلب خادمي
    /// مبوّب ولا يُرسل هنا.
    pub fn on_account_flow_event(
        &mut self,
        plain_text: &str,
        encrypted_auth_token: &str,
        encrypted_verification_token: &str,
    ) -> AccountFlowOutcome {
        self.account_events += 1;

        let encrypted = self.account_encryption.encrypt(plain_text);
        let encryption_round_trip =
            !encrypted.is_empty() && self.account_encryption.decrypt(&encrypted) == plain_text;

        self.account_boundary.encrypted_auth_token = encrypted_auth_token.to_string();
        self.account_boundary.encrypted_verification_token =
            encrypted_verification_token.to_string();

        let intent =
            VerificationIntent::LoggedOutIntent(LoggedOutVerificationIntent::KRegistration);
        let delete_request_ready = delete_account_request(&self.account_boundary).is_ok();
        let resend_request_ready =
            resend_verification_email_request(&self.account_boundary, intent).is_ok();

        // تفسير ردود نجاح محليًا بلا طلب فعلي.
        let success = FlowResponse {
            status_code: Some(HTTP_NO_CONTENT),
            net_error: 0,
            body: None,
        };
        let _ = delete_account_on_response(success.clone());
        let _ = resend_verification_email_on_response(success);
        cancel_verification(&mut self.account_boundary, intent);
        log_out(&mut self.account_boundary);

        AccountFlowOutcome {
            encryption_round_trip,
            delete_request_ready,
            resend_request_ready,
            gated_notifications: self.account_boundary.gated_notifications,
            state_writes: self.account_boundary.state_writes.clone(),
            gate: Wave14aGate::NeedsOwnService,
        }
    }

    /// بيانات محتوى مموّل محلية: تصفية ملفات مفقودة
    /// ثم تحليل وخلفية؛ جلب المكوّن بوابته خدمتنا.
    pub fn on_ui_sponsored_content(
        &mut self,
        mut component_dict: Vec<(String, DictValue)>,
        installed_dir: &str,
        existing_paths: &[String],
        ad: &NewTabPageAdInfo,
    ) -> SponsoredContentOutcome {
        self.ui_events += 1;
        self.sponsored_boundary.existing_paths = existing_paths.iter().cloned().collect();
        filter_campaigns(
            &mut self.sponsored_boundary,
            &mut component_dict,
            installed_dir,
        );
        let data =
            NtpSponsoredContentData::new(&self.sponsored_boundary, &component_dict, installed_dir);
        let background = data.maybe_get_background(&mut self.sponsored_boundary, ad);
        SponsoredContentOutcome {
            valid: data.is_valid(),
            campaign_count: data.campaigns.len(),
            background_keys: background.map(|dict| dict.entries().len()).unwrap_or(0),
            gate: Wave14aGate::NeedsOwnService,
        }
    }
}
