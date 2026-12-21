use super::*;

// ---------- الأفعال ----------

// ---------- مهمة ترجمة واحدة بهوية (REV3-06) ----------

/// مهمة ترجمة جارية في بروفايل واحد. المضيف يمرر
/// chunk/total فقط بلا هوية مهمة، فالهوية عندنا:
/// مهمة واحدة نشطة لكل مجلد بيانات، قطعها تُقبل
/// بتسلسلها المتوقع فقط، وأي قطعة من مهمة سابقة/
/// متداخلة تُرفض بلا مساس بالمهمة الحالية ولا نتيجتها.
/// بدء مهمة ثانية أثناء الأولى يُرفض صراحة (BUSY)
/// ولا يكتب فوق النص المعلّق ولا قطع الأولى.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TranslateJob {
    pub(crate) id: u64,
    pub(crate) fingerprint: u64,
    pub(crate) total: usize,
    pub(crate) next: usize,
    pub(crate) dispatched: bool,
    pub(crate) updated_unix: i64,
}

/// مهلة خمول المهمة: قطعة لم تصل خلالها تعني مهمة
/// ميتة (طابور مضيف عالق مثلًا) فلا تحجز الترجمة
/// للأبد؛ تُحدَّث المهلة مع كل قطعة مقبولة.
pub(crate) const TRANSLATE_JOB_IDLE_LIMIT_SECS: i64 = 600;

pub(crate) fn load_translate_job(dir: &Path) -> Option<TranslateJob> {
    let raw = read_file(dir, "translate-job.txt");
    let fields: Vec<&str> = raw.trim().split('\t').collect();
    if fields.len() != 6 {
        return None;
    }
    let job = TranslateJob {
        id: fields[0].parse().ok()?,
        fingerprint: fields[1].parse().ok()?,
        total: fields[2].parse().ok()?,
        next: fields[3].parse().ok()?,
        dispatched: fields[4] == "1",
        updated_unix: fields[5].parse().ok()?,
    };
    if job.total == 0 || job.total > 10_000 || job.next >= job.total {
        return None;
    }
    if now_unix() - job.updated_unix > TRANSLATE_JOB_IDLE_LIMIT_SECS {
        // مهمة ميتة: تُنظَّف قطعها حتى لا تختلط بتالية.
        write_file(dir, "translate-job.txt", "");
        write_file(dir, "translate-parts.txt", "");
        return None;
    }
    Some(job)
}

pub(crate) fn save_translate_job(dir: &Path, job: &TranslateJob) {
    write_file(
        dir,
        "translate-job.txt",
        &format!(
            "{}\t{}\t{}\t{}\t{}\t{}\n",
            job.id,
            job.fingerprint,
            job.total,
            job.next,
            u8::from(job.dispatched),
            job.updated_unix
        ),
    );
}

pub(crate) fn clear_translate_job(dir: &Path) {
    write_file(dir, "translate-job.txt", "");
    write_file(dir, "translate-parts.txt", "");
}

/// بدء مهمة للنص؛ `Err` بالمهمة النشطة إن وُجدت.
pub(crate) fn start_translate_job(dir: &Path, text: &str) -> Result<TranslateJob, TranslateJob> {
    if let Some(active) = load_translate_job(dir) {
        return Err(active);
    }
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let total = chunk_text(text, 4500).len().max(1);
    let fingerprint = translate_job_fingerprint(text, total);
    let id = fingerprint
        ^ ((now_unix() as u64) << 17)
        ^ (u64::from(std::process::id()) << 33)
        ^ COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let job = TranslateJob {
        id,
        fingerprint,
        total,
        next: 0,
        dispatched: false,
        updated_unix: now_unix(),
    };
    write_file(dir, "translate-parts.txt", "");
    save_translate_job(dir, &job);
    Ok(job)
}

/// النص الفعلي للترجمة: خانة النص تعرض أول 4000 محرف
/// من نص صفحة مستخرج أطول (حتى 20000). إن أُرسلت
/// المعاينة كما هي بالضبط فالمقصود النص الكامل المحفوظ
/// (S7-02)؛ أي تعديل من المستخدم يجعل نص الخانة هو
/// المقصود ويُحفظ بدل القديم — لا استبدال صامت لما
/// عدّله، ولا اقتطاع لما لم يعدّله.
/// نفس الحكم بلا كتابة: طلب ترجمة يُرفض لانشغال مهمة
/// سابقة لا يجوز أن يكتب فوق النص المعلّق أولًا.
pub(crate) fn peek_effective_translate_text(dir: &Path, form_text: &str) -> String {
    let pending = read_file(dir, "translate-pending.txt");
    let preview: String = pending.chars().take(4000).collect();
    if pending.chars().count() > 4000 && form_text == preview {
        pending
    } else {
        form_text.to_string()
    }
}

pub(crate) fn effective_translate_text(dir: &Path, form_text: &str) -> String {
    let text = peek_effective_translate_text(dir, form_text);
    if text != read_file(dir, "translate-pending.txt") {
        write_file(dir, "translate-pending.txt", &text);
    }
    text
}

/// أفعال تحمل سرًا (مفتاح الترجمة/المساعد، كلمة سر Sync
/// تصديرًا واستيرادًا): لا تُنفذ من query رابط أبدًا
/// (REVSEC-01/LINK-08). ضبط الخدمة كله POST ولو ترك
/// المستخدم خانة المفتاح فارغة للإبقاء على المحفوظ.
pub(crate) fn is_secret_action(page: &str, action: &str) -> bool {
    matches!(
        (page, action),
        ("translate", "save-config") | ("leo", "save-config") | ("sync", "export" | "import")
    )
}

/// أسماء بارامترات سر معروفة؛ وجود أيٍّ منها في query
/// (ولو مرمّزًا، إذ `parse_query` يفك الترميز، وولو مع
/// فعل آخر أو فعل مكرر يخفي فعل السر) يرفض التنفيذ من
/// قناة GET رفضًا مغلقًا، بنمط مرحلتي 4/5.
pub(crate) const SECRET_PARAM_NAMES: &[&str] = &[
    "master",
    "password",
    "passwd",
    "pwd",
    "passphrase",
    "key",
    "api_key",
    "apikey",
    "private_key",
    "seed",
    "sync_code_hex",
];

/// مفتاح بارامتر مطبّعًا للمقارنة الأمنية: فك ترميز ثم
/// خفض ASCII، فتنكرات `Private`/`MASTER`/`%70rivate`
/// لا تتجاوز فحوص السر/الخاصة وإن لم ينفّذها `parse_query`
/// بمفتاحها الحرفي أصلًا (فشل مغلق).
pub(crate) fn normalized_param_key(pair: &str) -> String {
    url_decode(pair.split('=').next().unwrap_or("")).to_ascii_lowercase()
}

/// هل في الطلب بارامتر سر بأي تنكر (مرمّز/حالة/عاري بلا
/// `=`)؟ قناة GET ترفضه كله: السر في رابط يدخل السجل
/// والجلسة مهما كان الفعل المرافق.
pub(crate) fn has_secret_param(raw: &str) -> bool {
    raw.split('&')
        .filter(|p| !p.is_empty())
        .any(|pair| SECRET_PARAM_NAMES.contains(&normalized_param_key(pair).as_str()))
}

/// هل العرض خاص؟ `private=1` صريحة، أو `private` عارية،
/// أو ازدواج `private` ملتبس بأي قيم/ترتيب/تنكر: العرض
/// يفشل مغلقًا كخاصة فلا تظهر بيانات عادية بآخر-قيمة-تكسب.
pub(crate) fn query_is_private(raw: &str) -> bool {
    let mut seen = false;
    for pair in raw.split('&').filter(|p| !p.is_empty()) {
        if normalized_param_key(pair) != "private" {
            continue;
        }
        if seen {
            return true;
        }
        seen = true;
        match pair.split_once('=') {
            None => return true,
            Some((_, value)) if url_decode(value) == "1" => return true,
            _ => {}
        }
    }
    false
}

/// تكرار ملتبس لمفتاح حاكم (`action`/`private`/
/// `confirm`/بارامتر سر) بعد فك الترميز: `parse_query`
/// آخر قيمة تكسب، فازدواج مثل `private=1&private=0`
/// أو `key=a&key=b` لا يُحسم بتخمين، بل يُرفض (دفاع
/// في العمق فوق حذف FFI لبارامتر `private`).
pub(crate) fn has_ambiguous_duplicate(raw: &str) -> bool {
    let mut seen: Vec<String> = Vec::new();
    for pair in raw.split('&').filter(|p| !p.is_empty()) {
        let key = normalized_param_key(pair);
        if matches!(key.as_str(), "action" | "private" | "confirm" | "service")
            || SECRET_PARAM_NAMES.contains(&key.as_str())
        {
            // عارٍ بلا `=` أو بتنكر حالة (`Private`/`MASTER`)
            // ملتبس بذاته: نماذجنا لا تنتجه و`parse_query`
            // لا ينفذه بمفتاحه، فلا يُحسم معناه تخمينًا.
            let decoded = url_decode(pair.split('=').next().unwrap_or(""));
            if !pair.contains('=') || decoded != key || seen.contains(&key) {
                return true;
            }
            seen.push(key);
        }
    }
    false
}
