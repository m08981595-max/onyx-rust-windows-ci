// ONYX RUST — تقسيم وحدات ترجمة stage6_host.cc الأصلي (4021 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage6_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: ShellWindow/ShellClient + نوافذ منبثقة ومرشحات
#pragma once
#include "stage6_host.h"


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
    int nn = onyx_permission_names(static_cast<int>(bits_), ar ? 1 : 0, names, sizeof(names));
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
