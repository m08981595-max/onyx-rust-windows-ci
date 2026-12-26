#!/usr/bin/env python3
"""CORE-EXT-POPUP-ADAPTIVE: مجس حي لتكيّف حجم فقاعة
popup الإضافة مع محتواها ضمن حدّي الأصل
25x25..800x600 بدل السقف الثابت 360x540.

إضافات popup مولدة محليًا بمفتاح RSA مولد في
الخدش: صغيرة 180x120، وكبيرة 1000x900 (تُحبس
800x600 وتُمرَّر)، ومتغيرة 200x100 ثم 320x260
بعد التحميل. إغلاقات نقر خارجي/Escape، وإعادة
موضعة عند تغيير حجم النافذة بالحجم المتكيف،
وخاصة بلا popup. loopback + وكيل CONNECT مغلق
فقط، بلا شبكة حقيقية. حارس الثنائي والمساعدات
منقولة حرفيًا من مجس التوحيد (نفس _onyx_bin).
"""
import base64
import hashlib
import http.server
import json
import os
import shutil
import socket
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
SHOTS = os.path.join(HERE, "ext-popup-adaptive-shots")
# ONYX_PROBE_BASE: نقل بروفايلات المجس عن /tmp عند
# امتلائه (tmpfs صغير؛ انهارت جولة PINPRRR بامتلائه).
BASE = os.environ.get("ONYX_PROBE_BASE",
                      "/tmp/onyx-ext-popup-adaptive-probe")
RESULTS = []
HITS = []
CONNECTS = []
LOCK = threading.Lock()


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), str(detail)[:300]))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:200]) if detail else ""), flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        with LOCK:
            HITS.append(self.path)
        if self.path == "/attack":
            body = (b"<html><head><title>attack</title></head><body>"
                    b"<script>setTimeout(()=>{location.href="
                    b"'onyx://extensions?action=native-remove&id="
                    b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa&confirm=1'},800)"
                    b"</script>attack</body></html>")
        else:
            body = (b"<html><head><title>probe</title></head>"
                    b"<body><h1>probe page</h1></body></html>")
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


class ConnectProxy(threading.Thread):
    """وكيل CONNECT محاكاة: يسجل المضيف ويغلق (لا شبكة حقيقية)."""

    def __init__(self):
        super().__init__(daemon=True)
        self.sock = socket.socket()
        self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self.sock.bind(("127.0.0.1", 0))
        self.sock.listen(50)
        self.port = self.sock.getsockname()[1]

    def run(self):
        while True:
            try:
                conn, _ = self.sock.accept()
            except OSError:
                return
            threading.Thread(target=self.handle, args=(conn,),
                             daemon=True).start()

    def handle(self, conn):
        try:
            raw = conn.recv(65536)
            data = raw.decode("latin1", "replace")
            first = data.splitlines()[0] if data else ""
            with LOCK:
                CONNECTS.append(first)
            # HTTP عادي لهدف loopback وحده يُمرَّر لخادم
            # المجس (إن لم يتجاوز Chromium الوكيل محليًا)؛
            # غيره وCONNECT محاكاة مغلقة بلا شبكة حقيقية.
            parts = first.split()
            if len(parts) >= 2 and parts[1].startswith(
                    "http://127.0.0.1:"):
                target = urllib.parse.urlsplit(parts[1])
                path = target.path or "/"
                if target.query:
                    path += "?" + target.query
                with socket.create_connection(
                        ("127.0.0.1", target.port), timeout=5) as up:
                    up.sendall(("%s %s HTTP/1.1\r\nHost: %s\r\n"
                                "Connection: close\r\n\r\n"
                                % (parts[0], path, target.netloc)
                                ).encode())
                    while True:
                        chunk = up.recv(65536)
                        if not chunk:
                            break
                        conn.sendall(chunk)
                return
            conn.sendall(b"HTTP/1.1 502 Bad Gateway\r\n"
                         b"Content-Length: 0\r\n\r\n")
        except OSError:
            pass
        finally:
            conn.close()


def start_xvfb(seed=610):
    for n in range(seed, seed + 200):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", ":%d" % n, "-screen", "0",
                              "1280x800x24"],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.0)
        if p.poll() is None:
            return ":%d" % n, p
    raise RuntimeError("no Xvfb")


def shot(display, name):
    path = os.path.join(SHOTS, name)
    env = dict(os.environ, DISPLAY=display)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f",
                    "x11grab", "-video_size", "1280x800", "-i",
                    display, "-frames:v", "1", path],
                   env=env, timeout=10, check=False)
    return path


def launch(profile, display, proxy_port, url="onyx://newtab",
           hold=12, actions=(), private=False, shots=(), clicks=(),
           keys=(), size=(1280, 800), right_clicks=(), focus_root=(),
           writes=()):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
               ONYX_PROXY_SERVER="http://127.0.0.1:%d" % proxy_port)
    cmd = [BIN, "--width=%d" % size[0], "--height=%d" % size[1],
           "--profile-dir=" + profile, "--lang=en",
           "--hold-seconds=%d" % hold, "--no-restore",
           "--url=" + url] + list(actions)
    if private:
        cmd.append("--private")
    with LOCK:
        HITS.clear()
        CONNECTS.clear()
    proc = subprocess.Popen(cmd, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    lines = []

    def reader():
        for line in proc.stdout:
            lines.append(line.rstrip())

    t = threading.Thread(target=reader, daemon=True)
    t.start()
    t0 = time.time()
    events = [(at, "shot", name) for at, name in shots]
    events += [(at, "click", xy) for at, xy in clicks]
    events += [(at, "right-click", xy) for at, xy in right_clicks]
    events += [(at, "key", name) for at, name in keys]
    events += [(at, "focus-root", None) for at in focus_root]
    events += [(at, "write", fn) for at, fn in writes]
    for at, kind, arg in sorted(events):
        wait = t0 + at - time.time()
        if wait > 0:
            time.sleep(wait)
        if kind == "write":
            arg()
        elif kind == "shot":
            shot(display, arg)
        elif kind == "key":
            # مفتاح XTest حي (Escape، وCtrl+T لتبديل تبويب).
            from xtest_shim import XTestShim
            shim = XTestShim(display)
            if arg.startswith("ctrl+"):
                ctrl = shim._keycode_for(0xFFE3)
                rest = arg[5:]
                keysym = 0xFF09 if rest == "Tab" else ord(rest)
                found = shim._keycode_for(keysym)
                if ctrl and found:
                    shim.key(ctrl[0], True)
                    time.sleep(0.1)
                    shim.key(found[0], True)
                    time.sleep(0.15)
                    shim.key(found[0], False)
                    shim.key(ctrl[0], False)
            else:
                found = shim._keycode_for(
                    0xFF1B if arg == "Escape" else 0)
                if found:
                    shim.key(found[0], True)
                    time.sleep(0.15)
                    shim.key(found[0], False)
            time.sleep(0.5)
        elif kind == "right-click":
            from xtest_shim import XTestShim
            shim = XTestShim(display)
            shim.motion(arg[0], arg[1])
            time.sleep(0.4)
            shim.button(3, True)
            time.sleep(0.2)
            shim.button(3, False)
            time.sleep(0.5)
        elif kind == "focus-root":
            # إلغاء تفعيل حقيقي: نافذة X وهمية تُرسم
            # وتأخذ التركيز (تركيز الجذر وحده لا يلغي
            # تفعيل CEF — مقاس: الإغلاق وقع عند الخروج).
            import ctypes
            x = ctypes.CDLL("libX11.so.6")
            x.XOpenDisplay.restype = ctypes.c_void_p
            d = x.XOpenDisplay(display.encode())
            root = x.XDefaultRootWindow(ctypes.c_void_p(d))
            w = x.XCreateSimpleWindow(
                ctypes.c_void_p(d), root, 10, 10, 200, 100,
                1, 0, 0x222222)
            x.XMapWindow(ctypes.c_void_p(d), w)
            x.XRaiseWindow(ctypes.c_void_p(d), w)
            x.XSetInputFocus(ctypes.c_void_p(d), w, 0, 0)
            x.XFlush(ctypes.c_void_p(d))
            time.sleep(3)
        else:
            # نقر XTest حي على واجهة المضيف نفسها
            # (زر لغز الإضافات لتبديل pin، EXTURR-05).
            from xtest_shim import XTestShim
            XTestShim(display).click(arg[0], arg[1])
    try:
        proc.wait(timeout=hold + 60)
    except subprocess.TimeoutExpired:
        proc.terminate()
        proc.wait(timeout=15)
    t.join(timeout=10)
    out = "\n".join(lines)
    with LOCK:
        hits = list(HITS)
        connects = list(CONNECTS)
    return proc.returncode, out, hits, connects




def seed_profile(name):
    prof = os.path.join(BASE, name)
    os.makedirs(prof)
    open(os.path.join(prof, "profile.txt"), "w").write(
        "version=1\nlanguage=en\n")
    return prof


def write_ext(path, name, version="1.0", hit="/ext-hit", key=None):
    os.makedirs(path, exist_ok=True)


def clean_run(name, rc, out, connects):
    check(name + ": exit clean, zero Check failed/FATAL",
          rc == 0 and "EXIT clean" in out
          and "Check failed" not in out and "FATAL" not in out,
          "rc=%s" % rc)
    bad = [c for c in connects
           if "clients2" in c or "gvt1" in c]
    check(name + ": clients2/gvt1 zero", not bad, bad[:3])
    ext_hosts = sorted({c.split()[1] for c in connects
                        if c.startswith("CONNECT") and len(c.split()) > 1})
    print("INFO %s external CONNECT hosts: %s" % (name, ext_hosts),
          flush=True)



def write_sized_popup_ext(path, name, key, port, w, h, grow=None):
    os.makedirs(path, exist_ok=True)
    manifest = {
        "manifest_version": 3, "name": name, "version": "1.0",
        "description": "popup adaptive probe", "key": key,
        "action": {"default_popup": "popup.html",
                   "default_title": name},
        "host_permissions": ["http://127.0.0.1/*"],
        "background": {"service_worker": "bg.js"},
    }
    open(os.path.join(path, "manifest.json"), "w").write(
        json.dumps(manifest))
    open(os.path.join(path, "popup.html"), "w").write(
        "<html><head><title>Sized Popup</title></head>"
        "<body style='margin:0;width:%dpx;font-family:sans-serif;"
        "background:#123456;color:#fff'>"
        "<div id='box' style='height:%dpx'>"
        "<h1>ONYX SIZED POPUP %dx%d</h1></div>"
        "<script src='popup.js'></script></body></html>"
        % (w, h, w, h))
    grow_js = ""
    if grow:
        grow_js = ("setTimeout(()=>{document.body.style.width='%dpx';"
                   "document.getElementById('box').style.height='%dpx';"
                   "},1200);" % grow)
    open(os.path.join(path, "popup.js"), "w").write(
        "fetch('http://127.0.0.1:%d/popup-hit').catch(()=>{});"
        "%s"
        "setTimeout(()=>{fetch('http://127.0.0.1:%d/popup-size"
        "?iw='+innerWidth+'&ih='+innerHeight"
        "+'&sw='+document.documentElement.scrollWidth"
        "+'&sh='+document.documentElement.scrollHeight"
        ").catch(()=>{});},2000);" % (port, grow_js, port))
    open(os.path.join(path, "bg.js"), "w").write("void 0;")


def resized_lines(out):
    return [l for l in out.splitlines() if "EXT_POPUP resized" in l]


def main():
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = srv.server_address[1]
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    proxy = ConnectProxy()
    proxy.start()
    with socket.create_connection(("127.0.0.1", proxy.port),
                                  timeout=5) as s:
        s.sendall(b"CONNECT selftest.example:443 HTTP/1.1\r\n"
                  b"Host: selftest.example\r\n\r\n")
        reply = s.recv(200)
    check("proxy positive control", b"502" in reply, reply[:60])
    with LOCK:
        CONNECTS.clear()
    display, xvfb = start_xvfb(seed=910)
    try:
        key_pem = os.path.join(BASE, "crx-key.pem")
        subprocess.run(["openssl", "genrsa", "-out", key_pem, "2048"],
                       check=True, capture_output=True)
        der = subprocess.run(
            ["openssl", "pkey", "-in", key_pem, "-pubout",
             "-outform", "DER"], check=True,
            capture_output=True).stdout
        crx_key = base64.b64encode(der).decode()
        crx_id = "".join(
            chr(ord("a") + nib)
            for b in hashlib.sha256(der).digest()[:16]
            for nib in (b >> 4, b & 15))

        def seed(name, w, h, grow=None):
            prof = seed_profile(name)
            native = os.path.join(prof, "Default", "Extensions",
                                  crx_id, "1.0_0")
            write_sized_popup_ext(native, "Sized Popup", crx_key,
                                  port, w, h, grow)
            manifest = json.load(open(os.path.join(
                native, "manifest.json")))
            granted = {"api": [],
                       "explicit_host": ["http://127.0.0.1/*"],
                       "manifest_permissions": [],
                       "scriptable_host": []}
            ext = {"settings": {crx_id: {
                "location": 1, "path": crx_id + "/1.0_0",
                "manifest": manifest,
                "active_permissions": granted,
                "granted_permissions": granted}},
                "toolbar": {"pinned_extensions": [crx_id]}}
            os.makedirs(os.path.join(prof, "Default"), exist_ok=True)
            json.dump({"extensions": ext}, open(os.path.join(
                prof, "Default", "Preferences"), "w"))
            return prof

        # A: صغيرة 180x120 تتقلص، إغلاق خارجي وEscape.
        prof_a = seed("profile-small", 180, 120)
        rc, out, hits, connects = launch(
            prof_a, display, proxy.port, url="onyx://extensions",
            hold=27,
            clicks=[(8, (1138, 52)), (14, (300, 500)),
                    (18, (1138, 52))],
            keys=[(23, "Escape")],
            shots=[(11, "01-small-180x120.png"),
                   (21, "02-small-reopened.png")])
        clean_run("small", rc, out, connects)
        rl = resized_lines(out)
        check("small: measured 180x120, bubble shrinks to content",
              any("content=180x120" in l and "clamped=180x120" in l
                  and ",180x120 " in l for l in rl), rl[:4])
        check("small: viewport inside popup is 180x120",
              any(h.startswith("/popup-size?iw=180&ih=120")
                  for h in hits), hits)
        check("small: outside click and Escape dismiss, reopened",
              out.count("EXT_POPUP show") == 2
              and "EXT_POPUP dismissed=outside" in out
              and "EXT_POPUP dismissed=escape" in out
              and "EXT_WINDOW show" not in out,
              [l for l in out.splitlines() if "EXT_POPUP" in l][:6])

        # B: كبيرة 1000x900 تُحبس بسقف الأصل 800x600
        # وتُمرَّر (scroll أكبر من client) لا تُقص صامتًا.
        prof_b = seed("profile-large", 1000, 900)
        rc, out, hits, connects = launch(
            prof_b, display, proxy.port, url="onyx://extensions",
            hold=16, clicks=[(8, (1138, 52))],
            shots=[(12, "03-large-800x600.png")])
        clean_run("large", rc, out, connects)
        rl = resized_lines(out)
        check("large: measured 1000x900 clamped to 800x600 cap",
              any("content=1000x900" in l and "clamped=800x600" in l
                  and ",800x600 " in l for l in rl), rl[:4])
        check("large: overflow scrolls (scroll 1000x900 > client)",
              any("scroll=1000x900" in l for l in rl)
              and any(h.startswith(
                  "/popup-size?iw=800&ih=600&sw=1000&sh=900")
                  for h in hits), (rl[:2], hits))

        # C: متغيرة بعد التحميل 200x100 ثم 320x260.
        prof_c = seed("profile-grow", 200, 100, grow=(320, 260))
        rc, out, hits, connects = launch(
            prof_c, display, proxy.port, url="onyx://extensions",
            hold=16, clicks=[(8, (1138, 52))],
            shots=[(12, "04-grow-320x260.png")])
        clean_run("grow", rc, out, connects)
        rl = resized_lines(out)
        check("grow: adapts 200x100 then 320x260 after load",
              any("content=200x100" in l for l in rl)
              and any("content=320x260" in l
                      and ",320x260 " in l for l in rl), rl[:4])
        check("grow: final viewport 320x260",
              any(h.startswith("/popup-size?iw=320&ih=260")
                  for h in hits), hits)

        # D: تغيير حجم النافذة والفقاعة الصغيرة مفتوحة:
        # الحجم المتكيف يبقى وتلتصق بمرساتها، ونقر
        # خارجي بعد التصغير يغلق.
        rc, out, hits, connects = launch(
            prof_a, display, proxy.port, url="onyx://extensions",
            hold=24,
            clicks=[(8, (1138, 52)), (19, (300, 500))],
            actions=["--actions-after=13|resize|900x650"],
            shots=[(11, "05-resize-before.png"),
                   (16, "06-resize-after.png")])
        clean_run("resize", rc, out, connects)
        check("resize: adapted 180x120 kept, repositioned, closes",
              any("content=180x120" in l for l in resized_lines(out))
              and any("EXT_POPUP repositioned" in l
                      and l.rstrip().endswith(",180x120")
                      for l in out.splitlines())
              and "EXT_POPUP_SCRIM resized=900x650" in out
              and "EXT_POPUP dismissed=outside" in out,
              [l for l in out.splitlines() if "EXT_POPUP" in l][:8])

        # E: خاصة بلا popup ولا قياس.
        rc, out, hits, connects = launch(
            prof_a, display, proxy.port, url="onyx://extensions",
            hold=12, private=True, clicks=[(8, (1138, 52))],
            shots=[(10, "07-private-no-popup.png")])
        clean_run("private", rc, out, connects)
        check("private: no popup show/resize",
              "EXT_POPUP show" not in out
              and "EXT_POPUP resized" not in out,
              [l for l in out.splitlines() if "EXT_POPUP" in l][:4])
    finally:
        xvfb.terminate()
        srv.shutdown()
    failed = [r for r in RESULTS if not r[1]]
    print("SUMMARY %d/%d PASS" % (len(RESULTS) - len(failed),
                                  len(RESULTS)), flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
