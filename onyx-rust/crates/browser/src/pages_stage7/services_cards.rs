use super::*;

/// قرارات الخدمات المحفوظة في بروفايل هذا المجلد
/// (TF-10): `service_<key>_enabled/consent` في
/// `stage7.txt`، وقيمة `"1"` وحدها نعم. غياب القرار =
/// مطفأة، ووجود وجهة لا يصنع تفعيلًا ولا موافقة.
/// استثناءا الأصل (TEAM12): P3A مفعّل افتراضيًا كما
/// Brave Browser فغيابه تفعيل و`"0"` وحدها إطفاء،
/// وSync/P3A بلا موافقة ثانية — مفتاح P3A وبدء
/// سلسلة Sync هما التحكم الوحيد كما الأصل.
pub(crate) fn service_decision(
    dir: &Path,
    id: onyx_rust_services::ServiceId,
) -> onyx_rust_services::shell_bridge::ServiceDecision {
    use onyx_rust_services::shell_bridge::{decision_config_key, decision_from_config_values_for};
    decision_from_config_values_for(
        id,
        &config_get(dir, &decision_config_key(id, false)),
        &config_get(dir, &decision_config_key(id, true)),
    )
}

/// نماذج صفحات الخدمات لبروفايل على القرص
/// (TEAM10-PAGEMODEL): التهيئة نفسها التي يقرأها
/// ملخص إقلاع المضيفين في `integration` (وجهات الست
/// عشرة + قرارات صريحة)، فبوابة الصفحة هي بوابة
/// الملخص لا مسارًا موازيًا.
pub(crate) fn page_models_for_dir(dir: &Path) -> Vec<onyx_rust_services::shell_bridge::PageModel> {
    crate::integration::page_models_for_dir(dir)
}

pub(crate) fn page_model_for(
    dir: &Path,
    id: onyx_rust_services::ServiceId,
) -> Option<onyx_rust_services::shell_bridge::PageModel> {
    page_models_for_dir(dir)
        .into_iter()
        .find(|m| m.service == id)
}

pub(crate) fn surface_ar(surface: onyx_rust_services::shell_bridge::Surface) -> &'static str {
    use onyx_rust_services::shell_bridge::Surface;
    match surface {
        Surface::Settings => "الإعدادات",
        Surface::Sidebar => "الشريط الجانبي",
        Surface::NewTab => "صفحة التبويب الجديد",
        Surface::Toolbar => "شريط الأدوات",
        Surface::AddressBar => "شريط العنوان",
    }
}

/// وجهة محفوظة صالحة الشكل للعرض: قيمة فاسدة أو
/// وجهة Brave مزروعة في الملف لا تُعاد طباعتها في
/// الصفحة (قد تحمل اعتمادًا) بل تُعلن مرفوضة.
pub(crate) fn display_endpoint(dir: &Path, id: onyx_rust_services::ServiceId) -> Option<String> {
    let raw = crate::integration::service_endpoint_for_dir(dir, id)?;
    onyx_rust_services::Endpoint::parse(&raw)
        .ok()
        .map(|ep| ep.origin().to_string())
}

pub(crate) fn has_rejected_endpoint(dir: &Path, id: onyx_rust_services::ServiceId) -> bool {
    match crate::integration::service_endpoint_for_dir(dir, id) {
        Some(raw) => onyx_rust_services::Endpoint::parse(&raw).is_err(),
        None => false,
    }
}

/// نماذج قرار التفعيل/الموافقة لخدمة (TF-10): كل
/// قرار وحده وبزر صريح، والخاصة عرض فقط.
pub(crate) fn decision_forms(
    dir: &Path,
    id: onyx_rust_services::ServiceId,
    private: bool,
) -> String {
    // بند 40: ملغاة لا نماذج تفعيل/موافقة لها.
    if private || id.cancelled_local_only() {
        return String::new();
    }
    let decision = service_decision(dir, id);
    let key = id.key();
    // Sync/P3A: تحكم واحد كما الأصل، بلا نموذج موافقة ثانية.
    let single_control = matches!(
        id,
        onyx_rust_services::ServiceId::Sync | onyx_rust_services::ServiceId::P3a
    );
    let toggle = if decision.enabled {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=disable>\
             <input type=hidden name=service value={key}>\
             <button>تعطيل</button></form>"
        )
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=enable>\
             <input type=hidden name=service value={key}>\
             <input type=hidden name=confirm value=1>\
             <button>تفعيل بقراري</button></form>"
        )
    };
    let consent = if single_control {
        String::new()
    } else if decision.consent {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=revoke-consent>\
             <input type=hidden name=service value={key}>\
             <button>سحب الموافقة</button></form>"
        )
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=consent>\
             <input type=hidden name=service value={key}>\
             <input type=hidden name=confirm value=1>\
             <button>أوافق صراحة على الإرسال لخدمتي المضبوطة</button></form>"
        )
    };
    format!("{toggle}{consent}")
}

/// نموذج ضبط وجهة خدمة (TEAM10): أصل فقط
/// (`https://…` أو `http://localhost:…`) بلا مسار
/// ولا اعتماد ولا استعلام، ويُحفظ بعد تحقق
/// `Endpoint::parse` نفسه (وجهة Brave مرفوضة).
/// ضبط الوجهة لا يفعّل الخدمة ولا يمنح موافقة.
pub(crate) fn endpoint_form(
    dir: &Path,
    id: onyx_rust_services::ServiceId,
    private: bool,
) -> String {
    if id.cancelled_local_only() {
        return "<p class=muted>ملغاة بقرار عبد الله — محلي فقط، لا وجهة تُضبط لها.</p>".into();
    }
    if private {
        return "<p class=muted>ضبط الوجهة من نافذة عادية لا خاصة.</p>".into();
    }
    let key = id.key();
    let current = display_endpoint(dir, id).unwrap_or_default();
    let rejected = if has_rejected_endpoint(dir, id) {
        "<p class=warn>قيمة وجهة محفوظة مرفوضة الشكل/الوجهة؛ لا تُستعمل ولا تُعرض. اضبط وجهة صالحة أو امسحها.</p>"
    } else {
        ""
    };
    let clear = if crate::integration::service_endpoint_for_dir(dir, id).is_some() {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=clear-endpoint>\
             <input type=hidden name=service value={key}>\
             <input type=hidden name=confirm value=1>\
             <button>مسح الوجهة المضبوطة</button></form>"
        )
    } else {
        String::new()
    };
    format!(
        "{rejected}<form method=get action=\"onyx://services\">\
         <input type=hidden name=action value=set-endpoint>\
         <input type=hidden name=service value={key}>\
         <input type=hidden name=confirm value=1>\
         <label>وجهة خدمتنا (أصل فقط) <input name=endpoint dir=ltr value=\"{}\" \
         placeholder=\"http://127.0.0.1:8443 (محلي فقط)\"></label> \
         <button>حفظ الوجهة بقراري</button></form>{clear}\
         <p class=muted>حفظ الوجهة وحده لا يفعّل الخدمة ولا يمنح موافقة إرسال؛ \
         التفعيل والموافقة قراران منفصلان أعلاه. لا وجهة Brave ولا مفتاح هنا.</p>",
        esc(&current)
    )
}

/// بطاقة نموذج خدمة واحدة كما يرسمها `PageModel`
/// حرفيًا (TEAM10): بوابة وجاهزية خادم/محلي ووضع
/// محلي وعائق وفعل أساسي مفعّل فقط حين
/// `primary_enabled`، ورابط صفحة تفصيل الخدمة
/// الحية دائمًا. تستعملها قائمة الخدمات وصفحة
/// التفصيل وصفحات الخدمات المخصصة القائمة.
pub(crate) fn service_model_card(
    dir: &Path,
    model: &onyx_rust_services::shell_bridge::PageModel,
    private: bool,
    detail: bool,
) -> String {
    let decision = service_decision(dir, model.service);
    let key = model.service.key();
    let primary = match (model.primary_target, model.primary_enabled) {
        (Some(target), true) => format!(
            "<a href=\"{target}\"><button type=button>{}</button></a>",
            esc(model.primary_action)
        ),
        _ => {
            let reason = model.blocker_ar.unwrap_or(model.gate_label_ar);
            format!(
                "<button type=button disabled title=\"{}\">{}</button> \
                 <span class=muted>السبب: {}</span>",
                esc(reason),
                esc(model.primary_action),
                esc(reason)
            )
        }
    };
    let local_mode = model
        .local_mode_ar
        .map(|m| format!("<p>الوضع المحلي: {}</p>", esc(m)))
        .unwrap_or_default();
    let blocker = model
        .blocker_ar
        .map(|b| format!("<p class=warn>العائق الحالي: {}</p>", esc(b)))
        .unwrap_or_default();
    let endpoint_line = match display_endpoint(dir, model.service) {
        Some(ep) => format!("<p>الوجهة المضبوطة: <code>{}</code></p>", esc(&ep)),
        None if has_rejected_endpoint(dir, model.service) => {
            "<p class=warn>الوجهة المحفوظة مرفوضة ولا تُستعمل.</p>".into()
        }
        None => "<p class=muted>لا وجهة مضبوطة بعد.</p>".into(),
    };
    let detail_link = if detail {
        "<p><a href=\"onyx://services\">كل خدمات ONYX</a></p>".to_string()
    } else {
        format!("<p><a href=\"onyx://services?service={key}\">صفحة الخدمة وضبط وجهتها</a></p>")
    };
    let endpoint_section = if detail {
        endpoint_form(dir, model.service, private)
    } else {
        String::new()
    };
    format!(
        "<div class=card><h2>{}</h2><p>{}</p>\
         <p class=muted>موضع الظهور: {} · قرارك: التفعيل {}، الموافقة {}</p>\
         <p>البوابة: <span class='gate {}'>{}</span> <code>{}</code> <span class=chip>{key}</span></p>\
         <p>جاهزية الخادم: {} · الجاهزية المحلية: {}</p>\
         {local_mode}{blocker}{endpoint_line}\
         <p>{primary}</p>{}{endpoint_section}{detail_link}</div>",
        esc(model.title),
        esc(model.subtitle),
        surface_ar(model.surface),
        if decision.enabled {
            "مفعّل"
        } else {
            "مطفأ"
        },
        if decision.consent {
            "ممنوحة"
        } else {
            "غير ممنوحة"
        },
        if model.server_ready || model.local_ready {
            "gate-ready"
        } else {
            "gate-blocked"
        },
        esc(model.gate_label_ar),
        crate::integration::gate_label(model.gate),
        if model.server_ready {
            "يجوز محاولة فعل خادمي عبر وجهتك المضبوطة"
        } else {
            "غير جاهز — لا خدمة منشورة ولا محاولة إرسال"
        },
        if model.local_ready {
            "وضع محلي يعمل الآن"
        } else {
            "الوضع المحلي غير جاهز بعد"
        },
        decision_forms(dir, model.service, private),
    )
}

/// بطاقة نموذج الخدمة لصفحتها المخصصة القائمة
/// (مزامنة/ترجمة/مساعد/أخبار/بحث/Tor/مكافآت):
/// مستدعٍ حي لـ`PageModel` في كل صفحة، فلا تعرض
/// الصفحة حالة تخالف بوابة الخدمات.
pub(crate) fn dedicated_service_card(
    dir: &Path,
    id: onyx_rust_services::ServiceId,
    private: bool,
) -> String {
    match page_model_for(dir, id) {
        Some(model) => service_model_card(dir, &model, private, false),
        None => String::new(),
    }
}

/// نموذج مساعد محملًا بإعدادات البروفايل واتفاق أول
/// استعمال المحفوظين (TEAM12)؛ الاتفاق قرار منفصل
/// عن الإعدادات والتفعيل والموافقة والوجهة.
pub(crate) fn leo_from_dir(dir: &Path) -> onyx_rust_services::leo::Assistant {
    let mut assistant = onyx_rust_services::leo::Assistant::new();
    assistant.apply_config(&|key| config_get(dir, key));
    assistant.agreement_accepted = config_get(dir, "service_assistant_agreement") == "1";
    assistant
}

/// نموذج Ads محملًا بإعدادات البروفايل المحفوظة
/// (TEAM12-LEO-ADS): غياب/فساد = افتراضي تسجيل
/// الأصل. الانضمام ليس إعداد Ads لكنه بوابة
/// إعلانات الإشعار في الأصل (`brave.rewards.enabled`)،
/// فيُقرأ من قرار خدمة Rewards الواحد (موجة 18ب:
/// كان يبقى مطفأ دائمًا فالبطاقة تحجب الإشعارات
/// ولو انضم المستخدم وفعّلها).
pub(crate) fn ads_from_dir(dir: &Path) -> onyx_rust_services::ads::AdsService {
    let mut ads = onyx_rust_services::ads::AdsService::new();
    ads.apply_config(&|key| config_get(dir, key));
    ads.opted_in = service_decision(dir, onyx_rust_services::ServiceId::Rewards).enabled;
    ads
}

/// بطاقة إعدادات Ads الحية بهويتنا (TEAM12-LEO-ADS):
/// حقول تسجيل الأصل الخمسة وسقف الساعة ورمز
/// التقسيم بقيمها وافتراضياتها وأسماء prefs، وزر
/// قلب صريح بتأكيد، والخاصة عرض فقط. لا endpoint
/// ولا هوية Brave في البطاقة؛ ضبط إعداد لا ينضم
/// للمكافآت ولا يفعّل خدمة ولا يمنح موافقة ولا
/// يجلب كتالوجًا — تلك قرارات منفصلة أعلاه.
pub(crate) fn ads_settings_card(dir: &Path, private: bool) -> String {
    use onyx_rust_services::ads::AdsService;
    let ads = ads_from_dir(dir);
    let mut rows = String::new();
    for (key, pref, default, label) in AdsService::SETTINGS {
        let current = ads.get_setting(key).unwrap_or(*default);
        let control = if private {
            "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string()
        } else {
            format!(
                "<form method=get action=\"onyx://services\">\
                 <input type=hidden name=action value=set-ads-setting>\
                 <input type=hidden name=service value=ads>\
                 <input type=hidden name=setting value=\"{key}\">\
                 <input type=hidden name=value value={}>\
                 <input type=hidden name=confirm value=1>\
                 <button>{}</button></form>",
                u8::from(!current),
                if current { "إطفاء" } else { "تشغيل" }
            )
        };
        rows += &format!(
            "<tr><td>{}<br><code>{pref}</code></td>\
             <td>{} (افتراضي الأصل: {})</td><td>{control}</td></tr>",
            esc(label),
            if current { "مفعّل" } else { "مطفأ" },
            if *default { "مفعّل" } else { "مطفأ" },
        );
    }
    let (cap_key, cap_pref, cap_default) = AdsService::MAX_PER_HOUR_SETTING;
    let cap_control = if private {
        "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string()
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=set-ads-setting>\
             <input type=hidden name=service value=ads>\
             <input type=hidden name=setting value=\"{cap_key}\">\
             <label>القيمة <input name=value dir=ltr size=4 value=\"{}\"></label> \
             <input type=hidden name=confirm value=1>\
             <button>حفظ السقف</button></form>",
            ads.max_notification_ads_per_hour
        )
    };
    rows += &format!(
        "<tr><td>الحد الأقصى لإعلانات الإشعارات في الساعة<br><code>{cap_pref}</code></td>\
         <td>{} (افتراضي الأصل: {cap_default} = الفعّال {})</td><td>{cap_control}</td></tr>",
        ads.max_notification_ads_per_hour,
        ads.effective_hourly_cap(),
    );
    let (code_key, code_pref, code_default) = AdsService::SUBDIVISION_CODE_SETTING;
    let code_control = if private {
        "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string()
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=set-ads-setting>\
             <input type=hidden name=service value=ads>\
             <input type=hidden name=setting value=\"{code_key}\">\
             <label>الرمز <input name=value dir=ltr size=8 value=\"{}\"></label> \
             <input type=hidden name=confirm value=1>\
             <button>حفظ الرمز</button></form>",
            esc(&ads.subdivision_code)
        )
    };
    rows += &format!(
        "<tr><td>رمز التقسيم الفرعي المختار<br><code>{code_pref}</code></td>\
         <td>{} (افتراضي الأصل: {code_default})</td><td>{code_control}</td></tr>",
        esc(&ads.subdivision_code),
    );
    format!(
        "<div class=card><h2>إعدادات إعلانات ONYX كما تسجيل الأصل</h2>\
         <p class=muted>نظير ONYX بهويتنا: سلوك/إعدادات الأصل بلا أي \
         endpoint أو هوية Brave. إعلانات الإشعارات {} (تحتاج انضمام \
         المكافآت وإعداد الإشعارات معًا)؛ المموّلة {} وحدها بلا شرط \
         انضمام كما الأصل؛ سقف الساعة الفعّال {}. بلا كتالوج معلنين \
         مهيأ عندنا لا إعلان يظهر ولا تجريبي متنكر. ضبط أي إعداد وحده \
         لا ينضم ولا يفعّل ولا يوافق ولا يجلب كتالوجًا.</p>\
         <table>{rows}</table></div>",
        if ads.notification_ads_enabled() {
            "مفعّلة بقراريك"
        } else {
            "محجوبة"
        },
        if ads.sponsored_ads_enabled() {
            "مفعّلة"
        } else {
            "مطفأة"
        },
        ads.effective_hourly_cap(),
    )
}

/// فعل ضبط إعداد Ads واحد (TEAM12-LEO-ADS): تأكيد
/// صريح، خاصة محظورة، مفتاح من جدول النموذج وحده
/// (منطقي/سقف/رمز)، وكل رفض بلا أي كتابة. النجاح
/// يكتب مفتاح الإعداد وحده؛ الانضمام والتفعيل
/// والموافقة والوجهة لا تُمس.
pub(crate) fn ads_setting_action(
    dir: &Path,
    p: &std::collections::HashMap<String, String>,
    private: bool,
) -> String {
    use onyx_rust_services::ads::AdsService;
    if private {
        set_notice(dir, "إعدادات الإعلانات تُضبط من نافذة عادية لا خاصة.");
        return "ADS_SETTING_PRIVATE_BLOCKED".into();
    }
    if p.get("confirm").map(String::as_str) != Some("1") {
        set_notice(dir, "ضبط الإعداد يحتاج تأكيدك الصريح من زر الصفحة.");
        return "ADS_SETTING_NEEDS_CONFIRM".into();
    }
    let key = p.get("setting").map(String::as_str).unwrap_or("");
    let raw = p.get("value").map(String::as_str).unwrap_or("");
    let mut ads = ads_from_dir(dir);
    let accepted = if key == AdsService::MAX_PER_HOUR_SETTING.0 {
        raw.parse::<i64>()
            .map(|v| ads.set_max_per_hour(v))
            .unwrap_or(false)
    } else if key == AdsService::SUBDIVISION_CODE_SETTING.0 {
        ads.set_subdivision_code(raw)
    } else {
        match raw {
            "1" => ads.set_setting(key, true),
            "0" => ads.set_setting(key, false),
            _ => false,
        }
    };
    if !accepted {
        set_notice(
            dir,
            "إعداد إعلانات غير معروف أو قيمة غير صالحة؛ لم يتغير شيء.",
        );
        return "ADS_SETTING_REJECTED".into();
    }
    config_set(dir, key, raw);
    let decision = service_decision(dir, onyx_rust_services::ServiceId::Ads);
    set_notice(
        dir,
        format!(
            "حُفظ إعداد الإعلانات. التفعيل {} والموافقة {} كما هما؛ الإعداد وحده لا ينضم ولا يفعّل ولا يوافق ولا يضبط وجهة.",
            if decision.enabled { "مفعّل" } else { "مطفأ" },
            if decision.consent {
                "ممنوحة"
            } else {
                "غير ممنوحة"
            },
        ),
    );
    format!(
        "ADS_SETTING key={key} value={raw} enabled={} consent={}",
        u8::from(decision.enabled),
        u8::from(decision.consent),
    )
}

/// بطاقة إعدادات المساعد الحية (TEAM12): حقول TEAM11
/// الأحد عشر بقيمها وافتراضيات تسجيل الأصل وأسماء
/// prefs، وزر قلب صريح بتأكيد، والخاصة عرض فقط.
/// إن عطّلت الميزة أصلًا فالإعدادات غير مسجلة في
/// الأصل (`IsAIChatEnabled`) فتُعرض ولا تُضبط.
pub(crate) fn leo_settings_card(dir: &Path, private: bool) -> String {
    use onyx_rust_services::leo::{Assistant, EntryPoint};
    let assistant = leo_from_dir(dir);
    let feature_on = assistant_feature_enabled_by_default();
    let mut rows = String::new();
    for (key, pref, default, label) in Assistant::SETTINGS {
        let current = assistant.get_setting(key).unwrap_or(*default);
        let control = if private {
            "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string()
        } else if !feature_on {
            "<span class=muted>ميزة المساعد معطّلة؛ الإعداد غير مسجل في الأصل</span>".to_string()
        } else {
            format!(
                "<form method=get action=\"onyx://leo\">\
                 <input type=hidden name=action value=set-setting>\
                 <input type=hidden name=setting value=\"{key}\">\
                 <input type=hidden name=value value={}>\
                 <input type=hidden name=confirm value=1>\
                 <button>{}</button></form>",
                u8::from(!current),
                if current { "إطفاء" } else { "تشغيل" }
            )
        };
        rows += &format!(
            "<tr><td>{}<br><code>{pref}</code></td>\
             <td>{} (افتراضي الأصل: {})</td><td>{control}</td></tr>",
            esc(label),
            if current { "مفعّل" } else { "مطفأ" },
            if *default { "مفعّل" } else { "مطفأ" },
        );
    }
    format!(
        "<div class=card><h2>إعدادات المساعد كما تسجيل الأصل</h2>\
         <p class=muted>أولوية منخفضة: واجهة وإعدادات محفوظة بلا ادعاء \
         خدمة — لا خدمة مساعد ONYX ولا بوابة نماذج عندنا. ظهور المداخل بقرار الإعداد وحده: زر شريط \
         الأدوات {}، قائمة السياق {}، إكمال شريط العنوان {} — \
         الظهور قبل قبول اتفاق أول استعمال كما الأصل، والقبول \
         بوابة استعمال لا ظهور. إرسال محتوى الصفحة لتنظيم \
         التبويبات {} (opt-in مستقل + اتفاق + تنظيم مفعّل). \
         ضبط أي إعداد وحده لا يقبل اتفاقًا ولا يفعّل الخدمة ولا \
         يمنح موافقة إرسال ولا يضبط وجهة؛ تلك قرارات منفصلة، \
         ولا وجهة Brave أبدًا. إطفاء تخزين السجل يخفي السجل \
         القائم ويمنع كتابة جديد ولا يحذف القديم؛ الحذف بزر \
         مسح المحادثة الصريح وحده.</p><table>{rows}</table></div>",
        if assistant.entry_visible(EntryPoint::ToolbarButton) {
            "ظاهر"
        } else {
            "مخفي"
        },
        if assistant.entry_visible(EntryPoint::ContextMenu) {
            "ظاهرة"
        } else {
            "مخفية"
        },
        if assistant.entry_visible(EntryPoint::Omnibox) {
            "ظاهر"
        } else {
            "مخفي"
        },
        if assistant.tab_org_may_send_page_content() {
            "مسموح بقراراتك"
        } else {
            "محجوب"
        },
    )
}

/// بطاقة جمع بيانات P3A الحية (TEAM12) كما صفحة
/// جمع بيانات الأصل: مفتاح P3A ومفتاح نبض إحصاء
/// الاستعمال، افتراضيهما مفعّل كما Brave Browser،
/// وإقرار الإشعار، والأسئلة المعلنة، وحذف/تصدير
/// المحلي. لا مجمّع منشور عندنا ولا وجهة Brave:
/// التفعيل الافتراضي لا يرسل شيئًا بلا وجهة مقابلنا.
pub(crate) fn p3a_settings_card(dir: &Path, private: bool) -> String {
    let decision = service_decision(dir, onyx_rust_services::ServiceId::P3a);
    let stats_ping = config_get(dir, "service_p3a_stats_ping") != "0";
    // إقرار الإشعار بافتراضي الأصل `first_run`: غياب
    // القيمة في بروفايل جديد = مقرّ به عبر الترحيب،
    // و"0" الصريحة وحدها غير مقرّ به (قدامى/بعد حذف).
    let notice_ack = config_get(dir, "service_p3a_notice_ack") != "0";
    let mut questions = String::new();
    for q in onyx_rust_services::p3a::QUESTIONS {
        questions += &format!(
            "<tr><td>{}</td><td><code>{}</code></td><td>{:?}</td></tr>",
            esc(q.description),
            q.name,
            q.buckets
        );
    }
    let controls = if private {
        "<p class=muted>الضبط من نافذة عادية لا خاصة.</p>".to_string()
    } else {
        format!(
            "<form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=set-stats-ping>\
             <input type=hidden name=service value=p3a>\
             <input type=hidden name=value value={}>\
             <input type=hidden name=confirm value=1>\
             <button>{} نبض إحصاء الاستعمال</button></form>\
             <form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=ack-p3a-notice>\
             <input type=hidden name=service value=p3a>\
             <input type=hidden name=confirm value=1>\
             <button>أقرّ بإشعار الإحصاء المجهول</button></form>\
             <form method=get action=\"onyx://services\">\
             <input type=hidden name=action value=delete-p3a-local>\
             <input type=hidden name=service value=p3a>\
             <input type=hidden name=confirm value=1>\
             <button>حذف بيانات P3A المحلية وإطفاؤه</button></form>",
            u8::from(!stats_ping),
            if stats_ping {
                "إطفاء"
            } else {
                "تشغيل"
            }
        )
    };
    format!(
        "<div class=card><h2>جمع البيانات كما الأصل</h2>\
         <p>الإحصاء المجهول (P3A) {} — افتراضي Brave Browser مفعّل، \
         ومفتاحه في بطاقة الخدمة أعلاه هو التحكم الوحيد بلا موافقة ثانية. \
         نبض إحصاء الاستعمال {} (افتراضي الأصل: مفعّل). إشعار P3A {}.</p>\
         <p class=warn>قيد خادم معلن: لا مجمّع منشور عندنا ولا وجهة أو مفتاح \
         Brave، فلا جمع يُرسل لأي جهة حتى تُضبط وجهة مقابلنا صراحة؛ \
         قبلها البوابة غير مهيأة. الأسئلة المعلنة بنصها ودلائها:</p>\
         <table>{questions}</table>{controls}\
         <p class=muted>تصدير المحلي: هذه البطاقة هي عرض إعداداتك وأسئلتك؛ \
         سجل الإرسال في نموذج الخدمة المحلي ولا يُحفظ في البروفايل بعد \
         (عيب صريح)، وحذفه مع العدّادات بزر الحذف في نموذج الخدمة.</p></div>",
        if decision.enabled {
            "مفعّل"
        } else {
            "مطفأ بقرارك"
        },
        if stats_ping {
            "مفعّل"
        } else {
            "مطفأ بقرارك"
        },
        if notice_ack {
            "مقرّ به"
        } else {
            "غير مقرّ به بعد"
        },
    )
}
