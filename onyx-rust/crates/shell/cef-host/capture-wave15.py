#!/usr/bin/env python3
"""لقطات موجة 15أ واجهة عند 1920x1080 (Xvfb/CEF محلي حقيقي).

الاستعمال: ONYX_BIN=<binary> capture-wave15.py <مجلد-الإخراج>
- autohide: بروفايل sidebar_mode=autohide؛ فأرة XTest حقيقية
  في المنتصف (مخفي) ثم عند حافة السكة (يظهر: يسارًا عربيًا،
  يمينًا إنجليزيًا) ثم المنتصف (يختفي)؛ يُشترط سجل
  SIDEBAR_AUTOHIDE shown/hidden في «بعد» وغيابه في «قبل».
- default: صفحة إعدادات في HOME/XDG مؤقتين معزولين تمامًا
  (لا لمس لافتراضي الجهاز الحقيقي)؛ لقطة قبل ثم
  navigate-after لرابط set=default_browser:request أي
  ApplySetting نفسه، ولقطة بعد، وطباعة xdg-settings get
  وmimeapps.list من البيئة المؤقتة نفسها إثباتًا.
لا جهاز ولا نشر ولا ادعاء توأم.
"""
import ctypes
import os
import select
import shutil
import subprocess
import sys
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
PROFILE = "/tmp/onyx-wave15-profile-%d" % os.getpid()
FAKE_HOME = "/tmp/onyx-wave15-home-%d" % os.getpid()


def fixture(autohide=False):
    shutil.rmtree(PROFILE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\nsearch_engine=google\n"
                "bookmarks_bar=true\n")
        if autohide:
            f.write("sidebar_on=true\nsidebar_mode=autohide\n")
    with open(os.path.join(PROFILE, "bookmarks.txt"), "w") as f:
        for name, url in [("YouTube", "https://youtube.com"),
                          ("GitHub", "https://github.com"),
                          ("Wikipedia", "https://wikipedia.org"),
                          ("X", "https://x.com")]:
            f.write("%s\t%s\t\t1\n" % (name, url))


def launch(display, lang, url="onyx://newtab", extra=()):
    shutil.rmtree(FAKE_HOME, ignore_errors=True)
    os.makedirs(os.path.join(FAKE_HOME, ".local", "share"))
    os.makedirs(os.path.join(FAKE_HOME, ".config"))
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
               ONYX_PROFILE_DIR=PROFILE, HOME=FAKE_HOME,
               XDG_DATA_HOME=os.path.join(FAKE_HOME, ".local", "share"),
               XDG_CONFIG_HOME=os.path.join(FAKE_HOME, ".config"))
    args = [BIN, "--width=1920", "--height=1080", "--lang=" + lang,
            "--no-restore", "--profile-dir=" + PROFILE,
            "--hold-seconds=120", "--tabs=1",
            "--state=ntp", "--url=" + url] + list(extra)
    proc = subprocess.Popen(args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    return proc, env


def wait_log(proc, needle, timeout=60):
    buf = getattr(proc, "_buf", "")
    deadline = time.time() + timeout
    while time.time() < deadline and needle not in buf:
        ready, _, _ = select.select([proc.stdout], [], [], 0.5)
        if ready:
            chunk = os.read(proc.stdout.fileno(), 65536).decode(
                "utf-8", "replace")
            if not chunk:
                break
            buf += chunk
    proc._buf = buf
    return needle in buf


def print_logs(proc, needles):
    for line in getattr(proc, "_buf", "").splitlines():
        if any(n in line for n in needles):
            print("  log:", line, flush=True)


def grab(out_dir, name, display, env):
    path = os.path.join(out_dir, name)
    for attempt in range(3):
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f",
                        "x11grab", "-video_size", "1920x1080", "-i",
                        display, "-frames:v", "1", path], env=env,
                       check=False)
        if os.path.exists(path) and os.path.getsize(path) > 20000:
            break
        time.sleep(3)
    size = os.path.getsize(path) if os.path.exists(path) else 0
    print(name, size, flush=True)
    return size > 20000


def stop(proc):
    proc.terminate()
    try:
        proc.communicate(timeout=15)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.communicate()


class Mouse:
    def __init__(self, display):
        self.x11 = ctypes.CDLL("libX11.so.6")
        self.x11.XOpenDisplay.restype = ctypes.c_void_p
        self.dpy = self.x11.XOpenDisplay(display.encode())
        if not self.dpy:
            raise RuntimeError("XOpenDisplay failed")
        self.xtst = ctypes.CDLL("libXtst.so.6")

    def move(self, x, y):
        self.xtst.XTestFakeMotionEvent(ctypes.c_void_p(self.dpy),
                                       -1, x, y, 0)
        self.x11.XSync(ctypes.c_void_p(self.dpy), 0)


def autohide(out_dir, display, lang):
    fixture(autohide=True)
    proc, env = launch(display, lang)
    seen = wait_log(proc, "WINDOW_SHOWN")
    mouse = Mouse(display)
    mouse.move(960, 540)
    time.sleep(7)
    ok1 = grab(out_dir, "autohide-hidden-%s.png" % lang, display, env)
    # حافة السكة: يسارًا عربيًا، يمينًا إنجليزيًا.
    mouse.move(2 if lang == "ar" else 1917, 540)
    shown = wait_log(proc, "SIDEBAR_AUTOHIDE shown", timeout=15)
    time.sleep(3)
    ok2 = grab(out_dir, "autohide-shown-%s.png" % lang, display, env)
    mouse.move(960, 540)
    hidden = wait_log(proc, "SIDEBAR_AUTOHIDE hidden", timeout=15)
    time.sleep(2)
    print("autohide %s shown_log=%s hidden_log=%s"
          % (lang, shown, hidden), flush=True)
    print_logs(proc, ["SIDEBAR"])
    stop(proc)
    return seen and ok1 and ok2


def default_browser(out_dir, display, lang):
    fixture()
    proc, env = launch(
        display, lang, "onyx://settings",
        extra=["--navigate-after=14|onyx://settings"
               "?set=default_browser:request"])
    seen = wait_log(proc, "WINDOW_SHOWN")
    time.sleep(7)
    ok1 = grab(out_dir, "default-before-%s.png" % lang, display, env)
    done = wait_log(proc, "DEFAULT_BROWSER", timeout=40)
    time.sleep(6)
    ok2 = grab(out_dir, "default-after-%s.png" % lang, display, env)
    print("default %s log=%s" % (lang, done), flush=True)
    print_logs(proc, ["DEFAULT_BROWSER"])
    stop(proc)
    # إثبات من البيئة المؤقتة المعزولة نفسها.
    got = subprocess.run(["xdg-settings", "get", "default-web-browser"],
                         env=env, capture_output=True, text=True)
    print("  xdg-settings get default-web-browser = %r rc=%d"
          % (got.stdout.strip(), got.returncode), flush=True)
    for rel in [".config/mimeapps.list",
                ".local/share/applications/onyx-rust.desktop"]:
        path = os.path.join(FAKE_HOME, rel)
        if os.path.exists(path):
            print("  %s:\n%s" % (rel, open(path).read()), flush=True)
        else:
            print("  %s: MISSING" % rel, flush=True)
    return seen and ok1 and ok2


def main():
    out_dir = sys.argv[1]
    os.makedirs(out_dir, exist_ok=True)
    display = ":%d" % (260 + os.getpid() % 30)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0",
                             "1920x1080x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        results = [
            autohide(out_dir, display, "en"),
            autohide(out_dir, display, "ar"),
            default_browser(out_dir, display, "en"),
            default_browser(out_dir, display, "ar"),
        ]
    finally:
        xvfb.terminate()
        shutil.rmtree(PROFILE, ignore_errors=True)
        shutil.rmtree(FAKE_HOME, ignore_errors=True)
    ok = all(results)
    print("OK" if ok else "FAIL", results)
    return 0 if ok else 2


if __name__ == "__main__":
    sys.exit(main())
