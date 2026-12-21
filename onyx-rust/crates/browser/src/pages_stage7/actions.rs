use super::*;

/// أفعال حقول TEAM14 من الصفحات الحية: تأكيد صريح
/// وخاصة محظورة وقيم معروفة وحدهما، وكل رفض بلا
/// كتابة. النجاح يكتب مفتاح الحقل وحده؛ قرارات
/// التفعيل/الموافقة/الوجهة لا تُمس.
pub(crate) fn team15_field_action(
    page: &str,
    dir: &Path,
    p: &std::collections::HashMap<String, String>,
    private: bool,
    action: &str,
) -> String {
    use crate::service_fields as fields;
    if private {
        set_notice(dir, "حقول الخدمة تُضبط من نافذة عادية لا خاصة.");
        return "TEAM15_FIELD_PRIVATE_BLOCKED".into();
    }
    if p.get("confirm").map(String::as_str) != Some("1") {
        set_notice(dir, "ضبط الحقل يحتاج تأكيدك الصريح من زر الصفحة.");
        return "TEAM15_FIELD_NEEDS_CONFIRM".into();
    }
    let bool_value = match p.get("value").map(String::as_str) {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    };
    match (page, action) {
        ("translate", "set-auto-translate") => match bool_value {
            Some(value) => {
                config_set(
                    dir,
                    fields::TRANSLATE_AUTO_KEY,
                    if value { "1" } else { "0" },
                );
                let translate = fields::translate_from_dir(dir);
                set_notice(
                    dir,
                    if translate.features.enable_auto_translate {
                        "حُفظ اختيار الترجمة التلقائية."
                    } else {
                        "حُفظ الاختيار؛ ميزة الترجمة التلقائية معطّلة فلا ترجمة تلقائية حتى تفعيلها."
                    },
                );
                format!(
                    "TEAM15_TRANSLATE_AUTO enabled={} feature={}",
                    u8::from(value),
                    u8::from(translate.features.enable_auto_translate)
                )
            }
            None => "TEAM15_FIELD_REJECTED".into(),
        },
        ("translate", "set-lang-pref") => {
            let lang = p.get("lang").map(String::as_str).unwrap_or("");
            let pref = p.get("pref").map(String::as_str).unwrap_or("");
            let Some(lang) = onyx_rust_services::translate::TranslateService::normalize_lang(lang)
            else {
                set_notice(dir, "لغة أو اختيار ترجمة غير معروف؛ لم يتغير شيء.");
                return "TEAM15_FIELD_REJECTED".into();
            };
            if !matches!(pref, "always" | "never" | "ask") {
                set_notice(dir, "لغة أو اختيار ترجمة غير معروف؛ لم يتغير شيء.");
                return "TEAM15_FIELD_REJECTED".into();
            }
            config_set(dir, &fields::translate_lang_pref_key(lang), pref);
            set_notice(dir, "حُفظ اختيار لغة الترجمة.");
            format!("TEAM15_TRANSLATE_LANG_PREF lang={lang} pref={pref}")
        }
        ("services", "set-feature") => {
            let feature = p.get("feature").map(String::as_str).unwrap_or("");
            let service = p.get("service").map(String::as_str).unwrap_or("");
            let allowed = matches!(
                (service, feature),
                ("translate", fields::AUTO_TRANSLATE_FEATURE_KEY)
                    | ("account", fields::ACCOUNT_FEATURE_KEY)
                    | ("account", fields::EMAIL_ALIASES_FEATURE_KEY)
            );
            match (allowed, bool_value) {
                (true, Some(value)) => {
                    config_set(dir, feature, if value { "1" } else { "0" });
                    set_notice(
                        dir,
                        "حُفظ تجاوز الميزة (flags)؛ لا تفعيل خدمة ولا موافقة ولا وجهة تغيرت.",
                    );
                    format!(
                        "TEAM15_FEATURE service={service} feature={feature} enabled={}",
                        u8::from(value)
                    )
                }
                _ => "TEAM15_FIELD_REJECTED".into(),
            }
        }
        ("services", "set-email-aliases-enabled") => match bool_value {
            Some(value) => {
                config_set(
                    dir,
                    fields::EMAIL_ALIASES_ENABLED_KEY,
                    if value { "1" } else { "0" },
                );
                let account = fields::account_gate_from_dir(dir);
                format!(
                    "TEAM15_ACCOUNT enabled={} for_profile={}",
                    u8::from(account.is_enabled()),
                    u8::from(account.is_enabled_for_profile())
                )
            }
            None => "TEAM15_FIELD_REJECTED".into(),
        },
        ("services", "set-talk-show") => match bool_value {
            Some(value) => {
                config_set(
                    dir,
                    fields::TALK_SHOW_ON_NEW_TAB_KEY,
                    if value { "1" } else { "0" },
                );
                set_notice(dir, "حُفظ إظهار ودجت Talk على التبويب الجديد.");
                format!(
                    "TEAM15_TALK_SHOW enabled={} widget={}",
                    u8::from(value),
                    u8::from(fields::talk_widget_visible_for_dir(dir))
                )
            }
            None => "TEAM15_FIELD_REJECTED".into(),
        },
        ("services", "account-sign-out" | "account-clear-verification") => {
            let result = AccountStatePrefs::load_and_migrate(dir).and_then(|mut prefs| {
                if action == "account-sign-out" {
                    prefs.set_logged_out()
                } else {
                    prefs.clear_verification()
                }
            });
            match result {
                Ok(()) => {
                    set_notice(
                        dir,
                        if action == "account-sign-out" {
                            "سُجل الخروج محليًا: قاموس الحالة logged-out وحده."
                        } else {
                            "أُلغي التحقق المعلّق محليًا."
                        },
                    );
                    format!("TEAM15_ACCOUNT_STATE action={action} ok=1")
                }
                Err(error) => {
                    set_notice(
                        dir,
                        format!("تعذر حفظ حالة الحساب ({error})؛ لم يُدّعَ انتقال."),
                    );
                    format!("TEAM15_ACCOUNT_STATE action={action} ok=0")
                }
            }
        }
        _ => "TEAM15_FIELD_REJECTED".into(),
    }
}

/// فعل قلب إعداد مساعد واحد (TEAM12): تأكيد
/// صريح، خاصة محظورة، مفتاح من جدول النموذج وحده،
/// قيمة `"0"`/`"1"` فقط، وغير المسجل على المنصة/
/// الميزة المعطّلة مرفوض — وكل رفض بلا أي كتابة.
/// النجاح يكتب مفتاح الإعداد وحده؛ التفعيل والموافقة
/// والوجهة والاتفاق لا تُمس وتُعلن كما هي في السجل.
pub(crate) fn bool_setting_action(
    page: &str,
    dir: &Path,
    p: &std::collections::HashMap<String, String>,
    private: bool,
) -> String {
    use onyx_rust_services::ServiceId;
    let _ = page;
    let (id, tag) = (ServiceId::Leo, "LEO");
    if private {
        set_notice(dir, "إعدادات الخدمة تُضبط من نافذة عادية لا خاصة.");
        return format!("{tag}_SETTING_PRIVATE_BLOCKED");
    }
    if p.get("confirm").map(String::as_str) != Some("1") {
        set_notice(dir, "ضبط الإعداد يحتاج تأكيدك الصريح من زر الصفحة.");
        return format!("{tag}_SETTING_NEEDS_CONFIRM");
    }
    let key = p.get("setting").map(String::as_str).unwrap_or("");
    let value = match p.get("value").map(String::as_str) {
        Some("1") => true,
        Some("0") => false,
        _ => {
            set_notice(dir, "قيمة إعداد غير صالحة؛ لم يتغير شيء.");
            return format!("{tag}_SETTING_REJECTED");
        }
    };
    let accepted =
        assistant_feature_enabled_by_default() && leo_from_dir(dir).set_setting(key, value);
    if !accepted {
        set_notice(
            dir,
            "إعداد غير معروف أو غير مسجل على هذه المنصة/الميزة؛ لم يتغير شيء.",
        );
        return format!("{tag}_SETTING_REJECTED");
    }
    config_set(dir, key, if value { "1" } else { "0" });
    let decision = service_decision(dir, id);
    let gate = page_model_for(dir, id)
        .map(|m| crate::integration::gate_label(m.gate))
        .unwrap_or("NeedsOwnService");
    set_notice(
        dir,
        format!(
            "حُفظ الإعداد. التفعيل {} والموافقة {} كما هما؛ الإعداد وحده لا يفعّل ولا يوافق ولا يضبط وجهة.",
            if decision.enabled { "مفعّل" } else { "مطفأ" },
            if decision.consent {
                "ممنوحة"
            } else {
                "غير ممنوحة"
            },
        ),
    );
    format!(
        "{tag}_SETTING key={key} value={} enabled={} consent={} gate={gate}",
        u8::from(value),
        u8::from(decision.enabled),
        u8::from(decision.consent),
    )
}

/// بوابة إرسال المساعد (TEAM12، فشل مغلق): اتفاق
/// أول استعمال + تفعيل صريح + موافقة صريحة + وجهة
/// نموذج صالحة غير Brave + اسم نموذج — كلها قرارات
/// منفصلة، ونقص أيٍّ منها يمنع الإرسال والجلب معًا.
/// يعيد سطر الرفض أو `None` إن جاز الإرسال.
pub(crate) fn leo_send_blocker(dir: &Path) -> Option<&'static str> {
    if !assistant_feature_enabled_by_default() {
        return Some("LEO_SEND_DISABLED");
    }
    if config_get(dir, "service_assistant_agreement") != "1" {
        return Some("LEO_SEND_AGREEMENT_REQUIRED");
    }
    let decision = service_decision(dir, onyx_rust_services::ServiceId::Leo);
    if !decision.enabled {
        return Some("LEO_SEND_NOT_ENABLED");
    }
    if !decision.consent {
        return Some("LEO_SEND_NEEDS_CONSENT");
    }
    let endpoint = config_get(dir, "leo_endpoint");
    if !validate_service_endpoint(&endpoint) || config_get(dir, "leo_model").is_empty() {
        return Some("LEO_SEND_NO_ENDPOINT");
    }
    None
}

/// فعل قرار خدمة من صفحة الخدمات (TF-10): تفعيل/
/// تعطيل/موافقة صريحة/سحب موافقة، كلٌّ وحده. التفعيل
/// والموافقة يشترطان `confirm=1` من زر الصفحة الصريح،
/// والخاصة لا تكتب قرارات بروفايل، ومفتاح خدمة غريب
/// يُرفض. يعيد سطر حالة ببوابة الخدمة بعد القرار.
pub(crate) fn services_decision_action(
    dir: &Path,
    p: &std::collections::HashMap<String, String>,
    private: bool,
    action: &str,
) -> String {
    use onyx_rust_services::shell_bridge::{decision_config_key, service_from_key};
    if private {
        set_notice(dir, "قرارات الخدمات تُضبط من نافذة عادية لا خاصة.");
        return "SERVICES_PRIVATE_BLOCKED".into();
    }
    let Some(id) = p.get("service").and_then(|k| service_from_key(k)) else {
        set_notice(dir, "خدمة غير معروفة؛ لم يتغير شيء.");
        return "SERVICES_UNKNOWN_SERVICE".into();
    };
    // بند 40: تفعيل/موافقة ملغاة مرفوض؛ تعطيل/سحب تنظيف مسموح.
    if id.cancelled_local_only() && matches!(action, "enable" | "consent") {
        set_notice(
            dir,
            "هذه الخدمة ملغاة بقرار عبد الله — محلي فقط؛ لم يتغير شيء.",
        );
        return format!(
            "SERVICES_LOCAL_ONLY_CANCELLED service={} action={action}",
            id.key()
        );
    }
    if matches!(action, "enable" | "consent") && p.get("confirm").map(String::as_str) != Some("1") {
        set_notice(dir, "التفعيل والموافقة يحتاجان تأكيدك الصريح من زر الصفحة.");
        return "SERVICES_NEEDS_CONFIRM".into();
    }
    match action {
        "enable" => config_set(dir, &decision_config_key(id, false), "1"),
        "disable" => config_set(dir, &decision_config_key(id, false), "0"),
        "consent" => config_set(dir, &decision_config_key(id, true), "1"),
        "revoke-consent" => config_set(dir, &decision_config_key(id, true), "0"),
        _ => return "SERVICES_UNKNOWN_ACTION".into(),
    }
    let decision = service_decision(dir, id);
    let gate = page_model_for(dir, id)
        .map(|m| crate::integration::gate_label(m.gate))
        .unwrap_or("NeedsOwnService");
    set_notice(
        dir,
        format!(
            "حُفظ قرارك: التفعيل {}، الموافقة {}. البوابة الآن {gate}.",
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
        ),
    );
    format!(
        "SERVICES_DECISION service={} enabled={} consent={} gate={gate}",
        id.key(),
        u8::from(decision.enabled),
        u8::from(decision.consent),
    )
}

/// أفعال تهيئة خدمة من صفحتها الحية (TEAM10):
/// ضبط/مسح وجهة أي خدمة من الخمس عشرة، واشتراك
/// أخبار محلي واتفاق مساعد صريحان يحسمان عائق
/// `PageModel` المحلي. كلها بتأكيد صريح، والخاصة
/// محظورة، ووجهة Brave/فاسدة/بمسار/باعتماد تُرفض
/// بلا كتابة فوق القيمة القائمة وبلا طباعة القيمة
/// في السجل. ضبط الوجهة لا يمس التفعيل/الموافقة.
pub(crate) fn services_config_action(
    dir: &Path,
    p: &std::collections::HashMap<String, String>,
    private: bool,
    action: &str,
) -> String {
    use onyx_rust_services::shell_bridge::{endpoint_config_key, service_from_key};
    use onyx_rust_services::ServiceId;
    if private {
        set_notice(dir, "تهيئة الخدمات تُضبط من نافذة عادية لا خاصة.");
        return "SERVICES_PRIVATE_BLOCKED".into();
    }
    let Some(id) = p.get("service").and_then(|k| service_from_key(k)) else {
        set_notice(dir, "خدمة غير معروفة؛ لم يتغير شيء.");
        return "SERVICES_UNKNOWN_SERVICE".into();
    };
    if p.get("confirm").map(String::as_str) != Some("1") {
        set_notice(dir, "تهيئة الخدمة تحتاج تأكيدك الصريح من زر الصفحة.");
        return "SERVICES_NEEDS_CONFIRM".into();
    }
    // بند 40 محلي فقط: مزامنة/أخبار ملغاتان، فلا
    // تهيئة/اشتراك/أنواع لهما ولو تأكيد صريح. مسح
    // وجهة قديمة وحده مسموح تنظيفًا.
    if id.cancelled_local_only() && action != "clear-endpoint" {
        set_notice(
            dir,
            "هذه الخدمة ملغاة بقرار عبد الله — محلي فقط؛ لم يتغير شيء.",
        );
        return format!(
            "SERVICES_LOCAL_ONLY_CANCELLED service={} action={action}",
            id.key()
        );
    }
    match action {
        "set-endpoint" => {
            let raw = p.get("endpoint").map(|v| v.trim()).unwrap_or("");
            let parsed = onyx_rust_services::Endpoint::parse(raw);
            // وجهة خارجية (Cloudflare/غيرها) مرفوضة:
            // محلي loopback وحده (بند 40).
            let Ok(endpoint) = parsed.and_then(|ep| {
                if ep.is_local() {
                    Ok(ep)
                } else {
                    Err(onyx_rust_services::EndpointError::Scheme)
                }
            }) else {
                set_notice(
                    dir,
                    "وجهة مرفوضة: محلي فقط على جهازك (loopback) بلا مسار ولا اعتماد ولا استعلام؛ لا خدمات خارجية ولا Cloudflare ولا وجهة Brave. لم يتغير شيء.",
                );
                return format!("SERVICES_ENDPOINT_REJECTED service={}", id.key());
            };
            config_set(dir, &endpoint_config_key(id), endpoint.origin());
        }
        "clear-endpoint" => {
            config_set(dir, &endpoint_config_key(id), "");
            // وجهة الجلب القديمة للترجمة/المساعد هي
            // السقوط نفسه؛ مسح الوجهة يمسحها حتى لا
            // تعود البوابة مهيأة من خلف المسح.
            match id {
                ServiceId::Translate => config_set(dir, "translate_endpoint", ""),
                ServiceId::Leo => config_set(dir, "leo_endpoint", ""),
                _ => {}
            }
        }
        "local-opt-in" if id == ServiceId::News => {
            config_set(dir, "service_news_local_opt_in", "1");
            // اشتراك صريح من صفحة التفصيل يظهر اليوم
            // على NTP أيضًا (pref الأصل المستقل)، وإلا
            // بقي IsEnabled مطفأ رغم الانضمام.
            config_set(dir, "brave.new_tab_page.show_brave_news", "1");
        }
        "local-opt-out" if id == ServiceId::News => {
            config_set(dir, "service_news_local_opt_in", "0");
        }
        "accept-agreement" if id == ServiceId::Leo => {
            config_set(dir, "service_assistant_agreement", "1");
        }
        "revoke-agreement" if id == ServiceId::Leo => {
            config_set(dir, "service_assistant_agreement", "0");
        }
        // TEAM12 Sync/P3A كما الأصل: أنواع و«كل شيء»
        // ونبض استعمال وإقرار إشعار وحذف محلي، كلها
        // بتأكيد وخاصة محظورة وقيم "0"/"1" وحدها.
        "set-sync-type" if id == ServiceId::Sync => {
            let Some(t) = p
                .get("type")
                .and_then(|k| onyx_rust_services::sync::DataType::from_key(k))
            else {
                set_notice(dir, "نوع مزامنة غير معروف؛ لم يتغير شيء.");
                return "SERVICES_UNKNOWN_ACTION".into();
            };
            match p.get("value").map(String::as_str) {
                Some(v @ ("0" | "1")) => config_set(dir, &format!("sync_type_{}", t.key()), v),
                _ => {
                    set_notice(dir, "قيمة إعداد غير صالحة؛ لم يتغير شيء.");
                    return "SERVICES_UNKNOWN_ACTION".into();
                }
            }
        }
        "set-sync-everything" if id == ServiceId::Sync => {
            match p.get("value").map(String::as_str) {
                Some(v @ ("0" | "1")) => config_set(dir, "sync_everything", v),
                _ => {
                    set_notice(dir, "قيمة إعداد غير صالحة؛ لم يتغير شيء.");
                    return "SERVICES_UNKNOWN_ACTION".into();
                }
            }
        }
        "set-stats-ping" if id == ServiceId::P3a => match p.get("value").map(String::as_str) {
            Some(v @ ("0" | "1")) => config_set(dir, "service_p3a_stats_ping", v),
            _ => {
                set_notice(dir, "قيمة إعداد غير صالحة؛ لم يتغير شيء.");
                return "SERVICES_UNKNOWN_ACTION".into();
            }
        },
        "ack-p3a-notice" if id == ServiceId::P3a => {
            config_set(dir, "service_p3a_notice_ack", "1");
        }
        "delete-p3a-local" if id == ServiceId::P3a => {
            // حذف محلي + إطفاء صريح: بلا "0" يعود
            // افتراضي الأصل مفعّلًا، فالحذف وحده لا
            // يكفي لإيقاف الجمع كما ينتظر المستخدم.
            config_set(dir, "service_p3a_enabled", "0");
            config_set(dir, "service_p3a_stats_ping", "0");
            // "0" صريحة لا غياب: الغياب افتراضي
            // first_run المقرّ به، فلا يعود الإقرار
            // صامتًا بعد الحذف.
            config_set(dir, "service_p3a_notice_ack", "0");
        }
        _ => return "SERVICES_UNKNOWN_ACTION".into(),
    }
    let model = page_model_for(dir, id);
    let gate = model
        .as_ref()
        .map(|m| crate::integration::gate_label(m.gate))
        .unwrap_or("NeedsOwnService");
    let decision = service_decision(dir, id);
    set_notice(
        dir,
        format!(
            "حُفظت التهيئة. البوابة الآن {gate}؛ التفعيل {} والموافقة {} كما هما — التهيئة وحدها لا تفعّل ولا توافق.",
            if decision.enabled { "مفعّل" } else { "مطفأ" },
            if decision.consent {
                "ممنوحة"
            } else {
                "غير ممنوحة"
            },
        ),
    );
    format!(
        "SERVICES_CONFIG service={} action={action} gate={gate} enabled={} consent={}",
        id.key(),
        u8::from(decision.enabled),
        u8::from(decision.consent),
    )
}

/// نطاق إعدادات الخدمة كما استعمال الأصل (SPEC
/// بند 32: الوظائف والإعدادات مثل Brave أولًا،
/// والواجهة بهويتنا قريبة لا نسخ حرفي): ما هو
/// قابل للضبط هنا فعلًا الآن، وما يبقى خلف بوابة
/// خدمتنا/المضيف صراحة بلا إعداد وهمي.
pub(crate) fn service_settings_note(id: onyx_rust_services::ServiceId) -> &'static str {
    use onyx_rust_services::ServiceId;
    match id {
        ServiceId::Sync => "المزامنة ملغاة بقرار عبد الله (محلي فقط): لا سلسلة ولا أنواع ولا خادم ولا تصدير مزامنة؛ التسجيل والسجل محليان على جهازك فقط.",
        ServiceId::Translate => "إعدادات الترجمة: اللغة الهدف، الترجمة التلقائية، لغات لا تُترجم — المسرد المحلي وضبط خدمتك يعملان الآن، والمحرك الكامل خلف وجهتنا.",
        ServiceId::Leo => "المساعد أولوية منخفضة: واجهة وإعدادات فقط بلا ادعاء خدمة — لا خدمة مساعد ONYX ولا بوابة نماذج عندنا ولا وعد بها؛ نموذجك الخاص والتلخيص المحلي المحدود فقط، وإعدادات الأصل المدروسة محفوظة.",
        ServiceId::News => "الأخبار ملغاة بقرار عبد الله (محلي فقط): لا مصادر ولا قنوات ولا خلاصة ولا جلب RSS.",
        ServiceId::Search => "إعدادات البحث: المحرك المختار فقط، بلا اقتراحات بحث؛ البحث بعد Enter، وقبلها صفر طلبات، والسجل محلي.",
        ServiceId::Account => "إعدادات الحساب: تسجيل الدخول والبريد والدفع — حساب محلي مختبر، والتهيئة تحتاج إنتروبيا مضيف والبريد/الدفع قرار تشغيل.",
        ServiceId::Talk => "إعدادات المكالمات: الغرف والكاميرا والميكروفون — غرف وإشارات محلية، وSFU/TURN قرار تشغيل.",
        ServiceId::Updates => "إعدادات التحديثات: الفحص والتراجع والمكونات — بيان موقع وتثبيت ذري محليان، والاستضافة قرار تشغيل.",
        ServiceId::P3a => "إعدادات جمع البيانات: مفتاحا P3A ونبض الاستعمال مفعّلان افتراضيًا كما الأصل، والأسئلة معلنة — ولا إرسال بلا وجهة مقابلنا، فالمجمّع غير منشور.",
        ServiceId::WebDiscovery => "إعدادات اكتشاف الويب: المساهمة ومعاينتها الحرفية — معاينة محلية الآن، والغرض والمجمّع قرار عبد الله.",
        ServiceId::Psst => "إعدادات ضبط خصوصية المواقع: مراجعة الاقتراحات وقبولها — قواعد موقعة محليًا بموافقتك، ومفتاح المكونات عند المضيف.",
        ServiceId::EmailAliases => "إعدادات الأسماء المستعارة: إنشاء وحذف وتوجيه — توليد على نطاق مهيأ، والبريد الفعلي ونطاقه قرار تشغيل.",
        ServiceId::Tor => "إعدادات Tor: الجسور والأمان والهوية — خطة إطلاق محلية معزولة، وعميل Tor عند المضيف بعد.",
        ServiceId::Rewards => "إعدادات المكافآت: النقاط والمساهمة التلقائية — نقاط داخلية بلا قيمة معلنة، والتمويل قرار عبد الله.",
        ServiceId::Ads => "إعلانات ONYX بهويتنا: إعدادات/سلوك الأصل (إشعارات ومموّلة وسقف ساعة وتقسيم فرعي) بلا endpoint أو هوية Brave — استهداف محلي فقط، والمعلنون والتمويل قرار عبد الله.",
    }
}
