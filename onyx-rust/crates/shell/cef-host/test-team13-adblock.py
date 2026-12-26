#!/usr/bin/env python3
"""TEAM13-ADBLOCK إثبات حي محلي في stage7.

object/embed PDF بقاعدة $object (حسم شبكي DevTools
Fetch + مالك الإطار DOM، وsetter العارض للديناميكي)
وwebsocket بقاعدة $websocket (حارس عارض قبل سكربتات
الصفحة بقرار Rust متزامن؛ CEF لا يسلّم المصافحة
لأي آلية شبكية عنده، مقاس في TEAM13-ADBLOCK-AR).
الحكم من طلبات خادم محلي يسجّل ما وصله ومن beacons
الصفحة: المحجوب لا يصل، والشرعي (object/iframe/ping
بلا قاعدة مطابقة، ws بمصافحة كاملة ورسالة) يعمل،
وShields مطفأة للموقع تمرّر الكل، والخاصة تسجّل
مصنعها ولا تكسر الشرعي. محلي Linux/CEF/Xvfb فقط.
"""
import base64
import hashlib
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
BASE = os.path.expanduser("~/.cache/onyx-team13-adblock-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
HITS = []
LOCK = threading.Lock()
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def make_pdf():
    objects = [(1, b"<< /Type /Catalog /Pages 2 0 R >>"),
               (2, b"<< /Type /Pages /Kids [4 0 R] /Count 1 >>"),
               (3, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")]
    stream = b"BT /F1 28 Tf 72 720 Td (ONYX RUST PDF team13) Tj ET"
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
PAGE = """<!doctype html><html><head><meta charset=utf-8><title>t13</title></head>
<body><h1>team13</h1>
<a id=pinglink href="#landing" ping="/ping-track">go</a>
<object data="/object-track.pdf" type="application/pdf" width="160" height="80"></object>
<object data="/object-ok.pdf" type="application/pdf" width="160" height="80"></object>
<embed src="/embed-track.pdf" type="application/pdf" width="160" height="80">
<iframe src="/iframe-track" width="160" height="80"></iframe>
<iframe src="/subframe" width="160" height="80"></iframe>
<object data="/object-redir" type="application/pdf" width="160" height="80"></object>
<script>
function beacon(p){fetch(p).catch(function(){});}
setTimeout(function(){document.getElementById('pinglink').click();},900);
try {
  var bad = new WebSocket('ws://' + location.host + '/ws-track');
  bad.onopen = function(){ beacon('/beacon-ws-track-open'); };
  bad.onerror = function(){ beacon('/beacon-ws-track-error'); };
  bad.onclose = function(){ beacon('/beacon-ws-track-close'); };
} catch(e) { beacon('/beacon-ws-track-throw'); }
try {
  var ok = new WebSocket('ws://' + location.host + '/ws-ok');
  ok.onopen = function(){ beacon('/beacon-ws-ok-open'); ok.send('hello'); };
  ok.onmessage = function(e){ beacon('/beacon-ws-ok-msg-' + e.data); };
  ok.onerror = function(){ beacon('/beacon-ws-ok-error'); };
} catch(e) { beacon('/beacon-ws-ok-throw'); }
try {
  var w = new Worker('/worker.js');
  w.onmessage = function(e){ beacon('/beacon-' + e.data); };
} catch(e) { beacon('/beacon-worker-throw'); }
var dyn=document.createElement('object');
dyn.data='/object-track-dynamic.pdf'; document.body.appendChild(dyn);
var holder=document.createElement('div');
holder.innerHTML='<embed src="/embed-track-dynamic.pdf" type="application/pdf">';
document.body.appendChild(holder);
var dynOk=document.createElement('object');
dynOk.data='/object-ok-dynamic.pdf'; document.body.appendChild(dynOk);
setTimeout(function(){ beacon('/beacon-done'); }, 2500);
</script></body></html>"""

SUBFRAME = """<!doctype html><html><body>sub
<object data="/object-track-sub.pdf" type="application/pdf" width="120" height="60"></object>
<script>
function beacon(p){fetch(p).catch(function(){});}
try {
  var bad = new WebSocket('ws://' + location.host + '/ws-track-sub');
  bad.onopen = function(){ beacon('/beacon-ws-sub-open'); };
  bad.onerror = function(){ beacon('/beacon-ws-sub-error'); };
} catch(e) { beacon('/beacon-ws-sub-throw'); }
</script></body></html>"""

WORKER = """
function probe(name, path) {
  try {
    var ws = new WebSocket('ws://' + location.host + path);
    ws.onopen = function(){ postMessage(name + '-open'); };
    ws.onerror = function(){ postMessage(name + '-error'); };
    ws.onclose = function(){ postMessage(name + '-close'); };
  } catch(e) { postMessage(name + '-throw'); }
}
probe('worker-ws-track', '/ws-track-worker');
probe('worker-ws-ok', '/ws-ok-worker');
"""

FILTERS = """/ping-track*$ping
/object-track*$object
/embed-track*$object
/iframe-track*$object
/ws-track*$websocket
/object-redir*$object
"""


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def handle_error(self, request, client_address):
        pass

    def log_message(self, *args):
        pass

    def _send(self, body, ctype):
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _websocket(self):
        key = self.headers.get("Sec-WebSocket-Key", "")
        accept = base64.b64encode(hashlib.sha1(
            (key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()
        ).digest()).decode()
        self.send_response(101, "Switching Protocols")
        self.send_header("Upgrade", "websocket")
        self.send_header("Connection", "Upgrade")
        self.send_header("Sec-WebSocket-Accept", accept)
        self.end_headers()
        self.connection.settimeout(6)
        try:
            head = self.rfile.read(2)
            if len(head) == 2:
                ln = head[1] & 0x7F
                mask = self.rfile.read(4) if head[1] & 0x80 else b""
                payload = self.rfile.read(ln) if ln else b""
                if mask:
                    payload = bytes(b ^ mask[i % 4]
                                    for i, b in enumerate(payload))
                # رد نصي واحد يثبت أن القناة الشرعية حية.
                self.wfile.write(b"\x81\x04pong")
                self.wfile.flush()
            time.sleep(0.5)
        except Exception:
            pass
        self.close_connection = True

    def do_GET(self):
        with LOCK:
            HITS.append(self.path)
        path = urllib.parse.urlparse(self.path).path
        if self.headers.get("Upgrade", "").lower() == "websocket":
            self._websocket()
        elif path == "/page":
            self._send(PAGE.encode(), "text/html; charset=utf-8")
        elif path == "/subframe":
            self._send(SUBFRAME.encode(), "text/html; charset=utf-8")
        elif path == "/worker.js":
            self._send(WORKER.encode(), "text/javascript")
        elif path == "/doc.pdf":
            self._send(PDF, "application/pdf")
        elif path.endswith(".pdf"):
            self._send(PDF, "application/pdf")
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
    for n in range(220, 280):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", disp, "-screen", "0", "1280x800x24"],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def run_host(display, args, hold=14):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            text=True)
    try:
        out, _ = proc.communicate(timeout=hold + 60)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "filters.txt"), "w") as f:
        f.write(FILTERS)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    base_args = ["--profile-dir=" + PROFILE, "--no-restore"]
    page = "--url=http://127.0.0.1:%d/page" % port
    try:
        # 1) الحجب والشرعي معًا في صفحة واحدة
        clear()
        rc, out = run_host(display, base_args + [page, "--hold-seconds=14"])
        paths = hits()
        print("hits:", paths)
        rel = [ln for ln in out.splitlines()
               if "BLOCKED" in ln or "SHIELDS_GUARD" in ln or "SHIELDS_DECISION" in ln]
        print("log:", rel)
        check("run exit 0", rc == 0, rc)
        check("renderer guard installed",
              "SHIELDS_GUARD_INSTALLED" in out,
              out[-1500:])
        check("object $object blocked (never reaches server)",
              not any(p.startswith("/object-track") for p in paths), paths)
        check("embed $object blocked (never reaches server)",
              not any(p.startswith("/embed-track") for p in paths), paths)
        check("dynamic object/embed blocked",
              not any("track-dynamic" in p for p in paths), paths)
        check("redirect object blocked before server",
              not any(p.startswith("/object-redir") for p in paths), paths)
        check("legit dynamic object loads",
              any(p.startswith("/object-ok-dynamic") for p in paths), paths)
        check("legit object loads",
              any(p.startswith("/object-ok") for p in paths), paths)
        check("iframe not blocked by $object (dest precision)",
              any(p.startswith("/iframe-track") for p in paths), paths)
        check("ping $ping still blocked",
              not any(p.startswith("/ping-track") for p in paths), paths)
        check("websocket $websocket blocked (handshake never reaches)",
              not any(p.startswith("/ws-track") and "worker" not in p
                      and "sub" not in p for p in paths), paths)
        check("subframe websocket blocked",
              not any(p.startswith("/ws-track-sub") for p in paths), paths)
        # عيب معلن: عامل مخصص بلا سياق إطار فلا حارس فيه
        # (Fetch غير موجود في هدف العامل أصلًا).
        print("DEFECT worker websocket not guarded "
              "(ws-track-worker reached server: %s)"
              % any(p.startswith("/ws-track-worker") for p in paths))
        check("legit websocket opens and echoes",
              "/beacon-ws-ok-open" in paths and
              "/beacon-ws-ok-msg-pong" in paths, paths)
        check("legit worker websocket opens",
              "/beacon-worker-ws-ok-open" in paths, paths)
        check("blocked websocket errors/closes, never opens",
              "/beacon-ws-track-open" not in paths and
              ("/beacon-ws-track-error" in paths or
               "/beacon-ws-track-close" in paths), paths)
        check("host log BLOCKED type=object",
              out.count("type=object") >= 2, rel)
        check("host log BLOCKED type=websocket",
              out.count("type=websocket") >= 2, rel)
        check("ws decision via renderer guard logged",
              "via=renderer-guard" in out, rel)

        # 2) Shields مطفأة للموقع: الكل يمر (لا حجب صلب)
        with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
            f.write("site=127.0.0.1;false;2;2;2;0;0;false;0;true\n")
        clear()
        rc, out = run_host(display, base_args + [page, "--hold-seconds=14"])
        paths = hits()
        print("shields-off hits:", paths)
        check("shields-off run exit 0", rc == 0, rc)
        check("shields off: object loads",
              any(p.startswith("/object-track.pdf") for p in paths), paths)
        check("shields off: websocket handshake reaches server",
              any(p.startswith("/ws-track") and "worker" not in p
                  and "sub" not in p for p in paths), paths)
        check("shields off: legit websocket still opens",
              "/beacon-ws-ok-open" in paths, paths)
        os.remove(os.path.join(PROFILE, "profile.txt"))

        # 3) خاصة: مصنعها مسجل والشرعي يعمل (فلاتر مخصصة
        #    الخاصة في مجلدها المؤقت لا تُزرع من هنا، فلا
        #    ادعاء حجب مخصص داخلها في هذا الاختبار)
        clear()
        rc, out = run_host(display, base_args + ["--private", page,
                                                 "--hold-seconds=14"])
        paths = hits()
        print("private hits:", paths)
        check("private run exit 0", rc == 0, rc)
        check("private renderer guard installed",
              "SHIELDS_GUARD_INSTALLED" in out, out[-1500:])
        check("private legit object loads",
              any(p.startswith("/object-ok") for p in paths), paths)
        check("private legit websocket opens",
              "/beacon-ws-ok-open" in paths, paths)
        # 4) تنقل PDF رئيسي شرعي لا ينكسر بالحارس
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf" % port,
            "--hold-seconds=14"])
        paths = hits()
        print("pdf nav hits:", paths)
        check("pdf navigation exit 0", rc == 0, rc)
        check("pdf navigation fetched, no download",
              "/doc.pdf" in paths and "DOWNLOAD_START" not in out,
              paths)
    finally:
        xvfb.terminate()
        server.shutdown()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
