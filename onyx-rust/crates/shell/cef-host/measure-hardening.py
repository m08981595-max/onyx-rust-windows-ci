#!/usr/bin/env python3
"""منهج قياس ذاكرة/أداء قابل للتكرار محليًا (تصليب ONYX RUST).

تحسينات عن measure-stage6/7 التي لم يتكرر فرقها:
- شجرة عمليات كاملة: PSS وRSS من smaps_rollup لكل أحفاد
  المضيف، مع عدد العمليات وتفصيل أكبرها.
- تشغيلات أكثر (5 جولات افتراضيًا) متناوبة الترتيب بين
  الحالات (ABAB دوّار) حتى يلغي انحراف حمل الجهاز نفسه.
- انتظار هدوء فعلي: لا عينة قبل اكتمال تحميل كل التبويبات
  (LOAD_END لكل تبويب) وتعليق المعلَّقة كلها، ثم عينات PSS
  كل ثانيتين حتى يستقر مدى آخر 3 عينات تحت 2% (حد أدنى
  6 ثوانٍ، أقصى 40)؛ العينة المعتمدة وسيط آخر 3.
- ضبط حمل: تسجيل loadavg وMemAvailable قبل/بعد كل تشغيلة،
  وانتظار انخفاض loadavg1 تحت عتبة قبل كل تشغيلة (بمهلة
  معلنة، وتسجيل إن لم يهدأ بدل إخفائه).
- تبويبات بأصول مختلفة (127.0.0.i) حتى لا تتشارك عملية
  عرض واحدة فتخفي كلفة التبويب، وصفحة ثقيلة تلمس كل
  صفحة ذاكرة في مصفوفة 64MB.
- إحصاء تشتت: وسيط، ربعيات IQR، مدى، وفرق مقترن لكل جولة
  (معلَّقة ناقص بلا تعليق في نفس الجولة) بوسيطه ومداه.
- بدء: WINDOW_SHOWN وأول/آخر LOAD_END.

Linux/Xvfb/رسم برمجي وحمل مشترك: أرقام محلية بصراحة،
لا ادعاء أسرع/أخف ولا قياس جنب Brave ولا بوابة ويندوز.
إن لم يتكرر فرق التعليق يُقال كما هو في النتيجة.
"""
import hashlib
import http.server
import json
import os
import shutil
import statistics
import subprocess
import sys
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
    for _v in ("ONYX_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
HERE = os.path.dirname(os.path.abspath(__file__))
PORT = 0  # عابر: أول خادم يختار والباقي يشاركه
ROUNDS = int(os.environ.get("ONYX_MEASURE_ROUNDS", "5"))
LOAD_WAIT_MAX_S = 45
LOAD_THRESHOLD = float(os.environ.get("ONYX_MEASURE_LOAD_MAX", "2.0"))

HEAVY = (b"<!doctype html><html><head><meta charset=utf-8>"
         b"<title>heavy</title></head><body><h1>heavy</h1><script>"
         b"window.keep=new Float64Array(8*1024*1024);"
         b"for(let i=0;i<window.keep.length;i+=512)window.keep[i]=i;"
         b"var d=document.createElement('div');"
         b"d.textContent='x'.repeat(200000);document.body.appendChild(d);"
         b"</script></body></html>")


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(HEAVY)))
        self.end_headers()
        self.wfile.write(HEAVY)


def tree_memory(root_pid):
    """PSS/RSS شجرة كاملة + تفصيل العمليات من /proc."""
    children = {}
    for name in os.listdir("/proc"):
        if not name.isdigit():
            continue
        try:
            with open("/proc/%s/stat" % name, "rb") as f:
                parts = f.read().rsplit(b")", 1)[-1].split()
            ppid = int(parts[1])
        except Exception:
            continue
        children.setdefault(ppid, []).append(int(name))
    stack, pids = [root_pid], []
    while stack:
        pid = stack.pop()
        pids.append(pid)
        stack.extend(children.get(pid, []))
    procs = []
    for pid in pids:
        pss = rss = 0
        try:
            with open("/proc/%d/smaps_rollup" % pid) as f:
                for line in f:
                    if line.startswith("Pss:"):
                        pss = int(line.split()[1])
                    elif line.startswith("Rss:"):
                        rss = int(line.split()[1])
        except Exception:
            continue
        renderer = False
        ptype = "browser"
        try:
            with open("/proc/%d/cmdline" % pid, "rb") as f:
                cmd = f.read()
            renderer = b"--type=renderer" in cmd
            for arg in cmd.split(b"\0"):
                if arg.startswith(b"--type="):
                    ptype = arg[7:].decode("utf-8", "replace")
        except Exception:
            pass
        if pss or rss:
            procs.append({"pid": pid, "pss_mb": round(pss / 1024, 1),
                          "rss_mb": round(rss / 1024, 1),
                          "type": ptype,
                          "renderer": renderer})
    procs.sort(key=lambda p: -p["pss_mb"])
    return {
        "pss_mb": round(sum(p["pss_mb"] for p in procs), 1),
        "rss_mb": round(sum(p["rss_mb"] for p in procs), 1),
        "processes": len(procs),
        "renderers": sum(1 for p in procs if p["renderer"]),
        # CLOSE-04: صفر عارضين مع عمليات كثيرة كشفٌ فاشل
        # يُعلن غير متاح لا رقمًا يُستشهد به.
        "renderer_detection": (
            "ok" if any(p["renderer"] for p in procs)
            or len(procs) <= 5 else "unavailable"),
        "renderer_pss_mb": round(
            sum(p["pss_mb"] for p in procs if p["renderer"]), 1),
        "top_processes": procs[:6],
    }


def loadavg():
    with open("/proc/loadavg") as f:
        return [float(x) for x in f.read().split()[:3]]


def mem_available_mb():
    with open("/proc/meminfo") as f:
        for line in f:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) // 1024
    return -1


def wait_quiet():
    """انتظار هدوء حمل قبل التشغيلة؛ يُسجل إن لم يهدأ."""
    waited = 0
    while loadavg()[0] > LOAD_THRESHOLD and waited < LOAD_WAIT_MAX_S:
        time.sleep(5)
        waited += 5
    return {"waited_s": waited, "loadavg1": loadavg()[0],
            "quiet": loadavg()[0] <= LOAD_THRESHOLD}


def run_once(display, tabs, suspend_override, tag):
    profile = "/tmp/onyx-hardening-measure-" + tag
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n")
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=profile)
    quiet = wait_quiet()
    mem_before = mem_available_mb()
    t0 = time.time()
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800", "--profile-dir=" + profile,
         "--lang=ar", "--hold-seconds=300", "--no-restore",
         "--tabs=%d" % tabs,
         # أصل مختلف لكل تبويب: 127.0.0.1..127.0.0.N
         "--url-template=http://127.0.0.{i1}:%d/heavy?i={i}" % PORT,
         "--suspend-idle-seconds=%d" % suspend_override],
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    out_lines = []

    def reader():
        for line in proc.stdout:
            out_lines.append((time.time() - t0, line.rstrip()))

    threading.Thread(target=reader, daemon=True).start()

    def count(tag_text):
        return sum(1 for _, l in out_lines if tag_text in l)

    def first_at(tag_text):
        for at, l in out_lines:
            if tag_text in l:
                return round(at, 2)
        return None

    # انتظار اكتمال التحميل والتعليق (لا عينة أثناء تحميل).
    deadline = time.time() + 180
    expect_suspended = tabs - 1 if suspend_override < 9000 else 0
    while time.time() < deadline:
        if count("LOAD_END") >= tabs and count("TAB_SUSPENDED") >= expect_suspended:
            break
        if proc.poll() is not None:
            break
        time.sleep(0.5)
    load_done_s = round(time.time() - t0, 2)

    # انتظار هدوء PSS: عينات كل ثانيتين، استقرار مدى آخر 3 < 2%.
    samples = []
    settle_start = time.time()
    while time.time() - settle_start < 40:
        mem = tree_memory(proc.pid)
        if mem["pss_mb"] > 0:
            samples.append(mem)
        if len(samples) >= 3 and time.time() - settle_start >= 6:
            last = [s["pss_mb"] for s in samples[-3:]]
            # HARD-08: استقرار مطلق 5MB أو 0.5% أيهما أكبر،
            # لا 2% أخشن من الأثر نفسه.
            if max(last) - min(last) <= max(
                    5.0, 0.005 * statistics.median(last)):
                break
        time.sleep(2)
    settle_s = round(time.time() - settle_start, 1)
    last3 = samples[-3:] if samples else []
    result = {
        "tag": tag, "tabs": tabs, "suspend_override_s": suspend_override,
        "quiet_before": quiet,
        "loadavg_after": loadavg(),
        "mem_available_before_mb": mem_before,
        "mem_available_mb": mem_available_mb(),
        "window_shown_s": first_at("WINDOW_SHOWN"),
        "first_load_end_s": first_at("LOAD_END"),
        "all_loaded_and_suspended_s": load_done_s,
        "load_end_count": count("LOAD_END"),
        "suspended_count": count("TAB_SUSPENDED"),
        "settle_s": settle_s,
        "pss_samples_mb": [s["pss_mb"] for s in samples],
        "pss_mb": round(statistics.median([s["pss_mb"] for s in last3]), 1)
        if last3 else None,
        "rss_mb": round(statistics.median([s["rss_mb"] for s in last3]), 1)
        if last3 else None,
        "processes": last3[-1]["processes"] if last3 else 0,
        "renderers": last3[-1]["renderers"] if last3 else 0,
        "renderer_pss_mb": last3[-1]["renderer_pss_mb"] if last3 else 0,
        "top_processes": last3[-1]["top_processes"] if last3 else [],
    }
    proc.terminate()
    try:
        proc.wait(timeout=15)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    shutil.rmtree(profile, ignore_errors=True)
    return result


def stats(values):
    vals = sorted(v for v in values if v is not None)
    if not vals:
        return None
    # CLOSE-04: n<4 لا ربعيات صادقة؛ iqr=None والمدى وحده.
    q = statistics.quantiles(vals, n=4) if len(vals) >= 4 else None
    return {
        "n": len(vals), "raw": vals,
        "median": round(statistics.median(vals), 1),
        "q1": round(q[0], 1) if q else None,
        "q3": round(q[2], 1) if q else None,
        "iqr": round(q[2] - q[0], 1) if q else None,
        "min": vals[0], "max": vals[-1],
        "range": round(vals[-1] - vals[0], 1),
    }


def main():
    global PORT
    servers = []
    for i in range(1, 11):
        srv = http.server.ThreadingHTTPServer(("127.0.0.%d" % i, PORT), Handler)
        PORT = srv.server_address[1]
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        servers.append(srv)
    display = ":%d" % (180 + os.getpid() % 20)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    conditions = [("1-tab", 1, 9999),
                  ("10-tabs-no-suspend", 10, 9999),
                  ("10-tabs-suspended", 10, 3)]
    runs = {name: [] for name, _, _ in conditions}
    try:
        for rnd in range(ROUNDS):
            # تدوير ترتيب الحالات كل جولة ضد انحراف الحمل.
            order = conditions[rnd % 3:] + conditions[:rnd % 3]
            for name, tabs, override in order:
                r = run_once(display, tabs, override, "%s-r%d" % (name, rnd))
                r["round"] = rnd
                runs[name].append(r)
                print(name, "round", rnd, "pss", r["pss_mb"], "rss", r["rss_mb"],
                      "procs", r["processes"], "suspended",
                      r["suspended_count"], "settle", r["settle_s"],
                      "load", r["quiet_before"]["loadavg1"], flush=True)
    finally:
        xvfb.terminate()
        for srv in servers:
            srv.shutdown()

    summary = {}
    for name, _, _ in conditions:
        rs = runs[name]
        summary[name] = {
            "pss_mb": stats([r["pss_mb"] for r in rs]),
            "rss_mb": stats([r["rss_mb"] for r in rs]),
            "window_shown_s": stats([r["window_shown_s"] for r in rs]),
            "first_load_end_s": stats([r["first_load_end_s"] for r in rs]),
            "all_loaded_s": stats([r["all_loaded_and_suspended_s"] for r in rs]),
            "processes": [r["processes"] for r in rs],
            "suspended_counts": [r["suspended_count"] for r in rs],
        }
    paired = []
    for rnd in range(ROUNDS):
        no = next(r for r in runs["10-tabs-no-suspend"] if r["round"] == rnd)
        yes = next(r for r in runs["10-tabs-suspended"] if r["round"] == rnd)
        if no["pss_mb"] and yes["pss_mb"]:
            paired.append(round(yes["pss_mb"] - no["pss_mb"], 1))
    summary["paired_suspend_minus_no_suspend_pss_mb"] = stats(paired)
    med = summary["paired_suspend_minus_no_suspend_pss_mb"]
    # HARD-08: عتبة أثر معلنة: وسيط ≤ ‎-25MB وسالب كل جولة.
    if med and med["max"] < 0 and med["median"] <= -25:
        verdict = "فرق التعليق سالب فوق عتبة 25MB في كل الجولات محليًا"
    elif med and med["min"] > 0:
        verdict = "التعليق أعلى PSS في كل الجولات: لا تحرير ذاكرة مقاس"
    else:
        verdict = "فرق التعليق لا يتكرر باتجاه واحد: لا ادعاء تحرير ذاكرة"
    binary_sha = None
    if os.path.exists(BIN):
        h = hashlib.sha256()
        with open(BIN, "rb") as f:
            for chunk in iter(lambda: f.read(1 << 20), b""):
                h.update(chunk)
        binary_sha = h.hexdigest()
    out = {"method": "measure-hardening.py", "rounds": ROUNDS,
           "binary": BIN, "binary_sha256": binary_sha,
           "effect_threshold_mb": 25,
           "load_threshold": LOAD_THRESHOLD, "verdict": verdict,
           "summary": summary, "runs": runs}
    # IMMRRRRRR-01: النتائج خدش معزول افتراضيًا لا
    # فوق ملفات الشجرة/البصمة؛ ONYX_RESULTS_OUT
    # الصريح وحده يغيّر الوجهة.
    path = os.environ.get("ONYX_RESULTS_OUT") or os.path.join(
        tempfile.gettempdir(), "onyx-probe-results",
        "measure-hardening-results.json")
    os.makedirs(os.path.dirname(os.path.abspath(path)),
                exist_ok=True)
    with open(path, "w") as f:
        json.dump(out, f, indent=1, ensure_ascii=False)
    print(json.dumps({"verdict": verdict, "summary": summary},
                     indent=1, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
