//! رجوع المجلدات المعروفة عند فشل SHGetKnownFolderPath
//! (run 50566757639: سطح مكتب غائب على GitHub Windows runner رجع
//! 0x80070002 ففشل التثبيت كله). المنطق نقي في lib.rs؛ التنفيذ
//! في windows_exec.rs يطلب KF_FLAG_CREATE ثم هذا الرجوع ثم ينشئ
//! المسارات قبل كتابة الاختصارات.

use onyx_rust_installer::*;

const RUNNER_PROFILE: &str = r"C:\Users\runneradmin";
const RUNNER_ROAMING: &str = r"C:\Users\runneradmin\AppData\Roaming";
const RUNNER_LOCAL: &str = r"C:\Users\runneradmin\AppData\Local";
const DESKTOP_HR_ERROR: &str = "SHGetKnownFolderPath(Desktop) failed: hr=0x80070002";

#[test]
fn desktop_falls_back_to_user_profile() {
    assert_eq!(
        fallback_desktop(Some(RUNNER_PROFILE)).as_deref(),
        Some(r"C:\Users\runneradmin\Desktop")
    );
    // شرطة أخيرة في متغير البيئة لا تفسد المسار.
    assert_eq!(
        fallback_desktop(Some(r"C:\Users\runneradmin\")).as_deref(),
        Some(r"C:\Users\runneradmin\Desktop")
    );
}

#[test]
fn start_menu_programs_falls_back_to_appdata() {
    assert_eq!(
        fallback_start_menu_programs(Some(RUNNER_ROAMING)).as_deref(),
        Some(r"C:\Users\runneradmin\AppData\Roaming\Microsoft\Windows\Start Menu\Programs")
    );
}

#[test]
fn local_app_data_prefers_env_then_user_profile() {
    assert_eq!(
        fallback_local_app_data(Some(RUNNER_LOCAL), Some(RUNNER_PROFILE)).as_deref(),
        Some(RUNNER_LOCAL)
    );
    assert_eq!(
        fallback_local_app_data(None, Some(RUNNER_PROFILE)).as_deref(),
        Some(RUNNER_LOCAL)
    );
    assert_eq!(fallback_local_app_data(None, None), None);
}

#[test]
fn known_folder_wins_and_fallback_only_on_failure() {
    // سطح مكتب معاد توجيهه (OneDrive) لا يُتجاوز أبدًا بالرجوع.
    let redirected = r"C:\Users\abdullah\OneDrive\Desktop".to_string();
    assert_eq!(
        resolve_known_folder(
            Ok(redirected.clone()),
            fallback_desktop(Some(r"C:\Users\abdullah"))
        ),
        Ok(redirected)
    );
    // فشل الـrunner بالضبط: الرجوع ينقذ التثبيت.
    assert_eq!(
        resolve_known_folder(
            Err(DESKTOP_HR_ERROR.to_string()),
            fallback_desktop(Some(RUNNER_PROFILE))
        ),
        Ok(r"C:\Users\runneradmin\Desktop".to_string())
    );
    // بلا رجوع صالح يبقى الخطأ الأصلي بلا إخفاء.
    assert_eq!(
        resolve_known_folder(Err(DESKTOP_HR_ERROR.to_string()), None),
        Err(DESKTOP_HR_ERROR.to_string())
    );
    // مسار فارغ من KnownFolder يعامل كفشل.
    assert_eq!(
        resolve_known_folder(Ok("  ".to_string()), fallback_desktop(Some(RUNNER_PROFILE))),
        Ok(r"C:\Users\runneradmin\Desktop".to_string())
    );
    assert!(resolve_known_folder(Ok(String::new()), None).is_err());
}

#[test]
fn fallback_rejects_missing_relative_or_drive_relative_env() {
    for bad in [
        None,
        Some(""),
        Some("   "),
        Some("Desktop"),
        Some(r"\Users\runneradmin"),
        Some(r"C:Users\runneradmin"),
        Some("runneradmin"),
    ] {
        assert_eq!(fallback_desktop(bad), None, "bad base: {bad:?}");
        assert_eq!(fallback_start_menu_programs(bad), None, "bad base: {bad:?}");
    }
    assert!(is_absolute_windows_path(r"C:\Users\runneradmin"));
    assert!(is_absolute_windows_path(r"\\server\share\runneradmin"));
    assert!(!is_absolute_windows_path(r"C:Users\runneradmin"));
}

#[test]
fn fallback_keeps_unc_prefix() {
    assert_eq!(
        fallback_desktop(Some(r"\\server\share\runneradmin")).as_deref(),
        Some(r"\\server\share\runneradmin\Desktop")
    );
}

#[test]
fn fallback_never_lands_inside_foreign_browser() {
    // حارس Brave/Chrome يبقى حتى مع متغيرات بيئة شاذة.
    assert_eq!(
        fallback_desktop(Some(
            r"C:\Users\x\AppData\Local\BraveSoftware\Brave-Browser"
        )),
        None
    );
    assert_eq!(
        fallback_start_menu_programs(Some(r"C:\Users\x\AppData\Local\Google\Chrome")),
        None
    );
    assert_eq!(
        fallback_local_app_data(
            Some(r"C:\Users\x\AppData\Local\Chromium"),
            Some(RUNNER_PROFILE)
        ),
        Some(RUNNER_LOCAL.to_string())
    );
}

#[test]
fn fallback_roots_stay_per_user_with_own_identity() {
    let roots = WindowsRoots {
        program_files: String::new(),
        local_app_data: fallback_local_app_data(None, Some(RUNNER_PROFILE)).unwrap(),
        desktop: fallback_desktop(Some(RUNNER_PROFILE)).unwrap(),
        start_menu_programs: fallback_start_menu_programs(Some(RUNNER_ROAMING)).unwrap(),
        taskbar_pinned: String::new(),
    };
    let paths = InstallPaths::new(&roots, InstallScope::PerUser, Channel::Stable, "0.1.0.0");
    assert_eq!(paths.scope, InstallScope::PerUser);
    assert_eq!(
        paths.product_root,
        r"C:\Users\runneradmin\AppData\Local\ONYX\ONYX-RUST"
    );
    assert_eq!(
        paths.desktop_shortcut,
        r"C:\Users\runneradmin\Desktop\ONYX RUST.lnk"
    );
    assert_eq!(
        paths.start_menu_shortcut,
        r"C:\Users\runneradmin\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\ONYX RUST.lnk"
    );
    assert!(!is_foreign_browser_path(&paths.desktop_shortcut));
    assert!(assert_own_deletable(
        &paths.application_dir,
        &roots.local_app_data,
        Channel::Stable
    )
    .is_ok());
}

#[test]
fn install_root_must_be_default_path_on_c() {
    // المسار الافتراضي المؤكد: C:\Users\<user>\AppData\Local
    assert!(is_default_c_local_app_data(RUNNER_LOCAL));
    assert!(is_default_c_local_app_data(
        r"c:\users\abdullah\appdata\local\"
    ));
    assert!(assert_default_c_local_app_data(RUNNER_LOCAL).is_ok());
    // أي وجهة أخرى مرفوضة صراحة قبل الكتابة.
    for bad in [
        r"D:\Users\abdullah\AppData\Local",
        r"C:\ONYX\ONYX-RUST",
        r"C:\Users\abdullah\AppData\Roaming",
        r"C:\Users\abdullah\AppData\Local\Extra",
        r"\\server\share\AppData\Local",
        r"C:\Users\..\AppData\Local",
        "",
    ] {
        assert!(!is_default_c_local_app_data(bad), "accepted: {bad}");
        let err = assert_default_c_local_app_data(bad).unwrap_err();
        assert!(err.contains("default path on C"), "{err}");
    }
}
