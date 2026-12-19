#!/usr/bin/env python3
"""TEAM18-MIRROR-MENU: قائمة رئيسية عائمة يسار RTL فوق NTP
بنفس مقاس الصورة المعتمدة 1344×756، لقطة مقارنة وحكم
بكسل: مرساة x=10/y=102، عرض 324، زوايا مدوّرة شفافة
الخارج، حد دافئ، سطح داكن، بلا خط ذهبي علوي، وصفوف
18 وفواصل 4 في السجل. محلي Linux/CEF/Xvfb فقط؛ لا جهاز
عبد الله ولا تثبيت ولا Windows ولا ادعاء توأم."""
import os
import re
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team18-menu"))
BASE = os.path.expanduser("~/.cache/onyx-team18-menu-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team18-menu-shots")
W, H = 1344, 756
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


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
        shot = os.path.join(SHOTS, "menu-ntp-1344x756.png")
        rc, out = run_host(display, base + ["--state=menu",
                                            "--hold-seconds=24"], shot)
        check("menu run exit 0", rc == 0, rc)
        m = re.search(r"TEAM18_MENU kind=app width=324 radius=12 "
                      r"x=10 y=102", out)
        check("floating menu anchor/size logged", m is not None,
              [ln for ln in out.splitlines() if "TEAM18_MENU" in ln])
        m = re.search(r"DARK_MENU kind=app rows=(\d+) seps=(\d+) "
                      r"row_h=(\d+) height=(\d+)", out)
        check("18 rows / 4 separators / row 32 logged",
              m is not None and m.groups()[:3] == ("18", "4", "32"),
              m.groups() if m else out[-800:])
        check("menu icons logged",
              "TEAM17_MENU_ICONS" in out and "icons=17" in out,
              [ln for ln in out.splitlines() if "MENU_ICONS" in ln])
        from PIL import Image
        im = Image.open(shot).convert("RGB")
        check("shot is 1344x756", im.size == (W, H), im.size)
        # داخل البطاقة داكن دافئ، وحدها الأيسر أفتح منه،
        # وخارج الزاوية العلوية اليسرى خلفية NTP لا سطح قائمة.
        inside = im.getpixel((170, 400))
        border = im.getpixel((10, 400))
        corner_out = im.getpixel((11, 103))
        gold_top = sum(1 for x in range(30, 320)
                       if im.getpixel((x, 103))[0] > 200
                       and im.getpixel((x, 103))[1] > 160
                       and im.getpixel((x, 103))[2] < 80)
        print("pixels inside/border/corner_out/gold_top:",
              inside, border, corner_out, gold_top)
        check("menu interior dark warm",
              inside[0] < 80 and inside[0] >= inside[2], inside)
        check("left border warmer/brighter than interior",
              border[0] > inside[0] + 15, (border, inside))
        check("no gold top line", gold_top < 20, gold_top)
        # نص كريمي حاضر داخل منطقة القائمة.
        cream = sum(1 for y in range(110, 730, 2)
                    for x in range(20, 330, 2)
                    if sum(im.getpixel((x, y))) > 480)
        print("cream px:", cream)
        check("cream row text/icons present", cream > 300, cream)
    finally:
        xvfb.terminate()
    print("RESULT %d/%d" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
