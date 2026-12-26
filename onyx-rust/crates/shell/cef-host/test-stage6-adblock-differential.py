#!/usr/bin/env python3
"""فحص تفاضلي دائم لمضيف stage6: عزل طلبات العادية/الخاصة
وredirect/removeparam في المضيف الحي (TEAM10-ADBLOCK-HOST).

أصله فحص TEAM9 التفاضلي 7/7 الذي لم يُحفظ في الشجرة
(عيب إثبات وثّقته مراجعة TEAM9)؛ هذا الملف يحفظه
ويوسّعه: بروفايل عادية مزروع بفلاتر مخصصة و
`gpc_enabled=false`، وخادم HTTP محلي يسجّل ما وصله
فعلًا، وتشغيلان Xvfb (عادية ثم `--private`)، وثالث
لتنقّل رئيسي removeparam. الحكم من طلبات الخادم
وسجل المضيف، لا من ادعاء الواجهة.

الاستعمال:
  ONYX_STAGE6_BIN=~/.cache/cef-spike-work/run/onyx-team10-stage6 \
      python3 test-stage6-adblock-differential.py
بلا ONYX_BIN/ONYX_STAGE6_BIN صريح يفشل مغلقًا
(IMMRR-01). خروج 0 =
كل الفحوص PASS. لا جهاز عبد الله ولا Brave هنا؛
مستوى الإثبات محلي Linux CEF/Xvfb عند Muse.
"""
import http.server
import os
import shutil
import subprocess
import sys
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
    for _v in ("ONYX_BIN", "ONYX_STAGE6_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
BASE = os.path.expanduser("~/.cache/onyx-team10-differential-%d" % os.getpid())
# إقلاع CEF تحت حمل فرق متوازية قد يتجاوز 15 ثانية قبل
# أول مورد فرعي (مثبت في أول تشغيل TEAM10)؛ مهلة سخية
# افتراضيًا وتُقصّر بالبيئة عند هدوء الجهاز.
HOLD = int(os.environ.get("ONYX_DIFF_HOLD", "20"))
PROFILE = os.path.join(BASE, "profile")
HITS = []  # (path_with_query, sec_gpc_header_or_None)
LOCK = threading.Lock()

FILTERS = """\
/custom-blocked*
/redir-script*$redirect=noop.js
/redir-pixel*$redirect=1x1.gif
/redir-unknown*$redirect=no-such-thing.js
/landing*$removeparam=utm_*
/landing*$removeparam=fbclid
/landing-page*$removeparam=utm_*
"""

PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>adblock differential</title></head><body><h1>diff</h1>
<script>
function beacon(p){ fetch(p).catch(function(){}); }
var s1=document.createElement('script'); s1.src='/custom-blocked.js';
s1.onload=function(){beacon('/beacon-custom-loaded')};
s1.onerror=function(){beacon('/beacon-custom-error')};
document.head.appendChild(s1);
var s2=document.createElement('script'); s2.src='/redir-script.js';
s2.onload=function(){beacon('/beacon-redir-onload')};
s2.onerror=function(){beacon('/beacon-redir-onerror')};
document.head.appendChild(s2);
var s3=document.createElement('script'); s3.src='/redir-unknown.js';
s3.onload=function(){beacon('/beacon-unknown-onload')};
s3.onerror=function(){beacon('/beacon-unknown-onerror')};
document.head.appendChild(s3);
var s4=document.createElement('script'); s4.src='/blocked-tracker.js';
s4.onload=function(){beacon('/beacon-tracker-loaded')};
s4.onerror=function(){beacon('/beacon-tracker-error')};
document.head.appendChild(s4);
var img=new Image();
img.onload=function(){beacon('/beacon-pixel-onload')};
img.onerror=function(){beacon('/beacon-pixel-onerror')};
img.src='/redir-pixel.gif';
fetch('/landing?utm_source=x&keep=1&fbclid=y').catch(function(){});
fetch('/echo-gpc').catch(function(){});
</script></body></html>"""

LANDING_PAGE = """<!doctype html><html><head><meta charset=utf-8>
<title>landing</title></head><body><h1>landing</h1></body></html>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        with LOCK:
            HITS.append((self.path, self.headers.get("Sec-GPC")))
        path = urllib.parse.urlparse(self.path).path
        if path == "/page":
            body, ctype = PAGE.encode(), "text/html; charset=utf-8"
        elif path == "/landing-page":
            body, ctype = LANDING_PAGE.encode(), "text/html; charset=utf-8"
        elif path.endswith(".js"):
            # سكربت حقيقي من الخادم: وصوله يعني لا حجب/لا redirect.
            body, ctype = b"fetch('/beacon-real-script');", "application/javascript"
        elif path.endswith(".gif"):
            body, ctype = b"GIF89a", "image/gif"
        else:
            body, ctype = b"ok", "text/plain"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def hit_paths():
    with LOCK:
        return [p for p, _ in HITS]


def clear_hits():
    with LOCK:
        HITS.clear()


def gpc_for(path):
    with LOCK:
        return [g for p, g in HITS if urllib.parse.urlparse(p).path == path]


def run_host(display, args, hold=7):
    env = dict(
        os.environ,
        ONYX_ALLOW_NO_SANDBOX="1",
        DISPLAY=display,
        ONYX_PROFILE_DIR=PROFILE,
    )
    proc = subprocess.Popen(
        [BIN] + args,
        cwd=RUN,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    try:
        out, _ = proc.communicate(timeout=hold + 60)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out or ""


CHECKS = []


def check(name, ok, detail=""):
    CHECKS.append(ok)
    print("%s %s%s" % ("PASS" if ok else "FAIL", name,
                       (" :: " + detail) if detail and not ok else ""))


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "filters.txt"), "w") as f:
        f.write(FILTERS)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("gpc_enabled=false\n")

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    page = "http://127.0.0.1:%d/page" % port

    display = ":%d" % (190 + os.getpid() % 20)
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        # --- عادية: فلاترها وGPC مطفأ عندها ---
        clear_hits()
        rc, out = run_host(display, [
            "--profile-dir=" + PROFILE, "--url=" + page,
            "--hold-seconds=%d" % HOLD, "--no-restore"], hold=HOLD)
        paths = hit_paths()
        check("normal exit 0", rc == 0, "rc=%r" % rc)
        check("normal custom-blocked never reaches server",
              "/custom-blocked.js" not in paths, repr(paths))
        check("normal redirect script served locally (onload, no server hit)",
              "/beacon-redir-onload" in paths
              and "/redir-script.js" not in paths, repr(paths))
        check("normal redirect pixel served locally (onload, no server hit)",
              "/beacon-pixel-onload" in paths
              and "/redir-pixel.gif" not in paths, repr(paths))
        check("normal unknown redirect cancelled (onerror, no server hit)",
              "/beacon-unknown-onerror" in paths
              and "/redir-unknown.js" not in paths, repr(paths))
        check("normal bundled tracker blocked",
              "/blocked-tracker.js" not in paths, repr(paths))
        check("normal removeparam strips utm_*/fbclid, keeps rest",
              "/landing?keep=1" in paths, repr(paths))
        check("normal no Sec-GPC (profile gpc_enabled=false)",
              gpc_for("/echo-gpc") == [None], repr(gpc_for("/echo-gpc")))
        check("normal host log redirect+removeparam",
              "REDIRECT_RESOURCE" in out and "REMOVEPARAM" in out
              and "REDIRECT_RESOURCE_UNKNOWN" in out)

        # --- خاصة: فلاتر العادية لا تتسرب، GPC افتراضيها ---
        clear_hits()
        rc, out = run_host(display, [
            "--private", "--profile-dir=" + PROFILE, "--url=" + page,
            "--hold-seconds=%d" % HOLD, "--no-restore"], hold=HOLD)
        paths = hit_paths()
        check("private exit 0", rc == 0, "rc=%r" % rc)
        check("private custom-blocked reaches server (no filter leak)",
              "/custom-blocked.js" in paths, repr(paths))
        check("private redirect rule does not leak (real script fetched)",
              "/redir-script.js" in paths, repr(paths))
        check("private removeparam does not leak (params intact)",
              "/landing?utm_source=x&keep=1&fbclid=y" in paths, repr(paths))
        check("private bundled tracker still blocked",
              "/blocked-tracker.js" not in paths, repr(paths))
        check("private Sec-GPC default on",
              gpc_for("/echo-gpc") == ["1"], repr(gpc_for("/echo-gpc")))

        # --- تنقّل رئيسي: removeparam على document ---
        clear_hits()
        landing = ("http://127.0.0.1:%d/landing-page?utm_source=x&keep=1"
                   % port)
        rc, out = run_host(display, [
            "--profile-dir=" + PROFILE, "--url=" + landing,
            "--hold-seconds=%d" % HOLD, "--no-restore"], hold=HOLD)
        paths = hit_paths()
        check("main-frame exit 0", rc == 0, "rc=%r" % rc)
        check("main-frame removeparam strips utm_* on navigation",
              "/landing-page?keep=1" in paths, repr(paths))
    finally:
        xvfb.terminate()
        server.shutdown()
        shutil.rmtree(BASE, ignore_errors=True)

    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    sys.exit(main())
