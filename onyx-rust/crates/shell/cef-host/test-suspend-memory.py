#!/usr/bin/env python3
"""HARD-01: تعليق التبويبات يدمر المتصفح ويحرر عملية العرض.

منهج مقترن قابل للتكرار (Linux/Xvfb/CEF محلي فقط):
- جولات مدوَّرة: N تبويبًا ثقيلًا (مصفوفة محتجزة لكل
  تبويب، أصل loopback مختلف لكل تبويب) بلا تعليق، ثم
  نفسها بتعليق الخاملة، أو العكس بالتناوب.
- لا عيّنة قبل LOAD_END للكل، وفي التعليق قبل تعليق
  كل غير النشطة ووصول BROWSER_CLOSED لها قبل أي
  WINDOW_DESTROYED (هذا هو عيب HARD-01 الأصلي: كان
  الإغلاق يصل عند هدم النافذة فقط).
- PSS/عدد عمليات شجرة كاملة من /proc/*/smaps_rollup،
  وسيط 3 عيّنات متباعدة بعد الاستقرار.
- استئناف تبويب معلَّق بالتفعيل وإعادة تحميله، وجلسة
  محفوظة بعلامات تعليق، وخروج نظيف بلا انهيار.
- CORE-GAPS: لوحة التنزيلات تُفتح فعليًا (فعل اختبار
  بنفس مسار زر التولبار) في كل جولة، وهوية chrome-aux
  (AUX_RENDERER pid+start) تُطابق /proc وتُستبعد من
  الثقيل بهويتها وحدها؛ مجهول يبقى محسوبًا ويُحمِّر.
- حماية النموذج/الصوت من التعليق مثبتة في
  test-hardening.py/test-closure.py ولا تُعاد هنا.
- SUSPENDMEM: عارض الكروم HTML يُميَّز بهوية موثوقة لا
  بحجمه: المضيف يزرع نوع المتصفح في extra_info عند
  الإنشاء، وكود العارض الأصلي يبلّغ pid+زمن بدئه،
  والمضيف لا يقبل هوية كروم إلا من متصفح الكروم نفسه
  (CHROME_RENDERER) وهوية تبويب إلا عبر عميل التبويبات
  (TAB_RENDERER). المجس يطابق (pid,start) مع /proc حرفيًا،
  ويشترط: هوية كروم واحدة حاضرة في كل عيّنة ومنفصلة عن
  كل هويات التبويبات، وهويات المعلَّقة غائبة من الشجرة
  في كل عيّنة، والثقيل الباقي بعد التعليق هو عارض
  التبويب النشط وحده بالهوية، وبلا تعليق التبويبات
  الخمسة كلها بالهوية. عتبة الثقيل (MB*0.8) وتأكيد
  <=1/>=TABS كما هما بلا تخفيف؛ PSS الكلي يشمل عارض
  الكروم كما كان ويُطبع PSS الكروم وحده للشفافية.

لا ادعاء أسرع/أخف جنب Brave؛ أرقام محلية بحملها.
البيئة: ONYX_BIN أو ONYX_STAGE7_BIN، ONYX_SUSPEND_ROUNDS
(افتراضي 2)، ONYX_SUSPEND_TABS (5)، ONYX_SUSPEND_MB (48).
"""
import http.server
import json
import os
import re
import shutil
import statistics
import subprocess
import tempfile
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
ROUNDS = int(os.environ.get("ONYX_SUSPEND_ROUNDS", "2"))
TABS = int(os.environ.get("ONYX_SUSPEND_TABS", "5"))
MB = int(os.environ.get("ONYX_SUSPEND_MB", "48"))
# IMMRRRRRR-01: النتائج خدش معزول افتراضيًا لا
# فوق ملفات الشجرة/البصمة؛ ONYX_RESULTS_OUT
# الصريح وحده يغيّر الوجهة.
RESULTS = os.environ.get("ONYX_RESULTS_OUT") or os.path.join(
    tempfile.gettempdir(), "onyx-probe-results",
    "suspend-memory-results.json")

HEAVY = ("<!doctype html><html><head><meta charset=utf-8>"
         "<title>heavy</title></head><body><h1>heavy</h1><script>"
         "window.keep=new Float64Array(%d*1024*1024/8);"
         "for(let i=0;i<window.keep.length;i+=512)window.keep[i]=i;"
         "</script></body></html>" % MB).encode()


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(HEAVY)))
        self.end_headers()
        self.wfile.write(HEAVY)


def tree_memory(root_pid, chrome_ids=(), tab_ids=None,
                suspended_browsers=(), aux_ids=(), ext_ids=()):
    tab_ids = tab_ids or {}
    children = {}
    for name in os.listdir("/proc"):
        if not name.isdigit():
            continue
        try:
            with open("/proc/%s/stat" % name, "rb") as f:
                parts = f.read().rsplit(b")", 1)[-1].split()
            children.setdefault(int(parts[1]), []).append(int(name))
        except Exception:
            continue
    stack, pids = [root_pid], []
    parent = {}
    while stack:
        pid = stack.pop()
        pids.append(pid)
        for child in children.get(pid, []):
            parent[child] = pid
            stack.append(child)
    procs = []
    starts = {}
    for pid in pids:
        try:
            with open("/proc/%d/stat" % pid, "rb") as f:
                parts = f.read().rsplit(b")", 1)[-1].split()
            starts[pid] = int(parts[19])  # starttime حقل 22
        except Exception:
            starts[pid] = -1
        pss = 0
        try:
            with open("/proc/%d/smaps_rollup" % pid) as f:
                for line in f:
                    if line.startswith("Pss:"):
                        pss = int(line.split()[1])
        except Exception:
            continue
        if not pss:
            continue
        # REDS-03/REDSR-05: نوع العملية من cmdline حيث
        # يظهر، والأبوة تميّز ما لا يميّزه cmdline:
        # العارضون المتفرعون من zygote يبقى cmdline لهم
        # zygote وأبوهم zygote، والزايجوت نفسه أبوه
        # المتصفح؛ خدمة الشبكة utility صراحة، و
        # gpu-process عملية رسوم لا عارض تبويب فلا تُحسب
        # عارضًا ثقيلًا (كانت قد تُحمِّر كذبًا)، وجذر
        # الشجرة هو عملية المتصفح نفسها. الاستبعاد
        # تعريف أدق: تأكيدا العارضين (<=1 معلَّقًا و
        # >=TABS بلا تعليق) كما هما بلا تخفيف.
        kind = "browser" if pid == root_pid else "zygote-child"
        try:
            with open("/proc/%d/cmdline" % pid, "rb") as f:
                cmd = f.read().decode("utf-8", "replace")
            m = re.search(r"--type=([a-z-]+)", cmd)
            if m and pid != root_pid:
                kind = m.group(1)
                if kind == "zygote":
                    kind = ("renderer" if parent.get(pid) != root_pid
                            else "zygote")
        except Exception:
            pass
        ident = (pid, starts[pid])
        tab_browsers = sorted(b for b, ids in tab_ids.items()
                              if ident in ids)
        if ident in set(ext_ids):
            kind = "extensions-renderer"
        elif ident in set(aux_ids):
            kind = "chrome-aux-renderer"
        elif ident in set(chrome_ids):
            kind = "chrome-renderer"
        elif tab_browsers:
            kind = "tab-renderer"
        procs.append((round(pss / 1024, 1), pid, kind,
                      starts[pid], tab_browsers))
    procs.sort(reverse=True)
    sizes = [p for p, _, _, _, _ in procs]
    chrome_set = set(chrome_ids)
    aux_set = set(aux_ids)
    ext_set = set(ext_ids)
    present = {(pid, st) for _, pid, _, st, _ in procs}
    heavy = [(p, pid, k, st, tb) for p, pid, k, st, tb in procs
             if p >= MB * 0.8]
    return {"pss_mb": round(sum(sizes), 1), "processes": len(procs),
            # عمليات عارض ثقيلة بحجم مصفوفة التبويب
            # تقريبًا، مستبعدًا عملية المتصفح وخدمة
            # الشبكة (utility) اللتين ليستا عارضي
            # تبويبات: على بصمة TABR عبرت الشبكة عتبة
            # 38.4MB بهامش 0.1-0.5MB (38.5-38.9) فحُسبت
            # «عارضًا ثقيلًا» ثالثًا رغم هدم المعلَّقة
            # الأربعة وتحرير 226.9MB. الاستبعاد تعريف
            # أدق لا تخفيف: تأكيد التعليق صار عارضًا
            # ثقيلًا واحدًا على الأكثر (النشط) بدل
            # عمليتين شاملتين المتصفح، وبلا تعليق
            # TABS عارضين ثقيلين بدل TABS-1.
            # SUSPENDMEM: الثقيل المحسوب يستبعد هوية كروم
            # مثبتة (pid+start) وحدها فوق الاستبعادات
            # النوعية السابقة؛ أي ثقيل مجهول الهوية يبقى
            # محسوبًا فيُحمِّر (فشل مغلق).
            "heavy_processes": sum(
                1 for p, pid, k, st, _ in procs
                if p >= MB * 0.8
                and (pid, st) not in chrome_set
                and (pid, st) not in aux_set
                and (pid, st) not in ext_set
                and k not in ("browser", "utility", "gpu-process",
                              "zygote")),
            "heavy_all_processes": sum(
                1 for p in sizes if p >= MB * 0.8),
            "chrome_processes": sum(
                1 for _, pid, _, st, _ in procs
                if (pid, st) in chrome_set),
            "chrome_pss_mb": round(sum(
                p for p, pid, _, st, _ in procs
                if (pid, st) in chrome_set), 1),
            "aux_processes": sum(
                1 for _, pid, _, st, _ in procs
                if (pid, st) in aux_set),
            "aux_pss_mb": round(sum(
                p for p, pid, _, st, _ in procs
                if (pid, st) in aux_set), 1),
            "ext_processes": sum(
                1 for _, pid, _, st, _ in procs
                if (pid, st) in ext_set),
            "ext_pss_mb": round(sum(
                p for p, pid, _, st, _ in procs
                if (pid, st) in ext_set), 1),
            "ext_heavy": sum(
                1 for p, pid, k, st, _ in heavy
                if (pid, st) in ext_set),
            "aux_heavy": sum(
                1 for p, pid, k, st, _ in heavy
                if (pid, st) in aux_set),
            "chrome_heavy": sum(
                1 for p, pid, _, st, _ in heavy
                if (pid, st) in chrome_set),
            "heavy_tab_browsers": sorted({
                b for _, _, _, _, tb in heavy for b in tb}),
            "heavy_unknown_processes": sum(
                1 for p, pid, k, st, tb in heavy
                if (pid, st) not in chrome_set
                and (pid, st) not in aux_set
                and (pid, st) not in ext_set and not tb
                and k not in ("browser", "utility", "gpu-process",
                              "zygote")),
            "suspended_identities_present": sum(
                1 for b in suspended_browsers
                for ident in tab_ids.get(b, ()) if ident in present),
            "top_pss_mb": sizes[:8],
            "top_processes": [
                {"pss_mb": p, "pid": pid, "kind": k, "start": st,
                 "tab_browsers": tb}
                for p, pid, k, st, tb in procs[:8]]}


def run_once(display, port, suspend, tag):
    profile = "/tmp/onyx-suspend-memory-" + tag
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=en\n")
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    # تفعيل متأخر لتبويب معلَّق (استئناف) في جولة التعليق
    # فقط؛ توقيت سخي لأن الحمل المشترك يبطئ التحميل.
    activate = ["--activate-after=100:1"] if suspend else []
    # CORE-GAPS: فتح لوحة التنزيلات دوريًا (تُغلق ذاتيًا
    # بعد ~6ث) حتى تقع العيّنات وهي مفتوحة فعلًا؛ الفعل
    # لا يفتح إن كانت مفتوحة فلا تبديل إغلاق.
    panel = ["--actions-after=%d|downloads-panel|" % t
             for t in range(14, 110, 8)]
    hold = 125 if suspend else 75
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800",
         "--profile-dir=" + profile, "--lang=en",
         "--hold-seconds=%d" % hold, "--no-restore",
         "--tabs=%d" % TABS,
         "--url-template=http://127.0.0.{i1}:%d/heavy?i={i}" % port,
         "--suspend-idle-seconds=%d" % (3 if suspend else 99999)]
        + activate + panel,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    t0 = time.time()
    lines = []

    def reader():
        for line in proc.stdout:
            lines.append((round(time.time() - t0, 2), line.rstrip()))

    threading.Thread(target=reader, daemon=True).start()

    def count(text):
        return sum(1 for _, l in lines if text in l)

    # SUSP-03: عدّ دقيق لا substring (TAB_SUSPENDED لا
    # يبتلع TAB_SUSPENDED_UNMEASURED ولا العكس).
    def count_re(pat):
        return sum(1 for _, l in lines if re.search(pat, l))

    def first_at(text):
        for at, l in lines:
            if text in l:
                return at
        return None

    def identities():
        # SUSPENDMEM: هويات من سجل المضيف وحده حتى الآن.
        chrome, tabs, chrome_browser = set(), {}, None
        aux = set()  # SUSPMR-04: لوحة تنزيلات بهوية مثبتة
        ext = set()  # EXT-TITLE: نافذة إضافات أصلية بهوية مثبتة
        suspended_browsers, active_browser = [], None
        for _, l in list(lines):
            m = re.search(r"CHROME_UI embedded=.* browser=(\d+)", l)
            if m:
                chrome_browser = int(m.group(1))
            m = re.search(r"CHROME_RENDERER pid=(\d+) start=(-?\d+)"
                          r" browser=(\d+)", l)
            if m:
                chrome.add((int(m.group(1)), int(m.group(2))))
                if chrome_browser is None:
                    chrome_browser = int(m.group(3))
                elif chrome_browser != int(m.group(3)):
                    chrome.add((-1, -1))  # تعارض: يُفشل فحص الوحدة
            m = re.search(r"AUX_RENDERER pid=(\d+) start=(-?\d+)"
                          r" browser=(\d+)", l)
            if m:
                aux.add((int(m.group(1)), int(m.group(2))))
            m = re.search(r"EXT_RENDERER pid=(\d+) start=(-?\d+)"
                          r" browser=(\d+)", l)
            if m:
                ext.add((int(m.group(1)), int(m.group(2))))
            m = re.search(r"TAB_RENDERER pid=(\d+) start=(-?\d+)"
                          r" browser=(\d+)", l)
            if m:
                tabs.setdefault(int(m.group(3)), set()).add(
                    (int(m.group(1)), int(m.group(2))))
            m = re.search(r"TAB_SUSPENDED index=\d+ browser=(\d+)", l)
            if m:
                suspended_browsers.append(int(m.group(1)))
            m = re.search(r"LOAD_END tab=0 browser=(\d+)", l)
            if m:
                active_browser = int(m.group(1))
        return chrome, tabs, chrome_browser, suspended_browsers, \
            active_browser, aux, ext

    expect_suspended = TABS - 1 if suspend else 0
    deadline = time.time() + 150
    while time.time() < deadline:
        chrome_ids, tab_ids, _, _, _, _, _ = identities()
        if (count("LOAD_END") >= TABS
                and count_re(r"TAB_SUSPENDED(?:_UNMEASURED)? index=") >= expect_suspended
                and (not suspend
                     or count("BROWSER_CLOSED") >= expect_suspended)
                and len(chrome_ids) == 1
                and len(tab_ids) >= TABS):
            break
        if proc.poll() is not None:
            break
        time.sleep(0.5)
    ready_s = round(time.time() - t0, 2)
    # CORE-GAPS: انتظر هوية aux حية (لوحة مفتوحة فعلًا)
    # قبل العيّنات، بمهلة صريحة؛ غيابها يُحمِّر الفحص.
    # لا تكفي هوية aux تاريخية: قد تكون اللوحة أُغلقت
    # وعملية العرض انتهت قبل العيّنات. انتظر هوية جديدة
    # بعد الجاهزية، ثم عيّن فورًا داخل عمر اللوحة (~6ث)؛
    # غياب هوية جديدة خلال المهلة يُحمِّر الفحص كما هو.
    aux_baseline = set(identities()[5])
    aux_deadline = time.time() + 40
    while time.time() < aux_deadline and proc.poll() is None:
        if identities()[5] - aux_baseline:
            break
        time.sleep(0.2)
    aux_ready_s = round(time.time() - t0, 2)
    # استقرار: 3 عيّنات متقاربة بعد فتح جديد مباشرة،
    # والوسيط هو المعتمد؛ لا تخفيف لشرط حضور aux في كل عيّنة.
    samples = []
    for sample_index in range(3):
        time.sleep(0.3 if sample_index == 0 else 0.8)
        if proc.poll() is not None:
            break
        chrome_ids, tab_ids, _, susp_b, _, aux_ids, ext_ids = identities()
        samples.append(tree_memory(proc.pid, chrome_ids, tab_ids,
                                   susp_b, aux_ids, ext_ids))
    # انتظار الاستئناف والخروج النظيف في جولة التعليق.
    exit_deadline = time.time() + hold + 60
    while proc.poll() is None and time.time() < exit_deadline:
        time.sleep(1)
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except Exception:
            proc.kill()
    session = ""
    try:
        with open(os.path.join(profile, "session.txt")) as f:
            session = f.read()
    except Exception:
        pass
    out = "\n".join(l for _, l in lines)
    result = {
        "tag": tag, "suspend": suspend, "ready_s": ready_s,
        "load_end": count("LOAD_END"),
        "tab_suspended": count_re(r"TAB_SUSPENDED index="),
        "tab_suspended_unmeasured": count_re(
            r"TAB_SUSPENDED_UNMEASURED index="),
        "browser_closed": count("BROWSER_CLOSED"),
        "browser_doclose": count("BROWSER_DOCLOSE"),
        "tab_resumed": count("TAB_RESUMED"),
        "first_suspended_at": first_at("TAB_SUSPENDED"),
        "first_browser_closed_at": first_at("BROWSER_CLOSED"),
        "browser_closed_before_window": sum(
            1 for at, l in lines if "BROWSER_CLOSED" in l and
            (first_at("WINDOW_DESTROYED") is None or
             at < first_at("WINDOW_DESTROYED"))),
        "window_destroyed_at": first_at("WINDOW_DESTROYED"),
        "exit_code": proc.returncode,
        "clean_exit": "EXIT clean" in out,
        "crash_markers": sum(out.count(m) for m in
                             ("SIGSEGV", "SIGABRT", "FATAL")),
        "session_suspended_marks": sum(
            1 for l in session.splitlines()
            if "\t" in l and not l.startswith(("onyx-session", "nav\t",
                                                "nave\t"))
            and len(l.split("\t")) >= 4
            and l.split("\t")[3] == "1"),
        "loadavg1": round(os.getloadavg()[0], 2),
        "aux_ready_s": aux_ready_s,
        "download_panel_open": count("DOWNLOAD_PANEL open"),
        "samples": samples,
        "chrome_renderer_reports": count_re(r"CHROME_RENDERER pid="),
        "chrome_renderer_rejected": count("CHROME_RENDERER_REJECTED"),
        "renderer_identity_rejected": count(
            "RENDERER_IDENTITY_REJECTED"),
        "rejected_lines": [l for l in out.splitlines()
                           if "REJECTED" in l][:10],
    }
    chrome_ids, tab_ids, chrome_browser, susp_b, active_b, \
        aux_ids, ext_ids = identities()
    result["aux_identities"] = sorted(map(list, aux_ids))
    result["ext_identities"] = sorted(map(list, ext_ids))
    result["ext_renderer_rejected"] = count("EXT_RENDERER_REJECTED")
    result["chrome_identities"] = sorted(map(list, chrome_ids))
    result["chrome_browser"] = chrome_browser
    result["tab_identities"] = {
        str(b): sorted(map(list, ids)) for b, ids in tab_ids.items()}
    result["suspended_browsers"] = susp_b
    result["active_browser"] = active_b
    if samples:
        result["pss_median_mb"] = statistics.median(
            s["pss_mb"] for s in samples)
        result["processes_median"] = statistics.median(
            s["processes"] for s in samples)
        result["heavy_median"] = statistics.median(
            s["heavy_processes"] for s in samples)
    print(json.dumps(result, ensure_ascii=False), flush=True)
    return result


def main():
    server = http.server.ThreadingHTTPServer(("0.0.0.0", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (90 + (os.getpid() % 60))
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    runs = []
    try:
        for r in range(ROUNDS):
            # تدوير الترتيب ضد انحراف حمل الجهاز.
            order = [False, True] if r % 2 == 0 else [True, False]
            for suspend in order:
                runs.append(run_once(
                    display, port, suspend,
                    "r%d-%s" % (r, "suspend" if suspend else "plain")))
    finally:
        xvfb.terminate()
        server.shutdown()
    plain = [x for x in runs if not x["suspend"]]
    susp = [x for x in runs if x["suspend"]]
    checks = []

    def check(name, ok, detail=""):
        checks.append({"name": name, "ok": bool(ok), "detail": detail})
        print("%s %s %s" % ("PASS" if ok else "FAIL", name, detail))

    check("all tabs loaded every run",
          all(x["load_end"] >= TABS for x in runs),
          str([x["load_end"] for x in runs]))
    check("inactive tabs suspended every suspend run",
          all(x["tab_suspended"] >= TABS - 1 for x in susp),
          str([x["tab_suspended"] for x in susp]))
    check("suspended browsers closed before window destroyed",
          all(x["browser_closed_before_window"] >= TABS - 1
              and x["first_browser_closed_at"] is not None
              and (x["window_destroyed_at"] is None
                   or x["first_browser_closed_at"]
                   < x["window_destroyed_at"]) for x in susp),
          str([(x["browser_closed"], x["first_browser_closed_at"],
                x["window_destroyed_at"]) for x in susp]))
    check("no tab suspended in plain runs",
          all(x["tab_suspended"] == 0 for x in plain))
    check("suspended tab resumed on activate",
          all(x["tab_resumed"] >= 1 for x in susp),
          str([x["tab_resumed"] for x in susp]))
    check("session keeps suspended marks",
          all(x["session_suspended_marks"] >= 1 for x in susp),
          str([x["session_suspended_marks"] for x in susp]))
    check("clean exit, no crash markers",
          all(x["clean_exit"] and x["crash_markers"] == 0
              and x["exit_code"] == 0 for x in runs),
          str([(x["exit_code"], x["crash_markers"]) for x in runs]))
    if plain and susp and all("pss_median_mb" in x for x in runs):
        plain_pss = statistics.median(x["pss_median_mb"] for x in plain)
        susp_pss = statistics.median(x["pss_median_mb"] for x in susp)
        plain_proc = statistics.median(
            x["processes_median"] for x in plain)
        susp_proc = statistics.median(
            x["processes_median"] for x in susp)
        plain_heavy = statistics.median(x["heavy_median"] for x in plain)
        susp_heavy = statistics.median(x["heavy_median"] for x in susp)
        # عتبة محافظة: نصف مصفوفات المعلَّقة على الأقل
        # (تسمح بعملية عارض احتياطية spare تبقيها Chromium).
        threshold = (TABS - 1) * MB * 0.5
        check("suspend frees measured PSS",
              plain_pss - susp_pss >= threshold,
              "plain=%.1f suspend=%.1f drop=%.1f threshold=%.1f"
              % (plain_pss, susp_pss, plain_pss - susp_pss, threshold))
        check("suspend drops processes",
              susp_proc < plain_proc,
              "plain=%s suspend=%s" % (plain_proc, susp_proc))
        check("heavy renderer processes gone after suspend",
              susp_heavy <= 1 and plain_heavy >= TABS,
              "plain=%s suspend=%s (renderer-only count, "
              "browser/utility/gpu/zygote/chrome-identity excluded)"
              % (plain_heavy, susp_heavy))
        # SUSPENDMEM: إثبات أن الباقي ليس تبويبًا معلقًا
        # بالهوية لا بالحجم: كروم واحد حاضر كل عيّنة
        # ومنفصل عن التبويبات، والمعلَّقة غائبة كل عيّنة،
        # والثقيل التبويبي هو النشط وحده (تعليق) أو
        # الخمسة كلهم (بلا تعليق)، وصفر ثقيل مجهول.
        def chrome_ok(x):
            chrome = {tuple(i) for i in x["chrome_identities"]}
            tabs = {tuple(i) for ids in x["tab_identities"].values()
                    for i in ids}
            return (len(chrome) == 1 and not (chrome & tabs)
                    and x["chrome_renderer_rejected"] == 0
                    and x["renderer_identity_rejected"] == 0
                    and all(s["chrome_processes"] == 1
                            for s in x["samples"]))
        check("chrome renderer identity proven every run",
              all(chrome_ok(x) for x in runs),
              str([(x["chrome_identities"], x["chrome_browser"],
                    [s["chrome_pss_mb"] for s in x["samples"]],
                    [s["chrome_heavy"] for s in x["samples"]])
                   for x in runs]))
        def aux_ok(x):
            aux = {tuple(i) for i in x["aux_identities"]}
            chrome = {tuple(i) for i in x["chrome_identities"]}
            tabs = {tuple(i) for ids in x["tab_identities"].values()
                    for i in ids}
            return (len(aux) >= x["download_panel_open"] >= 1
                    and not (aux & chrome)
                    and not (aux & tabs)
                    and x["chrome_renderer_rejected"] == 0
                    and x["renderer_identity_rejected"] == 0
                    and all(s["aux_processes"] >= 1
                            for s in x["samples"]))
        check("chrome-aux downloads panel identity live every run",
              all(aux_ok(x) for x in runs),
              str([(x["aux_identities"], x["download_panel_open"],
                    [s["aux_pss_mb"] for s in x["samples"]],
                    [s["aux_processes"] for s in x["samples"]])
                   for x in runs]))
        def ext_ok(x):
            ext = {tuple(i) for i in x["ext_identities"]}
            chrome = {tuple(i) for i in x["chrome_identities"]}
            tabs = {tuple(i) for ids in x["tab_identities"].values()
                    for i in ids}
            return (len(ext) == 1 and not (ext & chrome)
                    and not (ext & tabs)
                    and x["ext_renderer_rejected"] == 0
                    and all(s["ext_processes"] == 1
                            for s in x["samples"]))
        check("extensions native window renderer identity proven",
              all(ext_ok(x) for x in runs),
              str([(x["ext_identities"],
                    [s["ext_pss_mb"] for s in x["samples"]],
                    [s["ext_heavy"] for s in x["samples"]])
                   for x in runs]))
        check("suspended tab renderer identities absent",
              all(s["suspended_identities_present"] == 0
                  for x in susp for s in x["samples"])
              and all(len(x["suspended_browsers"]) >= TABS - 1
                      for x in susp),
              str([(x["suspended_browsers"],
                    [s["suspended_identities_present"]
                     for s in x["samples"]]) for x in susp]))
        check("remaining heavy renderer is active tab only",
              all(s["heavy_tab_browsers"] == [x["active_browser"]]
                  and s["heavy_unknown_processes"] == 0
                  for x in susp for s in x["samples"])
              and all(len(s["heavy_tab_browsers"]) >= TABS
                      and s["heavy_unknown_processes"] == 0
                      for x in plain for s in x["samples"]),
              str([(x["tag"], x["active_browser"],
                    [s["heavy_tab_browsers"] for s in x["samples"]],
                    [s["heavy_unknown_processes"]
                     for s in x["samples"]]) for x in runs]))
    else:
        check("memory samples present", False, "missing samples")
    summary = {"bin": BIN, "tabs": TABS, "mb_per_tab": MB,
               "rounds": ROUNDS, "runs": runs, "checks": checks}
    os.makedirs(os.path.dirname(os.path.abspath(RESULTS)),
                exist_ok=True)
    with open(RESULTS, "w") as f:
        json.dump(summary, f, ensure_ascii=False, indent=1)
    failed = [c for c in checks if not c["ok"]]
    print("SUSPEND_MEMORY %d PASS / %d FAIL -> %s"
          % (len(checks) - len(failed), len(failed), RESULTS))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
