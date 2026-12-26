// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: ShellClient + مرشحات الاستجابة
#pragma once

#include "stage7_host.h"


// مرشح كوكيز CEF الحقيقي: تجريد ترويسة Cookie وحده لا يمنع
// مخزن الكوكيز من إرسالها (أثبته خادم الاختبار)، فالمنع هنا.
// موجة 15ب: الحفظ لم يعد رفضًا أعمى؛ كل كوكي تُحسم
// بفلتر Set-Cookie في Rust مطبّقًا على ترويسات ردّ
// CEF الفعلية (cef_cookie_t بلا حقل Partitioned،
// فمعلومة CHIPS في الترويسة وحدها): كوكي طرف ثالث
// تُسقَط وتُسجَّل في اللوحة باسمها، وCHIPS
// Partitioned+Secure تمرّ. الإرسال يبقى ممنوعًا
// متى وُجد المرشح (قرار التجريد نفسه من Rust)؛
// عدّ التجريد في اللوحة من مسار ترويسة الطلب في
// OnBeforeResourceLoad مرة لكل طلب لا لكل كوكي.
class ShieldsCookieFilter : public CefCookieAccessFilter {
 public:
  ShieldsCookieFilter(int cookie_mode, std::string first_party_url,
                      std::string site_host, bool favicon,
                      std::function<void(const std::string&)> on_save_drop)
      : cookie_mode_(cookie_mode),
        first_party_url_(std::move(first_party_url)),
        site_host_(std::move(site_host)),
        favicon_(favicon),
        on_save_drop_(std::move(on_save_drop)) {}
  bool CanSendCookie(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                     CefRefPtr<CefRequest> request,
                     const CefCookie& cookie) override {
    // موجة 15ب: كوكي CHIPS المقسّمة التي سمح فلتر
    // الحفظ بها تُرسَل في قسمها (مفتاح موقع+نطاق+
    // اسم سجّله الحفظ)؛ cef_cookie_t بلا حقل
    // Partitioned فالسجل هو مصدر المعلومة الوحيد
    // عند الإرسال. غيرها ممنوع كما كان.
    if (!favicon_ &&
        RegistryContains(RegistryKey(
            site_host_, CookieDomain(cookie, request),
            CefString(&cookie.name).ToString()))) {
      Log("COOKIE_SENT_PARTITIONED",
          SafeUrlForLog(request->GetURL().ToString()) + " name=" +
              CefString(&cookie.name).ToString());
      return true;
    }
    Log("COOKIE_BLOCKED_SEND", SafeUrlForLog(request->GetURL().ToString()));
    return false;
  }
  // موجة 16: تجريد ترويسة Cookie في
  // OnBeforeResourceLoad كان يمسح الترويسة كلها
  // بعد سماح CanSendCookie بكوكي CHIPS، فلا تصل
  // الخادم رغم سجل COOKIE_SENT_PARTITIONED (مقاس
  // حيًا). هنا يبقى فقط المسجّل مقسّمًا لهذا
  // الموقع/النطاق ويُسقَط الباقي.
  static std::string PartitionedOnlyCookieHeader(
      const std::string& site, const std::string& domain,
      const std::string& header) {
    std::string kept;
    for (size_t pos = 0; pos <= header.size();) {
      size_t semi = header.find(';', pos);
      std::string part = header.substr(
          pos, semi == std::string::npos ? std::string::npos
                                         : semi - pos);
      size_t b = part.find_first_not_of(" \t");
      size_t e = part.find_last_not_of(" \t");
      part = b == std::string::npos ? std::string()
                                    : part.substr(b, e - b + 1);
      size_t eq = part.find('=');
      if (eq != std::string::npos &&
          RegistryContains(RegistryKey(site, domain, part.substr(0, eq)))) {
        if (!kept.empty()) kept += "; ";
        kept += part;
      }
      if (semi == std::string::npos) break;
      pos = semi + 1;
    }
    return kept;
  }
  bool CanSaveCookie(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                     CefRefPtr<CefRequest> request,
                     CefRefPtr<CefResponse> response,
                     const CefCookie& cookie) override {
    std::string url = request->GetURL().ToString();
    std::string name = CefString(&cookie.name).ToString();
    if (favicon_) {
      Log("COOKIE_BLOCKED_SAVE", SafeUrlForLog(url) + " name=" + name +
                                     " favicon=1");
      return false;
    }
    // كل ترويسات Set-Cookie من الرد الفعلي.
    std::vector<std::string> headers;
    if (response) {
      CefResponse::HeaderMap map;
      response->GetHeaderMap(map);
      for (const auto& kv : map) {
        std::string key = kv.first.ToString();
        for (char& c : key)
          if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
        if (key == "set-cookie") headers.push_back(kv.second.ToString());
      }
    }
    // سطر هذه الكوكي بعينها (اسم+قيمة في الجزء الأول)؛
    // غيابه (كوكي JS بلا ترويسة رد) يُركَّب من حقول
    // CefCookie — Partitioned غير ممثلة فيها فلا
    // استثناء CHIPS لذلك المسار (حدّ معلن).
    std::string value = CefString(&cookie.value).ToString();
    std::string own_line;
    for (const std::string& line : headers) {
      std::string first = line.substr(0, line.find(';'));
      size_t eq = first.find('=');
      if (eq == std::string::npos) continue;
      std::string n = first.substr(0, eq);
      std::string v = first.substr(eq + 1);
      auto trim = [](std::string t) {
        size_t b = t.find_first_not_of(" \t");
        size_t e = t.find_last_not_of(" \t");
        return b == std::string::npos ? std::string()
                                      : t.substr(b, e - b + 1);
      };
      if (trim(n) == name && trim(v) == value) {
        own_line = line;
        break;
      }
      if (own_line.empty() && trim(n) == name) own_line = line;
    }
    if (own_line.empty()) {
      own_line = name + "=" + value;
      if (cookie.secure) own_line += "; Secure";
      if (cookie.same_site == CEF_COOKIE_SAME_SITE_NO_RESTRICTION)
        own_line += "; SameSite=None";
      headers = {own_line};
    }
    std::string joined;
    for (const std::string& line : headers) {
      if (!joined.empty()) joined += "\n";
      joined += line;
    }
    std::vector<char> kept(joined.size() + 64);
    std::vector<char> dropped(joined.size() + 64);
    int code = onyx_filter_set_cookie_headers(
        url.c_str(), first_party_url_.c_str(), cookie_mode_,
        joined.c_str(), kept.data(), static_cast<int>(kept.size()),
        dropped.data(), static_cast<int>(dropped.size()));
    if (code < 0) {
      // فشل الفلتر لا يمرّر كوكي بلا حسم: رفض مغلق
      // مسجّل ويُعدّ في اللوحة كإسقاط.
      Log("COOKIE_FILTER_FAILED",
          SafeUrlForLog(url) + " name=" + name +
              " code=" + std::to_string(code));
      if (on_save_drop_) on_save_drop_(name);
      return false;
    }
    std::string kept_text(kept.data());
    bool allowed = false;
    for (size_t pos = 0; pos <= kept_text.size();) {
      size_t nl = kept_text.find('\n', pos);
      std::string line = kept_text.substr(
          pos, nl == std::string::npos ? std::string::npos : nl - pos);
      if (line == own_line) {
        allowed = true;
        break;
      }
      if (nl == std::string::npos) break;
      pos = nl + 1;
    }
    if (allowed) {
      std::string lower = own_line;
      for (char& c : lower)
        if (c >= 'A' && c <= 'Z') c = static_cast<char>(c + 32);
      if (lower.find("partitioned") != std::string::npos) {
        Log("COOKIE_KEPT_PARTITIONED",
            SafeUrlForLog(url) + " name=" + name);
        RegistryInsert(
            RegistryKey(site_host_, CookieDomain(cookie, request), name));
      }
      return true;
    }
    Log("COOKIE_BLOCKED_SAVE",
        SafeUrlForLog(url) + " name=" + name + " site=" + site_host_);
    if (on_save_drop_) on_save_drop_(name);
    return false;
  }
 private:
  // سجل كوكيز CHIPS المسموحة حفظًا في هذه العملية
  // (أسماء ونطاقات فقط، بلا قيم) لسماح إرسالها في
  // قسمها؛ مفتاحه موقع الطرف الأول فلا يتسرب سماح
  // قسم لقسم آخر بنفس الاسم.
  // موجة 16: الحفظ/الإرسال على خيوط شبكة CEF؛
  // السجل محروس بقفل فلا سباق على std::set.
  static std::set<std::string>& PartitionedRegistry() {
    static std::set<std::string> registry;
    return registry;
  }
  static std::mutex& RegistryMutex() {
    static std::mutex mutex;
    return mutex;
  }
  static bool RegistryContains(const std::string& key) {
    std::lock_guard<std::mutex> lock(RegistryMutex());
    return PartitionedRegistry().count(key) != 0;
  }
  static void RegistryInsert(const std::string& key) {
    std::lock_guard<std::mutex> lock(RegistryMutex());
    PartitionedRegistry().insert(key);
  }
  static std::string RegistryKey(const std::string& site,
                                 const std::string& domain,
                                 const std::string& name) {
    return site + "\n" + domain + "\n" + name;
  }
  static std::string CookieDomain(const CefCookie& cookie,
                                  CefRefPtr<CefRequest> request) {
    std::string domain = CefString(&cookie.domain).ToString();
    if (!domain.empty() && domain[0] == '.') domain.erase(0, 1);
    if (domain.empty())
      domain = onyx::HostOf(request->GetURL().ToString());
    return domain;
  }
  int cookie_mode_;
  std::string first_party_url_;
  std::string site_host_;
  bool favicon_;
  std::function<void(const std::string&)> on_save_drop_;
  IMPLEMENT_REFCOUNTING(ShieldsCookieFilter);
};

// حجب سكربتات Shields للإطار الرئيسي: حقن meta CSP في
// أول جسم HTML قبل أي سكربت (ترويسة الاستجابة لا تُعدَّل
// في CEF، وإعداد المحتوى وحده لم يمنع inline تشغيلًا).
class CspMetaFilter : public CefResponseFilter {
 public:
  bool InitFilter() override { return true; }
  FilterStatus Filter(void* data_in, size_t data_in_size,
                      size_t& data_in_read, void* data_out,
                      size_t data_out_size,
                      size_t& data_out_written) override {
    if (!injected_) {
      pending_ = "<meta http-equiv=\"Content-Security-Policy\" "
                 "content=\"script-src 'none'\">";
      injected_ = true;
    }
    data_in_read = 0;
    data_out_written = 0;
    if (!pending_.empty()) {
      size_t n = std::min(pending_.size(), data_out_size);
      std::memcpy(data_out, pending_.data(), n);
      pending_.erase(0, n);
      data_out_written = n;
      return RESPONSE_FILTER_NEED_MORE_DATA;
    }
    if (data_in && data_in_size > 0) {
      size_t n = std::min(data_in_size, data_out_size);
      std::memcpy(data_out, data_in, n);
      data_in_read = n;
      data_out_written = n;
      return n < data_in_size ? RESPONSE_FILTER_NEED_MORE_DATA
                              : RESPONSE_FILTER_DONE;
    }
    return RESPONSE_FILTER_DONE;
  }

 private:
  bool injected_ = false;
  std::string pending_;
  IMPLEMENT_REFCOUNTING(CspMetaFilter);
};

// TEAM14-INTEGRATION: استجابة PDF بقرار Rust 2
// (مخطط محظور) أو -1 (مدخل فاسد) لا تصل العارض
// ولا التنزيل: مرشح استجابة يخطئ فورًا فيُلغى
// التحميل فشلًا مغلقًا عند حد المحتوى نفسه.
class PdfBlockFilter : public CefResponseFilter {
 public:
  bool InitFilter() override { return true; }
  FilterStatus Filter(void*, size_t, size_t& data_in_read, void*,
                      size_t, size_t& data_out_written) override {
    data_in_read = 0;
    data_out_written = 0;
    return RESPONSE_FILTER_ERROR;
  }

 private:
  IMPLEMENT_REFCOUNTING(PdfBlockFilter);
};

// TEAM15-HOST/TEAM16: حارس عامل مشترك
// (websocket وfetch/XHR). لا يصل
// العامل المشترك autoAttach جلسة الصفحة (مقاس
// TEAM14: getTargets يراه attached=false ومصافحته
// تصل الخادم)، ولا سياق إطار له لحارس العارض،
// ومصافحة ws لا تصل OnBeforeResourceLoad (مقاس
// TEAM13). الآلية الحقيقية الباقية: سكربت العامل
// نفسه يمر بمرشح استجابة المضيف (RT_SHARED_WORKER)
// فيُسبق بحارس يلفّ WebSocket قبل أي كود عامل،
// بلا تغيير رابط العامل أو اسمه أو مشاركته (لا
// blob wrapper يكسر الهوية/المشاركة). قرار الحجب
// من Rust نفسه عبر BroadcastChannel نفس الأصل
// لحارس عارض الصفحة المنشئة برمز لا يعرفه كود
// الموقع (انظر EnsureWsDecideToken؛ طلبات العامل
// كلها تتجاوز معالجي موارد CEF مقاسًا فلا قناة
// شبكية للمضيف). لا مستمع/مهلة فشل مغلق معلن:
// المحجوب والشرعي معًا لا يفتحان بلا قرار.
// حدود: سكربت وحدة (module) وارداته تُقيَّم قبل
// جسمه فحارسه بعدها؛ عامل متداخل داخل مشترك بلا
// حارس منفصل؛ اللفّ قابل للكشف من كود العامل
// كحارسي الصفحة/المخصص؛ أرقام أسطر السكربت تنزاح
// بسطر الحارس. التوجيهات ('use strict') تُحفظ:
// يُمسح prologue التوجيهات في أول الجسم ويُدخل
// الحارس بعده لا قبله، بسقف مسح معلن.
class SharedWorkerGuardFilter : public CefResponseFilter {
 public:
  explicit SharedWorkerGuardFilter(std::string prelude)
      : prelude_(std::move(prelude)) {}
  bool InitFilter() override { return true; }
  FilterStatus Filter(void* data_in, size_t data_in_size,
                      size_t& data_in_read, void* data_out,
                      size_t data_out_size,
                      size_t& data_out_written) override {
    data_in_read = 0;
    data_out_written = 0;
    if (!decided_) {
      // اجمع أول الجسم حتى يحسم مسح التوجيهات موضع
      // الإدخال أو ينتهي الجسم/يبلغ السقف.
      if (data_in && data_in_size > 0) {
        size_t take = std::min(data_in_size, kScanCap - head_.size());
        head_.append(static_cast<const char*>(data_in), take);
        data_in_read = take;
      }
      bool eof = !data_in || data_in_size == 0;
      size_t insert_at = 0;
      if (!eof && head_.size() < kScanCap &&
          !ScanPrologue(head_, &insert_at, true))
        return RESPONSE_FILTER_NEED_MORE_DATA;
      ScanPrologue(head_, &insert_at, false);
      // ترميز UTF-16/32 بعلامة BOM: سبق ASCII يفسد
      // الجسم، فلا حارس وسجل عيب صريح بدل كسر عامل.
      if (head_.size() >= 2 &&
          ((static_cast<unsigned char>(head_[0]) == 0xFF &&
            static_cast<unsigned char>(head_[1]) == 0xFE) ||
           (static_cast<unsigned char>(head_[0]) == 0xFE &&
            static_cast<unsigned char>(head_[1]) == 0xFF))) {
        Log("SHARED_WORKER_GUARD_SKIPPED",
            "defect-shared-worker-utf16-script-unguarded");
        pending_ = head_;
      } else {
        pending_ = head_.substr(0, insert_at) + prelude_ +
                   head_.substr(insert_at);
        Log("SHARED_WORKER_GUARD_INSTALLED",
            "prologue_bytes=" + std::to_string(insert_at));
      }
      head_.clear();
      decided_ = true;
      if (eof && pending_.empty()) return RESPONSE_FILTER_DONE;
    }
    if (!pending_.empty()) {
      size_t n = std::min(pending_.size(), data_out_size);
      std::memcpy(data_out, pending_.data(), n);
      pending_.erase(0, n);
      data_out_written = n;
      return RESPONSE_FILTER_NEED_MORE_DATA;
    }
    if (data_in && data_in_size > 0) {
      size_t n = std::min(data_in_size, data_out_size);
      std::memcpy(data_out, data_in, n);
      data_in_read = n;
      data_out_written = n;
      return n < data_in_size ? RESPONSE_FILTER_NEED_MORE_DATA
                              : RESPONSE_FILTER_DONE;
    }
    return RESPONSE_FILTER_DONE;
  }

 private:
  static constexpr size_t kScanCap = 256 * 1024;
  // موضع إدخال الحارس بعد directive prologue
  // (BOM/فراغ/تعليقات ثم سلاسل حرفية بفواصلها).
  // need_more=true تعني أن الجسم الجزئي قد يمتد
  // بتوجيه آخر فلا تحسم بعد؛ false حسم نهائي.
  static bool ScanPrologue(const std::string& s, size_t* insert_at,
                           bool partial) {
    size_t i = 0;
    auto skip_ws_comments = [&]() -> bool {
      while (i < s.size()) {
        unsigned char c = static_cast<unsigned char>(s[i]);
        if (c == ' ' || c == '\t' || c == '\n' || c == '\r' ||
            c == '\v' || c == '\f' ||
            (c == 0xEF && i + 2 < s.size() &&
             static_cast<unsigned char>(s[i + 1]) == 0xBB &&
             static_cast<unsigned char>(s[i + 2]) == 0xBF)) {
          i += (c == 0xEF ? 3 : 1);
          continue;
        }
        if (c == '/' && i + 1 < s.size() && s[i + 1] == '/') {
          size_t nl = s.find('\n', i);
          if (nl == std::string::npos) { i = s.size(); return false; }
          i = nl + 1;
          continue;
        }
        if (c == '/' && i + 1 < s.size() && s[i + 1] == '*') {
          size_t end = s.find("*/", i + 2);
          if (end == std::string::npos) { i = s.size(); return false; }
          i = end + 2;
          continue;
        }
        break;
      }
      return i < s.size();
    };
    size_t after_last_directive = 0;
    while (true) {
      if (!skip_ws_comments()) {
        *insert_at = after_last_directive;
        return !partial;
      }
      char quote = s[i];
      if (quote != '\'' && quote != '"') {
        *insert_at = after_last_directive;
        return true;
      }
      size_t j = i + 1;
      bool closed = false;
      while (j < s.size()) {
        if (s[j] == '\\') { j += 2; continue; }
        if (s[j] == quote) { closed = true; ++j; break; }
        if (s[j] == '\n' || s[j] == '\r') break;
        ++j;
      }
      if (!closed) {
        // سلسلة غير مغلقة في الجزئي: قد تكون توجيهًا
        // لم يكتمل وصوله، فلا تحسم؛ في النهائي ليست
        // توجيهًا صالحًا فالحارس قبلها.
        *insert_at = after_last_directive;
        return !partial;
      }
      // بعد السلسلة: فاصلة منقوطة أو سطر جديد (ASI)
      // أو نهاية؛ غير ذلك تعبير لا توجيه.
      size_t k = j;
      while (k < s.size() && (s[k] == ' ' || s[k] == '\t')) ++k;
      if (k < s.size() && s[k] == ';') {
        after_last_directive = k + 1;
        i = k + 1;
        continue;
      }
      if (k >= s.size() || s[k] == '\n' || s[k] == '\r' ||
          (s[k] == '/' && k + 1 < s.size() &&
           (s[k + 1] == '/' || s[k + 1] == '*'))) {
        after_last_directive = j;
        i = j;
        if (k >= s.size() && partial) {
          *insert_at = after_last_directive;
          return false;
        }
        continue;
      }
      *insert_at = after_last_directive;
      return true;
    }
  }
  std::string prelude_;
  std::string head_;
  std::string pending_;
  bool decided_ = false;
  IMPLEMENT_REFCOUNTING(SharedWorkerGuardFilter);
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
                    public CefContextMenuHandler,
                    public CefDownloadHandler,
                    public CefFindHandler,
                    public CefPrintHandler {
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
  CefRefPtr<CefContextMenuHandler> GetContextMenuHandler() override {
    return this;
  }
  // TEAM14-INTEGRATION: عدّاد بحث الشريط وحوار طباعة
  // النظام بمعالجين حقيقيين (كانا غائبين: بحث بلا
  // عدّاد وطباعة نظام بلا إلغاء مسجل).
  CefRefPtr<CefFindHandler> GetFindHandler() override { return this; }
  CefRefPtr<CefPrintHandler> GetPrintHandler() override {
#ifdef _WIN32
    // CefPrintHandler عقد Linux فقط؛ إرجاعه على Windows
    // كان يحوّل الطباعة لمسار GTK/CUPS الغائب. nullptr
    // يترك حوار/مهمة طباعة Windows الأصلية في CEF تعمل.
    return nullptr;
#else
    return this;
#endif
  }
  void OnFindResult(CefRefPtr<CefBrowser> browser, int identifier,
                    int count, const CefRect& selection_rect,
                    int active_ordinal, bool final_update) override;
  void OnPrintStart(CefRefPtr<CefBrowser> browser) override;
  void OnPrintSettings(CefRefPtr<CefBrowser> browser,
                       CefRefPtr<CefPrintSettings> settings,
                       bool get_defaults) override;
  bool OnPrintDialog(CefRefPtr<CefBrowser> browser, bool has_selection,
                     CefRefPtr<CefPrintDialogCallback> callback) override;
  bool OnPrintJob(CefRefPtr<CefBrowser> browser,
                  const CefString& document_name,
                  const CefString& pdf_file_path,
                  CefRefPtr<CefPrintJobCallback> callback) override;
  void OnPrintReset(CefRefPtr<CefBrowser> browser) override;
  CefSize GetPdfPaperSize(CefRefPtr<CefBrowser> browser,
                          int device_units_per_inch) override;
  void OnBeforeContextMenu(CefRefPtr<CefBrowser> browser,
                           CefRefPtr<CefFrame> frame,
                           CefRefPtr<CefContextMenuParams> params,
                           CefRefPtr<CefMenuModel> model) override;
  bool OnContextMenuCommand(CefRefPtr<CefBrowser> browser,
                            CefRefPtr<CefFrame> frame,
                            CefRefPtr<CefContextMenuParams> params,
                            int command_id,
                            cef_event_flags_t event_flags) override;
  // TEAM13: عرض مخصص داكن لقائمة السياق بدل قائمة
  // Alloy البيضاء؛ النموذج نفسه بلا حذف أي أمر.
  bool RunContextMenu(CefRefPtr<CefBrowser> browser,
                      CefRefPtr<CefFrame> frame,
                      CefRefPtr<CefContextMenuParams> params,
                      CefRefPtr<CefMenuModel> model,
                      CefRefPtr<CefRunContextMenuCallback> callback) override;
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
                     CefLifeSpanHandler::WindowOpenDisposition, bool, const CefPopupFeatures&,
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
  // موجة 15ب: تعريفه في stage7_client.cc (يحتاج
  // ShellWindow كاملة لردّ تسجيل اللوحة).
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
  CefRefPtr<CefResponseFilter> GetResourceResponseFilter(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      CefRefPtr<CefRequest> request, CefRefPtr<CefResponse> response) override;
  bool OnBeforeBrowse(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                      CefRefPtr<CefRequest> request, bool, bool) override;
  void OnAfterCreated(CefRefPtr<CefBrowser> browser) override;
  // HARD-01: بلا DoClose يرجع الافتراضي false فيُترك
  // إغلاق متصفح التبويب معلّقًا حتى هدم النافذة العليا،
  // فتبقى عملية العرض وذاكرتها بعد التعليق/إغلاق التبويب
  // (مقاس: BROWSER_CLOSED عند تدمير النافذة لا التعليق).
  bool DoClose(CefRefPtr<CefBrowser> browser) override;
  void OnBeforeClose(CefRefPtr<CefBrowser> browser) override;
  // IMMRRRRRRR-01: حقن إعادة تسمية المتجر في تبويب
  // الشل عند بدء/نهاية تحميل كل إطار كما نافذة
  // المدير (ExtClient)، لا عند إنشاء سياق العارض
  // وحده؛ رابط الإطار الفرعي قد لا يكون ملتزمًا بعد
  // عند إنشاء السياق فيرجع FFI صفرًا بلا حقن ولا
  // فرصة ثانية (متجر subframe بلا إعادة تسمية في
  // تشغيلة مراجعة كاملة). تعريفه في stage7_client.cc.
  void OnLoadStart(CefRefPtr<CefBrowser> browser,
                   CefRefPtr<CefFrame> frame,
                   CefLoadHandler::TransitionType transition) override;
  void OnLoadEnd(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                 int status) override;
  // SUSP-01: حالة تحميل الإطار الرئيسي تحرس قبول قياس
  // صوت/نموذج (لا قياس قبل اكتمال تحميل الصفحة).
  void OnLoadingStateChange(CefRefPtr<CefBrowser> browser, bool is_loading,
                            bool, bool) override;
  void OnLoadError(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                   ErrorCode, const CefString&,
                   const CefString& failed_url) override;
  void OnAddressChange(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                       const CefString& url) override;
  void OnTitleChange(CefRefPtr<CefBrowser> browser,
                     const CefString& title) override;
  void OnFaviconURLChange(CefRefPtr<CefBrowser> browser,
                          const std::vector<CefString>& icon_urls) override;
  bool OnConsoleMessage(CefRefPtr<CefBrowser> browser,
                        cef_log_severity_t level,
                        const CefString& message,
                        const CefString& source, int line) override;
  bool OnPreKeyEvent(CefRefPtr<CefBrowser>, const CefKeyEvent& event,
                     CefEventHandle, bool* is_keyboard_shortcut) override;
  bool OnProcessMessageReceived(CefRefPtr<CefBrowser> browser,
                                CefRefPtr<CefFrame> frame,
                                CefProcessId source_process,
                                CefRefPtr<CefProcessMessage> message) override;

  // TEAM13-ADBLOCK: اعتراض Fetch لمستندات object/embed
  // (تعريفهما بعد ShellWindow).
  void EnableObjectFetch(CefRefPtr<CefBrowser> browser);
  void DisableObjectFetch(CefRefPtr<CefBrowser> browser);
  // REGRESSION (REDSR-01): طلبات Fetch معلّقة لهذا
  // المتصفح (تنقّل رئيسي لم يُتعرَّف بعد أو object
  // بانتظار مالكه)؛ التعليق ممنوع ما دام واحد منها
  // معلّقًا فلا يُدمَّر تبويب وPOSTه لم يصل الخادم.
  int ObjectFetchPending(int browser_id);
  // TEAM14: طلب إطار رئيسي/favicon من OnBeforeResourceLoad
  // (خيط IO) يُرحَّل لخيط UI فيحلّ تعليق Fetch الأول بلا
  // مهلة مالك؛ الخريطة محروسة بقفل لأن النداء من IO.
  void NoteMainFrameRequest(CefRefPtr<CefBrowser> browser,
                            const std::string& url);

 private:
  ShellWindow* shell_;
  std::map<int, std::pair<CefRefPtr<CefRegistration>,
                          CefRefPtr<CefDevToolsMessageObserver>>>
      object_fetch_;
  std::mutex object_fetch_mutex_;
  IMPLEMENT_REFCOUNTING(ShellClient);
};
