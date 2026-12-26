#!/usr/bin/env python3
"""TEAM29 خطوة1: إثبات تفاعل جسر كود عبد الله فعليًا.

نقر/كتابة XTest حقيقية (xtest_shim، أحداث خادم X لا
XSendEvent) على المضيف المحلي Linux/CEF/Xvfb عند
1344x756: كتابة عنوان+Enter، تبديل/إغلاق/فتح تبويب،
أزرار رجوع/تقدم/تحديث/رئيسية/قائمة/حماية/نجمة،
وسيناريو عبد الله: أ→ب→ج، رجوع مرتين، تقدم، تاريخ
مستقل لكل تبويب، وحالة معطّل/مفعّل مقاسة من سطوع
الأيقونة في اللقطة (نسبة لزر التحديث دائم السطوع).

أدلة مستقلة لكل خطوة: سجل المضيف (CHROME_UI_ACTION/
LOAD_END/TAB_CLOSED...) + لون صفحة المحتوى في اللقطة
(صفحات محلية ملوّنة أ..هـ) + عدّ طلبات الخادم المحلي.
لا مثبت، لا رفع، لا جهاز عبد الله.

ONYX_EXPECT_FORWARD=0 لتشغيل خط الأساس قبل إصلاح زر
التقدم (إحداثيات بلا زر تقدم + Alt+Right بديلًا معلنًا).
الافتراضي 1: زر تقدم ظاهر بأسلوب كود عبد الله.
"""
import os, shutil, subprocess, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from xtest_shim import XTestShim, _KEYSYMS  # noqa: E402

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
EXPECT_FWD = os.environ.get("ONYX_EXPECT_FORWARD", "1") == "1"
BASE = os.path.expanduser("~/.cache/onyx-team29-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team29-shots")
W, H = 1344, 756
RESULTS = []
LOG_LINES = []
LOG_LOCK = threading.Lock()
HITS = {}
HITS_LOCK = threading.Lock()

PAGES = {  # مسار -> (لون RGB مميز, عنوان)
    "/a": ((200, 30, 30), "PAGE-A"),
    "/b": ((30, 180, 30), "PAGE-B"),
    "/c": ((30, 30, 220), "PAGE-C"),
    "/d": ((230, 140, 20), "PAGE-D"),
    "/e": ((160, 30, 200), "PAGE-E"),
}


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:280]) if detail else ""), flush=True)
    return bool(ok)


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        path = self.path.split("?")[0]
        with HITS_LOCK:
            HITS[path] = HITS.get(path, 0) + 1
        if path in PAGES:
            (r, g, b), title = PAGES[path]
            body = ("<!doctype html><title>%s</title>"
                    "<body style='margin:0;background:rgb(%d,%d,%d)'>"
                    "<h1 style='color:#fff;font:60px sans-serif'>%s</h1>"
                    "</body>" % (title, r, g, b, title)).encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_response(404)
            self.send_header("Content-Length", "0")
            self.end_headers()

    def log_message(self, *a):
        pass


def log_text(since=0):
    with LOG_LOCK:
        return "\n".join(LOG_LINES[since:])


def log_mark():
    with LOG_LOCK:
        return len(LOG_LINES)


def wait_log(pattern, timeout=30, since=0):
    end = time.time() + timeout
    while time.time() < end:
        if pattern in log_text(since):
            return True
        time.sleep(0.2)
    return pattern in log_text(since)


def hits(path):
    with HITS_LOCK:
        return HITS.get(path, 0)


# إحداثيات من كود عبد الله نفسه عند 1344 (حساب CSS):
# تولبار y=141، أزرار يمين 56px تنتهي x=1336.
if EXPECT_FWD:  # رئيسية/تحديث/رجوع/تقدم/جانبي
    HOME, RELOAD, BACK, FWD, SIDEBAR = 1106, 1146, 1187, 1227, 1267
else:           # كود عبد الله الأصلي: بلا زر تقدم
    HOME, RELOAD, BACK, FWD, SIDEBAR = 1140, 1196, 1252, None, 1308
MENU, SHIELDS, STAR = 22, 259, 310
TB_Y = 102
OMNIBOX = (695, TB_Y)
TAB_Y = 40
TAB0, TAB1, TAB2 = 1155, 918, 681          # RTL: 0 يمينًا
TAB2_CLOSE = (590, TAB_Y)  # هدف × 32px بعد TEAM29                  # × التبويب الأيسر
PLUS = (192, 35)


class Session:
    def __init__(self, display, xt):
        self.display = display
        self.xt = xt
        self.shot_n = 0

    def shot(self, name):
        self.xt.motion(20, 730)  # إبعاد المؤشر عن hover
        time.sleep(0.35)
        self.shot_n += 1
        path = os.path.join(SHOTS, "%02d-%s.png" % (self.shot_n, name))
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
             "-video_size", "%dx%d" % (W, H), "-i", self.display,
             "-frames:v", "1", path],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return path

    def page_color(self, path):
        from PIL import Image
        import numpy as np
        arr = np.asarray(Image.open(path).convert("RGB"), float)
        return tuple(arr[430:470, 620:720].reshape(-1, 3).mean(axis=0))

    def icon_ratio(self, path, cx):
        """سطوع أيقونة زر تولبار نسبة لزر التحديث."""
        from PIL import Image
        import numpy as np
        arr = np.asarray(Image.open(path).convert("RGB"), float)
        lum = arr.mean(axis=2)

        def top(x):
            box = lum[TB_Y - 17:TB_Y + 17, x - 17:x + 17].ravel()
            return float(np.sort(box)[-40:].mean())
        ref = top(RELOAD)
        return top(cx) / ref if ref else 0.0

    def nav_state(self, name, back_on, fwd_on):
        """حالة رجوع/تقدم من اللقطة: مفعّل≈1.0 معطّل≈0.73."""
        path = self.shot(name)
        br = self.icon_ratio(path, BACK)
        ok = check("back %s @%s" % ("enabled" if back_on else "disabled",
                                    name),
                   (br > 0.88) == back_on, "ratio=%.2f" % br)
        if EXPECT_FWD:
            fr = self.icon_ratio(path, FWD)
            ok &= check("forward %s @%s" %
                        ("enabled" if fwd_on else "disabled", name),
                        (fr > 0.88) == fwd_on, "ratio=%.2f" % fr)
        return path

    def expect_page(self, name, page, timeout=30, since=None):
        """صفحة معروضة فعلًا: لون المحتوى في اللقطة."""
        want = PAGES[page][0]
        end = time.time() + timeout
        got = None
        while time.time() < end:
            path = self.shot(name)
            got = self.page_color(path)
            if all(abs(got[i] - want[i]) < 45 for i in range(3)):
                return check("page %s displayed (%s)" % (page, name),
                             True, "rgb=%s" % (tuple(round(x) for x in got),))
            time.sleep(1.0)
        return check("page %s displayed (%s)" % (page, name), False,
                     "rgb=%s want=%s" % (got, want))

    def press_key(self, name):
        found = self.xt._keycode_for(_KEYSYMS[name])
        if not found:
            raise RuntimeError("no keycode " + name)
        self.xt.key(found[0], True)
        time.sleep(0.09)
        self.xt.key(found[0], False)
        time.sleep(0.3)

    def alt_arrow(self, right=True):
        alt = self.xt._keycode_for(0xFFE9)
        arrow = self.xt._keycode_for(0xFF53 if right else 0xFF51)
        self.xt.key(alt[0], True)
        time.sleep(0.1)
        self.xt.key(arrow[0], True)
        time.sleep(0.09)
        self.xt.key(arrow[0], False)
        self.xt.key(alt[0], False)
        time.sleep(0.5)

    def alt_right(self):
        alt = self.xt._keycode_for(0xFFE9)     # Alt_L
        right = self.xt._keycode_for(0xFF53)   # Right
        self.xt.key(alt[0], True)
        time.sleep(0.1)
        self.xt.key(right[0], True)
        time.sleep(0.09)
        self.xt.key(right[0], False)
        self.xt.key(alt[0], False)
        time.sleep(0.5)

    def type_url(self, url):
        self.xt.click(*OMNIBOX)
        time.sleep(0.4)
        self.xt.type_text(url)
        time.sleep(0.4)
        self.press_key("Return")


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    os.makedirs(SHOTS, exist_ok=True)
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    url = lambda p: "http://127.0.0.1:%d%s" % (port, p)  # noqa: E731
    print("local pages at", url("/a"), "expect_forward=", EXPECT_FWD)

    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    display = xvfb = None
    for n in range(300 + os.getpid() % 200, 560):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "%dx%dx24" % (W, H)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            display, xvfb = ":%d" % n, p
            break
    if not display:
        print("FAIL no Xvfb")
        return 2
    proc = None
    try:
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
        proc = subprocess.Popen(
            [BIN, "--profile-dir=" + PROFILE, "--no-restore",
             "--width=%d" % W, "--height=%d" % H, "--tabs=3",
             "--url=" + url("/a"), "--hold-seconds=900"],
            cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)

        def reader():
            for line in proc.stdout:
                with LOG_LOCK:
                    LOG_LINES.append(line.rstrip())
        threading.Thread(target=reader, daemon=True).start()

        xt = XTestShim(display)
        s = Session(display, xt)
        print("xtest backend:", xt.backend)

        check("bridge ready (CHROME_UI_ACTION a=ready)",
              wait_log("a=ready", 90))
        check("page A initial load", wait_log("LOAD_END", 60) and
              hits("/a") >= 1, "hits/a=%d" % hits("/a"))
        s.expect_page("initial-a", "/a")
        s.nav_state("at-a", back_on=False, fwd_on=False)
        if not EXPECT_FWD:
            check("forward button present", False,
                  "ABSENT in Abdullah code (baseline defect); "
                  "Alt+Right used as declared fallback")

        # كتابة عنوان + Enter: أ -> ب -> ج
        m = log_mark()
        s.type_url(url("/b"))
        check("type B + Enter -> navigate action",
              wait_log("a=navigate", 20, m))
        check("B loaded", wait_log("LOAD_END tab=0 status=200 " + url("/b"), 30, m),
              "hits/b=%d" % hits("/b"))
        s.expect_page("typed-b", "/b")
        s.nav_state("at-b", back_on=True, fwd_on=False)

        m = log_mark()
        s.type_url(url("/c"))
        check("type C + Enter -> navigate action",
              wait_log("a=navigate", 20, m))
        check("C loaded", wait_log("LOAD_END tab=0 status=200 " + url("/c"), 30, m),
              "hits/c=%d" % hits("/c"))
        s.expect_page("typed-c", "/c")
        s.nav_state("at-c", back_on=True, fwd_on=False)

        # رجوع مرتين: ج -> ب -> أ
        m = log_mark()
        xt.click(BACK, TB_Y)
        check("back click action", wait_log("a=back", 15, m))
        s.expect_page("back-to-b", "/b")
        s.nav_state("back-at-b", back_on=True, fwd_on=True)

        xt.click(BACK, TB_Y)
        s.expect_page("back-to-a", "/a")
        s.nav_state("back-at-a", back_on=False, fwd_on=True)

        # تقدم: أ -> ب (زر، أو Alt+Right في خط الأساس)
        m = log_mark()
        if EXPECT_FWD:
            xt.click(FWD, TB_Y)
            check("forward click action", wait_log("a=forward", 15, m))
        else:
            s.alt_right()
        s.expect_page("forward-to-b", "/b")
        s.nav_state("forward-at-b", back_on=True, fwd_on=True)

        # Alt+سهم وتركيز الكروم عنده (كان ميتًا في الأساس)
        if EXPECT_FWD:
            s.alt_arrow(right=False)
            s.expect_page("alt-left-to-a", "/a")
            s.alt_arrow(right=True)
            s.expect_page("alt-right-to-b", "/b")
            s.nav_state("alt-at-b", back_on=True, fwd_on=True)

        # تحديث: طلب خادم جديد لصفحة ب
        before = hits("/b")
        m = log_mark()
        xt.click(RELOAD, TB_Y)
        check("reload click action", wait_log("a=reload", 15, m))
        end = time.time() + 20
        while hits("/b") <= before and time.time() < end:
            time.sleep(0.3)
        check("reload refetched B", hits("/b") > before,
              "hits/b %d->%d" % (before, hits("/b")))
        s.expect_page("after-reload-b", "/b")

        # نجمة: إضافة للمفضلة
        m = log_mark()
        xt.click(STAR, TB_Y)
        check("star click action", wait_log("a=star", 15, m))
        time.sleep(1.0)
        prof = ""
        for root, _d, files in os.walk(PROFILE):
            for f in files:
                if f.endswith((".txt", ".json")):
                    try:
                        prof += open(os.path.join(root, f),
                                     errors="ignore").read()
                    except OSError:
                        pass
        check("star bookmark persisted in profile",
              ("/b" in prof) or ("BOOKMARK" in log_text(m)),
              log_text(m)[-300:])

        if EXPECT_FWD:
            path = s.shot("star-gold")
            from PIL import Image as _Im
            import numpy as _np
            arr = _np.asarray(_Im.open(path).convert("RGB"), float)
            box = arr[TB_Y-17:TB_Y+17, STAR-17:STAR+17]
            gold = int(((box[:,:,0]>200)&(box[:,:,1]>140)&
                        (box[:,:,2]<110)).sum())
            check("star turns gold when bookmarked", gold > 40,
                  "gold_px=%d" % gold)

        # حماية: لوحة تفتح وتغلق بالنقر نفسه
        m = log_mark()
        xt.click(SHIELDS, TB_Y)
        check("shields click action", wait_log("a=shields", 15, m))
        check("shields panel opened",
              wait_log("SHIELDS_PANEL", 15, m), log_text(m)[-300:])
        s.shot("shields-open")
        xt.click(SHIELDS, TB_Y)
        time.sleep(1.2)
        s.shot("shields-closed")

        # قائمة: تفتح وتغلق
        m = log_mark()
        xt.click(MENU, TB_Y)
        check("menu click action", wait_log("a=menu", 15, m))
        check("app menu opened", wait_log("kind=app", 15, m),
              log_text(m)[-300:])
        s.shot("menu-open")
        xt.click(MENU, TB_Y)
        time.sleep(1.2)
        s.shot("menu-closed")

        # تبديل تبويب: تبويب1 تاريخ مستقل د -> هـ
        m = log_mark()
        xt.click(TAB1, TAB_Y)
        check("tab switch action", wait_log("a=tab", 15, m))
        time.sleep(1.0)
        s.nav_state("tab1-newtab", back_on=False, fwd_on=False)
        s.type_url(url("/d"))
        check("tab1 D loaded", wait_log("LOAD_END tab=1 status=200 " + url("/d"), 30, m),
              "hits/d=%d" % hits("/d"))
        s.expect_page("tab1-d", "/d")
        s.type_url(url("/e"))
        check("tab1 E loaded", wait_log("LOAD_END tab=1 status=200 " + url("/e"), 30, m),
              "hits/e=%d" % hits("/e"))
        s.expect_page("tab1-e", "/e")
        xt.click(BACK, TB_Y)
        s.expect_page("tab1-back-to-d", "/d")
        s.nav_state("tab1-at-d", back_on=True, fwd_on=True)
        if EXPECT_FWD:
            xt.click(FWD, TB_Y)
        else:
            s.alt_right()
        s.expect_page("tab1-forward-to-e", "/e")

        # عودة لتبويب0: تاريخه كما ترك (ب، تقدم لج متاح)
        xt.click(TAB0, TAB_Y)
        time.sleep(1.0)
        s.expect_page("tab0-still-b", "/b")
        s.nav_state("tab0-back-at-b", back_on=True, fwd_on=True)
        if EXPECT_FWD:
            xt.click(FWD, TB_Y)
        else:
            s.alt_right()
        s.expect_page("tab0-forward-to-c", "/c")
        xt.click(BACK, TB_Y)
        s.expect_page("tab0-back-to-b-again", "/b")

        # رئيسية ثم رجوع للصفحة القديمة
        m = log_mark()
        xt.click(HOME, TB_Y)
        check("home click action", wait_log("a=home", 15, m))
        time.sleep(2.0)
        s.shot("home-newtab")
        xt.click(BACK, TB_Y)
        s.expect_page("home-back-to-b", "/b")

        # إغلاق تبويب غير نشط (الأيسر) بـ×
        m = log_mark()
        xt.click(*TAB2_CLOSE)
        check("tab-close action", wait_log("a=tab-close", 15, m))
        check("tab closed count=2", wait_log("TAB_CLOSED count=2", 15, m),
              log_text(m)[-300:])
        s.expect_page("after-close-still-b", "/b")

        # فتح تبويب جديد بـ+ ثم إغلاقه وهو نشط (× عند hover)
        m = log_mark()
        xt.click(*PLUS)
        check("new-tab action", wait_log("a=new-tab", 15, m))
        time.sleep(2.0)
        s.shot("new-tab-opened")
        xt.motion(*TAB2_CLOSE)  # hover يظهر × النشط
        time.sleep(0.6)
        m = log_mark()
        xt.click(*TAB2_CLOSE)
        check("active tab close action", wait_log("a=tab-close", 15, m))
        check("back to 2 tabs", wait_log("TAB_CLOSED count=2", 15, m),
              log_text(m)[-300:])
        time.sleep(1.0)
        s.shot("final")
        check("host still alive at end", proc.poll() is None,
              "rc=%s" % proc.poll())
    finally:
        if proc and proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                proc.kill()
        xvfb.terminate()
        server.shutdown()
        with open(os.path.join(SHOTS, "host-log.txt"), "w") as f:
            f.write(log_text())
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
