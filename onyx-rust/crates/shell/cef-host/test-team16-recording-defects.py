#!/usr/bin/env python3
"""TEAM16-RECORDING-DEFECTS إثبات حي محلي (Linux/CEF/Xvfb).

عيوب ظهرت في تسجيل CEF، كلها بنقر/كتابة XTest حقيقيين
حيث العيب تفاعلي، لا أفعال اختبار جانبية:
1) onyx://services ابتدائيًا سوداء LOAD_END -330.
2) نقر شريط الإشارات يبتلعه فحص tab groups ‏id>=2000.
3) Enter شريط العنوان لا ينفذ.
4) «منتجات ONYX» تسودّ النافذة (انهيار عند صف قائمة).
5) PDF كبير تحت حمل CPU: جاهزية العارض بلا انهيار.
لا جهاز عبد الله ولا Windows ولا نشر ولا ادعاء توأم.
"""
import http.server
import os
import re
import shutil
import subprocess
import sys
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
BASE = os.path.expanduser("~/.cache/onyx-team16-recording-%d" % os.getpid())
SHOTS = os.path.join(BASE, "shots")
RESULTS = []
sys.path.insert(0, HERE)
os.environ["ONYX_XTEST_BACKEND"] = "shim"
from xtest_shim import make_xtest, _KEYSYMS  # noqa: E402


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def make_pdf(pages=120):
    objs = []
    kids = " ".join("%d 0 R" % (3 + i * 2) for i in range(pages))
    objs.append(b"<< /Type /Catalog /Pages 2 0 R >>")
    objs.append(("<< /Type /Pages /Kids [%s] /Count %d >>"
                 % (kids, pages)).encode())
    for i in range(pages):
        stream = ("BT /F1 24 Tf 72 720 Td (ONYX PDF page %d) Tj ET"
                  % (i + 1)).encode()
        objs.append(("<< /Type /Page /Parent 2 0 R "
                     "/MediaBox [0 0 612 792] /Contents %d 0 R "
                     "/Resources << /Font << /F1 << /Type /Font "
                     "/Subtype /Type1 /BaseFont /Helvetica >> >> >> >>"
                     % (4 + i * 2)).encode())
        objs.append(b"<< /Length %d >>\nstream\n" % len(stream) +
                    stream + b"\nendstream")
    out = bytearray(b"%PDF-1.4\n")
    offsets = {}
    for num, body in enumerate(objs, 1):
        offsets[num] = len(out)
        out += b"%d 0 obj\n" % num + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)
    for num in range(1, len(objs) + 1):
        out += b"%010d 00000 n \n" % offsets[num]
    out += (b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n"
            % (len(objs) + 1, xref))
    return bytes(out)


PDF = make_pdf()
HITS = []


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        HITS.append(self.path)
        if self.path.startswith("/big.pdf"):
            body, ctype = PDF, "application/pdf"
        else:
            body = b"<!doctype html><title>mark</title><h1>LocalMark</h1>"
            ctype = "text/html; charset=utf-8"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def start_xvfb():
    for n in range(700 + os.getpid() % 150, 1000):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "1280x800x24"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return ":%d" % n, p
    raise RuntimeError("no Xvfb")


def profile(name, port=None):
    path = os.path.join(BASE, name)
    os.makedirs(path, exist_ok=True)
    if port:
        with open(os.path.join(path, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=ar\nbookmarks_bar=true\n"
                    "bookmarks_bar_always=true\n"
                    "shortcut=LocalMark\thttp://127.0.0.1:%d/mark\n" % port)
    return path


def launch(display, args):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    return subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)


def finish(proc, timeout=60):
    try:
        out, _ = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def shot(display, name):
    path = os.path.join(SHOTS, name)
    subprocess.run(["ffmpeg", "-y", "-f", "x11grab", "-video_size",
                    "1280x800", "-i", display, "-frames:v", "1", path],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return path


def bright_ratio(path, box=(0, 100, 1280, 800)):
    """نسبة بكسلات فاتحة في منطقة المحتوى؛ الأسود الكامل ~0."""
    try:
        from PIL import Image
    except ImportError:
        return -1.0
    if not os.path.exists(path):
        return -1.0
    img = Image.open(path).convert("L").crop(box)
    px = list(img.getdata())
    return sum(1 for v in px if v > 60) / max(1, len(px))


def key(xt, name):
    kc = xt._keycode_for(_KEYSYMS[name])[0]
    xt.key(kc, True)
    time.sleep(0.1)
    xt.key(kc, False)
    time.sleep(0.3)


def ctrl_a(xt):
    ctrl = xt._keycode_for(0xFFE3)[0]
    a = xt._keycode_for(ord("a"))[0]
    xt.key(ctrl, True)
    xt.key(a, True)
    time.sleep(0.1)
    xt.key(a, False)
    xt.key(ctrl, False)
    time.sleep(0.4)


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(SHOTS)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    try:
        # 1) services ابتدائيًا: لا -330 ولا سواد.
        proc = launch(display, [
            "--profile-dir=" + profile("p1"), "--no-restore",
            "--url=onyx://services", "--hold-seconds=16"])
        time.sleep(10)
        s1 = shot(display, "01-services-initial.png")
        alive1 = proc.poll() is None
        rc, out = finish(proc)
        check("services initial alive+exit0", alive1 and rc == 0, rc)
        check("services initial no pdf-block decision",
              "PDF_DECISION code=-1" not in out, out[-1200:])
        check("services initial LOAD_END 200 no -330",
              re.search(r"LOAD_END tab=0 status=200 data:\(internal "
                        r"[0-9]{5,} bytes\)", out) is not None and
              "status=-330" not in out,
              [ln for ln in out.splitlines() if "LOAD_END" in ln])
        check("services initial not black",
              bright_ratio(s1) > 0.003, bright_ratio(s1))

        # 2+3+4) تفاعلي: Enter، قائمة/منتجات، إشارات.
        proc = launch(display, [
            "--profile-dir=" + profile("p2", port), "--no-restore",
            "--url=onyx://newtab", "--hold-seconds=55"])
        time.sleep(9)
        xt = make_xtest(display)
        # Enter شريط العنوان بكتابة حقيقية.
        xt.click(650, 47)
        time.sleep(0.5)
        ctrl_a(xt)
        xt.type_text("onyx://services")
        time.sleep(0.8)
        key(xt, "Return")
        time.sleep(5)
        s2 = shot(display, "02-enter-services.png")
        check("omnibox Enter navigates (alive, not black)",
              proc.poll() is None and bright_ratio(s2) > 0.003,
              (proc.poll(), bright_ratio(s2)))
        # قائمة التطبيق ثم منتجات ONYX ثم Leo.
        xt.click(14, 47)
        time.sleep(1.5)
        shot(display, "03-menu.png")
        xt.click(160, 443)  # صف منتجات ONYX
        time.sleep(1.5)
        s3 = shot(display, "04-products.png")
        check("products submenu alive not black",
              proc.poll() is None and bright_ratio(s3) > 0.003,
              (proc.poll(), bright_ratio(s3)))
        xt.click(160, 137)  # أول منتج: Leo
        time.sleep(4)
        s4 = shot(display, "05-product-leo.png")
        check("product item navigates alive not black",
              proc.poll() is None and bright_ratio(s4) > 0.003,
              (proc.poll(), bright_ratio(s4)))
        # شريط الإشارات: أول إشارة محلية عند بداية RTL.
        xt.click(1210, 78)
        time.sleep(4)
        shot(display, "06-bookmark-bar.png")
        check("bookmark bar click alive", proc.poll() is None,
              proc.poll())
        rc, out = finish(proc, timeout=70)
        check("interactive exit0", rc == 0, rc)
        check("OMNIBOX_ENTER logged once",
              out.count("OMNIBOX_ENTER") == 1,
              [ln for ln in out.splitlines() if "OMNIBOX_ENTER" in ln])
        check("enter reached services LOAD_END 200",
              "NAVIGATE onyx://services" in out and
              "status=-330" not in out,
              [ln for ln in out.splitlines()
               if "NAVIGATE" in ln or "LOAD_END" in ln][-6:])
        check("products submenu rendered sub=1",
              re.search(r"DARK_MENU kind=app .*sub=1", out) is not None,
              [ln for ln in out.splitlines() if "DARK_MENU" in ln])
        check("leo product navigated",
              "NAVIGATE onyx://leo" in out,
              [ln for ln in out.splitlines() if "NAVIGATE" in ln])
        check("bookmark bar routed to bookmark not group",
              "BOOKMARK_BAR_CLICK index=0" in out and
              "TAB_GROUP_TOGGLED" not in out and
              "/mark" in HITS,
              ([ln for ln in out.splitlines()
                if "BOOKMARK" in ln or "TAB_GROUP" in ln], HITS))

        # 5) PDF كبير تحت حمل CPU.
        burners = [subprocess.Popen(
            [sys.executable, "-c", "while True: pass"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            for _ in range(2)]
        try:
            proc = launch(display, [
                "--profile-dir=" + profile("p3"), "--no-restore",
                "--url=http://127.0.0.1:%d/big.pdf" % port,
                "--hold-seconds=48"])
            time.sleep(36)
            s5 = shot(display, "07-pdf-under-load.png")
            alive5 = proc.poll() is None
            rc, out = finish(proc, timeout=60)
        finally:
            for b in burners:
                b.kill()
        ready = re.search(r"PDF_VIEWER_READY pages=([0-9]+) "
                          r"via=component-signal elapsed_ms=(-?[0-9]+)",
                          out)
        probes = out.count("PDF_VIEWER_PROBE")
        print("pdf ready:", ready.groups() if ready else None,
              "probes:", probes, "bright:", bright_ratio(s5))
        check("pdf under load alive+exit0", alive5 and rc == 0, rc)
        check("pdf viewer ready under load", ready is not None,
              [ln for ln in out.splitlines() if "PDF_" in ln][-8:])
        check("pdf not black under load",
              bright_ratio(s5) > 0.05, bright_ratio(s5))
    finally:
        xvfb.terminate()
        server.shutdown()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    print("shots:", SHOTS)
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
