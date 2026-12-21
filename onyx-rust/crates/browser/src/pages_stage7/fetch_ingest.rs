use super::*;

// ---------- مواصفة جلب للمضيف ----------

/// مواصفة طلب شبكة للمضيف أو فارغ إن لا طلب. لا تُسجَّل.
pub fn fetch_spec(page: &str, dir: &Path, query: &str) -> String {
    // ازدواج حاكم/سر أو بارامتر سر في query الجلب: لا طلب
    // شبكة أصلًا، فلا يُرسل مفتاح محفوظ بفعل ملتبس.
    if has_ambiguous_duplicate(query) || has_secret_param(query) {
        return String::new();
    }
    let p = parse_query(query);
    let action = p.get("action").map(String::as_str).unwrap_or("");
    let spec = match (page, action) {
        // بند 40: لا جلب أخبار أصلًا.
        ("news", _) => None,
        ("translate", "service") => {
            let text = read_file(dir, "translate-pending.txt");
            if text.trim().is_empty() {
                return String::new();
            }
            // هوية المهمة (REV3-06): مواصفة تُبنى مرة
            // واحدة لمهمة واحدة؛ استدعاء ثانٍ (نافذة
            // أخرى/ضغطة مكررة) لا يعيد إرسال القطع،
            // ونص معلّق تغيّر أثناء مهمة لا يُرسل فوقها.
            let total = chunk_text(&text, 4500).len().max(1);
            let fingerprint = translate_job_fingerprint(&text, total);
            let mut job = match load_translate_job(dir) {
                Some(job) => job,
                None => match start_translate_job(dir, &text) {
                    Ok(job) => job,
                    Err(_) => return String::new(),
                },
            };
            if job.fingerprint != fingerprint || job.total != total {
                set_notice(dir, "ترجمة سابقة ما زالت جارية؛ لم يُرسل النص الجديد فوقها.");
                return String::new();
            }
            if job.dispatched {
                return String::new();
            }
            let target = {
                let t = config_get(dir, "translate_target");
                if t.is_empty() {
                    "ar".into()
                } else {
                    t
                }
            };
            let detected = detect_language(&text);
            let source = if detected == "und" { "auto" } else { detected };
            // S7-02/S7-15: منطق النواة نفسه — كل القطع
            // متسلسلة، وتجاوز حد مواصفة FFI خطأ معلن
            // للمستخدم لا مواصفة مقطوعة ولا صمت.
            match build_translate_fetch_spec(
                &config_get(dir, "translate_endpoint"),
                &key_get(dir, "translate_key"),
                source,
                &target,
                &text,
            ) {
                Ok(spec) => {
                    job.dispatched = true;
                    job.updated_unix = now_unix();
                    save_translate_job(dir, &job);
                    return spec;
                }
                Err(e) => {
                    clear_translate_job(dir);
                    set_notice(
                        dir,
                        format!("تعذر تجهيز طلب الترجمة كاملًا ({e:?})؛ لم يُرسل نص ناقص."),
                    );
                    None
                }
            }
        }
        ("leo", "send") => {
            // نفس بوابة الفعل (TEAM12): جلب بلا اتفاق/
            // تفعيل/موافقة/وجهة صالحة = لا مواصفة أصلًا.
            if leo_send_blocker(dir).is_some() {
                return String::new();
            }
            let mut messages: Vec<(String, String)> = vec![(
                "system".into(),
                "أنت مساعد داخل متصفح ONYX RUST. أجب بلغة المستخدم وبوضوح.".into(),
            )];
            if p.get("use_context").map(String::as_str) == Some("1") {
                let context = read_file(dir, "leo-context.txt");
                if !context.is_empty() {
                    messages.push((
                        "system".into(),
                        format!(
                            "سياق صفحة يتصفحها المستخدم:\n{}",
                            context.chars().take(12000).collect::<String>()
                        ),
                    ));
                }
            }
            let chat = load_chat(dir);
            let start = chat.len().saturating_sub(20);
            for (role, text) in &chat[start..] {
                if role == "user" || role == "assistant" {
                    messages.push((role.clone(), text.clone()));
                }
            }
            build_chat_request(
                &config_get(dir, "leo_endpoint"),
                &config_get(dir, "leo_model"),
                &key_get(dir, "leo_key"),
                &messages,
            )
        }
        _ => None,
    };
    spec.map(|s| s.serialize()).unwrap_or_default()
}

// ---------- استقبال نتائج استخراج/جلب من المضيف ----------

/// `kind`: reader|playlist-detect|translate-page|leo-context|
/// news-discover|news-feed|translate-service|leo-service.
/// `meta` query فيها url/title/feed/status. السجل أعداد فقط.
pub fn ingest(kind: &str, dir: &Path, meta: &str, body: &str) -> String {
    let p = parse_query(meta);
    let url = p.get("url").cloned().unwrap_or_default();
    let title = p.get("title").cloned().unwrap_or_default();
    let status: i64 = p.get("status").and_then(|v| v.parse().ok()).unwrap_or(0);
    if p.get("truncated").map(String::as_str) == Some("1")
        && matches!(kind, "news-feed" | "translate-service" | "leo-service")
    {
        if kind == "translate-service" {
            // اقتطاع قطعة متأخرة من مهمة ملغاة لا يقتل
            // المهمة الحالية؛ اقتطاع قطعتها المتوقعة
            // ينهيها صراحة بلا نتيجة ناقصة.
            let chunk: usize = p
                .get("chunk")
                .and_then(|v| v.parse().ok())
                .unwrap_or(usize::MAX);
            let total: usize = p.get("total").and_then(|v| v.parse().ok()).unwrap_or(0);
            match load_translate_job(dir) {
                Some(job) if job.total == total && job.next == chunk => {
                    clear_translate_job(dir);
                }
                _ => {
                    return format!(
                        "TRANSLATE_SERVICE_STALE chunk={chunk} total={total} truncated=1"
                    );
                }
            }
        }
        set_notice(dir, "رد الخدمة تجاوز حد الجلب وقُطع؛ لم يُحلَّل جزئيًا.");
        return format!("STAGE7_FETCH_TRUNCATED kind={kind}");
    }
    match kind {
        "reader" => {
            let article = extract_article(body, &url);
            let readable = article.is_readable();
            let log = format!(
                "READER_EXTRACTED blocks={} words={} readable={} hint={}",
                article.blocks.len(),
                article.word_count,
                readable as u8,
                url_looks_readable_hint(&url) as u8
            );
            save_article(dir, &article);
            set_notice(
                dir,
                if readable {
                    "استُخرج المقال لوضع القراءة."
                } else {
                    "استُخرج نص الصفحة لكنه قصير؛ قد لا يكون مقالًا."
                },
            );
            log
        }
        "playlist-detect" => {
            // S7-08: المكتشف بانتظار تأكيد المستخدم في الصفحة،
            // لا إضافة تلقائية.
            let found = detect_media(body, &url, &title);
            let items = load_playlist(dir);
            let mut pending: Vec<PlaylistItem> = Vec::new();
            for mut it in found {
                if discovered_url_allowed(&url, &it.url)
                    && !items.iter().any(|x| x.url == it.url)
                    && !pending.iter().any(|x: &PlaylistItem| x.url == it.url)
                {
                    it.added_unix = now_unix();
                    pending.push(it);
                }
            }
            let n = pending.len();
            save_playlist_file(dir, "playlist-pending.txt", &pending);
            set_notice(
                dir,
                format!("وُجدت {n} وسائط بانتظار تأكيدك في صفحة Playlist؛ لم تُضف بعد."),
            );
            format!("PLAYLIST_DETECTED pending={n}")
        }
        "translate-page" => {
            let article = extract_article(body, &url);
            let text = if article.blocks.is_empty() {
                html_to_text(body)
            } else {
                article.plain_text()
            };
            let total_chars = text.chars().count();
            let text: String = text.chars().take(20000).collect();
            // نص جديد يلغي مهمة جارية حتى لا تكتب
            // نتيجتها فوقه، ولا إرسال تلقائي أبدًا
            // (بوابة كريت translate بافتراضيات الأصل).
            clear_translate_job(dir);
            let log = format!(
                "TRANSLATE_PAGE_TEXT chars={} total={total_chars} lang={} auto={}",
                text.chars().count(),
                detect_language(&text),
                auto_translate_enabled_by_default() as u8
            );
            write_file(dir, "translate-pending.txt", &text);
            set_notice(
                dir,
                if total_chars > 20000 {
                    format!("استُخرج نص الصفحة للترجمة مع حد معلن: أول 20000 من {total_chars} محرف.")
                } else {
                    "استُخرج نص الصفحة للترجمة.".into()
                },
            );
            log
        }
        "leo-context" => {
            let article = extract_article(body, &url);
            let text = if article.blocks.is_empty() {
                html_to_text(body)
            } else {
                format!("{}\n{}", article.title, article.plain_text())
            };
            let text: String = text.chars().take(12000).collect();
            let log = format!("LEO_CONTEXT chars={}", text.chars().count());
            write_file(dir, "leo-context.txt", &text);
            set_notice(
                dir,
                "حُفظ سياق الصفحة للمساعد (محليًا؛ لا يُرسل إلا بطلبك لخدمتك).",
            );
            log
        }
        // بند 40: أخبار ملغاة — اكتشاف/جلب خلاصات
        // لا يُحفظ ولا يُعرض، مهما أرسل المضيف.
        "news-discover" | "news-feed" => {
            set_notice(dir, "الأخبار ملغاة بقرار عبد الله — محلي فقط؛ لم يُحفظ شيء.");
            format!("LOCAL_ONLY_CANCELLED kind={kind}")
        }
        "translate-service" => {
            let chunk: usize = p
                .get("chunk")
                .and_then(|v| v.parse().ok())
                .unwrap_or(usize::MAX);
            let total: usize = p.get("total").and_then(|v| v.parse().ok()).unwrap_or(0);
            // هوية المهمة أولًا (REV3-06): قطعة بلا مهمة
            // نشطة، أو بمجموع/فهرس لا يطابق المتوقع
            // التالي، قطعة متأخرة/مختلطة تُرفض بلا مساس
            // بالمهمة الحالية ولا قطعها ولا نتيجتها.
            let Some(mut job) = load_translate_job(dir) else {
                return format!("TRANSLATE_SERVICE_STALE chunk={chunk} total={total}");
            };
            if job.total != total || job.next != chunk {
                return format!(
                    "TRANSLATE_SERVICE_STALE chunk={chunk} total={total} expected={} job_total={}",
                    job.next, job.total
                );
            }
            if !(200..300).contains(&status) {
                set_notice(dir, format!("فشلت خدمة الترجمة (حالة {status}) في القطعة {} من {total}؛ لم تُعرض نتيجة ناقصة كاملة.", chunk + 1));
                clear_translate_job(dir);
                return format!(
                    "TRANSLATE_SERVICE_FAILED status={status} chunk={chunk} total={total}"
                );
            }
            match parse_translate_response(body) {
                Some(text) => {
                    // القطع المحفوظة بهوية مهمتها؛ قطع
                    // مهمة أخرى/صيغة قديمة لا تُعدّ أبدًا.
                    let mut parts: Vec<(usize, String)> = read_file(dir, "translate-parts.txt")
                        .lines()
                        .filter_map(|l| {
                            let mut fields = l.splitn(3, '\t');
                            let part_job: u64 = fields.next()?.parse().ok()?;
                            if part_job != job.id {
                                return None;
                            }
                            Some((fields.next()?.parse().ok()?, unesc_field(fields.next()?)))
                        })
                        .collect();
                    parts.push((chunk, text));
                    if chunk + 1 < total {
                        parts.sort_by_key(|(i, _)| *i);
                        let saved: String = parts
                            .iter()
                            .map(|(i, t)| format!("{}\t{i}\t{}\n", job.id, esc_field(t)))
                            .collect();
                        write_file(dir, "translate-parts.txt", &saved);
                        job.next = chunk + 1;
                        job.updated_unix = now_unix();
                        save_translate_job(dir, &job);
                        return format!(
                            "TRANSLATE_SERVICE_CHUNK got={} total={total}",
                            parts.len()
                        );
                    }
                    match merge_translate_chunks(total, &parts) {
                        Ok(joined) => {
                            let log = format!(
                                "TRANSLATE_SERVICE ok=1 chars={} chunks={total}",
                                joined.chars().count()
                            );
                            write_file(dir, "translate-result.txt", &joined);
                            clear_translate_job(dir);
                            set_notice(
                                dir,
                                if total > 1 {
                                    format!("وصلت الترجمة كاملة من خدمتك ({total} قطع).")
                                } else {
                                    "وصلت الترجمة من خدمتك.".into()
                                },
                            );
                            log
                        }
                        Err(e) => {
                            clear_translate_job(dir);
                            set_notice(dir, "قطع الترجمة غير متسقة؛ لم تُعرض نتيجة ناقصة كاملة.");
                            format!(
                                "TRANSLATE_SERVICE_BAD_CHUNK chunk={chunk} total={total} err={e:?}"
                            )
                        }
                    }
                }
                None => {
                    clear_translate_job(dir);
                    set_notice(dir, "رد خدمة الترجمة بصيغة غير مفهومة.");
                    "TRANSLATE_SERVICE_BAD_RESPONSE".into()
                }
            }
        }
        "leo-service" => {
            if !(200..300).contains(&status) {
                let mut chat = load_chat(dir);
                chat.push((
                    "system".into(),
                    format!("فشل الاتصال بخدمتك (حالة {status}). لم يُخترع جواب."),
                ));
                save_chat(dir, &chat);
                return format!("LEO_SERVICE_FAILED status={status}");
            }
            match parse_chat_response(body) {
                Some(text) => {
                    let log = format!("LEO_SERVICE ok=1 chars={}", text.chars().count());
                    let mut chat = load_chat(dir);
                    chat.push(("assistant".into(), text));
                    save_chat(dir, &chat);
                    write_file(dir, "leo-context.txt", "");
                    set_notice(dir, "وصل جواب خدمتك؛ ومُسح سياق الصفحة المحفوظ بعد الإرسال.");
                    log
                }
                None => {
                    let mut chat = load_chat(dir);
                    chat.push((
                        "system".into(),
                        "رد خدمتك بصيغة غير مفهومة (ليست OpenAI-compatible).".into(),
                    ));
                    save_chat(dir, &chat);
                    "LEO_SERVICE_BAD_RESPONSE".into()
                }
            }
        }
        _ => format!("STAGE7_INGEST_UNKNOWN kind={kind}"),
    }
}
