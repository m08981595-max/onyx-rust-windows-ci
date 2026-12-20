// TEAM28: نظام تصميم الكروم العلوي الواحد.
//
// مصدر الحقيقة الوحيد لنسب الكروم العلوي وألوانه
// وتدرجاته ووزن أيقوناته، منقولًا حرفيًا من كود
// عبد الله نفسه (onyx-browser-ui.html) الذي رندره
// أقرب للمرجعين (image.jpg وقص التولبار). المضيف
// يشتق ثوابته من هنا
// فقط؛ لا أرقام بصرية مكررة في أي مكان آخر، وكل
// سطح له دالة لون واحدة يأخذ منها الجناح والوسط
// والصف والفواصل والصور اللون نفسه عند الموضع
// نفسه، فلا فواصل ولا قطعة مربعة ولا طبقة فوق
// طبقة. أيقوناتنا الأصلية وهويتنا فقط.
//
// ترتيب الرسم (مالك واحد لكل عنصر): خلفية الشريط،
// خلفية التولبار، غير النشط، النشط المتصل
// بالتولبار، dropdown وأزرار النافذة، الحبة
// وشريحتها، الأيقونات والعناوين، خطا الإضاءة.
#pragma once

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <stdexcept>
#include <utility>
#include <vector>

namespace onyx::soft_chrome {

struct Rgb {
  uint8_t r, g, b;
  bool operator==(const Rgb& o) const {
    return r == o.r && g == o.g && b == o.b;
  }
};
inline Rgb LerpRgb(Rgb a, Rgb b, double t) {
  t = std::clamp(t, 0.0, 1.0);
  auto ch = [t](uint8_t x, uint8_t y) {
    return static_cast<uint8_t>(x + (y - x) * t + 0.5);
  };
  return Rgb{ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b)};
}

// ---- النسب (عند عرض 1344، من المرجع) ----
inline constexpr int kStripHeight = 86;  // +خط ذهبي 6 = 92
inline constexpr int kTabHeight = 74;
inline constexpr int kTabTopGap = kStripHeight - kTabHeight;  // 10
inline constexpr int kTabRowHeight = 48;
inline constexpr int kTabRadius = 22;
inline constexpr int kTabFlare = 0;  // قاعدة مربعة كما كود عبد الله
inline constexpr int kTabWingWidth = kTabRadius + kTabFlare;  // 22
inline constexpr int kTabMaxWidth = 298;
inline constexpr int kTabMinWidth = 48;
inline constexpr int kTabTitlePx = 25;
inline constexpr int kTabIcon = 26;
inline constexpr int kDropdownWidth = 32;
inline constexpr int kDropdownHeight = 56;
inline constexpr int kPlusWidth = 72;
inline constexpr int kWindowButtonWidth = 72;
inline constexpr int kStripPad = 8;

inline constexpr int kToolbarHeight = 98;
inline constexpr int kToolbarPad = 4;
inline constexpr int kToolbarButtonWidth = 55;
inline constexpr int kToolbarButtonHeight = kToolbarHeight;  // خلفية الزر تملأ التولبار فلا مستطيل
// أيقونة 34 على شبكة 24 بوزن 2.2 ونهايات مدوّرة،
// كما كود عبد الله حرفيًا.
inline constexpr int kToolbarGlyph = 34;
inline constexpr float kIconStroke = 2.2f;
inline constexpr int kLocationHeight = 70;
inline constexpr int kLocationRadius = kLocationHeight / 2;  // 35
inline constexpr int kLocationCapWidth = kLocationRadius;
inline constexpr int kLocationRowHeight = 48;
inline constexpr int kLocationButtonWidth = 50;
inline constexpr int kLocationGlyph = 30;
inline constexpr int kOmniboxPx = 22;
inline constexpr int kChipWidth = 164;
inline constexpr int kChipHeight = 52;
inline constexpr int kChipPx = 19;
// احتياطي أزرار التولبار في حساب عرض الحبة (Rust
// location_bar_layout): عند 1344 يعطي حبة 680
// كالمرجع 683، ومراكز أيقونات بخطوة 56 حولها.
inline constexpr int kToolbarReserve = 476;
inline constexpr int kLightLineHeight = 6;

// ---- الألوان (وسائط مقاسة من المرجع) ----
inline constexpr Rgb kStrip{0x2a, 0x21, 0x10};  // وسط #2e2412→#241b0d
inline constexpr Rgb kStripHover{0x45, 0x35, 0x1a};
inline constexpr Rgb kToolbar{0x7c, 0x68, 0x3b};  // وسط التدرج الأفقي
inline constexpr Rgb kChromeHover{0x67, 0x53, 0x2e};
inline constexpr Rgb kPill{0x42, 0x37, 0x1e};  // وسط #3b301a→#4a3e23
inline constexpr Rgb kPillShadow{0x2e, 0x25, 0x12};
inline constexpr Rgb kPillLight{0x5a, 0x4c, 0x2c};
inline constexpr Rgb kChip{0x65, 0x56, 0x32};  // وسط #6f5d35→#5f5030
inline constexpr Rgb kCream{0xef, 0xe4, 0xc4};
inline constexpr Rgb kCreamMuted{0xb9, 0xa9, 0x7f};
inline constexpr Rgb kCreamDisabled{0x8a, 0x7c, 0x5c};
inline constexpr Rgb kAccent{0xf5, 0xc2, 0x3d};
inline constexpr Rgb kSeparator{0x6b, 0x55, 0x2c};
inline constexpr Rgb kTabTextActive{0xff, 0xf3, 0xd4};
inline constexpr Rgb kTabTextInactive{0xe2, 0xc9, 0x8a};
// لون أزرار CEF الوسيط: يذوب على الشريط والتولبار.
inline constexpr Rgb kButtonBg{0x42, 0x33, 0x19};
// خطا الإضاءة: توهج خافت يخفت للطرفين لا أصفر صريح.
inline constexpr Rgb kLightEdge{0x8f, 0x7b, 0x4c};
inline constexpr Rgb kLightMid{0xcb, 0xb8, 0x87};
inline constexpr Rgb kLightCore{0xd8, 0xc7, 0x9c};

// ---- دوال لون الأسطح: مالك واحد لكل سطح ----
// النشط تدرج كود عبد الله بثلاث وقفات، سطح واحد
// تأخذ منه كل أجزائه اللون نفسه عند الارتفاع نفسه.
inline Rgb ActiveTabColor(double y) {
  double t = std::clamp(y / kTabHeight, 0.0, 1.0);
  if (t < 0.45)
    return LerpRgb(Rgb{0xc5, 0xa7, 0x6c}, Rgb{0xb3, 0x96, 0x5d},
                   t / 0.45);
  return LerpRgb(Rgb{0xb3, 0x96, 0x5d}, Rgb{0x9d, 0x84, 0x49},
                 (t - 0.45) / 0.55);
}
// التولبار تدرج أفقي كما الكود؛ كل زر يأخذ لون
// موضعه النسبي فلا مربعات على السطح المتدرج.
inline Rgb ToolbarColorAt(double fraction) {
  double t = std::clamp(fraction, 0.0, 1.0);
  if (t < 0.45)
    return LerpRgb(Rgb{0x6c, 0x59, 0x31}, Rgb{0x7c, 0x68, 0x3b},
                   t / 0.45);
  return LerpRgb(Rgb{0x7c, 0x68, 0x3b}, Rgb{0x8d, 0x78, 0x43},
                 (t - 0.45) / 0.55);
}
// الحبة: تدرج رأسي غائر كما الكود
// (#3b301a→#4a3e23) بظل داخلي علوي، بلا حد ذهبي.
inline Rgb PillColor(double, double y, int) {
  if (y < 2.0) return kPillShadow;
  return LerpRgb(Rgb{0x3b, 0x30, 0x1a}, Rgb{0x4a, 0x3e, 0x23},
                 y / kLocationHeight);
}

inline double RoundedRectDistance(double x, double y, double width,
                                  double height, double radius) {
  const double qx =
      std::abs(x - width * 0.5) - (width * 0.5 - radius);
  const double qy =
      std::abs(y - height * 0.5) - (height * 0.5 - radius);
  return std::hypot(std::max(qx, 0.0), std::max(qy, 0.0)) +
         std::min(std::max(qx, qy), 0.0) - radius;
}

// لون نقطة من حبة العنوان كاملة العرض؛ خارجها لون
// التولبار. حدّها ظل/إضاءة PillColor نفسهما على
// القوس، فلا إطار ذهبي مرسوم فوقها.
inline Rgb PillSurfaceColor(double x, double y, int width) {
  const double d =
      RoundedRectDistance(x, y, width, kLocationHeight,
                          kLocationRadius);
  if (d > 0.0) return kToolbar;
  if (d > -1.5) {
    if (y < kLocationHeight * 0.38) return kPillShadow;
    if (y > kLocationHeight * 0.72) return kPillLight;
    return LerpRgb(kPill, kPillShadow, 0.35);
  }
  return PillColor(x, y, width);
}

// حد النشط الأيسر كما الكود: قوس علوي نصف قطره
// kTabRadius ثم جانب مستقيم لقاعدة مربعة تلتصق
// بالتولبار (flare=0 في نظام الكود).
inline double ActiveTabLeftEdge(double y) {
  constexpr double r = kTabRadius;
  constexpr double f = kTabFlare;
  constexpr double h = kTabHeight;
  if (y < r) {
    const double dy = y - r;
    return f + r - std::sqrt(std::max(0.0, r * r - dy * dy));
  }
  if (y >= h - f) {
    const double dy = y - (h - f);
    return std::sqrt(std::max(0.0, f * f - dy * dy));
  }
  return f;
}

// لون نقطة من تبويب بعرضه الكامل. الجهتان
// الفيزيائيتان متناظرتان؛ RTL يعكس المحتوى فقط.
// النشط: ActiveTabColor وحده بلا أخدود ولا حافة
// مضيئة. غير النشط: يذوب في الشريط، وhoverه
// مستطيل مدوّر عائم.
inline Rgb TabColor(double x, double y, int width, bool active,
                    bool hovered) {
  if (active) {
    const double edge = ActiveTabLeftEdge(y);
    if (x < edge || x > width - edge) return kStrip;
    return ActiveTabColor(y);
  }
  if (hovered) {
    const double d = RoundedRectDistance(
        x - 6.0, y - 5.0, width - 12.0, kTabHeight - 10.0, 14.0);
    if (d <= 0.0) return kStripHover;
  }
  return kStrip;
}

// تنعيم 4x4 لكل بكسل منطقي وإخراج لون معتم واحد.
template <typename Sample>
Rgb SupersampledColor(int px, int py, Sample sample) {
  constexpr int kSamples = 4;
  unsigned red = 0, green = 0, blue = 0;
  for (int sy = 0; sy < kSamples; ++sy)
    for (int sx = 0; sx < kSamples; ++sx) {
      const Rgb c = sample(px + (sx + 0.5) / kSamples,
                           py + (sy + 0.5) / kSamples);
      red += c.r;
      green += c.g;
      blue += c.b;
    }
  constexpr unsigned kCount = kSamples * kSamples;
  return Rgb{static_cast<uint8_t>((red + kCount / 2) / kCount),
             static_cast<uint8_t>((green + kCount / 2) / kCount),
             static_cast<uint8_t>((blue + kCount / 2) / kCount)};
}

// قطعة رأسية في عمود بلاطة: ارتفاع ولونا الحالة
// العادية وhover (متساويان إن لا hover للسطح).
struct Segment {
  int height;
  Rgb color;
  Rgb hover_color;
  bool operator==(const Segment& o) const {
    return height == o.height && color == o.color &&
           hover_color == o.hover_color;
  }
};
using Column = std::vector<Segment>;

// أعمدة بلاطة من دالة لون تعيد زوج (عادي، hover)
// بإحداثيات البلاطة المحلية؛ كل عمود مقاطع رأسية
// مدمجة المتساوي. هذا ما يرسمه المضيف لوحات كاملة
// الحواف لأن صورة زر CEF تُزاح 6px داخل الزر.
template <typename Sample>
std::vector<Column> TileColumns(int tile_width, int height,
                                Sample sample) {
  if (tile_width <= 0 || height <= 0)
    throw std::invalid_argument("Invalid chrome tile dimensions");
  std::vector<Column> columns;
  columns.reserve(tile_width);
  for (int x = 0; x < tile_width; ++x) {
    Column column;
    for (int y = 0; y < height; ++y) {
      const Rgb normal = SupersampledColor(
          x, y, [&](double sx, double sy) { return sample(sx, sy).first; });
      const Rgb hover = SupersampledColor(
          x, y, [&](double sx, double sy) { return sample(sx, sy).second; });
      if (!column.empty() && column.back().color == normal &&
          column.back().hover_color == hover) {
        column.back().height += 1;
      } else {
        column.push_back(Segment{1, normal, hover});
      }
    }
    columns.push_back(std::move(column));
  }
  return columns;
}

}  // namespace onyx::soft_chrome
