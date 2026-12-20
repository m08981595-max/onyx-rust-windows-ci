// TEAM17-UI-SURFACES: أسطح الإعدادات وNTP بهوية سوداء/ذهبية
// قريبة من Brave وبقياسات مصدره (docs/TEAM17-UI-SURFACES-AR.md).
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
static std::string StartPageHtml(int blocked, int edit_index = -2,
                                 bool private_window = false) {
  // صفحة بداية قريبة من Brave بهويتنا المحسنة (بندا
  // 32/33): بحث 540 (SearchBox.tsx)، بلاطة 72x107
  // وأيقونة 56 بنصف قطر 16 وفجوة 8 (gridSites)، إحصاء
  // أسفل البداية وتخصيص أسفل النهاية، لمسة ذهبية.
  bool ar = g_profile.Ar();
  int bg = ((g_profile.background_index % 4) + 4) % 4;
  bool light = false;
  std::string fg = "#fff";
  // TEAM19: الافتراضي صورة جبل الغروب الفوتوغرافية
  // المولَّدة (نفس أصل Rust start_page) بغطاء داكن
  // خفيف للقراءة؛ «خلفية تالية» تدور للمتغيرات الداكنة
  // الباقية كما قبل. إزاحة -43px أفقيًا تعوّض سكة
  // 42+1 فتتصل الصورة تحت زجاجها بلا قفزة.
  // تدوير الخلفية اليومي (RegisterNewTabView) يمر
  // بالأربعة، فكلها الصورة نفسها بمعالجات زجاجية
  // مختلفة — لا عودة لخلفيات داكنة مسطحة تكسر المرآة
  // في أغلب الإقلاعات (لقطة جولة ثانية أثبتتها).
  static const char* kPhotoOverlays[4] = {
      "linear-gradient(rgba(20,14,10,.14),rgba(20,14,10,.30))",
      "linear-gradient(rgba(16,12,9,.34),rgba(16,12,9,.48))",
      "linear-gradient(rgba(46,26,10,.20),rgba(20,14,10,.34))",
      "linear-gradient(rgba(20,16,12,.24),rgba(12,10,9,.42))"};
  std::string bg_css =
      std::string(kPhotoOverlays[bg]) +
      ",url(data:image/jpeg;base64," + kNtpMountainJpegB64 +
      ") -43px center/calc(100% + 43px) 100% no-repeat fixed";
  std::string card = "rgba(28,22,17,.72)";
  std::string border = "rgba(255,214,150,.24)";
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
                  " dir=" + (ar ? "rtl" : "ltr") +
                  "><head><meta charset=utf-8><title>New Tab</title><style>";
  h += "body{margin:0;font-family:sans-serif;color:" + fg +
       ";background:" + bg_css + ";min-height:100vh}"
       "a{color:inherit}"
       ".brand{position:fixed;top:18px;inset-inline-start:26px;font-weight:800;"
       "letter-spacing:3px;font-size:16px;text-shadow:0 1px 8px rgba(0,0,0,.55)}"
       ".brand .rust{background:#c7b280;color:#000;padding:1px 9px;"
       "border-radius:6px;letter-spacing:2px}"
       ".brand i{color:#c7b280;font-style:normal;font-size:12px}"
       ".wrap{max-width:760px;margin:0 auto;text-align:center;padding:100px 20px 90px}"
       ".clock{font-size:72px;direction:ltr;font-weight:300;line-height:1;"
       "letter-spacing:1px;text-shadow:0 2px 14px rgba(0,0,0,.45)}"
       ".clock .ampm{font-size:26px;font-weight:600;color:#c7b280;opacity:.95;"
       "margin-inline-start:10px;vertical-align:baseline}"
       ".greet{margin:12px 0 0;font-size:17px;text-shadow:0 1px 8px rgba(0,0,0,.5)}"
       ".greet:after{content:'';display:block;width:34px;height:2px;"
       "background:#c7b280;border-radius:2px;margin:10px auto 0;opacity:.85}"
       "form{margin:32px auto 0;max-width:568px}"
       ".searchbox{display:flex;align-items:center;gap:10px;height:52px;"
       "border-radius:26px;background:" + card +
       ";border:1px solid rgba(255,214,150,.30)"
       ";padding:0 20px;backdrop-filter:blur(10px) saturate(1.1);"
       "box-shadow:0 8px 30px rgba(0,0,0,.35)}"
       ".searchbox:focus-within{border-color:rgba(199,178,128,.65);"
       "box-shadow:0 0 0 1px rgba(199,178,128,.35),0 8px 30px rgba(0,0,0,.35)}"
       ".searchbox svg{flex:0 0 auto;opacity:.75}"
       ".searchbox input{flex:1;border:0;background:transparent;color:" + fg +
       ";font-size:15px;outline:none;min-width:0}"
       ".grid{display:flex;gap:12px;justify-content:center;flex-wrap:wrap;"
       "margin-top:36px}"
       ".tile{width:72px;height:107px;display:flex;flex-direction:column;"
       "align-items:center;gap:9px;text-decoration:none;font-size:13px;"
       "text-shadow:0 1px 6px rgba(0,0,0,.6);"
       "position:relative;padding-top:4px;border-radius:12px}"
       ".tile:hover{background:rgba(199,178,128,.08)}"
       ".tile:focus-visible,.customize a:focus-visible{outline:2px solid #c7b280;outline-offset:2px}"
       ".tile .ic{color:#c7b280}"
       ".tile:hover .ic{border-color:rgba(199,178,128,.65)}"
       ".tile .ic{width:58px;height:58px;border-radius:15px;"
       "background:rgba(28,22,17,.68);backdrop-filter:blur(10px) saturate(1.1);"
       "border:1px solid rgba(255,214,150,.22);"
       "box-shadow:0 6px 20px rgba(0,0,0,.35);"
       "display:flex;align-items:center;justify-content:center;"
       "font-size:25px;font-weight:700;color:#f5c542}"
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
       ".stats{position:fixed;bottom:24px;inset-inline-start:24px;"
       "width:min(505px,calc(100vw - 48px));box-sizing:border-box;"
       "background:rgba(26,20,16,.72);border:1px solid " + border +
       ";border-radius:15px;padding:12px 18px;display:flex;align-items:center;"
       "backdrop-filter:blur(10px) saturate(1.1);"
       "box-shadow:0 8px 30px rgba(0,0,0,.35)}"
       ".stats>div{flex:1;text-align:center;padding:0 12px}"
       ".stats>div+div{border-inline-start:1px solid rgba(255,255,255,.16)}"
       ".stats .v{font-size:23px;font-weight:700;line-height:1.15}"
       ".stats .t{color:#e3d9cc;font-size:12px;white-space:nowrap}"
       ".customize{position:fixed;bottom:24px;inset-inline-end:24px;max-width:52vw;"
       "display:flex;gap:8px;align-items:center;flex-wrap:wrap;justify-content:flex-end}"
       ".customize a{background:rgba(20,17,14,.66);"
       "border:1px solid rgba(255,255,255,.22);"
       "backdrop-filter:blur(10px) saturate(1.1);"
       "border-radius:999px;padding:8px 15px;text-decoration:none;"
       "font-size:13px;display:inline-flex;gap:7px;align-items:center}"
       ".customize a:hover{outline:1px solid #c7b280}"
       // TEAM12 widgets: تحت 900px تتكدس الإحصاء
       // والتخصيص في التدفق بدل زاويتين متصادمتين.
       "@media (max-width:900px){.wrap{padding:64px 14px 30px}.brand{top:14px;inset-inline-start:16px}"
       ".clock{font-size:48px}.stats{position:static;margin:22px auto 0;"
       "max-width:520px;justify-content:center;flex-wrap:wrap}"
       ".customize{position:static;justify-content:center;flex-wrap:wrap;max-width:100%;"
       "margin:16px auto 26px;padding:0 12px}}"
       ".choose{max-width:568px;margin:32px auto 0;background:#fff;color:#202124;"
       "border:1px solid rgba(199,178,128,.55);border-radius:18px;padding:22px;"
       "backdrop-filter:blur(10px);box-shadow:0 12px 36px rgba(0,0,0,.4)}"
       ".choose h2{margin:0 0 6px;font-size:20px}.choose p{margin:0 0 16px;color:#5f6368;font-size:14px}"
       ".choose .opts{display:flex;gap:10px;justify-content:center;flex-wrap:wrap}"
       ".choose a{padding:12px 22px;border-radius:999px;border:1px solid rgba(199,178,128,.6);"
       "text-decoration:none;font-weight:700;background:rgba(199,178,128,.12)}"
       ".choose a:hover{background:#c7b280;color:#000}"
       "</style></head><body>"
       "<div class=brand style=display:none><span dir=ltr>ONYX <span class=rust>RUST</span> "
       "<i>◆</i></span></div><div class=wrap>";
  if (false && g_profile.show_clock)
    // MERGE-04: ساعة بلغة الواجهة لا لغة المتصفح، وعزل
    // اتجاه حتى لا تنعكس PM قبل الوقت في صفحة RTL.
    h += "<div class=clock id=clock style=\"unicode-bidi:isolate\"></div>"
         "<p class=greet id=greet></p>"
         "<script>function tick(){var d=new Date();var hr24=d.getHours();"
         "var hr12=hr24%12||12;var min=('0'+d.getMinutes()).slice(-2);"
         "var mark=hr24<12?'" +
         L("ص", "AM") + "':'" + L("م", "PM") + "';"
         "document.getElementById('clock').innerHTML="
         "('0'+hr12).slice(-2)+':'+min+'<span class=ampm>'+mark+'</span>';"
         "var hr=d.getHours();document.getElementById('greet').textContent="
         "hr<12?'" + L("صباح الخير", "Good morning") + "':hr<18?'" +
         L("نهارك سعيد", "Good afternoon") + "':'" +
         L("مساء الخير", "Good evening") + "';}tick();setInterval(tick,30000);</script>";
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
  } else
  h += "<form action=\"" + g_profile.SearchAction() +
       "\" method=get><div class=searchbox>"
       "<svg width=20 height=20 viewBox='0 0 24 24' fill=none stroke=currentColor "
       "stroke-width=2><path d='M10.5 4.3a6.2 6.2 0 1 0 .001 0'/>"
       "<path d='M15.2 15.2 20 20'/></svg>"
       "<input name=q placeholder=\"" +
       L("ابحث أو اكتب عنوان URL", "Search or type a URL") +
       "\" autofocus></div></form><div class=grid>";
  if (g_profile.show_shortcuts) {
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
  if (edit_index >= -1) {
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
  // TEAM16: ودجت Talk على NTP بقرار Rust الحي
  // (show_together + سياسة التعطيل)؛ خاصة بلا ودجت.
  // السجل عند تغير القرار وحده حتى لا يفيض كل رسم.
  {
    bool talk_visible = false && !private_window &&
                        onyx_talk_ntp_visible(g_profile_dir.c_str()) == 1;
    static int last_talk_visible = -1;
    if (static_cast<int>(talk_visible) != last_talk_visible) {
      last_talk_visible = talk_visible ? 1 : 0;
      Log("TALK_NTP_WIDGET",
          std::string("visible=") + (talk_visible ? "1" : "0") +
              " private=" + (private_window ? "1" : "0"));
    }
    if (talk_visible)
      h += "<div class=customize style='inset-inline-start:20px;"
           "inset-inline-end:auto;bottom:104px'>"
           "<a href=\"onyx://talk\">" +
           L("مكالمات Talk", "ONYX Talk") + "</a></div>";
  }
  if (false && g_profile.show_stats) {
    long long total = g_profile.ads_blocked;
    long long secs = total * 50 / 1000;
    // TEAM13: درع ذهبي عند بداية بطاقة الإحصاء كما
    // الهدف المعتمد (كان غائبًا في المضيف الحي).
    h += "<div class=stats><svg width=26 height=26 viewBox='0 0 24 24' "
         "fill=none stroke='#c7b280' stroke-width=2 aria-hidden=true>"
         "<path d='M12 3l7 3v5c0 5-3.5 8-7 10-3.5-2-7-5-7-10V6z'/>"
         "<path d='M9.5 12l2 2 3.5-4'/></svg>"
         "<div><div class=v>" + std::to_string(total) +
         "</div><div class=t>" + L("إعلان/متعقّب محجوب", "Ads & trackers blocked") +
         "</div></div><div><div class=v>" + std::to_string(blocked) +
         "</div><div class=t>" + L("في هذه الجلسة", "This session") +
         "</div></div><div><div class=v>" + std::to_string(secs) + "s</div>"
         "<div class=t>" + L("وقت محفوظ تقديري", "Est. time saved") +
         "</div></div></div>";
  }
  // TEAM13: شرائح التخصيص تحمل حالة widget نفسه
  // (نقطة ذهبية + aria-pressed) فلا يخمّن المستخدم
  // ما هو مشغّل؛ الترتيب كما الهدف: تخصيص عند نهاية
  // الاتجاه أخيرًا في التدفق.
  auto chip = [&](const char* action, const std::string& label, bool on) {
    return "<a href=\"onyx://newtab?action=" + std::string(action) +
           "\" aria-pressed=\"" + (on ? "true" : "false") + "\">" +
           (on ? "<span style='color:#c7b280'>●</span>" : "") + label +
           "</a>";
  };
  h += "<div class=customize>"
       "<a href=\"onyx://newtab?action=bg-next\">" + L("خلفية تالية", "Next background") + "</a>" +
       chip("toggle-stats", L("إحصاء الحجب", "Shields stats"),
            g_profile.show_stats) +
       chip("toggle-shortcuts", L("الاختصارات", "Shortcuts"),
            g_profile.show_shortcuts) +
       chip("toggle-clock", L("الساعة", "Clock"), g_profile.show_clock) +
       "<a href=\"onyx://settings\">"
       "<svg width=16 height=16 viewBox='0 0 24 24' fill=none stroke=currentColor "
       "stroke-width=2><path d='M12 8.6a3.4 3.4 0 1 0 .001 0'/>"
       "<path d='M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1"
       "M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1'/></svg>" +
       L("تخصيص", "Customize") + "</a>"
       "</div></body></html>";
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
static std::string SettingsHtml() {
  bool ar = g_profile.Ar();
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
      " dir=" + (ar ? "rtl" : "ltr") +
      "><head><meta charset=utf-8><title>" +
      (ar ? "الإعدادات" : "Settings") + "</title><style>"
      // إعدادات بشكل Brave/Chromium: تنقّل جانبي بأيقونات 20
      // (settings_menu.ts) وبطاقات أقسام ومفاتيح تبديل، بهويتنا.
      "*{box-sizing:border-box}"
      "body{background:#fff;"
      ""
      "color:#202124;font-family:'Noto Sans Arabic','Segoe UI',sans-serif;margin:0}"
      "a{color:#202124}.layout{display:flex;max-width:980px;margin:0 auto;align-items:flex-start;gap:32px}"
      // Brave/Chromium settings: nav 256 + content 680 (ours declared where upstream)
      "nav{width:266px;flex:0 0 266px;padding:26px 6px;position:sticky;"
      "top:0;height:100vh;overflow-y:auto;scrollbar-width:none}"
      "nav::-webkit-scrollbar{display:none}"
      "body{scrollbar-width:thin;scrollbar-color:#5d5c58 transparent}"
      "nav a{display:flex;align-items:center;gap:12px;padding:9px 16px;min-height:40px;"
      "border-radius:10px;text-decoration:none;color:#3c4043;font-size:14px;"
      "white-space:nowrap}"
      "nav a:hover{background:rgba(255,220,170,.07)}"
      "nav a.active{background:#e8f0fe;color:#1a73e8;font-weight:650}"
      "nav a.active svg{color:#c7b280}"
      "nav a:focus-visible,.choice:focus-visible,.toggle:focus-visible{outline:2px solid #c7b280;outline-offset:2px}"
      "nav a svg{flex:0 0 auto;color:#cfc4ab}"
      "nav a:hover svg{color:#c7b280}"
      "nav .sep{border-top:1px solid rgba(199,178,128,.28);margin:12px 16px}"
      "main{flex:1;min-width:0;max-width:682px;padding:26px 8px 60px}"
      "h1{font-size:24px;font-weight:700;color:#f5efe2;margin:0 0 18px}"
      "h1 .gold{color:#c7b280;font-size:13px;vertical-align:2px}"
      "h2{scroll-margin-top:18px;font-size:16px;font-weight:650;color:#f5efe2;margin:26px 0 12px;display:flex;align-items:center;gap:10px}"
      "h2:after{content:'';flex:1;height:1px;background:linear-gradient(to left,rgba(199,178,128,.45),transparent)}"
      ".row{display:flex;justify-content:space-between;align-items:center;gap:16px;"
      "padding:8px 18px;background:#fff;border:1px solid #dadce0;"
      "border-bottom:1px solid #e8eaed;font-size:14px;min-height:52px;line-height:1.45;"
      "box-shadow:inset 0 1px 0 rgba(255,220,170,.05)}"
      ".row>div:first-child{min-width:0;overflow-wrap:anywhere}"
      ".row>div:last-child{flex:0 1 auto;min-width:0}"
      ".row:last-of-type{border-radius:0 0 14px 14px}"
      "h2+.row{border-radius:14px 14px 0 0}"
      ".muted{color:#a79d8a;font-size:12.5px;margin-top:3px;line-height:1.5}"
      ".toggle{display:inline-flex;align-items:center;gap:9px;text-decoration:none;"
      "white-space:nowrap;font-size:13px}"
      ".switch{width:40px;height:20px;border-radius:999px;background:#4c4a44;"
      "display:inline-flex;align-items:center;padding:2px;flex:0 0 auto}"
      ".switch .knob{width:16px;height:16px;border-radius:50%;background:#d8d2c4}"
      ".switch.on{background:#c7b280;justify-content:flex-end}"
      ".switch.on .knob{background:#241a0d}"
      ".choices{display:flex;flex-wrap:wrap;gap:6px;justify-content:flex-end}"
      ".choice{text-decoration:none;border:1px solid #454239;border-radius:999px;"
      "padding:6px 14px;white-space:nowrap;font-size:13px;display:inline-block;background:rgba(21,19,18,.9)}"
      ".choice:hover{border-color:#c7b280}"
      ".choice.sel{background:#1a73e8;color:#fff;border-color:#1a73e8;font-weight:700}"
      ".searchwrap{position:relative}"
      ".searchwrap svg{position:absolute;inset-inline-start:16px;top:50%;transform:translateY(-50%);color:#a8a8a8;pointer-events:none}"
      "#q{width:100%;height:38px;border-radius:999px;border:1px solid #3e3d38;"
      "background:#f1f3f4;color:#202124;padding:0 46px;font-size:14px;outline:none;font-family:inherit}"
      "#q:focus{border-color:#c7b280;box-shadow:0 0 0 3px rgba(199,178,128,.15)}"
      ".badge{background:#c7b280;color:#1a1405;border-radius:5px;padding:1px 8px;font-weight:750}"
      ".big{font-size:24px;font-weight:800;color:#c7b280}"
      // RTL narrow: nav becomes top chip bar, rows stack, no clipping/crowding
      "@media (max-width:820px){.layout{flex-direction:column}"
      "nav{width:100%;flex:none;height:auto;position:static;display:flex;flex-wrap:wrap;gap:4px;padding:16px 12px 4px}"
      "nav .brandline{width:100%}nav .sep{display:none}"
      "main{width:100%;max-width:100%;padding:16px 16px 48px}}"
      "@media (max-width:560px){.row{flex-direction:column;align-items:flex-start;gap:10px}"
      ".choices{justify-content:flex-start}}"
      "</style></head><body><div class=layout><nav>"
      "<div class=brandline dir=ltr style='font-weight:700;font-size:15px;letter-spacing:2.5px;padding:2px 16px 20px;text-align:start'>"
      "Settings</div>";
  struct Sec { const char* id; const char* ar; const char* en; };
  static const Sec kSecs[] = {
      {"appearance", "المظهر", "Appearance"}, {"search", "محرك البحث", "Search"},
      {"shields", "الحماية Shields", "Shields"}, {"privacy", "الخصوصية", "Privacy"},
      {"startup", "بدء التشغيل", "On startup"}, {"downloads", "التنزيلات", "Downloads"},
      {"performance", "الأداء والذاكرة", "Performance"},
      {"languages", "اللغات", "Languages"}, {"about", "حول", "About"}};
  auto nav_icon = [](const char* id) {
    std::string p;
    std::string i = id;
    if (i == "appearance") p = "<path d='M12 3.5a8.5 8.5 0 1 0 3 16.4c1.2-.5 1.6-1.4 1.2-2.4-.3-.9.4-1.7 1.4-1.7H19a2.5 2.5 0 0 0 2.5-2.5C21.5 7.6 17.2 3.5 12 3.5z'/><circle cx=7.5 cy=10.5 r=1.1/><circle cx=11 cy=7 r=1.1/><circle cx=15.5 cy=8.5 r=1.1/>";
    else if (i == "search") p = "<path d='M10.5 4.3a6.2 6.2 0 1 0 .001 0'/><path d='M15.2 15.2 20 20'/>";
    else if (i == "shields") p = "<path d='M12 3l7 2.5V12c0 4-3 7-7 9-4-2-7-5-7-9V5.5z'/><path d='M9 12l2.2 2.2L15.5 9.5'/>";
    else if (i == "privacy") p = "<path d='M6 10.5h12V20H6z'/><path d='M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5'/><circle cx=12 cy=15.2 r=1.2/>";
    else if (i == "startup") p = "<path d='M5 12a7 7 0 1 1 2 4.9'/><path d='M5 12V6m0 6h6'/>";
    else if (i == "downloads") p = "<path d='M12 4v11m-5-4.5L12 15l5-4.5M5 19.5h14'/>";
    else if (i == "performance") p = "<path d='M4 14a8 8 0 1 1 16 0'/><path d='M12 14l4-4'/><path d='M4 18h16'/>";
    else if (i == "languages") p = "<path d='M12 3.5a8.5 8.5 0 1 0 .001 0'/><path d='M3.5 12h17M12 3.5v17'/>";
    else if (i == "passwords") p = "<circle cx=8 cy=15 r=4.6/><path d='M11.4 11.6 20 3M16.5 6.5 19.5 9.5M13.8 9.2 16.3 11.7'/>";
    else if (i == "extensions") p = "<path d='M10 4h4v3a2 2 0 1 0 4 0h2v5h-3a2 2 0 1 0 0 4h3v4h-6v-3a2 2 0 1 0-4 0v3H4v-6h3a2 2 0 1 0 0-4H4V7h6z'/>";
    else if (i == "wallet") p = "<path d='M4 7.5A2.5 2.5 0 0 1 6.5 5H18a1.5 1.5 0 0 1 1.5 1.5V8'/><path d='M4 7.5h14.5A1.5 1.5 0 0 1 20 9v8a1.5 1.5 0 0 1-1.5 1.5H6A2 2 0 0 1 4 16.5z'/><circle cx=16.6 cy=13.5 r=1.1/>";
    else if (i == "sync") p = "<path d='M20 12a8 8 0 1 1-2.3-5.6M20 3v4h-4'/>";
    else if (i == "accessibility") p = "<circle cx=12 cy=5 r=2/><path d='M4 9.5h16M12 9.5V15m0 0-3.5 6M12 15l3.5 6'/>";
    else if (i == "about") p = "<path d='M12 3.5a8.5 8.5 0 1 0 .001 0'/><path d='M12 11v5'/><path d='M12 8h.01'/>";
    else p = "<path d='M12 3.5a8.5 8.5 0 1 0 .001 0'/>";
    return "<svg width=20 height=20 viewBox='0 0 24 24' fill=none "
           "stroke=currentColor stroke-width=1.8>" + p + "</svg>";
  };
  bool first_sec = true;
  for (auto& sec : kSecs) {
    h += "<a" + std::string(first_sec ? " class=active" : "") +
         " href=\"#sec-" + std::string(sec.id) + "\">" + nav_icon(sec.id) +
         L(sec.ar, sec.en) + "</a>";
    first_sec = false;
  }
  h += "<div class=sep></div>"
       "<a href=\"onyx://passwords\">" + nav_icon("passwords") +
       L("كلمات المرور", "Passwords") + "</a>"
       "<a href=\"onyx://extensions\">" + nav_icon("extensions") +
       L("الإضافات", "Extensions") + "</a>"
       "<a href=\"onyx://wallet\">" + nav_icon("wallet") +
       L("المحفظة", "Wallet") + "</a>"
       "<a href=\"onyx://sync\">" + nav_icon("sync") +
       L("المزامنة", "Sync") + "</a>"
       "<a href=\"onyx://accessibility\">" + nav_icon("accessibility") +
       L("إمكانية الوصول", "Accessibility") + "</a>";
  h += "</nav><main><h1>" + L("الإعدادات", "Settings") + "</h1>"
       "<div class=searchwrap><svg width=18 height=18 viewBox='0 0 24 24' fill=none "
       "stroke=currentColor stroke-width=2><path d='M10.5 4.3a6.2 6.2 0 1 0 .001 0'/>"
       "<path d='M15.2 15.2 20 20'/></svg>"
       "<input id=q placeholder=\"" + L("ابحث في الإعدادات", "Search settings") + "\"></div>"
       "<script>document.addEventListener('DOMContentLoaded',function(){"
       "document.getElementById('q').addEventListener('input',function(e){"
       "var q=e.target.value.toLowerCase();"
       "if(q){document.querySelectorAll('.settings-section').forEach(function(sec){sec.style.display='';});"
       "var ov=document.getElementById('sec-overview');if(ov)ov.style.display='none';}"
       "document.querySelectorAll('.row').forEach(function(r){"
       "r.style.display=r.textContent.toLowerCase().includes(q)?'':'none';});});"
       // Abdullah: each settings section is its own view.
       // Clicking a section shows only it (no long scroll page,
       // no content leaking between sections); back returns to
       // the overview. Search temporarily shows matches across
       // sections.
       "var main=document.querySelector('main');"
       "var secs=[];"
       "document.querySelectorAll('h2[id^=sec-]').forEach(function(h){"
       "var sec=document.createElement('section');"
       "sec.dataset.sec=h.id;sec.className='settings-section';"
       "h.parentNode.insertBefore(sec,h);"
       "var n=h;while(n&&!(n.tagName==='H2'&&n!==h)){var nx=n.nextSibling;"
       "sec.appendChild(n);n=nx;}"
       "secs.push(sec);});"
       "var back=document.createElement('button');back.id='sec-back';"
       "back.textContent=document.documentElement.lang==='en'?'\\u2190 All settings':'\\u2192 كل الإعدادات';"
       "back.style.cssText='display:none;background:#1c1a14;color:#f0d48a;"
       "border:1px solid rgba(217,169,63,.45);border-radius:999px;"
       "padding:7px 16px;font-size:14px;cursor:pointer;margin:0 0 14px';"
       "main.insertBefore(back,main.children[2]||null);"
       "function setActive(id){document.querySelectorAll('nav a').forEach(function(x){"
       "x.classList.toggle('active',x.getAttribute('href')==='#'+id);});}"
       "function showSection(id){secs.forEach(function(sec){"
       "sec.style.display=sec.dataset.sec===id?'':'none';});"
       "back.style.display='';setActive(id);window.scrollTo(0,0);"
       "var h=document.getElementById(id);"
       "document.title='SETTINGS_SECTION:'+id+':'+(h?h.textContent:'');}"
       "function showOverview(){secs.forEach(function(sec){"
       "sec.style.display='none';});back.style.display='none';"
       "setActive('');window.scrollTo(0,0);"
       "document.title='SETTINGS_OVERVIEW';"
       "var ov=document.getElementById('sec-overview');"
       "if(ov)ov.style.display='';}"
       "var ov=document.createElement('div');ov.id='sec-overview';"
       "ov.style.cssText='display:grid;grid-template-columns:repeat(auto-fill,minmax(190px,1fr));gap:12px;margin-top:18px';"
       "secs.forEach(function(sec){var h=sec.querySelector('h2');"
       "var card=document.createElement('button');"
       "card.textContent=h?h.textContent:sec.dataset.sec;"
       "card.style.cssText='text-align:start;background:rgba(21,19,18,.94);"
       "color:#f0d48a;border:1px solid rgba(217,169,63,.35);border-radius:14px;"
       "padding:18px;font-size:16px;cursor:pointer';"
       "card.onclick=function(){ov.style.display='none';showSection(sec.dataset.sec);};"
       "ov.appendChild(card);});"
       "main.appendChild(ov);"
       "back.onclick=function(){showOverview();};"
       "document.querySelectorAll('nav a[href^=\"#sec-\"]').forEach(function(a){"
       "a.addEventListener('click',function(e){e.preventDefault();"
       "var ov2=document.getElementById('sec-overview');"
       "if(ov2)ov2.style.display='none';"
       "showSection(a.getAttribute('href').slice(1));});});"
       "showOverview();});"
       "</script>";
  auto row = [&](const std::string& label, const std::string& sub,
                 const std::string& control) {
    h += "<div class=row><div>" + label +
         (sub.empty() ? "" : "<div class=muted>" + sub + "</div>") +
         "</div><div>" + control + "</div></div>";
  };
  h += "<h2 id=sec-appearance>" + L("المظهر", "Appearance") + "</h2>";
  {
    std::string theme = "onyx";
    for (auto& u : g_profile.unknown_lines)
      if (u.rfind("theme=", 0) == 0) theme = u.substr(6);
    row(L("الهوية", "Theme"),
        L("الافتراضي فحمي داكن وذهبي عتيق كما ONYX CODE",
          "Default deep charcoal & antique gold, as ONYX CODE"),
        ChoiceLinks("theme",
                    {{"onyx", L("أسود/ذهبي", "Black/Gold")},
                     {"classic", L("كلاسيك بني", "Classic brown")}},
                    theme));
  }
  row(L("شريط الإشارات على صفحة البداية", "Bookmarks bar on New Tab"), "",
      ToggleLink("bookmarks_bar", g_profile.bookmarks_bar));
  row(L("شريط الإشارات دائمًا", "Always show bookmarks bar"),
      L("على كل الصفحات لا صفحة البداية فقط", "On every page, not just New Tab"),
      ToggleLink("bookmarks_bar_always", g_profile.bookmarks_bar_always));
  row(L("تبويبات عمودية", "Vertical tabs"), "",
      ToggleLink("vertical_tabs", g_profile.vertical_tabs));
  row(L("عمودية أيقونات فقط", "Collapsed vertical tabs"),
      L("شريط ضيق بالأيقونات", "Narrow icon-only strip"),
      ToggleLink("vertical_collapsed", g_profile.vertical_collapsed));
  row(L("الشريط الجانبي", "Sidebar"), "",
      ToggleLink("sidebar_on", g_profile.sidebar_on));
  row(L("اختصارات صفحة البداية", "New Tab shortcuts"),
      L("بلاطات قابلة للتحرير والسحب من صفحة البداية",
        "Editable, draggable tiles on the New Tab page"),
      ToggleLink("show_shortcuts", g_profile.show_shortcuts));
  row(L("إحصاء الحجب في صفحة البداية", "Shields stats on New Tab"), "",
      ToggleLink("show_shields_stats", g_profile.show_stats));
  row(L("الساعة والتحية", "Clock & greeting"), "",
      ToggleLink("show_clock", g_profile.show_clock));
  row(L("خلفية صفحة البداية", "New Tab background"), "",
      "<a class=toggle href=\"onyx://settings?action=bg-next\">" +
          L("التالية", "Next") + " (" +
          std::to_string(g_profile.background_index + 1) + "/4)</a>");
  h += "<h2 id=sec-search>" + L("محرك البحث", "Search engine") + "</h2>";
  row(L("المحرك الافتراضي", "Default engine"), "",
      ChoiceLinks("search_engine",
                  {{"duckduckgo", "DuckDuckGo"},
                   {"google", "Google"}, {"bing", "Bing"}},
                  g_profile.search_engine));
  h += "<h2 id=sec-shields>" + L("الحماية Shields", "Shields") + "</h2>";
  row(L("Shields مفعّلة افتراضيًا", "Shields on by default"),
      L("حجب إعلانات ومتعقبات؛ لكل موقع من زر Shields", "Ads & trackers; per-site from the Shields button"),
      ToggleLink("shields_enabled_default", g_profile.shields_default));
  row(L("إجمالي المحجوب", "Total blocked"),
      L("إعلانات ومتعقبات منذ التثبيت", "Ads & trackers since install"),
      "<span class=big>" + std::to_string(g_profile.ads_blocked) + "</span>");
  row(L("أذونات المواقع", "Site permissions"),
      L("كاميرا/ميكروفون/موقع/إشعارات لكل موقع",
        "Camera/microphone/location/notifications per site"),
      "<a class=choice href=\"onyx://permissions\">" + L("فتح", "Open") + "</a>");
  h += "<h2 id=sec-privacy>" + L("الخصوصية", "Privacy") + "</h2>";
  row("Global Privacy Control (GPC)",
      L("ترويسة Sec-GPC وإشارة المتصفح", "Sec-GPC header & browser signal"),
      ToggleLink("gpc_enabled", g_profile.gpc));
  h += "<h2 id=sec-startup>" + L("بدء التشغيل", "On startup") + "</h2>";
  row(L("عند الفتح", "On open"), "",
      ChoiceLinks("startup", {{"ntp", L("صفحة بداية", "New Tab")},
                              {"restore", L("استعادة الجلسة", "Restore session")}},
                  g_profile.startup));
  h += "<h2 id=sec-downloads>" + L("التنزيلات", "Downloads") + "</h2>";
  row(L("مدير التنزيلات", "Download manager"),
      L("بحث وإيقاف واستئناف من حيث توقف وفتح",
        "Search, pause, byte-range resume, open"),
      "<a class=choice href=\"onyx://downloads\">" + L("فتح", "Open") + "</a>");
  row(L("السؤال عن مكان الحفظ", "Ask where to save each file"), "",
      ToggleLink("ask_download_path", g_profile.ask_download_path));
  // TEAM12: إعداد PDF الثنائي الوحيد كما Brave.
  row(L("ملفات PDF", "PDF files"),
      L("فتح في عارض المتصفح أو تنزيلها",
        "Open in the browser viewer or download them"),
      ChoiceLinks("pdf_open_behavior",
                  {{"open", L("فتح في المتصفح", "Open in browser")},
                   {"download", L("تنزيل", "Download")}},
                  onyx_pdf_open_behavior(g_profile_dir.c_str()) == 1
                      ? "download"
                      : "open"));
  h += "<h2 id=sec-performance>" + L("الأداء والذاكرة", "Performance & memory") + "</h2>";
  row(L("تعليق التبويبات الخاملة بعد", "Suspend inactive tabs after"),
      L("تبويب صوته مشغّل أو فيه نموذج غير محفوظ لا يُعلَّق؛ "
        "وتبويب لا يرد عارضه على القياس يبقى مفتوحًا",
        "Tabs playing audio or with unsaved forms are not "
        "suspended; a tab whose page does not answer the "
        "check stays open"),
      ChoiceLinks("suspend_idle_minutes",
                  {{"0", L("افتراضي", "Default")}, {"5", "5 " + L("دقائق", "min")},
                   {"15", "15 " + L("دقيقة", "min")}, {"30", "30 " + L("دقيقة", "min")},
                   {"60", "60 " + L("دقيقة", "min")}},
                  std::to_string(g_profile.suspend_idle_minutes)));
  row(L("الاعتمادية والذاكرة", "Reliability & memory"), "",
      "<a class=choice href=\"onyx://reliability\">" + L("فتح", "Open") + "</a>");
  h += "<h2 id=sec-languages>" + L("اللغات", "Languages") + "</h2>";
  row(L("اللغات المفضلة", "Preferred languages"), L("ترتيب لغات المحتوى", "Content language order"), ChoiceLinks("language", {{"ar", "العربية"}, {"en", "English"}}, g_profile.lang));
  row(L("التدقيق الإملائي", "Spell check"), "", ToggleLink("spellcheck", true));
  row(L("Brave Translate", "Brave Translate"), L("عرض ترجمة الصفحات", "Offer to translate pages"), ToggleLink("translate_offer", true));
  row(L("لغة الواجهة", "Interface language"),
      L("العربية باتجاه RTL", "Arabic is RTL"),
      ChoiceLinks("language", {{"ar", "العربية"}, {"en", "English"}}, g_profile.lang));
  h += "<h2 id=sec-about>" + L("حول ONYX RUST", "About ONYX RUST") + "</h2>";
  row(L("الإصدار والمحرك", "Version & engine"),
      L("CEF/Chromium الفعليان في هذا البناء", "Actual CEF/Chromium in this build"),
      "<a class=choice href=\"onyx://version\">" + L("فتح", "Open") + "</a>");
  row(L("اختصارات لوحة المفاتيح", "Keyboard shortcuts"), "",
      "<a class=choice href=\"onyx://shortcuts\">" + L("فتح", "Open") + "</a>");
  h += "</main></div></body></html>";
  return h;
}

