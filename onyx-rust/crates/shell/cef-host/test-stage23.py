#!/usr/bin/env python3
"""إثبات مرحلتي 2 و3 محليًا: صفحة حقيقية + Shields + لقطات.

يشغّل مضيف CEF تحت Xvfb ببروفايل معزول وخادم HTTP محلي،
ويلتقط لقطات 1280x800 في stage23-shots/ ويطبع سجل المضيف
وسجل ترويسات الخادم (GPC/كوكيز). لا قياس جنب Brave هنا.
"""
import http.server
import os
import shutil
import subprocess
import sys
import threading
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.path.join(RUN, "onyx-stage23")
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "stage23-shots")
PORT = 18765
HEADERS_LOG = []

PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>Shields test page</title>
<style>body{font-family:sans-serif;background:#111;color:#eee;margin:40px}
.ad-banner{background:red;color:#fff;padding:20px;font-size:22px}</style></head>
<body><h1>ONYX Shields test</h1>
<div class="ad-banner">AD BANNER (should be hidden)</div>
<p id="result">running...</p>
<script src="/allowed.js"></script>
<script src="/ads/banner.js"></script>
<script src="http://localhost:%d/tracker.js"></script>
<script>
fetch('http://localhost:%d/set-cookie', {credentials:'include', mode:'no-cors'})
 .then(function(){ var i=new Image();
   i.src='http://localhost:%d/echo.png'; document.body.appendChild(i); });
setTimeout(function(){
  var ad=document.querySelector('.ad-banner');
  document.getElementById('result').textContent =
    'allowed=' + (window.__allowed?'yes':'no') +
    ' bannerScript=' + (window.__banner?'loaded':'blocked') +
    ' tracker=' + (window.__tracker?'loaded':'blocked') +
    ' adBannerDisplay=' + getComputedStyle(ad).display +
    ' gpc=' + (navigator.globalPrivacyControl===true?'yes':'no') +
    ' scriptlet=' + (window.onyxAdBlocked===true?'yes':'no') +
    ' injected=' + (window.__onyx_shields_injected?'yes':'no') +
    ' selectors=' + (window.__onyx_selectors||'none') +
    ' scriptletName=' + (window.__onyx_scriptlet||'none');
}, 1500);
</script></body></html>""" % (PORT, PORT, PORT)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        HEADERS_LOG.append(
            (self.path, self.headers.get("Sec-GPC"),
             self.headers.get("Cookie")))
        body, ctype, extra = b"", "text/html; charset=utf-8", []
        if self.path == "/":
            body = PAGE.encode()
        elif self.path == "/allowed.js":
            body, ctype = b"window.__allowed=true;", "text/javascript"
        elif self.path == "/ads/banner.js":
            body, ctype = b"window.__banner=true;", "text/javascript"
        elif self.path == "/tracker.js":
            body, ctype = b"window.__tracker=true;", "text/javascript"
        elif self.path == "/set-cookie":
            extra = [("Set-Cookie",
                      "track=1; SameSite=None; Secure; Path=/"),
                     ("Access-Control-Allow-Origin",
                      "http://127.0.0.1:%d" % PORT),
                     ("Access-Control-Allow-Credentials", "true")]
            body = b"ok"
        elif self.path == "/echo.png":
            body, ctype = b"", "image/png"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        for k, v in extra:
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)


def run_host(display, args, shot=None, hold=7):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    if shot:
        time.sleep(hold - 2)
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
             "-video_size", "1280x800", "-i", display, "-frames:v", "1",
             os.path.join(SHOTS, shot)], env=env, check=False)
    try:
        out, _ = proc.communicate(timeout=hold + 20)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def main():
    os.makedirs(SHOTS, exist_ok=True)
    profile = "/tmp/onyx-stage23-profile"
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "filters.txt"), "w") as f:
        f.write("||localhost/tracker.js^$third-party\n"
                "127.0.0.1##+js(set-constant, onyxAdBlocked, true)\n")
    server = http.server.ThreadingHTTPServer(("0.0.0.0", PORT), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (80 + os.getpid() % 10)
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1)
    base = ["--width=1280", "--height=800", "--profile-dir=" + profile,
            "--lang=ar"]
    try:
        cases = [
            ("01-ntp-ar.png", base + ["--state=ntp", "--hold-seconds=12"]),
            ("02-settings-ar.png",
             base + ["--url=onyx://settings", "--hold-seconds=12"]),
            ("03-shields-test.png",
             base + ["--url=http://127.0.0.1:%d/" % PORT,
                     "--hold-seconds=12"]),
            ("04-shields-panel.png",
             base + ["--url=http://127.0.0.1:%d/" % PORT,
                     "--state=shields", "--hold-seconds=12"]),
            ("05-https-upgrade.png",
             base + ["--url=http://upgrade-test.example.com/",
                     "--hold-seconds=12"]),
        ]
        for shot, args in cases:
            code, out = run_host(display, args, shot,
                                 hold=12)
            print("=== %s exit=%d" % (shot, code))
            for line in out.splitlines():
                if any(k in line for k in
                       ("PROFILE", "BLOCKED", "COOKIE", "HTTPS_UPGRADE",
                        "LOAD_END", "SHIELDS_PANEL", "SETTING", "EXIT")):
                    print(line)
        print("=== server headers (path, Sec-GPC, Cookie)")
        for row in HEADERS_LOG:
            print(row)
        print("=== profile.txt")
        with open(os.path.join(profile, "profile.txt")) as f:
            print(f.read())
    finally:
        xvfb.terminate()
        server.shutdown()


if __name__ == "__main__":
    sys.exit(main())
