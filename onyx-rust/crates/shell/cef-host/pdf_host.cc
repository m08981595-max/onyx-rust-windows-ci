// ONYX RUST — مضيف PDF معزول (TEAM12-PDF).
//
// القرار: عارض PDF في Brave هو عارض Chromium نفسه
// (PDFium في عملية معزولة خلف مكوّن العارض)، وCEF
// Alloy عندنا يحمل المكوّن نفسه. هذا المضيف يفتح
// PDF في العارض الحقيقي مباشرة — لا لوحة معاينة
// ولا رسم نقطي بديل — بهوية ONYX في عنوان النافذة،
// وبإعداد Brave الثنائي نفسه:
//   --pdf-open=open     (الافتراضي: فتح في المتصفح)
//   --pdf-open=download (تنزيل PDF)
// ويُترجم قبل التنقل إلى تفضيل Chromium الفعلي
// plugins.always_open_pdf_externally عبر
// CefPreferenceManager. لا مفتاح disable-extensions
// هنا (stage7 يضيفه لأسبابه؛ العارض مكوّن امتداد
// فيجب ألا يُعطَّل) — الدمج في stage7 خطوة مالكه،
// وهذا الملف دليل المسار الحقيقي وحدوده.
//
// أفعال مختبرة بعد التحميل (وسائط صريحة فقط):
//   --find=<نص>          بحث العارض (CefBrowserHost::Find)
//   --goto-page=<n>      تنقل بجزء #page=n كما الأصل
//   --print-pdf=<مسار>   PrintToPDF للمستند المعروض
//   --download-dir=<مجلد> تنزيل الأصل (StartDownload)
//   --hold-seconds=<n>   بقاء للقطة ثم إغلاق نظيف
// سجل PDF_* على stdout هو دليل الاختبار الآلي.

#include <cctype>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <string>

#include "sandbox_gate.h"
#include "include/base/cef_callback.h"
#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_client.h"
#include "include/cef_command_line.h"
#include "include/cef_display_handler.h"
#include "include/cef_download_handler.h"
#include "include/cef_download_item.h"
#include "include/cef_find_handler.h"
#include "include/cef_load_handler.h"
#include "include/cef_preference.h"
#include "include/cef_print_handler.h"
#include "include/cef_request_context.h"
#include "include/cef_task.h"
#include "include/cef_values.h"
#include "include/views/cef_browser_view.h"
#include "include/views/cef_browser_view_delegate.h"
#include "include/views/cef_fill_layout.h"
#include "include/views/cef_window.h"
#include "include/views/cef_window_delegate.h"
#include "include/wrapper/cef_closure_task.h"
#include "include/wrapper/cef_helpers.h"

namespace {

struct Options {
  std::string url;
  std::string profile_dir;
  bool download_instead_of_open = false;
  std::string find_text;
  int goto_page = 0;
  std::string print_pdf_path;
  std::string download_dir;
  int hold_seconds = 0;
  int width = 1280;
  int height = 800;
};

Options g_opt;
bool g_actions_done = false;

void Log(const char* tag, const std::string& detail) {
  std::printf("%s %s\n", tag, detail.c_str());
  std::fflush(stdout);
}

// WSKR-03/05: نفس تنقيح سجل stage7.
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

class PdfPrintCallback : public CefPdfPrintCallback {
 public:
  void OnPdfPrintFinished(const CefString& path, bool ok) override {
    Log("PDF_PRINT_DONE",  // WSKR-05: لا مسار
        std::string("ok=") + (ok ? "1" : "0"));
  }

 private:
  IMPLEMENT_REFCOUNTING(PdfPrintCallback);
};

class PdfClient : public CefClient,
                  public CefLoadHandler,
                  public CefDisplayHandler,
                  public CefFindHandler,
                  public CefDownloadHandler,
                  public CefPrintHandler {
 public:
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefDisplayHandler> GetDisplayHandler() override { return this; }
  CefRefPtr<CefFindHandler> GetFindHandler() override { return this; }
  CefRefPtr<CefDownloadHandler> GetDownloadHandler() override { return this; }
  CefRefPtr<CefPrintHandler> GetPrintHandler() override { return this; }

  void OnTitleChange(CefRefPtr<CefBrowser>, const CefString& title) override {
    Log("PDF_TITLE", "bytes=" + std::to_string(title.size()));
  }

  void OnLoadEnd(CefRefPtr<CefBrowser> browser,
                 CefRefPtr<CefFrame> frame,
                 int http_status) override {
    if (!frame->IsMain()) return;
    Log("PDF_LOAD_END",  // WSKRR-01: رابط آمن لا خام
        "status=" + std::to_string(http_status) +
            " url=" + SafeUrlForLog(frame->GetURL().ToString()));
    if (g_actions_done) return;
    g_actions_done = true;
    // العارض يبني واجهته وطبقة نصه بعد تحميل المستند
    // بوقت ملحوظ تحت swiftshader/Xvfb؛ بحث قبل جاهزية
    // المكوّن يعود final count=0 ولا يُعاد (أثبته الحي)،
    // فالأفعال تنتظر استقرار المكوّن لا LoadEnd وحده.
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(&PdfClient::RunActions, CefRefPtr<PdfClient>(this),
                       browser),
        9000);
  }

  void OnLoadError(CefRefPtr<CefBrowser>,
                   CefRefPtr<CefFrame> frame,
                   ErrorCode error_code,
                   const CefString& error_text,
                   const CefString& failed_url) override {
    if (!frame->IsMain()) return;
    Log("PDF_LOAD_ERROR",  // WSKRR-01: رمز/حجم/رابط آمن
        "code=" + std::to_string(static_cast<int>(error_code)) +
            " text_bytes=" + std::to_string(error_text.size()) +
            " url=" + SafeUrlForLog(failed_url.ToString()));
  }

  void OnFindResult(CefRefPtr<CefBrowser>,
                    int identifier,
                    int count,
                    const CefRect&,
                    int active_ordinal,
                    bool final_update) override {
    Log("PDF_FIND_RESULT",
        "id=" + std::to_string(identifier) +
            " count=" + std::to_string(count) +
            " active=" + std::to_string(active_ordinal) +
            " final=" + (final_update ? "1" : "0"));
  }

  bool OnBeforeDownload(CefRefPtr<CefBrowser>,
                        CefRefPtr<CefDownloadItem> item,
                        const CefString& suggested_name,
                        CefRefPtr<CefBeforeDownloadCallback> callback) override {
    std::string name = suggested_name.ToString();
    // اسم مقترح بلا مسار: أي فاصل يُستبدل، فلا كتابة
    // خارج مجلد التنزيل المعلن.
    for (char& c : name) {
      if (c == '/' || c == '\\') c = '_';
    }
    if (name.empty()) name = "document.pdf";
    std::string dir = g_opt.download_dir.empty() ? "/tmp" : g_opt.download_dir;
    std::error_code ec;
    std::filesystem::create_directories(dir, ec);
    std::string path = dir + "/" + name;
    Log("PDF_DOWNLOAD_BEGIN",  // WSKR-05: لا اسم/مسار
        "id=" + std::to_string(item->GetId()) + " url=" +
            SafeUrlForLog(item->GetURL().ToString()) +
            " mime=" + item->GetMimeType().ToString());
    callback->Continue(path, false);
    return true;
  }

  void OnDownloadUpdated(CefRefPtr<CefBrowser>,
                         CefRefPtr<CefDownloadItem> item,
                         CefRefPtr<CefDownloadItemCallback>) override {
    if (item->IsComplete() || item->IsCanceled() || item->IsInterrupted()) {
      Log("PDF_DOWNLOAD_DONE",
          std::string("complete=") + (item->IsComplete() ? "1" : "0") +
              " canceled=" + (item->IsCanceled() ? "1" : "0") +
              " bytes=" + std::to_string(item->GetReceivedBytes()));
    }
  }

  // طباعة Linux في CEF: بلا هذه الدوال لا يُبنى
  // العميل أصلًا (pure virtual). حوار طباعة النظام
  // ومعاينة Chromium يحتاجان تكامل مضيف stage7؛
  // هنا إلغاء صريح مسجل لا صامت، ومسار الطباعة
  // المختبر هو PrintToPDF للمستند نفسه.
  void OnPrintStart(CefRefPtr<CefBrowser>) override {
    Log("PDF_PRINT_START", "");
  }
  void OnPrintSettings(CefRefPtr<CefBrowser>, CefRefPtr<CefPrintSettings>,
                       bool) override {}
  bool OnPrintDialog(CefRefPtr<CefBrowser>, bool,
                     CefRefPtr<CefPrintDialogCallback>) override {
    Log("PDF_PRINT_DIALOG",
        "defect-pdf-system-print-dialog-needs-stage7-host");
    return false;
  }
  bool OnPrintJob(CefRefPtr<CefBrowser>, const CefString&,
                  const CefString&,
                  CefRefPtr<CefPrintJobCallback>) override {
    Log("PDF_PRINT_JOB", "defect-pdf-system-print-job-needs-stage7-host");
    return false;
  }
  void OnPrintReset(CefRefPtr<CefBrowser>) override {}

  // PrintToPDF على Linux يحتاج حجم ورق من المضيف.
  CefSize GetPdfPaperSize(CefRefPtr<CefBrowser>,
                          int device_units_per_inch) override {
    // A4: 210x297mm.
    return CefSize(static_cast<int>(210.0 / 25.4 * device_units_per_inch),
                   static_cast<int>(297.0 / 25.4 * device_units_per_inch));
  }

 private:
  void GotoPage(CefRefPtr<CefBrowser> browser) {
    std::string url = browser->GetMainFrame()->GetURL().ToString();
    std::string base = url.substr(0, url.find('#'));
    std::string target = base + "#page=" + std::to_string(g_opt.goto_page);
    Log("PDF_GOTO_PAGE", SafeUrlForLog(target));
    browser->GetMainFrame()->LoadURL(target);
  }

  void RunActions(CefRefPtr<CefBrowser> browser) {
    auto host = browser->GetHost();
    if (g_opt.goto_page > 0) {
      // التنقل بجزء #page= قبل جاهزية مكوّن العارض
      // يُبتلع ويعود لصفحة 1 (أثبته الحي: لقطة صفحة 1
      // رغم #page=2 في العنوان)؛ يُؤخَّر حتى يستقر
      // المكوّن، وبقية الأفعال لا تنتظره.
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(&PdfClient::GotoPage, CefRefPtr<PdfClient>(this),
                         browser),
          6000);
    }
    if (!g_opt.find_text.empty()) {
      Log("PDF_FIND_BEGIN",
          "bytes=" + std::to_string(g_opt.find_text.size()));
      host->Find(g_opt.find_text, true, false, false);
    }
    if (!g_opt.print_pdf_path.empty()) {
      CefPdfPrintSettings settings;
      settings.generate_tagged_pdf = true;
      settings.print_background = true;
      Log("PDF_PRINT_BEGIN", "started");  // WSKR-05: لا مسار
      host->PrintToPDF(g_opt.print_pdf_path, settings,
                       new PdfPrintCallback());
    }
    if (!g_opt.download_dir.empty()) {
      std::string url = browser->GetMainFrame()->GetURL().ToString();
      std::string base = url.substr(0, url.find('#'));
      Log("PDF_DOWNLOAD_TRIGGER", SafeUrlForLog(base));
      host->StartDownload(base);
    }
    Log("PDF_ACTIONS_ISSUED", "");
  }

  IMPLEMENT_REFCOUNTING(PdfClient);
};

class PdfWindow : public CefWindowDelegate, public CefBrowserViewDelegate {
 public:
  explicit PdfWindow(CefRefPtr<PdfClient> client) : client_(client) {}

  void Create() { CefWindow::CreateTopLevelWindow(this); }

  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return CefRect(0, 0, g_opt.width, g_opt.height);
  }

  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle("ONYX RUST — PDF");
    window->SetToFillLayout();
    CefBrowserSettings settings;
    auto view = CefBrowserView::CreateBrowserView(
        client_, g_opt.url, settings, nullptr, nullptr, this);
    window->AddChildView(view);
    window->Show();
    Log("PDF_WINDOW_SHOWN", SafeUrlForLog(g_opt.url));  // WSKRR-01
    if (g_opt.hold_seconds > 0) {
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(&PdfWindow::Close, CefRefPtr<PdfWindow>(this)),
          g_opt.hold_seconds * 1000);
    }
  }

  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    CefQuitMessageLoop();
  }

 private:
  void Close() {
    if (window_) window_->Close();
  }

  CefRefPtr<PdfClient> client_;
  CefRefPtr<CefWindow> window_;
  IMPLEMENT_REFCOUNTING(PdfWindow);
};

class PdfApp : public CefApp, public CefBrowserProcessHandler {
 public:
  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override {
    return this;
  }

  void OnBeforeCommandLineProcessing(
      const CefString&,
      CefRefPtr<CefCommandLine> command_line) override {
    command_line->AppendSwitchWithValue("use-angle", "swiftshader");
    command_line->AppendSwitch("disable-dev-shm-usage");
    command_line->AppendSwitch("no-first-run");
    // لا disable-extensions: عارض PDF مكوّن امتداد في
    // Chromium، وتعطيل الإضافات يقتل العارض نفسه.
    // تعطيلات Brave الحرفية لميزات PDF الخادمية:
    // PdfSaveToDrive/PdfSaveToDriveSurvey (Drive) —
    // أسماء features في pdf_features.h؛ إن غاب الاسم
    // في بناء ما تجاهله Chromium بلا أثر جانبي.
    command_line->AppendSwitchWithValue(
        "disable-features",
        "PdfSaveToDrive,PdfSaveToDriveSurvey,HttpsFirstMode,"
        "HttpsFirstModeV2,AutomaticHttps");
  }

  void OnContextInitialized() override {
    // إعداد Brave الثنائي -> تفضيل Chromium الفعلي،
    // قبل أي تنقل. فشل الضبط يُعلن ولا يُخفى.
    auto context = CefRequestContext::GetGlobalContext();
    CefRefPtr<CefValue> value = CefValue::Create();
    value->SetBool(g_opt.download_instead_of_open);
    CefString pref_error;
    bool ok = context->SetPreference(
        "plugins.always_open_pdf_externally", value, pref_error);
    CefRefPtr<CefValue> read_back =
        context->GetPreference("plugins.always_open_pdf_externally");
    Log("PDF_PREF",
        std::string("always_open_pdf_externally=") +
            (g_opt.download_instead_of_open ? "true" : "false") +
            " set_ok=" + (ok ? "1" : "0") + " read_back=" +
            (read_back && read_back->GetType() == VTYPE_BOOL
                 ? (read_back->GetBool() ? "true" : "false")
                 : "unreadable"));
    auto* window = new PdfWindow(new PdfClient());
    window->Create();
  }

 private:
  IMPLEMENT_REFCOUNTING(PdfApp);
};

std::string ValueOf(const std::string& arg, const char* key) {
  std::string prefix = std::string(key) + "=";
  return arg.rfind(prefix, 0) == 0 ? arg.substr(prefix.size()) : "";
}

}  // namespace

int main(int argc, char* argv[]) {
  // IMMRRR-01: --version قبل CefExecuteProcess/CefInitialize
  // وبروفايل وشبكة — هوية المجسات تُتحقق بهذا الاستدعاء الآمن.
  for (int i = 1; i < argc; ++i)
    if (argv[i] && std::string(argv[i]) == "--version") {
      std::printf("ONYX RUST pdf CEF host (CEF 158 / Chromium 158)\n");
      std::fflush(stdout);
      return 0;
    }
  CefMainArgs main_args(argc, argv);
  CefRefPtr<PdfApp> app(new PdfApp());
  int exit_code = CefExecuteProcess(main_args, app, nullptr);
  if (exit_code >= 0) return exit_code;

  for (int i = 1; i < argc; ++i) {
    std::string arg = argv[i];
    if (auto v = ValueOf(arg, "--url"); !v.empty()) g_opt.url = v;
    else if (auto v = ValueOf(arg, "--profile-dir"); !v.empty())
      g_opt.profile_dir = v;
    else if (auto v = ValueOf(arg, "--pdf-open"); !v.empty())
      g_opt.download_instead_of_open = (v == "download");
    else if (auto v = ValueOf(arg, "--find"); !v.empty())
      g_opt.find_text = v;
    else if (auto v = ValueOf(arg, "--goto-page"); !v.empty())
      g_opt.goto_page = std::atoi(v.c_str());
    else if (auto v = ValueOf(arg, "--print-pdf"); !v.empty())
      g_opt.print_pdf_path = v;
    else if (auto v = ValueOf(arg, "--download-dir"); !v.empty())
      g_opt.download_dir = v;
    else if (auto v = ValueOf(arg, "--hold-seconds"); !v.empty())
      g_opt.hold_seconds = std::atoi(v.c_str());
    else if (auto v = ValueOf(arg, "--width"); !v.empty())
      g_opt.width = std::atoi(v.c_str());
    else if (auto v = ValueOf(arg, "--height"); !v.empty())
      g_opt.height = std::atoi(v.c_str());
  }
  if (g_opt.url.empty()) {
    std::fprintf(stderr, "usage: onyx-pdf --url=<pdf-url> [--pdf-open=open|download]\n");
    return 2;
  }
  if (g_opt.profile_dir.empty()) {
    const char* home = std::getenv("HOME");
    g_opt.profile_dir =
        std::string(home ? home : "/tmp") + "/.cache/onyx-pdf-profile";
  }

  onyx_sandbox::Mode sandbox = onyx_sandbox::Decide(argc, argv);
  if (sandbox == onyx_sandbox::Mode::kRejectedDistribution) {
    Log("SANDBOX_GATE_REJECTED", "distribution refuses no-sandbox");
    return 2;
  }
  CefSettings settings;
  settings.no_sandbox =
      sandbox == onyx_sandbox::Mode::kDisabledExplicitLocal;
  Log("SANDBOX", settings.no_sandbox ? "disabled-explicit-local" : "enabled");
  std::error_code ec;
  std::filesystem::create_directories(g_opt.profile_dir + "/cef-cache", ec);
  CefString(&settings.cache_path) = g_opt.profile_dir + "/cef-cache";
  CefString(&settings.locale) = "ar-EG";
  if (!CefInitialize(main_args, settings, app, nullptr)) {
    Log("PDF_CEF_INIT", "FAILED");
    return 1;
  }
  CefRunMessageLoop();
  CefShutdown();
  Log("PDF_EXIT", "clean");
  return 0;
}
