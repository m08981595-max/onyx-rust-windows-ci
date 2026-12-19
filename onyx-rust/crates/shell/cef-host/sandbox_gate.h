// ONYX RUST — بوابة sandbox للمضيفات CEF (TEAM7-HOST).
//
// الافتراضي الآمن: sandbox مفعّلة (no_sandbox=false).
// تعطيلها لا يحدث صامتًا أبدًا: يحتاج إعلانًا محليًا
// صريحًا من المشغّل (ONYX_ALLOW_NO_SANDBOX=1 أو
// --allow-no-sandbox) لبيئات فحص لا تعمل فيها sandbox
// (جذر/حاوية بلا namespaces). وضع التوزيع
// (ONYX_DISTRIBUTION=1 أو --distribution) يرفض الإقلاع
// أصلًا إن طُلب التعطيل، فلا يخرج مثبت/توزيع بـ
// no_sandbox مهما كانت بيئة البناء (SPEC بندا 24/25:
// لا مثبت قبل اكتمال وفحص، وهذه بوابته الصريحة).
#pragma once
#include <cstdlib>
#include <cstring>

namespace onyx_sandbox {

inline bool EnvFlag(const char* name) {
  const char* v = std::getenv(name);
  return v != nullptr && std::strcmp(v, "1") == 0;
}
inline bool ArgFlag(int argc, char** argv, const char* flag) {
  for (int i = 1; i < argc; ++i)
    if (argv[i] != nullptr && std::strcmp(argv[i], flag) == 0) return true;
  return false;
}

enum class Mode {
  kEnabled,               // sandbox مفعّلة (الافتراضي)
  kDisabledExplicitLocal, // معطّلة بإعلان محلي صريح فقط
  kRejectedDistribution,  // توزيع + طلب تعطيل: رفض إقلاع
};

inline Mode Decide(int argc, char** argv) {
  const bool allow_no_sandbox = EnvFlag("ONYX_ALLOW_NO_SANDBOX") ||
                                ArgFlag(argc, argv, "--allow-no-sandbox");
  const bool distribution = EnvFlag("ONYX_DISTRIBUTION") ||
                            ArgFlag(argc, argv, "--distribution");
  if (allow_no_sandbox && distribution) return Mode::kRejectedDistribution;
  if (allow_no_sandbox) return Mode::kDisabledExplicitLocal;
  return Mode::kEnabled;
}

}  // namespace onyx_sandbox
