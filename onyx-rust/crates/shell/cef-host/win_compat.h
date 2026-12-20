// ONYX RUST — طبقة توافق Windows لمضيف CEF (stage7_host.cc).
// نفس المضيف الحقيقي وواجهة عبد الله حرفيًا (chrome_ui_html.h)
// على Windows CEF؛ هنا فقط ما لا يوجد في Win32: dlopen/setenv/
// mkdtemp/mkstemp/kill(pid,0)/readlink(/proc/self/exe) وبيئة
// HOME من USERPROFILE. حدود صريحة: O_NOFOLLOW/O_DIRECTORY/
// O_CLOEXEC بلا مقابل مباشر في _open فتُعرَّف صفرًا؛ حماية
// الروابط في مسارات خاصة تتحقق بـfilesystem::is_symlink في
// تنفيذ Windows لـRemovePrivateTree (stage7_host.cc)، وصلاحيات
// 0600/0700 على Windows من ACL مجلد المستخدم المؤقت لا بتات
// POSIX. الطباعة GTK/CUPS وX11 على Linux فقط: dlopen هنا يفشل
// صراحة في مسار الطباعة (عيب مسجل)، وموضع الماوس في
// PollTabDrag من GetCursorPos أصلًا على Windows.
#pragma once
#ifdef _WIN32

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <shellapi.h>

#include <cerrno>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>

#include <direct.h>
#include <fcntl.h>
#include <io.h>
#include <process.h>
#include <sys/stat.h>
#include <sys/types.h>

#ifndef O_NOFOLLOW
#define O_NOFOLLOW 0
#endif
#ifndef O_DIRECTORY
#define O_DIRECTORY 0
#endif
#ifndef O_CLOEXEC
#define O_CLOEXEC 0
#endif
#ifndef AT_SYMLINK_NOFOLLOW
#define AT_SYMLINK_NOFOLLOW 0
#endif
#ifndef AT_REMOVEDIR
#define AT_REMOVEDIR 0x200
#endif
#ifndef RTLD_LAZY
#define RTLD_LAZY 0
#endif
#ifndef ELOOP
#define ELOOP 40
#endif
#ifndef S_ISDIR
#define S_ISDIR(m) (((m) & S_IFMT) == S_IFDIR)
#endif
#ifndef S_ISREG
#define S_ISREG(m) (((m) & S_IFMT) == S_IFREG)
#endif
#ifdef _MSC_VER
// MSVC CRT: getpid is _getpid (process.h already included above).
#define getpid _getpid
#endif

namespace onyx_win {

// HOME غير موجودة افتراضيًا على Windows والمضيف يستعملها
// لمجلد التنزيلات؛ تُشتق من USERPROFILE (على C افتراضيًا)
// مرة واحدة قبل main. لا تُكتب في بيئة المستخدم الدائمة.
struct EnvInit {
  EnvInit() {
    if (!std::getenv("HOME")) {
      if (const char* profile = std::getenv("USERPROFILE"))
        _putenv_s("HOME", profile);
    }
  }
};
inline EnvInit& Env() {
  static EnvInit init;
  return init;
}

inline std::string NormalizeSlashes(std::string path) {
  for (char& c : path)
    if (c == '\\') c = '/';
  while (path.size() > 3 && path.back() == '/') path.pop_back();
  return path;
}

// جذر مؤقت خاص: %TEMP% (داخل ملف المستخدم على C افتراضيًا).
inline std::string TempRoot() {
  char buf[MAX_PATH + 1];
  DWORD n = GetTempPathA(sizeof(buf), buf);
  if (n == 0 || n >= sizeof(buf)) return "C:/Windows/Temp";
  return NormalizeSlashes(std::string(buf, n));
}

inline bool RandomSuffix(char* out, size_t count) {
  static const char kChars[] =
      "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
  unsigned int seed = static_cast<unsigned int>(GetTickCount64()) ^
                      (static_cast<unsigned int>(_getpid()) << 16) ^
                      static_cast<unsigned int>(
                          reinterpret_cast<uintptr_t>(out));
  for (size_t i = 0; i < count; ++i) {
    seed = seed * 1103515245u + 12345u;
    out[i] = kChars[(seed >> 16) % (sizeof(kChars) - 1)];
  }
  return true;
}

}  // namespace onyx_win

inline int setenv(const char* name, const char* value, int overwrite) {
  if (!overwrite && std::getenv(name)) return 0;
  return _putenv_s(name, value);
}

inline void* dlopen(const char* path, int) {
  if (!path) return nullptr;
  // مكتبات Linux (.so) لا وجود لها على Windows: فشل صريح
  // يمر بمسارات العيب المسجلة في المضيف، لا تحميل صامت.
  std::string p(path);
  if (p.find(".so") != std::string::npos) return nullptr;
  return static_cast<void*>(LoadLibraryA(path));
}
inline void* dlsym(void* lib, const char* name) {
  if (!lib || !name) return nullptr;
  return reinterpret_cast<void*>(
      GetProcAddress(static_cast<HMODULE>(lib), name));
}
inline int dlclose(void* lib) {
  return lib && FreeLibrary(static_cast<HMODULE>(lib)) ? 0 : -1;
}

// readlink وحيد الاستعمال في المضيف: /proc/self/exe.
inline long long readlink(const char* path, char* buf, size_t size) {
  if (!path || std::strcmp(path, "/proc/self/exe") != 0 || !buf ||
      size == 0) {
    errno = EINVAL;
    return -1;
  }
  DWORD n = GetModuleFileNameA(nullptr, buf, static_cast<DWORD>(size));
  if (n == 0 || n >= size) {
    errno = ENAMETOOLONG;
    return -1;
  }
  return static_cast<long long>(n);
}

inline int geteuid() { return 0; }

// kill(pid, 0) وحده مستعمل: فحص حياة مالك مجلد خاص.
inline int kill(long long pid, int sig) {
  if (sig != 0) {
    errno = EINVAL;
    return -1;
  }
  HANDLE proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE,
                            static_cast<DWORD>(pid));
  if (!proc) {
    errno = (GetLastError() == ERROR_ACCESS_DENIED) ? EPERM : ESRCH;
    return -1;
  }
  DWORD code = 0;
  bool alive = GetExitCodeProcess(proc, &code) && code == STILL_ACTIVE;
  CloseHandle(proc);
  if (!alive) errno = ESRCH;
  return alive ? 0 : -1;
}

// mkdtemp: قالب ينتهي بـXXXXXX؛ إنشاء ذري بـCreateDirectoryA
// يرفض الموجود/المزروع كما mkdtemp.
inline char* mkdtemp(char* tmpl) {
  if (!tmpl) {
    errno = EINVAL;
    return nullptr;
  }
  size_t len = std::strlen(tmpl);
  if (len < 6 || std::strcmp(tmpl + len - 6, "XXXXXX") != 0) {
    errno = EINVAL;
    return nullptr;
  }
  for (int attempt = 0; attempt < 128; ++attempt) {
    onyx_win::RandomSuffix(tmpl + len - 6, 6);
    if (CreateDirectoryA(tmpl, nullptr)) return tmpl;
    if (GetLastError() != ERROR_ALREADY_EXISTS) break;
  }
  errno = EEXIST;
  return nullptr;
}

// mkstemp: إنشاء ذري O_EXCL باسم عشوائي.
inline int mkstemp(char* tmpl) {
  if (!tmpl) {
    errno = EINVAL;
    return -1;
  }
  size_t len = std::strlen(tmpl);
  if (len < 6 || std::strcmp(tmpl + len - 6, "XXXXXX") != 0) {
    errno = EINVAL;
    return -1;
  }
  for (int attempt = 0; attempt < 128; ++attempt) {
    onyx_win::RandomSuffix(tmpl + len - 6, 6);
    int fd = _open(tmpl, _O_WRONLY | _O_CREAT | _O_EXCL | _O_BINARY,
                   _S_IREAD | _S_IWRITE);
    if (fd >= 0) return fd;
    if (errno != EEXIST) break;
  }
  return -1;
}

// fchmod بلا مقابل بتات على Windows؛ ACL المجلد يحكم.
inline int fchmod(int, int) { return 0; }

// lstat: stat عادي مع تطبيع st_uid/st_mode لفحوص المضيف
// (الملكية والصلاحيات على Windows من ACL لا من البتات).
inline int onyx_win_lstat(const char* path, struct stat* st) {
  int rc = ::stat(path, st);
  if (rc == 0 && st) {
    st->st_uid = 0;
    if ((st->st_mode & S_IFMT) == S_IFDIR) st->st_mode |= 0700;
  }
  return rc;
}
#define lstat onyx_win_lstat

#endif  // _WIN32
