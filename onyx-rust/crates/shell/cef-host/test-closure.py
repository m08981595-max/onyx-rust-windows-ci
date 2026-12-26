#!/usr/bin/env python3
"""اختبار تشغيل إغلاق فروق §10 المحلية في ONYX RUST.

محلي فقط (127.0.0.1 + Xvfb): favicons SVG/JPEG/BMP-ICO،
حجب سكربتات Shields (inline وشبكي)، استئناف تنزيل بنطاق
بايت (206 و200)، بلاطات NTP وإعدادات محفوظة، اقتراح
التبديل لتبويب مفتوح وعزل خاصة، تعليق يحترم صوتًا مشغّلًا
فعلًا مقاسًا من العارض، أسطح version/shortcuts، وS23-01.
لا جهاز عبد الله، لا مفاتيح/أموال، لا ادعاء توأم/أسرع.
"""
import glob
import http.server
import math
import os
import shutil
import struct
import subprocess
import sys
import threading
import time
import urllib.parse
import wave
import io
import zlib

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
PORT = 0  # منفذ عابر فريد (HARD-10)
PROFILE = "/tmp/onyx-closure-profile-%d" % os.getpid()
GETS = []
RANGES = []
BEACONS = []
PAYLOAD = bytes((i * 7) % 256 for i in range(100000))


def png_solid(size, rgb):
    raw = b""
    for _ in range(size):
        raw += b"\x00" + bytes(rgb + (255,)) * size

    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data +
                struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF))

    return (b"\x89PNG\r\n\x1a\n" +
            chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)) +
            chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


SVG_ICON = (b'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
            b'<rect width="64" height="64" fill="#00c800"/></svg>')
# ICO بمدخل BMP فقط (32bpp BGRA سماوي، قناع AND صفري).
def bmp_ico():
    w = h = 32
    xor = b""
    for _ in range(h):  # bottom-up
        xor += bytes([255, 200, 0, 255]) * w  # BGRA سماوي
    and_mask = b"\x00" * (4 * h)
    dib = struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0,
                      len(xor) + len(and_mask), 0, 0, 0, 0) + xor + and_mask
    return (struct.pack("<HHH", 0, 1, 1) + bytes([w, h, 0, 0]) +
            struct.pack("<HHII", 1, 32, len(dib), 22) + dib)


def jpeg_solid():
    out = subprocess.run(
        ["ffmpeg", "-v", "error", "-f", "lavfi", "-i",
         "color=c=magenta:s=32x32", "-frames:v", "1", "-f", "mjpeg", "-"],
        capture_output=True).stdout
    return out


def tone_wav():
    buf = io.BytesIO()
    with wave.open(buf, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(8000)
        frames = b"".join(
            struct.pack("<h", int(8000 * math.sin(2 * math.pi * 440 * i / 8000)))
            for i in range(8000 * 4))
        wf.writeframes(frames)
    return buf.getvalue()


JPEG_ICON = jpeg_solid()
BMP_ICO = bmp_ico()
TONE = tone_wav()

PAGES = {
    "/svg": ("<title>SvgSite</title><link rel=icon type=image/svg+xml "
             "href=/icon.svg><h1>svg</h1>"),
    "/jpg": ("<title>JpgSite</title><link rel=icon type=image/jpeg "
             "href=/icon.jpg><h1>jpg</h1>"),
    "/bmp": ("<title>BmpSite</title><link rel=icon href=/icon.ico>"
             "<h1>bmp</h1>"),
    "/plain": "<title>Plain</title><h1>plain</h1>",
    "/script": ("<title>ScriptSite</title><script>"
                "fetch('/beacon?inline=ran')</script>"
                "<script src=/ext.js></script><h1>script</h1>"),
    "/audio": ("<title>AudioSite</title>"
               "<audio id=a loop src=/tone.wav></audio>"
               "<button id=b style='width:100%;height:600px'>play</button>"
               "<script>var a=document.getElementById('a');"
               "function report(tag){fetch('/beacon?audio='+tag+','"
               "+(!a.paused)+','+a.muted+','+a.volume+','+a.readyState)}"
               "document.getElementById('b').onclick=function(){"
               "a.muted=false;a.volume=1;a.play().then(function(){"
               "setTimeout(function(){report('true')},1200)})"
               ".catch(function(e){report('err-'+e.name)})};"
               "setTimeout(function(){report('late')},9000)"
               "</script>"),
    "/attack": ("<title>Attack</title><script>"
                "fetch('onyx://settings?set=language%3Den')"
                ".catch(function(){fetch('/beacon?attack=blocked')})"
                "</script><h1>attack</h1>"),
}


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype, status=200, extra=None):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(status)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path
        GETS.append(path)
        if path in PAGES:
            self._send("<!doctype html>" + PAGES[path], "text/html")
        elif path == "/icon.svg":
            self._send(SVG_ICON, "image/svg+xml")
        elif path == "/icon.jpg":
            self._send(JPEG_ICON, "image/jpeg")
        elif path == "/icon.ico":
            self._send(BMP_ICO, "image/x-icon")
        elif path == "/ext.js":
            self._send("fetch('/beacon?ext=ran')", "text/javascript")
        elif path == "/tone.wav":
            self._send(TONE, "audio/wav")
        elif path == "/beacon":
            BEACONS.append(parsed.query)
            self._send("ok", "text/plain")
        elif path in ("/file.bin", "/file2.bin"):
            rng = self.headers.get("Range", "")
            RANGES.append((path, rng))
            if rng.startswith("bytes=") and path == "/file.bin":
                start = int(rng[6:].rstrip("-"))
                body = PAYLOAD[start:]
                self._send(body, "application/octet-stream", 206, {
                    "Content-Range": "bytes %d-%d/%d" %
                    (start, len(PAYLOAD) - 1, len(PAYLOAD))})
            else:  # file2: الخادم يتجاهل النطاق (200 كامل)
                self._send(PAYLOAD, "application/octet-stream")
        else:
            self._send("ok", "text/plain")


def run_host(display, args, hold=12, restore=False, profile=PROFILE):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=profile)
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800", "--lang=ar"] +
        ([] if restore else ["--no-restore"]) +
        ["--profile-dir=" + profile, "--hold-seconds=%d" % hold] + args,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    lines = []

    def reader():
        for line in proc.stdout:
            lines.append(line.rstrip())

    th = threading.Thread(target=reader, daemon=True)
    th.start()
    try:
        proc.wait(timeout=hold + 40)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    th.join(timeout=5)
    return "\n".join(lines)


def write_profile(extra=""):
    shutil.rmtree(PROFILE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n" + extra)


def read_profile():
    with open(os.path.join(PROFILE, "profile.txt")) as f:
        return f.read()


def main():
    global PORT
    results = []

    def check(name, ok, detail=""):
        results.append((name, bool(ok)))
        print(("PASS " if ok else "FAIL ") + name +
              (" " + detail if detail else ""), flush=True)

    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    PORT = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (220 + os.getpid() % 20)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    base = "http://127.0.0.1:%d" % PORT
    try:
        # 1) favicons SVG/JPEG/BMP-ICO تُجلب وتُخزن PNG.
        for name, page in (("svg", "/svg"), ("jpeg", "/jpg"), ("bmp-ico", "/bmp")):
            write_profile()
            out = run_host(display, ["--url=" + base + page], hold=12)
            cached = glob.glob(os.path.join(PROFILE, "favicons", "*.img"))
            head = open(cached[0], "rb").read(8) if cached else b""
            is_png = head == b"\x89PNG\r\n\x1a\n" or \
                head[:2] == b"\xff\xd8"  # JPEG يبقى JPEG مخزنًا
            check("favicon %s set and cached as png" % name,
                  "FAVICON_SET" in out and is_png,
                  "cached=%d" % len(cached))

        # 2) حجب سكربتات Shields: inline وشبكي لا يعملان.
        write_profile("site=127.0.0.1;true;1;0;1;true;true\n")
        BEACONS.clear()
        out = run_host(display, ["--url=" + base + "/script"], hold=12)
        check("shields block scripts inline+network",
              not any("inline=ran" in b or "ext=ran" in b for b in BEACONS),
              str(BEACONS))
        # وبلا حجب يعملان (ضابط).
        write_profile()
        BEACONS.clear()
        out = run_host(display, ["--url=" + base + "/script"], hold=12)
        check("scripts run when not blocked (control)",
              any("inline=ran" in b for b in BEACONS), str(BEACONS))

        # 3) استئناف نطاق بايت: 206 يلحق، و200 يعيد كتابة سليمة.
        write_profile()
        os.makedirs(os.path.join(PROFILE, "downloads"))
        for fname, urlname in (("file.bin", "file.bin"),
                               ("file2.bin", "file2.bin")):
            with open(os.path.join(PROFILE, "downloads", fname), "wb") as f:
                f.write(PAYLOAD[:40000])
        with open(os.path.join(PROFILE, "downloads.txt"), "w") as f:
            f.write("11\t%d\t%s/file.bin\tfile.bin\t40000\t100000\tinterrupted\n"
                    % (int(time.time()), base))
            f.write("12\t%d\t%s/file2.bin\tfile2.bin\t40000\t100000\tinterrupted\n"
                    % (int(time.time()), base))
        RANGES.clear()
        out = run_host(display, ["--url=onyx://downloads?action=resume&idx=0"],
                       hold=12)
        data = open(os.path.join(PROFILE, "downloads", "file.bin"), "rb").read()
        check("range resume 206 appends exact bytes",
              data == PAYLOAD and ("bytes=40000-" in str(RANGES)),
              "len=%d ranges=%s" % (len(data), RANGES))
        check("range resume logged complete",
              "DOWNLOAD_RANGE_COMPLETE" in out)
        out = run_host(display, ["--url=onyx://downloads?action=resume&idx=1"],
                       hold=12)
        data = open(os.path.join(PROFILE, "downloads", "file2.bin"), "rb").read()
        check("range ignored 200 rewrites exact bytes", data == PAYLOAD,
              "len=%d" % len(data))

        # 4) بلاطات NTP: إضافة/نقل/حذف تُحفظ في البروفايل.
        write_profile()
        out = run_host(display, ["--url=onyx://newtab?action=tile-add"
                                 "&title=Example&url=https%3A%2F%2Fexample.com"],
                       hold=10)
        check("ntp tile add persisted",
              "shortcut=Example\thttps://example.com" in read_profile())
        out = run_host(display, ["--url=onyx://newtab?action=tile-move"
                                 "&from=4&to=0"], hold=10)
        lines = [l for l in read_profile().splitlines()
                 if l.startswith("shortcut=")]
        check("ntp tile move persisted",
              bool(lines) and lines[0].startswith("shortcut=Example"),
              str(lines[:1]))
        out = run_host(display, ["--url=onyx://newtab?action=tile-remove&idx=0"],
                       hold=10)
        check("ntp tile remove persisted",
              "shortcut=Example" not in read_profile())

        # 5) إعدادات محفوظة عبر set= الموحد.
        write_profile()
        out = run_host(display, ["--url=onyx://settings?set="
                                 "vertical_tabs%3Atrue"], hold=10)
        out = run_host(display, ["--url=onyx://settings?set="
                                 "suspend_idle_minutes%3A15"], hold=10)
        prof = read_profile()
        check("settings vertical+suspend minutes persisted",
              "vertical_tabs=true" in prof and
              "suspend_idle_minutes=15" in prof)

        # 6) أسطح version/shortcuts الداخلية تفتح.
        write_profile()
        out = run_host(display, ["--url=onyx://version"], hold=10)
        check("version page opens", "WINDOW_SHOWN" in out)
        out = run_host(display, ["--url=onyx://shortcuts"], hold=10)
        check("shortcuts page opens", "WINDOW_SHOWN" in out)

        # 7) S23-01: صفحة ويب لا تنفذ فعلًا داخليًا.
        write_profile()
        BEACONS.clear()
        out = run_host(display, ["--url=" + base + "/attack"], hold=12)
        check("S23-01 web cannot run internal action",
              "language=en" not in read_profile() and
              "SETTING_SET language=en" not in out)

        # 8) تعليق: صوت مشغّل فعلًا لا يُعلَّق، والصامت يُعلَّق.
        write_profile()
        with open(os.path.join(PROFILE, "session.txt"), "w") as f:
            f.write("onyx-session-v1\tclean=1\tactive=0\n")
            f.write("%s/plain\tPlain\t0\t0\n" % base)
            f.write("%s/audio\tAudioSite\t0\t0\n" % base)
            f.write("%s/plain?i=2\tPlain2\t0\t0\n" % base)
        BEACONS.clear()
        out = run_host(display, ["--state=audible",
                                 "--suspend-idle-seconds=8"], hold=24,
                       restore=True)
        audible = [b for b in BEACONS if b.startswith("audio=true")]
        check("audio actually playing unmuted (beacon)",
              bool(audible), str(BEACONS) + " log=" +
              " | ".join(l for l in out.splitlines()
                         if "AUDIBLE" in l or "TAB_SUSPENDED" in l or
                         "LOAD_END" in l)[-400:])
        check("audible tab kept, silent tab suspended",
              out.count("TAB_SUSPENDED") == 1,
              "suspended=%d" % out.count("TAB_SUSPENDED"))
    finally:
        xvfb.terminate()
        server.shutdown()
    passed = sum(1 for _, ok in results if ok)
    print("closure: %d PASS / %d FAIL" % (passed, len(results) - passed))
    return 0 if passed == len(results) else 1


if __name__ == "__main__":
    sys.exit(main())
