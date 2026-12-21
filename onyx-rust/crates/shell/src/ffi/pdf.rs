use std::collections::HashMap;
use std::ffi::{c_char, c_int};
use std::sync::Mutex;

use crate::pdf_viewer;

use super::common::{cstr, write_out};

/// سلوك فتح PDF الثنائي من بروفايل المضيف:
/// 0 فتح داخل المتصفح (افتراضي الأصل)، 1 تنزيل.
/// المضيف يترجمه قبل التنقل إلى تفضيل Chromium
/// `plugins.always_open_pdf_externally`.
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_open_behavior(profile_dir: *const c_char) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    match crate::host_gates::pdf_open_behavior(std::path::Path::new(&dir)) {
        crate::gates::PdfOpenBehavior::OpenInBrowser => 0,
        crate::gates::PdfOpenBehavior::Download => 1,
    }
}

// ---------- TEAM14: قرار PDF للمضيف الرئيسي ----------
//
// أكواد ثابتة من `pdf_viewer::PdfHostDecision::code`:
// 0 فتح في العارض، 1 تنزيل، 2 مخطط محظور، 3 ليست
// PDF (مسار عادي)، -1 مدخل فاسد. 2 و-1 فشل مغلق:
// المضيف يلغي التنقل/الفعل ولا يفتح ولا ينزّل صامتًا.

fn pdf_behavior_for(profile_dir: &str) -> pdf_viewer::PdfOpenBehavior {
    match crate::host_gates::pdf_open_behavior(std::path::Path::new(profile_dir)) {
        crate::gates::PdfOpenBehavior::OpenInBrowser => pdf_viewer::PdfOpenBehavior::OpenInBrowser,
        crate::gates::PdfOpenBehavior::Download => pdf_viewer::PdfOpenBehavior::Download,
    }
}

/// حسم استجابة PDF عند المضيف الرئيسي بنوع المحتوى
/// و`Content-Disposition` وإعداد البروفايل الثنائي.
/// يُستدعى حيث يعرف المضيف نوع المحتوى فعلًا (استجابة
/// المورد)، لا بتخمين الامتداد.
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_decide_response(
    profile_dir: *const c_char,
    url: *const c_char,
    content_type: *const c_char,
    content_disposition: *const c_char,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let content_type = unsafe { cstr(content_type) };
    let disposition = unsafe { cstr(content_disposition) };
    pdf_viewer::decide_pdf_response(pdf_behavior_for(&dir), &url, &content_type, &disposition)
        .code()
}

/// بوابة فعل عارض: 0 عرض، 1 طباعة، 2 تنزيل الأصل،
/// 3 حفظ نسخة PDF. فعل مجهول = -1 فشل مغلق.
/// `requires_unlicensed_drm != 0` (حماية بلا ترخيص
/// عندنا) = 4 لكل فعل، لا عرض ولا طباعة ولا تنزيل.
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_decide_action(
    action: c_int,
    url: *const c_char,
    requires_unlicensed_drm: c_int,
) -> c_int {
    use pdf_viewer::PdfViewerAction;
    let action = match action {
        0 => PdfViewerAction::ViewDocument,
        1 => PdfViewerAction::PrintDocument,
        2 => PdfViewerAction::DownloadOriginal,
        3 => PdfViewerAction::SaveAsPdfCopy,
        _ => return -1,
    };
    let url = unsafe { cstr(url) };
    pdf_viewer::decide_pdf_action(action, &url, requires_unlicensed_drm != 0).code()
}

/// بوابة طباعة مستند PDF: 0 مسموح، 5 العارض غير
/// جاهز بعد (طباعة الآن تطبع هيكله لا المستند)،
/// 4 DRM بلا ترخيص، 2 مخطط محظور، -1 فاسد.
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_print_gate(
    url: *const c_char,
    viewer_ready: c_int,
    requires_unlicensed_drm: c_int,
) -> c_int {
    let url = unsafe { cstr(url) };
    pdf_viewer::decide_pdf_print(&url, viewer_ready != 0, requires_unlicensed_drm != 0).code()
}

/// رابط صفحة بعينها بمعاملات العارض الحالية في
/// الرابط نفسه: طول مكتوب، أو -1 مدخل فاسد/صفحة
/// خارج حد، أو -2 بفر صغير (لا قصّ صامت).
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_url_for_page(
    url: *const c_char,
    page: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let url = unsafe { cstr(url) };
    if page <= 0 {
        return -1;
    }
    let fragment = url.split_once('#').map(|(_, f)| f).unwrap_or("");
    let params = pdf_viewer::PdfViewerParams::parse_fragment(fragment);
    let Some(nav) = pdf_viewer::PdfPageNav::new(page as u32, 0) else {
        return -1;
    };
    let Some(next) = nav.url_for(&url, &params) else {
        return -1;
    };
    unsafe { write_out(&next, out, cap) }
}

/// عقد مفاتيح إقلاع المضيف (سطر لكل مفتاح
/// `name`/`name=value`): 0 سليم، 1 مفتاح قاتل
/// للعارض، 2 تعطيلات Drive غائبة، -1 مدخل فارغ.
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_host_switches_ok(switches: *const c_char) -> c_int {
    let text = unsafe { cstr(switches) };
    if text.trim().is_empty() {
        return -1;
    }
    match pdf_viewer::pdf_host_switches_ok(text.lines()) {
        Ok(()) => 0,
        Err("defect-pdf-host-disable-extensions-kills-viewer") => 1,
        Err(_) => 2,
    }
}

/// حالة بحث عارض لكل متصفح (تبويب) عند حد FFI:
/// المضيف يغذّي عدّ `CefFindHandler` هنا ويقرأ
/// الموضع النشط الملتف كما الأصل، بدل مرآة C++.
static PDF_FIND_SESSIONS: Mutex<Option<HashMap<c_int, pdf_viewer::PdfFindState>>> =
    Mutex::new(None);

fn pdf_find_sessions(
) -> std::sync::MutexGuard<'static, Option<HashMap<c_int, pdf_viewer::PdfFindState>>> {
    PDF_FIND_SESSIONS.lock().unwrap_or_else(|e| e.into_inner())
}

/// بدء/استبدال بحث متصفح: 0 مقبول، -1 استعلام
/// فاسد/متجاوز حد أو جلسات ممتلئة (فشل مغلق،
/// لا بحث بنص مقصوص ولا حالة بلا سقف).
#[no_mangle]
pub unsafe extern "C" fn onyx_pdf_find_begin(browser_id: c_int, query: *const c_char) -> c_int {
    let query = unsafe { cstr(query) };
    let Some(state) = pdf_viewer::PdfFindState::checked(&query) else {
        return -1;
    };
    let mut guard = pdf_find_sessions();
    let sessions = guard.get_or_insert_with(HashMap::new);
    if !sessions.contains_key(&browser_id) && sessions.len() >= pdf_viewer::MAX_PDF_FIND_SESSIONS {
        return -1;
    }
    sessions.insert(browser_id, state);
    0
}

/// نتيجة محرك البحث: يعيد الموضع النشط المضبوط
/// (0 بلا مطابقات)، أو -1 بلا جلسة لهذا المتصفح.
#[no_mangle]
pub extern "C" fn onyx_pdf_find_result(
    browser_id: c_int,
    count: c_int,
    active_ordinal: c_int,
) -> c_int {
    if count < 0 || active_ordinal < 0 {
        return -1;
    }
    let mut guard = pdf_find_sessions();
    let Some(state) = guard.as_mut().and_then(|s| s.get_mut(&browser_id)) else {
        return -1;
    };
    state.on_result(count as u32, active_ordinal as u32);
    state.active_ordinal as c_int
}

/// التالي (`forward != 0`)/السابق مع اللف: الموضع
/// الجديد، 0 بلا مطابقات، -1 بلا جلسة.
#[no_mangle]
pub extern "C" fn onyx_pdf_find_step(browser_id: c_int, forward: c_int) -> c_int {
    let mut guard = pdf_find_sessions();
    let Some(state) = guard.as_mut().and_then(|s| s.get_mut(&browser_id)) else {
        return -1;
    };
    let next = if forward != 0 {
        state.next_match()
    } else {
        state.previous_match()
    };
    next.map(|n| n as c_int).unwrap_or(0)
}

/// إنهاء جلسة بحث متصفح (إغلاق شريط/تبويب).
#[no_mangle]
pub extern "C" fn onyx_pdf_find_close(browser_id: c_int) {
    let mut guard = pdf_find_sessions();
    if let Some(sessions) = guard.as_mut() {
        sessions.remove(&browser_id);
    }
}
