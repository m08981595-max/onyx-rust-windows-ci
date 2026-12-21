//! موجة 12: توصيل إنتاجي لوحدات wallet/news الجديدة
//! (bitcoin_utils/btc_like_serializer_stream/solana_utils
//! وbrave_news_mojom/channel_migrator/combined_feed_parsing/
//! publishers_parsing/channels_controller/feed_building)
//! عبر خدمة بروفايل wave7 بأحداث حقيقية. قرارات محلية
//! فقط؛ أي فعل خادمي (بثّ معاملة/رصيد/جلب خلاصة أو
//! ناشرين) بوابته NeedsOwnService، بلا وجهات/مفاتيح
//! Brave. حدود مضيف الوحدات (خلط/hash/وقت نسبي/feature)
//! تُسلَّم هنا من البروفايل كما وثّقتها الوحدات.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use onyx_rust_news::brave_news_mojom::{Feed, Publishers, Value};
use onyx_rust_news::channel_migrator::get_migrated_channel;
use onyx_rust_news::channels_controller::{
    get_channels_for_publisher, get_channels_from_publishers, K_TOP_NEWS_CHANNEL,
    K_TOP_SOURCES_CHANNEL,
};
use onyx_rust_news::combined_feed_parsing::{parse_feed_items, CombinedFeedParseContext};
use onyx_rust_news::features::brave_news_feed_update_enabled_by_default;
use onyx_rust_news::feed_building::{build_feed, BuildFeedContext};
use onyx_rust_news::publishers_parsing::{
    parse_combined_publisher_list, parse_direct_publisher_list,
};
use onyx_rust_news::subscriptions_snapshot::{DirectFeed, SubscriptionsSnapshot};
use onyx_rust_wallet::bitcoin_utils::{
    apply_fee_rate, decode_bitcoin_address, pubkey_to_segwit_address, BitcoinAddressType,
    K_BITCOIN_CHANGE_INDEX, K_BITCOIN_RECEIVE_INDEX, K_BITCOIN_SIG_HASH_ALL,
};
use onyx_rust_wallet::btc_like_serializer_stream::BtcLikeSerializerStream;
use onyx_rust_wallet::hex_utils::to_hex_unprefixed;
use onyx_rust_wallet::solana_utils::{
    compact_array_decode, compact_u16_decode, compact_u16_encode, extend_with_empty_signatures,
    get_uint8_from_string_dict, is_spl_token, is_valid_commitment_string, is_valid_encoding_string,
    uint8_array_decode, BlockchainToken,
};

use super::{ProfileWave7, Wave7Gate};

/// حالة موجة 12 داخل خدمة wave7: ناشرو News المحليون
/// وآخر خلاصة مبنية وبذرة خلط المضيف؛ لا أسرار ولا وجهات.
#[derive(Default)]
pub struct Wave12State {
    news_publishers: Publishers,
    last_news_feed: Option<Feed>,
    shuffle_seed: u64,
}

/// نتيجة فحص عنوان Bitcoin محلي (bitcoin_utils): نوع
/// وشبكة وحمولة ورسم بسقف؛ الإرسال/الرصيد خادمي بوابته
/// خدمتنا.
#[derive(Debug, Clone, PartialEq)]
pub struct BitcoinWalletOutcome {
    pub valid_address: bool,
    pub address_type: Option<BitcoinAddressType>,
    pub testnet: bool,
    pub pubkey_hash_hex: Option<String>,
    pub fee_sats: u64,
    pub sig_hash_all: u8,
    pub receive_index: u32,
    pub change_index: u32,
    pub gate: Wave7Gate,
}

/// نتيجة تجميع هيكل معاملة Bitcoin محلي
/// (btc_like_serializer_stream): بايتات بصيغة المعاملة؛
/// التوقيع والبثّ بوابتهما خدمتنا/خزنة المستخدم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BtcSerializeOutcome {
    pub tx_hex: String,
    pub tx_len: usize,
    pub gate: Wave7Gate,
}

/// نتيجة رأس معاملة Solana محلي (solana_utils):
/// compact-u16 لعدد التواقيع وتواقيع فارغة وعدد حسابات،
/// وفحوص التزام/ترميز/SPL؛ الإرسال خادمي بوابته خدمتنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolanaTxHeaderOutcome {
    pub header_hex: String,
    pub header_len: usize,
    pub decoded_signatures_count: Option<u16>,
    pub compact_array: Option<Vec<u8>>,
    pub valid_commitment: bool,
    pub valid_encoding: bool,
    pub is_spl_token: bool,
    pub key_bytes_len: Option<usize>,
    pub dict_byte: Option<u8>,
    pub gate: Wave7Gate,
}

/// نتيجة حدث خلاصة News مدمجة وصلت من حدّ خدمتنا
/// المقابلة أو ملف محلي: تحليل ناشرين وعناصر وبناء
/// خلاصة محليًا؛ الجلب نفسه بوابته خدمتنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsCombinedFeedOutcome {
    pub publishers: usize,
    pub items_parsed: usize,
    pub pages: usize,
    pub featured_url: Option<String>,
    pub first_card_url: Option<String>,
    pub feed_hash: String,
    pub gate: Wave7Gate,
}

/// وصف وقت نسبي عربي بسيط عند المضيف (حدّ `ui::TimeFormat`
/// المترجم في الوحدة؛ لا نص Brave منقول).
fn relative_time_description(delta_secs: i64) -> String {
    let delta = delta_secs.max(0);
    if delta < 60 {
        format!("منذ {delta} ثانية")
    } else if delta < 3600 {
        format!("منذ {} دقيقة", delta / 60)
    } else if delta < 86_400 {
        format!("منذ {} ساعة", delta / 3600)
    } else {
        format!("منذ {} يوم", delta / 86_400)
    }
}

impl ProfileWave7 {
    /// حدث فحص عنوان Bitcoin في صفحة محفظة/تنقل مع رسم
    /// مقترح بحجم معاملة افتراضي سلّمه المضيف.
    pub fn on_wallet_bitcoin_address(
        &mut self,
        address: &str,
        fee_rate_sat_per_vbyte: f64,
        vbytes: u32,
    ) -> BitcoinWalletOutcome {
        self.wallet_checks += 1;
        let fee_sats = apply_fee_rate(fee_rate_sat_per_vbyte, vbytes);
        match decode_bitcoin_address(address) {
            Some(decoded) => BitcoinWalletOutcome {
                valid_address: true,
                address_type: Some(decoded.address_type),
                testnet: decoded.testnet,
                pubkey_hash_hex: Some(to_hex_unprefixed(&decoded.pubkey_hash)),
                fee_sats,
                sig_hash_all: K_BITCOIN_SIG_HASH_ALL,
                receive_index: K_BITCOIN_RECEIVE_INDEX,
                change_index: K_BITCOIN_CHANGE_INDEX,
                gate: Wave7Gate::NeedsOwnService,
            },
            None => BitcoinWalletOutcome {
                valid_address: false,
                address_type: None,
                testnet: false,
                pubkey_hash_hex: None,
                fee_sats,
                sig_hash_all: K_BITCOIN_SIG_HASH_ALL,
                receive_index: K_BITCOIN_RECEIVE_INDEX,
                change_index: K_BITCOIN_CHANGE_INDEX,
                gate: Wave7Gate::InvalidInput,
            },
        }
    }

    /// عنوان Segwit استقبال من مفتاح عام محلي سلّمته
    /// الخزنة (bitcoin_utils)؛ المفتاح الخاص لا يمر هنا.
    pub fn on_wallet_bitcoin_segwit_address(
        &mut self,
        pubkey: &[u8],
        testnet: bool,
    ) -> (String, Wave7Gate) {
        self.wallet_checks += 1;
        (
            pubkey_to_segwit_address(pubkey, testnet),
            Wave7Gate::NeedsOwnService,
        )
    }

    /// تجميع هيكل معاملة Bitcoin غير موقعة محليًا
    /// بتيار التسلسل المترجم: إصدار ومدخلات (txid
    /// معكوسًا كما الصيغة) ومخرجات وقفل وSIGHASH_ALL.
    /// سكربتات فارغة للمدخلات حتى التوقيع عند الخزنة.
    #[allow(clippy::too_many_arguments)]
    pub fn on_wallet_btc_serialize(
        &mut self,
        version: u32,
        inputs: &[([u8; 32], u32, u32)],
        outputs: &[(u64, &[u8])],
        locktime: u32,
    ) -> BtcSerializeOutcome {
        self.wallet_checks += 1;
        let mut stream = BtcLikeSerializerStream::new();
        stream.push32(version);
        stream.push_compact_size(inputs.len() as u64);
        for (txid, vout, sequence) in inputs {
            stream.push_bytes_reversed(txid);
            stream.push32(*vout);
            stream.push_size_and_bytes(&[]);
            stream.push32(*sequence);
        }
        stream.push_compact_size(outputs.len() as u64);
        for (value_sats, script_pubkey) in outputs {
            stream.push64(*value_sats);
            stream.push_size_and_bytes(script_pubkey);
        }
        stream.push32(locktime);
        stream.push8(K_BITCOIN_SIG_HASH_ALL);
        let tx = stream.take();
        BtcSerializeOutcome {
            tx_len: tx.len(),
            tx_hex: to_hex_unprefixed(&tx),
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// رأس معاملة Solana وفحوص ترميزها محليًا
    /// (solana_utils): عدد تواقيع compact وتواقيع فارغة
    /// وعدد حسابات، وفك مصفوفة مدمجة ومفتاح نصي وقاموس
    /// بايت سلّمها المضيف من طلب محلي.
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
        self.wallet_checks += 1;
        let mut header = compact_u16_encode(u16::from(signatures_count));
        extend_with_empty_signatures(&mut header, signatures_count);
        header.extend(compact_u16_encode(account_count));

        let mut reader: &[u8] = &header;
        let decoded_signatures_count = compact_u16_decode(&mut reader);
        let mut payload_reader = compact_payload;
        let compact_array = compact_array_decode(&mut payload_reader);
        let mut key_bytes = Vec::new();
        let key_bytes_len =
            uint8_array_decode(key_array_text, &mut key_bytes, key_len).then_some(key_bytes.len());

        SolanaTxHeaderOutcome {
            header_len: header.len(),
            header_hex: to_hex_unprefixed(&header),
            decoded_signatures_count,
            compact_array,
            valid_commitment: is_valid_commitment_string(commitment),
            valid_encoding: is_valid_encoding_string(encoding),
            is_spl_token: is_spl_token(token),
            key_bytes_len,
            dict_byte: get_uint8_from_string_dict(dict, dict_key),
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// حدث خلاصة News مدمجة: قيمة عناصر وقيمة ناشرين
    /// اختياريتان وصلتا من حدّ خدمتنا/ملف محلي، مع
    /// مضيفي سجل واشتراكات البروفايل ووقت الآن؛ تحليل
    /// وبناء محليان وحفظ آخر خلاصة في حالة البروفايل.
    pub fn on_news_combined_feed_received(
        &mut self,
        feed_value: &Value,
        publishers_value: Option<&Value>,
        history_hosts: &HashSet<String>,
        subscriptions: &SubscriptionsSnapshot,
        now_unix_secs: i64,
    ) -> NewsCombinedFeedOutcome {
        self.news_opens += 1;
        if let Some(publishers_value) = publishers_value {
            if let Some(publishers) = parse_combined_publisher_list(publishers_value) {
                self.wave12.news_publishers = publishers;
            }
        }
        let parse_context = CombinedFeedParseContext {
            feed_update_enabled: brave_news_feed_update_enabled_by_default(cfg!(
                target_os = "android"
            )),
            now_unix_secs,
            relative_time_description: &relative_time_description,
        };
        let items = parse_feed_items(feed_value, &parse_context);
        let items_parsed = items.len();

        // خلط المضيف: xorshift ببذرة وقت/عداد محلية
        // (حدّ RandomShuffle في الوحدة).
        self.wave12.shuffle_seed = self
            .wave12
            .shuffle_seed
            .wrapping_add(now_unix_secs as u64)
            .wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut seed = self.wave12.shuffle_seed | 1;
        let mut shuffle = move |indices: &mut Vec<usize>| {
            for i in (1..indices.len()).rev() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                indices.swap(i, (seed % (i as u64 + 1)) as usize);
            }
        };
        let mut feed = Feed::default();
        let mut build_context = BuildFeedContext {
            now_unix_secs,
            shuffle: &mut shuffle,
            hash_string: &|text: &str| {
                let mut hasher = DefaultHasher::new();
                text.hash(&mut hasher);
                hasher.finish()
            },
        };
        build_feed(
            items,
            history_hosts,
            &self.wave12.news_publishers,
            &mut feed,
            subscriptions,
            &mut build_context,
        );
        let outcome = NewsCombinedFeedOutcome {
            publishers: self.wave12.news_publishers.len(),
            items_parsed,
            pages: feed.pages.len(),
            featured_url: feed
                .featured_item
                .as_ref()
                .map(|item| item.data().url.spec().to_string()),
            first_card_url: feed
                .pages
                .first()
                .and_then(|page| page.items.first())
                .and_then(|card| card.items.first())
                .map(|item| item.data().url.spec().to_string()),
            feed_hash: feed.hash.clone(),
            gate: Wave7Gate::NeedsOwnService,
        };
        self.wave12.last_news_feed = Some(feed);
        outcome
    }

    /// خلاصات مباشرة اشترك فيها المستخدم محليًا تُلحق
    /// ناشرين مباشرين بحالة البروفايل (publishers_parsing)
    /// وتُحسب قنواتها باشتراكاته (channels_controller).
    pub fn on_news_direct_feeds(
        &mut self,
        direct_feeds: &[DirectFeed],
        subscriptions: &SubscriptionsSnapshot,
    ) -> (usize, usize, Wave7Gate) {
        self.news_opens += 1;
        let mut direct_publishers = Vec::new();
        parse_direct_publisher_list(direct_feeds, &mut direct_publishers);
        for publisher in direct_publishers {
            self.wave12
                .news_publishers
                .insert(publisher.publisher_id.clone(), publisher);
        }
        let channels = get_channels_from_publishers(&self.wave12.news_publishers, subscriptions);
        (
            self.wave12.news_publishers.len(),
            channels.len(),
            Wave7Gate::NeedsOwnService,
        )
    }

    /// اسم قناة وصل من اشتراك/ناشر قديم يُرحَّل محليًا
    /// (channel_migrator) مع فحص ثابتَي القنوات وقنوات
    /// ناشر محفوظ في لغة معينة (channels_controller).
    pub fn on_news_channel_lookup(
        &mut self,
        channel: &str,
        locale: &str,
        publisher_id: &str,
    ) -> (String, bool, Vec<String>, Wave7Gate) {
        self.news_opens += 1;
        let migrated = get_migrated_channel(channel);
        let is_top_channel = migrated == K_TOP_NEWS_CHANNEL || migrated == K_TOP_SOURCES_CHANNEL;
        let publisher_channels = self
            .wave12
            .news_publishers
            .get(publisher_id)
            .map(|publisher| {
                get_channels_for_publisher(locale, publisher)
                    .into_iter()
                    .collect()
            })
            .unwrap_or_default();
        (
            migrated,
            is_top_channel,
            publisher_channels,
            Wave7Gate::NeedsOwnService,
        )
    }

    /// آخر خلاصة News مبنية في البروفايل للعرض المحلي.
    pub fn news_last_feed(&self) -> Option<&Feed> {
        self.wave12.last_news_feed.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use onyx_rust_news::brave_news_mojom::DictValue;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn wallet_bitcoin_and_solana_events() {
        let mut service = ProfileWave7::default();
        let outcome = service.on_wallet_bitcoin_address(
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
            23.123,
            141,
        );
        assert!(outcome.valid_address);
        assert_eq!(
            outcome.address_type,
            Some(BitcoinAddressType::WitnessV0PubkeyHash)
        );
        assert!(!outcome.testnet);
        assert_eq!(
            outcome.pubkey_hash_hex.as_deref(),
            Some("751e76e8199196d454941c45d1b3a323f1433bd6")
        );
        assert_eq!(outcome.fee_sats, 3261);
        assert_eq!(outcome.gate, Wave7Gate::NeedsOwnService);
        assert!(
            !service
                .on_wallet_bitcoin_address("nope", 1.0, 10)
                .valid_address
        );

        let (segwit, _) = service.on_wallet_bitcoin_segwit_address(
            &[
                0x02, 0x79, 0xbe, 0x66, 0x7e, 0xf9, 0xdc, 0xbb, 0xac, 0x55, 0xa0, 0x62, 0x95, 0xce,
                0x87, 0x0b, 0x07, 0x02, 0x9b, 0xfc, 0xdb, 0x2d, 0xce, 0x28, 0xd9, 0x59, 0xf2, 0x81,
                0x5b, 0x16, 0xf8, 0x17, 0x98,
            ],
            false,
        );
        assert_eq!(segwit, "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4");

        let serialized = service.on_wallet_btc_serialize(
            2,
            &[([0x11; 32], 1, 0xffff_fffd)],
            &[(50_000, &[0x00, 0x14])],
            0,
        );
        assert_eq!(serialized.gate, Wave7Gate::NeedsOwnService);
        assert!(serialized.tx_hex.starts_with("0200000001"));
        assert!(serialized.tx_hex.ends_with("0000000001"));
        assert_eq!(serialized.tx_len * 2, serialized.tx_hex.len());

        let header = service.on_wallet_solana_tx_header(
            1,
            3,
            &[2, 5, 4, 6],
            "confirmed",
            "base64",
            &BlockchainToken {
                contract_address: "mint".to_string(),
                coin: Some(onyx_rust_wallet::solana_utils::CoinType::Sol),
            },
            "[1, 2, 3, 4]",
            4,
            &[("decimals", "6")],
            "decimals",
        );
        assert_eq!(header.header_len, 1 + 64 + 1);
        assert_eq!(header.decoded_signatures_count, Some(1));
        assert_eq!(header.compact_array, Some(vec![5, 4]));
        assert!(header.valid_commitment);
        assert!(header.valid_encoding);
        assert!(header.is_spl_token);
        assert_eq!(header.key_bytes_len, Some(4));
        assert_eq!(header.dict_byte, Some(6));
        assert_eq!(header.gate, Wave7Gate::NeedsOwnService);
    }

    fn dict_value(pairs: &[(&str, Value)]) -> Value {
        let mut dict = DictValue::new();
        for (key, value) in pairs {
            dict.set(key, value.clone());
        }
        Value::Dict(dict)
    }

    #[test]
    fn news_combined_feed_direct_and_channel_events() {
        let mut service = ProfileWave7::default();
        let publishers = Value::List(vec![dict_value(&[
            ("publisher_id", Value::String("111".to_string())),
            ("publisher_name", Value::String("First".to_string())),
            ("category", Value::String("Top News".to_string())),
            ("enabled", Value::Bool(true)),
            (
                "site_url",
                Value::String("https://one.example.com".to_string()),
            ),
            (
                "feed_url",
                Value::String("https://one.example.com/feed".to_string()),
            ),
            (
                "locales",
                Value::List(vec![dict_value(&[
                    ("locale", Value::String("en_US".to_string())),
                    (
                        "channels",
                        Value::List(vec![Value::String("Tech News".to_string())]),
                    ),
                ])]),
            ),
        ])]);
        let item = |url: &str, category: &str, score: f64| {
            dict_value(&[
                ("content_type", Value::String("article".to_string())),
                ("url", Value::String(url.to_string())),
                (
                    "padded_img",
                    Value::String("https://example.com/img.jpg.pad".to_string()),
                ),
                ("publisher_id", Value::String("111".to_string())),
                ("publisher_name", Value::String("First".to_string())),
                ("title", Value::String("Title".to_string())),
                ("description", Value::String("Description".to_string())),
                ("category", Value::String(category.to_string())),
                ("score", Value::Double(score)),
                (
                    "publish_time",
                    Value::String("2026-12-21 08:00:00".to_string()),
                ),
            ])
        };
        let feed_value = Value::List(vec![
            item("https://one.example.com/top", "Top News", 5.0),
            item("https://one.example.com/tech", "Technology", 6.0),
            item("chrome://settings", "Technology", 1.0),
        ]);
        let subscriptions = SubscriptionsSnapshot::new(
            BTreeSet::new(),
            BTreeSet::new(),
            Vec::new(),
            BTreeMap::from([("en_US".to_string(), vec!["Technology".to_string()])]),
        );
        let outcome = service.on_news_combined_feed_received(
            &feed_value,
            Some(&publishers),
            &HashSet::new(),
            &subscriptions,
            1_767_225_600,
        );
        assert_eq!(outcome.publishers, 1);
        assert_eq!(outcome.items_parsed, 2);
        assert_eq!(outcome.pages, 1);
        assert_eq!(
            outcome.featured_url.as_deref(),
            Some("https://one.example.com/top")
        );
        assert_eq!(
            outcome.first_card_url.as_deref(),
            Some("https://one.example.com/tech")
        );
        assert!(!outcome.feed_hash.is_empty());
        assert_eq!(outcome.gate, Wave7Gate::NeedsOwnService);
        assert!(service.news_last_feed().is_some());

        let (publishers, channels, gate) = service.on_news_direct_feeds(
            &[DirectFeed {
                id: "direct-1".to_string(),
                url: "https://direct.example.com/feed.xml".to_string(),
                title: "Direct".to_string(),
            }],
            &subscriptions,
        );
        assert_eq!(publishers, 2);
        assert_eq!(channels, 1);
        assert_eq!(gate, Wave7Gate::NeedsOwnService);

        let (migrated, is_top, publisher_channels, _) =
            service.on_news_channel_lookup("Tech News", "en_US", "111");
        assert_eq!(migrated, "Technology");
        assert!(!is_top);
        assert_eq!(publisher_channels, ["Technology"]);
        let (migrated, is_top, _, _) = service.on_news_channel_lookup("Top News", "en_US", "111");
        assert_eq!(migrated, "Top News");
        assert!(is_top);
    }
}
