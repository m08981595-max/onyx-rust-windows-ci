use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("onyx-team10-upd-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// كتابة مرآة محلية: مانيفست + حمولة ببصمة صحيحة.
fn write_mirror(
    root: &Path,
    kind: UpdateKind,
    version: &str,
    payload: &[u8],
    component_name: Option<&str>,
) -> String {
    let manifest = serde_json::json!({
        "kind": kind.label(),
        "version": version,
        "issued_unix": 1_000,
        "expires_unix": 9_999_999,
        "payload_path": "payload.bin",
        "payload_sha256": sha256_hex(payload),
        "payload_size": payload.len(),
        "component_name": component_name,
    });
    std::fs::write(root.join("manifest.json"), manifest.to_string()).unwrap();
    std::fs::write(root.join("payload.bin"), payload).unwrap();
    "http://127.0.0.1:9/manifest.json".to_string()
}

#[test]
fn endpoint_validation_rejects_brave_google_and_plain_http() {
    assert!(validate_update_endpoint("https://localhost/m.json").is_ok());
    // بند 40: وجهة خارجية مرفوضة ولو https صالحة الشكل.
    assert_eq!(
        validate_update_endpoint("https://updates.onyx.example/m.json"),
        Err("update-endpoint-external-disabled-local-only")
    );
    assert!(validate_update_endpoint("http://127.0.0.1:8080/m.json").is_ok());
    for bad in [
        "https://updates.brave.com/m.json",
        "https://brave.com/m.json",
        "https://clients2.google.com/m.json",
        "https://storage.googleapis.com/m.json",
        "http://updates.onyx.example/m.json",
        "https://user@updates.onyx.example/m.json",
        "https://updates.onyx.example/m.json#frag",
        "ftp://updates.onyx.example/m.json",
    ] {
        assert!(validate_update_endpoint(bad).is_err(), "{bad}");
    }
}

#[test]
fn no_endpoint_or_transport_is_explicit_own_service_gate() {
    let profile = temp_dir("gate");
    let out = fetch_and_install_update(UpdateKind::PsstComponent, None, None, &profile, 2_000);
    assert_eq!(out.gate(), CapabilityGate::NeedsOwnService);
    assert!(!out.gate().capability_present());
    let _ = std::fs::remove_dir_all(&profile);
}

#[test]
fn blocklist_fetch_install_up_to_date_and_downgrade_rejected() {
    let mirror = temp_dir("mirror-list");
    let profile = temp_dir("profile-list");
    let id_a = "a".repeat(32);
    let id_b = "b".repeat(32);
    // مكرر وتعليق: التثبيت ينقّي ويرتّب.
    let payload = format!("# list\n{id_b}\n{id_a}\n{id_b}\n").into_bytes();
    let endpoint = write_mirror(
        &mirror,
        UpdateKind::ExtensionBlocklist,
        "2.0.0",
        &payload,
        None,
    );
    let mut transport = LocalDirTransport {
        root: mirror.clone(),
    };
    let out = fetch_and_install_update(
        UpdateKind::ExtensionBlocklist,
        Some(&endpoint),
        Some(&mut transport),
        &profile,
        2_000,
    );
    match out {
        UpdateOutcome::Installed { version, gate, .. } => {
            assert_eq!(version, "2.0.0");
            assert_eq!(gate, CapabilityGate::ReadyLocal);
        }
        other => panic!("expected installed, got {other:?}"),
    }
    let installed = std::fs::read_to_string(profile.join("extension-blocklist.txt")).unwrap();
    assert_eq!(installed, format!("{id_a}\n{id_b}\n"));

    // نفسه ثانية: محدّث بلا كتابة.
    let out = fetch_and_install_update(
        UpdateKind::ExtensionBlocklist,
        Some(&endpoint),
        Some(&mut transport),
        &profile,
        2_000,
    );
    assert!(matches!(out, UpdateOutcome::UpToDate { .. }), "{out:?}");

    // رجوع إصدار: رفض والمثبت لم يُلمس.
    let endpoint = write_mirror(
        &mirror,
        UpdateKind::ExtensionBlocklist,
        "1.0.0",
        format!("{id_a}\n").as_bytes(),
        None,
    );
    let out = fetch_and_install_update(
        UpdateKind::ExtensionBlocklist,
        Some(&endpoint),
        Some(&mut transport),
        &profile,
        2_000,
    );
    match out {
        UpdateOutcome::Rejected { reason, .. } => {
            assert_eq!(reason, "update-downgrade-rejected")
        }
        other => panic!("expected downgrade rejection, got {other:?}"),
    }
    assert_eq!(
        std::fs::read_to_string(profile.join("extension-blocklist.txt")).unwrap(),
        installed
    );
    let _ = std::fs::remove_dir_all(&mirror);
    let _ = std::fs::remove_dir_all(&profile);
}

#[test]
fn psst_and_component_install_and_hash_mismatch_keeps_old() {
    let mirror = temp_dir("mirror-psst");
    let profile = temp_dir("profile-psst");
    let bundle = serde_json::json!({
        "rules": {"example.com": {"version": 1}},
        "scripts": {"deny-notifications": "void 0;"}
    })
    .to_string()
    .into_bytes();
    let endpoint = write_mirror(&mirror, UpdateKind::PsstComponent, "1.2.0", &bundle, None);
    let mut transport = LocalDirTransport {
        root: mirror.clone(),
    };
    let out = fetch_and_install_update(
        UpdateKind::PsstComponent,
        Some(&endpoint),
        Some(&mut transport),
        &profile,
        2_000,
    );
    assert!(matches!(out, UpdateOutcome::Installed { .. }), "{out:?}");
    assert!(profile.join("psst-rules.json").is_file());
    assert_eq!(
        std::fs::read_to_string(profile.join("psst-component/scripts/deny-notifications/user.js"))
            .unwrap(),
        "void 0;"
    );

    // حمولة مبدّلة بعد المانيفست: بصمة ترفض والقديم باقٍ.
    let endpoint = write_mirror(&mirror, UpdateKind::PsstComponent, "1.3.0", &bundle, None);
    std::fs::write(mirror.join("payload.bin"), b"tampered").unwrap();
    let out = fetch_and_install_update(
        UpdateKind::PsstComponent,
        Some(&endpoint),
        Some(&mut transport),
        &profile,
        2_000,
    );
    match out {
        UpdateOutcome::Rejected { reason, .. } => {
            assert!(
                reason == "update-payload-size-mismatch"
                    || reason == "update-payload-sha256-mismatch",
                "{reason}"
            )
        }
        other => panic!("expected hash rejection, got {other:?}"),
    }
    assert!(profile
        .join("psst-component/scripts/deny-notifications/user.js")
        .is_file());

    // مكوّن عام: حمولة معتمة + مانيفست جانبي، بلا تنفيذ.
    let endpoint = write_mirror(
        &mirror,
        UpdateKind::Component,
        "3.0.0",
        b"component-bytes",
        Some("spellcheck-dict"),
    );
    let out = fetch_and_install_update(
        UpdateKind::Component,
        Some(&endpoint),
        Some(&mut transport),
        &profile,
        2_000,
    );
    assert!(matches!(out, UpdateOutcome::Installed { .. }), "{out:?}");
    assert_eq!(
        std::fs::read(profile.join("components/spellcheck-dict/payload.bin")).unwrap(),
        b"component-bytes"
    );
    let _ = std::fs::remove_dir_all(&mirror);
    let _ = std::fs::remove_dir_all(&profile);
}

#[test]
fn manifest_rejects_traversal_expired_and_kind_mismatch() {
    let payload = b"x".repeat(10);
    let base = serde_json::json!({
        "kind": "psst-component", "version": "1.0.0",
        "issued_unix": 1_000, "expires_unix": 9_999_999,
        "payload_path": "../escape.bin",
        "payload_sha256": sha256_hex(&payload), "payload_size": payload.len(),
    });
    assert_eq!(
        UpdateManifest::parse(&base.to_string(), UpdateKind::PsstComponent),
        Err("update-manifest-payload-path-invalid")
    );
    assert_eq!(
        UpdateManifest::parse(&base.to_string(), UpdateKind::Component),
        Err("update-manifest-kind-mismatch")
    );

    // منتهي الصلاحية عند الجلب: رفض قبل الحمولة.
    let mirror = temp_dir("mirror-expired");
    let profile = temp_dir("profile-expired");
    let endpoint = write_mirror(
        &mirror,
        UpdateKind::ExtensionBlocklist,
        "1.0.0",
        format!("{}\n", "a".repeat(32)).as_bytes(),
        None,
    );
    let mut transport = LocalDirTransport {
        root: mirror.clone(),
    };
    let out = fetch_and_install_update(
        UpdateKind::ExtensionBlocklist,
        Some(&endpoint),
        Some(&mut transport),
        &profile,
        99_999_999,
    );
    match out {
        UpdateOutcome::Rejected { reason, .. } => {
            assert_eq!(reason, "update-manifest-expired")
        }
        other => panic!("expected expired rejection, got {other:?}"),
    }
    assert!(!profile.join("extension-blocklist.txt").exists());
    let _ = std::fs::remove_dir_all(&mirror);
    let _ = std::fs::remove_dir_all(&profile);
}

#[test]
fn gate_report_counts_only_ready_local_as_present() {
    let profile = temp_dir("report");
    let cdm = probe_cdm(&profile, CdmPlatform::LinuxX64);
    let threat = assess_local_threat("https://a.test/f.txt", "f.txt", Some(b"hi"), None, 1_000);
    let wallet = wallet_provider_plan(
        "https://dapp.example",
        "0x1",
        "123e4567-e89b-12d3-a456-426614174000",
    );
    let pdf = PdfRasterOutcome::RendererUnavailable {
        gate: CapabilityGate::UnavailableLocal,
    };
    let lists =
        fetch_and_install_update(UpdateKind::ExtensionBlocklist, None, None, &profile, 1_000);
    let psst = fetch_and_install_update(UpdateKind::PsstComponent, None, None, &profile, 1_000);
    let report = gate_report(&cdm, &threat, wallet.as_ref(), &pdf, &lists, &psst);
    // الحكم المحلي وحده منجز؛ الباقي بوابات معلنة.
    assert_eq!(report.present_count(), 1);
    // بند 33: كل نقص عيب صريح، حتى الحكم المحلي
    // المنجز (مصدره السحابي غائب) والرسم النظامي.
    assert_eq!(report.open_defects().len(), 6);
    assert!(report
        .open_defects()
        .contains(&"defect-remote-threat-source-missing"));
    let tsv = report.render_tsv();
    for needle in [
        "cdm-widevine\tNeedsOwnService",
        "threat-verdict\tReadyLocal",
        "wallet-provider-injection\tPendingHost",
        "pdf-raster\tUnavailableLocal",
        "extension-lists-components-fetch\tNeedsOwnService",
        "psst-update\tNeedsOwnService",
    ] {
        assert!(tsv.contains(needle), "missing {needle} in {tsv}");
    }
    let _ = std::fs::remove_dir_all(&profile);
}
