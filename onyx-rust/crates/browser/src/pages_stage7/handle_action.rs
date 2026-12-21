use super::*;

/// تنفيذ فعل من query رابط؛ يعيد سطر سجل آمنًا (بلا
/// أسرار أبدًا). أفعال الأسرار وأي بارامتر سر مرفوضة
/// هنا رفضًا مغلقًا حتى لو كتب المستخدم الرابط يدويًا
/// في شريط العنوان: السر في query يدخل السجل والجلسة.
pub fn handle_action(page: &str, dir: &Path, query: &str) -> String {
    handle_action_channel(page, dir, query, false)
}

/// تنفيذ فعل من جسم POST (`application/x-www-form-
/// urlencoded` كما يرسله نموذج `method=post`): القناة
/// الوحيدة لأفعال الأسرار. على المضيف/FFI قراءة جسم
/// الطلب وتمريره هنا دون تسجيله، وحذف أي زوج
/// `private` من الجسم ثم إلحاق `private=1` من عنده إن
/// كانت النافذة خاصة (لا من النموذج)، وإهمال query
/// الرابط تمامًا، وعدم استدعاء `fetch_spec` بجسم أو
/// query فعل سر (لا جلب بعد ضبط/مزامنة). العقد الدقيق
/// (توقيع FFI المقترح وحد الجسم ورفض الصفحات) في
/// `docs/TEAM6-FIX-S67-AR.md`.
pub fn handle_action_body(page: &str, dir: &Path, body: &str) -> String {
    handle_action_channel(page, dir, body, true)
}

pub(crate) fn handle_action_channel(
    page: &str,
    dir: &Path,
    query: &str,
    secret_channel: bool,
) -> String {
    let p = parse_query(query);
    let action = p.get("action").map(String::as_str).unwrap_or("");
    if !secret_channel && (is_secret_action(page, action) || has_secret_param(query)) {
        set_notice(
            dir,
            "رفض: أفعال الأسرار لا تعمل من رابط؛ استعمل نموذج الصفحة.",
        );
        return "SECRET_ACTION_REQUIRES_POST".into();
    }
    if has_ambiguous_duplicate(query) {
        set_notice(dir, "رفض: بارامترات مكررة ملتبسة في طلب الفعل.");
        return "STAGE7_AMBIGUOUS_PARAMS_REJECTED".into();
    }
    let private = query_is_private(query);
    // بند 40: أخبار/مزامنة ملغاتان. كل أفعالهما مرفوضة
    // بلا كتابة/جلب، عدا حذف إعدادات Sync المحلية
    // القديمة تنظيفًا (delete-local أدناه).
    if (page == "news" && !action.is_empty())
        || (page == "sync" && !action.is_empty() && action != "delete-local")
    {
        set_notice(
            dir,
            "ملغاة بقرار عبد الله — محلي فقط؛ لم يتغير شيء ولم يُجلب شيء.",
        );
        return format!("LOCAL_ONLY_CANCELLED page={page} action={action}");
    }
    match (page, action) {
        // TEAM9: حسم أسطح المضيف من صفحتها الحية.
        (
            "host-surfaces",
            "drm-accept" | "drm-decline" | "drm-decline-never" | "ack-threat" | "wallet-approve"
            | "wallet-reject" | "wallet-request" | "ack-extension" | "blocklist-check",
        ) => {
            use crate::host_surfaces::DrmPromptAnswer;
            let id: u64 = p.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            let result = crate::integration::with_global_integration(|integration| match action {
                "drm-accept" | "drm-decline" | "drm-decline-never" => {
                    let answer = match action {
                        "drm-accept" => DrmPromptAnswer::Accept,
                        "drm-decline-never" => DrmPromptAnswer::DeclineDontAskAgain,
                        _ => DrmPromptAnswer::Decline,
                    };
                    match integration.host_resolve_drm(dir, id, answer) {
                        Some((origin, gate, applied)) => format!(
                            "HOST_DRM_RESOLVED origin={origin} gate={} pref_writes={applied}",
                            crate::integration::host_gate_label(gate)
                        ),
                        None => "HOST_DRM_UNKNOWN_PROMPT".to_string(),
                    }
                }
                "ack-threat" => format!("HOST_THREAT_ACK ok={}", integration.host_ack_threat(id)),
                "wallet-approve" | "wallet-reject" => {
                    match integration.host_resolve_wallet(id, action == "wallet-approve") {
                        Some((origin, approved)) => {
                            format!("HOST_WALLET_RESOLVED origin={origin} approved={approved}")
                        }
                        None => "HOST_WALLET_UNKNOWN_REQUEST".to_string(),
                    }
                }
                "wallet-request" => {
                    let origin = p.get("origin").cloned().unwrap_or_default();
                    let accounts: Vec<String> = p
                        .get("accounts")
                        .cloned()
                        .unwrap_or_default()
                        .split(',')
                        .map(|a| a.trim().to_string())
                        .collect();
                    let o = integration.host_wallet_request(origin.trim(), &accounts);
                    format!(
                        "HOST_WALLET_REQUEST accepted={} gate={}",
                        o.accepted,
                        crate::integration::host_gate_label(o.gate)
                    )
                }
                "ack-extension" => {
                    let ext = p.get("id").cloned().unwrap_or_default();
                    format!(
                        "HOST_EXTENSION_ACK ok={}",
                        integration.host_ack_extension_notice(&ext)
                    )
                }
                "blocklist-check" => {
                    let o = integration.host_extension_blocklist(dir, "stable");
                    format!(
                        "HOST_BLOCKLIST sweep_ran={} disabled={} gate={}",
                        o.sweep_ran,
                        o.disabled_ids.len(),
                        crate::integration::host_gate_label(o.gate)
                    )
                }
                _ => "HOST_UNKNOWN_ACTION".to_string(),
            });
            set_notice(dir, result.clone());
            result
        }
        // TF-10: قرارات خدمات صريحة من صفحة الخدمات.
        ("services", "enable" | "disable" | "consent" | "revoke-consent") => {
            services_decision_action(dir, &p, private, action)
        }
        // TEAM16: محاولة إنشاء غرفة/دخول من الصفحة
        // المخصصة تمر بقرار cef_ffi نفسه الذي يستدعيه
        // المضيف؛ تأكيد صريح وخاصة محظورة، والحجب
        // بسببه الصريح في الإشعار وسطر السجل معًا.
        ("talk", "create-room") | ("account", "sign-in") => {
            if private {
                set_notice(dir, "هذا الفعل من نافذة عادية لا خاصة.");
                return "TEAM16_PRIVATE_BLOCKED".into();
            }
            if p.get("confirm").map(String::as_str) != Some("1") {
                set_notice(dir, "الفعل يحتاج تأكيدك الصريح من زر الصفحة.");
                return "TEAM16_NEEDS_CONFIRM".into();
            }
            let (event, fields) = if page == "talk" {
                ("talk-decide", format!("{}\t0\t0\tcreate", dir.display()))
            } else {
                (
                    "account-decide",
                    format!("{}\t0\t1\tsign-in", dir.display()),
                )
            };
            let out = crate::cef_ffi::cef_service_event(event, &fields);
            let reason = out
                .lines()
                .find_map(|line| line.strip_prefix("reason\t"))
                .unwrap_or("blocked");
            set_notice(
                dir,
                format!("محجوب ببوابة صريحة ({reason})؛ لم يُرسل شيء ولم تُخترع خدمة."),
            );
            format!("TEAM16_{} blocked reason={reason}", page.to_uppercase())
        }
        // TEAM12: قلب إعداد مساعد واحد من صفحته الحية.
        ("leo", "set-setting") => bool_setting_action(page, dir, &p, private),
        // TEAM12-LEO-ADS: ضبط إعداد Ads من صفحة تفصيله.
        ("services", "set-ads-setting") => ads_setting_action(dir, &p, private),
        // TEAM15: حقول/بوابات TEAM14 من صفحاتها الحية.
        ("translate", "set-auto-translate" | "set-lang-pref")
        | (
            "services",
            "set-feature"
            | "set-email-aliases-enabled"
            | "set-talk-show"
            | "account-sign-out"
            | "account-clear-verification",
        ) => team15_field_action(page, dir, &p, private, action),
        // TEAM10: تهيئة وجهات الخمس عشرة وعائقا
        // الأخبار/المساعد المحليان من صفحة التفصيل.
        (
            "services",
            "set-endpoint"
            | "clear-endpoint"
            | "local-opt-in"
            | "local-opt-out"
            | "accept-agreement"
            | "revoke-agreement"
            | "set-sync-type"
            | "set-sync-everything"
            | "set-stats-ping"
            | "ack-p3a-notice"
            | "delete-p3a-local",
        ) => services_config_action(dir, &p, private, action),
        ("reader", "set-prefs") => {
            if let Some(v) = p.get("font") {
                config_set(dir, READER_PREF_FONT_SIZE, v);
            }
            if let Some(v) = p.get("width") {
                config_set(dir, READER_PREF_COLUMN_WIDTH, v);
            }
            if let Some(v) = p.get("theme") {
                config_set(dir, READER_PREF_THEME, v);
            }
            set_notice(dir, "حُفظت تفضيلات القراءة.");
            "READER_PREFS_SAVED".into()
        }
        ("translate", "save-config") => {
            let endpoint = p.get("endpoint").cloned().unwrap_or_default();
            if !endpoint.is_empty() && !validate_service_endpoint(&endpoint) {
                set_notice(dir, "رابط خدمة غير صالح: https فقط (أو http لخدمة محلية على جهازك)، بلا بيانات مستخدم في الرابط.");
                return "TRANSLATE_CONFIG_REJECTED".into();
            }
            if let Some(t) = p.get("target") {
                let t = t.trim();
                let valid =
                    (2..=3).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphabetic());
                if !valid {
                    set_notice(
                        dir,
                        "لغة هدف غير صالحة: رمز لغة من حرفين أو ثلاثة (ar/en/fr…).",
                    );
                    return "TRANSLATE_CONFIG_REJECTED".into();
                }
            }
            config_set(dir, "translate_endpoint", endpoint.trim());
            // TEAM10: مرآة أصل وجهة الجلب في مفتاح وجهة
            // الخدمة حتى تتفق صفحة الخدمات مع هذه
            // الصفحة؛ مسح الجلب يمسح المرآة.
            config_set(
                dir,
                &onyx_rust_services::shell_bridge::endpoint_config_key(
                    onyx_rust_services::ServiceId::Translate,
                ),
                &crate::integration::endpoint_origin(endpoint.trim()).unwrap_or_default(),
            );
            if let Some(t) = p.get("target") {
                config_set(dir, "translate_target", t.trim());
            }
            if let Some(k) = p.get("key") {
                if !k.is_empty() {
                    key_set(dir, "translate_key", k);
                }
            }
            set_notice(dir, "حُفظ ضبط خدمة الترجمة (المفتاح لا يُعرض).");
            "TRANSLATE_CONFIG_SAVED".into()
        }
        ("translate", "clear-key") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "TRANSLATE_CLEAR_KEY_NEEDS_CONFIRM".into();
            }
            key_set(dir, "translate_key", "");
            set_notice(dir, "حُذف مفتاح خدمة الترجمة.");
            "TRANSLATE_KEY_CLEARED".into()
        }
        ("translate", "glossary") => {
            // مسرد محلي فعل جديد صريح: مهمة خدمة جارية
            // تُلغى حتى لا تكتب نتيجتها فوق المسرد لاحقًا.
            clear_translate_job(dir);
            let text = p.get("text").cloned().unwrap_or_default();
            let target = {
                let t = config_get(dir, "translate_target");
                if t.is_empty() {
                    "ar".into()
                } else {
                    t
                }
            };
            let text = effective_translate_text(dir, &text);
            let (out, matched, total) = glossary_translate(&text, &target);
            write_file(
                dir,
                "translate-result.txt",
                &format!("{out}\n\n[مسرد محلي محدود: طابَق {matched} من {total} كلمة؛ الباقي كما هو. ليست ترجمة آلية.]"),
            );
            set_notice(dir, format!("مسرد محلي: طابَق {matched} من {total} كلمة."));
            format!("TRANSLATE_GLOSSARY matched={matched} total={total}")
        }
        ("translate", "service") => {
            let text = p.get("text").cloned().unwrap_or_default();
            if text.trim().is_empty() {
                set_notice(dir, "لا نص للترجمة.");
                return "TRANSLATE_SERVICE_EMPTY".into();
            }
            let endpoint = config_get(dir, "translate_endpoint");
            if !validate_service_endpoint(&endpoint) {
                set_notice(
                    dir,
                    "لا خدمة ترجمة مضبوطة. اضبط خدمتك أولًا؛ لا خدمة افتراضية عندنا.",
                );
                return "TRANSLATE_SERVICE_NO_ENDPOINT".into();
            }
            // نص صفحة مستخرج أطول من خانة النص (تعرض أوله فقط)
            // لا يُستبدل بالمقتطع: القطع كلها تُرسل (S7-02).
            // مهمة واحدة نشطة بهوية (REV3-06): بدء ثانية
            // أثناء الأولى يُرفض ولا يكتب فوق معلّقها/قطعها.
            let text = peek_effective_translate_text(dir, &text);
            match start_translate_job(dir, &text) {
                Ok(job) => {
                    write_file(dir, "translate-pending.txt", &text);
                    set_notice(dir, "جارٍ إرسال النص لخدمتك المضبوطة…");
                    format!(
                        "TRANSLATE_SERVICE_START chars={} lang={} chunks={}",
                        text.chars().count(),
                        detect_language(&text),
                        job.total
                    )
                }
                Err(active) => {
                    set_notice(
                        dir,
                        format!(
                            "ترجمة سابقة ما زالت جارية (القطعة {} من {})؛ انتظرها أو ألغِها أولًا. لم يُرسل النص الجديد ولم يختلط بها.",
                            active.next + 1,
                            active.total
                        ),
                    );
                    format!(
                        "TRANSLATE_SERVICE_BUSY next={} total={}",
                        active.next, active.total
                    )
                }
            }
        }
        ("translate", "cancel-service") => {
            clear_translate_job(dir);
            set_notice(dir, "أُلغيت الترجمة الجارية؛ أي قطع متأخرة منها ستُرفض.");
            "TRANSLATE_SERVICE_CANCELLED".into()
        }
        ("news", "add-feed") => {
            let url = p.get("url").cloned().unwrap_or_default();
            let url = normalize_http_url_scheme(&url);
            if !valid_http_url(&url) {
                set_notice(
                    dir,
                    "رابط خلاصة غير صالح (http/https فقط، بلا بيانات مستخدم وبلا مسافات).",
                );
                return "NEWS_FEED_REJECTED".into();
            }
            let mut feeds = load_feeds(dir);
            if feeds.iter().any(|f| f.url == url) {
                set_notice(dir, "المصدر موجود أصلًا.");
                return "NEWS_FEED_EXISTS".into();
            }
            feeds.push(NewsFeed {
                url,
                title: p.get("title").cloned().unwrap_or_default(),
            });
            let n = feeds.len();
            save_feeds(dir, &feeds);
            set_notice(dir, "أُضيف المصدر. حدّثه لجلب أخباره.");
            format!("NEWS_FEED_ADDED feeds={n}")
        }
        ("news", "confirm-discovered") => {
            let pending = load_feeds_file(dir, "news-pending.txt");
            // مصدر الاكتشاف محفوظ مع المعلّق: إعادة فحص
            // الداخلي عند التأكيد الجماعي نفسه (REV3-05)،
            // فمعلّق مزروع/قديم لا يمر بضغطة واحدة.
            let source = read_file(dir, "news-pending-source.txt");
            let mut feeds = load_feeds(dir);
            let mut added = 0;
            let mut rejected = 0;
            for f in pending {
                if discovered_url_allowed(source.trim(), &f.url)
                    && !feeds.iter().any(|x| x.url == f.url)
                {
                    feeds.push(f);
                    added += 1;
                } else if !feeds.iter().any(|x| x.url == f.url) {
                    rejected += 1;
                }
            }
            save_feeds(dir, &feeds);
            save_feeds_file(dir, "news-pending.txt", &[]);
            write_file(dir, "news-pending-source.txt", "");
            set_notice(
                dir,
                if rejected > 0 {
                    format!("أُضيفت {added} مصادر مؤكدة، ورُفضت {rejected} بعناوين داخلية/غير صالحة.")
                } else {
                    format!("أُضيفت {added} مصادر مؤكدة.")
                },
            );
            format!(
                "NEWS_CONFIRMED added={added} rejected={rejected} feeds={}",
                feeds.len()
            )
        }
        ("news", "discard-discovered") => {
            save_feeds_file(dir, "news-pending.txt", &[]);
            write_file(dir, "news-pending-source.txt", "");
            set_notice(dir, "تجاهلت الخلاصات المكتشفة.");
            "NEWS_PENDING_DISCARDED".into()
        }
        ("news", "remove-feed") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "NEWS_REMOVE_NEEDS_CONFIRM".into();
            }
            let url = p.get("feed").cloned().unwrap_or_default();
            let mut feeds = load_feeds(dir);
            feeds.retain(|f| f.url != url);
            save_feeds(dir, &feeds);
            let mut items = load_items(dir);
            items.retain(|it| it.feed_url != url);
            save_items(dir, &items);
            set_notice(dir, "حُذف المصدر وأخباره المحفوظة.");
            "NEWS_FEED_REMOVED".into()
        }
        ("news", "refresh") => {
            let url = p.get("feed").cloned().unwrap_or_default();
            if !load_feeds(dir).iter().any(|f| f.url == url) {
                set_notice(dir, "مصدر غير معروف.");
                return "NEWS_REFRESH_UNKNOWN_FEED".into();
            }
            set_notice(dir, "جارٍ جلب الخلاصة من مصدرك…");
            "NEWS_REFRESH_START".into()
        }
        ("news", "import-file") => {
            let path = p.get("path").cloned().unwrap_or_default();
            match std::fs::read_to_string(path.trim()) {
                Ok(xml) => {
                    let items = parse_feed(&xml, &format!("file://{}", path.trim()));
                    let (added, total) = merge_items(dir, items);
                    set_notice(
                        dir,
                        format!("استُوردت {added} أخبار جديدة (المجموع {total})."),
                    );
                    format!("NEWS_IMPORTED added={added} total={total}")
                }
                Err(_) => {
                    set_notice(dir, "تعذر قراءة ملف الخلاصة.");
                    "NEWS_IMPORT_FAILED".into()
                }
            }
        }
        ("playlist", "add") => {
            let url = p.get("url").cloned().unwrap_or_default();
            let url = normalize_http_url_scheme(&url);
            if !valid_http_url(&url) {
                set_notice(dir, "رابط وسائط غير صالح: http/https فقط.");
                return "PLAYLIST_ADD_REJECTED".into();
            }
            let Some(kind) = crate::stage7_core::media_kind_for(&url, "") else {
                set_notice(
                    dir,
                    "الرابط ليس ملف وسائط مباشرًا معروفًا (mp4/webm/mp3/m3u8…).",
                );
                return "PLAYLIST_ADD_REJECTED".into();
            };
            let mut items = load_playlist(dir);
            if items.iter().any(|it| it.url == url) {
                set_notice(dir, "العنصر موجود في القائمة.");
                return "PLAYLIST_EXISTS".into();
            }
            let title = p.get("title").cloned().unwrap_or_default();
            items.push(PlaylistItem {
                title: if title.is_empty() { url.clone() } else { title },
                url,
                kind: kind.to_string(),
                page_url: String::new(),
                added_unix: now_unix(),
            });
            let n = items.len();
            save_playlist(dir, &items);
            set_notice(dir, "أُضيف إلى قائمة التشغيل.");
            format!("PLAYLIST_ADDED total={n}")
        }
        ("playlist", "confirm-detected") => {
            let pending = load_playlist_file(dir, "playlist-pending.txt");
            let mut items = load_playlist(dir);
            let mut added = 0;
            let mut rejected = 0;
            for it in pending {
                // إعادة فحص بمصدر الاكتشاف (رابط الصفحة
                // المحفوظ مع العنصر) عند التأكيد نفسه.
                if discovered_url_allowed(&it.page_url, &it.url)
                    && !items.iter().any(|x| x.url == it.url)
                {
                    items.push(it);
                    added += 1;
                } else if !items.iter().any(|x| x.url == it.url) {
                    rejected += 1;
                }
            }
            save_playlist(dir, &items);
            save_playlist_file(dir, "playlist-pending.txt", &[]);
            set_notice(
                dir,
                if rejected > 0 {
                    format!("أُضيفت {added} وسائط مؤكدة، ورُفضت {rejected} بعناوين داخلية/غير صالحة.")
                } else {
                    format!("أُضيفت {added} وسائط مؤكدة.")
                },
            );
            format!(
                "PLAYLIST_CONFIRMED added={added} rejected={rejected} total={}",
                items.len()
            )
        }
        ("playlist", "discard-detected") => {
            save_playlist_file(dir, "playlist-pending.txt", &[]);
            set_notice(dir, "تجاهلت الوسائط المكتشفة.");
            "PLAYLIST_PENDING_DISCARDED".into()
        }
        ("playlist", "remove") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "PLAYLIST_REMOVE_NEEDS_CONFIRM".into();
            }
            let idx: usize = p
                .get("idx")
                .and_then(|v| v.parse().ok())
                .unwrap_or(usize::MAX);
            let mut items = load_playlist(dir);
            if idx < items.len() {
                items.remove(idx);
                save_playlist(dir, &items);
                set_notice(dir, "حُذف العنصر.");
                "PLAYLIST_REMOVED".into()
            } else {
                "PLAYLIST_REMOVE_BAD_IDX".into()
            }
        }
        ("playlist", "move") => {
            let idx: usize = p
                .get("idx")
                .and_then(|v| v.parse().ok())
                .unwrap_or(usize::MAX);
            let mut items = load_playlist(dir);
            let swap = match p.get("dir").map(String::as_str) {
                Some("up") if idx > 0 && idx < items.len() => Some(idx - 1),
                Some("down") if idx + 1 < items.len() => Some(idx + 1),
                _ => None,
            };
            if let Some(other) = swap {
                items.swap(idx, other);
                save_playlist(dir, &items);
                "PLAYLIST_MOVED".into()
            } else {
                "PLAYLIST_MOVE_NOOP".into()
            }
        }
        ("playlist", "clear") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "PLAYLIST_CLEAR_NEEDS_CONFIRM".into();
            }
            save_playlist(dir, &[]);
            set_notice(dir, "مُسحت قائمة التشغيل.");
            "PLAYLIST_CLEARED".into()
        }
        ("leo", "save-config") => {
            let endpoint = p.get("endpoint").cloned().unwrap_or_default();
            if !endpoint.is_empty() && !validate_service_endpoint(&endpoint) {
                set_notice(
                    dir,
                    "رابط خدمة غير صالح: https فقط (أو http لخدمة محلية على جهازك).",
                );
                return "LEO_CONFIG_REJECTED".into();
            }
            config_set(dir, "leo_endpoint", endpoint.trim());
            config_set(
                dir,
                &onyx_rust_services::shell_bridge::endpoint_config_key(
                    onyx_rust_services::ServiceId::Leo,
                ),
                &crate::integration::endpoint_origin(endpoint.trim()).unwrap_or_default(),
            );
            if let Some(m) = p.get("model") {
                config_set(dir, "leo_model", m.trim());
            }
            if let Some(k) = p.get("key") {
                if !k.is_empty() {
                    key_set(dir, "leo_key", k);
                }
            }
            set_notice(dir, "حُفظ ضبط النموذج (المفتاح لا يُعرض).");
            "LEO_CONFIG_SAVED".into()
        }
        ("leo", "clear-key") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "LEO_CLEAR_KEY_NEEDS_CONFIRM".into();
            }
            key_set(dir, "leo_key", "");
            set_notice(dir, "حُذف مفتاح النموذج.");
            "LEO_KEY_CLEARED".into()
        }
        ("leo", "send") => {
            let text = p.get("text").cloned().unwrap_or_default();
            if text.trim().is_empty() {
                return "LEO_SEND_EMPTY".into();
            }
            // TEAM12 فشل مغلق: اتفاق + تفعيل + موافقة +
            // وجهة صالحة غير Brave، كلها منفصلة؛ نقص
            // أيٍّ منها لا إرسال ولا جواب مخترع.
            if let Some(blocker) = leo_send_blocker(dir) {
                let mut chat = load_chat(dir);
                chat.push(("user".into(), text.trim().to_string()));
                chat.push((
                    "system".into(),
                    "لا إرسال بعد: يلزم قبول اتفاق أول استعمال، وتفعيل الخدمة، وموافقتك الصريحة على الإرسال، وضبط وجهة نموذجك واسم النموذج — كلٌّ بقراره المنفصل من صفحة المساعد/الخدمات. لا بوابة مساعد عندنا بعد ولا جواب مخترع.".into(),
                ));
                save_chat(dir, &chat);
                set_notice(dir, "الإرسال محجوب بقرار ناقص — لم يُخترع جواب.");
                return blocker.into();
            }
            let mut chat = load_chat(dir);
            chat.push(("user".into(), text.trim().to_string()));
            save_chat(dir, &chat);
            set_notice(dir, "جارٍ الإرسال لخدمتك المضبوطة…");
            "LEO_SEND_START".into()
        }
        ("leo", "clear") => {
            if p.get("confirm").map(String::as_str) != Some("1") {
                return "LEO_CLEAR_NEEDS_CONFIRM".into();
            }
            save_chat(dir, &[]);
            write_file(dir, "leo-context.txt", "");
            set_notice(dir, "مُسحت المحادثة والسياق.");
            "LEO_CLEARED".into()
        }
        ("sync", "delete-local") => {
            // Reset كما الأصل: مغادرة محلية ومسح
            // إعدادات Sync؛ حذف الحساب الخادمي فعل
            // منفصل يحتاج سلسلة عند مقابلنا (لا خادم
            // منشور ولا بذرة محفوظة هنا) فلا يُدّعى.
            if private {
                set_notice(dir, "المزامنة محظورة من النافذة الخاصة.");
                return "SYNC_PRIVATE_BLOCKED".into();
            }
            if p.get("confirm").map(String::as_str) != Some("1") {
                set_notice(dir, "أكّد مغادرة السلسلة وحذف الإعدادات المحلية أولًا.");
                return "SYNC_DELETE_LOCAL_NEEDS_CONFIRM".into();
            }
            for key in [
                "service_sync_enabled",
                "service_sync_consent",
                "service_sync_endpoint",
                "sync_everything",
            ] {
                config_set(dir, key, "");
            }
            for t in onyx_rust_services::sync::DataType::ALL {
                config_set(dir, &format!("sync_type_{}", t.key()), "");
            }
            set_notice(
                dir,
                "غادرت السلسلة محليًا وحُذفت إعدادات Sync؛ لم يُحذف حساب خادمي (لا خادم منشور عندنا).",
            );
            "SYNC_LOCAL_DELETED".into()
        }
        ("sync", "export") => {
            if private {
                set_notice(dir, "المزامنة محظورة من النافذة الخاصة.");
                return "SYNC_PRIVATE_BLOCKED".into();
            }
            if p.get("confirm").map(String::as_str) != Some("1") {
                set_notice(dir, "أكّد التصدير أولًا.");
                return "SYNC_EXPORT_NEEDS_CONFIRM".into();
            }
            let path = p.get("path").cloned().unwrap_or_default();
            let passphrase = p.get("passphrase").cloned().unwrap_or_default();
            if path.trim().is_empty() {
                set_notice(dir, "حدد مسار ملف التصدير.");
                return "SYNC_EXPORT_NO_PATH".into();
            }
            if passphrase.chars().count() < 12 {
                set_notice(dir, "كلمة سر المزامنة قصيرة: 12 محرفًا على الأقل.");
                return "SYNC_EXPORT_WEAK_PASSPHRASE".into();
            }
            // C6-FIX2-SYNC: الوجود بـlstat لا باتباع رابط؛
            // رابط متدلٍّ مزروع «موجود» فيحتاج overwrite
            // صريحًا، ولا يُستبدل صامتًا.
            if std::fs::symlink_metadata(path.trim()).is_ok()
                && p.get("overwrite").map(String::as_str) != Some("1")
            {
                set_notice(
                    dir,
                    "الملف موجود أصلًا؛ علّم «الكتابة فوق الموجود» إن قصدت استبداله.",
                );
                return "SYNC_EXPORT_EXISTS".into();
            }
            let bookmarks =
                sanitize_sync_section("bookmarks", &read_file(dir, "bookmarks.txt"), false);
            let history = sanitize_sync_section("history", &read_file(dir, "history.txt"), false);
            let playlist =
                sanitize_sync_section("playlist", &read_file(dir, "playlist.txt"), false);
            let feeds =
                sanitize_sync_section("news-feeds", &read_file(dir, "news-feeds.txt"), false);
            let payload = build_sync_payload(&[
                ("bookmarks", &bookmarks),
                ("history", &history),
                ("playlist", &playlist),
                ("news-feeds", &feeds),
            ]);
            match export_sync_bundle(&passphrase, &payload) {
                Ok(bundle) => {
                    let target = Path::new(path.trim());
                    // C6-FIX2-SYNC: لا `fs::write` يتبع رابطًا
                    // مزروعًا في هدف التصدير (هجوم
                    // TEAM6-FINAL-VERIFY: ضحية مُسحت). نفس
                    // كتابة الخزنة: مؤقت عشوائي `create_new`
                    // 0600 في مجلد الهدف ثم rename يستبدل
                    // الرابط نفسه ولا يمس هدفه؛ مجلد أب
                    // جديد يُنشأ 0700، والقائم لا تُغيَّر
                    // صلاحياته.
                    match crate::vault::write_sealed_atomic(target, bundle.as_bytes()) {
                        Ok(()) => {
                            set_notice(dir, "صُدّرت حزمة مزامنة مشفرة. انقلها بنفسك لجهازك الآخر.");
                            format!("SYNC_EXPORTED bytes={}", bundle.len())
                        }
                        Err(_) => {
                            set_notice(dir, "تعذرت كتابة ملف التصدير.");
                            "SYNC_EXPORT_WRITE_FAILED".into()
                        }
                    }
                }
                Err(e) => {
                    set_notice(dir, e);
                    "SYNC_EXPORT_REJECTED".into()
                }
            }
        }
        ("sync", "import") => {
            if private {
                set_notice(dir, "المزامنة محظورة من النافذة الخاصة.");
                return "SYNC_PRIVATE_BLOCKED".into();
            }
            if p.get("confirm").map(String::as_str) != Some("1") {
                set_notice(dir, "أكّد الدمج أولًا.");
                return "SYNC_IMPORT_NEEDS_CONFIRM".into();
            }
            let path = p.get("path").cloned().unwrap_or_default();
            let passphrase = p.get("passphrase").cloned().unwrap_or_default();
            // قراءة آمنة كالخزنة: رابط مزروع أو ملف غير عادي
            // أو فوق 16MiB يُرفض ولا يُتبع لضحيته، مع فحص
            // inode عند الفتح (REVSEC-03 بنمط التصدير).
            let Ok(bundle) = crate::vault::read_sealed_file(Path::new(path.trim())) else {
                set_notice(
                    dir,
                    "تعذر قراءة ملف الحزمة بأمان (رابط/غير عادي/أكبر من 16MiB مرفوض).",
                );
                return "SYNC_IMPORT_READ_FAILED".into();
            };
            match import_sync_bundle(&passphrase, &bundle) {
                Ok(payload) => match merge_sync_payload(dir, &payload) {
                    Ok(counts) => {
                        // حزمة V1 (بلا AAD غرض) أو دورات قديمة:
                        // بعد دمج ناجح تُعاد كتابة الملف نفسه
                        // مختومًا V2 مربوطًا بغرض Sync فورًا
                        // (REVSEC-06)، بنفس الحمولة وكلمة السر،
                        // كتابة ذرية آمنة لا تتبع رابطًا. فشل
                        // إعادة الكتابة يُعلن ولا يُدّعى ترقية.
                        let mut upgrade_note = "";
                        let mut upgrade_log = "";
                        if sync_bundle_needs_upgrade(&bundle) {
                            let rewritten = export_sync_bundle(&passphrase, &payload)
                                .ok()
                                .and_then(|new_bundle| {
                                    crate::vault::write_sealed_atomic(
                                        Path::new(path.trim()),
                                        new_bundle.as_bytes(),
                                    )
                                    .ok()
                                });
                            if rewritten.is_some() {
                                upgrade_note = " وأُعيد ختم ملف الحزمة بالصيغة الحالية V2.";
                                upgrade_log = " upgraded=1";
                            } else {
                                upgrade_note = " تنبيه: تعذرت إعادة ختم ملف الحزمة                                                 بالصيغة الحالية؛ ما زال بالصيغة القديمة.";
                                upgrade_log = " upgraded=0";
                            }
                        }
                        set_notice(
                            dir,
                            format!(
                                "دُمجت الحزمة: إشارات +{}، سجل +{}، قائمة +{}، مصادر +{}.{upgrade_note}",
                                counts.0, counts.1, counts.2, counts.3
                            ),
                        );
                        format!(
                            "SYNC_IMPORTED bookmarks={} history={} playlist={} feeds={}{upgrade_log}",
                            counts.0, counts.1, counts.2, counts.3
                        )
                    }
                    Err(e) => {
                        set_notice(dir, format!("رُفضت الحزمة ولم يُدمج منها شيء: {e}"));
                        "SYNC_IMPORT_REJECTED".into()
                    }
                },
                Err(e) => {
                    set_notice(dir, e);
                    "SYNC_IMPORT_REJECTED".into()
                }
            }
        }
        ("sync", "validate-qr") => {
            if private {
                set_notice(dir, "المزامنة محظورة من النافذة الخاصة.");
                return "SYNC_PRIVATE_BLOCKED".into();
            }
            // البذرة في ملف يختاره المستخدم، لا في رابط
            // فعل أبدًا؛ تُقرأ للتحقق فقط ولا تُحفظ/تُعرض.
            let path = p.get("path").cloned().unwrap_or_default();
            // قراءة بلا اتباع رابط (بذرة سلسلة في الملف):
            // lstat+inode كالخزنة، وحد 64KiB على المقروء
            // نفسه لا على metadata منفصلة تسبق القراءة.
            let Ok(json) = crate::vault::read_sealed_file(Path::new(path.trim())) else {
                set_notice(dir, "تعذر قراءة ملف بيانات QR بأمان.");
                return "SYNC_QR_READ_FAILED".into();
            };
            if json.len() > 64 * 1024 {
                set_notice(dir, "ملف بيانات QR أكبر من حد التحقق (64KiB).");
                return "SYNC_QR_TOO_LARGE".into();
            }
            let (code, valid) = validate_sync_qr_data(json.trim());
            set_notice(
                dir,
                if valid {
                    "بيانات QR صالحة الصيغة والإصدار وغير منتهية. هذا تحقق محلي فقط: لا انضمام لسلسلة ولا خادم مزامنة عندنا بعد."
                } else {
                    "بيانات QR غير صالحة للانضمام (صيغة/إصدار/انتهاء). لم يُحفظ منها شيء."
                },
            );
            format!("SYNC_QR_VALIDATED result={code} valid={}", u8::from(valid))
        }
        ("tor", "check-local") => match local_tor_listening() {
            Some(port) => {
                set_notice(dir, format!(
                    "تشخيص فقط: شيء يستمع على 127.0.0.1:{port} (قد يكون Tor المحلي). هذا لا يفعّل تصفح Tor في ONYX RUST."
                ));
                format!("TOR_LOCAL_LISTENING port={port}")
            }
            None => {
                set_notice(
                    dir,
                    "تشخيص فقط: لا شيء يستمع على 9050/9150. تصفح Tor غير متاح هنا أصلًا.",
                );
                "TOR_LOCAL_NOT_LISTENING".into()
            }
        },
        _ => format!("STAGE7_UNKNOWN_ACTION page={page} action={action}"),
    }
}
