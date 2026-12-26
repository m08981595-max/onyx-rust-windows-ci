#!/usr/bin/env python3
"""CORE-CUSTOMIZE-BACKGROUND: صورة خلفية مخصصة محلية بمنتقي ملف أصلي، نسخ للبروفايل، بقاء عبر إعادة تشغيل، رفض فاسد/ضخم، عزل private، سقوط مفقود، وإزالة. Linux/CEF/Xvfb محليًا فقط؛ لا توأم."""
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
SHOTS = os.path.join(HERE, "custom-background-shots")
BASE = "/tmp/onyx-custom-background-%d" % os.getpid()
W, H = 1280, 800
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:500]) if detail else ""), flush=True)


def note(name, detail=""):
    print("NOTE " + name + ((" :: " + str(detail)[:500]) if detail else ""),
          flush=True)


class Launch:
    def __init__(self, display, profile, args, hold=120, lang="ar"):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=profile,
                   ONYX_PRIVATE_TMP_ROOT=BASE + "/privroot")
        full = [BIN, "--width=%d" % W, "--height=%d" % H, "--lang=" + lang,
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


def pixels(path):
    from PIL import Image
    return Image.open(path).convert("RGB")


def count_color(im, pred, box):
    x0, y0, x1, y1 = box
    n = 0
    px = im.load()
    for y in range(y0, min(y1, im.height)):
        for x in range(x0, min(x1, im.width)):
            if pred(px[x, y]):
                n += 1
    return n


def link_bands(im):
    """صفوف روابط التخصيص: عناقيد نص فاتح في عمود التحكم
    (يسار RTL)؛ كل صف = (y0,y1,clusters) وclusters مقاطع x
    مفصولة بفجوات >14px (روابط اختيار متعددة في الصف)."""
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


def profile_text(profile):
    path = os.path.join(profile, "profile.txt")
    if not os.path.exists(path):
        return ""
    return open(path, encoding="utf-8", errors="replace").read()


def fixture(profile, extra="", appearance="appearance_mode=dark\n", lang="ar"):
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        # MTR: مظهر داكن صريح افتراضيًا للتجهيزة؛
        # MTRR-06 يعيد تغطية الافتراضي الفاتح
        # (appearance="") بنفس العتبات أسفل.
        f.write("version=1\nlanguage=" + lang + "\nsearch_engine=duckduckgo\n"
                + appearance +
                "bookmarks_bar=false\nshow_clock=true\n" + extra)



HITS = []

class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def do_GET(self):
        HITS.append(self.path)
        body = ("<!doctype html><html><head><title>ONYX HOME "
                "PROBE</title></head><body style='background:#123a6d;"
                "color:#fff;font-family:sans-serif'><h1>ONYX HOME "
                "PROBE</h1><p>homepage marker</p></body></html>").encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

def magenta_count(path):
    im = pixels(path)
    return count_color(im, lambda q: q[0] > 180 and q[1] < 90 and q[2] > 180,
                       (300, 150, 980, 560))


def choose_via_dialog(app, display, path, needle, timeout=50,
                      click_xy=(428, 252)):
    """نقر رابط اختيار صورة (مقاس من لقطة التخصيص) ثم
    حوار ملف GTK الأصلي: كتابة / تفتح شريط الموقع."""
    app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=timeout)
    time.sleep(12)
    shim = __import__("xtest_shim").XTestShim(display)
    shim.click(*click_xy)  # رابط «إضافة صور» (يتحرك مع حالة القائمة)
    ok = app.wait_for(["NTP_CUSTOM_BACKGROUND_DIALOG"], timeout=timeout)
    time.sleep(2.5)
    shim.type_text(path)
    time.sleep(1.0)
    found = shim._keycode_for(0xFF0D)  # Return
    shim.key(found[0], True); time.sleep(0.15); shim.key(found[0], False)
    ok = app.wait_for([needle], timeout=timeout) and ok
    time.sleep(2)
    return ok


def main():
    digest = hashlib.sha256(open(BIN, "rb").read()).hexdigest()
    print("BIN", BIN, "sha256", digest, flush=True)
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE + "/privroot"); os.chmod(BASE + "/privroot", 0o700)
    os.makedirs(BASE + "/files")
    from PIL import Image
    good = BASE + "/files/magenta.png"
    Image.new("RGB", (320, 200), (230, 20, 220)).save(good)
    good_bytes = open(good, "rb").read()
    corrupt = BASE + "/files/corrupt.png"
    open(corrupt, "wb").write(b"\x89PNG not really an image at all")
    huge = BASE + "/files/huge.png"
    with open(huge, "wb") as f:
        f.write(good_bytes)
        f.truncate(4 * 1024 * 1024 + 1)
    display = None; xvfb = None
    for n in range(400 + os.getpid() % 150, 700):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", ":%d" % n, "-screen", "0",
                              "%dx%dx24" % (W, H)],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            display, xvfb = ":%d" % n, p; break
    if not display:
        print("FAIL no Xvfb"); return 2
    logs = []
    profile = BASE + "/p1"
    stored = profile + "/sanitized_background_images/custom_background.png"
    try:
        # اختيار صورة محلية بالحوار الأصلي من التخصيص.
        fixture(profile)
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        ok = choose_via_dialog(app, display, good,
                               "NTP_CUSTOM_BACKGROUND_SET")
        app.shot("01-customize-custom-ar.png", settle=3.0)
        logs.append(app.stop())
        prof = profile_text(profile)
        check("custom image chosen+saved via dialog",
              ok and "background_type=custom_image" in prof and
              "custom_background=custom_background.png" in prof,
              prof[:400])
        check("copied into profile sanitized dir byte-identical",
              os.path.exists(stored) and
              open(stored, "rb").read() == good_bytes)
        # تطبيق على NTP العادية: بكسلات الصورة المولدة.
        app = Launch(display, profile, ["--tabs=1", "--url=onyx://newtab"])
        ok = app.wait_for(["NTP_CUSTOM_BACKGROUND_SHOWN"], timeout=50)
        shot = app.shot("02-newtab-custom.png", settle=3.5)
        logs.append(app.stop())
        check("custom background shown on NTP (magenta pixels)",
              ok and magenta_count(shot) > 20000,
              "magenta=%d" % magenta_count(shot))
        # بقاء عبر إعادة تشغيل كاملة.
        app = Launch(display, profile, ["--tabs=1", "--url=onyx://newtab"])
        ok = app.wait_for(["NTP_CUSTOM_BACKGROUND_SHOWN"], timeout=50)
        shot = app.shot("03-newtab-custom-restart.png", settle=3.5)
        logs.append(app.stop())
        check("custom background survives restart",
              ok and magenta_count(shot) > 20000 and
              "background_type=custom_image" in profile_text(profile))
        # خاصة لا ترث صورة العادية.
        app = Launch(display, profile,
                     ["--tabs=1", "--private", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        shot = app.shot("04-private-newtab.png", settle=3.0)
        log = app.stop(); logs.append(log)
        check("private NTP: no custom background",
              "NTP_CUSTOM_BACKGROUND_SHOWN" not in log and
              magenta_count(shot) < 500,
              "magenta=%d" % magenta_count(shot))
        # فاسد مرفوض صراحة والبروفايل/المخزن ثابتان.
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        ok = choose_via_dialog(app, display, corrupt,
                               "NTP_CUSTOM_BACKGROUND_REJECTED",
                               click_xy=(463, 242))
        app.shot("05-customize-rejected-ar.png", settle=3.0)
        logs.append(app.stop())
        check("corrupt image rejected, profile+store intact",
              ok and "background_type=custom_image" in profile_text(profile)
              and open(stored, "rb").read() == good_bytes)
        # ضخم مرفوض بسقف 4MiB.
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        ok = choose_via_dialog(app, display, huge, "reason=too-large",
                               click_xy=(463, 242))
        logs.append(app.stop())
        check("oversize image rejected too-large, store intact",
              ok and open(stored, "rb").read() == good_bytes)
        # ملف مفقود بعد الحفظ: سقوط للافتراضي بلا انهيار.
        os.remove(stored)
        app = Launch(display, profile, ["--tabs=1", "--url=onyx://newtab"])
        ok = app.wait_for(["NTP_CUSTOM_BACKGROUND_FALLBACK"], timeout=50)
        shot = app.shot("06-newtab-missing-fallback.png", settle=3.5)
        logs.append(app.stop())
        check("missing stored file falls back to default",
              ok and magenta_count(shot) < 500,
              "magenta=%d" % magenta_count(shot))
        # إزالة: ملف وبروفايل يرجعان للافتراضي.
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://newtab?action=bg-remove-custom"])
        ok = app.wait_for(["NTP_CUSTOM_BACKGROUND_REMOVED"], timeout=50)
        time.sleep(2)
        logs.append(app.stop())
        prof = profile_text(profile)
        check("remove clears file+profile to default",
              ok and "background_type=brave" in prof and
              "custom_background=\n" in prof and not os.path.exists(stored),
              prof[:400])
        # إنجليزي LTR: صف التخصيص بلا صورة.
        fixture(profile, lang="en")
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"], lang="en")
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        app.shot("07-customize-custom-en.png", settle=3.5)
        logs.append(app.stop())
        joined = "\n".join(logs)
        check("zero Check failed / FATAL",
              "Check failed" not in joined and "FATAL" not in joined)
    finally:
        if xvfb: xvfb.terminate()
        shutil.rmtree(BASE, ignore_errors=True)
    print("RESULT %d/%d PASS bin=%s" % (sum(RESULTS), len(RESULTS), digest))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
