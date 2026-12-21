//! موجة 11أ: أحداث LinkedCrates حقيقية لوحدات
//! wallet/ads/rewards الجديدة عبر خدمات البروفايل
//! (profile_wave7/profile_ads_wave11a). قرارات محلية
//! فقط؛ الأفعال الخادمية بوابتها NeedsOwnService داخل
//! الخدمات، بلا وجهات/مفاتيح Brave. ملف فرعي حتى لا
//! تتجاوز عقدة `link_crates/mod.rs` حد 150 حافة.

use super::LinkedCrates;
use crate::profile_ads_wave11a::{
    AdsDepositOutcome, AdsHttpStatusOutcome, AdsSubdivisionPartsOutcome, AdsWave11aGate,
};
use crate::profile_wave7::{
    FilWalletOutcome, RewardsParametersOutcome, RewardsPrefixOutcome, SolanaWalletOutcome,
    Wave7Gate,
};
use onyx_rust_ads::ad_info::AdType;
use onyx_rust_ads::confirmation_type::ConfirmationType;
use onyx_rust_ads::notification_ad_value_util::Value as NotificationAdValue;
use onyx_rust_rewards::event_log::ConnectExternalWalletResult;
use onyx_rust_rewards::rewards_parameters_provider::{DictValue, RewardsParameters};

impl LinkedCrates {
    /// تنقل/فحص عنوان Solana محليًا في صفحة محفظة.
    pub fn on_wallet_solana_navigation(&mut self, address: &str) -> SolanaWalletOutcome {
        self.profile_wave7.on_wallet_solana_address(address)
    }

    /// ترميز مفتاح عام Solana من بايتات محلية.
    pub fn on_wallet_solana_payload(&mut self, payload: &[u8]) -> Option<String> {
        self.profile_wave7.on_wallet_solana_payload(payload)
    }

    /// تنقل/فحص عنوان Filecoin محليًا في صفحة محفظة.
    pub fn on_wallet_fil_navigation(&mut self, address: &str) -> FilWalletOutcome {
        self.profile_wave7.on_wallet_fil_address(address)
    }

    /// تحويل عنوان Ethereum محلي إلى Filecoin مفوَّض.
    pub fn on_wallet_fil_from_eth(
        &mut self,
        eth_address: &str,
        is_mainnet: bool,
    ) -> Option<String> {
        self.profile_wave7
            .on_wallet_fil_from_eth(eth_address, is_mainnet)
    }

    /// تنقل لناشر: بادئة hash محلية لمقارنتها بقائمة
    /// البروفايل، بلا طلب خادمي.
    pub fn on_rewards_publisher_prefix_navigation(
        &mut self,
        publisher_key: &str,
        prefix_size: usize,
    ) -> RewardsPrefixOutcome {
        self.profile_wave7
            .on_rewards_publisher_prefix(publisher_key, prefix_size)
    }

    /// تنقل لصفحة وسائط: مفتاح ناشرها واستخراج معرّفه
    /// من نصها محليًا.
    pub fn on_rewards_media_navigation(
        &mut self,
        media_id: &str,
        media_type: &str,
        page_text: &str,
        match_after: &str,
        match_until: &str,
    ) -> (String, String, Wave7Gate) {
        self.profile_wave7.on_rewards_media_key(
            media_id,
            media_type,
            page_text,
            match_after,
            match_until,
        )
    }

    /// نتيجة ربط محفظة خارجية من حدّ خدمتنا المقابلة:
    /// تسجيل مفتاح حدثها محليًا فقط.
    pub fn on_rewards_linking_result(
        &mut self,
        result: ConnectExternalWalletResult,
    ) -> (&'static str, usize, Wave7Gate) {
        self.profile_wave7.on_rewards_linking_result(result)
    }

    /// حدث إكرامية متكررة أضافها/أزالها المستخدم محليًا.
    pub fn on_rewards_recurring_tip_event(&mut self, added: bool) -> (&'static str, usize) {
        self.profile_wave7.on_rewards_recurring_tip_event(added)
    }

    /// حالة محفظة مكافآت سلّمها المضيف: مفاتيح إشعارها
    /// المحلية.
    pub fn on_rewards_wallet_notifications(
        &mut self,
        wallet_disconnected: bool,
        self_custody_available: bool,
    ) -> Vec<&'static str> {
        self.profile_wave7
            .on_rewards_wallet_notifications(wallet_disconnected, self_custody_available)
    }

    /// فتح إعدادات Rewards: بارامترات من الكاش المحلي
    /// أو تخزين قاموس وصل من خدمتنا المقابلة؛ الجلب
    /// نفسه بوابته خدمتنا.
    pub fn on_rewards_parameters_open(
        &mut self,
        dict: Option<DictValue>,
    ) -> RewardsParametersOutcome {
        self.profile_wave7.on_rewards_parameters_cached(dict)
    }

    /// بارامترات وصلت من خدمتنا المقابلة تُخزَّن محليًا
    /// بصيغة الأصل وتُقرأ للتحقق.
    pub fn on_rewards_parameters_received(
        &mut self,
        parameters: &RewardsParameters,
    ) -> RewardsParametersOutcome {
        self.profile_wave7.on_rewards_parameters_store(parameters)
    }

    /// تأكيد إعلان وصل من حدّ محلي: أهلية إيداعه بقرار
    /// account_util المترجم؛ الإيداع خادمي بوابته خدمتنا.
    #[allow(clippy::too_many_arguments)]
    pub fn on_ads_deposit_eligibility(
        &mut self,
        creative_instance_id: &str,
        ad_type: AdType,
        confirmation_type: ConfirmationType,
        joined_rewards: bool,
        new_tab_background_shown: bool,
        should_report_metric: bool,
    ) -> AdsDepositOutcome {
        self.profile_ads.on_ads_deposit_eligibility(
            creative_instance_id,
            ad_type,
            confirmation_type,
            joined_rewards,
            new_tab_background_shown,
            should_report_metric,
        )
    }

    /// فحص قيد متدحرج على سجل إشعارات البروفايل قبل
    /// أي عرض؛ العرض خادمي بوابته خدمتنا.
    pub fn on_ads_rolling_cap_check(
        &mut self,
        now_unix_secs: u64,
        window_secs: u64,
        cap: usize,
    ) -> (bool, AdsWave11aGate) {
        self.profile_ads
            .on_ads_rolling_cap(now_unix_secs, window_secs, cap)
    }

    /// رد وصل من خدمتنا المقابلة للإعلانات: تصنيفه
    /// وتقليصه للسجل المحلي.
    pub fn on_ads_service_response_status(
        &mut self,
        http_status_code: i32,
    ) -> AdsHttpStatusOutcome {
        self.profile_ads
            .on_ads_service_response_status(http_status_code)
    }

    /// اختيار تقسيم فرعي من إعدادات الاستهداف: تفكيكه
    /// ومطابقته بجدول المدعوم محليًا.
    pub fn on_ads_subdivision_parts(&mut self, subdivision: &str) -> AdsSubdivisionPartsOutcome {
        self.profile_ads.on_ads_subdivision_parts(subdivision)
    }

    /// نص صفحة للاستهداف المحلي بعد تنقيته؛ لا يغادر
    /// البروفايل.
    pub fn on_ads_page_text_stripped(&mut self, text: &str, alpha_only: bool) -> String {
        self.profile_ads.on_ads_page_text_stripped(text, alpha_only)
    }

    /// أيام شهر لسقف إعلانات شهري محلي.
    pub fn on_ads_month_days(&mut self, year: i32, month: i32) -> Option<i32> {
        self.profile_ads.on_ads_month_days(year, month)
    }

    /// مرشحو إشعار محفوظون محليًا مقسمون دفعات لمعالجة
    /// متدرجة؛ العرض خادمي بوابته خدمتنا.
    pub fn on_ads_pending_chunks(
        &mut self,
        chunk_size: i32,
    ) -> Result<Vec<Vec<NotificationAdValue>>, AdsWave11aGate> {
        self.profile_ads.on_ads_pending_chunks(chunk_size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// مستدعون حيون لموجة 11أ عبر LinkedCrates نفسه،
    /// لا عبر الكريتات مباشرة.
    #[test]
    fn wave11a_linked_crates_live_callers() {
        let mut linked = LinkedCrates::default();

        let solana = linked.on_wallet_solana_navigation("11111111111111111111111111111111");
        assert!(solana.valid_address);
        assert_eq!(solana.gate, Wave7Gate::NeedsOwnService);
        assert_eq!(
            linked.on_wallet_solana_payload(&[0; 32]).as_deref(),
            Some("11111111111111111111111111111111")
        );

        let fil = linked.on_wallet_fil_navigation("t1h4n7rphclbmwyjcp6jrdiwlfcuwbroxy3jvg33q");
        assert!(fil.valid_address);
        assert_eq!(
            linked
                .on_wallet_fil_from_eth("0x8C60a3A9530dDD22F44C0B9c219E55E693335b51", false)
                .as_deref(),
            Some("t410frrqkhkktbxosf5cmboocdhsv42jtgw2rddjac2y")
        );

        assert_eq!(
            linked
                .on_rewards_publisher_prefix_navigation("abc", 4)
                .hex
                .as_deref(),
            Some("BA7816BF")
        );
        assert_eq!(
            linked
                .on_rewards_media_navigation("chan", "youtube", "id=chan;", "id=", ";")
                .0,
            "youtube_chan"
        );
        assert_eq!(
            linked
                .on_rewards_linking_result(ConnectExternalWalletResult::FlaggedWallet)
                .0,
            "flagged_wallet"
        );
        assert_eq!(
            linked.on_rewards_recurring_tip_event(false).0,
            "recurring_tip_removed"
        );
        assert_eq!(
            linked.on_rewards_wallet_notifications(true, false),
            vec!["wallet_disconnected"]
        );
        assert!(linked.on_rewards_parameters_open(None).parameters.is_none());
        let received = linked.on_rewards_parameters_received(&RewardsParameters {
            rate: 0.3,
            ..Default::default()
        });
        assert_eq!(received.parameters.expect("params").rate, 0.3);

        let deposit = linked.on_ads_deposit_eligibility(
            "creative",
            AdType::SearchResultAd,
            ConfirmationType::Conversion,
            false,
            true,
            true,
        );
        assert!(deposit.allowed);
        assert!(linked.on_ads_rolling_cap_check(2_000, 3_600, 1).0);
        assert_eq!(
            linked
                .on_ads_service_response_status(503)
                .minimized
                .as_deref(),
            Some("503")
        );
        assert_eq!(
            linked
                .on_ads_subdivision_parts("CA-ON")
                .country_code
                .as_deref(),
            Some("CA")
        );
        assert_eq!(
            linked.on_ads_page_text_stripped("a1b2 hello!", true),
            "hello"
        );
        assert_eq!(linked.on_ads_month_days(2100, 2), Some(28));
        assert_eq!(linked.on_ads_pending_chunks(1), Ok(Vec::new()));
    }
}
