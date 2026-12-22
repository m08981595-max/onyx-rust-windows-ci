use super::*;

/// صفحة خدمات ONYX الحية (TEAM10): قائمة الست
/// عشرة بنماذج `PageModel` حرفيًا، وصفحة تفصيل
/// لكل خدمة عبر `?service=<key>` داخل الصفحة
/// الداخلية نفسها التي يوجّهها المضيف أصلًا
/// (لا أسماء صفحات جديدة عند المضيف في هذه
/// الجولة) فيها ضبط وجهتها وقراراتها. لا خادم
/// منشور ولا وجهة Brave ولا موافقة مستنتجة من
/// وجهة (بندا 25/26).
pub(crate) fn services_page(dir: &Path, private: bool, query: &str) -> String {
    use onyx_rust_services::shell_bridge::service_from_key;
    use onyx_rust_services::ServiceId;
    let params = parse_query(query);
    if let Some(key) = params.get("service") {
        let Some(id) = service_from_key(key) else {
            return shell(
                dir,
                "خدمات ONYX",
                private,
                "<div class=card><p class=warn>خدمة غير معروفة؛ لم يتغير شيء.</p>\
                 <p><a href=\"onyx://services\">كل خدمات ONYX</a></p></div>",
            );
        };
        let Some(model) = page_model_for(dir, id) else {
            return shell(dir, "خدمات ONYX", private, "<p>خدمة غير معروفة.</p>");
        };
        let mut body = service_model_card(dir, &model, private, true);
        body += &format!(
            "<div class=card><h2>إعدادات الخدمة</h2><p>{}</p>             <p class=muted>الوظائف والإعدادات كما استعمال الأصل أولًا؛              الشكل بهوية ONYX RUST قريب وجميل لا نسخ حرفي (SPEC بند 32).              الجوهر والإعدادات والخدمات وكل قدرة هي هي بالحرف؛ اختلاف الواجهة المحسنة لا يخفف خدمة أو قدرة، وأي نقص وظيفي أو خدمي عيب مطابقة صريح حتى يُغلق بدليل ومراجعة (SPEC بند 33). ما لا يعمل بعد مكتوب ببوابته أعلاه بلا إعداد وهمي.</p></div>",
            esc(service_settings_note(id))
        );
        // TEAM12: إعدادات المساعد الحية نفسها في
        // صفحة تفصيل الخدمة كما صفحته المخصصة.
        match id {
            ServiceId::Leo => body += &leo_settings_card(dir, private),
            ServiceId::Ads => body += &ads_settings_card(dir, private),
            ServiceId::P3a => body += &p3a_settings_card(dir, private),
            // TEAM15: حقول/بوابات TEAM14 حية في تفصيلها.
            ServiceId::Translate => body += &translate_settings_card(dir, private),
            ServiceId::Account => body += &account_settings_card(dir, private),
            ServiceId::Talk => body += &talk_settings_card(dir, private),
            _ => {}
        }
        // أسطح مرتبطة قائمة فعلًا لخدمات بلا صفحة
        // مخصصة بعد؛ ما لا سطح له يُقال صراحة.
        let related = match id {
            ServiceId::Updates => {
                "<p>سطح مرتبط: <a href=\"onyx://update\">صفحة التحديث</a> (فحص/تراجع محليان؛ الاستضافة قرار تشغيل).</p>"
            }
            ServiceId::Psst => {
                "<p>سطح مرتبط: <a href=\"onyx://host-surfaces\">أسطح المضيف</a> (خطوات PSST المعلّقة وحسمها).</p>"
            }
            // TEAM16: لحساب/Talk صفحتاهما المخصصتان.
            ServiceId::Account => {
                "<p>سطح مرتبط: <a href=\"onyx://account\">صفحة الحساب</a> (بوابة ميزة وحالة وقرارات؛ الدخول محجوب بسببه حتى يقوم نقل هويتنا).</p>"
            }
            ServiceId::Talk => {
                "<p>سطح مرتبط: <a href=\"onyx://talk\">صفحة المكالمات</a> (ودجت وسياسة وقرارات؛ إنشاء غرفة محجوب بسببه حتى يقوم نقل مقابلنا).</p>"
            }
            ServiceId::WebDiscovery | ServiceId::EmailAliases => {
                "<p class=muted>لا صفحة مخصصة لهذه الخدمة بعد؛ صفحة التفصيل هذه هي سطحها الحي الآن، والفعل الأساسي معطّل بسببه الصريح أعلاه حتى يقوم مقابلها/يُحسم عائقها.</p>"
            }
            _ => "",
        };
        if !related.is_empty() {
            body += &format!("<div class=card>{related}</div>");
        }
        // بند 40: أخبار/مزامنة ملغاتان، لا اشتراك ولا ضبط.
        if !private && id == ServiceId::Leo {
            let accepted = config_get(dir, "service_assistant_agreement") == "1";
            body += &if accepted {
                "<div class=card><p>اتفاق أول استعمال للمساعد مقبول بقرارك.</p>\
                 <form method=get action=\"onyx://services\">\
                 <input type=hidden name=action value=revoke-agreement>\
                 <input type=hidden name=service value=assistant>\
                 <input type=hidden name=confirm value=1>\
                 <button>سحب قبول الاتفاق</button></form></div>"
                    .to_string()
            } else {
                "<div class=card><p>المساعد المحلي/بنموذجك يحتاج قبول اتفاق أول استعمال صراحة؛ القبول لا يرسل شيئًا ولا يمنح موافقة خادمية.</p>\
                 <form method=get action=\"onyx://services\">\
                 <input type=hidden name=action value=accept-agreement>\
                 <input type=hidden name=service value=assistant>\
                 <input type=hidden name=confirm value=1>\
                 <button>أقبل اتفاق أول استعمال</button></form></div>"
                    .to_string()
            };
        }
        return shell(dir, model.title, private, &body);
    }
    let models = page_models_for_dir(dir);
    let mut body = String::from(
        "<div class=card><p>خدمات ONYX بشكل Brave واستعمالها وقدراتها، \
         بخدماتنا المقابلة الخاصة حيث الخدمة خادمية. لا خادم منشور \
         بعد لأي خدمة هنا، فالبوابة الصريحة لكل صف هي الحقيقة: \
         غير المهيأة لا تعمل خادميًا ولا تُخفى خلف نجاح كاذب، \
         والوضع المحلي العامل ظاهر كما هو. التفعيل والموافقة \
         وضبط الوجهة قرارات صريحة منفصلة منك؛ أيٌّ منها وحده \
         لا يصنع الآخرين.</p></div>",
    );
    if private {
        body += "<div class=card><p class=warn>أنت في نافذة خاصة: \
                 قرارات الخدمات وتهيئتها تُضبط من نافذة عادية، وهذه الصفحة \
                 للعرض فقط هنا.</p></div>";
    }
    for model in &models {
        body += &service_model_card(dir, model, private, false);
    }
    shell(dir, "خدمات ONYX", private, &body)
}

/// صفحة أسطح المضيف التسعة (TEAM9): المعلّق الحي من
/// وحدة التكامل العالمية نفسها التي يغذّيها المضيف
/// عبر FFI، وحسمه من هنا (DRM/محفظة/تهديد/إضافات)،
/// وبوابة صريحة لكل سطح — ما يحتاج خدمة مقابلنا
/// مكتوب كما هو بلا محاكاة نجاح.
pub(crate) fn host_surfaces_page(dir: &Path, private: bool) -> String {
    let snap = crate::integration::with_global_integration(|i| i.host_snapshot());
    let c = snap.counts;
    let mut body = String::from(
        "<div class=card><p>أسطح مضيف حية موصّلة بأحداث المتصفح وصفحة داخلية واحدة. \
         البوابة الصريحة لكل سطح هي الحقيقة: ما يحتاج خدمة مقابلنا لا يعمل خادميًا بعد \
         ولا يُخفى خلف نجاح كاذب.</p></div>",
    );
    // DRM
    body += "<div class=card><h2>DRM / Widevine</h2>";
    if snap.drm_prompts.is_empty() {
        body += "<p class=muted>لا طلب موافقة معلّق. طلب صفحة لـWidevine يظهر هنا.</p>";
    }
    for (id, origin) in &snap.drm_prompts {
        body += &format!(
            "<div class=row><p>طلب تفعيل Widevine من <code>{}</code></p>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=drm-accept>\
             <input type=hidden name=id value={id}><button>أوافق على التفعيل</button></form>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=drm-decline>\
             <input type=hidden name=id value={id}><button>رفض</button></form>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=drm-decline-never>\
             <input type=hidden name=id value={id}><button>رفض ولا تسأل مجددًا</button></form></div>",
            esc(origin)
        );
    }
    body += "<p>البوابة: تفعيل CDM عند مقابلنا <code>NeedsOwnService</code>؛ الموافقة تُحفظ في البروفايل فعلًا.</p></div>";
    // PDF
    body += "<div class=card><h2>معاينة PDF</h2>";
    if snap.pdf_previews.is_empty() {
        body += "<p class=muted>لا معاينة مطلوبة بعد. فتح ملف PDF أو «معاينة PDF» من القائمة يطلبها.</p>";
    }
    for (url, (w, h)) in &snap.pdf_previews {
        body += &format!(
            "<div class=row><code>{}</code> — حجم bitmap محسوب {w}×{h}</div>",
            esc(url)
        );
    }
    body += "<p>البوابة: الرسم النقطي عند المضيف <code>PendingHost</code>؛ الحجم بحساب media المترجم.</p></div>";
    // تهديد
    body += "<div class=card><h2>حكم التهديد</h2>";
    if snap.threat_warnings.is_empty() {
        body += "<p class=muted>لا تحذير معلّق.</p>";
    }
    for (id, subject, action) in &snap.threat_warnings {
        let label = match action {
            crate::link_bridges::ThreatAction::Block => "محجوب بحكم تهديد",
            crate::link_bridges::ThreatAction::UnknownNeverSafe => "مجهول الحكم — لا يُعرض آمنًا أبدًا",
            crate::link_bridges::ThreatAction::Allow => "مسموح",
        };
        body += &format!(
            "<div class=row><p>{label}: <code>{}</code></p>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=ack-threat>\
             <input type=hidden name=id value={id}><button>رأيت التحذير</button></form></div>",
            esc(subject)
        );
    }
    body += "<p>البوابة: مصدر الحكم خدمة مقابلنا <code>NeedsOwnService</code>؛ الاعتراف يزيل التحذير ولا يسمح بالمحجوب.</p></div>";
    // محفظة
    body += "<div class=card><h2>طلبات المحفظة من المواقع</h2>";
    if snap.wallet_requests.is_empty() {
        body += "<p class=muted>لا طلب معلّق.</p>";
    }
    for (id, origin) in &snap.wallet_requests {
        body += &format!(
            "<div class=row><p>طلب اتصال محفظة من <code>{}</code></p>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=wallet-approve>\
             <input type=hidden name=id value={id}><button>موافقة</button></form>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=wallet-reject>\
             <input type=hidden name=id value={id}><button>رفض</button></form></div>",
            esc(origin)
        );
    }
    body += "<form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=wallet-request>\
             <label>أصل موقع يطلب الاتصال <input name=origin placeholder=\"https://example.com\"></label>\
             <label>حسابات مقبولة (نطاقات مفصولة بفاصلة) <input name=accounts placeholder=\"example.com\"></label>\
             <button>إرسال طلب اتصال</button></form>\
             <p>البوابة: مزوّد <code>window.ethereum</code> غير محقون في الصفحات بعد \
             <code>NeedsOwnService</code>؛ قرار قبول الأصل وحسم الطلب يعملان هنا فعليًا.</p></div>";
    // أذونات
    body += "<div class=card><h2>عمر أذونات المواقع</h2>";
    if snap.permissions.is_empty() {
        body += "<p class=muted>لا إذن بعمر مسجل في هذه الجلسة. «سماح هذه المرة» من نافذة الإذن يسجّله حتى إغلاق الصفحة.</p>";
    }
    for (origin, perm, expiry) in &snap.permissions {
        let label = match expiry {
            crate::data_stage4::LifetimeExpiry::PageClose => "حتى إغلاق الصفحة".to_string(),
            crate::data_stage4::LifetimeExpiry::Forever => "للأبد".to_string(),
            crate::data_stage4::LifetimeExpiry::AtUnix(at) => format!("ينتهي عند {at}"),
        };
        body += &format!(
            "<div class=row><code>{}</code> — {} — {label}</div>",
            esc(origin),
            perm.key()
        );
    }
    body += "<p>البوابة: انتهاءات مؤقتة ذاكرية <code>InMemoryOnlyTsvColumnMissing</code> حتى عمود تخزين رابع؛ المسح يزيل القاعدة المنتهية من ملف الأذونات فعلًا.</p></div>";
    // إضافات خبيثة
    body += "<div class=card><h2>الإضافات الخبيثة</h2>";
    if snap.extension_notices.is_empty() {
        body += "<p class=muted>لا إشعار تعطيل معلّق.</p>";
    }
    for notice in &snap.extension_notices {
        body += &format!(
            "<div class=row><p>عُطّلت إضافة مدرجة خبيثة: <code>{}</code></p>\
             <form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=ack-extension>\
             <input type=hidden name=id value=\"{}\"><button>رأيت الإشعار</button></form></div>",
            esc(&notice.extension_id),
            esc(&notice.extension_id)
        );
    }
    body += "<form method=get action=\"onyx://host-surfaces\">\
             <input type=hidden name=action value=blocklist-check>\
             <button>فحص القائمة المحلية الآن</button></form>\
             <p>البوابة: جلب القائمة خدمة مقابلنا <code>NeedsOwnService</code>؛ قائمة محلية \
             <code>extension-blocklist.txt</code> في البروفايل تُمسح فوق الإضافات فعلًا ويُكتب التعطيل.</p></div>";
    // مكوّنات
    let due = c
        .component_next_due_unix
        .map(|d| d.to_string())
        .unwrap_or_else(|| "غير مجدول بعد".to_string());
    body += &format!(
        "<div class=card><h2>مجدول تحديث المكوّنات</h2>\
         <p>الفحص التالي: {due} (Unix). مؤقّت المضيف ينبض كل دقيقة.</p>\
         <p>البوابة: الجلب عند الاستحقاق خدمة مقابلنا <code>NeedsOwnService</code>.</p></div>"
    );
    // prefs خاصة
    body += "<div class=card><h2>ثبات تفضيلات الوضع الخاص</h2>";
    if snap.session_pref_names.is_empty() {
        body += "<p class=muted>لا قيم جلسة خاصة حالية.</p>";
    } else {
        body += &format!(
            "<p>قيم جلسة ذاكرية (أسماء فقط، لا قيم): {}</p>",
            esc(&snap.session_pref_names.join("، "))
        );
    }
    body += "<p>الثابت بقائمة الكريت يُكتب في البروفايل العادية فعلًا؛ غيره يموت بإغلاق الخاصة. البوابة: <code>PendingHost</code> مطبقة عند الكتابة.</p></div>";
    // PSST
    body += "<div class=card><h2>تنفيذ PSST في الصفحة</h2>";
    if snap.psst_pending.is_empty() {
        body += "<p class=muted>لا خطوات معلّقة؛ خطوات مطابقة تُنفَّذ في الصفحة عند تحميلها ثم يُعترف بها.</p>";
    }
    for (url, rule, version) in &snap.psst_pending {
        body += &format!(
            "<div class=row><code>{}</code> — قاعدة {} إصدار {version} معلّقة</div>",
            esc(url),
            esc(rule)
        );
    }
    body += "<p>البوابة: قواعد/سكربتات مكوّن محلي في البروفايل تُنفَّذ فعلًا؛ غيابها تحديث مكوّن مقابلنا <code>NeedsOwnService</code>.</p></div>";
    let _ = dir;
    shell(dir, "أسطح المضيف", private, &body)
}

pub(crate) fn translate_page(dir: &Path, private: bool) -> String {
    let endpoint = config_get(dir, "translate_endpoint");
    let target = {
        let t = config_get(dir, "translate_target");
        if t.is_empty() {
            "ar".to_string()
        } else {
            t
        }
    };
    let has_key = !key_get(dir, "translate_key").is_empty();
    let pending = read_file(dir, "translate-pending.txt");
    let result = read_file(dir, "translate-result.txt");
    let detected = if pending.is_empty() {
        String::new()
    } else {
        format!(
            "<p class=muted>اللغة المكتشفة للنص الحالي: <code>{}</code> · {} قطعة عند الإرسال لخدمة.</p>",
            detect_language(&pending),
            chunk_text(&pending, 4500).len()
        )
    };
    let result_html = if result.is_empty() {
        String::new()
    } else {
        format!(
            "<div class=card><h2>النتيجة</h2><p style=\"white-space:pre-wrap\">{}</p></div>",
            esc(&result)
        )
    };
    let auto_state = if crate::service_fields::translate_from_dir(dir)
        .features
        .enable_auto_translate
    {
        "مفعّلة"
    } else {
        "معطّلة"
    };
    shell(
        dir, "ترجمة الصفحة",
        private,
        &format!(
            "{}{}<div class=card><p><strong>ترجمة ONYX RUST:</strong> نفس شكل ترجمة \
             الصفحات واستعمالها، بخدمتنا الخاصة حين تقوم على نطاقنا — لا وجهة \
             Brave ولا مفتاحها أبدًا. حتى تقوم، الترجمة الكاملة بخدمة تضبطها \
             أنت (صيغة LibreTranslate: <code>POST {{q, source, target}}</code>)، \
             أو مسرد محلي محدود للكلمات الشائعة فقط وليس ترجمة آلية. نص الصفحة \
             لا يغادر جهازك إلا بفعلك الصريح لخدمتك المضبوطة.</p>{detected}\
             <form method=post action=\"onyx://translate\">\
             <input type=hidden name=action value=save-config>\
             <label>رابط خدمتك <input name=endpoint dir=ltr value=\"{}\" \
             placeholder=\"https://… أو http://127.0.0.1:5000/translate\"></label><br>\
             <label>اللغة الهدف <input name=target value=\"{}\" size=6></label> \
             <label>مفتاح الخدمة (يُكتب فقط ولا يُعرض) \
             <input name=key type=password autocomplete=off placeholder=\"{}\"></label> \
             <button>حفظ الضبط</button></form>\
             <p><a href=\"onyx://leo?action=clear-key&amp;confirm=1\">حذف مفتاح مساعد ONYX المحفوظ</a></p>\
             <p><a href=\"onyx://translate?action=clear-key&amp;confirm=1\">حذف مفتاح الترجمة المحفوظ</a></p></div>\
             <div class=card><form method=get action=\"onyx://translate\">\
             <label>النص<textarea name=text maxlength=12000>{}</textarea></label><br>\
             <button name=action value=glossary>مسرد محلي محدود</button>\
             <button name=action value=service>ترجمة بخدمتي</button></form>\
             <p class=muted>حد الإدخال اليدوي في الخانة 12000 محرف؛ نص صفحة مستخرج حتى 20000 محرف يُرسل كاملًا بقطع متسلسلة ولو عرضت الخانة أوله فقط.</p>\\
             <p class=muted>لترجمة صفحة كاملة: افتحها واختر «ترجمة الصفحة» من القائمة؛ يُستخرج نصها هنا أولًا، ولا يُرسل من نفسه أبدًا (ميزة الترجمة التلقائية: {auto_state}).</p>\
             <p><a href=\"onyx://translate?action=cancel-service\">إلغاء ترجمة جارية (تُرفض قطعها المتأخرة)</a></p></div>{result_html}",
            dedicated_service_card(dir, onyx_rust_services::ServiceId::Translate, private),
            translate_settings_card(dir, private),
            esc(&endpoint),
            esc(&target),
            if has_key { "محفوظ — اتركه فارغًا للإبقاء" } else { "غير محفوظ" },
            esc(&pending.chars().take(4000).collect::<String>()),
        ),
    )
}

pub(crate) fn news_page(dir: &Path, private: bool) -> String {
    // بند 40: الأخبار ملغاة — لا مصادر ولا خلاصة ولا
    // جلب، ولو مصادر قديمة محفوظة في البروفايل.
    shell(
        dir,
        "الأخبار — ملغاة",
        private,
        &format!(
            "{}<div class=card><p><strong>الأخبار ملغاة بقرار عبد الله — محلي فقط.</strong> \
             لا خدمة أخبار ولا مصادر ولا قنوات ولا جلب RSS ولا Cloudflare ولا أي خدمة خارجية. \
             أي مصادر قديمة محفوظة لا تُجلب ولا تُعرض كخلاصة.</p></div>",
            dedicated_service_card(dir, onyx_rust_services::ServiceId::News, private)
        ),
    )
}

pub(crate) fn playlist_page(dir: &Path, private: bool, query: &str) -> String {
    let items = load_playlist(dir);
    let pending = load_playlist_file(dir, "playlist-pending.txt");
    let pending_html = if pending.is_empty() {
        String::new()
    } else {
        let rows: String = pending
            .iter()
            .map(|it| {
                format!(
                    "<li>{} — <code>{}</code></li>",
                    esc(&it.title),
                    esc(&it.url)
                )
            })
            .collect();
        format!(
            "<div class=card><h2>وسائط مكتشفة بانتظار تأكيدك</h2><ul>{rows}</ul>\
             <a href=\"onyx://playlist?action=confirm-detected\">إضافة المؤكدة</a> · \
             <a href=\"onyx://playlist?action=discard-detected\">تجاهل</a></div>"
        )
    };
    let params = parse_query(query);
    let play: Option<usize> = params.get("play").and_then(|v| v.parse().ok());
    // S7-01: Chromium يحجب autoplay بصوت بلا إيماءة حتى في
    // صفحة المشغل المحلية، ورفع الصوت بعد بدء صامت يوقفه
    // (مثبت بالتجربة). المستخدم ضغط «تشغيل» صراحة، فالصفحة
    // تبلغ المضيف بإحداثيات زر التشغيل في العنوان والمضيف
    // ينقرها نقرة موثوقة داخل المشغل فقط، بلا فتح autoplay
    // لصفحات الويب.
    let play_script = "<script>(function(){var m=document.getElementById('onyx-player');if(!m)return;var n=0;function report(){if(!m.paused||n>=6)return;var r=m.getBoundingClientRect();if(r.width<10)return;var x=m.tagName=='VIDEO'?r.left+r.width/2:r.left+24;var y=r.top+r.height/2;document.title='ONYX_PLAYER_CLICK '+Math.round(x)+' '+Math.round(y)+' '+(++n);}function arm(){setTimeout(report,600);var iv=setInterval(function(){if(!m.paused||n>=6){clearInterval(iv);return;}report();},1800);}if(m.readyState>=3)arm();else m.addEventListener('canplay',arm,{once:true});setTimeout(function(){if(m.paused&&n==0)arm();},4000);})();</script>";
    let mut player = String::new();
    if let Some(i) = play {
        if let Some(it) = items.get(i) {
            player = if it.kind == "audio" {
                format!(
                    "<div class=card><h2>{}</h2><audio id=onyx-player controls autoplay preload=auto src=\"{}\" style=\"width:100%\"></audio>{}</div>",
                    esc(&it.title),
                    esc(&it.url),
                    play_script
                )
            } else {
                format!(
                    "<div class=card><h2>{}</h2><video id=onyx-player controls autoplay preload=auto playsinline src=\"{}\" \
                     style=\"width:100%;max-height:520px;background:#000\"></video>{}{}</div>",
                    esc(&it.title),
                    esc(&it.url),
                    if it.kind == "stream" {
                        "<p class=warn>بث HLS ‏(m3u8): قد لا يشغّله المحرك مباشرة؛ الرابط محفوظ كما هو.</p>"
                    } else {
                        ""
                    },
                    play_script
                )
            };
        }
    }
    let mut rows = String::new();
    for (i, it) in items.iter().enumerate() {
        rows += &format!(
            "<tr><td>{}<br><code>{}</code></td><td>{}</td>\
             <td><a href=\"onyx://playlist?play={i}\">تشغيل</a> · \
             <a href=\"onyx://playlist?action=move&amp;idx={i}&amp;dir=up\">↑</a> \
             <a href=\"onyx://playlist?action=move&amp;idx={i}&amp;dir=down\">↓</a> · \
             <a href=\"onyx://playlist?action=remove&amp;idx={i}&amp;confirm=1\">حذف</a></td></tr>",
            esc(&it.title),
            esc(&it.url),
            esc(&it.kind),
        );
    }
    if items.is_empty() {
        rows = "<tr><td>القائمة فارغة. افتح صفحة فيها وسائط واختر «إضافة وسائط الصفحة» من القائمة، أو أضف رابط ملف مباشر.</td></tr>".into();
    }
    shell(
        dir, "قائمة التشغيل Playlist",
        private,
        &format!(
            "{player}{pending_html}<div class=card><p>قائمة محلية لوسائط مباشرة مكتشفة في الصفحات \
             (القائمة الافتراضية <code>{DEFAULT_PLAYLIST_ID}</code> بمعرّف الأصل)؛ \
             لا تنزيل/تخزين مؤقت ولا فك بث محمي بـDRM في هذه الشريحة.</p>\
             <form method=get action=\"onyx://playlist\"><input type=hidden name=action value=add>\
             <label>رابط وسائط مباشر <input name=url dir=ltr placeholder=\"https://…/file.mp4\"></label> \
             <label>عنوان <input name=title></label> <button>إضافة</button></form>\
             <table>{rows}</table>\
             <p><a href=\"onyx://playlist?action=clear&amp;confirm=1\">مسح القائمة كلها</a></p></div>"
        ),
    )
}

pub(crate) fn leo_page(dir: &Path, private: bool) -> String {
    let endpoint = config_get(dir, "leo_endpoint");
    let model = config_get(dir, "leo_model");
    let has_key = !key_get(dir, "leo_key").is_empty();
    let context = read_file(dir, "leo-context.txt");
    let chat = load_chat(dir);
    let mut bubbles = String::new();
    for (role, text) in &chat {
        let (class, label) = match role.as_str() {
            "user" => ("user", "أنت"),
            "assistant" => ("assistant", "المساعد"),
            _ => ("system", "تنبيه"),
        };
        bubbles += &format!(
            "<div class=\"bubble {class}\"><strong>{label}</strong><br>{}</div>",
            esc(text)
        );
    }
    if chat.is_empty() {
        bubbles = "<div class=leo-empty><p><strong>لا محادثة بعد.</strong></p>\
                   <p class=muted>اكتب رسالتك تحت. بلا نموذج مضبوط منك لن يُخترع أي جواب.</p></div>"
            .into();
    }
    // FIX-A: سطح مساعد متناسق كما Brave (عمود محادثة
    // ومؤلّف رسالة أولًا، الضبط/الإعدادات مطوية تحت)
    // ومتجاوب لا ثابت: عرض سائل بسقف قراءة، حشو/خط
    // clamp، ومؤلّف لاصق أسفل الشاشة في كل المقاسات
    // (صغيرة/مكبرة/ملء شاشة) بدل بطاقات إعدادات
    // تملأ العرض وتدفع المحادثة لأسفل الصفحة.
    // الصدق ثابت: واجهة فقط بلا ادعاء خدمة ذكاء.
    shell(
        dir, "مساعد ONYX RUST",
        private,
        &format!(
            "<style>\
             .leo-wrap{{width:min(760px,100%);margin:0 auto}}\
             .leo-note{{font-size:clamp(12.5px,1.6vw,14px);line-height:1.6}}\
             .leo-chat{{min-height:min(38vh,420px)}}\
             .leo-empty{{text-align:center;padding:clamp(24px,8vh,72px) 16px}}\
             .leo-wrap .bubble{{max-width:min(82%,620px)}}\
             .leo-composer{{position:sticky;bottom:12px}}\
             .leo-composer textarea{{width:100%;box-sizing:border-box;\
               min-width:0;min-height:clamp(52px,10vh,88px);resize:vertical}}\
             .leo-composer .row{{display:flex;flex-wrap:wrap;gap:8px;\
               align-items:center;justify-content:space-between}}\
             .leo-wrap details.card summary{{cursor:pointer;font-weight:700}}\
             .leo-wrap input:not([type=checkbox]){{width:min(100%,520px);\
               box-sizing:border-box;min-width:0}}\
             @media (max-width:640px){{.leo-wrap .bubble{{max-width:94%}}\
               .leo-composer{{bottom:6px}}}}\
             @media (min-width:1600px){{.leo-wrap{{width:min(820px,92vw)}}}}\
             </style><div class=leo-wrap>\
             <p class=\"card leo-note\"><strong>مساعد ONYX — واجهة فقط، أولوية منخفضة:</strong> \
             بلا ادعاء خدمة: لا خدمة مساعد ONYX ولا بوابة نماذج عندنا ولا وعد بها، \
             ولا خدمة Brave ولا مفتاحها ولا اشتراكها أبدًا. يعمل فقط بنموذج تضبطه \
             أنت (BYOM: endpoint متوافق مع OpenAI <code>/chat/completions</code> + \
             اسم نموذج + مفتاحك إن لزم، أو نموذج محلي).</p>\
             <section class=leo-chat aria-label=\"المحادثة\">{bubbles}</section>\
             <div class=\"card leo-composer\"><form method=get action=\"onyx://leo\">\
             <label>رسالتك<textarea name=text maxlength=8000 \
             placeholder=\"اكتب للمساعد…\"></textarea></label>\
             <div class=row><label><input type=checkbox name=use_context value=1 \
             style=\"min-width:auto\"> إرفاق سياق الصفحة المحفوظ ({} محرف)</label>\
             <span><a href=\"onyx://leo?action=clear&amp;confirm=1\">مسح المحادثة</a> \
             <button name=action value=send>إرسال</button></span></div></form></div>\
             <details class=card><summary>ضبط نموذجك (BYOM)</summary>\
             <form method=post action=\"onyx://leo\"><input type=hidden name=action value=save-config>\
             <label>رابط الخدمة <input name=endpoint dir=ltr value=\"{}\" \
             placeholder=\"https://…/v1/chat/completions\"></label><br>\
             <label>اسم النموذج <input name=model dir=ltr value=\"{}\"></label> \
             <label>المفتاح (يُكتب فقط) <input name=key type=password autocomplete=off \
             placeholder=\"{}\"></label> <button>حفظ الضبط</button></form>\
             <p class=muted>سياق الصفحة يُمسح بعد إرسال ناجح، وتُرسل آخر 20 رسالة لخدمتك. \
             لالتقاط سياق الصفحة الحالية اختر «مساعد ONYX: سياق الصفحة» من القائمة.</p></details>\
             <details class=card><summary>حالة الخدمة والإعدادات</summary>{}{}</details></div>",
            context.chars().count(),
            esc(&endpoint),
            esc(&model),
            if has_key { "محفوظ — اتركه فارغًا للإبقاء" } else { "غير محفوظ" },
            dedicated_service_card(dir, onyx_rust_services::ServiceId::Leo, private),
            leo_settings_card(dir, private),
        ),
    )
}

pub(crate) fn sync_page(dir: &Path, private: bool) -> String {
    // بند 40: المزامنة ملغاة — لا سلسلة ولا خادم ولا
    // تصدير/استيراد مزامنة. التسجيل والسجل محليان.
    // حذف إعدادات Sync المحلية القديمة وحده باقٍ تنظيفًا.
    let delete_local = if private {
        String::new()
    } else {
        "<form method=get action=\"onyx://sync\">\
         <input type=hidden name=action value=delete-local>\
         <input type=hidden name=confirm value=1>\
         <button>حذف إعدادات المزامنة المحلية القديمة</button></form>"
            .to_string()
    };
    shell(
        dir,
        "المزامنة — ملغاة",
        private,
        &format!(
            "{}<div class=card><p><strong>المزامنة ملغاة بقرار عبد الله — محلي فقط لخصوصية أكثر.</strong> \
             لا خدمة مزامنة ولا سلسلة أجهزة ولا خادم ولا Cloudflare ولا أي خدمة خارجية. \
             التسجيل والسجل والإشارات محلية على جهازك فقط ولا تغادره بالمزامنة.</p>{delete_local}</div>",
            dedicated_service_card(dir, onyx_rust_services::ServiceId::Sync, private)
        ),
    )
}

pub(crate) fn tor_page(dir: &Path, private: bool) -> String {
    shell(
        dir, "Tor",
        private,
        &format!("{}<div class=card><p><strong>غير متاح كمتصفح Tor في هذه الشريحة، ولا نحاكيه.</strong> \
         Brave Tor يحتاج عميل Tor نفسه (مكوّن يُنزَّل ويُحدَّث بتوقيع)، ونافذة ببروفايل \
         معزول ووكيل SOCKS وسياسات بصمة/تسريب DNS بعمق المحرك — وCEF Alloy عندنا لا يعرض \
         وكيلًا لكل سياق طلب. فتح نافذة عادية وتسميتها Tor كذبٌ على المستخدم فلا نفعل.</p>\
         <p>القرار المطلوب من عبد الله: (1) اعتماد توزيع عميل Tor الرسمي وتحديثه الموقّع \
         معنا، و(2) مسار المحرك الذي يسمح بوكيل لكل نافذة (WebView2/ويندوز أو عملية \
         منفصلة بوكيل)، و(3) قبول حدود البصمة مقارنة بمتصفح Tor الرسمي.</p>\
         <p><a href=\"onyx://tor?action=check-local\">فحص تشخيصي: هل Tor محلي يستمع على 9050/9150؟</a> \
         (تشخيص فقط، لا يفعّل تصفح Tor).</p></div>", dedicated_service_card(dir, onyx_rust_services::ServiceId::Tor, private))
    )
}

pub(crate) fn rewards_page(dir: &Path, private: bool) -> String {
    shell(
        dir,
        "Rewards",
        private,
        &format!(
            "{}<div class=card><p><strong>غير متاح، ولا رصيد مخترع.</strong> Brave Rewards \
         منظومة منتج كاملة: خادم إعلانات وقياس انتباه، رمز BAT، محافظ وصاية \
         ‏(Uphold/Gemini وغيرهما)، مكافحة احتيال، واعتبارات قانونية/ضريبية حسب البلد.</p>\
         <p>القرار المطلوب من عبد الله قرار منتج لا كود: هل نبني منظومة مكافآت خاصة \
         بنا أصلًا (خادم وتمويل وشركاء دفع وامتثال) أم تبقى خارج ONYX RUST؟ \
         حتى القرار لا إعلانات مدفوعة ولا نقاط وهمية.</p></div>",
            dedicated_service_card(dir, onyx_rust_services::ServiceId::Rewards, private)
        ),
    )
}
