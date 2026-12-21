use std::ffi::{c_char, c_int};

use crate::pages_stage6;
use crate::pages_stage7;

use super::common::{cstr, write_out};

#[no_mangle]
pub unsafe extern "C" fn onyx_stage6_page(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let html = pages_stage6::render_page(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&html, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_stage6_action(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let log = pages_stage6::handle_action(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&log, out, cap) }
}

/// قرار تعليق تبويب من سياسة Rust المختبرة (موفر ذاكرة
/// 8GB). flags: 1 نشط، 2 مثبت، 4 صوتي، 8 نموذج غير
/// محفوظ، 16 داخلي، 32 معلَّق أصلًا. mode: 0 إيقاف،
/// 1 معتدل، 2 أقصى. idle_override>0 عتبة اختبار صريحة
/// (لا تُستعمل في الاستعمال العادي).
#[no_mangle]
pub unsafe extern "C" fn onyx_tab_should_suspend(
    idle_seconds: i64,
    flags: c_int,
    mode: c_int,
    memory_pressure: c_int,
    idle_override: i64,
) -> c_int {
    use crate::stage6_core::{tab_should_suspend, MemorySaverMode, SuspendCandidate};
    let tab = SuspendCandidate {
        index: 0,
        idle_seconds: idle_seconds.max(0) as u64,
        pinned: flags & 2 != 0,
        audible: flags & 4 != 0,
        has_unsaved_form: flags & 8 != 0,
        is_active: flags & 1 != 0,
        is_internal: flags & 16 != 0,
        already_suspended: flags & 32 != 0,
        estimated_mb: 0,
    };
    if idle_override > 0 {
        // عتبة اختبار: نفس الاستثناءات، زمن أقصر فقط.
        let blocked = tab.is_active
            || tab.pinned
            || tab.audible
            || tab.has_unsaved_form
            || tab.is_internal
            || tab.already_suspended;
        return (!blocked && tab.idle_seconds >= idle_override as u64) as c_int;
    }
    let mode = match mode {
        0 => MemorySaverMode::Off,
        2 => MemorySaverMode::Maximum,
        _ => MemorySaverMode::Moderate,
    };
    tab_should_suspend(&tab, mode, memory_pressure != 0) as c_int
}

// ---------- مرحلة 7: صفحات وأفعال وجلب واستقبال ----------

#[no_mangle]
pub unsafe extern "C" fn onyx_stage7_page(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let html = pages_stage7::render_page(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&html, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_stage7_action(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let log = pages_stage7::handle_action(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&log, out, cap) }
}

/// مواصفة طلب شبكة (RSS/ترجمة/مساعد) أو فارغ. قد تحمل
/// مفتاح المستخدم: المضيف لا يسجلها أبدًا.
/// S7-02/S7-15: مواصفة قطع ترجمة متعددة تتجاوز حد
/// `FETCH_SPEC_MAX_BYTES` ترجع -2 صراحة (المضيف يسجل
/// FETCH_SPEC_TOO_LARGE ولا يجلب شيئًا)، لا اقتطاع
/// صامت يرسل بعض القطع ويبدو كاملًا.
#[no_mangle]
pub unsafe extern "C" fn onyx_stage7_fetch_spec(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let spec = pages_stage7::fetch_spec(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    if spec.len() > crate::stage7_core::FETCH_SPEC_MAX_BYTES {
        return -2;
    }
    unsafe { write_out(&spec, out, cap) }
}

/// استقبال جسم استخراج/جلب بطوله الصريح (قد يحمل NUL).
#[no_mangle]
pub unsafe extern "C" fn onyx_stage7_ingest(
    kind: *const c_char,
    profile_dir: *const c_char,
    meta: *const c_char,
    body: *const c_char,
    body_len: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let body_text = if body.is_null() || body_len <= 0 {
        String::new()
    } else {
        let bytes = unsafe { std::slice::from_raw_parts(body as *const u8, body_len as usize) };
        String::from_utf8_lossy(bytes).into_owned()
    };
    let log = pages_stage7::ingest(
        &unsafe { cstr(kind) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(meta) },
        &body_text,
    );
    unsafe { write_out(&log, out, cap) }
}

// ---------- تصليب بصري: favicons ولون مجموعة ----------

/// اختيار رابط أيقونة من قائمة المحرك (سطر لكل رابط) أو
/// الافتراضي `/favicon.ico` لأصل الصفحة. -1 = لا أيقونة.
#[no_mangle]
pub unsafe extern "C" fn onyx_favicon_choose(
    urls_newline: *const c_char,
    page_url: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let urls: Vec<String> = unsafe { cstr(urls_newline) }
        .lines()
        .map(str::to_string)
        .collect();
    let page = unsafe { cstr(page_url) };
    match crate::visual_parity::choose_favicon_url(&urls)
        .or_else(|| crate::visual_parity::default_favicon_url(&page))
    {
        Some(u) => unsafe { write_out(&u, out, cap) },
        None => -1,
    }
}

/// اسم ملف تخزين أيقونة أصل الصفحة داخل مجلد البيانات.
#[no_mangle]
pub unsafe extern "C" fn onyx_favicon_cache_name(
    page_url: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    match crate::visual_parity::favicon_cache_name(&unsafe { cstr(page_url) }) {
        Some(n) => unsafe { write_out(&n, out, cap) },
        None => -1,
    }
}

/// تطبيع بايتات أيقونة مجلوبة (أو data URL إن مُرر) إلى
/// PNG/JPEG. الإخراج ثنائي بلا صفر نهاية؛ -1 مرفوض،
/// -2 تجاوز البفر صراحة (S7-15).
#[no_mangle]
pub unsafe extern "C" fn onyx_favicon_normalize(
    data_url: *const c_char,
    bytes: *const u8,
    len: c_int,
    out: *mut u8,
    cap: c_int,
) -> c_int {
    if out.is_null() || cap <= 0 {
        return -1;
    }
    let data = unsafe { cstr(data_url) };
    let normalized = if !data.is_empty() {
        crate::visual_parity::normalize_favicon_data_url(&data)
    } else if bytes.is_null() || len <= 0 {
        None
    } else {
        let slice = unsafe { std::slice::from_raw_parts(bytes, len as usize) };
        crate::visual_parity::normalize_favicon(slice)
    };
    match normalized {
        Some(v) if v.len() <= cap as usize => {
            unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out, v.len()) };
            v.len() as c_int
        }
        Some(_) => -2,
        None => -1,
    }
}

/// لون مجموعة بفهرس لوحة مختار من المستخدم.
#[no_mangle]
pub unsafe extern "C" fn onyx_group_color_index(index: c_int, out_rgb: *mut u8) -> c_int {
    if out_rgb.is_null() {
        return 0;
    }
    let ((r, g, b), black_text) = crate::visual_parity::group_color_by_index(index);
    unsafe {
        *out_rgb = r;
        *out_rgb.add(1) = g;
        *out_rgb.add(2) = b;
    }
    c_int::from(black_text)
}

/// لون رقاقة مجموعة: يكتب RGB في `out_rgb[3]` ويعيد
/// 1 إن كان النص الأسود هو المقروء على الخلفية.
#[no_mangle]
pub unsafe extern "C" fn onyx_group_color(group_id: c_int, out_rgb: *mut u8) -> c_int {
    if out_rgb.is_null() {
        return 0;
    }
    let ((r, g, b), black_text) = crate::visual_parity::group_color(group_id);
    unsafe {
        *out_rgb = r;
        *out_rgb.add(1) = g;
        *out_rgb.add(2) = b;
    }
    c_int::from(black_text)
}

// ---------- TEAM7-INTEGRATION: LinkRuntime + OwnServices ----------
//
// مستدعون حيون: المضيفان stage6/stage7 يستبدلان مساراتهما
// الموازية (حقن bool، ntp_views % 4، إعلان إتمام IsComplete،
// مرآة PruneHistoryLines) بنداءات هذه الدوال، وصفحة
// onyx://services تعرض صفوف OwnServices. وحدة تكامل واحدة
// خلف Mutex عالمي لحد FFI؛ مزامنة حالة المضيف قبل كل حدث
// داخل integration.rs (فلاتر المستخدم لا تضيع، وموقع
// Shields مطفأة لا يُحقن فيه شيء).
