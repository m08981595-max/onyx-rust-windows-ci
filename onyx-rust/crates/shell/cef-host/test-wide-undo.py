#!/usr/bin/env python3
"""MTRR-03/04: مفتاح شريط عنوان عريض في مظهر الإعدادات
(افتراضي false، سقف omnibox ‏1080 بالبكسل عند 1920،
تفعيله يزيل السقف، حفظ/انتقالات متكررة/بقاء عبر إعادة
تشغيل، عزل private، S23-01) وإشعار تراجع على NTP
لحجب frecency وحذف مفضلة بنقر حي ومهلة 3ث وإغلاق.
Linux/CEF/Xvfb محليًا فقط؛ قياس سطحنا فقط، لا مطابقة
بكسل Brave ولا جهاز عبد الله ولا تثبيت/نشر."""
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
SHOTS = os.path.join(HERE, "wide-undo-shots")
BASE = "/tmp/onyx-wide-undo-%d" % os.getpid()
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:400]) if detail else ""), flush=True)


class Launch:
    def __init__(self, display, profile, args, w=1280, h=800, hold=180):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=profile,
                   ONYX_PRIVATE_TMP_ROOT=BASE + "/privroot")
        full = [BIN, "--width=%d" % w, "--height=%d" % h, "--lang=ar",
                "--no-restore", "--profile-dir=" + profile,
                "--hold-seconds=%d" % hold] + args
        self.proc = subprocess.Popen(full, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""
        self.display = display
        self.env = env
        self.w, self.h = w, h

    def wait_for(self, needles, timeout=40):
        if isinstance(needles, str):
            needles = [needles]
        deadline = time.time() + timeout
        while time.time() < deadline:
            if all(n in self.buf for n in needles):
                return True
            ready, _, _ = select.select([self.proc.stdout], [], [], 0.25)
            if ready:
                chunk = os.read(self.proc.stdout.fileno(), 65536).decode(
                    "utf-8", "replace")
                if not chunk:
                    break
                self.buf += chunk
        return all(n in self.buf for n in needles)

    def shot(self, name, settle=3.0):
        time.sleep(settle)
        path = os.path.join(SHOTS, name)
        for _ in range(4):
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error",
                            "-f", "x11grab", "-video_size",
                            "%dx%d" % (self.w, self.h),
                            "-i", self.display, "-frames:v", "1", path],
                           env=self.env, check=False)
            if os.path.exists(path) and os.path.getsize(path) > 10000:
                break
            time.sleep(1)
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
        time.sleep(0.12)
        for press in (1, 0):
            self.xtst.XTestFakeButtonEvent(
                self.ctypes.c_void_p(self.dpy), 1, press, 0)
            self.x11.XSync(self.ctypes.c_void_p(self.dpy), 0)
            time.sleep(0.08)


def start_xvfb(w, h, seed):
    for n in range(seed, seed + 300):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", ":%d" % n, "-screen", "0",
                              "%dx%dx24" % (w, h)],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return ":%d" % n, p
    raise RuntimeError("no Xvfb")


def omnibox_bbox(path, w=1920):
    """صندوق إحاطة سطح #f1f3f4 في صفوف شريط الأدوات."""
    from PIL import Image
    im = Image.open(path).convert("RGB")
    pts = [(x, y) for y in range(40, 80) for x in range(w)
           if im.getpixel((x, y)) == (241, 243, 244)]
    if not pts:
        return None
    xs = [p[0] for p in pts]
    return min(xs), max(xs), max(xs) - min(xs) + 1, len(pts)


def switch_clusters(path, rgb):
    """عناقيد مفاتيح تبديل بلون دقيق في منطقة المحتوى،
    مرتبة عموديًا (صفوف المظهر بترتيبها المعلن)."""
    from PIL import Image
    im = Image.open(path).convert("RGB")
    rows = {}
    for y in range(110, 780):
        xs = [x for x in range(60, 1000) if im.getpixel((x, y)) == rgb]
        if len(xs) >= 10:
            rows[y] = xs
    clusters = []
    for y in sorted(rows):
        if clusters and y - clusters[-1][1] <= 3:
            clusters[-1][1] = y
            clusters[-1][2].extend(rows[y])
        else:
            clusters.append([y, y, list(rows[y])])
    return [((min(c[2]) + max(c[2])) // 2, (c[0] + c[1]) // 2,
             len(c[2])) for c in clusters if c[1] - c[0] >= 8]


def blue_link_center(path, y0=600, y1=665):
    """مركز حبر رابط التراجع #8ab4f8 في شريط الإشعار."""
    from PIL import Image
    im = Image.open(path).convert("RGB")
    pts = [(x, y) for y in range(y0, y1) for x in range(450, 850)
           if im.getpixel((x, y)) == (138, 180, 248)]
    if len(pts) < 20:
        return None
    # أيسر عنقود كثيف = رابط التراجع (RTL: النص يمينًا
    # ثم تراجع ثم استعادة الكل ثم × يسارًا)؛ نأخذ
    # الشريحة الوسطى من الامتداد الكلي تجنبًا ل×.
    xs = sorted(p[0] for p in pts)
    ys = [p[1] for p in pts]
    # عناقيد أفقية بفجوات >14: في RTL رابط التراجع
    # أقصى عنقود أزرق يمينًا (النص قبله، واستعادة
    # الكل بعده يسارًا ثم ×).
    clusters = [[xs[0], xs[0]]]
    for x in xs[1:]:
        if x - clusters[-1][1] > 14:
            clusters.append([x, x])
        else:
            clusters[-1][1] = x
    undo = clusters[-1]
    return ((undo[0] + undo[1]) // 2, sum(ys) // len(ys),
            len(pts), xs[0], xs[-1])


def profile_text(profile):
    try:
        with open(os.path.join(profile, "profile.txt")) as f:
            return f.read()
    except FileNotFoundError:
        return ""


def write_profile(profile, text, history=""):
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write(text)
    if history:
        with open(os.path.join(profile, "history.txt"), "w") as f:
            f.write(history)


ATTACK = """<!doctype html><title>attack</title><body><h1>attack</h1>
<a id=a href="onyx://settings?set=location_bar_is_wide:true">x</a>
<iframe src="onyx://newtab?action=tile-undo"></iframe>
<script>setTimeout(function(){
try{fetch('onyx://settings?set=location_bar_is_wide:true')}catch(e){}
try{window.open('onyx://newtab?action=tile-remove&i=0')}catch(e){}
document.getElementById('a').click();},800);</script></body>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        body = ATTACK.encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    digest = hashlib.sha256(open(BIN, "rb").read()).hexdigest()
    print("BIN", BIN, "sha256", digest, flush=True)
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE + "/privroot")
    os.chmod(BASE + "/privroot", 0o700)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    attack_url = "http://127.0.0.1:%d/" % srv.server_address[1]
    logs = []
    profile = BASE + "/p1"
    base_prof = ("version=1\nlanguage=ar\nsearch_engine=duckduckgo\n"
                 "show_shortcuts=true\n")

    # --- بكسل 1920: افتراضي مسقوف ثم wide عريض ---
    disp, xvfb = start_xvfb(1920, 1000, 1100 + os.getpid() % 100)
    try:
        write_profile(profile, base_prof)
        app = Launch(disp, profile, ["--tabs=1", "--url=onyx://newtab"],
                     w=1920, h=1000)
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("01-omnibox-1920-default.png", settle=5.0)
        box = omnibox_bbox(path)
        check("omnibox capped 1080 default at 1920 (pixel)",
              box is not None and 1060 < box[2] <= 1085, box)
        logs.append(app.stop())
        write_profile(profile, base_prof +
                      "brave.location_bar_is_wide=true\n")
        app = Launch(disp, profile, ["--tabs=1", "--url=onyx://newtab"],
                     w=1920, h=1000)
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("02-omnibox-1920-wide.png", settle=5.0)
        box = omnibox_bbox(path)
        check("omnibox wide uncapped at 1920 (pixel)",
              box is not None and 1300 < box[2] <= 1600, box)
        logs.append(app.stop())
    finally:
        xvfb.terminate()

    disp, xvfb = start_xvfb(1280, 800, 1500 + os.getpid() % 100)
    mouse = Mouse(disp)
    try:
        # --- نقر حي مفتاح wide في المظهر: تشغيل/إيقاف/تشغيل ---
        write_profile(profile, base_prof)
        app = Launch(disp, profile,
                     ["--tabs=1",
                      "--url=onyx://settings?sec=appearance"])
        ok = app.wait_for(["SETTINGS_RENDER sec=appearance"],
                          timeout=50)
        path = app.shot("03-settings-appearance-before.png", settle=5.0)
        off = switch_clusters(path, (189, 193, 198))  # #bdc1c6
        check("appearance switches found (wide is 3rd row)",
              ok and len(off) >= 3, off)
        # الصفوف: إشارات، إشارات دائمًا، wide، عمودية...
        if len(off) >= 3:
            mouse.click(off[2][0], off[2][1])
        ok = app.wait_for(["SETTING_SET location_bar_is_wide=true"],
                          timeout=20)
        path = app.shot("04-settings-appearance-wide-on.png", settle=2.5)
        check("live click wide on + persisted",
              ok and "brave.location_bar_is_wide=true"
              in profile_text(profile), profile_text(profile)[:300])
        on = [c for c in switch_clusters(path, (26, 115, 232))
              if c[0] < 160 and c[2] < 400]  # مفتاح لا حبة اختيار
        if on:
            mouse.click(on[0][0], on[0][1])
        ok = app.wait_for(["SETTING_SET location_bar_is_wide=false"],
                          timeout=20)
        check("live click wide off + persisted",
              ok and "brave.location_bar_is_wide=false"
              in profile_text(profile))
        path = app.shot("05-settings-appearance-wide-off.png", settle=2.5)
        off = switch_clusters(path, (189, 193, 198))
        if len(off) >= 3:
            mouse.click(off[2][0], off[2][1])
        # انتظار عدّي يقرأ خرجًا جديدًا حتى ظهور
        # SETTING_SET الثاني (wait_for وحده يكتفي بالأول).
        deadline = time.time() + 25
        while time.time() < deadline and \
                app.buf.count("SETTING_SET location_bar_is_wide=true") < 2:
            ready, _, _ = select.select([app.proc.stdout], [], [], 0.5)
            if ready:
                chunk = os.read(app.proc.stdout.fileno(), 65536).decode(
                    "utf-8", "replace")
                if not chunk:
                    break
                app.buf += chunk
        check("repeated wide transitions (on/off/on)",
              app.buf.count("SETTING_SET location_bar_is_wide=true") >= 2
              and "brave.location_bar_is_wide=true"
              in profile_text(profile))
        time.sleep(2.0)  # اكتمال حفظ/إعادة تحميل قبل الإغلاق
        logs.append(app.stop())
        print("wide lines after stop:",
              [l for l in profile_text(profile).splitlines()
               if "wide" in l], flush=True)
        # بقاء عبر إعادة تشغيل + قيمة فاسدة مرفوضة
        app = Launch(disp, profile,
                     ["--tabs=1",
                      "--url=onyx://settings?sec=appearance"])
        app.wait_for(["SETTINGS_RENDER sec=appearance"], timeout=50)
        mouse.click(640, 200)  # إبعاد المؤشر عن المفتاح قبل القياس
        path = app.shot("06-settings-wide-after-restart.png", settle=5.0)
        on = [c for c in switch_clusters(path, (26, 115, 232))
              if c[0] < 160 and c[2] < 400 and 430 < c[1] < 470]
        check("wide survives restart (switch on by pixel)",
              len(on) >= 1,
              (on, [l for l in profile_text(profile).splitlines()
                    if "wide" in l]))
        logs.append(app.stop())
        prof_before = profile_text(profile)
        app = Launch(disp, profile,
                     ["--tabs=1",
                      "--url=onyx://settings?set=location_bar_is_wide:banana"])
        ok = app.wait_for(
            ["SETTING_REJECTED location_bar_is_wide=banana"], timeout=50)
        logs.append(app.stop())
        check("invalid wide value rejected, profile unchanged",
              ok and profile_text(profile) == prof_before)

        # --- إشعار تراجع frecency بنقر حي داخل المهلة ---
        now = int(time.time())
        hist = "".join("%d\thttp://127.0.0.1:9/freq\tFreqSite\n" % now
                       for _ in range(3))
        hist += "%d\thttp://127.0.0.1:9/once\tOnceSite\n" % now
        write_profile(profile, base_prof + "shortcuts_mode=frecency\n"
                      "blocked_shortcut=https://hidden.example/\n",
                      history=hist)
        app = Launch(disp, profile,
                     ["--tabs=1",
                      "--url=onyx://newtab?action=tile-block&url="
                      "http%3A%2F%2F127.0.0.1%3A9%2Fonce"])
        ok = app.wait_for(["NTP_UNDO_NOTICE_SHOWN kind=blocked"],
                          timeout=50)
        path = app.shot("07-ntp-undo-notice-blocked.png", settle=0.35)
        if os.path.getsize(path) < 200000:
            path = app.shot("07-ntp-undo-notice-blocked.png", settle=0.35)
        link = blue_link_center(path)
        check("undo notice shown on NTP after block",
              ok and link is not None, link)
        if link:
            mouse.click(link[0], link[1])
        ok = app.wait_for(["NTP_TILE_BLOCK_UNDONE"], timeout=20)
        path = app.shot("08-ntp-after-undo-block.png", settle=2.0)
        prof = profile_text(profile)
        check("live click undo unblocks only last, hidden stays",
              ok and "blocked_shortcut=http://127.0.0.1:9/once" not in prof
              and "blocked_shortcut=https://hidden.example/" in prof,
              prof[:400])
        logs.append(app.stop())

        # --- مهلة 3ث: تراجع بعدها مرفوض والحجب باقٍ ---
        # نفس الجلسة: تنقّل بعد 6ث لفعل التراجع فيُرفض
        # منتهيًا (مهلة Brave ‏3ث) والحجب باقٍ.
        app = Launch(disp, profile,
                     ["--tabs=1",
                      "--url=onyx://newtab?action=tile-block&url="
                      "http%3A%2F%2F127.0.0.1%3A9%2Fonce",
                      "--navigate-after=6|onyx://newtab?action=tile-undo"])
        ok = app.wait_for(["NTP_TILE_UNDO_REJECTED expired"],
                          timeout=60)
        logs.append(app.stop())
        check("undo after 3s expiry rejected, block kept",
              ok and "blocked_shortcut=http://127.0.0.1:9/once"
              in profile_text(profile))

        # --- حذف مفضلة + إشعار + تراجع بنقر حي ---
        # مهلة الإشعار 3ث واللقطة+النقر تحت حمل قد
        # يتجاوزانها؛ إعادة محاولة موثقة ببروفايل طازج
        # حتى 3 مرات، والنجاح النهائي إلزامي.
        ok = False
        link = None
        for attempt in range(3):
            write_profile(profile, base_prof + "shortcuts_mode=favorites\n"
                          "shortcut=Alpha\thttps://alpha.example/\n"
                          "shortcut=Beta\thttps://beta.example/\n")
            app = Launch(disp, profile,
                         ["--tabs=1",
                          "--url=onyx://newtab?action=tile-remove&i=0"])
            shown = app.wait_for(["NTP_UNDO_NOTICE_SHOWN kind=favorite"],
                                 timeout=50)
            path = app.shot("09-ntp-undo-notice-favorite.png", settle=0.35)
            if os.path.getsize(path) < 200000:
                path = app.shot("09-ntp-undo-notice-favorite.png",
                                settle=0.35)
            link = blue_link_center(path)
            if attempt == 0:
                check("undo notice shown on NTP after favorite remove",
                      shown and link is not None
                      and "shortcut=Alpha" not in profile_text(profile),
                      link)
            if link:
                mouse.click(link[0], link[1])
            ok = app.wait_for(["NTP_TILE_REMOVE_UNDONE"], timeout=8)
            print("favorite undo attempt", attempt, ok, flush=True)
            if ok:
                path = app.shot("10-ntp-after-undo-favorite.png",
                                settle=2.0)
            logs.append(app.stop())
            if ok:
                break
        prof = profile_text(profile)
        check("live click undo restores favorite at position",
              ok and prof.find("shortcut=Alpha") >= 0
              and prof.find("shortcut=Alpha") < prof.find("shortcut=Beta"),
              prof[:400])

        # --- إغلاق الإشعار يلغي التراجع (نقر حي، إعادة
        # محاولة موثقة للمهلة نفسها) ---
        ok = False
        for attempt in range(3):
            write_profile(profile, base_prof + "shortcuts_mode=favorites\n"
                          "shortcut=Alpha\thttps://alpha.example/\n"
                          "shortcut=Beta\thttps://beta.example/\n")
            app = Launch(disp, profile,
                         ["--tabs=1",
                          "--url=onyx://newtab?action=tile-remove&i=1"])
            app.wait_for(["NTP_UNDO_NOTICE_SHOWN kind=favorite"],
                         timeout=50)
            path = app.shot("10b-ntp-undo-notice-dismiss.png", settle=0.35)
            if os.path.getsize(path) < 200000:
                path = app.shot("10b-ntp-undo-notice-dismiss.png",
                                settle=0.35)
            link = blue_link_center(path)
            if link:
                mouse.click(link[3] - 22, link[1])
            ok = app.wait_for(["NTP_UNDO_NOTICE_DISMISSED favorite"],
                              timeout=8)
            print("dismiss attempt", attempt, ok, link, flush=True)
            logs.append(app.stop())
            if ok:
                break
        check("live click dismiss closes notice, removal kept",
              ok and "shortcut=Beta" not in profile_text(profile),
              link)

        # --- عزل private: wide وأفعال بلاطات لا تكتب ---
        prof_before = profile_text(profile)
        app = Launch(disp, profile,
                     ["--tabs=1", "--private",
                      "--url=onyx://settings?set=location_bar_is_wide:true"])
        app.wait_for(["WINDOW_SHOWN"], timeout=50)
        time.sleep(2)
        logs.append(app.stop())
        app = Launch(disp, profile,
                     ["--tabs=1", "--private",
                      "--url=onyx://newtab?action=tile-remove&i=0"])
        app.wait_for(["WINDOW_SHOWN"], timeout=50)
        time.sleep(2)
        logs.append(app.stop())
        check("private wide/tile actions do not write profile",
              profile_text(profile) == prof_before)

        # --- S23-01: ويب لا يبدل wide ولا يحذف/يتراجع ---
        app = Launch(disp, profile, ["--tabs=1", "--url=" + attack_url])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        time.sleep(4)
        app.shot("11-s23-attack.png", settle=1.0)
        blocked = ("INTERNAL_BLOCKED_FROM_WEB" in app.buf or
                   "INTERNAL_POPUP_BLOCKED" in app.buf)
        logs.append(app.stop())
        check("S23-01 web cannot set wide/remove/undo",
              blocked and profile_text(profile) == prof_before,
              "blocked=%s" % blocked)
    finally:
        xvfb.terminate()
        srv.shutdown()
    joined = "\n".join(logs)
    check("zero Check failed / FATAL in host logs",
          "Check failed" not in joined and "FATAL" not in joined)
    print("RESULT %d/%d PASS bin=%s" %
          (sum(RESULTS), len(RESULTS), digest))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
