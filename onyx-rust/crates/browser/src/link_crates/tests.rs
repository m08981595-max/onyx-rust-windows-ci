use super::*;
use super::*;

#[test]
fn account_ads_containers_live_callers() {
    let mut linked = LinkedCrates::new();
    let out = linked.on_account_page_open(true, Service::KAccounts);
    assert!(out.dialog_mode_is_deletion);
    assert_eq!(out.gate, ServiceGate::NeedsOwnService);
    assert!(!out.service_name.is_empty());
    let out = linked.on_account_page_open(false, Service::KSync);
    assert!(!out.dialog_mode_is_deletion);

    let ads = linked.on_notification_ad_request();
    assert!(ads.cap_per_hour >= 0);
    assert_eq!(ads.gate, ServiceGate::NeedsOwnService);
    linked.on_ads_hour_tick();

    // بلا ألوان: فارغ صريح لا انهيار CHECK.
    let names = ["أ", "ب", "ج", "د"].map(String::from);
    assert!(linked.on_containers_startup(names.clone(), None).is_empty());
    let colors = DefaultContainerColors {
        blue60: 0xFF00_00FF,
        red60: 0xFFFF_0000,
        purple60: 0xFF80_0080,
        green60: 0xFF00_FF00,
    };
    let listed = linked.on_containers_startup(names, Some(colors));
    // على منصات التفعيل أربع، وغيرها فارغ بقرار العلم.
    assert!(listed.is_empty() || listed.len() == 4);
    assert_eq!(linked.container_ids().len(), listed.len());
}

#[test]
fn settings_cosmetic_email_history_localai() {
    let linked = LinkedCrates::new();
    // اسم نوع Shields حقيقي من جدول الكريت يمر،
    // والمخترع يُرفض.
    let known = onyx_rust_content_settings_core::brave_content_settings_utils::get_shields_content_settings_types()
        .first()
        .map(|t| {
            onyx_rust_content_settings_core::brave_content_settings_utils::get_shields_content_type_name(*t)
        });
    if let Some(name) = known {
        assert!(linked.on_site_setting_write(name).is_some());
    }
    assert!(linked.on_site_setting_write("onyx.no_such_type").is_none());

    let globals = linked.cosmetic_globals_script(true, false);
    assert!(globals.contains("scriptletGlobals"));
    assert!(globals.contains("deAmpEnabled = true"));

    assert_eq!(
        linked.on_email_aliases_route(EMAIL_ALIASES_SETTINGS_HOST),
        Some(ServiceGate::NeedsOwnService)
    );
    assert_eq!(linked.on_email_aliases_route("shields"), None);

    let (needs, lists, bytes) = linked.on_open_tab_passages(
        2,
        vec![IndexedPassages {
            indices: vec![0, 1],
            passages: vec!["نص".to_string()],
        }],
    );
    assert!(needs);
    assert_eq!(lists.len(), 2);
    assert_eq!(lists[0], lists[1]);
    assert_eq!(bytes, "نص".len() as u32);

    // افتراضية feature الكلام مطفأة في الكريت، فلا
    // عرض مدّعى؛ إن فُعّلت يومًا يرجع تاغ لغة.
    let _ = linked.on_speech_offer("en-US");
}

#[test]
fn metrics_psst_rewards_search_serp() {
    let mut linked = LinkedCrates::new();
    let (misc, p3a) = linked.on_usage_metric(7);
    assert_eq!(misc, p3a);
    assert_eq!(linked.recorded_metric_buckets().0.len(), 1);

    let rules = r#"[{"include":["https://*.example.com/*"],"name":"r1","version":1}]"#;
    assert_eq!(linked.on_psst_rules_loaded(rules), 1);
    assert_eq!(
        linked.psst_rules_for_url("https://sub.example.com/page"),
        vec!["r1".to_string()]
    );
    assert!(linked.psst_rules_for_url("https://other.test/").is_empty());
    assert_eq!(linked.on_psst_rules_loaded("not json"), 0);

    let (platform, auto, gate) = linked.on_rewards_publisher("youtube#chan", "DE");
    assert_eq!(platform.as_deref(), Some("youtube"));
    assert!(auto);
    assert_eq!(gate, ServiceGate::NeedsOwnService);
    assert!(!linked.on_rewards_publisher("x", "JP").1);

    let (name, keyword, url) = linked.default_search_engine();
    assert_eq!(name, "DuckDuckGo");
    assert_eq!(keyword, ":d");
    assert!(url.is_some());

    assert!(linked.serp_engine_allowed(SearchEngineType::Duckduckgo));
}

#[test]
fn talk_tor_web_discovery_no_vpn() {
    let mut linked = LinkedCrates::new();
    let (widget, card, gate) = linked.on_talk_surface(true, false, true);
    assert!(widget && card);
    assert_eq!(gate, ServiceGate::NeedsOwnService);
    let (_, _, gate) = linked.on_talk_surface(true, true, true);
    assert_eq!(gate, ServiceGate::DisabledByDecision);

    assert_eq!(linked.on_tor_window(true, 9050), 9050);
    assert!(linked.tor_profile_active());
    assert_eq!(linked.on_tor_window(false, -1), 0);
    assert!(!linked.tor_profile_active());

    // بلا خدمة بحث مقابلنا: لا شريط، صراحة.
    assert!(!linked.on_web_discovery_bar(false, false, 1_000_000));
    let (text, include) = linked.webcompat_report_component("no-such-component");
    assert_eq!(text, if include { "true" } else { "false" });
}

#[test]
fn profile_services_live_callers() {
    let mut linked = LinkedCrates::new();
    let (init, extensions, local_data_started) = linked.on_profile_created();
    assert!(init.default_search_version > 0);
    assert!(extensions.manifest.has_key);
    assert!(local_data_started);
    assert!(linked
        .profile_extensions_mut()
        .must_remain_installed(onyx_rust_extensions::extension_ids::BRAVE_EXTENSION_ID));
    assert!(
        linked.with_profile_component_updater(|service| { service.local_data_files_initialized() })
    );
    assert_eq!(
        linked
            .profile_browser_data_mut()
            .number_of_profiles(2, false),
        2
    );
    assert_eq!(linked.on_browser_launch("1.0", false, 0).status, None);
    assert_eq!(linked.shields_site_blocked_count("example.com"), 0);
    assert_eq!(
        linked.shields_note_blocked("example.com", "https://example.com/ad.js"),
        1
    );
    assert_eq!(linked.shields_site_blocked_count("example.com"), 1);
    let startup = linked.on_account_startup(None, None);
    let _ = startup;
    let _ = linked.on_account_settings_open(None);
    assert_eq!(
        linked.account_action_gate(None),
        AccountServiceGate::DisabledByFeature
    );
    assert_eq!(
        linked.on_sku_talk_credential_request("https://example.com", "example.com"),
        AccountServiceGate::OriginNotAllowlisted
    );
    assert!(!linked.profile_account_mut().is_logged_in_locally());
    let _ = linked.on_widevine_request(1, "https://example.com");
    assert_eq!(linked.on_player_page_requested().title, "ONYX Player");
    let _ = linked.on_pdf_opened(b"%PDF-");
    let _ = linked.on_youtube_pip_requested(1);
    assert!(!linked.profile_media_mut().pdf_engine_present());
    let _ = linked.on_psst_profile_created();
    let _ = linked.on_psst_navigation(Some(1), "https://example.com/");
    let _ = linked.on_security_profile_created();
    let _ = linked.on_security_navigation("https://example.com/");
    let samples: Vec<(f64, f64)> = (0..=10).map(|i| (i as f64 * 60.0, 100.0)).collect();
    assert!(linked.memory_growth_verdict(&samples, 0.0, 120.0).is_some());
}

#[test]
fn psst_execution_plan_reads_scripts_and_blocks_missing() {
    let mut linked = LinkedCrates::new();
    let rules = r#"[
        {"include":["https://*.example.com/*"],"name":"r1",
         "user_script":"user.js","policy_script":"policy.js","version":3},
        {"include":["https://*.example.com/*"],"name":"gone",
         "user_script":"user.js","policy_script":"policy.js","version":1}
    ]"#;
    assert_eq!(linked.on_psst_rules_loaded(rules), 2);

    let component = std::env::temp_dir().join(format!("onyx-team8-psst-{}", std::process::id()));
    let scripts = component.join("scripts").join("r1");
    std::fs::create_dir_all(&scripts).unwrap();
    std::fs::write(scripts.join("user.js"), "user();").unwrap();
    std::fs::write(scripts.join("policy.js"), "policy();").unwrap();

    let plan = linked.psst_execution_plan("https://sub.example.com/", &component);
    assert_eq!(plan.steps.len(), 1);
    assert_eq!(plan.steps[0].rule_name, "r1");
    assert_eq!(plan.steps[0].version, 3);
    assert_eq!(plan.steps[0].user_script, "user();");
    assert_eq!(plan.steps[0].policy_script, "policy();");
    // غياب سكربتَي القاعدة الثانية يحجبها كاملة،
    // لا خطوة جزئية ولا نجاح صامت.
    assert_eq!(plan.missing_script_rules, vec!["gone".to_string()]);
    // رابط غير مطابق: خطة فارغة تمامًا.
    assert_eq!(
        linked.psst_execution_plan("https://other.test/", &component),
        PsstExecutionPlan::default()
    );
    let _ = std::fs::remove_dir_all(&component);
}
#[test]
fn wave6_services_live_callers() {
    let mut linked = LinkedCrates::new();
    let (ads, _audit, safebrowsing) = linked.on_wave6_profile_opened(1_700_000_000);
    assert!(ads.is_ok());
    // الافتراضي Brave محجوب، لا وجهة تُعاد.
    assert!(format!("{:?}", safebrowsing).contains("Blocked"));
    let (serp, _shields) = linked.on_wave6_navigation(
        "https://www.google.com/search?q=test",
        "https",
        "www.google.com",
    );
    assert!(serp.recorded || serp.engine_type.is_some());
    assert!(linked.on_wave6_new_tab_opened().is_ok());
    assert!(linked.on_wave6_search_asked(20_000).is_ok());
    // Talk بلا خادمنا: بوابة مغلقة typed لا نجاح كاذب.
    let talk = linked.on_wave6_talk_event(ProfileTalkEvent::PrepareSession {
        room_id: "room-1".to_string(),
    });
    assert!(talk.is_err());
    let outcome =
        linked.on_wave6_history_embeddings_event(ProfileHistoryEmbeddingsEvent::HistoryDeleted {
            for_all_history: true,
            deleted_url_ids: Vec::new(),
            deleted_visit_ids: Vec::new(),
        });
    // معطلة افتراضيًا: حذف بلا صفوف ولا عبارات منفذة.
    assert!(matches!(
        outcome,
        ProfileHistoryEmbeddingsOutcome::Deletions(ref d)
            if d.rows_removed == 0 && d.planned_delete_statements.is_empty()
    ));
}

#[test]
fn wave7_linked_crates_live_callers() {
    use onyx_rust_ads::ad_info::{AdInfo, AdType, TargetUrl};
    use onyx_rust_news::feed_sampling::ArticleMetadata;
    use onyx_rust_ui::ntp_sponsored_content_util::SponsoredCreative;
    let mut linked = LinkedCrates::new();
    let (rewards, news, ai) = linked.on_profile_opened_wave7(Wave7ProfileOpenInput {
        language: "en".into(),
        country: "US".into(),
        switch_args: vec!["--brave-news-region=en_US".into()],
        news_opted_in: true,
        news_show_today: true,
        changed_at: "2026-12-21T00:00:00Z".into(),
        ..Default::default()
    });
    assert_eq!(rewards.registered_prefs, 49);
    assert!(news.enabled);
    assert_eq!(news.region_override.as_deref(), Some("en_US"));
    assert_eq!(ai.pref_names.len(), 5);
    // محفظة: عنوان bech32 صالح من متجه BIP-173 ومبلغ عشري.
    let wallet = linked.on_wallet_navigation("a12uel5l", "42", false);
    assert!(wallet.valid_address);
    assert_eq!(wallet.amount_base10.as_deref(), Some("42"));
    assert_eq!(wallet.gate, Wave7Gate::NeedsOwnService);
    let (found, gate) = linked.on_rewards_hash_prefix_navigation("example.com");
    assert!(!found && gate == Wave7Gate::LocalFileUnavailable);
    // حساب/SKU: حالة محلية ونتيجة mojom بلا Ok كاذب.
    let state = linked.on_account_state_open(false);
    assert!(state.state.is_some());
    let sdk = linked.on_sku_sdk_request("https://example.com", "example.com");
    assert_eq!(sdk.gate, AccountServiceGate::OriginNotAllowlisted);
    // إعلانات: مرشح صالح ومهام مؤجلة وتقسيم مدعوم.
    let ad = NotificationAdInfo {
        base: AdInfo {
            ad_type: AdType::NotificationAd,
            placement_id: "p".into(),
            creative_instance_id: "ci".into(),
            creative_set_id: "cs".into(),
            campaign_id: "c".into(),
            advertiser_id: "a".into(),
            segment: "untargeted".into(),
            target_url: TargetUrl::valid("https://example.com/"),
        },
        title: "t".into(),
        body: "b".into(),
    };
    assert!(
        linked
            .on_notification_ad_candidate(ad, 1_000)
            .accepted_locally
    );
    assert_eq!(
        linked
            .on_ads_deferred_startup(&["onboarding", "reactions"])
            .unwrap(),
        vec!["onboarding", "reactions"]
    );
    assert_eq!(
        linked.on_ads_deferred_startup(&["late"]),
        Err(AdsWave7Gate::QueueStopped)
    );
    assert_eq!(
        linked.on_subdivision_selected("CA-ON").supported_name,
        Some("Ontario")
    );
    // News/AI/UI أحداث تبويب جديد وتنقل.
    let pick = linked.on_news_feed_new_tab(
        vec![(
            "a".to_string(),
            ArticleMetadata {
                weighting: 1.0,
                visited: false,
                subscribed: true,
            },
        )],
        0.5,
    );
    assert_eq!(pick.random_pick.as_deref(), Some("a"));
    let yt = linked.on_ai_chat_youtube_navigation("m.youtube.com", None, None);
    assert!(yt.is_youtube && yt.gate == Wave7Gate::NeedsOwnService);
    let disclosure = linked.on_new_tab_takeover(false, true);
    assert!(disclosure.show_infobar);
    assert_eq!(disclosure.gate, UiWave7Gate::NeedsOwnService);
    let sponsored = linked.on_sponsored_content_request(
        "creative/index.html",
        Some(vec![SponsoredCampaign {
            creatives: vec![SponsoredCreative {
                file_path: "path/to/creative/index.html".into(),
            }],
        }]),
    );
    assert_eq!(
        sponsored.resolved_path.as_deref(),
        Some("path/to/creative/index.html")
    );
    assert_eq!(
        linked.on_sponsored_content_request("../secret", None).gate,
        UiWave7Gate::BlockedTraversal
    );
}

#[test]
fn host_event_bridge_reaches_profile_services() {
    // wave9-C: دورة حياة مضيف كاملة عبر الموزّع
    // نفسه الذي يستدعيه FFI، بلا رابط في الخرج.
    let mut linked = LinkedCrates::new();
    let get = |rows: &[(&str, String)], key: &str| {
        rows.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let opened = linked.on_host_event(
        "profile-opened",
        &["0", "ar", "1700000000", "1700000000000000"],
    );
    assert_eq!(get(&opened, "action"), "profile-opened");
    assert_eq!(get(&opened, "gate"), "local");
    assert_ne!(get(&opened, "profile_init_steps"), "0");
    assert_eq!(get(&opened, "rewards_registered_prefs"), "49");
    assert!(!get(&opened, "local_ai_gate").is_empty());
    // إعادة فتح لا تعيد خدمات الإقلاع.
    let again = linked.on_host_event(
        "profile-opened",
        &["0", "ar", "1700000001", "1700000001000000"],
    );
    assert_eq!(get(&again, "action"), "already-opened");

    let window = linked.on_host_event("window-created", &["0", "1"]);
    assert_eq!(get(&window, "windows_open"), "1");
    let tab = linked.on_host_event("new-tab", &["0", "1", "1", "0"]);
    assert_eq!(get(&tab, "tabs_opened"), "1");
    assert_ne!(get(&tab, "ntp_views_wave6"), "not-newtab-page");
    let activated = linked.on_host_event("tab-activated", &["0", "0", "1"]);
    assert_eq!(get(&activated, "activations"), "1");

    let nav = linked.on_host_event(
        "navigation",
        &["0", "7", "https://example.com/path?q=secret"],
    );
    assert_eq!(get(&nav, "action"), "navigation");
    assert_eq!(get(&nav, "navigations"), "1");
    assert!(!get(&nav, "security_verdict").is_empty());
    assert!(!get(&nav, "serp_gate").is_empty());
    // لا رابط ولا استعلام في خرج الجسر أبدًا.
    assert!(nav
        .iter()
        .all(|(_, v)| !v.contains("example.com") && !v.contains("secret")));

    // خاصة: عدّ فقط، لا خدمات بروفايل عادية.
    let private_nav = linked.on_host_event("navigation", &["1", "8", "https://private.example/"]);
    assert_eq!(get(&private_nav, "gate"), "private-counted-only");
    assert_eq!(get(&private_nav, "security_verdict"), "");

    let closed_tab = linked.on_host_event("tab-closed", &["0", "0"]);
    assert_eq!(get(&closed_tab, "tabs_closed"), "1");
    let closed_window = linked.on_host_event("window-closed", &["0", "0", "0"]);
    assert_eq!(get(&closed_window, "windows_open"), "0");
    assert_eq!(get(&closed_window, "profile_ui"), "closed");
    assert_eq!(linked.host_event_counters(), (0, 1, 1, 1, 2));

    let shutdown = linked.on_host_event("shutdown", &["0"]);
    assert_eq!(get(&shutdown, "profile_was_opened"), "true");
    assert_eq!(get(&shutdown, "navigations"), "2");
    assert_eq!(get(&shutdown, "profile_ui"), "already-closed");

    // فشل مغلق: مجهول وناقص الحقول.
    let unknown = linked.on_host_event("no-such-event", &[]);
    assert_eq!(get(&unknown, "gate"), "unknown-event");
    let invalid = linked.on_host_event("navigation", &["0"]);
    assert_eq!(get(&invalid, "gate"), "invalid-fields");
}

#[test]
fn host_event_persistence_round_trip() {
    // wave9: فتح بمسار بروفايل حقيقي يحفظ عند
    // shutdown، وإعادة الفتح تستعيد الأقسام.
    let dir = std::env::temp_dir().join(format!("onyx-linked-persist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir_s = dir.to_string_lossy().into_owned();
    let get = |rows: &[(&str, String)], key: &str| {
        rows.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let mut linked = LinkedCrates::new();
    let opened = linked.on_host_event(
        "profile-opened",
        &["0", "ar", "1700000000", "1700000000000000", &dir_s],
    );
    assert_eq!(get(&opened, "persistence_load"), "missing");
    assert!(opened.iter().all(|(_, v)| !v.contains(&dir_s)));
    let shutdown = linked.on_host_event("shutdown", &["0"]);
    assert!(get(&shutdown, "persistence_save").starts_with("saved:27:"));
    assert!(dir.join("profile-store.json").exists());

    let mut reopened = LinkedCrates::new();
    let opened2 = reopened.on_host_event(
        "profile-opened",
        &["0", "ar", "1700000001", "1700000001000000", &dir_s],
    );
    assert_eq!(get(&opened2, "persistence_load"), "loaded");
    assert_ne!(get(&opened2, "persistence_applied"), "0");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn war_host_event_wiring_locale_flags_and_navigation() {
    // موجة 15ج: locale بدولة (ar-EG) يربط Ads/Rewards
    // عند فتح البروفايل، والتنقّل يقرأ القرار المحفوظ.
    let mut linked = LinkedCrates::new();
    let get = |rows: &[(&str, String)], key: &str| {
        rows.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let opened = linked.on_host_event(
        "profile-opened",
        &["0", "ar-EG", "1700000000", "1700000000000000"],
    );
    assert_eq!(get(&opened, "ads_language"), "ar");
    assert_eq!(get(&opened, "ads_country"), "EG");
    assert_eq!(get(&opened, "ads_supported_region"), "true");
    assert_eq!(get(&opened, "rewards_unsupported_region"), "false");
    let nav = linked.on_host_event("navigation", &["0", "7", "https://example.com/path"]);
    assert_eq!(get(&nav, "rewards_unsupported_region"), "false");
    assert_eq!(get(&nav, "rewards_auto_contribute_supported"), "true");
    assert!(get(&nav, "ads_notification_eligibility").contains("NotificationsDisabled"));
    assert!(nav.iter().all(|(_, v)| !v.contains("example.com")));
}

#[test]
fn wave17_war_host_hash_store_and_close_lifecycle() {
    // موجة 17ب: ملف RewardsCreators.db في مجلد
    // البروفايل يُفتح عند profile-opened ويفحص عند
    // التنقّل، والإغلاق يغلق Ads/المخزن صراحة،
    // وإعادة الفتح في العملية نفسها تعمل.
    let dir = std::env::temp_dir().join(format!("onyx-wave17-host-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // صيغة المخزن المترجمة: إصدار/حجم بادئة/عدد ثم
    // بادئة SHA-256("abc")[..4] = ba7816bf.
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&4u32.to_le_bytes());
    bytes.extend_from_slice(&1u64.to_le_bytes());
    bytes.extend_from_slice(&[0xba, 0x78, 0x16, 0xbf]);
    std::fs::write(dir.join("RewardsCreators.db"), bytes).unwrap();
    let dir_s = dir.to_string_lossy().into_owned();
    let get = |rows: &[(&str, String)], key: &str| {
        rows.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };

    let mut linked = LinkedCrates::new();
    let opened = linked.on_host_event(
        "profile-opened",
        &["0", "ar-EG", "1700000000", "1700000000000000", &dir_s],
    );
    assert_eq!(get(&opened, "rewards_hash_store_open"), "true");
    assert!(opened.iter().all(|(_, v)| !v.contains(&dir_s)));

    let nav = linked.on_host_event("navigation", &["0", "7", "https://abc/path"]);
    assert_eq!(get(&nav, "rewards_hash_found"), "true");
    assert!(get(&nav, "rewards_hash_gate").contains("NeedsOwnService"));

    let shutdown = linked.on_host_event("shutdown", &["0"]);
    assert_eq!(get(&shutdown, "ads_profile_closed"), "closed");
    assert_eq!(get(&shutdown, "rewards_hash_store_closed"), "closed");
    assert_eq!(
        get(&shutdown, "rewards_initialization_shutdown"),
        "not-ready"
    );
    assert!(get(&shutdown, "persistence_save").starts_with("saved:27:"));

    // إعادة فتح في العملية نفسها: Ads تعود والمخزن
    // يُبنى من الملف من جديد.
    let reopened = linked.on_host_event(
        "profile-opened",
        &["0", "ar-EG", "1700000100", "1700000100000000", &dir_s],
    );
    assert_eq!(get(&reopened, "action"), "profile-opened");
    assert_eq!(get(&reopened, "ads_profile_opened"), "true");
    assert_eq!(get(&reopened, "rewards_hash_store_open"), "true");
    let shutdown2 = linked.on_host_event("shutdown", &["0"]);
    assert_eq!(get(&shutdown2, "ads_profile_closed"), "closed");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wave18_ads_settings_single_source_at_host_open() {
    // موجة 18ب: إعدادات Ads في ملف البروفايل (ما
    // تكتبه بطاقة الإعدادات) تصل خدمة البروفايل عند
    // فتح المضيف، فلا حالة ثانية منفصلة: المموّلة
    // بافتراضي تسجيل الأصل مفعّلة، والانضمام من قرار
    // Rewards، والسقف فوق المحلي مقصوص معلن.
    let dir = std::env::temp_dir().join(format!("onyx-wave18-host-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("stage7.txt"),
        "onyx.ads.notifications_enabled=1\n\
         onyx.ads.ads_per_hour=50\n\
         service_rewards_enabled=1\n",
    )
    .unwrap();
    let dir_s = dir.to_string_lossy().into_owned();
    let get = |rows: &[(&str, String)], key: &str| {
        rows.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };

    let mut linked = LinkedCrates::new();
    let opened = linked.on_host_event(
        "profile-opened",
        &["0", "ar-EG", "1700000000", "1700000000000000", &dir_s],
    );
    assert_eq!(get(&opened, "ads_settings_applied"), "applied");
    assert_eq!(get(&opened, "ads_settings_cap_clamped"), "true");
    assert_eq!(get(&opened, "ads_rewards_opted_in"), "true");
    // لا مفتاح مموّلة في الملف: افتراضي الأصل مفعّل،
    // لا افتراضي الخدمة القديم المطفأ.
    assert_eq!(get(&opened, "ads_sponsored_enabled"), "true");
    let nav = linked.on_host_event("navigation", &["0", "7", "https://example.com/"]);
    assert!(
        get(&nav, "ads_notification_eligibility").contains("Eligible"),
        "{}",
        get(&nav, "ads_notification_eligibility")
    );
    let shutdown = linked.on_host_event("shutdown", &["0"]);
    assert!(get(&shutdown, "persistence_save").starts_with("saved:27:"));

    // تغيير الإعدادات ثم إعادة الفتح: الإعدادات تكسب
    // قسم Ads المحفوظ (المموّلة كانت مفعّلة فيه).
    std::fs::write(
        dir.join("stage7.txt"),
        "onyx.ads.notifications_enabled=1\n\
         onyx.ads.sponsored_enabled=0\n\
         service_rewards_enabled=1\n",
    )
    .unwrap();
    let reopened = linked.on_host_event(
        "profile-opened",
        &["0", "ar-EG", "1700000100", "1700000100000000", &dir_s],
    );
    assert_eq!(get(&reopened, "ads_settings_applied"), "applied");
    assert_eq!(get(&reopened, "ads_sponsored_enabled"), "false");
    let nav = linked.on_host_event("navigation", &["0", "7", "https://example.com/"]);
    assert!(
        get(&nav, "ads_notification_eligibility").contains("SponsoredDisabled"),
        "{}",
        get(&nav, "ads_notification_eligibility")
    );
    let _ = linked.on_host_event("shutdown", &["0"]);
    let _ = std::fs::remove_dir_all(&dir);
}
