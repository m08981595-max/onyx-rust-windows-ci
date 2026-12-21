// ONYX RUST — تقسيم وحدات ترجمة stage7_host.cc الأصلي (19806 سطر)
// إلى ملفات أصغر بلا تغيير سلوك: التعريفات حرفيًا كما كانت،
// static المشتركة صارت إعلانات في stage7_host.h وتعريفات خارجية،
// والمحلية بقيت static. لا هوية منفصلة، local-only، لا VPN.
// هذا الملف: زجاج السكة من صورة NTP (ntp_background.h هنا فقط).

#include "stage7_icon.h"
#include "ntp_background.h"  // TEAM19: خلفية NTP + زجاج السكة

namespace icon {
void FillSidebarGlass(std::vector<uint8_t>& px, int w, int h,
                             int y0, int rail_h, int x_off) {
  for (int y = 0; y < h; ++y) {
    float fy = rail_h > 1
                   ? static_cast<float>(y0 + y) / (rail_h - 1) *
                         (kSidebarGlassH - 1)
                   : 0.0f;
    int sy = std::clamp(static_cast<int>(fy), 0, kSidebarGlassH - 2);
    float ty = std::clamp(fy - sy, 0.0f, 1.0f);
    for (int x = 0; x < w; ++x) {
      int sx = std::clamp(x_off + x, 0, kSidebarGlassW - 2);
      float tx = 0.0f;
      const uint8_t* a =
          &kSidebarGlassRgb[(sy * kSidebarGlassW + sx) * 3];
      const uint8_t* b =
          &kSidebarGlassRgb[((sy + 1) * kSidebarGlassW + sx) * 3];
      uint8_t* out = &px[(y * w + x) * 4];
      for (int c = 0; c < 3; ++c)
        out[c] = static_cast<uint8_t>(a[c] * (1 - ty) + b[c] * ty +
                                      tx * 0);
      out[3] = 255;
    }
  }
}
CefRefPtr<CefImage> SidebarGlassImage(int w, int h, int y0,
                                             int rail_h, int x_off,
                                             bool sep_line) {
  std::vector<uint8_t> px(w * h * 4, 0);
  FillSidebarGlass(px, w, h, y0, rail_h, x_off);
  if (sep_line) {
    // فاصل الصورة: خط 26x1 متمركز بلون بني خافت.
    int x0 = (w - 26) / 2;
    for (int x = x0; x < x0 + 26 && x < w; ++x) {
      uint8_t* out = &px[x * 4];
      out[0] = 0x8a; out[1] = 0x76; out[2] = 0x55; out[3] = 255;
    }
  }
  auto image = CefImage::CreateImage();
  image->AddBitmap(1.0f, w, h, CEF_COLOR_TYPE_RGBA_8888,
                   CEF_ALPHA_TYPE_POSTMULTIPLIED, px.data(), px.size());
  return image;
}
}  // namespace icon
