#!/usr/bin/env python3
"""VIS2 فروق بصرية متبقية: لقطات 1280x800 قبل/بعد من ثنائي
واحد معلن ببصمته، وفحوص بكسل/سجل.

الحالات: حبة نشط + رقاقة مجموعة (tabops)، favicons
GIF/WebP/SVG من خادم 127.0.0.x محلي، سحب تبويب بماوس
XTest حقيقي، قائمة تطبيق، Shields، إعدادات، NTP.
VIS2_EXPECT=before يلتقط ويقيس بلا إلزام بالإصلاحات؛
after يلزم بها كلها. محلي Linux/CEF/Xvfb فقط، لا جهاز
عبد الله ولا تثبيت/نشر ولا ادعاء توأم.
"""
import hashlib
import http.server
import io
import os
import select
import shutil
import subprocess
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-visual2"))
EXPECT = os.environ.get("VIS2_EXPECT", "after")
SHOTS = os.path.join(HERE, "visual2-shots", EXPECT)
BASE = "/tmp/onyx-visual2-%d" % os.getpid()
W, H = 1280, 800
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:400]) if detail else ""), flush=True)


def note(name, detail=""):
    print("NOTE " + name + ((" :: " + str(detail)[:400]) if detail else ""),
          flush=True)


# ---------- أصول favicon مولدة محليًا ----------
def make_assets():
    from PIL import Image
    gif = io.BytesIO()
    Image.new("RGB", (32, 32), (255, 0, 255)).save(gif, "GIF")
    webp = io.BytesIO()
    Image.new("RGB", (32, 32), (0, 200, 220)).save(
        webp, "WEBP", quality=90)
    webp_lossless = io.BytesIO()
    Image.new("RGBA", (32, 32), (0, 200, 220, 255)).save(
        webp_lossless, "WEBP", lossless=True)
    # VIS2R-09: SVG حي أغنى من rect وحده: تدرج + دائرة
    # + مسار، وكلها داخل صندوق favicon ‏16×16.
    svg = (b'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">'
           b'<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">'
           b'<stop offset="0" stop-color="#00c853"/>'
           b'<stop offset="1" stop-color="#00c853"/></linearGradient></defs>'
           b'<rect width="32" height="32" fill="url(#g)"/>'
           b'<circle cx="16" cy="16" r="7" fill="#ffffff"/>'
           b'<path d="M4 28 L16 20 L28 28 Z" fill="#00c853"/></svg>')
    # S900CR-16: JPEG favicon حي (أصفر صلب).
    jpeg = io.BytesIO()
    Image.new("RGB", (32, 32), (240, 200, 0)).save(
        jpeg, "JPEG", quality=95)
    # CORE-GAPS VIS2FR-10: WebP متحرك أول إطار برتقالي
    # وثانٍ أزرق — المعروض الأول وحده كما تبويب ساكن.
    webp_anim = io.BytesIO()
    Image.new("RGB", (32, 32), (255, 128, 0)).save(
        webp_anim, "WEBP", save_all=True,
        append_images=[Image.new("RGB", (32, 32), (0, 0, 255))],
        duration=500, loop=0, quality=90)
    # CORE-GAPS: SVG بـuse لمجموعة defs + clipPath دائري
    # + currentColor — أخضر مقصوص بدائرة.
    svg_use = (b'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"'
               b' color="#00c853"><defs>'
               b'<clipPath id="c"><circle cx="16" cy="16" r="16"/></clipPath>'
               b'<g id="i"><rect width="32" height="32"'
               b' fill="currentColor" clip-path="url(#c)"/></g></defs>'
               b'<use href="#i"/></svg>')
    return (gif.getvalue(), webp.getvalue(),
            webp_lossless.getvalue(), svg, jpeg.getvalue(),
            webp_anim.getvalue(), svg_use)


GIF, WEBP, WEBP_LL, SVG, JPEG, WEBP_ANIM, SVG_USE = make_assets()
GETS = []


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
        host = self.headers.get("Host", "")
        GETS.append(host + self.path)
        kind = {"gif": (GIF, "image/gif"), "webp": (WEBP, "image/webp"),
                "svg": (SVG, "image/svg+xml"),
                "webpll": (WEBP_LL, "image/webp"),
                "jpeg": (JPEG, "image/jpeg"),
                "webpanim": (WEBP_ANIM, "image/webp"),
                "svguse": (SVG_USE, "image/svg+xml")}
        name = getattr(self.server, "vis2_kind", "gif")
        data, ctype = kind[name]
        if self.path == "/page":
            self._send("<!doctype html><html><head><title>%s site</title>"
                       "<link rel=icon href=/favicon.%s></head>"
                       "<body><h1>%s</h1></body></html>" % (name, name, name),
                       "text/html")
        elif self.path.startswith("/favicon"):
            self._send(data, ctype)
        else:
            self._send("ok", "text/plain")


class Launch:
    def __init__(self, display, profile, args, hold=70):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=profile)
        full = [BIN, "--width=%d" % W, "--height=%d" % H, "--lang=ar",
                "--no-restore", "--profile-dir=" + profile,
                "--hold-seconds=%d" % hold] + args
        self.proc = subprocess.Popen(full, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""
        self.display = display
        self.env = env

    def wait_for(self, needles, timeout=50):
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

    def shot(self, name, settle=4.0):
        time.sleep(settle)
        path = os.path.join(SHOTS, name)
        for _ in range(4):
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error",
                            "-f", "x11grab", "-video_size", "%dx%d" % (W, H),
                            "-i", self.display, "-frames:v", "1", path],
                           env=self.env, check=False)
            if os.path.exists(path) and os.path.getsize(path) > 10000:
                break
            time.sleep(3)
        size = os.path.getsize(path) if os.path.exists(path) else 0
        dims = None
        if size:
            from PIL import Image
            with Image.open(path) as shot_im:
                dims = shot_im.size
        check("shot %s 1280x800" % name,
              size > 10000 and dims == (W, H),
              "bytes=%d dims=%s" % (size, dims))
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
        return self.buf


class Mouse:
    def __init__(self, display):
        import ctypes
        self.ctypes = ctypes
        self.x11 = ctypes.CDLL("libX11.so.6")
        try:
            self.xtst = ctypes.CDLL("libXtst.so.6")
        except OSError as e:  # VIS2FR-11: رسالة نظيفة
            raise RuntimeError(
                "libXtst.so.6 missing (install libxtst6): %s" % e)
        self.x11.XOpenDisplay.restype = ctypes.c_void_p
        self.dpy = self.x11.XOpenDisplay(display.encode())
        if not self.dpy:
            raise RuntimeError("XOpenDisplay failed")

    def move(self, x, y):
        self.xtst.XTestFakeMotionEvent(self.ctypes.c_void_p(self.dpy),
                                       -1, x, y, 0)
        self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)

    def button(self, down):
        self.xtst.XTestFakeButtonEvent(self.ctypes.c_void_p(self.dpy),
                                       1, 1 if down else 0, 0)
        self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)

    def drag(self, x0, y0, x1, y1, steps=16):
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
        time.sleep(0.8)


def pixels(path):
    from PIL import Image
    return Image.open(path).convert("RGB")


def count_color(im, pred, box):
    x0, y0, x1, y1 = box
    n = 0
    px = im.load()
    for y in range(y0, min(y1, im.height)):
        for x in range(x0, min(x1, im.width)):
            if pred(px[x, y]):
                n += 1
    return n


def color_bbox(im, pred, box):
    x0, y0, x1, y1 = box
    pts = [(x, y) for y in range(y0, min(y1, im.height))
           for x in range(x0, min(x1, im.width))
           if pred(im.getpixel((x, y)))]
    if not pts:
        return (0, 0, -1, 0, -1)
    return (len(pts), min(x for x, _ in pts), max(x for x, _ in pts),
            min(y for _, y in pts), max(y for _, y in pts))


def fixture(profile):
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\nbookmarks_bar=false\n")


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    digest = hashlib.sha256(open(BIN, "rb").read()).hexdigest()
    print("BIN", BIN, "sha256", digest, "expect", EXPECT, flush=True)
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE)
    # خادم لكل أصل بمنفذ مستقل على 127.0.0.1 (ربط
    # 127.0.0.2..4 لا يصله خادم مربوط بـ127.0.0.1 وحده).
    servers = {}
    for kind_name in ("gif", "webp", "svg", "webpll", "jpeg",
                      "webpanim", "svguse"):
        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        srv.vis2_kind = kind_name
        servers[kind_name] = srv
        threading.Thread(target=srv.serve_forever, daemon=True).start()
    port = servers["gif"].server_address[1]
    display = None
    xvfb = None
    for n in range(400 + os.getpid() % 150, 700):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", ":%d" % n, "-screen", "0",
                              "%dx%dx24" % (W, H)],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            display, xvfb = ":%d" % n, p
            break
    if not display:
        print("FAIL no Xvfb")
        return 2
    mouse = Mouse(display)
    logs = []
    try:
        # 1) حبة نشط + رقاقة مجموعة + سحب ماوس
        profile = BASE + "/p1"
        fixture(profile)
        app = Launch(display, profile,
                     ["--tabs=4", "--state=tabops", "--url=onyx://newtab"])
        ok = app.wait_for(["WINDOW_SHOWN", "TABOPS_DONE"])
        check("tabops window+group", ok, app.buf[-300:])
        path = app.shot("01-tabs-group-ar.png")
        im = pixels(path)
        # توأم Brave: شريط تبويبات #dee1e6 ارتفاع 40
        # وتولبار أبيض، نشط أبيض، رقاقة مجموعة بلونها
        # الدقيق #5f6368 بحجمها الأصلي 142x40 تقريبًا
        # (SUSPMR-03؛ كانت 103x29 بمقياس 0.72). لون
        # الرقاقة يطابق أيقونات التولبار فالكشف بأطول
        # مقطع متصل في صفوف الشريط وحده لا صندوق اللون
        # في الشريط+التولبار.
        strip = [im.getpixel((x, y)) for y in (7, 22, 38)
                 for x in range(60, 1220, 7)]
        strip_bg = sum(1 for c in strip
                       if c == (0xDE, 0xE1, 0xE6)) / len(strip)
        check("tab strip Brave dee1e6 surface",
              strip_bg > 0.45, "strip_bg=%.3f" % strip_bg)
        def _longest(y, pred):
            best, start = (0, 0), None
            for x in range(W + 1):
                if x < W and pred(im.getpixel((x, y))):
                    if start is None:
                        start = x
                elif start is not None:
                    if x - start > best[0]:
                        best = (x - start, start)
                    start = None
            return best
        active_w, active_x0 = _longest(
            30, lambda c: c == (255, 255, 255))
        active_count = sum(
            1 for _y in range(4, 40)
            for _x in range(active_x0, active_x0 + active_w)
            if im.getpixel((_x, _y)) == (255, 255, 255))
        if EXPECT == "after":
            check("active tab white Brave surface in strip",
                  active_count > 3000 and active_w >= 150,
                  "count=%d x0=%d w=%d" % (active_count, active_x0,
                                           active_w))
        else:
            note("active surface before", (active_count, active_w))
        chip_w, chip_x0 = max(
            (_longest(y, lambda c: c == (0x5F, 0x63, 0x68))
             for y in range(40)), key=lambda t: t[0])
        chip = color_bbox(
            im, lambda c: c == (0x5F, 0x63, 0x68),
            (max(0, chip_x0 - 4), 0, chip_x0 + chip_w + 4, 40))
        plate = count_color(
            im, lambda c: c == (0x34, 0x2A, 0x16),
            (chip[1], 0, chip[2] + 1, 40)) if chip[0] else -1
        if EXPECT == "after":
            check("group chip exact colour behind text, no theme plate",
                  chip[0] > 3000 and plate == 0
                  and chip[2] - chip[1] + 1 >= 130
                  and chip[4] - chip[3] + 1 >= 34,
                  "chip=%s plate=%d" % (chip, plate))
        else:
            note("group chip exact px/plate before", (chip, plate))
        # S900CR-16: نقر رقاقة المجموعة بماوس XTest حقيقي
        # يطوي/يفتح المجموعة (TAB_GROUP_TOGGLED في السجل).
        if chip[0]:
            cx, cy = (chip[1] + chip[2]) // 2, (chip[3] + chip[4]) // 2
            mouse.move(cx, cy); time.sleep(0.4)
            mouse.button(True); time.sleep(0.25)
            mouse.button(False)
            ok = app.wait_for(["TAB_GROUP_TOGGLED"], timeout=20)
        else:
            ok = False
        check("group chip click toggles group (XTest)", ok,
              app.buf[-400:])
        # سحب تبويب بماوس حقيقي RTL يمينًا إلى يسارًا
        mouse.drag(430, 40, 1050, 40)
        ok = app.wait_for(["TAB_MOVED from=3 to=1"],
                          timeout=20)
        check("mouse tab drag reorder (XTest) TAB_MOVED 3->1",
              ok, app.buf[-400:])
        app.shot("02-tabs-after-drag-ar.png", settle=2.0)
        logs.append(app.stop())

        # 2) favicons GIF/WebP/SVG/WebP-lossless: تشغيلة
        # لكل أصل (التبويبات الكسلاء لا تُحمّل عند التفعيل
        # المجدول في هذه البيئة، فالأصل الواحد أصدق).
        for idx, (name, pred) in enumerate([
                ("gif", lambda c: c[0] > 200 and c[1] < 90 and c[2] > 200),
                ("webp", lambda c: c[0] < 20 and c[1] > 180 and c[2] > 200),
                ("svg", lambda c: c[0] < 90 and c[1] > 150 and c[2] < 130),
                ("webpll", lambda c: c[0] < 20 and c[1] > 180 and c[2] > 200),
                ("jpeg", lambda c: c[0] > 220 and 170 < c[1] < 220
                 and c[2] < 40),
                ("webpanim", lambda c: c[0] > 240 and 100 < c[1] < 160
                 and c[2] < 80),
                ("svguse", lambda c: c[0] < 90 and c[1] > 150
                 and c[2] < 130)]):
            profile = BASE + "/fav" + name
            fixture(profile)
            app = Launch(display, profile,
                         ["--tabs=1",
                          "--url=http://127.0.0.1:%d/page" % servers[name].server_address[1]])
            ok = app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
            app.wait_for(["FAVICON_SET"], timeout=20)
            path = app.shot("03-favicons-%s-ar.png" % name, settle=3.0)
            im = pixels(path)
            fbox = color_bbox(im, pred, (0, 0, W, 40))
            if EXPECT == "after":
                # VIS2R-02: صندوق 16×16 بنسبة 1:1 لا
                # شريط 8×16؛ SVG فيه دائرة بيضاء فعدد
                # الأخضر أقل من 256 وصندوقه كامل.
                # بمقياس كروم 0.72 صف سفلي يندمج:
                # 16×15 فعليًا بعدد ~240 (SVG أقل).
                check("%s favicon 16x16 box in tab strip" % name,
                      ok and fbox[0] > 120
                      and fbox[2] - fbox[1] + 1 == 16
                      and fbox[4] - fbox[3] + 1 == 16,
                      "box=%s gets=%s" % (fbox, GETS[-4:]))
            else:
                note("%s favicon box before" % name, fbox)
            logs.append(app.stop())

        # 3) قائمة + Shields + إعدادات + NTP
        for name, args in [
                ("04-menu-ar.png", ["--tabs=3", "--state=menu",
                                    "--url=onyx://newtab"]),
                ("05-shields-ar.png",
                 ["--tabs=1", "--state=shields",
                  "--url=http://127.0.0.1:%d/page" % port]),
                ("06-settings-ar.png", ["--tabs=1",
                                        "--url=onyx://settings"]),
                ("07-ntp-ar.png", ["--tabs=3", "--url=onyx://newtab"])]:
            profile = BASE + "/" + name[:2]
            fixture(profile)
            app = Launch(display, profile, args)
            app.wait_for(["WINDOW_SHOWN"], timeout=50)
            path = app.shot(name, settle=6.0)
            if name.startswith("04"):
                im = pixels(path)
                # آخر صف قائمة (خروج) داخل النافذة: سطح
                # القائمة الفاتح وحبر نصه في أسفل يسار RTL
                # فوق حافة النافذة. (المسند القديم عدّ سطحًا
                # داكنًا فأحمر px=0 وقائمة بيضاء مرسومة
                # كاملة في لقطة 2026-12-21؛ هذا يقيس الصف
                # نفسه لا خلفية الصفحة خلفه.)
                # GAPSR-01: حافة القائمة السفلية تُقاس من
                # البكسل (آخر صف أبيض كثيف) لا صندوق ثابت؛
                # الصف الأخير كامل فوق الحافة وداخل النافذة
                # ولو انتهت القائمة قبل قاع النافذة بهامش.
                panel_bottom = max(
                    y for y in range(100, H)
                    if count_color(im, lambda c: min(c) > 230,
                                   (10, y, 334, y + 1)) > 200)
                bottom_light = count_color(
                    im, lambda c: min(c) > 230,
                    (10, panel_bottom - 40, 334, panel_bottom + 1))
                bottom_ink = count_color(
                    im, lambda c: max(c) < 90,
                    (10, panel_bottom - 40, 334, panel_bottom + 1))
                check("menu bottom row inside window",
                      700 < panel_bottom <= H - 8
                      and bottom_light > 6000 and bottom_ink > 20,  # حبر الصف نفسه لا خلفية الصفحة
                      "bottom=%d light=%d ink=%d"
                      % (panel_bottom, bottom_light, bottom_ink))
            # عنوان تبويب الإعدادات يُفحص في الجلسة بعد الإيقاف.
            logs.append(app.stop())
            if name.startswith("06"):
                sess = os.path.join(profile, "session.txt")
                body = open(sess, encoding="utf-8", errors="replace").read() \
                    if os.path.exists(sess) else ""
                if EXPECT == "after":
                    check("settings tab title arabic in session",
                          "الإعدادات" in body, body[:200])
                else:
                    note("settings session title before", body[:120])
        # S900DR-06: نقر حي بماوس XTest على مفتاح
        # customize الأول (show_clock) لا تنقّل رابط:
        # مركز أول عنقود نص رابط في عمود الروابط من
        # اللقطة نفسها، ثم SETTING_SET وبروفايل محفوظ.
        profile = BASE + "/customize"
        fixture(profile)
        # CORE-CUSTOMIZE: افتراضي Brave للساعة إيقاف؛
        # النقر يثبت الإيقاف من حالة تشغيل صريحة.
        with open(os.path.join(profile, "profile.txt"), "a") as f:
            f.write("show_clock=true\n")
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("08-customize-ar.png", settle=5.0)
        im = pixels(path)
        bands = []
        band = None
        for y in range(120, 380):
            xs = [x for x in range(240, 660)
                  if min(im.getpixel((x, y))) > 180]
            if len(xs) >= 8:
                if band is None:
                    band = [y, y, xs]
                else:
                    band[1] = y
                    band[2].extend(xs)
            elif band is not None:
                bands.append(band)
                band = None
        if band is not None:
            bands.append(band)
        click_ok = False
        click_at = None
        if bands:
            y0, y1, xs = bands[0]
            click_at = (sum(xs) // len(xs), (y0 + y1) // 2)
            mouse.move(*click_at); time.sleep(0.4)
            mouse.button(True); time.sleep(0.25)
            mouse.button(False)
            click_ok = app.wait_for(
                ["SETTING_SET show_clock=false"], timeout=20)
        logs.append(app.stop())
        prof = ""
        prof_path = os.path.join(profile, "profile.txt")
        if os.path.exists(prof_path):
            prof = open(prof_path, encoding="utf-8",
                        errors="replace").read()
        check("customize toggle live click (XTest) persists",
              click_ok and "show_clock=false" in prof,
              "click=%s bands=%s profile=%s" % (
                  click_at,
                  [(b[0], b[1], len(b[2])) for b in bands[:4]],
                  prof[:200]))
    finally:
        xvfb.terminate()
        for srv in servers.values():
            srv.shutdown()
    joined = "\n".join(logs)
    check("zero Check failed / FATAL in host logs",
          "Check failed" not in joined and "FATAL" not in joined)
    print("RESULT %d/%d PASS expect=%s bin=%s" %
          (sum(RESULTS), len(RESULTS), EXPECT, digest))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
