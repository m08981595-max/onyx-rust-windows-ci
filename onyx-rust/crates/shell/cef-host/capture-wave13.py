#!/usr/bin/env python3
"""لقطات موجة 13ب عند 1920x1080 (Xvfb/CEF محلي حقيقي).

الاستعمال: capture-wave13.py <مجلد-الإخراج> [ONYX_BIN]
نفس تجهيز موجة 11/12: google + شريط إشارات +
YouTube/GitHub/Wikipedia/X. اللقطات: ntp/menu/shields/
contextmenu عربي/إنجليزي، وتبديل لغة حي داخل نفس العملية
(en->ar وar->en عبر رابط إعدادات set=language كما يفعله
المستخدم من صفحة اللغات، بلقطة قبل/بعد ونفس PID).
لا جهاز ولا نشر.
"""
import os
import select
import shutil
import subprocess
import sys
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
PROFILE = "/tmp/onyx-wave13-profile-%d" % os.getpid()
SHOTS = [("ntp-en.png", "ntp", "en"), ("ntp-ar.png", "ntp", "ar"),
         ("menu-en.png", "menu", "en"), ("menu-ar.png", "menu", "ar"),
         ("shields-en.png", "shields", "en"),
         ("shields-ar.png", "shields", "ar"),
         ("contextmenu-en.png", "contextmenu", "en"),
         ("contextmenu-ar.png", "contextmenu", "ar")]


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
            "--hold-seconds=60", "--tabs=1",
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


def capture(out_dir, name, state, lang, display):
    proc, env = launch(display, lang, state)
    seen = wait_log(proc, "WINDOW_SHOWN") and wait_log(proc, "STATE")
    time.sleep(9 if state == "contextmenu" else 8)
    ok = grab(out_dir, name, display, env) and seen
    stop(proc)
    return ok


def lang_switch(out_dir, display, src, dst):
    """نفس العملية: لقطة NTP بلغة src ثم تنقّل مؤجل لرابط
    إعدادات set=language:dst (مسار ApplySetting نفسه) ولقطة
    بعدها؛ يطبع PID وLANGUAGE_SET إثباتًا لعدم إعادة التشغيل."""
    proc, env = launch(
        display, src, "ntp", "onyx://newtab",
        extra=["--navigate-after=14|onyx://settings?set=language:"
               + dst])
    seen = wait_log(proc, "WINDOW_SHOWN")
    time.sleep(7)
    ok1 = grab(out_dir, "langswitch-%s-to-%s-before.png" % (src, dst),
               display, env)
    switched = wait_log(proc, "LANGUAGE_SET", timeout=40)
    time.sleep(6)
    ok2 = grab(out_dir, "langswitch-%s-to-%s-after.png" % (src, dst),
               display, env)
    pid = proc.pid
    alive = proc.poll() is None
    print("langswitch %s->%s pid=%d alive=%s LANGUAGE_SET=%s"
          % (src, dst, pid, alive, switched), flush=True)
    for line in getattr(proc, "_buf", "").splitlines():
        if "LANGUAGE" in line or "NAVIGATE_AFTER" in line:
            print("  log:", line, flush=True)
    stop(proc)
    return seen and ok1 and ok2 and switched and alive


def main():
    out_dir = sys.argv[1]
    os.makedirs(out_dir, exist_ok=True)
    fixture()
    display = ":%d" % (200 + os.getpid() % 30)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0",
                             "1920x1080x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        results = [capture(out_dir, n, s, l, display)
                   for n, s, l in SHOTS]
        results.append(lang_switch(out_dir, display, "en", "ar"))
        fixture()
        results.append(lang_switch(out_dir, display, "ar", "en"))
    finally:
        xvfb.terminate()
        shutil.rmtree(PROFILE, ignore_errors=True)
    ok = all(results)
    print("OK" if ok else "FAIL", results)
    return 0 if ok else 2


if __name__ == "__main__":
    sys.exit(main())
