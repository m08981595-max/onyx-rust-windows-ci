//! أحداث wallet/news في موجة 13أ عبر خدمة البروفايل.

use onyx_rust_news::brave_news_p3a::ActionType as NewsActionType;
use onyx_rust_news::initialization_promise::{
    InitializationEffect, State as NewsInitializationState,
};
use onyx_rust_news::subscriptions_snapshot::SubscriptionsSnapshot;
use onyx_rust_wallet::cardano_address::{
    AddressType as CardanoAddressType, CardanoAddress, NetworkTag,
};
use onyx_rust_wallet::f4_jumble::{apply_f4_jumble, revert_f4_jumble};

use super::{ProfileWave13a, Wave13aGate};

/// نتيجة فحص عنوان Cardano محلي؛ الرصيد/الإرسال
/// خادمي بوابته خدمتنا، وعنوان stake وحده لا يصلح
/// وجهة دفع كما الأصل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardanoWalletOutcome {
    pub valid_address: bool,
    pub stake_only: bool,
    pub normalized_address: Option<String>,
    pub cbor_len: usize,
    pub gate: Wave13aGate,
}

/// نتيجة خلط/فك F4Jumble محلي لعنوان Zcash موحّد؛
/// الإرسال خادمي بوابته خدمتنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct F4JumbleOutcome {
    pub output: Option<Vec<u8>>,
    pub gate: Wave13aGate,
}

/// نتيجة تهيئة News المحلية: آثار القرار منفذة على
/// حالة البروفايل، وجلب اللغة بلا مقابل خادمي
/// بوابته NeedsOwnService (الأخبار ملغاة كخدمة).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsInitializationOutcome {
    pub state: NewsInitializationState,
    pub attempts: usize,
    pub subscribed_locale: Option<String>,
    pub subscribed_channel: Option<&'static str>,
    pub retry_delay_secs: Option<i64>,
    pub pending_callbacks_signaled: usize,
    pub gate: Wave13aGate,
}

/// نتيجة حدث قياسات News محلي: سجلات histograms
/// على الجهاز فقط، لا إرسال (بند 40-ج).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsMetricsOutcome {
    pub new_records: Vec<String>,
    pub total_records: usize,
    pub next_report_delay_secs: Option<i64>,
    pub gate: Wave13aGate,
}

impl ProfileWave13a {
    /// تنقل/فحص عنوان Cardano في صفحة محفظة محليًا.
    pub fn on_wallet_cardano_address(&mut self, address: &str) -> CardanoWalletOutcome {
        self.wallet_checks += 1;
        match CardanoAddress::from_string(address) {
            Some(parsed) => CardanoWalletOutcome {
                valid_address: true,
                stake_only: parsed.is_stake_only_address(),
                normalized_address: Some(parsed.to_string()),
                cbor_len: parsed.to_cbor_bytes().len(),
                gate: Wave13aGate::NeedsOwnService,
            },
            None => CardanoWalletOutcome {
                valid_address: false,
                stake_only: false,
                normalized_address: None,
                cbor_len: 0,
                gate: Wave13aGate::InvalidInput,
            },
        }
    }

    /// عنوان Cardano Shelly من حمولة سلّمتها الخزنة
    /// المحلية (هاش دفع/تفويض)؛ التوقيع/الإرسال
    /// بوابتهما خدمتنا وخزنة المستخدم.
    pub fn on_wallet_cardano_shelly_payload(
        &mut self,
        address_type: CardanoAddressType,
        network_tag: NetworkTag,
        payload: &[u8],
    ) -> CardanoWalletOutcome {
        self.wallet_checks += 1;
        match CardanoAddress::from_shelly_payload(address_type, network_tag, payload) {
            Some(parsed) => CardanoWalletOutcome {
                valid_address: true,
                stake_only: parsed.is_stake_only_address(),
                normalized_address: Some(parsed.to_string()),
                cbor_len: parsed.to_cbor_bytes().len(),
                gate: Wave13aGate::NeedsOwnService,
            },
            None => CardanoWalletOutcome {
                valid_address: false,
                stake_only: false,
                normalized_address: None,
                cbor_len: 0,
                gate: Wave13aGate::InvalidInput,
            },
        }
    }

    /// خلط/فك F4Jumble لرسالة عنوان Zcash موحّد
    /// محليًا قبل أي إرسال خادمي مبوّب.
    pub fn on_wallet_f4_jumble(&mut self, message: &[u8], revert: bool) -> F4JumbleOutcome {
        self.wallet_checks += 1;
        let output = if revert {
            revert_f4_jumble(message)
        } else {
            apply_f4_jumble(message)
        };
        F4JumbleOutcome {
            gate: if output.is_some() {
                Wave13aGate::NeedsOwnService
            } else {
                Wave13aGate::InvalidInput
            },
            output,
        }
    }

    /// فتح News: قرار التهيئة على اشتراكات البروفايل؛
    /// `locale` لغة سلّمها المضيف محليًا إن وجدت،
    /// وغيابها يعني جلبًا خادميًا مبوّبًا بلا مقابل
    /// (لا News server عندنا، بند 40).
    pub fn on_news_initialization(
        &mut self,
        is_enabled: bool,
        subscriptions: &SubscriptionsSnapshot,
        locale: Option<&str>,
    ) -> NewsInitializationOutcome {
        self.news_events += 1;
        if !is_enabled {
            return NewsInitializationOutcome {
                state: self.news_initialization.state(),
                attempts: self.news_initialization.attempts_for_testing(),
                subscribed_locale: None,
                subscribed_channel: None,
                retry_delay_secs: None,
                pending_callbacks_signaled: 0,
                gate: Wave13aGate::DisabledByDecision,
            };
        }

        self.news_boundary.enabled = true;
        self.news_boundary.subscriptions = subscriptions.clone();
        let mut effects = self
            .news_initialization
            .once_initialized(true, subscriptions);
        let mut outcome = NewsInitializationOutcome {
            state: self.news_initialization.state(),
            attempts: self.news_initialization.attempts_for_testing(),
            subscribed_locale: None,
            subscribed_channel: None,
            retry_delay_secs: None,
            pending_callbacks_signaled: 0,
            gate: Wave13aGate::NeedsOwnService,
        };

        loop {
            let mut next = Vec::new();
            for effect in effects {
                match effect {
                    InitializationEffect::GetLocale => match locale {
                        Some(locale) => {
                            next = self.news_initialization.on_got_locale(locale);
                        }
                        None => {
                            // جلب لغة الناشرين خدمة خادمية
                            // بلا مقابل؛ الحالة تبقى
                            // Initializing كما الأصل حتى
                            // تصل لغة محلية.
                        }
                    },
                    InitializationEffect::SetChannelSubscribed { locale, channel } => {
                        outcome.subscribed_locale = Some(locale);
                        outcome.subscribed_channel = Some(channel);
                    }
                    InitializationEffect::ScheduleRetry { delay_secs } => {
                        outcome.retry_delay_secs = Some(delay_secs);
                    }
                    InitializationEffect::SignalComplete { pending_callbacks } => {
                        outcome.pending_callbacks_signaled = pending_callbacks;
                    }
                    InitializationEffect::RunCallbackNow => {
                        outcome.pending_callbacks_signaled = 1;
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            effects = next;
        }

        outcome.state = self.news_initialization.state();
        outcome.attempts = self.news_initialization.attempts_for_testing();
        outcome
    }

    /// بدء جلسة News: قياسات محلية فقط.
    pub fn on_news_metrics_session_start(&mut self, now_unix_secs: i64) -> NewsMetricsOutcome {
        self.news_events += 1;
        self.news_boundary.last_session_unix_secs = now_unix_secs;
        let before = self.news_boundary.records.len();
        let mut metrics = self.take_news_metrics();
        metrics.record_at_session_start(&mut self.news_boundary, now_unix_secs);
        self.news_metrics = Some(metrics);
        self.metrics_outcome(before, None)
    }

    /// تهيئة قياسات News عند الإقلاع: تسجيل محلي
    /// وموعد تقرير تالٍ يجدوله المضيف.
    pub fn on_news_metrics_at_init(&mut self, now_unix_secs: i64) -> NewsMetricsOutcome {
        self.news_events += 1;
        let before = self.news_boundary.records.len();
        let mut metrics = self.take_news_metrics();
        let next_report_delay_secs = metrics.record_at_init(&mut self.news_boundary, now_unix_secs);
        self.news_metrics = Some(metrics);
        self.metrics_outcome(before, Some(next_report_delay_secs))
    }

    /// فعل بطاقة News (مشاهدة/زيارة/مرشح) وعمق نقر:
    /// عدّ أسبوعي محلي ودلاء كما الأصل.
    pub fn on_news_metrics_action(
        &mut self,
        action: NewsActionType,
        count_delta: u64,
        visit_card_depth: u32,
    ) -> NewsMetricsOutcome {
        self.news_events += 1;
        let before = self.news_boundary.records.len();
        let mut metrics = self.take_news_metrics();
        metrics.record_total_action_count(&mut self.news_boundary, action, count_delta);
        if visit_card_depth > 0 {
            metrics.record_visit_card_depth(&mut self.news_boundary, visit_card_depth);
        }
        self.news_metrics = Some(metrics);
        self.metrics_outcome(before, None)
    }

    /// تغيّر إعداد/ناشري/قنوات News: قياسات محلية
    /// على لقطة اشتراكات حديثة من المضيف.
    pub fn on_news_metrics_subscriptions_changed(
        &mut self,
        subscriptions: &SubscriptionsSnapshot,
        now_unix_secs: i64,
    ) -> NewsMetricsOutcome {
        self.news_events += 1;
        self.news_boundary.subscriptions = subscriptions.clone();
        let before = self.news_boundary.records.len();
        let mut metrics = self.take_news_metrics();
        metrics.on_config_changed(&mut self.news_boundary, now_unix_secs);
        metrics.on_publishers_changed(&mut self.news_boundary, now_unix_secs);
        metrics.on_channels_changed(&mut self.news_boundary, now_unix_secs);
        self.news_metrics = Some(metrics);
        self.metrics_outcome(before, None)
    }

    fn take_news_metrics(&mut self) -> onyx_rust_news::brave_news_p3a::NewsMetrics {
        // بناء كسول ثم أخذ مؤقت حتى لا يتعارض استعارة
        // الحد مع القياسات.
        let _ = self.news_metrics();
        self.news_metrics.take().expect("built above")
    }

    fn metrics_outcome(
        &self,
        before: usize,
        next_report_delay_secs: Option<i64>,
    ) -> NewsMetricsOutcome {
        NewsMetricsOutcome {
            new_records: self.news_boundary.records[before..].to_vec(),
            total_records: self.news_boundary.records.len(),
            next_report_delay_secs,
            // لا إرسال أصلًا (بند 40-ج)؛ البوابة تعني
            // أن أي رفع خادمي بلا مقابل ولا يحدث.
            gate: Wave13aGate::NeedsOwnService,
        }
    }
}
