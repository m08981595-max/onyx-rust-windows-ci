// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: محفظة EIP-1193: طلبات/RPC/توقيع

#include "stage7_window.h"



// TEAM12: عميل RPC محفظة عبر شبكة Chromium (TLS
// البروفايل) بمواصفة Rust؛ لا سجل لنقطة ولا جسم
// ولا رد، ومهلة 30ث إلغاء، وسقف رد 1MiB معلّم.
class WalletRpcClient : public CefURLRequestClient {
 public:
  WalletRpcClient(CefRefPtr<ShellWindow> shell, long long rpc_id)
      : shell_(shell), rpc_id_(rpc_id) {}
  void Attach(CefRefPtr<CefURLRequest> request) {
    request_ = request;
    CefPostDelayedTask(
        TID_UI,
        base::BindOnce(
            [](CefRefPtr<WalletRpcClient> self) {
              if (!self->done_ && self->request_) self->request_->Cancel();
            },
            CefRefPtr<WalletRpcClient>(this)),
        30000);
  }
  void OnRequestComplete(CefRefPtr<CefURLRequest> request) override {
    done_ = true;
    int status = 0;
    if (auto response = request->GetResponse()) status = response->GetStatus();
    shell_->wallet().WalletRpcDone(rpc_id_, status, body_, truncated_);
    // TEAM13: إخراج الطلب من fetches_ وكسر دورة
    // request<->client؛ كان كل RPC يسرّب عميله وجسمه
    // حتى إغلاق النافذة.
    shell_->wallet().ForgetWalletFetch(request);
    request_ = nullptr;
    body_.clear();
    body_.shrink_to_fit();
  }
  void OnDownloadData(CefRefPtr<CefURLRequest>, const void* data,
                      size_t data_length) override {
    if (body_.size() + data_length > (1u << 20)) truncated_ = true;
    if (body_.size() < (1u << 20))
      body_.append(static_cast<const char*>(data),
                   std::min(data_length, (1u << 20) - body_.size()));
  }
  void OnUploadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  void OnDownloadProgress(CefRefPtr<CefURLRequest>, int64_t, int64_t) override {}
  bool GetAuthCredentials(bool, const CefString&, int, const CefString&,
                          const CefString&,
                          CefRefPtr<CefAuthCallback>) override {
    return false;  // لا اعتماد شبكة صامت لنقطة RPC
  }

 private:
  CefRefPtr<ShellWindow> shell_;
  long long rpc_id_;
  CefRefPtr<CefURLRequest> request_;
  std::string body_;
  bool truncated_ = false;
  bool done_ = false;
  IMPLEMENT_REFCOUNTING(WalletRpcClient);
};

// TEAM12: تنفيذ رد محفظة في إطار الطلب نفسه وحده؛
// تغيّر أصل الإطار أو غيابه إسقاط مسجل، لا تنفيذ
// في إطار آخر ولا رئيسي بديل.
void WalletController::ExecuteWalletJs(int browser_id,
                                  const std::string& frame_id,
                                  const std::string& origin,
                                  const std::string& js) {
  if (js.empty()) return;
  int i = host_->tabs().TabIndexForBrowser(browser_id);
  if (i < 0 || !host_->tabs().tabs_[i].view || !host_->tabs().tabs_[i].view->GetBrowser()) return;
  auto browser = host_->tabs().tabs_[i].view->GetBrowser();
  auto frame = frame_id.empty() ? browser->GetMainFrame()
                                : browser->GetFrameByIdentifier(frame_id);
  if (!frame || OriginOf(frame->GetURL().ToString()) != origin) {
    Log("WALLET_RESPONSE_DROPPED_ORIGIN_CHANGED", origin);
    return;
  }
  frame->ExecuteJavaScript(js, frame->GetURL(), 0);
}

// TEAM12: تصريف نتيجة سطح التوقيع/RPC: نافذة
// موافقة بملخص، أو POST RPC بشبكة Chromium، أو رد
// في إطار الطلب. نقطة RPC والملخص لا يُسجَّلان.
void WalletController::HandleWalletSignOutcome(
    std::map<std::string, std::string>& kv, const std::string& payload) {
  int browser_id = std::atoi(kv["browser_id"].c_str());
  std::string frame_id = WalletPctDecode(kv["frame_id"]);
  std::string origin = kv["origin"];
  if (kv["action"] == "prompt" && kv["prompt_kind"] == "connect") {
    // موافقة أصل TEAM11 عبر قناة native (إطار فرعي
    // نفس الأصل أيضًا): نافذة الاتصال نفسها، والرد
    // في إطار الطلب عند الحسم.
    long long pending_id = std::atoll(kv["pending_id"].c_str());
    auto* popup = new WalletPopup(
        origin, [self = CefRefPtr<ShellWindow>(host_), pending_id,
                 browser_id, origin, frame_id](std::string decision,
                                                std::string password) {
          CefPostTask(TID_UI,
                      base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, long long pid,
                             int bid, std::string o, std::string d,
                             std::string pw, std::string fid) {
                            shell->wallet().ResolveWalletPrompt(pid, bid, o, d, pw,
                                                       fid);
                            std::fill(pw.begin(), pw.end(), '\0');
                          },
                          self, pending_id, browser_id, origin, decision,
                          password, frame_id));
          std::fill(password.begin(), password.end(), '\0');
        });
    CefWindow::CreateTopLevelWindow(popup);
    return;
  }
  if (kv["action"] == "prompt") {
    long long pending_id = std::atoll(kv["pending_id"].c_str());
    std::string summary = WalletPctDecode(kv["prompt_summary"]);
    auto* popup = new WalletPopup(
        origin,
        [self = CefRefPtr<ShellWindow>(host_), pending_id](
            std::string decision, std::string password) {
          CefPostTask(TID_UI,
                      base::BindOnce(
                          [](CefRefPtr<ShellWindow> shell, long long pid,
                             std::string d, std::string pw) {
                            shell->wallet().ResolveWalletSignPrompt(pid, d, pw);
                            std::fill(pw.begin(), pw.end(), '\0');
                          },
                          self, pending_id, decision, password));
          std::fill(password.begin(), password.end(), '\0');
        },
        summary, true);
    CefWindow::CreateTopLevelWindow(popup);
    return;
  }
  if (kv["action"] == "rpc") {
    long long rpc_id = std::atoll(kv["rpc_id"].c_str());
    std::string endpoint = WalletPctDecode(kv["rpc_endpoint"]);
    auto request = CefRequest::Create();
    request->SetURL(endpoint);
    request->SetMethod("POST");
    CefRequest::HeaderMap headers;
    headers.insert({"Content-Type", "application/json"});
    request->SetHeaderMap(headers);
    request->SetFlags(UR_FLAG_DISABLE_CACHE | UR_FLAG_STOP_ON_REDIRECT |
                      UR_FLAG_NO_RETRY_ON_5XX);
    auto post = CefPostData::Create();
    auto element = CefPostDataElement::Create();
    element->SetToBytes(payload.size(), payload.data());
    post->AddElement(element);
    request->SetPostData(post);
    auto client =
        new WalletRpcClient(CefRefPtr<ShellWindow>(host_), rpc_id);
    auto fetch = CefURLRequest::Create(request, client, host_->RequestContext());
    if (!fetch) {
      Log("WALLET_RPC_CREATE_FAILED", kv["method"]);
      WalletRpcDone(rpc_id, 0, "", false);
      return;
    }
    client->Attach(fetch);
    host_->fetch().fetches_.push_back(fetch);
    Log("WALLET_RPC_START", kv["method"] + " origin=" + origin);
    return;
  }
  ExecuteWalletJs(browser_id, frame_id, origin, payload);
}

// TEAM12: طلب مزوّد بقناة native منسوبة للإطار
// الطالب (رابطه ومعرّفه من المتصفح لا نص صفحة)؛
// params للمضيف وحده ولا تدخل سجلًا.
void WalletController::OnWalletNativeRequest(int browser_id,
                                        const std::string& url,
                                        const std::string& frame_id,
                                        long long page_request_id,
                                        const std::string& method,
                                        const std::string& params_json) {
  if (host_->closing_) return;  // H1
  bool tab_active = host_->tabs().ActiveTab() && host_->tabs().ActiveTab()->browser_id == browser_id;
  static thread_local std::vector<char> meta_buf(32768);
  long long js_len = 0;
  int status = 0;
  char* raw = onyx_wallet_request2(
      host_->DataDir().c_str(), url.c_str(), browser_id, frame_id.c_str(),
      page_request_id, method.c_str(), params_json.c_str(),
      host_->private_window_ ? 1 : 0, tab_active ? 1 : 0, &js_len, meta_buf.data(),
      static_cast<int>(meta_buf.size()), &status);
  auto kv = ParseTsvMeta(meta_buf.data());
  std::string payload =
      raw && js_len > 0 ? std::string(raw, static_cast<size_t>(js_len)) : "";
  onyx_link_free(raw, js_len > 0 ? js_len : 0);
  Log("WALLET_NATIVE_REQUEST",
      kv["origin"] + " method=" + method + " action=" + kv["action"] +
          " reason=" + kv["reason"]);
  HandleWalletSignOutcome(kv, payload);
}

// TEAM12: حسم موافقة توقيع؛ كلمة المرور تمر لRust
// مرة واحدة وتُصفَّر هنا ولا تُسجَّل.
void WalletController::ResolveWalletSignPrompt(long long pending_id,
                                          const std::string& decision,
                                          const std::string& password) {
  if (host_->closing_) return;  // H1
  static thread_local std::vector<char> meta_buf(32768);
  long long js_len = 0;
  int status = 0;
  char* raw = onyx_wallet_sign_resolve(
      host_->DataDir().c_str(), pending_id, decision.c_str(), password.c_str(),
      &js_len, meta_buf.data(), static_cast<int>(meta_buf.size()), &status);
  auto kv = ParseTsvMeta(meta_buf.data());
  std::string payload =
      raw && js_len > 0 ? std::string(raw, static_cast<size_t>(js_len)) : "";
  onyx_link_free(raw, js_len > 0 ? js_len : 0);
  Log("WALLET_SIGN_RESOLVE",
      kv["origin"] + " decision=" + decision + " reason=" + kv["reason"]);
  HandleWalletSignOutcome(kv, payload);
}

// TEAM12: نتيجة RPC من شبكة Chromium؛ التحقق
// والخطوة التالية في Rust، والجسم لا يُسجَّل.
void WalletController::ForgetWalletFetch(CefRefPtr<CefURLRequest> request) {
  host_->fetch().fetches_.erase(
      std::remove(host_->fetch().fetches_.begin(), host_->fetch().fetches_.end(), request),
      host_->fetch().fetches_.end());
}
void WalletController::WalletRpcDone(long long rpc_id, int http_status,
                                const std::string& body, bool truncated) {
  if (host_->closing_) return;  // H1
  static thread_local std::vector<char> meta_buf(32768);
  long long js_len = 0;
  int status = 0;
  char* raw = onyx_wallet_rpc_result(
      host_->DataDir().c_str(), rpc_id, http_status, body.c_str(),
      truncated ? 1 : 0, &js_len, meta_buf.data(),
      static_cast<int>(meta_buf.size()), &status);
  auto kv = ParseTsvMeta(meta_buf.data());
  std::string payload =
      raw && js_len > 0 ? std::string(raw, static_cast<size_t>(js_len)) : "";
  onyx_link_free(raw, js_len > 0 ? js_len : 0);
  Log("WALLET_RPC_DONE",
      kv["method"] + " action=" + kv["action"] + " reason=" + kv["reason"]);
  HandleWalletSignOutcome(kv, payload);
}

// TEAM11: حسم موافقة أصل؛ كلمة المرور تمر لRust
// مرة واحدة وتُصفَّر هنا، والرد لا يُنفَّذ إلا في
// متصفح الطلب نفسه وبأصله نفسه.
void WalletController::ResolveWalletPrompt(long long pending_id, int browser_id,
                                      const std::string& origin,
                                      const std::string& decision,
                                      const std::string& password,
                                      const std::string& frame_id) {
  if (host_->closing_) return;  // H1
  char meta_buf[1024];
  long long js_len = 0;
  int status = 0;
  char* raw = onyx_wallet_resolve(host_->DataDir().c_str(), pending_id,
                                  decision.c_str(), password.c_str(),
                                  &js_len, meta_buf, sizeof(meta_buf),
                                  &status);
  auto kv = ParseTsvMeta(meta_buf);
  std::string js = raw && js_len > 0
                       ? std::string(raw, static_cast<size_t>(js_len))
                       : "";
  onyx_link_free(raw, js_len > 0 ? js_len : 0);
  Log("WALLET_RESOLVE", origin + " decision=" + decision +
                            " reason=" + kv["reason"]);
  // TEAM12: رد موافقة الأصل في إطار الطلب نفسه
  // (فرعي نفس الأصل عبر native، رئيسي عبر console).
  ExecuteWalletJs(browser_id, frame_id, origin, js);
}
