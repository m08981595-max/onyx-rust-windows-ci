// PINPR-02/03: محلل JSON لمسار تفضيل pin ودلالة نية
// pin، مستخرج من stage7_extensions.h كما هو ليُختبر
// وحدويًا وحده (test-pinpr-json-unit.cc) بنفس المصفوفة
// المشتركة مع Rust، فلا نسخة مجس مستخرجة يدويًا
// تتباعد عن المشحون. المضيف يضمّنه عبر
// stage7_extensions.h.
#pragma once

#include <cerrno>
#include <charconv>
#include <cstdio>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>
#include <atomic>
#include <chrono>
#include <cmath>
#include <filesystem>
#include <fstream>
#include <map>
#include <random>
#include <set>
#include <sstream>
#include <string>
#include <utility>
#include <vector>

namespace onyx_ext {

inline std::string ReadFile(const std::filesystem::path& p) {
  std::ifstream in(p, std::ios::binary);
  std::ostringstream ss;
  ss << in.rdbuf();
  return ss.str();
}

// PINPRRRR-01: دلالة خطأ نظام ملفات واحدة معلنة في
// الطرفين (مرآة read_classified في
// extensions_stage5.rs حرفيًا بمصفوفة أخطاء مشتركة):
// غياب حقيقي وحده مقروء غائب — ENOENT فقط، ويشمل
// رابطًا مكسورًا هدفه غائب — وكل خطأ آخر غير مقروء:
// حلقة رابط ELOOP، وENOTDIR (Default ملف/حلقة)،
// وEACCES، ومجلد مكان الملف EISDIR عند القراءة. كان
// exists(path, ec) يرجع false عند ELOOP/ENOTDIR
// فيعامل الملف غيابًا {} مقروءًا ويكتب puzzle نية
// فوق سجل يرفضه التبويب.
enum class ClassifiedRead { kAbsent, kPresent, kUnreadable };
inline ClassifiedRead ReadClassifiedFile(const std::string& path,
                                         std::string* out) {
  // ملف خاص (FIFO/socket/device) أو مجلد غير مقروء
  // بلا تعليق: فتح غير حاجب ثم فحص النوع من المقبض
  // نفسه فلا سباق استبدال يعلّق القراءة (مرآة
  // read_classified في Rust).
  errno = 0;
  int fd = ::open(path.c_str(), O_RDONLY | O_NONBLOCK | O_CLOEXEC);
  if (fd < 0) {
    return errno == ENOENT ? ClassifiedRead::kAbsent
                           : ClassifiedRead::kUnreadable;
  }
  struct stat st {};
  if (::fstat(fd, &st) != 0 || !S_ISREG(st.st_mode)) {
    ::close(fd);
    return ClassifiedRead::kUnreadable;
  }
  std::string bytes;
  char buf[8192];
  while (true) {
    errno = 0;
    ssize_t n = ::read(fd, buf, sizeof(buf));
    if (n > 0) {
      bytes.append(buf, static_cast<size_t>(n));
      continue;
    }
    if (n == 0) break;
    if (errno == EINTR) continue;
    ::close(fd);
    return ClassifiedRead::kUnreadable;
  }
  ::close(fd);
  if (out) *out = std::move(bytes);
  return ClassifiedRead::kPresent;
}
// ملف pin/تفضيلات مقروء التصنيف: غائب ENOENT أو
// حاضر قابل للقراءة؛ غيره غير مقروء.
inline bool ClassifiedFileReadable(const std::string& path) {
  std::string bytes;
  return ReadClassifiedFile(path, &bytes) !=
         ClassifiedRead::kUnreadable;
}
// ملفا pin معًا (مرآة pin_files_unreadable في Rust).
inline bool PinFilesReadable(const std::string& profile) {
  return ClassifiedFileReadable(profile +
                                "/extensions-pinned.txt") &&
         ClassifiedFileReadable(
             profile + "/extensions-pin-pending.txt");
}

// PINPRRRRR-01: كتابة ذرية واحدة الدلالة في الطرفين
// (مرآة write_atomic_bytes في extensions_stage5.rs):
// مؤقت حصري O_EXCL باسم فريد في مجلد الهدف نفسه —
// فلا يُتبع رابط alias مزروع على اسم مؤقت متوقع ولا
// يُدهس ملف قائم — ثم rename يستبدل مدخل الهدف نفسه
// فلا يُتبع رابط صالح (symlink) إلى ملف آخر ولا
// يشارك hardlink محتواه. كان المضيف يكتب بـofstream
// trunc فيتبع pending رابطًا صالحًا إلى Preferences
// فيفسدها منتصف الجلسة وتضيع نية الفكّ، بينما Rust
// يستبدل الرابط ذريًا ويحفظ الهدف. صلاحيات الهدف
// القائم تُحفظ على الملف الجديد، والغياب 0600.
// PINPRRRRRR-01: الحفظ بحد أدنى للمالك 0600
// (mode|0600) في الطرفين: alias إلى هدف مملوك
// لغيرنا مقروء عبر other بصلاحيات 0044 كان يُجسَّد
// ملفًا مملوكًا لنا 0044 غير مقروء لمالكه فتضيع
// نية الفكّ برفض لاحق من صنعنا. بتّا المالك وحدهما
// يُرفعان؛ صلاحيات المجموعة/other لا تُوسَّع عما
// كانت (0644/0600/0640 تبقى كما هي حرفيًا).
inline bool WriteFileAtomic(const std::string& path,
                            const std::string& bytes) {
  std::filesystem::path dest(path);
  std::filesystem::path parent = dest.parent_path();
  if (parent.empty()) parent = ".";
  std::error_code ec;
  std::filesystem::create_directories(parent, ec);
  mode_t mode = 0600;
  struct stat st {};
  if (::stat(path.c_str(), &st) == 0 && S_ISREG(st.st_mode))
    mode = (st.st_mode & 0777) | 0600;
  static std::atomic<unsigned long long> counter{0};
  int fd = -1;
  std::string tmp;
  for (int attempt = 0; attempt < 100 && fd < 0; ++attempt) {
    std::random_device rng;
    unsigned long long salt =
        (static_cast<unsigned long long>(rng()) << 32) ^ rng();
    tmp = (parent / (".onyx-tmp-" +
                     std::to_string(static_cast<long long>(::getpid())) +
                     "-" +
                     std::to_string(counter.fetch_add(1)) + "-" +
                     std::to_string(salt)))
              .string();
    errno = 0;
    fd = ::open(tmp.c_str(),
                O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
    if (fd < 0 && errno != EEXIST) return false;
  }
  if (fd < 0) return false;
  auto fail = [&]() {
    ::close(fd);
    ::unlink(tmp.c_str());
    return false;
  };
  if (::fchmod(fd, mode) != 0) return fail();
  size_t written = 0;
  while (written < bytes.size()) {
    errno = 0;
    ssize_t n = ::write(fd, bytes.data() + written,
                        bytes.size() - written);
    if (n > 0) {
      written += static_cast<size_t>(n);
      continue;
    }
    if (n < 0 && errno == EINTR) continue;
    return fail();
  }
  if (::fsync(fd) != 0) return fail();
  if (::close(fd) != 0) {
    ::unlink(tmp.c_str());
    return false;
  }
  if (::rename(tmp.c_str(), path.c_str()) != 0) {
    ::unlink(tmp.c_str());
    return false;
  }
  // مزامنة مجلد الأب أفضل جهد: rename نجح والنية
  // وصلت، ففشلها لا يحوّل النجاح رفضًا كاذبًا.
  int dfd = ::open(parent.string().c_str(),
                   O_RDONLY | O_DIRECTORY | O_CLOEXEC);
  if (dfd >= 0) {
    ::fsync(dfd);
    ::close(dfd);
  }
  return true;
}
inline bool WriteSegments(
    const std::string& path,
    const std::vector<std::string>& segments) {
  std::string bytes;
  for (auto& segment : segments) bytes += segment;
  return WriteFileAtomic(path, bytes);
}

// PINPRRRRR-01: تجسيد alias ملف pin/تفضيلات: رابط
// صالح إلى ملف آخر أو hardlink مشترك يُستبدل بملف
// عادي بنفس البايتات حرفيًا قبل أن يقرأه سطح أو
// يكتبه Chromium من تحتنا، فيبقى الهدف ببايتاته
// ولا تضيع نية ولا يفسد ملف آخر. رابط مكسور/حلقة/
// مجلد/FIFO لا يُجسَّد: دلالته المصنّفة (غائب مقروء
// أو غير مقروء رافض) باقية كما PINPRRRR-01، فلا
// يتحول غياب إلى ملف فارغ غير مقروء. التجسيد عبر
// WriteFileAtomic فيرث حد المالك 0600
// (PINPRRRRRR-01). مرآة materialize_alias_file
// في Rust.
enum class AliasMaterialize { kNoAlias, kMaterialized, kFailed };
inline AliasMaterialize MaterializeAliasFile(
    const std::string& path) {
  struct stat lst {};
  if (::lstat(path.c_str(), &lst) != 0) return AliasMaterialize::kNoAlias;
  bool alias = S_ISLNK(lst.st_mode) ||
               (S_ISREG(lst.st_mode) && lst.st_nlink > 1);
  if (!alias) return AliasMaterialize::kNoAlias;
  std::string bytes;
  if (ReadClassifiedFile(path, &bytes) != ClassifiedRead::kPresent)
    return AliasMaterialize::kNoAlias;
  return WriteFileAtomic(path, bytes)
             ? AliasMaterialize::kMaterialized
             : AliasMaterialize::kFailed;
}
// الملفات الأربعة معًا: Preferences وSecure وlegacy
// وpending؛ أي alias بين أيٍّ منها وبين ملف آخر
// يُجسَّد قبل التبديل/المزامنة الحية.
inline int MaterializePinAliases(const std::string& profile) {
  int done = 0;
  for (const std::string& path :
       {profile + "/Default/Preferences",
        profile + "/Default/Secure Preferences",
        profile + "/extensions-pinned.txt",
        profile + "/extensions-pin-pending.txt"})
    if (MaterializeAliasFile(path) ==
        AliasMaterialize::kMaterialized)
      ++done;
  return done;
}

inline bool IsExtId(const std::string& id) {
  if (id.size() != 32) return false;
  for (char c : id)
    if (c < 'a' || c > 'p') return false;
  return true;
}

struct PinPending {
  std::string id;
  bool pinned = false;
  bool applied = false;
  // ختم زمن التطبيق الحي بالملي ثانية؛ -1 صيغة قديمة
  // بلا ختم (تاريخي صرف لا يُفرض أبدًا، PINP-02).
  long long applied_at_ms = -1;
};
inline bool ParsePinPending(const std::string& line, PinPending* out) {
  std::vector<std::string> f;
  size_t start = 0;
  while (true) {
    size_t t = line.find('\t', start);
    if (t == std::string::npos) {
      f.push_back(line.substr(start));
      break;
    }
    f.push_back(line.substr(start, t - start));
    start = t + 1;
  }
  if ((f.size() != 2 && f.size() != 3 && f.size() != 4) ||
      !IsExtId(f[0]) || (f[1] != "0" && f[1] != "1") ||
      (f.size() >= 3 && f[2] != "applied"))
    return false;
  long long applied_at_ms = -1;
  if (f.size() == 4) {
    if (f[3].empty() ||
        f[3].find_first_not_of("0123456789") != std::string::npos)
      return false;
    try {
      applied_at_ms = std::stoll(f[3]);
    } catch (...) {
      return false;
    }
  }
  *out = {f[0], f[1] == "1", f.size() >= 3, applied_at_ms};
  return true;
}
inline long long NowMs() {
  return std::chrono::duration_cast<std::chrono::milliseconds>(
             std::chrono::system_clock::now().time_since_epoch())
      .count();
}
inline long long PrefsMtimeMs(const std::string& profile) {
  std::error_code ec;
  auto ftime = std::filesystem::last_write_time(
      profile + "/Default/Preferences", ec);
  if (ec) return 0;
  auto sctp = std::chrono::clock_cast<std::chrono::system_clock>(ftime);
  return std::chrono::duration_cast<std::chrono::milliseconds>(
             sctp.time_since_epoch())
      .count();
}
// PINPR-03: هامش انحراف ساعة معلن واحد بين المضيف
// وRust (PIN_APPLIED_FUTURE_TOLERANCE_MS): ختم applied
// أبعد من الآن بهذا الهامش تاريخي لا يُفرض، فلا يغلب
// تغييرًا أصليًا أحدث بختم مستقبلي بعيد.
inline constexpr long long kPinAppliedFutureToleranceMs = 120000;
// PINP-02 + PINPR-03: applied بختم فعّال فقط ما دام
// ملف التفضيل لم يتجاوز ختمه وختمه داخل هامش انحراف
// الساعة؛ بلا ختم تاريخي لا يحرّك شيئًا. المعلقة
// دائمًا فعّالة، والتطبيق الحي غير الملتزم داخل
// الهامش يبقى فعّالًا.
inline bool PinPendingEffective(const PinPending& pending,
                                long long prefs_mtime_ms,
                                long long now_ms) {
  if (!pending.applied) return true;
  return pending.applied_at_ms >= 0 &&
         prefs_mtime_ms <= pending.applied_at_ms &&
         pending.applied_at_ms <=
             now_ms + kPinAppliedFutureToleranceMs;
}
inline bool PinPendingEffective(const PinPending& pending,
                                long long prefs_mtime_ms) {
  return PinPendingEffective(pending, prefs_mtime_ms, NowMs());
}

// PINP-01 + PINPR-02: قراءة تفضيل pin بمسار JSON
// الحقيقي extensions.toolbar.pinned_extensions بمحلل
// JSON كامل التحقق، لا بحثًا نصيًا عن أول ظهور للاسم:
// decoy قبل المسار أو بعده أو داخل كائنات/نصوص أخرى
// لا يؤثر، وفساد أي موضع في المستند = غير مقروء.
// دلالة موحدة مع Rust (serde) بمصفوفة مشتركة:
// آخر مفتاح مكرر يغلب في كل مستوى (وسيطًا كان أو
// أخيرًا)، وUTF-8 الفاسد والبديل الوحيد \ud800
// مرفوضان، والعمق فوق الحد المعلن الواحد مرفوض.
inline constexpr int kJsonMaxDepth = 100;
struct JsonPathResult {
  bool valid = false;
  bool found = false;
  bool is_object = false;
  bool is_string_array = false;
  bool is_number = false;
  long long number = 0;
  std::vector<std::string> strings;
};
struct JsonCursor {
  const std::string& s;
  size_t i = 0;
  bool ok = true;
  explicit JsonCursor(const std::string& text) : s(text) {}
  void SkipWs() {
    while (i < s.size() &&
           (s[i] == ' ' || s[i] == '\t' || s[i] == '\n' || s[i] == '\r'))
      ++i;
  }
  bool Consume(char c) {
    SkipWs();
    if (i < s.size() && s[i] == c) {
      ++i;
      return true;
    }
    ok = false;
    return false;
  }
  static void AppendUtf8(std::string* out, unsigned cp) {
    if (cp < 0x80) {
      *out += static_cast<char>(cp);
    } else if (cp < 0x800) {
      *out += static_cast<char>(0xC0 | (cp >> 6));
      *out += static_cast<char>(0x80 | (cp & 0x3F));
    } else if (cp < 0x10000) {
      *out += static_cast<char>(0xE0 | (cp >> 12));
      *out += static_cast<char>(0x80 | ((cp >> 6) & 0x3F));
      *out += static_cast<char>(0x80 | (cp & 0x3F));
    } else {
      *out += static_cast<char>(0xF0 | (cp >> 18));
      *out += static_cast<char>(0x80 | ((cp >> 12) & 0x3F));
      *out += static_cast<char>(0x80 | ((cp >> 6) & 0x3F));
      *out += static_cast<char>(0x80 | (cp & 0x3F));
    }
  }
  bool ParseHex4(unsigned* out) {
    if (i + 4 > s.size()) {
      ok = false;
      return false;
    }
    unsigned v = 0;
    for (int k = 0; k < 4; ++k) {
      char c = s[i++];
      v <<= 4;
      if (c >= '0' && c <= '9') v += static_cast<unsigned>(c - '0');
      else if (c >= 'a' && c <= 'f') v += static_cast<unsigned>(c - 'a' + 10);
      else if (c >= 'A' && c <= 'F') v += static_cast<unsigned>(c - 'A' + 10);
      else {
        ok = false;
        return false;
      }
    }
    *out = v;
    return true;
  }
  bool ParseString(std::string* out) {
    SkipWs();
    if (i >= s.size() || s[i] != '"') {
      ok = false;
      return false;
    }
    ++i;
    std::string value;
    while (i < s.size()) {
      unsigned char c = static_cast<unsigned char>(s[i++]);
      if (c == '"') {
        if (out) *out = value;
        return true;
      }
      if (c < 0x20) {
        ok = false;
        return false;
      }
      if (c != '\\') {
        if (c < 0x80) {
          value += static_cast<char>(c);
          continue;
        }
        // PINPR-02: UTF-8 خام يُتحقق كاملًا كما
        // read_to_string في Rust: تتابع مقطوع/زائد
        // الطول (overlong)/بديل مشفر CESU/فوق
        // U+10FFFF = غير مقروء، لا بايتات تُنسخ عمياء.
        int extra = (c & 0xE0) == 0xC0   ? 1
                    : (c & 0xF0) == 0xE0 ? 2
                    : (c & 0xF8) == 0xF0 ? 3
                                         : -1;
        if (extra < 0 || i + static_cast<size_t>(extra) > s.size()) {
          ok = false;
          return false;
        }
        unsigned cp = c & (extra == 1 ? 0x1F : extra == 2 ? 0x0F : 0x07);
        for (int k = 0; k < extra; ++k) {
          unsigned char cc = static_cast<unsigned char>(s[i + k]);
          if ((cc & 0xC0) != 0x80) {
            ok = false;
            return false;
          }
          cp = (cp << 6) | (cc & 0x3F);
        }
        unsigned min_cp = extra == 1 ? 0x80 : extra == 2 ? 0x800 : 0x10000;
        if (cp < min_cp || cp > 0x10FFFF ||
            (cp >= 0xD800 && cp <= 0xDFFF)) {
          ok = false;
          return false;
        }
        value += static_cast<char>(c);
        for (int k = 0; k < extra; ++k) value += s[i++];
        continue;
      }
      if (i >= s.size()) break;
      char e = s[i++];
      switch (e) {
        case '"': value += '"'; break;
        case '\\': value += '\\'; break;
        case '/': value += '/'; break;
        case 'b': value += '\b'; break;
        case 'f': value += '\f'; break;
        case 'n': value += '\n'; break;
        case 'r': value += '\r'; break;
        case 't': value += '\t'; break;
        case 'u': {
          unsigned cp = 0;
          if (!ParseHex4(&cp)) return false;
          // PINPR-02: بديل وحيد (عالٍ بلا منخفض يليه
          // أو منخفض وحده) مرفوض كما serde، لا يُرمَّز
          // CESU صامتًا.
          if (cp >= 0xDC00 && cp <= 0xDFFF) {
            ok = false;
            return false;
          }
          if (cp >= 0xD800 && cp <= 0xDBFF) {
            if (i + 6 > s.size() || s[i] != '\\' || s[i + 1] != 'u') {
              ok = false;
              return false;
            }
            i += 2;
            unsigned lo = 0;
            if (!ParseHex4(&lo) || lo < 0xDC00 || lo > 0xDFFF) {
              ok = false;
              return false;
            }
            cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
          }
          AppendUtf8(&value, cp);
          break;
        }
        default:
          ok = false;
          return false;
      }
    }
    ok = false;
    return false;
  }
  bool SkipLiteral(const char* literal) {
    size_t n = std::string(literal).size();
    if (s.compare(i, n, literal) != 0) {
      ok = false;
      return false;
    }
    i += n;
    return true;
  }
  bool SkipNumber() {
    size_t start = i;
    if (i < s.size() && s[i] == '-') ++i;
    if (i >= s.size() || s[i] < '0' || s[i] > '9') {
      ok = false;
      return false;
    }
    if (s[i] == '0') {
      ++i;
    } else {
      while (i < s.size() && s[i] >= '0' && s[i] <= '9') ++i;
    }
    if (i < s.size() && s[i] == '.') {
      ++i;
      if (i >= s.size() || s[i] < '0' || s[i] > '9') {
        ok = false;
        return false;
      }
      while (i < s.size() && s[i] >= '0' && s[i] <= '9') ++i;
    }
    if (i < s.size() && (s[i] == 'e' || s[i] == 'E')) {
      ++i;
      if (i < s.size() && (s[i] == '+' || s[i] == '-')) ++i;
      if (i >= s.size() || s[i] < '0' || s[i] > '9') {
        ok = false;
        return false;
      }
      while (i < s.size() && s[i] >= '0' && s[i] <= '9') ++i;
    }
    if (i <= start || !NumberTokenFinite(s.substr(start, i - start))) {
      ok = false;
      return false;
    }
    return true;
  }
  // PINPRR-01: قبول الرقم كما serde_json 1.0.157
  // (بلا float_roundtrip، كما Cargo.lock) حرفيًا لا
  // تقريبًا: significand u64 يُقتطع عند الفيض
  // والباقي أسّ، وf64_from_parts بجدول POW10 نفسه
  // (من serde_json، MIT/Apache-2.0) ضربًا/قسمة،
  // فحدود مثل 1.7976931348623158e308 مرفوضة و
  // 1.79769313486231579e308 مقبولة في الطرفين كما
  // أثبتت المصفوفة المشتركة، و0e999 والفيض السفلي
  // مقبولان. الرمز هنا سليم الصياغة أصلًا من المسح.
  static bool NumberTokenFinite(const std::string& token) {
    static const double kPow10[309] = {1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22, 1e23, 1e24, 1e25, 1e26, 1e27, 1e28, 1e29, 1e30, 1e31, 1e32, 1e33, 1e34, 1e35, 1e36, 1e37, 1e38, 1e39, 1e40, 1e41, 1e42, 1e43, 1e44, 1e45, 1e46, 1e47, 1e48, 1e49, 1e50, 1e51, 1e52, 1e53, 1e54, 1e55, 1e56, 1e57, 1e58, 1e59, 1e60, 1e61, 1e62, 1e63, 1e64, 1e65, 1e66, 1e67, 1e68, 1e69, 1e70, 1e71, 1e72, 1e73, 1e74, 1e75, 1e76, 1e77, 1e78, 1e79, 1e80, 1e81, 1e82, 1e83, 1e84, 1e85, 1e86, 1e87, 1e88, 1e89, 1e90, 1e91, 1e92, 1e93, 1e94, 1e95, 1e96, 1e97, 1e98, 1e99, 1e100, 1e101, 1e102, 1e103, 1e104, 1e105, 1e106, 1e107, 1e108, 1e109, 1e110, 1e111, 1e112, 1e113, 1e114, 1e115, 1e116, 1e117, 1e118, 1e119, 1e120, 1e121, 1e122, 1e123, 1e124, 1e125, 1e126, 1e127, 1e128, 1e129, 1e130, 1e131, 1e132, 1e133, 1e134, 1e135, 1e136, 1e137, 1e138, 1e139, 1e140, 1e141, 1e142, 1e143, 1e144, 1e145, 1e146, 1e147, 1e148, 1e149, 1e150, 1e151, 1e152, 1e153, 1e154, 1e155, 1e156, 1e157, 1e158, 1e159, 1e160, 1e161, 1e162, 1e163, 1e164, 1e165, 1e166, 1e167, 1e168, 1e169, 1e170, 1e171, 1e172, 1e173, 1e174, 1e175, 1e176, 1e177, 1e178, 1e179, 1e180, 1e181, 1e182, 1e183, 1e184, 1e185, 1e186, 1e187, 1e188, 1e189, 1e190, 1e191, 1e192, 1e193, 1e194, 1e195, 1e196, 1e197, 1e198, 1e199, 1e200, 1e201, 1e202, 1e203, 1e204, 1e205, 1e206, 1e207, 1e208, 1e209, 1e210, 1e211, 1e212, 1e213, 1e214, 1e215, 1e216, 1e217, 1e218, 1e219, 1e220, 1e221, 1e222, 1e223, 1e224, 1e225, 1e226, 1e227, 1e228, 1e229, 1e230, 1e231, 1e232, 1e233, 1e234, 1e235, 1e236, 1e237, 1e238, 1e239, 1e240, 1e241, 1e242, 1e243, 1e244, 1e245, 1e246, 1e247, 1e248, 1e249, 1e250, 1e251, 1e252, 1e253, 1e254, 1e255, 1e256, 1e257, 1e258, 1e259, 1e260, 1e261, 1e262, 1e263, 1e264, 1e265, 1e266, 1e267, 1e268, 1e269, 1e270, 1e271, 1e272, 1e273, 1e274, 1e275, 1e276, 1e277, 1e278, 1e279, 1e280, 1e281, 1e282, 1e283, 1e284, 1e285, 1e286, 1e287, 1e288, 1e289, 1e290, 1e291, 1e292, 1e293, 1e294, 1e295, 1e296, 1e297, 1e298, 1e299, 1e300, 1e301, 1e302, 1e303, 1e304, 1e305, 1e306, 1e307, 1e308};
    auto f64_from_parts = [](unsigned long long significand,
                             long long exponent) {
      double f = static_cast<double>(significand);
      while (true) {
        long long a = exponent < 0 ? -exponent : exponent;
        if (a < 309) {
          if (exponent >= 0) {
            f *= kPow10[a];
            return std::isfinite(f);
          }
          f /= kPow10[a];
          return true;
        }
        if (f == 0.0) return true;
        if (exponent >= 0) return false;
        f /= 1e308;
        exponent += 308;
      }
    };
    size_t i = (!token.empty() && token[0] == '-') ? 1 : 0;
    unsigned long long significand = 0;
    long long exponent_before_decimal = 0;
    if (i < token.size() && token[i] == '0') {
      ++i;
    } else {
      bool long_integer = false;
      for (; i < token.size() && token[i] >= '0' && token[i] <= '9';
           ++i) {
        unsigned digit = static_cast<unsigned>(token[i] - '0');
        if (long_integer) {
          ++exponent_before_decimal;
          continue;
        }
        if (significand > (18446744073709551615ULL - digit) / 10) {
          long_integer = true;
          ++exponent_before_decimal;
          continue;
        }
        significand = significand * 10 + digit;
      }
    }
    long long exponent = exponent_before_decimal;
    if (i < token.size() && token[i] == '.') {
      ++i;
      long long exponent_after_decimal = 0;
      bool overflowed = false;
      for (; i < token.size() && token[i] >= '0' && token[i] <= '9';
           ++i) {
        if (overflowed) continue;  // بقية الأرقام تُهمل كserde
        unsigned digit = static_cast<unsigned>(token[i] - '0');
        if (significand > (18446744073709551615ULL - digit) / 10) {
          overflowed = true;
          continue;
        }
        significand = significand * 10 + digit;
        --exponent_after_decimal;
      }
      exponent = exponent_before_decimal + exponent_after_decimal;
    }
    if (i < token.size() && (token[i] == 'e' || token[i] == 'E')) {
      ++i;
      bool positive_exp = true;
      if (i < token.size() && (token[i] == '+' || token[i] == '-')) {
        positive_exp = token[i] == '+';
        ++i;
      }
      long long exp = 0;
      for (; i < token.size() && token[i] >= '0' && token[i] <= '9';
           ++i) {
        long long digit = token[i] - '0';
        if (exp > (2147483647LL - digit) / 10) {
          // parse_exponent_overflow في serde.
          return significand == 0 || !positive_exp;
        }
        exp = exp * 10 + digit;
      }
      exponent = positive_exp ? exponent + exp : exponent - exp;
      return f64_from_parts(significand, exponent);
    }
    if (token.find('.') != std::string::npos ||
        exponent_before_decimal > 0)
      return f64_from_parts(significand, exponent);
    return true;  // صحيح داخل u64 كما serde
  }
  // تخطي قيمة مع تحقق بنيتها كاملة. depth مؤشر مستوى
  // التداخل (الجذر 0) فالحاوية عنده هي رقم depth+1؛
  // فوق kJsonMaxDepth حاوية مرفوض كما Rust (PINPR-02).
  bool SkipValue(int depth) {
    SkipWs();
    if (i >= s.size()) {
      ok = false;
      return false;
    }
    char c = s[i];
    if ((c == '{' || c == '[') && depth >= kJsonMaxDepth) {
      ok = false;
      return false;
    }
    if (c == '"') return ParseString(nullptr);
    if (c == '{') {
      ++i;
      SkipWs();
      if (i < s.size() && s[i] == '}') {
        ++i;
        return true;
      }
      while (true) {
        if (!ParseString(nullptr) || !Consume(':') ||
            !SkipValue(depth + 1))
          return false;
        SkipWs();
        if (i < s.size() && s[i] == ',') {
          ++i;
          continue;
        }
        return Consume('}');
      }
    }
    if (c == '[') {
      ++i;
      SkipWs();
      if (i < s.size() && s[i] == ']') {
        ++i;
        return true;
      }
      while (true) {
        if (!SkipValue(depth + 1)) return false;
        SkipWs();
        if (i < s.size() && s[i] == ',') {
          ++i;
          continue;
        }
        return Consume(']');
      }
    }
    if (c == 't') return SkipLiteral("true");
    if (c == 'f') return SkipLiteral("false");
    if (c == 'n') return SkipLiteral("null");
    return SkipNumber();
  }
  // قيمة عند مسار متبقٍّ: عند فراغه تُلتقط، وإلا
  // يُنزل في الكائن بمفتاحه الأول وحده.
  bool ParseAtPath(const std::vector<std::string>& path, size_t at,
                   JsonPathResult* result, int depth) {
    SkipWs();
    if (at >= path.size()) {
      result->found = true;
      result->is_object = i < s.size() && s[i] == '{';
      result->is_string_array = false;
      result->is_number = false;
      result->number = 0;
      result->strings.clear();
      if (i < s.size() && (s[i] == '{' || s[i] == '[') &&
          depth >= kJsonMaxDepth) {
        ok = false;
        return false;
      }
      if (i < s.size() && (s[i] == '-' ||
                           (s[i] >= '0' && s[i] <= '9'))) {
        size_t start = i;
        if (!SkipNumber()) return false;
        try {
          result->number = std::stoll(s.substr(start, i - start));
          result->is_number = true;
        } catch (...) {
          result->is_number = false;
        }
        return true;
      }
      if (i < s.size() && s[i] == '[') {
        // قائمة نصوص؟ تُقرأ عناصرها ويُتحقق من كلها.
        ++i;
        SkipWs();
        bool all_strings = true;
        std::vector<std::string> values;
        if (i < s.size() && s[i] == ']') {
          ++i;
        } else {
          while (true) {
            SkipWs();
            if (i < s.size() && s[i] == '"') {
              std::string value;
              if (!ParseString(&value)) return false;
              values.push_back(value);
            } else {
              all_strings = false;
              if (!SkipValue(depth + 1)) return false;
            }
            SkipWs();
            if (i < s.size() && s[i] == ',') {
              ++i;
              continue;
            }
            if (!Consume(']')) return false;
            break;
          }
        }
        result->is_string_array = all_strings;
        result->strings = values;
        return true;
      }
      return SkipValue(depth);
    }
    if (i >= s.size() || s[i] != '{') return SkipValue(depth);
    if (depth >= kJsonMaxDepth) {
      ok = false;
      return false;
    }
    ++i;
    SkipWs();
    if (i < s.size() && s[i] == '}') {
      ++i;
      return true;
    }
    while (true) {
      std::string key;
      if (!ParseString(&key) || !Consume(':')) return false;
      if (key == path[at]) {
        // PINPR-02: مفتاح وسيط مكرر آخره يغلب كـserde؛
        // تصفير النتيجة قبل النزول فلا تبقى قائمة
        // الأول إن خلا الأخير من pin أو لم يكن كائنًا.
        *result = JsonPathResult{};
        if (!ParseAtPath(path, at + 1, result, depth + 1)) return false;
      } else if (!SkipValue(depth + 1)) {
        return false;
      }
      SkipWs();
      if (i < s.size() && s[i] == ',') {
        ++i;
        continue;
      }
      return Consume('}');
    }
  }
};
inline JsonPathResult JsonAtPath(const std::string& text,
                                 const std::vector<std::string>& path) {
  JsonPathResult result;
  JsonCursor cursor(text);
  if (!cursor.ParseAtPath(path, 0, &result, 0)) return result;
  cursor.SkipWs();
  result.valid = cursor.ok && cursor.i == text.size();
  if (!result.valid) result.found = false;
  return result;
}
// PINPRR-02: شجرة قيمة JSON كاملة بآخر مفتاح مكرر
// يغلب كما serde Value، حتى يُفحص شكل التفضيلات
// كاملًا كما prefs_shape_ok في Rust حرفيًا لا أقل
// منه: إدخال settings غير كائن، developer_mode غير
// منطقي، disable_reasons غير u64، path غير نص،
// manifest غير كائن، state/location غير u64
// (5.0/5e0/-1/نص/null/ضخم فوق u64) كلها غير مقروء
// في الطرفين، فلا يكتب المضيف نية فوق مستند يرفضه
// Rust عند الحسم.
struct JsonValue {
  enum class Type { Null, Bool, Number, String, Array, Object };
  Type type = Type::Null;
  bool boolean = false;
  std::string text;  // رمز الرقم أو قيمة النص
  std::vector<JsonValue> array;
  std::map<std::string, JsonValue> object;
  const JsonValue* Get(const std::string& key) const {
    if (type != Type::Object) return nullptr;
    auto it = object.find(key);
    return it == object.end() ? nullptr : &it->second;
  }
  // as_u64 في serde: صحيح غير سالب داخل u64 فقط؛
  // 5.0/5e0 كسريان و-1 سالب وفوق u64 كسري f64.
  bool AsU64(unsigned long long* out) const {
    if (type != Type::Number || text.empty()) return false;
    // -0 عند serde كسري F64 فلا as_u64 له.
    const std::string& digits = text;
    if (digits.find_first_not_of("0123456789") != std::string::npos)
      return false;
    unsigned long long v = 0;
    auto r = std::from_chars(digits.data(), digits.data() + digits.size(),
                             v);
    if (r.ec != std::errc()) return false;
    if (out) *out = v;
    return true;
  }
};
inline bool ParseJsonValue(JsonCursor* cursor, int depth,
                           JsonValue* out) {
  cursor->SkipWs();
  if (cursor->i >= cursor->s.size()) {
    cursor->ok = false;
    return false;
  }
  char c = cursor->s[cursor->i];
  if ((c == '{' || c == '[') && depth >= kJsonMaxDepth) {
    cursor->ok = false;
    return false;
  }
  if (c == '{') {
    out->type = JsonValue::Type::Object;
    ++cursor->i;
    cursor->SkipWs();
    if (cursor->i < cursor->s.size() && cursor->s[cursor->i] == '}') {
      ++cursor->i;
      return true;
    }
    while (true) {
      std::string key;
      JsonValue value;
      if (!cursor->ParseString(&key) || !cursor->Consume(':') ||
          !ParseJsonValue(cursor, depth + 1, &value))
        return false;
      out->object[key] = std::move(value);  // آخر مكرر يغلب
      cursor->SkipWs();
      if (cursor->i < cursor->s.size() && cursor->s[cursor->i] == ',') {
        ++cursor->i;
        continue;
      }
      return cursor->Consume('}');
    }
  }
  if (c == '[') {
    out->type = JsonValue::Type::Array;
    ++cursor->i;
    cursor->SkipWs();
    if (cursor->i < cursor->s.size() && cursor->s[cursor->i] == ']') {
      ++cursor->i;
      return true;
    }
    while (true) {
      JsonValue value;
      if (!ParseJsonValue(cursor, depth + 1, &value)) return false;
      out->array.push_back(std::move(value));
      cursor->SkipWs();
      if (cursor->i < cursor->s.size() && cursor->s[cursor->i] == ',') {
        ++cursor->i;
        continue;
      }
      return cursor->Consume(']');
    }
  }
  if (c == '"') {
    out->type = JsonValue::Type::String;
    return cursor->ParseString(&out->text);
  }
  if (c == 't' || c == 'f') {
    out->type = JsonValue::Type::Bool;
    out->boolean = c == 't';
    return cursor->SkipLiteral(c == 't' ? "true" : "false");
  }
  if (c == 'n') {
    out->type = JsonValue::Type::Null;
    return cursor->SkipLiteral("null");
  }
  size_t start = cursor->i;
  if (!cursor->SkipNumber()) return false;
  out->type = JsonValue::Type::Number;
  out->text = cursor->s.substr(start, cursor->i - start);
  return true;
}
inline bool ParseJsonDocument(const std::string& text, JsonValue* out) {
  JsonCursor cursor(text);
  if (!ParseJsonValue(&cursor, 0, out)) return false;
  cursor.SkipWs();
  return cursor.ok && cursor.i == text.size();
}
// مرآة prefs_shape_ok في extensions_stage5.rs سطرًا
// بسطر؛ أي تعديل هناك يُعدَّل هنا وبالمصفوفة المشتركة.
inline bool PrefsShapeOk(const JsonValue& v) {
  if (v.type != JsonValue::Type::Object) return false;
  const JsonValue* ext = v.Get("extensions");
  if (!ext) return true;
  if (ext->type != JsonValue::Type::Object) return false;
  if (const JsonValue* toolbar = ext->Get("toolbar")) {
    if (toolbar->type != JsonValue::Type::Object) return false;
    if (const JsonValue* pinned = toolbar->Get("pinned_extensions")) {
      if (pinned->type != JsonValue::Type::Array) return false;
      for (const auto& e : pinned->array)
        if (e.type != JsonValue::Type::String) return false;
    }
  }
  if (const JsonValue* ui = ext->Get("ui")) {
    if (ui->type != JsonValue::Type::Object) return false;
    if (const JsonValue* dev = ui->Get("developer_mode"))
      if (dev->type != JsonValue::Type::Bool) return false;
  }
  const JsonValue* settings = ext->Get("settings");
  if (!settings) return true;
  if (settings->type != JsonValue::Type::Object) return false;
  for (const auto& [id, entry] : settings->object) {
    (void)id;
    if (entry.type != JsonValue::Type::Object) return false;
    auto num_ok = [&](const char* key) {
      const JsonValue* x = entry.Get(key);
      return !x || x->AsU64(nullptr);
    };
    auto str_ok = [&](const char* key) {
      const JsonValue* x = entry.Get(key);
      return !x || x->type == JsonValue::Type::String;
    };
    auto bool_ok = [&](const char* key) {
      const JsonValue* x = entry.Get(key);
      return !x || x->type == JsonValue::Type::Bool;
    };
    bool reasons_ok = true;
    if (const JsonValue* reasons = entry.Get("disable_reasons")) {
      if (reasons->type == JsonValue::Type::Array) {
        for (const auto& r : reasons->array)
          if (!r.AsU64(nullptr)) reasons_ok = false;
      } else if (!reasons->AsU64(nullptr)) {
        reasons_ok = false;
      }
    }
    const JsonValue* manifest = entry.Get("manifest");
    bool manifest_ok =
        !manifest || manifest->type == JsonValue::Type::Object;
    if (!num_ok("location") || !num_ok("state") || !str_ok("path") ||
        !bool_ok("from_webstore") || !reasons_ok || !manifest_ok)
      return false;
  }
  return true;
}
// ملف تفضيلات مقروء بشكل متوقع: غيابه {}، وفساده أو
// شكله غير المتوقع كاملًا = غير مقروء فلا طابور ولا
// كتابة (كما Rust prefs_shape_ok، PINPRR-02).
inline bool PrefsFileReadable(const std::string& path) {
  // PINPRRRR-01: غياب ENOENT وحده {}؛ حلقة/ENOTDIR/
  // EACCES/مجلد غير مقروء كما Rust حرفيًا.
  std::string text;
  ClassifiedRead state = ReadClassifiedFile(path, &text);
  if (state == ClassifiedRead::kAbsent) return true;
  if (state == ClassifiedRead::kUnreadable) return false;
  JsonValue root;
  return ParseJsonDocument(text, &root) && PrefsShapeOk(root);
}
// مكوّنات مدمجة بمعرّفها كما is_builtin_component_id
// في Rust (جدول extension_ids المترجم): مؤهلة pin
// أبدًا ولو location=1 في إدخالها (PINPRR-02).
inline bool IsBuiltinComponentId(const std::string& id) {
  return id == "mnojpmjdmbbfmejpflffifhffcmidifd" ||   // Brave
         id == "hfnkpimlhhgieaddgfemjhofmfblmnib" ||   // CRLSet
         id == "aapbdbdomjkkjkaonfhkkikfgjllcleb";     // Translate
}
// أهلية pin من نص تفضيلات واحد كما pin_ineligible_reason
// في Rust: مسجل كائنًا وليس مكوّنًا (location 5/10
// u64 حرفيًا، فلا 5.0 يقرأ بادئته) ولا مدمجًا بمعرّفه،
// والمستند نفسه مقروء الشكل كاملًا وإلا لا أهلية.
inline bool PinEligibleInPrefsText(const std::string& text,
                                   const std::string& id) {
  if (IsBuiltinComponentId(id)) return false;
  JsonValue root;
  if (!ParseJsonDocument(text, &root) || !PrefsShapeOk(root))
    return false;
  const JsonValue* ext = root.Get("extensions");
  const JsonValue* settings = ext ? ext->Get("settings") : nullptr;
  const JsonValue* entry = settings ? settings->Get(id) : nullptr;
  if (!entry || entry->type != JsonValue::Type::Object) return false;
  // IMMR: شاهد قبر إزالة `{}` ليس تسجيلًا (مرآة
  // pin_ineligible_reason) فلا يبقى pin بعد الإزالة.
  if (entry->object.empty()) return false;
  unsigned long long location = 0;
  const JsonValue* loc = entry->Get("location");
  if (loc && loc->AsU64(&location) && (location == 5 || location == 10))
    return false;
  return true;
}
// PINPRRR-01: دلالة أهلية pin واحدة معلنة في الطرفين
// (مرآة pin_eligibility في extensions_stage5.rs
// حرفيًا، بمصفوفة تعارض مشتركة لكل تركيبة
// location/قابلية قراءة):
// - مدمج بمعرّفه: غير مؤهل أبدًا.
// - Secure Preferences مقروء وفيه إدخال للمعرّف:
//   إدخاله يحسم وحده (يدهس Preferences عند التعارض؛
//   location 5/10 غير مؤهل وغيرهما مؤهل).
// - وإلا Preferences مقروء وفيه إدخال: إدخاله يحسم
//   (يشمل Secure غير المقروء مع legacy: سطحه من
//   Preferences في الطرفين).
// - وإلا Secure غير مقروء: التسجيل مجهول لا غائب؛
//   قائمة التفضيل تبقى سطحًا مع إعلان
//   prefs-unreadable ورفض التبديل/الحسم، وlegacy
//   ونية pending=1 لا سطح لهما (المجهول ليس مؤهلًا).
// - وإلا (السجلان مقروءان بلا إدخال، أو Preferences
//   غير مقروء بلا إدخال Secure مقروء): غير مسجل.
enum class PinEligibility { kEligible, kIneligible, kUnknown };
struct PinEntryLookup {
  bool readable = false;
  bool found = false;
  bool component = false;
  // IMMR: إدخال `{}` شاهد إزالة يحسم غير مؤهل ولا
  // يسقط لإدخال السجل الآخر (مرآة pin_eligibility).
  bool tombstone = false;
};
inline PinEntryLookup LookupPinEntry(const std::string& path,
                                     const std::string& id) {
  PinEntryLookup out;
  std::string text;
  ClassifiedRead state = ReadClassifiedFile(path, &text);
  if (state == ClassifiedRead::kAbsent) {
    out.readable = true;  // غياب ENOENT وحده {} كما Rust.
    return out;
  }
  if (state == ClassifiedRead::kUnreadable) return out;
  JsonValue root;
  if (!ParseJsonDocument(text, &root) || !PrefsShapeOk(root))
    return out;
  out.readable = true;
  const JsonValue* ext = root.Get("extensions");
  const JsonValue* settings = ext ? ext->Get("settings") : nullptr;
  const JsonValue* entry = settings ? settings->Get(id) : nullptr;
  if (!entry || entry->type != JsonValue::Type::Object) return out;
  out.found = true;
  out.tombstone = entry->object.empty();
  unsigned long long location = 0;
  const JsonValue* loc = entry->Get("location");
  out.component = loc && loc->AsU64(&location) &&
                  (location == 5 || location == 10);
  return out;
}
inline PinEligibility PinEligibilityForProfile(
    const std::string& profile, const std::string& id) {
  if (IsBuiltinComponentId(id)) return PinEligibility::kIneligible;
  PinEntryLookup secure = LookupPinEntry(
      profile + "/Default/Secure Preferences", id);
  if (secure.readable && secure.found)
    return (secure.component || secure.tombstone)
               ? PinEligibility::kIneligible
               : PinEligibility::kEligible;
  PinEntryLookup prefs =
      LookupPinEntry(profile + "/Default/Preferences", id);
  if (prefs.readable && prefs.found)
    return (prefs.component || prefs.tombstone)
               ? PinEligibility::kIneligible
               : PinEligibility::kEligible;
  if (!secure.readable) return PinEligibility::kUnknown;
  return PinEligibility::kIneligible;
}
inline bool LegacyPinEligible(const std::string& profile,
                              const std::string& id) {
  return PinEligibilityForProfile(profile, id) ==
         PinEligibility::kEligible;
}
// PINPRRR-01/02: مجموعة سطح pin للمضيف هنا في
// الترويسة المشحونة لتُختبر وحدويًا بالمصفوفة
// المشتركة نفسها (مرآة pinned_extension_ids في
// Rust): قائمة تفضيل مؤهلة أو مجهولة التسجيل
// (Secure غير مقروء بلا إدخال Preferences)، فوقها
// legacy المؤهل وحده، فوقهما نية فعّالة: تثبيتها
// للمؤهل وحده (يتيم pending لا يدخل مجموعة سطح أي
// طرف قبل الحسم) وفكّها يزيل دائمًا.
inline std::vector<std::string> PinRawSegments(
    const std::string& path) {
  // PINPRRRR-01: غير المقروء بخطأ نظام ملفات لا
  // مقاطع له سطحًا (كما Rust) ويرفضه التبديل/الحسم
  // عبر PinFilesReadable، لا غيابًا صامتًا.
  std::string bytes;
  if (ReadClassifiedFile(path, &bytes) ==
      ClassifiedRead::kUnreadable)
    return {};
  std::vector<std::string> segments;
  size_t start = 0;
  for (size_t i = 0; i < bytes.size(); ++i)
    if (bytes[i] == '\n') {
      segments.push_back(bytes.substr(start, i - start + 1));
      start = i + 1;
    }
  if (start < bytes.size()) segments.push_back(bytes.substr(start));
  return segments;
}
inline std::string PinSegmentContent(const std::string& segment) {
  std::string c = segment;
  if (!c.empty() && c.back() == '\n') c.pop_back();
  if (!c.empty() && c.back() == '\r') c.pop_back();
  return c;
}
inline std::set<std::string> PinSurfaceIds(
    const std::string& profile) {
  std::set<std::string> ids;
  std::string prefs_text;
  if (ReadClassifiedFile(profile + "/Default/Preferences",
                         &prefs_text) ==
          ClassifiedRead::kPresent &&
      PrefsFileReadable(profile + "/Default/Preferences")) {
    auto r = JsonAtPath(prefs_text,
                        {"extensions", "toolbar",
                         "pinned_extensions"});
    if (r.valid && r.found && r.is_string_array)
      for (auto& id : r.strings)
        if (IsExtId(id) &&
            PinEligibilityForProfile(profile, id) !=
                PinEligibility::kIneligible)
          ids.insert(id);
  }
  for (auto& segment :
       PinRawSegments(profile + "/extensions-pinned.txt")) {
    std::string line = PinSegmentContent(segment);
    size_t b = line.find_first_not_of(" \t\r");
    size_t e = line.find_last_not_of(" \t\r");
    if (b != std::string::npos) {
      std::string id = line.substr(b, e - b + 1);
      if (IsExtId(id) && LegacyPinEligible(profile, id))
        ids.insert(id);
    }
  }
  long long mtime = PrefsMtimeMs(profile);
  for (auto& segment :
       PinRawSegments(profile + "/extensions-pin-pending.txt")) {
    PinPending pending;
    if (!ParsePinPending(PinSegmentContent(segment), &pending))
      continue;
    if (!PinPendingEffective(pending, mtime)) continue;
    if (pending.pinned) {
      if (LegacyPinEligible(profile, pending.id))
        ids.insert(pending.id);
    } else {
      ids.erase(pending.id);
    }
  }
  return ids;
}

// PINPRRRR-03: قرار تبديل pin واحد في الترويسة
// المشحونة ليُختبر وحدويًا (مرآة queue_pin_toggle في
// Rust): نية تثبيت لغير مؤهل تُرفض عند الكتابة
// معلنة للمستخدم بدل كتابتها ثم إسقاطها في السجل
// وحده، وفكّ التثبيت مسموح دائمًا تنظيفًا، وغير
// المقروء (تفضيلات أو ملفا pin بخطأ نظام ملفات)
// يرفض الطرفين معًا فلا نية تبقى بعد الخروج.
enum class PinToggleDecision {
  kPin,
  kUnpin,
  kRefusedPrefsUnreadable,
  kRefusedPinFilesUnreadable,
  kRefusedIneligible,
  kRefusedWriteFailed,
};
inline PinToggleDecision DecidePinToggle(
    const std::string& profile, const std::string& id) {
  if (!PrefsFileReadable(profile + "/Default/Preferences") ||
      !PrefsFileReadable(profile +
                         "/Default/Secure Preferences"))
    return PinToggleDecision::kRefusedPrefsUnreadable;
  if (!PinFilesReadable(profile))
    return PinToggleDecision::kRefusedPinFilesUnreadable;
  bool pinned = PinSurfaceIds(profile).count(id) > 0;
  if (!pinned && !LegacyPinEligible(profile, id))
    return PinToggleDecision::kRefusedIneligible;
  return pinned ? PinToggleDecision::kUnpin
                : PinToggleDecision::kPin;
}
// PINPRRRR-03 حدّ بوابة applied: نية تثبيت لغير
// مؤهل تسقط معلنة في المزامنة الحية ولو applied
// فعّالة بختم حديث، لا تنتظر حسم الإقلاع/الخروج
// وحده. فكّ التثبيت لا يسقط بهذه البوابة أبدًا.
inline bool PinIntentDroppedIneligible(
    const PinPending& pending, PinEligibility eligibility) {
  return pending.pinned &&
         eligibility != PinEligibility::kEligible;
}

}  // namespace onyx_ext
