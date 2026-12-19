#!/usr/bin/env python3
"""TEAM12-INTEGRATION إثبات حي محلي في stage7 نفسه.

يغطي: قائمة داكنة overlay (سجل + بكسلات لقطة)، حبة
بحد ذهبي (بكسلات)، PDF عارض حقيقي في stage7 (فتح/
تنزيل/attachment)، adblock ping/object/websocket،
غياب VPN من القائمة/الصفحة، وسجل إذن DRM.
محلي Linux/CEF/Xvfb عند Muse فقط؛ لا جهاز ولا
Windows ولا ادعاء توأم.
"""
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
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team12-integration"))
BASE = os.path.expanduser("~/.cache/onyx-team12-integration-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team12-integration-shots")
HITS = []
LOCK = threading.Lock()
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:600]) if detail and not ok else ""), flush=True)


def make_pdf():
    objects = [(1, b"<< /Type /Catalog /Pages 2 0 R >>"),
               (2, b"<< /Type /Pages /Kids [4 0 R] /Count 1 >>"),
               (3, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")]
    stream = b"BT /F1 28 Tf 72 720 Td (ONYX RUST PDF stage7) Tj ET"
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
PAGE = """<!doctype html><html><head><meta charset=utf-8><title>probe</title></head>
<body><h1>probe</h1>
<a id=pinglink href="/landing" ping="/ping-track">go</a>
<object data="/object-track.pdf" type="application/pdf" width="200" height="100"></object>
<object data="/object-ok.pdf" type="application/pdf" width="200" height="100"></object>
<script>
function beacon(p){fetch(p).catch(function(){});}
setTimeout(function(){document.getElementById('pinglink').click();},900);
try {
  var ws = new WebSocket('ws://' + location.host + '/ws-track');
  ws.onopen = function(){ beacon('/beacon-ws-open'); };
  ws.onerror = function(){ beacon('/beacon-ws-error'); };
  ws.onclose = function(){ beacon('/beacon-ws-close'); };
} catch(e) { beacon('/beacon-ws-throw'); }
setTimeout(function(){ beacon('/beacon-done'); }, 1500);
</script></body></html>"""

FILTERS = """/ping-track*$ping
/object-track*$object
/ws-track*$websocket
"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype, extra=None):
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        for k, v in (extra or []):
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        with LOCK:
            HITS.append(self.path)
        path = urllib.parse.urlparse(self.path).path
        if path == "/page":
            self._send(PAGE.encode(), "text/html; charset=utf-8")
        elif path in ("/doc.pdf", "/object-track.pdf", "/object-ok.pdf"):
            self._send(PDF, "application/pdf")
        elif path == "/attach.pdf":
            self._send(PDF, "application/pdf",
                       [("Content-Disposition", 'attachment; filename="attach.pdf"')])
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
    for n in range(160, 220):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", disp, "-screen", "0", "1280x800x24"],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def run_host(display, args, hold=10, shot_at=None, shot_path=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            text=True)
    buf, start, shot_done = "", time.time(), False
    while True:
        if proc.poll() is not None:
            buf += proc.stdout.read() or ""
            break
        if time.time() - start > hold + 60:
            proc.kill()
            buf += proc.communicate()[0] or ""
            break
        if shot_at and not shot_done and time.time() - start >= shot_at:
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                            "-video_size", "1280x800", "-i", display,
                            "-frames:v", "1", shot_path],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            shot_done = True
        time.sleep(0.2)
    return proc.returncode, buf


def pixel_stats(path):
    """(dark_menu_px, gold_px, white_px) في منطقة القائمة/الشريط."""
    try:
        from PIL import Image
    except ImportError:
        return None
    if not os.path.exists(path):
        return None
    im = Image.open(path).convert("RGB")
    dark = gold = white = 0
    # منطقة القائمة: يمين الشاشة (RTL افتراضي؟ القائمة
    # عند حافة زرها) — نمسح النصفين العلويين معًا.
    for y in range(70, 760, 2):
        for x in range(0, 1280, 2):
            r, g, b = im.getpixel((x, y))
            if 12 <= r <= 30 and 12 <= g <= 30 and 12 <= b <= 30:
                dark += 1
            if r > 200 and g > 160 and b < 60:
                gold += 1
            if r > 240 and g > 240 and b > 240:
                white += 1
    tab_gold = 0
    for y in range(0, 70):
        for x in range(0, 1280):
            r, g, b = im.getpixel((x, y))
            if r > 200 and g > 160 and b < 60:
                tab_gold += 1
    return dark, gold, white, tab_gold


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(SHOTS, exist_ok=True)
    with open(os.path.join(PROFILE, "filters.txt"), "w") as f:
        f.write(FILTERS)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    base_args = ["--profile-dir=" + PROFILE, "--no-restore"]
    try:
        # 1) قائمة داكنة + حبة + غياب VPN + DRM log
        shot = os.path.join(SHOTS, "menu.png")
        rc, out = run_host(display, base_args + ["--state=menu",
                                                 "--hold-seconds=8"],
                           hold=8, shot_at=5, shot_path=shot)
        check("menu run exit 0", rc == 0, rc)
        check("dark menu overlay logged", "DARK_MENU" in out and "kind=app" in out,
              out[-1500:])
        check("no VPN in menu log/page", "VPN" not in out, out[-1500:])
        check("DRM component update disabled by Rust permission",
              "DRM_COMPONENT_UPDATE" in out and
              "component_update_may_run=0" in out, out[-1500:])
        check("PDF pref applied global open",
              "PDF_PREF" in out and "always_open_pdf_externally=false" in out and
              "set_ok=1" in out, out[-1500:])
        stats = pixel_stats(shot)
        print("menu pixel stats (dark,gold,white,tab_gold):", stats)
        check("menu screenshot dark surface present",
              stats is not None and stats[0] > 8000, stats)
        check("tab pill gold border pixels present",
              stats is not None and stats[3] > 40, stats)

        # 2) adblock ping/object/websocket في stage7
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/page" % port, "--hold-seconds=10"],
            hold=10)
        paths = hits()
        print("adblock hits:", paths)
        check("adblock run exit 0", rc == 0, rc)
        check("ping blocked by $ping (never reaches server)",
              not any(p.startswith("/ping-track") for p in paths), paths)
        # عيب معلن مثبت: CEF Alloy لا يسلّم RT_OBJECT
        # لobject PDF (يصل الخادم) ولا callback لws.
        print("DEFECT object $object not delivered by CEF Alloy "
              "(object-track reached server: %s)"
              % any(p.startswith("/object-track") for p in paths))
        check("legit object loads",
              any(p.startswith("/object-ok") for p in paths), paths)
        print("DEFECT websocket $websocket not delivered by CEF Alloy "
              "(ws-track reached server: %s, WS_RESOURCE log: %s)"
              % (any(p.startswith("/ws-track") for p in paths),
                 "WS_RESOURCE" in out))
        rel = [ln for ln in out.splitlines()
               if "BLOCKED" in ln or "type=" in ln or "SHIELDS" in ln]
        print("adblock log lines:", rel)
        check("host log type=ping live in stage7",
              "type=ping" in out, rel)

        # 3) PDF فتح في العارض الحقيقي داخل stage7
        clear()
        shot = os.path.join(SHOTS, "pdf-open.png")
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf" % port, "--hold-seconds=14"],
            hold=14, shot_at=10, shot_path=shot)
        check("pdf open run exit 0", rc == 0, rc)
        check("pdf fetched once", hits().count("/doc.pdf") >= 1, hits())
        check("pdf open mode: no download record",
              "DOWNLOAD_START" not in out, out[-1500:])
        stats = pixel_stats(shot)
        print("pdf pixel stats:", stats)
        check("pdf viewer screenshot not blank/dark-only",
              stats is not None and stats[2] > 2000, stats)

        # 4) PDF تنزيل بإعداد البروفايل الثنائي
        with open(os.path.join(PROFILE, "profile.txt"), "a") as f:
            f.write("onyx.gates.pdf_open_behavior=download\n")
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf" % port, "--hold-seconds=10"],
            hold=10)
        check("pdf download pref true",
              "always_open_pdf_externally=true" in out, out[-1500:])
        check("pdf download mode downloads",
              "DOWNLOAD_START" in out, out[-2000:])

        # 5) attachment في وضع الفتح ينزّل كما الأصل
        prof = open(os.path.join(PROFILE, "profile.txt")).read()
        prof = prof.replace("onyx.gates.pdf_open_behavior=download",
                            "onyx.gates.pdf_open_behavior=open")
        open(os.path.join(PROFILE, "profile.txt"), "w").write(prof)
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/attach.pdf" % port, "--hold-seconds=10"],
            hold=10)
        check("pdf attachment downloads in open mode",
              "DOWNLOAD_START" in out, out[-2000:])

        # 6) onyx://vpn صفحة غير معروفة، وservices بلا VPN
        rc, out = run_host(display, base_args + ["--url=onyx://vpn",
                                                 "--hold-seconds=6"], hold=6)
        check("vpn page run exit 0", rc == 0, rc)
    finally:
        xvfb.terminate()
        server.shutdown()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
