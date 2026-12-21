//! اختبارات توصيل موجة 14أ في البروفايل.

use onyx_rust_rewards::database_util::PublisherStatus;
use onyx_rust_rewards::initialization_manager::InitializationState;
use onyx_rust_rewards::prefix_list_reader::ParseError;
use onyx_rust_rewards::publisher_status_helper::PublisherInfo;
use onyx_rust_ui::ntp_data::DictValue;
use onyx_rust_ui::ntp_sponsored_content_data::NewTabPageAdInfo;

use super::{ProfileWave14a, Wave14aGate};

fn prefix_list_contents() -> Vec<u8> {
    // PublisherPrefixList: prefix_size=4, NO_COMPRESSION,
    // uncompressed_size=8, prefixes 1..=8.
    vec![0x08, 4, 0x10, 0, 0x18, 8, 0x22, 8, 1, 2, 3, 4, 5, 6, 7, 8]
}

fn sponsored_dict() -> Vec<(String, DictValue)> {
    fn string(value: &str) -> DictValue {
        DictValue::String(value.to_string())
    }
    fn dict(entries: Vec<(&str, DictValue)>) -> DictValue {
        DictValue::Dict(
            entries
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }
    vec![
        ("schemaVersion".to_string(), DictValue::Int(2)),
        (
            "campaigns".to_string(),
            DictValue::List(vec![dict(vec![
                ("version", DictValue::Int(1)),
                ("campaignId", string("campaign-1")),
                (
                    "creativeSets",
                    DictValue::List(vec![dict(vec![
                        ("creativeSetId", string("set-1")),
                        (
                            "creatives",
                            DictValue::List(vec![dict(vec![
                                ("creativeInstanceId", string("creative-1")),
                                ("companyName", string("Example Co")),
                                ("alt", string("Example alt")),
                                ("targetUrl", string("https://example.com/")),
                                (
                                    "wallpaper",
                                    dict(vec![
                                        ("type", string("image")),
                                        ("relativeUrl", string("wallpaper.jpg")),
                                        (
                                            "button",
                                            dict(vec![(
                                                "image",
                                                dict(vec![("relativeUrl", string("logo.png"))]),
                                            )]),
                                        ),
                                    ]),
                                ),
                            ])]),
                        ),
                    ])]),
                ),
            ])]),
        ),
    ]
}

#[test]
fn wallet_news_ads_events() {
    let mut profile = ProfileWave14a::default();

    let abi = profile.on_wallet_eth_abi_call(
        [0x55, 0x6f, 0x18, 0x30],
        "0xc1735677a60884abbcf72295e88d47764beda282",
        "hello",
        42,
    );
    assert_eq!(abi.selector, Some([0x55, 0x6f, 0x18, 0x30]));
    assert_eq!(
        abi.decoded_address.as_deref(),
        Some("0xc1735677a60884abbcf72295e88d47764beda282")
    );
    assert_eq!(abi.decoded_string.as_deref(), Some("hello"));
    assert_eq!(abi.gate, Wave14aGate::NeedsOwnService);

    let news = profile.on_news_pref_event(
        "https://example.com/feed",
        "Example",
        "pub-1",
        "en_US",
        "Tech News",
        "2026-12-21T00:00:00Z",
    );
    assert_eq!(news.direct_feed_count, 1);
    assert_eq!(news.enabled_publishers, 1);
    assert_eq!(news.subscribed_channels, vec!["Technology".to_string()]);
    assert!(news.is_enabled);
    assert_eq!(news.gate, Wave14aGate::NeedsOwnService);

    // 2020-11-15T12:30:00Z
    let ads = profile.on_ads_time_event(1_605_443_400_000, 10);
    assert_eq!(ads.minutes_since_midnight, 12 * 60 + 30);
    assert_eq!(ads.privacy_iso8601, "2020-11-15T12:00:00.000Z");
    assert_eq!(ads.approximate_duration, "less than a minute");
    assert_eq!(ads.backoff_fire_times_ms.len(), 2);
    assert!(ads.backoff_fire_times_ms[1] > ads.backoff_fire_times_ms[0]);
    assert_eq!(ads.gate, Wave14aGate::NeedsOwnService);
}

#[test]
fn ai_rewards_account_ui_events() {
    let mut profile = ProfileWave14a::default();

    let skills = profile.on_ai_chat_skill_prompt(
        Some("/summarize"),
        "conv-1",
        true,
        1_767_225_600_000,
        4,
        2,
    );
    assert!(!skills.new_records.is_empty());
    assert_eq!(skills.gate, Wave14aGate::NeedsOwnService);

    let rewards = profile.on_rewards_event(
        &prefix_list_contents(),
        true,
        vec![PublisherInfo {
            id: "example.com".to_string(),
            status: PublisherStatus::NotVerified,
            status_updated_at: 50,
        }],
        100,
        &["example.com".to_string()],
    );
    assert_eq!(rewards.prefix_parse_error, ParseError::None);
    assert_eq!(rewards.prefix_count, 2);
    assert_eq!(rewards.initialization_state, InitializationState::Ready);
    assert_eq!(rewards.refreshed_statuses, vec!["Web3Enabled".to_string()]);
    assert_eq!(rewards.gate, Wave14aGate::NeedsOwnService);

    let account = profile.on_account_flow_event("secret", "enc:auth", "enc:verify");
    assert!(account.encryption_round_trip);
    assert!(account.delete_request_ready);
    assert!(account.resend_request_ready);
    assert_eq!(account.gated_notifications, 2);
    assert_eq!(
        account.state_writes,
        vec![
            "clear_verification".to_string(),
            "set_logged_out".to_string()
        ]
    );
    assert_eq!(account.gate, Wave14aGate::NeedsOwnService);

    let ad = NewTabPageAdInfo {
        placement_id: "placement-1".to_string(),
        creative_instance_id: "creative-1".to_string(),
        campaign_id: "campaign-1".to_string(),
    };
    let sponsored = profile.on_ui_sponsored_content(
        sponsored_dict(),
        "/installed",
        &[
            "/installed".to_string(),
            "/installed/wallpaper.jpg".to_string(),
            "/installed/logo.png".to_string(),
        ],
        &ad,
    );
    assert!(sponsored.valid);
    assert_eq!(sponsored.campaign_count, 1);
    assert!(sponsored.background_keys > 0);
    assert_eq!(sponsored.gate, Wave14aGate::NeedsOwnService);
}
