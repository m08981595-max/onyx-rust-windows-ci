// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: صفحات داخلية onyx:// + سجلات تنزيل + أسطح NTP/إعدادات

#include "stage7_host.h"
#include "stage7_extensions.h"  // سجل موحد لبلاطات apps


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


// TEAM16: حدث قرار بحث/Talk/حساب عبر FFI واحد
// (cef_ffi.rs): خرج TSV `key\tvalue` فيه action/
// gate/reason دائمًا. السجل بالقرار وحده: لا استعلام
// بحث ولا remote_url ولا أي سر يُسجَّل أبدًا. فشل
// FFI فشل مغلق معلن (خريطة فارغة = لا فعل خادمي).
std::map<std::string, std::string> CefServiceEvent(
    const std::string& event, const std::string& fields) {
  static thread_local std::vector<char> buf(1 << 16);
  int n = onyx_cef_service_event(event.c_str(), fields.c_str(),
                                 buf.data(),
                                 static_cast<int>(buf.size()));
  std::map<std::string, std::string> kv;
  if (n <= 0) {
    Log("CEF_SERVICE_FFI_FAILED",
        event + " code=" + std::to_string(n));
    return kv;
  }
  std::string raw(buf.data(), static_cast<size_t>(n));
  size_t pos = 0;
  while (pos < raw.size()) {
    size_t nl = raw.find('\n', pos);
    std::string line = raw.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? raw.size() : nl + 1;
    size_t tab = line.find('\t');
    if (tab != std::string::npos)
      kv[line.substr(0, tab)] = line.substr(tab + 1);
  }
  Log("CEF_SERVICE", event + " action=" + kv["action"] +
                         " gate=" + kv["gate"] +
                         " reason=" + kv["reason"]);
  return kv;
}
// wave9-C: حدث مضيف حقيقي إلى LinkedCrates/خدمات
// البروفايل عبر FFI واحد (link_crates.rs): خرج TSV
// `key\tvalue` فيه action/gate دائمًا وبلا رابط أو
// مسار بروفايل، فالسجل بالملخص وحده. فشل FFI معلن
// بسجل لا صمت، ولا يوقف فعل المضيف نفسه (الحدث
// إشعار لخدمات البروفايل لا بوابة تنقّل/إغلاق).
std::map<std::string, std::string> LinkedCratesEvent(
    const std::string& event, const std::string& fields) {
  static thread_local std::vector<char> buf(1 << 16);
  int n = onyx_linked_crates_event(event.c_str(), fields.c_str(),
                                   buf.data(),
                                   static_cast<int>(buf.size()));
  std::map<std::string, std::string> kv;
  if (n <= 0) {
    Log("LINKED_CRATES_FFI_FAILED",
        event + " code=" + std::to_string(n));
    return kv;
  }
  std::string raw(buf.data(), static_cast<size_t>(n));
  size_t pos = 0;
  while (pos < raw.size()) {
    size_t nl = raw.find('\n', pos);
    std::string line = raw.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? raw.size() : nl + 1;
    size_t tab = line.find('\t');
    if (tab != std::string::npos)
      kv[line.substr(0, tab)] = line.substr(tab + 1);
  }
  Log("LINKED_CRATES", event + " action=" + kv["action"] +
                           " gate=" + kv["gate"]);
  return kv;
}
// TEAM9: حدث سطح مضيف عبر FFI واحد (integration.rs):
// خرج TSV `key\tvalue`، وخطوات PSST بترميز طولي
// بعد أسطرها. فشل FFI معلن بسجل لا صمت.
std::map<std::string, std::string> HostSurfaceEvent(
    const std::string& event, const std::string& fields,
    std::string* raw_out) {
  static thread_local std::vector<char> buf(1 << 20);
  int n = onyx_host_surface_event(event.c_str(), fields.c_str(), buf.data(),
                                  static_cast<int>(buf.size()));
  std::map<std::string, std::string> kv;
  if (n <= 0) {
    Log("HOST_SURFACE_FFI_FAILED",
        event + " code=" + std::to_string(n));
    if (raw_out) raw_out->clear();
    return kv;
  }
  std::string raw(buf.data(), static_cast<size_t>(n));
  if (raw_out) *raw_out = raw;
  size_t pos = 0;
  while (pos < raw.size()) {
    size_t nl = raw.find('\n', pos);
    std::string line = raw.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? raw.size() : nl + 1;
    size_t tab = line.find('\t');
    if (tab != std::string::npos && line.rfind("psst_step\t", 0) != 0)
      kv[line.substr(0, tab)] = line.substr(tab + 1);
    if (line.rfind("psst_step\t", 0) == 0) break;
  }
  std::string extra;
  if (kv.count("disabled") && !kv["disabled"].empty())
    extra = " disabled=" + kv["disabled"];
  Log("HOST_SURFACE", event + " action=" + kv["action"] +
                          " gate=" + kv["gate"] + extra);
  return kv;
}
// TEAM11: حد بوابة حي من Rust (DRM/PDF/تهديد/جلب/
// تقرير) ببروتوكول TSV نفسه؛ فشل FFI معلن بسجل.
std::map<std::string, std::string> GateBoundaryEvent(
    const std::string& event, const std::string& fields,
    std::string* raw_out) {
  static thread_local std::vector<char> buf(1 << 20);
  int n = onyx_gate_boundary(event.c_str(), fields.c_str(), buf.data(),
                             static_cast<int>(buf.size()));
  std::map<std::string, std::string> kv;
  if (n <= 0) {
    Log("GATE_BOUNDARY_FFI_FAILED", event + " code=" + std::to_string(n));
    if (raw_out) raw_out->clear();
    return kv;
  }
  std::string raw(buf.data(), static_cast<size_t>(n));
  if (raw_out) *raw_out = raw;
  size_t pos = 0;
  while (pos < raw.size()) {
    size_t nl = raw.find('\n', pos);
    std::string line = raw.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? raw.size() : nl + 1;
    size_t tab = line.find('\t');
    if (tab != std::string::npos)
      kv[line.substr(0, tab)] = line.substr(tab + 1);
  }
  Log("GATE_BOUNDARY", event + " action=" + kv["action"] +
                           " gate=" + kv["gate"] +
                           " reason=" + kv["reason"] +
                           " defect=" + kv["defect"]);
  return kv;
}
std::map<std::string, std::string> ParseTsvMeta(const std::string& raw) {
  std::map<std::string, std::string> kv;
  size_t pos = 0;
  while (pos < raw.size()) {
    size_t nl = raw.find('\n', pos);
    std::string line = raw.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? raw.size() : nl + 1;
    size_t tab = line.find('\t');
    if (tab != std::string::npos)
      kv[line.substr(0, tab)] = line.substr(tab + 1);
  }
  return kv;
}
std::string OriginOf(const std::string& url) {
  size_t scheme = url.find("://");
  if (scheme == std::string::npos) return "";
  size_t slash = url.find('/', scheme + 3);
  return slash == std::string::npos ? url : url.substr(0, slash);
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

// TEAM12: فك percent لmeta المحفظة (ملخص/نقطة RPC/
// معرّف إطار)؛ فاسد يبقى كما هو بلا انهيار.
std::string WalletPctDecode(const std::string& s) {
  std::string out;
  for (size_t i = 0; i < s.size(); i++) {
    if (s[i] == '%' && i + 2 < s.size()) {
      auto hex = [](char c) -> int {
        if (c >= '0' && c <= '9') return c - '0';
        if (c >= 'a' && c <= 'f') return c - 'a' + 10;
        if (c >= 'A' && c <= 'F') return c - 'A' + 10;
        return -1;
      };
      int hi = hex(s[i + 1]), lo = hex(s[i + 2]);
      if (hi >= 0 && lo >= 0) {
        out += static_cast<char>(hi * 16 + lo);
        i += 2;
        continue;
      }
    }
    out += s[i];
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
bool IsStage7Page(const std::string& page) {
  return page == "reader" || page == "translate" || page == "news" ||
         page == "playlist" || page == "leo" || page == "sync" ||
         page == "tor" || page == "rewards" ||
         page == "services" || page == "search" ||
         page == "talk" || page == "account" ||
         page == "host-surfaces";
}
// VIS2: عنوان تبويب صفحة داخلية باسمها المقروء بلغة
// الواجهة كما Brave (الإعدادات لا settings)؛ OnTitleChange
// لا يحدّث عناوين onyx:// فالمصدر هنا لمساري الفتح والتنقل.
std::string InternalTabTitle(const std::string& page) {
  bool ar = g_profile.Ar();
  auto titled = [&](const char* slug, const char* a, const char* e) {
    return page == slug ? std::string(ar ? a : e) : std::string();
  };
  // VIS2R-05: كل الصفحات الداخلية المعروفة لا ست فقط؛
  // slug مجهول وحده يرجع كما هو.
  static const struct {
    const char* slug;
    const char* ar;
    const char* en;
  } kTitles[] = {
      {"settings", "الإعدادات", "Settings"},
      {"history", "السجل", "History"},
      {"bookmarks", "الإشارات", "Bookmarks"},
      {"downloads", "التنزيلات", "Downloads"},
      {"extensions", "الإضافات", "Extensions"},
      {"apps", "التطبيقات", "Apps"},
      {"wallet", "المحفظة", "Wallet"},
      {"passwords", "كلمات المرور", "Passwords"},
      {"permissions", "أذونات المواقع", "Site permissions"},
      {"clear-data", "مسح بيانات التصفح", "Clear browsing data"},
      {"reliability", "الاعتمادية والذاكرة", "Reliability & memory"},
      {"import", "الاستيراد", "Import"},
      {"update", "التحديث", "Update"},
      {"accessibility", "إمكانية الوصول", "Accessibility"},
      {"recovery", "الاسترداد", "Recovery"},
      {"reader", "وضع القراءة", "Reader"},
      {"translate", "الترجمة", "Translate"},
      {"news", "الأخبار — ملغاة", "News — cancelled"},
      {"playlist", "قائمة التشغيل", "Playlist"},
      {"leo", "مساعد ONYX", "ONYX assistant"},
      {"sync", "المزامنة — ملغاة", "Sync — cancelled"},
      {"tor", "حالة Tor", "Tor status"},
      {"rewards", "المكافآت", "Rewards"},
      {"services", "الخدمات", "Services"},
      {"search", "البحث", "Search"},
      {"talk", "المكالمات", "Talk"},
      {"account", "الحساب", "Account"},
      {"host-surfaces", "أسطح المضيف", "Host surfaces"},
      {"version", "الإصدار والمحرك", "Version & engine"},
      {"shortcuts", "الاختصارات", "Shortcuts"},
      {"newtab", "تبويب جديد", "New tab"},
      {"customize", "تخصيص", "Customize"},
      {"vpn", "VPN — ملغى", "VPN — cancelled"},
  };
  for (const auto& row : kTitles) {
    std::string t = titled(row.slug, row.ar, row.en);
    if (!t.empty()) return t;
  }
  return page;
}
bool IsHostPage(const std::string& page) {
  // S900CR-04: customize/vpn صفحتا مضيف صريحتان؛
  // عنوان صحيح فوق محتوى Settings احتياطي ممنوع.
  // WAVE14-UI: apps صفحة مضيف حقيقية (زر Apps في
  // شريط الإشارات) لا فتح extensions كما موجة 13.
  return page == "version" || page == "shortcuts" ||
         page == "customize" || page == "vpn" || page == "apps";
}
bool IsInternalPage(const std::string& page) {
  return IsStage45Page(page) || IsStage6Page(page) || IsStage7Page(page) ||
         IsHostPage(page);
}
std::string Stage45PageHtml(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir) {
  static thread_local std::vector<char> buf(1 << 20);
  if (dir.empty()) {  // C6-PRIV: لا fallback للعادية أبدًا
    Log("INTERNAL_PAGE_REJECTED_NO_DIR", page);
    return "<p>error</p>";
  }
  int n = (IsStage7Page(page) ? onyx_stage7_page
           : IsStage6Page(page) ? onyx_stage6_page
                                : onyx_stage45_page)(
      page.c_str(), dir.c_str(),
                            query.c_str(), buf.data(),
                            static_cast<int>(buf.size()));
  if (n == -2) Log("PAGE_TOO_LARGE", page);
  if (n <= 0) return "<p>error</p>";
  std::string html(buf.data(), n);
  // EXT-TITLE: صفحة تبويب الإضافات تحمل مدخلًا صريحًا
  // للمدير الأصلي Chrome style (EXT-002) حيث يعمل
  // التثبيت المباشر من المتجر بزر «Add to ONYX RUST»
  // بهويتنا (CORE-WEBSTORE-RELABEL-SHELL: إعادة
  // التسمية مربوطة داخل نافذة المدير نفسها كما في
  // تبويب المتجر) وتظهر إضافات المتجر المثبتة فعلًا؛
  // بلا هذا المدخل تضيع القدرة بعد حسم العنوان لصالح
  // التبويب. خاصة: لا مدخل ولا مدير (كBrave).
  if (page == "extensions" &&
      query.find("private=1") == std::string::npos) {
    bool ar = g_profile.Ar();
    std::string entry =
        std::string("<section class=\"storebar\" aria-label=\"") +
        (ar ? "مدير الإضافات الأصلي"
            : "Native extensions manager") +
        "\"><span class=\"dev-title\" "
        "style=\"color:inherit!important\">" +
        (ar ? "مدير الإضافات الأصلي"
            : "Native extensions manager") +
        "</span><span class=\"dev-note\">" +
        (ar ? "التثبيت المباشر من Chrome Web Store بزر "
              "Add to ONYX RUST وإدارة إضافات المتجر "
              "المثبتة"
            : "Install directly from the Chrome Web Store "
              "with Add to ONYX RUST; installed "
              "extensions appear in the unified list "
              "below with their state") +
        "</span><form class=\"install\">"
        "<a class=\"store-open\" href=\"onyx://extensions?"
        "action=native-manager\">" +
        (ar ? "فتح المدير الأصلي" : "Open native manager") +
        "</a></form></section>";
    size_t at = html.find("<main class=\"wrap\">");
    if (at != std::string::npos) {
      html.insert(at + std::string("<main class=\"wrap\">").size(),
                  entry);
      Log("EXTENSIONS_TAB",
          std::string("native-entry=1 lang=") +
              (g_profile.Ar() ? "ar" : "en"));
    } else {
      Log("EXTENSIONS_TAB", "native-entry=0 anchor-missing");
    }
  }
  // Fix D: كل صفحات Rust الداخلية (تنزيلات/إشارات/
  // مرحلتا 6 و7) تأخذ مظهر المحلل الواحد هنا، فلا
  // داكن/ذهبي منفصل عن الكروم والإعدادات.
  return ThemedInternalHtml(html);
}
std::string Stage45Action(const std::string& page,
                                 const std::string& query,
                                 const std::string& dir) {
  static thread_local char buf[4096];
  if (dir.empty()) {  // C6-PRIV: لا fallback للعادية أبدًا
    Log("STAGE45", "ACTION_REJECTED_NO_DIR page=" + page);
    return "ACTION_REJECTED_NO_DIR";
  }
  int n = (IsStage7Page(page) ? onyx_stage7_action
           : IsStage6Page(page) ? onyx_stage6_action
                                : onyx_stage45_action)(
      page.c_str(), dir.c_str(),
                              query.c_str(), buf, sizeof(buf));
  std::string log = n > 0 ? std::string(buf, n)
                          : (n == -2 ? "ACTION_LOG_TOO_LARGE" : "ACTION_FAILED");
  Log("STAGE45", log);  // سجل Rust بلا أسرار أبدًا
  // CORE-EXT-PIN-POPUP: نية pin من صفحة الإضافات تُطبَّق
  // فورًا في تفضيل Chromium الحي، لا عند الإقلاع وحده؛
  // مجلد غير بروفايل العادية (خاصة) لا يلمسها أبدًا.
  if (page == "extensions" && dir == g_profile_dir &&
      log.rfind("EXTENSION_NATIVE_PIN_QUEUED", 0) == 0)
    onyx_ext::SyncPinPending(dir);
  // CORE-EXT-IMMEDIATE-ACTIONS: طلب تبويب متحقق منه
  // في Rust ينفذه المضيف فورًا؛ النتيجة لنافذة
  // عادية مسجلة تحدّث الأسطح، وغيابها يسجّل Rust
  // وحده فلا نتيجة تضيع صامتة. خاصة dir مختلف فلا
  // طلب أصلًا (رفض Rust أعلى).
  if (page == "extensions" && dir == g_profile_dir) {
    for (const char* action : {"disable", "enable", "remove"}) {
      std::string prefix = std::string("EXTENSION_NATIVE_") +
                           (action == std::string("disable")
                                ? "DISABLE"
                                : action == std::string("enable")
                                      ? "ENABLE"
                                      : "REMOVE") +
                           "_REQUESTED id=";
      if (log.rfind(prefix, 0) == 0) {
        std::string id = log.substr(prefix.size());
        std::string act = action;
        onyx_ext::ImmediateExtAction(
            act, id,
            [act, id, dir](bool ok, const std::string& detail) {
              auto& handler = onyx_ext::ImmediateHandlerSlot();
              if (handler) {
                handler(act, id, ok, detail);
              } else {
                static thread_local char buf[512];
                int n = onyx_ext_immediate_result(
                    dir.c_str(), act.c_str(), id.c_str(),
                    ok ? 1 : 0, detail.c_str(), buf,
                    sizeof(buf));
                Log("EXT_IMMEDIATE_RESULT",
                    n > 0 ? std::string(buf, n)
                          : "result-failed");
              }
            });
        break;
      }
    }
  }
  return log;
}

// C6-INT-HOST + C6-FIX-HOST: قناة جسم POST لأفعال
// الأسرار (إغلاق REV2-02/REVSEC-01 من الطرف للطرف):
// مرحلتا 4 و5، ومرحلتا 6 و7 بعد وصول
// handle_action_body عندهما (C6-FIX-S67). الجسم يُقرأ
// من الطلب ويُمرر بطوله الصريح عبر FFI إلى
// handle_action_body مع علم الخاصة من المضيف نفسه؛
// لا يُسجَّل الجسم ولا أي جزء منه أبدًا، وتُصفَّر نسخة
// المضيف بعد التنفيذ. لا fetch_spec بعد فعل سر.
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
  int n = (IsStage7Page(page) ? onyx_stage7_action_body
           : IsStage6Page(page) ? onyx_stage6_action_body
                                : onyx_stage45_action_body)(
      page.c_str(), dir.c_str(),
      reinterpret_cast<const unsigned char*>(body.data()),
      static_cast<int>(body.size()), private_window ? 1 : 0, buf,
      sizeof(buf));
  std::string log = n > 0 ? std::string(buf, n)
                          : (n == -2 ? "ACTION_LOG_TOO_LARGE"
                                     : "ACTION_FAILED");
  Log(IsStage7Page(page) ? "STAGE7"
      : IsStage6Page(page) ? "STAGE6"
                           : "STAGE45",
      log);  // سجل Rust رموز فقط بلا أسرار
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
// مرحلة 7: مواصفة جلب من Rust (قد تحمل مفتاح المستخدم؛
// لا تُسجَّل أبدًا) واستقبال نتائج استخراج/جلب.
std::string Stage7FetchSpec(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir) {
  static thread_local std::vector<char> buf(1 << 20);
  if (dir.empty()) {  // لا مسارات نسبية لمجلد العمل الحالي
    Log("FETCH_SPEC_REJECTED_NO_DIR", page);
    return std::string();
  }
  int n = onyx_stage7_fetch_spec(page.c_str(), dir.c_str(), query.c_str(),
                                 buf.data(), static_cast<int>(buf.size()));
  if (n == -2) Log("FETCH_SPEC_TOO_LARGE", page);
  return n > 0 ? std::string(buf.data(), n) : std::string();
}
std::string Stage7Ingest(const std::string& kind,
                                const std::string& dir,
                                const std::string& meta,
                                const std::string& body) {
  static thread_local char buf[4096];
  if (dir.empty()) {
    Log("STAGE7", "INGEST_REJECTED_NO_DIR kind=" + kind);
    return "INGEST_REJECTED_NO_DIR";
  }
  int n = onyx_stage7_ingest(kind.c_str(), dir.c_str(), meta.c_str(),
                             body.data(), static_cast<int>(body.size()), buf,
                             sizeof(buf));
  std::string log = n > 0 ? std::string(buf, n)
                          : (n == -2 ? "INGEST_LOG_TOO_LARGE" : "INGEST_FAILED");
  Log("STAGE7", log);  // سجل Rust أعداد فقط بلا أسرار
  return log;
}
std::string UnescField7(const std::string& v) {
  std::string out;
  for (size_t i = 0; i < v.size(); ++i) {
    if (v[i] == '\\' && i + 1 < v.size()) {
      char c = v[++i];
      out += (c == 't' ? '\t' : c == 'n' ? '\n' : c == 'r' ? '\r' : c);
    } else {
      out += v[i];
    }
  }
  return out;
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
    // S6-09: «اسأل» يعيد الافتراضي ويمسح قرارًا سابقًا،
    // لا يتحول حظرًا صامتًا.
    ctx->SetContentSetting(
        f[0], f[0], type,
        f[2] == "allow" ? CEF_CONTENT_SETTING_VALUE_ALLOW
        : f[2] == "block" ? CEF_CONTENT_SETTING_VALUE_BLOCK
                          : CEF_CONTENT_SETTING_VALUE_DEFAULT);
    ++synced;
  }
  if (synced) Log("PERMISSION_SYNC", std::to_string(synced));
}

// حجب سكربتات موقع بإعداد محتوى Chromium نفسه (يشمل
// inline، لا الشبكي فقط كما Brave block scripts).
void SyncScriptsContentSetting(CefRefPtr<CefRequestContext> ctx,
                                      const std::string& host,
                                      bool blocked) {
  if (!ctx || host.empty()) return;
  for (const char* scheme : {"https://", "http://"}) {
    std::string origin = scheme + host;
    ctx->SetContentSetting(
        origin, origin, CEF_CONTENT_SETTING_TYPE_JAVASCRIPT,
        blocked ? CEF_CONTENT_SETTING_VALUE_BLOCK
                : CEF_CONTENT_SETTING_VALUE_DEFAULT);
  }
}

// مسح كوكيز/كاش على سياق النافذة صاحبة الفعل فقط،
// و«كل الوقت» فقط (S45-02/05): مدى جزئي لا يمسحهما كليًا.
void ClearHostData(const std::map<std::string, std::string>& params,
                          CefRefPtr<CefRequestContext> ctx) {
  // S6-02: بوابة تأكيد في المضيف نفسه قبل أي أثر جانبي،
  // لا اعتماد على رفض Rust وحده. ومدى غير صالح رفض (S6-05).
  auto act = params.find("action");
  auto confirm = params.find("confirm");
  if (act == params.end() || act->second != "clear" ||
      confirm == params.end() || confirm->second != "1") {
    Log("CLEAR_HOST_REJECTED_NO_CONFIRM", "");
    return;
  }
  auto range_it = params.find("range");
  std::string range = range_it == params.end() ? "" : range_it->second;
  if (range != "all" && range != "hour" && range != "day" &&
      range != "week") {
    Log("CLEAR_HOST_REJECTED_INVALID_RANGE", range);
    return;
  }
  if (range != "all") {
    Log("CLEAR_HOST_SKIPPED_PARTIAL_RANGE", range);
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
// TEAM12 PDF: إعداد Brave الثنائي (فتح/تنزيل) من
// Rust إلى تفضيل Chromium الفعلي قبل التنقل، مع
// قراءة راجعة مسجلة؛ الفشل معلن لا مخفي.
void ApplyPdfPreference(CefRefPtr<CefRequestContext> ctx,
                               const std::string& dir,
                               const char* label) {
  if (!ctx) {
    Log("PDF_PREF", std::string(label) + " no-context=1");
    return;
  }
  bool download = onyx_pdf_open_behavior(dir.c_str()) == 1;
  CefRefPtr<CefValue> value = CefValue::Create();
  value->SetBool(download);
  CefString pref_error;
  bool ok = ctx->SetPreference("plugins.always_open_pdf_externally",
                               value, pref_error);
  CefRefPtr<CefValue> read_back =
      ctx->GetPreference("plugins.always_open_pdf_externally");
  Log("PDF_PREF",
      std::string(label) + " always_open_pdf_externally=" +
          (download ? "true" : "false") + " set_ok=" + (ok ? "1" : "0") +
          " read_back=" +
          (read_back && read_back->GetType() == VTYPE_BOOL
               ? (read_back->GetBool() ? "true" : "false")
               : "unreadable"));
}
// CLAUSE40D-OPTIONS/بند 39: لا اقتراحات بحث
// إطلاقًا ولا طلب قبل Enter. NTP الأصلية التي
// يستبدل بها Chromium تبويب options عند
// تعطيل/إزالة إضافتها كانت تجلب
// www.google.com/complete/search?q= فارغًا
// (zero-suggest prefetch، مقاس netlog)،
// وبذر search.suggest_enabled=false في
// البروفايل أوقفها وحدها مقاسًا. يُفرض
// التفضيل كل إقلاع (global وخاصة) فلا
// يعيده سطح Chromium صامتًا؛ بحث Enter إلى
// محرك المستخدم لا يُمس.
void ApplyNoSuggestPreference(CefRefPtr<CefRequestContext> ctx,
                              const char* label) {
  if (!ctx) {
    Log("SUGGEST_PREF", std::string(label) + " no-context=1");
    return;
  }
  CefRefPtr<CefValue> value = CefValue::Create();
  value->SetBool(false);
  CefString pref_error;
  bool ok = ctx->SetPreference("search.suggest_enabled",
                               value, pref_error);
  CefRefPtr<CefValue> read_back =
      ctx->GetPreference("search.suggest_enabled");
  Log("SUGGEST_PREF",
      std::string(label) + " search.suggest_enabled=false" +
          " set_ok=" + (ok ? "1" : "0") + " read_back=" +
          (read_back && read_back->GetType() == VTYPE_BOOL
               ? (read_back->GetBool() ? "true" : "false")
               : "unreadable"));
}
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
      // حافظ على started الأصلي. S6-08: إلغاء/انقطاع CEF قد
      // يبلغ باسم فارغ وبايتات صفرية؛ لا يمسح الاسم ولا
      // البايتات المسجلة، وtotal=-1 يبقي القديم.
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
        new_f[1] = old_f[1];
        if (new_f[2].empty()) new_f[2] = old_f[2];
        if (new_f[3].empty()) new_f[3] = old_f[3];
        if ((state == "canceled" || state == "interrupted") &&
            std::strtoll(new_f[4].c_str(), nullptr, 10) <
                std::strtoll(old_f[4].c_str(), nullptr, 10))
          new_f[4] = old_f[4];
        if (total < 0) new_f[5] = old_f[5];
        row = new_f[0];
        for (size_t k = 1; k < new_f.size(); ++k) row += "\t" + new_f[k];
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

// S6-08: معرّفات CEF تتكرر عبر التشغيلات والنوافذ، فلا
// تصلح مفتاح سجل. لكل تنزيل حي معرّف سجل فريد فوق أكبر
// معرّف في downloads.txt وأي معرّف مستعمل الآن؛ الصفحة
// والتحكم يتعاملان بمعرّف السجل وحده. استئناف بعد إعادة
// تشغيل يعيد استعمال صفّه نفسه بدل صف مكرر.
static std::map<std::pair<std::string, uint32_t>, uint32_t>
    g_download_record_ids;  // (مجلد البيانات، معرّف CEF) -> سجل
static uint32_t NextDownloadRecordId(const std::string& dir) {
  static uint32_t counter = 0;
  uint32_t top = counter;
  std::ifstream in(dir + "/downloads.txt");
  std::string line;
  while (std::getline(in, line)) {
    uint32_t v = static_cast<uint32_t>(
        std::strtoul(line.c_str(), nullptr, 10));
    if (v > top) top = v;
  }
  for (const auto& kv : g_download_callbacks)
    if (kv.first > top) top = kv.first;
  for (const auto& kv : g_pending_downloads)
    if (kv.first > top) top = kv.first;
  for (const auto& kv : g_download_record_ids)
    if (kv.second > top) top = kv.second;
  counter = top + 1;
  return counter;
}
uint32_t RecordIdForDownload(const std::string& dir, uint32_t cef_id,
                                    const std::string& url) {
  auto key = std::make_pair(dir, cef_id);
  if (auto it = g_download_record_ids.find(key);
      it != g_download_record_ids.end())
    return it->second;
  uint32_t record = 0;
  long long now = static_cast<long long>(std::time(nullptr));
  for (size_t i = 0; i < g_resume_reuse.size(); ++i) {
    const auto& r = g_resume_reuse[i];
    if (now - std::get<3>(r) > 30) continue;  // طلب قديم لا يخطف تنزيلًا
    if (std::get<0>(r) == dir && std::get<1>(r) == url) {
      record = std::get<2>(r);
      g_resume_reuse.erase(g_resume_reuse.begin() + i);
      break;
    }
  }
  if (record == 0) record = NextDownloadRecordId(dir);
  g_download_record_ids[key] = record;
  return record;
}
void ForgetDownloadMapping(const std::string& dir, uint32_t record) {
  for (auto it = g_download_record_ids.begin();
       it != g_download_record_ids.end();) {
    if (it->first.first == dir && it->second == record)
      it = g_download_record_ids.erase(it);
    else
      ++it;
  }
}
std::string DataUrl(const std::string& html) {
  return "data:text/html;charset=utf-8," + UrlEncode(html);
}
// S7-01: صفحة مشغل Playlist من data: لا تجلب وسائط http
// أصلًا (أثبتته المراجعة: لا طلب يصل الخادم). المشغل يُكتب
// ملفًا محليًا في مجلد البيانات (بروفايل/خاصة) فيُحمَّل من
// أصل file: مميز فتُجلب وسائط http/https فعلًا ويتقدم
// التشغيل (مثبت باختبار media-state وطلبات الخادم)؛ عنوان
// التبويب يبقى onyx://playlist بلا query. الملف بصلاحيات
// 0600 منذ الإنشاء، باسم فريد لكل كتابة حتى لا تتصادم
// نوافذ/تبويبات، وتُمحى كلها عند إغلاق النافذة.
static std::map<std::string, std::vector<std::string>> g_player_files;
std::string InternalLoadUrl(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir,
                                   const std::string& html) {
  if (page == "playlist" && query.find("play=") != std::string::npos) {
    static int counter = 0;
    std::string path = dir + "/playlist-player-" +
                       std::to_string(static_cast<long long>(getpid())) +
                       "-" + std::to_string(++counter) + ".html";
    int fd = open(path.c_str(), O_WRONLY | O_CREAT | O_TRUNC, 0600);
    if (fd < 0) {
      Log("PLAYLIST_PLAYER_FILE_FAILED", "open");
      return DataUrl(html);
    }
    fchmod(fd, 0600);
    const char* data = html.data();
    size_t left = html.size();
    bool ok = true;
    while (left > 0) {
      long long n = write(fd, data, left);
      if (n <= 0) { ok = false; break; }
      data += n;
      left -= static_cast<size_t>(n);
    }
    close(fd);
    if (!ok) {
      Log("PLAYLIST_PLAYER_FILE_FAILED", "write");
      std::error_code ec;
      std::filesystem::remove(path, ec);
      return DataUrl(html);
    }
    // لا نمحي ملف تبويب آخر قد يعيد التحميل؛ الكل يُمحى
    // عند إغلاق النافذة صاحبة المجلد.
    g_player_files[dir].push_back(path);
    return "file://" + path;
  }
  return DataUrl(html);
}
bool IsPlayerFileUrl(const std::string& url) {
  return url.rfind("file://", 0) == 0 &&
         url.find("/playlist-player-") != std::string::npos;
}
void RemovePlayerFile(const std::string& dir) {
  auto it = g_player_files.find(dir);
  if (it == g_player_files.end()) return;
  std::error_code ec;
  for (const auto& path : it->second) std::filesystem::remove(path, ec);
  g_player_files.erase(it);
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
  // WSJR-06: بفر ديناميكي بحجم المدخل (ترميز
  // بحث قد يثلّثه) فلا يموت data أكبر من 64KiB
  // لصفحة تبويب جديد باقتطاع صامت، وحد صريح
  // 2MiB كحد رابط Chromium: فوقه رفض معلن بسجل
  // حجم فقط وabout:blank لا موت صامت ولا تسجيل
  // محتوى.
  constexpr size_t kMaxTypedInputBytes = 2 * 1024 * 1024;
  if (raw.size() > kMaxTypedInputBytes) {
    Log("RESOLVE_INPUT_TOO_LARGE",
        "bytes=" + std::to_string(raw.size()) +
            " limit=" + std::to_string(kMaxTypedInputBytes));
    return "about:blank";
  }
  std::vector<char> buf(raw.size() * 3 + 8192);
  int n = onyx_resolve_input(raw.c_str(), g_profile.search_engine.c_str(),
                             buf.data(), static_cast<int>(buf.size()));
  if (n > 0) return std::string(buf.data(), n);
  Log("RESOLVE_INPUT_FAILED", "code=" + std::to_string(n) +
                                  " bytes=" +
                                  std::to_string(raw.size()));
  return "about:blank";
}
static const char* kPageCss =
    "body{background:#0a0a0a;color:#fff;font-family:sans-serif;margin:0}"
    "a{color:#fff}h1{font-size:28px}.muted{color:#a8a8a8}";


// TEAM17: أسطح NTP/الإعدادات في ui_surfaces.h (نطاق الأسطح).
// أسطح TEAM17 static في ui_surfaces.h: تُضمَّن هنا مرة واحدة
// بأسماء داخلية، والغلافان الخارجيان بعدها مباشرة.
#define StartPageHtml StartPageHtmlImpl
#define SettingsHtml SettingsHtmlImpl
#include "ui_surfaces.h"
#undef StartPageHtml
#undef SettingsHtml
std::string StartPageHtml(int blocked, int edit_index,
                          bool private_window) {
  return StartPageHtmlImpl(blocked, edit_index, private_window);
}
std::string NormalizeSettingsSection(const std::string& raw) {
  static const char* kSecs[] = {
      "get-started", "profile",     "appearance", "content",
      "shields",     "privacy",     "web3",       "leo",
      "search-engine", "extensions", "autofill",  "languages",
      "downloads",   "accessibility", "system",   "reset",
      "about"};
  for (auto* s : kSecs)
    if (raw == s) return raw;
  return "get-started";
}
int NormalizeSettingsScroll(const std::string& raw) {
  if (raw.empty() || raw.size() > 7 ||
      raw.find_first_not_of("0123456789") != std::string::npos)
    return 0;
  int v = std::atoi(raw.c_str());
  return v < 0 ? 0 : (v > 100000 ? 100000 : v);
}
std::string SettingsHtml(const std::string& section, int scroll,
                         bool private_window) {
  return ThemedInternalHtml(SettingsHtmlImpl(
      NormalizeSettingsSection(section),
      scroll < 0 ? 0 : (scroll > 100000 ? 100000 : scroll),
      private_window));
}

// WAVE14-UI: صفحة onyx://apps الحقيقية (Brave:
// brave://apps) بدل فتح extensions كما موجة 13:
// بلاطات تطبيقات مدمجة تفتح صفحاتها الفعلية، وإضافات
// مثبتة فعلًا من السجل الموحد (سجل Chromium + يدوي لم
// يُرحَّل، نفس مصدر صفحة الإضافات) بحالتها، وبحث يرشّح
// البلاطات. سطح فاتح كإعدادات Brave. حد معلن: تشغيل
// إضافة كتطبيق مستقل غير متاح على CEF Alloy (نفس عائق
// صفحة الإضافات) فبلاطتها تفتح إدارتها، ومتجر Chrome
// غير متاح فلا بلاطة متجر وهمية.
static std::string AppsPageHtml(bool private_window) {
  bool ar = g_profile.Ar();
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
      " dir=" + (ar ? "rtl" : "ltr") +
      "><head><meta charset=utf-8><title>" +
      L("التطبيقات", "Apps") + "</title><style>"
      "*{box-sizing:border-box}"
      "body{background:#fff;color:#202124;margin:0;"
      "font-family:'Noto Sans Arabic','Segoe UI',sans-serif}"
      ".wrap{max-width:880px;margin:0 auto;padding:40px 24px 64px}"
      "h1{font-size:28px;font-weight:700;margin:0 0 6px}"
      ".muted{color:#5f6368;font-size:13.5px;line-height:1.6}"
      "h2{font-size:16px;font-weight:700;margin:34px 0 14px}"
      ".search{width:100%;max-width:420px;padding:11px 16px;"
      "border:1px solid #dadce0;border-radius:999px;font-size:14px;"
      "margin-top:18px;background:#f1f3f4;color:#202124;outline:none}"
      ".search:focus{background:#fff;border-color:#1a73e8}"
      ".grid{display:flex;flex-wrap:wrap;gap:8px}"
      ".tile{width:132px;padding:20px 8px 14px;border-radius:16px;"
      "text-decoration:none;color:#202124;text-align:center}"
      ".tile:hover{background:#f1f3f4}"
      ".tile .ic{width:64px;height:64px;margin:0 auto 12px;"
      "border-radius:18px;display:flex;align-items:center;"
      "justify-content:center;color:#fff}"
      ".tile .ic svg{width:34px;height:34px}"
      ".tile .nm{font-size:13.5px;font-weight:600;line-height:1.4;"
      "overflow-wrap:anywhere}"
      ".tile .sub{font-size:12px;color:#5f6368;margin-top:3px;"
      "line-height:1.45}"
      ".empty{color:#5f6368;font-size:14px;padding:8px 0}"
      "a.manage{color:#1a73e8;text-decoration:none;font-size:14px}"
      "</style></head><body><div class=wrap>";
  h += "<h1>" + L("التطبيقات", "Apps") + "</h1><p class=muted>" +
       L("تطبيقات ONYX RUST المدمجة وإضافاتك المثبتة في مكان واحد.",
         "ONYX RUST built-in apps and your installed extensions in one place.") +
       "</p><input class=search id=q type=search placeholder=\"" +
       L("ابحث في التطبيقات", "Search apps") + "\">";
  struct App {
    const char* url;
    const char* ar;
    const char* en;
    const char* sub_ar;
    const char* sub_en;
    const char* bg;
    const char* svg;
  };
  // أيقونات SVG بمساراتنا، بلاطات بألوان مميزة كما
  // شبكة brave://apps.
  static const App kApps[] = {
      {"onyx://wallet", "المحفظة", "Wallet", "Web3", "Web3", "#7c4dff",
       "<path d='M4 7a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v1h1a1 1 0 0 1 1 1v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z' fill='currentColor'/><circle cx='17' cy='13.5' r='1.6' fill='#7c4dff'/>"},
      {"onyx://leo", "مساعد ONYX", "ONYX Assistant", "واجهة فقط — بنموذجك", "Interface only — your model",
       "#fb542b",
       "<path d='M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z' fill='currentColor'/><path d='M18.5 15.5l.9 2.6 2.6.9-2.6.9-.9 2.6-.9-2.6-2.6-.9 2.6-.9z' fill='currentColor'/>"},
      {"onyx://talk", "المكالمات", "Talk", "مكالمات فيديو", "Video calls",
       "#1a73e8",
       "<rect x='3' y='7' width='12' height='10' rx='2' fill='currentColor'/><path d='M15 10.5l6-3.5v10l-6-3.5z' fill='currentColor'/>"},
      {"onyx://playlist", "قائمة التشغيل", "Playlist", "وسائط محفوظة",
       "Saved media", "#e8710a",
       "<path d='M9 18V6l10-2v11' fill='none' stroke='currentColor' stroke-width='2'/><circle cx='6.5' cy='18' r='2.5' fill='currentColor'/><circle cx='16.5' cy='15' r='2.5' fill='currentColor'/>"},
      {"onyx://rewards", "المكافآت", "Rewards", "Brave Rewards", "Rewards",
       "#d93025",
       "<path d='M12 4l9 16H3z' fill='currentColor'/>"},
      {"onyx://reader", "وضع القراءة", "Reader", "قراءة نظيفة",
       "Clean reading", "#188038",
       "<path d='M5 4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3z' fill='currentColor'/><path d='M8 8h8M8 12h8' stroke='#188038' stroke-width='1.8'/>"},
      {"onyx://extensions", "الإضافات", "Extensions",
       "تثبيت وإدارة", "Install & manage", "#5f6368",
       "<path d='M10 4a2 2 0 1 1 4 0v2h6v6h-2a2 2 0 1 0 0 4h2v4H4v-6h2a2 2 0 1 0 0-4H4V4z' fill='currentColor'/>"},
      {"onyx://settings", "الإعدادات", "Settings", "كل الإعدادات",
       "All settings", "#3c4043",
       "<circle cx='12' cy='12' r='3.4' fill='none' stroke='currentColor' stroke-width='2.2'/><path d='M12 2.8v3M12 18.2v3M2.8 12h3M18.2 12h3M5.5 5.5l2.1 2.1M16.4 16.4l2.1 2.1M18.5 5.5l-2.1 2.1M7.6 16.4l-2.1 2.1' stroke='currentColor' stroke-width='2.2' stroke-linecap='round'/>"},
  };
  h += "<h2>" + L("مدمجة", "Built-in") + "</h2><div class=grid>";
  for (const auto& app : kApps) {
    h += "<a class=tile href=\"" + std::string(app.url) +
         "\" data-name=\"" + HtmlEscape(L(app.ar, app.en)) +
         "\"><div class=ic style=\"background:" + app.bg +
         "\"><svg viewBox='0 0 24 24'>" + app.svg +
         "</svg></div><div class=nm>" + L(app.ar, app.en) +
         "</div><div class=sub>" + L(app.sub_ar, app.sub_en) +
         "</div></a>";
  }
  h += "</div><h2>" + L("إضافات مثبتة", "Installed extensions") +
       "</h2><div class=grid>";
  int installed = 0;
  int unregistered = 0;
  // EXTU-06: بلاطات «مثبتة» مسجلة أصلية أو يدوية
  // جاهزة ترحيل فقط؛ محظورة/يتيمة في قسم منفصل لا
  // تُعدّ مثبتة. خاصة: لا بلاطات عادية إطلاقًا.
  std::string blocked_tiles;
  if (!private_window) {
    for (auto& e : onyx_ext::UnifiedExtensions(g_profile_dir)) {
      bool is_installed =
          (e.source == "native" && e.registered) ||
          e.migration == "ready";
      if (is_installed && installed >= 64) continue;
      if (!is_installed && unregistered >= 64) continue;
      std::string letter = e.name.empty() ? "?" : e.name.substr(0, 1);
      std::string tile =
          "<a class=tile href=\"onyx://extensions\" data-name=\"" +
          HtmlEscape(e.name) +
          "\"><div class=ic style=\"background:#80868b;"
          "font-size:28px;font-weight:700\">" +
          HtmlEscape(letter) + "</div><div class=nm>" +
          HtmlEscape(e.name) + "</div><div class=sub>" +
          HtmlEscape(e.version) +
          (is_installed
               ? (e.enabled ? L(" · مفعّلة", " · enabled")
                            : L(" · معطلة", " · disabled"))
               : L(" · محظورة/غير مسجلة",
                   " · blocked/unregistered")) +
          "</div></a>";
      if (is_installed) {
        h += tile;
        installed++;
      } else {
        blocked_tiles += tile;
        unregistered++;
      }
    }
  }
  h += "</div>";
  if (installed == 0) {
    h += "<p class=empty>" +
         L("لا إضافات مثبتة بعد.", "No extensions installed yet.") +
         "</p>";
  }
  if (unregistered > 0) {
    h += "<h2>" +
         L("محظورة أو غير مسجلة", "Blocked or unregistered") +
         "</h2><div class=grid>" + blocked_tiles + "</div>";
  }
  h += "<p><a class=manage href=\"onyx://extensions\">" +
       L("إدارة الإضافات وتثبيتها ›", "Manage and install extensions ›") +
       "</a></p><p class=muted>" +
       L("بلاطة الإضافة تفتح إدارتها في صفحة الإضافات؛ "
         "التثبيت المباشر من المتجر في المدير الأصلي.",
         "An extension tile opens its management page; "
         "direct store install lives in the native manager.") +
       "</p></div><script>"
       "document.getElementById('q').addEventListener('input',"
       "function(e){var q=e.target.value.toLowerCase();"
       "document.querySelectorAll('.tile').forEach(function(t){"
       "t.style.display=t.dataset.name.toLowerCase()"
       ".includes(q)?'':'none';});});"
       "</script></body></html>";
  Log("APPS_PAGE", "builtin=8 installed=" + std::to_string(installed) +
                     " unregistered=" + std::to_string(unregistered));
  return h;
}

// صفحتا onyx://version وonyx://shortcuts (Brave: brave://version
// وbrave://settings/shortcuts) بقيم حقيقية من هذا البناء.
std::string HostPageHtml(const std::string& page, bool private_window) {
  if (page == "apps")
    return ThemedInternalHtml(AppsPageHtml(private_window));
  bool ar = g_profile.Ar();
  std::string h = "<!doctype html><html lang=" + g_profile.lang +
      " dir=" + (ar ? "rtl" : "ltr") +
      "><head><meta charset=utf-8><title>" + page + "</title><style>" +
      kPageCss +
      ".wrap{max-width:760px;margin:48px auto;padding:0 24px}"
      "table{border-collapse:collapse;width:100%}"
      "td{padding:10px 8px;border-bottom:1px solid #262626;font-size:14px}"
      "td.k{color:#a8a8a8;width:42%}"
      "kbd{background:#1f1f1f;border:1px solid #333;border-radius:6px;"
      "padding:2px 8px;font-family:monospace;font-size:12.5px}"
      "</style></head><body><div class=wrap>";
  if (page == "version") {
    h += "<h1>" + L("حول ONYX RUST", "About ONYX RUST") + "</h1><table>";
    auto row = [&](const std::string& k, const std::string& v) {
      h += "<tr><td class=k>" + k + "</td><td>" + HtmlEscape(v) + "</td></tr>";
    };
    row(L("المتصفح", "Browser"), "ONYX RUST (core, Linux/CEF proof build)");
    row("CEF", std::to_string(cef_version_info(0)) + "." +
                   std::to_string(cef_version_info(1)) + "." +
                   std::to_string(cef_version_info(2)));
    row("Chromium", std::to_string(cef_version_info(4)) + "." +
                        std::to_string(cef_version_info(5)) + "." +
                        std::to_string(cef_version_info(6)) + "." +
                        std::to_string(cef_version_info(7)));
    row(L("اللغة", "Language"), g_profile.lang);
    row(L("محرك البحث", "Search engine"), g_profile.search_engine);
    h += "</table><p class=muted>" +
         L("بناء محلي للإثبات؛ لا تثبيت ولا نشر بعد، والشكل المؤقت ليس النهائي.",
           "Local proof build; not installed or published, interim look is not final.") +
         "</p>";
  } else if (page == "customize") {
    // CORE-CUSTOMIZE: ضوابط NTP Brave القابلة محليًا
    // (clock/background/top-sites/search/stats/cards)
    // فوق إعدادات المظهر الموجودة؛ كل مفتاح له أثر
    // مرئي/سلوكي وحفظ بروفايل، لا مفتاح بلا أثر.
    auto toggle = [&](const char* key, bool on, const std::string& label) {
      h += "<tr><td>" + label +
           "</td><td><a role=switch aria-checked=" +
           (on ? "true" : "false") +
           " href=\"onyx://customize?set=" + key +
           (on ? ":false" : ":true") + "\">" +
           (on ? L("مفعّل — إيقاف", "On — turn off")
               : L("موقوف — تفعيل", "Off — turn on")) +
           "</a></td></tr>";
    };
    auto choices = [&](const char* key,
                       const std::vector<std::pair<std::string,
                                                   std::string>>& opts,
                       const std::string& current,
                       const std::string& label) {
      h += "<tr><td>" + label + "</td><td>";
      for (auto& o : opts)
        h += "<a class=\"choice" +
             std::string(o.first == current ? " sel" : "") +
             "\" href=\"onyx://customize?set=" + key + ":" +
             UrlEncode(o.first) + "\">" + o.second + "</a> ";
      h += "</td></tr>";
    };
    std::string sidebar_mode = g_profile.sidebar_mode;
    h += "<style>.wrap{margin:18px auto}h1{margin:0 0 8px;"
         "font-size:26px}td{padding:5px 8px}"
         ".choice{border:1px solid #444;border-radius:999px;"
         "padding:3px 12px;text-decoration:none;display:inline-block}"
         ".choice.sel{background:#e8eaed;color:#202124;font-weight:700}"
         ".swatches{display:flex;flex-wrap:wrap;gap:6px;margin:8px 0}"
         ".sw{width:26px;height:26px;border-radius:8px;display:block;"
         "border:2px solid #444}.sw.sel{border-color:#fff;"
         "outline:2px solid #c7b280}</style>";
    h += "<h1>" + L("تخصيص", "Customize") + "</h1><table>";
    toggle("show_clock", g_profile.show_clock,
           L("ساعة صفحة البداية", "New Tab clock"));
    if (g_profile.show_clock)
      choices("clock_format",
              {{"", L("افتراضي", "Default")},
               {"12", L("١٢ ساعة", "12-hour")},
               {"24", L("٢٤ ساعة", "24-hour")}},
              g_profile.clock_format,
              L("تنسيق الساعة", "Clock format"));
    toggle("show_background_image", g_profile.show_background_image,
           L("صورة خلفية صفحة البداية", "New Tab background image"));
    // CORE-CUSTOMIZE-BACKGROUND-LIST: قائمة محلية كما
    // backgroundImage.tsx/backgroundChooser.tsx (إضافة
    // متعددة حتى 48/عشوائي/اختيار/إزالة عنصر/إفراغ)
    // بحدود معلنة ومعاينة مصغرة؛ مخفي كله مع إيقاف
    // الصورة كما مختار Brave، وخاصة بلا قائمة/معاينة.
    if (g_profile.show_background_image) {
      h += "<tr><td>" +
           L("صور خلفية مخصصة", "Custom background images") +
           "<div class=muted>" +
           L("ملفات محلية JPG أو PNG أو GIF حتى 4MiB للصورة و48 صورة؛ تُنسخ إلى البروفايل.",
             "Local JPG, PNG or GIF files up to 4MiB each, 48 images; copied into your profile.") +
           "</div></td><td>" +
           CustomBackgroundControls("onyx://customize", true,
                                    private_window) +
           "</td></tr>";
    }
    // CUSR-04: «تالية» بلا أثر مرئي مع إيقاف الصورة أو
    // لون/مخصصة مختارة تغلبها فتختفي كما مختار Brave.
    if (g_profile.show_background_image &&
        g_profile.background_type == "brave")
      h += "<tr><td>" + L("خلفية صفحة البداية", "New Tab background") +
           "</td><td><a href=\"onyx://customize?action=bg-next\">" +
           L("التالية", "Next") + " (" +
           std::to_string(g_profile.background_index + 1) +
           "/4)</a></td></tr>";
    toggle("show_shortcuts", g_profile.show_shortcuts,
           L("اختصارات صفحة البداية", "New Tab shortcuts"));
    // CORE-NTP-FRECENCY: وضعا topSites.tsx (مفضلة
    // يدوية مقابل الأكثر زيارة من التاريخ المحلي)
    // يظهران عند تشغيل الاختصارات كما تنسيق الساعة.
    if (g_profile.show_shortcuts)
      choices("shortcuts_mode",
              {{"favorites", L("المفضلة", "Favorites")},
               {"frecency", L("الأكثر زيارة", "Frequently visited")}},
              g_profile.shortcuts_mode,
              L("مصدر الاختصارات", "Shortcuts source"));
    if (!g_profile.blocked_shortcuts.empty()) {
      h += "<tr><td>" +
           L("مواقع محجوبة من الاختصارات", "Hidden shortcut sites") +
           " (" + std::to_string(g_profile.blocked_shortcuts.size()) +
           ")</td><td>";
      // MTR-05: تراجع عن آخر محظور وحده كما Brave
      // (HandleUndoMostVisitedTileAction)، بجانب استعادة الكل.
      bool last_still_blocked = false;
      for (auto& b : g_profile.blocked_shortcuts)
        last_still_blocked = last_still_blocked ||
                             b == g_last_blocked_shortcut;
      if (last_still_blocked)
        h += "<a href=\"onyx://customize?action="
             "tile-undo-block\">" +
             L("تراجع عن آخر حجب", "Undo last hide") + "</a> ";
      h += "<a href=\"onyx://customize?action="
           "tile-restore-blocked\">" +
           L("استعادة الكل", "Restore all") + "</a></td></tr>";
    }
    toggle("show_search_box", g_profile.show_search_box,
           L("صندوق بحث صفحة البداية", "New Tab search box"));
    toggle("show_shields_stats", g_profile.show_stats,
           L("إحصاء الحجب", "Shields stats"));
    toggle("show_rewards", g_profile.show_rewards,
           L("بطاقة المكافآت", "Rewards card"));
    toggle("hide_all_widgets", g_profile.hide_all_widgets,
           L("إخفاء بطاقات الأدوات", "Hide widget cards"));
    choices("ntp_shows",
            {{"dashboard", L("لوحة المعلومات", "Dashboard")},
             {"homepage", L("الصفحة الرئيسية", "Homepage")},
             {"blankpage", L("صفحة فارغة", "Blank page")}},
            g_profile.ntp_shows,
            L("تُظهر صفحة البداية", "New Tab shows"));
    // CORE-CUSTOMIZE-NEXT: رئيسة Brave — زر Home ووجهته
    // وعنوان مخصص؛ الخيارات تختفي مع إيقاف الزر كما
    // toolbar.html، وحقل العنوان مع الوجهة المخصصة فقط.
    toggle("show_home_button", g_profile.show_home_button,
           L("زر الصفحة الرئيسية", "Home button"));
    if (g_profile.show_home_button) {
      choices("homepage_is_newtabpage",
              {{"true", L("صفحة علامة تبويب جديدة", "New Tab page")},
               {"false", L("عنوان مخصص", "Custom address")}},
              g_profile.homepage_is_newtabpage ? "true" : "false",
              L("وجهة زر الرئيسية", "Home button goes to"));
      if (!g_profile.homepage_is_newtabpage)
        h += "<tr><td>" +
             L("عنوان الصفحة الرئيسية", "Homepage address") +
             "</td><td><form onsubmit=\"location.href="
             "'onyx://customize?set=homepage_url:'"
             "+encodeURIComponent(this.u.value);return false\">"
             "<input name=u dir=ltr size=36 value=\"" +
             HtmlEscape(g_profile.homepage_url) +
             "\" placeholder=\"https://example.com\">"
             "<button type=submit>" + L("حفظ", "Save") +
             "</button></form></td></tr>";
    }
    toggle("bookmarks_bar", g_profile.bookmarks_bar,
           L("شريط الإشارات على صفحة البداية",
             "Bookmarks bar on New Tab"));
    toggle("bookmarks_bar_always", g_profile.bookmarks_bar_always,
           L("شريط الإشارات دائمًا", "Always show bookmarks bar"));
    toggle("vertical_tabs", g_profile.vertical_tabs,
           L("تبويبات عمودية", "Vertical tabs"));
    toggle("vertical_collapsed", g_profile.vertical_collapsed,
           L("طي التبويبات العمودية", "Collapsed vertical tabs"));
    choices("sidebar_mode",
            {{"on", L("تشغيل", "On")},
             {"autohide", L("إخفاء تلقائي", "Autohide")},
             {"off", L("إيقاف", "Off")}},
            sidebar_mode, L("الشريط الجانبي", "Sidebar"));
    h += "</table>";
    // CUSR-04: مختار اللون كله مخفي مع إيقاف الصورة
    // كما backgroundImage.tsx في الأصل.
    if (g_profile.show_background_image) {
    h += "<h2>" +
         L("لون خلفية صفحة البداية", "New Tab background color") +
         "</h2><div class=swatches>";
    // عينة الصورة أولًا (قيمة فارغة) ثم صلب/تدرج Brave.
    h += "<a class=\"sw" +
         std::string(g_profile.background_type == "brave" ? " sel" : "") +
         "\" style=\"background:linear-gradient(135deg,#7fb3b0,#151E9A)\""
         " title=\"" +
         L("صورة", "Image") +
         "\" aria-label=\"" + L("صورة", "Image") +
         "\" href=\"onyx://customize?set=background_color:\"></a>";
    for (auto* c : onyx::kNtpSolidBackgrounds)
      h += "<a class=\"sw" +
           std::string(g_profile.background_type == "color" &&
                       g_profile.background_color == c ? " sel" : "") +
           "\" style=\"background:" + c + "\" title=\"" + c +
           "\" aria-label=\"" + c +
           "\" href=\"onyx://customize?set=background_color:" +
           UrlEncode(c) + "\"></a>";
    for (auto* c : onyx::kNtpGradientBackgrounds)
      h += "<a class=\"sw" +
           std::string(g_profile.background_type == "color" &&
                       g_profile.background_color == c ? " sel" : "") +
           "\" style=\"background:" + c + "\" title=\"" +
           L("تدرج", "Gradient") + "\" aria-label=\"" +
           L("تدرج", "Gradient") +
           "\" href=\"onyx://customize?set=background_color:" +
           UrlEncode(c) + "\"></a>";
    h += "</div>";
    }
    h += "<p><a href=\"onyx://settings\">" +
         L("كل الإعدادات", "All settings") + "</a></p>";
  } else if (page == "vpn") {
    h += "<h1>" + L("VPN — ملغى", "VPN — cancelled") + "</h1><p>" +
         L("VPN ملغى بقرار صريح في هذا المتصفح؛ لا خدمة VPN ولا وعد بها هنا.",
           "VPN is cancelled by explicit decision in this browser; no VPN service or promise here.") +
         "</p>";
  } else {
    h += "<h1>" + L("اختصارات لوحة المفاتيح", "Keyboard shortcuts") + "</h1><table>";
    const struct { const char* keys; const char* ar; const char* en; } kRows[] = {
        {"Ctrl+T", "تبويب جديد", "New tab"},
        {"Ctrl+Shift+T", "إعادة فتح آخر تبويب مغلق", "Reopen last closed tab"},
        {"Ctrl+W", "إغلاق التبويب", "Close tab"},
        {"Ctrl+Shift+W", "إغلاق النافذة", "Close window"},
        {"Ctrl+N / Ctrl+Shift+N", "نافذة جديدة / خاصة", "New window / private"},
        {"Ctrl+Tab / Ctrl+Shift+Tab", "التبويب التالي / السابق", "Next / previous tab"},
        {"Ctrl+PageDown / PageUp", "التبويب التالي / السابق", "Next / previous tab"},
        {"Ctrl+Shift+PageDown / PageUp", "نقل التبويب", "Move tab"},
        {"Ctrl+1…8 / Ctrl+9", "تبويب برقمه / الأخير", "Tab by number / last"},
        {"Ctrl+L", "شريط العنوان", "Address bar"},
        {"Ctrl+R", "إعادة تحميل", "Reload"},
        {"Ctrl+F", "بحث في الصفحة", "Find in page"},
        {"Ctrl+D", "إضافة إشارة", "Bookmark this tab"},
        {"Ctrl+H", "السجل", "History"},
        {"Ctrl+J", "التنزيلات", "Downloads"},
        {"Ctrl+Shift+O", "الإشارات", "Bookmarks"},
        {"Ctrl+Shift+B", "شريط الإشارات دائمًا", "Always show bookmarks bar"},
        {"Ctrl+P", "طباعة", "Print"},
        {"Ctrl+S", "حفظ الصفحة HTML", "Save page as HTML"},
        {"Ctrl+U", "مصدر الصفحة", "View page source"},
        {"Ctrl+Shift+I", "أدوات المطور", "Developer tools"},
        {"Ctrl++ / Ctrl+- / Ctrl+0", "تكبير / تصغير / ضبط", "Zoom in / out / reset"},
    };
    for (auto& r : kRows)
      h += "<tr><td><kbd>" + std::string(r.keys) + "</kbd></td><td>" +
           L(r.ar, r.en) + "</td></tr>";
    h += "</table>";
  }
  h += "</div></body></html>";
  return ThemedInternalHtml(h);  // Fix D
}
std::string InternalPageHtml(const std::string& page,
                                    const std::vector<std::string>& history,
                                    bool bookmarks_bar,
                                    const std::string& settings_section,
                                    int settings_scroll,
                                    bool private_window) {
  if (page == "Settings")
    return SettingsHtml(settings_section.empty() ? "get-started"
                                                 : settings_section,
                        settings_scroll, private_window);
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
  return ThemedInternalHtml(h);  // Fix D
}
