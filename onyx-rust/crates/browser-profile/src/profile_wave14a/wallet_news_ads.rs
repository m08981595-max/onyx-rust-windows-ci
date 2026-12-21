//! أحداث wallet/news/ads في موجة 14أ عبر البروفايل.

use std::time::Duration;

use onyx_rust_ads::database_statement_util::time_to_sql_value_as_string;
use onyx_rust_ads::time_formatting_util::{
    format_approximate_duration, friendly_date_and_time, time_to_privacy_preserving_iso8601,
};
use onyx_rust_ads::time_util::{
    local_time_at_beginning_of_previous_month, local_time_at_beginning_of_this_month,
    local_time_at_end_of_previous_month, local_time_at_end_of_this_month,
    minutes_elapsed_since_local_midnight,
};
use onyx_rust_news::brave_news_pref_manager::Configuration;
use onyx_rust_news::locales_helper::UserEnabled;
use onyx_rust_wallet::brave_wallet_types::Uint256;
use onyx_rust_wallet::eth_abi_utils::{
    extract_address_from_tuple, extract_function_selector_and_args_from_call,
    extract_string_from_tuple, TupleEncoder,
};
use onyx_rust_wallet::eth_address::EthAddress;

use super::{ProfileWave14a, Wave14aGate};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EthAbiOutcome {
    pub encoded_len: usize,
    pub selector: Option<[u8; 4]>,
    pub decoded_address: Option<String>,
    pub decoded_string: Option<String>,
    pub gate: Wave14aGate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsPrefOutcome {
    pub direct_feed_id: String,
    pub direct_feed_count: usize,
    pub enabled_publishers: usize,
    pub subscribed_channels: Vec<String>,
    pub is_enabled: bool,
    pub gate: Wave14aGate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdsTimeOutcome {
    pub minutes_since_midnight: i64,
    pub beginning_of_this_month_ms: i64,
    pub end_of_this_month_ms: i64,
    pub beginning_of_previous_month_ms: i64,
    pub end_of_previous_month_ms: i64,
    pub privacy_iso8601: String,
    pub friendly: String,
    pub approximate_duration: String,
    pub backoff_fire_times_ms: Vec<i64>,
    pub sql_time_value: String,
    pub gate: Wave14aGate,
}

impl ProfileWave14a {
    /// ترميز استدعاء ABI محلي وفكّه تحققًا؛ إرسال
    /// المعاملة خادمي بوابته خدمتنا.
    pub fn on_wallet_eth_abi_call(
        &mut self,
        selector: [u8; 4],
        address: &str,
        text: &str,
        amount: u64,
    ) -> EthAbiOutcome {
        self.wallet_events += 1;
        let Some(address) = EthAddress::from_0x_hex(address) else {
            return EthAbiOutcome {
                encoded_len: 0,
                selector: None,
                decoded_address: None,
                decoded_string: None,
                gate: Wave14aGate::InvalidInput,
            };
        };
        let mut encoder = TupleEncoder::new();
        encoder
            .add_address(&address)
            .add_uint256(Uint256::from_u64(amount))
            .add_string(text);
        let encoded = encoder.encode_with_selector(&selector);
        let decoded = extract_function_selector_and_args_from_call(&encoded);
        let (decoded_selector, decoded_address, decoded_string) = match decoded {
            Some((selector_bytes, args)) => (
                Some(*selector_bytes),
                extract_address_from_tuple(args, 0).map(|value| value.to_hex()),
                extract_string_from_tuple(args, 2),
            ),
            None => (None, None, None),
        };
        EthAbiOutcome {
            encoded_len: encoded.len(),
            selector: decoded_selector,
            decoded_address,
            decoded_string,
            gate: Wave14aGate::NeedsOwnService,
        }
    }

    /// اشتراكات News محلية: خلاصة مباشرة وناشر وقناة
    /// وإعداد؛ جلب الخلاصات بوابته خدمتنا (لا News
    /// server).
    pub fn on_news_pref_event(
        &mut self,
        direct_feed_url: &str,
        direct_feed_title: &str,
        publisher_id: &str,
        locale: &str,
        channel: &str,
        now_value: &str,
    ) -> NewsPrefOutcome {
        self.news_events += 1;
        self.news_pref_manager.prefs_mut().now_value = now_value.to_string();
        self.news_pref_manager.set_config(Configuration {
            is_opted_in: true,
            show_on_ntp: true,
            open_articles_in_new_tab: true,
        });
        let direct_feed_id = self
            .news_pref_manager
            .add_direct_publisher(direct_feed_url, direct_feed_title);
        self.news_pref_manager
            .set_publisher_subscribed(publisher_id, UserEnabled::Enabled);
        self.news_pref_manager
            .set_channel_subscribed(locale, channel, true);
        let subscriptions = self.news_pref_manager.get_subscriptions();
        NewsPrefOutcome {
            direct_feed_id,
            direct_feed_count: subscriptions.direct_feeds().len(),
            enabled_publishers: subscriptions.enabled_publishers().len(),
            subscribed_channels: subscriptions
                .channels()
                .get(locale)
                .cloned()
                .unwrap_or_default(),
            is_enabled: self.news_pref_manager.is_enabled(),
            gate: Wave14aGate::NeedsOwnService,
        }
    }

    /// حدود شهر وتنسيق وتراجع مؤقّت Ads محليًا؛
    /// جدولة المضيف الفعلية عند حدّه، وأي جلب
    /// كتالوج بوابته خدمتنا.
    pub fn on_ads_time_event(&mut self, now_ms: i64, delay_secs: u64) -> AdsTimeOutcome {
        self.ads_events += 1;
        self.ads_boundary.now_ms = now_ms;
        self.ads_backoff_timer.timer_mut().boundary_mut().now_ms = now_ms;

        let outcome = AdsTimeOutcome {
            minutes_since_midnight: minutes_elapsed_since_local_midnight(
                &self.ads_boundary,
                now_ms,
            ),
            beginning_of_this_month_ms: local_time_at_beginning_of_this_month(&self.ads_boundary),
            end_of_this_month_ms: local_time_at_end_of_this_month(&self.ads_boundary),
            beginning_of_previous_month_ms: local_time_at_beginning_of_previous_month(
                &self.ads_boundary,
            ),
            end_of_previous_month_ms: local_time_at_end_of_previous_month(&self.ads_boundary),
            privacy_iso8601: time_to_privacy_preserving_iso8601(&self.ads_boundary, now_ms),
            friendly: friendly_date_and_time(&self.ads_boundary, now_ms, true),
            approximate_duration: format_approximate_duration(Duration::from_secs(delay_secs)),
            backoff_fire_times_ms: Vec::new(),
            sql_time_value: time_to_sql_value_as_string(now_ms * 1000),
            gate: Wave14aGate::NeedsOwnService,
        };

        let first = self
            .ads_backoff_timer
            .start_with_privacy(Duration::from_secs(delay_secs), Box::new(|| {}));
        let second = self
            .ads_backoff_timer
            .start_with_privacy(Duration::from_secs(delay_secs), Box::new(|| {}));

        AdsTimeOutcome {
            backoff_fire_times_ms: vec![first, second],
            ..outcome
        }
    }
}
