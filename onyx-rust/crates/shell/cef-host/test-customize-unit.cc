// CORE-CUSTOMIZE وحدات بروفايل التخصيص: افتراضات Brave،
// حفظ/استرجاع الضوابط الجديدة، ورفض القيم الفاسدة عند
// القراءة (لا سقوط ولا تفعيل صامت). يُبنى وحده:
//   clang++-23 -std=c++20 -O1 test-customize-unit.cc -o /tmp/tcu
#include <cassert>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <iostream>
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

int main() {
  using namespace onyx;
  // افتراضات Brave من brave_profile_prefs.cc /
  // view_counter_pref_registry.cc / brave_search_conversion.
  Profile d;
  CHECK(d.show_clock == false);
  CHECK(d.clock_format.empty());
  CHECK(d.show_stats == true);
  CHECK(d.show_rewards == true);
  CHECK(d.show_background_image == true);
  CHECK(d.show_search_box == true);
  CHECK(d.hide_all_widgets == false);
  CHECK(d.background_color.empty());
  CHECK(d.ntp_shows == "dashboard");
  // MTRR-03: wide افتراضي false كما تسجيل Brave.
  CHECK(d.location_bar_is_wide == false);

  std::string dir = "/tmp/onyx-customize-unit-profile";
  std::filesystem::remove_all(dir);
  Profile p;
  p.show_clock = true;
  p.clock_format = "24";
  p.show_rewards = false;
  p.show_background_image = false;
  p.show_search_box = false;
  p.hide_all_widgets = true;
  p.background_color = "#151E9A";
  p.ntp_shows = "blankpage";
  p.location_bar_is_wide = true;
  SaveProfile(dir, p);
  Profile q = LoadProfile(dir);
  CHECK(q.show_clock == true);
  CHECK(q.clock_format == "24");
  CHECK(q.show_rewards == false);
  CHECK(q.show_background_image == false);
  CHECK(q.show_search_box == false);
  CHECK(q.hide_all_widgets == true);
  CHECK(q.background_color == "#151E9A");
  CHECK(q.ntp_shows == "blankpage");
  CHECK(q.location_bar_is_wide == true);

  // تدرج Brave مسموح حرفيًا من data/backgrounds.ts.
  p.background_color =
      "linear-gradient(125.83deg, #392DD1 0%, #A91B78 99.09%)";
  SaveProfile(dir, p);
  CHECK(LoadProfile(dir).background_color == p.background_color);
  CHECK(IsValidBackgroundColor(""));
  CHECK(IsValidBackgroundColor("#000000"));
  CHECK(!IsValidBackgroundColor("#zzzzzz"));
  CHECK(!IsValidBackgroundColor("red;}</style><script>"));
  CHECK(!IsValidBackgroundColor("url(https://example.com/x.png)"));

  // قيم فاسدة في الملف: الافتراضي يبقى، لا تفعيل صامت.
  {
    std::ofstream out(ProfilePath(dir), std::ios::trunc);
    out << "version=1\nlanguage=ar\n"
           "show_clock=banana\nclock_format=99\n"
           "show_rewards=yes\nshow_background_image=1\n"
           "show_search_box=\nhide_all_widgets=TRUE\n"
           "background_color=#zzzzzz\nntp_shows=homepage\n"
           "brave.location_bar_is_wide=banana\n";
  }
  Profile bad = LoadProfile(dir);
  CHECK(bad.show_clock == false);
  // CUSR-09: Brave يحفظ أي سلسلة clock_format كما هي.
  CHECK(bad.clock_format == "99");
  CHECK(bad.show_rewards == true);
  CHECK(bad.show_background_image == true);
  CHECK(bad.show_search_box == true);
  CHECK(bad.hide_all_widgets == false);
  CHECK(bad.background_color.empty());
  CHECK(bad.ntp_shows == "dashboard");
  CHECK(bad.location_bar_is_wide == false);

  // صيغة قديمة h12/h24 تُرحَّل كما handler الأصل.
  {
    std::ofstream out(ProfilePath(dir), std::ios::trunc);
    out << "version=1\nclock_format=h12\n";
  }
  CHECK(LoadProfile(dir).clock_format == "12");

  // CUSR-02: افتراضي الشريط الجانبي off كما Brave
  // stable، وهجرة مفتاح قديم، ووضع صريح يغلب.
  CHECK(Profile().sidebar_mode == "off");
  CHECK(Profile().sidebar_on == false);
  {
    std::ofstream out(ProfilePath(dir), std::ios::trunc);
    out << "version=1\nsidebar_on=true\n";
  }
  CHECK(LoadProfile(dir).sidebar_mode == "on");
  {
    std::ofstream out(ProfilePath(dir), std::ios::trunc);
    out << "version=1\nsidebar_on=true\nsidebar_mode=autohide\n";
  }
  Profile sb = LoadProfile(dir);
  CHECK(sb.sidebar_mode == "autohide");
  CHECK(sb.sidebar_on == true);
  {
    std::ofstream out(ProfilePath(dir), std::ios::trunc);
    out << "version=1\nsidebar_mode=sideways\n";
  }
  CHECK(LoadProfile(dir).sidebar_mode == "off");
  SaveProfile(dir, sb);
  CHECK(LoadProfile(dir).sidebar_mode == "autohide");

  std::filesystem::remove_all(dir);
  std::printf("RESULT %s failures=%d\n", failures ? "FAIL" : "PASS",
              failures);
  return failures ? 1 : 0;
}
