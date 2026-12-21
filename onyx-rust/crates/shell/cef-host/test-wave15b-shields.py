#!/usr/bin/env python3
"""إثبات حي WAVE15B: ربط Shields الناقص في مضيف stage7.

1) صفحة محلية 127.0.0.1 + طرف ثالث localhost:
   - Set-Cookie طرف ثالث (tracker) تُسقَط بفلتر Rust
     على ترويسات ردّ CEF فلا تعود في طلب لاحق،
     وكوكي CHIPS ‏Partitioned+Secure تمرّ وتعود،
     وكوكي الطرف الأول تبقى.
   - سكربت إعلان محجوب بقاعدة مستخدم، وعدّادات
     لوحة Shields (إعلانات/سكربتات/كوكيز) في سجل
     SHIELDS_PANEL_DATA، ولقطة لوحة + نقر صف
     التفاصيل ولقطة عرض التفاصيل.
   - farbling: بصمة Canvas ثابتة داخل الجلسة
     (صفحتان) ومختلفة بين جلستي متصفح (token جلسة
     من المضيف لا صفري).
2) اختياري --youtube: YouTube حقيقي بلا فلاتر
   مخصصة، حجب نقاط إعلان في السجل + لقطة.
   لا ادعاء إلغاء كامل.

الاستعمال:
  ONYX_BIN=~/.cache/cef-spike-work/run/onyx-wave15b-stage7 \
      python3 test-wave15b-shields.py [--youtube]
مستوى الإثبات: محلي Linux CEF/Xvfb عند Muse فقط.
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
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-wave15b-stage7"))
BASE = os.path.expanduser("~/.cache/onyx-wave15b-%d" % os.getpid())
SHOTS = os.path.join(HERE, "wave15b-shots")
W, H = 1344, 756
HITS = []          # (path, cookie_header)
LOCK = threading.Lock()
CHECKS = []


def check(name, ok, detail=""):
    CHECKS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:600]) if detail and not ok else ""),
          flush=True)


GIF = bytes.fromhex(
    "47494638396101000100800000000000ffffff21f9040100000000"
    "2c00000000010001000002024401003b")


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype="text/html", cookies=()):
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        for c in cookies:
            self.send_header("Set-Cookie", c)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        port = self.server.server_address[1]
        with LOCK:
            HITS.append((self.path, self.headers.get("Cookie", "")))
        if self.path in ("/page", "/page2"):
            body = f"""<!doctype html><html><head><meta charset=utf-8>
<title>wave15b</title></head><body><h1>shields page</h1>
<img src="http://localhost:{port}/pixel.gif">
<img src="/own.gif">
<script src="http://localhost:{port}/ads.js"></script>
<script>
function beacon(p){{ fetch(p).catch(function(){{}}); }}
function canvasHash(){{
  var c=document.createElement('canvas'); c.width=200; c.height=60;
  var x=c.getContext('2d');
  x.fillStyle='#336699'; x.fillRect(0,0,200,60);
  x.fillStyle='#ffcc00'; x.font='20px sans-serif';
  x.fillText('onyx farbling',10,35);
  var d=x.getImageData(0,0,200,60).data, h=0;
  for(var i=0;i<d.length;i++) h=(Math.imul(h,31)+d[i])|0;
  return (h>>>0).toString(16);
}}
window.addEventListener('load', function(){{
  setTimeout(function(){{
    beacon('/beacon-farbling-' + (window.__onyx_farbling||'none') +
           '-' + canvasHash());
    var i=new Image(); i.src='http://localhost:{port}/check.gif';
    var j=new Image(); j.src='/own-check.gif';
    setTimeout(function(){{ beacon('/beacon-done'); }}, 700);
  }}, 500);
}});
</script></body></html>""".encode()
            self._send(body)
        elif self.path == "/pixel.gif":
            self._send(GIF, "image/gif", cookies=[
                "tracker=abc; Domain=localhost; Path=/",
                "chips=1; Secure; Partitioned; SameSite=None; Path=/",
            ])
        elif self.path == "/own.gif":
            self._send(GIF, "image/gif",
                       cookies=["own=1; Path=/"])
        elif self.path == "/ads.js":
            self._send(b"window.__ads_loaded=1;", "text/javascript")
        elif self.path.endswith(".gif"):
            self._send(GIF, "image/gif")
        else:
            self._send(b"ok", "text/plain")


def start_xvfb():
    for n in range(320 + os.getpid() % 180, 560):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            # موجة 16: -nolock لأن /tmp المشترك ممتلئ
            # ببناءات متوازية فلا يُكتب ملف قفل X.
            ["Xvfb", disp, "-nolock", "-screen", "0",
             "%dx%dx24" % (W, H)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def shot(display, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
         "-video_size", "%dx%d" % (W, H), "-i", display,
         "-frames:v", "1", path],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=30)


def run_host(display, profile, args, hold, actions=()):
    """actions: [(delay_s, fn)] أثناء التشغيل (لقطات/نقر)."""
    # موجة 16: /tmp المشترك يمتلئ ببناءات متوازية
    # فيخنق CEF؛ TMPDIR داخل BASE على قرص المنزل.
    tmpdir = os.path.join(BASE, "tmp")
    os.makedirs(tmpdir, exist_ok=True)
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
               ONYX_PROFILE_DIR=profile, TMPDIR=tmpdir,
               ONYX_COOKIE_DEBUG="1")
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    start = time.time()
    pending = sorted(actions)
    while proc.poll() is None:
        elapsed = time.time() - start
        while pending and elapsed >= pending[0][0]:
            pending.pop(0)[1]()
        if elapsed > hold + 60:
            proc.kill()
            break
        time.sleep(0.2)
    out = proc.stdout.read() or ""
    return proc.returncode, out


def make_profile(name, filters=None):
    profile = os.path.join(BASE, name)
    os.makedirs(profile, exist_ok=True)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("gpc_enabled=false\n")
    if filters is not None:
        with open(os.path.join(profile, "filters.txt"), "w") as f:
            f.write(filters)
    return profile


def farbling_hashes():
    with LOCK:
        hits = [p for p, _ in HITS]
    return [p.rsplit("-", 1)[-1] for p in hits
            if p.startswith("/beacon-farbling-balanced-")]


def main():
    youtube = "--youtube" in sys.argv
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(SHOTS, exist_ok=True)
    # موجة 16: لقطة قديمة لا تُحسب نجاحًا.
    for stale in ("panel.png", "panel-details.png", "youtube.png"):
        try:
            os.remove(os.path.join(SHOTS, stale))
        except OSError:
            pass
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    try:
        sys.path.insert(0, HERE)
        from xtest_shim import make_xtest
        profile = make_profile("profile", "||localhost/ads.js^\n")
        # جلسة 1: صفحة + لوحة + تفاصيل بالنقر.
        rc, out = run_host(
            display, profile,
            ["--profile-dir=" + profile,
             "--url=http://127.0.0.1:%d/page" % port,
             "--state=shields", "--no-restore",
             "--width=%d" % W, "--height=%d" % H,
             "--hold-seconds=52"],
            hold=52,
            actions=[
                (30, lambda: shot(display,
                                  os.path.join(SHOTS, "panel.png"))),
                # صف التفاصيل: ذيل اللوحة (x=12 RTL،
                # y=86 ارتفاع 569، الصف الأخير 46).
                (36, lambda: make_xtest(display).click(202, 632)),
                (44, lambda: shot(display,
                                  os.path.join(SHOTS, "panel-details.png"))),
            ])
        with open(os.path.join(SHOTS, "session1.log"), "w") as f:
            f.write(out)
        check("session1 exit 0", rc == 0, rc)
        with LOCK:
            hits = list(HITS)
        paths = [p for p, _ in hits]
        print("HITS session1:", [(p, c) for p, c in hits], flush=True)
        check("page beacons done", "/beacon-done" in paths, paths)
        check("ads.js blocked in host log",
              any("BLOCKED" in ln and "ads.js" in ln
                  for ln in out.splitlines()),
              [ln for ln in out.splitlines() if "BLOCKED" in ln][-5:])
        check("tracker Set-Cookie dropped by filter",
              "COOKIE_BLOCKED_SAVE" in out and "name=tracker" in out,
              [ln for ln in out.splitlines() if "COOKIE" in ln][-6:])
        check("CHIPS partitioned cookie kept",
              "COOKIE_KEPT_PARTITIONED" in out and "name=chips" in out,
              [ln for ln in out.splitlines() if "COOKIE" in ln][-6:])
        check_cookie = next((c for p, c in hits if p == "/check.gif"), None)
        check("tracker cookie absent on later third-party request",
              check_cookie is not None and "tracker=" not in check_cookie,
              repr(check_cookie))
        check("CHIPS cookie sent back in same partition",
              check_cookie is not None and "chips=1" in check_cookie,
              repr(check_cookie))
        own_cookie = next((c for p, c in hits if p == "/own-check.gif"),
                          None)
        check("first-party cookie kept and sent",
              own_cookie is not None and "own=1" in own_cookie,
              repr(own_cookie))
        m = re.findall(
            r"SHIELDS_PANEL_DATA site=127\.0\.0\.1 ads=(\d+) scripts=(\d+) "
            r"fingerprinting=(\d+) cookies=(\d+) https=(\d+) entries=(\d+)",
            out)
        check("panel data logged with counters", bool(m),
              [ln for ln in out.splitlines()
               if "SHIELDS_PANEL" in ln][-4:])
        if m:
            ads, scripts, _fp, cookies, _https, entries = map(int, m[-1])
            check("panel counters: script+cookies counted",
                  scripts >= 1 and cookies >= 1 and entries >= 2,
                  m[-1])
        check("panel screenshot", os.path.exists(
            os.path.join(SHOTS, "panel.png")))
        check("panel details screenshot after click", os.path.exists(
            os.path.join(SHOTS, "panel-details.png")))
        check("details view logged after click",
              "details=1" in out,
              [ln for ln in out.splitlines()
               if "SHIELDS_PANEL_DATA" in ln][-3:])
        hashes1 = farbling_hashes()
        check("farbling balanced injected with canvas hash",
              len(hashes1) >= 1, hashes1)

        # جلسة 2 بنفس البروفايل: token جديد فبصمة مختلفة.
        with LOCK:
            HITS.clear()
        rc, out2 = run_host(
            display, profile,
            ["--profile-dir=" + profile,
             "--url=http://127.0.0.1:%d/page2" % port,
             "--no-restore", "--width=%d" % W, "--height=%d" % H,
             "--hold-seconds=20"],
            hold=20)
        check("session2 exit 0", rc == 0, rc)
        hashes2 = farbling_hashes()
        check("farbling hash differs across browser sessions",
              bool(hashes1 and hashes2 and hashes1[0] != hashes2[0]),
              (hashes1, hashes2))

        if youtube:
            yt_profile = make_profile("yt-profile")
            rc, out = run_host(
                display, yt_profile,
                ["--profile-dir=" + yt_profile,
                 "--url=https://www.youtube.com/watch?v=dQw4w9WgXcQ"
                 "&autoplay=1&mute=1",
                 "--no-restore", "--width=%d" % W, "--height=%d" % H,
                 "--hold-seconds=70",
                 "--ignore-certificate-errors",
                 "--autoplay-policy=no-user-gesture-required"],
                hold=70,
                actions=[(52, lambda: shot(
                    display, os.path.join(SHOTS, "youtube.png")))])
            with open(os.path.join(SHOTS, "youtube.log"), "w") as f:
                f.write(out)
            blocked = [ln for ln in out.splitlines() if "BLOCKED" in ln]
            print("YT blocked lines (%d):" % len(blocked))
            for ln in blocked[:20]:
                print("  " + ln[:200])
            check("youtube exit 0", rc == 0, rc)
            check("youtube screenshot captured", os.path.exists(
                os.path.join(SHOTS, "youtube.png")))
            # لا PASS/FAIL على عدد نقاط الإعلان: قد لا
            # يُقدَّم إعلان لهذه الجلسة؛ الحكم في الوثيقة.
    finally:
        xvfb.terminate()
        server.shutdown()
        shutil.rmtree(BASE, ignore_errors=True)
    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    sys.exit(main())
