// ONYX RUST — تقسيم وحدات ترجمة stage6_host.cc الأصلي (4021 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage6_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: عملية العارض Stage1RenderHandler
#include "stage6_host.h"


// حقن مبكر قبل سكربتات الصفحة (مسار تجميل/scriptlets/farbling لاحقًا).

class Stage1RenderHandler : public CefRenderProcessHandler {
 public:
  bool OnProcessMessageReceived(CefRefPtr<CefBrowser>,
                                CefRefPtr<CefFrame>,
                                CefProcessId,
                                CefRefPtr<CefProcessMessage> message) override {
    if (message->GetName() == "onyx-private-browser") {
      auto args = message->GetArgumentList();
      private_browsers_.insert(args->GetInt(0));
      // TEAM8-TF04: بروفايل الخاصة لكل متصفح على حدة؛
      // نوافذ خاصة متعددة لا تتشارك مجلدًا واحدًا.
      if (args->GetSize() > 1)
        private_dirs_[args->GetInt(0)] = args->GetString(1).ToString();
      return true;
    }
    return false;
  }
  void OnBrowserCreated(CefRefPtr<CefBrowser> browser,
                        CefRefPtr<CefDictionaryValue> extra_info) override {
    // TEAM8-TF04: تسجيل بروفايل الخاصة قبل أي سياق.
    if (browser && extra_info && extra_info->HasKey("onyx_private_dir")) {
      private_browsers_.insert(browser->GetIdentifier());
      private_dirs_[browser->GetIdentifier()] =
          extra_info->GetString("onyx_private_dir").ToString();
      Log("PRIVATE_BROWSER_REGISTERED",
          "id=" + std::to_string(browser->GetIdentifier()) + " source=extra-info");
    }
  }
  void OnBrowserDestroyed(CefRefPtr<CefBrowser> browser) override {
    // TEAM8-TF04: لا بقاء لمجلد خاصة بعد موت متصفحها
    // في العارض (معرّف معاد استعماله لا يرث بروفايلًا).
    if (browser) {
      private_browsers_.erase(browser->GetIdentifier());
      private_dirs_.erase(browser->GetIdentifier());
    }
  }
  void OnContextCreated(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame> frame,
                        CefRefPtr<CefV8Context> context) override {
    CefRefPtr<CefV8Value> global = context->GetGlobal();
    global->SetValue("__onyx_early",
                     CefV8Value::CreateString("onyx-early"),
                     V8_PROPERTY_ATTRIBUTE_NONE);
    global->SetValue("__onyx_ctx", CefV8Value::CreateString("ctx-early"),
                     V8_PROPERTY_ATTRIBUTE_NONE);
    std::string url = frame->GetURL().ToString();
    if (url.rfind("http", 0) != 0) return;
    // خاصة: لا إضافات (افتراض Brave). العلم يصل برسالة
    // عملية من المتصفح؛ لا استدعاء واجهات متصفح من العارض.
    bool is_private_ctx =
        frame->GetBrowser() &&
        private_browsers_.count(frame->GetBrowser()->GetIdentifier()) > 0;
    // البروفايل يُقرأ من القرص هنا حتى تسري تبديلات اللوحة
    // على الصفحات الجديدة بلا إعادة تشغيل.
    // TEAM8-TF04: خاصة تقرأ بروفايلها هي (استثناءات
    // وفلاتر وGPC الخاصة)، لا ONYX_PROFILE_DIR العادية.
    // مجلد خاص مجهول (رسالة لم تصل) = رفض مغلق معلن،
    // لا رجوع صامت لبروفايل العادية.
    std::string dir;
    if (is_private_ctx) {
      auto it = private_dirs_.find(frame->GetBrowser()->GetIdentifier());
      if (it == private_dirs_.end() || it->second.empty()) {
        Log("INJECTION_PRIVATE_PROFILE_UNKNOWN", onyx::HostOf(url));
        return;
      }
      dir = it->second;
    } else {
      dir = "/tmp/onyx-rust-profile";
      if (const char* env = std::getenv("ONYX_PROFILE_DIR"); env && *env)
        dir = env;
      else if (auto cmd = CefCommandLine::GetGlobalCommandLine();
               cmd && cmd->HasSwitch("onyx-profile-dir"))
        dir = cmd->GetSwitchValue("onyx-profile-dir").ToString();
    }
    onyx::Profile profile = onyx::LoadProfile(dir);
    std::string host = onyx::HostOf(url);
    onyx::SiteShields site = profile.ForHost(host);
    if (!site.enabled) {
      static thread_local std::vector<char> ext_buf2(1 << 20);
      int en = is_private_ctx ? 0 : onyx_extension_scripts_frame(
                                      dir.c_str(), url.c_str(),
                                      frame->IsMain() ? 1 : 0, ext_buf2.data(),
                                      static_cast<int>(ext_buf2.size()));
      if (en > 0)
        frame->ExecuteJavaScript(std::string(ext_buf2.data(), en), url, 0);
      return;
    }
    std::ifstream fin(dir + "/filters.txt");
    std::string custom = fin ? std::string((std::istreambuf_iterator<char>(fin)),
                                           std::istreambuf_iterator<char>())
                             : "";
    // TEAM7-INTEGRATION: الحقن عبر LinkRuntime بإعدادات
    // موقع محسومة ثلاثية التجميل بصيغة تسلسل Rust،
    // وفلاتر المستخدم تُزامن قبل الحقن فلا تضيع،
    // وglobals تجميل الكريت تسبق حقن Shields. موقع
    // Shields مطفأة تخطيناه أعلاه كليًا كما كان (لا
    // حقن إطلاقًا)، وحارس التكامل الثاني يرجع فارغًا.
    // TEAM8-TF05: خرج ديناميكي بدل بفر 64KiB الذي كان
    // يلغي الحقن كله صامتًا مع فلاتر مستخدم كبيرة؛
    // الفشل (فوق سقف 64MiB/تخصيص) معلن بسجل صريح.
    static thread_local char meta_buf[256];
    std::string site_fields = onyx::SerializeSiteShields(site);
    long long js_len = 0;
    int status = 0;
    // موجة 15ب: مضيف إثبات أقدم بلا token مضيف؛ فارغ
    // يعني token جلسة LinkRuntime لا الصفري.
    char* raw = onyx_link_navigation_alloc(
        host.c_str(), url.c_str(), site_fields.c_str(),
        profile.shields_default ? 1 : 0, profile.gpc ? 1 : 0, -1,
        custom.c_str(), "", &js_len, meta_buf, sizeof(meta_buf), &status);
    if (!raw || js_len < 0) {
      Log("INJECTION_FFI_FAILED",
          host + " code=" + std::to_string(status));
      onyx_link_free(raw, js_len > 0 ? js_len : 0);
    } else {
      if (js_len > 0)
        frame->ExecuteJavaScript(
            std::string(raw, static_cast<size_t>(js_len)), url, 0);
      onyx_link_free(raw, js_len);
      Log("LINK_NAVIGATION",
          host + " meta=" + std::string(meta_buf) +
              (is_private_ctx ? " private=1" : ""));
    }
    // إضافات unpacked مفعلة: content scripts مطابقة فقط
    // (لا background/chrome.* على CEF Alloy — عائق موثق).
    static thread_local std::vector<char> ext_buf(1 << 20);
    int en = is_private_ctx ? 0 : onyx_extension_scripts_frame(
                                    dir.c_str(), url.c_str(),
                                    frame->IsMain() ? 1 : 0, ext_buf.data(),
                                    static_cast<int>(ext_buf.size()));
    if (en > 0)
      frame->ExecuteJavaScript(std::string(ext_buf.data(), en), url, 0);
  }

 private:
  std::set<int> private_browsers_;
  std::map<int, std::string> private_dirs_;
  IMPLEMENT_REFCOUNTING(Stage1RenderHandler);
};

CefRefPtr<CefRenderProcessHandler> MakeStage1RenderHandler() {
  return new Stage1RenderHandler();
}
