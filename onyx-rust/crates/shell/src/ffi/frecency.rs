//! FFI بلاطات NTP «الأكثر زيارة»: نص `history.txt`
//! وروابط محجوبة داخلًا، وTSV ‏`title\turl` مرتب
//! خارجًا بقرار [`crate::frecency`] المختبر. المضيف
//! لا يقرأ التاريخ ولا يستدعي هذا لنافذة خاصة.

use std::ffi::{c_char, c_int};

use super::common::{alloc_out, cstr};

/// سقف خرج البلاطات: 12 بلاطة بعنوان/رابط محدودين
/// أصلًا؛ 64KiB أضعاف أي خرج واقعي، وفوقه فشل معلن.
pub const FRECENCY_MAX_BYTES: usize = 64 << 10;

/// يرتب بلاطات الأكثر زيارة. يعيد مؤشر TSV يحرره
/// المضيف بـ`onyx_link_free(ptr, len)`؛ الفشل مؤشر
/// فارغ وحالة صريحة في `status_out`.
#[no_mangle]
pub unsafe extern "C" fn onyx_ntp_frecency_tiles_alloc(
    history_text: *const c_char,
    blocked_text: *const c_char,
    now_unix: i64,
    limit: c_int,
    len_out: *mut i64,
    status_out: *mut c_int,
) -> *mut c_char {
    let history = unsafe { cstr(history_text) };
    let blocked = unsafe { cstr(blocked_text) };
    let limit = if limit < 0 { 0 } else { limit as usize };
    let tiles = crate::frecency::frecency_tiles(&history, &blocked, now_unix, limit);
    let mut out = String::new();
    for t in &tiles {
        out.push_str(&t.title);
        out.push('\t');
        out.push_str(&t.url);
        out.push('\n');
    }
    unsafe { alloc_out(&out, FRECENCY_MAX_BYTES, len_out, status_out) }
}
