#!/usr/bin/env python3
"""WAVE13-UI: توليد أصول خلفية NTP الساحلية والسكة.

المصدر: صورة ساحل جوي مولَّدة فوتوغرافيًا بأداة توليد
الصور في Muse بتاريخ 2026-12-21 (لا أصل طرف ثالث ولا
نسخ من صورة Brave؛ التكوين أقرب لمرجعها المقاس
1920×1080: غابة خضراء يسارًا، شاطئ صخري قطري برغوة
بيضاء، بحر فيروزي/أزرق يمينًا وصخرة معزولة، ضوء نهار
ساطع بدل جبل الغروب الداكن السابق). الأصل الخام:
assets/ntp-coast-aerial-source.webp (2048x1152).

المخرجات:
- assets/ntp-coast-aerial.jpg (1600x900)
- assets/ntp-coast-aerial.jpg.b64 (سطر واحد، يضمّنه
  Rust في start_page.rs عبر include_str!)
- crates/shell/cef-host/ntp_background.h (نفس JPEG
  base64 لمضيف CEF + شريط زجاج السكة: أعمدة الصورة
  اليسرى 43px مموّهة ومغطاة بزجاج فاتح alpha=.55
  فوق #ffffff، مختصرة رأسيًا x4)

إعادة التوليد: python3 assets/make-ntp-background.py
"""
import base64
import io
import os

import numpy as np
from PIL import Image, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "assets", "ntp-coast-aerial-source.webp")
JPG = os.path.join(ROOT, "assets", "ntp-coast-aerial.jpg")
B64 = JPG + ".b64"
HEADER = os.path.join(
    ROOT, "crates", "shell", "cef-host", "ntp_background.h")


def main():
    src = Image.open(SRC).convert("RGB")
    graded = src.resize((1600, 900), Image.LANCZOS)
    buf = io.BytesIO()
    graded.save(buf, "JPEG", quality=80, optimize=True)
    data = buf.getvalue()
    with open(JPG, "wb") as f:
        f.write(data)
    b64 = base64.b64encode(data).decode()
    with open(B64, "w") as f:
        f.write(b64 + "\n")

    # شريط زجاج السكة: يسار الصورة عند مقاس النافذة
    # المرجعي 1344 (السكة 42+1)، تمويه زجاجي وغطاء فاتح.
    ref = src.resize((1344, 756), Image.LANCZOS)
    strip = ref.crop((0, 0, 43, 666)).filter(
        ImageFilter.GaussianBlur(6))
    arr = np.asarray(strip).astype(float)
    glass = arr * 0.45 + np.array([255, 255, 255]) * 0.55
    glass_im = Image.fromarray(glass.astype(np.uint8)).resize(
        (43, 167), Image.LANCZOS)
    raw = np.asarray(glass_im).tobytes()

    lines = [
        "// WAVE13-UI: أصول مولَّدة بـassets/make-ntp-background.py",
        "// — لا تُحرَّر يدويًا. خلفية NTP ساحل جوي فوتوغرافية",
        "// مولَّدة (مصدرها في سكربت التوليد ووثيقة WAVE13-UI)",
        "// وشريط زجاج السكة المشتق من أعمدتها اليسرى.",
        "#pragma once",
        "#include <cstdint>",
        "",
        "static const char kNtpBackgroundJpegB64[] =",
    ]
    for i in range(0, len(b64), 100):
        lines.append('    "%s"' % b64[i:i + 100])
    lines.append(";")
    lines.append("")
    lines.append("// شريط زجاج السكة RGB ‏43x167 (رأسي x4 من 666).")
    lines.append("static const int kSidebarGlassW = 43;")
    lines.append("static const int kSidebarGlassH = 167;")
    lines.append("static const uint8_t kSidebarGlassRgb[] = {")
    for i in range(0, len(raw), 24):
        lines.append("    " + ",".join(str(b) for b in raw[i:i + 24]) + ",")
    lines.append("};")
    lines.append("")
    with open(HEADER, "w") as f:
        f.write("\n".join(lines))
    print("jpg", len(data), "b64", len(b64), "strip", len(raw))


if __name__ == "__main__":
    main()
