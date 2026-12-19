#!/usr/bin/env python3
"""إثبات مرحلة 6 بتشغيل فعلي وتأكيدات PASS/FAIL.

تعليق تبويبات فعلي واستئناف، استرداد بعد قتل قسري،
PDF فعلي، وسائط محلية وكودكات/DRM، استيراد رسمي،
تحديث بجانب الحالي وتراجع، وحارس S23-01. لقطات
1280x800 في stage6-shots/. لا Brave ولا ويندوز هنا.
"""
import hashlib
import http.server
import json
import os
import shutil
import signal
import sqlite3
import subprocess
import sys
import threading
import time
import urllib.parse

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
# VIS-11: الافتراضي مضيف مرحلة 6 القديم (رجعي)، وONYX_BIN
# يشغّل نفس التغطية على مضيف مرحلة 7 الحالي.
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage6"))
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "stage6-shots")
PORT = 0  # منفذ عابر فريد لكل تشغيلة: لا تصادم فرق متوازية
# البروفايل على قرص لا tmpfs: أرشفة التحديث تكتب الثنائي
# كاملًا (13MB+) و/tmp صغير ممتلئ بفرق متوازية (CLOSE-06
# جعل فشل الأرشفة يوقف التثبيت بدل ابتلاعه).
PROFILE = os.path.expanduser(
    "~/.cache/onyx-stage6-profile-%d" % os.getpid())
FIX = "/tmp/onyx-stage6-fixtures-%d" % os.getpid()
BEACONS = []

ATTACK = """<!doctype html><html><head><meta charset=utf-8><title>attack</title>
</head><body><h1>external</h1>
<img src="onyx://reliability?action=suspend-inactive">
<iframe src="onyx://update?action=rollback"></iframe>
<script>window.open('onyx://import?action=bookmarks&path=/etc/passwd');
setTimeout(function(){location.href='onyx://settings?set=gpc_enabled:false';},600);
</script></body></html>"""

HEAVY = """<!doctype html><html><head><meta charset=utf-8>
<title>heavy</title></head><body><h1>heavy tab</h1><script>
window.keep = new Float64Array(8*1024*1024);
for (let i=0;i<window.keep.length;i+=4096) window.keep[i]=i;
document.title = 'heavy ' + location.search;
fetch('/heavy-loaded'+location.search);
</script></body></html>"""

DOC = """<!doctype html><html lang=ar dir=rtl><head><meta charset=utf-8>
<title>مستند اختبار PDF</title></head><body>
<h1>ONYX RUST — مستند PDF</h1><p>صفحة عربية RTL تُحفظ PDF فعليًا.</p>
</body></html>"""

MEDIA = """<!doctype html><html><head><meta charset=utf-8><title>media</title>
</head><body><h1>media test</h1>
<video id=v src="/clip.webm" muted autoplay loop width=640 height=360></video>
<pre id=out>probing</pre><script>
const v=document.getElementById('v');
v.addEventListener('playing',()=>fetch('/media-playing'));
const c=document.createElement('video');
const probe={
 h264:c.canPlayType('video/mp4; codecs="avc1.42E01E"'),
 aac:c.canPlayType('audio/mp4; codecs="mp4a.40.2"'),
 vp9:c.canPlayType('video/webm; codecs="vp9"'),
 av1:c.canPlayType('video/mp4; codecs="av01.0.05M.08"'),
 opus:c.canPlayType('audio/webm; codecs="opus"')};
async function eme(){
 if(!navigator.requestMediaKeySystemAccess) return 'no-api';
 try{ await navigator.requestMediaKeySystemAccess(
   'com.widevine.alpha',[{initDataTypes:['cenc'],
   videoCapabilities:[{contentType:'video/mp4; codecs="avc1.42E01E"'}]}]);
  return 'available'; }catch(e){ return 'unavailable'; }
}
eme().then(r=>{ probe.widevine=r;
 document.getElementById('out').textContent=JSON.stringify(probe,null,1);
 fetch('/codecs?'+new URLSearchParams(probe)); });
</script></body></html>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        body, ctype = b"ok", "text/html; charset=utf-8"
        if path == "/attack":
            body = ATTACK.encode()
        elif path == "/heavy":
            body = HEAVY.encode()
        elif path == "/doc":
            body = DOC.encode()
        elif path == "/media":
            body = MEDIA.encode()
        elif path == "/clip.webm":
            with open(os.path.join(FIX, "clip.webm"), "rb") as f:
                body = f.read()
            ctype = "video/webm"
        elif path in ("/media-playing", "/heavy-loaded", "/codecs"):
            BEACONS.append(self.path)
        elif path == "/set-cookie":
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Set-Cookie", "onyx_test=profileA; Path=/; Max-Age=3600")
            self.send_header("Content-Length", "2")
            self.end_headers()
            self.wfile.write(b"ok")
            return
        elif path == "/echo-cookie":
            BEACONS.append("/echo-cookie:" + self.headers.get("Cookie", ""))
            body = b"<title>echo</title>ok"
        elif path == "/titled":
            body = "<title>صفحة معنونة</title><h1>titled</h1>".encode()
        elif path in ("/setup.exe", "/CON", "/file.txt"):
            data = b"MZ-fake-installer" if path == "/setup.exe" else b"hello-download"
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Disposition",
                             'attachment; filename="%s"' % path[1:])
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
            return
        elif path == "/slow.bin":
            total = 400 * 1024
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Disposition",
                             'attachment; filename="slow.bin"')
            self.send_header("Content-Length", str(total))
            self.end_headers()
            sent = 0
            try:
                while sent < total:
                    chunk = b"x" * 8192
                    self.wfile.write(chunk)
                    self.wfile.flush()
                    sent += len(chunk)
                    time.sleep(0.25)
            except (BrokenPipeError, ConnectionResetError):
                pass
            return
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def run_host(display, args, shot=None, hold=10, profile=PROFILE):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=profile)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    if shot:
        time.sleep(max(1, hold - 3))
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
             "-video_size", "1280x800", "-i", display, "-frames:v", "1",
             os.path.join(SHOTS, shot)], env=env, check=False)
    try:
        out, _ = proc.communicate(timeout=hold + 60)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def read(name, profile=PROFILE):
    try:
        with open(os.path.join(profile, name)) as f:
            return f.read()
    except FileNotFoundError:
        return ""


def main():
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(PROFILE, ignore_errors=True)
    shutil.rmtree(FIX, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(FIX)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\ngpc_enabled=true\n")
    # وسائط محلية: WebM VP8/Opus مولّد محليًا
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi",
         "-i", "testsrc=size=640x360:rate=15:duration=3",
         "-f", "lavfi", "-i", "sine=frequency=440:duration=3",
         "-c:v", "libvpx", "-b:v", "300k", "-c:a", "libopus",
         "-shortest", os.path.join(FIX, "clip.webm")], check=True)
    # تجهيزات استيراد/تحديث
    with open(os.path.join(FIX, "Bookmarks"), "w") as f:
        json.dump({"roots": {"bookmark_bar": {
            "type": "folder", "name": "bar", "children": [
                {"type": "url", "name": "Imported A",
                 "url": "https://imported.example/"}]},
            "other": {"type": "folder", "name": "other", "children": []}}}, f)
    conn = sqlite3.connect(os.path.join(FIX, "History"))
    conn.execute("CREATE TABLE urls(id INTEGER PRIMARY KEY, url TEXT, "
                 "title TEXT, last_visit_time INTEGER)")
    # طابع Chrome حديث: القديم (2024) يقصّه احتفاظ السجل
    # الافتراضي 90 يومًا عند التحميل التالي (TEAM7-HOST)،
    # فالتجهيزة بتاريخ اليوم لا إضعاف لتأكيد الحفظ.
    chrome_now_us = int((time.time() + 11644473600) * 1000000)
    conn.execute("INSERT INTO urls VALUES(1,'https://history.example/',"
                 "'Hist',?)", (chrome_now_us,))
    conn.commit()
    conn.close()
    with open(os.path.join(FIX, "passwords.csv"), "w") as f:
        f.write("name,url,username,password\n"
                "Ex,https://vault.example/login,u1,secret-pass-6\n")
    pkg = b"onyx-stage6-package-v2"
    with open(os.path.join(FIX, "package.bin"), "wb") as f:
        f.write(pkg)
    with open(os.path.join(FIX, "manifest.json"), "w") as f:
        json.dump({"version": "0.2.0",
                   "sha256": hashlib.sha256(pkg).hexdigest(),
                   "size": len(pkg), "channel": "stable"}, f)
    with open(os.path.join(FIX, "package-bad.bin"), "wb") as f:
        f.write(b"tampered-package!!")

    global PORT
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    PORT = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (80 + os.getpid() % 8)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1)
    base = ["--width=1280", "--height=800", "--profile-dir=" + PROFILE,
            "--lang=ar"]
    failures = []

    def check(name, cond, detail=""):
        print(("PASS " if cond else "FAIL ") + name +
              (" " + detail if detail else ""))
        if not cond:
            failures.append(name)

    try:
        # 1) S23-01 على أسطح مرحلة 6
        code, out = run_host(display, base + ["--hold-seconds=13",
            "--url=http://127.0.0.1:%d/attack" % PORT], "01-attack-blocked.png", 13)
        check("S23-01 stage6 surfaces blocked from web",
              "INTERNAL_BLOCKED_FROM_WEB" in out
              and "INTERNAL_SUBRESOURCE_BLOCKED" in out)
        check("S23-01 gpc unchanged", "gpc_enabled=true" in read("profile.txt"))

        # 2) تعليق فعلي + استئناف عند التفعيل
        BEACONS.clear()
        # توقيت أوسع: المضيف الحالي يقيس حالة التبويب قبل
        # التعليق (S6-06) والحمل المشترك يؤخر التحميل؛
        # التفعيل بعد التعليق حتى يُثبت الاستئناف فعلًا.
        code, out = run_host(display, base + [
            "--hold-seconds=100", "--tabs=6",
            "--url-template=http://127.0.0.1:%d/heavy?i={i}" % PORT,
            "--suspend-idle-seconds=3", "--activate-after=80:2"],
            "02-suspended-tabs.png", 100)
        print(out[-2500:])
        check("tabs suspended actually", out.count("TAB_SUSPENDED") >= 4,
              "count=%d" % out.count("TAB_SUSPENDED"))
        check("suspended tab resumed on activate", "TAB_RESUMED" in out)
        check("session marks suspended", "\t1\n" in read("session.txt")
              or "TAB_SUSPENDED" in out)

        # 3) PDF فعلي
        pdf = os.path.join(FIX, "out.pdf")
        code, out = run_host(display, base + ["--hold-seconds=14",
            "--url=http://127.0.0.1:%d/doc" % PORT,
            "--pdf-out=" + pdf], "03-pdf-doc.png", 14)
        ok = os.path.exists(pdf) and open(pdf, "rb").read(4) == b"%PDF"
        check("pdf printed to file", "PDF_DONE ok=1" in out and ok,
              "size=%d" % (os.path.getsize(pdf) if os.path.exists(pdf) else 0))

        # 4) وسائط محلية + كودكات/DRM
        BEACONS.clear()
        code, out = run_host(display, base + ["--hold-seconds=14",
            "--url=http://127.0.0.1:%d/media" % PORT], "04-media.png", 14)
        codecs = [b for b in BEACONS if b.startswith("/codecs")]
        print("codecs beacon:", codecs)
        check("local media playing", "/media-playing" in BEACONS)
        check("codec/drm probe reported", bool(codecs))

        # 5) استيراد رسمي: إشارات/سجل/كلمات مرور CSV
        for action, path, expect in [
                ("bookmarks", os.path.join(FIX, "Bookmarks"),
                 "IMPORT_BOOKMARKS 1"),
                ("history", os.path.join(FIX, "History"), "IMPORT_HISTORY 1")]:
            q = urllib.parse.urlencode({"action": action, "path": path})
            code, out = run_host(display, base + ["--hold-seconds=8",
                "--url=onyx://import?" + q])
            check("import " + action, expect in out)
        q = urllib.parse.urlencode({
            "action": "passwords", "path": os.path.join(FIX, "passwords.csv"),
            "master": "master-pass-6", "confirm": "1"})
        code, out = run_host(display, base + ["--hold-seconds=13",
            "--url=onyx://import?" + q], "05-import.png", 13)
        # سر في query مرفوض (REV2-02): الاستيراد بنموذج POST
        # فقط، واختبار الوحدة يغطي نجاحه عبر قناة الجسم.
        check("import passwords secret query rejected",
              "IMPORT_PASSWORDS 1" not in out)
        check("vault no plaintext",
              "secret-pass-6" not in read("passwords.vault"))
        check("imported bookmark stored",
              "imported.example" in read("bookmarks.txt"))
        check("imported history stored",
              "history.example" in read("history.txt"))

        # 6) تحديث بجانب الحالي + رفض عبث + تراجع
        q = urllib.parse.urlencode({
            "action": "install", "confirm": "1",
            "manifest": os.path.join(FIX, "manifest.json"),
            "package": os.path.join(FIX, "package.bin")})
        code, out = run_host(display, base + ["--hold-seconds=13",
            "--url=onyx://update?" + q], "06-update.png", 13)
        check("update installed beside",
              "UPDATE_INSTALLED_BESIDE 0.2.0" in out
              and read("update/current.txt").strip() == "0.2.0")
        q = urllib.parse.urlencode({
            "action": "install", "confirm": "1",
            "manifest": os.path.join(FIX, "manifest.json"),
            "package": os.path.join(FIX, "package-bad.bin")})
        # بيان أحدث للعبث: نرفع الإصدار في بيان ثانٍ
        with open(os.path.join(FIX, "manifest3.json"), "w") as f:
            json.dump({"version": "0.3.0",
                       "sha256": hashlib.sha256(pkg).hexdigest(),
                       "size": len(pkg), "channel": "stable"}, f)
        q = urllib.parse.urlencode({
            "action": "install", "confirm": "1",
            "manifest": os.path.join(FIX, "manifest3.json"),
            "package": os.path.join(FIX, "package-bad.bin")})
        code, out = run_host(display, base + ["--hold-seconds=8",
            "--url=onyx://update?" + q])
        check("tampered update rejected, pointer kept",
              "UPDATE_REJECTED" in out
              and read("update/current.txt").strip() == "0.2.0")
        # VIS-08: علامة وحدها لا تكفي؛ زرع حزمة سابقة صالحة
        # ببيان وبصمة ثم التراجع ينجح.
        import hashlib as _hl
        prev_pkg = b"onyx-package-v1"
        prev_dir = os.path.join(PROFILE, "update/versions/0.1.0")
        os.makedirs(prev_dir, exist_ok=True)
        with open(os.path.join(prev_dir, "package.bin"), "wb") as f:
            f.write(prev_pkg)
        with open(os.path.join(prev_dir, "manifest.json"), "w") as f:
            json.dump({"version": "0.1.0",
                       "sha256": _hl.sha256(prev_pkg).hexdigest(),
                       "size": len(prev_pkg), "channel": "stable"}, f)
        code, out = run_host(display, base + ["--hold-seconds=8",
            "--url=onyx://update?action=rollback&confirm=1"])
        check("update rollback", "UPDATE_ROLLED_BACK 0.1.0" in out
              and read("update/current.txt").strip() == "0.1.0")

        # 7) صفحات الاعتمادية/إمكانية الوصول RTL
        code, out = run_host(display, base + ["--hold-seconds=14",
            "--url=onyx://reliability"], "07-reliability.png", 14)
        code, out = run_host(display, base + ["--hold-seconds=14",
            "--url=onyx://accessibility"], "08-accessibility.png", 14)

        # 8) استرداد بعد قتل قسري (انهيار محاكى)
        crash_profile = os.path.expanduser(
            "~/.cache/onyx-stage6-crash-profile-%d" % os.getpid())
        shutil.rmtree(crash_profile, ignore_errors=True)
        os.makedirs(crash_profile)
        with open(os.path.join(crash_profile, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=ar\n")
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=crash_profile)
        proc = subprocess.Popen(
            [BIN, "--width=1280", "--height=800",
             "--profile-dir=" + crash_profile, "--lang=ar",
             "--tabs=3",
             "--url-template=http://127.0.0.1:%d/heavy?i={i}" % PORT],
            cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True, start_new_session=True)
        # انتظار حدثي: لا قتل قبل حفظ جلسة كاملة فعلًا
        # (تحت حمل مشترك قد يتأخر الحفظ عن 12 ثانية).
        for _ in range(60):
            s = read("session.txt", crash_profile)
            if "clean=0" in s and s.count("heavy") >= 3:
                break
            time.sleep(1)
        os.killpg(proc.pid, signal.SIGKILL)
        out, _ = proc.communicate(timeout=20)
        session = read("session.txt", crash_profile)
        check("session saved before crash, unclean",
              "clean=0" in session and session.count("heavy") >= 3)
        code, out = run_host(display, [
            "--width=1280", "--height=800",
            "--profile-dir=" + crash_profile, "--lang=ar",
            "--hold-seconds=16"], "09-crash-recovery.png", 16,
            profile=crash_profile)
        print(out[-2000:])
        crashes = os.listdir(os.path.join(crash_profile, "crashes")) \
            if os.path.isdir(os.path.join(crash_profile, "crashes")) else []
        report = ""
        if crashes:
            report = read(os.path.join("crashes", crashes[0]), crash_profile)
        check("crash recovery restores tabs", "CRASH_RECOVERY" in out)
        check("crash report local only sanitized",
              bool(crashes) and "sent=false" in report
              and "heavy?i=" not in report)
        # إغلاق نظيف ثم استعادة عادية بلا تقرير جديد
        n_crashes = len(crashes)
        code, out = run_host(display, [
            "--width=1280", "--height=800",
            "--profile-dir=" + crash_profile, "--lang=ar",
            "--hold-seconds=9"], None, 9, profile=crash_profile)
        crashes2 = os.listdir(os.path.join(crash_profile, "crashes"))
        check("clean restore no new crash report",
              "SESSION_RESTORED" in out and len(crashes2) == n_crashes)
        # 9) إصلاحات S45: عزل خاصة/بروفايل، تنزيل حي/خطر، سجل
        s45 = os.path.expanduser(
            "~/.cache/onyx-s45-profile-%d" % os.getpid())
        shutil.rmtree(s45, ignore_errors=True)
        os.makedirs(s45)
        with open(os.path.join(s45, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=ar\n")
        with open(os.path.join(s45, "history.txt"), "w") as f:
            f.write("%d\thttps://keepme.example/\tKeepMe\n" % int(time.time()))
        base45 = ["--width=1280", "--height=800",
                  "--profile-dir=" + s45, "--lang=ar"]
        # خاصة: مسح من خاصة لا يمس سجل العادية (S45-01)
        code, out = run_host(display, base45 + ["--private",
            "--hold-seconds=9",
            "--url=onyx://clear-data?action=clear&range=all&history=on&cookies=on&confirm=1"],
            None, 9, profile=s45)
        check("S45-01 private clear does not touch normal history",
              "keepme.example" in read("history.txt", s45))
        # خاصة: تنزيل لا يكتب في العادية
        code, out = run_host(display, base45 + ["--private",
            "--hold-seconds=10",
            "--url=http://127.0.0.1:%d/file.txt" % PORT],
            None, 10, profile=s45)
        check("S45-01 private download not in normal profile",
              "file.txt" not in read("downloads.txt", s45)
              and not os.path.exists(os.path.join(s45, "downloads", "file.txt")),
              out[-400:])
        # سجل بطابع وعنوان + حذف بمدى ساعة (S45-04)
        code, out = run_host(display, base45 + ["--hold-seconds=10",
            "--url=http://127.0.0.1:%d/titled" % PORT], None, 10, profile=s45)
        hist = read("history.txt", s45)
        check("S45-04 history has timestamp and title",
              "HISTORY_RECORDED" in out and "/titled" in hist
              and hist.splitlines()[-1].split("\t")[0].isdigit(), hist[-200:])
        code, out = run_host(display, base45 + ["--hold-seconds=9",
            "--url=onyx://history?action=delete-range&range=hour&confirm=1"],
            None, 9, profile=s45)
        check("S45-04 history delete last hour works",
              "/titled" not in read("history.txt", s45)
              and "keepme.example" not in read("history.txt", s45))
        # خطر: setup.exe يُعلّق قبل الحفظ ثم تأكيد يحفظ (S45-03)
        code, out = run_host(display, base45 + ["--hold-seconds=16",
            "--url=http://127.0.0.1:%d/setup.exe" % PORT,
            "--navigate-after=6|onyx://downloads?action=confirm-dangerous&idx=0&confirm=1"],
            "10-downloads.png", 16, profile=s45)
        print(out[-1800:])
        check("S45-03 dangerous held before save",
              "DOWNLOAD_DANGEROUS_HELD" in out)
        check("S45-03 dangerous confirmed then saved",
              "DOWNLOAD_DANGEROUS_CONFIRMED" in out
              and os.path.exists(os.path.join(s45, "downloads", "setup.exe")))
        # CON اسم آمن
        code, out = run_host(display, base45 + ["--hold-seconds=10",
            "--url=http://127.0.0.1:%d/CON" % PORT], None, 10, profile=s45)
        check("S45-03 reserved name made safe",
              os.path.exists(os.path.join(s45, "downloads", "_CON")))
        # تنزيل حي: سجل عند البدء + إيقاف/استئناف بالمعرّف
        code, out = run_host(display, base45 + ["--hold-seconds=22",
            "--url=http://127.0.0.1:%d/slow.bin" % PORT,
            "--navigate-after=7|onyx://downloads?action=pause&idx=2"],
            None, 22, profile=s45)
        print(out[-1800:])
        dl = read("downloads.txt", s45)
        check("S45-03 live download recorded and paused by id",
              "slow.bin" in dl and "DOWNLOAD_CONTROL pause" in out, dl[-300:])
        # كوكيز: بروفايلان لا يتشاركان (S45-02)
        prof_b = "/tmp/onyx-s45-profile-b-%d" % os.getpid()
        shutil.rmtree(prof_b, ignore_errors=True)
        os.makedirs(prof_b)
        with open(os.path.join(prof_b, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=ar\n")
        base_b = ["--width=1280", "--height=800",
                  "--profile-dir=" + prof_b, "--lang=ar"]
        run_host(display, base45 + ["--hold-seconds=9",
            "--url=http://127.0.0.1:%d/set-cookie" % PORT], None, 9, profile=s45)
        BEACONS.clear()
        run_host(display, base_b + ["--hold-seconds=9",
            "--url=http://127.0.0.1:%d/echo-cookie" % PORT], None, 9, profile=prof_b)
        check("S45-02 cookies do not cross profiles",
              not any("profileA" in b for b in BEACONS), str(BEACONS))
        BEACONS.clear()
        run_host(display, base45 + ["--hold-seconds=9",
            "--url=http://127.0.0.1:%d/echo-cookie" % PORT], None, 9, profile=s45)
        check("S45-02 cookie kept in own profile",
              any("profileA" in b for b in BEACONS), str(BEACONS))
        # مسح ساعة من B لا يمس كوكيز A، ومسح كل الوقت من A يمسحها
        run_host(display, base_b + ["--hold-seconds=9",
            "--url=onyx://clear-data?action=clear&range=hour&cookies=on&confirm=1"],
            None, 9, profile=prof_b)
        BEACONS.clear()
        run_host(display, base45 + ["--hold-seconds=9",
            "--url=http://127.0.0.1:%d/echo-cookie" % PORT], None, 9, profile=s45)
        check("S45-02/05 clear hour in B keeps A cookies",
              any("profileA" in b for b in BEACONS), str(BEACONS))
        # استبدال خزنة ومسح ساعة يحفظها (S45-05/06): إنشاء
        # الخزنة بنموذج POST فقط، فنزرع ملفها كما لو أُنشئت.
        with open(os.path.join(s45, "passwords.vault"), "w") as f:
            f.write("vault-fixture-sealed")
        vault_before = read("passwords.vault", s45)
        code, out = run_host(display, base45 + ["--hold-seconds=9",
            "--url=onyx://passwords?action=create&master=other-pass-45"],
            None, 9, profile=s45)
        check("S45-06 vault overwrite rejected",
              read("passwords.vault", s45) == vault_before)
        code, out = run_host(display, base45 + ["--hold-seconds=9",
            "--url=onyx://clear-data?action=clear&range=hour&passwords=on&confirm=1&confirm_vault=1"],
            None, 9, profile=s45)
        check("S45-05 clear hour keeps vault",
              os.path.exists(os.path.join(s45, "passwords.vault")))
        # بحث إشارات/سجل عبر query العرض (S45-04): صفحة تفتح بلا خطأ
        code, out = run_host(display, base45 + ["--hold-seconds=9",
            "--url=onyx://history?q=keepme"], None, 9, profile=s45)
        # SEARCH_FIRST_RUN سجل إقلاع مشروع؛ المقصود ألا
        # يُعامل q كتنقّل بحث onyx://search.
        check("S45-04 history search query reaches page",
              "LOAD_END" in out and "onyx://search" not in out)

    finally:
        xvfb.terminate()
        server.shutdown()
    print("FAILURES:", failures if failures else "none")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
