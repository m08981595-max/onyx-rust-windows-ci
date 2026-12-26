// WAVE11-UI: أسطح الإعدادات وNTP ببنية Brave 1.101.67
// حرفيًا (بلا هوية؛ مرجع brave-onyx-compare-2026-12-20).
// نطاق منفصل عن فريق chrome: هذا الملف ملك فريق الأسطح وحده؛
// stage7_host.cc (تبويبات/شريط أدوات/قوائم) لا يُلمس إلا بسطر
// include هذا ونداء ApplyOnyxTheme في ShieldsPopup. يُضمَّن مرة
// واحدة بعد تعريف g_profile/g_profile_dir وHtmlEscape وFFI
// onyx_talk_ntp_visible/onyx_pdf_open_behavior، لا header عام.
#pragma once
#include "ntp_background.h"  // TEAM19: صورة NTP الفوتوغرافية

static std::string L(const char* ar, const char* en) {
  return g_profile.Ar() ? ar : en;
}
// CORE-NTP-FRECENCY: بلاطات الأكثر زيارة من تاريخ
// البروفايل العادي وحده بقرار ترتيب Rust المختبر
// (onyx_ntp_frecency_tiles_alloc). المستدعي يضمن
// نافذة عادية: private لا يقرأ history.txt أصلًا
// (OTR عند Brave بلا MostVisitedSites). قراءة ذيل
// الملف بسقف 16MiB معلن؛ قرار Rust يعالج آخر 50 ألف
// سطر ويرجع 12 بلاطة كحد أقصى بصيغة title\turl.
static std::vector<std::pair<std::string, std::string>> FrecencyTiles() {
  std::vector<std::pair<std::string, std::string>> tiles;
  std::ifstream in(g_profile_dir + "/history.txt",
                   std::ios::binary | std::ios::ate);
  if (!in) return tiles;
  std::streamoff size = in.tellg();
  const std::streamoff kCap = 16 << 20;
  std::streamoff start = size > kCap ? size - kCap : 0;
  in.seekg(start);
  std::string history((std::istreambuf_iterator<char>(in)),
                      std::istreambuf_iterator<char>());
  if (start > 0) {  // اسقط سطرًا مقطوعًا عند حد الذيل
    size_t nl = history.find('\n');
    history = nl == std::string::npos ? "" : history.substr(nl + 1);
  }
  std::string blocked;
  for (auto& b : g_profile.blocked_shortcuts) blocked += b + "\n";
  long long out_len = 0;
  int status = 0;
  char* raw = onyx_ntp_frecency_tiles_alloc(
      history.c_str(), blocked.c_str(),
      static_cast<long long>(std::time(nullptr)), 12, &out_len, &status);
  if (!raw || out_len < 0) {
    onyx_link_free(raw, out_len > 0 ? out_len : 0);
    return tiles;
  }
  std::string out(raw, static_cast<size_t>(out_len));
  onyx_link_free(raw, out_len);
  size_t i = 0;
  while (i < out.size()) {
    size_t j = out.find('\n', i);
    std::string line = out.substr(i, j == std::string::npos ? j : j - i);
    size_t tab = line.find('\t');
    if (tab != std::string::npos)
      tiles.push_back({line.substr(0, tab), line.substr(tab + 1)});
    if (j == std::string::npos) break;
    i = j + 1;
  }
  // سجل ترتيب قابل للفحص الحي (روابط آمنة للسجل فقط).
  std::string order;
  for (auto& t : tiles) order += (order.empty() ? "" : " ") +
                                 SafeUrlForLog(t.second);
  Log("NTP_FRECENCY_TILES",
      "count=" + std::to_string(tiles.size()) + " " + order);
  return tiles;
}
static std::string StartPageHtml(int blocked, int edit_index,
                                 bool private_window) {
  // صفحة بداية قريبة من Brave بهويتنا المحسنة (بندا
  // 32/33): بحث 540 (SearchBox.tsx)، بلاطة 72x107
  // وأيقونة 56 بنصف قطر 16 وفجوة 8 (gridSites)، إحصاء
  // أسفل البداية وتخصيص أسفل النهاية، لمسة ذهبية.
  bool ar = g_profile.Ar();
  // CORE-CUSTOMIZE: ntp_shows=blankpage كما
  // ShouldNewTabShowBlankpage (بروفايل عادي فقط؛
  // الخاصة لا ترثه). ترس التخصيص وحده يبقى للرجوع —
  // انحراف معلن عن فراغ Brave الكامل.
  if (!private_window && g_profile.ntp_shows == "blankpage") {
    return "<!doctype html><html lang=" + g_profile.lang +
           " dir=" + (ar ? "rtl" : "ltr") +
           "><head><meta charset=utf-8><title>New Tab</title>"
           "<style>body{margin:0;background:#202124;min-height:100vh}"
           ".gear{position:fixed;bottom:10px;inset-inline-end:10px;"
           "color:#e8eaed;text-decoration:none;font-size:18px}</style>"
           "</head><body><a class=gear href=\"onyx://customize\" "
           "title=\"" +
           L("تخصيص", "Customize") + "\" aria-label=\"" +
           L("تخصيص", "Customize") + "\">⚙</a></body></html>";
  }
  int bg = ((g_profile.background_index % 4) + 4) % 4;
  bool light = false;
  std::string fg = "#fff";
  // WAVE13-UI: الافتراضي صورة ساحل جوي ساطعة مولَّدة
  // (نفس أصل Rust start_page) أقرب لمرجع Brave من جبل
  // الغروب الداكن؛ «خلفية تالية» تدور معالجاتها.
  // إزاحة -43px أفقيًا تعوّض سكة
  // 42+1 فتتصل الصورة تحت زجاجها بلا قفزة.
  // تدوير الخلفية اليومي (RegisterNewTabView) يمر
  // بالأربعة، فكلها الصورة نفسها بمعالجات زجاجية
  // مختلفة — لا عودة لخلفيات داكنة مسطحة تكسر المرآة
  // في أغلب الإقلاعات (لقطة جولة ثانية أثبتتها).
  // WAVE13-UI: ساحل جوي ساطع كما مرجع Brave؛ غطاء
  // خفيف جدًا أسفل الصورة فقط لقراءة البطاقات.
  static const char* kPhotoOverlays[4] = {
      "linear-gradient(rgba(0,0,0,0) 55%,rgba(0,20,30,.18))",
      "linear-gradient(rgba(0,30,40,.06),rgba(0,20,30,.22))",
      "linear-gradient(rgba(0,0,0,0) 45%,rgba(0,25,35,.24))",
      "linear-gradient(rgba(10,30,40,.10),rgba(0,20,30,.28))"};
  // CORE-CUSTOMIZE: show_background_image=false خلفية
  // سادة، ولون Brave المختار (صلب/تدرج مسموح فقط عند
  // القراءة والتطبيق) يحل محل الصورة؛ غيرهما الصورة.
  std::string bg_css;
  if (!private_window && !g_profile.show_background_image) {
    bg_css = "#202124";
  } else if (!private_window &&
             g_profile.background_type == "custom_image") {
    // CORE-CUSTOMIZE-BACKGROUND-LIST: مخصصة عادية فقط،
    // تُقرأ وتُتحقق من جديد عند كل عرض وتُضمَّن
    // data URI محليًا (لا طلب شبكي ولا مخطط جديد)؛
    // عشوائي يبدّل القائمة بإنتروبيا نظام عند كل فتح
    // وأول صالح يُعرض فمفقود/فاسد يُتخطى، وكلها
    // فاسدة/مفقودة تسقط للافتراضية بسجل صريح، وطبقة
    // الافتراضية تحتها ففشل فكّ العارض لا يفرّغها.
    // خاصة لا تقرأ ملف العادية أصلًا.
    std::string bytes, reason, chosen;
    onyx::CustomBackgroundInfo info;
    int skipped = 0;
    if (onyx::ChooseCustomBackground(
            g_profile_dir, g_profile.custom_backgrounds,
            g_profile.custom_background_random,
            g_profile.custom_background,
            onyx::CustomBackgroundEntropy(), &bytes, &info, &chosen,
            &skipped, &reason)) {
      bg_css = std::string(kPhotoOverlays[bg]) + ",url(data:" +
               info.mime + ";base64," + onyx::Base64Encode(bytes) +
               ") center/cover no-repeat fixed,url(data:image/jpeg;"
               "base64," +
               kNtpBackgroundJpegB64 +
               ") -43px center/calc(100% + 43px) 100% no-repeat fixed";
      Log("NTP_CUSTOM_BACKGROUND_SHOWN",
          "name=" + chosen + " format=" + info.format + " bytes=" +
              std::to_string(bytes.size()) + " random=" +
              (g_profile.custom_background_random ? "1" : "0") +
              " list=" +
              std::to_string(g_profile.custom_backgrounds.size()) +
              " skipped=" + std::to_string(skipped));
    } else {
      Log("NTP_CUSTOM_BACKGROUND_FALLBACK", "reason=" + reason);
      bg_css = std::string(kPhotoOverlays[bg]) +
               ",url(data:image/jpeg;base64," + kNtpBackgroundJpegB64 +
               ") -43px center/calc(100% + 43px) 100% no-repeat fixed";
    }
  } else if (!private_window &&
             g_profile.background_type == "color" &&
             !g_profile.background_color.empty()) {
    bg_css = g_profile.background_color;
  } else {
    bg_css = std::string(kPhotoOverlays[bg]) +
             ",url(data:image/jpeg;base64," + kNtpBackgroundJpegB64 +
             ") -43px center/calc(100% + 43px) 100% no-repeat fixed";
  }
  std::string card = "rgba(18,24,28,.68)";
  std::string border = "rgba(255,255,255,.18)";
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
                  " dir=" + (ar ? "rtl" : "ltr") +
                  "><head><meta charset=utf-8><title>New Tab</title><style>";
  h += "body{margin:0;font-family:sans-serif;color:" + fg +
       ";background:" + bg_css + ";min-height:100vh}"
       "a{color:inherit}"
       ".wrap{max-width:760px;margin:0 auto;text-align:center;padding:64px 20px 170px}"
       // FIX-A: صندوق بحث المحرك المختار بعرض Brave
       // المتناسق (~560×48)، لا صندوق مساعد.
       "form{margin:0 auto;max-width:560px}"
       ".searchbox{display:flex;align-items:center;gap:10px;height:48px;"
       "border-radius:12px;background:#fff;"
       "border:1px solid rgba(0,0,0,.08);padding:0 16px;"
       "box-shadow:0 4px 18px rgba(0,0,0,.28)}"
       ".searchbox svg{flex:0 0 auto;color:#5f6368}"
       ".searchbox input{flex:1;border:0;background:transparent;color:#202124;"
       "font-size:15px;outline:none;min-width:0}"
       ".grid{display:flex;gap:12px;justify-content:center;flex-wrap:wrap;"
       "margin-top:28px}"
       ".tile{width:72px;height:86px;display:flex;flex-direction:column;"
       "align-items:center;gap:9px;text-decoration:none;font-size:13px;"
       "text-shadow:0 1px 6px rgba(0,0,0,.6);"
       "position:relative;padding-top:4px;border-radius:12px}"
       ".tile:hover{background:rgba(199,178,128,.08)}"
       ".tile:focus-visible,.customize a:focus-visible{outline:2px solid #c7b280;outline-offset:2px}"
       ".tile .ic{color:#c7b280}"
       ".tile:hover .ic{border-color:rgba(199,178,128,.65)}"
       ".tile .ic{width:48px;height:48px;border-radius:50%;"
       "background:rgba(255,255,255,.94);"
       "box-shadow:0 4px 14px rgba(0,0,0,.30);"
       "display:flex;align-items:center;justify-content:center;"
       "font-size:20px;font-weight:700;color:#202124}"
       ".tile .lb{max-width:84px;font-size:12px;white-space:nowrap;overflow:hidden;"
       "text-overflow:ellipsis}"
       ".tile .ops{position:absolute;top:-6px;inset-inline-end:-4px;display:none;gap:2px}"
       ".tile:hover .ops{display:flex}"
       ".tile .ops a{background:" + card + ";border:1px solid " + border +
       ";border-radius:999px;width:20px;height:20px;line-height:20px;"
       "font-size:11px;text-align:center;text-decoration:none}"
       ".tile[draggable=true]{cursor:grab}"
       ".editcard{margin:22px auto 0;max-width:540px;background:" + card +
       ";border:1px solid " + border + ";border-radius:14px;padding:16px;"
       "display:flex;flex-direction:column;gap:10px;text-align:start}"
       ".editcard input{height:38px;border-radius:8px;border:1px solid " + border +
       ";background:transparent;color:" + fg + ";padding:0 12px;font-size:14px}"
       ".editcard button{height:38px;border-radius:999px;border:0;cursor:pointer;"
       "background:#c7b280;color:#000;font-weight:700}"
       // WAVE11-UI: بطاقتا أسفل Brave (Stats/Rewards)
       // بعرض شبه كامل؛ News غائبة كانحراف معلن (محلي).
       ".cards{position:fixed;bottom:24px;inset-inline:24px;display:flex;"
       "gap:16px;align-items:stretch;justify-content:space-between}"
       ".card{flex:0 1 540px;min-height:116px;box-sizing:border-box;"
       "background:rgba(18,22,24,.78);border:1px solid rgba(255,255,255,.14);"
       "border-radius:16px;padding:16px 20px;text-align:start;"
       "backdrop-filter:blur(12px) saturate(1.1);"
       "box-shadow:0 8px 30px rgba(0,0,0,.35)}"
       ".card h3{margin:0 0 14px;font-size:12px;letter-spacing:1.5px;"
       "font-weight:700;color:#e8eaed}"
       ".card .vals{display:flex;gap:12px}"
       ".card .vals>div{flex:1}"
       ".card .v{font-size:22px;font-weight:700;line-height:1.15}"
       ".card .v small{font-size:13px;font-weight:600}"
       ".card .t{color:#cfd3d8;font-size:12px;margin-top:2px}"
       ".card .cta{display:inline-block;margin-top:6px;background:rgba(255,255,255,.16);"
       "color:#fff;text-decoration:none;border-radius:999px;padding:9px 18px;"
       "font-size:13.5px;font-weight:600}"
       ".card p{margin:0 0 8px;font-size:13.5px;color:#e8eaed;line-height:1.5}"
       ".gear{position:fixed;bottom:10px;inset-inline-end:10px;width:30px;"
       "height:30px;display:grid;place-items:center;color:#fff;"
       "text-decoration:none;text-shadow:0 1px 6px rgba(0,0,0,.6)}"
       "@media (max-width:900px){.wrap{padding:40px 14px 30px}"
       ".cards{position:static;flex-direction:column;margin:22px 16px 40px}}"
       // FIX-A تجاوب: صغيرة/قصيرة لا تُزحم، ومكبرة/
       // ملء شاشة تتسع بتناسق لا تبقى مقاس نافذة صغيرة.
       "@media (max-width:640px){.wrap{padding:28px 12px 24px}"
       ".clock{font-size:44px}.searchbox{height:44px}"
       ".tile{width:64px}.cards{margin:18px 12px 32px}}"
       "@media (max-height:640px){.wrap{padding-top:28px;padding-bottom:24px}"
       ".cards{position:static;flex-direction:column;margin:22px 16px 40px}}"
       "@media (min-width:1600px){.wrap{max-width:880px;padding-top:88px}"
       "form{max-width:620px}.clock{font-size:76px}}"
       // MTRR-04: إشعار إزالة بلاطة على NTP كما
       // SiteRemovalNotification في Brave: شريط سفلي
       // متمركز بنص وتراجع وإغلاق؛ شكله مؤقت حتى
       // مقارنة جنب-بجنب وحكم عبد الله.
       ".undo-notice{position:fixed;bottom:150px;left:50%;"
       "transform:translateX(-50%);z-index:50;display:flex;"
       "gap:18px;align-items:center;background:rgba(32,33,36,.94);"
       "color:#e8eaed;border:1px solid rgba(255,255,255,.22);"
       "border-radius:10px;padding:12px 20px;font-size:14px;"
       "box-shadow:0 8px 30px rgba(0,0,0,.4);white-space:nowrap}"
       ".undo-notice a{color:#8ab4f8;text-decoration:none;"
       "font-weight:700}"
       ".undo-notice .x{color:#e8eaed;font-weight:400}"
       ".choose{max-width:568px;margin:32px auto 0;background:#fff;color:#202124;"
       "border:1px solid rgba(199,178,128,.55);border-radius:18px;padding:22px;"
       "backdrop-filter:blur(10px);box-shadow:0 12px 36px rgba(0,0,0,.4)}"
       ".choose h2{margin:0 0 6px;font-size:20px}.choose p{margin:0 0 16px;color:#5f6368;font-size:14px}"
       ".choose .opts{display:flex;gap:10px;justify-content:center;flex-wrap:wrap}"
       ".choose a{padding:12px 22px;border-radius:999px;border:1px solid rgba(199,178,128,.6);"
       "text-decoration:none;font-weight:700;background:rgba(199,178,128,.12)}"
       ".choose a:hover{background:#c7b280;color:#000}"
       ".clock{font-size:64px;font-weight:300;line-height:1.1;"
       "margin:0 0 18px;text-shadow:0 2px 14px rgba(0,0,0,.45)}"
       "</style></head><body><div class=wrap>";
  // CORE-CUSTOMIZE: ساعة NTP حقيقية كما clock.tsx؛
  // التنسيق "" لغة النظام، 12/24 صريح، وتتحدث دوريًا.
  if (!private_window && g_profile.show_clock) {
    std::string hour12 = g_profile.clock_format == "12"
                             ? ",hour12:true"
                             : (g_profile.clock_format == "24"
                                    ? ",hour12:false"
                                    : "");
    h += "<div class=clock id=ntp-clock role=timer aria-label=\"" +
         L("الساعة", "Clock") +
         "\"></div><script>(function(){var el=document."
         "getElementById('ntp-clock');function tick(){el.textContent="
         "new Intl.DateTimeFormat(undefined,{hour:'numeric',"
         "minute:'2-digit'" +
         hour12 +
         "}).format(new Date());}tick();setInterval(tick,10000);})();"
         "</script>";
  }
  if (!private_window && g_profile.search_engine.empty()) {
    // قرار عبد الله: أول تشغيل يسأل، ولا بحث قبل الاختيار.
    h += "<div class=choose role=dialog aria-label=\"" +
         L("اختر محرك البحث", "Choose your search engine") +
         "\"><h2>" + L("اختر محرك البحث", "Choose your search engine") +
         "</h2><p>" +
         L("هيتحفظ اختيارك في البروفايل، وتقدر تغيّره من الإعدادات في أي وقت.",
           "Your choice is saved in your profile and can be changed in Settings.") +
         "</p><div class=opts>"
         "<a href=\"onyx://newtab?set=search_engine:duckduckgo\">DuckDuckGo</a>"
         "<a href=\"onyx://newtab?set=search_engine:google\">Google</a>"
         "<a href=\"onyx://newtab?set=search_engine:bing\">Bing</a>"
         "</div></div>";
  } else if (g_profile.search_engine.empty()) {
    // خاصة بلا محرك مختار بعد: الاختيار يُحفظ من نافذة
    // عادية فقط (روابط set محظورة في الخاصة أصلًا)،
    // فلا صندوق بحث يرسل لLeo/صفحة مؤقتة ولا روابط ميتة.
    h += "<div class=choose role=dialog aria-label=\"" +
         L("اختر محرك البحث", "Choose your search engine") +
         "\"><h2>" + L("اختر محرك البحث", "Choose your search engine") +
         "</h2><p>" +
         L("لسه ما اخترتش محرك بحث. اختره من نافذة عادية، وبعدها بحث النافذة الخاصة هيروح لنفس المحرك المختار.",
           "No search engine chosen yet. Choose one in a normal window; private-window search will then use that chosen engine.") +
         "</p></div>";
  } else if (g_profile.show_search_box) {
    // FIX-A: بحث NTP يذهب لمحرك البحث المختار مباشرة
    // (SearchAction من البروفايل، خاصة وعادية سواء)،
    // لا لصفحة Leo/المساعد — المساعد زر/قائمة مستقلان.
    // CORE-CUSTOMIZE: show_search_box=false يخفيه كما
    // search.tsx (اختيار المحرك أول تشغيل يسبقه بقرارنا).
    std::string engine = g_profile.search_engine == "google" ? "Google"
        : g_profile.search_engine == "bing" ? "Bing" : "DuckDuckGo";
    h += "<form action=\"" + g_profile.SearchAction() +
         "\" method=get role=search><div class=searchbox>"
         "<svg width=20 height=20 viewBox='0 0 24 24' fill='none' aria-hidden='true'><circle cx='10.5' cy='10.5' r='6.5' stroke='currentColor' stroke-width='2'/><path d='M15.5 15.5 L21 21' stroke='currentColor' stroke-width='2' stroke-linecap='round'/></svg>"
         "<input name=q type=search placeholder=\"" +
         L("ابحث بـ ", "Search with ") + engine + "..." +
         "\" aria-label=\"" + L("ابحث بـ ", "Search with ") + engine +
         "\" autofocus></div></form><div class=grid>";
  }
  else
    h += "<div class=grid>";
  // CORE-NTP-FRECENCY: private بلا بلاطات إطلاقًا
  // (لا تاريخ العادي ولا مفضلاته؛ OTR عند Brave بلا
  // MostVisitedSites). العادية: مفضلة يدوية قابلة
  // للتحرير/السحب/الإضافة، أو الأكثر زيارة مرتبة من
  // التاريخ المحلي وحذف بلاطتها حجب موقعها لا حذف
  // تاريخ (AddOrRemoveBlockedUrl في الأصل). التبديل
  // بين الوضعين من التخصيص/المظهر، والقائمة اليدوية
  // محفوظة كما هي أثناء وضع الأكثر زيارة.
  if (!private_window && g_profile.show_shortcuts &&
      g_profile.shortcuts_mode == "frecency") {
    for (auto& tile : FrecencyTiles()) {
      h += "<span class=tile>"
           "<a href=\"" + HtmlEscape(tile.second) +
           "\" style='text-decoration:none;color:inherit;display:flex;"
           "flex-direction:column;align-items:center;gap:7px'>"
           "<span class=ic>" + HtmlEscape(tile.first.substr(0, 1)) +
           "</span><span class=lb>" + HtmlEscape(tile.first) + "</span></a>"
           "<span class=ops><a title=\"" + L("إخفاء", "Hide") +
           "\" href=\"onyx://newtab?action=tile-block&url=" +
           UrlEncode(tile.second) + "\">×</a></span></span>";
    }
  } else if (!private_window && g_profile.show_shortcuts) {
    // بلاطات قابلة للتحرير والحذف والسحب وإضافة جديد
    // (editTopSite في Brave: عنوان+رابط، وحذف من القائمة).
    for (size_t i = 0; i < g_profile.shortcuts.size(); ++i) {
      auto& sc = g_profile.shortcuts[i];
      std::string idx = std::to_string(i);
      h += "<span class=tile draggable=true data-i=" + idx + ">"
           "<a href=\"" + HtmlEscape(sc.second) +
           "\" style='text-decoration:none;color:inherit;display:flex;"
           "flex-direction:column;align-items:center;gap:7px'>"
           "<span class=ic>" + HtmlEscape(sc.first.substr(0, 1)) +
           "</span><span class=lb>" + HtmlEscape(sc.first) + "</span></a>"
           "<span class=ops><a title=\"" + L("تحرير", "Edit") +
           "\" href=\"onyx://newtab?edit=" + idx + "\">✎</a>"
           "<a title=\"" + L("حذف", "Remove") +
           "\" href=\"onyx://newtab?action=tile-remove&i=" + idx +
           "\">×</a></span></span>";
    }
    h += "<a class=tile href=\"onyx://newtab?edit=-1\">"
         "<span class=ic>+</span><span class=lb>" +
         L("إضافة اختصار", "Add shortcut") + "</span></a>"
         "<script>var dragI=null;"
         "document.querySelectorAll('.tile[data-i]').forEach(function(t){"
         "t.addEventListener('dragstart',function(e){dragI=t.dataset.i;"
         "e.dataTransfer.setData('text/plain',dragI)});"
         "t.addEventListener('dragover',function(e){e.preventDefault()});"
         "t.addEventListener('drop',function(e){e.preventDefault();"
         "var from=e.dataTransfer.getData('text/plain')||dragI;"
         "if(from!==null&&from!==t.dataset.i)"
         "location.href='onyx://newtab?action=tile-move&from='+from+'&to='+t.dataset.i;});"
         "});</script>";
  }
  if (!private_window && g_profile.shortcuts_mode != "frecency" &&
      edit_index >= -1) {
    bool adding = edit_index == -1 ||
                  edit_index >= static_cast<int>(g_profile.shortcuts.size());
    std::string title = adding ? "" : g_profile.shortcuts[edit_index].first;
    std::string url = adding ? "" : g_profile.shortcuts[edit_index].second;
    h += "<form class=editcard action=\"onyx://newtab\" method=get>"
         "<input type=hidden name=action value=" +
         std::string(adding ? "tile-add" : "tile-edit") + ">"
         "<input type=hidden name=i value=" + std::to_string(edit_index) + ">"
         "<label>" + L("الاسم", "Name") +
         "</label><input name=title value=\"" + HtmlEscape(title) +
         "\" autofocus><label>" + L("الرابط", "URL") +
         "</label><input name=url value=\"" + HtmlEscape(url) +
         "\" placeholder=\"https://…\"><button>" +
         L("حفظ", "Save") + "</button>"
         "<a href=\"onyx://newtab\" style='text-align:center'>" +
         L("إلغاء", "Cancel") + "</a></form>";
  }
  h += "</div></div>";
  // MTRR-04: إشعار التراجع على NTP نفسه (لا رابط
  // تخصيص فقط): يظهر بعد حجب frecency أو حذف مفضلة،
  // وينتهي بعد 3ث كما notification.tsx في Brave
  // (setTimeout 3000) أو بالإغلاق أو بالتراجع.
  // انتهاؤه يُفحص عند العرض والفعل معًا في المضيف،
  // وسكربت الصفحة يخفيه بصريًا عند المهلة نفسها.
  if (!private_window && !g_ntp_undo.kind.empty() &&
      NowS() < g_ntp_undo.expires_s) {
    long long remain_ms = static_cast<long long>(
        (g_ntp_undo.expires_s - NowS()) * 1000);
    if (remain_ms < 0) remain_ms = 0;
    h += "<div class=undo-notice role=alert id=ntp-undo-notice>"
         "<span>" +
         L("تمت إزالة الاختصار", "Shortcut removed") +
         "</span><a href=\"onyx://newtab?action=tile-undo\">" +
         L("تراجع", "Undo") + "</a>";
    if (g_ntp_undo.kind == "blocked")
      h += "<a href=\"onyx://newtab?action=tile-restore-blocked\">" +
           L("استعادة الكل", "Restore all") + "</a>";
    h += "<a class=x title=\"" + L("إغلاق", "Close") +
         "\" aria-label=\"" + L("إغلاق", "Close") +
         "\" href=\"onyx://newtab?action=tile-undo-dismiss\">×</a>"
         "</div><script>setTimeout(function(){var e=document."
         "getElementById('ntp-undo-notice');if(e)e.remove();}," +
         std::to_string(remain_ms) + ");</script>";
    Log("NTP_UNDO_NOTICE_SHOWN",
        "kind=" + g_ntp_undo.kind +
            " remain_ms=" + std::to_string(remain_ms));
  }
  // WAVE11-UI: بطاقتا Stats/Rewards أسفل كما Brave
  // وترس تخصيص وحيد بزاوية النهاية. Talk/News خارج
  // NTP (محلي معلن). CORE-CUSTOMIZE: show_rewards
  // يحكم بطاقة المكافآت، وhide_all_widgets يخفي
  // بطاقات الأدوات (المكافآت هنا) لا الإحصاء، كما
  // getCryptoContent في الأصل.
  if (!private_window) {
    long long total = g_profile.ads_blocked + g_profile.trackers_blocked;
    long long kb = g_profile.bandwidth_saved_bytes / 1024;
    long long secs = total * 50 / 1000;
    h += "<div class=cards>";
    if (g_profile.show_stats)
      h += "<div class=card><h3>" + L("إحصائيات", "STATS") +
           "</h3><div class=vals>"
           "<div><div class=v style='color:#fb542b'>" +
           std::to_string(total) + "</div><div class=t>" +
           L("المتعقبات والإعلانات المحجوبة", "Trackers & ads blocked") +
           "</div></div>"
           "<div><div class=v style='color:#a8c7fa'>" +
           std::to_string(kb) + " <small>KB</small></div><div class=t>" +
           L("كيلوبايت تم توفيرها", "Bandwidth saved") +
           "</div></div>"
           "<div><div class=v>" + std::to_string(secs) +
           " <small>" + L("ثانية", "Seconds") +
           "</small></div><div class=t>" +
           L("الوقت الذي تم توفيره", "Time saved") +
           "</div></div></div></div>";
    if (g_profile.show_rewards && !g_profile.hide_all_widgets)
      h += "<div class=card><h3><span style='color:#fb542b'>▲</span> " +
           L("المكافآت", "REWARDS") + "</h3><p>" +
           L("احصل على مكافأة مقابل الإعلانات الخاصة التي تراها في ONYX RUST",
             "Get paid for private ads you see in ONYX RUST") +
           "</p><a class=cta href=\"onyx://rewards\">" +
           L("ابدأ في استخدام Rewards", "Start using Rewards") +
           "</a></div>";
    h += "</div>"
         "<a class=gear href=\"onyx://customize\"  // CUSR-05: ترس Brave للوحة التخصيص title=\"" +
         L("تخصيص", "Customize") +
         "\" aria-label=\"" + L("تخصيص", "Customize") +
         "\"><svg width=18 height=18 viewBox='0 0 24 24' fill=none "
         "stroke=currentColor stroke-width=2><path d='M12 8.6a3.4 3.4 0 1 0 .001 0'/>"
         "<path d='M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1"
         "M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1'/></svg></a>";
  }
  h += "</body></html>";
  return h;
}

static std::string ToggleLink(const std::string& key, bool on) {
  return "<a class=toggle href=\"onyx://settings?set=" + key + ":" +
         (on ? "false" : "true") + "\" role=switch aria-checked=" +
         (on ? "true" : "false") + "><span class=\"switch" +
         (on ? " on" : "") + "\"><span class=knob></span></span>" +
         L(on ? "مفعّل" : "موقوف", on ? "On" : "Off") + "</a>";
}
static std::string ChoiceLinks(const std::string& key,
                               const std::vector<std::pair<std::string, std::string>>& opts,
                               const std::string& current) {
  std::string h = "<span class=choices>";
  for (auto& o : opts)
    h += "<a class=\"choice" + std::string(o.first == current ? " sel" : "") +
         "\" href=\"onyx://settings?set=" + key + ":" + o.first + "\">" +
         o.second + "</a>";
  return h + "</span>";
}
// CORE-CUSTOMIZE-BACKGROUND-LIST: ضوابط قائمة الخلفية
// المخصصة (حتى 48، عشوائي/مختارة، إزالة عنصر، إفراغ)
// مشتركة بين التخصيص والمظهر. معاينة مصغرة data-URI
// في التخصيص العادي فقط وبسقف تضمين معلن (512KiB
// للصورة و2MiB مجموعًا؛ أكبر من ذلك بلاطة مرقمة لا
// تضمين) لأن لا مخطط موارد فرعية عندنا كما
// chrome://custom-wallpaper عند Brave. خاصة: لا عدد
// ولا معاينة ولا أسماء من بروفايل العادية.
static std::string CustomBackgroundControls(const std::string& base,
                                            bool preview,
                                            bool private_window) {
  if (private_window)
    return L("غير متاحة في النافذة الخاصة.",
             "Not available in a private window.");
  const auto& list = g_profile.custom_backgrounds;
  bool using_custom = g_profile.background_type == "custom_image";
  bool random = g_profile.custom_background_random;
  std::string ctl =
      std::string(using_custom && random
                      ? L("عشوائي من القائمة", "Random from list")
                  : using_custom ? L("مختارة الآن", "Selected")
                  : !list.empty() ? L("محفوظة", "Saved")
                                  : L("لا صورة", "None")) +
      " (" + std::to_string(list.size()) + "/48)";
  if (list.size() < onyx::kCustomBackgroundMaxList)
    ctl += " <a class=choice href=\"" + base +
           "?action=bg-choose\">" +
           L("إضافة صور", "Add images") + "</a>";
  else
    ctl += " " + L("القائمة ممتلئة", "List full");
  if (!list.empty() && !(using_custom && random))
    ctl += " <a class=choice href=\"" + base +
           "?action=bg-use-random\">" +
           L("عشوائي", "Random") + "</a>";
  if (using_custom)
    ctl += " <a class=choice href=\"" + base +
           "?action=bg-use-default\">" +
           L("الافتراضية", "Default") + "</a>";
  if (!list.empty())
    ctl += " <a class=choice href=\"" + base +
           "?action=bg-clear-customs\">" +
           L("إفراغ القائمة", "Clear list") + "</a>";
  if (!list.empty()) {
    ctl += "<div style='display:flex;flex-wrap:wrap;gap:8px;"
           "margin-top:8px'>";
    size_t embedded = 0;
    for (size_t i = 0; i < list.size(); ++i) {
      const std::string& name = list[i];
      bool selected = using_custom && !random &&
                      name == g_profile.custom_background;
      ctl += "<span style='display:inline-block;text-align:center;"
             "font-size:12px'>";
      std::string thumb;
      if (preview) {
        std::error_code ec;
        auto size = std::filesystem::file_size(
            onyx::CustomBackgroundPath(g_profile_dir, name), ec);
        if (!ec && size <= (512u << 10) &&
            embedded + size <= (2u << 20)) {
          std::string bytes, reason;
          onyx::CustomBackgroundInfo info;
          if (onyx::ReadCustomBackground(g_profile_dir, name, &bytes,
                                         &info, &reason)) {
            embedded += bytes.size();
            thumb = "<img alt='' width=72 height=44 "
                    "style='object-fit:cover;border-radius:8px;"
                    "display:block;border:2px solid " +
                    std::string(selected ? "#1a73e8" : "#888") +
                    "' src=\"data:" + info.mime + ";base64," +
                    onyx::Base64Encode(bytes) + "\">";
          }
        }
      }
      if (thumb.empty())
        thumb = "<span style='width:72px;height:44px;display:flex;"
                "align-items:center;justify-content:center;"
                "border-radius:8px;border:2px solid " +
                std::string(selected ? "#1a73e8" : "#888") + "'>" +
                std::to_string(i + 1) + "</span>";
      ctl += thumb;
      if (selected)
        ctl += L("مختارة", "Selected");
      else
        ctl += "<a href=\"" + base +
               "?action=bg-use-custom&name=" + name + "\">" +
               L("استعمال", "Use") + "</a>";
      ctl += " <a href=\"" + base +
             "?action=bg-remove-custom-item&name=" + name +
             "\" aria-label=\"" + L("إزالة", "Remove") + " " +
             std::to_string(i + 1) + "\">" +
             L("إزالة", "Remove") + "</a></span>";
    }
    ctl += "</div>";
  }
  if (!g_custom_background_notice.empty()) {
    const std::string& n = g_custom_background_notice;
    ctl += "<div class=muted role=alert>" +
           std::string(
               n == "too-large"
                   ? L("صورة أكبر من 4MiB، لم تُحفظ.",
                       "An image is larger than 4MiB; not saved.")
               : n == "unsupported-format"
                   ? L("صيغة غير مدعومة؛ JPG أو PNG أو GIF فقط.",
                       "Unsupported format; JPG, PNG or GIF only.")
               : n == "dimensions"
                   ? L("أبعاد صورة خارج الحد، لم تُحفظ.",
                       "Image dimensions are out of range; not saved.")
               : n == "list-full"
                   ? L("القائمة ممتلئة (48)، لم تُضف صورة أخرى.",
                       "List is full (48); no more images added.")
               : n == "missing"
                   ? L("ملف صورة محفوظة مفقود؛ تُعرض الافتراضية.",
                       "A saved image file is missing; showing the "
                       "default.")
                   : L("ملف فاسد أو غير مقروء، لم يُحفظ.",
                       "A file is corrupt or unreadable; not saved.")) +
           "</div>";
  }
  return ctl;
}
static std::string SettingsHtml(const std::string& section, int scroll,
                                bool private_window) {
  // WAVE11-UI: إعدادات Brave 1.101.67 بنيويًا —
  // تنقّل 266 بترتيب Brave الحرفي (Sync غائب كانحراف
  // محلي معلن فقط)، محتوى 682 فاتح، الافتتاح على
  // Get started مباشرة (لا رقائق نظرة عامة)،
  // والبروفايل داخل Get started لا زر حساب بالأدوات.
  bool ar = g_profile.Ar();
  auto pref = [](const char* key, const std::string& dflt) {
    std::string k = std::string(key) + "=";
    for (auto& u : g_profile.unknown_lines)
      if (u.rfind(k, 0) == 0) return u.substr(k.size());
    return dflt;
  };
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
      " dir=" + (ar ? "rtl" : "ltr") +
      "><head><meta charset=utf-8><title>" +
      (ar ? "الإعدادات" : "Settings") + "</title><style>"
      "*{box-sizing:border-box}"
      "body{background:#fff;color:#202124;"
      "font-family:'Noto Sans Arabic','Segoe UI',sans-serif;margin:0}"
      "a{color:#202124}.layout{display:flex;margin:0;"
      "align-items:flex-start;gap:0}"
      // FIX-C متجاوب: تنقل ومحتوى بنسب من النافذة
      // لا 266/682 ثابتة مضبوطة على صغير فتضيع
      // مكبّرًا/ملء شاشة (مرآة settings_main_width).
      "nav{width:clamp(220px,18vw,300px);"
      "flex:0 0 clamp(220px,18vw,300px);padding:26px 6px;"
      "position:sticky;top:0;height:100vh;overflow-y:auto;"
      "scrollbar-width:none}"
      "nav::-webkit-scrollbar{display:none}"
      "nav a{display:flex;align-items:center;gap:12px;padding:9px 16px;"
      "min-height:40px;border-radius:10px;text-decoration:none;"
      "color:#3c4043;font-size:14px;white-space:nowrap}"
      "nav a:hover{background:#f1f3f4}"
      "nav a.active{color:#1a73e8;font-weight:650}"
      "nav a.active svg{color:#1a73e8}"
      "nav a:focus-visible,.choice:focus-visible,.toggle:focus-visible"
      "{outline:2px solid #1a73e8;outline-offset:2px}"
      "nav a svg{flex:0 0 auto;color:#5f6368}"
      "nav .sep{border-top:1px solid #e8eaed;margin:12px 16px}"
      "nav .brandline{display:flex;align-items:center;gap:10px;"
      "font-weight:700;font-size:21px;padding:2px 16px 22px;color:#202124}"
      "main{flex:1 1 auto;min-width:0;"
      "width:min(57vw,1120px);max-width:calc(100vw - "
      "clamp(220px,18vw,300px) - 48px);"
      "margin-inline:auto;padding:26px 0 60px}"
      ".panel{background:#f8f9fa;border-radius:16px;"
      "padding:clamp(14px,2vw,22px) clamp(14px,2.4vw,26px) "
      "clamp(16px,2.4vw,26px);margin-top:18px}"
      "h2{scroll-margin-top:18px;font-size:16px;font-weight:700;"
      "color:#202124;margin:4px 0 14px}"
      "h2.sub{margin-top:26px}"
      ".row{display:flex;justify-content:space-between;align-items:center;"
      "gap:16px;padding:12px 18px;background:#fff;"
      "border:1px solid #e8eaed;border-bottom:0;font-size:14px;"
      "min-height:52px;line-height:1.45;text-decoration:none}"
      ".row>div:first-child{min-width:0;overflow-wrap:anywhere}"
      ".row>div:last-child{flex:0 1 auto;min-width:0}"
      ".row.last{border-bottom:1px solid #e8eaed;border-radius:0 0 12px 12px}"
      ".row.first{border-radius:12px 12px 0 0}"
      ".row.only{border-bottom:1px solid #e8eaed;border-radius:12px}"
      "a.row:hover{background:#f8f9fa}"
      ".chev{color:#5f6368;font-size:18px}"
      ".muted{color:#5f6368;font-size:12.5px;margin-top:3px;line-height:1.5}"
      ".toggle{display:inline-flex;align-items:center;gap:9px;"
      "text-decoration:none;white-space:nowrap;font-size:13px}"
      ".switch{width:40px;height:20px;border-radius:999px;background:#bdc1c6;"
      "display:inline-flex;align-items:center;padding:2px;flex:0 0 auto}"
      ".switch .knob{width:16px;height:16px;border-radius:50%;background:#fff;"
      "box-shadow:0 1px 3px rgba(0,0,0,.3)}"
      ".switch.on{background:#1a73e8;justify-content:flex-end}"
      ".choices{display:flex;flex-wrap:wrap;gap:6px;justify-content:flex-end}"
      ".choice{text-decoration:none;border:1px solid #dadce0;"
      "border-radius:999px;padding:6px 14px;white-space:nowrap;"
      "font-size:13px;display:inline-block;background:#fff;color:#3c4043}"
      ".choice:hover{background:#f1f3f4}"
      ".choice.sel{background:#1a73e8;color:#fff;border-color:#1a73e8;"
      "font-weight:700}"
      ".searchwrap{position:relative}"
      ".searchwrap svg{position:absolute;inset-inline-start:16px;top:50%;"
      "transform:translateY(-50%);color:#5f6368;pointer-events:none}"
      "#q{width:100%;height:42px;border-radius:10px;border:1px solid #dadce0;"
      "background:#fff;color:#202124;padding:0 46px;font-size:14px;"
      "outline:none;font-family:inherit}"
      "#q:focus{border-color:#1a73e8;box-shadow:0 0 0 3px rgba(26,115,232,.15)}"
      ".big{font-size:22px;font-weight:800;color:#202124}"
      ".swatches{display:flex;flex-wrap:wrap;gap:10px;padding:6px 2px}"
      ".sw{width:52px;height:52px;border-radius:50%;display:grid;"
      "place-items:center;text-decoration:none;color:#fff;font-weight:800;"
      "border:3px solid transparent}"
      ".sw.sel{border-color:#1a73e8}"
      ".nameinput{width:min(320px,100%);height:40px;border:0;"
      "border-bottom:2px solid #dadce0;background:#f1f3f4;border-radius:6px 6px 0 0;"
      "padding:0 12px;font-size:14px;font-family:inherit;outline:none}"
      ".nameinput:focus{border-bottom-color:#1a73e8}"
      "@media (max-width:820px){.layout{flex-direction:column}"
      "nav{width:100%;flex:none;height:auto;position:static;display:flex;"
      "flex-wrap:nowrap;overflow-x:auto;gap:4px;padding:12px 12px 4px;"
      "scrollbar-width:none}"
      "nav a{flex:0 0 auto}"
      "nav .brandline{flex:0 0 auto;padding:2px 8px}nav .sep{display:none}"
      "main{width:100%;max-width:100%;padding:16px clamp(12px,4vw,20px) 48px}}"
      "@media (max-width:560px){.row{flex-direction:column;"
      "align-items:flex-start;gap:10px}.choices{justify-content:flex-start}}"
      "</style></head><body><div class=layout><nav>"
      "<div class=brandline><svg width=22 height=22 viewBox='0 0 24 24'><path fill='currentColor' stroke='none' fill-rule='evenodd' d='M12 2l2.3 2.7 2.8-1.2.6 3 2.8-.2-.8 3 2.4 1.4-2 2 1.4 2.8-2.8.4.4 3-2.8-1-.8 3-2.6-1.9-.9 2.8-.9-2.8-2.6 1.9-.8-3-2.8 1 .4-3-2.8-.4 1.4-2.8-2-2 2.4-1.4-.8-3 2.8.2.6-3 2.8 1.2zM12 7.4c2.9 0 4.6 2.1 4.6 4.9 0 3.5-2.1 6.3-4.6 6.3s-4.6-2.8-4.6-6.3c0-2.8 1.7-4.9 4.6-4.9z'/><circle cx='10.2' cy='12.1' r='.95' fill='currentColor' stroke='none'/><circle cx='13.8' cy='12.1' r='.95' fill='currentColor' stroke='none'/><path d='M10.9 14.7h2.2L12 16.2z' fill='currentColor' stroke='none'/></svg>" +
      L("الإعدادات", "Settings") + "</div>";
  struct Sec { const char* id; const char* ar; const char* en; bool sep; };
  // ترتيب Brave الحرفي؛ Sync وحده غائب (محلي معلن).
  static const Sec kSecs[] = {
      {"get-started", "الخطوات الأولى", "Get started", false},
      {"appearance", "المظهر", "Appearance", false},
      {"content", "المحتوى", "Content", false},
      {"shields", "طرق الحماية", "Shields", false},
      {"privacy", "الخصوصية والأمان", "Privacy and security", false},
      {"web3", "Web3", "Web3", false},
      {"leo", "ليو", "Leo", false},
      {"search-engine", "محرك البحث", "Search engine", false},
      {"extensions", "الإضافات", "Extensions", false},
      {"autofill", "الملء التلقائي وكلمات المرور",
       "Autofill and passwords", true},
      {"languages", "اللغات", "Languages", false},
      {"downloads", "عمليات التنزيل", "Downloads", false},
      {"accessibility", "تسهيل الاستخدام", "Accessibility", false},
      {"system", "النظام", "System", false},
      {"reset", "إعادة ضبط الإعدادات", "Reset settings", false},
      {"about", "لمحة عن ONYX RUST", "About ONYX RUST", true}};
  auto nav_icon = [](const char* id) {
    std::string p;
    std::string i = id;
    if (i == "get-started") p = "<path d='M5 15c-1.5 1.2-2 5-2 5s3.8-.5 5-2'/><path d='M14 4c3-2 7-2 7-2s0 4-2 7l-7 7H7v-5z'/><circle cx=14.5 cy=9.5 r=1.6/>";
    else if (i == "appearance") p = "<path d='M12 3.5a8.5 8.5 0 1 0 3 16.4c1.2-.5 1.6-1.4 1.2-2.4-.3-.9.4-1.7 1.4-1.7H19a2.5 2.5 0 0 0 2.5-2.5C21.5 7.6 17.2 3.5 12 3.5z'/><circle cx=7.5 cy=10.5 r=1.1/><circle cx=11 cy=7 r=1.1/><circle cx=15.5 cy=8.5 r=1.1/>";
    else if (i == "content") p = "<path d='M6 3.5h8L19 8v12.5H6z'/><path d='M14 3.5V8h5'/>";
    else if (i == "shields") p = "<path fill='currentColor' stroke='none' fill-rule='evenodd' d='M12 2l2.3 2.7 2.8-1.2.6 3 2.8-.2-.8 3 2.4 1.4-2 2 1.4 2.8-2.8.4.4 3-2.8-1-.8 3-2.6-1.9-.9 2.8-.9-2.8-2.6 1.9-.8-3-2.8 1 .4-3-2.8-.4 1.4-2.8-2-2 2.4-1.4-.8-3 2.8.2.6-3 2.8 1.2zM12 7.4c2.9 0 4.6 2.1 4.6 4.9 0 3.5-2.1 6.3-4.6 6.3s-4.6-2.8-4.6-6.3c0-2.8 1.7-4.9 4.6-4.9z'/><circle cx='10.2' cy='12.1' r='.95' fill='currentColor' stroke='none'/><circle cx='13.8' cy='12.1' r='.95' fill='currentColor' stroke='none'/><path d='M10.9 14.7h2.2L12 16.2z' fill='currentColor' stroke='none'/>";
    else if (i == "privacy") p = "<path d='M6 10.5h12V20H6z'/><path d='M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5'/><circle cx=12 cy=15.2 r=1.2/>";
    else if (i == "web3") p = "<path d='M4 7.5A2.5 2.5 0 0 1 6.5 5H18a1.5 1.5 0 0 1 1.5 1.5V8'/><path d='M4 7.5h14.5A1.5 1.5 0 0 1 20 9v8a1.5 1.5 0 0 1-1.5 1.5H6A2 2 0 0 1 4 16.5z'/><circle cx=16.6 cy=13.5 r=1.1/>";
    else if (i == "leo") p = "<path d='M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z'/><path d='M19 15l.9 2.1L22 18l-2.1.9L19 21l-.9-2.1L16 18l2.1-.9z'/>";
    else if (i == "search-engine") p = "<path d='M10.5 4.3a6.2 6.2 0 1 0 .001 0'/><path d='M15.2 15.2 20 20'/>";
    else if (i == "extensions") p = "<path d='M10 4h4v3a2 2 0 1 0 4 0h2v5h-3a2 2 0 1 0 0 4h3v4h-6v-3a2 2 0 1 0-4 0v3H4v-6h3a2 2 0 1 0 0-4H4V7h6z'/>";
    else if (i == "autofill") p = "<path d='M4 6h16M4 12h16M4 18h10'/>";
    else if (i == "languages") p = "<path d='M4 6h9M8.5 4v2c0 4-2.5 7.5-5.5 9M6 9c1.5 3 4.5 5.5 8 6.5'/><path d='M13 20l4.5-9L22 20M14.8 16.5h5.4'/>";
    else if (i == "downloads") p = "<path d='M12 4v11m-5-4.5L12 15l5-4.5M5 19.5h14'/>";
    else if (i == "accessibility") p = "<circle cx=12 cy=4.6 r=1.9/><path d='M3.5 9.2h17M12 9.2v5.6l-3.6 6M12 14.8l3.6 6'/>";
    else if (i == "system") p = "<path d='M12 8.6a3.4 3.4 0 1 0 .001 0'/><path d='M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1'/>";
    else if (i == "reset") p = "<path d='M5 12a7 7 0 1 1 2 4.9'/><path d='M5 12V6m0 6h6'/>";
    else if (i == "about") p = "<path fill='currentColor' stroke='none' fill-rule='evenodd' d='M12 2l2.3 2.7 2.8-1.2.6 3 2.8-.2-.8 3 2.4 1.4-2 2 1.4 2.8-2.8.4.4 3-2.8-1-.8 3-2.6-1.9-.9 2.8-.9-2.8-2.6 1.9-.8-3-2.8 1 .4-3-2.8-.4 1.4-2.8-2-2 2.4-1.4-.8-3 2.8.2.6-3 2.8 1.2zM12 7.4c2.9 0 4.6 2.1 4.6 4.9 0 3.5-2.1 6.3-4.6 6.3s-4.6-2.8-4.6-6.3c0-2.8 1.7-4.9 4.6-4.9z'/><circle cx='10.2' cy='12.1' r='.95' fill='currentColor' stroke='none'/><circle cx='13.8' cy='12.1' r='.95' fill='currentColor' stroke='none'/><path d='M10.9 14.7h2.2L12 16.2z' fill='currentColor' stroke='none'/>";
    else p = "<path d='M12 3.5a8.5 8.5 0 1 0 .001 0'/>";
    return "<svg width=20 height=20 viewBox='0 0 24 24' fill=none "
           "stroke=currentColor stroke-width=1.8>" + p + "</svg>";
  };
  bool first_sec = true;
  for (auto& sec : kSecs) {
    if (sec.sep) h += "<div class=sep></div>";
    h += "<a" + std::string(first_sec ? " class=active" : "") +
         " href=\"#sec-" + std::string(sec.id) + "\">" + nav_icon(sec.id) +
         L(sec.ar, sec.en) + "</a>";
    first_sec = false;
  }
  h += "</nav><main>"
       "<div class=searchwrap><svg width=18 height=18 viewBox='0 0 24 24' "
       "fill=none stroke=currentColor stroke-width=2>"
       "<path d='M10.5 4.3a6.2 6.2 0 1 0 .001 0'/>"
       "<path d='M15.2 15.2 20 20'/></svg>"
       "<input id=q placeholder=\"" +
       L("ابحث في الإعدادات", "Search settings") + "\"></div>"
       // MTR-03: القسم/التمرير الابتدائيان من المضيف
       // (مطبّعان هناك)؛ كل رابط حفظ داخلي يحمل القسم
       // الحالي وموضع التمرير لحظة النقر فيعود إليهما.
       "<script>var MTR_SEC='sec-" + section +
       "';var MTR_SCROLL=" + std::to_string(scroll) +
       ";document.addEventListener('DOMContentLoaded',function(){"
       "var secs=[];"
       "document.querySelectorAll('section[data-sec]').forEach(function(sec)"
       "{secs.push(sec);});"
       "function setActive(id){document.querySelectorAll('nav a')"
       ".forEach(function(x){x.classList.toggle('active',"
       "x.getAttribute('href')==='#'+id);});}"
       "var cur='sec-get-started';"
       "function show(id,sc){var ok=false;secs.forEach(function(sec){"
       "if(sec.dataset.sec===id)ok=true;});"
       "if(!ok)id='sec-get-started';cur=id;"
       "secs.forEach(function(sec){"
       "sec.style.display=sec.dataset.sec===id?'':'none';});"
       "setActive(id==='sec-profile'?'sec-get-started':id);"
       "window.scrollTo(0,sc||0);"
       "document.title='SETTINGS_SECTION:'+id;}"
       "document.addEventListener('click',function(e){"
       "var a=e.target.closest?e.target.closest('a'):null;"
       "if(!a)return;var href=a.getAttribute('href')||'';"
       "if(href.indexOf('onyx://settings?')!==0)return;"
       "if(href.indexOf('sec=')>=0)return;"
       "a.setAttribute('href',href+'&sec='+cur.slice(4)+"
       "'&scroll='+Math.round(window.scrollY||0));},true);"
       "document.querySelectorAll('nav a[href^=\"#sec-\"]')"
       ".forEach(function(a){a.addEventListener('click',function(e){"
       "e.preventDefault();show(a.getAttribute('href').slice(1));});});"
       "document.querySelectorAll('[data-show]').forEach(function(a){"
       "a.addEventListener('click',function(e){e.preventDefault();"
       "show(a.dataset.show);});});"
       "document.getElementById('q').addEventListener('input',function(e){"
       "var q=e.target.value.toLowerCase();"
       "if(!q){show('sec-get-started');"
       "document.querySelectorAll('.row').forEach(function(r){"
       "r.style.display='';});return;}"
       "secs.forEach(function(sec){sec.style.display='';});"
       "document.querySelectorAll('.row').forEach(function(r){"
       "r.style.display=r.textContent.toLowerCase().includes(q)?'':'none';});"
       "});"
       "show(MTR_SEC,MTR_SCROLL);});"
       "</script>";
  auto row = [&](const std::string& label, const std::string& sub,
                 const std::string& control, const char* cls = "") {
    h += "<div class=\"row " + std::string(cls) + "\"><div>" + label +
         (sub.empty() ? "" : "<div class=muted>" + sub + "</div>") +
         "</div><div>" + control + "</div></div>";
  };
  auto link_row = [&](const std::string& label, const std::string& sub,
                      const std::string& href, const char* cls = "") {
    h += "<a class=\"row " + std::string(cls) + "\" href=\"" + href +
         "\"><div>" + label +
         (sub.empty() ? "" : "<div class=muted>" + sub + "</div>") +
         "</div><div class=chev>" + (ar ? "‹" : "›") + "</div></a>";
  };
  auto open_link = [&](const char* url) {
    return "<a class=choice href=\"" + std::string(url) + "\">" +
           L("فتح", "Open") + "</a>";
  };
  // ── Get started ──
  h += "<section data-sec=sec-get-started><div class=panel>"
       "<h2>" + L("الخطوات الأولى", "Get started") + "</h2>";
  h += "<a class=\"row first\" href=\"#\" data-show=sec-profile><div>" +
       L("اسم البروفايل والأيقونة", "Profile name and icon") +
       "</div><div class=chev>" + (ar ? "‹" : "›") + "</div></a>";
  link_row(L("استيراد الإشارات المرجعية والإعدادات",
             "Import bookmarks and settings"), "", "onyx://import");
  {
    // WAVE15-UI: الحالة الحقيقية من النظام لا نص ثابت؛
    // بعد التعيين تُعاد الصفحة فتظهر «هو الافتراضي».
    std::string current_default;
    bool is_default = IsDefaultBrowser(&current_default);
    row(L("المتصفح الافتراضي", "Default browser"),
        is_default
            ? L("ONYX RUST هو المتصفح الافتراضي",
                "ONYX RUST is your default browser")
            : L("اجعل ONYX RUST المتصفح الافتراضي",
                "Make ONYX RUST the default browser"),
        is_default
            ? "<span class=\"choice sel\">✓ " +
                  L("افتراضي", "Default") + "</span>"
            : "<a class=choice href=\"onyx://settings?set=default_browser:request\">" +
                  L("تعيين كافتراضي", "Make default") + "</a>");
  }
  row(L("عند بدء التشغيل", "On startup"), "",
      ChoiceLinks("startup",
                  {{"ntp", L("فتح صفحة علامة تبويب جديدة",
                             "Open the new tab page")},
                   {"restore", L("المتابعة من حيث توقفت",
                                 "Continue where you left off")},
                   {"specific", L("فتح صفحة معينة أو مجموعة صفحات",
                                  "Open a specific page or set of pages")}},
                  g_profile.startup), "last");
  h += "<h2 class=sub>" + L("صفحة علامة تبويب جديدة", "New Tab Page") +
       "</h2>";
  row(L("تُظهر صفحة علامة التبويب الجديدة", "New tab page shows"), "",
      ChoiceLinks("ntp_shows",
                  {{"dashboard", L("لوحة المعلومات", "Dashboard")},
                   {"homepage", L("الصفحة الرئيسية", "Homepage")},
                   {"blankpage", L("صفحة فارغة", "Blank page")}},
                  g_profile.ntp_shows),
      "first");
  link_row(L("تخصيص صفحة علامة تبويب جديدة", "Customize new tab page"), "",
           "onyx://customize", "last");
  h += "</div></section>";
  // ── Profile name and icon (داخل Get started) ──
  {
    std::string name = pref("profile_name", "Personal");
    int color = std::atoi(pref("profile_color", "0").c_str());
    int avatar = std::atoi(pref("profile_avatar", "0").c_str());
    static const char* kColors[] = {
        "#5b7fd4", "#7ba7e8", "#8ea6c8", "#7fb3b0", "#4fd1c5", "#7ed491",
        "#a8c686", "#e8c547", "#e8a87c", "#c9a68c", "#e8a0b4", "#b08ea6",
        "#d48ac6", "#a68ce8"};
    h += "<section data-sec=sec-profile><div class=panel>"
         "<h2><a href=\"#\" data-show=sec-get-started "
         "style='text-decoration:none'>" +
         std::string(ar ? "→" : "←") + "</a> " +
         L("اسم البروفايل والأيقونة", "Profile name and icon") + "</h2>"
         "<div class=\"row first\"><div>" +
         L("سمِّ بروفايل ONYX RUST", "Name your ONYX RUST profile") +
         "<div style='margin-top:10px'>"
         "<form onsubmit=\"location.href='onyx://settings?set=profile_name:'"
         "+encodeURIComponent(this.n.value)"
         "+'&sec=profile&scroll='+Math.round(window.scrollY||0);"
         "return false\">"
         "<input class=nameinput name=n value=\"" + HtmlEscape(name) +
         "\"></form></div></div><div></div></div>"
         "<div class=row><div>" +
         L("اختر لون السمة", "Pick a theme color") +
         "<div class=swatches>";
    for (int i = 0; i < 14; ++i)
      h += "<a class=\"sw" + std::string(i == color ? " sel" : "") +
           "\" style='background:" + kColors[i] +
           "' href=\"onyx://settings?set=profile_color:" +
           std::to_string(i) + "\" aria-label=\"color " +
           std::to_string(i + 1) + "\">" + (i == color ? "✓" : "") + "</a>";
    h += "</div></div><div></div></div>"
         "<div class=\"row last\"><div>" +
         L("اختر صورة رمزية", "Pick an avatar") +
         "<div class=swatches>";
    for (int i = 0; i < 14; ++i)
      h += "<a class=\"sw" + std::string(i == avatar ? " sel" : "") +
           "\" style='background:linear-gradient(135deg," +
           kColors[i] + " 50%,#202124 50%)' "
           "href=\"onyx://settings?set=profile_avatar:" +
           std::to_string(i) + "\" aria-label=\"avatar " +
           std::to_string(i + 1) + "\">" + (i == avatar ? "✓" : "") + "</a>";
    h += "</div></div><div></div></div></div></section>";
  }
  // ── Appearance ──
  h += "<section data-sec=sec-appearance><div class=panel><h2>" +
       L("المظهر", "Appearance") + "</h2>";
  // Fix D: سمة Brave الثلاثية أول المظهر؛ تطبق على
  // الكروم والصفحات الداخلية والمنبثقات والويب معًا
  // من محلل واحد (appearance.h)، لا سطح وحده.
  row(L("السمة", "Theme"),
      L("نفس النظام يتبع مظهر جهازك", "Same as system follows your device"),
      ChoiceLinks("appearance_mode",
                  {{"system", L("نفس النظام", "Same as system")},
                   {"light", L("فاتح", "Light")},
                   {"dark", L("داكن", "Dark")}},
                  onyx::appearance::ModeName(AppearanceMode())),
      "first");
  row(L("إظهار شريط الإشارات المرجعية", "Show bookmarks bar"),
      L("على صفحة علامة التبويب الجديدة", "On the new tab page"),
      ToggleLink("bookmarks_bar", g_profile.bookmarks_bar));
  row(L("إظهار شريط الإشارات المرجعية دائمًا",
        "Always show bookmarks bar"), "",
      ToggleLink("bookmarks_bar_always", g_profile.bookmarks_bar_always));
  // MTRR-03: مفتاح Brave في المظهر (toolbar.html:
  // settings-toggle-button pref-key=
  // brave.location_bar_is_wide، نصه "Use wide
  // address bar")؛ افتراضيه false فيبقى سقف 1080.
  row(L("استخدام شريط عنوان عريض", "Use wide address bar"), "",
      ToggleLink("location_bar_is_wide",
                 g_profile.location_bar_is_wide));
  // CORE-CUSTOMIZE-NEXT: زر الرئيسية كما toolbar.html
  // (مفتاح ثم وجهة NTP/مخصص ثم حقل عنوان).
  row(L("إظهار زر الصفحة الرئيسية", "Show home button"), "",
      ToggleLink("show_home_button", g_profile.show_home_button));
  if (g_profile.show_home_button) {
    row(L("وجهة زر الرئيسية", "Home button goes to"), "",
        ChoiceLinks("homepage_is_newtabpage",
                    {{"true", L("صفحة علامة تبويب جديدة",
                                "New Tab page")},
                     {"false", L("عنوان مخصص", "Custom address")}},
                    g_profile.homepage_is_newtabpage ? "true"
                                                     : "false"));
    if (!g_profile.homepage_is_newtabpage)
      row(L("عنوان الصفحة الرئيسية", "Homepage address"), "",
          "<form onsubmit=\"location.href="
          "'onyx://settings?set=homepage_url:'"
          "+encodeURIComponent(this.u.value)"
          "+'&sec=appearance&scroll='+Math.round(window.scrollY||0);"
          "return false\"><input class=nameinput name=u dir=ltr "
          "value=\"" +
              HtmlEscape(g_profile.homepage_url) +
              "\" placeholder=\"https://example.com\"></form>");
  }
  row(L("علامات التبويب العمودية", "Vertical tabs"), "",
      ToggleLink("vertical_tabs", g_profile.vertical_tabs));
  row(L("طي علامات التبويب العمودية", "Collapsed vertical tabs"), "",
      ToggleLink("vertical_collapsed", g_profile.vertical_collapsed));
  // WAVE15-UI: ثلاثي Brave في الإعدادات أيضًا (قبل: مفتاح
  // ثنائي يخفي autohide ويخالف القائمة).
  row(L("الشريط الجانبي", "Sidebar"), "",
      ChoiceLinks("sidebar_mode",
                  {{"on", L("تشغيل", "On")},
                   {"autohide", L("إخفاء تلقائي", "Autohide")},
                   {"off", L("إيقاف", "Off")}},
                  g_profile.sidebar_mode));
  row(L("اختصارات صفحة علامة التبويب الجديدة", "New Tab shortcuts"), "",
      ToggleLink("show_shortcuts", g_profile.show_shortcuts));
  // CORE-NTP-FRECENCY: وضعا topSites.tsx في المظهر أيضًا.
  if (g_profile.show_shortcuts)
    row(L("مصدر الاختصارات", "Shortcuts source"), "",
        ChoiceLinks("shortcuts_mode",
                    {{"favorites", L("المفضلة", "Favorites")},
                     {"frecency",
                      L("الأكثر زيارة", "Frequently visited")}},
                    g_profile.shortcuts_mode));
  row(L("إحصائيات الحماية في صفحة علامة التبويب الجديدة",
        "Shields stats on New Tab"), "",
      ToggleLink("show_shields_stats", g_profile.show_stats));
  // CORE-CUSTOMIZE: نفس ضوابط صفحة التخصيص في المظهر.
  row(L("ساعة صفحة علامة التبويب الجديدة", "New Tab clock"), "",
      ToggleLink("show_clock", g_profile.show_clock));
  // CUSR-03: تنسيق الساعة في المظهر كما التخصيص.
  if (g_profile.show_clock)
    row(L("تنسيق الساعة", "Clock format"), "",
        ChoiceLinks("clock_format",
                    {{"", L("افتراضي", "Default")},
                     {"12", L("١٢ ساعة", "12-hour")},
                     {"24", L("٢٤ ساعة", "24-hour")}},
                    g_profile.clock_format));
  row(L("بطاقة المكافآت في صفحة علامة التبويب الجديدة",
        "Rewards card on New Tab"), "",
      ToggleLink("show_rewards", g_profile.show_rewards));
  row(L("صورة خلفية صفحة علامة التبويب الجديدة",
        "New Tab background image"), "",
      ToggleLink("show_background_image",
                 g_profile.show_background_image));
  // CORE-CUSTOMIZE-BACKGROUND-LIST: نفس ضوابط قائمة
  // التخصيص في المظهر بلا معاينة مضمنة هنا (المعاينة
  // في التخصيص العادي فقط). CUSBLR-01: علم الخاصة
  // الحقيقي يمر هنا كما التخصيص، فإعدادات الخاصة
  // بلا عدد/حالة/روابط/بلاطات من قائمة العادية.
  if (g_profile.show_background_image) {
    row(L("صور خلفية مخصصة", "Custom background images"),
        L("ملفات محلية JPG أو PNG أو GIF حتى 4MiB للصورة و48 صورة؛ تُنسخ إلى البروفايل.",
          "Local JPG, PNG or GIF files up to 4MiB each, 48 images; copied into your profile."),
        CustomBackgroundControls("onyx://settings", false,
                                 private_window));
  }
  row(L("صندوق بحث صفحة علامة التبويب الجديدة",
        "New Tab search box"), "",
      ToggleLink("show_search_box", g_profile.show_search_box));
  row(L("إخفاء بطاقات الأدوات", "Hide widget cards"), "",
      ToggleLink("hide_all_widgets", g_profile.hide_all_widgets));
  // CUSR-03/04: عينات اللون في المظهر كما التخصيص،
  // وتختفي مع إيقاف الصورة كما backgroundImage.tsx
  // (المختار كله مخفي) فلا مفتاح بلا أثر؛ و«تالية»
  // تختفي حين لون مختار يغلب الصورة.
  if (g_profile.show_background_image) {
    std::string sw =
        "<span style='display:flex;flex-wrap:wrap;gap:6px'>";
    sw += "<a title=\"" + L("صورة", "Image") +
          "\" aria-label=\"" + L("صورة", "Image") +
          "\" style='width:26px;height:26px;border-radius:8px;"
          "display:block;border:2px solid " +
          std::string(g_profile.background_type == "brave" ? "#1a73e8"
                                                         : "#dadce0") +
          ";background:linear-gradient(135deg,#7fb3b0,#151E9A)' "
          "href=\"onyx://settings?set=background_color:\"></a>";
    for (auto* c : onyx::kNtpSolidBackgrounds)
      sw += "<a title=\"" + std::string(c) + "\" aria-label=\"" + c +
            "\" style='width:26px;height:26px;border-radius:8px;"
            "display:block;border:2px solid " +
            std::string(g_profile.background_type == "color" &&
                              g_profile.background_color == c ? "#1a73e8"
                                                        : "#dadce0") +
            ";background:" + c +
            "' href=\"onyx://settings?set=background_color:" +
            UrlEncode(c) + "\"></a>";
    for (auto* c : onyx::kNtpGradientBackgrounds)
      sw += "<a title=\"" + L("تدرج", "Gradient") +
            "\" aria-label=\"" + L("تدرج", "Gradient") +
            "\" style='width:26px;height:26px;border-radius:8px;"
            "display:block;border:2px solid " +
            std::string(g_profile.background_type == "color" &&
                              g_profile.background_color == c ? "#1a73e8"
                                                        : "#dadce0") +
            ";background:" + c +
            "' href=\"onyx://settings?set=background_color:" +
            UrlEncode(c) + "\"></a>";
    sw += "</span>";
    row(L("لون خلفية صفحة علامة التبويب الجديدة",
          "New Tab background color"),
        "", sw);
  }
  if (g_profile.show_background_image &&
      g_profile.background_type == "brave")
    row(L("خلفية صفحة علامة التبويب الجديدة", "New Tab background"), "",
        "<a class=choice href=\"onyx://settings?action=bg-next\">" +
            L("التالية", "Next") + " (" +
            std::to_string(g_profile.background_index + 1) + "/4)</a>",
        "last");
  h += "</div></section>";
  // ── Content ──
  h += "<section data-sec=sec-content><div class=panel><h2>" +
       L("المحتوى", "Content") + "</h2>";
  row(L("ملفات PDF", "PDF files"),
      L("فتح في عارض المتصفح أو تنزيلها",
        "Open in the browser viewer or download them"),
      ChoiceLinks("pdf_open_behavior",
                  {{"open", L("فتح في المتصفح", "Open in browser")},
                   {"download", L("تنزيل", "Download")}},
                  onyx_pdf_open_behavior(g_profile_dir.c_str()) == 1
                      ? "download"
                      : "open"),
      "first");
  link_row(L("أذونات المواقع", "Site permissions"),
           L("كاميرا/ميكروفون/موقع/إشعارات لكل موقع",
             "Camera/microphone/location/notifications per site"),
           "onyx://permissions", "last");
  h += "</div></section>";
  // ── Shields ──
  h += "<section data-sec=sec-shields><div class=panel><h2>" +
       L("طرق الحماية", "Shields") + "</h2>";
  row(L("الحماية مفعّلة افتراضيًا", "Shields on by default"),
      L("حجب الإعلانات والمتعقبات؛ لكل موقع من زر الحماية",
        "Ads & trackers; per-site from the Shields button"),
      ToggleLink("shields_enabled_default", g_profile.shields_default),
      "first");
  row(L("إجمالي المحجوب", "Total blocked"),
      L("إعلانات ومتعقبات منذ التثبيت", "Ads & trackers since install"),
      "<span class=big>" +
          std::to_string(g_profile.ads_blocked +
                         g_profile.trackers_blocked) +
          "</span>",
      "last");
  h += "</div></section>";
  // ── Privacy and security ──
  h += "<section data-sec=sec-privacy><div class=panel><h2>" +
       L("الخصوصية والأمان", "Privacy and security") + "</h2>";
  row("Global Privacy Control (GPC)",
      L("ترويسة Sec-GPC وإشارة المتصفح", "Sec-GPC header & browser signal"),
      ToggleLink("gpc_enabled", g_profile.gpc), "first");
  link_row(L("حذف بيانات التصفّح", "Delete browsing data"), "",
           "onyx://clear-data");
  link_row(L("أذونات المواقع", "Site permissions"), "",
           "onyx://permissions", "last");
  h += "</div></section>";
  // ── Web3 / Leo / Search engine / Extensions ──
  h += "<section data-sec=sec-web3><div class=panel><h2>Web3</h2>";
  link_row(L("المحفظة", "Wallet"), "", "onyx://wallet", "only");
  h += "</div></section>";
  h += "<section data-sec=sec-leo><div class=panel><h2>" +
       L("مساعد ONYX", "ONYX Assistant") + "</h2>";
  link_row(L("مساعد ONYX (واجهة فقط)", "ONYX Assistant (interface only)"),
           L("لا خدمة ذكاء اصطناعي عندنا؛ يعمل بنموذج تضبطه أنت فقط",
             "No AI service of ours; works only with a model you configure"),
           "onyx://leo", "only");
  h += "</div></section>";
  h += "<section data-sec=sec-search-engine><div class=panel><h2>" +
       L("محرك البحث", "Search engine") + "</h2>";
  row(L("المحرك الافتراضي", "Default engine"), "",
      ChoiceLinks("search_engine",
                  {{"duckduckgo", "DuckDuckGo"},
                   {"google", "Google"}, {"bing", "Bing"}},
                  g_profile.search_engine),
      "only");
  h += "</div></section>";
  h += "<section data-sec=sec-extensions><div class=panel><h2>" +
       L("الإضافات", "Extensions") + "</h2>";
  link_row(L("إدارة الإضافات", "Manage extensions"), "",
           "onyx://extensions", "only");
  h += "</div></section>";
  // ── Autofill and passwords ──
  h += "<section data-sec=sec-autofill><div class=panel><h2>" +
       L("الملء التلقائي وكلمات المرور", "Autofill and passwords") +
       "</h2>";
  link_row(L("مدير كلمات المرور", "Password manager"), "",
           "onyx://passwords", "only");
  h += "</div></section>";
  // ── Languages ──
  h += "<section data-sec=sec-languages><div class=panel><h2>" +
       L("اللغات", "Languages") + "</h2>";
  row(L("اللغات المفضلة", "Preferred languages"),
      L("ترتيب لغات المحتوى", "Content language order"),
      ChoiceLinks("language", {{"ar", "العربية"}, {"en", "English"}},
                  g_profile.lang),
      "first");
  row(L("التدقيق الإملائي", "Spell check"), "",
      ToggleLink("spellcheck", pref("spellcheck", "true") == "true"));
  row(L("ترجمة ONYX RUST", "ONYX RUST Translate"),
      L("عرض ترجمة الصفحات", "Offer to translate pages"),
      ToggleLink("translate_offer",
                 pref("translate_offer", "true") == "true"), "last");
  h += "</div></section>";
  // ── Downloads ──
  h += "<section data-sec=sec-downloads><div class=panel><h2>" +
       L("عمليات التنزيل", "Downloads") + "</h2>";
  link_row(L("مدير التنزيلات", "Download manager"), "", "onyx://downloads",
           "first");
  row(L("السؤال عن مكان حفظ كل ملف", "Ask where to save each file"), "",
      ToggleLink("ask_download_path", g_profile.ask_download_path), "last");
  h += "</div></section>";
  // ── Accessibility / System / Reset / About ──
  h += "<section data-sec=sec-accessibility><div class=panel><h2>" +
       L("تسهيل الاستخدام", "Accessibility") + "</h2>";
  link_row(L("تسهيل الاستخدام والوسائط", "Accessibility & media"), "",
           "onyx://accessibility", "only");
  h += "</div></section>";
  h += "<section data-sec=sec-system><div class=panel><h2>" +
       L("النظام", "System") + "</h2>";
  row(L("تعليق علامات التبويب الخاملة بعد",
        "Suspend inactive tabs after"),
      L("علامة تبويب صوتها مشغّل أو فيها نموذج غير محفوظ لا تُعلَّق",
        "Tabs playing audio or with unsaved forms are not suspended"),
      ChoiceLinks("suspend_idle_minutes",
                  {{"0", L("افتراضي", "Default")},
                   {"5", "5 " + L("دقائق", "min")},
                   {"15", "15 " + L("دقيقة", "min")},
                   {"30", "30 " + L("دقيقة", "min")},
                   {"60", "60 " + L("دقيقة", "min")}},
                  std::to_string(g_profile.suspend_idle_minutes)),
      "first");
  link_row(L("الاعتمادية والذاكرة", "Reliability & memory"), "",
           "onyx://reliability");
  link_row(L("التحديث", "Update"), "", "onyx://update", "last");
  h += "</div></section>";
  h += "<section data-sec=sec-reset><div class=panel><h2>" +
       L("إعادة ضبط الإعدادات", "Reset settings") + "</h2>";
  row(L("استعادة الإعدادات إلى الافتراضية",
        "Restore settings to their original defaults"),
      L("لا يحذف الإشارات المرجعية أو السجل أو كلمات المرور",
        "Bookmarks, history and passwords are kept"),
      "<a class=choice href=\"onyx://settings?set=reset_settings:1\">" +
          L("إعادة ضبط", "Reset") + "</a>",
      "only");
  h += "</div></section>";
  h += "<section data-sec=sec-about><div class=panel><h2>" +
       L("لمحة عن ONYX RUST", "About ONYX RUST") + "</h2>";
  link_row(L("الإصدار والمحرك", "Version & engine"),
           L("CEF/Chromium الفعليان في هذا البناء",
             "Actual CEF/Chromium in this build"),
           "onyx://version", "first");
  link_row(L("اختصارات لوحة المفاتيح", "Keyboard shortcuts"), "",
           "onyx://shortcuts", "last");
  h += "</div></section>";
  h += "</main></div></body></html>";
  return h;
}
