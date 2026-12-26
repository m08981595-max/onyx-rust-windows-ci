// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: سجل/روابط/مجلدات خاصة/بروفايل/رمز حارس العامل

#include "stage7_host.h"
#include <cctype>  // WSKR-03 SafeUrlForLog
#include <random>
#ifndef _WIN32
#include <sys/wait.h>
#endif

double ElapsedMs() {
  return std::chrono::duration<double, std::milli>(
             std::chrono::steady_clock::now() - g_t0)
      .count();
}
void Log(const char* tag, const std::string& msg) {
  std::printf("[%9.1f ms] %s %s\n", ElapsedMs(), tag, msg.c_str());
  std::fflush(stdout);
}
// S7-03/S7-04: لا أسرار ولا HTML داخلي في السجل أبدًا:
// data: بلا جسم، وquery/fragment وuserinfo تُنزع من كل رابط.
std::string StripQuery(const std::string& url) {
  size_t cut = url.find_first_of("?#");
  return cut == std::string::npos ? url : url.substr(0, cut);
}
// TABR-01: اعتماد مضمّن (userinfo) لا يُحفظ على القرص
// أبدًا — جلسة/تاريخ/إشارات/سجل تنقل/تنزيلات. كان
// يُنزع من إدخالات السجل وحدها ويبقى حرفيًا في سطر
// التبويب بـsession.txt والتاريخ (مراجعة TABSTATE).
// النزع لأي مخطط بسلطة (://) و@ قبل أول / أو ? أو #.
std::string StripUserinfo(const std::string& url) {
  size_t scheme = url.find("://");
  if (scheme == std::string::npos) return url;
  size_t auth = scheme + 3;
  size_t end = url.find_first_of("/?#", auth);
  size_t at = end == std::string::npos
                  ? url.rfind('@')
                  : (end > auth ? url.rfind('@', end - 1)
                                : std::string::npos);
  if (at != std::string::npos && at >= auth)
    return url.substr(0, auth) + url.substr(at + 1);
  return url;
}
// MERGE-04: استعلام بحث ONYX المحلي يظهر في شريط العنوان
// وتبويبه كـBrave، وحده دون أي بارامتر آخر؛ بقية query
// الأفعال الداخلية تُنزع كما هي (S7-03 أسرار).
std::string SafeInternalTabUrl(const std::string& url) {
  const std::string prefix = "onyx://search?";
  if (url.rfind(prefix, 0) == 0) {
    std::string query = url.substr(prefix.size());
    size_t pos = 0;
    while (pos <= query.size()) {
      size_t amp = query.find('&', pos);
      std::string pair = query.substr(
          pos, amp == std::string::npos ? std::string::npos : amp - pos);
      if (pair.rfind("q=", 0) == 0)
        return "onyx://search?" + pair;
      if (amp == std::string::npos) break;
      pos = amp + 1;
    }
  }
  return StripQuery(url);
}
// FIX-A: بحث صريح (NTP/onyx://search?q=) يذهب لمحرك
// البحث المختار في البروفايل وحده — لا Leo ولا صفحة
// بحث داخلية/مؤقتة. بلا اختيار: فارغ والمستدعي يعرض
// سؤال اختيار المحرك. الاستعلام يُرمَّز هنا مرة واحدة.
std::string ChosenSearchUrl(const std::string& query) {
  if (g_profile.search_engine.empty() || query.empty()) return "";
  return g_profile.SearchAction() + "?q=" + UrlEncode(query);
}
std::string SafeUrlForLog(const std::string& url) {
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

// C6-PRIV (REV3-01): mkdtemp وحده يرفض الموجود/المزروع ويعطي
// 0700؛ نتحقق صراحة (مجلد حقيقي لا رابط، مالكه نحن، 0700
// بالضبط) وإلا فشل مغلق: لا fallback لبروفايل العادية أبدًا.
// جذر مجلدات خاصة: /tmp افتراضيًا. ONYX_PRIVATE_TMP_ROOT
// يعزل تشغيلات اختبار متوازية (تنظيف البقايا عالمي في
// الجذر الواحد فكان إقلاع فريق آخر يمسح بقايا مجس HARD-06
// قبل فحصها). لا يُقبل إلا مطلقًا موجودًا مملوكًا لنا
// 0700 وليس رابطًا؛ غير ذلك /tmp كما كان.
static std::string PrivateTmpRoot() {
#ifdef _WIN32
  if (const char* env = std::getenv("ONYX_PRIVATE_TMP_ROOT");
      env && *env) {
    std::error_code ec;
    std::string root = onyx_win::NormalizeSlashes(env);
    if (std::filesystem::is_directory(root, ec) &&
        !std::filesystem::is_symlink(root, ec))
      return root;
    Log("PRIVATE_TMP_ROOT_REJECTED", "invalid-root-fallback-temp");
  }
  return onyx_win::TempRoot();
#else
  const char* env = std::getenv("ONYX_PRIVATE_TMP_ROOT");
  if (env && env[0] == '/') {
    struct stat st {};
    if (lstat(env, &st) == 0 && S_ISDIR(st.st_mode) &&
        st.st_uid == geteuid() && (st.st_mode & 0777) == 0700)
      return env;
    Log("PRIVATE_TMP_ROOT_REJECTED", "invalid-root-fallback-tmp");
  }
  return "/tmp";
#endif
}
std::string PrivateTemplate(const char* leaf) {
  return PrivateTmpRoot() + "/" + leaf;
}
bool MakePrivateTempDir(const std::string& tmpl_literal,
                               std::string* out) {
  out->clear();
  std::string tmpl = tmpl_literal;
  errno = 0;
  char* made = mkdtemp(tmpl.data());
  if (!made) {
    int e = errno;
    Log("PRIVATE_DIR_FAILED", std::string("mkdtemp: ") + std::strerror(e));
    return false;
  }
  struct stat st {};
#ifdef _WIN32
  // ACL مجلد %TEMP% للمستخدم يحكم؛ لا بتات 0700 على Windows.
  bool ok = lstat(made, &st) == 0 && S_ISDIR(st.st_mode) &&
            !std::filesystem::is_symlink(made);
#else
  bool ok = chmod(made, 0700) == 0 && lstat(made, &st) == 0 &&
            S_ISDIR(st.st_mode) && st.st_uid == geteuid() &&
            (st.st_mode & 0777) == 0700;
#endif
  if (!ok) {
    int e = errno;
    Log("PRIVATE_DIR_FAILED",
        std::string("verify0700: ") + std::strerror(e));
    rmdir(made);  // فارغ أُنشئ للتو؛ rmdir لا يمسح هدف رابط
    return false;
  }
  *out = made;
  return true;
}
// حذف شجرة خاصة بلا اتباع روابط أبدًا: كل خطوة openat/unlinkat
// نسبة لمجلد مفتوح O_NOFOLLOW، والرابط يُحذف نفسه لا هدفه،
// ولو بُدّل مجلد برابط بين الفحص والفتح يُحذف الرابط وحده.
#ifndef _WIN32
static bool RemoveTreeContents(int dir_fd, int depth) {
  if (depth > 64) return false;
  bool ok = true;
  for (int pass = 0; pass < 4; ++pass) {
    int dup_fd = dup(dir_fd);
    if (dup_fd < 0) return false;
    DIR* dir = fdopendir(dup_fd);
    if (!dir) {
      close(dup_fd);
      return false;
    }
    std::vector<std::string> names;
    while (auto* ent = readdir(dir)) {
      std::string name = ent->d_name;
      if (name != "." && name != "..") names.push_back(name);
    }
    closedir(dir);
    if (names.empty()) return ok;
    bool progress = false;
    for (const std::string& name : names) {
      struct stat st {};
      if (fstatat(dir_fd, name.c_str(), &st, AT_SYMLINK_NOFOLLOW) != 0) {
        if (errno == ENOENT) progress = true;
        else ok = false;
        continue;
      }
      if (S_ISDIR(st.st_mode)) {
        int child = openat(dir_fd, name.c_str(),
                           O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
        if (child >= 0) {
          if (!RemoveTreeContents(child, depth + 1)) ok = false;
          close(child);
          if (unlinkat(dir_fd, name.c_str(), AT_REMOVEDIR) == 0 ||
              errno == ENOENT)
            progress = true;
          else
            ok = false;
        } else if (errno == ELOOP || errno == ENOTDIR) {
          if (unlinkat(dir_fd, name.c_str(), 0) == 0 || errno == ENOENT)
            progress = true;
          else
            ok = false;
        } else {
          ok = false;
        }
      } else if (unlinkat(dir_fd, name.c_str(), 0) == 0 ||
                 errno == ENOENT) {
        progress = true;
      } else {
        ok = false;
      }
    }
    if (!progress) return false;
  }
  return false;
}
#endif  // !_WIN32
bool RemovePrivateTree(const std::string& path) {
  std::string prefix = PrivateTmpRoot() + "/onyx-private-";
#ifdef _WIN32
  // حذف شجرة خاصة بلا اتباع روابط: رفض رابط الجذر نفسه،
  // وfilesystem::remove_all لا يتبع روابط المجلدات الداخلية
  // إلى أهدافها (يحذف الرابط). البادئة كما Linux بالضبط.
  if (path.rfind(prefix, 0) != 0 ||
      path.find('/', prefix.size()) != std::string::npos) {
    Log("PRIVATE_DIR_REMOVE_REJECTED", "unexpected-path");
    return false;
  }
  std::error_code ec;
  if (!std::filesystem::exists(path, ec)) return true;
  if (std::filesystem::is_symlink(path, ec) ||
      !std::filesystem::is_directory(path, ec)) {
    Log("PRIVATE_DIR_REMOVE_REJECTED", "not-owned-dir");
    return false;
  }
  std::filesystem::remove_all(path, ec);
  bool ok = !ec && !std::filesystem::exists(path, ec);
  if (!ok) Log("PRIVATE_DIR_REMOVE_FAILED", "contents-or-race");
  return ok;
#else
  bool known = path.rfind(prefix, 0) == 0;
  if (!known ||
      path.find('/', prefix.size()) != std::string::npos) {
    Log("PRIVATE_DIR_REMOVE_REJECTED", "unexpected-path");
    return false;
  }
  int fd = open(path.c_str(), O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
  if (fd < 0) return errno == ENOENT;
  struct stat st {};
  bool ok = fstat(fd, &st) == 0 && S_ISDIR(st.st_mode) &&
            st.st_uid == geteuid();
  if (!ok) {
    close(fd);
    Log("PRIVATE_DIR_REMOVE_REJECTED", "not-owned-dir");
    return false;
  }
  ok = RemoveTreeContents(fd, 0);
  struct stat lst {};
  if (ok && (lstat(path.c_str(), &lst) != 0 || lst.st_ino != st.st_ino ||
             lst.st_dev != st.st_dev || !S_ISDIR(lst.st_mode)))
    ok = false;
  close(fd);
  if (ok && rmdir(path.c_str()) != 0 && errno != ENOENT) ok = false;
  if (!ok) Log("PRIVATE_DIR_REMOVE_FAILED", "contents-or-race");
  return ok;
#endif
}
// HARD-06/CLOSE-09: مجلدات خاصة تحمل هوية مالكها
// (pid + زمن بدء العملية من /proc/<pid>/stat حقل 22)؛
// إعادة استعمال pid لعملية أخرى لا تُبقي البقايا،
// وowner.pid مزروع برقم حي بلا زمن بدء مطابق لا يمنع
// التنظيف بعد سقف عمر ساعة. بلا pid تُمحى بعد 10 دقائق.
long long ProcessStartTime(long long pid) {
#ifdef _WIN32
  HANDLE proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE,
                            static_cast<DWORD>(pid));
  if (!proc) return -1;
  FILETIME created{}, exited{}, kernel{}, user{};
  bool ok = GetProcessTimes(proc, &created, &exited, &kernel, &user);
  CloseHandle(proc);
  if (!ok) return -1;
  return (static_cast<long long>(created.dwHighDateTime) << 32) |
         created.dwLowDateTime;
#else
  std::ifstream in("/proc/" + std::to_string(pid) + "/stat");
  std::string stat;
  if (!std::getline(in, stat)) return -1;
  size_t close_paren = stat.rfind(')');
  if (close_paren == std::string::npos) return -1;
  std::istringstream rest(stat.substr(close_paren + 2));
  std::string field;
  // الحقول بعد comm تبدأ من 3؛ زمن البدء حقل 22 أي
  // العنصر 20 في الباقي.
  for (int i = 0; i < 20; ++i) {
    if (!(rest >> field)) return -1;
  }
  try {
    return std::stoll(field);
  } catch (...) {
    return -1;
  }
#endif
}
void WritePrivateOwnerPid(const std::string& dir) {
  if (dir.empty()) return;
  int fd = open((dir + "/owner.pid").c_str(),
                O_WRONLY | O_CREAT | O_TRUNC | O_NOFOLLOW, 0600);
  if (fd < 0) return;
  std::string owner =
      std::to_string(static_cast<long long>(getpid())) + " " +
      std::to_string(ProcessStartTime(getpid()));
  long long written = write(fd, owner.data(), owner.size());
  (void)written;
  close(fd);
}
void CleanupPrivateLeftovers() {
  std::error_code ec;
  int removed = 0;
  std::string prefix = PrivateTmpRoot() + "/onyx-private-";
  for (auto& entry :
       std::filesystem::directory_iterator(PrivateTmpRoot(), ec)) {
    std::string path = entry.path().string();
    if (path.rfind(prefix, 0) != 0) continue;
    if (!entry.is_directory(ec) || entry.is_symlink(ec)) continue;
    bool alive = false;
    {
      std::ifstream in(path + "/owner.pid");
      long long pid = 0;
      long long start = -1;
      auto mtime = entry.last_write_time(ec);
      auto age = std::filesystem::file_time_type::clock::now() - mtime;
      if (in >> pid && pid > 0) {
        bool pid_alive =
            kill(pid, 0) == 0 || errno == EPERM;
        if (in >> start && start > 0) {
          alive = pid_alive && ProcessStartTime(pid) == start;
        } else {
          // صيغة قديمة برقم فقط: سقف عمر ساعة مهما كان.
          alive = pid_alive && !ec && age < std::chrono::minutes(60);
        }
      } else {
        alive = !ec && age < std::chrono::minutes(10);
      }
    }
    if (!alive && RemovePrivateTree(path)) ++removed;
  }
  if (removed > 0)
    Log("PRIVATE_LEFT_OVERS_REMOVED", std::to_string(removed));
}
// كتابة ملف جلسة 0600 منذ الإنشاء باسم مؤقت فريد (mkstemp،
// لا اتباع رابط مزروع) ثم rename يستبدل الرابط نفسه لا هدفه.
bool WriteFile0600Atomic(const std::string& path,
                                const std::string& content) {
  std::string parent =
      std::filesystem::path(path).parent_path().string();
  if (parent.empty()) parent = ".";
  std::error_code ec;
  std::filesystem::create_directories(parent, ec);
  std::string tmpl = parent + "/.onyx-session-XXXXXX";
  int fd = mkstemp(tmpl.data());
  if (fd < 0) return false;
  bool ok = fchmod(fd, 0600) == 0;
  size_t off = 0;
  while (ok && off < content.size()) {
    long long n = write(fd, content.data() + off, content.size() - off);
    if (n < 0 && errno == EINTR) continue;
    if (n <= 0) ok = false;
    else off += static_cast<size_t>(n);
  }
  if (close(fd) != 0) ok = false;
  if (ok && rename(tmpl.c_str(), path.c_str()) != 0) ok = false;
  if (!ok) unlink(tmpl.c_str());
  return ok;
}
bool AppendFile0600(const std::string& path,
                           const std::string& content) {
  int fd = open(path.c_str(),
                O_WRONLY | O_CREAT | O_APPEND | O_NOFOLLOW | O_CLOEXEC,
                0600);
  if (fd < 0) return false;
  bool ok = fchmod(fd, 0600) == 0;
  size_t off = 0;
  while (ok && off < content.size()) {
    long long n = write(fd, content.data() + off, content.size() - off);
    if (n < 0 && errno == EINTR) continue;
    if (n <= 0) ok = false;
    else off += static_cast<size_t>(n);
  }
  if (close(fd) != 0) ok = false;
  return ok;
}
void WriteUpdateStatus(const std::string& state,
                              const std::string& detail) {
  if (g_profile_dir.empty()) return;
  std::ofstream out(g_profile_dir + "/update-status.txt",
                    std::ios::trunc);
  out << "state=" << state << "\n" << detail << "\n";
}
// CUSR-01 جذرًا: خط أساس أسطر unknown عند التحميل/
// آخر حفظ. دمج القرص يأخذ كتابة خارجية (Rust) فقط إن
// تغيرت عن الأساس ولم يغيرها المضيف في الذاكرة؛ تغيير
// المضيف الحالي يغلب دائمًا فلا يُلغى انتقال ثانٍ
// صامتًا لأي مفتاح (sidebar_mode/theme/profile_*/
// spellcheck/pdf…) لا الشريط وحده.
static std::map<std::string, std::string> g_unknown_baseline;
static bool g_unknown_baseline_ready = false;
void NoteProfileBaseline() {
  g_unknown_baseline.clear();
  for (auto& u : g_profile.unknown_lines)
    g_unknown_baseline[u.substr(0, u.find('='))] = u;
  g_unknown_baseline_ready = true;
}
void SaveProfileNow() {
  if (g_profile_dir.empty()) return;
  if (!g_unknown_baseline_ready) NoteProfileBaseline();
  // TEAM9: كتابات prefs من Rust (Widevine/ثابت الخاص)
  // في profile.txt بعد تحميل المضيف لا يدهسها حفظه:
  // أسطر مجهولة على القرص تُدمج قبل الحفظ بقاعدة
  // الأساس أعلاه.
  {
    std::ifstream in(g_profile_dir + "/profile.txt");
    std::string line;
    std::map<std::string, std::string> disk;
    while (std::getline(in, line)) {
      if (line.empty()) continue;
      disk[line.substr(0, line.find('='))] = line;
    }
    for (auto& kv : disk) {
      const std::string& key = kv.first;
      line = kv.second;
      bool known = false;
      auto base = g_unknown_baseline.find(key);
      bool disk_changed =
          base == g_unknown_baseline.end() || base->second != line;
      for (auto& u : g_profile.unknown_lines)
        if (u.substr(0, u.find('=')) == key) {
          bool host_changed =
              base == g_unknown_baseline.end() || base->second != u;
          if (disk_changed && !host_changed) u = line;
          known = true;
        }
      // مفاتيح المضيف المعروفة تُكتب من حالته هو؛
      // المجهول وحده يُدمج إن لم يكن عندنا.
      static const char* kKnown[] = {
          "version", "language", "search_engine", "bookmarks_bar",
          "show_shields_stats", "show_clock", "clock_format",
          "show_rewards", "show_background_image", "show_search_box",
          "hide_all_widgets", "background_color", "background_type",
          "custom_background", "custom_background_list",
          "custom_background_random", "ntp_shows",
          "homepage_url", "homepage_is_newtabpage",
          "show_home_button",
          "background_index",
          "ntp_views", "ads_blocked", "trackers_blocked",
          "https_upgrades", "bandwidth_saved_bytes", "download_dir",
          "shields_enabled_default", "gpc_enabled",
          "brave.history.retention_days", "history_retention_days",
          "startup", "bookmarks_bar_always", "vertical_tabs",
          "vertical_collapsed", "sidebar_on", "sidebar_mode",
          "appearance_mode",
          // MTRR-03: مفتاح wide معروف للمضيف؛ غيابه هنا
          // كان يدمجه كمجهول فيزدوج ويبعث قيمة قديمة.
          "brave.location_bar_is_wide", "location_bar_is_wide",
          "ask_download_path",
          "show_shortcuts", "shortcuts_mode", "blocked_shortcut",
          "suspend_idle_minutes", "shortcut", "site"};
      for (auto* k : kKnown)
        if (key == k) known = true;
      if (!known) {
        // مفتاح جديد على القرص وحده = كتابة خارجية تُدمج؛
        // مفتاح حذفه المضيف من الذاكرة عمدًا لا يبعث.
        auto base = g_unknown_baseline.find(key);
        if (base == g_unknown_baseline.end())
          g_profile.unknown_lines.push_back(line);
      }
    }
    // حذف خارجي: في الأساس والذاكرة كما هو، وغائب عن
    // القرص = حذفته كتابة خارجية فيُحذف؛ تغيير مضيف
    // قائم لا يُحذف.
    g_profile.unknown_lines.erase(
        std::remove_if(
            g_profile.unknown_lines.begin(),
            g_profile.unknown_lines.end(),
            [&](const std::string& u) {
              std::string key = u.substr(0, u.find('='));
              auto base = g_unknown_baseline.find(key);
              return base != g_unknown_baseline.end() &&
                     base->second == u && !disk.count(key);
            }),
        g_profile.unknown_lines.end());
  }
  onyx::SaveProfile(g_profile_dir, g_profile);
  NoteProfileBaseline();
}
// فلاتر مستخدم مجلد بعينه (TF-04): خاصة تقرأ
// filters.txt بروفايلها المؤقت لا العادية، فيتطابق
// حجب الطلبات مع حقن العارض. كاش لكل مسار بمفتاح
// (mtime+حجم): لا قراءة قرص مع كل طلب (S23-08).
std::string CustomFiltersTextFor(const std::string& dir) {
  // يُستدعى من خيوط IO/fetch/عارض متوازية؛ الكاش بلا
  // قفل كان سباق بيانات على std::map. القفل لحظي
  // حول الكاش وحده، وقراءة القرص عند تغيّر الملف فقط.
  static std::mutex cache_mutex;
  std::lock_guard<std::mutex> lock(cache_mutex);
  static std::map<std::string, std::pair<std::string, std::string>> cache;
  std::string path = dir + "/filters.txt";
  std::error_code ec;
  auto mtime = std::filesystem::last_write_time(path, ec);
  auto size = std::filesystem::file_size(path, ec);
  std::string key = ec ? "none"
                       : std::to_string(mtime.time_since_epoch().count()) +
                             ":" + std::to_string(size);
  auto it = cache.find(path);
  if (it != cache.end() && it->second.first == key) return it->second.second;
  std::ifstream in(path);
  std::string text = in ? std::string((std::istreambuf_iterator<char>(in)),
                                      std::istreambuf_iterator<char>())
                        : "";
  // سقف كاش: مسارات بروفايلات خاصة ميتة لا تتراكم.
  if (cache.size() > 8) cache.clear();
  cache[path] = {key, text};
  return text;
}

// TEAM15-HOST/TEAM16: رمز قرار عامل مشترك
// (websocket وfetch/XHR).
// طلبات العامل المشترك كلها (XHR/fetch/ws) تتجاوز
// معالجي موارد CEF عميلًا وسياقًا (مقاس حيًا:
// fetch محجوب القاعدة وصل الخادم بلا BLOCKED،
// ونقطة قرار XHR وصلته برمزها)، فلا قناة شبكية
// للمضيف منه. القناة الحقيقية الباقية Broadcast-
// Channel نفس الأصل بين حارس سكربت العامل
// المسبوق وحارس عارض الصفحة المنشئة: الحارس
// المسبوق يطلب القرار، وحارس الصفحة يرد بقرار
// Rust المتزامن نفسه (onyx_shields_decide_full
// نوع websocket) فيُعدّ ويُسجَّل كحجب صفحة.
// اسم القناة والرسائل برمز عشوائي 128 بت لكل
// مجلد بروفايل/خاصة في العملية، يُكتب ملفًا 0600
// في المجلد قبل أي صفحة فيقرأه حارس العارض عند
// حقنه ويضمّنه سبق العامل؛ كود الموقع لا يعرفه
// فلا يزوّر ردًا ولا يفتح oracle. لا صفحة مستمعة
// (أُغلقت/عُطّلت Shields بعد بدء العامل) مهلة
// الحارس فشل مغلق معلن.
std::string EnsureWsDecideToken(const std::string& dir) {
  static std::mutex mutex;
  static std::map<std::string, std::string> tokens;
  std::lock_guard<std::mutex> lock(mutex);
  auto it = tokens.find(dir);
  if (it != tokens.end()) return it->second;
  static std::atomic<unsigned long long> counter{0};
  unsigned long long seed =
      std::chrono::steady_clock::now().time_since_epoch().count() ^
      (static_cast<unsigned long long>(getpid()) << 32) ^
      (++counter * 0x9e3779b97f4a7c15ULL);
  char hex[40];
  std::snprintf(hex, sizeof(hex), "%016llx%016llx",
                static_cast<unsigned long long>(seed),
                static_cast<unsigned long long>(
                    seed * 0xbf58476d1ce4e5b9ULL));
  std::string token(hex);
  std::string path = dir + "/ws-decide-token.txt";
  {
    std::ofstream out(path, std::ios::trunc);
    out << token << "\n";
  }
  std::error_code ec;
  std::filesystem::permissions(
      path,
      std::filesystem::perms::owner_read |
          std::filesystem::perms::owner_write,
      std::filesystem::perm_options::replace, ec);
  tokens[dir] = token;
  return token;
}
// موجة 15ب: token جلسة farbling يولّده مضيف عملية
// المتصفح مرة واحدة للنوافذ العادية (فيسري على كل
// عمليات العارض والتبويبات بلا تبدل بتبدل العارض)،
// وجديدًا لكل نافذة خاصة (جلسة خاصة منفصلة كما
// Brave). 128 بت من random_device النظام؛ فشله
// (استثناء/صفر) يرجع لخلط زمن/عملية/عداد — الغرض
// كسر ثبات التشويش عبر الجلسات لا سرّ تشفيري،
// ولا يُكتب على القرص ولا يُسجَّل.
std::string FarblingSessionToken(bool private_window) {
  static std::mutex mutex;
  static std::string normal_token;
  auto generate = []() {
    unsigned long long hi = 0, lo = 0;
    try {
      std::random_device rd;
      hi = (static_cast<unsigned long long>(rd()) << 32) | rd();
      lo = (static_cast<unsigned long long>(rd()) << 32) | rd();
    } catch (...) {
      hi = lo = 0;
    }
    if (hi == 0 && lo == 0) {
      static std::atomic<unsigned long long> counter{0};
      unsigned long long seed =
          std::chrono::steady_clock::now().time_since_epoch().count() ^
          (static_cast<unsigned long long>(getpid()) << 32) ^
          (++counter * 0x9e3779b97f4a7c15ULL);
      hi = seed;
      lo = seed * 0xbf58476d1ce4e5b9ULL;
      if (hi == 0 && lo == 0) lo = 1;
    }
    char hex[40];
    std::snprintf(hex, sizeof(hex), "%016llx%016llx",
                  static_cast<unsigned long long>(hi),
                  static_cast<unsigned long long>(lo));
    return std::string(hex);
  };
  if (private_window) return generate();
  std::lock_guard<std::mutex> lock(mutex);
  if (normal_token.empty()) normal_token = generate();
  return normal_token;
}
std::string ReadWsDecideToken(const std::string& dir) {
  std::ifstream in(dir + "/ws-decide-token.txt");
  std::string token;
  if (in) std::getline(in, token);
  if (token.size() != 32 ||
      token.find_first_not_of("0123456789abcdef") !=
          std::string::npos)
    return "";
  return token;
}
// حارس عامل مشترك المسبوق لسكربته (TEAM15 websocket،
// TEAM16 fetch/XHR): قرار غير متزامن عبر
// BroadcastChannel لحارس عارض الصفحة المنشئة، والقرار
// نفسه من Rust (onyx_shields_decide_full بنوع
// xmlhttprequest كما kXhr عند Brave لطلبات fetch/XHR
// من أي سياق، وطريقة الطلب الحقيقية) ببروفايل نافذة
// الصفحة ومجلد خاصتها وفلاترها. المحجوب fetch يرفض
// TypeError وXHR خطأ status=0/readyState=4 بلا وصول
// للخادم، وredirect يُخدم جسمه المحلي، وremoveparam
// يعيد كتابة الرابط، والشرعي يمر بالأصلي حرفيًا.
// لا قناة/لا مستمع/مهلة 15ث = فشل مغلق. XHR متزامن
// لا قناة قرار متزامنة له فيفشل مغلقًا NetworkError
// (كان ممر هرب مقاسًا في TEAM15). غير http/https
// (data:/blob:) خارج adblock فيمر أصليًا.
std::string SharedWorkerGuardPrelude(const std::string& token) {
  std::string js = R"JS(;/*onyx-shared-worker-guard*/(function(){try{
if(self.__onyxSharedGuard)return;
Object.defineProperty(self,'__onyxSharedGuard',{value:1});
var TOKEN='__TOKEN__';
var bc=null;try{bc=new BroadcastChannel('onyx-ws-decide-'+TOKEN);}catch(e){}
var pending={},seq=0;
if(bc)bc.onmessage=function(e){
  var d=e.data;if(!d||d.t!==TOKEN||!d.id)return;
  var f=pending[d.id];if(f){delete pending[d.id];f(d);}
};
function requestDecide(url,type,method,cb){
  var id='s'+(++seq)+'-'+Math.floor(Math.random()*1e15).toString(36)+
         Math.floor(Math.random()*1e15).toString(36);
  var timer=setTimeout(function(){
    if(pending[id]){delete pending[id];cb({blocked:1});}
  },15000);
  pending[id]=function(d){clearTimeout(timer);cb(d||{blocked:1});};
  try{
    if(!bc)throw new Error('no-channel');
    bc.postMessage({t:TOKEN,id:id,url:url,type:type,method:method});
  }catch(e){
    if(pending[id]){delete pending[id];clearTimeout(timer);
      cb({blocked:1});}
  }
}
var NativeWS=self.WebSocket;
if(NativeWS){
function Guarded(url,protocols){
  var abs=null;
  try{abs=new URL(String(url),location.href).href;}catch(e){}
  if(!abs||!/^wss?:/i.test(abs)){
    return protocols===undefined?new NativeWS(url)
                                 :new NativeWS(url,protocols);
  }
  var me=this;
  this.url=abs;this.readyState=0;this.extensions='';
  this.protocol='';this.binaryType='blob';
  this._queue=[];this._queuedBytes=0;
  this._real=null;this._closePending=null;this._decided=false;
  requestDecide(abs,'websocket','GET',function(d){
    if(me._decided)return;me._decided=true;
    if(d.blocked||me._closePending){me._fail();return;}
    var real;
    try{
      real=protocols===undefined?new NativeWS(url)
                                :new NativeWS(url,protocols);
    }catch(e){me._fail();return;}
    me._real=real;me.url=real.url;
    try{real.binaryType=me.binaryType;}catch(e){}
    real.onopen=function(){
      me.readyState=1;me.protocol=real.protocol;
      me.extensions=real.extensions;
      var q=me._queue;me._queue=[];me._queuedBytes=0;
      for(var i=0;i<q.length;i++){try{real.send(q[i]);}catch(e){}}
      me._fire(new Event('open'));
    };
    real.onmessage=function(e){
      var ev;
      try{ev=new MessageEvent('message',{data:e.data,
        origin:e.origin,lastEventId:e.lastEventId});}
      catch(err){ev=e;}
      me._fire(ev);
    };
    real.onerror=function(){me._fire(new Event('error'));};
    real.onclose=function(e){
      me.readyState=3;
      var ev;
      try{ev=new CloseEvent('close',{code:e.code,
        reason:e.reason,wasClean:e.wasClean});}
      catch(err){ev=e;}
      me._fire(ev);
    };
  });
}
Guarded.prototype=Object.create(EventTarget.prototype);
Guarded.prototype.constructor=Guarded;
Guarded.prototype._fail=function(){
  if(this.readyState===3)return;
  this.readyState=3;this._queue=[];this._queuedBytes=0;
  this._fire(new Event('error'));
  var ev;
  try{ev=new CloseEvent('close',{code:1006,wasClean:false});}
  catch(e){ev=new Event('close');}
  this._fire(ev);
};
Guarded.prototype._fire=function(ev){
  var h=this['on'+ev.type];
  if(typeof h==='function'){try{h.call(this,ev);}catch(e){}}
  try{this.dispatchEvent(ev);}catch(e){}
};
Guarded.prototype.send=function(data){
  if(this.readyState===1&&this._real){this._real.send(data);return;}
  if(this.readyState===0){
    this._queue.push(data);
    this._queuedBytes+=typeof data==='string'?data.length:
      (data&&data.byteLength)||(data&&data.size)||0;
    return;
  }
  throw new DOMException('WebSocket is not open','InvalidStateError');
};
Guarded.prototype.close=function(code,reason){
  if(this.readyState===3)return;
  if(this._real){this.readyState=2;this._real.close(code,reason);}
  else{this._closePending=[code,reason];this.readyState=2;}
};
Object.defineProperty(Guarded.prototype,'bufferedAmount',{
  get:function(){
    return this._queuedBytes+
      (this._real?this._real.bufferedAmount:0);
  }});
['CONNECTING','OPEN','CLOSING','CLOSED'].forEach(function(k,i){
  Guarded[k]=i;Guarded.prototype[k]=i;
});
self.WebSocket=Guarded;
}
// TEAM16: fetch — القرار قبل أي إرسال؛ الشرعي بالأصلي
// وبوسائطه حرفيًا، والمحجوب رفض TypeError كحجب شبكة،
// وredirect استجابة محلية بجسم Rust، وremoveparam
// رابط معاد كتابته (Request يعاد بناؤه به).
var NativeFetch=self.fetch;
if(NativeFetch){
  var guardedFetch=function(input,init){
    var rawUrl,method='GET',signal=null,isRequest=false;
    try{
      if(input&&typeof input==='object'&&'url' in input){
        isRequest=true;rawUrl=input.url;
        method=input.method||'GET';signal=input.signal||null;
      }else rawUrl=String(input);
      if(init){
        if(init.method)method=init.method;
        if(init.signal)signal=init.signal;
      }
    }catch(e){return NativeFetch.call(self,input,init);}
    var abs=null;
    try{abs=new URL(rawUrl,location.href).href;}catch(e){}
    if(!abs||!/^https?:/i.test(abs)||(signal&&signal.aborted))
      return NativeFetch.call(self,input,init);
    method=String(method).toUpperCase();
    return new Promise(function(resolve,reject){
      var settled=false;
      if(signal&&signal.addEventListener){
        signal.addEventListener('abort',function(){
          if(settled)return;settled=true;
          reject(signal.reason||
            new DOMException('The operation was aborted','AbortError'));
        },{once:true});
      }
      requestDecide(abs,'xmlhttprequest',method,function(d){
        if(settled)return;settled=true;
        if(d.blocked){reject(new TypeError('Failed to fetch'));return;}
        try{
          if(d.redirectBody!==undefined&&d.redirectBody!==null){
            resolve(new Response(d.redirectBody,{
              status:200,statusText:'OK',
              headers:{'Content-Type':
                d.redirectMime||'application/octet-stream',
                'Cache-Control':'no-store'}}));
            return;
          }
          if(d.rewrite&&d.rewrite!==abs){
            if(isRequest)
              resolve(NativeFetch.call(self,
                new Request(d.rewrite,input),init));
            else
              resolve(NativeFetch.call(self,d.rewrite,init));
            return;
          }
          resolve(NativeFetch.call(self,input,init));
        }catch(e){reject(e);}
      });
    });
  };
  try{Object.defineProperty(guardedFetch,'name',{value:'fetch'});}
  catch(e){}
  try{
    Object.defineProperty(self,'fetch',{value:guardedFetch,
      writable:true,configurable:true});
  }catch(e){self.fetch=guardedFetch;}
}
// TEAM16: XHR — وكيل Proxy فوق الأصلي: الشرعي كله
// أصلي (خصائص/أحداث/ترويسات)، والمحجوب/redirect
// حالة اصطناعية readyState=4 يراها المعالج عبر
// this والهدف معًا، وremoveparam إعادة فتح بالرابط
// الجديد مع إعادة ترويسات المستخدم وoverrideMimeType.
var NativeXHR=self.XMLHttpRequest;
if(NativeXHR){
  function GuardedXHR(){
    var xhr=new NativeXHR();
    var st={method:'GET',url:'',async:true,openArgs:null,headers:[],
      mimeOverride:null,pending:false,aborted:false,synth:null,
      handlers:{},listeners:[]};
    var proxy;
    function retarget(e){
      try{Object.defineProperty(e,'target',{value:proxy});}catch(err){}
      try{Object.defineProperty(e,'currentTarget',
        {value:proxy});}catch(err){}
      return e;
    }
    function fire(type){
      var ev;
      try{ev=new ProgressEvent(type);}catch(e){ev=new Event(type);}
      xhr.dispatchEvent(ev);
    }
    function finishSynth(kind){
      fire('loadstart');fire('readystatechange');
      fire(kind);fire('loadend');
    }
    function synthResponse(){
      var s=st.synth,rt='';
      try{rt=xhr.responseType||'';}catch(e){}
      if(s.status===0)
        return rt==='arraybuffer'?new ArrayBuffer(0):
          rt==='blob'?new Blob([]):rt==='json'?null:'';
      if(rt==='arraybuffer')return s.body;
      if(rt==='blob')return new Blob([s.body],{type:s.mime||''});
      if(rt==='json'){
        try{return JSON.parse(s.text);}catch(e){return null;}
      }
      if(rt==='document')return null;
      return s.text;
    }
    proxy=new Proxy(xhr,{
      get:function(t,p){
        if(st.synth){
          if(p==='readyState')return 4;
          if(p==='status')return st.synth.status;
          if(p==='statusText')
            return st.synth.status===200?'OK':'';
          if(p==='responseURL')return st.url;
          if(p==='response')return synthResponse();
          if(p==='responseText'){
            var rt='';try{rt=xhr.responseType||'';}catch(e){}
            if(rt&&rt!=='text')
              throw new DOMException('responseText unavailable',
                'InvalidStateError');
            return st.synth.text||'';
          }
          if(p==='responseXML')return null;
          if(p==='getResponseHeader')return function(name){
            if(st.synth.status===200&&
               String(name).toLowerCase()==='content-type')
              return st.synth.mime||null;
            return null;
          };
          if(p==='getAllResponseHeaders')return function(){
            return st.synth.status===200&&st.synth.mime?
              'content-type: '+st.synth.mime+'\r\n':'';
          };
        }
        if(p==='open')return function(method,url,async,user,pass){
          var abs=null;
          try{abs=new URL(String(url),location.href).href;}
          catch(e){}
          st.method=String(method||'GET').toUpperCase();
          st.url=abs||String(url);
          st.async=async!==false;
          st.openArgs=[method,url,async,user,pass];
          st.headers=[];st.mimeOverride=null;
          st.synth=null;st.aborted=false;st.pending=false;
          return xhr.open.apply(xhr,arguments);
        };
        if(p==='setRequestHeader')return function(k,v){
          var r=xhr.setRequestHeader(k,v);
          st.headers.push([k,v]);return r;
        };
        if(p==='overrideMimeType')return function(m){
          var r=xhr.overrideMimeType(m);st.mimeOverride=m;return r;
        };
        if(p==='addEventListener')
          return function(type,listener,options){
            if(!listener)return;
            var wrapped=function(e){
              var fn=typeof listener==='function'?listener:
                listener.handleEvent;
              if(fn)fn.call(proxy,retarget(e));
            };
            st.listeners.push({type:type,listener:listener,
              wrapped:wrapped});
            xhr.addEventListener(type,wrapped,options);
          };
        if(p==='removeEventListener')
          return function(type,listener,options){
            for(var i=0;i<st.listeners.length;i++){
              var L=st.listeners[i];
              if(L.type===type&&L.listener===listener){
                xhr.removeEventListener(type,L.wrapped,options);
                st.listeners.splice(i,1);return;
              }
            }
          };
        if(p==='abort')return function(){
          if(st.pending){
            st.pending=false;st.aborted=true;
            st.synth={status:0,text:'',
              body:new ArrayBuffer(0),mime:''};
            fire('readystatechange');fire('abort');fire('loadend');
            return;
          }
          return xhr.abort();
        };
        if(p==='send')return function(body){
          if(!/^https?:/i.test(st.url))return xhr.send(body);
          if(!st.async)
            throw new DOMException(
              'Synchronous XHR in a guarded SharedWorker is blocked',
              'NetworkError');
          if(st.pending)
            throw new DOMException('send already in progress',
              'InvalidStateError');
          st.pending=true;st.aborted=false;
          requestDecide(st.url,'xmlhttprequest',st.method,
            function(d){
              if(st.aborted)return;
              st.pending=false;
              if(d.blocked){
                st.synth={status:0,text:'',
                  body:new ArrayBuffer(0),mime:''};
                finishSynth('error');return;
              }
              if(d.redirectBody!==undefined&&
                 d.redirectBody!==null){
                var text='';
                try{
                  text=new TextDecoder().decode(
                    new Uint8Array(d.redirectBody));
                }catch(e){}
                st.synth={status:200,text:text,body:d.redirectBody,
                  mime:d.redirectMime||''};
                finishSynth('load');return;
              }
              if(d.rewrite&&d.rewrite!==st.url){
                try{
                  xhr.open(st.method,d.rewrite,true,
                    st.openArgs?st.openArgs[3]:undefined,
                    st.openArgs?st.openArgs[4]:undefined);
                  for(var i=0;i<st.headers.length;i++)
                    xhr.setRequestHeader(st.headers[i][0],
                                         st.headers[i][1]);
                  if(st.mimeOverride)
                    xhr.overrideMimeType(st.mimeOverride);
                }catch(e){
                  st.synth={status:0,text:'',
                    body:new ArrayBuffer(0),mime:''};
                  finishSynth('error');return;
                }
              }
              xhr.send(body);
            });
        };
        if(typeof p==='string'&&p.length>2&&p.indexOf('on')===0)
          return st.handlers[p]||null;
        var v=Reflect.get(t,p,t);
        return typeof v==='function'?v.bind(t):v;
      },
      set:function(t,p,v){
        if(typeof p==='string'&&p.length>2&&p.indexOf('on')===0){
          st.handlers[p]=v;
          t[p]=typeof v==='function'?function(e){
            var h=st.handlers[p];
            if(h)h.call(proxy,retarget(e));
          }:null;
          return true;
        }
        return Reflect.set(t,p,v,t);
      }
    });
    return proxy;
  }
  GuardedXHR.prototype=NativeXHR.prototype;
  ['UNSENT','OPENED','HEADERS_RECEIVED','LOADING','DONE']
    .forEach(function(k){GuardedXHR[k]=NativeXHR[k];});
  try{
    Object.defineProperty(self,'XMLHttpRequest',
      {value:GuardedXHR,writable:true,configurable:true});
  }catch(e){self.XMLHttpRequest=GuardedXHR;}
}
}catch(e){}})();
)JS";
  size_t pos = js.find("__TOKEN__");
  if (pos != std::string::npos) js.replace(pos, 9, token);
  return js;
}
double ClampScroll(double v) {
  if (!std::isfinite(v) || v < 0) return 0.0;
  return std::min(v, 10000000.0);
}
std::string TruncateUtf8(std::string v, size_t max_bytes) {
  if (v.size() <= max_bytes) return v;
  v.resize(max_bytes);
  while (!v.empty() &&
         (static_cast<unsigned char>(v.back()) & 0xC0) == 0x80)
    v.pop_back();
  if (!v.empty() && static_cast<unsigned char>(v.back()) >= 0xC0)
    v.pop_back();
  return v;
}
// رابط إدخال قابل للحفظ: http/https فقط، بلا userinfo
// (اعتماد مضمّن لا يُحفظ أبدًا) وبلا تجاوز حد الحجم.
std::string NavStorableUrl(const std::string& url) {
  if (url.rfind("http://", 0) != 0 && url.rfind("https://", 0) != 0)
    return "";
  if (url.size() > kNavMaxUrlBytes) return "";
  return StripUserinfo(url);  // TABR-01
}

// TEAM15-HOST: جاهزية مكوّن عارض PDF بإشارة المكوّن
// نفسه لا بمؤقّت (كان 9 ثوانٍ من انتهاء التحميل في
// TEAM14-INTEGRATION): جلسة DevTools لإطار العارض
// (chrome-extension) تُستطلع حتى يعلن شريط أدواته
// عدد صفحات المستند الكلي (#numPages>0)، وهو ما لا
// يظهر إلا بعد تحميل المستند في المكوّن. الطباعة
// قبل الإشارة تُؤجَّل بعيب مسجل لا تُطبع هيكلًا،
// وغياب الإشارة حتى استنفاد التأجيلات فشل مغلق.
std::string PdfUrlBase(const std::string& url) {
  return url.substr(0, url.find('#'));
}
double NowS() {
  return std::chrono::duration<double>(
             std::chrono::steady_clock::now().time_since_epoch())
      .count();
}
std::string SessionPath() {
  if (!g_opt.session_file.empty()) return g_opt.session_file;
  return g_profile_dir + "/session.txt";
}
std::string UnescField(std::string v) {
  std::string out;
  for (size_t i = 0; i < v.size(); ++i) {
    if (v[i] == '\\' && i + 1 < v.size()) {
      char c = v[++i];
      out += (c == 't' ? '\t' : c == 'n' ? '\n' : c);
    } else out += v[i];
  }
  return out;
}
std::string EscField(std::string v) {
  std::string out;
  for (char c : v) {
    if (c == '\\') out += "\\\\";
    else if (c == '\t') out += "\\t";
    else if (c == '\n') out += "\\n";
    else out += c;
  }
  return out;
}

// WAVE15-UI: تعيين المتصفح الافتراضي فعليًا. قبلها كان
// زر الإعدادات يسجّل طلبًا غير مربوط وحده. Linux كما
// shell_integration_linux عند Brave/Chromium من حيث
// النتيجة: مدخل .desktop للمستخدم يشير للتنفيذي الحالي،
// ثم xdg-settings/xdg-mime، ثم تحقق بقراءة الحالة فلا
// نجاح مدّعى بلا دليل. Windows: UserChoice محمي بتجزئة
// فلا كتابة صامتة؛ نفتح صفحة إعدادات النظام ليختار
// المستخدم كما Chromium، ونعلن ذلك في detail.
namespace {
#ifndef _WIN32
bool RunCapture(const std::vector<std::string>& args,
                std::string* out) {
  int pipefd[2];
  if (out && pipe(pipefd) != 0) return false;
  pid_t pid = fork();
  if (pid < 0) return false;
  if (pid == 0) {
    if (out) {
      dup2(pipefd[1], STDOUT_FILENO);
      close(pipefd[0]);
      close(pipefd[1]);
    }
    std::vector<char*> argv;
    for (auto& a : args) argv.push_back(const_cast<char*>(a.c_str()));
    argv.push_back(nullptr);
    execvp(argv[0], argv.data());
    _exit(127);
  }
  std::string captured;
  if (out) {
    close(pipefd[1]);
    char buf[512];
    ssize_t n;
    while ((n = read(pipefd[0], buf, sizeof(buf))) > 0)
      captured.append(buf, static_cast<size_t>(n));
    close(pipefd[0]);
    while (!captured.empty() &&
           (captured.back() == '\n' || captured.back() == '\r' ||
            captured.back() == ' '))
      captured.pop_back();
    *out = captured;
  }
  int status = 0;
  if (waitpid(pid, &status, 0) < 0) return false;
  return WIFEXITED(status) && WEXITSTATUS(status) == 0;
}
std::string DesktopExecQuote(const std::string& path) {
  std::string out = "\"";
  for (char c : path) {
    if (c == '"' || c == '\\' || c == '$' || c == '`') out += '\\';
    out += c;
  }
  return out + "\" %U";
}
#endif
}  // namespace
bool IsDefaultBrowser(std::string* current) {
#ifdef _WIN32
  if (current) *current = "unknown-windows";
  return false;
#else
  std::string got;
  bool ran = RunCapture(
      {"xdg-settings", "get", "default-web-browser"}, &got);
  if (current) *current = ran ? got : "";
  return ran && got == "onyx-rust.desktop";
#endif
}
bool MakeDefaultBrowser(std::string* detail) {
#ifdef _WIN32
  HINSTANCE r = ShellExecuteA(nullptr, "open",
                              "ms-settings:defaultapps", nullptr,
                              nullptr, SW_SHOWNORMAL);
  bool ok = reinterpret_cast<intptr_t>(r) > 32;
  if (detail)
    *detail = ok ? "windows-settings-opened user-choice-required"
                 : "windows-settings-open-failed";
  return ok;
#else
  char self_buf[4096];
  long long len = readlink("/proc/self/exe", self_buf,
                           sizeof(self_buf) - 1);
  if (len <= 0) {
    if (detail) *detail = "self-exe-unknown";
    return false;
  }
  self_buf[len] = '\0';
  const char* home = std::getenv("HOME");
  const char* xdg_data = std::getenv("XDG_DATA_HOME");
  std::filesystem::path data =
      (xdg_data && *xdg_data)
          ? std::filesystem::path(xdg_data)
          : std::filesystem::path(home ? home : "") / ".local" /
                "share";
  if (data.empty() || data == ".local/share") {
    if (detail) *detail = "home-unknown";
    return false;
  }
  std::filesystem::path apps = data / "applications";
  std::error_code ec;
  std::filesystem::create_directories(apps, ec);
  std::filesystem::path desktop = apps / "onyx-rust.desktop";
  {
    std::ofstream f(desktop, std::ios::trunc);
    if (!f) {
      if (detail) *detail = "desktop-write-failed";
      return false;
    }
    f << "[Desktop Entry]\n"
         "Type=Application\n"
         "Name=ONYX RUST\n"
         "GenericName=Web Browser\n"
         "Exec="
      << DesktopExecQuote(self_buf)
      << "\n"
         "Icon=web-browser\n"
         "Terminal=false\n"
         "Categories=Network;WebBrowser;\n"
         "MimeType=text/html;application/xhtml+xml;"
         "x-scheme-handler/http;x-scheme-handler/https;\n";
    if (!f) {
      if (detail) *detail = "desktop-write-failed";
      return false;
    }
  }
  bool settings_ok = RunCapture(
      {"xdg-settings", "set", "default-web-browser",
       "onyx-rust.desktop"},
      nullptr);
  bool mime_ok = true;
  for (const char* mime :
       {"x-scheme-handler/http", "x-scheme-handler/https",
        "text/html", "application/xhtml+xml"})
    mime_ok = RunCapture({"xdg-mime", "default",
                          "onyx-rust.desktop", mime},
                         nullptr) &&
              mime_ok;
  std::string current;
  bool verified = IsDefaultBrowser(&current);
  if (detail)
    *detail = "desktop=" + desktop.string() +
              " xdg-settings=" + (settings_ok ? "ok" : "fail") +
              " xdg-mime=" + (mime_ok ? "ok" : "fail") +
              " current=" + (current.empty() ? "(none)" : current) +
              " verified=" + (verified ? "1" : "0");
  return verified;
#endif
}
