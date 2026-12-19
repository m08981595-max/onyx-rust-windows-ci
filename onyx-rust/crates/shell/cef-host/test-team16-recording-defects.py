#!/usr/bin/env python3
"""TEAM16-RECORDING-DEFECTS إثبات حي محلي (Linux/CEF/Xvfb).

عيوب ظهرت في تسجيل CEF، كلها بنقر/كتابة XTest حقيقيين
حيث العيب تفاعلي، لا أفعال اختبار جانبية:
1) onyx://services ابتدائيًا سوداء LOAD_END -330.
2) نقر شريط الإشارات يبتلعه فحص tab groups ‏id>=2000.
3) Enter شريط العنوان لا ينفذ.
4) «منتجات ONYX» تسودّ النافذة (انهيار عند صف قائمة).
5) PDF كبير تحت حمل CPU: جاهزية العارض بلا انهيار.
لا جهاز عبد الله ولا Windows ولا نشر ولا ادعاء توأم.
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
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-recording"))
BASE = os.path.expanduser("~/.cache/onyx-team16-recording-%d" % os.getpid())
SHOTS = os.path.join(BASE, "shots")
RESULTS = []
sys.path.insert(0, HERE)
os.environ["ONYX_XTEST_BACKEND"] = "shim"
from xtest_shim import make_xtest, _KEYSYMS  # noqa: E402


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def make_pdf(pages=120):
    objs = []
    kids = " ".join("%d 0 R" % (3 + i * 2) for i in range(pages))
    objs.append(b"<< /Type /Catalog /Pages 2 0 R >>")
    objs.append(("<< /Type /Pages /Kids [%s] /Count %d >>"
                 % (kids, pages)).encode())
    for i in range(pages):
        stream = ("BT /F1 24 Tf 72 720 Td (ONYX PDF page %d) Tj ET"
                  % (i + 1)).encode()
        objs.append(("<< /Type /Page /Parent 2 0 R "
                     "/MediaBox [0 0 612 792] /Contents %d 0 R "
                     "/Resources << /Font << /F1 << /Type /Font "
                     "/Subtype /Type1 /BaseFont /Helvetica >> >> >> >>"
                     % (4 + i * 2)).encode())
        objs.append(b"<< /Length %d >>\nstream\n" % len(stream) +
                    stream + b"\nendstream")
    out = bytearray(b"%PDF-1.4\n")
    offsets = {}
    for num, body in enumerate(objs, 1):
        offsets[num] = len(out)
        out += b"%d 0 obj\n" % num + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
    for num in range(1, len(objs) + 1):
        out += b"%010d 00000 n \n" % offsets[num]
    out += (b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n"
            % (len(objs) + 1, xref))
    return bytes(out)


PDF = make_pdf()
HITS = []


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        HITS.append(self.path)
        if self.path.startswith("/big.pdf"):
            body, ctype = PDF, "application/pdf"
        else:
            body = b"<!doctype html><title>mark</title><h1>LocalMark</h1>"
            ctype = "text/html; charset=utf-8"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def start_xvfb():
    for n in range(700 + os.getpid() % 150, 1000):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "1280x800x24"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return ":%d" % n, p
    raise RuntimeError("no Xvfb")


def profile(name, port=None):
    path = os.path.join(BASE, name)
    os.makedirs(path, exist_ok=True)
    if port:
        with open(os.path.join(path, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=ar\nbookmarks_bar=true\n"
                    "bookmarks_bar_always=true\n"
                    "shortcut=LocalMark\thttp://127.0.0.1:%d/mark\n" % port)
    return path


def launch(display, args):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    return subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)


def finish(proc, timeout=60):
    try:
        out, _ = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def shot(display, name):
    path = os.path.join(SHOTS, name)
    subprocess.run(["ffmpeg", "-y", "-f", "x11grab", "-video_size",
                    "1280x800", "-i", display, "-frames:v", "1", path],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return path


def bright_ratio(path, box=(0, 100, 1280, 800)):
    """نسبة بكسلات فاتحة في منطقة المحتوى؛ الأسود الكامل ~0."""
    try:
        from PIL import Image
    except ImportError:
        return -1.0
    if not os.path.exists(path):
        return -1.0
    img = Image.open(path).convert("L").crop(box)
    px = list(img.getdata())
    return sum(1 for v in px if v > 60) / max(1, len(px))


def key(xt, name):
    kc = xt._keycode_for(_KEYSYMS[name])[0]
    xt.key(kc, True)
    time.sleep(0.1)
    xt.key(kc, False)
    time.sleep(0.3)


def ctrl_a(xt):
    ctrl = xt._keycode_for(0xFFE3)[0]
    a = xt._keycode_for(ord("a"))[0]
    xt.key(ctrl, True)
    xt.key(a, True)
    time.sleep(0.1)
    xt.key(a, False)
    xt.key(ctrl, False)
    time.sleep(0.4)


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(SHOTS)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    try:
        # 1) services ابتدائيًا: لا -330 ولا سواد.
        proc = launch(display, [
            "--profile-dir=" + profile("p1"), "--no-restore",
            "--url=onyx://services", "--hold-seconds=16"])
        time.sleep(10)
        s1 = shot(display, "01-services-initial.png")
        alive1 = proc.poll() is None
        rc, out = finish(proc)
        check("services initial alive+exit0", alive1 and rc == 0, rc)
        check("services initial no pdf-block decision",
              "PDF_DECISION code=-1" not in out, out[-1200:])
        check("services initial LOAD_END 200 no -330",
              re.search(r"LOAD_END tab=0 status=200 data:\(internal "
                        r"[0-9]{5,} bytes\)", out) is not None and
              "status=-330" not in out,
              [ln for ln in out.splitlines() if "LOAD_END" in ln])
        check("services initial not black",
              bright_ratio(s1) > 0.003, bright_ratio(s1))

        # 2+3+4) تفاعلي: Enter، قائمة/منتجات، إشارات.
        proc = launch(display, [
            "--profile-dir=" + profile("p2", port), "--no-restore",
            "--url=onyx://newtab", "--hold-seconds=55"])
        time.sleep(9)
        xt = make_xtest(display)
        # Enter شريط العنوان بكتابة حقيقية.
        xt.click(650, 47)
        time.sleep(0.5)
        ctrl_a(xt)
        xt.type_text("onyx://services")
        time.sleep(0.8)
        key(xt, "Return")
        time.sleep(5)
        s2 = shot(display, "02-enter-services.png")
        check("omnibox Enter navigates (alive, not black)",
              proc.poll() is None and bright_ratio(s2) > 0.003,
              (proc.poll(), bright_ratio(s2)))
        # قائمة التطبيق ثم منتجات ONYX ثم Leo.
        xt.click(14, 47)
        time.sleep(1.5)
        shot(display, "03-menu.png")
        xt.click(160, 443)  # صف منتجات ONYX
        time.sleep(1.5)
        s3 = shot(display, "04-products.png")
        check("products submenu alive not black",
              proc.poll() is None and bright_ratio(s3) > 0.003,
              (proc.poll(), bright_ratio(s3)))
        xt.click(160, 137)  # أول منتج: Leo
        time.sleep(4)
        s4 = shot(display, "05-product-leo.png")
        check("product item navigates alive not black",
              proc.poll() is None and bright_ratio(s4) > 0.003,
              (proc.poll(), bright_ratio(s4)))
        # شريط الإشارات: أول إشارة محلية عند بداية RTL.
        xt.click(1210, 78)
        time.sleep(4)
        shot(display, "06-bookmark-bar.png")
        check("bookmark bar click alive", proc.poll() is None,
              proc.poll())
        rc, out = finish(proc, timeout=70)
        check("interactive exit0", rc == 0, rc)
        check("OMNIBOX_ENTER logged once",
              out.count("OMNIBOX_ENTER") == 1,
              [ln for ln in out.splitlines() if "OMNIBOX_ENTER" in ln])
        check("enter reached services LOAD_END 200",
              "NAVIGATE onyx://services" in out and
              "status=-330" not in out,
              [ln for ln in out.splitlines()
               if "NAVIGATE" in ln or "LOAD_END" in ln][-6:])
        check("products submenu rendered sub=1",
              re.search(r"DARK_MENU kind=app .*sub=1", out) is not None,
              [ln for ln in out.splitlines() if "DARK_MENU" in ln])
        check("leo product navigated",
              "NAVIGATE onyx://leo" in out,
              [ln for ln in out.splitlines() if "NAVIGATE" in ln])
        check("bookmark bar routed to bookmark not group",
              "BOOKMARK_BAR_CLICK index=0" in out and
              "TAB_GROUP_TOGGLED" not in out and
              "/mark" in HITS,
              ([ln for ln in out.splitlines()
                if "BOOKMARK" in ln or "TAB_GROUP" in ln], HITS))

        # 5) PDF كبير تحت حمل CPU.
        burners = [subprocess.Popen(
            [sys.executable, "-c", "while True: pass"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            for _ in range(2)]
        try:
            proc = launch(display, [
                "--profile-dir=" + profile("p3"), "--no-restore",
                "--url=http://127.0.0.1:%d/big.pdf" % port,
                "--hold-seconds=48"])
            time.sleep(36)
            s5 = shot(display, "07-pdf-under-load.png")
            alive5 = proc.poll() is None
            rc, out = finish(proc, timeout=60)
        finally:
            for b in burners:
                b.kill()
        ready = re.search(r"PDF_VIEWER_READY pages=([0-9]+) "
                          r"via=component-signal elapsed_ms=(-?[0-9]+)",
                          out)
        probes = out.count("PDF_VIEWER_PROBE")
        print("pdf ready:", ready.groups() if ready else None,
              "probes:", probes, "bright:", bright_ratio(s5))
        check("pdf under load alive+exit0", alive5 and rc == 0, rc)
        check("pdf viewer ready under load", ready is not None,
              [ln for ln in out.splitlines() if "PDF_" in ln][-8:])
        check("pdf not black under load",
              bright_ratio(s5) > 0.05, bright_ratio(s5))
    finally:
        xvfb.terminate()
        server.shutdown()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    print("shots:", SHOTS)
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
