#!/usr/bin/env python3
"""مجسات إغلاق HARD-02/03/06 (محلي Xvfb/CEF فقط).

- HARD-02/GAPSR-02/MTRR-03: عند عرض 1920 وافتراضي
  wide=false سطح omnibox ‏#f1f3f4 مسقوف 1080 بالبكسل
  كما kLocationBarMaxWidth في Brave؛ تفعيل مفتاح
  المظهر يزيل السقف (يُقاس في test-wide-undo.py).
  قياس سطحنا فقط، لا مطابقة بكسل Brave بلا جنب-بجنب.
  لقطة 1920x1000 في closure-shots/19-omnibox-1920.png.
- HARD-03: جلستان بمجموعتين (أزرق 0x8ab4f8 وأحمر 0xf28b82)
  وبكسلات اللونين ظاهرة في شريط التبويبات باللقطة.
- HARD-06: خاصة تُقتل SIGKILL فتبقى مجلداتها، وإقلاع لاحق
  ينظفها (PRIVATE_LEFT_OVERS_REMOVED) ولا يمس مجلد مالك حي.
لا جهاز عبد الله، لا مفاتيح، لا ادعاء توأم/أسرع.
"""
import glob
import hashlib
import os
import re
import select
import shutil
import signal
import subprocess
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
SHOTS = os.path.join(HERE, "closure-shots")
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(ok)
    print(("PASS " if ok else "FAIL ") + name + " " + str(detail), flush=True)


def start_xvfb(w, h):
    for n in range(90, 130):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(["Xvfb", disp, "-screen", "0",
                              "%dx%dx24" % (w, h)],
                             stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
        time.sleep(1.5)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb display")


PRIVATE_ROOT = "/tmp/onyx-probes-privroot-%d" % os.getpid()


def launch(display, args, profile):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=profile,
               ONYX_PRIVATE_TMP_ROOT=PRIVATE_ROOT)
    return subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)


def wait_log(proc, needle, timeout=60):
    buf = ""
    deadline = time.time() + timeout
    while time.time() < deadline:
        ready, _, _ = select.select([proc.stdout], [], [], 0.5)
        if ready:
            chunk = os.read(proc.stdout.fileno(), 65536).decode(
                "utf-8", "replace")
            if not chunk:
                break
            buf += chunk
            if needle in buf:
                return buf
    return buf


def shot(display, path, w, h):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                    "-video_size", "%dx%d" % (w, h), "-i", display,
                    "-frames:v", "1", path], env=env, check=False)


def count_color(path, rgb, tol=12, ymax=140):
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
         "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    # العرض من حجم اللقطة المعروف في الاستدعاءات أدناه.
    w = 1920 if "1920" in path else 1280
    n = 0
    rows = min(ymax, len(raw) // (w * 3))
    for y in range(rows):
        row = raw[y * w * 3:(y + 1) * w * 3]
        for i in range(0, len(row) - 2, 3):
            if (abs(row[i] - rgb[0]) <= tol and
                    abs(row[i + 1] - rgb[1]) <= tol and
                    abs(row[i + 2] - rgb[2]) <= tol):
                n += 1
    return n


def stop(proc):
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.communicate(timeout=15)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.communicate()
    else:
        proc.communicate()


def main():
    shutil.rmtree(PRIVATE_ROOT, ignore_errors=True)
    os.makedirs(PRIVATE_ROOT)
    os.chmod(PRIVATE_ROOT, 0o700)
    os.makedirs(SHOTS, exist_ok=True)
    profile = "/tmp/onyx-probes-profile-%d" % os.getpid()
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n")

    # HARD-02: عرض 1920.
    disp, xvfb = start_xvfb(1920, 1000)
    try:
        proc = launch(disp, ["--width=1920", "--height=1000", "--lang=ar",
                             "--no-restore", "--profile-dir=" + profile,
                             "--hold-seconds=30", "--tabs=1",
                             "--state=ntp", "--url=onyx://newtab"], profile)
        buf = wait_log(proc, "STATE")
        time.sleep(3)
        path = os.path.join(SHOTS, "19-omnibox-1920.png")
        shot(disp, path, 1920, 1000)
        # قياس بكسل مباشر لسطح العنوان نفسه (REDS-01):
        # أطول مقطع متصل بلون سطح omnibox الحالي
        # kPill ‏#2d2711 (45,39,17) في صفوف شريط
        # الأدوات — اللون القديم (26,26,26) متقادم بعد
        # هوية TEAM18-20 الذهبية (S900BR-03: w=1).
        # MTR-02: 1080 سقف Brave الافتراضي نفسه
        # (brave_toolbar_view.cc) لا قيمة مشتقة؛ ادعاء
        # GAPSR-02 «لا سقف في Brave» كان خطأ (نظر في رقعة
        # location_bar_view وحدها). سطح HTML العريض هنا
        # انحراف معلن يعادل wide=true؛ البوابة كما هي
        # تقيس سطحنا الحالي لا افتراضي Brave.
        raw = subprocess.run(
            ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
             "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
        # REDSR-03: أطول مقطع متصل حدّ أدنى لا العرض
        # نفسه (1076 مقابل 1080: زوايا مدوّرة/نص يقطع
        # صفوف الحشوة قد يُخفي تجاوزًا). الأقوى: صندوق
        # إحاطة المكوّن المتصل بلون السطح الحاوي لأطول
        # مقطع، بملء فيضي على صفوف الشريط؛ النص/الأيقونات
        # ثقوب داخل المكوّن لا تقطعه، والحواف هي العرض
        # الفعلي. العتبة كما هي حرفيًا.
        def is_surface(x, y):
            i = (y * 1920 + x) * 3
            r, g, b = raw[i], raw[i + 1], raw[i + 2]
            return (r, g, b) == (241, 243, 244)  # #f1f3f4 Brave
        best = (0, 0, 0)  # (run, y, x0)
        for y in range(40, 80):
            run_start = None
            for x in range(1921):
                if x < 1920 and is_surface(x, y):
                    if run_start is None:
                        run_start = x
                elif run_start is not None:
                    if x - run_start > best[0]:
                        best = (x - run_start, y, run_start)
                    run_start = None
        seed = (best[2] + best[0] // 2, best[1])
        seen = {seed}
        stack = [seed]
        min_x = max_x = seed[0]
        while stack:
            x, y = stack.pop()
            min_x = min(min_x, x)
            max_x = max(max_x, x)
            for nx, ny in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if (0 <= nx < 1920 and 40 <= ny < 80
                        and (nx, ny) not in seen and is_surface(nx, ny)):
                    seen.add((nx, ny))
                    stack.append((nx, ny))
        width = max_x - min_x + 1
        # MTRR-03: افتراضي wide=false فالسطح مسقوف
        # 1080؛ هامش بكسلات للزوايا المدوّرة فقط.
        check("HARD-02 omnibox capped 1080 default at 1920",
              1060 < width <= 1085 and width >= best[0],
              "surface_bbox x0=%d x1=%d w=%d run=%d"
              % (min_x, max_x, width, best[0]))
        check("HARD-02 1920 shot saved",
              os.path.exists(path) and os.path.getsize(path) > 20000,
              os.path.getsize(path) if os.path.exists(path) else 0)
        stop(proc)
    finally:
        xvfb.terminate()

    # HARD-03: مجموعتان بلونين من جلسة مستعادة.
    profile = "/tmp/onyx-probes-group-%d" % os.getpid()
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n")
    with open(os.path.join(profile, "session.txt"), "w") as f:
        f.write("onyx-session-v1\tclean=1\tactive=0\n")
        f.write("onyx://newtab\tA\t0\t0\t1\tبحث\t0\t1\n")
        f.write("onyx://newtab\tB\t0\t0\t1\tبحث\t0\t1\n")
        f.write("onyx://newtab\tC\t0\t0\t2\tعمل\t0\t2\n")
        f.write("onyx://newtab\tD\t0\t0\t2\tعمل\t0\t2\n")
    disp, xvfb = start_xvfb(1280, 800)
    try:
        proc = launch(disp, ["--width=1280", "--height=800", "--lang=ar",
                             "--profile-dir=" + profile,
                             "--hold-seconds=30"], profile)
        wait_log(proc, "LOAD_END")
        path = os.path.join(SHOTS, "20-group-chips-ar.png")
        for attempt in range(6):
            time.sleep(3)
            shot(disp, path, 1280, 800)
            if os.path.exists(path) and os.path.getsize(path) > 20000:
                break
        blue = count_color(path, (0x8A, 0xB4, 0xF8))
        red = count_color(path, (0xF2, 0x8B, 0x82))
        check("HARD-03 blue group chip pixels", blue > 200, blue)
        check("HARD-03 red group chip pixels", red > 200, red)
        stop(proc)
    finally:
        xvfb.terminate()

    # HARD-06: قتل خاصة ثم تنظيف عند إقلاع لاحق.
    before = set(glob.glob(PRIVATE_ROOT + "/onyx-private-*"))
    disp, xvfb = start_xvfb(1280, 800)
    try:
        proc = launch(disp, ["--width=1280", "--height=800", "--lang=ar",
                             "--private", "--no-restore",
                             "--profile-dir=" + profile,
                             "--hold-seconds=60",
                             "--url=https://example.com"], profile)
        wait_log(proc, "WINDOW_SHOWN")
        time.sleep(4)
        mine = sorted(set(glob.glob(PRIVATE_ROOT + "/onyx-private-*")) - before)
        modes = [oct(os.stat(d).st_mode & 0o777) for d in mine]
        check("HARD-06 private dirs 0700 while alive",
              len(mine) >= 1 and all(m == "0o700" for m in modes),
              list(zip(mine, modes)))
        # مجلد مالك حي وهمي (pid هذه العملية) لا يُمس.
        alive_dir = PRIVATE_ROOT + "/onyx-private-alive%d" % os.getpid()
        os.makedirs(alive_dir, exist_ok=True)
        os.chmod(alive_dir, 0o700)
        with open(os.path.join(alive_dir, "owner.pid"), "w") as f:
            f.write(str(os.getpid()))
        os.kill(proc.pid, signal.SIGKILL)
        proc.communicate()
        time.sleep(2)
        left = [d for d in mine if os.path.isdir(d)]
        check("HARD-06 leftovers remain after SIGKILL (precondition)",
              len(left) >= 1, left)
        proc2 = launch(disp, ["--width=1280", "--height=800", "--lang=ar",
                              "--no-restore", "--profile-dir=" + profile,
                              "--hold-seconds=20",
                              "--url=onyx://newtab"], profile)
        buf = wait_log(proc2, "WINDOW_SHOWN")
        time.sleep(2)
        gone = [d for d in mine if not os.path.exists(d)]
        check("HARD-06 leftovers cleaned on next start",
              len(gone) == len(mine) and
              "PRIVATE_LEFT_OVERS_REMOVED" in buf,
              "gone=%d/%d" % (len(gone), len(mine)))
        check("HARD-06 live-owner dir untouched",
              os.path.isdir(alive_dir), alive_dir)
        stop(proc2)
        shutil.rmtree(alive_dir, ignore_errors=True)
    finally:
        xvfb.terminate()

    print("probes: %d PASS / %d FAIL" %
          (sum(RESULTS), len(RESULTS) - sum(RESULTS)))
    print("binary_sha256=" + hashlib.sha256(
        open(BIN, "rb").read()).hexdigest())
    # FAIL يجب أن يخرج غير صفري (كان EXIT=0 مع 2 FAIL).
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
