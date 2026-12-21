#!/usr/bin/env python3
"""لقطات chrome عند 1920x1080 (Xvfb/CEF محلي): NTP + قائمة، EN/AR.

الاستعمال: capture-chrome.py <مجلد-الإخراج>
نفس تجهيز موجة 11: محرك بحث google، شريط إشارات مفعّل،
إشارات YouTube/GitHub/Wikipedia/X. لا جهاز ولا نشر.
"""
import os
import select
import shutil
import subprocess
import sys
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
PROFILE = "/tmp/onyx-chrome-profile-%d" % os.getpid()
SHOTS = [("ntp-en.png", "ntp", "en"), ("ntp-ar.png", "ntp", "ar"),
         ("menu-en.png", "menu", "en"), ("menu-ar.png", "menu", "ar"),
         ("settings-en.png", "ntp", "en"), ("settings-ar.png", "ntp", "ar")]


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


def capture(out_dir, name, state, lang, display):
    url = "onyx://settings" if name.startswith("settings") else "onyx://newtab"
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
               ONYX_PROFILE_DIR=PROFILE)
    args = [BIN, "--width=1920", "--height=1080", "--lang=" + lang,
            "--no-restore", "--profile-dir=" + PROFILE,
            "--hold-seconds=30", "--tabs=1",
            "--state=" + state, "--url=" + url]
    proc = subprocess.Popen(args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    seen = False
    buf = ""
    deadline = time.time() + 60
    while time.time() < deadline and not seen:
        ready, _, _ = select.select([proc.stdout], [], [], 0.5)
        if ready:
            chunk = os.read(proc.stdout.fileno(), 65536).decode(
                "utf-8", "replace")
            if not chunk:
                break
            buf += chunk
            if "STATE " in buf and "WINDOW_SHOWN" in buf:
                seen = True
    path = os.path.join(out_dir, name)
    for attempt in range(3):
        time.sleep(4 + attempt * 3)
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f",
                        "x11grab", "-video_size", "1920x1080", "-i",
                        display, "-frames:v", "1", path], env=env,
                       check=False)
        if os.path.exists(path) and os.path.getsize(path) > 20000:
            break
        print(name, "blank retry", attempt, flush=True)
    proc.terminate()
    try:
        proc.communicate(timeout=15)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.communicate()
    size = os.path.getsize(path) if os.path.exists(path) else 0
    print(name, size, "state=" + str(seen), flush=True)
    return size > 20000 and seen


def main():
    out_dir = sys.argv[1]
    os.makedirs(out_dir, exist_ok=True)
    fixture()
    display = ":%d" % (170 + os.getpid() % 30)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0",
                             "1920x1080x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        ok = all([capture(out_dir, n, s, l, display)
                  for n, s, l in SHOTS])
    finally:
        xvfb.terminate()
        shutil.rmtree(PROFILE, ignore_errors=True)
    print("OK" if ok else "FAIL")
    return 0 if ok else 2


if __name__ == "__main__":
    sys.exit(main())
