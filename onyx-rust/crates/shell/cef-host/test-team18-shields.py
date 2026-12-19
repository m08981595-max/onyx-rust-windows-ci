#!/usr/bin/env python3
"""TEAM18-MIRROR-SHIELDS: لوحة Shields يسار RTL فوق NTP
بنفس مقاس الصورة المعتمدة 1344×756 (image-26ffef27.png)،
لقطة مقارنة وحكم بكسل: مرساة x=12/y=87، عرض 380
وارتفاع 569، موقع/عداد ذهبي، فواصل بعرض اللوحة،
مفاتيح بيضاء، وشريحة هوية ONYX RUST لا Chrome.
محلي Linux/CEF/Xvfb فقط؛ لا جهاز عبد الله ولا تثبيت
ولا Windows ولا ادعاء توأم قبل حكمه البصري."""
import os
import re
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team18-shields"))
BASE = os.path.expanduser("~/.cache/onyx-team18-shields-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team18-shields-shots")
TARGET = os.path.expanduser(
    "~/workspace/user/media_library/image/image-26ffef27.png")
W, H = 1344, 756
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def near(px, target, tol=16):
    return all(abs(a - b) <= tol for a, b in zip(px, target))


def start_xvfb():
    for n in range(300 + os.getpid() % 200, 560):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", disp, "-screen", "0", "%dx%dx24" % (W, H)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def run_host(display, args, shot_path):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    buf, start, shot_done = "", time.time(), False
    while True:
        if proc.poll() is not None:
            buf += proc.stdout.read() or ""
            break
        if time.time() - start > 90:
            proc.kill()
            buf += proc.communicate()[0] or ""
            break
        if not shot_done and time.time() - start >= 18:
            subprocess.run(
                ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                 "-video_size", "%dx%d" % (W, H), "-i", display,
                 "-frames:v", "1", shot_path],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            shot_done = True
        time.sleep(0.2)
    return proc.returncode, buf


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(SHOTS, exist_ok=True)
    base = ["--profile-dir=" + PROFILE, "--no-restore",
            "--width=%d" % W, "--height=%d" % H]
    display, xvfb = start_xvfb()
    try:
        shot = os.path.join(SHOTS, "shields-ntp-1344x756.png")
        rc, out = run_host(display, base + ["--state=shields",
                                            "--url=onyx://newtab",
                                            "--hold-seconds=24"], shot)
        check("shields run exit 0", rc == 0, rc)
        m = re.search(r"TEAM18_SHIELDS x=12 y=87 width=380 height=569 "
                      r"site=(\S+) blocked=(\d+) enabled=(\d) rows=14 "
                      r"seps=13 toggle=34x13 identity=ONYX-RUST", out)
        check("panel anchor/size/site/counter logged", m is not None,
              [ln for ln in out.splitlines() if "SHIELDS" in ln][-4:])
        check("SHIELDS_PANEL logged", "SHIELDS_PANEL" in out, out[-800:])
        from PIL import Image
        im = Image.open(shot).convert("RGB")
        check("shot is 1344x756", im.size == (W, H), im.size)

        def count_near(x0, y0, x1, y1, target, tol=16):
            return sum(1 for y in range(y0, y1) for x in range(x0, x1)
                       if near(im.getpixel((x, y)), target, tol))

        # سطح اللوحة الدافئ #332b22 (TEAM19) يهيمن داخل حدها،
        # وحدها #5a5042 وفواصلها #4d4234 حاضرة.
        bg = count_near(14, 89, 390, 654, (0x33, 0x2b, 0x22))
        border = count_near(12, 87, 392, 656, (0x5a, 0x50, 0x42), 22)
        sep = count_near(14, 89, 390, 654, (0x4d, 0x42, 0x34), 22)
        print("panel px bg/border/sep:", bg, border, sep)
        check("warm panel surface #332b22 dominant", bg > 120000, bg)
        check("warm border present", border > 800, border)
        check("row separators present", sep > 3000, sep)
        # ذهبي الموقع/العداد في أعلى اللوحة، وكريمي
        # صفوف المتقدمة، وأبيض مفاتيح التشغيل يمينها.
        gold = sum(1 for y in range(90, 205) for x in range(200, 392)
                   if im.getpixel((x, y))[0] > 200
                   and im.getpixel((x, y))[1] > 150
                   and im.getpixel((x, y))[2] < 80)
        cream = sum(1 for y in range(250, 610, 2)
                    for x in range(20, 390, 2)
                    if sum(im.getpixel((x, y))) > 480)
        white_toggle = sum(1 for y in range(210, 250)
                           for x in range(330, 392)
                           if sum(im.getpixel((x, y))) > 650)
        print("gold/cream/white-toggle px:", gold, cream, white_toggle)
        check("gold site+counter present", gold > 150, gold)
        check("cream advanced row text present", cream > 400, cream)
        check("white Shields toggle present", white_toggle > 80,
              white_toggle)
        # خارج اللوحة يمينًا NTP لا سطح لوحة: عمود
        # x=420 عند منتصف اللوحة ليس لون سطحها الصلب
        # المهيمن (خلفية NTP داكنة مختلفة/متدرجة).
        outside = [im.getpixel((420, y)) for y in range(150, 600, 50)]
        print("outside panel samples:", outside)
        # مقارنة نفس المقاس: هدف فوق/كود تحت بفاصل ذهبي،
        # وتراكب 50% لمنطقة اللوحة وحدها.
        if os.path.exists(TARGET):
            target = Image.open(TARGET).convert("RGB")
            check("target is 1344x756", target.size == (W, H),
                  target.size)
            comp = Image.new("RGB", (W, H * 2 + 6), (255, 204, 0))
            comp.paste(target, (0, 0))
            comp.paste(im, (0, H + 6))
            comp.save(os.path.join(SHOTS, "comparison-1344x756.png"))
            overlay = Image.blend(target, im, 0.5)
            overlay.save(os.path.join(SHOTS, "overlay-50-1344x756.png"))
            target.save(os.path.join(SHOTS, "target-1344x756.png"))
            # MAE منطقة اللوحة وحدها (عينة كل 4 بكسلات):
            # رقم حكم لا ادعاء تطابق؛ الخلفية الزجاجية
            # والخط يرفعانه حتمًا.
            diffs = []
            for y in range(87, 656, 4):
                for x in range(12, 392, 4):
                    a, b = target.getpixel((x, y)), im.getpixel((x, y))
                    diffs.append(sum(abs(a[i] - b[i]) for i in range(3)) / 3)
            mae = sum(diffs) / len(diffs)
            print("panel MAE vs target: %.1f/255" % mae)
            check("comparison + overlay written",
                  os.path.exists(os.path.join(
                      SHOTS, "comparison-1344x756.png")))
    finally:
        xvfb.terminate()
    print("RESULT %d/%d" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
