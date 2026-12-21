
use super::*;
use onyx_rust_ai_chat::prefs::Customizations;
use onyx_rust_ai_chat::yt_util::XmlNode;
use onyx_rust_news::peeking_card::PeekingArticle;
use onyx_rust_news::signal_calculator::SignalPublisher;
use onyx_rust_news::types::Publishers;
use onyx_rust_rewards::contribution_util::{ContributionProcessor, ReportType, RewardsType};
use onyx_rust_rewards::database_util::DbRecord;
use onyx_rust_rewards::database_util::{
    DbCommandResponseStatus, DbValue, PublisherStatus, RewardsResult,
};
use onyx_rust_rewards::time_util::ActivityMonth;
use onyx_rust_rewards::time_util::LocalExploded;

#[test]
fn wave7_services_decide_locally() {
    let mut svc = ProfileWave7::default();
    let c = svc.on_cosmetic_navigation("example.com", &[".ad"], false);
    assert!(c.picker_allowed && c.first_party);
    assert_eq!(c.origin, "chrome://cosmetic_filters");
    let publishers = [Publisher {
        locales: &["en_US"],
        user_enabled_status: UserEnabled::Enabled,
    }];
    let n = svc.on_news_open("en", "US", &["en_US"], &publishers);
    assert_eq!(n.gate, "NeedsOwnService");
    assert_eq!(n.publisher_locales, vec!["en_US".to_string()]);
    let r = svc.on_rewards_check("youtube#channel:abc", "EG");
    assert!(r.auto_contribute_supported);
    assert_eq!(r.gate, "NeedsOwnService");
    let s = svc.on_speedreader_navigation("https://example.com/article", DistillState::Monostate);
    assert_eq!(s.feature, SPEEDREADER_FEATURE_NAME);
    assert_eq!(svc.cosmetic_navigations, 1);
}

/// موجة 10A: مستهلك إنتاجي لوحدات wallet الجديدة
/// (hash/encoding/eth_address) عبر أحداث بروفايل.
#[test]
fn wave10_wallet_eth_base58_ss58_consumers() {
    let mut svc = ProfileWave7::default();
    let eth = svc.on_wallet_eth_address("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed", "0x1e");
    assert!(eth.valid_address);
    assert_eq!(
        eth.checksum_address.as_deref(),
        Some("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed")
    );
    assert_eq!(
        eth.eip1191_checksum_address.as_deref(),
        Some("0x5aaEB6053f3e94c9b9a09f33669435E7ef1bEAeD")
    );
    assert!(!eth.is_zero_address);
    assert_eq!(eth.gate, Wave7Gate::NeedsOwnService);
    let bad = svc.on_wallet_eth_address("0x3599689e6292b81B2d85451025146515070129Bb", "0x1");
    assert!(!bad.valid_address);
    assert_eq!(bad.gate, Wave7Gate::InvalidInput);

    let payload = onyx_rust_wallet::hex_utils::prefixed_hex_string_to_bytes(
        b"0x0065a16059864a2fdbc7c99a4723a8395bc6f188eb",
    )
    .unwrap();
    let encoded = svc.on_wallet_base58_check_encode(&payload);
    assert_eq!(encoded, "1AGNa15ZQXAZUgFiqJ2i7Z2DPU2J6hW62i");
    assert_eq!(svc.on_wallet_base58_decode("2g", 1), Some(vec![0x61]));
    assert_eq!(svc.on_wallet_base58_decode("2g", 2), None);

    let ss58 = svc.on_wallet_ss58_address("5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY");
    assert_eq!(ss58.prefix, Some(42));
    assert_eq!(
        ss58.public_key_hex.as_deref(),
        Some("0xd43593c715fdd31c61141abd04a99fd6822c8558854ccde39a5684e7a56da27d")
    );
    assert_eq!(
        ss58.reencoded.as_deref(),
        Some("5GrwvaEF5zXb26Fz9rcQpDWS57CtERHpNehXCPcNoHGKutQY")
    );
    assert_eq!(
        svc.on_wallet_ss58_address("not-ss58").gate,
        Wave7Gate::InvalidInput
    );

    let (namehash_hex, function_hash, gate) =
        svc.on_wallet_namehash_and_function_hash("foo.eth", "transfer(address,uint256)");
    assert_eq!(
        namehash_hex,
        "0xde9b09fd7c5f901e23a3f19fecc54828e9c848539801e86591bd9801b019f84f"
    );
    assert_eq!(function_hash, "0xa9059cbb");
    assert_eq!(gate, Wave7Gate::NeedsOwnService);
    assert!(svc.wallet_checks >= 7);
}

#[test]
fn wave7_wallet_rewards_consumers() {
    let mut svc = ProfileWave7::default();
    let payload = [0x75u8; 20];
    let address = svc
        .on_wallet_encode_payload(&payload, "bc", Some(0))
        .expect("bitcoin address");
    let outcome = svc.on_wallet_address_amount(&address, "12345", true);
    assert!(outcome.valid_address);
    assert_eq!(outcome.hrp.as_deref(), Some("bc"));
    assert_eq!(outcome.witness, Some(0));
    assert_eq!(outcome.amount_base10.as_deref(), Some("12345"));
    assert!(outcome.signed_amount_valid);
    assert_eq!(outcome.gate, Wave7Gate::NeedsOwnService);
    assert!(
        !svc.on_wallet_address_amount("not-an-address", "-1", false)
            .valid_address
    );
    assert!(svc
        .on_wallet_encode_payload(&payload, "bc", Some(17))
        .is_none());

    let dir = std::env::temp_dir().join(format!("onyx-wave7-rewards-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("hash-prefixes.bin");
    let outcome = svc.on_rewards_profile_opened(Some(path.clone()));
    assert_eq!(outcome.registered_prefs, 49);
    assert_eq!(outcome.migration_prefs, 9);
    assert_eq!(svc.rewards_registered_prefs().len(), 58);
    assert_eq!(outcome.reconcile_interval_secs, 2_592_000);
    assert_eq!(outcome.wallet_providers[4], "solana");
    assert!(!outcome.hash_store_open);
    // بادئات مرتبة تُكتب محليًا، وغير المرتبة تُرفض.
    assert_eq!(
        svc.on_rewards_hash_prefixes_local_update(b"aaaabbbbcccc", 4),
        Wave7Gate::NeedsOwnService
    );
    assert_eq!(
        svc.on_rewards_hash_prefixes_local_update(b"bbbbbaaaa", 4),
        Wave7Gate::InvalidInput
    );
    let (_, gate) = svc.on_rewards_hash_prefix_check("example.com");
    assert_eq!(gate, Wave7Gate::NeedsOwnService);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wave7_news_ai_chat_consumers() {
    use onyx_rust_news::feed_sampling::ArticleMetadata;
    use std::collections::{BTreeMap, BTreeSet};
    let mut svc = ProfileWave7::default();
    let sources = BTreeMap::from([("pub-1".to_string(), news_pref_names::PrefValue::Bool(true))]);
    let outcome = svc.on_news_profile_opened(
        "en",
        "US",
        false,
        &["--brave-news-region=en_US".to_string()],
        true,
        true,
        false,
        false,
        sources,
        BTreeMap::new(),
        BTreeMap::new(),
        "2026-12-21T00:00:00Z",
    );
    assert!(outcome.enabled && outcome.default_enabled_locale);
    assert_eq!(outcome.region_override.as_deref(), Some("en_US"));
    assert!(outcome.migration.sources_updated);
    assert_eq!(outcome.ranking_params.len(), 7);
    assert_eq!(outcome.gate, Wave7Gate::NeedsOwnService);
    assert!(svc.news_enabled());

    let snapshot = SubscriptionsSnapshot::new(
        BTreeSet::from(["pub-1".to_string()]),
        BTreeSet::new(),
        vec![onyx_rust_news::subscriptions_snapshot::DirectFeed {
            id: "feed-1".into(),
            url: "https://example.com/feed".into(),
            title: "Feed".into(),
        }],
        BTreeMap::from([("en_US".to_string(), vec!["tech".to_string()])]),
    );
    let subs = svc.on_news_subscriptions_updated(snapshot);
    assert_eq!(subs.enabled_publishers, 1);
    assert_eq!(subs.direct_feed_titles, vec!["Feed"]);
    assert!(svc.news_channel_subscribed("en_US", "tech"));
    assert!(!subs.publishers_diff.is_empty());

    let articles = vec![
        (
            "a".to_string(),
            ArticleMetadata {
                weighting: 1.0,
                visited: true,
                subscribed: true,
            },
        ),
        (
            "b".to_string(),
            ArticleMetadata {
                weighting: 1.0,
                visited: false,
                subscribed: true,
            },
        ),
    ];
    let pick = svc.on_news_feed_pick(articles, 0.75);
    assert_eq!(pick.first_index, Some(0));
    assert_eq!(pick.roulette_index, Some(1));
    assert_eq!(pick.random_pick.as_deref(), Some("b"));
    assert!((1..=5).contains(&pick.normal_block_size));

    let body = r#"{"captions":{"playerCaptionsTracklistRenderer":{"captionTracks":[
            {"kind":"asr","languageCode":"en","baseUrl":"https://example.com/asr"},
            {"languageCode":"en","baseUrl":"https://example.com/en"}]}}}"#;
    let root = XmlNode::element(
        "timedtext",
        vec![XmlNode::element(
            "body",
            vec![XmlNode::text_element("p", "hello")],
        )],
    );
    let yt = svc.on_ai_chat_youtube_navigation("www.youtube.com", Some(body), Some(&root));
    assert!(yt.is_youtube);
    assert_eq!(
        yt.caption_track_url.as_deref(),
        Some("https://example.com/en")
    );
    assert_eq!(yt.transcript, "hello");
    let bad = svc.on_ai_chat_youtube_navigation(
        "www.youtube.com",
        Some(r#"{"captions":{"playerCaptionsTracklistRenderer":{"captionTracks":[1,2]}}}"#),
        None,
    );
    assert_eq!(bad.gate, Wave7Gate::MalformedCaptionTracks);
    assert_eq!(
        svc.on_ai_chat_youtube_navigation("example.com", None, None)
            .gate,
        Wave7Gate::DisabledByDecision
    );

    let prefs = svc.on_ai_chat_profile_opened(
        Some(Customizations {
            name: "Abdullah".into(),
            ..Default::default()
        }),
        Some("likes rust"),
        Some(("skill-1".into(), "sum".into(), "summarize".into())),
        1_000,
    );
    assert_eq!(prefs.customizations.name, "Abdullah");
    assert_eq!(prefs.memories, vec!["likes rust"]);
    assert_eq!(prefs.skills.len(), 1);
    assert!(prefs.user_memory_dict_present);
    let used = svc.on_ai_chat_skill_used("skill-1", 2_000).expect("skill");
    assert_eq!(used.last_used_micros, 2_000);
    assert!(svc.on_ai_chat_skill_edited("skill-1", Some("sum2"), Some("summarize more")));
    let edited = svc.on_ai_chat_memory_edited(Some("likes rust"), None, true);
    assert!(edited.memories.is_empty() && edited.customizations.name.is_empty());
}

#[test]
fn wave10_news_rewards_units_have_profile_consumer() {
    use onyx_rust_news::feed_sampling::ArticleMetadata;
    use onyx_rust_news::peeking_card::TopicArticle;
    use onyx_rust_news::signal_calculator::{LocaleInfo, PublisherType};
    use std::collections::{BTreeMap, BTreeSet, HashMap};
    let mut svc = ProfileWave7::default();
    // تفعيل News واشتراكات: ناشر pub-1 وقناة Tech.
    svc.on_news_profile_opened(
        "en",
        "US",
        false,
        &[],
        true,
        true,
        false,
        false,
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        "2026-12-21T00:00:00Z",
    );
    svc.on_news_subscriptions_updated(SubscriptionsSnapshot::new(
        BTreeSet::from(["pub-1".to_string()]),
        BTreeSet::new(),
        vec![],
        BTreeMap::from([("en_US".to_string(), vec!["Tech".to_string()])]),
    ));
    let article = |id: &str, url: &str| {
        (
            PeekingArticle {
                publisher_id: id.to_string(),
                channels: vec!["Tech".to_string()],
                url: url.to_string(),
                publish_time_unix_secs: 0,
            },
            ArticleMetadata::default(),
        )
    };
    let peeking = svc.on_news_peeking_card(
        &[
            article("other", "https://other.example/"),
            article("pub-1", "https://one.example/1"),
        ],
        &[(
            "topic".to_string(),
            vec![TopicArticle {
                url: "https://one.example/1".to_string(),
            }],
        )],
        0,
        12,
        0.0,
    );
    assert_eq!(peeking.picked_index, Some(1));
    assert_eq!(peeking.top_story_urls, 1);
    assert_eq!(peeking.gate, Wave7Gate::NeedsOwnService);

    let mut publishers: Publishers<SignalPublisher> = HashMap::new();
    publishers.insert(
        "pub-1".to_string(),
        SignalPublisher {
            publisher_id: "pub-1".to_string(),
            publisher_type: PublisherType::CombinedSource,
            user_enabled_status: UserEnabled::Enabled,
            locales: vec![LocaleInfo {
                locale: "en_US".to_string(),
                channels: vec!["Tech".to_string()],
            }],
            site_url_host: "one.example".to_string(),
            feed_source_host: String::new(),
        },
    );
    let signals = svc.on_news_signals(
        "en_US",
        &["pub-1".to_string()],
        &publishers,
        &["Tech".to_string()],
        &[(
            "one.example".to_string(),
            "https://one.example/".to_string(),
        )],
    );
    assert_eq!(signals.publisher_keys_sorted, ["pub-1".to_string()]);
    assert_eq!(signals.signals["pub-1"].visit_weight, 0.5);
    assert_eq!(signals.signals["Tech"].subscribed_weight, 1.0);
    assert_eq!(signals.gate, Wave7Gate::NeedsOwnService);

    // Rewards: قرار مساهمة جزئي يقصّ إلى الرصيد.
    let contribution = svc.on_rewards_contribution_decision(
        RewardsType::RecurringTip,
        "blinded",
        20.0,
        true,
        10.0,
    );
    assert_eq!(contribution.report_type, ReportType::TipRecurring);
    assert_eq!(contribution.processor, ContributionProcessor::BraveTokens);
    assert_eq!(contribution.next_processor, "uphold");
    assert!(contribution.enough_funds && contribution.adjusted_amount == 10.0);
    assert_eq!(contribution.votes, 40);
    assert_eq!(contribution.gate, Wave7Gate::NeedsOwnService);

    let record = DbRecord {
        fields: vec![
            DbValue::IntValue(2),
            DbValue::Int64Value(9),
            DbValue::DoubleValue(1.5),
            DbValue::BoolValue(true),
            DbValue::StringValue("pub-1".to_string()),
            DbValue::NullValue(0),
        ],
    };
    let database = svc.on_rewards_database_local(
        &["pub-1".to_string(), "pub-2".to_string()],
        &record,
        Some(DbCommandResponseStatus::ResponseOk),
    );
    assert_eq!(database.current_version, 42);
    assert_eq!(database.bindings, 6);
    assert_eq!(database.publisher_ids_in_case, "'pub-1', 'pub-2'");
    assert_eq!(database.publisher_status, PublisherStatus::UpholdVerified);
    assert_eq!(database.rewards_type, RewardsType::AutoContribute);
    assert_eq!(database.result, RewardsResult::Ok);
    assert_eq!(database.gate, Wave7Gate::NeedsOwnService);

    let schedule = svc.on_rewards_schedule(
        LocalExploded {
            year: 2026,
            month: 12,
        },
        1_727_740_800.9,
        Duration::from_secs(100),
        Duration::from_secs(1000),
        3,
        42,
    );
    assert_eq!(schedule.month, ActivityMonth::December);
    assert_eq!(schedule.year, 2026);
    assert_eq!(schedule.timestamp, 1_727_740_800);
    assert_eq!(schedule.randomized_delay_secs, 42);
    assert_eq!(schedule.backoff_delay_secs, 42);

    let pkce = svc.on_rewards_pkce([7u8; 32]);
    assert_eq!(pkce.random_hex.len(), 64);
    assert_eq!(pkce.code_verifier.len(), 86);
    assert_eq!(pkce.code_challenge.len(), 43);
    assert_eq!(pkce.gate, Wave7Gate::NeedsOwnService);
}

#[test]
fn rewards_environment_flags_and_ofac_region() {
    // موجة 15ج: RewardsFlags + is_unsupported_region
    // على OFAC l10n، محفوظة في حالة البروفايل.
    let mut svc = ProfileWave7::default();
    let flags = onyx_rust_rewards::rewards_flags::RewardsFlags {
        environment: Some(onyx_rust_rewards::rewards_flags::Environment::Staging),
        debug: true,
        ..Default::default()
    };
    let outcome = svc.on_rewards_environment(flags, "EG");
    assert_eq!(outcome.unsupported_region, Some(false));
    assert_eq!(outcome.gate, Wave7Gate::NeedsOwnService);
    let (stored, country, unsupported) = svc.rewards_environment_state();
    assert_eq!(stored, flags);
    assert_eq!(country, "EG");
    assert_eq!(unsupported, Some(false));

    let outcome = svc.on_rewards_environment(flags, "IR");
    assert_eq!(outcome.unsupported_region, Some(true));
    let outcome = svc.on_rewards_environment(flags, "");
    assert_eq!(outcome.unsupported_region, None);
}

#[test]
fn wave17_rewards_parameters_and_keys_persist_round_trip() {
    // موجة 17ب: كاش بارامترات Rewards وسجل/إشعارات
    // المفاتيح يعيشان بعد إعادة إنشاء الخدمة، والغريب
    // من القرص يُسقط.
    use crate::profile_store::PersistedProfileService;
    use onyx_rust_rewards::rewards_parameters_provider::RewardsParameters;
    let mut svc = ProfileWave7::default();
    let parameters = RewardsParameters {
        rate: 0.25,
        tip_choices: vec![1.0, 5.0],
        tos_version: 3,
        ..Default::default()
    };
    let stored = svc.on_rewards_parameters_store(&parameters);
    assert!(stored.cached_locally);
    svc.on_rewards_recurring_tip_event(true);
    svc.on_rewards_wallet_notifications(true, true);

    let mut state = svc.export_persisted_state();
    // مفتاح غريب مزروع في الملف لا يُستعاد.
    state["rewards_wave11a"]["event_log"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("not_a_real_key"));

    let mut restored = ProfileWave7::default();
    assert!(restored.import_persisted_state(&state) > 0);
    let cached = restored.on_rewards_parameters_cached(None);
    assert!(cached.cached_locally);
    assert_eq!(cached.parameters, Some(parameters));
    // السجل المستعاد: حدث الإكرامية وحده بلا الغريب،
    // والإشعاران كما كانا (يُثبتان بحدث تالٍ يعدّهما).
    let (_, log_len) = restored.on_rewards_recurring_tip_event(false);
    assert_eq!(log_len, 2);
    let queued = restored.on_rewards_wallet_notifications(false, false);
    assert!(queued.is_empty());
    let state2 = restored.export_persisted_state();
    assert_eq!(
        state2["rewards_wave11a"]["notifications"],
        serde_json::json!(["wallet_disconnected", "self_custody_available"])
    );
}

#[test]
fn wave17_rewards_hash_store_open_check_and_close() {
    // موجة 17ب: ملف بادئات حقيقي في البروفايل يُفتح
    // ويفحص، وغيابه/إغلاقه LocalFileUnavailable صريحة.
    let dir = std::env::temp_dir().join(format!("onyx-wave17-hash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("RewardsCreators.db");
    // بادئة SHA-256("abc")[..4] = ba7816bf بمتجه قياسي.
    let mut store = HashPrefixStore::new(path.clone());
    assert!(store.update_prefixes(&[0xba, 0x78, 0x16, 0xbf], 4));

    let mut svc = ProfileWave7::default();
    let opened = svc.on_rewards_profile_opened(Some(path.clone()));
    assert!(opened.hash_store_open);
    assert_eq!(
        svc.on_rewards_hash_prefix_check("abc"),
        (true, Wave7Gate::NeedsOwnService)
    );
    assert_eq!(
        svc.on_rewards_hash_prefix_check("example.com"),
        (false, Wave7Gate::NeedsOwnService)
    );
    assert!(svc.on_rewards_profile_closed());
    assert_eq!(
        svc.on_rewards_hash_prefix_check("abc"),
        (false, Wave7Gate::LocalFileUnavailable)
    );
    assert!(!svc.on_rewards_profile_closed());

    let missing = svc.on_rewards_profile_opened(Some(dir.join("missing.db")));
    assert!(!missing.hash_store_open);
    assert_eq!(
        svc.on_rewards_hash_prefix_check("abc"),
        (false, Wave7Gate::LocalFileUnavailable)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
