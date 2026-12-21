use super::*;
use std::io::{Read as _, Write as _};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("onyx-team12-gates-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn http_response(status: &str, headers: &[(&str, String)], body: &[u8]) -> Vec<u8> {
    let mut out = format!("HTTP/1.1 {status}\r\n").into_bytes();
    for (name, value) in headers {
        out.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
    }
    out.extend_from_slice(b"Connection: close\r\n\r\n");
    out.extend_from_slice(body);
    out
}

fn http_ok(body: &[u8]) -> Vec<u8> {
    http_response(
        "200 OK",
        &[("Content-Length", body.len().to_string())],
        body,
    )
}

/// خادم loopback حقيقي بعدد اتصالات معلوم:
/// يرد بمسار الطلب ويسجل المسارات المطلوبة.
fn loopback_server(
    routes: Vec<(&'static str, Vec<u8>)>,
    connections: usize,
) -> (u16, std::thread::JoinHandle<Vec<String>>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let mut paths = Vec::new();
        for _ in 0..connections {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") {
                if stream.read(&mut byte).unwrap() == 0 {
                    break;
                }
                request.push(byte[0]);
            }
            let text = String::from_utf8_lossy(&request).into_owned();
            let path = text
                .lines()
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .unwrap_or("")
                .to_string();
            paths.push(path.clone());
            let response = routes
                .iter()
                .find(|(route, _)| *route == path)
                .map(|(_, response)| response.clone())
                .unwrap_or_else(|| {
                    http_response("404 Not Found", &[("Content-Length", "0".into())], b"")
                });
            stream.write_all(&response).unwrap();
        }
        paths
    });
    (port, handle)
}

#[test]
fn loopback_http_installs_verified_blocklist_over_real_socket() {
    let profile = temp_dir("loopback-profile");
    let payload = format!("{}\n", "a".repeat(32));
    let manifest = serde_json::json!({
        "kind": "extension-blocklist",
        "version": "1.0.0",
        "issued_unix": 1_000,
        "expires_unix": 9_999_999,
        "payload_path": "blocklist.txt",
        "payload_sha256": sha256_hex(payload.as_bytes()),
        "payload_size": payload.len(),
    })
    .to_string();
    let (port, server) = loopback_server(
        vec![
            ("/extension-blocklist.json", http_ok(manifest.as_bytes())),
            ("/blocklist.txt", http_ok(payload.as_bytes())),
        ],
        2,
    );
    let endpoint = format!("http://127.0.0.1:{port}/extension-blocklist.json");
    let mut transport = LoopbackHttpTransport::default();
    let out = fetch_and_install_update(
        UpdateKind::ExtensionBlocklist,
        Some(&endpoint),
        Some(&mut transport),
        &profile,
        2_000,
    );
    assert!(matches!(out, UpdateOutcome::Installed { .. }), "{out:?}");
    assert_eq!(
        std::fs::read_to_string(profile.join("extension-blocklist.txt")).unwrap(),
        payload
    );
    assert_eq!(
        server.join().unwrap(),
        vec!["/extension-blocklist.json", "/blocklist.txt"]
    );
    let _ = std::fs::remove_dir_all(&profile);
}

#[test]
fn loopback_http_fails_closed_on_redirect_chunked_oversize_https() {
    let (port, server) = loopback_server(
        vec![
            (
                "/redirect.json",
                http_response(
                    "302 Found",
                    &[
                        ("Location", "https://brave.com/x".to_string()),
                        ("Content-Length", "0".to_string()),
                    ],
                    b"",
                ),
            ),
            (
                "/chunked.json",
                http_response(
                    "200 OK",
                    &[("Transfer-Encoding", "chunked".to_string())],
                    b"0\r\n\r\n",
                ),
            ),
            (
                "/oversize.json",
                http_response("200 OK", &[("Content-Length", "999999".to_string())], b""),
            ),
        ],
        3,
    );
    let mut transport = LoopbackHttpTransport::default();
    for (path, want) in [
        ("redirect.json", "update-fetch-http-status"),
        ("chunked.json", "update-fetch-chunked-unsupported"),
        ("oversize.json", "update-fetch-oversize"),
    ] {
        let url = format!("http://127.0.0.1:{port}/{path}");
        assert_eq!(transport.fetch(&url, 1024), Err(want), "{path}");
    }
    server.join().unwrap();
    // بلا مقبس أصلًا: خارجي https مقفول محليًا فقط
    // (بند 40)، http بعيد ووجهة Brave ومسار هارب
    // مرفوضة قبل الاتصال.
    assert_eq!(
        transport.fetch("https://updates.onyx.example/m.json", 1024),
        Err("update-endpoint-external-disabled-local-only")
    );
    assert_eq!(
        transport.fetch("http://example.com/m.json", 1024),
        Err("update-endpoint-not-secure")
    );
    assert_eq!(
        transport.fetch("https://brave.com/m.json", 1024),
        Err("update-endpoint-forbidden-destination")
    );
    assert_eq!(
        transport.fetch(&format!("http://127.0.0.1:{port}/%2e%2e/m.json"), 1024),
        Err("update-endpoint-invalid")
    );
    assert!(is_loopback_http_endpoint(&format!(
        "http://localhost:{port}/m.json"
    )));
    assert!(!is_loopback_http_endpoint(
        "https://updates.onyx.example/m.json"
    ));
}

#[test]
fn threat_head_without_full_hash_never_allows_or_clears() {
    let content = b"full file content for allowlist";
    let list = LocalThreatList::parse(&format!(
        "version: 1\nexpires: 9999999\nallow-sha256:{}\n",
        sha256_hex(content)
    ))
    .unwrap();
    // رأس وحده: لا سماح بقائمة طازجة ولا لا-إشارة.
    let verdict = assess_local_threat_head(
        "https://files.example/doc.txt",
        "doc.txt",
        Some(&content[..8]),
        None,
        Some(&list),
        1_000,
    );
    assert_eq!(verdict.action, LocalThreatAction::UnknownNeverSafe);
    assert!(verdict
        .reasons
        .contains(&ThreatReason::ContentTooLargeToHash));
    assert_eq!(verdict.sha256, None);
    // بصمة كاملة صالحة من تدفق: السماح يعمل.
    let verdict = assess_local_threat_head(
        "https://files.example/doc.txt",
        "doc.txt",
        Some(&content[..8]),
        Some(&sha256_hex(content)),
        Some(&list),
        1_000,
    );
    assert_eq!(verdict.action, LocalThreatAction::Allowlisted);
    // بصمة مدّعاة فاسدة الشكل: مجهول لا مطابقة.
    let verdict = assess_local_threat_head(
        "https://files.example/doc.txt",
        "doc.txt",
        Some(&content[..8]),
        Some("not-a-hash"),
        Some(&list),
        1_000,
    );
    assert_eq!(verdict.action, LocalThreatAction::UnknownNeverSafe);
    // تمويه تنفيذي بالرأس وحده: حجب رغم النقص.
    let verdict = assess_local_threat_head(
        "https://files.example/invoice.pdf",
        "invoice.pdf",
        Some(b"MZ executable head"),
        None,
        Some(&list),
        1_000,
    );
    assert_eq!(verdict.action, LocalThreatAction::Block);
}

#[test]
fn bounded_read_and_streamed_hash_reject_oversize() {
    let dir = temp_dir("bounded");
    let file = dir.join("data.bin");
    std::fs::write(&file, vec![7u8; 4096]).unwrap();
    assert_eq!(
        read_regular_file_bounded(&file, 4096).map(|b| b.len()),
        Some(4096)
    );
    assert_eq!(read_regular_file_bounded(&file, 4095), None);
    assert_eq!(read_regular_file_bounded(&dir, 4096), None);
    let data = vec![9u8; 10_000];
    let mut cursor = std::io::Cursor::new(data.clone());
    let streamed = hash_reader_bounded(&mut cursor, 10_000, 16).unwrap();
    assert_eq!(streamed.sha256, sha256_hex(&data));
    assert_eq!(streamed.size, 10_000);
    assert_eq!(streamed.head, vec![9u8; 16]);
    let mut cursor = std::io::Cursor::new(data);
    assert_eq!(hash_reader_bounded(&mut cursor, 9_999, 16), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pdf_version_and_manifest_payload_path_are_strict() {
    for (header, ok) in [
        ("%PDF-1.7", true),
        ("%PDF-...", false),
        ("%PDF-1..", false),
        ("%PDF-x.y", false),
    ] {
        let mut bytes = format!("{header}\n").into_bytes();
        bytes.resize(64, b' ');
        bytes.extend_from_slice(b"%%EOF");
        assert_eq!(inspect_pdf(&bytes).is_some(), ok, "{header}");
    }
    for payload_path in [
        "%2e%2e/escape.bin",
        "C:/escape.bin",
        "./x.bin",
        "x.bin?y",
        "a//b",
    ] {
        let manifest = serde_json::json!({
            "kind": "component", "version": "1.0.0",
            "issued_unix": 1_000, "expires_unix": 9_999_999,
            "payload_path": payload_path,
            "payload_sha256": "a".repeat(64), "payload_size": 10,
            "component_name": "dict",
        });
        assert_eq!(
            UpdateManifest::parse(&manifest.to_string(), UpdateKind::Component),
            Err("update-manifest-payload-path-invalid"),
            "{payload_path}"
        );
    }
}

#[test]
fn cdm_manifest_name_strict_and_oversize_rejected() {
    let profile = temp_dir("cdm-strict");
    let dir = profile.join("WidevineCdm").join("1.0.0");
    let lib_dir = dir.join("_platform_specific").join("linux_x64");
    std::fs::create_dir_all(&lib_dir).unwrap();
    let mut lib = vec![0u8; 8192];
    lib[..4].copy_from_slice(&[0x7f, b'E', b'L', b'F']);
    std::fs::write(lib_dir.join("libwidevinecdm.so"), &lib).unwrap();
    std::fs::write(
        dir.join("manifest.json"),
        "{\"name\":\"NotWidevineEvil\",\"version\":\"1.0.0\"}",
    )
    .unwrap();
    match probe_cdm(&profile, CdmPlatform::LinuxX64) {
        CdmProbe::Invalid { reason, .. } => {
            assert_eq!(reason, "cdm-manifest-name-mismatch")
        }
        other => panic!("expected invalid name, got {other:?}"),
    }
    std::fs::write(dir.join("manifest.json"), vec![b'x'; 70 * 1024]).unwrap();
    match probe_cdm(&profile, CdmPlatform::LinuxX64) {
        CdmProbe::Invalid { reason, .. } => {
            assert_eq!(reason, "cdm-manifest-missing-or-oversize")
        }
        other => panic!("expected oversize manifest, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&profile);
}
