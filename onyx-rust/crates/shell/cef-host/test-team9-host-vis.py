#!/usr/bin/env python3
"""TEAM9 إثبات تشغيل: أسطح مضيف تسعة + VIS حية في مضيف stage7.

خادم محلي 127.0.0.1 فقط، Xvfb، سحب ماوس XTest حقيقي،
لقطات في team9-shots/. لا جهاز عبد الله ولا Brave ولا
خدمة خارجية: بوابات NeedsOwnService تُختبر كما هي.
"""
import ctypes
import hashlib
import http.server
import os
import select
import shutil
import subprocess
import sys
import threading
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_STAGE7_BIN", os.path.join(RUN, "onyx-stage7"))
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "team9-shots")
BASE = "/tmp/onyx-team9-%d" % os.getpid()
PORT = 0
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), detail))
    print(("PASS " if ok else "FAIL ") + name + (" " + detail if detail else ""),
          flush=True)


DRM_PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>drm-test</title><link rel=icon href="/favicon.ico"></head>
<body><h1>صفحة DRM وPSST</h1><script>
window.addEventListener('load', function(){
  if (navigator.requestMediaKeySystemAccess) {
    navigator.requestMediaKeySystemAccess('com.widevine.alpha', [{
      initDataTypes:['cenc'],
      videoCapabilities:[{contentType:'video/mp4; codecs="avc1.42E01E"'}]
    }]).then(function(){document.title='drm-ok'},
             function(){document.title='drm-rejected'});
  }
});
</script></body></html>"""

PERM_PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>perm-test</title></head><body><h1>طلب إذن</h1><script>
window.addEventListener('load', function(){
  if (window.Notification) Notification.requestPermission();
});
</script></body></html>"""

PDF_BYTES = b"%PDF-1.4\n1 0 obj<</Type/Catalog>>endobj\ntrailer<</Root 1 0 R>>\n%%EOF\n"
# PNG 1x1 شفاف
PNG_1X1 = bytes.fromhex(
    "89504e470d0a1a0a0000000d4948445200000001000000010806000000"
    "1f15c4890000000a49444154789c6360000000020001e221bc3300000000"
    "49454e44ae426082")


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        routes = {
            "/drm": (DRM_PAGE.encode(), "text/html; charset=utf-8"),
            "/perm": (PERM_PAGE.encode(), "text/html; charset=utf-8"),
            "/doc.pdf": (PDF_BYTES, "application/pdf"),
            "/favicon.ico": (PNG_1X1, "image/png"),
        }
        body, ctype = routes.get(self.path, (b"not found", "text/plain"))
        self.send_response(200 if self.path in routes else 404)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def fixture(profile, with_psst=False, with_blocklist=False):
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\nbookmarks_bar=true\n")
    with open(os.path.join(profile, "bookmarks.txt"), "w") as f:
        f.write("GitHub\thttps://github.com\t\t1\n")
    now = int(time.time())
    with open(os.path.join(profile, "history.txt"), "w") as f:
        f.write("%d\thttps://github.com/brave\tGitHub Brave\n" % now)
    if with_psst:
        with open(os.path.join(profile, "psst-rules.json"), "w") as f:
            f.write('[{"include":["https://127.0.0.1/*"],"name":"r1",'
                    '"user_script":"user.js","policy_script":"policy.js",'
                    '"version":3}]')
        scripts = os.path.join(profile, "psst-component", "scripts", "r1")
        os.makedirs(scripts)
        with open(os.path.join(scripts, "user.js"), "w") as f:
            f.write("window.__onyxPsst=(window.__onyxPsst||0)+1;"
                    "document.title='psst-ran';")
        with open(os.path.join(scripts, "policy.js"), "w") as f:
            f.write("window.__onyxPsstPolicy=1;")
    if with_blocklist:
        ext_dir = os.path.join(BASE, "ext-fixture")
        os.makedirs(ext_dir, exist_ok=True)
        with open(os.path.join(ext_dir, "manifest.json"), "w") as f:
            f.write('{"manifest_version":3,"name":"Team9 Fixture",'
                    '"version":"1.0","permissions":["tabs"]}')
        canonical = os.path.realpath(ext_dir)
        digest = hashlib.sha256(canonical.encode()).digest()[:16]
        ext_id = "".join(chr(ord("a") + (b >> 4)) + chr(ord("a") + (b & 15))
                         for b in digest)
        with open(os.path.join(profile, "extensions.txt"), "w") as f:
            f.write("%s\t1\t\n" % ext_dir)
        with open(os.path.join(profile, "extension-blocklist.txt"), "w") as f:
            f.write(ext_id + "\n")
        return ext_id
    return None


class Launch:
    def __init__(self, display, profile, args, width=1280, height=800):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_IGNORE_CERT_ERRORS="1",
                   ONYX_PROFILE_DIR=profile,
                   ONYX_PRIVATE_TMP_ROOT=BASE + "-priv")
        os.makedirs(BASE + "-priv", exist_ok=True)
        os.chmod(BASE + "-priv", 0o700)
        full = [BIN, "--width=%d" % width, "--height=%d" % height,
                "--lang=ar", "--no-restore",
                "--profile-dir=" + profile, "--hold-seconds=60"] + args
        self.proc = subprocess.Popen(full, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""
        self.display = display
        self.env = env

    def wait_for(self, needles, timeout=45):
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

    def shot(self, name, width=1280, height=800, settle=5.0):
        time.sleep(settle)
        path = os.path.join(SHOTS, name)
        size = 0
        for _ in range(4):
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error",
                            "-f", "x11grab",
                            "-video_size", "%dx%d" % (width, height),
                            "-i", self.display, "-frames:v", "1", path],
                           env=self.env, check=False)
            size = os.path.getsize(path) if os.path.exists(path) else 0
            if size > 8000:
                break
            time.sleep(3)
        check("shot " + name, size > 8000, "bytes=%d" % size)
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


# ماوس XTest حقيقي: python-xlib إن غابت libXtst.
class Mouse:
    def __init__(self, display):
        for cand in ("/tmp/pylibs",):
            if cand not in sys.path and os.path.isdir(cand):
                sys.path.insert(0, cand)
        from Xlib import X, display as xdisplay
        from Xlib.ext import xtest
        self.X = X
        self.xtest = xtest
        self.dpy = xdisplay.Display(display)

    def move(self, x, y):
        self.xtest.fake_input(self.dpy, self.X.MotionNotify, x=x, y=y)
        self.dpy.sync()

    def button(self, down):
        self.xtest.fake_input(
            self.dpy,
            self.X.ButtonPress if down else self.X.ButtonRelease,
            detail=1)
        self.dpy.sync()

    def drag(self, x0, y0, x1, y1, steps=14):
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
        time.sleep(0.6)

    def click(self, x, y):
        self.move(x, y)
        time.sleep(0.3)
        self.button(True)
        time.sleep(0.2)
        self.button(False)
        time.sleep(0.5)


def main():
    global PORT
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    PORT = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    # PSST https وحده بتصميمه: خادم محلي بشهادة ذاتية.
    cert = os.path.join(BASE, "cert.pem")
    key = os.path.join(BASE, "key.pem")
    subprocess.run(
        ["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
         "-keyout", key, "-out", cert, "-days", "1",
         "-subj", "/CN=127.0.0.1",
         "-addext", "subjectAltName=IP:127.0.0.1"],
        check=True, capture_output=True)
    import ssl
    tls = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(cert, key)
    tls.socket = ctx.wrap_socket(tls.socket, server_side=True)
    tls_port = tls.server_address[1]
    threading.Thread(target=tls.serve_forever, daemon=True).start()
    display = ":%d" % (170 + os.getpid() % 25)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1920x900x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    mouse = Mouse(display)
    try:
        # 1) صفحة الأسطح بحالة إثبات + حبة نشط.
        profile = BASE + "/p1"
        fixture(profile)
        app = Launch(display, profile,
                     ["--tabs=4", "--state=hostsurfaces",
                      "--url=onyx://newtab"])
        ok = app.wait_for(["WINDOW_SHOWN", "HOST_SURFACE drm",
                           "action=show-opt-in-prompt",
                           "HOST_SURFACE threat",
                           "action=unknown-never-safe",
                           "HOST_SURFACE wallet",
                           "action=show-wallet-prompt",
                           "HOST_SURFACE pdf",
                           "component-schedule"])
        check("host surfaces events via FFI", ok)
        app.shot("01-host-surfaces-ar.png")
        app.stop()

        # 2) DRM حقيقي من صفحة + PSST منفذ + معاينة PDF.
        profile = BASE + "/p2"
        fixture(profile, with_psst=True)
        app = Launch(display, profile,
                     ["--url=https://127.0.0.1:%d/drm" % tls_port,
                      "--navigate-after=9|http://127.0.0.1:%d/doc.pdf" % PORT])
        ok = app.wait_for(["DRM_PROMPT_PENDING", "PSST_EXECUTED steps=1"],
                          timeout=50)
        check("real DRM page event + PSST executed in page", ok,
              "" if ok else app.buf[-800:])
        ok = app.wait_for(["PDF_PREVIEW_SHOWN"], timeout=30)
        check("pdf navigation preview", ok)
        app.shot("02-pdf-preview-ar.png")
        app.stop()

        # 3) سحب تبويب بالماوس + قائمة + اقتراحات.
        profile = BASE + "/p3"
        fixture(profile)
        app = Launch(display, profile,
                     ["--tabs=4", "--state=tabs", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"])
        time.sleep(3)
        app.shot("03-tabs-pill-ar.png")
        # RTL: التبويبات يمينًا؛ اسحب أقصى يمين يسارًا
        # عبر مركزين. إحداثيات من لقطة 1280x800.
        mouse.drag(1120, 20, 620, 20)
        ok = app.wait_for(["TAB_DRAG_PRESS", "TAB_DRAG_START",
                           "TAB_DRAG_DROP", "TAB_MOVED"], timeout=20)
        check("mouse tab drag reorder", ok,
              "" if ok else app.buf[-800:])
        app.shot("04-tabs-after-drag-ar.png")
        app.stop()

        app = Launch(display, profile,
                     ["--state=menu", "--url=onyx://newtab"])
        ok = app.wait_for(["MENU_FIT", "scroll=0"])
        check("app menu fit at 800", ok)
        app.shot("05-menu-ar.png")
        app.stop()

        app = Launch(display, profile,
                     ["--state=suggestions", "--url=onyx://newtab"])
        ok = app.wait_for("OMNIBOX_SUGGESTIONS")
        check("normal suggestions", ok and "private=0" in app.buf)
        app.shot("06-suggestions-ar.png")
        app.stop()

        # 4) اقتراحات خاصة بنيوية + prefs خاصة.
        app = Launch(display, profile,
                     ["--private", "--state=suggestions",
                      "--url=onyx://newtab"])
        ok = app.wait_for("OMNIBOX_SUGGESTIONS")
        check("private suggestions structural", ok and "private=1" in app.buf)
        app.shot("07-suggestions-private-ar.png")
        app.stop()

        app = Launch(display, profile,
                     ["--private", "--state=privatepref",
                      "--url=onyx://newtab"])
        ok = app.wait_for(["private-pref action=persist-applied",
                           "private-pref action=session-only"])
        check("private pref persist vs session", ok,
              "" if ok else app.buf[-800:])
        app.stop()
        with open(os.path.join(profile, "profile.txt")) as f:
            profile_text = f.read()
        check("persistent private pref written to normal profile",
              "brave.tabs.vertical_tabs_enabled=true" in profile_text)

        # 5) قائمة إضافات خبيثة محلية تعطل فعلًا.
        profile = BASE + "/p5"
        ext_id = fixture(profile, with_blocklist=True)
        app = Launch(display, profile,
                     ["--url=onyx://extensions",
                      "--navigate-after=10|onyx://extensions"])
        ok = app.wait_for(["blocklist action=swept",
                           "disabled=" + ext_id])
        check("extension blocklist sweep disables", ok,
              "" if ok else app.buf[-800:])
        time.sleep(12)  # إعادة تحميل الصفحة بعد المسح
        app.shot("08-extensions-blocklist-ar.png")
        app.stop()
        with open(os.path.join(profile, "extensions.txt")) as f:
            ext_text = f.read()
        check("extension disabled written to disk",
              "\t0\t" in ext_text, ext_text.strip())

        # 6) عمر إذن: سماح حتى إغلاق الصفحة من النافذة.
        profile = BASE + "/p6"
        fixture(profile)
        app = Launch(display, profile,
                     ["--url=http://127.0.0.1:%d/perm" % PORT])
        ok = app.wait_for("PERMISSION_PROMPT_SHOWN", timeout=50)
        check("permission prompt shown", ok)
        app.shot("09-permission-lifetime-ar.png")
        # زر «سماح حتى إغلاق الصفحة» ثالث أزرار النافذة.
        mouse.click(640, 282)
        ok = app.wait_for(["permission-grant action=granted",
                           "PERMISSION_PROMPT_ANSWER 4"], timeout=20)
        check("permission lifetime grant", ok,
              "" if ok else app.buf[-800:])
        app.stop()

        # 6ب) لوحة Shields في الخاصة لا تعرض إعدادات
        # موقع العادية (معطّلة/Allow في البروفايل).
        profile = BASE + "/p6b"
        fixture(profile)
        with open(os.path.join(profile, "profile.txt"), "a") as f:
            f.write("site=127.0.0.1;false;2;2;2;0;0;false;0;true\n")
        app = Launch(display, profile,
                     ["--private", "--state=shields",
                      "--url=http://127.0.0.1:%d/drm" % PORT])
        ok = app.wait_for("SHIELDS_PANEL")
        check("shields panel private defaults", ok)
        app.shot("11-shields-private-ar.png")
        app.stop()

        # 7) عرض شريط عنوان عريض بسقف 1080.
        profile = BASE + "/p7"
        fixture(profile)
        app = Launch(display, profile,
                     ["--tabs=3", "--url=onyx://newtab"],
                     width=1920, height=800)
        ok = app.wait_for(["LOCATION_BAR_LAYOUT width=1080"])
        check("location bar caps at 1080 wide", ok,
              "" if ok else app.buf[-500:])
        app.shot("10-tabs-wide-1920-ar.png", width=1920, settle=8.0)
        app.stop()
    finally:
        xvfb.terminate()
        server.shutdown()
    failed = [r for r in RESULTS if not r[1]]
    print("TEAM9_RUNTIME %d/%d passed" % (len(RESULTS) - len(failed),
                                          len(RESULTS)))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
