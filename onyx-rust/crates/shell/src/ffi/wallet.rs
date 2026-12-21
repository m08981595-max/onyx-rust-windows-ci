use std::ffi::{c_char, c_int};

use super::common::{alloc_out, cstr, write_out};


fn wallet_meta(outcome: &crate::host_gates::WalletHostOutcome) -> String {
    format!(
        "action\t{}\ngate\t{}\nreason\t{}\norigin\t{}\nmethod\t{}\npending_id\t{}\nbrowser_id\t{}\n",
        outcome.action,
        outcome.gate.label(),
        outcome.reason,
        outcome.origin,
        outcome.method,
        outcome.pending_id,
        outcome.browser_id
    )
}

/// سكربت حقن مزوّد EIP-1193/6963 لإطار رئيسي
/// بأصل آمن، أو فارغ بسبب صريح في meta.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_provider_js(
    profile_dir: *const c_char,
    url: *const c_char,
    is_main_frame: c_int,
    is_private: c_int,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let outcome = crate::host_gates::wallet_injection(
        std::path::Path::new(&dir),
        &url,
        is_main_frame != 0,
        is_private != 0,
    );
    let meta = format!(
        "gate\t{}\nreason\t{}\norigin\t{}\n",
        outcome.gate.label(),
        outcome.reason,
        outcome.origin
    );
    if unsafe { write_out(&meta, meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.js, 64 * 1024, len_out, status_out) }
}

/// طلب مزوّد من صفحة (معرّف وطريقة فقط؛ params
/// لا تغادر الصفحة). الخرج JS رد أو فارغ مع
/// `action=prompt` وpending_id لنافذة الموافقة.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_request(
    profile_dir: *const c_char,
    url: *const c_char,
    browser_id: i64,
    page_request_id: i64,
    method: *const c_char,
    is_private: c_int,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let method = unsafe { cstr(method) };
    let path = std::path::Path::new(&dir);
    let address = crate::pages_stage45::unlocked_wallet_address(path);
    let outcome = crate::host_gates::wallet_host_request(
        path,
        &url,
        browser_id,
        page_request_id.max(0) as u64,
        &method,
        is_private != 0,
        address.as_deref(),
        crate::pages_stage45::wallet_exists(path),
    );
    if unsafe { write_out(&wallet_meta(&outcome), meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.js, 64 * 1024, len_out, status_out) }
}

/// حسم موافقة أصل من نافذة المضيف؛ كلمة مرور
/// اختيارية لفتح محفظة مقفلة قبل الموافقة،
/// تُستعمل هنا ولا تُحفظ ولا تُسجَّل.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_resolve(
    profile_dir: *const c_char,
    pending_id: i64,
    decision: *const c_char,
    password: *const c_char,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let decision = unsafe { cstr(decision) };
    let mut password = unsafe { cstr(password) };
    let path = std::path::Path::new(&dir);
    let mut address = crate::pages_stage45::unlocked_wallet_address(path);
    if address.is_none() && decision.starts_with("approve") && !password.is_empty() {
        address = crate::pages_stage45::unlock_wallet(path, &password);
    }
    // تصفير نسختنا من كلمة المرور فور الاستعمال.
    password = "0".repeat(password.len());
    std::hint::black_box(&password);
    let outcome = crate::host_gates::wallet_host_resolve(
        path,
        pending_id.max(0) as u64,
        &decision,
        address.as_deref(),
        crate::pages_stage45::wallet_exists(path),
    );
    if unsafe { write_out(&wallet_meta(&outcome), meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.js, 64 * 1024, len_out, status_out) }
}

// ---------- TEAM12-WALLET: توقيع/RPC/إطار فرعي ----------
//
// نفس بروتوكول TEAM11 (خرج مخصص + meta TSV) مع
// حقول إضافية مرمزة percent حتى لا تكسر TSV:
// frame_id وprompt_summary وrpc_endpoint. الملخص
// ونقطة RPC للمضيف وحده ولا يُسجَّلان عنده أبدًا.

fn wallet_pct_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn wallet_sign_meta(outcome: &crate::wallet_signing::WalletSignOutcome) -> String {
    format!(
        "action\t{}\ngate\t{}\nreason\t{}\norigin\t{}\nmethod\t{}\npending_id\t{}\nbrowser_id\t{}\nframe_id\t{}\nprompt_kind\tsign\nprompt_summary\t{}\nrpc_endpoint\t{}\nrpc_id\t{}\n",
        outcome.action,
        outcome.gate.label(),
        outcome.reason,
        outcome.origin,
        outcome.method,
        outcome.pending_id,
        outcome.browser_id,
        wallet_pct_encode(&outcome.frame_id),
        wallet_pct_encode(&outcome.prompt_summary),
        wallet_pct_encode(&outcome.rpc_endpoint),
        outcome.rpc_id
    )
}

/// حقن مزوّد بقاعدة إطار فرعي Brave: نفس الأصل عن
/// الرئيسي الأعلى وحده، ومبهم/خاصة/غير آمن رفض.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_provider_js2(
    profile_dir: *const c_char,
    url: *const c_char,
    is_main_frame: c_int,
    main_frame_url: *const c_char,
    is_private: c_int,
    opaque_origin: c_int,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let main_frame_url = unsafe { cstr(main_frame_url) };
    let outcome = crate::wallet_signing::wallet_injection2(
        std::path::Path::new(&dir),
        &url,
        is_main_frame != 0,
        &main_frame_url,
        is_private != 0,
        opaque_origin != 0,
    );
    let meta = format!(
        "gate\t{}\nreason\t{}\norigin\t{}\n",
        outcome.gate.label(),
        outcome.reason,
        outcome.origin
    );
    if unsafe { write_out(&meta, meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.js, 64 * 1024, len_out, status_out) }
}

/// طلب مزوّد بقناة native منسوبة للإطار الطالب
/// (params JSON محدودة عند Rust). طرق التوقيع/RPC
/// لسطح TEAM12 وغيرها لمسار TEAM11 كما هو، والرد
/// يُنفَّذ في إطار الطلب نفسه عند المضيف.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_request2(
    profile_dir: *const c_char,
    url: *const c_char,
    browser_id: i64,
    frame_id: *const c_char,
    page_request_id: i64,
    method: *const c_char,
    params_json: *const c_char,
    is_private: c_int,
    tab_active: c_int,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let frame_id = unsafe { cstr(frame_id) };
    let method = unsafe { cstr(method) };
    let params_json = unsafe { cstr(params_json) };
    let path = std::path::Path::new(&dir);
    let page_id = page_request_id.max(0) as u64;
    if crate::wallet_signing::is_signing_or_rpc_method(&method) {
        let outcome = crate::wallet_signing::wallet_sign_request(
            path,
            &url,
            browser_id,
            &frame_id,
            page_id,
            &method,
            &params_json,
            is_private != 0,
            tab_active != 0,
        );
        if unsafe { write_out(&wallet_sign_meta(&outcome), meta_out, meta_cap) } < 0 {
            return std::ptr::null_mut();
        }
        return unsafe { alloc_out(&outcome.payload, 512 * 1024, len_out, status_out) };
    }
    let address = crate::pages_stage45::unlocked_wallet_address(path);
    let outcome = crate::host_gates::wallet_host_request(
        path,
        &url,
        browser_id,
        page_id,
        &method,
        is_private != 0,
        address.as_deref(),
        crate::pages_stage45::wallet_exists(path),
    );
    let meta = format!(
        "{}frame_id\t{}\nprompt_kind\tconnect\nprompt_summary\t\nrpc_endpoint\t\nrpc_id\t0\n",
        wallet_meta(&outcome),
        wallet_pct_encode(&frame_id)
    );
    if unsafe { write_out(&meta, meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.js, 512 * 1024, len_out, status_out) }
}

/// حسم موافقة توقيع من نافذة المضيف؛ كلمة مرور
/// اختيارية لفتح المحفظة، تُصفَّر هنا ولا تُسجَّل.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_sign_resolve(
    profile_dir: *const c_char,
    pending_id: i64,
    decision: *const c_char,
    password: *const c_char,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let decision = unsafe { cstr(decision) };
    let mut password = unsafe { cstr(password) };
    let outcome = crate::wallet_signing::wallet_sign_resolve(
        std::path::Path::new(&dir),
        pending_id.max(0) as u64,
        &decision,
        &password,
    );
    password = "x".repeat(password.len());
    std::hint::black_box(&password);
    if unsafe { write_out(&wallet_sign_meta(&outcome), meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.payload, 512 * 1024, len_out, status_out) }
}

/// نتيجة RPC نفذه المضيف بشبكة Chromium؛ التحقق
/// والخطوة التالية في Rust وحده.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_wallet_rpc_result(
    profile_dir: *const c_char,
    rpc_id: i64,
    http_status: i64,
    body: *const c_char,
    truncated: c_int,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let dir = unsafe { cstr(profile_dir) };
    let body = unsafe { cstr(body) };
    let outcome = crate::wallet_signing::wallet_rpc_result(
        std::path::Path::new(&dir),
        rpc_id.max(0) as u64,
        http_status,
        &body,
        truncated != 0,
    );
    if unsafe { write_out(&wallet_sign_meta(&outcome), meta_out, meta_cap) } < 0 {
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&outcome.payload, 512 * 1024, len_out, status_out) }
}
