use std::ffi::{c_char, c_int};

use crate::omnibox::resolve_input;
use crate::profile::SearchEngine;

use super::common::{cstr, write_out};
use super::permissions::percent_encode;

/// تفسير شريط العنوان بمنطق omnibox.rs المختبر (إصلاح R-05)
/// مع محرك بحث البروفايل.
#[no_mangle]
pub unsafe extern "C" fn onyx_resolve_input(
    input: *const c_char,
    search_engine: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let input = unsafe { cstr(input) };
    let engine = SearchEngine::from_id(&unsafe { cstr(search_engine) });
    let target = resolve_input(&input);
    let url = match &target {
        crate::omnibox::NavigationTarget::Search { query, .. } => {
            engine.search_url(&percent_encode(query))
        }
        other => other.display_url().to_string(),
    };
    unsafe { write_out(&url, out, cap) }
}

/// اقتراحات شريط العنوان من منطق `visual_parity` المختبر.
/// المدخلات: المكتوب، سجل `url\ttitle` بسطر لكل زيارة (الأقدم
/// أولًا)، إشارات `title\turl`. المخرجات أسطر `kind\ttitle\turl`
/// ‏(kind: typed/history/bookmark/internal/search). لا شبكة هنا
/// إطلاقًا: لا اقتراحات بحث ولا خدمة/خوادم خارجية لها
/// (انحراف معلن، SPEC بند 39)، فالكتابة قبل Enter صفر
/// طلبات، والبحث بعد Enter للمحرك المختار فقط.
#[no_mangle]
pub unsafe extern "C" fn onyx_omnibox_suggestions(
    query: *const c_char,
    history_tsv: *const c_char,
    bookmarks_tsv: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        onyx_omnibox_suggestions2(
            query,
            history_tsv,
            bookmarks_tsv,
            std::ptr::null(),
            out,
            cap,
        )
    }
}

/// كالسابق مع تبويبات مفتوحة `title\turl\tindex` بسطر لكل
/// تبويب؛ المخرجات `kind\ttitle\turl\ttab_index`.
#[no_mangle]
pub unsafe extern "C" fn onyx_omnibox_suggestions2(
    query: *const c_char,
    history_tsv: *const c_char,
    bookmarks_tsv: *const c_char,
    open_tabs_tsv: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let query = unsafe { cstr(query) };
    let parse = |text: String| -> Vec<(String, String)> {
        text.lines()
            .filter_map(|line| {
                let (a, b) = line.split_once('\t')?;
                Some((a.to_string(), b.to_string()))
            })
            .collect()
    };
    let history = parse(unsafe { cstr(history_tsv) });
    let bookmarks = parse(unsafe { cstr(bookmarks_tsv) });
    let internal: Vec<(String, String)> = [
        ("Settings الإعدادات", "onyx://settings"),
        ("History السجل", "onyx://history"),
        ("Bookmarks الإشارات", "onyx://bookmarks"),
        ("Downloads التنزيلات", "onyx://downloads"),
        ("Passwords كلمات المرور", "onyx://passwords"),
        ("Extensions الإضافات", "onyx://extensions"),
        ("Wallet المحفظة", "onyx://wallet"),
        ("News الأخبار", "onyx://news"),
        ("Playlist قائمة التشغيل", "onyx://playlist"),
        ("ONYX Assistant مساعد ONYX", "onyx://leo"),
        ("Sync المزامنة", "onyx://sync"),
        ("Version الإصدار", "onyx://version"),
        (
            "Keyboard shortcuts اختصارات لوحة المفاتيح",
            "onyx://shortcuts",
        ),
        ("Permissions أذونات المواقع", "onyx://permissions"),
        ("Services خدمات ONYX", "onyx://services"),
        ("Clear data مسح بيانات التصفح", "onyx://clear-data"),
        ("Host surfaces أسطح المضيف", "onyx://host-surfaces"),
    ]
    .iter()
    .map(|(t, u)| (t.to_string(), u.to_string()))
    .collect();
    let open_tabs: Vec<(String, String, i32)> = if open_tabs_tsv.is_null() {
        Vec::new()
    } else {
        unsafe { cstr(open_tabs_tsv) }
            .lines()
            .filter_map(|line| {
                let mut f = line.split('\t');
                let title = f.next()?.to_string();
                let url = f.next()?.to_string();
                let index: i32 = f.next()?.parse().ok()?;
                Some((title, url, index))
            })
            .collect()
    };
    // TEAM9/VIS-12: خاصة بنيويًا بلا سجل/إشارات:
    // history_tsv فارغ sentinel من مدخل الخاصة
    // وحده (انظر onyx_omnibox_suggestions_private)
    // فيُستدعى منطق الخاصة الذي لا يستقبلهما أصلًا.
    let suggestions = if history_tsv.is_null() {
        crate::visual_parity::omnibox_suggestions_private(&query, &internal, &open_tabs)
    } else {
        crate::visual_parity::omnibox_suggestions_with_tabs(
            &query, &history, &bookmarks, &internal, &open_tabs,
        )
    };
    let mut text = String::new();
    for s in suggestions {
        let kind = match s.kind {
            crate::visual_parity::SuggestionKind::Typed => "typed",
            crate::visual_parity::SuggestionKind::History => "history",
            crate::visual_parity::SuggestionKind::Bookmark => "bookmark",
            crate::visual_parity::SuggestionKind::Internal => "internal",
            crate::visual_parity::SuggestionKind::Search => "search",
            crate::visual_parity::SuggestionKind::OpenTab => "tab",
        };
        let clean = |v: &str| v.replace(['\t', '\n'], " ");
        text.push_str(&format!(
            "{kind}\t{}\t{}\t{}\n",
            clean(&s.title),
            clean(&s.url),
            s.tab_index
        ));
    }
    unsafe { write_out(&text, out, cap) }
}

/// اقتراحات نافذة خاصة (VIS-12): لا معامل سجل ولا
/// إشارات في التوقيع نفسه، فلا تسرب بقراءة كود؛
/// تبويبات النافذة نفسها وصفحات داخلية وبحث فقط.
/// المضيف الخاص ينادي هذه لا العامة.
#[no_mangle]
pub unsafe extern "C" fn onyx_omnibox_suggestions_private(
    query: *const c_char,
    open_tabs_tsv: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    unsafe {
        onyx_omnibox_suggestions2(
            query,
            std::ptr::null(),
            std::ptr::null(),
            open_tabs_tsv,
            out,
            cap,
        )
    }
}

// ---------- مرحلتا 4 و5: صفحات وأفعال وأذونات وإضافات ----------
