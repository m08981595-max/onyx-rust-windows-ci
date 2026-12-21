//! اختبارات توصيل موجة 13أ في البروفايل.

use std::collections::{BTreeMap, BTreeSet};

use onyx_rust_ads::brave_ads_mojom_db::DbColumnValueUnion;
use onyx_rust_ai_chat::browser_constants::ActionMenuStrings;
use onyx_rust_ai_chat::browser_types::{ActionType, PremiumStatus, SearchQuerySummary, Tab};
use onyx_rust_news::brave_news_p3a::ActionType as NewsActionType;
use onyx_rust_news::initialization_promise::State as NewsInitializationState;
use onyx_rust_news::subscriptions_snapshot::SubscriptionsSnapshot;
use onyx_rust_wallet::cardano_address::{AddressType, NetworkTag};

use super::{ProfileWave13a, Wave13aGate};

fn empty_subscriptions() -> SubscriptionsSnapshot {
    SubscriptionsSnapshot::new(
        BTreeSet::new(),
        BTreeSet::new(),
        Vec::new(),
        BTreeMap::new(),
    )
}

#[test]
fn wallet_cardano_and_f4_events() {
    let mut profile = ProfileWave13a::default();
    let outcome = profile.on_wallet_cardano_address(
        "addr1qx2fxv2umyhttkxyxp8x0dlpdt3k6cwng5pxj3jhsydzer3n0d3vllmyqwsx5wktcd8cc3sq835lu7drv2xwl2wywfgse35a3x",
    );
    assert!(outcome.valid_address);
    assert!(!outcome.stake_only);
    assert_eq!(outcome.cbor_len, 57);
    assert_eq!(outcome.gate, Wave13aGate::NeedsOwnService);

    let stake = profile
        .on_wallet_cardano_address("stake1uyehkck0lajq8gr28t9uxnuvgcqrc6070x3k9r8048z8y5gh6ffgw");
    assert!(stake.valid_address && stake.stake_only);

    let invalid = profile.on_wallet_cardano_address("not-an-address");
    assert!(!invalid.valid_address);
    assert_eq!(invalid.gate, Wave13aGate::InvalidInput);

    let payload = [7u8; 56];
    let shelly = profile.on_wallet_cardano_shelly_payload(
        AddressType::PaymentKeyHashStakeKeyHash,
        NetworkTag::Mainnet,
        &payload,
    );
    assert!(shelly.valid_address);
    assert!(shelly
        .normalized_address
        .as_deref()
        .is_some_and(|address| address.starts_with("addr1")));

    let message = vec![0x5du8; 48];
    let jumbled = profile.on_wallet_f4_jumble(&message, false);
    let jumbled = jumbled.output.expect("48 bytes jumbles");
    let reverted = profile.on_wallet_f4_jumble(&jumbled, true);
    assert_eq!(reverted.output, Some(message));
    assert_eq!(
        profile.on_wallet_f4_jumble(&[0u8; 47], false).gate,
        Wave13aGate::InvalidInput
    );
}

#[test]
fn news_initialization_and_metrics_events() {
    let mut profile = ProfileWave13a::default();

    // بلا لغة محلية: جلب خادمي مبوّب والحالة جارية.
    let outcome = profile.on_news_initialization(true, &empty_subscriptions(), None);
    assert_eq!(outcome.state, NewsInitializationState::Initializing);
    assert_eq!(outcome.gate, Wave13aGate::NeedsOwnService);

    // معطّل بقرار: لا تهيئة أصلًا.
    let mut disabled = ProfileWave13a::default();
    let outcome = disabled.on_news_initialization(false, &empty_subscriptions(), None);
    assert_eq!(outcome.gate, Wave13aGate::DisabledByDecision);
    assert_eq!(outcome.state, NewsInitializationState::None);

    // لغة محلية: اشتراك Top Sources وإشارة اكتمال.
    let mut profile = ProfileWave13a::default();
    let outcome = profile.on_news_initialization(true, &empty_subscriptions(), Some("en_NZ"));
    assert_eq!(outcome.state, NewsInitializationState::Initialized);
    assert_eq!(outcome.subscribed_locale.as_deref(), Some("en_NZ"));
    assert_eq!(outcome.subscribed_channel, Some("Top Sources"));
    assert_eq!(outcome.pending_callbacks_signaled, 1);
    assert_eq!(outcome.attempts, 1);

    let now = 1_767_225_600;
    let init = profile.on_news_metrics_at_init(now);
    assert_eq!(init.next_report_delay_secs, Some(24 * 60 * 60));
    assert!(!init.new_records.is_empty());

    let session = profile.on_news_metrics_session_start(now);
    assert!(session
        .new_records
        .iter()
        .any(|record| record.contains("UsageMonthly")));

    let action = profile.on_news_metrics_action(NewsActionType::CardView, 10, 0);
    assert!(action
        .new_records
        .iter()
        .any(|record| record.contains("WeeklyTotalCardViews")));

    let changed = profile.on_news_metrics_subscriptions_changed(&empty_subscriptions(), now);
    assert_eq!(changed.gate, Wave13aGate::NeedsOwnService);
}

#[test]
fn ads_database_and_ai_chat_events() {
    let mut profile = ProfileWave13a::default();
    let outcome = profile.on_ads_database_event(
        "ads",
        &["uuid".to_string(), "type".to_string()],
        &[
            DbColumnValueUnion::StringValue("ad-1".to_string()),
            DbColumnValueUnion::IntValue(3),
            DbColumnValueUnion::BoolValue(true),
            DbColumnValueUnion::DoubleValue(1.5),
            DbColumnValueUnion::Int64Value(9),
        ],
        100,
        0.0,
        true,
    );
    assert!(outcome.should_raze && outcome.should_vacuum);
    assert_eq!(outcome.action_sqls.len(), 7);
    assert!(outcome.action_sqls[0].contains("CREATE INDEX IF NOT EXISTS"));
    assert_eq!(outcome.placeholders, "(?, ?), (?, ?)");
    assert_eq!(outcome.bound_columns, 5);
    assert_eq!(outcome.row_summary, "bound=5 row_columns=5");
    assert_eq!(outcome.jittered_delay_secs, 50.0);
    assert_eq!(outcome.enabled_text, "true");
    assert_eq!(outcome.gate, Wave13aGate::NeedsOwnService);

    let menu_strings = ActionMenuStrings {
        quick_actions: "Quick".to_string(),
        explain: "Explain".to_string(),
        rewrite: "Rewrite".to_string(),
        paraphrase: "Paraphrase".to_string(),
        improve: "Improve".to_string(),
        change_tone: "Tone".to_string(),
        academicize: "Academic".to_string(),
        professionalize: "Professional".to_string(),
        persuasive_tone: "Persuasive".to_string(),
        casualize: "Casual".to_string(),
        funny_tone: "Funny".to_string(),
        shorten: "Shorten".to_string(),
        expand: "Expand".to_string(),
        create: "Create".to_string(),
        create_tagline: "Tagline".to_string(),
        create_social_media_post: "Post".to_string(),
        create_social_media_comment_short: "Short".to_string(),
        create_social_media_comment_long: "Long".to_string(),
    };
    let outcome = profile.on_ai_chat_event(
        ActionType::SummarizePage,
        PremiumStatus::Active,
        "brave_web_search",
        Some(true),
        1_767_225_600,
        Some("rewritten"),
        &menu_strings,
        &[Tab {
            id: "1".to_string(),
            title: "Page".to_string(),
            origin: "https://example.com".to_string(),
            passages: vec!["excerpt".to_string()],
        }],
        &SearchQuerySummary {
            query: "q".to_string(),
            summary: "s".to_string(),
        },
    );
    assert!(outcome.enabled && outcome.opted_in && outcome.premium);
    assert!(outcome.server_search_tool);
    assert!(outcome.question.is_some());
    assert_eq!(outcome.rewrite_suggestion.as_deref(), Some("rewritten"));
    assert_eq!(outcome.action_groups, 3);
    assert_eq!(outcome.action_entries, 15);
    assert_eq!(outcome.capability_strings.len(), 4);
    assert_eq!(outcome.server_hint_count, 2);
    assert_eq!(outcome.gate, Wave13aGate::NeedsOwnService);
}
