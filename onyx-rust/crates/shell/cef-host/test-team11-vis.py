#!/usr/bin/env python3
"""TEAM11 إثبات بصري حي: هوية محسنة (بندا 32/33) قريبة
من Brave بقيم مصدره، بلا ادعاء تطابق مباشر.

يلتقط نفس حالات/حجم capture-visual (1280x800، عربي) في
team11-shots/after، ثم سحب تبويب بماوس XTest حقيقي،
وفحوص بكسل: شريط تبويبات داكن لا أبيض، لمسة ذهبية
حاضرة، قائمة داكنة. خادم محلي فقط، لا جهاز عبد الله.
"""
import os
import select
import shutil
import subprocess
import sys
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_STAGE7_BIN", os.path.join(RUN, "onyx-stage7-team11"))
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "team11-shots", "after")
BASE = "/tmp/onyx-team11-%d" % os.getpid()
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), detail))
    print(("PASS " if ok else "FAIL ") + name + (" " + detail if detail else ""),
          flush=True)


def pixels(path):
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
         "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    w, h = 1280, 800
    return raw, w, h


def region_stats(path, x0, y0, x1, y1):
    raw, w, _h = pixels(path)
    total = white = gold = dark = 0
    for y in range(y0, y1):
        row = y * w * 3
        for x in range(x0, x1):
            i = row + x * 3
            if i + 2 >= len(raw):
                continue
            r, g, b = raw[i], raw[i + 1], raw[i + 2]
            total += 1
            if r > 235 and g > 235 and b > 235:
                white += 1
            if r > 200 and 150 < g < 230 and b < 90:
                gold += 1
            if r < 60 and g < 60 and b < 60:
                dark += 1
    return {"white": white / max(total, 1), "gold": gold,
            "dark": dark / max(total, 1)}


class Launch:
    def __init__(self, display, profile, args):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=profile)
        full = [BIN, "--width=1280", "--height=800", "--lang=ar",
                "--no-restore", "--profile-dir=" + profile,
                "--hold-seconds=60"] + args
        self.proc = subprocess.Popen(full, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""
        self.display = display
        self.env = env

    def wait_for(self, needles, timeout=45):
        if isinstance(needles, str):
            needles = [needles]
        deadline = time.time() + timeout
        while time.time() < deadline:
            if all(n in self.buf for n in needles):
                return True
            ready, _, _ = select.select([self.proc.stdout], [], [], 0.5)
            if ready:
                chunk = os.read(self.proc.stdout.fileno(), 65536).decode(
                    "utf-8", "replace")
                if not chunk:
                    break
                self.buf += chunk
        return all(n in self.buf for n in needles)

    def shot(self, name, settle=5.0):
        time.sleep(settle)
        path = os.path.join(SHOTS, name)
        for _ in range(4):
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error",
                            "-f", "x11grab", "-video_size", "1280x800",
                            "-i", self.display, "-frames:v", "1", path],
                           env=self.env, check=False)
            if os.path.exists(path) and os.path.getsize(path) > 20000:
                break
            time.sleep(3)
        size = os.path.getsize(path) if os.path.exists(path) else 0
        check("shot " + name, size > 20000, "bytes=%d" % size)
        return path

    def stop(self):
        self.proc.terminate()
        try:
            out, _ = self.proc.communicate(timeout=15)
            self.buf += out or ""
        except subprocess.TimeoutExpired:
            self.proc.kill()
            out, _ = self.proc.communicate()
            self.buf += out or ""


class Mouse:
    """ماوس XTest حقيقي عبر ctypes (libXtst) بلا python-xlib."""

    def __init__(self, display):
        import ctypes
        self.ctypes = ctypes
        self.x11 = ctypes.CDLL("libX11.so.6")
        self.xtst = ctypes.CDLL("libXtst.so.6")
        self.x11.XOpenDisplay.restype = ctypes.c_void_p
        self.dpy = self.x11.XOpenDisplay(display.encode())
        if not self.dpy:
            raise RuntimeError("XOpenDisplay failed " + display)

    def move(self, x, y):
        self.xtst.XTestFakeMotionEvent(self.ctypes.c_void_p(self.dpy),
                                       -1, x, y, 0)
        self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)

    def button(self, down):
        self.xtst.XTestFakeButtonEvent(self.ctypes.c_void_p(self.dpy),
                                       1, 1 if down else 0, 0)
        self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)

    def drag(self, x0, y0, x1, y1, steps=14):
        self.move(x0, y0)
        time.sleep(0.4)
        self.button(True)
        time.sleep(0.4)
        for i in range(1, steps + 1):
            self.move(int(x0 + (x1 - x0) * i / steps),
                      int(y0 + (y1 - y0) * i / steps))
            time.sleep(0.12)
        time.sleep(0.4)
        self.button(False)
        time.sleep(0.6)


def fixture(profile):
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\nbookmarks_bar=true\n")
    with open(os.path.join(profile, "bookmarks.txt"), "w") as f:
        f.write("GitHub\thttps://github.com\t\t1\n")
        f.write("Wikipedia\thttps://wikipedia.org\t\t1\n")
        f.write("YouTube\thttps://youtube.com\t\t1\n")
        f.write("X\thttps://x.com\t\t1\n")
    now = int(time.time())
    with open(os.path.join(profile, "history.txt"), "w") as f:
        f.write("%d\thttps://github.com/brave\tGitHub Brave\n" % now)


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE)
    display = ":%d" % (190 + os.getpid() % 20)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    mouse = Mouse(display)
    profile = BASE + "/p1"
    fixture(profile)
    try:
        # تبويبات + سحب ماوس حقيقي (RTL: يمينًا إلى يسارًا)
        app = Launch(display, profile,
                     ["--tabs=4", "--state=tabs", "--url=onyx://newtab"])
        ok = app.wait_for(["WINDOW_SHOWN", "LOAD_END"])
        check("tabs window shown", ok)
        path = app.shot("02-tabs-ar.png")
        st = region_stats(path, 0, 0, 1280, 40)
        check("tab strip dark not white", st["white"] < 0.25,
              "white=%.3f dark=%.3f gold=%d" % (st["white"], st["dark"],
                                                st["gold"]))
        check("gold accent in chrome", st["gold"] > 20,
              "gold=%d" % st["gold"])
        st2 = region_stats(path, 0, 40, 1280, 112)
        check("toolbar+bookmarks dark", st2["white"] < 0.25,
              "white=%.3f" % st2["white"])
        # TEAM11/TEAM19: عنوان أوسع (حجز 300، حبة 802 عند 1280)
        check("omnibox wider layout log",
              "LOCATION_BAR_LAYOUT width=802" in app.buf,
              app.buf[-300:] if "LOCATION_BAR_LAYOUT" not in app.buf else "")
        # TEAM11: شريط إشارات يبدأ يمينًا في RTL: بلاطات
        # بيضاء يمينًا وفراغ يسارًا في صف الإشارات.
        bm_r = region_stats(path, 900, 82, 1280, 112)
        bm_l = region_stats(path, 0, 82, 300, 112)
        check("bookmarks anchored RTL start",
              bm_r["white"] > 0.002 and bm_l["white"] < 0.002,
              "right_white=%.4f left_white=%.4f" % (bm_r["white"], bm_l["white"]))
        mouse.drag(1120, 20, 620, 20)
        ok = app.wait_for(["TAB_DRAG_PRESS", "TAB_DRAG_START",
                           "TAB_DRAG_DROP", "TAB_MOVED"], timeout=20)
        check("mouse tab drag reorder", ok, "" if ok else app.buf[-600:])
        app.shot("12-tabs-after-drag-ar.png")
        app.stop()

        for name, state, tabs in [
                ("01-ntp-ar.png", "ntp", 1),
                ("05-menu-ar.png", "menu", 1),
                ("06-omnibox-ar.png", "omnibox", 1),
                ("08-vertical-ar.png", "vertical", 4),
                ("09-sidebar-ar.png", "sidebar", 1),
                ("10-suggestions-ar.png", "suggestions", 1),
                ("11-tabmenu-ar.png", "tabmenu", 4),
                ("13-group-editor-ar.png", "groupeditor", 3)]:
            app = Launch(display, profile,
                         ["--tabs=%d" % tabs, "--state=" + state,
                          "--url=onyx://newtab"])
            app.wait_for(["WINDOW_SHOWN", "STATE"])
            path = app.shot(name)
            if state == "menu":
                st = region_stats(path, 30, 90, 360, 760)
                # قائمة CEF الأصلية بيضاء في Alloy/Linux رغم
                # الثيم؛ المعيار نص داكن مقروء عليها لا أبيض.
                check("app menu readable", st["dark"] > 0.005,
                      "white=%.3f dark=%.3f" % (st["white"], st["dark"]))
                check("menu fit log", app.wait_for("MENU_FIT", timeout=10))
            if state == "suggestions":
                check("suggestions log", app.wait_for("OMNIBOX_SUGGESTIONS", timeout=10))
            if state == "vertical":
                st = region_stats(path, 1060, 0, 1280, 300)
                check("vertical tabs dark", st["white"] < 0.25,
                      "white=%.3f" % st["white"])
            if state == "ntp":
                st = region_stats(path, 0, 0, 1280, 800)
                check("ntp gold identity", st["gold"] > 50,
                      "gold=%d" % st["gold"])
                # TEAM11: لا خلفية فاتحة دوّارة؛ NTP داكن دائمًا
                check("ntp always dark", st["white"] < 0.05 and st["dark"] > 0.7,
                      "white=%.3f dark=%.3f" % (st["white"], st["dark"]))
            if state == "suggestions":
                st = region_stats(path, 0, 80, 1280, 300)
                check("suggestions gold bar", st["gold"] > 100,
                      "gold=%d" % st["gold"])
                st = region_stats(path, 0, 112, 1280, 800)
                check("suggestions ntp dark behind", st["white"] < 0.05,
                      "white=%.3f" % st["white"])
            if state == "groupeditor":
                st = region_stats(path, 440, 100, 840, 520)
                check("group editor gold save", st["gold"] > 500,
                      "gold=%d" % st["gold"])
            if state == "vertical":
                st = region_stats(path, 1060, 0, 1280, 320)
                check("vertical gold plus/active", st["gold"] > 100,
                      "gold=%d" % st["gold"])
            app.stop()
    finally:
        xvfb.terminate()
    failed = [r for r in RESULTS if not r[1]]
    print("TEAM11_RUNTIME %d/%d passed" % (len(RESULTS) - len(failed),
                                           len(RESULTS)))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
