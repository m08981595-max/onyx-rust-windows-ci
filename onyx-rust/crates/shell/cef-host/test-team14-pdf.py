#!/usr/bin/env python3
"""TEAM14-PDF/INTEGRATION إثبات حي في المضيف الرئيسي.

TEAM14-INTEGRATION وصّل اقتراح TEAM14-PDF §5 في
stage7_host.cc، فيغطي الآن أيضًا: قرار MIME وسجل
PDF_VIEWER به، عقد مفاتيح الإقلاع، بوابة طباعة
الجاهزية (نص مستند لا هيكل عارض)، عدّاد بحث
CefFindHandler عبر Rust، وبوابة تنزيل DRM/مخطط
قبل Continue.
1) عرض PDF ثلاث صفحات في عارض Chromium الحقيقي داخل
   المضيف الرئيسي مع تنقل ابتدائي #page=2 (لقطة + سجل
   PDF_PREF/PDF_VIEWER + بلا تنزيل).
2) حسم MIME لا الامتداد: /doc بلا امتداد بنوع
   application/pdf يفتح في العارض ولا ينزّل.
3) طباعة المستند PrintToPDF عبر --pdf-out (ملف %PDF-).
4) وضع التنزيل من إعداد البروفايل الثنائي: تنزيل
   مطابق بايتًا للأصل.
5) Content-Disposition: attachment في وضع الفتح ينزّل.
6) data:application/pdf لا ينزّل صامتًا (فشل مغلق
   عند حد التنزيل؛ فتحه في العارض إن حدث يُطبع عيبًا
   لأن قرار Rust يرفض المخطط).
TEAM15: جاهزية العارض إشارة مكوّن (عدد صفحات
معلن عبر DevTools) لا مؤقّت 9 ثوانٍ، وحوار طباعة
النظام GTK حقيقي يُثبت في test-team14-host.py؛
بحث العارض بعدّاد يُثبت هنا بخطاف فعل اختبار find.
محلي Linux/CEF/Xvfb عند Muse فقط؛ لا جهاز ولا
Windows ولا ادعاء توأم.
"""
import base64
import http.server
import os
import shutil
import subprocess
import sys
import threading
import time
import urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser(os.environ.get(
    "CEF_RUN_DIR", "~/.cache/cef-spike-work/run"))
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
BASE = os.path.expanduser("~/.cache/onyx-team14-pdf-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team14-pdf-shots")
HITS = []
LOCK = threading.Lock()
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:600]) if detail and not ok else ""),
          flush=True)


def make_pdf():
    """PDF 3 صفحات بنص قابل للبحث، xref محسوب هنا."""
    pages_text = [
        "ONYX RUST PDF page one",
        "ONYX RUST PDF page two",
        "ONYX RUST PDF page three",
    ]
    objects = []
    kids = " ".join("%d 0 R" % (4 + i * 2) for i in range(3))
    objects.append((1, b"<< /Type /Catalog /Pages 2 0 R >>"))
    objects.append((2, ("<< /Type /Pages /Kids [%s] /Count 3 >>"
                        % kids).encode()))
    objects.append((3, b"<< /Type /Font /Subtype /Type1 "
                       b"/BaseFont /Helvetica >>"))
    for i, text in enumerate(pages_text):
        page_num = 4 + i * 2
        content_num = page_num + 1
        objects.append((page_num, (
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] "
            "/Resources << /Font << /F1 3 0 R >> >> "
            "/Contents %d 0 R >>" % content_num).encode()))
        stream = ("BT /F1 28 Tf 72 720 Td (%s) Tj ET" % text).encode()
        objects.append((content_num,
                        b"<< /Length %d >>\nstream\n" % len(stream)
                        + stream + b"\nendstream"))
    out = bytearray(b"%PDF-1.4\n")
    offsets = {}
    for num, body in objects:
        offsets[num] = len(out)
        out += b"%d 0 obj\n" % num + body + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n0 10\n0000000000 65535 f \n"
    for num in range(1, 10):
        out += b"%010d 00000 n \n" % offsets[num]
    out += (b"trailer\n<< /Size 10 /Root 1 0 R >>\nstartxref\n%d\n"
            b"%%%%EOF\n" % xref)
    return bytes(out)


PDF = make_pdf()


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype, extra=None):
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        for k, v in (extra or []):
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        with LOCK:
            HITS.append(self.path)
        path = urllib.parse.urlparse(self.path).path
        if path in ("/doc.pdf", "/doc"):
            self._send(PDF, "application/pdf")
        elif path == "/attach.pdf":
            self._send(PDF, "application/pdf",
                       [("Content-Disposition",
                         'attachment; filename="attach.pdf"')])
        else:
            self._send(b"ok", "text/plain")

    do_POST = do_GET


def hits():
    with LOCK:
        return list(HITS)


def clear():
    with LOCK:
        HITS.clear()


def start_xvfb():
    for n in range(220, 280):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", disp, "-screen", "0", "1280x800x24"],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def run_host(display, args, hold=10, shot_at=None, shot_path=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    buf, start, shot_done = "", time.time(), False
    while True:
        if proc.poll() is not None:
            buf += proc.stdout.read() or ""
            break
        if time.time() - start > hold + 60:
            proc.kill()
            buf += proc.communicate()[0] or ""
            break
        if shot_at and not shot_done and time.time() - start >= shot_at:
            subprocess.run(["ffmpeg", "-y", "-loglevel", "error",
                            "-f", "x11grab", "-video_size", "1280x800",
                            "-i", display, "-frames:v", "1", shot_path],
                           stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL)
            shot_done = True
        time.sleep(0.2)
    return proc.returncode, buf


def white_pixels(path):
    try:
        from PIL import Image
    except ImportError:
        return None
    if not os.path.exists(path):
        return None
    im = Image.open(path).convert("RGB")
    white = 0
    for y in range(70, 760, 2):
        for x in range(0, 1280, 2):
            r, g, b = im.getpixel((x, y))
            if r > 240 and g > 240 and b > 240:
                white += 1
    return white


def downloaded_bytes():
    """أحدث ملف PDF في تنزيلات البروفايل، أو None."""
    dl = os.path.join(PROFILE, "downloads")
    if not os.path.isdir(dl):
        return None
    files = [os.path.join(dl, f) for f in os.listdir(dl)
             if f.endswith(".pdf")]
    if not files:
        return None
    files.sort(key=os.path.getmtime)
    with open(files[-1], "rb") as f:
        return f.read()


def set_behavior(value):
    path = os.path.join(PROFILE, "profile.txt")
    lines = []
    if os.path.exists(path):
        with open(path) as f:
            lines = [ln for ln in f.read().splitlines()
                     if not ln.startswith("onyx.gates.pdf_open_behavior=")]
    lines.append("onyx.gates.pdf_open_behavior=" + value)
    with open(path, "w") as f:
        f.write("\n".join(lines) + "\n")


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(SHOTS, exist_ok=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    base_args = ["--profile-dir=" + PROFILE, "--no-restore"]
    try:
        # 1) عرض + تنقل ابتدائي #page=2 في المضيف الرئيسي
        clear()
        shot = os.path.join(SHOTS, "01-main-host-pdf-page2.png")
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf#page=2" % port,
            "--hold-seconds=26"], hold=26, shot_at=21, shot_path=shot)
        check("open run exit 0", rc == 0, rc)
        check("pdf pref open applied+read back",
              "PDF_PREF" in out
              and "always_open_pdf_externally=false" in out
              and "set_ok=1" in out, out[-1500:])
        check("pdf viewer logged in main host", "PDF_VIEWER" in out,
              out[-1500:])
        check("startup switches contract ok",
              "PDF_HOST_SWITCHES code=0 ok=1" in out, out[-1500:])
        check("mime decision open logged",
              "PDF_DECISION code=0 mime=application/pdf" in out,
              out[-1500:])
        check("open mode: fetched, no download",
              hits().count("/doc.pdf") >= 1
              and "DOWNLOAD_START" not in out, (hits(), out[-1000:]))
        white = white_pixels(shot)
        print("page2 screenshot white px:", white)
        check("viewer page rendered (white px)", white is not None
              and white > 2000, white)

        # 2) MIME يحسم لا الامتداد: /doc بلا امتداد
        clear()
        shot = os.path.join(SHOTS, "02-main-host-pdf-mime.png")
        # مهلة أطول: مكوّن العارض بطيء تحت swiftshader
        # (TEAM12: صفحة مرسومة بعد ~12 ثانية)، وبلا
        # امتداد تأخر الرسم عن لقطة 12 ثانية في أول
        # تشغيلة TEAM14 (هيكل عارض بلا صفحة).
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc" % port,
            "--hold-seconds=26"], hold=26, shot_at=22, shot_path=shot)
        check("mime run exit 0", rc == 0, rc)
        check("pdf mime without extension opens, no download",
              hits().count("/doc") >= 1
              and "DOWNLOAD_START" not in out, (hits(), out[-1000:]))
        white = white_pixels(shot)
        print("mime screenshot white px:", white)
        check("mime viewer page rendered (white px)",
              white is not None and white > 2000, white)
        check("mime viewer logged by mime not extension",
              "PDF_VIEWER" in out and "mime-decision=0" in out,
              out[-1500:])

        # 3) طباعة المستند PrintToPDF من المضيف الرئيسي
        clear()
        print_out = os.path.join(BASE, "printed.pdf")
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf" % port,
            "--pdf-out=" + print_out, "--hold-seconds=30"], hold=30)
        check("print run exit 0", rc == 0, rc)
        printed = b""
        if os.path.exists(print_out):
            with open(print_out, "rb") as f:
                printed = f.read()
        print("printed pdf bytes:", len(printed),
              "PDF_DONE ok=1:", "PDF_DONE" in out and "ok=1" in out)
        check("print-to-pdf produced pdf file",
              printed.startswith(b"%PDF-") and len(printed) > 500,
              (len(printed), out[-1500:]))
        # TEAM14-INTEGRATION: --pdf-out يمر ببوابة
        # جاهزية Rust في PrintActive؛ قبل جاهزية
        # المكوّن يُؤجَّل بعيب مسجل ثم يطبع المستند
        # نفسه (عمليات نص) لا هيكل العارض.
        import re
        import zlib
        has_text = False
        for m in re.finditer(rb"stream\r?\n(.*?)endstream",
                             printed, re.S):
            try:
                body = zlib.decompress(m.group(1))
            except Exception:
                body = m.group(1)
            if b" Tj" in body or b" TJ" in body:
                has_text = True
        print("printed pdf has document text ops:", has_text)
        # TEAM15: الجاهزية إشارة مكوّن لا مؤقّت 9
        # ثوانٍ: محدّد الصفحة يصل >=1 والمكوّن
        # الإضافي حاضر. عدد الصفحات غير معروض في
        # DOM هذا البناء (لا #numPages/خاصية/مصغّرات،
        # مقاس) فيُسجَّل pages=0 ولا يُدَّعى.
        check("viewer ready by component signal",
              "PDF_VIEWER_READY pages=" in out
              and "via=component-signal" in out
              and "ready=1" in out,
              out[-1500:])
        check("print gate deferred then ready",
              "PDF_PRINT_GATE code=0 viewer_ready=1 "
              "via=component-signal" in out,
              out[-1500:])
        check("printed pdf is document not viewer shell", has_text,
              (len(printed), out[-1500:]))

        # 4) وضع التنزيل: الأصل مطابق بايتًا
        set_behavior("download")
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf" % port,
            "--hold-seconds=10"], hold=10)
        check("download run exit 0", rc == 0, rc)
        check("pdf pref download applied+read back",
              "always_open_pdf_externally=true" in out, out[-1500:])
        check("download mode downloads original byte-identical",
              "DOWNLOAD_START" in out and downloaded_bytes() == PDF,
              out[-1500:])
        check("download drm gate passed before continue",
              "PDF_DOWNLOAD_GATE code=0" in out, out[-1500:])

        # 5) attachment في وضع الفتح ينزّل كما الأصل
        set_behavior("open")
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/attach.pdf" % port,
            "--hold-seconds=10"], hold=10)
        check("attachment run exit 0", rc == 0, rc)
        check("attachment downloads in open mode byte-identical",
              "DOWNLOAD_START" in out and downloaded_bytes() == PDF,
              out[-1500:])
        check("attachment decision download logged",
              "PDF_DECISION code=1" in out
              or "PDF_DOWNLOAD_GATE code=0" in out, out[-1500:])

        # 6) data: PDF لا ينزّل صامتًا
        clear()
        data_url = ("data:application/pdf;base64,"
                    + base64.b64encode(PDF).decode())
        rc, out = run_host(display, base_args + [
            "--url=" + data_url, "--hold-seconds=8"], hold=8)
        check("data pdf run exit 0", rc == 0, rc)
        check("data pdf not silently downloaded",
              "DOWNLOAD_START" not in out, out[-1500:])
        check("data pdf blocked scheme fail closed",
              "PDF_VIEWER" not in out
              and "PDF_DECISION code=2" in out, out[-1500:])

        # 7) عدّاد بحث الشريط في العارض (CefFindHandler
        # عبر حالة Rust): بحث بعد جاهزية المكوّن ثم خطوة.
        clear()
        rc, out = run_host(display, base_args + [
            "--url=http://127.0.0.1:%d/doc.pdf" % port,
            "--actions-after=14|find|ONYX",
            "--actions-after=18|find-next|",
            "--hold-seconds=22"], hold=22)
        check("find run exit 0", rc == 0, rc)
        import re as _re
        counts = [int(m) for m in
                  _re.findall(r"FIND_RESULT .*count=(\d+)", out)]
        print("find result counts:", counts)
        check("find counter reaches host with matches",
              "FIND_BEGIN" in out and counts and max(counts) > 0,
              out[-1500:])
        check("find step wraps via rust state",
              "FIND_STEP" in out, out[-1500:])
    finally:
        xvfb.terminate()
        server.shutdown()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
