#!/usr/bin/env python3
"""CORE-NTP-FRECENCY: بلاطات الأكثر زيارة حية XTest/CEF
ببروفايل مزروع وخوادم محلية لكل موقع: ترتيب ظاهر
(سجل ترتيب + لقطة)، نقر بلاطة، حجب/استعادة، مفضلة
يدوية محفوظة، إطفاء الاختصارات، عزل private قراءةً
وكتابةً، هجوم S23-01، وقيمة وضع فاسدة. Linux/CEF/
Xvfb محليًا فقط؛ لا جهاز عبد الله ولا تثبيت/نشر.

FRECENCY_EXPECT=before: لقطة وغياب frecency على
الثنائي قبل التنفيذ. after (افتراضي): إلزام كامل.
"""
import hashlib
import http.server
import os
import select
import shutil
import subprocess
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-frecency"))
EXPECT = os.environ.get("FRECENCY_EXPECT", "after")
SHOTS = os.path.join(HERE, "frecency-shots", EXPECT)
BASE = "/tmp/onyx-frecency-%d" % os.getpid()
W, H = 1280, 800
RESULTS = []
HITS = {}


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:400]) if detail else ""), flush=True)


class Launch:
    def __init__(self, display, profile, args, hold=90):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=profile,
                   ONYX_PRIVATE_TMP_ROOT=BASE + "/privroot")
        full = [BIN, "--width=%d" % W, "--height=%d" % H, "--lang=ar",
                "--no-restore", "--profile-dir=" + profile,
                "--hold-seconds=%d" % hold] + args
        self.proc = subprocess.Popen(full, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""
        self.display = display
        self.env = env

    def wait_for(self, needles, timeout=40):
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

    def shot(self, name, settle=3.5):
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
            with Image.open(path) as im:
                dims = im.size
        check("shot %s 1280x800" % name, size > 10000 and dims == (W, H),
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
        self.xtst = ctypes.CDLL("libXtst.so.6")
        self.x11.XOpenDisplay.restype = ctypes.c_void_p
        self.dpy = self.x11.XOpenDisplay(display.encode())
        if not self.dpy:
            raise RuntimeError("XOpenDisplay failed")

    def click(self, x, y):
        self.xtst.XTestFakeMotionEvent(self.ctypes.c_void_p(self.dpy),
                                       -1, int(x), int(y), 0)
        self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)
        time.sleep(0.35)
        self.xtst.XTestFakeButtonEvent(self.ctypes.c_void_p(self.dpy),
                                       1, 1, 0)
        self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)
        time.sleep(0.25)
        self.xtst.XTestFakeButtonEvent(self.ctypes.c_void_p(self.dpy),
                                       1, 0, 0)
        self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)
        time.sleep(0.6)


def tile_clusters(path):
    """عناقيد دوائر البلاطات البيضاء في شريط الشبكة."""
    from PIL import Image
    im = Image.open(path).convert("RGB")
    cols = []
    for x in range(150, 1130):
        n = sum(1 for y in range(205, 300) if min(im.getpixel((x, y))) > 235)
        cols.append((x, n))
    clusters = []
    start = None
    for x, n in cols:
        if n >= 18 and start is None:
            start = x
        elif n < 18 and start is not None:
            if x - start >= 24:
                clusters.append((start, x - 1))
            start = None
    if start is not None and 1130 - start >= 24:
        clusters.append((start, 1129))
    return clusters


def link_bands(path):
    from PIL import Image
    im = Image.open(path).convert("RGB")
    bands = []
    band = None
    for y in range(110, 760):
        xs = [x for x in range(180, 700)
              if min(im.getpixel((x, y))) > 170]
        if len(xs) >= 4:
            if band is None:
                band = [y, y, set(xs)]
            else:
                band[1] = y
                band[2].update(xs)
        elif band is not None:
            if band[1] - band[0] >= 4:
                bands.append(band)
            band = None
    if band is not None and band[1] - band[0] >= 4:
        bands.append(band)
    out = []
    for y0, y1, xs in bands:
        clusters = []
        start = prev = None
        for x in sorted(xs):
            if start is None:
                start = prev = x
            elif x - prev > 14:
                clusters.append((start, prev))
                start = x
            prev = x
        if start is not None:
            clusters.append((start, prev))
        out.append(((y0 + y1) // 2, clusters))
    return out


def make_server(name, body=None):
    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            HITS[name] = HITS.get(name, 0) + 1
            data = (body or ("<!doctype html><title>%s</title>"
                             "<h1>%s</h1>" % (name, name))).encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, srv.server_address[1]


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    digest = hashlib.sha256(open(BIN, "rb").read()).hexdigest()
    print("BIN", BIN, "sha256", digest, "expect", EXPECT, flush=True)
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE + "/privroot")
    os.chmod(BASE + "/privroot", 0o700)

    servers = {}
    ports = {}
    for name in ["freq", "once", "zzz", "aaa", "hidden", "mine", "priv"]:
        servers[name], ports[name] = make_server(name)
    attack_body = (
        "<!doctype html><title>attack</title><body><h1>attack</h1>"
        "<a id=a href=\"onyx://customize?set=shortcuts_mode:favorites\">x</a>"
        "<iframe src=\"onyx://newtab?action=tile-block&url="
        "http://127.0.0.1:%d/\"></iframe>"
        "<script>setTimeout(function(){"
        "try{fetch('onyx://customize?set=show_shortcuts:false')}catch(e){}"
        "try{window.open('onyx://customize?set=shortcuts_mode:favorites')}"
        "catch(e){}document.getElementById('a').click();},800);"
        "</script></body>" % ports["freq"])
    servers["attack"], ports["attack"] = make_server("attack", attack_body)

    def url(name):
        return "http://127.0.0.1:%d/" % ports[name]

    now = int(time.time())
    day = 86400
    hist = []
    for _ in range(5):
        hist.append("%d\t%s\tFreqSite" % (now - 6 * day, url("freq")))
    hist.append("%d\t%s\tOnceSite" % (now, url("once")))
    hist.append("%d\t%s\tZzzSite" % (now - 2 * day, url("zzz")))
    hist.append("%d\t%s\tAaaSite" % (now - 3 * day, url("aaa")))
    for _ in range(10):
        hist.append("%d\t%s\tHiddenSite" % (now, url("hidden")))
    hist.append("%d\thttps://user:pass@evil.example/\tEvil" % now)
    hist.append("%d\tonyx://settings\tInternal" % now)
    hist.append("%d\tjavascript:alert(1)\tDanger" % now)
    hist.append("corrupt-line-no-tabs")
    history_text = "\n".join(hist) + "\n"

    profile = BASE + "/p1"

    def fixture(mode_line="shortcuts_mode=frecency\n", show="true"):
        shutil.rmtree(profile, ignore_errors=True)
        os.makedirs(profile)
        with open(os.path.join(profile, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=ar\nsearch_engine=duckduckgo\n"
                    "bookmarks_bar=false\nshow_shortcuts=%s\n%s"
                    "shortcut=MineSite\t%s\n"
                    "blocked_shortcut=%s\n"
                    % (show, mode_line, url("mine"), url("hidden")))
        with open(os.path.join(profile, "history.txt"), "w") as f:
            f.write(history_text)

    def prof_text():
        p = os.path.join(profile, "profile.txt")
        return open(p, encoding="utf-8", errors="replace").read() \
            if os.path.exists(p) else ""

    def hist_text():
        p = os.path.join(profile, "history.txt")
        return open(p, encoding="utf-8", errors="replace").read() \
            if os.path.exists(p) else ""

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
    order_needle = "NTP_FRECENCY_TILES count=4"
    try:
        fixture()
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("01-ntp-frecency.png", settle=5.0)
        clusters = tile_clusters(path)
        if EXPECT == "before":
            check("before: no frecency tiles log",
                  "NTP_FRECENCY_TILES" not in app.buf, app.buf[-300:])
            check("before: manual tiles only (clusters>=1)",
                  len(clusters) >= 1, clusters)
            logs.append(app.stop())
            joined = "\n".join(logs)
            check("zero Check failed / FATAL",
                  "Check failed" not in joined and "FATAL" not in joined)
            print("RESULT %d/%d PASS expect=%s bin=%s" %
                  (sum(RESULTS), len(RESULTS), EXPECT, digest))
            return 0 if all(RESULTS) else 1

        # ترتيب ظاهر: freq(5×70) ثم once(100) ثم zzz/aaa(70، الأحدث أولًا)
        ok = app.wait_for([order_needle], timeout=20)
        line = ""
        for ln in app.buf.splitlines():
            if "NTP_FRECENCY_TILES" in ln:
                line = ln
        seq = [str(ports[n]) for n in ["freq", "once", "zzz", "aaa"]]
        pos = [line.find(":" + p) for p in seq]
        check("frecency order freq>once>zzz>aaa, hidden/userinfo/"
              "internal excluded",
              ok and all(x >= 0 for x in pos) and pos == sorted(pos)
              and str(ports["hidden"]) not in line
              and "evil.example" not in line, line)
        check("four tiles visible in grid", len(clusters) == 4, clusters)

        # نقر البلاطة الأولى (يمين RTL) يفتح موقع freq فعلًا
        before_hits = HITS.get("freq", 0)
        if clusters:
            x0, x1 = clusters[-1]
            mouse.click((x0 + x1) // 2, 250)
            deadline = time.time() + 20
            while time.time() < deadline and \
                    HITS.get("freq", 0) <= before_hits:
                time.sleep(0.5)
        app.shot("02-tile-clicked.png", settle=2.0)
        check("click first tile loads freq site",
              HITS.get("freq", 0) > before_hits, HITS)
        logs.append(app.stop())

        # حجب بلاطة once: تختفي، التاريخ والمفضلة لا يُمسان
        fixture()
        hist_before = hist_text()
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://newtab?action=tile-block&url=" +
                      url("once").replace(":", "%3A").replace("/", "%2F")])
        ok = app.wait_for(["NTP_TILE_BLOCKED"], timeout=50)
        logs.append(app.stop())
        # التاريخ قد يُقصّ منه الفاسد/userinfo عند التحميل
        # (سلوك قائم)؛ الحجب نفسه لا يحذف زيارات once.
        check("tile-block logged + persisted, visits/manual kept",
              ok and ("blocked_shortcut=" + url("once")) in prof_text()
              and hist_text().count(url("once")) ==
              hist_before.count(url("once"))
              and "evil.example" not in hist_text()
              and "shortcut=MineSite" in prof_text(), prof_text()[:400])
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        ok = app.wait_for(["NTP_FRECENCY_TILES count=3"], timeout=50)
        path = app.shot("03-after-block.png", settle=4.0)
        lines = [ln for ln in app.buf.splitlines()
                 if "NTP_FRECENCY_TILES" in ln]
        check("blocked tile gone (3 tiles)",
              ok and len(tile_clusters(path)) == 3,
              (tile_clusters(path), lines))
        logs.append(app.stop())

        # استعادة الحجب من فعل التخصيص: مسح الحجب كله
        # (ClearBlockedUrls) فيعود hidden المزروع أيضًا = 5
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://newtab?action=tile-restore-blocked"])
        ok = app.wait_for(["NTP_TILES_RESTORED"], timeout=50)
        logs.append(app.stop())
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        ok = ok and app.wait_for(
            ["NTP_FRECENCY_TILES count=5"], timeout=50)
        check("restore blocked brings tiles back (incl. hidden)", ok,
              [ln for ln in app.buf.splitlines()
               if "NTP_FRECENCY_TILES" in ln])
        logs.append(app.stop())

        # وضع المفضلة من صفحة التخصيص بنقر حقيقي
        # (يمين RTL=مفضلة)
        fixture()
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("04-customize-mode.png", settle=5.0)
        bands = link_bands(path)
        # صف المصدر أول صف اختيارات بعنقودين (صفوف
        # المفاتيح عنقود واحد؛ «تالية» قد لا تظهر حبرًا)
        mode_band = next((b for b in bands if len(b[1]) >= 2), None)
        ok = mode_band is not None
        if ok:
            y, cl = mode_band
            cl = sorted(cl)
            x = (cl[-1][0] + cl[-1][1]) // 2
            mouse.click(x, y)
            ok = app.wait_for(
                ["SETTING_SET shortcuts_mode=favorites"], timeout=20)
        check("customize click favorites mode", ok, bands[:6])
        logs.append(app.stop())
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("05-ntp-favorites.png", settle=5.0)
        clusters = tile_clusters(path)
        check("favorites: manual tile + add, no frecency log",
              "NTP_FRECENCY_TILES" not in app.buf
              and len(clusters) >= 2, clusters)
        before_hits = HITS.get("mine", 0)
        if clusters:
            x0, x1 = clusters[-1]
            mouse.click((x0 + x1) // 2, 250)
            deadline = time.time() + 20
            while time.time() < deadline and \
                    HITS.get("mine", 0) <= before_hits:
                time.sleep(0.5)
        check("click manual tile loads mine site",
              HITS.get("mine", 0) > before_hits, HITS)
        logs.append(app.stop())

        # هجرة حية: مفضلة محفوظة بلا مفتاح وضع
        fixture(mode_line="")
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("06-ntp-migrated.png", settle=5.0)
        check("legacy profile keeps manual tiles (migration)",
              "NTP_FRECENCY_TILES" not in app.buf
              and len(tile_clusters(path)) >= 2, tile_clusters(path))
        logs.append(app.stop())

        # إطفاء الاختصارات يخفي البلاطات
        fixture(show="false")
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("07-ntp-shortcuts-off.png", settle=5.0)
        check("show_shortcuts=false hides tiles",
              "NTP_FRECENCY_TILES" not in app.buf
              and len(tile_clusters(path)) == 0, tile_clusters(path))
        logs.append(app.stop())

        # private: لا يرى بلاطات العادي ولا يلوث تاريخه/بروفايله
        fixture()
        prof_before, hist_before = prof_text(), hist_text()
        app = Launch(display, profile,
                     ["--tabs=1", "--private", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("08-ntp-private.png", settle=5.0)
        check("private sees no normal tiles/history",
              "NTP_FRECENCY_TILES" not in app.buf
              and len(tile_clusters(path)) == 0, tile_clusters(path))
        logs.append(app.stop())
        app = Launch(display, profile,
                     ["--tabs=1", "--private", "--url=" + url("priv")])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        time.sleep(2)
        logs.append(app.stop())
        check("private visit does not pollute history/profile",
              hist_text() == hist_before
              and str(ports["priv"]) not in hist_text()
              and prof_text() == prof_before)
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        ok = app.wait_for([order_needle], timeout=50)
        check("normal frecency intact after private", ok,
              [ln for ln in app.buf.splitlines()
               if "NTP_FRECENCY_TILES" in ln])
        logs.append(app.stop())

        # قيمة وضع فاسدة مرفوضة والبروفايل ثابت حرفيًا
        prof_before = prof_text()
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://customize?set=shortcuts_mode:banana"])
        ok = app.wait_for(
            ["SETTING_REJECTED shortcuts_mode=banana"], timeout=50)
        logs.append(app.stop())
        check("invalid mode rejected, profile unchanged",
              ok and prof_text() == prof_before)

        # S23-01: ويب محلي لا يبدل الوضع ولا يحجب بلاطة
        app = Launch(display, profile,
                     ["--tabs=1", "--url=" + url("attack")])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        time.sleep(4)
        app.shot("09-s23-attack.png", settle=1.0)
        blocked = ("INTERNAL_BLOCKED_FROM_WEB" in app.buf or
                   "INTERNAL_POPUP_BLOCKED" in app.buf)
        logs.append(app.stop())
        check("S23-01 web cannot change mode/block tiles",
              blocked and prof_text() == prof_before,
              "blocked=%s" % blocked)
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
