use super::*;

/// زر قلب قيمة منطقية محفوظة بتأكيد صريح، والخاصة
/// عرض فقط (نمط بطاقات TEAM12).
pub(crate) fn bool_toggle_form(
    page: &str,
    action: &str,
    service: Option<&str>,
    extra_name: Option<&str>,
    extra_value: Option<&str>,
    current: bool,
    private: bool,
) -> String {
    if private {
        return "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string();
    }
    let service_input = service
        .map(|service| format!("<input type=hidden name=service value={service}>"))
        .unwrap_or_default();
    let extra_input = match (extra_name, extra_value) {
        (Some(name), Some(value)) => {
            format!("<input type=hidden name={name} value=\"{}\">", esc(value))
        }
        _ => String::new(),
    };
    format!(
        "<form method=get action=\"onyx://{page}\">\
         <input type=hidden name=action value={action}>{service_input}{extra_input}\
         <input type=hidden name=value value={}>\
         <input type=hidden name=confirm value=1>\
         <button>{}</button></form>",
        u8::from(!current),
        if current { "إطفاء" } else { "تشغيل" }
    )
}

/// بطاقة ترجمة TEAM15 الحية: ميزة التلقائي بوابتها
/// أولًا، واختيارا المستخدم محفوظان تحتها.
pub(crate) fn translate_settings_card(dir: &Path, private: bool) -> String {
    use crate::service_fields as fields;
    use onyx_rust_services::translate::LangPref;
    let translate = fields::translate_from_dir(dir);
    let target = {
        let target = config_get(dir, "translate_target");
        if target.is_empty() {
            "ar".to_string()
        } else {
            target
        }
    };
    let mut rows = String::new();
    for (code, label) in onyx_rust_services::translate::LANGUAGES {
        let pref = translate.pref(code);
        let pref_label = match pref {
            LangPref::Always => "دائمًا",
            LangPref::Never => "أبدًا",
            LangPref::Ask => "اسألني",
        };
        let controls = if private {
            "<span class=muted>الضبط من نافذة عادية لا خاصة</span>".to_string()
        } else {
            ["always", "never", "ask"]
                .iter()
                .map(|value| {
                    format!(
                        "<form method=get action=\"onyx://translate\">\
                         <input type=hidden name=action value=set-lang-pref>\
                         <input type=hidden name=lang value={code}>\
                         <input type=hidden name=pref value={value}>\
                         <input type=hidden name=confirm value=1>\
                         <button>{}</button></form>",
                        match *value {
                            "always" => "دائمًا",
                            "never" => "أبدًا",
                            _ => "اسألني",
                        }
                    )
                })
                .collect::<String>()
        };
        rows += &format!(
            "<tr><td>{} <code>{code}</code></td><td>{pref_label}</td>\
             <td>عرض الفقاعة: {} · تلقائي: {} · اختصار «دائمًا»: {}</td>\
             <td>{controls}</td></tr>",
            esc(label),
            if translate.should_offer(code, &target) {
                "نعم"
            } else {
                "لا"
            },
            if translate.should_auto(code, &target) {
                "نعم"
            } else {
                "لا"
            },
            if translate.should_show_always_translate_shortcut(true) {
                "يظهر"
            } else {
                "محجوب بالميزة"
            }
        );
    }
    format!(
        "<div class=card><h2>الترجمة التلقائية كما الأصل</h2>\
         <p>ميزة <code>BraveEnableAutoTranslate</code> {} (افتراضي الأصل: معطّلة؛ \
         التجاوز هنا سطح flags حتى يصل FeatureList المضيف). {}</p>\
         <p>اختيار الترجمة التلقائية العام: {}. {}</p>\
         <p class=muted>والميزة معطّلة لا ترجمة تلقائية ولو اخترت «دائمًا» \
         للغة؛ الاختيار محفوظ ويعمل عند تفعيلها كما \
         <code>ShouldAutoTranslate</code> حرفيًا. اللغة الهدف الحالية \
         <code>{}</code>.</p><table>{rows}</table></div>",
        if translate.features.enable_auto_translate {
            "مفعّلة"
        } else {
            "معطّلة"
        },
        bool_toggle_form(
            "services",
            "set-feature",
            Some("translate"),
            Some("feature"),
            Some(fields::AUTO_TRANSLATE_FEATURE_KEY),
            translate.features.enable_auto_translate,
            private,
        ),
        if translate.auto_translate {
            "مفعّل"
        } else {
            "مطفأ"
        },
        bool_toggle_form(
            "translate",
            "set-auto-translate",
            None,
            None,
            None,
            translate.auto_translate,
            private,
        ),
        esc(&target)
    )
}

/// بطاقة حساب TEAM15 الحية: بوابة الميزة/التابعة
/// وقاموس `brave.account.state` المحفوظ بملخص بلا
/// أي توكن، وانتقالا خروج/مسح تحقق محليان.
pub(crate) fn account_settings_card(dir: &Path, private: bool) -> String {
    use crate::service_fields as fields;
    use onyx_rust_account::brave_account_mojom::AccountState;
    let account = fields::account_gate_from_dir(dir);
    let gate = if account.is_enabled() {
        "الميزة مفتوحة؛ التسجيل/الدخول يحتاجان خدمة مقابلنا وإنتروبيا مضيف، فلا فعل خادمي مدّعى"
    } else {
        "التسجيل والدخول مرفوضان FeatureDisabled كما غياب الخدمة في الأصل"
    };
    let state_html = if private {
        "<p class=muted>حالة الحساب المحفوظة لا تُعرض ولا تُضبط من نافذة خاصة.</p>".to_string()
    } else {
        match AccountStatePrefs::load_and_migrate(dir) {
            Ok(prefs) => match prefs.try_get_account_state() {
                Ok(AccountState::LoggedOut(state)) => {
                    let verification = match &state.verification {
                        Some(verification) => format!(
                            "تحقق معلّق: نية {:?}، بريد موثق: {}",
                            verification.intent,
                            if verification.verified_email.is_empty() {
                                "لا بعد".to_string()
                            } else {
                                esc(&verification.verified_email)
                            }
                        ),
                        None => "لا تحقق معلّق".to_string(),
                    };
                    format!(
                        "<p>قاموس <code>brave.account.state</code>: \
                         <code>logged-out</code> ({}). {verification}.</p>",
                        if prefs.is_persisted() {
                            "محفوظ"
                        } else {
                            "افتراضي أول تشغيل، غير محفوظ بعد"
                        }
                    )
                }
                Ok(AccountState::LoggedIn(state)) => {
                    let verification = match &state.verification {
                        Some(verification) => format!(
                            "تحقق معلّق: نية {:?}، بريد موثق: {}",
                            verification.intent,
                            if verification.verified_email.is_empty() {
                                "لا بعد".to_string()
                            } else {
                                esc(&verification.verified_email)
                            }
                        ),
                        None => "لا تحقق معلّق".to_string(),
                    };
                    let services = prefs.cached_service_names();
                    format!(
                        "<p>قاموس <code>brave.account.state</code>: \
                         <code>logged-in</code> ببريد <code>{}</code>. \
                         {verification}. توكنات خدمة مخزنة لخدمات: {} \
                         (القيم مشفرة ولا تُعرض أبدًا).</p>",
                        esc(&state.email),
                        if services.is_empty() {
                            "لا شيء".to_string()
                        } else {
                            esc(&services.join(", "))
                        }
                    )
                }
                Err(error) => format!(
                    "<p class=warn>قاموس حالة الحساب المحفوظ مخترق الثوابت \
                     ({})؛ فشل مغلق بلا استبدال صامت ولا عرض توكن.</p>",
                    esc(&error.to_string())
                ),
            },
            Err(error) => format!(
                "<p class=warn>قاموس حالة الحساب لا يُقرأ بأمان ({}); \
                 فشل مغلق بلا كتابة فوقه.</p>",
                esc(&error.to_string())
            ),
        }
    };
    let transitions = if private {
        String::new()
    } else {
        "<form method=get action=\"onyx://services\">\
         <input type=hidden name=action value=account-sign-out>\
         <input type=hidden name=service value=account>\
         <input type=hidden name=confirm value=1>\
         <button>تسجيل خروج محلي (استبدال القاموس كله)</button></form>\
         <form method=get action=\"onyx://services\">\
         <input type=hidden name=action value=account-clear-verification>\
         <input type=hidden name=service value=account>\
         <input type=hidden name=confirm value=1>\
         <button>إلغاء التحقق المعلّق</button></form>"
            .to_string()
    };
    format!(
        "<div class=card><h2>بوابة الحساب وحالته كما الأصل</h2>\
         <p>ميزة <code>BraveAccount</code> {} (افتراضي الأصل: معطّلة). {}</p>\
         <p>ميزة تابعة <code>EmailAliases</code> {} (افتراضي الأصل: معطّلة). {}</p>\
         <p>إعداد <code>{}</code> {} (افتراضي التسجيل: مفعّل). {}</p>\
         <p>مفعّل للعملية: {} · مفعّل لهذا البروفايل: {}. {gate}.</p>\
         {state_html}{transitions}\
         <p class=muted>تجاوز الميزتين سطح flags حتى يصل FeatureList المضيف؛ \
         ضبطه لا يسجل حسابًا ولا يمنح موافقة ولا يضبط وجهة.</p></div>",
        if account.feature_enabled {
            "مفعّلة"
        } else {
            "معطّلة"
        },
        bool_toggle_form(
            "services",
            "set-feature",
            Some("account"),
            Some("feature"),
            Some(fields::ACCOUNT_FEATURE_KEY),
            account.feature_enabled,
            private,
        ),
        if account.email_aliases_feature_enabled {
            "مفعّلة"
        } else {
            "معطّلة"
        },
        bool_toggle_form(
            "services",
            "set-feature",
            Some("account"),
            Some("feature"),
            Some(fields::EMAIL_ALIASES_FEATURE_KEY),
            account.email_aliases_feature_enabled,
            private,
        ),
        fields::EMAIL_ALIASES_ENABLED_KEY,
        if account.email_aliases_enabled_pref {
            "مفعّل"
        } else {
            "مطفأ"
        },
        bool_toggle_form(
            "services",
            "set-email-aliases-enabled",
            Some("account"),
            None,
            None,
            account.email_aliases_enabled_pref,
            private,
        ),
        if account.is_enabled() {
            "نعم"
        } else {
            "لا"
        },
        if account.is_enabled_for_profile() {
            "نعم"
        } else {
            "لا"
        }
    )
}

/// بطاقة Talk TEAM15 الحية: إظهار NTP وسياسة
/// التعطيل بقرار الخدمة، وزر إنشاء محجوب بسببه.
pub(crate) fn talk_settings_card(dir: &Path, private: bool) -> String {
    use crate::service_fields as fields;
    let talk = fields::talk_from_dir(dir);
    let visible = talk.surface_visible_for_profile(true);
    format!(
        "<div class=card><h2>مكالمات Talk وودجت التبويب الجديد</h2>\
         <p><code>{}</code>: {} (افتراضي التسجيل: مفعّل). {}</p>\
         <p><code>{}</code>: {} (افتراضي التسجيل: مطفأ؛ سياسة مدارة \
         تُقرأ من البروفايل ولا تُضبط من هذه الصفحة).</p>\
         <p>ودجت Talk على صفحة التبويب الجديد: {}. \
         إنشاء غرفة: {}.</p>\
         <p><a href=\"onyx://newtab\">صفحة التبويب الجديد</a></p></div>",
        fields::TALK_SHOW_ON_NEW_TAB_KEY,
        if talk.show_on_new_tab_page {
            "مفعّل"
        } else {
            "مطفأ"
        },
        bool_toggle_form(
            "services",
            "set-talk-show",
            Some("talk"),
            None,
            None,
            talk.show_on_new_tab_page,
            private,
        ),
        fields::TALK_DISABLED_BY_POLICY_KEY,
        if talk.disabled_by_policy {
            "مفعّل — المداخل معطلة بالسياسة"
        } else {
            "مطفأ"
        },
        if visible { "ظاهر" } else { "مخفي" },
        if talk.disabled_by_policy {
            "مرفوض DisabledByPolicy بالسياسة المحفوظة"
        } else {
            "يحتاج خدمة مقابلنا (SFU/TURN) وإنتروبيا مضيف، فلا غرفة مدّعاة"
        }
    )
}

/// TEAM16: صفحة Talk المخصصة (`onyx://talk`):
/// نموذج الخدمة وبطاقة إعداداتها وقرارا التفعيل/
/// الموافقة، وزر إنشاء غرفة يمر بقرار `cef_ffi`
/// نفسه فيُحجب بسببه الصريح حتى يقوم نقل مقابلنا.
pub(crate) fn talk_page(dir: &Path, private: bool) -> String {
    let create = if private {
        "<p class=muted>إنشاء غرفة من نافذة عادية لا خاصة.</p>".to_string()
    } else {
        "<form method=get action=\"onyx://talk\">\
         <input type=hidden name=action value=create-room>\
         <input type=hidden name=confirm value=1>\
         <button>بدء مكالمة</button></form>\
         <p class=muted>البدء يمر ببوابات السياسة والتفعيل والموافقة \
         والوجهة؛ بلا نقل SFU/TURN مركّب يُحجب بسببه ولا تُخترع غرفة.</p>"
            .to_string()
    };
    shell(
        dir,
        "مكالمات ONYX Talk",
        private,
        &format!(
            "{}{}<div class=card>{create}</div>",
            dedicated_service_card(dir, onyx_rust_services::ServiceId::Talk, private),
            talk_settings_card(dir, private),
        ),
    )
}

/// TEAM16: صفحة الحساب المخصصة (`onyx://account`):
/// نموذج الخدمة وبوابة الميزة/الحالة وقرارا
/// التفعيل/الموافقة، وزر دخول يمر بقرار `cef_ffi`
/// نفسه فيُحجب بسببه الصريح حتى يقوم نقل هويتنا.
/// لا حقل كلمة سر هنا: لا فعل سر بلا خدمة قائمة.
pub(crate) fn account_page(dir: &Path, private: bool) -> String {
    let sign_in = if private {
        "<p class=muted>تسجيل الدخول من نافذة عادية لا خاصة، وحالة الحساب لا تُعرض هنا.</p>"
            .to_string()
    } else {
        "<form method=get action=\"onyx://account\">\
         <input type=hidden name=action value=sign-in>\
         <input type=hidden name=confirm value=1>\
         <button>تسجيل الدخول</button></form>\
         <p class=muted>الدخول يمر ببوابة الميزة وقراري التفعيل والموافقة \
         والوجهة؛ بلا نقل هوية مركّب يُحجب بسببه ولا يُطلب سر.</p>"
            .to_string()
    };
    shell(
        dir,
        "حساب ONYX",
        private,
        &format!(
            "{}{}<div class=card>{sign_in}</div>",
            dedicated_service_card(dir, onyx_rust_services::ServiceId::Account, private),
            account_settings_card(dir, private),
        ),
    )
}

/// صفحة تبويب جديد shell الحية: HTML صفحة البداية
/// وودجت Talk فيها بقرار بروفايل هذا المجلد؛
/// الخاصة بلا ودجت Talk.
pub(crate) fn newtab_page(dir: &Path, private: bool) -> String {
    // FIX-A: بحث NTP للمحرك المختار في بروفايل هذا
    // المجلد مباشرة؛ خاصة بلا بروفايل تبقى على
    // onyx://search الذي يحوّله المضيف لمحرك البروفايل
    // العادي المختار — لا Leo/صفحة مؤقتة أبدًا.
    let chosen = read_file(dir, "profile.txt")
        .lines()
        .find_map(|l| l.strip_prefix("search_engine="))
        .unwrap_or("")
        .trim()
        .to_string();
    let (search_action, search_engine_name) = match chosen.as_str() {
        "duckduckgo" => ("https://duckduckgo.com/", "DuckDuckGo"),
        "google" => ("https://www.google.com/search", "Google"),
        "bing" => ("https://www.bing.com/search", "Bing"),
        _ => ("", ""),
    };
    let view = crate::start_page::NtpView {
        widgets: crate::start_page::NtpWidgets {
            talk: !private && crate::service_fields::talk_widget_visible_for_dir(dir),
            ..Default::default()
        },
        search_action,
        search_engine_name,
        ..Default::default()
    };
    crate::start_page::render_start_page_html_with(&crate::start_page::NTP_SHORTCUTS, &view)
}
