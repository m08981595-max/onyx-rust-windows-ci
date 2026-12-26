// PINPR-02/03: وحدات محلل JSON ودلالة ختم applied في
// المضيف، بالمصفوفة المشتركة نفسها مع Rust
// (pinpr02_json_semantics_matrix_rust_side في
// extensions_stage5.rs): آخر مفتاح مكرر يغلب في كل
// مستوى، وUTF-8 فاسد وبديل وحيد وعمق فوق 100 غير
// مقروءة، وختم مستقبلي فوق هامش 120 ثانية تاريخي.
// يُبنى وحده:
//   clang++-23 -std=c++20 -O1 test-pinpr-json-unit.cc -o /tmp/tpju
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <string>
#include <sys/stat.h>
#include <tuple>
#include <utility>
#include <vector>

#include "stage7_json_path.h"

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

using namespace onyx_ext;

static const std::string kA(32, 'a');
static std::string Settings() {
  return "{\"" + kA +
         "\":{\"location\":1,\"path\":\"" + kA +
         "/1.0_0\",\"manifest\":{\"manifest_version\":3,"
         "\"name\":\"A\",\"version\":\"1.0\"}}}";
}
static JsonPathResult Pinned(const std::string& text) {
  return JsonAtPath(
      text, {"extensions", "toolbar", "pinned_extensions"});
}
static bool Readable(const std::string& text) {
  // نفس حكم PrefsFileReadable على نص مباشرة عبر ملف مؤقت.
  auto path = std::filesystem::temp_directory_path() /
              "onyx-pinpr-json-unit-prefs.json";
  {
    std::ofstream out(path, std::ios::binary | std::ios::trunc);
    out << text;
  }
  bool ok = PrefsFileReadable(path.string());
  std::error_code ec;
  std::filesystem::remove(path, ec);
  return ok;
}

int main() {
  const std::string settings = Settings();
  const std::string pinned_a =
      "\"toolbar\":{\"pinned_extensions\":[\"" + kA + "\"]}";
  // تكرار extensions آخره بلا pin: قائمة الأول لا تُقرأ.
  {
    std::string text =
        "{\"extensions\":{\"settings\":" + settings + "," + pinned_a +
        "},\"extensions\":{\"settings\":" + settings + "}}";
    auto r = Pinned(text);
    CHECK(r.valid && !r.found);
    CHECK(Readable(text));
  }
  // تكرار extensions آخره بـpin: هو الذي يغلب.
  {
    std::string text =
        "{\"extensions\":{\"settings\":" + settings +
        "},\"extensions\":{\"settings\":" + settings + "," + pinned_a +
        "}}";
    auto r = Pinned(text);
    CHECK(r.valid && r.found && r.is_string_array &&
          r.strings.size() == 1 && r.strings[0] == kA);
  }
  // تكرار toolbar آخره بلا pin.
  {
    std::string text = "{\"extensions\":{\"settings\":" + settings +
                       "," + pinned_a + ",\"toolbar\":{}}}";
    auto r = Pinned(text);
    CHECK(r.valid && !r.found);
    CHECK(Readable(text));
  }
  // تكرار toolbar ثانيه نص: شكل غير متوقع.
  {
    std::string text = "{\"extensions\":{\"settings\":" + settings +
                       "," + pinned_a + ",\"toolbar\":\"junk\"}}";
    CHECK(!Readable(text));
  }
  // تكرار pinned_extensions آخره يغلب باتجاهين.
  {
    std::string text =
        "{\"extensions\":{\"settings\":" + settings +
        ",\"toolbar\":{\"pinned_extensions\":[\"" + kA +
        "\"],\"pinned_extensions\":[]}}}";
    auto r = Pinned(text);
    CHECK(r.valid && r.found && r.strings.empty());
    std::string text2 =
        "{\"extensions\":{\"settings\":" + settings +
        ",\"toolbar\":{\"pinned_extensions\":[],"
        "\"pinned_extensions\":[\"" +
        kA + "\"]}}}";
    auto r2 = Pinned(text2);
    CHECK(r2.valid && r2.strings.size() == 1 && r2.strings[0] == kA);
  }
  // UTF-8 فاسد داخل سلسلة، وتتابع مقطوع، وoverlong،
  // وبديل مشفر CESU.
  for (const std::string& bad :
       {std::string("\xff\xfe", 2), std::string("\xc3", 1),
        std::string("\xc0\xaf", 2), std::string("\xed\xa0\x80", 3),
        std::string("\xf4\x90\x80\x80", 4)}) {
    std::string text = "{\"extensions\":{\"settings\":" + settings +
                       "," + pinned_a + "},\"x\":\"" + bad + "\"}";
    CHECK(!Pinned(text).valid);
    CHECK(!Readable(text));
  }
  // بديل وحيد عالٍ ومنخفض وعالٍ يليه غير منخفض.
  for (const char* esc : {"\\ud800", "\\udc00", "\\ud800A",
                          "\\ud800\\u0041"}) {
    std::string text = "{\"extensions\":{\"settings\":" + settings +
                       "," + pinned_a + "},\"x\":\"" + esc + "\"}";
    CHECK(!Pinned(text).valid);
    CHECK(!Readable(text));
  }
  // زوج بديل صحيح وUTF-8 عربي صحيح: مقروء.
  {
    std::string text = "{\"extensions\":{\"settings\":" + settings +
                       "," + pinned_a +
                       "},\"x\":\"\\ud83d\\ude00 \xd8\xb9\xd8\xb1"
                       "\xd8\xa8\xd9\x8a\"}";
    auto r = Pinned(text);
    CHECK(r.valid && r.strings.size() == 1 && r.strings[0] == kA);
    CHECK(Readable(text));
  }
  // عمق: جذر + 99 مصفوفة = 100 حاوية مقروء، و100
  // مصفوفة = 101 مرفوض، و150 مرفوض.
  for (auto [n, ok] : {std::pair{99, true}, std::pair{100, false},
                       std::pair{150, false}}) {
    std::string nest = std::string(n, '[') + std::string(n, ']');
    std::string text = "{\"extensions\":{\"settings\":" + settings +
                       "," + pinned_a + "},\"x\":" + nest + "}";
    CHECK(Pinned(text).valid == ok);
    CHECK(Readable(text) == ok);
  }
  // PINPR-03: ختم مستقبلي فوق الهامش تاريخي، وداخله
  // تطبيق حي غير ملتزم فعّال، والمعلقة دائمًا.
  {
    const long long now = 1700000000000LL;
    PinPending future{kA, true, true, now + 10LL * 365 * 24 * 3600 * 1000};
    CHECK(!PinPendingEffective(future, now, now));
    PinPending hour{kA, true, true, now + 3600 * 1000};
    CHECK(!PinPendingEffective(hour, now, now));
    PinPending inside{kA, true, true, now + 60 * 1000};
    CHECK(PinPendingEffective(inside, now, now));
    PinPending edge{kA, true, true,
                    now + kPinAppliedFutureToleranceMs};
    CHECK(PinPendingEffective(edge, now, now));
    PinPending past{kA, true, true, now - 1000};
    CHECK(!PinPendingEffective(past, now, now));
    CHECK(PinPendingEffective(past, now - 2000, now));
    PinPending pending{kA, false, false, -1};
    CHECK(PinPendingEffective(pending, now, now));
    PinPending nostamp{kA, true, true, -1};
    CHECK(!PinPendingEffective(nostamp, 0, now));
  }
// PINPRR-01/02: مصفوفة مشتركة حرفية مع Rust
  // (pinprr01_02_number_and_shape_matrix_rust_side):
  // أرقام فائضة، وشكل كامل، وأهلية location/مدمج.
  for (auto [num, ok] : std::vector<std::pair<std::string, bool>>{
       {"1e308", true},
       {"1e309", false},
       {"1.7976931348623157e308", true},
       {"1.7976931348623158e308", false},
       {"1.79769313486231579e308", true},
       {"1.7976931348623159e308", false},
       {"1.8e308", false},
       {"2e308", false},
       {"5e-324", true},
       {"4e-324", true},
       {"2.4e-324", true},
       {"1e-999", true},
       {"0e999", true},
       {"0.0e999", true},
       {"-0e999", true},
       {"1e999", false},
       {"1e400", false},
       {"-1e999", false},
       {"9999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999", false},
       {"100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000", true},
       {"1000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000", false},
       {"0.00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000001", true},
       {"123456789012345678901234567890", true},
       {"18446744073709551615", true},
       {"18446744073709551616", true},
       {"1e-308", true},
       {"2.2250738585072014e-308", true},
       {"-1e308", true},
       {"0e-999", true}}) {
    for (const std::string& text :
         {"{\"x\":" + num + "}",
          "{\"extensions\":{\"settings\":{\"" + kA +
              "\":{\"location\":1,\"manifest\":{\"v\":" + num +
              "}}}}}",
          "{\"x\":[1," + num + ",2]}"}) {
      CHECK(Readable(text) == ok);
      CHECK(Pinned(text).valid == ok);
    }
  }
  for (auto [entry, readable, eligible] :
       std::vector<std::tuple<std::string, bool, bool>>{
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", true, true},
       {"{\"location\":5,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", true, false},
       {"{\"location\":10,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", true, false},
       {"{\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", true, true},
       {"{\"location\":5.0,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false},
       {"{\"location\":5e0,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false},
       {"{\"location\":-1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false},
       {"{\"location\":\"1\",\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false},
       {"{\"location\":null,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false},
       {"{\"location\":1e999,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false},
       {"{\"location\":18446744073709551616,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false},
       {"{\"location\":18446744073709551615,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", true, true},
       {"{\"location\":-0,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"state\":-1}", false, false},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"state\":1.0}", false, false},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"state\":0}", true, true},
       {"{\"location\":1,\"path\":5,\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":\"x\"}", false, false},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"from_webstore\":\"yes\"}", false, false},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":\"x\"}", false, false},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":[-1]}", false, false},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":[1.0]}", false, false},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":1}", true, true},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":[1,2]}", true, true},
       {"{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":-1}", false, false},
       {"\"junk\"", false, false},
       {"null", false, false}}) {
    std::string text = "{\"extensions\":{\"settings\":{\"" + kA +
                       "\":" + entry + "}}}";
    CHECK(Readable(text) == readable);
    CHECK(PinEligibleInPrefsText(text, kA) == eligible);
  }
  CHECK(!Readable("{\"extensions\":{\"ui\":"
                  "{\"developer_mode\":\"yes\"}}}"));
  CHECK(Readable("{\"extensions\":{\"ui\":"
                 "{\"developer_mode\":true}}}"));
  for (const char* bad : {"\"junk\"", "null", "[]"}) {
    std::string text =
        std::string("{\"extensions\":{\"settings\":") + bad + "}}";
    CHECK(!Readable(text));
  }
  {
    std::string dup_ok = "{\"extensions\":{\"settings\":{\"" + kA +
                         "\":{\"location\":5.0,\"location\":1}}}}";
    CHECK(Readable(dup_ok));
    CHECK(PinEligibleInPrefsText(dup_ok, kA));
    std::string dup_bad = "{\"extensions\":{\"settings\":{\"" + kA +
                          "\":{\"location\":1,\"location\":5.0}}}}";
    CHECK(!Readable(dup_bad));
    const std::string builtin = "mnojpmjdmbbfmejpflffifhffcmidifd";
    std::string text = "{\"extensions\":{\"settings\":{\"" + builtin +
                       "\":{\"location\":1,\"path\":\"x\","
                       "\"manifest\":{}}}}}";
    CHECK(Readable(text));
    CHECK(!PinEligibleInPrefsText(text, builtin));
    CHECK(IsBuiltinComponentId(builtin));
  }
  // PINPRRR-01/02: مصفوفة تعارض مشتركة حرفية مع
  // Rust (pinprrr01_conflict_matrix_rust_side) على
  // PinSurfaceIds المشحونة: حالات كل سجل [غير
  // مقروء، بلا إدخال، إدخال فارغ، location
  // 1/2/5/10] × مثلها؛ E مؤهل I غير مؤهل U مجهول.
  // سطح legacy وpending=1 للمؤهل وحده (يتيم pending
  // لا سطح له)، وسطح قائمة التفضيل للمؤهل والمجهول.
  {
    auto doc = [](int c, bool pinned_list) {
      std::string entry;
      if (c == -2)
        return std::string(
                   "{\"extensions\":{\"settings\":{\"") +
               kA + "\":{\"location\":5.0}}}}";
      if (c == 0) entry = "\"" + kA + "\":{}";
      if (c > 0)
        entry = "\"" + kA + "\":{\"location\":" +
                std::to_string(c) + "}";
      std::string toolbar =
          pinned_list
              ? ",\"toolbar\":{\"pinned_extensions\":[\"" + kA +
                    "\"]}"
              : "";
      return "{\"extensions\":{\"settings\":{" + entry + "}" +
             toolbar + "}}";
    };
    const int cases[7] = {-2, -1, 0, 1, 2, 5, 10};
    // IMMR: الإدخال الفارغ شاهد قبر إزالة غير مؤهل
    // في سجله الحاسم كما Rust حرفيًا.
    const char* expected[7] = {"UIIEEII", "UIIEEII", "IIIEEII",
                               "EEIEEII", "EEIEEII", "IIIEEII",
                               "IIIEEII"};
    auto prof = std::filesystem::temp_directory_path() /
                "onyx-pinprrr-matrix-profile";
    std::error_code ec;
    std::filesystem::remove_all(prof, ec);
    std::filesystem::create_directories(prof / "Default");
    auto write = [&](const std::filesystem::path& path,
                     const std::string& text) {
      std::ofstream out(path, std::ios::binary | std::ios::trunc);
      out << text;
    };
    for (int pi = 0; pi < 7; ++pi) {
      for (int si = 0; si < 7; ++si) {
        char want = expected[pi][si];
        write(prof / "Default" / "Preferences",
              doc(cases[pi], false));
        write(prof / "Default" / "Secure Preferences",
              doc(cases[si], false));
        write(prof / "extensions-pinned.txt", kA + "\n");
        std::filesystem::remove(
            prof / "extensions-pin-pending.txt", ec);
        CHECK((PinSurfaceIds(prof.string()).count(kA) > 0) ==
              (want == 'E'));
        CHECK(LegacyPinEligible(prof.string(), kA) ==
              (want == 'E'));
        std::filesystem::remove(prof / "extensions-pinned.txt",
                                ec);
        write(prof / "extensions-pin-pending.txt", kA + "\t1\n");
        CHECK((PinSurfaceIds(prof.string()).count(kA) > 0) ==
              (want == 'E'));
        std::filesystem::remove(
            prof / "extensions-pin-pending.txt", ec);
        if (cases[pi] != -2) {
          write(prof / "Default" / "Preferences",
                doc(cases[pi], true));
          CHECK((PinSurfaceIds(prof.string()).count(kA) > 0) ==
                (want != 'I'));
        }
      }
    }
    // Secure غير مقروء بصور أخرى مع legacy في
    // Preferences location=1: سطحه قائم؛ وتعـارض
    // Preferences=1/Secure=5 بقائمة [a]: لا سطح
    // فاتجاه التبديل تثبيت كما Rust.
    write(prof / "Default" / "Preferences", doc(1, false));
    write(prof / "extensions-pinned.txt", kA + "\n");
    for (const char* bad :
         {"{\"x\":1e999}", "{\"extensions\":{\"settings\":"
          "\"junk\"}}",
          "{corrupt"}) {
      write(prof / "Default" / "Secure Preferences", bad);
      CHECK(PinSurfaceIds(prof.string()).count(kA) == 1);
    }
    std::filesystem::remove(prof / "extensions-pinned.txt", ec);
    write(prof / "Default" / "Preferences", doc(1, true));
    write(prof / "Default" / "Secure Preferences", doc(5, false));
    CHECK(PinSurfaceIds(prof.string()).count(kA) == 0);
    std::filesystem::remove_all(prof, ec);
  }
  // PINPRRRR-01/03: مصفوفة أخطاء مشتركة حرفية مع
  // Rust (pinprrrr01_fs_error_matrix_rust_side):
  // غياب ENOENT وحده (غياب/رابط مكسور) مقروء غائب،
  // وكل خطأ آخر (حلقة ELOOP/مجلد/فارغ/فاسد/ENOTDIR
  // Default ملف أو حلقة) غير مقروء: سطح ورفض تبديل
  // بلا نية. EACCES لا يُمارس root هنا كما Rust.
  {
    namespace fs = std::filesystem;
    auto prof = fs::temp_directory_path() / "onyx-pinprrrr-fs-profile";
    std::error_code ec;
    auto write = [&](const fs::path& path, const std::string& text) {
      std::ofstream out(path, std::ios::binary | std::ios::trunc);
      out << text;
    };
    auto seed = [&]() {
      fs::remove_all(prof, ec);
      fs::create_directories(prof / "Default");
      write(prof / "Default" / "Preferences",
            "{\"extensions\":{\"settings\":{\"" + kA +
                "\":{\"location\":1,\"manifest\":"
                "{\"manifest_version\":3,\"name\":\"A\","
                "\"version\":\"1.0\"}}},\"toolbar\":"
                "{\"pinned_extensions\":[\"" +
                kA + "\"]}}}");
    };
    for (const char* shape :
         {"absent", "broken", "loop", "dir", "empty", "corrupt", "fifo"}) {
      seed();
      auto secure = prof / "Default" / "Secure Preferences";
      std::string s = shape;
      if (s == "broken")
        fs::create_symlink(prof / "no-such-target", secure, ec);
      if (s == "loop") fs::create_symlink(secure, secure, ec);
      if (s == "dir") fs::create_directories(secure);
      if (s == "empty") write(secure, "");
      if (s == "corrupt") write(secure, "{corrupt");
      if (s == "fifo") ::mkfifo(secure.c_str(), 0600);
      bool readable = s == "absent" || s == "broken";
      CHECK(PrefsFileReadable(secure.string()) == readable);
      CHECK(PinSurfaceIds(prof.string()).count(kA) == 1);
      PinToggleDecision decision =
          DecidePinToggle(prof.string(), kA);
      CHECK(decision == (readable
                             ? PinToggleDecision::kUnpin
                             : PinToggleDecision::
                                   kRefusedPrefsUnreadable));
    }
    // Preferences نفسها بحلقة/مجلد/مكسور، وسطح
    // legacy من Secure المؤهل.
    for (const char* shape : {"absent", "broken", "loop", "dir"}) {
      fs::remove_all(prof, ec);
      fs::create_directories(prof / "Default");
      write(prof / "Default" / "Secure Preferences",
            "{\"extensions\":{\"settings\":{\"" + kA +
                "\":{\"location\":1,\"manifest\":"
                "{\"manifest_version\":3,\"name\":\"A\","
                "\"version\":\"1.0\"}}}}}");
      write(prof / "extensions-pinned.txt", kA + "\n");
      auto prefs = prof / "Default" / "Preferences";
      std::string s = shape;
      if (s == "broken")
        fs::create_symlink(prof / "no-such-target", prefs, ec);
      if (s == "loop") fs::create_symlink(prefs, prefs, ec);
      if (s == "dir") fs::create_directories(prefs);
      bool readable = s == "absent" || s == "broken";
      CHECK(PrefsFileReadable(prefs.string()) == readable);
      CHECK(PinSurfaceIds(prof.string()).count(kA) == 1);
      CHECK(DecidePinToggle(prof.string(), kA) ==
            (readable ? PinToggleDecision::kUnpin
                      : PinToggleDecision::
                            kRefusedPrefsUnreadable));
    }
    // ENOTDIR بنيوي: Default ملف أو حلقة.
    for (const char* shape : {"file", "loop"}) {
      fs::remove_all(prof, ec);
      fs::create_directories(prof);
      if (std::string(shape) == "file")
        write(prof / "Default", "x");
      else
        fs::create_symlink(prof / "Default", prof / "Default", ec);
      CHECK(!PrefsFileReadable(
          (prof / "Default" / "Preferences").string()));
      CHECK(!PrefsFileReadable(
          (prof / "Default" / "Secure Preferences").string()));
      CHECK(PinSurfaceIds(prof.string()).count(kA) == 0);
      CHECK(DecidePinToggle(prof.string(), kA) ==
            PinToggleDecision::kRefusedPrefsUnreadable);
    }
    // ملفا pin حلقة/مجلد: رفض pin-files، ومكسور مقروء.
    for (const char* file :
         {"extensions-pinned.txt", "extensions-pin-pending.txt"}) {
      for (const char* shape : {"loop", "dir", "broken"}) {
        seed();
        auto path = prof / file;
        std::string s = shape;
        if (s == "loop") fs::create_symlink(path, path, ec);
        if (s == "dir") fs::create_directories(path);
        if (s == "broken")
          fs::create_symlink(prof / "no-such-target", path, ec);
        bool readable = s == "broken";
        CHECK(PinFilesReadable(prof.string()) == readable);
        CHECK(DecidePinToggle(prof.string(), kA) ==
              (readable ? PinToggleDecision::kUnpin
                        : PinToggleDecision::
                              kRefusedPinFilesUnreadable));
      }
    }
    // PINPRRRR-03: تعارض Secure مكوّن رفض ineligible
    // عند الكتابة، وعكسه سطح مثبّت فكّه مسموح،
    // وبوابة applied تسقط نية تثبيت غير مؤهل ولو
    // applied فعّالة، وفكّها لا يسقط أبدًا.
    seed();
    write(prof / "Default" / "Secure Preferences",
          "{\"extensions\":{\"settings\":{\"" + kA +
              "\":{\"location\":5}}}}");
    CHECK(PinSurfaceIds(prof.string()).count(kA) == 0);
    CHECK(DecidePinToggle(prof.string(), kA) ==
          PinToggleDecision::kRefusedIneligible);
    PinPending applied_pin{kA, true, true, NowMs()};
    CHECK(PinIntentDroppedIneligible(
        applied_pin, PinEligibilityForProfile(prof.string(), kA)));
    PinPending applied_unpin{kA, false, true, NowMs()};
    CHECK(!PinIntentDroppedIneligible(
        applied_unpin,
        PinEligibilityForProfile(prof.string(), kA)));
    PinPending pending_pin{kA, true, false, -1};
    CHECK(PinIntentDroppedIneligible(
        pending_pin, PinEligibilityForProfile(prof.string(), kA)));
    // عكسي: Preferences مكوّن وSecure مؤهل وقائمة.
    write(prof / "Default" / "Preferences",
          "{\"extensions\":{\"settings\":{\"" + kA +
              "\":{\"location\":5}},\"toolbar\":"
              "{\"pinned_extensions\":[\"" +
              kA + "\"]}}}");
    write(prof / "Default" / "Secure Preferences",
          "{\"extensions\":{\"settings\":{\"" + kA +
              "\":{\"location\":1}}}}");
    CHECK(PinSurfaceIds(prof.string()).count(kA) == 1);
    CHECK(DecidePinToggle(prof.string(), kA) ==
          PinToggleDecision::kUnpin);
    CHECK(!PinIntentDroppedIneligible(
        applied_pin, PinEligibilityForProfile(prof.string(), kA)));
    fs::remove_all(prof, ec);
  }
  // PINPRRRR-02 حضور مشترك: صور الاسم وحده في
  // الشجرتين لا تصنع سطح legacy ولا تبديلًا في
  // المضيف كما Rust (الحسم/الإبقاء Rust وحده بدلالة
  // manifest الصالح في وحدته).
  {
    namespace fs = std::filesystem;
    auto prof = fs::temp_directory_path() / "onyx-pinprrrr-presence";
    std::error_code ec;
    auto write = [&](const fs::path& path, const std::string& text) {
      fs::create_directories(path.parent_path());
      std::ofstream out(path, std::ios::binary | std::ios::trunc);
      out << text;
    };
    const char* shapes[] = {"disk-empty", "disk-file", "disk-broken",
                            "disk-loop", "disk-corrupt", "disk-valid",
                            "manual-empty", "manual-file",
                            "manual-broken", "manual-loop",
                            "manual-corrupt", "manual-valid"};
    int index = 0;
    for (const char* shape_c : shapes) {
      std::string shape = shape_c;
      std::string id(1, static_cast<char>('a' + index % 16));
      id += std::string(31, 'a');
      ++index;
      fs::remove_all(prof, ec);
      fs::create_directories(prof / "Default");
      write(prof / "Default" / "Preferences",
            "{\"extensions\":{\"settings\":{},\"toolbar\":"
            "{\"pinned_extensions\":[]}}}");
      write(prof / "extensions-pinned.txt", id + "\n");
      bool disk = shape.rfind("disk-", 0) == 0;
      auto base = disk ? prof / "Default" / "Extensions" / id
                       : prof / "extensions" / id;
      if (shape.find("empty") != std::string::npos)
        fs::create_directories(base);
      if (shape.find("file") != std::string::npos) write(base, "x");
      if (shape.find("broken") != std::string::npos) {
        fs::create_directories(base.parent_path());
        fs::create_symlink(prof / "no-such-target", base, ec);
      }
      if (shape.find("loop") != std::string::npos) {
        fs::create_directories(base.parent_path());
        fs::create_symlink(base, base, ec);
      }
      if (shape.find("corrupt") != std::string::npos)
        write(base / "1.0_0" / "manifest.json", "{bad");
      if (shape.find("valid") != std::string::npos)
        write(base / "1.0_0" / "manifest.json",
              "{\"manifest_version\":3,\"name\":\"P\","
              "\"version\":\"1.0\"}");
      CHECK(PinSurfaceIds(prof.string()).count(id) == 0);
      CHECK(DecidePinToggle(prof.string(), id) ==
            PinToggleDecision::kRefusedIneligible);
    }
    fs::remove_all(prof, ec);
  }
  // PINPRRRRR-01 alias: كتابة المضيف ذرية بمؤقت
  // حصري وrename يستبدل مدخل الهدف نفسه، وتجسيد
  // alias الملفات الأربعة ببايتاته قبل التبديل/
  // المزامنة، فلا يفسد هدف رابط صالح/hardlink ولا
  // تضيع نية. مرآة pinprrrrrr01_alias_matrix_rust_side.
  {
    namespace fs = std::filesystem;
    auto prof = fs::temp_directory_path() / "onyx-pinprrrrrr-alias";
    std::error_code ec;
    auto write = [&](const fs::path& path, const std::string& text) {
      fs::create_directories(path.parent_path());
      std::ofstream out(path, std::ios::binary | std::ios::trunc);
      out << text;
    };
    auto read = [&](const fs::path& path) {
      std::ifstream in(path, std::ios::binary);
      std::ostringstream ss;
      ss << in.rdbuf();
      return ss.str();
    };
    const std::string prefs_doc =
        "{\"extensions\":{\"settings\":{\"" + kA +
        "\":{\"location\":1,\"manifest\":{\"manifest_version\":3,"
        "\"name\":\"A\",\"version\":\"1.0\"}}},\"toolbar\":"
        "{\"pinned_extensions\":[\"" +
        kA + "\"]}}}";
    const std::string secure_doc = "{\"extensions\":{\"settings\":{}}}";
    auto seed = [&]() {
      fs::remove_all(prof, ec);
      fs::create_directories(prof / "Default");
      write(prof / "Default" / "Preferences", prefs_doc);
      write(prof / "Default" / "Secure Preferences", secure_doc);
      write(prof / "extensions-pinned.txt", "junk-legacy\n");
      write(prof / "other.txt", "sentinel-other\n");
    };
    // pending alias إلى كل هدف × رابط/hardlink:
    // تجسيد ثم كتابة نية فكّ، والهدف حرفيًا.
    for (const char* target_name :
         {"prefs", "secure", "legacy", "other"}) {
      for (bool hard : {false, true}) {
        seed();
        std::string name = target_name;
        fs::path target = name == "prefs"
                              ? prof / "Default" / "Preferences"
                          : name == "secure"
                              ? prof / "Default" / "Secure Preferences"
                          : name == "legacy"
                              ? prof / "extensions-pinned.txt"
                              : prof / "other.txt";
        std::string target_bytes = read(target);
        auto pending = prof / "extensions-pin-pending.txt";
        if (hard)
          fs::create_hard_link(target, pending, ec);
        else
          fs::create_symlink(target, pending, ec);
        CHECK(!ec);
        CHECK(MaterializePinAliases(prof.string()) >= 1);
        CHECK(read(target) == target_bytes);
        CHECK(!fs::is_symlink(pending));
        CHECK(fs::hard_link_count(pending, ec) == 1);
        CHECK(DecidePinToggle(prof.string(), kA) ==
              PinToggleDecision::kUnpin);
        std::vector<std::string> segments;
        std::string current = read(pending);
        if (!current.empty() && current.back() != '\n')
          current += "\n";
        segments.push_back(current);
        segments.push_back(kA + "\t0\n");
        CHECK(WriteSegments(pending.string(), segments));
        CHECK(read(target) == target_bytes);
        CHECK(read(pending).find(kA + "\t0") != std::string::npos);
        CHECK(PinSurfaceIds(prof.string()).count(kA) == 0);
      }
    }
    // كتابة ذرية وحدها بلا تجسيد سابق تستبدل الرابط
    // نفسه وتحفظ الهدف (pending -> Preferences).
    seed();
    {
      auto pending = prof / "extensions-pin-pending.txt";
      fs::create_symlink(prof / "Default" / "Preferences", pending, ec);
      CHECK(WriteSegments(pending.string(), {kA + "\t0\n"}));
      CHECK(read(prof / "Default" / "Preferences") == prefs_doc);
      CHECK(!fs::is_symlink(pending));
      CHECK(read(pending) == kA + "\t0\n");
    }
    // كل ملف من الأربعة alias إلى ملف آخر × رابط/
    // hardlink يُجسَّد ببايتاته والهدف حرفيًا.
    for (const char* file_name :
         {"prefs", "secure", "legacy", "pending"}) {
      for (bool hard : {false, true}) {
        seed();
        write(prof / "extensions-pin-pending.txt", "junk-pending\n");
        std::string name = file_name;
        fs::path file = name == "prefs"
                            ? prof / "Default" / "Preferences"
                        : name == "secure"
                            ? prof / "Default" / "Secure Preferences"
                        : name == "legacy"
                            ? prof / "extensions-pinned.txt"
                            : prof / "extensions-pin-pending.txt";
        std::string content = read(file);
        write(prof / "other.txt", content);
        fs::remove(file, ec);
        if (hard)
          fs::create_hard_link(prof / "other.txt", file, ec);
        else
          fs::create_symlink(prof / "other.txt", file, ec);
        CHECK(!ec);
        CHECK(MaterializeAliasFile(file.string()) ==
              AliasMaterialize::kMaterialized);
        CHECK(read(prof / "other.txt") == content);
        CHECK(read(file) == content);
        CHECK(!fs::is_symlink(file));
        CHECK(fs::hard_link_count(file, ec) == 1);
      }
    }
    // رابط مكسور لا يُجسَّد ويبقى دلالة غائب مقروء.
    seed();
    {
      auto secure = prof / "Default" / "Secure Preferences";
      fs::remove(secure, ec);
      fs::create_symlink(prof / "no-such-target", secure, ec);
      CHECK(MaterializeAliasFile(secure.string()) ==
            AliasMaterialize::kNoAlias);
      CHECK(fs::is_symlink(secure));
      CHECK(PrefsFileReadable(secure.string()));
    }
    // alias على اسم المؤقت المتوقع القديم لا يُتبع.
    seed();
    {
      fs::create_symlink(
          prof / "other.txt",
          prof / "extensions-pin-pending.tmp-onyx-ext", ec);
      auto pending = prof / "extensions-pin-pending.txt";
      CHECK(WriteSegments(pending.string(), {kA + "\t0\n"}));
      CHECK(read(prof / "other.txt") == "sentinel-other\n");
      CHECK(read(pending) == kA + "\t0\n");
    }
    fs::remove_all(prof, ec);
  }
  // PINPRRRRRR-01: حفظ صلاحيات الهدف بحد أدنى
  // للمالك 0600 (mode|0600) في الكتابة الذرية
  // والتجسيد معًا، بلا توسيع مجموعة/other،
  // والعادية 0644/0600 محفوظة حرفيًا. هنا بتّات
  // الصلاحيات؛ القراءة الفعلية كمالك nobody لهدف
  // مملوك لغيرنا تُثبت خارج الوحدة (عملية الاختبار
  // root فتقرأ رغم البتّات). مرآة
  // pinprrrrrr01_owner_mode_floor_rust_side.
  {
    namespace fs = std::filesystem;
    auto prof = fs::temp_directory_path() / "onyx-pinprrrrrr-mode";
    std::error_code ec;
    auto write = [&](const fs::path& path, const std::string& text) {
      fs::create_directories(path.parent_path());
      std::ofstream out(path, std::ios::binary | std::ios::trunc);
      out << text;
    };
    auto read = [&](const fs::path& path) {
      std::ifstream in(path, std::ios::binary);
      std::ostringstream ss;
      ss << in.rdbuf();
      return ss.str();
    };
    auto mode_of = [&](const fs::path& path) {
      struct stat st {};
      ::stat(path.c_str(), &st);
      return static_cast<mode_t>(st.st_mode & 0777);
    };
    auto set_mode = [&](const fs::path& path, mode_t mode) {
      ::chmod(path.c_str(), mode);
    };
    const std::string prefs_doc =
        "{\"extensions\":{\"settings\":{\"" + kA +
        "\":{\"location\":1,\"manifest\":{\"manifest_version\":3,"
        "\"name\":\"A\",\"version\":\"1.0\"}}},\"toolbar\":"
        "{\"pinned_extensions\":[\"" +
        kA + "\"]}}}";
    const std::string secure_doc = "{\"extensions\":{\"settings\":{}}}";
    auto seed = [&]() {
      fs::remove_all(prof, ec);
      fs::create_directories(prof / "Default");
      write(prof / "Default" / "Preferences", prefs_doc);
      write(prof / "Default" / "Secure Preferences", secure_doc);
      write(prof / "extensions-pinned.txt", "junk-legacy\n");
    };
    // أ: كتابة ذرية مباشرة فوق قائم بكل صورة.
    for (mode_t mode :
         {0044, 0444, 0004, 0000, 0200, 0400, 0600, 0644, 0640, 0777, 0755,
          0022}) {
      seed();
      auto pending = prof / "extensions-pin-pending.txt";
      write(pending, "junk\n");
      set_mode(pending, mode);
      CHECK(WriteFileAtomic(pending.string(), "intent\n"));
      CHECK(mode_of(pending) == (mode | 0600));
      CHECK((mode_of(pending) & 0077) == (mode & 0077));
      CHECK(read(pending) == "intent\n");
    }
    // غياب الهدف 0600 كما كان.
    seed();
    {
      auto pending = prof / "extensions-pin-pending.txt";
      CHECK(WriteFileAtomic(pending.string(), "intent\n"));
      CHECK(mode_of(pending) == 0600);
    }
    // ب: تجسيد alias إلى هدف بكل صورة؛ الهدف
    // ببايتاته وصلاحياته حرفيًا.
    for (mode_t mode : {0044, 0444, 0004, 0000, 0200, 0400, 0644, 0600}) {
      seed();
      auto target = prof / "other.txt";
      write(target, "junk-pending\n");
      set_mode(target, mode);
      auto pending = prof / "extensions-pin-pending.txt";
      fs::create_symlink(target, pending, ec);
      CHECK(!ec);
      CHECK(MaterializeAliasFile(pending.string()) ==
            AliasMaterialize::kMaterialized);
      CHECK(mode_of(pending) == (mode | 0600));
      CHECK(!fs::is_symlink(pending));
      CHECK(read(pending) == "junk-pending\n");
      CHECK(mode_of(target) == mode);
      CHECK(read(target) == "junk-pending\n");
    }
    // hardlink بصلاحيات 0044 يُجسَّد 0644 والمدخل
    // الآخر يبقى 0044.
    seed();
    {
      auto target = prof / "other.txt";
      write(target, "junk-pending\n");
      set_mode(target, 0044);
      auto pending = prof / "extensions-pin-pending.txt";
      fs::create_hard_link(target, pending, ec);
      CHECK(!ec);
      CHECK(MaterializeAliasFile(pending.string()) ==
            AliasMaterialize::kMaterialized);
      CHECK(mode_of(pending) == 0644);
      CHECK(mode_of(target) == 0044);
      CHECK(read(target) == "junk-pending\n");
    }
    // ج: الملفات الأربعة معًا alias إلى أهداف
    // 0044/0004/0000/0200.
    seed();
    {
      std::vector<std::tuple<fs::path, std::string, mode_t>> cases = {
          {prof / "Default" / "Preferences", prefs_doc, 0044},
          {prof / "Default" / "Secure Preferences", secure_doc, 0004},
          {prof / "extensions-pinned.txt", "junk-legacy\n", 0000},
          {prof / "extensions-pin-pending.txt", "junk-pending\n", 0200}};
      std::vector<fs::path> targets;
      for (size_t i = 0; i < cases.size(); ++i) {
        auto& [file, content, mode] = cases[i];
        auto target = prof / ("target-" + std::to_string(i) + ".txt");
        write(target, content);
        set_mode(target, mode);
        fs::remove(file, ec);
        fs::create_symlink(target, file, ec);
        CHECK(!ec);
        targets.push_back(target);
      }
      CHECK(MaterializePinAliases(prof.string()) == 4);
      for (size_t i = 0; i < cases.size(); ++i) {
        auto& [file, content, mode] = cases[i];
        CHECK(mode_of(file) == (mode | 0600));
        CHECK(read(file) == content);
        CHECK(mode_of(targets[i]) == mode);
        CHECK(read(targets[i]) == content);
      }
    }
    // د: نية الفكّ لا تضيع عبر alias إلى هدف
    // فارغ 0044/0004: تجسيد مقروء التصنيف، قرار
    // فكّ، كتابة نية، سطح فارغ، هدف حرفيًا.
    for (mode_t mode : {0044, 0004}) {
      seed();
      auto target = prof / "other.txt";
      write(target, "");
      set_mode(target, mode);
      auto pending = prof / "extensions-pin-pending.txt";
      fs::create_symlink(target, pending, ec);
      CHECK(!ec);
      CHECK(MaterializePinAliases(prof.string()) >= 1);
      std::string bytes;
      CHECK(ReadClassifiedFile(pending.string(), &bytes) ==
            ClassifiedRead::kPresent);
      CHECK(mode_of(pending) == (mode | 0600));
      CHECK(DecidePinToggle(prof.string(), kA) ==
            PinToggleDecision::kUnpin);
      CHECK(WriteSegments(pending.string(), {kA + "\t0\n"}));
      CHECK(PinSurfaceIds(prof.string()).count(kA) == 0);
      CHECK(mode_of(target) == mode);
      CHECK(read(target).empty());
    }
    // هـ: pending قائم مقروء لمالكه 0400 يخرج
    // 0600 بعد كتابة النية، والعادية محفوظة.
    for (auto [mode, expected] :
         {std::pair<mode_t, mode_t>{0400, 0600}, {0644, 0644},
          {0600, 0600}, {0640, 0640}}) {
      seed();
      auto pending = prof / "extensions-pin-pending.txt";
      write(pending, "junk-pending\n");
      set_mode(pending, mode);
      CHECK(DecidePinToggle(prof.string(), kA) ==
            PinToggleDecision::kUnpin);
      CHECK(WriteSegments(
          pending.string(), {"junk-pending\n", kA + "\t0\n"}));
      CHECK(mode_of(pending) == expected);
      CHECK(read(pending).find(kA + "\t0") != std::string::npos);
    }
    fs::remove_all(prof, ec);
  }
  std::printf("SUMMARY failures=%d\n", failures);
  return failures ? 1 : 0;
}
