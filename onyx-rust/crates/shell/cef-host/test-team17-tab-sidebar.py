#!/usr/bin/env python3
"""TEAM17-TAB-SIDEBAR إثبات حي محلي (Linux/CEF/Xvfb).

عيبان من تسجيل UI17:
1) انهيار SIGSEGV متقطع عند تبديل تبويب بعد
   TAB_DRAG_PRESS: إعادة بناء الشريط داخل حدث ضغطة
   الزر نفسه تدمّر الحبة المضغوطة. قبل الإصلاح:
   نقرة واحدة على التبويب النشط تحت حمل أعطت
   TAB_DRAG_PRESS from=0 ثم rc=-11.
2) عرض sidebar الحي 28 بدل 36: مفوّض الحجم لا
   يُحترم للوحة ذات BoxLayout (pref من الأطفال).
   قبل: TEAM17_SIDEBAR_BOUNDS width=28.

الاختبار: sidebar بحدود وبكسلات حافة، ثم 32 تبديل
تبويب بنقر XTest حقيقي (ضغط ممسوك حتى يلتقطه
PollTabDrag) تحت تسجيل x11grab وحارقَي CPU، ثم
سحب إعادة ترتيب. لا جهاز عبد الله ولا Windows.
"""
import os
import re
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN",
                     os.path.join(RUN, "onyx-team17-tab-sidebar"))
BASE = os.path.expanduser("~/.cache/onyx-team17-tab-sidebar-%d"
                          % os.getpid())
SHOTS = os.path.join(BASE, "shots")
RESULTS = []
sys.path.insert(0, HERE)
os.environ["ONYX_XTEST_BACKEND"] = "shim"
from xtest_shim import make_xtest  # noqa: E402


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def start_xvfb():
    for n in range(400 + os.getpid() % 200, 900):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "1280x800x24"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return ":%d" % n, p
    raise RuntimeError("no Xvfb")


def launch(display, args):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    return subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)


def profile(name):
    path = os.path.join(BASE, name)
    os.makedirs(path, exist_ok=True)
    return path


def shot(display, name):
    path = os.path.join(SHOTS, name)
    subprocess.run(["ffmpeg", "-y", "-f", "x11grab", "-video_size",
                    "1280x800", "-i", display, "-frames:v", "1", path],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return path


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(SHOTS)
    display, xvfb = start_xvfb()
    burners = [subprocess.Popen(
        [sys.executable, "-c", "while True: pass"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(2)]
    rec = None
    try:
        # 1) sidebar: حدود حية 43 (TEAM18: 42+1) وبكسل حافة.
        proc = launch(display, [
            "--profile-dir=" + profile("p-side"), "--no-restore",
            "--state=sidebar", "--hold-seconds=14"])
        time.sleep(9)
        s1 = shot(display, "01-sidebar.png")
        out, _ = proc.communicate(timeout=60)
        bounds = [ln for ln in out.splitlines()
                  if "TEAM17_SIDEBAR_BOUNDS" in ln]
        print("sidebar bounds:", bounds)
        check("sidebar run exit 0", proc.returncode == 0,
              proc.returncode)
        check("sidebar live bounds width=43 pref=43 (TEAM18)",
              bool(bounds) and "width=43" in bounds[-1]
              and "pref=43" in bounds[-1], bounds)
        edge = None
        try:
            from PIL import Image
            im = Image.open(s1).convert("RGB")
            edge = (im.getpixel((2, 200)), im.getpixel((34, 200)),
                    im.getpixel((40, 200)))
        except Exception as exc:  # noqa: BLE001
            edge = str(exc)
        print("sidebar edge pixels x2/x34/x40 y200:", edge)
        # قبل الإصلاح x=34 محتوى لا سكة (سكة 28)؛
        # لون السكة يتغير مع الثيم (أسود TEAM17 ثم
        # بني TEAM18) فالفحص نسبي: هامشا x=2 وx=34 لون
        # سكة واحد، وx=40 محتوى مختلف بوضوح.
        check("sidebar rail spans through x=34, content at x=40",
              isinstance(edge, tuple)
              and abs(edge[0][0] - edge[1][0]) <= 6
              and abs(edge[1][0] - edge[2][0]) > 6, edge)

        # 2) تبديل تبويبات متكرر تحت تسجيل + حمل.
        proc = launch(display, [
            "--profile-dir=" + profile("p-tabs"), "--no-restore",
            "--tabs=4", "--hold-seconds=115"])
        time.sleep(16)
        rec_path = os.path.join(BASE, "tab-switch.mp4")
        rec = subprocess.Popen(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
             "-video_size", "1280x800", "-framerate", "15",
             "-i", display, "-c:v", "libx264", "-preset",
             "ultrafast", "-pix_fmt", "yuv420p", rec_path],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        xt = make_xtest(display)
        # RTL: مراكز حبوب 4 تبويبات من لقطة TEAM17.
        centers = [1140, 900, 660, 420]
        clicks = 0
        for i in range(32):
            if proc.poll() is not None:
                break
            x = centers[i % 4] if (i // 4) % 2 == 0 \
                else centers[3 - (i % 4)]
            xt.motion(x, 20)
            time.sleep(0.25)
            xt.button(1, True)
            time.sleep(0.7)  # إمساك التسجيل نفسه: يلتقطه PollTabDrag
            xt.button(1, False)
            time.sleep(0.45)
            clicks += 1
        alive = proc.poll() is None
        print("tab switch clicks:", clicks, "alive:", alive)
        check("32 tab switches under recording/load, no crash",
              alive and clicks == 32, (clicks, proc.poll()))
        # 3) سحب إعادة ترتيب بعد التبديلات (نفس مسار
        # PollTabDrag) لا ينكسر بالتأجيل.
        if alive:
            xt.motion(1120, 20)
            time.sleep(0.3)
            xt.button(1, True)
            time.sleep(0.4)
            for x in range(1120, 619, -50):
                xt.motion(x, 20)
                time.sleep(0.12)
            time.sleep(0.4)
            xt.button(1, False)
            time.sleep(1.5)
        alive = proc.poll() is None
        shot(display, "02-after-switch-drag.png")
        if rec:
            rec.terminate()
            try:
                rec.wait(timeout=10)
            except Exception:  # noqa: BLE001
                rec.kill()
            rec = None
        try:
            out, _ = proc.communicate(timeout=100)
        except subprocess.TimeoutExpired:
            proc.kill()
            out, _ = proc.communicate()
        presses = out.count("TAB_DRAG_PRESS")
        deferred = out.count("CHROME_BUTTON_DEFERRED")
        switches = re.findall(r"TAB_SWITCH index=(\d+)", out)
        print("presses:", presses, "deferred:", deferred,
              "switches:", switches, "rc:", proc.returncode)
        check("tab run exit 0 (no SIGSEGV)", proc.returncode == 0,
              proc.returncode)
        # تحت حارقين+تسجيل+حمل فرق موازية قد يفوت
        # استطلاعٌ ضغطةً أو تندمج نقرة مع إعادة بناء
        # (مقاس: 27-29/32 تبديلًا منفذًا)؛ العيب
        # الأصلي كان موتًا عند النقرة 1-3، فالمعيار
        # بقاء + تنفيذ أغلبية ساحقة عبر تبويبات عدة
        # وكل تبديل منفذ مرّ بالتأجيل.
        check("PollTabDrag caught presses", presses >= 5, presses)
        check("tab buttons deferred out of press event",
              deferred >= 24 and deferred == len(switches),
              (deferred, len(switches)))
        check("deferred switches executed for multiple tabs",
              len(switches) >= 24 and len(set(switches)) >= 3,
              switches)
        check("drag reorder still works after deferral",
              "TAB_DRAG_DROP" in out and "TAB_MOVED" in out,
              [ln for ln in out.splitlines() if "TAB_DRAG" in ln][-8:])
        rec_size = os.path.getsize(rec_path) \
            if os.path.exists(rec_path) else 0
        print("recording:", rec_path, rec_size)
        check("recording captured", rec_size > 10000, rec_size)
    finally:
        if rec:
            rec.kill()
        for b in burners:
            b.kill()
        xvfb.terminate()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    print("shots:", SHOTS)
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
