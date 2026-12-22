// ONYX RUST — نواة بروفايل المضيف CEF (TEAM7-HOST،
// إغلاق LINK-02/03/05 من TEAM6-REV-LINK؛
// TEAM7-INTEGRATION أغلق TEAM7-HOST-01).
// لم تعد هنا مرآة Shields C++ ولا مرآة احتفاظ تاريخ:
// قرار الحجب/الحقن/الكوكيز/HTTPS/GPC حي في Rust عبر
// FFI ‏(crates/shell/src/ffi.rs: onyx_shields_decide/
// onyx_link_navigation/onyx_strip_cookie/
// onyx_https_upgrade/onyx_gpc_effective/
// onyx_link_history_prune) ومحرك الفلاتر الميت الموازي
// (Filters) وقاعدة PruneHistoryLines حُذفا كليًا. ما
// يبقى عند المضيف: حفظ البروفايل وسجل إعداد موقع
// بمضيف دقيق بصيغة تسلسل Rust نفسها
// (shields_engine.rs::to_serialized_fields) يمرر قيمه
// مدخلاتٍ لقرار LinkRuntime في Rust. حد صريح بلا ادعاء: محرك
// adblock الكامل (adblock-rust/قوائم مكوّنات) وCNAME
// uncloaking غير مفعّلين بعد؛ الحي محرك Rust الفرعي
// المدمج في shields_engine.rs بقائمته الصغيرة وفلاتر
// المستخدم (filters.txt) — متعقبات CNAME تمر حتى يصل
// حل الاسم القانوني من طبقة شبكة Chromium.
#pragma once
#include <algorithm>
#include <cctype>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <map>
#include <string>
#include <utility>
#include <vector>

namespace onyx {

inline std::string Lower(std::string s) {
  for (char& c : s) c = std::tolower((unsigned char)c);
  return s;
}
inline std::string HostOf(const std::string& url) {
  size_t p = url.find("://");
  std::string rest = p == std::string::npos ? url : url.substr(p + 3);
  size_t e = rest.find_first_of("/?#");
  std::string authority = rest.substr(0, e);
  size_t at = authority.rfind('@');  // userinfo@host (S23-05)
  if (at != std::string::npos) authority = authority.substr(at + 1);
  if (!authority.empty() && authority[0] == '[') {
    size_t close = authority.find(']');
    return Lower(authority.substr(1, close == std::string::npos
                                         ? std::string::npos
                                         : close - 1));
  }
  size_t colon = authority.find(':');
  return Lower(authority.substr(0, colon));
}
inline bool IsIpHost(const std::string& host) {
  if (host.find(':') != std::string::npos) return true;
  if (host.empty()) return false;
  for (char c : host)
    if (!std::isdigit((unsigned char)c) && c != '.') return false;
  return true;
}
inline std::string Registrable(const std::string& host) {
  // IP/localhost طرف بذاته (S23-06).
  if (IsIpHost(host) || host == "localhost" ||
      host.find('.') == std::string::npos)
    return host;
  std::vector<std::string> parts;
  size_t i = 0;
  while (i < host.size()) {
    size_t j = host.find('.', i);
    parts.push_back(host.substr(i, j == std::string::npos ? j : j - i));
    if (j == std::string::npos) break;
    i = j + 1;
  }
  if (parts.size() <= 2) return host;
  return parts[parts.size() - 2] + "." + parts[parts.size() - 1];
}
inline bool HostMatches(const std::string& host, const std::string& domain) {
  return host == domain ||
         (host.size() > domain.size() &&
          host.compare(host.size() - domain.size(), domain.size(), domain) == 0 &&
          host[host.size() - domain.size() - 1] == '.');
}
inline bool ThirdParty(const std::string& url, const std::string& fp) {
  std::string a = Registrable(HostOf(url)), b = Registrable(HostOf(fp));
  return !a.empty() && !b.empty() && a != b;
}
// C6-FIX-HOST (REVSEC-02): فك ترميز يدوي بلا std::stoi؛
// ‏%zz كان يرمي invalid_argument فيُسقط العملية كلها من
// رابط داخلي واحد مشوّه (SPEC بندا 19/20: خطأ تشغيل
// عادي لا إيقاف فوري). الدلالات مرآة url_decode في
// pages_stage45.rs حرفيًا حتى لا يتباعد محللا المضيف
// وRust: زوج hex صالح يُفك، وغير الصالح يبقى '%' ويُستهلك
// الحرفان، و'%' أخيرة أو قبل حرف واحد تبقى حرفية.
inline int HexVal(char c) {
  if (c >= '0' && c <= '9') return c - '0';
  if (c >= 'a' && c <= 'f') return c - 'a' + 10;
  if (c >= 'A' && c <= 'F') return c - 'A' + 10;
  return -1;
}
inline std::string UrlDecode(const std::string& s) {
  std::string out;
  for (size_t i = 0; i < s.size(); ++i) {
    if (s[i] == '%' && i + 2 < s.size()) {
      int hi = HexVal(s[i + 1]), lo = HexVal(s[i + 2]);
      if (hi >= 0 && lo >= 0)
        out += static_cast<char>(hi * 16 + lo);
      else
        out += '%';
      i += 2;
    } else if (s[i] == '+') out += ' ';
    else out += s[i];
  }
  return out;
}
inline std::map<std::string, std::string> QueryParams(const std::string& url) {
  std::map<std::string, std::string> m;
  size_t q = url.find('?');
  if (q == std::string::npos) return m;
  std::string rest = url.substr(q + 1);
  size_t i = 0;
  while (i < rest.size()) {
    size_t j = rest.find('&', i);
    std::string kv = rest.substr(i, j == std::string::npos ? j : j - i);
    size_t eq = kv.find('=');
    if (eq != std::string::npos)
      m[UrlDecode(kv.substr(0, eq))] = UrlDecode(kv.substr(eq + 1));
    if (j == std::string::npos) break;
    i = j + 1;
  }
  return m;
}

// سجل إعداد موقع واحد بقيم تعدادات Rust نفسها
// (crates/shields): لا قرار هنا، القيم مدخلات لقرار
// Rust الحي عبر FFI وتسلسلها صيغة Rust حرفيًا.
struct SiteShields {
  bool enabled = true;
  int ads = 1;      // AdBlockMode: 0 aggressive 1 standard 2 allow
  int cookies = 0;  // CookieBlockMode: 0 cross-site 1 blocked 2 allow
  int https = 1;    // HttpsUpgradeMode: 0 strict 1 standard 2 disabled
  // ControlType ثلاثي كما الأصل لا bool: 0 Allow،
  // 1 Block، 2 BlockThirdParty (افتراضي التجميل)، 3 Default.
  int cosmetic = 2;
  int fingerprint = 3;  // ControlType: افتراضي Default=Standard
  bool scripts_blocked = false;  // noscript
  int auto_shred = 0;            // AutoShredMode: 0 Never
  bool reduce_language = true;
};
// ربط التجميل بمستوى الإعلانات كما SetAdBlockMode في
// Rust (cosmetic_for_ads_mode): عدواني=Block،
// قياسي=BlockThirdParty، سماح=Allow.
inline int CosmeticForAdsMode(int ads) {
  return ads == 0 ? 1 : (ads == 2 ? 0 : 2);
}
// كما cosmetic_injection_enabled في Rust: إطفاء Shields
// أو تجميل Allow يعني لا محددات/scriptlets.
inline bool CosmeticInjectionEnabled(const SiteShields& s) {
  return s.enabled && s.cosmetic != 0;
}
// تسلسل إعداد موقع بصيغة Rust حرفيًا (9 حقول بعد
// المضيف) مدخلًا لقرار LinkRuntime عبر
// onyx_link_navigation؛ نفس ما يكتبه SaveProfile.
inline std::string SerializeSiteShields(const SiteShields& s) {
  return std::string(s.enabled ? "true" : "false") + ";" +
         std::to_string(s.ads) + ";" + std::to_string(s.cookies) +
         ";" + std::to_string(s.https) + ";" +
         std::to_string(s.cosmetic) + ";" +
         std::to_string(s.fingerprint) + ";" +
         (s.scripts_blocked ? "true" : "false") + ";" +
         std::to_string(s.auto_shred) + ";" +
         (s.reduce_language ? "true" : "false");
}

// CORE-CUSTOMIZE: ألوان خلفية NTP المسموحة حرفيًا من
// reference/brave-core/components/brave_new_tab_ui/data/
// backgrounds.ts (صلب + تدرج)؛ فارغ = صورة الخلفية.
// أي قيمة أخرى مرفوضة عند القراءة والتطبيق معًا، فلا
// CSS محقون من بروفايل/رابط داخلي إلى صفحة البداية.
inline const char* const kNtpSolidBackgrounds[] = {
    "#5B5C63", "#000000", "#151E9A", "#2197F9", "#1FC3DC", "#086582",
    "#67D4B4", "#077D5A", "#3C790B", "#AFCE57", "#F0CB44", "#F28A29",
    "#FC798F", "#C1226E", "#FAB5EE", "#C0C4FF", "#9677EE", "#5433B0",
    "#4A000C"};
inline const char* const kNtpGradientBackgrounds[] = {
    "linear-gradient(125.83deg, #392DD1 0%, #A91B78 99.09%)",
    "linear-gradient(125.83deg, #392DD1 0%, #22B8CF 99.09%)",
    "linear-gradient(90deg, #4F30AB 0.64%, #845EF7 99.36%)",
    "linear-gradient(126.47deg, #A43CE4 16.99%, #A72B6D 86.15%)",
    "radial-gradient(69.45% 69.45% at 89.46% 81.73%, #641E0C 0%, "
    "#500F39 43.54%, #060141 100%)",
    "radial-gradient(80% 80% at 101.61% 76.99%, #2D0264 0%, "
    "#030023 100%)",
    "linear-gradient(128.12deg, #43D4D4 6.66%, #1596A9 83.35%)",
    "linear-gradient(323.02deg, #DD7131 18.65%, #FBD460 82.73%)",
    "linear-gradient(128.12deg, #4F86E2 6.66%, #694CD9 83.35%)",
    "linear-gradient(127.39deg, #851B6A 6.04%, #C83553 86.97%)",
    "linear-gradient(130.39deg, #FE6F4C 9.83%, #C53646 85.25%)"};
inline bool IsValidBackgroundColor(const std::string& v) {
  if (v.empty()) return true;
  for (auto* c : kNtpSolidBackgrounds)
    if (v == c) return true;
  for (auto* c : kNtpGradientBackgrounds)
    if (v == c) return true;
  return false;
}

struct Profile {
  std::string lang = "ar";
  std::string search_engine;  // فارغ = لم يختر بعد (سؤال أول تشغيل)
  bool bookmarks_bar = false;  // TEAM19: كالصورة المعتمدة وChrome/Brave افتراضيًا؛ يُفعَّل من الإعدادات/القائمة
  // CORE-CUSTOMIZE: افتراضات NTP كما تسجيل Brave
  // (brave_profile_prefs.cc: show_clock=false،
  // clock_format=""، show_stats/show_rewards=true؛
  // view_counter_pref_registry: show_background_image=
  // true؛ brave_search_conversion: show_search_box=true؛
  // hide_all_widgets=false؛ shows_options=dashboard).
  bool show_stats = true;
  bool show_clock = false;
  std::string clock_format;  // "" افتراضي اللغة | "12" | "24"
  bool show_rewards = true;
  bool show_background_image = true;
  bool show_search_box = true;
  bool hide_all_widgets = false;  // يخفي بطاقات الأدوات لا الإحصاء
  std::string background_color;   // فارغ=صورة؛ وإلا لون Brave مسموح
  std::string ntp_shows = "dashboard";  // dashboard | blankpage
  int background_index = 0;
  long long ntp_views = 0;
  long long ads_blocked = 0;
  long long trackers_blocked = 0;
  long long https_upgrades = 0;
  bool shields_default = true;
  bool gpc = true;
  // pref الاحتفاظ بالتاريخ كما الأصل
  // (brave.history.retention_days): افتراضي 90،
  // ‏-1 للأبد (LINK-05).
  long long history_retention_days = 90;
  // إعدادات كروم يومية (إغلاق فروق §10): تُحفظ وتُستعاد.
  bool bookmarks_bar_always = false;  // شريط إشارات دائم لا NTP فقط
  bool vertical_tabs = false;
  bool vertical_collapsed = false;    // عمودية أيقونات فقط
  // CUSR-02: افتراضي Brave stable للشريط الجانبي
  // kShowNever (sidebar_service_factory.cc:
  // GetDefaultShowSidebarOption(channel)؛ غير stable
  // always). كان عندنا on بلا سند؛ صار off للطازج،
  // وبروفايل قائم بمفتاح sidebar_on وحده يهاجر منه.
  bool sidebar_on = false;
  std::string sidebar_mode = "off";  // on | autohide | off
  // Fix D: وضع المظهر الموحد كما Brave
  // (BrowserColorScheme): system افتراضيًا أو
  // light/dark صريح؛ فارغ = لم يُختر بعد فتُقرأ
  // هجرة theme القديمة ثم system (appearance.h).
  std::string appearance_mode;
  // MTRR-03: شريط عنوان عريض كما Brave
  // (kLocationBarIsWide="brave.location_bar_is_wide"،
  // مسجل false في brave_profile_prefs.cc؛ سقف
  // kLocationBarMaxWidth=1080 في brave_toolbar_view.cc
  // يزول فقط بتفعيله من إعدادات المظهر).
  bool location_bar_is_wide = false;
  bool ask_download_path = false;     // سؤال مكان الحفظ كل تنزيل
  bool show_shortcuts = false;        // قرارنا: بلا بلاطات حتى التفعيل؛ نسبة «إيقاف طازج» لBrave غير مثبتة من brave-core (تسجيل kNtpShortcutsVisible في Chromium) — CUSR-06
  // CORE-NTP-FRECENCY: وضعا بلاطات Brave — مفضلة
  // يدوية (custom links) أو الأكثر زيارة من التاريخ
  // المحلي. افتراضي الطازج عند Brave الأكثر زيارة
  // (kNtpCustomLinksVisible=false في brave_profile_
  // prefs.cc)؛ بروفايل قديم فيه shortcut= بلا مفتاح
  // وضع يبقى مفضلة حتى لا تختفي بلاطاته اليدوية
  // (هجرة موثقة في LoadProfile).
  std::string shortcuts_mode = "frecency";  // favorites | frecency
  // روابط بلاطات الأكثر زيارة المحجوبة (حذف بلاطة =
  // حجب موقعها لا حذف تاريخ، كما AddOrRemoveBlockedUrl).
  std::vector<std::string> blocked_shortcuts;
  int suspend_idle_minutes = 0;       // 0 = افتراضي وضع الذاكرة
  std::string startup = "ntp";
  std::string download_dir;
  long long bandwidth_saved_bytes = 0;
  // أسطر مفاتيح مجهولة/مستقبلية تُحفظ كما هي (S23-03).
  std::vector<std::string> unknown_lines;
  std::vector<std::pair<std::string, std::string>> shortcuts = {
      {"YouTube", "https://www.youtube.com"},
      {"GitHub", "https://github.com"},
      {"Wikipedia", "https://www.wikipedia.org"},
      {"X", "https://x.com"}};
  std::map<std::string, SiteShields> sites;

  bool Ar() const { return lang == "ar"; }
  // مضيف دقيق كما نموذج Rust المترجم (PAR2-04/LINK-02):
  // استثناء example.com لا يسري على sub.example.com؛
  // لا وراثة من النطاق الأب بعد اليوم.
  SiteShields ForHost(const std::string& host) const {
    auto it = sites.find(Lower(host));
    if (it != sites.end()) return it->second;
    SiteShields d;
    d.enabled = shields_default;
    return d;
  }
  std::string SearchAction() const {
    if (search_engine == "duckduckgo") return "https://duckduckgo.com/";
    if (search_engine == "google") return "https://www.google.com/search";
    if (search_engine == "bing") return "https://www.bing.com/search";
    return "onyx://newtab";  // بلا اختيار لا بحث
  }
};

inline std::string ProfilePath(const std::string& dir) {
  return dir + "/profile.txt";
}
inline bool ParseBool(const std::string& v, bool fallback) {
  if (v == "true") return true;
  if (v == "false") return false;
  return fallback;  // قيمة فاسدة: الافتراضي يبقى
}
inline long long ParseLL(const std::string& v, long long fallback) {
  try {
    size_t used = 0;
    long long n = std::stoll(v, &used);
    return used == v.size() ? n : fallback;
  } catch (...) {
    return fallback;  // ملف فاسد لا يُسقط العملية (S23-03)
  }
}
inline int ClampMode(long long v) {
  return v < 0 ? 0 : (v > 2 ? 2 : static_cast<int>(v));
}
inline Profile LoadProfile(const std::string& dir) {
  Profile p;
  std::ifstream in(ProfilePath(dir));
  if (!in) return p;
  std::vector<std::pair<std::string, std::string>> shortcuts;
  bool saw = false;
  bool saw_mode = false;
  bool saw_sidebar_on = false;
  bool saw_sidebar_mode = false;
  std::string line;
  while (std::getline(in, line)) {
    size_t eq = line.find('=');
    if (eq == std::string::npos) {
      if (!line.empty()) p.unknown_lines.push_back(line);
      continue;
    }
    std::string k = line.substr(0, eq), v = line.substr(eq + 1);
    if (k == "language") {
      if (v == "ar" || v == "en") p.lang = v;
    } else if (k == "search_engine")
      p.search_engine = (v == "duckduckgo" || v == "google" || v == "bing") ? v : "";  // onyx/brave المعطلان = بلا اختيار
    else if (k == "bookmarks_bar") p.bookmarks_bar = ParseBool(v, p.bookmarks_bar);
    else if (k == "show_shields_stats") p.show_stats = ParseBool(v, p.show_stats);
    else if (k == "show_clock") p.show_clock = ParseBool(v, p.show_clock);
    else if (k == "clock_format") {
      // كما brave_new_tab_message_handler.cc: بادئة h
      // القديمة تُنزع عند القراءة للتوافق، وأي سلسلة
      // أخرى تُحفظ كما هي (HandleSave يقبل أي سلسلة؛
      // العرض يعامل غير 12/24 افتراضيًا). حد طول/تحكم
      // حماية صيغة ملفنا النصي لا قاعدة أصل.
      std::string f = v;
      if (!f.empty() && f[0] == 'h') f = f.substr(1);
      if (f.size() <= 16 &&
          f.find_first_of("\t\n\r") == std::string::npos)
        p.clock_format = f;
    }
    else if (k == "show_rewards") p.show_rewards = ParseBool(v, p.show_rewards);
    else if (k == "show_background_image")
      p.show_background_image = ParseBool(v, p.show_background_image);
    else if (k == "show_search_box")
      p.show_search_box = ParseBool(v, p.show_search_box);
    else if (k == "hide_all_widgets")
      p.hide_all_widgets = ParseBool(v, p.hide_all_widgets);
    else if (k == "background_color") {
      if (IsValidBackgroundColor(v)) p.background_color = v;
    }
    else if (k == "ntp_shows") {
      if (v == "dashboard" || v == "blankpage") p.ntp_shows = v;
    }
    else if (k == "background_index")
      p.background_index = static_cast<int>(ParseLL(v, 0)) % 4;
    else if (k == "ntp_views") p.ntp_views = ParseLL(v, 0);
    else if (k == "ads_blocked") p.ads_blocked = ParseLL(v, 0);
    else if (k == "trackers_blocked") p.trackers_blocked = ParseLL(v, 0);
    else if (k == "https_upgrades") p.https_upgrades = ParseLL(v, 0);
    else if (k == "bandwidth_saved_bytes")
      p.bandwidth_saved_bytes = ParseLL(v, 0);
    else if (k == "download_dir") p.download_dir = v;
    else if (k == "shields_enabled_default")
      p.shields_default = ParseBool(v, p.shields_default);
    else if (k == "gpc_enabled") p.gpc = ParseBool(v, p.gpc);
    else if (k == "brave.history.retention_days" ||
             k == "history_retention_days")
      p.history_retention_days = ParseLL(v, p.history_retention_days);
    else if (k == "startup") p.startup = v;
    else if (k == "bookmarks_bar_always")
      p.bookmarks_bar_always = ParseBool(v, p.bookmarks_bar_always);
    else if (k == "vertical_tabs") p.vertical_tabs = ParseBool(v, p.vertical_tabs);
    else if (k == "vertical_collapsed")
      p.vertical_collapsed = ParseBool(v, p.vertical_collapsed);
    else if (k == "sidebar_on") {
      saw_sidebar_on = true;
      p.sidebar_on = ParseBool(v, p.sidebar_on);
    }
    else if (k == "sidebar_mode") {
      saw_sidebar_mode = true;
      if (v == "on" || v == "autohide" || v == "off")
        p.sidebar_mode = v;
    }
    else if (k == "appearance_mode") {
      // الفاسد يُسقط فيبقى الافتراضي system/الهجرة.
      if (v == "system" || v == "light" || v == "dark")
        p.appearance_mode = v;
    }
    else if (k == "brave.location_bar_is_wide" ||
             k == "location_bar_is_wide")
      p.location_bar_is_wide =
          ParseBool(v, p.location_bar_is_wide);
    else if (k == "ask_download_path")
      p.ask_download_path = ParseBool(v, p.ask_download_path);
    else if (k == "show_shortcuts") p.show_shortcuts = ParseBool(v, p.show_shortcuts);
    else if (k == "shortcuts_mode") {
      saw_mode = true;
      if (v == "favorites" || v == "frecency") p.shortcuts_mode = v;
    }
    else if (k == "blocked_shortcut") {
      // قائمة سماح مخطط فقط؛ الفاسد يُسقط لا يُحفظ.
      if ((v.rfind("https://", 0) == 0 || v.rfind("http://", 0) == 0) &&
          v.find_first_of(" \t\n\r\"<>") == std::string::npos)
        p.blocked_shortcuts.push_back(v);
    }
    else if (k == "suspend_idle_minutes") {
      long long m = ParseLL(v, 0);
      p.suspend_idle_minutes = m < 0 ? 0 : (m > 1440 ? 1440 : static_cast<int>(m));
    }
    else if (k == "version") { /* يُكتب من جديد */ }
    else if (k == "shortcut") {
      saw = true;
      size_t tab = v.find('\t');
      if (tab != std::string::npos)
        shortcuts.push_back({v.substr(0, tab), v.substr(tab + 1)});
    } else if (k == "site") {
      std::vector<std::string> f;
      size_t i = 0;
      while (i < v.size()) {
        size_t j = v.find(';', i);
        f.push_back(v.substr(i, j == std::string::npos ? j : j - i));
        if (j == std::string::npos) break;
        i = j + 1;
      }
      if (f.size() >= 6) {
        // صيغة Rust (shields_engine::from_serialized_fields):
        // host;enabled;ads;cookies;https;cosmetic(int);
        // fingerprint;noscript;auto_shred;reduce_language.
        // صيغة المضيف القديمة: cosmetic bool وscripts في
        // f[6] — تُرحَّل بنفس دلالات Rust: false=Allow،
        // وtrue تُشتق من مستوى الإعلانات لا تثبت عدوانية.
        SiteShields s;
        s.enabled = f[1] == "true";
        s.ads = ClampMode(ParseLL(f[2], 1));
        s.cookies = ClampMode(ParseLL(f[3], 0));
        s.https = ClampMode(ParseLL(f[4], 1));
        if (f[5] == "true" || f[5] == "false") {
          s.cosmetic = f[5] == "true" ? CosmeticForAdsMode(s.ads) : 0;
          if (f.size() >= 7) s.scripts_blocked = ParseBool(f[6], false);
        } else {
          long long c = ParseLL(f[5], -1);
          s.cosmetic = (c == 0 || c == 1 || c == 2)
                           ? static_cast<int>(c)
                           : CosmeticForAdsMode(s.ads);
          // بصمة: 0 Allow/1 Block فقط؛ 2 تُطبَّع Standard
          // والمجهول Default كما قراءة Rust (PAR2-05).
          if (f.size() >= 7)
            s.fingerprint = f[6] == "0" ? 0 : (f[6] == "1" ? 1 : 3);
          if (f.size() >= 8) s.scripts_blocked = f[7] == "true";
          if (f.size() >= 9) {
            long long a = ParseLL(f[8], 0);
            s.auto_shred = (a >= 0 && a <= 2) ? static_cast<int>(a) : 0;
          }
          if (f.size() >= 10) s.reduce_language = f[9] != "false";
        }
        p.sites[Lower(f[0])] = s;
      } else {
        p.unknown_lines.push_back(line);
      }
    } else {
      p.unknown_lines.push_back(line);  // مستقبلي: لا فقدان
    }
  }
  if (saw) p.shortcuts = shortcuts;
  // هجرة: بروفايل قبل الوضعين فيه بلاطات يدوية محفوظة
  // يبقى على المفضلة؛ بلا بلاطات محفوظة الافتراضي
  // الأكثر زيارة كما طازج Brave.
  if (!saw_mode && saw) p.shortcuts_mode = "favorites";
  // هجرة شريط جانبي: وضع صريح يغلب، وغيابه مع مفتاح
  // قديم يشتق منه، وغيابهما معًا افتراضي stable off.
  if (saw_sidebar_mode)
    p.sidebar_on = p.sidebar_mode != "off";
  else if (saw_sidebar_on)
    p.sidebar_mode = p.sidebar_on ? "on" : "off";
  if (p.background_index < 0) p.background_index = 0;
  return p;
}
inline void SaveProfile(const std::string& dir, const Profile& p) {
  std::error_code ec;
  std::filesystem::create_directories(dir, ec);  // لا system() (S23-03)
  std::string tmp = ProfilePath(dir) + ".tmp";
  {
    std::ofstream out(tmp, std::ios::trunc);
    if (!out) return;
    out << "version=1\nlanguage=" << p.lang
        << "\nsearch_engine=" << p.search_engine
        << "\nbookmarks_bar=" << (p.bookmarks_bar ? "true" : "false")
        << "\nshow_shields_stats=" << (p.show_stats ? "true" : "false")
        << "\nshow_clock=" << (p.show_clock ? "true" : "false")
        << "\nclock_format=" << p.clock_format
        << "\nshow_rewards=" << (p.show_rewards ? "true" : "false")
        << "\nshow_background_image="
        << (p.show_background_image ? "true" : "false")
        << "\nshow_search_box=" << (p.show_search_box ? "true" : "false")
        << "\nhide_all_widgets=" << (p.hide_all_widgets ? "true" : "false")
        << "\nbackground_color=" << p.background_color
        << "\nntp_shows=" << p.ntp_shows
        << "\nbackground_index=" << p.background_index
        << "\nntp_views=" << p.ntp_views
        << "\nads_blocked=" << p.ads_blocked
        << "\ntrackers_blocked=" << p.trackers_blocked
        << "\nhttps_upgrades=" << p.https_upgrades
        << "\nbandwidth_saved_bytes=" << p.bandwidth_saved_bytes
        << "\ndownload_dir=" << p.download_dir
        << "\nshields_enabled_default=" << (p.shields_default ? "true" : "false")
        << "\ngpc_enabled=" << (p.gpc ? "true" : "false")
        << "\nbrave.history.retention_days=" << p.history_retention_days
        << "\nstartup=" << p.startup
        << "\nbookmarks_bar_always=" << (p.bookmarks_bar_always ? "true" : "false")
        << "\nvertical_tabs=" << (p.vertical_tabs ? "true" : "false")
        << "\nvertical_collapsed=" << (p.vertical_collapsed ? "true" : "false")
        << "\nsidebar_on=" << (p.sidebar_on ? "true" : "false")
        << "\nsidebar_mode=" << p.sidebar_mode
        << "\nappearance_mode=" << p.appearance_mode
        << "\nbrave.location_bar_is_wide="
        << (p.location_bar_is_wide ? "true" : "false")
        << "\nask_download_path=" << (p.ask_download_path ? "true" : "false")
        << "\nshow_shortcuts=" << (p.show_shortcuts ? "true" : "false")
        << "\nshortcuts_mode=" << p.shortcuts_mode
        << "\nsuspend_idle_minutes=" << p.suspend_idle_minutes << "\n";
    for (auto& s : p.shortcuts)
      out << "shortcut=" << s.first << "\t" << s.second << "\n";
    for (auto& b : p.blocked_shortcuts)
      out << "blocked_shortcut=" << b << "\n";
    for (auto& kv : p.sites) {
      // صيغة تسلسل Rust حرفيًا (9 حقول بعد المضيف) حتى
      // يقرأها SiteSettings::parse_into بلا فقدان تجميل
      // ثلاثي/بصمة/AutoShred/Reduce-Language.
      const SiteShields& s = kv.second;
      out << "site=" << kv.first << ";" << (s.enabled ? "true" : "false")
          << ";" << s.ads << ";" << s.cookies << ";" << s.https << ";"
          << s.cosmetic << ";" << s.fingerprint << ";"
          << (s.scripts_blocked ? "true" : "false") << ";" << s.auto_shred
          << ";" << (s.reduce_language ? "true" : "false") << "\n";
    }
    for (auto& line : p.unknown_lines) out << line << "\n";
    out.flush();
    if (!out) return;
  }
  // كتابة ذرية: القتل أثناء الحفظ لا يفسد البروفايل.
  std::filesystem::rename(tmp, ProfilePath(dir), ec);
}

// --- احتفاظ التاريخ (LINK-05 / TEAM7-INTEGRATION) ---
// مرآة PruneHistoryLines حُذفت: القصّ حي في Rust عبر
// onyx_link_history_prune (LinkRuntime::on_history_load
// فوق جسر browser-data) ويستدعيه المضيفان الحيان 6/7
// في كل مساراتهما. pref الاحتفاظ يبقى في البروفايل هنا
// قيمةً تمرر للقرار، لا قاعدة موازية.

inline const char* kBackgrounds[4] = {
    "linear-gradient(160deg,#000 0%,#1a1a1a 55%,#333 100%)",
    "linear-gradient(200deg,#111 0%,#2b2b2b 60%,#000 100%)",
    "radial-gradient(circle at 30% 20%,#3a3a3a,#000 70%)",
    "linear-gradient(160deg,#f5f5f5 0%,#d9d9d9 100%)"};

}  // namespace onyx
