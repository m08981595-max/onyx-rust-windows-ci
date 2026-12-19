#!/usr/bin/env python3
"""TEAM20 إثبات مرئي محلي: نعومة/انحناءات/أيقونات كروم
(تبويبات/تولبار/حبة عنوان) مرآة للصورة المعتمدة،
الخلفية ثابتة كما هي بقرار عبد الله. لقطة 1344x756
بثلاثة تبويبات وسكة، MAE منطقة الكروم قبل (TEAM19)
وبعد، مباشرًا ومرآةً (المعتمدة LTR وكرومنا RTL فالمرآة
تقيس مطابقة الشكل)، ومقارنة مكدّسة + تراكب + قص كروم.
محلي Linux/CEF/Xvfb فقط؛ الحكم البصري لعبد الله.
"""
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team20"))
BASE = os.path.expanduser("~/.cache/onyx-team20-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team20-shots")
TARGET = os.path.expanduser(
    "~/workspace/user/media_library/image/image-6ee13dff.png")
BEFORE = os.path.join(SHOTS, "before-1344x756-ar.png")
W, H = 1344, 756
RESULTS = []
REGIONS = {"chrome": (0, 0, W, 90), "tabstrip": (0, 0, W, 41),
           "toolbar": (0, 41, W, 90), "full": (0, 0, W, H),
           "sidebar": (0, 90, 43, H), "ntp": (43, 90, W, H)}


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:500]) if detail else ""), flush=True)


def mae_table(ref, im):
    import numpy as np
    a = np.asarray(ref).astype(float)
    b = np.asarray(im).astype(float)
    out = {}
    for name, (x0, y0, x1, y1) in REGIONS.items():
        direct = float(np.abs(a[y0:y1, x0:x1] - b[y0:y1, x0:x1]).mean())
        mirror = float(np.abs(a[y0:y1, x0:x1][:, ::-1]
                               - b[y0:y1, x0:x1]).mean())
        out[name] = (direct, mirror)
    return out


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(SHOTS, exist_ok=True)
    display = xvfb = None
    for n in range(300 + os.getpid() % 200, 560):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "%dx%dx24" % (W, H)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            display, xvfb = ":%d" % n, p
            break
    if not display:
        print("FAIL no Xvfb")
        return 2
    shot = os.path.join(SHOTS, "01-chrome-1344x756-ar.png")
    try:
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
        proc = subprocess.Popen(
            [BIN, "--profile-dir=" + PROFILE, "--no-restore",
             "--width=%d" % W, "--height=%d" % H, "--tabs=3",
             "--state=sidebar", "--hold-seconds=24"],
            cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)
        start, done = time.time(), False
        while proc.poll() is None and time.time() - start < 90:
            if not done and time.time() - start >= 19:
                subprocess.run(
                    ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                     "-video_size", "%dx%d" % (W, H), "-i", display,
                     "-frames:v", "1", shot],
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                done = True
            time.sleep(0.2)
        out = proc.communicate()[0] or ""
        check("run exit 0", proc.returncode == 0, proc.returncode)
        check("TEAM20_CHROME logged", "TEAM20_CHROME" in out, out[-800:])
        check("omnibox 890 at 1344 (reserve 266)",
              "LOCATION_BAR_LAYOUT width=890" in out, out[-800:])

        import numpy as np
        from PIL import Image
        im = Image.open(shot).convert("RGB")
        check("shot 1344x756", im.size == (W, H), im.size)
        ref = Image.open(TARGET).convert("RGB").resize((W, H))
        before = Image.open(BEFORE).convert("RGB")
        mae_b = mae_table(ref, before)
        mae_a = mae_table(ref, im)
        for name in REGIONS:
            print("MAE %-9s direct %.2f -> %.2f | mirror %.2f -> %.2f"
                  % (name, mae_b[name][0], mae_a[name][0],
                     mae_b[name][1], mae_a[name][1]))
        for name in ("chrome", "tabstrip", "toolbar"):
            check("MAE %s mirror improved" % name,
                  mae_a[name][1] < mae_b[name][1],
                  "%.2f vs %.2f" % (mae_a[name][1], mae_b[name][1]))
        # لا مستطيلات ثيم #463a20 داخل تبويب غير نشط:
        # صف y=20 في منطقة التبويبات غير النشطة (يسار
        # النشط) أغلبه لون شريط لا لون تولبار.
        b = np.asarray(im).astype(float)
        strip = np.array([0x26, 0x1f, 0x0c])
        toolbar = np.array([0x46, 0x3a, 0x20])
        row = b[20, 560:1040]
        frac_toolbar = float((np.abs(row - toolbar).max(axis=1) < 8).mean())
        frac_strip = float((np.abs(row - strip).max(axis=1) < 8).mean())
        # TEAM20 mix: حواف/عنوان بلون وسيط #342a16 لا تولبار.
        inter = np.array([0x34, 0x2a, 0x16])
        frac_inter = float((np.abs(row - inter).max(axis=1) < 8).mean())
        check("inactive tabs not toolbar-filled (y=20)",
              frac_toolbar < 0.25 and frac_strip + frac_inter > 0.7,
              "toolbar=%.2f strip=%.2f inter=%.2f"
              % (frac_toolbar, frac_strip, frac_inter))
        # أزرار النافذة بلا صناديق: صف y=10 أقصى اليسار شريط.
        row2 = b[10, 0:140]
        frac2 = float((np.abs(row2 - toolbar).max(axis=1) < 8).mean())
        check("window buttons not toolbar boxes (y=10)",
              frac2 < 0.2, "toolbar=%.2f" % frac2)
        # عناوين التبويبات ظاهرة: بكسلات كريمية في الشريط.
        cream = float((b[8:36, 560:1300].min(axis=2) > 150).mean())
        check("tab titles visible (cream text px)", cream > 0.002,
              "cream=%.4f" % cream)
        comp = Image.new("RGB", (W, H * 2 + 8), (255, 204, 0))
        comp.paste(ref, (0, 0))
        comp.paste(im, (0, H + 8))
        comp.save(os.path.join(SHOTS, "comparison-1344x756.png"))
        Image.blend(ref, im, 0.5).save(
            os.path.join(SHOTS, "overlay-50-1344x756.png"))
        # قص كروم مكبّر x3: معتمدة فوق/عندنا تحت.
        chrome = Image.new("RGB", (W, 96 * 2 + 4), (255, 204, 0))
        chrome.paste(ref.crop((0, 0, W, 96)), (0, 0))
        chrome.paste(im.crop((0, 0, W, 96)), (0, 100))
        chrome.resize((W, (96 * 2 + 4) * 2), Image.NEAREST).save(
            os.path.join(SHOTS, "comparison-chrome-x2.png"))
        print("comparison+overlay+chrome crop in", SHOTS)
    finally:
        xvfb.terminate()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
