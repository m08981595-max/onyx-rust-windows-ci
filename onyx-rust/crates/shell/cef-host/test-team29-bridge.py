#!/usr/bin/env python3
"""TEAM29 خطوة1: إثبات تفاعل جسر كود عبد الله فعليًا.

نقر/كتابة XTest حقيقية (xtest_shim، أحداث خادم X لا
XSendEvent) على المضيف المحلي Linux/CEF/Xvfb عند
1344x756: كتابة عنوان+Enter، تبديل/إغلاق/فتح تبويب،
أزرار رجوع/تقدم/تحديث/رئيسية/قائمة/حماية/نجمة،
وسيناريو عبد الله: أ→ب→ج، رجوع مرتين، تقدم، تاريخ
مستقل لكل تبويب، وحالة معطّل/مفعّل مقاسة من سطوع
الأيقونة في اللقطة (نسبة لزر التحديث دائم السطوع).

أدلة مستقلة لكل خطوة: سجل المضيف (CHROME_UI_ACTION/
LOAD_END/TAB_CLOSED...) + لون صفحة المحتوى في اللقطة
(صفحات محلية ملوّنة أ..هـ) + عدّ طلبات الخادم المحلي.
لا مثبت، لا رفع، لا جهاز عبد الله.

ONYX_EXPECT_FORWARD=0 لتشغيل خط الأساس قبل إصلاح زر
التقدم (إحداثيات بلا زر تقدم + Alt+Right بديلًا معلنًا).
الافتراضي 1: زر تقدم ظاهر بأسلوب كود عبد الله.
"""
import os, shutil, subprocess, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from xtest_shim import XTestShim, _KEYSYMS  # noqa: E402

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team29"))
EXPECT_FWD = os.environ.get("ONYX_EXPECT_FORWARD", "1") == "1"
BASE = os.path.expanduser("~/.cache/onyx-team29-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team29-shots")
W, H = 1344, 756
RESULTS = []
LOG_LINES = []
LOG_LOCK = threading.Lock()
HITS = {}
HITS_LOCK = threading.Lock()

PAGES = {  # مسار -> (لون RGB مميز, عنوان)
    "/a": ((200, 30, 30), "PAGE-A"),
    "/b": ((30, 180, 30), "PAGE-B"),
    "/c": ((30, 30, 220), "PAGE-C"),
    "/d": ((230, 140, 20), "PAGE-D"),
    "/e": ((160, 30, 200), "PAGE-E"),
}


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:280]) if detail else ""), flush=True)
    return bool(ok)


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        path = self.path.split("?")[0]
        with HITS_LOCK:
            HITS[path] = HITS.get(path, 0) + 1
        if path in PAGES:
            (r, g, b), title = PAGES[path]
            body = ("<!doctype html><title>%s</title>"
                    "<body style='margin:0;background:rgb(%d,%d,%d)'>"
                    "<h1 style='color:#fff;font:60px sans-serif'>%s</h1>"
                    "</body>" % (title, r, g, b, title)).encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_response(404)
            self.send_header("Content-Length", "0")
            self.end_headers()

    def log_message(self, *a):
        pass


def log_text(since=0):
    with LOG_LOCK:
        return "\n".join(LOG_LINES[since:])


def log_mark():
    with LOG_LOCK:
        return len(LOG_LINES)


def wait_log(pattern, timeout=30, since=0):
    end = time.time() + timeout
    while time.time() < end:
        if pattern in log_text(since):
            return True
        time.sleep(0.2)
    return pattern in log_text(since)


def hits(path):
    with HITS_LOCK:
        return HITS.get(path, 0)


# إحداثيات من كود عبد الله نفسه عند 1344 (حساب CSS):
# تولبار y=141، أزرار يمين 56px تنتهي x=1336.
if EXPECT_FWD:  # رئيسية/تحديث/رجوع/تقدم/جانبي
    HOME, RELOAD, BACK, FWD, SIDEBAR = 1106, 1146, 1187, 1227, 1267
else:           # كود عبد الله الأصلي: بلا زر تقدم
    HOME, RELOAD, BACK, FWD, SIDEBAR = 1140, 1196, 1252, None, 1308
MENU, SHIELDS, STAR = 22, 259, 310
TB_Y = 102
OMNIBOX = (695, TB_Y)
TAB_Y = 40
TAB0, TAB1, TAB2 = 1155, 918, 681          # RTL: 0 يمينًا
TAB2_CLOSE = (590, TAB_Y)  # هدف × 32px بعد TEAM29                  # × التبويب الأيسر
PLUS = (192, 35)


class Session:
    def __init__(self, display, xt):
        self.display = display
        self.xt = xt
        self.shot_n = 0

    def shot(self, name):
        self.xt.motion(20, 730)  # إبعاد المؤشر عن hover
        time.sleep(0.35)
        self.shot_n += 1
        path = os.path.join(SHOTS, "%02d-%s.png" % (self.shot_n, name))
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
             "-video_size", "%dx%d" % (W, H), "-i", self.display,
             "-frames:v", "1", path],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return path

    def page_color(self, path):
        from PIL import Image
        import numpy as np
        arr = np.asarray(Image.open(path).convert("RGB"), float)
        return tuple(arr[430:470, 620:720].reshape(-1, 3).mean(axis=0))

    def icon_ratio(self, path, cx):
        """سطوع أيقونة زر تولبار نسبة لزر التحديث."""
        from PIL import Image
        import numpy as np
        arr = np.asarray(Image.open(path).convert("RGB"), float)
        lum = arr.mean(axis=2)

        def top(x):
            box = lum[TB_Y - 17:TB_Y + 17, x - 17:x + 17].ravel()
            return float(np.sort(box)[-40:].mean())
        ref = top(RELOAD)
        return top(cx) / ref if ref else 0.0

    def nav_state(self, name, back_on, fwd_on):
        """حالة رجوع/تقدم من اللقطة: مفعّل≈1.0 معطّل≈0.73."""
        path = self.shot(name)
        br = self.icon_ratio(path, BACK)
        ok = check("back %s @%s" % ("enabled" if back_on else "disabled",
                                    name),
                   (br > 0.88) == back_on, "ratio=%.2f" % br)
        if EXPECT_FWD:
            fr = self.icon_ratio(path, FWD)
            ok &= check("forward %s @%s" %
                        ("enabled" if fwd_on else "disabled", name),
                        (fr > 0.88) == fwd_on, "ratio=%.2f" % fr)
        return path

    def expect_page(self, name, page, timeout=30, since=None):
        """صفحة معروضة فعلًا: لون المحتوى في اللقطة."""
        want = PAGES[page][0]
        end = time.time() + timeout
        got = None
        while time.time() < end:
            path = self.shot(name)
            got = self.page_color(path)
            if all(abs(got[i] - want[i]) < 45 for i in range(3)):
                return check("page %s displayed (%s)" % (page, name),
                             True, "rgb=%s" % (tuple(round(x) for x in got),))
            time.sleep(1.0)
        return check("page %s displayed (%s)" % (page, name), False,
                     "rgb=%s want=%s" % (got, want))

    def press_key(self, name):
        found = self.xt._keycode_for(_KEYSYMS[name])
        if not found:
            raise RuntimeError("no keycode " + name)
        self.xt.key(found[0], True)
        time.sleep(0.09)
        self.xt.key(found[0], False)
        time.sleep(0.3)

    def alt_arrow(self, right=True):
        alt = self.xt._keycode_for(0xFFE9)
        arrow = self.xt._keycode_for(0xFF53 if right else 0xFF51)
        self.xt.key(alt[0], True)
        time.sleep(0.1)
        self.xt.key(arrow[0], True)
        time.sleep(0.09)
        self.xt.key(arrow[0], False)
        self.xt.key(alt[0], False)
        time.sleep(0.5)

    def alt_right(self):
        alt = self.xt._keycode_for(0xFFE9)     # Alt_L
        right = self.xt._keycode_for(0xFF53)   # Right
        self.xt.key(alt[0], True)
        time.sleep(0.1)
        self.xt.key(right[0], True)
        time.sleep(0.09)
        self.xt.key(right[0], False)
        self.xt.key(alt[0], False)
        time.sleep(0.5)

    def type_url(self, url):
        self.xt.click(*OMNIBOX)
        time.sleep(0.4)
        self.xt.type_text(url)
        time.sleep(0.4)
        self.press_key("Return")


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    os.makedirs(SHOTS, exist_ok=True)
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = lambda p: "http://127.0.0.1:%d%s" % (port, p)  # noqa: E731
    print("local pages at", url("/a"), "expect_forward=", EXPECT_FWD)

    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    display = xvfb = None
    for n in range(300 + os.getpid() % 200, 560):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "%dx%dx24" % (W, H)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            display, xvfb = ":%d" % n, p
            break
    if not display:
        print("FAIL no Xvfb")
        return 2
    proc = None
    try:
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
        proc = subprocess.Popen(
            [BIN, "--profile-dir=" + PROFILE, "--no-restore",
             "--width=%d" % W, "--height=%d" % H, "--tabs=3",
             "--url=" + url("/a"), "--hold-seconds=900"],
            cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)

        def reader():
            for line in proc.stdout:
                with LOG_LOCK:
                    LOG_LINES.append(line.rstrip())
        threading.Thread(target=reader, daemon=True).start()

        xt = XTestShim(display)
        s = Session(display, xt)
        print("xtest backend:", xt.backend)

        check("bridge ready (CHROME_UI_ACTION a=ready)",
              wait_log("a=ready", 90))
        check("page A initial load", wait_log("LOAD_END", 60) and
              hits("/a") >= 1, "hits/a=%d" % hits("/a"))
        s.expect_page("initial-a", "/a")
        s.nav_state("at-a", back_on=False, fwd_on=False)
        if not EXPECT_FWD:
            check("forward button present", False,
                  "ABSENT in Abdullah code (baseline defect); "
                  "Alt+Right used as declared fallback")

        # كتابة عنوان + Enter: أ -> ب -> ج
        m = log_mark()
        s.type_url(url("/b"))
        check("type B + Enter -> navigate action",
              wait_log("a=navigate", 20, m))
        check("B loaded", wait_log("LOAD_END tab=0 status=200 " + url("/b"), 30, m),
              "hits/b=%d" % hits("/b"))
        s.expect_page("typed-b", "/b")
        s.nav_state("at-b", back_on=True, fwd_on=False)

        m = log_mark()
        s.type_url(url("/c"))
        check("type C + Enter -> navigate action",
              wait_log("a=navigate", 20, m))
        check("C loaded", wait_log("LOAD_END tab=0 status=200 " + url("/c"), 30, m),
              "hits/c=%d" % hits("/c"))
        s.expect_page("typed-c", "/c")
        s.nav_state("at-c", back_on=True, fwd_on=False)

        # رجوع مرتين: ج -> ب -> أ
        m = log_mark()
        xt.click(BACK, TB_Y)
        check("back click action", wait_log("a=back", 15, m))
        s.expect_page("back-to-b", "/b")
        s.nav_state("back-at-b", back_on=True, fwd_on=True)

        xt.click(BACK, TB_Y)
        s.expect_page("back-to-a", "/a")
        s.nav_state("back-at-a", back_on=False, fwd_on=True)

        # تقدم: أ -> ب (زر، أو Alt+Right في خط الأساس)
        m = log_mark()
        if EXPECT_FWD:
            xt.click(FWD, TB_Y)
            check("forward click action", wait_log("a=forward", 15, m))
        else:
            s.alt_right()
        s.expect_page("forward-to-b", "/b")
        s.nav_state("forward-at-b", back_on=True, fwd_on=True)

        # Alt+سهم وتركيز الكروم عنده (كان ميتًا في الأساس)
        if EXPECT_FWD:
            s.alt_arrow(right=False)
            s.expect_page("alt-left-to-a", "/a")
            s.alt_arrow(right=True)
            s.expect_page("alt-right-to-b", "/b")
            s.nav_state("alt-at-b", back_on=True, fwd_on=True)

        # تحديث: طلب خادم جديد لصفحة ب
        before = hits("/b")
        m = log_mark()
        xt.click(RELOAD, TB_Y)
        check("reload click action", wait_log("a=reload", 15, m))
        end = time.time() + 20
        while hits("/b") <= before and time.time() < end:
            time.sleep(0.3)
        check("reload refetched B", hits("/b") > before,
              "hits/b %d->%d" % (before, hits("/b")))
        s.expect_page("after-reload-b", "/b")

        # نجمة: إضافة للمفضلة
        m = log_mark()
        xt.click(STAR, TB_Y)
        check("star click action", wait_log("a=star", 15, m))
        time.sleep(1.0)
        prof = ""
        for root, _d, files in os.walk(PROFILE):
            for f in files:
                if f.endswith((".txt", ".json")):
                    try:
                        prof += open(os.path.join(root, f),
                                     errors="ignore").read()
                    except OSError:
                        pass
        check("star bookmark persisted in profile",
              ("/b" in prof) or ("BOOKMARK" in log_text(m)),
              log_text(m)[-300:])

        if EXPECT_FWD:
            path = s.shot("star-gold")
            from PIL import Image as _Im
            import numpy as _np
            arr = _np.asarray(_Im.open(path).convert("RGB"), float)
            box = arr[TB_Y-17:TB_Y+17, STAR-17:STAR+17]
            gold = int(((box[:,:,0]>200)&(box[:,:,1]>140)&
                        (box[:,:,2]<110)).sum())
            check("star turns gold when bookmarked", gold > 40,
                  "gold_px=%d" % gold)

        # حماية: لوحة تفتح وتغلق بالنقر نفسه
        m = log_mark()
        xt.click(SHIELDS, TB_Y)
        check("shields click action", wait_log("a=shields", 15, m))
        check("shields panel opened",
              wait_log("SHIELDS_PANEL", 15, m), log_text(m)[-300:])
        s.shot("shields-open")
        xt.click(SHIELDS, TB_Y)
        time.sleep(1.2)
        s.shot("shields-closed")

        # قائمة: تفتح وتغلق
        m = log_mark()
        xt.click(MENU, TB_Y)
        check("menu click action", wait_log("a=menu", 15, m))
        check("app menu opened", wait_log("kind=app", 15, m),
              log_text(m)[-300:])
        s.shot("menu-open")
        xt.click(MENU, TB_Y)
        time.sleep(1.2)
        s.shot("menu-closed")

        # تبديل تبويب: تبويب1 تاريخ مستقل د -> هـ
        m = log_mark()
        xt.click(TAB1, TAB_Y)
        check("tab switch action", wait_log("a=tab", 15, m))
        time.sleep(1.0)
        s.nav_state("tab1-newtab", back_on=False, fwd_on=False)
        s.type_url(url("/d"))
        check("tab1 D loaded", wait_log("LOAD_END tab=1 status=200 " + url("/d"), 30, m),
              "hits/d=%d" % hits("/d"))
        s.expect_page("tab1-d", "/d")
        s.type_url(url("/e"))
        check("tab1 E loaded", wait_log("LOAD_END tab=1 status=200 " + url("/e"), 30, m),
              "hits/e=%d" % hits("/e"))
        s.expect_page("tab1-e", "/e")
        xt.click(BACK, TB_Y)
        s.expect_page("tab1-back-to-d", "/d")
        s.nav_state("tab1-at-d", back_on=True, fwd_on=True)
        if EXPECT_FWD:
            xt.click(FWD, TB_Y)
        else:
            s.alt_right()
        s.expect_page("tab1-forward-to-e", "/e")

        # عودة لتبويب0: تاريخه كما ترك (ب، تقدم لج متاح)
        xt.click(TAB0, TAB_Y)
        time.sleep(1.0)
        s.expect_page("tab0-still-b", "/b")
        s.nav_state("tab0-back-at-b", back_on=True, fwd_on=True)
        if EXPECT_FWD:
            xt.click(FWD, TB_Y)
        else:
            s.alt_right()
        s.expect_page("tab0-forward-to-c", "/c")
        xt.click(BACK, TB_Y)
        s.expect_page("tab0-back-to-b-again", "/b")

        # رئيسية ثم رجوع للصفحة القديمة
        m = log_mark()
        xt.click(HOME, TB_Y)
        check("home click action", wait_log("a=home", 15, m))
        time.sleep(2.0)
        s.shot("home-newtab")
        xt.click(BACK, TB_Y)
        s.expect_page("home-back-to-b", "/b")

        # إغلاق تبويب غير نشط (الأيسر) بـ×
        m = log_mark()
        xt.click(*TAB2_CLOSE)
        check("tab-close action", wait_log("a=tab-close", 15, m))
        check("tab closed count=2", wait_log("TAB_CLOSED count=2", 15, m),
              log_text(m)[-300:])
        s.expect_page("after-close-still-b", "/b")

        # فتح تبويب جديد بـ+ ثم إغلاقه وهو نشط (× عند hover)
        m = log_mark()
        xt.click(*PLUS)
        check("new-tab action", wait_log("a=new-tab", 15, m))
        time.sleep(2.0)
        s.shot("new-tab-opened")
        xt.motion(*TAB2_CLOSE)  # hover يظهر × النشط
        time.sleep(0.6)
        m = log_mark()
        xt.click(*TAB2_CLOSE)
        check("active tab close action", wait_log("a=tab-close", 15, m))
        check("back to 2 tabs", wait_log("TAB_CLOSED count=2", 15, m),
              log_text(m)[-300:])
        time.sleep(1.0)
        s.shot("final")
        check("host still alive at end", proc.poll() is None,
              "rc=%s" % proc.poll())
    finally:
        if proc and proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                proc.kill()
        xvfb.terminate()
        server.shutdown()
        with open(os.path.join(SHOTS, "host-log.txt"), "w") as f:
            f.write(log_text())
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
