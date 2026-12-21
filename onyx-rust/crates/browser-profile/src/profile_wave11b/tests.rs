//! اختبارات توصيل موجة 11ب عبر أحداث البروفايل.

use onyx_rust_account::account_states::{
    AccountStateKind, AuthenticationDecision, AuthenticationMethod, FlowHelper,
};
use onyx_rust_ai_chat::proto_conversion::{
    ContentBlock, InlineSearchEvent, SkillEntry, ToolUseEvent, WebSource, WebSourcesEvent,
};
use onyx_rust_news::feed_generation_info::{FeedItem, FeedItemMetadata, FeedPublishers};
use onyx_rust_news::signal_calculator::{LocaleInfo, Signal, SignalPublisher, Signals};
use onyx_rust_news::subscriptions_snapshot::SubscriptionsSnapshot;
use onyx_rust_ui::view_counter_service::{ViewCounterEffect, ViewCounterInputs};

use super::account::Wave11bAccount;
use super::ui::Wave11bUi;
use super::{Wave11bGate, Wave11bNewsAi};

#[test]
fn news_feed_generation_and_html_events_consume_new_modules() {
    let mut consumer = Wave11bNewsAi::default();
    let mut publishers = FeedPublishers::new();
    publishers.insert(
        "one".to_string(),
        SignalPublisher {
            publisher_id: "one".to_string(),
            locales: vec![LocaleInfo {
                locale: "en_NZ".to_string(),
                channels: vec!["Top News".to_string()],
            }],
            ..SignalPublisher::default()
        },
    );
    let mut signals = Signals::new();
    signals.insert(
        "one".to_string(),
        Signal {
            disabled: false,
            subscribed_weight: 1.0,
            visit_weight: 0.5,
            article_count: 1,
        },
    );
    let outcome = consumer.on_news_feed_generation(
        SubscriptionsSnapshot::default(),
        "en_NZ",
        vec![Some(FeedItem::Article(FeedItemMetadata {
            publisher_id: "one".to_string(),
            url: "https://one.example/a".to_string(),
            pop_score: 10.0,
            publish_time_unix_secs: 1_700_000_000,
        }))],
        publishers,
        signals,
        Vec::new(),
        Vec::new(),
        1_700_000_000,
    );
    assert_eq!(outcome.eligible_articles, 1);
    assert_eq!(outcome.picked_publisher_id.as_deref(), Some("one"));
    assert_eq!(outcome.remaining_articles, 0);
    assert_eq!(outcome.gate, Wave11bGate::NeedsOwnService);

    let urls = consumer.on_news_html_document(
        Some(r#"<link rel="alternate" type="application/rss+xml" href="/feed.xml">"#),
        "https://example.com/page",
    );
    assert_eq!(urls, ["https://example.com/feed.xml"]);
    assert_eq!(consumer.feed_generations, 1);
    assert_eq!(consumer.html_documents, 1);
}

#[test]
fn ai_chat_persist_event_consumes_proto_conversion() {
    let mut consumer = Wave11bNewsAi::default();
    let outcome = consumer.on_ai_chat_events_persisted(
        &WebSourcesEvent {
            sources: vec![WebSource {
                title: "Example".to_string(),
                url: "https://example.com".to_string(),
                favicon_url: "https://example.com/favicon.ico".to_string(),
                page_content: None,
                extra_snippets: None,
            }],
            rich_results: Vec::new(),
        },
        &ToolUseEvent {
            tool_name: "test_tool".to_string(),
            id: "tool_id_123".to_string(),
            arguments_json: "{}".to_string(),
            output: Some(vec![ContentBlock::Text {
                text: "hello".to_string(),
            }]),
            artifacts: None,
            is_server_result: false,
        },
        &InlineSearchEvent {
            query: "test query".to_string(),
            results_json: String::new(),
        },
        &SkillEntry {
            shortcut: "summarize".to_string(),
            prompt: "Please summarize this content".to_string(),
        },
    );
    assert_eq!(outcome.web_sources_kept, 1);
    assert!(outcome.tool_use_saved);
    assert_eq!(outcome.tool_output_blocks, 1);
    assert!(outcome.inline_search_round_trip);
    assert!(outcome.skill_round_trip);
    assert!(consumer.on_ai_chat_skill_persisted("summarize", "Please summarize"));
}

#[test]
fn account_method_events_consume_account_states() {
    let mut consumer = Wave11bAccount::new();
    let outcome = consumer.on_authentication_method(false, AuthenticationMethod::LoginStep1);
    assert_eq!(outcome.state, AccountStateKind::LoggedOut);
    assert_eq!(
        outcome.decision,
        AuthenticationDecision::Delegate(FlowHelper::Login)
    );
    assert_eq!(outcome.gate, Wave11bGate::NeedsOwnService);

    let outcome = consumer.on_authentication_method(false, AuthenticationMethod::DeleteAccount);
    assert_eq!(outcome.decision, AuthenticationDecision::CalledInWrongState);

    assert_eq!(consumer.queue_receiver("settings"), 1);
    let outcome = consumer.on_authentication_method(true, AuthenticationMethod::LogOut);
    assert_eq!(outcome.state, AccountStateKind::Initializing);
    assert_eq!(
        outcome.decision,
        AuthenticationDecision::QueuedUntilInitialized
    );
    assert_eq!(consumer.finish_initialization(), ["settings"]);

    consumer.park_in_flight(7);
    consumer.park_in_flight(8);
    assert!(consumer.complete_in_flight(7));
    assert_eq!(consumer.cancel_in_flight_on_destroy(), [8]);
}

#[test]
fn ui_page_view_event_consumes_view_counter_service() {
    let mut consumer = Wave11bUi::new(true);
    let inputs = ViewCounterInputs {
        show_background_image: true,
        sponsored_enabled: false,
        ads_enabled: true,
        is_android: false,
        custom_background_supported: false,
        should_show_custom_background: false,
    };
    let outcome = consumer.on_new_tab_page_view(&inputs, false, true, false);
    assert_eq!(outcome.effects[0], ViewCounterEffect::AddNewTabCountDelta);
    assert!(!outcome.can_show_new_tab_takeover);
    assert_eq!(outcome.p3a_samples[1].bucket_index, 1);
    assert_eq!(outcome.gate, Wave11bGate::NeedsOwnService);
    assert_eq!(consumer.on_profile_closed(), None);
}
