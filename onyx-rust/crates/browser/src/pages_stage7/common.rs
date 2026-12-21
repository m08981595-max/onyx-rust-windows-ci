use super::*;

// S7-06: إشعار لكل مجلد بيانات (بروفايل/خاصة) لا عالمي،
// فلا يتسرب إشعار نافذة خاصة لعادية أو العكس.
pub(crate) static NOTICE: std::sync::OnceLock<Mutex<std::collections::HashMap<String, String>>> =
    std::sync::OnceLock::new();
pub(crate) fn notice_map() -> &'static Mutex<std::collections::HashMap<String, String>> {
    NOTICE.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}
pub(crate) fn set_notice(dir: &Path, s: impl Into<String>) {
    notice_map()
        .lock()
        .unwrap()
        .insert(dir.to_string_lossy().into_owned(), s.into());
}
pub(crate) fn take_notice(dir: &Path) -> String {
    notice_map()
        .lock()
        .unwrap()
        .remove(&dir.to_string_lossy().into_owned())
        .unwrap_or_default()
}
/// فحص شكل رابط http/https من النواة (منفذ/مضيف/
/// اعتماد)؛ لا يحجب عنوانًا داخليًا أضافه المستخدم
/// بيده لخدمته المحلية. حجب الداخلي على ما اكتُشف من
/// الويب أو ورد من حزمة: `discovered_url_allowed`.
pub(crate) fn valid_http_url(url: &str) -> bool {
    http_url_is_well_formed(url)
}

pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub(crate) fn read_file(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap_or_default()
}
pub(crate) fn write_file(dir: &Path, name: &str, text: &str) {
    let _ = crate::stage6_core::write_atomic(&dir.join(name), text);
}
pub(crate) fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub(crate) fn config_get(dir: &Path, key: &str) -> String {
    crate::service_fields::config_get(dir, key)
}
pub(crate) fn config_set(dir: &Path, key: &str, value: &str) {
    crate::service_fields::config_set(dir, key, value)
}
pub(crate) fn key_get(dir: &Path, key: &str) -> String {
    // C6-FIX2-SYNC: قراءة بلا اتباع رابط مزروع؛ وجهة رابط
    // تُرفض (فارغة) ولا تُقرأ ضحيتها كمفاتيح.
    let text = crate::vault::read_sealed_file(&dir.join("stage7-keys.txt")).unwrap_or_default();
    for line in text.lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k == key {
                return unesc_field(v);
            }
        }
    }
    String::new()
}
pub(crate) fn key_set(dir: &Path, key: &str, value: &str) {
    // الأسطر القائمة من قراءة بلا اتباع رابط (أعلاه)، فلا
    // تُبتلع محتويات ضحية رابط مزروع في ملف المفاتيح.
    let existing = crate::vault::read_sealed_file(&dir.join("stage7-keys.txt")).unwrap_or_default();
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|l| !l.starts_with(&format!("{key}=")))
        .map(str::to_string)
        .collect();
    if !value.is_empty() {
        lines.push(format!("{key}={}", esc_field(value)));
    }
    // S7-05 + C6-FIX2-SYNC: نفس كتابة الخزنة الآمنة
    // (`write_sealed_atomic`) لا مؤقت متوقع
    // `stage7-keys.txt.tmp`: مؤقت عشوائي `create_new`
    // بصلاحيات 0600 منذ الإنشاء، وrename يستبدل وجهة
    // رابط مزروع نفسها فلا يُكتب هدفها، على كل المنصات
    // (سابقًا غير Unix كان `fs::write` على المؤقت
    // المتوقع يتبع رابطًا مزروعًا فيه).
    let path = dir.join("stage7-keys.txt");
    let text = format!("{}\n", lines.join("\n"));
    let _ = crate::vault::write_sealed_atomic(&path, text.as_bytes());
}

pub(crate) const STYLE: &str = "<style>body{font-family:sans-serif;background:#0a0a0c;color:#f5f5f7;\
margin:0;padding:28px 36px}h1{font-size:26px}a{color:#ffd60a}table{width:100%;\
border-collapse:collapse}td,th{padding:8px;border-bottom:1px solid #2a2a30;text-align:start}\
input,select,textarea{background:#17171c;color:#fff;border:1px solid #333;border-radius:8px;\
padding:8px;min-width:280px}textarea{width:92%;min-height:110px}\
button{background:#fff;color:#000;border:0;border-radius:8px;padding:8px 16px;cursor:pointer;margin:4px}\
:focus-visible{outline:3px solid #ffd60a;outline-offset:2px}\
.card{background:#131318;border:1px solid #26262e;border-radius:14px;padding:16px;margin:12px 0}\
.muted{color:#b8b8c0}.notice{background:#1d2a1d;border:1px solid #2f5d2f;padding:10px;\
border-radius:10px}.warn{color:#ffb340}code{direction:ltr;unicode-bidi:embed}\
.bubble{border-radius:14px;padding:12px 16px;margin:10px 0;max-width:82%;white-space:pre-wrap}\
.user{background:#26262e;margin-inline-start:auto}.assistant{background:#17171c;border:1px solid #333}\
.system{background:#2a2113;border:1px solid #6b5518}.gate{display:inline-block;padding:2px 10px;border-radius:999px;border:1px solid #444;font-size:13px}.gate-ready{border-color:#2f5d2f;color:#9fe8a9}.gate-blocked{border-color:#6b5518;color:#ffb340}.chip{display:inline-block;padding:1px 8px;border-radius:999px;background:#26262e;color:#ffd60a;font-size:12px}</style>";

pub(crate) fn ui_lang_dir(profile_dir: &Path) -> (&'static str, &'static str) {
    let text = std::fs::read_to_string(profile_dir.join("profile.txt")).unwrap_or_default();
    if text.lines().any(|l| l.trim() == "language=en") {
        ("en", "ltr")
    } else {
        ("ar", "rtl")
    }
}

pub(crate) fn shell(dir: &Path, title: &str, private: bool, body: &str) -> String {
    let notice = take_notice(dir);
    let notice_html = if notice.is_empty() {
        String::new()
    } else {
        format!("<p class=notice role=status>{}</p>", esc(&notice))
    };
    let private_html = if private {
        "<p class=warn>نافذة خاصة: بيانات هذه الصفحة مؤقتة وتُمحى عند إغلاق النافذة، ولا تمس البروفايل العادي.</p>"
    } else {
        ""
    };
    let (lang_code, ui_dir) = ui_lang_dir(dir);
    format!(
        "<!doctype html><html lang={lang_code} dir={ui_dir}><head><meta charset=utf-8>\
         <title>{title} — ONYX RUST</title>{STYLE}</head><body>\
         <main aria-label=\"{title}\"><h1>{title}</h1>{notice_html}{private_html}{body}</main></body></html>"
    )
}

pub(crate) fn is_private(query: &str) -> bool {
    query_is_private(query)
}

// ---------- مخازن ----------

pub(crate) fn load_feeds(dir: &Path) -> Vec<NewsFeed> {
    load_feeds_file(dir, "news-feeds.txt")
}
pub(crate) fn load_feeds_file(dir: &Path, name: &str) -> Vec<NewsFeed> {
    read_file(dir, name)
        .lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            Some(NewsFeed {
                url: unesc_field(p.next()?),
                title: unesc_field(p.next().unwrap_or("")),
            })
        })
        // نفس فحص الإضافة: رابط ببيانات اعتماد أو مسافات
        // مزروع في ملف/حزمة مزامنة لا يُحمَّل ولا يُجلب.
        .filter(|f| valid_http_url(&f.url))
        .collect()
}
pub(crate) fn save_feeds(dir: &Path, feeds: &[NewsFeed]) {
    save_feeds_file(dir, "news-feeds.txt", feeds);
}
pub(crate) fn save_feeds_file(dir: &Path, name: &str, feeds: &[NewsFeed]) {
    let text: String = feeds
        .iter()
        .map(|f| format!("{}\t{}\n", esc_field(&f.url), esc_field(&f.title)))
        .collect();
    write_file(dir, name, &text);
}
pub(crate) fn load_items(dir: &Path) -> Vec<NewsItem> {
    read_file(dir, "news-items.txt")
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            if p.len() < 5 {
                return None;
            }
            Some(NewsItem {
                feed_url: unesc_field(p[0]),
                title: unesc_field(p[1]),
                link: unesc_field(p[2]),
                published: unesc_field(p[3]),
                summary: unesc_field(p[4]),
            })
        })
        // خبر محفوظ برابط داخلي من خلاصة عامة (زرع قديم
        // أو ملف معبث) لا يُعرض؛ رابط نفس مضيف خلاصة
        // محلية يبقى.
        .filter(|it| discovered_url_allowed(&it.feed_url, &it.link))
        .collect()
}
pub(crate) fn save_items(dir: &Path, items: &[NewsItem]) {
    let text: String = items
        .iter()
        .take(500)
        .map(|it| {
            format!(
                "{}\t{}\t{}\t{}\t{}\n",
                esc_field(&it.feed_url),
                esc_field(&it.title),
                esc_field(&it.link),
                esc_field(&it.published),
                esc_field(&it.summary)
            )
        })
        .collect();
    write_file(dir, "news-items.txt", &text);
}
pub(crate) fn merge_items(dir: &Path, new_items: Vec<NewsItem>) -> (usize, usize) {
    let mut items = load_items(dir);
    let mut added = 0;
    for it in new_items {
        if !items.iter().any(|x| x.link == it.link) {
            items.insert(0, it);
            added += 1;
        }
    }
    items.truncate(500);
    let total = items.len();
    save_items(dir, &items);
    (added, total)
}

pub(crate) fn load_playlist(dir: &Path) -> Vec<PlaylistItem> {
    load_playlist_file(dir, "playlist.txt")
}
pub(crate) fn load_playlist_file(dir: &Path, name: &str) -> Vec<PlaylistItem> {
    read_file(dir, name)
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            if p.len() < 5 {
                return None;
            }
            let url = unesc_field(p[1]);
            // نفس فحص الإضافة/الكشف عند التحميل أيضًا:
            // عنصر مزروع في ملف أو حزمة مزامنة برابط فيه
            // بيانات اعتماد/مسافات لا يُعرض ولا يُشغَّل،
            // ونوع غير معروف يُعاد اشتقاقه من الرابط أو
            // يُرفض، ورابط الصفحة بلا query/اعتماد.
            if !valid_http_url(&url) {
                return None;
            }
            let kind = unesc_field(p[2]);
            let kind = if matches!(kind.as_str(), "video" | "audio" | "stream") {
                kind
            } else {
                crate::stage7_core::media_kind_for(&url, "")?.to_string()
            };
            Some(PlaylistItem {
                title: unesc_field(p[0]),
                url,
                kind,
                page_url: sanitize_page_url(&unesc_field(p[3])),
                added_unix: p[4].parse().unwrap_or(0),
            })
        })
        .collect()
}
pub(crate) fn save_playlist(dir: &Path, items: &[PlaylistItem]) {
    save_playlist_file(dir, "playlist.txt", items);
}
pub(crate) fn save_playlist_file(dir: &Path, name: &str, items: &[PlaylistItem]) {
    let text: String = items
        .iter()
        .map(|it| {
            format!(
                "{}\t{}\t{}\t{}\t{}\n",
                esc_field(&it.title),
                esc_field(&it.url),
                esc_field(&it.kind),
                esc_field(&it.page_url),
                it.added_unix
            )
        })
        .collect();
    write_file(dir, name, &text);
}

pub(crate) fn load_chat(dir: &Path) -> Vec<(String, String)> {
    // TEAM12: إعداد تخزين السجل مطفأ = قاعدة السجل لا
    // تُفتح كما الأصل (`kBraveChatStorageEnabled`)؛
    // الملف القائم لا يُحذف ولا يُعرض.
    if config_get(dir, "onyx.ai_chat.storage_enabled") == "0" {
        return Vec::new();
    }
    read_file(dir, "leo-chat.txt")
        .lines()
        .filter_map(|l| {
            let (role, text) = l.split_once('\t')?;
            Some((role.to_string(), unesc_field(text)))
        })
        .collect()
}
pub(crate) fn save_chat(dir: &Path, chat: &[(String, String)]) {
    // بوابة سجل المساعد من كريت ai-chat بافتراضيات الأصل:
    // إن عُطّل السجل لا تُحفظ المحادثة على القرص.
    if !assistant_history_enabled_by_default() {
        write_file(dir, "leo-chat.txt", "");
        return;
    }
    // TEAM12: إعداد المستخدم لتخزين السجل مطفأ = لا
    // كتابة جديدة، والملف القائم يبقى كما هو (الأصل
    // لا يفتح القاعدة ولا يحذفها بإطفاء الإعداد)؛
    // الحذف الصريح بزر مسح المحادثة وحده. مسح صريح
    // بمحادثة فارغة يمرّ دائمًا.
    if !chat.is_empty() && config_get(dir, "onyx.ai_chat.storage_enabled") == "0" {
        return;
    }
    let start = chat.len().saturating_sub(200);
    let text: String = chat[start..]
        .iter()
        .map(|(r, t)| format!("{r}\t{}\n", esc_field(t)))
        .collect();
    write_file(dir, "leo-chat.txt", &text);
}

pub(crate) fn save_article(dir: &Path, a: &Article) {
    let mut text = format!(
        "{}\t{}\t{}\t{}\n",
        esc_field(&a.title),
        esc_field(&a.url),
        a.word_count,
        a.reading_minutes
    );
    for b in &a.blocks {
        let kind = match b.kind {
            BlockKind::Heading(n) => format!("h{n}"),
            BlockKind::Paragraph => "p".into(),
            BlockKind::ListItem => "li".into(),
            BlockKind::Quote => "q".into(),
            BlockKind::Pre => "pre".into(),
        };
        text += &format!("{kind}\t{}\n", esc_field(&b.text));
    }
    write_file(dir, "reader-article.txt", &text);
}
pub(crate) fn load_article(dir: &Path) -> Option<Article> {
    let raw = read_file(dir, "reader-article.txt");
    let mut lines = raw.lines();
    let head: Vec<&str> = lines.next()?.split('\t').collect();
    if head.len() < 4 {
        return None;
    }
    let blocks = lines
        .filter_map(|l| {
            let (kind, text) = l.split_once('\t')?;
            let kind = match kind {
                "h1" => BlockKind::Heading(1),
                "h2" => BlockKind::Heading(2),
                "h3" => BlockKind::Heading(3),
                "h4" => BlockKind::Heading(4),
                "h5" => BlockKind::Heading(5),
                "h6" => BlockKind::Heading(6),
                "li" => BlockKind::ListItem,
                "q" => BlockKind::Quote,
                "pre" => BlockKind::Pre,
                _ => BlockKind::Paragraph,
            };
            Some(ArticleBlock {
                kind,
                text: unesc_field(text),
            })
        })
        .collect();
    Some(Article {
        title: unesc_field(head[0]),
        url: unesc_field(head[1]),
        word_count: head[2].parse().unwrap_or(0),
        reading_minutes: head[3].parse().unwrap_or(1),
        blocks,
    })
}
