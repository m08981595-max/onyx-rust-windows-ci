#!/usr/bin/env python3
"""TEAM18-MIRROR-CHROME إثبات حي محلي في stage7 نفسه.

لقطة بنفس مقاس الصورة المعتمدة (1344×756) بثلاثة
تبويبات NTP عربي، وفحص سجلات TEAM18 وبكسلات الكروم
المقاسة من الصورة: شريط #261f0c، تولبار/نشط
#463a20، حبة غائرة #2d2711، ذهبي الشريحة/الشعار.
محلي Linux/CEF/Xvfb عند Muse فقط؛ لا جهاز عبد الله
ولا تثبيت ولا Windows ولا ادعاء توأم قبل حكمه البصري.
"""
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team18"))
BASE = os.path.expanduser("~/.cache/onyx-team18-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team18-mirror-shots")
W, H = 1344, 756
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def near(px, target, tol=14):
    return all(abs(a - b) <= tol for a, b in zip(px, target))


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(SHOTS, exist_ok=True)
    display = None
    xvfb = None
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
    shot = os.path.join(SHOTS, "01-mirror-1344x756-ar.png")
    try:
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
        proc = subprocess.Popen(
            [BIN, "--profile-dir=" + PROFILE, "--no-restore",
             "--width=%d" % W, "--height=%d" % H, "--tabs=3",
             "--hold-seconds=24"],
            cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)
        start, shot_done = time.time(), False
        while proc.poll() is None and time.time() - start < 90:
            if not shot_done and time.time() - start >= 19:
                subprocess.run(
                    ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                     "-video_size", "%dx%d" % (W, H), "-i", display,
                     "-frames:v", "1", shot],
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                shot_done = True
            time.sleep(0.2)
        out = proc.communicate()[0] or ""
        check("mirror run exit 0", proc.returncode == 0, proc.returncode)
        check("TEAM18_MIRROR logged (strip41/toolbar49/pill36/chip)",
              "TEAM18_MIRROR" in out and "chip=ONYX-RUST" in out,
              out[-1200:])
        check("tab pill radius12 logged",
              "TAB_PILL rounded=1 radius=12" in out, out[-1200:])
        from PIL import Image
        im = Image.open(shot).convert("RGB")
        check("shot is 1344x756", im.size == (W, H), im.size)

        def count_near(x0, y0, x1, y1, target, tol=14):
            return sum(1 for y in range(y0, y1) for x in range(x0, x1)
                       if near(im.getpixel((x, y)), target, tol))

        strip = count_near(0, 0, W, 41, (0x26, 0x1f, 0x0c))
        toolbar = count_near(0, 41, W, 90, (0x46, 0x3a, 0x20))
        pill = count_near(0, 41, W, 90, (0x2d, 0x27, 0x11))
        black = count_near(0, 0, W, 90, (0, 0, 0), 8)
        print("chrome px strip/toolbar/pill/black:",
              strip, toolbar, pill, black)
        check("tab strip brown #261f0c dominant in strip",
              strip > 12000, strip)
        check("toolbar/active brown #463a20 present", toolbar > 8000,
              toolbar)
        check("omnibox pill sunken #2d2711 present", pill > 8000, pill)
        check("no black chrome bar left", black < 3000, black)
        # ذهبي: شريحة الهوية داخل الحبة (يمينًا RTL) وشعار NTP.
        gold_pill = sum(1 for y in range(41, 90) for x in range(W // 2, W)
                        if im.getpixel((x, y))[0] > 200
                        and im.getpixel((x, y))[1] > 150
                        and im.getpixel((x, y))[2] < 70)
        gold_brand = sum(1 for y in range(90, 175) for x in range(W - 260, W)
                         if im.getpixel((x, y))[0] > 200
                         and im.getpixel((x, y))[1] > 150
                         and im.getpixel((x, y))[2] < 70)
        print("gold pill/brand:", gold_pill, gold_brand)
        check("identity chip gold diamond in pill", gold_pill > 20,
              gold_pill)
        check("ONYX RUST brand gold top-right of NTP", gold_brand > 200,
              gold_brand)
    finally:
        xvfb.terminate()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
