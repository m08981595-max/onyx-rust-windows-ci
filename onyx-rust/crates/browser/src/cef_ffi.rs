//! TEAM16-CEF-FFI: قرارات بحث/Talk/حساب للمضيف الحي
//! CEF من النماذج والبوابات الحالية نفسها
//! (`crates/services` + `service_fields` + قرارات
//! TF-10 في `stage7.txt`)، بلا منطق موازٍ في C++
//! وبلا نشر خدمة ولا سر ولا جهاز.
//!
//! العقد: حدث واحد ببروتوكول TSV كما
//! `onyx_host_surface_event` — `event` اسم ثابت
//! و`fields` حقول مفصولة بتاب، والخرج أسطر
//! `key\tvalue` فيها دائمًا `action` و`gate` و`reason`.
//! فشل مغلق: حدث مجهول/حقل فاسد/مجلد فارغ =
//! `action=blocked` بسبب صريح، ولا سقوط لأي وجهة
//! أو بروفايل آخر. الاستعلام لا يخرج إلا داخل
//! `remote_url` حين تجيز البوابات كلها الإرسال
//! (وجهة صالحة + تفعيل + موافقة + غير خاصة +
//! استعلام صارم)؛ على المضيف ألا يسجّله أبدًا.
//! إنشاء غرفة Talk وتسجيل/دخول الحساب لا يُدّعيان:
//! حتى باكتمال القرارات يرجعان `needs-own-service`
//! لأن نقل SFU/الهوية غير مركّب في المضيف بعد.

use std::path::Path;

use onyx_rust_services::account::AccountPageGate;
use onyx_rust_services::search::{SearchOutcome, SearchService};
use onyx_rust_services::shell_bridge::{
    decision_config_key, decision_from_config_values_for, ServiceDecision,
};
use onyx_rust_services::{Endpoint, Gate, ServiceConfig, ServiceId};

use crate::service_fields as fields;

fn gate_label(gate: Gate) -> &'static str {
    crate::integration::gate_label(gate)
}

/// تهيئة خدمة من بروفايل على القرص كما
/// `configure_services_for_dir` حرفيًا: قراران
/// صريحان منفصلان ووجهة تُرفض صراحة إن فسدت
/// (Brave/شكل) فتسقط لغير مهيأة مع بقاء القرار.
fn config_for_dir(dir: &Path, id: ServiceId) -> (ServiceConfig, ServiceDecision, bool) {
    let decision = decision_from_config_values_for(
        id,
        &fields::config_get(dir, &decision_config_key(id, false)),
        &fields::config_get(dir, &decision_config_key(id, true)),
    );
    let raw = crate::integration::service_endpoint_for_dir(dir, id);
    let endpoint = raw
        .as_deref()
        .and_then(|value| Endpoint::parse(value.trim()).ok());
    let endpoint_rejected = raw.is_some() && endpoint.is_none();
    (
        ServiceConfig {
            endpoint,
            enabled: decision.enabled,
            consent: decision.consent,
        },
        decision,
        endpoint_rejected,
    )
}

fn bool_field(value: Option<&str>) -> Option<bool> {
    match value {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    }
}

fn blocked(reason: &str) -> String {
    format!("action\tblocked\ngate\tDisabledByDecision\nreason\t{reason}\n")
}

fn base_lines(
    action: &str,
    gate: Gate,
    reason: &str,
    decision: ServiceDecision,
    endpoint_configured: bool,
    endpoint_rejected: bool,
) -> String {
    format!(
        "action\t{action}\ngate\t{}\nreason\t{reason}\nenabled\t{}\nconsent\t{}\nendpoint_configured\t{}\nendpoint_rejected\t{}\n",
        gate_label(gate),
        u8::from(decision.enabled),
        u8::from(decision.consent),
        u8::from(endpoint_configured),
        u8::from(endpoint_rejected),
    )
}

/// سبب حجب فعل خادمي بترتيب البوابات نفسه:
/// قرار، ثم وجهة، ثم موافقة، ثم غياب النقل المركّب.
fn server_block_reason(config: &ServiceConfig, id: ServiceId) -> &'static str {
    match config.gate(id) {
        Gate::DisabledByDecision => "disabled-by-decision",
        Gate::NotConfigured => "not-configured",
        Gate::NeedsConsent => "needs-consent",
        Gate::ReadyLocal | Gate::ReadyConfiguredUnverified => "needs-own-service",
    }
}

fn search_decide(dir: &Path, private: bool, query: &str) -> String {
    let (config, decision, endpoint_rejected) = config_for_dir(dir, ServiceId::Search);
    let gate = config.gate(ServiceId::Search);
    // لا اقتراحات بحث (SPEC بند 39): نموذج بحث بلا
    // حقول اقتراحات، ومفاتيح اقتراحات قديمة في
    // البروفايل لا تُقرأ ولا تفعّل شيئًا.
    let mut search = SearchService::new();
    search.config = config;
    // فهرس محلي من سجل/إشارات هذا المجلد وحده كما
    // صفحة البحث؛ الخاصة مجلدها منفصل فلا ترى العادية.
    for line in std::fs::read_to_string(dir.join("history.txt"))
        .unwrap_or_default()
        .lines()
    {
        let mut parts = line.splitn(3, '\t');
        let _ts = parts.next();
        if let (Some(url), title) = (parts.next(), parts.next().unwrap_or("")) {
            search.index_document(if title.is_empty() { url } else { title }, url, title);
        }
    }
    for line in std::fs::read_to_string(dir.join("bookmarks.txt"))
        .unwrap_or_default()
        .lines()
    {
        let mut parts = line.split('\t');
        if let (Some(title), Some(url)) = (parts.next(), parts.next()) {
            search.index_document(title, url, title);
        }
    }
    let (action, reason, extra) = match search.search(query, private) {
        SearchOutcome::Local(results) => (
            "local",
            if private {
                "private-local-only"
            } else {
                "local-index"
            },
            format!("results\t{}\n", results.len()),
        ),
        SearchOutcome::RemoteRequest { url } => (
            "remote",
            "endpoint-enabled-consent",
            // الرابط وحده يحمل الاستعلام؛ المضيف
            // يتنقّل به ولا يسجّله (عقد رأس الملف).
            format!("remote_url\t{url}\n"),
        ),
        SearchOutcome::Gated(gated) => (
            "gated",
            match gated {
                Gate::DisabledByDecision => "disabled-by-decision",
                Gate::NotConfigured => "not-configured",
                Gate::NeedsConsent => "needs-consent",
                Gate::ReadyLocal | Gate::ReadyConfiguredUnverified => "no-local-results",
            },
            "results\t0\n".to_string(),
        ),
        SearchOutcome::StrictQueryRejected => (
            "blocked",
            "strict-query-rejected",
            "results\t0\n".to_string(),
        ),
    };
    format!(
        "{}{extra}private\t{}\n",
        base_lines(
            action,
            gate,
            reason,
            decision,
            search.config.endpoint.is_some(),
            endpoint_rejected,
        ),
        u8::from(private),
    )
}

fn talk_decide(dir: &Path, private: bool, tor: bool, intent: &str) -> String {
    if !matches!(intent, "surface" | "create" | "join") {
        return blocked("unknown-intent");
    }
    let (config, decision, endpoint_rejected) = config_for_dir(dir, ServiceId::Talk);
    let gate = config.gate(ServiceId::Talk);
    let talk = fields::talk_from_dir(dir);
    let visible = !private && talk.surface_visible_for_profile(true);
    let (action, reason) = if intent == "surface" {
        if visible {
            ("surface-visible", "widget-pref-and-no-policy")
        } else if private {
            ("surface-hidden", "private")
        } else if talk.disabled_by_policy {
            ("surface-hidden", "disabled-by-policy")
        } else {
            ("surface-hidden", "widget-pref-off")
        }
    } else if private {
        ("blocked", "private")
    } else if tor || !onyx_rust_services::talk::TalkService::supported(tor) {
        ("blocked", "tor-unsupported")
    } else if talk.disabled_by_policy {
        ("blocked", "disabled-by-policy")
    } else {
        // لا غرفة مدّعاة بلا نقل SFU/TURN مركّب،
        // ولو اكتملت الوجهة والتفعيل والموافقة.
        ("blocked", server_block_reason(&config, ServiceId::Talk))
    };
    format!(
        "{}visible\t{}\ndisabled_by_policy\t{}\nshow_on_new_tab_page\t{}\nprivate\t{}\ntor\t{}\n",
        base_lines(
            action,
            gate,
            reason,
            decision,
            config.endpoint.is_some(),
            endpoint_rejected,
        ),
        u8::from(visible),
        u8::from(talk.disabled_by_policy),
        u8::from(talk.show_on_new_tab_page),
        u8::from(private),
        u8::from(tor),
    )
}

fn account_decide(dir: &Path, private: bool, auto_toplevel: bool, intent: &str) -> String {
    if !matches!(intent, "page" | "sign-in" | "register") {
        return blocked("unknown-intent");
    }
    let (config, decision, endpoint_rejected) = config_for_dir(dir, ServiceId::Account);
    let gate = config.gate(ServiceId::Account);
    let account = fields::account_gate_from_dir(dir);
    // بوابة تنقّل صفحة الحساب من النموذج نفسه
    // (مرآة navigation throttle في الأصل).
    let page_gate = account.account_page_gate("onyx", "account", auto_toplevel);
    let page_gate_label = match page_gate {
        AccountPageGate::NoThrottle => "no-throttle",
        AccountPageGate::Proceed => "proceed",
        AccountPageGate::CancelInvalidUrl => "cancel-invalid-url",
    };
    let (action, reason) = if page_gate == AccountPageGate::CancelInvalidUrl {
        ("blocked", "cancel-invalid-url")
    } else if intent == "page" {
        // الصفحة نفسها تُعرض ببواباتها صراحة؛
        // الخاصة بلا حالة محفوظة (بطاقة الصفحة).
        (
            "page",
            if account.is_enabled_for_profile() {
                "feature-enabled-for-profile"
            } else {
                "feature-disabled"
            },
        )
    } else if private {
        ("blocked", "private")
    } else if !account.is_enabled() {
        ("blocked", "feature-disabled")
    } else if !account.is_enabled_for_profile() {
        ("blocked", "feature-disabled-for-profile")
    } else {
        // لا تسجيل/دخول مدّعى بلا نقل هوية مركّب،
        // ولو اكتملت الوجهة والتفعيل والموافقة.
        ("blocked", server_block_reason(&config, ServiceId::Account))
    };
    format!(
        "{}page_gate\t{page_gate_label}\nfeature_enabled\t{}\nenabled_for_profile\t{}\nprivate\t{}\nauto_toplevel\t{}\n",
        base_lines(
            action,
            gate,
            reason,
            decision,
            config.endpoint.is_some(),
            endpoint_rejected,
        ),
        u8::from(account.is_enabled()),
        u8::from(account.is_enabled_for_profile()),
        u8::from(private),
        u8::from(auto_toplevel),
    )
}

/// مدخل الحدث الواحد الذي يستدعيه FFI المضيف.
/// الحقول:
/// - `search-decide`: `dir \t private \t query…`
///   (الاستعلام آخر حقل وقد يحوي تابات).
/// - `talk-decide`: `dir \t private \t tor \t intent`
/// - `account-decide`: `dir \t private \t auto \t intent`
pub fn cef_service_event(event: &str, fields_tsv: &str) -> String {
    let mut parts = fields_tsv.splitn(4, '\t');
    let dir = parts.next().unwrap_or("");
    if dir.trim().is_empty() {
        return blocked("no-dir");
    }
    let dir = Path::new(dir);
    match event {
        "search-decide" => {
            let Some(private) = bool_field(parts.next()) else {
                return blocked("malformed-fields");
            };
            // الاستعلام بقية النص حرفيًا بعد حقلين.
            let query = fields_tsv.splitn(3, '\t').nth(2).unwrap_or("");
            search_decide(dir, private, query)
        }
        "talk-decide" => {
            let (Some(private), Some(tor), Some(intent)) = (
                bool_field(parts.next()),
                bool_field(parts.next()),
                parts.next(),
            ) else {
                return blocked("malformed-fields");
            };
            talk_decide(dir, private, tor, intent)
        }
        "account-decide" => {
            let (Some(private), Some(auto_toplevel), Some(intent)) = (
                bool_field(parts.next()),
                bool_field(parts.next()),
                parts.next(),
            ) else {
                return blocked("malformed-fields");
            };
            account_decide(dir, private, auto_toplevel, intent)
        }
        _ => blocked("unknown-event"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("onyx-cef-ffi-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn kv(out: &str, key: &str) -> String {
        out.lines()
            .filter_map(|line| line.split_once('\t'))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_string())
            .unwrap_or_default()
    }

    #[test]
    fn team16_unknown_and_malformed_fail_closed() {
        assert_eq!(kv(&cef_service_event("nope", "/tmp"), "action"), "blocked");
        assert_eq!(
            kv(&cef_service_event("search-decide", "\t0\tq"), "reason"),
            "no-dir"
        );
        assert_eq!(
            kv(
                &cef_service_event("talk-decide", "/tmp\tx\t0\tcreate"),
                "reason"
            ),
            "malformed-fields"
        );
        assert_eq!(
            kv(
                &cef_service_event("account-decide", "/tmp\t0\t1\tdelete"),
                "reason"
            ),
            "unknown-intent"
        );
    }

    #[test]
    fn team16_search_local_gated_remote_and_private() {
        let dir = tmpdir("search");
        let d = dir.to_str().unwrap();
        std::fs::write(
            dir.join("history.txt"),
            "1\thttps://example.com/onyx\tONYX browser\n",
        )
        .unwrap();
        // افتراضيًا: محلي من السجل، لا إرسال.
        let out = cef_service_event("search-decide", &format!("{d}\t0\tbrowser"));
        assert_eq!(kv(&out, "action"), "local", "{out}");
        assert_eq!(kv(&out, "results"), "1");
        assert!(!out.contains("remote_url"));
        // بلا نتيجة محلية وبلا قرار: بوابة صريحة.
        let out = cef_service_event("search-decide", &format!("{d}\t0\tzzzqqq"));
        assert_eq!(kv(&out, "action"), "gated", "{out}");
        assert_eq!(kv(&out, "reason"), "disabled-by-decision");
        // وجهة محلية + تفعيل بلا موافقة: لا إرسال.
        fields::config_set(&dir, "service_search_endpoint", "http://127.0.0.1:8443");
        fields::config_set(&dir, "service_search_enabled", "1");
        let out = cef_service_event("search-decide", &format!("{d}\t0\thello world"));
        assert_ne!(kv(&out, "action"), "remote", "{out}");
        assert_eq!(kv(&out, "gate"), "NeedsOwnService");
        // موافقة صريحة فوقهما: طلب لخدمتنا وحدها.
        fields::config_set(&dir, "service_search_consent", "1");
        let out = cef_service_event("search-decide", &format!("{d}\t0\thello world"));
        assert_eq!(kv(&out, "action"), "remote", "{out}");
        assert_eq!(
            kv(&out, "remote_url"),
            "http://127.0.0.1:8443/search?q=hello+world"
        );
        // خاصة: محلي فقط ولو اكتملت البوابات.
        let out = cef_service_event("search-decide", &format!("{d}\t1\tbrowser"));
        assert_eq!(kv(&out, "action"), "local", "{out}");
        assert!(!out.contains("remote_url"));
        // استعلام حساس لا يُرسل تلقائيًا أبدًا.
        let out = cef_service_event("search-decide", &format!("{d}\t0\tuser@example.com"));
        assert_eq!(kv(&out, "action"), "blocked", "{out}");
        assert_eq!(kv(&out, "reason"), "strict-query-rejected");
        // وجهة Brave مزروعة تُرفض صراحة ولا تُستعمل.
        fields::config_set(&dir, "service_search_endpoint", "https://search.brave.com");
        let out = cef_service_event("search-decide", &format!("{d}\t0\thello world"));
        assert_ne!(kv(&out, "action"), "remote", "{out}");
        assert_eq!(kv(&out, "endpoint_rejected"), "1");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_search_suggestions_gate_or_legacy_keys() {
        // SPEC بند 39: مفاتيح اقتراحات قديمة مزروعة لا
        // تفعّل شيئًا، وخرج بوابة البحث بلا حقل
        // اقتراحات أصلًا، ولا remote_url قبل قرار بحث
        // صريح بعد Enter.
        let dir = tmpdir("no-suggest");
        let d = dir.to_str().unwrap();
        fields::config_set(&dir, "search.suggest_enabled", "1");
        fields::config_set(&dir, "brave.enable_search_suggestions_by_default", "1");
        let out = cef_service_event("search-decide", &format!("{d}\t0\trust"));
        assert!(!out.contains("suggest"), "{out}");
        assert!(!out.contains("remote_url"), "{out}");
        assert_eq!(kv(&out, "action"), "gated", "{out}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team16_talk_surface_policy_tor_and_consent() {
        let dir = tmpdir("talk");
        let d = dir.to_str().unwrap();
        let out = cef_service_event("talk-decide", &format!("{d}\t0\t0\tsurface"));
        assert_eq!(kv(&out, "action"), "surface-visible", "{out}");
        // إنشاء بلا قرار: فشل مغلق بسببه.
        let out = cef_service_event("talk-decide", &format!("{d}\t0\t0\tcreate"));
        assert_eq!(kv(&out, "action"), "blocked");
        assert_eq!(kv(&out, "reason"), "disabled-by-decision");
        // سياسة مدارة تعطل السطح والإنشاء معًا.
        fields::config_set(&dir, fields::TALK_DISABLED_BY_POLICY_KEY, "1");
        let out = cef_service_event("talk-decide", &format!("{d}\t0\t0\tsurface"));
        assert_eq!(kv(&out, "action"), "surface-hidden", "{out}");
        assert_eq!(kv(&out, "reason"), "disabled-by-policy");
        let out = cef_service_event("talk-decide", &format!("{d}\t0\t0\tcreate"));
        assert_eq!(kv(&out, "reason"), "disabled-by-policy");
        fields::config_set(&dir, fields::TALK_DISABLED_BY_POLICY_KEY, "0");
        // Tor وخاصة محجوبان قبل أي بوابة خدمة.
        let out = cef_service_event("talk-decide", &format!("{d}\t0\t1\tcreate"));
        assert_eq!(kv(&out, "reason"), "tor-unsupported");
        let out = cef_service_event("talk-decide", &format!("{d}\t1\t0\tcreate"));
        assert_eq!(kv(&out, "reason"), "private");
        // اكتمال وجهة/تفعيل/موافقة لا يخترع غرفة:
        // النقل غير مركّب فالفشل مغلق باسمه.
        fields::config_set(&dir, "service_talk_endpoint", "http://127.0.0.1:8443");
        fields::config_set(&dir, "service_talk_enabled", "1");
        let out = cef_service_event("talk-decide", &format!("{d}\t0\t0\tcreate"));
        assert_eq!(kv(&out, "reason"), "needs-consent", "{out}");
        fields::config_set(&dir, "service_talk_consent", "1");
        let out = cef_service_event("talk-decide", &format!("{d}\t0\t0\tcreate"));
        assert_eq!(kv(&out, "action"), "blocked", "{out}");
        assert_eq!(kv(&out, "reason"), "needs-own-service");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team16_account_page_gate_feature_and_consent() {
        let dir = tmpdir("account");
        let d = dir.to_str().unwrap();
        // ميزة مطفأة افتراضيًا: صفحة ببوابتها،
        // ودخول مرفوض FeatureDisabled بمعناه.
        let out = cef_service_event("account-decide", &format!("{d}\t0\t1\tpage"));
        assert_eq!(kv(&out, "action"), "page", "{out}");
        assert_eq!(kv(&out, "reason"), "feature-disabled");
        assert_eq!(kv(&out, "page_gate"), "no-throttle");
        let out = cef_service_event("account-decide", &format!("{d}\t0\t1\tsign-in"));
        assert_eq!(kv(&out, "action"), "blocked");
        assert_eq!(kv(&out, "reason"), "feature-disabled");
        // ميزة مفتوحة وتنقّل غير علوي تلقائي:
        // بوابة الأصل تلغي برابط غير صالح.
        fields::config_set(&dir, fields::ACCOUNT_FEATURE_KEY, "1");
        let out = cef_service_event("account-decide", &format!("{d}\t0\t0\tpage"));
        assert_eq!(kv(&out, "action"), "blocked", "{out}");
        assert_eq!(kv(&out, "reason"), "cancel-invalid-url");
        assert_eq!(kv(&out, "page_gate"), "cancel-invalid-url");
        let out = cef_service_event("account-decide", &format!("{d}\t0\t1\tpage"));
        assert_eq!(kv(&out, "action"), "page", "{out}");
        assert_eq!(kv(&out, "page_gate"), "proceed");
        // دخول بلا قرار خدمة ثم بلا موافقة ثم
        // مكتملًا: أسباب متدرجة ولا دخول مدّعى.
        let out = cef_service_event("account-decide", &format!("{d}\t0\t1\tsign-in"));
        assert_eq!(kv(&out, "reason"), "disabled-by-decision", "{out}");
        fields::config_set(&dir, "service_account_endpoint", "http://127.0.0.1:8443");
        fields::config_set(&dir, "service_account_enabled", "1");
        let out = cef_service_event("account-decide", &format!("{d}\t0\t1\tsign-in"));
        assert_eq!(kv(&out, "reason"), "needs-consent", "{out}");
        fields::config_set(&dir, "service_account_consent", "1");
        let out = cef_service_event("account-decide", &format!("{d}\t0\t1\tsign-in"));
        assert_eq!(kv(&out, "action"), "blocked", "{out}");
        assert_eq!(kv(&out, "reason"), "needs-own-service");
        // خاصة: لا دخول ولا حالة.
        let out = cef_service_event("account-decide", &format!("{d}\t1\t1\tsign-in"));
        assert_eq!(kv(&out, "reason"), "private");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
