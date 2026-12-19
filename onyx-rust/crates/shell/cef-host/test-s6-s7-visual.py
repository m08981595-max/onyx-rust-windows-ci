#!/usr/bin/env python3
"""أدلة تشغيل إصلاحات S6/S7 والتكافؤ البصري (محلي فقط).

S7-01 جلب وسائط Playlist فعلًا، S7-02 ترجمة طويلة بقطع،
S7-03 سر في رابط فعل لا يظهر سجلًا/جلسة، S7-04 لا HTML
داخلي في السجل، S7-07 مجلد خاصة 0700، S6-02 بوابة تأكيد
المضيف (مسح/تنزيل خطر)، وعمليات تبويب بصرية (تثبيت/
تجميع/نقل/عمودية/جانبية). خادم 127.0.0.1 فقط، لا مفاتيح
حقيقية، لا جهاز عبد الله.
"""
import glob
import http.server
import json
import os
import shutil
import stat
import subprocess
import sys
import threading
import time
import urllib.parse

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
PORT = 0  # منفذ عابر فريد لكل تشغيلة: لا تصادم فرق متوازية
PROFILE = "/tmp/onyx-s6s7-profile-%d" % os.getpid()
FIX = "/tmp/onyx-s6s7-fixtures-%d" % os.getpid()
MEDIA_GETS = []
TRANSLATE_Q = []

PAGE = """<!doctype html><html><head><title>media page</title></head>
<body><h1>media</h1><audio src="/tone.mp3" controls></audio></body></html>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype="text/html; charset=utf-8"):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Accept-Ranges", "bytes")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        if path == "/page":
            self._send(PAGE)
        elif path == "/tone.mp3":
            MEDIA_GETS.append(self.headers.get("Range", ""))
            with open(os.path.join(FIX, "tone.mp3"), "rb") as f:
                self._send(f.read(), "audio/mpeg")
        elif path == "/setup.exe":
            self._send(b"MZ-fake-installer", "application/octet-stream")
        elif path == "/set-cookie":
            body = b"<html><body>cookie set</body></html>"
            self.send_response(200)
            self.send_header("Set-Cookie", "probe=1; Path=/")
            self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        elif path == "/echo-cookie":
            self._send("cookie=" + self.headers.get("Cookie", ""))
        else:
            self._send("ok")

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        raw = self.rfile.read(length) if length else b""
        try:
            payload = json.loads(raw.decode() or "{}")
        except Exception:
            payload = {}
        if self.path == "/translate":
            q = payload.get("q", "")
            TRANSLATE_Q.append(q)
            self._send(json.dumps({"translatedText": "T:" + q},
                                   ensure_ascii=False),
                       "application/json; charset=utf-8")
        else:
            self._send("{}", "application/json")


RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(("PASS " if ok else "FAIL ") + name +
          (" | " + detail if detail else ""), flush=True)


def read(name):
    try:
        with open(os.path.join(PROFILE, name)) as f:
            return f.read()
    except FileNotFoundError:
        return ""


def main():
    global PORT
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    PORT = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    for d in (PROFILE, FIX):
        shutil.rmtree(d, ignore_errors=True)
        os.makedirs(d)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\nbookmarks_bar=true\n")
    with open(os.path.join(PROFILE, "stage7.txt"), "w") as f:
        f.write("translate_endpoint=http://127.0.0.1:%d/translate\n" % PORT)
        f.write("translate_target=ar\n")
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi",
         "-i", "sine=frequency=330:duration=3",
         os.path.join(FIX, "tone.mp3")], check=True)

    display = ":%d" % (140 + os.getpid() % 30)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    base = ["--width=1280", "--height=800", "--lang=ar", "--no-restore",
            "--profile-dir=" + PROFILE]

    def run(url, hold=10, extra=None):
        args = base + ["--hold-seconds=%d" % hold, "--url=" + url]
        if extra:
            args += extra
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=PROFILE)
        proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                                stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, text=True)
        try:
            out, _ = proc.communicate(timeout=hold + 45)
        except subprocess.TimeoutExpired:
            proc.kill()
            out, _ = proc.communicate()
        return out

    try:
        # بصري: عمليات تبويب + عمودية + جانبية
        out = run("onyx://newtab", hold=11,
                  extra=["--tabs=4", "--state=tabops"])
        check("visual tabops pin/group/move/sidebar",
              "TABOPS_DONE" in out and "TAB_PINNED" in out
              and "TAB_GROUPED" in out, out[-500:])

        # S7-01: إضافة وسائط ثم تشغيل يجلبها فعلًا
        media = urllib.parse.quote(
            "http://127.0.0.1:%d/tone.mp3" % PORT, safe="")
        out = run("onyx://playlist?action=add&url=" + media + "&title=tone",
                  hold=9)
        check("playlist add media", "PLAYLIST_ADDED" in out, out[-300:])
        before = len(MEDIA_GETS)
        out = run("onyx://playlist?play=0", hold=12)
        check("S7-01 playlist play fetches media",
              len(MEDIA_GETS) > before,
              "media_gets=%d" % (len(MEDIA_GETS) - before))

        # S7-02: ترجمة طويلة بقطع كاملة
        long_text = " ".join("word%d" % i for i in range(3000))
        with open(os.path.join(PROFILE, "translate-pending.txt"), "w") as f:
            f.write(long_text)
        TRANSLATE_Q.clear()
        out = run("onyx://translate?action=service&text=" +
                  urllib.parse.quote(long_text[:4000], safe=""), hold=14)
        sent = sum(len(q) for q in TRANSLATE_Q)
        check("S7-02 long translate chunked complete",
              len(TRANSLATE_Q) >= 3 and sent >= len(long_text) - 10
              and "chunks=" in out,
              "reqs=%d sent=%d want=%d" % (len(TRANSLATE_Q), sent,
                                           len(long_text)))
        check("S7-02 result merged all chunks",
              read("translate-result.txt").count("T:") >= 3)

        # S7-03/S7-04: سر رابط فعل لا سجل ولا جلسة ولا HTML
        secret = "SYNC-SECRET-PROBE-98765"
        q = ("onyx://sync?action=export&confirm=1&path="
             + urllib.parse.quote(os.path.join(FIX, "b.txt"), safe="")
             + "&passphrase=" + secret)
        out = run("onyx://newtab", hold=11,
                  extra=["--navigate-after=5|" + q])
        session = read("session.txt")
        check("S7-03 secret absent from host log", secret not in out)
        check("S7-03 secret absent from session.txt", secret not in session)
        check("S7-04 no data html body in log",
              "data:text/html" not in out and "%3Chtml" not in out)

        # S6-02: مسح كوكيز بلا تأكيد يرفضه المضيف
        out = run("onyx://clear-data?action=clear&range=all&cookies=on",
                  hold=9)
        check("S6-02 clear without confirm rejected in host",
              "CLEAR_HOST_REJECTED_NO_CONFIRM" in out
              and "CLEAR_COOKIES" not in out, out[-400:])
        out = run("onyx://clear-data?action=clear&range=hourr&cookies=on"
                  "&confirm=1", hold=9)
        check("S6-05 invalid range rejected in host",
              "CLEAR_HOST_REJECTED_INVALID_RANGE" in out
              and "CLEAR_COOKIES" not in out, out[-400:])

        # S6-02: تنزيل خطر بلا confirm لا يحفظ، وبـconfirm يحفظ
        dl = os.path.join(PROFILE, "downloads", "setup.exe")
        if os.path.exists(dl):
            os.remove(dl)
        out = run("http://127.0.0.1:%d/setup.exe" % PORT, hold=13,
                  extra=["--navigate-after=6|onyx://downloads?"
                         "action=confirm-dangerous"])
        check("S6-02 dangerous confirm without confirm=1 rejected",
              "DOWNLOAD_CONTROL_REJECTED_NO_CONFIRM" in out
              and not os.path.exists(dl), out[-400:])
        out = run("http://127.0.0.1:%d/setup.exe" % PORT, hold=13,
                  extra=["--navigate-after=6|onyx://downloads?"
                         "action=confirm-dangerous&confirm=1"])
        check("dangerous with confirm=1 saved",
              os.path.exists(dl), out[-400:])

        # S7-07: مجلد خاصة 0700 أثناء التشغيل
        priv_root = "/tmp/onyx-s6s7-privroot-%d" % os.getpid()
        shutil.rmtree(priv_root, ignore_errors=True)
        os.makedirs(priv_root)
        os.chmod(priv_root, 0o700)
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=PROFILE,
                   ONYX_PRIVATE_TMP_ROOT=priv_root)
        before_dirs = set(glob.glob(priv_root + "/onyx-private-*"))
        proc = subprocess.Popen(
            [BIN] + base + ["--hold-seconds=9", "--private",
                            "--url=onyx://newtab"],
            cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)
        mode = None
        for _ in range(30):
            time.sleep(0.5)
            new = set(glob.glob(priv_root + "/onyx-private-*")) - before_dirs
            if new:
                mode = stat.S_IMODE(os.stat(sorted(new)[0]).st_mode)
                break
        out, _ = proc.communicate(timeout=60)
        check("S7-07 private dir mode 0700", mode == 0o700,
              "mode=%s" % (oct(mode) if mode is not None else None))
    finally:
        xvfb.terminate()
        server.shutdown()

    passed = sum(1 for _, ok in RESULTS if ok)
    print("SUMMARY %d PASS / %d FAIL" % (passed, len(RESULTS) - passed))
    return 0 if passed == len(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
