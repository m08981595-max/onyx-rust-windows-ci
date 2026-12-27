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
//! - `Application\version.txt` و`Application\update-state.json`
//!   (فيه `previous_version`)، وقبل الكتابة فوق تثبيت سابق نسخة
//!   rollback في `Application\rollback\<previous_version>\`
//!   (hardlinks حيث أمكن؛ الكتابة الجديدة ذرية temp+rename حتى لا
//!   تفسدها). أي فشل أثناء التثبيت يستعيد الملفات السابقة ويرجع
//!   بخطأ واضح. `--wait-for-onyx-exit` ينتظر خروج عمليات
//!   `onyx-rust.exe` حتى 60 ثانية قبل الكتابة، و
//!   `--launch-after-update` يفتح المتصفح بعد النجاح حتى مع
//!   `--silent` (مسار التحديث الذاتي الذي يطلقه المضيف).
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

// ---- تعداد العمليات لانتظار خروج المتصفح (--wait-for-onyx-exit) ----

const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;

#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> *mut c_void;
    fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry32W) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

/// هل توجد عملية متصفح `onyx-rust.exe` جارية (غير عمليتنا)؟
/// الاسم وحده يكفي هنا: أي نسخة جارية تقفل ملفات Application
/// التي سنستبدلها، من أي مسار كانت.
fn onyx_browser_running() -> Result<bool, String> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot.is_null() || snapshot as isize == -1 {
        return Err("CreateToolhelp32Snapshot failed".to_string());
    }
    let own_pid = std::process::id();
    let mut entry = ProcessEntry32W {
        dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
        cnt_usage: 0,
        th32_process_id: 0,
        th32_default_heap_id: 0,
        th32_module_id: 0,
        cnt_threads: 0,
        th32_parent_process_id: 0,
        pc_pri_class_base: 0,
        dw_flags: 0,
        sz_exe_file: [0; 260],
    };
    let mut running = false;
    let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) };
    while ok != 0 {
        let len = entry
            .sz_exe_file
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.sz_exe_file.len());
        let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
        if entry.th32_process_id != own_pid && name.eq_ignore_ascii_case(BROWSER_EXE) {
            running = true;
            break;
        }
        ok = unsafe { Process32NextW(snapshot, &mut entry) };
    }
    unsafe { CloseHandle(snapshot) };
    Ok(running)
}

/// `--wait-for-onyx-exit`: انتظار خروج المتصفح قبل أي كتابة.
/// انتهاء المهلة والمتصفح ما زال يعمل = خطأ واضح قبل لمس أي
/// ملف، لا كتابة فوق ملفات مقفلة ولا قتل قسري لعملية المستخدم.
fn wait_for_onyx_exit() -> Result<(), String> {
    let mut last_error: Option<String> = None;
    let cleared = wait_until(
        || match onyx_browser_running() {
            Ok(running) => running,
            Err(e) => {
                last_error = Some(e);
                true
            }
        },
        std::time::Duration::from_secs(WAIT_FOR_ONYX_EXIT_SECS),
        std::time::Duration::from_millis(250),
    );
    if cleared {
        Ok(())
    } else if let Some(e) = last_error {
        Err(format!(
            "could not check for running {BROWSER_EXE} processes: {e}; nothing was written"
        ))
    } else {
        Err(format!(
            "{BROWSER_EXE} is still running after {WAIT_FOR_ONYX_EXIT_SECS}s (--wait-for-onyx-exit); nothing was written, close ONYX RUST and retry"
        ))
    }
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

    // التحديث الذاتي: المضيف يطلقنا ثم يخرج؛ لا كتابة فوق ملفات
    // متصفح ما زال يعمل (مقفلة من ويندوز). الفشل هنا قبل أي كتابة.
    if args.wait_for_onyx_exit {
        wait_for_onyx_exit()?;
    }

    // نسخة rollback من التثبيت الحالي قبل الكتابة فوق Application.
    // فشل اللقطة يوقف التثبيت والملفات الحالية سليمة كما هي.
    let snapshot = snapshot_application(&app_dir)?;

    match install_inner(payload, self_bytes, args, &roots, &paths, &snapshot) {
        Ok(message) => Ok(message),
        Err(e) => {
            // أي فشل أثناء التثبيت: استعد الملفات السابقة. User
            // Data خارج Application ولا تُلمس في أي من الحالتين.
            let previous = snapshot
                .previous_version
                .clone()
                .unwrap_or_else(|| "none (first install)".to_string());
            match restore_application_snapshot(&app_dir, &snapshot) {
                Ok(()) => Err(format!(
                    "install of {} failed: {e}; rolled back Application to previous version {previous}; User Data untouched",
                    payload.version
                )),
                Err(restore_error) => Err(format!(
                    "install of {} failed: {e}; ROLLBACK ALSO FAILED: {restore_error}; rollback copy kept under {}\\{ROLLBACK_DIR}; User Data untouched",
                    payload.version, paths.application_dir
                )),
            }
        }
    }
}


/// Native Messaging manifest for the internal tab-policy extension.
/// The manifest file lives in the profile
/// (`User Data\NativeMessagingHosts\`), but on Windows Chromium
/// looks hosts up in the registry, not the profile directory
/// (proven live: profile-only registration gave "Specified native
/// messaging host not found" on the Windows runner), so the
/// installer also registers HKCU keys pointing at the manifest.
/// CEF is an unbranded Chromium build (Software\\Chromium); the
/// Google\\Chrome key is registered too because branded Chromium
/// reads that path and which one CEF Chrome Runtime consults is
/// not separately proven. `allowed_origins` pins the fixed
/// extension id, so the registration is inert for other browsers.
/// No admin needed. Returns false when the payload has no policy
/// host (legacy payload).
const NM_REGISTRY_KEYS: [&str; 2] = [
    "Software\\Chromium\\NativeMessagingHosts\\com.onyx.tab_policy",
    "Software\\Google\\Chrome\\NativeMessagingHosts\\com.onyx.tab_policy",
];

fn delete_native_messaging_registry() -> Result<(), String> {
    for sub in NM_REGISTRY_KEYS {
        let rc = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER as Hkey, wide(sub).as_ptr()) };
        if rc != 0 && rc != 2 {
            return Err(format!("RegDeleteKeyW({sub}) failed: {rc}"));
        }
    }
    Ok(())
}

fn write_native_messaging_manifest(paths: &InstallPaths) -> Result<bool, String> {
    let host_exe = Path::new(&paths.application_dir).join("policy-native-host.exe");
    if !host_exe.exists() {
        return Ok(false);
    }
    let dir = Path::new(&paths.user_data_dir).join("NativeMessagingHosts");
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let host_json = host_exe
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let manifest = format!(
        "{{\"name\":\"com.onyx.tab_policy\",\"description\":\"ONYX RUST tab policy (Rust core)\",\"path\":\"{host_json}\",\"type\":\"stdio\",\"allowed_origins\":[\"chrome-extension://hplmccngedoplfciohaiimeaibooebbm/\"]}}\n"
    );
    let manifest_path = dir.join("com.onyx.tab_policy.json");
    write_file_atomic(&manifest_path, manifest.as_bytes())?;
    for sub in NM_REGISTRY_KEYS {
        let mut key: Hkey = std::ptr::null_mut();
        let rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER as Hkey,
                wide(sub).as_ptr(),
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
        let result = reg_set_string(key, "", &manifest_path.to_string_lossy());
        unsafe { RegCloseKey(key) };
        result?;
    }
    Ok(true)
}

/// First-install profile seeding: run the browser once with
/// --seed-profile (context/profile created, no window, exits by
/// itself) so the first user launch is a warm profile. Skipped when
/// a profile already exists (update/reinstall, browser may be
/// running). Best-effort with a hard timeout: a seed failure never
/// fails the install; the first launch then creates the profile.
fn seed_profile_if_fresh(paths: &InstallPaths) -> String {
    let profile_default = Path::new(&paths.user_data_dir).join("Default");
    if profile_default.exists() {
        return "skipped-existing-profile".to_string();
    }
    let mut child = match std::process::Command::new(&paths.browser_exe)
        .arg("--seed-profile")
        .current_dir(&paths.application_dir)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return format!("failed-spawn: {e}"),
    };
    // 180s: on a slow HDD first context/profile creation exceeded
    // the old 30s budget (device proof 2026-12-27: seed-timeout-
    // killed, first user launch then took 24.0s).
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(180);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return if status.success() {
                    "seeded".to_string()
                } else {
                    format!("seed-exit-{status}")
                };
            }
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return "seed-timeout-killed".to_string();
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Err(e) => return format!("seed-wait-failed: {e}"),
        }
    }
}

fn install_inner(
    payload: &Payload,
    self_bytes: &[u8],
    args: &SetupArgs,
    roots: &WindowsRoots,
    paths: &InstallPaths,
    snapshot: &ApplicationSnapshot,
) -> Result<String, String> {
    let app_dir = PathBuf::from(&paths.application_dir);
    let version_dir = PathBuf::from(&paths.version_dir);
    std::fs::create_dir_all(&version_dir)
        .map_err(|e| format!("create {}: {e}", version_dir.display()))?;

    // ملفات الحزمة في Application (مسارات نسبية آمنة متحقق
    // منها في الفك؛ locales/ وغيرها تُنشأ مجلداتها). الكتابة ذرية
    // temp+rename حتى لا تفسد hardlinks نسخة rollback.
    for (name, data) in &payload.files {
        let dest = app_dir.join(name.replace('/', "\\"));
        write_file_atomic(&dest, data)?;
    }
    // نسخة المثبّت نفسه لخدمة إلغاء التثبيت، إلا إن كنا نشغّلها هي.
    let current = std::env::current_exe().unwrap_or_default();
    if current != Path::new(&paths.setup_exe) {
        write_file_atomic(Path::new(&paths.setup_exe), self_bytes)?;
    }
    write_file_atomic(
        &version_dir.join("payload-manifest.json"),
        manifest_json(payload).as_bytes(),
    )?;

    // الإصدار الحالي وحالة التحديث: يقرأهما المضيف لمقارنة
    // manifest التحديث ومعرفة previous_version ومجلد rollback.
    write_file_atomic(
        &app_dir.join(VERSION_FILE),
        format!("{}\n", payload.version).as_bytes(),
    )?;
    let updated_unix_seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    write_file_atomic(
        &app_dir.join(UPDATE_STATE_FILE),
        update_state_json(
            &payload.version,
            snapshot.previous_version.as_deref(),
            payload.channel,
            snapshot.rollback_relative_dir().as_deref(),
            updated_unix_seconds,
        )
        .as_bytes(),
    )?;

    // تنظيف مجلدات إصدارات قديمة (أسماء إصدار رقمية فقط، داخل
    // جذنا؛ مجلد rollback غير رقمي فلا يمسه التنظيف، ونسخته من
    // مجلد الإصدار القديم تبقى للاستعادة).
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

    // Distribution channel wiring: NM manifest in the profile +
    // install-time profile seeding (first install only).
    let nm_manifest = write_native_messaging_manifest(paths)?;
    let seed_state = if nm_manifest {
        seed_profile_if_fresh(paths)
    } else {
        "skipped-no-policy-host".to_string()
    };

    let mut launched = false;
    if should_launch_browser(args) {
        std::process::Command::new(&paths.browser_exe)
            .current_dir(&paths.application_dir)
            .spawn()
            .map_err(|e| format!("installed, but launching {} failed: {e}", paths.browser_exe))?;
        launched = true;
    }
    let previous = snapshot
        .previous_version
        .clone()
        .unwrap_or_else(|| "none (first install)".to_string());
    let rollback = snapshot
        .rollback_dir
        .as_ref()
        .map(|d| d.display().to_string())
        .unwrap_or_else(|| "none".to_string());
    Ok(format!(
        "installed {PRODUCT_NAME} {} ({}) per-user\n  exe: {}\n  setup: {}\n  desktop: {}\n  start: {}\n  previous_version: {previous}\n  rollback: {rollback}\n  nm_manifest: {nm_manifest}\n  seed_profile: {seed_state}\n  launched: {launched}",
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
    delete_native_messaging_registry()?;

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
