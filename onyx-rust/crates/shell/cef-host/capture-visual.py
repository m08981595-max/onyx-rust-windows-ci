#!/usr/bin/env python3
"""لقطات تكافؤ بصري 1280x800 (Xvfb محلي) لكل سطح.

الاستعمال: capture-visual.py <مجلد-الإخراج> [01,02,...]
بروفايل تجهيز عربي بإشارات وسجل حتى تظهر الاقتراحات وشريط
الإشارات. لا جهاز عبد الله ولا Brave هنا؛ إثبات التوأم
يحتاج لقطات جنب-بجنب لاحقًا.
"""
import hashlib
import http.server
import json
import os
import select
import shutil
import subprocess
import sys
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
    for _v in ("ONYX_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
PROFILE = "/tmp/onyx-visual-profile-%d" % os.getpid()

# الرقم: (الملف, الرابط, الحالة, اللغة, تبويبات)
STATES = {
    "01": ("01-ntp-ar.png", "onyx://newtab", "ntp", "ar", 1),
    "02": ("02-tabs-ar.png", "onyx://newtab", "tabs", "ar", 4),
    "03": ("03-settings-ar.png", "onyx://settings", "ntp", "ar", 1),
    "04": ("04-shields-ar.png", "onyx://newtab", "shields", "ar", 1),
    "05": ("05-menu-ar.png", "onyx://newtab", "menu", "ar", 1),
    "06": ("06-omnibox-ar.png", "onyx://newtab", "omnibox", "ar", 1),
    "07": ("07-ntp-en.png", "onyx://newtab", "ntp", "en", 1),
    "08": ("08-vertical-ar.png", "onyx://newtab", "vertical", "ar", 4),
    "09": ("09-sidebar-ar.png", "onyx://newtab", "sidebar", "ar", 1),
    "10": ("10-suggestions-ar.png", "onyx://newtab", "suggestions", "ar", 1),
    "11": ("11-tabmenu-ar.png", "onyx://newtab", "tabmenu", "ar", 4),
    "12": ("12-vertical-collapsed-ar.png", "onyx://newtab",
           "vertical-collapsed", "ar", 4),
    "13": ("13-group-editor-ar.png", "onyx://newtab", "groupeditor", "ar", 3),
    "14": ("14-version-ar.png", "onyx://version", "ntp", "ar", 1),
    "15": ("15-shortcuts-ar.png", "onyx://shortcuts", "ntp", "ar", 1),
    "16": ("16-ntp-edit-tile-ar.png", "onyx://newtab?edit=0", "ntp", "ar", 1),
    "17": ("17-downloads-ar.png", "onyx://downloads", "ntp", "ar", 1),
    "18": ("18-siteinfo-ar.png", "LOCAL_SITE", "siteinfo", "ar", 1),
}


def fixture():
    shutil.rmtree(PROFILE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\nbookmarks_bar=true\n")
    with open(os.path.join(PROFILE, "bookmarks.txt"), "w") as f:
        f.write("GitHub\thttps://github.com\t\t1\n")
        f.write("Wikipedia\thttps://wikipedia.org\t\t1\n")
        f.write("YouTube\thttps://youtube.com\t\t1\n")
        f.write("X\thttps://x.com\t\t1\n")
    now = int(time.time())
    with open(os.path.join(PROFILE, "downloads.txt"), "w") as f:
        f.write("11\t%d\thttps://example.com/report.pdf\treport.pdf"
                "\t204800\t204800\tcomplete\n" % int(time.time()))
        f.write("12\t%d\thttps://example.com/big.iso\tbig.iso"
                "\t40000000\t100000000\tinterrupted\n" % int(time.time()))
    with open(os.path.join(PROFILE, "history.txt"), "w") as f:
        f.write("%d\thttps://github.com/brave\tGitHub Brave\n" % now)
        f.write("%d\thttps://wikipedia.org\tWikipedia\n" % now)


LOCAL_SITE_URL = ""


def capture(out_dir, key, display):
    name, url, state, lang, tabs = STATES[key]
    if url == "LOCAL_SITE":
        url = LOCAL_SITE_URL
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=PROFILE)
    args = [BIN, "--width=1280", "--height=800", "--lang=" + lang,
            "--no-restore", "--profile-dir=" + PROFILE,
            "--hold-seconds=30", "--tabs=%d" % tabs,
            "--state=" + state, "--url=" + url]
    proc = subprocess.Popen(args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    seen_state = False
    deadline = time.time() + 60
    buf = ""
    while time.time() < deadline and not seen_state:
        ready, _, _ = select.select([proc.stdout], [], [], 0.5)
        if ready:
            chunk = os.read(proc.stdout.fileno(), 65536).decode(
                "utf-8", "replace")
            if not chunk:
                break
            buf += chunk
            # VIS-04: لا التقاط قبل ظهور النافذة والحالة معًا.
            if "STATE " in buf and "WINDOW_SHOWN" in buf:
                seen_state = True
    path = os.path.join(out_dir, name)
    # VIS-04: تأكيد محتوى لا توقيت ثابت؛ لقطة بيضاء فارغة
    # (هشاشة العمودية تحت الحمل) تُرفض وتُعاد حتى 4 مرات.
    for attempt in range(4):
        time.sleep(3 + attempt * 3)
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                        "-video_size", "1280x800", "-i", display,
                        "-frames:v", "1", path], env=env, check=False)
        if not blank_shot(path):
            break
        print(name, "blank retry", attempt, flush=True)
    proc.terminate()
    try:
        proc.communicate(timeout=15)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.communicate()
    size = os.path.getsize(path) if os.path.exists(path) else 0
    print(name, size, "state=" + str(seen_state), flush=True)
    return size > 20000 and seen_state


def blank_shot(path):
    """بيضاء فارغة؟ >98% بكسلات شبه بيضاء = لم تُرسم بعد."""
    if not os.path.exists(path) or os.path.getsize(path) < 5000:
        return True
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
         "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    if len(raw) < 1280 * 800 * 3:
        return True
    step = 997 * 3
    samples = [raw[i:i + 3] for i in range(0, len(raw) - 2, step)]
    white = sum(1 for px in samples if px[0] > 240 and px[1] > 240 and px[2] > 240)
    black = sum(1 for px in samples if px[0] < 8 and px[1] < 8 and px[2] < 8)
    return white > 0.98 * len(samples) or black > 0.98 * len(samples)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def source_hashes(here):
    """بصمات كل مصادر shell التي تصنع الثنائي (MERGE-02):
    لا ملفين فقط."""
    out = {}
    shell = os.path.dirname(here)
    import glob as _glob
    _names = sorted(os.path.basename(f) for f in _glob.glob(os.path.join(here, "stage7_*"))
                    if f.endswith((".cc", ".h"))) + ["capture-visual.py"]
    for name in _names:
        path = os.path.join(here, name)
        if os.path.exists(path):
            out["cef-host/" + name] = sha256_file(path)
    # SOAKR-06: كل الكريتات المرتبطة فعليًا وCargo.lock
    # وsandbox_gate.h، لا shell وحده.
    crates = os.path.dirname(shell)
    for crate in sorted(os.listdir(crates)):
        cdir = os.path.join(crates, crate)
        for sub in ("src",):
            src = os.path.join(cdir, sub)
            if not os.path.isdir(src):
                continue
            for root, _dirs, files in os.walk(src):
                for name in sorted(files):
                    if name.endswith(".rs"):
                        path = os.path.join(root, name)
                        out[os.path.relpath(path, crates)] = \
                            sha256_file(path)
        cargo = os.path.join(cdir, "Cargo.toml")
        if os.path.exists(cargo):
            out[crate + "/Cargo.toml"] = sha256_file(cargo)
    lock = os.path.join(os.path.dirname(crates), "Cargo.lock")
    if os.path.exists(lock):
        out["Cargo.lock"] = sha256_file(lock)
    gate = os.path.join(here, "sandbox_gate.h")
    if os.path.exists(gate):
        out["cef-host/sandbox_gate.h"] = sha256_file(gate)
    return out


def main():
    out_dir = sys.argv[1]
    keys = (sys.argv[2].split(",") if len(sys.argv) > 2
            else sorted(STATES))
    # MERGE-02: بلا ثنائي لا بيان أصلًا؛ فشل صريح بدل
    # كتابة بيان ببصمة ملف قديم باقٍ في المجلد.
    if not os.path.exists(BIN):
        print("FAIL binary missing:", BIN, flush=True)
        return 2
    binary_sha = sha256_file(BIN)
    run_start = time.time()
    os.makedirs(out_dir, exist_ok=True)
    fixture()
    # CLOSE-10: معلومات موقع على صفحة محلية سليمة لا
    # خطأ شهادة example.com في بيئة بلا جذور موثوقة.
    global LOCAL_SITE_URL
    class _Site(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            body = ("<!doctype html><title>موقع محلي</title>"
                    "<h1>صفحة موقع محلية سليمة</h1>").encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    _srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), _Site)
    threading.Thread(target=_srv.serve_forever, daemon=True).start()
    LOCAL_SITE_URL = "http://127.0.0.1:%d/" % _srv.server_address[1]
    display = ":%d" % (150 + os.getpid() % 30)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    results = {}
    try:
        for key in keys:
            results[key] = capture(out_dir, key, display)
    finally:
        xvfb.terminate()
    ok = all(results.values())
    # الثنائي لم يتغير أثناء الالتقاط؛ إن تغير فالبيان
    # لا ينسب اللقطات لبصمة واحدة وفشل صريح.
    binary_changed = sha256_file(BIN) != binary_sha
    if binary_changed:
        ok = False
    # VIS-04/CLOSE-11/MERGE-02: بيان صادق لكل لقطة.
    # كل إدخال يحمل بصمة ثنائيه ووقت التقاطه؛ التقاط
    # جزئي لا ينسب لقطات سابقة لثنائي جديد، والتقاط
    # فاشل لا يحدّث إدخاله (يبقى ببصمته القديمة الصريحة
    # مع زمن محاولة فاشلة)، والبصمة العلوية لا تُدّعى
    # إلا إذا اتفقت كل الإدخالات عليها.
    manifest_path = os.path.join(out_dir, "capture-manifest.json")
    manifest = {}
    if os.path.exists(manifest_path):
        try:
            with open(manifest_path) as f:
                manifest = json.load(f)
        except Exception:
            manifest = {}
    here = os.path.dirname(os.path.abspath(__file__))
    manifest.setdefault("shots", {})
    for key in keys:
        name = STATES[key][0]
        path = os.path.join(out_dir, name)
        fresh = (os.path.exists(path)
                 and os.path.getmtime(path) >= run_start - 2)
        if results.get(key) and fresh and not binary_changed:
            manifest["shots"][name] = {
                "sha256": sha256_file(path),
                "bytes": os.path.getsize(path),
                "mtime_unix": int(os.path.getmtime(path)),
                "binary_sha256": binary_sha,
                "captured_unix": int(time.time()),
            }
        else:
            entry = manifest["shots"].setdefault(name, {})
            entry["last_attempt_failed_unix"] = int(time.time())
            entry["last_attempt_binary_sha256"] = binary_sha
    shot_binaries = {e.get("binary_sha256")
                     for e in manifest["shots"].values()
                     if e.get("binary_sha256")}
    unknown = any(not e.get("binary_sha256")
                  for e in manifest["shots"].values())
    manifest.update({
        "binary": BIN,
        "binary_sha256": (next(iter(shot_binaries))
                          if len(shot_binaries) == 1 and not unknown
                          else None),
        "mixed_binary": len(shot_binaries) > 1 or unknown,
        # SOAKR-06: العلوي لا يتجدد عند فشل كامل؛ آخر
        # نجاح فعلي أو القيمة السابقة.
        "captured_unix": (int(time.time()) if any(results.values())
                          else manifest.get("captured_unix")),
        "last_run": {
            "binary_sha256": binary_sha,
            "binary_changed_during_run": binary_changed,
            "keys": keys,
            "ok": {k: bool(v) for k, v in results.items()},
            "started_unix": int(run_start),
            "finished_unix": int(time.time()),
        },
        "source_sha256": source_hashes(here),
    })
    with open(manifest_path, "w") as f:
        json.dump(manifest, f, indent=1)
    print("manifest", manifest["binary_sha256"],
          "mixed=", manifest["mixed_binary"], manifest["captured_unix"])
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
