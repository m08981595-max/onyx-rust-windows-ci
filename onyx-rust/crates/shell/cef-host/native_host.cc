// ONYX RUST native shell host (NATIVE-SHELL-WIN-001).
//
// Chromium/CEF Chrome Runtime owns the whole browser UI: tab strip,
// toolbar/omnibox, menus, NTP, Settings, Downloads, permissions,
// extensions manager, Web Store install flow and extension popups.
// ONYX contributes only: name/icon identity, Rust tab policy
// (internal-ext/ + policy-native-host.exe, Native Messaging),
// Rust Shields decisions
// (onyx_shields_decide_full from onyx-rust-shell), a Shields entry in
// the page context menu with a blocked counter, and profile wiring
// that preserves the existing ONYX profile directory.
//
// Windows distribution model is unchanged: onyx-rust.exe is CEF's
// official bootstrap (icon/version resources rebranded at build time)
// loading this host as onyx-rust.dll via RunWinMain with sandbox_info.
// Sandbox is always on in distribution; there is no remote debugging.
#include <atomic>
#include <cctype>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <filesystem>
#include <fstream>
#include <mutex>
#include <sstream>
#include <string>
#include <vector>

#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <shellapi.h>
#include <shobjidl.h>
#else
#include <unistd.h>
#endif

#include "include/base/cef_bind.h"
#include "include/base/cef_callback.h"
#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_client.h"
#include "include/cef_command_handler.h"
#include "include/cef_context_menu_handler.h"
#include "include/cef_download_handler.h"
#include "include/cef_id_mappers.h"
#include "include/cef_life_span_handler.h"
#include "include/cef_load_handler.h"
#include "include/cef_menu_model.h"
#include "include/cef_request.h"
#include "include/cef_request_handler.h"
#include "include/cef_resource_bundle_handler.h"
#include "include/cef_resource_handler.h"
#include "include/cef_resource_request_handler.h"
#include "include/cef_response.h"
#include "include/cef_scheme.h"
#include "include/cef_task.h"
#include "include/cef_version.h"
#ifdef _WIN32
#include "include/cef_sandbox_win.h"
#endif
#include "include/wrapper/cef_closure_task.h"

#include "branding_strings.h"

extern "C" int onyx_shields_decide_full(
    const char* url, const char* first_party_url, const char* resource_type,
    int ads_mode, const char* custom_filters, const char* method,
    int use_cname, char* out, int out_cap, int* out_len, char* mime_out,
    int mime_cap, char* name_out, int name_cap);

namespace {

std::string g_profile_dir;
std::string g_exe_dir;
std::string g_url = "chrome://newtab/";
std::string g_lang = "ar";
std::string g_lang_source = "default";
int g_hold_seconds = 0;
bool g_seed_profile = false;  // install-time profile seeding
std::atomic<int> g_browser_count{0};
std::atomic<long long> g_blocked_total{0};
std::atomic<bool> g_shields_enabled{true};
std::mutex g_blocked_mu;
std::deque<std::string> g_blocked_hosts;
std::mutex g_log_mu;

bool Arabic() { return g_lang.rfind("ar", 0) == 0; }

void Log(const std::string& line) {
  std::lock_guard<std::mutex> lock(g_log_mu);
  static const auto t0 = std::chrono::steady_clock::now();
  long long ms = std::chrono::duration_cast<std::chrono::milliseconds>(
                     std::chrono::steady_clock::now() - t0)
                     .count();
  std::printf("NATIVE_SHELL t=%lldms %s\n", ms, line.c_str());
  std::fflush(stdout);
  if (!g_profile_dir.empty()) {
    std::ofstream out(g_profile_dir + "/onyx-native.log", std::ios::app);
    if (out) out << line << "\n";
  }
}

std::string HostOf(const std::string& url) {
  size_t begin = url.find("://");
  if (begin == std::string::npos) return "";
  begin += 3;
  size_t end = url.find_first_of("/?#:", begin);
  return url.substr(begin, end == std::string::npos ? std::string::npos
                                                    : end - begin);
}

std::string ReadFile(const std::string& path) {
  std::ifstream in(path, std::ios::binary);
  if (!in) return "";
  std::ostringstream ss;
  ss << in.rdbuf();
  return ss.str();
}

std::string ProfileValue(const std::string& key) {
  std::istringstream in(ReadFile(g_profile_dir + "/profile.txt"));
  std::string line;
  const std::string prefix = key + "=";
  while (std::getline(in, line)) {
    if (!line.empty() && line.back() == '\r') line.pop_back();
    if (line.rfind(prefix, 0) == 0) return line.substr(prefix.size());
  }
  return "";
}

void SetProfileValue(const std::string& key, const std::string& value) {
  const std::string path = g_profile_dir + "/profile.txt";
  std::istringstream in(ReadFile(path));
  std::string line;
  std::string updated;
  bool found = false;
  const std::string prefix = key + "=";
  while (std::getline(in, line)) {
    if (!line.empty() && line.back() == '\r') line.pop_back();
    if (line.rfind(prefix, 0) == 0) {
      if (!found) updated += prefix + value + "\n";
      found = true;
    } else if (!line.empty()) {
      updated += line + "\n";
    }
  }
  if (!found) updated += prefix + value + "\n";
  std::ofstream out(path, std::ios::binary | std::ios::trunc);
  if (out) out << updated;
}

// --- Language resolution (LANGUAGE-FIX 2026-12-29) ---
// Chromium's own Settings writes the display language to
// intl.app_locale in <profile>/Default/Preferences (Windows /
// ChromeOS display-language picker). The host used to ignore it
// and force its own locale every launch, so switching language in
// Settings never survived a restart. Resolution order:
//   --lang override > intl.app_locale > profile.txt language > ar
// (Arabic stays the first-run default; no new UI.)
std::string NormalizeLang(std::string lang) {
  for (auto& c : lang)
    if (c == '_') c = '-';
  size_t begin = lang.find_first_not_of(" \t\r\n");
  size_t end = lang.find_last_not_of(" \t\r\n");
  if (begin == std::string::npos) return "";
  return lang.substr(begin, end - begin + 1);
}

bool ValidLangTag(const std::string& lang) {
  if (lang.size() < 2 || lang.size() > 35) return false;
  if (!std::isalpha(static_cast<unsigned char>(lang[0]))) return false;
  for (size_t i = 0; i < lang.size(); ++i) {
    unsigned char c = static_cast<unsigned char>(lang[i]);
    if (!std::isalnum(c) && c != '-') return false;
    if (c == '-' && (i + 1 == lang.size() || lang[i + 1] == '-'))
      return false;
  }
  return true;
}

// Read one string value from the "intl" object of Chromium's
// Preferences file. Chromium writes compact JSON and every intl.*
// value is a scalar, so the first '}' after "intl":{ closes the
// object; searching only inside it avoids same-named keys that
// extensions might store elsewhere in the file.
std::string ChromiumIntlPref(const std::string& key) {
  const std::string prefs = ReadFile(g_profile_dir + "/Default/Preferences");
  size_t intl = prefs.find("\"intl\"");
  if (intl == std::string::npos) return "";
  size_t open = prefs.find('{', intl);
  if (open == std::string::npos) return "";
  size_t close = prefs.find('}', open);
  if (close == std::string::npos) close = prefs.size();
  const std::string needle = "\"" + key + "\"";
  size_t at = prefs.find(needle, open);
  if (at == std::string::npos || at > close) return "";
  size_t colon = prefs.find(':', at + needle.size());
  if (colon == std::string::npos || colon > close) return "";
  size_t quote = prefs.find('"', colon);
  if (quote == std::string::npos || quote > close) return "";
  std::string value;
  for (size_t i = quote + 1; i < prefs.size(); ++i) {
    if (prefs[i] == '\\' && i + 1 < prefs.size()) {
      value += prefs[++i];
    } else if (prefs[i] == '"') {
      return value;
    } else {
      value += prefs[i];
    }
  }
  return "";
}

// Chromium UI locale for a resolved language tag. Arabic's UI
// locale is "ar" (there is no ar-EG locale pack; forcing ar-EG
// fell back to English on Linux). Other tags pass through as
// Chromium itself stores them (en-US, en-GB, fr, ...).
std::string UiLocaleFor(const std::string& lang) {
  if (lang.rfind("ar", 0) == 0) return "ar";
  if (lang == "en") return "en-US";
  return lang;
}

std::string AcceptListFor(const std::string& lang,
                          const std::string& ui_locale) {
  if (lang.rfind("ar", 0) == 0) return "ar-EG,ar,en-US,en";
  if (ui_locale == "en-US") return "en-US,en";
  return ui_locale + ",en-US,en";
}

#ifndef _WIN32
// Chromium on POSIX takes the UI locale from the environment
// (LANGUAGE, then LANG), not from CefSettings.locale: with a
// clean environment the host's forced locale produced an English
// UI despite lang=ar (proven on Linux/Xvfb 2026-12-29), while
// LANGUAGE=ar produced Arabic. Export the resolved language so
// the same resolution drives Linux too.
std::string PosixLanguageEnv(const std::string& lang) {
  if (lang.rfind("ar", 0) == 0) return "ar";
  if (lang == "en" || lang == "en-US") return "en_US";
  std::string out = lang;
  for (auto& c : out)
    if (c == '-') c = '_';
  return out;
}

std::string PosixLangEnv(const std::string& lang) {
  if (lang.rfind("ar", 0) == 0) return "ar_EG.UTF-8";
  if (lang == "en" || lang == "en-US") return "en_US.UTF-8";
  if (lang.find('-') == std::string::npos) return "";
  return PosixLanguageEnv(lang) + ".UTF-8";
}
#endif

std::string ExeDir() {
#ifdef _WIN32
  wchar_t buf[MAX_PATH] = {0};
  DWORD n = GetModuleFileNameW(nullptr, buf, MAX_PATH);
  if (n == 0) return ".";
  std::wstring w(buf, n);
  int bytes = WideCharToMultiByte(CP_UTF8, 0, w.c_str(), -1, nullptr, 0,
                                  nullptr, nullptr);
  std::string path(bytes > 0 ? bytes - 1 : 0, '\0');
  if (bytes > 1)
    WideCharToMultiByte(CP_UTF8, 0, w.c_str(), -1, path.data(), bytes,
                        nullptr, nullptr);
#else
  char buf[4096] = {0};
  ssize_t n = readlink("/proc/self/exe", buf, sizeof(buf) - 1);
  std::string path = n > 0 ? std::string(buf, n) : ".";
#endif
  size_t slash = path.find_last_of("/\\");
  return slash == std::string::npos ? "." : path.substr(0, slash);
}

std::string TypeName(cef_resource_type_t type) {
  switch (type) {
    case RT_MAIN_FRAME: return "document";
    case RT_SUB_FRAME: return "subdocument";
    case RT_STYLESHEET: return "stylesheet";
    case RT_SCRIPT: return "script";
    case RT_IMAGE: return "image";
    case RT_FONT_RESOURCE: return "font";
    case RT_XHR: return "xmlhttprequest";
    case RT_MEDIA: return "media";
    case RT_WORKER:
    case RT_SHARED_WORKER:
    case RT_SERVICE_WORKER: return "script";
    case RT_FAVICON: return "image";
    case RT_OBJECT: return "object";
    case RT_PING: return "ping";
    default: return "other";
  }
}

// Identity: replace Chromium product/company strings everywhere CEF
// asks the resource bundle (Settings, About, dialogs, NTP customize,
// version page). Unknown IDS names resolve to -1 and are skipped, so
// this stays version-safe across CEF builds.
class BrandingHandler : public CefResourceBundleHandler {
 public:
  bool GetLocalizedString(int string_id, CefString& string) override {
    struct Entry { const char* name; const char* ar; const char* en; };
    static const Entry kEntries[] = {
        {"IDS_PRODUCT_NAME", "ONYX RUST", "ONYX RUST"},
        {"IDS_SHORT_PRODUCT_NAME", "ONYX RUST", "ONYX RUST"},
        {"IDS_COMPANY_NAME", "ONYX", "ONYX"},
        {"IDS_PRODUCT_NAME_ABOUT", "ONYX RUST", "ONYX RUST"},
        {"IDS_SHORT_PRODUCT_LOGO_ALT_TEXT", "ONYX RUST", "ONYX RUST"},
        {"IDS_BROWSER_WINDOW_TITLE_FORMAT", "$1 - ONYX RUST",
         "$1 - ONYX RUST"},
        {"IDS_ACCESSIBLE_BROWSER_WINDOW_TITLE_FORMAT", "$1 - ONYX RUST",
         "$1 - ONYX RUST"},
        {"IDS_CAPTIVE_PORTAL_BROWSER_WINDOW_TITLE_FORMAT",
         "$1 - تسجيل الدخول إلى الشبكة - ONYX RUST",
         "$1 - Network Sign-in - ONYX RUST"},
        {"IDS_SETTINGS_ABOUT_PROGRAM", "لمحة عن ONYX RUST",
         "About ONYX RUST"},
        {"IDS_ABOUT_CHROME_TITLE", "لمحة عن ONYX RUST",
         "About ONYX RUST"},
        {"IDS_SETTINGS_GET_HELP_USING_CHROME",
         "الحصول على مساعدة في ONYX RUST", "Get help with ONYX RUST"},
        {"IDS_NTP_CUSTOMIZE_BUTTON_LABEL", "تخصيص ONYX RUST",
         "Customize ONYX RUST"},
        {"IDS_SIDE_PANEL_CUSTOMIZE_CHROME_TITLE", "تخصيص ONYX RUST",
         "Customize ONYX RUST"},
    };
    for (const auto& e : kEntries) {
      if (cef_id_for_pack_string_name(e.name) == string_id &&
          string_id >= 0) {
        string = Arabic() ? e.ar : e.en;
        return true;
      }
    }
    // Generated table: every ar/en localized string that named the
    // product Chromium/Chrome, rebranded to ONYX RUST (attribution
    // and external-service names protected). See branding_strings.h.
    if (const auto* branded = onyx_branding::FindBrandedString(string_id)) {
      const char* text = Arabic() ? branded->ar : branded->en;
      if (!text) text = branded->en ? branded->en : branded->ar;
      if (text) {
        string = text;
        return true;
      }
    }
    return false;
  }

  bool GetDataResource(int resource_id, void*& data,
                       size_t& data_size) override {
    {
      static std::mutex seen_mu;
      static std::vector<int> seen;
      std::lock_guard<std::mutex> lock(seen_mu);
      bool known = false;
      for (int id : seen) known = known || id == resource_id;
      if (!known && seen.size() < 400) {
        seen.push_back(resource_id);
        Log("RESOURCE id=" + std::to_string(resource_id));
      }
    }
    // Product logo resources (Settings/About/NTP) -> approved icon PNGs
    // shipped next to the exe. Buffers are kept alive for process life.
    struct Entry { const char* name; const char* file; };
    static const Entry kEntries[] = {
        {"IDR_PRODUCT_LOGO_16", "onyx-rust-icon-16.png"},
        {"IDR_PRODUCT_LOGO_32", "onyx-rust-icon-32.png"},
        {"IDR_PRODUCT_LOGO_64", "onyx-rust-icon-64.png"},
        {"IDR_PRODUCT_LOGO_128", "onyx-rust-icon-128.png"},
        {"IDR_PRODUCT_LOGO_256", "onyx-rust-icon-256.png"},
        {"IDR_PRODUCT_LOGO", "onyx-rust-icon-128.png"},
        {"IDR_PRODUCT_LOGO_WHITE", "onyx-rust-icon-128.png"},
    };
    static std::mutex mu;
    static std::vector<std::string> keep_alive;
    // Settings/About uses an SVG product logo in current Chromium.
    // Serve the approved PNG wrapped in SVG so that surface is ONYX too.
    // IDR_WEBUI_IMAGES_CHROME_LOGO_DARK_SVG (52272 in CEF 158
    // cef_pack_resources.h) is the Settings header logo; the
    // IDR_PRODUCT_LOGO_* names do not exist in CEF's pack table
    // (resolve to -1, kept harmless for other CEF builds).
    constexpr int kChromeLogoDarkSvgId = 52272;
    // Product-logo PNG ids in CEF 158 resources.pak, verified by
    // extracting the pinned distribution (blue Chromium swirl at
    // 16/32/48/64/128/256px). Serve ONYX icon PNGs instead.
    struct LogoEntry { int id; const char* file; };
    static const LogoEntry kLogoIds[] = {
        {15187, "onyx-rust-icon-16.png"}, {15962, "onyx-rust-icon-32.png"},
        {16000, "onyx-rust-icon-64.png"}, {15150, "onyx-rust-icon-64.png"},
        {15151, "onyx-rust-icon-128.png"}, {15152, "onyx-rust-icon-256.png"},
        {697, "onyx-rust-icon-16.png"}, {15304, "onyx-rust-icon-32.png"},
        {15357, "onyx-rust-icon-256.png"},
    };
    for (const auto& e : kLogoIds) {
      if (e.id != resource_id) continue;
      std::string bytes = ReadFile(g_exe_dir + "/" + e.file);
      if (bytes.empty()) return false;
      static std::mutex logo_mu;
      static std::vector<std::string> logo_keep;
      std::lock_guard<std::mutex> lock(logo_mu);
      logo_keep.push_back(std::move(bytes));
      data = logo_keep.back().data();
      data_size = logo_keep.back().size();
      return true;
    }
    for (const char* name : {"IDR_WEBUI_IMAGES_CHROME_LOGO_DARK_SVG",
                             "IDR_PRODUCT_LOGO_SVG",
                             "IDR_PRODUCT_LOGO_128PX_SVG",
                             "IDR_PRODUCT_LOGO_ANIMATION_SVG"}) {
      const int named_id = cef_id_for_pack_resource_name(name);
      const bool match = (named_id >= 0 && named_id == resource_id) ||
                         resource_id == kChromeLogoDarkSvgId;
      if (!match)
        continue;
      std::string png = ReadFile(g_exe_dir + "/onyx-rust-icon-256.png");
      if (png.empty()) return false;
      static const char kB64[] =
          "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
      std::string encoded;
      encoded.reserve(((png.size() + 2) / 3) * 4);
      for (size_t i = 0; i < png.size(); i += 3) {
        unsigned int v = static_cast<unsigned char>(png[i]) << 16;
        if (i + 1 < png.size())
          v |= static_cast<unsigned char>(png[i + 1]) << 8;
        if (i + 2 < png.size()) v |= static_cast<unsigned char>(png[i + 2]);
        encoded.push_back(kB64[(v >> 18) & 63]);
        encoded.push_back(kB64[(v >> 12) & 63]);
        encoded.push_back(i + 1 < png.size() ? kB64[(v >> 6) & 63] : '=');
        encoded.push_back(i + 2 < png.size() ? kB64[v & 63] : '=');
      }
      std::string svg =
          "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"256\" "
          "height=\"256\" viewBox=\"0 0 256 256\"><image width=\"256\" "
          "height=\"256\" href=\"data:image/png;base64," +
          encoded + "\"/></svg>";
      std::lock_guard<std::mutex> lock(mu);
      keep_alive.push_back(std::move(svg));
      data = keep_alive.back().data();
      data_size = keep_alive.back().size();
      return true;
    }
    for (const auto& e : kEntries) {
      if (cef_id_for_pack_resource_name(e.name) != resource_id ||
          resource_id < 0)
        continue;
      std::string bytes = ReadFile(g_exe_dir + "/" + e.file);
      if (bytes.empty()) return false;
      std::lock_guard<std::mutex> lock(mu);
      keep_alive.push_back(std::move(bytes));
      data = keep_alive.back().data();
      data_size = keep_alive.back().size();
      return true;
    }
    return false;
  }

  bool GetDataResourceForScale(int resource_id, ScaleFactor,
                               void*& data, size_t& data_size) override {
    return GetDataResource(resource_id, data, data_size);
  }

 private:
  IMPLEMENT_REFCOUNTING(BrandingHandler);
};

std::string ShieldsPageHtml() {
  long long blocked = g_blocked_total.load();
  bool enabled = g_shields_enabled.load();
  std::string hosts;
  {
    std::lock_guard<std::mutex> lock(g_blocked_mu);
    for (const auto& h : g_blocked_hosts) hosts += "<li>" + h + "</li>";
  }
  if (hosts.empty())
    hosts = Arabic() ? "<li>لا شيء بعد في هذه الجلسة</li>"
                     : "<li>Nothing yet this session</li>";
  std::ostringstream html;
  html << "<!doctype html><html dir=\"" << (Arabic() ? "rtl" : "ltr")
       << "\" lang=\"" << (Arabic() ? "ar" : "en")
       << "\"><head><meta charset=\"utf-8\"><title>ONYX Shields</title>"
       << "<style>body{font-family:system-ui,sans-serif;margin:40px auto;"
          "max-width:640px;padding:0 20px;background:#202124;color:#e8eaed}"
          "a{color:#8ab4f8}.n{font-size:56px;font-weight:700}"
          "li{color:#bdc1c6}</style></head><body>"
       << "<h1>ONYX Shields</h1>"
       << "<p>" << (Arabic() ? "الحالة: " : "Status: ")
       << (enabled ? (Arabic() ? "مفعّل" : "On")
                   : (Arabic() ? "موقوف" : "Off"))
       << " &middot; <a href=\"onyx://shields/toggle\">"
       << (enabled ? (Arabic() ? "إيقاف" : "Turn off")
                   : (Arabic() ? "تشغيل" : "Turn on"))
       << "</a></p>"
       << "<div class=\"n\">" << blocked << "</div>"
       << "<p>" << (Arabic() ? "طلب إعلان/تتبّع محجوب في هذه الجلسة"
                             : "ad/tracker requests blocked this session")
       << "</p><ul>" << hosts << "</ul>"
       << "<p><a href=\"onyx://shields/reset\">"
       << (Arabic() ? "تصفير العدّاد" : "Reset counter")
       << "</a></p></body></html>";
  return html.str();
}

class ShieldsResourceHandler : public CefResourceHandler {
 public:
  bool Open(CefRefPtr<CefRequest>, bool& handle_request,
            CefRefPtr<CefCallback>) override {
    data_ = ShieldsPageHtml();
    handle_request = true;
    return true;
  }
  void GetResponseHeaders(CefRefPtr<CefResponse> response,
                          int64_t& response_length,
                          CefString& redirect_url) override {
    response->SetMimeType("text/html");
    response->SetCharset("utf-8");
    response->SetStatus(200);
    response_length = static_cast<int64_t>(data_.size());
  }
  bool Read(void* data_out, int bytes_to_read, int& bytes_read,
            CefRefPtr<CefResourceReadCallback>) override {
    bytes_read = 0;
    if (offset_ >= data_.size()) return false;
    size_t n = std::min(static_cast<size_t>(bytes_to_read),
                        data_.size() - offset_);
    std::memcpy(data_out, data_.data() + offset_, n);
    offset_ += n;
    bytes_read = static_cast<int>(n);
    return true;
  }
  void Cancel() override {}

 private:
  std::string data_;
  size_t offset_ = 0;
  IMPLEMENT_REFCOUNTING(ShieldsResourceHandler);
};

class ShieldsSchemeFactory : public CefSchemeHandlerFactory {
 public:
  CefRefPtr<CefResourceHandler> Create(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
      const CefString& scheme_name, CefRefPtr<CefRequest>) override {
    return new ShieldsResourceHandler();
  }

 private:
  IMPLEMENT_REFCOUNTING(ShieldsSchemeFactory);
};

constexpr int kShieldsMenuId = 26501;

class Client : public CefClient,
               public CefLifeSpanHandler,
               public CefLoadHandler,
               public CefDownloadHandler,
               public CefRequestHandler,
               public CefResourceRequestHandler,
               public CefContextMenuHandler,
               public CefCommandHandler {
 public:
  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefDownloadHandler> GetDownloadHandler() override { return this; }
  CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }
  CefRefPtr<CefContextMenuHandler> GetContextMenuHandler() override {
    return this;
  }
  CefRefPtr<CefCommandHandler> GetCommandHandler() override { return this; }
  CefRefPtr<CefResourceRequestHandler> GetResourceRequestHandler(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest>,
      bool, bool, const CefString&, bool&) override {
    return this;
  }

  void OnAfterCreated(CefRefPtr<CefBrowser> browser) override {
    int count = ++g_browser_count;
    Log("CREATED id=" + std::to_string(browser->GetIdentifier()) +
        " style=" +
        std::to_string((int)browser->GetHost()->GetRuntimeStyle()) +
        " popup=" + (browser->IsPopup() ? "1" : "0") +
        " browsers=" + std::to_string(count));
#ifdef _WIN32
    ApplyWindowIcon(browser);
#endif
  }

  void OnBeforeClose(CefRefPtr<CefBrowser> browser) override {
    int count = --g_browser_count;
    Log("BEFORE_CLOSE id=" + std::to_string(browser->GetIdentifier()) +
        " browsers=" + std::to_string(count));
    if (count <= 0) CefQuitMessageLoop();
  }

  bool OnBeforePopup(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, int,
                     const CefString& target_url, const CefString&,
                     CefLifeSpanHandler::WindowOpenDisposition, bool,
                     const CefPopupFeatures&, CefWindowInfo& window_info,
                     CefRefPtr<CefClient>&, CefBrowserSettings&,
                     CefRefPtr<CefDictionaryValue>&, bool*) override {
    // Native Chrome handling: tabs stay in the tab strip, genuine
    // popups get Chromium's popup window. Force Chrome style.
    window_info.runtime_style = CEF_RUNTIME_STYLE_CHROME;
    Log("BEFORE_POPUP host=" + HostOf(target_url.ToString()));
    return false;
  }

  void OnLoadEnd(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame> frame,
                 int code) override {
    if (!frame->IsMain()) return;
    Log("LOAD_END id=" + std::to_string(browser->GetIdentifier()) +
        " code=" + std::to_string(code) +
        " host=" + HostOf(frame->GetURL().ToString()) +
        " scheme=" + frame->GetURL().ToString().substr(
                         0, frame->GetURL().ToString().find(':')));
  }

  bool OnBeforeBrowse(CefRefPtr<CefBrowser> browser, CefRefPtr<CefFrame>,
                      CefRefPtr<CefRequest> request, bool, bool) override {
    const std::string url = request->GetURL().ToString();
    if (url == "onyx://shields/toggle") {
      bool now = !g_shields_enabled.load();
      g_shields_enabled.store(now);
      SetProfileValue("shields_enabled_default", now ? "1" : "0");
      SetProfileValue("shields_default", now ? "1" : "0");
      Log(std::string("SHIELDS_TOGGLE enabled=") + (now ? "1" : "0"));
      browser->GetMainFrame()->LoadURL("onyx://shields/");
      return true;
    }
    if (url == "onyx://shields/reset") {
      g_blocked_total.store(0);
      {
        std::lock_guard<std::mutex> lock(g_blocked_mu);
        g_blocked_hosts.clear();
      }
      browser->GetMainFrame()->LoadURL("onyx://shields/");
      return true;
    }
    return false;
  }

  ReturnValue OnBeforeResourceLoad(CefRefPtr<CefBrowser>,
                                   CefRefPtr<CefFrame> frame,
                                   CefRefPtr<CefRequest> request,
                                   CefRefPtr<CefCallback>) override {
    if (!g_shields_enabled.load()) return RV_CONTINUE;
    const std::string url = request->GetURL().ToString();
    if (url.rfind("http://", 0) != 0 && url.rfind("https://", 0) != 0)
      return RV_CONTINUE;
    // Never block the main document itself; subresources only.
    if (request->GetResourceType() == RT_MAIN_FRAME) return RV_CONTINUE;
    std::string first_party = url;
    if (frame && frame->IsValid() && !frame->GetURL().ToString().empty())
      first_party = frame->GetURL().ToString();
    const std::string type = TypeName(request->GetResourceType());
    const std::string method = request->GetMethod().ToString();
    std::vector<char> out(65536), mime(256), name(512);
    int out_len = 0;
    const int decision = onyx_shields_decide_full(
        url.c_str(), first_party.c_str(), type.c_str(), 0, "",
        method.c_str(), 0, out.data(), (int)out.size(), &out_len,
        mime.data(), (int)mime.size(), name.data(), (int)name.size());
    if (decision == 0) return RV_CONTINUE;
    if (decision == 3 && out[0]) {
      request->SetURL(std::string(out.data()));
      Log("SHIELDS_REWRITE host=" + HostOf(url));
      return RV_CONTINUE;
    }
    // 1 block, 4 unknown redirect block, 2 redirect resource (body
    // serving not wired in native shell yet: cancel, never allow).
    long long total = ++g_blocked_total;
    {
      std::lock_guard<std::mutex> lock(g_blocked_mu);
      std::string host = HostOf(url);
      if (!host.empty() &&
          (g_blocked_hosts.empty() || g_blocked_hosts.back() != host)) {
        g_blocked_hosts.push_front(host);
        while (g_blocked_hosts.size() > 20) g_blocked_hosts.pop_back();
      }
    }
    Log("SHIELDS_BLOCK decision=" + std::to_string(decision) +
        " type=" + type + " host=" + HostOf(url) +
        " total=" + std::to_string(total));
    return RV_CANCEL;
  }

  void OnBeforeContextMenu(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>,
                           CefRefPtr<CefContextMenuParams>,
                           CefRefPtr<CefMenuModel> model) override {
    model->AddSeparator();
    std::string label = Arabic()
        ? "ONYX Shields — محجوب: " + std::to_string(g_blocked_total.load())
        : "ONYX Shields — blocked: " +
              std::to_string(g_blocked_total.load());
    model->AddItem(kShieldsMenuId, label);
  }

  bool OnContextMenuCommand(CefRefPtr<CefBrowser> browser,
                            CefRefPtr<CefFrame>,
                            CefRefPtr<CefContextMenuParams>, int command_id,
                            EventFlags) override {
    if (command_id != kShieldsMenuId) return false;
    browser->GetMainFrame()->ExecuteJavaScript(
        "window.open('onyx://shields/','_blank')",
        browser->GetMainFrame()->GetURL(), 0);
    return true;
  }

  bool OnChromeCommand(CefRefPtr<CefBrowser>, int command_id,
                       cef_window_open_disposition_t) override {
    Log("CHROME_COMMAND id=" + std::to_string(command_id));
    return false;  // native handling for every command
  }

  bool OnBeforeDownload(CefRefPtr<CefBrowser>, CefRefPtr<CefDownloadItem> item,
                        const CefString&,
                        CefRefPtr<CefBeforeDownloadCallback>) override {
    Log("DOWNLOAD_BEFORE id=" + std::to_string(item->GetId()));
    return false;  // native download UI/path
  }

  void OnDownloadUpdated(CefRefPtr<CefBrowser>,
                         CefRefPtr<CefDownloadItem> item,
                         CefRefPtr<CefDownloadItemCallback>) override {
    Log("DOWNLOAD_UPDATED id=" + std::to_string(item->GetId()) +
        " complete=" + (item->IsComplete() ? "1" : "0") +
        " canceled=" + (item->IsCanceled() ? "1" : "0") +
        " received=" + std::to_string(item->GetReceivedBytes()));
  }

 private:
#ifdef _WIN32
  void ApplyWindowIcon(CefRefPtr<CefBrowser> browser) {
    HWND hwnd = browser->GetHost()->GetWindowHandle();
    if (!hwnd) return;
    HWND root = GetAncestor(hwnd, GA_ROOT);
    if (root) hwnd = root;
    static HICON icon_small = nullptr;
    static HICON icon_big = nullptr;
    if (!icon_small) {
      std::string ico = g_exe_dir + "/onyx-rust-icon.ico";
      int wlen = MultiByteToWideChar(CP_UTF8, 0, ico.c_str(), -1, nullptr, 0);
      std::wstring wico(wlen > 0 ? wlen - 1 : 0, L'\0');
      if (wlen > 1)
        MultiByteToWideChar(CP_UTF8, 0, ico.c_str(), -1, wico.data(), wlen);
      icon_small = (HICON)LoadImageW(nullptr, wico.c_str(), IMAGE_ICON, 16,
                                     16, LR_LOADFROMFILE);
      icon_big = (HICON)LoadImageW(nullptr, wico.c_str(), IMAGE_ICON, 32, 32,
                                   LR_LOADFROMFILE);
      Log(std::string("WINDOW_ICON small=") + (icon_small ? "ok" : "missing") +
          " big=" + (icon_big ? "ok" : "missing"));
    }
    if (icon_small)
      SendMessageW(hwnd, WM_SETICON, ICON_SMALL, (LPARAM)icon_small);
    if (icon_big) SendMessageW(hwnd, WM_SETICON, ICON_BIG, (LPARAM)icon_big);
  }
#endif
  IMPLEMENT_REFCOUNTING(Client);
};

class App : public CefApp, public CefBrowserProcessHandler {
 public:
  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override {
    return this;
  }
  CefRefPtr<CefResourceBundleHandler> GetResourceBundleHandler() override {
    return new BrandingHandler();
  }
  void OnRegisterCustomSchemes(
      CefRawPtr<CefSchemeRegistrar> registrar) override {
    registrar->AddCustomScheme(
        "onyx", CEF_SCHEME_OPTION_STANDARD | CEF_SCHEME_OPTION_SECURE |
                    CEF_SCHEME_OPTION_DISPLAY_ISOLATED);
  }
  void OnBeforeCommandLineProcessing(
      const CefString&, CefRefPtr<CefCommandLine> command_line) override {
    command_line->AppendSwitch("no-first-run");
    // Actor/Glic UI crashed Chrome-view attach in EXT-002; keep off.
    // BASE-TUNING (2026-12-26, measured): spare renderer off,
    // component-extension background pages off (Gemini component
    // process; our internal extension is not a component extension
    // and keeps working), network service in-process.
    command_line->AppendSwitchWithValue(
        "disable-features",
        "ActorUi,Actor,GlicActorUi,ActorTask,"
        "SpareRendererForSitePerProcess");
    command_line->AppendSwitch(
        "disable-component-extensions-with-background-pages");
    command_line->AppendSwitchWithValue("enable-features",
                                        "NetworkServiceInProcess2");
    Log("ONYX_TUNE spare-off,comp-ext-off,net-inproc");
    // Internal no-UI tab-policy extension ships inside the installed
    // app directory (internal-ext/ next to the executable) and is
    // always loaded from there: no environment variable, no dev
    // path. CEF Chrome Runtime has no LoadExtension API, so
    // --load-extension with an app-relative path is the channel;
    // the extension id is fixed by its manifest key and Native
    // Messaging allowed_origins pins it. Decisions come from the
    // Rust policy-native-host over Native Messaging.
    {
      std::error_code ec;
      std::filesystem::path ext =
          std::filesystem::path(g_exe_dir) / "internal-ext";
      if (std::filesystem::exists(ext / "manifest.json", ec)) {
        command_line->AppendSwitchWithValue("load-extension",
                                            ext.string());
        // Freeze executes via chrome.debugger CDP; Chromium's own
        // switch silences the "started debugging" banner so the
        // natural interface stays untouched.
        command_line->AppendSwitch("silent-debugger-extension-api");
        Log("INTERNAL_EXT loaded-from-app-dir");
      } else {
        Log("INTERNAL_EXT missing");
      }
    }
    // Test-only: audible-tab protection proof needs audio to start
    // without a user gesture. Never set in distribution.
    if (std::getenv("ONYX_TEST_AUTOPLAY")) {
      command_line->AppendSwitchWithValue(
          "autoplay-policy", "no-user-gesture-required");
    }
  }
  void OnContextInitialized() override {
    CefRegisterSchemeHandlerFactory("onyx", "shields",
                                    new ShieldsSchemeFactory());
    Log("CONTEXT initialized lang=" + g_lang);  // WSKRR-02: لا مسار بروفايل
    Log("BRANDING strings=" +
        std::to_string(sizeof(onyx_branding::kBrandedStrings) /
                       sizeof(onyx_branding::kBrandedStrings[0])) +
        " logo_dark_svg_id=" +
        std::to_string(cef_id_for_pack_resource_name(
            "IDR_WEBUI_IMAGES_CHROME_LOGO_DARK_SVG")) +
        " product_logo_id=" +
        std::to_string(
            cef_id_for_pack_resource_name("IDR_PRODUCT_LOGO_64")));
    if (g_seed_profile) {
      // Install-time profile seeding: context/profile exist now;
      // quit without a window so first user launch is warm-profile.
      CefPostDelayedTask(
          TID_UI,
          CefCreateClosureTask(base::BindOnce([] {
            Log("SEED_PROFILE done quit");
            CefQuitMessageLoop();
          })),
          1500);
      return;
    }
    CefWindowInfo window_info;
    window_info.runtime_style = CEF_RUNTIME_STYLE_CHROME;
    CefBrowserSettings settings;
    const bool ok = CefBrowserHost::CreateBrowser(
        window_info, new Client(), g_url, settings, nullptr, nullptr);
    Log(std::string("NATIVE_WINDOW ") + (ok ? "create_ok" : "create_failed"));
    if (g_hold_seconds > 0) {
      CefPostDelayedTask(
          TID_UI,
          CefCreateClosureTask(base::BindOnce([] {
            Log("HOLD_EXPIRED quit");
            CefQuitMessageLoop();
          })),
          g_hold_seconds * 1000);
    }
  }

 private:
  IMPLEMENT_REFCOUNTING(App);
};

int HostMain(int argc, char* argv[], void* sandbox_info
#ifdef _WIN32
             ,
             HINSTANCE instance
#endif
) {
#ifdef _WIN32
  // bootstrap loads this DLL; __argv may not carry the command line.
  static std::vector<std::string> arg_storage;
  static std::vector<char*> arg_ptrs;
  if (argc <= 1) {
    int wargc = 0;
    LPWSTR* wargv = CommandLineToArgvW(GetCommandLineW(), &wargc);
    if (wargv && wargc > 1) {
      for (int i = 0; i < wargc; ++i) {
        int n = WideCharToMultiByte(CP_UTF8, 0, wargv[i], -1, nullptr, 0,
                                    nullptr, nullptr);
        std::string s(n > 0 ? n - 1 : 0, '\0');
        if (n > 1)
          WideCharToMultiByte(CP_UTF8, 0, wargv[i], -1, s.data(), n,
                              nullptr, nullptr);
        arg_storage.push_back(std::move(s));
      }
      for (auto& s : arg_storage) arg_ptrs.push_back(s.data());
      argc = wargc;
      argv = arg_ptrs.data();
    }
    if (wargv) LocalFree(wargv);
  }
  SetCurrentProcessExplicitAppUserModelID(L"ONYX.RUST");
#endif
  for (int i = 1; i < argc; ++i) {
    std::string a = argv[i] ? argv[i] : "";
    if (a == "--version") {
      std::printf("ONYX RUST native shell (CEF 158 / Chromium 158)\n");
      std::fflush(stdout);
      return 0;
    }
  }
#ifdef _WIN32
  CefMainArgs main_args(instance);
#else
  CefMainArgs main_args(argc, argv);
#endif
  g_exe_dir = ExeDir();
  CefRefPtr<App> app(new App());
  const int exit_code = CefExecuteProcess(main_args, app, sandbox_info);
  if (exit_code >= 0) return exit_code;

  std::string lang_override;
  for (int i = 1; i < argc; ++i) {
    std::string a = argv[i] ? argv[i] : "";
    auto value = [&](const char* key) -> std::string {
      std::string prefix = std::string(key) + "=";
      return a.rfind(prefix, 0) == 0 ? a.substr(prefix.size()) : "";
    };
    if (auto v = value("--url"); !v.empty()) g_url = v;
    else if (auto v = value("--profile-dir"); !v.empty()) g_profile_dir = v;
    else if (auto v = value("--user-data-dir"); !v.empty())
      g_profile_dir = v;  // standard Chromium switch, honored
    else if (auto v = value("--lang"); !v.empty()) lang_override = v;
    else if (auto v = value("--hold-seconds"); !v.empty())
      g_hold_seconds = std::atoi(v.c_str());
    else if (a == "--seed-profile") g_seed_profile = true;
  }
  if (g_profile_dir.empty()) {
#ifdef _WIN32
    const char* local = std::getenv("LOCALAPPDATA");
    std::string base = local ? local : "C:/Users/Default/AppData/Local";
    for (auto& c : base)
      if (c == '\\') c = '/';
    g_profile_dir = base + "/ONYX/ONYX-RUST/User Data";
#else
    const char* home = std::getenv("HOME");
    g_profile_dir =
        std::string(home ? home : "/tmp") + "/.cache/onyx-rust-profile";
#endif
  }
  std::error_code ec;
  std::filesystem::create_directories(g_profile_dir, ec);
  // Preserve the existing profile: Chromium profile lives in
  // <User Data>/Default (EXT-002 migration); move legacy cef-cache.
  // Before language resolution so a migrated profile's saved
  // display language is honored on the first launch too.
  std::string cache_dir = g_profile_dir + "/Default";
  if (!std::filesystem::exists(cache_dir, ec) &&
      std::filesystem::exists(g_profile_dir + "/cef-cache", ec)) {
    std::filesystem::rename(g_profile_dir + "/cef-cache", cache_dir, ec);
    Log(std::string("PROFILE_MIGRATE cef-cache->Default ") +
        (ec ? "FAILED" : "ok"));
  }
  std::filesystem::create_directories(cache_dir, ec);
  // Language: --lang override > Chromium's saved display language
  // (intl.app_locale) > legacy profile.txt > Arabic default.
  std::string saved_lang = NormalizeLang(ProfileValue("language"));
  if (ValidLangTag(saved_lang)) {
    g_lang = saved_lang;
    g_lang_source = "profile";
  }
  std::string chromium_lang = NormalizeLang(ChromiumIntlPref("app_locale"));
  if (ValidLangTag(chromium_lang)) {
    g_lang = chromium_lang;
    g_lang_source = "chromium-app-locale";
  }
  std::string override_lang = NormalizeLang(lang_override);
  if (ValidLangTag(override_lang)) {
    g_lang = override_lang;
    g_lang_source = "override";
  }
  std::string shields_default = ProfileValue("shields_enabled_default");
  if (shields_default.empty())
    shields_default = ProfileValue("shields_default");
  if (shields_default == "0" || shields_default == "false")
    g_shields_enabled.store(false);


#ifdef _WIN32
  if (!sandbox_info) {
    Log("SANDBOX_GATE_REJECTED windows bootstrap sandbox_info missing");
    return 2;
  }
#endif
  CefSettings settings;
  settings.no_sandbox = false;
#ifndef _WIN32
  // External Xvfb test boxes only; never set in distribution.
  if (std::getenv("ONYX_ALLOW_NO_SANDBOX")) settings.no_sandbox = true;
#endif
  settings.windowless_rendering_enabled = false;
  // No remote debugging in distribution.
  CefString(&settings.root_cache_path) = g_profile_dir;
  CefString(&settings.cache_path) = cache_dir;
  const std::string ui_locale = UiLocaleFor(g_lang);
#ifndef _WIN32
  setenv("LANGUAGE", PosixLanguageEnv(g_lang).c_str(), 1);
  const std::string posix_lang = PosixLangEnv(g_lang);
  if (!posix_lang.empty()) setenv("LANG", posix_lang.c_str(), 1);
#endif
  CefString(&settings.locale) = ui_locale;
  // Seed the accept-language list only when Chromium has none
  // saved. Forcing it on every launch overwrote the user's
  // preferred-language order from Settings (proven 2026-12-29:
  // English moved to top reverted to Arabic-first on restart).
  if (ChromiumIntlPref("accept_languages").empty())
    CefString(&settings.accept_language_list) =
        AcceptListFor(g_lang, ui_locale);
  CefString(&settings.user_agent_product) = "ONYX-RUST/0.1.2";
  Log(std::string("SANDBOX ") +
      (settings.no_sandbox ? "disabled-explicit-local" : "enabled") +
      " lang=" + g_lang + " source=" + g_lang_source +
      " ui_locale=" + ui_locale);  // WSKRR-02: لا مسار بروفايل
  if (!CefInitialize(main_args, settings, app, sandbox_info)) {
    Log("CEF_INIT FAILED profile-in-use-or-cef-error");
    return 1;
  }
  Log("CEF_INIT OK");
  CefRunMessageLoop();
  CefShutdown();
  Log("EXIT clean blocked_total=" +
      std::to_string(g_blocked_total.load()));
  return 0;
}

}  // namespace

#ifndef _WIN32
int main(int argc, char* argv[]) { return HostMain(argc, argv, nullptr); }
#else
extern "C" __declspec(dllexport) int RunWinMain(
    HINSTANCE instance, LPWSTR, int, void* sandbox_info,
    cef_version_info_t*) {
  return HostMain(__argc, __argv, sandbox_info, instance);
}
extern "C" __declspec(dllexport) int RunConsoleMain(
    int argc, char* argv[], void* sandbox_info, cef_version_info_t*) {
  return HostMain(argc, argv, sandbox_info, GetModuleHandle(nullptr));
}
#endif
