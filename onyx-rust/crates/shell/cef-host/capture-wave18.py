#!/usr/bin/env python3
"""إثبات موجة 18أ (Xvfb/CEF محلي 1920x1080) — يُشغَّل على
بناء ثقيل خارج الحمل المحلي (GitHub Windows/نافذة هادئة):
1) maximum: لوحة Shields -> نقر صف البصمة -> Strict ->
   إعادة تحميل بـfarbling Maximum -> أسطح
   canvas-data-url وwebgl-debug-extension في العدّاد.
2) permissionpopup: نقر «رفض هذه المرة» -> قرار مؤجل.
3) downloadspopup: لوحة التنزيلات الحقيقية -> إغلاق ×.
الاستعمال: ONYX_BIN=<binary> capture-wave18.py <مجلد-الإخراج>
لا جهاز ولا نشر ولا ادعاء توأم.
"""
import http.server, os, re, select, shutil, subprocess, sys, threading, time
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
BASE = os.path.expanduser("~/.cache/onyx-wave18-%d" % os.getpid())
W, H = 1920, 1080
CHECKS = []
def check(name, ok, detail=""):
    CHECKS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:500]) if detail and not ok else ""), flush=True)
PAGE = b"""<!doctype html><html><head><meta charset=utf-8>
<title>wave18 maximum</title></head><body>
<h1 style="font-size:48px">wave18 fingerprint maximum</h1>
<script>
window.addEventListener('load', function(){ setTimeout(function(){
  try{ var c=document.createElement('canvas'); c.width=200; c.height=60;
    var x=c.getContext('2d'); x.fillStyle='#336699'; x.fillRect(0,0,200,60);
    x.getImageData(0,0,200,60); c.toDataURL(); }catch(e){}
  try{ var gl=document.createElement('canvas').getContext('webgl');
    if(gl){ gl.getExtension('WEBGL_debug_renderer_info');
            gl.getParameter(37445); }
    else { try{ WebGLRenderingContext.prototype.getExtension.call(
             {}, 'WEBGL_debug_renderer_info'); }catch(e2){} }
  }catch(e){}
  try{ var ac=new (window.AudioContext||window.webkitAudioContext)();
    var an=ac.createAnalyser();
    an.getFloatFrequencyData(new Float32Array(an.frequencyBinCount));
  }catch(e){}
}, 400); });
</script></body></html>"""
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        body = PAGE if self.path == "/" else b"ok"
        self.send_response(200)
        self.send_header("Content-Type", "text/html" if body is PAGE else "text/plain")
        self.send_header("Content-Length", str(len(body))); self.end_headers()
        self.wfile.write(body)
def start_xvfb():
    for n in range(300 + os.getpid() % 200, 560):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n): continue
        p = subprocess.Popen(["Xvfb", disp, "-nolock", "-screen", "0",
                              "%dx%dx24" % (W, H)],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None: return disp, p
    raise RuntimeError("no Xvfb")
def shot(display, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    for _ in range(3):
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                        "-video_size", "%dx%d" % (W, H), "-i", display,
                        "-frames:v", "1", path],
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=30)
        if os.path.exists(path) and os.path.getsize(path) > 20000: break
        time.sleep(2)
    size = os.path.getsize(path) if os.path.exists(path) else 0
    print("shot", os.path.basename(path), size, flush=True)
    return size > 20000
class Host:
    def __init__(self, display, name, url, state=None, hold=90):
        self.profile = os.path.join(BASE, name); os.makedirs(self.profile, exist_ok=True)
        with open(os.path.join(self.profile, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=en\nsearch_engine=google\n"
                    "bookmarks_bar=true\ngpc_enabled=false\n")
        tmpdir = os.path.join(BASE, "tmp"); os.makedirs(tmpdir, exist_ok=True)
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=self.profile, TMPDIR=tmpdir)
        args = [BIN, "--width=%d" % W, "--height=%d" % H, "--lang=en",
                "--no-restore", "--tabs=1", "--profile-dir=" + self.profile,
                "--hold-seconds=%d" % hold, "--url=" + url]
        if state: args.append("--state=" + state)
        self.proc = subprocess.Popen(args, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""
    def wait(self, needle, timeout=70):
        deadline = time.time() + timeout
        while time.time() < deadline and needle not in self.buf:
            if self.proc.poll() is not None: break
            ready, _, _ = select.select([self.proc.stdout], [], [], 0.5)
            if ready:
                chunk = os.read(self.proc.stdout.fileno(), 65536)
                if not chunk: break
                self.buf += chunk.decode("utf-8", "replace")
        return needle in self.buf
    def finish(self):
        self.proc.terminate()
        try: rc = self.proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            self.proc.kill(); rc = self.proc.wait()
        try: self.buf += self.proc.stdout.read() or ""
        except Exception: pass
        return rc
    def lines(self, needle):
        return [ln for ln in self.buf.splitlines() if needle in ln]
def main():
    out_dir = os.path.abspath(sys.argv[1]); os.makedirs(out_dir, exist_ok=True)
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN); return 2
    shutil.rmtree(BASE, ignore_errors=True); os.makedirs(BASE, exist_ok=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb(); sys.path.insert(0, HERE)
    from xtest_shim import make_xtest
    url = "http://127.0.0.1:%d/" % port
    try:
        # 1) Maximum من الواجهة نفسها بالنقر.
        h = Host(display, "maximum", url, state="shields")
        h.wait("SHIELDS_PANEL_DATA", 80); time.sleep(4)
        ok1 = shot(display, os.path.join(out_dir, "shields-panel.png"))
        make_xtest(display).click(1718, 520)  # صف البصمة
        time.sleep(2)
        ok2 = shot(display, os.path.join(out_dir, "shields-fingerprint-expanded.png"))
        make_xtest(display).click(1718, 587)  # Strict
        set_ok = h.wait("fingerprint=1", 30)
        surf1 = h.wait("surface=canvas-data-url", 40)
        surf2 = h.wait("surface=webgl-debug-extension", 20)
        time.sleep(3)
        ok3 = shot(display, os.path.join(out_dir, "shields-maximum.png"))
        make_xtest(display).click(1718, 632)  # التفاصيل
        details = h.wait("details=1", 25); time.sleep(3)
        ok4 = shot(display, os.path.join(out_dir, "shields-maximum-details.png"))
        rc = h.finish()
        open(os.path.join(out_dir, "maximum.log"), "w").write(h.buf)
        print("fp lines:", h.lines("FINGERPRINT"), flush=True)
        print("site set:", h.lines("SHIELDS_SITE_SET"), flush=True)
        check("maximum shots", ok1 and ok2 and ok3 and ok4)
        check("strict chosen from panel (fingerprint=1)", set_ok,
              h.lines("SHIELDS_SITE_SET"))
        check("maximum reporter level", "level=maximum" in h.buf)
        check("canvas-data-url surface counted", surf1)
        check("webgl-debug-extension surface counted", surf2)
        check("details opened", details)
        check("maximum session no crash", rc in (0, -15), rc)
        # 2) PermissionPopup: رفض هذه المرة.
        h = Host(display, "permission", "onyx://newtab", state="permissionpopup")
        seen = h.wait("PERMISSION_PROMPT_SHOWN", 80); time.sleep(3)
        ok1 = shot(display, os.path.join(out_dir, "permission.png"))
        make_xtest(display).click(960, 370)  # Deny once
        answered = h.wait("POPUP_ACTION_DEFERRED", 25); time.sleep(3)
        ok2 = shot(display, os.path.join(out_dir, "permission-after-click.png"))
        rc = h.finish()
        open(os.path.join(out_dir, "permission.log"), "w").write(h.buf)
        print("permission deferred:", h.lines("POPUP_ACTION_DEFERRED"), flush=True)
        check("permission shown+shots", seen and ok1 and ok2)
        check("permission deny deferred", answered and
              "permission id=3" in h.buf, h.lines("POPUP_ACTION_DEFERRED"))
        check("permission session no crash", rc in (0, -15), rc)
        # 3) DownloadsPopup: إغلاق × قبل الإغلاق التلقائي (6ث).
        h = Host(display, "downloads", "onyx://newtab", state="downloadspopup")
        seen = h.wait("DOWNLOAD_PANEL", 80)
        ok1 = shot(display, os.path.join(out_dir, "downloads.png"))
        make_xtest(display).click(1435, 224)  # ×
        closed = h.wait("a=dl-close", 15); time.sleep(2)
        ok2 = shot(display, os.path.join(out_dir, "downloads-after-click.png"))
        rc = h.finish()
        open(os.path.join(out_dir, "downloads.log"), "w").write(h.buf)
        print("downloads actions:", h.lines("CHROME_UI_ACTION"), flush=True)
        check("downloads shown+shots", seen and ok1 and ok2)
        check("downloads closed by click", closed, h.lines("CHROME_UI_ACTION"))
        check("downloads session no crash", rc in (0, -15), rc)
    finally:
        xvfb.terminate(); server.shutdown(); shutil.rmtree(BASE, ignore_errors=True)
    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1
if __name__ == "__main__":
    sys.exit(main())
