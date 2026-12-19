#!/usr/bin/env python3
"""TEAM17-UI-CHROME إثبات حي محلي في stage7 نفسه.

المشاهد نفسها قبل/بعد: NTP عربي 1280 بأربعة تبويبات
(pill/تولبار/التلات زراير الجانبية)، قائمة تطبيق،
sidebar، وضيّق 800 RTL بلا قصّ. مرحلة before تلتقط
فقط؛ مرحلة after تؤكد سجلات TEAM17 وبكسلات ذهبية في
الكروم والقائمة والسايدبار وغياب القصّ عند 800.
محلي Linux/CEF/Xvfb عند Muse فقط؛ لا جهاز عبد الله
ولا تثبيت ولا Windows ولا ادعاء جاهزية/توأم Brave.
"""
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
PHASE = sys.argv[1] if len(sys.argv) > 1 else "after"
BIN = os.environ.get(
    "ONYX_BIN", os.path.join(RUN, "onyx-team17-" + PHASE))
BASE = os.path.expanduser("~/.cache/onyx-team17-%s-%d" % (PHASE, os.getpid()))
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team17-chrome-shots", PHASE)
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def start_xvfb(width=1280, height=800):
    for n in range(300 + os.getpid() % 200, 560):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", disp, "-screen", "0", "%dx%dx24" % (width, height)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def run_host(display, args, hold=12, shot_at=None, shot_path=None,
             width=1280, height=800):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    buf, start, shot_done = "", time.time(), False
    while True:
        if proc.poll() is not None:
            buf += proc.stdout.read() or ""
            break
        if time.time() - start > hold + 60:
            proc.kill()
            buf += proc.communicate()[0] or ""
            break
        if shot_at and not shot_done and time.time() - start >= shot_at:
            subprocess.run(
                ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                 "-video_size", "%dx%d" % (width, height), "-i", display,
                 "-frames:v", "1", shot_path],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            shot_done = True
        time.sleep(0.2)
    return proc.returncode, buf


def region_stats(path, x0, y0, x1, y1):
    """(dark, gold, white) داخل منطقة من اللقطة."""
    try:
        from PIL import Image
    except ImportError:
        return None
    if not os.path.exists(path):
        return None
    im = Image.open(path).convert("RGB")
    dark = gold = white = 0
    for y in range(y0, min(y1, im.height)):
        for x in range(x0, min(x1, im.width)):
            r, g, b = im.getpixel((x, y))
            if r <= 34 and g <= 34 and b <= 34:
                dark += 1
            if r > 200 and g > 150 and b < 70:
                gold += 1
            if r > 240 and g > 240 and b > 240:
                white += 1
    return dark, gold, white


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(SHOTS, exist_ok=True)
    base = ["--profile-dir=" + PROFILE, "--no-restore"]
    after = PHASE == "after"
    display, xvfb = start_xvfb()
    try:
        # 1) كروم كامل: 4 تبويبات pill + تولبار + عنقود جانبي
        shot = os.path.join(SHOTS, "01-chrome-ar.png")
        rc, out = run_host(display, base + ["--tabs=4",
                                            "--hold-seconds=24"],
                           hold=24, shot_at=19, shot_path=shot)
        check("chrome run exit 0", rc == 0, rc)
        chrome = region_stats(shot, 0, 0, 1280, 112)
        print("chrome stats (dark,gold,white):", chrome)
        if after:
            check("omnibox pill logged (lock/shield/star inside)",
                  "TEAM17_OMNIBOX" in out and "inside=lock,shield,star" in out,
                  out[-1200:])
            check("three side buttons logged (extensions/sidebar/profile)",
                  "TEAM17_SIDE_CLUSTER" in out
                  and "extensions,sidebar,profile" in out, out[-1200:])
            check("chrome gold accents present (pill border/cluster)",
                  chrome is not None and chrome[1] > 250, chrome)
            check("chrome surface dark, no white bar",
                  chrome is not None and chrome[2] < chrome[0] // 20, chrome)

        # 2) قائمة تطبيق داكنة بأيقونات بداية الصف
        shot = os.path.join(SHOTS, "02-menu-ar.png")
        rc, out = run_host(display, base + ["--state=menu",
                                            "--hold-seconds=24"],
                           hold=24, shot_at=18, shot_path=shot)
        check("menu run exit 0", rc == 0, rc)
        menu = region_stats(shot, 0, 70, 340, 790)
        print("menu stats:", menu)
        if after:
            check("app menu dark logged", "DARK_MENU" in out
                  and "kind=app" in out, out[-1200:])
            check("menu row icons logged", "TEAM17_MENU_ICONS" in out,
                  out[-1200:])
            check("menu dark surface", menu is not None
                  and menu[0] > 30000, menu)

        # 3) sidebar بترتيب صورة TEAM18 المعتمدة
        shot = os.path.join(SHOTS, "03-sidebar-ar.png")
        rc, out = run_host(display, base + ["--state=sidebar",
                                            "--hold-seconds=24"],
                           hold=24, shot_at=18, shot_path=shot)
        check("sidebar run exit 0", rc == 0, rc)
        # السايدبار يسارًا تحت التولبار عرض 43 (42+1).
        rail = region_stats(shot, 0, 112, 44, 800)
        print("sidebar rail stats:", rail)
        if after:
            check("sidebar order logged (TEAM18 top/bottom)",
                  "TEAM18_SIDEBAR" in out
                  and "bookmarks,extensions,pages,sep,add" in out
                  and "history,downloads,reader,settings" in out,
                  out[-1200:])
            check("sidebar rail dark with icons",
                  rail is not None and rail[0] > 8000, rail)
            # TEAM17-TAB-SIDEBAR: قياس الحدود نفسها لا
            # substring عام؛ "width=36" الثابت في سطر
            # TEAM17_SIDEBAR كان ينجّح الفحص والحدود
            # الحية 28 فعلًا.
            bounds = [ln for ln in out.splitlines()
                      if "TEAM17_SIDEBAR_BOUNDS" in ln]
            check("sidebar rail allocated full 43px (no icon clip)",
                  bool(bounds) and "width=43" in bounds[-1]
                  and "pref=43" in bounds[-1], bounds)

        # 4) ضيّق 800 RTL: عنقود مختصر بلا قصّ للعنوان/القائمة
        xvfb.terminate()
        display, xvfb = start_xvfb(800, 800)
        shot = os.path.join(SHOTS, "04-narrow-ar.png")
        rc, out = run_host(display, base + ["--width=800", "--height=800",
                                            "--tabs=4",
                                            "--hold-seconds=24"],
                           hold=24, shot_at=19, shot_path=shot,
                           width=800, height=800)
        check("narrow run exit 0", rc == 0, rc)
        narrow = region_stats(shot, 0, 0, 800, 112)
        print("narrow chrome stats:", narrow)
        if after:
            check("responsive cluster logged at 800",
                  "TEAM17_TOOLBAR" in out and "width=800" in out
                  and "compact=1" in out, out[-1200:])
            check("narrow chrome gold pill still visible",
                  narrow is not None and narrow[1] > 120, narrow)
    finally:
        xvfb.terminate()
    print("RESULT %d/%d PASS (%s)" % (sum(RESULTS), len(RESULTS), PHASE))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
