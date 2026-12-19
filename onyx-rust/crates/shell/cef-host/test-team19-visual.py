#!/usr/bin/env python3
"""TEAM19 إثبات مرئي محلي: لقطة 1344x756 بثلاثة تبويبات
وسكة ظاهرة، قياس MAE بالمناطق ضد الصورة المعتمدة
(image-6ee13dff) ومقارنة مكدّسة + تراكب 50%.
خط الأساس قبل TEAM19 (لقطة TEAM18): full=35.26
chrome=14.41 sidebar=18.09 ntp=38.74.
محلي Linux/CEF/Xvfb فقط؛ الحكم البصري لعبد الله.
"""
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team19"))
BASE = os.path.expanduser("~/.cache/onyx-team19-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team19-shots")
TARGET = os.path.expanduser(
    "~/workspace/user/media_library/image/image-6ee13dff.png")
W, H = 1344, 756
RESULTS = []
BASELINE = {"full": 35.26, "chrome": 14.41, "sidebar": 18.09,
            "ntp": 38.74}
REGIONS = {"full": (0, 0, W, H), "chrome": (0, 0, W, 90),
           "tabstrip": (0, 0, W, 41), "toolbar": (0, 41, W, 90),
           "sidebar": (0, 90, 43, H), "ntp": (43, 90, W, H)}


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:500]) if detail else ""), flush=True)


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
    shot = os.path.join(SHOTS, "01-visual-1344x756-ar.png")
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
        check("TEAM19_VISUAL logged",
              "TEAM19_VISUAL" in out
              and "sidebar_glass=photo-strip" in out
              and "ntp_photo=generated-mountain" in out, out[-800:])
        check("omnibox wider (reserve 266 -> 890 at 1344, TEAM20)",
              "LOCATION_BAR_LAYOUT width=890" in out, out[-800:])

        import numpy as np
        from PIL import Image
        im = Image.open(shot).convert("RGB")
        check("shot 1344x756", im.size == (W, H), im.size)
        ref = Image.open(TARGET).convert("RGB").resize((W, H))
        a = np.asarray(ref).astype(float)
        b = np.asarray(im).astype(float)
        mae = {}
        for name, (x0, y0, x1, y1) in REGIONS.items():
            mae[name] = float(np.abs(a[y0:y1, x0:x1]
                                     - b[y0:y1, x0:x1]).mean())
        print("MAE", {k: round(v, 2) for k, v in mae.items()},
              "baseline", BASELINE)
        for name in ("full", "sidebar", "ntp"):
            check("MAE %s improved vs TEAM18 baseline" % name,
                  mae[name] < BASELINE[name],
                  "%.2f vs %.2f" % (mae[name], BASELINE[name]))
        # لا شريط إشارات على NTP افتراضيًا: صف 90..122 صورة
        # لا تولبار صلب #463a20 مهيمن.
        strip = b[92:120, 100:1200]
        solid = float((np.abs(strip - [0x46, 0x3a, 0x20]).max(axis=2)
                       < 14).mean())
        check("no bookmarks bar row on NTP (photo there)",
              solid < 0.35, "solid=%.3f" % solid)
        comp = Image.new("RGB", (W, H * 2 + 8), (255, 204, 0))
        comp.paste(ref, (0, 0))
        comp.paste(im, (0, H + 8))
        comp.save(os.path.join(SHOTS, "comparison-1344x756.png"))
        Image.blend(ref, im, 0.5).save(
            os.path.join(SHOTS, "overlay-50-1344x756.png"))
        print("comparison+overlay in", SHOTS)
    finally:
        xvfb.terminate()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
