use std::ffi::{c_char, c_int};

use super::common::{
    alloc_out, cstr, write_out, LINK_HISTORY_PRUNE_MAX_BYTES, LINK_NAVIGATION_MAX_BYTES,
};

// TEAM9: الحالة العالمية في integration.rs حتى
// تراها صفحة host-surfaces نفسها (مصدر واحد).
pub(super) fn with_integration<R>(f: impl FnOnce(&mut crate::integration::Integration) -> R) -> R {
    crate::integration::with_global_integration(f)
}

/// تنقّل رئيسي عبر LinkRuntime: إعدادات موقع محسومة
/// ثلاثية التجميل بصيغة تسلسل Rust (`site_fields`)،
/// وفلاتر مستخدم `filters.txt` تُزامن قبل الحقن فلا
/// تضيع، وglobals تجميل الكريت تسبق حقن Shields.
/// الخارج: JS الحقن في `out` (فارغ لموقع Shields مطفأة:
/// لا حقن إطلاقًا)، وبيانات `domain_blocking<TAB>gpc
/// <TAB>psst_count` في `meta_out`. -2 تجاوز بفر صريح.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_link_navigation(
    host: *const c_char,
    url: *const c_char,
    site_fields: *const c_char,
    shields_default_enabled: c_int,
    gpc_user_enabled: c_int,
    gpc_policy: c_int,
    custom_filters: *const c_char,
    out: *mut c_char,
    cap: c_int,
    meta_out: *mut c_char,
    meta_cap: c_int,
) -> c_int {
    let (js, meta) = navigation_outcome(
        host,
        url,
        site_fields,
        shields_default_enabled,
        gpc_user_enabled,
        gpc_policy,
        custom_filters,
        std::ptr::null(),
    );
    let meta_n = unsafe { write_out(&meta, meta_out, meta_cap) };
    if meta_n < 0 {
        return meta_n;
    }
    unsafe { write_out(&js, out, cap) }
}

/// تحليل token جلسة farbling من المضيف (موجة 15ب):
/// 32 حرف hex = 16 بايت. فارغ/فاسد/صفري = `None`
/// فيرجع LinkRuntime لtoken جلسته الاحتياطي، لا صفر.
pub(super) fn parse_farbling_token_hex(text: &str) -> Option<onyx_rust_shields::FarblingToken> {
    let text = text.trim();
    if text.len() != 32 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let hi = u64::from_str_radix(&text[..16], 16).ok()?;
    let lo = u64::from_str_radix(&text[16..], 16).ok()?;
    (hi != 0 || lo != 0).then_some(onyx_rust_shields::FarblingToken([hi, lo]))
}

/// حساب تنقّل واحد مشترك بين صيغة البفر وصيغة
/// التخصيص الديناميكي: لا إعادة حساب عند تجاوز حجم،
/// فلا أثر جانبي مكرر في LinkRuntime.
/// `farbling_token_hex` token جلسة المضيف (موجة 15ب؛
/// فارغ = احتياطي LinkRuntime).
#[allow(clippy::too_many_arguments)]
fn navigation_outcome(
    host: *const c_char,
    url: *const c_char,
    site_fields: *const c_char,
    shields_default_enabled: c_int,
    gpc_user_enabled: c_int,
    gpc_policy: c_int,
    custom_filters: *const c_char,
    farbling_token_hex: *const c_char,
) -> (String, String) {
    let host = unsafe { cstr(host) };
    let url = unsafe { cstr(url) };
    let site_fields = unsafe { cstr(site_fields) };
    let custom = unsafe { cstr(custom_filters) };
    let policy = match gpc_policy {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };
    let token = parse_farbling_token_hex(&unsafe { cstr(farbling_token_hex) });
    let outcome = with_integration(|integration| {
        integration.navigation_with_token(
            &host,
            &url,
            &site_fields,
            shields_default_enabled != 0,
            gpc_user_enabled != 0,
            policy,
            &custom,
            token,
        )
    });
    let meta = format!(
        "{}\t{}\t{}",
        outcome.domain_blocking,
        outcome.gpc_header.is_some() as c_int,
        outcome.psst_rules.len()
    );
    (outcome.injection_js, meta)
}

/// TF-05: تنقّل بخرج ديناميكي بدل بفر المضيف الثابت
/// 64KiB الذي كان يفشل صامتًا مع فلاتر كبيرة. يعيد
/// مؤشر JS يحرره المضيف بـ`onyx_link_free(ptr, len)`
/// بعد نسخه، وطوله في `len_out` وحالته في
/// `status_out` (0 نجاح، -2 فوق سقف 64MiB، -1 فشل
/// تخصيص/بيانات). الفشل مؤشر فارغ صريح يسجله المضيف
/// `INJECTION_FFI_FAILED`، لا غياب حقن بلا أثر.
#[allow(clippy::too_many_arguments)]
#[no_mangle]
pub unsafe extern "C" fn onyx_link_navigation_alloc(
    host: *const c_char,
    url: *const c_char,
    site_fields: *const c_char,
    shields_default_enabled: c_int,
    gpc_user_enabled: c_int,
    gpc_policy: c_int,
    custom_filters: *const c_char,
    farbling_token_hex: *const c_char,
    len_out: *mut i64,
    meta_out: *mut c_char,
    meta_cap: c_int,
    status_out: *mut c_int,
) -> *mut c_char {
    let (js, meta) = navigation_outcome(
        host,
        url,
        site_fields,
        shields_default_enabled,
        gpc_user_enabled,
        gpc_policy,
        custom_filters,
        farbling_token_hex,
    );
    if unsafe { write_out(&meta, meta_out, meta_cap) } < 0 {
        unsafe {
            if !len_out.is_null() {
                *len_out = 0;
            }
            if !status_out.is_null() {
                *status_out = -1;
            }
        }
        return std::ptr::null_mut();
    }
    unsafe { alloc_out(&js, LINK_NAVIGATION_MAX_BYTES, len_out, status_out) }
}

/// تبويب جديد عبر نموذج عدّاد NTP المترجم
/// (`register_ntp_view`) بدل `ntp_views % 4` عند
/// المضيف: عدّاد المضيف المحفوظ يُزامن قبل الحدث،
/// ويعيد فهرس الخلفية ويكتب العدّاد الجديد في
/// `out_views` ليحفظه المضيف كما الآن.
#[no_mangle]
pub unsafe extern "C" fn onyx_link_new_tab(
    ntp_views: i64,
    background_index: c_int,
    now_micros: i64,
    out_views: *mut i64,
) -> c_int {
    let (bg, views) = with_integration(|integration| {
        integration.new_tab(
            ntp_views.max(0) as u64,
            background_index.max(0) as usize,
            now_micros,
        )
    });
    if !out_views.is_null() {
        unsafe { *out_views = views as i64 };
    }
    bg as c_int
}

/// TEAM15: إظهار ودجت Talk على NTP لبروفايل على
/// القرص بقرار الخدمة من حقلي TEAM14 المحفوظين
/// (`brave.new_tab_page.show_together` وسياسة
/// التعطيل): 1 ظاهر، 0 مخفي. سطح المضيف الحالي
/// لا يناديه بعد (ملكية المضيف)؛ صفحة التبويب
/// الجديد في shell تستعمل القرار نفسه.
#[no_mangle]
pub unsafe extern "C" fn onyx_talk_ntp_visible(profile_dir: *const c_char) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    c_int::from(crate::service_fields::talk_widget_visible_for_dir(
        std::path::Path::new(&dir),
    ))
}

/// TEAM16: حدث قرار بحث/Talk/حساب واحد للمضيف الحي
/// CEF (`cef_ffi::cef_service_event`): خرج TSV فيه
/// `action`/`gate`/`reason` دائمًا، وفشل مغلق عند
/// حدث مجهول أو حقول فاسدة. `remote_url` وحده يحمل
/// استعلام البحث حين تجيز البوابات الإرسال؛ على
/// المضيف ألا يسجّله أبدًا.
#[no_mangle]
pub unsafe extern "C" fn onyx_cef_service_event(
    event: *const c_char,
    fields: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let event = unsafe { cstr(event) };
    let fields = unsafe { cstr(fields) };
    let tsv = crate::cef_ffi::cef_service_event(&event, &fields);
    unsafe { write_out(&tsv, out, cap) }
}

/// wave9-C: حدث مضيف CEF حقيقي (فتح بروفايل/إنشاء
/// نافذة/تبويب جديد/تفعيل/تنقّل مكتمل/إغلاق تبويب/
/// إغلاق نافذة/خروج) يصل خدمات البروفايل عبر
/// `LinkedCrates::on_host_event` على نسخة التكامل
/// العالمية نفسها التي تخدم التنقّل/التبويب الجديد،
/// فلا حالة ثانية تتفرع. `fields` TSV بحسب الحدث
/// (عقدها في `link_crates.rs`)، والخرج أسطر
/// `key\tvalue` فيها `action`/`gate` دائمًا وبلا
/// رابط/مسار؛ حدث مجهول فشل مغلق معلن في الخرج.
#[no_mangle]
pub unsafe extern "C" fn onyx_linked_crates_event(
    event: *const c_char,
    fields: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let event = unsafe { cstr(event) };
    let fields = unsafe { cstr(fields) };
    let parts: Vec<&str> = if fields.is_empty() {
        Vec::new()
    } else {
        fields.split('\t').collect()
    };
    let rows = with_integration(|integration| {
        integration
            .link_mut()
            .linked_mut()
            .on_host_event(&event, &parts)
    });
    let mut tsv = String::new();
    for (key, value) in rows {
        // قيمة فيها تاب/سطر تكسر البروتوكول؛ تُعقَّم
        // هنا عند الحد لا عند كل خدمة.
        let clean: String = value
            .chars()
            .map(|c| {
                if c == '\t' || c == '\n' || c == '\r' {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        tsv.push_str(key);
        tsv.push('\t');
        tsv.push_str(&clean);
        tsv.push('\n');
    }
    unsafe { write_out(&tsv, out, cap) }
}

/// بوابة إتمام تنزيل أعلنه CEF مكتملًا: لا إعلان إتمام
/// قبل بوابة LinkRuntime، وصورة مدعومة تُجرَّد IPTC
/// محليًا ثم يُرد للبوابة قبل الإعلان. الرموز:
/// 0 جاهز، 2 تجريد جارٍ (لا إعلان)، 3 الأعلى غير جاهز
/// (لا إعلان)، 5 جاهز بعد تجريد فعلي، 6 جاهز بعد
/// محاولة تجريد بلا إزالة/فشل معلن (كما الأصل يتمم
/// بأي حال، بلا ادعاء تجريد).
#[no_mangle]
pub unsafe extern "C" fn onyx_link_download_complete(
    profile_dir: *const c_char,
    host_download_id: i64,
    url: *const c_char,
    file_name: *const c_char,
    full_path: *const c_char,
) -> c_int {
    let profile_dir = unsafe { cstr(profile_dir) };
    let url = unsafe { cstr(url) };
    let file_name = unsafe { cstr(file_name) };
    let full_path = unsafe { cstr(full_path) };
    with_integration(|integration| {
        integration
            .download_complete(
                &profile_dir,
                host_download_id.max(0) as u32,
                &url,
                &file_name,
                &full_path,
            )
            .code()
    })
}

/// قصّ احتفاظ تاريخ عبر LinkRuntime بدل مرآة
/// `PruneHistoryLines` في C++: نص الأسطر داخلًا، والنص
/// المقصوص خارجًا بصيغة الأسطر نفسها، وعدد المقصوص في
/// `pruned_out`. -2 تجاوز بفر صريح (المضيف يبقي أسطره
/// ويسجل، لا قصّ صامت جزئي).
#[no_mangle]
pub unsafe extern "C" fn onyx_link_history_prune(
    text: *const c_char,
    now_unix: i64,
    retention_days_pref: c_int,
    out: *mut c_char,
    cap: c_int,
    pruned_out: *mut i64,
) -> c_int {
    let text = unsafe { cstr(text) };
    let (pruned_text, pruned) = with_integration(|integration| {
        integration.prune_history_text(&text, now_unix, retention_days_pref)
    });
    if !pruned_out.is_null() {
        unsafe { *pruned_out = pruned as i64 };
    }
    unsafe { write_out(&pruned_text, out, cap) }
}

/// TF-06: قصّ تاريخ بخرج ديناميكي بدل بفر المضيف
/// `text.size()+1024` الذي لا يتسع لتمدد تطبيع أسطر
/// الرابط-وحده الكثيرة، وبلا تحويل حجم إلى `int`.
/// يعيد مؤشر النص المقصوص يحرره المضيف
/// بـ`onyx_link_free(ptr, len)`، وطوله في `len_out`
/// وعدد المقصوص في `pruned_out` وحالته في
/// `status_out` (0 نجاح، -2 فوق سقف 256MiB، -1 فشل
/// تخصيص). الفشل مؤشر فارغ صريح: المضيف يبقي أسطره
/// ويسجل `HISTORY_PRUNE_FFI_FAILED` كما كان.
#[no_mangle]
pub unsafe extern "C" fn onyx_link_history_prune_alloc(
    text: *const c_char,
    now_unix: i64,
    retention_days_pref: c_int,
    len_out: *mut i64,
    pruned_out: *mut i64,
    status_out: *mut c_int,
) -> *mut c_char {
    let text = unsafe { cstr(text) };
    let (pruned_text, pruned) = with_integration(|integration| {
        integration.prune_history_text(&text, now_unix, retention_days_pref)
    });
    if !pruned_out.is_null() {
        unsafe { *pruned_out = pruned as i64 };
    }
    unsafe {
        alloc_out(
            &pruned_text,
            LINK_HISTORY_PRUNE_MAX_BYTES,
            len_out,
            status_out,
        )
    }
}

/// صفوف خدماتنا الخمس عشرة TSV ببواباتها الصريحة من
/// قرارات المستخدم في `stage7.txt` نفسها التي تقرأها
/// صفحة onyx://services (TF-10 `rows_with_decisions`):
/// وجهة بلا قرار DisabledByDecision، وتفعيل بلا
/// موافقة NeedsConsent (تظهر NeedsOwnService في TSV
/// بمعنى `shell_gate`)، ووجهة Brave مرفوضة. يستدعيه
/// المضيفان عند الإقلاع لملخص بوابات معلن.
#[no_mangle]
pub unsafe extern "C" fn onyx_link_services_rows(
    profile_dir: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let dir = unsafe { cstr(profile_dir) };
    let tsv = with_integration(|integration| {
        let rows = integration.services_rows_for_dir(std::path::Path::new(&dir));
        crate::integration::services_rows_tsv(&rows)
    });
    unsafe { write_out(&tsv, out, cap) }
}

/// TF-08 خطاف حد البروفايل عند FFI: عزل حالة التكامل
/// العابرة (LinkRuntime/تنزيلات/تهيئة خدمات). يستدعيه
/// المضيفان عند تدمير نافذة خاصة، فلا تحكم حالة
/// الخاصة بروفايلًا لاحقًا في العملية نفسها. الحدث
/// التالي يعيد مزامنة ما يحتاجه من المضيف/القرص.
#[no_mangle]
pub unsafe extern "C" fn onyx_link_reset_transient_state() {
    with_integration(|integration| integration.reset_transient_state());
}

/// إعادة تسمية زر المتجر لهويتنا (CORE-WEBSTORE-
/// RELABEL-SHELL + WSRR-01/02/09): النص والنطاق
/// مصدرهما الوحيد `crates/browser/src/crx_install.rs`
/// (`webstore_relabel_js` بنصوص لغات Brave الـ68
/// بهوية ONYX RUST وfallback الأصل، و`is_webstore_url`
/// بحواف نطاقه)؛ لا مرآة ثانية في shell تتباعد.
/// مكوّن مدمج كما الأصل: لا بوابة Shields، فالمضيف
/// يحقنه في تبويب المتجر وفي نافذة المدير الأصلي
/// (EXT-002) وفي الإطارات الفرعية ذات نطاق المتجر
/// حتى لو Shields مطفأة للموقع. رابط خارج النطاقين
/// يرجع فارغًا؛ لا http ولا نطاق مخادع.
pub(super) fn webstore_relabel_js_for_url(url: &str) -> &'static str {
    if onyx_rust_browser::crx_install::is_webstore_url(url) {
        onyx_rust_browser::crx_install::webstore_relabel_js()
    } else {
        ""
    }
}

/// FFI المضيف: هل الرابط نطاق متجر (قرار browser
/// نفسه)؟ يستعمله اعتراض المدير في المضيف بدل مرآة
/// بادئات C++ تتباعد عن حواف النطاق (WSRR-09).
#[no_mangle]
pub unsafe extern "C" fn onyx_is_webstore_url(url: *const c_char) -> c_int {
    let url = unsafe { cstr(url) };
    i32::from(onyx_rust_browser::crx_install::is_webstore_url(&url))
}

/// FFI المضيف: JS إعادة التسمية في `out` إن كان الرابط
/// صفحة متجر، و0 فارغًا لغيرها، و-2 تجاوز بفر صريح
/// (لا اقتطاع صامت) و-1 بفر غير صالح كما `write_out`.
#[no_mangle]
pub unsafe extern "C" fn onyx_webstore_relabel_js(
    url: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let url = unsafe { cstr(url) };
    let js = webstore_relabel_js_for_url(&url);
    if js.is_empty() {
        return 0;
    }
    unsafe { write_out(js, out, cap) }
}
