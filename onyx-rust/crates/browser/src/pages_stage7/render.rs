use super::*;

// ---------- الصفحات ----------

pub fn render_page(page: &str, dir: &Path, query: &str) -> String {
    let private = is_private(query);
    match page {
        "reader" => reader_page(dir, private),
        "translate" => translate_page(dir, private),
        "news" => news_page(dir, private),
        "playlist" => playlist_page(dir, private, query),
        "leo" => leo_page(dir, private),
        "sync" => sync_page(dir, private),
        "tor" => tor_page(dir, private),
        "rewards" => rewards_page(dir, private),
        "services" => services_page(dir, private, query),
        "host-surfaces" => host_surfaces_page(dir, private),
        "search" => search_page(dir, private, query),
        // TEAM16: صفحتا Talk/حساب مخصصتان ببواباتهما
        // وقراراتهما، لا تفصيل خدمات وحده.
        "talk" => talk_page(dir, private),
        "account" => account_page(dir, private),
        "newtab" => newtab_page(dir, private),
        _ => shell(dir, "مرحلة 7", private, "<p>صفحة غير معروفة.</p>"),
    }
}

/// قراءة تفضيل قراءة بمفتاح الأصل من كريت speedreader،
/// مع سقوط لمفتاح shell القديم حتى لا تضيع تفضيلات
/// محفوظة قبل الربط؛ الكتابة بالمفتاح الأصلي فقط.
pub(crate) fn reader_pref_get(dir: &Path, original_key: &str, legacy_key: &str) -> String {
    let value = config_get(dir, original_key);
    if value.is_empty() {
        config_get(dir, legacy_key)
    } else {
        value
    }
}

/// بحث ONYX (SPEC بنود 25/26/39): مقابلنا الخاص لا
/// نقطة Brave، ولا اقتراحات بحث إطلاقًا — لا بطاقة
/// إعدادات اقتراحات ولا أفعالها ولا خدمة/خوادم لها.
/// خدمة البحث الشبكية عندنا غير منشورة بعد، فالصفحة
/// بوابة صريحة: نتائج محلية من سجل/إشارات هذا المجلد
/// وحده (خاصة لا ترى العادية)، ولا استعلام يُرسل لأي
/// جهة قبل Enter؛ المحركات الخارجية روابط اختيار
/// صريح ينقرها المستخدم بنفسه.
pub(crate) fn search_page(dir: &Path, private: bool, query: &str) -> String {
    let params = parse_query(query);
    let q = params.get("q").cloned().unwrap_or_default();
    let needle = q.trim().to_lowercase();
    let mut local = String::new();
    if !needle.is_empty() {
        let mut hits = 0;
        for line in read_file(dir, "history.txt").lines().rev() {
            let mut parts = line.splitn(3, '\t');
            let _ts = parts.next();
            let (Some(url), title) = (parts.next(), parts.next().unwrap_or("")) else {
                continue;
            };
            if url.to_lowercase().contains(&needle) || title.to_lowercase().contains(&needle) {
                local += &format!(
                    "<div class=row><a href=\"{}\">{}</a><br><span class=muted>{}</span></div>",
                    esc(url),
                    esc(if title.is_empty() { url } else { title }),
                    esc(url)
                );
                hits += 1;
                if hits >= 20 {
                    break;
                }
            }
        }
        for line in read_file(dir, "bookmarks.txt").lines() {
            let mut parts = line.split('\t');
            let (Some(title), Some(url)) = (parts.next(), parts.next()) else {
                continue;
            };
            if url.to_lowercase().contains(&needle) || title.to_lowercase().contains(&needle) {
                local += &format!(
                    "<div class=row>★ <a href=\"{}\">{}</a><br><span class=muted>{}</span></div>",
                    esc(url),
                    esc(title),
                    esc(url)
                );
                hits += 1;
                if hits >= 40 {
                    break;
                }
            }
        }
        if hits == 0 {
            local = "<p class=muted>لا نتائج محلية في السجل والإشارات.</p>".into();
        }
    }
    // FIX-A: الصفحة احتياط فقط (المضيف يحوّل
    // onyx://search?q= لمحرك البحث المختار مباشرة).
    // إن عُرف المحرك المختار من بروفايل هذا المجلد
    // فهو الإجراء الأساسي الوحيد؛ وإلا روابط اختيار
    // صريح. عمود سائل متجاوب لا بطاقات بعرض النافذة.
    let chosen = read_file(dir, "profile.txt")
        .lines()
        .find_map(|l| l.strip_prefix("search_engine="))
        .unwrap_or("")
        .trim()
        .to_string();
    let (engine_name, engine_action) = match chosen.as_str() {
        "duckduckgo" => ("DuckDuckGo", "https://duckduckgo.com/"),
        "google" => ("Google", "https://www.google.com/search"),
        "bing" => ("Bing", "https://www.bing.com/search"),
        _ => ("", "onyx://search"),
    };
    let enc = url_encode(&q);
    let primary = if !engine_name.is_empty() && !q.trim().is_empty() {
        format!(
            "<p><a href=\"{engine_action}?q={enc}\"><strong>ابحث بـ{engine_name} عن «{}»</strong></a></p>",
            esc(q.trim())
        )
    } else if engine_name.is_empty() {
        format!(
            "<p>ابحث خارجيًا باختيارك الصريح: \
             <a href=\"https://duckduckgo.com/?q={enc}\">DuckDuckGo</a> · \
             <a href=\"https://www.google.com/search?q={enc}\">Google</a> · \
             <a href=\"https://www.bing.com/search?q={enc}\">Bing</a></p>"
        )
    } else {
        String::new()
    };
    let placeholder = if engine_name.is_empty() {
        "ابحث".to_string()
    } else {
        format!("ابحث بـ{engine_name}")
    };
    let body = format!(
        "<style>.search-wrap{{width:min(680px,100%);margin:0 auto}}\
         .search-wrap form{{display:flex;gap:8px;flex-wrap:wrap}}\
         .search-wrap input[name=q]{{flex:1 1 min(320px,100%);min-width:0;box-sizing:border-box}}\
         .search-wrap .row{{overflow-wrap:anywhere;padding:8px 0}}\
         @media (max-width:640px){{.search-wrap form button{{flex:1 1 100%}}}}\
         @media (min-width:1600px){{.search-wrap{{width:min(760px,92vw)}}}}</style>\
         <div class=search-wrap><div class=card>\
         <form method=get action=\"{engine_action}\" role=search>\
         <input name=q type=search value=\"{}\" placeholder=\"{placeholder}\"> \
         <button>بحث</button></form>{primary}\
         <p class=warn>خدمة بحث ONYX الشبكية غير منشورة بعد؛ النتائج أدناه محلية من جهازك فقط.</p>\
         <p class=muted>غيّر محرك البحث المختار من <a href=\"onyx://settings\">الإعدادات</a>.</p></div>{local}</div>",
        esc(&q)
    );
    shell(dir, "بحث ONYX", private, &body)
}

pub(crate) fn reader_page(dir: &Path, private: bool) -> String {
    let font: u32 = reader_pref_get(dir, READER_PREF_FONT_SIZE, "reader_font")
        .parse()
        .unwrap_or(18);
    let font = font.clamp(14, 26);
    let width: u32 = reader_pref_get(dir, READER_PREF_COLUMN_WIDTH, "reader_width")
        .parse()
        .unwrap_or(760);
    let width = width.clamp(480, 1100);
    let theme = reader_pref_get(dir, READER_PREF_THEME, "reader_theme");
    let (bg, fg) = match theme.as_str() {
        "light" => ("#ffffff", "#111111"),
        "sepia" => ("#f4ecd8", "#433422"),
        _ => ("#111114", "#f5f5f7"),
    };
    let prefs = format!(
        "<div class=card><form method=get action=\"onyx://reader\">\
         <input type=hidden name=action value=set-prefs>\
         <label>حجم الخط <input name=font type=number min=14 max=26 value={font}></label> \
         <label>عرض العمود <input name=width type=number min=480 max=1100 step=20 value={width}></label> \
         <label>السمة <select name=theme>\
         <option value=dark{}>داكنة</option><option value=light{}>فاتحة</option>\
         <option value=sepia{}>ورقية</option></select></label> \
         <button>حفظ</button></form>\
         <p class=muted>افتح مقالًا ثم اختر «وضع القراءة» من القائمة الرئيسية؛ الاستخراج محلي من الصفحة نفسها بلا خادم.</p></div>",
        if theme == "dark" || theme.is_empty() { " selected" } else { "" },
        if theme == "light" { " selected" } else { "" },
        if theme == "sepia" { " selected" } else { "" },
    );
    let Some(a) = load_article(dir) else {
        return shell(
            dir,
            "وضع القراءة Speedreader",
            private,
            &format!("{prefs}<p>لا مقال مستخرج بعد.</p>"),
        );
    };
    let mut body = String::new();
    for b in &a.blocks {
        body += &match b.kind {
            // إزاحة مستوى واحد تحت عنوان الصفحة، بسقف h6.
            BlockKind::Heading(n) => {
                let tag = format!("h{}", (n + 1).min(6));
                format!("<{tag}>{}</{tag}>", esc(&b.text))
            }
            BlockKind::Paragraph => format!("<p>{}</p>", esc(&b.text)),
            BlockKind::ListItem => format!("<li>{}</li>", esc(&b.text)),
            BlockKind::Quote => format!("<blockquote>{}</blockquote>", esc(&b.text)),
            BlockKind::Pre => format!("<pre>{}</pre>", esc(&b.text)),
        };
    }
    let readable_note = if a.is_readable() {
        String::new()
    } else {
        "<p class=warn>تنبيه: نص هذه الصفحة قصير؛ قد لا تكون مقالًا قابلًا للقراءة.</p>".into()
    };
    // تلميح رابط الأصل (كريت speedreader) إشارة فقط؛
    // حكم النص المستخرج أعلاه هو المعروض للمستخدم.
    let hint_note = if url_looks_readable_hint(&a.url) {
        "<p class=muted>رابط الصفحة نفسه يبدو رابط مقال (تلميح Speedreader الأصلي).</p>"
    } else {
        ""
    };
    shell(
        dir,
        "وضع القراءة Speedreader",
        private,
        &format!(
            "{prefs}{readable_note}{hint_note}<article style=\"background:{bg};color:{fg};\
             max-width:{width}px;margin:0 auto;padding:28px;border-radius:16px;\
             font-size:{font}px;line-height:1.9\"><h2>{}</h2>\
             <p class=muted>{} كلمة · نحو {} دقيقة قراءة · <code>{}</code></p>{body}</article>",
            esc(&a.title),
            a.word_count,
            a.reading_minutes,
            esc(&a.url)
        ),
    )
}
