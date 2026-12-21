use super::*;

#[test]
fn gate_settings_defaults_match_original_function_and_parse_profile() {
    let defaults = GateSettings::default();
    assert!(!defaults.widevine_opted_in && defaults.ask_widevine_install);
    assert!(defaults.download_protection_enabled());
    assert_eq!(defaults.safe_browsing_mode, SafeBrowsingMode::Standard);
    assert_eq!(
        defaults.wallet_default_provider,
        WalletDefaultProvider::OnyxWallet
    );
    assert_eq!(defaults.pdf_open_behavior, PdfOpenBehavior::OpenInBrowser);
    assert!(defaults.wallet_provider_enabled);
    assert!(defaults.component_updates_enabled && defaults.psst_enabled);

    let parsed = GateSettings::parse_profile(
        "brave.widevine_opted_in=true\n\
         onyx.gates.wallet_provider=false\n\
         onyx.gates.pdf_open_behavior=banana\n\
         onyx.gates.safe_browsing=enhanced\n\
         onyx.gates.wallet_default_provider=extension\n\
         unknown.key=false\n",
    );
    assert!(parsed.widevine_opted_in);
    assert!(!parsed.wallet_provider_enabled);
    // قيمة فاسدة تبقى على افتراضي الأصل (فتح) لا تنقلب صامتًا.
    assert_eq!(parsed.pdf_open_behavior, PdfOpenBehavior::OpenInBrowser);
    assert_eq!(parsed.safe_browsing_mode, SafeBrowsingMode::Enhanced);
    assert_eq!(
        parsed.wallet_default_provider,
        WalletDefaultProvider::Extension
    );

    // مطفأ بالإعداد: لا خطة محفظة ولا رسم ولا جلب.
    assert!(parsed
        .wallet_plan(
            "https://dapp.example",
            "0x1",
            "123e4567-e89b-12d3-a456-426614174000"
        )
        .is_none());
    let off = GateSettings {
        pdf_open_behavior: PdfOpenBehavior::Download,
        component_updates_enabled: false,
        ..GateSettings::default()
    };
    match off.rasterize_pdf(b"junk", 0, 72, Path::new("/tmp")) {
        PdfRasterOutcome::Rejected { reason, gate } => {
            assert_eq!(reason, "pdf-download-by-setting");
            assert_eq!(gate, CapabilityGate::BlockedByDecision);
        }
        other => panic!("expected setting rejection, got {other:?}"),
    }
    let out = off.fetch_update(
        UpdateKind::Component,
        Some("https://updates.onyx.example/m.json"),
        None,
        Path::new("/tmp"),
        1_000,
    );
    match out {
        UpdateOutcome::Rejected { reason, .. } => {
            assert_eq!(reason, "update-disabled-by-setting")
        }
        other => panic!("expected setting rejection, got {other:?}"),
    }
}
#[test]
fn pdf_rendered_defect_reports_both_external_engine_limits() {
    // وحدة Sol بمراجعة Muse: العيبان معًا، بلا ادعاء عزل.
    let defects: Vec<&str> = PDF_RENDERED_DEFECT.split('+').collect();
    assert_eq!(
        defects,
        vec![
            "defect-bundled-pdf-engine-missing",
            "defect-external-system-pdf-renderer",
        ]
    );
    assert!(defects.iter().all(|d| d.starts_with("defect-")));
}

// اختبارات عدائية كتبها DeepSeek TokenRouter مفتاح أول deepseek/deepseek-v4.1-flash-1214-free، تحقق Muse حرفيًا
// وشغّلها قبل الدمج (docs/DEEPSEEK-ONYX-RUST-AR.md).
#[test]
fn ds_r1_parse_version_and_compare_boundaries() {
    assert_eq!(parse_version(" 1.2.3 "), Some(vec![1, 2, 3]));
    assert_eq!(parse_version(""), None);
    assert_eq!(parse_version("   "), None);
    assert_eq!(parse_version("1..2"), None);
    assert_eq!(parse_version("1."), None);
    assert_eq!(parse_version(".1"), None);
    assert_eq!(parse_version("1.2.a"), None);

    assert_eq!(parse_version("01.002"), Some(vec![1, 2]));
    assert_eq!(parse_version("9999999999"), Some(vec![9_999_999_999]));
    assert_eq!(parse_version("99999999999"), None);

    let exactly_65 = "1234567890.".repeat(5) + "1234567890";
    assert_eq!(exactly_65.len(), 65);
    assert_eq!(parse_version(&exactly_65), None);

    assert_eq!(version_cmp("1.0", "1"), Some(std::cmp::Ordering::Equal));
    assert_eq!(
        version_cmp("1.2", "1.2.0.0"),
        Some(std::cmp::Ordering::Equal)
    );
    assert_eq!(version_cmp("1", "1.0.1"), Some(std::cmp::Ordering::Less));
    assert_eq!(
        version_cmp("1.10", "1.2"),
        Some(std::cmp::Ordering::Greater)
    );
    assert_eq!(version_cmp("01.02", "1.2"), Some(std::cmp::Ordering::Equal));
    assert_eq!(version_cmp("1.2", "bad"), None);
}

#[test]
fn ds_r1_normalize_host_and_host_of_url_boundaries() {
    assert_eq!(
        normalize_host(" Example.COM. "),
        Some("example.com".to_string())
    );
    assert_eq!(normalize_host("example..com"), None);
    assert_eq!(normalize_host(".example.com"), None);
    assert_eq!(normalize_host("example.com:443"), None);
    assert_eq!(normalize_host("user@example.com"), None);
    assert_eq!(normalize_host("exa_mple.com"), None);
    assert_eq!(normalize_host(""), None);

    // 253 صالحًا بمقاطع ≤63؛ مقطع واحد 253 مرفوض
    // (حد مقطع DNS، مراجعة TEAM10/Sol على ds_r1).
    let h253 = format!(
        "{}.{}.{}.{}",
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61)
    );
    assert_eq!(h253.len(), 253);
    assert_eq!(normalize_host(&h253), Some(h253.clone()));
    assert_eq!(normalize_host(&"a".repeat(253)), None);
    assert_eq!(normalize_host(&format!("{h253}x")), None);

    assert_eq!(
        host_of_url("HTTPS://Example.COM.:443/path?q#frag"),
        Some("example.com".to_string())
    );
    assert_eq!(
        host_of_url("https://user:pass@host.example:8443/p"),
        Some("host.example".to_string())
    );
    assert_eq!(
        host_of_url("https://evil.com@brave.com/path"),
        Some("brave.com".to_string())
    );
    assert_eq!(
        host_of_url("https://example.com?x=1"),
        Some("example.com".to_string())
    );
    assert_eq!(
        host_of_url("https://example.com#frag"),
        Some("example.com".to_string())
    );
    assert_eq!(host_of_url("https:///path"), None);
    assert_eq!(host_of_url("no-scheme.example"), None);
}

#[test]
fn ds_r1_secure_origin_and_update_endpoint_boundaries() {
    assert!(secure_origin("https://example.com"));
    assert!(secure_origin("https://example.com/"));
    // أصل صارم بعد مراجعة TEAM10: مسار ليس أصلًا.
    assert!(!secure_origin("https://example.com/path"));
    assert!(secure_origin("https://EXAMPLE.com."));
    assert!(!secure_origin("https://"));
    assert!(!secure_origin("http://example.com"));
    assert!(!secure_origin("ftp://example.com"));
    assert!(!secure_origin("http://localhost.evil.com"));
    assert!(secure_origin("http://localhost"));
    assert!(secure_origin("http://LOCALHOST.:8080"));
    assert!(!secure_origin("http://127.0.0.1.:3000/path"));
    assert!(secure_origin("http://127.0.0.1:3000"));
    assert!(secure_origin("http://[::1]:8080"));
    assert!(!secure_origin("http://localhost@evil.com"));

    // بند 40 محلي فقط: أي خارجي مرفوض ولو صالح الشكل
    // وليس Brave؛ loopback وحده يمرّ.
    for external in [
        "https://example.com/update",
        "https://notbrave.com",
        "https://brave.com.evil.com",
        "https://evil.com/path@brave.com",
    ] {
        assert_eq!(
            validate_update_endpoint(external),
            Err("update-endpoint-external-disabled-local-only"),
            "{external}"
        );
    }
    assert_eq!(validate_update_endpoint("https://localhost/update"), Ok(()));
    assert_eq!(
        validate_update_endpoint("https://brave.com"),
        Err("update-endpoint-forbidden-destination")
    );
    assert_eq!(
        validate_update_endpoint("https://sub.brave.com"),
        Err("update-endpoint-forbidden-destination")
    );
    assert_eq!(
        validate_update_endpoint("https://BRAVE.COM."),
        Err("update-endpoint-forbidden-destination")
    );
    assert_eq!(
        validate_update_endpoint("https://brave.com:443"),
        Err("update-endpoint-forbidden-destination")
    );
    assert_eq!(
        validate_update_endpoint("https://user@example.com"),
        Err("update-endpoint-invalid")
    );
    assert_eq!(
        validate_update_endpoint("https://example.com#frag"),
        Err("update-endpoint-invalid")
    );

    let too_long = format!("https://example.com/{}", "a".repeat(2048));
    assert_eq!(
        validate_update_endpoint(&too_long),
        Err("update-endpoint-invalid")
    );

    assert_eq!(validate_update_endpoint("http://localhost"), Ok(()));
    assert_eq!(
        validate_update_endpoint("http://LOCALHOST.:8080/update"),
        Ok(())
    );
    assert_eq!(validate_update_endpoint("http://127.0.0.1:8080"), Ok(()));
    assert_eq!(
        validate_update_endpoint("http://example.com"),
        Err("update-endpoint-not-secure")
    );
    assert_eq!(
        validate_update_endpoint("http://localhost.evil.com"),
        Err("update-endpoint-not-secure")
    );
    assert_eq!(
        validate_update_endpoint("ftp://example.com"),
        Err("update-endpoint-not-secure")
    );
}
#[test]
fn team10_review_gates_holes_closed() {
    // منفذ تحديث فاسد و% مضيف وsecure_origin وIPv6:
    // ثغرات DeepSeek/Sol المؤكدة في مراجعة TEAM10.
    for bad in [
        "https://example.com:notaport/update",
        "https://example.com:0/update",
        "https://example.com:65536/update",
        "https://brave.com%2eevil.com/update",
        "https://example.com%2e/update",
        "https://exam ple.com/update",
    ] {
        assert!(validate_update_endpoint(bad).is_err(), "{bad}");
    }
    assert_eq!(validate_update_endpoint("http://[::1]:8080/m.json"), Ok(()));
    assert_eq!(
        validate_update_endpoint("HTTPS://updates.onyx.example/m.json"),
        Err("update-endpoint-external-disabled-local-only")
    );
    assert_eq!(validate_update_endpoint("HTTPS://localhost/m.json"), Ok(()));
    assert_eq!(normalize_host("brave.com%2eevil.com"), None);
    assert_eq!(normalize_host("example.com.."), None);
    assert_eq!(normalize_host("-bad.example"), None);
    assert_eq!(normalize_host("bad-.example"), None);
    assert_eq!(normalize_host("999.1.1.1"), None);
    assert_eq!(
        host_of_url("https://[2001:db8::1]:8443/p"),
        Some("2001:db8::1".to_string())
    );
    assert_eq!(host_of_url("https://example.com:notaport/p"), None);
    for bad in [
        "https://user@example.com",
        "https://example.com:notaport",
        "https://example.com/path",
        "https://example.com?q=1",
        "https://example.com#frag",
        "http://[::2]",
    ] {
        assert!(!secure_origin(bad), "{bad}");
    }
    assert!(secure_origin("HTTPS://EXAMPLE.com:8443"));
    // عيب CDM يحمل مصدر البصمة غير الموثوق صراحة.
    assert!(CDM_PRESENT_DEFECT.contains("defect-cdm-fingerprint-source-untrusted"));
}

#[test]
fn sol_wallet_method_classification_boundaries() {
    // وحدة Sol بمراجعة Muse وتقوية تأكيداتها لأسباب دقيقة.
    for (m, want) in [
        ("eth_chainId", WalletMethodClass::ReadOnly),
        ("eth_call", WalletMethodClass::ReadOnly),
        ("eth_accounts", WalletMethodClass::NeedsApproval),
        ("personal_sign", WalletMethodClass::NeedsApproval),
        ("eth_signTypedData_v4", WalletMethodClass::NeedsApproval),
        ("eth_sign", WalletMethodClass::Forbidden),
        ("ETH_SIGN", WalletMethodClass::Unknown),
        (" eth_chainId ", WalletMethodClass::Unknown),
        ("", WalletMethodClass::Unknown),
    ] {
        assert_eq!(classify_wallet_method(m), want, "{m}");
    }
    let v = validate_wallet_request("http://localhost:8545", "eth_chainId", None);
    assert_eq!(v.reason, "wallet-read-only-pending-host");
    let v = validate_wallet_request("http://example.com", "eth_sign", Some("{"));
    assert_eq!(v.reason, "wallet-origin-not-secure");
    let v = validate_wallet_request("https://example.com", "eth_sign", None);
    assert_eq!(v.reason, "wallet-method-forbidden");
    let v = validate_wallet_request("https://example.com", "ETH_SIGN", None);
    assert_eq!(v.reason, "wallet-method-unknown");
    for bad in ["{", "7", "\"text\""] {
        let v = validate_wallet_request("https://example.com", "eth_call", Some(bad));
        assert_eq!(v.reason, "wallet-params-invalid", "{bad}");
    }
    for ok in ["[]", "{}", "null"] {
        let v = validate_wallet_request("https://example.com", "eth_call", Some(ok));
        assert_eq!(v.reason, "wallet-read-only-pending-host", "{ok}");
    }
    let big = format!("[\"{}\"]", "x".repeat(70_000));
    let v = validate_wallet_request("https://example.com", "eth_call", Some(&big));
    assert_eq!(v.reason, "wallet-params-oversize");
}
