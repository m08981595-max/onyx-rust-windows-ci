// ONYX RUST — تقسيم وحدات ترجمة stage6_host.cc الأصلي (4021 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage6_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: سجل/روابط/بروفايل/صفحات داخلية وأسطح NTP/إعدادات
#include "stage6_host.h"
#include <cctype>  // WSKR-03 SafeUrlForLog

static double ElapsedMs() {
  return std::chrono::duration<double, std::milli>(
             std::chrono::steady_clock::now() - g_t0)
      .count();
}
void Log(const char* tag, const std::string& msg) {
  std::printf("[%9.1f ms] %s %s\n", ElapsedMs(), tag, msg.c_str());
  std::fflush(stdout);
}

// C6-PRIV (REV2-01/02): لا سر في سجل/جلسة/شريط من query فعل
// داخلي، ولا مجلد خاصة متوقع أو بلا 0700، ولا حذف يتبع روابط.
std::string StripQuery(const std::string& url) {
  size_t cut = url.find_first_of("?#");
  return cut == std::string::npos ? url : url.substr(0, cut);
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
// mkdtemp وحده يرفض الموجود/المزروع ويعطي 0700؛ نتحقق صراحة
// (مجلد حقيقي لا رابط، مالكه نحن، 0700 بالضبط) وإلا فشل مغلق:
// لا fallback لبروفايل العادية أبدًا.
bool MakePrivateTempDir(const char* tmpl_literal, std::string* out) {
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
  bool ok = chmod(made, 0700) == 0 && lstat(made, &st) == 0 &&
            S_ISDIR(st.st_mode) && st.st_uid == geteuid() &&
            (st.st_mode & 0777) == 0700;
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
bool RemovePrivateTree(const std::string& path) {
  bool known = path.rfind("/tmp/onyx-private-", 0) == 0;
  if (!known || path.find('/', 5) != std::string::npos) {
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
    ssize_t n = write(fd, content.data() + off, content.size() - off);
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
    ssize_t n = write(fd, content.data() + off, content.size() - off);
    if (n < 0 && errno == EINTR) continue;
    if (n <= 0) ok = false;
    else off += static_cast<size_t>(n);
  }
  if (close(fd) != 0) ok = false;
  return ok;
}
void SaveProfileNow() {
  if (!g_profile_dir.empty()) onyx::SaveProfile(g_profile_dir, g_profile);
}
// فلاتر مستخدم مجلد بعينه (TEAM9 عزل stage6 كما
// TF-04 في stage7): خاصة تقرأ filters.txt بروفايلها
// المؤقت لا العادية، فيتطابق حجب الطلبات مع حقن
// العارض. كاش لكل مسار بمفتاح (mtime+حجم) تحت قفل:
// لا قراءة قرص مع كل طلب (S23-08) ولا سباق خيوط
// إدخال/إخراج على الخريطة.
std::string CustomFiltersTextFor(const std::string& dir) {
  static std::mutex cache_mutex;
  static std::map<std::string, std::pair<std::string, std::string>> cache;
  std::string path = dir + "/filters.txt";
  std::error_code ec;
  auto mtime = std::filesystem::last_write_time(path, ec);
  auto size = std::filesystem::file_size(path, ec);
  std::string key = ec ? "none"
                       : std::to_string(mtime.time_since_epoch().count()) +
                             ":" + std::to_string(size);
  std::lock_guard<std::mutex> lock(cache_mutex);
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
// بروفايل مجلد بعينه مخزّنًا بمفتاح (mtime+حجم) ملف
// profile.txt: طلبات الخاصة تقرأ إعدادات بروفايلها
// المؤقت كما يقرأها العارض (TF-04)، لا g_profile
// العادية. غياب الملف = افتراضيات Profile كما العارض.
onyx::Profile RequestProfileFor(const std::string& dir) {
  static std::mutex cache_mutex;
  static std::map<std::string, std::pair<std::string, onyx::Profile>> cache;
  std::string path = dir + "/profile.txt";
  std::error_code ec;
  auto mtime = std::filesystem::last_write_time(path, ec);
  auto size = std::filesystem::file_size(path, ec);
  std::string key = ec ? "none"
                       : std::to_string(mtime.time_since_epoch().count()) +
                             ":" + std::to_string(size);
  std::lock_guard<std::mutex> lock(cache_mutex);
  auto it = cache.find(path);
  if (it != cache.end() && it->second.first == key) return it->second.second;
  onyx::Profile profile = onyx::LoadProfile(dir);
  if (cache.size() > 8) cache.clear();
  cache[path] = {key, profile};
  return profile;
}

// TEAM7-INTEGRATION + TEAM8-TF06: قصّ احتفاظ التاريخ
// عبر LinkRuntime في Rust بدل مرآة PruneHistoryLines
// المحذوفة، بخرج ديناميكي يتسع لتمدد تطبيع أسطر
// الرابط-وحده (كان البفر الداخل+1024 فيفشل القصّ كله)
// وبلا تحويل حجم إلى int. فشل FFI المعلن (فوق سقف
// 256MiB أو تخصيص) يبقي الأسطر كما هي ويسجل صراحة،
// لا قصّ جزئي صامت.
size_t PruneHistoryViaLink(std::vector<std::string>* lines,
                                  long long now_unix,
                                  long long retention_days_pref) {
  std::string text;
  for (auto& line : *lines) text += line + "\n";
  if (text.size() > (256u << 20)) {
    Log("HISTORY_PRUNE_FFI_FAILED", "code=input-too-large");
    return 0;
  }
  long long pruned = 0;
  long long out_len = 0;
  int status = 0;
  char* raw = onyx_link_history_prune_alloc(
      text.c_str(), now_unix, static_cast<int>(retention_days_pref),
      &out_len, &pruned, &status);
  if (!raw || out_len < 0) {
    Log("HISTORY_PRUNE_FFI_FAILED", "code=" + std::to_string(status));
    onyx_link_free(raw, out_len > 0 ? out_len : 0);
    return 0;
  }
  std::string out(raw, static_cast<size_t>(out_len));
  onyx_link_free(raw, out_len);
  std::vector<std::string> kept;
  size_t i = 0;
  while (i < out.size()) {
    size_t j = out.find('\n', i);
    std::string line =
        out.substr(i, j == std::string::npos ? j : j - i);
    if (!line.empty()) kept.push_back(line);
    if (j == std::string::npos) break;
    i = j + 1;
  }
  *lines = kept;
  return pruned > 0 ? static_cast<size_t>(pruned) : 0;
}
// ملخص بوابات خدماتنا الست عشرة عند الإقلاع من
// OwnServices::rows() عبر FFI: بوابة صريحة لا ادعاء
// خدمة منشورة (SPEC بندا 25/26).
void LogServicesGates(const std::string& profile_dir) {
  static thread_local char buf[8192];
  int n = onyx_link_services_rows(profile_dir.c_str(), buf, sizeof(buf));
  if (n <= 0) {
    Log("SERVICES_GATES", "unavailable");
    return;
  }
  std::string tsv(buf, static_cast<size_t>(n));
  auto count_of = [&tsv](const char* needle) {
    int count = 0;
    size_t pos = 0;
    while ((pos = tsv.find(needle, pos)) != std::string::npos) {
      ++count;
      pos += std::string(needle).size();
    }
    return count;
  };
  int rows = count_of("\n");
  Log("SERVICES_GATES",
      "rows=" + std::to_string(rows) +
          " needs_own_service=" + std::to_string(count_of("NeedsOwnService")) +
          " ready_local=" + std::to_string(count_of("ReadyLocal")) +
          " ready_configured_unverified=" +
          std::to_string(count_of("ReadyConfiguredUnverified")) +
          " disabled_by_decision=" +
          std::to_string(count_of("DisabledByDecision")));
}
std::string UrlEncode(const std::string& s) {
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
bool IsStage45Page(const std::string& page) {
  return page == "downloads" || page == "bookmarks" || page == "history" ||
         page == "passwords" || page == "permissions" ||
         page == "clear-data" || page == "extensions" || page == "wallet";
}
bool IsStage6Page(const std::string& page) {
  return page == "reliability" || page == "import" || page == "update" ||
         page == "accessibility" || page == "recovery";
}
bool IsInternalPage(const std::string& page) {
  return IsStage45Page(page) || IsStage6Page(page);
}
std::string Stage45PageHtml(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir) {
  static thread_local std::vector<char> buf(1 << 20);
  if (dir.empty()) {  // C6-PRIV: لا fallback للعادية أبدًا
    Log("INTERNAL_PAGE_REJECTED_NO_DIR", page);
    return "<p>error</p>";
  }
  int n = (IsStage6Page(page) ? onyx_stage6_page : onyx_stage45_page)(
      page.c_str(), dir.c_str(),
                            query.c_str(), buf.data(),
                            static_cast<int>(buf.size()));
  return n > 0 ? std::string(buf.data(), n) : std::string("<p>error</p>");
}
std::string Stage45Action(const std::string& page,
                                 const std::string& query,
                                 const std::string& dir) {
  static thread_local char buf[4096];
  if (dir.empty()) {  // C6-PRIV: لا fallback للعادية أبدًا
    Log("STAGE45", "ACTION_REJECTED_NO_DIR page=" + page);
    return "ACTION_REJECTED_NO_DIR";
  }
  int n = (IsStage6Page(page) ? onyx_stage6_action : onyx_stage45_action)(
      page.c_str(), dir.c_str(),
                              query.c_str(), buf, sizeof(buf));
  std::string log = n > 0 ? std::string(buf, n) : "ACTION_FAILED";
  Log("STAGE45", log);  // سجل Rust بلا أسرار أبدًا
  return log;
}

// C6-INT-HOST + C6-FIX-HOST: قناة جسم POST لأفعال
// الأسرار (إغلاق REV2-02/REVSEC-01 من الطرف للطرف):
// مرحلتا 4 و5، ومرحلة 6 بعد وصول handle_action_body
// عندها (C6-FIX-S67). الجسم يُقرأ من الطلب ويُمرر
// بطوله الصريح عبر FFI إلى handle_action_body مع علم
// الخاصة من المضيف نفسه؛ لا يُسجَّل الجسم ولا أي جزء
// منه أبدًا، وتُصفَّر نسخة المضيف بعد التنفيذ.
void WipeString(std::string* s) {
  if (s && !s->empty()) std::fill(s->begin(), s->end(), '\0');
}
std::string InternalActionBody(const std::string& page,
                                     const std::string& body,
                                     const std::string& dir,
                                     bool private_window) {
  static thread_local char buf[4096];
  if (dir.empty()) {  // C6-PRIV: لا fallback للعادية أبدًا
    Log("STAGE45", "ACTION_REJECTED_NO_DIR page=" + page);
    return "ACTION_REJECTED_NO_DIR";
  }
  int n = (IsStage6Page(page) ? onyx_stage6_action_body
                              : onyx_stage45_action_body)(
      page.c_str(), dir.c_str(),
      reinterpret_cast<const unsigned char*>(body.data()),
      static_cast<int>(body.size()), private_window ? 1 : 0, buf,
      sizeof(buf));
  std::string log = n > 0 ? std::string(buf, n)
                          : (n == -2 ? "ACTION_LOG_TOO_LARGE"
                                     : "ACTION_FAILED");
  Log(IsStage6Page(page) ? "STAGE6" : "STAGE45", log);  // رموز فقط
  return log;
}
// قراءة جسم POST تنقّل داخلي: عناصر bytes فقط، نوع
// urlencoded فقط، حد 256KiB (نفس حد FFI). أي خلل
// رفض مغلق برمز سبب عام بلا جسم ولا طول في السجل،
// وبلا سقوط لتنفيذ query الرابط بدلًا منه.
static constexpr size_t kInternalPostBodyMax = 256 * 1024;
bool ReadInternalPostBody(CefRefPtr<CefRequest> request,
                                 std::string* out) {
  out->clear();
  // في OnBeforeResourceLoad تظهر Content-Type فعلًا
  // (مثبت باختبار C6-INT-HOST) فتُشترط urlencoded
  // صراحة؛ غيابها أو غيرها رفض مغلق.
  std::string ctype;
  CefRequest::HeaderMap headers;
  request->GetHeaderMap(headers);
  for (auto& h : headers) {
    std::string name = h.first.ToString();
    for (auto& c : name)
      if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
    if (name == "content-type") ctype = h.second.ToString();
  }
  if (ctype.empty())
    ctype = request->GetHeaderByName("Content-Type").ToString();
  const std::string want = "application/x-www-form-urlencoded";
  bool ctype_ok = ctype.size() >= want.size();
  for (size_t i = 0; ctype_ok && i < want.size() && i < ctype.size();
       ++i) {
    char c = ctype[i];
    if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
    ctype_ok = c == want[i];
  }
  if (!ctype_ok) {
    Log("INTERNAL_POST_REJECTED", "content-type");
    return false;
  }
  auto post = request->GetPostData();
  if (!post) {
    Log("INTERNAL_POST_REJECTED", "no-post-data");
    return false;
  }
  if (post->HasExcludedElements()) {
    Log("INTERNAL_POST_REJECTED", "excluded-elements");
    return false;
  }
  CefPostData::ElementVector elements;
  post->GetElements(elements);
  for (auto& el : elements) {
    if (!el || el->GetType() == PDE_TYPE_EMPTY) continue;
    if (el->GetType() != PDE_TYPE_BYTES) {
      WipeString(out);
      out->clear();
      Log("INTERNAL_POST_REJECTED", "non-bytes-element");
      return false;
    }
    size_t count = el->GetBytesCount();
    if (count > kInternalPostBodyMax - out->size()) {
      WipeString(out);
      out->clear();
      Log("INTERNAL_POST_REJECTED", "too-large");
      return false;
    }
    size_t old = out->size();
    out->resize(old + count);
    size_t read = count ? el->GetBytes(count, &(*out)[old]) : 0;
    if (read != count) {
      WipeString(out);
      out->clear();
      Log("INTERNAL_POST_REJECTED", "short-read");
      return false;
    }
  }
  if (out->empty()) {
    Log("INTERNAL_POST_REJECTED", "empty");
    return false;
  }
  Log("INTERNAL_POST_ACCEPTED", "ctype=urlencoded");
  return true;
}

// مزامنة قراراتنا إلى حالة محتوى Chromium حتى لا تغلب
// حالة محفوظة قديمة قرار block عندنا (S45-02/08).
void SyncPermissionContentSettings(CefRefPtr<CefRequestContext> ctx,
                                          const std::string& dir) {
  if (!ctx) return;
  std::ifstream in(dir + "/permissions.txt");
  std::string line;
  int synced = 0;
  while (std::getline(in, line)) {
    std::vector<std::string> f;
    size_t start = 0;
    while (true) {
      size_t tab = line.find('\t', start);
      if (tab == std::string::npos) { f.push_back(line.substr(start)); break; }
      f.push_back(line.substr(start, tab - start));
      start = tab + 1;
    }
    if (f.size() != 3) continue;
    cef_content_setting_types_t type;
    if (f[1] == "camera") type = CEF_CONTENT_SETTING_TYPE_MEDIASTREAM_CAMERA;
    else if (f[1] == "microphone") type = CEF_CONTENT_SETTING_TYPE_MEDIASTREAM_MIC;
    else if (f[1] == "location") type = CEF_CONTENT_SETTING_TYPE_GEOLOCATION;
    else if (f[1] == "notifications") type = CEF_CONTENT_SETTING_TYPE_NOTIFICATIONS;
    else if (f[1] == "clipboard") type = CEF_CONTENT_SETTING_TYPE_CLIPBOARD_READ_WRITE;
    else if (f[1] == "midi") type = CEF_CONTENT_SETTING_TYPE_MIDI;
    else if (f[1] == "protected_media") type = CEF_CONTENT_SETTING_TYPE_PROTECTED_MEDIA_IDENTIFIER;
    else continue;
    ctx->SetContentSetting(
        f[0], f[0], type,
        f[2] == "allow" ? CEF_CONTENT_SETTING_VALUE_ALLOW
                         : CEF_CONTENT_SETTING_VALUE_BLOCK);
    ++synced;
  }
  if (synced) Log("PERMISSION_SYNC", std::to_string(synced));
}

// مسح كوكيز/كاش على سياق النافذة صاحبة الفعل فقط،
// و«كل الوقت» فقط (S45-02/05): مدى جزئي لا يمسحهما كليًا.
void ClearHostData(const std::map<std::string, std::string>& params,
                          CefRefPtr<CefRequestContext> ctx) {
  auto range_it = params.find("range");
  if (range_it != params.end() && range_it->second != "all") {
    Log("CLEAR_HOST_SKIPPED_PARTIAL_RANGE", range_it->second);
    return;
  }
  if (!ctx) ctx = CefRequestContext::GetGlobalContext();
  if (!ctx) return;
  if (params.count("cookies")) {
    if (auto mgr = ctx->GetCookieManager(nullptr))
      mgr->DeleteCookies("", "", nullptr);
    Log("CLEAR_COOKIES", ctx->IsGlobal() ? "profile-context" : "window-context");
  }
  if (params.count("cache")) {
    ctx->ClearHttpCache(nullptr);
    Log("CLEAR_CACHE", ctx->IsGlobal() ? "profile-context" : "window-context");
  }
}

// سجل تنزيل حي: صف عند البدء وتحديث بالمعرّف (S45-03).
// الصيغة v2: id \t started \t url \t name \t received \t total \t state
static std::string CleanField(std::string v) {
  for (auto& c : v) if (c == '\t' || c == '\n') c = ' ';
  return v;
}
void UpsertDownloadRecord(const std::string& dir, uint32_t id,
                                 const std::string& url,
                                 const std::string& name, int64_t received,
                                 int64_t total, const std::string& state) {
  std::string path = dir + "/downloads.txt";
  std::vector<std::string> lines;
  {
    std::ifstream in(path);
    std::string line;
    while (std::getline(in, line))
      if (!line.empty()) lines.push_back(line);
  }
  std::string row = std::to_string(id) + "\t" +
                    std::to_string(static_cast<long long>(std::time(nullptr))) +
                    "\t" + CleanField(url) + "\t" + CleanField(name) + "\t" +
                    std::to_string(received) + "\t" + std::to_string(total) +
                    "\t" + state;
  bool replaced = false;
  for (auto& line : lines) {
    size_t tab = line.find('\t');
    if (tab != std::string::npos &&
        line.substr(0, tab) == std::to_string(id) && id != 0) {
      // حافظ على started الأصلي، وعلى total إن كان -1.
      size_t tab2 = line.find('\t', tab + 1);
      if (tab2 != std::string::npos)
        row = line.substr(0, tab2) + row.substr(row.find('\t', row.find('\t') + 1));
      if (total < 0) {
        std::vector<std::string> old_f, new_f;
        for (auto* src : {&line, &row}) {
          auto& dst = src == &line ? old_f : new_f;
          size_t st = 0;
          while (true) {
            size_t t = src->find('\t', st);
            if (t == std::string::npos) { dst.push_back(src->substr(st)); break; }
            dst.push_back(src->substr(st, t - st));
            st = t + 1;
          }
        }
        if (old_f.size() >= 7 && new_f.size() >= 7) {
          new_f[5] = old_f[5];
          row = new_f[0];
          for (size_t k = 1; k < new_f.size(); ++k) row += "\t" + new_f[k];
        }
      }
      line = row;
      replaced = true;
      break;
    }
  }
  if (!replaced) lines.push_back(row);
  std::string content;
  for (auto& l : lines) content += l + "\n";
  WriteFile0600Atomic(path, content);  // روابط تنزيل قد تحمل رموزًا
}
std::string DataUrl(const std::string& html) {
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
std::string ResolveInput(const std::string& raw) {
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
std::string L(const char* ar, const char* en) {
  return g_profile.Ar() ? ar : en;
}
std::string StartPageHtml(int blocked) {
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
std::string InternalPageHtml(const std::string& page,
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
double NowS() {
  return std::chrono::duration<double>(
             std::chrono::steady_clock::now().time_since_epoch())
      .count();
}
std::string SessionPath() {
  if (!g_opt.session_file.empty()) return g_opt.session_file;
  return g_profile_dir + "/session.txt";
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
