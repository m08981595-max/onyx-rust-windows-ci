#!/usr/bin/env python3
"""مجسات إغلاق HARD-02/03/06 (محلي Xvfb/CEF فقط).

- HARD-02: عند عرض 1920 سجل OMNIBOX_WIDTH لا يتجاوز 1080
  ولقطة 1920x1000 محفوظة في closure-shots/19-omnibox-1920.png.
- HARD-03: جلستان بمجموعتين (أزرق 0x8ab4f8 وأحمر 0xf28b82)
  وبكسلات اللونين ظاهرة في شريط التبويبات باللقطة.
- HARD-06: خاصة تُقتل SIGKILL فتبقى مجلداتها، وإقلاع لاحق
  ينظفها (PRIVATE_LEFT_OVERS_REMOVED) ولا يمس مجلد مالك حي.
لا جهاز عبد الله، لا مفاتيح، لا ادعاء توأم/أسرع.
"""
import glob
import hashlib
import os
import re
import select
import shutil
import signal
import subprocess
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "closure-shots")
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(ok)
    print(("PASS " if ok else "FAIL ") + name + " " + str(detail), flush=True)


def start_xvfb(w, h):
    for n in range(90, 130):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", disp, "-screen", "0",
                              "%dx%dx24" % (w, h)],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.5)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb display")


PRIVATE_ROOT = "/tmp/onyx-probes-privroot-%d" % os.getpid()


def launch(display, args, profile):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=profile,
               ONYX_PRIVATE_TMP_ROOT=PRIVATE_ROOT)
    return subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)


def wait_log(proc, needle, timeout=60):
    buf = ""
    deadline = time.time() + timeout
    while time.time() < deadline:
        ready, _, _ = select.select([proc.stdout], [], [], 0.5)
        if ready:
            chunk = os.read(proc.stdout.fileno(), 65536).decode(
                "utf-8", "replace")
            if not chunk:
                break
            buf += chunk
            if needle in buf:
                return buf
    return buf


def shot(display, path, w, h):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                    "-video_size", "%dx%d" % (w, h), "-i", display,
                    "-frames:v", "1", path], env=env, check=False)


def count_color(path, rgb, tol=12, ymax=140):
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
         "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    # العرض من حجم اللقطة المعروف في الاستدعاءات أدناه.
    w = 1920 if "1920" in path else 1280
    n = 0
    rows = min(ymax, len(raw) // (w * 3))
    for y in range(rows):
        row = raw[y * w * 3:(y + 1) * w * 3]
        for i in range(0, len(row) - 2, 3):
            if (abs(row[i] - rgb[0]) <= tol and
                    abs(row[i + 1] - rgb[1]) <= tol and
                    abs(row[i + 2] - rgb[2]) <= tol):
                n += 1
    return n


def stop(proc):
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.communicate(timeout=15)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.communicate()
    else:
        proc.communicate()


def main():
    shutil.rmtree(PRIVATE_ROOT, ignore_errors=True)
    os.makedirs(PRIVATE_ROOT)
    os.chmod(PRIVATE_ROOT, 0o700)
    os.makedirs(SHOTS, exist_ok=True)
    profile = "/tmp/onyx-probes-profile-%d" % os.getpid()
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n")

    # HARD-02: عرض 1920.
    disp, xvfb = start_xvfb(1920, 1000)
    try:
        proc = launch(disp, ["--width=1920", "--height=1000", "--lang=ar",
                             "--no-restore", "--profile-dir=" + profile,
                             "--hold-seconds=30", "--tabs=1",
                             "--state=ntp", "--url=onyx://newtab"], profile)
        buf = wait_log(proc, "STATE")
        time.sleep(3)
        path = os.path.join(SHOTS, "19-omnibox-1920.png")
        shot(disp, path, 1920, 1000)
        # قياس بكسل مباشر لسطح العنوان نفسه (REDS-01):
        # أطول مقطع متصل بلون سطح omnibox الحالي
        # kPill ‏#2d2711 (45,39,17) في صفوف شريط
        # الأدوات — اللون القديم (26,26,26) متقادم بعد
        # هوية TEAM18-20 الذهبية (S900BR-03: w=1).
        # مقاس فعليًا على بصمة VIS2 عند 1920: داخل
        # الحبة 462..1539 وحدّها kPillBorder
        # ‏461..1540 = 1080 بالضبط.
        # العتبة كما هي: ‏900 < العرض <= 1082.
        raw = subprocess.run(
            ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
             "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
        # REDSR-03: أطول مقطع متصل حدّ أدنى لا العرض
        # نفسه (1076 مقابل 1080: زوايا مدوّرة/نص يقطع
        # صفوف الحشوة قد يُخفي تجاوزًا). الأقوى: صندوق
        # إحاطة المكوّن المتصل بلون السطح الحاوي لأطول
        # مقطع، بملء فيضي على صفوف الشريط؛ النص/الأيقونات
        # ثقوب داخل المكوّن لا تقطعه، والحواف هي العرض
        # الفعلي. العتبة كما هي حرفيًا.
        def is_surface(x, y):
            i = (y * 1920 + x) * 3
            r, g, b = raw[i], raw[i + 1], raw[i + 2]
            return 55 < r < 80 and 44 < g < 68 and 22 < b < 50
        best = (0, 0, 0)  # (run, y, x0)
        for y in range(66, 162):
            run_start = None
            for x in range(1921):
                if x < 1920 and is_surface(x, y):
                    if run_start is None:
                        run_start = x
                elif run_start is not None:
                    if x - run_start > best[0]:
                        best = (x - run_start, y, run_start)
                    run_start = None
        seed = (best[2] + best[0] // 2, best[1])
        seen = {seed}
        stack = [seed]
        min_x = max_x = seed[0]
        while stack:
            x, y = stack.pop()
            min_x = min(min_x, x)
            max_x = max(max_x, x)
            for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if (0 <= nx < 1920 and 60 <= ny < 170
                        and (nx, ny) not in seen and is_surface(nx, ny)):
                    seen.add((nx, ny))
                    stack.append((nx, ny))
        width = max_x - min_x + 1
        # حد CSS ‏1080 بمقياس كروم المتجاوب الفعلي من
        # سجل المضيف (1920x1000 -> 0.85 فالحد 918 جهازيًا)؛
        # لا حد ثابت 782 من مقياس 1280.
        scales = re.findall(r"CHROME_SCALE scale=(\d+)", buf)
        scale_milli = int(scales[-1]) if scales else int(
            min(0.85, max(0.55, 0.72 * min(1920 / 1280, 1000 / 800)))
            * 1000 + 0.5)
        cap = int(1080 * scale_milli / 1000) + 4
        check("HARD-02 omnibox pixel width within 1080 CSS cap "
              "at responsive chrome scale",
              cap * 0.8 < width <= cap and width >= best[0],
              "surface_bbox x0=%d x1=%d w=%d run=%d scale=%d cap=%d"
              % (min_x, max_x, width, best[0], scale_milli, cap))
        check("HARD-02 1920 shot saved",
              os.path.exists(path) and os.path.getsize(path) > 20000,
              os.path.getsize(path) if os.path.exists(path) else 0)
        stop(proc)
    finally:
        xvfb.terminate()

    # HARD-03: مجموعتان بلونين من جلسة مستعادة.
    profile = "/tmp/onyx-probes-group-%d" % os.getpid()
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n")
    with open(os.path.join(profile, "session.txt"), "w") as f:
        f.write("onyx-session-v1\tclean=1\tactive=0\n")
        f.write("onyx://newtab\tA\t0\t0\t1\tبحث\t0\t1\n")
        f.write("onyx://newtab\tB\t0\t0\t1\tبحث\t0\t1\n")
        f.write("onyx://newtab\tC\t0\t0\t2\tعمل\t0\t2\n")
        f.write("onyx://newtab\tD\t0\t0\t2\tعمل\t0\t2\n")
    disp, xvfb = start_xvfb(1280, 800)
    try:
        proc = launch(disp, ["--width=1280", "--height=800", "--lang=ar",
                             "--profile-dir=" + profile,
                             "--hold-seconds=30"], profile)
        wait_log(proc, "LOAD_END")
        path = os.path.join(SHOTS, "20-group-chips-ar.png")
        for attempt in range(6):
            time.sleep(3)
            shot(disp, path, 1280, 800)
            if os.path.exists(path) and os.path.getsize(path) > 20000:
                break
        blue = count_color(path, (0x8A, 0xB4, 0xF8))
        red = count_color(path, (0xF2, 0x8B, 0x82))
        check("HARD-03 blue group chip pixels", blue > 200, blue)
        check("HARD-03 red group chip pixels", red > 200, red)
        stop(proc)
    finally:
        xvfb.terminate()

    # HARD-06: قتل خاصة ثم تنظيف عند إقلاع لاحق.
    before = set(glob.glob(PRIVATE_ROOT + "/onyx-private-*"))
    disp, xvfb = start_xvfb(1280, 800)
    try:
        proc = launch(disp, ["--width=1280", "--height=800", "--lang=ar",
                             "--private", "--no-restore",
                             "--profile-dir=" + profile,
                             "--hold-seconds=60",
                             "--url=https://example.com"], profile)
        wait_log(proc, "WINDOW_SHOWN")
        time.sleep(4)
        mine = sorted(set(glob.glob(PRIVATE_ROOT + "/onyx-private-*")) - before)
        modes = [oct(os.stat(d).st_mode & 0o777) for d in mine]
        check("HARD-06 private dirs 0700 while alive",
              len(mine) >= 1 and all(m == "0o700" for m in modes),
              list(zip(mine, modes)))
        # مجلد مالك حي وهمي (pid هذه العملية) لا يُمس.
        alive_dir = PRIVATE_ROOT + "/onyx-private-alive%d" % os.getpid()
        os.makedirs(alive_dir, exist_ok=True)
        os.chmod(alive_dir, 0o700)
        with open(os.path.join(alive_dir, "owner.pid"), "w") as f:
            f.write(str(os.getpid()))
        os.kill(proc.pid, signal.SIGKILL)
        proc.communicate()
        time.sleep(2)
        left = [d for d in mine if os.path.isdir(d)]
        check("HARD-06 leftovers remain after SIGKILL (precondition)",
              len(left) >= 1, left)
        proc2 = launch(disp, ["--width=1280", "--height=800", "--lang=ar",
                              "--no-restore", "--profile-dir=" + profile,
                              "--hold-seconds=20",
                              "--url=onyx://newtab"], profile)
        buf = wait_log(proc2, "WINDOW_SHOWN")
        time.sleep(2)
        gone = [d for d in mine if not os.path.exists(d)]
        check("HARD-06 leftovers cleaned on next start",
              len(gone) == len(mine) and
              "PRIVATE_LEFT_OVERS_REMOVED" in buf,
              "gone=%d/%d" % (len(gone), len(mine)))
        check("HARD-06 live-owner dir untouched",
              os.path.isdir(alive_dir), alive_dir)
        stop(proc2)
        shutil.rmtree(alive_dir, ignore_errors=True)
    finally:
        xvfb.terminate()

    print("probes: %d PASS / %d FAIL" %
          (sum(RESULTS), len(RESULTS) - sum(RESULTS)))
    print("binary_sha256=" + hashlib.sha256(
        open(BIN, "rb").read()).hexdigest())
    # FAIL يجب أن يخرج غير صفري (كان EXIT=0 مع 2 FAIL).
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
