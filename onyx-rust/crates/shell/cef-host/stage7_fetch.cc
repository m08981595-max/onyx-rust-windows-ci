// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: جلب كائنات/أيقونات مواقع + استخراج صفحات stage7

#include "stage7_window.h"


// TEAM13-ADBLOCK: طبقة شبكية لobject/embed PDF فوق
// حارس العارض: تحميل العنصر المُدخل من المحلّل يبدأ
// قبل MutationObserver وDOMNodeInserted (مقاس: القرار
// صحيح والطلب وصل الخادم)، وOnBeforeResourceLoad
// يسلّمه RT_SUB_FRAME بلا Sec-Fetch-Dest. DevTools
// Fetch يعلّق مستندات http/https قبل الخادم، ومالك
// الإطار عبر DOM.getFrameOwner+describeNode يميّز
// OBJECT/EMBED عن IFRAME/الرئيسي بدقة، فلا يُحجب إلا
// مالكه object/embed وبقرار Rust نفسه. كل مستند آخر
// يُستأنف فورًا بلا تعديل؛ خطأ/مهلة = استئناف مسجّل لا
// طلب معلّق. websocket لا يعلّقه Fetch (مقاس TEAM13)
// فيبقى حارس العارض للصفحة، وTEAM14 يضيف حارس عامل
// مخصص عبر هدف DevTools الخاص به (Runtime.addBinding
// + evaluate قبل تشغيل سكربته بـwaitForDebuggerOnStart؛
// Fetch نفسه غير موجود في هدف العامل، مقاس).
class ObjectFetchObserver : public CefDevToolsMessageObserver {
 public:
  explicit ObjectFetchObserver(ShellWindow* shell) : shell_(shell) {
    // TEAM14: أسماء ربط/نتيجة عامل بعشوائية لكل متصفح
    // فلا تصطدم بمتغيرات موقع ولا تُخمَّن من صفحة أخرى.
    static std::atomic<unsigned long long> counter{0};
    unsigned long long seed =
        std::chrono::steady_clock::now().time_since_epoch().count() ^
        (static_cast<unsigned long long>(getpid()) << 32) ^
        (++counter * 0x9e3779b97f4a7c15ULL);
    char hex[24];
    std::snprintf(hex, sizeof(hex), "%016llx",
                  static_cast<unsigned long long>(seed));
    binding_name_ = std::string("__onyxWsGuard") + hex;
    result_name_ = std::string("__onyxWsResult") + hex;
  }

  // TEAM14 (خيط UI): طلب إطار رئيسي/favicon مؤكد من
  // CEF نفسه (RT_MAIN_FRAME/RT_FAVICON في
  // OnBeforeResourceLoad؛ object يصل RT_SUB_FRAME مقاسًا
  // فلا رمز له أبدًا). رمز برابطه الدقيق يُستهلك مرة
  // واحدة: يحلّ تعليقًا معلّقًا مطابقًا أو ينتظر تعليقه،
  // ويعلّم معرّف الإطار الرئيسي منه. بلا رمز/حدث يبقى
  // سؤال المالك ومهلته حماية تعليق كما كانا.
  void NoteMainFrameRequest(CefRefPtr<CefBrowser> browser,
                            const std::string& url) {
    PruneTokens();
    for (auto& kv : pending_) {
      if (kv.second.session.empty() && kv.second.url == url) {
        std::string rid = kv.first;
        LearnMainFrame(browser, kv.second.frame_id, "resource-token");
        Finish(browser, rid, "");
        return;
      }
    }
    if (main_request_tokens_.size() >= 64)
      main_request_tokens_.erase(main_request_tokens_.begin());
    main_request_tokens_.push_back(
        {url, std::chrono::steady_clock::now()});
  }

  int PendingCount() const {
    return static_cast<int>(pending_.size());
  }

  void Enable(CefRefPtr<CefBrowser> browser) {
    Send(browser, "", "Target.setAutoAttach", AutoAttachParams());
    // TEAM14: أهداف iframe عبر-الأصل تُكتشف وتُرفق يدويًا
    // بلا إيقاف؛ إيقافها بـwaitForDebuggerOnStart علّق
    // سكربتاتها رغم استئناف مقبول الرد في CEF Alloy
    // (مقاس: كسر محفظة TEAM12 ‏16/30، والإرفاق اليدوي
    // waiting=0 أعاد تحميلها). الإيقاف للعامل وحده.
    {
      auto discover = CefDictionaryValue::Create();
      discover->SetBool("discover", true);
      auto filter = CefListValue::Create();
      auto iframe = CefDictionaryValue::Create();
      iframe->SetString("type", "iframe");
      iframe->SetBool("exclude", false);
      filter->SetDictionary(0, iframe);
      auto rest = CefDictionaryValue::Create();
      rest->SetBool("exclude", true);
      filter->SetDictionary(1, rest);
      discover->SetList("filter", filter);
      Send(browser, "", "Target.setDiscoverTargets", discover);
    }
    Send(browser, "", "DOM.enable", CefDictionaryValue::Create());
    // TEAM13-REVIEW/TEAM14: إطار رئيسي لا مالك له
    // وDOM.getFrameOwner لا يردّ لتنقّله أبدًا، وردّ
    // getFrameTree يتأخر حتى بعد استئناف التنقّل الأول
    // (مقاس: مهلة 1ث). TEAM14 يتعرّف الرئيسي قبل
    // التعليق بآليتين حقيقيتين: حدث Page.frameStarted-
    // Navigating على جلسة الجذر لإطار لم يُرفق كابن
    // (يصل قبل OnBeforeBrowse أصلًا، مقاس)، ورمز طلب
    // RT_MAIN_FRAME من OnBeforeResourceLoad برابطه.
    // getFrameTree يبقى تأكيدًا لاحقًا، والمهلة حماية
    // أخيرة فقط لا مسارًا عاديًا.
    Send(browser, "", "Page.enable", CefDictionaryValue::Create());
    frame_tree_msg_ids_.insert(
        Send(browser, "", "Page.getFrameTree",
             CefDictionaryValue::Create()));
    Send(browser, "", "Fetch.enable", FetchParams());
    Log("OBJECT_FETCH_ENABLED",
        "browser=" + std::to_string(browser->GetIdentifier()));
  }

  bool OnDevToolsMessage(CefRefPtr<CefBrowser> browser, const void* message,
                         size_t message_size) override {
    // REGRESSION (REDSR-02): إرسال DevTools متزامن داخل
    // إشعار المراقبين يعيد دخول قائمة مراقبي Chromium
    // (Check failed observer_list.h:181 عند الإغلاق).
    // داخل المعالج تُرحَّل الإرسالات لمهمة UI التالية
    // بترتيبها؛ خارج المعالج (التفعيل) فورية كما كانت
    // حتى لا يسبق التنقّل الأول تفعيل Fetch.
    struct InMessage {
      bool& flag;
      bool prev;
      explicit InMessage(bool& f) : flag(f), prev(f) { flag = true; }
      ~InMessage() { flag = prev; }
    } in_message(in_message_);
    auto value = CefParseJSON(message, message_size, JSON_PARSER_RFC);
    if (!value || value->GetType() != VTYPE_DICTIONARY) return false;
    auto root = value->GetDictionary();
    std::string session = root->HasKey("sessionId")
                              ? root->GetString("sessionId").ToString()
                              : "";
    if (root->HasKey("id")) {
      int id = root->GetInt("id");
      if (frame_tree_msg_ids_.erase(id)) {
        auto result = root->GetDictionary("result");
        auto tree = result ? result->GetDictionary("frameTree") : nullptr;
        auto frame = tree ? tree->GetDictionary("frame") : nullptr;
        std::string main_id =
            frame ? frame->GetString("id").ToString() : "";
        if (!main_id.empty())
          LearnMainFrame(browser, main_id, "frame-tree");
        return true;
      }
      if (pdf_eval_ids_.erase(id)) {
        // TEAM15-HOST: رد استطلاع مكوّن عارض PDF؛
        // pages>0 إشارة المكوّن نفسه أن المستند
        // حُمّل (شريط الأدوات يعلن العدد الكلي).
        std::string value;
        if (auto result = root->GetDictionary("result")) {
          if (auto inner = result->GetDictionary("result"))
            value = inner->GetString("value").ToString();
          if (result->HasKey("exceptionDetails")) value = "exception";
        }
        if (value != last_pdf_probe_) {
          last_pdf_probe_ = value;
          Log("PDF_VIEWER_PROBE",
              value.empty() ? std::string("error")
                            : value.substr(0, 160));
        }
        int pages = 0;
        size_t pp = value.find("pages=");
        if (pp != std::string::npos)
          pages = std::atoi(value.c_str() + pp + 6);
        bool component_ready =
            value.find("ready=1") != std::string::npos;
        if (pages > 0 || component_ready) {
          pdf_ready_sessions_.insert(session);
          if (shell_)
            shell_->page().NotePdfViewerReady(browser->GetIdentifier(), pages);
        } else if (value.find("viewer=0") != std::string::npos &&
                   value.find("loc=chrome-extension:") ==
                       std::string::npos &&
                   value.find("loc=about:") == std::string::npos &&
                   value.find("loc=;") == std::string::npos) {
          // إطار معروف الموقع بلا عارض (http/onyx/
          // file...): أوقف استطلاعه فلا عبء DevTools
          // على كل iframe. إطار العارض يبدأ
          // chrome-extension: من أول استطلاع (مقاس)،
          // وabout: وحده يبقى محتمل التنقل.
          pdf_sessions_.erase(session);
        }
        return true;
      }
      if (worker_eval_ids_.erase(id)) {
        std::string value;
        if (auto result = root->GetDictionary("result")) {
          if (auto inner = result->GetDictionary("result"))
            value = inner->GetString("value").ToString();
          if (result->HasKey("exceptionDetails")) value = "exception";
        }
        Log("WORKER_GUARD_EVAL",
            value.empty() ? std::string("error") : value.substr(0, 80));
        return true;
      }
      auto it = by_message_id_.find(id);
      if (it == by_message_id_.end()) {
        if (root->HasKey("error")) {
          auto error = root->GetDictionary("error");
          Log("OBJECT_FETCH_ERROR",
              "id=" + std::to_string(id) + " " +
                  (error
                       ? error->GetString("message").ToString().substr(0, 160)
                       : std::string("unknown")));
        }
        return true;
      }
      std::string request_id = it->second;
      by_message_id_.erase(it);
      auto pit = pending_.find(request_id);
      if (pit == pending_.end()) return true;
      if (root->HasKey("error") || !root->HasKey("result")) {
        // S900DR-04: خطأ DOM ليس كله «بلا مالك». مرحلة
        // describeNode تعني مالكًا موجودًا أصلًا
        // (backendNodeId غير صفر) فلا تعلّم رئيسي أبدًا؛
        // وخطأ getFrameOwner لا يعلّم رئيسيًا إلا برسالة
        // غياب إطار/مالك صريحة. غيره استئناف هذا الطلب
        // وحده (فشل مفتوح معلن بسجل) بلا تعلّم نهائي
        // يفتح حارس object لإطارات لاحقة.
        std::string fid = pit->second.frame_id;
        int stage = pit->second.stage;
        std::string message;
        if (auto error = root->GetDictionary("error"))
          message = error->GetString("message").ToString();
        std::string lower = message;
        for (char& c : lower)
          c = static_cast<char>(std::tolower(
              static_cast<unsigned char>(c)));
        bool no_owner = stage == 0 &&
            (lower.find("no frame") != std::string::npos ||
             lower.find("frame not found") != std::string::npos ||
             lower.find("not found") != std::string::npos ||
             lower.find("no owner") != std::string::npos);
        Log("OBJECT_FETCH_OWNER_ERROR",
            "stage=" + std::to_string(stage) +
                " learn_main=" + (no_owner ? "1" : "0") + " " +
                message.substr(0, 160));
        Finish(browser, request_id, "");
        if (no_owner) LearnMainFrame(browser, fid, "owner-none");
        return true;
      }
      auto result = root->GetDictionary("result");
      if (pit->second.stage == 0) {
        int backend = result ? result->GetInt("backendNodeId") : 0;
        if (!backend) {
          std::string fid = pit->second.frame_id;
          Finish(browser, request_id, "");
          LearnMainFrame(browser, fid, "owner-none");
          return true;
        }
        pit->second.stage = 1;
        auto params = CefDictionaryValue::Create();
        params->SetInt("backendNodeId", backend);
        int next = Send(browser, pit->second.session, "DOM.describeNode",
                        params);
        by_message_id_[next] = request_id;
        return true;
      }
      std::string owner;
      if (result) {
        auto node = result->GetDictionary("node");
        if (node) owner = node->GetString("nodeName").ToString();
      }
      Finish(browser, request_id, owner);
      return true;
    }
    std::string method = root->HasKey("method")
                             ? root->GetString("method").ToString()
                             : "";
    auto params = root->HasKey("params") ? root->GetDictionary("params")
                                         : nullptr;
    if (!params) return false;
    if (method == "Target.attachedToTarget") {
      std::string child = params->GetString("sessionId").ToString();
      auto info = params->GetDictionary("targetInfo");
      std::string kind = info ? info->GetString("type").ToString() : "";
      std::string target_url =
          info ? info->GetString("url").ToString() : "";
      bool waiting = params->GetBool("waitingForDebugger");
      if (!child.empty() && waiting) ArmResumeWatchdog(browser, child);
      if (!child.empty() && kind == "worker") {
        // TEAM14: عامل مخصص موقوف قبل سكربته
        // (waitForDebuggerOnStart)؛ نركّب حارس websocket
        // ثم نستأنفه دائمًا، فلا عامل معلّق أبدًا.
        InstallWorkerGuard(browser, child, target_url);
      } else if (!child.empty() && (kind == "iframe" || kind == "page")) {
        Send(browser, child, "DOM.enable", CefDictionaryValue::Create());
        // Page على iframe أيضًا لتتبع أبنائه المتداخلين
        // (إرفاق OOPIF متداخل بأب معروف).
        Send(browser, child, "Page.enable",
             CefDictionaryValue::Create());
        if (kind == "page") {
          frame_tree_msg_ids_.insert(Send(
              browser, child, "Page.getFrameTree",
              CefDictionaryValue::Create()));
        }
        Send(browser, child, "Fetch.enable", FetchParams());
        Log("OBJECT_FETCH_ATTACHED",
            "type=" + kind + " url=" + SafeUrlForLog(target_url));
        // TEAM15-HOST: إطار مكوّن عارض PDF يصل
        // attachedToTarget برابط فارغ (مقاس) ثم
        // يتنقل لصفحة الامتداد، فلا يُعرف من رابط
        // الإرفاق. استطلع كل إطار فرعي بإشارة
        // المكوّن نفسه؛ الاستطلاع يتوقف عند أول
        // موقع http/https معروف بلا عارض، ويكمل
        // لصفحة chrome-extension حتى عدد الصفحات.
        if (kind == "iframe") {
          pdf_sessions_.insert(child);
          PollPdfViewer(browser, child, 0);
        }
        if (waiting) ResumeTarget(browser, child);
      } else if (!child.empty() && waiting) {
        // أي هدف آخر موقوف (service_worker وغيره) يُستأنف
        // فورًا؛ لا WebSocket في عامل خدمة أصلًا، وعامل
        // مشترك لا يصل autoAttach جلسة الصفحة (مقاس:
        // getTargets يراه attached=false) فيبقى حدًا معلنًا.
        ResumeTarget(browser, child);
      }
      return true;
    }
    if (method == "Target.targetCreated") {
      auto info = params->GetDictionary("targetInfo");
      std::string kind = info ? info->GetString("type").ToString() : "";
      std::string target_id =
          info ? info->GetString("targetId").ToString() : "";
      std::string parent =
          info ? info->GetString("parentFrameId").ToString() : "";
      if (kind == "iframe" && !target_id.empty()) {
        // إرفاق إطارات هذا المتصفح وحدها (أب معروف:
        // رئيسي/ابن متتبَّع) فلا تلتقط نوافذ أخرى أهدافها.
        if (main_frame_ids_.count(parent) ||
            child_frame_ids_.count(parent)) {
          AttachIframeTarget(browser, target_id);
        } else if (pending_iframe_targets_.size() < 64) {
          pending_iframe_targets_[target_id] = parent;
        }
      }
      return true;
    }
    if (method == "Target.targetDestroyed") {
      pending_iframe_targets_.erase(
          params->GetString("targetId").ToString());
      return true;
    }
    if (method == "Target.detachedFromTarget") {
      std::string child = params->GetString("sessionId").ToString();
      worker_sessions_.erase(child);
      waiting_sessions_.erase(child);
      pdf_sessions_.erase(child);
      return true;
    }
    if (method == "Page.frameAttached") {
      std::string fid = params->GetString("frameId").ToString();
      if (!fid.empty()) {
        child_frame_ids_.insert(fid);
        AttachPendingIframes(browser);
      }
      return true;
    }
    if (method == "Page.frameDetached") {
      child_frame_ids_.erase(params->GetString("frameId").ToString());
      owner_cache_.erase(params->GetString("frameId").ToString());
      return true;
    }
    if (method == "Page.frameStartedNavigating") {
      // TEAM14: حدث جلسة الجذر لإطار لم يُرفق كابن هو
      // الإطار الرئيسي نفسه، ويصل قبل تعليق Fetch
      // لتنقّله الأول (مقاس) فيُستأنف بلا مهلة مالك.
      // إطارات object/iframe تُرفق كأبناء قبل تنقّلها
      // (مقاس) فلا تُصنَّف رئيسية أبدًا بهذا الطريق.
      std::string fid = params->GetString("frameId").ToString();
      // REGRESSION (REDSR-01): معرّف الإطار الرئيسي قد
      // يتغير بتنقّل عابر للعمليات؛ اشتراط مجموعة فارغة
      // كان يترك الرئيسي الجديد لسؤال مالك لا يردّ
      // ومهلته، فيُعلَّق تبويبه وPOSTه معلّق في Fetch.
      // REGR-02 (مقاس بمجس 30 object): إطار object قد
      // يبدأ تنقّله قبل وصول frameAttached له تحت
      // الدفعة، فتعلّمه رئيسيًا فورًا كان يفتح حارس
      // object لنحو نصفها (OBJECT_FETCH_MAIN=31).
      // الحسم: أول رئيسي (لا معروف بعد) يُتعلَّم فورًا؛
      // إطار مجهول لاحق مرشّح مؤجل 500ms — object/iframe
      // يُرفق كابن خلالها فيُلغى، ورئيسي عابر للعمليات
      // لا يُرفق أبدًا فيُتعلَّم بعدها ويحلّ معلّقاته.
      // أثناء التأجيل طلب Fetch معلّق وبوابة
      // DEFERRED_FETCH تحمي التعليق (REDSR-01 باقٍ).
      // SUSPMR-01: لا تعلّم رئيسي بمؤقّت أبدًا. نافذة
      // التأجيل (500ms ثم 3ث) كانت تسابق frameAttached
      // ومهلة مالك Fetch معًا؛ تحت الحمل تأخر الإرفاق
      // فوقها فتعلّمت أجسام object رئيسية وتجاوزت قرار
      // المالك (owners=19/30 وmains=32 مقاسًا في مراجعة
      // SUSPENDMEM المستقلة). الحسم بلا سباق زمني: أول
      // إطار (لا رئيسي معروف بعد) يُتعلَّم فورًا، وكل
      // إطار مجهول لاحق يحسمه سؤال مالك DOM نفسه عند
      // تعليق Fetch له — مالك object/embed قرار حجب،
      // وبلا مالك (backend=0 أو خطأ غياب صريح) رئيسي يُتعلَّم
      // هناك، ورمز مورد RT_MAIN_FRAME وframe-tree
      // طريقان مؤكدان آخران. أثناء الانتظار الطلب معلّق
      // وبوابة DEFERRED_FETCH تحمي التعليق (REDSR-01).
      if (session.empty() && !fid.empty() &&
          !child_frame_ids_.count(fid) &&
          !main_frame_ids_.count(fid) &&
          main_frame_ids_.empty()) {
        LearnMainFrame(browser, fid, "frame-event");
      }
      return true;
    }
    if (method == "Runtime.bindingCalled") {
      if (params->GetString("name").ToString() == binding_name_ &&
          worker_sessions_.count(session))
        DecideWorkerWebSocket(browser, session,
                              params->GetString("payload").ToString());
      return true;
    }
    if (method != "Fetch.requestPaused") return false;
    std::string request_id = params->GetString("requestId").ToString();
    auto request = params->GetDictionary("request");
    std::string url = request ? request->GetString("url").ToString() : "";
    std::string frame_id = params->GetString("frameId").ToString();
    if (request_id.empty() || frame_id.empty()) {
      if (!request_id.empty()) {
        auto answer = CefDictionaryValue::Create();
        answer->SetString("requestId", request_id);
        Send(browser, session, "Fetch.continueRequest", answer);
      }
      return true;
    }
    if (main_frame_ids_.count(frame_id)) {
      auto answer = CefDictionaryValue::Create();
      answer->SetString("requestId", request_id);
      Send(browser, session, "Fetch.continueRequest", answer);
      return true;
    }
    // TEAM14: رمز طلب رئيسي/favicon مؤكد من CEF برابطه
    // الدقيق (جلسة جذر وحدها) يُستهلك مرة ويعلّم
    // الرئيسي؛ object لا رمز له فيمضي لسؤال المالك.
    if (session.empty() && ConsumeToken(url)) {
      LearnMainFrame(browser, frame_id, "resource-token");
      auto answer = CefDictionaryValue::Create();
      answer->SetString("requestId", request_id);
      Send(browser, session, "Fetch.continueRequest", answer);
      return true;
    }
    // REGR-02: مالك إطار معروف من تنقّل سابق لنفس
    // الإطار لا يُسأل مجددًا؛ الكاش يُمسح عند انفصال
    // الإطار فلا يرث إطار جديد قرار مالك قديم.
    auto cached_owner = owner_cache_.find(frame_id);
    if (cached_owner != owner_cache_.end()) {
      Pending done;
      done.session = session;
      done.url = url;
      done.frame_id = frame_id;
      pending_[request_id] = done;
      Finish(browser, request_id, cached_owner->second);
      return true;
    }
    Pending pending;
    pending.session = session;
    pending.url = url;
    pending.frame_id = frame_id;
    pending_[request_id] = pending;
    auto owner_params = CefDictionaryValue::Create();
    owner_params->SetString("frameId", frame_id);
    int id = Send(browser, session, "DOM.getFrameOwner", owner_params);
    by_message_id_[id] = request_id;
    // مهلة أمان أخيرة: لا مستند معلّق أبدًا إن ضاع رد
    // DOM أو فات حدث/رمز الرئيسي. رد مالك object/embed
    // مقاس 10–80ms بلا حمل، لكن REGR-02 قاس 26/30
    // timeout بمهلة 1ث تحت حمل مشترك. SUSPMR-01:
    // المهلة 10ث لا 3ث؛ بلا تعلّم مؤقّت صار رد المالك
    // هو الحسم الوحيد للإطار المجهول، فمهلة قصيرة تحت
    // حمل تعيد الفشل المفتوح من باب آخر. الرئيسي لا
    // يدفعها (متعلَّم/رمز/بلا مالك يرد فورًا)، وثمنها
    // تأخير مستند إطار فرعي مجهول المالك حتى 10ث عند
    // ضياع الرد فقط، وبوابة DEFERRED_FETCH تمنع تعليق
    // التبويب طوالها. حدّ فشل مفتوح معلن باقٍ بعدها.
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ObjectFetchObserver> self,
               CefRefPtr<CefBrowser> b, std::string rid) {
              if (self->pending_.count(rid)) {
                Log("OBJECT_FETCH_TIMEOUT",
                    rid.substr(0, 64) + " pending=" +
                        std::to_string(self->pending_.size()));
                self->Finish(b, rid, "");
              }
            },
            CefRefPtr<ObjectFetchObserver>(this), browser, request_id),
        10000);
    return true;
  }

 private:
  struct Pending {
    std::string session;
    std::string url;
    std::string frame_id;
    int stage = 0;
  };

  // TEAM14: تعلّم معرّف الإطار الرئيسي وحلّ أي تعليق
  // مطابق فورًا؛ السجل عند أول تعلّم فقط وبطريقته.
  void LearnMainFrame(CefRefPtr<CefBrowser> browser,
                      const std::string& frame_id, const char* via) {
    if (frame_id.empty()) return;
    if (main_frame_ids_.size() >= 16 &&
        !main_frame_ids_.count(frame_id))
      main_frame_ids_.erase(main_frame_ids_.begin());
    if (main_frame_ids_.insert(frame_id).second)
      Log("OBJECT_FETCH_MAIN",
          "id=" + frame_id + " via=" + via);
    std::vector<std::string> done;
    for (auto& kv : pending_)
      if (kv.second.frame_id == frame_id) done.push_back(kv.first);
    for (auto& rid : done) Finish(browser, rid, "");
    AttachPendingIframes(browser);
  }
  void AttachIframeTarget(CefRefPtr<CefBrowser> browser,
                          const std::string& target_id) {
    auto attach = CefDictionaryValue::Create();
    attach->SetString("targetId", target_id);
    attach->SetBool("flatten", true);
    Send(browser, "", "Target.attachToTarget", attach);
  }
  void AttachPendingIframes(CefRefPtr<CefBrowser> browser) {
    std::vector<std::string> ready;
    for (auto& kv : pending_iframe_targets_)
      if (main_frame_ids_.count(kv.second) ||
          child_frame_ids_.count(kv.second))
        ready.push_back(kv.first);
    for (auto& target_id : ready) {
      pending_iframe_targets_.erase(target_id);
      AttachIframeTarget(browser, target_id);
    }
  }
  void PruneTokens() {
    auto now = std::chrono::steady_clock::now();
    main_request_tokens_.erase(
        std::remove_if(main_request_tokens_.begin(),
                       main_request_tokens_.end(),
                       [&](const auto& t) {
                         return now - t.second >
                                std::chrono::seconds(15);
                       }),
        main_request_tokens_.end());
  }
  bool ConsumeToken(const std::string& url) {
    PruneTokens();
    for (size_t i = 0; i < main_request_tokens_.size(); ++i) {
      if (main_request_tokens_[i].first == url) {
        main_request_tokens_.erase(main_request_tokens_.begin() +
                                   static_cast<long>(i));
        return true;
      }
    }
    return false;
  }
  // TEAM14: استئناف هدف موقوف عند البدء دائمًا؛ حارس
  // زمني 3ث يمنع تعليق عامل/إطار إن فات مسار الاستئناف.
  void ResumeTarget(CefRefPtr<CefBrowser> browser,
                    const std::string& session) {
    waiting_sessions_.erase(session);
    // Runtime.enable أولًا: بدونه لا يستأنف هدف iframe
    // عبر-الأصل الموقوف (كسر محفظة TEAM12 حيًا 16/30).
    Send(browser, session, "Runtime.enable",
         CefDictionaryValue::Create());
    Send(browser, session, "Runtime.runIfWaitingForDebugger",
         CefDictionaryValue::Create());
  }
  void ArmResumeWatchdog(CefRefPtr<CefBrowser> browser,
                         const std::string& session) {
    waiting_sessions_.insert(session);
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ObjectFetchObserver> self,
               CefRefPtr<CefBrowser> b, std::string session) {
              if (self->waiting_sessions_.count(session)) {
                Log("OBJECT_FETCH_RESUME_WATCHDOG", session.substr(0, 8));
                self->ResumeTarget(b, session);
              }
            },
            CefRefPtr<ObjectFetchObserver>(this), browser, session),
        3000);
  }
  // TEAM15-HOST: استطلاع إشارة جاهزية مكوّن عارض
  // PDF في جلسته: عنصر pdf-viewer وشريط أدواته
  // (#numPages عدد صفحات المستند الكلي) لا يعلن
  // عددًا قبل تحميل المستند في المكوّن. كل 500ms
  // حتى 120 محاولة (60ث) أو الإشارة؛ لا مؤقّت
  // جاهزية أعمى بعد الآن. الاستطلاع قراءة DOM
  // المكوّن فقط، بلا محتوى مستند يغادر الجلسة
  // (عدد صفحات وحالة عناصر فقط في السجل).
  void PollPdfViewer(CefRefPtr<CefBrowser> browser,
                     const std::string& session, int attempt) {
    if (!pdf_sessions_.count(session)) return;
    if (attempt > 120) {
      Log("PDF_VIEWER_PROBE_EXHAUSTED",
          "defect-pdf-viewer-ready-signal-not-seen attempts=120");
      return;
    }
    auto eval_params = CefDictionaryValue::Create();
    eval_params->SetString(
        "expression",
        "(function(){try{"
        "var v=document.querySelector('pdf-viewer');"
        "var sr=v&&v.shadowRoot;"
        // مكوّنات متداخلة: pdf-toolbar ظلّه الخاص فيه
        // #numPages/#pageSelector، فالبحث عميق عبر
        // كل جذور الظل لا جذر pdf-viewer وحده.
        "function deep(root,s,d){if(!root||d>6)return null;"
        "try{var f=root.querySelector(s);if(f)return f;"
        "var all=root.querySelectorAll('*');"
        "for(var i=0;i<all.length;i++){if(all[i].shadowRoot){"
        "var r=deep(all[i].shadowRoot,s,d+1);if(r)return r;}}}"
        "catch(e){}return null}"
        "function q(s){return deep(sr,s,0)}"
        "var num=q('#numPages');var sel=q('#pageSelector');"
        "var plugin=q('#plugin')||document.querySelector('embed');"
        "var pages=0;"
        "if(num){var m=String(num.textContent).match(/[0-9]+/);"
        "if(m)pages=parseInt(m[0],10);}"
        "var tb=q('#toolbar');"
        "var txt='';try{if(tb&&tb.shadowRoot)txt="
        "tb.shadowRoot.textContent.replace(/\\s+/g,' ');}"
        "catch(e){}"
        // عدد الصفحات من المكوّن نفسه: نص شريط الأدوات
        // ‎/ N‎ أو خصائص العنصر أو مصغّرات الشريط
        // الجانبي؛ #numPages غائب في هذا البناء (مقاس).
        "if(!pages){var sm=txt.match(/(?:\\/|of)\\s*([0-9]+)/);"
        "if(sm)pages=parseInt(sm[1],10);}"
        "var pc='';try{pc=[v&&v.pageCount,v&&v.pageCount_,"
        "tb&&tb.pageCount,tb&&tb.pageCount_].join(',');}catch(e){}"
        "if(!pages){var pm=pc.match(/[1-9][0-9]*/);"
        "if(pm)pages=parseInt(pm[0],10);}"
                // TEAM16-RECORDING: الجاهزية تُحسم قبل مسح
        // المصغّرات العميق؛ كان deepAll يجوب كل عناصر
        // كل جذور الظل في كل استطلاع (500ms) ولو
        // العارض جاهزًا وعدد الصفحات معروفًا، فينافس
        // رسم PDF نفسه تحت الحمل خاصة بمستند كبير.
        // المصغّرات مصدر عدد أخير فقط بلا جاهزية/عدد.
        "var selval=sel?parseInt(sel.value,10):0;"
        "var ready=(selval>=1&&plugin&&plugin.type)?1:0;"
        "function deepAll(root,sel2,d,out){if(!root||d>6)return;"
        "try{root.querySelectorAll(sel2).forEach("
        "function(e){out.push(e)});"
        "root.querySelectorAll('*').forEach(function(e){"
        "if(e.shadowRoot)deepAll(e.shadowRoot,sel2,d+1,out)});}"
        "catch(e){}}"
        "var thumbs=[];"
        "if(!ready&&!pages){deepAll(sr,'pdf-thumbnail',0,thumbs);"
        "if(thumbs.length)pages=thumbs.length;}"
        "return 'pages='+pages+';ready='+ready+';viewer='+(v?1:0)+"
        "';shadow='+(sr?1:0)+"
        "';page='+(sel?String(sel.value):'')+"
        "';plugin='+(plugin?String(plugin.type):'')+"
        "';rs='+document.readyState+"
        "';loc='+location.protocol+"
        "';pc='+pc+';thumbs='+thumbs.length+"
        "';txt='+txt.slice(0,60);"
        "}catch(e){return 'pages=0;err='+e}})()");
    eval_params->SetBool("returnByValue", true);
    pdf_eval_ids_.insert(
        Send(browser, session, "Runtime.evaluate", eval_params));
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<ObjectFetchObserver> self,
               CefRefPtr<CefBrowser> b, std::string session,
               int attempt) {
              // توقف بعد الإشارة: NotePdfViewerReady
              // يعلّم الجلسة جاهزة فيزيلها من الاستطلاع.
              if (self->pdf_ready_sessions_.count(session)) return;
              self->PollPdfViewer(b, session, attempt + 1);
            },
            CefRefPtr<ObjectFetchObserver>(this), browser, session,
            attempt),
        // TEAM16-RECORDING: تراجع تدريجي تحت الحمل؛
        // 500ms أول 5ث ثم 1ث ثم 2ث، فلا ينافس
        // الاستطلاع رسم المستند البطيء أصلًا، وبوابة
        // الطباعة تؤجل بعيبها المعلن حتى الإشارة.
        attempt < 10 ? 500 : attempt < 30 ? 1000 : 2000);
  }
  // TEAM14: حارس websocket عامل مخصص. العامل موقوف قبل
  // سكربته؛ Runtime.addBinding قناة قرار غير متزامنة
  // للمضيف (قرار Rust نفسه بإعداد موقع الرئيسي وفلاتر
  // بروفايل النافذة، خاصة بمجلدها)، والمنشئ الملفوف
  // يعيد وكيلًا بواجهة WebSocket: المحجوب error/close
  // 1006 بلا مصافحة، والمسموح مقبس أصلي تُمرَّر أحداثه
  // وإرسالاته المعلّقة. حدود معلنة: قابل للكشف/العبث
  // من كود العامل نفسه كحارس الصفحة، إرسال قبل الفتح
  // يُصفّ بدل رمي الأصلي، ولا حارس لعامل مشترك/خدمة.
  void InstallWorkerGuard(CefRefPtr<CefBrowser> browser,
                          const std::string& session,
                          const std::string& worker_url) {
    std::string fp = browser && browser->GetMainFrame()
                         ? browser->GetMainFrame()->GetURL().ToString()
                         : "";
    if (shell_ && fp.rfind("http", 0) == 0 &&
        !shell_->fetch().SiteShieldsFor(onyx::HostOf(fp)).enabled) {
      Log("WORKER_GUARD_SKIPPED",
          SafeUrlForLog(worker_url) + " shields=off");
      ResumeTarget(browser, session);
      return;
    }
    worker_sessions_.insert(session);
    Send(browser, session, "Runtime.enable",
         CefDictionaryValue::Create());
    auto binding = CefDictionaryValue::Create();
    binding->SetString("name", binding_name_);
    Send(browser, session, "Runtime.addBinding", binding);
    std::string js = WorkerGuardJs();
    auto eval_params = CefDictionaryValue::Create();
    eval_params->SetString("expression", js);
    eval_params->SetBool("returnByValue", true);
    worker_eval_ids_.insert(
        Send(browser, session, "Runtime.evaluate", eval_params));
    Log("WORKER_GUARD_INSTALLED", SafeUrlForLog(worker_url));
    ResumeTarget(browser, session);
  }
  void DecideWorkerWebSocket(CefRefPtr<CefBrowser> browser,
                             const std::string& session,
                             const std::string& payload) {
    auto value = CefParseJSON(payload.data(), payload.size(),
                              JSON_PARSER_RFC);
    if (!value || value->GetType() != VTYPE_DICTIONARY) return;
    auto root = value->GetDictionary();
    std::string id = root->GetString("id").ToString();
    std::string url = root->GetString("url").ToString();
    bool id_ok = !id.empty() && id.size() <= 80 &&
                 id.find_first_not_of(
                     "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
                     "0123456789_-") == std::string::npos;
    if (!id_ok) return;  // بلا رد: مهلة الوكيل تغلقه مغلقًا
    bool url_ok = url.size() <= 8192 &&
                  (url.rfind("ws://", 0) == 0 ||
                   url.rfind("wss://", 0) == 0);
    bool block = false;
    std::string host;
    bool third = false;
    if (url_ok && shell_) {
      std::string fp = browser && browser->GetMainFrame()
                           ? browser->GetMainFrame()->GetURL().ToString()
                           : "";
      if (fp.rfind("http", 0) == 0) {
        host = onyx::HostOf(fp);
        onyx::SiteShields site = shell_->fetch().SiteShieldsFor(host);
        if (site.enabled) {
          std::string custom = CustomFiltersTextFor(shell_->DataDir());
          std::vector<char> out(
              std::max<size_t>(url.size() + 1, 8192));
          char mime[128] = {0};
          char resource_name[256] = {0};
          int out_len = 0;
          int decision = onyx_shields_decide_full(
              url.c_str(), fp.c_str(), "websocket", site.ads,
              custom.c_str(), "GET", 1, out.data(),
              static_cast<int>(out.size()), &out_len, mime,
              static_cast<int>(sizeof(mime)), resource_name,
              static_cast<int>(sizeof(resource_name)));
          block = decision == 1 || decision == 4 || decision == -2;
          third = onyx::ThirdParty(url, fp);
        }
      }
    }
    if (block) {
      Log("BLOCKED", SafeUrlForLog(url) + " fp=" + host +
                         " type=websocket via=worker-guard");
      if (shell_) shell_->fetch().NoteBlocked(third, host, url);
    }
    auto eval_params = CefDictionaryValue::Create();
    eval_params->SetString("expression", result_name_ + "('" + id +
                                             "'," +
                                             (block ? "1" : "0") + ")");
    Send(browser, session, "Runtime.evaluate", eval_params);
  }
  std::string WorkerGuardJs() {
    std::string js = R"JS((function(){try{
var NativeWS=self.WebSocket;
if(!NativeWS||self.__onyxWorkerGuard)return 'noguard';
self.__onyxWorkerGuard=1;
var pending={},seq=0;
self.__RESULT__=function(id,blocked){
  var f=pending[id]; if(f){delete pending[id]; f(blocked);}
};
function Guarded(url,protocols){
  var abs=null;
  try{abs=new URL(String(url),location.href).href;}catch(e){}
  if(!abs||!/^wss?:/i.test(abs)){
    return protocols===undefined?new NativeWS(url)
                                 :new NativeWS(url,protocols);
  }
  var me=this;
  this.url=abs;this.readyState=0;this.extensions='';
  this.protocol='';this.binaryType='blob';
  this._queue=[];this._queuedBytes=0;
  this._real=null;this._closePending=null;this._decided=false;
  var id='w'+(++seq)+'-'+Math.floor(Math.random()*1e15).toString(36)+
         Math.floor(Math.random()*1e15).toString(36);
  var timer=setTimeout(function(){
    if(pending[id]){delete pending[id];me._fail();}
  },15000);
  pending[id]=function(blocked){
    clearTimeout(timer);
    if(me._decided)return; me._decided=true;
    if(blocked||me._closePending){me._fail();return;}
    var real;
    try{
      real=protocols===undefined?new NativeWS(url)
                                :new NativeWS(url,protocols);
    }catch(e){me._fail();return;}
    me._real=real;me.url=real.url;
    try{real.binaryType=me.binaryType;}catch(e){}
    real.onopen=function(){
      me.readyState=1;me.protocol=real.protocol;
      me.extensions=real.extensions;
      var q=me._queue;me._queue=[];me._queuedBytes=0;
      for(var i=0;i<q.length;i++){try{real.send(q[i]);}catch(e){}}
      me._fire(new Event('open'));
    };
    real.onmessage=function(e){
      var ev;
      try{ev=new MessageEvent('message',{data:e.data,
        origin:e.origin,lastEventId:e.lastEventId});}
      catch(err){ev=e;}
      me._fire(ev);
    };
    real.onerror=function(){me._fire(new Event('error'));};
    real.onclose=function(e){
      me.readyState=3;
      var ev;
      try{ev=new CloseEvent('close',{code:e.code,
        reason:e.reason,wasClean:e.wasClean});}
      catch(err){ev=e;}
      me._fire(ev);
    };
  };
  try{self.__BINDING__(JSON.stringify({id:id,url:abs}));}
  catch(e){if(pending[id]){delete pending[id];clearTimeout(timer);
    pending[id]=null;me._decided=true;me._fail();}}
}
// لا سلسلة NativeWS.prototype: خصائصها الواصفة
// (readyState/onopen) ترمي على وكيل غير أصلي؛
// EventTarget يعطي مستمعين حقيقيين وهدف حدث صحيحًا،
// وinstanceof WebSocket كاذب حدّ معلن كحارس الصفحة.
Guarded.prototype=Object.create(EventTarget.prototype);
Guarded.prototype.constructor=Guarded;
Guarded.prototype._fail=function(){
  if(this.readyState===3)return;
  this.readyState=3;this._queue=[];this._queuedBytes=0;
  this._fire(new Event('error'));
  var ev;
  try{ev=new CloseEvent('close',{code:1006,wasClean:false});}
  catch(e){ev=new Event('close');}
  this._fire(ev);
};
Guarded.prototype._fire=function(ev){
  var h=this['on'+ev.type];
  if(typeof h==='function'){try{h.call(this,ev);}catch(e){}}
  try{this.dispatchEvent(ev);}catch(e){}
};
Guarded.prototype.send=function(data){
  if(this.readyState===1&&this._real){this._real.send(data);return;}
  if(this.readyState===0){
    this._queue.push(data);
    this._queuedBytes+=typeof data==='string'?data.length:
      (data&&data.byteLength)||(data&&data.size)||0;
    return;
  }
  throw new DOMException('WebSocket is not open','InvalidStateError');
};
Guarded.prototype.close=function(code,reason){
  if(this.readyState===3)return;
  if(this._real){this.readyState=2;this._real.close(code,reason);}
  else{this._closePending=[code,reason];this.readyState=2;}
};
Object.defineProperty(Guarded.prototype,'bufferedAmount',{
  get:function(){
    return this._queuedBytes+
      (this._real?this._real.bufferedAmount:0);
  }});
['CONNECTING','OPEN','CLOSING','CLOSED'].forEach(function(k,i){
  Guarded[k]=i;Guarded.prototype[k]=i;
});
self.WebSocket=Guarded;
return 'installed';
}catch(e){return 'err:'+e}})())JS";
    auto replace_all = [](std::string& text, const std::string& from,
                          const std::string& to) {
      size_t pos = 0;
      while ((pos = text.find(from, pos)) != std::string::npos) {
        text.replace(pos, from.size(), to);
        pos += to.size();
      }
    };
    replace_all(js, "__BINDING__", binding_name_);
    replace_all(js, "__RESULT__", result_name_);
    return js;
  }
  void Finish(CefRefPtr<CefBrowser> browser, const std::string& request_id,
              const std::string& owner) {
    auto it = pending_.find(request_id);
    if (it == pending_.end()) return;
    Pending pending = it->second;
    pending_.erase(it);
    if (!owner.empty() && !pending.frame_id.empty()) {
      if (owner_cache_.size() >= 256) owner_cache_.clear();
      owner_cache_[pending.frame_id] = owner;
    }
    bool block = false;
    std::string host;
    bool third = false;
    if ((owner == "OBJECT" || owner == "EMBED") && shell_) {
      std::string fp = browser && browser->GetMainFrame()
                           ? browser->GetMainFrame()->GetURL().ToString()
                           : pending.url;
      if (fp.empty() || fp.rfind("data:", 0) == 0) fp = pending.url;
      host = onyx::HostOf(fp);
      onyx::SiteShields site = shell_->fetch().SiteShieldsFor(host);
      if (site.enabled) {
        std::string custom = CustomFiltersTextFor(shell_->DataDir());
        std::vector<char> out(
            std::max<size_t>(pending.url.size() + 1, 8192));
        char mime[128] = {0};
        char resource_name[256] = {0};
        int out_len = 0;
        int decision = onyx_shields_decide_full(
            pending.url.c_str(), fp.c_str(), "object", site.ads,
            custom.c_str(), "GET", 1, out.data(),
            static_cast<int>(out.size()), &out_len, mime,
            static_cast<int>(sizeof(mime)), resource_name,
            static_cast<int>(sizeof(resource_name)));
        block = decision == 1 || decision == 4 || decision == -2;
        third = onyx::ThirdParty(pending.url, fp);
      }
      Log("OBJECT_FETCH_OWNER",
          SafeUrlForLog(pending.url) + " owner=" + owner +
              (block ? " block=1" : " block=0"));
    }
    auto answer = CefDictionaryValue::Create();
    answer->SetString("requestId", request_id);
    if (block) {
      answer->SetString("errorReason", "BlockedByClient");
      Send(browser, pending.session, "Fetch.failRequest", answer);
      Log("BLOCKED", SafeUrlForLog(pending.url) + " fp=" + host +
                         " type=object via=devtools-fetch");
      if (shell_) shell_->fetch().NoteBlocked(third, host, pending.url);
    } else {
      Send(browser, pending.session, "Fetch.continueRequest", answer);
    }
  }
  static CefRefPtr<CefDictionaryValue> AutoAttachParams() {
    auto params = CefDictionaryValue::Create();
    params->SetBool("autoAttach", true);
    // TEAM14: إيقاف عند البدء للعامل المخصص وحده
    // (filter) حتى يُركَّب حارسه قبل سكربته؛ بقية
    // الأهداف لا تُرفق تلقائيًا ولا تُوقَف (iframe
    // يدويًا أعلاه، وpage بمتصفحه ومراقبه الخاص).
    params->SetBool("waitForDebuggerOnStart", true);
    params->SetBool("flatten", true);
    auto filter = CefListValue::Create();
    auto worker = CefDictionaryValue::Create();
    worker->SetString("type", "worker");
    worker->SetBool("exclude", false);
    filter->SetDictionary(0, worker);
    auto rest = CefDictionaryValue::Create();
    rest->SetBool("exclude", true);
    filter->SetDictionary(1, rest);
    params->SetList("filter", filter);
    return params;
  }
  static CefRefPtr<CefDictionaryValue> FetchParams() {
    auto patterns = CefListValue::Create();
    const char* specs[][2] = {{"http://*", "Document"},
                              {"https://*", "Document"},
                              {"http://*", "Other"},
                              {"https://*", "Other"}};
    int i = 0;
    for (auto& spec : specs) {
      auto pattern = CefDictionaryValue::Create();
      pattern->SetString("urlPattern", spec[0]);
      pattern->SetString("resourceType", spec[1]);
      pattern->SetString("requestStage", "Request");
      patterns->SetDictionary(i++, pattern);
    }
    auto params = CefDictionaryValue::Create();
    params->SetList("patterns", patterns);
    return params;
  }
  int Send(CefRefPtr<CefBrowser> browser, const std::string& session,
           const std::string& method,
           CefRefPtr<CefDictionaryValue> params) {
    int id = next_id_++;
    if (!browser || !browser->GetHost()) return id;
    auto root = CefDictionaryValue::Create();
    root->SetInt("id", id);
    root->SetString("method", method);
    root->SetDictionary("params", params);
    if (!session.empty()) root->SetString("sessionId", session);
    auto value = CefValue::Create();
    value->SetDictionary(root);
    std::string json =
        CefWriteJSON(value, JSON_WRITER_DEFAULT).ToString();
    if (in_message_) {
      // REDSR-02: لا إرسال متزامن داخل إشعار المراقبين؛
      // مهمة UI التالية بترتيب الإرسالات نفسه، والمعرّف
      // محجوز الآن فلا تختلط الردود.
      CefPostTask(TID_UI,
                  base::BindOnce(
                      [](CefRefPtr<CefBrowser> b, std::string j) {
                        if (b && b->GetHost())
                          b->GetHost()->SendDevToolsMessage(j.data(),
                                                            j.size());
                      },
                      browser, json));
    } else {
      browser->GetHost()->SendDevToolsMessage(json.data(), json.size());
    }
    return id;
  }

  ShellWindow* shell_;
  bool in_message_ = false;  // REDSR-02
  int next_id_ = 2000;
  std::map<std::string, Pending> pending_;
  std::map<std::string, std::string> owner_cache_;  // REGR-02
  std::map<int, std::string> by_message_id_;
  std::set<int> frame_tree_msg_ids_;
  std::set<std::string> main_frame_ids_;
  // TEAM14
  std::set<std::string> child_frame_ids_;
  std::vector<std::pair<std::string,
                        std::chrono::steady_clock::time_point>>
      main_request_tokens_;
  std::set<std::string> worker_sessions_;
  std::set<std::string> waiting_sessions_;
  std::set<int> worker_eval_ids_;
  // TEAM15-HOST: جلسات مكوّن عارض PDF واستطلاعها.
  std::set<std::string> pdf_sessions_;
  std::set<std::string> pdf_ready_sessions_;
  std::set<int> pdf_eval_ids_;
  std::string last_pdf_probe_;
  std::map<std::string, std::string> pending_iframe_targets_;
  std::string binding_name_;
  std::string result_name_;
  IMPLEMENT_REFCOUNTING(ObjectFetchObserver);
};
void ShellClient::EnableObjectFetch(CefRefPtr<CefBrowser> browser) {
  if (!browser || !browser->GetHost()) return;
  int id = browser->GetIdentifier();
  CefRefPtr<ObjectFetchObserver> observer;
  {
    std::lock_guard<std::mutex> lock(object_fetch_mutex_);
    if (object_fetch_.count(id)) return;
    observer = new ObjectFetchObserver(shell_);
    auto registration =
        browser->GetHost()->AddDevToolsMessageObserver(observer);
    object_fetch_[id] = {registration, observer};
  }
  observer->Enable(browser);
}
void ShellClient::DisableObjectFetch(CefRefPtr<CefBrowser> browser) {
  if (!browser) return;
  std::pair<CefRefPtr<CefRegistration>,
            CefRefPtr<CefDevToolsMessageObserver>>
      gone;
  {
    std::lock_guard<std::mutex> lock(object_fetch_mutex_);
    auto it = object_fetch_.find(browser->GetIdentifier());
    if (it == object_fetch_.end()) return;
    gone = it->second;
    object_fetch_.erase(it);
  }
  // REGRESSION (REDSR-02): هدم CefRegistration يزيل
  // المراقب من قائمة مراقبي Chromium؛ OnBeforeClose قد
  // يصل أثناء إشعار تلك القائمة (إغلاق/انفصال هدف)
  // فالإزالة المتزامنة تعيد دخولها (Check failed
  // observer_list.h:181، مقاس عند إغلاق كل متصفح).
  // الهدم مؤجل لمهمة UI التالية بعد انفضاض الإشعار؛
  // عند إيقاف العملية يموت مع العميل على أي حال.
  CefPostTask(TID_UI, base::BindOnce(
                          [](std::pair<CefRefPtr<CefRegistration>,
                                       CefRefPtr<
                                           CefDevToolsMessageObserver>>
                                 keep_alive) {},
                          gone));
}
int ShellClient::ObjectFetchPending(int browser_id) {
  CefRefPtr<CefDevToolsMessageObserver> found;
  {
    std::lock_guard<std::mutex> lock(object_fetch_mutex_);
    auto it = object_fetch_.find(browser_id);
    if (it != object_fetch_.end()) found = it->second.second;
  }
  if (!found) return 0;
  return CefRefPtr<ObjectFetchObserver>(
             static_cast<ObjectFetchObserver*>(found.get()))
      ->PendingCount();
}
void ShellClient::NoteMainFrameRequest(CefRefPtr<CefBrowser> browser,
                                       const std::string& url) {
  if (!browser) return;
  CefRefPtr<CefDevToolsMessageObserver> found;
  {
    std::lock_guard<std::mutex> lock(object_fetch_mutex_);
    auto it = object_fetch_.find(browser->GetIdentifier());
    if (it != object_fetch_.end()) found = it->second.second;
  }
  if (!found) return;
  auto observer =
      CefRefPtr<ObjectFetchObserver>(
          static_cast<ObjectFetchObserver*>(found.get()));
  CefPostTask(TID_UI,
              base::BindOnce(
                  [](CefRefPtr<ObjectFetchObserver> self,
                     CefRefPtr<CefBrowser> b, std::string u) {
                    self->NoteMainFrameRequest(b, u);
                  },
                  observer, browser, url));
}



// عميل جلب مرحلة 7 عبر شبكة Chromium (TLS/وكيل البروفايل).
// يُنشأ فقط من فعل داخلي للمستخدم وبمواصفة Rust؛ لا سجل
// للرابط الكامل ولا للترويسات ولا للجسم.
class Stage7FetchClient : public CefURLRequestClient {
 public:
  Stage7FetchClient(CefRefPtr<ShellWindow> shell, std::string ingest_kind,
                    std::string meta, int browser_id, std::string page)
      : shell_(shell),
        ingest_kind_(std::move(ingest_kind)),
        meta_(std::move(meta)),
        browser_id_(browser_id),
        page_(std::move(page)) {}
  void OnRequestComplete(CefRefPtr<CefURLRequest> request) override {
    int status = 0;
    if (auto response = request->GetResponse())
      status = response->GetStatus();
    if (request->GetRequestStatus() != UR_SUCCESS && status == 0)
      status = 0;
    shell_->fetch().FetchDone(ingest_kind_,
                      meta_ + (truncated_ ? "&truncated=1" : ""), status,
                      body_, browser_id_, page_);
  }
  void OnDownloadData(CefRefPtr<CefURLRequest>, const void* data,
                      size_t data_length) override {
    if (body_.size() + data_length > (4u << 20)) truncated_ = true;
    if (body_.size() < (4u << 20))
      body_.append(static_cast<const char*>(data),
                   std::min(data_length, (4u << 20) - body_.size()));
  }
  void OnUploadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  void OnDownloadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  bool GetAuthCredentials(bool, const CefString&, int, const CefString&,
                          const CefString&,
                          CefRefPtr<CefAuthCallback>) override {
    return false;  // لا اعتماد شبكة صامت
  }

 private:
  CefRefPtr<ShellWindow> shell_;
  std::string ingest_kind_, meta_, page_, body_;
  bool truncated_ = false;
  int browser_id_;
  IMPLEMENT_REFCOUNTING(Stage7FetchClient);
};

// جلب favicon عبر شبكة Chromium بسياق طلب النافذة نفسه
// (خاصة معزولة)، حد 256KB، بلا سجل للرابط الكامل.
class FaviconFetchClient : public CefURLRequestClient {
 public:
  FaviconFetchClient(CefRefPtr<ShellWindow> shell, int browser_id,
                     std::string page_url)
      : shell_(shell), browser_id_(browser_id),
        page_url_(std::move(page_url)) {}
  void OnRequestComplete(CefRefPtr<CefURLRequest> request) override {
    int status = 0;
    if (auto response = request->GetResponse()) status = response->GetStatus();
    shell_->fetch().FaviconFetched(browser_id_, page_url_, status, body_, truncated_);
  }
  void OnDownloadData(CefRefPtr<CefURLRequest>, const void* data,
                      size_t data_length) override {
    if (body_.size() + data_length > (256u << 10)) truncated_ = true;
    if (body_.size() < (256u << 10))
      body_.append(static_cast<const char*>(data),
                   std::min(data_length, (256u << 10) - body_.size()));
  }
  void OnUploadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  void OnDownloadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  bool GetAuthCredentials(bool, const CefString&, int, const CefString&,
                          const CefString&,
                          CefRefPtr<CefAuthCallback>) override {
    return false;
  }

 private:
  CefRefPtr<ShellWindow> shell_;
  int browser_id_;
  std::string page_url_, body_;
  bool truncated_ = false;
  IMPLEMENT_REFCOUNTING(FaviconFetchClient);
};
CefRefPtr<CefImage> MakeFaviconImage(const std::string& bytes) {
  auto image = CefImage::CreateImage();
  bool ok = false;
  if (bytes.size() > 3 && static_cast<unsigned char>(bytes[0]) == 0xff &&
      static_cast<unsigned char>(bytes[1]) == 0xd8) {
    ok = image->AddJPEG(1.0f, bytes.data(), bytes.size());
  } else {
    // مقياس يجعل العرض 16 DIP مهما كان حجم PNG الأصلي.
    float scale = 1.0f;
    if (bytes.size() >= 24 && bytes.compare(12, 4, "IHDR") == 0) {
      uint32_t w = (static_cast<unsigned char>(bytes[16]) << 24) |
                   (static_cast<unsigned char>(bytes[17]) << 16) |
                   (static_cast<unsigned char>(bytes[18]) << 8) |
                   static_cast<unsigned char>(bytes[19]);
      if (w >= 8 && w <= 512) scale = w / 16.0f;
    }
    ok = image->AddPNG(scale, bytes.data(), bytes.size());
  }
  return ok && !image->IsEmpty() ? image : nullptr;
}

// VIS2FR-01: favicon المنظّم (PNG/JPEG) كـdata URI
// لجسر كروم HTML الظاهر؛ بلا هذا كان المعيّن مكانه.
std::string FaviconDataUri(const std::string& bytes) {
  static const char* kB64 =
      "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  std::string out = (bytes.size() > 3 &&
                     static_cast<unsigned char>(bytes[0]) == 0xff &&
                     static_cast<unsigned char>(bytes[1]) == 0xd8)
                        ? "data:image/jpeg;base64,"
                        : "data:image/png;base64,";
  for (size_t i = 0; i < bytes.size(); i += 3) {
    unsigned v = static_cast<unsigned char>(bytes[i]) << 16;
    int rem = static_cast<int>(bytes.size() - i);
    if (rem > 1) v |= static_cast<unsigned char>(bytes[i + 1]) << 8;
    if (rem > 2) v |= static_cast<unsigned char>(bytes[i + 2]);
    out += kB64[(v >> 18) & 63];
    out += kB64[(v >> 12) & 63];
    out += rem > 1 ? kB64[(v >> 6) & 63] : '=';
    out += rem > 2 ? kB64[v & 63] : '=';
  }
  return out;
}
onyx::SiteShields FetchController::SiteShieldsFor(const std::string& host) {
  if (host_->private_window_) {
    auto it = private_sites_.find(host);
    if (it != private_sites_.end()) return it->second;
    // TEAM8-TF04 إغلاق حي: موقع لم يُضبط في الخاصة
    // يأخذ افتراضيات بروفايلها المؤقت (كما يقرأها
    // العارض من ملفها)، لا استثناء/افتراض العادية —
    // وإلا حكم بروفايل العادية حجبَ الخاصة بينما
    // حقنها بافتراضياتها فتناقض المساران.
    return onyx::SiteShields{};
  }
  return g_profile.ForHost(host);
}
void FetchController::ExtractActivePage(const std::string& kind,
                                    const std::string& open_page) {
  Tab* tab = host_->tabs().ActiveTab();
  auto browser = host_->tabs().ActiveBrowser();
  // S7-01: media-state قراءة حالة مشغل Playlist الداخلي
  // فقط (currentTime/paused) لإثبات تقدم التشغيل فعليًا؛
  // بقية الأنواع من صفحات ويب http كما كانت.
  bool media_state = kind == "media-state" && tab &&
                     tab->url == "onyx://playlist";
  if (!tab || !browser ||
      (tab->url.rfind("http", 0) != 0 && !media_state)) {
    Log("EXTRACT_REJECTED", kind);
    return;
  }
  int nonce = ++extract_nonce_;
  pending_extract_[browser->GetIdentifier()] = {kind + "|" + open_page, nonce};
  auto msg = CefProcessMessage::Create("onyx-extract");
  msg->GetArgumentList()->SetString(0, kind);
  msg->GetArgumentList()->SetInt(1, nonce);
  browser->GetMainFrame()->SendProcessMessage(PID_RENDERER, msg);
  Log("EXTRACT_START", kind);
}
bool FetchController::HandleExtractResult(int browser_id, const std::string& kind,
                                      int nonce,
                                      const std::string& payload) {
  auto it = pending_extract_.find(browser_id);
  if (it == pending_extract_.end() || it->second.second != nonce ||
      it->second.first.rfind(kind + "|", 0) != 0) {
    Log("EXTRACT_RESULT_IGNORED", kind);
    return true;
  }
  std::string open_page = it->second.first.substr(kind.size() + 1);
  pending_extract_.erase(it);
  if (kind == "media-state") {
    // الحمولة أعداد ورابط بلا query (ينزعها الـrenderer).
    Log("MEDIA_STATE", payload);
    return true;
  }
  if (kind == "scroll-state") {
    // TABSTATE إثبات: تمرير فعلي + مسار بلا query.
    Log("SCROLL_STATE", payload);
    return true;
  }
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  std::string meta = "url=" + UrlEncode(i >= 0 ? host_->tabs().tabs_[i].url : "") +
                     "&title=" + UrlEncode(i >= 0 ? host_->tabs().tabs_[i].title : "");
  Stage7Ingest(kind, host_->DataDir(), meta, payload);
  host_->tabs().OpenTab("onyx://" + open_page, true);
  return true;
}
void FetchController::StartStage7Fetch(const std::string& page,
                                   const std::string& query, int browser_id) {
  // C6-FIX-HOST (عقد C6-FIX-S67): لا جلب بعد فعل سر ولا
  // بـquery تحمل بارامتر سر، ولو رفض Rust التنفيذ من
  // GET؛ نقطة خنق واحدة لكل المستدعين، ولا تُسجَّل query.
  {
    auto params = onyx::QueryParams("onyx://" + page + "?" + query);
    std::string action = params.count("action") ? params["action"] : "";
    bool secret_action =
        ((page == "translate" || page == "leo") && action == "save-config") ||
        (page == "sync" && (action == "export" || action == "import"));
    bool secret_param = false;
    for (const char* name :
         {"master", "password", "passwd", "pwd", "passphrase", "key",
          "api_key", "apikey", "private_key", "seed", "sync_code_hex"})
      secret_param = secret_param || params.count(name) > 0;
    if (secret_action || secret_param) {
      Log("STAGE7_FETCH_SKIPPED_SECRET", page);
      return;
    }
  }
  std::string all = Stage7FetchSpec(page, query, host_->DataDir());
  if (all.empty()) return;
  // S7-02: مواصفات قطع متعددة (ترجمة طويلة) تُنفذ متسلسلة.
  std::vector<std::string> specs;
  size_t pos = 0;
  while (pos < all.size()) {
    size_t sep = all.find("\n===\n", pos);
    if (sep == std::string::npos) {
      specs.push_back(all.substr(pos));
      break;
    }
    specs.push_back(all.substr(pos, sep - pos + 1));
    pos = sep + 5;
  }
  for (size_t i = 0; i < specs.size(); ++i)
    fetch_queue_.push_back({specs[i], page, query, browser_id,
                            static_cast<int>(i),
                            static_cast<int>(specs.size())});
  if (specs.size() > 1)
    Log("STAGE7_FETCH_CHUNKS", page + " total=" + std::to_string(specs.size()));
  StartNextStage7Fetch();
}
void FetchController::StartNextStage7Fetch() {
  if (fetch_queue_.empty()) return;
  PendingFetch next = fetch_queue_.front();
  fetch_queue_.erase(fetch_queue_.begin());
  const std::string& spec = next.spec;
  const std::string& page = next.page;
  const std::string& query = next.query;
  int browser_id = next.browser_id;
  // تحليل مواصفة Rust: سطر طريقة/رابط، H ترويسات، B جسم.
  std::string method, url, body;
  CefRequest::HeaderMap headers;
  size_t pos = 0;
  while (pos < spec.size()) {
    size_t nl = spec.find('\n', pos);
    std::string line = spec.substr(
        pos, nl == std::string::npos ? std::string::npos : nl - pos);
    pos = nl == std::string::npos ? spec.size() : nl + 1;
    std::vector<std::string> f;
    size_t start = 0;
    while (true) {
      size_t tab = line.find('\t', start);
      if (tab == std::string::npos) {
        f.push_back(UnescField7(line.substr(start)));
        break;
      }
      f.push_back(UnescField7(line.substr(start, tab - start)));
      start = tab + 1;
    }
    if (f.size() == 2 && method.empty()) {
      method = f[0];
      url = f[1];
    } else if (f.size() == 3 && f[0] == "H") {
      headers.insert({f[1], f[2]});
    } else if (f.size() == 2 && f[0] == "B") {
      body = f[1];
    }
  }
  if (url.empty()) return;
  auto params = onyx::QueryParams("onyx://" + page + "?" + query);
  std::string ingest_kind, meta;
  if (page == "news") {
    ingest_kind = "news-feed";
    meta = "feed=" + UrlEncode(params.count("feed") ? params["feed"] : "");
  } else if (page == "translate") {
    ingest_kind = "translate-service";
    meta = "chunk=" + std::to_string(next.chunk) +
           "&total=" + std::to_string(next.total);
  } else if (page == "leo") {
    ingest_kind = "leo-service";
  } else {
    return;
  }
  auto request = CefRequest::Create();
  request->SetURL(url);
  request->SetMethod(method.empty() ? "GET" : method);
  if (!headers.empty()) request->SetHeaderMap(headers);
  if (!body.empty()) {
    auto post = CefPostData::Create();
    auto element = CefPostDataElement::Create();
    element->SetToBytes(body.size(), body.data());
    post->AddElement(element);
    request->SetPostData(post);
  }
  auto client = new Stage7FetchClient(CefRefPtr<ShellWindow>(host_),
                                      ingest_kind, meta, browser_id, page);
  auto fetch = CefURLRequest::Create(request, client, host_->RequestContext());
  if (fetch) {
    fetches_.push_back(fetch);
    Log("STAGE7_FETCH_START", page);
  } else {
    Log("STAGE7_FETCH_CREATE_FAILED", page);
  }
}
void FetchController::FetchDone(const std::string& ingest_kind,
                            const std::string& meta, int status,
                            const std::string& body, int browser_id,
                            const std::string& page) {
  std::string full_meta = meta + (meta.empty() ? "" : "&") +
                          "status=" + std::to_string(status);
  Stage7Ingest(ingest_kind, host_->DataDir(), full_meta, body);
  if (!fetch_queue_.empty()) {
    StartNextStage7Fetch();
    return;
  }
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i >= 0) {
    host_->tabs().LoadIntoTab(host_->tabs().tabs_[i], "onyx://" + page);
    host_->tabs().ActivateTab(static_cast<size_t>(i));
    host_->chrome().RefreshChrome();
  }
}
CefRefPtr<CefLabelButton> ChromeController::MakeButton(const std::string& text,
                                                  int id, int width,
                                                  cef_color_t bg,
                                                  cef_color_t fg) {
  auto btn = CefLabelButton::CreateLabelButton(host_, text);
  btn->SetID(id);
  btn->SetInsets(CefInsets(0, 0, 0, 0));  // TEAM22: بلا إطار ثيم
  btn->SetBackgroundColor(bg);
  // TEAM10: سبب بياض الأزرار كان PrimaryBackground
  // الفاتح في الثيم (THEME_PROBE)، لا InkDrop.
  btn->SetEnabledTextColors(fg);
  btn->SetMinimumSize(CefSize(width, layout::kTabHeight));
  btn->SetMaximumSize(CefSize(width, layout::kTabHeight));
  btn->SetFontList("sans-serif, 15px"); // TEAM26
  return btn;
}

// favicon حقيقي: اختيار Rust، جلب بسياق النافذة، تطبيع
// Rust (PNG/JPEG/ICO-PNG/data)، تخزين في مجلد بيانات
// النافذة فقط (خاصة لا تلمس بروفايل العادية)، وعرض في
// حبة التبويب. فشل أي خطوة يبقي بلاطة الحرف بصراحة.
void FetchController::FaviconUrlsChanged(int browser_id,
                                     const std::vector<std::string>& urls) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0 || host_->tabs().tabs_[i].url.rfind("http", 0) != 0) return;
  std::string joined;
  for (auto& u : urls) joined += u + "\n";
  char buf[8192];
  int n = onyx_favicon_choose(joined.c_str(), host_->tabs().tabs_[i].url.c_str(), buf,
                              sizeof(buf));
  if (n <= 0) return;
  std::string chosen(buf, n);
  if (chosen == host_->tabs().tabs_[i].favicon_url && host_->tabs().tabs_[i].favicon_image) return;
  host_->tabs().tabs_[i].favicon_url = chosen;
  // مخزن حديث لنفس رابط الأيقونة: لا جلب شبكي مكرر.
  if (host_->tabs().tabs_[i].favicon_image && chosen.rfind("data:", 0) != 0 &&
      !host_->DataDir().empty()) {
    char name_buf[128];
    int nn = onyx_favicon_cache_name(host_->tabs().tabs_[i].url.c_str(), name_buf,
                                     sizeof(name_buf));
    if (nn > 0) {
      std::string side_path = host_->DataDir() + "/favicons/" +
                              std::string(name_buf, nn) + ".url";
      std::ifstream side(side_path);
      std::string stored;
      std::string expected = chosen;
      if (expected.rfind("data:", 0) == 0) {
        unsigned long long h = 1469598103934665603ull;
        for (char c : expected) {
          h ^= static_cast<unsigned char>(c);
          h *= 1099511628211ull;
        }
        expected = "data-hash:" + std::to_string(h) + ":" +
                   std::to_string(expected.size());
      }
      // HARD-05: كاش أقدم من 7 أيام يُعاد جلبه لا يُستعمل أبدًا.
      struct stat side_st {};
      bool fresh =
          stat(side_path.c_str(), &side_st) == 0 &&
          onyx_favicon_cache_fresh(
              static_cast<long long>(side_st.st_mtime),
              static_cast<long long>(std::time(nullptr))) == 1;
      if (fresh && side && std::getline(side, stored) &&
          stored == expected) {
        Log("FAVICON_CACHE_USED", onyx::HostOf(host_->tabs().tabs_[i].url));
        return;
      }
    }
  }
  if (chosen.rfind("data:", 0) == 0) {
    std::vector<unsigned char> out(256 << 10);
    int m = onyx_favicon_normalize(chosen.c_str(), nullptr, 0, out.data(),
                                   static_cast<int>(out.size()));
    if (m > 0) {
      std::string bytes(reinterpret_cast<char*>(out.data()), m);
      FaviconFetched(browser_id, host_->tabs().tabs_[i].url, 200, bytes, false);
    } else {
      Log("FAVICON_REJECTED", "data-format");
      FetchFaviconFallback(static_cast<size_t>(i), host_->tabs().tabs_[i].url);
    }
    return;
  }
  auto request = CefRequest::Create();
  request->SetURL(chosen);
  request->SetMethod("GET");
  auto client = new FaviconFetchClient(CefRefPtr<ShellWindow>(host_),
                                       browser_id, host_->tabs().tabs_[i].url);
  auto fetch = CefURLRequest::Create(request, client, host_->RequestContext());
  if (fetch) {
    if (favicon_fetches_.size() > 32)
      favicon_fetches_.erase(favicon_fetches_.begin(),
                             favicon_fetches_.begin() + 16);
    favicon_fetches_.push_back(fetch);
    Log("FAVICON_FETCH", onyx::HostOf(host_->tabs().tabs_[i].url));
  }
}
void FetchController::FetchFaviconFallback(size_t index,
                                       const std::string& page_url) {
  // أيقونة معلنة غير قابلة للفك: محاولة واحدة لأصل
  // الموقع /favicon.ico قبل بلاطة الحرف.
  if (index >= host_->tabs().tabs_.size() || host_->tabs().tabs_[index].favicon_fallback_tried) return;
  size_t scheme_end = page_url.find("://");
  if (scheme_end == std::string::npos) return;
  size_t path = page_url.find('/', scheme_end + 3);
  std::string origin = path == std::string::npos
                           ? page_url
                           : page_url.substr(0, path);
  std::string fallback = origin + "/favicon.ico";
  if (host_->tabs().tabs_[index].favicon_url == fallback) return;
  host_->tabs().tabs_[index].favicon_fallback_tried = true;
  host_->tabs().tabs_[index].favicon_url = fallback;
  auto request = CefRequest::Create();
  request->SetURL(fallback);
  request->SetMethod("GET");
  auto client = new FaviconFetchClient(CefRefPtr<ShellWindow>(host_),
                                       host_->tabs().tabs_[index].browser_id, page_url);
  auto fetch = CefURLRequest::Create(request, client, host_->RequestContext());
  if (fetch) {
    favicon_fetches_.push_back(fetch);
    Log("FAVICON_FALLBACK_FETCH", onyx::HostOf(page_url));
  }
}
void FetchController::FaviconFetched(int browser_id, const std::string& page_url,
                                 int status, const std::string& bytes,
                                 bool truncated) {
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0 || truncated || status < 200 || status >= 300) {
    if (i >= 0) {
      Log("FAVICON_REJECTED", "status=" + std::to_string(status));
      FetchFaviconFallback(static_cast<size_t>(i), page_url);
    }
    return;
  }
  // الصفحة قد تكون تنقلت لأصل آخر أثناء الجلب: لا أيقونة
  // موقع على تبويب موقع آخر.
  if (onyx::HostOf(host_->tabs().tabs_[i].url) != onyx::HostOf(page_url)) return;
  std::vector<unsigned char> out(256 << 10);
  int m = onyx_favicon_normalize(
      "", reinterpret_cast<const unsigned char*>(bytes.data()),
      static_cast<int>(bytes.size()), out.data(),
      static_cast<int>(out.size()));
  if (m <= 0) {
    Log("FAVICON_REJECTED", "format");
    FetchFaviconFallback(static_cast<size_t>(i), page_url);
    return;
  }
  std::string normalized(reinterpret_cast<char*>(out.data()), m);
  auto image = MakeFaviconImage(normalized);
  if (!image) {
    Log("FAVICON_REJECTED", "decode");
    FetchFaviconFallback(static_cast<size_t>(i), page_url);
    return;
  }
  host_->tabs().tabs_[i].favicon_image = image;
  host_->tabs().tabs_[i].favicon_data = FaviconDataUri(normalized);
  host_->tabs().tabs_[i].favicon_origin = onyx::HostOf(page_url);
  // تخزين داخل مجلد بيانات النافذة (0700/0600، tmp+rename).
  char name_buf[128];
  int nn = onyx_favicon_cache_name(page_url.c_str(), name_buf, sizeof(name_buf));
  if (nn > 0 && !host_->DataDir().empty()) {
    std::string dir = host_->DataDir() + "/favicons";
    std::error_code ec;
    std::filesystem::create_directories(dir, ec);
    std::filesystem::permissions(dir, std::filesystem::perms::owner_all,
                                 std::filesystem::perm_options::replace, ec);
    std::string path = dir + "/" + std::string(name_buf, nn);
    static int tmp_counter = 0;
    std::string tmp = path + ".tmp." +
                      std::to_string(static_cast<long long>(getpid())) +
                      "." + std::to_string(++tmp_counter);
    {
      int fd = open(tmp.c_str(), O_WRONLY | O_CREAT | O_TRUNC, 0600);
      if (fd >= 0) {
        long long written = write(fd, normalized.data(), normalized.size());
        close(fd);
        if (written == static_cast<long long>(normalized.size())) {
          std::filesystem::rename(tmp, path, ec);
          if (i >= 0 && !host_->tabs().tabs_[i].favicon_url.empty()) {
            // HARD-05: جانبي 0600 وبلا data URL كامل:
            // بصمة FNV قصيرة تكفي مطابقة الكاش.
            std::string stored = host_->tabs().tabs_[i].favicon_url;
            if (stored.rfind("data:", 0) == 0) {
              unsigned long long h = 1469598103934665603ull;
              for (char c : stored) {
                h ^= static_cast<unsigned char>(c);
                h *= 1099511628211ull;
              }
              stored = "data-hash:" + std::to_string(h) + ":" +
                       std::to_string(stored.size());
            }
            WriteFile0600Atomic(path + ".url", stored + "\n");
          }
        }
      }
    }
  }
  Log("FAVICON_SET", onyx::HostOf(page_url) + " bytes=" + std::to_string(m));
  host_->chrome().RequestCoalescedUi(true, false, false);  // H4
}
