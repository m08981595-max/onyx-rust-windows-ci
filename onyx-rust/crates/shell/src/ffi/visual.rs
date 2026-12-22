use std::ffi::{c_char, c_int};
use std::sync::Mutex;

use super::common::{cstr, write_out};

/// إذن محدّث مكوّنات CEF لجلب CDM: 1 فقط بموافقة
/// وترخيص Widevine كافٍ (غير قائم اليوم فالنتيجة
/// 0)، و0 يعني تعطيل المحدّث عند إقلاع المضيف حتى
/// لا يُجلب CDM قبل الموافقة والترخيص (TEAM12).
#[no_mangle]
pub unsafe extern "C" fn onyx_drm_component_update_may_run(profile_dir: *const c_char) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    crate::host_gates::drm_plan_for_profile(std::path::Path::new(&dir), false)
        .component_update_may_run as c_int
}

/// جلسة سحب تبويب بالماوس (VIS-02) عند حد FFI:
/// ضغط/حركة/إفلات/إلغاء بمنطق `DragSession` النقي
/// نفسه؛ المضيف يغذّي إحداثيات ماوس حقيقية ومراكز
/// التبويبات، والإفلات يعيد ترتيبًا جديدًا TSV أو
/// فارغًا لنقرة. جلسة واحدة (ماوس واحد).
static DRAG_SESSION: Mutex<Option<crate::visual_parity::DragSession>> = Mutex::new(None);

#[no_mangle]
pub unsafe extern "C" fn onyx_tab_drag_press(from: c_int, x: c_int) {
    if from < 0 {
        return;
    }
    let mut guard = DRAG_SESSION.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(crate::visual_parity::DragSession::press(from as usize, x));
}

/// حركة سحب: `centers_csv` مراكز التبويبات بترتيب
/// العرض. يعيد 1 إن بدأ السحب فعلًا (تجاوز العتبة)
/// وموضع الهبوط في `out_insert`، وإلا 0.
#[no_mangle]
pub unsafe extern "C" fn onyx_tab_drag_move(
    x: c_int,
    centers_csv: *const c_char,
    rtl: c_int,
    out_insert: *mut c_int,
) -> c_int {
    let centers: Vec<i32> = unsafe { cstr(centers_csv) }
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let mut guard = DRAG_SESSION.lock().unwrap_or_else(|e| e.into_inner());
    let Some(session) = guard.as_mut() else {
        return 0;
    };
    session.on_move(x, &centers, rtl != 0);
    if !out_insert.is_null() {
        unsafe { *out_insert = session.insert_index as c_int };
    }
    session.dragging as c_int
}

/// إفلات سحب: `order_csv` ترتيب فهارس التبويبات
/// الحالي. خرج TSV بترتيب جديد إن كان سحبًا فعليًا،
/// وفارغ لنقرة (المضيف يفعّل كالمعتاد).
#[no_mangle]
pub unsafe extern "C" fn onyx_tab_drag_release(
    order_csv: *const c_char,
    pinned_count: c_int,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let order: Vec<usize> = unsafe { cstr(order_csv) }
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    let session = {
        let mut guard = DRAG_SESSION.lock().unwrap_or_else(|e| e.into_inner());
        guard.take()
    };
    let text = match session.and_then(|s| s.release(&order, pinned_count.max(0) as usize)) {
        Some(new_order) => new_order
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(","),
        None => String::new(),
    };
    unsafe { write_out(&text, out, cap) }
}

#[no_mangle]
pub unsafe extern "C" fn onyx_tab_drag_cancel() {
    let mut guard = DRAG_SESSION.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(session) = guard.take() {
        let _ = session.cancel();
    }
}

/// ملاءمة قائمة/لوحة لارتفاع النافذة (VIS-05):
/// يعيد الارتفاع المعروض ويكتب حاجة التمرير.
#[no_mangle]
pub unsafe extern "C" fn onyx_menu_fit(
    window_height: c_int,
    top_offset: c_int,
    content_height: c_int,
    bottom_margin: c_int,
    out_needs_scroll: *mut c_int,
) -> c_int {
    let (height, scroll) =
        crate::brave_layout::menu_fit(window_height, top_offset, content_height, bottom_margin);
    if !out_needs_scroll.is_null() {
        unsafe { *out_needs_scroll = scroll as c_int };
    }
    height
}

/// موضع قائمة سياق داكنة عند نقطة النقر (TEAM13)
/// بمنطق `visual_parity::menu_anchor`: RTL تنفتح
/// يسارًا وLTR يمينًا، انقلاب فوق النقر عند القاع،
/// وحبس داخل النافذة. يكتب x في `out_x` وy في
/// `out_y` بإحداثيات نافذة المضيف.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn onyx_menu_anchor(
    window_width: c_int,
    window_height: c_int,
    menu_width: c_int,
    menu_height: c_int,
    click_x: c_int,
    click_y: c_int,
    rtl: c_int,
    out_x: *mut c_int,
    out_y: *mut c_int,
) {
    let (x, y) = crate::visual_parity::menu_anchor(
        window_width,
        window_height,
        menu_width,
        menu_height,
        click_x,
        click_y,
        rtl != 0,
    );
    if !out_x.is_null() {
        unsafe { *out_x = x };
    }
    if !out_y.is_null() {
        unsafe { *out_y = y };
    }
}

/// ارتفاع صف القائمة الداكنة عند ضيق النافذة
/// (TEAM13) بمنطق `visual_parity::menu_row_height`:
/// انكماش معلن حتى يظهر كل أمر، لا قصّ آخر صف.
#[no_mangle]
pub unsafe extern "C" fn onyx_menu_row_height(
    rows: c_int,
    separators: c_int,
    available: c_int,
    chrome: c_int,
) -> c_int {
    crate::visual_parity::menu_row_height(
        rows.max(0) as usize,
        separators.max(0) as usize,
        available,
        chrome,
    )
}

/// عرض شريط العنوان وهامشه بمنطق Brave الحرفي
/// (VIS-10): يعيد العرض ويكتب الهامش لكل جهة.
#[no_mangle]
pub unsafe extern "C" fn onyx_location_bar_layout(
    toolbar_width: c_int,
    available: c_int,
    min_width: c_int,
    out_margin: *mut c_int,
) -> c_int {
    let (width, margin) =
        crate::brave_layout::location_bar_layout(toolbar_width, available, min_width);
    if !out_margin.is_null() {
        unsafe { *out_margin = margin };
    }
    width
}

/// عنقود أزرار شريط الأدوات المتجاوب (TEAM17) بمنطق
/// `brave_layout::toolbar_cluster`: بتات الأزرار
/// الاختيارية الظاهرة عند عرض النافذة حتى لا يُقصّ
/// العنوان/القائمة في RTL الضيّق.
#[no_mangle]
pub unsafe extern "C" fn onyx_toolbar_cluster(window_width: c_int) -> c_int {
    crate::brave_layout::toolbar_cluster(window_width)
}

/// FIX-C: عرض اللوحة الجانبية النسبي بمنطق
/// `brave_layout::sidebar_panel_width` المختبر.
#[no_mangle]
pub unsafe extern "C" fn onyx_sidebar_panel_width(window_width: c_int) -> c_int {
    crate::brave_layout::sidebar_panel_width(window_width)
}

/// عرض رقاقة مجموعة وقصّ اسمها المعلن (VIS-09).
#[no_mangle]
pub unsafe extern "C" fn onyx_group_chip_layout(
    name_width_px: c_int,
    max_width_px: c_int,
    out_truncated: *mut c_int,
) -> c_int {
    let (width, truncated) = crate::visual_parity::group_chip_layout(name_width_px, max_width_px);
    if !out_truncated.is_null() {
        unsafe { *out_truncated = truncated as c_int };
    }
    width
}

/// حداثة كاش favicon ‏7 أيام (VIS-03/CLOSE-08).
#[no_mangle]
pub unsafe extern "C" fn onyx_favicon_cache_fresh(fetched_unix: i64, now_unix: i64) -> c_int {
    crate::visual_parity::favicon_cache_fresh(fetched_unix, now_unix) as c_int
}
