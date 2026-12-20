//! اختبارات دعم التحديث الذاتي من جهة المثبّت: أعلام الانتظار/
//! الفتح، قراءة الإصدار المثبت، لقطة rollback (hardlink) قبل
//! الكتابة فوق Application، الاستعادة عند الفشل، وحماية
//! User Data. منطق نظام ملفات نقي يعمل على أي نظام بمجلدات
//! مؤقتة؛ تنفيذ ويندوز نفسه في src/windows_exec.rs.

use onyx_rust_installer::*;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn temp_product_root(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "onyx-installer-update-test-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Application")).unwrap();
    std::fs::create_dir_all(root.join("User Data")).unwrap();
    root
}

fn write(path: &Path, data: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, data).unwrap();
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn update_flags_parse_and_launch_matrix() {
    let a = parse_args(["--silent", "--wait-for-onyx-exit", "--launch-after-update"]).unwrap();
    assert!(a.silent && a.wait_for_onyx_exit && a.launch_after_update);
    // السلوك القديم محفوظ، وlaunch-after-update يتجاوز الصمت فقط.
    assert!(should_launch_browser(&parse_args([] as [&str; 0]).unwrap()));
    assert!(!should_launch_browser(&parse_args(["--silent"]).unwrap()));
    assert!(!should_launch_browser(
        &parse_args(["--do-not-launch-browser"]).unwrap()
    ));
    assert!(should_launch_browser(
        &parse_args(["--silent", "--launch-after-update"]).unwrap()
    ));
    assert!(!should_launch_browser(
        &parse_args([
            "--silent",
            "--launch-after-update",
            "--do-not-launch-browser"
        ])
        .unwrap()
    ));
}

#[test]
fn version_compare_is_numeric_not_textual() {
    assert_eq!(compare_version4("0.1.10.0", "0.1.9.0"), Ordering::Greater);
    assert_eq!(compare_version4("0.1.1.0", "0.1.0.0"), Ordering::Greater);
    assert_eq!(compare_version4("1.0.0.0", "1.0.0.0"), Ordering::Equal);
    assert_eq!(compare_version4("bogus", "0.1.0.0"), Ordering::Less);
}

#[test]
fn installed_version_from_version_txt_then_version_dirs() {
    let root = temp_product_root("read-version");
    let app = root.join("Application");
    assert_eq!(read_installed_version(&app), None);
    // تثبيت قديم بلا version.txt: أكبر مجلد إصدار رقمي.
    std::fs::create_dir_all(app.join("0.1.0.0")).unwrap();
    std::fs::create_dir_all(app.join("0.1.2.0")).unwrap();
    std::fs::create_dir_all(app.join("locales")).unwrap();
    assert_eq!(read_installed_version(&app).as_deref(), Some("0.1.2.0"));
    // version.txt الصالح يقدَّم على المجلدات.
    write(&app.join(VERSION_FILE), "0.1.3.0\n");
    assert_eq!(read_installed_version(&app).as_deref(), Some("0.1.3.0"));
    // version.txt فاسد لا يُصدَّق؛ رجوع للمجلدات.
    write(&app.join(VERSION_FILE), "not-a-version\n");
    assert_eq!(read_installed_version(&app).as_deref(), Some("0.1.2.0"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn update_state_json_records_previous_and_rollback() {
    let json = update_state_json(
        "0.1.1.0",
        Some("0.1.0.0"),
        Channel::Stable,
        Some("rollback/0.1.0.0"),
        1_700_000_000,
    );
    assert!(json.contains("\"version\":\"0.1.1.0\""), "{json}");
    assert!(json.contains("\"previous_version\":\"0.1.0.0\""), "{json}");
    assert!(json.contains("\"channel\":\"stable\""), "{json}");
    assert!(
        json.contains("\"rollback_dir\":\"rollback/0.1.0.0\""),
        "{json}"
    );
    let first = update_state_json("0.1.1.0", None, Channel::Stable, None, 0);
    assert!(first.contains("\"previous_version\":null"), "{first}");
    assert!(first.contains("\"rollback_dir\":null"), "{first}");
}

#[test]
fn snapshot_then_atomic_overwrite_then_restore() {
    let root = temp_product_root("snapshot-restore");
    let app = root.join("Application");
    let user_data = root.join("User Data");
    write(&user_data.join("marker.txt"), "keep me");
    // تثبيت سابق 0.1.0.0 بلا version.txt (شكل ما قبل التحديث).
    write(&app.join("onyx-rust.exe"), "old browser");
    write(&app.join("locales/ar.pak"), "old locale");
    write(&app.join("0.1.0.0/setup.exe"), "old setup");
    write(&app.join("stale.dll"), "stale");

    let snapshot = snapshot_application(&app).unwrap();
    assert_eq!(snapshot.previous_version.as_deref(), Some("0.1.0.0"));
    assert_eq!(
        snapshot.rollback_relative_dir().as_deref(),
        Some("rollback/0.1.0.0")
    );
    let rollback = snapshot.rollback_dir.clone().unwrap();
    assert_eq!(read(&rollback.join("onyx-rust.exe")), "old browser");
    assert!(app.join("rollback/rollback-manifest.json").is_file());

    // كتابة التحديث ذريًا فوق الملفات + ملفات جديدة + حذف قديم،
    // كما يفعل install_inner، ثم فشل مفترض واستعادة.
    write_file_atomic(&app.join("onyx-rust.exe"), b"new browser").unwrap();
    write_file_atomic(&app.join("locales/ar.pak"), b"new locale").unwrap();
    write_file_atomic(&app.join("new-only.dll"), b"added").unwrap();
    write_file_atomic(&app.join(VERSION_FILE), b"0.1.1.0\n").unwrap();
    std::fs::remove_file(app.join("stale.dll")).unwrap();
    std::fs::remove_dir_all(app.join("0.1.0.0")).unwrap();
    // الكتابة الذرية لم تفسد نسخة rollback (hardlink سليم).
    assert_eq!(read(&rollback.join("onyx-rust.exe")), "old browser");
    assert_eq!(read(&rollback.join("locales/ar.pak")), "old locale");

    restore_application_snapshot(&app, &snapshot).unwrap();
    assert_eq!(read(&app.join("onyx-rust.exe")), "old browser");
    assert_eq!(read(&app.join("locales/ar.pak")), "old locale");
    assert_eq!(read(&app.join("0.1.0.0/setup.exe")), "old setup");
    assert_eq!(read(&app.join("stale.dll")), "stale");
    assert!(!app.join("new-only.dll").exists(), "added file must go");
    assert!(!app.join(VERSION_FILE).exists(), "new version.txt must go");
    // نسخة rollback نفسها باقية بعد الاستعادة، وUser Data لم تُلمس.
    assert_eq!(read(&rollback.join("onyx-rust.exe")), "old browser");
    assert_eq!(read(&user_data.join("marker.txt")), "keep me");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn second_snapshot_replaces_rollback_without_nesting() {
    let root = temp_product_root("second-snapshot");
    let app = root.join("Application");
    write(&app.join("onyx-rust.exe"), "v1");
    write(&app.join(VERSION_FILE), "0.1.0.0\n");
    let first = snapshot_application(&app).unwrap();
    assert_eq!(first.previous_version.as_deref(), Some("0.1.0.0"));

    // تحديث ناجح إلى 0.1.1.0 ثم لقطة التحديث التالي.
    write_file_atomic(&app.join("onyx-rust.exe"), b"v2").unwrap();
    write_file_atomic(&app.join(VERSION_FILE), b"0.1.1.0\n").unwrap();
    let second = snapshot_application(&app).unwrap();
    assert_eq!(second.previous_version.as_deref(), Some("0.1.1.0"));
    assert!(
        !app.join("rollback/0.1.0.0").exists(),
        "old rollback replaced"
    );
    assert_eq!(
        read(&app.join("rollback/0.1.1.0/onyx-rust.exe")),
        "v2",
        "rollback holds the version that was running, not a nested copy"
    );
    assert!(
        !app.join("rollback/0.1.1.0/rollback").exists(),
        "snapshot must not capture the rollback dir itself"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn first_install_snapshot_empty_and_restore_cleans_partial() {
    let root = temp_product_root("first-install");
    let app = root.join("Application");
    let user_data = root.join("User Data");
    write(&user_data.join("marker.txt"), "keep me");
    let snapshot = snapshot_application(&app).unwrap();
    assert_eq!(snapshot.previous_version, None);
    assert_eq!(snapshot.rollback_dir, None);
    assert!(snapshot.files.is_empty());

    write_file_atomic(&app.join("onyx-rust.exe"), b"partial").unwrap();
    write_file_atomic(&app.join(VERSION_FILE), b"0.1.1.0\n").unwrap();
    restore_application_snapshot(&app, &snapshot).unwrap();
    assert!(!app.join("onyx-rust.exe").exists());
    assert!(!app.join(VERSION_FILE).exists());
    assert_eq!(read(&user_data.join("marker.txt")), "keep me");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn snapshot_and_restore_refuse_non_application_dirs() {
    let root = temp_product_root("guard");
    let user_data = root.join("User Data");
    write(&user_data.join("marker.txt"), "keep me");
    assert!(snapshot_application(&user_data).is_err());
    let snapshot = ApplicationSnapshot {
        previous_version: None,
        rollback_dir: None,
        files: Vec::new(),
    };
    assert!(restore_application_snapshot(&user_data, &snapshot).is_err());
    assert_eq!(read(&user_data.join("marker.txt")), "keep me");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn wait_until_clears_and_times_out() {
    // خرج أصلًا: لا انتظار.
    assert!(wait_until(
        || false,
        Duration::from_secs(5),
        Duration::from_millis(10)
    ));
    // يخرج بعد فحوص قليلة.
    let mut checks = 0;
    assert!(wait_until(
        || {
            checks += 1;
            checks < 3
        },
        Duration::from_secs(5),
        Duration::from_millis(1)
    ));
    // لا يخرج: مهلة قصيرة ترجع false بسرعة.
    let started = std::time::Instant::now();
    assert!(!wait_until(
        || true,
        Duration::from_millis(30),
        Duration::from_millis(5)
    ));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn atomic_write_replaces_and_leaves_no_temp() {
    let root = temp_product_root("atomic");
    let app = root.join("Application");
    let dest = app.join("sub/version.txt");
    write_file_atomic(&dest, b"0.1.0.0\n").unwrap();
    write_file_atomic(&dest, b"0.1.1.0\n").unwrap();
    assert_eq!(read(&dest), "0.1.1.0\n");
    let leftovers: Vec<_> = std::fs::read_dir(app.join("sub"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains(".onyx-tmp-"))
        .collect();
    assert!(leftovers.is_empty(), "temp files left behind");
    let _ = std::fs::remove_dir_all(&root);
}
