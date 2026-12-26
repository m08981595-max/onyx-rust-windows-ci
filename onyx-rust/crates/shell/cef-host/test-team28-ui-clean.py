#!/usr/bin/env python3
"""TEAM28: سطح كروم نظيف من كود عبد الله
(onyx-browser-ui.html) بدل طبقات TEAM18-27.
قياسات حقيقية على لقطة 1344x756 RTL ومقارنتها
برندر الكود نفسه وبمرجع image.jpg. محلي فقط."""
import os, shutil, subprocess, sys, time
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
BASE = os.path.expanduser("~/.cache/onyx-team28-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team28-shots")
AFTER = os.path.join(SHOTS, "01-chrome-1344x756-ar.png")
CODE = os.path.join(SHOTS, "abdullah-code-render.png")
REF = os.path.expanduser("~/workspace/user/media_library/image/image.jpg")
CROP = os.path.expanduser(
    "~/workspace/user/media_library/image/image-c11b66e7.png")
W, H, CHROME = 1344, 756, 190  # 92 شريط + 98 تولبار
RESULTS = []
def check(n, ok, d=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + n +
          ((" :: " + str(d)[:300]) if d else ""), flush=True)
def capture(shot):
    if os.path.exists(shot):
        os.remove(shot)  # لا لقطة قديمة تُقرأ كجديدة
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE); os.makedirs(SHOTS, exist_ok=True)
    display = xvfb = None
    for n in range(300 + os.getpid() % 200, 560):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "%dx%dx24" % (W, H)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            display, xvfb = ":%d" % n, p; break
    if not display:
        return 2, "no Xvfb"
    try:
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
        proc = subprocess.Popen(
            [BIN, "--profile-dir=" + PROFILE, "--no-restore",
             "--width=%d" % W, "--height=%d" % H, "--tabs=3",
             "--state=sidebar", "--hold-seconds=300"],
            cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)
        start, next_shot = time.time(), 15
        while proc.poll() is None and time.time() - start < 260:
            if time.time() - start >= next_shot:
                tmp_shot = shot + ".tmp.png"
                subprocess.run(
                    ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                     "-video_size", "%dx%d" % (W, H), "-i", display,
                     "-frames:v", "1", tmp_shot],
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                next_shot += 8
                try:
                    from PIL import Image as _Im
                    import numpy as _np
                    arr = _np.asarray(_Im.open(tmp_shot).convert("RGB"),
                                      float)
                    mean = arr[:190].mean()
                    # كروم الويب ظهر فعلًا: خط ذهبي علوي +
                    # تبويب نشط فاتح، لا مجرد خلفية داكنة
                    gold = arr[2, 100:1200, 0].mean()
                    active = arr[30:60, 1080:1160, 0].mean()
                    if gold > 60 and mean < 120:  # إطار فيه كروم فعلي لا أبيض
                        shutil.copy(tmp_shot, shot)
                    if mean < 120 and gold > 130 and active > 150:
                        proc.terminate()
                        break
                except Exception:
                    pass
            time.sleep(0.2)
        return proc.returncode, proc.communicate()[0] or ""
    finally:
        xvfb.terminate()
def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN); return 2
    rc, out = capture(AFTER)
    check("run exit clean/terminated after capture",
          rc in (0, -15, -9), rc)
    check("TEAM28 chrome embedded from Abdullah code",
          "CHROME_UI" in out and
          "embedded=onyx-browser-ui.html" in out and
          "bridge=injected" in out and
          "CHROME_UI_ACTION" in out and "a=ready" in out,
          out[-600:])
    import numpy as np
    from PIL import Image
    im = Image.open(AFTER).convert("RGB")
    b = np.asarray(im).astype(float)
    check("shot 1344x756", im.size == (W, H), im.size)
    # MAE ضد رندر كود عبد الله (1344x220، الكروم أول 190)
    code = Image.open(CODE).convert("RGB").crop((0, 0, W, CHROME))
    mae_code = float(np.abs(np.asarray(code, float) - b[:CHROME]).mean())
    # MAE ضد مرجع image.jpg (شريط الكروم y286-482)
    refj = Image.open(REF).convert("RGB")
    band = refj.crop((0, 286, 1376, 482)).resize((W, CHROME))
    mae_ref = float(np.abs(np.asarray(band, float) - b[:CHROME]).mean())
    before = Image.open(os.path.join(
        HERE, "team27-shots", "01-chrome-1344x756-ar.png")).convert("RGB")
    mae_before = float(np.abs(
        np.asarray(band, float) -
        np.asarray(before.crop((0, 0, W, CHROME)), float)).mean())
    print("MAE vs code %.2f vs ref %.2f (team27 vs ref %.2f)"
          % (mae_code, mae_ref, mae_before))
    # كود عبد الله أساس النسب؛ MAE المرجع يُذكر بصراحة
    # ولا يُخفى أنه أعلى من TEAM27 لنسب الكود المختلفة.
    check("MAE vs Abdullah code render close", mae_code < 8,
          "%.2f (ref %.2f, team27 ref %.2f)"
          % (mae_code, mae_ref, mae_before))
    # خط ذهبي علوي 6px فاتح عبر العرض
    top = b[2, 100:1200].mean(axis=0)
    check("gold top strip 6px", top[0] > 130, list(top.round(0)))
    # نشط: تدرج الكود، قمة أفتح من قاعه، بلا x في جهة الإغلاق
    col = np.median(b[20:92, 1080:1160].reshape(-1, 3), axis=0)
    top_c = np.median(b[20:30, 1080:1160].reshape(-1, 3), axis=0)
    bot_c = np.median(b[82:92, 1080:1160].reshape(-1, 3), axis=0)
    print("active top", top_c, "bottom", bot_c)
    check("active gradient code colors",
          top_c[0] > 165 and bot_c[0] > 125 and top_c[0] > bot_c[0] + 15,
          (list(top_c), list(bot_c)))
    # dropdown: صندوق خافت يمين الشريط وشيفرون صغير
    dd = b[20:86, 1290:1344]
    cream = int((dd.min(axis=2) > 170).sum())
    print("dropdown cream px", cream)
    check("dropdown box + small chevron", 20 < cream < 500, cream)
    # حبة داكنة غائرة 70 وشريحة أفتح داخلها
    pill = np.median(b[125:165, 600:800].reshape(-1, 3), axis=0)
    chip = np.median(b[130:160, 920:1040].reshape(-1, 3), axis=0)
    print("pill", pill, "chip", chip)
    check("pill dark sunken like code", pill[0] < 95, list(pill))
    check("chip lighter than pill", chip[0] > pill[0] + 15, list(chip))
    # نجمة الحبة بمقاس الكود (~26px امتداد)
    star = b[110:175, 420:500]
    ys, xs = np.where(star.min(axis=2) > 170)
    span = (int(xs.max() - xs.min() + 1), int(ys.max() - ys.min() + 1)) \
        if len(xs) else (0, 0)
    print("star span", span)
    check("star full size (no old-size overwrite)", span[0] >= 20, span)
    # أيقونات يسار موزعة بخطوة ~55 حتى x~360
    left = b[100:190, 0:400]
    cols = np.where((left.min(axis=2) > 170).sum(axis=0) > 2)[0]
    print("left icons span", (int(cols.min()), int(cols.max()))
          if len(cols) else None)
    check("left icons spread to pill", len(cols) and cols.max() > 330,
          int(cols.max()) if len(cols) else 0)
    # شارة الإضافات ظاهرة (بكسلات فاتحة أسفل البازل)
    badge = b[150:180, 290:340]
    check("extensions badge visible",
          int((badge.min(axis=2) > 150).sum()) > 5,
          int((badge.min(axis=2) > 150).sum()))
    # لا كود ميت من الطبقات القديمة في مسار الكروم
    host = open(os.path.join(HERE, "stage7_host.cc")).read()
    geom = open(os.path.join(HERE, "chrome_soft_geometry.h")).read()
    dead = [x for x in ("RasterOpaque", "RoundedSurfaceTile", "TabTile",
                        "kPillBorder", "kActiveMid", "PillCorner(bool")
            if x in host or x in geom]
    check("dead layered code deleted", not dead, dead)
    # صور: مقارنة مرجع/شغلنا، مقارنة كود/شغلنا، قص تولبار
    comp = Image.new("RGB", (W, CHROME * 2 + 4), (255, 204, 0))
    comp.paste(band, (0, 0)); comp.paste(im.crop((0, 0, W, CHROME)),
                                         (0, CHROME + 4))
    comp.save(os.path.join(SHOTS, "comparison-chrome.png"))
    comp2 = Image.new("RGB", (W, CHROME * 2 + 4), (255, 204, 0))
    comp2.paste(code, (0, 0)); comp2.paste(im.crop((0, 0, W, CHROME)),
                                           (0, CHROME + 4))
    comp2.save(os.path.join(SHOTS, "comparison-code.png"))
    # قص تولبار بنفس أبعاد القص المرجعي نسبيًا (1755x139)
    tb = im.crop((0, 92, W, CHROME)).resize((1755, 139), Image.LANCZOS)
    tb.save(os.path.join(SHOTS, "toolbar-crop.png"))
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1
if __name__ == "__main__":
    sys.exit(main())
