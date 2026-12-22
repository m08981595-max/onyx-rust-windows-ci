// EXT-002: إضافات Chromium الأصلية في المنتج.
// التثبيت/التشغيل/التحديث لخدمة إضافات Chromium نفسها
// (متجر Google بزر Add to Chrome، EXT-001)؛ هنا فقط:
// نافذة Chrome style للمدير/المتجر/popup، وقراءة
// المثبت من <profile>/Default/Extensions لشريط الأدوات
// والتثبيت (pin) المحفوظ في البروفايل. لا متجر خاص
// ولا فك CRX يدوي.
#pragma once

namespace onyx_ext {

struct NativeExtension {
  std::string id, name, version, popup, icon_path;
  bool pinned = false;
};

inline std::string ReadFile(const std::filesystem::path& p) {
  std::ifstream in(p, std::ios::binary);
  std::ostringstream ss;
  ss << in.rdbuf();
  return ss.str();
}

// استخراج قيمة نصية JSON بسيطة "key":"value" (manifest
// موثوق من Chromium؛ لا محلل عام هنا).
inline std::string JsonStr(const std::string& s, const std::string& key,
                           size_t from = 0) {
  std::string pat = "\"" + key + "\"";
  size_t k = s.find(pat, from);
  if (k == std::string::npos) return "";
  size_t c = s.find(':', k + pat.size());
  if (c == std::string::npos) return "";
  size_t q = s.find('"', c);
  if (q == std::string::npos) return "";
  std::string out;
  for (size_t i = q + 1; i < s.size() && s[i] != '"'; ++i) {
    if (s[i] == '\\' && i + 1 < s.size()) ++i;
    out += s[i];
  }
  return out;
}

inline std::set<std::string> PinnedIds(const std::string& profile) {
  std::set<std::string> ids;
  std::ifstream in(profile + "/extensions-pinned.txt");
  std::string line;
  while (std::getline(in, line))
    if (!line.empty()) ids.insert(line);
  return ids;
}

// مصدر حقيقة واحد لحالة pin داخل ONYX: شريط
// الأدوات وقائمة puzzle وإعادة التشغيل تقرأ الملف
// نفسه. لا ادعاء مزامنة مع تفضيل Chromium الداخلي.
inline bool TogglePinned(const std::string& profile,
                         const std::string& id) {
  auto ids = PinnedIds(profile);
  if (ids.count(id)) ids.erase(id); else ids.insert(id);
  std::ofstream out(profile + "/extensions-pinned.txt",
                    std::ios::trunc);
  for (auto& i : ids) out << i << "\n";
  out.flush();
  bool pinned = ids.count(id) > 0;
  Log("EXT_PIN", id + (pinned ? " pinned" : " unpinned"));
  return pinned;
}

inline std::vector<NativeExtension> Installed(const std::string& profile) {
  std::vector<NativeExtension> out;
  auto pinned = PinnedIds(profile);
  std::error_code ec;
  std::filesystem::path base =
      std::filesystem::path(profile) / "Default" / "Extensions";
  if (!std::filesystem::is_directory(base, ec)) return out;
  for (auto& id_dir : std::filesystem::directory_iterator(base, ec)) {
    if (!id_dir.is_directory(ec)) continue;
    std::string id = id_dir.path().filename().string();
    if (id.size() != 32) continue;
    // أحدث مجلد إصدار (اسم <version>_0).
    std::filesystem::path best;
    for (auto& ver : std::filesystem::directory_iterator(id_dir.path(), ec))
      if (ver.is_directory(ec) &&
          std::filesystem::exists(ver.path() / "manifest.json", ec) &&
          ver.path().filename().string() > best.filename().string())
        best = ver.path();
    if (best.empty()) continue;
    std::string manifest = ReadFile(best / "manifest.json");
    NativeExtension e;
    e.id = id;
    e.version = JsonStr(manifest, "version");
    e.name = JsonStr(manifest, "name");
    if (e.name.rfind("__MSG_", 0) == 0) {
      std::string key = e.name.substr(6, e.name.size() - 8);
      for (const char* loc : {"en", "en_US"}) {
        std::string msgs = ReadFile(best / "_locales" / loc /
                                    "messages.json");
        std::string v = JsonStr(msgs, "message", msgs.find("\"" + key + "\""));
        if (!v.empty()) { e.name = v; break; }
      }
      if (e.name.rfind("__MSG_", 0) == 0) e.name = id;
    }
    size_t action = manifest.find("\"action\"");
    if (action != std::string::npos)
      e.popup = JsonStr(manifest, "default_popup", action);
    std::string icon;
    size_t icons = manifest.find("\"icons\"");
    if (icons != std::string::npos) {
      icon = JsonStr(manifest, "48", icons);
      if (icon.empty()) icon = JsonStr(manifest, "128", icons);
      if (icon.empty()) icon = JsonStr(manifest, "16", icons);
    }
    if (!icon.empty() && std::filesystem::exists(best / icon, ec))
      e.icon_path = (best / icon).string();
    e.pinned = pinned.count(id) > 0;
    out.push_back(e);
  }
  std::sort(out.begin(), out.end(),
            [](const NativeExtension& a, const NativeExtension& b) {
              return a.name < b.name;
            });
  return out;
}

inline std::string IconDataUri(const std::string& path) {
  if (path.empty()) return "";
  std::string bytes = ReadFile(path);
  if (bytes.empty() || bytes.size() > 262144) return "";
  static const char* kB64 =
      "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  std::string out = "data:image/png;base64,";
  for (size_t i = 0; i < bytes.size(); i += 3) {
    unsigned v = (unsigned char)bytes[i] << 16;
    if (i + 1 < bytes.size()) v |= (unsigned char)bytes[i + 1] << 8;
    if (i + 2 < bytes.size()) v |= (unsigned char)bytes[i + 2];
    out += kB64[(v >> 18) & 63];
    out += kB64[(v >> 12) & 63];
    out += i + 1 < bytes.size() ? kB64[(v >> 6) & 63] : '=';
    out += i + 2 < bytes.size() ? kB64[v & 63] : '=';
  }
  return out;
}

// Chrome BrowserView واحد داخل النافذة الرئيسية
// (Chrome style) للمدير/المتجر/popup: نافذة Chrome
// منفصلة بجانب الرئيسية تنهار (مثبت InstaBox2)،
// وAlloy window ترفض Chrome view. يُنشأ قبل أول
// تبويب ويُخفى؛ إظهاره يخفي عرض التبويب النشط.
class ExtViewDelegate : public CefBrowserViewDelegate {
 public:
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_CHROME;
  }
  CefSize GetPreferredSize(CefRefPtr<CefView>) override {
    return CefSize(1100, 800);
  }
  IMPLEMENT_REFCOUNTING(ExtViewDelegate);
};
class ExtClient : public CefClient,
                  public CefLoadHandler,
                  public CefLifeSpanHandler {
 public:
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override {
    return this;
  }
  void OnLoadEnd(CefRefPtr<CefBrowser> b, CefRefPtr<CefFrame> f,
                 int code) override {
    if (f->IsMain())
      Log("EXT_VIEW_LOAD",
          "code=" + std::to_string(code) + " url=" +
              f->GetURL().ToString() + " style=" +
              std::to_string((int)b->GetHost()->GetRuntimeStyle()));
  }
  IMPLEMENT_REFCOUNTING(ExtClient);
};
inline CefRefPtr<CefBrowserView> CreateExtView() {
  CefBrowserSettings bs;
  // لا إخفاء عند الإنشاء: CEF يؤجل إنشاء المتصفح
  // للعرض المخفي فلا يوجد إطار أبدًا (مثبت InstaBox2).
  // ActivateTab(0) عند الإقلاع يخفيه فورًا.
  return CefBrowserView::CreateBrowserView(
      new ExtClient(), "about:blank", bs, nullptr, nullptr,
      new ExtViewDelegate());
}
inline void ShowExtView(CefRefPtr<CefBrowserView> view,
                        const std::string& url, int attempt = 0) {
  if (!view) return;
  // المتصفح قد لا يُنشأ والعرض مخفي؛ الإظهار أولًا ثم
  // إعادة محاولة قصيرة حتى يوجد إطار للتحميل.
  view->SetVisible(true);
  if (!view->GetBrowser() || !view->GetBrowser()->GetMainFrame()) {
    if (attempt < 20)
      CefPostDelayedTask(
          TID_UI,
          base::BindOnce(
              [](CefRefPtr<CefBrowserView> v, std::string u, int a) {
                ShowExtView(v, u, a + 1);
              },
              view, url, attempt),
          250);
    else
      Log("EXT_VIEW", "no-browser url=" + url);
    return;
  }
  Log("EXT_VIEW", "show url=" + url);
  view->GetBrowser()->GetMainFrame()->LoadURL(url);
  view->RequestFocus();
}

// نافذة إضافات Chrome style تُنشأ قبل النافذة
// الرئيسية Alloy ومخفية؛ إنشاؤها بعدها ينهار
// (مثبت InstaBox2 gdb). الإغلاق يخفيها لا يدمرها.
class ExtensionsWindow : public CefWindowDelegate,
                         public CefBrowserViewDelegate {
 public:
  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_CHROME;
  }
  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_CHROME;
  }
  CefRect GetInitialBounds(CefRefPtr<CefWindow>) override {
    return CefRect(100, 60, 1100, 820);
  }
  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle("Extensions");
    CefBrowserSettings bs;
    view_ = CefBrowserView::CreateBrowserView(
        new ExtClient(), "chrome://extensions/", bs, nullptr,
        nullptr, this);
    CefBoxLayoutSettings ls;
    ls.horizontal = false;
    auto layout = window->SetToBoxLayout(ls);
    window->AddChildView(view_);
    layout->SetFlexForView(view_, 1);
    Log("EXT_WINDOW", "created hidden");
  }
  bool CanClose(CefRefPtr<CefWindow> window) override {
    window->Hide();
    visible_url_.clear();
    return false;
  }
  void ShowUrl(const std::string& url, const CefRect& bounds) {
    if (!window_ || !view_) return;
    if (window_->IsVisible() && visible_url_ == url &&
        url.rfind("chrome-extension://", 0) == 0) {
      window_->Hide();
      visible_url_.clear();
      Log("EXT_WINDOW", "hide popup url=" + url);
      return;
    }
    visible_url_ = url;
    window_->SetBounds(bounds);
    Log("EXT_WINDOW", "show url=" + url + " bounds=" +
        std::to_string(bounds.x) + "," + std::to_string(bounds.y) +
        "," + std::to_string(bounds.width) + "x" +
        std::to_string(bounds.height));
    if (view_->GetBrowser() && view_->GetBrowser()->GetMainFrame())
      view_->GetBrowser()->GetMainFrame()->LoadURL(url);
    window_->Show();
    window_->Activate();
  }
 private:
  CefRefPtr<CefWindow> window_;
  CefRefPtr<CefBrowserView> view_;
  std::string visible_url_;
  IMPLEMENT_REFCOUNTING(ExtensionsWindow);
};
inline CefRefPtr<ExtensionsWindow>& ExtWindowSlot() {
  static CefRefPtr<ExtensionsWindow> slot;
  return slot;
}
inline void CreateExtWindowFirst() {
  if (ExtWindowSlot()) return;
  ExtWindowSlot() = new ExtensionsWindow();
  CefWindow::CreateTopLevelWindow(ExtWindowSlot());
}
inline void ShowExtWindow(const std::string& url,
                          const CefRect& bounds) {
  if (ExtWindowSlot()) ExtWindowSlot()->ShowUrl(url, bounds);
}

}  // namespace onyx_ext
