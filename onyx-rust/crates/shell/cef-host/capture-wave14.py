#!/usr/bin/env python3
"""لقطات موجة 14ب واجهة عند 1920x1080 (Xvfb/CEF محلي حقيقي).

الاستعمال: ONYX_BIN=<binary> capture-wave14.py <مجلد-الإخراج>
نفس تجهيز موجة 13: google + شريط إشارات +
YouTube/GitHub/Wikipedia/X. اللقطات عربي/إنجليزي:
- apps: نقر XTest حقيقي على زر Apps في شريط الإشارات
  (قبل: يفتح extensions؛ بعد: صفحة onyx://apps)،
  ويُشترط سجل APPS_BAR_CLICK.
- walletpopup: حالة --state=walletpopup (WalletPopup نفسه).
- langswitch: تبويب إعدادات مفتوح ثم تبديل لغة حي داخل
  نفس العملية (navigate-after لرابط set=language أي
  ApplySetting نفسه) بلقطة قبل/بعد ونفس PID؛ عنوان
  التبويب نفسه هو موضع الفحص.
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
PROFILE = "/tmp/onyx-wave14-profile-%d" % os.getpid()


def fixture():
    shutil.rmtree(PROFILE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\nsearch_engine=google\n"
                "bookmarks_bar=true\n")
    with open(os.path.join(PROFILE, "bookmarks.txt"), "w") as f:
        for name, url in [("YouTube", "https://youtube.com"),
                          ("GitHub", "https://github.com"),
                          ("Wikipedia", "https://wikipedia.org"),
                          ("X", "https://x.com")]:
            f.write("%s\t%s\t\t1\n" % (name, url))


def launch(display, lang, state="ntp", url="onyx://newtab", extra=()):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
               ONYX_PROFILE_DIR=PROFILE)
    args = [BIN, "--width=1920", "--height=1080", "--lang=" + lang,
            "--no-restore", "--profile-dir=" + PROFILE,
            "--hold-seconds=90", "--tabs=1",
            "--state=" + state, "--url=" + url] + list(extra)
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
        self.xtst = ctypes.CDLL("libXtst.so.6")
        self.x11.XOpenDisplay.restype = ctypes.c_void_p
        self.dpy = self.x11.XOpenDisplay(display.encode())
        if not self.dpy:
            raise RuntimeError("XOpenDisplay failed")

    def click(self, x, y):
        self.xtst.XTestFakeMotionEvent(ctypes.c_void_p(self.dpy),
                                       -1, x, y, 0)
        self.x11.XSync(ctypes.c_void_p(self.dpy), 0)
        time.sleep(0.5)
        for down in (1, 0):
            self.xtst.XTestFakeButtonEvent(ctypes.c_void_p(self.dpy),
                                           1, down, 0)
            self.x11.XSync(ctypes.c_void_p(self.dpy), 0)
            time.sleep(0.3)


def apps(out_dir, display, lang):
    """نقر حقيقي على زر Apps (بداية شريط الإشارات:
    يسارًا إنجليزيًا x=16، يمينًا عربيًا x=1904، y=96
    كما لقطة NTP موجة 13)."""
    fixture()
    proc, env = launch(display, lang, "ntp", "onyx://newtab")
    seen = wait_log(proc, "WINDOW_SHOWN")
    time.sleep(8)
    mouse = Mouse(display)
    mouse.click(1904 if lang == "ar" else 16, 96)
    clicked = wait_log(proc, "APPS_BAR_CLICK", timeout=20)
    time.sleep(6)
    ok = grab(out_dir, "apps-%s.png" % lang, display, env)
    print("apps %s APPS_BAR_CLICK=%s" % (lang, clicked), flush=True)
    print_logs(proc, ["APPS_BAR_CLICK", "INTERNAL_TAB_TITLE"])
    stop(proc)
    return seen and clicked and ok


def walletpopup(out_dir, display, lang):
    fixture()
    proc, env = launch(display, lang, "walletpopup", "onyx://newtab")
    seen = wait_log(proc, "WALLET_PROMPT_SHOWN")
    time.sleep(6)
    ok = grab(out_dir, "walletpopup-%s.png" % lang, display, env)
    print("walletpopup %s shown=%s" % (lang, seen), flush=True)
    print_logs(proc, ["WALLET_PROMPT_SHOWN"])
    stop(proc)
    return seen and ok


def lang_switch(out_dir, display, src, dst):
    """تبويب إعدادات مفتوح بلغة src، ثم تبديل حي
    لرابط set=language:dst داخل نفس العملية والتبويب
    نفسه؛ عنوان التبويب قبل/بعد هو الفحص."""
    fixture()
    proc, env = launch(
        display, src, "ntp", "onyx://settings",
        extra=["--navigate-after=14|onyx://settings?set=language:"
               + dst])
    seen = wait_log(proc, "WINDOW_SHOWN")
    time.sleep(7)
    ok1 = grab(out_dir, "langswitch-%s-to-%s-before.png" % (src, dst),
               display, env)
    switched = wait_log(proc, "LANGUAGE_SET", timeout=40)
    # سجل إعادة عنونة التبويبات (WAVE14-UI) يلي LANGUAGE_SET
    # مباشرة؛ انتظار لين حتى يصل للطباعة (قبل: غير موجود).
    wait_log(proc, "LANGUAGE_TAB_TITLES", timeout=8)
    time.sleep(6)
    ok2 = grab(out_dir, "langswitch-%s-to-%s-after.png" % (src, dst),
               display, env)
    pid = proc.pid
    alive = proc.poll() is None
    print("langswitch %s->%s pid=%d alive=%s LANGUAGE_SET=%s"
          % (src, dst, pid, alive, switched), flush=True)
    print_logs(proc, ["LANGUAGE", "INTERNAL_TAB_TITLE",
                      "NAVIGATE_AFTER"])
    stop(proc)
    return seen and ok1 and ok2 and switched and alive


def main():
    out_dir = sys.argv[1]
    os.makedirs(out_dir, exist_ok=True)
    display = ":%d" % (230 + os.getpid() % 30)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0",
                             "1920x1080x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        results = [
            apps(out_dir, display, "en"),
            apps(out_dir, display, "ar"),
            walletpopup(out_dir, display, "en"),
            walletpopup(out_dir, display, "ar"),
            lang_switch(out_dir, display, "en", "ar"),
            lang_switch(out_dir, display, "ar", "en"),
        ]
    finally:
        xvfb.terminate()
        shutil.rmtree(PROFILE, ignore_errors=True)
    ok = all(results)
    print("OK" if ok else "FAIL", results)
    return 0 if ok else 2


if __name__ == "__main__":
    sys.exit(main())
