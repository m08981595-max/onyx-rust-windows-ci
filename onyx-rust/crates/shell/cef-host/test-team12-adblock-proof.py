#!/usr/bin/env python3
"""إثبات حي TEAM12 لمنع الإعلانات/Shields في مضيف stage6.

صفحة واقعية محلية آمنة (محتوى + أصول شرعية + إعلانات/
متعقبات/تجميل/scriptlets) وخادم HTTP محلي يسجّل ما وصله،
وخادم DNS محلي يجيب CNAME مموّهًا لمتعقب مدمج. الحكم من
طلبات الخادم وbeacons الصفحة وسجل المضيف، لا من الواجهة.

يغطي: حجب شبكي مخصص/مدمج، أصول شرعية لا تنكسر، cosmetic
(ومحدد فاسد لا يقتل الباقي)، procedural has-text،
set-constant منقّط وقيمة []، redirect محلي، removeparam
المدمج على التنقل وحده (الفرعي سليم)، فك CNAME حي عبر
ONYX_CNAME_NAMESERVER، وعدّ سطور BLOCKED في السجل.

الاستعمال:
  ONYX_STAGE6_BIN=~/.cache/cef-spike-work/run/onyx-team12-stage6 \
      python3 test-team12-adblock-proof.py
مستوى الإثبات: محلي Linux CEF/Xvfb عند Muse فقط؛ لا جهاز
ولا Brave جنبًا لجنب ولا ادعاء توأم.
"""
import http.server
import os
import shutil
import socket
import struct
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
BASE = os.path.expanduser("~/.cache/onyx-team12-adblock-%d" % os.getpid())
HOLD = int(os.environ.get("ONYX_DIFF_HOLD", "20"))
PROFILE = os.path.join(BASE, "profile")
HITS = []
LOCK = threading.Lock()
DNS_QUERIES = []

FILTERS = """\
/custom-blocked*
/redir-script*$redirect=noop.js
##.ad-box
##.broken..selector
##.promo:has-text(Sponsored)
##+js(set-constant, adConfig.enabled, false)
##+js(set-constant, googletag.cmd, [])
"""

# صفحة خبر واقعية مصغرة: محتوى وأصول شرعية وإعلانات.
PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>news</title><link rel=stylesheet href="/assets/style.css"></head>
<body><article id=content><h1>Headline</h1><p>Real article text.</p>
<img src="/img/logo.png" alt=logo></article>
<div class="ad-box">BUY NOW</div>
<div class="promo">Sponsored deal</div>
<div class="promo" id="promo-real">Editorial pick</div>
<script src="/assets/app.js"></script>
<script>
function beacon(p){ fetch(p).catch(function(){}); }
function load(src, tag){
  var s=document.createElement('script'); s.src=src;
  s.onload=function(){beacon('/beacon-'+tag+'-onload')};
  s.onerror=function(){beacon('/beacon-'+tag+'-onerror')};
  document.head.appendChild(s);
}
load('/custom-blocked.js','custom');
load('/blocked-tracker.js','tracker');
load('/ads/banner.js','banner');
load('/redir-script.js','redir');
load('http://metrics.example.test/track.js','cloaked');
fetch('/api/data?utm_source=keepme&keep=1').catch(function(){});
window.addEventListener('load', function(){
  setTimeout(function(){
    var ad=document.querySelector('.ad-box');
    var promo=document.querySelector('.promo');
    var real=document.getElementById('promo-real');
    var content=document.getElementById('content');
    beacon('/beacon-cosmetic-ad-' +
      (getComputedStyle(ad).display==='none'?'hidden':'visible'));
    beacon('/beacon-procedural-promo-' +
      (getComputedStyle(promo).display==='none'?'hidden':'visible'));
    beacon('/beacon-procedural-real-' +
      (getComputedStyle(real).display==='none'?'hidden':'visible'));
    beacon('/beacon-content-' +
      (getComputedStyle(content).display==='none'?'hidden':'visible'));
    beacon('/beacon-scriptlet-dotted-' +
      (window.adConfig && window.adConfig.enabled===false?'ok':'bad'));
    beacon('/beacon-scriptlet-array-' +
      (window.googletag && Array.isArray(window.googletag.cmd)?'ok':'bad'));
  }, 300);
});
</script></body></html>"""

LANDING = "<!doctype html><html><body><h1>landing</h1></body></html>"


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        with LOCK:
            HITS.append(self.path)
        path = urllib.parse.urlparse(self.path).path
        if path == "/page":
            body, ctype = PAGE.encode(), "text/html; charset=utf-8"
        elif path == "/landing-page":
            body, ctype = LANDING.encode(), "text/html; charset=utf-8"
        elif path.endswith(".js"):
            body, ctype = b"window.__realScript=true;", "application/javascript"
        elif path.endswith(".css"):
            body, ctype = b"body{color:#111}", "text/css"
        elif path.endswith(".png"):
            body, ctype = b"\x89PNG\r\n\x1a\n", "image/png"
        else:
            body, ctype = b"ok", "text/plain"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def hit_paths():
    with LOCK:
        return list(HITS)


def clear_hits():
    with LOCK:
        HITS.clear()


# --- خادم DNS محلي: CNAME واحد مموّه لمتعقب مدمج ---
def dns_name(data, off):
    labels = []
    while True:
        ln = data[off]
        off += 1
        if ln == 0:
            break
        labels.append(data[off:off + ln].decode("ascii", "replace"))
        off += ln
    return ".".join(labels), off


def encode_name(name):
    out = b""
    for label in name.split("."):
        out += bytes([len(label)]) + label.encode()
    return out + b"\x00"


CNAME_MAP = {"metrics.example.test": "x.doubleclick.net"}


def dns_server(sock):
    while True:
        try:
            data, addr = sock.recvfrom(2048)
        except OSError:
            return
        if len(data) < 12:
            continue
        tid, _flags, qd = struct.unpack(">HHH", data[:6])
        try:
            qname, off = dns_name(data, 12)
            qtype, _qclass = struct.unpack(">HH", data[off:off + 4])
        except Exception:
            continue
        with LOCK:
            DNS_QUERIES.append(qname)
        question = data[12:off + 4]
        answers = b""
        ancount = 0
        target = CNAME_MAP.get(qname.lower())
        if target and qtype in (1, 5, 28):
            answers = (b"\xc0\x0c" + struct.pack(">HHIH", 5, 1, 60,
                                                 len(encode_name(target)))
                       + encode_name(target))
            ancount = 1
        header = struct.pack(">HHHHHH", tid, 0x8180, qd, ancount, 0, 0)
        packet = header + question + answers
        try:
            sock.sendto(packet, addr)
        except PermissionError:
            # بيئة Muse تحظر UDP sendto غير المتصل؛ الرد
            # بمقبس متصل مربوط بنفس المنفذ (SO_REUSEADDR)
            # يصل لحلّال Rust المتصل كما ثبت عمليًا.
            reply = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            reply.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            reply.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
            reply.bind(("127.0.0.1", sock.getsockname()[1]))
            reply.connect(addr)
            reply.send(packet)
            reply.close()


def run_host(display, args, extra_env=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1",
               DISPLAY=display, ONYX_PROFILE_DIR=PROFILE)
    if extra_env:
        env.update(extra_env)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    try:
        out, _ = proc.communicate(timeout=HOLD + 60)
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

    dns_sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    dns_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    dns_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
    dns_sock.bind(("127.0.0.1", 0))
    dns_port = dns_sock.getsockname()[1]
    threading.Thread(target=dns_server, args=(dns_sock,),
                     daemon=True).start()

    display = ":%d" % (210 + os.getpid() % 20)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        clear_hits()
        rc, out = run_host(
            display,
            ["--profile-dir=" + PROFILE,
             "--url=http://127.0.0.1:%d/page" % port,
             "--hold-seconds=%d" % HOLD, "--no-restore"],
            {"ONYX_CNAME_NAMESERVER": "127.0.0.1:%d" % dns_port})
        paths = hit_paths()
        check("exit 0", rc == 0, "rc=%r" % rc)
        # أصول شرعية لا تنكسر
        for asset in ("/assets/app.js", "/assets/style.css",
                      "/img/logo.png"):
            check("legit asset loads " + asset, asset in paths, repr(paths))
        check("subresource utm kept (removeparam is document-only)",
              "/api/data?utm_source=keepme&keep=1" in paths, repr(paths))
        # حجب شبكي
        check("custom-blocked never reaches server",
              "/custom-blocked.js" not in paths
              and "/beacon-custom-onerror" in paths, repr(paths))
        check("bundled tracker path blocked",
              "/blocked-tracker.js" not in paths, repr(paths))
        check("first-party /ads/banner script blocked (standard)",
              "/ads/banner.js" not in paths, repr(paths))
        check("redirect script served locally",
              "/beacon-redir-onload" in paths
              and "/redir-script.js" not in paths, repr(paths))
        # CNAME حي: المموّه يُحجب بقاعدة الكنسي المدمجة
        check("local DNS asked for cloaked host",
              "metrics.example.test" in DNS_QUERIES, repr(DNS_QUERIES))
        check("cloaked tracker blocked via CNAME uncloak",
              "metrics.example.test" in out and "BLOCKED" in out,
              out[-2000:])
        # cosmetic/procedural/scriptlets من beacons الصفحة نفسها
        check("cosmetic hides ad-box despite invalid selector in list",
              "/beacon-cosmetic-ad-hidden" in paths, repr(paths))
        check("procedural has-text hides sponsored promo",
              "/beacon-procedural-promo-hidden" in paths, repr(paths))
        check("procedural leaves editorial promo visible",
              "/beacon-procedural-real-visible" in paths, repr(paths))
        check("content stays visible (no breakage)",
              "/beacon-content-visible" in paths, repr(paths))
        check("set-constant dotted path applied",
              "/beacon-scriptlet-dotted-ok" in paths, repr(paths))
        check("set-constant [] is a real array",
              "/beacon-scriptlet-array-ok" in paths, repr(paths))
        # عدّادات: سطور BLOCKED/REDIRECT في سجل المضيف
        blocked_lines = [ln for ln in out.splitlines()
                         if "BLOCKED" in ln and "DUP" not in ln]
        check("host log counts >=4 blocked decisions",
              len(blocked_lines) >= 4, repr(blocked_lines))
        check("exit blocked_total counter >=5 (incl. redirect)",
              any("blocked_total=" in ln
                  and int(ln.rsplit("blocked_total=", 1)[1].split()[0]) >= 5
                  for ln in out.splitlines()), out[-500:])

        # تنقل رئيسي: removeparam المدمج بلا فلتر مخصص
        clear_hits()
        landing = ("http://127.0.0.1:%d/landing-page"
                   "?utm_source=x&fbclid=y&gclid=z&keep=1" % port)
        rc, out = run_host(
            display,
            ["--profile-dir=" + PROFILE, "--url=" + landing,
             "--hold-seconds=%d" % HOLD, "--no-restore"])
        paths = hit_paths()
        check("navigation exit 0", rc == 0, "rc=%r" % rc)
        check("bundled removeparam strips tracking on navigation",
              "/landing-page?keep=1" in paths, repr(paths))
    finally:
        xvfb.terminate()
        server.shutdown()
        dns_sock.close()
        shutil.rmtree(BASE, ignore_errors=True)

    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    sys.exit(main())
