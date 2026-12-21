use super::*;

#[test]
fn boundary_core_decides_through_engine_boundary() {
    let mut core = BoundaryCore::default();
    let req = EngineRequest {
        tab: EngineTabId(1),
        url: "https://www.google-analytics.com/analytics.js".into(),
        first_party_url: "https://news.example/".into(),
        resource_type: "script".into(),
        is_navigation: false,
        ads_mode: 1,
    };
    assert_eq!(core.decide_request(&req), RequestDecision::Block);
    let nav = EngineRequest {
        is_navigation: true,
        ..req.clone()
    };
    assert_eq!(core.decide_request(&nav), RequestDecision::Continue);
}

#[test]
fn linked_crates_event_ffi_reaches_services_and_fails_closed() {
    // wave9-C: حد FFI نفسه؛ لا profile-opened/
    // shutdown هنا حتى لا تُغلق حالة التكامل
    // العالمية على اختبارات متوازية أخرى.
    use std::ffi::CString;
    let call = |event: &str, fields: &str| -> String {
        let event = CString::new(event).unwrap();
        let fields = CString::new(fields).unwrap();
        let mut buf = vec![0 as c_char; 8192];
        let n = unsafe {
            onyx_linked_crates_event(
                event.as_ptr(),
                fields.as_ptr(),
                buf.as_mut_ptr(),
                buf.len() as c_int,
            )
        };
        assert!(n > 0, "event ffi failed n={n}");
        unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_str()
            .unwrap()
            .to_string()
    };
    let nav = call("navigation", "0\t7\thttps://example.com/path?q=secret");
    assert!(nav.contains("action\tnavigation\n"), "{nav}");
    assert!(nav.contains("security_verdict\t"), "{nav}");
    assert!(nav.contains("serp_gate\t"), "{nav}");
    assert!(!nav.contains("example.com") && !nav.contains("secret"));
    let tab = call("new-tab", "0\t2\t1\t0");
    assert!(tab.contains("action\tnew-tab\n"), "{tab}");
    let unknown = call("no-such-event", "");
    assert!(unknown.contains("gate\tunknown-event\n"), "{unknown}");
    let invalid = call("navigation", "0");
    assert!(invalid.contains("gate\tinvalid-fields\n"), "{invalid}");
    // بفر صغير فشل صريح -2 لا قصّ صامت.
    let event = CString::new("no-such-event").unwrap();
    let fields = CString::new("").unwrap();
    let mut tiny = [0 as c_char; 8];
    let n = unsafe {
        onyx_linked_crates_event(
            event.as_ptr(),
            fields.as_ptr(),
            tiny.as_mut_ptr(),
            tiny.len() as c_int,
        )
    };
    assert_eq!(n, -2);
}

#[test]
fn suspend_ffi_flags_block_audible_and_unsaved() {
    // TEAM11: أعلام المضيف 4=صوتي و8=نموذج غير محفوظ
    // تحجب التعليق في مسار العتبة العادي ومسار تجاوز
    // الاختبار معًا، والعادي يمر.
    unsafe {
        // idle ضخم، وضع أقصى، ضغط ذاكرة.
        assert_eq!(onyx_tab_should_suspend(999_999, 0, 2, 1, 0), 1);
        assert_eq!(onyx_tab_should_suspend(999_999, 4, 2, 1, 0), 0);
        assert_eq!(onyx_tab_should_suspend(999_999, 8, 2, 1, 0), 0);
        assert_eq!(onyx_tab_should_suspend(999_999, 12, 2, 1, 0), 0);
        // تجاوز اختبار بعتبة 3ث: نفس الاستثناءات.
        assert_eq!(onyx_tab_should_suspend(999_999, 0, 1, 0, 3), 1);
        assert_eq!(onyx_tab_should_suspend(999_999, 4, 1, 0, 3), 0);
        assert_eq!(onyx_tab_should_suspend(999_999, 8, 1, 0, 3), 0);
    }
}

#[test]
fn team14_pdf_ffi_decisions_fail_closed() {
    use std::ffi::CString;
    let cs = |s: &str| CString::new(s).unwrap();
    unsafe {
        // بروفايل غير موجود = افتراضي الأصل (فتح).
        assert_eq!(
            onyx_pdf_decide_response(
                cs("/nonexistent-onyx-team14").as_ptr(),
                cs("https://a.test/x").as_ptr(),
                cs("application/pdf").as_ptr(),
                cs("").as_ptr(),
            ),
            0
        );
        assert_eq!(
            onyx_pdf_decide_response(
                cs("/nonexistent-onyx-team14").as_ptr(),
                cs("https://a.test/x.pdf").as_ptr(),
                cs("text/html").as_ptr(),
                cs("").as_ptr(),
            ),
            3
        );
        assert_eq!(
            onyx_pdf_decide_response(
                cs("/nonexistent-onyx-team14").as_ptr(),
                cs("data:application/pdf;base64,AAAA").as_ptr(),
                cs("application/pdf").as_ptr(),
                cs("").as_ptr(),
            ),
            2
        );
        assert_eq!(
            onyx_pdf_decide_response(
                cs("/nonexistent-onyx-team14").as_ptr(),
                std::ptr::null(),
                cs("application/pdf").as_ptr(),
                cs("").as_ptr(),
            ),
            -1
        );
        // DRM بلا ترخيص: كل فعل 4، وفعل مجهول -1.
        for action in 0..=3 {
            assert_eq!(
                onyx_pdf_decide_action(action, cs("https://a.test/x.pdf").as_ptr(), 1),
                4
            );
            assert_eq!(
                onyx_pdf_decide_action(action, cs("https://a.test/x.pdf").as_ptr(), 0),
                0
            );
        }
        assert_eq!(
            onyx_pdf_decide_action(99, cs("https://a.test/x.pdf").as_ptr(), 0),
            -1
        );
        // رابط صفحة: نجاح، صفحة فاسدة، بفر صغير.
        let mut buf = [0 as c_char; 128];
        let n = onyx_pdf_url_for_page(
            cs("https://a.test/x.pdf#page=1&zoom=150").as_ptr(),
            3,
            buf.as_mut_ptr(),
            buf.len() as c_int,
        );
        assert!(n > 0);
        let got = CStr::from_ptr(buf.as_ptr()).to_str().unwrap();
        assert_eq!(got, "https://a.test/x.pdf#page=3&zoom=150");
        assert_eq!(
            onyx_pdf_url_for_page(
                cs("https://a.test/x.pdf").as_ptr(),
                0,
                buf.as_mut_ptr(),
                buf.len() as c_int,
            ),
            -1
        );
        assert_eq!(
            onyx_pdf_url_for_page(cs("https://a.test/x.pdf").as_ptr(), 2, buf.as_mut_ptr(), 8,),
            -2
        );
        // عقد مفاتيح المضيف.
        assert_eq!(
            onyx_pdf_host_switches_ok(
                cs("use-angle=swiftshader\ndisable-features=PdfSaveToDrive,PdfSaveToDriveSurvey")
                    .as_ptr(),
            ),
            0
        );
        assert_eq!(
            onyx_pdf_host_switches_ok(cs("disable-extensions").as_ptr()),
            1
        );
        assert_eq!(onyx_pdf_host_switches_ok(cs("no-first-run").as_ptr()), 2);
        assert_eq!(onyx_pdf_host_switches_ok(std::ptr::null()), -1);
    }
}

#[test]
fn team14_pdf_find_ffi_sessions_wrap_and_close() {
    use std::ffi::CString;
    let id = 140_014;
    unsafe {
        assert_eq!(
            onyx_pdf_find_begin(id, CString::new("onyx").unwrap().as_ptr()),
            0
        );
        assert_eq!(
            onyx_pdf_find_begin(id, CString::new("").unwrap().as_ptr()),
            -1
        );
    }
    assert_eq!(onyx_pdf_find_result(id, 3, 1), 1);
    assert_eq!(onyx_pdf_find_step(id, 1), 2);
    assert_eq!(onyx_pdf_find_step(id, 1), 3);
    assert_eq!(onyx_pdf_find_step(id, 1), 1);
    assert_eq!(onyx_pdf_find_step(id, 0), 3);
    assert_eq!(onyx_pdf_find_result(id, 0, 0), 0);
    assert_eq!(onyx_pdf_find_step(id, 1), 0);
    assert_eq!(onyx_pdf_find_result(id, -1, 0), -1);
    onyx_pdf_find_close(id);
    assert_eq!(onyx_pdf_find_step(id, 1), -1);
}
