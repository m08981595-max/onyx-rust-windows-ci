// ONYX RUST — مضيف مرحلة 1: Shell بشكل Brave فوق CEF Alloy (Linux إثباتًا).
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
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <string>
#include <vector>

#include "sandbox_gate.h"

#include "include/base/cef_callback.h"
#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_color_ids.h"
#include "include/cef_client.h"
#include "include/cef_command_line.h"
#include "include/cef_display_handler.h"
#include "include/cef_keyboard_handler.h"
#include "include/cef_load_handler.h"
#include "include/cef_menu_model.h"
#include "include/cef_menu_model_delegate.h"
#include "include/cef_render_process_handler.h"
#include "include/cef_request_context.h"
#include "include/cef_request_handler.h"
#include "include/cef_resource_request_handler.h"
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
};
static Options g_opt;
static int g_blocked_total = 0;
static int g_windows_open = 0;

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

// مرآة مبسطة لمنطق omnibox.rs: داخلي، رابط كامل، مضيف، بحث.
static std::string ResolveInput(const std::string& raw) {
  size_t b = raw.find_first_not_of(" \t");
  if (b == std::string::npos) return "onyx://newtab";
  size_t e = raw.find_last_not_of(" \t");
  std::string s = raw.substr(b, e - b + 1);
  if (s.rfind("onyx://", 0) == 0) return s;
  if (s.find("://") != std::string::npos) return s;
  bool has_space = s.find(' ') != std::string::npos;
  bool has_dot = s.find('.') != std::string::npos;
  bool local = s.rfind("localhost", 0) == 0 || s.rfind("127.", 0) == 0;
  if (!has_space && (has_dot || local)) {
    return (local ? "http://" : "https://") + s;
  }
  return "onyx://search?q=" + UrlEncode(s);
}

static const char* kPageCss =
    "body{background:#0a0a0a;color:#fff;font-family:sans-serif;margin:0}"
    "a{color:#fff}h1{font-size:28px}.muted{color:#a8a8a8}";

static std::string StartPageHtml(int blocked) {
  std::string h = "<!doctype html><html><head><meta charset=utf-8>"
                  "<title>New Tab</title><style>";
  h += kPageCss;
  h += ".wrap{max-width:760px;margin:90px auto;text-align:center}"
       ".logo{font-size:56px;font-weight:800;letter-spacing:2px}"
       ".logo span{background:#fff;color:#000;padding:0 12px}"
       "form{margin:36px 0}input{width:78%;height:44px;border-radius:22px;"
       "border:1px solid #404040;background:#1a1a1a;color:#fff;"
       "padding:0 20px;font-size:16px;outline:none}"
       ".grid{display:flex;gap:12px;justify-content:center;flex-wrap:wrap}"
       ".card{width:104px;height:84px;background:#1a1a1a;border:1px solid "
       "#404040;border-radius:12px;display:flex;flex-direction:column;"
       "align-items:center;justify-content:center;text-decoration:none;"
       "font-size:14px}.card b{font-size:26px}"
       ".stats{margin-top:44px;color:#a8a8a8;font-size:14px}"
       "</style></head><body><div class=wrap>"
       "<div class=logo>ONYX <span>RUST</span></div>"
       "<p class=muted>Your browser — black and white</p>"
       "<form action=\"onyx://search\" method=get>"
       "<input name=q placeholder=\"Search or type a URL\" autofocus></form>"
       "<div class=grid>";
  struct Shortcut { const char* title; const char* url; };
  static const Shortcut kShortcuts[] = {
      {"YouTube", "https://www.youtube.com"}, {"GitHub", "https://github.com"},
      {"Wikipedia", "https://www.wikipedia.org"}, {"X", "https://x.com"},
      {"Reddit", "https://www.reddit.com"}, {"News", "https://news.google.com"}};
  for (const auto& s : kShortcuts) {
    h += "<a class=card href=\"";
    h += s.url;
    h += "\"><b>";
    h += s.title[0];
    h += "</b>";
    h += s.title;
    h += "</a>";
  }
  h += "</div><p class=stats>Shields blocked " + std::to_string(blocked) +
       " trackers this session</p></div></body></html>";
  return h;
}

static std::string InternalPageHtml(const std::string& page,
                                    const std::vector<std::string>& history,
                                    bool bookmarks_bar) {
  std::string h = "<!doctype html><html><head><meta charset=utf-8><title>";
  h += page;
  h += "</title><style>";
  h += kPageCss;
  h += ".wrap{max-width:760px;margin:48px auto;padding:0 24px}"
       ".row{padding:12px 0;border-bottom:1px solid #262626}"
       "</style></head><body><div class=wrap>";
  if (page == "Settings") {
    h += "<h1>Settings</h1>"
         "<div class=row>Appearance — ONYX RUST black and white</div>"
         "<div class=row>Search engine — Brave Search</div>"
         "<div class=row>Shields — on by default</div>"
         "<div class=row>Bookmarks bar — ";
    h += bookmarks_bar ? "shown on New Tab" : "hidden";
    h += " <a href=\"onyx://settings?toggle=bookmarks\">toggle</a></div>"
         "<p class=muted>Stage 1 settings surface; full settings are "
         "stage 2.</p>";
  } else if (page == "History") {
    h += "<h1>History</h1>";
    if (history.empty()) h += "<p class=muted>No history yet.</p>";
    for (const auto& u : history) {
      h += "<div class=row><a href=\"" + HtmlEscape(u) + "\">" +
           HtmlEscape(u) + "</a></div>";
    }
  } else if (page == "Bookmarks") {
    h += "<h1>Bookmarks</h1>"
         "<div class=row><a href=\"https://www.youtube.com\">YouTube</a></div>"
         "<div class=row><a href=\"https://github.com\">GitHub</a></div>"
         "<div class=row><a href=\"https://www.wikipedia.org\">Wikipedia</a>"
         "</div>";
  } else if (page == "Downloads") {
    h += "<h1>Downloads</h1><p class=muted>No downloads yet. Download "
         "manager is stage 4.</p>";
  }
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
  ShieldsPopup(std::string site, int blocked)
      : site_(std::move(site)), blocked_(blocked) {}
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_ALLOY;
  }
  bool IsFrameless(CefRefPtr<CefWindow>) override { return true; }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return CefRect(g_opt.width - 340, 84, 320, 200);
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
    auto add = [&](const std::string& text, cef_color_t fg) {
      auto btn = CefLabelButton::CreateLabelButton(this, text);
      btn->SetBackgroundColor(color::kSurface);
      btn->SetEnabledTextColors(fg);
      btn->SetEnabled(false);
      btn->SetHorizontalAlignment(CEF_HORIZONTAL_ALIGNMENT_LEFT);
      btn->SetMinimumSize(CefSize(288, 32));
      btn->SetMaximumSize(CefSize(288, 32));
      btn->SetFontList("sans-serif, 14px");
      window->AddChildView(btn);
    };
    add("Shields", color::kWhite);
    add(site_.substr(0, 42), color::kMuted);
    add("Trackers blocked: " + std::to_string(blocked_), color::kWhite);
    add("Protection on for this site", color::kMuted);
    window->Show();
  }
  void OnButtonPressed(CefRefPtr<CefButton>) override {}
  void Close() {
    if (window_) window_->Close();
  }

 private:
  std::string site_;
  int blocked_;
  CefRefPtr<CefWindow> window_;
  IMPLEMENT_REFCOUNTING(ShieldsPopup);
};

class ShellWindow;

// عميل محرك واحد لكل نافذة: اعتراض وحجب، عناوين، اختصارات صفحة.
class ShellClient : public CefClient,
                    public CefLifeSpanHandler,
                    public CefLoadHandler,
                    public CefDisplayHandler,
                    public CefRequestHandler,
                    public CefResourceRequestHandler,
                    public CefKeyboardHandler {
 public:
  explicit ShellClient(ShellWindow* shell) : shell_(shell) {}
  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefDisplayHandler> GetDisplayHandler() override { return this; }
  CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }
  CefRefPtr<CefKeyboardHandler> GetKeyboardHandler() override { return this; }
  CefRefPtr<CefResourceRequestHandler> GetResourceRequestHandler(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest>,
      bool, bool, const CefString&, bool&) override {
    return this;
  }
  CefResourceRequestHandler::ReturnValue OnBeforeResourceLoad(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request, CefRefPtr<CefCallback>) override;
  bool OnBeforeBrowse(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                      CefRefPtr<CefRequest> request, bool, bool) override;
  void OnAfterCreated(CefRefPtr<CefBrowser> browser) override;
  void OnBeforeClose(CefRefPtr<CefBrowser> browser) override;
  void OnLoadEnd(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                 int status) override;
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
};

enum ButtonId {
  kBtnBack = 1, kBtnForward, kBtnReload, kBtnHome, kBtnShields, kBtnNewTab,
  kBtnMin, kBtnMax, kBtnCloseWin, kBtnTabBase = 100, kBtnTabCloseBase = 1000,
};
enum MenuId {
  kMenuNewTab = 1, kMenuPrivate, kMenuBookmarks, kMenuHistory,
  kMenuDownloads, kMenuSettings, kMenuFind, kMenuExit,
};
enum AcceleratorId {
  kAccelNewTab = 1, kAccelCloseTab, kAccelOmnibox, kAccelReload,
  kAccelFind, kAccelZoomIn, kAccelZoomOut, kAccelZoomReset, kAccelReopen,
};

class ShellWindow : public CefWindowDelegate,
                    public CefTextfieldDelegate,
                    public CefMenuButtonDelegate,
                    public CefMenuModelDelegate,
                    public CefBrowserViewDelegate {
 public:
  ShellWindow(bool private_window, std::vector<std::string> initial_urls)
      : private_window_(private_window),
        initial_urls_(std::move(initial_urls)) {
    client_ = new ShellClient(this);
    if (private_window_) {
      CefRequestContextSettings settings;
      // بلا cache_path: سياق في الذاكرة (نافذة خاصة أساسية).
      request_context_ = CefRequestContext::CreateContext(settings, nullptr);
    }
  }

  void Create() {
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
  bool HandleInternalUrl(int browser_id, const std::string& url);
  bool InternalNavigationAllowed(int browser_id) {
    int i = TabIndexForBrowser(browser_id);
    if (i < 0) return false;
    const std::string& cur = tabs_[i].url;
    return cur.rfind("onyx://", 0) == 0 || cur.empty() ||
           cur == "about:blank";
  }
  bool HandleShortcutKey(int vk, bool ctrl, bool shift);
  void NoteBlocked() {
    ++blocked_here_;
    ++g_blocked_total;
    RefreshChrome();
  }

  void OpenTab(const std::string& url, bool activate = true);
  void CloseTab(size_t index);
  void ActivateTab(size_t index);
  void NavigateActive(const std::string& input);
  void ShowShieldsPanel();
  void ShowFindBar();
  void ApplyStateForScreenshot();
  void SaveSession();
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
  std::vector<std::string> initial_urls_;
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
  std::vector<std::string> closed_urls_;
  std::vector<std::string> history_;
  size_t active_ = 0;
  bool bookmarks_bar_on_ = true;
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

  back_btn_ = MakeButton("<", kBtnBack, layout::kToolbarButton, color::kBg,
                         color::kWhite);
  forward_btn_ = MakeButton(">", kBtnForward, layout::kToolbarButton,
                            color::kBg, color::kWhite);
  auto reload_btn = MakeButton("R", kBtnReload, layout::kToolbarButton,
                               color::kBg, color::kWhite);
  auto home_btn = MakeButton("Home", kBtnHome, 52, color::kBg, color::kWhite);
  toolbar_->AddChildView(back_btn_);
  toolbar_->AddChildView(forward_btn_);
  toolbar_->AddChildView(reload_btn);
  toolbar_->AddChildView(home_btn);

  omnibox_ = CefTextfield::CreateTextfield(this);
  omnibox_->SetPlaceholderText("Search or type a URL");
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
  toolbar_->AddChildView(shields_btn_);
  menu_btn_ = CefMenuButton::CreateMenuButton(this, "Menu");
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

  if (initial_urls_.empty()) initial_urls_.push_back("onyx://newtab");
  // النافذة تظهر بأول تبويب فورًا وبقية التبويبات بعدها، حتى لا
  // يحبس إنشاء متصفحات كثيرة أول رسم (قياس 10 تبويبات أظهر ذلك).
  OpenTab(initial_urls_[0], false);
  ActivateTab(0);
  window->Show();
  if (initial_urls_.size() > 1) {
    std::vector<std::string> rest(initial_urls_.begin() + 1,
                                  initial_urls_.end());
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ShellWindow> self, std::vector<std::string> urls) {
              for (const auto& url : urls) self->OpenTab(url, false);
              self->ActivateTab(0);
              Log("TABS_OPENED_DEFERRED",
                  std::to_string(urls.size()) + " extra tab(s)");
            },
            CefRefPtr<ShellWindow>(this), rest),
        50);
  }
  Log("WINDOW_SHOWN", "tabs=" + std::to_string(tabs_.size()) +
                          (private_window_ ? " private" : ""));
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
  --g_windows_open;
  Log("WINDOW_DESTROYED", "open=" + std::to_string(g_windows_open));
  if (g_windows_open <= 0) CefQuitMessageLoop();
}

void ShellWindow::CloseWindow() {
  SaveSession();
  for (auto& tab : tabs_) {
    if (tab.view && tab.view->GetBrowser())
      tab.view->GetBrowser()->GetHost()->CloseBrowser(true);
  }
  if (window_) window_->Close();
}

std::string ShellWindow::DisplayUrl(const Tab& tab) { return tab.url; }

void ShellWindow::LoadIntoTab(Tab& tab, const std::string& url) {
  tab.url = url;
  std::string load = url;
  if (url == "onyx://newtab") {
    tab.title = "New Tab";
    load = DataUrl(StartPageHtml(g_blocked_total));
  } else if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(7);
    std::string name = page == "settings"    ? "Settings"
                       : page == "history"   ? "History"
                       : page == "bookmarks" ? "Bookmarks"
                                             : "Downloads";
    tab.title = name;
    load = DataUrl(InternalPageHtml(name, history_, bookmarks_bar_on_));
  }
  if (tab.view && tab.view->GetBrowser()) {
    tab.view->GetBrowser()->GetMainFrame()->LoadURL(load);
  }
  RefreshChrome();
  SaveSession();
}

void ShellWindow::OpenTab(const std::string& url, bool activate) {
  Tab tab;
  tab.url = url;
  CefBrowserSettings settings;
  settings.background_color = color::kBg;
  std::string load = url;
  if (url == "onyx://newtab") {
    load = DataUrl(StartPageHtml(g_blocked_total));
  } else if (url.rfind("onyx://", 0) == 0) {
    std::string page = url.substr(7);
    std::string name = page == "settings"    ? "Settings"
                       : page == "history"   ? "History"
                       : page == "bookmarks" ? "Bookmarks"
                                             : "Downloads";
    tab.title = name;
    load = DataUrl(InternalPageHtml(name, history_, bookmarks_bar_on_));
  }
  tab.view = CefBrowserView::CreateBrowserView(client_, load, settings,
                                               nullptr, request_context_, this);
  tab.view->SetVisible(false);
  content_->AddChildView(tab.view);
  if (tab.view->GetBrowser())
    tab.browser_id = tab.view->GetBrowser()->GetIdentifier();
  tabs_.push_back(tab);
  size_t index = tabs_.size() - 1;
  Log("TAB_OPENED", url + " count=" + std::to_string(tabs_.size()));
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
  active_ = index;
  for (size_t i = 0; i < tabs_.size(); ++i) {
    if (tabs_[i].view) tabs_[i].view->SetVisible(i == active_);
  }
  RebuildTabStrip();
  RefreshChrome();
  if (window_) window_->Layout();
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
    if (title.size() > 26) title = title.substr(0, 26);
    auto btn = MakeButton(title, kBtnTabBase + static_cast<int>(i),
                          std::max(32, width - 28),
                          active ? color::kWhite : color::kSurface,
                          active ? color::kWhite : color::kMuted);
    btn->SetHorizontalAlignment(CEF_HORIZONTAL_ALIGNMENT_LEFT);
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
    shields_btn_->SetText("Shields (" + std::to_string(blocked_here_) + ")");
  }
  if (bookmarks_bar_) {
    bookmarks_bar_->SetVisible(bookmarks_bar_on_ &&
                               tab->url == "onyx://newtab");
  }
  if (window_) window_->Layout();
}

void ShellWindow::NavigateActive(const std::string& input) {
  Tab* tab = ActiveTab();
  if (!tab) return;
  std::string url = ResolveInput(input);
  Log("NAVIGATE", url);
  if (url.rfind("onyx://", 0) == 0) {
    LoadIntoTab(*tab, url);
    return;
  }
  tab->url = url;
  history_.push_back(url);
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
  model->AddItem(kMenuHistory, "History");
  model->AddItem(kMenuDownloads, "Downloads");
  model->AddSeparator();
  model->AddItem(kMenuFind, "Find in page\tCtrl+F");
  model->AddItem(kMenuSettings, "Settings");
  model->AddSeparator();
  model->AddItem(kMenuExit, "Exit");
  button->ShowMenu(model, point, CEF_MENU_ANCHOR_TOPRIGHT);
}

void ShellWindow::ExecuteCommand(CefRefPtr<CefMenuModel>, int command_id,
                                 cef_event_flags_t) {
  switch (command_id) {
    case kMenuNewTab: OpenTab("onyx://newtab"); break;
    case kMenuPrivate: {
      auto* priv = new ShellWindow(true, {"onyx://newtab"});
      priv->Create();
      Log("PRIVATE_WINDOW", "opened");
      break;
    }
    case kMenuBookmarks: NavigateActive("onyx://bookmarks"); break;
    case kMenuHistory: NavigateActive("onyx://history"); break;
    case kMenuDownloads: NavigateActive("onyx://downloads"); break;
    case kMenuSettings: NavigateActive("onyx://settings"); break;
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
  shields_popup_ = new ShieldsPopup(tab ? tab->url : "", blocked_here_);
  CefWindow::CreateTopLevelWindow(shields_popup_);
  Log("SHIELDS_PANEL", "blocked=" + std::to_string(blocked_here_));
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

void ShellWindow::SaveSession() {
  if (g_opt.session_file.empty() || private_window_) return;
  std::ofstream out(g_opt.session_file, std::ios::trunc);
  if (!out) return;
  for (const auto& tab : tabs_) out << tab.url << "\n";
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
    if (tab.browser_id == 0) {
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
                      " status=" + std::to_string(status) + " " + url);
  RefreshChrome();
  if (i == static_cast<int>(active_)) {
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce([](CefRefPtr<ShellWindow> self) {
          self->ApplyStateForScreenshot();
        }, CefRefPtr<ShellWindow>(this)),
        600);
  }
}
void ShellWindow::AddressChanged(int browser_id, const std::string& url) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return;
  if (url.rfind("data:", 0) != 0) {
    tabs_[i].url = url;
    if (history_.empty() || history_.back() != url) history_.push_back(url);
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
bool ShellWindow::HandleInternalUrl(int browser_id, const std::string& url) {
  int i = TabIndexForBrowser(browser_id);
  if (i < 0) return true;
  if (url.find("toggle=bookmarks") != std::string::npos) {
    bookmarks_bar_on_ = !bookmarks_bar_on_;
    LoadIntoTab(tabs_[i], "onyx://settings");
    return true;
  }
  LoadIntoTab(tabs_[i], url);
  ActivateTab(static_cast<size_t>(i));
  return true;
}

// --- تنفيذ عميل المحرك ---

CefResourceRequestHandler::ReturnValue ShellClient::OnBeforeResourceLoad(
    CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest> request,
    CefRefPtr<CefCallback>) {
  std::string url = request->GetURL().ToString();
  if (url.rfind("onyx://", 0) == 0) return RV_CANCEL;
  // نمط حجب مرحلة 1 التجريبي؛ محرك adblock-rust وقوائمه مرحلة 3.
  if (url.find("blocked-tracker") != std::string::npos) {
    Log("BLOCKED", url);
    CefPostTask(TID_UI, base::BindOnce(
                            [](CefRefPtr<ShellWindow> shell) {
                              shell->NoteBlocked();
                            },
                            CefRefPtr<ShellWindow>(shell_)));
    return RV_CANCEL;
  }
  return RV_CONTINUE;
}

bool ShellClient::OnBeforeBrowse(CefRefPtr<CefBrowser> browser,
                                 CefRefPtr<CefFrame> frame,
                                 CefRefPtr<CefRequest> request, bool, bool) {
  std::string url = request->GetURL().ToString();
  if (url.rfind("onyx://", 0) == 0) {
    if (!frame->IsMain() ||
        !shell_->InternalNavigationAllowed(browser->GetIdentifier())) {
      Log("INTERNAL_BLOCKED_FROM_WEB", url.substr(0, url.find('?')));
      return true;
    }
    return shell_->HandleInternalUrl(browser->GetIdentifier(), url);
  }
  return false;
}

void ShellClient::OnAfterCreated(CefRefPtr<CefBrowser> browser) {
  shell_->BrowserCreated(browser->GetIdentifier());
}
void ShellClient::OnBeforeClose(CefRefPtr<CefBrowser> browser) {
  shell_->BrowserClosed(browser->GetIdentifier());
}
void ShellClient::OnLoadEnd(CefRefPtr<CefBrowser> browser,
                            CefRefPtr<CefFrame> frame, int status) {
  if (!frame->IsMain()) return;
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
  if (!ctrl) return false;
  // إصلاح R-02: اختصاراتنا فقط تُبتلع؛ Ctrl+C/V/A/Z وغيرها
  // تمضي للصفحة (نسخ/لصق/تحديد/تراجع استعمال يومي).
  int vk = event.windows_key_code;
  bool ours = vk == 'T' || vk == 'W' || vk == 'L' || vk == 'R' ||
              vk == 'F' || vk == 9 || vk == '0' || vk == 187 ||
              vk == 107 || vk == 189 || vk == 109;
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
  void OnContextCreated(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                        CefRefPtr<CefV8Context> context) override {
    CefRefPtr<CefV8Value> global = context->GetGlobal();
    global->SetValue("__onyx_early",
                     CefV8Value::CreateString("onyx-early"),
                     V8_PROPERTY_ATTRIBUTE_NONE);
    global->SetValue("__onyx_ctx", CefV8Value::CreateString("ctx-early"),
                     V8_PROPERTY_ATTRIBUTE_NONE);
  }

 private:
  IMPLEMENT_REFCOUNTING(Stage1RenderHandler);
};

class Stage1App : public CefApp, public CefBrowserProcessHandler {
 public:
  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override {
    return this;
  }
  CefRefPtr<CefRenderProcessHandler> GetRenderProcessHandler() override {
    return new Stage1RenderHandler();
  }
  void OnBeforeCommandLineProcessing(
      const CefString&, CefRefPtr<CefCommandLine> command_line) override {
    // بيئة فحص بلا GPU حقيقي: رسم برمجي كما في تجربة المحرك.
    command_line->AppendSwitchWithValue("use-angle", "swiftshader");
    command_line->AppendSwitch("disable-dev-shm-usage");
    command_line->AppendSwitch("no-first-run");
    command_line->AppendSwitch("disable-extensions");
    command_line->AppendSwitch("force-dark-mode");
  }
  void OnContextInitialized() override {
    std::vector<std::string> urls;
    if (g_opt.restore && !g_opt.session_file.empty()) {
      std::ifstream in(g_opt.session_file);
      std::string line;
      while (std::getline(in, line)) {
        if (!line.empty()) urls.push_back(line);
      }
      Log("SESSION_RESTORED", std::to_string(urls.size()) + " tab(s)");
    }
    if (urls.empty()) {
      for (int i = 0; i < std::max(1, g_opt.tabs); ++i) {
        if (i == 0 && !g_opt.url.empty()) urls.push_back(g_opt.url);
        else if (g_opt.state == "tabs" && i > 0)
          urls.push_back("onyx://newtab");
        else
          urls.push_back("onyx://newtab");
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
      std::printf("ONYX RUST stage1 CEF host (CEF 158 / Chromium 158)\n");
      std::fflush(stdout);
      return 0;
    }
  g_t0 = std::chrono::steady_clock::now();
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
    else if (a == "--restore") g_opt.restore = true;
    else if (a == "--private") g_opt.private_window = true;
    else if (a == "--version") {
      std::printf("ONYX RUST stage1 CEF host (CEF 158 / Chromium 158)\n");
      return 0;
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
  // كاش داخل البروفايل (S45-02) لا عالمي مشترك.
  CefString(&settings.cache_path) =
      std::string(std::getenv("ONYX_PROFILE_DIR")
                      ? std::getenv("ONYX_PROFILE_DIR")
                      : std::string(std::getenv("HOME") ? std::getenv("HOME")
                                                        : "/tmp") +
                            "/.cache/onyx-rust-profile") +
      "/cef-cache";
  CefString(&settings.locale) = "en-US";
  if (!CefInitialize(main_args, settings, app, nullptr)) {
    Log("CEF_INIT", "FAILED");
    return 1;
  }
  Log("CEF_INIT", "OK state=" + g_opt.state);
  CefRunMessageLoop();
  CefShutdown();
  Log("EXIT", "clean blocked_total=" + std::to_string(g_blocked_total));
  return 0;
}
