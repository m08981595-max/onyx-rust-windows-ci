// ONYX RUST — تقسيم وحدات ترجمة stage6_host.cc الأصلي (4021 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage6_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: ShellWindow: نافذة/تبويبات/تعليق/قوائم/جلسة/روابط داخلية/تنزيلات
#include "stage6_window.h"

class PdfCallback : public CefPdfPrintCallback {
 public:
  void OnPdfPrintFinished(const CefString& path, bool ok) override {
    Log("PDF_DONE", ok ? "ok=1" : "ok=0");  // WSKR-03/05: لا مسار
  }
 private:
  IMPLEMENT_REFCOUNTING(PdfCallback);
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
  Log("PDF_PRINT", "started");  // WSKR-03/05: لا مسار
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
    Log("DOWNLOAD_DANGEROUS_CONFIRMED",
        "id=" + std::to_string(id));  // WSKR-05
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
