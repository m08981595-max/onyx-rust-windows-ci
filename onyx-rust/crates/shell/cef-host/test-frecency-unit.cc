// CORE-NTP-FRECENCY وحدات بروفايل الوضعين: افتراضي
// الطازج الأكثر زيارة، هجرة بروفايل قديم ببلاطات
// يدوية للمفضلة، حفظ/استرجاع الوضع والحجب، ورفض
// القيم الفاسدة عند القراءة. يُبنى وحده:
//   clang++-23 -std=c++20 -O1 -Wall -Wextra -Werror \
//     test-frecency-unit.cc -o /tmp/tfu
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <string>

#include "stage23_core.h"

static int failures = 0;
#define CHECK(cond)                                                     \
  do {                                                                  \
    if (!(cond)) {                                                      \
      std::printf("FAIL %s:%d %s\n", __FILE__, __LINE__, #cond);        \
      ++failures;                                                       \
    } else {                                                            \
      std::printf("PASS %s\n", #cond);                                  \
    }                                                                   \
  } while (0)

static void WriteProfile(const std::string& dir, const std::string& text) {
  std::filesystem::remove_all(dir);
  std::filesystem::create_directories(dir);
  std::ofstream(dir + "/profile.txt") << text;
}

int main() {
  using namespace onyx;
  // طازج Brave: الأكثر زيارة (kNtpCustomLinksVisible=false).
  Profile d;
  CHECK(d.shortcuts_mode == "frecency");
  CHECK(d.blocked_shortcuts.empty());

  const std::string dir = "/tmp/onyx-frecency-unit-profile";

  // هجرة: بلاطات يدوية محفوظة بلا مفتاح وضع = مفضلة،
  // فلا تختفي بلاطات مستخدم قائم عند الترقية.
  WriteProfile(dir,
               "version=1\nshow_shortcuts=true\n"
               "shortcut=Mine\thttps://mine.example/\n");
  Profile migrated = LoadProfile(dir);
  CHECK(migrated.shortcuts_mode == "favorites");
  CHECK(migrated.shortcuts.size() == 1);
  CHECK(migrated.shortcuts[0].second == "https://mine.example/");

  // بلا بلاطات محفوظة وبلا وضع = الأكثر زيارة.
  WriteProfile(dir, "version=1\nshow_shortcuts=true\n");
  CHECK(LoadProfile(dir).shortcuts_mode == "frecency");

  // وضع صريح يغلب الهجرة في الاتجاهين.
  WriteProfile(dir,
               "version=1\nshortcuts_mode=frecency\n"
               "shortcut=Mine\thttps://mine.example/\n");
  CHECK(LoadProfile(dir).shortcuts_mode == "frecency");
  WriteProfile(dir, "version=1\nshortcuts_mode=favorites\n");
  CHECK(LoadProfile(dir).shortcuts_mode == "favorites");

  // وضع فاسد: الافتراضي يبقى ولا سقوط.
  WriteProfile(dir, "version=1\nshortcuts_mode=banana\n");
  CHECK(LoadProfile(dir).shortcuts_mode == "frecency");

  // حجب: http/https نظيف فقط؛ داخلي/خطير/فراغات تُسقط.
  WriteProfile(dir,
               "version=1\n"
               "blocked_shortcut=https://hidden.example/\n"
               "blocked_shortcut=onyx://settings\n"
               "blocked_shortcut=javascript:alert(1)\n"
               "blocked_shortcut=https://exa mple.com/\n");
  Profile blocked = LoadProfile(dir);
  CHECK(blocked.blocked_shortcuts.size() == 1);
  CHECK(blocked.blocked_shortcuts[0] == "https://hidden.example/");

  // حفظ/استرجاع: الوضع والحجب والمفضلة معًا بلا فقدان.
  std::filesystem::remove_all(dir);
  Profile p;
  p.show_shortcuts = true;
  p.shortcuts_mode = "frecency";
  p.shortcuts = {{"Mine", "https://mine.example/"}};
  p.blocked_shortcuts = {"https://hidden.example/"};
  SaveProfile(dir, p);
  Profile back = LoadProfile(dir);
  CHECK(back.shortcuts_mode == "frecency");
  CHECK(back.shortcuts.size() == 1);
  CHECK(back.blocked_shortcuts.size() == 1);
  CHECK(back.blocked_shortcuts[0] == "https://hidden.example/");

  std::filesystem::remove_all(dir);
  std::printf("RESULT %s failures=%d\n", failures ? "FAIL" : "PASS",
              failures);
  return failures ? 1 : 0;
}
