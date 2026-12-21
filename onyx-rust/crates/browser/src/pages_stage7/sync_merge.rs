use super::*;

/// سطر يحمل رابط فعل داخلي (بأي تنكر ترميز) لا يدخل
/// حزمة مزامنة ولا يخرج منها: رابط فعل قد يحمل كلمة
/// سر مزامنة/مفتاح خدمة/نصًا في query، والحزمة
/// المشفرة لا مبرر لنقل سر لبروفايل آخر ولا لإعادة
/// حفظه أصلًا. الفحص بعد فك ترميز محدود متكرر حتى
/// لا يمر `onyx%253A%252F%252Fsync%253Fpassphrase%253D`.
pub(crate) fn line_has_internal_secret(line: &str) -> bool {
    percent_decode_bounded(line)
        .to_ascii_lowercase()
        .contains("onyx://")
}

/// تنقية قسم مزامنة قبل التصدير وبعد فك الاستيراد:
/// أسطر الأفعال الداخلية تُحذف، روابط الإشارات/السجل
/// http/https فقط بلا اعتماد وبلا بارامترات أسرار،
/// وروابط Playlist/الأخبار بفحص الإضافة ورابط صفحة
/// بلا query. `external` (استيراد حزمة من خارج هذا
/// البروفايل) يضيف حجب العناوين الداخلية لما سيُجلب/
/// يُشغَّل (REV3-23)؛ تصدير المستخدم لعنصره المحلي
/// اليدوي يبقى ممكنًا لكن استيراده في بروفايل آخر
/// سيرفضه، وهذا معلن في وثيقة الفريق.
pub(crate) fn sanitize_sync_section(name: &str, content: &str, external: bool) -> String {
    let mut out: Vec<String> = Vec::new();
    for line in content.lines() {
        if line.is_empty() || line_has_internal_secret(line) {
            continue;
        }
        match name {
            "playlist" => {
                let p: Vec<&str> = line.split('\t').collect();
                if p.len() < 5 {
                    continue;
                }
                let url = unesc_field(p[1]);
                if !valid_http_url(&url) || (external && !discovered_url_allowed("", &url)) {
                    continue;
                }
                let kind = unesc_field(p[2]);
                let kind = if matches!(kind.as_str(), "video" | "audio" | "stream") {
                    kind
                } else if let Some(k) = crate::stage7_core::media_kind_for(&url, "") {
                    k.to_string()
                } else {
                    continue;
                };
                out.push(format!(
                    "{}\t{}\t{}\t{}\t{}",
                    p[0],
                    p[1],
                    esc_field(&kind),
                    esc_field(&sanitize_page_url(&unesc_field(p[3]))),
                    p[4]
                ));
            }
            "news-feeds" => {
                let url = unesc_field(line.split('\t').next().unwrap_or(""));
                if valid_http_url(&url) && (!external || discovered_url_allowed("", &url)) {
                    out.push(line.to_string());
                }
            }
            "bookmarks" => {
                // صيغة الإشارات: عنوان \t رابط \t مجلد \t وقت
                let p: Vec<&str> = line.split('\t').collect();
                if p.len() < 2 {
                    continue;
                }
                let url = strip_secret_query_params(&normalize_http_url_scheme(p[1]));
                if valid_http_url(&url) {
                    let mut fields: Vec<String> = p.iter().map(|f| f.to_string()).collect();
                    fields[1] = url;
                    out.push(fields.join("\t"));
                }
            }
            "history" => {
                // صيغة السجل: رابط \t عنوان \t وقت (أو
                // وقت \t رابط \t عنوان في ملفات قديمة؛
                // الرابط هو الحقل http/https أينما كان).
                let p: Vec<&str> = line.split('\t').collect();
                let Some(url_idx) = p.iter().position(|f| {
                    let lower = f.to_ascii_lowercase();
                    lower.starts_with("http://") || lower.starts_with("https://")
                }) else {
                    continue;
                };
                let url = strip_secret_query_params(&normalize_http_url_scheme(p[url_idx]));
                if valid_http_url(&url) {
                    let mut fields: Vec<String> = p.iter().map(|f| f.to_string()).collect();
                    fields[url_idx] = url;
                    out.push(fields.join("\t"));
                }
            }
            _ => {}
        }
    }
    if out.is_empty() {
        String::new()
    } else {
        format!("{}\n", out.join("\n"))
    }
}

pub(crate) fn merge_sync_payload(
    dir: &Path,
    payload: &str,
) -> Result<(usize, usize, usize, usize), String> {
    let mut counts = (0, 0, 0, 0);
    // حمولة مقطوعة/مكررة/بقسم غير مسموح ترفض كلها
    // قبل أي دمج، لا دمج جزئي يبدو ناجحًا.
    for (name, content) in parse_sync_payload(payload)? {
        let content = sanitize_sync_section(&name, &content, true);
        match name.as_str() {
            "bookmarks" => {
                let mut store = BookmarkStore::parse(&read_file(dir, "bookmarks.txt"));
                for b in BookmarkStore::parse(&content).items {
                    if store.add(b) {
                        counts.0 += 1;
                    }
                }
                write_file(dir, "bookmarks.txt", &store.serialize());
            }
            "history" => {
                // TEAM7-INTEGRATION: تحميل حالي ووارد مقصوصان
                // باحتفاظ البروفايل عبر LinkRuntime، لا خام.
                let mut store = crate::integration::load_history_retained(dir);
                for r in crate::integration::prune_history_records(&content, dir) {
                    if !store
                        .records
                        .iter()
                        .any(|x| x.url == r.url && x.visited_unix == r.visited_unix)
                    {
                        store.records.push(r);
                        counts.1 += 1;
                    }
                }
                store.records.sort_by_key(|r| r.visited_unix);
                write_file(dir, "history.txt", &store.serialize());
            }
            "playlist" => {
                let mut items = load_playlist(dir);
                // محتوى القسم بصيغة playlist.txt نفسها
                let tmp_items: Vec<PlaylistItem> = content
                    .lines()
                    .filter_map(|l| {
                        let p: Vec<&str> = l.split('\t').collect();
                        if p.len() < 5 {
                            return None;
                        }
                        Some(PlaylistItem {
                            title: unesc_field(p[0]),
                            url: unesc_field(p[1]),
                            kind: unesc_field(p[2]),
                            page_url: unesc_field(p[3]),
                            added_unix: p[4].parse().unwrap_or(0),
                        })
                    })
                    .collect();
                for it in tmp_items {
                    if discovered_url_allowed("", &it.url) && !items.iter().any(|x| x.url == it.url)
                    {
                        items.push(it);
                        counts.2 += 1;
                    }
                }
                save_playlist(dir, &items);
            }
            // بند 40: أخبار ملغاة، اكتشاف خلاصات لا يُحفظ.
            "news-feeds" => {}
            "news-feeds-cancelled" => {
                let mut feeds = load_feeds(dir);
                for line in content.lines() {
                    let mut p = line.split('\t');
                    let url = unesc_field(p.next().unwrap_or(""));
                    let title = unesc_field(p.next().unwrap_or(""));
                    if discovered_url_allowed("", &url) && !feeds.iter().any(|f| f.url == url) {
                        feeds.push(NewsFeed { url, title });
                        counts.3 += 1;
                    }
                }
                save_feeds(dir, &feeds);
            }
            _ => {}
        }
    }
    Ok(counts)
}
