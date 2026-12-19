#!/usr/bin/env python3
"""TEAM19: توليد أصول خلفية NTP الفوتوغرافية والسكة الزجاجية.

المصدر: صورة جبل غروب مولَّدة فوتوغرافيًا بأداة توليد
الصور في Muse بتاريخ 2026-12-19 (لا أصل طرف ثالث ولا
نسخ من الصورة المعتمدة؛ التكوين مكافئ: سماء داكنة،
توهج غروب يسار الوسط، قمم ضبابية، كتلة صخرية يمينًا،
وادٍ غابي داكن). الأصل الخام:
assets/ntp-mountain-sunset-source.webp (2048x1024).

المخرجات:
- assets/ntp-mountain-sunset.jpg (1600x800، متدرجة لونيًا
  نحو لوحة الصورة المعتمدة المقاسة: gamma/gains/lift)
- assets/ntp-mountain-sunset.jpg.b64 (سطر واحد، يضمّنه
  Rust في start_page.rs عبر include_str!)
- crates/shell/cef-host/ntp_background.h (نفس JPEG
  base64 لمضيف CEF + شريط زجاج السكة: أعمدة الصورة
  اليسرى 43px مموّهة ومغطاة بزجاج داكن دافئ alpha=.5
  فوق #201911، مختصرة رأسيًا x4)

إعادة التوليد: python3 assets/make-ntp-background.py
"""
import base64
import io
import os

import numpy as np
from PIL import Image, ImageFilter

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "assets", "ntp-mountain-sunset-source.webp")
JPG = os.path.join(ROOT, "assets", "ntp-mountain-sunset.jpg")
B64 = JPG + ".b64"
HEADER = os.path.join(
    ROOT, "crates", "shell", "cef-host", "ntp_background.h")


def grade(im):
    """تدرج نحو لوحة الصورة المعتمدة (قياس MAE في TEAM19):
    رفع/تبريد ظلال، سماء عليا أميل للأزرق الرمادي كما
    الصورة، وتشتيت قرص الشمس الظاهر في المولَّدة إلى
    توهج منتشر بتمويه موضعي حوله."""
    a = np.asarray(im).astype(float) / 255.0
    out = np.clip((a ** 0.88) * 1.02 * np.array([0.95, 1.0, 1.14])
                  + 0.03, 0, 1)
    h = out.shape[0]
    cool = np.linspace(1.0, 0.0, h)[:, None, None] ** 2
    out = np.clip(out + cool * np.array([-0.015, 0.0, 0.035]), 0, 1)
    img = Image.fromarray((out * 255).astype(np.uint8))
    w, hh = img.size
    sun = img.crop((int(w * 0.20), int(hh * 0.34),
                    int(w * 0.36), int(hh * 0.52)))
    sun = sun.filter(ImageFilter.GaussianBlur(max(6, w // 90)))
    mask = Image.new("L", sun.size, 0)
    from PIL import ImageDraw
    ImageDraw.Draw(mask).ellipse(
        [0, 0, sun.size[0], sun.size[1]], fill=200)
    mask = mask.filter(ImageFilter.GaussianBlur(max(6, w // 70)))
    img.paste(sun, (int(w * 0.20), int(hh * 0.34)), mask)
    return img


def main():
    src = Image.open(SRC).convert("RGB")
    graded = grade(src.resize((1600, 800), Image.LANCZOS))
    buf = io.BytesIO()
    graded.save(buf, "JPEG", quality=78, optimize=True)
    data = buf.getvalue()
    with open(JPG, "wb") as f:
        f.write(data)
    b64 = base64.b64encode(data).decode()
    with open(B64, "w") as f:
        f.write(b64 + "\n")

    # شريط زجاج السكة: يسار الصورة عند مقاس النافذة
    # المرجعي 1344 (السكة 42+1)، تمويه زجاجي وغطاء داكن.
    ref = grade(src.resize((1344, 666), Image.LANCZOS))
    strip = ref.crop((0, 0, 43, 666)).filter(
        ImageFilter.GaussianBlur(6))
    arr = np.asarray(strip).astype(float)
    glass = arr * 0.5 + np.array([32, 25, 17]) * 0.5
    glass_im = Image.fromarray(glass.astype(np.uint8)).resize(
        (43, 167), Image.LANCZOS)
    raw = np.asarray(glass_im).tobytes()

    lines = [
        "// TEAM19: أصول مولَّدة بـassets/make-ntp-background.py",
        "// — لا تُحرَّر يدويًا. خلفية NTP جبل غروب فوتوغرافية",
        "// مولَّدة (مصدرها ورخصتها في سكربت التوليد ووثيقة",
        "// TEAM19) وشريط زجاج السكة المشتق من أعمدتها اليسرى.",
        "#pragma once",
        "#include <cstdint>",
        "",
        "static const char kNtpMountainJpegB64[] =",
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
