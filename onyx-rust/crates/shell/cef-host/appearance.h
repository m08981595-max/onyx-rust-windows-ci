// ONYX RUST — مظهر موحّد (Fix D): محلّل واحد لوضع
// المظهر يغذّي الكروم والصفحات الداخلية والمنبثقات
// والقوائم والشريط الجانبي، بدل ثيمات منفصلة لكل
// سطح (كروم فاتح قسرًا، إعدادات فاتحة ضيقة، تنزيلات
// داكنة/ذهبية، وCEF داكن يفرض prefers-color-scheme
// داكنًا على الويب مثل example.com).
//
// النموذج كما Brave (BrowserColorScheme في
// brave_theme_service.cc): system افتراضيًا، أو light،
// أو dark صريح. الويب لا يُفرض عليه الداكن إلا حين
// الوضع الفعلي داكن (dark صريح أو system داكن)،
// تمامًا كBrave: لا قلب ألوان قسري، فقط
// prefers-color-scheme عبر SetChromeColorScheme.
//
// وحدة نقية بلا CEF: تُختبر وحدها في
// test-appearance-unit.cc. المضيف يمرر كشف نظام
// التشغيل (registry/gsettings) من stage7_popups.cc.
#pragma once

#include <cstdint>
#include <string>

namespace onyx::appearance {

enum class Mode { kSystem, kLight, kDark };

// تحليل قيمة appearance_mode المحفوظة؛ الفاسد/الفارغ
// يرجع system (افتراضي Brave) لا سقوط ولا تفعيل صامت.
// هجرة: theme=classic/onyx القديم (هوية كروم فقط، بلا
// واجهة اختيار) يُقرأ نية مظهر صريحة إن غاب المفتاح
// الجديد: classic فاتح وonyx داكن، فيتوحد كل شيء
// بدل بقاء الكروم وحده مختلفًا عن الصفحات.
inline Mode ParseMode(const std::string& value,
                      const std::string& legacy_theme = "") {
  if (value == "light") return Mode::kLight;
  if (value == "dark") return Mode::kDark;
  if (value == "system") return Mode::kSystem;
  if (legacy_theme == "classic") return Mode::kLight;
  if (legacy_theme == "onyx") return Mode::kDark;
  return Mode::kSystem;
}

inline const char* ModeName(Mode mode) {
  switch (mode) {
    case Mode::kLight: return "light";
    case Mode::kDark: return "dark";
    case Mode::kSystem: return "system";
  }
  return "system";
}

// هل المظهر الفعلي داكن؟ system وحده يتبع نظام
// التشغيل؛ الصريح يغلب دائمًا.
inline bool EffectiveDark(Mode mode, bool system_dark) {
  return mode == Mode::kDark ||
         (mode == Mode::kSystem && system_dark);
}

struct Rgb {
  uint8_t r, g, b;
  bool operator==(const Rgb& o) const {
    return r == o.r && g == o.g && b == o.b;
  }
  std::string Css() const {
    const char* hex = "0123456789abcdef";
    std::string s = "#000000";
    s[1] = hex[r >> 4]; s[2] = hex[r & 15];
    s[3] = hex[g >> 4]; s[4] = hex[g & 15];
    s[5] = hex[b >> 4]; s[6] = hex[b & 15];
    return s;
  }
};

// لوحة واحدة لكل الأسطح: كروم (شريط/تولبار/حبة)،
// صفحات داخلية (خلفية/بطاقة/نص)، منبثقات وقوائم،
// شريط جانبي وشريط إشارات. قيم Brave/Chromium
// الفاتحة القائمة أصلًا في المضيف، وداكنها المقابل
// (#202124/#35363a/#e8eaed) لا بني/ذهبي منفصل.
struct Palette {
  Rgb bg;           // خلفية صفحة داخلية/نافذة
  Rgb surface;      // بطاقة/لوحة إعدادات
  Rgb surface_alt;  // سطح ثانوي (حقل/شريط بحث)
  Rgb hover;
  Rgb text;
  Rgb muted;
  Rgb border;
  Rgb accent;       // روابط/اختيار/تركيز
  Rgb on_accent;
  Rgb strip;        // شريط تبويبات الكروم
  Rgb toolbar;
  Rgb tab_active;
  Rgb tab_text;
  Rgb omnibox;
  Rgb chrome_icon;
  Rgb popup_bg;
  Rgb popup_text;
  Rgb popup_muted;
  Rgb popup_border;
  Rgb popup_hover;
  Rgb sidebar_bg;
  Rgb sidebar_icon;
  Rgb sidebar_sep;
  Rgb bookmarks_bg;
  Rgb bookmarks_text;
};

inline const Palette& PaletteFor(bool dark) {
  static const Palette kLight{
      {0xff, 0xff, 0xff}, {0xf8, 0xf9, 0xfa}, {0xf1, 0xf3, 0xf4},
      {0xf1, 0xf3, 0xf4}, {0x20, 0x21, 0x24}, {0x5f, 0x63, 0x68},
      {0xda, 0xdc, 0xe0}, {0x1a, 0x73, 0xe8}, {0xff, 0xff, 0xff},
      {0xde, 0xe1, 0xe6}, {0xff, 0xff, 0xff}, {0xff, 0xff, 0xff},
      {0x3c, 0x40, 0x43}, {0xf1, 0xf3, 0xf4}, {0x5f, 0x63, 0x68},
      {0xff, 0xff, 0xff}, {0x20, 0x21, 0x24}, {0x5f, 0x63, 0x68},
      {0xda, 0xdc, 0xe0}, {0xf1, 0xf3, 0xf4},
      {0xff, 0xff, 0xff}, {0x5f, 0x63, 0x68}, {0xda, 0xdc, 0xe0},
      {0xff, 0xff, 0xff}, {0x3c, 0x40, 0x43}};
  static const Palette kDark{
      {0x20, 0x21, 0x24}, {0x29, 0x2a, 0x2d}, {0x20, 0x21, 0x24},
      {0x35, 0x36, 0x3a}, {0xe8, 0xea, 0xed}, {0x9a, 0xa0, 0xa6},
      {0x3c, 0x40, 0x43}, {0x8a, 0xb4, 0xf8}, {0x20, 0x21, 0x24},
      {0x20, 0x21, 0x24}, {0x35, 0x36, 0x3a}, {0x35, 0x36, 0x3a},
      {0x9a, 0xa0, 0xa6}, {0x20, 0x21, 0x24}, {0x9a, 0xa0, 0xa6},
      {0x29, 0x2a, 0x2d}, {0xe8, 0xea, 0xed}, {0x9a, 0xa0, 0xa6},
      {0x3c, 0x40, 0x43}, {0x35, 0x36, 0x3a},
      {0x29, 0x2a, 0x2d}, {0x9a, 0xa0, 0xa6}, {0x3c, 0x40, 0x43},
      {0x35, 0x36, 0x3a}, {0xe8, 0xea, 0xed}};
  return dark ? kDark : kLight;
}

// CSS تجاوز واحد يُحقن في كل صفحة داخلية (إعدادات/
// تنزيلات/إشارات/سجل/محفظة/مرحلتا 6 و7/مضيف) فيلغي
// ألوان كل سطح المكتوبة يدويًا (داكن/ذهبي أو فاتح)
// لصالح اللوحة المحلولة. NTP وحدها خارجة: صورتها
// خلفية مقصودة في الوضعين كما Brave، وبحثها لا يُلمس.
inline std::string InternalCss(bool dark) {
  const Palette& p = PaletteFor(dark);
  std::string css = ":root{color-scheme:";
  css += dark ? "dark" : "light";
  css += "}";
  auto rule = [&](const char* sel, const std::string& decl) {
    css += sel;
    css += "{";
    css += decl;
    css += "}";
  };
  rule("body", "background:" + p.bg.Css() + "!important;color:" +
                   p.text.Css() + "!important");
  rule("h1,h2,h3,h4,.big,.name,.state-line,.fname",
       "color:" + p.text.Css() + "!important");
  rule("a", "color:" + p.accent.Css() + "!important");
  rule(".muted,.url,.chev,nav a svg",
       "color:" + p.muted.Css() + "!important");
  rule(".panel,.card,.row,article.row",
       "background:" + p.surface.Css() + "!important;border-color:" +
           p.border.Css() + "!important;color:" + p.text.Css() +
           "!important;box-shadow:none!important");
  rule("a.row:hover,.choice:hover,nav a:hover",
       "background:" + p.hover.Css() + "!important");
  rule("nav a", "color:" + p.text.Css() + "!important");
  rule("nav a.active,nav a.active svg",
       "color:" + p.accent.Css() + "!important");
  rule("nav .sep,td,th,.row,article.row",
       "border-color:" + p.border.Css() + "!important");
  rule("input,select,textarea,.nameinput,#q",
       "background:" + p.surface_alt.Css() + "!important;color:" +
           p.text.Css() + "!important;border-color:" + p.border.Css() +
           "!important");
  rule("input::placeholder", "color:" + p.muted.Css() + "!important");
  rule("button,.choice",
       "background:" + p.surface.Css() + "!important;color:" +
           p.text.Css() + "!important;border-color:" + p.border.Css() +
           "!important");
  rule("button:hover,.choice.sel,.switch.on",
       "background:" + p.accent.Css() + "!important;color:" +
           p.on_accent.Css() + "!important;border-color:" +
           p.accent.Css() + "!important");
  rule(".pill,.chip",
       "background:" + p.hover.Css() + "!important;color:" +
           p.text.Css() + "!important;border-color:" + p.border.Css() +
           "!important");
  rule(".actions a,.clear a", "color:" + p.accent.Css() + "!important");
  rule(".bar", "background:" + p.border.Css() + "!important");
  rule(".bar span", "background:" + p.accent.Css() + "!important");
  rule("kbd", "background:" + p.surface_alt.Css() + "!important;color:" +
                  p.text.Css() + "!important;border-color:" +
                  p.border.Css() + "!important");
  rule(":focus-visible",
       "outline-color:" + p.accent.Css() + "!important");
  // منبثقة التنزيلات HTML (stage7_chrome.cc).
  rule(".hd b,.nm", "color:" + p.text.Css() + "!important");
  rule(".act,.empty", "color:" + p.muted.Css() + "!important");
  rule(".pc", "color:" + p.accent.Css() + "!important");
  rule("#x,.btns button",
       "background:" + p.surface.Css() + "!important;color:" +
           p.text.Css() + "!important;border-color:" + p.border.Css() +
           "!important");
  return css;
}

// حقن التجاوز قبل </head> (أو أول المستند إن غابت).
// علامة data-onyx-appearance تجعله idempotent فلا
// يتكرر عند إعادة تحميل/تمرير الصفحة مرتين.
inline std::string InjectInternalCss(const std::string& html, bool dark) {
  if (html.find("data-onyx-appearance") != std::string::npos) return html;
  std::string style = "<style data-onyx-appearance=\"";
  style += dark ? "dark" : "light";
  style += "\">";
  style += InternalCss(dark);
  style += "</style>";
  size_t head = html.find("</head>");
  if (head == std::string::npos) return style + html;
  return html.substr(0, head) + style + html.substr(head);
}

}  // namespace onyx::appearance
