// CORE-EXT-POPUP-ADAPTIVE: حساب حجم فقاعة popup
// الإضافة نقيًا بلا CEF، ليُختبر وحده
// (test-ext-popup-size-unit.cc).
//
// حدود الأصل من مصدر Chromium الذي يرثه Brave
// (بند 23): ExtensionPopup::kMinSize ‏{25,25}
// وkMaxSize ‏{800,600} في
// chrome/browser/ui/views/extensions/
// extension_popup.h، وCalculatePreferredSize
// يحبس الحجم المفضل بينهما (SetToMax/SetToMin)،
// والعارض يبلّغ حجم محتواه بإعادة تحجيم تلقائية
// (EnableAutoResize بالحدين نفسيهما) فتُعاد
// تحجيم الفقاعة SizeToContents عند كل تغير؛
// المحتوى الأكبر من السقف يمرَّر داخل الفقاعة
// ولا تكبر فوقه. نسخة brave-core المحلية بلا
// تجاوز سطح مكتب لهذه الحدود (تجاوز Android
// وحده يطابق حدّا أدنى 25 نفسه).
//
// عندنا الفقاعة overlay داخل النافذة الرئيسية،
// ففوق حدّي الأصل قيد النافذة الحية: لا تتجاوز
// عرضها/ارتفاعها المتاح حول مرساة الأيقونة،
// وتبقى ملتصقة بها ومحبوسة داخلها كما قبل.
// محتوى غير مقاس بعد (0) يأخذ الحجم الابتدائي
// القائم 360x540 حتى يصل أول قياس حقيقي، فلا
// وميض حدّ أدنى 25x25 كما عيب الأصل المعروف
// عند سباق إعادة التحجيم مع التحميل.
#pragma once

#include <algorithm>

namespace onyx_ext_popup {

constexpr int kMinWidth = 25;
constexpr int kMinHeight = 25;
constexpr int kMaxWidth = 800;
constexpr int kMaxHeight = 600;
constexpr int kDefaultWidth = 360;
constexpr int kDefaultHeight = 540;

struct Bounds {
  int x = 0;
  int y = 0;
  int width = 0;
  int height = 0;
  bool operator==(const Bounds& o) const {
    return x == o.x && y == o.y && width == o.width &&
           height == o.height;
  }
};

// حبس قياس محتوى واحد بحدّي الأصل؛ غير الموجب
// (غير مقاس/فاسد) يرجع 0 فيبقى الافتراضي.
inline int ClampContentWidth(int content_w) {
  if (content_w <= 0) return 0;
  return std::max(kMinWidth, std::min(kMaxWidth, content_w));
}
inline int ClampContentHeight(int content_h) {
  if (content_h <= 0) return 0;
  return std::max(kMinHeight, std::min(kMaxHeight, content_h));
}

// حدود الفقاعة داخل نافذة حية (wb_w x wb_h)
// ملتصقة بمرساة أيقونتها: في LTR حافتها اليمنى
// عند المرساة، وفي RTL حافتها اليسرى عندها،
// وبلا مرساة عند نهاية الاتجاه كما قبل. top
// المفضل أسفل المرساة بستة، أو أسفل الكروم
// (chrome_top) بلا مرساة. الحجم: المحتوى
// المحبوس بحدّي الأصل، ثم محبوس بالمتاح في
// النافذة (عرضها ناقص هامشين 8، وارتفاعها من
// top ناقص 8) فلا نمو بلا حد ولا خروج عنها؛
// نافذة أضيق من الحد الأدنى تعطي المتاح نفسه
// (لا حجم سالب ولا صفر ما دامت النافذة موجبة).
inline Bounds PopupBounds(int wb_w, int wb_h, int anchor_x,
                          int anchor_y, bool rtl, int chrome_top,
                          int content_w, int content_h) {
  int top = anchor_y >= 0 ? std::max(0, anchor_y) + 6
                          : chrome_top + 6;
  int want_w = ClampContentWidth(content_w);
  if (want_w == 0) want_w = kDefaultWidth;
  int want_h = ClampContentHeight(content_h);
  if (want_h == 0) want_h = kDefaultHeight;
  int avail_w = std::max(1, wb_w - 16);
  int avail_h = std::max(1, wb_h - top - 8);
  int w = std::min(want_w, avail_w);
  int h = std::min(want_h, avail_h);
  int x = anchor_x >= 0 ? (rtl ? anchor_x : anchor_x - w)
                        : wb_w - w - 8;
  x = std::max(8, std::min(x, std::max(8, wb_w - w - 8)));
  int y = std::max(8, std::min(top, std::max(8, wb_h - h - 8)));
  return Bounds{x, y, w, h};
}

}  // namespace onyx_ext_popup
