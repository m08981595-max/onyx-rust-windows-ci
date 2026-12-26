// CORE-EXT-POPUP-ADAPTIVE وحدات حساب حجم فقاعة
// popup: حدّا الأصل 25x25..800x600، افتراضي قبل
// القياس، حبس النافذة الحية، والتصاق المرساة
// LTR/RTL وإعادة الموضعة عند تغير عرض النافذة.
// يُبنى وحده:
//   clang++-23 -std=c++20 -O1 \
//     test-ext-popup-size-unit.cc -o /tmp/tepsu
#include <cstdio>

#include "ext_popup_size.h"

static int failures = 0;
static int checks = 0;
#define CHECK(cond)                                                     \
  do {                                                                  \
    ++checks;                                                           \
    if (!(cond)) {                                                      \
      std::printf("FAIL %s:%d %s\n", __FILE__, __LINE__, #cond);        \
      ++failures;                                                       \
    } else {                                                            \
      std::printf("PASS %s\n", #cond);                                  \
    }                                                                   \
  } while (0)

int main() {
  using namespace onyx_ext_popup;
  // حدّا الأصل حرفيًا.
  CHECK(kMinWidth == 25 && kMinHeight == 25);
  CHECK(kMaxWidth == 800 && kMaxHeight == 600);
  // حبس المحتوى: صغير يصعد للحد الأدنى، وكبير
  // ينزل للسقف، وضمن الحدود كما هو، وفاسد صفر.
  CHECK(ClampContentWidth(10) == 25);
  CHECK(ClampContentHeight(10) == 25);
  CHECK(ClampContentWidth(1000) == 800);
  CHECK(ClampContentHeight(900) == 600);
  CHECK(ClampContentWidth(180) == 180);
  CHECK(ClampContentHeight(120) == 120);
  CHECK(ClampContentWidth(0) == 0);
  CHECK(ClampContentHeight(-5) == 0);

  // نافذة مجس 1280x800، مرساة أيقونة يمين LTR
  // (1138,52 كما مجس التوحيد)، كروم 80.
  // قبل القياس: الافتراضي القائم 360x540 ملتصقًا.
  Bounds d = PopupBounds(1280, 800, 1138, 52, false, 80, 0, 0);
  CHECK(d.width == 360 && d.height == 540);
  CHECK(d.x == 1138 - 360 && d.y == 58);
  // صغير 180x120: يتقلص لمحتواه بلا فراغ ضخم،
  // وحافته اليمنى ثابتة عند المرساة.
  Bounds s = PopupBounds(1280, 800, 1138, 52, false, 80, 180, 120);
  CHECK(s.width == 180 && s.height == 120);
  CHECK(s.x + s.width == 1138 && s.y == 58);
  // أصغر من الحد الأدنى: 25x25 لا صفر.
  Bounds tiny = PopupBounds(1280, 800, 1138, 52, false, 80, 10, 10);
  CHECK(tiny.width == 25 && tiny.height == 25);
  // كبير 1000x900: سقف الأصل 800x600 بالضبط،
  // محبوسًا داخل النافذة (x>=8 وy+h<=800-8).
  Bounds big = PopupBounds(1280, 800, 1138, 52, false, 80, 1000, 900);
  CHECK(big.width == 800 && big.height == 600);
  CHECK(big.x >= 8 && big.x + big.width <= 1280 - 8);
  CHECK(big.y >= 8 && big.y + big.height <= 800 - 8);
  // متوسط ضمن الحدود كما هو.
  Bounds mid = PopupBounds(1280, 800, 1138, 52, false, 80, 500, 400);
  CHECK(mid.width == 500 && mid.height == 400);
  // قياس جزئي: عرض وحده مقاس وارتفاع افتراضي.
  Bounds part = PopupBounds(1280, 800, 1138, 52, false, 80, 200, 0);
  CHECK(part.width == 200 && part.height == 540);

  // نافذة صغيرة 500x400: المتاح يحبس فوق سقف
  // الأصل، فلا خروج عن النافذة.
  Bounds win = PopupBounds(500, 400, 460, 52, false, 80, 1000, 900);
  CHECK(win.width == 484 && win.height == 334);
  CHECK(win.x >= 8 && win.x + win.width <= 500 - 8);
  CHECK(win.y + win.height <= 400 - 8);
  // نافذة أضيق من الحد الأدنى: المتاح نفسه موجب.
  Bounds narrow = PopupBounds(30, 100, 20, 52, false, 80, 180, 120);
  CHECK(narrow.width == 14 && narrow.height == 34);
  CHECK(narrow.width > 0 && narrow.height > 0);

  // RTL: الحافة اليسرى عند المرساة اليسرى.
  Bounds rtl = PopupBounds(1280, 800, 100, 52, true, 80, 180, 120);
  CHECK(rtl.x == 100 && rtl.width == 180 && rtl.y == 58);
  // بلا مرساة: نهاية الاتجاه وأسفل الكروم.
  Bounds none = PopupBounds(1280, 800, -1, -1, false, 80, 180, 120);
  CHECK(none.x == 1280 - 180 - 8 && none.y == 86);
  // مرساة قرب الحافة اليسرى LTR: حبس عند 8.
  Bounds edge = PopupBounds(1280, 800, 100, 52, false, 80, 360, 540);
  CHECK(edge.x == 8);
  // إعادة موضعة: عرض النافذة نقص 380 والمرساة
  // تحركت بفرقه (PINPR-07) فالحجم المقاس ثابت
  // والالتصاق باقٍ.
  Bounds before = PopupBounds(1280, 800, 1138, 52, false, 80, 180, 120);
  Bounds after = PopupBounds(900, 800, 1138 - 380, 52, false, 80, 180, 120);
  CHECK(after.width == before.width && after.height == before.height);
  CHECK(after.x + after.width == 758);

  std::printf("RESULT %d/%d\n", checks - failures, checks);
  return failures == 0 ? 0 : 1;
}
