// ONYX RUST — تقسيم وحدات ترجمة stage6_host.cc الأصلي (4021 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage6_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: ShellClient: أذونات/تنزيل/طلبات/تنقل
#include "stage6_window.h"

static std::mutex g_pending_redirect_mutex;
static std::map<uint64_t, PendingRedirect> g_pending_redirects;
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

// --- تنفيذ عميل المحرك ---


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
  shell_->ShowPermissionPrompt(origin, requested_permissions, callback);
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
bool ShellClient::OnBeforeDownload(
    CefRefPtr<CefBrowser>, CefRefPtr<CefDownloadItem> item,
    const CefString& suggested_name,
    CefRefPtr<CefBeforeDownloadCallback> callback) {
  std::string dir = shell_->DataDir() + "/downloads";
  std::error_code ec;
  std::filesystem::create_directories(dir, ec);
  char name_buf[1024];
  int nn = onyx_safe_download_name(suggested_name.ToString().c_str(),
                                   item->GetURL().ToString().c_str(),
                                   dir.c_str(), name_buf, sizeof(name_buf));
  std::string name = nn > 0 ? std::string(name_buf, nn) : "download";
  std::string path = dir + "/" + name;
  uint32_t id = item->GetId();
  if (onyx_is_dangerous_file(name.c_str())) {
    // تحذير قبل الحفظ (S45-03): لا حفظ حتى تأكيد صريح
    // من صفحة التنزيلات؛ السجل الحي يظهره معلّقًا.
    g_pending_downloads[id] = {callback, path, shell_->DataDir()};
    UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(),
                         name, 0, item->GetTotalBytes(), "interrupted");
    Log("DOWNLOAD_DANGEROUS_HELD",
        "id=" + std::to_string(id));  // WSKR-05: لا اسم/مسار
    return true;
  }
  UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(), name,
                       0, item->GetTotalBytes(), "in_progress");
  Log("DOWNLOAD_START",  // WSKR-05: لا مسار تنزيل
      "id=" + std::to_string(id) + " " +
          SafeUrlForLog(item->GetURL().ToString()) +
          " bytes=" + std::to_string(item->GetTotalBytes()) +
          (shell_->IsPrivate() ? " private" : ""));
  callback->Continue(path, false);
  return true;
}
void ShellClient::OnDownloadUpdated(
    CefRefPtr<CefBrowser>, CefRefPtr<CefDownloadItem> item,
    CefRefPtr<CefDownloadItemCallback> callback) {
  uint32_t id = item->GetId();
  if (callback) g_download_callbacks[id] = callback;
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
    } else {
      state = "in_progress";
      Log("DOWNLOAD_COMPLETION_BLOCKED",
          std::to_string(id) + " gate=" + std::to_string(gate));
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
  bool final_state = state == "complete" || state == "canceled";
  if (final_state || last.second != state ||
      item->GetReceivedBytes() - last.first >= 65536) {
    UpsertDownloadRecord(shell_->DataDir(), id, item->GetURL().ToString(),
                         base, item->GetReceivedBytes(),
                         item->GetTotalBytes(), state);
    last = {item->GetReceivedBytes(), state};
  }
  Log("DOWNLOAD_PROGRESS",
      std::to_string(id) + " " + std::to_string(item->GetReceivedBytes()) +
          "/" + std::to_string(item->GetTotalBytes()) + " " + state);
  if (final_state) {
    Log("DOWNLOAD_DONE",  // WSKR-05: لا مسار كامل
        state + " id=" + std::to_string(id) + " bytes=" +
            std::to_string(item->GetReceivedBytes()));
    g_download_callbacks.erase(id);
    last_written.erase(id);
  }
}
CefRefPtr<CefCookieAccessFilter> ShellClient::GetCookieAccessFilter(
    CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
    CefRefPtr<CefRequest> request) {
  std::string url = request->GetURL().ToString();
  if (url.rfind("http", 0) != 0) return nullptr;
  std::string fp = browser && browser->GetMainFrame()
                       ? browser->GetMainFrame()->GetURL().ToString()
                       : (frame ? frame->GetURL().ToString() : url);
  if (fp.empty() || fp.rfind("data:", 0) == 0) fp = url;
  // TEAM9: كوكيز طلبات الخاصة بإعدادات بروفايلها لا العادية.
  onyx::SiteShields site = shell_->SiteShieldsFor(onyx::HostOf(fp));
  if (site.enabled &&
      onyx_strip_cookie(url.c_str(), fp.c_str(), site.cookies) == 1)
    return new ShieldsCookieFilter();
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
      if (!shell_->InternalNavigationAllowed(browser->GetIdentifier())) {
        Log("INTERNAL_POST_BLOCKED_ORIGIN", SafeUrlForLog(url));
        return RV_CANCEL;
      }
      std::string body;
      bool ok = ReadInternalPostBody(request, &body);
      CefPostTask(TID_UI, base::BindOnce(
                              [](CefRefPtr<ShellWindow> shell, int id,
                                 std::string u, std::string b,
                                 int state) {
                                shell->HandleInternalUrl(id, u, b, state);
                                WipeString(&b);
                              },
                              CefRefPtr<ShellWindow>(shell_),
                              browser->GetIdentifier(), url, body,
                              ok ? 1 : 2));
      WipeString(&body);
      return RV_CANCEL;
    }
    Log("INTERNAL_SUBRESOURCE_BLOCKED", SafeUrlForLog(url));
    return RV_CANCEL;  // S23-01: لا subresource داخلي من الويب
  }
  if (url.rfind("http", 0) != 0) return RV_CONTINUE;
  std::string fp = browser->GetMainFrame()
                       ? browser->GetMainFrame()->GetURL().ToString()
                       : frame->GetURL().ToString();
  if (fp.empty() || fp.rfind("data:", 0) == 0) fp = url;
  std::string host = onyx::HostOf(fp);
  // TEAM9: بروفايل طلبات النافذة نفسها (خاصة لا ترث
  // إعدادات العادية) كما stage7.
  onyx::SiteShields site = shell_->SiteShieldsFor(host);
  std::string type = "other";
  switch (request->GetResourceType()) {
    case RT_SCRIPT: type = "script"; break;
    case RT_IMAGE: type = "image"; break;
    case RT_STYLESHEET: type = "stylesheet"; break;
    case RT_XHR: type = "xmlhttprequest"; break;
    case RT_SUB_FRAME: type = "subdocument"; break;
    case RT_MAIN_FRAME: type = "document"; break;
    case RT_FONT_RESOURCE: type = "font"; break;
    case RT_MEDIA: type = "media"; break;
    // TEAM12: $ping/$object كانتا تسقطان other فلا
    // تطابق قواعدهما؛ worker سكربت، favicon صورة.
    case RT_PING: type = "ping"; break;
    case RT_OBJECT: type = "object"; break;
    case RT_WORKER:
    case RT_SHARED_WORKER:
    case RT_SERVICE_WORKER: type = "script"; break;
    case RT_FAVICON: type = "image"; break;
    default: break;
  }
  bool third = onyx::ThirdParty(url, fp);
  bool is_main = request->GetResourceType() == RT_MAIN_FRAME;
  // حظر سكربتات الموقع كما stage7 (كان غائبًا في stage6).
  if (site.enabled && site.scripts_blocked &&
      request->GetResourceType() == RT_SCRIPT) {
    Log("BLOCKED_SCRIPT", SafeUrlForLog(url) + " fp=" + host);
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
    auto note_blocked = [&]() {
      CefPostTask(TID_UI, base::BindOnce(
                              [](CefRefPtr<ShellWindow> shell, bool t,
                                 std::string h, std::string u) {
                                shell->NoteBlocked(t, h, u);
                              },
                              CefRefPtr<ShellWindow>(shell_), third, host,
                              url));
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
    if (!is_main && decision == 2 && request->GetIdentifier() == 0) {
      // معرّف صفر لا يصلح مفتاح تتبع بين النداءين:
      // إلغاء صريح مسجّل بدل خدمة مورد لطلب آخر.
      Log("REDIRECT_NO_REQUEST_ID", SafeUrlForLog(url));
      note_blocked();
      return RV_CANCEL;
    }
    if (!is_main && decision == 2 && out_len >= 0) {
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
    if (decision == 3 && out_len > 0) {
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
  // كوكيز طرف ثالث + GPC عبر ترويسات الطلب
  CefRequest::HeaderMap headers;
  request->GetHeaderMap(headers);
  bool modified = false;
  if (site.enabled &&
      onyx_strip_cookie(url.c_str(), fp.c_str(), site.cookies) == 1) {
    auto it = headers.find("Cookie");
    if (it != headers.end()) {
      headers.erase(it);
      modified = true;
      Log("COOKIE_STRIPPED", SafeUrlForLog(url));
    }
  }
  // C6-FIX-HOST (REVSEC-07): قرار GPC من جسر privacy
  // عبر FFI لا المفتاح الخام؛ -1 = لا سياسة مفروضة عند
  // المضيف بعد (مفتاح المستخدم يحسم، وإطفاؤه يعمل)،
  // وعند وصول مصدر سياسة يمرر 0/1 فيحسم فوقه. أي
  // Sec-GPC قائمة تُحذف قبل الإدراج فلا تخرج ترويستان
  // متناقضتان. S23-06: GPC مع Shields المفعلة فقط.
  if (site.enabled &&
      onyx_gpc_effective(shell_->RequestGpc() ? 1 : 0, -1) == 1) {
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
  return RV_CONTINUE;
}
void ShellClient::OnLoadError(CefRefPtr<CefBrowser> browser,
                              CefRefPtr<CefFrame> frame, ErrorCode,
                              const CefString&,
                              const CefString& failed_url) {
  if (!frame->IsMain()) return;
  std::string back = shell_->HttpsFallbackFor(browser->GetIdentifier(), true);
  if (!back.empty()) {
    Log("HTTPS_FALLBACK",
        SafeUrlForLog(failed_url.ToString()) + " -> " + SafeUrlForLog(back));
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
        !shell_->InternalNavigationAllowed(browser->GetIdentifier())) {
      Log("INTERNAL_BLOCKED_FROM_WEB", SafeUrlForLog(url));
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
      return shell_->HandleInternalUrl(browser->GetIdentifier(), url,
                                       "", 2);
    }
    return shell_->HandleInternalUrl(browser->GetIdentifier(), url);
  }
  if (frame->IsMain() && url.rfind("http://", 0) == 0) {
    std::string host = onyx::HostOf(url);
    onyx::SiteShields site = shell_->SiteShieldsFor(host);
    char buf[4096];
    int n = site.enabled
                ? onyx_https_upgrade(url.c_str(), site.https, buf, sizeof(buf))
                : -1;
    if (n > 0) {
      std::string upgraded(buf, n);
      Log("HTTPS_UPGRADE", SafeUrlForLog(url) + " -> " + SafeUrlForLog(upgraded));
      shell_->NoteHttpsUpgradePending(browser->GetIdentifier(), url,
                                      site.https);
      frame->LoadURL(upgraded);
      return true;
    }
  }
  return false;
}
bool ShellClient::OnBeforePopup(
    CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, int,
    const CefString& target_url, const CefString&, WindowOpenDisposition,
    bool, const CefPopupFeatures&, CefWindowInfo&, CefRefPtr<CefClient>&,
    CefBrowserSettings&, CefRefPtr<CefDictionaryValue>& extra_info, bool*) {
  // TEAM8-TF04: منبثقة خاصة ترث مجلد بروفايل نافذتها
  // (تعريف خارج الصنف: ShellWindow مكتمل هنا).
  if (shell_->IsPrivate()) extra_info = shell_->PrivateExtraInfo();
  std::string url = target_url.ToString();
  if (url.rfind("onyx://", 0) == 0) {
    Log("INTERNAL_POPUP_BLOCKED", SafeUrlForLog(url));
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
  shell_->BrowserCreated(browser->GetIdentifier());
}
void ShellClient::OnBeforeClose(CefRefPtr<CefBrowser> browser) {
  shell_->BrowserClosed(browser->GetIdentifier());
}
void ShellClient::OnLoadEnd(CefRefPtr<CefBrowser> browser,
                            CefRefPtr<CefFrame> frame, int status) {
  if (!frame->IsMain()) return;
  if (status < 400) shell_->HttpsFallbackFor(browser->GetIdentifier(), false);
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
  bool alt = (event.modifiers & EVENTFLAG_ALT_DOWN) != 0;
  if (!ctrl || alt) return false;  // Ctrl+Alt يمضي للصفحة/النظام
  // إصلاح R-02: اختصاراتنا فقط تُبتلع؛ Ctrl+C/V/A/Z وغيرها
  // تمضي للصفحة (نسخ/لصق/تحديد/تراجع استعمال يومي).
  int vk = event.windows_key_code;
  bool ours = vk == 'T' || vk == 'W' || vk == 'L' || vk == 'R' ||
              vk == 'F' || vk == 'D' || vk == 'P' || vk == 9 || vk == '0' || vk == 187 ||
              vk == 107 || vk == 189 || vk == 109;
  // Shift لاختصاراتنا يمضي للصفحة إلا Tab (سابق) وR (قسرية).
  if (shift && vk != 9 && vk != 'R') ours = false;
  if (!ours) return false;
  CefPostTask(TID_UI, base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, int v, bool c,
                             bool s) { shell->HandleShortcutKey(v, c, s); },
                          CefRefPtr<ShellWindow>(shell_), vk, ctrl, shift));
  if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
  return true;
}
