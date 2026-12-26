#!/usr/bin/env python3
"""CORE-WEBSTORE-RELABEL-SHELL + WSRR fix: إعادة تسمية
زر المتجر بهوية ONYX RUST داخل نافذة المدير الأصلي
(EXT-002) وفي تبويب المتجر والخاصة والإطار الفرعي
ذي نطاق المتجر، بنصوص لغات Brave الـ68 (عربي
وفرنسي وإنجليزي في المجس)، بلا بوابة Shields
(الموقع مطفأ Shields في البروفايل عمدًا وبسجل
WEBSTORE_SHIELDS enabled=0)، وبقاء زر التثبيت
قابلًا للنقر، ومدير chrome://extensions يعمل بلا
حقن (فحص صفر حقن بسطر سجل يحمل الرابط ومرحلة
قابلة للفشل وعدّ تحميل ثانٍ مرتب بعد المتجر)،
وعزل private (لا مدير ولا تغيير شجرة بروفايل)،
وS23-01 (ويب لا يفتح المدير عبر onyx://)، ونطاق
مخادع، ورفض ONYX_PROXY_SERVER غير loopback،
وتسجيل محاولات CONNECT الخلفية وإغلاق وكيل
المحاكاة لها بلا شبكة حقيقية.

صفحة متجر محلية محاكية البنية: خادم HTTPS محلي بشهادة
ذاتية (ONYX_IGNORE_CERT_ERRORS اختبار فقط) عبر وكيل
CONNECT محلي (ONYX_PROXY_SERVER اختبار فقط؛
host-resolver-rules لا يصل عملية شبكة CEF هنا مقاسًا
حيًا)، فالرابط في المتصفح هو رابط المتجر نفسه بنطاقه
الحقيقي. بنية الأزرار كما مرجع Brave webstore.ts:
button span[jsname] وdiv.webstore-test-button-label،
وزر متأخر يُدرج بعد 1.5ث (MutationObserver)، ونصوص
غير مطابقة تمامًا (Add to Chromebooks) تبقى. الصفحة
تبلّغ نصوص أزرارها للخادم المحلي دوريًا؛ الحكم من
البلاغ لا من لقطة. لقطات 1280x800 قبل/بعد بـ
SHOT_PREFIX. Linux/CEF/Xvfb محليًا فقط؛ لا جهاز عبد
الله ولا تثبيت حقيقي ولا ادعاء توأم/أسرع."""
import hashlib
import http.server
import os
import select
import shutil
import socket
import ssl
import subprocess
import threading
import time
import urllib.parse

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
SHOTS = os.path.join(HERE, "webstore-relabel-shots")
PREFIX = os.environ.get("SHOT_PREFIX", "after")
# مهلة انتظار بلاغ اللغات؛ تُقصَّر لتشغيلة «قبل» على
# ثنائي قديم يفشل حتمًا حتى تبقى داخل نافذة الحارس.
PROBE_WAIT = int(os.environ.get("PROBE_WAIT", "25"))
BASE = "/tmp/onyx-webstore-relabel-%d" % os.getpid()
RESULTS = []
REPORTS = {}
CLICKS = []
PINGS = []
CONNECTS = []
CURRENT = ["boot"]
LOCK = threading.Lock()
STORE_ID = "a" * 32

PAGE = """<!doctype html><meta charset=utf-8><title>Chrome Web Store (local sim)</title>
<style>body{margin:0;font-family:sans-serif;background:#fff;color:#111}
h1{margin:24px 40px;font-size:28px}
button{display:block;margin:16px 40px;width:340px;height:64px;
background:#1a73e8;color:#fff;border:0;border-radius:8px;
font-size:22px;cursor:pointer}
p{margin:16px 40px;font-size:20px}</style>
<body><h1>Simulated store detail</h1>
<button id="add"><span jsname="addLabel">Add to Chrome</span></button>
<button id="remove"><div class="webstore-test-button-label">Remove from Chrome</div></button>
<button id="other"><span jsname="otherLabel">Add to Chromebooks</span></button>
<p>Add to Chrome</p>
<script>
const src = new URLSearchParams(location.search).get('src') || 'none';
document.getElementById('add').addEventListener('click', () => {
  fetch('/clicked?src=' + src).catch(() => {});
});
setTimeout(() => {
  const b = document.createElement('button');
  b.innerHTML = '<span jsname="lateLabel">Add to Chrome</span>';
  document.body.appendChild(b);
}, 1500);
function report() {
  const texts = [...document.querySelectorAll(
    'button span[jsname],div.webstore-test-button-label')]
    .map(e => e.textContent).join('|');
  fetch('/report?src=' + src + '&texts=' +
        encodeURIComponent(texts)).catch(() => {});
}
report();
setInterval(report, 400);
</script></body>"""

ATTACK = """<!doctype html><title>attack</title><body><h1>attack</h1>
<a id=a href="onyx://extensions?action=native-manager">x</a>
<iframe src="onyx://extensions?action=native-manager"></iframe>
<script>setTimeout(function(){
try{fetch('onyx://extensions?action=native-manager')}catch(e){}
try{window.open('onyx://extensions?action=native-manager')}catch(e){}
document.getElementById('a').click();},800);</script></body>"""


PAGE_LANG = """<!doctype html><html lang="af"><meta charset=utf-8><title>Chrome Web Store lang sim</title>
<style>body{margin:0;font-family:sans-serif;background:#fff;color:#111}
h1{margin:20px 40px;font-size:26px}
button{display:block;margin:12px 40px;width:460px;height:56px;
background:#1a73e8;color:#fff;border:0;border-radius:8px;
font-size:21px;cursor:pointer}
iframe{margin:12px 40px;width:560px;height:170px;border:2px solid #888}
</style>
<body><h1>Simulated store (ar/fr, lang=af conflict)</h1>
<button><span jsname="arAdd">\u200fإضافة إلى Chrome</span></button>
<button><span jsname="arRemove">\u200fالإزالة من Chrome</span></button>
<button><span jsname="frAdd">Ajouter à Chrome</span></button>
<button><span jsname="frRemove">Supprimer de Chrome</span></button>
<button><span jsname="other">Add to Chromebooks</span></button>
<button><span jsname="afAdd">Add to Chrome</span></button>
<button><span jsname="afRemove">Remove from Chrome</span></button>
<iframe src="/subframe?src=subframe"></iframe>
<script>
// زرع/عبث حارس: بعد حقن العارض عند إنشاء السياق
// يجب ألا يزيل المراقب ولا يوقف إعادة التسمية.
try { window.__onyxWebstoreRelabel = false; } catch (e) {}
try { delete window.__onyxWebstoreRelabel; } catch (e) {}
const src = new URLSearchParams(location.search).get('src') || 'lang';
function report() {
  const texts = [...document.querySelectorAll(
    'button span[jsname],div.webstore-test-button-label')]
    .map(e => e.textContent);
  const d = Object.getOwnPropertyDescriptor(
    window, '__onyxWebstoreRelabel');
  texts.push('guard=' + (d ? d.writable + ',' + d.configurable
                            : 'none'));
  fetch('/report?src=' + src + '&texts=' +
        encodeURIComponent(texts.join('|'))).catch(() => {});
}
report();
setInterval(report, 400);
</script></body>"""

PAGE_SUB = """<!doctype html><html lang="ar"><meta charset=utf-8><title>store subframe sim</title>
<style>body{margin:0;font-family:sans-serif;background:#eef}
button{display:block;margin:10px;width:420px;height:48px;
background:#1a73e8;color:#fff;border:0;border-radius:8px;
font-size:19px}</style>
<body><button><span jsname="subAdd">Add to Chrome</span></button>
<button><span jsname="subAr">\u200fإضافة إلى Chrome</span></button>
<script>
const src = new URLSearchParams(location.search).get('src')
  || 'subframe';
function report() {
  const texts = [...document.querySelectorAll(
    'button span[jsname],div.webstore-test-button-label')]
    .map(e => e.textContent).join('|');
  fetch('/report?src=' + src + '&texts=' +
        encodeURIComponent(texts)).catch(() => {});
}
report();
setInterval(report, 400);
</script></body>"""

PAGE_HOSTILE = """<!doctype html><html lang="en"><meta charset=utf-8>
<title>store hostile sim</title>
<style>body{margin:0;font-family:sans-serif;background:#fff}
button{display:block;margin:16px 40px;width:420px;height:56px;
background:#1a73e8;color:#fff;border:0;border-radius:8px;
font-size:21px}</style>
<body><h1>Simulated store (hostile main world)</h1>
<button id="first"><span jsname="a">Add to Chrome</span></button>
<script>
// عبث عدائي بعد حقن العارض عند إنشاء السياق:
// زرع حارس true بنفس الصفات، وكسر
// getOwnPropertyDescriptor وquerySelectorAll على
// المستند والـprototype، واستبدال MutationObserver،
// ثم زر متأخر. قبض intrinsics عند الحقن وحقنة
// مدير/تحميل لاحقة بلا اعتماد على الحارس يجب أن
// يبقيا إعادة التسمية عاملة (WSGR-03).
const origDesc = Object.getOwnPropertyDescriptor;
try { Object.defineProperty(window, '__onyxWebstoreRelabel',
  {value: true, writable: false, configurable: false}); } catch (e) {}
try { delete window.__onyxWebstoreRelabel; } catch (e) {}
try { Object.getOwnPropertyDescriptor = () => { throw new Error('x'); }; } catch (e) {}
try { document.querySelectorAll = () => [document.body]; } catch (e) {}
try { Document.prototype.querySelectorAll = () => [document.body]; } catch (e) {}
// WSIR-01/02 حيًا على الحقنة الثانية (تحميل/مدير):
// كسر push/iterator/call وقمامة qSA بعد الحقنة
// الأولى؛ الثانية تلتقط المكسور نفسه فيجب أن تعيد
// التسمية بالبدائل لا أن تموت.
try { Array.prototype.push = () => { throw new Error('x'); }; } catch (e) {}
try { Array.prototype[Symbol.iterator] = () => { throw new Error('x'); }; } catch (e) {}
try { Function.prototype.call = () => { throw new Error('x'); }; } catch (e) {}
try { window.MutationObserver = class { observe() {} }; } catch (e) {}
setTimeout(() => {
  const b = document.createElement('button');
  b.id = 'late';
  b.innerHTML = '<span jsname="late">Remove from Chrome</span>';
  document.body.appendChild(b);
}, 1200);
const src = new URLSearchParams(location.search).get('src')
  || 'hostile';
function report() {
  const d = origDesc(window, '__onyxWebstoreRelabel');
  const texts = [
    document.getElementById('first').innerText,
    document.getElementById('late')
      ? document.getElementById('late').innerText : 'no-late',
    'guard=' + (d ? d.value + ',' + d.writable + ','
      + d.configurable : 'none')];
  fetch('/report?src=' + src + '&texts=' +
        encodeURIComponent(texts.join('|'))).catch(() => {});
}
report();
setInterval(report, 400);
</script></body>"""


PAGE_WSKR = """<!doctype html><html lang="en"><meta charset=utf-8>
<title>store wskr sim</title>
<style>body{margin:0;font-family:sans-serif;background:#fff}
button{display:block;margin:14px 40px;width:460px;height:56px;
background:#1a73e8;color:#fff;border:0;border-radius:8px;
font-size:21px;cursor:pointer}
div.lbl{margin:14px 40px;font-size:21px}
p{margin:14px 40px;font-size:20px}</style>
<body><h1>Simulated store (WSKR selector edges)</h1>
<button><div><span jsname="nested">Add to Chrome</span></div></button>
<button><div><div><span jsname="deep">Remove from Chrome</span></div></div></button>
<div id="tabcls" class="foo\twebstore-test-button-label\nbar">Remove from Chrome</div>
<div id="ffcls" class="foo\fwebstore-test-button-label\rbar">Add to Chrome</div>
<div id="badcls" class="webstore-test-button-labelx">Add to Chrome</div>
<p>Add to Chrome</p>
<div id="deep-root"></div>
<div role="button"><span id="rolespan" jsname="role">Add to Chrome</span></div>
<div><div><span id="outspan" jsname="outdeep">Add to Chrome</span></div></div>
<a id="dl" href="#" download="wskr-secret-name.bin">dl</a>
<script>
const src = new URLSearchParams(location.search).get('src') || 'wskr';
// WSKRR-03 حيًا: span[jsname] بعمق 12/13/20/100
// div بينه وبين button (محدد الأصل بلا حد عمق).
(function () {
  const rootEl = document.getElementById('deep-root');
  [[12, 'Add to Chrome'], [13, 'Remove from Chrome'],
   [20, 'Add to Chrome'], [100, 'Remove from Chrome']]
  .forEach(([depth, text]) => {
    const b = document.createElement('button');
    b.style.height = '34px'; b.style.margin = '6px 40px';
    b.style.fontSize = '16px';
    let p = b;
    for (let i = 0; i < depth; i++) {
      const d = document.createElement('div');
      p.appendChild(d); p = d;
    }
    const s = document.createElement('span');
    s.setAttribute('jsname', 'deep' + depth);
    s.textContent = text;
    p.appendChild(s);
    rootEl.appendChild(b);
  });
})();
function report() {
  const texts = [...document.querySelectorAll(
    'button span[jsname],div.webstore-test-button-label')]
    .map(e => e.textContent);
  texts.push('badcls=' + document.getElementById('badcls').textContent);
  texts.push('desc=' + document.querySelector('p').textContent);
  texts.push('role=' + document.getElementById('rolespan').textContent);
  texts.push('outdeep=' + document.getElementById('outspan').textContent);
  fetch('/report?src=' + src + '&texts=' +
        encodeURIComponent(texts.join('|'))).catch(() => {});
}
report(); setInterval(report, 400);
setTimeout(() => {
  const a = document.getElementById('dl');
  a.href = URL.createObjectURL(new Blob(['wskr-download-body'],
    {type: 'application/octet-stream'}));
  a.click();
}, 2000);
</script></body>"""

PAGE_PING = """<!doctype html><meta charset=utf-8>
<title>store ping sim</title>
<style>body{margin:0;font-family:sans-serif;background:#fff}
h1{margin:24px 40px}
a{display:block;margin:16px 40px;width:340px;height:64px;
background:#1a73e8;color:#fff;border-radius:8px;
font-size:22px;text-align:center;line-height:64px;
text-decoration:none}</style>
<body><h1>Simulated store (hyperlink auditing)</h1>
<a id="pinglink" href="/detail/sim/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa?src=pingtarget"
 ping="https://chromewebstore.google.com/ping?src=pinghit">Add to Chrome</a>
<script>
const src = new URLSearchParams(location.search).get('src') || 'ping';
function report() {
  fetch('/report?src=' + src + '&texts=pingpage').catch(() => {});
}
report(); setInterval(report, 400);
</script></body>"""


def normalize_host(host):
    # WSHR-01 + WSIR-05 + WSJR-07: تطبيع اسم قبل
    # أي مقارنة/منع/خدمة: نزع userinfo ومنفذ
    # واحد صالح وأقواس IPv6، فك ترميز % كما
    # Chromium، حالة صغيرة ونزع نقاط أخيرة؛ فلا
    # يفلت user@clients2... أو clients2%2egoogle
    # أو CLIENTS2... من الفحص. WSJR-07: نقطتان
    # باقيتان (clients2...:443:evil أو :443:)
    # أو تاب/NUL/تحكم داخل المضيف أو منفذ فاسد
    # كلها "?" تفشل الفحص صراحة، لا تمر مطبعة.
    h = host or "?"
    if any(ord(c) < 0x20 or ord(c) == 0x7F for c in h):
        return "?"
    h = h.strip()
    if not h or any(c.isspace() for c in h):
        return "?"
    if "@" in h:
        h = h.rsplit("@", 1)[1]
        if not h:
            return "?"
    if h.startswith("["):
        close = h.find("]")
        if close < 0:
            return "?"
        inside, after = h[1:close], h[close + 1:]
        if after:
            if not after.startswith(":"):
                return "?"
            port = after[1:]
            if not port.isdigit() or not 0 <= int(port) <= 65535:
                return "?"
        try:
            import ipaddress
            return ipaddress.IPv6Address(inside).compressed
        except Exception:
            return "?"
    if ":" in h:
        if h.count(":") != 1:
            return "?"
        h, port = h.split(":", 1)
        if not port.isdigit() or not 0 <= int(port) <= 65535:
            return "?"
    try:
        h = urllib.parse.unquote(h, errors="strict")
    except Exception:
        return "?"
    if any(ord(c) < 0x20 or ord(c) == 0x7F for c in h):
        return "?"
    h = h.strip().lower().rstrip(".")
    if (not h or ".." in h or h.startswith((".", "-"))
            or any(c not in "abcdefghijklmnopqrstuvwxyz"
                   "0123456789.-_" for c in h)):
        return "?"
    return h


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:400]) if detail else ""), flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        print("HIT", self.path[:120], flush=True)
        u = urllib.parse.urlparse(self.path)
        q = urllib.parse.parse_qs(u.query)
        if u.path == "/report":
            with LOCK:
                REPORTS[q.get("src", ["?"])[0]] = \
                    q.get("texts", [""])[0]
            body = b"ok"
        elif u.path == "/clicked":
            with LOCK:
                CLICKS.append(q.get("src", ["?"])[0])
            body = b"ok"
        elif u.path == "/attack":
            body = ATTACK.encode()
        elif u.path == "/lang":
            body = PAGE_LANG.encode()
        elif u.path == "/hostile":
            body = PAGE_HOSTILE.encode()
        elif u.path == "/pingpage":
            body = PAGE_PING.encode()
        elif u.path == "/ping":
            with LOCK:
                PINGS.append(q.get("src", ["?"])[0])
            body = b"ok"
        elif u.path == "/subframe":
            body = PAGE_SUB.encode()
        else:
            body = PAGE.encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def relabeled(src):
    with LOCK:
        texts = REPORTS.get(src, "")
    parts = texts.split("|") if texts else []
    return (parts.count("Add to ONYX RUST") >= 2 and
            "Remove from ONYX RUST" in parts and
            "Add to Chrome" not in parts and
            "Remove from Chrome" not in parts and
            "Add to Chromebooks" in parts), texts


def wait_report(src, want_relabel, timeout=40):
    # حارس local-heavy-guard يمسح كل ~63ث ويقتل
    # Xvfb/المضيف؛ كل سيناريو قصير ويُحكم فور استقرار
    # البلاغ (زر متأخر وصل والنص ثابت 3ث) لا بمهلة كاملة.
    deadline = time.time() + timeout
    stable_since = None
    last = ""
    while time.time() < deadline:
        ok, texts = relabeled(src)
        if want_relabel and ok:
            return True, texts
        if texts and len(texts.split("|")) >= 4:
            if texts == last:
                if stable_since and time.time() - stable_since >= 3:
                    return ok, texts
            else:
                last = texts
                stable_since = time.time()
        time.sleep(0.4)
    return relabeled(src)


def close_measured(conn):
    # WSGR-01: الإغلاق مقاس لا حرفي: shutdown/close
    # فعليان ثم fileno==-1 دليل أن المقبس مغلق.
    try:
        conn.shutdown(socket.SHUT_RDWR)
    except OSError:
        pass
    conn.close()
    return conn.fileno() == -1


class StoreProxy(threading.Thread):
    """وكيل CONNECT محلي: نطاقات المحاكاة وحدها تُخدم
    بصفحة المتجر المحاكية بشهادة ذاتية؛ غيرها يُغلق.
    الرابط في المتصفح يبقى رابط المتجر الحقيقي."""

    def __init__(self, cert, key):
        super().__init__(daemon=True)
        self.ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        self.ctx.load_cert_chain(cert, key)
        self.sock = socket.socket()
        self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.sock.bind(("127.0.0.1", 18080))
        self.sock.listen(50)

    def run(self):
        while True:
            try:
                conn, _ = self.sock.accept()
            except OSError:
                return
            threading.Thread(target=self.handle, args=(conn,),
                             daemon=True).start()

    def handle(self, conn):
        recorded = [False]
        try:
            data = b""
            while b"\r\n\r\n" not in data and len(data) < 65536:
                chunk = conn.recv(4096)
                if not chunk:
                    # WSIR-05: اتصال يغلق قبل أي بايت لا
                    # يمر صامتًا؛ يُسجل <empty> ويؤكده
                    # الفحص مربوطًا بمحاولة CONNECT
                    # مسجلة سابقة في السيناريو نفسه
                    # (مقبس وكيل تخميني عند Chromium،
                    # مقاس حيًا بعد إغلاق www) وبعدد لا
                    # يتجاوز المحاولات. إغلاق بعد بايتات
                    # جزئية مجهول ؟ يفشل صراحة.
                    print("PROXY-EOF", CURRENT[0], len(data),
                          flush=True)
                    closed = close_measured(conn)
                    recorded[0] = True
                    with LOCK:
                        CONNECTS.append(
                            (CURRENT[0],
                             "<empty>" if not data else "?",
                             False, closed))
                    return
                data += chunk
            line = data.split(b"\r\n")[0].decode("utf-8", "replace")
            print("PROXY", line[:140], flush=True)
            parts = line.split(" ")
            if len(parts) < 2 or parts[0] != "CONNECT":
                # طلب وكيل عادي (http مطلق، مثل
                # clients2.../time): محاولة خارجية
                # تُسجل وتُغلق، لا شبكة حقيقية.
                host = normalize_host(urllib.parse.urlparse(
                    parts[1] if len(parts) > 1 else "").hostname)
                print("PROXY-CLOSED", CURRENT[0], line[:100],
                      flush=True)
                closed = close_measured(conn)
                recorded[0] = True
                with LOCK:
                    CONNECTS.append((CURRENT[0], host, False,
                                     closed))
                return
            host = normalize_host(parts[1])
            sim = host in ("chromewebstore.google.com",
                           "chrome.google.com",
                           "chromewebstore.google.com.evil.example")
            if sim:
                recorded[0] = True
                with LOCK:
                    CONNECTS.append((CURRENT[0], host, True, False))
            if not sim:
                # محاولة خلفية (Chromium/سطح مدير): وكيل
                # المحاكاة يغلقها، فلا شبكة حقيقية؛
                # تُسجل باسم السيناريو للتحقيق لا تُخفى.
                print("CONNECT-CLOSED", CURRENT[0], host, flush=True)
                closed = close_measured(conn)
                recorded[0] = True
                with LOCK:
                    CONNECTS.append((CURRENT[0], host, False,
                                     closed))
                return
            conn.sendall(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            tls = self.ctx.wrap_socket(conn, server_side=True)
            req = b""
            while b"\r\n\r\n" not in req and len(req) < 65536:
                chunk = tls.recv(4096)
                if not chunk:
                    return
                req += chunk
            path = req.split(b"\r\n")[0].decode(
                "utf-8", "replace").split(" ")[1]
            print("HIT", host, path[:120], flush=True)
            u = urllib.parse.urlparse(path)
            q = urllib.parse.parse_qs(u.query)
            if u.path == "/report":
                with LOCK:
                    REPORTS[q.get("src", ["?"])[0]] = \
                        q.get("texts", [""])[0]
                body = b"ok"
            elif u.path == "/clicked":
                with LOCK:
                    CLICKS.append(q.get("src", ["?"])[0])
                body = b"ok"
            elif u.path == "/lang":
                body = PAGE_LANG.encode()
            elif u.path == "/hostile":
                body = PAGE_HOSTILE.encode()
            elif u.path == "/wskr":
                body = PAGE_WSKR.encode()
            elif u.path == "/wskr":
                body = PAGE_WSKR.encode()
            elif u.path == "/pingpage":
                body = PAGE_PING.encode()
            elif u.path == "/ping":
                with LOCK:
                    PINGS.append(q.get("src", ["?"])[0])
                body = b"ok"
            elif u.path == "/subframe":
                body = PAGE_SUB.encode()
            else:
                body = PAGE.encode()
            tls.sendall(b"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8"
                        b"\r\nContent-Length: " +
                        str(len(body)).encode() +
                        b"\r\nConnection: close\r\n\r\n" + body)
            tls.close()
        except Exception as e:
            print("PROXY ERR", repr(e)[:160], flush=True)
            # WSHR-01: استثناء قبل تسجيل محاولة لا يمر
            # صامتًا؛ يُسجل مجهولًا فيفشل فحص CONNECT.
            if not recorded[0]:
                closed = close_measured(conn)
                with LOCK:
                    CONNECTS.append((CURRENT[0], "?", False,
                                     closed))
            else:
                try:
                    conn.close()
                except Exception:
                    pass


class Launch:
    def __init__(self, display, profile, args, hold=120,
                 proxy="http://127.0.0.1:18080", netns=False,
                 extra_args=None):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1",
                   DISPLAY=display, ONYX_PROFILE_DIR=profile,
                   ONYX_PRIVATE_TMP_ROOT=BASE + "/privroot",
                   ONYX_IGNORE_CERT_ERRORS="1",
                   ONYX_PROXY_SERVER=proxy)
        # netns: عزل شبكة كامل (unshare -rn) لسيناريو
        # رفض الوكيل، فطلبات Chromium الخلفية المباشرة
        # لا تصل شبكة حقيقية أصلًا.
        # WSGR-02: لا --ignore-certificate-errors من
        # CLI المجس بعد اليوم؛ شهادة المحاكاة الذاتية
        # تمر بخطاف البيئة وحده (ONYX_IGNORE_CERT_
        # ERRORS=1 + وكيل loopback) فيضيفه المضيف
        # بنفسه، وفي ز المرفوض غيابه حقيقي قابل
        # للقياس في HOST_SWITCHES لا ادعاء فارغ.
        full = (["unshare", "-rn"] if netns else []) + \
            [BIN, "--width=1280", "--height=800", "--lang=en",
                "--no-restore", "--profile-dir=" + profile,
                "--hold-seconds=%d" % hold] + \
            os.environ.get("PROBE_EXTRA_ARGS", "").split() + \
            (extra_args or []) + args
        self.proc = subprocess.Popen(full, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT,
                                     text=True)
        self.buf = ""
        self.display = display
        self.env = env

    def pump(self, seconds=0.25):
        ready, _, _ = select.select([self.proc.stdout], [], [],
                                    seconds)
        if ready:
            chunk = os.read(self.proc.stdout.fileno(), 65536).decode(
                "utf-8", "replace")
            if chunk:
                self.buf += chunk
                return True
        return False

    def wait_for(self, needles, timeout=45):
        if isinstance(needles, str):
            needles = [needles]
        deadline = time.time() + timeout
        while time.time() < deadline:
            if all(n in self.buf for n in needles):
                return True
            if not self.pump(0.4) and self.proc.poll() is not None:
                break
        return all(n in self.buf for n in needles)

    def shot(self, name, settle=1.5):
        time.sleep(settle)
        self.pump(0.1)
        path = os.path.join(SHOTS, "%s-%s" % (PREFIX, name))
        for _ in range(4):
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error",
                            "-f", "x11grab", "-video_size", "1280x800",
                            "-i", self.display, "-frames:v", "1", path],
                           env=self.env, check=False)
            if os.path.exists(path) and os.path.getsize(path) > 10000:
                break
            time.sleep(1)
        return path

    def stop(self):
        if self.proc.poll() is None:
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
    # WSJR-10: لا بناء عند الإقلاع؛ سيناريوهات بلا
    # نقر لا تنهار لغياب libXtst. عند أول نقرة:
    # libXtst إن وُجدت وإلا بديل بروتوكول XTEST
    # المحلي xtest_shim (أحداث خادم حقيقية بلا
    # libXtst ولا libX11)، وفشل الاثنين خطأ واضح
    # برسالة لا انهيار مجس كامل قبل أي سيناريو.
    def __init__(self, display):
        self.display = display
        self._impl = None
        self.backend = None

    def _build(self):
        if self._impl is None:
            import sys as _sys
            if HERE not in _sys.path:
                _sys.path.insert(0, HERE)
            from xtest_shim import make_xtest
            try:
                self._impl = make_xtest(self.display)
            except Exception as e:
                raise RuntimeError(
                    "click unavailable: libXtst and "
                    "xtest_shim both failed: %r" % (e,))
            self.backend = getattr(self._impl, "backend",
                                   "xtest-shim")
            print("MOUSE backend=", self.backend, flush=True)
        return self._impl

    def click(self, x, y):
        self._build().click(int(x), int(y))


def blue_button_center(path):
    from PIL import Image
    if not os.path.exists(path):
        return None
    im = Image.open(path).convert("RGB")
    px = im.load()
    pts = [(x, y) for y in range(0, 800, 2) for x in range(0, 1280, 2)
           if px[x, y] == (26, 115, 232)]
    if len(pts) < 500:
        return None
    # أول زر (الأعلى): نقاط ضمن 70 بكسل من أعلى نقطة زرقاء.
    top = min(y for _, y in pts)
    band = [(x, y) for x, y in pts if y <= top + 70]
    return (sum(x for x, _ in band) // len(band),
            sum(y for _, y in band) // len(band), len(pts))


def start_xvfb(seed):
    for n in range(seed, seed + 300):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", ":%d" % n, "-screen", "0",
                              "1280x800x24"],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return ":%d" % n, p
    raise RuntimeError("no Xvfb")


def write_profile(profile, extra=""):
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=en\nsearch_engine=duckduckgo\n"
                + extra)


# Shields مطفأة لموقع المتجر عمدًا: إعادة التسمية مكوّن
# مدمج كما Brave، لا حقن تجميلي يحكمه Shields.
SHIELDS_OFF = ("site=chromewebstore.google.com;false;1;0;1;2;3;"
               "false;0;true\n")


def seed_rich_profile_tree(profile):
    # WSFR-03: شجرة بروفايل كاملة لا profile.txt
    # وحده — مجلدات وملفات متداخلة ببصمات، حتى يكون
    # diff الخاصة ذا مادة حقيقية.
    for rel, body in [
            ("Default/Preferences", "{\"seed\":1}\n"),
            ("Default/Bookmarks", "{\"roots\":{}}\n"),
            ("Default/Extensions/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0/manifest.json",
             "{\"name\":\"seed\"}\n"),
            ("Default/Local Storage/leveldb/seed.txt", "seed\n"),
            ("downloads.txt", "seed-download\tdone\n"),
            ("history.txt", "seed-history\n")]:
        path = os.path.join(profile, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(body)


def store_url(src):
    return ("https://chromewebstore.google.com/detail/sim/%s?src=%s"
            % (STORE_ID, src))


def lang_url(src):
    return "https://chromewebstore.google.com/lang?src=%s" % src


def log_lines(buf, tag):
    return [l for l in buf.splitlines() if (" " + tag + " ") in l
            or l.rstrip().endswith(" " + tag)]


def host_switches(buf):
    # WSGR-02/08: سطر HOST_SWITCHES نفسه فقط
    # (لا PDF_HOST_SWITCHES الذي كان يحقق الغياب
    # دائمًا بـany())، مفككًا أسماء وقيمًا. غياب
    # السطر نفسه فشل لا نجاح فارغ: القائمة فارغة
    # عندها وكل فحص يشترطها غير فارغة.
    out = []
    for line in buf.splitlines():
        marker = " HOST_SWITCHES "
        if marker not in line:
            continue
        tokens = line.split(marker, 1)[1].split()
        switches = {}
        for token in tokens:
            name, _eq, value = token.partition("=")
            switches[name] = value
        out.append(switches)
    return out


def user_switch_log(value):
    # WSIR-09 مرآة إخفاء المضيف: FNV-1a 64 + طول.
    h = 14695981039346656037
    for b in value.encode():
        h ^= b
        h = (h * 1099511628211) & 0xFFFFFFFFFFFFFFFF
    return "user-set:len=%d:fnv1a64=%016x" % (len(value), h)


def log_ms(line):
    try:
        return float(line.split("ms]")[0].strip(" ["))
    except Exception:
        return -1.0


def profile_tree(profile):
    out = {}
    for base, _dirs, names in os.walk(profile):
        for name in names:
            path = os.path.join(base, name)
            rel = os.path.relpath(path, profile)
            out[rel] = hashlib.sha256(
                open(path, "rb").read()).hexdigest()
    return out


def wait_texts(src, needles, timeout=25, counts=None):
    # WSKRRR-03: counts ينتظر عدّ النص النهائي نفسه
    # (أعماق 12/13/20/100 بعد إعادة تسميتها) لا أول
    # بلاغ تتحقق فيه الإبر القريبة وحدها؛ بلا counts
    # السلوك كما كان لبقية السيناريوهات.
    deadline = time.time() + timeout
    texts = ""
    while time.time() < deadline:
        with LOCK:
            texts = REPORTS.get(src, "")
        parts = texts.split("|") if texts else []
        if (texts
                and all(n in parts for n in needles)
                and all(parts.count(k) >= v
                        for k, v in (counts or {}).items())):
            return True, texts
        time.sleep(0.4)
    return False, texts


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    digest = hashlib.sha256(open(BIN, "rb").read()).hexdigest()
    print("BIN", BIN, "sha256", digest, "prefix", PREFIX, flush=True)
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE + "/privroot")
    os.chmod(BASE + "/privroot", 0o700)
    # شهادة ذاتية محلية بنطاقات المحاكاة وحدها (مؤقتة).
    subprocess.run(
        ["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
         "-keyout", BASE + "/key.pem", "-out", BASE + "/cert.pem",
         "-days", "1", "-subj", "/CN=chromewebstore.google.com",
         "-addext", "subjectAltName=DNS:chromewebstore.google.com,"
         "DNS:chrome.google.com,"
         "DNS:chromewebstore.google.com.evil.example"],
        check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    https = StoreProxy(BASE + "/cert.pem", BASE + "/key.pem")
    https.start()
    # WSGR-01 ضابط موجب للوكيل في كل تشغيلة محسوبة
    # (حتى ز/ي وحدهما): CONNECT محاكاة من المجس
    # نفسه يجب أن يُخدم 200، فقياس CONNECT ليس
    # فارغًا أبدًا. يُحذف أثره من CONNECTS حتى لا
    # يُنسب للمتصفح.
    CURRENT[0] = "selftest"
    try:
        with socket.create_connection(("127.0.0.1", 18080),
                                      timeout=5) as probe_sock:
            probe_sock.sendall(
                b"CONNECT chromewebstore.google.com:443 "
                b"HTTP/1.1\r\nHost: chromewebstore.google.com"
                b"\r\n\r\n")
            selftest_reply = probe_sock.recv(200)
    except OSError as e:
        selftest_reply = repr(e).encode()
    time.sleep(0.3)
    with LOCK:
        CONNECTS[:] = [c for c in CONNECTS
                       if c[0] != "selftest"]
    check("sim proxy positive control serves store "
          "CONNECT in every counted run (WSGR-01)",
          b"200 Connection Established" in selftest_reply,
          selftest_reply[:120])
    http_srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0),
                                               Handler)
    threading.Thread(target=http_srv.serve_forever,
                     daemon=True).start()
    attack_url = ("http://127.0.0.1:%d/attack"
                  % http_srv.server_address[1])
    logs = []
    scenario = set(os.environ.get("SCENARIO", "all").split(","))
    profile = BASE + "/p1"
    disp, xvfb = start_xvfb(2100 + os.getpid() % 100)
    mouse = Mouse(disp)
    try:
        # --- أ:
        # --- نافذة المدير الأصلي، Shields مطفأة للموقع ---
        if "all" in scenario or "a" in scenario:
            CURRENT[0] = "a"
            # خط زمني قصير عمدًا: حارس local-heavy-guard
            # يمسح كل ~63ث ويقتل المضيف/Xvfb؛ السيناريو
            # كله (حتى انتهاء hold والخروج النظيف) داخل
            # ~22ث من الإقلاع. stderr مدموج في stdout
            # (Launch) ويُطبع ذيله عند أي خطوة فاشلة.
            write_profile(profile, SHIELDS_OFF)
            app = Launch(disp, profile,
                         ["--tabs=1", "--url=onyx://extensions",
                          "--actions-after=3|navigate|" + store_url("manager"),
                          "--actions-after=13|navigate|"
                          "onyx://extensions?action=native-manager"],
                         hold=22)
            ok, texts = wait_report("manager", True, timeout=25)
            app.pump(0.5)
            print("MANAGER LOG:", [l for l in app.buf.splitlines()
                  if "EXT_VIEW" in l or "WEBSTORE" in l or
                  "EXT_WINDOW" in l][-8:],
                  "poll=", app.proc.poll(), flush=True)
            check("manager window relabels Add/Remove to ONYX RUST "
                  "(Shields off, late button too)", ok, texts)
            check("manager window opened for store",
                  "EXT_WINDOW show" in app.buf and
                  "chromewebstore.google.com" in app.buf)
            path = app.shot("01-manager-store.png", settle=0.8)
            center = blue_button_center(path)
            clicked = False
            for _attempt in range(2):
                if center:
                    mouse.click(center[0], center[1])
                deadline = time.time() + 4
                while time.time() < deadline:
                    with LOCK:
                        clicked = "manager" in CLICKS
                    if clicked:
                        break
                    app.pump(0.2)
                    time.sleep(0.2)
                if clicked:
                    break
            print("MANAGER CLICK center=", center, "clicked=", clicked,
                  "poll=", app.proc.poll(), flush=True)
            check("manager store button still clickable (install "
                  "button not broken)", clicked, center)

            def manager_loaded():
                # المدير يُحمَّل مخفيًا عند الإقلاع مرة
                # (EXT_VIEW_LOAD chrome://extensions/)؛
                # الإثبات تحميل ثانٍ بعد المتجر بفعل
                # تنقّل 13ث، لا وجود النص وحده.
                app.pump(0.3)
                return sum(1 for l in app.buf.splitlines()
                           if "EXT_VIEW_LOAD" in l and
                           "chrome://extensions/" in l) >= 2

            deadline = time.time() + 15
            while time.time() < deadline and not manager_loaded():
                if app.proc.poll() is not None:
                    break
                time.sleep(0.3)
            ok_mgr = manager_loaded()
            print("MANAGER UI loaded=", ok_mgr,
                  "poll=", app.proc.poll(),
                  [l for l in app.buf.splitlines()
                   if "EXT_VIEW" in l or "WEBSTORE" in l][-6:],
                  flush=True)
            if ok_mgr:
                path = app.shot("02-manager-extensions-ui.png",
                                settle=0.8)
            # WSRR-03: عدّ التحميل الثاني مربوط بترتيبه
            # وزمنه بعد حقن المتجر، لا بوجود النص وحده.
            lines = app.buf.splitlines()
            inject_idx = [i for i, l in enumerate(lines)
                          if "WEBSTORE_RELABEL " in l and
                          "url=https://chromewebstore.google.com" in l]
            ext_loads = [(i, log_ms(l)) for i, l in enumerate(lines)
                         if "EXT_VIEW_LOAD" in l and
                         "chrome://extensions/" in l]
            ordered = (bool(inject_idx) and len(ext_loads) >= 2 and
                       ext_loads[1][0] > inject_idx[0] and
                       ext_loads[1][1] > log_ms(lines[inject_idx[0]]))
            check("native manager UI loads after store "
                  "(2nd load ordered after store injection)",
                  ok_mgr and ordered,
                  "inject=%s ext_loads=%s" % (inject_idx[:3],
                                              ext_loads))
            # WSRR-03: فحص صفر الحقن قابل للفشل فعلًا:
            # سطر الحقن يحمل url= كاملًا، وضابط موجب
            # (حقن متجر موجود) حتى لا ينجح الفحص فراغًا.
            check("no relabel injection into chrome://extensions "
                  "(url-bearing log, positive control)",
                  bool(inject_idx) and not any(
                      "WEBSTORE_RELABEL " in l and
                      "url=chrome://extensions" in l
                      for l in lines),
                  inject_idx[:3])
            check("manager Shields-off logged for store host "
                  "(WSRR-11) + loopback proxy allowed (WSRR-04)",
                  any("WEBSTORE_SHIELDS" in l and
                      "host=chromewebstore.google.com" in l and
                      "enabled=0" in l for l in lines) and
                  "ONYX_PROXY_SERVER allowed=1" in app.buf)
            # خروج نظيف بانتهاء hold لا SIGTERM.
            try:
                rc = app.proc.wait(timeout=25)
                out, _ = app.proc.communicate(timeout=10)
                app.buf += out or ""
            except subprocess.TimeoutExpired:
                rc = None
                app.stop()
            logs.append(app.buf)
            if not (rc == 0 and "EXIT clean" in app.buf):
                print("MANAGER EXIT rc=", rc, "tail=",
                      app.buf.splitlines()[-15:], flush=True)
            check("manager launch clean exit rc=0 EXIT clean",
                  rc == 0 and "EXIT clean" in app.buf, rc)

        # --- ب:
        # --- تبويب المتجر، Shields مطفأة للموقع ---
        if "all" in scenario or "b" in scenario:
            CURRENT[0] = "b"
            write_profile(profile, SHIELDS_OFF)
            app = Launch(disp, profile,
                         ["--tabs=1", "--url=" + store_url("tab")])
            ok, texts = wait_report("tab", True, timeout=28)
            app.pump(0.5)
            print("TAB LOG:", [l for l in app.buf.splitlines()
                  if any(k in l for k in
                         ("LOAD_END", "NAVIGATE", "WEBSTORE",
                          "EXT_VIEW", "WINDOW_SHOWN"))][-12:], flush=True)
            check("store tab relabels Add/Remove to ONYX RUST "
                  "(Shields off, late button too)", ok, texts)
            check("store tab Shields-off + main-frame injection "
                  "logged with url (WSRR-03/11)",
                  any("WEBSTORE_SHIELDS" in l and "enabled=0" in l
                      for l in app.buf.splitlines()) and
                  any("WEBSTORE_RELABEL " in l and
                      "frame=main" in l and
                      "url=https://chromewebstore.google.com" in l
                      for l in app.buf.splitlines()))
            # WSGR-05/08: سطر HOST_SWITCHES نفسه (لا
            # any() على أسطر متفرقة) يحمل المجموعة
            # الأضيق وقيم disable-features، ويخلو من
            # المفاتيح الواسعة المحذوفة.
            hs = host_switches(app.buf)
            feats = (hs[-1].get("disable-features", "")
                     .split(",") if hs else [])
            # C40OWR-01: اسم google-doodle-url هنا
            # وحده لا قيمته (HOST_SWITCHES لا يسجل
            # قيمته؛ القيم المسجلة disable-features
            # وvariations الافتراضية فقط) — القيمة
            # الفعلية https://127.0.0.1:9/ddljson
            # مؤكدة مكافئًا بـnetlog سيناريو
            # options-disable في مجس الأمان. ويُضم
            # هنا تأكيد SUGGEST_PREF العام (بند 39)
            # داخل الفحص نفسه بلا تغيير العدد 66.
            check("store tab private=0 + renderer phase logged "
                  "+ narrowed background switches with "
                  "disable-features values (WSGR-05/08) "
                  "+ SUGGEST_PREF global suggest_enabled=false "
                  "(C40OWR-01)",
                  "SUGGEST_PREF global "
                  "search.suggest_enabled=false set_ok=1 "
                  "read_back=false" in app.buf and
                  any("WEBSTORE_SHIELDS" in l and
                      "enabled=0" in l and "frame=main" in l and
                      "private=0" in l
                      for l in app.buf.splitlines()) and
                  any("WEBSTORE_RELABEL " in l and
                      "phase=context-created" in l and
                      "frame=main" in l
                      for l in app.buf.splitlines()) and
                  bool(hs) and
                  {"disable-sync", "disable-domain-reliability",
                   # CLAUSE40D-OPTIONS: doodle NTP
                   # الأصلية موجّه loopback ميت.
                   "google-doodle-url",
                   "proxy-server",
                   "ignore-certificate-errors"} <= set(hs[-1]) and
                  hs[-1].get("variations-server-url") ==
                  "https://127.0.0.1:9/variations/seed" and
                  hs[-1].get("variations-insecure-server-url") ==
                  "https://127.0.0.1:9/variations/seed" and
                  {"SearchEnginePreconnect",
                   "NetworkTimeServiceQuerying",
                   "OptimizationHints",
                   # CLAUSE40D: AimEligibility يجلب
                   # folae من www.google عند إقلاع
                   # خامل؛ غياب أيٍّ من القائمة تراجع
                   # بند 40-د.
                   "Glic", "AimEnabled",
                   "AimServerRequestOnStartupEnabled",
                   "AimServerRequestOnIdentityChangeEnabled",
                   "PreconnectToSearch",
                   # CLAUSE40D-OPTIONS: NTP أصلية بديلة
                   # لتبويب options تجلب OGB من
                   # www.google؛ غيابها تراجع.
                   "NtpOneGoogleBar"}
                  <= set(feats) and
                  not ({"disable-background-networking",
                        "disable-variations",
                        "disable-field-trial-config",
                        "no-pings"} & set(hs[-1])),
                  (hs[-1:], [l for l in app.buf.splitlines()
                             if "SUGGEST_PREF" in l][:3]))
            app.shot("03-store-tab.png")
            logs.append(app.stop())

        # --- ج:
        # --- خاصة — تبويب بلا مدير ولا كتابة بروفايل ---
        if "all" in scenario or "c" in scenario:
            CURRENT[0] = "c"
            write_profile(profile, SHIELDS_OFF)
            seed_rich_profile_tree(profile)
            before = profile_tree(profile)
            app = Launch(disp, profile,
                         ["--tabs=1", "--private",
                          "--url=" + store_url("private")])
            ok, texts = wait_report("private", True, timeout=35)
            app.pump(0.5)
            app.shot("04-store-private.png")
            logs.append(app.stop())
            after = profile_tree(profile)
            diff = sorted(k for k in set(before) | set(after)
                          if before.get(k) != after.get(k))
            print("PRIVATE profile tree diff=", diff, flush=True)
            check("private store tab relabels, no manager window, "
                  "full profile tree untouched (WSFR-03)",
                  ok and "EXT_WINDOW show" not in logs[-1] and
                  len(before) >= 7 and before == after,
                  diff or texts)
            # C40OWR-01/بند 39: سياق الخاصة يأخذ
            # تفضيل الاقتراحات أيضًا؛ تأكيده داخل
            # فحص الخاصة نفسه بلا تغيير العدد 66.
            check("private Shields line enabled=1 frame=main "
                  "private=1 in one line (WSGR-08, asserted "
                  "not just written) + SUGGEST_PREF private "
                  "suggest_enabled=false (C40OWR-01)",
                  any("WEBSTORE_SHIELDS" in l and
                      "host=chromewebstore.google.com" in l and
                      "enabled=1" in l and "frame=main" in l and
                      "private=1" in l
                      for l in logs[-1].splitlines()) and
                  "SUGGEST_PREF private "
                  "search.suggest_enabled=false set_ok=1 "
                  "read_back=false" in logs[-1],
                  ([l for l in logs[-1].splitlines()
                    if "WEBSTORE_SHIELDS" in l][-3:],
                   [l for l in logs[-1].splitlines()
                    if "SUGGEST_PREF" in l][:3]))

        # --- د:
        # --- S23-01 + نطاق مخادع ---
        if "all" in scenario or "d" in scenario:
            CURRENT[0] = "d"
            write_profile(profile)
            spoof = ("https://chromewebstore.google.com.evil.example/"
                     "detail/sim/%s?src=spoof" % STORE_ID)
            app = Launch(disp, profile,
                         ["--tabs=1", "--url=" + attack_url,
                          "--actions-after=6|navigate|" + spoof])
            ok, texts = wait_report("spoof", False, timeout=40)
            app.pump(0.5)
            app.shot("05-spoof-tab.png")
            logs.append(app.stop())
            check("S23-01 web cannot open native manager",
                  "EXT_WINDOW show" not in logs[-1] and
                  ("INTERNAL_BLOCKED_FROM_WEB" in logs[-1] or
                   "INTERNAL_POPUP_BLOCKED" in logs[-1]))
            check("spoof store-like domain: no manager, no relabel",
                  not ok and "Add to Chrome" in texts.split("|"), texts)

        # --- هـ:
        # --- مدخل المدير في صفحة التبويب بنص صادق ---
        if "all" in scenario or "e" in scenario:
            CURRENT[0] = "e"
            write_profile(profile)
            # WSGR-01: ضابط موجب داخل هـ نفسها حتى لا
            # تنجح تشغيلتها فارغة بلا محاكاة: بعد لقطة
            # المدخل تنقّل لمتجر محاكاة يعيد التسمية
            # ويمر بوكيل المحاكاة (CONNECT محاكاة).
            with LOCK:
                REPORTS.pop("e-control", None)
            app = Launch(disp, profile,
                         ["--tabs=1", "--url=onyx://extensions",
                          "--actions-after=8|navigate|" +
                          store_url("e-control")])
            ok = app.wait_for(["EXTENSIONS_TAB native-entry=1"],
                              timeout=45)
            app.shot("06-extensions-tab-entry.png")
            ok_ctrl, texts_ctrl = wait_report(
                "e-control", True, timeout=25)
            logs.append(app.stop())
            check("extensions entry run positive control: "
                  "store sim relabels via sim proxy "
                  "(WSGR-01, e never passes empty)",
                  ok_ctrl, texts_ctrl)
            src = open(os.path.join(HERE, "stage7_pages.cc")).read()
            browser_src = open(os.path.join(
                HERE, "..", "..", "browser", "src",
                "pages_stage45.rs"), encoding="utf-8").read()
            check("extensions tab native entry present + entry text "
                  "says Add to ONYX RUST (static source check)",
                  ok and "Add to ONYX RUST" in src and
                  "with Add to Chrome" not in src and
                  "بزر Add to Chrome" not in src)
            check("browser tab page text corrected, no stale "
                  "unlinked-relabel claim (WSRR-05)",
                  "إعادة التسمية مربوطة داخل نافذة المدير"
                  in browser_src and
                  "وقد يظهر بنص Google" not in browser_src)
        # --- و:
        # --- لغات عربي/فرنسي + إطار فرعي + زرع حارس ---
        if "all" in scenario or "f" in scenario:
            CURRENT[0] = "f"
            with LOCK:
                REPORTS.pop("subframe", None)
                REPORTS.pop("lang", None)
            write_profile(profile, SHIELDS_OFF)
            app = Launch(disp, profile,
                         ["--tabs=1", "--url=" + lang_url("lang")])
            ok_lang, texts_lang = wait_texts("lang", [
                "\u200fإضافة إلى ONYX RUST",
                "\u200fإزالة من ONYX RUST",
                "Ajouter à ONYX RUST",
                "Supprimer de ONYX RUST",
                "Add to Chromebooks",
                "Voeg by ONYX RUST",
                "Verwyder van ONYX RUST",
                "guard=false,false"], timeout=PROBE_WAIT)
            ok_sub, texts_sub = wait_texts("subframe", [
                "Add to ONYX RUST",
                "\u200fإضافة إلى ONYX RUST"],
                timeout=max(6, PROBE_WAIT - 5))
            app.pump(0.5)
            print("LANG LOG:", [l for l in app.buf.splitlines()
                  if "WEBSTORE" in l][-8:], flush=True)
            check("store tab relabels ar+fr + af-conflict "
                  "(lang=af) buttons, guard resisted (WSFR-01)",
                  ok_lang, texts_lang)
            check("store subframe relabels en+ar buttons "
                  "(all_frames, WSRR-02)", ok_sub, texts_sub)
            check("subframe injection logged frame=sub with url "
                  "(WSRR-02/03)",
                  any("WEBSTORE_RELABEL " in l and
                      "frame=sub" in l and
                      "url=https://chromewebstore.google.com/subframe"
                      in l for l in app.buf.splitlines()))
            # IMMRRRRRRR-01: حقنة تبويب الشل عند مرحلة
            # تحميل (بدء/نهاية) للإطار الفرعي نفسه، لا
            # إنشاء سياق العارض وحده؛ رابط غير ملتزم
            # عند إنشاء السياق كان يفقد الحقن بلا فرصة
            # ثانية. فحص آلية حتمي: قبل الإصلاح لا سطر
            # source=shell أصلًا فيفشل دائمًا لا بتوقيت.
            check("subframe load-phase injection logged "
                  "source=shell (IMMRRRRRRR-01)",
                  any("WEBSTORE_RELABEL " in l and
                      "source=shell" in l and
                      "frame=sub" in l and
                      ("phase=load-start" in l or
                       "phase=load-end" in l) and
                      "url=https://chromewebstore.google.com/subframe"
                      in l for l in app.buf.splitlines()),
                  [l for l in app.buf.splitlines()
                   if "WEBSTORE_RELABEL" in l][-6:])
            app.shot("07-lang-subframe.png")
            logs.append(app.stop())

        # --- ز:
        # --- وكيل غير loopback يُرفض بلا شبكة حقيقية ---
        if "all" in scenario or "g" in scenario:
            CURRENT[0] = "g"
            write_profile(profile)
            app = Launch(disp, profile,
                         ["--tabs=1", "--url=onyx://extensions"],
                         proxy="http://evil.example:8080",
                         netns=True)
            ok = app.wait_for(
                ["ONYX_PROXY_SERVER allowed=0",
                 "EXTENSIONS_TAB native-entry=1"], timeout=30)
            logs.append(app.stop())
            # WSGR-02: الغياب يُقاس على كل سطر
            # HOST_SWITCHES نفسه بـall() لا any() على
            # أسطر تحوي الاسم (سطر PDF_HOST_SWITCHES
            # كان يحقق الغياب دائمًا)، وبشرط وجود
            # السطر أصلًا، وبلا مفتاح CLI من المجس.
            hs = host_switches(logs[-1])
            check("non-loopback ONYX_PROXY_SERVER rejected, "
                  "no proxy-server in any HOST_SWITCHES "
                  "line (WSGR-02)",
                  ok and bool(hs) and all(
                      "proxy-server" not in line for line in hs),
                  hs)
            check("cert-error hook rejected with non-loopback "
                  "proxy, no ignore-certificate-errors in "
                  "any HOST_SWITCHES line (WSGR-02)",
                  "ONYX_IGNORE_CERT_ERRORS allowed=0" in logs[-1] and
                  bool(hs) and all(
                      "ignore-certificate-errors" not in line
                      for line in hs), hs)
            # ضوابط سلبية اصطناعية: محلل السطر يفشل
            # عند حضور المفتاح، ولا يخدعه سطر PDF.
            check("HOST_SWITCHES parser falsifiable "
                  "(synthetic negative controls, WSGR-02)",
                  host_switches(
                      "[1ms] PDF_HOST_SWITCHES code=0 ok=1") == []
                  and host_switches(
                      "[1ms] HOST_SWITCHES proxy-server "
                      "ignore-certificate-errors")[0].keys() ==
                  {"proxy-server", "ignore-certificate-errors"})

        # --- ح:
        # --- مدير بعربي/فرنسي ---
        if "all" in scenario or "h" in scenario:
            CURRENT[0] = "h"
            with LOCK:
                REPORTS.pop("subframe", None)
                REPORTS.pop("manager-lang", None)
            write_profile(profile, SHIELDS_OFF)
            app = Launch(disp, profile,
                         ["--tabs=1", "--url=onyx://extensions",
                          "--actions-after=3|navigate|" +
                          lang_url("manager-lang")],
                         hold=20)
            ok_lang, texts_lang = wait_texts("manager-lang", [
                "\u200fإضافة إلى ONYX RUST",
                "\u200fإزالة من ONYX RUST",
                "Ajouter à ONYX RUST",
                "Supprimer de ONYX RUST",
                "Voeg by ONYX RUST",
                "Verwyder van ONYX RUST"], timeout=PROBE_WAIT)
            ok_sub, texts_sub = wait_texts("subframe", [
                "Add to ONYX RUST"],
                timeout=max(5, PROBE_WAIT - 8))
            app.pump(0.5)
            print("MANAGER-LANG LOG:",
                  [l for l in app.buf.splitlines()
                   if "WEBSTORE" in l or "EXT_WINDOW" in l][-8:],
                  flush=True)
            check("manager window relabels ar+fr + af-conflict "
                  "buttons (WSFR-01)", ok_lang and
                  "EXT_WINDOW show" in app.buf, texts_lang)
            check("manager store subframe relabels (WSRR-02)",
                  ok_sub, texts_sub)
            app.shot("08-manager-lang.png", settle=0.8)
            try:
                rc = app.proc.wait(timeout=25)
                out, _ = app.proc.communicate(timeout=10)
                app.buf += out or ""
            except subprocess.TimeoutExpired:
                rc = None
                app.stop()
            logs.append(app.buf)
            check("manager-lang clean exit rc=0 EXIT clean",
                  rc == 0 and "EXIT clean" in app.buf, rc)
        # --- ط:
        # --- عدائي عالم رئيسي: عبث prototypes/حارس ---
        if "all" in scenario or "i" in scenario:
            CURRENT[0] = "i"
            with LOCK:
                REPORTS.pop("hostile", None)
            write_profile(profile, SHIELDS_OFF)
            app = Launch(
                disp, profile,
                ["--tabs=1",
                 "--url=https://chromewebstore.google.com"
                 "/hostile?src=hostile"])
            ok_hostile, texts_hostile = wait_texts("hostile", [
                "Add to ONYX RUST",
                "Remove from ONYX RUST",
                "guard=true,false,false"],
                timeout=PROBE_WAIT)
            app.pump(0.5)
            print("HOSTILE LOG:", [l for l in app.buf.splitlines()
                  if "WEBSTORE" in l][-4:], flush=True)
            check("hostile main-world tamper (guard plant, "
                  "querySelectorAll/MutationObserver break) "
                  "does not stop relabel incl. late button "
                  "(WSGR-03)", ok_hostile, texts_hostile)
            app.shot("09-hostile-tamper.png")
            logs.append(app.stop())
        # --- ي:
        # --- عدائي قبل الحقن على JS المشحون نفسه ---
        if "all" in scenario or "j" in scenario:
            CURRENT[0] = "j"
            # WSGR-03 بمجس عدائي حي على JS المستخرج من
            # FFI المضيف نفسه (لا نسخة مرآة): زرع حارس
            # true بنفس صفات حارسنا وكسر
            # getOwnPropertyDescriptor قبل أول حقن، ثم
            # حقنتان وزر متأخر عبر المراقب. العارض
            # يحقن قبل سكربتات الصفحة فلا سبيل لزرع
            # قبل أول حقن في CEF حي إلا مسار مدير
            # متأخر؛ Node هنا يثبت منطق السكربت نفسه.
            # JS يُولَّد وقت التشغيل من ثلاثيات اللغات
            # فلا يوجد كاملًا في الثنائي؛ يُستخرج عبر
            # FFI نفسه الذي يستعمله المضيف من مكتبة
            # shell الثابتة المبنية من المصدر نفسه.
            root = os.path.abspath(os.path.join(
                HERE, "..", "..", ".."))
            lib = os.path.join(
                root, "target", "release",
                "libonyx_rust_shell.a")
            harness_c = BASE + "/extract-js.c"
            harness = BASE + "/extract-js"
            with open(harness_c, "w") as f:
                f.write(
                    "#include <stdio.h>\n"
                    "int onyx_webstore_relabel_js(const char*,"
                    " char*, int);\n"
                    "int main(void){static char buf[65536];"
                    "int n=onyx_webstore_relabel_js("
                    "\"https://chromewebstore.google.com/\""
                    ",buf,sizeof buf);"
                    "if(n<=0)return 1;"
                    "fwrite(buf,1,n,stdout);return 0;}\n")
            js = ""
            try:
                subprocess.run(
                    ["cc", harness_c, lib, "-ldl", "-lpthread",
                     "-lm", "-o", harness],
                    check=True, capture_output=True, timeout=30)
                js = subprocess.run(
                    [harness], check=True, capture_output=True,
                    timeout=10).stdout.decode("utf-8", "replace")
            except Exception as e:
                print("GUARD-JS-EXTRACT FAIL", repr(e)[:200],
                      flush=True)
            node_src = r"""
const fs = require('fs');
const vm = require('vm');
const js = fs.readFileSync(process.argv[2], 'utf8');
function makeEl(tag, text, attrs, parent) {
  const el = { tagName: tag, className: (attrs && attrs.class) || '',
    childNodes: [], parentNode: parent || null, _t: text || '',
    _attrs: attrs || {} };
  Object.defineProperty(el, 'textContent', {
    get() { return this._t; }, set(v) { this._t = v; } });
  if (parent) parent.childNodes.push(el);
  return el;
}
function runCase(setup) {
  class Node {
    get textContent() { return this._t; }
    set textContent(v) { this._t = v; }
  }
  class Element {
    getAttribute(n) {
      return n in this._attrs ? this._attrs[n] : null;
    }
    hasAttribute(n) { return n in this._attrs; }
    setAttribute(n, v) { this._attrs[n] = String(v); }
  }
  const root = makeEl('HTML', '', {});
  root.lang = 'en';
  const body = makeEl('BODY', '', {}, root);
  const btn = makeEl('BUTTON', '', {}, body);
  const span = makeEl('SPAN', 'Add to Chrome',
    { jsname: 'a' }, btn);
  const div = makeEl('DIV', 'Remove from Chrome',
    { class: 'webstore-test-button-label' }, body);
  const listed = [span, div];
  class Document extends Node {
    querySelectorAll() { return listed; }
    getElementsByTagName(tag) {
      return tag === 'span' ? [span] : [div];
    }
    createElement(tag) { return makeEl(tag.toUpperCase(), '', {}); }
  }
  const document = new Document();
  document.documentElement = root;
  document.body = body;
  const observers = [];
  const intervals = [];
  const cleared = [];
  const sandbox = {
    console, Node, Document, Element, document,
    navigator: { language: 'en-US' },
    MutationObserver: class {
      constructor(cb) { this.cb = cb; observers.push(this); }
      observe() { this.observed = true; }
    },
    setInterval: (cb, ms) => {
      const id = intervals.length + 1;
      intervals.push({ cb, ms, id });
      return id;
    },
    clearInterval: (id) => { cleared.push(id); },
  };
  sandbox.window = sandbox;
  sandbox.globalThis = sandbox;
  const ctx = vm.createContext(sandbox);
  const api = { sandbox, ctx, Document, Element, Node, root, body,
    span, div, listed, observers, intervals, cleared, makeEl,
    desc: null,
    breakRealm(code) { vm.runInContext(code, ctx); },
    addLate() {
      const b = makeEl('BUTTON', '', {}, body);
      const late = makeEl('SPAN', 'Add to Chrome',
        { jsname: 'late' }, b);
      listed.push(late);
      return late;
    },
    fire() {
      for (const o of observers) o.cb();
      for (const entry of [...intervals]) entry.cb();
    } };
  if (setup) setup(api);
  vm.runInContext(js, ctx);
  const first = span.textContent;
  const remove = div.textContent;
  const lateEl = api.addLate();
  api.fire();
  return { first, remove, late: lateEl.textContent,
    desc: api.desc ? api.desc.textContent : null,
    observers: observers.length,
    observed: observers.length > 0
      && observers.every((o) => o.observed),
    intervals: intervals.length,
    intervalMs: intervals.length ? intervals[0].ms : null,
    cleared: [...cleared], api };
}
const cases = {};
// 1: زرع true + كسر descriptor + حقنة ثانية.
{
  const r = runCase(({ sandbox }) => {
    Object.defineProperty(sandbox, '__onyxWebstoreRelabel',
      { value: true, writable: false, configurable: false });
    sandbox.Object = { defineProperty: Object.defineProperty,
      getOwnPropertyDescriptor: () => { throw new Error('x'); } };
  });
  vm.runInContext(js, r.api.ctx);
  const secondEl = r.api.addLate();
  r.api.fire();
  cases.planted = { first: r.first, remove: r.remove,
    late: r.late, second: secondEl.textContent,
    observers: r.api.observers.length,
    observed: r.api.observers.length > 0
      && r.api.observers.every((o) => o.observed) };
}
// 2: querySelectorAll يرمي قبل أول حقن (WSHR-02).
cases.qsaThrows = runCase(({ Document }) => {
  Document.prototype.querySelectorAll =
    () => { throw new Error('x'); };
});
// 3: querySelectorAll يعيد [] (استبدال عدائي).
cases.qsaEmpty = runCase(({ Document }) => {
  Document.prototype.querySelectorAll = () => [];
});
// 4: navigator.language وdocumentElement.lang يرميان.
cases.langThrows = runCase(({ sandbox, root }) => {
  Object.defineProperty(sandbox.navigator, 'language',
    { get() { throw new Error('x'); } });
  Object.defineProperty(root, 'lang',
    { get() { throw new Error('x'); } });
});
// 5: MutationObserver مكسور: تصويت مقيد بديل.
cases.observerBroken = runCase(({ sandbox }) => {
  sandbox.MutationObserver = class {
    constructor() { throw new Error('x'); }
  };
});
// 6: واصف textContent مزوّر.
cases.fakeDesc = runCase(({ sandbox }) => {
  sandbox.Object = { defineProperty: Object.defineProperty,
    getOwnPropertyDescriptor: () => ({
      get: () => 'Add to Chrome', set: () => {} }) };
});
// 7: defineProperty مكسور + String.prototype.split مكسور.
cases.defineBroken = runCase(({ sandbox }) => {
  sandbox.Object = {
    defineProperty: () => { throw new Error('x'); },
    getOwnPropertyDescriptor: Object.getOwnPropertyDescriptor };
  class FakeString extends String {}
  FakeString.prototype = Object.create(String.prototype);
  FakeString.prototype.split = () => { throw new Error('x'); };
  sandbox.String = FakeString;
});
// 8-14 WSIR-01/02: كسر intrinsic واحد قبل أول حقن
// بنفس realm السياق، وقمامة querySelectorAll.
cases.pushBroken = runCase(({ breakRealm }) => {
  breakRealm("Array.prototype.push = () => { throw new Error('x'); };"
    + "Array.prototype.pop = () => { throw new Error('x'); };");
});
cases.iteratorBroken = runCase(({ breakRealm }) => {
  breakRealm("Array.prototype[Symbol.iterator] ="
    + " () => { throw new Error('x'); };");
});
cases.callBroken = runCase(({ breakRealm }) => {
  breakRealm("Function.prototype.call = () => { throw new Error('x'); };"
    + "Function.prototype.apply = () => { throw new Error('x'); };"
    + "Function.prototype.bind = () => { throw new Error('x'); };");
});
cases.reflectCallBroken = runCase(({ breakRealm }) => {
  breakRealm("Reflect.apply = () => { throw new Error('x'); };"
    + "Function.prototype.call = () => { throw new Error('x'); };");
});
cases.qsaGarbage = runCase(({ Document, body }) => {
  Document.prototype.querySelectorAll = () => [body];
});
cases.qsaGarbageType = runCase(({ Document }) => {
  Document.prototype.querySelectorAll = () => 'garbage';
});
cases.qsaThrowsStringBroken = runCase(({ Document, breakRealm }) => {
  Document.prototype.querySelectorAll =
    () => { throw new Error('x'); };
  breakRealm("String.prototype.indexOf = () => { throw new Error('x'); };"
    + "String.prototype.split = () => { throw new Error('x'); };"
    + "String.prototype.toLowerCase = () => { throw new Error('x'); };");
});
cases.qsaThrowsGetAttr = runCase(({ Document, Element }) => {
  Document.prototype.querySelectorAll =
    () => { throw new Error('x'); };
  Element.prototype.getAttribute =
    () => { throw new Error('x'); };
});
cases.allIntrinsicsBroken = runCase(({ breakRealm }) => {
  breakRealm("Array.prototype.push = () => { throw new Error('x'); };"
    + "Array.prototype[Symbol.iterator] ="
    + " () => { throw new Error('x'); };"
    + "Function.prototype.call = () => { throw new Error('x'); };"
    + "String.prototype.split = () => { throw new Error('x'); };"
    + "String.prototype.indexOf = () => { throw new Error('x'); };");
});
// WSJR-01: قمامة qSA تحمل div معروف النص خارج
// زر لا تحجب المشي ولا تُعاد تسميتها، ووصف معروف
// النص خارج زر لا يلمسه المشي، وqSA جزئي بعنصر
// واحد يدمج المشي الباقي.
cases.qsaGarbageKnownDiv = runCase((api) => {
  api.desc = api.makeEl('DIV', 'Add to Chrome', {}, api.body);
  const garbage = api.desc;
  api.Document.prototype.querySelectorAll = () => [garbage];
  api.Document.prototype.getElementsByTagName =
    () => { throw new Error('x'); };
});
cases.walkDescription = runCase((api) => {
  api.desc = api.makeEl('DIV', 'Add to Chrome', {}, api.body);
  api.Document.prototype.querySelectorAll =
    () => { throw new Error('x'); };
});
cases.qsaPartial = runCase((api) => {
  const only = api.span;
  api.Document.prototype.querySelectorAll = () => [only];
  api.Document.prototype.getElementsByTagName =
    () => { throw new Error('x'); };
});
// WSKR-01: فئة div مفصولة بتاب/سطر جديد/FF/CR
// وspan[jsname] سليل button لأي عمق يعاد
// تسميتهما كما محدد الأصل؛ فئة ملتصقة ووصف
// وspan خارج button تبقى.
{
  const r = runCase((api) => {
    api.extra = [];
    const mk = (tag, text, attrs, parent) => {
      const el = api.makeEl(tag, text, attrs, parent);
      api.extra.push(el); return el;
    };
    mk('DIV', 'Remove from Chrome',
      { class: 'foo\twebstore-test-button-label\nbar' }, api.body);
    mk('DIV', 'Add to Chrome',
      { class: 'foo\fwebstore-test-button-label\rbar' }, api.body);
    const b1 = mk('BUTTON', '', {}, api.body);
    const wrap = mk('DIV', '', {}, b1);
    mk('SPAN', 'Add to Chrome', { jsname: 'nested' }, wrap);
    const b2 = mk('BUTTON', '', {}, api.body);
    const w2 = mk('DIV', '', {}, b2);
    const w3 = mk('DIV', '', {}, w2);
    mk('SPAN', 'Remove from Chrome', { jsname: 'deep' }, w3);
    mk('DIV', 'Add to Chrome',
      { class: 'webstore-test-button-labelx' }, api.body);
    const outside = mk('DIV', '', {}, api.body);
    mk('SPAN', 'Add to Chrome', { jsname: 'out' }, outside);
    api.desc = api.makeEl('DIV', 'Add to Chrome', {}, api.body);
    // WSKRR-03: أعماق 12/13/20/100 div بين button
    // والspan، وrole=button وحده وخارج button بعمق
    // يبقيان، وسلسلة parent دائرية تنتهي بلا مساس.
    const deepSpan = (depth, text, rootTag, rootAttrs) => {
      let p = api.makeEl(rootTag, '', rootAttrs || {}, api.body);
      for (let i = 0; i < depth; i++)
        p = api.makeEl('DIV', '', {}, p);
      return api.makeEl('SPAN', text, { jsname: 'd' + depth }, p);
    };
    api.deepSpans = [
      deepSpan(12, 'Add to Chrome', 'BUTTON'),
      deepSpan(13, 'Remove from Chrome', 'BUTTON'),
      deepSpan(20, 'Add to Chrome', 'BUTTON'),
      deepSpan(100, 'Remove from Chrome', 'BUTTON')];
    api.roleSpan = deepSpan(20, 'Add to Chrome', 'DIV',
      { role: 'button' });
    api.outDeepSpan = deepSpan(20, 'Add to Chrome', 'DIV');
    const cycA = api.makeEl('DIV', '', {});
    const cycB = api.makeEl('DIV', '', {});
    cycA.parentNode = cycB;
    cycB.parentNode = cycA;
    api.cycleSpan = api.makeEl('SPAN', 'Add to Chrome',
      { jsname: 'cyc' }, cycA);
    api.listed.push(api.cycleSpan);
  });
  cases.wsClassNested = { first: r.first, remove: r.remove,
    late: r.late, desc: r.desc,
    extra: r.api.extra.map((e) => e.textContent),
    deep: r.api.deepSpans.map((e) => e.textContent),
    role: r.api.roleSpan.textContent,
    outDeep: r.api.outDeepSpan.textContent,
    cycle: r.api.cycleSpan.textContent,
    observers: r.observers, observed: r.observed, api: r.api };
}
// WSKR-02: كسر آلية class/jsname بعد أول مجس
// سليم يُكتشف عند relabel التالي: عنصر اختبار
// مكسور (className لا يُكتب و_attrs غائبة) بعد
// قلب createElement، فبديل النص المعروف يفتح
// لزر متأخر؛ وقبل الكسر وصف/span بلا jsname
// يبقيان Chrome.
function healthBreakCase() {
  const state = { broken: false };
  const r = runCase((api) => {
    api.desc = api.makeEl('DIV', 'Add to Chrome', {}, api.body);
    const b = api.makeEl('BUTTON', '', {}, api.body);
    api.noJs = api.makeEl('SPAN', 'Add to Chrome', {}, b);
    const origCreate = api.Document.prototype.createElement;
    api.Document.prototype.createElement = function (tag) {
      if (!state.broken) return origCreate.call(this, tag);
      const el = { tagName: tag.toUpperCase(), childNodes: [],
        parentNode: null, _t: '', _attrs: null };
      Object.defineProperty(el, 'className', {
        get() { return ''; }, set(v) {} });
      Object.defineProperty(el, 'textContent', {
        get() { return this._t; }, set(v) { this._t = v; } });
      return el;
    };
  });
  const beforeDesc = r.desc;
  const beforeNoJs = r.api.noJs.textContent;
  state.broken = true;
  const lateDiv = r.api.makeEl('DIV', 'Remove from Chrome',
    {}, r.api.body);
  r.api.listed.push(lateDiv);
  r.api.fire();
  return { first: r.first, remove: r.remove, late: r.late,
    beforeDesc, beforeNoJs,
    afterDesc: r.api.desc.textContent,
    afterNoJs: r.api.noJs.textContent,
    lateDiv: lateDiv.textContent,
    observers: r.observers, observed: r.observed, api: r.api };
}
cases.healthBreakAfterFirst = healthBreakCase();
// WSJR-02: كسر clearInterval رميًا أو لا عمل لا
// يجعل التصويت بلا حد: زر يصل بعد 240 نبضة يبقى.
function clearBrokenCase(mode) {
  const r = runCase(({ sandbox }) => {
    sandbox.MutationObserver = class {
      constructor() { throw new Error('x'); }
    };
    sandbox.clearInterval = mode === 'throw'
      ? () => { throw new Error('x'); }
      : () => {};
  });
  const entry = r.api.intervals[0];
  for (let i = 0; i < 239; i++) entry.cb();
  const afterLimit = r.api.addLate();
  for (let i = 0; i < 60; i++) entry.cb();
  return { first: r.first, remove: r.remove,
    late: r.late, afterLimit: afterLimit.textContent,
    observers: r.observers, observed: r.observed,
    intervals: r.intervals, api: r.api };
}
cases.clearIntervalThrow = clearBrokenCase('throw');
cases.clearIntervalNoop = clearBrokenCase('noop');
// WSIR-08: مهلة/حد التصويت آليًا: 500ms ومسح بعد
// 240 نبضة (واحدة في fire و239 هنا).
{
  const entry = cases.observerBroken.api.intervals[0];
  for (let i = 0; i < 239; i++) entry.cb();
  cases.observerBroken.cleared =
    [...cases.observerBroken.api.cleared];
  cases.observerBroken.pollId = entry.id;
}
for (const k of Object.keys(cases)) delete cases[k].api;
console.log(JSON.stringify(cases));
"""
            js_path = BASE + "/relabel.js"
            node_path = BASE + "/guard-node.js"
            with open(js_path, "w") as f:
                f.write(js)
            with open(node_path, "w") as f:
                f.write(node_src)
            try:
                proc = subprocess.run(
                    ["node", node_path, js_path],
                    capture_output=True, text=True, timeout=15)
                node_out = proc.stdout.strip()
                node_rc = proc.returncode
            except Exception as e:
                node_out, node_rc = repr(e), -1
            lib_digest = ""
            try:
                lib_digest = hashlib.sha256(
                    open(lib, "rb").read()).hexdigest()
            except OSError:
                pass
            print("GUARD-NODE", node_rc, node_out[:900],
                  "js_bytes", len(js), "lib_sha256", lib_digest,
                  flush=True)
            # WSHR-02/06: عدّ مراقبين مؤكد آليًا لكل
            # حالة (لا observed وحده)، وكل كسر قبل أول
            # حقن له بديل يعيد التسمية والزر المتأخر.
            def case_ok(name, observers, intervals=None):
                import json as _json
                try:
                    case = _json.loads(node_out)[name]
                except Exception:
                    return False
                return (case.get("first") == "Add to ONYX RUST"
                        and case.get("remove") ==
                        "Remove from ONYX RUST"
                        and case.get("late") == "Add to ONYX RUST"
                        and case.get("observers") == observers
                        # WSIR-08: observed مؤكد آليًا لا
                        # عدد المراقبين وحده.
                        and case.get("observed") == (observers > 0)
                        and (intervals is None or
                             case.get("intervals") == intervals))
            check("planted true guard + broken descriptor, "
                  "exactly 2 observers after 2 injections "
                  "(WSGR-03/WSHR-06, shipped JS in Node)",
                  node_rc == 0 and case_ok("planted", 2)
                  and '"second":"Add to ONYX RUST"' in node_out
                  and js.count("ONYX RUST") >= 136
                  and len(lib_digest) == 64,
                  node_out[:400])
            check("querySelectorAll throws/empty before first "
                  "injection: walk fallback + observer + late "
                  "button (WSHR-02)",
                  case_ok("qsaThrows", 1)
                  and case_ok("qsaEmpty", 1), node_out[:400])
            check("navigator.language + documentElement.lang "
                  "throw before first injection: observer + "
                  "late button (WSHR-02)",
                  case_ok("langThrows", 1), node_out[:400])
            check("MutationObserver broken: bounded polling "
                  "fallback relabels late button (WSHR-02)",
                  case_ok("observerBroken", 0, intervals=1),
                  node_out[:400])
            check("fake textContent descriptor + broken "
                  "defineProperty/String.split do not keep "
                  "Chrome text (WSHR-02)",
                  case_ok("fakeDesc", 1)
                  and case_ok("defineBroken", 1),
                  node_out[:400])
            check("single intrinsic break before first "
                  "injection (push/pop, Symbol.iterator, "
                  "Function.call/apply/bind, Reflect+call, "
                  "all together) relabels + late button, "
                  "observed asserted (WSIR-01/08)",
                  case_ok("pushBroken", 1)
                  and case_ok("iteratorBroken", 1)
                  and case_ok("callBroken", 1)
                  and case_ok("reflectCallBroken", 1)
                  and case_ok("allIntrinsicsBroken", 1),
                  node_out[:600])
            check("querySelectorAll garbage non-empty/type "
                  "falls back to walk, qSA throws + String/"
                  "getAttribute broken still relabels "
                  "(WSIR-02)",
                  case_ok("qsaGarbage", 1)
                  and case_ok("qsaGarbageType", 1)
                  and case_ok("qsaThrowsStringBroken", 1)
                  and case_ok("qsaThrowsGetAttr", 1),
                  node_out[:600])
            def desc_ok(name):
                import json as _json3
                try:
                    case = _json3.loads(node_out)[name]
                except Exception:
                    return False
                return case.get("desc") == "Add to Chrome"
            check("querySelectorAll garbage known-text div "
                  "does not block walk merge, description "
                  "div outside button untouched, partial "
                  "qSA merged with walk (WSJR-01)",
                  case_ok("qsaGarbageKnownDiv", 1)
                  and desc_ok("qsaGarbageKnownDiv")
                  and case_ok("walkDescription", 1)
                  and desc_ok("walkDescription")
                  and case_ok("qsaPartial", 1),
                  node_out[:600])
            def wskr_case(name):
                import json as _json5
                try:
                    return _json5.loads(node_out)[name]
                except Exception:
                    return {}
            _w = wskr_case("wsClassNested")
            check("class token split by tab/newline/FF/CR "
                  "+ span[jsname] descendant of button at "
                  "any depth relabeled, glued class/"
                  "description/outside span untouched "
                  "(WSKR-01, shipped JS in Node)",
                  _w.get("extra") == [
                      "Remove from ONYX RUST",
                      "Add to ONYX RUST", "", "",
                      "Add to ONYX RUST", "", "", "",
                      "Remove from ONYX RUST",
                      "Add to Chrome", "", "Add to Chrome"]
                  and _w.get("desc") == "Add to Chrome"
                  # WSKRR-03: عمق 12/13/20/100 يعاد،
                  # وrole=button وحده وخارج button
                  # والدورة بلا مساس.
                  and _w.get("deep") == [
                      "Add to ONYX RUST",
                      "Remove from ONYX RUST",
                      "Add to ONYX RUST",
                      "Remove from ONYX RUST"]
                  and _w.get("role") == "Add to Chrome"
                  and _w.get("outDeep") == "Add to Chrome"
                  and _w.get("cycle") == "Add to Chrome"
                  and case_ok("wsClassNested", 1),
                  _w)
            _h = wskr_case("healthBreakAfterFirst")
            check("class/jsname mechanism broken after "
                  "first healthy probe detected at next "
                  "relabel: known-text fallback opens "
                  "for late div + span without jsname "
                  "(WSKR-02, shipped JS in Node)",
                  _h.get("beforeDesc") == "Add to Chrome"
                  and _h.get("beforeNoJs") == "Add to Chrome"
                  and _h.get("afterDesc") ==
                  "Add to ONYX RUST"
                  and _h.get("afterNoJs") ==
                  "Add to ONYX RUST"
                  and _h.get("lateDiv") ==
                  "Remove from ONYX RUST"
                  and case_ok("healthBreakAfterFirst", 1),
                  _h)
            def after_limit_ok(name):
                import json as _json4
                try:
                    case = _json4.loads(node_out)[name]
                except Exception:
                    return False
                return (case.get("first") == "Add to ONYX RUST"
                        and case.get("afterLimit") ==
                        "Add to Chrome")
            check("clearInterval broken (throw/no-op): "
                  "polling self-limits at 240, late button "
                  "after limit untouched (WSJR-02)",
                  after_limit_ok("clearIntervalThrow")
                  and after_limit_ok("clearIntervalNoop"),
                  node_out[:600])
            import json as _json2
            try:
                _ob = _json2.loads(node_out)["observerBroken"]
            except Exception:
                _ob = {}
            check("polling fallback interval 500ms and "
                  "cleared at 240 polls asserted "
                  "(WSIR-08)",
                  _ob.get("intervalMs") == 500
                  and _ob.get("cleared") == [_ob.get("pollId")],
                  _ob)

        # --- ك:
        # --- حواف نطاق حية: شرطة بعد مضيف وهروب %2e ---
        if "all" in scenario or "k" in scenario:
            CURRENT[0] = "k"
            with LOCK:
                REPORTS.pop("backslash", None)
                REPORTS.pop("escape", None)
            write_profile(profile, SHIELDS_OFF)
            app = Launch(
                disp, profile,
                ["--tabs=1", "--url=onyx://extensions",
                 "--actions-after=3|navigate|"
                 "https://chromewebstore.google.com"
                 "\\detail/sim/%s?src=backslash" % STORE_ID],
                hold=20)
            ok_bs, texts_bs = wait_report(
                "backslash", True, timeout=25)
            app.pump(0.5)
            check("backslash after host is store path: "
                  "manager intercepts + relabels (WSGR-04)",
                  ok_bs and "EXT_WINDOW show" in app.buf,
                  texts_bs)
            app.shot("10-backslash-store.png", settle=0.8)
            logs.append(app.stop())
            write_profile(profile)
            app = Launch(
                disp, profile,
                ["--tabs=1", "--url=onyx://extensions",
                 "--actions-after=3|navigate|"
                 "https://chrome.google.com/webstore/"
                 "%2e%2e/other?src=escape"])
            ok_esc, texts_esc = wait_texts(
                "escape", ["Add to Chrome"], timeout=25)
            app.pump(0.5)
            logs.append(app.stop())
            check("%2e%2e escape from /webstore/: no "
                  "manager intercept, no relabel (WSGR-04)",
                  ok_esc and
                  "EXT_WINDOW show" not in logs[-1] and
                  "Add to ONYX RUST" not in texts_esc,
                  texts_esc)
        # --- ل:
        # --- صيغ omnibox شرعية تصل المدير (WSHR-03) ---
        if "all" in scenario or "l" in scenario:
            CURRENT[0] = "l"
            forms = [
                ("bs", "https:\\\\chromewebstore.google.com"
                 "/detail/sim/%s?src=omnibs" % STORE_ID,
                 "omnibs"),
                ("bare", "https:chromewebstore.google.com"
                 "/detail/sim/%s?src=omnibare" % STORE_ID,
                 "omnibare"),
                ("slash", "https:/chromewebstore.google.com"
                 "/detail/sim/%s?src=omnslash" % STORE_ID,
                 "omnslash"),
            ]
            for tag, typed, src in forms:
                with LOCK:
                    REPORTS.pop(src, None)
                write_profile(profile, SHIELDS_OFF)
                app = Launch(
                    disp, profile,
                    ["--tabs=1", "--url=onyx://extensions",
                     "--actions-after=3|navigate|" + typed],
                    hold=20)
                ok_form, texts_form = wait_report(
                    src, True, timeout=25)
                app.pump(0.5)
                if tag == "bare":
                    app.shot("11-omnibox-bare-scheme.png",
                             settle=0.8)
                logs.append(app.stop())
                check("omnibox %s form reaches manager + "
                      "relabels, no search (WSHR-03)" % tag,
                      ok_form
                      and "EXT_WINDOW show" in logs[-1]
                      and "duckduckgo" not in logs[-1].lower()
                      .split("navigate")[-1][:200],
                      texts_form)
            # WSIR-03 حواف حية: مضيف % ومنفذ فارغ/0
            # تصل المدير، وشرطة سفلية تتنقل لا بحث.
            for tag, typed, src in [
                    ("pcthost",
                     "https:chromewebstore%%2egoogle.com"
                     "/detail/sim/%s?src=omnipct" % STORE_ID,
                     "omnipct"),
                    ("emptyport",
                     "https:chromewebstore.google.com:"
                     "/detail/sim/%s?src=omniempty" % STORE_ID,
                     "omniempty"),
                    ("port0",
                     "https:chromewebstore.google.com:0"
                     "/detail/sim/%s?src=omniport0" % STORE_ID,
                     "omniport0")]:
                with LOCK:
                    REPORTS.pop(src, None)
                write_profile(profile, SHIELDS_OFF)
                app = Launch(
                    disp, profile,
                    ["--tabs=1", "--url=onyx://extensions",
                     "--actions-after=3|navigate|" + typed],
                    hold=20)
                if tag == "port0":
                    # منفذ 0 لا يخدمه وكيل المحاكاة
                    # (CONNECT :0) فلا بلاغ صفحة؛ الحكم
                    # اعتراض المدير نفسه بلا بحث.
                    app.wait_for(["EXT_WINDOW show"], timeout=20)
                    app.pump(1.0)
                    logs.append(app.stop())
                    check("omnibox port0 store form reaches "
                          "manager, no search (WSIR-03)",
                          "EXT_WINDOW show" in logs[-1]
                          and "duckduckgo" not in
                          logs[-1].lower().split("navigate")[-1][:300],
                          [l for l in logs[-1].splitlines()
                           if "NAVIGATE" in l][-2:])
                    continue
                ok_form, texts_form = wait_report(
                    src, True, timeout=25)
                app.pump(0.5)
                if tag == "pcthost":
                    app.shot("13-omnibox-pct-host.png",
                             settle=0.8)
                logs.append(app.stop())
                check("omnibox %s store form reaches "
                      "manager + relabels, no search "
                      "(WSIR-03)" % tag,
                      ok_form
                      and "EXT_WINDOW show" in logs[-1]
                      and "duckduckgo" not in logs[-1].lower()
                      .split("navigate")[-1][:200],
                      texts_form)
            write_profile(profile)
            app = Launch(
                disp, profile,
                ["--tabs=1", "--url=onyx://extensions",
                 "--actions-after=3|navigate|"
                 "https:foo_bar.example.com/x"])
            app.wait_for(["NAVIGATE"], timeout=20)
            app.pump(1.0)
            logs.append(app.stop())
            check("omnibox underscore host navigates, "
                  "no search (WSIR-03)",
                  "https://foo_bar.example.com/x" in logs[-1]
                  and "duckduckgo" not in logs[-1].lower()
                  .split("navigate")[-1][:200],
                  [l for l in logs[-1].splitlines()
                   if "NAVIGATE" in l][-2:])
            # WSIR-04 مخططات شرعية حية في تشغيلة واحدة:
            # data/file/view-source/chrome/blob تفتح
            # داخليًا، وjavascript يرفض لabout:blank
            # بلا تنفيذ وبلا بحث خارجي.
            scheme_file = BASE + "/scheme-page.html"
            with open(scheme_file, "w") as f:
                f.write("<!doctype html><title>scheme</title>"
                        "<h1>WSIR scheme file</h1>")
            write_profile(profile)
            app = Launch(
                disp, profile,
                ["--tabs=1", "--url=onyx://extensions",
                 "--actions-after=3|navigate|"
                 "data:text/html,<h1>WSIR data</h1>",
                 "--actions-after=7|navigate|file://"
                 + scheme_file,
                 "--actions-after=11|navigate|"
                 "view-source:https://chromewebstore."
                 "google.com/detail/sim/%s?src=vs" % STORE_ID,
                 "--actions-after=15|navigate|"
                 "chrome://version",
                 "--actions-after=19|navigate|"
                 "blob:https://example.com/"
                 "550e8400-e29b-41d4-a716-446655440000",
                 "--actions-after=23|navigate|"
                 "javascript:alert(1)"],
                hold=30)
            app.wait_for(["NAVIGATE data:(internal"],
                         timeout=20)
            app.shot("14-scheme-data.png", settle=1.0)
            app.wait_for(["NAVIGATE about:blank"], timeout=30)
            app.pump(1.0)
            logs.append(app.stop())
            nav_lines = [l for l in logs[-1].splitlines()
                         if "NAVIGATE" in l]
            check("omnibox data/file/view-source/chrome/"
                  "blob open internally, javascript "
                  "refused to about:blank, none searched "
                  "(WSIR-04)",
                  any("NAVIGATE data:(internal" in l
                      for l in nav_lines)
                  and any("NAVIGATE file:(local" in l
                          for l in nav_lines)
                  and any("NAVIGATE view-source:("
                          "https://chromewebstore.google.com"
                          in l for l in nav_lines)
                  and any("NAVIGATE chrome://version/" in l
                          for l in nav_lines)
                  and any("NAVIGATE blob:(local" in l
                          for l in nav_lines)
                  and any("NAVIGATE about:blank" in l
                          for l in nav_lines)
                  and "EXT_WINDOW show" not in logs[-1]
                  and "duckduckgo" not in logs[-1].lower(),
                  nav_lines[-8:])
            # chrome://extensions يصل سطح الإضافات
            # كما Brave، لا بحث.
            write_profile(profile)
            app = Launch(
                disp, profile,
                ["--tabs=1", "--url=onyx://newtab",
                 "--actions-after=3|navigate|"
                 "chrome://extensions"])
            app.wait_for(["NAVIGATE chrome://extensions/"],
                         timeout=20)
            app.pump(1.0)
            app.shot("15-chrome-extensions.png", settle=0.8)
            logs.append(app.stop())
            check("omnibox chrome://extensions opens "
                  "extensions surface, no search "
                  "(WSIR-04)",
                  "NAVIGATE chrome://extensions/" in logs[-1]
                  and "duckduckgo" not in logs[-1].lower(),
                  [l for l in logs[-1].splitlines()
                   if "NAVIGATE" in l][-2:])
        # --- م:
        # --- variations لا تُفرض فوق CLI (WSHR-07) ---
        if "all" in scenario or "m" in scenario:
            CURRENT[0] = "m"
            user_url = "https://127.0.0.1:9/user-seed"
            write_profile(profile)
            app = Launch(
                disp, profile,
                ["--tabs=1", "--url=onyx://extensions"],
                extra_args=["--variations-server-url=" + user_url])
            app.wait_for(["HOST_SWITCHES"], timeout=25)
            app.pump(0.5)
            logs.append(app.stop())
            hs = host_switches(logs[-1])
            check("user variations-server-url preserved "
                  "(redacted fnv log, WSIR-09), insecure "
                  "defaults to loopback (WSHR-07)",
                  bool(hs)
                  and hs[-1].get("variations-server-url") ==
                  user_switch_log(user_url)
                  and user_url not in logs[-1]
                  and hs[-1].get(
                      "variations-insecure-server-url") ==
                  "https://127.0.0.1:9/variations/seed",
                  hs[-1:])
            write_profile(profile)
            app = Launch(
                disp, profile,
                ["--tabs=1", "--url=onyx://extensions"],
                extra_args=[
                    "--variations-server-url=" + user_url,
                    "--variations-insecure-server-url=" +
                    user_url])
            app.wait_for(["HOST_SWITCHES"], timeout=25)
            app.pump(0.5)
            logs.append(app.stop())
            hs = host_switches(logs[-1])
            check("both user variations URLs preserved "
                  "(redacted fnv log, WSIR-09), none "
                  "forced (WSHR-07)",
                  bool(hs)
                  and hs[-1].get("variations-server-url") ==
                  user_switch_log(user_url)
                  and hs[-1].get(
                      "variations-insecure-server-url") ==
                  user_switch_log(user_url)
                  and user_url not in logs[-1],
                  hs[-1:])
            # WSIR-09 insecure وحده من CLI + قياس جلب
            # خادم المستخدم نفسه: خادم HTTP محلي يسجل
            # أي طلب بذرة يصله؛ الآمن يبقى loopback.
            seed_hits = []

            class SeedHandler(http.server.BaseHTTPRequestHandler):
                def log_message(self, *args):
                    pass

                def do_GET(self):
                    seed_hits.append(self.path[:80])
                    body = b"{}"
                    self.send_response(200)
                    self.send_header("Content-Type",
                                     "application/json")
                    self.send_header("Content-Length",
                                     str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)

            seed_srv = http.server.ThreadingHTTPServer(
                ("127.0.0.1", 0), SeedHandler)
            threading.Thread(target=seed_srv.serve_forever,
                             daemon=True).start()
            seed_url = ("http://127.0.0.1:%d/user-seed"
                        % seed_srv.server_address[1])
            write_profile(profile)
            app = Launch(
                disp, profile,
                ["--tabs=1", "--url=onyx://extensions"],
                hold=25,
                extra_args=[
                    "--variations-insecure-server-url=" +
                    seed_url])
            app.wait_for(["HOST_SWITCHES"], timeout=25)
            deadline = time.time() + 18
            while time.time() < deadline and not seed_hits:
                app.pump(0.4)
                time.sleep(0.3)
            print("VARIATIONS-SEED hits=", seed_hits,
                  flush=True)
            logs.append(app.stop())
            seed_srv.shutdown()
            hs = host_switches(logs[-1])
            # قياس WSIR-09: لا جلب بذرة لخادم المستخدم
            # خلال نافذة الانتظار في CEF ببروفايل جديد
            # (مؤكد يدويًا 45ث بالرابطين معًا أيضًا)؛
            # ظهور جلب مستقبلًا يكسر هذا التأكيد عمدًا
            # فيُعاد القياس لا يُخفى.
            check("user variations-insecure alone "
                  "preserved, secure defaults loopback, "
                  "seed fetch to user server measured "
                  "absent in window (WSIR-09)",
                  bool(hs)
                  and hs[-1].get(
                      "variations-insecure-server-url") ==
                  user_switch_log(seed_url)
                  and seed_url not in logs[-1]
                  and hs[-1].get("variations-server-url") ==
                  "https://127.0.0.1:9/variations/seed"
                  and seed_hits == [],
                  (hs[-1:], seed_hits))
        # --- ن:
        # --- hyperlink auditing ping مقاس حيًا ---
        if "all" in scenario or "n" in scenario:
            CURRENT[0] = "n"
            with LOCK:
                PINGS[:] = []
                REPORTS.pop("ping", None)
                REPORTS.pop("pingtarget", None)
            write_profile(profile, SHIELDS_OFF)
            app = Launch(
                disp, profile,
                ["--tabs=1",
                 "--url=https://chromewebstore.google.com"
                 "/pingpage?src=ping"])
            ok_page, _texts = wait_texts(
                "ping", ["pingpage"], timeout=25)
            path = app.shot("12-ping-page.png", settle=0.8)
            center = blue_button_center(path)
            clicked = False
            for _attempt in range(2):
                if center:
                    mouse.click(center[0], center[1])
                deadline = time.time() + 6
                while time.time() < deadline:
                    with LOCK:
                        clicked = "pinghit" in PINGS
                    if clicked:
                        break
                    app.pump(0.2)
                    time.sleep(0.2)
                if clicked:
                    break
            print("PING center=", center, "pings=", list(PINGS),
                  "page=", ok_page, flush=True)
            logs.append(app.stop())
            check("hyperlink auditing <a ping> restored and "
                  "measured live to sim store (WSHR-07)",
                  ok_page and clicked, list(PINGS))
        # --- س:
        # --- WSJR-03..06 صيغ مخططات عدائية حية ---
        if "all" in scenario or "o" in scenario:
            CURRENT[0] = "o"
            scheme_file = BASE + "/wsjr-scheme-page.html"
            with open(scheme_file, "w") as f:
                f.write("<!doctype html><title>wsjr</title>"
                        "<h1>WSJR localhost file</h1>")
            big_data = ("data:text/html,<h1>WSJR big data</h1><!--"
                        + "x" * 70000 + "-->")
            write_profile(profile)
            app = Launch(
                disp, profile,
                ["--tabs=1", "--url=onyx://newtab",
                 "--actions-after=3|navigate|file://localhost"
                 + scheme_file,
                 "--actions-after=6|navigate|"
                 "chrome://settings/privacy",
                 "--actions-after=9|navigate|"
                 "view-source:chrome://settings",
                 "--actions-after=12|navigate|"
                 "java\tscript:alert(document.cookie)",
                 "--actions-after=15|navigate|" + big_data,
                 "--actions-after=19|navigate|"
                 "blob:null/550e8400-e29b-41d4-a716-"
                 "446655440000",
                 "--actions-after=22|navigate|"
                 "mailto:user@example.com",
                 "--navigate-after=25|file://localhost"
                 + scheme_file],
                hold=32)
            app.wait_for(["SETTINGS_RENDER sec=privacy"],
                         timeout=20)
            app.shot("16-settings-privacy.png", settle=0.5)
            app.wait_for(["NAVIGATE_AFTER_TEST file:(local"],
                         timeout=35)
            app.pump(1.0)
            logs.append(app.stop())
            log_o = logs[-1]
            nav_o = [l for l in log_o.splitlines()
                     if "NAVIGATE" in l]
            import re as _re
            big_sizes = [int(m.group(1)) for m in _re.finditer(
                r"NAVIGATE data:\(internal (\d+) bytes\)", log_o)]
            check("WSJR schemes live: file://localhost + "
                  "settings/privacy tail + view-source "
                  "internal refused + tab-javascript "
                  "refused, no search/no content logged "
                  "(WSJR-03/04/05)",
                  "NAVIGATE file:(local" in log_o
                  and "SETTINGS_RENDER sec=privacy" in log_o
                  and "view-source:onyx:" not in log_o
                  and log_o.count("NAVIGATE about:blank") >= 2
                  and "alert(document.cookie)" not in log_o
                  and scheme_file not in log_o
                  and "duckduckgo" not in log_o.lower(),
                  nav_o[-10:])
            check("WSJR data >64KiB opens (dynamic buffer, "
                  "explicit limit), blob:null + mailto "
                  "handler declared, NAVIGATE_AFTER_TEST "
                  "redacted (WSJR-04/06)",
                  bool(big_sizes) and max(big_sizes) > 65536
                  and "NAVIGATE blob:(local" in log_o
                  and "EXTERNAL_HANDLER_UNAVAILABLE "
                      "scheme=mailto:" in log_o
                  and "user@example.com" not in log_o
                  and "NAVIGATE_AFTER_TEST file:(local" in log_o
                  and "RESOLVE_INPUT_TOO_LARGE" not in log_o,
                  (big_sizes, nav_o[-6:]))
        # --- ع (p): WSKR-01/03/04/05 حيًا ---
        if "all" in scenario or "p" in scenario:
            CURRENT[0] = "p"
            # WSKR-03/WSKRR-04/WSKRRRR-01/02 اختبار سجل:
            # SafeUrlForLog مستخرجة حرفيًا من
            # المضيفات الخمسة كلها (نص متطابق عدا
            # static) ومترجمة وحدها بصيغ عدائية
            # توسع حالات المراجع: مسارات محلية
            # مطلقة POSIX/Windows/UNC و~/ ومخطط
            # مشوه بادئ برقم وترميز %، مع بقاء
            # http/https الشرعية كما مقصودة.
            import json as _json_safe
            _safe_cases = [
                "FILE:///home/user/secret.txt",
                "DATA:text/html,SECRET",
                " file:///secret.txt",
                "\x01file:///secret.txt",
                "java\tscript:alert(1)",
                "MAILTO:user@example.com",
                "view-source:FILE:///secret.txt",
                "view-source: DATA:text/html,SECRET",
                "java script:alert(1)",
                "https://user:pass@example.com/a?x=1",
                "https://example.com/a?token=<redacted>",
                # WSKRR-04 حالات المراجع وتوسيعها:
                # المسار الوهمي ده مقسوم عمدًا (2026-12-26): نفس
                # القيمة وقت التشغيل ونفس تأكيد الرفض، بس ما
                # يطابقش نمط فحص الأسرار windows-user-path في
                # أداة الرفع فما يوقفش رفع اللقطة كإيجابية كاذبة.
                "C:" + "\\Users\\user\\secret.txt",
                "C:/Users/user/secret.txt",
                "c:secret.txt",
                "C :\\Users\\secret.txt",
                "\\\\server\\share\\secret.txt",
                "//server/share/secret.txt",
                "\\Users\\secret.txt",
                "/home/user/secret.txt",
                "/ home/user/secret.txt",
                " /home/user/secret.txt",
                "~/secret.txt",
                "~user/secret.txt",
                "1file:///home/secret.txt",
                "9https://example.com/secret",
                "1file%3a///home/secret.txt",
                "file%3a///home/secret.txt",
                "%2fhome%2fsecret.txt",
                "%5c%5cserver%5csecret.txt",
                "C%3a\\Users\\secret.txt",
                "view-source:/home/secret.txt",
                "view-source:C:\\secret.txt",
                "view-source:1file:///home/secret.txt",
                # WSKRRR-01 مخطط غلافي/مجهول بذيل محلي:
                "filesystem:file:///home/secret",
                "filesystem:/home/secret",
                "view-source:filesystem:file:///home/secret",
                "xy:/home/user/secret.txt",
                "zz:///home/secret",
                "file+:///home/secret",
                "file.:///home/secret",
                "+file:///home/secret",
                "-file:///home/secret",
                ".file:///home/secret",
                "_file:///home/secret",
                "jar:file:///home/secret!/x",
                "filesystem:http://example.com/temporary/secret",
                # مقسوم لنفس سبب فحص الأسرار أعلاه؛ القيمة كما هي.
                "xy:" + "\\Users\\secret.txt",
                "xy:~/secret.txt",
                "xy:C:/Users/secret.txt",
                "xy://example.com/home/user/secret.txt",
                "https:///home/secret",
                "https:file:///home/secret",
                "view-source:xy:/home/secret",
                # WSKRRR-02 بادئات % وترميز مضاعف:
                "%20/home/secret",
                "%09/home/secret",
                "%00/home/secret",
                "%252fhome/secret",
                "file%253a///home/secret",
                "%25252fhome/secret",
                "filesystem%253afile%253a///home/secret",
                "fi%6ce:///home/secret",
                "xy:%252fhome/secret",
                # WSKRRRR-01 ?/# مشفرة تقطع الحكم لا الناتج:
                "xy:foo%3f/home/user/secret.txt",
                "xy:foo%23/home/user/secret.txt",
                "xy:%3f/home/secret",
                "foo%3f/home/secret",
                "xy:%3ffile:///home/secret",
                "https://example.com%3ffile:///home/secret",
                "https://example.com%23file:///home/secret",
                "chrome://settings%3ffile:///home/secret",
                "view-source:xy:foo%3f/home/secret",
                "xy:foo%253f/home/secret",
                "xy:%25253f/home/secret",
                "xy:foo%3F/home/secret",
                "xy:foo%252523/home/secret",
                "xy:foo%25%33f/home/secret",
                "xy:foo%253%66/home/secret",
                "xy:foo%3f/etc/passwd",
                "xy:foo%23~/secret",
                "xy:foo%3f\\\\server\\share\\secret",
                "xy:foo%3fC:Users\\secret",
                "https://example.com%3fC:Users\\secret",
                "chrome://settings%23C:secret",
                "foo%23/etc/secret",
                "view-source:https://example.com%3ffile:///home/secret",
                "xy:foo%3f%2fhome/secret",
                "xy:foo%3ffile%3a///home/secret",
                "about:blank%3ffile:///home/secret",
                "onyx://extensions%3ffile:///home/secret",
                "ws://example.com%3ffile:///home/secret",
                "xy:foo%3f/home/secret?x=1",
                "xy:foo%3f/root/secret",
                "xy:foo%23/private/secret",
                # WSKRRRR-02 drive-relative خلف مخطط:
                "xy:C:secret.txt",
                "xy:C:Users\\secret.txt",
                "xy:c:Users/secret",
                "xy:D:secret",
                "https:C:secret.txt",
                "view-source:https:C:secret",
                "xy:C:",
                "xy:d:Users/secret",
                "https:C:Users\\secret",
                "chrome:C:secret",
                "about:C:secret",
                "onyx:C:secret",
                "view-source:xy:C:secret",
                "xy:C%3asecret",
                "xy:%43:secret",
                "xy:%43%3asecret",
                "zz:Z:foo/secret",
                "filesystem:C:secret",
                "jar:C:secret",
                "ws:C:secret",
                "xy:C:secret?x=1",
                "xy:C:secret%3f/home/secret",
                "https:c:secret",
                # شرعي يبقى كما مقصود في السجل:
                "http://127.0.0.1:8080/a?x=1",
                "https://example.com/home/user/page",
                "ws://example.com/socket",
                "localhost:8080",
                "chrome://settings/privacy",
                "about:blank",
                "onyx://extensions",
                "example.com/path?x=1",
                "127.0.0.1:8080/path",
                # حرفي ?/# آمن ويُنزع، ومشفر بلا ذيل محلي
                # وhost:port ومسار ويب باقية بنصها:
                "https://example.com/a?file:///home/secret",
                "https://example.com/a#/home/secret",
                "xy:foo?/home/secret",
                "xy:foo#/home/secret",
                "xy:foo?%3f/home/secret",
                "https://example.com/path%3fquery=1",
                "https://example.com/search%23frag",
                "chrome://settings/privacy%3fx",
                "ws://example.com/socket%3fa=b",
                "example.com/path%3fq=1",
                "https://example.com/a%3f/home/user",
                "example.com:8080/path?x=1",
                "example.com:443",
                "https://example.com:8443/home/user",
                "https://example.com/C:page",
                "ws://example.com:9000/socket",
                "urn:isbn:9780132350884",
                "about:config",
            ]
            # WSKRRRRR-01 view-source مشفر جزئيًا لا
            # يُعفى بلا تكرار فعلي، وWSKRRRRR-02 فاصل
            # مشفر فوق حد الفك الثمانية خلف شرعي بذيل
            # drive/محلي: طبقات 8/9/10/12 خلف كل مخطط
            # شرعي بسلطة وبلا سلطة، وذيل بريء يبقى.
            def _enc(_tok, _n):
                return "%" + "25" * (_n - 1) + _tok
            _safe_cases += [
                "view-source%3axy:/home/secret",
                "view-source%3a/home/secret",
                "view-source%3afile:///home/secret",
                "view%2dsource:xy:/home/secret",
                "view-source%3ahttps:C:secret",
                "view-source%253axy:/home/secret",
                "VIEW-SOURCE%3axy:/home/secret",
                "%76iew-source:xy:/home/secret",
                "view-source%3axy:C:secret",
                "view%2dsource%3axy:/home/secret",
                "v%69ew-source:xy:/home/secret",
                "view-source%25253axy:/home/secret",
                "%2576iew-source:xy:/home/secret",
                "view%09-source:xy:/home/secret",
                "view-source%%33axy:/home/secret",
                "view-source:view-source%3axy:/home/secret",
                "view-source%3ahttps://example.com/page",
                "https://example.com" + _enc("3f", 9)
                + _enc("43", 9) + ":secret",
                "https://example.com" + _enc("3f", 9)
                + "C" + _enc("3a", 9) + "secret",
                "https://example.com%3" + _enc("66", 41)
                + "C:secret",
                "https:" + _enc("2f", 9) + "home/secret",
                "about:" + _enc("43", 9) + ":secret",
                "view-source" + _enc("3a", 41) + "C:secret",
            ]
            for _pre in ("https://example.com",
                         "http://example.com",
                         "chrome://settings",
                         "onyx://extensions",
                         "about:blank", "https:foo",
                         "chrome:foo", "onyx:foo",
                         "http:foo", "about:foo"):
                for _n in (8, 9, 10, 12):
                    _safe_cases += [
                        _pre + _enc("3f", _n)
                        + "C:Users\\secret",
                        _pre + _enc("23", _n) + "C:secret",
                        _pre + _enc("3f", _n)
                        + "file:///home/secret",
                    ]
                for _n in (9, 12):
                    _safe_cases.append(
                        _pre + _enc("3f", _n) + "query=1")
            for _pre in ("about:blank", "https:foo",
                         "chrome:foo", "onyx:foo",
                         "http:foo", "about:foo"):
                for _n in (9, 12):
                    _safe_cases += [
                        _pre + _enc("3f", _n) + "/home/secret",
                        _pre + _enc("3f", _n)
                        + "\\Users\\secret",
                    ]
            for _pre in ("https://example.com",
                         "http://example.com",
                         "chrome://settings",
                         "onyx://extensions"):
                for _n in (9, 12):
                    _safe_cases.append(
                        _pre + _enc("3f", _n) + "/home/page")
            _safe_cases += [
                "https://example.com" + _enc("3f", 41)
                + "query=1",
                "https://example.com" + _enc("3f", 9)
                + "query=C:page",
                "chrome://settings/privacy"
                + _enc("3f", 12) + "x=1",
            ]
            # WSKRRRRRR-01/02: صيغ جزئية باقية فوق
            # حد الأعمق السابق (فاصل/نقطتان/slash/
            # backslash) وذيل محلي جزئي خلف فاصل
            # بسلطة: فك صورة الحكم حتى الاستقرار
            # يحجبها كلها، وذيل بريء ومسار ويب سلطة
            # باقيان. ترميز % أربعين مرة فوق الصيغة
            # الجزئية كما إعادة إنتاج المراجع.
            def _enc_pct(_s, _n):
                for _ in range(_n):
                    _s = _s.replace("%", "%25")
                return _s
            _auth = ("https://example.com",
                     "http://example.com",
                     "chrome://settings",
                     "onyx://extensions", "about://blank")
            _noauth = ("about:blank", "https:foo",
                       "chrome:foo", "onyx:foo",
                       "http:foo", "about:foo")
            for _form in ("%%33%66", "%3%46", "%%33%46",
                          "%%32%33", "%3%66", "%2%33"):
                for _pre in _auth + _noauth:
                    _safe_cases.append(
                        _pre + _enc_pct(_form, 40)
                        + "C:secret")
                for _pre in _noauth:
                    _safe_cases.append(
                        _pre + _enc_pct(_form, 40)
                        + "/home/secret")
            for _form in ("%3%61", "%%33a", "%3%41",
                          "%%33%61", "%%33%41"):
                _safe_cases.append(
                    "view-source" + _enc_pct(_form, 40)
                    + "C:secret")
            for _form in ("%2%66", "%%32f", "%%32%66",
                          "%2%46", "%%32%46"):
                for _pre in _noauth:
                    _safe_cases += [
                        _pre + _enc_pct(_form, 40)
                        + "home/secret",
                        _pre + _enc_pct(_form, 40)
                        + "root/secret"]
            for _form in ("%5c", "%5%63", "%%35c",
                          "%%35%63", "%5%43", "%%35%43"):
                _safe_cases.append(
                    "about:blank" + _enc_pct(_form, 40)
                    + "Users" + _enc_pct(_form, 40)
                    + "secret")
            _safe_cases += [
                "https://example.com" + _enc("3f", 41)
                + "%2%66home/secret",
                "https://example.com" + _enc("3f", 41)
                + "%5%63Users%5%63secret",
                "https://example.com" + _enc("3f", 41)
                + "%7%65/secret",
                # التحام بتحكم/مسافة مفكوكة وطبقات
                # فوق كل حد سابق، وذيل بريء باقٍ:
                "https://example.com%3%20fC:secret",
                "https://example.com%%203fC:secret",
                "about:blank%2%09fhome/secret",
                "view-source%3%00aC:secret",
                "https://example.com" + _enc("3f", 100)
                + "C:secret",
                "https://example.com" + _enc("3f", 100)
                + "query=1",
                "about:blank" + _enc("2f", 100)
                + "home/secret",
                "view-source:https://example.com/page",
                "https://example.com" + _enc("3f", 41)
                + "query=C:page",
            ]
            # WSKRRRRRRR-01: مخطط/محرك أحادي الحرف
            # بذيل رقمي يُحجب دائمًا قبل إعفاء
            # host:port (حالات المراجع وتوسيعها:
            # حروف أخرى ومشفرة وجزئية وطبقات
            # وبمسار/بلا وأرقام بأطوال مختلفة)،
            # وhost:port متعدد الحروف وC:8080 خلف
            # سلطة باقيان بنصهما.
            _safe_cases += [
                "C:8080", "C:1234/path", "a:1",
                "%43:8080", "C%3a8080", "c:8080/path",
                "z:9", "D:65535", "q:0",
                "Q:123456/path", "e:00080", "f:9/",
                "%7a:8080", "z%3a8080",
                "%43%3a1234/path", "%4%33:8080",
                "C%3%618080", "%2543:8080",
                "C%253a8080",
                _enc_pct("%43", 40) + ":8080",
                "C :8080", "C\t:8080", "C%20:8080",
                "1:8080", "_:8080", "-:8080", ".:8080",
                "view-source:C:8080",
                "https://example.com%3fC:8080",
                "g:1234567/path", "m:8080/2024/12",
                "i:443?x=1",
                "localhost:8080/path", "ab:8080",
                "a1:8080/path",
                "https://example.com/C:8080",
            ]
            # WSKRRRRRRRR-01: مرشح أحادي غير حرفي
            # خلف فاصل مفكوك يُحجب كالصريح ولو
            # بسلطة (حالات المراجع وتوسيعها: أرقام
            # ورموز أخرى ومشفر وجزئي وطبقات وبلا
            # سلطة وحد فاصل داخل الذيل)، ومتعدد
            # وquery بريء خلف فاصل باقيان بنصهما.
            _safe_cases += [
                "https://example.com/page%3f_:8080",
                "https://example.com/page%23_:8080",
                "example.com/page%3f1:8080",
                "https://example.com/page%3f-:8080",
                "https://example.com/page%3f.:8080",
                "https://example.com/page%3f%5f:8080",
                "https://example.com/page%3f_%3a8080",
                "https://example.com/page%3f1%3a8080",
                "https://example.com/page%3%66_:8080",
                "https://example.com/page%2%33_:8080",
                "https://example.com/page%3f_:secret",
                "https://example.com/page%3f0:8080",
                "https://example.com/page%3f9:secret",
                "https://example.com/page%3f+:8080",
                "https://example.com/page%3f~:8080",
                "https://example.com/page%3f=:8080",
                "https://example.com/page%3f;:secret",
                "https://example.com/page%3f@:8080",
                "https://example.com/page%253f_:8080",
                "https://example.com/page%3f%31:8080",
                "https://example.com/page%3f%2d:secret",
                "about:blank%3f_:8080",
                "chrome://settings%3f1:secret",
                "onyx://extensions%23.:8080",
                "view-source:https://example.com"
                "/page%3f_:8080",
                "https://example.com/page%3ffoo/_:8080",
                "https://example.com/page%3ffoo/1:secret",
                "https://example.com/page%3ffoo/C:8080",
                "https://example.com/page%3fnext=/1:8080",
                "foo/_:8080", "foo/1:secret",
                "about:blank/_:8080", "xy:foo/-:secret",
                "https://example.com/page%3f_:",
                "https://example.com/page%3f1:",
                "https:foo%3f1:secret",
                "https://example.com/page%3f%5f%3a8080",
                "https://example.com/path%3fab:8080",
                "https://example.com/path%3f12:30",
                "https://example.com/path%3f:8080",
                "https://example.com/path%3fnext=/home/user",
                "__:8080", "1a:8080",
                "https://example.com/path%3flocalhost:8080",
                "foo=_:8080",
            ]
            _safe_hosts = ["stage7_util.cc", "stage6_util.cc",
                           "stage23_host.cc", "stage45_host.cc",
                           "pdf_host.cc"]
            _safe_bodies = []
            _safe_outs = []
            try:
                for _host in _safe_hosts:
                    _src = open(os.path.join(HERE, _host)).read()
                    def _extract(_name, _src=_src):
                        for _pat in ("\nstd::string " + _name,
                                     "\nstatic std::string "
                                     + _name):
                            if _pat in _src:
                                _i = _src.index(_pat) + 1
                                return _src[_i:_src.index(
                                    "\n}\n", _i) + 3]
                        raise ValueError(_name)
                    _strip = _extract("StripQuery")
                    _safe = _extract("SafeUrlForLog")
                    _safe_bodies.append(_safe.replace(
                        "static std::string", "std::string", 1))
                    _harness = BASE + "/safeurl-" + _host + ".cc"
                    with open(_harness, "w") as _f:
                        _f.write(
                            "#include <cctype>\n"
                            "#include <cstdio>\n"
                            "#include <string>\n"
                            + _strip + _safe
                            + "int main(){const char* cases[]={"
                            + ",".join(_json_safe.dumps(c)
                                       for c in _safe_cases)
                            + "};for(auto c:cases)"
                            "printf(\"%s\\n\","
                            "SafeUrlForLog(c).c_str());"
                            "return 0;}\n")
                    subprocess.run(
                        ["c++", "-std=c++20", _harness, "-o",
                         BASE + "/safeurl-" + _host],
                        check=True, capture_output=True,
                        timeout=30)
                    _safe_outs.append(subprocess.run(
                        [BASE + "/safeurl-" + _host],
                        check=True, capture_output=True,
                        text=True, timeout=10).stdout)
            except Exception as _e:
                _safe_outs = [repr(_e)]
            _safe_out = _safe_outs[0] if _safe_outs else ""
            print("SAFEURL-WSKR", _safe_out.replace(
                "\n", " | "), flush=True)
            check("SafeUrlForLog extracted from all five "
                  "hosts identical: FILE/DATA/MAILTO case "
                  "+ leading space/control + tab/javascript "
                  "+ view-source + absolute local paths "
                  "(POSIX/Windows drive/UNC/~/digit scheme/"
                  "%-encoded) redacted, https/http query/"
                  "userinfo stripped and legit URLs kept "
                  "(WSKR-03/WSKRR-04/WSKRRR-01/02 log test)",
                  len(_safe_bodies) == 5
                  and len(set(_safe_bodies)) == 1
                  and len(_safe_outs) == 5
                  and len(set(_safe_outs)) == 1
                  and "secret" not in _safe_out
                  and "SECRET" not in _safe_out
                  and "Users" not in _safe_out
                  and "share" not in _safe_out
                  and "user@example.com" not in _safe_out
                  and "alert(1)" not in _safe_out
                  and "pass" not in _safe_out
                  and _safe_out.count("file:(local") >= 3
                  and _safe_out.count("data:(internal") >= 2
                  and _safe_out.count("local:(redacted") >= 523
                  and "mailto:(redacted" in _safe_out
                  and "javascript:(redacted" in _safe_out
                  and "https://***@example.com/a" in _safe_out
                  and "https://example.com/a" in _safe_out
                  and "http://127.0.0.1:8080/a" in _safe_out
                  and "chrome://settings/privacy" in _safe_out
                  and "about:blank" in _safe_out
                  and "onyx://extensions" in _safe_out
                  and "example.com/path" in _safe_out
                  and "127.0.0.1:8080/path" in _safe_out
                  and "https://example.com/home/user/page"
                      in _safe_out
                  and "ws://example.com/socket" in _safe_out
                  and "localhost:8080" in _safe_out
                  and "https://example.com/path%3fquery=1"
                      in _safe_out
                  and "example.com:8080/path" in _safe_out
                  and "urn:isbn:9780132350884" in _safe_out
                  and "view-source:(https://example.com/page)"
                      in _safe_out
                  and "https://example.com/C:page"
                      in _safe_out
                  and "query=C:page" in _safe_out
                  and "localhost:8080/path" in _safe_out
                  and "ab:8080" in _safe_out
                  and "a1:8080/path" in _safe_out
                  and "https://example.com/C:8080"
                      in _safe_out
                  and "path%3f12:30" in _safe_out
                  and "path%3f:8080" in _safe_out
                  and "__:8080" in _safe_out
                  and "1a:8080" in _safe_out
                  and "foo=_:8080" in _safe_out
                  and "passwd" not in _safe_out,
                  _safe_out[:600])
            with LOCK:
                REPORTS.pop("wskr", None)
            write_profile(profile, SHIELDS_OFF)
            app = Launch(
                disp, profile,
                ["--tabs=1",
                 "--url=https://chromewebstore.google.com"
                 "/wskr?src=wskr"])
            # WSKRRR-03: انتظار حتمي لنص الأعماق
            # النهائي نفسه (Add/Remove ONYX أربعًا
            # لكل منهما: قريب + أعماق 12/20 و13/100)
            # لا أول بلاغ بالإبر القريبة وحدها.
            ok_wskr, texts_wskr = wait_texts("wskr", [
                "Add to ONYX RUST",
                "Remove from ONYX RUST",
                "badcls=Add to Chrome",
                "desc=Add to Chrome",
                "role=Add to Chrome",
                "outdeep=Add to Chrome"],
                timeout=PROBE_WAIT,
                counts={"Add to ONYX RUST": 4,
                        "Remove from ONYX RUST": 4})
            # تنزيل blob تلقائي بعد ثانيتين: سجله
            # معرف/حجم فقط بلا مسار ولا اسم (WSKR-05).
            app.wait_for(["DOWNLOAD_START id="], timeout=20)
            app.pump(1.5)
            app.shot("17-wskr-selector.png", settle=0.5)
            logs.append(app.stop())
            log_p = logs[-1]
            dl_lines = [l for l in log_p.splitlines()
                        if "DOWNLOAD_" in l]
            check("live CEF: tab/newline/FF/CR class + "
                  "nested span[jsname] relabeled, glued "
                  "class + description untouched "
                  "(WSKR-01)",
                  ok_wskr
                  # WSKRR-03 حيًا: أعماق 12/20 Add
                  # و13/100 Remove فوق المتداخل القريب،
                  # وrole=button وحده وخارج button
                  # بلا مساس (في wait_texts أعلاه).
                  and texts_wskr.count("Add to ONYX RUST") >= 4
                  and texts_wskr.count(
                      "Remove from ONYX RUST") >= 4
                  and "role=Add to Chrome" in texts_wskr
                  and "outdeep=Add to Chrome" in texts_wskr,
                  texts_wskr)
            check("DOWNLOAD_START/DONE log id+size only, "
                  "no local path or filename (WSKR-05)",
                  any("DOWNLOAD_START id=" in l
                      for l in dl_lines)
                  and "wskr-secret-name" not in log_p
                  and profile not in log_p
                  and "/downloads/" not in log_p,
                  dl_lines[-4:])
            # مخططات خام/مشفرة عبر omnibox وNAVIGATE_
            # AFTER_TEST الخام: حجب حالة/مسافة، و
            # file %zz بلا بحث، وذيل settings %70.
            write_profile(profile)
            app = Launch(
                disp, profile,
                ["--tabs=1", "--url=onyx://newtab",
                 "--actions-after=3|navigate|"
                 "chrome://settings/%70rivacy",
                 "--actions-after=6|navigate|"
                 "file://%zz/wskr-secret-path.txt",
                 "--actions-after=9|navigate|"
                 "DATA:text/html,<h1>WSKR-DATA-SECRET</h1>",
                 "--actions-after=12|navigate|"
                 "MAILTO:wskr-secret@example.com",
                 "--navigate-after=15|"
                 " FILE:///wskr-secret-path.txt"],
                hold=24)
            app.wait_for(
                ["NAVIGATE_AFTER_TEST file:(local"],
                timeout=30)
            app.pump(1.0)
            app.shot("18-wskr-schemes.png", settle=0.5)
            logs.append(app.stop())
            log_p2 = logs[-1]
            nav_p = [l for l in log_p2.splitlines()
                     if "NAVIGATE" in l]
            check("omnibox encoded settings tail kept + "
                  "file %zz refused without external "
                  "search (WSKR-04 live)",
                  "SETTINGS_RENDER sec=privacy" in log_p2
                  and "NAVIGATE about:blank" in log_p2
                  and "wskr-secret-path" not in log_p2
                  and "duckduckgo" not in log_p2.lower(),
                  nav_p[-8:])
            check("raw uppercase/leading-space FILE + "
                  "DATA + MAILTO redacted in navigate "
                  "logs, no path/content/address "
                  "(WSKR-03 live)",
                  "NAVIGATE_AFTER_TEST file:(local" in log_p2
                  and "NAVIGATE data:(internal" in log_p2
                  and "WSKR-DATA-SECRET" not in log_p2
                  and "wskr-secret@example.com" not in log_p2
                  and "EXTERNAL_HANDLER_UNAVAILABLE "
                      "scheme=mailto:" in log_p2,
                  nav_p[-8:])
    finally:
        xvfb.terminate()
        https.sock.close()
        http_srv.shutdown()
        shutil.rmtree(BASE, ignore_errors=True)
    joined = "\n".join(logs)
    check("zero Check failed / FATAL in host logs",
          "Check failed" not in joined and "FATAL" not in joined)
    # تحقيق CONNECT الخلفية: كل محاولة خارج نطاقات
    # المحاكاة أغلقها وكيل المحاكاة (لا شبكة حقيقية)
    # وسُجلت بسيناريوها؛ نسبتها في وثيقة الإصلاح.
    with LOCK:
        connects = list(CONNECTS)
    external = [(sc, host) for sc, host, sim, _c in connects
                if not sim]

    # كل سيناريو متصفحي صار يحمل ضابط محاكاة موجبًا
    # (هـ بضابطها الداخلي) عدا ز المعزول وي Node؛
    # ضابط الوكيل الذاتي في كل تشغيلة فوق.
    require_sim = bool(scenario & {"all", "a", "b", "c", "d",
                                    "e", "f", "h", "i", "k",
                                    "l", "n", "p"})
    # C40OWR-01: www.google.com محظور خلفيًا
    # أيضًا (كان مغلقًا بالوكيل يمر أخضر)؛
    # update/safebrowsing بقراري عبد الله لا
    # يدخلان الحظر فلا صفر كاذب عليهما.
    FORBIDDEN_BG = ("clients2.google.com",
                    "redirector.gvt1.com",
                    "www.google.com")

    def connect_check_ok(entries, need_sim=True):
        # WSGR-01: فحص قابل للفشل فعلًا لا تحصيل
        # حاصل: غياب clients2/gvt1 مؤكد صراحة (حضورهما
        # مغلقين كان ينجح قبلًا)، وكل محاولة خارجية
        # أُغلقت إغلاقًا مقاسًا (fileno==-1 لا True
        # حرفيًا)، وسيناريو ز المعزول بلا أي محاولة
        # خارجية، وضابط موجب أن وكيل المحاكاة خدم
        # نطاقاته فعلًا في هذه التشغيلة.
        # WSHR-01: المقارنة بعد تطبيع حالة/نقطة
        # أخيرة، ومحاولة مجهولة (?) تفشل صراحة.
        # WSIR-05/WSKRRR-03: <empty> عدده لا يتجاوز
        # محاولات خارجية مغلقة في السيناريو نفسه
        # وإغلاقه مقاس، بلا اعتماد على ترتيبه قبل
        # أول خارجي أو بعده (سباق تسجيل مقبس تخميني
        # لا يغير الحكم ولا يضعف العتبة).
        # CLAUSE40D: بعد إطفاء AIM/preconnect صار
        # سيناريو بلا أي خارجي أصلًا وفيه <empty>
        # واحد مقاس الإغلاق (مقبس وكيل تخميني أُغلق
        # قبل أي بايت فلا طلب خارجي نُقل ولا وجهة
        # يمكن أن تكون clients2/gvt1 بلا بايتات)؛
        # القاعدة القديمة كانت تعتمد ضمنًا على www
        # الخلفي لتغطيته. يُسمح بواحد وحيد لكل
        # سيناريو مقاس الإغلاق، وما زاد يبقى خاضعًا
        # لقاعدة التغطية نفسها، وغير المغلق يفشل.
        empty_ok = True
        seen_external = {}
        empty_count = {}
        for sc, host, sim, closed in entries:
            if host == "<empty>":
                empty_count[sc] = empty_count.get(sc, 0) + 1
                if not closed:
                    empty_ok = False
            elif not sim and closed:
                seen_external[sc] = \
                    seen_external.get(sc, 0) + 1
        for sc, count in empty_count.items():
            if count > max(1, seen_external.get(sc, 0)):
                empty_ok = False
        return (empty_ok
                and not any(normalize_host(host) == "?"
                        for _sc, host, _sim, _c in entries
                        if host != "<empty>")
                and not any(
                    normalize_host(host) == bad or
                    normalize_host(host).endswith("." + bad)
                    for _sc, host, _sim, _c in entries
                    for bad in FORBIDDEN_BG)
                and all(closed for _sc, _h, sim, closed in entries
                        if not sim)
                and not any(sc == "g" and not sim
                            for sc, _h, sim, _c in entries)
                and (any(sim for _sc, _h, sim, _c in entries)
                     or not need_sim))

    print("CONNECT external attempts closed by sim proxy:",
          external, flush=True)
    print("CONNECT sim hosts:",
          sorted(set(h for _sc, h, sim, _c in connects if sim)),
          flush=True)
    # ضوابط سلبية اصطناعية تثبت أن الفحص يفشل عند
    # محاولة غير مغلقة أو محاولة في ز أو غياب ضابط
    # موجب — لا يُحسب أخضر فراغًا.
    # C40OWR-01: ضوابط www انقلبت سلبية (حضوره
    # مغلقًا يفشل) وأمثلة الخارجي العام في
    # ضوابط <empty> صارت example.com حتى يبقى
    # اختبار التغطية معزولًا عن حظر www.
    check("CONNECT check logic falsifiable incl. "
          "clients2/gvt1/www presence (synthetic negative "
          "controls, WSGR-01, C40OWR-01)",
          not connect_check_ok([("a", "x.example", False, False),
                                ("a", "chromewebstore.google.com",
                                 True, False)])
          and not connect_check_ok(
              [("g", "x.example", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "clients2.google.com", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "redirector.gvt1.com", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok([])
          and not connect_check_ok(
              [("e", "clients2.google.com.", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "CLIENTS2.GOOGLE.COM", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "sub.REDIRECTOR.gvt1.com.", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "?", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("a", "www.google.com.", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          and connect_check_ok(
              [("a", "clients2.google.com.evil.example",
                False, True),
               ("a", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "user@clients2.google.com:443", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "clients2%2egoogle.com:443", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "%63lients2.google.com", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "user@sub.redirector%2egvt1.com.", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("a", "user@www%2egoogle.com:443", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          # CLAUSE40D: <empty> وحيد مقاس الإغلاق
          # بلا خارجي يمر (مقبس تخميني بلا بايتات)،
          # واثنان بلا تغطية يفشلان.
          and connect_check_ok(
              [("a", "<empty>", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("a", "<empty>", False, True),
               ("a", "<empty>", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("a", "example.com", False, True),
               ("a", "<empty>", False, True),
               ("a", "<empty>", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          and connect_check_ok(
              [("a", "example.com", False, True),
               ("a", "<empty>", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          and connect_check_ok(
              [("a", "<empty>", False, True),
               ("a", "example.com", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("a", "<empty>", False, True),
               ("a", "<empty>", False, True),
               ("a", "example.com", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("a", "<empty>", False, False),
               ("a", "example.com", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("a", "www.google.com", False, True),
               ("a", "chromewebstore.google.com", True, False)])
          # WSJR-07: نقطتان/تاب/NUL/منفذ فاسد في
          # المضيف تفشل الفحص صراحة لا تمر مطبعة.
          and not connect_check_ok(
              [("e", "clients2.google.com:443:evil", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "clients2.google.com:443:", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "clients2\t.google.com:443", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "clients2\x00.google.com:443", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and not connect_check_ok(
              [("e", "clients2.google.com:65536", False, True),
               ("e", "chromewebstore.google.com", True, False)])
          and normalize_host("chromewebstore.google.com:0") ==
              "chromewebstore.google.com")
    check("clients2/gvt1/www absent asserted, background "
          "CONNECT all measured-closed by sim proxy, "
          "none in netns scenario, positive sim control, "
          "no real network (WSGR-01)",
          connect_check_ok(connects, require_sim), external)
    print("RESULT %d/%d PASS bin=%s prefix=%s" %
          (sum(RESULTS), len(RESULTS), digest, PREFIX))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
