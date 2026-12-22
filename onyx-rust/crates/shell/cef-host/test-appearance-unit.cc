// Fix D: وحدات المظهر الموحد — تحليل الوضع/الهجرة،
// الحسم system/light/dark، لوحة واحدة، CSS داخلي
// وحقنه، وحفظ appearance_mode في البروفايل.
// يُبنى وحده:
//   clang++-23 -std=c++20 -O1 test-appearance-unit.cc -o /tmp/tau
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <string>

#include "appearance.h"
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

int main() {
  using namespace onyx::appearance;
  // افتراضي Brave: system، والفاسد لا يفعّل شيئًا.
  CHECK(ParseMode("") == Mode::kSystem);
  CHECK(ParseMode("system") == Mode::kSystem);
  CHECK(ParseMode("light") == Mode::kLight);
  CHECK(ParseMode("dark") == Mode::kDark);
  CHECK(ParseMode("bogus") == Mode::kSystem);
  // هجرة theme القديم عند غياب المفتاح الجديد فقط.
  CHECK(ParseMode("", "classic") == Mode::kLight);
  CHECK(ParseMode("", "onyx") == Mode::kDark);
  CHECK(ParseMode("light", "onyx") == Mode::kLight);
  CHECK(ParseMode("system", "onyx") == Mode::kSystem);
  // الحسم: الصريح يغلب، وsystem وحده يتبع النظام —
  // فلا داكن مفروض على الويب في فاتح/نظام فاتح.
  CHECK(!EffectiveDark(Mode::kLight, true));
  CHECK(EffectiveDark(Mode::kDark, false));
  CHECK(!EffectiveDark(Mode::kSystem, false));
  CHECK(EffectiveDark(Mode::kSystem, true));
  CHECK(std::string(ModeName(Mode::kSystem)) == "system");
  // لوحة واحدة: فاتح Brave القائم وداكنه المقابل،
  // وكل الأسطح (كروم/منبثق/جانبي/إشارات) منها.
  const Palette& light = PaletteFor(false);
  const Palette& dark = PaletteFor(true);
  CHECK(light.bg.Css() == "#ffffff");
  CHECK(light.strip.Css() == "#dee1e6");
  CHECK(light.popup_bg == light.bg);
  CHECK(light.sidebar_bg == light.bg);
  CHECK(dark.bg.Css() == "#202124");
  CHECK(dark.toolbar.Css() == "#35363a");
  CHECK(dark.text.Css() == "#e8eaed");
  CHECK(dark.popup_bg.Css() == "#292a2d");
  CHECK(dark.sidebar_bg == dark.popup_bg);
  CHECK(dark.bookmarks_bg == dark.toolbar);
  // CSS داخلي يلغي الداكن/الذهبي في الفاتح والفاتح
  // في الداكن، مع color-scheme مطابق.
  std::string css_light = InternalCss(false);
  CHECK(css_light.find("color-scheme:light") != std::string::npos);
  CHECK(css_light.find("body{background:#ffffff!important") !=
        std::string::npos);
  CHECK(css_light.find("#ffcc00") == std::string::npos);
  CHECK(css_light.find("#ffd60a") == std::string::npos);
  std::string css_dark = InternalCss(true);
  CHECK(css_dark.find("color-scheme:dark") != std::string::npos);
  CHECK(css_dark.find("body{background:#202124!important") !=
        std::string::npos);
  CHECK(css_dark.find(".panel,.card,.row") != std::string::npos);
  // الحقن قبل </head> وidempotent.
  std::string html = "<html><head><title>x</title></head><body>y</body></html>";
  std::string once = InjectInternalCss(html, true);
  CHECK(once.find("data-onyx-appearance=\"dark\"") <
        once.find("</head>"));
  CHECK(InjectInternalCss(once, false) == once);
  CHECK(InjectInternalCss("<p>error</p>", false)
            .find("data-onyx-appearance=\"light\"") == 7);
  // حفظ/استرجاع البروفايل ورفض الفاسد عند القراءة.
  std::string dir = "/tmp/onyx-appearance-unit-profile";
  std::filesystem::remove_all(dir);
  onyx::Profile p;
  p.appearance_mode = "dark";
  onyx::SaveProfile(dir, p);
  CHECK(onyx::LoadProfile(dir).appearance_mode == "dark");
  {
    std::ofstream out(dir + "/profile.txt", std::ios::trunc);
    out << "appearance_mode=bogus\ntheme=classic\n";
  }
  onyx::Profile q = onyx::LoadProfile(dir);
  CHECK(q.appearance_mode.empty());
  CHECK(ParseMode(q.appearance_mode, "classic") == Mode::kLight);
  std::printf(failures ? "FAILURES %d\n" : "ALL PASS\n", failures);
  return failures ? 1 : 0;
}
