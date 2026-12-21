use std::ffi::{c_char, c_int};

use crate::pages_stage6;
use crate::pages_stage7;

use super::common::{cstr, write_out};

#[no_mangle]
pub unsafe extern "C" fn onyx_stage45_page(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let html = crate::pages_stage45::render_page(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&html, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_stage45_action(
    page: *const c_char,
    profile_dir: *const c_char,
    query: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let log = crate::pages_stage45::handle_action(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &unsafe { cstr(query) },
    );
    unsafe { write_out(&log, out, cap) }
}

/// حد جسم POST لفعل صفحة داخلية (C6-INT-HOST): نماذج
/// الأسرار حقولها قصيرة (رئيسية/مفتاح/رسالة توقيع)،
/// و256KiB سخي لها وحاجز ذاكرة صريح في آن. المضيف
/// يفرض الحد نفسه قبل الاستدعاء؛ هنا حزام ثانٍ فلا
/// يعتمد الرفض على مضيف واحد.
pub(super) const INTERNAL_POST_BODY_MAX: usize = 256 * 1024;

/// `private` من المضيف وحده لا من النموذج: يُحذف أي
/// زوج `private` في الجسم (ولو مفتاحه مرمّزًا بالنسبة
/// المئوية) ثم تُلصق قيمة المضيف إن كانت النافذة
/// خاصة، فلا يستطيع نموذج مزوّر إخفاء الخاصة عن
/// `handle_action_body` ولا ادعاءها في عادية.
pub(super) fn body_with_host_private(body: &str, is_private: bool) -> String {
    let mut kept: Vec<&str> = body
        .split('&')
        .filter(|pair| {
            !pair.is_empty()
                && !crate::pages_stage45::url_decode(pair.split('=').next().unwrap_or(""))
                    .eq_ignore_ascii_case("private")
        })
        .collect();
    if is_private {
        kept.push("private=1");
    }
    kept.join("&")
}

/// قناة جسم POST لأفعال الصفحات الداخلية (C6-INT-HOST
/// لمرحلتي 4 و5، وC6-FIX-HOST لمرحلتي 6 و7 بعد وصول
/// `handle_action_body` عندهما من C6-FIX-S67): المضيف
/// يقرأ `CefRequest::GetPostData` ويمرر البايتات
/// بطولها الصريح وعلم الخاصة من عنده، فتصل معالج
/// الجسم وحده — القناة الوحيدة لأفعال الأسرار. الجسم
/// لا يُسجَّل هنا ولا عند المضيف؛ الخارج سطر رمز آمن
/// فقط. جسم فارغ/متجاوز/غير UTF-8/فيه NUL رفض مغلق
/// برمز، بلا تنفيذ وبلا سقوط لقناة query.
#[allow(clippy::too_many_arguments)]
unsafe fn action_body_dispatch(
    page: *const c_char,
    profile_dir: *const c_char,
    body: *const u8,
    body_len: c_int,
    is_private: c_int,
    out: *mut c_char,
    cap: c_int,
    handler: fn(&str, &std::path::Path, &str) -> String,
) -> c_int {
    if body_len <= 0 || body.is_null() {
        return unsafe { write_out("POST_BODY_REJECTED_EMPTY", out, cap) };
    }
    if body_len as usize > INTERNAL_POST_BODY_MAX {
        return unsafe { write_out("POST_BODY_TOO_LARGE", out, cap) };
    }
    let bytes = unsafe { std::slice::from_raw_parts(body, body_len as usize) };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return unsafe { write_out("POST_BODY_REJECTED_ENCODING", out, cap) };
    };
    if text.contains('\0') {
        return unsafe { write_out("POST_BODY_REJECTED_ENCODING", out, cap) };
    }
    let mut effective = body_with_host_private(text, is_private != 0);
    let log = handler(
        &unsafe { cstr(page) },
        std::path::Path::new(&unsafe { cstr(profile_dir) }),
        &effective,
    );
    // تصفير نسختنا من الجسم (فيه السر) بعد التنفيذ؛
    // نسخ Rust الداخلية الأخرى حدودها موثقة في C6-SEC.
    unsafe { effective.as_mut_vec() }.fill(0);
    unsafe { write_out(&log, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_stage45_action_body(
    page: *const c_char,
    profile_dir: *const c_char,
    body: *const u8,
    body_len: c_int,
    is_private: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        action_body_dispatch(
            page,
            profile_dir,
            body,
            body_len,
            is_private,
            out,
            cap,
            crate::pages_stage45::handle_action_body,
        )
    }
}

/// جسم POST لصفحات مرحلة 6 (استيراد كلمات المرور
/// `master`): نفس عقد مرحلتي 4 و5 حرفيًا.
#[no_mangle]
pub unsafe extern "C" fn onyx_stage6_action_body(
    page: *const c_char,
    profile_dir: *const c_char,
    body: *const u8,
    body_len: c_int,
    is_private: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        action_body_dispatch(
            page,
            profile_dir,
            body,
            body_len,
            is_private,
            out,
            cap,
            pages_stage6::handle_action_body,
        )
    }
}

/// جسم POST لصفحات مرحلة 7 (مفاتيح الترجمة/المساعد
/// وكلمة سر Sync): نفس العقد؛ المضيف لا يستدعي
/// `fetch_spec` بعد فعل سر (عقد C6-FIX-S67).
#[no_mangle]
pub unsafe extern "C" fn onyx_stage7_action_body(
    page: *const c_char,
    profile_dir: *const c_char,
    body: *const u8,
    body_len: c_int,
    is_private: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        action_body_dispatch(
            page,
            profile_dir,
            body,
            body_len,
            is_private,
            out,
            cap,
            pages_stage7::handle_action_body,
        )
    }
}
