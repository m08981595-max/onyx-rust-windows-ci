use super::*;

#[test]
fn stage6_stage7_post_body_ffi_private_and_secrets() {
    // C6-FIX-HOST: قناة جسم مرحلتي 6 و7 من الطرف
    // للطرف على مستوى FFI. خاصة بعلم المضيف رغم
    // private=0 مزوّرة تُرفض بلا أثر، ثم تنفيذ حقيقي
    // في عادية والسر غائب من الخرج ومن الملفات.
    let dir = std::env::temp_dir().join(format!("onyx-c6fixhost-ffi-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir_c = std::ffi::CString::new(dir.to_str().unwrap()).unwrap();
    let call = |ffi: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        *const u8,
        c_int,
        c_int,
        *mut c_char,
        c_int,
    ) -> c_int,
                page: &str,
                body: &[u8],
                is_private: c_int|
     -> String {
        let page_c = std::ffi::CString::new(page).unwrap();
        let mut buf = [0 as c_char; 256];
        let n = unsafe {
            ffi(
                page_c.as_ptr(),
                dir_c.as_ptr(),
                body.as_ptr(),
                body.len() as c_int,
                is_private,
                buf.as_mut_ptr(),
                buf.len() as c_int,
            )
        };
        assert!(n > 0, "ffi n={n}");
        String::from_utf8(buf[..n as usize].iter().map(|b| *b as u8).collect()).unwrap()
    };
    // مرحلة 6: استيراد كلمات مرور.
    let csv = dir.join("import.csv");
    std::fs::write(
        &csv,
        "name,url,username,password\nA,https://a.example,u,p1\n",
    )
    .unwrap();
    let body6 = format!(
        "action=passwords&confirm=1&private=0&path={}&master=c6fixhost-master-6",
        csv.to_str().unwrap()
    );
    assert_eq!(
        call(onyx_stage6_action_body, "import", body6.as_bytes(), 1),
        "STAGE6_PRIVATE_REJECTED"
    );
    assert!(!dir.join("passwords.vault").exists());
    let log = call(onyx_stage6_action_body, "import", body6.as_bytes(), 0);
    assert_eq!(log, "IMPORT_PASSWORDS 1");
    assert!(!log.contains("c6fixhost-master-6"));
    let sealed = std::fs::read_to_string(dir.join("passwords.vault")).unwrap();
    assert!(!sealed.contains("c6fixhost-master-6"));
    // مرحلة 7: مفتاح المساعد؛ خاصة مزوّرة لا تخفي،
    // والتنفيذ في عادية يكتب المفتاح ولا يعيده.
    let body7 = "action=save-config&private=0&key=c6fixhost-leo-key-7";
    let log = call(onyx_stage7_action_body, "leo", body7.as_bytes(), 0);
    assert_eq!(log, "LEO_CONFIG_SAVED");
    assert!(!log.contains("c6fixhost-leo-key-7"));
    // جسم فاسد/فارغ رفض مغلق في القناتين الجديدتين.
    assert_eq!(
        call(onyx_stage6_action_body, "import", b"", 0),
        "POST_BODY_REJECTED_EMPTY"
    );
    assert_eq!(
        call(
            onyx_stage7_action_body,
            "leo",
            b"action=save-config&key=\xff",
            0
        ),
        "POST_BODY_REJECTED_ENCODING"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn per_site_counter_dedupes_preload_double_count() {
    let mut core = BoundaryCore::default();
    assert_eq!(
        core.note_blocked("news.example", "https://t.example/a.js"),
        1
    );
    // تحميل مسبق + فعلي لنفس الرابط: لا عدّ ثانٍ
    assert_eq!(
        core.note_blocked("news.example", "https://t.example/a.js"),
        -1
    );
    assert_eq!(
        core.note_blocked("news.example", "https://t.example/b.js"),
        2
    );
    assert_eq!(core.site_blocked_count("news.example"), 2);
    assert_eq!(core.site_blocked_count("other.example"), 0);
}

#[test]
fn concurrent_download_names_are_reserved_until_released() {
    // SOAK-01: تنزيلان متزامنان بنفس الاسم المقترح قبل
    // وجود أي ملف على القرص يجب أن يأخذا اسمين مختلفين،
    // والتحرير يعيد الاسم للاستعمال.
    let dir = std::env::temp_dir().join(format!("onyx-soak-dl-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dir_c = std::ffi::CString::new(dir.to_str().unwrap()).unwrap();
    let name_c = std::ffi::CString::new("soak.bin").unwrap();
    let url_c = std::ffi::CString::new("http://127.0.0.1/soak.bin").unwrap();
    let call = || {
        let mut buf = vec![0u8; 256];
        let n = unsafe {
            onyx_safe_download_name(
                name_c.as_ptr(),
                url_c.as_ptr(),
                dir_c.as_ptr(),
                buf.as_mut_ptr() as *mut c_char,
                buf.len() as c_int,
            )
        };
        assert!(n > 0);
        String::from_utf8_lossy(&buf[..n as usize]).into_owned()
    };
    let first = call();
    let second = call();
    assert_eq!(first, "soak.bin");
    assert_eq!(second, "soak (1).bin");
    let first_c = std::ffi::CString::new(first.as_str()).unwrap();
    unsafe { onyx_release_download_name(dir_c.as_ptr(), first_c.as_ptr()) };
    assert_eq!(call(), "soak.bin");
    let _ = std::fs::remove_dir_all(&dir);
}
#[test]
fn team9_visual_and_host_event_ffi() {
    // حبة نشط ممتلئة؛ نصف القطر 12 كما الصورة
    // المعتمدة TEAM18 (MIRROR_TAB_RADIUS).
    let mut rgb = [0u8; 6];
    let radius = unsafe { onyx_tab_pill_style(1, 0, rgb.as_mut_ptr()) };
    assert_eq!(radius, 12);
    // ألوان النشط الحالية (TEAM25 فتّح القاع إلى
    // ‏#745d32؛ القيمة الدقيقة مثبّتة في اختبار
    // theme): هنا نتحقق أن FFI يكتب bg ثم text
    // بترتيبهما من الثوابت نفسها لا نسخة قديمة.
    let bg = crate::theme::TAB_ACTIVE_BG;
    let text = crate::theme::TAB_ACTIVE_TEXT;
    assert_eq!(rgb, [bg.0, bg.1, bg.2, text.0, text.1, text.2]);
    // سحب: نقرة لا تنقل، سحب فعلي ينقل.
    unsafe { onyx_tab_drag_press(0, 50) };
    let centers = std::ffi::CString::new("50,150,250,350").unwrap();
    let mut insert = -1;
    let dragging = unsafe { onyx_tab_drag_move(52, centers.as_ptr(), 0, &mut insert) };
    assert_eq!(dragging, 0);
    let order = std::ffi::CString::new("0,1,2,3").unwrap();
    let mut buf = vec![0u8; 256];
    let n = unsafe {
        onyx_tab_drag_release(
            order.as_ptr(),
            0,
            buf.as_mut_ptr() as *mut c_char,
            buf.len() as c_int,
        )
    };
    assert_eq!(n, 0);
    unsafe { onyx_tab_drag_press(0, 50) };
    let dragging = unsafe { onyx_tab_drag_move(210, centers.as_ptr(), 0, &mut insert) };
    assert_eq!(dragging, 1);
    assert_eq!(insert, 2);
    let n = unsafe {
        onyx_tab_drag_release(
            order.as_ptr(),
            0,
            buf.as_mut_ptr() as *mut c_char,
            buf.len() as c_int,
        )
    };
    assert_eq!(&buf[..n as usize], b"1,2,0,3");
    // قائمة/عنوان/رقاقة/favicon من منطق Rust نفسه.
    let mut scroll = 0;
    assert_eq!(unsafe { onyx_menu_fit(800, 80, 900, 8, &mut scroll) }, 712);
    assert_eq!(scroll, 1);
    let mut margin = 0;
    assert_eq!(
        unsafe { onyx_location_bar_layout(1920, 1600, 200, &mut margin) },
        1080
    );
    let mut truncated = 0;
    assert_eq!(
        unsafe { onyx_group_chip_layout(200, 120, &mut truncated) },
        120
    );
    assert_eq!(truncated, 1);
    assert_eq!(unsafe { onyx_favicon_cache_fresh(1_000, 2_000) }, 1);
    // اقتراحات خاصة: لا سجل في التوقيع، بحث/مكتوب فقط.
    let query = std::ffi::CString::new("git").unwrap();
    let tabs = std::ffi::CString::new("").unwrap();
    let mut buf = vec![0u8; 4096];
    let n = unsafe {
        onyx_omnibox_suggestions_private(
            query.as_ptr(),
            tabs.as_ptr(),
            buf.as_mut_ptr() as *mut c_char,
            buf.len() as c_int,
        )
    };
    let text = String::from_utf8_lossy(&buf[..n as usize]).into_owned();
    assert!(!text.contains("history"), "{text}");
    assert!(!text.contains("bookmark"), "{text}");
    // حدث سطح: عدّادات ببوابة صريحة.
    let event = std::ffi::CString::new("counts").unwrap();
    let fields = std::ffi::CString::new("").unwrap();
    let n = unsafe {
        onyx_host_surface_event(
            event.as_ptr(),
            fields.as_ptr(),
            buf.as_mut_ptr() as *mut c_char,
            buf.len() as c_int,
        )
    };
    let text = String::from_utf8_lossy(&buf[..n as usize]).into_owned();
    assert!(text.contains("action\tcounts"), "{text}");
    assert!(text.contains("gate\tPendingHost"), "{text}");
}

#[test]
fn wave15b_set_cookie_filter_ffi_on_cef_headers() {
    // موجة 15ب: فلتر Set-Cookie على ترويسات ردّ
    // فعلية عبر FFI — طرف ثالث يُسقَط، CHIPS تمرّ،
    // طرف أول يبقى، وتجاوز البفر -2 صريح.
    use std::ffi::CString;
    let call = |url: &str, fp: &str, mode: c_int, headers: &str, cap: usize| {
        let url = CString::new(url).unwrap();
        let fp = CString::new(fp).unwrap();
        let headers = CString::new(headers).unwrap();
        let mut kept = vec![0 as c_char; cap];
        let mut dropped = vec![0 as c_char; cap];
        let code = unsafe {
            onyx_filter_set_cookie_headers(
                url.as_ptr(),
                fp.as_ptr(),
                mode,
                headers.as_ptr(),
                kept.as_mut_ptr(),
                cap as c_int,
                dropped.as_mut_ptr(),
                cap as c_int,
            )
        };
        let text = |buf: &[c_char]| {
            String::from_utf8_lossy(
                &buf.iter()
                    .take_while(|b| **b != 0)
                    .map(|b| *b as u8)
                    .collect::<Vec<_>>(),
            )
            .into_owned()
        };
        (code, text(&kept), text(&dropped))
    };
    let headers = "tracker=abc; Domain=tracker.example; Path=/\nchips=1; Secure; Partitioned; SameSite=None; Path=/";
    let (code, kept, dropped) = call(
        "https://tracker.example/pixel",
        "https://news.example/article",
        0,
        headers,
        512,
    );
    assert_eq!(code, 1);
    assert!(kept.contains("chips=1"), "{kept}");
    assert!(!kept.contains("tracker=abc"), "{kept}");
    assert_eq!(dropped, "tracker");
    // طرف أول عبر المواقع: لا إسقاط.
    let (code, kept, dropped) = call(
        "https://news.example/pixel",
        "https://news.example/article",
        0,
        headers,
        512,
    );
    assert_eq!((code, dropped.as_str()), (0, ""));
    assert!(kept.contains("tracker=abc") && kept.contains("chips=1"));
    // حجب كلي يسقط حتى CHIPS وطرف أول؛ سماح لا يسقط شيئًا.
    assert_eq!(
        call(
            "https://news.example/",
            "https://news.example/",
            1,
            headers,
            512
        )
        .0,
        2
    );
    assert_eq!(
        call(
            "https://tracker.example/",
            "https://news.example/",
            2,
            headers,
            512
        )
        .0,
        0
    );
    // بفر صغير: -2 لا قصّ صامت.
    assert_eq!(
        call(
            "https://tracker.example/",
            "https://news.example/",
            0,
            headers,
            8
        )
        .0,
        -2
    );
}

#[test]
fn wave15b_panel_data_ffi_and_token_parse() {
    // موجة 15ب: تسجيل بنوع يظهر في بيانات اللوحة
    // TSV، وتحليل token المضيف يرفض الصفري/الفاسد.
    use std::ffi::CString;
    let site = CString::new("wave15b-panel.example").unwrap();
    let reset = unsafe { onyx_reset_site_count(site.as_ptr()) };
    let _ = reset;
    let url = CString::new("https://ads.example/a.js").unwrap();
    assert_eq!(
        unsafe { onyx_note_blocked_kind(site.as_ptr(), url.as_ptr(), 0) },
        1
    );
    let cookie = CString::new("tracker_id").unwrap();
    assert_eq!(
        unsafe { onyx_note_blocked_kind(site.as_ptr(), cookie.as_ptr(), 3) },
        2
    );
    let mut buf = vec![0 as c_char; 1024];
    let n =
        unsafe { onyx_shields_panel_data(site.as_ptr(), buf.as_mut_ptr(), buf.len() as c_int) };
    assert!(n > 0);
    let tsv = String::from_utf8_lossy(
        &buf[..n as usize]
            .iter()
            .map(|b| *b as u8)
            .collect::<Vec<_>>(),
    )
    .into_owned();
    assert!(tsv.starts_with("counters\t1\t0\t0\t1\t0\t2\n"), "{tsv}");
    assert!(tsv.contains("3\t1\ttracker_id"), "{tsv}");
    unsafe { onyx_reset_site_count(site.as_ptr()) };

    assert_eq!(
        parse_farbling_token_hex("11112222333344445555666677778888"),
        Some(onyx_rust_shields::FarblingToken([
            0x1111_2222_3333_4444,
            0x5555_6666_7777_8888
        ]))
    );
    assert_eq!(parse_farbling_token_hex(""), None);
    assert_eq!(
        parse_farbling_token_hex("00000000000000000000000000000000"),
        None
    );
    assert_eq!(parse_farbling_token_hex("xyz"), None);
    assert_eq!(
        parse_farbling_token_hex("1111222233334444555566667777888g"),
        None
    );
}
