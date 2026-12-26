// EXT-002: إضافات Chromium الأصلية في المنتج.
// التثبيت/التشغيل/التحديث لخدمة إضافات Chromium نفسها
// (متجر Google بزر «Add to ONYX RUST» بهويتنا كما يعيد
// Brave تسميته لهويته، EXT-001)؛ هنا فقط:
// نافذة Chrome style للمدير/المتجر/popup، وقراءة
// السجل الموحد (سجل Chromium نفسه عبر جسر Rust،
// CORE-EXT-REGISTRY-UNIFY) لشريط الأدوات وapps
// والتثبيت (pin) في تفضيل Chromium نفسه. لا متجر خاص
// ولا سجل يدوي ثانٍ يتباعد عن صفحة التبويب.
#pragma once

#include "stage7_json_path.h"

namespace onyx_ext {

struct NativeExtension {
  std::string id, name, version, popup, icon_path;
  bool pinned = false;
  bool enabled = true;
  bool registered = true;
  std::string source = "native";
  // EXTU-06: native/ready/blocked:<code> من Rust.
  std::string migration = "native";
};


// استخراج قيمة نصية JSON بسيطة "key":"value" (manifest
// موثوق من Chromium؛ لا محلل عام هنا).
inline std::string JsonStr(const std::string& s, const std::string& key,
                           size_t from = 0) {
  std::string pat = "\"" + key + "\"";
  size_t k = s.find(pat, from);
  if (k == std::string::npos) return "";
  size_t c = s.find(':', k + pat.size());
  if (c == std::string::npos) return "";
  size_t q = s.find('"', c);
  if (q == std::string::npos) return "";
  std::string out;
  for (size_t i = q + 1; i < s.size() && s[i] != '"'; ++i) {
    if (s[i] == '\\' && i + 1 < s.size()) ++i;
    out += s[i];
  }
  return out;
}

// CORE-EXT-PIN-POPUP: pin حقيقة Chromium لا ملف ONYX.
// التفضيل `extensions.toolbar.pinned_extensions`
// (ExtensionPrefs::Get/SetPinnedExtensions في الأصل؛
// Brave يراقبه في extensions_settings_bridge.cc:76).
// أثناء التشغيل Chromium يملك Preferences في الذاكرة،
// فالكتابة عبر CefPreferenceManager::SetPreference على
// السياق العام وحده (كتابة الملف من تحته تُدهس)، ونية
// التبديل في `extensions-pin-pending.txt` (id\t0/1
// [\tapplied]) حتى تُطبَّق حيًا أو عند الإقلاع قبل CEF
// (Rust apply_startup يستورد legacy أيضًا). أسطر خردة
// الملفين تبقى ببايتاتها ونهاياتها حرفيًا كما EXTURR-05.
inline const char* kPinnedExtensionsPref =
    "extensions.toolbar.pinned_extensions";
inline std::vector<std::string> RawSegments(const std::string& path) {
  std::string bytes = ReadFile(path);
  std::vector<std::string> segments;
  size_t start = 0;
  for (size_t i = 0; i < bytes.size(); ++i)
    if (bytes[i] == '\n') {
      segments.push_back(bytes.substr(start, i - start + 1));
      start = i + 1;
    }
  if (start < bytes.size()) segments.push_back(bytes.substr(start));
  return segments;
}
inline std::string SegmentContent(const std::string& segment) {
  std::string c = segment;
  if (!c.empty() && c.back() == '\n') c.pop_back();
  if (!c.empty() && c.back() == '\r') c.pop_back();
  return c;
}
inline std::string DominantTerminator(
    const std::vector<std::string>& segments) {
  size_t crlf = 0, lf = 0;
  for (auto& segment : segments) {
    if (segment.size() >= 2 &&
        segment.compare(segment.size() - 2, 2, "\r\n") == 0)
      ++crlf;
    else if (!segment.empty() && segment.back() == '\n')
      ++lf;
  }
  return (crlf > 0 && crlf >= lf) ? "\r\n" : "\n";
}
// PINPRRRRR-01: WriteSegments في stage7_json_path.h
// المشحونة (كتابة ذرية بمؤقت حصري وrename يستبدل
// مدخل الهدف نفسه) لتُختبر وحدويًا على الترويسة
// نفسها؛ كان ofstream trunc هنا يتبع رابط pending
// الصالح إلى Preferences فيفسدها حيًا.
inline bool ExtPrefsReadable(const std::string& profile) {
  return PrefsFileReadable(profile + "/Default/Preferences") &&
         PrefsFileReadable(profile + "/Default/Secure Preferences");
}
// قائمة pin من ملف Preferences وحده بمسارها الحقيقي
// (حالة ملتزمة على القرص؛ أثناء التشغيل قد تتأخر عن
// التفضيل الحي).
inline std::set<std::string> PinnedIdsFromPrefsFile(
    const std::string& profile) {
  std::set<std::string> ids;
  // PINPRR-02 + PINPRRRR-01: مستند غير مقروء الشكل
  // أو بخطأ نظام ملفات (حلقة/ENOTDIR) لا قائمة منه
  // كما Rust read_prefs، لا قائمة جزئية ولا غيابًا.
  std::string prefs;
  if (ReadClassifiedFile(profile + "/Default/Preferences",
                         &prefs) != ClassifiedRead::kPresent ||
      !PrefsFileReadable(profile + "/Default/Preferences"))
    return ids;
  auto r = JsonAtPath(
      prefs, {"extensions", "toolbar", "pinned_extensions"});
  if (!r.valid || !r.found || !r.is_string_array) return ids;
  for (auto& id : r.strings)
    if (IsExtId(id)) ids.insert(id);
  return ids;
}
// PINPRRR-01/02: مجموعة سطح المضيف هي PinSurfaceIds
// في stage7_json_path.h المشحونة (دلالة أهلية واحدة:
// Secure يدهس عند إدخاله، وPreferences يحسم عند
// غيابه أو عدم قراءة Secure، والمجهول يبقي سطح قائمة
// التفضيل وحده لا legacy/pending، ويتيم pending لا
// سطح له قبل الحسم) مرآة pinned_extension_ids في
// Rust، فاتجاه التبديل واحد على كل الأسطح.
inline std::set<std::string> PinnedIds(const std::string& profile) {
  return PinSurfaceIds(profile);
}
inline CefRefPtr<CefRequestContext> PinPrefContext(
    CefRefPtr<CefRequestContext> browser_ctx) {
  // سياق المتصفح (بروفايل) قد يسجّل تفضيلات Chrome
  // حيث لا يسجّلها السياق العام في Alloy؛ الأولوية
  // لمن يعرف التفضيل فعلًا.
  if (browser_ctx &&
      browser_ctx->HasPreference(kPinnedExtensionsPref))
    return browser_ctx;
  return CefRequestContext::GetGlobalContext();
}
inline bool PrefPinnedList(
    std::vector<std::string>* out,
    CefRefPtr<CefRequestContext> browser_ctx = nullptr) {
  auto ctx = PinPrefContext(browser_ctx);
  if (!ctx) return false;
  auto value = ctx->GetPreference(kPinnedExtensionsPref);
  // تفضيل لم يُكتب بعد قيمته الافتراضية قائمة فارغة؛
  // CEF يرجعها null لا قائمة (مقاس حيًا: أول pin على
  // بروفايل بلا تفضيل كان لا يُطبَّق أبدًا).
  if (!value || value->GetType() == VTYPE_NULL) {
    out->clear();
    return ctx->HasPreference(kPinnedExtensionsPref);
  }
  if (value->GetType() != VTYPE_LIST) return false;
  auto list = value->GetList();
  if (!list) return false;
  out->clear();
  for (size_t i = 0; i < list->GetSize(); ++i) {
    std::string id = list->GetString(i).ToString();
    if (IsExtId(id) &&
        std::find(out->begin(), out->end(), id) == out->end())
      out->push_back(id);
  }
  return true;
}
// تطبيق نيات pin في تفضيل Chromium الحي وحسمها: نية
// مطبَّقة انعكست في ملف Preferences تُحذف، وإن خالفها
// التفضيل الحي فتغيير أصلي أحدث غلبها فتُحذف معلنة
// (لا تحجب تغيير المدير/الأصل). فشل SetPreference يبقي
// النية للإقلاع/محاولة لاحقة بلا ادعاء. يرجع تغيّرًا
// يستحق تحديث الكروم.
inline bool SyncPinPending(
    const std::string& profile,
    CefRefPtr<CefRequestContext> browser_ctx = nullptr) {
  // PINPRRRRR-01: alias مزروع منتصف الجلسة بين أيٍّ
  // من ملفات pin/Preferences/Secure وملف آخر يُجسَّد
  // ببايتاته قبل أي كتابة أو SetPreference يحرّك
  // التزام Chromium، فلا يفسد الهدف ولا تضيع النية.
  if (int materialized = MaterializePinAliases(profile))
    Log("EXT_PIN_ALIAS",
        "materialized=" + std::to_string(materialized));
  std::string path = profile + "/extensions-pin-pending.txt";
  // PINPRRRR-01: نية غير مقروءة بخطأ نظام ملفات
  // معلنة بمهلة ولو لا سطر يُقرأ منها أصلًا.
  if (!PinFilesReadable(profile)) {
    static double last_pin_files_diag = -10000;
    if (ElapsedMs() - last_pin_files_diag > 5000) {
      last_pin_files_diag = ElapsedMs();
      Log("EXT_PIN_SYNC", "pin_files_unreadable=1");
    }
    return false;
  }
  auto segments = RawSegments(path);
  bool any = false;
  for (auto& segment : segments) {
    PinPending pending;
    if (ParsePinPending(SegmentContent(segment), &pending)) any = true;
  }
  if (!any) return false;
  // PINP-03: فساد Preferences/Secure أثناء الجلسة
  // كما الإقلاع والخروج: لا كتابة ولا حذف نية،
  // وتبقى لإعادة المحاولة معلنة بمهلة.
  if (!ExtPrefsReadable(profile)) {
    static double last_unreadable_diag = -10000;
    if (ElapsedMs() - last_unreadable_diag > 5000) {
      last_unreadable_diag = ElapsedMs();
      Log("EXT_PIN_SYNC", "prefs_unreadable=1");
    }
    return false;
  }
  auto ctx = PinPrefContext(browser_ctx);
  std::vector<std::string> pref;
  bool pref_ok = PrefPinnedList(&pref, browser_ctx);
  if (!pref_ok) {
    // تشخيص معلن بمهلة: نية بلا تطبيق حي تبقى
    // للإقلاع، والسجل يقول لماذا.
    static double last_diag = -10000;
    if (ElapsedMs() - last_diag > 5000) {
      last_diag = ElapsedMs();
      Log("EXT_PIN_SYNC",
          std::string("pref_ok=0 has_pref=") +
              (ctx && ctx->HasPreference(kPinnedExtensionsPref)
                   ? "1"
                   : "0") +
              " can_set=" +
              (ctx && ctx->CanSetPreference(kPinnedExtensionsPref)
                   ? "1"
                   : "0") +
              " browser_has=" +
              (browser_ctx &&
                       browser_ctx->HasPreference(
                           kPinnedExtensionsPref)
                   ? "1"
                   : "0"));
    }
  }
  auto file_ids = PinnedIdsFromPrefsFile(profile);
  std::string terminator = DominantTerminator(segments);
  std::vector<std::string> out;
  bool changed = false;
  // محاولة فاشلة لا تُعاد كل PushChromeState؛ مهلة قصيرة.
  static std::map<std::string, double> last_fail;
  for (auto& segment : segments) {
    PinPending pending;
    if (!ParsePinPending(SegmentContent(segment), &pending)) {
      out.push_back(segment);
      continue;
    }
    bool in_pref =
        std::find(pref.begin(), pref.end(), pending.id) != pref.end();
    // PINPRRRR-03: بوابة إسقاط غير المؤهل قبل فروع
    // applied كلها: نية تثبيت applied فعّالة لغير
    // مؤهل تسقط معلنة هنا لا عند حسم الإقلاع/الخروج
    // وحده، ولا تدخل تفضيل Chromium الحي. فكّ
    // التثبيت يبقى مطبقًا: إزالة يتيم تنظيف لا سطح.
    if (PinIntentDroppedIneligible(
            pending,
            PinEligibilityForProfile(profile, pending.id))) {
      Log("EXT_PIN_DROPPED", pending.id + " ineligible");
      changed = true;
      continue;
    }
    if (pending.applied && pref_ok && in_pref != pending.pinned) {
      Log("EXT_PIN_NATIVE_OVERRIDE",
          pending.id + (in_pref ? " pinned" : " unpinned"));
      changed = true;
      continue;  // تغيير أصلي أحدث غلب النية.
    }
    if (pending.applied &&
        (file_ids.count(pending.id) > 0) == pending.pinned) {
      changed = true;
      continue;  // التزمها Chromium في الملف؛ حُسمت.
    }
    if (pending.applied &&
        !PinPendingEffective(pending, PrefsMtimeMs(profile))) {
      // PINP-02: applied تاريخي (بلا ختم أو ملف
      // التفضيل أحدث من ختمه) والتفضيل يخالفه: تغيير
      // أصلي أحدث غلبه، فلا إعادة فرض ويُحذف معلنًا.
      Log("EXT_PIN_HISTORY_DROPPED",
          pending.id + (pending.pinned ? " pinned" : " unpinned"));
      changed = true;
      continue;
    }
    if (!pending.applied && ctx && pref_ok) {
      double now = ElapsedMs();
      auto failed = last_fail.find(pending.id);
      if (failed == last_fail.end() || now - failed->second > 5000) {
        std::vector<std::string> next = pref;
        if (pending.pinned) {
          if (!in_pref) next.push_back(pending.id);
        } else {
          next.erase(std::remove(next.begin(), next.end(), pending.id),
                     next.end());
        }
        auto list = CefListValue::Create();
        list->SetSize(next.size());
        for (size_t i = 0; i < next.size(); ++i)
          list->SetString(i, next[i]);
        auto value = CefValue::Create();
        value->SetList(list);
        CefString error;
        bool ok = ctx->SetPreference(kPinnedExtensionsPref, value, error);
        std::vector<std::string> read_back;
        bool read_ok = PrefPinnedList(&read_back, browser_ctx);
        bool reflected = read_ok &&
            ((std::find(read_back.begin(), read_back.end(), pending.id) !=
              read_back.end()) == pending.pinned);
        Log("EXT_PIN",
            pending.id + (pending.pinned ? " pinned" : " unpinned") +
                " set_ok=" + (ok ? "1" : "0") +
                " read_back=" + (reflected ? "1" : "0") +
                " has_pref=" +
                (ctx->HasPreference(kPinnedExtensionsPref) ? "1" : "0") +
                " can_set=" +
                (ctx->CanSetPreference(kPinnedExtensionsPref) ? "1" : "0"));
        if (ok && reflected) {
          pref = next;
          pending.applied = true;
          pending.applied_at_ms = NowMs();
          changed = true;
          last_fail.erase(pending.id);
        } else {
          last_fail[pending.id] = now;
        }
      }
    }
    std::string line = pending.id + "\t" + (pending.pinned ? "1" : "0") +
                       (pending.applied ? "\tapplied" : "") +
                       (pending.applied && pending.applied_at_ms >= 0
                            ? "\t" + std::to_string(pending.applied_at_ms)
                            : "") +
                       terminator;
    out.push_back(line);
  }
  if (out != segments) {
    if (out.empty()) {
      std::error_code ec;
      std::filesystem::remove(path, ec);
      if (ec) Log("EXT_PIN_SYNC", "write_failed=1");
    } else if (!WriteSegments(path, out)) {
      Log("EXT_PIN_SYNC", "write_failed=1");
    }
  }
  return changed;
}
// تبديل pin من شريط الأدوات/قائمة puzzle/قائمة
// السياق: قرار واحد مشحون (DecidePinToggle مرآة
// queue_pin_toggle في Rust)؛ الرفض يرجع للمستدعي
// ليعلنه مرئيًا للمستخدم لا سجلًا وحده
// (PINPRRRR-03)، ولا نية تُكتب عند أي رفض فلا
// تبقى بعد الخروج (PINPRRRR-01). legacy لا يُمس
// أثناء التشغيل وخردته محفوظة.
inline PinToggleDecision TogglePinned(const std::string& profile,
                                      const std::string& id) {
  // PINPRRRRR-01: تجسيد alias قبل قرار التبديل
  // وكتابته كما SyncPinPending وqueue_pin_toggle.
  if (int materialized = MaterializePinAliases(profile))
    Log("EXT_PIN_ALIAS",
        "materialized=" + std::to_string(materialized));
  PinToggleDecision decision = DecidePinToggle(profile, id);
  if (decision == PinToggleDecision::kRefusedPrefsUnreadable) {
    Log("EXT_PIN_TOGGLE_REFUSED", "prefs-unreadable id=" + id);
    return decision;
  }
  if (decision == PinToggleDecision::kRefusedPinFilesUnreadable) {
    Log("EXT_PIN_TOGGLE_REFUSED", "pin-files-unreadable id=" + id);
    return decision;
  }
  if (decision == PinToggleDecision::kRefusedIneligible) {
    Log("EXT_PIN_TOGGLE_REFUSED", "pin-ineligible id=" + id);
    return decision;
  }
  bool desired = decision == PinToggleDecision::kPin;
  std::string path = profile + "/extensions-pin-pending.txt";
  auto segments = RawSegments(path);
  std::string terminator = DominantTerminator(segments);
  std::vector<std::string> out;
  for (auto& segment : segments) {
    PinPending pending;
    if (ParsePinPending(SegmentContent(segment), &pending) &&
        pending.id == id)
      continue;
    out.push_back(segment);
  }
  if (!out.empty() && out.back().back() != '\n') out.back() += terminator;
  out.push_back(id + "\t" + (desired ? "1" : "0") + terminator);
  if (!WriteSegments(path, out)) {
    Log("EXT_PIN_TOGGLE_REFUSED", "pending-write-failed id=" + id);
    return PinToggleDecision::kRefusedWriteFailed;
  }
  SyncPinPending(profile);
  return decision;
}

inline std::vector<NativeExtension> InstalledDiskFallback(const std::string& profile) {
  std::vector<NativeExtension> out;
  auto pinned = PinnedIds(profile);
  std::error_code ec;
  std::filesystem::path base =
      std::filesystem::path(profile) / "Default" / "Extensions";
  if (!std::filesystem::is_directory(base, ec)) return out;
  for (auto& id_dir : std::filesystem::directory_iterator(base, ec)) {
    if (!id_dir.is_directory(ec)) continue;
    std::string id = id_dir.path().filename().string();
    if (id.size() != 32) continue;
    // أحدث مجلد إصدار (اسم <version>_0).
    std::filesystem::path best;
    for (auto& ver : std::filesystem::directory_iterator(id_dir.path(), ec))
      if (ver.is_directory(ec) &&
          std::filesystem::exists(ver.path() / "manifest.json", ec) &&
          ver.path().filename().string() > best.filename().string())
        best = ver.path();
    if (best.empty()) continue;
    std::string manifest = ReadFile(best / "manifest.json");
    NativeExtension e;
    e.id = id;
    e.version = JsonStr(manifest, "version");
    e.name = JsonStr(manifest, "name");
    if (e.name.rfind("__MSG_", 0) == 0) {
      std::string key = e.name.substr(6, e.name.size() - 8);
      for (const char* loc : {"en", "en_US"}) {
        std::string msgs = ReadFile(best / "_locales" / loc /
                                    "messages.json");
        std::string v = JsonStr(msgs, "message", msgs.find("\"" + key + "\""));
        if (!v.empty()) { e.name = v; break; }
      }
      if (e.name.rfind("__MSG_", 0) == 0) e.name = id;
    }
    size_t action = manifest.find("\"action\"");
    if (action != std::string::npos)
      e.popup = JsonStr(manifest, "default_popup", action);
    std::string icon;
    size_t icons = manifest.find("\"icons\"");
    if (icons != std::string::npos) {
      icon = JsonStr(manifest, "48", icons);
      if (icon.empty()) icon = JsonStr(manifest, "128", icons);
      if (icon.empty()) icon = JsonStr(manifest, "16", icons);
    }
    if (!icon.empty() && std::filesystem::exists(best / icon, ec))
      e.icon_path = (best / icon).string();
    e.pinned = pinned.count(id) > 0;
    out.push_back(e);
  }
  std::sort(out.begin(), out.end(),
            [](const NativeExtension& a, const NativeExtension& b) {
              return a.name < b.name;
            });
  return out;
}


// CORE-EXT-REGISTRY-UNIFY: السجل الموحد من Rust وحده
// (onyx_unified_extensions_tsv فوق سجل Chromium +
// يدوي لم يُرحَّل) فلا مرآة قراءة C++ تتباعد عن صفحة
// التبويب. Installed لشريط الأدوات/puzzle: أصلية
// مسجلة فقط (popup حقيقي)؛ UnifiedTiles لapps: الكل.
inline std::vector<NativeExtension> UnifiedExtensions(
    const std::string& profile) {
  static thread_local std::vector<char> buf(1 << 20);
  int n = onyx_unified_extensions_tsv(profile.c_str(), buf.data(),
                                      static_cast<int>(buf.size()));
  std::vector<NativeExtension> out;
  if (n < 0) {
    Log("EXT_REGISTRY", "unified-tsv-failed disk-fallback");
    return InstalledDiskFallback(profile);
  }
  std::string text(buf.data(), n);
  size_t start = 0;
  while (start < text.size()) {
    size_t nl = text.find('\n', start);
    std::string line = text.substr(
        start, nl == std::string::npos ? std::string::npos : nl - start);
    start = nl == std::string::npos ? text.size() : nl + 1;
    if (line.empty()) continue;
    std::vector<std::string> f;
    size_t st = 0;
    while (true) {
      size_t t = line.find('\t', st);
      if (t == std::string::npos) { f.push_back(line.substr(st)); break; }
      f.push_back(line.substr(st, t - st));
      st = t + 1;
    }
    if (f.size() != 9 && f.size() != 10) continue;
    NativeExtension e;
    e.id = f[0]; e.name = f[1]; e.version = f[2];
    e.popup = f[3]; e.icon_path = f[4];
    e.enabled = f[5] == "1";
    e.pinned = f[6] == "1";
    e.source = f[7];
    e.registered = f[8] == "1";
    if (f.size() == 10) e.migration = f[9];
    out.push_back(e);
  }
  return out;
}
inline std::vector<NativeExtension> Installed(const std::string& profile) {
  std::vector<NativeExtension> out;
  for (auto& e : UnifiedExtensions(profile))
    if (e.source == "native" && e.registered) out.push_back(e);
  return out;
}

inline std::string IconDataUri(const std::string& path) {
  if (path.empty()) return "";
  std::string bytes = ReadFile(path);
  if (bytes.empty() || bytes.size() > 262144) return "";
  static const char* kB64 =
      "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  std::string out = "data:image/png;base64,";
  for (size_t i = 0; i < bytes.size(); i += 3) {
    unsigned v = (unsigned char)bytes[i] << 16;
    if (i + 1 < bytes.size()) v |= (unsigned char)bytes[i + 1] << 8;
    if (i + 2 < bytes.size()) v |= (unsigned char)bytes[i + 2];
    out += kB64[(v >> 18) & 63];
    out += kB64[(v >> 12) & 63];
    out += i + 1 < bytes.size() ? kB64[(v >> 6) & 63] : '=';
    out += i + 2 < bytes.size() ? kB64[v & 63] : '=';
  }
  return out;
}

// Chrome BrowserView واحد داخل النافذة الرئيسية
// (Chrome style) للمدير/المتجر/popup: نافذة Chrome
// منفصلة بجانب الرئيسية تنهار (مثبت InstaBox2)،
// وAlloy window ترفض Chrome view. يُنشأ قبل أول
// تبويب ويُخفى؛ إظهاره يخفي عرض التبويب النشط.
class ExtViewDelegate : public CefBrowserViewDelegate {
 public:
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_CHROME;
  }
  CefSize GetPreferredSize(CefRefPtr<CefView>) override {
    return CefSize(1100, 800);
  }
  IMPLEMENT_REFCOUNTING(ExtViewDelegate);
};
// IMMR-01: نتيجة فعل فوري لا تُقبل إلا من إطار
// المدير الأصلي الموثوق (هوية متصفح المدير نفسه +
// رابط chrome://extensions في إطاره الرئيسي) وبـ
// nonce عشوائي غير متوقع لكل فعل؛ تعريف البوابة
// والقناة أسفل مع محرك الفعل، وهنا إعلانها فقط
// لأن ExtClient يسبق المحرك في الملف.
inline void OnImmediateConsole(const std::string& json,
                               CefRefPtr<CefBrowser> browser,
                               const std::string& console_source);
inline void OnExtShutdownConsole(const std::string& json,
                                 CefRefPtr<CefBrowser> browser,
                                 const std::string& console_source);
inline void ShowExtWindow(const std::string& url,
                          const CefRect& bounds);
inline bool IsManagerUrl(const std::string& url);
// CORE-EXT-IMMEDIATE-ACTIONS: متصفحات ExtClient كلها
// (مدير/popup/نافذة options التي يفتحها Chromium)
// تُسجَّل؛ بقاء options حية عند إغلاق آخر نافذة
// كان يعلّق الخروج/يفشل CefShutdown (مقاس مجس 86).
inline std::vector<CefRefPtr<CefBrowser>>& ExtBrowsers() {
  static std::vector<CefRefPtr<CefBrowser>> browsers;
  return browsers;
}
inline bool& ExtShutdownPending() {
  static bool pending = false;
  return pending;
}
inline bool& ExtManagerDestroyed() {
  static bool destroyed = false;
  return destroyed;
}
inline void MaybeQuitExtShutdown() {
  if (ExtShutdownPending() && ExtManagerDestroyed() &&
      ExtBrowsers().empty())
    CefQuitMessageLoop();
}
class ExtClient : public CefClient,
                  public CefLoadHandler,
                  public CefLifeSpanHandler,
                  public CefKeyboardHandler,
                  public CefDisplayHandler {
 public:
  // CORE-EXT-PIN-POPUP: Escape داخل فقاعة popup يغلقها
  // (المضيف يركّب النداء؛ مدير/متجر بلا نداء فيمر كما كان).
  std::function<void()> on_escape;
  // CORE-EXT-POPUP-ADAPTIVE: قياس محتوى popup الحقيقي
  // (المضيف يركّب النداء لعميل فقاعة popup وحده؛
  // مدير/متجر/options بلا نداء فلا حقن قياس فيهم).
  // الوسائط: رابط الإطار الرئيسي، عرض/ارتفاع المحتوى
  // المقاس، وscrollWidth/scrollHeight وclientWidth/
  // clientHeight وقت القياس (لإثبات التمرير عند
  // تجاوز السقف بدل قصّ صامت).
  std::function<void(const std::string&, int, int, int, int, int,
                     int)>
      on_popup_size;
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefDisplayHandler> GetDisplayHandler() override {
    return this;
  }
  // CORE-EXT-IMMEDIATE-ACTIONS + IMMR-01: نتيجة فعل
  // فوري من إطار المدير الأصلي تصل بعلامة console
  // وحيدة يركّبها المضيف نفسه في حقنه، لكن العلامة
  // وحدها ليست هوية: popup/options/صفحة متجر في
  // نافذة ExtClient نفسها تستطيع طباعتها (زوّرت
  // popup إزالة بنجاح كاذب في مراجعة IMMR). فالمتصفح
  // ورابط إطاره الرئيسي ومصدر console يمرون لبوابة
  // OnImmediateConsole التي ترفض غير المدير الموثوق
  // معلنًا بلا تغيير أسطح/حالة، والـnonce العشوائي
  // لكل فعل سرّ لا يُسجَّل. أي console آخر يمر كما
  // كان بلا سجل.
  bool OnConsoleMessage(CefRefPtr<CefBrowser> browser,
                        cef_log_severity_t,
                        const CefString& message,
                        const CefString& source,
                        int) override {
    std::string text = message.ToString();
    const std::string marker = "ONYX_EXT_IMMEDIATE ";
    if (text.rfind(marker, 0) == 0) {
      OnImmediateConsole(text.substr(marker.size()), browser,
                         source.ToString());
      return true;
    }
    const std::string shutdown_marker = "ONYX_EXT_SHUTDOWN ";
    if (text.rfind(shutdown_marker, 0) == 0) {
      OnExtShutdownConsole(text.substr(shutdown_marker.size()),
                           browser, source.ToString());
      return true;
    }
    // CORE-EXT-POPUP-ADAPTIVE: قياس محتوى popup من
    // حقن المضيف. العلامة وحدها ليست هوية كما IMMR:
    // popup نفسها تستطيع طباعتها، لكن أثرها الوحيد
    // تحجيم فقاعتها هي ضمن حدّي الأصل والنافذة
    // (حبس في ext_popup_size.h) فلا امتياز يُزوَّر؛
    // ومع ذلك لا يُقبل إلا من عميل الفقاعة (نداء
    // مركّب) وإطاره الرئيسي chrome-extension ومصدر
    // console هو رابط الإطار نفسه (مصدر حقننا)،
    // والمضيف يطابق الرابط مع popup المفتوحة.
    const std::string size_marker = "ONYX_EXT_POPUP_SIZE ";
    if (text.rfind(size_marker, 0) == 0) {
      if (on_popup_size && browser && browser->GetMainFrame()) {
        std::string frame_url =
            browser->GetMainFrame()->GetURL().ToString();
        int v[6] = {0, 0, 0, 0, 0, 0};
        if (frame_url.rfind("chrome-extension://", 0) == 0 &&
            source.ToString() == frame_url &&
            std::sscanf(text.c_str() + size_marker.size(),
                        "%d %d %d %d %d %d", &v[0], &v[1], &v[2],
                        &v[3], &v[4], &v[5]) == 6)
          on_popup_size(frame_url, v[0], v[1], v[2], v[3], v[4],
                        v[5]);
      }
      return true;
    }
    return false;
  }
  CefRefPtr<CefKeyboardHandler> GetKeyboardHandler() override {
    return this;
  }
  bool OnPreKeyEvent(CefRefPtr<CefBrowser>, const CefKeyEvent& event,
                     CefEventHandle, bool* is_keyboard_shortcut) override {
    if (event.type == KEYEVENT_RAWKEYDOWN &&
        event.windows_key_code == 27 && on_escape) {
      on_escape();
      if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
      return true;
    }
    return false;
  }
  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override {
    return this;
  }
  void OnAfterCreated(CefRefPtr<CefBrowser> browser) override {
    ExtBrowsers().push_back(browser);
  }
  // ملاحظة مراجع IMMR: نافذة options التي ينشئها
  // Chromium من المدير عميلها داخلي لا ExtClient
  // فلا تُغلق عند الخروج وتعلّقه (chrome.windows/
  // tabs غير متاحين في المدير ولا close في
  // developerPrivate، مقاسًا). منبثقة مصدرها إطار
  // المدير نفسه تُفتح في نافذة الإضافات المتعقبة
  // ذاتها بدل نافذة Chromium يتيمة، فيبقى إغلاق
  // الخروج مالكًا كل متصفحاته. منبثقات popup/متجر
  // تمر كما كانت.
  bool OnBeforePopup(CefRefPtr<CefBrowser> browser,
                     CefRefPtr<CefFrame>,
                     int,
                     const CefString& target_url,
                     const CefString&,
                     CefLifeSpanHandler::WindowOpenDisposition,
                     bool,
                     const CefPopupFeatures&,
                     CefWindowInfo&,
                     CefRefPtr<CefClient>&,
                     CefBrowserSettings&,
                     CefRefPtr<CefDictionaryValue>&,
                     bool*) override {
    std::string source_url =
        browser && browser->GetMainFrame()
            ? browser->GetMainFrame()->GetURL().ToString()
            : "";
    std::string target = target_url.ToString();
    Log("EXT_POPUP_WINDOW",
        "source=" + SafeUrlForLog(source_url) +
            " target=" + SafeUrlForLog(target));
    if (!IsManagerUrl(source_url) || target.empty()) return false;
    ShowExtWindow(target, CefRect(90, 30, 1100, 740));
    return true;
  }
  void OnBeforeClose(CefRefPtr<CefBrowser> browser) override {
    auto& browsers = ExtBrowsers();
    browsers.erase(
        std::remove_if(browsers.begin(), browsers.end(),
                       [&](const CefRefPtr<CefBrowser>& b) {
                         return b->GetIdentifier() ==
                                browser->GetIdentifier();
                       }),
        browsers.end());
    MaybeQuitExtShutdown();
  }
  // CORE-WEBSTORE-RELABEL-SHELL + WSRR-01/02/03:
  // إعادة تسمية زر المتجر داخل نافذة المدير الأصلي
  // نفسها، في الإطار الرئيسي والفرعي ذي نطاق
  // المتجر كما all_frames:true في manifest مكوّن
  // Brave. النص والنطاق من FFI Rust وحده (مصدر
  // crates/browser: محددات webstore.ts ونصوص لغاته
  // الـ68 بهوية ONYX RUST وfallback الأصل)، بلا
  // بوابة Shields (مكوّن مدمج كما الأصل) وبلا لمس
  // زر التثبيت أو أزرار المدير: النص وحده يتبدل،
  // والحقن لا يعتمد على حارسه (WSGR-03) فتكراره
  // (بدء/نهاية/عارض) يركّب مراقبين idempotent
  // بعدد الحقنات ولا يمنعه زرع سابق. خارج
  // نطاق المتجر (chrome://extensions وpopup
  // الإضافات وإطار فرعي غير متجري) FFI يرجع 0 فلا
  // حقن إطلاقًا. السجل يحمل الرابط الآمن والمرحلة
  // والإطار (WSRR-03) حتى يفشل فحص صفر الحقن فعلًا
  // إن حُقن في غير المتجر. حد بنيوي معلن: حقن
  // CEF عالم رئيسي لا معزول كcontent script الأصل
  // (لا API عالم معزول في CEF)؛ العارض يحقن عند
  // إنشاء السياق قبل سكربتات الصفحة.
  void InjectWebstoreRelabel(CefRefPtr<CefFrame> f,
                             const char* phase) {
    if (!f) return;
    std::string url = f->GetURL().ToString();
    static thread_local char js_buf[32768];
    int n = onyx_webstore_relabel_js(url.c_str(), js_buf,
                                     sizeof(js_buf));
    if (n > 0) {
      f->ExecuteJavaScript(std::string(js_buf, n), url, 0);
      Log("WEBSTORE_RELABEL",
          std::string("source=ext-window phase=") + phase +
              (f->IsMain() ? " frame=main" : " frame=sub") +
              " url=" + SafeUrlForLog(url));
    } else if (n < 0) {
      Log("WEBSTORE_RELABEL_FAILED",
          std::string("source=ext-window phase=") + phase +
              (f->IsMain() ? " frame=main" : " frame=sub") +
              " code=" + std::to_string(n) +
              " url=" + SafeUrlForLog(url));
    }
  }
  void OnLoadStart(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame> f,
                   CefLoadHandler::TransitionType) override {
    // الزر يظهر بعد أول رسم؛ بدء المراقبة مبكرًا كما
    // webstore.ts في الأصل، ونهاية التحميل شبكة أمان
    // إن لم يكن المستند جاهزًا عند البدء. كل إطار:
    // FFI وحده يحسم نطاق المتجر.
    InjectWebstoreRelabel(f, "load-start");
  }
  void OnLoadEnd(CefRefPtr<CefBrowser> b, CefRefPtr<CefFrame> f,
                 int code) override {
    if (f->IsMain() &&
        f->GetURL().ToString().rfind("chrome-extension://", 0) == 0) {
      Log("EXT_POPUP_LOAD",
          "code=" + std::to_string(code) + " url=" +
              f->GetURL().ToString() + " style=" +
              std::to_string((int)b->GetHost()->GetRuntimeStyle()));
    }
    if (f->IsMain()) {
      Log("EXT_VIEW_LOAD",
          "code=" + std::to_string(code) + " url=" +
              f->GetURL().ToString() + " style=" +
              std::to_string((int)b->GetHost()->GetRuntimeStyle()));
    }
    InjectWebstoreRelabel(f, "load-end");
    // CORE-EXT-POPUP-ADAPTIVE: قياس محتوى popup بعد
    // تحميله ومراقبة تغيره (ResizeObserver/
    // MutationObserver بممهلة) كما إعادة تحجيم
    // الأصل التلقائية؛ القياس من تخطيط الصفحة
    // الحقيقي: اتحاد مستطيلات أبناء body وحجم body
    // الصريح وأبعاد التمرير عند الفيض، لا من
    // manifest ولا تخمين. محتوى بعرض/ارتفاع نسبي
    // 100% يقاس بحجم منفذ العرض الحالي فيثبت
    // (لا نمو متغذٍّ على نفسه) — حدّ معلن.
    if (on_popup_size && f->IsMain() &&
        f->GetURL().ToString().rfind("chrome-extension://", 0) ==
            0) {
      static const char* kMeasureJs = R"JS(
(function(){if(window.__onyxPopupMeasure)return;
window.__onyxPopupMeasure=1;
function num(v){var n=parseFloat(v);return isNaN(n)?0:n;}
function measure(){try{
var de=document.documentElement,b=document.body;
if(!de||!b)return;
var cw=de.clientWidth,ch=de.clientHeight;
var cs=getComputedStyle(b);
var ml=num(cs.marginLeft),mr=num(cs.marginRight);
var mt=num(cs.marginTop),mb=num(cs.marginBottom);
var pl=num(cs.paddingLeft),pr=num(cs.paddingRight);
var pt=num(cs.paddingTop),pb=num(cs.paddingBottom);
var bl=num(cs.borderLeftWidth),brd=num(cs.borderRightWidth);
var bt=num(cs.borderTopWidth),bb=num(cs.borderBottomWidth);
var br=b.getBoundingClientRect();
var minx=1e9,miny=1e9,maxx=-1e9,maxy=-1e9,any=false;
for(var i=0;i<b.children.length;i++){
var r=b.children[i].getBoundingClientRect();
if(r.width>0||r.height>0){any=true;
if(r.left<minx)minx=r.left;if(r.top<miny)miny=r.top;
if(r.right>maxx)maxx=r.right;if(r.bottom>maxy)maxy=r.bottom;}}
var unionW=any?maxx-minx:0,unionH=any?maxy-miny:0;
var w=unionW+pl+pr+bl+brd+ml+mr;
var h=unionH+pt+pb+bt+bb+mt+mb;
var bodyW=br.width+ml+mr,bodyH=br.height+mt+mb;
if(bodyW<cw-1||bodyW>cw+1)w=Math.max(w,bodyW);
if(bodyH<ch-1||bodyH>ch+1)h=Math.max(h,bodyH);
if(de.scrollWidth>cw)w=Math.max(w,de.scrollWidth);
if(b.scrollWidth>cw)w=Math.max(w,b.scrollWidth+ml+mr);
if(de.scrollHeight>ch)h=Math.max(h,de.scrollHeight);
if(b.scrollHeight>ch)h=Math.max(h,b.scrollHeight+mt+mb);
console.log('ONYX_EXT_POPUP_SIZE '+Math.ceil(w)+' '+
Math.ceil(h)+' '+de.scrollWidth+' '+de.scrollHeight+
' '+cw+' '+ch);
}catch(e){}}
measure();
if(window.requestAnimationFrame)requestAnimationFrame(measure);
setTimeout(measure,50);setTimeout(measure,250);
var t=null;
function sched(){if(t)clearTimeout(t);t=setTimeout(measure,60);}
if(window.ResizeObserver)
new ResizeObserver(sched).observe(document.body);
if(window.MutationObserver)
new MutationObserver(sched).observe(document.body,
{childList:true,subtree:true,attributes:true,
characterData:true});
window.addEventListener('resize',sched);
})();
)JS";
      f->ExecuteJavaScript(kMeasureJs, f->GetURL(), 0);
    }
  }
  bool OnProcessMessageReceived(
      CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame>,
      CefProcessId source, CefRefPtr<CefProcessMessage> message) override {
    // EXT-TITLE: هوية عارض نافذة الإضافات الأصلية
    // (pid+زمن بدء)؛ النوع مزروع في extra_info من
    // المضيف فلا تصنعه صفحة، وبها يُميَّز الثقيل
    // المعروف من المجهول في قياس suspend-memory
    // بدل استبعاد مخترع أو أحمر مجهول الهوية.
    if (source != PID_RENDERER ||
        message->GetName() != "onyx-renderer-identity")
      return false;
    auto args = message->GetArgumentList();
    std::string kind =
        args->GetSize() > 0 ? args->GetString(0).ToString() : "";
    int pid = args->GetSize() > 1 ? args->GetInt(1) : 0;
    std::string start =
        args->GetSize() > 2 ? args->GetString(2).ToString() : "";
    bool start_ok = !start.empty() && start != "0" &&
        start.find_first_not_of("0123456789") == std::string::npos;
    if (!browser || kind != "extensions" || pid <= 0 || !start_ok) {
      Log("EXT_RENDERER_REJECTED",
          "kind=" + kind + " pid=" + std::to_string(pid));
      return true;
    }
    Log("EXT_RENDERER",
        "pid=" + std::to_string(pid) + " start=" + start +
            " browser=" + std::to_string(browser->GetIdentifier()));
    return true;
  }
  IMPLEMENT_REFCOUNTING(ExtClient);
};
inline CefRefPtr<CefBrowserView> CreateExtView() {
  CefBrowserSettings bs;
  // لا إخفاء عند الإنشاء: CEF يؤجل إنشاء المتصفح
  // للعرض المخفي فلا يوجد إطار أبدًا (مثبت InstaBox2).
  // ActivateTab(0) عند الإقلاع يخفيه فورًا.
  return CefBrowserView::CreateBrowserView(
      new ExtClient(), "about:blank", bs, nullptr, nullptr,
      new ExtViewDelegate());
}
inline void ShowExtView(CefRefPtr<CefBrowserView> view,
                        const std::string& url, int attempt = 0) {
  if (!view) return;
  // المتصفح قد لا يُنشأ والعرض مخفي؛ الإظهار أولًا ثم
  // إعادة محاولة قصيرة حتى يوجد إطار للتحميل.
  view->SetVisible(true);
  if (!view->GetBrowser() || !view->GetBrowser()->GetMainFrame()) {
    if (attempt < 20)
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<CefBrowserView> v, std::string u, int a) {
                ShowExtView(v, u, a + 1);
              },
              view, url, attempt),
          250);
    else
      Log("EXT_VIEW", "no-browser url=" + url);
    return;
  }
  Log("EXT_VIEW", "show url=" + url);
  view->GetBrowser()->GetMainFrame()->LoadURL(url);
  view->RequestFocus();
}

// IMMR-01: رابط مدير Chromium الأصلي وحده مصدر
// نتيجة موثوق (لا chrome://extensionsXYZ ولا صفحة
// متجر/إضافة في النافذة نفسها).
inline bool IsManagerUrl(const std::string& url) {
  return url == "chrome://extensions" ||
         url.rfind("chrome://extensions/", 0) == 0 ||
         url.rfind("chrome://extensions?", 0) == 0 ||
         url.rfind("chrome://extensions#", 0) == 0;
}
// رفض معلن بلا إغراق سجل: تزوير كل 50ms كان 202
// سطرًا في مراجعة IMMR؛ أول رفض لكل سبب يُسجَّل
// فورًا وما يُكتم داخل 250ms يُعدّ ويُعلن مع التالي،
// فلا رفض صامت ولا قرص يمتلئ بعلامة مزوّرة.
inline void LogExtRejected(const std::string& tag,
                           const std::string& reason,
                           const std::string& detail) {
  static std::map<std::string, std::pair<double, int>> last;
  double now = ElapsedMs();
  auto& slot = last[tag + "|" + reason];
  if (now - slot.first < 250 && slot.first > 0) {
    slot.second++;
    return;
  }
  Log(tag.c_str(), "reason=" + reason + " " + detail +
               (slot.second
                    ? " suppressed=" + std::to_string(slot.second)
                    : ""));
  slot = {now, 0};
}
// IMMR-01: nonce فعل 128 بت من عشوائية نظام
// التشغيل (random_device: getrandom/urandom على
// Linux وBCrypt على Windows)، جديد لكل فعل وسرّ
// لا يُسجَّل ولا يخرج من حقن المضيف في إطار
// المدير. فشل العشوائية = فارغ فيفشل الفعل مغلقًا
// معلنًا، لا رجوع لعدّاد/زمن متوقع أبدًا.
inline std::string RandomImmediateNonce() {
  for (int attempt = 0; attempt < 4; ++attempt) {
    try {
      std::random_device rd;
      unsigned char bytes[16];
      bool any = false;
      for (int i = 0; i < 16; i += 4) {
        unsigned v = rd();
        for (int j = 0; j < 4; ++j) {
          bytes[i + j] = static_cast<unsigned char>(v >> (8 * j));
          any = any || bytes[i + j] != 0;
        }
      }
      if (!any) continue;
      static const char* kHex = "0123456789abcdef";
      std::string out;
      for (unsigned char b : bytes) {
        out += kHex[b >> 4];
        out += kHex[b & 15];
      }
      return out;
    } catch (...) {
      return "";
    }
  }
  return "";
}
inline bool IsImmediateNonce(const std::string& s) {
  return s.size() == 32 &&
         s.find_first_not_of("0123456789abcdef") ==
             std::string::npos;
}
// مقارنة ثابتة الزمن لسرّ الـnonce فلا يتسرب
// بايتًا بايتًا من توقيت الرد.
inline bool NonceEqual(const std::string& a, const std::string& b) {
  if (a.size() != b.size()) return false;
  unsigned diff = 0;
  for (size_t i = 0; i < a.size(); ++i)
    diff |= static_cast<unsigned char>(a[i] ^ b[i]);
  return diff == 0;
}

// نافذة إضافات Chrome style تُنشأ قبل النافذة
// الرئيسية Alloy ومخفية؛ إنشاؤها بعدها ينهار
// (مثبت InstaBox2 gdb). الإغلاق يخفيها لا يدمرها.
class ExtensionsWindow : public CefWindowDelegate,
                         public CefBrowserViewDelegate {
 public:
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_CHROME;
  }
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_CHROME;
  }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return CefRect(100, 60, 1100, 820);
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle("Extensions");
    CefBrowserSettings bs;
    auto extra = CefDictionaryValue::Create();
    extra->SetString("onyx_browser_kind", "extensions");
    view_ = CefBrowserView::CreateBrowserView(
        new ExtClient(), "chrome://extensions/", bs, extra,
        nullptr, this);
    CefBoxLayoutSettings ls;
    ls.horizontal = false;
    auto layout = window->SetToBoxLayout(ls);
    window->AddChildView(view_);
    layout->SetFlexForView(view_, 1);
    Log("EXT_WINDOW", "created hidden");
  }
  bool CanClose(CefRefPtr<CefWindow> window) override {
    // EXT-TITLE: الإغلاق العادي يخفي (المدير يبقى
    // سطحًا قابلًا لإعادة الفتح)، لكن إغلاق آخر
    // نافذة رئيسية يجب أن يدمّر هذه النافذة
    // ومتصفحها فعلًا؛ بقاؤها مخفية كان يعلّق
    // CefShutdown فلا يخرج المنتج إلا بـSIGTERM
    // (rc=0 بلا EXIT clean، مقاس بمجس hold).
    if (allow_close_) return true;
    window->Hide();
    visible_url_.clear();
    return false;
  }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    window_ = nullptr;
    view_ = nullptr;
    Log("EXT_WINDOW", "destroyed");
    ExtManagerDestroyed() = true;
    MaybeQuitExtShutdown();
  }
  // يرجع true إن بدأ إغلاقًا سيُنهي حلقة الرسائل
  // عند تدمير النافذة، وfalse إن لا نافذة أصلًا
  // (خاصة/لم تُنشأ) فيخرج المضيف مباشرة.
  bool CloseForShutdown() {
    if (!window_) return false;
    if (shutdown_pending_) return true;
    shutdown_pending_ = true;
    ExtShutdownPending() = true;
    // ملاحظة مراجع IMMR: نافذة options التي يفتحها
    // Chromium (showOptions/مديره) عميلها داخلي لا
    // ExtClient فلا تصلها CloseBrowser أدناه، وبقاؤها
    // حية علّق الخروج حتى SIGTERM مرتين وحتى بعد
    // إزالة الإضافة. قبل تدمير المدير نطلب منه هو
    // (إطار موثوق) إغلاق نوافذ Chrome ذات تبويبات
    // chrome-extension:// عبر chrome.windows إن
    // أتاحها، وننتظر مهلة قصيرة لتنفيذها؛ غياب
    // الواجهة/فشلها يُعلن بنتيجة ONYX_EXT_SHUTDOWN
    // ولا يمنع الإغلاق القائم (باقٍ مرقم بحدّه).
    CefRefPtr<CefBrowser> browser = Browser();
    CefRefPtr<CefFrame> frame =
        browser ? browser->GetMainFrame() : nullptr;
    std::string url = frame ? frame->GetURL().ToString() : "";
    if (frame && IsManagerUrl(url)) {
      // مقاسًا: chrome.windows غير متاح في صفحة
      // المدير (windows-unavailable)؛ chrome.tabs
      // يُجرَّب أولًا لإغلاق تبويبات chrome-extension
      // (options) ثم windows احتياطًا، وغيابهما
      // يُعلن بأعلام الواجهات لا صمتًا.
      frame->ExecuteJavaScript(
          "(function(){function report(d){console.log("
          "'ONYX_EXT_SHUTDOWN '+JSON.stringify({detail:d}));}"
          "try{if(typeof chrome==='undefined'){"
          "report('api-none');return;}"
          "if(chrome.tabs&&chrome.tabs.query&&chrome.tabs.remove){"
          "chrome.tabs.query({},function(ts){"
          "var err=chrome.runtime&&chrome.runtime.lastError?"
          "chrome.runtime.lastError.message:'';"
          "if(err||!ts){report('tabs-error');return;}"
          "var ids=ts.filter(function(t){return t.url&&"
          "t.url.indexOf('chrome-extension://')===0;})"
          ".map(function(t){return t.id;});"
          "if(ids.length)chrome.tabs.remove(ids,function(){"
          "void chrome.runtime.lastError;});"
          "report('tabs-seen-'+ts.length+'-closed-'+ids.length);"
          "});return;}"
          "if(chrome.windows&&chrome.windows.getAll){"
          "chrome.windows.getAll({populate:true},function(ws){"
          "var err=chrome.runtime&&chrome.runtime.lastError?"
          "chrome.runtime.lastError.message:'';"
          "if(err||!ws){report('windows-error');return;}"
          "var closed=0,seen=0;"
          "ws.forEach(function(w){var ext=(w.tabs||[]).some("
          "function(t){return t.url&&t.url.indexOf("
          "'chrome-extension://')===0;});"
          "if(ext){seen++;try{chrome.windows.remove(w.id,"
          "function(){void chrome.runtime.lastError;});"
          "closed++;}catch(e){}}});"
          "report('windows-seen-'+seen+'-closed-'+closed);});"
          "return;}"
          "report('api-w'+(!!chrome.windows)+'-t'+(!!chrome.tabs)"
          "+'-d'+(!!chrome.developerPrivate));"
          "}catch(e){report('api-exception');}})();",
          url, 0);
      Log("EXT_WINDOW", "close-extension-windows requested");
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<ExtensionsWindow> self) {
                self->DoCloseForShutdown();
              },
              CefRefPtr<ExtensionsWindow>(this)),
          900);
    } else {
      Log("EXT_WINDOW",
          "close-extension-windows skipped url=" +
              SafeUrlForLog(url));
      DoCloseForShutdown();
    }
    // كلب حراسة معلن: مقاسًا بقيت الحلقة حية ولو
    // فرغ سجل ExtClient ودُمّر المدير (نافذة options
    // داخلية)؛ بعد مهلة إغلاق كافية يُعاد طلب إنهاء
    // الحلقة مرة واحدة معلنًا، فإن بقيت حية بعده
    // يُقال صراحة أين علقت بدل صمت حتى قتل خارجي
    // (لا قتل قسري منا: التزام التفضيلات أولى).
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce([] {
          if (!ExtShutdownPending()) return;
          Log("EXT_SHUTDOWN_QUIT_RETRY",
              "browsers=" +
                  std::to_string(ExtBrowsers().size()) +
                  " manager_destroyed=" +
                  (ExtManagerDestroyed() ? "1" : "0"));
          CefQuitMessageLoop();
        }),
        4000);
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce([] {
          if (ExtShutdownPending())
            Log("EXT_SHUTDOWN_STUCK",
                "browsers=" +
                    std::to_string(ExtBrowsers().size()) +
                    " manager_destroyed=" +
                    (ExtManagerDestroyed() ? "1" : "0"));
        }),
        12000);
    return true;
  }
  void DoCloseForShutdown() {
    if (!window_) return;
    allow_close_ = true;
    Log("EXT_WINDOW", "close-for-shutdown browsers=" +
                          std::to_string(ExtBrowsers().size()));
    // متصفحات ExtClient الحية (مدير/popup) تُغلق مع
    // النافذة، وحلقة الرسائل تنتهي عند فراغ السجل
    // وتدمير المدير.
    for (auto& browser : ExtBrowsers())
      browser->GetHost()->CloseBrowser(true);
    window_->Close();
  }
  CefRefPtr<CefBrowser> Browser() const {
    return view_ ? view_->GetBrowser() : nullptr;
  }
  bool Visible() const { return window_ && window_->IsVisible(); }
  void ShowWindow(const CefRect& bounds) {
    if (!window_) return;
    window_->SetBounds(bounds);
    window_->Show();
    window_->Activate();
  }
  void HideWindow() {
    if (!window_) return;
    window_->Hide();
    visible_url_.clear();
  }
  void ShowUrl(const std::string& url, const CefRect& bounds) {
    if (!window_ || !view_) return;
    if (window_->IsVisible() && visible_url_ == url &&
        url.rfind("chrome-extension://", 0) == 0) {
      window_->Hide();
      visible_url_.clear();
      Log("EXT_WINDOW", "hide popup url=" + url);
      return;
    }
    visible_url_ = url;
    window_->SetBounds(bounds);
    Log("EXT_WINDOW", "show url=" + url + " bounds=" +
        std::to_string(bounds.x) + "," + std::to_string(bounds.y) +
        "," + std::to_string(bounds.width) + "x" +
        std::to_string(bounds.height));
    if (view_->GetBrowser() && view_->GetBrowser()->GetMainFrame())
      view_->GetBrowser()->GetMainFrame()->LoadURL(url);
    window_->Show();
    window_->Activate();
  }
 private:
  CefRefPtr<CefWindow> window_;
  CefRefPtr<CefBrowserView> view_;
  std::string visible_url_;
  bool allow_close_ = false;
  bool shutdown_pending_ = false;
  IMPLEMENT_REFCOUNTING(ExtensionsWindow);
};
inline CefRefPtr<ExtensionsWindow>& ExtWindowSlot() {
  static CefRefPtr<ExtensionsWindow> slot;
  return slot;
}
inline void CreateExtWindowFirst() {
  if (ExtWindowSlot()) return;
  ExtWindowSlot() = new ExtensionsWindow();
  CefWindow::CreateTopLevelWindow(ExtWindowSlot());
}
inline void ShowExtWindow(const std::string& url,
                          const CefRect& bounds) {
  if (ExtWindowSlot()) ExtWindowSlot()->ShowUrl(url, bounds);
}
inline bool CloseExtWindowForShutdown() {
  return ExtWindowSlot() && ExtWindowSlot()->CloseForShutdown();
}

// CORE-EXT-IMMEDIATE-ACTIONS: تعطيل/تفعيل/إزالة
// فورية بخدمة إضافات Chromium نفسها عبر واجهات
// صفحة مديرها الأصلية (chrome://extensions في نافذة
// Chrome style القائمة)، لا طابور إعادة تشغيل.
// مقاس محليًا قبل البناء (وثيقة المرحلة): ترويسات
// CEF Alloy بلا API تحميل/تفريغ إضافة؛ المدير
// المخفي يحمّل وchrome.management/developerPrivate
// متاحان لحقن المضيف؛ setEnabled فوري (service
// worker يقف فورًا، صفحة جديدة بلا حقن، التفعيل
// يعيدها؛ وcontent script صفحة مفتوحة أصلًا قد
// يستمر يتيمًا حتى إعادة تحميل/تنقل — IMMR-04
// مقاسًا 26ث بلا انقطاع، فلا ادعاء توقف خلال ثوانٍ)؛
// uninstall بلا gesture يرفض، وبنقرة مضيف موثوقة
// في إطار المدير يفتح حوار تأكيد Chromium الأصلي
// رغم showConfirmDialog:false، وEnter برمجي لا
// يؤكده، وحذف إدخال extensions.settings عبر
// SetPreference لا يفرّغ الخدمة في الجلسة. فالإزالة
// تأكيدها حوار Chromium نفسه ظاهرًا للمستخدم،
// ونقرة المضيف تنقل تفعيل نقرة المستخدم على سطحنا
// إلى إطار المدير فقط ولا تؤكد الحوار عنه.
// id/action من المضيف وحده بعد تحقق Rust؛ لا نص
// صفحة يدخل الحقن. IMMR-01: النتيجة بعلامة console
// لا تُقبل إلا من متصفح المدير نفسه ورابط
// chrome://extensions في إطاره الرئيسي وبـnonce
// عشوائي 128 بت لكل فعل (كان عدّادًا متسلسلًا يبدأ
// 1 وقناة بلا مصدر فزوّرت popup إزالة)؛ أي رسالة
// من popup/options/content/ويب/متجر تُرفض معلنة
// بلا تغيير أسطح/حالة، والإلغاء الحقيقي بعد محاولة
// تزوير يبقى هو النتيجة.
using ImmediateCallback =
    std::function<void(bool, const std::string&)>;
using ImmediateWindowHandler = std::function<void(
    const std::string&, const std::string&, bool,
    const std::string&)>;
inline ImmediateWindowHandler& ImmediateHandlerSlot() {
  static ImmediateWindowHandler handler;
  return handler;
}
inline void*& ImmediateHandlerOwnerSlot() {
  static void* owner = nullptr;
  return owner;
}
inline void SetImmediateWindowHandler(
    void* owner, ImmediateWindowHandler handler) {
  ImmediateHandlerOwnerSlot() = owner;
  ImmediateHandlerSlot() = std::move(handler);
}
inline void ClearImmediateWindowHandler(void* owner) {
  if (ImmediateHandlerOwnerSlot() == owner) {
    ImmediateHandlerOwnerSlot() = nullptr;
    ImmediateHandlerSlot() = nullptr;
  }
}

struct ImmediateRequest {
  // IMMR-01: سرّ عشوائي لكل فعل، لا عدّاد متوقع.
  std::string nonce;
  std::string action;
  std::string id;
  ImmediateCallback callback;
  bool was_hidden = false;
  std::string restore_url;
  int attempts = 0;
  // مهلة بلا نتيجة: تحقق حالة واحد من المدير قبل
  // إعلان فشل (ملاحظة مراجع IMMR لمهلة التبديل).
  bool verify_attempted = false;
};
inline std::vector<ImmediateRequest>& ImmediateQueue() {
  static std::vector<ImmediateRequest> queue;
  return queue;
}
inline bool& ImmediateBusy() {
  static bool busy = false;
  return busy;
}
// مجسات info/options الاختبارية بنفس القناة والبوابة
// وnonce عشوائي مسجل، لا nonce=0 قابل للتزوير
// فيلوّث دليل السجل.
inline std::set<std::string>& ImmediateProbeNonces() {
  static std::set<std::string> nonces;
  return nonces;
}
inline void RunNextImmediate();
inline ImmediateRequest* FindImmediate(const std::string& nonce) {
  for (auto& req : ImmediateQueue())
    if (NonceEqual(req.nonce, nonce)) return &req;
  return nullptr;
}
// ملاحظة مراجع IMMR: تفضيل pin بقي [id] بعد إزالة
// ناجحة. مسح حي عبر SetPreference إن سجّله السياق
// (has_pref/can_set مقاسان في السجل)؛ وإن لم يسجّله
// CEF Alloy (has_pref=0 مقاسًا) فحسم خروج/إقلاع
// Rust يسقط شاهد {} من القائمة (pin_ineligible_
// reason ومرآته) فلا يعود مثبّتًا عند إعادة تثبيت.
inline void ClearPinPrefAfterRemove(const std::string& id) {
  auto ctx = PinPrefContext(nullptr);
  std::vector<std::string> pref;
  bool pref_ok = PrefPinnedList(&pref, nullptr);
  bool present =
      std::find(pref.begin(), pref.end(), id) != pref.end();
  bool set_ok = false, read_back = false;
  if (ctx && pref_ok && present &&
      ctx->CanSetPreference(kPinnedExtensionsPref)) {
    std::vector<std::string> next;
    for (auto& entry : pref)
      if (entry != id) next.push_back(entry);
    auto list = CefListValue::Create();
    list->SetSize(next.size());
    for (size_t i = 0; i < next.size(); ++i)
      list->SetString(i, next[i]);
    auto value = CefValue::Create();
    value->SetList(list);
    CefString error;
    set_ok = ctx->SetPreference(kPinnedExtensionsPref, value, error);
    std::vector<std::string> after;
    read_back = PrefPinnedList(&after, nullptr) &&
                std::find(after.begin(), after.end(), id) ==
                    after.end();
  }
  Log("EXT_PIN_REMOVE_CLEAR",
      "id=" + id + " present=" + (present ? "1" : "0") +
          " pref_ok=" + (pref_ok ? "1" : "0") + " has_pref=" +
          (ctx && ctx->HasPreference(kPinnedExtensionsPref)
               ? "1"
               : "0") +
          " can_set=" +
          (ctx && ctx->CanSetPreference(kPinnedExtensionsPref)
               ? "1"
               : "0") +
          " set_ok=" + (set_ok ? "1" : "0") +
          " read_back=" + (read_back ? "1" : "0"));
}
inline void FinishImmediate(const std::string& nonce, bool ok,
                            const std::string& detail) {
  auto& queue = ImmediateQueue();
  auto it = std::find_if(
      queue.begin(), queue.end(), [&](const ImmediateRequest& r) {
        return NonceEqual(r.nonce, nonce);
      });
  if (it == queue.end()) {
    LogExtRejected("EXT_IMMEDIATE_REJECTED", "stale-result",
                   "detail=" + detail);
    return;
  }
  ImmediateRequest req = std::move(*it);
  queue.erase(it);
  ImmediateBusy() = false;
  Log("EXT_IMMEDIATE",
      "action=" + req.action + " id=" + req.id +
          " ok=" + (ok ? "1" : "0") + " detail=" + detail);
  // إزالة: النافذة التي أظهرناها للحوار تُخفى.
  // رابط مدير/متجر ظاهر سُرق لحظة الحقن يُستعاد
  // بعد النتيجة لكل فعل، لا بمؤقّت قد يسبقها.
  {
    auto slot = ExtWindowSlot();
    if (slot && req.action == "remove" && req.was_hidden)
      slot->HideWindow();
    if (slot && !req.restore_url.empty() &&
        req.restore_url.rfind("chrome://extensions", 0) != 0 &&
        slot->Browser() && slot->Browser()->GetMainFrame())
      slot->Browser()->GetMainFrame()->LoadURL(req.restore_url);
  }
  if (ok && req.action == "remove")
    ClearPinPrefAfterRemove(req.id);
  if (req.callback) req.callback(ok, detail);
  RunNextImmediate();
}
// IMMR-01 بوابة مصدر النتيجة: متصفح المدير نفسه
// (معرّف متصفح نافذة الإضافات القائمة، لا أي
// ExtClient آخر كoptions) ورابط إطاره الرئيسي
// chrome://extensions وحدهما. popup/متجر يعيشان في
// متصفح المدير نفسه لكن برابط آخر فيُرفضان بالرابط،
// وoptions/content/ويب بمتصفح آخر فيُرفضان بالهوية.
// مصدر console يُسجَّل في الرفض تشخيصًا ولا يُعتمد
// وحده لأنه نص من العارض.
inline bool TrustedManagerConsole(CefRefPtr<CefBrowser> browser,
                                  std::string* url_out) {
  auto slot = ExtWindowSlot();
  CefRefPtr<CefBrowser> manager = slot ? slot->Browser() : nullptr;
  std::string url =
      browser && browser->GetMainFrame()
          ? browser->GetMainFrame()->GetURL().ToString()
          : "";
  if (url_out) *url_out = url;
  return browser && manager &&
         browser->GetIdentifier() == manager->GetIdentifier() &&
         IsManagerUrl(url);
}
inline std::string ConsoleDetail(const std::string& json) {
  std::string detail = "unknown";
  size_t at = json.find("\"detail\":\"");
  if (at != std::string::npos) {
    size_t from = at + 10;
    size_t to = json.find('"', from);
    if (to != std::string::npos && to - from <= 120)
      detail = json.substr(from, to - from);
  }
  // detail يدخل السجل/الإشعار: حروف آمنة وحدها.
  for (char& c : detail)
    if (!(c >= 'a' && c <= 'z') && !(c >= 'A' && c <= 'Z') &&
        !(c >= '0' && c <= '9') && c != '-' && c != '_' &&
        c != '.' && c != ' ' && c != ':')
      c = '_';
  return detail;
}
// نتيجة JS: {"nonce":"<128-bit hex>","ok":bool,
// "detail":"..."} من حقن المضيف في المدير وحده.
inline void OnImmediateConsole(const std::string& json,
                               CefRefPtr<CefBrowser> browser,
                               const std::string& console_source) {
  std::string url;
  if (!TrustedManagerConsole(browser, &url)) {
    LogExtRejected(
        "EXT_IMMEDIATE_REJECTED", "untrusted-source",
        "browser=" +
            std::to_string(browser ? browser->GetIdentifier() : -1) +
            " url=" + SafeUrlForLog(url) +
            " source=" + SafeUrlForLog(console_source));
    return;
  }
  std::string nonce;
  size_t at = json.find("\"nonce\":\"");
  if (at != std::string::npos) {
    size_t from = at + 9;
    size_t to = json.find('"', from);
    if (to != std::string::npos) nonce = json.substr(from, to - from);
  }
  bool ok = json.find("\"ok\":true") != std::string::npos;
  std::string detail = ConsoleDetail(json);
  if (!IsImmediateNonce(nonce)) {
    LogExtRejected("EXT_IMMEDIATE_REJECTED", "bad-nonce",
                   "detail=" + detail);
    return;
  }
  auto& probes = ImmediateProbeNonces();
  for (auto it = probes.begin(); it != probes.end(); ++it) {
    if (NonceEqual(*it, nonce)) {
      probes.erase(it);
      Log("EXT_IMMEDIATE_CONSOLE",
          "probe ok=" + std::string(ok ? "1" : "0") +
              " detail=" + detail);
      return;
    }
  }
  ImmediateRequest* req = FindImmediate(nonce);
  if (!req) {
    LogExtRejected("EXT_IMMEDIATE_REJECTED", "stale-result",
                   "detail=" + detail);
    return;
  }
  // نتيجة تحقق مهلة: حالة المدير الفعلية تحسم، ففعل
  // طُبِّق وفُقدت نتيجته لا يُعلن فشلًا كاذبًا، وفعل
  // لم يُطبَّق لا يُعلن نجاحًا.
  if (req->verify_attempted &&
      detail.rfind("state-", 0) == 0) {
    std::string state = detail.substr(6);
    bool applied =
        (req->action == "disable" && state == "DISABLED") ||
        (req->action == "enable" && state == "ENABLED") ||
        (req->action == "remove" && state == "missing");
    FinishImmediate(nonce, applied,
                    (applied ? "timeout-verified-" : "timeout-state-") +
                        state);
    return;
  }
  FinishImmediate(nonce, ok, detail);
}
// نتيجة إغلاق نوافذ options عند الخروج: نفس بوابة
// مصدر المدير، وسجل وحده بلا حالة.
inline void OnExtShutdownConsole(const std::string& json,
                                 CefRefPtr<CefBrowser> browser,
                                 const std::string& console_source) {
  std::string url;
  if (!TrustedManagerConsole(browser, &url)) {
    LogExtRejected(
        "EXT_SHUTDOWN_REJECTED", "untrusted-source",
        "browser=" +
            std::to_string(browser ? browser->GetIdentifier() : -1) +
            " url=" + SafeUrlForLog(url) +
            " source=" + SafeUrlForLog(console_source));
    return;
  }
  Log("EXT_SHUTDOWN_WINDOWS", "detail=" + ConsoleDetail(json));
}
inline std::string ImmediateJs(const ImmediateRequest& req,
                               bool verify_only = false) {
  // ينتظر واجهات المدير داخل الصفحة (تحميل مخفي/
  // إعادة تحميل بعد اختطاف رابط)، ينفذ، ثم يتحقق
  // بحالة developerPrivate لا بادعاء النداء وحده.
  // verify_only بعد مهلة: قراءة حالة وحدها بلا فعل
  // ثانٍ، بنفس nonce السرّي والبوابة.
  return "(async function(){var nonce='" + req.nonce +
         "',act='" + (verify_only ? "verify" : req.action) +
         "',id='" + req.id +
         "';function report(ok,detail){console.log("
         "'ONYX_EXT_IMMEDIATE '+JSON.stringify({nonce:nonce,"
         "ok:ok,detail:String(detail).slice(0,120)}));}"
         "function info(){return new Promise(function(res){"
         "try{chrome.developerPrivate.getExtensionInfo(id,"
         "function(i){res({info:i||null,err:chrome.runtime."
         "lastError?chrome.runtime.lastError.message:''});});}"
         "catch(e){res({info:null,err:String(e)});}});}"
         "try{for(var i=0;i<40;i++){if(typeof chrome!=='undefined'"
         "&&chrome.management&&chrome.developerPrivate)break;"
         "await new Promise(function(r){setTimeout(r,250);});}"
         "if(!(typeof chrome!=='undefined'&&chrome.management"
         "&&chrome.developerPrivate)){report(false,"
         "'manager-api-unavailable');return;}"
         "if(act==='verify'){var vv=await info();"
         "report(true,'state-'+(vv.info?vv.info.state:'missing'));"
         "return;}"
         "if(act==='disable'||act==='enable'){"
         "var en=act==='enable';"
         "var cbErr=await new Promise(function(res){"
         "chrome.management.setEnabled(id,en,function(){"
         "res(chrome.runtime.lastError?"
         "chrome.runtime.lastError.message:'');});});"
         "var v=await info();var state=v.info?v.info.state:'';"
         "if(en&&state==='ENABLED')report(true,'ENABLED');"
         "else if(!en&&state==='DISABLED')"
         "report(true,'DISABLED');"
         "else report(false,cbErr||('state-'+(state||'missing')));"
         "return;}"
         "if(act==='remove'){"
         "var cbErr2=await new Promise(function(res){"
         "chrome.management.uninstall(id,"
         "{showConfirmDialog:false},function(){"
         "res(chrome.runtime.lastError?"
         "chrome.runtime.lastError.message:'');});});"
         "var v2=await info();"
         "if(!v2.info)report(true,'removed');"
         "else if(/cancel/i.test(cbErr2))"
         "report(false,'cancelled');"
         "else report(false,cbErr2||'still-registered');"
         "return;}"
         "report(false,'invalid-action');"
         "}catch(e){report(false,'exception-'+String(e));}})();";
}
// مهلة بلا نتيجة (تبديل 20ث/إزالة 180ث): لا إعلان
// فشل أعمى قد يكون كاذبًا إن طُبِّق الفعل وفُقدت
// نتيجته (ملاحظة مراجع IMMR)؛ تحقق حالة واحد من
// إطار المدير الموثوق بنفس الـnonce، ومهلة ثانية
// 15ث لنتيجة التحقق وحدها. قرار حوار حقيقي يصل
// أثناء التحقق يسبق نتيجة التحقق فيحسم كما هو.
inline void OnImmediateTimeout(const std::string& nonce) {
  ImmediateRequest* req = FindImmediate(nonce);
  if (!req) return;
  if (req->verify_attempted) {
    FinishImmediate(nonce, false, "timeout-unverified");
    return;
  }
  req->verify_attempted = true;
  ImmediateRequest copy = *req;
  Log("EXT_IMMEDIATE",
      "timeout-verify action=" + copy.action + " id=" + copy.id);
  auto slot = ExtWindowSlot();
  CefRefPtr<CefBrowser> browser = slot ? slot->Browser() : nullptr;
  CefRefPtr<CefFrame> frame =
      browser ? browser->GetMainFrame() : nullptr;
  std::string url = frame ? frame->GetURL().ToString() : "";
  if (!frame || !IsManagerUrl(url)) {
    FinishImmediate(nonce, false, "timeout-unverified-manager");
    return;
  }
  frame->ExecuteJavaScript(ImmediateJs(copy, true), url, 0);
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce(
          [](std::string n) { OnImmediateTimeout(n); }, nonce),
      15000);
}
inline void InjectImmediate(ImmediateRequest req) {
  auto slot = ExtWindowSlot();
  CefRefPtr<CefBrowser> browser = slot ? slot->Browser() : nullptr;
  CefRefPtr<CefFrame> frame =
      browser ? browser->GetMainFrame() : nullptr;
  if (!slot || !frame) {
    if (req.attempts < 20) {
      req.attempts++;
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](ImmediateRequest r) { InjectImmediate(r); },
              req),
          500);
    } else {
      FinishImmediate(req.nonce, false, "manager-unavailable");
    }
    return;
  }
  std::string url = frame->GetURL().ToString();
  if (!IsManagerUrl(url)) {
    // مدير/متجر ظاهر برابط آخر: يُحفظ ويُستعاد في
    // FinishImmediate بعد نتيجة أي فعل.
    if (req.restore_url.empty() && slot->Visible())
      req.restore_url = url;
    frame->LoadURL("chrome://extensions/");
    req.attempts++;
    if (req.attempts > 20) {
      FinishImmediate(req.nonce, false, "manager-load-failed");
      return;
    }
    // تحديث طلب الطابور بنسخة المحاولة/الاستعادة.
    for (auto& queued : ImmediateQueue())
      if (queued.nonce == req.nonce) queued = req;
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](ImmediateRequest r) { InjectImmediate(r); },
            req),
        500);
    return;
  }
  if (req.action == "remove") {
    req.was_hidden = !slot->Visible();
    for (auto& queued : ImmediateQueue())
      if (queued.nonce == req.nonce) queued = req;
    if (req.was_hidden) {
      // حوار التأكيد الأصلي يجب أن يراه المستخدم؛
      // النافذة بمقاس مدير ممركز كما ShowExtensions.
      slot->ShowWindow(CefRect(90, 30, 1100, 740));
    }
    // نقرة موثوقة أسفل يسار إطار المدير تنقل تفعيل
    // المستخدم؛ الحوار نفسه تأكيده وحده.
    CefMouseEvent event;
    event.x = 30;
    event.y = 700;
    browser->GetHost()->SendMouseClickEvent(event, MBT_LEFT,
                                            false, 1);
    browser->GetHost()->SendMouseClickEvent(event, MBT_LEFT,
                                            true, 1);
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](ImmediateRequest r, CefRefPtr<CefFrame> f,
               std::string u) {
              f->ExecuteJavaScript(ImmediateJs(r), u, 0);
            },
            req, frame, url),
        300);
  } else {
    frame->ExecuteJavaScript(ImmediateJs(req), url, 0);
  }
  // مهلة: تعطيل/تفعيل 20ث، وإزالة 180ث بانتظار
  // قرار المستخدم في الحوار الأصلي؛ عندها تحقق
  // حالة قبل أي إعلان (OnImmediateTimeout).
  int timeout_ms = req.action == "remove" ? 180000 : 20000;
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce(
          [](std::string nonce) { OnImmediateTimeout(nonce); },
          req.nonce),
      timeout_ms);
}
inline void RunNextImmediate() {
  if (ImmediateBusy() || ImmediateQueue().empty()) return;
  ImmediateBusy() = true;
  InjectImmediate(ImmediateQueue().front());
}
// فعل فوري مسلسل: طلب أثناء آخر ينتظر دوره في
// ذاكرة الجلسة وحدها (لا قرص ولا إعادة تشغيل).
inline void ImmediateExtAction(const std::string& action,
                               const std::string& id,
                               ImmediateCallback callback) {
  ImmediateRequest req;
  // IMMR-01: nonce عشوائي غير متوقع لكل فعل، فريد
  // بين المعلّق والمجسات، ولا يُسجَّل أبدًا.
  for (int attempt = 0; attempt < 4 && req.nonce.empty();
       ++attempt) {
    std::string candidate = RandomImmediateNonce();
    if (!candidate.empty() && !FindImmediate(candidate) &&
        !ImmediateProbeNonces().count(candidate))
      req.nonce = candidate;
  }
  req.action = action;
  req.id = id;
  req.callback = std::move(callback);
  if (req.nonce.empty()) {
    Log("EXT_IMMEDIATE",
        "request action=" + action + " id=" + id +
            " nonce-unavailable=1");
    if (req.callback) req.callback(false, "nonce-unavailable");
    return;
  }
  Log("EXT_IMMEDIATE",
      "request action=" + action + " id=" + id);
  ImmediateQueue().push_back(std::move(req));
  RunNextImmediate();
}
// اختبار فقط (--actions-after ext-immediate): نفس
// محرك الأسطح، ونتيجته في السجل.
inline void ProbeImmediateAction(const std::string& action,
                                 const std::string& id) {
  if (action == "api-list") {
    // مجس فقط: جرد واجهات مدير Chromium المتاحة
    // فعلًا (بحثًا عن إغلاق options؛ chrome.windows/
    // tabs غير متاحين مقاسًا) بنفس قناة nonce.
    auto slot = ExtWindowSlot();
    CefRefPtr<CefBrowser> browser =
        slot ? slot->Browser() : nullptr;
    CefRefPtr<CefFrame> frame =
        browser ? browser->GetMainFrame() : nullptr;
    Log("EXT_IMMEDIATE_PROBE", "action=api-list");
    if (!frame) return;
    std::string nonces_js;
    for (int i = 0; i < 10; ++i) {
      std::string nonce = RandomImmediateNonce();
      if (nonce.empty()) return;
      ImmediateProbeNonces().insert(nonce);
      nonces_js += (i ? "," : "") + ("'" + nonce + "'");
    }
    frame->ExecuteJavaScript(
        "(function(){var ns=[" + nonces_js +
            "];var all='dev-'+Object.keys("
            "chrome.developerPrivate||{}).sort().join('-')"
            "+'-mgmt-'+Object.keys(chrome.management||{})"
            ".sort().join('-');"
            "for(var i=0;i<ns.length;i++){var chunk="
            "all.slice(i*100,(i+1)*100);if(!chunk)break;"
            "console.log('ONYX_EXT_IMMEDIATE '+JSON.stringify("
            "{nonce:ns[i],ok:true,detail:chunk}));}})();",
        frame->GetURL(), 0);
    return;
  }
  if (action == "info") {
    auto slot = ExtWindowSlot();
    CefRefPtr<CefBrowser> browser =
        slot ? slot->Browser() : nullptr;
    CefRefPtr<CefFrame> frame =
        browser ? browser->GetMainFrame() : nullptr;
    Log("EXT_IMMEDIATE_PROBE",
        "action=info id=" + id + " visible=" +
            (slot && slot->Visible() ? "1" : "0") +
            " url=" +
            (frame ? frame->GetURL().ToString() : ""));
    std::string nonce = RandomImmediateNonce();
    if (frame && !nonce.empty()) {
      ImmediateProbeNonces().insert(nonce);
      frame->ExecuteJavaScript(
          "(function(){chrome.developerPrivate."
          "getExtensionInfo('" +
              id +
              "',function(i){console.log('ONYX_EXT_IMMEDIATE '"
              "+JSON.stringify({nonce:'" +
              nonce +
              "',ok:!!i,detail:i?"
              "i.state:'missing'}));});})();",
          frame->GetURL(), 0);
    }
    return;
  }
  if (action == "options") {
    // مجس فقط: فتح options بخدمة Chromium نفسها
    // (تنقّل تبويب Alloy إلى chrome-extension://
    // لا يصلها مقاسًا) لإثبات حظرها معطّلة.
    auto slot = ExtWindowSlot();
    CefRefPtr<CefBrowser> browser =
        slot ? slot->Browser() : nullptr;
    CefRefPtr<CefFrame> frame =
        browser ? browser->GetMainFrame() : nullptr;
    Log("EXT_IMMEDIATE_PROBE", "action=options id=" + id);
    std::string nonce = RandomImmediateNonce();
    if (frame && !nonce.empty()) {
      ImmediateProbeNonces().insert(nonce);
      frame->ExecuteJavaScript(
          "(function(){try{chrome.developerPrivate."
          "showOptions('" +
              id +
              "',function(){console.log('ONYX_EXT_IMMEDIATE '"
              "+JSON.stringify({nonce:'" +
              nonce +
              "',ok:true,detail:"
              "'options-shown'}));});}catch(e){console.log("
              "'ONYX_EXT_IMMEDIATE '+JSON.stringify({nonce:'" +
              nonce +
              "',"
              "ok:false,detail:String(e).slice(0,80)}));}})();",
          frame->GetURL(), 0);
    }
    return;
  }
  ImmediateExtAction(action, id, [](bool, const std::string&) {});
}
inline void ProbeExtPrefs(
    CefRefPtr<CefRequestContext> browser_ctx) {
  auto global = CefRequestContext::GetGlobalContext();
  for (const char* name :
       {"extensions.settings", "extensions.toolbar.pinned_extensions",
        "extensions.ui.developer_mode", "extensions"}) {
    Log("EXT_PREFS_PROBE",
        std::string("name=") + name + " global_has=" +
            (global && global->HasPreference(name) ? "1" : "0") +
            " global_can_set=" +
            (global && global->CanSetPreference(name) ? "1" : "0") +
            " browser_has=" +
            (browser_ctx && browser_ctx->HasPreference(name)
                 ? "1"
                 : "0") +
            " browser_can_set=" +
            (browser_ctx && browser_ctx->CanSetPreference(name)
                 ? "1"
                 : "0"));
  }
}

}  // namespace onyx_ext
