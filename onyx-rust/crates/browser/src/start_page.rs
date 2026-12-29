//! صفحة البداية (تبويب جديد) — نسخة أخوها من الصورة
//! المعتمدة (TEAM18/TEAM19): خلفية ساحل جوي فوتوغرافية
//! مولَّدة أقرب لمرجع Brave (assets/ntp-coast-aerial.jpg، مصدرها
//! وتدرجها في assets/make-ntp-background.py؛ لا نسخ من
//! الصورة المعتمدة ولا أصل طرف ثالث)، ساعة/تحية، بحث،
//! اختصارات YouTube/GitHub/Wikipedia/X + إضافة، إحصاء
//! سفلي، شرائح تخصيص/ساعة/اختصارات/حجب/خلفية تالية،
//! Talk، وشعار ONYX RUST. الهوية كلها لنا: لا اسم
//! متصفح/محرك آخر في الواجهة، وأيقونة التبويب هي
//! علامتنا المعتمدة (assets/onyx-rust-icon-32.png
//! مضمَّنة data URI). القياسات/الألوان مقاسة من الصورة
//! المعتمدة 1344×756 (سطح NTP ‏1344×666 بعد شريط
//! المتصفح) — التفاصيل في docs/TEAM18-MIRROR-NTP-AR.md.
//! القيم الوظيفية (ساعة/إحصاء) يمدها المستدعي؛ بلا
//! ساعة لا تُخترع ساعة وهمية بل يختفي widget الساعة.

use crate::theme;

/// اختصار في صفحة البداية وشريط الإشارات.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub title: &'static str,
    pub url: &'static str,
}

/// اختصارات افتراضية عامة؛ التخصيص والتزامن لاحقًا.
pub const DEFAULT_SHORTCUTS: [Shortcut; 6] = [
    Shortcut {
        title: "Search",
        url: "onyx://search",
    },
    Shortcut {
        title: "YouTube",
        url: "https://www.youtube.com",
    },
    Shortcut {
        title: "Wikipedia",
        url: "https://ar.wikipedia.org",
    },
    Shortcut {
        title: "GitHub",
        url: "https://github.com",
    },
    Shortcut {
        title: "Settings",
        url: "onyx://settings",
    },
    Shortcut {
        title: "Bookmarks",
        url: "onyx://bookmarks",
    },
];

/// اختصارات NTP كما في الصورة المعتمدة (RTL: الأول
/// عند بداية الاتجاه/اليمين): YouTube ثم GitHub ثم
/// Wikipedia ثم X، وبلاطة «إضافة اختصار» تُلحق أخيرًا.
/// حروف فقط بلا شعارات شركات (لا أصول محمية).
pub const NTP_SHORTCUTS: [Shortcut; 4] = [
    Shortcut {
        title: "YouTube",
        url: "https://www.youtube.com",
    },
    Shortcut {
        title: "GitHub",
        url: "https://github.com",
    },
    Shortcut {
        title: "Wikipedia",
        url: "https://ar.wikipedia.org",
    },
    Shortcut {
        title: "X",
        url: "https://x.com",
    },
];

/// أيقونة التبويب: علامتنا المعتمدة 32px مضمَّنة
/// (المصدر assets/onyx-rust-icon-32.png).
pub(crate) const FAVICON_PNG_B64: &str = concat!(
    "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",
    "elXUAAAAAElFTkSuQmCC",
);

/// ظهور widgets صفحة البداية (تخصيص: ساعة/اختصارات/
/// إحصاء/تخصيص تُطفأ وتُشعل؛ Talk بقرار
/// `brave.new_tab_page.show_together` عند المستدعي).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NtpWidgets {
    pub clock: bool,
    pub shortcuts: bool,
    pub stats: bool,
    pub customize: bool,
    pub talk: bool,
}

impl Default for NtpWidgets {
    fn default() -> Self {
        Self {
            clock: true,
            shortcuts: true,
            stats: true,
            customize: true,
            talk: true,
        }
    }
}

/// بيانات عرض NTP يمدها المضيف/الهيكل بقيم حقيقية.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NtpView<'a> {
    /// مثل `05:16`؛ فارغة = لا widget ساعة (لا وهم).
    pub clock: &'a str,
    /// `ص` أو `م`.
    pub period: &'a str,
    pub greeting: &'a str,
    /// (إعلان/متعقّب محجوب، في هذه الجلسة، ثوانٍ موفرة)
    pub stats: (u64, u64, u64),
    pub widgets: NtpWidgets,
    /// FIX-A: وجهة بحث NTP = محرك البحث المختار
    /// (مثل `https://duckduckgo.com/`) واسمه للعرض؛
    /// فارغان = `onyx://search` الاحتياطي الذي يحوّله
    /// المضيف للمحرك المختار، لا Leo أبدًا.
    pub search_action: &'a str,
    pub search_engine_name: &'a str,
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// خلفية ساحل جوي فوتوغرافية مولَّدة أقرب لمرجع
/// Brave (WAVE13-UI): JPEG ‏1600x900 مضمَّنة base64 من
/// أصل واحد يشاركه مضيف CEF (ntp_background.h) وشريط
/// زجاج السكة المشتق من أعمدتها اليسرى. المصدر الخام
/// والتدرج اللوني المقاس في
/// assets/make-ntp-background.py — لا نسخ من الصورة
/// المعتمدة ولا صورة خارجية/رابط.
pub(crate) const BACKGROUND_JPEG_B64: &str =
    include_str!("../../../assets/ntp-coast-aerial.jpg.b64");

/// عنصر خلفية الصورة (class=bg يغطي السطح بـobject-fit
/// في CSS كل سطح يستعمله: NTP والمحفظة/كلمات المرور/
/// الإشارات في pages_stage45).
pub(crate) fn background_photo_html() -> String {
    format!(
        "<img class=\"bg\" alt=\"\" aria-hidden=\"true\" \
         src=\"data:image/jpeg;base64,{}\">",
        BACKGROUND_JPEG_B64.trim()
    )
}

/// شعار ONYX RUST (ONYX أبيض + RUST على حبة ذهبية +
/// معيّن) — مصدر واحد لصفحات البداية وكلمات المرور.
pub(crate) fn brand_html() -> &'static str {
    "<div class=\"brand\"><span dir=\"ltr\">ONYX<span class=\"rust\">RUST</span><span class=\"diamond\">◆</span></span></div>"
}

/// HTML صفحة البداية بلا بيانات حية: widgets ظاهرة
/// وإحصاء صفر حقيقي وساعة مخفية حتى يمدها المضيف.
#[must_use]
pub fn render_start_page_html(shortcuts: &[Shortcut]) -> String {
    render_start_page_html_with(shortcuts, &NtpView::default())
}

/// HTML كاملة بذاتها (بلا سكربت/رابط/صورة خارجية؛
/// الخلفية SVG مولَّدة والأيقونة مضمَّنة). الاتجاه RTL
/// بخصائص منطقية: الشعار والإحصاء وTalk عند بداية
/// الاتجاه، وشرائح التخصيص عند نهايته، وتتكدس الزوايا
/// تحت 900px بدل التصادم.
#[must_use]
pub fn render_start_page_html_with(shortcuts: &[Shortcut], view: &NtpView<'_>) -> String {
    let mut tiles = String::new();
    if view.widgets.shortcuts {
        for shortcut in shortcuts {
            tiles.push_str(&format!(
                "<a class=\"tile\" href=\"{}\"><span class=\"icon\">{}</span>\
                 <span class=\"tile-title\">{}</span></a>",
                escape_html(shortcut.url),
                escape_html(&shortcut.title.chars().take(1).collect::<String>()),
                escape_html(shortcut.title),
            ));
        }
        tiles.push_str(
            "<a class=\"tile\" href=\"onyx://customize-shortcuts\">\
             <span class=\"icon\">+</span>\
             <span class=\"tile-title\">إضافة اختصار</span></a>",
        );
    }
    let clock = if view.widgets.clock && !view.clock.is_empty() {
        format!(
            "<section class=\"clock\" aria-label=\"الساعة\">\
             <div class=\"time\"><span class=\"digits\" dir=\"ltr\">{}</span>\
             <span class=\"period\">{}</span></div>\
             <div class=\"greeting\">{}</div><div class=\"rule\"></div></section>",
            escape_html(view.clock),
            escape_html(view.period),
            escape_html(view.greeting),
        )
    } else {
        String::new()
    };
    let (blocked, session, seconds) = view.stats;
    let stats = if view.widgets.stats {
        format!(
            "<section class=\"widget stats\" aria-label=\"إحصاء الحجب\">\
             <svg class=\"shield\" width=\"22\" height=\"22\" viewBox=\"0 0 24 24\" fill=\"none\" aria-hidden=\"true\"><path d=\"M12 3 L19 5.5 V11 C19 16 16 19.4 12 21 C8 19.4 5 16 5 11 V5.5 Z\" stroke=\"#ffcc00\" stroke-width=\"1.8\" stroke-linejoin=\"round\"/><path d=\"M8.8 11.6 L11 13.8 L15.4 9.4\" stroke=\"#ffcc00\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>\
             <div><strong>{blocked}</strong><span>إعلان/متعقّب محجوب</span></div>\
             <div><strong>{session}</strong><span>في هذه الجلسة</span></div>\
             <div><strong dir=\"ltr\">{seconds}s</strong>\
             <span>وقت محفوظ تقريبي</span></div></section>"
        )
    } else {
        String::new()
    };
    // ترتيب RTL كما في الصورة (الأول عند اليمين بين
    // الشرائح): خلفية تالية، إحصاء الحجب، الاختصارات،
    // الساعة، تخصيص.
    let customize = if view.widgets.customize {
        "<nav class=\"widget chips\" aria-label=\"تخصيص صفحة البداية\">\
         <a href=\"onyx://customize-background\">خلفية تالية</a>\
         <a href=\"onyx://customize-stats\"><i></i>إحصاء الحجب</a>\
         <a href=\"onyx://customize-shortcuts\"><i></i>الاختصارات</a>\
         <a href=\"onyx://customize-clock\"><i></i>الساعة</a>\
         <a href=\"onyx://customize\">تخصيص <b>✦</b></a></nav>"
            .to_owned()
    } else {
        String::new()
    };
    let talk = if view.widgets.talk {
        "<nav class=\"widget talk\" aria-label=\"مكالمات ONYX\">\
         <a href=\"onyx://services?service=talk\" aria-label=\"بدء مكالمة\">مكالمات <span dir=\"ltr\">Talk</span></a></nav>"
            .to_owned()
    } else {
        String::new()
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{name} — تبويب جديد</title>
<link rel="icon" type="image/png" href="data:image/png;base64,{favicon}">
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; min-height: 100vh; color: #ffffff;
         font-family: 'Noto Sans Arabic', 'Segoe UI', system-ui, sans-serif;
         background: #2a2019;
         display: flex; flex-direction: column; align-items: center;
         padding: 56px 24px 120px; position: relative; overflow-x: hidden; }}
  .bg {{ position: fixed; inset: 0; width: 100%; height: 100%; z-index: -1;
         object-fit: cover; object-position: center; }}
  .brand {{ position: absolute; top: 18px; inset-inline-start: 26px;
            font-weight: 700; letter-spacing: 2.5px; font-size: 15px;
            text-shadow: 0 1px 8px rgba(0,0,0,.55); }}
  .brand .diamond {{ color: {gold}; margin-inline-start: 7px; font-size: 12px; }}
  .brand .rust {{ background: {gold}; color: #000; padding: 1px 9px;
                  border-radius: 6px; margin-inline-start: 7px; letter-spacing: 2px; }}
  .clock {{ text-align: center; margin-top: 2vh; text-shadow: 0 2px 14px rgba(0,0,0,.45); }}
  .time {{ display: flex; direction: ltr; align-items: flex-end; justify-content: center; gap: 8px; }}
  .digits {{ font-size: 74px; font-weight: 300; line-height: 1; letter-spacing: 1px; }}
  .period {{ font-size: 24px; color: {gold}; font-weight: 700; line-height: 1.15; }}
  .greeting {{ font-size: 17px; margin-top: 12px; }}
  .rule {{ width: 34px; height: 2px; background: {gold};
           margin: 10px auto 0; border-radius: 2px; }}
  form {{ width: min(568px, 100%); margin-top: 32px; }}
  .search {{ display: flex; align-items: center; gap: 10px;
             height: 52px; padding: 0 20px;
             background: rgba(28,22,17,.72); border: 1px solid rgba(255,214,150,.30);
             border-radius: 26px; backdrop-filter: blur(10px) saturate(1.1);
             box-shadow: 0 10px 34px rgba(0,0,0,.38), inset 0 1px 0 rgba(255,220,170,.14); }}
  .search:focus-within {{ border-color: rgba(255,204,0,.65);
             box-shadow: 0 0 0 1px rgba(255,204,0,.35), 0 8px 30px rgba(0,0,0,.35); }}
  .search .lens {{ color: #d8cfc4; flex: none; }}
  input {{ flex: 1; min-width: 0; background: transparent; color: #ffffff;
           border: 0; outline: none; font-size: 15px; font-family: inherit; }}
  input::placeholder {{ color: #cfc6ba; }}
  .tiles {{ margin-top: 36px; display: flex; flex-wrap: wrap;
            justify-content: center; gap: 12px; max-width: 760px; }}
  .tile {{ width: 72px; color: #ffffff; text-decoration: none;
           display: flex; flex-direction: column; align-items: center;
           gap: 9px; font-size: 13px; text-shadow: 0 1px 6px rgba(0,0,0,.6); }}
  .tile .icon {{ width: 58px; height: 58px; display: grid;
           place-items: center; font-size: 24px; font-weight: 600;
           color: #f5c542; background: rgba(28,22,17,.68);
           border: 1px solid rgba(255,214,150,.22); border-radius: 15px;
           backdrop-filter: blur(10px) saturate(1.1); box-shadow: 0 6px 20px rgba(0,0,0,.35); }}
  .tile:hover .icon {{ border-color: {gold}; }}
  .tile-title {{ max-width: 84px; white-space: nowrap;
           overflow: hidden; text-overflow: ellipsis; }}
  .widget {{ position: absolute; bottom: 18px; }}
  .stats {{ inset-inline-start: 24px; width: min(505px, calc(100vw - 48px));
           display: flex; align-items: center; padding: 10px 18px;
           background: rgba(26,20,16,.72); border: 1px solid rgba(255,220,170,.24);
           border-radius: 15px; backdrop-filter: blur(10px) saturate(1.1);
           box-shadow: 0 10px 34px rgba(0,0,0,.38), inset 0 1px 0 rgba(255,220,170,.14); }}
  .stats .shield {{ flex: none; margin-inline-end: 6px; }}
  .stats div {{ flex: 1; text-align: center; padding: 0 12px; }}
  .stats div + div {{ border-inline-start: 1px solid rgba(255,255,255,.16); }}
  .stats strong {{ display: block; font-size: 22px; font-weight: 600; line-height: 1.15; }}
  .stats span {{ color: #e3d9cc; font-size: 12px; white-space: nowrap; }}
  .chips {{ inset-inline-end: 24px; display: flex; flex-wrap: wrap;
           justify-content: flex-end; gap: 8px; max-width: 52vw; }}
  .chips a {{ color: #ffffff; text-decoration: none; font-size: 13px;
           padding: 6px 14px; border: 1px solid rgba(255,255,255,.20);
           border-radius: 999px; background: rgba(20,17,14,.66);
           backdrop-filter: blur(10px) saturate(1.1); display: inline-flex;
           align-items: center; gap: 7px; }}
  .chips a:hover {{ border-color: {gold}; }}
  .chips i {{ width: 6px; height: 6px; border-radius: 50%;
           background: {gold}; flex: none; }}
  .chips b {{ color: {gold}; font-weight: 400; }}
  .talk {{ inset-inline-start: 24px; bottom: 96px; }}
  .talk a {{ color: #ffffff; text-decoration: none; font-size: 13px;
           padding: 6px 15px; border: 1px solid rgba(255,255,255,.20);
           border-radius: 999px; background: rgba(20,17,14,.66);
           backdrop-filter: blur(10px) saturate(1.1); display: inline-block; }}
  .talk a:hover {{ border-color: {gold}; }}
  @media (max-width: 899px) {{
    body {{ padding-bottom: 40px; }}
    .widget {{ position: static; margin-top: 26px; }}
    .chips {{ justify-content: center; max-width: 100%; }}
    .stats {{ width: 100%; }}
  }}
  @media (max-width: 640px) {{
    body {{ padding: 28px 12px 32px; }}
    .digits {{ font-size: 48px; }}
    .search {{ height: 46px; padding: 0 14px; }}
    .tile {{ width: 64px; }}
  }}
  @media (max-height: 640px) {{
    body {{ padding-top: 24px; padding-bottom: 32px; }}
    .widget {{ position: static; margin-top: 22px; }}
  }}
  @media (min-width: 1600px) {{
    body {{ padding-top: 88px; }}
    form {{ width: min(620px, 100%); }}
    .digits {{ font-size: 84px; }}
  }}
</style>
</head>
<body>
  {bg}
  {brand}
  {clock}
  <form action="{search_action}" method="get" role="search">
    <div class="search"><svg class="lens" width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5" stroke="currentColor" stroke-width="2"/><path d="M15.5 15.5 L21 21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>
    <input name="q" type="search" placeholder="{search_placeholder}" autofocus
           aria-label="{search_placeholder}"></div>
  </form>
  <nav class="tiles" aria-label="اختصارات">{tiles}</nav>
  {stats}
  {talk}
  {customize}
</body>
</html>
"#,
        name = theme::PRODUCT_NAME,
        gold = theme::ACCENT.css(),
        favicon = FAVICON_PNG_B64,
        bg = background_photo_html(),
        brand = brand_html(),
        clock = clock,
        tiles = tiles,
        stats = stats,
        talk = talk,
        customize = customize,
        search_action = if view.search_action.is_empty() {
            "onyx://search"
        } else {
            view.search_action
        },
        search_placeholder = if view.search_engine_name.is_empty() {
            "ابحث أو اكتب عنوان URL".to_string()
        } else {
            format!("ابحث بـ{}...", view.search_engine_name)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_page_mirrors_approved_image_own_identity() {
        let html = render_start_page_html(&NTP_SHORTCUTS);
        // هوية ONYX RUST وحدها: لا متصفح/محرك آخر.
        assert!(html.contains("ONYX") && html.contains("RUST"));
        for foreign in ["Chrome", "Brave", "Google", "chrome://"] {
            assert!(!html.contains(foreign), "{foreign}");
        }
        // أيقونة التبويب علامتنا المعتمدة مضمَّنة.
        assert!(html.contains("rel=\"icon\""));
        assert!(html.contains("data:image/png;base64,iVBOR"));
        // خلفية جبل غروب فوتوغرافية مولَّدة مضمَّنة
        // (TEAM19)، لا صورة/رابط خارجي ولا سكربت.
        assert!(html.contains("class=\"bg\""));
        assert!(html.contains("data:image/jpeg;base64,/9j/"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("http://"));
        // قياسات الصورة: بحث 568×52 وبلاطة أيقونة 58.
        assert!(html.contains("min(568px, 100%)"));
        assert!(html.contains("height: 52px"));
        assert!(html.contains("width: 58px; height: 58px"));
        // اختصارات الصورة + إضافة، وwidgets كلها.
        for title in ["YouTube", "GitHub", "Wikipedia", "إضافة اختصار"] {
            assert!(html.contains(title), "{title}");
        }
        for label in [
            "تخصيص",
            "الساعة",
            "الاختصارات",
            "إحصاء الحجب",
            "خلفية تالية",
            "مكالمات",
            "Talk",
        ] {
            assert!(html.contains(label), "{label}");
        }
        // ساعة بلا بيانات غائبة (لا وهم).
        assert!(!html.contains("class=\"clock\""));
        // لا ادعاء سرعة/خفة قبل قياس.
        assert!(!html.contains("أسرع") && !html.contains("أخف"));
    }

    #[test]
    fn widgets_toggle_and_clock_from_host() {
        let view = NtpView {
            clock: "05:16",
            period: "م",
            greeting: "نهارك سعيد",
            stats: (0, 0, 0),
            widgets: NtpWidgets::default(),
            ..NtpView::default()
        };
        let html = render_start_page_html_with(&NTP_SHORTCUTS, &view);
        assert!(html.contains("05:16") && html.contains("نهارك سعيد"));
        assert!(html.contains("<strong>0</strong>"));
        assert!(html.contains("0s"));
        let off = NtpView {
            widgets: NtpWidgets {
                clock: false,
                shortcuts: false,
                stats: false,
                customize: false,
                talk: false,
            },
            ..view
        };
        let html = render_start_page_html_with(&NTP_SHORTCUTS, &off);
        assert!(!html.contains("class=\"clock\""));
        assert!(!html.contains("إحصاء الحجب"));
        assert!(!html.contains("إضافة اختصار"));
        assert!(!html.contains("مكالمات"));
        assert!(html.contains("inset-inline-start"));
        assert!(html.contains("@media (max-width: 899px)"));
    }

    #[test]
    fn fix_a_ntp_search_chosen_engine_responsive() {
        // FIX-A: نموذج NTP لمحرك البحث المختار لا Leo،
        // ومقاسات متجاوبة صغير/قصير/واسع لا ثابتة.
        let view = NtpView {
            search_action: "https://duckduckgo.com/",
            search_engine_name: "DuckDuckGo",
            ..NtpView::default()
        };
        let html = render_start_page_html_with(&NTP_SHORTCUTS, &view);
        assert!(
            html.contains("action=\"https://duckduckgo.com/\""),
            "{html}"
        );
        assert!(html.contains("ابحث بـDuckDuckGo"), "{html}");
        assert!(!html.contains("onyx://leo"), "{html}");
        for needle in [
            "@media (max-width: 640px)",
            "@media (max-height: 640px)",
            "@media (min-width: 1600px)",
            "width: min(568px, 100%)",
        ] {
            assert!(html.contains(needle), "missing {needle}");
        }
    }

    #[test]
    fn shortcut_text_is_escaped() {
        let evil = [Shortcut {
            title: "<b>&\"x\"",
            url: "https://example.com/?a=1&b=2",
        }];
        let html = render_start_page_html(&evil);
        assert!(!html.contains("<b>&\"x\""));
        assert!(html.contains("&lt;b&gt;&amp;&quot;x&quot;"));
        assert!(html.contains("a=1&amp;b=2"));
    }
}
