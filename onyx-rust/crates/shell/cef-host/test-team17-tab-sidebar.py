#!/usr/bin/env python3
"""TEAM17-TAB-SIDEBAR إثبات حي محلي (Linux/CEF/Xvfb).

عيبان من تسجيل UI17:
1) انهيار SIGSEGV متقطع عند تبديل تبويب بعد
   TAB_DRAG_PRESS: إعادة بناء الشريط داخل حدث ضغطة
   الزر نفسه تدمّر الحبة المضغوطة. قبل الإصلاح:
   نقرة واحدة على التبويب النشط تحت حمل أعطت
   TAB_DRAG_PRESS from=0 ثم rc=-11.
2) عرض sidebar الحي 28 بدل 36: مفوّض الحجم لا
   يُحترم للوحة ذات BoxLayout (pref من الأطفال).
   قبل: TEAM17_SIDEBAR_BOUNDS width=28.

الاختبار: sidebar بحدود وبكسلات حافة، ثم 32 تبديل
تبويب بنقر XTest حقيقي (ضغط ممسوك حتى يلتقطه
PollTabDrag) تحت تسجيل x11grab وحارقَي CPU، ثم
سحب إعادة ترتيب. لا جهاز عبد الله ولا Windows.
"""
import os
import re
import shutil
import subprocess
import sys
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
BASE = os.path.expanduser("~/.cache/onyx-team17-tab-sidebar-%d"
                          % os.getpid())
SHOTS = os.path.join(BASE, "shots")
RESULTS = []
sys.path.insert(0, HERE)
os.environ["ONYX_XTEST_BACKEND"] = "shim"
from xtest_shim import make_xtest  # noqa: E402


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def start_xvfb():
    for n in range(400 + os.getpid() % 200, 900):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "1280x800x24"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return ":%d" % n, p
    raise RuntimeError("no Xvfb")


def launch(display, args):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    return subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)


def profile(name):
    path = os.path.join(BASE, name)
    os.makedirs(path, exist_ok=True)
    return path


def shot(display, name):
    path = os.path.join(SHOTS, name)
    subprocess.run(["ffmpeg", "-y", "-f", "x11grab", "-video_size",
                    "1280x800", "-i", display, "-frames:v", "1", path],
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return path


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(SHOTS)
    display, xvfb = start_xvfb()
    burners = [subprocess.Popen(
        [sys.executable, "-c", "while True: pass"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(2)]
    rec = None
    try:
        # 1) sidebar: حدود حية 43 (TEAM18: 42+1) وبكسل حافة.
        proc = launch(display, [
            "--profile-dir=" + profile("p-side"), "--no-restore",
            "--state=sidebar", "--hold-seconds=14"])
        time.sleep(9)
        s1 = shot(display, "01-sidebar.png")
        out, _ = proc.communicate(timeout=60)
        bounds = [ln for ln in out.splitlines()
                  if "TEAM17_SIDEBAR_BOUNDS" in ln]
        print("sidebar bounds:", bounds)
        check("sidebar run exit 0", proc.returncode == 0,
              proc.returncode)
        check("sidebar live bounds width=43 pref=43 (TEAM18)",
              bool(bounds) and "width=43" in bounds[-1]
              and "pref=43" in bounds[-1], bounds)
        edge = None
        try:
            from PIL import Image
            im = Image.open(s1).convert("RGB")
            edge = (im.getpixel((2, 200)), im.getpixel((34, 200)),
                    im.getpixel((40, 200)))
        except Exception as exc:  # noqa: BLE001
            edge = str(exc)
        print("sidebar edge pixels x2/x34/x40 y200:", edge)
        # قبل الإصلاح x=34 محتوى لا سكة (سكة 28)؛
        # لون السكة يتغير مع الثيم (أسود TEAM17 ثم
        # بني TEAM18) فالفحص نسبي: هامشا x=2 وx=34 لون
        # سكة واحد، وx=40 محتوى مختلف بوضوح.
        check("sidebar rail spans through x=34, content at x=40",
              isinstance(edge, tuple)
              and abs(edge[0][0] - edge[1][0]) <= 6
              and abs(edge[1][0] - edge[2][0]) > 6, edge)

        # 2) تبديل تبويبات متكرر تحت تسجيل + حمل.
        proc = launch(display, [
            "--profile-dir=" + profile("p-tabs"), "--no-restore",
            "--tabs=4", "--hold-seconds=115"])
        time.sleep(16)
        rec_path = os.path.join(BASE, "tab-switch.mp4")
        rec = subprocess.Popen(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
             "-video_size", "1280x800", "-framerate", "15",
             "-i", display, "-c:v", "libx264", "-preset",
             "ultrafast", "-pix_fmt", "yuv420p", rec_path],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        xt = make_xtest(display)
        # RTL: مراكز حبوب 4 تبويبات من لقطة TEAM17.
        centers = [1140, 900, 660, 420]
        clicks = 0
        for i in range(32):
            if proc.poll() is not None:
                break
            x = centers[i % 4] if (i // 4) % 2 == 0 \
                else centers[3 - (i % 4)]
            xt.motion(x, 20)
            time.sleep(0.25)
            xt.button(1, True)
            time.sleep(0.7)  # إمساك التسجيل نفسه: يلتقطه PollTabDrag
            xt.button(1, False)
            time.sleep(0.45)
            clicks += 1
        alive = proc.poll() is None
        print("tab switch clicks:", clicks, "alive:", alive)
        check("32 tab switches under recording/load, no crash",
              alive and clicks == 32, (clicks, proc.poll()))
        # 3) سحب إعادة ترتيب بعد التبديلات (نفس مسار
        # PollTabDrag) لا ينكسر بالتأجيل.
        if alive:
            xt.motion(1120, 20)
            time.sleep(0.3)
            xt.button(1, True)
            time.sleep(0.4)
            for x in range(1120, 619, -50):
                xt.motion(x, 20)
                time.sleep(0.12)
            time.sleep(0.4)
            xt.button(1, False)
            time.sleep(1.5)
        alive = proc.poll() is None
        shot(display, "02-after-switch-drag.png")
        if rec:
            rec.terminate()
            try:
                rec.wait(timeout=10)
            except Exception:  # noqa: BLE001
                rec.kill()
            rec = None
        try:
            out, _ = proc.communicate(timeout=100)
        except subprocess.TimeoutExpired:
            proc.kill()
            out, _ = proc.communicate()
        presses = out.count("TAB_DRAG_PRESS")
        deferred = out.count("CHROME_BUTTON_DEFERRED")
        switches = re.findall(r"TAB_SWITCH index=(\d+)", out)
        print("presses:", presses, "deferred:", deferred,
              "switches:", switches, "rc:", proc.returncode)
        check("tab run exit 0 (no SIGSEGV)", proc.returncode == 0,
              proc.returncode)
        # تحت حارقين+تسجيل+حمل فرق موازية قد يفوت
        # استطلاعٌ ضغطةً أو تندمج نقرة مع إعادة بناء
        # (مقاس: 27-29/32 تبديلًا منفذًا)؛ العيب
        # الأصلي كان موتًا عند النقرة 1-3، فالمعيار
        # بقاء + تنفيذ أغلبية ساحقة عبر تبويبات عدة
        # وكل تبديل منفذ مرّ بالتأجيل.
        check("PollTabDrag caught presses", presses >= 5, presses)
        check("tab buttons deferred out of press event",
              deferred >= 24 and deferred == len(switches),
              (deferred, len(switches)))
        check("deferred switches executed for multiple tabs",
              len(switches) >= 24 and len(set(switches)) >= 3,
              switches)
        check("drag reorder still works after deferral",
              "TAB_DRAG_DROP" in out and "TAB_MOVED" in out,
              [ln for ln in out.splitlines() if "TAB_DRAG" in ln][-8:])
        rec_size = os.path.getsize(rec_path) \
            if os.path.exists(rec_path) else 0
        print("recording:", rec_path, rec_size)
        check("recording captured", rec_size > 10000, rec_size)
    finally:
        if rec:
            rec.kill()
        for b in burners:
            b.kill()
        xvfb.terminate()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    print("shots:", SHOTS)
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
