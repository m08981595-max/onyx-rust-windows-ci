#!/usr/bin/env python3
"""إثبات حي TEAM12 لمنع الإعلانات/Shields في مضيف stage6.

صفحة واقعية محلية آمنة (محتوى + أصول شرعية + إعلانات/
متعقبات/تجميل/scriptlets) وخادم HTTP محلي يسجّل ما وصله،
وخادم DNS محلي يجيب CNAME مموّهًا لمتعقب مدمج. الحكم من
طلبات الخادم وbeacons الصفحة وسجل المضيف، لا من الواجهة.

يغطي: حجب شبكي مخصص/مدمج، أصول شرعية لا تنكسر، cosmetic
(ومحدد فاسد لا يقتل الباقي)، procedural has-text،
set-constant منقّط وقيمة []، redirect محلي، removeparam
المدمج على التنقل وحده (الفرعي سليم)، فك CNAME حي عبر
ONYX_CNAME_NAMESERVER، وعدّ سطور BLOCKED في السجل.

الاستعمال:
  ONYX_STAGE6_BIN=~/.cache/cef-spike-work/run/onyx-team12-stage6 \
      python3 test-team12-adblock-proof.py
مستوى الإثبات: محلي Linux CEF/Xvfb عند Muse فقط؛ لا جهاز
ولا Brave جنبًا لجنب ولا ادعاء توأم.
"""
import http.server
import os
import shutil
import socket
import struct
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
    for _v in ("ONYX_BIN", "ONYX_STAGE6_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
BASE = os.path.expanduser("~/.cache/onyx-team12-adblock-%d" % os.getpid())
HOLD = int(os.environ.get("ONYX_DIFF_HOLD", "20"))
PROFILE = os.path.join(BASE, "profile")
HITS = []
LOCK = threading.Lock()
DNS_QUERIES = []

FILTERS = """\
/custom-blocked*
/redir-script*$redirect=noop.js
##.ad-box
##.broken..selector
##.promo:has-text(Sponsored)
##+js(set-constant, adConfig.enabled, false)
##+js(set-constant, googletag.cmd, [])
"""

# صفحة خبر واقعية مصغرة: محتوى وأصول شرعية وإعلانات.
PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>news</title><link rel=stylesheet href="/assets/style.css"></head>
<body><article id=content><h1>Headline</h1><p>Real article text.</p>
<img src="/img/logo.png" alt=logo></article>
<div class="ad-box">BUY NOW</div>
<div class="promo">Sponsored deal</div>
<div class="promo" id="promo-real">Editorial pick</div>
<script src="/assets/app.js"></script>
<script>
function beacon(p){ fetch(p).catch(function(){}); }
function load(src, tag){
  var s=document.createElement('script'); s.src=src;
  s.onload=function(){beacon('/beacon-'+tag+'-onload')};
  s.onerror=function(){beacon('/beacon-'+tag+'-onerror')};
  document.head.appendChild(s);
}
load('/custom-blocked.js','custom');
load('/blocked-tracker.js','tracker');
load('/ads/banner.js','banner');
load('/redir-script.js','redir');
load('http://metrics.example.test/track.js','cloaked');
fetch('/api/data?utm_source=keepme&keep=1').catch(function(){});
window.addEventListener('load', function(){
  setTimeout(function(){
    var ad=document.querySelector('.ad-box');
    var promo=document.querySelector('.promo');
    var real=document.getElementById('promo-real');
    var content=document.getElementById('content');
    beacon('/beacon-cosmetic-ad-' +
      (getComputedStyle(ad).display==='none'?'hidden':'visible'));
    beacon('/beacon-procedural-promo-' +
      (getComputedStyle(promo).display==='none'?'hidden':'visible'));
    beacon('/beacon-procedural-real-' +
      (getComputedStyle(real).display==='none'?'hidden':'visible'));
    beacon('/beacon-content-' +
      (getComputedStyle(content).display==='none'?'hidden':'visible'));
    beacon('/beacon-scriptlet-dotted-' +
      (window.adConfig && window.adConfig.enabled===false?'ok':'bad'));
    beacon('/beacon-scriptlet-array-' +
      (window.googletag && Array.isArray(window.googletag.cmd)?'ok':'bad'));
  }, 300);
});
</script></body></html>"""

LANDING = "<!doctype html><html><body><h1>landing</h1></body></html>"


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        with LOCK:
            HITS.append(self.path)
        path = urllib.parse.urlparse(self.path).path
        if path == "/page":
            body, ctype = PAGE.encode(), "text/html; charset=utf-8"
        elif path == "/landing-page":
            body, ctype = LANDING.encode(), "text/html; charset=utf-8"
        elif path.endswith(".js"):
            body, ctype = b"window.__realScript=true;", "application/javascript"
        elif path.endswith(".css"):
            body, ctype = b"body{color:#111}", "text/css"
        elif path.endswith(".png"):
            body, ctype = b"\x89PNG\r\n\x1a\n", "image/png"
        else:
            body, ctype = b"ok", "text/plain"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def hit_paths():
    with LOCK:
        return list(HITS)


def clear_hits():
    with LOCK:
        HITS.clear()


# --- خادم DNS محلي: CNAME واحد مموّه لمتعقب مدمج ---
def dns_name(data, off):
    labels = []
    while True:
        ln = data[off]
        off += 1
        if ln == 0:
            break
        labels.append(data[off:off + ln].decode("ascii", "replace"))
        off += ln
    return ".".join(labels), off


def encode_name(name):
    out = b""
    for label in name.split("."):
        out += bytes([len(label)]) + label.encode()
    return out + b"\x00"


CNAME_MAP = {"metrics.example.test": "x.doubleclick.net"}


def dns_server(sock):
    while True:
        try:
            data, addr = sock.recvfrom(2048)
        except OSError:
            return
        if len(data) < 12:
            continue
        tid, _flags, qd = struct.unpack(">HHH", data[:6])
        try:
            qname, off = dns_name(data, 12)
            qtype, _qclass = struct.unpack(">HH", data[off:off + 4])
        except Exception:
            continue
        with LOCK:
            DNS_QUERIES.append(qname)
        question = data[12:off + 4]
        answers = b""
        ancount = 0
        target = CNAME_MAP.get(qname.lower())
        if target and qtype in (1, 5, 28):
            answers = (b"\xc0\x0c" + struct.pack(">HHIH", 5, 1, 60,
                                                 len(encode_name(target)))
                       + encode_name(target))
            ancount = 1
        header = struct.pack(">HHHHHH", tid, 0x8180, qd, ancount, 0, 0)
        packet = header + question + answers
        try:
            sock.sendto(packet, addr)
        except PermissionError:
            # بيئة Muse تحظر UDP sendto غير المتصل؛ الرد
            # بمقبس متصل مربوط بنفس المنفذ (SO_REUSEADDR)
            # يصل لحلّال Rust المتصل كما ثبت عمليًا.
            reply = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            reply.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            reply.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
            reply.bind(("127.0.0.1", sock.getsockname()[1]))
            reply.connect(addr)
            reply.send(packet)
            reply.close()


def run_host(display, args, extra_env=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1",
               DISPLAY=display, ONYX_PROFILE_DIR=PROFILE)
    if extra_env:
        env.update(extra_env)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    try:
        out, _ = proc.communicate(timeout=HOLD + 60)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out or ""


CHECKS = []


def check(name, ok, detail=""):
    CHECKS.append(ok)
    print("%s %s%s" % ("PASS" if ok else "FAIL", name,
                       (" :: " + detail) if detail and not ok else ""))


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "filters.txt"), "w") as f:
        f.write(FILTERS)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("gpc_enabled=false\n")

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()

    dns_sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    dns_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    dns_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEPORT, 1)
    dns_sock.bind(("127.0.0.1", 0))
    dns_port = dns_sock.getsockname()[1]
    threading.Thread(target=dns_server, args=(dns_sock,),
                     daemon=True).start()

    display = ":%d" % (210 + os.getpid() % 20)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        clear_hits()
        rc, out = run_host(
            display,
            ["--profile-dir=" + PROFILE,
             "--url=http://127.0.0.1:%d/page" % port,
             "--hold-seconds=%d" % HOLD, "--no-restore"],
            {"ONYX_CNAME_NAMESERVER": "127.0.0.1:%d" % dns_port})
        paths = hit_paths()
        check("exit 0", rc == 0, "rc=%r" % rc)
        # أصول شرعية لا تنكسر
        for asset in ("/assets/app.js", "/assets/style.css",
                      "/img/logo.png"):
            check("legit asset loads " + asset, asset in paths, repr(paths))
        check("subresource utm kept (removeparam is document-only)",
              "/api/data?utm_source=keepme&keep=1" in paths, repr(paths))
        # حجب شبكي
        check("custom-blocked never reaches server",
              "/custom-blocked.js" not in paths
              and "/beacon-custom-onerror" in paths, repr(paths))
        check("bundled tracker path blocked",
              "/blocked-tracker.js" not in paths, repr(paths))
        check("first-party /ads/banner script blocked (standard)",
              "/ads/banner.js" not in paths, repr(paths))
        check("redirect script served locally",
              "/beacon-redir-onload" in paths
              and "/redir-script.js" not in paths, repr(paths))
        # CNAME حي: المموّه يُحجب بقاعدة الكنسي المدمجة
        check("local DNS asked for cloaked host",
              "metrics.example.test" in DNS_QUERIES, repr(DNS_QUERIES))
        check("cloaked tracker blocked via CNAME uncloak",
              "metrics.example.test" in out and "BLOCKED" in out,
              out[-2000:])
        # cosmetic/procedural/scriptlets من beacons الصفحة نفسها
        check("cosmetic hides ad-box despite invalid selector in list",
              "/beacon-cosmetic-ad-hidden" in paths, repr(paths))
        check("procedural has-text hides sponsored promo",
              "/beacon-procedural-promo-hidden" in paths, repr(paths))
        check("procedural leaves editorial promo visible",
              "/beacon-procedural-real-visible" in paths, repr(paths))
        check("content stays visible (no breakage)",
              "/beacon-content-visible" in paths, repr(paths))
        check("set-constant dotted path applied",
              "/beacon-scriptlet-dotted-ok" in paths, repr(paths))
        check("set-constant [] is a real array",
              "/beacon-scriptlet-array-ok" in paths, repr(paths))
        # عدّادات: سطور BLOCKED/REDIRECT في سجل المضيف
        blocked_lines = [ln for ln in out.splitlines()
                         if "BLOCKED" in ln and "DUP" not in ln]
        check("host log counts >=4 blocked decisions",
              len(blocked_lines) >= 4, repr(blocked_lines))
        check("exit blocked_total counter >=5 (incl. redirect)",
              any("blocked_total=" in ln
                  and int(ln.rsplit("blocked_total=", 1)[1].split()[0]) >= 5
                  for ln in out.splitlines()), out[-500:])

        # تنقل رئيسي: removeparam المدمج بلا فلتر مخصص
        clear_hits()
        landing = ("http://127.0.0.1:%d/landing-page"
                   "?utm_source=x&fbclid=y&gclid=z&keep=1" % port)
        rc, out = run_host(
            display,
            ["--profile-dir=" + PROFILE, "--url=" + landing,
             "--hold-seconds=%d" % HOLD, "--no-restore"])
        paths = hit_paths()
        check("navigation exit 0", rc == 0, "rc=%r" % rc)
        check("bundled removeparam strips tracking on navigation",
              "/landing-page?keep=1" in paths, repr(paths))
    finally:
        xvfb.terminate()
        server.shutdown()
        dns_sock.close()
        shutil.rmtree(BASE, ignore_errors=True)

    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    sys.exit(main())
