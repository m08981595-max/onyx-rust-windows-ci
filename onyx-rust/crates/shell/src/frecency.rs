//! اختصارات NTP «الأكثر زيارة» (frecency) فوق تاريخ
//! البروفايل المحلي وحده — CORE-NTP-FRECENCY.
//!
//! دراسة الأصل (بند 23، من `reference/brave-core` نفسه):
//! Brave لا يحسب الترتيب في brave-core؛ يفوّض Chromium
//! (`ntp_tiles::MostVisitedSites` عبر
//! `ChromeMostVisitedSitesFactory` في
//! `browser/ui/webui/new_tab_page/top_sites_message_handler.cc`)
//! بوضعين: مفضلة يدوية (`kNtpCustomLinksVisible=true`)
//! أو الأكثر زيارة (افتراضي سطح المكتب الطازج:
//! `brave_profile_prefs.cc` يضبطها `false`)، وإظهار
//! بمفتاح `kNtpShortcutsVisible`، وسقف مراقبة
//! `kMaxNumMostVisited=12` (و`kTopSitesNumber=12` سطح
//! مكتب في باتش `top_sites_constants.h`)، وحذف بلاطة
//! الأكثر زيارة = قائمة حجب (`AddOrRemoveBlockedUrl`)
//! لا حذف تاريخ، وإضافة/تحرير في وضع الأكثر زيارة
//! يقلب للمفضلة، وبروفايل OTR/private بلا
//! MostVisitedSites أصلًا (`nullptr`) فلا بلاطات.
//! صيغة نقاط Chromium نفسها ليست في شجرة brave-core
//! المرجعية، فلا تُنسخ من الذاكرة ولا تُدّعى؛ الترتيب
//! هنا قرارنا الحتمي الموثق فوق بياناتنا المحلية:
//!
//! - المصدر: أسطر `history.txt` (`epoch\turl\ttitle`)
//!   كما يكتبها المضيف؛ لا خدمة ولا endpoint ولا
//!   إشارات (الإشارات عندنا هي قائمة المفضلة اليدوية
//!   نفسها، فوضع المفضلة يغطيها).
//! - التجميع بالموقع (scheme+host+port) لا بالرابط
//!   الكامل حتى لا تتفتت زيارات موقع واحد على مساراته؛
//!   رابط العرض هو الأكثر زيارة داخل الموقع (وعند
//!   التعادل الأحدث)، وعنوانه أحدث عنوان غير فارغ له،
//!   وبلا عنوان يظهر المضيف (كما `OnURLsAvailable`
//!   في الأصل: عنوان فارغ = الرابط/المضيف).
//! - النقاط: كل زيارة بوزن حداثة — ≤يوم 100، ≤٧ أيام
//!   70، ≤٣٠ يومًا 40، ≤٩٠ يومًا 20، أقدم 5. طابع
//!   مستقبلي يُثبَّت عمره عند صفر (انحراف ساعة لا
//!   يرفع موقعًا فوق وزنه الأقصى). التعادل: آخر زيارة
//!   أحدث، ثم عدد زيارات أكبر، ثم مفتاح الموقع
//!   أبجديًا — ترتيب كلي حتمي بلا عشوائية ولا وقت
//!   جدار داخل المقارنة.
//! - الاستبعادات: غير http/https (داخلي/خطير:
//!   onyx/about/data/javascript/file/chrome… كلها
//!   خارج قائمة السماح)، userinfo في السلطة، مضيف
//!   فارغ أو بأحرف غير صالحة، منفذ غير رقمي، فراغات/
//!   تحكم/اقتباس في الرابط، أسطر فاسدة (بلا طابع
//!   صالح موجب)، ومواقع قائمة الحجب (بالمضيف: حجب
//!   بلاطة يخفي موقعها كله لا مسارًا واحدًا — انحراف
//!   موثق عن حجب الرابط الدقيق في الأصل لأن تجميعنا
//!   بالموقع).
//! - الحدود: 12 بلاطة كحد أقصى (سقف الأصل أعلاه)،
//!   وآخر 50 ألف سطر تاريخ تُعالج (حد أداء معلن؛
//!   الأقدم من ذلك لا يرفع موقعًا اليوم).
//! - private لا يصل هنا أصلًا: المضيف لا يقرأ
//!   `history.txt` ولا يستدعي هذا القرار لنافذة خاصة،
//!   والتسجيل نفسه محظور في الخاصة قبل ذلك.

use std::collections::BTreeMap;

/// سقف بلاطات الأكثر زيارة كما الأصل (12 سطح مكتب).
pub const MAX_FRECENCY_TILES: usize = 12;
/// حد أسطر التاريخ المعالجة (الأحدث) — حد أداء معلن.
pub const MAX_HISTORY_LINES: usize = 50_000;
const DAY: i64 = 86_400;

/// بلاطة موقع واحد مرتبة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrecencyTile {
    pub title: String,
    pub url: String,
    pub score: i64,
    pub visits: usize,
    pub last_visit: i64,
}

fn recency_weight(age_secs: i64) -> i64 {
    let age = age_secs.max(0);
    if age <= DAY {
        100
    } else if age <= 7 * DAY {
        70
    } else if age <= 30 * DAY {
        40
    } else if age <= 90 * DAY {
        20
    } else {
        5
    }
}

/// يفكك رابطًا مسموحًا إلى (مفتاح موقع، مضيف عرض) أو
/// `None` لأي مستبعد: مخطط غير http/https، userinfo،
/// مضيف فارغ/فاسد، منفذ غير رقمي، أحرف خطرة.
fn site_key(url: &str) -> Option<(String, String)> {
    if url.is_empty()
        || url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '"' | '<' | '>' | '\\'))
    {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None; // userinfo مرفوض كليًا لا يُنزع صامتًا هنا
    }
    let (host, port) = if let Some(close) = authority.strip_prefix('[') {
        let (h, tail) = close.split_once(']')?;
        let p = match tail.strip_prefix(':') {
            Some(p) => Some(p),
            None if tail.is_empty() => None,
            None => return None,
        };
        (format!("[{}]", h.to_ascii_lowercase()), p)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_ascii_lowercase(), Some(p)),
            None => (authority.to_ascii_lowercase(), None),
        }
    };
    let host_bare = host.trim_matches(['[', ']']);
    if host_bare.is_empty()
        || !host_bare
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_'))
        || host_bare.starts_with(['.', '-'])
        || host_bare.ends_with(['.', '-'])
        || host_bare.contains("..")
    {
        return None;
    }
    let port_suffix = match port {
        None => String::new(),
        Some(p) => {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let n: u32 = p.parse().ok()?;
            if n == 0 || n > 65_535 {
                return None;
            }
            // المنفذ الافتراضي لا يفرّق موقعًا عن نفسه.
            if (scheme == "http" && n == 80) || (scheme == "https" && n == 443) {
                String::new()
            } else {
                format!(":{n}")
            }
        }
    };
    Some((format!("{scheme}://{host}{port_suffix}"), host))
}

#[derive(Default)]
struct SiteAgg {
    score: i64,
    visits: usize,
    last_visit: i64,
    // رابط العرض: الأكثر زيارة داخل الموقع، تعادلًا الأحدث.
    url_visits: BTreeMap<String, (usize, i64)>,
    // أحدث عنوان غير فارغ لكل رابط.
    url_title: BTreeMap<String, (i64, String)>,
}

/// يرتب بلاطات الأكثر زيارة من نص `history.txt` وقائمة
/// روابط محجوبة (سطر لكل رابط) عند لحظة `now_unix`.
/// حتمي كليًا: نفس المدخلات = نفس الترتيب دائمًا.
#[must_use]
pub fn frecency_tiles(
    history_text: &str,
    blocked_text: &str,
    now_unix: i64,
    limit: usize,
) -> Vec<FrecencyTile> {
    let limit = limit.min(MAX_FRECENCY_TILES);
    if limit == 0 {
        return Vec::new();
    }
    let blocked_hosts: Vec<String> = blocked_text
        .lines()
        .filter_map(|l| site_key(l.trim()))
        .map(|(key, _)| key)
        .collect();
    let lines: Vec<&str> = history_text.lines().collect();
    let start = lines.len().saturating_sub(MAX_HISTORY_LINES);
    let mut sites: BTreeMap<String, SiteAgg> = BTreeMap::new();
    let mut hosts: BTreeMap<String, String> = BTreeMap::new();
    for line in &lines[start..] {
        let mut f = line.splitn(3, '\t');
        let (Some(ts_raw), Some(url), title) = (f.next(), f.next(), f.next()) else {
            continue;
        };
        let Ok(ts) = ts_raw.trim().parse::<i64>() else {
            continue;
        };
        if ts <= 0 {
            continue;
        }
        let Some((key, host)) = site_key(url.trim()) else {
            continue;
        };
        if blocked_hosts.contains(&key) {
            continue;
        }
        let agg = sites.entry(key.clone()).or_default();
        hosts.entry(key).or_insert(host);
        agg.score += recency_weight(now_unix.saturating_sub(ts));
        agg.visits += 1;
        agg.last_visit = agg.last_visit.max(ts);
        let uv = agg
            .url_visits
            .entry(url.trim().to_string())
            .or_insert((0, 0));
        uv.0 += 1;
        uv.1 = uv.1.max(ts);
        let title = title.unwrap_or("").trim();
        if !title.is_empty() {
            let slot = agg
                .url_title
                .entry(url.trim().to_string())
                .or_insert((0, String::new()));
            if ts >= slot.0 {
                slot.0 = ts;
                slot.1 = title
                    .chars()
                    .map(|c| {
                        if matches!(c, '\t' | '\n' | '\r') {
                            ' '
                        } else {
                            c
                        }
                    })
                    .take(80)
                    .collect();
            }
        }
    }
    let mut tiles: Vec<(String, FrecencyTile)> = sites
        .into_iter()
        .map(|(key, agg)| {
            // رابط العرض: زيارات أكثر، ثم أحدث، ثم أبجدي.
            let mut urls: Vec<(&String, &(usize, i64))> = agg.url_visits.iter().collect();
            urls.sort_by(|a, b| {
                b.1 .0
                    .cmp(&a.1 .0)
                    .then(b.1 .1.cmp(&a.1 .1))
                    .then(a.0.cmp(b.0))
            });
            let url = urls.first().map(|(u, _)| (*u).clone()).unwrap_or_default();
            let title = agg
                .url_title
                .get(&url)
                .map(|(_, t)| t.clone())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| hosts.get(&key).cloned().unwrap_or_default());
            (
                key,
                FrecencyTile {
                    title,
                    url,
                    score: agg.score,
                    visits: agg.visits,
                    last_visit: agg.last_visit,
                },
            )
        })
        .collect();
    tiles.sort_by(|a, b| {
        b.1.score
            .cmp(&a.1.score)
            .then(b.1.last_visit.cmp(&a.1.last_visit))
            .then(b.1.visits.cmp(&a.1.visits))
            .then(a.0.cmp(&b.0))
    });
    tiles.truncate(limit);
    tiles.into_iter().map(|(_, t)| t).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn line(age_days: i64, url: &str, title: &str) -> String {
        format!("{}\t{}\t{}", NOW - age_days * DAY, url, title)
    }

    #[test]
    fn frequency_beats_single_recent_and_recency_breaks() {
        // موقع متكرر قبل أسبوع (5×70=350) يسبق زيارة
        // واحدة اليوم (100)؛ ومتساويا النقاط الأحدث أولًا.
        let mut h = String::new();
        for _ in 0..5 {
            h.push_str(&line(6, "https://freq.example/", "Freq"));
            h.push('\n');
        }
        h.push_str(&line(0, "https://once.example/", "Once"));
        h.push('\n');
        h.push_str(&line(2, "https://aaa.example/", "Aaa"));
        h.push('\n');
        h.push_str(&line(1, "https://zzz.example/", "Zzz"));
        let tiles = frecency_tiles(&h, "", NOW, 12);
        let urls: Vec<&str> = tiles.iter().map(|t| t.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://freq.example/",
                "https://once.example/",
                "https://zzz.example/",
                "https://aaa.example/"
            ]
        );
        assert_eq!(tiles[0].score, 350);
        assert_eq!(tiles[0].visits, 5);
    }

    #[test]
    fn deterministic_tie_break_by_site_key() {
        let h = format!(
            "{}\n{}\n",
            line(0, "https://b.example/", "B"),
            line(0, "https://a.example/", "A")
        );
        let t1 = frecency_tiles(&h, "", NOW, 12);
        let t2 = frecency_tiles(&h, "", NOW, 12);
        assert_eq!(t1, t2);
        assert_eq!(t1[0].url, "https://a.example/");
    }

    #[test]
    fn groups_paths_by_site_and_picks_most_visited_url() {
        let h = format!(
            "{}\n{}\n{}\n{}\n",
            line(0, "https://video.example/watch?v=1", "One"),
            line(0, "https://video.example/watch?v=1", "One newer"),
            line(0, "https://video.example/", "Home"),
            line(0, "https://other.example/", "Other")
        );
        let tiles = frecency_tiles(&h, "", NOW, 12);
        assert_eq!(tiles.len(), 2);
        assert_eq!(tiles[0].url, "https://video.example/watch?v=1");
        assert_eq!(tiles[0].title, "One newer");
        assert_eq!(tiles[0].visits, 3);
    }

    #[test]
    fn excludes_internal_dangerous_userinfo_and_corrupt() {
        let bad = [
            "onyx://settings",
            "about:blank",
            "data:text/html,hi",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "chrome://settings",
            "https://user:pass@evil.example/",
            "https://user@evil.example/",
            "https:///no-host",
            "https://exa mple.com/",
            "https://example.com:99999/",
            "https://example.com:abc/",
            "ftp://files.example/",
            "",
        ];
        let mut h = String::new();
        for u in bad {
            h.push_str(&line(0, u, "Bad"));
            h.push('\n');
        }
        h.push_str("not-a-ts\thttps://corrupt.example/\tX\n");
        h.push_str(&format!("0\thttps://zero.example/\tX\n"));
        h.push_str(&format!("-5\thttps://neg.example/\tX\n"));
        h.push_str("https://legacy.example/\n"); // سطر رابط وحده بلا طابع
        h.push_str(&line(0, "https://good.example/", "Good"));
        let tiles = frecency_tiles(&h, "", NOW, 12);
        assert_eq!(tiles.len(), 1, "{tiles:?}");
        assert_eq!(tiles[0].url, "https://good.example/");
    }

    #[test]
    fn blocked_site_hidden_by_host_and_limit_capped() {
        let mut h = String::new();
        for i in 0..20 {
            h.push_str(&line(0, &format!("https://s{i:02}.example/"), "S"));
            h.push('\n');
        }
        let tiles = frecency_tiles(&h, "https://s00.example/other\n", NOW, 99);
        assert_eq!(tiles.len(), MAX_FRECENCY_TILES);
        assert!(tiles.iter().all(|t| !t.url.contains("s00.example")));
        assert!(frecency_tiles(&h, "", NOW, 0).is_empty());
    }

    #[test]
    fn future_timestamp_clamped_and_title_fallback_host() {
        let h = format!(
            "{}\t{}\t\n{}\n",
            NOW + 365 * DAY,
            "https://future.example/",
            line(0, "https://today.example/", "Today")
        );
        let tiles = frecency_tiles(&h, "", NOW, 12);
        // كلاهما 100؛ المستقبلي آخر زيارة أكبر فيتقدم
        // بلا وزن فوق الأقصى، وعنوانه الفارغ = المضيف.
        assert_eq!(tiles[0].score, 100);
        assert_eq!(tiles[0].title, "future.example");
        assert_eq!(tiles[1].score, 100);
    }

    #[test]
    fn old_visits_weigh_less_than_recent() {
        let mut h = String::new();
        for _ in 0..10 {
            h.push_str(&line(200, "https://old.example/", "Old"));
            h.push('\n');
        }
        h.push_str(&line(0, "https://new.example/", "New"));
        let tiles = frecency_tiles(&h, "", NOW, 12);
        assert_eq!(tiles[0].url, "https://new.example/"); // 100 > 10×5
        assert_eq!(tiles[1].score, 50);
    }

    #[test]
    fn default_port_and_case_normalized() {
        let h = format!(
            "{}\n{}\n",
            line(0, "HTTPS://Example.COM:443/a", "A"),
            line(0, "https://example.com/b", "B")
        );
        let tiles = frecency_tiles(&h, "", NOW, 12);
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].visits, 2);
    }
}
