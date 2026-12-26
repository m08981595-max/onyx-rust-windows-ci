#!/usr/bin/env python3
"""TABSTATE: حفظ تمرير وسجل تنقل التبويب المعلَّق واستعادته.

سيناريوهات تشغيل حقيقية (Linux/Xvfb/CEF محلي فقط):
1. تعليق ثم استئناف: تنقّل page1→page2→page3 بتمرير
   مختلف، تعليق خمول يدمر المتصفح، استئناف يرجع
   لصفحة 3 بتمريرها، رجوع مضيف لصفحة 2 بتمريرها،
   تقدم مضيف لصفحة 3 بتمريرها. التمرير يُقاس من
   العارض (SCROLL_STATE) لا من سجل المضيف وحده.
2. إعادة تشغيل جلسة: إغلاق نظيف ثم إقلاع استعادة
   بنفس البروفايل يرجع بالسجل والتمرير والرجوع/التقدم.
3. خاصة: تعليق/استئناف/رجوع بذاكرة فقط؛ لا جلسة ولا
   رابط خاص في بروفايل العادية، ومجلدات خاصة تُمحى.
4. حدود: جلسة v2 مصنوعة بسجل >50 وانتهاء 30 يومًا
   وv1 قديمة؛ القصّ/الانتهاء معلنان والتبويب يفتح.
5. CORE-GAPS TABR-06: جلسة بسجل فيه POST ورابط مكرر؛
   رجوع/تقدم مضيف يتخطى POST بسجل صريح ويرجع لأقرب
   مكرر بتمريره، لا GET صامت لهدف POST.
6. CORE-GAPS TABR-08: تنقّل حي 55 صفحة؛ مرآة السجل
   تُقصّ ل50 بلا تجاوز slice_len ورجوع بعدها صحيح.
7. CORE-GAPS TABR-09: إغلاق مدير نوافذ حقيقي
   (WM_DELETE_WINDOW عبر X11) يحفظ الجلسة ويخرج نظيفًا
   قبل مهلة hold، لا تجاوز لحفظ الجلسة.

لا محتوى نماذج ولا أسرار في الحالة المحفوظة، ولا
ادعاء توأم/أسرع. البيئة: ONYX_BIN أو ONYX_STAGE7_BIN.
"""
import http.server
import os
import re
import shutil
import subprocess
import threading
import time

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
    for _v in ("ONYX_BIN", "ONYX_STAGE7_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()


def page(name):
    return ("<!doctype html><html><head><meta charset=utf-8>"
            "<title>%s</title></head><body style='margin:0'>"
            "<h1>%s</h1><div style='height:5000px'></div>"
            "<p>end %s</p></body></html>" % (name, name, name)).encode()


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        name = self.path.strip("/").split("?")[0] or "root"
        body = page(name)
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def run_host(display, profile, args, hold, extra_env=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    if extra_env:
        env.update(extra_env)
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800",
         "--profile-dir=" + profile, "--lang=en",
         "--hold-seconds=%d" % hold] + args,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    try:
        out, _ = proc.communicate(timeout=hold + 90)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def scroll_states(out):
    states = []
    for m in re.finditer(r"SCROLL_STATE x=([\d.]+) y=([\d.]+) path=(\S+)",
                         out):
        states.append((float(m.group(2)), m.group(3)))
    return states


def near(states, path, y, tol=60):
    return any(p == path and abs(v - y) <= tol for v, p in states)


def fresh_profile(tag):
    profile = "/tmp/onyx-tabstate-" + tag
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=en\n")
    return profile


def wm_delete(display):
    """إرسال WM_DELETE_WINDOW لنافذة التطبيق عبر X11.

    يجد أكبر نافذة في شجرة الجذر ويرسل ClientMessage
    WM_PROTOCOLS/WM_DELETE_WINDOW كما مدير نوافذ حقيقي.
    يعيد True إن أُرسل.
    """
    import ctypes
    x11 = ctypes.CDLL("libX11.so.6")
    x11.XOpenDisplay.restype = ctypes.c_void_p
    dpy = x11.XOpenDisplay(display.encode())
    if not dpy:
        return False
    dpy = ctypes.c_void_p(dpy)
    root = x11.XDefaultRootWindow(dpy)

    def children(win):
        r, parent = ctypes.c_ulong(), ctypes.c_ulong()
        kids, n = ctypes.POINTER(ctypes.c_ulong)(), ctypes.c_uint()
        if not x11.XQueryTree(dpy, ctypes.c_ulong(win), ctypes.byref(r),
                              ctypes.byref(parent), ctypes.byref(kids),
                              ctypes.byref(n)):
            return []
        out = [kids[i] for i in range(n.value)]
        if kids:
            x11.XFree(kids)
        return out

    def geometry(win):
        r = ctypes.c_ulong()
        x, y = ctypes.c_int(), ctypes.c_int()
        w, h, bw, depth = (ctypes.c_uint(), ctypes.c_uint(),
                           ctypes.c_uint(), ctypes.c_uint())
        if not x11.XGetGeometry(dpy, ctypes.c_ulong(win), ctypes.byref(r),
                                ctypes.byref(x), ctypes.byref(y),
                                ctypes.byref(w), ctypes.byref(h),
                                ctypes.byref(bw), ctypes.byref(depth)):
            return (0, 0)
        return (w.value, h.value)

    # نافذة التطبيق 1279x799 فعليًا في Xvfb (مقاس) لا
    # 1280x800 حرفيًا؛ أكبر نافذة هي الهدف.
    target, best = None, 0
    stack = children(root)
    seen = 0
    while stack and seen < 200:
        win = stack.pop()
        seen += 1
        w, h = geometry(win)
        if w * h > best and w >= 1000 and h >= 600:
            target, best = win, w * h
        stack.extend(children(win))
    if target is None:
        return False
    wm_protocols = x11.XInternAtom(dpy, b"WM_PROTOCOLS", False)
    wm_delete_atom = x11.XInternAtom(dpy, b"WM_DELETE_WINDOW", False)

    class XClientMessage(ctypes.Structure):
        _fields_ = [("type", ctypes.c_int), ("serial", ctypes.c_ulong),
                    ("send_event", ctypes.c_int),
                    ("display", ctypes.c_void_p),
                    ("window", ctypes.c_ulong),
                    ("message_type", ctypes.c_ulong),
                    ("format", ctypes.c_int),
                    ("data", ctypes.c_long * 5)]

    ev = XClientMessage()
    ev.type = 33  # ClientMessage
    ev.window = target
    ev.message_type = wm_protocols
    ev.format = 32
    ev.data[0] = wm_delete_atom
    ev.data[1] = 0  # CurrentTime
    x11.XSendEvent(dpy, ctypes.c_ulong(target), False, 0,
                   ctypes.byref(ev))
    x11.XFlush(dpy)
    return True


def main():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = "http://127.0.0.1:%d" % port
    display = ":%d" % (120 + (os.getpid() % 40))
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    checks = []

    def check(name, ok, detail=""):
        checks.append((name, bool(ok)))
        print("%s %s %s" % ("PASS" if ok else "FAIL", name, detail),
              flush=True)

    try:
        # 1) تعليق ثم استئناف ثم رجوع/تقدم مضيف.
        profile = fresh_profile("suspend")
        actions = [
            "--actions-after=7|scroll|400",
            "--actions-after=10|navigate|" + base + "/page2",
            "--actions-after=17|scroll|600",
            "--actions-after=20|navigate|" + base + "/page3",
            "--actions-after=27|scroll|1200",
            "--actions-after=31|extract-scroll|",
            "--actions-after=34|activate|1",
            # تعليق خمول 3 ثوانٍ يدمر متصفح التبويب 0.
            "--actions-after=46|activate|0",
            "--actions-after=54|extract-scroll|",
            "--actions-after=57|back|",
            "--actions-after=65|extract-scroll|",
            "--actions-after=68|forward|",
            "--actions-after=76|extract-scroll|",
        ]
        code, out = run_host(
            display, profile,
            ["--no-restore", "--tabs=2", "--url=" + base + "/page1",
             "--suspend-idle-seconds=3"] + actions, hold=84)
        states = scroll_states(out)
        print("suspend states:", states, flush=True)
        check("suspend: tab suspended with nav stack",
              "TAB_SUSPENDED" in out and "entries=3" in out)
        check("suspend: browser destroyed on suspend",
              "BROWSER_CLOSED" in out)
        # تسلسل صارم: قبل التعليق، بعد الاستئناف، بعد
        # الرجوع، بعد التقدم — لا مطابقة أي حالة.
        seq = [("/page3", 1200), ("/page3", 1200),
               ("/page2", 600), ("/page3", 1200)]
        check("resume: back to page3 scroll 1200",
              len(states) >= 2 and states[1][1] == "/page3"
              and abs(states[1][0] - 1200) <= 60, str(states))
        check("host back: page2 scroll 600",
              "TABSTATE_HOST_BACK" in out and len(states) >= 3
              and states[2][1] == "/page2"
              and abs(states[2][0] - 600) <= 60, str(states))
        check("host forward: page3 scroll 1200 again",
              "TABSTATE_HOST_FORWARD" in out and len(states) >= 4
              and states[3][1] == "/page3"
              and abs(states[3][0] - 1200) <= 60, str(states))
        session = ""
        try:
            with open(os.path.join(profile, "session.txt")) as f:
                session = f.read()
        except Exception:
            pass
        check("session v2 carries nav entries",
              session.startswith("onyx-session-v2")
              and session.count("\nnave\t") >= 3
              and "/page1" in session and "/page3" in session)
        check("suspend run clean exit",
              code == 0 and "EXIT clean" in out, "code=%s" % code)

        # 2) إعادة تشغيل جلسة بنفس البروفايل.
        profile2 = fresh_profile("restart")
        code_a, out_a = run_host(
            display, profile2,
            ["--no-restore", "--tabs=1", "--url=" + base + "/page1",
             "--actions-after=8|navigate|" + base + "/page2",
             "--actions-after=15|scroll|900",
             "--actions-after=19|extract-scroll|"],
            hold=26)
        code_b, out_b = run_host(
            display, profile2,
            ["--actions-after=10|extract-scroll|",
             "--actions-after=13|back|",
             "--actions-after=21|extract-scroll|",
             "--actions-after=24|forward|",
             "--actions-after=32|extract-scroll|"],
            hold=40)
        states_b = scroll_states(out_b)
        print("restart states:", states_b, flush=True)
        check("restart: session restored with nav state",
              "SESSION_RESTORED" in out_b and "TABSTATE_RESTORED" in out_b)
        check("restart: page2 scroll 900 restored",
              len(states_b) >= 1 and states_b[0][1] == "/page2"
              and abs(states_b[0][0] - 900) <= 60, str(states_b))
        check("restart: host back to page1, forward to page2/900",
              "TABSTATE_HOST_BACK" in out_b
              and "TABSTATE_HOST_FORWARD" in out_b
              and len(states_b) >= 3
              and states_b[1][1] == "/page1"
              and abs(states_b[1][0]) <= 60
              and states_b[2][1] == "/page2"
              and abs(states_b[2][0] - 900) <= 60,
              str(states_b))
        check("restart runs clean exit",
              code_a == 0 and code_b == 0
              and "EXIT clean" in out_a and "EXIT clean" in out_b)

        # 3) خاصة: ذاكرة فقط، لا حالة على قرص عادية.
        profile3 = fresh_profile("private")
        priv_root = "/tmp/onyx-tabstate-privroot"
        shutil.rmtree(priv_root, ignore_errors=True)
        os.makedirs(priv_root)
        os.chmod(priv_root, 0o700)
        code_p, out_p = run_host(
            display, profile3,
            ["--private", "--tabs=2", "--url=" + base + "/secretpage1",
             "--suspend-idle-seconds=3",
             "--actions-after=8|navigate|" + base + "/secretpage2",
             "--actions-after=15|scroll|800",
             "--actions-after=19|activate|1",
             "--actions-after=30|activate|0",
             "--actions-after=38|extract-scroll|",
             "--actions-after=41|back|",
             "--actions-after=49|extract-scroll|"],
            hold=57,
            extra_env={"ONYX_PRIVATE_TMP_ROOT": priv_root})
        states_p = scroll_states(out_p)
        print("private states:", states_p, flush=True)
        leaked = []
        for root, _dirs, files in os.walk(profile3):
            for name in files:
                try:
                    with open(os.path.join(root, name), "rb") as f:
                        if b"secretpage" in f.read():
                            leaked.append(name)
                except Exception:
                    pass
        check("private: suspend/resume/back in memory",
              "TAB_SUSPENDED" in out_p and "TAB_RESUMED" in out_p
              and "TABSTATE_HOST_BACK" in out_p
              and len(states_p) >= 2
              and states_p[0][1] == "/secretpage2"
              and abs(states_p[0][0] - 800) <= 60
              and states_p[1][1] == "/secretpage1"
              and abs(states_p[1][0]) <= 60,
              str(states_p))
        check("private: no nav state in normal profile",
              not leaked
              and not os.path.exists(os.path.join(profile3, "session.txt")),
              str(leaked))
        check("private: temp dirs removed after close",
              os.listdir(priv_root) == [], str(os.listdir(priv_root)))
        check("private run clean exit",
              code_p == 0 and "EXIT clean" in out_p, "code=%s" % code_p)

        # 4) حدود: قصّ >50، انتهاء، وv1 قديمة.
        profile4 = fresh_profile("limits")
        now = int(time.time())
        lines = ["onyx-session-v2\tclean=1\tactive=0",
                 "%s/page3\tpage3\t0\t0\t0\t\t0\t-1" % base,
                 "nav\t0\t59\t%d" % now]
        for k in range(60):
            url = "%s/page3" % base if k == 59 else "%s/p%d" % (base, k)
            lines.append("nave\t0\t%s\tt%d\t0\t%d\t0" % (url, k, k * 10))
        lines.append("%s/page2\tpage2\t0\t0\t0\t\t0\t-1" % base)
        lines.append("nav\t1\t1\t%d" % (now - 31 * 24 * 3600))
        lines.append("nave\t1\t%s/page1\tpage1\t0\t100\t0" % base)
        lines.append("nave\t1\t%s/page2\tpage2\t0\t200\t0" % base)
        with open(os.path.join(profile4, "session.txt"), "w") as f:
            f.write("\n".join(lines) + "\n")
        code_l, out_l = run_host(display, profile4, [], hold=18)
        check("limits: oversized stack trimmed to 50",
              "TABSTATE_SESSION_TRIMMED" in out_l
              and "entries=50" in out_l)
        check("limits: expired nav detail dropped, tab kept",
              "TABSTATE_SESSION_EXPIRED" in out_l
              and "SESSION_RESTORED" in out_l)
        check("limits run clean exit",
              code_l == 0 and "EXIT clean" in out_l, "code=%s" % code_l)

        profile5 = fresh_profile("v1")
        with open(os.path.join(profile5, "session.txt"), "w") as f:
            f.write("onyx-session-v1\tclean=1\tactive=0\n"
                    "%s/page1\tpage1\t0\t0\t0\t\t0\t-1\n" % base)
        code_v, out_v = run_host(display, profile5, [], hold=14)
        check("v1 session still restores",
              "SESSION_RESTORED" in out_v and code_v == 0
              and "EXIT clean" in out_v, "code=%s" % code_v)
        # 5) TABR-01: userinfo وهمي لا يظهر على القرص.
        profile6 = fresh_profile("userinfo")
        with open(os.path.join(profile6, "session.txt"), "w") as f:
            f.write("onyx-session-v1\tclean=1\tactive=0\n"
                    "http://fakeuser:fakepass123@127.0.0.1:%d/page1"
                    "\tpage1\t0\t0\t0\t\t0\t-1\n"
                    "%s/page2\tpage2\t0\t0\t0\t\t0\t-1\n"
                    % (port, base))
        code_u, out_u = run_host(display, profile6, [], hold=16)
        disk = ""
        for name in ("session.txt", "history.txt"):
            try:
                with open(os.path.join(profile6, name)) as f:
                    disk += f.read()
            except Exception:
                pass
        check("userinfo fake credential not on disk",
              "fakepass123" not in disk and "fakeuser" not in disk
              and "/page1" in disk and code_u == 0,
              disk[:300])
        # 6) TABR-05: saved_at مستقبلي و64KiB عند التحميل.
        profile7 = fresh_profile("future")
        long_url = base + "/" + "x" * 2000
        lines = ["onyx-session-v2\tclean=1\tactive=0",
                 "%s\tlong\t0\t0\t0\t\t0\t-1" % long_url,
                 "nav\t0\t49\t%d" % (now + 10 * 365 * 24 * 3600)]
        for k in range(50):
            url = long_url if k == 49 else base + "/p%d-%s" % (k, "y" * 2000)
            lines.append("nave\t0\t%s\tt%d\t0\t0\t0" % (url, k))
        with open(os.path.join(profile7, "session.txt"), "w") as f:
            f.write("\n".join(lines) + "\n")
        code_f, out_f = run_host(display, profile7, [], hold=16)
        check("future saved_at nav detail expired, tab kept",
              "TABSTATE_SESSION_EXPIRED" in out_f
              and "SESSION_RESTORED" in out_f and code_f == 0,
              out_f[-300:].replace("\n", " "))
        profile8 = fresh_profile("bigload")
        lines[2] = "nav\t0\t49\t%d" % now
        with open(os.path.join(profile8, "session.txt"), "w") as f:
            f.write("\n".join(lines) + "\n")
        code_g, out_g = run_host(display, profile8, [], hold=16)
        m = re.search(r"TABSTATE_RESTORED entries=(\d+)", out_g)
        check("64KiB enforced at load (entries trimmed)",
              "TABSTATE_SESSION_TRIMMED" in out_g and m
              and int(m.group(1)) < 50 and code_g == 0,
              "entries=%s" % (m.group(1) if m else None))
        # 7) CORE-GAPS TABR-06: POST في السجل + رابط مكرر.
        # سجل: dup(100) -> postpage(POST) -> mid(300) ->
        # dup(900) الحالي. رجوع: mid، رجوع: يتخطى POST إلى
        # dup بتمرير 100 (لا 900)، تقدم: يتخطى POST إلى
        # mid، تقدم: dup بتمرير 900 (الأقرب للحالي).
        profile9 = fresh_profile("tabr06")
        lines = ["onyx-session-v2\tclean=1\tactive=0",
                 "%s/dup\tdup\t0\t0\t0\t\t0\t-1" % base,
                 "nav\t0\t3\t%d" % now,
                 "nave\t0\t%s/dup\tdup\t0\t100\t0" % base,
                 "nave\t0\t%s/postpage\tpostpage\t0\t0\t1" % base,
                 "nave\t0\t%s/mid\tmid\t0\t300\t0" % base,
                 "nave\t0\t%s/dup\tdup\t0\t900\t0" % base]
        with open(os.path.join(profile9, "session.txt"), "w") as f:
            f.write("\n".join(lines) + "\n")
        code_9, out_9 = run_host(
            display, profile9,
            ["--actions-after=10|extract-scroll|",
             "--actions-after=14|back|",
             "--actions-after=22|extract-scroll|",
             "--actions-after=26|back|",
             "--actions-after=34|extract-scroll|",
             "--actions-after=38|forward|",
             "--actions-after=46|extract-scroll|",
             "--actions-after=50|forward|",
             "--actions-after=58|extract-scroll|"],
            hold=66)
        states_9 = scroll_states(out_9)
        print("tabr06 states:", states_9, flush=True)
        seq9 = [("/dup", 900), ("/mid", 300), ("/dup", 100),
                ("/mid", 300), ("/dup", 900)]
        check("tabr06: host back/forward skips POST, nearest dup",
              len(states_9) >= 5
              and all(states_9[i][1] == seq9[i][0]
                      and abs(states_9[i][0] - seq9[i][1]) <= 60
                      for i in range(5))
              and "TABSTATE_HOST_BACK_SKIPPED_POST" in out_9
              and "TABSTATE_HOST_FORWARD_SKIPPED_POST" in out_9
              and code_9 == 0 and "EXIT clean" in out_9,
              str(states_9))

        # 8) CORE-GAPS TABR-08: قصّ حي عند 50 أثناء تنقّل
        # فعلي (لا جلسة مصنوعة): 55 تنقّلًا كل ثانيتين.
        profile10 = fresh_profile("tabr08")
        actions10 = ["--actions-after=%d|navigate|%s/p%d"
                     % (6 + 2 * k, base, k) for k in range(1, 55)]
        actions10 += ["--actions-after=122|back|",
                      "--actions-after=130|extract-scroll|"]
        code_10, out_10 = run_host(
            display, profile10,
            ["--no-restore", "--tabs=1", "--url=" + base + "/p0"]
            + actions10, hold=138)
        captured = [int(m.group(1)) for m in re.finditer(
            r"TABSTATE_CAPTURED tab=0 entries=(\d+)", out_10)]
        states_10 = scroll_states(out_10)
        sess10 = ""
        try:
            with open(os.path.join(profile10, "session.txt")) as f:
                sess10 = f.read()
        except Exception:
            pass
        print("tabr08 captured max:", max(captured or [0]),
              "states:", states_10, flush=True)
        check("tabr08: live nav mirror capped at 50, back ok",
              captured and max(captured) == 50
              and sess10.count("\nnave\t") == 50
              and "/p54" in sess10 and "/p0" not in sess10
              and states_10 and states_10[-1][1] == "/p53"
              and code_10 == 0 and "EXIT clean" in out_10,
              "max=%s nave=%d states=%s"
              % (max(captured or [0]), sess10.count("\nnave\t"),
                 states_10))

        # 9) CORE-GAPS TABR-09: WM_DELETE حقيقي عبر X11.
        profile11 = fresh_profile("tabr09")
        env11 = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1",
                     DISPLAY=display)
        proc11 = subprocess.Popen(
            [BIN, "--width=1280", "--height=800",
             "--profile-dir=" + profile11, "--lang=en",
             "--hold-seconds=180", "--no-restore", "--tabs=1",
             "--url=" + base + "/wmpage"],
            cwd=RUN, env=env11, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)
        time.sleep(14)
        sent11 = wm_delete(display)
        try:
            out_11, _ = proc11.communicate(timeout=45)
            exited_early = True
        except subprocess.TimeoutExpired:
            proc11.kill()
            out_11, _ = proc11.communicate()
            exited_early = False
        sess11 = ""
        try:
            with open(os.path.join(profile11, "session.txt")) as f:
                sess11 = f.read()
        except Exception:
            pass
        check("tabr09: WM close saves session, clean early exit",
              sent11 and exited_early and proc11.returncode == 0
              and "WINDOW_CLOSE_VIA_WM" in out_11
              and "EXIT clean" in out_11 and "/wmpage" in sess11,
              "sent=%s early=%s rc=%s sess=%s"
              % (sent11, exited_early, proc11.returncode,
                 sess11[:160]))
    finally:
        xvfb.terminate()
        server.shutdown()
    failed = [n for n, ok in checks if not ok]
    print("TABSTATE %d PASS / %d FAIL" % (len(checks) - len(failed),
                                          len(failed)))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
