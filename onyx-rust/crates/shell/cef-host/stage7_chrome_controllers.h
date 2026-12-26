// ONYX RUST — موجة 9: تقسيم مسؤوليات ShellWindow إلى مكونات
// مملوكة حقيقية (حالة + دوال) على نمط BrowserView/controllers
// في Brave، بلا تغيير سلوك أو واجهة مستخدم. كل مكوّن يملك
// حالته ودوال مجاله، ويرجع للمضيف ShellWindow بمؤشر host_
// (عمره عمر النافذة نفسها) للمندوبين والحالة المشتركة.
#pragma once

#include "stage7_host.h"
#include "stage7_icon.h"
#include "stage7_popups.h"
#include "stage7_client.h"

// TEAM28: عميل كروم الويب (صفحة onyx-browser-ui.html
// نفسها). لا تنقّل أبدًا، لا قائمة سياق، مناطق سحب
// النافذة من CSS الكود، وجسر cefQuery محروس بمعرّف
// متصفح الكروم وحده في HandleChromeQuery.
class ChromeUiDelegate : public CefBrowserViewDelegate {
 public:
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  CefSize GetPreferredSize(CefRefPtr<CefView>) override {
    return CefSize(0, layout::kChromeUiHeight);
  }
  CefSize GetMinimumSize(CefRefPtr<CefView>) override {
    return CefSize(0, layout::kChromeUiHeight);
  }
  CefSize GetMaximumSize(CefRefPtr<CefView>) override {
    return CefSize(100000, layout::kChromeUiHeight);
  }
  IMPLEMENT_REFCOUNTING(ChromeUiDelegate);
};
class DownloadsViewDelegate : public CefBrowserViewDelegate {
 public:
  std::function<void(int)> on_browser;
  void OnBrowserCreated(CefRefPtr<CefBrowserView> view,
                        CefRefPtr<CefBrowser> browser) override {
    if (on_browser && browser) on_browser(browser->GetIdentifier());
  }
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  CefSize GetPreferredSize(CefRefPtr<CefView>) override {
    return CefSize(310, 270);
  }
  CefSize GetMinimumSize(CefRefPtr<CefView>) override {
    return CefSize(310, 270);
  }
  CefSize GetMaximumSize(CefRefPtr<CefView>) override {
    return CefSize(310, 270);
  }
  IMPLEMENT_REFCOUNTING(DownloadsViewDelegate);
};
class ChromeQueryHandler : public CefMessageRouterBrowserSide::Handler {
 public:
  std::function<bool(CefRefPtr<CefBrowser>, const std::string&)> on_query;
  bool OnQuery(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame>,
               int64_t, const CefString& request, bool,
               CefRefPtr<Callback> callback) override {
    if (on_query && on_query(browser, request.ToString())) {
      callback->Success("ok");
      return true;
    }
    return false;
  }
};
class ChromeUiClient : public CefClient,
                       public CefLoadHandler,
                       public CefRequestHandler,
                       public CefContextMenuHandler,
                       public CefDragHandler,
                       public CefLifeSpanHandler {
 public:
  // SUSPENDMEM: معرّف متصفح الكروم المتوقع؛ رسالة هوية
  // العارض لا تُقبل إلا من هذا المتصفح نفسه (العميل هذا
  // ملحق بعرض الكروم وحده أصلًا، والمعرّف تحقق ثانٍ).
  int chrome_browser_id = 0;
  // SUSPMR-04: لوحة التنزيلات المنبثقة تشارك عميل
  // الكروم؛ معرّف متصفحها المتوقع لهوية chrome-aux.
  int aux_browser_id = 0;
  // S900DR-01: هوية aux قد تصل قبل تعيين aux_browser_id
  // (OnBrowserCreated) أو بعد تصفيره عند الإغلاق/إعادة
  // الفتح بمعرّف جديد، والعارض يعلّم «بُلِّغ» عند
  // الإرسال فلا إعادة منه. فرعان: (أ) قبل التعيين
  // تُعلَّق الهوية بمفتاح متصفحها حتى التعيين أو مهلة
  // 10ث كما هوية التبويب؛ (ب) بعد الإغلاق تُقبل إن كان
  // المتصفح معيَّنًا aux من المضيف سابقًا (known list
  // محدودة 64، الأقدم يخرج) فلا رفض نهائي بسباق توقيت،
  // ومجهول لم يُعيَّن قط يبقى مرفوضًا بعد المهلة
  // (فشل مغلق؛ لا قبول جماعي عند الإغلاق).
  struct PendingAuxIdentity {
    int pid = 0;
    std::string start;
    int attempts = 0;
  };
  std::map<int, PendingAuxIdentity> pending_aux_identities_;
  std::vector<int> known_aux_browsers_;
  bool KnownAuxBrowser(int browser_id) const {
    return std::find(known_aux_browsers_.begin(),
                     known_aux_browsers_.end(),
                     browser_id) != known_aux_browsers_.end();
  }
  void LogAuxIdentity(int browser_id, const PendingAuxIdentity& pending) {
    Log("AUX_RENDERER",
        "pid=" + std::to_string(pending.pid) +
            " start=" + pending.start +
            " browser=" + std::to_string(browser_id));
  }
  void SetAuxBrowserId(int id) {
    aux_browser_id = id;
    if (id == 0) return;  // الإغلاق لا يمحو المعرفة ولا يقبل مجهولًا
    if (!KnownAuxBrowser(id)) {
      known_aux_browsers_.push_back(id);
      if (known_aux_browsers_.size() > 64)
        known_aux_browsers_.erase(known_aux_browsers_.begin());
    }
    // تعيين أي لوحة يفرّغ كل المعلّق: نوع chrome-aux
    // مزروع من المضيف في extra_info وعميله عميل الكروم
    // وحده فلا تصنعه صفحة، ولوحة أُغلقت قبل وصول
    // on_browser لها لن يُعيَّن معرفها أبدًا فتبقى هويتها
    // معلّقة حتى رفض المهلة (مقاس 2026-12-21: رفض واحد
    // و11 هوية من 12 فتحة). بلا تعيين لاحق يبقى الرفض
    // بعد المهلة فشلًا مغلقًا كما هو.
    for (auto& kv : pending_aux_identities_)
      LogAuxIdentity(kv.first, kv.second);
    pending_aux_identities_.clear();
  }
  void NoteAuxIdentity(int browser_id, int pid,
                       const std::string& start, int attempts) {
    if (KnownAuxBrowser(browser_id)) {
      LogAuxIdentity(browser_id, {pid, start, attempts});
      return;
    }
    if (attempts >= 20) {
      Log("CHROME_RENDERER_REJECTED",
          "kind=chrome-aux pid=" + std::to_string(pid) +
              " browser=" + std::to_string(browser_id) +
              " aux-id-timeout=1");
      pending_aux_identities_.erase(browser_id);
      return;
    }
    bool stored = true;
    if (pending_aux_identities_.size() >= 64 &&
        !pending_aux_identities_.count(browser_id)) {
      // S900DR-05: سقف pending لا يسقط صامتًا؛ المهمة
      // المؤجلة تحمل الهوية نفسها فتعيد المحاولة رغم
      // امتلاء الخريطة، والسجل يعلن الامتلاء.
      stored = false;
      Log("RENDERER_IDENTITY_PENDING_FULL",
          "kind=chrome-aux browser=" + std::to_string(browser_id));
    } else {
      pending_aux_identities_[browser_id] = {pid, start, attempts};
    }
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ChromeUiClient> self, int browser_id, int pid,
               std::string start, int attempts, bool stored) {
              auto it = self->pending_aux_identities_.find(browser_id);
              if (it != self->pending_aux_identities_.end())
                self->pending_aux_identities_.erase(it);
              else if (stored)
                return;  // قُبلت عند التعيين/الإغلاق؛ لا تكرار
              self->NoteAuxIdentity(browser_id, pid, start, attempts);
            },
            CefRefPtr<ChromeUiClient>(this), browser_id, pid, start,
            attempts + 1, stored),
        500);
  }
  CefRefPtr<CefMessageRouterBrowserSide> router;
  std::function<void()> on_loaded;
  std::function<void(const std::vector<CefDraggableRegion>&)>
      on_drag_regions;
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefRequestHandler> GetRequestHandler() override {
    return this;
  }
  CefRefPtr<CefContextMenuHandler> GetContextMenuHandler() override {
    return this;
  }
  CefRefPtr<CefDragHandler> GetDragHandler() override { return this; }
  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override {
    return this;
  }
  void OnLoadEnd(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame> frame,
                 int) override {
    if (frame->IsMain() && on_loaded) on_loaded();
  }
  bool OnBeforeBrowse(CefRefPtr<CefBrowser> browser,
                      CefRefPtr<CefFrame> frame,
                      CefRefPtr<CefRequest> request, bool, bool) override {
    std::string url = request->GetURL().ToString();
    if (url.rfind("data:text/html", 0) == 0) {
      if (router) router->OnBeforeBrowse(browser, frame);
      return false;
    }
    return true;  // الكروم لا يتنقل أبدًا
  }
  void OnRenderProcessTerminated(CefRefPtr<CefBrowser> browser,
                                 TerminationStatus, int,
                                 const CefString&) override {
    if (router) router->OnRenderProcessTerminated(browser);
  }
  bool OnProcessMessageReceived(
      CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
      CefProcessId source, CefRefPtr<CefProcessMessage> message) override {
    // SUSPENDMEM: هوية عملية عارض الكروم (pid+زمن بدء)
    // يبلّغها كود العارض الأصلي وحده؛ النوع زُرع في
    // extra_info عند إنشاء المتصفح من المضيف فلا تصنعه
    // صفحة ويب، والقبول مشروط بمطابقة متصفح الكروم.
    if (message->GetName() == "onyx-renderer-identity") {
      auto args = message->GetArgumentList();
      std::string kind =
          args->GetSize() > 0 ? args->GetString(0).ToString() : "";
      int pid = args->GetSize() > 1 ? args->GetInt(1) : 0;
      std::string start =
          args->GetSize() > 2 ? args->GetString(2).ToString() : "";
      // S900CR-05: start موجب رقمي صرف؛ -1 مرفوض.
      bool start_ok = !start.empty() && start != "0" &&
          start.find_first_not_of("0123456789") == std::string::npos;
      bool chrome_ok = kind == "chrome" && chrome_browser_id != 0 &&
          browser && browser->GetIdentifier() == chrome_browser_id;
      if (!browser || pid <= 0 || !start_ok ||
          (kind != "chrome" && kind != "chrome-aux")) {
        Log("CHROME_RENDERER_REJECTED",
            "kind=" + kind + " pid=" + std::to_string(pid));
        return true;
      }
      if (kind == "chrome-aux") {
        NoteAuxIdentity(browser->GetIdentifier(), pid, start, 0);
        return true;
      }
      if (!chrome_ok) {
        Log("CHROME_RENDERER_REJECTED",
            "kind=" + kind + " pid=" + std::to_string(pid));
        return true;
      }
      Log("CHROME_RENDERER",
          "pid=" + std::to_string(pid) + " start=" + start +
              " browser=" + std::to_string(browser->GetIdentifier()));
      return true;
    }
    return router &&
           router->OnProcessMessageReceived(browser, frame, source,
                                            message);
  }
  void OnBeforeClose(CefRefPtr<CefBrowser> browser) override {
    if (router) router->OnBeforeClose(browser);
  }
  void OnBeforeContextMenu(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                           CefRefPtr<CefContextMenuParams>,
                           CefRefPtr<CefMenuModel> model) override {
    model->Clear();
  }
  void OnDraggableRegionsChanged(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      const std::vector<CefDraggableRegion>& regions) override {
    if (on_drag_regions) on_drag_regions(regions);
  }
  IMPLEMENT_REFCOUNTING(ChromeUiClient);
};

// Downloads panel: frameless overlay window floating above the
// page under the toolbar icon (never pushes content / black band).
class DownloadsPopup : public CefWindowDelegate {
 public:
  DownloadsPopup(std::string html, CefRefPtr<ChromeUiClient> client,
                 CefRefPtr<CefRequestContext> context, CefRect bounds,
                 CefRefPtr<CefDictionaryValue> extra_info,
                 std::function<void()> on_close,
                 std::function<void(int)> on_browser)
      : html_(std::move(html)), client_(client), context_(context),
        bounds_(bounds), extra_info_(extra_info),
        on_close_(std::move(on_close)),
        on_browser_(std::move(on_browser)) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return bounds_;
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle("التنزيلات");
    window->SetBackgroundColor(CefColorSetARGB(255, 16, 16, 19));
    CefBrowserSettings settings;
    settings.background_color = CefColorSetARGB(255, 16, 16, 19);
    auto view = CefBrowserView::CreateBrowserView(
        client_, DataUrl(html_), settings, extra_info_,
        context_, [this]() {
          auto* d = new DownloadsViewDelegate();
          d->on_browser = on_browser_;
          return d;
        }());
    window->SetToFillLayout();
    window->AddChildView(view);
    browser_ = view->GetBrowser();
    if (browser_ && on_browser_)
      on_browser_(browser_->GetIdentifier());
    window->Show();
  }
  void OnWindowActivationChanged(CefRefPtr<CefWindow>, bool active) override {
    if (!active && !destroyed_ && window_) window_->Close();
  }
  void OnWindowDestroyed(CefRefPtr<CefWindow>) override {
    // موجة 17أ: مراجعة المنبثقات — لا أزرار هنا
    // (عرض ويب)، لكن Close بعد التدمير كان يلمس
    // نافذة ميتة؛ الحارس كما بقية النوافذ.
    destroyed_ = true;
    window_ = nullptr;
    browser_ = nullptr;
    if (on_close_) on_close_();
  }
  void Close() { if (!destroyed_ && window_) window_->Close(); }
  void UpdateDownloads(const std::string& rows_json, int active) {
    if (destroyed_ || !browser_) return;
    auto frame = browser_->GetMainFrame();
    if (frame)
      frame->ExecuteJavaScript(
          "window.__onyxDlUpdate&&__onyxDlUpdate(" + rows_json + "," +
              std::to_string(active) + ")",
          frame->GetURL(), 0);
  }
 private:
  bool destroyed_ = false;
  CefRefPtr<CefBrowser> browser_;
  std::string html_;
  CefRefPtr<ChromeUiClient> client_;
  CefRefPtr<CefRequestContext> context_;
  CefRect bounds_;
  CefRefPtr<CefDictionaryValue> extra_info_;
  std::function<void()> on_close_;
  std::function<void(int)> on_browser_;
  CefRefPtr<CefWindow> window_;
  IMPLEMENT_REFCOUNTING(DownloadsPopup);
};

// كروم الويب والتولبار وشريط العنوان والاقتراحات وتجميع تحديث الواجهة — يملكها ShellWindow.
class ChromeController {
 public:
  explicit ChromeController(ShellWindow* host) : host_(host) {}
  struct SuggestionRow { std::string kind, title, url; int tab_index = -1; };
  // CefButtonDelegate / CefMenuButtonDelegate / CefMenuModelDelegate
  void OnButtonPressed(CefRefPtr<CefButton> button) ;
  void OnButtonStateChanged(CefRefPtr<CefButton> button) ;
  // CefTextfieldDelegate
  bool OnKeyEvent(CefRefPtr<CefTextfield> field, const CefKeyEvent& event) ;
  // TEAM16-RECORDING: CEF 158 أضاف OnKeyboardEvent
  // وجعل OnKeyEvent مهجورًا؛ Enter شريط العنوان لم
  // يكن يصل المعالج القديم حيًا (كتابة تعمل وEnter
  // صامت، مقاس XTest). الجديد أولًا ويرجع true عند
  // المعالجة فلا يُجرَّب القديم لنفس الحدث، والقديم
  // يبقى مسارًا احتياطيًا بنفس المعالج المشترك.
  bool OnKeyboardEvent(CefRefPtr<CefTextfield> field,
                     const CefKeyboardInputEvent& event) ;
  bool HandleTextfieldKey(CefRefPtr<CefTextfield> field, int vk,
                        uint32_t modifiers);
  void OnAfterUserAction(CefRefPtr<CefTextfield> field) ;
  void NavigateActive(const std::string& input);
  // TEAM17-TAB-SIDEBAR: أزرار شريط التبويبات
  // (تبديل/إغلاق/مجموعة/جديد/طي عمودي) تنفيذها
  // يعيد بناء الشريط فيدمّر الزر المضغوط نفسه؛
  // تُؤجَّل لدورة UI التالية كصفوف القائمة.
  void HandleDeferredChromeButton(int id);
  void ShowSuggestions();
  void HideSuggestions();
  void ChooseSuggestion(size_t index);
  bool Rtl() const;
 CefRefPtr<CefLabelButton> MakeButton(const std::string& text, int id,
                                     int width, cef_color_t bg,
                                     cef_color_t fg);
  CefRefPtr<CefLabelButton> MakeIconButton(icon::Kind ic, int id,
                                         const std::string& name,
                                         cef_color_t fg = color::kWhite,
                                         int width = layout::kToolbarButton,
                                         // TEAM17: زر أدوات 28×28
                                         // (kToolbarButtonHeight)
                                         // لا 28×32 بارتفاع تبويب.
                                         int height = layout::kToolbarButton,
                                         int icon_size = layout::kToolbarIcon,
                                         const std::string& text = "");
  // TEAM20: زر كروم بصورة خلفية كاملة الحجم وhover مدوّر
  // (أزرار CEF ترسم لون الثيم فوق خلفيتها المضبوطة).
  CefRefPtr<CefLabelButton> MakeChromeIconButton(
    icon::Kind ic, int id, const std::string& name, cef_color_t fg,
    int width, int height, int glyph, cef_color_t bg,
    cef_color_t hover_fill = color::kChromeHover,
    cef_color_t outline = 0, cef_color_t grad_bottom = 0);
  // H4: تجميع إعادة بناء الشريط/تحديث الكروم/حفظ
  // الجلسة/عدّادات البروفايل من الأحداث عالية التكرار
  // (فتح مؤجل، تعليق جماعي، عنوان/تنقّل/حجب) في دفعة
  // واحدة بعد 250ms بدل إعادة بناء وحفظ لكل حدث
  // (O(n^2) عند فتح 24 تبويبًا). أفعال المستخدم المباشرة
  // (تفعيل/استئناف/فتح نشط) تبقى فورية كما كانت.
  void RequestCoalescedUi(bool strip, bool chrome, bool session,
                        bool profile_counters = false);
  void FlushCoalescedUi();
  void RefreshChrome();
  // TEAM28: كروم الويب من كود عبد الله نفسه.
  void BuildChromeUi(CefRefPtr<CefPanel> main_column);
  void ChromeLoaded();
  void SetChromeHeight(int height);
  bool HandleChromeQuery(CefRefPtr<CefBrowser> browser,
                       const std::string& json);
  void PushChromeState();
  void SetChromeDragRegions(
    const std::vector<CefDraggableRegion>& regions);
  std::string DisplayUrl(const Tab& tab);
  void ApplyToolbarCluster(int window_width);

 private:
  friend class ShellWindow;
  friend class TabController;
  friend class TabLifecycleController;
  friend class TabStripController;
  friend class MenuController;
  friend class PageController;
  friend class FetchController;
  friend class WalletController;
  friend class HistoryController;
  friend class DownloadsController;
  friend class SessionController;
  ShellWindow* host_;
  // TEAM18: سكة 42 + حد 1
  CefRefPtr<CefPanel> toolbar_;
  CefRefPtr<CefBrowserView> chrome_view_;
  CefRefPtr<CefPanel> chrome_panel_;
  SizedPanelDelegate* chrome_delegate_ = nullptr;
  int chrome_scale_milli_ = 1000;
  CefRefPtr<ChromeUiClient> chrome_client_;
  CefRefPtr<CefMessageRouterBrowserSide> chrome_router_;
  ChromeQueryHandler chrome_query_handler_;
  int chrome_browser_id_ = 0;
  bool chrome_ready_ = false;
  std::string last_chrome_state_js_;
  // SUSPMR-02 dedup
  int chrome_pill_x_ = 8;
  int chrome_pill_w_ = 0;
  CefRefPtr<CefTextfield> omnibox_;
  CefRefPtr<CefLabelButton> back_btn_, forward_btn_, shields_btn_;
  CefRefPtr<CefLabelButton> site_info_btn_;
  // TEAM18: شريحة هوية «ONYX RUST» داخل حبة العنوان
  // للصفحات الداخلية (مكان شريحة Chrome في الصورة)؛
  // للويب يظهر قفل/معلومات الموقع بدلها.
  CefRefPtr<CefLabelButton> identity_chip_;
  // TEAM22 حبة مرسومة
  CefRefPtr<CefPanel> omnibox_panel_;
  SizedPanelDelegate* omnibox_delegate_ = nullptr;
  int omnibox_width_ = 0;
  CefRefPtr<CefLabelButton> star_btn_;
  // TEAM17: أزرار عنقود التولبار الاختيارية تُخفى/
  // تظهر بمنطق Rust عند تغير عرض النافذة بلا قصّ.
  CefRefPtr<CefLabelButton> vertical_btn_, home_btn_, wallet_btn_,
    leo_btn_, extensions_btn_, profile_btn_;
  int toolbar_cluster_ = -1;
  CefRefPtr<CefMenuButton> menu_btn_;
  CefRefPtr<CefMenuButton> tab_search_btn_;
  CefRefPtr<CefOverlayController> suggest_overlay_;
  std::vector<SuggestionRow> suggestions_;
  int suggestion_sel_ = -1;
  // TEAM16-RECORDING: منع تنفيذ مزدوج إن وصلت
  // ضغطة واحدة RAWKEYDOWN+KEYDOWN أو عبر المسارين
  // الجديد/القديم (Enter فعل داخلي لا يُكرَّر).
  int last_textfield_vk_ = 0;
  double last_textfield_key_ms_ = -1e9;
  bool last_textfield_find_ = false;
  // TABR-04 انتظار لقطات الإغلاق
  // H4: حالة التجميع وكاشات قراءة القرص/الأيقونات.
  bool coalesce_flush_pending_ = false;
  bool coalesce_strip_ = false;
  bool coalesce_chrome_ = false;
  bool coalesce_session_ = false;
  bool profile_counters_dirty_ = false;
  long long coalesced_requests_ = 0;
  long long coalesced_flushes_ = 0;
  int chrome_icon_state_ = -1;
  // bit0 آمن، bit1 مفضلة
  std::string shields_count_text_ = "0";
  // TEAM22
  bool memory_saver_cached_ = false;
  std::string memory_saver_cache_key_;
  int memory_saver_mode_ = 1;
  double meminfo_read_s_ = -1e9;
  long long mem_total_kb_ = 0;
  long long mem_avail_kb_ = 0;
};

// شريط التبويبات والحبوب والعمودية والشريط الجانبي وشريط العلامات — يملكها ShellWindow.
class TabStripController {
 public:
  explicit TabStripController(ShellWindow* host) : host_(host) {}
  // TEAM14: أزرار زوايا الحبة المدوّرة (صورة قوس) حتى
  // يعيد hover توليدها بلون الحبة الجديد لا تبقى بلون قديم.
  struct PillCornerBtn {
  CefRefPtr<CefLabelButton> btn;
  bool left = true;
  bool top = true;
};
// TEAM20: صور أزرار الحبة (عادية/hover) حتى يبدّلها
// hover أي جزء فلا تبقى أزرار بلون قديم على حبة ملونة.
struct PillBtnImages {
  CefRefPtr<CefLabelButton> btn;
  CefRefPtr<CefImage> normal;
  CefRefPtr<CefImage> hover;
};
void ToggleVerticalTabs(bool persist = true);
void SetVerticalTabs(bool on, bool persist = true);
void ToggleVerticalCollapsed(bool persist = true);
void ToggleSidebar(bool persist = true);
void SetSidebar(bool on, bool persist = true);
// WAVE15-UI: وضع السكة ثلاثي Brave (on/autohide/off) فعليًا:
// autohide مخفية حتى تقترب الفأرة من حافة جهتها ثم تظهر،
// وتبتعد فتختفي (PollSidebarAutohide من استطلاع المؤشر
// القائم في PollTabDrag). قبلها كان الوضع يُحفظ فقط وتبقى
// السكة ظاهرة دائمًا ولا يُستعاد عند الإقلاع.
void SetSidebarMode(const std::string& mode, bool persist = true);
const std::string& SidebarMode() const { return sidebar_mode_; }
void PollSidebarAutohide(int pointer_x, int pointer_y);
CefRefPtr<CefPanel> MakeTabPill(size_t index, int width, bool vertical);
CefRefPtr<CefView> MakeGroupChip(size_t index, int width,
                                        int height, bool collapsed_label);
void RebuildTabStrip();
void RebuildBookmarksBar();
void RebuildSidebar();
// FIX-C: لوحة جانبية (Leo/Talk/Wallet) بعرض نسبي
// بجوار السكة كما Brave، بدل فتحها صفحة كاملة ضخمة.
// نفس الزر يغلق، وزر آخر يبدّل المحتوى في اللوحة.
void BuildSidebarPanel();
void ToggleSidebarPanel(const std::string& page);
void ShowSidebarPanel(const std::string& page);
void HideSidebarPanel();
bool SidebarPanelBrowser(int browser_id) const;
const std::string& SidebarPanelPage() const { return sidebar_panel_page_; }
void LayoutSidebarPanel();
// WAVE13-UI: إعادة ترتيب السكة/المحتوى/الإشارات عند
// تبديل اللغة حيًا داخل الجلسة بلا إعادة تشغيل.
void RelayoutDirection();

 private:
  friend class ShellWindow;
  friend class TabController;
  friend class TabLifecycleController;
  friend class ChromeController;
  friend class MenuController;
  friend class PageController;
  friend class FetchController;
  friend class WalletController;
  friend class HistoryController;
  friend class DownloadsController;
  friend class SessionController;
  ShellWindow* host_;
CefRefPtr<CefPanel> tab_strip_;
CefRefPtr<CefPanel> vtab_panel_;
CefRefPtr<CefPanel> sidebar_rail_;
CefRefPtr<CefPanel> sidebar_wrap_;
CefRefPtr<CefPanel> bookmarks_bar_;
// WAVE13-UI: صف المحتوى وحد السكة محفوظان لإعادة
// ترتيبهما عند تبديل الاتجاه حيًا.
CefRefPtr<CefPanel> content_row_;
CefRefPtr<CefLabelButton> sidebar_edge_;
// FIX-C: اللوحة الجانبية وعنوانها وعرضها؛ المتصفح
// يُنشأ مرة ويُعاد تحميله عند تبديل الصفحة.
CefRefPtr<CefPanel> sidebar_panel_;
SizedPanelDelegate* sidebar_panel_delegate_ = nullptr;
CefRefPtr<CefBrowserView> sidebar_panel_view_;
CefRefPtr<CefLabelButton> sidebar_panel_title_;
std::string sidebar_panel_page_;
int sidebar_panel_browser_id_ = 0;
bool vertical_tabs_ = false;
bool vertical_collapsed_ = false;
bool sidebar_on_ = false;
// WAVE15-UI: "on" | "autohide" | "off"؛ sidebar_on_ مرآة
// (mode != off) لبقية المستهلكين، والظهور الفعلي في
// autohide تحكمه autohide_visible_ وحدها.
std::string sidebar_mode_ = "off";  // CUSR-02 افتراضي Brave stable
bool autohide_visible_ = false;
int autohide_outside_polls_ = 0;
SizedPanelDelegate* vtab_delegate_ = nullptr;
size_t bookmarks_built_count_ = static_cast<size_t>(-1);
std::vector<std::pair<CefRefPtr<CefPanel>, cef_color_t>> pill_bgs_;
// TEAM13: أجزاء خلفية كل حبة (لوحة/صف/فواصل) وأزرارها
// حتى يلوّن hover الحبة كلها لا زر العنوان وحده.
std::map<size_t, std::vector<CefRefPtr<CefPanel>>> pill_hover_panels_;
std::map<size_t, std::vector<CefRefPtr<CefLabelButton>>> pill_hover_btns_;
std::map<size_t, std::vector<PillCornerBtn>> pill_corner_btns_;
std::map<size_t, std::vector<PillBtnImages>> pill_btn_images_;
// TEAM21: قطع جناحي التبويب (لوحة/عادي/hover) حتى
// يبدّل hover غير النشط شكله العائم مع بقية الحبة.
std::map<size_t,
         std::vector<std::tuple<CefRefPtr<CefPanel>, cef_color_t,
                                cef_color_t>>>
    pill_wing_segments_;
bool pill_color_task_pending_ = false;
bool bookmarks_bar_on_ = true;
};

// القوائم الداكنة وقائمة السياق والأوامر والاختصارات — يملكها ShellWindow.
class MenuController {
 public:
  explicit MenuController(ShellWindow* host) : host_(host) {}
  // TEAM12 VIS: قائمة داكنة overlay بهوية ONYX بدل
  // قائمة CEF الأصلية البيضاء؛ النموذج نفسه يتحول
  // لصفوف فلا يضيع أمر/حالة/قائمة فرعية.
  struct DarkMenuEntry {
  int command = 0;
  std::string label;
  // TEAM13: اختصار منفصل عند نهاية الاتجاه بلون
  // ثانوي (كان ملصقًا بالتسمية)، وحالة تمكين من
  // النموذج نفسه (المعطّل كان يظهر مفعّلًا).
  std::string accel;
  bool separator = false;
  bool checked = false;
  bool checkable = false;
  bool enabled = true;
  int submenu = -1;
  // PINP-06: صف إضافة في قائمة puzzle (فهرسها في
  // ext_menu_exts_) فيُرسم باسم يفتح popup وزر pin
  // منفصل وزر قائمة سياق كما الأصل؛ -1 لغيرها.
  int ext_index = -1;
};
void OnMenuButtonPressed(
    CefRefPtr<CefMenuButton> button, const CefPoint& point,
    CefRefPtr<CefMenuButtonPressedLock> lock) ;
void ExecuteCommand(CefRefPtr<CefMenuModel>, int command_id,
                    cef_event_flags_t) ;
bool HandleShortcutKey(int vk, bool ctrl, bool shift);
void ShowShieldsPanel();
// تكافؤ بصري: تبويبات/قوائم/اقتراحات/عمودية/شريط جانبي
void ShowTabMenu(CefRefPtr<CefMenuButton> button, const CefPoint& point);
// EXT-002.1 + PINP-06: قائمة puzzle كما الأصل:
// نقر اسم الإضافة يفتح popupها (غير المثبّتة أيضًا)،
// وزر pin منفصل يبدّل التثبيت، وزر ⋮ قائمة سياقها،
// ثم إدارة الإضافات.
void ShowExtensionsMenu(int anchor_x = -1, int anchor_y = -1);
// PINP-06: قائمة سياق إضافة (يمين أيقونتها المثبّتة
// أو ⋮ في puzzle): فتح popup/فعل، فك/تثبيت، إدارة،
// إزالة بتأكيد — لا فك فوري بالنقر اليمين.
void ShowExtContextMenu(const std::string& id, int anchor_x,
                        int anchor_y);
// PINP-06: فعل أيقونة/اسم إضافة: popup فقاعة إن وُجد،
// وبلا popup إعلان صريح بلا مدير صامت (onClicked
// الأصلي غير متاح محليًا في CEF Alloy، باقٍ مرقم).
void OpenExtAction(const onyx_ext::NativeExtension& e, int anchor_x,
                   int anchor_y);
// CORE-EXT-PIN-POPUP: فقاعة popup الإضافة overlay
// داخل النافذة الرئيسية ملتصقة بأيقونتها (لا نافذة
// مدير)، تُغلق بنقر خارجي/Escape/إلغاء تفعيل/تبديل
// تبويب كما فقاعة Brave؛ نقر الأيقونة ثانية يبدّلها.
void ShowExtPopup(const std::string& url, int anchor_x, int anchor_y);
void DismissExtPopup(const std::string& reason);
// CORE-EXT-POPUP-ADAPTIVE: قياس محتوى popup وصل من
// حقن القياس؛ يُحبس بحدّي الأصل 25x25..800x600
// والنافذة الحية وتُعاد تحجيم الفقاعة ملتصقة
// بمرساتها. رابط غير المفتوحة أو خاصة أو مغلقة
// يُرفض بلا أثر.
void ApplyExtPopupContentSize(const std::string& url, int content_w,
                              int content_h, int scroll_w,
                              int scroll_h, int client_w,
                              int client_h);
bool ExtPopupOpen() const;
// PINP-05: طبقة النقر الخارجي تتبع أبعاد النافذة
// الحية عند كل فتح وتغيير حجم، لا أبعاد أول فتح.
void ResizeExtPopupScrim(int width, int height);
// PINPR-05: طبقة نقر القائمة الداكنة كذلك تتبع حدود
// النافذة الحية عند الفتح وتغيير الحجم، لا أبعاد
// g_opt الأولية.
void ResizeDarkMenuScrim(int width, int height);
// PINPR-07: الفقاعة المفتوحة تتبع مرساة أيقونتها عند
// تغيير حجم النافذة فتبقى ملتصقة بها.
void RepositionExtPopup(int width, int height);
// PINPRR-04: القائمة الداكنة المفتوحة تتبع مرساها
// عند تغيير الحجم (محاذاة يمين تتحرك بفرق العرض،
// ويسار ثابتة) محبوسة داخل النافذة، وscrim كما هو.
void RepositionDarkMenu(int width, int height);
// PINPR-04/06: إعلان مرئي للمستخدم (معطّلة/بلا
// popup) قائمة إشعار بنص كامل، لا فقاعة خطأ ولا
// مدير صامت ولا سجل وحده.
void ShowExtNotice(const onyx_ext::NativeExtension& e,
                   const std::string& kind, int anchor_x,
                   int anchor_y);
std::vector<std::string> ext_menu_ids_;
std::vector<onyx_ext::NativeExtension> ext_menu_exts_;
std::string ext_ctx_id_;
// PINPRRRRR-02: اسم الإضافة كما ظهر عند فتح قائمة
// سياقها؛ رفض pin قد يُخرجها من Installed (تعارض
// Secure) فإعادة الاستعلام وحدها تعرض المعرّف الخام.
std::string ext_ctx_name_;
std::vector<DarkMenuEntry> ConvertMenu(CefRefPtr<CefMenuModel> model);
void ShowDarkMenu(CefRefPtr<CefMenuModel> model, bool align_right,
                  const std::string& kind);
// TEAM16-RECORDING: تنفيذ صف قائمة داكنة مؤجل
// لدورة UI التالية (انظر OnButtonPressed).
void HandleDarkMenuRow(int id, int generation);
// TEAM13: قائمة سياق صفحة الويب نفسها داكنة overlay
// عند نقطة النقر؛ النموذج الافتراضي+قسم ONYX كما
// هو، والاختيار يعود عبر callback فينفذ CEF الأمر
// الافتراضي أو OnContextMenuCommand لأوامرنا.
void ShowContextMenu(CefRefPtr<CefMenuModel> model, int browser_id,
                     int view_x, int view_y,
                     CefRefPtr<CefRunContextMenuCallback> callback);
void RenderDarkMenu(const std::vector<DarkMenuEntry>& entries,
                    const std::string& title);
void HideDarkMenu();
// TEAM14: إغلاق القائمة بسبب معلن (نقر خارجي/Esc/
// إلغاء تفعيل النافذة) كما Brave؛ HideDarkMenu وحدها
// للتبديل/الاختيار بلا سجل سبب.
void DismissDarkMenu(const std::string& reason);
bool MenuOpen() const;
void ShowGroupEditor(int group_id);
void ShowSiteInfo();
void ShowPermissionPrompt(
    const std::string& origin, uint32_t bits,
    CefRefPtr<CefPermissionPromptCallback> callback);
bool HandleAccelerator(int command_id);

 private:
  friend class ShellWindow;
  friend class TabController;
  friend class TabLifecycleController;
  friend class ChromeController;
  friend class TabStripController;
  friend class PageController;
  friend class FetchController;
  friend class WalletController;
  friend class HistoryController;
  friend class DownloadsController;
  friend class SessionController;
  ShellWindow* host_;
CefRefPtr<CefOverlayController> menu_overlay_;
// TEAM14: طبقة نقر خارجي شفافة بملء النافذة تحت
// القائمة؛ نقرها يغلق القائمة ويبتلع النقرة كما
// Brave (لا يفعّل رابطًا تحتها).
CefRefPtr<CefOverlayController> menu_scrim_overlay_;
CefRefPtr<CefLabelButton> menu_scrim_view_;
// CORE-EXT-PIN-POPUP: فقاعة popup وطبقة نقرها الخارجي
// ومتصفحها (يُنشأ مرة ويُعاد تحميله) وجيل إغلاقها.
CefRefPtr<CefOverlayController> ext_popup_overlay_;
CefRefPtr<CefOverlayController> ext_popup_scrim_overlay_;
CefRefPtr<CefLabelButton> ext_popup_scrim_view_;
CefRefPtr<CefBrowserView> ext_popup_view_;
std::string ext_popup_url_;
int ext_popup_generation_ = 0;
// PINPR-07: مرساة الأيقونة وعرض النافذة عند الفتح؛
// بهما تتبع الفقاعة أيقونتها عند تغيير الحجم.
int ext_popup_anchor_x_ = -1;
int ext_popup_anchor_y_ = -1;
int ext_popup_win_w_ = 0;
// CORE-EXT-POPUP-ADAPTIVE: آخر قياس محتوى مقبول
// للفقاعة المفتوحة (0 = لم يُقس بعد فالافتراضي
// 360x540)؛ يُصفَّر عند كل فتح وإغلاق فلا يرث
// popup حجم سابقه، ويبقى عند إعادة موضعة النافذة.
int ext_popup_content_w_ = 0;
int ext_popup_content_h_ = 0;
// TEAM14: جيل القائمة؛ إغلاق مؤجل لا يغلق قائمة فُتحت
// بعده في نفس دورة الأحداث.
int menu_generation_ = 0;
std::vector<DarkMenuEntry> menu_root_;
std::vector<std::vector<DarkMenuEntry>> menu_subs_;
std::vector<std::string> menu_sub_titles_;
std::string menu_kind_;
bool menu_align_right_ = true;
// TEAM13: مرساة القائمة الحالية بإحداثيات النافذة
// وارتفاعها الأقصى المتاح، وcallback قائمة السياق
// المعلّق (يُلغى عند الإخفاء بلا اختيار، ويُستكمل
// مرة واحدة عند الاختيار).
int menu_anchor_x_ = 8;
int menu_anchor_y_ = 76;
int menu_avail_h_ = 0;
// EXT-002.1.1: عرض خاص لقائمة puzzle (300) بدل
// عرض القائمة العامة 390/501؛ 0 = العرض العام.
int menu_width_ = 0;
int menu_win_w_ = 0;  // عرض النافذة عند فتح القائمة
int ext_menu_anchor_x_ = -1;
int ext_menu_anchor_y_ = -1;
CefRefPtr<CefRunContextMenuCallback> ctx_menu_callback_;
// FIX-C: أزرار صفّي التحكم المدمجين لتحديثها في
// مكانها بلا إغلاق القائمة (تكبير +/−/% وثلاثي
// الشريط الجانبي كما Brave: تنتظر حتى ينتهي).
CefRefPtr<CefLabelButton> menu_zoom_pct_btn_;
std::vector<CefRefPtr<CefLabelButton>> menu_sidebar_btns_;
CefRefPtr<ShieldsPopup> shields_popup_;
};

