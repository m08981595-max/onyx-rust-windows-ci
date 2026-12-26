// ONYX RUST — تقسيم وحدات ترجمة stage6_host.cc الأصلي (4021 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage6_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: تعريفات متغيرات مشتركة + Stage1App + main
#include "stage6_window.h"

// تعريفات المتغيرات المشتركة (كانت static متناثرة في الملف الأصلي؛
// الترتيب النسبي بينها كما كان).
std::chrono::steady_clock::time_point g_t0;
Options g_opt;
int g_blocked_total = 0;
int g_windows_open = 0;
onyx::Profile g_profile;
std::string g_profile_dir;
// مجلد نافذة الخاصة الأولى يُنشأ في main قبل CEF حتى يكون
// فشله خروجًا صريحًا لا نافذة على بروفايل العادية (C6-PRIV).
std::string g_initial_private_dir;
std::map<uint32_t, CefRefPtr<CefDownloadItemCallback>>
    g_download_callbacks;
std::map<uint32_t, PendingDownload> g_pending_downloads;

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
    static CefRefPtr<CefRenderProcessHandler> handler = MakeStage1RenderHandler();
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
  // IMMRRR-01: --version قبل CefExecuteProcess/CefInitialize
  // وبروفايل وشبكة — هوية المجسات تُتحقق بهذا الاستدعاء الآمن.
  for (int i = 1; i < argc; ++i)
    if (argv[i] && std::string(argv[i]) == "--version") {
      std::printf("ONYX RUST stage6 CEF host (CEF 158 / Chromium 158)\n");
      std::fflush(stdout);
      return 0;
    }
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
  Log("PROFILE", "lang=" + g_profile.lang +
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
    Log("CEF_INIT", "FAILED profile-in-use-or-cef-error");  // WSKRR-02: لا مسار بروفايل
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
