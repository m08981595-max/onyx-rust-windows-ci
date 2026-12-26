#!/usr/bin/env python3
"""اختبار ثبات واستعمال يومي طويل محلي لONYX RUST (CEF/Xvfb).

مواقع اختبار محلية فقط (127.0.0.x لكل تبويب مضيف
loopback مستقل حتى لا تخنق حدود اتصالات المضيف الواحد
نبضات القياس — SOAK-03): ثقيلة، وسائط، نماذج،
تنقل سريع، تبويبات كثيرة مع تعليق/استئناف، تنزيلات متزامنة،
إضافة unpacked، خاصة/عادية متزامنتان، فتح/إغلاق نوافذ منبثقة،
ودورات إعادة تشغيل واستعادة جلسة. قياس PSS/CPU لشجرة العملية
عبر الزمن وكشف تسرب/نمو غير محدود/انهيار/تجمد (انقطاع نبضات
الصفحات). لا جهاز عبد الله، لا نشر، لا مفاتيح حقيقية، ولا
ادعاء سرعة/خفة جنب Brave — أرقام محلية خام فقط.

البيئة: ONYX_SOAK_BIN، ONYX_SOAK_SECONDS (المرحلة الرئيسية،
افتراضي 900 كاملًا و300 سريعًا)، ONYX_SOAK_QUICK=1 لضغط توقيتات العمل (تعليق
أبكر وتنزيلات أكثف) وتقصير المراحل الجانبية بلا خفض أي عتبة
قبول — السريع مضغوط التوقيت لا مخفّض المعيار. ONYX_SOAK_ONLY
قائمة مراحل مفصولة بفواصل للاختبار المستهدف (ext,main,
suspend,popup,tabchurn,closerace,private,restore؛ main
تستلزم ext) والافتراضي الكل، وONYX_SOAK_OUT لمسار الخام
الصريح (الافتراضي خدش معزول onyx-probe-results/
soak-results.json في مجلد المؤقتات، IMMRRRRRR-01)
حتى لا تطمس تشغيلة خامًا تاريخيًا في الشجرة.
"""
import hashlib
import http.server
import json
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse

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
    for _v in ("ONYX_BIN", "ONYX_SOAK_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
HERE = os.path.dirname(os.path.abspath(__file__))
QUICK = os.environ.get("ONYX_SOAK_QUICK") == "1"
# رئيسية السريع الافتراضية 300ث لا 180ث: في 180ث كانت
# نافذتا PSS داخل الإحماء نفسه تحت حمل مشترك (فتح
# تبويبات/عمليات عرض متأخر) فتقيسان الإحماء لا التسرب،
# وعدّات النبضات المطلوبة ترتفع مع المدة (نبضات >300،
# تنقّل >37) — مدة أطول بعتبات أعلى عددًا، لا تخفيف.
# ONYX_SOAK_SECONDS الصريحة تسبق الافتراضي دائمًا.
MAIN_SECONDS = int(os.environ.get(
    "ONYX_SOAK_SECONDS", "300" if QUICK else "900"))
ONLY = {s.strip() for s in os.environ.get("ONYX_SOAK_ONLY", "").split(",")
        if s.strip()}
if "main" in ONLY:
    ONLY.add("ext")  # فحص الإضافة في الرئيسية يستلزم تثبيتها
OUT_PATH = os.environ.get("ONYX_SOAK_OUT", "")


def want(phase):
    return not ONLY or phase in ONLY
ROOT = os.path.expanduser("~/.cache/onyx-soak-%d" % os.getpid())
PROFILE = os.path.join(ROOT, "profile")
EXT_DIR = os.path.join(ROOT, "ext")
FIX = os.path.join(ROOT, "fixtures")
PRIV_TMP = os.path.join(ROOT, "private-tmp")
BEACONS = []          # (t, path)
BEACON_LOCK = threading.Lock()
PORT = 0


def beacon(path):
    with BEACON_LOCK:
        BEACONS.append((time.time(), path))


def beacon_count(prefix, since=0.0, until=None):
    # until حد أعلى صريح: نبضات الإغلاق/المراحل اللاحقة لا
    # تُحسب حيويةً لمرحلة انتهت (كانت تُحسب فتضخّم العدّ).
    with BEACON_LOCK:
        return sum(1 for t, p in BEACONS
                   if p.startswith(prefix) and t >= since
                   and (until is None or t <= until))


def beacon_tags(fragment, since, until=None):
    with BEACON_LOCK:
        return sorted({p for t, p in BEACONS
                       if fragment in p and t >= since
                       and (until is None or t <= until)})


def last_beacon_age(prefix=""):
    now = time.time()
    with BEACON_LOCK:
        ts = [t for t, p in BEACONS if p.startswith(prefix)]
    return (now - max(ts)) if ts else None


def beacon_timeline(prefix, since, until=None):
    """(count, first_rel, last_rel, max_gap, gap_start_rel) لوسم."""
    with BEACON_LOCK:
        ts = [t for t, p in BEACONS
              if p.startswith(prefix) and t >= since
              and (until is None or t <= until)]
    if not ts:
        return (0, None, None, None, None)
    gaps = [(ts[i + 1] - ts[i], ts[i] - since) for i in range(len(ts) - 1)]
    mg, gs = max(gaps) if gaps else (0.0, 0.0)
    return (len(ts), round(ts[0] - since, 1), round(ts[-1] - since, 1),
            round(mg, 1), round(gs, 1))


# ---------- صفحات الاختبار المحلية ----------
def page(title, body, script=""):
    return ("<!doctype html><html lang=ar dir=rtl><head><meta charset=utf-8>"
            "<title>%s</title></head><body><h1>%s</h1>%s"
            "<script>%s</script></body></html>" % (title, title, body, script))


HEAVY = page("heavy", "<canvas id=c width=800 height=450></canvas><div id=d></div>", """
const keep=[]; for(let k=0;k<4;k++){const a=new Float64Array(2*1024*1024);
 for(let i=0;i<a.length;i+=512)a[i]=i; keep.push(a);}
const d=document.getElementById('d');
for(let i=0;i<3000;i++){const s=document.createElement('span');
 s.textContent='عنصر '+i+' '; d.appendChild(s);}
const ctx=document.getElementById('c').getContext('2d'); let f=0;
setInterval(()=>{f++; ctx.fillStyle='hsl('+(f*7%360)+',70%,50%)';
 ctx.fillRect(0,0,800,450);
 for(let i=0;i<200;i++)ctx.fillRect((i*37+f*3)%800,(i*53)%450,20,20);
 // churn: تخصيص وتحرير دوري لكشف التسرب
 let tmp=[]; for(let i=0;i<50;i++)tmp.push(new Uint8Array(64*1024));
 if(f%5===0){for(let i=0;i<200;i++){const s=document.createElement('b');
   s.textContent='x'+f; d.appendChild(s);}
  while(d.childNodes.length>3200)d.removeChild(d.firstChild);}
},100);
setInterval(()=>fetch('/pulse?tag=heavy'),10000);
fetch('/pulse?tag=heavy-loaded');
""")

MEDIA = page("media",
             "<video src='/clip.webm' muted autoplay loop playsinline "
             "preload=auto width=640 height=360></video>"
             "<audio src='/tone.mp3' autoplay loop preload=auto></audio>", """
const v=document.querySelector('video');
v.muted=true;
v.addEventListener('playing',()=>fetch('/pulse?tag=media-playing'));
v.addEventListener('error',()=>fetch('/pulse?tag=media-error'),true);
if(v.play)v.play().catch(e=>fetch('/pulse?tag=media-play-rejected'));
// حالة بزمن تشغيل فعلي دليل أقوى من حدث playing وحده؛
// تُرسل مرتين لأن الأولى قد تسبق أول إطار تحت الحمل.
for(const ms of [3500,12000]) setTimeout(()=>
 fetch('/pulse?tag=media-state-'+(v.paused?'paused':'playing')+
 '-t'+v.currentTime.toFixed(1)+'-rs'+v.readyState),ms);
setInterval(()=>fetch('/pulse?tag=media'),15000);
""")

FORM = page("form",
            "<form id=f method=post action='/submit'>"
            "<input name=a value='قيمة'><input name=b type=email value='a@b.c'>"
            "<textarea name=c>نص طويل للاختبار</textarea>"
            "<input type=checkbox checked><select><option>١</option></select>"
            "<button>إرسال</button></form><pre id=o></pre>", """
let n=0;
async function send(){ n++;
 localStorage.setItem('soak-form', String(n));
 sessionStorage.setItem('soak-form', String(n));
 const r=await fetch('/submit?n='+n,{method:'POST',
   body:new URLSearchParams(new FormData(document.getElementById('f')))});
 document.getElementById('o').textContent='sent '+n+' '+(await r.text());
 fetch('/pulse?tag=form'); }
send(); setInterval(send, 20000);
""")

NAV = page("nav", "<p id=p>تنقل</p>", """
let n=parseInt(new URLSearchParams(location.search).get('n')||'0');
fetch('/pulse?tag=nav');
setTimeout(()=>{ history.pushState({},'', '/nav?n='+(n+1));
 document.getElementById('p').textContent='خطوة '+(n+1);
 if(n%3===2) location.replace('/nav2?n='+(n+1));
 else location.replace('/nav?n='+(n+1)); }, 700);
""")
NAV2 = page("nav2", "<p>صفحة ثانية</p>", """
let n=parseInt(new URLSearchParams(location.search).get('n')||'0');
fetch('/pulse?tag=nav');
setTimeout(()=>location.replace('/nav?n='+(n+1)), 700);
""")

# أول دفعة فورًا في الوضعين (مؤقّت تبويب مخفي قد
# يُخنق فتُعلَّق الصفحة قبل أي تنزيل)، ثم كل 60ث
# كاملًا و20ث سريعًا — ضغط توقيت بنفس الحجم والتزامن
# وعدد الإكمال المطلوب، لا تخفيف معيار.
DL = page("downloads", "<p>تنزيلات دورية</p>", """
let n=0;
function dl(){ for(let k=0;k<3;k++){ const f=document.createElement('iframe');
  f.style.display='none';
  f.src='http://127.0.0.'+(110+k)+':'+location.port+'/file?n='+(n*10);
  document.body.appendChild(f); }
 n++; fetch('/pulse?tag=dl-trigger'); }
dl(); setInterval(dl, %d);
setInterval(()=>fetch('/pulse?tag=dl'),15000);
""" % (20000 if QUICK else 60000))

# تبويب نشط مدمج: نبض + وسائط + نموذج + تنقل دوري + تنزيلات
# متزامنة كل 15 دورة + فحص إضافة. يبقى نشطًا طوال المرحلة
# الرئيسية إلا آخر 30 ثانية (استئناف تبويب معلّق).
ACTIVE = page("active",
  "<video src='/clip.webm' muted autoplay loop playsinline preload=auto "
  "width=480 height=270></video>"
  "<form id=f><input name=a value='قيمة'></form><p id=p></p>", """
let n=parseInt(new URLSearchParams(location.search).get('n')||'0');
fetch('/pulse?tag=active');
fetch('/pulse?tag=nav');
const v=document.querySelector('video');
v.muted=true;
v.addEventListener('playing',()=>fetch('/pulse?tag=media-playing'));
v.addEventListener('error',()=>fetch('/pulse?tag=media-error'),true);
if(v.play)v.play().catch(e=>fetch('/pulse?tag=media-play-rejected'));
setTimeout(()=>fetch('/pulse?tag=media-state-'+(v.paused?'paused':'playing')+
 '-t'+v.currentTime.toFixed(1)+'-rs'+v.readyState),3500);
setTimeout(()=>{ if(window.__onyx_soak_ext) fetch('/pulse?tag=ext-ran'); },600);
fetch('/submit?n='+n,{method:'POST',
  body:new URLSearchParams(new FormData(document.getElementById('f')))});
if(n%DL_EVERY===DL_AT){ for(let k=0;k<3;k++){ const f=document.createElement('iframe');
  f.style.display='none';
  f.src='http://127.0.0.'+(100+k)+':'+location.port+'/file?n='+(1000+n);
  document.body.appendChild(f); }
 fetch('/pulse?tag=dl-trigger'); }
setTimeout(()=>location.replace('/active?n='+(n+1)), 4000);
""")
# تنزيلات التبويب النشط: كامل كل 15 دورة (~60ث)، سريع
# كل 4 دورات (~16ث) — كثافة أعلى لا عتبة أقل.
ACTIVE = ACTIVE.replace("DL_EVERY", "4" if QUICK else "15") \
               .replace("DL_AT", "1" if QUICK else "7")

PLAIN = page("plain", "<p>صفحة عادية لفحص الإضافة</p>", """
setTimeout(()=>{ if(window.__onyx_soak_ext) fetch('/pulse?tag=ext-ran'); },800);
setInterval(()=>fetch('/pulse?tag=plain'),15000);
fetch('/pulse?tag=plain-loaded');
""")

CHURN = page("churn", "<p>فتح/إغلاق منبثقات</p>", """
let n=0;
setInterval(()=>{ n++; const w=window.open('/popup?n='+n,'_blank',
 'width=400,height=300'); fetch('/pulse?tag=churn-open');
 setTimeout(()=>{ try{w&&w.close();}catch(e){} }, 1500); }, 3000);
setInterval(()=>fetch('/pulse?tag=churn'),10000);
""")
POPUP = page("popup", "<p>منبثقة</p>", "fetch('/pulse?tag=popup-loaded');")

# TEAM11: نبضات خاصة/صدى متكررة لا طلقة واحدة. في
# soak كامل TEAM10 غابت نبضة الصدى الوحيدة تحت حمل
# (مرحلة 45.3ث مقابل احتجاز 14ث) ففشل فحص العزل
# بـno echo رغم أن إعادة الخاصة وحدها 4/4 بصدى فارغ:
# طلقة واحدة قد تُجوَّع/تضيع تحت الحمل فتُقرأ غيابَ
# دليل كأنه فشل عزل. التكرار كل ثانيتين + احتجاز أطول
# + إعادة واحدة عند غياب الصدى فقط (ظهور العلامة يفشل
# فورًا بلا إعادة تخفيه) — المعيار نفسه بلا تخفيف:
# صدى يجب أن يصل، والعلامة يجب ألا تظهر في أي صدى.
PRIVATE_SET = page("private", "<p>خاصة</p>", """
document.cookie='soak_private=PRIVATE-MARKER; Path=/; Max-Age=3600';
localStorage.setItem('soak-private','PRIVATE-MARKER');
fetch('/pulse?tag=private-set');
setInterval(()=>fetch('/pulse?tag=private'),2000);
""")
ECHO = page("echo", "<pre id=o></pre>", """
function echoState(){
 document.getElementById('o').textContent =
  document.cookie+'|'+(localStorage.getItem('soak-private')||'');
 fetch('/echo-state?cookie='+encodeURIComponent(document.cookie)+
  '&ls='+encodeURIComponent(localStorage.getItem('soak-private')||''));
}
echoState();
setInterval(echoState,2000);
""")

TAB_KINDS = ["heavy", "media", "form", "nav", "dl", "plain"]


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def _send(self, body, ctype="text/html; charset=utf-8", extra=()):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        for k, v in extra:
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        u = urllib.parse.urlparse(self.path)
        path, q = u.path, urllib.parse.parse_qs(u.query)
        if path == "/pulse":
            beacon("/pulse?tag=" + q.get("tag", [""])[0])
            # SOAK-03: نقطة القياس /pulse لا /beacon؛
            # Shields يحجب طلبات beacon كتتبع (سلوك
            # Brave) فتأخرت نبضات GET جماعيًا بينما
            # مرّت POST. ونبضات GET قد تُخزَّن مؤقتًا
            # فتختفي من الخادم؛ no-store صريح.
            self._send("ok", "text/plain",
                       extra=(("Cache-Control", "no-store"),))
        elif path == "/echo-state":
            beacon("/echo-state?" + u.query)
            self._send("ok", "text/plain")
        elif path in ("/tab", "/restore-tab"):
            i = int(q.get("i", ["0"])[0])
            kind = "active" if i == 0 else TAB_KINDS[i % len(TAB_KINDS)]
            if path == "/restore-tab" and kind in ("active", "nav"):
                # مرحلة الاستعادة تقيس ثبات الجلسة عبر
                # إعادة التشغيل وحدها: صفحات تتنقل ذاتيًا
                # (pushState كل 700ms) تضيف إدخالات سجل
                # شرعية حتى حد 50/تبويب في كل دورة، فكانت
                # الأحجام [92,108,129,129] تشبعًا عند الحد
                # لا نموًا غير محدود (مراجعة TEAM10).
                # الحمل الثقيل/وسائط/نموذج/تنزيل يبقى،
                # والتنقل الذاتي مختبر في المرحلة الرئيسية.
                kind = "plain"
            self._send({"heavy": HEAVY, "media": MEDIA, "form": FORM,
                        "nav": NAV, "dl": DL, "plain": PLAIN,
                        "active": ACTIVE}[kind])
        elif path == "/active":
            self._send(ACTIVE)
        elif path == "/heavy":
            self._send(HEAVY)
        elif path == "/media":
            self._send(MEDIA)
        elif path == "/form":
            self._send(FORM)
        elif path == "/nav":
            self._send(NAV)
        elif path == "/nav2":
            self._send(NAV2)
        elif path == "/dl":
            self._send(DL)
        elif path == "/plain":
            self._send(PLAIN)
        elif path == "/churn":
            self._send(CHURN)
        elif path == "/popup":
            self._send(POPUP)
        elif path == "/private-set":
            self._send(PRIVATE_SET)
        elif path == "/echo":
            self._send(ECHO)
        elif path in ("/clip.webm", "/tone.mp3"):
            with open(os.path.join(FIX, path[1:]), "rb") as f:
                data = f.read()
            ctype = "video/webm" if path.endswith("webm") else "audio/mpeg"
            rng = self.headers.get("Range", "")
            if rng.startswith("bytes="):
                a, _, b = rng[6:].partition("-")
                start = int(a or 0)
                end = min(int(b) if b else len(data) - 1, len(data) - 1)
                self.send_response(206)
                self.send_header("Content-Range",
                                 "bytes %d-%d/%d" % (start, end, len(data)))
                data = data[start:end + 1]
            else:
                self.send_response(200)
            self.send_header("Content-Type", ctype)
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        elif path == "/file":
            # تنزيل بطيء نسبيًا 1.5MB لتزامن حقيقي
            total = 1536 * 1024
            name = "soak-%s.bin" % q.get("n", ["0"])[0]
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Disposition",
                             'attachment; filename="%s"' % name)
            self.send_header("Content-Length", str(total))
            self.end_headers()
            sent = 0
            try:
                while sent < total:
                    chunk = b"x" * 65536
                    self.wfile.write(chunk)
                    self.wfile.flush()
                    sent += len(chunk)
                    time.sleep(0.05)
            except (BrokenPipeError, ConnectionResetError):
                pass
            beacon("/file-done?n=" + q.get("n", ["0"])[0])
        else:
            self._send("ok", "text/plain")

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        if length:
            self.rfile.read(length)
        beacon("/submit")
        self._send("stored", "text/plain")


# ---------- قياس شجرة العملية ----------
def proc_tree(root_pid):
    children = {}
    for name in os.listdir("/proc"):
        if not name.isdigit():
            continue
        try:
            with open("/proc/%s/stat" % name, "rb") as f:
                parts = f.read().rsplit(b")", 1)[1].split()
            ppid = int(parts[1])
        except Exception:
            continue
        children.setdefault(ppid, []).append(int(name))
    out, stack = [], [root_pid]
    while stack:
        pid = stack.pop()
        out.append(pid)
        stack.extend(children.get(pid, []))
    return out


def sample_tree(root_pid):
    """(pss_kb, cpu_s, nproc, rss_kb, per_pid) لشجرة العملية.

    per_pid قائمة (pid, pss_mb, type) لتشخيص مالك نمو
    الذاكرة (متصفح/عارض/GPU/شبكة) لا مجموع أعمى فقط.
    """
    pss = rss = 0
    cpu = 0.0
    pids = proc_tree(root_pid)
    alive = 0
    per_pid = []
    for pid in pids:
        try:
            p_pss = 0
            with open("/proc/%d/smaps_rollup" % pid) as f:
                for line in f:
                    if line.startswith("Pss:"):
                        p_pss = int(line.split()[1])
                        pss += p_pss
                    elif line.startswith("Rss:"):
                        rss += int(line.split()[1])
            with open("/proc/%d/stat" % pid, "rb") as f:
                parts = f.read().rsplit(b")", 1)[1].split()
            cpu += (int(parts[11]) + int(parts[12])) / os.sysconf("SC_CLK_TCK")
            alive += 1
            ptype = "browser" if pid == root_pid else "child"
            try:
                with open("/proc/%d/cmdline" % pid, "rb") as f:
                    cmd = f.read().decode(errors="replace")
                m = re.search(r"--type=([\w-]+)", cmd)
                if m:
                    ptype = m.group(1)
                    u = re.search(r"utility-sub-type=([\w.]+)", cmd)
                    if u:
                        ptype += ":" + u.group(1).rsplit(".", 1)[-1]
            except Exception:
                pass
            per_pid.append((pid, round(p_pss / 1024, 1), ptype))
        except Exception:
            continue
    per_pid.sort(key=lambda x: -x[1])
    return pss, cpu, alive, rss, per_pid


class HostRun:
    """تشغيل مضيف مع أخذ عينات PSS/CPU وكشف تجمد/انهيار."""

    def __init__(self, display, args, profile=PROFILE, label="run"):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=profile, ONYX_PRIVATE_TMP_ROOT=PRIV_TMP)
        self.label = label
        self.t0 = time.time()
        self.loadavg_start = os.getloadavg()
        self.loadavg_end = None
        self.leftover_children = None
        self.leftover_immediate = None
        # مجموعة عملية مستقلة: قتل المهلة يقتل الشجرة كلها
        # فلا تبقى عمليات عرض يتيمة تحبس البروفايل/الذاكرة
        # وتُفسد قياس المراحل التالية.
        self.proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True,
                                     start_new_session=True)
        self.samples = []   # (t_rel, pss_mb, cpu_s, nproc, rss_mb)
        # S900CR-11: مدة الاحتجاز المعلنة؛ عينات ما بعدها
        # (إغلاق) تُحفظ خامًا منفصلة ولا تدخل summary.
        self.hold_seconds = None
        for a in args:
            if a.startswith("--hold-seconds="):
                try:
                    self.hold_seconds = float(a.split("=", 1)[1])
                except ValueError:
                    pass
        self.load_samples = []  # (t_rel, load1) S900CR-17
        self.pss_snapshots = []  # (t_rel, [(pid, pss_mb, type)] أكبر 8)
        self.max_beacon_gap = 0.0
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._sample, daemon=True)
        self._thread.start()

    def _sample(self):
        last_beacon_t = time.time()
        seen = len(BEACONS)
        while not self._stop.is_set() and self.proc.poll() is None:
            pss, cpu, n, rss, per_pid = sample_tree(self.proc.pid)
            t_rel = round(time.time() - self.t0, 1)
            self.samples.append((t_rel,
                                 round(pss / 1024, 1), round(cpu, 2), n,
                                 round(rss / 1024, 1)))
            # لقطات مالك الذاكرة: أكبر 8 عمليات PSS بكل
            # عينة في الذاكرة، والخام يحمل 25/50/95% فقط.
            self.pss_snapshots.append((t_rel, per_pid[:8]))
            self.load_samples.append((t_rel, os.getloadavg()[0]))
            with BEACON_LOCK:
                if len(BEACONS) > seen:
                    seen = len(BEACONS)
                    last_beacon_t = BEACONS[-1][0]
            gap = time.time() - last_beacon_t
            # أول 30 ثانية إقلاع لا تُحسب تجمدًا
            if time.time() - self.t0 > 30:
                self.max_beacon_gap = max(self.max_beacon_gap, gap)
            self._stop.wait(5)

    def wait(self, timeout):
        try:
            out, _ = self.proc.communicate(timeout=timeout)
            timed_out = False
        except subprocess.TimeoutExpired:
            try:
                os.killpg(self.proc.pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                self.proc.kill()
            out, _ = self.proc.communicate()
            timed_out = True
        self._stop.set()
        self._thread.join(timeout=10)
        self.loadavg_end = os.getloadavg()
        # بقايا مجموعة العملية بعد الخروج = تسرب عمليات
        # يُسجَّل خامًا (الأبناء الميتّمون يخرجون من الشجرة
        # لكنهم يبقون في مجموعة العملية). عدّ فوري ثم
        # إعادة عدّ بعد سماح 5ث: الباقي بعد السماح تسرب
        # حقيقي، والفوري وحده قد يكون إغلاقًا جاريًا.
        def count_group():
            left = 0
            for name in os.listdir("/proc"):
                if not name.isdigit() or int(name) == self.proc.pid:
                    continue
                try:
                    with open("/proc/%s/stat" % name, "rb") as f:
                        parts = f.read().rsplit(b")", 1)[1].split()
                    if int(parts[2]) == self.proc.pid:  # pgrp
                        left += 1
                except Exception:
                    continue
            return left
        self.leftover_immediate = count_group()
        deadline = time.time() + 5
        left = self.leftover_immediate
        while left and time.time() < deadline:
            time.sleep(0.5)
            left = count_group()
        self.leftover_children = left
        return self.proc.returncode, out or "", timed_out

    def summary(self):
        # S900CR-11: استبعاد عينة/عينات الإغلاق بعد مدة
        # الاحتجاز من الميل/CPU/النهاية/العمليات؛ الخام
        # الكامل يبقى في samples_all_raw مع عدّ المستبعد.
        all_s = self.samples
        if self.hold_seconds:
            s = [x for x in all_s if x[0] <= self.hold_seconds]
            if len(s) < 4:
                s = all_s
        else:
            s = all_s
        meta = {"loadavg_start": self.loadavg_start,
                "loadavg_end": self.loadavg_end,
                "leftover_children": self.leftover_children,
                "leftover_immediate": self.leftover_immediate}
        if len(s) < 4:
            return {"label": self.label, "samples": len(s), **meta}
        warm = [x for x in s if x[0] >= min(60, s[-1][0] / 4)]
        head = [x[1] for x in warm[:max(1, len(warm) // 6)]]
        tail = [x[1] for x in warm[-max(1, len(warm) // 6):]]
        tail_procs = warm[-max(1, len(warm) // 6):]
        # انحدار خطي PSS مقابل الزمن (MB/دقيقة) بعد الإحماء
        xs = [x[0] / 60 for x in warm]
        ys = [x[1] for x in warm]
        mx, my = statistics.mean(xs), statistics.mean(ys)
        denom = sum((x - mx) ** 2 for x in xs) or 1
        slope = sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / denom
        half = warm[len(warm) // 2:]
        hx = [x[0] / 60 for x in half]
        hy = [x[1] for x in half]
        hmx, hmy = statistics.mean(hx), statistics.mean(hy)
        hden = sum((x - hmx) ** 2 for x in hx) or 1
        half_slope = sum((x - hmx) * (y - hmy)
                         for x, y in zip(hx, hy)) / hden
        wall = s[-1][0] - s[0][0]
        cpu_pct = (s[-1][2] - s[0][2]) / wall * 100 if wall > 0 else 0
        return {
            "label": self.label, "samples": len(s),
            "duration_s": round(s[-1][0], 1),
            "pss_start_median_mb": round(statistics.median(head), 1),
            "pss_end_median_mb": round(statistics.median(tail), 1),
            "pss_max_mb": max(x[1] for x in s),
            "pss_slope_post_warmup_mb_per_min": round(slope, 2),
            "pss_slope_second_half_of_warmup_mb_per_min": round(half_slope, 2),
            "pss_mid_median_mb": round(statistics.median(
                [x[1] for x in half[:max(1, len(half) // 3)]]), 1),
            "samples_raw": s,
            "samples_all_raw": all_s,
            "closure_samples_excluded": len(all_s) - len(s),
            "load_samples": self.load_samples,
            "load_max_in_window": round(max(
                [v for t, v in self.load_samples
                 if not self.hold_seconds or t <= self.hold_seconds]
                or [0]), 2),
            "procs_end_median": round(statistics.median(
                [x[3] for x in tail_procs]), 1) if tail_procs else None,
            "cpu_avg_pct_one_core": round(cpu_pct, 1),
            "procs_min": min(x[3] for x in s), "procs_max": max(x[3] for x in s),
            "max_beacon_gap_s": round(self.max_beacon_gap, 1),
            # مالك الذاكرة عند 25/50/95% من مدة المرحلة:
            # أكبر عمليات PSS بنوعها، لتشخيص النمو بلا تخمين.
            "pss_snapshots": [
                {"at_s": snap[0], "top": snap[1]}
                for snap in (
                    min(self.pss_snapshots,
                        key=lambda x: abs(x[0] - frac * s[-1][0]))
                    for frac in (0.25, 0.50, 0.95))
            ] if self.pss_snapshots else [],
            **meta,
        }


RESULTS = []
PHASES = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), detail))
    print(("PASS " if ok else "FAIL ") + name + (" | " + detail if detail else ""),
          flush=True)


def crash_markers(out):
    bad = [m for m in ("FATAL", "Check failed", "Segmentation", "SIGSEGV",
                       "SIGABRT", "core dumped", "Renderer process crashed",
                       "GPU process exited") if m in out]
    return bad


def read_profile(name, profile=PROFILE):
    try:
        with open(os.path.join(profile, name), errors="replace") as f:
            return f.read()
    except FileNotFoundError:
        return ""


def main():
    global PORT
    server = http.server.ThreadingHTTPServer(("0.0.0.0", 0), Handler)
    server.handle_error = lambda *a: None  # reset عند تعليق/إغلاق تبويب
    PORT = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    shutil.rmtree(ROOT, ignore_errors=True)
    for d in (PROFILE, EXT_DIR, FIX, PRIV_TMP):
        os.makedirs(d)
    os.chmod(PRIV_TMP, 0o700)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\ngpc_enabled=true\n")
    with open(os.path.join(EXT_DIR, "manifest.json"), "w") as f:
        f.write('{"manifest_version":3,"name":"Onyx Soak Ext",'
                '"version":"1.0","description":"soak content script",'
                '"permissions":["storage"],'
                '"content_scripts":[{"matches":["<all_urls>"],'
                '"js":["c.js"],"run_at":"document_start"}]}')
    with open(os.path.join(EXT_DIR, "c.js"), "w") as f:
        f.write("window.__onyx_soak_ext=true;"
                "setInterval(function(){var d=document.createElement('i');"
                "d.textContent='ext';document.body&&document.body.appendChild(d);"
                "if(document.body&&document.body.childNodes.length>400)"
                "document.body.removeChild(document.body.firstChild);},2000);")
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi",
         "-i", "testsrc=size=640x360:rate=15:duration=10",
         "-f", "lavfi", "-i", "sine=frequency=440:duration=10",
         "-c:v", "libvpx", "-b:v", "300k", "-c:a", "libopus",
         "-shortest", os.path.join(FIX, "clip.webm")], check=True)
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi",
         "-i", "sine=frequency=330:duration=10",
         os.path.join(FIX, "tone.mp3")], check=True)

    # SOAKR-10: وجود ملف سوكيت لا يعني شاشة حية، وغيابه
    # لا يعني رقمًا صالحًا (قفل بائت/شاشة ميتة في بيئة
    # مشتركة أسقط كل المراحل CEF_INIT). الحيوية باتصال
    # فعلي بالسوكيت، والبائت يُنظف ويُجرَّب الرقم نفسه.
    import socket as _socket

    def display_alive(cand):
        try:
            with _socket.socket(_socket.AF_UNIX) as sk:
                sk.settimeout(0.5)
                sk.connect("/tmp/.X11-unix/X%d" % cand)
            return True
        except OSError:
            return False

    display = None
    for cand in range(120, 180):
        d = ":%d" % cand
        if display_alive(cand):
            continue
        for stale in ("/tmp/.X11-unix/X%d" % cand,
                      "/tmp/.X%d-lock" % cand):
            try:
                os.remove(stale)
            except OSError:
                pass
        xvfb = subprocess.Popen(["Xvfb", d, "-screen", "0", "1280x800x24"],
                                stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL)
        for _ in range(10):
            time.sleep(0.3)
            if xvfb.poll() is not None:
                break
            if display_alive(cand):
                display = d
                break
        if display:
            break
        if xvfb.poll() is None:
            xvfb.terminate()
    if not display:
        print("FAIL no free Xvfb display")
        return 1
    print("BIN=%s PORT=%d DISPLAY=%s MAIN=%ds" % (BIN, PORT, display,
                                                  MAIN_SECONDS), flush=True)
    base = ["--width=1280", "--height=800", "--lang=ar", "--no-restore",
            "--profile-dir=" + PROFILE]
    meminfo = {}
    try:
        for line in open("/proc/meminfo"):
            k, _, v = line.partition(":")
            if k in ("MemTotal", "MemAvailable", "SwapTotal"):
                meminfo[k] = int(v.split()[0]) // 1024
    except Exception:
        pass
    raw = {"bin": BIN,
           "bin_sha256": hashlib.sha256(open(BIN, "rb").read()).hexdigest(),
           "bin_bytes": os.path.getsize(BIN),
           "test_script_sha256": hashlib.sha256(
               open(os.path.abspath(__file__), "rb").read()).hexdigest(),
           "started_unix": int(time.time()),
           "main_seconds": MAIN_SECONDS, "quick": QUICK,
           "only": sorted(ONLY), "nproc": os.cpu_count(),
           "meminfo_mb": meminfo,
           "loadavg_start": os.getloadavg(), "phases": PHASES}
    try:
        if want("ext"):
            # 0) تثبيت الإضافة عبر فعل داخلي (رابط ابتدائي = فعل مستخدم)
            q = urllib.parse.urlencode({"action": "install", "path": EXT_DIR,
                                        "confirm": "1"})
            run = HostRun(display, base + ["--hold-seconds=12",
                                           "--url=onyx://extensions?" + q],
                          label="ext-install")
            code, out, to = run.wait(70)
            PHASES.append(run.summary())
            check("extension installed", "EXTENSION_INSTALLED" in out,
                  out[-300:].replace("\n", " "))

        if want("main"):
            # 1) المرحلة الرئيسية: 24 تبويبًا متنوعًا + تعليق خامل
            #    + استئناف تبويب في المنتصف + تنزيلات متزامنة دورية
            t_start = time.time()
            # حد عدّ النبضات: زمن الاحتجاز + سماح إقلاع؛
            # نبضات الإغلاق لا تُحتسب حيوية.
            t_end = t_start + MAIN_SECONDS + 15
            run = HostRun(display, base + [
                "--hold-seconds=%d" % MAIN_SECONDS,
                "--tabs=24",
                "--url-template=http://127.0.0.{i1}:%d/tab?i={i}" % PORT,
                # سريع: تعليق بعد 8ث كما دورات التعليق حتى
                # تصل الذاكرة لهضبتها داخل 180ث؛ كامل 25ث.
                # العتبات نفسها في الوضعين.
                "--suspend-idle-seconds=%d" % (8 if QUICK else 25),
                "--activate-after=%d:5" % max(40, MAIN_SECONDS - 30),
            ], label="main-24tabs")
            code, out, to = run.wait(MAIN_SECONDS + 120)
            summ = run.summary()
            PHASES.append(summ)
            print("MAIN " + json.dumps(summ, ensure_ascii=False), flush=True)
            check("main exit clean", code == 0 and not to and "EXIT" in out,
                  "code=%s timeout=%s" % (code, to))
            check("main no crash markers", not crash_markers(out),
                  ",".join(crash_markers(out)))
            tl_active = beacon_timeline("/pulse?tag=active", t_start, t_end)
            tl_all = beacon_timeline("/pulse", t_start, t_end)
            raw["main_beacon_timeline"] = {"active": tl_active, "all": tl_all}
            print("BEACON_TIMELINE active=%s all=%s loadavg=%s"
                  % (tl_active, tl_all, os.getloadavg()), flush=True)
            # حيوية الصفحة النشطة بدليل تنقلها وإرسالها ونبضات
            # كل التبويبات، لا وسم واحد قد يُخزَّن/يُحجب
            # (SOAK-03: active=53 مقابل nav=277 في التشغيلة
            # الطويلة). أول نبض متأخر يُسجَّل خامًا في الخط
            # الزمني ولا يُخفى.
            check("main beacons flowed (no long freeze)",
                  tl_all[0] > MAIN_SECONDS
                  and (tl_all[3] or 999) < 75
                  and beacon_count("/pulse?tag=nav", t_start, t_end)
                  > MAIN_SECONDS // 8,
                  "active=%s all=%s sampler_gap=%ss"
                  % (tl_active, tl_all, summ.get("max_beacon_gap_s")))
            # SOAKR-02: فجوة التبويب النشط نفسه بحد صريح؛
            # في soak8 فجوته 497ث وبقي فحص الكل أخضر.
            # REGR-01/S900BR-04: حد حمل تشغيلي صريح لا
            # عتبة مثبتة الرقم: loadavg البدء (1د) فوق
            # 5× الأنوية = تجويع حمل محتمل، والحكم عندها
            # «إعادة إلزامية قبل أي اعتماد» لا أخضر/أحمر
            # منتج؛ ودون الحد تطبق العتبات كما هي بلا
            # تخفيف. الدليل: أول نبضة 114.6ث عند 25.9
            # (6.5/نواة)، و35.7ث في خام 900، مقابل 3.0ث
            # عند 9.15 (2.3/نواة) و1.1ث عند 7.5
            # (1.9/نواة) — الحد الفاصل بين 2.3 و6.5 غير
            # محسم، و5× حارس إعادة لا قياس فيزيائي.
            cores = os.cpu_count() or 1
            load_start = (summ.get("loadavg_start") or [0])[0]
            # S900CR-17: الحارس على البدء وأثناء الرئيسية
            # ونهايتها، لا البدء وحده.
            load_max = summ.get("load_max_in_window") or 0
            load_end = (summ.get("loadavg_end") or [0])[0]
            # عينة loadavg1 لحظية فوق الحد لا تجوّع وحدها؛
            # التجويع = ربع عينات الرئيسية فوق 5× الأنوية
            # أو بداية/نهاية فوقه. الحد نفسه بلا تخفيف.
            ls = [v for t, v in summ.get("load_samples", [])
                  if t <= MAIN_SECONDS]
            load_over = (sum(1 for v in ls if v > 5 * cores)
                         / len(ls)) if ls else 0
            # load_end عينة أخيرة داخل load_samples أصلًا؛
            # إفشالها وحدها ازدواج لذروة لحظية (مقاس:
            # end=22.05 وover=0.23). تُسجل ولا تُفشل وحدها.
            # SUSPMR-07: الذروة ونسبة التجاوز بوابتان لا
            # تسجيل فقط؛ التجاوز >10% من العينات فوق
            # 5× الأنوية أو ذروة فوق 10× الأنوية = تجويع
            # يستلزم إعادة. load_end عينة داخل العينات
            # أصلًا فتبقى مسجلة بلا ازدواج.
            load_class = ("load-starved-rerun-required"
                          if load_start > 5 * cores
                          or load_over > 0.10
                          or load_max > 10 * cores
                          else "within-load-limit")
            check("main active tab pulse gap bounded",
                  tl_active[0] >= max(3, MAIN_SECONDS // 15)
                  and (tl_active[3] or 999) < 75
                  and load_start <= 5 * cores
                  and load_over <= 0.10
                  and load_max <= 10 * cores,
                  "active=%s first_active_pulse_s=%s "
                  "loadavg_start=%s loadavg_end=%s cores=%d "
                  "load_per_core=%.2f load_class=%s"
                  % (tl_active, tl_active[1],
                     summ.get("loadavg_start"),
                     summ.get("loadavg_end"), cores,
                     load_start / cores,
                     load_class + " load_max=%.2f load_end=%.2f "
                     "load_over=%.2f" % (load_max, load_end,
                                         load_over)))
            check("main nav rapid cycling", beacon_count(
                "/pulse?tag=nav", t_start) > MAIN_SECONDS // 8,
                "nav=%d" % beacon_count("/pulse?tag=nav", t_start, t_end))
            media_tags = beacon_tags("media-", t_start, t_end)
            raw["main_media_tags"] = media_tags
            # دليل تشغيل فعلي: حدث playing أو حالة playing
            # بزمن >=0.5ث وreadyState>=3 (أقوى من الحدث).
            media_ok = beacon_count(
                "/pulse?tag=media-playing", t_start, t_end) >= 1
            for tag in media_tags:
                m = re.search(r"media-state-playing-t([\d.]+)-rs(\d)", tag)
                if m and float(m.group(1)) >= 0.5 and int(m.group(2)) >= 3:
                    media_ok = True
            check("main media playing", media_ok,
                  "tags=%s" % media_tags[:12])
            check("main forms submitted", beacon_count("/submit", t_start, t_end) >= 3,
                  "submits=%d" % beacon_count("/submit", t_start, t_end))
            check("main extension ran", beacon_count(
                "/pulse?tag=ext-ran", t_start, t_end) >= 1)
            dls = read_profile("downloads.txt")
            done = dls.count("complete")
            files = []
            dl_dir = os.path.join(PROFILE, "downloads")
            if os.path.isdir(dl_dir):
                files = [f for f in os.listdir(dl_dir)
                         if os.path.getsize(os.path.join(dl_dir, f)) > 0]
            check("main concurrent downloads completed", done >= 3 and len(files) >= 3,
                  "complete_records=%d files=%d" % (done, len(files)))
            rec_names = [l.split("\t")[3] for l in dls.splitlines()
                         if len(l.split("\t")) >= 7]
            check("download record names unique (SOAK-01)",
                  len(rec_names) == len(set(rec_names)),
                  "records=%d unique=%d" % (len(rec_names), len(set(rec_names))))
            check("main tabs suspended+resumed",
                  out.count("TAB_SUSPENDED") >= 5 and "TAB_RESUMED" in out,
                  "suspended=%d resumed=%d opened=%d "
                  "deferred_state=%d" % (
                      out.count("TAB_SUSPENDED"),
                      out.count("TAB_RESUMED"),
                      out.count("TAB_OPENED"),
                      out.count("SUSPEND_DEFERRED_STATE")))
            # معيار تسرب: وسيط نافذة [35%,50%] من زمن الاحتجاز
            # مقابل [80%,95%] — يستبعد الإحماء وذيل الإغلاق
            # وحدث تنشيط آخر 30 ثانية ودفعات التنزيل اللحظية
            # (الوسيط لا الذروة). الميل الخام يبقى في الخام.
            raw_samples = [x for x in summ.get("samples_raw", [])
                           if x[0] <= MAIN_SECONDS]
            def window_median(lo, hi):
                rows = [x for x in raw_samples
                        if lo * MAIN_SECONDS <= x[0] <= hi * MAIN_SECONDS]
                vals = [x[1] for x in rows]
                med = round(statistics.median(vals), 1) if vals else None
                procs = round(statistics.median(
                    [x[3] for x in rows]), 1) if rows else None
                return med, len(vals), procs
            win_a, n_a, procs_a = window_median(0.35, 0.50)
            win_b, n_b, procs_b = window_median(0.80, 0.95)
            # S900CR-12 + S900DR-03 تسميات دقيقة: شرائح
            # 15% من 35-95% ليست أرباع مدة، وفرق
            # النافذتين 35-50 مقابل 80-95 رقم واحد لا
            # فحصان (growth وearly-to-late مكرران حُذف
            # تكرارهما). الميل بعد إحماء min(60ث, ربع
            # المدة)، وميله الثاني نصف عينات ما بعد
            # الإحماء لا نصف المدة حرفيًا. حد 120MB نفسه.
            slices_15pct = [window_median(lo, hi)[0] for lo, hi in
                            ((0.35, 0.50), (0.50, 0.65),
                             (0.65, 0.80), (0.80, 0.95))]
            slices_15pct = [q for q in slices_15pct if q is not None]
            slice_range = (max(slices_15pct) - min(slices_15pct)
                           if len(slices_15pct) == 4 else 9999)
            win_diff = (win_b - win_a) if None not in (win_a, win_b) else 9999
            raw["main_pss_windows"] = {
                "win_35_50_mb": win_a,
                "win_80_95_mb": win_b,
                "win_80_95_minus_35_50_mb": round(win_diff, 1),
                "win_35_50_samples": n_a,
                "win_80_95_samples": n_b,
                "win_35_50_procs_median": procs_a,
                "win_80_95_procs_median": procs_b,
                "limit_mb": 120,
                "slice_15pct_medians_35_95_mb": slices_15pct,
                "slice_15pct_range_mb": round(slice_range, 1)}
            # حد 120MB نفسه سريعًا وكاملًا؛ نافذة بعينات
            # <3 لا تصلح دليل هضبة فتفشل صراحة.
            check("main PSS plateau (no unbounded growth)",
                  win_diff < 120 and n_a >= 3 and n_b >= 3
                  and slice_range < 120,
                  "win35-50=%s(n=%d) win80-95=%s(n=%d) "
                  "win_diff=%.1fMB slope_post_warmup=%s "
                  "slope_2nd_half_of_warmup=%s max=%s" % (
                      win_a, n_a, win_b, n_b, win_diff,
                      summ.get("pss_slope_post_warmup_mb_per_min"),
                      summ.get(
                          "pss_slope_second_half_of_warmup_mb_per_min"),
                      summ.get("pss_max_mb")) +
                  " slices15pct_35_95=%s slice_range=%.1f"
                  % (slices_15pct, slice_range))

        if want("suspend"):
            # 2) دورات تعليق/استئناف متكررة (فتح كثير/تعليق/تنشيط)
            cycles = 2 if QUICK else 3
            for c in range(cycles):
                t0 = time.time()
                # 120ث/تنشيط 85ث (كانت 100/70): تحت الحمل قد
                # ينتهي تحميل تبويب التنشيط متأخرًا فيتأجل
                # تعليقه لشرط قياس الحالة (SOAK-02) حتى بعد
                # التنشيط فلا استئناف يُقاس. وقت أطول بنفس
                # العتبات، لا عتبة أقل.
                run = HostRun(display, base + [
                    "--hold-seconds=120", "--tabs=16",
                    "--url-template=http://127.0.0.{i1}:%d/tab?i={i}" % PORT,
                    "--suspend-idle-seconds=8",
                    "--activate-after=85:%d" % (5, 11, 5)[c % 3],  # plain قابل للتعليق؛ media محمي بالصوت
                ], label="suspend-cycle-%d" % c)
                code, out, to = run.wait(220)
                PHASES.append(run.summary())
                check("suspend/resume cycle %d clean" % c,
                      code == 0 and not to and out.count("TAB_SUSPENDED") >= 3 and "TAB_RESUMED" in out
                      and not crash_markers(out),
                      "code=%s suspended=%d resumed=%d activate=%d "
                      "deferred_state=%d beacons=%d" % (
                          code, out.count("TAB_SUSPENDED"),
                          out.count("TAB_RESUMED"),
                          out.count("ACTIVATE_TAB_TEST"),
                          out.count("SUSPEND_DEFERRED_STATE"),
                          beacon_count("/pulse", t0, t0 + 135)))

        if want("popup"):
            # 3) فتح/إغلاق نوافذ منبثقة متكرر
            churn_s = 60 if QUICK else 120
            t0 = time.time()
            run = HostRun(display, base + [
                "--hold-seconds=%d" % churn_s, "--tabs=4",
                "--url=http://127.0.0.1:%d/churn" % PORT,
            ], label="popup-churn")
            code, out, to = run.wait(churn_s + 90)
            summ = run.summary()
            PHASES.append(summ)
            popups = beacon_count("/pulse?tag=popup-loaded", t0)
            check("popup attempts churn clean (popups_loaded raw; no-gesture may be blocked)", code == 0 and not to
                  and not crash_markers(out),
                  "code=%s popups_loaded=%d pss_end=%s max=%s" % (
                      code, popups, summ.get("pss_end_median_mb"),
                      summ.get("pss_max_mb")))

        if want("tabchurn"):
            # 3ب) فتح/إغلاق تبويبات كثيرة بدورات إطلاق متكررة
            for c in range(4):
                run = HostRun(display, base + [
                    "--hold-seconds=25", "--tabs=18",
                    "--url-template=http://127.0.0.{i1}:%d/tab?i={i}" % PORT,
                ], label="tab-open-close-%d" % c)
                code, out, to = run.wait(110)
                PHASES.append(run.summary())
                check("tab open/close cycle %d clean" % c,
                      code == 0 and not to and not crash_markers(out),
                      "code=%s timeout=%s" % (code, to))

        if want("closerace"):
            # 3ج) سباق إغلاق: إغلاق النافذة أثناء الفتح
            # المتدرج ومؤقّت التعليق (انحدار SOAK-04/soak6:
            # مهمة مؤجلة فتحت تبويبات في نافذة تُغلق فسقطت
            # العملية SIGSEGV خروج -11). احتجاز قصير جدًا
            # مع تبويبات كثيرة وتعليق سريع يجعل المهام
            # المؤجلة تصل بعد بدء الإغلاق فعلًا تحت الحمل.
            for c, hold in enumerate((2, 4, 2)):
                run = HostRun(display, base + [
                    "--hold-seconds=%d" % hold, "--tabs=24",
                    "--url-template=http://127.0.0.{i1}:%d/tab?i={i}" % PORT,
                    "--suspend-idle-seconds=1",
                ], label="close-race-%d" % c)
                code, out, to = run.wait(90)
                summ = run.summary()
                PHASES.append(summ)
                check("close-race cycle %d clean (no -11)" % c,
                      code == 0 and not to and not crash_markers(out)
                      and "WINDOW_DESTROYED" in out,
                      "code=%s timeout=%s hold=%ds opened=%d "
                      "suspended=%d leftover=%s" % (
                          code, to, hold, out.count("TAB_OPENED"),
                          out.count("TAB_SUSPENDED"),
                          summ.get("leftover_children")))

        if want("private"):
            # 4) خاصة/عادية متزامنتان + عزل
            priv_s = 60 if QUICK else 120
            t0 = time.time()
            normal = HostRun(display, base + [
                "--hold-seconds=%d" % priv_s, "--tabs=8",
                "--url-template=http://127.0.0.{i1}:%d/tab?i={i}" % PORT,
            ], label="normal-concurrent")
            private = HostRun(display, [
                "--width=1280", "--height=800", "--lang=ar", "--no-restore",
                "--profile-dir=" + PROFILE, "--private",
                "--hold-seconds=%d" % priv_s, "--tabs=6",
                "--url=http://127.0.0.1:%d/private-set" % PORT,
            ], label="private-concurrent")
            pcode, pout, pto = private.wait(priv_s + 90)
            ncode, nout, nto = normal.wait(priv_s + 90)
            PHASES.append(normal.summary())
            PHASES.append(private.summary())
            check("private+normal concurrent clean",
                  pcode == 0 and ncode == 0 and not pto and not nto
                  and not crash_markers(pout + nout),
                  "private=%s normal=%s" % (pcode, ncode))
            check("private beacons flowed",
                  beacon_count("/pulse?tag=private", t0) >= 3)
            # بعد الإغلاق: العادية لا ترى كوكي/تخزين الخاصة
            # ولا أثر في السجل. TEAM11: احتجاز 30ث (كان 14)
            # ونبضة صدى متكررة، وإعادة واحدة بمضيف جديد إن
            # غاب الصدى كليًا تحت الحمل؛ ظهور العلامة في أي
            # صدى فشل فوري لا إعادة بعده.
            echoes = []
            echo_attempts = 0
            for attempt in range(2):
                echo_attempts = attempt + 1
                t1 = time.time()
                run = HostRun(display, base + [
                    "--hold-seconds=30",
                    "--url=http://127.0.0.1:%d/echo" % PORT],
                    label="echo-after-private-%d" % attempt)
                code, out, to = run.wait(110)
                PHASES.append(run.summary())
                with BEACON_LOCK:
                    echoes = [p for t, p in BEACONS
                              if p.startswith("/echo-state") and t >= t1]
                if echoes:
                    break
            check("private marker not visible to normal profile",
                  bool(echoes) and all(
                      "PRIVATE-MARKER" not in e for e in echoes),
                  (echoes[-1] if echoes else "no echo")
                  + " attempts=%d echoes=%d" % (echo_attempts,
                                               len(echoes)))
            hist = read_profile("history.txt")
            check("private URL not in normal history",
                  "private-set" not in hist)

        if want("restore"):
            # 5) دورات إعادة تشغيل واستعادة جلسة (بلا نمو غير محدود)
            # أولًا جلسة معروفة: 10 تبويبات ثم إغلاق نظيف
            run = HostRun(display, base + [
                "--hold-seconds=30", "--tabs=10",
                "--url-template=http://127.0.0.{i1}:%d/restore-tab?i={i}" % PORT,
            ], label="session-seed")
            code, out, to = run.wait(120)
            PHASES.append(run.summary())
            sess_sizes = []
            for c in range(4):
                run = HostRun(display, [
                    "--width=1280", "--height=800", "--lang=ar",
                    "--profile-dir=" + PROFILE, "--hold-seconds=25",
                ], label="restore-cycle-%d" % c)
                code, out, to = run.wait(110)
                PHASES.append(run.summary())
                sess = read_profile("session.txt")
                sess_sizes.append(len([l for l in sess.splitlines() if l.strip()]))
                check("restore cycle %d clean" % c,
                      code == 0 and not to and not crash_markers(out),
                      "code=%s session_lines=%s" % (code, sess_sizes[-1]))
            # المعيار نفسه بلا تخفيف (<=2)، وفوقه حد
            # نظري صريح: ترويسة + 10 تبويبات + لكل
            # تبويب سطر nav و50 nave كحد أقصى.
            check("session size stable across restarts",
                  max(sess_sizes) - min(sess_sizes) <= 2,
                  "sizes=%s" % sess_sizes)
            check("session size within nav cap bound",
                  max(sess_sizes) <= 1 + 10 + 10 * (1 + 50),
                  "sizes=%s bound=%d" % (sess_sizes, 1 + 10 + 10 * 51))
            hist_size = os.path.getsize(os.path.join(PROFILE, "history.txt")) \
                if os.path.exists(os.path.join(PROFILE, "history.txt")) else 0
            dl_size = os.path.getsize(os.path.join(PROFILE, "downloads.txt")) \
                if os.path.exists(os.path.join(PROFILE, "downloads.txt")) else 0
            print("PROFILE history_bytes=%d downloads_bytes=%d" % (hist_size,
                                                                   dl_size))
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(timeout=10)
        except Exception:
            xvfb.kill()
        server.shutdown()
        raw["checks"] = [{"name": n, "ok": ok, "detail": d}
                         for n, ok, d in RESULTS]
        raw["beacon_total"] = len(BEACONS)
        raw["loadavg_end"] = os.getloadavg()
        raw["finished_unix"] = int(time.time())
        out_path = OUT_PATH or os.path.join(
            tempfile.gettempdir(), "onyx-probe-results",
            "soak-results.json")
        os.makedirs(os.path.dirname(os.path.abspath(out_path)),
                    exist_ok=True)
        with open(out_path, "w") as f:
            json.dump(raw, f, ensure_ascii=False, indent=1)
        print("RAW %s" % out_path, flush=True)
    fails = [n for n, ok, _ in RESULTS if not ok]
    print("SOAK %d PASS / %d FAIL %s" % (len(RESULTS) - len(fails),
                                          len(fails), fails))
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
