// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: تعريفات متغيرات مشتركة + Stage1App + main/RunWinMain

#include "stage7_window.h"
#ifndef _WIN32
#include <sys/file.h>  // flock لقفل ملكية البروفايل
#endif

// تعريفات المتغيرات المشتركة (كانت static متناثرة في الملف الأصلي؛
// الترتيب النسبي بينها كما كان).
std::chrono::steady_clock::time_point g_t0;
Options g_opt;
int g_blocked_total = 0;
// TEAM14-INTEGRATION: كود عقد مفاتيح إقلاع PDF من
// Rust (0 سليم)؛ غير الصفر يفشل الإقلاع مغلقًا في
// OnContextInitialized بدل عارض ميت صامت.
int g_pdf_switches_code = 0;
int g_windows_open = 0;
onyx::Profile g_profile;
std::string g_profile_dir;
// EXTU-02: ملكية البروفايل قبل أي كتابة/ترحيل/طابور.
// نسخة ثانية على نفس البروفايل كانت تطبّق الطابور
// وتكتب Preferences تحت الشغالة ثم تفشل CEF فيضيع
// الفعل. قفل حصري غير حاجب على ملف داخل البروفايل
// يُمسك عمر العملية (نظام التشغيل يحرره عند الموت
// ولو انهيارًا، فلا قفل عالق)؛ من يفشل يخرج بلا لمس
// (فتح ملف قائم لا يغيّر محتواه ولا زمنه). خاصة لا
// تقفل: لا تكتب بروفايل العادية أصلًا (S6-04).
static bool AcquireProfileLock(const std::string& profile_dir) {
  std::error_code ec;
  std::filesystem::create_directories(profile_dir, ec);
  std::string lock_path = profile_dir + "/.onyx-profile.lock";
#ifdef _WIN32
  static HANDLE lock_handle = INVALID_HANDLE_VALUE;
  lock_handle = CreateFileA(lock_path.c_str(), GENERIC_READ | GENERIC_WRITE,
                            FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr,
                            OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
  if (lock_handle == INVALID_HANDLE_VALUE) return false;
  OVERLAPPED ov = {};
  if (!LockFileEx(lock_handle,
                  LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY, 0,
                  MAXDWORD, MAXDWORD, &ov)) {
    CloseHandle(lock_handle);
    lock_handle = INVALID_HANDLE_VALUE;
    return false;
  }
  return true;
#else
  static int lock_fd = -1;
  lock_fd = open(lock_path.c_str(), O_RDWR | O_CREAT, 0600);
  if (lock_fd < 0) return false;
  if (flock(lock_fd, LOCK_EX | LOCK_NB) != 0) {
    close(lock_fd);
    lock_fd = -1;
    return false;
  }
  return true;
#endif
}
// Self-update state (Windows/GitHub Releases): startup check only
// notifies via banner; install starts from banner or explicit flag.
std::mutex g_update_mu;
std::string g_update_available_version;
bool g_update_busy = false;
// مجلد نافذة الخاصة الأولى يُنشأ في main قبل CEF حتى يكون
// فشله خروجًا صريحًا لا نافذة على بروفايل العادية (C6-PRIV).
std::string g_initial_private_dir;
std::map<uint32_t,
                std::pair<CefRefPtr<CefDownloadItemCallback>, std::string>>
    g_download_callbacks;
std::map<uint32_t, PendingDownload> g_pending_downloads;
// H2/H5: سجلات تنزيل محسوبة على تبويبها فعلًا؛ منع
// عدّ مزدوج عند تكرار تحديث نهائي أو بدء مكرر.
std::set<uint32_t> g_counted_downloads;
std::vector<std::tuple<std::string, std::string, uint32_t, long long>>
    g_resume_reuse;  // مجلد، رابط، سجل، وقت الطلب
std::mutex g_pending_redirect_mutex;
std::map<uint64_t, PendingRedirect> g_pending_redirects;
int g_initial_active = 0;



// Self-update worker: check GitHub Releases manifest; notify only,
// unless apply (banner button / --apply-update-now), then download,
// verify sha256+size, launch installer, quit so it can replace files.
void StartUpdateCheck(bool apply, int delay_seconds) {
  {
    std::lock_guard<std::mutex> lk(g_update_mu);
    if (g_update_busy) return;
    g_update_busy = true;
  }
  std::thread([apply, delay_seconds] {
    if (delay_seconds > 0)
      std::this_thread::sleep_for(std::chrono::seconds(delay_seconds));
    auto info = onyx_update::Check(g_opt.update_manifest_url,
                                   g_opt.current_version_override);
    Log("UPDATE_CHECK",
        "current=" + info.current + " latest=" + info.version +
            " available=" + (info.available ? "1" : "0") +
            (info.error.empty() ? "" : " error=" + info.error));
    if (!info.ok) {
      WriteUpdateStatus("check-failed",
                        "current=" + info.current + "\nerror=" + info.error);
    } else if (!info.available) {
      WriteUpdateStatus("up-to-date", "current=" + info.current +
                                          "\nlatest=" + info.version);
    } else {
      {
        std::lock_guard<std::mutex> lk(g_update_mu);
        g_update_available_version = info.version;
      }
      WriteUpdateStatus("available", "current=" + info.current +
                                        "\nlatest=" + info.version);
      Log("UPDATE_AVAILABLE",
          "version=" + info.version + " size=" + std::to_string(info.size));
      if (apply) {
        std::string err, installer;
        Log("UPDATE_DOWNLOAD", "version=" + info.version);
        if (onyx_update::DownloadVerifyLaunch(info, &err, &installer)) {
          Log("UPDATE_INSTALLER_LAUNCHED",
              "version=" + info.version + " sha256=verified");
          WriteUpdateStatus("installing", "latest=" + info.version +
                                              "\nsha256=verified");
          CefPostTask(TID_UI, base::BindOnce([] { CefQuitMessageLoop(); }));
        } else {
          Log("UPDATE_REJECTED", "version=" + info.version + " error=" + err);
          WriteUpdateStatus("rejected",
                            "latest=" + info.version + "\nerror=" + err);
        }
      }
    }
    std::lock_guard<std::mutex> lk(g_update_mu);
    g_update_busy = false;
  }).detach();
}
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
      const CefString& process_type,
      CefRefPtr<CefCommandLine> command_line) override {
#ifndef _WIN32
    // بيئة فحص Linux/Xvfb بلا GPU حقيقي: رسم برمجي كما في
    // تجربة المحرك. على Windows هذا يقتل الرسم (نافذة سوداء
    // على GitHub runner 50583167602: لا مكتبات ANGLE في توزيعة
    // CEF minimal) ويفرض برمجيات على جهاز حقيقي؛ الافتراضي
    // D3D11/WARP هناك هو الصحيح.
    command_line->AppendSwitchWithValue("use-angle", "swiftshader");
    command_line->AppendSwitch("disable-dev-shm-usage");
#endif
    command_line->AppendSwitch("no-first-run");
    // WSFR-09/بند 40 (محلي فقط): منع خدمات Chromium
    // الخلفية التي كانت تطلب clients2/time و
    // redirector.gvt1 وwww.google في كل سيناريو حتى
    // بلا متجر وبلا مدير، وdisable-component-update
    // وحده لم يوقف طلب الوقت (مقاس في مراجعة WSFR).
    // مفاتيح مدروسة لا تمس تنقّل المستخدم الصريح ولا
    // تثبيت متجر بفعله: تعطيل شبكة الخلفية
    // والـvariations/field-trial والمزامنة (ملغاة
    // أصلًا بند 40-أ) وdomain-reliability وpings
    // التدقيق. لا disable-quic ولا منع DNS هنا:
    // QUIC/DNS نقل تصفح مشروع للمستخدم، قياسهما في
    // عزل شبكة موثق في CORE-WEBSTORE-WSGR-FIX-AR.md
    // وبقاؤهما قرار عبد الله/مالك البوابات. وجود
    // كل مفتاح في libcef 158 فُحص بسلسلته قبل
    // إضافته؛ الأثر الحي يُقاس بالمجس لا يُدّعى.
    // WSGR-05 تضييق: حُذف disable-background-networking
    // الواسع وno-pings (hyperlink auditing بفعل النقر
    // كما Brave) وdisable-field-trial-config (تهيئة
    // اختبار) وdisable-variations (إطفاء خدمة التجارب
    // كلها)؛ بديل variations الأضيق توجيه خادمها
    // لloopback ميت فلا طلب خارجي ولا DNS وهمي وتبقى
    // آلة التجارب بقيمها الافتراضية، وثمنه المعلن لا
    // بذرة جديدة حتى قرار عبد الله بخادم مقابل (بند
    // 40 يمنعه الآن). disable-sync ملغاة بند 40-أ، و
    // disable-domain-reliability يضيفه Brave نفسه.
    // الأثمان وقرار عبد الله في WSGR-FIX-AR.md.
    // WSHR-07: كما Brave في command_line_utils.cc
    // (AppendBraveCommandLineOptions): كل مفتاح
    // variations يُضاف فقط إن غاب من CLI المستخدم،
    // فلا يُفرض loopback فوق خادم وجّهه المستخدم
    // بنفسه؛ وكل مفتاح مستقل (حضور الآمن لا يمنع
    // إضافة غير الآمن بقيمتنا، كما الأصل).
    if (!command_line->HasSwitch("variations-server-url"))
      command_line->AppendSwitchWithValue(
          "variations-server-url",
          "https://127.0.0.1:9/variations/seed");
    if (!command_line->HasSwitch(
            "variations-insecure-server-url"))
      command_line->AppendSwitchWithValue(
          "variations-insecure-server-url",
          "https://127.0.0.1:9/variations/seed");
    command_line->AppendSwitch("disable-sync");
    command_line->AppendSwitch("disable-domain-reliability");
    // CLAUSE40D-OPTIONS: جلب doodle في NTP
    // الأصلية البديلة لتبويب options يذهب إلى
    // www.google.com/async/ddljson؛ مصدر
    // Chromium (google_logo_api.cc) يقرأ مفتاح
    // google-doodle-url إن حضر بدل رابط Google.
    // يُوجَّه لloopback ميت كما variations
    // (WSGR) فلا خارجي ولا DNS وهمي، وفقط إن
    // غاب من CLI المستخدم. لا doodle عندنا:
    // صفحتنا onyx://newtab محلية.
    if (!command_line->HasSwitch("google-doodle-url"))
      command_line->AppendSwitchWithValue(
          "google-doodle-url", "https://127.0.0.1:9/ddljson");
    // TEAM12 PDF: لا disable-extensions — عارض PDF
    // مكوّن امتداد في Chromium وتعطيل الإضافات يقتله.
    // إضافات المستخدم عندنا بسجلّنا وحقن محتوى فقط؛
    // لا ادعاء chrome.* كامل (عائق معلن).
    // TEAM12 DRM: محدّث مكوّنات CEF لا يجلب CDM قبل
    // موافقة وترخيص Widevine؛ إذن Rust وحده يحكم.
    if (!onyx_drm_component_update_may_run(g_profile_dir.c_str())) {
      command_line->AppendSwitch("disable-component-update");
      if (process_type.empty())
        Log("DRM_COMPONENT_UPDATE",
            "component_update_may_run=0 disable-component-update=1 "
            "license=not-licensed");
    }
    // لا فرض وضع داكن على محتوى الويب (HARD-12): نص أسود
    // على صفحات فاتحة يبقى مقروءًا؛ صفحاتنا الداخلية داكنة
    // بـCSSها نفسه.
    // S7-01: لا مفتاح autoplay عالمي؛ تشغيل Playlist
    // بنقرة موثوقة داخل المشغل الداخلي فقط (TitleChanged).
    // جرّبنا content setting لأصل file: فلم يسمح Chromium.
    // HTTPS عندنا بقرار Shields (ترقية/رجوع)؛ وضع Chromium
    // HTTPS-First الافتراضي في بروفايل جديد يكسر http المحلي
    // ويتجاوز قرارنا، فيُعطَّل.
    command_line->AppendSwitchWithValue(
        "disable-features",
        "HttpsFirstMode,HttpsFirstModeV2,HttpsFirstBalancedMode,"
        "AutomaticHttps,BackForwardCache,"
        // تعطيلات Brave لميزات PDF الخادمية (Drive).
        "PdfSaveToDrive,PdfSaveToDriveSurvey,"
        // EXT-002: Actor UI ينهار عند إرفاق Chrome view
        // (TabInterface null، gdb InstaBox2).
        "ActorUi,Actor,GlicActorUi,ActorTask,"
        // بند 40-د (CLAUSE40D): www.google عند كل
        // إقلاع خامل مصدره المقاس netlog هو
        // AimEligibilityService في Chromium: طلب
        // www.google.com/async/folae?udm=50 عند
        // الإقلاع (traffic_annotation aim_eligibility_
        // fetch) لأن محرك Chromium الداخلي الافتراضي
        // Google، وdisable-extensions خفّض www ‏7←1
        // وبقي folae نفسه، وGlic وحده لم يوقفه
        // (مقاس). طلب الإقلاع محكوم بميزة
        // AimServerRequestOnStartupEnabled وحدها في
        // المصدر، وAimEnabled مفتاح قتل AIM كله؛
        // لا AI Mode عندنا (Leo واجهة فقط fail-closed
        // بند 37-ب، ولا خدمة خارجية بند 40، وبحثنا
        // محلي onyx://search) فتُطفأ الثلاث مع Glic
        // مساعد Google الخادمي. البحث بعد Enter إلى
        // محرك المستخدم لا يُمس.
        "Glic,AimEnabled,AimServerRequestOnStartupEnabled,"
        "AimServerRequestOnIdentityChangeEnabled,"
        // WSFR-09: preconnect محرك البحث طلب خلفي
        // (www.google CONNECT متكرر بلا بحث وبلا
        // اقتراحات، بند 39) لا تنقّل مستخدم؛ إطفاؤه
        // لا يمس البحث نفسه بعد Enter. CLAUSE40D:
        // الاسم الحاكم في مصدر Chromium 158 هو
        // PreconnectToSearch (kPreconnectToSearch في
        // search_engine_preconnector.cc) لا
        // SearchEnginePreconnect وحده؛ بعد إطفاء AIM
        // بقي www ‏5 كلها is_preconnect في netlog،
        // فأُضيف الاسم الحقيقي وبقي القديم توافقًا.
        "SearchEnginePreconnect,PreconnectToSearch,"
        // CLAUSE40D-OPTIONS: تعطيل/إزالة إضافة
        // وoptions مفتوحة يستبدل Chromium تبويبها
        // بـchrome://new-tab-page الأصلية (مقاس:
        // ظهرت بعد DISABLED مباشرة)، وNTP Google
        // تجلب www.google.com/async/ddljson
        // (doodle) و/async/newtab_ogb (OneGoogleBar)
        // بلا فعل مستخدم. صفحتنا onyx://newtab
        // محلية ولا OGB عندنا (كما Brave)، فمفتاح
        // قتل NTP الأصلية NtpOneGoogleBar
        // (ntp_features.cc: kill switch) يُطفأ؛
        // جلب doodle لا يحكمه NtpLogo (مقاس: بقي
        // ddljson معه) بل مفتاح google-doodle-url
        // أدناه. لا قدرة معتمدة تُمس.
        "NtpOneGoogleBar,"
        // WSFR-09: استعلام وقت الشبكة clients2/time
        // خدمة خلفية (NetworkTimeServiceQuerying)
        // وتلميحات التحسين جلب خلفي؛ لا تنقّل مستخدم.
        "NetworkTimeServiceQuerying,OptimizationHints");
    // EXT-002: في العمليات الفرعية g_profile_dir فارغ؛
    // قيمة فارغة تقتل CEF (FATAL !value.empty) وتفشل
    // GPU/الشبكة، فلا تُمرَّر إلا بقيمة فعلية.
    if (!g_profile_dir.empty())
      command_line->AppendSwitchWithValue("onyx-profile-dir",
                                          g_profile_dir);
    // WSFR-06: خطاف شهادة المحاكاة الذاتية لم يعد
    // يعمل بمجرد وجود المتغير؛ قرار Rust يشترط
    // «1» حرفيًا ووكيل loopback مقبولًا معًا، وغيره
    // يُرفض ويسجل بلا قيمة فلا مفتاح تجاهل أخطاء
    // في تصفح عادي أو مع وكيل خارجي.
    if (const char* cert = std::getenv("ONYX_IGNORE_CERT_ERRORS");
        cert && *cert) {
      const char* proxy_env = std::getenv("ONYX_PROXY_SERVER");
      if (onyx_ignore_cert_errors_allowed(
              cert, proxy_env ? proxy_env : "")) {
        command_line->AppendSwitch("ignore-certificate-errors");
        if (process_type.empty())
          Log("ONYX_IGNORE_CERT_ERRORS", "allowed=1 loopback-sim=1");
      } else if (process_type.empty()) {
        Log("ONYX_IGNORE_CERT_ERRORS",
            "allowed=0 rejected=needs-1-and-loopback-proxy");
      }
    }
    // CORE-WEBSTORE-RELABEL-SHELL + WSRR-04: وكيل
    // محلي يحاكي صفحة المتجر بنطاقها الحقيقي
    // (host-resolver-rules لا يصل عملية الشبكة في
    // CEF هنا، مقاس حيًا: حمّل المتجر الحقيقي،
    // و/etc/hosts للقراءة فقط). الخطاف مشحون في
    // الثنائي فلا يكفي اتفاق «اختبار فقط»: قرار Rust
    // لا يقبل إلا loopback صريح الشكل، وغيره يُرفض
    // ويسجل بلا قيمته فلا يصير --proxy-server أبدًا.
    // بلا متغير البيئة لا مفتاح ولا وكيل إطلاقًا.
    if (const char* proxy = std::getenv("ONYX_PROXY_SERVER");
        proxy && *proxy) {
      if (onyx_proxy_server_allowed(proxy)) {
        command_line->AppendSwitchWithValue("proxy-server", proxy);
        if (process_type.empty())
          Log("ONYX_PROXY_SERVER", "allowed=1 loopback=1");
      } else if (process_type.empty()) {
        Log("ONYX_PROXY_SERVER",
            "allowed=0 rejected=non-loopback-or-invalid");
      }
    }
    // TEAM14-INTEGRATION (TEAM14-PDF §5-5): عقد
    // مفاتيح الإقلاع الفعلية (مفاتيحنا + ما مرره
    // المستخدم) بقرار Rust؛ disable-extensions يقتل
    // مكوّن العارض وغياب تعطيلات Drive عيب، وغير
    // الصفر يفشل مغلقًا في OnContextInitialized.
    if (process_type.empty()) {
      CefCommandLine::SwitchMap switches;
      command_line->GetSwitches(switches);
      std::string lines;
      for (auto& kv : switches) {
        lines += kv.first.ToString();
        std::string value = kv.second.ToString();
        if (!value.empty()) lines += "=" + value;
        lines += "\n";
      }
      // WSGR-02/08: المفاتيح الفعلية بسجل واحد
      // مفصول بمسافات حتى يؤكد المجس غياب
      // proxy-server/ignore-certificate-errors عند
      // الرفض وحضور مفاتيح الخلفية الأضيق، لا
      // استنتاجًا من الكود وحده. قيمة
      // disable-features تُسجل، وقيمة variations
      // الافتراضية loopback وحدها تُسجل حرفيًا؛
      // قيمة مستخدم (WSIR-09: قد تحمل سرًا في
      // الاستعلام) تُسجل بصمة FNV-1a وطولًا فقط
      // فتُؤكد آليًا بلا تسجيل القيمة نفسها. بقية
      // القيم (وكيل/مسارات) لا تُسجل.
      std::string names;
      for (auto& kv : switches) {
        if (!names.empty()) names += " ";
        std::string name = kv.first.ToString();
        names += name;
        std::string value = kv.second.ToString();
        if (name == "disable-features") {
          names += "=" + value;
        } else if (name == "variations-server-url" ||
                   name == "variations-insecure-server-url") {
          if (value == "https://127.0.0.1:9/variations/seed") {
            names += "=" + value;
          } else {
            unsigned long long hash = 14695981039346656037ULL;
            for (unsigned char c : value) {
              hash ^= c;
              hash *= 1099511628211ULL;
            }
            char hex[17];
            std::snprintf(hex, sizeof(hex), "%016llx", hash);
            names += "=user-set:len=" +
                     std::to_string(value.size()) +
                     ":fnv1a64=" + hex;
          }
        }
      }
      Log("HOST_SWITCHES", names);
      g_pdf_switches_code = onyx_pdf_host_switches_ok(lines.c_str());
      Log("PDF_HOST_SWITCHES",
          std::string("code=") + std::to_string(g_pdf_switches_code) +
              (g_pdf_switches_code == 0
                   ? " ok=1"
                   : g_pdf_switches_code == 1
                         ? " defect-pdf-host-disable-extensions-"
                           "kills-viewer"
                         : " defect-pdf-host-drive-features-not-"
                           "disabled"));
    }
  }
  void OnContextInitialized() override {
    // TEAM14-INTEGRATION: مفاتيح إقلاع تقتل العارض
    // أو تفتح Drive لا تُقلع بعارض ميت صامتًا.
    if (g_pdf_switches_code != 0) {
      Log("PDF_HOST_SWITCHES_REJECTED",
          "code=" + std::to_string(g_pdf_switches_code) +
              " fail-closed-no-window");
      CefQuitMessageLoop();
      return;
    }
    // S6-04: إقلاع خاصة وحده لا يلمس بروفايل العادية:
    // لا مزامنة أذونات ولا وسم تنزيلاتها منقطعة.
    if (g_opt.private_window) {
      CreateFirstWindow();
      return;
    }
    // قرارات أذوناتنا تغلب حالة Chromium المحفوظة، وتنزيلات
    // جارية من تشغيل سابق تصبح منقطعة قابلة للاستئناف.
    ApplyPdfPreference(CefRequestContext::GetGlobalContext(),
                       g_profile_dir, "global");
    ApplyNoSuggestPreference(
        CefRequestContext::GetGlobalContext(), "global");
    SyncPermissionContentSettings(CefRequestContext::GetGlobalContext(),
                                  g_profile_dir);
    for (auto& kv : g_profile.sites)
      SyncScriptsContentSetting(CefRequestContext::GetGlobalContext(),
                                kv.first,
                                kv.second.enabled &&
                                    kv.second.scripts_blocked);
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
    CreateFirstWindow();
  }
  void CreateFirstWindow() {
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
      // TABSTATE: v1 بلا سجل تنقل، v2 بأسطر nav/nave
      // بعد سطر تبويبها؛ تفاصيل منتهية (>30 يومًا) أو
      // متجاوزة الحدود أو غير مطابقة لرابط التبويب تُسقط
      // وحدها ويبقى التبويب كما في v1.
      std::map<int, TabNavState> nav_by_ordinal;
      long long now_unix = static_cast<long long>(std::time(nullptr));
      // TABR-05: حدود قراءة صريحة لملف جلسة مصنوع/تالف:
      // حجم كلي وطول سطر وعدد تبويبات؛ تجاوزها يوقف
      // القراءة عند الحد معلنًا لا ذاكرة بلا سقف.
      size_t session_bytes = 0;
      bool session_capped = false;
      while (std::getline(in, line)) {
        session_bytes += line.size() + 1;
        if (session_bytes > 8u * 1024 * 1024 || line.size() > 65536) {
          session_capped = true;
          break;
        }
        if (line.rfind("onyx-session-v1", 0) == 0 ||
            line.rfind("onyx-session-v2", 0) == 0) {
          header = true;
          clean = line.find("clean=1") != std::string::npos;
          size_t ap = line.find("active=");
          if (ap != std::string::npos)
            g_initial_active = std::atoi(line.c_str() + ap + 7);
          continue;
        }
        if (line.empty()) continue;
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
        if (f.size() >= 4 && f[0] == "nav") {
          int ordinal = std::atoi(f[1].c_str());
          if (ordinal > 1000) continue;  // TABR-05
          TabNavState nav;
          nav.index = std::atoi(f[2].c_str());
          nav.saved_at = std::atoll(f[3].c_str());
          if (ordinal >= 0) nav_by_ordinal[ordinal] = nav;
          continue;
        }
        if (f.size() >= 7 && f[0] == "nave") {
          int ordinal = std::atoi(f[1].c_str());
          auto it = nav_by_ordinal.find(ordinal);
          if (it == nav_by_ordinal.end()) continue;
          NavEntryState e;
          e.url = NavStorableUrl(UnescField(f[2]));
          e.title = TruncateUtf8(UnescField(f[3]), kNavMaxTitleBytes);
          e.scroll_x = ClampScroll(std::atof(f[4].c_str()));
          e.scroll_y = ClampScroll(std::atof(f[5].c_str()));
          e.post = f[6] == "1";
          if (!e.url.empty() &&
              it->second.entries.size() < kNavMaxEntries * 4)
            it->second.entries.push_back(e);
          continue;
        }
        if (f.empty() || f[0].rfind("data:", 0) == 0) continue;
        if (restored.size() >= 200) {  // TABR-05 سقف تبويبات
          session_capped = true;
          break;
        }
        InitialTab t;
        // TABR-01/05: جلسة قديمة قد تحمل userinfo في
        // سطر التبويب؛ يُنزع عند القراءة فلا يعود للقرص،
        // ورابط أطول من حد الحفظ لا يُستعاد تبويبًا.
        t.url = StripUserinfo(UnescField(f[0]));
        if (t.url.size() > kNavMaxUrlBytes &&
            t.url.rfind("onyx://", 0) != 0)
          continue;
        if (t.url.rfind("onyx://", 0) == 0) t.url = StripQuery(t.url);
        t.title = f.size() > 1
                      ? TruncateUtf8(UnescField(f[1]), kNavMaxTitleBytes)
                      : "";
        t.pinned = f.size() > 2 && f[2] == "1";
        t.suspended = f.size() > 3 && f[3] == "1";
        t.group_id = f.size() > 4 ? std::atoi(f[4].c_str()) : 0;
        t.group_name = f.size() > 5
                           ? TruncateUtf8(UnescField(f[5]), 128)
                           : "";
        t.muted = f.size() > 6 && f[6] == "1";
        t.group_color = f.size() > 7 ? std::atoi(f[7].c_str()) : -1;
        restored.push_back(t);
      }
      for (size_t ord = 0; ord < restored.size(); ++ord) {
        auto it = nav_by_ordinal.find(static_cast<int>(ord));
        if (it == nav_by_ordinal.end()) continue;
        TabNavState nav = it->second;
        // TABR-05: saved_at مستقبلي (بعد سماح انحراف
        // ساعة 5 دقائق) منتهٍ كالقديم، لا خالد.
        if (nav.saved_at <= 0 ||
            nav.saved_at > now_unix + 300 ||
            now_unix - nav.saved_at > kNavExpirySeconds) {
          Log("TABSTATE_SESSION_EXPIRED",
              "tab=" + std::to_string(ord) +
                  " entries=" + std::to_string(nav.entries.size()));
          continue;
        }
        size_t before = nav.entries.size();
        auto serialized_bytes = [&]() {
          size_t bytes = 0;
          for (const auto& e : nav.entries)
            bytes += e.url.size() + e.title.size() + 48;
          return bytes;
        };
        // TABR-05: 64KiB تُفرض عند التحميل كما الحفظ.
        while (nav.entries.size() > kNavMaxEntries ||
               (nav.entries.size() > 1 &&
                serialized_bytes() > kNavMaxSerializedBytes)) {
          if (nav.index > 0) {
            nav.entries.erase(nav.entries.begin());
            --nav.index;
          } else {
            nav.entries.pop_back();
          }
        }
        if (nav.entries.size() != before)
          Log("TABSTATE_SESSION_TRIMMED",
              "tab=" + std::to_string(ord) + " from=" +
                  std::to_string(before) + " to=" +
                  std::to_string(nav.entries.size()));
        if (nav.index < 0 ||
            nav.index >= static_cast<int>(nav.entries.size()) ||
            nav.entries[nav.index].url != restored[ord].url ||
            nav.entries[nav.index].post) {
          Log("TABSTATE_SESSION_DROPPED",
              "tab=" + std::to_string(ord) + " reason=mismatch");
          continue;
        }
        nav.base = nav.index;
        nav.slice_len = 1;
        restored[ord].nav = nav;
      }
      if (session_capped)
        Log("TABSTATE_SESSION_CAPPED",
            "tabs=" + std::to_string(restored.size()) +
                " bytes=" + std::to_string(session_bytes));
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
              << "\nversion=stage7\ntabs_open=" << restored.size()
              << "\nreason=unclean-exit\nhosts=";
          std::set<std::string> hosts;
          for (const auto& t : restored) {
            std::string host = onyx::HostOf(t.url);
            hosts.insert(host.empty() ? "internal" : host);
          }
          bool first = true;
          for (const auto& host : hosts) {
            rep << (first ? "" : ",") << host;
            first = false;
          }
          rep << "\nsent=false\n";
          rep.close();
          // تدوير: آخر 10 تقارير فقط
          {
            std::vector<std::filesystem::path> reports;
            for (auto& e : std::filesystem::directory_iterator(dir))
              if (e.path().filename().string().rfind("crash-", 0) == 0)
                reports.push_back(e.path());
            std::sort(reports.begin(), reports.end());
            while (reports.size() > 10) {
              std::filesystem::remove(reports.front(), ec);
              reports.erase(reports.begin());
            }
          }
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
          // {i1} = i+1 لأصول loopback مختلفة في القياس.
          size_t pos1 = t.url.find("{i1}");
          if (pos1 != std::string::npos)
            t.url.replace(pos1, 4, std::to_string(i + 1));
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
    // EXT-002: نافذة الإضافات Chrome قبل الرئيسية.
    if (!g_opt.private_window) onyx_ext::CreateExtWindowFirst();
    auto* shell = new ShellWindow(g_opt.private_window, urls);
    shell->Create();
    // Self-update: explicit flags act now; normal startup checks
    // after 20s and only notifies (banner), never installs silently.
    if (!g_opt.private_window) {
      if (g_opt.apply_update_now) StartUpdateCheck(true, 0);
      else if (g_opt.check_update_now) StartUpdateCheck(false, 0);
      else StartUpdateCheck(false, 20);
    }
  }

 private:
  IMPLEMENT_REFCOUNTING(Stage1App);
};

// نقطة دخول المضيف الواحدة: Linux main، وعلى Windows DLL
// يحمّلها bootstrap.exe الرسمي (sandbox مفعّلة؛ من M138 لا
// cef_sandbox.lib خارج بناء Chromium). onyx-rust.exe في
// الحزمة هو bootstrap معاد تسميته ويحمّل onyx-rust.dll.
static int OnyxHostMain(int argc, char* argv[], void* sandbox_info
#ifdef _WIN32
                        ,
                        HINSTANCE instance
#endif
) {
  g_t0 = std::chrono::steady_clock::now();
#ifdef _WIN32
  // bootstrap.exe يحمّل DLL: __argv في DLL لا يحمل وسائط سطر
  // الأوامر (مثبت على جهاز عبد الله: --url/--no-restore ضاعت
  // و--version ابتلعها Chromium). نعيد بناء argv من
  // GetCommandLineW نفسه عندما لا يحمل __argv وسائط.
  static std::vector<std::string> win_arg_storage;
  static std::vector<char*> win_argv;
  if (argc <= 1) {
    int wargc = 0;
    LPWSTR* wargv = CommandLineToArgvW(GetCommandLineW(), &wargc);
    if (wargv && wargc > 1) {
      win_arg_storage.clear();
      win_argv.clear();
      for (int i = 0; i < wargc; ++i) {
        int n = WideCharToMultiByte(CP_UTF8, 0, wargv[i], -1, nullptr, 0,
                                    nullptr, nullptr);
        std::string s(n > 0 ? n - 1 : 0, '\0');
        if (n > 1)
          WideCharToMultiByte(CP_UTF8, 0, wargv[i], -1, s.data(), n,
                              nullptr, nullptr);
        win_arg_storage.push_back(std::move(s));
      }
      for (auto& s : win_arg_storage) win_argv.push_back(s.data());
      argc = wargc;
      argv = win_argv.data();
    }
    if (wargv) LocalFree(wargv);
  }
#endif
  // --version قبل CefExecuteProcess/CefInitialize: Chromium نفسه
  // يبتلع المفتاح في CefInitialize فيطبع نسخته ويفشل التهيئة
  // (مثبت على GitHub Windows 50583167602). على Windows قد لا
  // يصل __argv كاملًا عبر bootstrap فنتحقق من سطر الأوامر أيضًا.
  {
    bool want_version = false;
    for (int i = 1; i < argc; ++i)
      if (argv[i] && std::string(argv[i]) == "--version")
        want_version = true;
#ifdef _WIN32
    if (!want_version) {
      std::string cmd = GetCommandLineA() ? GetCommandLineA() : "";
      want_version = cmd.find(" --version") != std::string::npos ||
                     cmd.find("\t--version") != std::string::npos;
    }
#endif
    if (want_version) {
      std::printf("ONYX RUST stage7 CEF host (CEF 158 / Chromium 158)\n");
      std::fflush(stdout);
      return 0;
    }
  }
  // أرشفة الحزمة الحالية قبل أول تحديث (إغلاق فجوة
  // الرجوع الأول): مسار التنفيذي الحقيقي لRust.
  {
    char self_buf[4096];
    long long len = readlink("/proc/self/exe", self_buf, sizeof(self_buf) - 1);
    if (len > 0) {
      self_buf[len] = '\0';
      setenv("ONYX_SELF_PATH", self_buf, 1);
    }
  }
#ifdef _WIN32
  onyx_win::Env();  // HOME من USERPROFILE قبل أي استعمال
  CefMainArgs main_args(instance);
#else
  CefMainArgs main_args(argc, argv);
#endif
  CefRefPtr<Stage1App> app(new Stage1App());
  int exit_code = CefExecuteProcess(main_args, app, sandbox_info);
  if (exit_code >= 0) return exit_code;
  CleanupPrivateLeftovers();  // HARD-06 بقايا SIGKILL/انهيار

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
    else if (auto v = value("--extract-after"); !v.empty()) {
      size_t bar = v.find('|');
      size_t bar2 = v.find('|', bar + 1);
      g_opt.extract_after_seconds = std::stoi(v.substr(0, bar));
      g_opt.extract_kind = v.substr(bar + 1, bar2 - bar - 1);
      g_opt.extract_page = v.substr(bar2 + 1);
    }
    else if (auto v = value("--actions-after"); !v.empty()) {
      size_t bar = v.find('|');
      size_t bar2 = v.find('|', bar + 1);
      g_opt.actions_after.push_back(
          {std::stoi(v.substr(0, bar)),
           v.substr(bar + 1, bar2 - bar - 1),
           bar2 == std::string::npos ? "" : v.substr(bar2 + 1)});
    }
    else if (a == "--check-update-now") g_opt.check_update_now = true;
    else if (a == "--apply-update-now") g_opt.apply_update_now = true;
    else if (auto v = value("--update-manifest-url"); !v.empty())
      g_opt.update_manifest_url = v;
    else if (auto v = value("--current-version"); !v.empty())
      g_opt.current_version_override = v;
    else if (a == "--no-restore") g_opt.no_restore = true;
    else if (a == "--restore") g_opt.restore = true;
    else if (a == "--private") g_opt.private_window = true;
    else if (a == "--version") {
      std::printf("ONYX RUST stage7 CEF host (CEF 158 / Chromium 158)\n");
      return 0;
    }
  }

  if (!g_opt.profile_dir.empty()) {
    g_profile_dir = g_opt.profile_dir;
  } else {
#ifdef _WIN32
    // افتراضي Windows على C: %LOCALAPPDATA%\ONYX\ONYX-RUST\
    // User Data بجانب Application في التثبيت الافتراضي.
    const char* local = std::getenv("LOCALAPPDATA");
    g_profile_dir =
        onyx_win::NormalizeSlashes(local ? local : "C:/Users/Default/"
                                                   "AppData/Local") +
        "/ONYX/ONYX-RUST/User Data";
#else
    g_profile_dir = std::string(std::getenv("HOME") ? std::getenv("HOME")
                                                    : "/tmp") +
                    "/.cache/onyx-rust-profile";
#endif
  }
  // EXTU-02: إثبات ملكية البروفايل قبل LoadProfile/
  // SaveProfileNow/خدمات/ترحيل/طابور/CEF. نسخة ثانية
  // تخرج هنا بلا لمس البروفايل إطلاقًا.
  if (!g_opt.private_window && !AcquireProfileLock(g_profile_dir)) {
    Log("PROFILE_IN_USE",
        "second-instance-exits-without-touching-profile");
    return 1;
  }
  g_profile = onyx::LoadProfile(g_profile_dir);
  NoteProfileBaseline();  // CUSR-01 قبل أي حفظ/دمج قرص
  if (!g_opt.lang.empty()) g_profile.lang = g_opt.lang;
  setenv("ONYX_PROFILE_DIR", g_profile_dir.c_str(), 1);
  // S6-04: إقلاع خاصة وحده لا ينشئ/يكتب بروفايل العادية
  // أصلًا، ولو كان ملفها موجودًا (لا إعادة كتابة ولا --lang
  // يُحفظ منها).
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
  // wave9-C: فتح البروفايل الفعلي يصل خدمات البروفايل
  // (LinkedCrates) مرة واحدة عند الإقلاع؛ لغة الواجهة
  // وحدها تمر، لا مسار بروفايل ولا بلد مخترع.
  LinkedCratesEvent(
      "profile-opened",
      std::string(g_opt.private_window ? "1" : "0") + "\t" +
          g_profile.lang + "\t" +
          std::to_string(static_cast<long long>(std::time(nullptr))) +
          "\t" +
          std::to_string(static_cast<long long>(
              std::chrono::duration_cast<std::chrono::microseconds>(
                  std::chrono::system_clock::now().time_since_epoch())
                  .count())) +
          // wave9: مسار البروفايل لحفظ قرص الخدمات؛
          // لا يخرج في خرج الجسر ولا يُسجَّل.
          "\t" + g_profile_dir);
  // لا اقتراحات بحث (SPEC بند 39): لا تهيئة أول
  // تشغيل ولا طلبات قبل Enter عند الإقلاع.
  // TEAM7-HOST: sandbox مفعّلة افتراضيًا؛ تعطيلها
  // بإعلان محلي صريح فقط، والتوزيع يرفض التعطيل أصلًا.
  onyx_sandbox::Mode sandbox_mode = onyx_sandbox::Decide(argc, argv);
  if (sandbox_mode == onyx_sandbox::Mode::kRejectedDistribution) {
    Log("SANDBOX_GATE_REJECTED",
        "distribution build refuses --allow-no-sandbox");
    return 2;
  }
#ifdef _WIN32
  if (!sandbox_info &&
      sandbox_mode != onyx_sandbox::Mode::kDisabledExplicitLocal) {
    Log("SANDBOX_GATE_REJECTED",
        "windows bootstrap sandbox_info missing; run via "
        "onyx-rust.exe (bootstrap) loading onyx-rust.dll");
    return 2;
  }
#endif
  CefSettings settings;
  settings.no_sandbox =
      sandbox_mode == onyx_sandbox::Mode::kDisabledExplicitLocal;
  Log("SANDBOX", settings.no_sandbox ? "disabled-explicit-local"
                                      : "enabled");
  settings.windowless_rendering_enabled = false;
  // كاش/كوكيز داخل بروفايل المستخدم (S45-02): بروفايلان
  // لا يتشاركان، والخاصة سياق ذاكرة منفصل. إقلاع خاصة
  // وحده: كاش CEF العام نفسه في مجلد مؤقت 0700 يُمحى عند
  // الخروج، فلا كتابة في بروفايل العادية (S6-04). نافذة
  // عادية تُفتح من هذا الإقلاع ترث الكاش المؤقت؛ بيانات
  // البروفايل (سجل/إشارات) تبقى في مجلدها كالمعتاد.
  std::string private_cache_dir;
  std::error_code cache_ec;
  if (g_opt.private_window) {
    // C6-PRIV: فشل أي مجلد خاصة خروج صريح قبل CEF، لا
    // fallback لكاش/بروفايل العادية (كان fail-open).
    if (!MakePrivateTempDir(PrivateTemplate("onyx-private-XXXXXX"),
                            &g_initial_private_dir) ||
        !MakePrivateTempDir(
            PrivateTemplate("onyx-private-cache-XXXXXX"),
            &private_cache_dir)) {
      Log("PRIVATE_WINDOW_REJECTED", "startup-private-dir-failed");
      if (!g_initial_private_dir.empty())
        RemovePrivateTree(g_initial_private_dir);
      if (!private_cache_dir.empty()) RemovePrivateTree(private_cache_dir);
      return 1;
    }
  }
  WritePrivateOwnerPid(g_initial_private_dir);
  WritePrivateOwnerPid(private_cache_dir);
  // EXT-002: بروفايل Chromium دائم root=<profile> و
  // cache=<profile>/Default حتى تعمل خدمة الإضافات
  // الأصلية وتبقى الإضافات/أذوناتها بعد إعادة التشغيل.
  // هجرة: cef-cache القديم يُنقل إلى Default مرة واحدة
  // إن لم يوجد، فلا تضيع كوكيز/كاش المستخدم.
  std::string cache_dir = private_cache_dir.empty()
                              ? g_profile_dir + "/Default"
                              : private_cache_dir + "/Default";
  if (private_cache_dir.empty() &&
      !std::filesystem::exists(cache_dir, cache_ec) &&
      std::filesystem::exists(g_profile_dir + "/cef-cache", cache_ec)) {
    std::filesystem::rename(g_profile_dir + "/cef-cache", cache_dir,
                            cache_ec);
    Log("PROFILE_MIGRATE",
        cache_ec ? "cef-cache->Default FAILED" : "cef-cache->Default ok");
  }
  std::filesystem::create_directories(cache_dir, cache_ec);
  CefString(&settings.root_cache_path) =
      private_cache_dir.empty() ? g_profile_dir : private_cache_dir;
  CefString(&settings.cache_path) = cache_dir;
  CefString(&settings.locale) = g_profile.Ar() ? "ar-EG" : "en-US";
  // CORE-EXT-REGISTRY-UNIFY: ترحيل extensions.txt إلى
  // سجل Chromium وتطبيق طابور الأفعال الأصلية قبل
  // CefInitialize حصرًا (Chromium يملك Preferences
  // أثناء التشغيل). خاصة: لا كتابة في بروفايل العادية.
  if (!g_opt.private_window) {
    static thread_local char ext_reg_buf[8192];
    int en = onyx_ext_registry_startup(g_profile_dir.c_str(),
                                       ext_reg_buf,
                                       sizeof(ext_reg_buf));
    if (en > 0) {
      std::string report(ext_reg_buf, en);
      size_t start = 0;
      while (start < report.size()) {
        size_t nl = report.find('\n', start);
        Log("EXT_REGISTRY",
            report.substr(start, nl == std::string::npos
                                     ? std::string::npos
                                     : nl - start));
        if (nl == std::string::npos) break;
        start = nl + 1;
      }
    } else {
      Log("EXT_REGISTRY", "startup-report-failed");
    }
  }
  if (!CefInitialize(main_args, settings, app, sandbox_info)) {
    Log("CEF_INIT", "FAILED profile-in-use-or-cef-error");  // WSKRR-02: لا مسار بروفايل
    if (!private_cache_dir.empty()) RemovePrivateTree(private_cache_dir);
    if (!g_initial_private_dir.empty())
      RemovePrivateTree(g_initial_private_dir);
    return 1;
  }
  Log("CEF_INIT", "OK state=" + g_opt.state);
  CefRunMessageLoop();
  // wave9-C: خروج فعلي قبل CefShutdown يصل خدمات
  // البروفايل (إغلاق واجهة البروفايل + عدّادات أحداث
  // الجلسة)؛ بعده قد لا يصل شيء إن علّق الإيقاف.
  LinkedCratesEvent("shutdown",
                    g_opt.private_window ? "1" : "0");
  CefShutdown();
  // CORE-EXT-PIN-POPUP: تفضيل pin غير مسجل في سياق
  // CEF Alloy (has_pref=0 سياقًا عامًا ومتصفحًا،
  // can_set=0، وتحرير الملف أثناء التشغيل يدهسه
  // Chromium عند الخروج — كلها مقاسة حيًا) فلا كتابة
  // حية ممكنة؛ النية المطابَقة فعّالة فورًا على
  // أسطحنا وتُحسم في Preferences هنا بعد تحرر
  // Chromium منها، وعند الإقلاع التالي إن مات المضيف
  // قبلها. خاصة لا تمس بروفايل العادية.
  if (!g_opt.private_window) {
    static thread_local char ext_reg_buf2[8192];
    int en = onyx_ext_pin_shutdown(g_profile_dir.c_str(),
                                       ext_reg_buf2,
                                       sizeof(ext_reg_buf2));
    if (en > 0) {
      std::string report(ext_reg_buf2, en);
      size_t start = 0;
      while (start < report.size()) {
        size_t nl = report.find('\n', start);
        Log("EXT_PIN_SHUTDOWN",
            report.substr(start, nl == std::string::npos
                                     ? std::string::npos
                                     : nl - start));
        if (nl == std::string::npos) break;
        start = nl + 1;
      }
    } else {
      Log("EXT_PIN_SHUTDOWN", "report-failed");
    }
  }
  if (!private_cache_dir.empty()) RemovePrivateTree(private_cache_dir);
  Log("EXIT", "clean blocked_total=" + std::to_string(g_blocked_total));
  return 0;
}

#ifndef _WIN32
int main(int argc, char* argv[]) {
  return OnyxHostMain(argc, argv, nullptr);
}
#else
extern "C" __declspec(dllexport) int RunWinMain(
    HINSTANCE instance, LPWSTR, int, void* sandbox_info,
    cef_version_info_t*) {
  return OnyxHostMain(__argc, __argv, sandbox_info, instance);
}
extern "C" __declspec(dllexport) int RunConsoleMain(
    int argc, char* argv[], void* sandbox_info,
    cef_version_info_t*) {
  return OnyxHostMain(argc, argv, sandbox_info,
                      GetModuleHandle(nullptr));
}
#endif
