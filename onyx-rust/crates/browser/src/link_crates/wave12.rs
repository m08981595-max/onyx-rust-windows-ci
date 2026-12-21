//! موجة 12: أحداث LinkedCrates حقيقية لوحدات wallet/news
//! الجديدة عبر خدمة البروفايل (profile_wave7/wave12).
//! قرارات محلية فقط؛ الأفعال الخادمية بوابتها
//! NeedsOwnService داخل الخدمة، بلا وجهات/مفاتيح Brave.
//! ملف فرعي حتى لا تتجاوز عقدة `link_crates/mod.rs` حد
//! 150 حافة.

use std::collections::HashSet;

use super::LinkedCrates;
use crate::profile_wave7::{
    BitcoinWalletOutcome, BtcSerializeOutcome, NewsCombinedFeedOutcome, SolanaTxHeaderOutcome,
    Wave7Gate,
};
use onyx_rust_news::brave_news_mojom::Value;
use onyx_rust_news::subscriptions_snapshot::{DirectFeed, SubscriptionsSnapshot};
use onyx_rust_wallet::solana_utils::BlockchainToken;

impl LinkedCrates {
    /// تنقل/فحص عنوان Bitcoin محليًا في صفحة محفظة مع
    /// رسم مقترح من المضيف.
    pub fn on_wallet_bitcoin_navigation(
        &mut self,
        address: &str,
        fee_rate_sat_per_vbyte: f64,
        vbytes: u32,
    ) -> BitcoinWalletOutcome {
        self.profile_wave7
            .on_wallet_bitcoin_address(address, fee_rate_sat_per_vbyte, vbytes)
    }

    /// عنوان Segwit استقبال من مفتاح عام سلّمته الخزنة.
    pub fn on_wallet_bitcoin_segwit_address(
        &mut self,
        pubkey: &[u8],
        testnet: bool,
    ) -> (String, Wave7Gate) {
        self.profile_wave7
            .on_wallet_bitcoin_segwit_address(pubkey, testnet)
    }

    /// تجميع هيكل معاملة Bitcoin غير موقعة محليًا؛
    /// التوقيع/البثّ بوابتهما خدمتنا وخزنة المستخدم.
    pub fn on_wallet_btc_serialize(
        &mut self,
        version: u32,
        inputs: &[([u8; 32], u32, u32)],
        outputs: &[(u64, &[u8])],
        locktime: u32,
    ) -> BtcSerializeOutcome {
        self.profile_wave7
            .on_wallet_btc_serialize(version, inputs, outputs, locktime)
    }

    /// رأس معاملة Solana وفحوص ترميز طلب محلي.
    #[allow(clippy::too_many_arguments)]
    pub fn on_wallet_solana_tx_header(
        &mut self,
        signatures_count: u8,
        account_count: u16,
        compact_payload: &[u8],
        commitment: &str,
        encoding: &str,
        token: &BlockchainToken,
        key_array_text: &str,
        key_len: usize,
        dict: &[(&str, &str)],
        dict_key: &str,
    ) -> SolanaTxHeaderOutcome {
        self.profile_wave7.on_wallet_solana_tx_header(
            signatures_count,
            account_count,
            compact_payload,
            commitment,
            encoding,
            token,
            key_array_text,
            key_len,
            dict,
            dict_key,
        )
    }

    /// خلاصة News مدمجة وصلت من حدّ خدمتنا المقابلة أو
    /// ملف محلي: تحليل وبناء محليان في البروفايل؛ الجلب
    /// نفسه بوابته خدمتنا.
    pub fn on_news_combined_feed_received(
        &mut self,
        feed_value: &Value,
        publishers_value: Option<&Value>,
        history_hosts: &HashSet<String>,
        subscriptions: &SubscriptionsSnapshot,
        now_unix_secs: i64,
    ) -> NewsCombinedFeedOutcome {
        self.profile_wave7.on_news_combined_feed_received(
            feed_value,
            publishers_value,
            history_hosts,
            subscriptions,
            now_unix_secs,
        )
    }

    /// خلاصات مباشرة اشترك فيها المستخدم محليًا.
    pub fn on_news_direct_feeds(
        &mut self,
        direct_feeds: &[DirectFeed],
        subscriptions: &SubscriptionsSnapshot,
    ) -> (usize, usize, Wave7Gate) {
        self.profile_wave7
            .on_news_direct_feeds(direct_feeds, subscriptions)
    }

    /// اسم قناة قديم من اشتراك/ناشر يُرحَّل ويُفحص محليًا.
    pub fn on_news_channel_lookup(
        &mut self,
        channel: &str,
        locale: &str,
        publisher_id: &str,
    ) -> (String, bool, Vec<String>, Wave7Gate) {
        self.profile_wave7
            .on_news_channel_lookup(channel, locale, publisher_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onyx_rust_news::brave_news_mojom::DictValue;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn wave12_wallet_news_events() {
        let mut linked = LinkedCrates::default();
        let bitcoin =
            linked.on_wallet_bitcoin_navigation("34jnjFM4SbaB7Q8aMtNDG849RQ1gUYgpgo", 10.0, 141);
        assert!(bitcoin.valid_address);
        assert_eq!(bitcoin.fee_sats, 1410);
        assert_eq!(bitcoin.gate, Wave7Gate::NeedsOwnService);

        let serialized = linked.on_wallet_btc_serialize(2, &[([0x22; 32], 0, 0xffff_ffff)], &[], 0);
        assert!(serialized.tx_len > 0);

        let header = linked.on_wallet_solana_tx_header(
            0,
            1,
            &[1, 7],
            "processed",
            "jsonParsed",
            &BlockchainToken::default(),
            "[9]",
            1,
            &[("x", "255")],
            "x",
        );
        assert_eq!(header.decoded_signatures_count, Some(0));
        assert_eq!(header.compact_array, Some(vec![7]));
        assert!(!header.is_spl_token);

        let mut publisher = DictValue::new();
        publisher.set("publisher_id", Value::String("111".to_string()));
        publisher.set("publisher_name", Value::String("First".to_string()));
        publisher.set("category", Value::String("Top News".to_string()));
        publisher.set(
            "site_url",
            Value::String("https://one.example.com".to_string()),
        );
        publisher.set(
            "feed_url",
            Value::String("https://one.example.com/feed".to_string()),
        );
        let mut locale = DictValue::new();
        locale.set("locale", Value::String("en_US".to_string()));
        locale.set(
            "channels",
            Value::List(vec![Value::String("Top Sources".to_string())]),
        );
        publisher.set("locales", Value::List(vec![Value::Dict(locale)]));
        let publishers = Value::List(vec![Value::Dict(publisher)]);

        let mut item = DictValue::new();
        for (key, value) in [
            ("content_type", "article"),
            ("url", "https://one.example.com/a"),
            ("padded_img", "https://example.com/img.jpg.pad"),
            ("publisher_id", "111"),
            ("publisher_name", "First"),
            ("title", "Title"),
            ("description", "Description"),
            ("category", "Top News"),
            ("publish_time", "2026-12-21 08:00:00"),
        ] {
            item.set(key, Value::String(value.to_string()));
        }
        let mut second = item.clone();
        second.set(
            "url",
            Value::String("https://one.example.com/b".to_string()),
        );
        second.set("category", Value::String("Technology".to_string()));
        let feed_value = Value::List(vec![Value::Dict(item), Value::Dict(second)]);
        let subscriptions = SubscriptionsSnapshot::new(
            BTreeSet::new(),
            BTreeSet::new(),
            Vec::new(),
            BTreeMap::from([("en_US".to_string(), vec!["Top Sources".to_string()])]),
        );
        let outcome = linked.on_news_combined_feed_received(
            &feed_value,
            Some(&publishers),
            &HashSet::new(),
            &subscriptions,
            1_767_225_600,
        );
        assert_eq!(outcome.items_parsed, 2);
        assert_eq!(outcome.pages, 1);
        assert_eq!(
            outcome.featured_url.as_deref(),
            Some("https://one.example.com/a")
        );

        let (publishers, _, _) = linked.on_news_direct_feeds(
            &[DirectFeed {
                id: "direct-1".to_string(),
                url: "https://direct.example.com/feed.xml".to_string(),
                title: "Direct".to_string(),
            }],
            &subscriptions,
        );
        assert_eq!(publishers, 2);
        let (migrated, is_top, _, _) = linked.on_news_channel_lookup("Sport", "en_US", "111");
        assert_eq!(migrated, "Sports");
        assert!(!is_top);
    }
}
