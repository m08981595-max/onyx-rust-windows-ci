//! موجة 14د: توصيل إنتاجي Shields والمتصفح نفسه
//! وWallet/Ads/Rewards بمقابلنا المحلي فقط.
//!
//! قرار عبد الله 2026-12-21: المقام العادل 18.3%
//! باستبعاد VPN/News/Sync/Leo/الحساب من الطرفين، ووقف
//! تعميق الملغاة، والجهد للواجهة وShields والمتصفح
//! وWallet/Ads/Rewards بمقابلنا. التخزين كله محلي
//! طبيعي؛ لا News ولا VPN ولا حساب سحابي هنا.
//!
//! ما توصّله هذه الخدمة بأحداث حقيقية من LinkedCrates:
//! - Shields: سجل لوحة لكل تبويب (عدّادات وتفاصيل
//!   مشتقة لا أصفار)، قرار تجريد كوكيز الطلب، تصفية
//!   `Set-Cookie` الردّ (زرع الطرف الثالث يُسقَط وCHIPS
//!   تمرّ)، وخطة farbling محسومة لكل موقع. حقن
//!   farbling نفسه في مسار التنقّل عبر
//!   `injection_js_for_site` في محرك الواجهة.
//! - Wallet محلي: تحقق عنوان Ethereum (EIP-55) وSolana
//!   وصيغة checksum؛ أي رصيد/RPC/بثّ معاملة بوابته
//!   NeedsOwnService — لا وجهات Brave ولا مفاتيحها.
//! - Ads محلي: أهلية شرطية بمطابِق الشروط المترجم على
//!   prefs محلية؛ الكتالوج والتأكيد والمكافأة بوابتها
//!   NeedsOwnService — لا خادم إعلانات Brave.
//! - Rewards محلي: كفاية رصيد وأصوات ومعالج مساهمة
//!   بدوالها المترجمة على أرقام محلية؛ الدفع/المطالبة
//!   بوابتهما NeedsOwnService — لا وجهات Brave.

use std::collections::BTreeMap;

use onyx_rust_ads::condition_matcher::{match_conditions, ConditionMatcherMap};
use onyx_rust_rewards::contribution_util::{
    get_next_processor, get_processor, get_report_type_from_rewards_type, get_votes_from_amount,
    have_enough_funds_to_contribute, ContributionProcessor, ReportType, RewardsType,
};
use onyx_rust_shields::cookies::{
    filter_set_cookie_headers, should_strip_cookie_header, SetCookieFilter,
};
use onyx_rust_shields::farbling::{farbling_plan, FarblingPlan};
use onyx_rust_shields::panel::{BlockedKind, PanelCounters, ShieldsTabLog};
use onyx_rust_shields::{CookieBlockMode, FarblingLevel, FarblingToken};
use onyx_rust_wallet::eth_address::EthAddress;
use onyx_rust_wallet::solana_address::SolanaAddress;
use onyx_rust_wallet::Uint256;

/// بوابة typed لموجة 14د.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave14dGate {
    /// القرار المحلي جاهز؛ التنفيذ الخادمي يحتاج
    /// خدمتنا المقابلة. لا اتصال ولا نجاح مدّعى.
    NeedsOwnService,
    /// المدخل نفسه غير صالح فلا قرار أصلًا.
    InvalidInput,
}

/// نتيجة حدث طلب Shields واحد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShieldsRequestOutcome {
    pub strip_cookie_header: bool,
    pub counters: PanelCounters,
}

/// نتيجة حدث ردّ Shields واحد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShieldsResponseOutcome {
    pub set_cookie: SetCookieFilter,
    pub counters: PanelCounters,
}

/// نتيجة محلية Wallet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletLocalOutcome {
    pub eth_valid: bool,
    pub eth_checksum: Option<String>,
    pub solana_valid: bool,
    /// رصيد/RPC/بثّ: خدمتنا المقابلة فقط.
    pub gate: Wave14dGate,
}

/// نتيجة محلية Ads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdsLocalOutcome {
    /// شروط الأهلية المحلية طابقت كلها.
    pub eligible: bool,
    /// كتالوج/تأكيد/مكافأة: خدمتنا المقابلة فقط.
    pub gate: Wave14dGate,
}

/// نتيجة محلية Rewards.
#[derive(Debug, Clone, PartialEq)]
pub struct RewardsLocalOutcome {
    pub enough_funds: bool,
    /// المبلغ بعد قصّ الجزئي إن حدث.
    pub amount: f64,
    pub votes: i32,
    pub report_type: ReportType,
    pub processor: ContributionProcessor,
    pub next_processor: &'static str,
    /// دفع/مطالبة: خدمتنا المقابلة فقط.
    pub gate: Wave14dGate,
}

/// خدمة بروفايل موجة 14د: سجلات لوحة التبويبات وحالة
/// أحداث محلية محفوظة بين الأحداث.
#[derive(Debug, Default)]
pub struct ProfileWave14d {
    tab_logs: BTreeMap<u64, ShieldsTabLog>,
    pub shields_events: u64,
    pub wallet_events: u64,
    pub ads_events: u64,
    pub rewards_events: u64,
}

impl ProfileWave14d {
    fn tab_log(&mut self, tab_id: u64) -> &mut ShieldsTabLog {
        self.tab_logs.entry(tab_id).or_default()
    }

    /// تنقّل رئيسي في تبويب: سجل لوحته يُصفَّر فلا
    /// تسرّب عدّادات الصفحة السابقة.
    pub fn on_shields_navigation(&mut self, tab_id: u64) {
        self.shields_events += 1;
        self.tab_log(tab_id).reset_for_navigation();
    }

    /// قرار حجب واحد سجّله المضيف (إعلان/سكربت/بصمة/
    /// ترقية HTTPS) في سجل لوحة التبويب.
    pub fn on_shields_blocked(
        &mut self,
        tab_id: u64,
        kind: BlockedKind,
        url: &str,
    ) -> PanelCounters {
        self.shields_events += 1;
        let log = self.tab_log(tab_id);
        log.record(kind, url);
        log.counters()
    }

    /// طلب شبكي: قرار تجريد كوكيزه بمستوى الموقع،
    /// ويُسجَّل في اللوحة إن جُرّدت فعلًا.
    pub fn on_shields_request(
        &mut self,
        tab_id: u64,
        request_url: &str,
        cookie_mode: CookieBlockMode,
        is_third_party: bool,
    ) -> ShieldsRequestOutcome {
        self.shields_events += 1;
        let strip = should_strip_cookie_header(cookie_mode, is_third_party);
        let log = self.tab_log(tab_id);
        if strip {
            log.record(BlockedKind::Cookie, request_url);
        }
        ShieldsRequestOutcome {
            strip_cookie_header: strip,
            counters: log.counters(),
        }
    }

    /// ردّ شبكي: تصفية `Set-Cookie` بمستوى الموقع،
    /// والمسقَط يُسجَّل باسمه في اللوحة.
    pub fn on_shields_response(
        &mut self,
        tab_id: u64,
        cookie_mode: CookieBlockMode,
        is_third_party: bool,
        set_cookie_headers: &[String],
    ) -> ShieldsResponseOutcome {
        self.shields_events += 1;
        let set_cookie = filter_set_cookie_headers(cookie_mode, is_third_party, set_cookie_headers);
        let log = self.tab_log(tab_id);
        for name in &set_cookie.dropped_names {
            log.record(BlockedKind::Cookie, name);
        }
        ShieldsResponseOutcome {
            set_cookie,
            counters: log.counters(),
        }
    }

    /// لقطة لوحة تبويب: عدّادات وتفاصيل الصفحة الحالية.
    pub fn shields_panel(
        &self,
        tab_id: u64,
    ) -> (
        PanelCounters,
        Vec<onyx_rust_shields::panel::BlockedResource>,
    ) {
        match self.tab_logs.get(&tab_id) {
            Some(log) => (log.counters(), log.entries().to_vec()),
            None => (PanelCounters::default(), Vec::new()),
        }
    }

    /// خطة farbling موقع بمستواه المحسوم وtoken الجلسة.
    pub fn on_shields_farbling_plan(
        &mut self,
        level: FarblingLevel,
        origin_host: &str,
        token: FarblingToken,
    ) -> FarblingPlan {
        self.shields_events += 1;
        farbling_plan(level, origin_host, token)
    }

    /// تحقق عناوين محلي؛ الرصيد والبثّ بوابتهما خدمتنا.
    pub fn on_wallet_local(
        &mut self,
        eth_address: &str,
        solana_address: &str,
    ) -> WalletLocalOutcome {
        self.wallet_events += 1;
        let eth_valid = EthAddress::is_valid_address(eth_address);
        let eth_checksum = eth_valid
            .then(|| {
                EthAddress::from_0x_hex(&eth_address.to_ascii_lowercase())
                    .map(|address| address.to_checksum_address(Uint256::ZERO))
            })
            .flatten();
        WalletLocalOutcome {
            eth_valid,
            eth_checksum,
            solana_valid: SolanaAddress::from_base58(solana_address).is_some(),
            gate: Wave14dGate::NeedsOwnService,
        }
    }

    /// أهلية Ads بشروط على prefs محلية؛ الكتالوج
    /// والتأكيد بوابتهما خدمتنا. Regex الشروط حدّ مضيف:
    /// بلا محرك RE2 عندنا لا تطابق regex (glob فقط)،
    /// كما حدّ وحدة المطابِق المترجمة.
    pub fn on_ads_local(
        &mut self,
        prefs: &BTreeMap<String, String>,
        conditions: &ConditionMatcherMap,
        now_unix_micros: i64,
    ) -> AdsLocalOutcome {
        self.ads_events += 1;
        let eligible = match_conditions(
            &|path| prefs.get(path).cloned(),
            &|_, _| false,
            now_unix_micros,
            conditions,
        );
        AdsLocalOutcome {
            eligible,
            gate: Wave14dGate::NeedsOwnService,
        }
    }

    /// قرار مساهمة Rewards محلي؛ الدفع بوابته خدمتنا.
    pub fn on_rewards_local(
        &mut self,
        rewards_type: RewardsType,
        wallet_type: &str,
        amount: f64,
        partial: bool,
        balance: f64,
    ) -> RewardsLocalOutcome {
        self.rewards_events += 1;
        let mut amount = amount;
        let enough_funds = have_enough_funds_to_contribute(&mut amount, partial, balance);
        RewardsLocalOutcome {
            enough_funds,
            votes: get_votes_from_amount(amount),
            amount,
            report_type: get_report_type_from_rewards_type(rewards_type),
            processor: get_processor(wallet_type),
            next_processor: get_next_processor(wallet_type),
            gate: Wave14dGate::NeedsOwnService,
        }
    }
}

// حفظ دائم (موجة 15ج): عدّادات أحداث Wallet/Ads/
// Rewards/Shields؛ سجلات لوحات التبويبات حالة جلسة
// تبويب لا تُحفظ.
impl crate::profile_store::PersistedProfileService for ProfileWave14d {
    const SECTION: &'static str = "wave14d";

    fn export_persisted_state(&self) -> serde_json::Value {
        serde_json::json!({
            "shields_events": self.shields_events,
            "wallet_events": self.wallet_events,
            "ads_events": self.ads_events,
            "rewards_events": self.rewards_events,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::state_u64;
        let mut applied = 0;
        for (key, field) in [
            ("shields_events", &mut self.shields_events),
            ("wallet_events", &mut self.wallet_events),
            ("ads_events", &mut self.ads_events),
            ("rewards_events", &mut self.rewards_events),
        ] {
            if let Some(value) = state_u64(state, key) {
                *field = value;
                applied += 1;
            }
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shields_tab_log_cookies_and_navigation() {
        let mut service = ProfileWave14d::default();
        service.on_shields_navigation(7);
        let counters =
            service.on_shields_blocked(7, BlockedKind::AdsTracker, "https://ads.example/a.js");
        assert_eq!(counters.ads_trackers, 1);
        // طلب طرف ثالث قياسي: الكوكيز تُجرَّد وتُسجَّل.
        let request = service.on_shields_request(
            7,
            "https://tracker.example/pixel",
            CookieBlockMode::CrossSiteBlocked,
            true,
        );
        assert!(request.strip_cookie_header);
        assert_eq!(request.counters.cookies, 1);
        // ردّه: زرع كوكي يُسقَط وCHIPS تمرّ، والمسقَط بالاسم.
        let response = service.on_shields_response(
            7,
            CookieBlockMode::CrossSiteBlocked,
            true,
            &[
                "tracker=1; Path=/".to_string(),
                "chips=1; Secure; Partitioned; SameSite=None".to_string(),
            ],
        );
        assert_eq!(response.set_cookie.kept.len(), 1);
        assert_eq!(
            response.set_cookie.dropped_names,
            vec!["tracker".to_string()]
        );
        assert_eq!(response.counters.cookies, 2);
        let (counters, entries) = service.shields_panel(7);
        assert_eq!(counters.total(), 3);
        assert_eq!(entries.len(), 3);
        // تنقّل جديد يصفّر؛ تبويب آخر مستقل.
        service.on_shields_navigation(7);
        assert_eq!(service.shields_panel(7).0.total(), 0);
        assert_eq!(service.shields_panel(8).0.total(), 0);
        // خطة farbling محسومة من الخدمة نفسها.
        let plan = service.on_shields_farbling_plan(
            FarblingLevel::Balanced,
            "site.example",
            FarblingToken([1, 2]),
        );
        assert!(plan.mask_webgl_renderer);
        assert_eq!(plan.canvas_channel_delta, 1);
    }

    #[test]
    fn wallet_ads_rewards_local_with_own_service_gates() {
        let mut service = ProfileWave14d::default();
        // عنوان EIP-55 معروف من متجهات الأصل.
        let wallet = service.on_wallet_local(
            "0xde0B295669a9FD93d5F28D9Ec85E40f4cb697BAe",
            "11111111111111111111111111111111",
        );
        assert!(wallet.eth_valid);
        assert_eq!(
            wallet.eth_checksum.as_deref(),
            Some("0xde0B295669a9FD93d5F28D9Ec85E40f4cb697BAe")
        );
        assert!(wallet.solana_valid);
        assert_eq!(wallet.gate, Wave14dGate::NeedsOwnService);
        let bad = service.on_wallet_local("0x123", "not-base58!!");
        assert!(!bad.eth_valid && !bad.solana_valid);

        let mut prefs = BTreeMap::new();
        prefs.insert("ads.enabled".to_string(), "true".to_string());
        let conditions = vec![("ads.enabled".to_string(), "true".to_string())];
        let ads = service.on_ads_local(&prefs, &conditions, 1_727_913_600_000_000);
        assert!(ads.eligible);
        assert_eq!(ads.gate, Wave14dGate::NeedsOwnService);
        let conditions = vec![("ads.enabled".to_string(), "false".to_string())];
        assert!(
            !service
                .on_ads_local(&prefs, &conditions, 1_727_913_600_000_000)
                .eligible
        );

        // مساهمة جزئية تُقصّ إلى الرصيد المحلي.
        let rewards =
            service.on_rewards_local(RewardsType::AutoContribute, "blinded", 10.0, true, 2.5);
        assert!(rewards.enough_funds);
        assert_eq!(rewards.amount, 2.5);
        assert_eq!(rewards.votes, 10);
        assert_eq!(rewards.report_type, ReportType::AutoContribution);
        assert_eq!(rewards.gate, Wave14dGate::NeedsOwnService);
        // كلية فوق الرصيد: لا كفاية، ولا دفع مدّعى.
        let rewards =
            service.on_rewards_local(RewardsType::OneTimeTip, "unknown-wallet", 10.0, false, 2.5);
        assert!(!rewards.enough_funds);
        assert_eq!(rewards.processor, ContributionProcessor::None);
    }
}
