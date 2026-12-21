//! موجة 14أ: أحداث LinkedCrates حقيقية لوحدات
//! wallet/news/ads/ai-chat/rewards/account/ui
//! الجديدة عبر خدمة بروفايل profile_wave14a.
//! قرارات محلية فقط؛ الأفعال الخادمية بوابتها
//! NeedsOwnService داخل الخدمة، بلا وجهات/مفاتيح
//! Brave وبلا VPN/Sync/News server. ملف فرعي حتى
//! لا تتجاوز عقدة `link_crates/mod.rs` حد 150 حافة.

use super::LinkedCrates;
use crate::profile_wave14a::{
    AccountFlowOutcome, AdsTimeOutcome, EthAbiOutcome, NewsPrefOutcome, RewardsOutcome,
    SkillsOutcome, SponsoredContentOutcome,
};
use onyx_rust_rewards::publisher_status_helper::PublisherInfo;
use onyx_rust_ui::ntp_data::DictValue;
use onyx_rust_ui::ntp_sponsored_content_data::NewTabPageAdInfo;

impl LinkedCrates {
    /// ترميز/فك استدعاء Ethereum ABI محليًا.
    pub fn on_wallet_eth_abi_call(
        &mut self,
        selector: [u8; 4],
        address: &str,
        text: &str,
        amount: u64,
    ) -> EthAbiOutcome {
        self.profile_wave14a
            .on_wallet_eth_abi_call(selector, address, text, amount)
    }

    /// اشتراكات News محلية؛ الجلب بوابته خدمتنا.
    #[allow(clippy::too_many_arguments)]
    pub fn on_news_pref_event(
        &mut self,
        direct_feed_url: &str,
        direct_feed_title: &str,
        publisher_id: &str,
        locale: &str,
        channel: &str,
        now_value: &str,
    ) -> NewsPrefOutcome {
        self.profile_wave14a.on_news_pref_event(
            direct_feed_url,
            direct_feed_title,
            publisher_id,
            locale,
            channel,
            now_value,
        )
    }

    /// حدود شهر/تنسيق/تراجع Ads محليًا.
    pub fn on_ads_time_event(&mut self, now_ms: i64, delay_secs: u64) -> AdsTimeOutcome {
        self.profile_wave14a.on_ads_time_event(now_ms, delay_secs)
    }

    /// مطالبة مهارة مساعد: قياسات محلية فقط.
    #[allow(clippy::too_many_arguments)]
    pub fn on_ai_chat_skill_prompt(
        &mut self,
        skill_shortcut: Option<&str>,
        conversation_uuid: &str,
        is_new_chat: bool,
        now_ms: i64,
        week_chat_count: u64,
        skills_count: usize,
    ) -> SkillsOutcome {
        self.profile_wave14a.on_ai_chat_skill_prompt(
            skill_shortcut,
            conversation_uuid,
            is_new_chat,
            now_ms,
            week_chat_count,
            skills_count,
        )
    }

    /// بادئات/تهيئة/حالات Rewards محليًا.
    pub fn on_rewards_event(
        &mut self,
        prefix_list_contents: &[u8],
        initialize: bool,
        publishers: Vec<PublisherInfo>,
        expired_before: u64,
        prefix_store_keys: &[String],
    ) -> RewardsOutcome {
        self.profile_wave14a.on_rewards_event(
            prefix_list_contents,
            initialize,
            publishers,
            expired_before,
            prefix_store_keys,
        )
    }

    /// تدفقات حساب محلية القرار؛ الطلبات مبوّبة.
    pub fn on_account_flow_event(
        &mut self,
        plain_text: &str,
        encrypted_auth_token: &str,
        encrypted_verification_token: &str,
    ) -> AccountFlowOutcome {
        self.profile_wave14a.on_account_flow_event(
            plain_text,
            encrypted_auth_token,
            encrypted_verification_token,
        )
    }

    /// محتوى NTP مموّل محلي التحليل/التصفية.
    pub fn on_ui_sponsored_content(
        &mut self,
        component_dict: Vec<(String, DictValue)>,
        installed_dir: &str,
        existing_paths: &[String],
        ad: &NewTabPageAdInfo,
    ) -> SponsoredContentOutcome {
        self.profile_wave14a.on_ui_sponsored_content(
            component_dict,
            installed_dir,
            existing_paths,
            ad,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_wave14a::Wave14aGate;
    use onyx_rust_rewards::database_util::PublisherStatus;
    use onyx_rust_rewards::initialization_manager::InitializationState;

    #[test]
    fn wave14a_seven_crate_events() {
        let mut linked = LinkedCrates::default();

        let abi = linked.on_wallet_eth_abi_call(
            [0x55, 0x6f, 0x18, 0x30],
            "0xc1735677a60884abbcf72295e88d47764beda282",
            "hello",
            42,
        );
        assert_eq!(abi.decoded_string.as_deref(), Some("hello"));
        assert_eq!(abi.gate, Wave14aGate::NeedsOwnService);

        let news = linked.on_news_pref_event(
            "https://example.com/feed",
            "Example",
            "pub-1",
            "en_US",
            "Tech News",
            "2026-12-21T00:00:00Z",
        );
        assert_eq!(news.subscribed_channels, vec!["Technology".to_string()]);
        assert_eq!(news.gate, Wave14aGate::NeedsOwnService);

        let ads = linked.on_ads_time_event(1_605_443_400_000, 10);
        assert_eq!(ads.privacy_iso8601, "2020-11-15T12:00:00.000Z");
        assert_eq!(ads.gate, Wave14aGate::NeedsOwnService);

        let skills = linked.on_ai_chat_skill_prompt(
            Some("/summarize"),
            "conv-1",
            true,
            1_767_225_600_000,
            4,
            2,
        );
        assert!(!skills.new_records.is_empty());
        assert_eq!(skills.gate, Wave14aGate::NeedsOwnService);

        let rewards = linked.on_rewards_event(
            &[0x08, 4, 0x10, 0, 0x18, 8, 0x22, 8, 1, 2, 3, 4, 5, 6, 7, 8],
            true,
            vec![PublisherInfo {
                id: "example.com".to_string(),
                status: PublisherStatus::NotVerified,
                status_updated_at: 50,
            }],
            100,
            &["example.com".to_string()],
        );
        assert_eq!(rewards.prefix_count, 2);
        assert_eq!(rewards.initialization_state, InitializationState::Ready);
        assert_eq!(rewards.gate, Wave14aGate::NeedsOwnService);

        let account = linked.on_account_flow_event("secret", "enc:auth", "enc:verify");
        assert!(account.encryption_round_trip);
        assert_eq!(account.gated_notifications, 2);
        assert_eq!(account.gate, Wave14aGate::NeedsOwnService);

        let sponsored = linked.on_ui_sponsored_content(
            vec![("schemaVersion".to_string(), DictValue::Int(1))],
            "/installed",
            &[],
            &NewTabPageAdInfo::default(),
        );
        assert!(!sponsored.valid);
        assert_eq!(sponsored.gate, Wave14aGate::NeedsOwnService);
    }
}
