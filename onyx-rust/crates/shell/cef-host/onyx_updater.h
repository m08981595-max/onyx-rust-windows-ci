// ONYX RUST self-update (Windows): check GitHub Releases manifest,
// download installer, verify size+sha256, launch installer which waits
// for browser exit, installs preserving User Data, rolls back on
// failure, and relaunches. No silent install without user action:
// startup only checks and notifies (banner); download/install starts
// from the banner button or explicit --apply-update-now.
#pragma once
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <functional>
#include <sstream>
#include <string>
#include <vector>

namespace onyx_update {

inline const char* kDefaultManifestUrl =
    "https://github.com/m08981595-max/onyx-rust-windows-ci/releases/"
    "latest/download/update-manifest.json";

struct Info {
  bool ok = false;
  bool available = false;
  std::string current;
  std::string version;
  std::string url;
  std::string sha256;
  uint64_t size = 0;
  std::string error;
};

inline std::vector<long long> ParseVersion(const std::string& v) {
  std::vector<long long> out;
  std::string cur;
  for (char c : v) {
    if (c == '.') { out.push_back(cur.empty() ? 0 : std::stoll(cur)); cur.clear(); }
    else if (c >= '0' && c <= '9') cur += c;
    else return {};
  }
  out.push_back(cur.empty() ? 0 : std::stoll(cur));
  return out;
}
inline int CompareVersion(const std::string& a, const std::string& b) {
  auto x = ParseVersion(a), y = ParseVersion(b);
  if (x.empty() || y.empty()) return 0;
  size_t n = x.size() > y.size() ? x.size() : y.size();
  for (size_t i = 0; i < n; ++i) {
    long long xv = i < x.size() ? x[i] : 0;
    long long yv = i < y.size() ? y[i] : 0;
    if (xv != yv) return xv < yv ? -1 : 1;
  }
  return 0;
}
inline std::string JsonString(const std::string& j, const char* key) {
  std::string pat = std::string("\"") + key + "\"";
  size_t p = j.find(pat);
  if (p == std::string::npos) return "";
  p = j.find(':', p + pat.size());
  if (p == std::string::npos) return "";
  p = j.find('"', p);
  if (p == std::string::npos) return "";
  std::string out;
  for (size_t i = p + 1; i < j.size(); ++i) {
    if (j[i] == '\\' && i + 1 < j.size()) { out += j[++i]; continue; }
    if (j[i] == '"') return out;
    out += j[i];
  }
  return "";
}
inline uint64_t JsonUInt(const std::string& j, const char* key) {
  std::string pat = std::string("\"") + key + "\"";
  size_t p = j.find(pat);
  if (p == std::string::npos) return 0;
  p = j.find(':', p + pat.size());
  if (p == std::string::npos) return 0;
  return std::strtoull(j.c_str() + p + 1, nullptr, 10);
}
inline std::string Trim(const std::string& s) {
  size_t a = s.find_first_not_of(" \t\r\n");
  size_t b = s.find_last_not_of(" \t\r\n");
  return a == std::string::npos ? "" : s.substr(a, b - a + 1);
}

#ifdef _WIN32
}  // namespace onyx_update
#include <windows.h>
#include <winhttp.h>
#include <bcrypt.h>
#pragma comment(lib, "winhttp.lib")
#pragma comment(lib, "bcrypt.lib")
namespace onyx_update {

inline std::wstring Wide(const std::string& s) {
  if (s.empty()) return L"";
  int n = MultiByteToWideChar(CP_UTF8, 0, s.data(), (int)s.size(), nullptr, 0);
  std::wstring w(n, 0);
  MultiByteToWideChar(CP_UTF8, 0, s.data(), (int)s.size(), w.data(), n);
  return w;
}
inline std::string ExeDir() {
  wchar_t buf[MAX_PATH] = {};
  GetModuleFileNameW(nullptr, buf, MAX_PATH);
  std::filesystem::path p(buf);
  return p.parent_path().string();
}
inline std::string CurrentVersion(const std::string& override_v) {
  if (!override_v.empty()) return override_v;
  std::ifstream in(std::filesystem::path(ExeDir()) / "version.txt");
  std::string v;
  std::getline(in, v);
  v = Trim(v);
  return v.empty() ? "0.1.0.0" : v;
}

// HTTPS GET via WinHTTP (redirects followed by default). Streams to
// file when out_path non-empty, else returns body in memory (cap).
inline bool HttpsGet(const std::string& url, const std::string& out_path,
                     std::string* body, uint64_t* bytes, std::string* err) {
  URL_COMPONENTSW uc{};
  uc.dwStructSize = sizeof(uc);
  wchar_t host[256] = {}, path[4096] = {};
  uc.lpszHostName = host; uc.dwHostNameLength = 256;
  uc.lpszUrlPath = path; uc.dwUrlPathLength = 4096;
  std::wstring wurl = Wide(url);
  if (!WinHttpCrackUrl(wurl.c_str(), 0, 0, &uc) ||
      uc.nScheme != INTERNET_SCHEME_HTTPS) {
    *err = "bad-https-url";
    return false;
  }
  HINTERNET ses = WinHttpOpen(L"ONYX-RUST-Updater/1.0",
      WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, nullptr, nullptr, 0);
  if (!ses) { *err = "winhttp-open"; return false; }
  WinHttpSetTimeouts(ses, 15000, 15000, 30000, 120000);
  HINTERNET con = WinHttpConnect(ses, host, uc.nPort, 0);
  HINTERNET req = con ? WinHttpOpenRequest(con, L"GET", path, nullptr,
      WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES,
      WINHTTP_FLAG_SECURE) : nullptr;
  bool ok = req && WinHttpSendRequest(req, WINHTTP_NO_ADDITIONAL_HEADERS,
      0, nullptr, 0, 0, 0) && WinHttpReceiveResponse(req, nullptr);
  DWORD status = 0, slen = sizeof(status);
  if (ok) ok = WinHttpQueryHeaders(req,
      WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
      WINHTTP_HEADER_NAME_BY_INDEX, &status, &slen, WINHTTP_NO_HEADER_INDEX)
      && status == 200;
  if (!ok) *err = "http-status-" + std::to_string(status);
  std::ofstream out;
  if (ok && !out_path.empty()) {
    out.open(out_path, std::ios::binary | std::ios::trunc);
    if (!out) { ok = false; *err = "open-out"; }
  }
  uint64_t total = 0;
  std::vector<char> buf(1 << 16);
  while (ok) {
    DWORD avail = 0;
    if (!WinHttpQueryDataAvailable(req, &avail)) { ok = false; *err = "read"; break; }
    if (avail == 0) break;
    DWORD want = avail < buf.size() ? avail : (DWORD)buf.size();
    DWORD got = 0;
    if (!WinHttpReadData(req, buf.data(), want, &got) || got == 0) {
      ok = false; *err = "read"; break;
    }
    total += got;
    if (!out_path.empty()) {
      out.write(buf.data(), got);
      if (!out) { ok = false; *err = "write"; break; }
    } else {
      if (total > (1u << 20)) { ok = false; *err = "too-large"; break; }
      body->append(buf.data(), got);
    }
  }
  if (bytes) *bytes = total;
  if (req) WinHttpCloseHandle(req);
  if (con) WinHttpCloseHandle(con);
  WinHttpCloseHandle(ses);
  return ok;
}

inline std::string Sha256FileHex(const std::string& path) {
  std::ifstream in(path, std::ios::binary);
  if (!in) return "";
  BCRYPT_ALG_HANDLE alg = nullptr;
  BCRYPT_HASH_HANDLE hash = nullptr;
  if (BCryptOpenAlgorithmProvider(&alg, BCRYPT_SHA256_ALGORITHM,
                                  nullptr, 0) < 0) return "";
  DWORD obj_len = 0, got = 0;
  BCryptGetProperty(alg, BCRYPT_OBJECT_LENGTH, (PUCHAR)&obj_len,
                    sizeof(obj_len), &got, 0);
  std::vector<UCHAR> obj(obj_len);
  std::string result;
  if (BCryptCreateHash(alg, &hash, obj.data(), obj_len, nullptr, 0, 0) >= 0) {
    std::vector<char> buf(1 << 16);
    bool ok = true;
    while (in) {
      in.read(buf.data(), buf.size());
      std::streamsize n = in.gcount();
      if (n > 0 && BCryptHashData(hash, (PUCHAR)buf.data(),
                                  (ULONG)n, 0) < 0) { ok = false; break; }
    }
    UCHAR digest[32];
    if (ok && BCryptFinishHash(hash, digest, 32, 0) >= 0) {
      char hex[65];
      for (int i = 0; i < 32; ++i)
        std::snprintf(hex + i * 2, 3, "%02x", digest[i]);
      result = hex;
    }
    BCryptDestroyHash(hash);
  }
  BCryptCloseAlgorithmProvider(alg, 0);
  return result;
}

inline Info Check(const std::string& manifest_url,
                  const std::string& current_override) {
  Info info;
  info.current = CurrentVersion(current_override);
  std::string body;
  std::string url = manifest_url.empty() ? kDefaultManifestUrl : manifest_url;
  if (url.rfind("https://", 0) == 0) {
    if (!HttpsGet(url, "", &body, nullptr, &info.error)) return info;
  } else {
    // Local manifest path: test-only route (hash-mismatch rejection).
    std::string p = url.rfind("file://", 0) == 0 ? url.substr(7) : url;
    std::ifstream in(p);
    if (!in) { info.error = "manifest-open"; return info; }
    std::stringstream ss; ss << in.rdbuf(); body = ss.str();
  }
  info.version = JsonString(body, "version");
  info.url = JsonString(body, "url");
  info.sha256 = JsonString(body, "sha256");
  info.size = JsonUInt(body, "size");
  std::string channel = JsonString(body, "channel");
  if (info.version.empty() || info.url.empty() ||
      info.sha256.size() != 64 || info.size == 0 ||
      (!channel.empty() && channel != "stable")) {
    info.error = "manifest-fields";
    return info;
  }
  info.ok = true;
  info.available = CompareVersion(info.version, info.current) > 0;
  return info;
}

// Download + verify + launch installer. Caller quits the browser
// after success; installer waits for exit, preserves User Data,
// rolls back on failure, relaunches.
inline bool DownloadVerifyLaunch(const Info& info, std::string* err,
                                 std::string* installer_path) {
  wchar_t temp[MAX_PATH] = {};
  GetTempPathW(MAX_PATH, temp);
  std::filesystem::path dir = std::filesystem::path(temp) / "ONYX-RUST-Update";
  std::error_code ec;
  std::filesystem::create_directories(dir, ec);
  std::filesystem::path dest =
      dir / ("OnyxRustSetup-" + info.version + ".exe");
  uint64_t bytes = 0;
  if (!HttpsGet(info.url, dest.string(), nullptr, &bytes, err)) return false;
  if (bytes != info.size) {
    *err = "size-mismatch got=" + std::to_string(bytes) +
           " want=" + std::to_string(info.size);
    std::filesystem::remove(dest, ec);
    return false;
  }
  std::string digest = Sha256FileHex(dest.string());
  if (digest != info.sha256) {
    *err = "sha256-mismatch";
    std::filesystem::remove(dest, ec);
    return false;
  }
  if (installer_path) *installer_path = dest.string();
  std::wstring cmd = L"\"" + dest.wstring() +
      L"\" --silent --wait-for-onyx-exit --launch-after-update";
  STARTUPINFOW si{}; si.cb = sizeof(si);
  PROCESS_INFORMATION pi{};
  std::vector<wchar_t> cmdbuf(cmd.begin(), cmd.end());
  cmdbuf.push_back(0);
  if (!CreateProcessW(nullptr, cmdbuf.data(), nullptr, nullptr, FALSE,
                      CREATE_NEW_PROCESS_GROUP, nullptr,
                      dir.wstring().c_str(), &si, &pi)) {
    *err = "launch-installer-" + std::to_string(GetLastError());
    return false;
  }
  CloseHandle(pi.hThread);
  CloseHandle(pi.hProcess);
  return true;
}
#else
inline std::string CurrentVersion(const std::string& o) {
  return o.empty() ? "0.1.0.0" : o;
}
inline Info Check(const std::string&, const std::string& o) {
  Info i; i.current = CurrentVersion(o); i.error = "windows-only"; return i;
}
inline bool DownloadVerifyLaunch(const Info&, std::string* err,
                                 std::string*) {
  *err = "windows-only"; return false;
}
#endif

}  // namespace onyx_update
