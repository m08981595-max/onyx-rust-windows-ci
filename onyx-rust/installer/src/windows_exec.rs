//! تنفيذ المثبّت الحقيقي على ويندوز (TEAM29): لكل مستخدم فقط.
//!
//! بلا تبعيات: Win32/COM مباشرة (مجلدات معروفة بـKF_FLAG_CREATE
//! مع رجوع لمسارات بيئة المستخدم وإنشاء المسارات عند غيابها —
//! سطح مكتب غير موجود على runner كان يُفشل التثبيت بـ0x80070002 —
//! اختصارات IShellLinkW، تسجيل HKCU). ما يُنشأ بالضبط:
//! - `%LOCALAPPDATA%\ONYX\ONYX-RUST\Application\onyx-rust.exe`
//!   (+ `onyx-rust-win-host.exe` إن كان في الحزمة + الأيقونة المعتمدة)
//! - `Application\<version>\setup.exe` (نسخة المثبّت نفسه للإلغاء)
//!   و`payload-manifest.json` ببصمات الحزمة.
//! - اختصارا سطح مكتب وقائمة ابدأ بالأيقونة المعتمدة.
//! - مدخل إلغاء تثبيت HKCU بهويتنا.
//!
//! ما لا يُنشأ ولا يُدّعى: تثبيت نظامي/UAC، مهام تحديث، خدمات،
//! تسجيل متصفح افتراضي، DRM، نقل/استيراد بيانات من Brave/Chrome.
//! إلغاء التثبيت يمسح ما أنشأناه فقط ويحفظ `User Data` افتراضيًا؛
//! كل حذف متكرر يمر بحارس `assert_own_deletable`.

use onyx_rust_installer::*;
use std::ffi::c_void;
use std::path::{Path, PathBuf};

type Hresult = i32;
type Hkey = *mut c_void;

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const FOLDERID_LOCAL_APP_DATA: Guid = Guid {
    data1: 0xF1B32785,
    data2: 0x6FBA,
    data3: 0x4FCF,
    data4: [0x9D, 0x55, 0x7B, 0x8E, 0x7F, 0x15, 0x70, 0x91],
};
const FOLDERID_DESKTOP: Guid = Guid {
    data1: 0xB4BFCC3A,
    data2: 0xDB2C,
    data3: 0x424C,
    data4: [0xB0, 0xD0, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41],
};
const FOLDERID_PROGRAMS: Guid = Guid {
    data1: 0xA77F5D77,
    data2: 0x2E2B,
    data3: 0x44C3,
    data4: [0xA6, 0xA2, 0xAB, 0xA6, 0x01, 0x05, 0x4A, 0x51],
};
const CLSID_SHELL_LINK: Guid = Guid {
    data1: 0x00021401,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
const IID_ISHELL_LINK_W: Guid = Guid {
    data1: 0x000214F9,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
const IID_IPERSIST_FILE: Guid = Guid {
    data1: 0x0000010B,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const HKEY_CURRENT_USER: usize = 0x8000_0001;
const KEY_SET_VALUE: u32 = 0x0002;
const REG_SZ: u32 = 1;
const REG_DWORD: u32 = 4;
/// SHGetKnownFolderPath: أنشئ المجلد إن لم يوجد. بدونها مجلد سطح
/// مكتب غائب (ملف مستخدم ناقص على runner) يرجع 0x80070002.
const KF_FLAG_CREATE: u32 = 0x0000_8000;
const CLSCTX_INPROC_SERVER: u32 = 0x1;
const COINIT_APARTMENTTHREADED: u32 = 0x2;

#[link(name = "shell32")]
extern "system" {
    fn SHGetKnownFolderPath(
        rfid: *const Guid,
        flags: u32,
        token: *mut c_void,
        path: *mut *mut u16,
    ) -> Hresult;
}
#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(pv: *mut c_void);
    fn CoInitializeEx(reserved: *mut c_void, co_init: u32) -> Hresult;
    fn CoUninitialize();
    fn CoCreateInstance(
        clsid: *const Guid,
        outer: *mut c_void,
        cls_context: u32,
        iid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> Hresult;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        key: Hkey,
        sub_key: *const u16,
        reserved: u32,
        class: *mut u16,
        options: u32,
        desired: u32,
        security: *mut c_void,
        result: *mut Hkey,
        disposition: *mut u32,
    ) -> i32;
    fn RegSetValueExW(
        key: Hkey,
        value_name: *const u16,
        reserved: u32,
        kind: u32,
        data: *const u8,
        len: u32,
    ) -> i32;
    fn RegDeleteKeyW(key: Hkey, sub_key: *const u16) -> i32;
    fn RegCloseKey(key: Hkey) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn known_folder(id: &Guid, what: &str) -> Result<String, String> {
    let mut ptr: *mut u16 = std::ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(id, KF_FLAG_CREATE, std::ptr::null_mut(), &mut ptr) };
    if hr < 0 || ptr.is_null() {
        return Err(format!(
            "SHGetKnownFolderPath({what}) failed: hr=0x{hr:08x}"
        ));
    }
    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
    }
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len) });
    unsafe { CoTaskMemFree(ptr as *mut c_void) };
    Ok(text)
}

fn env_var(name: &str) -> Option<String> {
    std::env::var_os(name).map(|v| v.to_string_lossy().into_owned())
}

/// جذور لكل مستخدم فقط. KnownFolder أولًا (يحترم إعادة التوجيه
/// كـOneDrive)؛ عند فشله رغم KF_FLAG_CREATE رجوع لمسارات البيئة
/// القياسية (`%USERPROFILE%\Desktop` إلخ، منطقها النقي المختبر في
/// lib.rs). `create_dirs` عند التثبيت فقط: إنشاء المسارات قبل أي
/// كتابة ملفات، فالفشل مبكر وواضح لا نصف تثبيت بلا اختصارات.
/// إلغاء التثبيت يحل المسارات نفسها دون إنشاء مجلدات جديدة.
fn roots(create_dirs: bool) -> Result<WindowsRoots, String> {
    let user_profile = env_var("USERPROFILE");
    let local = resolve_known_folder(
        known_folder(&FOLDERID_LOCAL_APP_DATA, "LocalAppData"),
        fallback_local_app_data(env_var("LOCALAPPDATA").as_deref(), user_profile.as_deref()),
    )?;
    let desktop = resolve_known_folder(
        known_folder(&FOLDERID_DESKTOP, "Desktop"),
        fallback_desktop(user_profile.as_deref()),
    )?;
    let programs = resolve_known_folder(
        known_folder(&FOLDERID_PROGRAMS, "Programs"),
        fallback_start_menu_programs(env_var("APPDATA").as_deref()),
    )?;
    if create_dirs {
        // التثبيت في المسار الافتراضي على C حصرًا (قرار عبد الله
        // 2026-12-20): LocalAppData على محرك آخر = رفض قبل أي كتابة.
        // إلغاء التثبيت (create_dirs=false) لا يُحرس حتى يبقى تنظيف
        // أي تثبيت سابق ممكنًا.
        assert_default_c_local_app_data(&local)?;
        for dir in [&local, &desktop, &programs] {
            std::fs::create_dir_all(dir).map_err(|e| format!("create {dir}: {e}"))?;
        }
    }
    Ok(WindowsRoots {
        // لا تثبيت نظامي في التنفيذ الحالي؛ الحقل لخطة التوأم فقط.
        program_files: String::new(),
        local_app_data: local.clone(),
        desktop,
        start_menu_programs: programs,
        taskbar_pinned: String::new(),
    })
}

// ---- اختصارات COM (IShellLinkW + IPersistFile) ----

type ComMethod = unsafe extern "system" fn(*mut c_void) -> Hresult;

#[repr(C)]
struct ShellLinkVtable {
    query_interface:
        unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Hresult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    _get_path: ComMethod,
    _get_id_list: ComMethod,
    _set_id_list: ComMethod,
    _get_description: ComMethod,
    set_description: unsafe extern "system" fn(*mut c_void, *const u16) -> Hresult,
    _get_working_directory: ComMethod,
    set_working_directory: unsafe extern "system" fn(*mut c_void, *const u16) -> Hresult,
    _get_arguments: ComMethod,
    _set_arguments: ComMethod,
    _get_hotkey: ComMethod,
    _set_hotkey: ComMethod,
    _get_show_cmd: ComMethod,
    _set_show_cmd: ComMethod,
    _get_icon_location: ComMethod,
    set_icon_location: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> Hresult,
    _set_relative_path: ComMethod,
    _resolve: ComMethod,
    set_path: unsafe extern "system" fn(*mut c_void, *const u16) -> Hresult,
}

#[repr(C)]
struct PersistFileVtable {
    _query_interface: ComMethod,
    _add_ref: ComMethod,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    _get_class_id: ComMethod,
    _is_dirty: ComMethod,
    _load: ComMethod,
    save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> Hresult,
    _save_completed: ComMethod,
    _get_cur_file: ComMethod,
}

fn check_hr(hr: Hresult, what: &str) -> Result<(), String> {
    if hr < 0 {
        Err(format!("{what} failed: hr=0x{hr:08x}"))
    } else {
        Ok(())
    }
}

fn create_shortcut(
    link_path: &str,
    target: &str,
    working_dir: &str,
    icon: &str,
    description: &str,
) -> Result<(), String> {
    if let Some(parent) = Path::new(link_path).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create shortcut dir {}: {e}", parent.display()))?;
    }
    unsafe {
        // S_FALSE (1) تعني مهيأة أصلًا؛ مقبولة.
        let hr = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
        if hr < 0 {
            return Err(format!("CoInitializeEx failed: hr=0x{hr:08x}"));
        }
        let result = (|| {
            let mut link: *mut c_void = std::ptr::null_mut();
            check_hr(
                CoCreateInstance(
                    &CLSID_SHELL_LINK,
                    std::ptr::null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &IID_ISHELL_LINK_W,
                    &mut link,
                ),
                "CoCreateInstance(ShellLink)",
            )?;
            let vtbl = &**(link as *mut *const ShellLinkVtable);
            let steps = (|| {
                check_hr((vtbl.set_path)(link, wide(target).as_ptr()), "SetPath")?;
                check_hr(
                    (vtbl.set_working_directory)(link, wide(working_dir).as_ptr()),
                    "SetWorkingDirectory",
                )?;
                check_hr(
                    (vtbl.set_icon_location)(link, wide(icon).as_ptr(), 0),
                    "SetIconLocation",
                )?;
                check_hr(
                    (vtbl.set_description)(link, wide(description).as_ptr()),
                    "SetDescription",
                )?;
                let mut persist: *mut c_void = std::ptr::null_mut();
                check_hr(
                    (vtbl.query_interface)(link, &IID_IPERSIST_FILE, &mut persist),
                    "QueryInterface(IPersistFile)",
                )?;
                let pvtbl = &**(persist as *mut *const PersistFileVtable);
                let saved = check_hr(
                    (pvtbl.save)(persist, wide(link_path).as_ptr(), 1),
                    "IPersistFile::Save",
                );
                (pvtbl.release)(persist);
                saved
            })();
            (vtbl.release)(link);
            steps
        })();
        CoUninitialize();
        result
    }
}

// ---- تسجيل HKCU ----

fn reg_set_string(key: Hkey, name: &str, value: &str) -> Result<(), String> {
    let data = wide(value);
    let rc = unsafe {
        RegSetValueExW(
            key,
            wide(name).as_ptr(),
            0,
            REG_SZ,
            data.as_ptr() as *const u8,
            (data.len() * 2) as u32,
        )
    };
    if rc != 0 {
        return Err(format!("RegSetValueExW({name}) failed: {rc}"));
    }
    Ok(())
}

fn reg_set_dword(key: Hkey, name: &str, value: u32) -> Result<(), String> {
    let rc = unsafe {
        RegSetValueExW(
            key,
            wide(name).as_ptr(),
            0,
            REG_DWORD,
            value.to_le_bytes().as_ptr(),
            4,
        )
    };
    if rc != 0 {
        return Err(format!("RegSetValueExW({name}) failed: {rc}"));
    }
    Ok(())
}

fn write_uninstall_entry(
    channel: Channel,
    version: &str,
    install_location: &str,
    icon: &str,
    setup_exe: &str,
    estimated_kb: u32,
) -> Result<(), String> {
    let sub = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}",
        channel.shortcut_name()
    );
    let mut key: Hkey = std::ptr::null_mut();
    let rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER as Hkey,
            wide(&sub).as_ptr(),
            0,
            std::ptr::null_mut(),
            0,
            KEY_SET_VALUE,
            std::ptr::null_mut(),
            &mut key,
            std::ptr::null_mut(),
        )
    };
    if rc != 0 {
        return Err(format!("RegCreateKeyExW({sub}) failed: {rc}"));
    }
    let result = (|| {
        reg_set_string(key, "DisplayName", &channel.shortcut_name())?;
        reg_set_string(key, "DisplayVersion", version)?;
        reg_set_string(key, "Publisher", PRODUCT_NAME)?;
        reg_set_string(key, "InstallLocation", install_location)?;
        reg_set_string(key, "DisplayIcon", icon)?;
        reg_set_string(
            key,
            "UninstallString",
            &format!("\"{setup_exe}\" --uninstall"),
        )?;
        reg_set_string(
            key,
            "QuietUninstallString",
            &format!("\"{setup_exe}\" --uninstall --silent"),
        )?;
        reg_set_dword(key, "NoModify", 1)?;
        reg_set_dword(key, "NoRepair", 1)?;
        reg_set_dword(key, "EstimatedSize", estimated_kb)?;
        Ok(())
    })();
    unsafe { RegCloseKey(key) };
    result
}

fn delete_uninstall_entry(channel: Channel) -> Result<(), String> {
    let sub = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}",
        channel.shortcut_name()
    );
    let rc = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER as Hkey, wide(&sub).as_ptr()) };
    // 2 = غير موجود أصلًا؛ إلغاء نظيف لا يفشل بسببه.
    if rc != 0 && rc != 2 {
        return Err(format!("RegDeleteKeyW({sub}) failed: {rc}"));
    }
    Ok(())
}

// ---- تثبيت / إلغاء ----

fn remove_dir_all_retry(path: &Path, attempts: u32) -> Result<(), String> {
    let mut last = String::new();
    for i in 0..attempts {
        if !path.exists() {
            return Ok(());
        }
        match std::fs::remove_dir_all(path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = e.to_string();
                if i + 1 < attempts {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
            }
        }
    }
    Err(format!("remove {} failed: {last}", path.display()))
}

fn manifest_json(payload: &Payload) -> String {
    let mut files = String::new();
    for (i, (name, data)) in payload.files.iter().enumerate() {
        if i > 0 {
            files.push(',');
        }
        files.push_str(&format!(
            "{{\"name\":\"{name}\",\"sha256\":\"{}\",\"size\":{}}}",
            sha256_hex(data),
            data.len()
        ));
    }
    format!(
        "{{\"product\":\"{PRODUCT_NAME}\",\"version\":\"{}\",\"channel\":\"{}\",\"scope\":\"per-user\",\"signed\":false,\"icon\":{{\"path\":\"{ICON_FILE}\",\"sha256\":\"{ICON_SHA256}\"}},\"files\":[{files}]}}\n",
        payload.version,
        payload.channel.as_str()
    )
}

pub fn install(payload: &Payload, self_bytes: &[u8], args: &SetupArgs) -> Result<String, String> {
    let roots = roots(true)?;
    let paths = InstallPaths::new(
        &roots,
        InstallScope::PerUser,
        payload.channel,
        &payload.version,
    );
    let app_dir = PathBuf::from(&paths.application_dir);
    let version_dir = PathBuf::from(&paths.version_dir);
    std::fs::create_dir_all(&version_dir)
        .map_err(|e| format!("create {}: {e}", version_dir.display()))?;

    // ملفات الحزمة في Application (مسارات نسبية آمنة متحقق
    // منها في الفك؛ locales/ وغيرها تُنشأ مجلداتها).
    for (name, data) in &payload.files {
        let dest = app_dir.join(name.replace('/', "\\"));
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
        std::fs::write(&dest, data).map_err(|e| {
            format!(
                "write {} failed ({e}); close ONYX RUST if it is running and retry",
                dest.display()
            )
        })?;
    }
    // نسخة المثبّت نفسه لخدمة إلغاء التثبيت، إلا إن كنا نشغّلها هي.
    let current = std::env::current_exe().unwrap_or_default();
    if current != Path::new(&paths.setup_exe) {
        std::fs::write(&paths.setup_exe, self_bytes)
            .map_err(|e| format!("write {}: {e}", paths.setup_exe))?;
    }
    std::fs::write(
        version_dir.join("payload-manifest.json"),
        manifest_json(payload),
    )
    .map_err(|e| format!("write payload-manifest.json: {e}"))?;

    // تنظيف مجلدات إصدارات قديمة (أسماء إصدار رقمية فقط، داخل جذنا).
    if let Ok(entries) = std::fs::read_dir(&app_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name != payload.version && entry.path().is_dir() && validate_version4(&name).is_ok()
            {
                let p = entry.path();
                assert_own_deletable(&p.to_string_lossy(), &roots.local_app_data, payload.channel)?;
                let _ = remove_dir_all_retry(&p, 10);
            }
        }
    }

    let icon = app_dir.join(ICON_FILE).to_string_lossy().to_string();
    for link in [&paths.desktop_shortcut, &paths.start_menu_shortcut] {
        create_shortcut(
            link,
            &paths.browser_exe,
            &paths.application_dir,
            &icon,
            &payload.channel.shortcut_name(),
        )?;
    }
    let estimated_kb = ((payload.total_bytes() + self_bytes.len() as u64) / 1024) as u32;
    write_uninstall_entry(
        payload.channel,
        &payload.version,
        &paths.product_root,
        &icon,
        &paths.setup_exe,
        estimated_kb,
    )?;

    let mut launched = false;
    if !args.silent && !args.do_not_launch_browser {
        std::process::Command::new(&paths.browser_exe)
            .current_dir(&paths.application_dir)
            .spawn()
            .map_err(|e| format!("installed, but launching {} failed: {e}", paths.browser_exe))?;
        launched = true;
    }
    Ok(format!(
        "installed {PRODUCT_NAME} {} ({}) per-user\n  exe: {}\n  setup: {}\n  desktop: {}\n  start: {}\n  launched: {launched}",
        payload.version,
        payload.channel.as_str(),
        paths.browser_exe,
        paths.setup_exe,
        paths.desktop_shortcut,
        paths.start_menu_shortcut
    ))
}

pub fn uninstall(channel: Channel, args: &SetupArgs) -> Result<String, String> {
    let roots = roots(false)?;
    let paths = InstallPaths::new(&roots, InstallScope::PerUser, channel, "0.0.0.0");
    let product_root = PathBuf::from(&paths.product_root);
    let current = std::env::current_exe().unwrap_or_default();

    // setup.exe الجاري داخل مجلد التثبيت مقفل من ويندوز؛ انسخ نفسك
    // إلى %TEMP% وأعد التشغيل منها ثم اخرج فورًا ليفك القفل، والنسخة
    // المؤقتة تعيد محاولة الحذف حتى ينجح.
    if !args.from_temp && current.starts_with(&product_root) {
        let temp_copy =
            std::env::temp_dir().join(format!("onyx-rust-uninstall-{}.exe", std::process::id()));
        std::fs::copy(&current, &temp_copy)
            .map_err(|e| format!("copy uninstaller to temp: {e}"))?;
        let mut cmd = std::process::Command::new(&temp_copy);
        cmd.arg("--uninstall").arg("--from-temp");
        if args.silent {
            cmd.arg("--silent");
        }
        if args.delete_profile {
            cmd.arg("--delete-profile");
        }
        if args.force_uninstall {
            cmd.arg("--force-uninstall");
        }
        cmd.spawn()
            .map_err(|e| format!("spawn temp uninstaller: {e}"))?;
        return Ok(format!(
            "uninstall handed off to temp copy {} (this process exits to unlock the installed setup.exe)",
            temp_copy.display()
        ));
    }

    for link in [&paths.desktop_shortcut, &paths.start_menu_shortcut] {
        match std::fs::remove_file(link) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("remove shortcut {link}: {e}")),
        }
    }
    delete_uninstall_entry(channel)?;

    if args.delete_profile {
        assert_own_deletable(&paths.product_root, &roots.local_app_data, channel)?;
        remove_dir_all_retry(&product_root, 75)?;
    } else {
        assert_own_deletable(&paths.application_dir, &roots.local_app_data, channel)?;
        remove_dir_all_retry(Path::new(&paths.application_dir), 75)?;
        // إن لم تبق بيانات مستخدم، أزل الجذر الفارغ فقط (remove_dir
        // يفشل إن لم يكن فارغًا، فلا خطر على البيانات).
        let _ = std::fs::remove_dir(&product_root);
        if let Some(parent) = product_root.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
    Ok(format!(
        "uninstalled {PRODUCT_NAME} ({}); user data {}",
        channel.as_str(),
        if args.delete_profile {
            "deleted (--delete-profile)"
        } else {
            "preserved"
        }
    ))
}
