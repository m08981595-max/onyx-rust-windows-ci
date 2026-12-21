use super::*;
// `email-aliases/test_utils` أداة اختبار في الأصل:
// استعمالها هنا فقط، ولا تصل لكود الإنتاج أعلاه.
use onyx_rust_email_aliases::bounds::{BraveDomains, ServicesEnvironment};
use onyx_rust_email_aliases::test_utils::get_email_aliases_service_url;

fn service() -> ProfileRemaining {
    ProfileRemaining::new(ProfileRemainingConfig::default())
}

#[test]
fn ai_chat_prefs_are_gated_and_counted_locally() {
    let mut service = service();
    assert_eq!(ProfileRemaining::ai_chat_pref_names().len(), 63);
    // تخزين قبل قبول الإخلاء مرفوض.
    assert_eq!(
        service.set_ai_chat_pref(AI_CHAT_STORAGE_ENABLED, RemainingPrefValue::Bool(true)),
        Err(ProfileRemainingError::DisclaimerNotAccepted)
    );
    // مادة اعتماد وAndroid-فقط واسم مجهول: رفض مسمّى.
    assert!(matches!(
        service.set_ai_chat_pref(
            AI_CHAT_PREMIUM_CREDENTIAL_CACHE,
            RemainingPrefValue::String("secret".to_string())
        ),
        Err(ProfileRemainingError::SensitivePrefRefused(_))
    ));
    assert!(matches!(
        service.set_ai_chat_pref(
            AI_CHAT_SUBSCRIPTION_ACTIVE_ANDROID,
            RemainingPrefValue::Bool(true)
        ),
        Err(ProfileRemainingError::AndroidOnlyPref(_))
    ));
    assert!(matches!(
        service.set_ai_chat_pref("onyx.ai_chat.unknown", RemainingPrefValue::Bool(true)),
        Err(ProfileRemainingError::UnknownPref(_))
    ));

    let status = service.accept_ai_chat_disclaimer(1_700_000_000);
    assert_eq!(status.disclaimer_accepted_at, Some(1_700_000_000));
    assert!(status.user_dismissed_storage_notice);
    service
        .set_ai_chat_pref(AI_CHAT_STORAGE_ENABLED, RemainingPrefValue::Bool(true))
        .unwrap();
    service
        .set_ai_chat_pref(AI_CHAT_USER_MEMORY_ENABLED, RemainingPrefValue::Bool(true))
        .unwrap();
    service
        .set_ai_chat_string_list(
            AI_CHAT_SKILLS,
            vec![" بحث ".to_string(), String::new(), "تلخيص".to_string()],
        )
        .unwrap();
    service.set_ai_chat_dictation_locale("ar-EG").unwrap();
    service
        .mark_ai_chat_remote_models_cached(1_700_000_100)
        .unwrap();
    assert_eq!(
        service.record_ai_chat_usage(AiChatUsageKind::Chat, 1_700_000_200),
        Ok(1)
    );
    assert_eq!(
        service.record_ai_chat_usage(AiChatUsageKind::Prompt, 1_700_000_300),
        Ok(1)
    );
    let status = service.ai_chat_status();
    assert!(status.storage_enabled && status.user_memory_enabled);
    assert_eq!(status.skills, vec!["بحث".to_string(), "تلخيص".to_string()]);
    assert_eq!(status.dictation_locale.as_deref(), Some("ar-EG"));
    assert_eq!(status.remote_models_cached_at, Some(1_700_000_100));
    assert_eq!(status.known_pref_names, 63);
    // إطفاء التخزين يُطفئ الذاكرة معه.
    service
        .set_ai_chat_pref(AI_CHAT_STORAGE_ENABLED, RemainingPrefValue::Bool(false))
        .unwrap();
    assert!(!service.ai_chat_status().user_memory_enabled);
    // التصدير بلا مواد اعتماد أصلًا.
    assert!(!service
        .export_prefs()
        .contains_key(AI_CHAT_PREMIUM_CREDENTIAL_CACHE));
}

#[test]
fn ai_chat_policy_off_blocks_enabling_and_usage() {
    let mut service = ProfileRemaining::new(ProfileRemainingConfig {
        ai_chat_enabled_by_policy: false,
        ..ProfileRemainingConfig::default()
    });
    service.accept_ai_chat_disclaimer(1);
    assert_eq!(
        service.set_ai_chat_pref(AI_CHAT_STORAGE_ENABLED, RemainingPrefValue::Bool(true)),
        Err(ProfileRemainingError::AiChatDisabledByPolicy)
    );
    assert_eq!(
        service.record_ai_chat_usage(AiChatUsageKind::Sidebar, 2),
        Err(ProfileRemainingError::AiChatDisabledByPolicy)
    );
}

#[test]
fn tor_prefs_register_migrate_and_gate_onion() {
    let mut service = service();
    let status = service.tor_status();
    assert!(!status.tor_disabled);
    assert_eq!(status.proxy_mode, TorProxyMode::EmbeddedTor);
    assert_eq!(status.profile_id, "Tor::Profile");
    assert_eq!(status.profile_dir, "Tor Profile");
    // المهجور مسجل لخطة الترحيل ثم يُمسح بها.
    assert_eq!(
        service.migrate_obsolete_tor_prefs(),
        vec!["tor.onion_only_in_tor_windows"]
    );
    assert!(service.migrate_obsolete_tor_prefs().is_empty());
    assert!(!service
        .export_prefs()
        .contains_key("tor.onion_only_in_tor_windows"));

    assert_eq!(
        service.onion_navigation_decision("example.onion"),
        OnionNavigationOutcome::NeedsExplicitTorWindow
    );
    service.set_auto_onion_redirect(true);
    assert_eq!(
        service.onion_navigation_decision("example.onion"),
        OnionNavigationOutcome::OpenInTorWindow {
            profile_id: "Tor::Profile",
            profile_dir: "Tor Profile",
        }
    );
    assert_eq!(
        service.onion_navigation_decision("example.com"),
        OnionNavigationOutcome::StayInCurrentWindow
    );
    service.set_tor_disabled(true);
    assert_eq!(
        service.onion_navigation_decision("example.onion"),
        OnionNavigationOutcome::BlockedTorDisabled
    );
    service.set_tor_disabled(false);

    // نصف إعداد بروكسي مرفوض، والكامل يُخزَّن.
    assert!(service.set_tor_custom_proxy("127.0.0.1", 0).is_err());
    assert!(service.set_tor_custom_proxy("not-an-ip", 9050).is_err());
    let status = service.set_tor_custom_proxy("127.0.0.1", 9050).unwrap();
    assert_eq!(
        status.proxy_mode,
        TorProxyMode::CustomProxy {
            address: "127.0.0.1".to_string(),
            port: 9050,
        }
    );
    let status = service.set_tor_custom_proxy("", 0).unwrap();
    assert_eq!(status.proxy_mode, TorProxyMode::EmbeddedTor);

    service
        .set_tor_bridges_config(vec![(
            "builtin".to_string(),
            RemainingPrefValue::StringList(vec!["obfs4".to_string()]),
        )])
        .unwrap();
    let status = service.mark_builtin_bridges_requested(1_700_000_000);
    assert!(status.bridges_configured);
    assert_eq!(status.builtin_bridges_request_time, Some(1_700_000_000));
}

#[test]
fn playlist_buildflags_gate_items_and_page() {
    let mut service = service();
    let status = service.playlist_status();
    assert!(status.enabled && status.webui_enabled);
    assert!(status.default_enabled && status.default_webui_enabled);
    service
        .add_playlist_item(PlaylistItem {
            id: "a".to_string(),
            title: "أ".to_string(),
            url: "https://example.com/a".to_string(),
        })
        .unwrap();
    assert!(matches!(
        service.add_playlist_item(PlaylistItem {
            id: "a".to_string(),
            title: "مكرر".to_string(),
            url: "https://example.com/b".to_string(),
        }),
        Err(ProfileRemainingError::DuplicatePlaylistItem(_))
    ));
    assert_eq!(service.open_playlist_page().unwrap().len(), 1);
    service.remove_playlist_item("a").unwrap();
    assert!(service.playlist_items().is_empty());

    // بلا toolkit_views: الميزة قائمة والواجهة محجوبة.
    let no_views = ProfileRemaining::new(ProfileRemainingConfig {
        toolkit_views: false,
        ..ProfileRemainingConfig::default()
    });
    assert!(no_views.playlist_status().enabled);
    assert!(!no_views.playlist_status().webui_enabled);
    assert_eq!(
        no_views.open_playlist_page(),
        Err(ProfileRemainingError::PlaylistWebUiDisabled)
    );
    // تجاوز بناء يطفئ الميزة كلها رغم الاشتقاق.
    let mut overridden = ProfileRemaining::new(ProfileRemainingConfig {
        playlist_override: Some(false),
        ..ProfileRemainingConfig::default()
    });
    assert!(!overridden.playlist_status().enabled);
    assert!(overridden.playlist_status().default_enabled);
    assert_eq!(
        overridden.add_playlist_item(PlaylistItem {
            id: "x".to_string(),
            title: "x".to_string(),
            url: "https://example.com/x".to_string(),
        }),
        Err(ProfileRemainingError::PlaylistDisabled)
    );
}

#[test]
fn extension_manifest_audited_and_identity_gated() {
    let mut service = service();
    let audit = service.audit_builtin_extension_manifest();
    assert!(audit.structure_valid);
    assert_eq!(audit.manifest_version, 2);
    assert_eq!(audit.permissions.len(), 18);
    assert_eq!(audit.broad_host_permissions, vec!["*://*/*", "<all_urls>"]);
    assert!(audit.sensitive_permissions.contains(&"cookies"));
    assert!(audit.csp_allows_any_connect);
    assert!(audit.has_reference_key);
    assert_eq!(audit.icon_sizes.len(), 6);
    // بلا هويتنا: لا تسجيل بهوية Brave المرجعية.
    assert!(matches!(
        service.register_builtin_extension(),
        ExtensionRegistrationOutcome::NeedsOwnIdentity { .. }
    ));
    // هوية Brave نفسها مرفوضة ولو زُوّدت صراحة.
    let mut brave_identity = ProfileRemaining::new(ProfileRemainingConfig {
        own_extension_name: Some(NAME.to_string()),
        own_extension_public_key: Some(KEY.to_string()),
        ..ProfileRemainingConfig::default()
    });
    assert!(matches!(
        brave_identity.register_builtin_extension(),
        ExtensionRegistrationOutcome::NeedsOwnIdentity { .. }
    ));
    // هويتنا: جاهزة لواصف تسجيل المضيف.
    let mut own = ProfileRemaining::new(ProfileRemainingConfig {
        own_extension_name: Some("ONYX RUST".to_string()),
        own_extension_public_key: Some("own-public-key".to_string()),
        ..ProfileRemainingConfig::default()
    });
    assert!(matches!(
        own.register_builtin_extension(),
        ExtensionRegistrationOutcome::Ready {
            permission_count: 18,
            ..
        }
    ));
}

#[test]
fn shields_rules_evaluate_and_count() {
    let mut service = service();
    let outcome = service
        .add_fingerprinting_rule(OwnedContentRule {
            scheme: String::new(),
            primary: OwnedHostPattern::Host("tracker.example".to_string()),
            secondary_scheme: String::new(),
            secondary: OwnedHostPattern::Wildcard,
            setting: ContentSetting::Block,
            source: SettingSource::User,
        })
        .unwrap();
    assert_eq!(outcome.converted_source, ContentSettingSource::User);
    assert_eq!(outcome.counts.aggressive, 1);
    // قاعدة balanced تُتخطى في مسح البصمة ولو طابقت.
    service
        .add_balanced_fingerprinting_rule(
            OwnedHostPattern::Host("balanced.example".to_string()),
            ContentSetting::Allow,
            SettingSource::Policy,
        )
        .unwrap();
    service
        .add_webcompat_rule(OwnedContentRule {
            scheme: String::new(),
            primary: OwnedHostPattern::DomainAndSubdomains("example.com".to_string()),
            secondary_scheme: String::new(),
            secondary: OwnedHostPattern::Wildcard,
            setting: ContentSetting::Allow,
            source: SettingSource::RemoteList,
        })
        .unwrap();
    service
        .add_cosmetic_rule(OwnedCosmeticRule {
            scheme: String::new(),
            primary: OwnedHostPattern::Host("news.example".to_string()),
            stored: vec![("cosmeticFilteringV2".to_string(), Some(1))],
        })
        .unwrap();

    let nav = service.evaluate_shields_navigation("https", "tracker.example");
    assert_eq!(nav.fingerprinting, ContentSetting::Block);
    let nav = service.evaluate_shields_navigation("https", "balanced.example");
    assert_eq!(nav.fingerprinting, ContentSetting::Default);
    let nav = service.evaluate_shields_navigation("https", "www.example.com");
    assert_eq!(nav.webcompat, ContentSetting::Allow);
    assert_eq!(nav.webcompat_counts.allow, 1);
    assert_eq!(nav.cosmetic_counts.aggressive, 1);

    // feature الاستثناءات مطفأة: webcompat افتراضي.
    let mut feature_off = ProfileRemaining::new(ProfileRemainingConfig {
        webcompat_exceptions_feature_enabled: false,
        ..ProfileRemainingConfig::default()
    });
    feature_off
        .add_webcompat_rule(OwnedContentRule {
            scheme: String::new(),
            primary: OwnedHostPattern::Wildcard,
            secondary_scheme: String::new(),
            secondary: OwnedHostPattern::Wildcard,
            setting: ContentSetting::Allow,
            source: SettingSource::User,
        })
        .unwrap();
    assert_eq!(
        feature_off
            .evaluate_shields_navigation("https", "example.com")
            .webcompat,
        ContentSetting::Default
    );
    service.clear_shields_rules();
    assert_eq!(
        service
            .evaluate_shields_navigation("https", "tracker.example")
            .fingerprinting,
        ContentSetting::Default
    );
}

#[test]
fn safebrowsing_brave_default_blocked_own_endpoint_gated() {
    // الافتراضي Brave: محجوب ولا يُعاد كوجهة.
    let mut service = service();
    let outcome = service.evaluate_safebrowsing_gate();
    assert_eq!(outcome.gate, SafeBrowsingGate::BlockedBraveDefault);
    assert_eq!(outcome.own_endpoint_host, None);
    assert_eq!(outcome.build_arg_name, "safebrowsing_api_endpoint");
    assert_eq!(outcome.build_flags_header, "buildflags.h");
    // تجاوز بناء لوجهة Brave: محجوب كذلك.
    let mut brave_override = ProfileRemaining::new(ProfileRemainingConfig {
        safebrowsing_build_arg_override: Some("safebrowsing.brave.com".to_string()),
        own_safebrowsing_endpoint: Some("https://sb.onyx.example".to_string()),
        ..ProfileRemainingConfig::default()
    });
    assert_eq!(
        brave_override.evaluate_safebrowsing_gate().gate,
        SafeBrowsingGate::BlockedBraveEndpoint
    );
    // نقطة خدمتنا الصريحة: واصف جاهز للمضيف فقط.
    let mut own = ProfileRemaining::new(ProfileRemainingConfig {
        own_safebrowsing_endpoint: Some("https://sb.onyx.example/check".to_string()),
        ..ProfileRemainingConfig::default()
    });
    let outcome = own.evaluate_safebrowsing_gate();
    assert_eq!(outcome.gate, SafeBrowsingGate::ReadyForOwnService);
    assert_eq!(
        outcome.own_endpoint_host.as_deref(),
        Some("sb.onyx.example")
    );
    // حكم محلي يغني عن البوابة.
    own.record_safebrowsing_verdict("bad.example", SafeBrowsingVerdict::Dangerous)
        .unwrap();
    assert_eq!(
        own.safebrowsing_navigation_decision("bad.example"),
        SafeBrowsingDecision::LocalVerdict(SafeBrowsingVerdict::Dangerous)
    );
    assert!(matches!(
        service.safebrowsing_navigation_decision("unknown.example"),
        SafeBrowsingDecision::Gate(SafeBrowsingOutcome {
            gate: SafeBrowsingGate::BlockedBraveDefault,
            ..
        })
    ));
}

#[test]
fn translate_needs_consent_and_user_key_only() {
    let mut service = service();
    assert!(ProfileRemaining::translate_consent_disclosure().contains("Google"));
    // بلا موافقة: لا مفتاح يُخزَّن ولا طلب يُجهَّز.
    assert!(service.set_translate_user_api_key("user-key-123").is_err());
    assert_eq!(
        service.prepare_translate("hello", "ar", None),
        Err(TranslateBlocked::ProviderDisabled)
    );
    service.grant_translate_consent(false);
    assert_eq!(
        service.prepare_translate("hello", "ar", None),
        Err(TranslateBlocked::AttributionNotAcknowledged)
    );
    service.grant_translate_consent(true);
    assert_eq!(
        service.prepare_translate("hello", "ar", None),
        Err(TranslateBlocked::MissingApiKey)
    );
    let status = service.set_translate_user_api_key("user-key-123").unwrap();
    assert!(status.has_user_api_key);
    assert_eq!(status.free_chars_per_month, 500_000);
    assert_eq!(status.usd_per_million_chars, 20);
    assert_eq!(status.quota_chars_per_minute, 6_000_000);
    let prepared = service
        .prepare_translate("hello", "ar", Some("en"))
        .unwrap();
    assert!(prepared.endpoint_is_official);
    assert_eq!(prepared.request.billed_chars, 5);
    assert_eq!(prepared.request.url, GOOGLE_CLOUD_TRANSLATE_BASIC_ENDPOINT);
    // العدّاد لا يتحرك إلا بتأكيد تنفيذ المضيف.
    assert_eq!(service.translate_status().chars_used_this_month, 0);
    let status = service.confirm_translate_executed();
    assert_eq!(status.chars_used_this_month, 5);
    assert_eq!(status.estimated_monthly_cost_cents, 0);
    // ميزانية صفر: منع مغلق.
    service.set_translate_monthly_budget(0);
    assert_eq!(
        service.prepare_translate("hello", "ar", None),
        Err(TranslateBlocked::MonthlyBudgetExceeded)
    );
    // سحب الموافقة يمسح المفتاح ويطفئ المزود.
    let status = service.revoke_translate_consent();
    assert!(!status.has_user_api_key);
    assert_eq!(status.provider, TranslateProvider::Disabled);
}

// Fixture تحديث موقّع Ed25519 بمفتاح اختبار مولّد
// محليًا لهذا الاختبار فقط؛ بلا شبكة وبلا أسرار إنتاج.
const UPDATE_PUBLIC_KEY: [u8; 32] = [
    250, 127, 199, 29, 132, 238, 222, 232, 64, 145, 197, 216, 112, 204, 152, 127, 10, 240, 174, 40,
    204, 8, 188, 161, 222, 239, 151, 35, 163, 225, 118, 210,
];
const UPDATE_MANIFEST: &[u8] = br#"{"schema":1,"product":"onyx-rust","channel":"stable","version":"2.0.0","sequence":7,"expires_at":2000000000,"artifacts":[{"platform":"windows","arch":"x86_64","file_name":"onyx-rust-2.0.0-windows-x86_64.zip","sha256":"468d69ef137bb441e6d3b74314746a89ebac93a8a439410a86f5867d90644f8f","size":42}]}"#;
const UPDATE_SIGNATURE_HEX: &[u8] = b"5c34eab1648bd6e92383ec8e6499064fa8fc4e8ea6c0534fde4326cb905e4b7a23e49aeb1d96fc97a80f9d54154dde6a49ba588cde2c3975cafd150acd86b901";
const UPDATE_ARTIFACT: &[u8] = b"onyx-rust-2.0.0-windows-x86_64.zip-fixture";

fn updater_service() -> ProfileRemaining {
    ProfileRemaining::new(ProfileRemainingConfig {
        updater_public_key: UPDATE_PUBLIC_KEY,
        current_version: "1.0.0".to_string(),
        updater_github_owner_repo: Some((
            "onyx-rust".to_string(),
            "onyx-rust-releases".to_string(),
        )),
        ..ProfileRemainingConfig::default()
    })
}

#[test]
fn updater_manifest_and_hash_checked_without_network() {
    let mut service = updater_service();
    let descriptor = service.updater_descriptor();
    assert_eq!(descriptor.product, "onyx-rust");
    assert_eq!(descriptor.manifest_name, "manifest.json");
    assert_eq!(descriptor.signature_name, "manifest.json.sig");
    assert_eq!(
        descriptor.base_url.as_deref(),
        Some("https://github.com/onyx-rust/onyx-rust-releases/releases/latest/download/")
    );
    // مانيفست موقّع بلا حزمة: متاح وبصمته معلّقة.
    assert!(matches!(
        service.check_update_manifest(UPDATE_MANIFEST, UPDATE_SIGNATURE_HEX, None, 1_700_000_000),
        Ok(UpdateCheckOutcome::AvailableNeedsArtifact { .. })
    ));
    // بصمة خاطئة: رفض، ولا حالة تتقدم.
    let mut tampered = UPDATE_ARTIFACT.to_vec();
    tampered[0] ^= 1;
    assert_eq!(
        service.check_update_manifest(
            UPDATE_MANIFEST,
            UPDATE_SIGNATURE_HEX,
            Some(&tampered),
            1_700_000_000
        ),
        Err(UpdateCheckError::HashMismatch)
    );
    // توقيع فاسد: رفض من وحدة releases نفسها.
    assert!(matches!(
        service.check_update_manifest(UPDATE_MANIFEST, b"00", Some(UPDATE_ARTIFACT), 1_700_000_000),
        Err(UpdateCheckError::Release(ReleaseError::BadSignature))
    ));
    // الحزمة الصحيحة: متحقق جاهز لتثبيت المضيف.
    assert!(matches!(
        service.check_update_manifest(
            UPDATE_MANIFEST,
            UPDATE_SIGNATURE_HEX,
            Some(UPDATE_ARTIFACT),
            1_700_000_000
        ),
        Ok(UpdateCheckOutcome::VerifiedReadyToInstall { .. })
    ));
    assert_eq!(service.confirm_update_installed().as_deref(), Some("2.0.0"));
    // نفس المانيفست بعد التثبيت: محدّث، لا إعادة تشغيل.
    assert_eq!(
        service.check_update_manifest(
            UPDATE_MANIFEST,
            UPDATE_SIGNATURE_HEX,
            Some(UPDATE_ARTIFACT),
            1_700_000_000
        ),
        Ok(UpdateCheckOutcome::UpToDate {
            current: "2.0.0".to_string()
        })
    );
    // مانيفست منتهٍ عند وقت الفحص: رفض مسمّى.
    let mut fresh = updater_service();
    assert!(matches!(
        fresh.check_update_manifest(
            UPDATE_MANIFEST,
            UPDATE_SIGNATURE_HEX,
            Some(UPDATE_ARTIFACT),
            2_000_000_001
        ),
        Err(UpdateCheckError::Expired { .. })
    ));
}

struct OwnDomains;
impl BraveDomains for OwnDomains {
    fn get_services_origin(&self, prefix: &str, _env: ServicesEnvironment) -> String {
        format!("https://{prefix}.onyx.example")
    }
}
struct BraveDomainsFixture;
impl BraveDomains for BraveDomainsFixture {
    fn get_services_origin(&self, prefix: &str, _env: ServicesEnvironment) -> String {
        format!("https://{prefix}.bravesoftware.com")
    }
}

#[test]
fn email_aliases_test_utils_only_in_tests_with_own_domain() {
    // أداة الاختبار تبني رابط GenerateAlias على نطاقنا
    // المزوّد في الاختبار، لا على وجهة Brave.
    let url = get_email_aliases_service_url(&OwnDomains);
    assert_eq!(url, "https://aliases.onyx.example/manage");
    assert!(!is_brave_destination(&url));
    // ولو بُني على نطاق Brave لصنّفته بوابتنا وجهة
    // Brave محجوبة؛ لا استعمال إنتاجيًا لهذا الرابط.
    let brave_url = get_email_aliases_service_url(&BraveDomainsFixture);
    assert!(is_brave_destination(&brave_url));
}

#[test]
fn events_ordered_and_import_rejects_unknown_and_sensitive() {
    let mut service = service();
    service.accept_ai_chat_disclaimer(10);
    service.set_tor_disabled(true);
    let events = service.drain_events();
    assert_eq!(events.len(), 2);
    assert!(events[0].sequence < events[1].sequence);
    assert!(service.events().is_empty());

    let mut imported = BTreeMap::new();
    imported.insert(
        AI_CHAT_STORAGE_ENABLED.to_string(),
        RemainingPrefValue::Bool(true),
    );
    imported.insert(
        AI_CHAT_PREMIUM_CREDENTIAL_CACHE.to_string(),
        RemainingPrefValue::String("secret".to_string()),
    );
    imported.insert("unknown.pref".to_string(), RemainingPrefValue::Bool(true));
    let rejected = service.import_prefs(imported);
    assert_eq!(rejected.len(), 2);
    assert!(service.ai_chat_status().storage_enabled);
}

#[test]
fn wave10c_custom_model_validated_and_tool_schema_built() {
    let mut service = service();
    // HTTPS عام وحجم صالح يقبل ويُحفظ ويُسجل حدثًا.
    let model = service
        .configure_ai_chat_custom_model("https", "models.example.com", Some(8000))
        .expect("valid custom model");
    assert_eq!(model.context_size, 8000);
    assert_eq!(service.ai_chat_custom_model(), Some(&model));
    assert!(service.events().iter().any(|event| matches!(
        event.kind,
        RemainingEventKind::AiChatCustomModelConfigured { context_size: 8000 }
    )));
    // سياق باطل يسبق رابطًا باطلًا كما ترتيب الأصل.
    assert_eq!(
        service.configure_ai_chat_custom_model("http", "models.example.com", Some(0)),
        Err(ProfileRemainingError::InvalidValue(
            "invalid custom model context size"
        ))
    );
    // HTTP عام مرفوض، وIP خاص مرفوض والعلم مطفأ.
    assert_eq!(
        service.configure_ai_chat_custom_model("http", "models.example.com", Some(8000)),
        Err(ProfileRemainingError::InvalidValue(
            "invalid custom model endpoint"
        ))
    );
    assert!(service
        .configure_ai_chat_custom_model("http", "192.168.0.1", Some(8000))
        .is_err());
    // وجهة Brave محجوبة حتى HTTPS.
    assert_eq!(
        service.configure_ai_chat_custom_model("https", "search.brave.com", Some(8000)),
        Err(ProfileRemainingError::InvalidValue(
            "brave destination is blocked"
        ))
    );
    // localhost HTTP مقبول دائمًا.
    assert!(service
        .configure_ai_chat_custom_model("http", "localhost", Some(8000))
        .is_ok());
    assert!(service.clear_ai_chat_custom_model());
    assert!(!service.clear_ai_chat_custom_model());

    // بعلم private IPs يقبل IP الخاص عبر HTTP.
    let mut private = ProfileRemaining::new(ProfileRemainingConfig {
        ai_chat_allow_private_ips: true,
        ..ProfileRemainingConfig::default()
    });
    assert!(private
        .configure_ai_chat_custom_model("http", "192.168.0.1", Some(8000))
        .is_ok());
    // سياسة مطفأة تمنع الضبط أصلًا.
    let mut policy_off = ProfileRemaining::new(ProfileRemainingConfig {
        ai_chat_enabled_by_policy: false,
        ..ProfileRemainingConfig::default()
    });
    assert_eq!(
        policy_off.configure_ai_chat_custom_model("https", "models.example.com", Some(8000)),
        Err(ProfileRemainingError::AiChatDisabledByPolicy)
    );

    // مخطط المدخلات ببناة الأدوات وكتل رسالة المستخدم.
    let schema = ProfileRemaining::ai_chat_custom_model_input_properties();
    assert_eq!(schema.len(), 4);
    assert!(schema.get("context_size").is_some());
    let blocks = ProfileRemaining::ai_chat_user_message_blocks("hello", None);
    assert_eq!(blocks.len(), 1);
    let blocks = ProfileRemaining::ai_chat_user_message_blocks(
        "hello",
        Some(UrlParts {
            is_valid: true,
            scheme: "https",
            host: "example.com",
            path: "/image.png",
            fragment: "",
        }),
    );
    assert_eq!(blocks.len(), 2);
}
