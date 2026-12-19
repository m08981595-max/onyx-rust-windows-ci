#!/usr/bin/env python3
"""TEAM14-PDF/INTEGRATION إثبات حي في المضيف الرئيسي.

TEAM14-INTEGRATION وصّل اقتراح TEAM14-PDF §5 في
stage7_host.cc، فيغطي الآن أيضًا: قرار MIME وسجل
PDF_VIEWER به، عقد مفاتيح الإقلاع، بوابة طباعة
الجاهزية (نص مستند لا هيكل عارض)، عدّاد بحث
CefFindHandler عبر Rust، وبوابة تنزيل DRM/مخطط
قبل Continue.
1) عرض PDF ثلاث صفحات في عارض Chromium الحقيقي داخل
   المضيف الرئيسي مع تنقل ابتدائي #page=2 (لقطة + سجل
   PDF_PREF/PDF_VIEWER + بلا تنزيل).
2) حسم MIME لا الامتداد: /doc بلا امتداد بنوع
   application/pdf يفتح في العارض ولا ينزّل.
3) طباعة المستند PrintToPDF عبر --pdf-out (ملف %PDF-).
4) وضع التنزيل من إعداد البروفايل الثنائي: تنزيل
   مطابق بايتًا للأصل.
5) Content-Disposition: attachment في وضع الفتح ينزّل.
6) data:application/pdf لا ينزّل صامتًا (فشل مغلق
   عند حد التنزيل؛ فتحه في العارض إن حدث يُطبع عيبًا
   لأن قرار Rust يرفض المخطط).
TEAM15: جاهزية العارض إشارة مكوّن (عدد صفحات
معلن عبر DevTools) لا مؤقّت 9 ثوانٍ، وحوار طباعة
النظام GTK حقيقي يُثبت في test-team14-host.py؛
بحث العارض بعدّاد يُثبت هنا بخطاف فعل اختبار find.
محلي Linux/CEF/Xvfb عند Muse فقط؛ لا جهاز ولا
Windows ولا ادعاء توأم.
"""
import base64
import http.server
import os
import shutil
import subprocess
import sys
import threading
import time
import urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser(os.environ.get(
    "CEF_RUN_DIR", "~/.cache/cef-spike-work/run"))
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team14-pdf"))
BASE = os.path.expanduser("~/.cache/onyx-team14-pdf-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team14-pdf-shots")
HITS = []
LOCK = threading.Lock()
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:600]) if detail and not ok else ""),
          flush=True)


def make_pdf():
    """PDF 3 صفحات بنص قابل للبحث، xref محسوب هنا."""
    pages_text = [
        "ONYX RUST PDF page one",
        "ONYX RUST PDF page two",
        "ONYX RUST PDF page three",
    ]
    objects = []
    kids = " ".join("%d 0 R" % (4 + i * 2) for i in range(3))
    objects.append((1, b"<< /Type /Catalog /Pages 2 0 R >>"))
    objects.append((2, ("<< /Type /Pages /Kids [%s] /Count 3 >>"
                        % kids).encode()))
    objects.append((3, b"<< /Type /Font /Subtype /Type1 "
                       b"/BaseFont /Helvetica >>"))
    for i, text in enumerate(pages_text):
        page_num = 4 + i * 2
        content_num = page_num + 1
        objects.append((page_num, (
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
            "/Resources << /Font << /F1 3 0 R >> >> "
            "/Contents %d 0 R >>" % content_num).encode()))
        stream = ("BT /F1 28 Tf 72 720 Td (%s) Tj ET" % text).encode()
        objects.append((content_num,
                        b"<< /Length %d >>\nstream\n" % len(stream)
                        + stream + b"\nendstream"))
    out = bytearray(b"%PDF-1.4\n")
    offsets = {}
    for num, body in objects:
        offsets[num] = len(out)
        out += b"%d 0 obj\n" % num + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 10\n0000000000 65535 f \n"
    for num in range(1, 10):
        out += b"%010d 00000 n \n" % offsets[num]
    out += (b"trailer\n<< /Size 10 /Root 1 0 R >>\nstartxref\n%d\n"
            b"%%%%EOF\n" % xref)
    return bytes(out)


PDF = make_pdf()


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
        if path in ("/doc.pdf", "/doc"):
            self._send(PDF, "application/pdf")
        elif path == "/attach.pdf":
            self._send(PDF, "application/pdf",
                       [("Content-Disposition",
                         'attachment; filename="attach.pdf"')])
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
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def run_host(display, args, hold=10, shot_at=None, shot_path=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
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
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error",
                            "-f", "x11grab", "-video_size", "1280x800",
                            "-i", display, "-frames:v", "1", shot_path],
                           stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL)
            shot_done = True
        time.sleep(0.2)
    return proc.returncode, buf


def white_pixels(path):
    try:
        from PIL import Image
    except ImportError:
        return None
    if not os.path.exists(path):
        return None
    im = Image.open(path).convert("RGB")
    white = 0
    for y in range(70, 760, 2):
        for x in range(0, 1280, 2):
            r, g, b = im.getpixel((x, y))
            if r > 240 and g > 240 and b > 240:
                white += 1
    return white


def downloaded_bytes():
    """أحدث ملف PDF في تنزيلات البروفايل، أو None."""
    dl = os.path.join(PROFILE, "downloads")
    if not os.path.isdir(dl):
        return None
    files = [os.path.join(dl, f) for f in os.listdir(dl)
             if f.endswith(".pdf")]
    if not files:
        return None
    files.sort(key=os.path.getmtime)
    with open(files[-1], "rb") as f:
        return f.read()


def set_behavior(value):
    path = os.path.join(PROFILE, "profile.txt")
    lines = []
    if os.path.exists(path):
        with open(path) as f:
            lines = [ln for ln in f.read().splitlines()
                     if not ln.startswith("onyx.gates.pdf_open_behavior=")]
    lines.append("onyx.gates.pdf_open_behavior=" + value)
    with open(path, "w") as f:
        f.write("\n".join(lines) + "\n")


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(SHOTS, exist_ok=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    base_args = ["--profile-dir=" + PROFILE, "--no-restore"]
    try:
        # 1) عرض + تنقل ابتدائي #page=2 في المضيف الرئيسي
        clear()
        shot = os.path.join(SHOTS, "01-main-host-pdf-page2.png")
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf#page=2" % port,
            "--hold-seconds=26"], hold=26, shot_at=21, shot_path=shot)
        check("open run exit 0", rc == 0, rc)
        check("pdf pref open applied+read back",
              "PDF_PREF" in out
              and "always_open_pdf_externally=false" in out
              and "set_ok=1" in out, out[-1500:])
        check("pdf viewer logged in main host", "PDF_VIEWER" in out,
              out[-1500:])
        check("startup switches contract ok",
              "PDF_HOST_SWITCHES code=0 ok=1" in out, out[-1500:])
        check("mime decision open logged",
              "PDF_DECISION code=0 mime=application/pdf" in out,
              out[-1500:])
        check("open mode: fetched, no download",
              hits().count("/doc.pdf") >= 1
              and "DOWNLOAD_START" not in out, (hits(), out[-1000:]))
        white = white_pixels(shot)
        print("page2 screenshot white px:", white)
        check("viewer page rendered (white px)", white is not None
              and white > 2000, white)

        # 2) MIME يحسم لا الامتداد: /doc بلا امتداد
        clear()
        shot = os.path.join(SHOTS, "02-main-host-pdf-mime.png")
        # مهلة أطول: مكوّن العارض بطيء تحت swiftshader
        # (TEAM12: صفحة مرسومة بعد ~12 ثانية)، وبلا
        # امتداد تأخر الرسم عن لقطة 12 ثانية في أول
        # تشغيلة TEAM14 (هيكل عارض بلا صفحة).
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc" % port,
            "--hold-seconds=26"], hold=26, shot_at=22, shot_path=shot)
        check("mime run exit 0", rc == 0, rc)
        check("pdf mime without extension opens, no download",
              hits().count("/doc") >= 1
              and "DOWNLOAD_START" not in out, (hits(), out[-1000:]))
        white = white_pixels(shot)
        print("mime screenshot white px:", white)
        check("mime viewer page rendered (white px)",
              white is not None and white > 2000, white)
        check("mime viewer logged by mime not extension",
              "PDF_VIEWER" in out and "mime-decision=0" in out,
              out[-1500:])

        # 3) طباعة المستند PrintToPDF من المضيف الرئيسي
        clear()
        print_out = os.path.join(BASE, "printed.pdf")
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf" % port,
            "--pdf-out=" + print_out, "--hold-seconds=30"], hold=30)
        check("print run exit 0", rc == 0, rc)
        printed = b""
        if os.path.exists(print_out):
            with open(print_out, "rb") as f:
                printed = f.read()
        print("printed pdf bytes:", len(printed),
              "PDF_DONE ok=1:", "PDF_DONE" in out and "ok=1" in out)
        check("print-to-pdf produced pdf file",
              printed.startswith(b"%PDF-") and len(printed) > 500,
              (len(printed), out[-1500:]))
        # TEAM14-INTEGRATION: --pdf-out يمر ببوابة
        # جاهزية Rust في PrintActive؛ قبل جاهزية
        # المكوّن يُؤجَّل بعيب مسجل ثم يطبع المستند
        # نفسه (عمليات نص) لا هيكل العارض.
        import re
        import zlib
        has_text = False
        for m in re.finditer(rb"stream\r?\n(.*?)endstream",
                             printed, re.S):
            try:
                body = zlib.decompress(m.group(1))
            except Exception:
                body = m.group(1)
            if b" Tj" in body or b" TJ" in body:
                has_text = True
        print("printed pdf has document text ops:", has_text)
        # TEAM15: الجاهزية إشارة مكوّن لا مؤقّت 9
        # ثوانٍ: محدّد الصفحة يصل >=1 والمكوّن
        # الإضافي حاضر. عدد الصفحات غير معروض في
        # DOM هذا البناء (لا #numPages/خاصية/مصغّرات،
        # مقاس) فيُسجَّل pages=0 ولا يُدَّعى.
        check("viewer ready by component signal",
              "PDF_VIEWER_READY pages=" in out
              and "via=component-signal" in out
              and "ready=1" in out,
              out[-1500:])
        check("print gate deferred then ready",
              "PDF_PRINT_GATE code=0 viewer_ready=1 "
              "via=component-signal" in out,
              out[-1500:])
        check("printed pdf is document not viewer shell", has_text,
              (len(printed), out[-1500:]))

        # 4) وضع التنزيل: الأصل مطابق بايتًا
        set_behavior("download")
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf" % port,
            "--hold-seconds=10"], hold=10)
        check("download run exit 0", rc == 0, rc)
        check("pdf pref download applied+read back",
              "always_open_pdf_externally=true" in out, out[-1500:])
        check("download mode downloads original byte-identical",
              "DOWNLOAD_START" in out and downloaded_bytes() == PDF,
              out[-1500:])
        check("download drm gate passed before continue",
              "PDF_DOWNLOAD_GATE code=0" in out, out[-1500:])

        # 5) attachment في وضع الفتح ينزّل كما الأصل
        set_behavior("open")
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/attach.pdf" % port,
            "--hold-seconds=10"], hold=10)
        check("attachment run exit 0", rc == 0, rc)
        check("attachment downloads in open mode byte-identical",
              "DOWNLOAD_START" in out and downloaded_bytes() == PDF,
              out[-1500:])
        check("attachment decision download logged",
              "PDF_DECISION code=1" in out
              or "PDF_DOWNLOAD_GATE code=0" in out, out[-1500:])

        # 6) data: PDF لا ينزّل صامتًا
        clear()
        data_url = ("data:application/pdf;base64,"
                    + base64.b64encode(PDF).decode())
        rc, out = run_host(display, base_args + [
            "--url=" + data_url, "--hold-seconds=8"], hold=8)
        check("data pdf run exit 0", rc == 0, rc)
        check("data pdf not silently downloaded",
              "DOWNLOAD_START" not in out, out[-1500:])
        check("data pdf blocked scheme fail closed",
              "PDF_VIEWER" not in out
              and "PDF_DECISION code=2" in out, out[-1500:])

        # 7) عدّاد بحث الشريط في العارض (CefFindHandler
        # عبر حالة Rust): بحث بعد جاهزية المكوّن ثم خطوة.
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf" % port,
            "--actions-after=14|find|ONYX",
            "--actions-after=18|find-next|",
            "--hold-seconds=22"], hold=22)
        check("find run exit 0", rc == 0, rc)
        import re as _re
        counts = [int(m) for m in
                  _re.findall(r"FIND_RESULT .*count=(\d+)", out)]
        print("find result counts:", counts)
        check("find counter reaches host with matches",
              "FIND_BEGIN" in out and counts and max(counts) > 0,
              out[-1500:])
        check("find step wraps via rust state",
              "FIND_STEP" in out, out[-1500:])
    finally:
        xvfb.terminate()
        server.shutdown()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
