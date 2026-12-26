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
  // CORE-CUSTOMIZE-NEXT: homepage افتراضات/حفظ/تطبيع/رفض.
  CHECK(Profile().homepage_url.empty());
  CHECK(Profile().homepage_is_newtabpage == true);
  CHECK(Profile().show_home_button == false);
  CHECK(NormalizeHomepageUrl("example.com") == "https://example.com");
  CHECK(NormalizeHomepageUrl("http://127.0.0.1:8080/x?y=1") ==
        "http://127.0.0.1:8080/x?y=1");
  CHECK(NormalizeHomepageUrl("HTTPS://Example.com/A") ==
        "https://Example.com/A");
  CHECK(NormalizeHomepageUrl("localhost:3000") ==
        "https://localhost:3000");
  CHECK(NormalizeHomepageUrl("javascript:alert(1)").empty());
  CHECK(NormalizeHomepageUrl("data:text/html,x").empty());
  CHECK(NormalizeHomepageUrl("file:///etc/passwd").empty());
  CHECK(NormalizeHomepageUrl("onyx://settings?set=show_clock:true")
            .empty());
  CHECK(NormalizeHomepageUrl("https://user:pass@example.com/").empty());
  CHECK(NormalizeHomepageUrl("https://exa mple.com/").empty());
  CHECK(NormalizeHomepageUrl("https://example.com:99999/").empty());
  // CUSNR-01: منفذ IPv6 بعد القوس المغلق بنفس قاعدة
  // 1..65535، ورفض صريح لما زاد أو نقص أو كان غير
  // رقمي أو قوسًا غير مغلق أو ذيلًا بعد القوس.
  CHECK(NormalizeHomepageUrl("http://[::1]:0/home").empty());
  CHECK(NormalizeHomepageUrl("http://[::1]:65535/home") ==
        "http://[::1]:65535/home");
  CHECK(NormalizeHomepageUrl("http://[::1]:65536/home").empty());
  CHECK(NormalizeHomepageUrl("http://[::1]:99999/home").empty());
  CHECK(NormalizeHomepageUrl("http://[::1]:/home").empty());
  CHECK(NormalizeHomepageUrl("http://[::1]/home") ==
        "http://[::1]/home");
  CHECK(NormalizeHomepageUrl("http://[::1]:abc/home").empty());
  CHECK(NormalizeHomepageUrl("http://[::1/home").empty());
  CHECK(NormalizeHomepageUrl("http://[::1]junk/home").empty());
  CHECK(NormalizeHomepageUrl("http://[::1]:8080/home") ==
        "http://[::1]:8080/home");
  // IPv4/اسم مضيف كما كانا قبل الإصلاح.
  CHECK(NormalizeHomepageUrl("http://127.0.0.1:0/home").empty());
  CHECK(NormalizeHomepageUrl("http://127.0.0.1:65535/home") ==
        "http://127.0.0.1:65535/home");
  CHECK(NormalizeHomepageUrl("http://127.0.0.1:65536/home").empty());
  CHECK(NormalizeHomepageUrl("https://example.com:65535/") ==
        "https://example.com:65535/");
  CHECK(NormalizeHomepageUrl("https://example.com:65536/").empty());
  CHECK(NormalizeHomepageUrl("https://example.com:/").empty());
  CHECK(NormalizeHomepageUrl("https:///path").empty());
  CHECK(NormalizeHomepageUrl("").empty());
  {
    Profile h;
    h.ntp_shows = "homepage";
    h.homepage_url = "https://example.com/home";
    h.homepage_is_newtabpage = false;
    h.show_home_button = false;
    SaveProfile(dir, h);
    Profile r = LoadProfile(dir);
    CHECK(r.ntp_shows == "homepage");
    CHECK(r.homepage_url == "https://example.com/home");
    CHECK(r.homepage_is_newtabpage == false);
    CHECK(r.show_home_button == false);
    CHECK(NewTabHomepageUrl(r, false) == "https://example.com/home");
    CHECK(NewTabHomepageUrl(r, true).empty());
    CHECK(HomeButtonUrl(r, false) == "https://example.com/home");
    CHECK(HomeButtonUrl(r, true) == "onyx://newtab");
    r.homepage_is_newtabpage = true;
    CHECK(NewTabHomepageUrl(r, false).empty());
    CHECK(HomeButtonUrl(r, false) == "onyx://newtab");
    r.ntp_shows = "dashboard";
    r.homepage_is_newtabpage = false;
    CHECK(NewTabHomepageUrl(r, false).empty());
    CHECK(HomeButtonUrl(r, false) == "https://example.com/home");
  }
  {
    std::ofstream out(ProfilePath(dir), std::ios::trunc);
    out << "version=1\nntp_shows=homepage\n"
           "homepage_url=javascript:alert(1)\n"
           "homepage_is_newtabpage=banana\nshow_home_button=yes\n";
  }
  Profile hb = LoadProfile(dir);
  CHECK(hb.ntp_shows == "homepage");
  CHECK(hb.homepage_url.empty());
  CHECK(hb.homepage_is_newtabpage == true);
  CHECK(hb.show_home_button == false);
  CHECK(NewTabHomepageUrl(hb, false).empty());


  // CORE-CUSTOMIZE-BACKGROUND-LIST: قائمة حتى 48
  // وعشوائي وهجرة صورة واحدة وإزالة عنصر/إفراغ،
  // وفاسد/مفقود في القائمة يُتخطى ولا يكسر الاختيار.
  {
    auto png_chunk = [](const char* type, const std::string& data) {
      std::string out;
      unsigned int len = static_cast<unsigned int>(data.size());
      out += static_cast<char>(len >> 24);
      out += static_cast<char>(len >> 16);
      out += static_cast<char>(len >> 8);
      out += static_cast<char>(len);
      out += type;
      out += data;
      unsigned int crc = Crc32(
          reinterpret_cast<const unsigned char*>(out.data() + 4),
          4 + data.size());
      out += static_cast<char>(crc >> 24);
      out += static_cast<char>(crc >> 16);
      out += static_cast<char>(crc >> 8);
      out += static_cast<char>(crc);
      return out;
    };
    auto make_png = [&](const std::string& tag) {
      std::string ihdr(13, '\0');
      ihdr[3] = 2; ihdr[7] = 3; ihdr[8] = 8; ihdr[9] = 2;
      return std::string("\x89PNG\r\n\x1a\n", 8) +
             png_chunk("IHDR", ihdr) + png_chunk("IDAT", tag) +
             png_chunk("IEND", "");
    };
    CHECK(IsValidCustomBackgroundName("custom_background-2.png"));
    CHECK(IsValidCustomBackgroundName("custom_background-48.gif"));
    CHECK(!IsValidCustomBackgroundName("custom_background-1.png"));
    CHECK(!IsValidCustomBackgroundName("custom_background-02.png"));
    CHECK(!IsValidCustomBackgroundName("custom_background-2.webp"));
    CHECK(!IsValidCustomBackgroundName("../custom_background-2.png"));
    CHECK(!IsValidCustomBackgroundName("custom_background-2.png/x"));
    auto parsed = ParseCustomBackgroundList(
        "custom_background.png,../evil.png,custom_background.png,"
        "custom_background-2.jpg,custom_background-3.gif");
    CHECK(parsed.size() == 3);
    CHECK(parsed[1] == "custom_background-2.jpg");
    std::string many;
    for (int i = 2; i < 80; ++i)
      many += "custom_background-" + std::to_string(i) + ".png,";
    CHECK(ParseCustomBackgroundList(many).size() == 48);
    // إضافة ثلاث مميزة: خانات ثابتة وبياتات سليمة.
    std::filesystem::create_directories(dir);
    std::vector<std::string> list;
    std::vector<std::string> bodies;
    for (const char* tag : {"red", "green", "blue"}) {
      std::string src = dir + "-list-source.png";
      std::string body = make_png(tag);
      bodies.push_back(body);
      { std::ofstream out(src, std::ios::binary); out << body; }
      CustomBackgroundInfo info;
      std::string reason;
      CHECK(AddCustomBackgroundToList(dir, src, list, &info, &reason));
      list.push_back(info.stored_name);
      std::filesystem::remove(src);
    }
    CHECK(list.size() == 3);
    CHECK(list[0] == "custom_background.png");
    CHECK(list[1] == "custom_background-2.png");
    CHECK(list[2] == "custom_background-3.png");
    for (size_t i = 0; i < list.size(); ++i) {
      std::string stored, reason;
      CustomBackgroundInfo info;
      CHECK(ReadCustomBackground(dir, list[i], &stored, &info,
                                 &reason) &&
            stored == bodies[i] && info.stored_name == list[i]);
    }
    // فاسد لا يدخل ولا يمس القائمة/المخزن.
    {
      std::string src = dir + "-list-source.png";
      { std::ofstream out(src, std::ios::binary); out << "garbage"; }
      CustomBackgroundInfo info;
      std::string reason;
      CHECK(!AddCustomBackgroundToList(dir, src, list, &info, &reason));
      CHECK(list.size() == 3);
      std::filesystem::remove(src);
    }
    // حد 48 صريح قبل أي قراءة مصدر.
    {
      std::vector<std::string> full(48, "custom_background.png");
      CustomBackgroundInfo info;
      std::string reason;
      CHECK(!AddCustomBackgroundToList(dir, dir + "-nope.png", full,
                                       &info, &reason) &&
            reason == "list-full");
    }
    // اختيار ثابت = المختارة وحدها.
    {
      std::string bytes, chosen, reason;
      CustomBackgroundInfo info;
      int skipped = -1;
      CHECK(ChooseCustomBackground(dir, list, false, list[1], 42,
                                   &bytes, &info, &chosen, &skipped,
                                   &reason) &&
            chosen == list[1] && bytes == bodies[1] && skipped == 0);
    }
    // توزيع عشوائي: أول التبديلة على 4000 بذرة يصيب
    // كل خانة من 4 ضمن حد واسع (حتمي mt19937_64).
    {
      int counts[4] = {0, 0, 0, 0};
      bool perm_ok = true;
      for (std::uint64_t seed = 1; seed <= 4000; ++seed) {
        auto order = CustomBackgroundPickOrder(4, seed * 2654435761ULL);
        bool seen[4] = {false, false, false, false};
        for (size_t idx : order) {
          if (idx >= 4 || seen[idx]) perm_ok = false;
          seen[idx] = true;
        }
        counts[order[0]]++;
      }
      CHECK(perm_ok);
      CHECK(counts[0] > 700 && counts[0] < 1300);
      CHECK(counts[1] > 700 && counts[1] < 1300);
      CHECK(counts[2] > 700 && counts[2] < 1300);
      CHECK(counts[3] > 700 && counts[3] < 1300);
      std::printf("NOTE random-first counts=%d,%d,%d,%d/4000\n",
                  counts[0], counts[1], counts[2], counts[3]);
    }
    // عشوائي حي الاختيار يصيب الثلاث كلها عبر بذور.
    {
      bool hit[3] = {false, false, false};
      for (std::uint64_t seed = 1; seed <= 300; ++seed) {
        std::string bytes, chosen, reason;
        CustomBackgroundInfo info;
        int skipped = 0;
        if (!ChooseCustomBackground(dir, list, true, list[0],
                                    seed * 40503ULL, &bytes, &info,
                                    &chosen, &skipped, &reason))
          chosen.clear();
        for (size_t i = 0; i < 3; ++i)
          if (chosen == list[i]) hit[i] = true;
      }
      CHECK(hit[0] && hit[1] && hit[2]);
    }
    // فاسد في القائمة: العشوائي يتخطاه دائمًا لصالح.
    {
      std::string path = CustomBackgroundPath(dir, list[1]);
      { std::ofstream out(path, std::ios::binary); out << "corrupt!"; }
      bool ok = true;
      for (std::uint64_t seed = 1; seed <= 60 && ok; ++seed) {
        std::string bytes, chosen, reason;
        CustomBackgroundInfo info;
        int skipped = 0;
        ok = ChooseCustomBackground(dir, list, true, list[0],
                                    seed * 97ULL, &bytes, &info,
                                    &chosen, &skipped, &reason) &&
             chosen != list[1];
      }
      CHECK(ok);
      // ثابت على الفاسدة وحدها يسقط صريحًا.
      std::string bytes, chosen, reason;
      CustomBackgroundInfo info;
      int skipped = 0;
      CHECK(!ChooseCustomBackground(dir, list, false, list[1], 7,
                                    &bytes, &info, &chosen, &skipped,
                                    &reason));
    }
    // مفقود الكل: سقوط صريح لا انهيار.
    {
      RemoveCustomBackgroundItem(dir, list[0]);
      RemoveCustomBackgroundItem(dir, list[2]);
      std::string bytes, chosen, reason;
      CustomBackgroundInfo info;
      int skipped = 0;
      CHECK(!ChooseCustomBackground(dir, list, true, list[0], 7,
                                    &bytes, &info, &chosen, &skipped,
                                    &reason) &&
            skipped == 3);
    }
    // إفراغ يمسح المرقمة أيضًا.
    {
      std::string src = dir + "-list-source.png";
      { std::ofstream out(src, std::ios::binary); out << make_png("x"); }
      CustomBackgroundInfo info;
      std::string reason;
      std::vector<std::string> two = {"custom_background.png",
                                      "custom_background-2.png"};
      CHECK(AddCustomBackgroundToList(dir, src, two, &info, &reason));
      CHECK(info.stored_name == "custom_background-3.png");
      RemoveCustomBackground(dir);
      std::string stored;
      CHECK(!ReadCustomBackground(dir, "custom_background-3.png",
                                  &stored, &info, &reason) &&
            reason == "missing");
      std::filesystem::remove(src);
    }
    // هجرة: بروفايل صورة واحدة قديم بلا قائمة.
    {
      std::ofstream out(ProfilePath(dir), std::ios::trunc);
      out << "version=1\nbackground_type=custom_image\n"
             "custom_background=custom_background.jpg\n";
    }
    Profile migrated = LoadProfile(dir);
    CHECK(migrated.background_type == "custom_image");
    CHECK(migrated.custom_backgrounds.size() == 1);
    CHECK(migrated.custom_backgrounds[0] == "custom_background.jpg");
    CHECK(migrated.custom_background_random == false);
    // قائمة+عشوائي حفظ/استرجاع، ومختارة خارجها تُلحق.
    Profile lp;
    lp.background_type = "custom_image";
    lp.custom_background = "custom_background-3.png";
    lp.custom_backgrounds = {"custom_background.png",
                             "custom_background-2.png"};
    lp.custom_background_random = true;
    SaveProfile(dir, lp);
    Profile lp2 = LoadProfile(dir);
    CHECK(lp2.custom_backgrounds.size() == 3);
    CHECK(lp2.custom_background == "custom_background-3.png");
    CHECK(lp2.custom_background_random == true);
    // نوع مخصص بقائمة فارغة/فاسدة يسقط للافتراضي.
    {
      std::ofstream out(ProfilePath(dir), std::ios::trunc);
      out << "version=1\nbackground_type=custom_image\n"
             "custom_background_list=../../etc/passwd\n"
             "custom_background_random=true\n";
    }
    Profile empty_list = LoadProfile(dir);
    CHECK(empty_list.background_type == "brave");
    CHECK(empty_list.custom_backgrounds.empty());
    CHECK(empty_list.custom_background_random == false);
  }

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
           "background_color=#zzzzzz\nntp_shows=banana\n"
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

  // CORE-CUSTOMIZE-BACKGROUND: تحقق صيغ Brave الثلاث
  // بنيويًا ورفض الفاسد/الضخم/غير الصورة/الذيل، ونسخ
  // آمن للبروفايل وإزالة وهجرة نوع الخلفية.
  {
    auto png_chunk = [](const char* type, const std::string& data) {
      std::string out;
      unsigned int len = static_cast<unsigned int>(data.size());
      out += static_cast<char>(len >> 24);
      out += static_cast<char>(len >> 16);
      out += static_cast<char>(len >> 8);
      out += static_cast<char>(len);
      out += type;
      out += data;
      unsigned int crc = Crc32(
          reinterpret_cast<const unsigned char*>(out.data() + 4),
          4 + data.size());
      out += static_cast<char>(crc >> 24);
      out += static_cast<char>(crc >> 16);
      out += static_cast<char>(crc >> 8);
      out += static_cast<char>(crc);
      return out;
    };
    std::string ihdr(13, '\0');
    ihdr[3] = 2; ihdr[7] = 3;  // 2x3
    ihdr[8] = 8; ihdr[9] = 2;  // عمق 8 لون RGB
    std::string png = std::string("\x89PNG\r\n\x1a\n", 8) +
                      png_chunk("IHDR", ihdr) +
                      png_chunk("IDAT", "x") + png_chunk("IEND", "");
    CustomBackgroundInfo info;
    std::string reason;
    CHECK(ValidateCustomBackgroundImage(png, &info, &reason));
    CHECK(info.format == "png" && info.width == 2 && info.height == 3);
    CHECK(info.stored_name == "custom_background.png");
    std::string bad_crc = png;
    bad_crc[20] ^= 1;
    CHECK(!ValidateCustomBackgroundImage(bad_crc, &info, &reason) &&
          reason == "corrupt");
    CHECK(!ValidateCustomBackgroundImage(png + "tail", &info, &reason));
    CHECK(!ValidateCustomBackgroundImage(
        png.substr(0, png.size() - 5), &info, &reason));
    std::string big_ihdr = ihdr;
    big_ihdr[2] = 0x23;  // عرض 0x2302 > 8192
    std::string big_png = std::string("\x89PNG\r\n\x1a\n", 8) +
                          png_chunk("IHDR", big_ihdr) +
                          png_chunk("IDAT", "x") + png_chunk("IEND", "");
    CHECK(!ValidateCustomBackgroundImage(big_png, &info, &reason) &&
          reason == "dimensions");
    // JPEG بنيوي: SOI+APP0+SOF0(4x5)+SOS+EOI.
    std::string jpg = std::string("\xff\xd8\xff\xe0\x00\x04" "ab", 8) +
                      std::string("\xff\xc0\x00\x0b\x08\x00\x05\x00\x04"
                                  "\x01\x01\x11\x00", 13) +
                      std::string("\xff\xda\x00\x08\x01\x01\x00\x00"
                                  "\x3f\x00\x12\xff\x00\x34\xff\xd9", 16);
    CHECK(ValidateCustomBackgroundImage(jpg, &info, &reason));
    CHECK(info.format == "jpeg" && info.width == 4 && info.height == 5);
    CHECK(!ValidateCustomBackgroundImage(
        jpg.substr(0, jpg.size() - 2), &info, &reason));
    CHECK(!ValidateCustomBackgroundImage(jpg + "x", &info, &reason));
    // GIF89a 1x1 بصورة واحدة ومنهٍ أخير.
    std::string gif = "GIF89a";
    gif += std::string("\x01\x00\x01\x00\x00\x00\x00", 7);
    gif += std::string("\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00"
                       "\x02\x02\x44\x01\x00\x3b", 16);
    CHECK(ValidateCustomBackgroundImage(gif, &info, &reason));
    CHECK(info.format == "gif" && info.width == 1 && info.height == 1);
    CHECK(!ValidateCustomBackgroundImage(gif + "x", &info, &reason));
    CHECK(!ValidateCustomBackgroundImage("not an image", &info, &reason) &&
          reason == "unsupported-format");
    CHECK(!ValidateCustomBackgroundImage("", &info, &reason) &&
          reason == "empty");
    CHECK(!ValidateCustomBackgroundImage(
              std::string(kCustomBackgroundMaxBytes + 1, 'x'), &info,
              &reason) &&
          reason == "too-large");
    CHECK(Base64Encode("Man") == "TWFu");
    CHECK(Base64Encode("Ma") == "TWE=");
    CHECK(IsValidCustomBackgroundName("custom_background.jpg"));
    CHECK(!IsValidCustomBackgroundName("../profile.txt"));
    CHECK(!IsValidCustomBackgroundName("custom_background.webp"));
    // نسخ/قراءة/إزالة في بروفايل مؤقت، ورفض لا يمس السابق.
    std::string src = dir + "-source.png";
    std::filesystem::create_directories(dir);
    { std::ofstream out(src, std::ios::binary); out << png; }
    CHECK(InstallCustomBackground(dir, src, &info, &reason));
    std::string stored, rreason;
    CHECK(ReadCustomBackground(dir, info.stored_name, &stored, &info,
                               &rreason) &&
          stored == png);
    { std::ofstream out(src, std::ios::binary); out << "garbage"; }
    CHECK(!InstallCustomBackground(dir, src, &info, &reason));
    CHECK(ReadCustomBackground(dir, "custom_background.png", &stored,
                               &info, &rreason) &&
          stored == png);
    CHECK(!ReadCustomBackground(dir, "../profile.txt", &stored, &info,
                                &rreason));
    RemoveCustomBackground(dir);
    CHECK(!ReadCustomBackground(dir, "custom_background.png", &stored,
                                &info, &rreason) &&
          rreason == "missing");
    std::filesystem::remove(src);
    // حفظ/هجرة النوع: قديم بلون=color، مخصص بلا اسم
    // صالح=brave، وحفظ صريح يبقى.
    CHECK(Profile().background_type == "brave");
    CHECK(Profile().custom_background.empty());
    {
      std::ofstream out(ProfilePath(dir), std::ios::trunc);
      out << "version=1\nbackground_color=#000000\n";
    }
    CHECK(LoadProfile(dir).background_type == "color");
    {
      std::ofstream out(ProfilePath(dir), std::ios::trunc);
      out << "version=1\nbackground_type=custom_image\n"
             "custom_background=../../etc/passwd\n";
    }
    Profile trav = LoadProfile(dir);
    CHECK(trav.background_type == "brave");
    CHECK(trav.custom_background.empty());
    Profile cp;
    cp.background_type = "custom_image";
    cp.custom_background = "custom_background.gif";
    SaveProfile(dir, cp);
    Profile cp2 = LoadProfile(dir);
    CHECK(cp2.background_type == "custom_image");
    CHECK(cp2.custom_background == "custom_background.gif");
  }

  std::filesystem::remove_all(dir);
  std::printf("RESULT %s failures=%d\n", failures ? "FAIL" : "PASS",
              failures);
  return failures ? 1 : 0;
}
