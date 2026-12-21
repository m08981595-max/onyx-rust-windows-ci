//! موجة 14د: أحداث LinkedCrates حقيقية لـShields
//! والمتصفح وWallet/Ads/Rewards بمقابلنا المحلي عبر
//! خدمة بروفايل profile_wave14d. قرار عبد الله
//! 2026-12-21: لا تعميق News/VPN/حساب سحابي، والتخزين
//! محلي، وأي فعل خادمي بوابته NeedsOwnService بلا
//! وجهات/مفاتيح Brave. ملف فرعي حتى لا تتجاوز عقدة
//! `link_crates/mod.rs` حد 150 حافة.

use std::collections::BTreeMap;

use super::LinkedCrates;
use crate::profile_wave14d::{
    AdsLocalOutcome, RewardsLocalOutcome, ShieldsRequestOutcome, ShieldsResponseOutcome,
    WalletLocalOutcome,
};
use onyx_rust_ads::condition_matcher::ConditionMatcherMap;
use onyx_rust_rewards::contribution_util::RewardsType;
use onyx_rust_shields::farbling::FarblingPlan;
use onyx_rust_shields::panel::{BlockedKind, BlockedResource, PanelCounters};
use onyx_rust_shields::{CookieBlockMode, FarblingLevel, FarblingToken};

impl LinkedCrates {
    /// تنقّل رئيسي: سجل لوحة Shields للتبويب يُصفَّر.
    pub fn on_shields_navigation(&mut self, tab_id: u64) {
        self.profile_wave14d.on_shields_navigation(tab_id);
    }

    /// قرار حجب سجّله المضيف في لوحة التبويب.
    pub fn on_shields_blocked(
        &mut self,
        tab_id: u64,
        kind: BlockedKind,
        url: &str,
    ) -> PanelCounters {
        self.profile_wave14d.on_shields_blocked(tab_id, kind, url)
    }

    /// طلب شبكي: قرار تجريد كوكيزه وتسجيله في اللوحة.
    pub fn on_shields_request(
        &mut self,
        tab_id: u64,
        request_url: &str,
        cookie_mode: CookieBlockMode,
        is_third_party: bool,
    ) -> ShieldsRequestOutcome {
        self.profile_wave14d
            .on_shields_request(tab_id, request_url, cookie_mode, is_third_party)
    }

    /// ردّ شبكي: تصفية Set-Cookie وتسجيل المسقَط.
    pub fn on_shields_response(
        &mut self,
        tab_id: u64,
        cookie_mode: CookieBlockMode,
        is_third_party: bool,
        set_cookie_headers: &[String],
    ) -> ShieldsResponseOutcome {
        self.profile_wave14d.on_shields_response(
            tab_id,
            cookie_mode,
            is_third_party,
            set_cookie_headers,
        )
    }

    /// لقطة لوحة Shields لتبويب (عدّادات وتفاصيل).
    pub fn shields_panel(&self, tab_id: u64) -> (PanelCounters, Vec<BlockedResource>) {
        self.profile_wave14d.shields_panel(tab_id)
    }

    /// خطة farbling موقع بمستواه وtoken الجلسة.
    pub fn on_shields_farbling_plan(
        &mut self,
        level: FarblingLevel,
        origin_host: &str,
        token: FarblingToken,
    ) -> FarblingPlan {
        self.profile_wave14d
            .on_shields_farbling_plan(level, origin_host, token)
    }

    /// تحقق عناوين Wallet محليًا؛ الرصيد/البثّ مبوّبان.
    pub fn on_wallet_local(
        &mut self,
        eth_address: &str,
        solana_address: &str,
    ) -> WalletLocalOutcome {
        self.profile_wave14d
            .on_wallet_local(eth_address, solana_address)
    }

    /// أهلية Ads محلية؛ الكتالوج/التأكيد مبوّبان.
    pub fn on_ads_local(
        &mut self,
        prefs: &BTreeMap<String, String>,
        conditions: &ConditionMatcherMap,
        now_unix_micros: i64,
    ) -> AdsLocalOutcome {
        self.profile_wave14d
            .on_ads_local(prefs, conditions, now_unix_micros)
    }

    /// قرار مساهمة Rewards محلي؛ الدفع مبوّب.
    pub fn on_rewards_local(
        &mut self,
        rewards_type: RewardsType,
        wallet_type: &str,
        amount: f64,
        partial: bool,
        balance: f64,
    ) -> RewardsLocalOutcome {
        self.profile_wave14d
            .on_rewards_local(rewards_type, wallet_type, amount, partial, balance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile_wave14d::Wave14dGate;

    #[test]
    fn wave14d_events_reach_profile_service() {
        let mut linked = LinkedCrates::default();
        linked.on_shields_navigation(3);
        let counters =
            linked.on_shields_blocked(3, BlockedKind::AdsTracker, "https://ads.example/a.js");
        assert_eq!(counters.ads_trackers, 1);
        let request = linked.on_shields_request(
            3,
            "https://tracker.example/pixel",
            CookieBlockMode::CrossSiteBlocked,
            true,
        );
        assert!(request.strip_cookie_header);
        let response = linked.on_shields_response(
            3,
            CookieBlockMode::CrossSiteBlocked,
            true,
            &["tracker=1; Path=/".to_string()],
        );
        assert_eq!(response.set_cookie.dropped_names.len(), 1);
        let (counters, entries) = linked.shields_panel(3);
        assert_eq!(counters.total(), 3);
        assert_eq!(entries.len(), 3);
        let plan = linked.on_shields_farbling_plan(
            FarblingLevel::Maximum,
            "site.example",
            FarblingToken([9, 9]),
        );
        assert!(plan.hide_webgl_debug_extension);

        let wallet = linked.on_wallet_local(
            "0xde0B295669a9FD93d5F28D9Ec85E40f4cb697BAe",
            "11111111111111111111111111111111",
        );
        assert!(wallet.eth_valid && wallet.solana_valid);
        assert_eq!(wallet.gate, Wave14dGate::NeedsOwnService);

        let mut prefs = BTreeMap::new();
        prefs.insert("ads.enabled".to_string(), "true".to_string());
        let ads = linked.on_ads_local(
            &prefs,
            &vec![("ads.enabled".to_string(), "true".to_string())],
            1_727_913_600_000_000,
        );
        assert!(ads.eligible);
        assert_eq!(ads.gate, Wave14dGate::NeedsOwnService);

        let rewards =
            linked.on_rewards_local(RewardsType::AutoContribute, "blinded", 10.0, true, 2.5);
        assert!(rewards.enough_funds);
        assert_eq!(rewards.amount, 2.5);
        assert_eq!(rewards.gate, Wave14dGate::NeedsOwnService);
    }
}
