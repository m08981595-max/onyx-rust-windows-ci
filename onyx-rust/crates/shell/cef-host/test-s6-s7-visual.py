#!/usr/bin/env python3
"""أدلة تشغيل إصلاحات S6/S7 والتكافؤ البصري (محلي فقط).

S7-01 جلب وسائط Playlist فعلًا، S7-02 ترجمة طويلة بقطع،
S7-03 سر في رابط فعل لا يظهر سجلًا/جلسة، S7-04 لا HTML
داخلي في السجل، S7-07 مجلد خاصة 0700، S6-02 بوابة تأكيد
المضيف (مسح/تنزيل خطر)، وعمليات تبويب بصرية (تثبيت/
تجميع/نقل/عمودية/جانبية). خادم 127.0.0.1 فقط، لا مفاتيح
حقيقية، لا جهاز عبد الله.
"""
import glob
import http.server
import json
import os
import shutil
import stat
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
    for _v in ("ONYX_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
PORT = 0  # منفذ عابر فريد لكل تشغيلة: لا تصادم فرق متوازية
PROFILE = "/tmp/onyx-s6s7-profile-%d" % os.getpid()
FIX = "/tmp/onyx-s6s7-fixtures-%d" % os.getpid()
MEDIA_GETS = []
TRANSLATE_Q = []

PAGE = """<!doctype html><html><head><title>media page</title></head>
<body><h1>media</h1><audio src="/tone.mp3" controls></audio></body></html>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype="text/html; charset=utf-8"):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Accept-Ranges", "bytes")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        if path == "/page":
            self._send(PAGE)
        elif path == "/tone.mp3":
            MEDIA_GETS.append(self.headers.get("Range", ""))
            with open(os.path.join(FIX, "tone.mp3"), "rb") as f:
                self._send(f.read(), "audio/mpeg")
        elif path == "/setup.exe":
            self._send(b"MZ-fake-installer", "application/octet-stream")
        elif path == "/set-cookie":
            body = b"<html><body>cookie set</body></html>"
            self.send_response(200)
            self.send_header("Set-Cookie", "probe=1; Path=/")
            self.send_header("Content-Type", "text/html")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        elif path == "/echo-cookie":
            self._send("cookie=" + self.headers.get("Cookie", ""))
        else:
            self._send("ok")

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        raw = self.rfile.read(length) if length else b""
        try:
            payload = json.loads(raw.decode() or "{}")
        except Exception:
            payload = {}
        if self.path == "/translate":
            q = payload.get("q", "")
            TRANSLATE_Q.append(q)
            self._send(json.dumps({"translatedText": "T:" + q},
                                   ensure_ascii=False),
                       "application/json; charset=utf-8")
        else:
            self._send("{}", "application/json")


RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(("PASS " if ok else "FAIL ") + name +
          (" | " + detail if detail else ""), flush=True)


def read(name):
    try:
        with open(os.path.join(PROFILE, name)) as f:
            return f.read()
    except FileNotFoundError:
        return ""


def main():
    global PORT
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    PORT = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    for d in (PROFILE, FIX):
        shutil.rmtree(d, ignore_errors=True)
        os.makedirs(d)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\nbookmarks_bar=true\n")
    with open(os.path.join(PROFILE, "stage7.txt"), "w") as f:
        f.write("translate_endpoint=http://127.0.0.1:%d/translate\n" % PORT)
        f.write("translate_target=ar\n")
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi",
         "-i", "sine=frequency=330:duration=3",
         os.path.join(FIX, "tone.mp3")], check=True)

    display = ":%d" % (140 + os.getpid() % 30)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    base = ["--width=1280", "--height=800", "--lang=ar", "--no-restore",
            "--profile-dir=" + PROFILE]

    def run(url, hold=10, extra=None):
        args = base + ["--hold-seconds=%d" % hold, "--url=" + url]
        if extra:
            args += extra
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=PROFILE)
        proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                                stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, text=True)
        try:
            out, _ = proc.communicate(timeout=hold + 45)
        except subprocess.TimeoutExpired:
            proc.kill()
            out, _ = proc.communicate()
        return out

    try:
        # بصري: عمليات تبويب + عمودية + جانبية
        out = run("onyx://newtab", hold=11,
                  extra=["--tabs=4", "--state=tabops"])
        check("visual tabops pin/group/move/sidebar",
              "TABOPS_DONE" in out and "TAB_PINNED" in out
              and "TAB_GROUPED" in out, out[-500:])

        # S7-01: إضافة وسائط ثم تشغيل يجلبها فعلًا
        media = urllib.parse.quote(
            "http://127.0.0.1:%d/tone.mp3" % PORT, safe="")
        out = run("onyx://playlist?action=add&url=" + media + "&title=tone",
                  hold=9)
        check("playlist add media", "PLAYLIST_ADDED" in out, out[-300:])
        before = len(MEDIA_GETS)
        out = run("onyx://playlist?play=0", hold=12)
        check("S7-01 playlist play fetches media",
              len(MEDIA_GETS) > before,
              "media_gets=%d" % (len(MEDIA_GETS) - before))

        # S7-02: ترجمة طويلة بقطع كاملة
        long_text = " ".join("word%d" % i for i in range(3000))
        with open(os.path.join(PROFILE, "translate-pending.txt"), "w") as f:
            f.write(long_text)
        TRANSLATE_Q.clear()
        out = run("onyx://translate?action=service&text=" +
                  urllib.parse.quote(long_text[:4000], safe=""), hold=14)
        sent = sum(len(q) for q in TRANSLATE_Q)
        check("S7-02 long translate chunked complete",
              len(TRANSLATE_Q) >= 3 and sent >= len(long_text) - 10
              and "chunks=" in out,
              "reqs=%d sent=%d want=%d" % (len(TRANSLATE_Q), sent,
                                           len(long_text)))
        check("S7-02 result merged all chunks",
              read("translate-result.txt").count("T:") >= 3)

        # S7-03/S7-04: سر رابط فعل لا سجل ولا جلسة ولا HTML
        secret = "SYNC-SECRET-PROBE-98765"
        q = ("onyx://sync?action=export&confirm=1&path="
             + urllib.parse.quote(os.path.join(FIX, "b.txt"), safe="")
             + "&passphrase=" + secret)
        out = run("onyx://newtab", hold=11,
                  extra=["--navigate-after=5|" + q])
        session = read("session.txt")
        check("S7-03 secret absent from host log", secret not in out)
        check("S7-03 secret absent from session.txt", secret not in session)
        check("S7-04 no data html body in log",
              "data:text/html" not in out and "%3Chtml" not in out)

        # S6-02: مسح كوكيز بلا تأكيد يرفضه المضيف
        out = run("onyx://clear-data?action=clear&range=all&cookies=on",
                  hold=9)
        check("S6-02 clear without confirm rejected in host",
              "CLEAR_HOST_REJECTED_NO_CONFIRM" in out
              and "CLEAR_COOKIES" not in out, out[-400:])
        out = run("onyx://clear-data?action=clear&range=hourr&cookies=on"
                  "&confirm=1", hold=9)
        check("S6-05 invalid range rejected in host",
              "CLEAR_HOST_REJECTED_INVALID_RANGE" in out
              and "CLEAR_COOKIES" not in out, out[-400:])

        # S6-02: تنزيل خطر بلا confirm لا يحفظ، وبـconfirm يحفظ
        dl = os.path.join(PROFILE, "downloads", "setup.exe")
        if os.path.exists(dl):
            os.remove(dl)
        out = run("http://127.0.0.1:%d/setup.exe" % PORT, hold=13,
                  extra=["--navigate-after=6|onyx://downloads?"
                         "action=confirm-dangerous"])
        check("S6-02 dangerous confirm without confirm=1 rejected",
              "DOWNLOAD_CONTROL_REJECTED_NO_CONFIRM" in out
              and not os.path.exists(dl), out[-400:])
        out = run("http://127.0.0.1:%d/setup.exe" % PORT, hold=13,
                  extra=["--navigate-after=6|onyx://downloads?"
                         "action=confirm-dangerous&confirm=1"])
        check("dangerous with confirm=1 saved",
              os.path.exists(dl), out[-400:])

        # S7-07: مجلد خاصة 0700 أثناء التشغيل
        priv_root = "/tmp/onyx-s6s7-privroot-%d" % os.getpid()
        shutil.rmtree(priv_root, ignore_errors=True)
        os.makedirs(priv_root)
        os.chmod(priv_root, 0o700)
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=PROFILE,
                   ONYX_PRIVATE_TMP_ROOT=priv_root)
        before_dirs = set(glob.glob(priv_root + "/onyx-private-*"))
        proc = subprocess.Popen(
            [BIN] + base + ["--hold-seconds=9", "--private",
                            "--url=onyx://newtab"],
            cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)
        mode = None
        for _ in range(30):
            time.sleep(0.5)
            new = set(glob.glob(priv_root + "/onyx-private-*")) - before_dirs
            if new:
                mode = stat.S_IMODE(os.stat(sorted(new)[0]).st_mode)
                break
        out, _ = proc.communicate(timeout=60)
        check("S7-07 private dir mode 0700", mode == 0o700,
              "mode=%s" % (oct(mode) if mode is not None else None))
    finally:
        xvfb.terminate()
        server.shutdown()

    passed = sum(1 for _, ok in RESULTS if ok)
    print("SUMMARY %d PASS / %d FAIL" % (passed, len(RESULTS) - passed))
    return 0 if passed == len(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
