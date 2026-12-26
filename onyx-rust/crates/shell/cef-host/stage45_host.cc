// ONYX RUST — مضيف مرحلتي 4 و5 فوق 2 و3: تنزيلات/إشارات/سجل/خزنة/أذونات/مسح/إضافات/محفظة فوق CEF Alloy (Linux إثباتًا).
//
// القرار الملزم (SPEC-AR.md بندا 22 و23، CORE-BUILD-PLAN-AR.md مرحلة 1):
// متصفح شغال فوق Chromium، نفس Brave شكلًا واستعمالًا بأكواد أقل،
// WebView2 أولًا على ويندوز وCEF بديل خلف حدود المحرك وإثبات Linux.
// هذا الملف هو تنفيذ CEF خلف الحدود: نافذة Views أصلية (تبويبات،
// شريط عنوان، أزرار، قائمة، صفحة بداية) وكل تبويب CefBrowserView
// يعرض صفحة حقيقية. منطق الحالة النقي في مكتبة Rust
// (crates/shell/src/browser.rs وomnibox.rs وbrave_layout.rs)؛
// الأبعاد هنا مرآة brave_layout.rs المأخوذة من سورس Brave
// (layout_constants.cc)، والهوية أسود/أبيض (theme.rs).
//
// حدود صريحة: أيقونات نصية لا متجهات Brave، لا سحب تبويبات،
// لا اقتراحات omnibox، قوائم سياق CEF الافتراضية. كلها عيوب
// مرقمة في docs/CORE-STAGE1-AR.md، ولا ادعاء توأم هنا.

#include <algorithm>
#include <cctype>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <string>
#include <functional>
#include <map>
#include <vector>
#include "sandbox_gate.h"
#include "stage23_core.h"
// حدود المحرك Rust فعليًا (R-01): قرار/حقن/عدّاد/عنوان من
// crates/shell/src/ffi.rs خلف EngineBoundary.
extern "C" {
int onyx_shields_decide(const char*, const char*, const char*, int, const char*);
int onyx_injection_js(const char*, int, int, const char*, char*, int);
long long onyx_note_blocked(const char*, const char*);
long long onyx_site_blocked_count(const char*);
void onyx_reset_site_count(const char*);
int onyx_strip_cookie(const char*, const char*, int);
int onyx_https_upgrade(const char*, int, char*, int);
int onyx_resolve_input(const char*, const char*, char*, int);
int onyx_stage45_page(const char*, const char*, const char*, char*, int);
int onyx_stage45_action(const char*, const char*, const char*, char*, int);
int onyx_permission_decide(const char*, const char*, int);
int onyx_extension_scripts(const char*, const char*, char*, int);
}


#include "include/base/cef_callback.h"
#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_color_ids.h"
#include "include/cef_client.h"
#include "include/cef_command_line.h"
#include "include/cef_display_handler.h"
#include "include/cef_download_handler.h"
#include "include/cef_download_item.h"
#include "include/cef_keyboard_handler.h"
#include "include/cef_cookie.h"
#include "include/cef_load_handler.h"
#include "include/cef_permission_handler.h"
#include "include/cef_menu_model.h"
#include "include/cef_menu_model_delegate.h"
#include "include/cef_render_process_handler.h"
#include "include/cef_request_context.h"
#include "include/cef_request_handler.h"
#include "include/cef_resource_request_handler.h"
#include "include/cef_task.h"
#include "include/cef_v8.h"
#include "include/views/cef_box_layout.h"
#include "include/views/cef_browser_view.h"
#include "include/views/cef_browser_view_delegate.h"
#include "include/views/cef_fill_layout.h"
#include "include/views/cef_button_delegate.h"
#include "include/views/cef_label_button.h"
#include "include/views/cef_menu_button.h"
#include "include/views/cef_menu_button_delegate.h"
#include "include/views/cef_overlay_controller.h"
#include "include/views/cef_panel.h"
#include "include/views/cef_panel_delegate.h"
#include "include/views/cef_textfield.h"
#include "include/views/cef_textfield_delegate.h"
#include "include/views/cef_window.h"
#include "include/views/cef_window_delegate.h"
#include "include/wrapper/cef_closure_task.h"
#include "include/wrapper/cef_helpers.h"

// أبعاد Brave (مرآة crates/shell/src/brave_layout.rs).
namespace layout {
constexpr int kTabHeight = 32;
constexpr int kTabStripHeight = 40;
constexpr int kTabGap = 4;
constexpr int kToolbarHeight = 40;
constexpr int kLocationBarHeight = 32;
constexpr int kToolbarButton = 28;
constexpr int kBookmarksBarHeight = 32;  // ليست في brave-core: عيب مفتوح
constexpr int kTabMaxWidth = 240;        // حد Chromium: عيب مفتوح
constexpr int kTabMinWidth = 48;         // حد Chromium: عيب مفتوح
}  // namespace layout

namespace color {
constexpr cef_color_t kBlack = CefColorSetARGB(255, 0, 0, 0);
constexpr cef_color_t kWhite = CefColorSetARGB(255, 255, 255, 255);
constexpr cef_color_t kBg = CefColorSetARGB(255, 10, 10, 10);
constexpr cef_color_t kSurface = CefColorSetARGB(255, 26, 26, 26);
constexpr cef_color_t kSurfaceHover = CefColorSetARGB(255, 42, 42, 42);
constexpr cef_color_t kBorder = CefColorSetARGB(255, 64, 64, 64);
constexpr cef_color_t kMuted = CefColorSetARGB(255, 168, 168, 168);
}  // namespace color

static std::chrono::steady_clock::time_point g_t0;
static double ElapsedMs() {
  return std::chrono::duration<double, std::milli>(
             std::chrono::steady_clock::now() - g_t0)
      .count();
}
static void Log(const char* tag, const std::string& msg) {
  std::printf("[%9.1f ms] %s %s\n", ElapsedMs(), tag, msg.c_str());
  std::fflush(stdout);
}

// WSKR-03/05: نفس تنقيح سجل stage7 (مخطط حساس
// حالة/مسافات تحكم، لا مسار/محتوى/استعلام).
static std::string StripQuery(const std::string& url) {
  size_t cut = url.find_first_of("?#");
  return cut == std::string::npos ? url : url.substr(0, cut);
}
static std::string SafeUrlForLog(const std::string& url) {
  // WSKR-03: تطبيع قبل الحجب كما محلل Chromium:
  // تاب/سطر جديد/إرجاع تُحذف من الرابط كله،
  // وC0/مسافة بادئة تُجرَّد، والمخطط يُقارن بلا
  // حساسية حالة؛ فـFILE:/DATA:/MAILTO: ومسافة
  // بادئة وتاب داخل javascript لا تمر حرفية
  // في أي سجل تنقّل/حجب/تنزيل. بقية تحكم C0/DEL
  // تُحذف من الناتج فلا حقن أسطر سجل.
  std::string cleaned;
  cleaned.reserve(url.size());
  for (char ch : url) {
    unsigned char c = static_cast<unsigned char>(ch);
    if (c < 0x20 || c == 0x7f) continue;
    cleaned.push_back(ch);
  }
  size_t begin = cleaned.find_first_not_of(' ');
  cleaned = begin == std::string::npos
                ? std::string()
                : cleaned.substr(begin);
  size_t colon = cleaned.find(':');
  std::string scheme;
  if (colon != std::string::npos && colon > 0 &&
      std::isalpha(static_cast<unsigned char>(cleaned[0]))) {
    bool valid = true;
    for (size_t i = 0; i < colon; i++) {
      unsigned char c = static_cast<unsigned char>(cleaned[i]);
      if (!std::isalnum(c) && c != '+' && c != '-' && c != '.')
        valid = false;
      scheme.push_back(
          static_cast<char>(std::tolower(c)));
    }
    if (!valid) scheme.clear();
  }
  // WSKR-03 احتياط سجل وحده: مخطط حساس مفصول
  // بمسافات داخلية ("java script:"/"file :")
  // لا يمر حرفيًا ولو لم يكن رابطًا شرعيًا.
  auto sensitive = [](const std::string& s) {
    return s == "data" || s == "file" || s == "blob" ||
           s == "mailto" || s == "tel" || s == "sms" ||
           s == "javascript" || s == "vbscript" ||
           s == "view-source";
  };
  if (!sensitive(scheme)) {
    std::string nospace;
    for (char ch : cleaned)
      if (ch != ' ') nospace.push_back(ch);
    size_t nc = nospace.find(':');
    if (nc != std::string::npos && nc > 0 &&
        std::isalpha(
            static_cast<unsigned char>(nospace[0]))) {
      std::string cand;
      bool valid = true;
      for (size_t i = 0; i < nc; i++) {
        unsigned char c =
            static_cast<unsigned char>(nospace[i]);
        if (!std::isalnum(c) && c != '+' && c != '-' &&
            c != '.')
          valid = false;
        cand.push_back(static_cast<char>(std::tolower(c)));
      }
      if (valid && sensitive(cand)) {
        scheme = cand;
        cleaned = nospace;
        colon = nc;
      }
    }
  }
  // مسار file ومحتوى data/blob وعنوان معالج خارجي
  // أو محتوى سكربت لا يُسجل حرفيًا أبدًا؛ المخطط
  // والحجم فقط (WSIR-04/WSJR-06/WSKR-03).
  if (scheme == "data")
    return "data:(internal " + std::to_string(url.size()) +
           " bytes)";
  if (scheme == "file")
    return "file:(local " + std::to_string(url.size()) +
           " bytes)";
  if (scheme == "blob")
    return "blob:(local " + std::to_string(url.size()) +
           " bytes)";
  if (scheme == "mailto" || scheme == "tel" ||
      scheme == "sms" || scheme == "javascript" ||
      scheme == "vbscript")
    return scheme + ":(redacted " +
           std::to_string(url.size()) + " bytes)";
  // WSKRRR-01/02 وWSKRRRRRR-01/02: قائمة سماح لا
  // مطاردة صيغ، وفك صورة الحكم حتى الاستقرار لا
  // بحد مرورات ولا بتعداد صيغ باقية. القطع أولًا
  // عند ?/# حرفية وحدها لأنها وحدها تُنزع من
  // الناتج (استعلام حرفي آمن يبقى آمنًا)، ثم يُفك
  // ترميز % في رأس الصورة تكراريًا حتى لا يبقى
  // أي %XX قابل للفك مهما تراكب الترميز جزئيًا
  // أو متداخلًا أو فوق أي حد سابق (8/32): فاصل
  // أو نقطتان أو slash/backslash جزئية الصيغة
  // تصير حرفها الحقيقي في صورة الحكم ويُحكم
  // عليها بالقاعدة نفسها، وما بقي % بعد الاستقرار
  // فهو خامل لا يصنع فاصلًا ولا مخططًا ولا ذيلًا.
  // الفك بقائمة مرتبطة وطابور مرشحين: كل فك ينقص
  // الطول، وثلاثيات %XX لا تتداخل، فالعمل خطي
  // في طول الرأس بلا حد طبقات وبلا تربيع عدائي.
  // حرف مفكوك قيمته تحكم/مسافة يُحذف فيلتحم
  // جاراه وقد يصنعان ثلاثية جديدة تُفك بدورها.
  // أصل كل حرف متتبع: 1 حرفي، 0 ناتج فك، فذيل
  // محلي خلف فاصل مشفر يُحكم عليه ولو بسلطة إن
  // كانت علامته نفسها مشفرة، ومسار ويب حرفي
  // بسلطة (/home/page) وذيل بريء (query=1) و
  // host:port وC:page في مسار/استعلام وurn:isbn
  // باقية. view-source لا يُعفى إلا بمخطط حرفي
  // فعلًا فيعمل التكرار على ذيله. حجب سجل وحده
  // لا يمس التنقّل؛ مسار نسبي بلا علامة محلية
  // يبقى كما example.com/path مقصودًا.
  {
    std::string compact;
    for (char ch : cleaned)
      if (ch != ' ') compact.push_back(ch);
    size_t literal_sep = compact.find_first_of("?#");
    std::string head = literal_sep == std::string::npos
                           ? compact
                           : compact.substr(0, literal_sep);
    auto hexval = [](char ch) -> int {
      if (ch >= '0' && ch <= '9') return ch - '0';
      if (ch >= 'a' && ch <= 'f') return ch - 'a' + 10;
      if (ch >= 'A' && ch <= 'F') return ch - 'A' + 10;
      return -1;
    };
    size_t n = head.size();
    std::string node_ch = head;
    for (size_t i = 0; i < n; i++)
      node_ch[i] = static_cast<char>(std::tolower(
          static_cast<unsigned char>(node_ch[i])));
    std::string node_origin(n, '\1');
    std::string node_alive(n, '\1');
    size_t* node_prev = n ? new size_t[n] : nullptr;
    size_t* node_next = n ? new size_t[n] : nullptr;
    size_t stack_cap = 3 * n + 3;
    size_t* stack = new size_t[stack_cap];
    size_t stack_size = 0;
    for (size_t i = 0; i < n; i++) {
      node_prev[i] =
          i ? i - 1 : std::string::npos;
      node_next[i] =
          i + 1 < n ? i + 1 : std::string::npos;
      if (node_ch[i] == '%') stack[stack_size++] = i;
    }
    auto push_candidate = [&](size_t idx) {
      if (idx != std::string::npos && node_alive[idx] &&
          node_ch[idx] == '%' && stack_size < stack_cap)
        stack[stack_size++] = idx;
    };
    while (stack_size) {
      size_t idx = stack[--stack_size];
      if (!node_alive[idx] || node_ch[idx] != '%')
        continue;
      size_t mid = node_next[idx];
      if (mid == std::string::npos) continue;
      size_t last = node_next[mid];
      if (last == std::string::npos) continue;
      int hi = hexval(node_ch[mid]);
      int lo = hexval(node_ch[last]);
      if (hi < 0 || lo < 0) continue;
      unsigned char val =
          static_cast<unsigned char>(hi * 16 + lo);
      size_t before = node_prev[idx];
      size_t after = node_next[last];
      node_alive[mid] = '\0';
      node_alive[last] = '\0';
      if (val <= 0x20 || val == 0x7f) {
        node_alive[idx] = '\0';
        if (before != std::string::npos)
          node_next[before] = after;
        if (after != std::string::npos)
          node_prev[after] = before;
        push_candidate(before);
        if (before != std::string::npos)
          push_candidate(node_prev[before]);
      } else {
        node_ch[idx] = static_cast<char>(std::tolower(val));
        node_origin[idx] = '\0';
        node_next[idx] = after;
        if (after != std::string::npos)
          node_prev[after] = idx;
        push_candidate(idx);
        push_candidate(before);
        if (before != std::string::npos)
          push_candidate(node_prev[before]);
      }
    }
    std::string judge;
    std::string judge_origin;
    for (size_t i = 0; i < n; i++) {
      if (!node_alive[i] ||
          node_prev[i] != std::string::npos)
        continue;
      for (size_t at = i; at != std::string::npos;
           at = node_next[at]) {
        judge.push_back(node_ch[at]);
        judge_origin.push_back(node_origin[at]);
      }
      break;
    }
    delete[] node_prev;
    delete[] node_next;
    delete[] stack;
    auto local_markers = [](const std::string& s) {
      return s.find("file:") != std::string::npos ||
             s.find("/home/") != std::string::npos ||
             s.find("/users/") != std::string::npos ||
             s.find("\\users\\") != std::string::npos ||
             s.find("/root/") != std::string::npos ||
             s.find("/private/") != std::string::npos ||
             s.find("~/") != std::string::npos ||
             s.find("~\\") != std::string::npos ||
             s.find("\\\\") != std::string::npos;
    };
    auto drive_at = [](const std::string& s, size_t i) {
      return i + 2 < s.size() &&
             std::isalpha(static_cast<unsigned char>(s[i])) &&
             s[i + 1] == ':' &&
             (s[i + 2] == '/' || s[i + 2] == '\\');
    };
    // drive-relative ويندوزي C:اسم — حرف ونقطتان
    // أيًا كان ما بعدهما (أو لا شيء).
    auto drive_rel_at = [](const std::string& s, size_t i) {
      return i + 1 < s.size() &&
             std::isalpha(static_cast<unsigned char>(s[i])) &&
             s[i + 1] == ':';
    };
    // مرشح أحادي بنقطتين (WSKRRRRRRRR-01):
    // حرفي أو غير حرفي (1 و_ و- و. و~ و=...)
    // كما يُحجب صريحًا بحجم مرشح 1، لا حرفيًا
    // فقط. الفواصل والنقطتان نفسها ليست مرشحًا
    // فمرشح فارغ (:8080) يبقى كما كان، ومتعدد
    // (ab:8080 و12:30) ومتعدد البايت يبقيان.
    auto single_colon_at = [](const std::string& s,
                              size_t i) {
      return i + 1 < s.size() && s[i] != '/' &&
             s[i] != '\\' && s[i] != '?' &&
             s[i] != '#' && s[i] != ':' &&
             s[i + 1] == ':';
    };
    // drive/مرشح أحادي عند حد فاصل داخل ذيل
    // بلا سلطة (foo/C:secret وfoo/_:8080) لا في
    // مسار ويب حرفي بسلطة (C:page) ولا بعد =
    // في استعلام بريء (query=C:page).
    auto boundary_drive = [&](const std::string& s) {
      for (size_t i = 1; i + 1 < s.size(); i++) {
        char prev = s[i - 1];
        if ((prev == '/' || prev == '\\' || prev == '?' ||
             prev == '#' || prev == '~') &&
            single_colon_at(s, i))
          return true;
      }
      return false;
    };
    auto judge_local = [&](const std::string& j,
                           const std::string& jo) {
      bool local = false;
      if (!j.empty() &&
          (j[0] == '/' || j[0] == '\\' || j[0] == '~'))
        local = true;
      size_t cpos = j.find(':');
      size_t sep = j.find_first_of("/\\");
      bool has_scheme = cpos != std::string::npos &&
                        (sep == std::string::npos ||
                         cpos < sep);
      std::string cand =
          has_scheme ? j.substr(0, cpos) : std::string();
      std::string tail =
          has_scheme ? j.substr(cpos + 1) : j;
      bool allow = cand == "http" || cand == "https" ||
                   cand == "chrome" || cand == "onyx" ||
                   cand == "about";
      // سلطة شرعية: // ثم مضيف، لا /// ولا UNC بـ\\.
      bool authority = tail.size() > 2 && tail[0] == '/' &&
                       tail[1] == '/' && tail[2] != '/' &&
                       tail[2] != '\\';
      bool tail_absolute =
          !tail.empty() &&
          (tail[0] == '~' ||
           ((tail[0] == '/' || tail[0] == '\\') &&
            !authority));
      // إعفاء view-source للتكرار فقط إن كان
      // المخطط الحرفي view-source فعلًا؛ صورة
      // مفكوكة cand=view-source بمخطط حرفي مختلف
      // (مشفر جزئيًا/مضاعف/تحكم) تُحجب كغير شرعي.
      if (cand == "view-source")
        return scheme != "view-source" || local;
      // ذيل خلف ?/# مفكوكة من ترميز يُحكم عليه:
      // drive/file دائمًا، وذيل محلي بلا سلطة
      // شرعية دائمًا، وبسلطة إن كانت علامة الذيل
      // المحلية نفسها مفكوكة من ترميز (slash أو
      // backslash أو ~ مشفرة قبل home/Users) لا
      // حرفية كمسار ويب. ذيل بريء يبقى.
      for (size_t i = 0; i < j.size(); i++) {
        if ((j[i] != '?' && j[i] != '#') ||
            jo[i] == '\1')
          continue;
        std::string rest = j.substr(i + 1);
        if (rest.empty()) continue;
        // خلف فاصل مفكوك الحكم كالصريح ولو
        // بسلطة شرعية: مرشح أحادي حرفي أو غير
        // حرفي فورًا أو عند حد فاصل داخل الذيل
        // يُحجب (WSKRRRRRRRR-01)، وذيل بريء
        // (query=1 وquery=C:page وab:8080
        // و/home/user حرفيًا بسلطة) يبقى.
        if (single_colon_at(rest, 0) ||
            boundary_drive(rest) ||
            rest.find("file:") != std::string::npos)
          local = true;
        else if (rest[0] == '/' || rest[0] == '\\' ||
                 rest[0] == '~') {
          if (!(allow && authority) ||
              (jo[i + 1] == '\0' && local_markers(rest)))
            local = true;
        } else if (!(allow && authority) &&
                   (local_markers(rest) ||
                    boundary_drive(rest)))
          local = true;
      }
      if (allow) {
        // الشرعي بصيغته فقط: ذيل file:/drive ولو
        // drive-relative (https:C:secret) أو مسار
        // مطلق بسلطة فارغة (https:///home) أو علامة
        // محلية في ذيل بلا سلطة (about:blank\Users\
        // وhttps:foo/home/) يُحجب، ومسار ويب شرعي
        // بسلطة ولو فيه /home/ يبقى.
        if (tail_absolute || drive_at(tail, 0) ||
            drive_rel_at(tail, 0) ||
            tail.find("file:") != std::string::npos ||
            (!authority &&
             (local_markers(tail) ||
              boundary_drive(tail))))
          local = true;
      } else if (has_scheme) {
        bool valid_scheme =
            !cand.empty() &&
            std::isalpha(
                static_cast<unsigned char>(cand[0]));
        for (char ch : cand) {
          unsigned char c =
              static_cast<unsigned char>(ch);
          if (!std::isalnum(c) && c != '+' && c != '-' &&
              c != '.')
            valid_scheme = false;
        }
        // host:port بلا مخطط (127.0.0.1:8080/path و
        // localhost:8080) صيغة شبكية لا مسار محلي،
        // بشرط مرشح متعدد الحروف: أحادي الحرف
        // (C:8080 وa:1 ومشفرهما) محرك/مخطط يُحجب
        // احتياطًا دائمًا قبل هذا الإعفاء
        // (WSKRRRRRRR-01)، فلا يعطّل حجب
        // cand.size() == 1 أدناه.
        bool host_port = false;
        if (cand.size() > 1 && !tail.empty() &&
            std::isdigit(
                static_cast<unsigned char>(tail[0]))) {
          size_t k = 0;
          while (k < tail.size() &&
                 std::isdigit(static_cast<unsigned char>(
                     tail[k])))
            k++;
          host_port = k == tail.size() || tail[k] == '/';
          for (char ch : cand) {
            unsigned char c =
                static_cast<unsigned char>(ch);
            if (!std::isalnum(c) && c != '.' && c != '-' &&
                c != '_')
              host_port = false;
          }
        }
        if (!host_port) {
          if (cand.size() == 1) local = true;  // محرك
          if (cand == "filesystem" || cand == "jar")
            local = true;  // غلافي أصل محلي/أرشيف
          if (tail_absolute || local_markers(tail) ||
              drive_at(tail, 0) || drive_rel_at(tail, 0) ||
              (!authority && boundary_drive(tail)))
            local = true;
          if (!valid_scheme &&
              tail.find_first_of("/\\:") !=
                  std::string::npos)
            local = true;
        }
      } else {
        if (local_markers(j) || boundary_drive(j))
          local = true;
      }
      return local;
    };
    if (judge_local(judge, judge_origin))
      return "local:(redacted " +
             std::to_string(url.size()) + " bytes)";
  }
  if (scheme == "view-source")
    return "view-source:(" +
           SafeUrlForLog(cleaned.substr(colon + 1)) + ")";
  std::string cut = StripQuery(cleaned);
  size_t auth_scheme = cut.find("://");
  if (auth_scheme != std::string::npos) {
    size_t auth = auth_scheme + 3;
    size_t slash = cut.find('/', auth);
    size_t at = slash == std::string::npos
                    ? cut.rfind('@')
                    : (slash > auth ? cut.rfind('@', slash - 1)
                                    : std::string::npos);
    if (at != std::string::npos && at >= auth)
      cut = cut.substr(0, auth) + "***" + cut.substr(at);
  }
  return cut;
}

// خيارات تشغيل للفحص واللقطات والقياس (لا واجهة مستخدم).
struct Options {
  int width = 1280;
  int height = 800;
  int tabs = 1;
  std::string url;             // عنوان التبويب النشط الابتدائي
  std::string state = "ntp";   // ntp|page|tabs|menu|shields|find
  int hold_seconds = 0;        // إغلاق تلقائي بعدها (قياس/لقطة)
  std::string session_file;    // حفظ/استعادة جلسة
  bool restore = false;
  bool private_window = false;
  std::string profile_dir;
  std::string lang;
};
static Options g_opt;
static int g_blocked_total = 0;
static int g_windows_open = 0;
static onyx::Profile g_profile;
static std::string g_profile_dir;
static void SaveProfileNow() {
  if (!g_profile_dir.empty()) onyx::SaveProfile(g_profile_dir, g_profile);
}
static std::string CustomFiltersText() {
  // كاش بمفتاح (mtime+حجم): لا قراءة قرص مع كل طلب (S23-08).
  static std::string cached;
  static std::string cached_key;
  std::string path = g_profile_dir + "/filters.txt";
  std::error_code ec;
  auto mtime = std::filesystem::last_write_time(path, ec);
  auto size = std::filesystem::file_size(path, ec);
  std::string key = ec ? "none"
                       : std::to_string(mtime.time_since_epoch().count()) +
                             ":" + std::to_string(size);
  if (key == cached_key) return cached;
  std::ifstream in(path);
  cached = in ? std::string((std::istreambuf_iterator<char>(in)),
                            std::istreambuf_iterator<char>())
              : "";
  cached_key = key;
  return cached;
}

static std::string UrlEncode(const std::string& s) {
  static const char* hex = "0123456789ABCDEF";
  std::string out;
  for (unsigned char c : s) {
    if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') ||
        (c >= '0' && c <= '9') || c == '-' || c == '_' || c == '.' ||
        c == '~') {
      out += static_cast<char>(c);
    } else {
      out += '%';
      out += hex[c >> 4];
      out += hex[c & 15];
    }
  }
  return out;
}

// مرحلتا 4 و5: صفحات/أفعال من Rust، وcallbacks تنزيل حية.
static bool IsStage45Page(const std::string& page) {
  return page == "downloads" || page == "bookmarks" || page == "history" ||
         page == "passwords" || page == "permissions" ||
         page == "clear-data" || page == "extensions" || page == "wallet";
}
static std::string Stage45PageHtml(const std::string& page,
                                   const std::string& query) {
  static thread_local std::vector<char> buf(1 << 20);
  int n = onyx_stage45_page(page.c_str(), g_profile_dir.c_str(),
                            query.c_str(), buf.data(),
                            static_cast<int>(buf.size()));
  return n > 0 ? std::string(buf.data(), n) : std::string("<p>error</p>");
}
static std::string Stage45Action(const std::string& page,
                                 const std::string& query) {
  static thread_local char buf[4096];
  int n = onyx_stage45_action(page.c_str(), g_profile_dir.c_str(),
                              query.c_str(), buf, sizeof(buf));
  std::string log = n > 0 ? std::string(buf, n) : "ACTION_FAILED";
  Log("STAGE45", log);  // سجل Rust بلا أسرار أبدًا
  return log;
}
static std::map<uint32_t, CefRefPtr<CefDownloadItemCallback>>
    g_download_callbacks;
// مسح كوكيز/كاش فعلي من CEF (يُستدعى من كل مسارات الفعل).
static void ClearHostData(const std::map<std::string, std::string>& params) {
  if (params.count("cookies")) {
    if (auto mgr = CefCookieManager::GetGlobalManager(nullptr))
      mgr->DeleteCookies("", "", nullptr);
    Log("CLEAR_COOKIES", "global");
  }
  if (params.count("cache")) {
    if (auto ctx = CefRequestContext::GetGlobalContext())
      ctx->ClearHttpCache(nullptr);
    Log("CLEAR_CACHE", "global");
  }
}

static std::string DataUrl(const std::string& html) {
  return "data:text/html;charset=utf-8," + UrlEncode(html);
}
static std::string HtmlEscape(const std::string& s) {
  std::string out;
  for (char c : s) {
    switch (c) {
      case '&': out += "&amp;"; break;
      case '<': out += "&lt;"; break;
      case '>': out += "&gt;"; break;
      case '"': out += "&quot;"; break;
      default: out += c;
    }
  }
  return out;
}

// تفسير العنوان من omnibox.rs المختبر عبر FFI (R-01/R-05).
static std::string ResolveInput(const std::string& raw) {
  // WSJR-06: بفر ديناميكي وحد صريح 2MiB؛ فوقه
  // رفض معلن بحجم فقط وabout:blank، لا اقتطاع
  // صامت لتبويب جديد ولا تسجيل محتوى.
  constexpr size_t kMaxTypedInputBytes = 2 * 1024 * 1024;
  if (raw.size() > kMaxTypedInputBytes) {
    Log("RESOLVE_INPUT_TOO_LARGE",
        "bytes=" + std::to_string(raw.size()));
    return "about:blank";
  }
  std::vector<char> buf(raw.size() * 3 + 8192);
  int n = onyx_resolve_input(raw.c_str(), g_profile.search_engine.c_str(),
                             buf.data(), static_cast<int>(buf.size()));
  if (n > 0) return std::string(buf.data(), n);
  Log("RESOLVE_INPUT_FAILED", "code=" + std::to_string(n));
  return "about:blank";
}

static const char* kPageCss =
    "body{background:#0a0a0a;color:#fff;font-family:sans-serif;margin:0}"
    "a{color:#fff}h1{font-size:28px}.muted{color:#a8a8a8}";


static std::string L(const char* ar, const char* en) {
  return g_profile.Ar() ? ar : en;
}
static std::string StartPageHtml(int blocked) {
  bool ar = g_profile.Ar();
  int bg = ((g_profile.background_index % 4) + 4) % 4;
  bool light = bg == 3;
  std::string fg = light ? "#000" : "#fff";
  std::string card = light ? "rgba(255,255,255,.75)" : "rgba(26,26,26,.85)";
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
                  " dir=" + (ar ? "rtl" : "ltr") +
                  "><head><meta charset=utf-8><title>New Tab</title><style>";
  h += "body{margin:0;font-family:sans-serif;color:" + fg +
       ";background:" + onyx::kBackgrounds[bg] + ";min-height:100vh}"
       "a{color:inherit}.wrap{max-width:820px;margin:64px auto;text-align:center;padding:0 20px}"
       ".logo{font-size:52px;font-weight:800;letter-spacing:2px}"
       ".logo span{background:" + fg + ";color:" + (light ? "#fff" : "#000") + ";padding:0 12px}"
       ".clock{font-size:44px;font-weight:300;margin-top:18px}"
       ".greet{opacity:.75;margin:4px 0 0}"
       "form{margin:30px 0}input{width:78%;height:46px;border-radius:23px;border:1px solid #555;"
       "background:" + card + ";color:" + fg + ";padding:0 22px;font-size:16px;outline:none}"
       ".grid{display:flex;gap:12px;justify-content:center;flex-wrap:wrap}"
       ".card{width:104px;height:88px;background:" + card +
       ";border:1px solid #555;border-radius:14px;display:flex;flex-direction:column;"
       "align-items:center;justify-content:center;text-decoration:none;font-size:14px;position:relative}"
       ".card b{font-size:26px}.card .rm{position:absolute;top:2px;inset-inline-end:8px;opacity:.6;font-size:12px}"
       ".widget{margin:38px auto 0;max-width:560px;background:" + card +
       ";border:1px solid #555;border-radius:14px;padding:16px;display:flex;justify-content:space-around}"
       ".widget .v{font-size:28px;font-weight:700}.widget .t{opacity:.75;font-size:13px}"
       ".tools{margin-top:26px;font-size:13px;opacity:.85}.tools a{margin:0 8px}"
       "</style></head><body><div class=wrap>"
       "<div class=logo>ONYX <span>RUST</span></div>";
  if (g_profile.show_clock)
    h += "<div class=clock id=clock></div><p class=greet id=greet></p>"
         "<script>function tick(){var d=new Date();"
         "document.getElementById('clock').textContent=d.toLocaleTimeString([],{hour:'2-digit',minute:'2-digit'});"
         "var hr=d.getHours();document.getElementById('greet').textContent="
         "hr<12?'" + L("صباح الخير", "Good morning") + "':hr<18?'" +
         L("نهارك سعيد", "Good afternoon") + "':'" +
         L("مساء الخير", "Good evening") + "';}tick();setInterval(tick,30000);</script>";
  h += "<form action=\"" + g_profile.SearchAction() +
       "\" method=get><input name=q placeholder=\"" +
       L("ابحث أو اكتب عنوانًا", "Search or type a URL") +
       "\" autofocus></form><div class=grid>";
  for (auto& sc : g_profile.shortcuts) {
    h += "<a class=card href=\"" + HtmlEscape(sc.second) + "\"><b>" +
         HtmlEscape(sc.first.substr(0, 1)) + "</b>" + HtmlEscape(sc.first) +
         "</a>";
  }
  h += "</div>";
  if (g_profile.show_stats) {
    long long total = g_profile.ads_blocked;
    long long secs = total * 50 / 1000;
    h += "<div class=widget><div><div class=v>" + std::to_string(total) +
         "</div><div class=t>" + L("إعلان/متعقّب محجوب", "Ads & trackers blocked") +
         "</div></div><div><div class=v>" + std::to_string(blocked) +
         "</div><div class=t>" + L("في هذه الجلسة", "This session") +
         "</div></div><div><div class=v>" + std::to_string(secs) + "s</div>"
         "<div class=t>" + L("وقت محفوظ تقديري", "Est. time saved") +
         "</div></div></div>";
  }
  h += "<div class=tools>"
       "<a href=\"onyx://newtab?action=bg-next\">" + L("خلفية تالية", "Next background") + "</a>"
       "<a href=\"onyx://newtab?action=toggle-stats\">" + L("إحصاء الحجب", "Shields stats") + "</a>"
       "<a href=\"onyx://settings\">" + L("تخصيص وإعدادات", "Customize & settings") + "</a>"
       "</div></div></body></html>";
  return h;
}

static std::string ToggleLink(const std::string& key, bool on) {
  return "<a class=toggle href=\"onyx://settings?set=" + key + ":" +
         (on ? "false" : "true") + "\">" + (on ? "● " : "○ ") +
         L(on ? "مفعّل" : "موقوف", on ? "On" : "Off") + "</a>";
}
static std::string ChoiceLinks(const std::string& key,
                               const std::vector<std::pair<std::string, std::string>>& opts,
                               const std::string& current) {
  std::string h;
  for (auto& o : opts)
    h += "<a class=\"choice" + std::string(o.first == current ? " sel" : "") +
         "\" href=\"onyx://settings?set=" + key + ":" + o.first + "\">" +
         o.second + "</a> ";
  return h;
}
static std::string SettingsHtml() {
  bool ar = g_profile.Ar();
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
      " dir=" + (ar ? "rtl" : "ltr") +
      "><head><meta charset=utf-8><title>Settings</title><style>"
      "body{background:#0a0a0a;color:#fff;font-family:sans-serif;margin:0}"
      "a{color:#fff}.layout{display:flex;max-width:980px;margin:0 auto}"
      "nav{width:220px;padding:36px 18px;position:sticky;top:0;height:100vh}"
      "nav a{display:block;padding:10px 12px;border-radius:8px;text-decoration:none;opacity:.85}"
      "nav a:hover{background:#1a1a1a;opacity:1}main{flex:1;padding:36px 24px}"
      "h1{font-size:28px}h2{font-size:19px;margin-top:34px}"
      ".row{display:flex;justify-content:space-between;align-items:center;gap:16px;"
      "padding:14px 0;border-bottom:1px solid #262626}"
      ".muted{color:#a8a8a8;font-size:13px}.toggle,.choice{text-decoration:none;"
      "border:1px solid #404040;border-radius:16px;padding:5px 14px;white-space:nowrap}"
      ".choice.sel{background:#fff;color:#000}"
      "#q{width:100%;height:40px;border-radius:20px;border:1px solid #404040;"
      "background:#1a1a1a;color:#fff;padding:0 18px;font-size:15px;outline:none}"
      "</style></head><body><div class=layout><nav>"
      "<div style='font-weight:800;font-size:20px;padding:0 12px 18px'>ONYX RUST</div>";
  struct Sec { const char* id; const char* ar; const char* en; };
  static const Sec kSecs[] = {
      {"appearance", "المظهر", "Appearance"}, {"search", "محرك البحث", "Search"},
      {"shields", "الحماية Shields", "Shields"}, {"privacy", "الخصوصية", "Privacy"},
      {"startup", "بدء التشغيل", "On startup"}, {"downloads", "التنزيلات", "Downloads"},
      {"languages", "اللغات", "Languages"}};
  for (auto& sec : kSecs)
    h += "<a href=\"#sec-" + std::string(sec.id) + "\">" + L(sec.ar, sec.en) + "</a>";
  h += "</nav><main><h1>" + L("الإعدادات", "Settings") + "</h1>"
       "<input id=q placeholder=\"" + L("ابحث في الإعدادات", "Search settings") + "\">"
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
  row(L("الهوية", "Theme"), L("أسود وأبيض ONYX RUST", "ONYX RUST black and white"), "●");
  row(L("شريط الإشارات على صفحة البداية", "Bookmarks bar on New Tab"), "",
      ToggleLink("bookmarks_bar", g_profile.bookmarks_bar));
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
                  {{"brave", "Brave"}, {"duckduckgo", "DuckDuckGo"},
                   {"google", "Google"}, {"bing", "Bing"}},
                  g_profile.search_engine));
  h += "<h2 id=sec-shields>" + L("الحماية Shields", "Shields") + "</h2>";
  row(L("Shields مفعّلة افتراضيًا", "Shields on by default"),
      L("حجب إعلانات ومتعقبات؛ لكل موقع من زر Shields", "Ads & trackers; per-site from the Shields button"),
      ToggleLink("shields_enabled_default", g_profile.shields_default));
  row(L("إجمالي المحجوب", "Total blocked"), "",
      std::to_string(g_profile.ads_blocked));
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
      L("مرحلة 4 — لم يُبنَ بعد", "Stage 4 — not built yet"), "—");
  h += "<h2 id=sec-languages>" + L("اللغات", "Languages") + "</h2>";
  row(L("لغة الواجهة", "Interface language"),
      L("العربية باتجاه RTL", "Arabic is RTL"),
      ChoiceLinks("language", {{"ar", "العربية"}, {"en", "English"}}, g_profile.lang));
  h += "</main></div></body></html>";
  return h;
}

static std::string InternalPageHtml(const std::string& page,
                                    const std::vector<std::string>& history,
                                    bool bookmarks_bar) {
  if (page == "Settings") return SettingsHtml();
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
                  " dir=" + (g_profile.Ar() ? "rtl" : "ltr") +
                  "><head><meta charset=utf-8><title>" + page +
                  "</title><style>" + kPageCss +
                  ".wrap{max-width:760px;margin:48px auto;padding:0 24px}"
                  ".row{padding:12px 0;border-bottom:1px solid #262626}"
                  "</style></head><body><div class=wrap>";
  if (page == "History") {
    h += "<h1>" + L("السجل", "History") + "</h1>";
    if (history.empty()) h += "<p class=muted>" + L("لا سجل بعد.", "No history yet.") + "</p>";
    for (const auto& u : history)
      h += "<div class=row><a href=\"" + HtmlEscape(u) + "\">" + HtmlEscape(u) + "</a></div>";
  } else if (page == "Bookmarks") {
    h += "<h1>" + L("الإشارات", "Bookmarks") + "</h1>";
    for (auto& sc : g_profile.shortcuts)
      h += "<div class=row><a href=\"" + HtmlEscape(sc.second) + "\">" +
           HtmlEscape(sc.first) + "</a></div>";
  } else if (page == "Downloads") {
    h += "<h1>" + L("التنزيلات", "Downloads") + "</h1>";
    std::ifstream in(g_profile_dir + "/downloads.txt");
    std::string line;
    bool any = false;
    while (std::getline(in, line)) {
      any = true;
      h += "<div class=row>" + HtmlEscape(line) + "</div>";
    }
    if (!any)
      h += "<p class=muted>" + L("لا تنزيلات بعد.", "No downloads yet.") + "</p>";
  }
  (void)bookmarks_bar;
  h += "</div></body></html>";
  return h;
}

// لوحة بحجم مفضل ثابت (شريط تبويبات/أدوات/إشارات).
class SizedPanelDelegate : public CefPanelDelegate {
 public:
  SizedPanelDelegate(int w, int h) : w_(w), h_(h) {}
  CefSize GetPreferredSize(CefRefPtr<CefView>) override {
    return CefSize(w_, h_);
  }
  CefSize GetMinimumSize(CefRefPtr<CefView>) override {
    return CefSize(0, h_);
  }

 private:
  int w_, h_;
  IMPLEMENT_REFCOUNTING(SizedPanelDelegate);
};


// نافذة Shields المنبثقة: Overlay في CEF Views خلفيته شفافة فوق
// الصفحة (أظهرته اللقطة)، فنافذة صغيرة معتمة أقرب للوحة Brave.

class ShieldsPopup : public CefWindowDelegate, public CefButtonDelegate {
 public:
  ShieldsPopup(std::string site, int blocked, onyx::SiteShields site_settings,
               std::function<void(int)> on_action)
      : site_(std::move(site)), blocked_(blocked), settings_(site_settings),
        on_action_(std::move(on_action)) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return CefRect(g_opt.width - 360, 84, 340, 380);
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle("Shields");
    window->SetBackgroundColor(color::kSurface);
    window->SetThemeColor(CEF_ColorSysSurface, color::kSurface);
    CefBoxLayoutSettings settings;
    settings.horizontal = false;
    settings.inside_border_horizontal_spacing = 16;
    settings.inside_border_vertical_spacing = 12;
    settings.between_child_spacing = 8;
    window->SetToBoxLayout(settings);
    auto add = [&](const std::string& text, cef_color_t fg, int id, bool enabled) {
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetID(id);
      btn->SetBackgroundColor(color::kSurface);
      btn->SetEnabledTextColors(fg);
      btn->SetEnabled(enabled);
      btn->SetHorizontalAlignment(CEF_HORIZONTAL_ALIGNMENT_LEFT);
      btn->SetMinimumSize(CefSize(308, 34));
      btn->SetMaximumSize(CefSize(308, 34));
      btn->SetFontList("sans-serif, 14px");
      window->AddChildView(btn);
    };
    bool ar = g_profile.Ar();
    auto t = [&](const char* a, const char* e) { return std::string(ar ? a : e); };
    add("Shields — " + site_.substr(0, 34), color::kWhite, 0, false);
    add(t("محجوب على هذا الموقع: ", "Blocked on this site: ") +
            std::to_string(blocked_),
        color::kWhite, 0, false);
    add(t("الحماية لهذا الموقع: ", "Shields for this site: ") +
            (settings_.enabled ? t("مفعّلة", "On") : t("موقوفة", "Off")),
        color::kWhite, 1, true);
    const char* ads[] = {"Aggressive", "Standard", "Allow"};
    add(t("الإعلانات/المتعقبات: ", "Ads/trackers: ") + ads[settings_.ads],
        color::kWhite, 2, true);
    const char* cookies[] = {"Cross-site blocked", "Blocked", "Allow"};
    add(t("الكوكيز: ", "Cookies: ") + cookies[settings_.cookies],
        color::kWhite, 3, true);
    const char* https[] = {"Strict", "Standard", "Disabled"};
    add(t("ترقية HTTPS: ", "HTTPS upgrade: ") + https[settings_.https],
        color::kWhite, 4, true);
    add(t("فلاتر تجميلية: ", "Cosmetic filters: ") +
            (settings_.cosmetic != 0 ? t("مفعّلة", "On") : t("موقوفة", "Off")),
        color::kWhite, 5, true);
    add(t("إعادة ضبط الموقع", "Reset site settings"), color::kMuted, 6, true);
    window->Show();
  }
  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    if (on_action_) on_action_(button->GetID());
  }
  void Close() { if (window_) window_->Close(); }

 private:
  std::string site_;
  int blocked_;
  onyx::SiteShields settings_;
  std::function<void(int)> on_action_;
  CefRefPtr<CefWindow> window_;
  IMPLEMENT_REFCOUNTING(ShieldsPopup);
};


// نافذة سؤال إذن موقع: سماح/حظر مع حفظ، أو رفض مرة.
class PermissionPopup : public CefWindowDelegate, public CefButtonDelegate {
 public:
  PermissionPopup(std::string origin, uint32_t bits,
                  CefRefPtr<CefPermissionPromptCallback> callback)
      : origin_(std::move(origin)), bits_(bits), callback_(callback) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return CefRect(g_opt.width / 2 - 220, 120, 440, 300);
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle("Permission");
    window->SetBackgroundColor(color::kSurface);
    CefBoxLayoutSettings settings;
    settings.horizontal = false;
    settings.inside_border_horizontal_spacing = 16;
    settings.inside_border_vertical_spacing = 12;
    settings.between_child_spacing = 8;
    window->SetToBoxLayout(settings);
    auto add = [&](const std::string& text, int id, bool enabled) {
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetID(id);
      btn->SetBackgroundColor(color::kSurface);
      btn->SetEnabledTextColors(color::kWhite);
      btn->SetEnabled(enabled);
      btn->SetMinimumSize(CefSize(408, 36));
      btn->SetMaximumSize(CefSize(408, 36));
      btn->SetFontList("sans-serif, 14px");
      window->AddChildView(btn);
    };
    bool ar = g_profile.Ar();
    add((ar ? "طلب إذن من: " : "Permission request from: ") + origin_, 0,
        false);
    add(ar ? "سماح وحفظ لهذا الموقع" : "Allow and remember", 1, true);
    add(ar ? "حظر وحفظ لهذا الموقع" : "Block and remember", 2, true);
    add(ar ? "رفض هذه المرة" : "Deny once", 3, true);
    window->Show();
    Log("PERMISSION_PROMPT_SHOWN", origin_);
  }
  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    int id = button->GetID();
    if (id == 0) return;
    if (id == 1 || id == 2) {
      const std::pair<uint32_t, const char*> kPerms[] = {
          {1u << 2, "camera"},       {1u << 4, "clipboard"},
          {1u << 8, "location"},     {1u << 12, "microphone"},
          {1u << 13, "midi"},        {1u << 15, "notifications"},
          {1u << 18, "protected_media"}};
      for (auto& [bit, key] : kPerms) {
        if (bits_ & bit) {
          Stage45Action("permissions",
                        "action=set&origin=" + UrlEncode(origin_) +
                            "&perm=" + key +
                            "&decision=" + (id == 1 ? "allow" : "block"));
        }
      }
    }
    if (callback_)
      callback_->Continue(id == 1 ? CEF_PERMISSION_RESULT_ACCEPT
                                  : CEF_PERMISSION_RESULT_DENY);
    Log("PERMISSION_PROMPT_ANSWER", std::to_string(id));
    if (window_) window_->Close();
  }
  void Close() { if (window_) window_->Close(); }

 private:
  std::string origin_;
  uint32_t bits_;
  CefRefPtr<CefPermissionPromptCallback> callback_;
  CefRefPtr<CefWindow> window_;
  IMPLEMENT_REFCOUNTING(PermissionPopup);
};

class ShellWindow;

// مرشح كوكيز CEF الحقيقي: تجريد ترويسة Cookie وحده لا يمنع
// مخزن الكوكيز من إرسالها (أثبته خادم الاختبار)، فالمنع هنا.
class ShieldsCookieFilter : public CefCookieAccessFilter {
 public:
  bool CanSendCookie(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                     CefRefPtr<CefRequest> request,
                     const CefCookie&) override {
    Log("COOKIE_BLOCKED_SEND", SafeUrlForLog(request->GetURL().ToString()));
    return false;
  }
  bool CanSaveCookie(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                     CefRefPtr<CefRequest> request, CefRefPtr<CefResponse>,
                     const CefCookie&) override {
    Log("COOKIE_BLOCKED_SAVE", SafeUrlForLog(request->GetURL().ToString()));
    return false;
  }
 private:
  IMPLEMENT_REFCOUNTING(ShieldsCookieFilter);
};

// عميل محرك واحد لكل نافذة: اعتراض وحجب، عناوين، اختصارات صفحة.
class ShellClient : public CefClient,
                    public CefLifeSpanHandler,
                    public CefLoadHandler,
                    public CefDisplayHandler,
                    public CefRequestHandler,
                    public CefResourceRequestHandler,
                    public CefKeyboardHandler,
                    public CefPermissionHandler,
                    public CefDownloadHandler {
 public:
  explicit ShellClient(ShellWindow* shell) : shell_(shell) {}
  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefDisplayHandler> GetDisplayHandler() override { return this; }
  CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }
  CefRefPtr<CefKeyboardHandler> GetKeyboardHandler() override { return this; }
  CefRefPtr<CefDownloadHandler> GetDownloadHandler() override { return this; }
  CefRefPtr<CefPermissionHandler> GetPermissionHandler() override {
    return this;
  }
  bool OnShowPermissionPrompt(
      CefRefPtr<CefBrowser>, uint64_t, const CefString& requesting_origin,
      uint32_t requested_permissions,
      CefRefPtr<CefPermissionPromptCallback> callback) override;
  bool OnRequestMediaAccessPermission(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      const CefString& requesting_origin, uint32_t requested_permissions,
      CefRefPtr<CefMediaAccessCallback> callback) override {
    uint32_t bits = 0;
    if (requested_permissions & CEF_MEDIA_PERMISSION_DEVICE_VIDEO_CAPTURE)
      bits |= (1u << 2);   // camera
    if (requested_permissions & CEF_MEDIA_PERMISSION_DEVICE_AUDIO_CAPTURE)
      bits |= (1u << 12);  // microphone
    int decision = onyx_permission_decide(g_profile_dir.c_str(),
                                          requesting_origin.ToString().c_str(),
                                          static_cast<int>(bits));
    Log("MEDIA_PERMISSION_REQUEST",
        requesting_origin.ToString() +
            " decision=" + std::to_string(decision));
    if (decision == 1) {
      callback->Continue(requested_permissions);
    } else {
      // اسأل/حظر: رفض الآن وحفظ القرار من صفحة الأذونات أو
      // prompt الأذونات العامة؛ لا سماح صامت.
      callback->Cancel();
    }
    return true;
  }
  bool OnBeforePopup(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, int,
                     const CefString& target_url, const CefString&,
                     WindowOpenDisposition, bool, const CefPopupFeatures&,
                     CefWindowInfo&, CefRefPtr<CefClient>&,
                     CefBrowserSettings&, CefRefPtr<CefDictionaryValue>&,
                     bool*) override {
    std::string url = target_url.ToString();
    if (url.rfind("onyx://", 0) == 0) {
      Log("INTERNAL_POPUP_BLOCKED", SafeUrlForLog(url));
      return true;  // S23-01
    }
    return false;
  }
  bool OnBeforeDownload(CefRefPtr<CefBrowser>,
                        CefRefPtr<CefDownloadItem> item,
                        const CefString& suggested_name,
                        CefRefPtr<CefBeforeDownloadCallback> callback) override {
    std::string dir = g_profile_dir + "/downloads";
    std::error_code ec;
    std::filesystem::create_directories(dir, ec);
    std::string name = suggested_name.ToString();
    size_t slash = name.find_last_of("/\\");
    if (slash != std::string::npos) name = name.substr(slash + 1);
    if (name.empty() || name == "." || name == "..") name = "download";
    // اسم فريد: لا كتابة فوق موجود بصمت (S23-11)
    std::string path = dir + "/" + name;
    if (std::filesystem::exists(path)) {
      size_t dot = name.rfind('.');
      std::string stem = dot == std::string::npos ? name : name.substr(0, dot);
      std::string ext = dot == std::string::npos ? "" : name.substr(dot);
      for (int i = 1; i < 10000; ++i) {
        std::string cand =
            dir + "/" + stem + " (" + std::to_string(i) + ")" + ext;
        if (!std::filesystem::exists(cand)) {
          path = cand;
          name = stem + " (" + std::to_string(i) + ")" + ext;
          break;
        }
      }
    }
    Log("DOWNLOAD_START",  // WSKR-05: لا مسار/اسم
        "id=" + std::to_string(item->GetId()) + " " +
            SafeUrlForLog(item->GetURL().ToString()) +
            " bytes=" + std::to_string(item->GetTotalBytes()));
    callback->Continue(path, false);
    return true;
  }
  void OnDownloadUpdated(CefRefPtr<CefBrowser>,
                         CefRefPtr<CefDownloadItem> item,
                         CefRefPtr<CefDownloadItemCallback> callback) override {
    if (callback) g_download_callbacks[item->GetId()] = callback;
    Log("DOWNLOAD_PROGRESS",
        std::to_string(item->GetReceivedBytes()) + "/" +
            std::to_string(item->GetTotalBytes()) +
            (item->IsPaused() ? " paused" : ""));
    if (item->IsComplete() || item->IsCanceled()) {
      std::string state = item->IsComplete() ? "complete" : "canceled";
      Log("DOWNLOAD_DONE",  // WSKR-05: لا مسار كامل
          state + " id=" + std::to_string(item->GetId()) +
              " bytes=" +
              std::to_string(item->GetReceivedBytes()));
      std::ofstream out(g_profile_dir + "/downloads.txt", std::ios::app);
      std::string full = item->GetFullPath().ToString();
      size_t slash = full.find_last_of("/\\");
      std::string base =
          slash == std::string::npos ? full : full.substr(slash + 1);
      if (base.empty()) base = item->GetSuggestedFileName().ToString();
      out << item->GetURL().ToString() << "\t" << base << "\t"
          << item->GetReceivedBytes() << "\t" << item->GetTotalBytes()
          << "\t" << state << "\n";
    }
  }
  CefRefPtr<CefResourceRequestHandler> GetResourceRequestHandler(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest>,
      bool, bool, const CefString&, bool&) override {
    return this;
  }
  CefRefPtr<CefCookieAccessFilter> GetCookieAccessFilter(
      CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
      CefRefPtr<CefRequest> request) override {
    std::string url = request->GetURL().ToString();
    if (url.rfind("http", 0) != 0) return nullptr;
    std::string fp = browser && browser->GetMainFrame()
                         ? browser->GetMainFrame()->GetURL().ToString()
                         : (frame ? frame->GetURL().ToString() : url);
    if (fp.empty() || fp.rfind("data:", 0) == 0) fp = url;
    onyx::SiteShields site = g_profile.ForHost(onyx::HostOf(fp));
    if (site.enabled &&
        onyx_strip_cookie(url.c_str(), fp.c_str(), site.cookies) == 1)
      return new ShieldsCookieFilter();
    return nullptr;
  }
  CefResourceRequestHandler::ReturnValue OnBeforeResourceLoad(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request, CefRefPtr<CefCallback>) override;
  bool OnBeforeBrowse(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                      CefRefPtr<CefRequest> request, bool, bool) override;
  void OnAfterCreated(CefRefPtr<CefBrowser> browser) override;
  void OnBeforeClose(CefRefPtr<CefBrowser> browser) override;
  void OnLoadEnd(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                 int status) override;
  void OnLoadError(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                   ErrorCode, const CefString&,
                   const CefString& failed_url) override;
  void OnAddressChange(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                       const CefString& url) override;
  void OnTitleChange(CefRefPtr<CefBrowser> browser,
                     const CefString& title) override;
  bool OnPreKeyEvent(CefRefPtr<CefBrowser>, const CefKeyEvent& event,
                     CefEventHandle, bool* is_keyboard_shortcut) override;

 private:
  ShellWindow* shell_;
  IMPLEMENT_REFCOUNTING(ShellClient);
};

struct Tab {
  CefRefPtr<CefBrowserView> view;
  CefRefPtr<CefLabelButton> button;
  CefRefPtr<CefLabelButton> close_button;
  std::string url = "onyx://newtab";
  std::string title = "New Tab";
  int browser_id = 0;
  double zoom = 0.0;
};

enum ButtonId {
  kBtnBack = 1, kBtnForward, kBtnReload, kBtnHome, kBtnShields, kBtnNewTab,
  kBtnMin, kBtnMax, kBtnCloseWin, kBtnTabBase = 100, kBtnTabCloseBase = 1000,
};
enum MenuId {
  kMenuNewTab = 1, kMenuPrivate, kMenuBookmarks, kMenuHistory,
  kMenuDownloads, kMenuSettings, kMenuFind, kMenuExit,
  kMenuPasswords = 20, kMenuPermissions, kMenuClearData, kMenuExtensions, kMenuWallet,
};
enum AcceleratorId {
  kAccelNewTab = 1, kAccelCloseTab, kAccelOmnibox, kAccelReload,
  kAccelFind, kAccelZoomIn, kAccelZoomOut, kAccelZoomReset, kAccelReopen,
};

class ShellWindow : public CefWindowDelegate,
                    public CefTextfieldDelegate,
                    public CefMenuButtonDelegate,
                    public CefMenuModelDelegate,
                    public CefBrowserViewDelegate {
 public:
  ShellWindow(bool private_window, std::vector<std::string> initial_urls)
      : private_window_(private_window),
        initial_urls_(std::move(initial_urls)) {
    client_ = new ShellClient(this);
    if (private_window_) {
      CefRequestContextSettings settings;
      // بلا cache_path: سياق في الذاكرة (نافذة خاصة أساسية).
      request_context_ = CefRequestContext::CreateContext(settings, nullptr);
    }
  }

  void Create() {
    CefWindow::CreateTopLevelWindow(this);
  }

  // CefWindowDelegate
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return CefRect(0, 0, g_opt.width, g_opt.height);
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override;
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override;
  bool OnAccelerator(CefRefPtr<CefWindow>, int command_id) override {
    return HandleAccelerator(command_id);
  }

  // CefBrowserViewDelegate
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }

  // CefButtonDelegate / CefMenuButtonDelegate / CefMenuModelDelegate
  void OnButtonPressed(CefRefPtr<CefButton> button) override;
  void OnMenuButtonPressed(
      CefRefPtr<CefMenuButton> button, const CefPoint& point,
      CefRefPtr<CefMenuButtonPressedLock> lock) override;
  void ExecuteCommand(CefRefPtr<CefMenuModel>, int command_id,
                      cef_event_flags_t) override;

  // CefTextfieldDelegate
  bool OnKeyEvent(CefRefPtr<CefTextfield> field, const CefKeyEvent& event) override;

  // أفعال يستدعيها العميل
  void BrowserCreated(int browser_id);
  void BrowserClosed(int browser_id);
  void LoadEnded(int browser_id, const std::string& url, int status);
  void AddressChanged(int browser_id, const std::string& url);
  void TitleChanged(int browser_id, const std::string& title);
  bool HandleInternalUrl(int browser_id, const std::string& url);
  // S23-01: تنقّل onyx:// مسموح فقط إن كان التبويب الحالي
  // صفحة داخلية أصلًا (أو فعل مستخدم عبر LoadIntoTab الذي
  // يضبط tab.url قبل التحميل). صفحة ويب تعيد التوجيه أو
  // تنقّل لأمر داخلي تُحظر ولا يتغير شيء.
  bool InternalNavigationAllowed(int browser_id) {
    int i = TabIndexForBrowser(browser_id);
    if (i < 0) return false;
    const std::string& cur = tabs_[i].url;
    return cur.rfind("onyx://", 0) == 0 || cur.empty() ||
           cur == "about:blank";
  }
  bool IsPrivate() const { return private_window_; }
  void NoteHttpsUpgradePending(int browser_id, const std::string& http_url,
                               int mode) {
    https_pending_[browser_id] = {http_url, mode};
  }
  // S23-05: قياسي يرجع http عند فشل الترقية؛ صارم لا.
  // يعيد رابط الرجوع أو فارغًا. العدّاد عند النجاح فقط.
  std::string HttpsFallbackFor(int browser_id, bool failed) {
    auto it = https_pending_.find(browser_id);
    if (it == https_pending_.end()) return "";
    std::string http_url = it->second.first;
    int mode = it->second.second;
    https_pending_.erase(it);
    if (!failed) {
      NoteHttpsUpgrade();
      return "";
    }
    return mode == 1 ? http_url : "";
  }
  bool HandleShortcutKey(int vk, bool ctrl, bool shift);
  void NoteBlocked(bool third_party, const std::string& site_host,
                   const std::string& url) {
    long long site_count = onyx_note_blocked(site_host.c_str(), url.c_str());
    if (site_count < 0) {
      Log("BLOCKED_DUP_IGNORED", SafeUrlForLog(url));
      return;  // عدّ مسبق مكرر (R-04)
    }
    blocked_here_ = static_cast<int>(site_count);
    ++g_blocked_total;
    ++g_profile.ads_blocked;
    if (third_party) ++g_profile.trackers_blocked;
    SaveProfileNow();
    RefreshChrome();
  }
  void NoteHttpsUpgrade() {
    ++g_profile.https_upgrades;
    SaveProfileNow();
  }
  void HandleShieldsAction(int action);
  int BlockedHere() const { return blocked_here_; }

  void OpenTab(const std::string& url, bool activate = true);
  void CloseTab(size_t index);
  void ActivateTab(size_t index);
  void NavigateActive(const std::string& input);
  void ShowShieldsPanel();
  void ShowPermissionPrompt(
      const std::string& origin, uint32_t bits,
      CefRefPtr<CefPermissionPromptCallback> callback);
  void ShowFindBar();
  void ApplyStateForScreenshot();
  void SaveSession();
  void LoadHistory() {
    if (private_window_) return;  // لا سجل العادية في الخاصة
    std::ifstream in(g_profile_dir + "/history.txt");
    std::string line;
    while (std::getline(in, line))
      if (!line.empty()) history_.push_back(line);
  }
  void SaveHistory() {
    if (private_window_) return;
    std::ofstream out(g_profile_dir + "/history.txt", std::ios::trunc);
    for (auto& u : history_) out << u << "\n";
  }
  void AddBookmarkForActive() {
    Tab* tab = ActiveTab();
    if (!tab || tab->url.rfind("http", 0) != 0) return;
    for (auto& sc : g_profile.shortcuts)
      if (sc.second == tab->url) return;
    g_profile.shortcuts.push_back({tab->title, tab->url});
    SaveProfileNow();
    Stage45Action("bookmarks",
                  "action=add&title=" + UrlEncode(tab->title) +
                      "&url=" + UrlEncode(tab->url) + "&folder=");
    Log("BOOKMARK_ADDED", SafeUrlForLog(tab->url));
  }
  Tab* ActiveTab() {
    return tabs_.empty() ? nullptr : &tabs_[active_];
  }
  CefRefPtr<CefBrowser> ActiveBrowser() {
    Tab* t = ActiveTab();
    return (t && t->view) ? t->view->GetBrowser() : nullptr;
  }
  int TabIndexForBrowser(int browser_id) {
    for (size_t i = 0; i < tabs_.size(); ++i)
      if (tabs_[i].browser_id == browser_id) return static_cast<int>(i);
    return -1;
  }

 private:
  CefRefPtr<CefLabelButton> MakeButton(const std::string& text, int id,
                                       int width, cef_color_t bg,
                                       cef_color_t fg);
  void RebuildTabStrip();
  void RefreshChrome();
  void LoadIntoTab(Tab& tab, const std::string& url);
  std::string DisplayUrl(const Tab& tab);
  bool HandleAccelerator(int command_id);
  void CloseWindow();

  bool private_window_;
  std::vector<std::string> initial_urls_;
  CefRefPtr<ShellClient> client_;
  CefRefPtr<CefRequestContext> request_context_;
  CefRefPtr<CefWindow> window_;
  CefRefPtr<CefPanel> tab_strip_;
  CefRefPtr<CefPanel> toolbar_;
  CefRefPtr<CefPanel> bookmarks_bar_;
  CefRefPtr<CefPanel> content_;
  CefRefPtr<CefTextfield> omnibox_;
  CefRefPtr<CefLabelButton> back_btn_, forward_btn_, shields_btn_;
  CefRefPtr<CefMenuButton> menu_btn_;
  CefRefPtr<ShieldsPopup> shields_popup_;
  CefRefPtr<CefOverlayController> find_overlay_;
  CefRefPtr<CefTextfield> find_field_;
  std::vector<Tab> tabs_;
  std::map<int, std::pair<std::string, int>> https_pending_;
  std::vector<std::string> closed_urls_;
  std::vector<std::string> history_;
  size_t active_ = 0;
  bool bookmarks_bar_on_ = true;  // يُزامَن من البروفايل
  int blocked_here_ = 0;
  bool state_applied_ = false;

  IMPLEMENT_REFCOUNTING(ShellWindow);
};

CefRefPtr<CefLabelButton> ShellWindow::MakeButton(const std::string& text,
                                                  int id, int width,
                                                  cef_color_t bg,
                                                  cef_color_t fg) {
  auto btn = CefLabelButton::CreateLabelButton(this, text);
  btn->SetID(id);
  btn->SetBackgroundColor(bg);
  btn->SetEnabledTextColors(fg);
  btn->SetMinimumSize(CefSize(width, layout::kTabHeight));
  btn->SetMaximumSize(CefSize(width, layout::kTabHeight));
  btn->SetFontList("sans-serif, 13px");
  return btn;
}

void ShellWindow::OnWindowCreated(CefRefPtr<CefWindow> window) {
  window_ = window;
  ++g_windows_open;
  window->SetTitle(private_window_ ? "ONYX RUST — Private" : "ONYX RUST");
  window->SetBackgroundColor(color::kBg);
  // هوية أسود/أبيض عبر ألوان ثيم النافذة (SetBackgroundColor وحده
  // لا يغلب ثيم Views الفاتح الافتراضي، كما أظهرت أول لقطة).
  const struct { int id; cef_color_t c; } kTheme[] = {
      {CEF_ColorSysSurface, color::kBg},
      {CEF_ColorSysBase, color::kBg},
      {CEF_ColorSysHeader, color::kBlack},
      {CEF_ColorSysHeaderInactive, color::kBlack},
      {CEF_ColorFrameActive, color::kBlack},
      {CEF_ColorFrameInactive, color::kBlack},
      {CEF_ColorButtonBackground, color::kSurface},
      {CEF_ColorMenuBackground, color::kSurface},
      {CEF_ColorTabForeground, color::kMuted},
      {CEF_ColorTabForegroundSelected, color::kBlack},
      {CEF_ColorSysOnSurface, color::kWhite},
      {CEF_ColorSysOnHeaderPrimary, color::kWhite},
      {CEF_ColorBubbleBackground, color::kSurface},
      {CEF_ColorDialogBackground, color::kSurface},
  };
  for (const auto& t : kTheme) window->SetThemeColor(t.id, t.c);

  CefBoxLayoutSettings vertical;
  vertical.horizontal = false;
  auto root_layout = window->SetToBoxLayout(vertical);

  // شريط التبويبات (هو شريط العنوان أيضًا: نافذة بلا إطار كـBrave).
  tab_strip_ = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, layout::kTabStripHeight));
  tab_strip_->SetBackgroundColor(color::kBlack);
  CefBoxLayoutSettings strip_settings;
  strip_settings.horizontal = true;
  strip_settings.inside_border_horizontal_spacing = layout::kTabGap;
  strip_settings.inside_border_vertical_spacing = 4;
  strip_settings.between_child_spacing = layout::kTabGap;
  tab_strip_->SetToBoxLayout(strip_settings);
  window->AddChildView(tab_strip_);

  // شريط الأدوات: رجوع/تقدم/إعادة/بداية، عنوان، Shields، قائمة.
  toolbar_ = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, layout::kToolbarHeight));
  toolbar_->SetBackgroundColor(color::kBg);
  CefBoxLayoutSettings bar_settings;
  bar_settings.horizontal = true;
  bar_settings.inside_border_horizontal_spacing = 6;
  bar_settings.inside_border_vertical_spacing = 4;
  bar_settings.between_child_spacing = 2;
  auto bar_layout = toolbar_->SetToBoxLayout(bar_settings);

  back_btn_ = MakeButton("<", kBtnBack, layout::kToolbarButton, color::kBg,
                         color::kWhite);
  forward_btn_ = MakeButton(">", kBtnForward, layout::kToolbarButton,
                            color::kBg, color::kWhite);
  auto reload_btn = MakeButton("R", kBtnReload, layout::kToolbarButton,
                               color::kBg, color::kWhite);
  auto home_btn = MakeButton("Home", kBtnHome, 52, color::kBg, color::kWhite);
  toolbar_->AddChildView(back_btn_);
  toolbar_->AddChildView(forward_btn_);
  toolbar_->AddChildView(reload_btn);
  toolbar_->AddChildView(home_btn);

  omnibox_ = CefTextfield::CreateTextfield(this);
  omnibox_->SetPlaceholderText("Search or type a URL");
  omnibox_->SetBackgroundColor(color::kSurface);
  window->SetThemeColor(CEF_ColorTextfieldBackground, color::kSurface);
  window->SetThemeColor(CEF_ColorTextfieldForeground, color::kWhite);
  window->SetThemeColor(CEF_ColorTextfieldForegroundPlaceholder,
                        color::kMuted);
  window->SetThemeColor(CEF_ColorTextfieldSelectionBackground, color::kWhite);
  window->SetThemeColor(CEF_ColorTextfieldSelectionForeground, color::kBlack);
  omnibox_->SetFontList("sans-serif, 14px");
  toolbar_->AddChildView(omnibox_);
  bar_layout->SetFlexForView(omnibox_, 1);

  shields_btn_ = MakeButton("Shields", kBtnShields, 84, color::kBg,
                            color::kWhite);
  toolbar_->AddChildView(shields_btn_);
  menu_btn_ = CefMenuButton::CreateMenuButton(this, "Menu");
  menu_btn_->SetBackgroundColor(color::kBg);
  menu_btn_->SetEnabledTextColors(color::kWhite);
  menu_btn_->SetMinimumSize(CefSize(56, layout::kTabHeight));
  menu_btn_->SetMaximumSize(CefSize(56, layout::kTabHeight));
  menu_btn_->SetFontList("sans-serif, 13px");
  toolbar_->AddChildView(menu_btn_);
  window->AddChildView(toolbar_);

  // شريط الإشارات (يظهر على صفحة البداية افتراضيًا كمنطق النواة).
  bookmarks_bar_ = CefPanel::CreatePanel(
      new SizedPanelDelegate(0, layout::kBookmarksBarHeight));
  bookmarks_bar_->SetBackgroundColor(color::kBg);
  CefBoxLayoutSettings bm_settings;
  bm_settings.horizontal = true;
  bm_settings.inside_border_horizontal_spacing = 8;
  bm_settings.inside_border_vertical_spacing = 2;
  bm_settings.between_child_spacing = 4;
  bookmarks_bar_->SetToBoxLayout(bm_settings);
  struct Bm { const char* title; const char* url; };
  static const Bm kBms[] = {{"YouTube", "https://www.youtube.com"},
                            {"GitHub", "https://github.com"},
                            {"Wikipedia", "https://www.wikipedia.org"}};
  int bm_id = 5000;
  for (const auto& bm : kBms) {
    auto b = MakeButton(bm.title, bm_id++, 96, color::kBg, color::kMuted);
    b->SetMinimumSize(CefSize(96, 28));
    b->SetMaximumSize(CefSize(96, 28));
    bookmarks_bar_->AddChildView(b);
  }
  window->AddChildView(bookmarks_bar_);

  // منطقة الصفحة: عروض المتصفح مكدسة، النشط فقط ظاهر.
  content_ = CefPanel::CreatePanel(new SizedPanelDelegate(0, 0));
  content_->SetBackgroundColor(color::kBg);
  content_->SetToFillLayout();
  window->AddChildView(content_);
  root_layout->SetFlexForView(content_, 1);

  // اختصارات لوحة المفاتيح على مستوى النافذة.
  window->SetAccelerator(kAccelNewTab, 'T', false, true, false, true);
  window->SetAccelerator(kAccelCloseTab, 'W', false, true, false, true);
  window->SetAccelerator(kAccelOmnibox, 'L', false, true, false, true);
  window->SetAccelerator(kAccelReload, 'R', false, true, false, true);
  window->SetAccelerator(kAccelFind, 'F', false, true, false, true);
  window->SetAccelerator(kAccelReopen, 'T', true, true, false, true);

  LoadHistory();
  if (initial_urls_.empty()) initial_urls_.push_back("onyx://newtab");
  // النافذة تظهر بأول تبويب فورًا وبقية التبويبات بعدها، حتى لا
  // يحبس إنشاء متصفحات كثيرة أول رسم (قياس 10 تبويبات أظهر ذلك).
  OpenTab(initial_urls_[0], false);
  ActivateTab(0);
  window->Show();
  if (initial_urls_.size() > 1) {
    std::vector<std::string> rest(initial_urls_.begin() + 1,
                                  initial_urls_.end());
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, std::vector<std::string> urls) {
              for (const auto& url : urls) self->OpenTab(url, false);
              self->ActivateTab(0);
              Log("TABS_OPENED_DEFERRED",
                  std::to_string(urls.size()) + " extra tab(s)");
            },
            CefRefPtr<ShellWindow>(this), rest),
        50);
  }
  Log("WINDOW_SHOWN", "tabs=" + std::to_string(tabs_.size()) +
                          (private_window_ ? " private" : ""));
  if (g_opt.hold_seconds > 0) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self) { self->CloseWindow(); },
            CefRefPtr<ShellWindow>(this)),
        g_opt.hold_seconds * 1000);
  }
}

void ShellWindow::OnWindowDestroyed(CefRefPtr<CefWindow>) {
  --g_windows_open;
  Log("WINDOW_DESTROYED", "open=" + std::to_string(g_windows_open));
  if (g_windows_open <= 0) CefQuitMessageLoop();
}

void ShellWindow::CloseWindow() {
  SaveSession();
  for (auto& tab : tabs_) {
    if (tab.view && tab.view->GetBrowser())
      tab.view->GetBrowser()->GetHost()->CloseBrowser(true);
  }
  if (window_) window_->Close();
}

std::string ShellWindow::DisplayUrl(const Tab& tab) { return tab.url; }

void ShellWindow::LoadIntoTab(Tab& tab, const std::string& url) {
  tab.url = url;
  std::string load = url;
  if (url == "onyx://newtab") {
    tab.title = "New Tab";
    ++g_profile.ntp_views;
    g_profile.background_index =
        static_cast<int>(g_profile.ntp_views % 4);
    SaveProfileNow();
    load = DataUrl(StartPageHtml(g_blocked_total));
  } else if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(7, url.find('?') == std::string::npos ? std::string::npos : url.find('?') - 7);
    tab.title = page;
    if (IsStage45Page(page)) {
      std::string query;
      size_t q = url.find('?');
      if (q != std::string::npos) query = url.substr(q + 1);
      // فعل من شريط العنوان/رابط ابتدائي (فعل مستخدم) يُنفذ
      // هنا؛ روابط الصفحات الداخلية تمر OnBeforeBrowse أولًا
      // فلا ازدواج. روابط الويب محظورة أصلًا (S23-01).
      if (query.find("action=") != std::string::npos && !private_window_) {
        Stage45Action(page, query);
        if (page == "clear-data")
          ClearHostData(onyx::QueryParams(url));
      }
      if (private_window_ &&
          (page == "history" || page == "passwords" || page == "wallet"))
        query = "private=1";
      load = DataUrl(Stage45PageHtml(page, query));
    } else {
      load = DataUrl(InternalPageHtml("Settings", history_, bookmarks_bar_on_));
    }
  }
  if (tab.view && tab.view->GetBrowser()) {
    tab.view->GetBrowser()->GetMainFrame()->LoadURL(load);
  }
  RefreshChrome();
  SaveSession();
}

void ShellWindow::OpenTab(const std::string& url_in, bool activate) {
  std::string url = url_in;
  if (url.rfind("onyx://", 0) == 0 && url.find('?') != std::string::npos) {
    // أفعال داخلية في رابط ابتدائي تُطبق قبل العرض
    auto params = onyx::QueryParams(url);
    if (params.count("set")) {
      size_t colon = params["set"].find(':');
      std::string key = params["set"].substr(0, colon);
      std::string val = params["set"].substr(colon + 1);
      bool on = val == "true";
      if (key == "language") g_profile.lang = val;
      else if (key == "search_engine") g_profile.search_engine = val;
      else if (key == "bookmarks_bar") g_profile.bookmarks_bar = on;
      else if (key == "show_shields_stats") g_profile.show_stats = on;
      else if (key == "show_clock") g_profile.show_clock = on;
      else if (key == "shields_enabled_default") g_profile.shields_default = on;
      else if (key == "gpc_enabled") g_profile.gpc = on;
      else if (key == "startup") g_profile.startup = val;
      Log("SETTING_SET", key + "=" + val);
      SaveProfileNow();
    }
    if (params.count("action") && params["action"] == "bg-next") {
      g_profile.background_index = (g_profile.background_index + 1) % 4;
      SaveProfileNow();
    }
    {
      std::string pg = url.substr(7, url.find('?') - 7);
      if (IsStage45Page(pg) && params.count("action")) {
        Stage45Action(pg, url.substr(url.find('?') + 1));
        if (pg == "clear-data") ClearHostData(params);
      }
    }
    url = url.substr(0, url.find('?'));
  }
  Tab tab;
  tab.url = url;
  CefBrowserSettings settings;
  settings.background_color = color::kBg;
  std::string load = url;
  if (url == "onyx://newtab") {
    load = DataUrl(StartPageHtml(g_blocked_total));
  } else if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(7, url.find('?') == std::string::npos ? std::string::npos : url.find('?') - 7);
    tab.title = page;
    if (IsStage45Page(page)) {
      std::string query;
      if (private_window_ &&
          (page == "history" || page == "passwords" || page == "wallet"))
        query = "private=1";
      load = DataUrl(Stage45PageHtml(page, query));
    } else {
      load = DataUrl(InternalPageHtml("Settings", history_, bookmarks_bar_on_));
    }
  }
  tab.view = CefBrowserView::CreateBrowserView(client_, load, settings,
                                               nullptr, request_context_, this);
  tab.view->SetVisible(false);
  content_->AddChildView(tab.view);
  if (tab.view->GetBrowser())
    tab.browser_id = tab.view->GetBrowser()->GetIdentifier();
  tabs_.push_back(tab);
  size_t index = tabs_.size() - 1;
  Log("TAB_OPENED", SafeUrlForLog(url) + " count=" + std::to_string(tabs_.size()));
  if (activate) ActivateTab(index);
  RebuildTabStrip();
  RefreshChrome();
  SaveSession();
}

void ShellWindow::CloseTab(size_t index) {
  if (index >= tabs_.size()) return;
  closed_urls_.push_back(tabs_[index].url);
  Tab tab = tabs_[index];
  tabs_.erase(tabs_.begin() + static_cast<long>(index));
  if (index < active_ && active_ > 0) --active_;
  if (tab.view) {
    content_->RemoveChildView(tab.view);
    if (tab.view->GetBrowser())
      tab.view->GetBrowser()->GetHost()->CloseBrowser(true);
  }
  Log("TAB_CLOSED", "count=" + std::to_string(tabs_.size()));
  if (tabs_.empty()) {
    OpenTab("onyx://newtab", true);
    return;
  }
  if (active_ >= tabs_.size()) active_ = tabs_.size() - 1;
  ActivateTab(active_);
  RebuildTabStrip();
}

void ShellWindow::ActivateTab(size_t index) {
  if (index >= tabs_.size()) return;
  active_ = index;
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (tabs_[i].view) tabs_[i].view->SetVisible(i == active_);
  }
  RebuildTabStrip();
  RefreshChrome();
  if (window_) window_->Layout();
}

void ShellWindow::RebuildTabStrip() {
  if (!tab_strip_) return;
  tab_strip_->RemoveAllChildViews();
  int available = std::max(200, g_opt.width - 220);
  int width = layout::kTabMaxWidth;
  if (!tabs_.empty()) {
    int each = (available - layout::kTabGap *
                                static_cast<int>(tabs_.size() - 1)) /
               static_cast<int>(tabs_.size());
    width = std::clamp(each, layout::kTabMinWidth, layout::kTabMaxWidth);
  }
  for (size_t i = 0; i < tabs_.size(); ++i) {
    bool active = i == active_;
    std::string title = tabs_[i].title;
    if (title.size() > 26) title = title.substr(0, 26);
    auto btn = MakeButton(title, kBtnTabBase + static_cast<int>(i),
                          std::max(32, width - 28),
                          active ? color::kWhite : color::kSurface,
                          active ? color::kWhite : color::kMuted);
    btn->SetHorizontalAlignment(CEF_HORIZONTAL_ALIGNMENT_LEFT);
    tabs_[i].button = btn;
    tab_strip_->AddChildView(btn);
    auto close = MakeButton("x", kBtnTabCloseBase + static_cast<int>(i), 24,
                            active ? color::kWhite : color::kSurface,
                            active ? color::kWhite : color::kMuted);
    tabs_[i].close_button = close;
    tab_strip_->AddChildView(close);
  }
  auto plus = MakeButton("+", kBtnNewTab, 32, color::kBlack, color::kWhite);
  tab_strip_->AddChildView(plus);
  // أزرار النافذة في نهاية شريط التبويبات (بلا إطار كـBrave).
  auto spacer = CefPanel::CreatePanel(new SizedPanelDelegate(0, 1));
  spacer->SetBackgroundColor(color::kBlack);
  tab_strip_->AddChildView(spacer);
  if (auto layout_ptr = tab_strip_->GetLayout()) {
    if (auto box = layout_ptr->AsBoxLayout()) box->SetFlexForView(spacer, 1);
  }
  tab_strip_->AddChildView(
      MakeButton("-", kBtnMin, 40, color::kBlack, color::kWhite));
  tab_strip_->AddChildView(
      MakeButton("[]", kBtnMax, 40, color::kBlack, color::kWhite));
  tab_strip_->AddChildView(
      MakeButton("x", kBtnCloseWin, 40, color::kBlack, color::kWhite));
  if (window_) window_->Layout();
}

void ShellWindow::RefreshChrome() {
  Tab* tab = ActiveTab();
  if (!tab || !omnibox_) return;
  if (omnibox_->GetText().ToString() != DisplayUrl(*tab) &&
      !omnibox_->HasFocus()) {
    omnibox_->SetText(DisplayUrl(*tab));
  }
  auto browser = ActiveBrowser();
  if (back_btn_) back_btn_->SetEnabled(browser && browser->CanGoBack());
  if (forward_btn_)
    forward_btn_->SetEnabled(browser && browser->CanGoForward());
  if (shields_btn_) {
    long long site_count =
        onyx_site_blocked_count(onyx::HostOf(tab->url).c_str());
    shields_btn_->SetText("Shields (" + std::to_string(site_count) + ")");
  }
  if (bookmarks_bar_) {
    bookmarks_bar_->SetVisible(g_profile.bookmarks_bar &&
                               tab->url == "onyx://newtab");
  }
  if (window_) window_->Layout();
}

void ShellWindow::NavigateActive(const std::string& input) {
  Tab* tab = ActiveTab();
  if (!tab) return;
  std::string url = ResolveInput(input);
  Log("NAVIGATE", SafeUrlForLog(url));
  if (url.rfind("onyx://", 0) == 0) {
    LoadIntoTab(*tab, url);
    return;
  }
  tab->url = url;
  history_.push_back(url);
  if (auto browser = ActiveBrowser())
    browser->GetMainFrame()->LoadURL(url);
  RefreshChrome();
  SaveSession();
}

void ShellWindow::OnButtonPressed(CefRefPtr<CefButton> button) {
  int id = button->GetID();
  auto browser = ActiveBrowser();
  if (id >= kBtnTabCloseBase) {
    CloseTab(static_cast<size_t>(id - kBtnTabCloseBase));
  } else if (id >= 5000) {
    static const char* kBmUrls[] = {"https://www.youtube.com",
                                    "https://github.com",
                                    "https://www.wikipedia.org"};
    int i = id - 5000;
    if (i >= 0 && i < 3) NavigateActive(kBmUrls[i]);
  } else if (id >= kBtnTabBase) {
    ActivateTab(static_cast<size_t>(id - kBtnTabBase));
  } else {
    switch (id) {
      case kBtnBack: if (browser) browser->GoBack(); break;
      case kBtnForward: if (browser) browser->GoForward(); break;
      case kBtnReload: if (browser) browser->Reload(); break;
      case kBtnHome: NavigateActive("onyx://newtab"); break;
      case kBtnShields: ShowShieldsPanel(); break;
      case kBtnNewTab: OpenTab("onyx://newtab"); break;
      case kBtnMin: if (window_) window_->Minimize(); break;
      case kBtnMax:
        if (window_) {
          if (window_->IsMaximized()) window_->Restore();
          else window_->Maximize();
        }
        break;
      case kBtnCloseWin: CloseWindow(); break;
    }
  }
  RefreshChrome();
}

void ShellWindow::OnMenuButtonPressed(
    CefRefPtr<CefMenuButton> button, const CefPoint& point,
    CefRefPtr<CefMenuButtonPressedLock>) {
  auto model = CefMenuModel::CreateMenuModel(this);
  model->AddItem(kMenuNewTab, "New tab\tCtrl+T");
  model->AddItem(kMenuPrivate, "New private window");
  model->AddSeparator();
  model->AddItem(kMenuBookmarks, "Bookmarks");
  model->AddItem(9, "Bookmark this tab\tCtrl+D");
  model->AddItem(kMenuHistory, "History");
  model->AddItem(kMenuDownloads, "Downloads");
  model->AddSeparator();
  model->AddItem(kMenuFind, "Find in page\tCtrl+F");
  model->AddItem(kMenuPasswords, "Passwords");
  model->AddItem(kMenuPermissions, "Site permissions");
  model->AddItem(kMenuClearData, "Clear browsing data");
  model->AddItem(kMenuExtensions, "Extensions");
  model->AddItem(kMenuWallet, "Wallet");
  model->AddItem(kMenuSettings, "Settings");
  model->AddSeparator();
  model->AddItem(kMenuExit, "Exit");
  button->ShowMenu(model, point, CEF_MENU_ANCHOR_TOPRIGHT);
}

void ShellWindow::ExecuteCommand(CefRefPtr<CefMenuModel>, int command_id,
                                 cef_event_flags_t) {
  switch (command_id) {
    case kMenuNewTab: OpenTab("onyx://newtab"); break;
    case kMenuPrivate: {
      auto* priv = new ShellWindow(true, {"onyx://newtab"});
      priv->Create();
      Log("PRIVATE_WINDOW", "opened");
      break;
    }
    case kMenuBookmarks: NavigateActive("onyx://bookmarks"); break;
    case 9: AddBookmarkForActive(); break;
    case kMenuHistory: NavigateActive("onyx://history"); break;
    case kMenuDownloads: NavigateActive("onyx://downloads"); break;
    case kMenuPasswords: NavigateActive("onyx://passwords"); break;
    case kMenuPermissions: NavigateActive("onyx://permissions"); break;
    case kMenuClearData: NavigateActive("onyx://clear-data"); break;
    case kMenuExtensions: NavigateActive("onyx://extensions"); break;
    case kMenuWallet: NavigateActive("onyx://wallet"); break;
    case kMenuSettings: NavigateActive("onyx://settings"); break;
    case kMenuFind: ShowFindBar(); break;
    case kMenuExit: CloseWindow(); break;
  }
}

bool ShellWindow::OnKeyEvent(CefRefPtr<CefTextfield> field,
                             const CefKeyEvent& event) {
  if (event.type != KEYEVENT_RAWKEYDOWN && event.type != KEYEVENT_KEYDOWN)
    return false;
  if (event.windows_key_code != 13) return false;  // Enter
  if (field == omnibox_) {
    NavigateActive(omnibox_->GetText().ToString());
    if (auto browser = ActiveBrowser()) browser->GetHost()->SetFocus(true);
    return true;
  }
  if (find_field_ && field == find_field_) {
    if (auto browser = ActiveBrowser()) {
      browser->GetHost()->Find(find_field_->GetText(), true, false, false);
    }
    return true;
  }
  return false;
}

void ShellWindow::ShowShieldsPanel() {
  if (!window_) return;
  if (shields_popup_) {
    shields_popup_->Close();
    shields_popup_ = nullptr;
    return;
  }
  Tab* tab = ActiveTab();
  std::string host = tab ? onyx::HostOf(tab->url) : "";
  shields_popup_ = new ShieldsPopup(
      host.empty() ? (tab ? tab->url : "") : host,
      static_cast<int>(onyx_site_blocked_count(host.c_str())),
      g_profile.ForHost(host),
      [this](int action) {
        CefPostTask(TID_UI, base::BindOnce(
                                [](CefRefPtr<ShellWindow> self, int a) {
                                  self->HandleShieldsAction(a);
                                },
                                CefRefPtr<ShellWindow>(this), action));
      });
  CefWindow::CreateTopLevelWindow(shields_popup_);
  Log("SHIELDS_PANEL", "blocked=" + std::to_string(blocked_here_));
}


void ShellWindow::ShowPermissionPrompt(
    const std::string& origin, uint32_t bits,
    CefRefPtr<CefPermissionPromptCallback> callback) {
  auto* popup = new PermissionPopup(origin, bits, callback);
  CefWindow::CreateTopLevelWindow(popup);
}

void ShellWindow::ShowFindBar() {
  if (!window_) return;
  auto panel = CefPanel::CreatePanel(new SizedPanelDelegate(360, 48));
  panel->SetBackgroundColor(color::kSurface);
  CefBoxLayoutSettings settings;
  settings.horizontal = true;
  settings.inside_border_horizontal_spacing = 8;
  settings.inside_border_vertical_spacing = 8;
  panel->SetToBoxLayout(settings);
  find_field_ = CefTextfield::CreateTextfield(this);
  find_field_->SetPlaceholderText("Find in page");
  find_field_->SetBackgroundColor(color::kBg);
  panel->AddChildView(find_field_);
  if (auto layout_ptr = panel->GetLayout()) {
    if (auto box = layout_ptr->AsBoxLayout())
      box->SetFlexForView(find_field_, 1);
  }
  find_overlay_ =
      window_->AddOverlayView(panel, CEF_DOCKING_MODE_CUSTOM, true);
  if (find_overlay_) {
    find_overlay_->SetBounds(CefRect(g_opt.width - 380, 84, 360, 48));
    find_overlay_->SetVisible(true);
  }
  find_field_->RequestFocus();
  Log("FIND_BAR", "shown");
}

bool ShellWindow::HandleAccelerator(int command_id) {
  switch (command_id) {
    case kAccelNewTab: OpenTab("onyx://newtab"); return true;
    case kAccelCloseTab: CloseTab(active_); return true;
    case kAccelOmnibox:
      if (omnibox_) {
        omnibox_->RequestFocus();
        omnibox_->SelectAll(false);
      }
      return true;
    case kAccelReload:
      if (auto b = ActiveBrowser()) b->Reload();
      return true;
    case kAccelFind: ShowFindBar(); return true;
    case kAccelReopen:
      if (!closed_urls_.empty()) {
        std::string url = closed_urls_.back();
        closed_urls_.pop_back();
        OpenTab(url);
      }
      return true;
  }
  return false;
}

bool ShellWindow::HandleShortcutKey(int vk, bool ctrl, bool shift) {
  if (!ctrl) return false;
  switch (vk) {
    case 'T': return HandleAccelerator(shift ? kAccelReopen : kAccelNewTab);
    case 'W': return HandleAccelerator(kAccelCloseTab);
    case 'L': return HandleAccelerator(kAccelOmnibox);
    case 'R': return HandleAccelerator(kAccelReload);
    case 'F': return HandleAccelerator(kAccelFind);
    case 'D': AddBookmarkForActive(); return true;
    case 9:  // Tab
      if (!tabs_.empty()) {
        size_t next = shift ? (active_ + tabs_.size() - 1) % tabs_.size()
                            : (active_ + 1) % tabs_.size();
        ActivateTab(next);
      }
      return true;
    case 187: case 107: {  // + zoom in
      Tab* t = ActiveTab();
      if (t && ActiveBrowser()) {
        t->zoom = std::min(3.0, t->zoom + 0.5);
        ActiveBrowser()->GetHost()->SetZoomLevel(t->zoom);
      }
      return true;
    }
    case 189: case 109: {  // - zoom out
      Tab* t = ActiveTab();
      if (t && ActiveBrowser()) {
        t->zoom = std::max(-3.0, t->zoom - 0.5);
        ActiveBrowser()->GetHost()->SetZoomLevel(t->zoom);
      }
      return true;
    }
    case '0': {
      Tab* t = ActiveTab();
      if (t && ActiveBrowser()) {
        t->zoom = 0.0;
        ActiveBrowser()->GetHost()->SetZoomLevel(0.0);
      }
      return true;
    }
  }
  return false;
}

void ShellWindow::SaveSession() {
  if (g_opt.session_file.empty() || private_window_) return;
  std::ofstream out(g_opt.session_file, std::ios::trunc);
  if (!out) return;
  for (const auto& tab : tabs_) out << tab.url << "\n";
}

void ShellWindow::ApplyStateForScreenshot() {
  if (state_applied_) return;
  state_applied_ = true;
  Log("STATE", g_opt.state);
  if (g_opt.state == "menu" && menu_btn_) {
    CefPoint point(g_opt.width - 70, 76);
    OnMenuButtonPressed(menu_btn_, point, nullptr);
  } else if (g_opt.state == "shields") {
    ShowShieldsPanel();
  } else if (g_opt.state == "find") {
    ShowFindBar();
  } else if (g_opt.state == "omnibox" && omnibox_) {
    omnibox_->RequestFocus();
    omnibox_->SelectAll(false);
  }
}

// --- أحداث العميل ---

void ShellWindow::BrowserCreated(int browser_id) {
  // اربط أول تبويب بلا معرّف بعد (الإنشاء متزامن الترتيب عمليًا).
  for (auto& tab : tabs_) {
    if (tab.browser_id == 0) {
      tab.browser_id = browser_id;
      break;
    }
  }
  Log("BROWSER_CREATED", "id=" + std::to_string(browser_id));
  RefreshChrome();
}
void ShellWindow::BrowserClosed(int browser_id) {
  Log("BROWSER_CLOSED", "id=" + std::to_string(browser_id));
}
void ShellWindow::LoadEnded(int browser_id, const std::string& url,
                            int status) {
  int i = TabIndexForBrowser(browser_id);
  Log("LOAD_END", "tab=" + std::to_string(i) +
                      " status=" + std::to_string(status) + " " + url);
  RefreshChrome();
  if (i == static_cast<int>(active_)) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce([](CefRefPtr<ShellWindow> self) {
          self->ApplyStateForScreenshot();
        }, CefRefPtr<ShellWindow>(this)),
        600);
  }
}
void ShellWindow::AddressChanged(int browser_id, const std::string& url) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return;
  if (url.rfind("data:", 0) != 0) {
    if (url.rfind("http", 0) == 0 &&
        onyx::HostOf(url) != onyx::HostOf(tabs_[i].url))
      onyx_reset_site_count(onyx::HostOf(url).c_str());
    tabs_[i].url = url;
    if (!private_window_ && url.rfind("http", 0) == 0 &&
        (history_.empty() || history_.back() != url)) {
      history_.push_back(url);
      // إلحاق سطر واحد بدل إعادة كتابة السجل كاملًا (S23-08)
      std::ofstream out(g_profile_dir + "/history.txt", std::ios::app);
      out << url << "\n";
    }
  }
  RefreshChrome();
  SaveSession();
}
void ShellWindow::TitleChanged(int browser_id, const std::string& title) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0 || title.empty()) return;
  if (tabs_[i].url.rfind("onyx://", 0) != 0) tabs_[i].title = title;
  RebuildTabStrip();
}

bool ShellWindow::HandleInternalUrl(int browser_id, const std::string& url) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return true;
  auto params = onyx::QueryParams(url);
  std::string base = url.substr(0, url.find('?'));
  std::string page = base.rfind("onyx://", 0) == 0 ? base.substr(7) : "";
  if (IsStage45Page(page) && params.count("action")) {
    std::string query = url.find('?') == std::string::npos
                            ? ""
                            : url.substr(url.find('?') + 1);
    // تنزيل حي: pause/resume/cancel على callback CEF الفعلي
    // (الترتيب في القائمة = ترتيب downloads.txt من الأقدم).
    if (page == "downloads" &&
        (params["action"] == "pause" || params["action"] == "resume" ||
         params["action"] == "cancel")) {
      // أحدث callback حي يقابل أحدث تنزيل جارٍ في هذه الشريحة.
      if (!g_download_callbacks.empty()) {
        auto cb = g_download_callbacks.rbegin()->second;
        if (params["action"] == "pause") cb->Pause();
        else if (params["action"] == "resume") cb->Resume();
        else cb->Cancel();
        Log("DOWNLOAD_CONTROL", params["action"]);
      } else {
        Log("DOWNLOAD_CONTROL_NO_LIVE", params["action"]);
      }
    }
    if (!private_window_) Stage45Action(page, query);
    else Log("PRIVATE_ACTION_BLOCKED", page);
    if (page == "clear-data" && !private_window_) {
      ClearHostData(params);
      history_.clear();
    }
    LoadIntoTab(tabs_[i], base);
    ActivateTab(static_cast<size_t>(i));
    RefreshChrome();
    return true;
  }
  bool changed = false;
  auto it = params.find("set");
  if (it != params.end()) {
    size_t colon = it->second.find(':');
    std::string key = it->second.substr(0, colon);
    std::string val = colon == std::string::npos ? "" : it->second.substr(colon + 1);
    bool on = val == "true";
    if (key == "bookmarks_bar") g_profile.bookmarks_bar = on;
    else if (key == "show_shields_stats") g_profile.show_stats = on;
    else if (key == "show_clock") g_profile.show_clock = on;
    else if (key == "shields_enabled_default") g_profile.shields_default = on;
    else if (key == "gpc_enabled") g_profile.gpc = on;
    else if (key == "search_engine") g_profile.search_engine = val;
    else if (key == "language") g_profile.lang = val;
    else if (key == "startup") g_profile.startup = val;
    changed = true;
    Log("SETTING_SET", key + "=" + val);
  }
  if (params.count("action") && params["action"] == "bg-next") {
    g_profile.background_index = (g_profile.background_index + 1) % 4;
    changed = true;
  }
  if (params.count("action") && params["action"] == "toggle-stats") {
    g_profile.show_stats = !g_profile.show_stats;
    changed = true;
  }
  if (params.count("add-shortcut")) {
    std::string title = params["title"], surl = params["url"];
    bool dup = false;
    for (auto& sc : g_profile.shortcuts) dup = dup || sc.second == surl;
    if (!title.empty() && !surl.empty() && !dup)
      g_profile.shortcuts.push_back({title, surl});
    changed = true;
  }
  if (params.count("action") && params["action"] == "clear-history") {
    history_.clear();
    SaveHistory();
    changed = true;
  }
  if (params.count("remove-shortcut")) {
    std::string surl = params["remove-shortcut"];
    g_profile.shortcuts.erase(
        std::remove_if(g_profile.shortcuts.begin(), g_profile.shortcuts.end(),
                       [&](const auto& sc) { return sc.second == surl; }),
        g_profile.shortcuts.end());
    changed = true;
  }
  if (changed) SaveProfileNow();
  LoadIntoTab(tabs_[i], base);
  ActivateTab(static_cast<size_t>(i));
  RefreshChrome();
  return true;
}

void ShellWindow::HandleShieldsAction(int action) {
  Tab* tab = ActiveTab();
  if (!tab) return;
  std::string host = onyx::HostOf(tab->url);
  if (host.empty()) return;
  onyx::SiteShields site = g_profile.ForHost(host);
  switch (action) {
    case 1: site.enabled = !site.enabled; break;
    case 2: site.ads = (site.ads + 1) % 3;
            site.cosmetic = onyx::CosmeticForAdsMode(site.ads);
            break;
    case 3: site.cookies = (site.cookies + 1) % 3; break;
    case 4: site.https = (site.https + 1) % 3; break;
    case 5: site.cosmetic = site.cosmetic == 0
                              ? onyx::CosmeticForAdsMode(site.ads)
                              : 0;
            break;
    case 6: g_profile.sites.erase(host); SaveProfileNow();
            Log("SHIELDS_SITE_RESET", host); break;
    default: return;
  }
  if (action != 6) g_profile.sites[host] = site;
  SaveProfileNow();
  Log("SHIELDS_SITE_SET", host + " enabled=" + std::to_string(site.enabled) +
                              " ads=" + std::to_string(site.ads));
  if (auto browser = ActiveBrowser()) browser->Reload();
  if (shields_popup_) { shields_popup_->Close(); shields_popup_ = nullptr; }
  ShowShieldsPanel();
}

// --- تنفيذ عميل المحرك ---


bool ShellClient::OnShowPermissionPrompt(
    CefRefPtr<CefBrowser>, uint64_t, const CefString& requesting_origin,
    uint32_t requested_permissions,
    CefRefPtr<CefPermissionPromptCallback> callback) {
  std::string origin = requesting_origin.ToString();
  int decision = onyx_permission_decide(
      g_profile_dir.c_str(), origin.c_str(),
      static_cast<int>(requested_permissions));
  Log("PERMISSION_REQUEST",
      origin + " bits=" + std::to_string(requested_permissions) +
          " decision=" + std::to_string(decision));
  if (decision == 1) {
    callback->Continue(CEF_PERMISSION_RESULT_ACCEPT);
    return true;
  }
  if (decision == 2) {
    callback->Continue(CEF_PERMISSION_RESULT_DENY);
    return true;
  }
  // اسأل: نافذة سماح/حظر؛ بلا سماح صامت أبدًا.
  shell_->ShowPermissionPrompt(origin, requested_permissions, callback);
  return true;
}

CefResourceRequestHandler::ReturnValue ShellClient::OnBeforeResourceLoad(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
    CefRefPtr<CefRequest> request, CefRefPtr<CefCallback>) {
  std::string url = request->GetURL().ToString();
  if (url.rfind("onyx://", 0) == 0) {
    Log("INTERNAL_SUBRESOURCE_BLOCKED", SafeUrlForLog(url));
    return RV_CANCEL;  // S23-01: لا subresource داخلي من الويب
  }
  if (url.rfind("http", 0) != 0) return RV_CONTINUE;
  std::string fp = browser->GetMainFrame()
                       ? browser->GetMainFrame()->GetURL().ToString()
                       : frame->GetURL().ToString();
  if (fp.empty() || fp.rfind("data:", 0) == 0) fp = url;
  std::string host = onyx::HostOf(fp);
  onyx::SiteShields site = g_profile.ForHost(host);
  std::string type = "other";
  switch (request->GetResourceType()) {
    case RT_SCRIPT: type = "script"; break;
    case RT_IMAGE: type = "image"; break;
    case RT_STYLESHEET: type = "stylesheet"; break;
    case RT_XHR: type = "xmlhttprequest"; break;
    case RT_SUB_FRAME: type = "subdocument"; break;
    case RT_FONT_RESOURCE: type = "font"; break;
    case RT_MEDIA: type = "media"; break;
    default: break;
  }
  bool third = onyx::ThirdParty(url, fp);
  bool is_main = request->GetResourceType() == RT_MAIN_FRAME;
  if (site.enabled && !is_main &&
      onyx_shields_decide(url.c_str(), fp.c_str(), type.c_str(), site.ads,
                          CustomFiltersText().c_str()) == 1) {
    Log("BLOCKED", SafeUrlForLog(url) + " fp=" + host + " type=" + type);
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, bool t,
                               std::string h, std::string u) {
                              shell->NoteBlocked(t, h, u);
                            },
                            CefRefPtr<ShellWindow>(shell_), third, host, url));
    return RV_CANCEL;
  }
  // كوكيز طرف ثالث + GPC عبر ترويسات الطلب
  CefRequest::HeaderMap headers;
  request->GetHeaderMap(headers);
  bool modified = false;
  if (site.enabled &&
      onyx_strip_cookie(url.c_str(), fp.c_str(), site.cookies) == 1) {
    auto it = headers.find("Cookie");
    if (it != headers.end()) {
      headers.erase(it);
      modified = true;
      Log("COOKIE_STRIPPED", SafeUrlForLog(url));
    }
  }
  if (g_profile.gpc && site.enabled) {  // S23-06: GPC مع Shields فقط
    headers.insert(std::make_pair(CefString("Sec-GPC"), CefString("1")));
    modified = true;
  }
  if (modified) request->SetHeaderMap(headers);
  return RV_CONTINUE;
}


void ShellClient::OnLoadError(CefRefPtr<CefBrowser> browser,
                              CefRefPtr<CefFrame> frame, ErrorCode,
                              const CefString&,
                              const CefString& failed_url) {
  if (!frame->IsMain()) return;
  std::string back = shell_->HttpsFallbackFor(browser->GetIdentifier(), true);
  if (!back.empty()) {
    Log("HTTPS_FALLBACK", SafeUrlForLog(failed_url.ToString()) +
                                " -> " + SafeUrlForLog(back));
    frame->LoadURL(back);
  }
}

bool ShellClient::OnBeforeBrowse(CefRefPtr<CefBrowser> browser,
                                 CefRefPtr<CefFrame> frame,
                                 CefRefPtr<CefRequest> request, bool, bool) {
  std::string url = request->GetURL().ToString();
  if (url.rfind("onyx://", 0) == 0) {
    // S23-01: لا وصول لأوامر داخلية من محتوى ويب إطلاقًا:
    // لا redirect ولا navigation ولا subframe.
    if (!frame->IsMain() ||
        !shell_->InternalNavigationAllowed(browser->GetIdentifier())) {
      Log("INTERNAL_BLOCKED_FROM_WEB", SafeUrlForLog(url));
      return true;  // إلغاء التنقّل
    }
    return shell_->HandleInternalUrl(browser->GetIdentifier(), url);
  }
  if (frame->IsMain() && url.rfind("http://", 0) == 0) {
    std::string host = onyx::HostOf(url);
    onyx::SiteShields site = g_profile.ForHost(host);
    char buf[4096];
    int n = site.enabled
                ? onyx_https_upgrade(url.c_str(), site.https, buf, sizeof(buf))
                : -1;
    if (n > 0) {
      std::string upgraded(buf, n);
      Log("HTTPS_UPGRADE", SafeUrlForLog(url) + " -> " +
                               SafeUrlForLog(upgraded));
      shell_->NoteHttpsUpgradePending(browser->GetIdentifier(), url,
                                      site.https);
      frame->LoadURL(upgraded);
      return true;
    }
  }
  return false;
}

void ShellClient::OnAfterCreated(CefRefPtr<CefBrowser> browser) {
  shell_->BrowserCreated(browser->GetIdentifier());
}
void ShellClient::OnBeforeClose(CefRefPtr<CefBrowser> browser) {
  shell_->BrowserClosed(browser->GetIdentifier());
}
void ShellClient::OnLoadEnd(CefRefPtr<CefBrowser> browser,
                            CefRefPtr<CefFrame> frame, int status) {
  if (!frame->IsMain()) return;
  if (status < 400) shell_->HttpsFallbackFor(browser->GetIdentifier(), false);
  shell_->LoadEnded(browser->GetIdentifier(), frame->GetURL().ToString(),
                    status);
}
void ShellClient::OnAddressChange(CefRefPtr<CefBrowser> browser,
                                  CefRefPtr<CefFrame> frame,
                                  const CefString& url) {
  if (!frame->IsMain()) return;
  shell_->AddressChanged(browser->GetIdentifier(), url.ToString());
}
void ShellClient::OnTitleChange(CefRefPtr<CefBrowser> browser,
                                const CefString& title) {
  shell_->TitleChanged(browser->GetIdentifier(), title.ToString());
}
bool ShellClient::OnPreKeyEvent(CefRefPtr<CefBrowser>,
                                const CefKeyEvent& event, CefEventHandle,
                                bool* is_keyboard_shortcut) {
  if (event.type != KEYEVENT_RAWKEYDOWN) return false;
  bool ctrl = (event.modifiers & EVENTFLAG_CONTROL_DOWN) != 0;
  bool shift = (event.modifiers & EVENTFLAG_SHIFT_DOWN) != 0;
  bool alt = (event.modifiers & EVENTFLAG_ALT_DOWN) != 0;
  if (!ctrl || alt) return false;  // Ctrl+Alt يمضي للصفحة/النظام
  // إصلاح R-02: اختصاراتنا فقط تُبتلع؛ Ctrl+C/V/A/Z وغيرها
  // تمضي للصفحة (نسخ/لصق/تحديد/تراجع استعمال يومي).
  int vk = event.windows_key_code;
  bool ours = vk == 'T' || vk == 'W' || vk == 'L' || vk == 'R' ||
              vk == 'F' || vk == 'D' || vk == 9 || vk == '0' || vk == 187 ||
              vk == 107 || vk == 189 || vk == 109;
  // Shift لاختصاراتنا يمضي للصفحة إلا Tab (سابق) وR (قسرية).
  if (shift && vk != 9 && vk != 'R') ours = false;
  if (!ours) return false;
  CefPostTask(TID_UI, base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, int v, bool c,
                             bool s) { shell->HandleShortcutKey(v, c, s); },
                          CefRefPtr<ShellWindow>(shell_), vk, ctrl, shift));
  if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
  return true;
}

// حقن مبكر قبل سكربتات الصفحة (مسار تجميل/scriptlets/farbling لاحقًا).

class Stage1RenderHandler : public CefRenderProcessHandler {
 public:
  void OnContextCreated(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame> frame,
                        CefRefPtr<CefV8Context> context) override {
    CefRefPtr<CefV8Value> global = context->GetGlobal();
    global->SetValue("__onyx_early",
                     CefV8Value::CreateString("onyx-early"),
                     V8_PROPERTY_ATTRIBUTE_NONE);
    global->SetValue("__onyx_ctx", CefV8Value::CreateString("ctx-early"),
                     V8_PROPERTY_ATTRIBUTE_NONE);
    std::string url = frame->GetURL().ToString();
    if (url.rfind("http", 0) != 0) return;
    // البروفايل يُقرأ من القرص هنا حتى تسري تبديلات اللوحة
    // على الصفحات الجديدة بلا إعادة تشغيل.
    std::string dir = "/tmp/onyx-rust-profile";
    if (const char* env = std::getenv("ONYX_PROFILE_DIR"); env && *env)
      dir = env;
    else if (auto cmd = CefCommandLine::GetGlobalCommandLine();
             cmd && cmd->HasSwitch("onyx-profile-dir"))
      dir = cmd->GetSwitchValue("onyx-profile-dir").ToString();
    onyx::Profile profile = onyx::LoadProfile(dir);
    std::string host = onyx::HostOf(url);
    onyx::SiteShields site = profile.ForHost(host);
    if (!site.enabled) {
      static thread_local std::vector<char> ext_buf2(1 << 20);
      int en = onyx_extension_scripts(dir.c_str(), url.c_str(),
                                      ext_buf2.data(),
                                      static_cast<int>(ext_buf2.size()));
      if (en > 0)
        frame->ExecuteJavaScript(std::string(ext_buf2.data(), en), url, 0);
      return;
    }
    std::ifstream fin(dir + "/filters.txt");
    std::string custom = fin ? std::string((std::istreambuf_iterator<char>(fin)),
                                           std::istreambuf_iterator<char>())
                             : "";
    static thread_local char js_buf[65536];
    int n = onyx_injection_js(host.c_str(), profile.gpc ? 1 : 0,
                              onyx::CosmeticInjectionEnabled(site) ? 1 : 0, custom.c_str(),
                              js_buf,
                              sizeof(js_buf));
    if (n > 0) frame->ExecuteJavaScript(std::string(js_buf, n), url, 0);
    // إضافات unpacked مفعلة: content scripts مطابقة فقط
    // (لا background/chrome.* على CEF Alloy — عائق موثق).
    static thread_local std::vector<char> ext_buf(1 << 20);
    int en = onyx_extension_scripts(dir.c_str(), url.c_str(), ext_buf.data(),
                                    static_cast<int>(ext_buf.size()));
    if (en > 0)
      frame->ExecuteJavaScript(std::string(ext_buf.data(), en), url, 0);
  }

 private:
  IMPLEMENT_REFCOUNTING(Stage1RenderHandler);
};

class Stage1App : public CefApp, public CefBrowserProcessHandler {
 public:
  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override {
    return this;
  }
  CefRefPtr<CefRenderProcessHandler> GetRenderProcessHandler() override {
    return new Stage1RenderHandler();
  }
  void OnBeforeCommandLineProcessing(
      const CefString&, CefRefPtr<CefCommandLine> command_line) override {
    // بيئة فحص بلا GPU حقيقي: رسم برمجي كما في تجربة المحرك.
    command_line->AppendSwitchWithValue("use-angle", "swiftshader");
    command_line->AppendSwitch("disable-dev-shm-usage");
    command_line->AppendSwitch("no-first-run");
    command_line->AppendSwitch("disable-extensions");
    command_line->AppendSwitch("force-dark-mode");
    command_line->AppendSwitchWithValue("onyx-profile-dir", g_profile_dir);
  }
  void OnContextInitialized() override {
    std::vector<std::string> urls;
    if (g_opt.restore && !g_opt.session_file.empty()) {
      std::ifstream in(g_opt.session_file);
      std::string line;
      while (std::getline(in, line)) {
        if (!line.empty()) urls.push_back(line);
      }
      Log("SESSION_RESTORED", std::to_string(urls.size()) + " tab(s)");
    }
    if (urls.empty()) {
      for (int i = 0; i < std::max(1, g_opt.tabs); ++i) {
        if (i == 0 && !g_opt.url.empty()) urls.push_back(g_opt.url);
        else if (g_opt.state == "tabs" && i > 0)
          urls.push_back("onyx://newtab");
        else
          urls.push_back("onyx://newtab");
      }
    }
    auto* shell = new ShellWindow(g_opt.private_window, urls);
    shell->Create();
  }

 private:
  IMPLEMENT_REFCOUNTING(Stage1App);
};

int main(int argc, char* argv[]) {
  // IMMRRR-01: --version قبل CefExecuteProcess/CefInitialize
  // وبروفايل وشبكة — هوية المجسات تُتحقق بهذا الاستدعاء الآمن.
  for (int i = 1; i < argc; ++i)
    if (argv[i] && std::string(argv[i]) == "--version") {
      std::printf("ONYX RUST stage4-5 CEF host (CEF 158 / Chromium 158)\n");
      std::fflush(stdout);
      return 0;
    }
  g_t0 = std::chrono::steady_clock::now();
  CefMainArgs main_args(argc, argv);
  CefRefPtr<Stage1App> app(new Stage1App());
  int exit_code = CefExecuteProcess(main_args, app, nullptr);
  if (exit_code >= 0) return exit_code;

  for (int i = 1; i < argc; ++i) {
    std::string a = argv[i];
    auto value = [&](const char* key) -> std::string {
      std::string prefix = std::string(key) + "=";
      return a.rfind(prefix, 0) == 0 ? a.substr(prefix.size()) : "";
    };
    if (auto v = value("--width"); !v.empty()) g_opt.width = std::stoi(v);
    else if (auto v = value("--height"); !v.empty()) g_opt.height = std::stoi(v);
    else if (auto v = value("--tabs"); !v.empty()) g_opt.tabs = std::stoi(v);
    else if (auto v = value("--url"); !v.empty()) g_opt.url = v;
    else if (auto v = value("--state"); !v.empty()) g_opt.state = v;
    else if (auto v = value("--hold-seconds"); !v.empty())
      g_opt.hold_seconds = std::stoi(v);
    else if (auto v = value("--session-file"); !v.empty())
      g_opt.session_file = v;
    else if (auto v = value("--profile-dir"); !v.empty()) g_opt.profile_dir = v;
    else if (auto v = value("--lang"); !v.empty()) g_opt.lang = v;
    else if (a == "--restore") g_opt.restore = true;
    else if (a == "--private") g_opt.private_window = true;
    else if (a == "--version") {
      std::printf("ONYX RUST stage4-5 CEF host (CEF 158 / Chromium 158)\n");
      return 0;
    }
  }

  g_profile_dir = g_opt.profile_dir.empty()
                      ? std::string(std::getenv("HOME") ? std::getenv("HOME")
                                                        : "/tmp") +
                            "/.cache/onyx-rust-profile"
                      : g_opt.profile_dir;
  g_profile = onyx::LoadProfile(g_profile_dir);
  if (!g_opt.lang.empty()) g_profile.lang = g_opt.lang;
  setenv("ONYX_PROFILE_DIR", g_profile_dir.c_str(), 1);
  SaveProfileNow();
  Log("PROFILE", "lang=" + g_profile.lang);
  Log("SHIELDS_ENGINE",
      "rust-ffi adblock=embedded-subset cname=unavailable");
  // TEAM7-HOST: sandbox مفعّلة افتراضيًا؛ تعطيلها
  // بإعلان محلي صريح فقط، والتوزيع يرفض التعطيل أصلًا.
  onyx_sandbox::Mode sandbox_mode = onyx_sandbox::Decide(argc, argv);
  if (sandbox_mode == onyx_sandbox::Mode::kRejectedDistribution) {
    Log("SANDBOX_GATE_REJECTED",
        "distribution build refuses --allow-no-sandbox");
    return 2;
  }
  CefSettings settings;
  settings.no_sandbox =
      sandbox_mode == onyx_sandbox::Mode::kDisabledExplicitLocal;
  Log("SANDBOX", settings.no_sandbox ? "disabled-explicit-local"
                                      : "enabled");
  settings.windowless_rendering_enabled = false;
  // كاش داخل البروفايل (S45-02) لا عالمي مشترك.
  CefString(&settings.cache_path) = g_profile_dir + "/cef-cache";
  CefString(&settings.locale) = g_profile.Ar() ? "ar-EG" : "en-US";
  if (!CefInitialize(main_args, settings, app, nullptr)) {
    Log("CEF_INIT", "FAILED");
    return 1;
  }
  Log("CEF_INIT", "OK state=" + g_opt.state);
  CefRunMessageLoop();
  CefShutdown();
  Log("EXIT", "clean blocked_total=" + std::to_string(g_blocked_total));
  return 0;
}
