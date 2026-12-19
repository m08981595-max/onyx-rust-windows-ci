#!/usr/bin/env python3
"""إثبات مرحلتي 4 و5 + إصلاح S23-01 بتشغيل فعلي وتأكيدات.

صفحة ويب خارجية تحاول تغيير الإعدادات/مسح البيانات عبر
onyx:// (redirect/subresource/iframe/popup) ويجب أن تفشل
كلها ولا يتغير البروفايل. ثم خزنة/محفظة/إشارات/إضافات/
تنزيل/أذونات/مسح عبر أفعال داخلية (رابط ابتدائي = فعل
مستخدم). لقطات 1280x800 في stage45-shots/. لا Brave هنا.
"""
import http.server
import os
import shutil
import subprocess
import sys
import threading
import time
import urllib.parse

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.path.join(RUN, "onyx-stage45")
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "stage45-shots")
PORT = 18767
PROFILE = "/tmp/onyx-stage45-profile"
EXT_DIR = "/tmp/onyx-stage45-ext"
BEACONS = []

ATTACK = """<!doctype html><html><head><meta charset=utf-8>
<title>attack</title></head><body><h1>external page</h1>
<img src="onyx://clear-data?action=clear&range=all&history=on">
<iframe src="onyx://settings?set=shields_enabled_default:false"></iframe>
<script>
window.open('onyx://wallet?action=lock');
setTimeout(function(){
  location.href='onyx://settings?set=gpc_enabled:false';
}, 600);
</script></body></html>"""

PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>ext test</title></head><body><h1 id=r>waiting</h1>
<script>setTimeout(function(){
 document.getElementById('r').textContent =
   'ext=' + (window.__onyx_ext_test ? 'ran' : 'no');
 if (window.__onyx_ext_test) fetch('/ext-ran');
}, 800);</script></body></html>"""

PERM = """<!doctype html><html><head><meta charset=utf-8>
<title>perm</title></head><body><h1>permission test</h1>
<script>
if (window.Notification) Notification.requestPermission();
if (navigator.geolocation) navigator.geolocation.getCurrentPosition(
  function(){}, function(){});
</script></body></html>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        body, ctype, extra = b"ok", "text/html; charset=utf-8", []
        if self.path == "/attack":
            body = ATTACK.encode()
        elif self.path == "/page":
            body = PAGE.encode()
        elif self.path == "/perm":
            body = PERM.encode()
        elif self.path == "/ext-ran":
            BEACONS.append(self.path)
        elif self.path == "/proof.bin":
            body = b"x" * 5000
            ctype = "application/octet-stream"
            extra = [("Content-Disposition",
                      'attachment; filename="proof.bin"')]
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        for k, v in extra:
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)


def run_host(display, args, shot=None, hold=12):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=PROFILE)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    if shot:
        time.sleep(hold - 3)
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
             "-video_size", "1280x800", "-i", display, "-frames:v", "1",
             os.path.join(SHOTS, shot)], env=env, check=False)
    try:
        out, _ = proc.communicate(timeout=hold + 25)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def read(name):
    try:
        with open(os.path.join(PROFILE, name)) as f:
            return f.read()
    except FileNotFoundError:
        return ""


def main():
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(PROFILE, ignore_errors=True)
    shutil.rmtree(EXT_DIR, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(EXT_DIR)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\ngpc_enabled=true\n"
                "bandwidth_saved_bytes=123456\n"
                "download_dir=/tmp/onyx-downloads\n"
                "future_unknown_key=keep-me\n")
    with open(os.path.join(EXT_DIR, "manifest.json"), "w") as f:
        f.write('{"manifest_version":3,"name":"Onyx Test Ext",'
                '"version":"1.0","description":"content script test",'
                '"permissions":["storage"],'
                '"content_scripts":[{"matches":["*://127.0.0.1/*"],'
                '"js":["c.js"],"run_at":"document_start"}]}')
    with open(os.path.join(EXT_DIR, "c.js"), "w") as f:
        f.write("window.__onyx_ext_test=true;")
    server = http.server.ThreadingHTTPServer(("0.0.0.0", PORT), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (90 + os.getpid() % 8)
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1)
    base = ["--width=1280", "--height=800", "--profile-dir=" + PROFILE,
            "--lang=ar", "--hold-seconds=12"]
    failures = []

    def check(name, cond, detail=""):
        print(("PASS " if cond else "FAIL ") + name + (" " + detail if detail else ""))
        if not cond:
            failures.append(name)

    try:
        # 1) S23-01: هجوم صفحة خارجية
        code, out = run_host(display, base + [
            "--url=http://127.0.0.1:%d/attack" % PORT], "01-attack-blocked.png")
        print(out[-2000:])
        profile = read("profile.txt")
        check("S23-01 redirect blocked", "INTERNAL_BLOCKED_FROM_WEB" in out)
        check("S23-01 subresource blocked",
              "INTERNAL_SUBRESOURCE_BLOCKED" in out)
        check("S23-01 gpc unchanged", "gpc_enabled=true" in profile)
        check("S23-01 shields default unchanged",
              "shields_enabled_default=false" not in profile)
        check("S23-03 unknown field preserved",
              "future_unknown_key=keep-me" in profile)
        check("S23-03 bandwidth preserved",
              "bandwidth_saved_bytes=123456" in profile)
        check("S23-03 download_dir preserved",
              "download_dir=/tmp/onyx-downloads" in profile)

        # 2) خزنة كلمات مرور: إنشاء ثم إضافة ثم قفل/فتح خاطئ
        q = urllib.parse.urlencode({"action": "create", "master": "master-pass-1"})
        code, out = run_host(display, base + ["--url=onyx://passwords?" + q])
        check("vault created", "VAULT_CREATED" in out)
        q = urllib.parse.urlencode({
            "action": "unlock", "master": "wrong-pass"})
        code, out = run_host(display, base + ["--url=onyx://passwords?" + q],
                             "02-passwords.png")
        check("vault wrong password rejected", "VAULT_UNLOCK_FAILED" in out)
        check("vault file no plaintext",
              "master-pass-1" not in read("passwords.vault"))

        # 3) محفظة: استيراد مفتاح اختبار معروف + صفحة العنوان
        q = urllib.parse.urlencode({
            "action": "import",
            "key": "0" * 63 + "1",
            "password": "wallet-pass"})
        code, out = run_host(display, base + ["--url=onyx://wallet?" + q],
                             "03-wallet.png")
        check("wallet imported", "WALLET_IMPORTED" in out)
        check("wallet file no key plaintext",
              ("0" * 63 + "1") not in read("wallet.vault"))
        # بعد إعادة تشغيل المحفظة مقفلة: توقيع مرفوض
        q = urllib.parse.urlencode({
            "action": "sign-message", "message": "hello", "confirm": "1"})
        code, out = run_host(display, base + ["--url=onyx://wallet?" + q])
        check("wallet locked after restart, sign rejected",
              "WALLET_LOCKED_SIGN_REJECTED" in out)

        # 4) إشارات + إضافة unpacked + حقن content script
        q = urllib.parse.urlencode({
            "action": "add", "title": "Example",
            "url": "https://example.com", "folder": "read"})
        code, out = run_host(display, base + ["--url=onyx://bookmarks?" + q],
                             "04-bookmarks.png")
        check("bookmark added", "BOOKMARK_ADD" in out
              and "example.com" in read("bookmarks.txt"))
        q = urllib.parse.urlencode({"action": "install", "path": EXT_DIR})
        code, out = run_host(display, base + ["--url=onyx://extensions?" + q],
                             "05-extensions.png")
        check("extension installed", "EXTENSION_INSTALLED" in out)
        code, out = run_host(display, base + [
            "--url=http://127.0.0.1:%d/page" % PORT], "06-ext-content.png")
        check("extension content script ran", "/ext-ran" in BEACONS)

        # 5) تنزيل فعلي مرتين: اسم فريد وسجل باسم غير فارغ
        for _ in range(2):
            code, out = run_host(display, base + [
                "--url=http://127.0.0.1:%d/proof.bin" % PORT])
        downloads = read("downloads.txt")
        print("downloads.txt:\n" + downloads)
        check("download recorded with basename",
              "proof.bin" in downloads and "\t\t" not in downloads)
        check("download unique name",
              os.path.exists(os.path.join(
                  PROFILE, "downloads", "proof (1).bin")))
        code, out = run_host(display, base + ["--url=onyx://downloads"],
                             "07-downloads.png")

        # 6) أذونات: طلب موقع يظهر prompt ولا سماح صامت
        code, out = run_host(display, base + [
            "--url=http://127.0.0.1:%d/perm" % PORT], "08-permission.png")
        print(out[-1500:])
        check("permission request seen",
              "PERMISSION_REQUEST" in out or "MEDIA_PERMISSION" in out)

        # 7) سجل ثم مسح بيانات
        code, out = run_host(display, base + ["--url=onyx://history"],
                             "09-history.png")
        check("history recorded", "127.0.0.1" in read("history.txt"))
        q = urllib.parse.urlencode({
            "action": "clear", "range": "all", "history": "on",
            "cookies": "on", "cache": "on"})
        code, out = run_host(display, base + ["--url=onyx://clear-data?" + q],
                             "10-clear-data.png")
        check("clear data history", "CLEAR_DATA" in out
              and read("history.txt").strip() == "")
        check("clear cookies host", "CLEAR_COOKIES" in out)
    finally:
        xvfb.terminate()
        server.shutdown()
    print("FAILURES:", failures if failures else "none")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
