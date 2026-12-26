// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: ShellClient: سياق/طباعة/تنزيل/طلبات/رسائل عملية

#include "stage7_window.h"

static void StorePendingRedirect(uint64_t id, PendingRedirect pending) {
  std::lock_guard<std::mutex> lock(g_pending_redirect_mutex);
  if (g_pending_redirects.size() >= 256) g_pending_redirects.clear();
  g_pending_redirects[id] = std::move(pending);
}
bool TakePendingRedirect(uint64_t id, PendingRedirect* out) {
  std::lock_guard<std::mutex> lock(g_pending_redirect_mutex);
  auto it = g_pending_redirects.find(id);
  if (it == g_pending_redirects.end()) return false;
  *out = std::move(it->second);
  g_pending_redirects.erase(it);
  return true;
}

// موجة 16: رابط الطرف الأول لقرارات Shields.
// أثناء أول تحميل قد يكون رابط الإطار الرئيسي
// فارغًا بعد عند طلبات فرعية مبكرة، فكان الاحتياطي
// fp=url يجعل الطرف الثالث طرفًا أول فيفلت من
// مرشح الكوكيز وتجريد الترويسة (مقاس حيًا:
// pixel.gif بلا COOKIE_BLOCKED_SAVE/KEPT في
// تشغيلات متقطعة). Referrer الطلب الفرعي هو
// الصفحة المضمِّنة فعلًا فيُستعمل عند غياب رابط
// الإطار الرئيسي فقط، لا بديلًا عنه (iframe).
static std::string FirstPartyUrl(CefRefPtr<CefBrowser> browser,
                                 CefRefPtr<CefFrame> frame,
                                 CefRefPtr<CefRequest> request) {
  std::string url = request->GetURL().ToString();
  std::string fp = browser && browser->GetMainFrame()
                       ? browser->GetMainFrame()->GetURL().ToString()
                       : (frame ? frame->GetURL().ToString() : url);
  if (fp.empty() || fp.rfind("data:", 0) == 0 ||
      fp.rfind("about:", 0) == 0) {
    std::string referrer = request->GetReferrerURL().ToString();
    fp = referrer.rfind("http", 0) == 0 ? referrer : url;
  }
  return fp;
}

// --- تنفيذ عميل المحرك ---


// قائمة سياق الصفحة: عناصر Chromium الافتراضية (رجوع/إعادة/
// نسخ/رابط) باقية، ونضيف قسم ONYX كما Brave يضيف قسمه
// (Shields/Speedreader/ترجمة/Playlist/Leo) بلا أصول Brave.
namespace {
enum ContextId {
  kCtxShields = 29000, kCtxReader, kCtxTranslate, kCtxPlaylist,
  kCtxLeo, kCtxBookmark, kCtxSavePdf, kCtxOpenLinkTab,
  kCtxOpenLinkPrivate, kCtxCopyLink, kCtxSaveLink, kCtxOpenImageTab,
  kCtxSaveImage, kCtxCopyImage, kCtxSearchSelection, kCtxViewSource,
  kCtxInspect, kCtxSavePage,
};
}  // namespace
void ShellClient::OnBeforeContextMenu(CefRefPtr<CefBrowser>,
                                      CefRefPtr<CefFrame>,
                                      CefRefPtr<CefContextMenuParams> params,
                                      CefRefPtr<CefMenuModel> model) {
  bool ar = g_profile.Ar();
  auto t = [&](const char* a, const char* e) { return ar ? a : e; };
  // TEAM13: تسميات CEF الافتراضية إنجليزية رغم locale
  // ar-EG؛ تُترجم المعروفة منها بمعرفاتها كما Brave
  // في واجهته العربية، والأوامر نفسها بلا تغيير.
  if (ar) {
    static const std::map<int, const char*> kArLabels = {
        {100, "رجوع"},          {101, "تقدم"},
        {102, "إعادة تحميل"},   {103, "إعادة تحميل بلا ذاكرة مؤقتة"},
        {104, "إيقاف"},         {110, "تراجع"},
        {111, "إعادة"},         {112, "قص"},
        {113, "نسخ"},           {114, "لصق"},
        {115, "لصق بمطابقة النمط"}, {116, "حذف"},
        {117, "تحديد الكل"},    {130, "بحث في الصفحة"},
        {131, "طباعة"},         {132, "عرض مصدر الصفحة"},
        {205, "لا اقتراحات إملائية"},
        {206, "إضافة إلى القاموس"},
    };
    for (size_t i = 0; i < model->GetCount(); ++i) {
      auto it = kArLabels.find(model->GetCommandIdAt(i));
      if (it != kArLabels.end()) model->SetLabelAt(i, it->second);
    }
  }
  model->AddSeparator();
  std::string link = params->GetLinkUrl().ToString();
  if (!link.empty() && link.rfind("http", 0) == 0) {
    model->AddItem(kCtxOpenLinkTab,
                   t("فتح الرابط في تبويب جديد", "Open link in new tab"));
    model->AddItem(kCtxOpenLinkPrivate,
                   t("فتح الرابط في نافذة خاصة",
                     "Open link in private window"));
    model->AddItem(kCtxCopyLink, t("نسخ عنوان الرابط", "Copy link address"));
    model->AddItem(kCtxSaveLink, t("حفظ الرابط كملف", "Save link as"));
  }
  std::string source = params->GetSourceUrl().ToString();
  if (params->GetMediaType() == CM_MEDIATYPE_IMAGE &&
      source.rfind("http", 0) == 0) {
    model->AddItem(kCtxOpenImageTab,
                   t("فتح الصورة في تبويب جديد", "Open image in new tab"));
    model->AddItem(kCtxSaveImage, t("حفظ الصورة", "Save image as"));
    model->AddItem(kCtxCopyImage,
                   t("نسخ عنوان الصورة", "Copy image address"));
  }
  if (!params->GetSelectionText().ToString().empty())
    model->AddItem(kCtxSearchSelection,
                   t("بحث عن التحديد", "Search for selection"));
  model->AddItem(kCtxShields, t("الحماية لهذا الموقع", "Shields for this site"));
  model->AddItem(kCtxReader, t("وضع القراءة Speedreader", "Speedreader"));
  model->AddItem(kCtxTranslate, t("ترجمة هذه الصفحة", "Translate this page"));
  model->AddItem(kCtxPlaylist,
                 t("إضافة وسائط الصفحة إلى Playlist",
                   "Add page media to Playlist"));
  model->AddItem(kCtxLeo, t("مساعد ONYX: استعمال هذه الصفحة سياقًا",
                            "ONYX assistant: use this page as context"));
  model->AddSeparator();
  model->AddItem(kCtxBookmark, t("إضافة إشارة لهذه الصفحة",
                                 "Bookmark this page"));
  model->AddItem(kCtxSavePdf, t("حفظ كـPDF", "Save as PDF"));
  model->AddItem(kCtxSavePage, t("حفظ الصفحة HTML", "Save page as HTML"));
  model->AddSeparator();
  model->AddItem(kCtxViewSource, t("مصدر الصفحة", "View page source"));
  model->AddItem(kCtxInspect, t("فحص العنصر", "Inspect"));
}

// TEAM13: قائمة سياق الويب لم تعد قائمة CEF الأصلية
// البيضاء؛ تُعرض overlay داكنة بهوية ONYX عند نقطة
// النقر بنفس النموذج (افتراضي Chromium + قسم ONYX
// من OnBeforeContextMenu) وكل حالاته وفرعياته.
// الاختيار يعود عبر callback فينفذ المحرك الأمر
// الافتراضي أو يصل أمرنا OnContextMenuCommand.
bool ShellClient::RunContextMenu(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame>,
    CefRefPtr<CefContextMenuParams> params, CefRefPtr<CefMenuModel> model,
    CefRefPtr<CefRunContextMenuCallback> callback) {
  if (!shell_ || !model || model->GetCount() == 0) return false;
  shell_->menus().ShowContextMenu(model, browser ? browser->GetIdentifier() : -1,
                          params->GetXCoord(), params->GetYCoord(),
                          callback);
  return true;
}
bool ShellClient::OnContextMenuCommand(CefRefPtr<CefBrowser> browser,
                                       CefRefPtr<CefFrame>,
                                       CefRefPtr<CefContextMenuParams> params,
                                       int command_id, cef_event_flags_t) {
  switch (command_id) {
    case kCtxShields: shell_->menus().ShowShieldsPanel(); return true;
    case kCtxReader: shell_->fetch().ExtractActivePage("reader", "reader"); return true;
    case kCtxTranslate:
      shell_->fetch().ExtractActivePage("translate-page", "translate");
      return true;
    case kCtxPlaylist:
      shell_->fetch().ExtractActivePage("playlist-detect", "playlist");
      return true;
    case kCtxLeo:
      shell_->fetch().ExtractActivePage("leo-context", "leo");
      return true;
    case kCtxBookmark: shell_->history().AddBookmarkForActive(); return true;
    case kCtxSavePdf: shell_->page().PrintActive(true); return true;
    case kCtxOpenLinkTab: {
      std::string link = params->GetLinkUrl().ToString();
      if (link.rfind("http", 0) == 0) shell_->tabs().OpenTab(link, false);
      return true;
    }
    case kCtxOpenLinkPrivate: {
      std::string link = params->GetLinkUrl().ToString();
      if (link.rfind("http", 0) == 0) {
        auto* priv = new ShellWindow(true, {{link, "", false, false}});
        priv->Create();
        Log("PRIVATE_WINDOW", "opened-link");
      }
      return true;
    }
    case kCtxCopyLink:
      shell_->page().CopyTextViaPage(params->GetLinkUrl().ToString());
      return true;
    case kCtxSaveLink: {
      std::string link = params->GetLinkUrl().ToString();
      if (link.rfind("http", 0) == 0) browser->GetHost()->StartDownload(link);
      return true;
    }
    case kCtxOpenImageTab: {
      std::string source = params->GetSourceUrl().ToString();
      if (source.rfind("http", 0) == 0) shell_->tabs().OpenTab(source, false);
      return true;
    }
    case kCtxSaveImage: {
      std::string source = params->GetSourceUrl().ToString();
      if (source.rfind("http", 0) == 0)
        browser->GetHost()->StartDownload(source);
      return true;
    }
    case kCtxCopyImage:
      shell_->page().CopyTextViaPage(params->GetSourceUrl().ToString());
      return true;
    case kCtxSearchSelection:
      shell_->page().SearchSelection(params->GetSelectionText().ToString());
      return true;
    case kCtxSavePage: shell_->page().SavePageHtml(); return true;
    case kCtxViewSource: {
      std::string page = params->GetPageUrl().ToString();
      if (page.rfind("http", 0) == 0) shell_->tabs().OpenTab("view-source:" + page);
      return true;
    }
    case kCtxInspect: shell_->page().OpenDevTools(); return true;
    default: return false;
  }
}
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
  shell_->menus().ShowPermissionPrompt(origin, requested_permissions, callback);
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
void ShellClient::OnFindResult(CefRefPtr<CefBrowser> browser, int,
                               int count, const CefRect&,
                               int active_ordinal, bool final_update) {
  if (!browser) return;
  shell_->page().NoteFindResult(browser->GetIdentifier(), count,
                         active_ordinal, final_update);
}

// TEAM15-HOST: حوار طباعة نظام حقيقي على Linux.
// CEF Alloy لا يعرض حوارًا افتراضيًا (CefPrintHandler
// للعميل على Linux بنص الترويسة): العميل يعرض
// الحوار ويرسل المهمة. هنا GtkPrintUnixDialog
// النظامي نفسه عبر dlopen (سابقة X11 في هذا الملف،
// بلا ربط بناء ولا ترويسات GTK) وإرسال CUPS عبر
// dlopen أو نسخ لملف عند اختيار Print to File
// بوجهة output-uri من الحوار نفسه. غياب GTK/CUPS
// إلغاء مسجل بعيب صريح لا صمت. حدود: حوار Windows
// في مضيف WebView2 لا هنا؛ معاينة/عدد صفحات في
// الورقة من قدرات GTK اليدوية المعلنة أدناه فقط؛
// إعدادات متقدمة خاصة بطابعة (PPD) يمررها CUPS
// بافتراضاته لا من هذا المضيف.
struct SystemPrintChoice {
  std::string printer;
  std::string output_uri;
  int copies = 1;
  bool collate = false;
  bool reverse = false;
  std::string page_ranges;  // صيغة CUPS "1-3,5"
};
static SystemPrintChoice g_system_print_choice;
static void* DlSym(void* lib, const char* name) {
  return lib ? dlsym(lib, name) : nullptr;
}
void ShellClient::OnPrintStart(CefRefPtr<CefBrowser>) {
  Log("PRINT_START", "");
}
void ShellClient::OnPrintSettings(CefRefPtr<CefBrowser>,
                                  CefRefPtr<CefPrintSettings> settings,
                                  bool get_defaults) {
  if (!get_defaults || !settings || !settings->IsValid()) return;
  // افتراضات A4 طولي 300dpi هوامش 10mm كمسار
  // PrintToPDF، يعدّلها حوار النظام عند الاختيار.
  const int dpi = 300;
  auto mm = [dpi](double v) {
    return static_cast<int>(v / 25.4 * dpi);
  };
  settings->SetOrientation(false);
  settings->SetPrinterPrintableArea(
      CefSize(mm(210), mm(297)),
      CefRect(mm(10), mm(10), mm(190), mm(277)), false);
  settings->SetDPI(dpi);
  settings->SetCopies(1);
  settings->SetCollate(false);
  settings->SetColorModel(COLOR_MODEL_COLOR);
  settings->SetDuplexMode(DUPLEX_MODE_SIMPLEX);
}
bool ShellClient::OnPrintDialog(CefRefPtr<CefBrowser> browser,
                                bool has_selection,
                                CefRefPtr<CefPrintDialogCallback> callback) {
  // الحوار في مهمة UI تالية: إرجاع true يعني سيُعرض،
  // والنداء الراجع يُنفذ عند إغلاقه كما عقد CEF.
  CefPostTask(TID_UI, base::BindOnce(
                          [](CefRefPtr<CefBrowser> browser,
                             bool has_selection,
                             CefRefPtr<CefPrintDialogCallback> callback) {
    using GtkInitCheck = int (*)(int*, char***);
    using GtkPrintUnixDialogNew = void* (*)(const char*, void*);
    using GtkDialogRun = int (*)(void*);
    using GtkWidgetDestroy = void (*)(void*);
    using GtkGetSelectedPrinter = void* (*)(void*);
    using GtkPrinterGetName = const char* (*)(void*);
    using GtkGetSettings = void* (*)(void*);
    using GtkGetPageSetup = void* (*)(void*);
    using GtkSetHasSelection = void (*)(void*, int);
    using GtkSetManualCapabilities = void (*)(void*, int);
    using GtkSettingsGetInt = int (*)(void*);
    using GtkSettingsGetBool = int (*)(void*);
    using GtkSettingsGet = const char* (*)(void*, const char*);
    using GtkSettingsGetPageRanges = void* (*)(void*, int*);
    using GtkPageSetupGetDouble = double (*)(void*, int);
    using GFree = void (*)(void*);
    void* gtk = dlopen("libgtk-3.so.0", RTLD_LAZY);
    void* glib = dlopen("libglib-2.0.so.0", RTLD_LAZY);
    auto gtk_init_check =
        reinterpret_cast<GtkInitCheck>(DlSym(gtk, "gtk_init_check"));
    auto dialog_new = reinterpret_cast<GtkPrintUnixDialogNew>(
        DlSym(gtk, "gtk_print_unix_dialog_new"));
    auto dialog_run =
        reinterpret_cast<GtkDialogRun>(DlSym(gtk, "gtk_dialog_run"));
    if (!gtk || !gtk_init_check || !dialog_new || !dialog_run ||
        !gtk_init_check(nullptr, nullptr)) {
      Log("PRINT_DIALOG",
          "defect-system-print-dialog-unavailable gtk=missing");
      callback->Cancel();
      return;
    }
    void* dialog = dialog_new("Print", nullptr);
    if (!dialog) {
      Log("PRINT_DIALOG",
          "defect-system-print-dialog-unavailable dialog=null");
      callback->Cancel();
      return;
    }
    if (auto set_sel = reinterpret_cast<GtkSetHasSelection>(
            DlSym(gtk, "gtk_print_unix_dialog_set_has_selection")))
      set_sel(dialog, has_selection ? 1 : 0);
    if (auto set_caps = reinterpret_cast<GtkSetManualCapabilities>(
            DlSym(gtk,
                  "gtk_print_unix_dialog_set_manual_capabilities")))
      // PAGE_SET|COPIES|COLLATE|REVERSE|GENERATE_PDF
      set_caps(dialog, (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) |
                           (1 << 5));
    Log("PRINT_DIALOG", "system-dialog-opening gtk=GtkPrintUnixDialog");
    // إظهار وتركيز صريح قبل الحلقة المتداخلة: بلا
    // مدير نوافذ (Xvfb) يبقى التركيز للمتصفح فلا
    // يصل Esc للحوار (مقاس)؛ على سطح مكتب حقيقي
    // present هو سلوك الحوار النظامي المتوقع.
    if (auto show = reinterpret_cast<GtkWidgetDestroy>(
            DlSym(gtk, "gtk_widget_show")))
      show(dialog);
    if (auto present = reinterpret_cast<GtkWidgetDestroy>(
            DlSym(gtk, "gtk_window_present")))
      present(dialog);
    if (auto grab = reinterpret_cast<GtkWidgetDestroy>(
            DlSym(gtk, "gtk_widget_grab_focus")))
      grab(dialog);
    int response = dialog_run(dialog);  // GTK_RESPONSE_OK=-5
    if (response != -5) {
      Log("PRINT_DIALOG",
          "system-dialog-cancelled response=" +
              std::to_string(response));
      if (auto destroy = reinterpret_cast<GtkWidgetDestroy>(
              DlSym(gtk, "gtk_widget_destroy")))
        destroy(dialog);
      callback->Cancel();
      return;
    }
    SystemPrintChoice choice;
    void* printer = nullptr;
    if (auto get_printer = reinterpret_cast<GtkGetSelectedPrinter>(
            DlSym(gtk, "gtk_print_unix_dialog_get_selected_printer")))
      printer = get_printer(dialog);
    if (printer) {
      if (auto get_name = reinterpret_cast<GtkPrinterGetName>(
              DlSym(gtk, "gtk_printer_get_name")))
        if (const char* name = get_name(printer)) choice.printer = name;
    }
    void* gtk_settings = nullptr;
    void* page_setup = nullptr;
    if (auto get_settings = reinterpret_cast<GtkGetSettings>(
            DlSym(gtk, "gtk_print_unix_dialog_get_settings")))
      gtk_settings = get_settings(dialog);
    if (auto get_setup = reinterpret_cast<GtkGetPageSetup>(
            DlSym(gtk, "gtk_print_unix_dialog_get_page_setup")))
      page_setup = get_setup(dialog);
    int orientation = 0, print_pages = 0;
    bool use_color = true;
    CefPrintSettings::PageRangeList ranges;
    if (gtk_settings) {
      auto get_int = [&](const char* name, int fallback) {
        auto fn = reinterpret_cast<GtkSettingsGetInt>(DlSym(gtk, name));
        return fn ? fn(gtk_settings) : fallback;
      };
      choice.copies = std::max(1, get_int("gtk_print_settings_get_n_copies", 1));
      choice.collate = get_int("gtk_print_settings_get_collate", 0) != 0;
      choice.reverse = get_int("gtk_print_settings_get_reverse", 0) != 0;
      orientation = get_int("gtk_print_settings_get_orientation", 0);
      print_pages = get_int("gtk_print_settings_get_print_pages", 0);
      use_color = get_int("gtk_print_settings_get_use_color", 1) != 0;
      if (auto get = reinterpret_cast<GtkSettingsGet>(
              DlSym(gtk, "gtk_print_settings_get")))
        if (const char* uri = get(gtk_settings, "output-uri"))
          choice.output_uri = uri;
      if (print_pages == 2) {  // GTK_PRINT_PAGES_RANGES
        if (auto get_ranges =
                reinterpret_cast<GtkSettingsGetPageRanges>(
                    DlSym(gtk,
                          "gtk_print_settings_get_page_ranges"))) {
          int num = 0;
          auto* raw = static_cast<int*>(get_ranges(gtk_settings, &num));
          for (int i = 0; raw && i < num; ++i) {
            int from = raw[i * 2] + 1, to = raw[i * 2 + 1] + 1;
            ranges.push_back(CefRange(static_cast<uint32_t>(from),
                                      static_cast<uint32_t>(to)));
            if (!choice.page_ranges.empty()) choice.page_ranges += ",";
            choice.page_ranges += std::to_string(from);
            if (to != from)
              choice.page_ranges += "-" + std::to_string(to);
          }
          if (raw) {
            if (auto g_free =
                    reinterpret_cast<GFree>(DlSym(glib, "g_free")))
              g_free(raw);
          }
        }
      }
    }
    double paper_w_mm = 210, paper_h_mm = 297;
    double margin_l = 10, margin_t = 10, margin_r = 10, margin_b = 10;
    if (page_setup) {
      auto get_double = [&](const char* name, double fallback) {
        auto fn =
            reinterpret_cast<GtkPageSetupGetDouble>(DlSym(gtk, name));
        return fn ? fn(page_setup, 3 /*GTK_UNIT_MM*/) : fallback;
      };
      paper_w_mm = get_double("gtk_page_setup_get_paper_width", paper_w_mm);
      paper_h_mm = get_double("gtk_page_setup_get_paper_height", paper_h_mm);
      margin_l = get_double("gtk_page_setup_get_left_margin", margin_l);
      margin_t = get_double("gtk_page_setup_get_top_margin", margin_t);
      margin_r = get_double("gtk_page_setup_get_right_margin", margin_r);
      margin_b = get_double("gtk_page_setup_get_bottom_margin", margin_b);
    }
    if (auto destroy = reinterpret_cast<GtkWidgetDestroy>(
            DlSym(gtk, "gtk_widget_destroy")))
      destroy(dialog);
    g_system_print_choice = choice;
    auto settings = CefPrintSettings::Create();
    const int dpi = 300;
    auto mm = [dpi](double v) {
      return static_cast<int>(v / 25.4 * dpi);
    };
    bool landscape = orientation == 1 || orientation == 3;
    settings->SetOrientation(landscape);
    settings->SetPrinterPrintableArea(
        CefSize(mm(paper_w_mm), mm(paper_h_mm)),
        CefRect(mm(margin_l), mm(margin_t),
                mm(std::max(1.0, paper_w_mm - margin_l - margin_r)),
                mm(std::max(1.0, paper_h_mm - margin_t - margin_b))),
        false);
    settings->SetDeviceName(choice.printer);
    settings->SetDPI(dpi);
    settings->SetCopies(choice.copies);
    settings->SetCollate(choice.collate);
    settings->SetColorModel(use_color ? COLOR_MODEL_COLOR
                                      : COLOR_MODEL_GRAY);
    settings->SetDuplexMode(DUPLEX_MODE_SIMPLEX);
    if (!ranges.empty()) settings->SetPageRanges(ranges);
    settings->SetSelectionOnly(print_pages == 3);
    Log("PRINT_DIALOG",
        "system-dialog-accepted printer=" +
            (choice.printer.empty() ? std::string("(none)")
                                    : choice.printer) +
            " copies=" + std::to_string(choice.copies) +
            " output_uri=" +
            (choice.output_uri.empty() ? std::string("(none)")
                                       : choice.output_uri));
    (void)browser;
    callback->Continue(settings);
                          },
                          browser, has_selection, callback));
  return true;
}
bool ShellClient::OnPrintJob(CefRefPtr<CefBrowser>,
                             const CefString& document_name,
                             const CefString& pdf_file_path,
                             CefRefPtr<CefPrintJobCallback> callback) {
  std::string pdf_path = pdf_file_path.ToString();
  const SystemPrintChoice& choice = g_system_print_choice;
  // Print to File بوجهة من الحوار نفسه: نسخ PDF
  // الذي ولّده CEF لوجهة المستخدم حرفيًا.
  if (choice.output_uri.rfind("file://", 0) == 0) {
    std::string dest = onyx::UrlDecode(choice.output_uri.substr(7));
    if (dest.rfind("localhost/", 0) == 0) dest = dest.substr(9);
    std::error_code ec;
    std::filesystem::path dest_path(dest);
    if (dest_path.has_parent_path())
      std::filesystem::create_directories(dest_path.parent_path(), ec);
    bool ok = std::filesystem::copy_file(
        pdf_path, dest_path,
        std::filesystem::copy_options::overwrite_existing, ec);
    if (!ok) {
      Log("PRINT_JOB",
          "defect-system-print-to-file-failed dest=" + dest);
      return false;
    }
    auto bytes = std::filesystem::file_size(dest_path, ec);
    Log("PRINT_JOB",
        "system-print-to-file dest=" + dest +
            " bytes=" + std::to_string(static_cast<long long>(bytes)));
    callback->Continue();
    return true;
  }
  if (choice.printer.empty()) {
    Log("PRINT_JOB", "defect-system-print-no-printer-selected");
    return false;
  }
  // طابعة حقيقية: CUPS عبر dlopen، خيارات الحوار
  // (نسخ/تجميع/عكس/نطاقات) تمر كما اختارها المستخدم.
  void* cups = dlopen("libcups.so.2", RTLD_LAZY);
  struct CupsOption {
    const char* name;
    const char* value;
  };
  using CupsPrintFile = int (*)(const char*, const char*, const char*,
                                int, CupsOption*);
  auto cups_print_file = reinterpret_cast<CupsPrintFile>(
      DlSym(cups, "cupsPrintFile"));
  if (!cups || !cups_print_file) {
    Log("PRINT_JOB", "defect-system-print-cups-unavailable printer=" +
                         choice.printer);
    return false;
  }
  std::string copies = std::to_string(choice.copies);
  std::vector<CupsOption> options;
  options.push_back({"copies", copies.c_str()});
  options.push_back({"collate", choice.collate ? "true" : "false"});
  if (choice.reverse) options.push_back({"outputorder", "reverse"});
  if (!choice.page_ranges.empty())
    options.push_back({"page-ranges", choice.page_ranges.c_str()});
  std::string title = document_name.ToString().substr(0, 120);
  int job = cups_print_file(choice.printer.c_str(), pdf_path.c_str(),
                            title.empty() ? "ONYX RUST" : title.c_str(),
                            static_cast<int>(options.size()),
                            options.data());
  if (job <= 0) {
    Log("PRINT_JOB",
        "defect-system-print-cups-failed printer=" + choice.printer);
    return false;
  }
  Log("PRINT_JOB", "system-print-cups printer=" + choice.printer +
                       " job=" + std::to_string(job));
  callback->Continue();
  return true;
}
void ShellClient::OnPrintReset(CefRefPtr<CefBrowser>) {
  Log("PRINT_RESET", "");
}
CefSize ShellClient::GetPdfPaperSize(CefRefPtr<CefBrowser>,
                                     int device_units_per_inch) {
  // A4: 210x297mm كما pdf_host.cc.
  return CefSize(static_cast<int>(210.0 / 25.4 * device_units_per_inch),
                 static_cast<int>(297.0 / 25.4 * device_units_per_inch));
}

namespace {
// Wave19: تقدم/بدء التنزيل يدفع حالة الكروم (فتح تلقائي
// للوحة وأيقونة التولبار) ويحدّث اللوحة المفتوحة حيًا؛
// قبلها كانت الحالة تُدفع عند تحديث كروم فقط فلا فتح
// ولا تحديث أثناء التنزيل.
void PushDownloadUi(CefRefPtr<ShellWindow> shell) {
  CefPostTask(TID_UI, base::BindOnce(
                          [](CefRefPtr<ShellWindow> sh) {
                            sh->chrome().PushChromeState();
                            sh->downloads().RefreshDownloadsPanel();
                          },
                          shell));
}
}  // namespace
// REL-009: محاولات إعادة فحص بوابة إتمام لكل تنزيل.
static std::map<uint32_t, int> g_gate_retries;
bool ShellClient::OnBeforeDownload(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefDownloadItem> item,
    const CefString& suggested_name,
    CefRefPtr<CefBeforeDownloadCallback> callback) {
  // TEAM14-INTEGRATION (TEAM14-PDF §5-6): تنزيل
  // أصل PDF (زر العارض/attachment/وضع التنزيل) يمر
  // ببوابة فعل Rust قبل Continue — DRM بلا ترخيص
  // (علم التبويب؛ لا إشارة DRM بعد) ومخطط محظور
  // ومدخل فاسد تغلق هنا، واسم آمن/حجر تهديد قائمان
  // بعدها كما كانا. إرجاع false في Alloy إلغاء.
  {
    std::string dl_mime = item->GetMimeType().ToString();
    for (auto& c : dl_mime)
      c = std::tolower(static_cast<unsigned char>(c));
    dl_mime = dl_mime.substr(0, dl_mime.find(';'));
    if (dl_mime == "application/pdf" || dl_mime == "text/pdf") {
      std::string dl_url = item->GetURL().ToString();
      int drm = browser && shell_->page().PdfDrmUnlicensed(
                               browser->GetIdentifier())
                    ? 1
                    : 0;
      int gate = onyx_pdf_decide_action(2, dl_url.c_str(), drm);
      Log("PDF_DOWNLOAD_GATE",
          "code=" + std::to_string(gate) + " drm=" +
              std::to_string(drm) + " " + SafeUrlForLog(dl_url));
      if (gate != 0) {
        Log("PDF_DOWNLOAD_BLOCKED",
            "code=" + std::to_string(gate) +
                (gate == 4
                     ? " defect-pdf-drm-unlicensed-fail-closed"
                     : " defect-pdf-download-gate-fail-closed"));
        return false;
      }
    }
  }
  std::string dir = shell_->downloads().DownloadDir();
  std::error_code ec;
  std::filesystem::create_directories(dir, ec);
  char name_buf[1024];
  int nn = onyx_safe_download_name(suggested_name.ToString().c_str(),
                                   item->GetURL().ToString().c_str(),
                                   dir.c_str(), name_buf, sizeof(name_buf));
  std::string name = nn > 0 ? std::string(name_buf, nn) : "download";
  std::string path = dir + "/" + name;
  // معرّف سجل فريد، لا معرّف CEF المتكرر (S6-08).
  uint32_t id = RecordIdForDownload(shell_->DataDir(), item->GetId(),
                                    item->GetURL().ToString());
  // H2/H5: تبويب مصدر التنزيل لا يُعلَّق حتى ينتهي.
  if (browser && g_counted_downloads.insert(id).second)
    shell_->lifecycle().NoteDownloadActivity(browser->GetIdentifier(), +1);
  if (onyx_is_dangerous_file(name.c_str())) {
    // تحذير قبل الحفظ (S45-03): لا حفظ حتى تأكيد صريح
    // من صفحة التنزيلات؛ السجل الحي يظهره معلّقًا.
    g_pending_downloads[id] = {callback, path, shell_->DataDir()};
    UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(),
                         name, 0, item->GetTotalBytes(), "pending-danger");
    Log("DOWNLOAD_DANGEROUS_HELD",
        "id=" + std::to_string(id));  // WSKR-05: لا اسم/مسار
    // TEAM9: تنزيل خطير بلا مصدر حكم = تحذير Unknown
    // معلّق في صفحة الأسطح، لا آمن أبدًا.
    std::string subject = item->GetURL().ToString();
    subject = subject.substr(0, subject.find('?'));
    HostSurfaceEvent("threat", subject + "\t\t999");
    PushDownloadUi(shell_);
    return true;
  }
  UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(), name,
                       0, item->GetTotalBytes(), "in_progress");
  // لا query في السجل (قد تحمل رمز تنزيل) كما بقية الأسطح.
  // WSKR-05: معرف ورابط آمن وحجم فقط، لا مسار
  // تنزيل محلي ولا اسم ملف في السجل.
  Log("DOWNLOAD_START",
      "id=" + std::to_string(id) + " " +
          SafeUrlForLog(item->GetURL().ToString()) +
          " bytes=" + std::to_string(item->GetTotalBytes()) +
          (shell_->IsPrivate() ? " private" : ""));
  PushDownloadUi(shell_);
  callback->Continue(path, g_profile.ask_download_path &&
                               !shell_->IsPrivate());
  return true;
}
void ShellClient::OnDownloadUpdated(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefDownloadItem> item,
    CefRefPtr<CefDownloadItemCallback> callback) {
  uint32_t id = RecordIdForDownload(shell_->DataDir(), item->GetId(),
                                    item->GetURL().ToString());
  if (callback) g_download_callbacks[id] = {callback, shell_->DataDir()};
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
      if (gate == 5) Log("IPTC_STRIPPED", "id=" + std::to_string(id));
      if (gate == 6)
        Log("IPTC_STRIP_NOOP_OR_FAILED",
            "id=" + std::to_string(id));
      // TEAM11: حكم تهديد محلي بمحتوى الملف المكتمل
      // وقائمة البروفايل؛ حجب = حجر بإعادة تسمية لا
      // حذف، وغيره ليس «آمن» (لا مصدر سحابي بعد).
      if (!full.empty()) {
        std::string subject = item->GetURL().ToString();
        subject = subject.substr(0, subject.find('?'));
        auto threat = GateBoundaryEvent(
            "threat-file", shell_->DataDir() + "\t" + shell_->downloads().DownloadDir() +
                               "\t" + subject + "\t" + base + "\t" + full);
        if (threat["action"] == "blocked-quarantined" ||
            threat["action"] == "blocked-quarantine-failed")
          state = "blocked";
      }
    } else {
      state = "in_progress";
      Log("DOWNLOAD_COMPLETION_BLOCKED",
          std::to_string(id) + " gate=" + std::to_string(gate));
      // REL-009: بوابة 2/3 (تجريد جارٍ/الأعلى غير جاهز)
      // لا يعيد CEF بعدها حدث إتمام؛ بلا إعادة فحص يبقى
      // السجل in_progress للأبد. إعادة مجدولة محدودة
      // لنفس التحديث، وبعدها interrupted صريح لا إتمام وهمي.
      int& tries = g_gate_retries[id];
      if (tries < 20) {
        ++tries;
        CefRefPtr<ShellClient> self(this);
        CefPostDelayedTask(
            TID_UI,
            base::BindOnce(
                [](CefRefPtr<ShellClient> c, CefRefPtr<CefBrowser> b,
                   CefRefPtr<CefDownloadItem> i,
                   CefRefPtr<CefDownloadItemCallback> cb) {
                  c->OnDownloadUpdated(b, i, cb);
                },
                self, browser, item, callback),
            500);
      } else {
        g_gate_retries.erase(id);
        state = "interrupted";
        Log("DOWNLOAD_COMPLETION_GIVEUP", std::to_string(id));
      }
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
  // REL-009: blocked (حجر تهديد) حالة نهائية كالإتمام
  // والإلغاء؛ قبلها كان callback وحجز الاسم وحارس
  // التعليق يتسربون ولا يُسجل DOWNLOAD_DONE.
  bool final_state = state == "complete" || state == "canceled" ||
                     state == "blocked";
  // REL-009: CEF قد يبلغ received=0 عند إلغاء/انقطاع؛
  // بايتات السجل لا تتراجع أبدًا (REL-007 bytes=0).
  int64_t received = std::max<int64_t>(item->GetReceivedBytes(), last.first);
  if (final_state || last.second != state ||
      received - last.first >= 65536) {
    UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(),
                         base, received, item->GetTotalBytes(), state);
    last = {received, state};
  }
  PushDownloadUi(shell_);
  Log("DOWNLOAD_PROGRESS",
      std::to_string(id) + " " + std::to_string(received) + "/" +
          std::to_string(item->GetTotalBytes()) + " " + state);
  // H2/H5: تقدم التنزيل نشاط تبويبه؛ حالة نهائية أو
  // انقطاع/إيقاف تحرر حارس التعليق مرة واحدة فقط.
  if (browser) {
    bool release = final_state || state == "interrupted";
    if (release && g_counted_downloads.erase(id) > 0)
      shell_->lifecycle().NoteDownloadActivity(browser->GetIdentifier(), -1);
    else if (!release)
      shell_->lifecycle().NoteDownloadActivity(browser->GetIdentifier(), 0);
  }
  if (final_state) {
    Log("DOWNLOAD_DONE",  // WSKR-05: لا مسار كامل
        state + " id=" + std::to_string(id) +
            " bytes=" + std::to_string(received));
    g_download_callbacks.erase(id);
    last_written.erase(id);
    g_gate_retries.erase(id);
    // SOAK-01: تحرير حجز الاسم عند الحالة النهائية.
    onyx_release_download_name(shell_->downloads().DownloadDir().c_str(), base.c_str());
    ForgetDownloadMapping(shell_->DataDir(), id);
  }
}
// موجة 15ب: مرشح الكوكيز بقرار Rust نفسه كما كان
// (وجوده = تجريد/منع إرسال)، لكن الحفظ يُحسم الآن
// لكل كوكي بفلتر Set-Cookie على ترويسات الرد
// (ShieldsCookieFilter) والمسقَط يُسجَّل في لوحة
// الموقع. إعدادات الموقع من بروفايل النافذة نفسها
// (خاصة من بروفايلها، لا g_profile العادية).
CefRefPtr<CefCookieAccessFilter> ShellClient::GetCookieAccessFilter(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
    CefRefPtr<CefRequest> request) {
  // HARD-05: جلب favicon بلا كوكيز النافذة إطلاقًا.
  if (request->GetResourceType() == RT_FAVICON)
    return new ShieldsCookieFilter(1, "", "", true, nullptr);
  std::string url = request->GetURL().ToString();
  if (url.rfind("http", 0) != 0) return nullptr;
  std::string fp = FirstPartyUrl(browser, frame, request);
  std::string host = onyx::HostOf(fp);
  onyx::SiteShields site = shell_->fetch().SiteShieldsFor(host);
  int strip = onyx_strip_cookie(url.c_str(), fp.c_str(), site.cookies);
  // موجة 16: تشخيص قرار مرشح الكوكيز عند الطلب فقط
  // (ONYX_COOKIE_DEBUG=1) فلا إغراق سجل في التصفح.
  static const bool cookie_debug =
      std::getenv("ONYX_COOKIE_DEBUG") != nullptr;
  if (cookie_debug)
    Log("COOKIE_FILTER_DECISION",
        SafeUrlForLog(url) + " fp=" + SafeUrlForLog(fp) +
            " enabled=" + std::to_string(site.enabled ? 1 : 0) +
            " mode=" + std::to_string(site.cookies) +
            " strip=" + std::to_string(strip));
  if (!site.enabled || strip != 1) return nullptr;
  CefRefPtr<ShellWindow> shell(shell_);
  auto on_save_drop = [shell, host](const std::string& cookie_name) {
    // خيط IO هنا؛ تسجيل اللوحة على خيط UI.
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> sh, std::string h,
                               std::string name) {
                              sh->fetch().NotePanelDecision(h, name, 3);
                            },
                            shell, host, cookie_name));
  };
  return new ShieldsCookieFilter(site.cookies, fp, host, false,
                                 on_save_drop);
}
CefRefPtr<CefResponseFilter> ShellClient::GetResourceResponseFilter(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame>,
    CefRefPtr<CefRequest> request, CefRefPtr<CefResponse> response) {
  // TEAM15-HOST/TEAM16: سكربت عامل مشترك يُسبق
  // بحارس websocket/fetch/XHR (انظر
  // SharedWorkerGuardFilter) حين
  // Shields موقع طرفه الأول مفعلة والاستجابة سكربت
  // ناجح http/https. ترميز UTF-16/32 معلنًا في
  // الترويسة يمنع السبق بسجل عيب (BOM يفحصه
  // المرشح نفسه أيضًا). Shields مطفأة: لا سبق
  // أصلًا كحارس العامل المخصص.
  if (request->GetResourceType() == RT_SHARED_WORKER) {
    std::string sw_url = request->GetURL().ToString();
    int status = response ? response->GetStatus() : 0;
    std::string sw_mime =
        response ? response->GetMimeType().ToString() : "";
    for (auto& c : sw_mime)
      c = std::tolower(static_cast<unsigned char>(c));
    bool js_mime = sw_mime.empty() ||
                   sw_mime.find("javascript") != std::string::npos ||
                   sw_mime.find("ecmascript") != std::string::npos;
    std::string charset;
    if (response) {
      CefResponse::HeaderMap headers;
      response->GetHeaderMap(headers);
      for (auto& kv : headers) {
        std::string name = kv.first.ToString();
        for (auto& c : name)
          if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
        if (name == "content-type") {
          std::string value = kv.second.ToString();
          for (auto& c : value)
            c = std::tolower(static_cast<unsigned char>(c));
          size_t cs = value.find("charset=");
          if (cs != std::string::npos)
            charset = value.substr(cs + 8);
        }
      }
    }
    if ((sw_url.rfind("http://", 0) != 0 &&
         sw_url.rfind("https://", 0) != 0) ||
        status < 200 || status >= 300 || !js_mime)
      return nullptr;
    if (charset.find("utf-16") != std::string::npos ||
        charset.find("utf-32") != std::string::npos ||
        charset.find("ucs-") != std::string::npos) {
      Log("SHARED_WORKER_GUARD_SKIPPED",
          "defect-shared-worker-utf16-script-unguarded " +
              SafeUrlForLog(sw_url));
      return nullptr;
    }
    std::string fp = browser && browser->GetMainFrame()
                         ? browser->GetMainFrame()->GetURL().ToString()
                         : "";
    if (fp.rfind("http", 0) != 0) fp = sw_url;
    if (!shell_->fetch().SiteShieldsFor(onyx::HostOf(fp)).enabled) {
      Log("SHARED_WORKER_GUARD_SKIPPED",
          SafeUrlForLog(sw_url) + " shields=off");
      return nullptr;
    }
    std::string token = EnsureWsDecideToken(shell_->DataDir());
    Log("SHARED_WORKER_SCRIPT",
        SafeUrlForLog(sw_url) + " fp=" + onyx::HostOf(fp) +
            " browser=" +
            std::to_string(browser ? browser->GetIdentifier() : 0));
    return new SharedWorkerGuardFilter(
        SharedWorkerGuardPrelude(token));
  }
  if (request->GetResourceType() != RT_MAIN_FRAME) return nullptr;
  std::string url = request->GetURL().ToString();
  std::string mime = response ? response->GetMimeType().ToString() : "";
  // TEAM14-INTEGRATION (TEAM14-PDF §5-4): هنا يعرف
  // المضيف نوع محتوى استجابة الإطار الرئيسي فعلًا،
  // فيحسم قرار Rust بـMIME وContent-Disposition
  // وإعداد البروفايل لا بالامتداد. 0 عارض (يُسجَّل
  // PDF_VIEWER عند LoadEnded)، 1 تنزيل كما يفعل
  // المحرك بالتفضيل/attachment، 3 ليست PDF مسار
  // عادي، و2/-1 فشل مغلق بمرشح يخطئ فلا محتوى
  // يصل عارضًا ولا تنزيلًا صامتًا. خيط IO: حالة
  // التبويب تُرحَّل لخيط UI.
  if (browser && response) {
    std::string disposition;
    CefResponse::HeaderMap headers;
    response->GetHeaderMap(headers);
    for (auto& kv : headers) {
      std::string name = kv.first.ToString();
      for (auto& c : name)
        if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
      if (name == "content-disposition")
        disposition = kv.second.ToString();
    }
    int code = onyx_pdf_decide_response(shell_->DataDir().c_str(),
                                        url.c_str(), mime.c_str(),
                                        disposition.c_str());
    std::string mime_lower = mime;
    for (auto& c : mime_lower)
      c = std::tolower(static_cast<unsigned char>(c));
    mime_lower = mime_lower.substr(0, mime_lower.find(';'));
    bool pdf_mime = mime_lower == "application/pdf" ||
                    mime_lower == "text/pdf";
    if (pdf_mime || code == 2 || code == -1)
      Log("PDF_DECISION",
          "code=" + std::to_string(code) + " mime=" + mime_lower +
              " attachment=" +
              (disposition.find("attachment") != std::string::npos
                   ? "1"
                   : "0") +
              " " + SafeUrlForLog(url));
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, int id,
                               std::string u, int c) {
                              shell->page().NotePdfDecision(id, u, c);
                            },
                            CefRefPtr<ShellWindow>(shell_),
                            browser->GetIdentifier(), url, code));
    // TEAM16-RECORDING: مرشح حجب PDF لنوع PDF وحده.
    // كان قرار -1 (رابط فوق حد 32KiB في Rust) يحجب
    // أي إطار رئيسي ولو text/html، فصفحة داخلية
    // كبيرة data: (onyx://services ‏58KiB) تموت
    // LOAD_END status=-330 سوداء حين يصلها المرشح.
    // غير PDF مسار عادي مهما طال رابطه؛ وRust نفسه
    // صار يرجع NotPdf قبل فحص طول الرابط.
    if (pdf_mime && (code == 2 || code == -1))
      return new PdfBlockFilter();
  }
  if (url.rfind("http", 0) != 0) return nullptr;
  if (!mime.empty() && mime.find("html") == std::string::npos)
    return nullptr;
  onyx::SiteShields site = shell_->fetch().SiteShieldsFor(onyx::HostOf(url));
  if (site.enabled && site.scripts_blocked) {
    Log("SCRIPTS_CSP_APPLIED", onyx::HostOf(url));
    return new CspMetaFilter();
  }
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
      if (!shell_->tabs().InternalNavigationAllowed(browser->GetIdentifier())) {
        Log("INTERNAL_POST_BLOCKED_ORIGIN", SafeUrlForLog(url));
        return RV_CANCEL;
      }
      std::string body;
      bool ok = ReadInternalPostBody(request, &body);
      CefPostTask(TID_UI, base::BindOnce(
                              [](CefRefPtr<ShellWindow> shell, int id,
                                 std::string u, std::string b,
                                 int state) {
                                shell->page().HandleInternalUrl(id, u, b, state);
                                WipeString(&b);
                              },
                              CefRefPtr<ShellWindow>(shell_),
                              browser->GetIdentifier(), url, body,
                              ok ? 1 : 2));
      WipeString(&body);
      return RV_CANCEL;
    }
    Log("INTERNAL_SUBRESOURCE_BLOCKED", SafeUrlForLog(url));  // WSJR-06
    return RV_CANCEL;  // S23-01: لا subresource داخلي من الويب
  }
  // TEAM12: ws/wss تصل قرار Shields بنوع websocket
  // (لا RT_WEBSOCKET في CEF؛ المخطط هو العلامة)،
  // وغير http/ws يمر كما كان.
  bool is_ws = url.rfind("ws://", 0) == 0 || url.rfind("wss://", 0) == 0;
  if (is_ws)
    Log("WS_RESOURCE", SafeUrlForLog(url) + " rt=" +
                           std::to_string(static_cast<int>(
                               request->GetResourceType())));
  if (!is_ws && url.rfind("http", 0) != 0) return RV_CONTINUE;
  std::string fp = FirstPartyUrl(browser, frame, request);
  std::string host = onyx::HostOf(fp);
  onyx::SiteShields site = shell_->fetch().SiteShieldsFor(host);
  std::string type = is_ws ? "websocket" : "other";
  if (!is_ws) switch (request->GetResourceType()) {
    case RT_SCRIPT: type = "script"; break;
    case RT_IMAGE: type = "image"; break;
    case RT_STYLESHEET: type = "stylesheet"; break;
    case RT_XHR: type = "xmlhttprequest"; break;
    case RT_SUB_FRAME: type = "subdocument"; break;
    case RT_MAIN_FRAME: type = "document"; break;
    case RT_FONT_RESOURCE: type = "font"; break;
    case RT_MEDIA: type = "media"; break;
    // TEAM12: $ping/$object كانتا تسقطان other في
    // stage7 فلا تطابق قواعدهما؛ worker سكربت،
    // favicon صورة (كما stage6).
    case RT_PING: type = "ping"; break;
    case RT_OBJECT: type = "object"; break;
    case RT_WORKER:
    case RT_SHARED_WORKER:
    case RT_SERVICE_WORKER: type = "script"; break;
    case RT_FAVICON: type = "image"; break;
    default: break;
  }
  // TEAM13-ADBLOCK: CEF Alloy لا يسلّم RT_OBJECT لعنصر
  // object/embed PDF بل RT_SUB_FRAME (مقاس: فلتر عام
  // حجبه بنوع subdocument و$object لم يطابق)؛ العلامة
  // الموثوقة ترويسة Sec-Fetch-Dest التي يضعها Chromium
  // نفسه (object/embed، ممنوعة على الصفحة) فتُصحَّح
  // النوع قبل قرار Rust. iframe/document لا يتغيران،
  // وRT_OBJECT إن وصل يبقى object كما كان.
  if (!is_ws && request->GetResourceType() == RT_SUB_FRAME) {
    CefRequest::HeaderMap dest_headers;
    request->GetHeaderMap(dest_headers);
    for (auto& kv : dest_headers) {
      std::string name = kv.first.ToString();
      for (auto& c : name)
        if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
      if (name != "sec-fetch-dest") continue;
      std::string dest = kv.second.ToString();
      if (dest == "object" || dest == "embed") type = "object";
      break;
    }
  }
  bool third = onyx::ThirdParty(url, fp);
  bool is_main = request->GetResourceType() == RT_MAIN_FRAME;
  if (site.enabled && site.scripts_blocked &&
      request->GetResourceType() == RT_SCRIPT) {
    Log("BLOCKED_SCRIPT", SafeUrlForLog(url) + " fp=" + host);
    // موجة 15ب: حجب NoScript قرار لوحة قسم سكربتات
    // (كان يُلغى بلا أي عدّ).
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, bool t,
                               std::string h, std::string u) {
                              shell->fetch().NoteBlocked(t, h, u, 1);
                            },
                            CefRefPtr<ShellWindow>(shell_), third, host,
                            url));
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
    // موجة 15ب: نوع قسم اللوحة من نوع المورد
    // (سكربت محجوب بقاعدة في قسم سكربتات اللوحة).
    int panel_kind = type == "script" ? 1 : 0;
    auto note_blocked = [&]() {
      CefPostTask(TID_UI, base::BindOnce(
                              [](CefRefPtr<ShellWindow> shell, bool t,
                                 std::string h, std::string u, int k) {
                                shell->fetch().NoteBlocked(t, h, u, k);
                              },
                              CefRefPtr<ShellWindow>(shell_), third, host,
                              url, panel_kind));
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
    if (!is_ws && !is_main && decision == 2 && request->GetIdentifier() == 0) {
      // معرّف صفر لا يصلح مفتاح تتبع بين النداءين:
      // إلغاء صريح مسجّل بدل خدمة مورد لطلب آخر.
      Log("REDIRECT_NO_REQUEST_ID", SafeUrlForLog(url));
      note_blocked();
      return RV_CANCEL;
    }
    if (!is_ws && !is_main && decision == 2 && out_len >= 0) {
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
    if (!is_ws && decision == 3 && out_len > 0) {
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
  // websocket: قرار الحجب أعلاه وحده؛ لا إعادة كتابة
  // ترويسات/رابط لمصافحة ws من هنا.
  if (is_ws) return RV_CONTINUE;
  // كوكيز طرف ثالث + GPC عبر ترويسات الطلب
  CefRequest::HeaderMap headers;
  request->GetHeaderMap(headers);
  bool modified = false;
  if (site.enabled &&
      onyx_strip_cookie(url.c_str(), fp.c_str(), site.cookies) == 1) {
    auto it = headers.find("Cookie");
    if (it != headers.end()) {
      // موجة 16: لا مسح أعمى؛ كوكي CHIPS المسجّلة
      // مقسّمة لهذا الموقع تبقى وحدها (سماح
      // CanSendCookie بلا هذا كان يموت هنا).
      std::string original = it->second.ToString();
      std::string kept = ShieldsCookieFilter::PartitionedOnlyCookieHeader(
          host, onyx::HostOf(url), original);
      headers.erase(it);
      if (!kept.empty())
        headers.insert(
            std::make_pair(CefString("Cookie"), CefString(kept)));
      modified = true;
      Log(kept.empty() ? "COOKIE_STRIPPED"
                       : "COOKIE_STRIPPED_KEPT_PARTITIONED",
          SafeUrlForLog(url));
      if (kept == original) {
        // لا شيء أُسقط: لا عدّ لوحة لتجريد لم يحدث.
      } else
      // موجة 15ب: تجريد ترويسة Cookie قرار لوحة قسم
      // كوكيز (مرة لكل طلب؛ منع الإرسال الفعلي عند
      // مرشح الكوكيز، وإسقاط Set-Cookie باسمه هناك).
      CefPostTask(TID_UI, base::BindOnce(
                              [](CefRefPtr<ShellWindow> shell,
                                 std::string h, std::string u) {
                                shell->fetch().NotePanelDecision(h, u, 3);
                              },
                              CefRefPtr<ShellWindow>(shell_), host, url));
    }
  }
  // C6-FIX-HOST (REVSEC-07): قرار GPC من جسر privacy
  // عبر FFI لا المفتاح الخام؛ -1 = لا سياسة مفروضة عند
  // المضيف بعد (مفتاح المستخدم يحسم، وإطفاؤه يعمل)،
  // وعند وصول مصدر سياسة يمرر 0/1 فيحسم فوقه. أي
  // Sec-GPC قائمة تُحذف قبل الإدراج فلا تخرج ترويستان
  // متناقضتان. S23-06: GPC مع Shields المفعلة فقط.
  // TF-04: GPC الخاصة افتراض بروفايلها المؤقت كما
  // يقرأه العارض، لا مفتاح العادية.
  bool gpc_user = shell_->IsPrivate() ? onyx::Profile{}.gpc : g_profile.gpc;
  if (site.enabled && onyx_gpc_effective(gpc_user ? 1 : 0, -1) == 1) {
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
  // TEAM14: طلب رئيسي/favicon مؤكد النوع من CEF؛ رمزه
  // يحلّ تعليق Fetch لتنقّله بلا مهلة مالك (object
  // RT_SUB_FRAME فلا رمز له). الرابط بعد إعادة الكتابة.
  if ((request->GetResourceType() == RT_MAIN_FRAME ||
       request->GetResourceType() == RT_FAVICON) &&
      url.rfind("http", 0) == 0)
    NoteMainFrameRequest(browser, url);
  return RV_CONTINUE;
}
void ShellClient::OnLoadError(CefRefPtr<CefBrowser> browser,
                              CefRefPtr<CefFrame> frame, ErrorCode,
                              const CefString&,
                              const CefString& failed_url) {
  if (!frame->IsMain()) return;
  std::string back = shell_->fetch().HttpsFallbackFor(browser->GetIdentifier(), true);
  if (!back.empty()) {
    Log("HTTPS_FALLBACK", SafeUrlForLog(failed_url.ToString()) + " -> " + SafeUrlForLog(back));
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
        !shell_->tabs().InternalNavigationAllowed(browser->GetIdentifier())) {
      Log("INTERNAL_BLOCKED_FROM_WEB", SafeUrlForLog(url));  // WSJR-06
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
      return shell_->page().HandleInternalUrl(browser->GetIdentifier(), url,
                                       "", 2);
    }
    return shell_->page().HandleInternalUrl(browser->GetIdentifier(), url);
  }
  // TEAM14-INTEGRATION: data: PDF لا يمر باستجابة
  // شبكية يعرف المضيف نوعها، لكن نوعه في الرابط
  // نفسه؛ قرار Rust يغلقه (مخطط محظور) قبل التنقل
  // فلا عارض ولا تنزيل صامت، كما TEAM14-PDF §4-6.
  if (frame->IsMain() && url.rfind("data:", 0) == 0) {
    std::string mediatype = url.substr(5, url.find_first_of(";,", 5) - 5);
    for (auto& c : mediatype)
      c = std::tolower(static_cast<unsigned char>(c));
    if (mediatype == "application/pdf" || mediatype == "text/pdf") {
      int code = onyx_pdf_decide_response(shell_->DataDir().c_str(),
                                          url.c_str(),
                                          mediatype.c_str(), "");
      Log("PDF_DECISION",
          "code=" + std::to_string(code) + " mime=" + mediatype +
              " scheme=data fail-closed");
      if (code == 2 || code == -1) return true;  // إلغاء التنقل
    }
  }
  if (frame->IsMain() && url.rfind("http://", 0) == 0) {
    std::string host = onyx::HostOf(url);
    onyx::SiteShields site = shell_->fetch().SiteShieldsFor(host);
    char buf[4096];
    int n = site.enabled
                ? onyx_https_upgrade(url.c_str(), site.https, buf, sizeof(buf))
                : -1;
    if (n > 0) {
      std::string upgraded(buf, n);
      Log("HTTPS_UPGRADE", SafeUrlForLog(url) + " -> " + SafeUrlForLog(upgraded));
      shell_->fetch().NoteHttpsUpgradePending(browser->GetIdentifier(), url,
                                      site.https);
      frame->LoadURL(upgraded);
      return true;
    }
  }
  return false;
}
bool ShellClient::OnProcessMessageReceived(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
    CefProcessId, CefRefPtr<CefProcessMessage> message) {
  // SUSPENDMEM: هوية عارض تبويب/منبثقة؛ النوع مزروع من
  // المضيف في extra_info، ومعرّف المتصفح من الرسالة
  // نفسها لا من نصها. كروم يصل عبر عميله وحده فوصوله
  // هنا مرفوض معلن.
  if (message->GetName() == "onyx-renderer-identity") {
    auto args = message->GetArgumentList();
    std::string kind =
        args->GetSize() > 0 ? args->GetString(0).ToString() : "";
    int pid = args->GetSize() > 1 ? args->GetInt(1) : 0;
    std::string start =
        args->GetSize() > 2 ? args->GetString(2).ToString() : "";
    bool start_ok = !start.empty() && start != "0" &&
        start.find_first_not_of("0123456789") == std::string::npos;
    if (!browser || pid <= 0 || !start_ok ||
        (kind != "tab" && kind != "popup")) {
      Log("RENDERER_IDENTITY_REJECTED",
          "kind=" + kind + " pid=" + std::to_string(pid));
      return true;
    }
    shell_->lifecycle().NoteRendererIdentity(browser->GetIdentifier(), kind, pid,
                                 start);
    return true;
  }
  // TEAM12: طلب محفظة native من العارض؛ الإطار
  // الطالب نفسه (رابطه ومعرّفه) هو النسبة الموثوقة،
  // لا أي نص في الرسالة. تحليل صارم وفشل مغلق.
  if (message->GetName() == "onyx-wallet-native-request") {
    auto args = message->GetArgumentList();
    if (!browser || !frame || args->GetSize() < 3) return true;
    std::string id_text = args->GetString(0).ToString();
    std::string method = args->GetString(1).ToString();
    std::string params = args->GetString(2).ToString();
    std::string url = frame->GetURL().ToString();
    bool id_ok = !id_text.empty() && id_text.size() <= 19 &&
                 id_text.find_first_not_of("0123456789") ==
                     std::string::npos;
    bool method_ok = !method.empty() && method.size() <= 64 &&
                     method.find_first_not_of(
                         "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
                         "0123456789_") == std::string::npos;
    if (!id_ok || !method_ok || params.size() > 65536 ||
        url.rfind("http", 0) != 0)
      return true;
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, int bid,
                               std::string u, std::string fid, long long pid,
                               std::string m, std::string params) {
                              shell->wallet().OnWalletNativeRequest(bid, u, fid, pid,
                                                           m, params);
                            },
                            CefRefPtr<ShellWindow>(shell_),
                            browser->GetIdentifier(), url,
                            frame->GetIdentifier().ToString(),
                            std::atoll(id_text.c_str()), method, params));
    return true;
  }
  // TEAM13-ADBLOCK: عدّ حجب حارس العارض (object/
  // websocket). النسبة من إطار الرسالة ومتصفحها،
  // والنوع/الرابط تحقق صارم؛ الصفحة لا قناة لها هنا.
  if (message->GetName() == "onyx-shields-guard-blocked") {
    auto args = message->GetArgumentList();
    if (!browser || !frame || args->GetSize() < 2) return true;
    std::string type = args->GetString(0).ToString();
    std::string blocked_url = args->GetString(1).ToString();
    std::string fp = browser->GetMainFrame()
                         ? browser->GetMainFrame()->GetURL().ToString()
                         : frame->GetURL().ToString();
    bool type_ok = type == "websocket" || type == "object" ||
                   type == "xmlhttprequest";
    bool url_ok = blocked_url.size() <= 8192 &&
                  (blocked_url.rfind("http", 0) == 0 ||
                   blocked_url.rfind("ws://", 0) == 0 ||
                   blocked_url.rfind("wss://", 0) == 0);
    if (!type_ok || !url_ok || fp.rfind("http", 0) != 0) return true;
    std::string host = onyx::HostOf(fp);
    Log("BLOCKED", SafeUrlForLog(blocked_url) + " fp=" + host +
                       " type=" + type + " via=renderer-guard");
    shell_->fetch().NoteBlocked(onyx::ThirdParty(blocked_url, fp), host,
                        blocked_url);
    return true;
  }
  if (message->GetName() == "onyx-extract-result") {
    auto args = message->GetArgumentList();
    return shell_->fetch().HandleExtractResult(browser->GetIdentifier(),
                                       args->GetString(0).ToString(),
                                       args->GetInt(1),
                                       args->GetString(2).ToString());
  }
  if (message->GetName() == "onyx-test-click-rect") {
    // REGR-06: مستطيل زر من عارض صفحة داخلية؛ النقر
    // موثوق من المضيف. تحقق: داخلية فقط وإحداثيات
    // داخل حدود معقولة، وإلا لا نقر.
    auto args = message->GetArgumentList();
    std::string url = browser && browser->GetMainFrame()
                          ? browser->GetMainFrame()->GetURL().ToString()
                          : "";
    int x = args->GetSize() > 0 ? args->GetInt(0) : -1;
    int y = args->GetSize() > 1 ? args->GetInt(1) : -1;
    if (!browser || !browser->GetHost() || !shell_ ||
        !shell_->tabs().IsInternalTabBrowser(browser->GetIdentifier()) ||
        x < 0 || y < 0 ||
        x > 10000 || y > 10000) {
      Log("TEST_CLICK_FORM", "not-found-or-rejected");
      return true;
    }
    CefMouseEvent event;
    event.x = x;
    event.y = y;
    event.modifiers = 0;
    browser->GetHost()->SendMouseMoveEvent(event, false);
    browser->GetHost()->SendMouseClickEvent(event, MBT_LEFT, false, 1);
    browser->GetHost()->SendMouseClickEvent(event, MBT_LEFT, true, 1);
    Log("TEST_CLICK_FORM",
        "x=" + std::to_string(x) + " y=" + std::to_string(y));
    return true;
  }
  if (message->GetName() == "onyx-tab-state-result") {
    auto args = message->GetArgumentList();
    // TABSTATE: تمرير + href للمطابقة فقط (لا يُسجَّل).
    shell_->lifecycle().NoteTabState(
        browser->GetIdentifier(), args->GetInt(0) != 0,
        args->GetInt(1) != 0,
        args->GetSize() > 2 ? args->GetDouble(2) : 0.0,
        args->GetSize() > 3 ? args->GetDouble(3) : 0.0,
        args->GetSize() > 4 ? args->GetString(4).ToString() : "",
        args->GetSize() > 5 ? args->GetDouble(5) : 0.0,
        args->GetSize() > 6
            ? static_cast<unsigned long long>(args->GetInt(6))
            : 0);
    return true;
  }
  if (message->GetName() == "onyx-tab-state-sub-result") {
    auto args = message->GetArgumentList();
    shell_->lifecycle().NoteSubframeState(
        browser->GetIdentifier(), args->GetInt(0) != 0,
        args->GetInt(1) != 0,
        args->GetSize() > 2
            ? static_cast<unsigned long long>(args->GetInt(2))
            : 0);
    return true;
  }
  return false;
}
bool ShellClient::OnConsoleMessage(CefRefPtr<CefBrowser> browser,
                                   cef_log_severity_t,
                                   const CefString& message,
                                   const CefString& source, int) {
  // TEAM9: علامة جسر أحداث الصفحة وحدها تُعالج؛
  // الأصل يُؤخذ من إطار المتصفح لا نص الرسالة حتى
  // لا ينتحل موقع أصل غيره.
  std::string text = message.ToString();
  // IMMR-01: علامة نتيجة فعل إضافات فوري في متصفح
  // تبويب (صفحة ويب/content script/صفحة داخلية) ليست
  // قناتها أبدًا؛ تُرفض معلنة هنا بلا أي تغيير
  // أسطح/حالة، والقناة الوحيدة إطار مدير Chromium
  // الموثوق في ExtClient ببوابته وnonce العشوائي.
  // IMMRR-02: وسم الرفض بنوع الرسالة نفسه كما في
  // ExtClient — تزوير SHUTDOWN يُسجَّل
  // EXT_SHUTDOWN_REJECTED لا EXT_IMMEDIATE_REJECTED،
  // فلا يضلّل السجل قارئه عن نوع المحاولة.
  const bool ext_immediate =
      text.rfind("ONYX_EXT_IMMEDIATE ", 0) == 0;
  const bool ext_shutdown =
      text.rfind("ONYX_EXT_SHUTDOWN ", 0) == 0;
  if (ext_immediate || ext_shutdown) {
    std::string url =
        browser && browser->GetMainFrame()
            ? browser->GetMainFrame()->GetURL().ToString()
            : "";
    onyx_ext::LogExtRejected(
        ext_shutdown ? "EXT_SHUTDOWN_REJECTED"
                     : "EXT_IMMEDIATE_REJECTED",
        "tab-source",
        "browser=" +
            std::to_string(browser ? browser->GetIdentifier() : -1) +
            " url=" + SafeUrlForLog(url) +
            " source=" + SafeUrlForLog(source.ToString()));
    return true;
  }
  std::string url =
      browser && browser->GetMainFrame()
          ? browser->GetMainFrame()->GetURL().ToString()
          : "";
  // TEAM11: طلب مزوّد محفظة بمعرّف وطريقة فقط.
  // تحليل صارم (رقم موجب وطريقة [A-Za-z0-9_])،
  // والأصل/الرابط من إطار المتصفح لا نص الرسالة.
  const std::string wallet_prefix = "ONYX_WALLET_REQUEST\t";
  if (text.rfind(wallet_prefix, 0) == 0) {
    if (url.rfind("http", 0) != 0 || !browser) return true;
    std::string rest = text.substr(wallet_prefix.size());
    size_t tab = rest.find('\t');
    if (tab == std::string::npos) return true;
    std::string id_text = rest.substr(0, tab);
    std::string method = rest.substr(tab + 1);
    bool id_ok = !id_text.empty() && id_text.size() <= 18 &&
                 id_text.find_first_not_of("0123456789") ==
                     std::string::npos;
    bool method_ok = !method.empty() && method.size() <= 64 &&
                     method.find_first_not_of(
                         "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
                         "0123456789_") == std::string::npos;
    if (!id_ok || !method_ok) return true;
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, int bid,
                               std::string u, long long pid,
                               std::string m) {
                              shell->wallet().OnWalletRequest(bid, u, pid, m);
                            },
                            CefRefPtr<ShellWindow>(shell_),
                            browser->GetIdentifier(), url,
                            std::atoll(id_text.c_str()), method));
    return true;
  }
  const std::string prefix = "ONYX_HOST_EVENT\t";
  if (text.rfind(prefix, 0) != 0) return false;
  std::string rest = text.substr(prefix.size());
  std::string kind = rest.substr(0, rest.find('\t'));
  // موجة 17أ: سطح farbling استُدعي فعلًا في الصفحة
  // (مُبلِّغ العارض بعد لفّ farbling نفسه) يغذّي
  // قسم بصمة لوحة Shields kind=2 — كان صفرًا دائمًا
  // بلا مغذٍّ. السطح من قائمة بيضاء، والموقع من
  // إطار المتصفح الرئيسي لا نص الرسالة، وإلغاء
  // التكرار في NotePanelDecision (موقع+قسم+سطح).
  if (kind == "fingerprint") {
    if (url.rfind("http", 0) != 0 || !browser) return true;
    size_t tab = rest.find('\t');
    std::string surface =
        tab == std::string::npos ? "" : rest.substr(tab + 1, 32);
    static const char* kSurfaces[] = {"canvas", "audio",
                                      "webgl-renderer",
                                      "webgl-debug-extension",
                                      "canvas-data-url"};
    bool known = false;
    for (auto* s : kSurfaces) known = known || surface == s;
    if (!known) return true;
    std::string host = onyx::HostOf(url);
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, std::string h,
                               std::string s) {
                              Log("FINGERPRINT_SURFACE",
                                  "site=" + h + " surface=" + s);
                              shell->fetch().NotePanelDecision(
                                  h, "fingerprint:" + s, 2);
                            },
                            CefRefPtr<ShellWindow>(shell_), host,
                            surface));
    return true;
  }
  if (kind != "drm" && kind != "wallet") return true;
  if (url.rfind("http", 0) != 0) return true;
  std::string detail;
  size_t tab = rest.find('\t');
  if (tab != std::string::npos) detail = rest.substr(tab + 1, 64);
  CefPostTask(TID_UI, base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, std::string k,
                             std::string o, std::string d) {
                            shell->page().OnHostPageEvent(k, o, d);
                          },
                          CefRefPtr<ShellWindow>(shell_), kind,
                          OriginOf(url), detail));
  return true;
}
bool ShellClient::OnBeforePopup(
    CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, int,
    const CefString& target_url, const CefString&,
    CefLifeSpanHandler::WindowOpenDisposition,
    bool, const CefPopupFeatures&, CefWindowInfo&, CefRefPtr<CefClient>&,
    CefBrowserSettings&, CefRefPtr<CefDictionaryValue>& extra_info, bool*) {
  // TEAM8-TF04: منبثقة خاصة ترث مجلد بروفايل نافذتها
  // (تعريف خارج الصنف: ShellWindow مكتمل هنا).
  extra_info = shell_->BrowserExtraInfo("popup");
  std::string url = target_url.ToString();
  if (url.rfind("onyx://", 0) == 0) {
    Log("INTERNAL_POPUP_BLOCKED", SafeUrlForLog(url));  // WSJR-06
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
  shell_->lifecycle().BrowserCreated(browser->GetIdentifier());
  EnableObjectFetch(browser);  // TEAM13-ADBLOCK
}
bool ShellClient::DoClose(CefRefPtr<CefBrowser> browser) {
  // HARD-01: إتمام إغلاق متصفح التبويب بهدم عرضه؛
  // غير التبويبات ترجع false لسلوك CEF الافتراضي.
  return shell_->lifecycle().BrowserDoClose(browser);
}
void ShellClient::OnBeforeClose(CefRefPtr<CefBrowser> browser) {
  DisableObjectFetch(browser);  // TEAM13-ADBLOCK
  shell_->lifecycle().BrowserClosed(browser->GetIdentifier());
}
void ShellClient::OnLoadingStateChange(CefRefPtr<CefBrowser> browser,
                                       bool is_loading, bool, bool) {
  shell_->page().LoadingStateChanged(browser->GetIdentifier(), is_loading);
}
// IMMRRRRRRR-01: إعادة تسمية زر المتجر في تبويب
// الشل كانت معلّقة بحقنة العارض عند إنشاء السياق
// وحدها (stage7_render.cc)، بينما نافذة المدير
// تحقن أيضًا عند بدء/نهاية تحميل كل إطار
// (ExtClient::InjectWebstoreRelabel). رابط إطار
// فرعي قد لا يكون ملتزمًا بعد لحظة إنشاء سياقه
// (about:blank/فارغ) فيرجع FFI النطاق صفرًا بلا
// حقن ولا سجل، ولا سياق ثانٍ عند الالتزام فيبقى
// الزر بلا إعادة تسمية طوال الجلسة — عيب استقرار
// ظهر في تشغيلة متجر كاملة عند المراجعة المستقلة
// (63/65، بلا سطر frame=sub) واختفى في الإعادة.
// الحقن هنا عند بدء/نهاية تحميل كل إطار بالرابط
// الملتزم يغلق الفجوة كما المدير؛ النص والنطاق
// من FFI Rust وحده فخارج المتجر صفر حقن، والحقن
// idempotent بمراقبين محدودين بعدد الحقنات
// (WSGR-03) فلا يمنعه زرع حارس ولا يضاعف أثرًا.
static void InjectWebstoreRelabelTab(CefRefPtr<CefFrame> frame,
                                      const char* phase) {
  if (!frame) return;
  std::string url = frame->GetURL().ToString();
  static thread_local char js_buf[32768];
  int n = onyx_webstore_relabel_js(url.c_str(), js_buf,
                                   sizeof(js_buf));
  if (n > 0) {
    frame->ExecuteJavaScript(std::string(js_buf, n), url, 0);
    Log("WEBSTORE_RELABEL",
        std::string("source=shell phase=") + phase +
            (frame->IsMain() ? " frame=main" : " frame=sub") +
            " url=" + SafeUrlForLog(url));
  } else if (n < 0) {
    Log("WEBSTORE_RELABEL_FAILED",
        std::string("source=shell phase=") + phase +
            (frame->IsMain() ? " frame=main" : " frame=sub") +
            " code=" + std::to_string(n) +
            " url=" + SafeUrlForLog(url));
  }
}
void ShellClient::OnLoadStart(CefRefPtr<CefBrowser>,
                              CefRefPtr<CefFrame> frame,
                              CefLoadHandler::TransitionType) {
  InjectWebstoreRelabelTab(frame, "load-start");
}
void ShellClient::OnLoadEnd(CefRefPtr<CefBrowser> browser,
                            CefRefPtr<CefFrame> frame, int status) {
  InjectWebstoreRelabelTab(frame, "load-end");
  if (!frame->IsMain()) return;
  if (status < 400) shell_->fetch().HttpsFallbackFor(browser->GetIdentifier(), false);
  shell_->page().LoadEnded(browser->GetIdentifier(), frame->GetURL().ToString(),
                    status);
}
void ShellClient::OnAddressChange(CefRefPtr<CefBrowser> browser,
                                  CefRefPtr<CefFrame> frame,
                                  const CefString& url) {
  if (!frame->IsMain()) return;
  shell_->page().AddressChanged(browser->GetIdentifier(), url.ToString());
}
void ShellClient::OnTitleChange(CefRefPtr<CefBrowser> browser,
                                const CefString& title) {
  shell_->page().TitleChanged(browser->GetIdentifier(), title.ToString());
}
void ShellClient::OnFaviconURLChange(CefRefPtr<CefBrowser> browser,
                                     const std::vector<CefString>& icon_urls) {
  std::vector<std::string> urls;
  for (auto& u : icon_urls) urls.push_back(u.ToString());
  shell_->fetch().FaviconUrlsChanged(browser->GetIdentifier(), urls);
}
bool ShellClient::OnPreKeyEvent(CefRefPtr<CefBrowser>,
                                const CefKeyEvent& event, CefEventHandle,
                                bool* is_keyboard_shortcut) {
  if (event.type != KEYEVENT_RAWKEYDOWN) return false;
  // TEAM14: Esc يغلق القائمة الداكنة وتركيزه في الصفحة
  // (قائمة سياق/تطبيق) ولا يصل الصفحة؛ بلا قائمة يمر
  // كما كان (إيقاف تحميل/خروج ملء شاشة).
  if (event.windows_key_code == 27 && shell_ &&
      shell_->menus().ExtPopupOpen()) {
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell) {
                              shell->menus().DismissExtPopup("escape");
                            },
                            CefRefPtr<ShellWindow>(shell_)));
    if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
    return true;
  }
  if (event.windows_key_code == 27 && shell_ && shell_->menus().MenuOpen()) {
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell) {
                              shell->menus().DismissDarkMenu("escape");
                            },
                            CefRefPtr<ShellWindow>(shell_)));
    if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
    return true;
  }
  bool ctrl = (event.modifiers & EVENTFLAG_CONTROL_DOWN) != 0;
  bool shift = (event.modifiers & EVENTFLAG_SHIFT_DOWN) != 0;
  bool alt = (event.modifiers & EVENTFLAG_ALT_DOWN) != 0;
  // TEAM29: Alt+سهم رجوع/تقدم وتركيز المحتوى عندنا
  // صراحة (لا اعتماد على افتراضي Chromium وحده، ولا
  // يموت وتركيز الكروم عند أزراره كما قيس).
  if (alt && !ctrl &&
      (event.windows_key_code == 37 || event.windows_key_code == 39)) {
    bool back = event.windows_key_code == 37;
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell, bool b) {
                              shell->lifecycle().BackForward(b);
                            },
                            CefRefPtr<ShellWindow>(shell_), back));
    if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
    return true;
  }
  if (!ctrl || alt) return false;  // Ctrl+Alt يمضي للصفحة/النظام
  // إصلاح R-02: اختصاراتنا فقط تُبتلع؛ Ctrl+C/V/A/Z وغيرها
  // تمضي للصفحة (نسخ/لصق/تحديد/تراجع استعمال يومي).
  int vk = event.windows_key_code;
  bool ours = vk == 'T' || vk == 'W' || vk == 'L' || vk == 'R' ||
              vk == 'F' || vk == 'D' || vk == 'P' || vk == 'H' ||
              vk == 'J' || vk == 'U' || vk == 'S' || vk == 9 ||
              vk == 33 || vk == 34 || vk == '0' || vk == 187 ||
              vk == 107 || vk == 189 || vk == 109;
  // Shift لاختصاراتنا يمضي للصفحة إلا ما له معنى عندنا:
  // Tab سابق، R قسرية، T استعادة، N خاصة، W إغلاق نافذة،
  // O إشارات، B شريط إشارات، I أدوات مطور، PageUp/Down نقل.
  if (shift) {
    ours = vk == 9 || vk == 'R' || vk == 'T' || vk == 'N' || vk == 'W' ||
           vk == 'O' || vk == 'B' || vk == 'I' || vk == 33 || vk == 34;
  }
  if (!ours) return false;
  CefPostTask(TID_UI, base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, int v, bool c,
                             bool s) { shell->menus().HandleShortcutKey(v, c, s); },
                          CefRefPtr<ShellWindow>(shell_), vk, ctrl, shift));
  if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
  return true;
}
