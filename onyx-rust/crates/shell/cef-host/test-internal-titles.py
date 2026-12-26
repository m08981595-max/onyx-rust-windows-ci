#!/usr/bin/env python3
"""VIS2FR-09: فحص حي لعناوين الصفحات الداخلية الـ33.

تبويب واحد يتنقل فعليًا (actions-after navigate عبر
NavigateActive/LoadIntoTab كما كتابة شريط العنوان) إلى
كل slug داخلي معروف، بالعربية ثم الإنجليزية، ويُشترط
لكل slug: سجل INTERNAL_TAB_TITLE بالعنوان المتوقع
حرفيًا، وتحميل فعلي (LOAD_END)، وخروج نظيف صفر
انهيار. العناوين المتوقعة مرآة جدول InternalTabTitle
في المضيف؛ أي انحراف بينهما يُحمِّر هنا.
CORE-GAPS فحص بصري لا سجلّي فقط: لقطة شريط التبويبات
(y<40 وحده، بلا شريط عنوان) بعد كل تنقّل بـffmpeg
x11grab؛ يُشترط حبر نص داكن في الشريط لكل لقطة وبصمات
شريط مميزة لأغلب العناوين (عنوان لا يُرسم = شريط ثابت
مكرر فيُحمِّر). EXT-TITLE: extensions صفحة تبويب حقيقية كما
brave://extensions في الأصل؛ يُشترط عنوانها ومدخل
المدير الأصلي داخلها (EXTENSIONS_TAB native-entry=1)
وصفر فتح نافذة مدير منفصلة أثناء التنقّل إليها
(EXT_WINDOW show) — قياس سطح حقيقي لا حدث مزيف.
لا OCR متاح محليًا فلا ادعاء قراءة نص
من البكسل؛ الحرفية من السجل والرسم من البكسل.
لا ادعاء توأم/أسرع. البيئة: ONYX_BIN أو ONYX_STAGE7_BIN.
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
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
    for _v in ("ONYX_BIN", "ONYX_STAGE7_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
# IMMRRRRRR-01: النتائج خدش معزول افتراضيًا لا
# فوق ملفات الشجرة/البصمة؛ ONYX_RESULTS_OUT
# الصريح وحده يغيّر الوجهة.
RESULTS = os.environ.get("ONYX_RESULTS_OUT") or os.path.join(
    tempfile.gettempdir(), "onyx-probe-results",
    "internal-titles-results.json")

# (slug, ar, en) — 33 صفحة كما جدول المضيف (WAVE14-UI: apps).
TITLES = [
    ("settings", "الإعدادات", "Settings"),
    ("history", "السجل", "History"),
    ("bookmarks", "الإشارات", "Bookmarks"),
    ("downloads", "التنزيلات", "Downloads"),
    ("extensions", "الإضافات", "Extensions"),
    ("apps", "التطبيقات", "Apps"),
    ("wallet", "المحفظة", "Wallet"),
    ("passwords", "كلمات المرور", "Passwords"),
    ("permissions", "أذونات المواقع", "Site permissions"),
    ("clear-data", "مسح بيانات التصفح", "Clear browsing data"),
    ("reliability", "الاعتمادية والذاكرة", "Reliability & memory"),
    ("import", "الاستيراد", "Import"),
    ("update", "التحديث", "Update"),
    ("accessibility", "إمكانية الوصول", "Accessibility"),
    ("recovery", "الاسترداد", "Recovery"),
    ("reader", "وضع القراءة", "Reader"),
    ("translate", "الترجمة", "Translate"),
    ("news", "الأخبار — ملغاة", "News — cancelled"),
    ("playlist", "قائمة التشغيل", "Playlist"),
    ("leo", "مساعد ONYX", "ONYX assistant"),
    ("sync", "المزامنة — ملغاة", "Sync — cancelled"),
    ("tor", "حالة Tor", "Tor status"),
    ("rewards", "المكافآت", "Rewards"),
    ("services", "الخدمات", "Services"),
    ("search", "البحث", "Search"),
    ("talk", "المكالمات", "Talk"),
    ("account", "الحساب", "Account"),
    ("host-surfaces", "أسطح المضيف", "Host surfaces"),
    ("version", "الإصدار والمحرك", "Version & engine"),
    ("shortcuts", "الاختصارات", "Shortcuts"),
    ("newtab", "تبويب جديد", "New tab"),
    ("customize", "تخصيص", "Customize"),
    ("vpn", "VPN — ملغى", "VPN — cancelled"),
]
assert len(TITLES) == 33


def run_lang(display, lang):
    profile = "/tmp/onyx-internal-titles-%s-%d" % (lang, os.getpid())
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=%s\n" % lang)
    # تنقّل كل 6 ثوانٍ بدءًا من 4ث؛ إغلاق بعد آخر تنقّل
    # +30ث حتى تكتمل التحميلات تحت حمل مشترك. اللقطة
    # حدثية لا جدارية: بعد سجل عنوان slug نفسه وانتظار
    # الرسم، لأن جدولة ثابتة التقطت إطارًا أسود/عنوانًا
    # سابقًا تحت الحمل رغم صحة العناوين وLOAD_END.
    actions = []
    for i, (slug, _, _) in enumerate(TITLES):
        actions.append("--actions-after=%d|navigate|onyx://%s"
                       % (4 + 6 * i, slug))
    hold = 4 + 6 * len(TITLES) + 30
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800",
         "--profile-dir=" + profile, "--lang=" + lang,
         "--hold-seconds=%d" % hold, "--no-restore",
         "--url=onyx://newtab"] + actions,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    lines = []
    title_events = {}

    def reader():
        for line in proc.stdout:
            line = line.rstrip()
            lines.append(line)
            m = re.search(r"INTERNAL_TAB_TITLE page=(\S+) title=", line)
            if m:
                title_events.setdefault(m.group(1), time.time())

    reader_thread = threading.Thread(target=reader, daemon=True)
    reader_thread.start()
    # CORE-GAPS: لقطات شريط تبويبات بصرية لكل عنوان.
    visual = []

    def shooter():
        from PIL import Image
        t_start = time.time()
        prev_digest = None
        for i, (slug, _, _) in enumerate(TITLES):
            nav_at = t_start + 4 + 6 * i
            # انتظر حدث عنوان هذا slug بعينه (لا توقيتًا
            # جداريًا)، بمهلة قبل التنقّل التالي؛ غيابه
            # يبقى فشلًا في فحص العناوين نفسه.
            event_deadline = nav_at + 5.0
            while slug not in title_events and time.time() < event_deadline:
                time.sleep(0.1)
            # مهلة رسم بعد الحدث، ثم إعادة التقاط فقط إن
            # كان الشريط أسود/فارغًا أو نسخة السابق (رسم
            # لم يصل بعد)؛ العتبات نفسها بلا تخفيف، وآخر
            # لقطة قبل التنقّل التالي هي المسجلة.
            shot_deadline = nav_at + 5.6
            first_shot_at = min(shot_deadline,
                                time.time() + 1.2)
            if first_shot_at > time.time():
                time.sleep(first_shot_at - time.time())
            shot = "/tmp/onyx-titles-%s-%d-%d.png" % (lang, os.getpid(), i)
            ink, digest = 0, "error:no-shot"
            while True:
                try:
                    subprocess.run(
                        ["ffmpeg", "-y", "-loglevel", "error", "-f",
                         "x11grab", "-video_size", "1280x800", "-i",
                         display, "-frames:v", "1", shot],
                        env=env, timeout=8, check=False)
                    with Image.open(shot) as im:
                        strip = im.convert("RGB").crop((0, 0, 1280, 40))
                    ink = sum(1 for px in strip.getdata()
                              if px[0] < 90 and px[1] < 90 and px[2] < 90)
                    digest = hashlib.sha256(
                        strip.tobytes()).hexdigest()[:16]
                except Exception as e:  # لقطة فاشلة تُحمِّر لا تُخفى
                    ink, digest = 0, "error:%s" % e
                finally:
                    try:
                        os.remove(shot)
                    except OSError:
                        pass
                settled = 20 < ink < 5000 and digest != prev_digest
                if settled or time.time() >= shot_deadline:
                    break
                time.sleep(0.7)
            visual.append({"slug": slug, "ink": ink,
                           "strip_sha": digest})
            prev_digest = digest

    threading.Thread(target=shooter, daemon=True).start()
    deadline = time.time() + hold + 90
    while proc.poll() is None and time.time() < deadline:
        time.sleep(1)
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except Exception:
            proc.kill()
    # EXT-TITLE: قارئ stdout قد يتأخر عن poll عند
    # الخروج فيضيع سطر EXIT clean الأخير رغم exit=0
    # (مقاس 8/2)؛ انضمامه حتى EOF قبل أي حكم،
    # والتأكيد نفسه بلا تخفيف.
    reader_thread.join(timeout=15)
    seen = {}
    for line in lines:
        m = re.search(r"INTERNAL_TAB_TITLE page=(\S+) title=(.*)$", line)
        if m:
            seen.setdefault(m.group(1), []).append(m.group(2))
    idx = 1 if lang == "ar" else 2
    wrong = {slug: seen.get(slug) for slug, *_ in TITLES
             if row_title(slug, idx) not in seen.get(slug, [])}
    out = "\n".join(lines)
    result = {
        "lang": lang, "exit_code": proc.returncode,
        "clean_exit": "EXIT clean" in out,
        "crash_markers": sum(out.count(m) for m in
                             ("SIGSEGV", "SIGABRT", "FATAL",
                              "Check failed")),
        "load_end": out.count("LOAD_END"),
        "ext_window_show": out.count("EXT_WINDOW show"),
        "extensions_tab_entry": out.count(
            "EXTENSIONS_TAB native-entry=1 lang=" + lang),
        "load_end_lines": [l for l in lines if "LOAD_END" in l],
        "titles_seen": {k: sorted(set(v)) for k, v in seen.items()},
        "wrong_or_missing": wrong,
        "loadavg1": round(os.getloadavg()[0], 2),
        "visual": visual,
        "visual_ink_ok": sum(1 for v in visual if 20 < v["ink"] < 5000),
        "visual_distinct_strips": len({v["strip_sha"] for v in visual}),
    }
    print(json.dumps(result, ensure_ascii=False), flush=True)
    return result


def row_title(slug, idx):
    for row in TITLES:
        if row[0] == slug:
            return row[idx]
    raise KeyError(slug)


def main():
    display = ":%d" % (90 + (os.getpid() % 60))
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    runs = []
    try:
        for lang in ("ar", "en"):
            runs.append(run_lang(display, lang))
    finally:
        xvfb.terminate()
    checks = []

    def check(name, ok, detail=""):
        checks.append({"name": name, "ok": bool(ok), "detail": detail})
        print("%s %s %s" % ("PASS" if ok else "FAIL", name, detail))

    for run in runs:
        check("33 internal titles live (%s)" % run["lang"],
              not run["wrong_or_missing"],
              str(run["wrong_or_missing"]))
        check("internal pages loaded (%s)" % run["lang"],
              run["load_end"] >= 34, str(run["load_end"]))
        # بصري: حبر عنوان في الشريط لكل لقطة تقريبًا
        # وبصمات مميزة لأغلب العناوين؛ شريط ثابت (عنوان
        # لا يُرسم) يعطي بصمة واحدة وحبرًا ثابتًا فيفشل.
        check("tab strip title ink visual (%s)" % run["lang"],
              run["visual_ink_ok"] >= 31
              and run["visual_distinct_strips"] >= 29,
              "ink_ok=%d distinct=%d visual=%s"
              % (run["visual_ink_ok"], run["visual_distinct_strips"],
                 [(v["slug"], v["ink"]) for v in run["visual"]
                  if v["ink"] <= 20]))
        check("extensions tab surface, native entry, no "
              "separate manager window (%s)" % run["lang"],
              run["extensions_tab_entry"] >= 1
              and run["ext_window_show"] == 0,
              "entry=%d ext_window_show=%d"
              % (run["extensions_tab_entry"],
                 run["ext_window_show"]))
        check("clean exit no crash (%s)" % run["lang"],
              run["clean_exit"] and run["crash_markers"] == 0
              and run["exit_code"] == 0,
              str((run["exit_code"], run["crash_markers"])))
    os.makedirs(os.path.dirname(os.path.abspath(RESULTS)),
                exist_ok=True)
    with open(RESULTS, "w") as f:
        json.dump({"bin": BIN, "runs": runs, "checks": checks}, f,
                  ensure_ascii=False, indent=1)
    failed = [c for c in checks if not c["ok"]]
    print("INTERNAL_TITLES %d PASS / %d FAIL -> %s"
          % (len(checks) - len(failed), len(failed), RESULTS))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
