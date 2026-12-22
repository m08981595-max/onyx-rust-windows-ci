#!/usr/bin/env python3
"""اختبار تشغيل تصليب ONYX RUST (محلي فقط، خادم 127.0.0.1).

يتحقق: favicon حقيقي PNG وICO-PNG يُجلب ويُخزن 0600 في
مجلد البيانات ويُعاد من المخزن بلا جلب، خاصة لا تكتب في
بروفايل العادية، ملء تبويب نشط بلون التولبار الدقيق
#463a20 بقوس علوي في اللقطة (بكسلات دقيقة)، تعليق يحترم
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


def exact_color_bbox(path, rgb, y_min=0, y_max=36):
    """(count, x0, x1, y0, y1, row_widths) للون دقيق."""
    if not os.path.exists(path):
        return (0, 0, -1, 0, -1, {})
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
         "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    w = 1280
    pts = []
    rows = {}
    for y in range(y_min, min(y_max, len(raw) // (w * 3))):
        row = raw[y * w * 3:(y + 1) * w * 3]
        xs = [x for x in range(w)
              if tuple(row[x * 3:x * 3 + 3]) == rgb]
        if xs:
            rows[y] = (min(xs), max(xs), len(xs))
            pts.extend((x, y) for x in xs)
    if not pts:
        return (0, 0, -1, 0, -1, rows)
    return (len(pts), min(x for x, _ in pts), max(x for x, _ in pts),
            min(y for _, y in pts), max(y for _, y in pts), rows)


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

        # 1) favicon PNG حقيقي + ملء نشط مميز في اللقطة.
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
        # توأم Brave (قاعدة 2026-12-20): شريط #dee1e6
        # ارتفاع 40، نشط أبيض #fff ارتفاع 36 بزوايا
        # علوية 8، عرض DIP ‏240. القياس بكسل دقيق:
        # أطول مقطع أبيض في صف أوسط (y=30) وقمته (y=6)
        # أضيق بالزوايا، وملء أبيض داخل صندوقه، وبلا
        # لوح ثيم داكن قديم في الشريط.
        from PIL import Image as _Im
        _im = _Im.open(shot).convert("RGB")
        def _active(c):
            return c == (255, 255, 255)
        def _longest(y):
            best, start = (0, 0), None
            for x in range(_im.width + 1):
                if x < _im.width and _active(_im.getpixel((x, y))):
                    if start is None:
                        start = x
                elif start is not None:
                    if x - start > best[0]:
                        best = (x - start, start)
                    start = None
            return best
        mid_w, active_x0 = _longest(30)
        fill_count = sum(
            1 for y in range(4, 40)
            for x in range(active_x0, active_x0 + mid_w)
            if _active(_im.getpixel((x, y))))
        top_w = sum(1 for x in range(active_x0, active_x0 + mid_w)
                    if _active(_im.getpixel((x, 4))))
        theme_plate = count_pixels(
            shot, lambda r, g, b: (r, g, b) == (0x34, 0x2A, 0x16),
            y_min=0, y_max=40)
        strip_bg = count_pixels(
            shot, lambda r, g, b: (r, g, b) == (0xDE, 0xE1, 0xE6),
            y_min=0, y_max=40)
        # GAPSR-03: عدّ بكسلات <60 في الشريط كله كان
        # يقيس تغطية حبر عنوان قصير (وكان يمر بفضل
        # لوح الثيم الداكن القديم) لا التباين. القياس
        # الصحيح: حبر عنوان التبويب النشط ونسبة تباين
        # أغمق حبر له على سطحه الأبيض (WCAG). لون
        # Brave/Chromium ‏#202124 على أبيض ≈ 15.9:1.
        def _lum(c):
            def f(v):
                v = v / 255.0
                return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
            return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
        ink = [_im.getpixel((x, y))
               for y in range(4, 40)
               for x in range(active_x0, active_x0 + mid_w)
               if max(_im.getpixel((x, y))) < 100
               and _im.getpixel((x, y)) != (255, 0, 0)]
        darkest = min(ink, key=_lum) if ink else (255, 255, 255)
        contrast = 1.05 / (_lum(darkest) + 0.05)
        dark = len(ink)
        red_box = exact_color_bbox(shot, (255, 0, 0), y_max=40)
        check("active tab white Brave surface on dee1e6 strip, "
              "rounded top, no theme plate",
              fill_count > 6000 and mid_w >= 200
              and mid_w - 40 <= top_w <= mid_w - 8
              and theme_plate == 0 and strip_bg > 20000,
              "fill_count=%d x0=%d top_w=%d mid_w=%d theme_plate=%d "
              "strip_bg=%d"
              % (fill_count, active_x0, top_w, mid_w, theme_plate,
                 strip_bg))
        check("single tab width capped (not stretched across strip)",
              200 <= mid_w <= 260,
              "active_width=%d" % mid_w)
        check("tab strip dark text contrast (CLOSE-02/GAPSR-03)",
              dark > 60 and contrast > 12,
              "ink=%d darkest=%s contrast=%.1f" % (dark, darkest, contrast))
        # favicon ‏16×16 DIP بنسبة 1:1 بمقياس 1.
        check("favicon red 16x16 box in strip",
              red_box[0] >= 240
              and red_box[2] - red_box[1] + 1 == 16
              and red_box[4] - red_box[3] + 1 == 16,
              "red_box=%s" % (red_box[:5],))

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
        blue_box = exact_color_bbox(
            os.path.join(SHOTS, "02-favicon-ico-ar.png"),
            (0, 0, 255), y_max=40)
        check("favicon blue 16x16 box in strip",
              blue_box[0] >= 240
              and blue_box[2] - blue_box[1] + 1 == 16
              and blue_box[4] - blue_box[3] + 1 == 16,
              "blue_box=%s" % (blue_box[:5],))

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
