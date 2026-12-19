#!/usr/bin/env python3
"""TEAM13-VIS إثبات حي محلي في stage7 نفسه.

يغطي: قائمة سياق الويب داكنة overlay عند نقطة النقر
(لا بيضاء CEF) باختيار أمر حقيقي عبر callback،
انقلابها فوق النقر قرب القاع، قائمة تطبيق داكنة
بحشو/اختصار عند نهاية الاتجاه (بكسلات)، حبة بحد
ذهبي، وwidgets NTP واسعة وضيقة.
محلي Linux/CEF/Xvfb عند Muse فقط؛ لا جهاز عبد الله
ولا تثبيت ولا Windows ولا ادعاء توأم Brave.
"""
import http.server
import os
import re
import shutil
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team13-vis"))
BASE = os.path.expanduser("~/.cache/onyx-team13-vis-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team13-shots")
RESULTS = []

PAGE = """<!doctype html><html lang=ar dir=rtl><head><meta charset=utf-8>
<title>صفحة اختبار</title></head>
<body style="margin:0;background:#111;color:#eee;font-family:sans-serif">
<a href="/landing" style="display:block;width:900px;height:700px;
background:#1b1b1b;color:#ffcc00;font-size:28px;padding:40px">
رابط اختبار قائمة السياق</a>
</body></html>"""


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        body = PAGE.encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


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


def run_host(display, args, hold=10, shot_at=None, shot_path=None,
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
            if 12 <= r <= 30 and 12 <= g <= 30 and 12 <= b <= 30:
                dark += 1
            if r > 200 and g > 160 and b < 60:
                gold += 1
            if r > 240 and g > 240 and b > 240:
                white += 1
    return dark, gold, white


def anchor_of(out):
    m = re.search(r"CONTEXT_MENU .*anchor=(\d+),(\d+)", out)
    return (int(m.group(1)), int(m.group(2))) if m else None


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(SHOTS, exist_ok=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    base = ["--profile-dir=" + PROFILE, "--no-restore"]
    page = "http://127.0.0.1:%d/page" % port
    try:
        # 1) قائمة سياق داكنة عند النقر على رابط (RTL)
        shot = os.path.join(SHOTS, "01-context-menu-ar.png")
        rc, out = run_host(display, base + ["--url=" + page,
                                            "--state=contextmenu",
                                            "--hold-seconds=16"],
                           hold=16, shot_at=12, shot_path=shot)
        check("context run exit 0", rc == 0, rc)
        check("context menu custom dark overlay logged",
              "CONTEXT_MENU" in out and "kind=context" in out, out[-1500:])
        anchor = anchor_of(out)
        print("context anchor:", anchor)
        check("context anchor present", anchor is not None, out[-1000:])
        if anchor:
            ax, ay = anchor
            stats = region_stats(shot, ax, ay, ax + 320, ay + 300)
            print("context region stats (dark,gold,white):", stats)
            check("context menu surface dark not CEF white",
                  stats is not None and stats[0] > 20000
                  and stats[2] < stats[0] // 10, stats)
            check("context menu gold top line",
                  stats is not None and stats[1] > 100, stats)
            # RTL: القائمة تنفتح يسارًا من النقر (320,220
            # بإحداثيات العرض + كروم) فمرساتها يسار النقر.
            check("context menu opens leftward in RTL",
                  ax < 320, anchor)

        # 2) اختيار «نسخ عنوان الرابط» عبر callback
        rc, out = run_host(display, base + ["--url=" + page,
                                            "--state=contextmenu-choose",
                                            "--hold-seconds=10"],
                           hold=10)
        check("choose run exit 0", rc == 0, rc)
        check("context command chosen via callback",
              "command=29009" in out, out[-1500:])
        check("copy link command executed (COPY_TEXT)",
              "COPY_TEXT" in out, out[-1500:])
        check("no cancel after choose", "canceled=1" not in out,
              out[-1000:])

        # 3) نقرة قرب القاع: تنقلب فوق النقر بلا قصّ
        shot = os.path.join(SHOTS, "02-context-menu-bottom-ar.png")
        rc, out = run_host(display, base + ["--url=" + page,
                                            "--state=contextmenu-bottom",
                                            "--hold-seconds=16"],
                           hold=16, shot_at=12, shot_path=shot)
        anchor = anchor_of(out)
        print("bottom context anchor:", anchor)
        m = re.search(r"DARK_MENU kind=context .*height=(\d+)", out)
        height = int(m.group(1)) if m else 0
        check("bottom context menu flipped inside window",
              anchor is not None and height > 0
              and anchor[1] + height <= 800 - 8 + 2,
              (anchor, height, out[-800:]))

        # 4) قائمة تطبيق داكنة + حبة ذهبية (RTL)
        shot = os.path.join(SHOTS, "03-app-menu-ar.png")
        rc, out = run_host(display, base + ["--state=menu",
                                            "--hold-seconds=12"],
                           hold=12, shot_at=8, shot_path=shot)
        check("app menu dark logged",
              "DARK_MENU" in out and "kind=app" in out, out[-1200:])
        stats = region_stats(shot, 0, 70, 340, 790)
        print("app menu region stats:", stats)
        check("app menu dark surface", stats is not None
              and stats[0] > 30000, stats)
        tab = region_stats(shot, 0, 0, 1280, 70)
        print("tab strip stats:", tab)
        check("tab pill gold border present",
              tab is not None and tab[1] > 40, tab)

        # 5) NTP widgets واسعة
        shot = os.path.join(SHOTS, "04-ntp-ar.png")
        rc, out = run_host(display, base + ["--hold-seconds=12"],
                           hold=12, shot_at=9, shot_path=shot)
        stats = region_stats(shot, 0, 70, 1280, 800)
        print("ntp stats:", stats)
        check("ntp dark with gold widgets",
              stats is not None and stats[1] > 300, stats)

        # 6) NTP ضيقة 640: widgets تتكدس بلا قصّ أفقي
        xvfb.terminate()
        display, xvfb = start_xvfb(640, 800)
        shot = os.path.join(SHOTS, "05-ntp-narrow-ar.png")
        rc, out = run_host(display, base + ["--width=640", "--height=800",
                                            "--hold-seconds=12"],
                           hold=12, shot_at=9, shot_path=shot,
                           width=640, height=800)
        check("narrow ntp exit 0", rc == 0, rc)
        stats = region_stats(shot, 0, 70, 640, 800)
        print("narrow ntp stats:", stats)
        check("narrow ntp gold widgets visible",
              stats is not None and stats[1] > 150, stats)
    finally:
        xvfb.terminate()
        server.shutdown()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
