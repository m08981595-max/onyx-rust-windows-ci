use std::ffi::{c_char, c_int};

use onyx_rust_shields::{CookieBlockMode, HttpsUpgradeMode};

use crate::boundary_core::BoundaryCore;
use crate::engine::{EngineRequest, EngineTabId, RequestDecision};
use crate::shields_engine::{
    filter_set_cookie_headers, https_upgrade, strip_cookie_header, ShieldsDecision,
};

use super::common::{cstr, with_core, write_out};

/// 1 = احجب، 0 = اسمح. `custom_filters` نص قوائم المستخدم.
/// هذا المدخل بلا فك CNAME لمضيفي المراحل الأقدم.
#[no_mangle]
pub unsafe extern "C" fn onyx_shields_decide(
    url: *const c_char,
    first_party_url: *const c_char,
    resource_type: *const c_char,
    ads_mode: c_int,
    custom_filters: *const c_char,
) -> c_int {
    unsafe {
        shields_decide_inner(
            url,
            first_party_url,
            resource_type,
            ads_mode,
            custom_filters,
            false,
        )
    }
}

/// كـ[`onyx_shields_decide`] مع فك إخفاء CNAME حي محلي
/// (`cname_dns`) — مستدعيه الوحيد مسار طلبات stage7
/// (`OnBeforeResourceLoad`). الحلّال غير حاجب وفشل
/// DNS مفتوح، فلا طلب يتجمد ولا حجب يُخترع من خطأ.
#[no_mangle]
pub unsafe extern "C" fn onyx_shields_decide_cname(
    url: *const c_char,
    first_party_url: *const c_char,
    resource_type: *const c_char,
    ads_mode: c_int,
    custom_filters: *const c_char,
) -> c_int {
    unsafe {
        shields_decide_inner(
            url,
            first_party_url,
            resource_type,
            ads_mode,
            custom_filters,
            true,
        )
    }
}

unsafe fn shields_decide_inner(
    url: *const c_char,
    first_party_url: *const c_char,
    resource_type: *const c_char,
    ads_mode: c_int,
    custom_filters: *const c_char,
    use_cname: bool,
) -> c_int {
    let request = EngineRequest {
        tab: EngineTabId(0),
        url: unsafe { cstr(url) },
        first_party_url: unsafe { cstr(first_party_url) },
        resource_type: unsafe { cstr(resource_type) },
        is_navigation: false,
        ads_mode,
    };
    // بوابة السماح قبل نسخ نص الفلاتر/القفل: وضع Allow
    // لا يحجب شيئًا مهما كانت القوائم، فلا مزامنة ولا
    // مقارنة نص كامل لكل طلب على موقع مسموح.
    if ads_mode == 2 {
        return 0;
    }
    let custom = unsafe { cstr(custom_filters) };
    // لقطة محرك تحت القفل لحظيًا، والقرار (ومعه انتظار
    // CNAME) خارجه: لا طلب يجمّد بقية التبويبات/العدّادات.
    let (engine, resolver) = with_core(|core| core.shields_snapshot(&custom));
    match BoundaryCore::decide_binary_snapshot(&engine, &resolver, &request, use_cname) {
        RequestDecision::Block => 1,
        _ => 0,
    }
}

/// كتابة بايتات ثنائية (جسم مورد redirect قد يحمل
/// أصفارًا) بلا اقتطاع صامت: -2 تجاوز البفر صراحة.
unsafe fn write_bytes_out(bytes: &[u8], out: *mut c_char, cap: c_int) -> c_int {
    if out.is_null() || cap <= 0 {
        return -1;
    }
    if bytes.len() >= cap as usize {
        return -2;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out as *mut u8, bytes.len());
        *out.add(bytes.len()) = 0;
    }
    bytes.len() as c_int
}

/// قرار Shields كامل للمضيف الحي (TEAM10-ADBLOCK-HOST).
/// الرموز: 0 مرور، 1 حجب، 2 redirect (الجسم الثنائي
/// في `out` وطوله في `out_len`، والنوع في `mime_out`،
/// والاسم الكنسي في `name_out`)، 3 إعادة كتابة
/// removeparam (الرابط
/// الجديد في `out`)، 4 حجب لمورد redirect غير معروف
/// (الاسم في `name_out` للسجل)، سالب = فشل بفر صريح
/// (-2 تجاوز) فيحجب المضيف redirect ويمرّر إعادة
/// الكتابة بلا تغيير مع سجل، لا قصّ صامت.
/// `use_cname` غير الصفر = فك CNAME حي كما
/// [`onyx_shields_decide_cname`]. الإطار الرئيسي يمرر
/// نوع `document` ويطبق المضيف إعادة الكتابة وحدها.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn onyx_shields_decide_full(
    url: *const c_char,
    first_party_url: *const c_char,
    resource_type: *const c_char,
    ads_mode: c_int,
    custom_filters: *const c_char,
    method: *const c_char,
    use_cname: c_int,
    out: *mut c_char,
    out_cap: c_int,
    out_len: *mut c_int,
    mime_out: *mut c_char,
    mime_cap: c_int,
    name_out: *mut c_char,
    name_cap: c_int,
) -> c_int {
    let request = EngineRequest {
        tab: EngineTabId(0),
        url: unsafe { cstr(url) },
        first_party_url: unsafe { cstr(first_party_url) },
        resource_type: unsafe { cstr(resource_type) },
        is_navigation: false,
        ads_mode,
    };
    if ads_mode == 2 {
        return 0; // Allow: مرور بلا نسخ فلاتر/قفل (أعلاه)
    }
    let custom = unsafe { cstr(custom_filters) };
    let method = unsafe { cstr(method) };
    let (engine, resolver) = with_core(|core| core.shields_snapshot(&custom));
    let decision =
        BoundaryCore::decide_snapshot(&engine, &resolver, &request, &method, use_cname != 0);
    match decision {
        ShieldsDecision::Continue => 0,
        ShieldsDecision::Block => 1,
        ShieldsDecision::BlockUnknownRedirect(name) => {
            let _ = unsafe { write_out(&name, name_out, name_cap) };
            4
        }
        ShieldsDecision::Redirect(resource) => {
            if unsafe { write_out(resource.mime, mime_out, mime_cap) } < 0
                || unsafe { write_out(resource.name, name_out, name_cap) } < 0
            {
                return -2;
            }
            let n = unsafe { write_bytes_out(resource.body, out, out_cap) };
            if n < 0 {
                n
            } else {
                if !out_len.is_null() {
                    unsafe { *out_len = n };
                }
                2
            }
        }
        ShieldsDecision::Rewrite(rewritten) => {
            let n = unsafe { write_out(&rewritten, out, out_cap) };
            if n < 0 {
                n
            } else {
                if !out_len.is_null() {
                    unsafe { *out_len = n };
                }
                3
            }
        }
    }
}

/// GPC الفعّال من جسر privacy (C6-FIX-HOST/REVSEC-07):
/// المضيف لا يقرر بالمفتاح الخام بعد؛ يمرر مفتاح
/// المستخدم وسياسة مفروضة ثلاثية (0 إطفاء مفروض،
/// 1 تشغيل مفروض، غير ذلك لا سياسة) ويستهلك ناتج
/// `data_stage4::gpc_effective` (جسر
/// `onyx-rust-privacy`) للترويسة وحقن JS معًا، فإطفاء
/// المستخدم يعمل بلا سياسة والسياسة تحسم إن وُجدت.
/// لا مصدر سياسة في المضيف بعد فيمرر -1؛ عند وصوله
/// يمرر 0/1 هنا بلا تغيير في منطق القرار.
#[no_mangle]
pub unsafe extern "C" fn onyx_gpc_effective(user_enabled: c_int, policy: c_int) -> c_int {
    let policy = match policy {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    crate::data_stage4::gpc_effective(user_enabled != 0, policy) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn onyx_injection_js(
    host: *const c_char,
    gpc: c_int,
    cosmetic: c_int,
    custom_filters: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    // بوابة حقن: لا GPC ولا تجميل = لا سكربت، بلا نسخ
    // فلاتر ولا قفل ولا بناء JS علامة وحيدة لكل إطار.
    if gpc == 0 && cosmetic == 0 {
        return unsafe { write_out("", out, cap) };
    }
    let host = unsafe { cstr(host) };
    let custom = unsafe { cstr(custom_filters) };
    let (engine, _resolver) = with_core(|core| core.shields_snapshot(&custom));
    let js = engine.injection_js(&host, gpc != 0, cosmetic != 0);
    unsafe { write_out(&js, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_note_blocked(site_host: *const c_char, url: *const c_char) -> i64 {
    let host = unsafe { cstr(site_host) };
    let url = unsafe { cstr(url) };
    with_core(|core| core.note_blocked(&host, &url))
}

/// كـ[`onyx_note_blocked`] بنوع قسم لوحة Shields
/// (موجة 15ب؛ رموز `BlockedKind::code`: 0 إعلانات،
/// 1 سكربتات، 2 بصمة، 3 كوكيز، 4 HTTPS). القرار
/// يُسجَّل في سجل لوحة الموقع وعدّاده الكلي معًا.
#[no_mangle]
pub unsafe extern "C" fn onyx_note_blocked_kind(
    site_host: *const c_char,
    url: *const c_char,
    kind: c_int,
) -> i64 {
    let host = unsafe { cstr(site_host) };
    let url = unsafe { cstr(url) };
    with_core(|core| {
        core.note_blocked_kind(
            &host,
            &url,
            onyx_rust_shields::panel::BlockedKind::from_code(kind),
        )
    })
}

/// بيانات لوحة Shields لموقع بصيغة TSV
/// (`ShieldsTabLog::to_tsv`: سطر عدّادات ثم إدخالات
/// التفاصيل) لرسم لوحة المضيف بالعدّادات/التفاصيل
/// الحقيقية بدل عدد وحيد (موجة 15ب). -2 تجاوز بفر
/// صريح كالعادة.
#[no_mangle]
pub unsafe extern "C" fn onyx_shields_panel_data(
    site_host: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let host = unsafe { cstr(site_host) };
    let tsv = with_core(|core| core.panel_tsv(&host));
    unsafe { write_out(&tsv, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_reset_site_count(site_host: *const c_char) {
    let host = unsafe { cstr(site_host) };
    with_core(|core| core.reset_site_count(&host));
}

#[no_mangle]
pub unsafe extern "C" fn onyx_site_blocked_count(site_host: *const c_char) -> i64 {
    let host = unsafe { cstr(site_host) };
    with_core(|core| core.site_blocked_count(&host) as i64)
}

/// رمز وضع كوكيز المضيف (`SiteShields.cookies`):
/// 0 عبر المواقع، 1 حجب كلي، 2 سماح.
fn cookie_mode_from_int(cookie_mode: c_int) -> CookieBlockMode {
    match cookie_mode {
        1 => CookieBlockMode::Blocked,
        2 => CookieBlockMode::Allow,
        _ => CookieBlockMode::CrossSiteBlocked,
    }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_strip_cookie(
    url: *const c_char,
    first_party_url: *const c_char,
    cookie_mode: c_int,
) -> c_int {
    strip_cookie_header(
        &unsafe { cstr(url) },
        &unsafe { cstr(first_party_url) },
        cookie_mode_from_int(cookie_mode),
    ) as c_int
}

/// تطبيق فلتر `Set-Cookie` (موجة 14د) على ترويسات
/// ردّ CEF الفعلية (موجة 15ب): المضيف يجمع كل
/// ترويسات `Set-Cookie` من `CefResponse` مفصولة
/// بأسطر، ويطبّق الباقي في `kept_out` (مفصولًا
/// بأسطر) على قرار `CanSaveCookie` لكل كوكي،
/// وأسماء المسقَطة في `dropped_out` للوحة. يعيد عدد
/// المسقَطة، أو -2 تجاوز بفر صريح (المضيف عندها
/// يرفض الحفظ مغلقًا ويسجّل، لا يمرّر بلا فلتر).
/// كوكي CHIPS ‏`Partitioned+Secure` تمرّ عبر
/// المواقع بقرار `crates/shields::cookies` نفسه —
/// المرشح الأعمى القديم كان يسقطها مع البقية.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn onyx_filter_set_cookie_headers(
    url: *const c_char,
    first_party_url: *const c_char,
    cookie_mode: c_int,
    headers_nl: *const c_char,
    kept_out: *mut c_char,
    kept_cap: c_int,
    dropped_out: *mut c_char,
    dropped_cap: c_int,
) -> c_int {
    let headers: Vec<String> = unsafe { cstr(headers_nl) }
        .lines()
        .map(str::to_string)
        .collect();
    let filter = filter_set_cookie_headers(
        &unsafe { cstr(url) },
        &unsafe { cstr(first_party_url) },
        cookie_mode_from_int(cookie_mode),
        &headers,
    );
    if unsafe { write_out(&filter.kept.join("\n"), kept_out, kept_cap) } < 0
        || unsafe { write_out(&filter.dropped_names.join("\n"), dropped_out, dropped_cap) } < 0
    {
        return -2;
    }
    filter.dropped_names.len() as c_int
}

#[no_mangle]
pub unsafe extern "C" fn onyx_https_upgrade(
    url: *const c_char,
    https_mode: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let mode = match https_mode {
        0 => HttpsUpgradeMode::StrictMode,
        2 => HttpsUpgradeMode::DisabledMode,
        _ => HttpsUpgradeMode::StandardMode,
    };
    match https_upgrade(&unsafe { cstr(url) }, mode) {
        Some(upgraded) => unsafe { write_out(&upgraded, out, cap) },
        None => -1,
    }
}
