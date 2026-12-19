// ONYX RUST — مضيف مرحلة 6 فوق 4 و5 و2 و3: تعليق تبويبات فعلي
// واسترداد جلسة/PDF/طباعة/وسائط/RTL فوق CEF Alloy (Linux إثباتًا).
// مرحلتا 4 و5 فوق 2 و3: تنزيلات/إشارات/سجل/خزنة/أذونات/مسح/إضافات/محفظة فوق CEF Alloy (Linux إثباتًا).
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
#include <chrono>
#include <ctime>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <string>
#include <functional>
#include <map>
#include <mutex>
#include <set>
#include <vector>
#include <cerrno>
#include <dirent.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>
#include "sandbox_gate.h"
#include "stage23_core.h"
// حدود المحرك Rust فعليًا (R-01): قرار/حقن/عدّاد/عنوان من
// crates/shell/src/ffi.rs خلف EngineBoundary.
extern "C" {
int onyx_shields_decide(const char*, const char*, const char*, int, const char*);
// TEAM9: فك إخفاء CNAME حي في مسار طلبات stage6 كما
// stage7 (نفس مدخل FFI؛ أول طلب مموّه مرشح ينتظر
// امتلاء الكاش انتظارًا محدودًا داخل Rust).
int onyx_shields_decide_cname(const char*, const char*, const char*, int,
                              const char*);
// TEAM10: قرار كامل redirect/removeparam/CNAME/طريقة.
int onyx_shields_decide_full(const char*, const char*, const char*, int,
                             const char*, const char*, int, char*, int,
                             int*, char*, int, char*, int);
int onyx_injection_js(const char*, int, int, const char*, char*, int);
// TEAM7-INTEGRATION (TEAM7-HOST-01/SVC-HOST-01): LinkRuntime
// + OwnServices بمستدعين حيين من هذا المضيف.
// TEAM8-TF456: خرج ديناميكي يملكه Rust (TF-05/TF-06):
// لا بفر ثابت يفشل صامتًا ولا حجم مشتق من الداخل؛
// الفشل مؤشر فارغ وحالة صريحة، والتحرير بنفس الطول.
char* onyx_link_navigation_alloc(const char*, const char*, const char*, int,
                                 int, int, const char*, long long*, char*,
                                 int, int*);
char* onyx_link_history_prune_alloc(const char*, long long, int, long long*,
                                    long long*, int*);
void onyx_link_free(char*, long long);
int onyx_link_new_tab(long long, int, long long, long long*);
int onyx_link_download_complete(const char*, long long, const char*,
                                const char*, const char*);
int onyx_link_services_rows(const char*, char*, int);
// TF-08: عزل حالة التكامل العابرة عند إغلاق خاصة.
void onyx_link_reset_transient_state();
long long onyx_note_blocked(const char*, const char*);
long long onyx_site_blocked_count(const char*);
void onyx_reset_site_count(const char*);
int onyx_strip_cookie(const char*, const char*, int);
int onyx_https_upgrade(const char*, int, char*, int);
int onyx_resolve_input(const char*, const char*, char*, int);
int onyx_stage45_page(const char*, const char*, const char*, char*, int);
int onyx_stage45_action(const char*, const char*, const char*, char*, int);
int onyx_stage45_action_body(const char*, const char*, const unsigned char*, int, int, char*, int);
int onyx_stage6_action_body(const char*, const char*, const unsigned char*, int, int, char*, int);
int onyx_gpc_effective(int, int);
int onyx_permission_decide(const char*, const char*, int);
int onyx_extension_scripts(const char*, const char*, char*, int);
int onyx_extension_scripts_frame(const char*, const char*, int, char*, int);
int onyx_safe_download_name(const char*, const char*, const char*, char*, int);
int onyx_is_dangerous_file(const char*);
int onyx_permission_names(int, char*, int);
int onyx_stage6_page(const char*, const char*, const char*, char*, int);
int onyx_stage6_action(const char*, const char*, const char*, char*, int);
int onyx_tab_should_suspend(long long, int, int, int, long long);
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
#include "include/cef_process_message.h"
#include "include/cef_menu_model.h"
#include "include/cef_menu_model_delegate.h"
#include "include/cef_render_process_handler.h"
#include "include/cef_request_context.h"
#include "include/cef_request_handler.h"
#include "include/cef_resource_request_handler.h"
#include "include/cef_resource_handler.h"
#include "include/cef_response.h"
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

// C6-PRIV (REV2-01/02): لا سر في سجل/جلسة/شريط من query فعل
// داخلي، ولا مجلد خاصة متوقع أو بلا 0700، ولا حذف يتبع روابط.
static std::string StripQuery(const std::string& url) {
  size_t cut = url.find_first_of("?#");
  return cut == std::string::npos ? url : url.substr(0, cut);
}
static std::string SafeUrlForLog(const std::string& url) {
  if (url.rfind("data:", 0) == 0)
    return "data:(internal " + std::to_string(url.size()) + " bytes)";
  if (url.rfind("file://", 0) == 0 &&
      url.find("/playlist-player-") != std::string::npos)
    return "onyx://playlist(player)";
  std::string cut = StripQuery(url);
  size_t scheme = cut.find("://");
  if (scheme != std::string::npos) {
    size_t auth = scheme + 3;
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
static bool MakePrivateTempDir(const char* tmpl_literal, std::string* out) {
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
static bool RemovePrivateTree(const std::string& path) {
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
static bool WriteFile0600Atomic(const std::string& path,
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
static bool AppendFile0600(const std::string& path,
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
  long long suspend_idle_override = 0;  // عتبة اختبار صريحة فقط
  std::string pdf_out;                  // حفظ PDF بعد أول تحميل (اختبار)
  std::string url_template;             // {i} لتبويبات قياس متماثلة
  bool no_restore = false;
  int activate_after_seconds = 0;
  int activate_index = -1;
  int navigate_after_seconds = 0;  // اختبار: sec|url
  std::string navigate_after_url;
};
static Options g_opt;
static int g_blocked_total = 0;
static int g_windows_open = 0;
static onyx::Profile g_profile;
static std::string g_profile_dir;
// مجلد نافذة الخاصة الأولى يُنشأ في main قبل CEF حتى يكون
// فشله خروجًا صريحًا لا نافذة على بروفايل العادية (C6-PRIV).
static std::string g_initial_private_dir;
static void SaveProfileNow() {
  if (!g_profile_dir.empty()) onyx::SaveProfile(g_profile_dir, g_profile);
}
// فلاتر مستخدم مجلد بعينه (TEAM9 عزل stage6 كما
// TF-04 في stage7): خاصة تقرأ filters.txt بروفايلها
// المؤقت لا العادية، فيتطابق حجب الطلبات مع حقن
// العارض. كاش لكل مسار بمفتاح (mtime+حجم) تحت قفل:
// لا قراءة قرص مع كل طلب (S23-08) ولا سباق خيوط
// إدخال/إخراج على الخريطة.
static std::string CustomFiltersTextFor(const std::string& dir) {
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
static onyx::Profile RequestProfileFor(const std::string& dir) {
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
static size_t PruneHistoryViaLink(std::vector<std::string>* lines,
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
static void LogServicesGates(const std::string& profile_dir) {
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
static bool IsStage6Page(const std::string& page) {
  return page == "reliability" || page == "import" || page == "update" ||
         page == "accessibility" || page == "recovery";
}
static bool IsInternalPage(const std::string& page) {
  return IsStage45Page(page) || IsStage6Page(page);
}
static std::string Stage45PageHtml(const std::string& page,
                                   const std::string& query,
                                   const std::string& dir = "") {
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
static std::string Stage45Action(const std::string& page,
                                 const std::string& query,
                                 const std::string& dir = "") {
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
static void WipeString(std::string* s) {
  if (s && !s->empty()) std::fill(s->begin(), s->end(), '\0');
}
static std::string InternalActionBody(const std::string& page,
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
static bool ReadInternalPostBody(CefRefPtr<CefRequest> request,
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
static std::map<uint32_t, CefRefPtr<CefDownloadItemCallback>>
    g_download_callbacks;
// تنزيل خطر معلّق بانتظار تأكيد صريح قبل الحفظ (S45-03).
struct PendingDownload {
  CefRefPtr<CefBeforeDownloadCallback> callback;
  std::string path;
  std::string dir;  // بروفايل/خاصة صاحبة التنزيل
};
static std::map<uint32_t, PendingDownload> g_pending_downloads;

// مزامنة قراراتنا إلى حالة محتوى Chromium حتى لا تغلب
// حالة محفوظة قديمة قرار block عندنا (S45-02/08).
static void SyncPermissionContentSettings(CefRefPtr<CefRequestContext> ctx,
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
static void ClearHostData(const std::map<std::string, std::string>& params,
                          CefRefPtr<CefRequestContext> ctx = nullptr) {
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
static void UpsertDownloadRecord(const std::string& dir, uint32_t id,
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
  char buf[4096];
  int n = onyx_resolve_input(raw.c_str(), g_profile.search_engine.c_str(),
                             buf, sizeof(buf));
  if (n > 0) return std::string(buf, n);
  return "onyx://newtab";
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
      btn->SetAccessibleName(text);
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
    // حد صريح بلا ادعاء: فك تمويه CNAME حي بانتظار
    // محدود (TEAM9)؛ أول طلب طرف ثالث مموّه قد يمر.
    add(t("حد حالي: فك تمويه CNAME حي بانتظار محدود",
          "Current limit: live CNAME uncloaking, bounded wait"),
        color::kMuted, 0, false);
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
                  CefRefPtr<CefPermissionPromptCallback> callback,
                  std::string dir)
      : origin_(std::move(origin)), bits_(bits), callback_(callback),
        dir_(std::move(dir)) {}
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
    char names[512];
    int nn = onyx_permission_names(static_cast<int>(bits_), names, sizeof(names));
    std::string perm_names = nn > 0 ? std::string(names, nn) : "";
    add((ar ? "طلب إذن من: " : "Permission request from: ") + origin_, 0,
        false);
    add((ar ? "الإذن المطلوب: " : "Requested: ") + perm_names, 0, false);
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
                            "&decision=" + (id == 1 ? "allow" : "block"),
                        dir_);
        }
      }
    }
    answered_ = true;
    if (callback_)
      callback_->Continue(id == 1 ? CEF_PERMISSION_RESULT_ACCEPT
                                  : CEF_PERMISSION_RESULT_DENY);
    Log("PERMISSION_PROMPT_ANSWER", std::to_string(id));
    if (window_) window_->Close();
  }
  void Close() { if (window_) window_->Close(); }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    // إغلاق بلا جواب = رفض، لا callback معلق (S45-08).
    if (!answered_ && callback_) {
      callback_->Continue(CEF_PERMISSION_RESULT_DENY);
      Log("PERMISSION_PROMPT_CLOSED_DENY", origin_);
    }
    callback_ = nullptr;
  }

 private:
  std::string origin_;
  uint32_t bits_;
  bool answered_ = false;
  std::string dir_;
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

// TEAM10-ADBLOCK-HOST: خدمة مورد $redirect البديل محليًا
// بدل إلغاء الطلب. القرار والجسم والنوع من Rust عبر
// onyx_shields_decide_full؛ هنا تخزين مؤقت بمعرّف
// الطلب بين OnBeforeResourceLoad وGetResourceHandler
// فقط، بسقف صريح حتى لا تتراكم طلبات أُلغيت قبل الخدمة.
struct PendingRedirect {
  std::string mime;
  std::string body;
};
static std::mutex g_pending_redirect_mutex;
static std::map<uint64_t, PendingRedirect> g_pending_redirects;
static void StorePendingRedirect(uint64_t id, PendingRedirect pending) {
  std::lock_guard<std::mutex> lock(g_pending_redirect_mutex);
  if (g_pending_redirects.size() >= 256) g_pending_redirects.clear();
  g_pending_redirects[id] = std::move(pending);
}
static bool TakePendingRedirect(uint64_t id, PendingRedirect* out) {
  std::lock_guard<std::mutex> lock(g_pending_redirect_mutex);
  auto it = g_pending_redirects.find(id);
  if (it == g_pending_redirects.end()) return false;
  *out = std::move(it->second);
  g_pending_redirects.erase(it);
  return true;
}
class RedirectResourceHandler : public CefResourceHandler {
 public:
  RedirectResourceHandler(std::string mime, std::string body)
      : mime_(std::move(mime)), body_(std::move(body)) {}
  bool Open(CefRefPtr<CefRequest>, bool& handle_request,
            CefRefPtr<CefCallback>) override {
    handle_request = true;
    return true;
  }
  void GetResponseHeaders(CefRefPtr<CefResponse> response,
                          int64_t& response_length,
                          CefString& redirect_url) override {
    response->SetStatus(200);
    response->SetStatusText("OK");
    response->SetMimeType(mime_);
    response->SetHeaderByName("Cache-Control", "no-store", true);
    response_length = static_cast<int64_t>(body_.size());
    redirect_url.clear();
  }
  bool Skip(int64_t bytes_to_skip, int64_t& bytes_skipped,
            CefRefPtr<CefResourceSkipCallback>) override {
    int64_t remaining = static_cast<int64_t>(body_.size() - offset_);
    bytes_skipped = std::min(bytes_to_skip, remaining);
    offset_ += static_cast<size_t>(bytes_skipped);
    return true;
  }
  bool Read(void* data_out, int bytes_to_read, int& bytes_read,
            CefRefPtr<CefResourceReadCallback>) override {
    if (offset_ >= body_.size()) {
      bytes_read = 0;
      return false;
    }
    size_t n = std::min(static_cast<size_t>(bytes_to_read),
                        body_.size() - offset_);
    std::memcpy(data_out, body_.data() + offset_, n);
    offset_ += n;
    bytes_read = static_cast<int>(n);
    return true;
  }
  void Cancel() override {}

 private:
  std::string mime_;
  std::string body_;
  size_t offset_ = 0;
  IMPLEMENT_REFCOUNTING(RedirectResourceHandler);
};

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
      CefRefPtr<CefMediaAccessCallback> callback) override;
  bool OnBeforePopup(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, int,
                     const CefString& target_url, const CefString&,
                     WindowOpenDisposition, bool, const CefPopupFeatures&,
                     CefWindowInfo&, CefRefPtr<CefClient>&,
                     CefBrowserSettings&,
                     CefRefPtr<CefDictionaryValue>& extra_info,
                     bool*) override;
  bool OnBeforeDownload(CefRefPtr<CefBrowser>,
                        CefRefPtr<CefDownloadItem> item,
                        const CefString& suggested_name,
                        CefRefPtr<CefBeforeDownloadCallback> callback) override;
  void OnDownloadUpdated(CefRefPtr<CefBrowser>,
                         CefRefPtr<CefDownloadItem> item,
                         CefRefPtr<CefDownloadItemCallback> callback) override;
  CefRefPtr<CefResourceRequestHandler> GetResourceRequestHandler(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest>,
      bool, bool, const CefString&, bool&) override {
    return this;
  }
  CefRefPtr<CefCookieAccessFilter> GetCookieAccessFilter(
      CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
      CefRefPtr<CefRequest> request) override;
  CefResourceRequestHandler::ReturnValue OnBeforeResourceLoad(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request, CefRefPtr<CefCallback>) override;
  CefRefPtr<CefResourceHandler> GetResourceHandler(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request) override {
    PendingRedirect pending;
    if (!request || !TakePendingRedirect(request->GetIdentifier(), &pending))
      return nullptr;
    return new RedirectResourceHandler(pending.mime, pending.body);
  }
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
  bool pinned = false;
  bool suspended = false;
  double last_active_s = 0.0;  // steady-clock seconds
};
struct InitialTab {
  std::string url;
  std::string title;
  bool pinned = false;
  bool suspended = false;
};
static double NowS() {
  return std::chrono::duration<double>(
             std::chrono::steady_clock::now().time_since_epoch())
      .count();
}
static std::string SessionPath() {
  if (!g_opt.session_file.empty()) return g_opt.session_file;
  return g_profile_dir + "/session.txt";
}
static std::string EscField(std::string v) {
  std::string out;
  for (char c : v) {
    if (c == '\\') out += "\\\\";
    else if (c == '\t') out += "\\t";
    else if (c == '\n') out += "\\n";
    else out += c;
  }
  return out;
}

enum ButtonId {
  kBtnBack = 1, kBtnForward, kBtnReload, kBtnHome, kBtnShields, kBtnNewTab,
  kBtnMin, kBtnMax, kBtnCloseWin, kBtnTabBase = 100, kBtnTabCloseBase = 1000,
};
enum MenuId {
  kMenuNewTab = 1, kMenuPrivate, kMenuBookmarks, kMenuHistory,
  kMenuDownloads, kMenuSettings, kMenuFind, kMenuExit,
  kMenuPasswords = 20, kMenuPermissions, kMenuClearData, kMenuExtensions, kMenuWallet,
  kMenuReliability = 30, kMenuImport, kMenuUpdate, kMenuAccessibility,
  kMenuPrint, kMenuSavePdf, kMenuSuspendInactive,
};
enum AcceleratorId {
  kAccelNewTab = 1, kAccelCloseTab, kAccelOmnibox, kAccelReload,
  kAccelFind, kAccelZoomIn, kAccelZoomOut, kAccelZoomReset, kAccelReopen, kAccelPrint,
};

class PdfCallback : public CefPdfPrintCallback {
 public:
  void OnPdfPrintFinished(const CefString& path, bool ok) override {
    Log("PDF_DONE", std::string(ok ? "ok=1 " : "ok=0 ") + path.ToString());
  }
 private:
  IMPLEMENT_REFCOUNTING(PdfCallback);
};

class ShellWindow : public CefWindowDelegate,
                    public CefTextfieldDelegate,
                    public CefMenuButtonDelegate,
                    public CefMenuModelDelegate,
                    public CefBrowserViewDelegate {
 public:
  ShellWindow(bool private_window, std::vector<InitialTab> initial_urls)
      : private_window_(private_window),
        initial_urls_(std::move(initial_urls)) {
    client_ = new ShellClient(this);
    if (private_window_) {
      CefRequestContextSettings settings;
      // بلا cache_path: سياق في الذاكرة (كوكيز/كاش خاصة).
      request_context_ = CefRequestContext::CreateContext(settings, nullptr);
      if (!g_initial_private_dir.empty()) {
        private_dir_ = g_initial_private_dir;
        g_initial_private_dir.clear();
        private_ok_ = true;
      } else {
        private_ok_ =
            MakePrivateTempDir("/tmp/onyx-private-XXXXXX", &private_dir_);
      }
      if (!request_context_) private_ok_ = false;
      if (!private_ok_) {
        // Fail-closed صريح: لا نافذة، لا بروفايل عادية، لا سياق عام.
        Log("PRIVATE_WINDOW_REJECTED",
            request_context_ ? "no-private-dir" : "no-request-context");
        if (!private_dir_.empty()) RemovePrivateTree(private_dir_);
        private_dir_.clear();
        request_context_ = nullptr;
      }
    }
  }

  bool PrivateReady() const {
    return !private_window_ ||
           (private_ok_ && !private_dir_.empty() && request_context_);
  }
  void Create() {
    if (!PrivateReady()) {
      Log("PRIVATE_WINDOW_REJECTED", "create-refused");
      if (g_windows_open <= 0) CefQuitMessageLoop();
      return;
    }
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
  // post_state: 0 تنقّل عادي، 1 جسم POST مقروء،
  // 2 POST/طريقة مرفوضة (لا تنفيذ، تحميل الأساس فقط).
  bool HandleInternalUrl(int browser_id, const std::string& url,
                         const std::string& post_body = "",
                         int post_state = 0);
  // S23-01 + C6-FIX-HOST (REVSEC-04): تنقّل onyx:// مسموح
  // فقط إن كان التبويب الحالي صفحة داخلية صريحة عند
  // المضيف (tab.url يضبطها LoadIntoTab/OpenTab قبل
  // التحميل، وفعل المستخدم من شريط العنوان/القائمة يمر
  // بهما مباشرة لا بهذه البوابة). الفارغ وabout:blank
  // لم يعودا سماحًا: محتوى ويب يملك سياق about:blank أو
  // تبويب لم يُحدَّث بعد لا يجتاز إلى فعل داخلي GET/POST.
  bool InternalNavigationAllowed(int browser_id) {
    int i = TabIndexForBrowser(browser_id);
    if (i < 0) return false;
    const std::string& cur = tabs_[i].url;
    return cur.rfind("onyx://", 0) == 0;
  }
  bool IsPrivate() const { return private_window_; }
  // عزل خاصة تنفيذًا (S45-01): كل أفعال/بيانات الخاصة في
  // مجلد مؤقت خاص بها يمحى عند الإغلاق، لا بروفايل العادية.
  std::string DataDir() const {
    return private_window_ ? private_dir_ : g_profile_dir;
  }
  // TEAM9 عزل طلبات stage6 (باقي TF-04 المعلن): إعدادات
  // موقع للطلبات من بروفايل النافذة نفسها — خاصة من
  // بروفايلها المؤقت (افتراضياته/استثناءاته كما يقرأها
  // العارض)، لا استثناء/افتراض العادية. تغيير Shields
  // في خاصة stage6 ما زال محظورًا
  // (PRIVATE_SHIELDS_CHANGE_BLOCKED) فلا خريطة حية
  // كـprivate_sites_ في stage7؛ الملف المخزّن هو مصدر
  // الحقيقة الوحيد كما الحقن.
  onyx::SiteShields SiteShieldsFor(const std::string& host) const {
    if (private_window_) return RequestProfileFor(private_dir_).ForHost(host);
    return g_profile.ForHost(host);
  }
  // GPC الطلبات من بروفايل النافذة نفسها كذلك.
  bool RequestGpc() const {
    if (private_window_) return RequestProfileFor(private_dir_).gpc;
    return g_profile.gpc;
  }
  // TEAM8-TF04: مجلد الخاصة يرافق إنشاء المتصفح نفسه
  // (extra_info يصل العارض في OnBrowserCreated قبل أي
  // سياق صفحة) فلا سباق رسالة عملية مع أول حقن.
  CefRefPtr<CefDictionaryValue> PrivateExtraInfo() const {
    if (!private_window_) return nullptr;
    auto info = CefDictionaryValue::Create();
    info->SetString("onyx_private_dir", private_dir_);
    return info;
  }
  CefRefPtr<CefRequestContext> RequestContext() const {
    // خاصة بلا سياقها لا ترث العام (كوكيز/كاش العادية) أبدًا.
    if (private_window_) return request_context_;
    return request_context_ ? request_context_
                            : CefRequestContext::GetGlobalContext();
  }
  bool DownloadControl(const std::map<std::string, std::string>& params);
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
    if (!private_window_) {
      ++g_profile.ads_blocked;
      if (third_party) ++g_profile.trackers_blocked;
      SaveProfileNow();
    }
    RefreshChrome();
  }
  void NoteHttpsUpgrade() {
    if (private_window_) return;  // لا عدّاد عادية من خاصة
    ++g_profile.https_upgrades;
    SaveProfileNow();
  }
  void HandleShieldsAction(int action);
  int BlockedHere() const { return blocked_here_; }

  void OpenTab(const std::string& url, bool activate = true,
               bool pinned = false, bool suspended = false,
               const std::string& title = "");
  void SuspendTab(size_t index);
  void ResumeTab(size_t index);
  void SuspendInactive(bool force);
  void CheckSuspendTimer();
  void PrintActive(bool to_pdf);
  std::string LoadUrlFor(const std::string& url);
  void CloseTab(size_t index);
  void ActivateTab(size_t index);
  void NavigateActive(const std::string& input);
  void ShowShieldsPanel();
  void ShowPermissionPrompt(
      const std::string& origin, uint32_t bits,
      CefRefPtr<CefPermissionPromptCallback> callback);
  void ShowFindBar();
  void ApplyStateForScreenshot();
  void SaveSession(bool clean_exit = false);
  // LINK-05 (TEAM7-HOST): احتفاظ التاريخ في كل مسار حي
  // عند المضيف — تحميل/تسجيل/استيراد/فعل تاريخ — بقاعدة
  // Rust نفسها (افتراضي 90، -1 للأبد) من pref البروفايل.
  // الأسطر الكاملة (وقت/رابط/عنوان) هي مصدر الحقيقة؛
  // الحفظ لا يفقد الوقت والعنوان كما كان.
  void RefreshHistoryFromLines() {
    history_.clear();
    for (const std::string& line : history_lines_) {
      size_t t1 = line.find('\t');
      size_t t2 = t1 == std::string::npos ? t1 : line.find('\t', t1 + 1);
      std::string url = t2 == std::string::npos
                            ? line
                            : line.substr(t1 + 1, t2 - t1 - 1);
      history_.push_back(url);
    }
  }
  void SaveHistory() {
    if (private_window_) return;
    std::string content;
    for (auto& line : history_lines_) content += line + "\n";
    WriteFile0600Atomic(g_profile_dir + "/history.txt", content);
  }
  // يعيد قراءة الملف (Rust قد كتبه استيرادًا/حذفًا) ثم
  // يقصّ المنتهي ويعيد كتابته مقصوصًا إن قصّ شيئًا.
  // خاصة لا تلمس سجل العادية أصلًا (S45-01).
  void PruneHistoryRetention(const char* reason) {
    if (private_window_) return;
    std::vector<std::string> lines;
    std::ifstream in(g_profile_dir + "/history.txt");
    std::string line;
    while (std::getline(in, line))
      if (!line.empty()) lines.push_back(line);
    size_t pruned = PruneHistoryViaLink(
        &lines, static_cast<long long>(std::time(nullptr)),
        g_profile.history_retention_days);
    history_lines_ = lines;
    RefreshHistoryFromLines();
    if (pruned > 0) {
      SaveHistory();
      Log("HISTORY_RETENTION_PRUNED",
          std::string(reason) + " count=" + std::to_string(pruned) +
              " pref_days=" +
              std::to_string(g_profile.history_retention_days));
    }
  }
  void LoadHistory() { PruneHistoryRetention("load"); }
  void ClearHistoryMemory() {
    history_.clear();
    history_lines_.clear();
  }
  void AddBookmarkForActive() {
    if (private_window_) {
      Log("PRIVATE_BOOKMARK_BLOCKED", "");
      return;
    }
    Tab* tab = ActiveTab();
    if (!tab || tab->url.rfind("http", 0) != 0) return;
    for (auto& sc : g_profile.shortcuts)
      if (sc.second == tab->url) return;
    g_profile.shortcuts.push_back({tab->title, tab->url});
    SaveProfileNow();
    Stage45Action("bookmarks",
                  "action=add&title=" + UrlEncode(tab->title) +
                      "&url=" + UrlEncode(tab->url) + "&folder=",
                  g_profile_dir);  // عادية فقط: الخاصة محظورة أعلاه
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
  bool private_ok_ = false;
  std::string private_dir_;
  std::vector<InitialTab> initial_urls_;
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
  std::vector<std::string> history_lines_;  // أسطر كاملة بوقتها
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

  back_btn_ = MakeButton(g_profile.Ar() ? ">" : "<", kBtnBack,
                         layout::kToolbarButton, color::kBg, color::kWhite);
  back_btn_->SetAccessibleName(g_profile.Ar() ? "رجوع" : "Back");
  forward_btn_ = MakeButton(g_profile.Ar() ? "<" : ">", kBtnForward,
                            layout::kToolbarButton, color::kBg, color::kWhite);
  forward_btn_->SetAccessibleName(g_profile.Ar() ? "تقدم" : "Forward");
  auto reload_btn = MakeButton("R", kBtnReload, layout::kToolbarButton,
                               color::kBg, color::kWhite);
  auto home_btn = MakeButton("Home", kBtnHome, 52, color::kBg, color::kWhite);
  toolbar_->AddChildView(back_btn_);
  toolbar_->AddChildView(forward_btn_);
  toolbar_->AddChildView(reload_btn);
  toolbar_->AddChildView(home_btn);

  omnibox_ = CefTextfield::CreateTextfield(this);
  omnibox_->SetPlaceholderText(g_profile.Ar() ? "ابحث أو اكتب عنوانًا"
                                              : "Search or type a URL");
  omnibox_->SetAccessibleName(g_profile.Ar() ? "شريط العنوان والبحث"
                                             : "Address and search bar");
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
  shields_btn_->SetAccessibleName(g_profile.Ar() ? "درع الحماية" : "Shields");
  toolbar_->AddChildView(shields_btn_);
  menu_btn_ = CefMenuButton::CreateMenuButton(
      this, g_profile.Ar() ? "القائمة" : "Menu");
  menu_btn_->SetAccessibleName(g_profile.Ar() ? "القائمة الرئيسية"
                                              : "Main menu");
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
  window->SetAccelerator(kAccelPrint, 'P', false, true, false, true);

  LoadHistory();
  if (initial_urls_.empty()) initial_urls_.push_back({"onyx://newtab", "", false, false});
  // النافذة تظهر بأول تبويب فورًا وبقية التبويبات بعدها، حتى لا
  // يحبس إنشاء متصفحات كثيرة أول رسم (قياس 10 تبويبات أظهر ذلك).
  OpenTab(initial_urls_[0].url, false, initial_urls_[0].pinned,
          initial_urls_[0].suspended, initial_urls_[0].title);
  ActivateTab(0);
  window->Show();
  if (initial_urls_.size() > 1) {
    std::vector<InitialTab> rest(initial_urls_.begin() + 1,
                                 initial_urls_.end());
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, std::vector<InitialTab> urls) {
              for (const auto& t : urls)
                self->OpenTab(t.url, false, t.pinned, t.suspended, t.title);
              self->ActivateTab(0);
              Log("TABS_OPENED_DEFERRED",
                  std::to_string(urls.size()) + " extra tab(s)");
            },
            CefRefPtr<ShellWindow>(this), rest),
        50);
  }
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce([](CefRefPtr<ShellWindow> self) {
        self->CheckSuspendTimer();
      }, CefRefPtr<ShellWindow>(this)),
      1000);
  Log("WINDOW_SHOWN", "tabs=" + std::to_string(tabs_.size()) +
                          (private_window_ ? " private" : ""));
  if (g_opt.activate_after_seconds > 0 && g_opt.activate_index >= 0) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, int idx) {
              Log("ACTIVATE_TAB_TEST", std::to_string(idx));
              self->ActivateTab(static_cast<size_t>(idx));
            },
            CefRefPtr<ShellWindow>(this), g_opt.activate_index),
        g_opt.activate_after_seconds * 1000);
  }
  if (g_opt.navigate_after_seconds > 0 && !g_opt.navigate_after_url.empty()) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, std::string url) {
              Log("NAVIGATE_AFTER_TEST", SafeUrlForLog(url));
              self->NavigateActive(url);
            },
            CefRefPtr<ShellWindow>(this), g_opt.navigate_after_url),
        g_opt.navigate_after_seconds * 1000);
  }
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
  if (private_window_ && !private_dir_.empty()) {
    bool removed = RemovePrivateTree(private_dir_);
    Log("PRIVATE_DIR_REMOVED", removed ? "ok=1" : "ok=0");
    private_dir_.clear();
    // TF-08: عزل حالة التكامل العابرة فلا تحكم حالة
    // الخاصة بروفايلًا لاحقًا في العملية نفسها.
    onyx_link_reset_transient_state();
    Log("LINK_TRANSIENT_STATE_RESET", "private-window-closed");
  }
  --g_windows_open;
  Log("WINDOW_DESTROYED", "open=" + std::to_string(g_windows_open));
  if (g_windows_open <= 0) CefQuitMessageLoop();
}

void ShellWindow::CloseWindow() {
  SaveSession(true);  // إغلاق نظيف: لا تقرير عطل عند الإقلاع التالي
  for (auto& tab : tabs_) {
    if (tab.view && tab.view->GetBrowser())
      tab.view->GetBrowser()->GetHost()->CloseBrowser(true);
  }
  if (window_) window_->Close();
}

std::string ShellWindow::DisplayUrl(const Tab& tab) {
  return tab.url.rfind("onyx://", 0) == 0 ? StripQuery(tab.url) : tab.url;
}


// TF-02: تسجيل مشاهدة NTP عبر LinkRuntime — مسار واحد
// لفتح تبويب جديد (OpenTab: زر/قائمة/اختصار/إقلاع) وللتنقّل
// إلى onyx://newtab داخل تبويب قائم (LoadIntoTab)، فلا
// يتجاوز فتحٌ فعلي العدّادَ وتدوير الخلفية. خاصة لا تكتب
// عدّادات العادية. يُستدعى قبل StartPageHtml حتى تُعرض
// الخلفية الجديدة نفسها.
void RegisterNewTabView(bool private_window) {
  if (private_window) return;
  long long views = g_profile.ntp_views;
  int bg = onyx_link_new_tab(
      g_profile.ntp_views, g_profile.background_index,
      static_cast<long long>(
          std::chrono::duration_cast<std::chrono::microseconds>(
              std::chrono::system_clock::now().time_since_epoch())
              .count()),
      &views);
  g_profile.ntp_views = views;
  g_profile.background_index = bg;
  SaveProfileNow();
}

void ShellWindow::LoadIntoTab(Tab& tab, const std::string& url) {
  // query فعل داخلي (قد تحمل سرًا) لا تبقى في تبويب/جلسة/شريط.
  tab.url = url.rfind("onyx://", 0) == 0 ? StripQuery(url) : url;
  std::string load = url;
  if (url == "onyx://newtab") {
    tab.title = "New Tab";
    RegisterNewTabView(private_window_);  // TF-02
    load = DataUrl(StartPageHtml(g_blocked_total));
  } else if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(7, url.find('?') == std::string::npos ? std::string::npos : url.find('?') - 7);
    tab.title = page;
    if (IsInternalPage(page)) {
      std::string query;
      size_t q = url.find('?');
      if (q != std::string::npos) query = url.substr(q + 1);
      // فعل من شريط العنوان/رابط ابتدائي (فعل مستخدم) يُنفذ
      // هنا؛ روابط الصفحات الداخلية تمر OnBeforeBrowse أولًا
      // فلا ازدواج. روابط الويب محظورة أصلًا (S23-01).
      if (query.find("action=") != std::string::npos) {
        auto params = onyx::QueryParams(url);
        if (page == "downloads") DownloadControl(params);
        Stage45Action(page,
                      private_window_ ? query + "&private=1" : query,
                      DataDir());
        if (page == "clear-data") ClearHostData(params, RequestContext());
        if (page == "permissions")
          SyncPermissionContentSettings(RequestContext(), DataDir());
      }
      if (private_window_) query = "private=1";
      load = DataUrl(Stage45PageHtml(page, query, DataDir()));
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

std::string ShellWindow::LoadUrlFor(const std::string& url) {
  if (url == "onyx://newtab") return DataUrl(StartPageHtml(g_blocked_total));
  if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(
        7, url.find('?') == std::string::npos ? std::string::npos
                                              : url.find('?') - 7);
    if (IsInternalPage(page)) {
      std::string query;
      size_t q = url.find('?');
      if (q != std::string::npos) query = url.substr(q + 1);
      if (private_window_) query = "private=1";
      return DataUrl(Stage45PageHtml(page, query, DataDir()));
    }
    return DataUrl(InternalPageHtml("Settings", history_, bookmarks_bar_on_));
  }
  return url;
}

void ShellWindow::OpenTab(const std::string& url_in, bool activate,
                          bool pinned, bool suspended,
                          const std::string& title_in) {
  std::string url = url_in;
  if (url.rfind("onyx://", 0) == 0 && url.find('?') != std::string::npos) {
    // أفعال داخلية في رابط ابتدائي تُطبق قبل العرض
    auto params = onyx::QueryParams(url);
    if (params.count("set") && private_window_) {
      Log("PRIVATE_SETTING_BLOCKED",
          params["set"].substr(0, params["set"].find(':')));
    } else if (params.count("set")) {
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
    if (params.count("action") && params["action"] == "bg-next" &&
        !private_window_) {
      g_profile.background_index = (g_profile.background_index + 1) % 4;
      SaveProfileNow();
    }
    {
      std::string pg = url.substr(7, url.find('?') - 7);
      if (IsInternalPage(pg) && params.count("action")) {
        if (pg == "downloads") DownloadControl(params);
        Stage45Action(pg,
                      url.substr(url.find('?') + 1) +
                          (private_window_ ? "&private=1" : ""),
                      DataDir());
        if (pg == "clear-data") ClearHostData(params, RequestContext());
        if (pg == "permissions")
          SyncPermissionContentSettings(RequestContext(), DataDir());
      }
    }
    // query العرض (بحث/إظهار) تبقى للعرض؛ query الفعل
    // نُفذت أعلاه ولا تبقى في عنوان التبويب.
    if (!params.count("action")) {
      // احتفظ بالرابط كاملًا للعرض أدناه
    } else {
      url = url.substr(0, url.find('?'));
    }
  }
  Tab tab;
  tab.url = url;
  tab.pinned = pinned;
  tab.suspended = suspended && url.rfind("onyx://", 0) != 0;
  tab.last_active_s = NowS();
  if (!title_in.empty()) tab.title = title_in;
  CefBrowserSettings settings;
  settings.background_color = color::kBg;
  std::string load = url;
  if (url == "onyx://newtab") {
    // TF-02: فتح فعلي (زر/قائمة/اختصار/إقلاع) يسجّل
    // المشاهدة كالتنقّل تمامًا؛ رابط بأفعال query
    // (bg-next مثلًا) نُفّذ أعلاه فلا عدّ مزدوج.
    if (url_in == "onyx://newtab") RegisterNewTabView(private_window_);
    load = DataUrl(StartPageHtml(g_blocked_total));
  } else if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(7, url.find('?') == std::string::npos ? std::string::npos : url.find('?') - 7);
    tab.title = page;
    if (IsInternalPage(page)) {
      std::string query;
      size_t q = url.find('?');
      if (q != std::string::npos) query = url.substr(q + 1);
      if (private_window_) query = "private=1";
      load = DataUrl(Stage45PageHtml(page, query, DataDir()));
      tab.url = StripQuery(url);
    } else {
      load = DataUrl(InternalPageHtml("Settings", history_, bookmarks_bar_on_));
    }
  }
  if (tab.url.rfind("onyx://", 0) == 0) tab.url = StripQuery(tab.url);
  if (!tab.suspended) {
    tab.view = CefBrowserView::CreateBrowserView(
        client_, load, settings, PrivateExtraInfo(), request_context_, this);
    tab.view->SetVisible(false);
    content_->AddChildView(tab.view);
    if (tab.view->GetBrowser())
      tab.browser_id = tab.view->GetBrowser()->GetIdentifier();
  }
  tabs_.push_back(tab);
  size_t index = tabs_.size() - 1;
  Log(tab.suspended ? "TAB_OPENED_SUSPENDED" : "TAB_OPENED",
      SafeUrlForLog(url) + " count=" + std::to_string(tabs_.size()));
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
  if (active_ < tabs_.size() && active_ != index)
    tabs_[active_].last_active_s = NowS();
  active_ = index;
  tabs_[index].last_active_s = NowS();
  if (tabs_[index].suspended) ResumeTab(index);
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (tabs_[i].view) tabs_[i].view->SetVisible(i == active_);
  }
  RebuildTabStrip();
  RefreshChrome();
  if (window_) window_->Layout();
}

void ShellWindow::SuspendTab(size_t index) {
  if (index >= tabs_.size() || index == active_) return;
  Tab& tab = tabs_[index];
  if (tab.suspended || tab.pinned || tab.url.rfind("onyx://", 0) == 0)
    return;
  // تعليق فعلي: إغلاق عارض التبويب وعملية عرضه، وإبقاء
  // الرابط والعنوان للاستئناف الفوري عند التفعيل.
  if (tab.view) {
    content_->RemoveChildView(tab.view);
    if (tab.view->GetBrowser())
      tab.view->GetBrowser()->GetHost()->CloseBrowser(true);
    tab.view = nullptr;
  }
  tab.browser_id = 0;
  tab.suspended = true;
  Log("TAB_SUSPENDED", "index=" + std::to_string(index) + " " +
                           SafeUrlForLog(tab.url));
  RebuildTabStrip();
  SaveSession();
}

void ShellWindow::ResumeTab(size_t index) {
  if (index >= tabs_.size()) return;
  Tab& tab = tabs_[index];
  if (!tab.suspended) return;
  tab.suspended = false;
  tab.last_active_s = NowS();
  CefBrowserSettings settings;
  settings.background_color = color::kBg;
  tab.view = CefBrowserView::CreateBrowserView(
      client_, LoadUrlFor(tab.url), settings, PrivateExtraInfo(),
      request_context_, this);
  tab.view->SetVisible(index == active_);
  content_->AddChildView(tab.view);
  if (tab.view->GetBrowser())
    tab.browser_id = tab.view->GetBrowser()->GetIdentifier();
  Log("TAB_RESUMED", "index=" + std::to_string(index) + " " +
                         SafeUrlForLog(tab.url));
  RebuildTabStrip();
  SaveSession();
}

void ShellWindow::SuspendInactive(bool force) {
  int done = 0;
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (i == active_ || tabs_[i].suspended) continue;
    long long idle = static_cast<long long>(NowS() - tabs_[i].last_active_s);
    int flags = (tabs_[i].pinned ? 2 : 0) |
                (tabs_[i].url.rfind("onyx://", 0) == 0 ? 16 : 0);
    bool yes = force
                   ? onyx_tab_should_suspend(999999, flags, 1, 1, 1) == 1
                   : onyx_tab_should_suspend(idle, flags, 1, 0,
                                             g_opt.suspend_idle_override) == 1;
    if (yes) {
      SuspendTab(i);
      ++done;
    }
  }
  Log("SUSPEND_INACTIVE", "suspended=" + std::to_string(done));
}

void ShellWindow::CheckSuspendTimer() {
  // وضع موفر الذاكرة من صفحة الاعتمادية + ضغط ذاكرة فعلي.
  std::string mode_text;
  {
    std::ifstream in(g_profile_dir + "/memory-saver.txt");
    if (in) std::getline(in, mode_text);
  }
  int mode = mode_text == "off" ? 0 : (mode_text == "maximum" ? 2 : 1);
  long long total_kb = 0, avail_kb = 0;
  {
    std::ifstream in("/proc/meminfo");
    std::string key;
    long long val;
    std::string unit;
    while (in >> key >> val >> unit) {
      if (key == "MemTotal:") total_kb = val;
      if (key == "MemAvailable:") avail_kb = val;
    }
  }
  bool pressure = total_kb > 0 &&
                  (avail_kb < 1536 * 1024 || avail_kb * 5 < total_kb);
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (i == active_ || tabs_[i].suspended) continue;
    long long idle = static_cast<long long>(NowS() - tabs_[i].last_active_s);
    int flags = (tabs_[i].pinned ? 2 : 0) |
                (tabs_[i].url.rfind("onyx://", 0) == 0 ? 16 : 0);
    if (onyx_tab_should_suspend(idle, flags, mode, pressure ? 1 : 0,
                                g_opt.suspend_idle_override) == 1)
      SuspendTab(i);
  }
  CefPostDelayedTask(
      TID_UI,
      base::BindOnce([](CefRefPtr<ShellWindow> self) {
        self->CheckSuspendTimer();
      }, CefRefPtr<ShellWindow>(this)),
      1000);
}

void ShellWindow::PrintActive(bool to_pdf) {
  auto browser = ActiveBrowser();
  if (!browser) return;
  if (!to_pdf) {
    browser->GetHost()->Print();
    Log("PRINT_DIALOG", "opened");
    return;
  }
  std::string path = g_opt.pdf_out;
  if (path.empty()) {
    std::string dir = g_profile_dir + "/downloads";
    std::error_code ec;
    std::filesystem::create_directories(dir, ec);
    std::string name = ActiveTab() ? ActiveTab()->title : "page";
    for (auto& c : name)
      if (c == '/' || c == '\\' || c == ':' || c == '\t' || c == '\n') c = '_';
    if (name.empty()) name = "page";
    while (name.size() > 80) name.pop_back();
    path = dir + "/" + name + ".pdf";
  }
  CefPdfPrintSettings settings;
  settings.landscape = false;
  settings.print_background = true;
  settings.scale = 1.0;
  settings.paper_width = 210.0 / 25.4;   // A4 بالإنش (وحدة CEF)
  settings.paper_height = 297.0 / 25.4;
  settings.margin_type = PDF_PRINT_MARGIN_CUSTOM;
  settings.margin_top = settings.margin_bottom = 10.0 / 25.4;
  settings.margin_left = settings.margin_right = 10.0 / 25.4;
  settings.generate_tagged_pdf = true;
  settings.generate_document_outline = true;
  browser->GetHost()->PrintToPDF(path, settings, new PdfCallback());
  Log("PDF_PRINT", path);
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
    if (tabs_[i].suspended)
      title = std::string(g_profile.Ar() ? "[معلّق] " : "[Suspended] ") + title;
    if (title.size() > 40) title = title.substr(0, 40);
    auto btn = MakeButton(title, kBtnTabBase + static_cast<int>(i),
                          std::max(32, width - 28),
                          active ? color::kWhite : color::kSurface,
                          active ? color::kWhite : color::kMuted);
    btn->SetHorizontalAlignment(g_profile.Ar()
                                    ? CEF_HORIZONTAL_ALIGNMENT_RIGHT
                                    : CEF_HORIZONTAL_ALIGNMENT_LEFT);
    btn->SetAccessibleName(
        tabs_[i].suspended
            ? (g_profile.Ar() ? "تبويب معلَّق لتوفير الذاكرة، فعّله للاستئناف"
                              : "Suspended tab, activate to resume")
            : tabs_[i].title);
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
    if (omnibox_) omnibox_->SetText(StripQuery(url));
    LoadIntoTab(*tab, url);
    return;
  }
  tab->url = url;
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
  model->AddItem(kMenuPrint, "Print\tCtrl+P");
  model->AddItem(kMenuSavePdf, "Save as PDF");
  model->AddItem(kMenuSuspendInactive, "Suspend inactive tabs");
  model->AddItem(kMenuReliability, "Reliability & memory");
  model->AddItem(kMenuImport, "Import from Brave/Chrome");
  model->AddItem(kMenuUpdate, "Update");
  model->AddItem(kMenuAccessibility, "Accessibility & media");
  model->AddSeparator();
  model->AddItem(kMenuExit, "Exit");
  button->ShowMenu(model, point, CEF_MENU_ANCHOR_TOPRIGHT);
}

void ShellWindow::ExecuteCommand(CefRefPtr<CefMenuModel>, int command_id,
                                 cef_event_flags_t) {
  switch (command_id) {
    case kMenuNewTab: OpenTab("onyx://newtab"); break;
    case kMenuPrivate: {
      auto* priv = new ShellWindow(true, {{"onyx://newtab", "", false, false}});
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
    case kMenuPrint: PrintActive(false); break;
    case kMenuSavePdf: PrintActive(true); break;
    case kMenuSuspendInactive: SuspendInactive(true); break;
    case kMenuReliability: NavigateActive("onyx://reliability"); break;
    case kMenuImport: NavigateActive("onyx://import"); break;
    case kMenuUpdate: NavigateActive("onyx://update"); break;
    case kMenuAccessibility: NavigateActive("onyx://accessibility"); break;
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
  auto* popup = new PermissionPopup(origin, bits, callback, DataDir());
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
    case kAccelPrint: PrintActive(false); return true;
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
    case 'P': return HandleAccelerator(kAccelPrint);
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

void ShellWindow::SaveSession(bool clean_exit) {
  if (private_window_) return;
  std::string content = "onyx-session-v1\tclean=" +
                        std::to_string(clean_exit ? 1 : 0) +
                        "\tactive=" + std::to_string(active_) + "\n";
  for (const auto& tab : tabs_) {
    if (tab.url.rfind("data:", 0) == 0 || tab.url.empty()) continue;
    // حزام أخير: query داخلية لا تدخل session.txt مهما مصدرها.
    std::string saved_url =
        tab.url.rfind("onyx://", 0) == 0 ? StripQuery(tab.url) : tab.url;
    content += EscField(saved_url) + "\t" + EscField(tab.title) + "\t" +
               (tab.pinned ? "1" : "0") + "\t" +
               (tab.suspended ? "1" : "0") + "\n";
  }
  WriteFile0600Atomic(SessionPath(), content);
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
    if (tab.browser_id == 0 && tab.view && !tab.suspended) {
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
                      " status=" + std::to_string(status) + " " +
                      SafeUrlForLog(url));
  // سجل بطابع زمني وعنوان (S45-04) حتى يعمل حذف بمدى وبحث.
  if (!private_window_ && i >= 0 && url.rfind("http", 0) == 0) {
    std::string title = tabs_[i].title;
    for (auto& c : title) if (c == '\t' || c == '\n') c = ' ';
    std::string clean_url = url;
    for (auto& c : clean_url) if (c == '\t' || c == '\n') c = ' ';
    if (history_.empty() || history_.back() != clean_url) {
      // LINK-05: قصّ المنتهي عند كل تسجيل أيضًا؛ إن قصّ
      // شيئًا أُعيد كتابة الملف كاملًا بدل إلحاق أعمى.
      long long now = static_cast<long long>(std::time(nullptr));
      size_t pruned = PruneHistoryViaLink(
          &history_lines_, now, g_profile.history_retention_days);
      std::string line =
          std::to_string(now) + "\t" + clean_url + "\t" + title;
      history_lines_.push_back(line);
      RefreshHistoryFromLines();
      if (pruned > 0) {
        SaveHistory();
        Log("HISTORY_RETENTION_PRUNED",
            "record count=" + std::to_string(pruned) + " pref_days=" +
                std::to_string(g_profile.history_retention_days));
      } else {
        AppendFile0600(g_profile_dir + "/history.txt", line + "\n");
      }
      Log("HISTORY_RECORDED", SafeUrlForLog(clean_url));
    }
  }
  RefreshChrome();
  if (i == static_cast<int>(active_)) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce([](CefRefPtr<ShellWindow> self) {
          self->ApplyStateForScreenshot();
        }, CefRefPtr<ShellWindow>(this)),
        600);
    if (!g_opt.pdf_out.empty()) {
      static bool pdf_done = false;
      if (!pdf_done) {
        pdf_done = true;
        CefPostDelayedTask(
            TID_UI,
            base::BindOnce([](CefRefPtr<ShellWindow> self) {
              self->PrintActive(true);
            }, CefRefPtr<ShellWindow>(this)),
            800);
      }
    }
  }
}
void ShellWindow::AddressChanged(int browser_id, const std::string& url) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return;
  if (url.rfind("data:", 0) != 0) {
    if (url.rfind("http", 0) == 0 &&
        onyx::HostOf(url) != onyx::HostOf(tabs_[i].url))
      onyx_reset_site_count(onyx::HostOf(url).c_str());
    tabs_[i].url =
        url.rfind("onyx://", 0) == 0 ? StripQuery(url) : url;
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

bool ShellWindow::HandleInternalUrl(int browser_id,
                                    const std::string& url,
                                    const std::string& post_body,
                                    int post_state) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return true;
  auto params = onyx::QueryParams(url);
  std::string base = url.substr(0, url.find('?'));
  std::string page = base.rfind("onyx://", 0) == 0 ? base.substr(7) : "";
  if (post_state != 0) {
    // C6-FIX-HOST (REVSEC-04): إعادة فحص الأصل عند
    // التنفيذ؛ تبويب تنقّل بعيدًا عن الداخلية بين طلب
    // POST ومهمة UI لا يُنفذ فعله ولا يُختطف بتحميل.
    if (!InternalNavigationAllowed(browser_id)) {
      Log("INTERNAL_POST_BLOCKED_ORIGIN", base);
      return true;
    }
    // C6-INT-HOST: الجسم وحده مصدر الفعل؛ query الرابط
    // تُهمل تمامًا فلا تخلط سرًا ولا تتجاوز الجسم.
    if (post_state == 1 && (IsStage45Page(page) || IsStage6Page(page))) {
      if (page == "downloads" || page == "clear-data" ||
          page == "permissions") {
        // صفحات بلا أسرار: آثار المضيف الجانبية كما في
        // مسار GET حرفيًا (تنزيل/مسح/مزامنة أذونات).
        auto bparams =
            onyx::QueryParams("onyx://" + page + "?" + post_body);
        if (page == "downloads") DownloadControl(bparams);
        InternalActionBody(page, post_body, DataDir(),
                          private_window_);
        if (page == "clear-data") {
          ClearHostData(bparams, RequestContext());
          if (!private_window_ && bparams.count("history") &&
              bparams["range"] == "all")
            ClearHistoryMemory();
        }
        if (page == "permissions")
          SyncPermissionContentSettings(RequestContext(), DataDir());
        for (auto& kv : bparams) WipeString(&kv.second);
      } else {
        // كلمات مرور/محفظة وغيرها: لا تحليل جسم في
        // المضيف أصلًا، تمرير مباشر لقناة Rust.
        InternalActionBody(page, post_body, DataDir(),
                          private_window_);
      }
      // LINK-05: استيراد/فعل تاريخ عبر الجسم قد كتب
      // history.txt في Rust؛ القصّ هنا قبل أي عرض.
      if (page == "import" || page == "history")
        PruneHistoryRetention("post-action");
    } else if (post_state == 1) {
      // POST لصفحة بلا قناة جسم (إعدادات/جديدة): رفض
      // مغلق معلن، لا تنفيذ query ولا ابتلاع صامت.
      Log("INTERNAL_POST_REJECTED_PAGE", base);
    }
    LoadIntoTab(tabs_[i], base);
    ActivateTab(static_cast<size_t>(i));
    RefreshChrome();
    return true;
  }
  if (IsInternalPage(page) && params.count("action")) {
    std::string query = url.find('?') == std::string::npos
                            ? ""
                            : url.substr(url.find('?') + 1);
    if (page == "reliability" && params["action"] == "suspend-inactive") {
      SuspendInactive(true);
      LoadIntoTab(tabs_[i], base);
      return true;
    }
    if (page == "reliability" && params["action"] == "print-pdf") {
      PrintActive(true);
      return true;
    }
    if (page == "downloads") DownloadControl(params);
    Stage45Action(page, private_window_ ? query + "&private=1" : query,
                  DataDir());
    // LINK-05: استيراد/حذف مدى تاريخ كتب الملف في Rust.
    if (page == "import" || page == "history")
      PruneHistoryRetention("action");
    if (page == "clear-data") {
      ClearHostData(params, RequestContext());
      if (!private_window_ && params.count("history") &&
          params["range"] == "all")
        ClearHistoryMemory();
    }
    if (page == "permissions")
      SyncPermissionContentSettings(RequestContext(), DataDir());
    LoadIntoTab(tabs_[i], base);
    ActivateTab(static_cast<size_t>(i));
    RefreshChrome();
    return true;
  }
  if (private_window_ &&
      (params.count("set") || params.count("add-shortcut") ||
       params.count("remove-shortcut") ||
       (params.count("action") &&
        (params["action"] == "bg-next" || params["action"] == "toggle-stats" ||
         params["action"] == "clear-history")))) {
    Log("PRIVATE_SETTING_BLOCKED", base);
    LoadIntoTab(tabs_[i], base);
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
    ClearHistoryMemory();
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
  // بلا فعل: query عرض (q/show) تمر كاملة (S45-04).
  LoadIntoTab(tabs_[i], changed ? base : url);
  ActivateTab(static_cast<size_t>(i));
  RefreshChrome();
  return true;
}

bool ShellWindow::DownloadControl(
    const std::map<std::string, std::string>& params) {
  auto act_it = params.find("action");
  if (act_it == params.end()) return false;
  const std::string& action = act_it->second;
  if (action != "pause" && action != "resume" && action != "cancel" &&
      action != "confirm-dangerous")
    return false;
  uint32_t id = 0;
  if (auto it = params.find("id"); it != params.end())
    id = static_cast<uint32_t>(std::strtoul(it->second.c_str(), nullptr, 10));
  // بلا id: صف idx في downloads.txt يعطي معرّفه.
  std::string record_url, record_name;
  {
    std::ifstream in(DataDir() + "/downloads.txt");
    std::string line;
    std::vector<std::vector<std::string>> rows;
    while (std::getline(in, line)) {
      if (line.empty()) continue;
      std::vector<std::string> f;
      size_t start = 0;
      while (true) {
        size_t tab = line.find('\t', start);
        if (tab == std::string::npos) { f.push_back(line.substr(start)); break; }
        f.push_back(line.substr(start, tab - start));
        start = tab + 1;
      }
      rows.push_back(f);
    }
    size_t idx = static_cast<size_t>(-1);
    if (auto it = params.find("idx"); it != params.end())
      idx = static_cast<size_t>(std::strtoul(it->second.c_str(), nullptr, 10));
    const std::vector<std::string>* row = nullptr;
    if (id != 0) {
      for (auto& r : rows)
        if (r.size() >= 7 && r[0] == std::to_string(id)) row = &r;
    } else if (idx < rows.size()) {
      row = &rows[idx];
      if (row->size() >= 7)
        id = static_cast<uint32_t>(std::strtoul((*row)[0].c_str(), nullptr, 10));
    }
    if (row && row->size() >= 7) {
      record_url = (*row)[2];
      record_name = (*row)[3];
    }
  }
  if (action == "confirm-dangerous") {
    auto it = g_pending_downloads.find(id);
    if (it == g_pending_downloads.end()) {
      Log("DOWNLOAD_CONFIRM_NO_PENDING", std::to_string(id));
      return true;
    }
    PendingDownload pending = it->second;
    g_pending_downloads.erase(it);
    UpsertDownloadRecord(DataDir(), id, record_url, record_name, 0, -1,
                         "in_progress");
    Log("DOWNLOAD_DANGEROUS_CONFIRMED", record_name);
    pending.callback->Continue(pending.path, false);
    return true;
  }
  auto cb_it = g_download_callbacks.find(id);
  if (cb_it != g_download_callbacks.end()) {
    if (action == "pause") cb_it->second->Pause();
    else if (action == "resume") cb_it->second->Resume();
    else cb_it->second->Cancel();
    Log("DOWNLOAD_CONTROL", action + " id=" + std::to_string(id));
    return true;
  }
  // لا callback حي: إلغاء معلّق خطر، أو استئناف بإعادة تنزيل.
  if (action == "cancel") {
    auto pit = g_pending_downloads.find(id);
    if (pit != g_pending_downloads.end()) {
      g_pending_downloads.erase(pit);
      UpsertDownloadRecord(DataDir(), id, record_url, record_name, 0, -1,
                           "canceled");
      Log("DOWNLOAD_PENDING_CANCELED", std::to_string(id));
      return true;
    }
  }
  if (action == "resume" && !record_url.empty() && ActiveBrowser()) {
    Log("DOWNLOAD_RESUME_RESTART", SafeUrlForLog(record_url));
    ActiveBrowser()->GetHost()->StartDownload(record_url);
    return true;
  }
  Log("DOWNLOAD_CONTROL_NO_LIVE", action + " id=" + std::to_string(id));
  return true;
}

void ShellWindow::HandleShieldsAction(int action) {
  if (private_window_) {
    Log("PRIVATE_SHIELDS_CHANGE_BLOCKED", std::to_string(action));
    return;
  }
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
    case 5:  // تجميل ثلاثي: Allow <-> مشتق من مستوى الإعلانات
      site.cosmetic = site.cosmetic == 0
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
      shell_->DataDir().c_str(), origin.c_str(),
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

bool ShellClient::OnRequestMediaAccessPermission(
    CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
    const CefString& requesting_origin, uint32_t requested_permissions,
    CefRefPtr<CefMediaAccessCallback> callback) {
  uint32_t bits = 0;
  if (requested_permissions & CEF_MEDIA_PERMISSION_DEVICE_VIDEO_CAPTURE)
    bits |= (1u << 2);   // camera
  if (requested_permissions & CEF_MEDIA_PERMISSION_DEVICE_AUDIO_CAPTURE)
    bits |= (1u << 12);  // microphone
  int decision = onyx_permission_decide(shell_->DataDir().c_str(),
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

bool ShellClient::OnBeforeDownload(
    CefRefPtr<CefBrowser>, CefRefPtr<CefDownloadItem> item,
    const CefString& suggested_name,
    CefRefPtr<CefBeforeDownloadCallback> callback) {
  std::string dir = shell_->DataDir() + "/downloads";
  std::error_code ec;
  std::filesystem::create_directories(dir, ec);
  char name_buf[1024];
  int nn = onyx_safe_download_name(suggested_name.ToString().c_str(),
                                   item->GetURL().ToString().c_str(),
                                   dir.c_str(), name_buf, sizeof(name_buf));
  std::string name = nn > 0 ? std::string(name_buf, nn) : "download";
  std::string path = dir + "/" + name;
  uint32_t id = item->GetId();
  if (onyx_is_dangerous_file(name.c_str())) {
    // تحذير قبل الحفظ (S45-03): لا حفظ حتى تأكيد صريح
    // من صفحة التنزيلات؛ السجل الحي يظهره معلّقًا.
    g_pending_downloads[id] = {callback, path, shell_->DataDir()};
    UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(),
                         name, 0, item->GetTotalBytes(), "interrupted");
    Log("DOWNLOAD_DANGEROUS_HELD", name + " id=" + std::to_string(id));
    return true;
  }
  UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(), name,
                       0, item->GetTotalBytes(), "in_progress");
  Log("DOWNLOAD_START",
      SafeUrlForLog(item->GetURL().ToString()) + " -> " + path +
          (shell_->IsPrivate() ? " private" : ""));
  callback->Continue(path, false);
  return true;
}

void ShellClient::OnDownloadUpdated(
    CefRefPtr<CefBrowser>, CefRefPtr<CefDownloadItem> item,
    CefRefPtr<CefDownloadItemCallback> callback) {
  uint32_t id = item->GetId();
  if (callback) g_download_callbacks[id] = callback;
  std::string full = item->GetFullPath().ToString();
  size_t slash = full.find_last_of("/\\");
  std::string base = slash == std::string::npos ? full : full.substr(slash + 1);
  if (base.empty()) base = item->GetSuggestedFileName().ToString();
  // TEAM7-INTEGRATION: إعلان إتمام CEF لا يمر إلا عبر
  // بوابة LinkRuntime؛ صورة مدعومة تُجرَّد IPTC محليًا
  // في Rust قبل الإعلان (5 تجريد فعلي، 6 محاولة بلا
  // إزالة/فشل معلن يتمم كما الأصل بلا ادعاء)، و2/3
  // تعني لا إعلان إتمام بعد.
  std::string state;
  if (item->IsComplete()) {
    int gate = onyx_link_download_complete(
        shell_->DataDir().c_str(), static_cast<long long>(id),
        item->GetURL().ToString().c_str(), base.c_str(), full.c_str());
    if (gate == 0 || gate == 5 || gate == 6) {
      state = "complete";
      if (gate == 5) Log("IPTC_STRIPPED", base);
      if (gate == 6) Log("IPTC_STRIP_NOOP_OR_FAILED", base);
    } else {
      state = "in_progress";
      Log("DOWNLOAD_COMPLETION_BLOCKED",
          std::to_string(id) + " gate=" + std::to_string(gate));
    }
  } else if (item->IsCanceled()) {
    state = "canceled";
  } else if (item->IsPaused() || item->IsInterrupted()) {
    state = "interrupted";
  } else {
    state = "in_progress";
  }
  // تحديث سجل حي مخنوق: كل 64KB أو تغير حالة.
  static std::map<uint32_t, std::pair<int64_t, std::string>> last_written;
  auto& last = last_written[id];
  bool final_state = state == "complete" || state == "canceled";
  if (final_state || last.second != state ||
      item->GetReceivedBytes() - last.first >= 65536) {
    UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(),
                         base, item->GetReceivedBytes(),
                         item->GetTotalBytes(), state);
    last = {item->GetReceivedBytes(), state};
  }
  Log("DOWNLOAD_PROGRESS",
      std::to_string(id) + " " + std::to_string(item->GetReceivedBytes()) +
          "/" + std::to_string(item->GetTotalBytes()) + " " + state);
  if (final_state) {
    Log("DOWNLOAD_DONE", state + " " + full + " bytes=" +
                             std::to_string(item->GetReceivedBytes()));
    g_download_callbacks.erase(id);
    last_written.erase(id);
  }
}

CefRefPtr<CefCookieAccessFilter> ShellClient::GetCookieAccessFilter(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
    CefRefPtr<CefRequest> request) {
  std::string url = request->GetURL().ToString();
  if (url.rfind("http", 0) != 0) return nullptr;
  std::string fp = browser && browser->GetMainFrame()
                       ? browser->GetMainFrame()->GetURL().ToString()
                       : (frame ? frame->GetURL().ToString() : url);
  if (fp.empty() || fp.rfind("data:", 0) == 0) fp = url;
  // TEAM9: كوكيز طلبات الخاصة بإعدادات بروفايلها لا العادية.
  onyx::SiteShields site = shell_->SiteShieldsFor(onyx::HostOf(fp));
  if (site.enabled &&
      onyx_strip_cookie(url.c_str(), fp.c_str(), site.cookies) == 1)
    return new ShieldsCookieFilter();
  return nullptr;
}

CefResourceRequestHandler::ReturnValue ShellClient::OnBeforeResourceLoad(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
    CefRefPtr<CefRequest> request, CefRefPtr<CefCallback>) {
  std::string url = request->GetURL().ToString();
  if (url.rfind("onyx://", 0) == 0) {
    // C6-INT-HOST: POST إطار رئيسي لصفحة داخلية اجتاز
    // بوابة OnBeforeBrowse (S23-01)؛ هنا وحده يظهر جسمه
    // (GetPostData). يُقرأ ويُلغى التحميل ويُنفذ الفعل
    // على خيط UI؛ أي طلب داخلي آخر (subresource/XHR/
    // إطار فرعي من ويب) يبقى محظورًا كما كان.
    // C6-FIX-HOST (REVSEC-04): لا اعتماد على بوابة
    // OnBeforeBrowse وحدها؛ أصل التبويب يُعاد فحصه هنا
    // قبل قراءة الجسم، ومرة ثالثة عند تنفيذ مهمة UI في
    // HandleInternalUrl (سباق تنقّل بين الطلب والتنفيذ).
    if (request->GetMethod().ToString() == "POST" &&
        request->GetResourceType() == RT_MAIN_FRAME && frame &&
        frame->IsMain() && browser) {
      if (!shell_->InternalNavigationAllowed(browser->GetIdentifier())) {
        Log("INTERNAL_POST_BLOCKED_ORIGIN", SafeUrlForLog(url));
        return RV_CANCEL;
      }
      std::string body;
      bool ok = ReadInternalPostBody(request, &body);
      CefPostTask(TID_UI, base::BindOnce(
                              [](CefRefPtr<ShellWindow> shell, int id,
                                 std::string u, std::string b,
                                 int state) {
                                shell->HandleInternalUrl(id, u, b, state);
                                WipeString(&b);
                              },
                              CefRefPtr<ShellWindow>(shell_),
                              browser->GetIdentifier(), url, body,
                              ok ? 1 : 2));
      WipeString(&body);
      return RV_CANCEL;
    }
    Log("INTERNAL_SUBRESOURCE_BLOCKED", SafeUrlForLog(url));
    return RV_CANCEL;  // S23-01: لا subresource داخلي من الويب
  }
  if (url.rfind("http", 0) != 0) return RV_CONTINUE;
  std::string fp = browser->GetMainFrame()
                       ? browser->GetMainFrame()->GetURL().ToString()
                       : frame->GetURL().ToString();
  if (fp.empty() || fp.rfind("data:", 0) == 0) fp = url;
  std::string host = onyx::HostOf(fp);
  // TEAM9: بروفايل طلبات النافذة نفسها (خاصة لا ترث
  // إعدادات العادية) كما stage7.
  onyx::SiteShields site = shell_->SiteShieldsFor(host);
  std::string type = "other";
  switch (request->GetResourceType()) {
    case RT_SCRIPT: type = "script"; break;
    case RT_IMAGE: type = "image"; break;
    case RT_STYLESHEET: type = "stylesheet"; break;
    case RT_XHR: type = "xmlhttprequest"; break;
    case RT_SUB_FRAME: type = "subdocument"; break;
    case RT_MAIN_FRAME: type = "document"; break;
    case RT_FONT_RESOURCE: type = "font"; break;
    case RT_MEDIA: type = "media"; break;
    // TEAM12: $ping/$object كانتا تسقطان other فلا
    // تطابق قواعدهما؛ worker سكربت، favicon صورة.
    case RT_PING: type = "ping"; break;
    case RT_OBJECT: type = "object"; break;
    case RT_WORKER:
    case RT_SHARED_WORKER:
    case RT_SERVICE_WORKER: type = "script"; break;
    case RT_FAVICON: type = "image"; break;
    default: break;
  }
  bool third = onyx::ThirdParty(url, fp);
  bool is_main = request->GetResourceType() == RT_MAIN_FRAME;
  // حظر سكربتات الموقع كما stage7 (كان غائبًا في stage6).
  if (site.enabled && site.scripts_blocked &&
      request->GetResourceType() == RT_SCRIPT) {
    Log("BLOCKED_SCRIPT", SafeUrlForLog(url) + " fp=" + host);
    return RV_CANCEL;
  }
  // TEAM10: قرار كامل من Rust — redirect يُخدم محليًا
  // (GetResourceHandler) وremoveparam يعيد كتابة الرابط
  // الحي، بدل إلغاء/عدم تغيير. الإطار الرئيسي تطبق
  // عليه إعادة الكتابة وحدها؛ تنقّل المستخدم لا يُحجب
  // ولا يُستبدل بمورد بديل.
  if (site.enabled) {
    std::string method = request->GetMethod().ToString();
    std::string custom = CustomFiltersTextFor(shell_->DataDir());
    std::vector<char> out(std::max<size_t>(url.size() + 1, 8192));
    char mime[128] = {0};
    char resource_name[256] = {0};
    int out_len = 0;
    int decision = onyx_shields_decide_full(
        url.c_str(), fp.c_str(), type.c_str(), site.ads, custom.c_str(),
        method.c_str(), 1, out.data(), static_cast<int>(out.size()),
        &out_len, mime, static_cast<int>(sizeof(mime)), resource_name,
        static_cast<int>(sizeof(resource_name)));
    auto note_blocked = [&]() {
      CefPostTask(TID_UI, base::BindOnce(
                              [](CefRefPtr<ShellWindow> shell, bool t,
                                 std::string h, std::string u) {
                                shell->NoteBlocked(t, h, u);
                              },
                              CefRefPtr<ShellWindow>(shell_), third, host,
                              url));
    };
    if (!is_main && (decision == 1 || decision == 4 || decision == -2)) {
      if (decision == 4)
        Log("REDIRECT_RESOURCE_UNKNOWN",
            std::string(resource_name) + " " + SafeUrlForLog(url));
      else
        Log("BLOCKED", SafeUrlForLog(url) + " fp=" + host + " type=" + type);
      note_blocked();
      return RV_CANCEL;
    }
    if (!is_main && decision == 2 && request->GetIdentifier() == 0) {
      // معرّف صفر لا يصلح مفتاح تتبع بين النداءين:
      // إلغاء صريح مسجّل بدل خدمة مورد لطلب آخر.
      Log("REDIRECT_NO_REQUEST_ID", SafeUrlForLog(url));
      note_blocked();
      return RV_CANCEL;
    }
    if (!is_main && decision == 2 && out_len >= 0) {
      StorePendingRedirect(
          request->GetIdentifier(),
          PendingRedirect{mime, std::string(out.data(),
                                            static_cast<size_t>(out_len))});
      Log("REDIRECT_RESOURCE",
          std::string(resource_name) + " " + SafeUrlForLog(url) +
              " fp=" + host + " type=" + type);
      note_blocked();
      return RV_CONTINUE;
    }
    if (decision == 3 && out_len > 0) {
      std::string rewritten(out.data(), static_cast<size_t>(out_len));
      Log("REMOVEPARAM",
          SafeUrlForLog(url) + " -> " + SafeUrlForLog(rewritten));
      request->SetURL(rewritten);
      url = rewritten;
    } else if (decision < 0) {
      Log("SHIELDS_DECISION_FAILED",
          "code=" + std::to_string(decision) + " " + SafeUrlForLog(url));
    }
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
  // C6-FIX-HOST (REVSEC-07): قرار GPC من جسر privacy
  // عبر FFI لا المفتاح الخام؛ -1 = لا سياسة مفروضة عند
  // المضيف بعد (مفتاح المستخدم يحسم، وإطفاؤه يعمل)،
  // وعند وصول مصدر سياسة يمرر 0/1 فيحسم فوقه. أي
  // Sec-GPC قائمة تُحذف قبل الإدراج فلا تخرج ترويستان
  // متناقضتان. S23-06: GPC مع Shields المفعلة فقط.
  if (site.enabled &&
      onyx_gpc_effective(shell_->RequestGpc() ? 1 : 0, -1) == 1) {
    for (auto it = headers.begin(); it != headers.end();) {
      std::string name = it->first.ToString();
      for (auto& c : name)
        if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
      if (name == "sec-gpc")
        it = headers.erase(it);
      else
        ++it;
    }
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
    Log("HTTPS_FALLBACK",
        SafeUrlForLog(failed_url.ToString()) + " -> " + SafeUrlForLog(back));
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
    // C6-INT-HOST: جسم POST لا يظهر في OnBeforeBrowse
    // أصلًا (GetPostData فارغ وContent-Type غائبة، مثبت
    // باختبار Xvfb)؛ يظهر في OnBeforeResourceLoad
    // لطلب الإطار الرئيسي. لذا POST الداخلي المسموح
    // أعلاه يمر إليه ليقرأ الجسم ويلغي التحميل، ولا
    // يسافر query ولا يُسجَّل. طريقة غير GET/POST رفض
    // مغلق بدل معاملتها تنقّلًا عاديًا ينفذ query.
    std::string method = request->GetMethod().ToString();
    if (method == "POST") return false;
    if (method != "GET") {
      Log("INTERNAL_METHOD_REJECTED", method);
      return shell_->HandleInternalUrl(browser->GetIdentifier(), url,
                                       "", 2);
    }
    return shell_->HandleInternalUrl(browser->GetIdentifier(), url);
  }
  if (frame->IsMain() && url.rfind("http://", 0) == 0) {
    std::string host = onyx::HostOf(url);
    onyx::SiteShields site = shell_->SiteShieldsFor(host);
    char buf[4096];
    int n = site.enabled
                ? onyx_https_upgrade(url.c_str(), site.https, buf, sizeof(buf))
                : -1;
    if (n > 0) {
      std::string upgraded(buf, n);
      Log("HTTPS_UPGRADE", SafeUrlForLog(url) + " -> " + SafeUrlForLog(upgraded));
      shell_->NoteHttpsUpgradePending(browser->GetIdentifier(), url,
                                      site.https);
      frame->LoadURL(upgraded);
      return true;
    }
  }
  return false;
}

bool ShellClient::OnBeforePopup(
    CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, int,
    const CefString& target_url, const CefString&, WindowOpenDisposition,
    bool, const CefPopupFeatures&, CefWindowInfo&, CefRefPtr<CefClient>&,
    CefBrowserSettings&, CefRefPtr<CefDictionaryValue>& extra_info, bool*) {
  // TEAM8-TF04: منبثقة خاصة ترث مجلد بروفايل نافذتها
  // (تعريف خارج الصنف: ShellWindow مكتمل هنا).
  if (shell_->IsPrivate()) extra_info = shell_->PrivateExtraInfo();
  std::string url = target_url.ToString();
  if (url.rfind("onyx://", 0) == 0) {
    Log("INTERNAL_POPUP_BLOCKED", SafeUrlForLog(url));
    return true;  // S23-01
  }
  return false;
}
void ShellClient::OnAfterCreated(CefRefPtr<CefBrowser> browser) {
  if (shell_->IsPrivate()) {
    auto msg = CefProcessMessage::Create("onyx-private-browser");
    msg->GetArgumentList()->SetInt(0, browser->GetIdentifier());
    // TEAM8-TF04: مجلد بروفايل الخاصة نفسه يصل العارض
    // حتى يحكم حقنها بروفايلها لا بروفايل العادية.
    msg->GetArgumentList()->SetString(1, shell_->DataDir());
    browser->GetMainFrame()->SendProcessMessage(PID_RENDERER, msg);
  }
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
              vk == 'F' || vk == 'D' || vk == 'P' || vk == 9 || vk == '0' || vk == 187 ||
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
  bool OnProcessMessageReceived(CefRefPtr<CefBrowser>,
                                CefRefPtr<CefFrame>,
                                CefProcessId,
                                CefRefPtr<CefProcessMessage> message) override {
    if (message->GetName() == "onyx-private-browser") {
      auto args = message->GetArgumentList();
      private_browsers_.insert(args->GetInt(0));
      // TEAM8-TF04: بروفايل الخاصة لكل متصفح على حدة؛
      // نوافذ خاصة متعددة لا تتشارك مجلدًا واحدًا.
      if (args->GetSize() > 1)
        private_dirs_[args->GetInt(0)] = args->GetString(1).ToString();
      return true;
    }
    return false;
  }
  void OnBrowserCreated(CefRefPtr<CefBrowser> browser,
                        CefRefPtr<CefDictionaryValue> extra_info) override {
    // TEAM8-TF04: تسجيل بروفايل الخاصة قبل أي سياق.
    if (browser && extra_info && extra_info->HasKey("onyx_private_dir")) {
      private_browsers_.insert(browser->GetIdentifier());
      private_dirs_[browser->GetIdentifier()] =
          extra_info->GetString("onyx_private_dir").ToString();
      Log("PRIVATE_BROWSER_REGISTERED",
          "id=" + std::to_string(browser->GetIdentifier()) + " source=extra-info");
    }
  }
  void OnBrowserDestroyed(CefRefPtr<CefBrowser> browser) override {
    // TEAM8-TF04: لا بقاء لمجلد خاصة بعد موت متصفحها
    // في العارض (معرّف معاد استعماله لا يرث بروفايلًا).
    if (browser) {
      private_browsers_.erase(browser->GetIdentifier());
      private_dirs_.erase(browser->GetIdentifier());
    }
  }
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
    // خاصة: لا إضافات (افتراض Brave). العلم يصل برسالة
    // عملية من المتصفح؛ لا استدعاء واجهات متصفح من العارض.
    bool is_private_ctx =
        frame->GetBrowser() &&
        private_browsers_.count(frame->GetBrowser()->GetIdentifier()) > 0;
    // البروفايل يُقرأ من القرص هنا حتى تسري تبديلات اللوحة
    // على الصفحات الجديدة بلا إعادة تشغيل.
    // TEAM8-TF04: خاصة تقرأ بروفايلها هي (استثناءات
    // وفلاتر وGPC الخاصة)، لا ONYX_PROFILE_DIR العادية.
    // مجلد خاص مجهول (رسالة لم تصل) = رفض مغلق معلن،
    // لا رجوع صامت لبروفايل العادية.
    std::string dir;
    if (is_private_ctx) {
      auto it = private_dirs_.find(frame->GetBrowser()->GetIdentifier());
      if (it == private_dirs_.end() || it->second.empty()) {
        Log("INJECTION_PRIVATE_PROFILE_UNKNOWN", onyx::HostOf(url));
        return;
      }
      dir = it->second;
    } else {
      dir = "/tmp/onyx-rust-profile";
      if (const char* env = std::getenv("ONYX_PROFILE_DIR"); env && *env)
        dir = env;
      else if (auto cmd = CefCommandLine::GetGlobalCommandLine();
               cmd && cmd->HasSwitch("onyx-profile-dir"))
        dir = cmd->GetSwitchValue("onyx-profile-dir").ToString();
    }
    onyx::Profile profile = onyx::LoadProfile(dir);
    std::string host = onyx::HostOf(url);
    onyx::SiteShields site = profile.ForHost(host);
    if (!site.enabled) {
      static thread_local std::vector<char> ext_buf2(1 << 20);
      int en = is_private_ctx ? 0 : onyx_extension_scripts_frame(
                                      dir.c_str(), url.c_str(),
                                      frame->IsMain() ? 1 : 0, ext_buf2.data(),
                                      static_cast<int>(ext_buf2.size()));
      if (en > 0)
        frame->ExecuteJavaScript(std::string(ext_buf2.data(), en), url, 0);
      return;
    }
    std::ifstream fin(dir + "/filters.txt");
    std::string custom = fin ? std::string((std::istreambuf_iterator<char>(fin)),
                                           std::istreambuf_iterator<char>())
                             : "";
    // TEAM7-INTEGRATION: الحقن عبر LinkRuntime بإعدادات
    // موقع محسومة ثلاثية التجميل بصيغة تسلسل Rust،
    // وفلاتر المستخدم تُزامن قبل الحقن فلا تضيع،
    // وglobals تجميل الكريت تسبق حقن Shields. موقع
    // Shields مطفأة تخطيناه أعلاه كليًا كما كان (لا
    // حقن إطلاقًا)، وحارس التكامل الثاني يرجع فارغًا.
    // TEAM8-TF05: خرج ديناميكي بدل بفر 64KiB الذي كان
    // يلغي الحقن كله صامتًا مع فلاتر مستخدم كبيرة؛
    // الفشل (فوق سقف 64MiB/تخصيص) معلن بسجل صريح.
    static thread_local char meta_buf[256];
    std::string site_fields = onyx::SerializeSiteShields(site);
    long long js_len = 0;
    int status = 0;
    char* raw = onyx_link_navigation_alloc(
        host.c_str(), url.c_str(), site_fields.c_str(),
        profile.shields_default ? 1 : 0, profile.gpc ? 1 : 0, -1,
        custom.c_str(), &js_len, meta_buf, sizeof(meta_buf), &status);
    if (!raw || js_len < 0) {
      Log("INJECTION_FFI_FAILED",
          host + " code=" + std::to_string(status));
      onyx_link_free(raw, js_len > 0 ? js_len : 0);
    } else {
      if (js_len > 0)
        frame->ExecuteJavaScript(
            std::string(raw, static_cast<size_t>(js_len)), url, 0);
      onyx_link_free(raw, js_len);
      Log("LINK_NAVIGATION",
          host + " meta=" + std::string(meta_buf) +
              (is_private_ctx ? " private=1" : ""));
    }
    // إضافات unpacked مفعلة: content scripts مطابقة فقط
    // (لا background/chrome.* على CEF Alloy — عائق موثق).
    static thread_local std::vector<char> ext_buf(1 << 20);
    int en = is_private_ctx ? 0 : onyx_extension_scripts_frame(
                                    dir.c_str(), url.c_str(),
                                    frame->IsMain() ? 1 : 0, ext_buf.data(),
                                    static_cast<int>(ext_buf.size()));
    if (en > 0)
      frame->ExecuteJavaScript(std::string(ext_buf.data(), en), url, 0);
  }

 private:
  std::set<int> private_browsers_;
  std::map<int, std::string> private_dirs_;
  IMPLEMENT_REFCOUNTING(Stage1RenderHandler);
};

class Stage1App : public CefApp, public CefBrowserProcessHandler {
 public:
  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override {
    return this;
  }
  CefRefPtr<CefRenderProcessHandler> GetRenderProcessHandler() override {
    // نسخة واحدة لكل عملية عارض: حالة تسجيل الخاصة
    // (TF-04) تعيش في المعالج، ونسخة جديدة عند كل
    // نداء تفقدها بين OnBrowserCreated وOnContextCreated
    // فتقرأ الخاصة بروفايل العادية صامتًا (مثبت Xvfb).
    static CefRefPtr<Stage1RenderHandler> handler = new Stage1RenderHandler();
    return handler;
  }
  void OnBeforeCommandLineProcessing(
      const CefString&, CefRefPtr<CefCommandLine> command_line) override {
    // بيئة فحص بلا GPU حقيقي: رسم برمجي كما في تجربة المحرك.
    command_line->AppendSwitchWithValue("use-angle", "swiftshader");
    command_line->AppendSwitch("disable-dev-shm-usage");
    command_line->AppendSwitch("no-first-run");
    command_line->AppendSwitch("disable-extensions");
    command_line->AppendSwitch("force-dark-mode");
    // HTTPS عندنا بقرار Shields (ترقية/رجوع)؛ وضع Chromium
    // HTTPS-First الافتراضي في بروفايل جديد يكسر http المحلي
    // ويتجاوز قرارنا، فيُعطَّل.
    command_line->AppendSwitchWithValue(
        "disable-features",
        "HttpsFirstMode,HttpsFirstModeV2,HttpsFirstBalancedMode,"
        "AutomaticHttps");
    command_line->AppendSwitchWithValue("onyx-profile-dir", g_profile_dir);
  }
  void OnContextInitialized() override {
    // إقلاع خاصة وحده لا يلمس بروفايل العادية (C6-PRIV).
    if (!g_opt.private_window) {
    // قرارات أذوناتنا تغلب حالة Chromium المحفوظة، وتنزيلات
    // جارية من تشغيل سابق تصبح منقطعة قابلة للاستئناف.
    SyncPermissionContentSettings(CefRequestContext::GetGlobalContext(),
                                  g_profile_dir);
    {
      std::string path = g_profile_dir + "/downloads.txt";
      std::ifstream in(path);
      std::vector<std::string> lines;
      std::string line;
      bool changed = false;
      while (std::getline(in, line)) {
        if (line.size() >= 11 &&
            line.compare(line.size() - 11, 11, "in_progress") == 0) {
          line = line.substr(0, line.size() - 11) + "interrupted";
          changed = true;
        }
        if (!line.empty()) lines.push_back(line);
      }
      if (changed) {
        std::ofstream out(path, std::ios::trunc);
        for (auto& l : lines) out << l << "\n";
        Log("DOWNLOADS_MARKED_INTERRUPTED", "");
      }
    }
    }
    std::vector<InitialTab> urls;
    // افتراضي Brave: استعادة آخر جلسة. رابط/قالب صريح أو
    // --no-restore أو نافذة خاصة يلغي الاستعادة.
    bool explicit_start = !g_opt.url.empty() || !g_opt.url_template.empty();
    if (!g_opt.private_window && !g_opt.no_restore && !explicit_start) {
      std::ifstream in(SessionPath());
      std::string line;
      bool clean = true;
      bool header = false;
      std::vector<InitialTab> restored;
      while (std::getline(in, line)) {
        if (line.rfind("onyx-session-v1", 0) == 0) {
          header = true;
          clean = line.find("clean=1") != std::string::npos;
          continue;
        }
        if (line.empty()) continue;
        // url \t title \t pinned \t suspended (هروب \t/\n مبسط)
        std::vector<std::string> f;
        size_t start = 0;
        while (true) {
          size_t tab = line.find('\t', start);
          f.push_back(line.substr(start, tab == std::string::npos
                                             ? std::string::npos
                                             : tab - start));
          if (tab == std::string::npos) break;
          start = tab + 1;
        }
        if (f.empty() || f[0].rfind("data:", 0) == 0) continue;
        InitialTab t;
        t.url = f[0].rfind("onyx://", 0) == 0 ? StripQuery(f[0]) : f[0];
        t.title = f.size() > 1 ? f[1] : "";
        t.pinned = f.size() > 2 && f[2] == "1";
        t.suspended = f.size() > 3 && f[3] == "1";
        restored.push_back(t);
      }
      if (!restored.empty()) {
        urls = restored;
        if (header && !clean) {
          // إغلاق غير نظيف: تقرير عطل محلي منقّى (مضيفات
          // فقط، sent=false) + استرداد مع إشعار في السجل.
          std::error_code ec;
          std::string dir = g_profile_dir + "/crashes";
          std::filesystem::create_directories(dir, ec);
          long long at = static_cast<long long>(std::time(nullptr));
          std::ofstream rep(dir + "/crash-" + std::to_string(at) + ".txt");
          rep << "onyx-crash-report-v1\nat_unix=" << at
              << "\nversion=stage6\ntabs_open=" << restored.size()
              << "\nreason=unclean-exit\nhosts=";
          bool first = true;
          for (const auto& t : restored) {
            std::string host = onyx::HostOf(t.url);
            if (host.empty()) host = "internal";
            rep << (first ? "" : ",") << host;
            first = false;
          }
          rep << "\nsent=false\n";
          Log("CRASH_RECOVERY", "tabs=" + std::to_string(restored.size()) +
                                    " report=local-only");
        } else {
          Log("SESSION_RESTORED",
              std::to_string(restored.size()) + " tab(s)");
        }
      }
    }
    if (urls.empty()) {
      for (int i = 0; i < std::max(1, g_opt.tabs); ++i) {
        InitialTab t;
        if (!g_opt.url_template.empty()) {
          t.url = g_opt.url_template;
          size_t pos = t.url.find("{i}");
          if (pos != std::string::npos)
            t.url.replace(pos, 3, std::to_string(i));
        } else if (i == 0 && !g_opt.url.empty()) {
          t.url = g_opt.url;
        } else {
          t.url = "onyx://newtab";
        }
        urls.push_back(t);
      }
    }
    auto* shell = new ShellWindow(g_opt.private_window, urls);
    shell->Create();
  }

 private:
  IMPLEMENT_REFCOUNTING(Stage1App);
};

int main(int argc, char* argv[]) {
  g_t0 = std::chrono::steady_clock::now();
  // TF-03: أرشفة الحزمة الحالية قبل أول تحديث تحتاج
  // مسار التنفيذي الحقيقي لRust (كما stage7)؛ غيابه كان
  // يجعل كل تثبيت تحديث في stage6 ينتهي
  // UPDATE_ARCHIVE_FAILED.
  {
    char self_buf[4096];
    ssize_t len = readlink("/proc/self/exe", self_buf, sizeof(self_buf) - 1);
    if (len > 0) {
      self_buf[len] = '\0';
      setenv("ONYX_SELF_PATH", self_buf, 1);
    }
  }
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
    else if (auto v = value("--suspend-idle-seconds"); !v.empty())
      g_opt.suspend_idle_override = std::stoll(v);
    else if (auto v = value("--pdf-out"); !v.empty()) g_opt.pdf_out = v;
    else if (auto v = value("--url-template"); !v.empty())
      g_opt.url_template = v;
    else if (auto v = value("--activate-after"); !v.empty()) {
      size_t colon = v.find(':');
      g_opt.activate_after_seconds = std::stoi(v.substr(0, colon));
      g_opt.activate_index = std::stoi(v.substr(colon + 1));
    }
    else if (auto v = value("--navigate-after"); !v.empty()) {
      size_t bar = v.find('|');
      g_opt.navigate_after_seconds = std::stoi(v.substr(0, bar));
      g_opt.navigate_after_url = v.substr(bar + 1);
    }
    else if (a == "--no-restore") g_opt.no_restore = true;
    else if (a == "--restore") g_opt.restore = true;
    else if (a == "--private") g_opt.private_window = true;
    else if (a == "--version") {
      std::printf("ONYX RUST stage6 CEF host (CEF 158 / Chromium 158)\n");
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
  if (!g_opt.private_window) SaveProfileNow();
  Log("PROFILE", "dir=" + g_profile_dir + " lang=" + g_profile.lang +
                     " history_retention_days=" +
                     std::to_string(g_profile.history_retention_days));
  // LINK-02/03: القرار الحي Rust عبر FFI وحده؛ حد
  // adblock/CNAME معلن في السجل واللوحة بلا ادعاء.
  Log("SHIELDS_ENGINE",
      "rust-ffi adblock=embedded-subset cname=live-bounded-wait redirect=local-resource removeparam=rewrite");
  // TEAM7-INTEGRATION: بوابات خدماتنا الست عشرة معلنة
  // عند الإقلاع من OwnServices عبر FFI.
  LogServicesGates(g_profile_dir);
  // إقلاع خاصة: مجلد النافذة وكاش CEF العام مؤقتان 0700
  // قبل CEF؛ فشل أيٍّ منهما خروج صريح، لا كاش/بروفايل عادية.
  std::string private_cache_dir;
  if (g_opt.private_window) {
    if (!MakePrivateTempDir("/tmp/onyx-private-XXXXXX",
                            &g_initial_private_dir) ||
        !MakePrivateTempDir("/tmp/onyx-private-cache-XXXXXX",
                            &private_cache_dir)) {
      Log("PRIVATE_WINDOW_REJECTED", "startup-private-dir-failed");
      if (!g_initial_private_dir.empty())
        RemovePrivateTree(g_initial_private_dir);
      if (!private_cache_dir.empty()) RemovePrivateTree(private_cache_dir);
      return 1;
    }
  }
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
  std::string cache_dir = private_cache_dir.empty()
                              ? g_profile_dir + "/cef-cache"
                              : private_cache_dir;
  std::error_code cache_ec;
  std::filesystem::create_directories(cache_dir, cache_ec);
  CefString(&settings.cache_path) = cache_dir;
  CefString(&settings.locale) = g_profile.Ar() ? "ar-EG" : "en-US";
  if (!CefInitialize(main_args, settings, app, nullptr)) {
    Log("CEF_INIT", "FAILED profile-in-use-or-cef-error dir=" + g_profile_dir);
    if (!private_cache_dir.empty()) RemovePrivateTree(private_cache_dir);
    if (!g_initial_private_dir.empty())
      RemovePrivateTree(g_initial_private_dir);
    return 1;
  }
  Log("CEF_INIT", "OK state=" + g_opt.state);
  CefRunMessageLoop();
  CefShutdown();
  if (!private_cache_dir.empty()) RemovePrivateTree(private_cache_dir);
  Log("EXIT", "clean blocked_total=" + std::to_string(g_blocked_total));
  return 0;
}
