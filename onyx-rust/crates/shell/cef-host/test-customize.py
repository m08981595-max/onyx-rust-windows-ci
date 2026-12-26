#!/usr/bin/env python3
"""CORE-CUSTOMIZE: صفحة تخصيص حقيقية — نقر XTest حي على كل
ضابط جديد، أثر مرئي على NTP، حفظ عبر إعادة تشغيل، عزل
private، ورفض S23-01 من صفحة ويب محلية. Linux/CEF/Xvfb
محليًا فقط؛ لا جهاز عبد الله ولا تثبيت/نشر ولا ادعاء توأم.

CUSTOMIZE_EXPECT=before: لقطات وقياس غياب الضوابط الجديدة
على الثنائي قبل التوسيع (لا إلزام بها).
after (افتراضي): إلزام بكلها.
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
EXPECT = os.environ.get("CUSTOMIZE_EXPECT", "after")
SHOTS = os.path.join(HERE, "customize-shots", EXPECT)
BASE = "/tmp/onyx-customize-%d" % os.getpid()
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
    def __init__(self, display, profile, args, hold=120):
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


def fixture(profile, extra="", appearance="appearance_mode=dark\n"):
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        # MTR: مظهر داكن صريح افتراضيًا للتجهيزة؛
        # MTRR-06 يعيد تغطية الافتراضي الفاتح
        # (appearance="") بنفس العتبات أسفل.
        f.write("version=1\nlanguage=ar\nsearch_engine=duckduckgo\n"
                + appearance +
                "bookmarks_bar=false\nshow_clock=true\n" + extra)


ATTACK = """<!doctype html><html><head><title>attack</title></head><body>
<h1>attack</h1>
<a id=a href="onyx://customize?set=show_clock:true">x</a>
<iframe src="onyx://customize?set=show_rewards:false"></iframe>
<script>
setTimeout(function(){
  try{fetch('onyx://customize?set=hide_all_widgets:true')}catch(e){}
  try{window.open('onyx://customize?set=show_search_box:false')}catch(e){}
  document.getElementById('a').click();
},800);
</script></body></html>"""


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
    print("BIN", BIN, "sha256", digest, "expect", EXPECT, flush=True)
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE + "/privroot")
    os.chmod(BASE + "/privroot", 0o700)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    port = srv.server_address[1]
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
    profile = BASE + "/p1"
    try:
        # --- قبل: لقطتا تخصيص/NTP وغياب الجديد موثق ---
        fixture(profile)
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"],
                     hold=900)
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("01-customize-ar.png", settle=5.0)
        bands = link_bands(pixels(path))
        note("customize link bands", bands)
        logs.append(app.stop())
        prof = profile_text(profile)
        if EXPECT == "before":
            check("before: new customize keys absent from profile",
                  "show_rewards" not in prof and
                  "show_background_image" not in prof and
                  "clock_format" not in prof, prof[:300])
            app = Launch(display, profile,
                         ["--tabs=1", "--url=onyx://newtab"])
            app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
            app.shot("02-ntp-ar.png", settle=5.0)
            logs.append(app.stop())
            joined = "\n".join(logs)
            check("zero Check failed / FATAL",
                  "Check failed" not in joined and "FATAL" not in joined)
            print("RESULT %d/%d PASS expect=%s bin=%s" %
                  (sum(RESULTS), len(RESULTS), EXPECT, digest))
            return 0 if all(RESULTS) else 1

        # --- بعد: نقر حي صفًا صفًا بترتيب الصفحة المعلن ---
        # الصفوف: 0 ساعة، 1 تنسيق ساعة (عند التشغيل)،
        # 2 صورة خلفية، 3 خلفية تالية، 4 اختصارات،
        # 5 صندوق بحث، 6 إحصاء، 7 مكافآت، 8 إخفاء بطاقات،
        # 9 ما يعرضه NTP، 10 شريط إشارات، 11 شريط دائم،
        # 12 عمودية، 13 طي عمودية، 14 شريط جانبي؛
        # ثم عينات لون الخلفية وكل الإعدادات.
        def click_row(app, row, cluster_from_right=0, settle=2.2):
            # إعادة رسم بعد تبديل شريط قد تلتقط إطارًا
            # أسود عابرًا؛ أعد الالتقاط حتى محتوى حقيقي.
            b = []
            for _try in range(4):
                p = app.shot("tmp-row.png", settle=settle)
                RESULTS.pop()  # لقطة وسيطة لا فحص
                b = link_bands(pixels(p))
                if len(b) > row:
                    break
                time.sleep(1.5)
            if row >= len(b):
                return False, b
            y, clusters = b[row]
            clusters = sorted(clusters)
            idx = len(clusters) - 1 - cluster_from_right
            if idx < 0:
                return False, b
            x = (clusters[idx][0] + clusters[idx][1]) // 2
            mouse.click(x, y)
            return True, b

        # MTRR-06: الافتراضي الفاتح أولًا بنفس عتبة
        # >=15 شريطًا ونقر صف الساعة كما الداكن.
        fixture(profile, appearance="")
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"],
                     hold=900)
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("01b-customize-light-default.png", settle=5.0)
        bands = link_bands(pixels(path))
        _im = pixels(path)
        _white = sum(1 for y in range(120, 760, 4)
                     for x in range(60, 1220, 4)
                     if min(_im.getpixel((x, y))) > 240)
        check("light-default customize rows (>=15, MTRR-06)",
              len(bands) >= 15 and _white > 2000,
              "white=%d bands=%d" % (_white, len(bands)))
        ok, _ = click_row(app, 0)
        ok = ok and app.wait_for(["SETTING_SET show_clock=false"],
                                 timeout=20)
        check("light-default click show_clock=false (MTRR-06)", ok)
        logs.append(app.stop())
        fixture(profile)
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"],
                     hold=900)
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("01-customize-ar.png", settle=5.0)
        bands = link_bands(pixels(path))
        check("customize rows present (>=15 link bands)",
              len(bands) >= 15, bands)

        # تنسيق الساعة 24 (الاختيار الثالث من اليمين RTL:
        # افتراضي، 12، 24)
        ok, b = click_row(app, 1, cluster_from_right=2)
        ok = ok and app.wait_for(["SETTING_SET clock_format=24"],
                                 timeout=20)
        check("click clock_format=24", ok, b[:3])
        # إيقاف الساعة ثم تشغيلها (الصف الأول)
        ok, _ = click_row(app, 0)
        ok = ok and app.wait_for(["SETTING_SET show_clock=false"],
                                 timeout=20)
        check("click show_clock=false", ok)
        ok, _ = click_row(app, 0)
        ok = ok and app.wait_for(["SETTING_SET show_clock=true"],
                                 timeout=20)
        check("click show_clock=true", ok)
        # صندوق البحث إيقاف (صف 6 بعد عودة تنسيق الساعة)
        ok, _ = click_row(app, 5)
        ok = ok and app.wait_for(["SETTING_SET show_search_box=false"],
                                 timeout=20)
        check("click show_search_box=false", ok)
        # المكافآت إيقاف (صف 8)
        ok, _ = click_row(app, 7)
        ok = ok and app.wait_for(["SETTING_SET show_rewards=false"],
                                 timeout=20)
        check("click show_rewards=false", ok)
        # إخفاء البطاقات تشغيل (صف 9)
        ok, _ = click_row(app, 8)
        ok = ok and app.wait_for(["SETTING_SET hide_all_widgets=true"],
                                 timeout=20)
        check("click hide_all_widgets=true", ok)
        logs.append(app.stop())
        prof = profile_text(profile)
        check("profile saved new keys",
              "clock_format=24" in prof and "show_clock=true" in prof and
              "show_search_box=false" in prof and
              "show_rewards=false" in prof and
              "hide_all_widgets=true" in prof, prof[:500])

        # أثر NTP: ساعة ظاهرة، لا صندوق بحث، لا بطاقة مكافآت،
        # بطاقة إحصاء باقية (hide_all لا يخفي الإحصاء كما Brave)
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("02-ntp-clock-nosearch-norewards.png", settle=5.0)
        im = pixels(path)
        search_white = count_color(
            im, lambda c: min(c) > 240, (420, 215, 860, 320))  # تحت الساعة
        cardish = lambda c: c[0] < 40 and c[1] < 55 and c[2] < 65
        rewards_card = count_color(im, cardish, (60, 660, 520, 770))
        stats_card = count_color(im, cardish, (760, 660, 1240, 770))
        clock_ink = count_color(
            im, lambda c: min(c) > 235, (480, 110, 800, 210))
        check("ntp search box hidden", search_white < 3000,
              "white=%d" % search_white)
        check("ntp rewards card hidden, stats card present",
              rewards_card < 25000 and stats_card > 35000,
              "rewards=%d stats=%d" % (rewards_card, stats_card))
        check("ntp clock visible ink", clock_ink > 300,
              "ink=%d" % clock_ink)
        logs.append(app.stop())

        # إعادة تشغيل: الحفظ باقٍ، ثم قلب الباقي من التخصيص
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        app.shot("03-customize-after-restart.png", settle=5.0)
        # إعادة صندوق البحث والمكافآت وإظهار البطاقات
        for row, needle in [(5, "SETTING_SET show_search_box=true"),
                            (7, "SETTING_SET show_rewards=true"),
                            (8, "SETTING_SET hide_all_widgets=false")]:
            ok, _ = click_row(app, row)
            ok = ok and app.wait_for([needle], timeout=20)
            check("click " + needle, ok)
        # خلفية صورة إيقاف (صف 2)
        ok, _ = click_row(app, 2)
        ok = ok and app.wait_for(
            ["SETTING_SET show_background_image=false"], timeout=20)
        check("click show_background_image=false", ok)
        logs.append(app.stop())

        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("04-ntp-no-bgimage.png", settle=5.0)
        im = pixels(path)
        corner = im.getpixel((70, 130))
        search_white = count_color(
            im, lambda c: min(c) > 240, (420, 215, 860, 320))  # تحت الساعة
        check("ntp plain background + search back",
              max(corner) < 70 and search_white > 8000,
              "corner=%s white=%d" % (corner, search_white))
        logs.append(app.stop())

        # لون خلفية صلب من العينات + إعادة الصورة
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        ok, _ = click_row(app, 2)
        ok = ok and app.wait_for(
            ["SETTING_SET show_background_image=true"], timeout=20)
        check("click show_background_image=true", ok)
        # عينة زرقاء #151E9A في صف العينات: ابحث عن بكسلها
        p = app.shot("tmp-swatches.png", settle=2.2)
        RESULTS.pop()
        im = pixels(p)
        pts = [(x, y) for y in range(110, 760) for x in range(180, 1100)
               if abs(im.getpixel((x, y))[0] - 0x15) < 12 and
               abs(im.getpixel((x, y))[1] - 0x1E) < 12 and
               abs(im.getpixel((x, y))[2] - 0x9A) < 14]
        ok = bool(pts)
        if ok:
            xs = [q[0] for q in pts]
            ys = [q[1] for q in pts]
            mouse.click(sum(xs) // len(xs), sum(ys) // len(ys))
            ok = app.wait_for(
                ["SETTING_SET background_color=#151E9A"], timeout=20)
        check("click solid background swatch #151E9A", ok,
              "pts=%d" % len(pts))
        logs.append(app.stop())

        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("05-ntp-solid-bg.png", settle=5.0)
        corner = pixels(path).getpixel((70, 130))
        check("ntp solid background color applied",
              abs(corner[0] - 0x15) < 16 and abs(corner[1] - 0x1E) < 16
              and abs(corner[2] - 0x9A) < 18, "corner=%s" % (corner,))
        logs.append(app.stop())

        # ما يعرضه NTP: فارغة ثم لوحة (صف 8 بعد اختفاء
        # «تالية» مع لون مختار CUSR-04؛ اختيارا RTL:
        # لوحة أولًا من اليمين، فارغة ثانيًا)
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        ok, b = click_row(app, 8, cluster_from_right=1)
        ok = ok and app.wait_for(["SETTING_SET ntp_shows=blankpage"],
                                 timeout=20)
        check("click ntp_shows=blankpage", ok, b[8:11])
        logs.append(app.stop())
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("06-ntp-blank.png", settle=5.0)
        im = pixels(path)
        white = count_color(im, lambda c: min(c) > 240,
                            (300, 120, 980, 500))
        check("ntp blank page (no search/cards ink)", white < 2000,
              "white=%d" % white)
        logs.append(app.stop())
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        ok, _ = click_row(app, 8, cluster_from_right=0)
        ok = ok and app.wait_for(["SETTING_SET ntp_shows=dashboard"],
                                 timeout=20)
        check("click ntp_shows=dashboard", ok)
        # اختصارات/إحصاء/شريط إشارات (3، ثم +1 لصف مصدر
        # الاختصارات عند التشغيل و-1 لاختفاء «تالية»: 6/6/10)
        for row, needle in [(3, "SETTING_SET show_shortcuts=true"),
                            (6, "SETTING_SET show_shields_stats=false"),
                            (6, "SETTING_SET show_shields_stats=true"),
                            (10, "SETTING_SET bookmarks_bar=true")]:
            ok, _ = click_row(app, row)
            ok = ok and app.wait_for([needle], timeout=20)
            check("click " + needle, ok)
        # شريط دائم (11)، جانبي autohide (14)، طي (13) ثم عمودية (12)
        ok, _ = click_row(app, 11)
        ok = ok and app.wait_for(
            ["SETTING_SET bookmarks_bar_always=true"], timeout=20)
        check("click bookmarks_bar_always=true", ok)
        ok, _ = click_row(app, 14, cluster_from_right=1)
        ok = ok and app.wait_for(
            ["SETTING_SET sidebar_mode=autohide"], timeout=20)
        check("click sidebar_mode=autohide", ok)
        ok, _ = click_row(app, 13)
        ok = ok and app.wait_for(
            ["SETTING_SET vertical_collapsed=true"], timeout=20)
        check("click vertical_collapsed=true", ok)
        ok, _ = click_row(app, 12)
        ok = ok and app.wait_for(["SETTING_SET vertical_tabs=true"],
                                 timeout=20)
        check("click vertical_tabs=true", ok)
        app.shot("07-customize-vertical.png", settle=3.5)
        logs.append(app.stop())
        prof = profile_text(profile)
        check("profile vertical+bookmarks always saved",
              "vertical_tabs=true" in prof and
              "vertical_collapsed=true" in prof and
              "sidebar_mode=autohide" in prof and
              "bookmarks_bar=true" in prof and
              "show_shortcuts=true" in prof and
              "bookmarks_bar_always=true" in prof, prof[:500])

        # CUSR-09 مواءمة Brave: clock_format أي سلسلة
        # تُقبل وتُحفظ (HandleSave)، ثم تُعاد 24.
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://customize?set=clock_format:99"])
        ok = app.wait_for(["SETTING_SET clock_format=99"], timeout=50)
        logs.append(app.stop())
        check("clock_format any-string accepted like Brave",
              ok and "clock_format=99" in profile_text(profile))
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://customize?set=clock_format:24"])
        app.wait_for(["SETTING_SET clock_format=24"], timeout=50)
        logs.append(app.stop())

        # قيم فاسدة مرفوضة بلا تغيير
        before_prof = profile_text(profile)
        for bad in ["show_clock:banana",
                    "background_color:%23zzzzzz", "ntp_shows:homepage",
                    "show_rewards:yes", "sidebar_mode:sideways"]:
            app = Launch(display, profile,
                         ["--tabs=1",
                          "--url=onyx://customize?set=" + bad])
            app.wait_for(["WINDOW_SHOWN"], timeout=50)
            key = bad.split(":")[0]
            ok = app.wait_for(["SETTING_REJECTED " + key], timeout=20)
            check("invalid rejected " + bad, ok, app.buf[-300:])
            logs.append(app.stop())
        check("profile unchanged by invalid values",
              profile_text(profile) == before_prof)

        # S23-01: صفحة ويب محلية تحاول تغيير التخصيص
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=http://127.0.0.1:%d/attack" % port])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        time.sleep(4)
        app.shot("08-s23-attack.png", settle=1.0)
        blocked = ("INTERNAL_BLOCKED_FROM_WEB" in app.buf or
                   "INTERNAL_POPUP_BLOCKED" in app.buf)
        logs.append(app.stop())
        check("S23-01 web cannot change customize settings",
              blocked and profile_text(profile) == before_prof,
              "blocked=%s" % blocked)

        # private: نقر التخصيص لا يلوث البروفايل العادي
        app = Launch(display, profile,
                     ["--tabs=1", "--private",
                      "--url=onyx://customize"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("09-customize-private.png", settle=5.0)
        bands = link_bands(pixels(path))
        ok = bool(bands)
        if ok:
            y, clusters = bands[0]
            x = (clusters[-1][0] + clusters[-1][1]) // 2
            mouse.click(x, y)
            ok = app.wait_for(["PRIVATE_SETTING_BLOCKED"], timeout=20)
        logs.append(app.stop())
        check("private customize blocked, normal profile untouched",
              ok and profile_text(profile) == before_prof,
              "bands=%s" % (bands[:2],))


        # --- CUSR-01/08: انتقالات متكررة ذهابًا وإيابًا
        # لكل ضابط تخصيص + حفظ عبر إعادة تشغيل ---
        def wait_count(app, needle, n, timeout=25):
            deadline = time.time() + timeout
            while time.time() < deadline:
                if app.buf.count(needle) >= n:
                    return True
                ready, _, _ = select.select(
                    [app.proc.stdout], [], [], 0.5)
                if ready:
                    chunk = os.read(
                        app.proc.stdout.fileno(), 65536).decode(
                        "utf-8", "replace")
                    if not chunk:
                        break
                    app.buf += chunk
            return app.buf.count(needle) >= n

        def click_expect(app, row, needle, cluster_from_right=0):
            n = app.buf.count(needle) + 1
            ok, b = click_row(app, row, cluster_from_right)
            return ok and wait_count(app, needle, n), b

        # CUSR-02: بروفايل طازج بلا مفاتيح شريط = off
        # كما Brave stable، ولقطة بلا سكة.
        fixture(profile)
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        path = app.shot("11-ntp-fresh-sidebar-off.png", settle=5.0)
        logs.append(app.stop())
        check("fresh sidebar default off (Brave stable)",
              "sidebar_mode=off" in profile_text(profile),
              profile_text(profile)[:300])

        # تجهيز حالة معلومة: ساعة+اختصارات مشغلة، لون فارغ
        with open(os.path.join(profile, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=ar\n"
                    "search_engine=duckduckgo\nshow_clock=true\n"
                    "show_shortcuts=true\nshortcuts_mode=favorites\n"
                    "sidebar_mode=off\nsidebar_on=false\n")
        # مرحلة الانتقالات طويلة: hold أطول من الافتراضي
        # حتى لا تنتهي النافذة وسط النقرات (إطار أسود)
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://customize"],
                     hold=900)
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        app.shot("12-customize-repeat.png", settle=5.0)
        # الصفوف: 0 ساعة 1 تنسيق 2 صورة 3 تالية 4 اختصارات
        # 5 مصدر 6 بحث 7 إحصاء 8 مكافآت 9 بطاقات 10 يعرض
        # 11 إشارات 12 دائم 13 عمودية 14 طي 15 جانبي
        # خلفية تالية مرتين (CUSR-08)
        for expect_idx in (1, 2):
            ok, _ = click_row(app, 3)
            time.sleep(1.5)
            check("bg-next click -> index %d" % expect_idx,
                  ok and ("background_index=%d" % expect_idx)
                  in profile_text(profile), profile_text(profile)[:200])
        # تنسيق ساعة 12 ثم افتراضي ثم 24 ثم افتراضي
        for cfr, needle in [(1, "SETTING_SET clock_format=12"),
                            (0, "SETTING_SET clock_format="),
                            (2, "SETTING_SET clock_format=24"),
                            (0, "SETTING_SET clock_format=")]:
            ok, _ = click_expect(app, 1, needle, cfr)
            check("repeat " + needle, ok)
        # مصدر اختصارات frecency/favorites مرتين
        for cfr, needle in [(1, "SETTING_SET shortcuts_mode=frecency"),
                            (0, "SETTING_SET shortcuts_mode=favorites"),
                            (1, "SETTING_SET shortcuts_mode=frecency"),
                            (0, "SETTING_SET shortcuts_mode=favorites")]:
            ok, _ = click_expect(app, 5, needle, cfr)
            check("repeat " + needle, ok)
        # شريط جانبي off/on/off/on (CUSR-01 الانتقال الثاني)
        for cfr, mode in [(0, "on"), (2, "off"), (0, "on"),
                          (1, "autohide"), (0, "on")]:
            ok, _ = click_expect(
                app, 15, "SETTING_SET sidebar_mode=" + mode, cfr)
            check("repeat sidebar_mode=" + mode + " persisted",
                  ok and ("sidebar_mode=" + mode)
                  in profile_text(profile))
        # مفاتيح ثنائية ذهابًا وإيابًا
        # القيمة الأولى هي عكس الافتراضي الحقيقي لكل
        # مفتاح (bookmarks افتراضيه false فأول نقرة true)
        for row, key, first in [(6, "show_search_box", "false"),
                                (7, "show_shields_stats", "false"),
                                (8, "show_rewards", "false"),
                                (9, "hide_all_widgets", "true"),
                                (11, "bookmarks_bar", "true"),
                                (12, "bookmarks_bar_always", "true")]:
            second = "false" if first == "true" else "true"
            ok1, _ = click_expect(
                app, row, "SETTING_SET %s=%s" % (key, first))
            ok2, _ = click_expect(
                app, row, "SETTING_SET %s=%s" % (key, second))
            check("repeat toggle " + key, ok1 and ok2)
        # ما يعرضه NTP فارغة/لوحة مرتين
        for cfr, needle in [(1, "SETTING_SET ntp_shows=blankpage"),
                            (0, "SETTING_SET ntp_shows=dashboard")]:
            ok, _ = click_expect(app, 10, needle, cfr)
            check("repeat " + needle, ok)
        # طي عمودية مرتين (قبل تشغيل العمودية نفسها)
        for needle in ["SETTING_SET vertical_collapsed=true",
                       "SETTING_SET vertical_collapsed=false"]:
            ok, _ = click_expect(app, 14, needle)
            check("repeat " + needle, ok)
        # ساعة إيقاف/تشغيل (صف التنسيق يختفي ويعود)
        ok, _ = click_expect(app, 0, "SETTING_SET show_clock=false")
        check("repeat show_clock=false", ok)
        ok, _ = click_expect(app, 0, "SETTING_SET show_clock=true")
        check("repeat show_clock=true", ok)
        # اختصارات إيقاف/تشغيل (صف المصدر يختفي ويعود)
        ok, _ = click_expect(app, 4, "SETTING_SET show_shortcuts=false")
        check("repeat show_shortcuts=false", ok)
        ok, _ = click_expect(app, 4, "SETTING_SET show_shortcuts=true")
        check("repeat show_shortcuts=true", ok)
        # صورة خلفية إيقاف: تختفي «تالية» والعينات (CUSR-04)
        ok, _ = click_expect(app, 2,
                             "SETTING_SET show_background_image=false")
        p = app.shot("tmp-nobg.png", settle=2.2)
        RESULTS.pop()
        im = pixels(p)
        swatch_pts = sum(
            1 for y in range(110, 760) for x in range(180, 1100)
            if abs(im.getpixel((x, y))[0] - 0x15) < 12
            and abs(im.getpixel((x, y))[1] - 0x1E) < 12
            and abs(im.getpixel((x, y))[2] - 0x9A) < 14)
        check("bg chooser hidden when image off (CUSR-04)",
              ok and swatch_pts < 50, "pts=%d" % swatch_pts)
        ok, _ = click_expect(app, 2,
                             "SETTING_SET show_background_image=true")
        check("repeat show_background_image=true", ok)
        # عينة تدرج ثم عينة صورة (CUSR-08)
        p = app.shot("tmp-grad.png", settle=2.2)
        RESULTS.pop()
        im = pixels(p)
        # صف التدرجات أسفل صف الألوان الصلبة
        pts = [(x, y) for y in range(700, 760)
               for x in range(180, 1100)
               if abs(im.getpixel((x, y))[0] - 0x39) < 16
               and abs(im.getpixel((x, y))[1] - 0x2D) < 16
               and abs(im.getpixel((x, y))[2] - 0xD1) < 18]
        ok = bool(pts)
        if ok:
            mouse.click(sum(q[0] for q in pts) // len(pts),
                        sum(q[1] for q in pts) // len(pts))
            ok = wait_count(
                app, "SETTING_SET background_color=linear-gradient", 1)
        check("click gradient swatch", ok, "pts=%d" % len(pts))
        p = app.shot("tmp-imgsw.png", settle=2.2)
        RESULTS.pop()
        im = pixels(p)
        # عينة الصورة أول عينة (أقصى اليمين RTL) في صف
        # العينات الصلبة: صفّها أكثف صف مشبّع الألوان
        def saturated(x, y):
            c = im.getpixel((x, y))
            return max(c) - min(c) > 40
        row_y = max(range(500, 760),
                    key=lambda y: sum(1 for x in range(1280)
                                      if saturated(x, y)))
        xs = [x for x in range(1280) if saturated(x, row_y)]
        pts = xs
        ok = bool(xs)
        if ok:
            mouse.click(max(xs) - 13, row_y)
            time.sleep(1.5)
            ok = "background_color=\n" in profile_text(profile) or \
                "background_color=" in profile_text(profile) and \
                "linear-gradient" not in profile_text(profile)
        check("click image swatch clears color", ok,
              "pts=%d" % len(pts))
        logs.append(app.stop())
        prof = profile_text(profile)
        check("repeated transitions final profile",
              "sidebar_mode=on" in prof
              and "shortcuts_mode=favorites" in prof
              and "show_clock=true" in prof
              and "show_shortcuts=true" in prof
              and "background_index=2" in prof, prof[:500])

        # عمودية ذهابًا وإيابًا + بقاء الشريط بعد إعادة تشغيل
        for val in ("true", "false", "true", "false"):
            app = Launch(display, profile,
                         ["--tabs=1",
                          "--url=onyx://customize?set=vertical_tabs:"
                          + val])
            ok = app.wait_for(
                ["SETTING_SET vertical_tabs=" + val], timeout=50)
            logs.append(app.stop())
            check("repeat vertical_tabs=" + val, ok)
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        app.shot("13-ntp-sidebar-on-restart.png", settle=5.0)
        logs.append(app.stop())
        check("sidebar on persists across restart (CUSR-01)",
              "sidebar_mode=on" in profile_text(profile))

        # CUSR-03: ضوابط المظهر في الإعدادات بنفس الحفظ
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://settings?set=clock_format:12"])
        ok = app.wait_for(["SETTING_SET clock_format=12"], timeout=50)
        logs.append(app.stop())
        app = Launch(display, profile,
                     ["--tabs=1",
                      "--url=onyx://settings?set=background_color:"
                      "%23151E9A"])
        ok = ok and app.wait_for(
            ["SETTING_SET background_color=#151E9A"], timeout=50)
        logs.append(app.stop())
        check("settings appearance clock_format+color save",
              ok and "clock_format=12" in profile_text(profile)
              and "background_color=#151E9A" in profile_text(profile))
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://settings"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        app.shot("14-settings-appearance.png", settle=5.0)
        logs.append(app.stop())

        # إثبات أخير بعد إعادة تشغيل
        app = Launch(display, profile,
                     ["--tabs=1", "--url=onyx://newtab"])
        app.wait_for(["WINDOW_SHOWN", "LOAD_END"], timeout=50)
        app.shot("10-ntp-final-restart.png", settle=5.0)
        logs.append(app.stop())
    finally:
        xvfb.terminate()
        srv.shutdown()
    joined = "\n".join(logs)
    check("zero Check failed / FATAL in host logs",
          "Check failed" not in joined and "FATAL" not in joined)
    print("RESULT %d/%d PASS expect=%s bin=%s" %
          (sum(RESULTS), len(RESULTS), EXPECT, digest))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
