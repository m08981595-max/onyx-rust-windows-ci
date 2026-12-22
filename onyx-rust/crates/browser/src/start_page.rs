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
    "YII="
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
