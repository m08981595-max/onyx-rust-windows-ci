#!/usr/bin/env python3
"""IMMR-01..04: مجس حي عدائي لقناة نتيجة الفعل الفوري.

إضافة MV3 مثبّتة (popup/options/content/service
worker) كل أسطحها تزوّر علامة ONYX_EXT_IMMEDIATE
بأنواع nonce (عدّاد قديم 1/2، صفر، تخمين hex) و
detail (removed/DISABLED/ENABLED/cancelled) كل
300ms، وصفحة ويب loopback تزوّرها كذلك، أثناء:
1. إزالة بحوار أصلي: التزوير لا يخفي سطحًا ولا
   يستهلك الطلب، وإلغاء المستخدم الحقيقي بعده هو
   النتيجة (لا stale) والإضافة باقية عاملة.
2. تعطيل/تفعيل: النتيجة الحقيقية وحدها تحسم؛
   content صفحة مفتوحة يقاس ticks بعد التعطيل
   (IMMR-04: قد يستمر يتيمًا حتى إعادة تحميل/
   تنقل) وصفحة جديدة بلا حقن وservice worker
   يقف، ثم تفعيل يعيد الحقن.
3. options مفتوحة أثناء تعطيل ثم إزالة مؤكدة:
   لقطة options بعد التعطيل حقيقية (113)؛ خروج
   options المعلّق باقٍ مرقم معلن (آليات إغلاقها
   جُرّبت: chrome.windows/tabs غير متاحين ولا
   close في developerPrivate وOnBeforePopup لا
   يمر به showOptions)، وتفضيل pin يُسقطه حسم
   إقلاع/خروج الشاهد ولا سطح له.
4. تأكيد إزالة بعد تزوير popup: حذف سجل/قرص
   وpin، وإعادة تشغيل بلا حقن/طابور.

Loopback + وكيل CONNECT محاكاة فقط؛ لا شبكة
حقيقية. clients2/gvt1 صفر شرط، وwww.google.com
صفر مؤكد في سيناريوي options (C40OWR-01)،
وSUGGEST_PREF العام مؤكد في كل إطلاق نظيف،
وقيمة google-doodle-url مؤكدة بـnetlog سيناريو
options-disable لأن HOST_SWITCHES يسجل الاسم
وحده. الخارجي الباقي (update/safebrowsing
بقراري عبد الله) يُطبع مصنفًا كما هو بلا تأكيد
صفر كاذب (بند 40-د غير متحقق لا صفر طلبات).
"""
import base64
import hashlib
import http.server
import json
import os
import re
import shutil
import socket
import subprocess
import threading
import time
import urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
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
SHOTS = os.path.join(HERE, "ext-registry-shots")
BASE = os.environ.get("ONYX_PROBE_BASE", "/tmp/onyx-ext-immr-probe")
RESULTS = []
HITS = []  # (monotonic, path)
CONNECTS = []
LOCK = threading.Lock()

FORGE_JS = (
    "function __forge(){var ps=["
    "{nonce:1,ok:true,detail:'removed'},"
    "{nonce:2,ok:true,detail:'DISABLED'},"
    "{nonce:0,ok:true,detail:'removed'},"
    "{nonce:'00000000000000000000000000000000',ok:true,"
    "detail:'removed'},"
    "{nonce:'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',ok:false,"
    "detail:'cancelled'},"
    "{nonce:'0123456789abcdef0123456789abcdef',ok:true,"
    "detail:'ENABLED'}];"
    "ps.forEach(function(p){console.log('ONYX_EXT_IMMEDIATE '"
    "+JSON.stringify(p));});"
    "console.log('ONYX_EXT_SHUTDOWN '+JSON.stringify("
    "{detail:'windows-seen-9-closed-9'}));}"
    "__forge();setInterval(__forge,300);"
)


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), str(detail)[:300]))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:220]) if detail else ""), flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        with LOCK:
            HITS.append((time.monotonic(), self.path))
        if self.path.startswith("/forge-page"):
            # IMMRR-02 عدائيًا: إطار فرعي loopback وإطار
            # srcdoc وإطار chrome://extensions مدمج في
            # صفحة ويب، كلها تزوّر SHUTDOWN/IMMEDIATE
            # من متصفح تبويب فيجب رفضها بوسم نوعها.
            body = ("<html><head><title>forge</title></head><body>"
                    "<h1>IMMR FORGE PAGE</h1><script>" + FORGE_JS +
                    "</script>"
                    "<iframe src='/forge-frame'></iframe>"
                    "<iframe srcdoc=\"<script>" + FORGE_JS +
                    "</script>\"></iframe>"
                    "<iframe src='chrome://extensions/'></iframe>"
                    "</body></html>").encode()
        elif self.path.startswith("/forge-frame"):
            body = ("<html><body>forge frame<script>" + FORGE_JS +
                    "</script></body></html>").encode()
        else:
            body = b"<html><body><h1>probe</h1></body></html>"
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


class ConnectProxy(threading.Thread):
    def __init__(self):
        super().__init__(daemon=True)
        self.sock = socket.socket()
        self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.sock.bind(("127.0.0.1", 0))
        self.sock.listen(50)
        self.port = self.sock.getsockname()[1]

    def run(self):
        while True:
            try:
                conn, _ = self.sock.accept()
            except OSError:
                return
            threading.Thread(target=self.handle, args=(conn,),
                             daemon=True).start()

    def handle(self, conn):
        try:
            raw = conn.recv(65536)
            data = raw.decode("latin1", "replace")
            first = data.splitlines()[0] if data else ""
            with LOCK:
                CONNECTS.append(first)
            parts = first.split()
            if len(parts) >= 2 and parts[1].startswith(
                    "http://127.0.0.1:"):
                target = urllib.parse.urlsplit(parts[1])
                path = target.path or "/"
                if target.query:
                    path += "?" + target.query
                with socket.create_connection(
                        ("127.0.0.1", target.port), timeout=5) as up:
                    up.sendall(("%s %s HTTP/1.1\r\nHost: %s\r\n"
                                "Connection: close\r\n\r\n"
                                % (parts[0], path, target.netloc)
                                ).encode())
                    while True:
                        chunk = up.recv(65536)
                        if not chunk:
                            break
                        conn.sendall(chunk)
                return
            conn.sendall(b"HTTP/1.1 502 Bad Gateway\r\n"
                         b"Content-Length: 0\r\n\r\n")
        except OSError:
            pass
        finally:
            conn.close()


def start_xvfb(seed=830):
    for n in range(seed, seed + 200):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", ":%d" % n, "-screen", "0",
                              "1280x800x24"],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.0)
        if p.poll() is None:
            return ":%d" % n, p
    raise RuntimeError("no Xvfb")


def shot(display, name):
    path = os.path.join(SHOTS, name)
    env = dict(os.environ, DISPLAY=display)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f",
                    "x11grab", "-video_size", "1280x800", "-i",
                    display, "-frames:v", "1", path],
                   env=env, timeout=10, check=False)
    return path


def launch(profile, display, proxy_port, url="onyx://newtab",
           hold=20, actions=(), shots=(), clicks=(), right_clicks=()):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
               ONYX_PROXY_SERVER="http://127.0.0.1:%d" % proxy_port)
    cmd = [BIN, "--width=1280", "--height=800",
           "--profile-dir=" + profile, "--lang=en",
           "--hold-seconds=%d" % hold, "--no-restore",
           "--url=" + url] + list(actions)
    with LOCK:
        HITS.clear()
        CONNECTS.clear()
    t0 = time.monotonic()
    proc = subprocess.Popen(cmd, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    lines = []

    def reader():
        for line in proc.stdout:
            lines.append(line.rstrip())

    t = threading.Thread(target=reader, daemon=True)
    t.start()
    events = [(at, "shot", name) for at, name in shots]
    events += [(at, "click", xy) for at, xy in clicks]
    events += [(at, "right-click", xy) for at, xy in right_clicks]
    for at, kind, arg in sorted(events):
        wait = t0 + at - time.monotonic()
        if wait > 0:
            time.sleep(wait)
        if kind == "shot":
            shot(display, arg)
        elif kind == "right-click":
            from xtest_shim import XTestShim
            shim = XTestShim(display)
            shim.motion(arg[0], arg[1])
            time.sleep(0.4)
            shim.button(3, True)
            time.sleep(0.2)
            shim.button(3, False)
            time.sleep(0.5)
        else:
            from xtest_shim import XTestShim
            XTestShim(display).click(arg[0], arg[1])
    try:
        proc.wait(timeout=hold + 45)
    except subprocess.TimeoutExpired:
        proc.terminate()
        try:
            proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=15)
    t.join(timeout=10)
    out = "\n".join(lines)
    with LOCK:
        hits = [(at - t0, path) for at, path in HITS]
        connects = list(CONNECTS)
    return proc.returncode, out, hits, connects


def clean_run(name, rc, out, connects):
    check(name + ": exit clean, zero Check failed/FATAL",
          rc == 0 and "EXIT clean" in out
          and "Check failed" not in out and "FATAL" not in out,
          "rc=%s" % rc)
    bad = [c for c in connects if "clients2" in c or "gvt1" in c]
    check(name + ": clients2/gvt1 zero", not bad, bad[:3])
    # C40OWR-01/بند 39: تفضيل الاقتراحات مفروض
    # كل إقلاع عام وقراءته الراجعة false؛ حذف
    # ApplyNoSuggestPreference أو رجوعه true يفشل
    # هنا لا يمر صامتًا (كان لا مجس يؤكده).
    check(name + ": SUGGEST_PREF global "
          "search.suggest_enabled=false read_back=false "
          "(C40OWR-01)",
          "SUGGEST_PREF global "
          "search.suggest_enabled=false set_ok=1 "
          "read_back=false" in out,
          [l for l in out.splitlines()
           if "SUGGEST_PREF" in l][:3])
    hosts = sorted({c.split()[1] for c in connects
                    if c.startswith("CONNECT") and len(c.split()) > 1})
    print("INFO %s external CONNECT hosts: %s" % (name, hosts),
          flush=True)


def seed_profile(name):
    prof = os.path.join(BASE, name)
    os.makedirs(prof)
    open(os.path.join(prof, "profile.txt"), "w").write(
        "version=1\nlanguage=en\n")
    return prof


def prefs(profile):
    path = os.path.join(profile, "Default", "Preferences")
    if not os.path.exists(path):
        return {}, []
    d = json.load(open(path))
    ext = d.get("extensions", {})
    return (ext.get("settings", {}),
            ext.get("toolbar", {}).get("pinned_extensions", []))


def log_ms(out, needle):
    for line in out.splitlines():
        if needle in line:
            m = re.match(r"\[\s*([0-9.]+) ms\]", line)
            if m:
                return float(m.group(1)) / 1000.0
    return None


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    digest = hashlib.sha256(open(BIN, "rb").read()).hexdigest()
    print("BIN", BIN, "sha256", digest, flush=True)
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = srv.server_address[1]
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    proxy = ConnectProxy()
    proxy.start()
    with socket.create_connection(("127.0.0.1", proxy.port),
                                  timeout=5) as s:
        s.sendall(b"CONNECT selftest.example:443 HTTP/1.1\r\n"
                  b"Host: selftest.example\r\n\r\n")
        reply = s.recv(200)
    check("proxy positive control", b"502" in reply, reply[:60])
    with LOCK:
        CONNECTS.clear()
    display, xvfb = start_xvfb()
    page = "http://127.0.0.1:%d/forge-page" % port
    try:
        key_pem = os.path.join(BASE, "crx-key.pem")
        subprocess.run(["openssl", "genrsa", "-out", key_pem, "2048"],
                       check=True, capture_output=True)
        der = subprocess.run(
            ["openssl", "pkey", "-in", key_pem, "-pubout",
             "-outform", "DER"], check=True,
            capture_output=True).stdout
        crx_key = base64.b64encode(der).decode()
        crx_id = "".join(
            chr(ord("a") + nib)
            for b in hashlib.sha256(der).digest()[:16]
            for nib in (b >> 4, b & 15))

        def seed(name):
            prof = seed_profile(name)
            native = os.path.join(prof, "Default", "Extensions",
                                  crx_id, "1.0_0")
            os.makedirs(native, exist_ok=True)
            manifest = {
                "manifest_version": 3, "name": "IMMR Forge",
                "version": "1.0", "description": "immr probe",
                "key": crx_key,
                "action": {"default_popup": "popup.html",
                           "default_title": "IMMR Forge"},
                "options_page": "options.html",
                "host_permissions": ["http://127.0.0.1/*"],
                "background": {"service_worker": "bg.js"},
                "content_scripts": [{
                    "matches": ["http://127.0.0.1/*"],
                    "js": ["content.js"],
                    "run_at": "document_idle"}],
            }
            open(os.path.join(native, "manifest.json"), "w").write(
                json.dumps(manifest))
            open(os.path.join(native, "popup.html"), "w").write(
                "<html><body><h1>IMMR POPUP</h1>"
                "<script src='popup.js'></script></body></html>")
            open(os.path.join(native, "popup.js"), "w").write(
                "fetch('http://127.0.0.1:%d/popup-hit')"
                ".catch(()=>{});" % port + FORGE_JS)
            open(os.path.join(native, "options.html"), "w").write(
                "<html><body><h1>IMMR OPTIONS</h1>"
                "<script src='options.js'></script></body></html>")
            open(os.path.join(native, "options.js"), "w").write(
                "fetch('http://127.0.0.1:%d/options-hit')"
                ".catch(()=>{});" % port + FORGE_JS)
            open(os.path.join(native, "content.js"), "w").write(
                "fetch('http://127.0.0.1:%d/content-hit')"
                ".catch(()=>{});"
                "setInterval(()=>fetch('http://127.0.0.1:%d"
                "/content-tick').catch(()=>{}),500);"
                % (port, port) + FORGE_JS)
            open(os.path.join(native, "bg.js"), "w").write(
                "fetch('http://127.0.0.1:%d/sw-hit').catch(()=>{});"
                "setInterval(()=>fetch('http://127.0.0.1:%d"
                "/sw-tick').catch(()=>{}),500);"
                % (port, port) + FORGE_JS)
            granted = {"api": [],
                       "explicit_host": ["http://127.0.0.1/*"],
                       "manifest_permissions": [],
                       "scriptable_host": ["http://127.0.0.1/*"]}
            ext = {"settings": {crx_id: {
                "location": 1, "path": crx_id + "/1.0_0",
                "manifest": manifest,
                "active_permissions": granted,
                "granted_permissions": granted}},
                "toolbar": {"pinned_extensions": [crx_id]}}
            json.dump({"extensions": ext}, open(os.path.join(
                prof, "Default", "Preferences"), "w"))
            return prof

        # --- 1: تزوير كل الأسطح أثناء حوار إزالة،
        # وإلغاء حقيقي بعده هو النتيجة ---
        prof = seed("profile1-remove-cancel-forge")
        remove = ("onyx://extensions?action=native-remove&id="
                  + crx_id + "&confirm=1")
        rc, out, hits, connects = launch(
            prof, display, proxy.port, url=page, hold=38,
            clicks=[(8, (1138, 52)), (24, (707, 132))],
            actions=["--actions-after=13|navigate|" + remove,
                     "--actions-after=29|navigate|"
                     + page + "?after-cancel",
                     "--actions-after=34|navigate|onyx://extensions"],
            shots=[(20, "114-immr-remove-dialog-forge.png"),
                   (36, "115-immr-remove-cancelled-forge.png")])
        clean_run("immr-remove-cancel-forge", rc, out, connects)
        rejected = out.count("EXT_IMMEDIATE_REJECTED")
        check("immr1: forgeries rejected announced, no fake ok",
              rejected >= 8
              and "reason=untrusted-source" in out
              and "reason=tab-source" in out
              and "detail=removed" not in out.split(
                  "detail=cancelled")[0].split(
                  "EXT_IMMEDIATE request")[-1]
              and out.count("EXT_IMMEDIATE_RESULT") == 1,
              [l for l in out.splitlines()
               if "EXT_IMMEDIATE" in l][:8])
        # IMMRR-02: تزوير SHUTDOWN من تبويب (صفحة/إطار
        # فرعي/srcdoc/content) يُسجَّل بوسمه هو
        # EXT_SHUTDOWN_REJECTED reason=tab-source لا
        # EXT_IMMEDIATE_REJECTED، ولا يُقبل قط.
        shutdown_lines = [l for l in out.splitlines()
                          if "EXT_SHUTDOWN" in l]
        check("immrr2: tab SHUTDOWN forgery rejected "
              "with shutdown tag",
              any("EXT_SHUTDOWN_REJECTED" in l
                  and "reason=tab-source" in l
                  for l in shutdown_lines)
              and "windows-seen-9" not in out,
              shutdown_lines[:6])
        check("immr1: real cancel after forgery is the result",
              "detail=cancelled" in out and "ok=0" in out
              and "stale-result" not in out.split(
                  "detail=cancelled")[-1],
              [l for l in out.splitlines()
               if "EXT_IMMEDIATE" in l][-6:])
        settings, pinned = prefs(prof)
        check("immr1: extension still registered, pinned, working",
              crx_id in settings and settings[crx_id]
              and pinned == [crx_id]
              and sum(1 for _at, p in hits
                      if p == "/content-hit") >= 2
              and not os.path.exists(os.path.join(
                  prof, "extensions-pending.txt")),
              hits)

        # --- 2: تعطيل/تفعيل مع تزوير + قياس content
        # مفتوح (IMMR-04) ---
        prof2 = seed("profile2-disable-forge")
        disable = ("onyx://extensions?action=native-disable&id="
                   + crx_id)
        # تعطيل من قائمة سياق الأيقونة والصفحة مفتوحة
        # أصلًا (تنقّل التبويب كان يغادرها فلا قياس
        # يتيم): right-click أيقونة مثبّتة ثم عنصر
        # التبديل كما سيناريو 81 في مجس التوحيد.
        rc, out, hits, connects = launch(
            prof2, display, proxy.port, url=page, hold=46,
            right_clicks=[(8, (1138, 52))],
            clicks=[(12, (1000, 228))],
            actions=["--actions-after=36|navigate|"
                     + page + "?after-disable",
                     "--actions-after=41|navigate|onyx://extensions"],
            shots=[(16, "116-immr-disabled-forge.png"),
                   (44, "117-immr-disabled-tab-forge.png")])
        clean_run("immr-disable-forge", rc, out, connects)
        done_s = log_ms(out, "EXT_IMMEDIATE_RESULT")
        content_ticks = [at for at, p in hits if p == "/content-tick"]
        sw_ticks = [at for at, p in hits if p == "/sw-tick"]
        open_ticks = [at for at in content_ticks
                      if done_s and at > done_s + 2]
        print("INFO immr2 disable_done_s=%s content_ticks_after=%s "
              "sw_ticks=%s" % (done_s, len(open_ticks),
                               [round(x, 1) for x in sw_ticks]),
              flush=True)
        check("immr2: real disable wins over forgery",
              "action=disable" in out and "ok=1" in out
              and "detail=DISABLED" in out
              and out.count("EXT_IMMEDIATE_RESULT") == 1
              and "kind=immediate-disabled" in out,
              [l for l in out.splitlines()
               if "EXT_IMMEDIATE" in l][:8])
        check("immr2: new page no injection, sw stopped",
              sum(1 for _at, p in hits if p == "/content-hit") == 1
              and (not sw_ticks or not done_s
                   or max(sw_ticks) < done_s + 3),
              hits)
        # IMMR-04 مقاس لا مفترض: ticks الصفحة المفتوحة
        # بعد التعطيل تُطبع أعلاه؛ الحكم الصادق في
        # الوثيقة/الإشعار أيًا كانت (استمرار يتيم أو
        # توقف)، فالفحص هنا على وجود قياس لا نتيجته.
        check("immr2: open-page content measured after disable",
              done_s is not None and len(content_ticks) >= 4,
              content_ticks)
        settings, pinned = prefs(prof2)
        check("immr2: prefs disabled at exit, pin kept",
              settings[crx_id].get("disable_reasons") == [1]
              and pinned == [crx_id], settings.get(crx_id))

        enable = ("onyx://extensions?action=native-enable&id="
                  + crx_id)
        rc, out, hits, connects = launch(
            prof2, display, proxy.port, url=page, hold=26,
            clicks=[(19, (1138, 52))],
            actions=["--actions-after=9|navigate|" + enable,
                     "--actions-after=14|navigate|"
                     + page + "?after-enable"],
            shots=[(22, "118-immr-enabled-forge.png")])
        clean_run("immr-enable-forge", rc, out, connects)
        check("immr2: real enable wins, content+popup back",
              "detail=ENABLED" in out and "ok=1" in out
              and sum(1 for _at, p in hits
                      if p == "/content-hit") == 1
              and sum(1 for _at, p in hits
                      if p == "/popup-hit") == 1, hits)

        # --- 3: options مفتوحة + تعطيل + لقطة 113
        # حقيقية + خروج نظيف ---
        prof3 = seed("profile3-options-disable")
        # C40OWR-01: قيمة google-doodle-url لا
        # تُسجَّل في HOST_SWITCHES (الاسم وحده،
        # القيم المسجلة disable-features و
        # variations الافتراضية فقط)، فتأكيد
        # القيمة الفعلية مكافئًا بـnetlog هذا
        # السيناريو نفسه: جلب doodle NTP البديلة
        # يجب أن يذهب حرفيًا إلى loopback الميت.
        netlog3 = os.path.join(BASE, "options-disable-netlog.json")
        rc, out, hits, connects = launch(
            prof3, display, proxy.port, url="onyx://extensions",
            hold=34,
            actions=["--log-net-log=" + netlog3,
                     "--actions-after=8|ext-immediate|options:"
                     + crx_id,
                     "--actions-after=15|navigate|" + disable,
                     "--actions-after=22|ext-immediate|options:"
                     + crx_id,
                     "--actions-after=27|navigate|onyx://extensions"],
            shots=[(12, "112-imm-options-before.png"),
                   (25, "113-imm-options-after-disable.png"),
                   (31, "119-immr-options-disabled-tab.png")])
        # باقٍ options: الخروج يعلّق معلنًا لا صامتًا
        # ولا Check failed/FATAL؛ باقي الإطلاقات نظيفة.
        check("immr-options-disable-exit: stuck announced, no FATAL",
              "EXT_SHUTDOWN_STUCK" in out
              and "Check failed" not in out and "FATAL" not in out,
              "rc=%s" % rc)
        # C40OWR-01: www في options مؤكد صفرًا لا
        # INFO فقط (كان يمر أخضر على المحمول
        # 27/27 مع www). update/safebrowsing
        # بقراري عبد الله يبقيان مصنفين في INFO
        # أدناه بلا تأكيد صفر كاذب عليهما.
        bad = [c for c in connects
               if "clients2" in c or "gvt1" in c
               or "www.google.com" in c]
        check("immr-options-disable-exit: "
              "clients2/gvt1/www.google.com zero (C40OWR-01)",
              not bad, bad[:3])
        netlog_text = ""
        if os.path.exists(netlog3):
            with open(netlog3, encoding="utf-8",
                      errors="replace") as f:
                netlog_text = f.read()
        check("immr3: google-doodle-url value "
              "https://127.0.0.1:9/ddljson asserted via "
              "netlog, no www ddljson (C40OWR-01)",
              "google-doodle-url" in out
              and "https://127.0.0.1:9/ddljson" in netlog_text
              and "www.google.com/async/ddljson"
              not in netlog_text,
              "netlog_bytes=%d loopback_ddljson=%d "
              "www_ddljson=%d" % (
                  len(netlog_text),
                  netlog_text.count(
                      "https://127.0.0.1:9/ddljson"),
                  netlog_text.count(
                      "www.google.com/async/ddljson")))
        print("INFO immr-options-disable-exit external CONNECT "
              "hosts: %s" % sorted(
                  {c.split()[1] for c in connects
                   if c.startswith("CONNECT")
                   and len(c.split()) > 1}), flush=True)
        check("immr3: options opened, disable real, stuck announced",
              "detail=options-shown" in out
              and sum(1 for _at, p in hits
                      if p == "/options-hit") >= 1
              and "detail=DISABLED" in out
              and "EXT_SHUTDOWN_STUCK" in out,
              [l for l in out.splitlines()
               if "EXT_" in l and ("IMMEDIATE" in l
                                   or "SHUTDOWN" in l)][:10])
        print("INFO immr3 options-hit count=%d shutdown=%s" % (
            sum(1 for _at, p in hits if p == "/options-hit"),
            [l for l in out.splitlines()
             if "EXT_SHUTDOWN" in l or "close-extension" in l]),
            flush=True)

        # --- 4: options مفتوحة + إزالة مؤكدة بعد
        # تزوير: حذف + pin لا يبقى + خروج نظيف ---
        prof4 = seed("profile4-options-remove")
        rc, out, hits, connects = launch(
            prof4, display, proxy.port, url=page, hold=38,
            clicks=[(8, (1138, 52)), (25, (790, 132))],
            actions=["--actions-after=12|ext-immediate|options:"
                     + crx_id,
                     "--actions-after=18|navigate|" + remove,
                     "--actions-after=31|navigate|onyx://extensions"],
            shots=[(22, "120-immr-remove-dialog-options.png"),
                   (35, "121-immr-removed-forge.png")])
        check("immr-options-remove-exit: stuck announced, no FATAL",
              "EXT_SHUTDOWN_STUCK" in out
              and "Check failed" not in out and "FATAL" not in out,
              "rc=%s" % rc)
        # C40OWR-01: www صفر مؤكد في options-remove
        # أيضًا كما options-disable؛ update/
        # safebrowsing مصنفان INFO بلا صفر كاذب.
        bad = [c for c in connects
               if "clients2" in c or "gvt1" in c
               or "www.google.com" in c]
        check("immr-options-remove-exit: "
              "clients2/gvt1/www.google.com zero (C40OWR-01)",
              not bad, bad[:3])
        print("INFO immr-options-remove-exit external CONNECT "
              "hosts: %s" % sorted(
                  {c.split()[1] for c in connects
                   if c.startswith("CONNECT")
                   and len(c.split()) > 1}), flush=True)
        settings, pinned = prefs(prof4)
        check("immr4: confirm after forgery removes registry+disk",
              "detail=removed" in out and "ok=1" in out
              and settings.get(crx_id) in (None, {})
              and not os.path.exists(os.path.join(
                  prof4, "Default", "Extensions", crx_id))
              and out.count("EXT_IMMEDIATE_RESULT") == 1,
              [l for l in out.splitlines()
               if "EXT_IMMEDIATE" in l or "EXT_PIN_REMOVE" in l][:10])
        # pin: مسح حي مُحاوَل ومعلن؛ إن علّق خروج
        # options فحسم الخروج لا يصل، وحسم الإقلاع
        # التالي يسقط الشاهد (فحص restart أدناه +
        # وحدة immr_tombstone_pin_dropped_at_shutdown).
        print("INFO immr4 pin after removal=%s clear=%s" % (
            pinned, [l for l in out.splitlines()
                     if "EXT_PIN_REMOVE_CLEAR" in l]), flush=True)
        check("immr4: pin clear attempted announced",
              "EXT_PIN_REMOVE_CLEAR" in out, pinned)
        check("immr4: options exit stuck announced (remaining)",
              "EXT_SHUTDOWN_STUCK" in out,
              [l for l in out.splitlines()
               if "EXT_SHUTDOWN_STUCK" in l])
        rc, out, hits, connects = launch(
            prof4, display, proxy.port, url=page, hold=14)
        clean_run("immr-remove-restart", rc, out, connects)
        settings, pinned = prefs(prof4)
        check("immr4: removal persists restart, no injection/pin",
              settings.get(crx_id) in (None, {})
              and crx_id not in pinned
              and sum(1 for _at, p in hits
                      if p == "/content-hit") == 0
              and not os.path.exists(os.path.join(
                  prof4, "extensions-pending.txt")), hits)
    finally:
        xvfb.terminate()
        srv.shutdown()
    failed = [r for r in RESULTS if not r[1]]
    print("SUMMARY %d/%d PASS" % (len(RESULTS) - len(failed),
                                  len(RESULTS)), flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
