#!/usr/bin/env python3
"""اختبار تشغيل تصليب ONYX RUST (محلي فقط، خادم 127.0.0.1).

يتحقق: favicon حقيقي PNG وICO-PNG يُجلب ويُخزن 0600 في
مجلد البيانات ويُعاد من المخزن بلا جلب، خاصة لا تكتب في
بروفايل العادية، حافتا تبويب نشط بلون kChromeHover
الفعلي #55482c في اللقطة (بكسلات دقيقة)، تعليق يحترم
نموذجًا غير محفوظ مقاسًا من العارض.
لا جهاز عبد الله، لا مفاتيح/أموال، لا ادعاء توأم.
"""
import glob
import http.server
import os
import shutil
import stat
import struct
import subprocess
import sys
import threading
import time
import zlib

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "hardening-shots")
PORT = 0  # منفذ عابر فريد لكل تشغيلة (HARD-10)
PROFILE = "/tmp/onyx-hardening-profile-%d" % os.getpid()
GETS = []


def png_solid(size, rgb):
    raw = b""
    for _ in range(size):
        raw += b"\x00" + bytes(rgb + (255,)) * size

    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data +
                struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF))

    return (b"\x89PNG\r\n\x1a\n" +
            chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)) +
            chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


RED_PNG = png_solid(32, (255, 0, 0))
BLUE_PNG = png_solid(32, (0, 0, 255))
# ICO بمدخل PNG مضمّن أزرق.
ICO = (struct.pack("<HHH", 0, 1, 1) +
       bytes([32, 32, 0, 0]) + struct.pack("<HHII", 1, 32, len(BLUE_PNG), 22) +
       BLUE_PNG)

PAGE_PNG = ("<!doctype html><html><head><title>Red Site</title>"
            "<link rel=icon type=image/png href=/red.png></head>"
            "<body><h1>red</h1></body></html>")
PAGE_ICO = ("<!doctype html><html><head><title>Blue Site</title>"
            "<link rel=icon href=/blue.ico></head>"
            "<body><h1>blue</h1></body></html>")
PAGE_FORM = ("<!doctype html><html><head><title>Form Site</title></head>"
             "<body><input id=t value=''><script>"
             "document.getElementById('t').value='unsaved text';"
             "</script></body></html>")


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        GETS.append(self.path)
        if self.path == "/red":
            self._send(PAGE_PNG, "text/html")
        elif self.path == "/red.png":
            self._send(RED_PNG, "image/png")
        elif self.path == "/blue":
            self._send(PAGE_ICO, "text/html")
        elif self.path == "/blue.ico":
            self._send(ICO, "image/x-icon")
        elif self.path == "/form":
            self._send(PAGE_FORM, "text/html")
        elif self.path == "/plain":
            self._send("<!doctype html><title>Plain</title><h1>plain</h1>",
                       "text/html")
        else:
            self._send("ok", "text/plain")


def run_host(display, args, hold=12, shot=None, restore=False):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=PROFILE)
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800", "--lang=ar"] +
        ([] if restore else ["--no-restore"]) +
        ["--profile-dir=" + PROFILE, "--hold-seconds=%d" % hold] + args,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    lines = []

    def reader():
        for line in proc.stdout:
            lines.append(line.rstrip())

    th = threading.Thread(target=reader, daemon=True)
    th.start()
    if shot:
        deadline = time.time() + hold - 3
        while time.time() < deadline:
            if any("WINDOW_SHOWN" in l for l in lines) and any(
                    "FAVICON_SET" in l or "FAVICON_CACHE" in l for l in lines):
                break
            time.sleep(0.3)
        time.sleep(4)
        os.makedirs(SHOTS, exist_ok=True)
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                        "-video_size", "1280x800", "-i", display,
                        "-frames:v", "1", os.path.join(SHOTS, shot)],
                       env=env, check=False)
    try:
        proc.wait(timeout=hold + 30)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    th.join(timeout=5)
    return "\n".join(lines)


def count_pixels(path, pred, y_max=60, y_min=0):
    """عد بكسلات لقطة PNG عبر ffmpeg إلى rawvideo (بلا PIL)."""
    if not os.path.exists(path):
        return -1
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
         "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    w = 1280
    n = 0
    for y in range(y_min, min(y_max, len(raw) // (w * 3))):
        row = raw[y * w * 3:(y + 1) * w * 3]
        for x in range(w):
            r, g, b = row[x * 3:x * 3 + 3]
            if pred(r, g, b):
                n += 1
    return n


def exact_color_columns(path, rgb, y_max=36):
    """أعمدة لون دقيق في الشريط: [(x, count, y_min, y_max)]."""
    if not os.path.exists(path):
        return []
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
         "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    w = 1280
    cols = {}
    for y in range(min(y_max, len(raw) // (w * 3))):
        row = raw[y * w * 3:(y + 1) * w * 3]
        for x in range(w):
            if tuple(row[x * 3:x * 3 + 3]) == rgb:
                cols.setdefault(x, []).append(y)
    return [(x, len(ys), min(ys), max(ys))
            for x, ys in sorted(cols.items())]


def main():
    global PORT
    results = []

    def check(name, ok, detail=""):
        results.append((name, bool(ok), detail))
        print(("PASS " if ok else "FAIL ") + name + (" " + detail if detail else ""),
              flush=True)

    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    PORT = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (200 + os.getpid() % 20)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        shutil.rmtree(PROFILE, ignore_errors=True)
        os.makedirs(PROFILE)
        with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=ar\n")

        # 1) favicon PNG حقيقي + حافتا نشط kChromeHover في اللقطة.
        GETS.clear()
        out = run_host(display, ["--url=http://127.0.0.1:%d/red" % PORT],
                       hold=14, shot="01-favicon-pill-ar.png")
        check("favicon png fetched and set", "FAVICON_SET" in out)
        # المحرك نفسه يجلب الأيقونة أيضًا؛ جلبنا واحد فوقه على الأكثر.
        check("favicon png requested", 1 <= GETS.count("/red.png") <= 2,
              str(GETS))
        cached = glob.glob(os.path.join(PROFILE, "favicons", "*.img"))
        check("favicon stored in profile", len(cached) == 1, str(cached))
        if cached:
            mode = stat.S_IMODE(os.stat(cached[0]).st_mode)
            check("favicon file 0600", mode == 0o600, oct(mode))
            with open(cached[0], "rb") as f:
                check("favicon stored bytes are png",
                      f.read(8) == b"\x89PNG\r\n\x1a\n")
        shot = os.path.join(SHOTS, "01-favicon-pill-ar.png")
        # CLOSE-05/TEAM20: حافة النشط ليست شريطًا أصفر
        # ساطعًا بعد الآن؛ الهوية الحالية (بنود 32-33)
        # عمودان جانبيان 1x24 بلون kChromeHover الدقيق
        # #55482c في stage7_host.cc (مقاس فعليًا على
        # بصمة VIS2: عمودان، كلٌّ 24 بكسلًا متصلة في
        # نفس الصفوف، مجموع 48). الفحص أضيق من القديم:
        # لون دقيق + بنية العمودين + غياب الأصفر الساطع
        # المتقادم من الشريط كله، لا مدى واسع لأي أصفر.
        edge_cols = exact_color_columns(shot, (0x55, 0x48, 0x2C), y_max=36)
        bright_yellow = count_pixels(
            shot, lambda r, g, b: r > 200 and g > 150 and b < 90, y_max=36)
        dark = count_pixels(shot, lambda r, g, b: r < 60 and g < 60 and b < 60,
                            y_max=30)
        red = count_pixels(shot, lambda r, g, b: r > 200 and g < 80 and b < 80)
        check("active tab kChromeHover edge bars exact #55482c "
              "2x(1x24) in strip",
              len(edge_cols) == 2
              and all(n == 24 and y1 - y0 == 23
                      for _, n, y0, y1 in edge_cols)
              and edge_cols[0][2:] == edge_cols[1][2:]
              and edge_cols[1][0] - edge_cols[0][0] > 100
              and bright_yellow == 0,
              "cols=%s bright_yellow=%d" % (edge_cols, bright_yellow))
        # أزرار CEF النصية بيضاء قسرًا؛ التباين المقاس هو
        # نص/أيقونات داكنة كثيرة عليها لا باهتة (CLOSE-02).
        check("tab strip dark text contrast (CLOSE-02)", dark > 800,
              "dark=%d" % dark)
        check("favicon red pixels in strip", red > 20, "red=%d" % red)

        # 2) إعادة تشغيل: من المخزن بلا جلب شبكي جديد.
        GETS.clear()
        out = run_host(display, ["--url=http://127.0.0.1:%d/red" % PORT],
                       hold=12)
        check("favicon cache hit on restart", "FAVICON_CACHE" in out)
        check("favicon not refetched", GETS.count("/red.png") == 0, str(GETS))

        # 3) ICO-PNG مضمّن يُستخرج ويُعرض.
        GETS.clear()
        out = run_host(display, ["--url=http://127.0.0.1:%d/blue" % PORT],
                       hold=12, shot="02-favicon-ico-ar.png")
        check("favicon ico extracted and set", "FAVICON_SET" in out)
        blue = count_pixels(os.path.join(SHOTS, "02-favicon-ico-ar.png"),
                            lambda r, g, b: b > 200 and r < 80 and g < 80)
        check("favicon blue pixels in strip", blue > 20, "blue=%d" % blue)

        # 4) خاصة: favicon لا يكتب في بروفايل العادية.
        before = sorted(glob.glob(os.path.join(PROFILE, "favicons", "*")))
        out = run_host(display, ["--private",
                                 "--url=http://127.0.0.1:%d/red" % PORT],
                       hold=12)
        after = sorted(glob.glob(os.path.join(PROFILE, "favicons", "*")))
        check("private favicon set in private dir", "FAVICON_SET" in out)
        check("private favicon not in normal profile", before == after)

        # 5) تعليق: نموذج غير محفوظ مقاس لا يُعلَّق، والعادي يُعلَّق.
        with open(os.path.join(PROFILE, "session.txt"), "w") as f:
            f.write("onyx-session-v1 clean=1 active=0\n")
            f.write("http://127.0.0.1:%d/plain\tPlain\t0\t0\n" % PORT)
            f.write("http://127.0.0.1:%d/form\tForm\t0\t0\n" % PORT)
            f.write("http://127.0.0.1:%d/plain?i=2\tPlain2\t0\t0\n" % PORT)
        out = run_host(display, ["--suspend-idle-seconds=3"],
                       hold=18, restore=True)
        suspended_lines = [l for l in out.splitlines()
                           if "TAB_SUSPENDED" in l]
        check("plain inactive tab suspended, form tab kept",
              len(suspended_lines) == 1 and
              "/plain" in suspended_lines[0] and
              "/form" not in suspended_lines[0],
              str(suspended_lines))
        # 6) VIS-12: اقتراحات خاصة بلا سجل/إشارات تشغيلًا.
        now = int(time.time())
        with open(os.path.join(PROFILE, "history.txt"), "w") as f:
            f.write("%d\thttps://github.com/brave\tGitHub Brave\n" % now)
        with open(os.path.join(PROFILE, "bookmarks.txt"), "w") as f:
            f.write("GitHub\thttps://github.com\t\t1\n")
        out = run_host(display, ["--state=suggestions",
                                 "--url=onyx://newtab"], hold=12)
        import re as _re
        m = _re.findall(r"OMNIBOX_SUGGESTIONS count=(\d+) private=0", out)
        check("normal suggestions include history/bookmarks",
              m and int(m[-1]) == 4, str(m))
        out = run_host(display, ["--private", "--state=suggestions",
                                 "--url=onyx://newtab"], hold=12)
        m = _re.findall(r"OMNIBOX_SUGGESTIONS count=(\d+) private=1", out)
        check("private suggestions exclude history/bookmarks",
              m and int(m[-1]) == 2, str(m))
    finally:
        xvfb.terminate()
        server.shutdown()
    passed = sum(1 for _, ok, _ in results if ok)
    print("hardening: %d PASS / %d FAIL" % (passed, len(results) - passed))
    return 0 if passed == len(results) else 1


if __name__ == "__main__":
    sys.exit(main())
