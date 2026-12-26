// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: عملية العارض: حارس Shields/محفظة native/حقن

#include "stage7_host.h"


// حقن مبكر قبل سكربتات الصفحة (مسار تجميل/scriptlets/farbling لاحقًا).

// TEAM12: دالة native لقناة محفظة الإطار نفسه.
// تُنشأ لكل سياق إطار حُقن فيه المزوّد وحده، وترسل
// رسالة عملية للمتصفح؛ نسبة الأصل عند المضيف من
// إطار الرسالة لا من وسائط الصفحة. صفحة تستدعيها
// مباشرة تطلب لنفسها فقط وبنفس موافقات المزوّد.

// TEAM13-ADBLOCK: حارس object/websocket في العارض بعد
// استنفاد آليات الشبكة المشروعة بقياس حي: مصافحة ws لا
// تصل OnBeforeResourceLoad ولا مصنع مخطط ws/wss ولا
// DevTools Fetch (يرفض resourceType=WebSocket ونمط
// رابط ws لا يعلّقها)، وobject/embed PDF يصلان
// RT_SUB_FRAME وDocument بلا Sec-Fetch-Dest عند
// النداءين (تُضاف لاحقًا في خدمة الشبكة). الحارس
// الأضيق الباقي: قبل سكربتات الصفحة في OnContextCreated
// يُلفّ منشئ WebSocket وعناصر object/embed وحدهما،
// والقرار متزامن من Rust الحي نفسه
// onyx_shields_decide_full بنوع websocket/object
// وإعداد موقع الإطار الرئيسي وفلاتر مجلد البروفايل
// (خاصة بمجلدها). المسموح يمر بالمنشئ/العنصر الأصلي
// بلا تعديل؛ المحجوب ws يأخذ مقبسًا ميتًا حقيقيًا
// (127.0.0.1:0) فيفشل error/close كما فشل شبكة،
// والمحجوب object/embed تُفرَّغ سمته قبل التحميل.
// حدود معلنة: عامل مخصص/خدمة لا سياق إطار لهما فلا
// حارس فيهما، واللفّ قابل للكشف من الصفحة، وredirect/
// removeparam لا يُطبَّقان على النوعين هنا.
// TEAM16: ترميز خرج القرار الكامل لحارس العارض
// (JSON بسيط: رمز/نوع/جسم redirect ب64/رابط معاد).
static std::string JsonEscapeForGuard(const std::string& s) {
  std::string out;
  for (unsigned char c : s) {
    if (c == '"' || c == '\\') {
      out += '\\';
      out += static_cast<char>(c);
    } else if (c < 0x20) {
      char buf[8];
      std::snprintf(buf, sizeof(buf), "\\u%04x", c);
      out += buf;
    } else {
      out += static_cast<char>(c);
    }
  }
  return out;
}
static std::string Base64ForGuard(const char* data, size_t len) {
  static const char* table =
      "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  std::string out;
  for (size_t i = 0; i < len; i += 3) {
    size_t n = std::min<size_t>(3, len - i);
    unsigned v = static_cast<unsigned char>(data[i]) << 16;
    if (n > 1) v |= static_cast<unsigned char>(data[i + 1]) << 8;
    if (n > 2) v |= static_cast<unsigned char>(data[i + 2]);
    out += table[(v >> 18) & 63];
    out += table[(v >> 12) & 63];
    out += n > 1 ? table[(v >> 6) & 63] : '=';
    out += n > 2 ? table[v & 63] : '=';
  }
  return out;
}
class ShieldsGuardHandler : public CefV8Handler {
 public:
  ShieldsGuardHandler(CefRefPtr<CefFrame> frame, std::string dir,
                      std::string first_party_url)
      : frame_(frame),
        dir_(std::move(dir)),
        first_party_url_(std::move(first_party_url)) {}
  // وسيطان (رابط،نوع) = عقد TEAM13: 1 محجوب/0 مسموح
  // لwebsocket/object. ثلاثة وسائط (رابط،نوع،طريقة)
  // = قرار TEAM16 الكامل JSON لfetch/XHR عامل مشترك:
  // code 0 مرور، 1 حجب (وأي فشل قرار: فشل مغلق)،
  // 2 redirect بجسم محلي، 3 removeparam برابط جديد.
  // البروفايل/المجلد والطرف الأول كما رُكّب الحارس
  // لإطار الصفحة (خاصة بمجلدها) ويعاد قراءته كل نداء
  // فيسري إطفاء Shields بعد بدء العامل.
  bool Execute(const CefString& name, CefRefPtr<CefV8Value>,
               const CefV8ValueList& arguments, CefRefPtr<CefV8Value>& retval,
               CefString& exception) override {
    if (name.ToString() != "__onyxShieldsGuardDecide") return false;
    bool full = arguments.size() == 3;
    retval = full ? CefV8Value::CreateString("{\"code\":1}")
                  : CefV8Value::CreateInt(0);
    if ((arguments.size() != 2 && !full) ||
        !arguments[0]->IsString() || !arguments[1]->IsString() ||
        (full && !arguments[2]->IsString()))
      return true;
    std::string url = arguments[0]->GetStringValue().ToString();
    std::string type = arguments[1]->GetStringValue().ToString();
    std::string method =
        full ? arguments[2]->GetStringValue().ToString() : "GET";
    bool type_ok = type == "websocket" || type == "object" ||
                   type == "xmlhttprequest";
    bool method_ok = !method.empty() && method.size() <= 16 &&
                     method.find_first_not_of(
                         "abcdefghijklmnopqrstuvwxyz"
                         "ABCDEFGHIJKLMNOPQRSTUVWXYZ-") ==
                         std::string::npos;
    bool url_ok = url.size() <= 8192 &&
                  (url.rfind("http://", 0) == 0 ||
                   url.rfind("https://", 0) == 0 ||
                   url.rfind("ws://", 0) == 0 ||
                   url.rfind("wss://", 0) == 0);
    if (!type_ok || !method_ok || !url_ok) return true;
    std::string fp = first_party_url_;
    if (fp.rfind("http", 0) != 0) fp = url;
    onyx::Profile profile = onyx::LoadProfile(dir_);
    onyx::SiteShields site = profile.ForHost(onyx::HostOf(fp));
    if (!site.enabled) {
      if (full) retval = CefV8Value::CreateString("{\"code\":0}");
      return true;
    }
    std::string custom = CustomFiltersTextFor(dir_);
    std::vector<char> out(
        full ? std::max<size_t>(url.size() + 1, 1u << 20)
             : std::max<size_t>(url.size() + 1, 8192));
    char mime[128] = {0};
    char resource_name[256] = {0};
    int out_len = 0;
    int decision = onyx_shields_decide_full(
        url.c_str(), fp.c_str(), type.c_str(), site.ads, custom.c_str(),
        method.c_str(), 1, out.data(), static_cast<int>(out.size()),
        &out_len, mime, static_cast<int>(sizeof(mime)), resource_name,
        static_cast<int>(sizeof(resource_name)));
    auto note_blocked = [&]() {
      if (!frame_) return;
      auto message = CefProcessMessage::Create("onyx-shields-guard-blocked");
      message->GetArgumentList()->SetString(0, type);
      message->GetArgumentList()->SetString(1, url);
      frame_->SendProcessMessage(PID_BROWSER, message);
    };
    if (full && decision == 2 && out_len >= 0) {
      note_blocked();
      retval = CefV8Value::CreateString(
          "{\"code\":2,\"mime\":\"" + JsonEscapeForGuard(mime) +
          "\",\"name\":\"" + JsonEscapeForGuard(resource_name) +
          "\",\"body_b64\":\"" +
          Base64ForGuard(out.data(), static_cast<size_t>(out_len)) +
          "\"}");
      return true;
    }
    if (full && decision == 3 && out_len > 0) {
      retval = CefV8Value::CreateString(
          "{\"code\":3,\"rewrite\":\"" +
          JsonEscapeForGuard(
              std::string(out.data(), static_cast<size_t>(out_len))) +
          "\"}");
      return true;
    }
    if (decision != 1 && decision != 4 && decision != -2 &&
        !(full && decision < 0)) {
      if (decision < 0)
        Log("SHIELDS_DECISION_FAILED",
            "code=" + std::to_string(decision) + " " + SafeUrlForLog(url));
      if (full) retval = CefV8Value::CreateString("{\"code\":0}");
      return true;
    }
    if (decision < 0)
      Log("SHIELDS_DECISION_FAILED",
          "code=" + std::to_string(decision) + " " + SafeUrlForLog(url));
    if (decision == 4)
      Log("REDIRECT_RESOURCE_UNKNOWN",
          std::string(resource_name) + " " + SafeUrlForLog(url) +
              " via=renderer-guard");
    note_blocked();
    if (!full) retval = CefV8Value::CreateInt(1);
    return true;
  }

 private:
  CefRefPtr<CefFrame> frame_;
  std::string dir_;
  std::string first_party_url_;
  IMPLEMENT_REFCOUNTING(ShieldsGuardHandler);
};
class WalletNativeHandler : public CefV8Handler {
 public:
  explicit WalletNativeHandler(CefRefPtr<CefFrame> frame) : frame_(frame) {}
  bool Execute(const CefString& name, CefRefPtr<CefV8Value>,
               const CefV8ValueList& arguments, CefRefPtr<CefV8Value>& retval,
               CefString& exception) override {
    if (name.ToString() != "__onyxWalletNativeRequest") return false;
    if (arguments.size() != 3 || !arguments[0]->IsString() ||
        !arguments[1]->IsString() || !arguments[2]->IsString()) {
      exception = "invalid wallet request";
      return true;
    }
    std::string params = arguments[2]->GetStringValue().ToString();
    if (params.size() > 65536) {
      exception = "wallet params too large";
      return true;
    }
    auto message = CefProcessMessage::Create("onyx-wallet-native-request");
    auto args = message->GetArgumentList();
    args->SetString(0, arguments[0]->GetStringValue());
    args->SetString(1, arguments[1]->GetStringValue());
    args->SetString(2, params);
    if (frame_) frame_->SendProcessMessage(PID_BROWSER, message);
    retval = CefV8Value::CreateBool(true);
    return true;
  }

 private:
  CefRefPtr<CefFrame> frame_;
  IMPLEMENT_REFCOUNTING(WalletNativeHandler);
};
class Stage1RenderHandler : public CefRenderProcessHandler {
 public:
  // TEAM28: موجّه جسر كروم الويب؛ يُسجَّل cefQuery في
  // صفحة الكروم وحدها (data: بعنوان كود عبد الله)،
  // والمضيف يرفض أي متصفح غير متصفح الكروم أصلًا.
  CefRefPtr<CefMessageRouterRendererSide> ChromeRouter() {
    if (!chrome_router_)
      chrome_router_ = CefMessageRouterRendererSide::Create(
          CefMessageRouterConfig());
    return chrome_router_;
  }
  bool OnProcessMessageReceived(CefRefPtr<CefBrowser> browser,
                                CefRefPtr<CefFrame> frame,
                                CefProcessId source,
                                CefRefPtr<CefProcessMessage> message) override {
    if (chrome_router_ &&
        chrome_router_->OnProcessMessageReceived(browser, frame, source,
                                                 message))
      return true;
    if (message->GetName() == "onyx-private-browser") {
      auto args = message->GetArgumentList();
      private_browsers_.insert(args->GetInt(0));
      // TEAM8-TF04: بروفايل الخاصة لكل متصفح على حدة؛
      // نوافذ خاصة متعددة لا تتشارك مجلدًا واحدًا.
      if (args->GetSize() > 1)
        private_dirs_[args->GetInt(0)] = args->GetString(1).ToString();
      return true;
    }
    if (message->GetName() == "onyx-tab-state" ||
        message->GetName() == "onyx-tab-state-sub") {
      // قياس تعليق (S6-06/TABR-03): صوت مشغّل فعلًا أو
      // نموذج عدّله المستخدم ولم يُرسل، في الإطار
      // الرئيسي وكل إطار فرعي (عبر الأصل في عارضه).
      // قراءة DOM فقط، بلا محتوى يغادر العارض.
      bool is_sub = message->GetName() == "onyx-tab-state-sub";
      int nonce = message->GetArgumentList()->GetSize() > 0
                      ? message->GetArgumentList()->GetInt(0)
                      : 0;
      int audible = 0, unsaved = 0;
      double scroll_x = 0.0, scroll_y = 0.0, measured_wall_ms = 0.0;
      std::string href;
      if (frame && (is_sub || frame->IsMain())) {
        if (auto context = frame->GetV8Context()) {
          context->Enter();
          CefRefPtr<CefV8Value> retval;
          CefRefPtr<CefV8Exception> exception;
          // HARD-14/TABR-03: إطارات نفس الأصل هنا، وعبر
          // الأصل برسائل إطارها، وcontentEditable غير
          // فارغ (محرَّر ثم فقد التركيز لا يُميَّز عن
          // مسودة محمّلة فالحماية محافظة)، وWebAudio
          // بسياق running متتبَّع من إنشاء السياق،
          // وmediaSession playing. مستمع input المبكر
          // يعلّم التحرير الفعلي قبل أول قياس.
          const char* js =
              "(function(){try{var a=0,u=0,docs=[];"
              "function collect(d){if(!d||docs.indexOf(d)>=0)return;"
              "docs.push(d);if(!d.__onyxDirtyHook){d.__onyxDirtyHook=1;"
              "d.addEventListener('input',function(e){"
              "if(e.isTrusted)d.__onyxDirty=1},true)}"
              "d.querySelectorAll('iframe,frame').forEach(function(f){"
              "try{collect(f.contentDocument)}catch(e){}})}"
              "collect(document);"
              "docs.forEach(function(d){if(d.__onyxDirty)u=1;"
              "d.querySelectorAll('video,audio').forEach(function(m){"
              "if(!m.paused&&!m.ended&&m.readyState>2&&!m.muted&&"
              "m.volume>0)a=1});"
              "d.querySelectorAll('input,textarea,select')"
              ".forEach(function(el){var t=(el.type||'').toLowerCase();"
              "if(t=='hidden'||t=='submit'||t=='button')return;"
              "if(t=='password'){if(el.value&&"
              "(el.value!==el.defaultValue||d.activeElement===el))u=1;"
              "return}"
              // REL-005: select بلا selected صريح افتراضيه
              // أول خيار (selectedIndex=0) لا -1؛ بدونه كل
              // صفحة فيها select عادي محمية من التعليق للأبد.
              "if(el.tagName=='SELECT'){var di=[...el.options]"
              ".findIndex(function(o){return o.defaultSelected});"
              "if(di<0&&!el.multiple)di=0;"
              "if(el.selectedIndex!==di)u=1}"
              "else if(el.type=='checkbox'||el.type=='radio')"
              "{if(el.checked!==el.defaultChecked)u=1}"
              "else if(el.value!==el.defaultValue)u=1});"
              "d.querySelectorAll('[contenteditable]')"
              ".forEach(function(el){if(el.isContentEditable&&"
              "el.textContent.trim())u=1});"
              "var w=d.defaultView;"
              "if(w&&(w.__onyxAudioCtxs||[]).some(function(c){"
              "return c.state=='running'}))a=1;"
              "try{if(w&&w.navigator.mediaSession&&"
              "w.navigator.mediaSession.playbackState=='playing')"
              "a=1}catch(e){}});"
              // TABSTATE: تمرير النافذة وhref للمطابقة عند
              // المضيف؛ لا محتوى نموذج يغادر العارض.
              "return a+','+u+','+(window.scrollX||0)+','+"
              "(window.scrollY||0)+','+Date.now()+'\\n'+location.href}"
              "catch(e){return '0,1,0,0,'+Date.now()+'\\n'+"
              "location.href}})()";
          bool ok = context->Eval(js, frame->GetURL(), 0, retval, exception);
          if (ok && retval && retval->IsString()) {
            std::string v = retval->GetStringValue().ToString();
            audible = v.rfind("1,", 0) == 0 ? 1 : 0;
            unsaved = v.size() >= 3 && v[2] == '1' ? 1 : 0;
            size_t nl = v.find('\n');
            std::string nums = v.substr(0, nl);
            if (nl != std::string::npos) href = v.substr(nl + 1);
            int parsed_a = 0, parsed_u = 0;
            if (std::sscanf(nums.c_str(), "%d,%d,%lf,%lf,%lf", &parsed_a,
                            &parsed_u, &scroll_x, &scroll_y,
                            &measured_wall_ms) < 5) {
              scroll_x = 0.0;
              scroll_y = 0.0;
              measured_wall_ms = 0.0;
            }
          }
          context->Exit();
        }
      }
      // TABR-03: فشل Eval/غياب سياق لا يسقط الاحتياط
      // الآمن: غير محفوظ=1 وhref من الإطار نفسه وختم
      // الآن، فيقبله المضيف حمايةً لا قياسًا فارغًا.
      if (href.empty() && frame) {
        href = frame->GetURL().ToString();
        unsaved = 1;
        measured_wall_ms =
            std::chrono::duration<double, std::milli>(
                std::chrono::system_clock::now().time_since_epoch())
                .count();
      }
      if (is_sub) {
        auto reply =
            CefProcessMessage::Create("onyx-tab-state-sub-result");
        reply->GetArgumentList()->SetInt(0, audible);
        reply->GetArgumentList()->SetInt(1, unsaved);
        reply->GetArgumentList()->SetInt(2, nonce);
        frame->SendProcessMessage(PID_BROWSER, reply);
        return true;
      }
      auto reply = CefProcessMessage::Create("onyx-tab-state-result");
      reply->GetArgumentList()->SetInt(0, audible);
      reply->GetArgumentList()->SetInt(1, unsaved);
      reply->GetArgumentList()->SetDouble(2, scroll_x);
      reply->GetArgumentList()->SetDouble(3, scroll_y);
      reply->GetArgumentList()->SetString(4, href);
      reply->GetArgumentList()->SetDouble(5, measured_wall_ms);
      reply->GetArgumentList()->SetInt(6, nonce);
      frame->SendProcessMessage(PID_BROWSER, reply);
      return true;
    }
    if (message->GetName() == "onyx-test-click-form") {
      // REGR-06: زر نموذج بقيمة action المطلوبة في
      // صفحة داخلية؛ إرجاع مركز مستطيله بعد تمريره
      // للعرض، والنقر نفسه من المضيف موثوقًا.
      std::string wanted =
          message->GetArgumentList()->GetString(0).ToString();
      int cx = -1, cy = -1;
      if (frame && frame->IsMain() &&
          (frame->GetURL().ToString().rfind("onyx://", 0) == 0 ||
           frame->GetURL().ToString().rfind("data:", 0) == 0) &&
          wanted.find_first_not_of(
              "abcdefghijklmnopqrstuvwxyz-") == std::string::npos) {
        if (auto context = frame->GetV8Context()) {
          context->Enter();
          CefRefPtr<CefV8Value> retval;
          CefRefPtr<CefV8Exception> exception;
          std::string js =
              "(function(){try{var i=document.querySelector("
              "\"input[name=action][value='" + wanted + "']\");"
              "if(!i||!i.form)return '-1,-1';"
              "var b=i.form.querySelector('button');"
              "if(!b)return '-1,-1';"
              "b.scrollIntoView({block:'center'});"
              "var r=b.getBoundingClientRect();"
              "return Math.round(r.left+r.width/2)+','+"
              "Math.round(r.top+r.height/2)}"
              "catch(e){return '-1,-1'}})()";
          if (context->Eval(js, frame->GetURL(), 0, retval,
                            exception) &&
              retval && retval->IsString())
            std::sscanf(retval->GetStringValue().ToString().c_str(),
                        "%d,%d", &cx, &cy);
          context->Exit();
        }
      }
      auto reply = CefProcessMessage::Create("onyx-test-click-rect");
      reply->GetArgumentList()->SetInt(0, cx);
      reply->GetArgumentList()->SetInt(1, cy);
      if (frame) frame->SendProcessMessage(PID_BROWSER, reply);
      return true;
    }
    if (message->GetName() == "onyx-extract") {
      // استخراج HTML الصفحة بطلب مستخدم من القائمة فقط؛
      // صفحة الويب لا تملك قناة رسائل عملية أصلًا.
      auto args = message->GetArgumentList();
      std::string kind = args->GetString(0).ToString();
      int nonce = args->GetInt(1);
      std::string payload;
      if (frame && frame->IsMain()) {
        if (auto context = frame->GetV8Context()) {
          context->Enter();
          CefRefPtr<CefV8Value> retval;
          CefRefPtr<CefV8Exception> exception;
          // S7-01: media-state يقرأ عنصر الوسائط في مشغل
          // Playlist الداخلي؛ src بلا query حتى لا يتسرب
          // رابط موقّع إلى السجل.
          const char* js =
              kind == "media-state"
                  ? "(function(){try{var m=document.querySelector("
                    "'video,audio');if(!m)return 'none';"
                    "return m.tagName.toLowerCase()+' t='+"
                    "m.currentTime.toFixed(2)+' paused='+(m.paused?1:0)+"
                    "' muted='+(m.muted?1:0)+"
                    "' ready='+m.readyState+' ended='+(m.ended?1:0)+"
                    "' now='+(performance.now()/1000).toFixed(2)+' dur='+"
                    "(isFinite(m.duration)?m.duration.toFixed(2):'-1')+"
                    "' err='+(m.error?m.error.code:0)+' src='+"
                    "String(m.currentSrc||'').split('?')[0]}"
                    "catch(e){return 'error'}})()"
                  : kind == "scroll-state"
                  ? "(function(){try{return 'x='+"
                    "(window.scrollX||0).toFixed(1)+' y='+"
                    "(window.scrollY||0).toFixed(1)+' path='+"
                    "location.pathname}catch(e){return 'error'}})()"
                  : "(function(){try{return document.documentElement?"
                    "document.documentElement.outerHTML:''}"
                    "catch(e){return ''}})()";
          bool ok = context->Eval(js, frame->GetURL(), 0, retval, exception);
          if (ok && retval && retval->IsString())
            payload = retval->GetStringValue().ToString();
          context->Exit();
        }
      }
      if (payload.size() > (3u << 20)) payload.resize(3u << 20);
      auto reply = CefProcessMessage::Create("onyx-extract-result");
      reply->GetArgumentList()->SetString(0, kind);
      reply->GetArgumentList()->SetInt(1, nonce);
      reply->GetArgumentList()->SetString(2, payload);
      frame->SendProcessMessage(PID_BROWSER, reply);
      return true;
    }
    return false;
  }
  void OnBrowserCreated(CefRefPtr<CefBrowser> browser,
                        CefRefPtr<CefDictionaryValue> extra_info) override {
    // SUSPENDMEM: نوع المتصفح من extra_info المضيف وحده.
    if (browser && extra_info &&
        extra_info->HasKey("onyx_browser_kind")) {
      std::string kind =
          extra_info->GetString("onyx_browser_kind").ToString();
      if (kind == "tab" || kind == "chrome" || kind == "popup" ||
          kind == "chrome-aux" || kind == "extensions") {
        browser_kinds_[browser->GetIdentifier()] = kind;
        ReportRendererIdentity(browser, browser->GetMainFrame());
      }
    }
    // موجة 15ب: token جلسة farbling من عملية
    // المتصفح قبل أي سياق صفحة.
    if (browser && extra_info &&
        extra_info->HasKey("onyx_farbling_token")) {
      farbling_tokens_[browser->GetIdentifier()] =
          extra_info->GetString("onyx_farbling_token").ToString();
    }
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
      farbling_tokens_.erase(browser->GetIdentifier());
      browser_kinds_.erase(browser->GetIdentifier());
      identity_reported_.erase(browser->GetIdentifier());
    }
  }
  void OnContextCreated(CefRefPtr<CefBrowser> browser,
                        CefRefPtr<CefFrame> frame,
                        CefRefPtr<CefV8Context> context) override {
    if (frame && frame->IsMain())
      ReportRendererIdentity(browser, frame);  // SUSPENDMEM
    {
      std::string u = frame->GetURL().ToString();
      if (frame->IsMain() && u.rfind("data:text/html", 0) == 0 &&
          (u.find("Browser%20Chrome") != std::string::npos ||
           u.find("ONYX_DL_PANEL") != std::string::npos))
        ChromeRouter()->OnContextCreated(browser, frame, context);
    }
    CefRefPtr<CefV8Value> global = context->GetGlobal();
    global->SetValue("__onyx_early",
                     CefV8Value::CreateString("onyx-early"),
                     V8_PROPERTY_ATTRIBUTE_NONE);
    global->SetValue("__onyx_ctx", CefV8Value::CreateString("ctx-early"),
                     V8_PROPERTY_ATTRIBUTE_NONE);
    std::string url = frame->GetURL().ToString();
    // إطار فرعي about:blank: CEF يعيد استعمال سياقه
    // عند تنقل نفس الأصل (أثبته الحي: لا سياق http
    // ثانٍ)، فنحقن المحفظة فيه بأصل أبيه الموروث
    // وحده؛ تنقل عبر الأصل سياق/عملية جديدة بلا
    // مزوّد. بقية الحقن لا تسري على about:blank.
    // TEAM13: srcdoc يرث أصل الأب كـabout:blank؛ كان
    // بلا مزوّد رغم نفس الأصل (Brave يحقن بقاعدة
    // CanCreateProviders على الأصل الموروث).
    bool inherited_sub =
        !frame->IsMain() && (url == "about:blank" || url == "about:srcdoc");
    if (url.rfind("http", 0) != 0 && !inherited_sub) return;
    // CORE-WEBSTORE-RELABEL-SHELL + WSRR-01/02/03:
    // إعادة تسمية زر المتجر بهوية ONYX RUST مكوّن
    // مدمج كما webstore.ts في Brave، لا حقن Shields
    // تجميلي: تُحقن هنا عند إنشاء سياق كل إطار ذي
    // نطاق متجر (رئيسي وفرعي، كما all_frames:true
    // وdocument_start في manifest الأصل) قبل قراءة
    // البروفايل وبوابة site.enabled أدناه وقبل
    // سكربتات الصفحة في هذا الإطار، فتعمل في تبويب
    // المتجر والخاصة ونافذة المدير حتى لو Shields
    // مطفأة للموقع. النص والنطاق من FFI Rust وحده
    // (مصدر crates/browser، نصوص لغات الأصل الـ68)؛
    // خارج النطاق FFI يرجع 0 فلا حقن. حد بنيوي
    // معلن: CEF بلا API عالم معزول، فالحقن عالم
    // رئيسي لا معزول كcontent script الأصل؛ الحقن
    // لا يعتمد على حارسه (WSGR-03) فزرع أي قيمة
    // قبله لا يمنع المراقب، وازدواج المراقبين
    // محدود بعدد حقنات المضيف وidempotent. السجل
    // يحمل الرابط والإطار (WSRR-03).
    bool webstore_frame = false;
    {
      static thread_local char relabel_buf[32768];
      int rn = onyx_webstore_relabel_js(url.c_str(), relabel_buf,
                                        sizeof(relabel_buf));
      if (rn > 0) {
        webstore_frame = true;
        frame->ExecuteJavaScript(std::string(relabel_buf, rn), url,
                                 0);
        Log("WEBSTORE_RELABEL",
            std::string("source=renderer phase=context-created") +
                (frame->IsMain() ? " frame=main" : " frame=sub") +
                " url=" + SafeUrlForLog(url));
      } else if (rn < 0) {
        Log("WEBSTORE_RELABEL_FAILED",
            std::string("source=renderer phase=context-created") +
                (frame->IsMain() ? " frame=main" : " frame=sub") +
                " code=" + std::to_string(rn) +
                " url=" + SafeUrlForLog(url));
      }
    }
    // TABR-03: خطاف قياس مبكر قبل سكربتات الصفحة في كل
    // إطار (رئيسي وفرعي عبر الأصل): تحرير فعلي موثوق
    // يعلّم المستند، وسياقات WebAudio تُتتبَّع من
    // إنشائها. بلا محتوى وبلا تغيير سلوك الصفحة؛
    // عبث الصفحة به يضر حمايتها هي فقط.
    frame->ExecuteJavaScript(
        "(function(){try{if(!document.__onyxDirtyHook){"
        "document.__onyxDirtyHook=1;"
        "document.addEventListener('input',function(e){"
        "if(e.isTrusted)document.__onyxDirty=1},true)}"
        "if(!window.__onyxAudioHook){window.__onyxAudioHook=1;"
        "window.__onyxAudioCtxs=[];"
        "['AudioContext','webkitAudioContext'].forEach(function(n){"
        "var Orig=window[n];if(!Orig)return;"
        "function Wrapped(){var c=new Orig(...arguments);"
        "window.__onyxAudioCtxs.push(c);return c}"
        "Wrapped.prototype=Orig.prototype;"
        "try{window[n]=Wrapped}catch(e){}})}}catch(e){}})()",
        url, 0);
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
#ifdef _WIN32
      {
        const char* local = std::getenv("LOCALAPPDATA");
        dir = onyx_win::NormalizeSlashes(
                  local ? local : "C:/Users/Default/AppData/Local") +
              "/ONYX/ONYX-RUST/User Data";
      }
#else
      dir = "/tmp/onyx-rust-profile";
#endif
      if (const char* env = std::getenv("ONYX_PROFILE_DIR"); env && *env)
        dir = env;
      else if (auto cmd = CefCommandLine::GetGlobalCommandLine();
               cmd && cmd->HasSwitch("onyx-profile-dir"))
        dir = cmd->GetSwitchValue("onyx-profile-dir").ToString();
    }
    onyx::Profile profile = onyx::LoadProfile(dir);
    std::string host = onyx::HostOf(url);
    onyx::SiteShields site = profile.ForHost(host);
    // WSRR-11: دليل سجل أن إعادة تسمية المتجر عملت
    // وحالة Shields للموقع كما هي فعلًا (مطفأة في
    // مجس المحاكاة عمدًا)، لا استنتاج من صيغة ملف
    // البروفايل وحده. إطار متجر فقط، بلا رابط كامل.
    if (webstore_frame) {
      Log("WEBSTORE_SHIELDS",
          "host=" + host +
              (site.enabled ? " enabled=1" : " enabled=0") +
              (frame->IsMain() ? " frame=main" : " frame=sub") +
              (is_private_ctx ? " private=1" : " private=0"));
    }
    // TEAM12: حقن مزوّد محفظة ONYX RUST Wallet
    // (EIP-1193/6963) قبل سكربتات الصفحة والإضافات
    // بقاعدة Brave للإطارات: رئيسي أو فرعي نفس
    // الأصل عن الرئيسي الأعلى وحده، لا عبر الأصل
    // ولا مبهم sandbox ولا خاصة. قرار Rust، وقناة
    // native تُركَّب مع الحقن وحده قبل سكربت المزوّد.
    {
      // أصل الرئيسي الأعلى من ancestorOrigins في
      // سياق الإطار نفسه (مقابل
      // IsCrossOriginToOutermostMainFrame عند Brave)؛
      // سلسلة GetParent عبر الأصل لا تعطي رابطًا
      // موثوقًا في عارض معزول. فشل القراءة مع إطار
      // فرعي = أصل رئيسي مجهول يرفضه Rust مغلقًا.
      std::string main_frame_url = frame->IsMain() ? url : "";
      bool opaque_origin = false;
      {
        context->Enter();
        CefRefPtr<CefV8Value> retval;
        CefRefPtr<CefV8Exception> exception;
        // إطار فرعي لا يصل لأبيه رغم تطابق الأصل
        // الظاهر = مبهم sandbox في هذا المحرك
        // (location.origin لا يصير null هنا، أثبته
        // الحي؛ وframeElement نفسه متذبذب التوقيت
        // عند إنشاء السياق)؛ رفض مغلق أشد من Brave
        // قليلًا في عشّ عبر-أصل وسيط، موثق TEAM12.
        const char* probe =
            "location.origin+'\\n'+(location.ancestorOrigins.length?"
            "location.ancestorOrigins[location.ancestorOrigins.length-1]"
            ":location.origin)+'\\n'+(function(){try{"
            "return parent.location.href?'fe':'nofe'}"
            "catch(e){return 'nofe'}})()";
        if (context->Eval(probe, url, 0, retval, exception) && retval &&
            retval->IsString()) {
          std::string value = retval->GetStringValue().ToString();
          size_t nl = value.find('\n');
          size_t nl2 =
              nl == std::string::npos ? nl : value.find('\n', nl + 1);
          // about:blank: أصل موروث null وحده علامة
          // sandbox؛ وصول الأب متذبذب توقيتًا هنا.
          opaque_origin = value.substr(0, nl) == "null" ||
                          (!inherited_sub && !frame->IsMain() &&
                           nl2 != std::string::npos &&
                           value.substr(nl2 + 1) == "nofe" &&
                           value.substr(0, nl) ==
                               value.substr(nl + 1, nl2 - nl - 1));
          if (nl != std::string::npos && !frame->IsMain())
            main_frame_url = value.substr(nl + 1, nl2 - nl - 1);
          if (inherited_sub) {
            // about:blank نفس الأصل: origin null عند
            // إنشاء السياق في هذا المحرك (أثبته الحي)،
            // لكن frameElement بلا sandbox وأصل الأب
            // قابل للقراءة؛ sandbox الحقيقي له سمة
            // sandbox أو أب غير قابل للوصول. فشل أي
            // قراءة = مبهم مغلق.
            CefRefPtr<CefV8Value> rv2;
            CefRefPtr<CefV8Exception> ex2;
            const char* probe2 =
                "(function(){var fe=null;try{fe=window.frameElement}"
                "catch(e){}var sb='nofe';try{sb=fe?String(fe.getAttribute"
                "('sandbox')):'nofe'}catch(e){sb='err'}var po='err';"
                "try{po=parent.location.origin}catch(e){}"
                "return sb+'|'+po})()";
            opaque_origin = true;
            if (context->Eval(probe2, url, 0, rv2, ex2) && rv2 &&
                rv2->IsString()) {
              std::string v2 = rv2->GetStringValue().ToString();
              size_t bar = v2.find('|');
              if (bar != std::string::npos &&
                  v2.substr(0, bar) == "null" &&
                  v2.substr(bar + 1).rfind("http", 0) == 0) {
                opaque_origin = false;
                url = v2.substr(bar + 1) + "/";
                if (main_frame_url.empty() || main_frame_url == "null")
                  main_frame_url = url;
              }
            }
          }
          if (inherited_sub && nl != std::string::npos &&
              value.substr(0, nl) != "null")
            url = value.substr(0, nl) + "/";
        }
        context->Exit();
      }
      char meta_buf[512];
      long long js_len = 0;
      int status = 0;
      char* raw = onyx_wallet_provider_js2(
          dir.c_str(), url.c_str(), frame->IsMain() ? 1 : 0,
          main_frame_url.c_str(), is_private_ctx ? 1 : 0,
          opaque_origin ? 1 : 0, &js_len, meta_buf, sizeof(meta_buf),
          &status);
      auto kv = ParseTsvMeta(meta_buf);
      if (raw && js_len > 0) {
        global->SetValue(
            "__onyxWalletNativeRequest",
            CefV8Value::CreateFunction("__onyxWalletNativeRequest",
                                       new WalletNativeHandler(frame)),
            static_cast<cef_v8_propertyattribute_t>(
                V8_PROPERTY_ATTRIBUTE_READONLY |
                V8_PROPERTY_ATTRIBUTE_DONTENUM |
                V8_PROPERTY_ATTRIBUTE_DONTDELETE));
        // تنفيذ متزامن في السياق نفسه قبل سكربتات
        // الصفحة (كما تثبيت Brave في V8 context)؛
        // ExecuteJavaScript غير المتزامن سباقٌ مع
        // سكربت إطار فرعي سريع (تذبذب حي TEAM12).
        {
          CefRefPtr<CefV8Value> retval;
          CefRefPtr<CefV8Exception> exception;
          context->Enter();
          bool ok = context->Eval(
              std::string(raw, static_cast<size_t>(js_len)), url, 0,
              retval, exception);
          context->Exit();
          if (!ok)
            Log("WALLET_PROVIDER_EVAL_FAILED", host);
        }
        Log("WALLET_PROVIDER_INJECTED",
            kv["origin"] + " gate=" + kv["gate"] +
                (frame->IsMain()
                     ? " frame=main"
                     : " frame=subframe main=" + OriginOf(main_frame_url)));
      } else if (!is_private_ctx && frame->IsMain() &&
                 kv["reason"] != "wallet-origin-not-secure") {
        Log("WALLET_PROVIDER_NOT_INJECTED",
            host + " reason=" + kv["reason"]);
      } else if (!is_private_ctx && !frame->IsMain()) {
        // تشخيص قرار فرعي: مضيف/رئيسي/سبب فقط.
        Log("WALLET_SUBFRAME_NOT_INJECTED",
            host + " main=" + OriginOf(main_frame_url) +
                " reason=" + kv["reason"] +
                (opaque_origin ? " opaque=1" : " opaque=0"));
      }

      // TEAM13-ADBLOCK: تركيب الحارس متزامنًا قبل
      // سكربتات الصفحة (ExecuteJavaScript سباق) حين
      // Shields موقع الإطار أو الرئيسي مفعلة؛ القرار
      // نفسه يعيد قراءة البروفايل عند كل نداء.
      {
        onyx::SiteShields main_site =
            main_frame_url.rfind("http", 0) == 0
                ? profile.ForHost(onyx::HostOf(main_frame_url))
                : site;
        // بوابة حارس: ads=Allow (2) عند الإطار والرئيسي
        // معًا يعني قرار Rust مرور دائمًا، فلا لفّ
        // WebSocket/object/setAttribute ولا BroadcastChannel
        // في الصفحة أصلًا (عبء + كشف بلا أي حجب).
        if ((site.enabled && site.ads != 2) ||
            (main_site.enabled && main_site.ads != 2)) {
          global->SetValue(
              "__onyxShieldsGuardDecide",
              CefV8Value::CreateFunction(
                  "__onyxShieldsGuardDecide",
                  new ShieldsGuardHandler(frame, dir, main_frame_url)),
              V8_PROPERTY_ATTRIBUTE_DONTENUM);
          std::string guard_js = R"JS((function(){try{
var decide=window.__onyxShieldsGuardDecide;
try{delete window.__onyxShieldsGuardDecide;}catch(e){}
if(!decide||window.__onyxShieldsGuard)return;
Object.defineProperty(window,'__onyxShieldsGuard',{value:1});
var NativeWS=window.WebSocket;
if(NativeWS){
  function GuardedWebSocket(url,protocols){
    var abs=null;
    try{abs=new URL(String(url),location.href).href;}catch(e){}
    if(abs&&/^wss?:/i.test(abs)){
      var blocked=0;
      try{blocked=decide(abs,'websocket');}catch(e){}
      if(blocked){
        return protocols===undefined
          ?new NativeWS('ws://127.0.0.1:0/onyx-blocked')
          :new NativeWS('ws://127.0.0.1:0/onyx-blocked',protocols);
      }
    }
    return protocols===undefined?new NativeWS(url)
                                 :new NativeWS(url,protocols);
  }
  GuardedWebSocket.prototype=NativeWS.prototype;
  ['CONNECTING','OPEN','CLOSING','CLOSED'].forEach(function(k){
    try{Object.defineProperty(GuardedWebSocket,k,{value:NativeWS[k]});}
    catch(e){}
  });
  try{window.WebSocket=GuardedWebSocket;}catch(e){}
}
function wrapSetter(proto,prop){
  try{
    var desc=Object.getOwnPropertyDescriptor(proto,prop);
    if(!desc||!desc.set||!desc.configurable)return;
    Object.defineProperty(proto,prop,{
      configurable:true,enumerable:desc.enumerable,get:desc.get,
      set:function(v){
        try{
          var abs=new URL(String(v),location.href).href;
          if(/^https?:/i.test(abs)&&decide(abs,'object')){
            desc.set.call(this,'');return;
          }
        }catch(e){}
        desc.set.call(this,v);
      }});
  }catch(e){}
}
if(window.HTMLObjectElement)
  wrapSetter(HTMLObjectElement.prototype,'data');
if(window.HTMLEmbedElement)
  wrapSetter(HTMLEmbedElement.prototype,'src');
var origSetAttr=Element.prototype.setAttribute;
Element.prototype.setAttribute=function(name,value){
  try{
    var n=String(name).toLowerCase();
    if((this.tagName==='OBJECT'&&n==='data')||
       (this.tagName==='EMBED'&&n==='src')){
      var abs=new URL(String(value),location.href).href;
      if(/^https?:/i.test(abs)&&decide(abs,'object'))
        return origSetAttr.call(this,name,'');
    }
  }catch(e){}
  return origSetAttr.apply(this,arguments);
};
// TEAM15/TEAM16: مستمع قرار عامل مشترك عبر
// BroadcastChannel نفس الأصل برمز بروفايل لا
// يعرفه كود الموقع؛ الرد بقرار Rust نفسه ويُعدّ
// حجبًا كحجب صفحة. websocket رد ثنائي كما كان،
// وxmlhttprequest قرار كامل (حجب/redirect بجسم
// محلي/removeparam) وطريقة الطلب الحقيقية؛ أي
// خطأ تحليل/قرار ردّه حجب مغلق. بلا رمز لا مستمع.
try{
  var wsToken='__WS_TOKEN__';
  if(wsToken.length===32){
    var bc=new BroadcastChannel('onyx-ws-decide-'+wsToken);
    bc.onmessage=function(e){
      var d=e.data;
      if(!d||d.t!==wsToken||!d.id||!d.url)return;
      var reply={t:wsToken,id:d.id,blocked:1};
      try{
        if(d.type==='xmlhttprequest'){
          var method=(typeof d.method==='string'&&
            /^[A-Za-z-]{1,16}$/.test(d.method))?d.method:'GET';
          var raw=decide(String(d.url),'xmlhttprequest',method);
          var dec=(typeof raw==='string')?JSON.parse(raw):null;
          if(dec&&dec.code===0){
            reply.blocked=0;
          }else if(dec&&dec.code===3&&dec.rewrite){
            reply.blocked=0;reply.rewrite=String(dec.rewrite);
          }else if(dec&&dec.code===2){
            var bin=atob(dec.body_b64||'');
            var bytes=new Uint8Array(bin.length);
            for(var i=0;i<bin.length;i++)
              bytes[i]=bin.charCodeAt(i);
            reply.blocked=0;
            reply.redirectMime=String(dec.mime||'');
            reply.redirectBody=bytes.buffer;
          }
        }else{
          reply.blocked=decide(String(d.url),'websocket')?1:0;
        }
      }catch(err){reply={t:wsToken,id:d.id,blocked:1};}
      bc.postMessage(reply);
    };
  }
}catch(e){}
}catch(e){}})())JS";
          {
            std::string ws_token = ReadWsDecideToken(dir);
            size_t tp = guard_js.find("__WS_TOKEN__");
            if (tp != std::string::npos)
              guard_js.replace(tp, 12, ws_token);
          }
          CefRefPtr<CefV8Value> guard_retval;
          CefRefPtr<CefV8Exception> guard_exception;
          context->Enter();
          bool guard_ok =
              context->Eval(guard_js, url, 0, guard_retval, guard_exception);
          context->Exit();
          Log(guard_ok ? "SHIELDS_GUARD_INSTALLED"
                       : "SHIELDS_GUARD_FAILED",
              host + (frame->IsMain() ? " frame=main" : " frame=sub"));
        }
      }
      onyx_link_free(raw, js_len > 0 ? js_len : 0);
    }
    if (inherited_sub) return;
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
    // كاش mtime+حجم نفسه لمسار الطلبات، بدل قراءة
    // filters.txt كاملة من القرص مع كل سياق إطار.
    std::string custom = CustomFiltersTextFor(dir);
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
    std::string farbling_token;
    if (frame->GetBrowser()) {
      auto tit = farbling_tokens_.find(frame->GetBrowser()->GetIdentifier());
      if (tit != farbling_tokens_.end()) farbling_token = tit->second;
    }
    char* raw = onyx_link_navigation_alloc(
        host.c_str(), url.c_str(), site_fields.c_str(),
        profile.shields_default ? 1 : 0, profile.gpc ? 1 : 0, -1,
        custom.c_str(), farbling_token.c_str(), &js_len, meta_buf,
        sizeof(meta_buf), &status);
    if (!raw || js_len < 0) {
      Log("INJECTION_FFI_FAILED",
          host + " code=" + std::to_string(status));
      onyx_link_free(raw, js_len > 0 ? js_len : 0);
    } else {
      if (js_len > 0) {
        std::string injection(raw, static_cast<size_t>(js_len));
        // موجة 17أ: عدّاد بصمة اللوحة كان بلا مغذٍّ
        // (kind=2 لا مستدعي له أصلًا). إن حمل الحقن
        // farbling فعليًا (__onyx_farbling من محرك
        // shields نفسه) يُلحق بنفس السكربت — بعد لفّ
        // farbling حتمًا — مُبلِّغ يلفّ الأسطح
        // المموَّهة نفسها ويبلّغ أول نداء حقيقي لكل
        // سطح في المستند عبر علامة جسر المضيف القائمة
        // (الأصل عند المضيف من إطار المتصفح لا النص).
        // أسطح Maximum وحدها (امتداد WebGL/toDataURL)
        // لا تُبلَّغ في Balanced لأنها غير مموَّهة فيه.
        // حد معلن: صفحة تنتحل العلامة بـconsole.log
        // تضخّم عدّاد موقعها وحدها بسقف الأسطح
        // (إلغاء تكرار المضيف site+kind+label).
        bool farbling_balanced =
            injection.find("__onyx_farbling=\"balanced\"") !=
            std::string::npos;
        bool farbling_maximum =
            injection.find("__onyx_farbling=\"maximum\"") !=
            std::string::npos;
        if (farbling_balanced || farbling_maximum) {
          injection +=
              ";(function(){try{if(window.__onyxFpReporter)return;"
              "window.__onyxFpReporter=1;var seen={};"
              "var report=function(s){if(seen[s])return;seen[s]=1;"
              "try{console.log('ONYX_HOST_EVENT\\tfingerprint\\t'+s)}"
              "catch(e){}};"
              "try{var og=CanvasRenderingContext2D.prototype.getImageData;"
              "CanvasRenderingContext2D.prototype.getImageData="
              "function(){report('canvas');"
              "return og.apply(this,arguments);};}catch(e){}"
              "try{var of=AnalyserNode.prototype.getFloatFrequencyData;"
              "AnalyserNode.prototype.getFloatFrequencyData="
              "function(){report('audio');"
              "return of.apply(this,arguments);};}catch(e){}"
              "try{[WebGLRenderingContext,window.WebGL2RenderingContext]"
              ".forEach(function(C){if(!C)return;"
              "var op=C.prototype.getParameter;"
              "C.prototype.getParameter=function(p){"
              "if(p===37445||p===37446)report('webgl-renderer');"
              "return op.apply(this,arguments);};});}catch(e){}";
          if (farbling_maximum) {
            injection +=
                "try{[WebGLRenderingContext,window.WebGL2RenderingContext]"
                ".forEach(function(C){if(!C)return;"
                "var oe=C.prototype.getExtension;"
                "C.prototype.getExtension=function(n){"
                "if(n==='WEBGL_debug_renderer_info')"
                "report('webgl-debug-extension');"
                "return oe.apply(this,arguments);};});}catch(e){}"
                "try{var od=HTMLCanvasElement.prototype.toDataURL;"
                "HTMLCanvasElement.prototype.toDataURL=function(){"
                "report('canvas-data-url');"
                "return od.apply(this,arguments);};}catch(e){}";
          }
          injection += "}catch(e){}})();";
          Log("FINGERPRINT_REPORTER",
              host + (farbling_maximum ? " level=maximum"
                                       : " level=balanced") +
                  (frame->IsMain() ? " frame=main" : " frame=sub"));
        }
        frame->ExecuteJavaScript(injection, url, 0);
      }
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

  void OnContextReleased(CefRefPtr<CefBrowser> browser,
                         CefRefPtr<CefFrame> frame,
                         CefRefPtr<CefV8Context> context) override {
    if (chrome_router_)
      chrome_router_->OnContextReleased(browser, frame, context);
  }

 private:
  CefRefPtr<CefMessageRouterRendererSide> chrome_router_;
  std::set<int> private_browsers_;
  std::map<int, std::string> private_dirs_;
  // موجة 15ب: token جلسة farbling لكل متصفح من المضيف.
  std::map<int, std::string> farbling_tokens_;
  // SUSPENDMEM: نوع كل متصفح في هذه العملية كما زرعه
  // المضيف، ومن بُلّغت هويته من هذه العملية (مرة واحدة؛
  // عملية عارض جديدة لتنقّل عبر موقع تبلّغ من جديد لأن
  // معالجها نسخة جديدة).
  std::map<int, std::string> browser_kinds_;
  std::set<int> identity_reported_;
  void ReportRendererIdentity(CefRefPtr<CefBrowser> browser,
                              CefRefPtr<CefFrame> frame) {
    if (!browser || !frame) return;
    int id = browser->GetIdentifier();
    auto it = browser_kinds_.find(id);
    if (it == browser_kinds_.end() || identity_reported_.count(id))
      return;
    // SUSPMR-05: زمن بدء غير صالح (-1 عند فشل قراءة
    // /proc) لا يُرسل ولا يُعلَّم «بُلِّغ»؛ المحاولة
    // التالية عند OnContextCreated تعيد القراءة.
    long long start = ProcessStartTime(getpid());
    if (start <= 0) return;
    auto msg = CefProcessMessage::Create("onyx-renderer-identity");
    auto args = msg->GetArgumentList();
    args->SetString(0, it->second);
    args->SetInt(1, static_cast<int>(getpid()));
    args->SetString(2, std::to_string(start));
    // S900CR-05: SendProcessMessage في CEF هذا void؛
    // التحقق من صلاحية الإطار/المتصفح قبل الإرسال،
    // والتعليم بعده، وإعادة المحاولة عند غياب الصلاحية
    // (OnContextCreated احتياط) بدل تعليم أعمى.
    if (!frame->IsValid() || !browser->IsValid()) return;
    frame->SendProcessMessage(PID_BROWSER, msg);
    identity_reported_.insert(id);
  }
  IMPLEMENT_REFCOUNTING(Stage1RenderHandler);
};

CefRefPtr<CefRenderProcessHandler> MakeStage1RenderHandler() {
  return new Stage1RenderHandler();
}
