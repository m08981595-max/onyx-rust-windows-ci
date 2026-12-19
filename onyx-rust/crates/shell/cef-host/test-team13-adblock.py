#!/usr/bin/env python3
"""TEAM13-ADBLOCK إثبات حي محلي في stage7.

object/embed PDF بقاعدة $object (حسم شبكي DevTools
Fetch + مالك الإطار DOM، وsetter العارض للديناميكي)
وwebsocket بقاعدة $websocket (حارس عارض قبل سكربتات
الصفحة بقرار Rust متزامن؛ CEF لا يسلّم المصافحة
لأي آلية شبكية عنده، مقاس في TEAM13-ADBLOCK-AR).
الحكم من طلبات خادم محلي يسجّل ما وصله ومن beacons
الصفحة: المحجوب لا يصل، والشرعي (object/iframe/ping
بلا قاعدة مطابقة، ws بمصافحة كاملة ورسالة) يعمل،
وShields مطفأة للموقع تمرّر الكل، والخاصة تسجّل
مصنعها ولا تكسر الشرعي. محلي Linux/CEF/Xvfb فقط.
"""
import base64
import hashlib
import http.server
import os
import shutil
import subprocess
import sys
import threading
import time
import urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team13-adblock"))
BASE = os.path.expanduser("~/.cache/onyx-team13-adblock-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
HITS = []
LOCK = threading.Lock()
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def make_pdf():
    objects = [(1, b"<< /Type /Catalog /Pages 2 0 R >>"),
               (2, b"<< /Type /Pages /Kids [4 0 R] /Count 1 >>"),
               (3, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")]
    stream = b"BT /F1 28 Tf 72 720 Td (ONYX RUST PDF team13) Tj ET"
    objects.append((4, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
                       b"/Resources << /Font << /F1 3 0 R >> >> /Contents 5 0 R >>"))
    objects.append((5, b"<< /Length %d >>\nstream\n" % len(stream) + stream +
                       b"\nendstream"))
    out = bytearray(b"%PDF-1.4\n")
    offsets = {}
    for num, body in objects:
        offsets[num] = len(out)
        out += b"%d 0 obj\n" % num + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 6\n0000000000 65535 f \n"
    for num in range(1, 6):
        out += b"%010d 00000 n \n" % offsets[num]
    out += (b"trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % xref)
    return bytes(out)


PDF = make_pdf()
PAGE = """<!doctype html><html><head><meta charset=utf-8><title>t13</title></head>
<body><h1>team13</h1>
<a id=pinglink href="#landing" ping="/ping-track">go</a>
<object data="/object-track.pdf" type="application/pdf" width="160" height="80"></object>
<object data="/object-ok.pdf" type="application/pdf" width="160" height="80"></object>
<embed src="/embed-track.pdf" type="application/pdf" width="160" height="80">
<iframe src="/iframe-track" width="160" height="80"></iframe>
<iframe src="/subframe" width="160" height="80"></iframe>
<object data="/object-redir" type="application/pdf" width="160" height="80"></object>
<script>
function beacon(p){fetch(p).catch(function(){});}
setTimeout(function(){document.getElementById('pinglink').click();},900);
try {
  var bad = new WebSocket('ws://' + location.host + '/ws-track');
  bad.onopen = function(){ beacon('/beacon-ws-track-open'); };
  bad.onerror = function(){ beacon('/beacon-ws-track-error'); };
  bad.onclose = function(){ beacon('/beacon-ws-track-close'); };
} catch(e) { beacon('/beacon-ws-track-throw'); }
try {
  var ok = new WebSocket('ws://' + location.host + '/ws-ok');
  ok.onopen = function(){ beacon('/beacon-ws-ok-open'); ok.send('hello'); };
  ok.onmessage = function(e){ beacon('/beacon-ws-ok-msg-' + e.data); };
  ok.onerror = function(){ beacon('/beacon-ws-ok-error'); };
} catch(e) { beacon('/beacon-ws-ok-throw'); }
try {
  var w = new Worker('/worker.js');
  w.onmessage = function(e){ beacon('/beacon-' + e.data); };
} catch(e) { beacon('/beacon-worker-throw'); }
var dyn=document.createElement('object');
dyn.data='/object-track-dynamic.pdf'; document.body.appendChild(dyn);
var holder=document.createElement('div');
holder.innerHTML='<embed src="/embed-track-dynamic.pdf" type="application/pdf">';
document.body.appendChild(holder);
var dynOk=document.createElement('object');
dynOk.data='/object-ok-dynamic.pdf'; document.body.appendChild(dynOk);
setTimeout(function(){ beacon('/beacon-done'); }, 2500);
</script></body></html>"""

SUBFRAME = """<!doctype html><html><body>sub
<object data="/object-track-sub.pdf" type="application/pdf" width="120" height="60"></object>
<script>
function beacon(p){fetch(p).catch(function(){});}
try {
  var bad = new WebSocket('ws://' + location.host + '/ws-track-sub');
  bad.onopen = function(){ beacon('/beacon-ws-sub-open'); };
  bad.onerror = function(){ beacon('/beacon-ws-sub-error'); };
} catch(e) { beacon('/beacon-ws-sub-throw'); }
</script></body></html>"""

WORKER = """
function probe(name, path) {
  try {
    var ws = new WebSocket('ws://' + location.host + path);
    ws.onopen = function(){ postMessage(name + '-open'); };
    ws.onerror = function(){ postMessage(name + '-error'); };
    ws.onclose = function(){ postMessage(name + '-close'); };
  } catch(e) { postMessage(name + '-throw'); }
}
probe('worker-ws-track', '/ws-track-worker');
probe('worker-ws-ok', '/ws-ok-worker');
"""

FILTERS = """/ping-track*$ping
/object-track*$object
/embed-track*$object
/iframe-track*$object
/ws-track*$websocket
/object-redir*$object
"""


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def handle_error(self, request, client_address):
        pass

    def log_message(self, *args):
        pass

    def _send(self, body, ctype):
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _websocket(self):
        key = self.headers.get("Sec-WebSocket-Key", "")
        accept = base64.b64encode(hashlib.sha1(
            (key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()
        ).digest()).decode()
        self.send_response(101, "Switching Protocols")
        self.send_header("Upgrade", "websocket")
        self.send_header("Connection", "Upgrade")
        self.send_header("Sec-WebSocket-Accept", accept)
        self.end_headers()
        self.connection.settimeout(6)
        try:
            head = self.rfile.read(2)
            if len(head) == 2:
                ln = head[1] & 0x7F
                mask = self.rfile.read(4) if head[1] & 0x80 else b""
                payload = self.rfile.read(ln) if ln else b""
                if mask:
                    payload = bytes(b ^ mask[i % 4]
                                    for i, b in enumerate(payload))
                # رد نصي واحد يثبت أن القناة الشرعية حية.
                self.wfile.write(b"\x81\x04pong")
                self.wfile.flush()
            time.sleep(0.5)
        except Exception:
            pass
        self.close_connection = True

    def do_GET(self):
        with LOCK:
            HITS.append(self.path)
        path = urllib.parse.urlparse(self.path).path
        if self.headers.get("Upgrade", "").lower() == "websocket":
            self._websocket()
        elif path == "/page":
            self._send(PAGE.encode(), "text/html; charset=utf-8")
        elif path == "/subframe":
            self._send(SUBFRAME.encode(), "text/html; charset=utf-8")
        elif path == "/worker.js":
            self._send(WORKER.encode(), "text/javascript")
        elif path == "/doc.pdf":
            self._send(PDF, "application/pdf")
        elif path.endswith(".pdf"):
            self._send(PDF, "application/pdf")
        elif path == "/landing":
            self._send(b"<!doctype html><title>landing</title>ok", "text/html")
        else:
            self._send(b"ok", "text/plain")

    do_POST = do_GET


def hits():
    with LOCK:
        return list(HITS)


def clear():
    with LOCK:
        HITS.clear()


def start_xvfb():
    for n in range(220, 280):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", disp, "-screen", "0", "1280x800x24"],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def run_host(display, args, hold=14):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            text=True)
    try:
        out, _ = proc.communicate(timeout=hold + 60)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "filters.txt"), "w") as f:
        f.write(FILTERS)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    base_args = ["--profile-dir=" + PROFILE, "--no-restore"]
    page = "--url=http://127.0.0.1:%d/page" % port
    try:
        # 1) الحجب والشرعي معًا في صفحة واحدة
        clear()
        rc, out = run_host(display, base_args + [page, "--hold-seconds=14"])
        paths = hits()
        print("hits:", paths)
        rel = [ln for ln in out.splitlines()
               if "BLOCKED" in ln or "SHIELDS_GUARD" in ln or "SHIELDS_DECISION" in ln]
        print("log:", rel)
        check("run exit 0", rc == 0, rc)
        check("renderer guard installed",
              "SHIELDS_GUARD_INSTALLED" in out,
              out[-1500:])
        check("object $object blocked (never reaches server)",
              not any(p.startswith("/object-track") for p in paths), paths)
        check("embed $object blocked (never reaches server)",
              not any(p.startswith("/embed-track") for p in paths), paths)
        check("dynamic object/embed blocked",
              not any("track-dynamic" in p for p in paths), paths)
        check("redirect object blocked before server",
              not any(p.startswith("/object-redir") for p in paths), paths)
        check("legit dynamic object loads",
              any(p.startswith("/object-ok-dynamic") for p in paths), paths)
        check("legit object loads",
              any(p.startswith("/object-ok") for p in paths), paths)
        check("iframe not blocked by $object (dest precision)",
              any(p.startswith("/iframe-track") for p in paths), paths)
        check("ping $ping still blocked",
              not any(p.startswith("/ping-track") for p in paths), paths)
        check("websocket $websocket blocked (handshake never reaches)",
              not any(p.startswith("/ws-track") and "worker" not in p
                      and "sub" not in p for p in paths), paths)
        check("subframe websocket blocked",
              not any(p.startswith("/ws-track-sub") for p in paths), paths)
        # عيب معلن: عامل مخصص بلا سياق إطار فلا حارس فيه
        # (Fetch غير موجود في هدف العامل أصلًا).
        print("DEFECT worker websocket not guarded "
              "(ws-track-worker reached server: %s)"
              % any(p.startswith("/ws-track-worker") for p in paths))
        check("legit websocket opens and echoes",
              "/beacon-ws-ok-open" in paths and
              "/beacon-ws-ok-msg-pong" in paths, paths)
        check("legit worker websocket opens",
              "/beacon-worker-ws-ok-open" in paths, paths)
        check("blocked websocket errors/closes, never opens",
              "/beacon-ws-track-open" not in paths and
              ("/beacon-ws-track-error" in paths or
               "/beacon-ws-track-close" in paths), paths)
        check("host log BLOCKED type=object",
              out.count("type=object") >= 2, rel)
        check("host log BLOCKED type=websocket",
              out.count("type=websocket") >= 2, rel)
        check("ws decision via renderer guard logged",
              "via=renderer-guard" in out, rel)

        # 2) Shields مطفأة للموقع: الكل يمر (لا حجب صلب)
        with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
            f.write("site=127.0.0.1;false;2;2;2;0;0;false;0;true\n")
        clear()
        rc, out = run_host(display, base_args + [page, "--hold-seconds=14"])
        paths = hits()
        print("shields-off hits:", paths)
        check("shields-off run exit 0", rc == 0, rc)
        check("shields off: object loads",
              any(p.startswith("/object-track.pdf") for p in paths), paths)
        check("shields off: websocket handshake reaches server",
              any(p.startswith("/ws-track") and "worker" not in p
                  and "sub" not in p for p in paths), paths)
        check("shields off: legit websocket still opens",
              "/beacon-ws-ok-open" in paths, paths)
        os.remove(os.path.join(PROFILE, "profile.txt"))

        # 3) خاصة: مصنعها مسجل والشرعي يعمل (فلاتر مخصصة
        #    الخاصة في مجلدها المؤقت لا تُزرع من هنا، فلا
        #    ادعاء حجب مخصص داخلها في هذا الاختبار)
        clear()
        rc, out = run_host(display, base_args + ["--private", page,
                                                 "--hold-seconds=14"])
        paths = hits()
        print("private hits:", paths)
        check("private run exit 0", rc == 0, rc)
        check("private renderer guard installed",
              "SHIELDS_GUARD_INSTALLED" in out, out[-1500:])
        check("private legit object loads",
              any(p.startswith("/object-ok") for p in paths), paths)
        check("private legit websocket opens",
              "/beacon-ws-ok-open" in paths, paths)
        # 4) تنقل PDF رئيسي شرعي لا ينكسر بالحارس
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf" % port,
            "--hold-seconds=14"])
        paths = hits()
        print("pdf nav hits:", paths)
        check("pdf navigation exit 0", rc == 0, rc)
        check("pdf navigation fetched, no download",
              "/doc.pdf" in paths and "DOWNLOAD_START" not in out,
              paths)
    finally:
        xvfb.terminate()
        server.shutdown()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
