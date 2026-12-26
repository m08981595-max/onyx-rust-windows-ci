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
    unsafe { onyx_reset_site_count(site.as_ptr()) };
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
    let n = unsafe { onyx_shields_panel_data(site.as_ptr(), buf.as_mut_ptr(), buf.len() as c_int) };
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

#[test]
fn webstore_relabel_shell_ffi_scope_and_identity() {
    // CORE-WEBSTORE-RELABEL-SHELL + WSRR-01/09: نطاق
    // manifest مكوّن Brave نفسه (بحوافه الشرعية) وحده
    // يعيد JS إعادة التسمية بهويتنا وبنصوص لغاته
    // الـ68؛ النص هو نص crates/browser نفسه حرفيًا
    // (مصدر واحد، لا مرآة shell)، بمحددات webstore.ts
    // وMutationObserver ومطابقة كاملة وfallback الأصل،
    // ولا اسم Brave في الناتج.
    for url in [
        "https://chromewebstore.google.com/",
        "https://chromewebstore.google.com",
        "https://chromewebstore.google.com?hl=ar",
        "https://chromewebstore.google.com:443/detail/x/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "https://chromewebstore.google.com/detail/x/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "https://chrome.google.com/webstore",
        "https://chrome.google.com/webstore/",
        "https://chrome.google.com/webstore/detail/x/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        // WSGR-04: شرطة عكسية بعد المضيف فاصل مسار
        // عند Chromium فاعتراض المدير يقبلها.
        "https://chromewebstore.google.com\\detail/x/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "https:\\\\chrome.google.com\\webstore\\detail/x/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ] {
        let js = webstore_relabel_js_for_url(url);
        assert_eq!(
            js,
            onyx_rust_browser::crx_install::webstore_relabel_js(),
            "{url}"
        );
        for needle in [
            "div.webstore-test-button-label",
            "button span[jsname]:not(:empty)",
            "MutationObserver",
            "attributes: true, childList: true, subtree: true",
            r#"["en_US", "Add to Chrome", "Add to ONYX RUST"]"#,
            r#"["af", "Add to Chrome", "Voeg by ONYX RUST"]"#,
            r#"["fr", "Ajouter à Chrome", "Ajouter à ONYX RUST"]"#,
            "__onyxWebstoreRelabel",
            "writable: false, configurable: false",
        ] {
            assert!(js.contains(needle), "{url} missing {needle}");
        }
        assert!(js.contains("إضافة إلى ONYX RUST"), "{url} ar");
        assert!(!js.contains("Brave"), "{url}");
        // قرار النطاق FFI نفسه الذي يستعمله اعتراض
        // المدير في المضيف (لا مرآة بادئات C++).
        let c = std::ffi::CString::new(url).unwrap();
        assert_eq!(unsafe { onyx_is_webstore_url(c.as_ptr()) }, 1, "{url}");
    }
    for url in [
        "",
        "http://chromewebstore.google.com/",
        "https://chromewebstore.google.com.evil.example/",
        "https://evilchromewebstore.google.com/",
        "https://chromewebstore.google.com@evil.example/",
        "https://chrome.google.com/",
        "https://chrome.google.com/other/",
        "https://chrome.google.com/webstore/../other",
        // WSGR-04: هروب %2e يطبّعه Chromium خارج
        // المتجر فلا اعتراض مدير له.
        "https://chrome.google.com/webstore/%2e%2e/other",
        "https://chrome.google.com/webstore/.%2e/other",
        "chrome://extensions/",
        "onyx://extensions",
        "https://example.com/",
    ] {
        assert_eq!(webstore_relabel_js_for_url(url), "", "{url}");
        let c = std::ffi::CString::new(url).unwrap();
        assert_eq!(unsafe { onyx_is_webstore_url(c.as_ptr()) }, 0, "{url}");
    }
    assert_eq!(unsafe { onyx_is_webstore_url(std::ptr::null()) }, 0);
    // حد FFI نفسه: طول موجب داخل النطاق، 0 خارجه،
    // -2 بفر أصغر من النص (لا اقتطاع صامت). بفر
    // المضيف 32768 يكفي ثلاثيات اللغات كلها بهامش.
    let store = std::ffi::CString::new(
        "https://chromewebstore.google.com/detail/x/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    )
    .unwrap();
    let mut buf = vec![0 as c_char; 32768];
    let n =
        unsafe { onyx_webstore_relabel_js(store.as_ptr(), buf.as_mut_ptr(), buf.len() as c_int) };
    assert!(n > 0);
    let js = String::from_utf8(
        buf[..n as usize]
            .iter()
            .map(|b| *b as u8)
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert_eq!(js, onyx_rust_browser::crx_install::webstore_relabel_js());
    assert!(js.len() < 32768, "host buffer headroom {}", js.len());
    let spoof = std::ffi::CString::new("https://chromewebstore.google.com.evil.example/").unwrap();
    assert_eq!(
        unsafe { onyx_webstore_relabel_js(spoof.as_ptr(), buf.as_mut_ptr(), buf.len() as c_int) },
        0
    );
    let mut tiny = [0 as c_char; 8];
    assert_eq!(
        unsafe { onyx_webstore_relabel_js(store.as_ptr(), tiny.as_mut_ptr(), tiny.len() as c_int) },
        -2
    );
    assert_eq!(
        unsafe { onyx_webstore_relabel_js(std::ptr::null(), buf.as_mut_ptr(), buf.len() as c_int) },
        0
    );
}

#[test]
fn omnibox_special_scheme_forms_reach_store_wshr03() {
    // WSHR-03: صيغ مخطط خاص شرعية عند Chromium
    // (https:\\host وhttps:host وhttps:/host) كانت
    // تموت بحث DuckDuckGo قبل محلل المتجر/المدير.
    // الآن تُطبَّع قانونية عند FFI الحي فتصل المدير،
    // والعامة منها تتنقّل كما Brave، والخطرة لا تُفتح.
    let resolve = |input: &str| -> String {
        let c = std::ffi::CString::new(input).unwrap();
        let engine = std::ffi::CString::new("duckduckgo").unwrap();
        let mut buf = vec![0 as c_char; 4096];
        let n = unsafe {
            onyx_resolve_input(
                c.as_ptr(),
                engine.as_ptr(),
                buf.as_mut_ptr(),
                buf.len() as c_int,
            )
        };
        assert!(n > 0, "{input} n={n}");
        String::from_utf8(buf[..n as usize].iter().map(|b| *b as u8).collect()).unwrap()
    };
    let id = "a".repeat(32);
    for input in [
        format!("https:\\\\chromewebstore.google.com/detail/sim/{id}?src=x"),
        format!("https:chromewebstore.google.com/detail/sim/{id}?src=x"),
        format!("https:/chromewebstore.google.com/detail/sim/{id}?src=x"),
        format!("https:\\/chromewebstore.google.com\\detail\\sim\\{id}?src=x"),
        format!("HTTPS:CHROMEWEBSTORE.GOOGLE.COM/detail/sim/{id}?src=x"),
        format!("https:////chromewebstore.google.com/detail/sim/{id}?src=x"),
    ] {
        let out = resolve(&input);
        assert!(
            out.starts_with("https://") && !out.contains("duckduckgo"),
            "{input} -> {out}"
        );
        // الناتج القانوني يصل قرار المدير نفسه.
        let c = std::ffi::CString::new(out.as_str()).unwrap();
        assert_eq!(unsafe { onyx_is_webstore_url(c.as_ptr()) }, 1, "{out}");
    }
    // عامة شرعية كما Chromium، ومسار بشرطة عكسية.
    assert_eq!(
        resolve("https:example.com\\a\\b?x=\\y"),
        "https://example.com/a/b?x=\\y"
    );
    assert_eq!(
        resolve("http:\\\\localhost:8080/x"),
        "http://localhost:8080/x"
    );
    assert_eq!(resolve("https:intranet"), "https://intranet");
    // مخادع userinfo: يُطبَّع كصيغة :// القائمة لكن
    // قرار المتجر يرفضه فلا مدير.
    let spoof = resolve("https:chromewebstore.google.com@evil.example/");
    let c = std::ffi::CString::new(spoof.as_str()).unwrap();
    assert_eq!(unsafe { onyx_is_webstore_url(c.as_ptr()) }, 0, "{spoof}");
    // WSIR-03 حواف Chromium: مضيف % وشرطة سفلية
    // ومنفذ فارغ/0 تصل كما الأصل، والمتجر منها
    // يصل قرار المدير.
    for input in [
        format!("https:chromewebstore%2egoogle.com/detail/sim/{id}?src=x"),
        format!("https://chromewebstore%2egoogle.com/detail/sim/{id}?src=x"),
        format!("https://%63hromewebstore.google.com/detail/sim/{id}?src=x"),
        format!("https:chromewebstore.google.com:/detail/sim/{id}?src=x"),
        format!("https://chromewebstore.google.com:/detail/sim/{id}?src=x"),
        format!("https:chromewebstore.google.com:0/detail/sim/{id}?src=x"),
        format!("chromewebstore%2egoogle.com/detail/sim/{id}?src=x"),
    ] {
        let out = resolve(&input);
        assert!(!out.contains("duckduckgo"), "{input} -> {out}");
        let c = std::ffi::CString::new(out.as_str()).unwrap();
        assert_eq!(unsafe { onyx_is_webstore_url(c.as_ptr()) }, 1, "{out}");
    }
    assert_eq!(
        resolve("https:foo_bar.example.com/x"),
        "https://foo_bar.example.com/x"
    );
    assert_eq!(
        resolve("foo_bar.example.com/x"),
        "https://foo_bar.example.com/x"
    );
    assert_eq!(resolve("https:example.com:/x"), "https://example.com/x");
    assert_eq!(resolve("https:example.com:0/x"), "https://example.com:0/x");
    assert_eq!(resolve("example.com:/x"), "https://example.com/x");
    // فك % لا يفتح مخادعًا.
    for input in [
        "https:chromewebstore%2fgoogle.com/",
        "https:chromewebstore%40evil.example/",
        "https:example%2ecom.evil.example/",
    ] {
        let out = resolve(input);
        let c = std::ffi::CString::new(out.as_str()).unwrap();
        assert_eq!(unsafe { onyx_is_webstore_url(c.as_ptr()) }, 0, "{out}");
    }
    // WSIR-04 مخططات شرعية تُفتح داخليًا لا بحثًا
    // خارجيًا، وjavascript لا يُنفَّذ ولا يُبحث.
    for (input, want) in [
        ("file:///etc/passwd", "file:///etc/passwd"),
        ("file:/etc/passwd", "file:///etc/passwd"),
        ("file:etc/passwd", "file:///etc/passwd"),
        ("data:text/html,hi", "data:text/html,hi"),
        ("data:text/html;base64,SGk=", "data:text/html;base64,SGk="),
        (
            "blob:https://example.com/550e8400-e29b-41d4-a716-446655440000",
            "blob:https://example.com/550e8400-e29b-41d4-a716-446655440000",
        ),
        ("chrome://extensions", "chrome://extensions/"),
        ("chrome://version", "chrome://version/"),
        ("brave://settings", "onyx://settings"),
        ("chrome://settings", "onyx://settings"),
        ("about:blank", "about:blank"),
        ("about:version", "chrome://version/"),
        (
            "view-source:https://example.com/",
            "view-source:https://example.com/",
        ),
        (
            "view-source:file:///etc/passwd",
            "view-source:file:///etc/passwd",
        ),
        ("javascript:alert(1)", "about:blank"),
        ("JaVaScRiPt:alert(document.cookie)", "about:blank"),
        ("view-source:javascript:alert(1)", "about:blank"),
        ("view-source:onyx://settings", "about:blank"),
        // WSJR-03: javascript مهربة بتاب/سطر
        // جديد/تحكم بادئ أو داخل المخطط تُرفض
        // لabout:blank بلا بحث بمحتواها.
        ("java\tscript:alert(document.cookie)", "about:blank"),
        ("java\nscript:alert(1)", "about:blank"),
        ("java\rscript:alert(1)", "about:blank"),
        ("\u{1}javascript:alert(1)", "about:blank"),
        ("\u{1f}JaVaScRiPt:alert(1)", "about:blank"),
        ("view-source:java\tscript:alert(1)", "about:blank"),
        ("vb\tscript:msgbox(1)", "about:blank"),
        // WSJR-04: file://localhost مساره يبقى،
        // وذيل settings قسمًا، وview-source لداخلي
        // يُرفض أيًا كان مصدره، وblob:null شرعي،
        // وmailto يمر بمخططه للمضيف لا https مخادعًا.
        ("file://localhost/etc/passwd", "file:///etc/passwd"),
        ("file://LOCALHOST/etc/passwd", "file:///etc/passwd"),
        ("file://localhost", "file:///"),
        ("file://host.example/share/x", "file://host.example/share/x"),
        ("file:///tmp/a b.html", "file:///tmp/a%20b.html"),
        ("chrome://settings/privacy", "onyx://settings?sec=privacy"),
        ("brave://settings/privacy", "onyx://settings?sec=privacy"),
        (
            "chrome://settings/privacy/cookies",
            "onyx://settings?sec=privacy&sub=cookies",
        ),
        ("about:config", "onyx://settings"),
        ("about:srcdoc", "about:blank"),
        ("view-source:chrome://settings", "about:blank"),
        ("view-source:brave://settings/privacy", "about:blank"),
        ("view-source:about:settings", "about:blank"),
        ("view-source:chrome://extensions", "about:blank"),
        (
            "blob:null/550e8400-e29b-41d4-a716-446655440000",
            "blob:null/550e8400-e29b-41d4-a716-446655440000",
        ),
        ("mailto:user@example.com", "mailto:user@example.com"),
        ("tel:+201000000000", "tel:+201000000000"),
        // فاسدة مخطط شرعي تُرفض لblank لا بحثًا
        // يسرّب محتواها/مسارها (WSJR-04).
        ("data:text/html", "about:blank"),
        ("blob:javascript:alert(1)", "about:blank"),
        ("chrome://", "about:blank"),
        ("file://localhost:8080/etc/passwd", "about:blank"),
        // WSKR-04: مضيف file فاسد % لا يذهب بحثًا
        // بمساره، وشرعي % يُفك، وذيل settings
        // المشفر يبقى قسمًا وفاسده يُرفض لblank.
        ("file://%zz/etc/passwd", "about:blank"),
        ("file://%2/etc/passwd", "about:blank"),
        ("file://local%zzhost/etc/passwd", "about:blank"),
        ("file://local%68ost/etc/passwd", "file:///etc/passwd"),
        (
            "file://host%2eexample/share/x",
            "file://host.example/share/x",
        ),
        ("chrome://settings/%70rivacy", "onyx://settings?sec=privacy"),
        (
            "chrome://settings/%50RIVACY/%63ookies",
            "onyx://settings?sec=privacy&sub=cookies",
        ),
        ("brave://settings/%70rivacy", "onyx://settings?sec=privacy"),
        ("chrome://settings/%zz", "about:blank"),
        ("chrome://settings/privacy/%zz", "about:blank"),
        ("chrome://settings/%2e%2e", "about:blank"),
    ] {
        assert_eq!(resolve(input), want, "{input}");
    }
    // فاسدة/غير شرعية تبقى بحثًا قائمًا ولا متجر.
    for input in [
        "https:",
        "https:?q=x",
        "https:#frag",
        "https:exa mple.com/",
        "https:example.com:99999/",
        "https:example.com:abc/",
        "https:.example.com/",
        "https:example..com/",
        "view-source:hello world",
    ] {
        let out = resolve(input);
        assert!(
            out.contains("duckduckgo") || out.starts_with("onyx://"),
            "{input} -> {out}"
        );
        let c = std::ffi::CString::new(out.as_str()).unwrap();
        assert_eq!(unsafe { onyx_is_webstore_url(c.as_ptr()) }, 0, "{out}");
    }
    // القانونية القائمة بلا تغيير.
    assert_eq!(
        resolve("https://example.com/a?b=c"),
        "https://example.com/a?b=c"
    );
}

#[test]
fn proxy_server_loopback_only_wsrr04() {
    // WSRR-04: خطاف وكيل المحاكاة لا يقبل إلا
    // loopback صريح؛ أي قيمة بيئة خارجية تُرفض فلا
    // تصير --proxy-server في الثنائي المشحون.
    for ok in [
        "http://127.0.0.1:18080",
        "http://127.0.0.1:18080/",
        "https://127.0.0.1:8443",
        "socks5://127.5.6.7:1080",
        "127.0.0.1:18080",
        "http://localhost:18080",
        "http://LOCALHOST.:18080",
        "http://[::1]:18080",
    ] {
        assert!(proxy_server_loopback_allowed(ok), "{ok}");
        let c = std::ffi::CString::new(ok).unwrap();
        assert_eq!(unsafe { onyx_proxy_server_allowed(c.as_ptr()) }, 1, "{ok}");
    }
    for bad in [
        "",
        "http://evil.example:8080",
        "http://8.8.8.8:8080",
        "http://192.168.1.1:8080",
        "http://10.0.0.1:8080",
        "http://0.0.0.0:8080",
        "http://[::]:8080",
        "http://[fe80::1]:8080",
        "http://localhost.evil.example:8080",
        "http://127.0.0.1.evil.example:8080",
        "http://127.1:8080",
        "http://2130706433:8080",
        "http://0177.0.0.1:8080",
        "http://127.0.0.1",
        "http://127.0.0.1:",
        "http://127.0.0.1:0",
        "http://127.0.0.1:99999",
        "http://127.0.0.1:8080x",
        "http://user:pass@127.0.0.1:8080",
        "http://127.0.0.1:8080/path",
        "http://127.0.0.1:8080?x=1",
        "http=127.0.0.1:8080;https=evil.example:8080",
        "127.0.0.1:8080,evil.example:8080",
        "ftp://127.0.0.1:8080",
        " http://127.0.0.1:8080",
        "http://127.0.0.1:8080 ",
    ] {
        assert!(!proxy_server_loopback_allowed(bad), "{bad}");
        let c = std::ffi::CString::new(bad).unwrap();
        assert_eq!(unsafe { onyx_proxy_server_allowed(c.as_ptr()) }, 0, "{bad}");
    }
    assert_eq!(unsafe { onyx_proxy_server_allowed(std::ptr::null()) }, 0);
}

#[test]
fn ignore_cert_errors_gated_wsfr06() {
    // WSFR-06: «1» حرفيًا + وكيل loopback مقبول فقط؛
    // «0»/أي قيمة/غياب وكيل/وكيل خارجي كلها رفض.
    assert!(ignore_cert_errors_allowed("1", "http://127.0.0.1:18080"));
    for (value, proxy) in [
        ("0", "http://127.0.0.1:18080"),
        ("", "http://127.0.0.1:18080"),
        ("true", "http://127.0.0.1:18080"),
        ("1", ""),
        ("1", "http://evil.example:8080"),
        ("1", "http://8.8.8.8:8080"),
    ] {
        assert!(!ignore_cert_errors_allowed(value, proxy), "{value} {proxy}");
    }
    let one = std::ffi::CString::new("1").unwrap();
    let loopback = std::ffi::CString::new("http://127.0.0.1:18080").unwrap();
    assert_eq!(
        unsafe { onyx_ignore_cert_errors_allowed(one.as_ptr(), loopback.as_ptr()) },
        1
    );
    assert_eq!(
        unsafe { onyx_ignore_cert_errors_allowed(std::ptr::null(), loopback.as_ptr()) },
        0
    );
    assert_eq!(
        unsafe { onyx_ignore_cert_errors_allowed(one.as_ptr(), std::ptr::null()) },
        0
    );
}
