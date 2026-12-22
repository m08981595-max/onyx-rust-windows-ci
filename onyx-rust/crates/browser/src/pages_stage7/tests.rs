use super::*;

fn tmpdir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("onyx-stage7-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn services_page_shows_sixteen_explicit_gates() {
    // TF-10: بلا قرارات صريحة الكل مطفأ بقرار ولو
    // ضُبطت وجهة؛ التفعيل وحده بلا موافقة =
    // NeedsConsent؛ والموافقة الصريحة فوقهما =
    // ReadyLocal لوجهة محلية. وجهة Brave مرفوضة.
    let dir = tmpdir("services");
    let html = render_page("services", &dir, "");
    assert_eq!(html.matches("البوابة:").count(), 15);
    assert!(html.contains("مطفأة بقرار"));
    assert!(html.contains("لا خادم منشور"));
    assert!(html.contains("تفعيل بقراري"));
    assert!(html.contains("أوافق صراحة"));
    assert!(!html.contains("ReadyLocal"));
    config_set(&dir, "translate_endpoint", "https://translate.brave.com");
    config_set(&dir, "leo_endpoint", "http://localhost:9");
    // وجهة وحدها لا تفعّل ولا توافق.
    let html = render_page("services", &dir, "");
    assert!(!html.contains("ReadyLocal"), "{html}");
    assert_eq!(
        handle_action("services", &dir, "action=enable&service=assistant"),
        "SERVICES_NEEDS_CONFIRM"
    );
    assert_eq!(
        handle_action(
            "services",
            &dir,
            "action=enable&service=assistant&confirm=1"
        ),
        "SERVICES_DECISION service=assistant enabled=1 consent=0 gate=NeedsOwnService"
    );
    let html = render_page("services", &dir, "");
    assert!(html.contains("تحتاج موافقتك الصريحة"), "{html}");
    assert!(!html.contains("ReadyLocal"));
    assert_eq!(
        handle_action(
            "services",
            &dir,
            "action=consent&service=assistant&confirm=1"
        ),
        "SERVICES_DECISION service=assistant enabled=1 consent=1 gate=ReadyLocal"
    );
    let html = render_page("services", &dir, "");
    assert!(html.contains("ReadyLocal"));
    assert!(html.contains("سحب الموافقة"));
    // سحب الموافقة يرجع NeedsConsent، والتعطيل يطفئ.
    assert!(
        handle_action("services", &dir, "action=revoke-consent&service=assistant")
            .contains("consent=0")
    );
    assert!(render_page("services", &dir, "").contains("تحتاج موافقتك الصريحة"));
    assert!(
        handle_action("services", &dir, "action=disable&service=assistant").contains("enabled=0")
    );
    assert!(!render_page("services", &dir, "").contains("ReadyLocal"));
    // مفتاح غريب وخاصة مرفوضان بلا كتابة قرار.
    assert_eq!(
        handle_action("services", &dir, "action=enable&service=nope&confirm=1"),
        "SERVICES_UNKNOWN_SERVICE"
    );
    assert_eq!(
        handle_action(
            "services",
            &dir,
            "action=enable&service=sync&confirm=1&private=1"
        ),
        "SERVICES_PRIVATE_BLOCKED"
    );
    assert_eq!(config_get(&dir, "service_sync_enabled"), "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn team16_talk_account_dedicated_pages_fail_closed() {
    // TEAM16: صفحتا Talk/حساب مخصصتان ببواباتهما
    // وقراريهما، ومحاولة إنشاء/دخول محجوبة بسببها
    // الصريح، وخاصة بلا حالة حساب ولا أفعال.
    let dir = tmpdir("team16-pages");
    let talk = render_page("talk", &dir, "");
    assert!(talk.contains("مكالمات ONYX Talk"), "{talk}");
    assert!(talk.contains("بدء مكالمة"), "{talk}");
    assert!(talk.contains("أوافق صراحة"), "{talk}");
    let account = render_page("account", &dir, "");
    assert!(account.contains("حساب ONYX"), "{account}");
    assert!(account.contains("تسجيل الدخول"), "{account}");
    assert!(account.contains("FeatureDisabled"), "{account}");
    // بلا تأكيد وخاصة: رفض بلا أثر.
    assert_eq!(
        handle_action("talk", &dir, "action=create-room"),
        "TEAM16_NEEDS_CONFIRM"
    );
    assert_eq!(
        handle_action("account", &dir, "action=sign-in&confirm=1&private=1"),
        "TEAM16_PRIVATE_BLOCKED"
    );
    // بتأكيد: حجب بقرار cef_ffi نفسه وبسببه.
    assert_eq!(
        handle_action("talk", &dir, "action=create-room&confirm=1"),
        "TEAM16_TALK blocked reason=disabled-by-decision"
    );
    assert_eq!(
        handle_action("account", &dir, "action=sign-in&confirm=1"),
        "TEAM16_ACCOUNT blocked reason=feature-disabled"
    );
    // خاصة: لا حالة حساب معروضة.
    let account_private = render_page("account", &dir, "private=1");
    assert!(
        account_private.contains("لا تُعرض ولا تُضبط من نافذة خاصة"),
        "{account_private}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn team15_team14_fields_live_pages() {
    // TEAM15: حقول/بوابات TEAM14 موصلة بالصفحات
    // الحية فعلًا: ميزة حساب/ترجمة تلقائية، Talk
    // NTP، وقاموس حالة الحساب. بحث بلا اقتراحات
    // (SPEC بند 39).
    let dir = tmpdir("team15-fields");
    std::fs::write(
        dir.join("history.txt"),
        "1\thttps://example.com/rust\trust browser\n",
    )
    .unwrap();

    // بحث (SPEC بند 39): لا اقتراحات بحث إطلاقًا —
    // لا بطاقة إعدادات ولا أفعال تهيئة/تشغيل، ولو
    // السجل مطابق ولو مفاتيح قديمة مزروعة في
    // البروفايل؛ أفعال الاقتراحات القديمة مجهولة
    // ولا تكتب شيئًا. النتائج المحلية باقية.
    config_set(&dir, "search.suggest_enabled", "1");
    config_set(&dir, "brave.enable_search_suggestions_by_default", "1");
    let html = render_page("search", &dir, "q=rust");
    assert!(html.contains("rust browser"), "{html}");
    for banned in [
        "اقتراحات البحث",
        "اقتراحات محلية",
        "set-suggestions",
        "prepare-first-run",
        "search.suggest_enabled",
        "enable_search_suggestions_by_default",
        "suggest",
    ] {
        assert!(!html.contains(banned), "{banned} في {html}");
    }
    // صفحة تفصيل خدمة البحث في الخدمات بلا اقتراحات أيضًا.
    let detail = render_page("services", &dir, "service=search");
    for banned in [
        "اقتراحات البحث",
        "set-suggestions",
        "prepare-first-run",
        "suggest",
    ] {
        assert!(!detail.contains(banned), "{banned} في {detail}");
    }
    for action in [
        "action=prepare-first-run&country=DE&confirm=1",
        "action=set-suggestions&value=1&confirm=1",
        "action=set-suggestions&value=0&confirm=1&private=1",
    ] {
        let out = handle_action("search", &dir, action);
        assert!(
            out.starts_with("STAGE7_UNKNOWN_ACTION"),
            "{action} -> {out}"
        );
    }
    // المفاتيح القديمة كما هي: لا قراءة تفعّل ولا كتابة جديدة.
    assert_eq!(config_get(&dir, "search.suggest_enabled"), "1");

    // ترجمة: «دائمًا» محفوظة ومحجوبة بالميزة،
    // وتفعيل الميزة من بطاقتها يفتح التلقائي.
    assert_eq!(
        handle_action(
            "translate",
            &dir,
            "action=set-lang-pref&lang=en&pref=always&confirm=1"
        ),
        "TEAM15_TRANSLATE_LANG_PREF lang=en pref=always"
    );
    let html = render_page("translate", &dir, "");
    assert!(html.contains("ميزة الترجمة التلقائية: معطّلة"), "{html}");
    assert!(html.contains("محجوب بالميزة"), "{html}");
    assert_eq!(
        handle_action(
            "services",
            &dir,
            "action=set-feature&service=translate&feature=feature.BraveEnableAutoTranslate&value=1&confirm=1"
        ),
        "TEAM15_FEATURE service=translate feature=feature.BraveEnableAutoTranslate enabled=1"
    );
    let html = render_page("services", &dir, "service=translate");
    assert!(html.contains("الترجمة التلقائية كما الأصل"), "{html}");
    assert!(html.contains("تلقائي: نعم"), "{html}");

    // حساب: بوابة مطفأة افتراضيًا، تابعة تفتح
    // العملية وإعداد البروفايل يفرق جوابه،
    // والقاموس المحفوظ يظهر بلا أي توكن.
    let mut prefs = AccountStatePrefs::load_and_migrate(&dir).unwrap();
    prefs
        .set_logged_in("user@example.com", "enc-auth-secret")
        .unwrap();
    prefs
        .add_verification(
            "enc-verify-secret",
            onyx_rust_account::brave_account_mojom::VerificationIntent::LoggedInIntent(
                onyx_rust_account::brave_account_mojom::LoggedInVerificationIntent::KChangePassword,
            ),
        )
        .unwrap();
    let html = render_page("services", &dir, "service=account");
    assert!(html.contains("بوابة الحساب وحالته كما الأصل"), "{html}");
    assert!(html.contains("FeatureDisabled"), "{html}");
    assert!(html.contains("logged-in"), "{html}");
    assert!(html.contains("user@example.com"), "{html}");
    assert!(!html.contains("enc-auth-secret"), "{html}");
    assert!(!html.contains("enc-verify-secret"), "{html}");
    handle_action(
        "services",
        &dir,
        "action=set-feature&service=account&feature=feature.EmailAliases&value=1&confirm=1",
    );
    assert_eq!(
        handle_action(
            "services",
            &dir,
            "action=set-email-aliases-enabled&service=account&value=0&confirm=1"
        ),
        "TEAM15_ACCOUNT enabled=1 for_profile=0"
    );
    // إلغاء تحقق ثم خروج محلي من الصفحة نفسها.
    assert_eq!(
        handle_action(
            "services",
            &dir,
            "action=account-clear-verification&service=account&confirm=1"
        ),
        "TEAM15_ACCOUNT_STATE action=account-clear-verification ok=1"
    );
    assert_eq!(
        handle_action(
            "services",
            &dir,
            "action=account-sign-out&service=account&confirm=1"
        ),
        "TEAM15_ACCOUNT_STATE action=account-sign-out ok=1"
    );
    let html = render_page("services", &dir, "service=account");
    assert!(html.contains("logged-out"), "{html}");
    assert!(!html.contains("user@example.com"), "{html}");

    // Talk: ودجت NTP ظاهر افتراضيًا، إخفاؤه من
    // بطاقته يخفيه من صفحة التبويب الجديد،
    // وسياسة التعطيل تحجبه ولو الإظهار مفعّلًا.
    assert!(render_page("newtab", &dir, "").contains("بدء مكالمة"));
    assert_eq!(
        handle_action(
            "services",
            &dir,
            "action=set-talk-show&service=talk&value=0&confirm=1"
        ),
        "TEAM15_TALK_SHOW enabled=0 widget=0"
    );
    assert!(!render_page("newtab", &dir, "").contains("بدء مكالمة"));
    handle_action(
        "services",
        &dir,
        "action=set-talk-show&service=talk&value=1&confirm=1",
    );
    config_set(
        &dir,
        crate::service_fields::TALK_DISABLED_BY_POLICY_KEY,
        "1",
    );
    assert!(!render_page("newtab", &dir, "").contains("بدء مكالمة"));
    let html = render_page("services", &dir, "service=talk");
    assert!(html.contains("DisabledByPolicy"), "{html}");
    // خاصة: لا ودجت ولا ضبط.
    assert!(!render_page("newtab", &dir, "private=1").contains("بدء مكالمة"));
    assert_eq!(
        handle_action(
            "services",
            &dir,
            "action=set-talk-show&service=talk&value=0&confirm=1&private=1"
        ),
        "TEAM15_FIELD_PRIVATE_BLOCKED"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn team12_sync_p3a_brave_defaults_live_pages() {
    // بند 40: Sync ملغاة (محلي فقط)؛ P3A مفعّل
    // افتراضيًا كما Brave Browser بلا موافقة ثانية،
    // ولا إرسال بلا وجهة محلية.
    let dir = tmpdir("team12-sync-p3a");
    let sync = render_page("services", &dir, "service=sync");
    assert!(sync.contains("المزامنة ملغاة بقرار عبد الله"), "{sync}");
    assert!(!sync.contains("set-sync-type"));
    assert!(!sync.contains("name=endpoint"));
    assert!(!sync.contains("أوافق صراحة على الإرسال"));
    assert!(!sync.contains("تفعيل بقراري"));
    let p3a = render_page("services", &dir, "service=p3a");
    assert!(p3a.contains("جمع البيانات كما الأصل"), "{p3a}");
    assert!(p3a.contains("افتراضي Brave Browser مفعّل"));
    assert!(p3a.contains("onyx.tabs.open_count"));
    assert!(p3a.contains("لا مجمّع منشور"));
    // بروفايل جديد: إقرار الإشعار بافتراضي
    // first_run كما الأصل، لا «غير مقرّ به».
    assert!(p3a.contains("إشعار P3A مقرّ به"), "{p3a}");
    assert!(!p3a.contains("أوافق صراحة على الإرسال"));
    // بوابة النموذج: P3A مفعّل بلا وجهة = غير
    // مهيأ لا مطفأ؛ Sync مطفأ بقرار.
    let models = crate::integration::page_models_for_dir(&dir);
    let gate = |key: &str| models.iter().find(|m| m.service.key() == key).unwrap().gate;
    assert_eq!(gate("p3a"), onyx_rust_services::Gate::NotConfigured);
    assert_eq!(gate("sync"), onyx_rust_services::Gate::DisabledByDecision);
    // أنواع Sync ملغاة: رفض بلا كتابة ولو بتأكيد.
    let log = handle_action(
        "services",
        &dir,
        "action=set-sync-type&service=sync&type=bookmarks&value=1&confirm=1",
    );
    assert!(log.contains("SERVICES_LOCAL_ONLY_CANCELLED"), "{log}");
    assert_eq!(config_get(&dir, "sync_type_bookmarks"), "");
    assert_eq!(
        handle_action(
            "services",
            &dir,
            "action=set-sync-everything&service=sync&value=1&confirm=1&private=1"
        ),
        "SERVICES_PRIVATE_BLOCKED"
    );
    assert_eq!(config_get(&dir, "sync_everything"), "");
    // نبض الاستعمال وإقرار الإشعار وحذف P3A المحلي.
    handle_action(
        "services",
        &dir,
        "action=set-stats-ping&service=p3a&value=0&confirm=1",
    );
    assert_eq!(config_get(&dir, "service_p3a_stats_ping"), "0");
    handle_action(
        "services",
        &dir,
        "action=ack-p3a-notice&service=p3a&confirm=1",
    );
    assert_eq!(config_get(&dir, "service_p3a_notice_ack"), "1");
    let log = handle_action(
        "services",
        &dir,
        "action=delete-p3a-local&service=p3a&confirm=1",
    );
    assert!(log.contains("enabled=0"), "{log}");
    assert_eq!(config_get(&dir, "service_p3a_enabled"), "0");
    // الحذف يكتب إقرارًا "0" صريحًا فلا يعود
    // افتراضي first_run صامتًا.
    assert_eq!(config_get(&dir, "service_p3a_notice_ack"), "0");
    // تفعيل Sync ملغى؛ حذف المحلي القديم تنظيف يمسح
    // مفاتيح مزروعة قديمة.
    assert!(
        handle_action("services", &dir, "action=enable&service=sync&confirm=1")
            .contains("SERVICES_LOCAL_ONLY_CANCELLED")
    );
    config_set(&dir, "service_sync_enabled", "1");
    config_set(&dir, "sync_type_bookmarks", "1");
    assert_eq!(
        handle_action("sync", &dir, "action=delete-local"),
        "SYNC_DELETE_LOCAL_NEEDS_CONFIRM"
    );
    assert_eq!(
        handle_action("sync", &dir, "action=delete-local&confirm=1"),
        "SYNC_LOCAL_DELETED"
    );
    assert_eq!(config_get(&dir, "service_sync_enabled"), "");
    assert_eq!(config_get(&dir, "sync_type_bookmarks"), "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn team10_page_model_and_sixteen_endpoints_live_pages() {
    // TEAM10: PageModel ووجهات الخمس عشرة موصلة
    // بصفحات shell الحية: قائمة + تفصيل لكل خدمة
    // داخل onyx://services + بطاقة نموذج في كل
    // صفحة مخصصة قائمة. ضبط وجهة لا يفعّل ولا
    // يوافق، وBrave/فاسد/خاصة/مجهول مرفوضة.
    let dir = tmpdir("team10-pagemodel");
    let keys = [
        "sync",
        "translate",
        "assistant",
        "news",
        "search",
        "account",
        "talk",
        "updates",
        "p3a",
        "web-discovery",
        "psst",
        "email-aliases",
        "tor",
        "rewards",
        "ads",
    ];
    let html = render_page("services", &dir, "");
    assert_eq!(html.matches("البوابة:").count(), 15);
    for key in keys {
        assert!(
            html.contains(&format!("onyx://services?service={key}")),
            "detail link {key}"
        );
        let detail = render_page("services", &dir, &format!("service={key}"));
        if matches!(key, "sync" | "news") {
            // بند 40: ملغاة بلا نموذج وجهة/تفعيل.
            assert!(!detail.contains("name=endpoint"), "{key}: {detail}");
            assert!(detail.contains("ملغاة بقرار عبد الله"), "{key}");
        } else {
            assert!(
                detail.contains("name=endpoint"),
                "endpoint form {key}: {detail}"
            );
            assert!(detail.contains("حفظ الوجهة بقراري"), "{key}");
        }
        assert!(detail.contains("جاهزية الخادم:"), "{key}: {detail}");
        assert!(
            detail.contains("الوضع المحلي:") || detail.contains("الجاهزية المحلية:"),
            "{key}: {detail}"
        );
        assert!(detail.contains("إعدادات الخدمة"), "{key}");
        assert!(detail.contains("class='gate "), "{key}");
        // ضبط وجهة محلية لكل خدمة بتأكيد صريح:
        // تُحفظ ولا تصنع تفعيلًا ولا موافقة.
        let log = handle_action(
            "services",
            &dir,
            &format!(
                "action=set-endpoint&service={key}&confirm=1&endpoint=http%3A%2F%2F127.0.0.1%3A8443"
            ),
        );
        // TEAM12: P3A مفعّل افتراضيًا كما الأصل،
        // فوجّهة مضبوطة صراحة تجعله ReadyLocal
        // بلا موافقة ثانية؛ البقية مطفأة بلا قرار.
        if matches!(key, "sync" | "news") {
            assert!(
                log.contains("SERVICES_LOCAL_ONLY_CANCELLED"),
                "{key}: {log}"
            );
        } else if key == "p3a" {
            assert!(
                log.contains("gate=ReadyLocal") && log.contains("enabled=1 consent=1"),
                "{key}: {log}"
            );
        } else {
            assert!(
                log.contains("gate=DisabledByDecision") && log.contains("enabled=0 consent=0"),
                "{key}: {log}"
            );
        }
        assert_eq!(
            config_get(
                &dir,
                &onyx_rust_services::shell_bridge::endpoint_config_key(
                    onyx_rust_services::shell_bridge::service_from_key(key).unwrap()
                )
            ),
            if matches!(key, "sync" | "news") {
                ""
            } else {
                "http://127.0.0.1:8443"
            },
            "{key}"
        );
    }
    // تفعيل+موافقة صريحان فوق الوجهة = ReadyLocal
    // في التفصيل والقائمة وملخص التكامل معًا.
    // Sync/P3A بلا موافقة ثانية كما الأصل:
    // التفعيل وحده يكفي فوق الوجهة.
    for key in keys {
        let log = handle_action(
            "services",
            &dir,
            &format!("action=enable&service={key}&confirm=1"),
        );
        if matches!(key, "sync" | "news") {
            assert!(
                log.contains("SERVICES_LOCAL_ONLY_CANCELLED"),
                "{key}: {log}"
            );
            continue;
        }
        let log = if key == "p3a" {
            log
        } else {
            handle_action(
                "services",
                &dir,
                &format!("action=consent&service={key}&confirm=1"),
            )
        };
        assert!(log.contains("gate=ReadyLocal"), "{key}: {log}");
    }
    let models = crate::integration::page_models_for_dir(&dir);
    assert_eq!(models.len(), 15);
    assert!(models
        .iter()
        .all(|m| m.server_ready == !m.service.cancelled_local_only()));
    // فعل أساسي مفعّل فقط حيث هدف + جاهزية:
    // البحث له صفحة، وTEAM16 أعطى الحساب صفحة
    // مخصصة (`onyx://account`) ففعله يفتحها فوق
    // جاهزية الخادم، لكن عائق الميزة/التهيئة يبقى
    // معلنًا والدخول نفسه محجوب ببوابته عليها.
    // خدمة بلا هدف (الإعلانات) تبقى معطّلة رغم
    // جاهزية خادمها.
    let search = models
        .iter()
        .find(|m| m.service == onyx_rust_services::ServiceId::Search)
        .unwrap();
    assert!(search.primary_enabled);
    let account = models
        .iter()
        .find(|m| m.service == onyx_rust_services::ServiceId::Account)
        .unwrap();
    assert_eq!(account.primary_target, Some("onyx://account"));
    assert!(account.primary_enabled && account.blocker_ar.is_some());
    let ads = models
        .iter()
        .find(|m| m.service == onyx_rust_services::ServiceId::Ads)
        .unwrap();
    assert!(ads.primary_target.is_none() && !ads.primary_enabled);
    let detail = render_page("services", &dir, "service=account");
    assert!(detail.contains("onyx://account"), "{detail}");
    assert!(detail.contains("العائق الحالي:"), "{detail}");
    assert!(!detail.contains("لا صفحة مخصصة لهذه الخدمة بعد"), "{detail}");
    // وجهة Brave/بمسار/باعتماد/بلا تأكيد/خاصة/
    // مجهولة: رفض بلا كتابة فوق القائمة.
    for (query, want) in [
        (
            "action=set-endpoint&service=translate&confirm=1&endpoint=https%3A%2F%2Fsync.brave.com",
            "SERVICES_ENDPOINT_REJECTED",
        ),
        (
            "action=set-endpoint&service=translate&confirm=1&endpoint=https%3A%2F%2Fexample.com%2Fpath",
            "SERVICES_ENDPOINT_REJECTED",
        ),
        (
            "action=set-endpoint&service=translate&confirm=1&endpoint=https%3A%2F%2Fuser%3Apass%40example.com",
            "SERVICES_ENDPOINT_REJECTED",
        ),
        (
            "action=set-endpoint&service=translate&endpoint=https%3A%2F%2Fexample.com",
            "SERVICES_NEEDS_CONFIRM",
        ),
        (
            "action=set-endpoint&service=translate&confirm=1&private=1&endpoint=https%3A%2F%2Fexample.com",
            "SERVICES_PRIVATE_BLOCKED",
        ),
        (
            "action=set-endpoint&service=nope&confirm=1&endpoint=https%3A%2F%2Fexample.com",
            "SERVICES_UNKNOWN_SERVICE",
        ),
        (
            "action=set-endpoint&service=translate&confirm=1&endpoint=https%3A%2F%2Fworkers.cloudflare.com",
            "SERVICES_ENDPOINT_REJECTED",
        ),
        (
            "action=set-endpoint&service=translate&confirm=1&endpoint=https%3A%2F%2Fexample.com",
            "SERVICES_ENDPOINT_REJECTED",
        ),
    ] {
        assert!(handle_action("services", &dir, query).contains(want), "{query}");
        assert_eq!(config_get(&dir, "service_translate_endpoint"), "http://127.0.0.1:8443");
    }
    // قيمة مزروعة فاسدة لا تُعاد طباعتها في الصفحة.
    config_set(
        &dir,
        "service_ads_endpoint",
        "https://user:planted-secret@example.com",
    );
    let detail = render_page("services", &dir, "service=ads");
    assert!(!detail.contains("planted-secret"), "{detail}");
    assert!(detail.contains("مرفوضة"), "{detail}");
    // مسح الوجهة يرجع غير مهيأة ولو القراران قائمان.
    let log = handle_action(
        "services",
        &dir,
        "action=clear-endpoint&service=ads&confirm=1",
    );
    assert!(log.contains("gate=NeedsOwnService"), "{log}");
    assert_eq!(config_get(&dir, "service_ads_endpoint"), "");
    // عائقا الأخبار/المساعد المحليان يُحسمان
    // بقرار صريح من صفحة التفصيل لا بالاستنتاج.
    let news = page_model_for(&dir, onyx_rust_services::ServiceId::News).unwrap();
    assert!(!news.local_ready && news.blocker_ar.is_some());
    // أخبار ملغاة: اشتراك محلي مرفوض ولا جاهزية.
    assert!(handle_action(
        "services",
        &dir,
        "action=local-opt-in&service=news&confirm=1"
    )
    .contains("SERVICES_LOCAL_ONLY_CANCELLED"));
    assert!(
        !page_model_for(&dir, onyx_rust_services::ServiceId::News)
            .unwrap()
            .local_ready
    );
    let leo = page_model_for(&dir, onyx_rust_services::ServiceId::Leo).unwrap();
    assert!(!leo.local_ready && leo.blocker_ar.is_some());
    handle_action(
        "services",
        &dir,
        "action=accept-agreement&service=assistant&confirm=1",
    );
    assert!(
        page_model_for(&dir, onyx_rust_services::ServiceId::Leo)
            .unwrap()
            .local_ready
    );
    // بطاقة النموذج حية في الصفحات المخصصة السبع.
    for page in ["sync", "translate", "leo", "news", "tor", "rewards"] {
        let html = render_page(page, &dir, "");
        assert!(html.contains("البوابة:"), "{page}");
        assert!(html.contains("onyx://services?service="), "{page}: {html}");
    }
    // FIX-A: صفحة البحث لم تعد واجهة خدمة غريبة؛
    // فعلها الأساسي محرك البحث المختار فقط.
    let html = render_page("search", &dir, "");
    assert!(!html.contains("البوابة:"), "search: {html}");
    // مجهول التفصيل صريح بلا نموذج تهيئة.
    let html = render_page("services", &dir, "service=nope");
    assert!(html.contains("خدمة غير معروفة") && !html.contains("name=endpoint"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn news_playlist_leo_local_flow() {
    let dir = tmpdir("flow");
    // بند 40: أخبار ملغاة — إضافة/جلب/اكتشاف مرفوضة
    // ولا خلاصة تُعرض ولو وصل محتوى للمضيف.
    assert!(handle_action(
        "news",
        &dir,
        "action=add-feed&url=https%3A%2F%2Fexample.com%2Ffeed.xml&title=x"
    )
    .starts_with("LOCAL_ONLY_CANCELLED"));
    let log = ingest(
        "news-feed",
        &dir,
        "feed=https%3A%2F%2Fexample.com%2Ffeed.xml&status=200",
        "<rss><channel><item><title>خبر</title><link>https://example.com/1</link></item></channel></rss>",
    );
    assert!(log.contains("LOCAL_ONLY_CANCELLED"), "{log}");
    assert!(fetch_spec(
        "news",
        &dir,
        "action=refresh&feed=https%3A%2F%2Fexample.com%2Ffeed.xml"
    )
    .is_empty());
    let news = render_page("news", &dir, "");
    assert!(news.contains("الأخبار ملغاة بقرار عبد الله"), "{news}");
    assert!(!news.contains("add-feed"));
    // المساعد بلا قرارات: بوابة مغلقة، لا جواب مخترع
    // (TEAM12: اتفاق أولًا، ثم بعد القرارات كلها
    // تظهر بوابة الوجهة).
    let log = handle_action("leo", &dir, "action=send&text=hello");
    assert_eq!(log, "LEO_SEND_AGREEMENT_REQUIRED");
    config_set(&dir, "service_assistant_agreement", "1");
    config_set(&dir, "service_assistant_enabled", "1");
    config_set(&dir, "service_assistant_consent", "1");
    let log = handle_action("leo", &dir, "action=send&text=hello");
    assert_eq!(log, "LEO_SEND_NO_ENDPOINT");
    assert!(fetch_spec("leo", &dir, "action=send").is_empty());
    assert!(render_page("leo", &dir, "").contains("لا جواب"));
    // Playlist
    assert!(handle_action(
        "playlist",
        &dir,
        "action=add&url=https%3A%2F%2Fexample.com%2Fv.mp4&title=v"
    )
    .starts_with("PLAYLIST_ADDED"));
    assert!(render_page("playlist", &dir, "play=0").contains("<video"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sync_export_import_merge_and_private_block() {
    // بند 40: مزامنة ملغاة — تصدير/استيراد مرفوضان
    // بلا ملف حزمة ولا دمج، ولو تأكيد وكلمة سر.
    let a = tmpdir("sync-a");
    let b = tmpdir("sync-b");
    write_file(&a, "bookmarks.txt", "موقع\thttps://example.com\t\t1\n");
    let bundle_path = a.join("bundle.txt");
    for action in ["export", "import", "validate-qr"] {
        let q = format!(
            "action={action}&confirm=1&path={}&passphrase=passphrase-123",
            url_encode(&bundle_path.to_string_lossy())
        );
        assert_eq!(
            handle_action_body("sync", &a, &q),
            format!("LOCAL_ONLY_CANCELLED page=sync action={action}")
        );
    }
    assert!(!bundle_path.exists());
    assert!(read_file(&b, "bookmarks.txt").is_empty());
    let sync = render_page("sync", &a, "");
    assert!(sync.contains("المزامنة ملغاة بقرار عبد الله"), "{sync}");
    assert!(!sync.contains("action value=export"));
    let _ = std::fs::remove_dir_all(&a);
    let _ = std::fs::remove_dir_all(&b);
}

/// هجوم C6-FIX2-SYNC (إعادة هجوم TEAM6-FINAL-VERIFY):
/// هدف تصدير رابط مزروع لضحية مع `overwrite=1` كان
/// يمسح الضحية بـ`fs::write`، وملف المفاتيح كان
/// بمؤقت متوقع. الآن: الضحايا سليمة حرفيًا، الوجهات
/// ملفات حقيقية 0600، والمؤقت المتوقع لا يُلمس.
#[cfg(unix)]
#[test]
fn fix2_sync_export_and_keys_planted_symlink_attack() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let dir = tmpdir("fix2-sync");
    let outside = tmpdir("fix2-sync-outside");
    let mode = |p: &Path| std::fs::symlink_metadata(p).unwrap().permissions().mode() & 0o777;
    let export_q = |target: &Path, overwrite: bool| {
        format!(
            "action=export&confirm=1&path={}&passphrase=passphrase-123{}",
            url_encode(&target.to_string_lossy()),
            if overwrite { "&overwrite=1" } else { "" }
        )
    };

    // 1) هدف رابط لضحية قائمة: بلا overwrite رفض
    // والرابط والضحية كما هما؛ معه تصدير يستبدل
    // الرابط نفسه ولا يمس الضحية.
    let victim = outside.join("victim.txt");
    std::fs::write(&victim, "VICTIM-ORIGINAL").unwrap();
    let target = dir.join("bundle.txt");
    symlink(&victim, &target).unwrap();
    // بند 40: تصدير مزامنة ملغى، فالرابط والضحية
    // كما هما ولو overwrite.
    for overwrite in [false, true] {
        assert_eq!(
            handle_action_body("sync", &dir, &export_q(&target, overwrite)),
            "LOCAL_ONLY_CANCELLED page=sync action=export"
        );
    }
    assert!(std::fs::symlink_metadata(&target)
        .unwrap()
        .file_type()
        .is_symlink());
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM-ORIGINAL");

    // 2) رابط متدلٍّ: موجود بـlstat فلا استبدال صامت
    // بلا overwrite.
    let dangling = dir.join("dangling.txt");
    symlink(outside.join("no-such-victim.txt"), &dangling).unwrap();
    assert_eq!(
        handle_action_body("sync", &dir, &export_q(&dangling, false)),
        "LOCAL_ONLY_CANCELLED page=sync action=export"
    );
    assert!(std::fs::symlink_metadata(&dangling)
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(!outside.join("no-such-victim.txt").exists());

    // 3) مجلد أب جديد: يُنشأ 0700 والملف 0600.
    let nested = dir.join("new-parent").join("bundle.txt");
    let log = handle_action_body("sync", &dir, &export_q(&nested, false));
    assert_eq!(log, "LOCAL_ONLY_CANCELLED page=sync action=export");
    assert!(!nested.exists());

    // 4) مفاتيح: رابطان مزروعان في الوجهة والمؤقت
    // المتوقع القديم معًا؛ الضحيتان سليمتان، الوجهة
    // ملف حقيقي 0600 بالمفتاح فقط، والمؤقت المتوقع
    // لم يُستعمل ولا حُذف.
    let keys_victim = outside.join("keys-victim.txt");
    let tmp_victim = outside.join("tmp-victim.txt");
    std::fs::write(&keys_victim, "leo_key=victim-key\nVICTIM-ORIGINAL\n").unwrap();
    std::fs::write(&tmp_victim, "VICTIM-ORIGINAL").unwrap();
    symlink(&keys_victim, dir.join("stage7-keys.txt")).unwrap();
    symlink(&tmp_victim, dir.join("stage7-keys.txt.tmp")).unwrap();
    // القراءة نفسها لا تتبع الرابط: لا مفتاح من الضحية.
    assert!(key_get(&dir, "leo_key").is_empty());
    key_set(&dir, "leo_key", "secret-xyz");
    assert_eq!(
        std::fs::read_to_string(&keys_victim).unwrap(),
        "leo_key=victim-key\nVICTIM-ORIGINAL\n"
    );
    assert_eq!(
        std::fs::read_to_string(&tmp_victim).unwrap(),
        "VICTIM-ORIGINAL"
    );
    let keys_path = dir.join("stage7-keys.txt");
    let meta = std::fs::symlink_metadata(&keys_path).unwrap();
    assert!(meta.is_file() && !meta.file_type().is_symlink());
    assert_eq!(mode(&keys_path), 0o600);
    assert_eq!(key_get(&dir, "leo_key"), "secret-xyz");
    assert!(!std::fs::read_to_string(&keys_path)
        .unwrap()
        .contains("VICTIM"));
    assert!(std::fs::symlink_metadata(dir.join("stage7-keys.txt.tmp"))
        .unwrap()
        .file_type()
        .is_symlink());

    // 5) لا بقايا مؤقت عشوائي بعد النجاح.
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(!name.contains(".tmp-"), "leftover temp {name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn s7_fixes_chunk_pending_notice_key_sync() {
    let dir = tmpdir("s7fix");
    let other = tmpdir("s7fix-other");
    // ترجمة طويلة: مواصفات متعددة لا اقتطاع (S7-02)
    handle_action_body(
        "translate",
        &dir,
        "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A5000%2Ftranslate&target=ar&key=secret-key-1",
    );
    let long = "word ".repeat(4000);
    write_file(&dir, "translate-pending.txt", &long);
    let spec = fetch_spec("translate", &dir, "action=service");
    let total = spec.matches("===\n").count() + 1;
    assert!(total >= 3, "chunks in spec: {total}");
    // إعادة طلب المواصفة لا تعيد إرسال المهمة نفسها.
    assert!(fetch_spec("translate", &dir, "action=service").is_empty());
    // دمج قطع مرتبة بهوية المهمة وعددها الفعلي
    for i in 0..total {
        let log = ingest(
            "translate-service",
            &dir,
            &format!("status=200&chunk={i}&total={total}"),
            &format!("{{\"translatedText\":\"part{i}\"}}"),
        );
        if i + 1 < total {
            assert!(log.contains("CHUNK"), "{log}");
        } else {
            assert!(log.contains(&format!("chunks={total}")), "{log}");
        }
    }
    let result = read_file(&dir, "translate-result.txt");
    assert!(result.contains("part0") && result.contains(&format!("part{}", total - 1)));
    // اكتشاف بانتظار تأكيد (S7-08)
    let log = ingest(
        "playlist-detect",
        &dir,
        "url=https%3A%2F%2Fexample.com%2Fp&title=p",
        "<video src=\"https://example.com/v.mp4\"></video>",
    );
    assert!(log.contains("pending=1"), "{log}");
    assert!(load_playlist(&dir).is_empty());
    assert!(render_page("playlist", &dir, "").contains("بانتظار تأكيدك"));
    assert!(handle_action("playlist", &dir, "action=confirm-detected").contains("added=1"));
    assert_eq!(load_playlist(&dir).len(), 1);
    // javascript media rejected
    assert_eq!(
        handle_action(
            "playlist",
            &dir,
            "action=add&url=javascript%3Aalert(1)%2F%2Fx.mp4"
        ),
        "PLAYLIST_ADD_REJECTED"
    );
    // NOTICE معزول لكل مجلد (S7-06)
    set_notice(&dir, "notice-for-dir-only");
    assert!(!render_page("news", &other, "").contains("notice-for-dir-only"));
    assert!(render_page("news", &dir, "").contains("notice-for-dir-only"));
    // حذف مفتاح + صلاحيات (S7-05)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("stage7-keys.txt"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
    assert_eq!(
        handle_action("translate", &dir, "action=clear-key&confirm=1"),
        "TRANSLATE_KEY_CLEARED"
    );
    assert!(key_get(&dir, "translate_key").is_empty());
    // مزامنة ملغاة (بند 40): لا تصدير ولو كلمة قوية/موجود.
    let bundle = dir.join("b.txt");
    std::fs::write(&bundle, "old").unwrap();
    let q = format!(
        "action=export&confirm=1&path={}&passphrase=short",
        url_encode(&bundle.to_string_lossy())
    );
    assert_eq!(
        handle_action_body("sync", &dir, &q),
        "LOCAL_ONLY_CANCELLED page=sync action=export"
    );
    let q = format!(
        "action=export&confirm=1&path={}&passphrase=passphrase-123",
        url_encode(&bundle.to_string_lossy())
    );
    assert_eq!(
        handle_action_body("sync", &dir, &q),
        "LOCAL_ONLY_CANCELLED page=sync action=export"
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn reader_ingest_and_translate_glossary() {
    let dir = tmpdir("reader");
    let html = "<html><title>مقال</title><body><article>\
        <p>فقرة طويلة أولى في المقال تشرح الفكرة الأساسية بوضوح كافٍ للقارئ هنا اليوم وتضيف سياقًا مهمًا يساعد على فهم الموضوع من جوانبه المختلفة كلها دون إطالة مملة أو حشو زائد.</p>\
        <p>فقرة طويلة ثانية تضيف تفاصيل وأمثلة عملية تدعم الفكرة وتوضحها أكثر للقارئ وتربطها بتجارب يومية يعرفها جيدًا حتى تصبح المعلومة قريبة وسهلة التطبيق في حياته.</p>\
        <p>فقرة طويلة ثالثة تختم المقال بخلاصة عملية يمكن تطبيقها مباشرة بعد القراءة وتترك القارئ بصورة كاملة وواضحة عن الفكرة وخطوات تنفيذها بهدوء وثقة.</p>\
        </article></body></html>";
    let log = ingest("reader", &dir, "url=https%3A%2F%2Fexample.com%2Fa", html);
    assert!(log.contains("readable=1"), "{log}");
    assert!(render_page("reader", &dir, "").contains("فقرة طويلة أولى"));
    let log = handle_action("translate", &dir, "action=glossary&text=hello+world");
    assert!(log.contains("matched=2"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn conf3_translate_merge_sync_and_playlist_leaks() {
    let dir = tmpdir("conf3");
    // S7-02/REV3-06: قطعة بلا مهمة نشطة أو خارج
    // تسلسلها لا تصنع نتيجة كاملة ولا تمس القديمة،
    // وإلغاء المهمة يمسح قطعها.
    write_file(&dir, "translate-result.txt", "old-result");
    let log = ingest(
        "translate-service",
        &dir,
        "status=200&chunk=5&total=2",
        "{\"translatedText\":\"part5\"}",
    );
    assert!(log.contains("STALE"), "{log}");
    assert_eq!(read_file(&dir, "translate-result.txt"), "old-result");
    handle_action_body(
        "translate",
        &dir,
        "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Ft&target=ar",
    );
    let long = "word ".repeat(2000);
    write_file(&dir, "translate-pending.txt", &long);
    let spec = fetch_spec("translate", &dir, "action=service");
    let total = spec.matches("===\n").count() + 1;
    assert!(total >= 2, "chunks: {total}");
    let log = ingest(
        "translate-service",
        &dir,
        &format!("status=200&chunk=0&total={total}"),
        "{\"translatedText\":\"part0\"}",
    );
    assert!(log.contains("CHUNK got=1"), "{log}");
    // بدء ثانية أثناء الأولى مرفوض بانشغال صريح.
    let log = handle_action("translate", &dir, "action=service&text=hello");
    assert!(log.contains("TRANSLATE_SERVICE_BUSY"), "{log}");
    assert_eq!(read_file(&dir, "translate-pending.txt"), long);
    // إلغاء يمسح القطع، وقطعة متأخرة بعده تُرفض.
    assert_eq!(
        handle_action("translate", &dir, "action=cancel-service"),
        "TRANSLATE_SERVICE_CANCELLED"
    );
    assert!(read_file(&dir, "translate-parts.txt").is_empty());
    let log = ingest(
        "translate-service",
        &dir,
        &format!("status=200&chunk=1&total={total}"),
        "{\"translatedText\":\"late\"}",
    );
    assert!(log.contains("STALE"), "{log}");
    assert_eq!(read_file(&dir, "translate-result.txt"), "old-result");
    let log = handle_action("translate", &dir, "action=service&text=hello");
    assert!(log.contains("TRANSLATE_SERVICE_START"), "{log}");
    assert!(read_file(&dir, "translate-parts.txt").is_empty());
    handle_action("translate", &dir, "action=cancel-service");
    // معاينة 4000 كما هي تعني النص الكامل، وأي تعديل
    // يعني نص الخانة فقط.
    let long = "word ".repeat(2000);
    write_file(&dir, "translate-pending.txt", &long);
    let preview: String = long.chars().take(4000).collect();
    assert_eq!(effective_translate_text(&dir, &preview), long);
    assert_eq!(effective_translate_text(&dir, "edited"), "edited");
    assert_eq!(read_file(&dir, "translate-pending.txt"), "edited");
    // Playlist/أخبار مزروعة ببيانات اعتماد لا تُحمَّل.
    write_file(
        &dir,
        "playlist.txt",
        "bad\thttps://user:pass@example.com/v.mp4\tvideo\thttps://example.com/w?token=s\t1\n\
         good\thttps://example.com/a.mp3\tbogus\thttps://u:p@example.com/w?token=s\t2\n",
    );
    let items = load_playlist(&dir);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].kind, "audio");
    assert_eq!(items[0].page_url, "https://example.com/w");
    assert!(!render_page("playlist", &dir, "play=0").contains("pass"));
    write_file(
        &dir,
        "news-feeds.txt",
        "https://user:pass@example.com/feed.xml\tbad\nhttps://example.com/feed.xml\tgood\n",
    );
    assert_eq!(load_feeds(&dir).len(), 1);
    // مزامنة ملغاة (بند 40): سر في السجل لا يخرج
    // بحزمة لأن لا تصدير/استيراد أصلًا.
    write_file(
        &dir,
        "history.txt",
        &format!(
            "{0}\thttps://example.com\tموقع\n{0}\tonyx://sync?action=export&passphrase=topsecret12\tمزامنة\n",
            now_unix()
        ),
    );
    let bundle_path = dir.join("bundle.txt");
    let q = format!(
        "action=export&confirm=1&path={}&passphrase=passphrase-123",
        url_encode(&bundle_path.to_string_lossy())
    );
    assert_eq!(
        handle_action_body("sync", &dir, &q),
        "LOCAL_ONLY_CANCELLED page=sync action=export"
    );
    assert!(!bundle_path.exists());
    let other = tmpdir("conf3-other");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn c6s7_discovered_internal_sync_secrets_and_qr() {
    let dir = tmpdir("c6s7");
    // اكتشاف من صفحة عامة: داخلي لا يُعرض للتأكيد،
    // وعام يُعرض؛ وتأكيد جماعي لمعلّق مزروع يرفضه.
    let log = ingest(
        "news-discover",
        &dir,
        "url=https%3A%2F%2Fexample.com%2Fnews&title=n",
        "<link rel=\"alternate\" type=\"application/rss+xml\" href=\"http://127.0.0.1:9/feed.xml\">\
         <link rel=\"alternate\" type=\"application/atom+xml\" href=\"/atom.xml\">",
    );
    assert!(log.contains("LOCAL_ONLY_CANCELLED"), "{log}");
    assert!(!render_page("news", &dir, "").contains("127.0.0.1"));
    write_file(
        &dir,
        "news-pending.txt",
        "http://192.168.1.1/feed.xml\tplanted\nhttps://example.com/atom.xml\tok\n",
    );
    let log = handle_action("news", &dir, "action=confirm-discovered");
    assert_eq!(
        log,
        "LOCAL_ONLY_CANCELLED page=news action=confirm-discovered"
    );
    let log = ingest(
        "playlist-detect",
        &dir,
        "url=https%3A%2F%2Fexample.com%2Fwatch&title=w",
        "<video src=\"http://169.254.169.254/v.mp4\"></video><video src=\"/ok.mp4\"></video>",
    );
    assert!(log.contains("pending=1"), "{log}");
    // إضافة يدوية محلية تبقى مشروعة (خدمة المستخدم).
    assert!(handle_action(
        "playlist",
        &dir,
        "action=add&url=http%3A%2F%2F127.0.0.1%3A9%2Flocal.mp4&title=local"
    )
    .starts_with("PLAYLIST_ADDED"));
    // مزامنة: سر متنكر الترميز وبارامترات أسرار
    // وعناوين داخلية خارجية لا تعبر الاستيراد.
    write_file(
        &dir,
        "history.txt",
        &format!(
            "{0}\thttps://example.com/a?token=secret&x=1\tموقع\n{0}\tonyx%253A%252F%252Fsync%253Faction%253Dexport%2526passphrase%253Dtopsecret12\tمزامنة\n",
            now_unix()
        ),
    );
    write_file(
        &dir,
        "bookmarks.txt",
        "موقع\thttps://example.com/b?api_key=secret&y=2\t\t1\n",
    );
    write_file(
        &dir,
        "playlist.txt",
        "bad\thttp://127.0.0.1:9/v.mp4\tvideo\thttps://example.com/w\t1\n\
         good\thttps://example.com/a.mp3\taudio\thttps://example.com/w\t2\n",
    );
    write_file(
        &dir,
        "news-feeds.txt",
        "http://10.0.0.5/feed.xml\tbad\nhttps://example.com/feed.xml\tgood\n",
    );
    // مزامنة ملغاة: لا حزمة ولا استيراد ولا QR،
    // والأسرار المزروعة لا تغادر ولا تُعرض.
    let bundle_path = dir.join("bundle.txt");
    let q = format!(
        "action=export&confirm=1&path={}&passphrase=passphrase-123",
        url_encode(&bundle_path.to_string_lossy())
    );
    assert_eq!(
        handle_action_body("sync", &dir, &q),
        "LOCAL_ONLY_CANCELLED page=sync action=export"
    );
    assert!(!bundle_path.exists());
    let other = tmpdir("c6s7-other");
    let seed = "cd".repeat(32);
    let qr_path = dir.join("qr.json");
    std::fs::write(
        &qr_path,
        format!(
            "{{\"version\":\"2\",\"sync_code_hex\":\"{seed}\",\"not_after\":\"{}\"}}",
            now_unix() + 600
        ),
    )
    .unwrap();
    let q = format!(
        "action=validate-qr&path={}",
        url_encode(&qr_path.to_string_lossy())
    );
    assert_eq!(
        handle_action("sync", &dir, &q),
        "LOCAL_ONLY_CANCELLED page=sync action=validate-qr"
    );
    assert!(!render_page("sync", &dir, "").contains(&seed));
    // تفضيلات قراءة قديمة تُقرأ، والجديدة بمفتاح الأصل.
    write_file(&dir, "stage7.txt", "reader_font=22\n");
    assert!(render_page("reader", &dir, "").contains("value=22"));
    handle_action(
        "reader",
        &dir,
        "action=set-prefs&font=20&width=800&theme=light",
    );
    let config = read_file(&dir, "stage7.txt");
    assert!(
        config.contains("brave.speedreader.font_size=20"),
        "{config}"
    );
    assert!(config.contains("brave.speedreader.theme=light"), "{config}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn s7_01_03_player_markup_and_secrets_not_rendered() {
    let dir = tmpdir("s70103");
    // S7-01: مشغل صوت وفيديو بـautoplay/preload ورابط
    // وسائط http كما هو (المضيف يعرضه من أصل file:).
    handle_action(
        "playlist",
        &dir,
        "action=add&url=http%3A%2F%2F127.0.0.1%3A9%2Fv.webm&title=v",
    );
    handle_action(
        "playlist",
        &dir,
        "action=add&url=http%3A%2F%2F127.0.0.1%3A9%2Fa.mp3&title=a",
    );
    let page = render_page("playlist", &dir, "play=0");
    assert!(page.contains("<video id=onyx-player controls autoplay preload=auto"));
    assert!(page.contains("src=\"http://127.0.0.1:9/v.webm\""));
    let page = render_page("playlist", &dir, "play=1");
    assert!(page.contains("<audio id=onyx-player controls autoplay preload=auto"));
    assert!(page.contains("src=\"http://127.0.0.1:9/a.mp3\""));
    // S7-03: مفاتيح محفوظة لا تُرسم في أي صفحة أبدًا،
    // وسجل الفعل لا يحمل السر.
    let log = handle_action_body(
        "leo",
        &dir,
        "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Fv1&model=m&key=leo-secret-xyz",
    );
    assert!(!log.contains("leo-secret-xyz"), "{log}");
    assert!(!render_page("leo", &dir, "").contains("leo-secret-xyz"));
    let log = handle_action_body(
        "translate",
        &dir,
        "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Ft&target=ar&key=tr-secret-xyz",
    );
    assert!(!log.contains("tr-secret-xyz"), "{log}");
    assert!(!render_page("translate", &dir, "").contains("tr-secret-xyz"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn c6_fix_s67_secret_forms_post_only() {
    let dir = tmpdir("fix-s67");
    // النماذج: ضبط الترجمة/المساعد وتصدير/استيراد Sync
    // POST؛ النص/الرسالة/تحقق QR بلا سر اعتماد GET.
    let html = render_page("translate", &dir, "");
    assert_eq!(html.matches("method=post").count(), 1, "{html}");
    assert!(html.contains("<form method=post action=\"onyx://translate\">"));
    let html = render_page("leo", &dir, "");
    assert_eq!(html.matches("method=post").count(), 1, "{html}");
    assert!(html.contains("<form method=post action=\"onyx://leo\">"));
    // بند 40: صفحة مزامنة ملغاة — لا نماذج تصدير/
    // استيراد/أنواع، حذف محلي قديم وحده GET بلا سر.
    let html = render_page("sync", &dir, "");
    assert_eq!(html.matches("method=post").count(), 0, "{html}");
    assert!(html.contains("المزامنة ملغاة بقرار عبد الله"), "{html}");
    for form in html.split("<form").skip(1) {
        if form.contains("method=get") {
            let body = form.split("</form>").next().unwrap_or("");
            assert!(
                !body.contains("name=passphrase") && !body.contains("name=key"),
                "GET form carries secret field: {body}"
            );
        }
    }
    // GET بكل التنكرات: مفتاح/فعل مرمّز، ازدواج فعل،
    // سر مع فعل آخر، وضبط بلا مفتاح أصلًا — رفض مغلق
    // ولا مفتاح يُحفظ ولا ضبط يُكتب ولا حزمة تُصدَّر.
    let bundle = dir.join("bundle.txt");
    let bundle_q = url_encode(&bundle.to_string_lossy());
    for (page, q) in [
        (
            "leo",
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Fv1&model=m&key=leo-secret-1"
                .to_string(),
        ),
        (
            "leo",
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Fv1&model=m&%6bey=leo-secret-1"
                .to_string(),
        ),
        (
            "translate",
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Ft&target=ar&key=tr-secret-1"
                .to_string(),
        ),
        (
            "translate",
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Ft&target=ar"
                .to_string(),
        ),
        (
            "translate",
            "action=glossary&action=save-config&key=tr-secret-1".to_string(),
        ),
        ("leo", "action=send&text=hi&key=leo-secret-1".to_string()),
        (
            "sync",
            format!(
                "action=export&confirm=1&path={bundle_q}&passphrase=passphrase-123"
            ),
        ),
        (
            "sync",
            format!(
                "action=import&confirm=1&path={bundle_q}&%70assphrase=passphrase-123"
            ),
        ),
        ("sync", "action=export&confirm=1&private=1".to_string()),
    ] {
        assert_eq!(
            handle_action(page, &dir, &q),
            "SECRET_ACTION_REQUIRES_POST",
            "{page} {q}"
        );
    }
    assert!(key_get(&dir, "leo_key").is_empty());
    assert!(key_get(&dir, "translate_key").is_empty());
    assert!(config_get(&dir, "leo_endpoint").is_empty());
    assert!(config_get(&dir, "translate_endpoint").is_empty());
    assert!(!bundle.exists());
    // ازدواج ملتبس في الجسم وخاصة Sync مزوّرة
    // بالازدواج: رفض قبل أي تنفيذ/حفظ.
    assert_eq!(
        handle_action_body(
            "leo",
            &dir,
            "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Fv1&model=m&key=a&key=leo-secret-1"
        ),
        "STAGE7_AMBIGUOUS_PARAMS_REJECTED"
    );
    assert_eq!(
        handle_action_body(
            "sync",
            &dir,
            &format!(
                "action=export&confirm=1&path={bundle_q}&passphrase=passphrase-123&private=1&private=0"
            )
        ),
        "STAGE7_AMBIGUOUS_PARAMS_REJECTED"
    );
    assert!(key_get(&dir, "leo_key").is_empty());
    assert!(!bundle.exists());
    // خاصة بعلم المضيف في الجسم: Sync محظورة كما كانت.
    assert_eq!(
        handle_action_body(
            "sync",
            &dir,
            &format!("action=export&confirm=1&path={bundle_q}&passphrase=passphrase-123&private=1")
        ),
        "LOCAL_ONLY_CANCELLED page=sync action=export"
    );
    assert!(!bundle.exists());
    // الجسم وحده ينفذ الضبط والتصدير، بلا سر في
    // سجل أو عرض.
    let log = handle_action_body(
        "leo",
        &dir,
        "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Fv1&model=m&key=leo-secret-1",
    );
    assert_eq!(log, "LEO_CONFIG_SAVED");
    assert_eq!(key_get(&dir, "leo_key"), "leo-secret-1");
    assert!(!render_page("leo", &dir, "").contains("leo-secret-1"));
    let log = handle_action_body(
        "translate",
        &dir,
        "action=save-config&endpoint=http%3A%2F%2F127.0.0.1%3A9%2Ft&target=ar&key=tr-secret-1",
    );
    assert_eq!(log, "TRANSLATE_CONFIG_SAVED");
    assert_eq!(key_get(&dir, "translate_key"), "tr-secret-1");
    assert!(!render_page("translate", &dir, "").contains("tr-secret-1"));
    // جسم POST أيضًا لا يصدّر مزامنة ملغاة.
    let log = handle_action_body(
        "sync",
        &dir,
        &format!("action=export&confirm=1&path={bundle_q}&passphrase=passphrase-123"),
    );
    assert_eq!(log, "LOCAL_ONLY_CANCELLED page=sync action=export");
    assert!(!log.contains("passphrase-123"));
    assert!(!bundle.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn team7_secfix_duplicate_secret_private_and_brave_endpoint() {
    let dir = tmpdir("team7-dup7");
    for body in [
        "action=save-config&endpoint=https%3A%2F%2Fexample.com%2Fv1&model=m&key=a&key=b",
        "action=save-config&endpoint=https%3A%2F%2Fexample.com%2Fv1&model=m&KEY=b",
        "action=save-config&key",
        "action=export&confirm=1&path=%2Ftmp%2Fx&passphrase=a&passphrase=passphrase-123",
        "action=export&confirm=1&private=1&Private=0&passphrase=passphrase-123",
    ] {
        let page = if body.contains("export") {
            "sync"
        } else {
            "leo"
        };
        assert_eq!(
            handle_action_body(page, &dir, body),
            "STAGE7_AMBIGUOUS_PARAMS_REJECTED",
            "{body}"
        );
    }
    assert!(key_get(&dir, "leo_key").is_empty());
    // سر في GET بتنكر حالة، وجلب بفعل مزدوج/سر: لا طلب.
    assert_eq!(
        handle_action("leo", &dir, "action=send&text=hi&KEY=secret-1"),
        "SECRET_ACTION_REQUIRES_POST"
    );
    assert!(fetch_spec("leo", &dir, "action=send&action=send").is_empty());
    assert!(fetch_spec("leo", &dir, "action=send&key=secret-1").is_empty());
    // عرض private الملتبس خاص مغلق.
    for query in ["private=1&private=0", "private", "Private=1"] {
        assert!(
            render_page("sync", &dir, query).contains("نافذة خاصة"),
            "{query}"
        );
    }
    // وجهة Brave مضبوطة يدويًا مرفوضة للترجمة والمساعد،
    // ولا يُحفظ مفتاح معها (بند 25).
    for (page, body) in [
        ("translate", "action=save-config&endpoint=https%3A%2F%2Ftranslate.brave.com%2Ftranslate&target=ar&key=secret-1"),
        ("leo", "action=save-config&endpoint=https%3A%2F%2Fleo-ai.brave.app%2Fv1&model=m&key=secret-1"),
    ] {
        let log = handle_action_body(page, &dir, body);
        assert!(log.contains("CONFIG_REJECTED"), "{page}: {log}");
    }
    assert!(key_get(&dir, "translate_key").is_empty());
    assert!(key_get(&dir, "leo_key").is_empty());
    // هوية الصفحات: مساعد/ترجمة ONYX بلا وجهة Brave.
    let leo = render_page("leo", &dir, "");
    assert!(leo.contains("مساعد ONYX RUST"), "{leo}");
    assert!(!leo.contains("Leo —"), "{leo}");
    let translate = render_page("translate", &dir, "");
    assert!(translate.contains("ترجمة ONYX RUST"), "{translate}");
    assert!(!translate.contains("translate.brave.com"), "{translate}");
    let _ = std::fs::remove_dir_all(&dir);
}

// بلا cfg(unix): لا شيء خاص بـUnix هنا، فتعمل على Windows
// بنفس التغطية.
#[test]
fn close03_onyx_search_local_gate_no_brave_endpoint() {
    let dir = std::env::temp_dir().join(format!("onyx-search-close03-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("history.txt"),
        "1700000000\thttps://rust.example/doc\tRust doc\n",
    )
    .unwrap();
    let html = render_page("search", &dir, "q=rust");
    assert!(html.contains("بحث ONYX"), "{html}");
    assert!(html.contains("rust.example"), "{html}");
    assert!(html.contains("غير منشورة بعد"), "{html}");
    assert!(!html.contains("brave.com"), "{html}");
    // مجلد خاصة فارغ لا يرى سجل العادية.
    let priv_dir = dir.join("priv");
    std::fs::create_dir_all(&priv_dir).unwrap();
    let html = render_page("search", &priv_dir, "q=rust&private=1");
    assert!(!html.contains("rust.example"), "{html}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn team7_secfix_sync_import_symlink_rejected_and_v1_rewritten() {
    // بند 40: مزامنة ملغاة — حزمة/رابط/V1 كلها لا
    // تُستورد ولا تُدمج ولا يُعاد ختمها، والملفات
    // كما هي.
    let dir = tmpdir("team7-sync-safe");
    let other = tmpdir("team7-sync-safe-other");
    write_file(&dir, "bookmarks.txt", "عنوان\thttps://example.com\t\t1\n");
    let bundle_path = dir.join("bundle.txt");
    std::fs::write(&bundle_path, "ONYX-SYNC-1\nplanted\n").unwrap();
    for action in ["export", "import", "validate-qr"] {
        assert_eq!(
            handle_action_body(
                "sync",
                &other,
                &format!(
                    "action={action}&confirm=1&path={}&passphrase=passphrase-123",
                    url_encode(&bundle_path.to_string_lossy())
                ),
            ),
            format!("LOCAL_ONLY_CANCELLED page=sync action={action}")
        );
    }
    assert_eq!(
        std::fs::read_to_string(&bundle_path).unwrap(),
        "ONYX-SYNC-1\nplanted\n"
    );
    assert!(!read_file(&other, "bookmarks.txt").contains("example.com"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
}
#[test]
fn team9_host_surfaces_page_gates_and_resolve() {
    let dir = tmpdir("team9-host-surfaces");
    crate::integration::with_global_integration(|i| {
        i.reset_transient_state();
        i.host_drm_request(&dir, "https://video.test");
        i.host_threat_report("https://a.test/x.exe", &[], 999);
    });
    let html = render_page("host-surfaces", &dir, "");
    for needle in [
        "DRM / Widevine",
        "معاينة PDF",
        "حكم التهديد",
        "طلبات المحفظة",
        "عمر أذونات المواقع",
        "الإضافات الخبيثة",
        "مجدول تحديث المكوّنات",
        "ثبات تفضيلات الوضع الخاص",
        "تنفيذ PSST",
        "NeedsOwnService",
        "video.test",
        "لا يُعرض آمنًا أبدًا",
    ] {
        assert!(html.contains(needle), "missing {needle}");
    }
    // حسم DRM من فعل الصفحة يكتب pref في البروفايل.
    let id = crate::integration::with_global_integration(|i| i.host_snapshot().drm_prompts[0].0);
    let log = handle_action(
        "host-surfaces",
        &dir,
        &format!("action=drm-decline-never&id={id}"),
    );
    assert!(log.contains("HOST_DRM_RESOLVED"), "{log}");
    let profile = read_file(&dir, "profile.txt");
    assert!(
        profile.contains("brave.ask_widevine_install=false"),
        "{profile}"
    );
    // طلب محفظة من نموذج الصفحة يعلّق ثم يُرفض.
    let log = handle_action(
        "host-surfaces",
        &dir,
        "action=wallet-request&origin=https%3A%2F%2Fexample.com&accounts=example.com",
    );
    assert!(log.contains("accepted=true"), "{log}");
    let wid =
        crate::integration::with_global_integration(|i| i.host_snapshot().wallet_requests[0].0);
    let log = handle_action(
        "host-surfaces",
        &dir,
        &format!("action=wallet-reject&id={wid}"),
    );
    assert!(log.contains("approved=false"), "{log}");
    crate::integration::with_global_integration(|i| i.reset_transient_state());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn team12_no_vpn_leo_settings_live_pages_separate_decisions() {
    let dir = tmpdir("team12-no-vpn-leo");
    // بند 38: لا VPN إطلاقًا — لا صفحة ولا خدمة
    // ولا تفصيل ولا فعل ضبط.
    assert!(render_page("vpn", &dir, "").contains("صفحة غير معروفة"));
    assert!(!render_page("services", &dir, "").contains("onyx://vpn"));
    assert!(render_page("services", &dir, "service=vpn").contains("خدمة غير معروفة"));
    assert_eq!(
        handle_action(
            "vpn",
            &dir,
            "action=set-setting&setting=vpn_show_button&value=0&confirm=1"
        ),
        "STAGE7_UNKNOWN_ACTION page=vpn action=set-setting"
    );
    let leo_html = render_page("leo", &dir, "");
    for needle in [
        "brave.ai_chat.storage_enabled",
        "brave.ai_chat.context_menu_enabled",
        "brave.ai_chat.show_toolbar_button",
        "brave.ai_chat.tab_organization_send_page_content",
        "brave.ai_chat.ollama_fetch_enabled",
        "إعدادات المساعد كما تسجيل الأصل",
    ] {
        assert!(leo_html.contains(needle), "leo missing {needle}");
    }
    assert!(render_page("services", &dir, "service=assistant")
        .contains("brave.ai_chat.storage_enabled"));
    // قلب إعداد صالح يكتب مفتاحه وحده: لا تفعيل ولا
    // موافقة ولا وجهة تُصنع من الإعداد.
    let log = handle_action(
        "leo",
        &dir,
        "action=set-setting&setting=onyx.ai_chat.show_toolbar_button&value=0&confirm=1",
    );
    assert!(log.starts_with("LEO_SETTING"), "{log}");
    assert!(log.contains("enabled=0 consent=0"), "{log}");
    assert_eq!(config_get(&dir, "onyx.ai_chat.show_toolbar_button"), "0");
    assert_eq!(config_get(&dir, "service_assistant_enabled"), "");
    assert_eq!(config_get(&dir, "service_assistant_consent"), "");
    assert_eq!(config_get(&dir, "service_assistant_endpoint"), "");
    // رفض مغلق بلا كتابة: بلا تأكيد، قيمة فاسدة،
    // مفتاح غريب، ونافذة خاصة.
    for (page, q, want) in [
        (
            "leo",
            "action=set-setting&setting=onyx.ai_chat.show_toolbar_button&value=1",
            "LEO_SETTING_NEEDS_CONFIRM",
        ),
        (
            "leo",
            "action=set-setting&setting=onyx.ai_chat.show_toolbar_button&value=yes&confirm=1",
            "LEO_SETTING_REJECTED",
        ),
        (
            "leo",
            "action=set-setting&setting=onyx.ai_chat.unknown&value=1&confirm=1",
            "LEO_SETTING_REJECTED",
        ),
        (
            "leo",
            "action=set-setting&setting=onyx.ai_chat.storage_enabled&value=0&confirm=1&private=1",
            "LEO_SETTING_PRIVATE_BLOCKED",
        ),
    ] {
        assert_eq!(handle_action(page, &dir, q), want, "{q}");
    }
    assert_eq!(config_get(&dir, "onyx.ai_chat.show_toolbar_button"), "0");
    assert_eq!(config_get(&dir, "onyx.ai_chat.storage_enabled"), "");
    // إعداد تخزين السجل يعمل فعلًا: إطفاؤه يخفي
    // السجل القائم ولا يحذفه ولا يكتب جديدًا.
    write_file(&dir, "leo-chat.txt", "user\tسر قديم\n");
    let log = handle_action(
        "leo",
        &dir,
        "action=set-setting&setting=onyx.ai_chat.storage_enabled&value=0&confirm=1",
    );
    assert!(log.starts_with("LEO_SETTING"), "{log}");
    assert!(load_chat(&dir).is_empty());
    save_chat(&dir, &[("user".into(), "جديد".into())]);
    assert_eq!(read_file(&dir, "leo-chat.txt"), "user\tسر قديم\n");
    // بوابة إرسال مغلقة بقرارات منفصلة، ووجهة Brave
    // لا تفتحها ولو اكتملت القرارات.
    assert_eq!(
        handle_action("leo", &dir, "action=send&text=hi"),
        "LEO_SEND_AGREEMENT_REQUIRED"
    );
    config_set(&dir, "service_assistant_agreement", "1");
    assert_eq!(
        handle_action("leo", &dir, "action=send&text=hi"),
        "LEO_SEND_NOT_ENABLED"
    );
    config_set(&dir, "service_assistant_enabled", "1");
    assert_eq!(
        handle_action("leo", &dir, "action=send&text=hi"),
        "LEO_SEND_NEEDS_CONSENT"
    );
    config_set(&dir, "service_assistant_consent", "1");
    config_set(&dir, "leo_endpoint", "https://leo-ai.brave.app/v1");
    config_set(&dir, "leo_model", "m");
    assert_eq!(
        handle_action("leo", &dir, "action=send&text=hi"),
        "LEO_SEND_NO_ENDPOINT"
    );
    assert!(fetch_spec("leo", &dir, "action=send").is_empty());
    config_set(&dir, "leo_endpoint", "http://127.0.0.1:9/v1");
    assert_eq!(
        handle_action("leo", &dir, "action=send&text=hi"),
        "LEO_SEND_START"
    );
    assert!(!fetch_spec("leo", &dir, "action=send").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
#[test]
fn team12_leo_low_priority_ads_settings_live_page() {
    let dir = tmpdir("team12-leo-ads");
    // Leo: واجهة/إعدادات محفوظة، بلا ادعاء خدمة.
    let leo = render_page("leo", &dir, "");
    assert!(leo.contains("أولوية منخفضة"), "{leo}");
    assert!(leo.contains("لا خدمة مساعد ONYX"), "{leo}");
    assert!(!leo.contains("بوابة نماذجنا"), "{leo}");
    assert!(leo.contains("brave.ai_chat.storage_enabled"), "{leo}");
    assert!(render_page("services", &dir, "service=assistant").contains("بلا ادعاء خدمة"));
    // Ads: بطاقة حية في صفحة التفصيل بأسماء prefs
    // الأصل وافتراضياتها، بهويتنا وبلا endpoint.
    let ads = render_page("services", &dir, "service=ads");
    for needle in [
        "إعدادات إعلانات ONYX كما تسجيل الأصل",
        "brave.brave_ads.notifications.enabled",
        "brave.brave_ads.sponsored.enabled",
        "brave.brave_ads.ads_per_hour",
        "brave.brave_ads.should_allow_ads_subdivision_targeting",
        "brave.search.search_result_ad.should_show_clicked_infobar",
        "بلا أي",
    ] {
        assert!(ads.contains(needle), "ads missing {needle}");
    }
    assert!(!ads.contains("brave.com"), "{ads}");
    // ضبط صالح يكتب مفتاحه وحده.
    let log = handle_action(
        "services",
        &dir,
        "action=set-ads-setting&service=ads&setting=onyx.ads.sponsored_enabled&value=0&confirm=1",
    );
    assert!(log.starts_with("ADS_SETTING"), "{log}");
    assert!(log.contains("enabled=0 consent=0"), "{log}");
    assert_eq!(config_get(&dir, "onyx.ads.sponsored_enabled"), "0");
    assert_eq!(config_get(&dir, "service_ads_enabled"), "");
    assert_eq!(config_get(&dir, "service_ads_consent"), "");
    assert_eq!(config_get(&dir, "service_ads_endpoint"), "");
    assert!(render_page("services", &dir, "service=ads").contains("المموّلة مطفأة"));
    // سقف ورمز صالحان، ورفض مغلق بلا كتابة لغيرهما.
    assert!(handle_action(
        "services",
        &dir,
        "action=set-ads-setting&setting=onyx.ads.ads_per_hour&value=3&confirm=1"
    )
    .starts_with("ADS_SETTING"));
    assert!(render_page("services", &dir, "service=ads").contains("سقف الساعة الفعّال 3"));
    for (q, want) in [
        (
            "action=set-ads-setting&setting=onyx.ads.ads_per_hour&value=0&confirm=1",
            "ADS_SETTING_REJECTED",
        ),
        (
            "action=set-ads-setting&setting=onyx.ads.unknown&value=1&confirm=1",
            "ADS_SETTING_REJECTED",
        ),
        (
            "action=set-ads-setting&setting=onyx.ads.notifications_enabled&value=1",
            "ADS_SETTING_NEEDS_CONFIRM",
        ),
        (
            "action=set-ads-setting&setting=onyx.ads.notifications_enabled&value=1&confirm=1&private=1",
            "ADS_SETTING_PRIVATE_BLOCKED",
        ),
    ] {
        assert_eq!(handle_action("services", &dir, q), want, "{q}");
    }
    assert_eq!(config_get(&dir, "onyx.ads.ads_per_hour"), "3");
    assert_eq!(config_get(&dir, "onyx.ads.notifications_enabled"), "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wave18_ads_card_reads_rewards_opt_in() {
    // موجة 18ب: انضمام Rewards من قرار خدمته الواحد
    // يصل بطاقة Ads؛ كان مطفأ دائمًا فإعلانات
    // الإشعارات محجوبة في البطاقة ولو فُعّلت.
    let dir = tmpdir("wave18-ads-optin");
    config_set(&dir, "onyx.ads.notifications_enabled", "1");
    let html = render_page("services", &dir, "service=ads");
    assert!(html.contains("إعلانات الإشعارات محجوبة"), "{html}");
    config_set(&dir, "service_rewards_enabled", "1");
    let html = render_page("services", &dir, "service=ads");
    assert!(html.contains("إعلانات الإشعارات مفعّلة بقراريك"), "{html}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fix_a_leo_assistant_first_responsive_honest() {
    // FIX-A: محادثة ومؤلّف أولًا، ضبط/إعدادات مطوية،
    // واجهة فقط بلا ادعاء خدمة، وتجاوب صغير/مكبر/ملء.
    let dir = tmpdir("fix-a-leo");
    let html = render_page("leo", &dir, "");
    assert!(html.contains("واجهة فقط"), "{html}");
    assert!(html.contains("لا خدمة مساعد ONYX"), "{html}");
    assert!(!html.contains("Leo AI"), "{html}");
    let chat = html.find("leo-chat").unwrap();
    let composer = html.find("leo-composer").unwrap();
    let config = html.find("ضبط نموذجك").unwrap();
    let settings = html.find("brave.ai_chat.storage_enabled").unwrap();
    assert!(
        chat < composer && composer < config && config < settings,
        "{html}"
    );
    for needle in [
        "width:min(760px,100%)",
        "clamp(",
        "position:sticky",
        "@media (max-width:640px)",
        "@media (min-width:1600px)",
        "<details class=card>",
    ] {
        assert!(html.contains(needle), "missing {needle}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fix_a_search_chosen_engine_primary_responsive() {
    // FIX-A: صفحة البحث الاحتياطية إجراءها الأساسي
    // محرك البروفايل المختار وحده، بعمود متجاوب.
    let dir = tmpdir("fix-a-search");
    std::fs::write(dir.join("profile.txt"), "search_engine=google\n").unwrap();
    let html = render_page("search", &dir, "q=rust");
    assert!(html.contains("ابحث بـGoogle عن «rust»"), "{html}");
    assert!(
        html.contains("action=\"https://www.google.com/search\""),
        "{html}"
    );
    assert!(!html.contains("duckduckgo.com/?q=rust"), "{html}");
    assert!(!html.contains("onyx://leo"), "{html}");
    for needle in [
        "width:min(680px,100%)",
        "@media (max-width:640px)",
        "@media (min-width:1600px)",
    ] {
        assert!(html.contains(needle), "missing {needle}");
    }
    // NTP الاحتياطي بنفس المحرك المختار لا Leo.
    let ntp = render_page("newtab", &dir, "");
    assert!(
        ntp.contains("action=\"https://www.google.com/search\""),
        "{ntp}"
    );
    assert!(ntp.contains("ابحث بـGoogle"), "{ntp}");
    assert!(!ntp.contains("action=\"onyx://leo\""), "{ntp}");
    let _ = std::fs::remove_dir_all(&dir);
}
