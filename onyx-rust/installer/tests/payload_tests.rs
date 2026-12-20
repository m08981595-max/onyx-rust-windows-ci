//! اختبارات حزمة المثبّت الحقيقي النقية (TEAM29): SHA-256، ترميز/
//! فك overlay، رفض العبث والهروب، وحراس حذف إلغاء التثبيت.

use onyx_rust_installer::*;

fn fake_exe(tag: u8) -> Vec<u8> {
    let mut v = vec![0x4D, 0x5A];
    v.extend(vec![tag; 510]);
    v
}

fn icon_bytes() -> Vec<u8> {
    // الأيقونة المعتمدة الحقيقية من المستودع: البصمة المثبتة تُفحص
    // ضدها فعلًا، لا ضد بديل مصنوع.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/windows/onyx-rust-icon.ico");
    std::fs::read(path).expect("approved icon must exist in installer/windows")
}

fn sample_files() -> Vec<(String, Vec<u8>)> {
    vec![
        (BROWSER_EXE.into(), fake_exe(1)),
        (WIN_HOST_EXE.into(), fake_exe(2)),
        (ICON_FILE.into(), icon_bytes()),
    ]
}

#[test]
fn sha256_known_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(&vec![b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
    // بصمة الأيقونة المعتمدة في المستودع هي المثبتة في الكود.
    assert_eq!(sha256_hex(&icon_bytes()), ICON_SHA256);
}

#[test]
fn overlay_roundtrip_and_inspect() {
    let blob = encode_payload("0.1.0.0", Channel::Stable, &sample_files()).unwrap();
    let setup = append_overlay(&fake_exe(9), &blob);
    let payload = decode_overlay(&setup).unwrap().expect("payload present");
    assert_eq!(payload.version, "0.1.0.0");
    assert_eq!(payload.channel, Channel::Stable);
    assert_eq!(payload.file(BROWSER_EXE), Some(fake_exe(1).as_slice()));
    assert_eq!(payload.file(WIN_HOST_EXE), Some(fake_exe(2).as_slice()));
    assert!(payload.total_bytes() > 0);
}

#[test]
fn no_overlay_is_none_not_error() {
    assert_eq!(decode_overlay(&fake_exe(3)).unwrap(), None);
    assert_eq!(decode_overlay(b"tiny").unwrap(), None);
}

#[test]
fn tampered_payload_is_refused() {
    let blob = encode_payload("0.1.0.0", Channel::Stable, &sample_files()).unwrap();
    let mut setup = append_overlay(&fake_exe(9), &blob);
    // قلب بايت داخل الحزمة (قبل التذييل) يكسر بصمة الأرشيف.
    let i = setup.len() - FOOTER_LEN - 10;
    setup[i] ^= 0xFF;
    assert!(decode_overlay(&setup).is_err());
    // قصّ الملف يكسر التذييل/النطاق.
    let truncated = &setup[..setup.len() - 20];
    assert!(decode_overlay(truncated).unwrap().is_none() || decode_overlay(truncated).is_err());
}

#[test]
fn encode_refuses_bad_payloads() {
    // بلا متصفح
    let files = vec![(ICON_FILE.into(), icon_bytes())];
    assert!(encode_payload("0.1.0.0", Channel::Stable, &files).is_err());
    // أيقونة غير المعتمدة
    let files = vec![
        (BROWSER_EXE.into(), fake_exe(1)),
        (ICON_FILE.into(), fake_exe(4)),
    ];
    assert!(encode_payload("0.1.0.0", Channel::Stable, &files).is_err());
    // متصفح غير PE
    let files = vec![
        (BROWSER_EXE.into(), b"not a pe".to_vec()),
        (ICON_FILE.into(), icon_bytes()),
    ];
    assert!(encode_payload("0.1.0.0", Channel::Stable, &files).is_err());
    // اسم هارب / مكرر / فارغ
    for bad in [
        "..\\evil.exe",
        "sub\\evil.exe",
        "C:evil.exe",
        "",
        "../evil.exe",
        "locales/../evil.exe",
        "/abs/evil.exe",
        "locales//ar.pak",
    ] {
        let mut files = sample_files();
        files.push((bad.into(), fake_exe(5)));
        assert!(
            encode_payload("0.1.0.0", Channel::Stable, &files).is_err(),
            "name {bad:?}"
        );
    }
    // مسار فرعي آمن (CEF locales) مقبول ويرجع كما هو
    let mut files = sample_files();
    files.push(("locales/ar.pak".into(), vec![7u8; 16]));
    files.push(("libcef.dll".into(), fake_exe(8)));
    let blob = encode_payload("0.1.0.0", Channel::Stable, &files).unwrap();
    let setup = append_overlay(&fake_exe(9), &blob);
    let decoded = decode_overlay(&setup).unwrap().unwrap();
    assert!(decoded.file("locales/ar.pak").is_some());
    let mut files = sample_files();
    files.push((BROWSER_EXE.into(), fake_exe(6)));
    assert!(encode_payload("0.1.0.0", Channel::Stable, &files).is_err());
    // إصدار غير رباعي (ومنع حقن مسار عبره)
    for bad in ["0.1.0", "..\\..\\evil", "1.2.3.x", ""] {
        assert!(encode_payload(bad, Channel::Stable, &sample_files()).is_err());
    }
}

#[test]
fn uninstall_guard_only_own_root() {
    let local = r"C:\Users\abdullah\AppData\Local";
    let root = own_product_root(local, Channel::Stable);
    assert_eq!(root, format!(r"{local}\ONYX\ONYX-RUST"));
    assert!(assert_own_deletable(&root, local, Channel::Stable).is_ok());
    assert!(assert_own_deletable(&format!(r"{root}\Application"), local, Channel::Stable).is_ok());
    assert!(assert_own_deletable(&format!(r"{root}\User Data"), local, Channel::Stable).is_ok());
    // Brave / Chrome / أي شيء آخر: رفض صريح.
    for foreign in [
        format!(r"{local}\BraveSoftware\Brave-Browser\Application"),
        format!(r"{local}\Google\Chrome\Application"),
        format!(r"{local}\ONYX\ONYX-RUST-Evil"),
        local.to_string(),
        r"C:\Windows".to_string(),
    ] {
        assert!(
            assert_own_deletable(&foreign, local, Channel::Stable).is_err(),
            "path {foreign}"
        );
    }
    assert!(is_foreign_browser_path(
        r"C:\Users\x\AppData\Local\BraveSoftware\Brave-Browser"
    ));
    assert!(!is_foreign_browser_path(&root));
}

#[test]
fn real_execution_is_declared_subset() {
    let steps = real_execution_steps();
    assert!(steps.contains(&InstallStep::CreateShortcuts));
    assert!(!steps.contains(&InstallStep::DownloadPayload));
    assert!(!steps.contains(&InstallStep::ScheduleUpdateTasks));
    assert!(!steps.contains(&InstallStep::RegisterDefaultBrowserCapabilities));
}

#[test]
fn args_execute_and_dry_run() {
    let a = parse_args(["--silent", "--execute"]).unwrap();
    assert!(a.silent && a.execute);
    assert!(parse_args(["--dry-run"]).unwrap().dry_run);
    assert!(
        parse_args(["--uninstall", "--from-temp"])
            .unwrap()
            .from_temp
    );
}
