#!/usr/bin/env python3
"""اختبار CONF1 لمضيف ONYX RUST (محلي فقط، خادم 127.0.0.1).

يتحقق من عيوب متقاطعة باقية في المراجعات:
- S6-04: إقلاع خاصة وحده لا يلمس شجرة بروفايل العادية
  (profile.txt/downloads.txt/cef-cache) إطلاقًا.
- S6-08: معرّف سجل تنزيل جديد لا يتصادم مع صف قديم
  بمعرّف CEF مكرر، واستئناف بعد إعادة تشغيل يعيد استعمال
  صفه بلا ازدواج، وإلغاء يحفظ الاسم والبايتات.
- S6-09: عنوان COM1 يحفظ PDF باسم _COM1.pdf.
- لا query تنزيل (رمز) في سجل المضيف.
لا جهاز عبد الله، لا تثبيت/نشر، لا مفاتيح حقيقية.
"""
import hashlib
import http.server
import os
import shutil
import subprocess
import sys
import threading
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
PORT = 18791
BASE = "/tmp/onyx-conf1"
HOME = BASE + "-home"


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype, extra=None):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        path = self.path.split("?")[0]
        if path == "/plain":
            self._send("<!doctype html><title>Plain</title><h1>plain</h1>",
                       "text/html")
        elif path == "/com1":
            self._send("<!doctype html><title>COM1</title><h1>com1</h1>",
                       "text/html")
        elif path == "/file.txt":
            self._send(b"hello-download", "text/plain",
                       {"Content-Disposition": "attachment; filename=file.txt"})
        elif path == "/file2.txt":
            self._send(b"resumed-download-body", "text/plain",
                       {"Content-Disposition": "attachment; filename=file2.txt"})
        elif path == "/slow.bin":
            body_len = 1024 * 1024
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Length", str(body_len))
            self.send_header("Content-Disposition",
                             "attachment; filename=slow.bin")
            self.end_headers()
            try:
                self.wfile.write(b"x" * (256 * 1024))
                self.wfile.flush()
                time.sleep(25)
                self.wfile.write(b"y" * (body_len - 256 * 1024))
            except (BrokenPipeError, ConnectionResetError):
                pass
        else:
            self._send("ok", "text/plain")


def run_host(display, profile, args, hold=12):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=profile,
               HOME=HOME)
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800", "--lang=ar", "--no-restore",
         "--profile-dir=" + profile, "--hold-seconds=%d" % hold] + args,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    lines = []

    def reader():
        for line in proc.stdout:
            lines.append(line.rstrip())

    th = threading.Thread(target=reader, daemon=True)
    th.start()
    try:
        proc.wait(timeout=hold + 60)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    th.join(timeout=5)
    return "\n".join(lines)


def tree_snapshot(root):
    snap = {}
    for dirpath, _dirs, files in os.walk(root):
        for name in files:
            path = os.path.join(dirpath, name)
            with open(path, "rb") as f:
                snap[os.path.relpath(path, root)] = hashlib.sha256(
                    f.read()).hexdigest()
    return snap


def download_rows(profile):
    path = os.path.join(profile, "downloads.txt")
    if not os.path.exists(path):
        return []
    with open(path) as f:
        return [line.rstrip("\n").split("\t") for line in f if line.strip()]


def fresh_profile(name):
    profile = BASE + "-" + name
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n")
    return profile


def main():
    results = []

    def check(name, ok, detail=""):
        results.append((name, bool(ok)))
        print(("PASS " if ok else "FAIL ") + name +
              (" " + detail if detail else ""), flush=True)

    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (220 + os.getpid() % 20)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    shutil.rmtree(HOME, ignore_errors=True)
    os.makedirs(HOME)
    try:
        # 1) S6-04: إقلاع خاصة لا يلمس بروفايل العادية.
        profile = fresh_profile("private")
        with open(os.path.join(profile, "downloads.txt"), "w") as f:
            f.write("1\t1700000000\thttp://127.0.0.1/old\told.txt\t5\t5\t"
                    "in_progress\n")
        with open(os.path.join(profile, "permissions.txt"), "w") as f:
            f.write("https://example.com\tcamera\tblock\n")
        before = tree_snapshot(profile)
        out = run_host(display, profile,
                       ["--private",
                        "--url=http://127.0.0.1:%d/plain" % PORT], hold=12)
        after = tree_snapshot(profile)
        check("private window shown", "WINDOW_SHOWN" in out and
              "private" in out)
        check("private launch leaves normal profile tree untouched",
              before == after,
              "changed=%s" % sorted(set(before.items()) ^
                                     set(after.items()))[:5])

        # 2) S6-08: معرّف سجل جديد لا يكتب فوق صف قديم id=1،
        #    ولا رمز query في السجل.
        profile = fresh_profile("dlid")
        with open(os.path.join(profile, "downloads.txt"), "w") as f:
            f.write("1\t1700000000\thttp://127.0.0.1/old\told.txt\t5\t5\t"
                    "complete\n")
        out = run_host(
            display, profile,
            ["--url=http://127.0.0.1:%d/file.txt?token=SECRETTOKEN" % PORT],
            hold=14)
        rows = download_rows(profile)
        old = [r for r in rows if len(r) >= 7 and r[3] == "old.txt"]
        new = [r for r in rows if len(r) >= 7 and r[3] == "file.txt"]
        check("old download row preserved", len(old) == 1 and
              old[0][0] == "1" and old[0][6] == "complete", str(rows))
        check("new download row has fresh record id and completes",
              len(new) == 1 and new[0][0] != "1" and
              new[0][6] == "complete", str(rows))
        check("download query token absent from host log",
              "SECRETTOKEN" not in out)

        # 3) S6-08: استئناف صف منقطع يعيد استعماله بلا ازدواج.
        profile = fresh_profile("resume")
        with open(os.path.join(profile, "downloads.txt"), "w") as f:
            f.write("7\t1700000000\thttp://127.0.0.1:%d/file2.txt\t"
                    "file2.txt\t3\t21\tinterrupted\n" % PORT)
        out = run_host(
            display, profile,
            ["--url=http://127.0.0.1:%d/plain" % PORT,
             "--navigate-after=5|onyx://downloads?action=resume&idx=0"],
            hold=18)
        rows = download_rows(profile)
        check("resume reuses same row, no duplicate",
              len(rows) == 1 and rows[0][0] == "7" and
              rows[0][6] == "complete", str(rows))

        # 4) S6-08: إلغاء تنزيل جارٍ يحفظ الاسم والبايتات.
        profile = fresh_profile("cancel")
        out = run_host(
            display, profile,
            ["--url=http://127.0.0.1:%d/slow.bin" % PORT,
             "--navigate-after=6|onyx://downloads?action=cancel"
             "&confirm=1&idx=0"],
            hold=18)
        rows = download_rows(profile)
        check("cancel keeps name and received bytes",
              len(rows) == 1 and rows[0][3] == "slow.bin" and
              int(rows[0][4]) > 0 and rows[0][6] == "canceled",
              str(rows))

        # 5) S6-09: عنوان COM1 -> _COM1.pdf لا COM1.pdf.
        profile = fresh_profile("pdf")
        out = run_host(
            display, profile,
            ["--url=http://127.0.0.1:%d/com1" % PORT,
             "--navigate-after=5|onyx://reliability?action=print-pdf"],
            hold=16)
        downloads = os.path.join(profile, "downloads")
        names = os.listdir(downloads) if os.path.isdir(downloads) else []
        check("pdf reserved COM1 name escaped",
              "_COM1.pdf" in names and "COM1.pdf" not in names, str(names))
    finally:
        xvfb.terminate()
        server.shutdown()
    passed = sum(1 for _n, ok in results if ok)
    print("conf1-host: %d PASS / %d FAIL" % (passed, len(results) - passed))
    return 0 if passed == len(results) else 1


if __name__ == "__main__":
    sys.exit(main())
