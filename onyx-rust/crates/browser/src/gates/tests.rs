use super::*;
use crate::link_bridges::ThreatAction;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("onyx-team10-gates-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn version_compare_is_numeric_not_lexical() {
    assert_eq!(
        version_cmp("4.10.1", "4.9.9"),
        Some(std::cmp::Ordering::Greater)
    );
    assert_eq!(version_cmp("1.0", "1.0.0"), Some(std::cmp::Ordering::Equal));
    assert_eq!(version_cmp("1.x", "1.0"), None);
    assert_eq!(version_cmp("", "1"), None);
}

fn write_cdm(profile: &Path, version: &str, lib_bytes: &[u8]) {
    let dir = profile.join("WidevineCdm").join(version);
    let lib_dir = dir.join("_platform_specific").join("linux_x64");
    std::fs::create_dir_all(&lib_dir).unwrap();
    std::fs::write(
        dir.join("manifest.json"),
        format!("{{\"name\":\"Widevine Content Decryption Module\",\"version\":\"{version}\"}}"),
    )
    .unwrap();
    std::fs::write(lib_dir.join("libwidevinecdm.so"), lib_bytes).unwrap();
}

#[test]
fn cdm_probe_absent_present_and_invalid() {
    let profile = temp_dir("cdm");
    // غائب: بوابة خدمة/ترخيص صريحة لا قدرة.
    let probe = probe_cdm(&profile, CdmPlatform::LinuxX64);
    assert_eq!(probe.gate(), CapabilityGate::NeedsOwnService);
    assert!(!probe.gate().capability_present());

    // موجود سليم البنية: بصمة وحجم، وتسجيل عند المضيف.
    let mut lib = vec![0u8; 8192];
    lib[..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
    write_cdm(&profile, "4.10.2830.0", &lib);
    write_cdm(&profile, "4.9.0.0", &lib);
    match probe_cdm(&profile, CdmPlatform::LinuxX64) {
        CdmProbe::PresentUnverified {
            version,
            lib_size,
            lib_sha256,
            gate,
            ..
        } => {
            assert_eq!(version, "4.10.2830.0");
            assert_eq!(lib_size, 8192);
            assert_eq!(lib_sha256, sha256_hex(&lib));
            assert_eq!(gate, CapabilityGate::PendingHost);
        }
        other => panic!("expected present, got {other:?}"),
    }

    // سحر فاسد في الأعلى إصدارًا: رفض بسبب ثابت.
    write_cdm(&profile, "5.0.0.0", &vec![b'X'; 8192]);
    match probe_cdm(&profile, CdmPlatform::LinuxX64) {
        CdmProbe::Invalid { reason, gate } => {
            assert_eq!(reason, "cdm-library-magic-mismatch");
            assert_eq!(gate, CapabilityGate::NeedsOwnService);
        }
        other => panic!("expected invalid, got {other:?}"),
    }
    assert_eq!(
        key_system_gate("com.widevine.alpha"),
        CapabilityGate::NeedsOwnService
    );
    assert_eq!(
        key_system_gate("com.microsoft.playready"),
        CapabilityGate::BlockedByDecision
    );
    let _ = std::fs::remove_dir_all(&profile);
}

#[cfg(unix)]
#[test]
fn cdm_probe_rejects_library_symlink_escaping_profile() {
    let profile = temp_dir("cdm-link");
    let outside = temp_dir("cdm-outside");
    let mut lib = vec![0u8; 8192];
    lib[..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
    std::fs::write(outside.join("libwidevinecdm.so"), &lib).unwrap();
    write_cdm(&profile, "4.10.0.0", &lib);
    let lib_path =
        profile.join("WidevineCdm/4.10.0.0/_platform_specific/linux_x64/libwidevinecdm.so");
    std::fs::remove_file(&lib_path).unwrap();
    std::os::unix::fs::symlink(outside.join("libwidevinecdm.so"), &lib_path).unwrap();
    match probe_cdm(&profile, CdmPlatform::LinuxX64) {
        CdmProbe::Invalid { reason, .. } => {
            assert_eq!(reason, "cdm-library-escapes-profile")
        }
        other => panic!("expected escape rejection, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&profile);
    let _ = std::fs::remove_dir_all(&outside);
}

fn threat_list(expires: i64) -> LocalThreatList {
    let bad = sha256_hex(b"bad-bytes");
    let good = sha256_hex(b"good-bytes");
    LocalThreatList::parse(&format!(
        "# onyx-threat-list v1\nversion: 3\nexpires: {expires}\n\
         sha256:{bad}\nhost:evil.example\nallow-sha256:{good}\n"
    ))
    .unwrap()
}

#[test]
fn threat_list_parse_is_strict() {
    assert!(LocalThreatList::parse("version: 1\n").is_err());
    assert!(LocalThreatList::parse("version: 1\nexpires: 9\nunknown: x\n").is_err());
    assert!(LocalThreatList::parse("version: 1\nexpires: 9\nsha256:xyz\n").is_err());
    let hash = sha256_hex(b"x");
    assert!(LocalThreatList::parse(&format!(
        "version: 1\nexpires: 9\nsha256:{hash}\nallow-sha256:{hash}\n"
    ))
    .is_err());
}

#[test]
fn local_threat_blocks_lists_and_masquerades_never_invents_safe() {
    let list = threat_list(2_000);
    // بصمة مدرجة ومضيف مدرج (بحد نقطة) يحجبان.
    let v = assess_local_threat(
        "https://cdn.test/f.bin",
        "f.bin",
        Some(b"bad-bytes"),
        Some(&list),
        1_000,
    );
    assert_eq!(v.action, LocalThreatAction::Block);
    let v = assess_local_threat("https://sub.evil.example/f", "f", None, Some(&list), 1_000);
    assert_eq!(v.action, LocalThreatAction::Block);
    // مضيف مشابه بلا حد نقطة لا يُحجب بالقائمة.
    let v = assess_local_threat(
        "https://notevil.example/f",
        "f",
        Some(b"plain"),
        Some(&list),
        1_000,
    );
    assert_eq!(v.action, LocalThreatAction::NoLocalSignal);
    // تمويه تنفيذي كمستند وامتداد مزدوج: حجب بلا قائمة.
    let v = assess_local_threat(
        "https://a.test/invoice.pdf",
        "invoice.pdf",
        Some(b"MZ...."),
        None,
        1_000,
    );
    assert_eq!(v.action, LocalThreatAction::Block);
    assert!(v
        .reasons
        .contains(&ThreatReason::ExecutableMasqueradingAsDocument));
    let v = assess_local_threat(
        "https://a.test/invoice.pdf.exe",
        "invoice.pdf.exe",
        Some(b"MZ...."),
        None,
        1_000,
    );
    assert_eq!(v.action, LocalThreatAction::Block);
    // مثبت تنفيذي صريح: مجهول تحذيري لا حجب قاطع.
    let v = assess_local_threat(
        "https://a.test/setup.exe",
        "setup.exe",
        Some(b"MZ...."),
        Some(&list),
        1_000,
    );
    assert_eq!(v.action, LocalThreatAction::UnknownNeverSafe);
    // سماح ببصمة مسموحة وقائمة طازجة فقط؛ قديمة = مجهول.
    let v = assess_local_threat(
        "https://a.test/tool.bin",
        "tool.bin",
        Some(b"good-bytes"),
        Some(&list),
        1_000,
    );
    assert_eq!(v.action, LocalThreatAction::Allowlisted);
    let v = assess_local_threat(
        "https://a.test/tool.bin",
        "tool.bin",
        Some(b"good-bytes"),
        Some(&list),
        3_000,
    );
    assert_eq!(v.action, LocalThreatAction::UnknownNeverSafe);
    // بلا قائمة وبلا إشارة: مجهول لا آمن أبدًا.
    let v = assess_local_threat("https://a.test/f.txt", "f.txt", Some(b"hi"), None, 1_000);
    assert_eq!(v.action, LocalThreatAction::UnknownNeverSafe);
}

#[test]
fn threat_merge_block_wins_allow_needs_remote() {
    use LocalThreatAction as L;
    assert_eq!(
        merge_threat_actions(L::Block, ThreatAction::Allow),
        ThreatAction::Block
    );
    assert_eq!(
        merge_threat_actions(L::NoLocalSignal, ThreatAction::Allow),
        ThreatAction::Allow
    );
    assert_eq!(
        merge_threat_actions(L::Allowlisted, ThreatAction::UnknownNeverSafe),
        ThreatAction::UnknownNeverSafe
    );
    assert_eq!(
        merge_threat_actions(L::UnknownNeverSafe, ThreatAction::Allow),
        ThreatAction::UnknownNeverSafe
    );
}

#[test]
fn wallet_plan_script_and_request_validation() {
    let plan = wallet_provider_plan(
        "https://dapp.example",
        "0x1",
        "123e4567-e89b-12d3-a456-426614174000",
    )
    .unwrap();
    assert_eq!(plan.gate, CapabilityGate::PendingHost);
    for needle in [
        "window.ethereum",
        "__onyxProviderSkipped",
        "ONYX_WALLET_REQUEST",
        "eip6963:announceProvider",
        "ONYX RUST Wallet",
        "selectedAddress:null",
        "__onyxWalletResolve",
    ] {
        assert!(plan.injection_js.contains(needle), "missing {needle}");
    }
    // أيقونة 6963 بلا اقتباس مفرد يكسر سلسلة JS
    // (عيب أثبته الاختبار الحي TEAM11).
    assert!(!WALLET_ICON_DATA_URI.contains('\''));
    assert!(plan.injection_js.contains(WALLET_ICON_DATA_URI));
    // params لا تدخل سطر console: السطر معرّف وطريقة فقط.
    assert!(!plan.injection_js.contains("args.params);}}catch"));
    // أصل غير آمن/سلسلة فاسدة/uuid فاسد: لا خطة.
    assert!(wallet_provider_plan(
        "http://dapp.example",
        "0x1",
        "123e4567-e89b-12d3-a456-426614174000"
    )
    .is_none());
    assert!(wallet_provider_plan(
        "https://dapp.example",
        "1",
        "123e4567-e89b-12d3-a456-426614174000"
    )
    .is_none());
    assert!(wallet_provider_plan("https://dapp.example", "0x1", "nope").is_none());
    assert!(wallet_provider_plan(
        "http://localhost:8545",
        "0xaa36a7",
        "123e4567-e89b-12d3-a456-426614174000"
    )
    .is_some());

    assert_eq!(
        classify_wallet_method("eth_chainId"),
        WalletMethodClass::ReadOnly
    );
    assert_eq!(
        classify_wallet_method("eth_requestAccounts"),
        WalletMethodClass::NeedsApproval
    );
    assert_eq!(
        classify_wallet_method("eth_sign"),
        WalletMethodClass::Forbidden
    );
    let v = validate_wallet_request("https://dapp.example", "eth_sign", Some("[]"));
    assert_eq!(v.gate, CapabilityGate::BlockedByDecision);
    let v = validate_wallet_request("https://dapp.example", "eth_evil", Some("[]"));
    assert_eq!(v.reason, "wallet-method-unknown");
    let v = validate_wallet_request(
        "https://dapp.example",
        "personal_sign",
        Some("[\"0x00\",\"0xabc\"]"),
    );
    assert_eq!(v.class, WalletMethodClass::NeedsApproval);
    assert_eq!(v.gate, CapabilityGate::PendingHost);
    let v = validate_wallet_request("https://dapp.example", "eth_call", Some("\"scalar\""));
    assert_eq!(v.reason, "wallet-params-invalid");

    // رد المضيف: JSON مُتحقق ومُهرب من كسر script.
    let js = wallet_response_js(7, "{\"x\":\"</script>\"}").unwrap();
    assert!(js.contains("<\\/script>"), "{js}");
    assert!(wallet_response_js(7, "not json").is_none());
    let err = wallet_error_js(7, 4001, "user rejected");
    assert!(err.contains("4001") && err.contains("__onyxError"));
}

fn minimal_pdf() -> Vec<u8> {
    // PDF صفحة واحدة بمستطيل أسود، xref تقريبي
    // يقبله poppler بإعادة البناء.
    let content = "0 0 0 rg 10 10 80 80 re f\n";
    format!(
        "%PDF-1.4\n\
         1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
         2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
         3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]/Contents 4 0 R>>endobj\n\
         4 0 obj<</Length {}>>stream\n{content}endstream endobj\n\
         trailer<</Root 1 0 R>>\n%%EOF\n",
        content.len()
    )
    .into_bytes()
}

#[test]
fn pdf_inspect_and_raster_gate_or_real_render() {
    let pdf = minimal_pdf();
    let info = inspect_pdf(&pdf).unwrap();
    assert_eq!(info.version, "1.4");
    assert_eq!(info.page_count_estimate, 1);
    assert_eq!(info.media_box_points, Some((100.0, 100.0)));
    assert!(!info.encrypted);
    assert!(inspect_pdf(b"not a pdf at all, long enough to pass size").is_none());
    assert!(inspect_pdf(&pdf[..pdf.len() - 10]).is_none());

    let dir = temp_dir("pdf");
    match rasterize_pdf_page(&pdf, 0, 72, &dir) {
        PdfRasterOutcome::Rendered {
            width,
            height,
            rgb,
            renderer,
            gate,
        } => {
            // رسم حقيقي معزول فقط (مراجعة TEAM10).
            assert_eq!(renderer, "system-poppler-pdftoppm-bwrap-sandboxed");
            assert_eq!((width, height), (100, 100));
            assert_eq!(rgb.len(), 100 * 100 * 3);
            assert_eq!(gate, CapabilityGate::ReadyLocal);
            // المستطيل الأسود في المنتصف أغمق من الخلفية.
            let center = (50 * 100 + 50) * 3;
            assert!(rgb[center] < 64, "center pixel {}", rgb[center]);
        }
        PdfRasterOutcome::RendererUnavailable { gate } => {
            // جهاز بلا محرّك: بوابة صريحة مقبولة لا فشل مخفي.
            assert_eq!(gate, CapabilityGate::UnavailableLocal);
        }
        other => panic!("unexpected raster outcome {other:?}"),
    }
    // حدود ومدخل فاسد رفض ثابت بلا محرّك أصلًا.
    assert_eq!(
        rasterize_pdf_page(&pdf, 0, 10, &dir).gate(),
        CapabilityGate::BlockedByDecision
    );
    assert_eq!(
        rasterize_pdf_page(b"junk junk junk junk junk junk junk", 0, 72, &dir).gate(),
        CapabilityGate::BlockedByDecision
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ppm_parser_validates_dimensions_and_length() {
    let mut ppm = b"P6\n# comment\n2 1\n255\n".to_vec();
    ppm.extend_from_slice(&[255, 0, 0, 0, 255, 0]);
    assert_eq!(parse_ppm_p6(&ppm).unwrap().0, 2);
    ppm.pop();
    assert!(parse_ppm_p6(&ppm).is_none());
    assert!(parse_ppm_p6(b"P3\n1 1\n255\n0 0 0").is_none());
}
