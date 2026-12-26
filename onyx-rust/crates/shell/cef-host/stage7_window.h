// ONYX RUST — موجة 9: ShellWindow صارت نافذة + مندوبي CEF +
// توجيهًا لمكونات مملوكة (تبويبات/كروم/قوائم/صفحة/جلب/محفظة/
// تاريخ/تنزيلات/جلسة في stage7_*_controllers.h) على نمط
// BrowserView/controllers في Brave، بلا تغيير سلوك أو واجهة.
// الحالة والدوال انتقلت لمكوناتها؛ هنا تبقى هوية النافذة
// (خاصة/سياق/عميل) ومندوبو CEF الذين تمررهم CEF نفسها.
#pragma once

#include "stage7_host.h"
#include "stage7_icon.h"
#include "stage7_popups.h"
#include "stage7_extensions.h"  // EXT-002 إضافات أصلية
#include "stage7_client.h"
#include "stage7_tab_controllers.h"
#include "stage7_chrome_controllers.h"
#include "stage7_page_controllers.h"
#include "stage7_data_controllers.h"

class ShellWindow : public CefWindowDelegate,
                    public CefTextfieldDelegate,
                    public CefMenuButtonDelegate,
                    public CefMenuModelDelegate,
                    public CefBrowserViewDelegate {
 public:

 public:
  ShellWindow(bool private_window, std::vector<InitialTab> initial_urls)
      : private_window_(private_window),
        initial_urls_(std::move(initial_urls)),
        downloads_controller_(this), chrome_controller_(this),
        strip_controller_(this), menu_controller_(this),
        page_controller_(this), wallet_controller_(this),
        tab_controller_(this), lifecycle_controller_(this),
        fetch_controller_(this), history_controller_(this),
        session_controller_(this) {
    // موجة 15ب: token جلسة farbling لهذه النافذة
    // (عادية مشترك للعملية، خاصة جديد لكل نافذة).
    farbling_token_ = FarblingSessionToken(private_window_);
    client_ = new ShellClient(this);
    if (private_window_) {
      CefRequestContextSettings settings;
      // بلا cache_path: سياق في الذاكرة (كوكيز/كاش خاصة).
      request_context_ = CefRequestContext::CreateContext(settings, nullptr);
      // S7-07/C6-PRIV: mkdtemp 0700 متحقق، وفشله رفض صريح
      // لا فتح على بروفايل العادية (كان REV3-01 fail-open).
      if (!g_initial_private_dir.empty()) {
        private_dir_ = g_initial_private_dir;
        g_initial_private_dir.clear();
        private_ok_ = true;
      } else {
        private_ok_ =
            MakePrivateTempDir(PrivateTemplate("onyx-private-XXXXXX"),
                               &private_dir_);
      }
      if (!request_context_) private_ok_ = false;
      if (private_ok_) WritePrivateOwnerPid(private_dir_);
      // TEAM12: تفضيل PDF لسياق الخاصة من مجلدها هي
      // (افتراضي الفتح) لا قراءة بروفايل العادية.
      if (private_ok_ && request_context_) {
        ApplyPdfPreference(request_context_, private_dir_, "private");
        ApplyNoSuggestPreference(request_context_, "private");
      }
    if (!private_ok_) {
        Log("PRIVATE_WINDOW_REJECTED",
            request_context_ ? "no-private-dir" : "no-request-context");
        if (!private_dir_.empty()) RemovePrivateTree(private_dir_);
        private_dir_.clear();
        request_context_ = nullptr;
      }
    }
    // TEAM15-HOST: رمز قرار حارس عامل مشترك يُكتب
    // في مجلد النافذة قبل أي صفحة (حارس العارض
    // يقرأه عند حقنه، وسبق سكربت العامل يضمّنه).
    if (!private_window_ || private_ok_)
      EnsureWsDecideToken(private_window_ ? private_dir_
                                          : g_profile_dir);
    // CORE-EXT-IMMEDIATE-ACTIONS: نتيجة فعل تبويب
    // فوري تصل أحدث نافذة عادية لتحديث أسطحها؛
    // خاصة لا تسجّل ولا تلمس بروفايل العادية.
    if (!private_window_) {
      ShellWindow* self = this;
      onyx_ext::SetImmediateWindowHandler(
          self,
          [self](const std::string& action,
                 const std::string& id, bool ok,
                 const std::string& detail) {
            self->OnImmediateExtDone(action, id, ok, detail,
                                     "tab", -1, -1, "");
          });
    }
  }

  // نتيجة فعل إضافة فوري (تبويب/سياق/puzzle):
  // تسجيل Rust وإشعاره، إغلاق popup معطلة/مزالة،
  // تحديث كروم وصفحة التبويب، وإشعار قائمة للسياق.
  void OnImmediateExtDone(const std::string& action,
                          const std::string& id, bool ok,
                          const std::string& detail,
                          const std::string& surface,
                          int anchor_x, int anchor_y,
                          const std::string& name);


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
    // EXT-002: الرئيسية Alloy كما كانت؛ نافذة
    // الإضافات Chrome تُنشأ قبلها مخفية.
    return CEF_RUNTIME_STYLE_ALLOY;
  }

  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }

  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    // REL-008.1: لا 0,0 ثابتة؛ النافذة متمركزة في
    // منطقة عمل الشاشة الأساسية بإحداثيات DIP،
    // ومقصوصة عليها إن صغرت عن الحجم المطلوب.
    CefRect work(0, 0, g_opt.width, g_opt.height);
    float scale = 1.0f;
    if (auto display = CefDisplay::GetPrimaryDisplay()) {
      work = display->GetWorkArea();
      scale = display->GetDeviceScaleFactor();
    }
    const int width = std::clamp(g_opt.width, 1, std::max(1, work.width));
    const int height = std::clamp(g_opt.height, 1, std::max(1, work.height));
    CefRect bounds(work.x + (work.width - width) / 2,
                   work.y + (work.height - height) / 2, width, height);
    Log("WINDOW_INITIAL_BOUNDS",
        "work=" + std::to_string(work.x) + "," + std::to_string(work.y) +
            "," + std::to_string(work.width) + "x" +
            std::to_string(work.height) + " scale=" +
            std::to_string(scale) + " bounds=" + std::to_string(bounds.x) +
            "," + std::to_string(bounds.y) + "," +
            std::to_string(bounds.width) + "x" +
            std::to_string(bounds.height));
    return bounds;
  }

  void OnWindowCreated(CefRefPtr<CefWindow> window) override;

  void OnThemeColorsChanged(CefRefPtr<CefWindow> window,
                            bool /*chrome_theme*/) override {
    ApplyOnyxTheme(window);
  }

  void OnWindowDestroyed(CefRefPtr<CefWindow>) override;

  // TABR-09/SUSP-06: إغلاق مدير النوافذ (Alt+F4/زر X)
  // يمر بحفظ الجلسة النهائي في CloseWindow لا يتجاوزه.
  bool CanClose(CefRefPtr<CefWindow>) override;

  void OnWindowBoundsChanged(CefRefPtr<CefWindow>,
                             const CefRect& bounds) override {
    // PINP-05: طبقة نقر popup الخارجي تتبع الحجم الحي
    // ولو تغيّر والفقاعة مفتوحة (تكبير وتصغير).
    menus().ResizeExtPopupScrim(bounds.width, bounds.height);
    // PINPR-05: طبقة نقر القائمة الداكنة كذلك،
    // وPINPR-07: الفقاعة المفتوحة تتبع مرساة أيقونتها.
    menus().ResizeDarkMenuScrim(bounds.width, bounds.height);
    menus().RepositionDarkMenu(bounds.width, bounds.height);
    menus().RepositionExtPopup(bounds.width, bounds.height);
    // Responsive chrome: scale with window size (DIP, so DPI
    // is already accounted by CEF Views), clamped so small
    // windows are not inflated and large ones not empty.
    // 1280x800 -> 0.72 (Abdullah approved), range 0.55..0.85.
    if (chrome().chrome_delegate_) chrome().SetChromeHeight(layout::kChromeUiHeight);
    // MTR-02: سقف 1080 هو Brave نفسه افتراضيًا
    // (brave_toolbar_view.cc kLocationBarMaxWidth=1080،
    // وkLocationBarIsWide=false في brave_profile_prefs.cc)؛
    // مسار CEF الأصلي يطبقه، ومفتاح المظهر عندنا
    // يزيله في المسار الأصلي وسطح HTML معًا (MTRR-03).
    if (!chrome().omnibox_delegate_) return;
    // TEAM11/TEAM19: حجز أزرار 300 (كان 400 Brave فحبة
    // 756 عند 1344؛ الصورة المعتمدة حبتها ~960 وعنقودنا
    // أكبر منها، فحجز فعلي 300 يعطي حبة 856 بلا قصّ).
    // TEAM18-SIDEBAR: السكة تحت التولبار فلا تخصم من
    // عرض حبة العنوان (التولبار بعرض النافذة كاملًا).
    int avail = bounds.width - 300 -
                (strip().vertical_tabs_ ? (strip().vertical_collapsed_ ? 56 : 220) : 0);
    // TEAM9/VIS-10: عرض/هامش بمنطق Brave الحرفي في Rust.
    int margin = 0;
    int w = onyx_location_bar_layout(bounds.width, avail, 240, &margin);
    w = std::clamp(w, 240,
                   g_profile.location_bar_is_wide ? avail : 1080);
    if (w != chrome().omnibox_width_) {
      chrome().omnibox_width_ = w;
      chrome().omnibox_delegate_->SetWidth(w);
      if (chrome().toolbar_) chrome().toolbar_->Layout();
      Log("OMNIBOX_WIDTH", std::to_string(w));
    }
    // TEAM17: العنقود يتبع عرض النافذة الحي.
    chrome().ApplyToolbarCluster(bounds.width);
  }

  bool OnAccelerator(CefRefPtr<CefWindow>, int command_id) override {
    return menus().HandleAccelerator(command_id);
  }

  // TEAM14: Esc يغلق القائمة الداكنة حين التركيز في
  // الكروم؛ تركيز الصفحة يصله OnPreKeyEvent في العميل.
  bool OnKeyEvent(CefRefPtr<CefWindow>, const CefKeyEvent& event) override {
    if (event.type == KEYEVENT_RAWKEYDOWN &&
        event.windows_key_code == 27 && menus().MenuOpen()) {
      menus().DismissDarkMenu("escape");
      return true;
    }
    if (event.type == KEYEVENT_RAWKEYDOWN &&
        event.windows_key_code == 27 && menus().ExtPopupOpen()) {
      menus().DismissExtPopup("escape");
      return true;
    }
    // TEAM16-RECORDING: احتياط نافذة لـEnter شريط
    // العنوان/البحث إن لم يصل مندوب الحقل؛ يصل هنا
    // بعد كل عناصر النافذة، والحارس تركيز الحقل
    // نفسه ومنع التكرار في HandleTextfieldKey، فلا
    // يبتلع Enter صفحة ويب أبدًا.
    bool enter = event.windows_key_code == 13 ||
                 event.windows_key_code == 65293 ||
                 event.windows_key_code == 65421 ||
                 (event.type == KEYEVENT_CHAR &&
                  (event.character == u'\r' || event.character == u'\n'));
    if (enter && event.type != KEYEVENT_KEYUP) {
      if (chrome().omnibox_ && chrome().omnibox_->HasFocus())
        return chrome().HandleTextfieldKey(chrome().omnibox_, 13, event.modifiers);
      if (page().find_field_ && page().find_field_->HasFocus())
        return chrome().HandleTextfieldKey(page().find_field_, 13, event.modifiers);
    }
    return false;
  }

  bool OnKeyboardEvent(CefRefPtr<CefWindow>,
                       const CefKeyboardInputEvent& event) override {
    bool enter = event.windows_key_code == 13 ||
                 event.windows_key_code == 65293 ||
                 event.windows_key_code == 65421 ||
                 event.text[0] == u'\r' || event.text[0] == u'\n';
    if (enter && event.type != CEF_KEY_EVENT_KEYUP) {
      if (chrome().omnibox_ && chrome().omnibox_->HasFocus())
        return chrome().HandleTextfieldKey(chrome().omnibox_, 13, event.modifiers);
      if (page().find_field_ && page().find_field_->HasFocus())
        return chrome().HandleTextfieldKey(page().find_field_, 13, event.modifiers);
    }
    return false;
  }

  void OnWindowActivationChanged(CefRefPtr<CefWindow>, bool active) override {
    if (!active && menus().MenuOpen()) menus().DismissDarkMenu("deactivate");
    if (!active && menus().ExtPopupOpen())
      menus().DismissExtPopup("deactivate");
  }


  // CefBrowserViewDelegate
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }

  CefSize GetMaximumSize(CefRefPtr<CefView> view) override {
    // VIS-10/MTRR-03: حد 1080 كما Brave افتراضيًا؛
    // wide يزيله.
    if (chrome().omnibox_ && view == chrome().omnibox_ &&
        !g_profile.location_bar_is_wide)
      return CefSize(1080, 32);
    return CefSize();
  }

  // توجيه مندوبي CEF لمكوناتها المالكة (التنفيذ هناك).
  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    chrome().OnButtonPressed(button);
  }
  void OnButtonStateChanged(CefRefPtr<CefButton> button) override {
    chrome().OnButtonStateChanged(button);
  }
  void OnMenuButtonPressed(CefRefPtr<CefMenuButton> button,
                           const CefPoint& point,
                           CefRefPtr<CefMenuButtonPressedLock> lock) override {
    menus().OnMenuButtonPressed(button, point, lock);
  }
  void ExecuteCommand(CefRefPtr<CefMenuModel> model, int command_id,
                      cef_event_flags_t flags) override {
    menus().ExecuteCommand(model, command_id, flags);
  }
  bool OnKeyEvent(CefRefPtr<CefTextfield> field,
                  const CefKeyEvent& event) override {
    return chrome().OnKeyEvent(field, event);
  }
  bool OnKeyboardEvent(CefRefPtr<CefTextfield> field,
                       const CefKeyboardInputEvent& event) override {
    return chrome().OnKeyboardEvent(field, event);
  }
  void OnAfterUserAction(CefRefPtr<CefTextfield> field) override {
    chrome().OnAfterUserAction(field);
  }

  bool IsPrivate() const { return private_window_; }

  // CORE-EXT-PIN-POPUP: popup فقاعة overlay داخل
  // النافذة الرئيسية ملتصقة بأيقونة الشريط (anchor من
  // rect الزر) لا نافذة مدير؛ المدير/المتجر نافذة
  // Chrome style كبيرة ممركزة كما كانا.
  void ShowExtensions(const std::string& url, int anchor_x = -1,
                      int anchor_y = -1) {
    if (private_window_) return;
    if (url.rfind("chrome-extension://", 0) == 0) {
      menus().ShowExtPopup(url, anchor_x, anchor_y);
      return;
    }
    menus().DismissExtPopup("manager");
    CefRect main = window_ ? window_->GetBoundsInScreen()
                           : CefRect(100, 60, 1280, 800);
    int w = std::min(1100, std::max(640, main.width - 80));
    int h = std::min(820, std::max(480, main.height - 60));
    int x = main.x + (main.width - w) / 2;
    int y = main.y + (main.height - h) / 2;
    x = std::max(main.x + 8, std::min(x, main.x + main.width - w - 8));
    y = std::max(main.y + 8, std::min(y, main.y + main.height - h - 8));
    onyx_ext::ShowExtWindow(url, CefRect(x, y, w, h));
  }

  // عزل خاصة تنفيذًا (S45-01): كل أفعال/بيانات الخاصة في
  // مجلد مؤقت خاص بها يمحى عند الإغلاق، لا بروفايل العادية.
  std::string DataDir() const {
    return private_window_ ? private_dir_ : g_profile_dir;
  }

  // TEAM8-TF04: مجلد الخاصة يرافق إنشاء المتصفح نفسه
  // (extra_info يصل العارض في OnBrowserCreated قبل أي
  // سياق صفحة) فلا سباق رسالة عملية مع أول حقن.
  CefRefPtr<CefDictionaryValue> PrivateExtraInfo() const {
    return BrowserExtraInfo("tab");
  }

  // SUSPENDMEM: نوع المتصفح (tab/chrome/popup) يزرعه
  // المضيف في extra_info عند الإنشاء فيصل العارض في
  // OnBrowserCreated قبل أي سياق صفحة؛ به يبلّغ العارض
  // هويته (pid+زمن بدء) فيميّز المجس عارض الكروم من
  // عارضي التبويبات بيقين لا بحجمه أو عمره. مجلد الخاصة
  // للتبويبات/المنبثقات كما كان؛ الكروم بلا مجلد كما كان
  // (extra_info فارغًا قبلًا) فلا يتغير عزل خاصة/بروفايل.
  CefRefPtr<CefDictionaryValue> BrowserExtraInfo(const char* kind) const {
    auto info = CefDictionaryValue::Create();
    info->SetString("onyx_browser_kind", kind);
    if (std::string(kind) != "chrome" &&
        std::string(kind) != "chrome-aux") {
      // موجة 15ب: token جلسة farbling يصل العارض مع
      // إنشاء المتصفح قبل أي سياق صفحة، فيمرره لحقن
      // التنقّل بدل token صفري/متبدل بتبدل العارض.
      info->SetString("onyx_farbling_token", farbling_token_);
      if (private_window_)
        info->SetString("onyx_private_dir", private_dir_);
    }
    return info;
  }

  CefRefPtr<CefRequestContext> RequestContext() const {
    // خاصة بلا سياقها لا ترث العام (كوكيز/كاش العادية) أبدًا.
    if (private_window_) return request_context_;
    return request_context_ ? request_context_
                            : CefRequestContext::GetGlobalContext();
  }

  // المكونات المملوكة: كل مسؤولية عند مالكها.
  TabController& tabs() { return tab_controller_; }
  TabLifecycleController& lifecycle() { return lifecycle_controller_; }
  ChromeController& chrome() { return chrome_controller_; }
  TabStripController& strip() { return strip_controller_; }
  MenuController& menus() { return menu_controller_; }
  PageController& page() { return page_controller_; }
  FetchController& fetch() { return fetch_controller_; }
  WalletController& wallet() { return wallet_controller_; }
  HistoryController& history() { return history_controller_; }
  DownloadsController& downloads() { return downloads_controller_; }
  SessionController& session() { return session_controller_; }

 private:
  friend class TabController;
  friend class TabLifecycleController;
  friend class ChromeController;
  friend class TabStripController;
  friend class MenuController;
  friend class PageController;
  friend class FetchController;
  friend class WalletController;
  friend class HistoryController;
  friend class DownloadsController;
  friend class SessionController;

  void CloseWindow();

  bool private_window_;

  bool private_ok_ = false;

  std::string private_dir_;

  // موجة 15ب: token جلسة farbling (hex) لهذه النافذة.
  std::string farbling_token_;

  std::vector<InitialTab> initial_urls_;

  CefRefPtr<ShellClient> client_;

  CefRefPtr<CefRequestContext> request_context_;

  CefRefPtr<CefWindow> window_;

  CefRefPtr<CefPanel> content_;
  CefRefPtr<CefBrowserView> ext_view_;  // EXT-002 Chrome view

  bool closing_ = false;

  // TABR-09: إغلاق نهائي بعد حفظ الجلسة (CanClose يسمح)،
  // وحفظ أخير تم فعلًا (OnWindowDestroyed لا يعيده).
  bool close_final_ = false;
  // ترتيب الإعلان = عكس ترتيب الهدم: المكونات تُهدم قبل
  // النافذة/المحتوى كما كانت حقولها تُهدم قبلهما.
  DownloadsController downloads_controller_;
  ChromeController chrome_controller_;
  TabStripController strip_controller_;
  MenuController menu_controller_;
  PageController page_controller_;
  WalletController wallet_controller_;
  TabController tab_controller_;
  TabLifecycleController lifecycle_controller_;
  FetchController fetch_controller_;
  HistoryController history_controller_;
  SessionController session_controller_;

  IMPLEMENT_REFCOUNTING(ShellWindow);
};

// تعريفات inline لمكونات تحتاج ShellWindow كاملة (host_).
// S23-01 + C6-FIX-HOST (REVSEC-04): تنقّل onyx:// مسموح
// فقط إن كان التبويب الحالي صفحة داخلية صريحة عند
// المضيف (tab.url يضبطها LoadIntoTab/OpenTab قبل
// التحميل، وفعل المستخدم من شريط العنوان/القائمة يمر
// بهما مباشرة لا بهذه البوابة). الفارغ وabout:blank
// لم يعودا سماحًا: محتوى ويب يملك سياق about:blank أو
// تبويب لم يُحدَّث بعد لا يجتاز إلى فعل داخلي GET/POST.
inline bool TabController::InternalNavigationAllowed(int browser_id) {
    // FIX-C: متصفح اللوحة الجانبية داخلي ببنائه
    // (لا يحمل إلا صفحات onyx:// عندنا).
    if (host_->strip().SidebarPanelBrowser(browser_id)) return true;
    int i = TabIndexForBrowser(browser_id);
    if (i < 0) return false;
    const std::string& cur = tabs_[i].url;
    return cur.rfind("onyx://", 0) == 0;
  }

inline Tab* TabController::ActiveTab() {
    return tabs_.empty() ? nullptr : &tabs_[active_];
  }

inline CefRefPtr<CefBrowser> TabController::ActiveBrowser() {
    Tab* t = ActiveTab();
    return (t && t->view) ? t->view->GetBrowser() : nullptr;
  }

// REGR-06: تبويب داخلي برابطه onyx:// (إطاره data:
// لأن الصفحات الداخلية تُعرض DataUrl).
inline bool TabController::IsInternalTabBrowser(int browser_id) {
    int i = TabIndexForBrowser(browser_id);
    return i >= 0 && tabs_[i].url.rfind("onyx://", 0) == 0;
  }

inline int TabController::TabIndexForBrowser(int browser_id) {
    for (size_t i = 0; i < tabs_.size(); ++i)
      if (tabs_[i].browser_id == browser_id) return static_cast<int>(i);
    return -1;
  }

inline bool ChromeController::Rtl() const { return g_profile.Ar(); }

inline bool MenuController::MenuOpen() const { return menu_overlay_ != nullptr; }

inline bool PageController::PdfDrmUnlicensed(int browser_id) {
    int i = host_->tabs().TabIndexForBrowser(browser_id);
    return i >= 0 && host_->tabs().tabs_[i].pdf_drm_unlicensed;
  }

inline void PageController::SearchSelection(const std::string& text) {
    if (!text.empty()) host_->tabs().OpenTab(ResolveInput(text));
  }

inline void FetchController::NoteHttpsUpgradePending(int browser_id, const std::string& http_url,
                             int mode) {
    https_pending_[browser_id] = {http_url, mode};
  }

// S23-05: قياسي يرجع http عند فشل الترقية؛ صارم لا.
// يعيد رابط الرجوع أو فارغًا. العدّاد عند النجاح فقط.
inline std::string FetchController::HttpsFallbackFor(int browser_id, bool failed) {
    auto it = https_pending_.find(browser_id);
    if (it == https_pending_.end()) return "";
    std::string http_url = it->second.first;
    int mode = it->second.second;
    https_pending_.erase(it);
    if (!failed) {
      NoteHttpsUpgrade(onyx::HostOf(http_url));
      return "";
    }
    return mode == 1 ? http_url : "";
  }

inline int FetchController::SiteBlockedCount(const std::string& host) {
    if (host_->private_window_) {
      auto it = private_blocked_counts_.find(host);
      return it == private_blocked_counts_.end() ? 0 : it->second;
    }
    return static_cast<int>(onyx_site_blocked_count(host.c_str()));
  }

// موجة 15ب: تسجيل قرار في لوحة خاصة المحلية (نفس
// دلالة سجل Rust: عدّاد قسم + تفصيل مدمج بالتكرار
// بسقف 128)؛ يعيد false إن كان تكرارًا داخل نافذة
// إلغاء العدّ المسبق (مفتاح موقع+نوع+رابط).
inline bool FetchController::RecordPrivatePanel(const std::string& site_host,
                                                const std::string& label,
                                                int kind) {
    std::string seen_key =
        site_host + "\n" + std::to_string(kind) + "\n" + label;
    if (!private_blocked_seen_.insert(seen_key).second) return false;
    if (kind < 0 || kind > 4) kind = 0;
    private_panel_counters_[site_host].kind[kind] += 1;
    auto& entries = private_panel_entries_[site_host];
    for (auto& entry : entries) {
      if (entry.kind == kind && entry.label == label) {
        entry.count += 1;
        return true;
      }
    }
    if (entries.size() < 128)
      entries.push_back(PrivatePanelEntry{kind, label, 1});
    return true;
  }

inline void FetchController::NoteBlocked(bool third_party, const std::string& site_host,
                 const std::string& url, int kind) {
    if (host_->closing_) return;  // H1
    if (host_->private_window_) {
      if (!RecordPrivatePanel(site_host, url, kind)) {
        Log("BLOCKED_DUP_IGNORED", SafeUrlForLog(url));
        return;
      }
      blocked_here_ = ++private_blocked_counts_[site_host];
      host_->chrome().RequestCoalescedUi(false, true, false);  // H4
      return;
    }
    long long site_count =
        onyx_note_blocked_kind(site_host.c_str(), url.c_str(), kind);
    if (site_count < 0) {
      Log("BLOCKED_DUP_IGNORED", SafeUrlForLog(url));
      return;  // عدّ مسبق مكرر (R-04)
    }
    blocked_here_ = static_cast<int>(site_count);
    ++g_blocked_total;
    ++g_profile.ads_blocked;
    if (third_party) ++g_profile.trackers_blocked;
    // H4: كل طلب محجوب كان RefreshChrome + قراءة/كتابة
    // profile.txt كاملة؛ العدّاد والكروم يُجمَّعان الآن.
    host_->chrome().RequestCoalescedUi(false, true, false, true);
  }

// موجة 15ب: قرار لوحة (كوكي/HTTPS) يرفع عدّاد
// الموقع الكلي وسجل اللوحة بلا مسّ إحصاء إعلانات
// البروفايل. خيط UI فقط (المستدعون يرحّلون من IO).
inline void FetchController::NotePanelDecision(const std::string& site_host,
                                               const std::string& label,
                                               int kind) {
    if (host_->closing_ || site_host.empty()) return;
    if (host_->private_window_) {
      if (!RecordPrivatePanel(site_host, label, kind)) return;
      blocked_here_ = ++private_blocked_counts_[site_host];
      host_->chrome().RequestCoalescedUi(false, true, false);
      return;
    }
    long long site_count =
        onyx_note_blocked_kind(site_host.c_str(), label.c_str(), kind);
    if (site_count < 0) return;  // تكرار داخل النافذة
    blocked_here_ = static_cast<int>(site_count);
    host_->chrome().RequestCoalescedUi(false, true, false, false);
  }

// موجة 15ب: TSV لوحة الموقع للرسم بنفس صيغة سجل
// Rust في الحالتين، فاللوحة تحلّل مصدرًا واحد الشكل.
inline std::string FetchController::ShieldsPanelTsv(const std::string& host) {
    if (!host_->private_window_) {
      std::vector<char> buf(64 * 1024);
      int n = onyx_shields_panel_data(host.c_str(), buf.data(),
                                      static_cast<int>(buf.size()));
      if (n > 0) return std::string(buf.data(), static_cast<size_t>(n));
      Log("SHIELDS_PANEL_DATA_FAILED", host + " code=" + std::to_string(n));
      return "counters\t0\t0\t0\t0\t0\t0\n";
    }
    PrivatePanelCounters counters;
    auto cit = private_panel_counters_.find(host);
    if (cit != private_panel_counters_.end()) counters = cit->second;
    long long total = 0;
    for (long long v : counters.kind) total += v;
    std::string out = "counters";
    for (long long v : counters.kind) out += "\t" + std::to_string(v);
    out += "\t" + std::to_string(total) + "\n";
    auto eit = private_panel_entries_.find(host);
    if (eit != private_panel_entries_.end()) {
      for (const auto& entry : eit->second) {
        std::string label = entry.label;
        for (char& c : label)
          if (c == '\t' || c == '\n' || c == '\r') c = ' ';
        out += std::to_string(entry.kind) + "\t" +
               std::to_string(entry.count) + "\t" + label + "\n";
      }
    }
    return out;
  }

// موجة 15ب: تصفير موقع عند تنقّل لمضيف آخر يشمل
// اللوحة، والخاصة تُصفَّر محليًا لا في عدّادات
// العادية في Rust (كان التصفير يمسّ العادية من
// نافذة خاصة).
inline void FetchController::ResetSiteCounts(const std::string& host) {
    if (!host_->private_window_) {
      onyx_reset_site_count(host.c_str());
      return;
    }
    private_blocked_counts_.erase(host);
    private_panel_counters_.erase(host);
    private_panel_entries_.erase(host);
    std::string prefix = host + "\n";
    for (auto it = private_blocked_seen_.begin();
         it != private_blocked_seen_.end();) {
      if (it->rfind(prefix, 0) == 0)
        it = private_blocked_seen_.erase(it);
      else
        ++it;
    }
  }

inline void FetchController::NoteHttpsUpgrade(const std::string& site_host) {
    // موجة 15ب: الترقية الناجحة قرار لوحة قسم HTTPS
    // لموقعها (خاصة في لوحتها المحلية، عادية في سجل
    // Rust)؛ عدّاد بروفايل العادية وحده كما S6-04.
    if (!site_host.empty())
      NotePanelDecision(site_host, "https://" + site_host + "/", 4);
    if (host_->private_window_) return;
    ++g_profile.https_upgrades;
    host_->chrome().RequestCoalescedUi(false, false, false, true);  // H4
  }

inline int FetchController::BlockedHere() const { return blocked_here_; }

// LINK-05 (TEAM7-HOST): احتفاظ التاريخ في كل مسار حي
// عند المضيف — تحميل/تسجيل/استيراد/فعل تاريخ — بقاعدة
// Rust نفسها (افتراضي 90، -1 للأبد) من pref البروفايل.
// الأسطر الكاملة (وقت/رابط/عنوان) هي مصدر الحقيقة؛
// الحفظ لا يفقد الوقت والعنوان كما كان.
inline void HistoryController::RefreshHistoryFromLines() {
    history_.clear();
    history_pairs_.clear();
    for (const std::string& line : history_lines_) {
      size_t t1 = line.find('\t');
      size_t t2 = t1 == std::string::npos ? t1 : line.find('\t', t1 + 1);
      std::string url = t2 == std::string::npos
                            ? line
                            : line.substr(t1 + 1, t2 - t1 - 1);
      std::string title =
          t2 == std::string::npos ? "" : line.substr(t2 + 1);
      history_.push_back(url);
      history_pairs_.push_back({url, title});
    }
  }

inline void HistoryController::SaveHistory() {
    if (host_->private_window_) return;
    std::string content;
    for (auto& line : history_lines_) content += line + "\n";
    WriteFile0600Atomic(g_profile_dir + "/history.txt", content);
  }

// يعيد قراءة الملف (Rust قد كتبه استيرادًا/حذفًا) ثم
// يقصّ المنتهي ويعيد كتابته مقصوصًا إن قصّ شيئًا.
// خاصة لا تلمس سجل العادية أصلًا (S45-01).
inline void HistoryController::PruneHistoryRetention(const char* reason) {
    if (host_->private_window_) return;
    std::vector<std::string> lines;
    size_t userinfo_dropped = 0;
    std::ifstream in(g_profile_dir + "/history.txt");
    std::string line;
    while (std::getline(in, line)) {
      if (line.empty()) continue;
      // CORE-NTP-FRECENCY: سطر تاريخ يحمل userinfo
      // يُحذف كليًا لا يُنزع فيظهر موقعًا نظيفًا في
      // بلاطات الأكثر زيارة؛ تسجيلنا ينزع عند الكتابة
      // فلا سطر شرعي عندنا يحمله، ووجوده ملف قديم/
      // مزروع. (نزع TABR-01 باقٍ في مسارات التسجيل
      // والإشارات.)
      size_t t1 = line.find('\t');
      size_t t2 = t1 == std::string::npos ? t1 : line.find('\t', t1 + 1);
      std::string u = t2 == std::string::npos
                          ? line
                          : line.substr(t1 + 1, t2 - t1 - 1);
      if (StripUserinfo(u) != u) {
        ++userinfo_dropped;
        continue;
      }
      lines.push_back(line);
    }
    size_t pruned = PruneHistoryViaLink(
        &lines, static_cast<long long>(std::time(nullptr)),
        g_profile.history_retention_days);
    history_lines_ = lines;
    RefreshHistoryFromLines();
    if (userinfo_dropped > 0)
      Log("HISTORY_USERINFO_DROPPED",
          std::string(reason) +
              " count=" + std::to_string(userinfo_dropped));
    if (pruned > 0 || userinfo_dropped > 0) {
      SaveHistory();
    }
    if (pruned > 0) {
      Log("HISTORY_RETENTION_PRUNED",
          std::string(reason) + " count=" + std::to_string(pruned) +
              " pref_days=" +
              std::to_string(g_profile.history_retention_days));
    }
  }

inline void HistoryController::LoadHistory() { PruneHistoryRetention("load"); }

inline void HistoryController::ClearHistoryMemory() {
    history_.clear();
    history_pairs_.clear();
    history_lines_.clear();
  }

inline void HistoryController::AddBookmarkForActive() {
    if (host_->private_window_) {
      Log("PRIVATE_BOOKMARK_BLOCKED", "");
      return;
    }
    Tab* tab = host_->tabs().ActiveTab();
    if (!tab || tab->url.rfind("http", 0) != 0) return;
    std::string clean_url = StripUserinfo(tab->url);  // TABR-01
    for (auto& sc : g_profile.shortcuts)
      if (sc.second == clean_url) return;
    g_profile.shortcuts.push_back({tab->title, clean_url});
    SaveProfileNow();
    Stage45Action("bookmarks",
                  "action=add&title=" + UrlEncode(tab->title) +
                      "&url=" + UrlEncode(clean_url) + "&folder=",
                  g_profile_dir);  // عادية فقط: الخاصة محظورة أعلاه
    Log("BOOKMARK_ADDED", SafeUrlForLog(tab->url));
  }

// مجلد تنزيلات النافذة: خاصة في Downloads المستخدم،
// والعادية في download_dir المضبوط المطلق أو مجلدها.
inline std::string DownloadsController::DownloadDir() const {
    if (host_->private_window_)
      return std::string(std::getenv("HOME") ? std::getenv("HOME")
                                              : "/tmp") +
             "/Downloads";
    if (!g_profile.download_dir.empty() &&
        g_profile.download_dir[0] == '/')
      return g_profile.download_dir;
    return host_->DataDir() + "/downloads";
  }

