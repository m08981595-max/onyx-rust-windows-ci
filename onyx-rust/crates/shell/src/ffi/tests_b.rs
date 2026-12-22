use super::*;

#[test]
fn cname_uncloak_decides_after_cache_fill_only() {
    // استعلام محقون (UDP loopback محظور في بيئة
    // Muse): cdn.news.example ← tracker.vendor.example،
    // وقاعدة مستخدم تحجب الكنسي وحده. أول قرار
    // يُحجب بالانتظار المحدود لامتلاء الكاش؛ بلا
    // CNAME (مسار المراحل الأقدم) يمر
    // دائمًا، وAllow/مضيف الصفحة نفسه لا يستعلم.
    use std::sync::atomic::{AtomicUsize, Ordering};
    let queries = std::sync::Arc::new(AtomicUsize::new(0));
    let counter = std::sync::Arc::clone(&queries);
    let mut core =
        BoundaryCore::with_cname_resolver(SystemCnameResolver::with_query_fn(move |host| {
            counter.fetch_add(1, Ordering::Relaxed);
            if host == "cdn.news.example" {
                Ok(Some((
                    "tracker.vendor.example".to_string(),
                    Duration::from_secs(300),
                )))
            } else {
                Ok(None)
            }
        }));
    core.set_custom_filters("||tracker.vendor.example^\n");
    let req = EngineRequest {
        tab: EngineTabId(1),
        url: "https://cdn.news.example/pixel.js".into(),
        first_party_url: "https://news.example/".into(),
        resource_type: "script".into(),
        is_navigation: false,
        ads_mode: 1,
    };
    assert_eq!(core.decide_request(&req), RequestDecision::Continue);
    assert_eq!(queries.load(Ordering::Relaxed), 0);
    assert_eq!(core.decide_request_with_cname(&req), RequestDecision::Block);
    assert!(queries.load(Ordering::Relaxed) > 0);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if core.decide_request_with_cname(&req) == RequestDecision::Block {
            break;
        }
        assert!(Instant::now() < deadline, "cname cache never filled");
        std::thread::sleep(Duration::from_millis(10));
    }
    // استقرار عدّاد الاستعلامات (قفزة السلسلة الثانية
    // تُخزّن سلبًا) قبل قياس بوابات عدم الاستعلام.
    let settle_deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let seen = queries.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(core.decide_request_with_cname(&req), RequestDecision::Block);
        if queries.load(Ordering::Relaxed) == seen {
            break;
        }
        assert!(Instant::now() < settle_deadline, "queries never settled");
    }
    // Allow يغلبه ولا يستعلم من جديد.
    let before = queries.load(Ordering::Relaxed);
    let allow = EngineRequest {
        ads_mode: 2,
        ..req.clone()
    };
    assert_eq!(
        core.decide_request_with_cname(&allow),
        RequestDecision::Continue
    );
    // مضيف الصفحة نفسه لا يُستعلم.
    let same_host = EngineRequest {
        url: "https://news.example/app.js".into(),
        ..req.clone()
    };
    assert_eq!(
        core.decide_request_with_cname(&same_host),
        RequestDecision::Continue
    );
    assert_eq!(queries.load(Ordering::Relaxed), before);
}

#[test]
fn shields_decide_full_ffi_redirect_rewrite_unknown() {
    use std::ffi::CString;
    let custom = CString::new(
        "||ads.example^$redirect=noop.js\n||news.example^$removeparam=utm_*\n||odd.example^$redirect=no-such-thing.js\n",
    )
    .unwrap();
    let fp = CString::new("https://news.example/article").unwrap();
    let script = CString::new("script").unwrap();
    let document = CString::new("document").unwrap();
    let get = CString::new("GET").unwrap();
    let call = |url: &str, rtype: &CString| {
        let url = CString::new(url).unwrap();
        let mut out = vec![0 as c_char; 8192];
        let mut mime = vec![0 as c_char; 128];
        let mut name = vec![0 as c_char; 256];
        let mut out_len: c_int = -1;
        let code = unsafe {
            onyx_shields_decide_full(
                url.as_ptr(),
                fp.as_ptr(),
                rtype.as_ptr(),
                1,
                custom.as_ptr(),
                get.as_ptr(),
                0,
                out.as_mut_ptr(),
                out.len() as c_int,
                &mut out_len,
                mime.as_mut_ptr(),
                mime.len() as c_int,
                name.as_mut_ptr(),
                name.len() as c_int,
            )
        };
        let text = |buf: &[c_char]| {
            let bytes: Vec<u8> = buf
                .iter()
                .take_while(|b| **b != 0)
                .map(|b| *b as u8)
                .collect();
            String::from_utf8_lossy(&bytes).into_owned()
        };
        (code, out_len, text(&out), text(&mime), text(&name))
    };
    let (code, len, body, mime, name) = call("https://ads.example/x.js", &script);
    assert_eq!(code, 2);
    assert!(len > 0 && body.len() == len as usize, "{len} {body:?}");
    assert_eq!(mime, "application/javascript");
    assert_eq!(name, "noop.js");
    let (code, _, rewritten, _, _) = call("https://news.example/a?utm_source=x&id=7", &document);
    assert_eq!(code, 3);
    assert_eq!(rewritten, "https://news.example/a?id=7");
    let (code, _, _, _, name) = call("https://odd.example/x.js", &script);
    assert_eq!(code, 4);
    assert_eq!(name, "no-such-thing.js");
}

#[test]
fn shields_ffi_allow_and_no_injection_gates() {
    // بوابتا أداء/حقن عند حد FFI: Allow يمر حتى مع
    // قاعدة حاجبة صريحة، ولا GPC/تجميل = حقن فارغ؛
    // والوضع القياسي مع القاعدة نفسها يحجب كالمعتاد.
    use std::ffi::CString;
    let url = CString::new("https://ads.example/x.js").unwrap();
    let fp = CString::new("https://news.example/").unwrap();
    let script = CString::new("script").unwrap();
    let custom = CString::new("||ads.example^\n").unwrap();
    let host = CString::new("news.example").unwrap();
    unsafe {
        assert_eq!(
            onyx_shields_decide(
                url.as_ptr(),
                fp.as_ptr(),
                script.as_ptr(),
                2,
                custom.as_ptr()
            ),
            0
        );
        assert_eq!(
            onyx_shields_decide(
                url.as_ptr(),
                fp.as_ptr(),
                script.as_ptr(),
                1,
                custom.as_ptr()
            ),
            1
        );
        let mut out = vec![0 as c_char; 4096];
        assert_eq!(
            onyx_injection_js(
                host.as_ptr(),
                0,
                0,
                custom.as_ptr(),
                out.as_mut_ptr(),
                out.len() as c_int
            ),
            0
        );
        assert!(
            onyx_injection_js(
                host.as_ptr(),
                1,
                0,
                custom.as_ptr(),
                out.as_mut_ptr(),
                out.len() as c_int
            ) > 0
        );
    }
}

#[test]
fn write_out_never_truncates_silently() {
    // S7-15: ما يتسع مع صفر النهاية يمر، وما لا يتسع
    // يرجع -2 دون كتابة جزئية في البفر.
    let mut buf = [b'X' as c_char; 8];
    let n = unsafe { write_out("1234567", buf.as_mut_ptr(), 8) };
    assert_eq!(n, 7);
    assert_eq!(buf[7], 0);
    let mut buf = [b'X' as c_char; 8];
    let n = unsafe { write_out("12345678", buf.as_mut_ptr(), 8) };
    assert_eq!(n, -2);
    assert!(buf.iter().all(|b| *b == b'X' as c_char));
}

#[test]
fn alloc_out_dynamic_and_declared_cap_failure() {
    // TF-05/TF-06: خرج أكبر من 64KiB يمر كاملًا
    // بطوله، وفوق السقف مؤشر فارغ وحالة -2 صريحة
    // لا قصّ صامت، والفارغ الصالح غير الفشل.
    let big = "x".repeat(200_000);
    let (mut len, mut status) = (0i64, 99 as c_int);
    let ptr = unsafe { alloc_out(&big, LINK_NAVIGATION_MAX_BYTES, &mut len, &mut status) };
    assert!(!ptr.is_null());
    assert_eq!((len, status), (200_000, 0));
    let got = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    assert!(got.iter().all(|b| *b == b'x'));
    unsafe { onyx_link_free(ptr, len) };

    let (mut len, mut status) = (7i64, 0 as c_int);
    let ptr = unsafe { alloc_out("123456789", 8, &mut len, &mut status) };
    assert!(ptr.is_null());
    assert_eq!((len, status), (0, -2));

    let (mut len, mut status) = (7i64, 99 as c_int);
    let ptr = unsafe { alloc_out("", 8, &mut len, &mut status) };
    assert!(!ptr.is_null());
    assert_eq!((len, status), (0, 0));
    unsafe { onyx_link_free(ptr, len) };
    unsafe { onyx_link_free(std::ptr::null_mut(), 0) };
}

#[test]
fn link_alloc_ffi_large_filters_and_bare_history() {
    // TF-05 من الطرف للطرف: فلاتر مستخدم تولّد حقنًا
    // فوق بفر 64KiB القديم فيصل كاملًا بآخر محدد.
    let mut custom = String::new();
    for i in 0..4000 {
        custom.push_str(&format!("example.com##.promo-{i:04}\n"));
    }
    let host = std::ffi::CString::new("example.com").unwrap();
    let url = std::ffi::CString::new("https://example.com/").unwrap();
    let site = std::ffi::CString::new("true;1;0;1;2;3;false;0;true").unwrap();
    let custom_c = std::ffi::CString::new(custom).unwrap();
    let (mut len, mut status) = (0i64, 99 as c_int);
    let mut meta = [0 as c_char; 256];
    let ptr = unsafe {
        onyx_link_navigation_alloc(
            host.as_ptr(),
            url.as_ptr(),
            site.as_ptr(),
            1,
            1,
            -1,
            custom_c.as_ptr(),
            std::ptr::null(),
            &mut len,
            meta.as_mut_ptr(),
            meta.len() as c_int,
            &mut status,
        )
    };
    assert!(!ptr.is_null(), "status={status}");
    assert_eq!(status, 0);
    assert!(len > 65_536, "len={len}");
    let js = String::from_utf8(
        unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) }.to_vec(),
    )
    .unwrap();
    assert!(js.contains(".promo-3999"), "last selector missing");
    unsafe { onyx_link_free(ptr, len) };

    // TF-06 من الطرف للطرف: أسطر رابط-وحده كثيرة
    // تتمدد عند التطبيع بأكثر من هامش 1024 القديم
    // وتبقى كلها مع pref للأبد (-1).
    let mut text = String::new();
    for i in 0..500 {
        text.push_str(&format!("https://bare-{i}.test/\n"));
    }
    let text_c = std::ffi::CString::new(text.clone()).unwrap();
    let (mut len, mut pruned, mut status) = (0i64, -1i64, 99 as c_int);
    let ptr = unsafe {
        onyx_link_history_prune_alloc(
            text_c.as_ptr(),
            1_800_000_000,
            -1,
            &mut len,
            &mut pruned,
            &mut status,
        )
    };
    assert!(!ptr.is_null(), "status={status}");
    assert_eq!((pruned, status), (0, 0));
    assert!(
        len as usize > text.len() + 1024,
        "len={len} input={}",
        text.len()
    );
    let out = String::from_utf8(
        unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) }.to_vec(),
    )
    .unwrap();
    assert!(out.contains("bare-499.test"));
    assert_eq!(out.lines().count(), 500);
    unsafe { onyx_link_free(ptr, len) };
}

#[test]
fn post_body_private_comes_from_host_not_form() {
    // C6-INT-HOST: private مزوّرة في الجسم (صريحة أو
    // مرمّزة المفتاح) تُحذف، وقيمة المضيف وحدها تبقى.
    assert_eq!(
        body_with_host_private("action=create&private=0&master=x", true),
        "action=create&master=x&private=1"
    );
    assert_eq!(
        body_with_host_private("action=create&%70rivate=0&master=x", true),
        "action=create&master=x&private=1"
    );
    assert_eq!(
        body_with_host_private("action=create&private=1&master=x", false),
        "action=create&master=x"
    );
    // تنكر حالة private يُحذف كذلك، وقيمة المضيف وحدها.
    assert_eq!(
        body_with_host_private("action=create&Private=0&master=x", true),
        "action=create&master=x&private=1"
    );
    assert_eq!(
        body_with_host_private("action=create&PRIVATE=1&master=x", false),
        "action=create&master=x"
    );
}

#[test]
fn post_body_ffi_rejects_bad_and_private_then_creates() {
    // قناة الجسم من الطرف للطرف على مستوى FFI:
    // رفض فارغ/ترميز/حجم، رفض خاصة بعلم المضيف رغم
    // private=0 مزوّرة (بلا ملف خزنة)، ثم إنشاء
    // حقيقي في عادية. السر لا يظهر في سطر الخرج.
    let dir = std::env::temp_dir().join(format!("onyx-c6inthost-ffi-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let page = std::ffi::CString::new("passwords").unwrap();
    let dir_c = std::ffi::CString::new(dir.to_str().unwrap()).unwrap();
    let call = |body: &[u8], is_private: c_int| -> String {
        let mut buf = [0 as c_char; 256];
        let n = unsafe {
            onyx_stage45_action_body(
                page.as_ptr(),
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
    assert_eq!(call(b"", 0), "POST_BODY_REJECTED_EMPTY");
    assert_eq!(
        call(b"action=create&master=\xff", 0),
        "POST_BODY_REJECTED_ENCODING"
    );
    assert_eq!(
        call(b"action=create&master=a\0b", 0),
        "POST_BODY_REJECTED_ENCODING"
    );
    let big = vec![b'a'; INTERNAL_POST_BODY_MAX + 1];
    assert_eq!(call(&big, 0), "POST_BODY_TOO_LARGE");
    let secret = "action=create&private=0&master=c6inthost-master-1";
    assert_eq!(call(secret.as_bytes(), 1), "PRIVATE_ACTION_REJECTED");
    assert!(!dir.join("passwords.vault").exists());
    let log = call(secret.as_bytes(), 0);
    assert_eq!(log, "VAULT_CREATED");
    assert!(!log.contains("c6inthost-master-1"));
    let sealed = std::fs::read_to_string(dir.join("passwords.vault")).unwrap();
    assert!(!sealed.contains("c6inthost-master-1"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gpc_effective_ffi_uses_privacy_bridge() {
    // C6-FIX-HOST/REVSEC-07: بلا سياسة (-1) مفتاح
    // المستخدم يحسم (إطفاؤه يعمل)، والسياسة المفروضة
    // 0/1 تحسم فوقه؛ قيمة سياسة غير معروفة = لا سياسة.
    assert_eq!(unsafe { onyx_gpc_effective(1, -1) }, 1);
    assert_eq!(unsafe { onyx_gpc_effective(0, -1) }, 0);
    assert_eq!(unsafe { onyx_gpc_effective(0, 1) }, 1);
    assert_eq!(unsafe { onyx_gpc_effective(1, 0) }, 0);
    assert_eq!(unsafe { onyx_gpc_effective(1, 99) }, 1);
    assert_eq!(unsafe { onyx_gpc_effective(0, 99) }, 0);
}
