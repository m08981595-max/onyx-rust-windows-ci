#!/usr/bin/env python3
"""موجة 17ج: تشخيص لماذا لا يتقدم فيديو YouTube في CEF/Xvfb.

ثلاث مراحل بأدلة JS/سجل، لا لقطة وحدها:
1) --local: صفحة 127.0.0.1 حتمية: canPlayType +
   MediaSource.isTypeSupported لكودكات (H.264/AAC/VP9/
   VP8/Opus/AV1) وتشغيل فعلي لملفات مولّدة محليًا
   (WebM VP9+Opus، WebM VP8+Opus، MP4 H.264+AAC)
   بقياسات currentTime/readyState/error عبر beacons.
   بلا مفتاح autoplay: كتم=مسموح افتراضيًا، صوت=يُرفض.
2) --youtube: YouTube حقيقي (نفس فيديو موجة 16)
   بShields مفعّلة، عبر CDP (--remote-debugging-port
   مفتاح اختبار فقط): حالة المشغّل كل 5 ثوانٍ
   (currentTime/readyState/paused/error/buffered/
   ad-showing/مفاتيح playerResponse/صيغ streamingData)
   + أحداث شبكة googlevideo/videoplayback/إعلان
   + نقرة حقيقية على المشغّل + لقطة + سجل BLOCKED.
3) --youtube-control: نفسها وShields مطفأة من
   البروفايل (shields_enabled_default=false) لفصل
   أثر scriptlet/الحجب عن أثر البيئة/الكودك/الشبكة.

الاستعمال:
  ONYX_BIN=~/.cache/cef-spike-work/run/onyx-wave16-stage7 \
      python3 test-wave17-youtube.py [--local] [--youtube]
                                     [--youtube-control]
بلا أعلام: local + youtube.
مستوى الإثبات: محلي Linux CEF/Xvfb عند Muse فقط.
لا ادعاء توأم ولا إلغاء إعلانات كامل.
"""
import base64
import hashlib
import http.server
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import threading
import time
import urllib.parse
import urllib.request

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
BASE = os.path.expanduser("~/.cache/onyx-wave17-%d" % os.getpid())
SHOTS = os.path.join(HERE, "wave17-shots")
W, H = 1344, 756
YT_URL = "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
BEACONS = []
LOCK = threading.Lock()
CHECKS = []


def check(name, ok, detail=""):
    CHECKS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:500]) if detail else ""), flush=True)


# ---------- خادم محلي للمرحلة 1 ----------
MEDIA = {}  # name -> (bytes, ctype)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        u = urllib.parse.urlparse(self.path)
        if u.path == "/beacon":
            q = urllib.parse.parse_qs(u.query)
            with LOCK:
                BEACONS.append(q.get("d", [""])[0])
            body = b"ok"
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if u.path in MEDIA:
            body, ctype = MEDIA[u.path]
            rng = self.headers.get("Range", "")
            m = re.match(r"bytes=(\d+)-(\d*)", rng or "")
            if m:
                start = int(m.group(1))
                end = int(m.group(2)) if m.group(2) else len(body) - 1
                end = min(end, len(body) - 1)
                chunk = body[start:end + 1]
                self.send_response(206)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Range",
                                 "bytes %d-%d/%d" % (start, end, len(body)))
                self.send_header("Accept-Ranges", "bytes")
                self.send_header("Content-Length", str(len(chunk)))
                self.end_headers()
                self.wfile.write(chunk)
            else:
                self.send_response(200)
                self.send_header("Content-Type", ctype)
                self.send_header("Accept-Ranges", "bytes")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
            return
        if u.path == "/page":
            body = LOCAL_PAGE.encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        self.send_response(404)
        self.end_headers()


LOCAL_PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>wave17 local media</title></head><body>
<h1>wave17 local media probe</h1><div id=box></div>
<script>
function beacon(o){ fetch('/beacon?d='+encodeURIComponent(
  JSON.stringify(o))).catch(function(){}); }
var TYPES = [
 'video/mp4; codecs="avc1.640028, mp4a.40.2"',
 'video/mp4; codecs="avc1.42E01E"',
 'audio/mp4; codecs="mp4a.40.2"',
 'video/webm; codecs="vp9, opus"',
 'video/webm; codecs="vp8, vorbis"',
 'video/webm; codecs="vp8, opus"',
 'audio/webm; codecs="opus"',
 'video/mp4; codecs="av01.0.08M.08, mp4a.40.2"',
 'video/webm; codecs="av01.0.08M.08, opus"'
];
var probe = document.createElement('video');
var matrix = {};
TYPES.forEach(function(t){
  matrix[t] = {canPlay: probe.canPlayType(t),
    mse: (window.MediaSource && MediaSource.isTypeSupported)
      ? MediaSource.isTypeSupported(t) : 'no-mse'};
});
beacon({kind:'matrix', matrix:matrix,
  ua:navigator.userAgent,
  mse: !!window.MediaSource,
  audioCtx: (function(){ try {
    var ac = new (window.AudioContext||window.webkitAudioContext)();
    return ac.state; } catch(e){ return 'err:'+e.name; } })()});

var FILES = [
  {name:'vp9opus', src:'/vp9opus.webm', muted:true},
  {name:'vp8opus', src:'/vp8opus.webm', muted:true},
  {name:'h264aac', src:'/h264aac.mp4', muted:true},
  {name:'vp9opus-unmuted', src:'/vp9opus.webm', muted:false}
];
var idx = 0;
function state(v, name, tag){
  beacon({kind:'state', name:name, tag:tag,
    ct:+v.currentTime.toFixed(2), dur:v.duration||0,
    rs:v.readyState, ns:v.networkState, paused:v.paused,
    muted:v.muted, vw:v.videoWidth, vh:v.videoHeight,
    err: v.error ? {code:v.error.code, msg:v.error.message} : null,
    buf: v.buffered.length ? +v.buffered.end(
      v.buffered.length-1).toFixed(2) : null});
}
function next(){
  if (idx >= FILES.length){ beacon({kind:'done'}); return; }
  var f = FILES[idx++];
  var v = document.createElement('video');
  v.width = 640; v.height = 360; v.controls = true;
  v.muted = f.muted; v.playsInline = true; v.src = f.src;
  document.getElementById('box').appendChild(v);
  ['loadedmetadata','canplay','playing','waiting','stalled',
   'error','ended'].forEach(function(ev){
    v.addEventListener(ev, function(){ state(v, f.name, ev); });
  });
  var p = v.play();
  if (p && p.catch) p.catch(function(e){
    beacon({kind:'play-rejected', name:f.name,
            err:e.name+': '+e.message}); });
  [1000,3000,5500].forEach(function(ms){
    setTimeout(function(){ state(v, f.name, 't+'+ms); }, ms); });
  setTimeout(function(){ v.pause(); next(); }, 6500);
}
window.addEventListener('load', function(){ setTimeout(next, 300); });
</script></body></html>"""


def gen_media():
    os.makedirs(BASE, exist_ok=True)
    specs = [
        ("vp9opus.webm", "video/webm",
         ["-c:v", "libvpx-vp9", "-b:v", "400k", "-c:a", "libopus"]),
        ("vp8opus.webm", "video/webm",
         ["-c:v", "libvpx", "-b:v", "400k", "-c:a", "libopus"]),
        ("h264aac.mp4", "video/mp4",
         ["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac",
          "-movflags", "+faststart"]),
    ]
    for name, ctype, codecs in specs:
        path = os.path.join(BASE, name)
        r = subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error",
             "-f", "lavfi", "-i", "testsrc=size=640x360:rate=25",
             "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000",
             "-t", "12", "-shortest"] + codecs + [path],
            capture_output=True, text=True, timeout=180)
        if r.returncode != 0:
            print("ffmpeg gen failed", name, r.stderr[:300])
            continue
        with open(path, "rb") as f:
            MEDIA["/" + name] = (f.read(), ctype)
        print("media", name, len(MEDIA["/" + name][0]), "bytes")


# ---------- بنية تشغيل المضيف ----------
def start_xvfb():
    for n in range(320 + os.getpid() % 180, 560):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", disp, "-nolock", "-screen", "0",
             "%dx%dx24" % (W, H)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def shot(display, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
         "-video_size", "%dx%d" % (W, H), "-i", display,
         "-frames:v", "1", path],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=30)


def make_profile(name, extra=""):
    profile = os.path.join(BASE, name)
    os.makedirs(profile, exist_ok=True)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("gpc_enabled=false\n" + extra)
    return profile


def launch(display, profile, args, extra_env=None):
    tmpdir = os.path.join(BASE, "tmp")
    os.makedirs(tmpdir, exist_ok=True)
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
               ONYX_PROFILE_DIR=profile, TMPDIR=tmpdir)
    if extra_env:
        env.update(extra_env)
    return subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)


def finish(proc, hold):
    try:
        out, _ = proc.communicate(timeout=hold + 60)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out or ""


# ---------- عميل CDP/WebSocket أدنى ----------
class WS:
    def __init__(self, url):
        u = urllib.parse.urlparse(url)
        self.sock = socket.create_connection((u.hostname, u.port),
                                             timeout=15)
        key = base64.b64encode(os.urandom(16)).decode()
        path = u.path + (("?" + u.query) if u.query else "")
        req = ("GET %s HTTP/1.1\r\nHost: %s:%d\r\nUpgrade: websocket\r\n"
               "Connection: Upgrade\r\nSec-WebSocket-Key: %s\r\n"
               "Sec-WebSocket-Version: 13\r\n\r\n"
               % (path, u.hostname, u.port, key))
        self.sock.sendall(req.encode())
        buf = b""
        while b"\r\n\r\n" not in buf:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise RuntimeError("ws handshake closed")
            buf += chunk
        head, self.buf = buf.split(b"\r\n\r\n", 1)
        if b" 101" not in head.split(b"\r\n")[0]:
            raise RuntimeError("ws handshake: " + head[:200].decode(
                "utf-8", "replace"))
        self.next_id = 0
        self.events = []

    def _send_frame(self, opcode, payload):
        mask = os.urandom(4)
        n = len(payload)
        if n < 126:
            head = struct.pack("BB", 0x80 | opcode, 0x80 | n)
        elif n < 65536:
            head = struct.pack("!BBH", 0x80 | opcode, 0x80 | 126, n)
        else:
            head = struct.pack("!BBQ", 0x80 | opcode, 0x80 | 127, n)
        masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        self.sock.sendall(head + mask + masked)

    def _recv_exact(self, n):
        while len(self.buf) < n:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise RuntimeError("ws closed")
            self.buf += chunk
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def recv_msg(self, timeout=15):
        self.sock.settimeout(timeout)
        payload = b""
        while True:
            b0, b1 = self._recv_exact(2)
            fin, opcode = b0 & 0x80, b0 & 0x0F
            n = b1 & 0x7F
            if n == 126:
                n = struct.unpack("!H", self._recv_exact(2))[0]
            elif n == 127:
                n = struct.unpack("!Q", self._recv_exact(8))[0]
            data = self._recv_exact(n) if n else b""
            if opcode == 9:      # ping -> pong
                self._send_frame(0xA, data)
                continue
            if opcode == 8:
                raise RuntimeError("ws close frame")
            payload += data
            if fin:
                return payload.decode("utf-8", "replace")

    def call(self, method, params=None, timeout=20):
        self.next_id += 1
        mid = self.next_id
        self._send_frame(1, json.dumps(
            {"id": mid, "method": method,
             "params": params or {}}).encode())
        deadline = time.time() + timeout
        while time.time() < deadline:
            msg = json.loads(self.recv_msg(
                timeout=max(1, deadline - time.time())))
            if msg.get("id") == mid:
                return msg
            self.events.append(msg)
        raise TimeoutError(method)

    def drain(self, seconds):
        """اجمع أحداثًا واردة لمدة قصيرة بلا نداء."""
        end = time.time() + seconds
        self.sock.settimeout(0.5)
        while time.time() < end:
            try:
                msg = json.loads(self.recv_msg(timeout=0.5))
                if "method" in msg:
                    self.events.append(msg)
            except (socket.timeout, TimeoutError):
                pass
            except Exception:
                break


def cdp_targets(port):
    with urllib.request.urlopen(
            "http://127.0.0.1:%d/json/list" % port, timeout=5) as r:
        return json.loads(r.read().decode())


YT_STATE_JS = r"""
(()=>{const v=document.querySelector('video');
const p=document.querySelector('.html5-video-player');
const pr=window.ytInitialPlayerResponse;
const r=v?v.getBoundingClientRect():null;
return JSON.stringify({href:location.href,title:document.title,
v:v?{ct:+v.currentTime.toFixed(2),dur:v.duration||0,rs:v.readyState,
ns:v.networkState,paused:v.paused,ended:v.ended,muted:v.muted,
err:v.error?{code:v.error.code,msg:v.error.message}:null,
buf:v.buffered.length?[+v.buffered.start(0).toFixed(2),
+v.buffered.end(v.buffered.length-1).toFixed(2)]:null,
vw:v.videoWidth,vh:v.videoHeight,
rect:r?{x:r.x,y:r.y,w:r.width,h:r.height}:null}:null,
playerClass:p?p.className.slice(0,160):null,
adShowing:!!document.querySelector('.ad-showing'),
skipBtn:!!document.querySelector(
 '.ytp-skip-ad-button,.ytp-ad-skip-button,.ytp-ad-skip-button-modern'),
playResult:window.__w17play||null,
prKeys:pr?Object.keys(pr):null,
adPlacements:pr?('adPlacements' in pr?String(pr.adPlacements):'ABSENT'):null,
playerAds:pr?('playerAds' in pr?String(pr.playerAds):'ABSENT'):null,
playability:pr&&pr.playabilityStatus?pr.playabilityStatus.status:null,
formats:pr&&pr.streamingData?(pr.streamingData.adaptiveFormats||[])
 .slice(0,8).map(f=>f.mimeType+' itag='+f.itag):null,
nFormats:pr&&pr.streamingData?
 (pr.streamingData.adaptiveFormats||[]).length:null,
consent:!!document.querySelector(
 'ytd-consent-bump-v2-lightbox,tp-yt-paper-dialog'),
signInWall:!!document.querySelector('ytd-enforcement-message-view-model')
})})()
"""

CODEC_JS = r"""
(()=>{const v=document.createElement('video');const T=[
 'video/mp4; codecs="avc1.640028, mp4a.40.2"',
 'audio/mp4; codecs="mp4a.40.2"',
 'video/webm; codecs="vp9, opus"',
 'video/webm; codecs="vp8, vorbis"',
 'audio/webm; codecs="opus"',
 'video/mp4; codecs="av01.0.08M.08, mp4a.40.2"'];
const m={};T.forEach(t=>{m[t]={canPlay:v.canPlayType(t),
 mse:window.MediaSource?MediaSource.isTypeSupported(t):'no-mse'}});
return JSON.stringify(m)})()
"""


def evaluate(ws, expr):
    out = _evaluate_once(ws, expr)
    if not isinstance(out, dict):
        out = {"__raw": str(out)}
    if out.get("__raw") in ("None", ""):
        time.sleep(1.0)
        out = _evaluate_once(ws, expr)
    return out


def _evaluate_once(ws, expr):
    r = ws.call("Runtime.evaluate",
                {"expression": expr, "returnByValue": True})
    res = r.get("result", {}).get("result", {})
    if "exceptionDetails" in r.get("result", {}):
        return {"__exc": str(r["result"]["exceptionDetails"])[:300]}
    val = res.get("value")
    if isinstance(val, str):
        try:
            return json.loads(val)
        except ValueError:
            return {"__raw": val[:500]}
    return {"__raw": str(val)[:500]}


# ---------- المرحلة 1: محلي ----------
def phase_local(display):
    print("== phase local ==", flush=True)
    gen_media()
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    profile = make_profile("local-profile")
    proc = launch(display, profile,
                  ["--profile-dir=" + profile,
                   "--url=http://127.0.0.1:%d/page" % port,
                   "--no-restore", "--width=%d" % W, "--height=%d" % H,
                   "--hold-seconds=40"])
    time.sleep(34)
    shot(display, os.path.join(SHOTS, "local.png"))
    rc, out = finish(proc, 40)
    server.shutdown()
    with open(os.path.join(SHOTS, "local.log"), "w") as f:
        f.write(out)
    check("local exit 0", rc == 0, rc)
    with LOCK:
        raw = list(BEACONS)
    objs = []
    for b in raw:
        try:
            objs.append(json.loads(b))
        except ValueError:
            pass
    for o in objs:
        print("BEACON", json.dumps(o)[:700], flush=True)
    with open(os.path.join(SHOTS, "local-beacons.json"), "w") as f:
        json.dump(objs, f, ensure_ascii=False, indent=1)
    matrix = next((o for o in objs if o.get("kind") == "matrix"), None)
    check("local codec matrix received", matrix is not None)
    for name in ("vp9opus", "vp8opus"):
        states = [o for o in objs if o.get("kind") == "state"
                  and o.get("name") == name]
        cts = [o["ct"] for o in states]
        check("local %s currentTime advances" % name,
              bool(cts) and max(cts) >= 1.5
              and cts[-1] > cts[0], cts)
        errs = [o for o in states if o.get("err")]
        check("local %s no media error" % name, not errs, errs[:1])
    # H.264/AAC: توزيعة CEF هنا بلا كودكات مملوكة؛
    # الفحص يثبت الغياب صراحة لا يعدّه نجاح تشغيل.
    h = [o for o in objs if o.get("kind") == "state"
         and o.get("name") == "h264aac"]
    check("local h264aac unsupported in this CEF build "
          "(DEMUXER_ERROR_NO_SUPPORTED_STREAMS)",
          any((o.get("err") or {}).get("code") == 4 for o in h),
          h[:1])
    rej = [o for o in objs if o.get("kind") == "play-rejected"]
    print("play-rejected:", rej, flush=True)
    return objs


# ---------- المرحلتان 2/3: YouTube عبر CDP ----------
def phase_youtube(display, control=False, intervene=True):
    tag = "youtube-control" if control else "youtube"
    print("== phase %s ==" % tag, flush=True)
    profile = make_profile(
        tag + "-profile",
        "shields_enabled_default=false\n" if control else "")
    port = 19300 + (os.getpid() % 400) + (7 if control else 0)
    proc = launch(
        display, profile,
        ["--profile-dir=" + profile,
         "--url=about:blank",
         "--no-restore", "--width=%d" % W, "--height=%d" % H,
         "--hold-seconds=170",
         "--ignore-certificate-errors",
         "--autoplay-policy=no-user-gesture-required",
         "--remote-debugging-port=%d" % port,
         "--remote-allow-origins=*"],
        extra_env={"ONYX_IGNORE_CERT_ERRORS": "1"})
    samples = []
    net = []
    try:
        ws = None
        deadline = time.time() + 40
        while time.time() < deadline and ws is None:
            try:
                for t in cdp_targets(port):
                    if t.get("type") == "page" and \
                            t.get("webSocketDebuggerUrl"):
                        ws = WS(t["webSocketDebuggerUrl"])
                        print("CDP target:", t.get("url"), flush=True)
                        break
            except Exception as e:
                print("CDP wait:", e, flush=True)
            if ws is None:
                time.sleep(1.5)
        check(tag + " CDP attached", ws is not None)
        if ws is None:
            return samples
        ws.call("Page.enable")
        ws.call("Network.enable")
        ws.call("Runtime.enable")
        ws.call("Page.navigate", {"url": YT_URL})
        t0 = time.time()
        clicked = False
        play_tried = False
        shot_done = False
        while time.time() - t0 < 125:
            ws.drain(4.2)
            try:
                st = evaluate(ws, YT_STATE_JS)
            except Exception as e:
                # مهلة CDP تحت الحمل لا تقتل الجلسة كلها.
                print("YT evaluate timeout/err:", e, flush=True)
                continue
            st["t"] = round(time.time() - t0, 1)
            samples.append(st)
            print("YT", json.dumps(st)[:900], flush=True)
            v = st.get("v") or {}
            if intervene and not play_tried and v and st["t"] > 12:
                play_tried = True
                evaluate(ws, "(()=>{const v=document.querySelector("
                             "'video');window.__w17play='pending';"
                             "if(v){v.muted=true;const p=v.play();"
                             "if(p&&p.then)p.then(()=>window.__w17play="
                             "'resolved').catch(e=>window.__w17play="
                             "e.name+': '+e.message);}return '\"ok\"'})()")
                print("YT js play() attempted (muted)", flush=True)
            if intervene and not clicked and v and v.get("rect") \
                    and st["t"] > 30 \
                    and (v.get("paused") or v.get("ct", 0) < 0.5):
                clicked = True
                r = v["rect"]
                x, y = r["x"] + r["w"] / 2, r["y"] + r["h"] / 2
                for typ in ("mousePressed", "mouseReleased"):
                    ws.call("Input.dispatchMouseEvent",
                            {"type": typ, "x": x, "y": y,
                             "button": "left", "clickCount": 1})
                print("YT real click at player center", x, y, flush=True)
            cts = [(s["t"], (s.get("v") or {}).get("ct"))
                   for s in samples
                   if (s.get("v") or {}).get("ct") is not None]
            # قياسان متباعدان كلاهما فوق الصفر: الأول
            # عند ct>=2 (لقطة) والثاني بعده >=5 ثوانٍ
            # بزيادة >=2.5 ثانية فيديو.
            pos = [(t, c) for t, c in cts if c >= 2.0]
            if pos and not shot_done:
                shot_done = True
                shot(display, os.path.join(SHOTS, tag + ".png"))
                print("YT playing ct>=2; screenshot taken",
                      flush=True)
            if len(pos) >= 2 and pos[-1][0] - pos[0][0] >= 5.0 \
                    and pos[-1][1] - pos[0][1] >= 2.5:
                print("YT two separated advancing samples:",
                      pos[0], pos[-1], flush=True)
                break
            if st["t"] > 60 and not shot_done:
                shot_done = True
                shot(display, os.path.join(SHOTS, tag + ".png"))
        if not shot_done:
            shot(display, os.path.join(SHOTS, tag + ".png"))
        codec = evaluate(ws, CODEC_JS)
        print("YT-page codec matrix:", json.dumps(codec), flush=True)
        samples.append({"codecMatrix": codec})
        # أحداث الشبكة ذات الصلة فقط.
        reqs = {}
        for ev in ws.events:
            m, p = ev.get("method", ""), ev.get("params", {})
            if m == "Network.requestWillBeSent":
                reqs[p.get("requestId")] = p.get("request", {}).get(
                    "url", "")
            elif m in ("Network.responseReceived",
                       "Network.loadingFailed",
                       "Network.loadingFinished"):
                url = reqs.get(p.get("requestId"), "")
                if any(k in url for k in (
                        "googlevideo", "videoplayback", "doubleclick",
                        "pagead", "api/stats", "get_midroll",
                        "youtubei/v1/player")):
                    entry = {"ev": m.split(".")[1], "url": url[:180]}
                    if m == "Network.responseReceived":
                        entry["status"] = p.get("response", {}).get(
                            "status")
                        entry["mime"] = p.get("response", {}).get(
                            "mimeType")
                    if m == "Network.loadingFailed":
                        entry["error"] = p.get("errorText")
                        entry["canceled"] = p.get("canceled")
                    if m == "Network.loadingFinished":
                        entry["bytes"] = p.get("encodedDataLength")
                    net.append(entry)
        for e in net:
            print("NET", json.dumps(e)[:320], flush=True)
        try:
            ws.call("Browser.close", timeout=5)
        except Exception:
            pass
    finally:
        rc, out = finish(proc, 30)
    with open(os.path.join(SHOTS, tag + ".log"), "w") as f:
        f.write(out)
    with open(os.path.join(SHOTS, tag + "-samples.json"), "w") as f:
        json.dump({"samples": samples, "network": net}, f,
                  ensure_ascii=False, indent=1)
    blocked = [ln for ln in out.splitlines() if "BLOCKED" in ln]
    print(tag, "host BLOCKED lines:", len(blocked), flush=True)
    for ln in blocked[:25]:
        print("  " + ln[:220], flush=True)
    check(tag + " exit 0", rc == 0, rc)
    cts = [(s.get("t"), (s.get("v") or {}).get("ct"))
           for s in samples if (s.get("v") or {}).get("ct") is not None]
    print(tag, "currentTime samples:", cts, flush=True)
    pos = [(t, c) for t, c in cts
           if t is not None and c is not None and c >= 2.0]
    advanced = len(pos) >= 2 and pos[-1][0] - pos[0][0] >= 5.0 \
        and pos[-1][1] - pos[0][1] >= 2.5
    check(tag + " video currentTime advances (2 samples)",
          advanced, cts)
    check(tag + " screenshot", os.path.exists(
        os.path.join(SHOTS, tag + ".png")))
    if not control:
        check(tag + " ad requests blocked in host log",
              len(blocked) >= 1, blocked[:3])
        ad = [s for s in samples if s.get("adShowing")]
        check(tag + " no .ad-showing in samples", not ad,
              len(ad))
    return samples


def main():
    args = sys.argv[1:]
    do_local = "--local" in args or not args
    do_yt = "--youtube" in args or not args
    do_ctl = "--youtube-control" in args
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    print("BIN", BIN, os.path.getsize(BIN), flush=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(SHOTS, exist_ok=True)
    # حذف قديم المراحل المشغّلة فقط فلا تُحسب لقطة
    # قديمة نجاحًا ولا تمحو مرحلة سابقة منفصلة.
    names = (["local.png", "local.log", "local-beacons.json"]
             if do_local else []) + \
        (["youtube.png", "youtube.log", "youtube-samples.json"]
         if do_yt else []) + \
        (["youtube-control.png", "youtube-control.log",
          "youtube-control-samples.json"] if do_ctl else [])
    for stale in names:
        if True:
            try:
                os.remove(os.path.join(SHOTS, stale))
            except OSError:
                pass
    display, xvfb = start_xvfb()
    try:
        if do_local:
            phase_local(display)
        if do_yt:
            phase_youtube(display, control=False,
                          intervene="--no-intervene" not in args)
        if do_ctl:
            phase_youtube(display, control=True)
    finally:
        xvfb.terminate()
        shutil.rmtree(BASE, ignore_errors=True)
    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    sys.exit(main())
