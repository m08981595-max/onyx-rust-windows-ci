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

class PdfPrintCallback : public CefPdfPrintCallback {
 public:
  void OnPdfPrintFinished(const CefString& path, bool ok) override {
    Log("PDF_PRINT_DONE",
        std::string("ok=") + (ok ? "1" : "0") + " path=" + path.ToString());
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
    Log("PDF_TITLE", title.ToString());
  }

  void OnLoadEnd(CefRefPtr<CefBrowser> browser,
                 CefRefPtr<CefFrame> frame,
                 int http_status) override {
    if (!frame->IsMain()) return;
    Log("PDF_LOAD_END", "status=" + std::to_string(http_status) +
                            " url=" + frame->GetURL().ToString());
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
    Log("PDF_LOAD_ERROR",
        "code=" + std::to_string(static_cast<int>(error_code)) +
            " text=" + error_text.ToString() +
            " url=" + failed_url.ToString());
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
    Log("PDF_DOWNLOAD_BEGIN",
        "suggested=" + name + " url=" + item->GetURL().ToString() +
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
              " bytes=" + std::to_string(item->GetReceivedBytes()) +
              " path=" + item->GetFullPath().ToString());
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
    Log("PDF_GOTO_PAGE", target);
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
      Log("PDF_FIND_BEGIN", g_opt.find_text);
      host->Find(g_opt.find_text, true, false, false);
    }
    if (!g_opt.print_pdf_path.empty()) {
      CefPdfPrintSettings settings;
      settings.generate_tagged_pdf = true;
      settings.print_background = true;
      Log("PDF_PRINT_BEGIN", g_opt.print_pdf_path);
      host->PrintToPDF(g_opt.print_pdf_path, settings,
                       new PdfPrintCallback());
    }
    if (!g_opt.download_dir.empty()) {
      std::string url = browser->GetMainFrame()->GetURL().ToString();
      std::string base = url.substr(0, url.find('#'));
      Log("PDF_DOWNLOAD_TRIGGER", base);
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
    Log("PDF_WINDOW_SHOWN", g_opt.url);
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
