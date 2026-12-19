#!/usr/bin/env python3
"""TEAM12-PDF إثبات حي محلي (Linux/CEF/Xvfb عند Muse فقط).

يشغّل المضيف المعزول `onyx-pdf` (pdf_host.cc) ضد خادم
HTTP محلي 127.0.0.1 يقدّم PDF ثلاث صفحات مولّدًا هنا:
1) وضع الفتح (افتراضي Brave): عرض في عارض Chromium
   الحقيقي + بحث + تنقل #page=2 + طباعة PrintToPDF +
   تنزيل الأصل، ولقطة X11 من النافذة نفسها.
2) وضع التنزيل (`--pdf-open=download` =
   plugins.always_open_pdf_externally=true): تنزيل بلا
   عارض.
3) `Content-Disposition: attachment` في وضع الفتح:
   تنزيل رغم الافتراضي، كما الأصل.
لا جهاز عبد الله ولا Windows ولا ادعاء توأم؛ الدمج في
stage7_host.cc لمالكه (مشغول بفرق موازية).
"""
import http.server
import os
import select
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser(os.environ.get(
    "CEF_RUN_DIR", "~/.cache/cef-spike-work/run"))
BIN = os.environ.get("ONYX_PDF_BIN", os.path.join(RUN, "onyx-pdf"))
SHOTS = os.path.join(HERE, "team12-pdf-shots")
WORK = "/tmp/onyx-team12-pdf-%d" % os.getpid()
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), detail))
    print(("PASS " if ok else "FAIL ") + name + (" " + str(detail) if detail else ""),
          flush=True)


def make_pdf():
    """PDF 3 صفحات بنص قابل للبحث، xref محسوب هنا."""
    pages_text = [
        ["ONYX RUST PDF page one", "ONYX viewer search target alpha"],
        ["ONYX RUST PDF page two", "ONYX navigation target bravo"],
        ["ONYX RUST PDF page three", "ONYX print download target charlie"],
    ]
    objects = []  # (num, bytes)
    # 1 catalog, 2 pages, 3 font, then per page: page+content
    kids = " ".join("%d 0 R" % (4 + i * 2) for i in range(3))
    objects.append((1, b"<< /Type /Catalog /Pages 2 0 R >>"))
    objects.append((2, ("<< /Type /Pages /Kids [%s] /Count 3 >>" % kids).encode()))
    objects.append((3, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"))
    for i, lines in enumerate(pages_text):
        page_num = 4 + i * 2
        content_num = page_num + 1
        objects.append((page_num, (
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
            "/Resources << /Font << /F1 3 0 R >> >> /Contents %d 0 R >>"
            % content_num).encode()))
        stream = ["BT /F1 28 Tf 72 720 Td (%s) Tj" % lines[0],
                  "0 -48 Td /F1 18 Tf (%s) Tj" % lines[1],
                  "0 -48 Td (%s) Tj ET" % ("ONYX " * 8)]
        data = "\n".join(stream).encode()
        objects.append((content_num,
                        b"<< /Length %d >>\nstream\n" % len(data) + data + b"\nendstream"))
    out = bytearray(b"%PDF-1.4\n")
    offsets = {}
    for num, body in objects:
        offsets[num] = len(out)
        out += b"%d 0 obj\n" % num + body + b"\nendobj\n"
    xref_at = len(out)
    count = max(offsets) + 1
    out += b"xref\n0 %d\n" % count
    out += b"0000000000 65535 f \n"
    for num in range(1, count):
        out += b"%010d 00000 n \n" % offsets[num]
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (
        count, xref_at)
    return bytes(out)


PDF_BYTES = make_pdf()


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path.startswith("/attach.pdf"):
            self.send_response(200)
            self.send_header("Content-Type", "application/pdf")
            self.send_header("Content-Disposition",
                             'attachment; filename="attach.pdf"')
        elif self.path.startswith("/doc.pdf"):
            self.send_response(200)
            self.send_header("Content-Type", "application/pdf")
        else:
            self.send_response(404)
            self.end_headers()
            return
        self.send_header("Content-Length", str(len(PDF_BYTES)))
        self.end_headers()
        self.wfile.write(PDF_BYTES)


def start_xvfb():
    for n in range(90, 140):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", disp, "-screen", "0", "1280x800x24"],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.5)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb display")


def run_host(display, args, hold, shot_at=None, shot_path=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            text=True)
    buf = ""
    start = time.time()
    shot_done = False
    while True:
        if proc.poll() is not None:
            rest = proc.stdout.read() if proc.stdout else ""
            buf += rest or ""
            break
        if time.time() - start > hold + 45:
            proc.kill()
            buf += proc.communicate()[0] or ""
            break
        if shot_at and not shot_done and time.time() - start >= shot_at:
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                            "-video_size", "1280x800", "-i", display,
                            "-frames:v", "1", shot_path],
                           env=env, check=False)
            shot_done = True
        ready, _, _ = select.select([proc.stdout], [], [], 0.5)
        if ready:
            chunk = os.read(proc.stdout.fileno(), 65536).decode("utf-8", "replace")
            if chunk:
                buf += chunk
    return proc.returncode, buf


def white_fraction(path):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
                          "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    if len(raw) < 1280 * 800 * 3:
        return -1.0
    white = dark = total = 0
    for i in range(0, 1280 * 800 * 3, 3 * 7):  # عيّنة كل 7 بكسل
        r, g, b = raw[i], raw[i + 1], raw[i + 2]
        total += 1
        if r > 235 and g > 235 and b > 235:
            white += 1
        if r < 70 and g < 70 and b < 70:
            dark += 1
    return white / total, dark / total


def main():
    os.makedirs(SHOTS, exist_ok=True)
    os.makedirs(WORK, exist_ok=True)
    if not os.path.exists(BIN):
        check("pdf-host-built", False, BIN + " missing; run build-pdf.sh")
        return 1
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    base = "http://127.0.0.1:%d" % port
    try:
        # 1) وضع الفتح: عرض/بحث/تنقل/طباعة/تنزيل + لقطة
        dl1 = os.path.join(WORK, "dl-open")
        printed = os.path.join(WORK, "printed.pdf")
        shot = os.path.join(SHOTS, "01-pdf-viewer-open.png")
        rc, log = run_host(display, [
            "--url=" + base + "/doc.pdf#page=2",
            "--profile-dir=" + os.path.join(WORK, "profile-open"),
            "--pdf-open=open", "--find=ONYX",
            "--print-pdf=" + printed, "--download-dir=" + dl1,
            "--hold-seconds=28"], hold=28, shot_at=21, shot_path=shot)
        print("\n".join(l for l in log.splitlines() if l.startswith(("PDF_","SANDBOX"))))
        check("open-pref-false-set",
              "PDF_PREF always_open_pdf_externally=false set_ok=1 read_back=false" in log)
        check("open-load-end", "PDF_LOAD_END" in log and "/doc.pdf" in log)
        find_counts = [int(part.split("count=")[1].split()[0])
                       for part in log.splitlines() if "PDF_FIND_RESULT" in part]
        check("open-find-results", bool(find_counts) and max(find_counts) >= 3,
              "counts=%s" % find_counts)
        check("open-fragment-page2", "#page=2" in log)
        check("open-print-done", "PDF_PRINT_DONE ok=1" in log)
        printed_ok = (os.path.exists(printed)
                      and open(printed, "rb").read(5) == b"%PDF-"
                      and os.path.getsize(printed) > 1000)
        check("open-print-file-pdf", printed_ok,
              "size=%s" % (os.path.getsize(printed) if os.path.exists(printed) else 0))
        dl_file = os.path.join(dl1, "doc.pdf")
        check("open-download-original",
              "PDF_DOWNLOAD_DONE complete=1" in log
              and os.path.exists(dl_file)
              and open(dl_file, "rb").read() == PDF_BYTES,
              "bytes=%s" % (os.path.getsize(dl_file) if os.path.exists(dl_file) else 0))
        wf = white_fraction(shot) if os.path.exists(shot) else (-1, -1)
        check("open-screenshot-viewer", os.path.exists(shot) and 0.05 < wf[0] < 0.95,
              "white=%.3f dark=%.3f %s" % (wf[0], wf[1], shot))
        check("open-clean-exit", rc == 0 and "PDF_EXIT clean" in log, "rc=%s" % rc)

        # 2) وضع التنزيل: pref=true وتنزيل بلا أفعال عارض
        dl2 = os.path.join(WORK, "dl-download")
        rc, log = run_host(display, [
            "--url=" + base + "/doc.pdf",
            "--profile-dir=" + os.path.join(WORK, "profile-download"),
            "--pdf-open=download", "--download-dir=" + dl2,
            "--hold-seconds=12"], hold=12)
        print("\n".join(l for l in log.splitlines() if l.startswith(("PDF_","SANDBOX"))))
        check("download-pref-true-set",
              "PDF_PREF always_open_pdf_externally=true set_ok=1 read_back=true" in log)
        dl2_file = os.path.join(dl2, "doc.pdf")
        check("download-mode-downloads",
              "PDF_DOWNLOAD_DONE complete=1" in log
              and os.path.exists(dl2_file)
              and open(dl2_file, "rb").read() == PDF_BYTES)
        check("download-clean-exit", rc == 0 and "PDF_EXIT clean" in log, "rc=%s" % rc)

        # 3) attachment في وضع الفتح ينزّل رغم الافتراضي
        dl3 = os.path.join(WORK, "dl-attach")
        rc, log = run_host(display, [
            "--url=" + base + "/attach.pdf",
            "--profile-dir=" + os.path.join(WORK, "profile-attach"),
            "--pdf-open=open", "--download-dir=" + dl3,
            "--hold-seconds=12"], hold=12)
        print("\n".join(l for l in log.splitlines() if l.startswith(("PDF_","SANDBOX"))))
        dl3_file = os.path.join(dl3, "attach.pdf")
        check("attachment-downloads-in-open-mode",
              "PDF_DOWNLOAD_DONE complete=1" in log
              and os.path.exists(dl3_file)
              and open(dl3_file, "rb").read() == PDF_BYTES)
        check("attachment-clean-exit", rc == 0 and "PDF_EXIT clean" in log,
              "rc=%s" % rc)
    finally:
        xvfb.terminate()
        server.shutdown()
    failed = [r for r in RESULTS if not r[1]]
    print("TEAM12-PDF %d PASS / %d FAIL" % (len(RESULTS) - len(failed), len(failed)))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
