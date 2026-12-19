#!/usr/bin/env python3
"""فحص تفاضلي دائم لمضيف stage6: عزل طلبات العادية/الخاصة
وredirect/removeparam في المضيف الحي (TEAM10-ADBLOCK-HOST).

أصله فحص TEAM9 التفاضلي 7/7 الذي لم يُحفظ في الشجرة
(عيب إثبات وثّقته مراجعة TEAM9)؛ هذا الملف يحفظه
ويوسّعه: بروفايل عادية مزروع بفلاتر مخصصة و
`gpc_enabled=false`، وخادم HTTP محلي يسجّل ما وصله
فعلًا، وتشغيلان Xvfb (عادية ثم `--private`)، وثالث
لتنقّل رئيسي removeparam. الحكم من طلبات الخادم
وسجل المضيف، لا من ادعاء الواجهة.

الاستعمال:
  ONYX_STAGE6_BIN=~/.cache/cef-spike-work/run/onyx-team10-stage6 \
      python3 test-stage6-adblock-differential.py
الافتراضي `onyx-stage6` في مجلد تشغيل CEF. خروج 0 =
كل الفحوص PASS. لا جهاز عبد الله ولا Brave هنا؛
مستوى الإثبات محلي Linux CEF/Xvfb عند Muse.
"""
import http.server
import os
import shutil
import subprocess
import sys
import threading
import time
import urllib.parse

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get(
    "ONYX_STAGE6_BIN",
    os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage6")),
)
BASE = os.path.expanduser("~/.cache/onyx-team10-differential-%d" % os.getpid())
# إقلاع CEF تحت حمل فرق متوازية قد يتجاوز 15 ثانية قبل
# أول مورد فرعي (مثبت في أول تشغيل TEAM10)؛ مهلة سخية
# افتراضيًا وتُقصّر بالبيئة عند هدوء الجهاز.
HOLD = int(os.environ.get("ONYX_DIFF_HOLD", "20"))
PROFILE = os.path.join(BASE, "profile")
HITS = []  # (path_with_query, sec_gpc_header_or_None)
LOCK = threading.Lock()

FILTERS = """\
/custom-blocked*
/redir-script*$redirect=noop.js
/redir-pixel*$redirect=1x1.gif
/redir-unknown*$redirect=no-such-thing.js
/landing*$removeparam=utm_*
/landing*$removeparam=fbclid
/landing-page*$removeparam=utm_*
"""

PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>adblock differential</title></head><body><h1>diff</h1>
<script>
function beacon(p){ fetch(p).catch(function(){}); }
var s1=document.createElement('script'); s1.src='/custom-blocked.js';
s1.onload=function(){beacon('/beacon-custom-loaded')};
s1.onerror=function(){beacon('/beacon-custom-error')};
document.head.appendChild(s1);
var s2=document.createElement('script'); s2.src='/redir-script.js';
s2.onload=function(){beacon('/beacon-redir-onload')};
s2.onerror=function(){beacon('/beacon-redir-onerror')};
document.head.appendChild(s2);
var s3=document.createElement('script'); s3.src='/redir-unknown.js';
s3.onload=function(){beacon('/beacon-unknown-onload')};
s3.onerror=function(){beacon('/beacon-unknown-onerror')};
document.head.appendChild(s3);
var s4=document.createElement('script'); s4.src='/blocked-tracker.js';
s4.onload=function(){beacon('/beacon-tracker-loaded')};
s4.onerror=function(){beacon('/beacon-tracker-error')};
document.head.appendChild(s4);
var img=new Image();
img.onload=function(){beacon('/beacon-pixel-onload')};
img.onerror=function(){beacon('/beacon-pixel-onerror')};
img.src='/redir-pixel.gif';
fetch('/landing?utm_source=x&keep=1&fbclid=y').catch(function(){});
fetch('/echo-gpc').catch(function(){});
</script></body></html>"""

LANDING_PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>landing</title></head><body><h1>landing</h1></body></html>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        with LOCK:
            HITS.append((self.path, self.headers.get("Sec-GPC")))
        path = urllib.parse.urlparse(self.path).path
        if path == "/page":
            body, ctype = PAGE.encode(), "text/html; charset=utf-8"
        elif path == "/landing-page":
            body, ctype = LANDING_PAGE.encode(), "text/html; charset=utf-8"
        elif path.endswith(".js"):
            # سكربت حقيقي من الخادم: وصوله يعني لا حجب/لا redirect.
            body, ctype = b"fetch('/beacon-real-script');", "application/javascript"
        elif path.endswith(".gif"):
            body, ctype = b"GIF89a", "image/gif"
        else:
            body, ctype = b"ok", "text/plain"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def hit_paths():
    with LOCK:
        return [p for p, _ in HITS]


def clear_hits():
    with LOCK:
        HITS.clear()


def gpc_for(path):
    with LOCK:
        return [g for p, g in HITS if urllib.parse.urlparse(p).path == path]


def run_host(display, args, hold=7):
    env = dict(
        os.environ,
        ONYX_ALLOW_NO_SANDBOX="1",
        DISPLAY=display,
        ONYX_PROFILE_DIR=PROFILE,
    )
    proc = subprocess.Popen(
        [BIN] + args,
        cwd=RUN,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    try:
        out, _ = proc.communicate(timeout=hold + 60)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out or ""


CHECKS = []


def check(name, ok, detail=""):
    CHECKS.append(ok)
    print("%s %s%s" % ("PASS" if ok else "FAIL", name,
                       (" :: " + detail) if detail and not ok else ""))


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "filters.txt"), "w") as f:
        f.write(FILTERS)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("gpc_enabled=false\n")

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    page = "http://127.0.0.1:%d/page" % port

    display = ":%d" % (190 + os.getpid() % 20)
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        # --- عادية: فلاترها وGPC مطفأ عندها ---
        clear_hits()
        rc, out = run_host(display, [
            "--profile-dir=" + PROFILE, "--url=" + page,
            "--hold-seconds=%d" % HOLD, "--no-restore"], hold=HOLD)
        paths = hit_paths()
        check("normal exit 0", rc == 0, "rc=%r" % rc)
        check("normal custom-blocked never reaches server",
              "/custom-blocked.js" not in paths, repr(paths))
        check("normal redirect script served locally (onload, no server hit)",
              "/beacon-redir-onload" in paths
              and "/redir-script.js" not in paths, repr(paths))
        check("normal redirect pixel served locally (onload, no server hit)",
              "/beacon-pixel-onload" in paths
              and "/redir-pixel.gif" not in paths, repr(paths))
        check("normal unknown redirect cancelled (onerror, no server hit)",
              "/beacon-unknown-onerror" in paths
              and "/redir-unknown.js" not in paths, repr(paths))
        check("normal bundled tracker blocked",
              "/blocked-tracker.js" not in paths, repr(paths))
        check("normal removeparam strips utm_*/fbclid, keeps rest",
              "/landing?keep=1" in paths, repr(paths))
        check("normal no Sec-GPC (profile gpc_enabled=false)",
              gpc_for("/echo-gpc") == [None], repr(gpc_for("/echo-gpc")))
        check("normal host log redirect+removeparam",
              "REDIRECT_RESOURCE" in out and "REMOVEPARAM" in out
              and "REDIRECT_RESOURCE_UNKNOWN" in out)

        # --- خاصة: فلاتر العادية لا تتسرب، GPC افتراضيها ---
        clear_hits()
        rc, out = run_host(display, [
            "--private", "--profile-dir=" + PROFILE, "--url=" + page,
            "--hold-seconds=%d" % HOLD, "--no-restore"], hold=HOLD)
        paths = hit_paths()
        check("private exit 0", rc == 0, "rc=%r" % rc)
        check("private custom-blocked reaches server (no filter leak)",
              "/custom-blocked.js" in paths, repr(paths))
        check("private redirect rule does not leak (real script fetched)",
              "/redir-script.js" in paths, repr(paths))
        check("private removeparam does not leak (params intact)",
              "/landing?utm_source=x&keep=1&fbclid=y" in paths, repr(paths))
        check("private bundled tracker still blocked",
              "/blocked-tracker.js" not in paths, repr(paths))
        check("private Sec-GPC default on",
              gpc_for("/echo-gpc") == ["1"], repr(gpc_for("/echo-gpc")))

        # --- تنقّل رئيسي: removeparam على document ---
        clear_hits()
        landing = ("http://127.0.0.1:%d/landing-page?utm_source=x&keep=1"
                   % port)
        rc, out = run_host(display, [
            "--profile-dir=" + PROFILE, "--url=" + landing,
            "--hold-seconds=%d" % HOLD, "--no-restore"], hold=HOLD)
        paths = hit_paths()
        check("main-frame exit 0", rc == 0, "rc=%r" % rc)
        check("main-frame removeparam strips utm_* on navigation",
              "/landing-page?keep=1" in paths, repr(paths))
    finally:
        xvfb.terminate()
        server.shutdown()
        shutil.rmtree(BASE, ignore_errors=True)

    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    sys.exit(main())
