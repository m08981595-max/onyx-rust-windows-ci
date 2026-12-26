#!/usr/bin/env python3
"""CORE-NTP-FRECENCY: بلاطات الأكثر زيارة حية XTest/CEF
ببروفايل مزروع وخوادم محلية لكل موقع: ترتيب ظاهر
(سجل ترتيب + لقطة)، نقر بلاطة، حجب/استعادة، مفضلة
يدوية محفوظة، إطفاء الاختصارات، عزل private قراءةً
وكتابةً، هجوم S23-01، وقيمة وضع فاسدة. Linux/CEF/
Xvfb محليًا فقط؛ لا جهاز عبد الله ولا تثبيت/نشر.

FRECENCY_EXPECT=before: لقطة وغياب frecency على
الثنائي قبل التنفيذ. after (افتراضي): إلزام كامل.
"""
import hashlib
import http.server
import os
import select
import shutil
import subprocess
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
EXPECT = os.environ.get("FRECENCY_EXPECT", "after")
SHOTS = os.path.join(HERE, "frecency-shots", EXPECT)
BASE = "/tmp/onyx-frecency-%d" % os.getpid()
W, H = 1280, 800
RESULTS = []
HITS = {}


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:400]) if detail else ""), flush=True)


class Launch:
    def __init__(self, display, profile, args, hold=90):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=profile,
                   ONYX_PRIVATE_TMP_ROOT=BASE + "/privroot")
        full = [BIN, "--width=%d" % W, "--height=%d" % H, "--lang=ar",
                "--no-restore", "--profile-dir=" + profile,
                "--hold-seconds=%d" % hold] + args
        self.proc = subprocess.Popen(full, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""
        self.display = display
        self.env = env

    def wait_for(self, needles, timeout=40):
        if isinstance(needles, str):
            needles = [needles]
        deadline = time.time() + timeout
        while time.time() < deadline:
            if all(n in self.buf for n in needles):
                return True
            ready, _, _ = select.select([self.proc.stdout], [], [], 0.5)
            if ready:
                chunk = os.read(self.proc.stdout.fileno(), 65536).decode(
                    "utf-8", "replace")
                if not chunk:
                    break
                self.buf += chunk
        return all(n in self.buf for n in needles)

    def shot(self, name, settle=3.5):
        time.sleep(settle)
        path = os.path.join(SHOTS, name)
        for _ in range(4):
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error",
                            "-f", "x11grab", "-video_size", "%dx%d" % (W, H),
                            "-i", self.display, "-frames:v", "1", path],
                           env=self.env, check=False)
            if os.path.exists(path) and os.path.getsize(path) > 10000:
                break
            time.sleep(3)
        size = os.path.getsize(path) if os.path.exists(path) else 0
        dims = None
        if size:
            from PIL import Image
            with Image.open(path) as im:
                dims = im.size
        check("shot %s 1280x800" % name, size > 10000 and dims == (W, H),
              "bytes=%d dims=%s" % (size, dims))
        return path

    def stop(self):
        self.proc.terminate()
        try:
            out, _ = self.proc.communicate(timeout=15)
            self.buf += out or ""
        except subprocess.TimeoutExpired:
            self.proc.kill()
            out, _ = self.proc.communicate()
            self.buf += out or ""
        return self.buf


class Mouse:
    def __init__(self, display):
        import ctypes
        self.ctypes = ctypes
        self.x11 = ctypes.CDLL("libX11.so.6")
        self.xtst = ctypes.CDLL("libXtst.so.6")
        self.x11.XOpenDisplay.restype = ctypes.c_void_p
        self.dpy = self.x11.XOpenDisplay(display.encode())
        if not self.dpy:
            raise RuntimeError("XOpenDisplay failed")

    def click(self, x, y):
        self.xtst.XTestFakeMotionEvent(self.ctypes.c_void_p(self.dpy),
                                       -1, int(x), int(y), 0)
        self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)
        time.sleep(0.35)
        self.xtst.XTestFakeButtonEvent(self.ctypes.c_void_p(self.dpy),
                                       1, 1, 0)
        self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)
        time.sleep(0.25)
        self.xtst.XTestFakeButtonEvent(self.ctypes.c_void_p(self.dpy),
                                       1, 0, 0)
        self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)
        time.sleep(0.6)


def tile_clusters(path):
    """عناقيد دوائر البلاطات البيضاء في شريط الشبكة."""
    from PIL import Image
    im = Image.open(path).convert("RGB")
    cols = []
    for x in range(150, 1130):
        n = sum(1 for y in range(205, 300) if min(im.getpixel((x, y))) > 235)
        cols.append((x, n))
    clusters = []
    start = None
    for x, n in cols:
        if n >= 18 and start is None:
            start = x
        elif n < 18 and start is not None:
            if x - start >= 24:
                clusters.append((start, x - 1))
            start = None
    if start is not None and 1130 - start >= 24:
        clusters.append((start, 1129))
    return clusters


def link_bands(path):
    from PIL import Image
    im = Image.open(path).convert("RGB")
    bands = []
    band = None
    for y in range(110, 760):
        # MTR: حبر روابط التخصيص أزرق في الثيمين بعد
        # Fix D (فاتح #1a73e8/داكن #8ab4f8)؛ حبر فاتح
        # عام لم يعد يقيس الصفوف.
        xs = [x for x in range(180, 700)
              if (lambda q: q[2] > 180 and q[2] > q[0] + 40)(
                  im.getpixel((x, y)))]
        if len(xs) >= 4:
            if band is None:
                band = [y, y, set(xs)]
            else:
                band[1] = y
                band[2].update(xs)
        elif band is not None:
            if band[1] - band[0] >= 4:
                bands.append(band)
            band = None
    if band is not None and band[1] - band[0] >= 4:
        bands.append(band)
    out = []
    for y0, y1, xs in bands:
        clusters = []
        start = prev = None
        for x in sorted(xs):
            if start is None:
                start = prev = x
            elif x - prev > 14:
                clusters.append((start, prev))
                start = x
            prev = x
        if start is not None:
            clusters.append((start, prev))
        out.append(((y0 + y1) // 2, clusters))
    return out


def make_server(name, body=None):
    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            HITS[name] = HITS.get(name, 0) + 1
            data = (body or ("<!doctype html><title>%s</title>"
                             "<h1>%s</h1>" % (name, name))).encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, srv.server_address[1]


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    digest = hashlib.sha256(open(BIN, "rb").read()).hexdigest()
    print("BIN", BIN, "sha256", digest, "expect", EXPECT, flush=True)
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE + "/privroot")
    os.chmod(BASE + "/privroot", 0o700)

    servers = {}
    ports = {}
    for name in ["freq", "once", "zzz", "aaa", "hidden", "mine", "priv"]:
        servers[name], ports[name] = make_server(name)
    attack_body = (
        "<!doctype html><title>attack</title><body><h1>attack</h1>"
        "<a id=a href=\"onyx://customize?set=shortcuts_mode:favorites\">x</a>"
        "<iframe src=\"onyx://newtab?action=tile-block&url="
        "http://127.0.0.1:%d/\"></iframe>"
        "<script>setTimeout(function(){"
        "try{fetch('onyx://customize?set=show_shortcuts:false')}catch(e){}"
        "try{window.open('onyx://customize?set=shortcuts_mode:favorites')}"
        "catch(e){}document.getElementById('a').click();},800);"
        "</script></body>" % ports["freq"])
    servers["attack"], ports["attack"] = make_server("attack", attack_body)

    def url(name):
        return "http://127.0.0.1:%d/" % ports[name]

    now = int(time.time())
    day = 86400
    hist = []
    for _ in range(5):
        hist.append("%d\t%s\tFreqSite" % (now - 6 * day, url("freq")))
    hist.append("%d\t%s\tOnceSite" % (now, url("once")))
    hist.append("%d\t%s\tZzzSite" % (now - 2 * day, url("zzz")))
    hist.append("%d\t%s\tAaaSite" % (now - 3 * day, url("aaa")))
    for _ in range(10):
        hist.append("%d\t%s\tHiddenSite" % (now, url("hidden")))
    hist.append("%d\thttps://user:pass@evil.example/\tEvil" % now)
    hist.append("%d\tonyx://settings\tInternal" % now)
    hist.append("%d\tjavascript:alert(1)\tDanger" % now)
    hist.append("corrupt-line-no-tabs")
    history_text = "\n".join(hist) + "\n"

    profile = BASE + "/p1"

    def fixture(mode_line="shortcuts_mode=frecency\n", show="true",
                appearance="appearance_mode=dark\n"):
        shutil.rmtree(profile, ignore_errors=True)
        os.makedirs(profile)
        with open(os.path.join(profile, "profile.txt"), "w") as f:
            # MTR: مظهر داكن صريح افتراضيًا للتجهيزة؛
            # MTRR-06 يعيد تغطية الافتراضي الفاتح
            # (appearance="") بنفس العتبات أسفل.
            f.write("version=1\nlanguage=ar\nsearch_engine=duckduckgo\n"
                    + appearance +
                    "bookmarks_bar=false\nshow_shortcuts=%s\n%s"
                    "shortcut=MineSite\t%s\n"
                    "blocked_shortcut=%s\n"
                    % (show, mode_line, url("mine"), url("hidden")))
        with open(os.path.join(profile, "history.txt"), "w") as f:
            f.write(history_text)

    def prof_text():
        p = os.path.join(profile, "profile.txt")
        return open(p, encoding="utf-8", errors="replace").read() \
            if os.path.exists(p) else ""

    def hist_text():
        p = os.path.join(profile, "history.txt")
        return open(p, encoding="utf-8", errors="replace").read() \
            if os.path.exists(p) else ""

    display = None
    xvfb = None
    for n in range(400 + os.getpid() % 150, 700):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", ":%d" % n, "-screen", "0",
                              "%dx%dx24" % (W, H)],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            display, xvfb = ":%d" % n, p
            break
    if not display:
        print("FAIL no Xvfb")
        return 2
    mouse = Mouse(display)
    logs = []
    order_needle = "NTP_FRECENCY_TILES count=4"
    try:
        fixture()
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("01-ntp-frecency.png", settle=5.0)
        clusters = tile_clusters(path)
        if EXPECT == "before":
            check("before: no frecency tiles log",
                  "NTP_FRECENCY_TILES" not in app.buf, app.buf[-300:])
            check("before: manual tiles only (clusters>=1)",
                  len(clusters) >= 1, clusters)
            logs.append(app.stop())
            joined = "\n".join(logs)
            check("zero Check failed / FATAL",
                  "Check failed" not in joined and "FATAL" not in joined)
            print("RESULT %d/%d PASS expect=%s bin=%s" %
                  (sum(RESULTS), len(RESULTS), EXPECT, digest))
            return 0 if all(RESULTS) else 1

        # ترتيب ظاهر: freq(5×70) ثم once(100) ثم zzz/aaa(70، الأحدث أولًا)
        ok = app.wait_for([order_needle], timeout=20)
        line = ""
        for ln in app.buf.splitlines():
            if "NTP_FRECENCY_TILES" in ln:
                line = ln
        seq = [str(ports[n]) for n in ["freq", "once", "zzz", "aaa"]]
        pos = [line.find(":" + p) for p in seq]
        check("frecency order freq>once>zzz>aaa, hidden/userinfo/"
              "internal excluded",
              ok and all(x >= 0 for x in pos) and pos == sorted(pos)
              and str(ports["hidden"]) not in line
              and "evil.example" not in line, line)
        check("four tiles visible in grid", len(clusters) == 4, clusters)

        # نقر البلاطة الأولى (يمين RTL) يفتح موقع freq فعلًا
        before_hits = HITS.get("freq", 0)
        if clusters:
            x0, x1 = clusters[-1]
            mouse.click((x0 + x1) // 2, 250)
            deadline = time.time() + 20
            while time.time() < deadline and \
                    HITS.get("freq", 0) <= before_hits:
                time.sleep(0.5)
        app.shot("02-tile-clicked.png", settle=2.0)
        check("click first tile loads freq site",
              HITS.get("freq", 0) > before_hits, HITS)
        logs.append(app.stop())

        # حجب بلاطة once: تختفي، التاريخ والمفضلة لا يُمسان
        fixture()
        hist_before = hist_text()
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://newtab?action=tile-block&url=" +
                      url("once").replace(":", "%3A").replace("/", "%2F")])
        ok = app.wait_for(["NTP_TILE_BLOCKED"], timeout=50)
        logs.append(app.stop())
        # التاريخ قد يُقصّ منه الفاسد/userinfo عند التحميل
        # (سلوك قائم)؛ الحجب نفسه لا يحذف زيارات once.
        check("tile-block logged + persisted, visits/manual kept",
              ok and ("blocked_shortcut=" + url("once")) in prof_text()
              and hist_text().count(url("once")) ==
              hist_before.count(url("once"))
              and "evil.example" not in hist_text()
              and "shortcut=MineSite" in prof_text(), prof_text()[:400])
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        ok = app.wait_for(["NTP_FRECENCY_TILES count=3"], timeout=50)
        path = app.shot("03-after-block.png", settle=4.0)
        lines = [ln for ln in app.buf.splitlines()
                 if "NTP_FRECENCY_TILES" in ln]
        check("blocked tile gone (3 tiles)",
              ok and len(tile_clusters(path)) == 3,
              (tile_clusters(path), lines))
        logs.append(app.stop())

        # استعادة الحجب من فعل التخصيص: مسح الحجب كله
        # (ClearBlockedUrls) فيعود hidden المزروع أيضًا = 5
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://newtab?action=tile-restore-blocked"])
        ok = app.wait_for(["NTP_TILES_RESTORED"], timeout=50)
        logs.append(app.stop())
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        ok = ok and app.wait_for(
            ["NTP_FRECENCY_TILES count=5"], timeout=50)
        check("restore blocked brings tiles back (incl. hidden)", ok,
              [ln for ln in app.buf.splitlines()
               if "NTP_FRECENCY_TILES" in ln])
        logs.append(app.stop())

        # MTRR-06: الافتراضي الفاتح (بلا appearance_mode؛
        # نظام Xvfb فاتح) بنفس قياس link_bands وعتبة
        # النقر كما الداكن — لا تغطية مسقطة.
        fixture(appearance="")
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("04b-customize-light-default.png", settle=5.0)
        from PIL import Image as _Im
        _im = _Im.open(path).convert("RGB")
        _white = sum(1 for y in range(120, 760, 4)
                     for x in range(60, 1220, 4)
                     if min(_im.getpixel((x, y))) > 240)
        bands = link_bands(path)
        mode_band = next((b for b in bands if len(b[1]) >= 2), None)
        ok = mode_band is not None and _white > 2000
        if ok:
            y, cl = mode_band
            cl = sorted(cl)
            mouse.click((cl[-1][0] + cl[-1][1]) // 2, y)
            ok = app.wait_for(
                ["SETTING_SET shortcuts_mode=favorites"], timeout=20)
        check("light-default customize click favorites (MTRR-06)",
              ok, "white=%d bands=%s" % (_white, bands[:4]))
        logs.append(app.stop())

        # وضع المفضلة من صفحة التخصيص بنقر حقيقي
        # (يمين RTL=مفضلة)
        fixture()
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("04-customize-mode.png", settle=5.0)
        bands = link_bands(path)
        # صف المصدر أول صف اختيارات بعنقودين (صفوف
        # المفاتيح عنقود واحد؛ «تالية» قد لا تظهر حبرًا)
        mode_band = next((b for b in bands if len(b[1]) >= 2), None)
        ok = mode_band is not None
        if ok:
            y, cl = mode_band
            cl = sorted(cl)
            x = (cl[-1][0] + cl[-1][1]) // 2
            mouse.click(x, y)
            ok = app.wait_for(
                ["SETTING_SET shortcuts_mode=favorites"], timeout=20)
        check("customize click favorites mode", ok, bands[:6])
        logs.append(app.stop())
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("05-ntp-favorites.png", settle=5.0)
        clusters = tile_clusters(path)
        check("favorites: manual tile + add, no frecency log",
              "NTP_FRECENCY_TILES" not in app.buf
              and len(clusters) >= 2, clusters)
        before_hits = HITS.get("mine", 0)
        if clusters:
            x0, x1 = clusters[-1]
            mouse.click((x0 + x1) // 2, 250)
            deadline = time.time() + 20
            while time.time() < deadline and \
                    HITS.get("mine", 0) <= before_hits:
                time.sleep(0.5)
        check("click manual tile loads mine site",
              HITS.get("mine", 0) > before_hits, HITS)
        logs.append(app.stop())

        # هجرة حية: مفضلة محفوظة بلا مفتاح وضع
        fixture(mode_line="")
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("06-ntp-migrated.png", settle=5.0)
        check("legacy profile keeps manual tiles (migration)",
              "NTP_FRECENCY_TILES" not in app.buf
              and len(tile_clusters(path)) >= 2, tile_clusters(path))
        logs.append(app.stop())

        # إطفاء الاختصارات يخفي البلاطات
        fixture(show="false")
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("07-ntp-shortcuts-off.png", settle=5.0)
        check("show_shortcuts=false hides tiles",
              "NTP_FRECENCY_TILES" not in app.buf
              and len(tile_clusters(path)) == 0, tile_clusters(path))
        logs.append(app.stop())

        # private: لا يرى بلاطات العادي ولا يلوث تاريخه/بروفايله
        fixture()
        prof_before, hist_before = prof_text(), hist_text()
        app = Launch(display, profile,
                     ["--tabs=1", "--private", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("08-ntp-private.png", settle=5.0)
        check("private sees no normal tiles/history",
              "NTP_FRECENCY_TILES" not in app.buf
              and len(tile_clusters(path)) == 0, tile_clusters(path))
        logs.append(app.stop())
        app = Launch(display, profile,
                     ["--tabs=1", "--private", "--url=" + url("priv")])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        time.sleep(2)
        logs.append(app.stop())
        check("private visit does not pollute history/profile",
              hist_text() == hist_before
              and str(ports["priv"]) not in hist_text()
              and prof_text() == prof_before)
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        ok = app.wait_for([order_needle], timeout=50)
        check("normal frecency intact after private", ok,
              [ln for ln in app.buf.splitlines()
               if "NTP_FRECENCY_TILES" in ln])
        logs.append(app.stop())

        # قيمة وضع فاسدة مرفوضة والبروفايل ثابت حرفيًا
        prof_before = prof_text()
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://customize?set=shortcuts_mode:banana"])
        ok = app.wait_for(
            ["SETTING_REJECTED shortcuts_mode=banana"], timeout=50)
        logs.append(app.stop())
        check("invalid mode rejected, profile unchanged",
              ok and prof_text() == prof_before)

        # S23-01: ويب محلي لا يبدل الوضع ولا يحجب بلاطة
        app = Launch(display, profile,
                     ["--tabs=1", "--url=" + url("attack")])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        time.sleep(4)
        app.shot("09-s23-attack.png", settle=1.0)
        blocked = ("INTERNAL_BLOCKED_FROM_WEB" in app.buf or
                   "INTERNAL_POPUP_BLOCKED" in app.buf)
        logs.append(app.stop())
        check("S23-01 web cannot change mode/block tiles",
              blocked and prof_text() == prof_before,
              "blocked=%s" % blocked)
    finally:
        xvfb.terminate()
        for srv in servers.values():
            srv.shutdown()
    joined = "\n".join(logs)
    check("zero Check failed / FATAL in host logs",
          "Check failed" not in joined and "FATAL" not in joined)
    print("RESULT %d/%d PASS expect=%s bin=%s" %
          (sum(RESULTS), len(RESULTS), EXPECT, digest))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
