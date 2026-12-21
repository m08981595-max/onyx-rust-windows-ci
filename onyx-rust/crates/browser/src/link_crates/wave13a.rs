//! موجة 13أ: أحداث LinkedCrates حقيقية لوحدات
//! wallet/news/ads/ai-chat الجديدة عبر خدمة بروفايل
//! profile_wave13a. قرارات محلية فقط؛ الأفعال
//! الخادمية بوابتها NeedsOwnService داخل الخدمة،
//! بلا وجهات/مفاتيح Brave وبلا VPN/Sync/News
//! server. ملف فرعي حتى لا تتجاوز عقدة
//! `link_crates/mod.rs` حد 150 حافة.

use super::LinkedCrates;
use crate::profile_wave13a::{
    AdsDatabaseOutcome, AiChatWave13aOutcome, CardanoWalletOutcome, F4JumbleOutcome,
    NewsInitializationOutcome, NewsMetricsOutcome,
};
use onyx_rust_ads::brave_ads_mojom_db::DbColumnValueUnion;
use onyx_rust_ai_chat::browser_constants::ActionMenuStrings;
use onyx_rust_ai_chat::browser_types::{ActionType, PremiumStatus, SearchQuerySummary, Tab};
use onyx_rust_news::brave_news_p3a::ActionType as NewsActionType;
use onyx_rust_news::subscriptions_snapshot::SubscriptionsSnapshot;
use onyx_rust_wallet::cardano_address::{AddressType, NetworkTag};

impl LinkedCrates {
    /// فحص عنوان Cardano محليًا في صفحة محفظة.
    pub fn on_wallet_cardano_address(&mut self, address: &str) -> CardanoWalletOutcome {
        self.profile_wave13a.on_wallet_cardano_address(address)
    }

    /// عنوان Cardano Shelly من حمولة خزنة محلية.
    pub fn on_wallet_cardano_shelly_payload(
        &mut self,
        address_type: AddressType,
        network_tag: NetworkTag,
        payload: &[u8],
    ) -> CardanoWalletOutcome {
        self.profile_wave13a
            .on_wallet_cardano_shelly_payload(address_type, network_tag, payload)
    }

    /// خلط/فك F4Jumble محلي قبل إرسال خادمي مبوّب.
    pub fn on_wallet_f4_jumble(&mut self, message: &[u8], revert: bool) -> F4JumbleOutcome {
        self.profile_wave13a.on_wallet_f4_jumble(message, revert)
    }

    /// فتح News: قرار تهيئة محلي، وجلب اللغة
    /// الخادمي بلا مقابل مبوّب (لا News server).
    pub fn on_news_initialization(
        &mut self,
        is_enabled: bool,
        subscriptions: &SubscriptionsSnapshot,
        locale: Option<&str>,
    ) -> NewsInitializationOutcome {
        self.profile_wave13a
            .on_news_initialization(is_enabled, subscriptions, locale)
    }

    /// بدء جلسة News: قياسات محلية لا تُرسل.
    pub fn on_news_metrics_session_start(&mut self, now_unix_secs: i64) -> NewsMetricsOutcome {
        self.profile_wave13a
            .on_news_metrics_session_start(now_unix_secs)
    }

    /// فعل بطاقة News وعمق نقرها: عدّ محلي.
    pub fn on_news_metrics_action(
        &mut self,
        action: NewsActionType,
        count_delta: u64,
        visit_card_depth: u32,
    ) -> NewsMetricsOutcome {
        self.profile_wave13a
            .on_news_metrics_action(action, count_delta, visit_card_depth)
    }

    /// حدث قاعدة بيانات Ads: بناء معاملة محلي،
    /// وتنفيذها عند مديرها بوابته خدمتنا.
    #[allow(clippy::too_many_arguments)]
    pub fn on_ads_database_event(
        &mut self,
        table_name: &str,
        columns: &[String],
        row_values: &[DbColumnValueUnion],
        timer_delay_secs: u64,
        rand_double: f64,
        ads_enabled: bool,
    ) -> AdsDatabaseOutcome {
        self.profile_wave13a.on_ads_database_event(
            table_name,
            columns,
            row_values,
            timer_delay_secs,
            rand_double,
            ads_enabled,
        )
    }

    /// حدث مساعد: قرار محلي، وتوليد النموذج/البحث
    /// الخادمي بوابته خدمتنا الخاصة.
    #[allow(clippy::too_many_arguments)]
    pub fn on_ai_chat_wave13a_event(
        &mut self,
        action_type: ActionType,
        premium_status: PremiumStatus,
        tool_name: &str,
        opt_in: Option<bool>,
        now_unix_secs: i64,
        rewrite_completion: Option<&str>,
        menu_strings: &ActionMenuStrings,
        tabs: &[Tab],
        search_summary: &SearchQuerySummary,
    ) -> AiChatWave13aOutcome {
        self.profile_wave13a.on_ai_chat_event(
            action_type,
            premium_status,
            tool_name,
            opt_in,
            now_unix_secs,
            rewrite_completion,
            menu_strings,
            tabs,
            search_summary,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_wave13a::Wave13aGate;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn wave13a_wallet_news_ads_ai_events() {
        let mut linked = LinkedCrates::default();

        let cardano = linked.on_wallet_cardano_address(
            "addr1qx2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzer3n0d3vllmyqwsx5wktcd8cc3sq835lu7drv2xwl2wywfgse35a3x",
        );
        assert!(cardano.valid_address);
        assert_eq!(cardano.gate, Wave13aGate::NeedsOwnService);

        let shelly = linked.on_wallet_cardano_shelly_payload(
            AddressType::PaymentKeyHashNoDelegation,
            NetworkTag::Testnets,
            &[3u8; 28],
        );
        assert!(shelly.valid_address);

        let jumbled = linked
            .on_wallet_f4_jumble(&[0x5du8; 48], false)
            .output
            .expect("jumbled");
        assert_eq!(
            linked.on_wallet_f4_jumble(&jumbled, true).output,
            Some(vec![0x5du8; 48])
        );

        let subscriptions = SubscriptionsSnapshot::new(
            BTreeSet::new(),
            BTreeSet::new(),
            Vec::new(),
            BTreeMap::new(),
        );
        let news = linked.on_news_initialization(true, &subscriptions, Some("en_US"));
        assert_eq!(news.subscribed_channel, Some("Top Sources"));

        let metrics = linked.on_news_metrics_session_start(1_767_225_600);
        assert!(!metrics.new_records.is_empty());
        let action = linked.on_news_metrics_action(NewsActionType::CardVisit, 5, 6);
        assert_eq!(action.gate, Wave13aGate::NeedsOwnService);

        let ads = linked.on_ads_database_event(
            "ads",
            &["uuid".to_string()],
            &[DbColumnValueUnion::StringValue("ad-1".to_string())],
            60,
            0.5,
            false,
        );
        assert_eq!(ads.enabled_text, "false");
        assert_eq!(ads.jittered_delay_secs, 60.0);
        assert_eq!(ads.gate, Wave13aGate::NeedsOwnService);

        let menu_strings = ActionMenuStrings {
            quick_actions: "Quick".to_string(),
            explain: "Explain".to_string(),
            ..Default::default()
        };
        let ai = linked.on_ai_chat_wave13a_event(
            ActionType::Explain,
            PremiumStatus::Inactive,
            "deep_research",
            None,
            1_767_225_600,
            None,
            &menu_strings,
            &[],
            &SearchQuerySummary::default(),
        );
        assert!(ai.enabled);
        assert!(!ai.premium);
        assert!(!ai.server_search_tool);
        assert!(ai.question.is_some());
        assert_eq!(ai.gate, Wave13aGate::NeedsOwnService);
    }
}
