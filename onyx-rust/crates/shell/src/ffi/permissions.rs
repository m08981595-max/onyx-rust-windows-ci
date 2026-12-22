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
