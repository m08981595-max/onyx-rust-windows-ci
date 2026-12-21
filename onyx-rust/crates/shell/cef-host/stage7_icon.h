// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: أيقونات مرسومة بالكود (namespace icon)
#pragma once

#include "stage7_host.h"



// أيقونات ONYX RUST الأصلية، مرسومة بالكود بمساراتنا
// نحن فقط — لا أصول ولا هوية أي منتج آخر.
namespace icon {
enum Kind {
  kBack, kForward, kReload, kHome, kShield, kStar, kStarFilled,
  kMenu, kPlus, kClose, kMinimize, kMaximize, kSidebar,
  kVerticalTabs, kWallet, kLeo, kBookmark, kHistory, kDownload,
  kNews, kPlaylist, kSettings, kLock, kSearch, kPin, kGlobe,
  kReader, kTranslate, kSync, kChevronDown, kChevronRight,
  kChevronLeft, kToggleOn, kToggleOff, kMute, kGroup, kFind,
  // TEAM17: التلات زراير الجانبية (إضافات/جانبي/بروفايل)
  // ومعيّن ONYX لأيقونة تبويب جديد كما الهدف المعتمد.
  kPuzzle, kProfile, kOnyx, kSidebarBars,
  // TEAM18-MENU: أيقونات صفوف القائمة كما الصورة
  // المعتمدة (خروج/مساعدة/طباعة/تكبير/مفاتيح/أدوات).
  kExit, kHelp, kPrinter, kZoomIn, kKey, kTools,
  // TEAM18-SIDEBAR: صفحات متراكبة/تنزيل بصينية/ترس
  // كما أيقونات سكة الصورة المعتمدة حرفيًا.
  kPages, kTrayDownload, kGear,
  // TEAM20: قائمة ⋮ عمودية كما المعتمدة لا ☰.
  kMenuDots, kRestore, kTalk,
  // WAVE13-UI: زر Apps (شبكة 2×2) في شريط الإشارات.
  kApps,
};
struct Canvas {
  int n;                 // الحجم بالبكسل (مربع)
  int w, h;              // TEAM20: أبعاد فعلية لصور أزرار مستطيلة
  std::vector<uint8_t> px;  // RGBA مستقيم الألفا
  // TEAM24: قناع تغطية واحد لكل لون؛ التغطية تُؤخذ
  // بالأعظم لا بالتراكم، فلا تتضاعف ألفا المقاطع
  // المتقاطعة ولا تظهر هالة منغوشة حول الأيقونة.
  std::vector<float> cov;
  uint8_t cov_r = 0, cov_g = 0, cov_b = 0;
  bool cov_active = false;
  void FlushCoverage() {
    if (!cov_active) return;
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float a = cov[y * w + x];
        if (a > 0) Blend(x, y, cov_r, cov_g, cov_b, a);
      }
    std::fill(cov.begin(), cov.end(), 0.0f);
    cov_active = false;
  }
  void Cover(int x, int y, uint8_t r, uint8_t g, uint8_t b, float a) {
    if (x < 0 || y < 0 || x >= w || y >= h || a <= 0) return;
    if (cov.size() != static_cast<size_t>(w) * h)
      cov.assign(static_cast<size_t>(w) * h, 0.0f);
    if (cov_active && (r != cov_r || g != cov_g || b != cov_b))
      FlushCoverage();
    cov_r = r; cov_g = g; cov_b = b; cov_active = true;
    float& slot = cov[y * w + x];
    slot = std::max(slot, std::min(1.0f, a));
  }
  explicit Canvas(int size)
      : n(size), w(size), h(size), px(size * size * 4, 0) {}
  Canvas(int width, int height)
      : n(std::max(width, height)), w(width), h(height),
        px(width * height * 4, 0) {}
  void Blend(int x, int y, uint8_t r, uint8_t g, uint8_t b, float a) {
    if (x < 0 || y < 0 || x >= w || y >= h || a <= 0) return;
    a = std::min(1.0f, a);
    uint8_t* p = &px[(y * w + x) * 4];
    float old_a = p[3] / 255.0f;
    float out_a = a + old_a * (1 - a);
    if (out_a <= 0) return;
    for (int i = 0; i < 3; ++i) {
      float src = i == 0 ? r : (i == 1 ? g : b);
      p[i] = static_cast<uint8_t>((src * a + p[i] * old_a * (1 - a)) / out_a);
    }
    p[3] = static_cast<uint8_t>(out_a * 255);
  }
};
// إحداثيات التصميم على شبكة 24×24 كما أيقونات شريط الأدوات.
struct Pen {
  Canvas& c;
  uint8_t r, g, b;
  // TEAM18-SIDEBAR: رسم أيقونة 24 متمركزة داخل صورة
  // زر 32 بخلفية السكة، فلا مربع ثيم فاتح حولها.
  float glyph_n = 0, ox = 0, oy = 0;
  float scale() const { return (glyph_n > 0 ? glyph_n : c.n) / 24.0f; }
  static float SegDist(float px, float py, float x1, float y1, float x2,
                       float y2) {
    float dx = x2 - x1, dy = y2 - y1;
    float len2 = dx * dx + dy * dy;
    float t = len2 == 0 ? 0 : std::clamp(((px - x1) * dx + (py - y1) * dy) / len2,
                                         0.0f, 1.0f);
    float ex = x1 + t * dx - px, ey = y1 + t * dy - py;
    return std::sqrt(ex * ex + ey * ey);
  }
  void Stroke(float x1, float y1, float x2, float y2, float w = 2.0f) {
    float s = scale();
    int lo_x = static_cast<int>(ox + std::min(x1, x2) * s - w * s - 1);
    int hi_x = static_cast<int>(ox + std::max(x1, x2) * s + w * s + 1);
    int lo_y = static_cast<int>(oy + std::min(y1, y2) * s - w * s - 1);
    int hi_y = static_cast<int>(oy + std::max(y1, y2) * s + w * s + 1);
    for (int y = lo_y; y <= hi_y; ++y)
      for (int x = lo_x; x <= hi_x; ++x) {
        float d = SegDist((x + 0.5f - ox) / s, (y + 0.5f - oy) / s, x1, y1, x2, y2);
        BlendAA(x, y, w / 2 - d);
      }
  }
  void BlendAA(int x, int y, float dist_inside) {
    // TEAM24: تغطية تحليلية حادة في قناع الأعظم؛
    // منحنى ألفا أشد قليلًا من الخطي فلا حواف ضبابية.
    // TEAM27: تغطية خطية حادة بميل أشد — لا هالة منغوشة.
    float a = std::clamp(dist_inside * scale() * 1.7f + 0.5f, 0.0f, 1.0f);
    c.Cover(x, y, r, g, b, a);
  }

  // TEAM23: مسارات خطية ناعمة بمفاصل دائرية (Stroke
  // نفسه دائري الطرف بالمسافة)، وأقواس/بيزيه معيّنة
  // بكثافة عالية فلا زوايا مضلعة ولا glyphs بدائية.
  void Path(const std::vector<std::pair<float, float>>& pts, float w = 1.8f,
            bool close = false) {
    if (pts.size() < 2) return;
    for (size_t i = 0; i + 1 < pts.size(); ++i)
      Stroke(pts[i].first, pts[i].second, pts[i + 1].first,
             pts[i + 1].second, w);
    if (close)
      Stroke(pts.back().first, pts.back().second, pts[0].first,
             pts[0].second, w);
  }
  void Arc(float cx, float cy, float rad, float a0, float a1,
           float w = 1.8f) {
    std::vector<std::pair<float, float>> pts;
    int steps = std::max(12, static_cast<int>(std::fabs(a1 - a0) * 28));
    for (int i = 0; i <= steps; ++i) {
      float a = a0 + (a1 - a0) * i / steps;
      pts.push_back({cx + rad * std::cos(a), cy + rad * std::sin(a)});
    }
    Path(pts, w);
  }
  void Ellipse(float cx, float cy, float rx, float ry, float w = 1.6f) {
    std::vector<std::pair<float, float>> pts;
    for (int i = 0; i <= 72; ++i) {
      float a = i * 6.2831853f / 72;
      pts.push_back({cx + rx * std::cos(a), cy + ry * std::sin(a)});
    }
    Path(pts, w);
  }
  void Cubic(float x0, float y0, float x1, float y1, float x2, float y2,
             float x3, float y3, float w = 1.8f) {
    std::vector<std::pair<float, float>> pts;
    for (int i = 0; i <= 40; ++i) {
      float t = i / 40.0f, u = 1 - t;
      pts.push_back({u*u*u*x0 + 3*u*u*t*x1 + 3*u*t*t*x2 + t*t*t*x3,
                     u*u*u*y0 + 3*u*u*t*y1 + 3*u*t*t*y2 + t*t*t*y3});
    }
    Path(pts, w);
  }
  void Ring(float cx, float cy, float rad, float w = 2.0f,
            float a0 = -1e9f, float a1 = 1e9f) {
    float s = scale();
    int lo_x = static_cast<int>(ox + (cx - rad - w) * s - 1);
    int hi_x = static_cast<int>(ox + (cx + rad + w) * s + 1);
    int lo_y = static_cast<int>(oy + (cy - rad - w) * s - 1);
    int hi_y = static_cast<int>(oy + (cy + rad + w) * s + 1);
    for (int y = lo_y; y <= hi_y; ++y)
      for (int x = lo_x; x <= hi_x; ++x) {
        float px = (x + 0.5f - ox) / s - cx, py = (y + 0.5f - oy) / s - cy;
        float ang = std::atan2(py, px);
        if (ang < a0 || ang > a1) continue;
        float d = std::fabs(std::sqrt(px * px + py * py) - rad);
        BlendAA(x, y, w / 2 - d);
      }
  }
  void Disc(float cx, float cy, float rad) {
    float s = scale();
    int lo_x = static_cast<int>(ox + (cx - rad) * s - 1);
    int hi_x = static_cast<int>(ox + (cx + rad) * s + 1);
    int lo_y = static_cast<int>(oy + (cy - rad) * s - 1);
    int hi_y = static_cast<int>(oy + (cy + rad) * s + 1);
    for (int y = lo_y; y <= hi_y; ++y)
      for (int x = lo_x; x <= hi_x; ++x) {
        float px = (x + 0.5f - ox) / s - cx, py = (y + 0.5f - oy) / s - cy;
        BlendAA(x, y, rad - std::sqrt(px * px + py * py));
      }
  }
  void Poly(const std::vector<std::pair<float, float>>& pts, bool fill,
            float w = 2.0f) {
    if (!fill) {
      for (size_t i = 0; i < pts.size(); ++i) {
        auto a = pts[i], b2 = pts[(i + 1) % pts.size()];
        Stroke(a.first, a.second, b2.first, b2.second, w);
      }
      return;
    }
    float s = scale();
    for (int y = 0; y < c.h; ++y)
      for (int x = 0; x < c.w; ++x) {
        float px = (x + 0.5f - ox) / s, py = (y + 0.5f - oy) / s;
        bool inside = false;
        float edge = 1e9f;
        for (size_t i = 0, j = pts.size() - 1; i < pts.size(); j = i++) {
          auto [xi, yi] = pts[i];
          auto [xj, yj] = pts[j];
          edge = std::min(edge, SegDist(px, py, xi, yi, xj, yj));
          if ((yi > py) != (yj > py) &&
              px < (xj - xi) * (py - yi) / (yj - yi) + xi)
            inside = !inside;
        }
        // TEAM24: تعبئة بمسافة موقعة — حواف ممتلئة
        // ناعمة التغطية لا درجات سلم ثنائية.
        BlendAA(x, y, inside ? edge : -edge);
      }
  }
  void RoundRect(float x0, float y0, float x1, float y1, float rad, bool fill,
                 float w = 1.8f) {
    // TEAM23: مسافة موقعة صحيحة لمستطيل مدوّر؛ الحد
    // منتظم السمك حول الزوايا والجوانب معًا.
    float s = scale();
    float cx = (x0 + x1) / 2, cy = (y0 + y1) / 2;
    float hx = (x1 - x0) / 2, hy = (y1 - y0) / 2;
    for (int y = 0; y < c.h; ++y)
      for (int x = 0; x < c.w; ++x) {
        float px = (x + 0.5f - ox) / s, py = (y + 0.5f - oy) / s;
        float qx = std::fabs(px - cx) - (hx - rad);
        float qy = std::fabs(py - cy) - (hy - rad);
        float ax = std::max(qx, 0.0f), ay = std::max(qy, 0.0f);
        float d = std::sqrt(ax * ax + ay * ay) +
                  std::min(std::max(qx, qy), 0.0f) - rad;
        BlendAA(x, y, fill ? -d : w / 2 - std::fabs(d));
      }
  }
};

// TEAM19: زجاج السكة — عيّنة ثنائية الخطية من شريط
// الصورة اليسرى المموّه المغطى بزجاج داكن دافئ
// (ntp_background.h من assets/make-ntp-background.py).
// y0/rail_h موضع الشريحة داخل السكة، وx_off إزاحتها
// الأفقية داخل 42px، فتتصل الصورة تحت السكة بلا قطع
// كما شفافية الصورة المعتمدة (لا لون صلب #282118).
// تعريفاهما في stage7_icon.cc (ntp_background.h هناك فقط).
void FillSidebarGlass(std::vector<uint8_t>& px, int w, int h,
                      int y0, int rail_h, int x_off);
CefRefPtr<CefImage> SidebarGlassImage(int w, int h, int y0,
                                      int rail_h, int x_off,
                                      bool sep_line = false);
inline void DrawGlyph(Canvas& canvas, Pen& pen, Kind kind);
inline CefRefPtr<CefImage> Make(Kind kind, int size, cef_color_t color,
                                cef_color_t bg = 0, int glyph = 0,
                                int glass_y = -1, int rail_h = 0,
                                bool hover = false) {
  static std::map<std::tuple<int, int, uint32_t, int, int, int>,
                  CefRefPtr<CefImage>>
      cache;
  auto key = std::make_tuple(
      static_cast<int>(kind), size,
      static_cast<uint32_t>(color) ^ (static_cast<uint32_t>(bg) << 1) ^
          static_cast<uint32_t>(glyph << 24),
      glass_y, rail_h, hover ? 1 : 0);
  if (auto it = cache.find(key); it != cache.end()) return it->second;
  Canvas canvas(size);
  if (glass_y >= 0) {
    // زر سكة بعرضها كاملًا (42) وارتفاعه size: الصورة
    // مربعة الحاوية لكن الرسم يملأ صفوفها كلها زجاجًا،
    // والرمز متمركز عبر glyph/off أدناه.
    FillSidebarGlass(canvas.px, size, size, glass_y, rail_h, 0);
    if (hover) {
      // مرور الصورة: مربع مدوّر أفتح قليلًا حول الرمز.
      for (int y = 2; y < size - 2; ++y)
        for (int x = 5; x < size - 5; ++x) {
          uint8_t* out = &canvas.px[(y * size + x) * 4];
          for (int c = 0; c < 3; ++c)
            out[c] = static_cast<uint8_t>(out[c] + (255 - out[c]) * 0.10f);
        }
    }
  } else if (bg) {
    for (int i = 0; i < size * size; ++i) {
      canvas.px[i * 4] = static_cast<uint8_t>(CefColorGetR(bg));
      canvas.px[i * 4 + 1] = static_cast<uint8_t>(CefColorGetG(bg));
      canvas.px[i * 4 + 2] = static_cast<uint8_t>(CefColorGetB(bg));
      canvas.px[i * 4 + 3] = 255;
    }
  }
  float glyph_px = glyph > 0 ? static_cast<float>(glyph)
                             : static_cast<float>(size);
  float off = (size - glyph_px) / 2;
  Pen pen{canvas, static_cast<uint8_t>(CefColorGetR(color)),
          static_cast<uint8_t>(CefColorGetG(color)),
          static_cast<uint8_t>(CefColorGetB(color)), glyph_px, off, off};
  DrawGlyph(canvas, pen, kind);
  canvas.FlushCoverage();  // TEAM24
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, size, size, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, canvas.px.data(),
                   canvas.px.size());
  cache[key] = image;
  return image;
}

// TEAM20: رسم الرمز وحده على Pen مهيأة (موضع/مقياس/لون)
// حتى تشاركه Make المربعة وMakeRect المستطيلة أدناه.
inline void DrawGlyph(Canvas& canvas, Pen& pen, Kind kind) {
  // مسارات أيقونات كود عبد الله (onyx-browser-ui)
  // منقولة لشبكة 24 عندنا، وزن واحد ونهايات مدوّرة
  // (مسافة مقطعية دائرية الطرف)، تغطية أعظم.
  const float pi = 3.14159265f;
  const float w = onyx::soft_chrome::kIconStroke;
  switch (kind) {
    case kBack:
      pen.Path({{20.5f,12},{4.5f,12}},w);
      pen.Path({{10.5f,5.5f},{4,12},{10.5f,18.5f}},w); break;
    case kForward:
      pen.Path({{3.5f,12},{19.5f,12}},w);
      pen.Path({{13.5f,5.5f},{20,12},{13.5f,18.5f}},w); break;
    case kChevronDown:
      pen.Path({{5.5f, 9}, {12, 15.5f}, {18.5f, 9}}, 2.6f); break;
    case kChevronRight:
      pen.Path({{9.2f, 6.2f}, {14.8f, 12}, {9.2f, 17.8f}}, w); break;
    case kChevronLeft:
      pen.Path({{14.8f, 6.2f}, {9.2f, 12}, {14.8f, 17.8f}}, w); break;
    case kReload: {
      pen.Arc(12, 12.2f, 8.2f, -0.72f, -6.55f, w);
      pen.Path({{20.5f, 3.8f}, {20.5f, 9.0f}, {15.3f, 9.0f}}, w);
      break;
    }
    case kHome: {
      pen.Path({{3,11.2f},{12,3},{21,11.2f}},w);
      pen.Path({{5.2f,9.8f},{5.2f,20},{9.5f,20},{9.5f,14.5f},
                {14.5f,14.5f},{14.5f,20},{18.8f,20},{18.8f,9.8f}},w);
      break;
    }
    case kShield: {
      // WAVE13-UI: رأس أسد مرسوم بمساراتنا نحن (لبدة
      // مسننة + وجه + عينان/أنف) بدل الدرع، كما موضع
      // أيقونة حماية Brave لا نسخًا حرفيًا لأصل علامتها
      // التجارية: النقاط هنا من رسمنا على شبكة 24.
      pen.Path({{12,2},{14.3f,4.7f},{17.1f,3.5f},{17.7f,6.5f},
                {20.5f,6.3f},{19.7f,9.3f},{22.1f,10.7f},
                {20.1f,12.7f},{21.5f,15.5f},{18.7f,15.9f},
                {19.1f,18.9f},{16.3f,17.9f},{15.5f,20.9f},
                {12.9f,19},{12,21.8f},{11.1f,19},{8.5f,20.9f},
                {7.7f,17.9f},{4.9f,18.9f},{5.3f,15.9f},
                {2.5f,15.5f},{3.9f,12.7f},{1.9f,10.7f},
                {4.3f,9.3f},{3.5f,6.3f},{6.3f,6.5f},
                {6.9f,3.5f},{9.7f,4.7f}}, 1.7f, true);
      pen.Ellipse(12, 12.9f, 4.4f, 5.4f, 1.6f);
      pen.Disc(10.2f, 12.1f, 0.85f);
      pen.Disc(13.8f, 12.1f, 0.85f);
      pen.Poly({{10.9f,14.7f},{13.1f,14.7f},{12,16.1f}}, true);
      pen.Path({{12,16.1f},{12,17.3f}}, 1.5f);
      break;
    }
    case kApps: {
      // WAVE13-UI: شبكة Apps ‏2×2 بمربعات مدوّرة كما
      // زر Brave في بداية شريط الإشارات.
      pen.RoundRect(4.2f, 4.2f, 10.6f, 10.6f, 1.6f, false, 1.8f);
      pen.RoundRect(13.4f, 4.2f, 19.8f, 10.6f, 1.6f, false, 1.8f);
      pen.RoundRect(4.2f, 13.4f, 10.6f, 19.8f, 1.6f, false, 1.8f);
      pen.RoundRect(13.4f, 13.4f, 19.8f, 19.8f, 1.6f, false, 1.8f);
      break;
    }
    case kStar: case kStarFilled: {
      std::vector<std::pair<float, float>> pts = {
          {12,3},{14.7f,8.7f},{20.8f,9.5f},{16.3f,13.8f},
          {17.4f,19.9f},{12,16.9f},{6.6f,19.9f},{7.7f,13.8f},
          {3.2f,9.5f},{9.3f,8.7f}};
      if (kind == kStarFilled) pen.Poly(pts, true);
      pen.Path(pts, 2.0f, true);
      break;
    }
    case kMenu:
      pen.Path({{5, 7}, {19, 7}}, w); pen.Path({{5, 12}, {19, 12}}, w);
      pen.Path({{5, 17}, {19, 17}}, w); break;
    case kPlus:
      pen.Path({{12, 3.5f}, {12, 20.5f}}, 2.6f);
      pen.Path({{3.5f, 12}, {20.5f, 12}}, 2.6f); break;
    case kClose:
      pen.Path({{4.5f,4.5f},{19.5f,19.5f}},2.4f);
      pen.Path({{19.5f,4.5f},{4.5f,19.5f}},2.4f); break;
    case kMinimize:
      pen.Path({{3.5f,12.0f},{20.5f,12.0f}},2.4f); break;
    case kMaximize:
      pen.RoundRect(4.0f,4.0f,20.0f,20.0f,2.5f,false,2.4f); break;
    case kRestore:
      pen.Path({{9.6f,6.8f},{17.2f,6.8f},{17.2f,14.4f}},1.8f);
      pen.RoundRect(6.8f,9.6f,14.4f,17.2f,1.0f,false,1.8f); break;
    case kSidebar: case kVerticalTabs: {
      pen.RoundRect(3.0f, 4.0f, 21.0f, 20.0f, 3.0f, false, w);
      pen.RoundRect(14.2f, 7.0f, 18.5f, 17.0f, 1.2f, true);
      break;
    }
    case kWallet:
      pen.RoundRect(2.5f, 6.5f, 21.5f, 19.5f, 2.0f, false, w);
      pen.Cubic(2.5f,9.5f,2.5f,7.5f,4.0f,6.5f,5.7f,6.1f,w);
      pen.Path({{5.7f,6.1f},{16,4.2f}},w);
      pen.RoundRect(15.0f, 11.5f, 21.5f, 15.5f, 1.4f, false, w);
      break;
    case kLeo: {
      // WAVE12-CHROME: شرارة Leo كما Brave لا برق هوية.
      pen.Cubic(11, 3.5f, 11.7f, 8.1f, 13.9f, 10.3f, 18.5f, 11, w);
      pen.Cubic(18.5f, 11, 13.9f, 11.7f, 11.7f, 13.9f, 11, 18.5f, w);
      pen.Cubic(11, 18.5f, 10.3f, 13.9f, 8.1f, 11.7f, 3.5f, 11, w);
      pen.Cubic(3.5f, 11, 8.1f, 10.3f, 10.3f, 8.1f, 11, 3.5f, w);
      pen.Path({{18.6f, 15.8f}, {18.6f, 20.2f}}, 1.8f);
      pen.Path({{16.4f, 18}, {20.8f, 18}}, 1.8f);
      break;
    }
    case kTalk:
      pen.RoundRect(3.0f, 6.0f, 15.5f, 18.0f, 2.5f, false, w);
      pen.Path({{15.5f, 10.5f}, {21, 7.5f}, {21, 16.5f},
                {15.5f, 13.5f}}, w, true);
      break;
    case kBookmark:
      pen.Path({{7.2f, 4.2f}, {16.8f, 4.2f}, {16.8f, 19.8f},
                {12, 15.6f}, {7.2f, 19.8f}}, w, true);
      break;
    case kHistory:
      pen.Arc(12.4f, 12.6f, 7.3f, -2.25f, 2.15f, w);
      pen.Path({{5.2f, 4.8f}, {5.0f, 10.2f}, {10.2f, 8.2f}}, w);
      pen.Path({{12.4f, 8.8f}, {12.4f, 12.6f}, {15.3f, 14.4f}}, 1.7f);
      break;
    case kDownload:
      pen.Path({{12, 4.2f}, {12, 15.2f}}, w);
      pen.Path({{7.4f, 10.8f}, {12, 15.6f}, {16.6f, 10.8f}}, w);
      pen.Path({{5.2f, 19.6f}, {18.8f, 19.6f}}, w);
      break;
    case kNews:
      pen.RoundRect(4.2f, 5.0f, 16.8f, 19.0f, 2.4f, false, w);
      pen.Path({{16.8f, 9.2f}, {19.8f, 9.2f}, {19.8f, 17.2f}}, 1.6f);
      pen.Arc(18.3f, 17.2f, 1.5f, 0, pi, 1.6f);
      pen.Path({{7.2f, 9.0f}, {13.8f, 9.0f}}, 1.6f);
      pen.Path({{7.2f, 12.4f}, {13.8f, 12.4f}}, 1.6f);
      pen.Path({{7.2f, 15.8f}, {11.2f, 15.8f}}, 1.6f); break;
    case kPlaylist:
      pen.Path({{5, 7}, {14.8f, 7}}, w);
      pen.Path({{5, 12}, {14.8f, 12}}, w);
      pen.Path({{5, 17}, {10.8f, 17}}, w);
      pen.Path({{16.2f, 14.2f}, {16.2f, 20.2f}, {21.2f, 17.2f}}, 1.7f, true);
      break;
    case kSettings: case kGear: {
      pen.Ring(12, 12, 3.15f, 1.7f);
      pen.Ring(12, 12, 6.15f, 1.6f);
      for (int i = 0; i < 8; ++i) {
        float a = i * pi / 4;
        pen.Path({{12 + 6.0f * std::cos(a), 12 + 6.0f * std::sin(a)},
                  {12 + 8.35f * std::cos(a), 12 + 8.35f * std::sin(a)}},
                 2.0f);
      }
      break;
    }
    case kLock: {
      pen.Arc(12,11.2f,4.4f,pi,2*pi,1.7f);
      pen.Path({{7.6f,11.2f},{7.6f,12.6f}},w);
      pen.Path({{16.4f,11.2f},{16.4f,12.6f}},w);
      pen.RoundRect(5.6f,11.2f,18.4f,20.4f,2.4f,false,w);
      pen.Disc(12,15.2f,1.3f);
      pen.Path({{12,16.0f},{12,17.6f}},1.7f);
      break;
    }
    case kSearch: case kFind:
      pen.Ring(10.6f, 10.6f, 6.1f, w);
      pen.Path({{15.2f, 15.2f}, {19.9f, 19.9f}}, 2.1f); break;
    case kPin:
      pen.Path({{9.2f, 4.2f}, {14.8f, 4.2f}, {14.0f, 10.8f},
                {16.9f, 13.8f}, {7.1f, 13.8f}, {10.0f, 10.8f}}, w, true);
      pen.Path({{12, 13.8f}, {12, 20.4f}}, 1.7f); break;
    case kGlobe:
      pen.Ring(12, 12, 8.35f, w);
      pen.Ellipse(12, 12, 3.9f, 8.35f, 1.45f);
      pen.Path({{3.9f, 9.2f}, {20.1f, 9.2f}}, 1.35f);
      pen.Path({{3.9f, 14.8f}, {20.1f, 14.8f}}, 1.35f); break;
    case kReader:
      pen.Cubic(12, 6.2f, 9.5f, 4.9f, 7.2f, 4.6f, 5.0f, 4.9f, w);
      pen.Cubic(5.0f, 4.9f, 5.0f, 10, 5.0f, 15, 5.0f, 19.1f, w);
      pen.Cubic(5.0f, 19.1f, 7.4f, 18.8f, 9.8f, 19.3f, 12, 20.4f, w);
      pen.Cubic(12, 20.4f, 14.2f, 19.3f, 16.6f, 18.8f, 19.0f, 19.1f, w);
      pen.Cubic(19.0f, 19.1f, 19.0f, 15, 19.0f, 10, 19.0f, 4.9f, w);
      pen.Cubic(19.0f, 4.9f, 16.8f, 4.6f, 14.5f, 4.9f, 12, 6.2f, w);
      pen.Path({{12, 6.2f}, {12, 20.4f}}, 1.5f); break;
    case kTranslate:
      pen.Ring(12, 12, 8.35f, w);
      pen.Path({{7.6f, 9.2f}, {16.4f, 9.2f}}, 1.6f);
      pen.Path({{12, 7.2f}, {12, 11.0f}}, 1.6f);
      pen.Path({{9.0f, 16.8f}, {12.4f, 11.6f}, {15.6f, 16.8f}}, 1.6f);
      break;
    case kSync:
      pen.Arc(12, 12, 7.1f, -0.45f, 2.35f, w);
      pen.Arc(12, 12, 7.1f, pi - 0.45f, pi + 2.35f, w);
      pen.Path({{15.2f, 4.7f}, {18.9f, 6.9f}, {18.4f, 11.2f}}, w);
      pen.Path({{8.8f, 19.3f}, {5.1f, 17.1f}, {5.6f, 12.8f}}, w);
      break;
    case kToggleOn: case kToggleOff: {
      pen.RoundRect(1, 8, 23, 16, 4, kind == kToggleOn, 1.6f);
      if (kind == kToggleOff) {
        Pen knob{canvas, 0xf2, 0xe7, 0xcb};
        knob.glyph_n = pen.glyph_n; knob.ox = pen.ox; knob.oy = pen.oy;
        knob.Disc(5.2f, 12, 2.9f);
      } else {
        Pen knob{canvas, 0, 0, 0};
        knob.glyph_n = pen.glyph_n; knob.ox = pen.ox; knob.oy = pen.oy;
        knob.Disc(18.8f, 12, 2.9f);
      }
      break;
    }
    case kMute: {
      std::vector<std::pair<float, float>> spk = {
          {5.0f, 10.0f}, {8.8f, 10.0f}, {14.0f, 6.2f},
          {14.0f, 17.8f}, {8.8f, 14.0f}, {5.0f, 14.0f}};
      pen.Poly(spk, true); pen.Path(spk, 1.4f, true);
      pen.Path({{16.6f, 9.6f}, {20.8f, 14.4f}}, 1.7f);
      pen.Path({{20.8f, 9.6f}, {16.6f, 14.4f}}, 1.7f); break;
    }
    case kGroup:
      pen.RoundRect(4.2f, 7.2f, 19.8f, 16.8f, 4.8f, false, w);
      pen.Disc(8.6f, 12, 1.5f);
      pen.Path({{12.2f, 12}, {16.8f, 12}}, 1.7f); break;
    case kPuzzle: {
      // مسار بازل الكود: نتوء أعلى/أسفل وتجويف
      // أيمن/أيسر، بوزن 1.9 كما الكود.
      const float pw = 1.9f;
      pen.Path({{20.5f,11},{19,11},{19,7},{17,5},{13,5}},pw);
      pen.Arc(10.5f,5,2.5f,0,-pi,pw);
      pen.Path({{8,5},{4,5},{2,7},{2,10.8f},{3.5f,10.8f}},pw);
      pen.Arc(3.5f,13.5f,2.7f,-pi/2,pi/2,pw);
      pen.Path({{3.5f,16.2f},{2,16.2f},{2,20},{4,22},{7.8f,22}},pw);
      pen.Arc(10.5f,22,2.7f,pi,0,pw);
      pen.Path({{13.2f,22},{17,22},{19,20},{19,16},{20.5f,16}},pw);
      pen.Arc(20.5f,13.5f,2.5f,pi/2,-pi/2,pw);
      break;
    }
    case kProfile: {
      // قرص كريمي ممتلئ ورأس/كتفان داكنان كما الكود.
      pen.Disc(12, 12, 10.5f);
      canvas.FlushCoverage();
      Pen dark{canvas, 0x4a, 0x3c, 0x1d};
      dark.glyph_n = pen.glyph_n; dark.ox = pen.ox; dark.oy = pen.oy;
      dark.Disc(12, 9.4f, 3.3f);
      std::vector<std::pair<float, float>> shoulders;
      for (int i = 0; i <= 20; ++i) {
        float a = pi + i * pi / 20;
        shoulders.push_back({12 + 6.1f * std::cos(a),
                             20.9f + 7.2f * std::sin(a)});
      }
      shoulders.push_back({18.1f, 18.2f});
      shoulders.push_back({5.9f, 18.2f});
      dark.Poly(shoulders, true);
      break;
    }
    case kOnyx: {
      std::vector<std::pair<float, float>> outer = {
          {12, 2.2f}, {21.8f, 12}, {12, 21.8f}, {2.2f, 12}};
      std::vector<std::pair<float, float>> inner = {
          {12, 7.6f}, {16.4f, 12}, {12, 16.4f}, {7.6f, 12}};
      pen.Path(outer, 2.0f, true);
      pen.Poly(inner, true);
      break;
    }
    case kSidebarBars:
      // قارئ الكود: مستطيل وفاصل وثلاثة خطوط.
      pen.RoundRect(3.0f, 3.5f, 21.0f, 20.5f, 3.0f, false, w);
      pen.Path({{9, 3.5f}, {9, 20.5f}}, w);
      pen.Path({{12.5f, 8.5f}, {17.5f, 8.5f}}, w);
      pen.Path({{12.5f, 12}, {17.5f, 12}}, w);
      pen.Path({{12.5f, 15.5f}, {17.5f, 15.5f}}, w);
      break;
    case kExit:
      pen.Path({{14.2f, 4.4f}, {6.2f, 4.4f}, {6.2f, 19.6f},
                {14.2f, 19.6f}}, w);
      pen.Path({{10.2f, 12}, {19.8f, 12}}, w);
      pen.Path({{16.2f, 8.4f}, {19.8f, 12}, {16.2f, 15.6f}}, w); break;
    case kHelp:
      pen.Ring(12, 12, 8.35f, w);
      pen.Arc(12, 10.1f, 3.15f, -2.9f, 0.85f, 1.75f);
      pen.Path({{14.7f, 12.3f}, {12, 14.7f}}, 1.75f);
      pen.Disc(12, 17.5f, 1.15f); break;
    case kPrinter:
      pen.Path({{7.2f, 9.0f}, {7.2f, 4.6f}, {16.8f, 4.6f},
                {16.8f, 9.0f}}, 1.7f);
      pen.RoundRect(4.2f, 9.0f, 19.8f, 16.4f, 2.2f, false, w);
      pen.Path({{7.6f, 14.0f}, {7.6f, 19.8f}, {16.4f, 19.8f},
                {16.4f, 14.0f}}, 1.7f); break;
    case kZoomIn:
      pen.Ring(10.6f, 10.6f, 6.1f, w);
      pen.Path({{15.2f, 15.2f}, {19.9f, 19.9f}}, 2.1f);
      pen.Path({{10.6f, 7.9f}, {10.6f, 13.3f}}, 1.65f);
      pen.Path({{7.9f, 10.6f}, {13.3f, 10.6f}}, 1.65f); break;
    case kKey:
      pen.Ring(8.2f, 12, 4.1f, 1.75f);
      pen.Ring(15.8f, 12, 4.1f, 1.75f);
      pen.Disc(8.2f, 12, 1.05f); pen.Disc(15.8f, 12, 1.05f); break;
    case kPages:
      pen.RoundRect(8.6f, 4.6f, 19.4f, 17.4f, 2.6f, false, w);
      pen.Path({{5.6f, 8.2f}, {5.6f, 17.4f}}, 1.7f);
      pen.Arc(7.6f, 17.4f, 2.0f, pi / 2, pi, 1.7f);
      pen.Path({{7.6f, 19.4f}, {15.6f, 19.4f}}, 1.7f); break;
    case kTrayDownload:
      pen.Path({{12, 4.2f}, {12, 14.6f}}, w);
      pen.Path({{7.6f, 10.6f}, {12, 15.0f}, {16.4f, 10.6f}}, w);
      pen.Path({{5.0f, 16.4f}, {5.0f, 19.8f}, {19.0f, 19.8f},
                {19.0f, 16.4f}}, w); break;
    case kTools:
      pen.Ring(12, 12, 3.5f, 1.75f);
      for (int i = 0; i < 8; ++i) {
        float a = i * pi / 4 + pi / 8;
        pen.Path({{12 + 5.7f * std::cos(a), 12 + 5.7f * std::sin(a)},
                  {12 + 8.3f * std::cos(a), 12 + 8.3f * std::sin(a)}},
                 1.85f);
      }
      break;
    case kMenuDots:
      pen.Disc(12, 4.5f, 2.0f); pen.Disc(12, 12, 2.0f);
      pen.Disc(12, 19.5f, 2.0f); break;
  }
}

// TEAM20: صورة زر كروم كاملة الحجم (w×h): خلفية الزر
// مرسومة فيها لأن أزرار CEF ترسم لون ثيم التولبار فوق
// SetBackgroundColor (مقاس باللقطة: تبويبات غير نشطة
// وأزرار نافذة/نجمة ظهرت مستطيلات #463a20 على شريط/
// حبة أغمق). hover: مستطيل مدوّر أفتح داخل الحواف
// (inset/radius) كما نعومة Chrome؛ outline: إطار مدوّر
// خافت (زر بحث التبويبات في المعتمدة).
// TEAM26: تعبئة متدرجة رأسيًا (قاع اختياري) حتى يتصل
// صف التبويب النشط بجناحيه بلا إطار داخلي مستطيل.
inline void FillBg(Canvas& canvas, int w, int h, cef_color_t bg,
                   cef_color_t grad_bottom = 0) {
  for (int y = 0; y < h; ++y) {
    float t = grad_bottom && h > 1 ? float(y) / (h - 1) : 0.0f;
    auto ch = [&](int i) {
      float a = i == 0 ? CefColorGetR(bg) : i == 1 ? CefColorGetG(bg)
                                                   : CefColorGetB(bg);
      float b = !grad_bottom ? a
                : i == 0     ? CefColorGetR(grad_bottom)
                : i == 1     ? CefColorGetG(grad_bottom)
                             : CefColorGetB(grad_bottom);
      return static_cast<uint8_t>(a + (b - a) * t + 0.5f);
    };
    for (int x = 0; x < w; ++x) {
      uint8_t* out = &canvas.px[(y * w + x) * 4];
      out[0] = ch(0); out[1] = ch(1); out[2] = ch(2); out[3] = 255;
    }
  }
}
inline CefRefPtr<CefImage> MakeRect(Kind kind, int w, int h, int glyph,
                                    cef_color_t fg, cef_color_t bg,
                                    cef_color_t hover_fill = 0,
                                    cef_color_t outline = 0,
                                    cef_color_t grad_bottom = 0) {
  Canvas canvas(w, h);
  FillBg(canvas, w, h, bg, grad_bottom);
  auto rounded = [&](cef_color_t c, float inset, float radius,
                     bool border_only) {
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float qx = std::clamp(x + 0.5f, inset + radius, w - inset - radius);
        float qy = std::clamp(y + 0.5f, inset + radius, h - inset - radius);
        float d = std::sqrt((x + 0.5f - qx) * (x + 0.5f - qx) +
                            (y + 0.5f - qy) * (y + 0.5f - qy));
        float a = std::clamp(radius - d + 0.5f, 0.0f, 1.0f);
        if (border_only)
          a *= std::clamp(d - (radius - 1.2f) + 0.5f, 0.0f, 1.0f);
        canvas.Blend(x, y, static_cast<uint8_t>(CefColorGetR(c)),
                     static_cast<uint8_t>(CefColorGetG(c)),
                     static_cast<uint8_t>(CefColorGetB(c)), a);
      }
  };
  if (hover_fill && w >= 50) { // TEAM26 قرص ناعم إلا أزرار النافذة
    // TEAM23: hover أزرار النافذة مستطيل كامل كما Windows.
    for (int i = 0; i < w * h; ++i) {
      canvas.px[i * 4] = static_cast<uint8_t>(CefColorGetR(hover_fill));
      canvas.px[i * 4 + 1] = static_cast<uint8_t>(CefColorGetG(hover_fill));
      canvas.px[i * 4 + 2] = static_cast<uint8_t>(CefColorGetB(hover_fill));
      canvas.px[i * 4 + 3] = 255;
    }
  } else if (hover_fill) rounded(hover_fill, 1.0f, std::min(w, h) / 2.0f - 1.0f, false);  // TEAM21 قرص hover
  if (outline) rounded(outline, 1.0f, 10.0f, true);
  float off_x = (w - glyph) / 2.0f, off_y = (h - glyph) / 2.0f;
  Pen pen{canvas, static_cast<uint8_t>(CefColorGetR(fg)),
          static_cast<uint8_t>(CefColorGetG(fg)),
          static_cast<uint8_t>(CefColorGetB(fg)),
          static_cast<float>(glyph), off_x, off_y};
  DrawGlyph(canvas, pen, kind);
  canvas.FlushCoverage();  // TEAM24
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, w, h, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, canvas.px.data(),
                   canvas.px.size());
  return image;
}

// TEAM20: تركيب صورة قائمة (favicon حقيقي/بلاطة حرف)
// متمركزة فوق خلفية زر كاملة الحجم، بنفس سبب MakeRect.
inline CefRefPtr<CefImage> CompositeOnBg(CefRefPtr<CefImage> glyph_img,
                                         int w, int h, cef_color_t bg,
                                         cef_color_t hover_fill = 0,
                                         cef_color_t grad_bottom = 0) {
  Canvas canvas(w, h);
  FillBg(canvas, w, h, bg, grad_bottom);
  if (hover_fill) {
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float qx = std::clamp(x + 0.5f, 10.0f, w - 10.0f);
        float qy = std::clamp(y + 0.5f, 10.0f, h - 10.0f);
        float d = std::sqrt((x + 0.5f - qx) * (x + 0.5f - qx) +
                            (y + 0.5f - qy) * (y + 0.5f - qy));
        canvas.Blend(x, y, static_cast<uint8_t>(CefColorGetR(hover_fill)),
                     static_cast<uint8_t>(CefColorGetG(hover_fill)),
                     static_cast<uint8_t>(CefColorGetB(hover_fill)),
                     std::clamp(8.0f - d + 0.5f, 0.0f, 1.0f));
      }
  }
  int pw = 0, ph = 0;
  if (glyph_img) {
    auto bmp = glyph_img->GetAsBitmap(1.0f, CEF_COLOR_TYPE_RGBA_8888,
                                      CEF_ALPHA_TYPE_POSTMULTIPLIED, pw, ph);
    if (bmp && pw > 0 && ph > 0) {
      std::vector<uint8_t> raw(static_cast<size_t>(pw) * ph * 4);
      bmp->GetData(raw.data(), raw.size(), 0);
      // VIS2: favicon 32px داخل زر 20x24 كان يُقصّ شريطًا
      // عموديًا؛ تصغير فقط عند تجاوز الحاوية مع حفظ النسبة.
      int dw = pw, dh = ph;
      if (pw > w - 4 || ph > h - 4) {
        float scale = std::min((w - 4) / static_cast<float>(pw),
                               (h - 4) / static_cast<float>(ph));
        dw = std::max(1, static_cast<int>(pw * scale));
        dh = std::max(1, static_cast<int>(ph * scale));
      }
      int ox = (w - dw) / 2, oy = (h - dh) / 2;
      for (int y = 0; y < dh; ++y)
        for (int x = 0; x < dw; ++x) {
          int sx = x * pw / dw, sy = y * ph / dh;
          const uint8_t* p = &raw[(sy * pw + sx) * 4];
          canvas.Blend(ox + x, oy + y, p[0], p[1], p[2], p[3] / 255.0f);
        }
    }
  }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, w, h, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, canvas.px.data(),
                   canvas.px.size());
  return image;
}

// خلفية حبة مستطيلة مدوّرة تُرسم صورةً: خلفية CefPanel
// المتداخلة لا تُرسم في CEF Views (أثبتته اللقطات)، فالحبة
// صورة خلف صف الأزرار بتخطيط Fill.
// TEAM18-SIDEBAR: مستطيل صلب (فاصل/حد 1px)؛ Pill
// بنصف قطر صفر شفاف تقريبًا فلا يصلح خطًا.
inline CefRefPtr<CefImage> Rect(int width, int height, cef_color_t color) {
  std::vector<uint8_t> px(width * height * 4, 0);
  for (int i = 0; i < width * height; ++i) {
    px[i * 4] = static_cast<uint8_t>(CefColorGetR(color));
    px[i * 4 + 1] = static_cast<uint8_t>(CefColorGetG(color));
    px[i * 4 + 2] = static_cast<uint8_t>(CefColorGetB(color));
    px[i * 4 + 3] = 255;
  }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, width, height, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
  return image;
}
inline CefRefPtr<CefImage> Pill(int width, int height, cef_color_t color,
                                int radius = 8) {
  static std::map<std::tuple<int, int, uint32_t, int>, CefRefPtr<CefImage>>
      cache;
  auto key = std::make_tuple(width, height, static_cast<uint32_t>(color),
                             radius);
  if (auto it = cache.find(key); it != cache.end()) return it->second;
  std::vector<uint8_t> px(width * height * 4, 0);
  uint8_t r = CefColorGetR(color), g = CefColorGetG(color),
          b = CefColorGetB(color);
  for (int y = 0; y < height; ++y)
    for (int x = 0; x < width; ++x) {
      float qx = std::clamp(static_cast<float>(x), static_cast<float>(radius),
                            static_cast<float>(width - radius - 1));
      float qy = std::clamp(static_cast<float>(y), static_cast<float>(radius),
                            static_cast<float>(height - radius - 1));
      float d = std::sqrt((x - qx) * (x - qx) + (y - qy) * (y - qy));
      float a = std::clamp(radius - d + 0.5f, 0.0f, 1.0f);
      uint8_t* p = &px[(y * width + x) * 4];
      p[0] = r; p[1] = g; p[2] = b;
      p[3] = static_cast<uint8_t>(a * 255);
    }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, width, height, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
  cache[key] = image;
  return image;
}

// زاوية حبة مدوّرة بقوس AA (تبويب عمودي/ضيق
// ورقاقة مجموعة): مركز القوس عند (radius,radius)
// لأعلى-يسار الحبة، ويُزاح لأسفل بمقدار ارتفاع
// الصف الأوسط. الحد 1px على القوس.
inline CefRefPtr<CefImage> PillCornerR(bool left, bool top, int radius,
                                       int band_h, int mid_h,
                                       cef_color_t inside,
                                       cef_color_t border,
                                       cef_color_t outside) {
  const int w = radius, h = band_h;
  const float cx = left ? static_cast<float>(radius) : 0.0f;
  const float cy = top ? static_cast<float>(radius)
                       : static_cast<float>(radius - band_h - mid_h);
  std::vector<uint8_t> px(w * h * 4, 0);
  auto chan = [](cef_color_t c, int i) -> float {
    return i == 0 ? CefColorGetR(c) : i == 1 ? CefColorGetG(c)
                                            : CefColorGetB(c);
  };
  for (int y = 0; y < h; ++y)
    for (int x = 0; x < w; ++x) {
      float acc[3] = {0, 0, 0};
      const int kSub = 4;
      for (int sy = 0; sy < kSub; ++sy)
        for (int sx = 0; sx < kSub; ++sx) {
          float qx = x + (sx + 0.5f) / kSub;
          float qy = y + (sy + 0.5f) / kSub;
          float d = std::sqrt((qx - cx) * (qx - cx) +
                              (qy - cy) * (qy - cy));
          cef_color_t c = d > radius ? outside
                          : d > radius - 1 ? border
                                           : inside;
          for (int i = 0; i < 3; ++i) acc[i] += chan(c, i);
        }
      uint8_t* out = &px[(y * w + x) * 4];
      for (int i = 0; i < 3; ++i)
        out[i] = static_cast<uint8_t>(acc[i] / (kSub * kSub) + 0.5f);
      out[3] = 255;
    }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, w, h, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
  return image;
}

// بلاطة موقع للتبويب: مربع مدوّر بحرف الموقع (بديل favicon
// حتى يصل favicon الحقيقي من المحرك — عيب مرقم).
inline CefRefPtr<CefImage> SiteTile(char letter, int size, bool active) {
  Canvas canvas(size);
  Pen bg{canvas, static_cast<uint8_t>(active ? 0 : 255),
         static_cast<uint8_t>(active ? 0 : 255),
         static_cast<uint8_t>(active ? 0 : 255)};
  bg.RoundRect(2, 2, 22, 22, 5, true);
  // خط 5×7 مصغر للحروف اللاتينية والأرقام.
  static const std::map<char, std::vector<const char*>> kFont = {
      {'A', {"01110","10001","10001","11111","10001","10001","10001"}},
      {'B', {"11110","10001","10001","11110","10001","10001","11110"}},
      {'C', {"01110","10001","10000","10000","10000","10001","01110"}},
      {'D', {"11100","10010","10001","10001","10001","10010","11100"}},
      {'E', {"11111","10000","10000","11110","10000","10000","11111"}},
      {'F', {"11111","10000","10000","11110","10000","10000","10000"}},
      {'G', {"01110","10001","10000","10111","10001","10001","01111"}},
      {'H', {"10001","10001","10001","11111","10001","10001","10001"}},
      {'I', {"01110","00100","00100","00100","00100","00100","01110"}},
      {'J', {"00111","00010","00010","00010","00010","10010","01100"}},
      {'K', {"10001","10010","10100","11000","10100","10010","10001"}},
      {'L', {"10000","10000","10000","10000","10000","10000","11111"}},
      {'M', {"10001","11011","10101","10101","10001","10001","10001"}},
      {'N', {"10001","11001","10101","10011","10001","10001","10001"}},
      {'O', {"01110","10001","10001","10001","10001","10001","01110"}},
      {'P', {"11110","10001","10001","11110","10000","10000","10000"}},
      {'Q', {"01110","10001","10001","10001","10101","10010","01101"}},
      {'R', {"11110","10001","10001","11110","10100","10010","10001"}},
      {'S', {"01111","10000","10000","01110","00001","00001","11110"}},
      {'T', {"11111","00100","00100","00100","00100","00100","00100"}},
      {'U', {"10001","10001","10001","10001","10001","10001","01110"}},
      {'V', {"10001","10001","10001","10001","10001","01010","00100"}},
      {'W', {"10001","10001","10001","10101","10101","10101","01010"}},
      {'X', {"10001","01010","00100","00100","00100","01010","10001"}},
      {'Y', {"10001","01010","00100","00100","00100","00100","00100"}},
      {'Z', {"11111","00001","00010","00100","01000","10000","11111"}},
      {'0', {"01110","10001","10011","10101","11001","10001","01110"}},
      {'1', {"00100","01100","00100","00100","00100","00100","01110"}},
      {'2', {"01110","10001","00001","00110","01000","10000","11111"}},
      {'3', {"11111","00010","00100","00010","00001","10001","01110"}},
      {'4', {"00010","00110","01010","10010","11111","00010","00010"}},
      {'5', {"11111","10000","11110","00001","00001","10001","01110"}},
      {'6', {"00110","01000","10000","11110","10001","10001","01110"}},
      {'7', {"11111","00001","00010","00100","01000","01000","01000"}},
      {'8', {"01110","10001","10001","01110","10001","10001","01110"}},
      {'9', {"01110","10001","10001","01111","00001","00010","01100"}},
  };
  char up = letter >= 'a' && letter <= 'z' ? letter - 32 : letter;
  auto it = kFont.find(up);
  if (it != kFont.end()) {
    Pen fg{canvas, static_cast<uint8_t>(active ? 255 : 0),
           static_cast<uint8_t>(active ? 255 : 0),
           static_cast<uint8_t>(active ? 255 : 0)};
    float cell = 13.0f / 7;
    for (int row = 0; row < 7; ++row)
      for (int col = 0; col < 5; ++col)
        if (it->second[row][col] == '1')
          fg.RoundRect(6.5f + col * cell, 5.5f + row * cell,
                       6.5f + (col + 1) * cell, 5.5f + (row + 1) * cell,
                       0.4f, true);
  }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, size, size, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, canvas.px.data(),
                   canvas.px.size());
  return image;
}

// TEAM22: نص مرسوم داخل صورة زر كاملة الخلفية بتشكيل
// Pango (عربي صحيح الاتجاه/الاتصال) بدل زر نص CEF الذي
// يرسم مستطيل ثيم وسيطًا حول العنوان. الخلفية لون السطح
// نفسه (نشط=تولبار، غير نشط=شريط) فلا مستطيل أصلًا.
inline CefRefPtr<CefImage> MakeTextImage(const std::string& text, int w,
                                         int h, cef_color_t fg,
                                         cef_color_t bg, bool align_right,
                                         int font_px = 13,
                                         int glyph_kind = -1,
                                         cef_color_t glyph_fg = 0,
                                         int pill_radius = 0,
                                         cef_color_t pill_fill = 0,
                                         cef_color_t hover_fill = 0,
                                         bool center = false,
                                         cef_color_t grad_bottom = 0) {
  Canvas canvas(w, h);
  FillBg(canvas, w, h, bg, grad_bottom);
  if (pill_radius > 0) {
    // TEAM26 ظل سفلي ناعم تحت الشريحة البارزة.
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float qx = std::clamp(x + 0.5f, static_cast<float>(pill_radius),
                              w - pill_radius - 0.5f);
        float qy = std::clamp(y - 1.5f, static_cast<float>(pill_radius),
                              h - pill_radius - 0.5f);
        float d = std::sqrt((x + 0.5f - qx) * (x + 0.5f - qx) +
                            (y - 1.5f - qy) * (y - 1.5f - qy));
        canvas.Blend(x, y, 0x24, 0x1a, 0x0c,
                     0.55f * std::clamp(pill_radius - d + 0.5f, 0.0f, 1.0f));
      }
    // حبة ممتلئة: خارجها bg وداخلها pill_fill بقوس AA.
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float qx = std::clamp(x + 0.5f, static_cast<float>(pill_radius),
                              w - pill_radius - 0.5f);
        float qy = std::clamp(y + 0.5f, static_cast<float>(pill_radius),
                              h - pill_radius - 0.5f);
        float d = std::sqrt((x + 0.5f - qx) * (x + 0.5f - qx) +
                            (y + 0.5f - qy) * (y + 0.5f - qy));
        canvas.Blend(x, y, static_cast<uint8_t>(CefColorGetR(pill_fill)),
                     static_cast<uint8_t>(CefColorGetG(pill_fill)),
                     static_cast<uint8_t>(CefColorGetB(pill_fill)),
                     std::clamp(pill_radius - d + 0.5f, 0.0f, 1.0f));
      }
  }
  if (hover_fill) {
    // TEAM23: قرص hover ناعم خلف الرمز/النص.
    float rad = std::min(w, h) / 2.0f - 1.0f;
    for (int y = 0; y < h; ++y)
      for (int x = 0; x < w; ++x) {
        float qx = std::clamp(x + 0.5f, rad + 1, w - rad - 1);
        float qy = std::clamp(y + 0.5f, rad + 1, h - rad - 1);
        float d = std::sqrt((x + 0.5f - qx) * (x + 0.5f - qx) +
                            (y + 0.5f - qy) * (y + 0.5f - qy));
        canvas.Blend(x, y, static_cast<uint8_t>(CefColorGetR(hover_fill)),
                     static_cast<uint8_t>(CefColorGetG(hover_fill)),
                     static_cast<uint8_t>(CefColorGetB(hover_fill)),
                     std::clamp(rad - d + 0.5f, 0.0f, 1.0f));
      }
  }
  int text_x0 = 2;
  // شارة عدّاد (رقم واحد مع رمز): قرص صغير أسفل
  // الرمز كما مرجع الإضافات، لا نص بجانبه يختفي.
  const bool badge = glyph_kind >= 0 && text.size() == 1 &&
                     text[0] >= '0' && text[0] <= '9' &&
                     pill_radius == 0;
  if (glyph_kind >= 0) {
    // رمز الشريحة أصغر من رمز الشارة كما المرجع.
    float gs = pill_radius > 0 ? 24.0f
               : badge         ? 40.0f
                               : h * 0.72f;
    Pen pen{canvas, static_cast<uint8_t>(CefColorGetR(glyph_fg)),
            static_cast<uint8_t>(CefColorGetG(glyph_fg)),
            static_cast<uint8_t>(CefColorGetB(glyph_fg)), gs,
            align_right ? w - gs - 8.0f : 6.0f, (h - gs) / 2.0f};
    DrawGlyph(canvas, pen, static_cast<Kind>(glyph_kind));
    canvas.FlushCoverage();  // TEAM24
    text_x0 = align_right ? 2 : static_cast<int>(gs) + 10;
    if (badge) {
      Pen box{canvas, 0x4b, 0x3f, 0x23};
      box.glyph_n = 24.0f;
      box.ox = w - 30.0f;
      box.oy = h / 2.0f + 1.0f;
      box.RoundRect(0, 0, 26, 21, 7, true);
      canvas.FlushCoverage();
    }
  }
#ifdef _WIN32
  // Windows: رسم نص GDI على DIB بنفس Canvas (تشكيل عربي من
  // نظام Windows نفسه؛ Segoe UI كما خط واجهة عبد الله).
  {
    int avail = badge ? 26
                : w - text_x0 - (glyph_kind >= 0 && align_right
                                     ? static_cast<int>(h * 0.72f) + 10
                                     : 2);
    avail = std::max(8, avail);
    int u16len = MultiByteToWideChar(CP_UTF8, 0, text.c_str(), -1,
                                     nullptr, 0);
    std::wstring wtext(u16len > 0 ? u16len : 1, L'\0');
    if (u16len > 0)
      MultiByteToWideChar(CP_UTF8, 0, text.c_str(), -1, wtext.data(),
                          u16len);
    if (!wtext.empty() && wtext.back() == L'\0') wtext.pop_back();
    BITMAPINFO bmi{};
    bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;  // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    void* bits = nullptr;
    HDC dc = CreateCompatibleDC(nullptr);
    HBITMAP dib = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &bits,
                                   nullptr, 0);
    if (dc && dib && bits) {
      HGDIOBJ old_bmp = SelectObject(dc, dib);
      auto* px = static_cast<uint8_t*>(bits);
      for (int i = 0; i < w * h; ++i) {  // RGBA -> BGRA لـGDI
        px[i * 4] = canvas.px[i * 4 + 2];
        px[i * 4 + 1] = canvas.px[i * 4 + 1];
        px[i * 4 + 2] = canvas.px[i * 4];
        px[i * 4 + 3] = canvas.px[i * 4 + 3];
      }
      HFONT font = CreateFontW(
          -static_cast<int>(font_px), 0, 0, 0, FW_NORMAL, FALSE, FALSE,
          FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
          CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY,
          DEFAULT_PITCH | FF_DONTCARE, L"Segoe UI");
      HGDIOBJ old_font = SelectObject(dc, font);
      SetBkMode(dc, TRANSPARENT);
      SetTextColor(dc, RGB(CefColorGetR(fg), CefColorGetG(fg),
                           CefColorGetB(fg)));
      RECT rect;
      if (badge) {
        rect = {w - 30, h / 2 + 1, w - 4, h / 2 + 22};
      } else {
        rect = {text_x0, 0, text_x0 + avail, h};
      }
      UINT fmt = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS |
                 ((center || badge) ? DT_CENTER
                  : align_right     ? DT_RIGHT
                                    : DT_LEFT);
      DrawTextW(dc, wtext.c_str(), -1, &rect, fmt);
      GdiFlush();
      for (int i = 0; i < w * h; ++i) {  // BGRA -> RGBA، ألفا الأصل
        canvas.px[i * 4] = px[i * 4 + 2];
        canvas.px[i * 4 + 1] = px[i * 4 + 1];
        canvas.px[i * 4 + 2] = px[i * 4];
      }
      SelectObject(dc, old_font);
      DeleteObject(font);
      SelectObject(dc, old_bmp);
    }
    if (dib) DeleteObject(dib);
    if (dc) DeleteDC(dc);
  }
#else
  cairo_surface_t* surf = cairo_image_surface_create_for_data(
      canvas.px.data(), CAIRO_FORMAT_ARGB32, w, h, w * 4);
  cairo_t* cr = cairo_create(surf);
  // Canvas RGBA مستقيم؛ Cairo ARGB32 على little-endian
  // BGRA في الذاكرة: نبدّل R/B قبل الرسم وبعده.
  for (int i = 0; i < w * h; ++i) std::swap(canvas.px[i * 4], canvas.px[i * 4 + 2]);
  PangoLayout* layout = pango_cairo_create_layout(cr);
  PangoFontDescription* desc = pango_font_description_from_string("Sans");
  pango_font_description_set_absolute_size(desc, font_px * PANGO_SCALE);
  pango_layout_set_font_description(layout, desc);
  pango_layout_set_text(layout, text.c_str(), -1);
  int avail = badge ? 26
              : w - text_x0 - (glyph_kind >= 0 && align_right
                                   ? static_cast<int>(h * 0.72f) + 10
                                   : 2);
  pango_layout_set_width(layout, std::max(8, avail) * PANGO_SCALE);
  pango_layout_set_ellipsize(layout, PANGO_ELLIPSIZE_END);
  pango_layout_set_alignment(
      layout, (center || badge) ? PANGO_ALIGN_CENTER
              : align_right     ? PANGO_ALIGN_RIGHT
                                : PANGO_ALIGN_LEFT);
  int tw = 0, th = 0;
  pango_layout_get_pixel_size(layout, &tw, &th);
  cairo_set_source_rgb(cr, CefColorGetR(fg) / 255.0, CefColorGetG(fg) / 255.0,
                       CefColorGetB(fg) / 255.0);
  if (badge)
    cairo_move_to(cr, w - 30.0, h / 2.0 + 1.0 + (21 - th) / 2.0);
  else
    cairo_move_to(cr, text_x0, (h - th) / 2.0);
  pango_cairo_show_layout(cr, layout);
  cairo_surface_flush(surf);
  for (int i = 0; i < w * h; ++i) std::swap(canvas.px[i * 4], canvas.px[i * 4 + 2]);
  g_object_unref(layout);
  pango_font_description_free(desc);
  cairo_destroy(cr);
  cairo_surface_destroy(surf);
#endif
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, w, h, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, canvas.px.data(),
                   canvas.px.size());
  return image;
}
}  // namespace icon
