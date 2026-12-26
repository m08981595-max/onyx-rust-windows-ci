#!/usr/bin/env python3
"""إثبات حي WAVE15B: ربط Shields الناقص في مضيف stage7.

1) صفحة محلية 127.0.0.1 + طرف ثالث localhost:
   - Set-Cookie طرف ثالث (tracker) تُسقَط بفلتر Rust
     على ترويسات ردّ CEF فلا تعود في طلب لاحق،
     وكوكي CHIPS ‏Partitioned+Secure تمرّ وتعود،
     وكوكي الطرف الأول تبقى.
   - سكربت إعلان محجوب بقاعدة مستخدم، وعدّادات
     لوحة Shields (إعلانات/سكربتات/كوكيز) في سجل
     SHIELDS_PANEL_DATA، ولقطة لوحة + نقر صف
     التفاصيل ولقطة عرض التفاصيل.
   - farbling: بصمة Canvas ثابتة داخل الجلسة
     (صفحتان) ومختلفة بين جلستي متصفح (token جلسة
     من المضيف لا صفري).
2) اختياري --youtube: YouTube حقيقي بلا فلاتر
   مخصصة، حجب نقاط إعلان في السجل + لقطة.
   لا ادعاء إلغاء كامل.

الاستعمال:
  ONYX_BIN=~/.cache/cef-spike-work/run/onyx-wave15b-stage7 \
      python3 test-wave15b-shields.py [--youtube]
مستوى الإثبات: محلي Linux CEF/Xvfb عند Muse فقط.
"""
import http.server
import os
import re
import shutil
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
BASE = os.path.expanduser("~/.cache/onyx-wave15b-%d" % os.getpid())
SHOTS = os.path.join(HERE, "wave15b-shots")
W, H = 1344, 756
HITS = []          # (path, cookie_header)
LOCK = threading.Lock()
CHECKS = []


def check(name, ok, detail=""):
    CHECKS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:600]) if detail and not ok else ""),
          flush=True)


GIF = bytes.fromhex(
    "47494638396101000100800000000000ffffff21f9040100000000"
    "2c00000000010001000002024401003b")


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype="text/html", cookies=()):
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        for c in cookies:
            self.send_header("Set-Cookie", c)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        port = self.server.server_address[1]
        with LOCK:
            HITS.append((self.path, self.headers.get("Cookie", "")))
        if self.path in ("/page", "/page2"):
            body = f"""<!doctype html><html><head><meta charset=utf-8>
<title>wave15b</title></head><body><h1>shields page</h1>
<img src="http://localhost:{port}/pixel.gif">
<img src="/own.gif">
<script src="http://localhost:{port}/ads.js"></script>
<script>
function beacon(p){{ fetch(p).catch(function(){{}}); }}
function canvasHash(){{
  var c=document.createElement('canvas'); c.width=200; c.height=60;
  var x=c.getContext('2d');
  x.fillStyle='#336699'; x.fillRect(0,0,200,60);
  x.fillStyle='#ffcc00'; x.font='20px sans-serif';
  x.fillText('onyx farbling',10,35);
  var d=x.getImageData(0,0,200,60).data, h=0;
  for(var i=0;i<d.length;i++) h=(Math.imul(h,31)+d[i])|0;
  return (h>>>0).toString(16);
}}
window.addEventListener('load', function(){{
  setTimeout(function(){{
    beacon('/beacon-farbling-' + (window.__onyx_farbling||'none') +
           '-' + canvasHash());
    var i=new Image(); i.src='http://localhost:{port}/check.gif';
    var j=new Image(); j.src='/own-check.gif';
    setTimeout(function(){{ beacon('/beacon-done'); }}, 700);
  }}, 500);
}});
</script></body></html>""".encode()
            self._send(body)
        elif self.path == "/pixel.gif":
            self._send(GIF, "image/gif", cookies=[
                "tracker=abc; Domain=localhost; Path=/",
                "chips=1; Secure; Partitioned; SameSite=None; Path=/",
            ])
        elif self.path == "/own.gif":
            self._send(GIF, "image/gif",
                       cookies=["own=1; Path=/"])
        elif self.path == "/ads.js":
            self._send(b"window.__ads_loaded=1;", "text/javascript")
        elif self.path.endswith(".gif"):
            self._send(GIF, "image/gif")
        else:
            self._send(b"ok", "text/plain")


def start_xvfb():
    for n in range(320 + os.getpid() % 180, 560):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            # موجة 16: -nolock لأن /tmp المشترك ممتلئ
            # ببناءات متوازية فلا يُكتب ملف قفل X.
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


def run_host(display, profile, args, hold, actions=()):
    """actions: [(delay_s, fn)] أثناء التشغيل (لقطات/نقر)."""
    # موجة 16: /tmp المشترك يمتلئ ببناءات متوازية
    # فيخنق CEF؛ TMPDIR داخل BASE على قرص المنزل.
    tmpdir = os.path.join(BASE, "tmp")
    os.makedirs(tmpdir, exist_ok=True)
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
               ONYX_PROFILE_DIR=profile, TMPDIR=tmpdir,
               ONYX_COOKIE_DEBUG="1")
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    start = time.time()
    pending = sorted(actions)
    while proc.poll() is None:
        elapsed = time.time() - start
        while pending and elapsed >= pending[0][0]:
            pending.pop(0)[1]()
        if elapsed > hold + 60:
            proc.kill()
            break
        time.sleep(0.2)
    out = proc.stdout.read() or ""
    return proc.returncode, out


def make_profile(name, filters=None):
    profile = os.path.join(BASE, name)
    os.makedirs(profile, exist_ok=True)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("gpc_enabled=false\n")
    if filters is not None:
        with open(os.path.join(profile, "filters.txt"), "w") as f:
            f.write(filters)
    return profile


def farbling_hashes():
    with LOCK:
        hits = [p for p, _ in HITS]
    return [p.rsplit("-", 1)[-1] for p in hits
            if p.startswith("/beacon-farbling-balanced-")]


def main():
    youtube = "--youtube" in sys.argv
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(SHOTS, exist_ok=True)
    # موجة 16: لقطة قديمة لا تُحسب نجاحًا.
    for stale in ("panel.png", "panel-details.png", "youtube.png"):
        try:
            os.remove(os.path.join(SHOTS, stale))
        except OSError:
            pass
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    try:
        sys.path.insert(0, HERE)
        from xtest_shim import make_xtest
        profile = make_profile("profile", "||localhost/ads.js^\n")
        # جلسة 1: صفحة + لوحة + تفاصيل بالنقر.
        rc, out = run_host(
            display, profile,
            ["--profile-dir=" + profile,
             "--url=http://127.0.0.1:%d/page" % port,
             "--state=shields", "--no-restore",
             "--width=%d" % W, "--height=%d" % H,
             "--hold-seconds=52"],
            hold=52,
            actions=[
                (30, lambda: shot(display,
                                  os.path.join(SHOTS, "panel.png"))),
                # صف التفاصيل: ذيل اللوحة (x=12 RTL،
                # y=86 ارتفاع 569، الصف الأخير 46).
                (36, lambda: make_xtest(display).click(202, 632)),
                (44, lambda: shot(display,
                                  os.path.join(SHOTS, "panel-details.png"))),
            ])
        with open(os.path.join(SHOTS, "session1.log"), "w") as f:
            f.write(out)
        check("session1 exit 0", rc == 0, rc)
        with LOCK:
            hits = list(HITS)
        paths = [p for p, _ in hits]
        print("HITS session1:", [(p, c) for p, c in hits], flush=True)
        check("page beacons done", "/beacon-done" in paths, paths)
        check("ads.js blocked in host log",
              any("BLOCKED" in ln and "ads.js" in ln
                  for ln in out.splitlines()),
              [ln for ln in out.splitlines() if "BLOCKED" in ln][-5:])
        check("tracker Set-Cookie dropped by filter",
              "COOKIE_BLOCKED_SAVE" in out and "name=tracker" in out,
              [ln for ln in out.splitlines() if "COOKIE" in ln][-6:])
        check("CHIPS partitioned cookie kept",
              "COOKIE_KEPT_PARTITIONED" in out and "name=chips" in out,
              [ln for ln in out.splitlines() if "COOKIE" in ln][-6:])
        check_cookie = next((c for p, c in hits if p == "/check.gif"), None)
        check("tracker cookie absent on later third-party request",
              check_cookie is not None and "tracker=" not in check_cookie,
              repr(check_cookie))
        check("CHIPS cookie sent back in same partition",
              check_cookie is not None and "chips=1" in check_cookie,
              repr(check_cookie))
        own_cookie = next((c for p, c in hits if p == "/own-check.gif"),
                          None)
        check("first-party cookie kept and sent",
              own_cookie is not None and "own=1" in own_cookie,
              repr(own_cookie))
        m = re.findall(
            r"SHIELDS_PANEL_DATA site=127\.0\.0\.1 ads=(\d+) scripts=(\d+) "
            r"fingerprinting=(\d+) cookies=(\d+) https=(\d+) entries=(\d+)",
            out)
        check("panel data logged with counters", bool(m),
              [ln for ln in out.splitlines()
               if "SHIELDS_PANEL" in ln][-4:])
        if m:
            ads, scripts, _fp, cookies, _https, entries = map(int, m[-1])
            check("panel counters: script+cookies counted",
                  scripts >= 1 and cookies >= 1 and entries >= 2,
                  m[-1])
        check("panel screenshot", os.path.exists(
            os.path.join(SHOTS, "panel.png")))
        check("panel details screenshot after click", os.path.exists(
            os.path.join(SHOTS, "panel-details.png")))
        check("details view logged after click",
              "details=1" in out,
              [ln for ln in out.splitlines()
               if "SHIELDS_PANEL_DATA" in ln][-3:])
        hashes1 = farbling_hashes()
        check("farbling balanced injected with canvas hash",
              len(hashes1) >= 1, hashes1)

        # جلسة 2 بنفس البروفايل: token جديد فبصمة مختلفة.
        with LOCK:
            HITS.clear()
        rc, out2 = run_host(
            display, profile,
            ["--profile-dir=" + profile,
             "--url=http://127.0.0.1:%d/page2" % port,
             "--no-restore", "--width=%d" % W, "--height=%d" % H,
             "--hold-seconds=20"],
            hold=20)
        check("session2 exit 0", rc == 0, rc)
        hashes2 = farbling_hashes()
        check("farbling hash differs across browser sessions",
              bool(hashes1 and hashes2 and hashes1[0] != hashes2[0]),
              (hashes1, hashes2))

        if youtube:
            yt_profile = make_profile("yt-profile")
            rc, out = run_host(
                display, yt_profile,
                ["--profile-dir=" + yt_profile,
                 "--url=https://www.youtube.com/watch?v=dQw4w9WgXcQ"
                 "&autoplay=1&mute=1",
                 "--no-restore", "--width=%d" % W, "--height=%d" % H,
                 "--hold-seconds=70",
                 "--ignore-certificate-errors",
                 "--autoplay-policy=no-user-gesture-required"],
                hold=70,
                actions=[(52, lambda: shot(
                    display, os.path.join(SHOTS, "youtube.png")))])
            with open(os.path.join(SHOTS, "youtube.log"), "w") as f:
                f.write(out)
            blocked = [ln for ln in out.splitlines() if "BLOCKED" in ln]
            print("YT blocked lines (%d):" % len(blocked))
            for ln in blocked[:20]:
                print("  " + ln[:200])
            check("youtube exit 0", rc == 0, rc)
            check("youtube screenshot captured", os.path.exists(
                os.path.join(SHOTS, "youtube.png")))
            # لا PASS/FAIL على عدد نقاط الإعلان: قد لا
            # يُقدَّم إعلان لهذه الجلسة؛ الحكم في الوثيقة.
    finally:
        xvfb.terminate()
        server.shutdown()
        shutil.rmtree(BASE, ignore_errors=True)
    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    sys.exit(main())
