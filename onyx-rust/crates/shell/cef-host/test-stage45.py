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
# IMMRR-01: لا ثنائي افتراضي صامت أبدًا — فشل مغلق
# فوري معلن بلا ثنائي صريح (ONYX_BIN أولًا، ثم متغير
# هذا المجس الصريح التاريخي إن وجد)، وإعلان المسار
# والبصمة والحجم والمصدر في أول سجل والتحقق أن
# الملف موجود وقابل للتنفيذ وهويته ONYX (IMMRRR-01/02) قبل أي إطلاق.
def _onyx_bin():
    import hashlib as _h
    import os as _o
    import re as _re
    import subprocess as _sp
    import sys as _s
    import tempfile as _tf

    # IMMRRR-01: هوية ONYX قبل أي سيناريو — سحر ELF/MZ
    # وعلامة إصدار ONYX RUST داخل الثنائي أولًا (فلا
    # يُستدعى منفذ غريب/سكربت أصلًا)، ثم استدعاء
    # --version آمن (بيئة نظيفة، HOME مؤقت، بلا شبكة
    # ولا بروفايل؛ المضيف يجيب قبل CEF) يجب أن يطابق
    # العلامة نفسها. غير ذلك فشل مغلق معلن rc=2.
    # IMMRRR-02: أي متغير ثنائي معروف مضبوط فارغًا أو
    # مسافات فشل مغلق ONYX_BIN_REQUIRED بلا سقوط
    # لمتغير تاريخي وبلا تجاهل صامت.
    _IDENT = _re.compile(
        rb"ONYX RUST (?:native shell|stage[0-9]+(?:-[0-9]+)?"
        rb" CEF host|pdf CEF host) \(CEF [0-9]+ / "
        rb"Chromium [0-9]+\)")
    _KNOWN = ("ONYX_BIN", "ONYX_STAGE7_BIN",
              "ONYX_STAGE6_BIN", "ONYX_SOAK_BIN",
              "ONYX_SOAK_HOST_BIN", "ONYX_PDF_BIN",
              "ONYX_SHELL_BIN", "ONYX_RUST_BIN",
              "ONYX_HEADLESS_SHELL", "CHROME_BIN")

    def _fail(_msg):
        print(_msg, flush=True)
        _s.exit(2)

    def _verify(_p, _v):
        _p = _o.path.abspath(_o.path.expanduser(_p.strip()))
        if not (_o.path.isfile(_p) and _o.access(_p, _o.X_OK)):
            _fail("FAIL ONYX_BIN_NOT_EXECUTABLE var=%s path=%s"
                  % (_v, _p))
        _d = _h.sha256()
        _magic = b""
        _marks = set()
        _tail = b""
        with open(_p, "rb") as _f:
            for _c in iter(lambda: _f.read(1 << 20), b""):
                if not _magic:
                    _magic = _c[:4]
                _d.update(_c)
                _buf = _tail + _c
                _marks.update(m.group(0)
                              for m in _IDENT.finditer(_buf))
                _tail = _buf[-128:]
        _sha = _d.hexdigest()
        _size = _o.path.getsize(_p)
        if _magic[:4] != b"\x7fELF" and _magic[:2] != b"MZ":
            _fail("FAIL ONYX_BIN_NOT_ONYX var=%s path=%s "
                  "reason=not-a-native-binary sha256 %s "
                  "size %d (IMMRRR-01)"
                  % (_v, _p, _sha, _size))
        if not _marks:
            _fail("FAIL ONYX_BIN_NOT_ONYX var=%s path=%s "
                  "reason=identity-marker-missing sha256 %s "
                  "size %d (IMMRRR-01)"
                  % (_v, _p, _sha, _size))
        # IMMRRRR-02 + IMMRRRRR-01: سقف 4096 بايت لكل
        # تيار ومهلة 10ث، واحتواء شجرة كاملة على
        # Linux: المجس يجعل نفسه child subreaper
        # (prctl بلا صلاحيات خاصة) قبل الاستدعاء
        # فيرث اليتامى — ومنهم ابن setsid الهارب من
        # مجموعة العملية وأحفاده — ثم تتبع /proc
        # بالأبوة وإيقاف SIGSTOP ثم SIGKILL للشجرة
        # كلها عند الفائض/المهلة/بقاء عملية بعد خروج
        # ناجح، ومسح أخير يعلن survivors. فشل prctl
        # على Linux فشل مغلق قبل أي استدعاء. خارج
        # Linux الاحتواء مجموعة عملية فقط وابن
        # setsid حدّ معلن containment=
        # process-group-only، لا ادعاء مطلق،
        # وsurvivors=unknown هناك (IMMRRRRRR-01:
        # لا مسح فلا صفر غير مقاس في أي رسالة
        # أو سطر BIN؛ العدد على Linux وحده).
        _CAP = 4096
        _out = b""
        _rc = None
        _contain = "process-group-only"
        _survivors = []
        _surv = "unknown"
        _linux = False
        _leftover = False
        _prev_sub = None
        _libc = None
        try:
            import signal as _sig
            import threading as _th
            import time as _time
            _linux = _s.platform.startswith("linux")
            if _linux:
                import ctypes as _ct
                _libc = _ct.CDLL(None, use_errno=True)
                _val = _ct.c_int(0)
                if (_libc.prctl(37, _ct.byref(_val),
                                0, 0, 0) != 0
                        or _libc.prctl(36, 1, 0, 0, 0) != 0):
                    _fail("FAIL ONYX_BIN_NOT_ONYX var=%s "
                          "path=%s reason="
                          "version-containment-unavailable "
                          "sha256 %s size %d "
                          "(IMMRRRRR-01)"
                          % (_v, _p, _sha, _size))
                _prev_sub = _val.value
                _contain = "linux-subreaper"

            def _restore_sub():
                if _prev_sub is not None and _libc is not None:
                    try:
                        _libc.prctl(36, _prev_sub, 0, 0, 0)
                    except Exception:
                        pass

            def _procs():
                # pid -> (ppid, state, starttime)
                _r = {}
                try:
                    _names = _o.listdir("/proc")
                except Exception:
                    return _r
                for _n in _names:
                    if not _n.isdigit():
                        continue
                    try:
                        with open("/proc/%s/stat" % _n,
                                  "rb") as _fh:
                            _raw = _fh.read()
                        _rest = _raw.rsplit(b")", 1)[1].split()
                        _r[int(_n)] = (
                            int(_rest[1]),
                            _rest[0].decode("ascii", "replace"),
                            int(_rest[19]))
                    except Exception:
                        continue
                return _r

            _me = _o.getpid()
            _before = set(
                (_pid, _inf[2])
                for _pid, _inf in _procs().items()
                if _inf[0] == _me)
            with _tf.TemporaryDirectory(
                    prefix="onyx-ident-") as _td:
                _proc = _sp.Popen(
                    [_p, "--version"], stdin=_sp.DEVNULL,
                    stdout=_sp.PIPE, stderr=_sp.PIPE,
                    cwd=_td,
                    env={"PATH": "/usr/bin:/bin",
                         "HOME": _td},
                    start_new_session=(_o.name == "posix"))

                def _tree():
                    # أحفاد _proc + يتامى تبنّاهم المجس
                    # (أبناء مباشرون لم يكونوا قبل
                    # الاستدعاء)؛ بلا _proc نفسه.
                    _all = _procs()
                    _kids = {}
                    for _pid, _inf in _all.items():
                        _kids.setdefault(_inf[0], []).append(_pid)
                    _seen = set()
                    _front = []
                    for _pid in _kids.get(_proc.pid, []):
                        if _pid not in _seen:
                            _seen.add(_pid)
                            _front.append(_pid)
                    for _pid in _kids.get(_me, []):
                        if (_pid != _proc.pid
                                and (_pid, _all[_pid][2])
                                not in _before
                                and _pid not in _seen):
                            _seen.add(_pid)
                            _front.append(_pid)
                    while _front:
                        for _pid in _kids.get(_front.pop(), []):
                            if (_pid != _proc.pid
                                    and _pid not in _seen):
                                _seen.add(_pid)
                                _front.append(_pid)
                    return {_pid: _all[_pid] for _pid in _seen
                            if _pid in _all}

                def _signal(_pid, _start, _signum):
                    # تحقق starttime قبل الإشارة حتى لا
                    # تصيب pid أُعيد استعماله.
                    try:
                        with open("/proc/%d/stat" % _pid,
                                  "rb") as _fh:
                            _rest = _fh.read().rsplit(
                                b")", 1)[1].split()
                        if int(_rest[19]) != _start:
                            return
                        _o.kill(_pid, _signum)
                    except Exception:
                        pass

                def _reap(_tmap):
                    for _pid, _inf in list(_tmap.items()):
                        if _inf[1] == "Z" and _inf[0] == _me:
                            try:
                                _o.waitpid(_pid, _o.WNOHANG)
                            except Exception:
                                pass

                def _sweep(_grace=5.0):
                    # SIGSTOP للشجرة، إعادة مسح لمن
                    # وُلد قبل الإيقاف، SIGKILL عند
                    # الاستقرار، وتكرار حتى الفراغ أو
                    # انتهاء المهلة؛ يرجع الناجين.
                    if not _linux:
                        return []
                    _end = _time.monotonic() + _grace
                    while True:
                        _t = _tree()
                        _reap(_t)
                        _t = _tree()
                        _live = {_pid: _inf for _pid, _inf
                                 in _t.items()
                                 if _inf[1] != "Z"}
                        if not _live:
                            return []
                        for _pid, _inf in _live.items():
                            _signal(_pid, _inf[2], _sig.SIGSTOP)
                        _t2 = _tree()
                        _new = [_pid for _pid, _inf in _t2.items()
                                if _inf[1] != "Z"
                                and _pid not in _live]
                        if _new and _time.monotonic() < _end:
                            continue
                        for _pid, _inf in _t2.items():
                            if _inf[1] != "Z":
                                _signal(_pid, _inf[2],
                                        _sig.SIGKILL)
                        if _time.monotonic() >= _end:
                            _t3 = _tree()
                            _reap(_t3)
                            return sorted(
                                _pid for _pid, _inf in _t3.items()
                                if _inf[1] != "Z")
                        _time.sleep(0.02)

                def _kill():
                    try:
                        if _o.name == "posix":
                            _o.killpg(_proc.pid, _sig.SIGKILL)
                        else:
                            _proc.kill()
                    except Exception:
                        pass
                    if _linux:
                        for _pid, _inf in _tree().items():
                            if _inf[1] != "Z":
                                _signal(_pid, _inf[2],
                                        _sig.SIGKILL)

                _bufs = {"stdout": bytearray(),
                         "stderr": bytearray()}
                _overflow = []

                def _drain(_fh, _name):
                    try:
                        while True:
                            _room = _CAP + 1 - len(_bufs[_name])
                            if _room <= 0:
                                break
                            _chunk = _o.read(
                                _fh.fileno(),
                                min(8192, _room))
                            if not _chunk:
                                break
                            _bufs[_name] += _chunk
                            if len(_bufs[_name]) > _CAP:
                                _overflow.append(_name)
                                _kill()
                                break
                    except Exception:
                        pass

                _threads = [
                    _th.Thread(target=_drain, daemon=True,
                               args=(_proc.stdout, "stdout")),
                    _th.Thread(target=_drain, daemon=True,
                               args=(_proc.stderr, "stderr"))]
                for _t in _threads:
                    _t.start()
                _deadline = _time.monotonic() + 10
                _timed_out = False
                try:
                    _rc = _proc.wait(timeout=10)
                except Exception:
                    _timed_out = True
                    _kill()
                    try:
                        _rc = _proc.wait(timeout=5)
                    except Exception:
                        pass
                if _overflow or _timed_out:
                    # مسح فوري: أنبوب ممسوك بابن setsid
                    # يُغلق بقتل الشجرة لا بانتظار المهلة.
                    _survivors = _sweep()
                    for _t in _threads:
                        _t.join(timeout=2.0)
                else:
                    while (any(_t.is_alive() for _t in _threads)
                           and not _overflow
                           and _time.monotonic() < _deadline):
                        for _t in _threads:
                            _t.join(timeout=0.1)
                    if _overflow:
                        _survivors = _sweep()
                        for _t in _threads:
                            _t.join(timeout=2.0)
                    if any(_t.is_alive() for _t in _threads):
                        # أنبوب ممسوك بعد خروج العملية حتى
                        # المهلة: فشل مهلة معلن كما قبل،
                        # والمسح يقتل الممسك ولو setsid.
                        _timed_out = True
                        _kill()
                        _survivors = _sweep()
                        for _t in _threads:
                            _t.join(timeout=2.0)
                _out = bytes(_bufs["stdout"])
                if _linux and not _overflow and not _timed_out:
                    # عملية باقية بعد خروج ناجح (ابن
                    # setsid فاصل الأنابيب): مهلة خروج
                    # طبيعي قصيرة، ثم قتل وفشل مغلق.
                    _gend = _time.monotonic() + 1.0
                    while True:
                        _t = _tree()
                        _reap(_t)
                        _live = [_pid for _pid, _inf
                                 in _tree().items()
                                 if _inf[1] != "Z"]
                        if not _live:
                            break
                        if _time.monotonic() >= _gend:
                            _leftover = True
                            _survivors = _sweep()
                            break
                        _time.sleep(0.05)
                elif _linux:
                    _again = _sweep(_grace=2.0)
                    if _again:
                        _survivors = _again
                if _linux:
                    _surv = str(len(_survivors))
                _restore_sub()
                if _overflow:
                    _fail("FAIL ONYX_BIN_NOT_ONYX var=%s "
                          "path=%s reason="
                          "version-output-too-large "
                          "stream=%s limit=%d timeout=10 "
                          "containment=%s survivors=%s "
                          "sha256 %s size %d "
                          "(IMMRRRR-02/IMMRRRRR-01)"
                          % (_v, _p, _overflow[0], _CAP,
                             _contain, _surv,
                             _sha, _size))
                if _timed_out:
                    _fail("FAIL ONYX_BIN_NOT_ONYX var=%s "
                          "path=%s reason=version-timeout "
                          "timeout=10 limit=%d "
                          "containment=%s survivors=%s "
                          "sha256 %s size %d "
                          "(IMMRRRR-02/IMMRRRRR-01)"
                          % (_v, _p, _CAP, _contain,
                             _surv, _sha, _size))
                if _leftover:
                    _fail("FAIL ONYX_BIN_NOT_ONYX var=%s "
                          "path=%s reason="
                          "version-leftover-process "
                          "timeout=10 limit=%d "
                          "containment=%s survivors=%s "
                          "sha256 %s size %d (IMMRRRRR-01)"
                          % (_v, _p, _CAP, _contain,
                             _surv, _sha, _size))
        except SystemExit:
            raise
        except Exception as _e:
            if _libc is not None and _prev_sub is not None:
                try:
                    _libc.prctl(36, _prev_sub, 0, 0, 0)
                except Exception:
                    pass
            _fail("FAIL ONYX_BIN_NOT_ONYX var=%s path=%s "
                  "reason=version-call-failed:%s "
                  "containment=%s survivors=%s "
                  "sha256 %s size %d (IMMRRR-01)"
                  % (_v, _p, type(_e).__name__, _contain,
                     _surv, _sha, _size))
        _line = _out.strip().splitlines()
        _line = _line[0].strip() if _line else b""
        if _rc != 0 or _line not in _marks:
            _fail("FAIL ONYX_BIN_NOT_ONYX var=%s path=%s "
                  "reason=version-mismatch rc=%s "
                  "containment=%s survivors=%s "
                  "sha256 %s size %d (IMMRRR-01)"
                  % (_v, _p, _rc, _contain, _surv,
                     _sha, _size))
        _real = _o.path.realpath(_p)
        print("BIN %s%s sha256 %s size %d source %s "
              "identity \"%s\" containment %s "
              "survivors=%s"
              % (_p,
                 "" if _real == _p else " realpath " + _real,
                 _sha, _size, _v,
                 _line.decode("ascii", "replace"),
                 _contain, _surv),
              flush=True)
        return _p

    for _v in _KNOWN:
        if _v in _o.environ and not _o.environ[_v].strip():
            _fail("FAIL ONYX_BIN_REQUIRED: %s is set but "
                  "empty/whitespace (no fallback, no silent "
                  "ignore; IMMRRR-02)" % _v)
    for _v in ("ONYX_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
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
