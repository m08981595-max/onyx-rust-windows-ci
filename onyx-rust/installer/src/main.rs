//! نقطة دخول مثبت ONYX RUST الحقيقي (TEAM29).
//!
//! أوضاع:
//! - بلا وسائط (أو `--silent`/`--execute`): تثبيت لكل مستخدم من
//!   الحزمة المضمّنة في هذا الملف نفسه (overlay ببصمات SHA-256).
//!   بلا حزمة مضمّنة: عرض الخطة فقط ورفض صريح لأي تنفيذ.
//! - تحديث ذاتي يطلقه المضيف بعد تنزيل هذا المثبّت من GitHub
//!   Releases والتحقق من بصمته: `--silent --wait-for-onyx-exit
//!   --launch-after-update` — انتظار خروج المتصفح، نسخة rollback
//!   للإصدار السابق قبل الكتابة، `version.txt`/`update-state.json`،
//!   استعادة السابق عند أي فشل، ثم إعادة فتح المتصفح.
//! - `--uninstall [--delete-profile]`: إلغاء نظيف يمسح ONYX RUST
//!   فقط ويحفظ بيانات المستخدم افتراضيًا.
//! - `--dry-run`: عرض الخطة دون كتابة.
//! - `--make-installer <payload-dir> <out.exe> --version X.Y.Z.W
//!   [--channel stable]`: تغليف حزمة داخل نسخة من هذا الثنائي
//!   (يستعمله build-windows.ps1؛ يعمل على أي نظام).
//! - `--inspect [file]` / `--self-test [file]`: فحص الحزمة المضمّنة
//!   وبصماتها والأيقونة المعتمدة دون تثبيت.
//!
//! التنفيذ الفعلي ويندوز فقط ولكل مستخدم فقط: لا UAC ولا تثبيت
//! نظامي ولا مهام تحديث ولا خدمات ولا نقل بيانات من Brave/Chrome.

#[cfg(windows)]
mod windows_exec;

use onyx_rust_installer::*;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn fail(message: &str) -> ExitCode {
    eprintln!("error: {message}");
    ExitCode::from(2)
}

fn read_self() -> Result<Vec<u8>, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    std::fs::read(&exe).map_err(|e| format!("read {}: {e}", exe.display()))
}

fn print_plan(parsed: &SetupArgs) {
    let roots = WindowsRoots {
        program_files: r"C:\Program Files".to_string(),
        local_app_data: r"C:\Users\<user>\AppData\Local".to_string(),
        desktop: r"C:\Users\<user>\Desktop".to_string(),
        start_menu_programs:
            r"C:\Users\<user>\AppData\Roaming\Microsoft\Windows\Start Menu\Programs".to_string(),
        taskbar_pinned: String::new(),
    };
    // إصدار الخطة من إصدار الكريت نفسه (يُرفع مع إصدار مساحة
    // العمل) لا رقم ثابت يقدُم صامتًا.
    let plan_version = format!("{}.0", env!("CARGO_PKG_VERSION"));
    let plan = plan_install(
        &roots,
        InstallerVariant::StandaloneOffline,
        Elevation::Denied,
        Channel::Stable,
        &plan_version,
        parsed.do_not_launch_browser,
    )
    .expect("prefers scope decision cannot fail");
    // التنفيذ الحقيقي لكل مستخدم فقط، مهما قالت خطة التوأم عن النظامي.
    let paths = InstallPaths::new(
        &roots,
        InstallScope::PerUser,
        Channel::Stable,
        &plan_version,
    );
    println!("{PRODUCT_NAME} installer (per-user, single file, embedded payload)");
    println!("variant : {}", plan.variant.file_name());
    println!("scope   : PerUser (no admin/UAC; system-level not implemented)");
    println!("exe     : {}", paths.browser_exe);
    println!("setup   : {}", paths.setup_exe);
    println!(
        "data    : {} (preserved on update/uninstall; never imported from Brave/Chrome)",
        paths.user_data_dir
    );
    println!("desktop : {}", paths.desktop_shortcut);
    println!("start   : {}", paths.start_menu_shortcut);
    println!(
        "registry: HKCU\\{}",
        RegistryPlan::new(InstallScope::PerUser, Channel::Stable).uninstall_key
    );
    println!("steps   : {:?}", real_execution_steps());
    println!(
        "not done: installer downloads nothing itself (browser host fetches/verifies updates), no scheduled update tasks, no default-browser registration, no services/DRM"
    );
    if parsed.uninstall {
        println!("uninstall: {:?}", plan_uninstall(parsed.delete_profile));
    }
}

fn inspect(bytes: &[u8], label: &str) -> Result<Payload, String> {
    match decode_overlay(bytes)? {
        None => Err(format!(
            "no payload embedded in {label}; build the installer with windows/build-windows.ps1"
        )),
        Some(payload) => {
            println!(
                "payload: {PRODUCT_NAME} {} ({})",
                payload.version,
                payload.channel.as_str()
            );
            for (name, data) in &payload.files {
                println!(
                    "  {name}  {} bytes  sha256:{}",
                    data.len(),
                    sha256_hex(data)
                );
            }
            println!("icon   : approved {ICON_FILE} sha256:{ICON_SHA256}");
            Ok(payload)
        }
    }
}

fn tool_inspect(args: &[String], self_test: bool) -> ExitCode {
    let (bytes, label) = match args.first() {
        Some(path) => match std::fs::read(path) {
            Ok(b) => (b, path.clone()),
            Err(e) => return fail(&format!("read {path}: {e}")),
        },
        None => match read_self() {
            Ok(b) => (b, "this installer".to_string()),
            Err(e) => return fail(&e),
        },
    };
    match inspect(&bytes, &label) {
        Ok(payload) => {
            if self_test {
                // الفك نفسه تحقق من بصمة الأرشيف وكل ملف والأيقونة.
                println!(
                    "SELF-TEST PASS payload {} files={} bytes={}",
                    payload.version,
                    payload.files.len(),
                    payload.total_bytes()
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            if self_test {
                println!("SELF-TEST FAIL {e}");
            }
            fail(&e)
        }
    }
}

fn tool_make_installer(args: &[String]) -> ExitCode {
    let mut positional: Vec<String> = Vec::new();
    let mut version: Option<String> = None;
    let mut channel = Channel::Stable;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--version" => {
                i += 1;
                version = args.get(i).cloned();
                if version.is_none() {
                    return fail("--version requires a value");
                }
            }
            "--channel" => {
                i += 1;
                match args.get(i).and_then(|s| Channel::parse_channel(s)) {
                    Some(c) => channel = c,
                    None => return fail("--channel must be stable|beta|dev|nightly"),
                }
            }
            other if other.starts_with("--version=") => {
                version = Some(other["--version=".len()..].to_string());
            }
            other if other.starts_with("--channel=") => {
                match Channel::parse_channel(&other["--channel=".len()..]) {
                    Some(c) => channel = c,
                    None => return fail("--channel must be stable|beta|dev|nightly"),
                }
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }
    let (payload_dir, out_path) = match positional.as_slice() {
        [dir, out] => (PathBuf::from(dir), PathBuf::from(out)),
        _ => return fail(
            "usage: --make-installer <payload-dir> <out.exe> --version X.Y.Z.W [--channel stable]",
        ),
    };
    let version = match version {
        Some(v) => v,
        None => return fail("--make-installer requires --version X.Y.Z.W"),
    };
    // حزمة كاملة من مجلد التجهيز: المتصفح (مضيف CEF) +
    // الأيقونة المعتمدة + تشغيل CEF كاملًا بملفاته الفرعية
    // (libcef.dll/bootstrap.exe/*.pak/locales/*.pak...).
    // كل ملف منتظم تحت المجلد يدخل بمساره النسبي بشرطة
    // أمامية، مرتبًا؛ التحقق الصارم في encode_payload.
    fn collect_payload(
        dir: &std::path::Path,
        base: &std::path::Path,
        out: &mut Vec<(String, Vec<u8>)>,
    ) -> Result<(), String> {
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .map_err(|e| format!("read {}: {e}", dir.display()))?
            .collect::<Result<_, _>>()
            .map_err(|e| format!("read {}: {e}", dir.display()))?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|e| format!("stat {}: {e}", path.display()))?;
            if kind.is_dir() {
                collect_payload(&path, base, out)?;
            } else if kind.is_file() {
                let rel = path
                    .strip_prefix(base)
                    .map_err(|_| format!("payload path outside dir: {}", path.display()))?
                    .to_string_lossy()
                    .replace('\\', "/");
                let data =
                    std::fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
                out.push((rel, data));
            } else {
                return Err(format!(
                    "payload entry is not a regular file: {}",
                    path.display()
                ));
            }
        }
        Ok(())
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    if let Err(e) = collect_payload(&payload_dir, &payload_dir, &mut files) {
        return fail(&e);
    }
    for required in [BROWSER_EXE, ICON_FILE] {
        if !files.iter().any(|(n, _)| n == required) {
            return fail(&format!(
                "payload file missing: {} (no real browser binary/icon, no installer)",
                payload_dir.join(required).display()
            ));
        }
    }
    let blob = match encode_payload(&version, channel, &files) {
        Ok(b) => b,
        Err(e) => return fail(&e),
    };
    let self_bytes = match read_self() {
        Ok(b) => b,
        Err(e) => return fail(&e),
    };
    let base = &self_bytes[..exe_len_without_overlay(&self_bytes)];
    let out = append_overlay(base, &blob);
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                return fail(&format!("create {}: {e}", parent.display()));
            }
        }
    }
    if let Err(e) = std::fs::write(&out_path, &out) {
        return fail(&format!("write {}: {e}", out_path.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(0o755));
    }
    println!(
        "installer built: {} ({} bytes, sha256:{})",
        out_path.display(),
        out.len(),
        sha256_hex(&out)
    );
    println!(
        "payload: {PRODUCT_NAME} {version} ({}) files={}",
        channel.as_str(),
        files.len()
    );
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--make-installer") => return tool_make_installer(&args[1..]),
        Some("--inspect") => return tool_inspect(&args[1..], false),
        Some("--self-test") => return tool_inspect(&args[1..], true),
        Some("--help" | "-h") => {
            print_plan(&SetupArgs::default());
            println!("usage: OnyxRustSetup.exe [--silent] [--do-not-launch-browser]");
            println!("       OnyxRustSetup.exe --silent --wait-for-onyx-exit --launch-after-update  (self-update, launched by the browser host)");
            println!("       setup.exe --uninstall [--delete-profile] [--silent]");
            println!("       OnyxRustSetup.exe --inspect | --self-test | --dry-run");
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let parsed = match parse_args(args.iter()) {
        Ok(a) => a,
        Err(e) => return fail(&e),
    };
    if parsed.check_for_update {
        return fail("--check-for-update is handled by the browser host, not the installer");
    }
    if parsed.system_level {
        return fail(
            "system-level install is not implemented; this installer is per-user only (no admin needed)",
        );
    }
    if parsed.dry_run {
        print_plan(&parsed);
        println!("dry-run: nothing written");
        return ExitCode::SUCCESS;
    }

    let self_bytes = match read_self() {
        Ok(b) => b,
        Err(e) => return fail(&e),
    };
    let payload = match decode_overlay(&self_bytes) {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };

    if parsed.uninstall {
        let channel = payload.map(|p| p.channel).unwrap_or(Channel::Stable);
        #[cfg(windows)]
        {
            return match windows_exec::uninstall(channel, &parsed) {
                Ok(msg) => {
                    println!("{msg}");
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&e),
            };
        }
        #[cfg(not(windows))]
        {
            let _ = channel;
            return fail("uninstall execution is Windows-only");
        }
    }

    let payload = match payload {
        Some(p) => p,
        None => {
            if args.is_empty() {
                // ثنائي تطوير بلا حزمة: خطة فقط، بلا ادعاء تثبيت.
                print_plan(&parsed);
                println!("no payload embedded in this binary: plan only, nothing installed");
                return ExitCode::SUCCESS;
            }
            return fail(
                "no payload embedded in this binary; refusing to install. Build OnyxRustSetup.exe with windows/build-windows.ps1",
            );
        }
    };

    #[cfg(windows)]
    {
        match windows_exec::install(&payload, &self_bytes, &parsed) {
            Ok(msg) => {
                println!("{msg}");
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = &payload;
        fail("install execution is Windows-only; payload verified, nothing installed")
    }
}

// مرجع حتى لا يشتكي المترجم على غير ويندوز من استيراد Path.
#[allow(dead_code)]
fn _path_marker(_: &Path) {}
