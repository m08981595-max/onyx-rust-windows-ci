// TEAM17-UI-SURFACES: أسطح الإعدادات وNTP بهوية سوداء/ذهبية
// قريبة من Brave وبقياسات مصدره (docs/TEAM17-UI-SURFACES-AR.md).
// نطاق منفصل عن فريق chrome: هذا الملف ملك فريق الأسطح وحده؛
// stage7_host.cc (تبويبات/شريط أدوات/قوائم) لا يُلمس إلا بسطر
// include هذا ونداء ApplyOnyxTheme في ShieldsPopup. يُضمَّن مرة
// واحدة بعد تعريف g_profile/g_profile_dir وHtmlEscape وFFI
// onyx_talk_ntp_visible/onyx_pdf_open_behavior، لا header عام.
#pragma once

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
  // TEAM11 (بندا 32/33): الخلفيات الأربع كلها داكنة
  // بهوية ONYX سوداء/ذهبية كما الهدف المعتمد؛ الدوران
  // لخلفية فاتحة (لقطة TEAM10 ‏10) كان يكسر الهوية.
  // توهّج/موجات ذهبية خفيفة CSS لا صورة خارجية.
  static const char* kOnyxBackgrounds[4] = {
      "radial-gradient(ellipse at 85% 115%,rgba(255,204,0,.20),"
      "transparent 55%),radial-gradient(ellipse at 8% 108%,"
      "rgba(255,204,0,.10),transparent 50%),"
      "linear-gradient(160deg,#050505 0%,#161616 55%,#000 100%)",
      "radial-gradient(circle at 28% 18%,#333 0%,transparent 55%),"
      "radial-gradient(ellipse at 90% 110%,rgba(255,204,0,.16),"
      "transparent 52%),linear-gradient(200deg,#0d0d0d,#000)",
      "repeating-radial-gradient(ellipse at 88% 118%,"
      "rgba(255,204,0,.07) 0 1px,transparent 1px 26px),"
      "linear-gradient(160deg,#000,#1a1a1a 60%,#050505)",
      "radial-gradient(ellipse at 50% -10%,rgba(255,204,0,.13),"
      "transparent 55%),linear-gradient(180deg,#141414,#000 70%)"};
  bool light = false;
  std::string fg = "#fff";
  std::string card = "rgba(24,24,24,.88)";
  std::string border = "rgba(255,204,0,.20)";
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
                  " dir=" + (ar ? "rtl" : "ltr") +
                  "><head><meta charset=utf-8><title>New Tab</title><style>";
  h += "body{margin:0;font-family:sans-serif;color:" + fg +
       ";background:" + kOnyxBackgrounds[bg] + ";min-height:100vh}"
       "a{color:inherit}"
       ".brand{position:fixed;top:18px;inset-inline-start:22px;font-weight:800;"
       "letter-spacing:2px;font-size:15px}.brand span{background:#ffcc00"
       ";color:#000;padding:1px 7px;border-radius:4px}"
       ".wrap{max-width:760px;margin:0 auto;text-align:center;padding:11vh 20px 90px}"
       ".clock{font-size:68px;direction:ltr;font-weight:250;line-height:1.05;letter-spacing:1px}"
       ".clock .ampm{font-size:26px;font-weight:600;color:#ffcc00;opacity:.95;"
       "margin-inline-start:10px;vertical-align:baseline}"
       ".greet{opacity:.82;margin:8px 0 0;font-size:16px}"
       ".greet:after{content:'';display:block;width:34px;height:2px;"
       "background:#ffcc00;border-radius:2px;margin:10px auto 0;opacity:.85}"
       "form{margin:34px auto 0;max-width:540px}"
       ".searchbox{display:flex;align-items:center;gap:8px;height:48px;"
       "border-radius:12px;background:" + card +
       ";border:1px solid rgba(255,204,0,.45)"
       ";padding:0 16px;box-shadow:0 8px 28px rgba(0,0,0,.45),"
       "0 0 22px rgba(255,204,0,.10)}"
       ".searchbox:focus-within{outline:1px solid #ffcc00;outline-offset:1px;"
       "box-shadow:0 8px 28px rgba(0,0,0,.45),0 0 30px rgba(255,204,0,.22)}"
       ".searchbox svg{flex:0 0 auto;opacity:.75}"
       ".searchbox input{flex:1;border:0;background:transparent;color:" + fg +
       ";font-size:15px;outline:none;min-width:0}"
       ".grid{display:flex;gap:8px;justify-content:center;flex-wrap:wrap;"
       "margin-top:30px}"
       ".tile{width:72px;height:107px;display:flex;flex-direction:column;"
       "align-items:center;gap:7px;text-decoration:none;font-size:12px;"
       "position:relative;padding-top:4px;border-radius:12px}"
       ".tile:hover{background:rgba(255,204,0,.08)}"
       ".tile:focus-visible,.customize a:focus-visible{outline:2px solid #ffcc00;outline-offset:2px}"
       ".tile .ic{color:#ffcc00}"
       ".tile:hover .ic{border-color:rgba(255,204,0,.65)}"
       ".tile .ic{width:56px;height:56px;border-radius:16px;"
       "background:linear-gradient(160deg,rgba(46,46,46,.95),rgba(16,16,16,.95));"
       ";border:1px solid " + border +
       ";display:flex;align-items:center;justify-content:center;"
       "font-size:24px;font-weight:800}"
       ".tile .lb{max-width:70px;white-space:nowrap;overflow:hidden;"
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
       "background:#ffcc00;color:#000;font-weight:700}"
       ".stats{position:fixed;bottom:20px;inset-inline-start:20px;background:" +
       card + ";border:1px solid " + border +
       ";border-radius:14px;padding:14px 18px;display:flex;gap:26px;border-top:2px solid #ffcc00;"
       "box-shadow:0 8px 28px rgba(0,0,0,.3)}"
       ".stats>div+div{border-inline-start:1px solid rgba(255,204,0,.18);padding-inline-start:26px}"
       ".stats .v{font-size:24px;font-weight:700}.stats .t{opacity:.75;"
       "font-size:12px}"
       ".customize{position:fixed;bottom:20px;inset-inline-end:20px;max-width:46vw;"
       "display:flex;gap:8px;align-items:center;flex-wrap:wrap;justify-content:flex-end}"
       ".customize a{background:" + card + ";border:1px solid " + border +
       ";border-radius:999px;padding:8px 14px;text-decoration:none;"
       "font-size:13px;display:inline-flex;gap:7px;align-items:center}"
       ".customize a:hover{outline:1px solid #ffcc00}"
       // TEAM12 widgets: تحت 900px تتكدس الإحصاء
       // والتخصيص في التدفق بدل زاويتين متصادمتين.
       "@media (max-width:900px){.wrap{padding:64px 14px 30px}.brand{top:14px;inset-inline-start:16px}"
       ".clock{font-size:48px}.stats{position:static;margin:22px auto 0;"
       "max-width:520px;justify-content:center;flex-wrap:wrap}"
       ".customize{position:static;justify-content:center;flex-wrap:wrap;max-width:100%;"
       "margin:16px auto 26px;padding:0 12px}}"
       "</style></head><body>"
       "<div class=brand><b style='color:#ffcc00'>◆</b> ONYX "
       "<span>RUST</span></div><div class=wrap>";
  if (g_profile.show_clock)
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
  h += "<form action=\"" + g_profile.SearchAction() +
       "\" method=get><div class=searchbox>"
       "<svg width=20 height=20 viewBox='0 0 24 24' fill=none stroke=currentColor "
       "stroke-width=2><path d='M10.5 4.3a6.2 6.2 0 1 0 .001 0'/>"
       "<path d='M15.2 15.2 20 20'/></svg>"
       "<input name=q placeholder=\"" +
       L("ابحث أو اكتب عنوانًا", "Search or type a URL") +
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
    bool talk_visible = !private_window &&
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
           "inset-inline-end:auto;bottom:110px'>"
           "<a href=\"onyx://talk\">" +
           L("مكالمات Talk", "ONYX Talk") + "</a></div>";
  }
  if (g_profile.show_stats) {
    long long total = g_profile.ads_blocked;
    long long secs = total * 50 / 1000;
    // TEAM13: درع ذهبي عند بداية بطاقة الإحصاء كما
    // الهدف المعتمد (كان غائبًا في المضيف الحي).
    h += "<div class=stats><svg width=26 height=26 viewBox='0 0 24 24' "
         "fill=none stroke='#ffcc00' stroke-width=2 aria-hidden=true>"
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
           (on ? "<span style='color:#ffcc00'>●</span>" : "") + label +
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
      "><head><meta charset=utf-8><title>Settings</title><style>"
      // إعدادات بشكل Brave/Chromium: تنقّل جانبي بأيقونات 20
      // (settings_menu.ts) وبطاقات أقسام ومفاتيح تبديل، بهويتنا.
      "*{box-sizing:border-box}"
      "body{background:radial-gradient(900px 520px at 85% -10%,rgba(255,204,0,.07),transparent 60%),#0a0a0a;"
      "color:#fff;font-family:sans-serif;margin:0}"
      "a{color:#fff}.layout{display:flex;max-width:1040px;margin:0 auto;align-items:flex-start}"
      // Brave/Chromium settings: nav 256 + content 680 (ours declared where upstream)
      "nav{width:256px;flex:0 0 256px;padding:28px 12px;position:sticky;"
      "top:0;height:100vh;overflow-y:auto}"
      "nav a{display:flex;align-items:center;gap:14px;padding:10px 14px;"
      "border-radius:999px;text-decoration:none;opacity:.85;font-size:14px;"
      "white-space:nowrap}"
      "nav a:hover{background:#1f1f1f;opacity:1}"
      "nav a:focus-visible,.choice:focus-visible,.toggle:focus-visible{outline:2px solid #ffcc00;outline-offset:2px}"
      "nav a svg{flex:0 0 auto;color:#a8a8a8}"
      "nav a:hover svg{color:#ffcc00}"
      "nav .sep{border-top:1px solid #262626;margin:14px 10px}"
      "main{flex:1;min-width:0;max-width:680px;padding:28px 24px 60px}"
      "h1{font-size:22px;font-weight:600;margin:0 0 16px}"
      "h1 .gold{color:#ffcc00;font-size:13px;vertical-align:2px}"
      "h2{font-size:15px;font-weight:600;margin:30px 0 10px;display:flex;align-items:center;gap:10px}"
      "h2:after{content:'';flex:1;height:1px;background:linear-gradient(to left,rgba(255,204,0,.45),transparent)}"
      ".row{display:flex;justify-content:space-between;align-items:center;gap:16px;"
      "padding:14px 18px;background:#141414;border:1px solid #262626;"
      "border-bottom:0;font-size:14px;min-height:56px}"
      ".row>div:first-child{min-width:0;overflow-wrap:anywhere}"
      ".row>div:last-child{flex:0 1 auto;min-width:0}"
      ".row:last-of-type{border-bottom:1px solid #262626;border-radius:0 0 16px 16px}"
      "h2+.row{border-radius:16px 16px 0 0}"
      ".muted{color:#a8a8a8;font-size:12.5px;margin-top:3px;line-height:1.5}"
      ".toggle{display:inline-flex;align-items:center;gap:9px;text-decoration:none;"
      "white-space:nowrap;font-size:13px}"
      ".switch{width:40px;height:22px;border-radius:999px;background:#3a3a3a;"
      "display:inline-flex;align-items:center;padding:3px;flex:0 0 auto}"
      ".switch .knob{width:16px;height:16px;border-radius:50%;background:#a8a8a8}"
      ".switch.on{background:#ffcc00;justify-content:flex-end}"
      ".switch.on .knob{background:#000}"
      ".choices{display:flex;flex-wrap:wrap;gap:6px;justify-content:flex-end}"
      ".choice{text-decoration:none;border:1px solid #404040;border-radius:999px;"
      "padding:6px 14px;white-space:nowrap;font-size:13px;display:inline-block}"
      ".choice:hover{border-color:#ffcc00}"
      ".choice.sel{background:#ffcc00;color:#000;border-color:#ffcc00;font-weight:700}"
      ".searchwrap{position:relative}"
      ".searchwrap svg{position:absolute;inset-inline-start:16px;top:50%;transform:translateY(-50%);color:#a8a8a8;pointer-events:none}"
      "#q{width:100%;height:44px;border-radius:999px;border:1px solid #2c2c2c;"
      "background:#141414;color:#fff;padding:0 46px;font-size:14px;outline:none}"
      "#q:focus{border-color:#ffcc00;box-shadow:0 0 0 3px rgba(255,204,0,.15)}"
      ".badge{background:#ffcc00;color:#000;border-radius:6px;padding:1px 8px;font-weight:800}"
      ".big{font-size:24px;font-weight:800;color:#ffcc00}"
      // RTL narrow: nav becomes top chip bar, rows stack, no clipping/crowding
      "@media (max-width:820px){.layout{flex-direction:column}"
      "nav{width:100%;flex:none;height:auto;position:static;display:flex;flex-wrap:wrap;gap:4px;padding:16px 12px 4px}"
      "nav .brandline{width:100%}nav .sep{display:none}"
      "main{width:100%;max-width:100%;padding:16px 16px 48px}}"
      "@media (max-width:560px){.row{flex-direction:column;align-items:flex-start;gap:10px}"
      ".choices{justify-content:flex-start}}"
      "</style></head><body><div class=layout><nav>"
      "<div class=brandline style='font-weight:800;font-size:20px;padding:0 12px 18px'>"
      "<span style='color:#ffcc00;font-size:13px'>◆</span> ONYX <span class=badge>RUST</span></div>";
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
    if (i == "appearance") p = "<path d='M12 3.5a8.5 8.5 0 1 0 .001 0'/><path d='M12 3.5v17'/>";
    else if (i == "search") p = "<path d='M10.5 4.3a6.2 6.2 0 1 0 .001 0'/><path d='M15.2 15.2 20 20'/>";
    else if (i == "shields") p = "<path d='M12 3l7 2.5V12c0 4-3 7-7 9-4-2-7-5-7-9V5.5z'/><path d='M9 12l2.2 2.2L15.5 9.5'/>";
    else if (i == "privacy") p = "<rect x=6 y=10.5 width=12 height=9.5 rx=2/><path d='M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5'/>";
    else if (i == "startup") p = "<path d='M5 12a7 7 0 1 1 2 4.9'/><path d='M5 12V6m0 6h6'/>";
    else if (i == "downloads") p = "<path d='M12 4v11m-5-4.5L12 15l5-4.5M5 19.5h14'/>";
    else if (i == "performance") p = "<path d='M4 14a8 8 0 1 1 16 0'/><path d='M12 14l4-4'/><path d='M4 18h16'/>";
    else if (i == "languages") p = "<path d='M12 3.5a8.5 8.5 0 1 0 .001 0'/><path d='M3.5 12h17M12 3.5v17'/>";
    else if (i == "about") p = "<path d='M12 3.5a8.5 8.5 0 1 0 .001 0'/><path d='M12 11v5'/><path d='M12 8h.01'/>";
    else p = "<path d='M12 3.5a8.5 8.5 0 1 0 .001 0'/>";
    return "<svg width=20 height=20 viewBox='0 0 24 24' fill=none "
           "stroke=currentColor stroke-width=1.8>" + p + "</svg>";
  };
  for (auto& sec : kSecs)
    h += "<a href=\"#sec-" + std::string(sec.id) + "\">" + nav_icon(sec.id) +
         L(sec.ar, sec.en) + "</a>";
  h += "<div class=sep></div>"
       "<a href=\"onyx://passwords\">" + nav_icon("privacy") +
       L("كلمات المرور", "Passwords") + "</a>"
       "<a href=\"onyx://extensions\">" + nav_icon("appearance") +
       L("الإضافات", "Extensions") + "</a>"
       "<a href=\"onyx://wallet\">" + nav_icon("shields") +
       L("المحفظة", "Wallet") + "</a>"
       "<a href=\"onyx://sync\">" + nav_icon("startup") +
       L("المزامنة", "Sync") + "</a>"
       "<a href=\"onyx://accessibility\">" + nav_icon("languages") +
       L("إمكانية الوصول", "Accessibility") + "</a>";
  h += "</nav><main><h1><span class=gold>◆</span> " + L("الإعدادات", "Settings") + "</h1>"
       "<div class=searchwrap><svg width=18 height=18 viewBox='0 0 24 24' fill=none "
       "stroke=currentColor stroke-width=2><path d='M10.5 4.3a6.2 6.2 0 1 0 .001 0'/>"
       "<path d='M15.2 15.2 20 20'/></svg>"
       "<input id=q placeholder=\"" + L("ابحث في الإعدادات", "Search settings") + "\"></div>"
       "<script>document.getElementById('q').addEventListener('input',function(e){"
       "var q=e.target.value.toLowerCase();document.querySelectorAll('.row').forEach(function(r){"
       "r.style.display=r.textContent.toLowerCase().includes(q)?'':'none';});});</script>";
  auto row = [&](const std::string& label, const std::string& sub,
                 const std::string& control) {
    h += "<div class=row><div>" + label +
         (sub.empty() ? "" : "<div class=muted>" + sub + "</div>") +
         "</div><div>" + control + "</div></div>";
  };
  h += "<h2 id=sec-appearance>" + L("المظهر", "Appearance") + "</h2>";
  row(L("الهوية", "Theme"), L("أسود وذهبي ONYX RUST", "ONYX RUST black and gold"),
      "<span style='color:#ffcc00'>◆</span> <span class=badge>RUST</span>");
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
                  {{"onyx", "ONYX"}, {"duckduckgo", "DuckDuckGo"},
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

