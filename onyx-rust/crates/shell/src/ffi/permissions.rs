use std::ffi::{c_char, c_int};
use std::sync::Mutex;

use super::common::{cstr, write_out};
use super::link::with_integration;

/// 0 اسأل المستخدم، 1 سماح محفوظ، 2 حظر محفوظ.
#[no_mangle]
pub unsafe extern "C" fn onyx_permission_decide(
    profile_dir: *const c_char,
    origin: *const c_char,
    cef_bits: c_int,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    // TEAM9: انتهاءات أذونات مؤقتة تُمسح قبل القرار
    // وتُزال قواعدها من permissions.txt، فلا يحكم
    // سماح منتهٍ طلبًا جديدًا.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    with_integration(|integration| {
        integration.host_permission_sweep(std::path::Path::new(&dir), now)
    });
    crate::pages_stage45::permission_decide(
        std::path::Path::new(&dir),
        &unsafe { cstr(origin) },
        cef_bits as u32,
    )
}

#[no_mangle]
pub unsafe extern "C" fn onyx_extension_scripts_frame(
    profile_dir: *const c_char,
    url: *const c_char,
    is_main_frame: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let js = crate::pages_stage45::extension_scripts_js_frame(
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(url) },
        is_main_frame != 0,
    );
    unsafe { write_out(&js, out, cap) }
}

/// أسماء تنزيلات جارية محجوزة (مجلد، اسم): التفريد ضد
/// ملفات القرص وحده لا يكفي، فتنزيلات متزامنة بنفس الاسم
/// المقترح تأخذ كلها الاسم نفسه قبل أن يوجد أي ملف، ثم
/// يفرّد Chromium الملفات الفعلية بصمت وتبقى سجلاتنا
/// كلها باسم واحد لا يطابق ملفاتها (عيب كشفه اختبار
/// الثبات SOAK-01). الحجز يُحرَّر عند انتهاء التنزيل أو
/// إلغائه عبر `onyx_release_download_name`.
fn reserved_download_names() -> &'static Mutex<std::collections::HashSet<(String, String)>> {
    static RESERVED: std::sync::OnceLock<Mutex<std::collections::HashSet<(String, String)>>> =
        std::sync::OnceLock::new();
    RESERVED.get_or_init(|| Mutex::new(std::collections::HashSet::new()))
}

#[no_mangle]
pub unsafe extern "C" fn onyx_safe_download_name(
    suggested: *const c_char,
    url: *const c_char,
    download_dir: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let dir = unsafe { cstr(download_dir) };
    let mut existing: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    let safe =
        crate::data_stage4::safe_file_name(&unsafe { cstr(suggested) }, &unsafe { cstr(url) });
    let unique = {
        let mut reserved = reserved_download_names()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        existing.extend(
            reserved
                .iter()
                .filter(|(d, _)| *d == dir)
                .map(|(_, n)| n.clone()),
        );
        let unique = crate::data_stage4::unique_file_name(&safe, &existing);
        reserved.insert((dir.clone(), unique.clone()));
        unique
    };
    unsafe { write_out(&unique, out, cap) }
}

/// تحرير حجز اسم تنزيل انتهى/أُلغي (SOAK-01). اسم غير
/// محجوز لا أثر له.
#[no_mangle]
pub unsafe extern "C" fn onyx_release_download_name(
    download_dir: *const c_char,
    name: *const c_char,
) {
    let dir = unsafe { cstr(download_dir) };
    let name = unsafe { cstr(name) };
    if let Ok(mut reserved) = reserved_download_names().lock() {
        reserved.remove(&(dir, name));
    }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_is_dangerous_file(name: *const c_char) -> c_int {
    crate::data_stage4::is_dangerous_file(&unsafe { cstr(name) }) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn onyx_permission_names(
    cef_bits: c_int,
    arabic: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let ar = arabic != 0;
    let names: Vec<&str> = crate::data_stage4::SitePermission::from_cef_bits(cef_bits as u32)
        .iter()
        .map(|p| match (p, ar) {
            (crate::data_stage4::SitePermission::Camera, true) => "الكاميرا",
            (crate::data_stage4::SitePermission::Camera, false) => "Camera",
            (crate::data_stage4::SitePermission::Microphone, true) => "الميكروفون",
            (crate::data_stage4::SitePermission::Microphone, false) => "Microphone",
            (crate::data_stage4::SitePermission::Location, true) => "الموقع الجغرافي",
            (crate::data_stage4::SitePermission::Location, false) => "Location",
            (crate::data_stage4::SitePermission::Notifications, true) => "الإشعارات",
            (crate::data_stage4::SitePermission::Notifications, false) => "Notifications",
            (crate::data_stage4::SitePermission::Clipboard, true) => "الحافظة",
            (crate::data_stage4::SitePermission::Clipboard, false) => "Clipboard",
            (crate::data_stage4::SitePermission::Midi, true) => "أجهزة MIDI",
            (crate::data_stage4::SitePermission::Midi, false) => "MIDI devices",
            (crate::data_stage4::SitePermission::ProtectedMedia, true) => "الوسائط المحمية DRM",
            (crate::data_stage4::SitePermission::ProtectedMedia, false) => "Protected media (DRM)",
        })
        .collect();
    let text = if names.is_empty() {
        if ar {
            "إذن غير معروف"
        } else {
            "Unknown permission"
        }
        .to_string()
    } else {
        names.join(if ar { "، " } else { ", " })
    };
    unsafe { write_out(&text, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_extension_scripts(
    profile_dir: *const c_char,
    url: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let js = crate::pages_stage45::extension_scripts_js(
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(url) },
    );
    unsafe { write_out(&js, out, cap) }
}

pub(super) fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out += &format!("%{b:02X}"),
        }
    }
    out
}

// ---------- مرحلة 6: صفحات وأفعال وقرار تعليق ----------

/// CORE-EXT-REGISTRY-UNIFY: ترحيل سجل الإضافات اليدوي
/// إلى سجل Chromium وتطبيق طابور الأفعال الأصلية عند
/// الإقلاع قبل CefInitialize حصرًا (المضيف يستدعيها
/// غير خاصة فقط؛ Chromium يملك Preferences أثناء
/// التشغيل). الخرج سطور تقرير آمنة للسجل.
#[no_mangle]
pub unsafe extern "C" fn onyx_ext_registry_startup(
    profile_dir: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    let report = crate::extensions_stage5::apply_startup(std::path::Path::new(&dir));
    unsafe { write_out(&report.lines().join("\n"), out, cap) }
}

/// CORE-EXT-PIN-POPUP: حسم pin وحده بعد CefShutdown
/// (لا طابور أفعال ولا ترحيل عند الخروج).
#[no_mangle]
pub unsafe extern "C" fn onyx_ext_pin_shutdown(
    profile_dir: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    let line = match crate::extensions_stage5::apply_pin_at_shutdown(std::path::Path::new(&dir)) {
        Ok(resolved) => {
            // PINPR-06: حسم الخروج يعدّ legacy الباقي
            // بمعرّفه وسببه سطرًا لكل واحد كما الإقلاع،
            // لا عددًا وحده.
            let mut out = format!(
                "pin_migrated={} pin_applied={} pin_history_dropped={} pin_dropped={} pin_legacy_kept={} pin_legacy_dropped={} pin_pref_deduped={} pin_pref_garbage={} pin_pref_dropped={}",
                resolved.migrated,
                resolved.applied,
                resolved.history_dropped,
                resolved.dropped,
                resolved.legacy_kept.len(),
                resolved.legacy_dropped.len(),
                resolved.pref_deduped,
                resolved.pref_garbage,
                resolved.pref_dropped.len(),
            );
            for (id, reason) in &resolved.legacy_kept {
                out.push_str(&format!("\npin_legacy_kept id={id} reason={reason}"));
            }
            for (id, reason) in &resolved.legacy_dropped {
                out.push_str(&format!("\npin_legacy_dropped id={id} reason={reason}"));
            }
            for (id, reason) in &resolved.pref_dropped {
                out.push_str(&format!("\npin_pref_dropped id={id} reason={reason}"));
            }
            out
        }
        Err(reason) => format!("pin_shutdown_failed={reason}"),
    };
    unsafe { write_out(&line, out, cap) }
}

/// CORE-EXT-IMMEDIATE-ACTIONS: تحقق فعل فوري من
/// قائمة سياق/puzzle بنفس حراس التبويب (مسجلة،
/// لا مكوّن، لا ملك Secure، سجل مقروء) بلا كتابة؛
/// التنفيذ الفوري عند المضيف بخدمة Chromium،
/// وخاصة لا تستدعيه أصلًا.
#[no_mangle]
pub unsafe extern "C" fn onyx_ext_validate_action(
    profile_dir: *const c_char,
    action: *const c_char,
    id: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    let action = unsafe { cstr(action) };
    let id = unsafe { cstr(id) };
    let line = match crate::extensions_stage5::validate_native_action(
        std::path::Path::new(&dir),
        &action,
        &id,
    ) {
        Ok(enabled) => format!("ok=1 enabled={} id={id}", enabled as u8),
        Err(reason) => format!("ok=0 reason={reason} id={id}"),
    };
    unsafe { write_out(&line, out, cap) }
}

/// نتيجة فعل فوري: طبقة جلسة وتنظيف طابور قديم
/// وإشعار مرئي يطابق النتيجة (browser)، بلا طابور
/// صامت عند الفشل.
#[no_mangle]
pub unsafe extern "C" fn onyx_ext_immediate_result(
    profile_dir: *const c_char,
    action: *const c_char,
    id: *const c_char,
    ok: c_int,
    detail: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    let action = unsafe { cstr(action) };
    let id = unsafe { cstr(id) };
    let detail = unsafe { cstr(detail) };
    let cleared = crate::pages_stage45::ext_immediate_notice(
        std::path::Path::new(&dir),
        &action,
        &id,
        ok != 0,
        &detail,
    );
    let line = format!("cleared_pending={cleared} id={id}");
    unsafe { write_out(&line, out, cap) }
}

/// السجل الموحد TSV لأسطح المضيف (شريط أدوات/puzzle/
/// apps): id، اسم، إصدار، popup، أيقونة، مفعّلة،
/// مثبّتة pin، مصدر (native/manual)، مسجلة، حالة
/// ترحيل (native/ready/blocked:<code>/duplicate).
/// مصدر واحد من Rust فلا مرآة قراءة C++ تتباعد عن
/// التبويب، وapps لا تعدّ محظورًا/يتيمًا مثبتًا.
#[no_mangle]
pub unsafe extern "C" fn onyx_unified_extensions_tsv(
    profile_dir: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    let path = std::path::Path::new(&dir);
    // CORE-EXT-PIN-POPUP: pin الفعال من تفضيل Chromium
    // (`extensions.toolbar.pinned_extensions`) ونيته
    // المطابَقة وlegacy لم يُستورد، بمصدر Rust واحد كما
    // صفحة التبويب؛ لا قراءة ملف ONYX وحده بعد اليوم.
    let pinned = crate::extensions_stage5::pinned_extension_ids(path);
    let clean = |s: &str| {
        s.chars()
            .map(|c| {
                if matches!(c, '\t' | '\n' | '\r') {
                    ' '
                } else {
                    c
                }
            })
            .collect::<String>()
    };
    let rows: Vec<String> = crate::extensions_stage5::unified_extensions(path)
        .iter()
        .map(|e| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                e.id,
                clean(&e.name),
                clean(&e.version),
                clean(&e.popup),
                clean(&e.icon_path),
                e.enabled as u8,
                pinned.contains(&e.id) as u8,
                match e.source {
                    crate::extensions_stage5::ExtSource::Native => "native",
                    crate::extensions_stage5::ExtSource::ManualLegacy => "manual",
                },
                e.registered as u8,
                match &e.migration {
                    crate::extensions_stage5::MigrationStatus::Native => "native".to_string(),
                    crate::extensions_stage5::MigrationStatus::Ready => "ready".to_string(),
                    crate::extensions_stage5::MigrationStatus::DuplicateNative => {
                        "duplicate".to_string()
                    }
                    crate::extensions_stage5::MigrationStatus::Blocked(code) => {
                        format!("blocked:{code}")
                    }
                },
            )
        })
        .collect();
    unsafe { write_out(&rows.join("\n"), out, cap) }
}
