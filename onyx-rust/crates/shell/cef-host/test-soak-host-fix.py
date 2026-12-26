#!/usr/bin/env python3
"""اختبار مستهدف لإصلاحات مضيف SOAK ‏(H1-H4) محليًا CEF/Xvfb.

- H2/TEAM11: تبويب عارضه محجوب بـXHR متزامن لا يرد على
  قياس الحالة لا يُعلَّق أبدًا (أُلغي مخرج «غير مقاس»:
  كان يعلّق نموذجًا/صوتًا لم يُقَس قط تحت الحمل)؛
  العادي المقاس يُعلَّق، والمحجوب يبقى حيًا للتفعيل.
  ثمن معلن: ذاكرة المحجوب محتجزة حتى يرد أو يُغلق.
- H3: تبويب يتنقل كل 700ms لا يُعلَّق وسط تنقّله رغم
  عتبة خمول 8 ثوانٍ (الخمول من بدء التنقّل لا انتهائه).
- H4: سجل COALESCED_UI يثبت طلبات أكثر من دفعات.
- H2/H5: تبويب بتنزيل بطيء جارٍ لا يُعلَّق حتى يكتمل
  التنزيل (TAB_SUSPEND_SKIPPED_DOWNLOAD ثم DOWNLOAD_DONE).
- H1: نافذة خاصة تُفتح وتُغلق داخل العملية نفسها بينما
  العادية حية؛ لا انهيار وخروج نظيف (مهام دورية محروسة
  بالإغلاق، لا استطلاع نافذة مدمرة).
خادم loopback محلي فقط، لا جهاز عبد الله ولا نشر.
"""
import http.server
import os
import select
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
    for _v in ("ONYX_BIN", "ONYX_SOAK_HOST_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
BASE = os.path.expanduser("~/.cache/onyx-soak-host-fix/test-%d" % os.getpid())
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(("PASS " if ok else "FAIL ") + name +
          (" " + detail if detail else ""), flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        path = self.path.split("?")[0]
        if path == "/file":
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Disposition",
                             "attachment; filename=slow.bin")
            self.send_header("Content-Length", str(30 * 10240))
            self.end_headers()
            for i in range(30):
                self.wfile.write(b"x" * 10240)
                self.wfile.flush()
                # توقف 15ث بلا تقدم: يتجاوز خمول التبويب
                # عتبة 8ث فيُحاول التعليق ويُرفض بالحارس.
                time.sleep(15 if i == 9 else 0.7)
            return
        elif path == "/dlpage":
            body = (b"<html><head><title>dl</title></head><body>dl"
                    b"<script>setTimeout(function(){var f=document"
                    b".createElement('iframe');f.src='/file';"
                    b"document.body.appendChild(f)},1000);</script>"
                    b"</body></html>")
        elif path == "/slow":
            time.sleep(120)
            body = b"slow"
        elif path == "/blocked":
            body = (b"<html><head><title>blocked</title></head><body>"
                    b"<script>var x=new XMLHttpRequest();"
                    b"x.open('GET','/slow',false);x.send();</script>"
                    b"blocked</body></html>")
        elif path == "/nav":
            body = (b"<html><head><title>nav</title></head><body>nav"
                    b"<script>var n=parseInt(new URLSearchParams("
                    b"location.search).get('n')||'0');"
                    b"setTimeout(function(){location.replace("
                    b"'/nav?n='+(n+1))},700);</script></body></html>")
        else:
            body = (b"<html><head><title>plain</title></head>"
                    b"<body>plain</body></html>")
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


class Launch:
    def __init__(self, display, profile, args, hold=75):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=profile,
                   TMPDIR=os.path.join(BASE, "tmp"))
        os.makedirs(env["TMPDIR"], exist_ok=True)
        full = [BIN, "--width=1280", "--height=800", "--lang=en",
                "--profile-dir=" + profile,
                "--hold-seconds=%d" % hold] + args
        self.proc = subprocess.Popen(full, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""

    def wait_for(self, needles, timeout=60):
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
            if self.proc.poll() is not None:
                break
        return all(n in self.buf for n in needles)

    def finish(self, timeout=90):
        try:
            out, _ = self.proc.communicate(timeout=timeout)
            self.buf += out or ""
            return self.proc.returncode
        except subprocess.TimeoutExpired:
            self.proc.kill()
            out, _ = self.proc.communicate()
            self.buf += out or ""
            return "timeout"


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE)
    server = http.server.ThreadingHTTPServer(("0.0.0.0", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = None
    xvfb = None
    for cand in range(210, 240):
        d = ":%d" % cand
        if os.path.exists("/tmp/.X11-unix/X%d" % cand):
            continue
        xvfb = subprocess.Popen(["Xvfb", d, "-screen", "0", "1280x800x24"],
                                stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if xvfb.poll() is None:
            display = d
            break
    if not display:
        print("FAIL no free Xvfb display")
        return 2
    try:
        # --- H2/H3/H4: جلسة مزروعة بأربعة تبويبات ---
        profile = os.path.join(BASE, "p1")
        os.makedirs(profile)
        with open(os.path.join(profile, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=en\n")
        # أصل loopback مستقل لكل تبويب حتى لا تتشارك
        # عملية عارض واحدة فيحجب المحجوبُ البقية (SOAK-03).
        tabs = [(1, "/plain?active=1"), (2, "/blocked"),
                (3, "/nav?n=0"), (4, "/plain?idle=1")]
        with open(os.path.join(profile, "session.txt"), "w") as f:
            f.write("onyx-session-v2\tclean=1\tactive=0\n")
            for host, t in tabs:
                f.write("http://127.0.0.%d:%d%s\tt\t0\t0\t0\t\t0\t-1\n"
                        % (host, port, t))
        app = Launch(display, profile,
                     ["--suspend-idle-seconds=8",
                      "--activate-after=58:1"], hold=72)
        # انتظر تعليق العادي المقاس، ثم كامل الاحتجاز
        # (72ث > مخرج غير المقاس السابق 45+15) قبل الحكم
        # أن المحجوب لم يُعلَّق.
        ok_plain = app.wait_for("TAB_SUSPENDED index=", timeout=65)
        check("H2 measured idle tab suspended", ok_plain,
              "" if ok_plain else app.buf[-800:])
        # لا تنهِ قبل التفعيل عند 58ث والاحتجاز 72ث:
        # انتظار UNMEASURED السابق كان يغطي المدة ضمنيًا،
        # وبدونه قُتل المضيف عند ~51ث قبل ACTIVATE/COALESCED.
        app.wait_for("ACTIVATE_TAB_TEST", timeout=80)
        code = app.finish(timeout=60)
        out = app.buf
        with open(os.path.join(BASE, "app1.log"), "w") as f:
            f.write(out)
        suspended_lines = [l for l in out.splitlines()
                           if "TAB_SUSPENDED" in l]
        check("H2 unmeasured blocked tab never suspended",
              "TAB_SUSPENDED_UNMEASURED" not in out and
              not any("/blocked" in l for l in suspended_lines),
              str(suspended_lines))
        check("H2 blocked tab still activatable (not resumed)",
              "ACTIVATE_TAB_TEST" in out and
              not any("/blocked" in l for l in out.splitlines()
                      if "TAB_RESUMED" in l),
              out[-400:].replace("\n", " "))
        suspended = [l for l in out.splitlines() if "TAB_SUSPENDED" in l]
        check("H3 navigating tab never suspended",
              not any("/nav" in l for l in suspended), str(suspended))
        check("measured idle tab suspended normally",
              any("measured_age_ms=" in l for l in suspended),
              str(suspended))
        coal = [l for l in out.splitlines() if "COALESCED_UI" in l]
        req = flush = 0
        if coal:
            for part in coal[-1].replace("COALESCED_UI", "").split():
                if part.startswith("requests="):
                    req = int(part.split("=")[1])
                if part.startswith("flushes="):
                    flush = int(part.split("=")[1])
        check("H4 coalesced requests exceed flushes",
              req > flush > 0, "requests=%d flushes=%d" % (req, flush))
        check("clean exit no crash markers",
              code == 0 and "SIGSEGV" not in out and "FATAL" not in out,
              "code=%s" % code)

        # --- H1: نافذتان في عملية واحدة ---
        profile2 = os.path.join(BASE, "p2")
        os.makedirs(profile2)
        with open(os.path.join(profile2, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=en\n")
        app2 = Launch(display, profile2,
                      ["--no-restore", "--tabs=3",
                       "--url=http://127.0.0.1:%d/plain" % port,
                       "--actions-after=3|once-new-private-window|",
                       "--actions-after=9|once-close-window|"], hold=22)
        ok_priv = app2.wait_for("PRIVATE_WINDOW", timeout=25)
        check("H1 private window opened in-process", ok_priv,
              "" if ok_priv else app2.buf[-600:])
        ok_destroyed = app2.wait_for("WINDOW_DESTROYED open=1", timeout=25)
        check("H1 one window destroyed while other lives", ok_destroyed,
              "" if ok_destroyed else app2.buf[-600:])
        time.sleep(6)  # دورات استطلاع/مؤقّتات بعد التدمير
        alive = app2.proc.poll() is None
        check("H1 process alive after destroyed window polls", alive)
        code2 = app2.finish(timeout=45)
        with open(os.path.join(BASE, "app2.log"), "w") as f:
            f.write(app2.buf)
        check("H1 clean exit both windows",
              code2 == 0 and app2.buf.count("WINDOW_DESTROYED") >= 2 and
              "SIGSEGV" not in app2.buf and "FATAL" not in app2.buf,
              "code=%s destroyed=%d" % (code2,
                                        app2.buf.count("WINDOW_DESTROYED")))
        # --- H2/H5: تنزيل بطيء يحرس تبويبه من التعليق ---
        profile3 = os.path.join(BASE, "p3")
        os.makedirs(profile3)
        with open(os.path.join(profile3, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=en\n")
        with open(os.path.join(profile3, "session.txt"), "w") as f:
            f.write("onyx-session-v2\tclean=1\tactive=0\n")
            f.write("http://127.0.0.1:%d/plain?active=1\tt\t0\t0\t0\t\t0\t-1\n"
                    % port)
            f.write("http://127.0.0.2:%d/dlpage\tt\t0\t0\t0\t\t0\t-1\n"
                    % port)
        app3 = Launch(display, profile3,
                      ["--suspend-idle-seconds=8"], hold=60)
        ok_dl = app3.wait_for("DOWNLOAD_DONE complete", timeout=75)
        check("download tab: slow download completes", ok_dl,
              "" if ok_dl else app3.buf[-800:])
        code3 = app3.finish(timeout=40)
        with open(os.path.join(BASE, "app3.log"), "w") as f:
            f.write(app3.buf)
        out3 = app3.buf
        check("download tab: suspend skipped while downloading",
              "TAB_SUSPEND_SKIPPED_DOWNLOAD" in out3)
        done_at = out3.find("DOWNLOAD_DONE complete")
        susp_dl = [l for l in out3[:done_at].splitlines()
                   if "TAB_SUSPENDED" in l and "/dlpage" in l] \
            if done_at >= 0 else ["missing"]
        check("download tab: not suspended before completion",
              not susp_dl, str(susp_dl))
        check("download tab: clean exit",
              code3 == 0 and "SIGSEGV" not in out3 and
              "FATAL" not in out3, "code=%s" % code3)
    finally:
        server.shutdown()
        if xvfb:
            xvfb.terminate()
    failed = [n for n, ok in RESULTS if not ok]
    print("RESULT %d PASS / %d FAIL" % (len(RESULTS) - len(failed),
                                        len(failed)))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
