#!/usr/bin/env python3
"""TEAM16 إثبات حي محلي: fetch/XHR داخل عامل مشترك.

طلبات العامل المشترك الفرعية تتجاوز معالجي موارد CEF
(مقاس TEAM15)، فالحارس المسبوق لسكربته يلفّ fetch و
XMLHttpRequest (وWebSocket كما TEAM15) وقرار كل طلب
http/https من Rust عبر BroadcastChannel لحارس عارض
الصفحة المنشئة برمز بروفايل/خاصة: محجوب لا يصل
الخادم، شرعي يصل بطريقته وترويساته، redirect يُخدم
محليًا، removeparam يعيد الكتابة، استثناء @@ يمر،
XHR متزامن يفشل مغلقًا، وShields مطفأة/خاصة بلا
فلاتر العادية تمرّر. محلي Linux/CEF/Xvfb فقط؛ لا
جهاز ولا تثبيت ولا Windows ولا ادعاء توأم Brave.
"""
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
BASE = os.path.expanduser("~/.cache/onyx-team16-sharedworker-%d"
                          % os.getpid())
HITS = []  # (method, path, x-probe header, body)
LOCK = threading.Lock()
RESULTS = []

FILTERS = """/sw-fetch-track*$xmlhttprequest
/sw-xhr-track*$xmlhttprequest
/sw-post-track*$xmlhttprequest
/sw-allowed*$xmlhttprequest
@@/sw-allowed*$xmlhttprequest
/sw-redir*$xmlhttprequest,redirect=noop.json
/sw-rewrite*$xmlhttprequest,removeparam=utm_*
/ws-track*$websocket
"""

PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>team16</title></head><body>
<script>
function beacon(p){fetch(p).catch(function(){});}
var sw = new SharedWorker('/shared.js');
sw.port.onmessage = function(e){ beacon('/beacon-' + e.data); };
sw.port.start();
var sw2 = new SharedWorker('/shared.js');
sw2.port.onmessage = function(e){ beacon('/beacon2-' + e.data); };
sw2.port.start();
setTimeout(function(){ beacon('/beacon-done'); }, 6000);
</script></body></html>"""

# العامل يبلّغ عبر port وحده؛ بلاغاته لا تلوّث قياس
# وصول طلباته نفسها إلى الخادم.
SHARED = """'use strict';
var strictOk = 'strict-broken';
try { onyxUndeclaredProbe = 1; } catch(e) { strictOk = 'strict-ok'; }
var ports = [];
var queuedReports = [];
function report(s){
  if (!ports.length) { queuedReports.push(s); return; }
  ports.forEach(function(p){ p.postMessage(s); });
}
function fetchProbe(name, path, init) {
  fetch(path, init).then(function(r){
    return r.text().then(function(t){
      report(name + '-' + r.status + '-' +
             t.replace('{}', 'json').replace(/[^A-Za-z0-9-]/g, ''));
    });
  }).catch(function(e){
    report(name + '-rejected-' + e.name);
  });
}
fetchProbe('fetch-track', '/sw-fetch-track');
fetchProbe('fetch-ok', '/sw-ok');
fetchProbe('fetch-post-ok', '/sw-post-ok',
  {method:'POST', headers:{'X-Probe':'fetch-post'},
   body:'hello-post'});
fetchProbe('fetch-post-track', '/sw-post-track',
  {method:'POST', body:'secret-post'});
fetchProbe('fetch-allowed', '/sw-allowed');
fetchProbe('fetch-redir', '/sw-redir');
fetchProbe('fetch-rewrite', '/sw-rewrite?utm_source=x&keep=1');
fetchProbe('fetch-data', 'data:text/plain,dataok');
function xhrProbe(name, path, sync) {
  try {
    var x = new XMLHttpRequest();
    x.open('GET', path, !sync);
    x.setRequestHeader('X-Probe', name);
    x.onload = function(){
      report(name + '-load-' + this.status + '-' + this.readyState +
             '-' + String(this.responseText)
               .replace('{}', 'json').replace(/[^A-Za-z0-9-]/g, ''));
    };
    x.onerror = function(){
      report(name + '-error-' + this.status + '-' + this.readyState);
    };
    x.send();
    if (sync)
      report(name + '-sync-' + x.status + '-' +
             String(x.responseText).replace('{}', 'json').replace(/[^A-Za-z0-9-]/g, ''));
  } catch(e) {
    report(name + '-throw-' + e.name);
  }
}
xhrProbe('xhr-track', '/sw-xhr-track', false);
xhrProbe('xhr-ok', '/sw-xhr-ok', false);
xhrProbe('xhr-redir', '/sw-redir', false);
xhrProbe('xhr-sync-track', '/sw-xhr-track', true);
xhrProbe('xhr-sync-ok', '/sw-xhr-ok', true);
try {
  var bad = new WebSocket('ws://' + location.host + '/ws-track-shared');
  bad.onopen = function(){ report('shared-ws-track-open'); };
  bad.onerror = function(){ report('shared-ws-track-error'); };
  bad.onclose = function(e){
    report('shared-ws-track-close-' + e.code); };
} catch(e) { report('shared-ws-track-throw'); }
var connects = 0;
onconnect = function(e) {
  connects++;
  ports.push(e.ports[0]);
  queuedReports.forEach(function(s){ e.ports[0].postMessage(s); });
  queuedReports = [];
  e.ports[0].postMessage(
    'shared-location-' + location.pathname.replace(/\\//g, '_') +
    '-connects-' + connects + '-' + strictOk);
};
"""


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def handle_error(self, *args):
        pass

    def _send(self, body, ctype="text/plain"):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _handle(self):
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length).decode("utf-8", "replace") \
            if length else ""
        with LOCK:
            HITS.append((self.command, self.path,
                         self.headers.get("X-Probe", ""), body))
        path = urllib.parse.urlparse(self.path).path
        if self.headers.get("Upgrade", "").lower() == "websocket":
            self.send_response(400)
            self.send_header("Content-Length", "0")
            self.end_headers()
            self.close_connection = True
        elif path == "/page":
            self._send(PAGE, "text/html; charset=utf-8")
        elif path == "/shared.js":
            self._send(SHARED, "text/javascript")
        else:
            self._send("ok")

    do_GET = _handle
    do_POST = _handle


def hits():
    with LOCK:
        return list(HITS)


def paths():
    return [h[1] for h in hits()]


def clear():
    with LOCK:
        HITS.clear()


def start_xvfb():
    for n in range(700 + os.getpid() % 150, 1000):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", disp, "-screen", "0", "1280x800x24"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def run_host(display, args, hold=14):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    try:
        out, _ = proc.communicate(timeout=hold + 90)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    profile = os.path.join(BASE, "profile")
    os.makedirs(profile)
    with open(os.path.join(profile, "filters.txt"), "w") as f:
        f.write(FILTERS)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    page = "--url=http://127.0.0.1:%d/page" % port
    base_args = ["--profile-dir=" + profile, "--no-restore"]
    try:
        # 1) Shields مفعلة + فلاتر بروفايل النافذة
        clear()
        rc, out = run_host(display, base_args + [page,
                                                 "--hold-seconds=14"])
        hs, ps = hits(), paths()
        print("run1 hits:", hs)
        print("run1 log:", [ln for ln in out.splitlines() if any(
            k in ln for k in ("SHARED_WORKER", "BLOCKED",
                              "SHIELDS_DECISION"))])
        check("run1 exit 0", rc == 0, rc)
        check("shared worker guard installed",
              "SHARED_WORKER_GUARD_INSTALLED" in out, out[-1200:])
        check("fetch blocked never reaches server + rejects TypeError",
              not any(p.startswith("/sw-fetch-track") for p in ps) and
              "/beacon-fetch-track-rejected-TypeError" in ps, ps)
        check("legit fetch reaches server and returns body",
              "/sw-ok" in ps and "/beacon-fetch-ok-200-ok" in ps, ps)
        check("legit fetch POST method/header/body preserved",
              any(h[0] == "POST" and h[1] == "/sw-post-ok" and
                  h[2] == "fetch-post" and h[3] == "hello-post"
                  for h in hs) and
              "/beacon-fetch-post-ok-200-ok" in ps, hs)
        check("blocked fetch POST never reaches server",
              not any(p.startswith("/sw-post-track") for p in ps) and
              "/beacon-fetch-post-track-rejected-TypeError" in ps, ps)
        check("@@ exception fetch reaches server",
              "/sw-allowed" in ps and
              "/beacon-fetch-allowed-200-ok" in ps, ps)
        check("fetch $redirect served locally, never reaches server",
              not any(p.startswith("/sw-redir") for p in ps) and
              "/beacon-fetch-redir-200-json" in ps, ps)
        check("fetch $removeparam rewrites url before server",
              "/sw-rewrite?keep=1" in ps and
              not any("utm_source" in p for p in ps) and
              "/beacon-fetch-rewrite-200-ok" in ps, ps)
        check("fetch data: passes native (outside adblock)",
              "/beacon-fetch-data-200-dataok" in ps, ps)
        check("XHR blocked never reaches server, error status0 rs4",
              not any(p.startswith("/sw-xhr-track") for p in ps) and
              "/beacon-xhr-track-error-0-4" in ps, ps)
        check("legit XHR reaches server with header, load 200 rs4",
              any(h[1] == "/sw-xhr-ok" and h[2] == "xhr-ok"
                  for h in hs) and
              "/beacon-xhr-ok-load-200-4-ok" in ps, hs)
        check("XHR $redirect served locally load 200 {}",
              "/beacon-xhr-redir-load-200-4-json" in ps, ps)
        check("sync XHR fail-closed (blocked and legit alike)",
              "/beacon-xhr-sync-track-throw-NetworkError" in ps and
              "/beacon-xhr-sync-ok-throw-NetworkError" in ps, ps)
        check("websocket still blocked via guard (TEAM15 regression)",
              not any(p.startswith("/ws-track-shared") for p in ps) and
              "/beacon-shared-ws-track-error" in ps and
              "/beacon-shared-ws-track-close-1006" in ps, ps)
        check("blocked logged type=xmlhttprequest via renderer guard",
              out.count("type=xmlhttprequest via=renderer-guard") >= 3,
              out[-1500:])
        check("sharing+location+strict preserved, script fetched once",
              any("shared-location-_shared.js-connects-2-strict-ok"
                  in p for p in ps) and ps.count("/shared.js") == 1, ps)

        # 2) Shields مطفأة للموقع: لا حارس، الكل يمر
        #    بما فيه XHR المتزامن الأصلي.
        with open(os.path.join(profile, "profile.txt"), "w") as f:
            f.write("site=127.0.0.1;false;2;2;2;0;0;false;0;true\n")
        clear()
        rc, out = run_host(display, base_args + [page,
                                                 "--hold-seconds=14"])
        ps = paths()
        print("shields-off hits:", ps)
        check("shields-off exit 0", rc == 0, rc)
        check("shields off: guard skipped logged",
              "SHARED_WORKER_GUARD_SKIPPED" in out and
              "shields=off" in out, out[-1200:])
        check("shields off: blocked-by-filter fetch/XHR reach server",
              "/sw-fetch-track" in ps and "/sw-xhr-track" in ps and
              "/beacon-fetch-track-200-ok" in ps, ps)
        check("shields off: sync XHR native works",
              "/beacon-xhr-sync-ok-sync-200-ok" in ps, ps)
        os.remove(os.path.join(profile, "profile.txt"))

        # 3) خاصة: بروفايلها المؤقت بلا فلاتر العادية؛
        #    حارسها مركّب برمزها والشرعي والمحجوب-بالعادية
        #    يمران، فلا تسرب قرار بروفايل النافذة العادية.
        clear()
        rc, out = run_host(display, base_args + ["--private", page,
                                                 "--hold-seconds=14"])
        ps = paths()
        print("private hits:", ps)
        print("private log:", [ln for ln in out.splitlines() if any(
            k in ln for k in ("SHARED_WORKER", "BLOCKED"))])
        check("private exit 0", rc == 0, rc)
        check("private shared worker guard installed (own token)",
              "SHARED_WORKER_GUARD_INSTALLED" in out, out[-1200:])
        check("private legit fetch/XHR work",
              "/beacon-fetch-ok-200-ok" in ps and
              "/beacon-xhr-ok-load-200-4-ok" in ps, ps)
        check("private does not inherit normal profile filters",
              "/sw-fetch-track" in ps and
              "/beacon-fetch-track-200-ok" in ps, ps)
    finally:
        xvfb.terminate()
        server.shutdown()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
