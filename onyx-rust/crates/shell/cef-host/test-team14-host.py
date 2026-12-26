#!/usr/bin/env python3
"""TEAM14-HOST إثبات حي محلي في stage7 (Linux/CEF/Xvfb).

يغطي إصلاحات TEAM14 على ثنائي واحد:
1) تنقّل رئيسي أول بلا مهلة مالك object (حدث إطار/رمز
   طلب CEF) مع بقاء حجب object، وتنقّل ثانٍ كذلك.
2) websocket عامل مخصص محجوب/شرعي (حارس هدف DevTools
   قبل سكربت العامل) وwss حي عبر خادم TLS محلي بشهادة
   ذاتية (صفحة وعامل، محجوب لا يصل وشرعي يفتح ويرد).
3) قائمة سياق VIS: إغلاق بنقر خارجي حقيقي وEsc حقيقي
   (XTest) وتمرير CefScrollView عند فائض الارتفاع.
4) حبة تبويب بزوايا مدوّرة قوسية (بكسلات لقطة).
TEAM15-HOST يضيف: 5) websocket عامل مشترك محجوب/
شرعي (سبق حارس لسكربته بمرشح استجابة + قرار XHR
متزامن معترض بالمضيف برمز، مشاركة/موقع/strict
محفوظة) و6) حوار طباعة نظام GTK حقيقي يفتح
ويلغى بـEsc حقيقي. لا جهاز ولا تثبيت ولا
Windows ولا ادعاء توأم Brave.
"""
import base64
import hashlib
import http.server
import os
import shutil
import ssl
import subprocess
import sys
import threading
import time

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
BASE = os.path.expanduser("~/.cache/onyx-team14-host-%d" % os.getpid())
SHOTS = os.path.join(BASE, "shots")
HITS = []
LOCK = threading.Lock()
RESULTS = []
sys.path.insert(0, HERE)
os.environ["ONYX_XTEST_BACKEND"] = "shim"
from xtest_shim import make_xtest  # noqa: E402


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def make_pdf():
    stream = b"BT /F1 24 Tf 72 720 Td (ONYX TEAM14) Tj ET"
    objs = [(1, b"<< /Type /Catalog /Pages 2 0 R >>"),
            (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
            (3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
                b"/Contents 4 0 R >>"),
            (4, b"<< /Length %d >>\nstream\n" % len(stream) + stream +
                b"\nendstream")]
    out = bytearray(b"%PDF-1.4\n")
    offsets = {}
    for num, body in objs:
        offsets[num] = len(out)
        out += b"%d 0 obj\n" % num + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 5\n0000000000 65535 f \n"
    for num in range(1, 5):
        out += b"%010d 00000 n \n" % offsets[num]
    out += b"trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % xref
    return bytes(out)


PDF = make_pdf()
FILTERS = "/object-track*$object\n/ws-track*$websocket\n"

PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>team14</title></head><body>
<object data="/object-track.pdf" type="application/pdf"
 width="140" height="70"></object>
<iframe src="/sub" width="200" height="90"></iframe>
<iframe src="onyx://settings" width="10" height="10"></iframe>
<img src="onyx://settings">
<script>
function beacon(p){fetch(p).catch(function(){});}
try {
  var bad = new WebSocket('ws://' + location.host + '/ws-track-main');
  bad.onopen = function(){ beacon('/beacon-ws-main-open'); };
  bad.onerror = function(){ beacon('/beacon-ws-main-error'); };
} catch(e) { beacon('/beacon-ws-main-throw'); }
var w = new Worker('/worker.js');
w.onmessage = function(e){ beacon('/beacon-' + e.data); };
var sw = new SharedWorker('/shared.js');
sw.port.onmessage = function(e){ beacon('/beacon-' + e.data); };
sw.port.start();
var sw2 = new SharedWorker('/shared.js');
sw2.port.onmessage = function(e){ beacon('/beacon2-' + e.data); };
sw2.port.start();
setTimeout(function(){ beacon('/beacon-done'); }, 3500);
</script></body></html>"""

PAGE2 = """<!doctype html><html><body>page2
<object data="/object-track-page2.pdf" type="application/pdf"
 width="140" height="70"></object>
<script>fetch('/beacon-page2').catch(function(){});</script>
</body></html>"""

SUB = """<!doctype html><html><body>sub
<object data="/object-track-sub.pdf" type="application/pdf"
 width="120" height="60"></object></body></html>"""

WORKER = """
postMessage('worker-location-' + location.pathname.replace(/\\//g, '_'));
function probe(name, path) {
  try {
    var ws = new WebSocket('ws://' + location.host + path);
    ws.onopen = function(){ postMessage(name + '-open'); };
    ws.onerror = function(){ postMessage(name + '-error'); };
    ws.onclose = function(e){ postMessage(name + '-close-' + e.code); };
    if (name === 'worker-ws-ok') {
      ws.send('hello');  // قبل الفتح: يُصفّ في الوكيل
      ws.onmessage = function(e){ postMessage(name + '-msg-' + e.data); };
    }
  } catch(e) { postMessage(name + '-throw'); }
}
probe('worker-ws-track', '/ws-track-worker');
probe('worker-ws-ok', '/ws-ok-worker');
"""

# TEAM15: عامل مشترك — 'use strict' أول سطر يثبت أن
# سبق الحارس لم يكسر directive prologue (إسناد
# لغير معلّن يرمي في strict وحده)، والمشاركة تثبت
# بconnects=2 وجلب سكربت واحد، والموقع كما هو.
SHARED = """'use strict';
var strictOk = 'strict-broken';
try { onyxUndeclaredProbe = 1; } catch(e) { strictOk = 'strict-ok'; }
function probe(name, path) {
  try {
    var ws = new WebSocket('ws://' + location.host + path);
    ws.onopen = function(){ fetch('/beacon-' + name + '-open');
                            ws.send('hello'); };
    ws.onmessage = function(e){
      fetch('/beacon-' + name + '-msg-' + e.data); };
    ws.onerror = function(){ fetch('/beacon-' + name + '-error'); };
    ws.onclose = function(e){
      fetch('/beacon-' + name + '-close-' + e.code); };
  } catch(e) { fetch('/beacon-' + name + '-throw'); }
}
probe('shared-ws-track', '/ws-track-shared');
probe('shared-ws-ok', '/ws-ok-shared');
var connects = 0;
onconnect = function(e) {
  connects++;
  e.ports[0].postMessage(
    'shared-location-' + location.pathname.replace(/\\//g, '_') +
    '-connects-' + connects + '-' + strictOk);
};
"""

TLS_PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>team14 tls</title></head><body>tls
<script>
function beacon(p){fetch(p).catch(function(){});}
function probe(name, path) {
  try {
    var ws = new WebSocket('wss://' + location.host + path);
    ws.onopen = function(){ beacon('/beacon-' + name + '-open');
                            ws.send('hello'); };
    ws.onmessage = function(e){ beacon('/beacon-' + name + '-msg-' + e.data); };
    ws.onerror = function(){ beacon('/beacon-' + name + '-error'); };
    ws.onclose = function(e){ beacon('/beacon-' + name + '-close-' + e.code); };
  } catch(e) { beacon('/beacon-' + name + '-throw'); }
}
probe('wss-track', '/ws-track-tls');
probe('wss-ok', '/ws-ok-tls');
var w = new Worker('/tls-worker.js');
w.onmessage = function(e){ beacon('/beacon-' + e.data); };
setTimeout(function(){ beacon('/beacon-tls-done'); }, 4000);
</script></body></html>"""

TLS_WORKER = """
function probe(name, path) {
  try {
    var ws = new WebSocket('wss://' + location.host + path);
    ws.onopen = function(){ postMessage(name + '-open'); ws.send('hello'); };
    ws.onmessage = function(e){ postMessage(name + '-msg-' + e.data); };
    ws.onerror = function(){ postMessage(name + '-error'); };
    ws.onclose = function(e){ postMessage(name + '-close-' + e.code); };
  } catch(e) { postMessage(name + '-throw'); }
}
probe('worker-wss-track', '/ws-track-tls-worker');
probe('worker-wss-ok', '/ws-ok-tls-worker');
"""

MENU_PAGE = """<!doctype html><html lang=ar dir=rtl><head>
<meta charset=utf-8><title>قائمة</title></head>
<body style="margin:0;background:#181818;color:#eee;
font-family:sans-serif">
<a href="/landing" style="display:block;width:1200px;height:700px;
background:#1b1b1b;color:#ffcc00;font-size:28px;padding:40px">
رابط قائمة السياق</a></body></html>"""


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def handle_error(self, *args):
        pass

    def _send(self, body, ctype="text/html; charset=utf-8"):
        if isinstance(body, str):
            body = body.encode()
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
                if ln:
                    self.rfile.read(ln)
                self.wfile.write(b"\x81\x04pong")
                self.wfile.flush()
            time.sleep(0.4)
        except Exception:
            pass
        self.close_connection = True

    def do_GET(self):
        with LOCK:
            HITS.append(self.path)
        path = self.path.split("?")[0]
        if self.headers.get("Upgrade", "").lower() == "websocket":
            self._websocket()
        elif path == "/page":
            self._send(PAGE)
        elif path == "/page2":
            self._send(PAGE2)
        elif path == "/sub":
            self._send(SUB)
        elif path == "/worker.js":
            self._send(WORKER, "text/javascript")
        elif path == "/shared.js":
            self._send(SHARED, "text/javascript")
        elif path == "/tls-page":
            self._send(TLS_PAGE)
        elif path == "/tls-worker.js":
            self._send(TLS_WORKER, "text/javascript")
        elif path == "/menu-page":
            self._send(MENU_PAGE)
        elif path.endswith(".pdf"):
            self._send(PDF, "application/pdf")
        else:
            self._send(b"ok", "text/plain")

    do_POST = do_GET


def hits():
    with LOCK:
        return list(HITS)


def clear():
    with LOCK:
        HITS.clear()


def start_xvfb(width=1280, height=800):
    for n in range(700 + os.getpid() % 150, 1000):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", disp, "-screen", "0", "%dx%dx24" % (width, height)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def profile_dir(name, filters=True):
    path = os.path.join(BASE, name)
    os.makedirs(path, exist_ok=True)
    if filters:
        with open(os.path.join(path, "filters.txt"), "w") as f:
            f.write(FILTERS)
    return path


def run_host(display, args, hold=12, extra_env=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    if extra_env:
        env.update(extra_env)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    try:
        out, _ = proc.communicate(timeout=hold + 90)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


class InteractiveHost:
    """مضيف حي بسجل ملف حتى نقر/مفتاح حقيقي أثناء عمله."""

    def __init__(self, display, args, log_name):
        self.log_path = os.path.join(BASE, log_name)
        self.log_file = open(self.log_path, "w")
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
        self.proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                                     stdout=self.log_file,
                                     stderr=subprocess.STDOUT, text=True)

    def log(self):
        self.log_file.flush()
        with open(self.log_path) as f:
            return f.read()

    def wait_for(self, needle, timeout=45, count=1):
        start = time.time()
        while time.time() - start < timeout:
            if self.log().count(needle) >= count:
                return True
            if self.proc.poll() is not None:
                return self.log().count(needle) >= count
            time.sleep(0.3)
        return False

    def finish(self, timeout=60):
        try:
            rc = self.proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            rc = self.proc.wait()
        self.log_file.close()
        with open(self.log_path) as f:
            return rc, f.read()


def screenshot(display, path, width=1280, height=800):
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
         "-video_size", "%dx%d" % (width, height), "-i", display,
         "-frames:v", "1", path],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(0.3)
    return os.path.exists(path)


def load_image(path):
    from PIL import Image
    return Image.open(path).convert("RGB")


def region_dark_gold(im, x0, y0, x1, y1):
    dark = gold = 0
    for y in range(y0, min(y1, im.height)):
        for x in range(x0, min(x1, im.width)):
            r, g, b = im.getpixel((x, y))
            if 12 <= r <= 30 and 12 <= g <= 30 and 12 <= b <= 30:
                dark += 1
            if r > 200 and g > 160 and b < 60:
                gold += 1
    return dark, gold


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
        # 1) تنقّل أول/ثانٍ بلا مهلة + object + عامل ws + S23
        prof = profile_dir("profile1")
        clear()
        rc, out = run_host(display, [
            "--profile-dir=" + prof, "--no-restore",
            "--url=http://127.0.0.1:%d/page" % port,
            "--navigate-after=8|http://127.0.0.1:%d/page2" % port,
            "--hold-seconds=16"], hold=16)
        paths = hits()
        print("run1 hits:", paths)
        print("run1 log:", [ln for ln in out.splitlines() if any(
            k in ln for k in ("OBJECT_FETCH", "WORKER_GUARD", "BLOCKED",
                              "INTERNAL_BLOCKED", "LOAD_END"))])
        check("run1 exit 0", rc == 0, rc)
        check("first main nav learned before pause (frame-event/token)",
              "OBJECT_FETCH_MAIN" in out and
              ("via=frame-event" in out or "via=resource-token" in out),
              out[-1500:])
        check("no object owner timeout on first/second nav",
              "OBJECT_FETCH_TIMEOUT" not in out, out[-1500:])
        check("object blocked first page + subframe + page2",
              not any(p.startswith("/object-track") for p in paths), paths)
        check("page2 loaded after navigate", "/beacon-page2" in paths, paths)
        check("worker guard installed+eval",
              "WORKER_GUARD_INSTALLED" in out and
              "WORKER_GUARD_EVAL installed" in out, out[-1500:])
        check("worker ws blocked never reaches server",
              not any(p.startswith("/ws-track-worker") for p in paths),
              paths)
        check("worker ws blocked error/close 1006",
              "/beacon-worker-ws-track-error" in paths and
              "/beacon-worker-ws-track-close-1006" in paths, paths)
        check("worker ws blocked logged via worker-guard",
              "type=websocket via=worker-guard" in out, out[-1200:])
        check("legit worker ws opens, queued send echoes pong",
              "/beacon-worker-ws-ok-open" in paths and
              "/beacon-worker-ws-ok-msg-pong" in paths, paths)
        check("worker location preserved (no blob wrapper)",
              "/beacon-worker-location-_worker.js" in paths, paths)
        check("main ws still blocked by renderer guard",
              not any(p.startswith("/ws-track-main") for p in paths) and
              "/beacon-ws-main-error" in paths, paths)
        # TEAM15: عامل مشترك محجوب/شرعي بسبق حارس
        # لسكربته + قرار XHR متزامن معترض بالمضيف.
        check("shared worker guard installed",
              "SHARED_WORKER_GUARD_INSTALLED" in out, out[-1200:])
        check("shared worker ws blocked never reaches server",
              not any(p.startswith("/ws-track-shared") for p in paths),
              paths)
        check("shared worker ws blocked error/close 1006",
              "/beacon-shared-ws-track-error" in paths and
              "/beacon-shared-ws-track-close-1006" in paths, paths)
        check("shared worker ws blocked logged via renderer guard",
              "type=websocket via=renderer-guard" in out,
              out[-1200:])
        check("legit shared worker ws opens and echoes pong",
              "/beacon-shared-ws-ok-open" in paths and
              "/beacon-shared-ws-ok-msg-pong" in paths, paths)
        check("shared worker sharing+location+strict preserved",
              any("shared-location-_shared.js-connects-2-strict-ok"
                  in p for p in paths) and
              paths.count("/shared.js") == 1, paths)
        check("no decide endpoint traffic reaches server",
              not any(p.startswith("/.onyx-ws-decide") for p in paths),
              paths)
        check("S23-01 internal blocked from web",
              "INTERNAL_BLOCKED_FROM_WEB" in out or
              "INTERNAL_SUBRESOURCE_BLOCKED" in out, out[-1200:])

        # 2) wss حي TLS محلي: صفحة + عامل
        cert = os.path.join(BASE, "cert.pem")
        key = os.path.join(BASE, "key.pem")
        subprocess.run(
            ["openssl", "req", "-x509", "-newkey", "rsa:2048",
             "-keyout", key, "-out", cert, "-days", "1", "-nodes",
             "-subj", "/CN=127.0.0.1",
             "-addext", "subjectAltName=IP:127.0.0.1"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            check=True)
        tls_server = http.server.ThreadingHTTPServer(("127.0.0.1", 0),
                                                      Handler)
        ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        ctx.load_cert_chain(cert, key)
        tls_server.socket = ctx.wrap_socket(tls_server.socket,
                                            server_side=True)
        tls_port = tls_server.server_address[1]
        threading.Thread(target=tls_server.serve_forever,
                         daemon=True).start()
        try:
            prof2 = profile_dir("profile2")
            clear()
            rc, out = run_host(display, [
                "--profile-dir=" + prof2, "--no-restore",
                "--url=https://127.0.0.1:%d/tls-page" % tls_port,
                "--hold-seconds=14"], hold=14,
                extra_env={"ONYX_IGNORE_CERT_ERRORS": "1"})
            paths = hits()
            print("tls hits:", paths)
            print("tls log:", [ln for ln in out.splitlines() if any(
                k in ln for k in ("WORKER_GUARD", "BLOCKED",
                                  "OBJECT_FETCH_TIMEOUT", "LOAD_END"))])
            check("tls run exit 0", rc == 0, rc)
            check("wss page blocked never reaches TLS server",
                  not any(p.startswith("/ws-track-tls") and
                          "worker" not in p for p in paths), paths)
            check("wss page blocked error/close, never open",
                  "/beacon-wss-track-open" not in paths and
                  "/beacon-wss-track-error" in paths, paths)
            check("wss page legit opens over TLS and echoes",
                  "/beacon-wss-ok-open" in paths and
                  "/beacon-wss-ok-msg-pong" in paths, paths)
            check("wss worker blocked never reaches TLS server",
                  not any(p.startswith("/ws-track-tls-worker")
                          for p in paths), paths)
            check("wss worker legit opens over TLS and echoes",
                  "/beacon-worker-wss-ok-open" in paths and
                  "/beacon-worker-wss-ok-msg-pong" in paths, paths)
            check("no object timeout on https first nav",
                  "OBJECT_FETCH_TIMEOUT" not in out, out[-1200:])
        finally:
            tls_server.shutdown()

        # 3) خاصة: عامل شرعي يعمل وحارسه مركّب (عزل بروفايلها)
        clear()
        rc, out = run_host(display, [
            "--profile-dir=" + profile_dir("profile3"), "--no-restore",
            "--private",
            "--url=http://127.0.0.1:%d/page" % port,
            "--hold-seconds=12"], hold=12)
        paths = hits()
        print("private hits:", paths)
        check("private exit 0", rc == 0, rc)
        check("private worker guard installed",
              "WORKER_GUARD_INSTALLED" in out, out[-1200:])
        check("private legit worker ws opens",
              "/beacon-worker-ws-ok-open" in paths, paths)

        # 4) قائمة: نقر خارجي + Esc + حبة مدوّرة (إدخال حقيقي)
        prof4 = profile_dir("profile4", filters=False)
        host = InteractiveHost(display, [
            "--profile-dir=" + prof4, "--no-restore",
            "--url=http://127.0.0.1:%d/menu-page" % port,
            "--hold-seconds=55"], "menu.log")
        xtest = make_xtest(display)
        print("xtest backend:", xtest.backend)
        loaded = host.wait_for("LOAD_END", timeout=60)
        check("menu page loaded", loaded, host.log()[-1000:])
        time.sleep(2)
        pill_shot = os.path.join(SHOTS, "01-pill.png")
        screenshot(display, pill_shot)
        im = load_image(pill_shot)
        # أطول صف ذهبي في شريط التبويبات = حد الحبة العلوي
        best = None
        for y in range(0, 60):
            run_start = None
            for x in range(im.width):
                r, g, b = im.getpixel((x, y))
                gold = r > 200 and g > 160 and b < 60
                if gold and run_start is None:
                    run_start = x
                if (not gold or x == im.width - 1) and run_start is not None:
                    length = x - run_start
                    if best is None or length > best[0]:
                        best = (length, run_start, x - 1, y)
                    run_start = None
        print("pill gold run (len,x0,x1,y):", best)
        check("tab pill gold top border found",
              best is not None and best[0] > 80, best)
        if best:
            _, x0, x1, y0 = best
            corner = im.getpixel((max(0, x0 - 6), y0))
            arc = im.getpixel((x0 + 1, y0))
            print("pill corner outside px:", corner, "arc px:", arc)
            # زاوية مدوّرة: خارج القوس أسود الشريط، وعلى
            # القوس ذهبي؛ الشطف القديم كان أسود عبر 8px
            # في الصفين العلويين.
            check("pill corner outside arc is strip black",
                  corner[0] < 40 and corner[1] < 40 and corner[2] < 40,
                  corner)
            check("pill arc pixel gold (rounded, not chamfer)",
                  arc[0] > 160 and arc[1] > 110 and arc[2] < 90, arc)
            check("TAB_PILL rounded logged",
                  "TAB_PILL rounded=1" in host.log(), host.log()[-800:])

        def right_click(x, y):
            xtest.motion(x, y)
            time.sleep(0.4)
            xtest.button(3, True)
            time.sleep(0.2)
            xtest.button(3, False)
            time.sleep(0.8)

        right_click(700, 300)
        opened = host.wait_for("kind=context", timeout=30)
        check("context menu opened by real right click", opened,
              host.log()[-1200:])
        time.sleep(1)
        menu_shot = os.path.join(SHOTS, "02-context-menu.png")
        screenshot(display, menu_shot)
        im = load_image(menu_shot)
        # RTL: القائمة يسار النقر (380..700 تقريبًا)
        dark, gold = region_dark_gold(im, 390, 300, 690, 560)
        print("menu region dark/gold:", dark, gold)
        check("context menu dark surface visible", dark > 15000,
              (dark, gold))
        # نقر خارجي حقيقي بعيد عن القائمة
        xtest.click(1100, 650)
        dismissed = host.wait_for("dismissed=outside", timeout=20)
        check("outside click dismisses menu", dismissed,
              host.log()[-1200:])
        check("outside click cancels context callback once",
              host.log().count("canceled=1") == 1, host.log()[-1200:])
        time.sleep(1)
        after_shot = os.path.join(SHOTS, "03-after-outside.png")
        screenshot(display, after_shot)
        im = load_image(after_shot)
        # خلفية الصفحة داكنة أيضًا؛ ذهبي خط القائمة هو
        # المميّز الحقيقي لزوالها من المنطقة.
        dark2, gold2 = region_dark_gold(im, 390, 300, 690, 560)
        print("after outside dark/gold:", dark2, gold2)
        check("menu gone after outside click", gold2 < gold // 3,
              (gold, gold2))
        # إعادة فتح ثم Esc حقيقي
        right_click(700, 300)
        reopened = host.wait_for("CONTEXT_MENU rows", timeout=30, count=2)
        check("context menu reopened", reopened, host.log()[-1200:])
        esc = xtest._keycode_for(0xFF1B)
        check("escape keycode found", esc is not None, esc)
        if esc:
            xtest.key(esc[0], True)
            time.sleep(0.15)
            xtest.key(esc[0], False)
        esc_dismissed = host.wait_for("dismissed=escape", timeout=20)
        check("Esc dismisses menu", esc_dismissed, host.log()[-1200:])
        rc, out = host.finish(timeout=70)
        check("menu run exit 0", rc == 0, rc)

        # 5) تمرير قائمة عند فائض الارتفاع (نافذة قصيرة)
        xvfb.terminate()
        display, xvfb = start_xvfb(1280, 420)
        prof5 = profile_dir("profile5", filters=False)
        host = InteractiveHost(display, [
            "--profile-dir=" + prof5, "--no-restore",
            "--width=1280", "--height=420",
            "--url=http://127.0.0.1:%d/menu-page" % port,
            "--hold-seconds=45"], "scroll.log")
        xtest = make_xtest(display)
        loaded = host.wait_for("LOAD_END", timeout=60)
        check("scroll page loaded", loaded, host.log()[-1000:])
        time.sleep(2)
        xtest.motion(700, 200)
        time.sleep(0.4)
        xtest.button(3, True)
        time.sleep(0.2)
        xtest.button(3, False)
        opened = host.wait_for("scroll=1", timeout=30)
        check("menu scrolls when content exceeds height", opened,
              host.log()[-1500:])
        time.sleep(1)
        before = os.path.join(SHOTS, "04-scroll-before.png")
        screenshot(display, before, 1280, 420)
        # عجلة لأسفل فوق القائمة (زر X11 رقم 5)
        xtest.motion(540, 300)
        time.sleep(0.4)
        for _ in range(8):
            xtest.button(5, True)
            time.sleep(0.1)
            xtest.button(5, False)
            time.sleep(0.25)
        time.sleep(1)
        after = os.path.join(SHOTS, "05-scroll-after.png")
        screenshot(display, after, 1280, 420)
        im_before = load_image(before)
        im_after = load_image(after)
        diff = 0
        for y in range(120, 400):
            for x in range(390, 690, 3):
                if im_before.getpixel((x, y)) != im_after.getpixel((x, y)):
                    diff += 1
        print("scroll pixel diff samples:", diff)
        check("wheel scrolls menu content (pixels move)", diff > 200,
              diff)
        rc, out = host.finish(timeout=60)
        check("scroll run exit 0", rc == 0, rc)

        # 6) TEAM15: حوار طباعة نظام حقيقي (GTK) —
        # يفتح بفعل print-system (مسار PrintActive
        # نفسه)، لقطة تثبت سطحه، وEsc حقيقي يلغيه
        # بسجل إلغاء لا عيب not-wired.
        xvfb.terminate()
        display, xvfb = start_xvfb(1280, 800)
        prof6 = profile_dir("profile6", filters=False)
        host = InteractiveHost(display, [
            "--profile-dir=" + prof6, "--no-restore",
            "--url=http://127.0.0.1:%d/menu-page" % port,
            "--actions-after=6|print-system|",
            "--hold-seconds=45"], "print.log")
        xtest = make_xtest(display)
        opened = host.wait_for("system-dialog-opening", timeout=60)
        check("system print dialog opening (GTK)", opened,
              host.log()[-1500:])
        time.sleep(3)
        print_shot = os.path.join(SHOTS, "06-print-dialog.png")
        screenshot(display, print_shot)
        im = load_image(print_shot)
        # سطح حوار GTK فاتح عريض في المنتصف مقابل
        # صفحة داكنة: بكسلات فاتحة كثيرة في الوسط.
        light = 0
        for y in range(150, 650, 2):
            for x in range(300, 980, 2):
                r, g, b = im.getpixel((x, y))
                if r > 180 and g > 180 and b > 180:
                    light += 1
        print("print dialog light px sample:", light)
        check("system print dialog surface visible", light > 3000,
              light)
        esc = xtest._keycode_for(0xFF1B)
        if esc:
            xtest.key(esc[0], True)
            time.sleep(0.15)
            xtest.key(esc[0], False)
        cancelled = host.wait_for("system-dialog-cancelled",
                                  timeout=30)
        check("Esc cancels system print dialog", cancelled,
              host.log()[-1500:])
        check("no not-wired print defect anymore",
              "defect-system-print-dialog-not-wired" not in host.log()
              and "defect-system-print-job-not-wired" not in host.log(),
              host.log()[-1200:])
        rc, out = host.finish(timeout=60)
        check("print dialog run exit 0", rc == 0, rc)
    finally:
        xvfb.terminate()
        server.shutdown()
    print("shots:", SHOTS)
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
