use std::ffi::{c_char, c_int, CStr};
use std::sync::Mutex;

use crate::boundary_core::BoundaryCore;

static CORE: Mutex<Option<BoundaryCore>> = Mutex::new(None);
pub(super) fn with_core<R>(f: impl FnOnce(&mut BoundaryCore) -> R) -> R {
    let mut guard = CORE.lock().unwrap_or_else(|e| e.into_inner());
    let core = guard.get_or_insert_with(BoundaryCore::default);
    f(core)
}

pub(super) unsafe fn cstr(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}
pub(super) unsafe fn write_out(text: &str, out: *mut c_char, cap: c_int) -> c_int {
    if out.is_null() || cap <= 0 {
        return -1;
    }
    let bytes = text.as_bytes();
    // S7-15: لا اقتطاع صامت؛ -2 تعني تجاوز البفر صراحة.
    if bytes.len() >= cap as usize {
        return -2;
    }
    let n = bytes.len();
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out as *mut u8, n);
        *out.add(n) = 0;
    }
    n as c_int
}

/// سقف صريح لخرج حقن التنقّل الديناميكي (TF-05):
/// فلاتر مستخدم كبيرة تتجاوز بفر 64KiB القديم فتُحقن
/// كاملة حتى هذا السقف، وفوقه فشل معلن -2 لا صمت ولا
/// قصّ. 64MiB أضعاف أي قائمة تجميل واقعية لموقع واحد.
pub const LINK_NAVIGATION_MAX_BYTES: usize = 64 << 20;
/// سقف صريح لخرج قصّ التاريخ الديناميكي (TF-06):
/// التطبيع يمدد أسطر الرابط-وحده، فلا بفر مشتق من حجم
/// الداخل؛ فوق السقف فشل معلن والمضيف يبقي أسطره.
pub const LINK_HISTORY_PRUNE_MAX_BYTES: usize = 256 << 20;

/// تخصيص خرج ديناميكي يملكه Rust ويحرره المضيف بـ
/// [`onyx_link_free`] بنفس الطول. فارغ صالح = مؤشر غير
/// فارغ بطول 0؛ الفشل = مؤشر فارغ وحالة صريحة
/// (-2 فوق السقف، -1 تخصيص/طول غير صالح).
pub(super) unsafe fn alloc_out(
    text: &str,
    max_bytes: usize,
    len_out: *mut i64,
    status_out: *mut c_int,
) -> *mut c_char {
    let set = |len: i64, status: c_int| unsafe {
        if !len_out.is_null() {
            *len_out = len;
        }
        if !status_out.is_null() {
            *status_out = status;
        }
    };
    if text.len() > max_bytes || text.len() > i64::MAX as usize - 1 {
        set(0, -2);
        return std::ptr::null_mut();
    }
    let mut buf: Vec<u8> = Vec::new();
    if buf.try_reserve_exact(text.len() + 1).is_err() {
        set(0, -1);
        return std::ptr::null_mut();
    }
    buf.extend_from_slice(text.as_bytes());
    buf.push(0);
    let len = text.len() as i64;
    let ptr = Box::leak(buf.into_boxed_slice()).as_mut_ptr() as *mut c_char;
    set(len, 0);
    ptr
}

/// تحرير خرج [`alloc_out`] بنفس الطول الذي أُعيد معه.
/// فارغ آمن؛ طول سالب لا يحرر شيئًا (عقد المضيف أن
/// يمرر الطول المعاد حرفيًا).
#[no_mangle]
pub unsafe extern "C" fn onyx_link_free(ptr: *mut c_char, len: i64) {
    if ptr.is_null() || len < 0 {
        return;
    }
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr as *mut u8, len as usize + 1) };
    drop(unsafe { Box::from_raw(slice as *mut [u8]) });
}
