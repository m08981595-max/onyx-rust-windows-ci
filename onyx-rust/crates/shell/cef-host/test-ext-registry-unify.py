#!/usr/bin/env python3
"""CORE-EXT-REGISTRY-UNIFY: مجسات حية صغيرة لتوحيد سجلّي الإضافات.

سيناريوهات على ثنائي واحد وبروفايلات مؤقتة محلية فقط،
بلا شبكة حقيقية (خادم loopback + وكيل CONNECT محاكاة
لقياس الخارجي كما سلسلة webstore):
1. ترحيل: extensions.txt يدوي (unpacked MV3) + CRX
   مفكوك -> إقلاع واحد يرحّلهما لسجل Chromium قبل CEF،
   صفحة onyx://extensions تعرضهما أصليتين بحالتهما،
   وحقن المحتوى الأصلي مرة واحدة بالضبط (عدّاد خادم)،
   وextensions.txt يفرغ.
2. ازدواج مزروع: إدخال يدوي مكرر فوق أصلية مسجلة لا
   يُحقن ثانية ولا يظهر بطاقة ثانية، ويُحذف عند الإقلاع.
3. تعطيل/إزالة من التبويب: native-disable يُطابَق
   ويُطبَّق عند الإقلاع التالي (لا حقن)، وnative-remove
   يحذف التسجيل والملفات.
4. تثبيت MV3 محلي من صفحة التبويب (action=install)
   يظهر يدويًا جاهز ترحيل، وبعد إعادة تشغيل أصليًا
   ويحقن مرة واحدة.
5. خاصة: لا اسم إضافة عادية في صفحة extensions ولا
   كتابة في بروفايل العادية (بصمة شجرة قبل/بعد عدا
   ما يكتبه إقلاع الخاصة نفسه في مجلدها المؤقت).
6. S23-01: صفحة ويب محلية تحاول تنقّل onyx:// فعل
   إزالة أصلية فتُحظر ولا طابور يُكتب.
7. EXTU-01/04: يدوي بمفتاح أصلية مسجلة بمسار آخر
   لا يُحقن وبطاقته المحظورة ظاهرة، وأسطر مشوّهة/
   محظورة تبقى حرفيًا بعد فعل يدوي.
8. EXTU-02: نسخة ثانية على بروفايل شغال تخرج بلا
   لمس الطابور/Preferences، والفعل يُطبَّق بعد خروج
   الأولى.
9. EXTU-03/05: مكوّن location=5 لا يُدهس؛ شكل
   Preferences جزئي بلا كتابة ترحيل/طابور.
10. EXTU-06: وجهة CRX جزئية محظورة في المعاينة
    وapps، ويتيم+يدوي يُسجَّل ومكرر مفتاح ثانٍ
    محظور باقٍ، حقن مرة واحدة.
11-17. EXTUR-01..07: إزالة أصلية تحفظ ملفات يدوي
    محظور، رفض تثبيت prefs-unreadable بلا كتابة،
    مفتاح manifest أصلية مخالف، مكرر تخطيط بلا
    مفتاح، CRLF حرفيًا، مالك SingletonLock بمسار
    كامل، ويتيم+يدوي بلا مفتاح بطاقة/عدّ واحد.
18-24. EXTURR-01..07: مفتاح Secure مخالف، قائم
    RegisterDisk بلا مفتاح يحجب مكرره، CRX موقّع A
    بمفتاح B، سطر غير UTF-8 حرفي upsert/طابور،
    TogglePinned حرفي بنقر لغز حي، مالك
    SingletonLock بصيغة مكافئة، ويتيم+يدوي غير
    قابل للتصنيف بطاقة/عدّ واحد بثلاث صوره.
25-28. EXTURRR-01..02: يتيم قرصي B يحجز تثبيت
    unpacked وCRX موقّع A بمفتاح B وتحميل يدوي
    بمسار آخر وبطاقة/عدّ واحد (وSecure بمفتاح B
    مع يتيم B ويدوي B)، ونهاية سطر غالبة بالأغلبية
    فعلًا (3 LF + CRLF واحد يلحق LF upsert وpin).
29-33. EXTURRRR-01: يتيم قرصي B غير قابل للتصنيف
    (manifest فاسد/مفقود، مسار إصداره ملف، مجلد
    معرّفه ملف) بطاقة محظورة واحدة ويحجز CRX
    موقّع A بمفتاح B، ويدوي بمفتاح B فوق فاسد
    محظور معاينةً بلا حقن وبطاقة/عدّ واحد.
34-39. EXTURRRRR-01..03: جذر Extensions ملف يرفض
    CRX موقّع A بمفتاح B معلنًا بلا فك وunpacked
    يُثبَّت ويُرحَّل location=4، ورابط لملف مع
    يدوي تخطيط CRX محظور copy-failed، ويدوي
    محظور فوق يتيم فاسد بلا مفتاح/بإصدار غير
    صالح/مع Preferences فاسدة معطّل بلا حقن
    وبطاقة/عدّ واحد، ويتيم فاسد تحت Preferences
    فاسدة بطاقة/عدّ واحد والتثبيتان مرفوضان.
40-43. EXTURRRRRR-01..02: تثبيت مجلد تخطيط CRX
    عند جذر ملف بشرطة أخيرة/مقطع `.`/رابط وسيط
    مرفوض معلنًا كما الصريح بلا سطر، ومزروع
    بصياغة مكافئة copy-failed معاينةً وإقلاعًا؛
    ويدوي تخطيط B بمفتاح C فوق مكوّن location=5
    ‏B بلا قرصي يُعرض قبل إعادة التشغيل Ready
    معطّلًا بلا حقن، وبعدها يُرحَّل C location=1
    ويُحقن مرة.
44-46. CORE-EXT-PIN-POPUP: pin من الصفحة يزامن تفضيل
    Chromium ويبقى بعد إعادة التشغيل وينعكس زرعه
    الأصلي، وفقاعة popup overlay بمحتوى الإضافة تُغلق
    بنقر خارجي وEscape، وخاصة بلا pin/popup.
47-55. PINP-01..06: decoy pinned_extensions قبل/بعد/
    داخل كائنات لا يقلب اتجاه تبديل puzzle، applied
    التاريخي لا يغلب أصليًا أحدث باتجاهين والمعلقة
    تُطبق، فساد Secure عند الخروج بلا كتابة/حذف،
    خردة قائمة التفضيل محفوظة والمكرر مزال وlegacy
    غير المؤهل باقٍ معلن، scrim يتبع تكبير/تصغير
    النافذة، puzzle يفتح popup غير المثبّتة، يمين
    الأيقونة قائمة سياق (فك/إدارة/إزالة بتأكيد)،
    بلا popup بلا مدير صامت، وإغلاق الفقاعة بتبديل
    التبويب وإلغاء التفعيل حيًا.
65-67. PINPRRR-01/02: تعارض Preferences/Secure
   اتجاه تبديل واحد تبويبًا وpuzzle، وSecure غير
   مقروء مع legacy سطحه من Preferences، ويتيم
   legacy يُنظَّف معلنًا ولا يعود عند إعادة تثبيته
   وذو الحضور/المعطلة المسجلة لا يُنظَّفان خطأ.
68-70. PINPRRRR-01..03: حلقة Secure يرفضها التبويب
   وpuzzle معًا بإشعار مرئي وبلا نية تبقى، وحضور
   legacy الفاسد يُنظَّف invalid-presence وبطاقة
   شجرة يدوية واحدة والصالح وحده يعود، وسطح عكسي
   مرئي وبوابة applied تسقط نية غير المؤهل حية.
71-74. PINPRRRRR-01/02: pending رابط صالح إلى
   Preferences منتصف الجلسة فكّه puzzle بلا فساد
   ولا ضياع نية، وPreferences رابط إلى ملف آخر
   عند الإقلاع وpending hardlink إلى legacy
   وpending رابط إلى ملف آخر تبويبًا بلا فساد
   هدف (Secure يعيد Chromium كتابته بحمايته
   أثناء الجلسة فحرفيته وحدوية لا حية)، وإشعار
   رفض سياق غير المؤهل باسم الإضافة لا معرّفها.
79-85. CORE-EXT-IMMEDIATE-ACTIONS: تعطيل/تفعيل/إزالة
   فورية تبويبًا وسياقًا وpuzzle، popup/options/pin،
   إلغاء/تأكيد حوار أصلي، خاص/S23، طابور قديم.
75-78. PINPRRRRRR-01: حد مالك 0600 حيًا؛ pending
   وlegacy رابطان إلى هدفين بصلاحيات
   0044/0004 و0000/0200 و0400/0644 و0600/0640،
   تثبيت تبويب يمضي والنية تُطبق والمجسَّدان
   mode|0600 والهدفان حرفيان (عملية المجس root
   فالبتّات حية والقراءة كمالك nobody وحدوية/
   مجس خاص).
لقطات 1280x800 في ext-registry-shots/. لا ادعاء توأم/
صفر طلبات: الخارجي المسجل يُطبع كما هو، وclients2/
gvt1 صفر شرط.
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
SHOTS = os.path.join(HERE, "ext-registry-shots")
# ONYX_PROBE_BASE: نقل بروفايلات المجس عن /tmp عند
# امتلائه (tmpfs صغير؛ انهارت جولة PINPRRR بامتلائه).
BASE = os.environ.get("ONYX_PROBE_BASE",
                      "/tmp/onyx-ext-unify-probe")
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


def launch_bg(profile, display, proxy_port, url="onyx://newtab",
              hold=24, actions=(), shots=()):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
               ONYX_PROXY_SERVER="http://127.0.0.1:%d" % proxy_port)
    cmd = [BIN, "--width=1280", "--height=800",
           "--profile-dir=" + profile, "--lang=en",
           "--hold-seconds=%d" % hold, "--no-restore",
           "--url=" + url] + list(actions)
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
    if shots:
        def snapper():
            t0 = time.time()
            for at, name in sorted(shots):
                wait = t0 + at - time.time()
                if wait > 0:
                    time.sleep(wait)
                shot(display, name)
        threading.Thread(target=snapper, daemon=True).start()
    return proc, lines, t


def finish_bg(proc, lines, t, hold=24):
    try:
        proc.wait(timeout=hold + 60)
    except subprocess.TimeoutExpired:
        proc.terminate()
        proc.wait(timeout=15)
    t.join(timeout=10)
    with LOCK:
        hits = list(HITS)
        connects = list(CONNECTS)
    return proc.returncode, "\n".join(lines), hits, connects


def seed_profile(name):
    prof = os.path.join(BASE, name)
    os.makedirs(prof)
    open(os.path.join(prof, "profile.txt"), "w").write(
        "version=1\nlanguage=en\n")
    return prof


def write_ext(path, name, version="1.0", hit="/ext-hit", key=None):
    os.makedirs(path, exist_ok=True)
    manifest = {
        "manifest_version": 3, "name": name, "version": version,
        "description": "unify probe",
        "background": {"service_worker": "bg.js"},
        "content_scripts": [{
            "matches": ["http://127.0.0.1/*"], "js": ["content.js"],
            "run_at": "document_idle"}],
    }
    if key:
        manifest["key"] = key
    text = json.dumps(manifest)
    open(os.path.join(path, "manifest.json"), "w").write(text)
    open(os.path.join(path, "content.js"), "w").write(
        "fetch('%s').catch(()=>{});" % hit)
    open(os.path.join(path, "bg.js"), "w").write("void 0;")
    return hashlib.sha256(text.encode()).hexdigest()


def write_popup_ext(path, name, key, port):
    os.makedirs(path, exist_ok=True)
    manifest = {
        "manifest_version": 3, "name": name, "version": "1.0",
        "description": "pin popup probe", "key": key,
        "action": {"default_popup": "popup.html",
                   "default_title": name},
        "host_permissions": ["http://127.0.0.1/*"],
        "background": {"service_worker": "bg.js"},
    }
    open(os.path.join(path, "manifest.json"), "w").write(
        json.dumps(manifest))
    open(os.path.join(path, "popup.html"), "w").write(
        "<html><head><title>Pin Popup</title></head>"
        "<body style='font-family:sans-serif;background:#123456;"
        "color:#fff'><h1>ONYX POPUP CONTENT</h1>"
        "<p>extension popup bubble</p>"
        "<script src='popup.js'></script></body></html>")
    open(os.path.join(path, "popup.js"), "w").write(
        "fetch('http://127.0.0.1:%d/popup-hit').catch(()=>{});"
        "document.body.dataset.chromeApi="
        "(typeof chrome!=='undefined'&&chrome.runtime&&"
        "chrome.runtime.id)?'yes':'no';" % port)
    open(os.path.join(path, "bg.js"), "w").write("void 0;")


def prefs_settings(profile):
    path = os.path.join(profile, "Default", "Preferences")
    if not os.path.exists(path):
        return {}, {}
    d = json.load(open(path))
    ext = d.get("extensions", {})
    return ext.get("settings", {}), ext.get("ui", {})


def make_crx_signed_a_key_b(path, key):
    """CRX3 موقّع a*32 وmanifestه بمفتاح معرّفه B."""
    import zipfile as _zf
    manifest = {
        "manifest_version": 3, "name": "CRX Signed A Key B",
        "version": "1.0", "key": key,
        "content_scripts": [{
            "matches": ["http://127.0.0.1/*"], "js": ["content.js"],
            "run_at": "document_idle"}],
    }
    zip_path = path + ".zip"
    with _zf.ZipFile(zip_path, "w") as z:
        z.writestr("manifest.json", json.dumps(manifest))
        z.writestr("content.js", "fetch('/hit-crx-key-b').catch(()=>{});")
    signed = bytes([0x0a, 16]) + bytes(16)
    header = bytes([0x82, 0xf1, 0x04, len(signed)]) + signed
    with open(path, "wb") as f:
        f.write(b"Cr24")
        f.write((3).to_bytes(4, "little"))
        f.write(len(header).to_bytes(4, "little"))
        f.write(header)
        f.write(open(zip_path, "rb").read())
    os.remove(zip_path)
    return path


def tree_hashes(profile):
    out = {}
    for base, _dirs, names in os.walk(profile):
        for name in names:
            p = os.path.join(base, name)
            rel = os.path.relpath(p, profile)
            out[rel] = hashlib.sha256(open(p, "rb").read()).hexdigest()
    return out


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


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    digest = hashlib.sha256(open(BIN, "rb").read()).hexdigest()
    print("BIN", BIN, "sha256", digest, flush=True)
    os.makedirs(SHOTS, exist_ok=True)
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = srv.server_address[1]
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    proxy = ConnectProxy()
    proxy.start()
    # ضابط موجب للوكيل.
    with socket.create_connection(("127.0.0.1", proxy.port),
                                  timeout=5) as s:
        s.sendall(b"CONNECT selftest.example:443 HTTP/1.1\r\n"
                  b"Host: selftest.example\r\n\r\n")
        reply = s.recv(200)
    check("proxy positive control", b"502" in reply, reply[:60])
    with LOCK:
        CONNECTS.clear()
    display, xvfb = start_xvfb()
    page = "http://127.0.0.1:%d/" % port
    try:
        # --- 1: ترحيل يدوي + CRX عند إقلاع واحد ---
        prof = os.path.join(BASE, "profile1")
        os.makedirs(prof)
        open(os.path.join(prof, "profile.txt"), "w").write(
            "version=1\nlanguage=en\n")
        ext_dir = os.path.join(BASE, "unpacked-mv3")
        h1 = write_ext(ext_dir, "Unify Unpacked MV3", "1.2",
                       "/ext-hit-unpacked")
        # CRX حقيقي الشكل: مفتاح RSA في manifest ومعرّف
        # مشتق منه (بلا مفتاح لا يحمّل Chromium الداخلية
        # أصلًا، فيُحظر الترحيل معلنًا في الكود).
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
        crx_dir = os.path.join(prof, "extensions", crx_id, "3.0")
        h2 = write_ext(crx_dir, "Unify CRX MV3", "3.0",
                       "/ext-hit-crx", key=crx_key)
        open(os.path.join(prof, "extensions.txt"), "w").write(
            "%s\t1\t%s\n%s\t1\t%s\n" % (ext_dir, h1, crx_dir, h2))
        rc, out, hits, connects = launch(
            prof, display, proxy.port, url=page, hold=16,
            actions=["--actions-after=7|navigate|onyx://extensions",
                     "--actions-after=9|scroll|1400"],
            shots=[(11, "01-extensions-tab-migrated.png")])
        clean_run("migrate", rc, out, connects)
        check("migrate: EXT_REGISTRY migrated=2",
              "EXT_REGISTRY migrated=2" in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("migrate: native injection exactly once each",
              hits.count("/ext-hit-unpacked") == 1
              and hits.count("/ext-hit-crx") == 1, hits)
        check("migrate: extensions.txt emptied",
              open(os.path.join(prof, "extensions.txt")).read() == "")
        settings, ui = prefs_settings(prof)
        locs = sorted(s.get("location") for s in settings.values()
                      if s.get("location") in (1, 4))
        check("migrate: prefs locations 1+4, dev mode on",
              locs == [1, 4] and ui.get("developer_mode") is True,
              (locs, ui))
        check("migrate: tab title Extensions + native entry",
              "INTERNAL_TAB_TITLE page=extensions title=Extensions" in out
              and "EXTENSIONS_TAB native-entry=1" in out)
        check("migrate: old CRX dir removed, Default copy present",
              not os.path.exists(os.path.join(prof, "extensions", crx_id))
              and os.path.isfile(os.path.join(
                  prof, "Default", "Extensions", crx_id,
                  "3.0_0", "manifest.json")))

        # --- 2: ازدواج مزروع فوق أصلية ---
        unpacked_id = [i for i, s in settings.items()
                       if s.get("location") == 4][0]
        open(os.path.join(prof, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (ext_dir, h1))
        rc, out, hits, connects = launch(
            prof, display, proxy.port, url=page, hold=13,
            actions=["--actions-after=7|navigate|onyx://extensions"],
            shots=[(10, "02-extensions-tab-dedup.png")])
        clean_run("dedup", rc, out, connects)
        check("dedup: injection still exactly once",
              hits.count("/ext-hit-unpacked") == 1, hits)
        check("dedup: duplicate manual removed at startup",
              "deduped=1" in out
              and open(os.path.join(prof, "extensions.txt")).read() == "")

        # --- 3: تعطيل/تفعيل/إزالة فورية من التبويب ---
        disable_url = ("onyx://extensions?action=native-disable&id="
                       + unpacked_id)
        rc, out, hits, connects = launch(
            prof, display, proxy.port, url=page,
            hold=20,
            actions=["--actions-after=8|navigate|" + disable_url,
                     "--actions-after=12|navigate|" + page + "?after-disable",
                     "--actions-after=15|navigate|onyx://extensions",
                     "--actions-after=16|scroll|1400"],
            shots=[(18, "03-extensions-tab-immediate-disable.png")])
        clean_run("immediate-disable", rc, out, connects)
        check("immediate-disable: requested, result ok, no pending",
              "EXTENSION_NATIVE_DISABLE_REQUESTED" in out
              and "EXT_IMMEDIATE_RESULT" in out and "ok=1" in out
              and not os.path.exists(os.path.join(
                  prof, "extensions-pending.txt")),
              [l for l in out.splitlines() if "EXT_IMMEDIATE" in l][:4])
        check("immediate-disable: new page no injection, other ext runs",
              hits.count("/ext-hit-unpacked") == 1
              and hits.count("/ext-hit-crx") == 2, hits)
        settings, _ui = prefs_settings(prof)
        check("immediate-disable: prefs disable_reasons=[1] at exit",
              settings[unpacked_id].get("disable_reasons") == [1],
              settings[unpacked_id].get("disable_reasons"))
        enable_url = ("onyx://extensions?action=native-enable&id="
                      + unpacked_id)
        rc, out, hits, connects = launch(
            prof, display, proxy.port, url=page,
            hold=18,
            actions=["--actions-after=8|navigate|" + enable_url,
                     "--actions-after=12|navigate|" + page + "?after-enable",
                     "--actions-after=15|navigate|onyx://extensions"],
            shots=[(16, "04-extensions-tab-immediate-enable.png")])
        clean_run("immediate-enable", rc, out, connects)
        check("immediate-enable: result ok, injection back on new page",
              "EXTENSION_NATIVE_ENABLE_REQUESTED" in out
              and "EXT_IMMEDIATE_RESULT" in out and "ok=1" in out
              and hits.count("/ext-hit-unpacked") == 1
              and not os.path.exists(os.path.join(
                  prof, "extensions-pending.txt")), hits)
        settings, _ui = prefs_settings(prof)
        check("immediate-enable: disable_reasons gone at exit",
              not settings[unpacked_id].get("disable_reasons"),
              settings[unpacked_id].get("disable_reasons"))
        remove_url = ("onyx://extensions?action=native-remove&id="
                      + crx_id + "&confirm=1")
        rc, out, hits, connects = launch(
            prof, display, proxy.port, url="onyx://extensions",
            hold=20,
            actions=["--actions-after=7|navigate|" + remove_url,
                     "--actions-after=15|scroll|1400"],
            clicks=[(12, (790, 132))],
            shots=[(10, "05-extensions-tab-remove-dialog.png"),
                   (17, "05b-extensions-tab-immediate-removed.png")])
        clean_run("immediate-remove", rc, out, connects)
        settings, _ui = prefs_settings(prof)
        check("immediate-remove: native dialog confirm, registry+disk gone",
              "EXTENSION_NATIVE_REMOVE_REQUESTED" in out
              and "EXT_IMMEDIATE_RESULT" in out and "ok=1" in out
              and "detail=removed" in out
              and settings.get(crx_id) in (None, {})
              and not os.path.exists(os.path.join(
                  prof, "Default", "Extensions", crx_id))
              and not os.path.exists(os.path.join(
                  prof, "extensions-pending.txt")),
              [l for l in out.splitlines() if "EXT_IMMEDIATE" in l][:4])
        rc, out, hits, connects = launch(
            prof, display, proxy.port, url="onyx://extensions",
            hold=13, actions=["--actions-after=6|scroll|1400"],
            shots=[(9, "05c-extensions-tab-remove-restart.png")])
        clean_run("immediate-remove-restart", rc, out, connects)
        settings, _ui = prefs_settings(prof)
        check("immediate-remove-restart: still gone, no queue applied",
              settings.get(crx_id) in (None, {})
              and "pending_applied=0" in out, list(settings))

        # --- 4: تثبيت MV3 محلي من صفحة التبويب ---
        prof2 = os.path.join(BASE, "profile2")
        os.makedirs(prof2)
        open(os.path.join(prof2, "profile.txt"), "w").write(
            "version=1\nlanguage=en\n")
        ext2 = os.path.join(BASE, "tab-install-mv3")
        write_ext(ext2, "Tab Install MV3", "1.0", "/ext-hit-tab")
        install_url = ("onyx://extensions?action=install&confirm=1&path="
                       + urllib.parse.quote(ext2, safe=""))
        rc, out, hits, connects = launch(
            prof2, display, proxy.port, url="onyx://extensions",
            hold=13,
            actions=["--actions-after=6|navigate|" + install_url,
                     "--actions-after=8|scroll|1400"],
            shots=[(10, "06-extensions-tab-install-manual.png")])
        clean_run("tab-install", rc, out, connects)
        check("tab-install: manual entry recorded",
              "EXTENSION_INSTALLED" in out
              and ext2 in open(os.path.join(
                  prof2, "extensions.txt")).read())
        rc, out, hits, connects = launch(
            prof2, display, proxy.port, url=page, hold=15,
            actions=["--actions-after=7|navigate|onyx://extensions",
                     "--actions-after=9|scroll|1400"],
            shots=[(11, "07-extensions-tab-install-native.png")])
        clean_run("tab-install-migrated", rc, out, connects)
        check("tab-install: migrated native, injection once",
              "EXT_REGISTRY migrated=1" in out
              and hits.count("/ext-hit-tab") == 1, hits)

        # --- 5: خاصة بلا تسريب ولا كتابة عادية ---
        before = tree_hashes(prof2)
        rc, out, hits, connects = launch(
            prof2, display, proxy.port, url="onyx://extensions",
            hold=11, private=True,
            shots=[(8, "08-extensions-private.png")])
        clean_run("private", rc, out, connects)
        after = tree_hashes(prof2)
        changed = sorted(k for k in set(before) | set(after)
                         if before.get(k) != after.get(k))
        check("private: normal profile tree unchanged",
              not changed, changed[:8])
        check("private: no native entry, no injection",
              "EXTENSIONS_TAB native-entry=1" not in out
              and hits.count("/ext-hit-tab") == 0, hits)

        # --- 6: S23-01 هجوم ويب على فعل داخلي ---
        rc, out, hits, connects = launch(
            prof2, display, proxy.port,
            url="http://127.0.0.1:%d/attack" % port, hold=12,
            shots=[(9, "09-s23-attack-blocked.png")])
        clean_run("s23", rc, out, connects)
        check("s23: INTERNAL_BLOCKED_FROM_WEB, no pending written",
              "INTERNAL_BLOCKED_FROM_WEB" in out
              and not os.path.exists(os.path.join(
                  prof2, "extensions-pending.txt")),
              [l for l in out.splitlines()
               if "INTERNAL_BLOCKED" in l][:2])
        # --- 7: EXTU-01 تصادم مفتاح + EXTU-04 حفظ حرفي ---
        prof3 = seed_profile("profile3-extu01")
        crx3_dir = os.path.join(prof3, "extensions", crx_id, "1.0")
        h3 = write_ext(crx3_dir, "EXTU Native Key", "1.0",
                       "/hit-native-key", key=crx_key)
        open(os.path.join(prof3, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (crx3_dir, h3))
        rc, out, hits, connects = launch(
            prof3, display, proxy.port, url=page, hold=12)
        clean_run("extu01-migrate", rc, out, connects)
        manual_copy = os.path.join(BASE, "manual-key-copy")
        hm = write_ext(manual_copy, "EXTU Manual Copy", "1.0",
                       "/hit-manual-key", key=crx_key)
        missing_dir = os.path.join(BASE, "gone-ext")
        open(os.path.join(prof3, "extensions.txt"), "w").write(
            "malformed-line\n%s\t1\t%s\n%s\t1\t\n"
            % (manual_copy, hm, missing_dir))
        disable_line = ("onyx://extensions?action=disable&id="
                        + crx_id + "&line=1")
        rc, out, hits, connects = launch(
            prof3, display, proxy.port, url=page, hold=15,
            actions=["--actions-after=7|navigate|onyx://extensions",
                     "--actions-after=8|scroll|1400",
                     "--actions-after=12|navigate|" + disable_line],
            shots=[(10, "10-extu01-collision-blocked.png")])
        clean_run("extu01-collision", rc, out, connects)
        check("extu01: native once, manual key copy zero",
              hits.count("/hit-native-key") == 1
              and hits.count("/hit-manual-key") == 0, hits)
        check("extu01: blocked id-collision-native announced",
              "blocked id=%s reason=id-collision-native" % crx_id in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        kept3 = open(os.path.join(prof3, "extensions.txt")).read()
        check("extu04: malformed/blocked lines preserved verbatim",
              kept3.startswith("malformed-line\n")
              and ("%s\t0\t%s\n" % (manual_copy, hm)) in kept3
              and ("%s\t1\t\n" % missing_dir) in kept3, kept3)

        # --- 8: EXTU-02 نسخة ثانية بلا لمس ---
        settings2, _ui2 = prefs_settings(prof2)
        tab_id = [i for i, s_ in settings2.items()
                  if s_.get("location") == 4][0]
        proc, lines, reader_t = launch_bg(
            prof2, display, proxy.port, url=page, hold=24)
        time.sleep(9)
        check("extu02: first instance running",
              proc.poll() is None, proc.poll())
        open(os.path.join(prof2, "extensions-pending.txt"), "w").write(
            "disable\t%s\t1\n" % tab_id)
        rc2, out2, _hits2, connects2 = launch(
            prof2, display, proxy.port, url=page, hold=5)
        check("extu02: second exits profile-in-use, no registry work",
              rc2 == 1 and "PROFILE_IN_USE" in out2
              and "pending_applied=1" not in out2
              and "Check failed" not in out2 and "FATAL" not in out2,
              (rc2, [l for l in out2.splitlines()
                     if "PROFILE" in l or "EXT_REGISTRY" in l][:4]))
        check("extu02: clients2/gvt1 zero (second)",
              not [c for c in connects2
                   if "clients2" in c or "gvt1" in c], connects2[:3])
        settings2, _ui2 = prefs_settings(prof2)
        check("extu02: pending intact, prefs untouched by second",
              os.path.isfile(os.path.join(
                  prof2, "extensions-pending.txt"))
              and settings2[tab_id].get("disable_reasons") is None,
              settings2[tab_id].get("disable_reasons"))
        rc, out, hits, connects = finish_bg(proc, lines, reader_t, 24)
        clean_run("extu02-first", rc, out, connects)
        rc, out, hits, connects = launch(
            prof2, display, proxy.port, url=page, hold=12)
        clean_run("extu02-third", rc, out, connects)
        check("extu02: queued action applied after first exits",
              "pending_applied=1" in out
              and hits.count("/ext-hit-tab") == 0, hits)

        # --- 9: EXTU-03 مكوّن + EXTU-05 شكل جزئي ---
        prof4 = seed_profile("profile4-extu03")
        os.makedirs(os.path.join(prof4, "Default"))
        json.dump({"extensions": {"settings": {crx_id: {
            "location": 5, "path": "/opt/component",
            "manifest": {"manifest_version": 3,
                         "name": "Comp", "version": "1"}}}}},
            open(os.path.join(prof4, "Default", "Preferences"), "w"))
        comp_manual = os.path.join(BASE, "manual-component")
        hc = write_ext(comp_manual, "EXTU Component Manual", "1.0",
                       "/hit-component", key=crx_key)
        open(os.path.join(prof4, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (comp_manual, hc))
        rc, out, hits, connects = launch(
            prof4, display, proxy.port, url="onyx://extensions",
            hold=11, actions=["--actions-after=7|scroll|1400"],
            shots=[(9, "11-extu03-component-blocked.png")])
        clean_run("extu03", rc, out, connects)
        check("extu03: component blocked, no migrate/inject",
              "reason=component-entry-exists" in out
              and "EXT_REGISTRY migrated=0" in out
              and hits.count("/hit-component") == 0,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("extu03: manual kept",
              "manual-component" in open(
                  os.path.join(prof4, "extensions.txt")).read())

        prof5 = seed_profile("profile5-extu05")
        os.makedirs(os.path.join(prof5, "Default"))
        open(os.path.join(prof5, "Default", "Preferences"), "w").write(
            '{"extensions":{"settings":'
            '{"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa":"junk"}}}')
        shape_ext = os.path.join(BASE, "shape-ext")
        hs = write_ext(shape_ext, "EXTU Shape", "1.0", "/hit-shape")
        open(os.path.join(prof5, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (shape_ext, hs))
        open(os.path.join(prof5, "extensions-pending.txt"), "w").write(
            "disable\taaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\t1\n")
        rc, out, hits, connects = launch(
            prof5, display, proxy.port, url="onyx://extensions",
            hold=11, actions=["--actions-after=7|scroll|1400"],
            shots=[(9, "12-extu05-prefs-shape.png")])
        clean_run("extu05", rc, out, connects)
        check("extu05: prefs_unreadable, no migrate/pending claim",
              "prefs_unreadable=1" in out
              and "EXT_REGISTRY migrated=0" in out
              and "pending_applied=0" in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("extu05: manual and pending kept",
              "shape-ext" in open(
                  os.path.join(prof5, "extensions.txt")).read()
              and os.path.isfile(os.path.join(
                  prof5, "extensions-pending.txt")))

        # --- 10: EXTU-06 وجهة جزئية/apps + يتيم/مكرر ---
        prof6 = seed_profile("profile6-extu06-dest")
        crx6_dir = os.path.join(prof6, "extensions", crx_id, "1.0")
        h6 = write_ext(crx6_dir, "EXTU Partial Dest", "1.0",
                       "/hit-partial", key=crx_key)
        dest6 = os.path.join(prof6, "Default", "Extensions",
                             crx_id, "1.0_0")
        os.makedirs(dest6)
        open(os.path.join(dest6, "old.txt"), "w").write("stale")
        open(os.path.join(prof6, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (crx6_dir, h6))
        rc, out, hits, connects = launch(
            prof6, display, proxy.port, url="onyx://extensions",
            hold=12,
            actions=["--actions-after=7|navigate|onyx://apps",
                     "--actions-after=9|scroll|900"],
            shots=[(10, "13-extu06-apps-unregistered.png")])
        clean_run("extu06-dest", rc, out, connects)
        check("extu06: partial dest blocked preview=startup",
              "reason=destination-exists-different" in out
              and "EXT_REGISTRY migrated=0" in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("extu06: apps installed=0 unregistered=1",
              "APPS_PAGE builtin=8 installed=0 unregistered=1" in out,
              [l for l in out.splitlines() if "APPS_PAGE" in l][:2])

        prof7 = seed_profile("profile7-extu06-orphan")
        orphan_dir = os.path.join(prof7, "Default", "Extensions",
                                  crx_id, "1.0_0")
        ho = write_ext(orphan_dir, "EXTU Orphan Ready", "1.0",
                       "/hit-orphan", key=crx_key)
        second_copy = os.path.join(BASE, "second-key-copy")
        hsecond = write_ext(second_copy, "EXTU Second Copy", "1.0",
                            "/hit-second", key=crx_key)
        open(os.path.join(prof7, "extensions.txt"), "w").write(
            "%s\t1\t%s\n%s\t1\t%s\n"
            % (orphan_dir, ho, second_copy, hsecond))
        rc, out, hits, connects = launch(
            prof7, display, proxy.port, url=page, hold=15,
            actions=["--actions-after=7|navigate|onyx://extensions",
                     "--actions-after=8|scroll|1400",
                     "--actions-after=11|navigate|onyx://apps"],
            shots=[(10, "14-extu06-orphan-duplicate.png")])
        clean_run("extu06-orphan", rc, out, connects)
        check("extu06: orphan registered, duplicate blocked kept",
              "EXT_REGISTRY migrated=1" in out
              and "reason=duplicate-manual-entry" in out
              and "second-key-copy" in open(
                  os.path.join(prof7, "extensions.txt")).read(),
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:5])
        check("extu06: injection once, second copy zero",
              hits.count("/hit-orphan") == 1
              and hits.count("/hit-second") == 0, hits)
        check("extu06: apps installed=1 unregistered=1",
              "APPS_PAGE builtin=8 installed=1 unregistered=1" in out,
              [l for l in out.splitlines() if "APPS_PAGE" in l][:2])
        # --- 11: EXTUR-01 إزالة أصلية تحفظ ملفات يدوي محظور ---
        prof8 = seed_profile("profile8-extur01")
        native8 = os.path.join(prof8, "Default", "Extensions",
                               crx_id, "1.0_0")
        write_ext(native8, "EXTUR Native", "1.0",
                  "/hit-extur-native", key=crx_key)
        os.makedirs(os.path.join(prof8, "Default"), exist_ok=True)
        json.dump({"extensions": {"settings": {crx_id: {
            "location": 1, "path": crx_id + "/1.0_0",
            "manifest": {"manifest_version": 3,
                         "name": "EXTUR Native", "version": "1.0",
                         "key": crx_key}}}}},
            open(os.path.join(prof8, "Default", "Preferences"), "w"))
        manual8 = os.path.join(prof8, "extensions", crx_id, "2.0")
        h8 = write_ext(manual8, "EXTUR Blocked Manual", "2.0",
                       "/hit-extur-manual", key=crx_key)
        open(os.path.join(prof8, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (manual8, h8))
        open(os.path.join(prof8, "extensions-pending.txt"), "w").write(
            "remove\t%s\t1\n" % crx_id)
        rc, out, hits, connects = launch(
            prof8, display, proxy.port, url="onyx://extensions",
            hold=12, actions=["--actions-after=7|scroll|1400"],
            shots=[(10, "15-extur01-blocked-manual-kept.png")])
        clean_run("extur01", rc, out, connects)
        check("extur01: remove applied, manual blocked announced",
              "pending_applied=1" in out
              and ("blocked id=%s reason=id-collision-native"
                   % crx_id) in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("extur01: native files gone, blocked manual files kept",
              not os.path.exists(os.path.join(
                  prof8, "Default", "Extensions", crx_id))
              and os.path.isfile(os.path.join(manual8, "manifest.json"))
              and os.path.isfile(os.path.join(manual8, "content.js")))
        rc, out, hits, connects = launch(
            prof8, display, proxy.port, url=page, hold=13)
        clean_run("extur01-second", rc, out, connects)
        check("extur01: second startup migrates kept manual, hit once",
              "EXT_REGISTRY migrated=1" in out
              and hits.count("/hit-extur-manual") == 1, hits)

        # --- 12: EXTUR-02 تثبيت أثناء prefs-unreadable ---
        prof9 = seed_profile("profile9-extur02")
        os.makedirs(os.path.join(prof9, "Default"))
        open(os.path.join(prof9, "Default", "Preferences"), "w").write(
            '{"extensions":{"settings":'
            '{"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa":"junk"}}}')
        shape9 = os.path.join(BASE, "extur02-install-src")
        write_ext(shape9, "EXTUR Shape Install", "1.0", "/hit-shape9")
        import zipfile as _zf
        crx9 = os.path.join(BASE, "extur02.crx")
        with _zf.ZipFile(crx9, "w") as z:
            z.write(os.path.join(shape9, "manifest.json"),
                    "manifest.json")
            z.write(os.path.join(shape9, "content.js"), "content.js")
        install9 = ("onyx://extensions?action=install&confirm=1&path="
                    + urllib.parse.quote(shape9, safe=""))
        install_crx9 = ("onyx://extensions?action=install-crx"
                        "&confirm=1&path="
                        + urllib.parse.quote(crx9, safe=""))
        rc, out, hits, connects = launch(
            prof9, display, proxy.port, url="onyx://extensions",
            hold=14,
            actions=["--actions-after=6|navigate|" + install9,
                     "--actions-after=9|navigate|" + install_crx9,
                     "--actions-after=11|scroll|900"],
            shots=[(12, "16-extur02-install-rejected.png")])
        clean_run("extur02", rc, out, connects)
        check("extur02: unpacked+CRX rejected prefs-unreadable x2",
              out.count("EXTENSION_PREFS_UNREADABLE") >= 2
              and "EXTENSION_INSTALLED" not in out,
              [l for l in out.splitlines()
               if "EXTENSION_" in l][:4])
        check("extur02: no registry write, no CRX extraction",
              not os.path.exists(os.path.join(prof9, "extensions.txt"))
              and not os.path.exists(os.path.join(prof9, "extensions")))

        # --- 13: EXTUR-03 مفتاح manifest أصلية مخالف ---
        prof10 = seed_profile("profile10-extur03")
        reg10 = "a" * 32
        native10 = os.path.join(prof10, "Default", "Extensions",
                                reg10, "1.0_0")
        write_ext(native10, "EXTUR Native Mismatch", "1.0",
                  "/hit-extur03-native", key=crx_key)
        json.dump({"extensions": {"settings": {reg10: {
            "location": 1, "path": reg10 + "/1.0_0",
            "manifest": {"manifest_version": 3,
                         "name": "EXTUR Native Mismatch",
                         "version": "1.0", "key": crx_key}}}}},
            open(os.path.join(prof10, "Default", "Preferences"), "w"))
        manual10 = os.path.join(BASE, "extur03-manual-key")
        h10 = write_ext(manual10, "EXTUR Manual Key B", "1.0",
                        "/hit-extur03-manual", key=crx_key)
        open(os.path.join(prof10, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (manual10, h10))
        install10 = ("onyx://extensions?action=install&confirm=1&path="
                     + urllib.parse.quote(manual10, safe=""))
        rc, out, hits, connects = launch(
            prof10, display, proxy.port, url=page, hold=16,
            actions=["--actions-after=7|navigate|onyx://extensions",
                     "--actions-after=9|scroll|1400",
                     "--actions-after=12|navigate|" + install10],
            shots=[(11, "17-extur03-key-collision.png")])
        clean_run("extur03", rc, out, connects)
        check("extur03: preview/startup blocked id-collision-native",
              ("blocked id=%s reason=id-collision-native"
               % crx_id) in out
              and "EXT_REGISTRY migrated=0" in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("extur03: manual key copy never injected",
              hits.count("/hit-extur03-manual") == 0, hits)
        check("extur03: install over native manifest key rejected",
              "EXTENSION_ALREADY_NATIVE" in out
              and open(os.path.join(
                  prof10, "extensions.txt")).read().count("\n") == 1)

        # --- 14: EXTUR-04 مكرر تخطيط CRX بلا مفتاح ---
        prof11 = seed_profile("profile11-extur04")
        layout11 = "c" * 32
        first11 = os.path.join(prof11, "extensions", layout11, "1.0")
        h11 = write_ext(first11, "EXTUR Layout First", "1.0",
                        "/hit-layout-first")
        open(os.path.join(prof11, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (first11, h11))
        second11 = os.path.join(BASE, "extur04-elsewhere",
                                "extensions", layout11, "2.0")
        write_ext(second11, "EXTUR Layout Second", "2.0",
                  "/hit-layout-second")
        install11 = ("onyx://extensions?action=install&confirm=1&path="
                     + urllib.parse.quote(second11, safe=""))
        rc, out, hits, connects = launch(
            prof11, display, proxy.port, url="onyx://extensions",
            hold=14,
            actions=["--actions-after=7|scroll|1400",
                     "--actions-after=10|navigate|" + install11],
            shots=[(9, "18-extur04-layout-duplicate.png")])
        clean_run("extur04", rc, out, connects)
        check("extur04: layout duplicate install rejected announced",
              "EXTENSION_DUPLICATE_MANUAL" in out
              and "EXTENSION_INSTALLED" not in out,
              [l for l in out.splitlines() if "EXTENSION_" in l][:4])
        kept11 = open(os.path.join(prof11, "extensions.txt")).read()
        check("extur04: one manual line kept, second not recorded",
              kept11.count("\n") == 1 and "2.0" not in kept11, kept11)

        # --- 15: EXTUR-05 CRLF/بلا سطر أخير حرفيًا ---
        prof12 = seed_profile("profile12-extur05")
        blocked12 = os.path.join(BASE, "extur05-blocked")
        write_ext(blocked12, "EXTUR CRLF Blocked", "1.0",
                  "/hit-crlf")
        missing12 = os.path.join(BASE, "extur05-gone")
        original12 = ("malformed-crlf\r\n%s\t1\t%s\r\n%s\t1\t"
                      % (blocked12, "0" * 64, missing12))
        open(os.path.join(prof12, "extensions.txt"), "wb").write(
            original12.encode())
        disable12 = ("onyx://extensions?action=disable&id="
                     + "d" * 32 + "&line=1")
        rc, out, hits, connects = launch(
            prof12, display, proxy.port, url="onyx://extensions",
            hold=13,
            actions=["--actions-after=7|scroll|1400",
                     "--actions-after=10|navigate|" + disable12],
            shots=[(9, "19-extur05-crlf-preserved.png")])
        clean_run("extur05", rc, out, connects)
        after12 = open(os.path.join(prof12, "extensions.txt"),
                       "rb").read()
        expected12 = ("malformed-crlf\r\n%s\t0\t%s\r\n%s\t1\t"
                      % (blocked12, "0" * 64, missing12)).encode()
        check("extur05: non-target bytes CRLF/unterminated exact",
              after12 == expected12, after12[:200])

        # --- 16: EXTUR-06 مالك SingletonLock مسار كامل ---
        prof13 = seed_profile("prof")
        prof13b = os.path.join(BASE, "prof2")
        os.makedirs(prof13b)
        ext13 = os.path.join(BASE, "extur06-ext")
        h13 = write_ext(ext13, "EXTUR Singleton", "1.0",
                        "/hit-singleton")
        open(os.path.join(prof13, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (ext13, h13))
        owner13 = subprocess.Popen(
            ["bash", "-c", "sleep 60; :",
             "--profile-dir=" + prof13b])
        try:
            time.sleep(0.5)
            # قفل بصيغة Chromium الحقيقية hostname-pid؛
            # hostname مزيف يجعل Chromium نفسه يرفض
            # البروفايل قبل أي حقن (أحمر موثق أول مرة).
            os.symlink("%s-%d" % (socket.gethostname(),
                                  owner13.pid),
                       os.path.join(prof13, "SingletonLock"))
            rc, out, hits, connects = launch(
                prof13, display, proxy.port, url=page, hold=14,
                actions=["--actions-after=7|navigate|onyx://extensions",
                         "--actions-after=9|scroll|1400"],
                shots=[(11, "20-extur06-singleton-fullpath.png")])
        finally:
            owner13.kill()
            owner13.wait()
        clean_run("extur06", rc, out, connects)
        check("extur06: prof2 owner does not block prof migration",
              "EXT_REGISTRY migrated=1" in out
              and "profile_in_use=0" in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("extur06: migrated extension injected once",
              hits.count("/hit-singleton") == 1, hits)

        # --- 17: EXTUR-07 يتيم+يدوي بلا مفتاح بطاقة واحدة ---
        prof14 = seed_profile("profile14-extur07")
        orphan14_id = "d" * 32
        orphan14 = os.path.join(prof14, "Default", "Extensions",
                                orphan14_id, "1.0_0")
        h14 = write_ext(orphan14, "EXTUR Orphan Keyless", "1.0",
                        "/hit-orphan-keyless")
        open(os.path.join(prof14, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (orphan14, h14))
        rc, out, hits, connects = launch(
            prof14, display, proxy.port, url="onyx://extensions",
            hold=14,
            actions=["--actions-after=7|scroll|1400",
                     "--actions-after=10|navigate|onyx://apps",
                     "--actions-after=12|scroll|900"],
            shots=[(9, "21-extur07-orphan-one-card.png")])
        clean_run("extur07", rc, out, connects)
        check("extur07: blocked manifest-key-missing once",
              out.count("reason=manifest-key-missing") == 1
              and "reason=disk-orphan-not-registered" not in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("extur07: apps installed=0 unregistered=1 (one card)",
              "APPS_PAGE builtin=8 installed=0 unregistered=1" in out,
              [l for l in out.splitlines() if "APPS_PAGE" in l][:2])
        # --- 18: EXTURR-01 مفتاح Secure مخالف أعمى ---
        prof15 = seed_profile("profile15-exturr01")
        reg15 = "a" * 32
        native15 = os.path.join(prof15, "Default", "Extensions",
                                reg15, "1.0_0")
        write_ext(native15, "EXTURR Secure Native", "1.0",
                  "/hit-secure-native", key=crx_key)
        json.dump({"extensions": {"settings": {}}},
                  open(os.path.join(prof15, "Default",
                                    "Preferences"), "w"))
        json.dump({"extensions": {"settings": {reg15: {
            "location": 1, "path": reg15 + "/1.0_0",
            "manifest": {"manifest_version": 3,
                         "name": "EXTURR Secure Native",
                         "version": "1.0", "key": crx_key}}}}},
            open(os.path.join(prof15, "Default",
                              "Secure Preferences"), "w"))
        manual15 = os.path.join(BASE, "exturr01-manual-key-b")
        h15 = write_ext(manual15, "EXTURR Manual Key B", "1.0",
                        "/hit-exturr01-manual", key=crx_key)
        open(os.path.join(prof15, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (manual15, h15))
        install15 = ("onyx://extensions?action=install&confirm=1&path="
                     + urllib.parse.quote(manual15, safe=""))
        rc, out, hits, connects = launch(
            prof15, display, proxy.port, url=page, hold=16,
            actions=["--actions-after=7|navigate|onyx://extensions",
                     "--actions-after=9|scroll|1400",
                     "--actions-after=12|navigate|" + install15],
            shots=[(11, "22-exturr01-secure-key-blocked.png")])
        clean_run("exturr01", rc, out, connects)
        check("exturr01: Secure key B blocks manual preview/load",
              ("blocked id=%s reason=id-collision-native" % crx_id) in out
              and hits.count("/hit-exturr01-manual") == 0,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        # أحمر موثق أول تشغيلة: بذرة Secure المزروعة
        # بلا حماية عبث Chromium يمسحها بنفسه عند
        # إقلاع CEF (settings فارغة بعده)، ففعل
        # التثبيت داخل الجلسة لا يرى إدخالًا قائمًا
        # أصلًا؛ رفض التثبيت فوق مفتاح Secure قائم
        # مثبت وحدويًا في browser، والحي هنا يثبت
        # حظر المعاينة/التحميل قبل CEF ومسح Chromium
        # للبذرة وسطرًا واحدًا باقيًا.
        secure15 = json.load(open(os.path.join(
            prof15, "Default", "Secure Preferences")))
        check("exturr01: Chromium discards tampered Secure seed, "
              "one manual line kept",
              not secure15.get("extensions", {}).get("settings")
              and open(os.path.join(
                  prof15, "extensions.txt")).read().count("\n") == 1,
              secure15)

        # --- 19: EXTURR-02 RegisterDisk بلا مفتاح يحجب ---
        prof16 = seed_profile("profile16-exturr02")
        existing16 = os.path.join(prof16, "Default", "Extensions",
                                  crx_id, "1.0_0")
        h16 = write_ext(existing16, "EXTURR Register Disk", "1.0",
                        "/hit-register-disk")
        open(os.path.join(prof16, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (existing16, h16))
        candidate16 = os.path.join(BASE, "exturr02-candidate")
        write_ext(candidate16, "EXTURR Candidate Key B", "1.0",
                  "/hit-exturr02-candidate", key=crx_key)
        install16 = ("onyx://extensions?action=install&confirm=1&path="
                     + urllib.parse.quote(candidate16, safe=""))
        rc, out, hits, connects = launch(
            prof16, display, proxy.port, url="onyx://extensions",
            hold=14,
            actions=["--actions-after=7|scroll|1400",
                     "--actions-after=10|navigate|" + install16],
            shots=[(9, "23-exturr02-register-disk-blocks.png")])
        clean_run("exturr02", rc, out, connects)
        check("exturr02: keyless RegisterDisk blocked key-missing",
              "reason=manifest-key-missing" in out
              and "reason=disk-orphan-not-registered" not in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        kept16 = open(os.path.join(prof16, "extensions.txt")).read()
        check("exturr02: duplicate install rejected, one line kept",
              "EXTENSION_DUPLICATE_MANUAL" in out
              and kept16.count("\n") == 1
              and "Default/Extensions" in kept16, kept16)

        # --- 20: EXTURR-03 CRX موقّع A بمفتاح B ---
        prof17 = seed_profile("profile17-exturr03-manual")
        manual17 = os.path.join(BASE, "exturr03-manual-key-b")
        write_ext(manual17, "EXTURR Manual Before CRX", "1.0",
                  "/hit-exturr03-manual", key=crx_key)
        crx17 = make_crx_signed_a_key_b(
            os.path.join(BASE, "exturr03-signed-a-key-b.crx"), crx_key)
        install17 = ("onyx://extensions?action=install&confirm=1&path="
                     + urllib.parse.quote(manual17, safe=""))
        install_crx17 = ("onyx://extensions?action=install-crx"
                         "&confirm=1&path="
                         + urllib.parse.quote(crx17, safe=""))
        rc, out, hits, connects = launch(
            prof17, display, proxy.port, url="onyx://extensions",
            hold=16,
            actions=["--actions-after=6|navigate|" + install17,
                     "--actions-after=10|navigate|" + install_crx17,
                     "--actions-after=12|scroll|1400"],
            shots=[(13, "24-exturr03-crx-key-duplicate.png")])
        clean_run("exturr03-manual", rc, out, connects)
        check("exturr03: manual installed once, CRX key duplicate rejected",
              out.count("EXTENSION_INSTALLED") == 1
              and "EXTENSION_DUPLICATE_MANUAL" in out,
              [l for l in out.splitlines() if "EXTENSION_" in l][:4])
        check("exturr03: no CRX extraction, one manual line",
              not os.path.exists(os.path.join(prof17, "extensions"))
              and open(os.path.join(
                  prof17, "extensions.txt")).read().count("\n") == 1)
        prof18 = seed_profile("profile18-exturr03-native")
        reg18 = "c" * 32
        native18 = os.path.join(prof18, "Default", "Extensions",
                                reg18, "1.0_0")
        write_ext(native18, "EXTURR Native Key B", "1.0",
                  "/hit-exturr03-native", key=crx_key)
        json.dump({"extensions": {"settings": {reg18: {
            "location": 1, "path": reg18 + "/1.0_0",
            "manifest": {"manifest_version": 3,
                         "name": "EXTURR Native Key B",
                         "version": "1.0", "key": crx_key}}}}},
            open(os.path.join(prof18, "Default", "Preferences"), "w"))
        rc, out, hits, connects = launch(
            prof18, display, proxy.port, url="onyx://extensions",
            hold=13,
            actions=["--actions-after=7|navigate|" + install_crx17,
                     "--actions-after=9|scroll|1400"],
            shots=[(10, "25-exturr03-crx-key-native.png")])
        clean_run("exturr03-native", rc, out, connects)
        check("exturr03: CRX over native manifest key rejected",
              "EXTENSION_ALREADY_NATIVE" in out
              and "EXTENSION_INSTALLED" not in out,
              [l for l in out.splitlines() if "EXTENSION_" in l][:4])
        check("exturr03: native case no extraction, no manual line",
              not os.path.exists(os.path.join(prof18, "extensions"))
              and not os.path.exists(os.path.join(
                  prof18, "extensions.txt")))

        # --- 21: EXTURR-04 سطر غير UTF-8 حرفي ---
        prof19 = seed_profile("profile19-exturr04")
        bad19 = b"bad-\xff\xfe-line\r\n"
        valid19 = os.path.join(BASE, "exturr04-valid")
        h19 = write_ext(valid19, "EXTURR Valid Neighbour", "1.0",
                        "/hit-exturr04-valid")
        with open(os.path.join(prof19, "extensions.txt"), "wb") as f:
            f.write(bad19)
            f.write(("%s\t1\t%s\n" % (valid19, h19)).encode())
        candidate19 = os.path.join(BASE, "exturr04-candidate")
        write_ext(candidate19, "EXTURR New Neighbour", "1.0",
                  "/hit-exturr04-new")
        install19 = ("onyx://extensions?action=install&confirm=1&path="
                     + urllib.parse.quote(candidate19, safe=""))
        rc, out, hits, connects = launch(
            prof19, display, proxy.port, url=page, hold=16,
            actions=["--actions-after=7|navigate|onyx://extensions",
                     "--actions-after=10|navigate|" + install19,
                     "--actions-after=12|scroll|1400"],
            shots=[(13, "26-exturr04-nonutf8-preserved.png")])
        clean_run("exturr04", rc, out, connects)
        check("exturr04: valid neighbour migrated and injected once",
              "EXT_REGISTRY migrated=1" in out
              and hits.count("/hit-exturr04-valid") == 1, hits)
        after19 = open(os.path.join(prof19, "extensions.txt"),
                       "rb").read()
        check("exturr04: upsert preserves non-UTF8 bytes exact",
              "EXTENSION_INSTALLED" in out
              and after19.startswith(bad19)
              and candidate19.encode() in after19, after19[:200])
        prof20 = seed_profile("profile20-exturr04-queue")
        reg20 = "a" * 32
        native20 = os.path.join(prof20, "Default", "Extensions",
                                reg20, "1.0_0")
        write_ext(native20, "EXTURR Queue Native", "1.0",
                  "/hit-exturr04-queue")
        json.dump({"extensions": {"settings": {reg20: {
            "location": 1, "path": reg20 + "/1.0_0",
            "manifest": {"manifest_version": 3,
                         "name": "EXTURR Queue Native",
                         "version": "1.0"}}}}},
            open(os.path.join(prof20, "Default", "Preferences"), "w"))
        open(os.path.join(prof20, "extensions-pending.txt"),
             "wb").write(bad19)
        disable20 = ("onyx://extensions?action=native-disable&id="
                     + reg20)
        rc, out, hits, connects = launch(
            prof20, display, proxy.port, url="onyx://extensions",
            hold=12,
            actions=["--actions-after=7|navigate|" + disable20])
        clean_run("exturr04-immediate", rc, out, connects)
        pending20 = open(os.path.join(prof20,
                                      "extensions-pending.txt"),
                         "rb").read()
        check("exturr04: immediate disable preserves non-UTF8 queue exact",
              "EXTENSION_NATIVE_DISABLE_REQUESTED" in out
              and "EXT_IMMEDIATE_RESULT" in out and "ok=1" in out
              and pending20 == bad19,
              pending20[:200])

        # --- 22: EXTURR-05 TogglePinned حرفي بنقر حي ---
        prof21 = seed_profile("profile21-exturr05")
        native21 = os.path.join(prof21, "Default", "Extensions",
                                crx_id, "1.0_0")
        write_ext(native21, "EXTURR Pin Native", "1.0",
                  "/hit-exturr05", key=crx_key)
        json.dump({"extensions": {"settings": {crx_id: {
            "location": 1, "path": crx_id + "/1.0_0",
            "manifest": {"manifest_version": 3,
                         "name": "EXTURR Pin Native",
                         "version": "1.0", "key": crx_key}}}}},
            open(os.path.join(prof21, "Default", "Preferences"), "w"))
        pin21 = (("z" * 32) + "\r\n\r\n" + ("a" * 32) + "\n"
                 + ("a" * 32) + "\n" + "junk-unterminated").encode()
        open(os.path.join(prof21, "extensions-pinned.txt"),
             "wb").write(pin21)
        rc, out, hits, connects = launch(
            prof21, display, proxy.port, url="onyx://extensions",
            hold=16, clicks=[(8, (1165, 52))],
            actions=["--actions-after=11|menu-command|7201",
                     "--actions-after=12|scroll|900"],
            shots=[(13, "27-exturr05-pin-preserved.png")])
        clean_run("exturr05", rc, out, connects)
        check("exturr05: puzzle pin syncs to Chromium pref at shutdown",
              "EXT_PIN_SHUTDOWN" in out and "pin_applied=1" in out
              and "EXT_MENU items=1" in out
              and crx_id in json.load(open(os.path.join(
                  prof21, "Default", "Preferences")))["extensions"]
                  ["toolbar"]["pinned_extensions"],
              [l for l in out.splitlines()
               if "EXT_PIN" in l or "EXT_MENU" in l][:4])
        after21 = open(os.path.join(prof21,
                                    "extensions-pinned.txt"),
                       "rb").read()
        # PINPRRR-02: a يتيم legacy بلا حضور يُنظَّف
        # معلنًا، وخردة z (خارج a-p) والفراغ والذيل
        # بلا نهاية تبقى ببايتاتها حرفيًا (PINP-04).
        check("exturr05: legacy orphan dropped, garbage bytes exact",
              after21 == (("z" * 32) + "\r\n\r\n"
                          + "junk-unterminated").encode()
              and "pin_legacy_dropped=1" in out
              and ("pin_legacy_dropped id=%s "
                   "reason=not-registered" % ("a" * 32)) in out,
              after21[:200])

        # --- 23: EXTURR-06 مالك بصيغة مكافئة ---
        prof22 = seed_profile("profile22-exturr06")
        ext22 = os.path.join(BASE, "exturr06-ext")
        h22 = write_ext(ext22, "EXTURR Singleton Link", "1.0",
                        "/hit-exturr06")
        open(os.path.join(prof22, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (ext22, h22))
        link22 = os.path.join(BASE, "profile22-link")
        os.symlink(prof22, link22)
        owner22 = subprocess.Popen(
            ["bash", "-c", "sleep 60; :", link22])
        try:
            time.sleep(0.5)
            os.symlink("%s-%d" % (socket.gethostname(), owner22.pid),
                       os.path.join(prof22, "SingletonLock"))
            rc, out, hits, connects = launch(
                prof22, display, proxy.port, url=page, hold=14,
                actions=["--actions-after=7|navigate|onyx://extensions",
                         "--actions-after=9|scroll|1400"],
                shots=[(11, "28-exturr06-singleton-link.png")])
        finally:
            owner22.kill()
            owner22.wait()
        clean_run("exturr06", rc, out, connects)
        check("exturr06: symlink-form owner blocks startup writes",
              "profile_in_use=1" in out
              and "EXT_REGISTRY migrated=0" in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        # الحزام الثاني يمنع كتابة الإقلاع (لا ترحيل
        # أعلاه)؛ التحميل اليدوي قراءةً يحقن مرة
        # واحدة كيدوي قديم، وقفل المضيف flock هو
        # مانع النسخة الثانية أصلًا (EXTU-02 حي).
        check("exturr06: manual kept unmigrated, legacy hit once",
              "exturr06-ext" in open(os.path.join(
                  prof22, "extensions.txt")).read()
              and hits.count("/hit-exturr06") == 1, hits)

        # --- 24: EXTURR-07 يتيم+يدوي غير مصنف بطاقة واحدة ---
        orphan23_id = "d" * 32
        prof23 = seed_profile("profile23-exturr07-key")
        orphan23 = os.path.join(prof23, "Default", "Extensions",
                                orphan23_id, "1.0_0")
        h23 = write_ext(orphan23, "EXTURR Orphan Bad Key", "1.0",
                        "/hit-exturr07-key", key="!!!")
        open(os.path.join(prof23, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (orphan23, h23))
        rc, out, hits, connects = launch(
            prof23, display, proxy.port, url="onyx://extensions",
            hold=14,
            actions=["--actions-after=7|scroll|1400",
                     "--actions-after=10|navigate|onyx://apps"],
            shots=[(9, "29-exturr07-orphan-bad-key.png")])
        clean_run("exturr07-key", rc, out, connects)
        check("exturr07: bad key one blocked reason, no orphan card",
              out.count("reason=manifest-key-invalid") == 1
              and "reason=disk-orphan-not-registered" not in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("exturr07: bad key apps installed=0 unregistered=1",
              "APPS_PAGE builtin=8 installed=0 unregistered=1" in out,
              [l for l in out.splitlines() if "APPS_PAGE" in l][:2])
        prof24 = seed_profile("profile24-exturr07-mv9")
        orphan24 = os.path.join(prof24, "Default", "Extensions",
                                orphan23_id, "1.0_0")
        os.makedirs(orphan24)
        json.dump({"manifest_version": 9,
                   "name": "EXTURR Orphan MV9", "version": "1.0"},
                  open(os.path.join(orphan24, "manifest.json"), "w"))
        open(os.path.join(prof24, "extensions.txt"), "w").write(
            "%s\t1\t\n" % orphan24)
        rc, out, hits, connects = launch(
            prof24, display, proxy.port, url="onyx://extensions",
            hold=13,
            actions=["--actions-after=7|scroll|1400",
                     "--actions-after=10|navigate|onyx://apps"],
            shots=[(9, "30-exturr07-orphan-mv9.png")])
        clean_run("exturr07-mv9", rc, out, connects)
        check("exturr07: MV9 one blocked reason, no orphan card",
              out.count("reason=unsupported-manifest-version") == 1
              and "reason=disk-orphan-not-registered" not in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("exturr07: MV9 apps installed=0 unregistered=1",
              "APPS_PAGE builtin=8 installed=0 unregistered=1" in out,
              [l for l in out.splitlines() if "APPS_PAGE" in l][:2])
        prof25 = seed_profile("profile25-exturr07-missing")
        orphan25 = os.path.join(prof25, "Default", "Extensions",
                                orphan23_id, "2.0_0")
        write_ext(orphan25, "EXTURR Orphan Newest", "2.0",
                  "/hit-exturr07-newest")
        older25 = os.path.join(prof25, "Default", "Extensions",
                               orphan23_id, "1.0_0")
        open(os.path.join(prof25, "extensions.txt"), "w").write(
            "%s\t1\t\n" % older25)
        rc, out, hits, connects = launch(
            prof25, display, proxy.port, url="onyx://extensions",
            hold=13,
            actions=["--actions-after=7|scroll|1400",
                     "--actions-after=10|navigate|onyx://apps"],
            shots=[(9, "31-exturr07-orphan-missing-older.png")])
        clean_run("exturr07-missing", rc, out, connects)
        check("exturr07: missing older one blocked reason, no orphan",
              out.count("reason=path-missing") == 1
              and "reason=disk-orphan-not-registered" not in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("exturr07: missing apps installed=0 unregistered=1",
              "APPS_PAGE builtin=8 installed=0 unregistered=1" in out,
              [l for l in out.splitlines() if "APPS_PAGE" in l][:2])

        # --- 25: EXTURRR-01 يتيم B يحجز unpacked/تحميل ---
        prof26 = seed_profile("profile26-exturrr01-unpacked")
        orphan26 = os.path.join(prof26, "Default", "Extensions",
                                crx_id, "1.0_0")
        write_ext(orphan26, "EXTURRR Orphan Key B", "1.0",
                  "/hit-exturrr01-orphan", key=crx_key)
        json.dump({"extensions": {"settings": {}}},
                  open(os.path.join(prof26, "Default",
                                    "Preferences"), "w"))
        manual26 = os.path.join(BASE, "exturrr01-manual-key-b")
        h26 = write_ext(manual26, "EXTURRR Manual Key B", "1.0",
                        "/hit-exturrr01-manual", key=crx_key)
        open(os.path.join(prof26, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (manual26, h26))
        install26 = ("onyx://extensions?action=install&confirm=1&path="
                     + urllib.parse.quote(manual26, safe=""))
        rc, out, hits, connects = launch(
            prof26, display, proxy.port, url=page, hold=17,
            actions=["--actions-after=7|navigate|onyx://extensions",
                     "--actions-after=9|scroll|1400",
                     "--actions-after=12|navigate|" + install26,
                     "--actions-after=14|navigate|onyx://apps"],
            shots=[(11, "32-exturrr01-orphan-manual-one-card.png")])
        clean_run("exturrr01-unpacked", rc, out, connects)
        check("exturrr01: orphan blocks manual preview, one reason",
              out.count("blocked id=%s reason=id-collision-native"
                        % crx_id) == 1
              and "reason=disk-orphan-not-registered" not in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("exturrr01: manual over orphan not injected",
              hits.count("/hit-exturrr01-manual") == 0, hits)
        check("exturrr01: unpacked install over orphan rejected",
              "EXTENSION_ALREADY_NATIVE" in out
              and "EXTENSION_INSTALLED" not in out
              and open(os.path.join(
                  prof26, "extensions.txt")).read().count("\n") == 1,
              [l for l in out.splitlines() if "EXTENSION_" in l][:4])
        check("exturrr01: apps installed=0 unregistered=1",
              "APPS_PAGE builtin=8 installed=0 unregistered=1" in out,
              [l for l in out.splitlines() if "APPS_PAGE" in l][:2])

        # --- 26: EXTURRR-01 يتيم B يحجز CRX موقّع A ---
        prof27 = seed_profile("profile27-exturrr01-crx")
        orphan27 = os.path.join(prof27, "Default", "Extensions",
                                crx_id, "1.0_0")
        write_ext(orphan27, "EXTURRR Orphan Before CRX", "1.0",
                  "/hit-exturrr01-orphan-crx", key=crx_key)
        json.dump({"extensions": {"settings": {}}},
                  open(os.path.join(prof27, "Default",
                                    "Preferences"), "w"))
        rc, out, hits, connects = launch(
            prof27, display, proxy.port, url="onyx://extensions",
            hold=15,
            actions=["--actions-after=7|navigate|" + install_crx17,
                     "--actions-after=10|scroll|1400",
                     "--actions-after=12|navigate|onyx://apps"],
            shots=[(11, "33-exturrr01-orphan-crx-rejected.png")])
        clean_run("exturrr01-crx", rc, out, connects)
        check("exturrr01: CRX signed A key B over orphan rejected",
              "EXTENSION_ALREADY_NATIVE" in out
              and "EXTENSION_INSTALLED" not in out,
              [l for l in out.splitlines() if "EXTENSION_" in l][:4])
        check("exturrr01: CRX case no extraction, no manual line",
              not os.path.exists(os.path.join(prof27, "extensions"))
              and not os.path.exists(os.path.join(
                  prof27, "extensions.txt")))
        check("exturrr01: CRX case apps installed=0 unregistered=1",
              "APPS_PAGE builtin=8 installed=0 unregistered=1" in out,
              [l for l in out.splitlines() if "APPS_PAGE" in l][:2])

        # --- 27: EXTURRR-01 Secure+يتيم+يدوي بطاقة واحدة ---
        prof28 = seed_profile("profile28-exturrr01-secure")
        reg28 = "a" * 32
        # إدخال Secure بم manifest مضمّن وحده بلا ملفات
        # A قرصية: بذرة Secure المزروعة بلا حماية عبث
        # يمسحها Chromium نفسه داخل الجلسة (أحمر
        # EXTURR-01 الموثق؛ أول تشغيلة هنا apps=2
        # لظهور مجلد A يتيمًا بعد المسح)، فملفات A
        # كانت ستضيف بطاقة يتيم A لا علاقة لها بB.
        # صورة A قرصيًا مع يتيم B ويدوي B بطاقة واحدة
        # مثبتة وحدويًا في browser-ui.
        orphan28 = os.path.join(prof28, "Default", "Extensions",
                                crx_id, "1.0_0")
        write_ext(orphan28, "EXTURRR Orphan Secure Key", "1.0",
                  "/hit-exturrr01-orphan-secure", key=crx_key)
        json.dump({"extensions": {"settings": {}}},
                  open(os.path.join(prof28, "Default",
                                    "Preferences"), "w"))
        json.dump({"extensions": {"settings": {reg28: {
            "location": 1, "path": reg28 + "/1.0_0",
            "manifest": {"manifest_version": 3,
                         "name": "EXTURRR Secure Native",
                         "version": "1.0", "key": crx_key}}}}},
            open(os.path.join(prof28, "Default",
                              "Secure Preferences"), "w"))
        manual28 = os.path.join(BASE, "exturrr01-secure-manual")
        h28 = write_ext(manual28, "EXTURRR Secure Manual B", "1.0",
                        "/hit-exturrr01-secure-manual", key=crx_key)
        open(os.path.join(prof28, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (manual28, h28))
        rc, out, hits, connects = launch(
            prof28, display, proxy.port, url=page, hold=16,
            actions=["--actions-after=7|navigate|onyx://extensions",
                     "--actions-after=9|scroll|1400",
                     "--actions-after=12|navigate|onyx://apps"],
            shots=[(11, "34-exturrr01-secure-orphan-one-card.png")])
        clean_run("exturrr01-secure", rc, out, connects)
        check("exturrr01: Secure+orphan+manual one blocked reason",
              out.count("blocked id=%s reason=id-collision-native"
                        % crx_id) == 1
              and "reason=disk-orphan-not-registered" not in out,
              [l for l in out.splitlines() if "EXT_REGISTRY" in l][:4])
        check("exturrr01: Secure manual not injected",
              hits.count("/hit-exturrr01-secure-manual") == 0, hits)
        check("exturrr01: Secure apps installed=0 unregistered=1",
              "APPS_PAGE builtin=8 installed=0 unregistered=1" in out,
              [l for l in out.splitlines() if "APPS_PAGE" in l][:2])

        # --- 28: EXTURRR-02 غالبة بالأغلبية upsert وpin ---
        prof29 = seed_profile("profile29-exturrr02-majority")
        native29 = os.path.join(prof29, "Default", "Extensions",
                                crx_id, "1.0_0")
        write_ext(native29, "EXTURRR Majority Native", "1.0",
                  "/hit-exturrr02-native", key=crx_key)
        json.dump({"extensions": {"settings": {crx_id: {
            "location": 1, "path": crx_id + "/1.0_0",
            "manifest": {"manifest_version": 3,
                         "name": "EXTURRR Majority Native",
                         "version": "1.0", "key": crx_key}}}}},
            open(os.path.join(prof29, "Default", "Preferences"), "w"))
        pin29 = (("a" * 32) + "\n" + ("b" * 32) + "\n"
                 + ("c" * 32) + "\n").encode() + b"bad-\xff\xfe\r\n"
        open(os.path.join(prof29, "extensions-pinned.txt"),
             "wb").write(pin29)
        seed29 = b"one\ntwo\nthree\nbad-\xff\xfe\r\n"
        open(os.path.join(prof29, "extensions.txt"), "wb").write(seed29)
        candidate29 = os.path.join(BASE, "exturrr02-candidate")
        write_ext(candidate29, "EXTURRR Majority Candidate", "1.0",
                  "/hit-exturrr02-candidate")
        install29 = ("onyx://extensions?action=install&confirm=1&path="
                     + urllib.parse.quote(candidate29, safe=""))
        rc, out, hits, connects = launch(
            prof29, display, proxy.port, url="onyx://extensions",
            hold=17, clicks=[(9, (1165, 52))],
            actions=["--actions-after=6|navigate|" + install29,
                     "--actions-after=12|menu-command|7201",
                     "--actions-after=13|scroll|900"],
            shots=[(14, "35-exturrr02-majority-lf.png")])
        clean_run("exturrr02", rc, out, connects)
        check("exturrr02: puzzle pin syncs to Chromium pref at shutdown",
              "EXT_PIN_SHUTDOWN" in out and "pin_applied=1" in out
              and "EXT_MENU items=1" in out
              and crx_id in json.load(open(os.path.join(
                  prof29, "Default", "Preferences")))["extensions"]
                  ["toolbar"]["pinned_extensions"],
              [l for l in out.splitlines()
               if "EXT_PIN" in l or "EXT_MENU" in l][:4])
        after_pin29 = open(os.path.join(
            prof29, "extensions-pinned.txt"), "rb").read()
        # PINPRRR-02: a/b/c يتامى legacy بلا حضور
        # يُنظَّفون معلنين، والخردة وحدها تبقى ببايتاتها.
        check("exturrr02: legacy orphans dropped announced, garbage kept",
              after_pin29 == b"bad-\xff\xfe\r\n"
              and "pin_legacy_dropped=3" in out,
              after_pin29[:200])
        after29 = open(os.path.join(prof29, "extensions.txt"),
                       "rb").read()
        check("exturrr02: upsert appends LF majority exact seed",
              "EXTENSION_INSTALLED" in out
              and after29.startswith(seed29)
              and candidate29.encode() in after29
              and after29.endswith(b"\n")
              and not after29.endswith(b"\r\n"),
              after29[:200])
        # --- 29-32: EXTURRRR-01 يتيم غير مصنف يحجز CRX ---
        for idx, form in enumerate(
                ["bad-json", "no-manifest", "version-file",
                 "id-file"]):
            prof = seed_profile(
                "profile%d-exturrrr01-%s" % (30 + idx, form))
            id_dir = os.path.join(prof, "Default", "Extensions",
                                  crx_id)
            if form == "bad-json":
                os.makedirs(os.path.join(id_dir, "1.0_0"))
                open(os.path.join(id_dir, "1.0_0",
                                  "manifest.json"), "w").write(
                                      "{not json")
            elif form == "no-manifest":
                os.makedirs(os.path.join(id_dir, "1.0_0"))
            elif form == "version-file":
                os.makedirs(id_dir)
                open(os.path.join(id_dir, "1.0_0"), "w").write("f")
            else:
                os.makedirs(os.path.dirname(id_dir))
                open(id_dir, "w").write("f")
            json.dump({"extensions": {"settings": {}}},
                      open(os.path.join(prof, "Default",
                                        "Preferences"), "w"))
            shots = []
            if form == "bad-json":
                shots = [(11, "36-exturrrr01-bad-json-orphan.png")]
            elif form == "id-file":
                shots = [(11, "37-exturrrr01-id-file-orphan.png")]
            rc, out, hits, connects = launch(
                prof, display, proxy.port,
                url="onyx://extensions", hold=15,
                actions=["--actions-after=7|navigate|"
                         + install_crx17,
                         "--actions-after=10|scroll|1750",
                         "--actions-after=12|navigate|onyx://apps"],
                shots=shots)
            clean_run("exturrrr01-" + form, rc, out, connects)
            check("exturrrr01 %s: CRX signed A key B rejected"
                  % form,
                  "EXTENSION_ALREADY_NATIVE" in out
                  and "EXTENSION_INSTALLED" not in out,
                  [l for l in out.splitlines()
                   if "EXTENSION_" in l][:4])
            check("exturrrr01 %s: no extraction, no manual line"
                  % form,
                  not os.path.exists(os.path.join(prof,
                                                  "extensions"))
                  and not os.path.exists(os.path.join(
                      prof, "extensions.txt")))
            check("exturrrr01 %s: apps installed=0 "
                  "unregistered=1" % form,
                  "APPS_PAGE builtin=8 installed=0 "
                  "unregistered=1" in out,
                  [l for l in out.splitlines()
                   if "APPS_PAGE" in l][:2])

        # --- 33: EXTURRRR-01 يدوي B فوق يتيم فاسد ---
        prof34 = seed_profile("profile34-exturrrr01-manual")
        orphan34 = os.path.join(prof34, "Default", "Extensions",
                                crx_id, "1.0_0")
        os.makedirs(orphan34)
        open(os.path.join(orphan34, "manifest.json"), "w").write(
            "{not json")
        json.dump({"extensions": {"settings": {}}},
                  open(os.path.join(prof34, "Default",
                                    "Preferences"), "w"))
        manual34 = os.path.join(BASE, "exturrrr01-manual-key-b")
        h34 = write_ext(manual34, "EXTURRRR Manual Key B", "1.0",
                        "/hit-exturrrr01-manual", key=crx_key)
        open(os.path.join(prof34, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (manual34, h34))
        install34 = ("onyx://extensions?action=install&confirm=1"
                     "&path="
                     + urllib.parse.quote(manual34, safe=""))
        rc, out, hits, connects = launch(
            prof34, display, proxy.port, url=page, hold=17,
            actions=["--actions-after=7|navigate|onyx://extensions",
                     "--actions-after=9|scroll|1400",
                     "--actions-after=12|navigate|" + install34,
                     "--actions-after=14|navigate|onyx://apps"],
            shots=[(11, "38-exturrrr01-manual-over-bad-orphan.png")])
        clean_run("exturrrr01-manual", rc, out, connects)
        check("exturrrr01: manual over bad orphan one reason",
              out.count("blocked id=%s reason=id-collision-native"
                        % crx_id) == 1
              and "reason=disk-orphan-not-registered" not in out,
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l][:4])
        check("exturrrr01: manual over bad orphan not injected",
              hits.count("/hit-exturrrr01-manual") == 0, hits)
        check("exturrrr01: unpacked over bad orphan rejected",
              "EXTENSION_ALREADY_NATIVE" in out
              and "EXTENSION_INSTALLED" not in out
              and open(os.path.join(
                  prof34, "extensions.txt")).read().count("\n") == 1,
              [l for l in out.splitlines()
               if "EXTENSION_" in l][:4])
        check("exturrrr01: manual case apps 0/1",
              "APPS_PAGE builtin=8 installed=0 unregistered=1"
              in out,
              [l for l in out.splitlines() if "APPS_PAGE" in l][:2])

        # --- 34: EXTURRRRR-01 جذر Extensions ملف ---
        prof35 = seed_profile("profile35-exturrrrr01-root-file")
        os.makedirs(os.path.join(prof35, "Default"))
        json.dump({"extensions": {"settings": {}}},
                  open(os.path.join(prof35, "Default",
                                    "Preferences"), "w"))
        open(os.path.join(prof35, "Default", "Extensions"),
             "w").write("file")
        candidate35 = os.path.join(BASE, "exturrrrr01-unpacked")
        write_ext(candidate35, "EXTURRRRR Unpacked Key B", "1.0",
                  "/hit-exturrrrr01-unpacked", key=crx_key)
        install35 = ("onyx://extensions?action=install&confirm=1"
                     "&path="
                     + urllib.parse.quote(candidate35, safe=""))
        rc, out, hits, connects = launch(
            prof35, display, proxy.port,
            url="onyx://extensions", hold=18,
            actions=["--actions-after=6|navigate|"
                     + install_crx17,
                     "--actions-after=9|navigate|" + install35,
                     "--actions-after=12|scroll|1400",
                     "--actions-after=15|navigate|onyx://apps"],
            shots=[(13, "39-exturrrrr01-root-file-unpacked.png")])
        clean_run("exturrrrr01-root-file", rc, out, connects)
        check("exturrrrr01: CRX root-file rejected announced",
              "EXTENSION_EXTENSIONS_ROOT_INVALID" in out
              and out.count("EXTENSION_INSTALLED") == 1,
              [l for l in out.splitlines()
               if "EXTENSION_" in l][:4])
        check("exturrrrr01: no CRX extraction, unpacked line",
              not os.path.exists(os.path.join(prof35,
                                              "extensions"))
              and candidate35 in open(os.path.join(
                  prof35, "extensions.txt")).read())
        check("exturrrrr01: unpacked ready apps 1/0",
              "APPS_PAGE builtin=8 installed=1 "
              "unregistered=0" in out,
              [l for l in out.splitlines()
               if "APPS_PAGE" in l][:2])
        rc, out, hits, connects = launch(
            prof35, display, proxy.port, url=page, hold=15,
            actions=["--actions-after=7|navigate|"
                     "onyx://extensions",
                     "--actions-after=9|scroll|1400",
                     "--actions-after=12|navigate|onyx://apps"],
            shots=[(10, "40-exturrrrr01-unpacked-migrated.png")])
        clean_run("exturrrrr01-unpacked-migrated", rc, out,
                  connects)
        settings35, _ui35 = prefs_settings(prof35)
        check("exturrrrr01: unpacked migrated location=4 "
              "injected once, root still file",
              "EXT_REGISTRY migrated=1" in out
              and hits.count("/hit-exturrrrr01-unpacked") == 1
              and settings35.get(crx_id, {}).get(
                  "location") == 4
              and os.path.isfile(os.path.join(
                  prof35, "Default", "Extensions")),
              (hits, settings35.get(crx_id)))
        check("exturrrrr01: migrated apps 1/0",
              "APPS_PAGE builtin=8 installed=1 "
              "unregistered=0" in out,
              [l for l in out.splitlines()
               if "APPS_PAGE" in l][:2])

        # --- 35: جذر رابط لملف + يدوي تخطيط CRX ---
        prof36 = seed_profile("profile36-exturrrrr01-root-link")
        os.makedirs(os.path.join(prof36, "Default"))
        json.dump({"extensions": {"settings": {}}},
                  open(os.path.join(prof36, "Default",
                                    "Preferences"), "w"))
        root_target36 = os.path.join(prof36, "root-target")
        open(root_target36, "w").write("file")
        os.symlink(root_target36,
                   os.path.join(prof36, "Default", "Extensions"))
        layout36 = os.path.join(prof36, "extensions", crx_id,
                                "1.0")
        h36 = write_ext(layout36, "EXTURRRRR Layout Key B",
                        "1.0", "/hit-exturrrrr01-layout",
                        key=crx_key)
        open(os.path.join(prof36, "extensions.txt"), "w").write(
            "%s\t1\t%s\n" % (layout36, h36))
        rc, out, hits, connects = launch(
            prof36, display, proxy.port, url=page, hold=16,
            actions=["--actions-after=7|navigate|"
                     "onyx://extensions",
                     "--actions-after=9|scroll|1400",
                     "--actions-after=12|navigate|onyx://apps"],
            shots=[(11, "41-exturrrrr01-root-link-blocked.png")])
        clean_run("exturrrrr01-root-link", rc, out, connects)
        check("exturrrrr01: root-link layout blocked "
              "copy-failed preview=startup",
              out.count("blocked id=%s reason=copy-failed"
                        % crx_id) == 1
              and "migrated=0" in out,
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l][:4])
        check("exturrrrr01: root-link apps 0/1",
              "APPS_PAGE builtin=8 installed=0 "
              "unregistered=1" in out,
              [l for l in out.splitlines()
               if "APPS_PAGE" in l][:2])

        # --- 36-38: EXTURRRRR-02 محظور فوق يتيم فاسد ---
        for idx, (form, reason, hit) in enumerate([
                ("keyless", "manifest-key-missing",
                 "/hit-exturrrrr02-keyless"),
                ("version", "invalid-version",
                 "/hit-exturrrrr02-version"),
                ("prefs", "prefs-unreadable",
                 "/hit-exturrrrr02-prefs")]):
            prof = seed_profile(
                "profile%d-exturrrrr02-%s" % (37 + idx, form))
            orphan = os.path.join(prof, "Default",
                                  "Extensions", crx_id,
                                  "1.0_0")
            os.makedirs(orphan)
            open(os.path.join(orphan, "manifest.json"),
                 "w").write("{not json")
            if form == "prefs":
                open(os.path.join(prof, "Default",
                                  "Preferences"),
                     "w").write("{corrupt")
                manual = os.path.join(
                    BASE, "exturrrrr02-manual-key-b")
                h = write_ext(manual, "EXTURRRRR Manual Key B",
                              "1.0", hit, key=crx_key)
            else:
                json.dump({"extensions": {"settings": {}}},
                          open(os.path.join(
                              prof, "Default",
                              "Preferences"), "w"))
                manual = os.path.join(
                    prof, "extensions", crx_id,
                    "1.0" if form == "keyless" else "1..0")
                h = write_ext(
                    manual,
                    "EXTURRRRR Keyless Layout"
                    if form == "keyless"
                    else "EXTURRRRR Bad Version",
                    "1.0" if form == "keyless" else "1..0",
                    hit,
                    key=None if form == "keyless" else crx_key)
            open(os.path.join(prof, "extensions.txt"),
                 "w").write("%s\t1\t%s\n" % (manual, h))
            rc, out, hits, connects = launch(
                prof, display, proxy.port, url=page, hold=16,
                actions=["--actions-after=7|navigate|"
                         "onyx://extensions",
                         "--actions-after=9|scroll|1400",
                         "--actions-after=12|navigate|"
                         "onyx://apps"],
                shots=[(11, "%d-exturrrrr02-%s-disabled.png"
                        % (42 + idx, form))])
            clean_run("exturrrrr02-" + form, rc, out, connects)
            if form == "prefs":
                check("exturrrrr02 prefs: startup "
                      "prefs_unreadable announced",
                      "prefs_unreadable=1" in out,
                      [l for l in out.splitlines()
                       if "EXT_REGISTRY" in l][:4])
            else:
                check("exturrrrr02 %s: blocked %s one card"
                      % (form, reason),
                      out.count("blocked id=%s reason=%s"
                                % (crx_id, reason)) == 1
                      and "reason=disk-orphan" not in out,
                      [l for l in out.splitlines()
                       if "EXT_REGISTRY" in l][:4])
            check("exturrrrr02 %s: not injected" % form,
                  hits.count(hit) == 0, hits)
            check("exturrrrr02 %s: apps 0/1" % form,
                  "APPS_PAGE builtin=8 installed=0 "
                  "unregistered=1" in out,
                  [l for l in out.splitlines()
                   if "APPS_PAGE" in l][:2])

        # --- 39: EXTURRRRR-03 يتيم تحت prefs فاسدة ---
        prof40 = seed_profile("profile40-exturrrrr03-orphan")
        orphan40 = os.path.join(prof40, "Default",
                                "Extensions", crx_id, "1.0_0")
        os.makedirs(orphan40)
        open(os.path.join(orphan40, "manifest.json"),
             "w").write("{not json")
        open(os.path.join(prof40, "Default", "Preferences"),
             "w").write("{corrupt")
        install40 = ("onyx://extensions?action=install"
                     "&confirm=1&path="
                     + urllib.parse.quote(candidate35,
                                          safe=""))
        rc, out, hits, connects = launch(
            prof40, display, proxy.port,
            url="onyx://extensions", hold=17,
            actions=["--actions-after=6|navigate|" + install40,
                     "--actions-after=9|navigate|"
                     + install_crx17,
                     "--actions-after=11|scroll|1400",
                     "--actions-after=14|navigate|onyx://apps"],
            shots=[(12, "45-exturrrrr03-prefs-orphan.png")])
        clean_run("exturrrrr03-orphan", rc, out, connects)
        # Chromium نفسه يعيد كتابة Preferences الفاسدة
        # سليمة عند إقلاعه قبل أفعال الصفحة (مقاس حيًا:
        # أول تشغيلة 224/225)، فيصير رفض التثبيتين
        # بحجز اليتيم ALREADY_NATIVE لا
        # PREFS_UNREADABLE؛ حكم المعالج أثناء الفساد
        # نفسه مثبت وحدويًا. الثابت حيًا: إقلاعنا أعلن
        # prefs_unreadable=1، والتثبيتان مرفوضان
        # معلنًا بلا نجاح.
        check("exturrrrr03: startup prefs_unreadable and "
              "both installs rejected announced",
              "prefs_unreadable=1" in out
              and out.count("EXTENSION_PREFS_UNREADABLE")
              + out.count("EXTENSION_ALREADY_NATIVE") >= 2
              and "EXTENSION_INSTALLED" not in out,
              [l for l in out.splitlines()
               if "EXTENSION_" in l][:4])
        check("exturrrrr03: no extraction, no manual line",
              not os.path.exists(os.path.join(prof40,
                                              "extensions"))
              and not os.path.exists(os.path.join(
                  prof40, "extensions.txt")))
        check("exturrrrr03: orphan apps 0/1",
              "APPS_PAGE builtin=8 installed=0 "
              "unregistered=1" in out,
              [l for l in out.splitlines()
               if "APPS_PAGE" in l][:2])

        # --- 40: EXTURRRRRR-01 صياغات مسار التخطيط ---
        prof41 = seed_profile("profile41-exturrrrrr01-forms")
        os.makedirs(os.path.join(prof41, "Default"))
        json.dump({"extensions": {"settings": {}}},
                  open(os.path.join(prof41, "Default",
                                    "Preferences"), "w"))
        open(os.path.join(prof41, "Default", "Extensions"),
             "w").write("file")
        layout41 = os.path.join(prof41, "extensions", crx_id,
                                "1.0")
        write_ext(layout41, "EXTURRRRRR Layout Key B", "1.0",
                  "/hit-exturrrrrr01-layout", key=crx_key)
        os.symlink(os.path.join(prof41, "extensions"),
                   os.path.join(prof41, "ext-link"))
        forms41 = [
            layout41 + "/",
            os.path.join(prof41, "extensions", ".", crx_id,
                         "1.0"),
            os.path.join(prof41, "ext-link", crx_id, "1.0"),
        ]
        actions41 = [
            "--actions-after=%d|navigate|onyx://extensions"
            "?action=install&confirm=1&path=%s"
            % (6 + 3 * i, urllib.parse.quote(form, safe=""))
            for i, form in enumerate(forms41)]
        actions41 += ["--actions-after=15|scroll|1400",
                      "--actions-after=18|navigate|onyx://apps"]
        rc, out, hits, connects = launch(
            prof41, display, proxy.port,
            url="onyx://extensions", hold=21,
            actions=actions41,
            shots=[(14, "46-exturrrrrr01-forms-rejected.png")])
        clean_run("exturrrrrr01-forms", rc, out, connects)
        check("exturrrrrr01: layout forms rejected announced x3",
              out.count("EXTENSION_EXTENSIONS_ROOT_INVALID") == 3
              and "EXTENSION_INSTALLED" not in out,
              [l for l in out.splitlines()
               if "EXTENSION_" in l][:5])
        check("exturrrrrr01: no manual line, no migration promise",
              not os.path.exists(os.path.join(
                  prof41, "extensions.txt")))
        # PINPRRRR-02: شجرة يدوية صالحة بلا سطر بطاقة
        # محظورة معلنة واحدة، لا مثبتة ولا مخفية.
        check("exturrrrrr01: forms apps 0/1 manual-tree card",
              "APPS_PAGE builtin=8 installed=0 "
              "unregistered=1" in out,
              [l for l in out.splitlines()
               if "APPS_PAGE" in l][:2])

        # --- 41: مزروع بصياغة مكافئة copy-failed ---
        prof42 = seed_profile("profile42-exturrrrrr01-planted")
        os.makedirs(os.path.join(prof42, "Default"))
        json.dump({"extensions": {"settings": {}}},
                  open(os.path.join(prof42, "Default",
                                    "Preferences"), "w"))
        open(os.path.join(prof42, "Default", "Extensions"),
             "w").write("file")
        layout42 = os.path.join(prof42, "extensions", crx_id,
                                "1.0")
        h42 = write_ext(layout42, "EXTURRRRRR Planted Key B",
                        "1.0", "/hit-exturrrrrr01-planted",
                        key=crx_key)
        open(os.path.join(prof42, "extensions.txt"),
             "w").write("%s/\t1\t%s\n" % (layout42, h42))
        rc, out, hits, connects = launch(
            prof42, display, proxy.port, url=page, hold=16,
            actions=["--actions-after=7|navigate|"
                     "onyx://extensions",
                     "--actions-after=9|scroll|1400",
                     "--actions-after=12|navigate|onyx://apps"],
            shots=[(11, "47-exturrrrrr01-planted-blocked.png")])
        clean_run("exturrrrrr01-planted", rc, out, connects)
        check("exturrrrrr01: planted form blocked copy-failed",
              out.count("blocked id=%s reason=copy-failed"
                        % crx_id) == 1
              and "migrated=0" in out,
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l][:4])
        check("exturrrrrr01: planted manual hit once, kept",
              hits.count("/hit-exturrrrrr01-planted") == 1
              and os.path.exists(os.path.join(
                  prof42, "extensions.txt")), hits)
        check("exturrrrrr01: planted apps 0/1",
              "APPS_PAGE builtin=8 installed=0 "
              "unregistered=1" in out,
              [l for l in out.splitlines()
               if "APPS_PAGE" in l][:2])

        # --- 42-43: EXTURRRRRR-02 حجز سجلّي للتخطيط ---
        key_pem_c = os.path.join(BASE, "crx-key-c.pem")
        subprocess.run(["openssl", "genrsa", "-out",
                        key_pem_c, "2048"],
                       check=True, capture_output=True)
        der_c = subprocess.run(
            ["openssl", "pkey", "-in", key_pem_c, "-pubout",
             "-outform", "DER"], check=True,
            capture_output=True).stdout
        key_c = base64.b64encode(der_c).decode()
        id_c = "".join(
            chr(ord("a") + nib)
            for b in hashlib.sha256(der_c).digest()[:16]
            for nib in (b >> 4, b & 15))
        prof43 = seed_profile("profile43-exturrrrrr02-comp")
        os.makedirs(os.path.join(prof43, "Default"))
        json.dump({"extensions": {"settings": {crx_id: {
            "location": 5, "path": "/opt/component-b",
            "manifest": {"manifest_version": 3,
                         "name": "Component B",
                         "version": "1"}}}}},
            open(os.path.join(prof43, "Default",
                              "Preferences"), "w"))
        layout43 = os.path.join(prof43, "extensions", crx_id,
                                "1.0")
        h43 = write_ext(layout43, "EXTURRRRRR Layout B Key C",
                        "1.0", "/hit-exturrrrrr02-layout",
                        key=key_c)
        # يُزرع اليدوي أثناء الجلسة (حالة ما قبل إعادة
        # التشغيل التي تعرضها الصفحة): Ready معطّلًا
        # بلا حقن، وترحيله عند الإقلاع التالي وحده.
        proc, lines, reader_t = launch_bg(
            prof43, display, proxy.port, url=page, hold=27,
            actions=["--actions-after=15|navigate|"
                     "onyx://extensions",
                     "--actions-after=17|scroll|1400",
                     "--actions-after=20|navigate|onyx://apps",
                     "--actions-after=23|navigate|" + page],
            shots=[(19, "48-exturrrrrr02-ready-disabled.png")])
        time.sleep(9)
        open(os.path.join(prof43, "extensions.txt"),
             "w").write("%s\t1\t%s\n" % (layout43, h43))
        rc, out, hits, connects = finish_bg(
            proc, lines, reader_t, 27)
        clean_run("exturrrrrr02-before-restart", rc, out,
                  connects)
        check("exturrrrrr02: no migration/inject before restart",
              "EXT_REGISTRY migrated=0" in out
              and hits.count("/hit-exturrrrrr02-layout") == 0,
              (hits, [l for l in out.splitlines()
                      if "EXT_REGISTRY" in l][:4]))
        check("exturrrrrr02: ready counted installed apps 1/0",
              "APPS_PAGE builtin=8 installed=1 "
              "unregistered=0" in out,
              [l for l in out.splitlines()
               if "APPS_PAGE" in l][:2])
        check("exturrrrrr02: manual line kept for restart",
              layout43 in open(os.path.join(
                  prof43, "extensions.txt")).read())
        rc, out, hits, connects = launch(
            prof43, display, proxy.port, url=page, hold=16,
            actions=["--actions-after=7|navigate|"
                     "onyx://extensions",
                     "--actions-after=9|scroll|1400",
                     "--actions-after=12|navigate|onyx://apps"],
            shots=[(11, "49-exturrrrrr02-migrated.png")])
        clean_run("exturrrrrr02-after-restart", rc, out,
                  connects)
        settings43, _ui43 = prefs_settings(prof43)
        check("exturrrrrr02: migrated C location=1 hit once",
              "EXT_REGISTRY migrated=1" in out
              and hits.count("/hit-exturrrrrr02-layout") == 1
              and settings43.get(id_c, {}).get(
                  "location") == 1,
              (hits, settings43.get(id_c)))
        check("exturrrrrr02: migrated apps 1/0",
              "APPS_PAGE builtin=8 installed=1 "
              "unregistered=0" in out,
              [l for l in out.splitlines()
               if "APPS_PAGE" in l][:2])
        check("exturrrrrr02: manual line consumed",
              open(os.path.join(
                  prof43, "extensions.txt")).read() == "")
        # --- 44-46: CORE-EXT-PIN-POPUP مزامنة pin وفقاعة ---
        def seed_popup_profile(name, pinned):
            prof = seed_profile(name)
            native = os.path.join(prof, "Default", "Extensions",
                                  crx_id, "1.0_0")
            write_popup_ext(native, "Pin Popup Native", crx_key, port)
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
                "granted_permissions": granted}}}
            if pinned is not None:
                ext["toolbar"] = {"pinned_extensions": pinned}
            json.dump({"extensions": ext}, open(os.path.join(
                prof, "Default", "Preferences"), "w"))
            return prof

        def prefs_pinned(prof):
            return json.load(open(os.path.join(
                prof, "Default", "Preferences")))["extensions"] \
                .get("toolbar", {}).get("pinned_extensions", [])

        # 44: pin من صفحة الإضافات -> تفضيل Chromium،
        # يبقى بعد إعادة التشغيل، فكّه من الصفحة، ثم
        # زرع تفضيل أصلي (تغيير Chromium/المدير) ينعكس:
        # التبديل التالي يفكّه لا يثبّته من جديد.
        prof44 = seed_popup_profile("profile44-pin-page", None)
        pin44 = "onyx://extensions?action=native-pin&id=" + crx_id
        rc, out, hits, connects = launch(
            prof44, display, proxy.port, url="onyx://extensions",
            hold=15,
            actions=["--actions-after=7|navigate|" + pin44,
                     "--actions-after=9|scroll|1400"],
            shots=[(11, "50-pin-page-pinned.png")])
        clean_run("pin-page", rc, out, connects)
        check("pin-page: queued, shutdown syncs Chromium pref",
              ("EXTENSION_NATIVE_PIN_QUEUED id=%s pinned=1" % crx_id)
              in out
              and "EXT_PIN_SHUTDOWN" in out
              and "pin_applied=1" in out
              and prefs_pinned(prof44) == [crx_id],
              [l for l in out.splitlines() if "EXT_PIN" in l][:4])
        rc, out, hits, connects = launch(
            prof44, display, proxy.port, url="onyx://extensions",
            hold=15,
            actions=["--actions-after=7|scroll|1400",
                     "--actions-after=10|navigate|" + pin44,
                     "--actions-after=12|scroll|1400"],
            shots=[(9, "51-pin-page-restart.png")])
        clean_run("pin-restart-unpin", rc, out, connects)
        check("pin-restart: persisted, page unpin syncs pref empty",
              ("EXTENSION_NATIVE_PIN_QUEUED id=%s pinned=0" % crx_id)
              in out
              and "EXT_PIN_SHUTDOWN" in out
              and "pin_applied=1" in out
              and prefs_pinned(prof44) == [],
              [l for l in out.splitlines() if "EXT_PIN" in l][:4])
        prefs44 = json.load(open(os.path.join(
            prof44, "Default", "Preferences")))
        prefs44["extensions"]["toolbar"] = {
            "pinned_extensions": [crx_id]}
        json.dump(prefs44, open(os.path.join(
            prof44, "Default", "Preferences"), "w"))
        rc, out, hits, connects = launch(
            prof44, display, proxy.port, url="onyx://extensions",
            hold=13,
            actions=["--actions-after=7|navigate|" + pin44])
        clean_run("pin-native-reflect", rc, out, connects)
        check("pin-native: seeded Chromium pin reflected (toggle unpins)",
              ("EXTENSION_NATIVE_PIN_QUEUED id=%s pinned=0" % crx_id)
              in out and prefs_pinned(prof44) == [],
              [l for l in out.splitlines() if "EXT_PIN" in l][:4])

        # 45: فقاعة popup من أيقونة مثبتة: محتوى الإضافة
        # overlay لا نافذة مدير، نقر خارجي يغلق، إعادة
        # فتح وEscape يغلق.
        prof45 = seed_popup_profile("profile45-popup", [crx_id])
        rc, out, hits, connects = launch(
            prof45, display, proxy.port, url="onyx://extensions",
            hold=27,
            clicks=[(8, (1138, 52)), (14, (300, 500)),
                    (18, (1138, 52))],
            keys=[(23, "Escape")],
            shots=[(11, "52-popup-bubble.png"),
                   (16, "53-popup-outside-closed.png"),
                   (21, "54-popup-reopened.png"),
                   (25, "55-popup-escape-closed.png")])
        clean_run("popup-bubble", rc, out, connects)
        check("popup: bubble show/load content twice, no manager",
              out.count("EXT_POPUP show url=chrome-extension://"
                        + crx_id + "/popup.html") == 2
              and out.count("EXT_POPUP_LOAD code=200") == 2
              and hits.count("/popup-hit") == 2
              and "EXT_WINDOW show" not in out,
              (hits, [l for l in out.splitlines()
                      if "EXT_POPUP" in l][:6]))
        check("popup: outside click and Escape dismiss",
              "EXT_POPUP dismissed=outside" in out
              and "EXT_POPUP dismissed=escape" in out,
              [l for l in out.splitlines() if "EXT_POPUP" in l][:6])

        # 46: خاصة لا pin ولا popup ولا كتابة في العادية.
        before46 = prefs_pinned(prof45)
        rc, out, hits, connects = launch(
            prof45, display, proxy.port, url="onyx://extensions",
            hold=12, private=True, clicks=[(8, (1138, 52))],
            shots=[(10, "56-pin-popup-private.png")])
        clean_run("pin-popup-private", rc, out, connects)
        check("private: no popup/pin, normal pref unchanged",
              "EXT_POPUP show" not in out
              and "EXT_PIN " not in out
              and prefs_pinned(prof45) == before46,
              [l for l in out.splitlines()
               if "EXT_POPUP" in l or "EXT_PIN" in l][:4])
        # --- 47: PINP-01 decoy pinned_extensions ---
        def seed_decoy_profile(name, pinned):
            prof = seed_popup_profile(name, pinned)
            prefs = json.load(open(os.path.join(
                prof, "Default", "Preferences")))
            ext = prefs["extensions"]
            ext["other"] = {"toolbar": {"pinned_extensions": ["b" * 32]}}
            ext["settings"][crx_id]["manifest"]["description"] = \
                '"pinned_extensions": []'
            ordered = {"aaa_decoy": {"pinned_extensions": []},
                       "extensions": ext,
                       "zzz_decoy": {"pinned_extensions": [crx_id]}}
            json.dump(ordered, open(os.path.join(
                prof, "Default", "Preferences"), "w"))
            return prof

        prof47 = seed_decoy_profile("profile47-decoy-pinned", [crx_id])
        rc, out, hits, connects = launch(
            prof47, display, proxy.port, url="onyx://extensions",
            hold=16, clicks=[(8, (1165, 52))],
            actions=["--actions-after=11|menu-command|7201"],
            shots=[(10, "57-pinp01-decoy-menu.png")])
        clean_run("pinp01-decoy-unpin", rc, out, connects)
        check("pinp01: decoy before/after/inside, puzzle toggle unpins",
              "EXT_MENU items=1" in out
              and "pin_applied=1" in out
              and prefs_pinned(prof47) == [],
              [l for l in out.splitlines() if "EXT_PIN" in l][:4])
        prof47b = seed_decoy_profile("profile47b-decoy-unpinned", [])
        rc, out, hits, connects = launch(
            prof47b, display, proxy.port, url="onyx://extensions",
            hold=16, clicks=[(8, (1165, 52))],
            actions=["--actions-after=11|menu-command|7201"])
        clean_run("pinp01-decoy-pin", rc, out, connects)
        check("pinp01: decoy pinned list elsewhere, toggle pins",
              "pin_applied=1" in out
              and prefs_pinned(prof47b) == [crx_id],
              [l for l in out.splitlines() if "EXT_PIN" in l][:4])

        # --- 48: PINP-02 applied ضد أصلي أحدث ---
        prof48 = seed_popup_profile("profile48-applied-unpinned", [])
        open(os.path.join(prof48, "extensions-pin-pending.txt"),
             "w").write(crx_id + "\t1\tapplied\n")
        rc, out, hits, connects = launch(
            prof48, display, proxy.port, hold=12)
        clean_run("pinp02-applied-vs-native-unpin", rc, out, connects)
        check("pinp02: native unpin after applied stays unpinned",
              "pin_history_dropped=1" in out
              and prefs_pinned(prof48) == []
              and not os.path.exists(os.path.join(
                  prof48, "extensions-pin-pending.txt")),
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l or "EXT_PIN" in l][:4])
        prof48b = seed_popup_profile("profile48b-applied-pinned",
                                     [crx_id])
        open(os.path.join(prof48b, "extensions-pin-pending.txt"),
             "w").write(crx_id + "\t0\tapplied\n")
        rc, out, hits, connects = launch(
            prof48b, display, proxy.port, hold=12)
        clean_run("pinp02-applied-vs-native-pin", rc, out, connects)
        check("pinp02: native pin after applied-false stays pinned",
              "pin_history_dropped=1" in out
              and prefs_pinned(prof48b) == [crx_id],
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l or "EXT_PIN" in l][:4])
        prof48c = seed_popup_profile("profile48c-pending", [])
        open(os.path.join(prof48c, "extensions-pin-pending.txt"),
             "w").write(crx_id + "\t1\n")
        rc, out, hits, connects = launch(
            prof48c, display, proxy.port, hold=12)
        clean_run("pinp02-pending-still-applies", rc, out, connects)
        check("pinp02: pending intent still applies",
              "pin_applied=1" in out
              and prefs_pinned(prof48c) == [crx_id],
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l or "EXT_PIN" in l][:4])

        # --- 49: PINP-03 فساد Secure عند الخروج ---
        prof49 = seed_popup_profile("profile49-secure-corrupt", [])
        open(os.path.join(prof49, "extensions-pin-pending.txt"),
             "w").write(crx_id + "\t1\n")
        open(os.path.join(prof49, "extensions-pinned.txt"),
             "w").write(crx_id + "\n")
        # Secure فاسدة JSON يعزلها Chromium نفسه (.bad)
        # ويصلحها أثناء الجلسة فينجح حسم الخروج إعادةَ
        # محاولة (مقاس حيًا 302/303)؛ مجلد مكانها يبقى
        # غير مقروء حتى الخروج فيثبت الرفض حيًا.
        os.makedirs(os.path.join(
            prof49, "Default", "Secure Preferences"))
        rc, out, hits, connects = launch(
            prof49, display, proxy.port, hold=12)
        clean_run("pinp03-secure-corrupt", rc, out, connects)
        check("pinp03: corrupt Secure, shutdown writes/deletes nothing",
              "pin_shutdown_failed=prefs-unreadable" in out
              and "prefs_unreadable=1" in out
              and prefs_pinned(prof49) == []
              and open(os.path.join(
                  prof49, "extensions-pin-pending.txt")).read()
              == crx_id + "\t1\n"
              and open(os.path.join(
                  prof49, "extensions-pinned.txt")).read()
              == crx_id + "\n",
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l or "EXT_PIN" in l][:5])

        # --- 50: PINP-04 خردة/مكرر/legacy غير مؤهل ---
        prof50 = seed_popup_profile(
            "profile50-garbage", ["not-an-id", crx_id, crx_id])
        legacy50 = ("d" * 32) + "\r\n"
        open(os.path.join(prof50, "extensions-pinned.txt"),
             "wb").write(legacy50.encode())
        rc, out, hits, connects = launch(
            prof50, display, proxy.port, hold=12)
        clean_run("pinp04-garbage", rc, out, connects)
        # PINPRRR-02: يتيم legacy بلا حضور يُنظَّف
        # معلنًا كما يتيم التفضيل لا يبقى ببايتاته.
        check("pinp04: garbage kept, dup removed, legacy orphan dropped",
              "pin_migrated=0" in out
              and "pin_pref_deduped=1" in out
              and "pin_pref_garbage=1" in out
              and "pin_legacy_kept=0" in out
              and "pin_legacy_dropped=1" in out
              and ("pin_legacy_dropped id=%s reason=not-registered"
                   % ("d" * 32)) in out
              and prefs_pinned(prof50) == ["not-an-id", crx_id]
              and open(os.path.join(
                  prof50, "extensions-pinned.txt"), "rb").read()
              == b"",
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l or "pin_legacy" in l][:5])

        # --- 51: PINP-05 scrim مع تكبير/تصغير النافذة ---
        prof51 = seed_popup_profile("profile51-resize", [crx_id])
        rc, out, hits, connects = launch(
            prof51, display, proxy.port, url="onyx://extensions",
            hold=32, size=(900, 650),
            clicks=[(8, (758, 52)), (16, (1200, 700)),
                    (20, (1138, 52)), (27, (300, 500))],
            actions=["--actions-after=5|resize|900x650",
                     "--actions-after=12|resize|1280x800",
                     "--actions-after=24|resize|900x650"],
            shots=[(10, "58-pinp05-small-open.png"),
                   (14, "59-pinp05-enlarged-open.png"),
                   (22, "60-pinp05-reopened-large.png"),
                   (29, "61-pinp05-shrunk-closed.png")])
        clean_run("pinp05-resize", rc, out, connects)
        # CORE-EXT-POPUP-ADAPTIVE: عرض الفقاعة صار
        # مقاس محتواها لا 360 ثابتًا، فتأكيد x القديم
        # (bounds=78 عند 1279) كان أثر العرض الثابت.
        # البديل أقوى: كل إعادة موضعة تحمل عرض
        # المحتوى المقاس نفسه (أصغر من 360 لهذا
        # المحتوى) وx يتحرك بفرق عرض النافذة ~380
        # عند التكبير فتبقى ملتصقة بمرساتها.
        import re as _re51
        repos51 = [(int(a), int(b), int(c), int(d))
                   for a, b, c, d in _re51.findall(
                       r"EXT_POPUP repositioned bounds="
                       r"(\d+),(\d+),(\d+)x(\d+)", out)]
        sized51 = [(int(a), int(b)) for a, b in _re51.findall(
            r"EXT_POPUP resized content=\d+x\d+ "
            r"clamped=(\d+)x(\d+)", out)]
        check("pinp05: outside click closes after enlarge and shrink",
              out.count("EXT_POPUP show") == 2
              and out.count("EXT_POPUP dismissed=outside") == 2
              and "EXT_POPUP_SCRIM resized=1279x799" in out
              and "EXT_POPUP_SCRIM resized=900x650" in out
              and len(repos51) >= 2 and bool(sized51)
              and all(r[2] == sized51[0][0] and r[2] < 360
                      for r in repos51)
              and max(r[0] for r in repos51)
              - min(r[0] for r in repos51) >= 370,
              (repos51, sized51,
               [l for l in out.splitlines()
                if "EXT_POPUP" in l][:8]))

        # --- 52: PINP-06 puzzle يفتح popup غير المثبّتة ---
        prof52 = seed_popup_profile("profile52-puzzle-popup", [])
        rc, out, hits, connects = launch(
            prof52, display, proxy.port, url="onyx://extensions",
            hold=20, clicks=[(8, (1165, 52)), (13, (1000, 112))],
            shots=[(11, "62-pinp06-puzzle-menu.png"),
                   (16, "63-pinp06-puzzle-popup.png")])
        clean_run("pinp06-puzzle-popup", rc, out, connects)
        check("pinp06: puzzle name opens unpinned popup, stays unpinned",
              out.count("EXT_POPUP show url=chrome-extension://"
                        + crx_id + "/popup.html") == 1
              and hits.count("/popup-hit") == 1
              and "EXT_WINDOW show" not in out
              and prefs_pinned(prof52) == [],
              (hits, [l for l in out.splitlines()
                      if "EXT_POPUP" in l or "EXT_MENU" in l][:6]))

        # --- 53: PINP-06 يمين الأيقونة قائمة سياق ---
        prof53 = seed_popup_profile("profile53-context", [crx_id])
        rc, out, hits, connects = launch(
            prof53, display, proxy.port, url="onyx://extensions",
            hold=18, right_clicks=[(8, (1138, 52))],
            clicks=[(13, (1000, 148))],
            shots=[(11, "64-pinp06-context-menu.png")])
        clean_run("pinp06-context-unpin", rc, out, connects)
        check("pinp06: right-click context menu, unpin via menu",
              "EXT_CONTEXT_MENU" in out
              and "items=open,pin,manage,toggle,remove" in out
              and prefs_pinned(prof53) == [],
              [l for l in out.splitlines()
               if "EXT_CONTEXT" in l or "EXT_PIN" in l][:6])
        prof53b = seed_popup_profile("profile53b-context-remove",
                                     [crx_id])
        rc, out, hits, connects = launch(
            prof53b, display, proxy.port, url="onyx://extensions",
            hold=24, right_clicks=[(8, (1138, 52))],
            clicks=[(12, (1000, 269)), (17, (790, 132))],
            shots=[(10, "64b-pinp06-context-toggle.png"),
                   (15, "65-pinp06-remove-dialog.png"),
                   (20, "65b-pinp06-context-removed.png")])
        clean_run("pinp06-context-remove", rc, out, connects)
        settings53, _ui53 = prefs_settings(prof53b)
        check("pinp06: context remove native dialog, immediate, no queue",
              "EXT_CONTEXT_IMMEDIATE" in out
              and "action=remove" in out
              and "EXT_IMMEDIATE_RESULT" in out and "ok=1" in out
              and settings53.get(crx_id) in (None, {})
              and not os.path.exists(os.path.join(
                  prof53b, "Default", "Extensions", crx_id))
              and not os.path.exists(os.path.join(
                  prof53b, "extensions-pending.txt")),
              [l for l in out.splitlines()
               if "EXT_CONTEXT" in l or "EXT_IMMEDIATE" in l][:6])
        rc, out, hits, connects = launch(
            prof53b, display, proxy.port, hold=12)
        clean_run("pinp06-context-remove-restart", rc, out, connects)
        settings53, _ui53 = prefs_settings(prof53b)
        check("pinp06: immediate removal persists, no queue applied",
              settings53.get(crx_id) in (None, {})
              and "pending_applied=0" in out, list(settings53))

        # --- 54: PINP-06 أيقونة بلا popup ---
        prof54 = seed_profile("profile54-no-popup")
        native54 = os.path.join(prof54, "Default", "Extensions",
                                crx_id, "1.0_0")
        write_ext(native54, "No Popup Native", "1.0",
                  "/hit-no-popup", key=crx_key)
        manifest54 = json.load(open(os.path.join(
            native54, "manifest.json")))
        json.dump({"extensions": {
            "settings": {crx_id: {
                "location": 1, "path": crx_id + "/1.0_0",
                "manifest": manifest54}},
            "toolbar": {"pinned_extensions": [crx_id]}}},
            open(os.path.join(prof54, "Default", "Preferences"), "w"))
        rc, out, hits, connects = launch(
            prof54, display, proxy.port, url="onyx://extensions",
            hold=16, clicks=[(8, (1138, 52))],
            shots=[(11, "66-pinp06-no-popup.png")])
        clean_run("pinp06-no-popup", rc, out, connects)
        check("pinp06: no-popup icon declared, no silent manager",
              "EXT_ACTION_NO_POPUP" in out
              and "onclicked=unavailable-local" in out
              # PINPR-06: إعلان مرئي للمستخدم لا سجل فقط.
              and "EXT_ACTION_NOTICE kind=no-popup" in out
              and "visible=1" in out
              and "EXT_WINDOW show" not in out
              and "EXT_POPUP show" not in out,
              [l for l in out.splitlines()
               if "EXT_ACTION" in l or "EXT_WINDOW" in l][:4])

        # --- 55: إغلاق بإلغاء تفعيل/تبديل تبويب حيًا ---
        prof55 = seed_popup_profile("profile55-dismiss", [crx_id])
        rc, out, hits, connects = launch(
            prof55, display, proxy.port, url="onyx://extensions",
            hold=30, clicks=[(8, (1138, 52)), (17, (1138, 52))],
            keys=[(13, "ctrl+t")], focus_root=[20],
            shots=[(11, "67-pinp-dismiss-open.png"),
                   (15, "68-pinp-tab-switch-closed.png"),
                   (24, "69-pinp-deactivate-closed.png")])
        clean_run("pinp-dismiss-tab-deactivate", rc, out, connects)
        deact_ms = [float(l.split("ms]")[0].strip("[ "))
                    for l in out.splitlines()
                    if "EXT_POPUP dismissed=deactivate" in l]
        check("popup: tab switch and deactivate dismiss live",
              out.count("EXT_POPUP show") == 2
              and "EXT_POPUP dismissed=tab-switch" in out
              and deact_ms and deact_ms[0] < 28000,
              [l for l in out.splitlines() if "EXT_POPUP" in l][:8])
        # --- 56: PINPR-02 مصفوفة JSON حية ---
        # تكرار extensions وسيط آخره بلا pin عند الإقلاع:
        # قائمة الأول لا تُقرأ فيبدّل puzzle للتثبيت.
        prof56 = seed_popup_profile("profile56-dup-intermediate",
                                    [crx_id])
        prefs56 = json.load(open(os.path.join(
            prof56, "Default", "Preferences")))
        ext56 = prefs56["extensions"]
        dup56 = ('{"extensions":' + json.dumps(ext56) +
                 ',"extensions":{"settings":' +
                 json.dumps(ext56["settings"]) + "}}")
        open(os.path.join(prof56, "Default", "Preferences"),
             "w").write(dup56)
        rc, out, hits, connects = launch(
            prof56, display, proxy.port, url="onyx://extensions",
            hold=16, clicks=[(8, (1165, 52))],
            actions=["--actions-after=11|menu-command|7201"])
        clean_run("pinpr02-dup-intermediate", rc, out, connects)
        check("pinpr02: duplicate intermediate last wins live",
              "pin_applied=1" in out
              and prefs_pinned(prof56) == [crx_id],
              [l for l in out.splitlines() if "EXT_PIN" in l][:4])
        # UTF-8 فاسد/بديل وحيد/عمق زائد تُزرع منتصف
        # الجلسة: تبديل puzzle يرفض prefs-unreadable
        # بلا نية مكتوبة (حارس المضيف C++ حيًا).
        for tag, payload in [
                ("utf8", None), ("surrogate", None),
                ("depth", None)]:
            prof56x = seed_popup_profile(
                "profile56-" + tag, [crx_id])
            prefs_path56 = os.path.join(
                prof56x, "Default", "Preferences")
            good56 = open(prefs_path56, "rb").read()
            if tag == "utf8":
                bad56 = good56[:-1] + b',"x":"\xff\xfe"}'
            elif tag == "surrogate":
                bad56 = good56[:-1] + b',"x":"\\ud800"}'
            else:
                bad56 = (good56[:-1] + b',"x":' + b"[" * 150 +
                         b"]" * 150 + b"}")

            def write_bad(path=prefs_path56, data=bad56):
                open(path, "wb").write(data)

            rc, out, hits, connects = launch(
                prof56x, display, proxy.port,
                url="onyx://extensions", hold=15,
                writes=[(10.5, write_bad), (10.85, write_bad)],
                clicks=[(8, (1165, 52))],
                actions=["--actions-after=11|menu-command|7201"])
            clean_run("pinpr02-" + tag, rc, out, connects)
            check("pinpr02: " + tag +
                  " toggle refused, no pending written",
                  "EXT_PIN_TOGGLE_REFUSED prefs-unreadable" in out
                  and not os.path.exists(os.path.join(
                      prof56x, "extensions-pin-pending.txt")),
                  [l for l in out.splitlines()
                   if "EXT_PIN" in l][:4])

        # --- 57: PINPR-03 ختم مستقبلي باتجاهين ---
        future57 = int(time.time() * 1000) + 10 * 365 * 24 * 3600 * 1000
        prof57 = seed_popup_profile("profile57-future-startup", [])
        open(os.path.join(prof57, "extensions-pin-pending.txt"),
             "w").write(crx_id + "\t1\tapplied\t%d\n" % future57)
        rc, out, hits, connects = launch(
            prof57, display, proxy.port, hold=12)
        clean_run("pinpr03-future-startup", rc, out, connects)
        check("pinpr03: future applied does not override native unpin",
              "pin_history_dropped=1" in out
              and prefs_pinned(prof57) == [],
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l or "EXT_PIN" in l][:4])
        prof57b = seed_popup_profile("profile57b-future-shutdown",
                                     [crx_id])
        open(os.path.join(prof57b, "extensions-pin-pending.txt"),
             "w").write(crx_id + "\t0\tapplied\t%d\n" % future57)
        rc, out, hits, connects = launch(
            prof57b, display, proxy.port, hold=12)
        clean_run("pinpr03-future-shutdown", rc, out, connects)
        check("pinpr03: future applied-unpin does not unpin at shutdown",
              "pin_history_dropped=1" in out
              and prefs_pinned(prof57b) == [crx_id],
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l or "EXT_PIN" in l][:4])
        # داخل الهامش: تطبيق حي غير ملتزم يُحسم.
        prof57c = seed_popup_profile("profile57c-inside-tolerance",
                                     [])
        open(os.path.join(prof57c, "extensions-pin-pending.txt"),
             "w").write(crx_id + "\t1\tapplied\t%d\n"
                        % (int(time.time() * 1000) + 60000))
        rc, out, hits, connects = launch(
            prof57c, display, proxy.port, hold=12)
        clean_run("pinpr03-inside-tolerance", rc, out, connects)
        check("pinpr03: inside-tolerance applied still applies",
              "pin_applied=1" in out
              and prefs_pinned(prof57c) == [crx_id],
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l or "EXT_PIN" in l][:4])

        # --- 58: PINPR-04 أيقونة مثبّتة معطّلة ---
        prof58 = seed_popup_profile("profile58-disabled-pinned",
                                    [crx_id])
        prefs58 = json.load(open(os.path.join(
            prof58, "Default", "Preferences")))
        prefs58["extensions"]["settings"][crx_id][
            "disable_reasons"] = [1]
        json.dump(prefs58, open(os.path.join(
            prof58, "Default", "Preferences"), "w"))
        rc, out, hits, connects = launch(
            prof58, display, proxy.port, url="onyx://extensions",
            hold=34,
            clicks=[(8, (1138, 52)), (15, (300, 500)),
                    (18, (1165, 52)), (22, (1000, 112)),
                    (27, (300, 500))],
            right_clicks=[(29, (1138, 52))],
            shots=[(11, "70-pinpr04-disabled-notice.png"),
                   (20, "71-pinpr04-disabled-puzzle.png"),
                   (24, "72-pinpr04-disabled-puzzle-notice.png"),
                   (31, "73-pinpr04-disabled-context.png")])
        clean_run("pinpr04-disabled", rc, out, connects)
        check("pinpr04: disabled pinned icon notice, no blocked bubble",
              out.count("EXT_ACTION_DISABLED") >= 2
              and out.count(
                  "EXT_ACTION_NOTICE kind=disabled") >= 2
              and "EXT_POPUP show" not in out
              and "EXT_POPUP_LOAD" not in out
              and "EXT_WINDOW show" not in out
              and "items=open,pin,manage,toggle,remove" in out,
              [l for l in out.splitlines()
               if "EXT_ACTION" in l or "EXT_POPUP" in l][:6])

        # --- 59: PINPR-05 scrim قائمة بعد تكبير وزاوية ---
        prof59 = seed_popup_profile("profile59-menu-scrim", [crx_id])
        rc, out, hits, connects = launch(
            prof59, display, proxy.port, url="onyx://extensions",
            hold=36, size=(900, 650),
            clicks=[(8, (785, 52)), (15, (1200, 700)),
                    (19, (1165, 52)), (23, (881, 90)),
                    (27, (300, 500))],
            actions=["--actions-after=5|resize|900x650",
                     "--actions-after=11|resize|1280x800"],
            shots=[(10, "74-pinpr05-menu-small.png"),
                   (13, "75-pinpr05-menu-enlarged.png"),
                   (17, "76-pinpr05-menu-closed-new-region.png"),
                   (21, "77-pinpr05-menu-reopened.png"),
                   (25, "78-pinpr05-menu-corner-click.png")])
        clean_run("pinpr05-menu-scrim", rc, out, connects)
        check("pinpr05: menu scrim follows enlarge, corner id separate",
              "DARK_MENU_SCRIM resized=1279x799" in out
              and out.count("DARK_MENU kind=extensions "
                            "dismissed=outside") == 2,
              [l for l in out.splitlines()
               if "DARK_MENU" in l][:8])

        # --- 60: PINPR-06 خردة بلا محفز وlegacy خروج ---
        prof60 = seed_popup_profile(
            "profile60-garbage-only", ["not-an-id", crx_id, crx_id])
        rc, out, hits, connects = launch(
            prof60, display, proxy.port, hold=12)
        clean_run("pinpr06-garbage-only", rc, out, connects)
        check("pinpr06: garbage+dup announced at startup, dup cleaned",
              "pin_pref_garbage=1" in out
              and "pin_pref_deduped=1" in out
              and prefs_pinned(prof60) == ["not-an-id", crx_id],
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l][:4])
        prof60b = seed_popup_profile("profile60b-legacy-shutdown",
                                     [])
        open(os.path.join(prof60b, "extensions-pinned.txt"),
             "w").write(("d" * 32) + "\n")
        rc, out, hits, connects = launch(
            prof60b, display, proxy.port, hold=12)
        clean_run("pinpr06-legacy-shutdown", rc, out, connects)
        # PINPRRR-02: يتيم legacy يُنظَّف عند الإقلاع
        # معلنًا بمعرّفه وسببه، فلا باقي لحسم الخروج.
        check("pinpr06: legacy orphan dropped announced at startup",
              ("pin_legacy_dropped id=%s "
               "reason=not-registered" % ("d" * 32)) in out
              and "pin_legacy_dropped=1" in out
              and open(os.path.join(
                  prof60b, "extensions-pinned.txt")).read()
              == "",
              [l for l in out.splitlines()
               if "pin_legacy" in l][:5])
        # سياق بلا popup بنص كامل مرئي (لقطة).
        prof60c = seed_profile("profile60c-no-popup-context")
        native60 = os.path.join(prof60c, "Default", "Extensions",
                                crx_id, "1.0_0")
        write_ext(native60, "No Popup Native", "1.0",
                  "/hit-no-popup-ctx", key=crx_key)
        manifest60 = json.load(open(os.path.join(
            native60, "manifest.json")))
        json.dump({"extensions": {
            "settings": {crx_id: {
                "location": 1, "path": crx_id + "/1.0_0",
                "manifest": manifest60}},
            "toolbar": {"pinned_extensions": [crx_id]}}},
            open(os.path.join(prof60c, "Default", "Preferences"),
                 "w"))
        rc, out, hits, connects = launch(
            prof60c, display, proxy.port, url="onyx://extensions",
            hold=18, right_clicks=[(8, (1138, 52))],
            clicks=[(14, (300, 500))],
            shots=[(11, "79-pinpr06-no-popup-context.png")])
        clean_run("pinpr06-no-popup-context", rc, out, connects)
        check("pinpr06: no-popup context full label, no manager",
              "items=open,pin,manage,toggle,remove" in out
              and "popup=0" in out
              and "EXT_WINDOW show" not in out
              and "EXT_POPUP show" not in out,
              [l for l in out.splitlines()
               if "EXT_CONTEXT" in l][:4])

        # --- 61: PINPRR-01/02 فيض رقمي وشكل حيًا ---
        # تُزرع منتصف الجلسة قبل تبديل puzzle: المضيف
        # يرفض prefs-unreadable حيث يرفض Rust، بلا نية.
        for tag, mutate in [
                ("overflow", lambda b: b[:-1] + b',"x":1e999}'),
                ("overflow-neg", lambda b: b[:-1] + b',"x":-1e999}'),
                ("loc-float", lambda b: b.replace(
                    b'"location": 1', b'"location": 5.0', 1)),
                ("devmode-text", lambda b: b.replace(
                    b'"extensions": {',
                    b'"extensions": {"ui": '
                    b'{"developer_mode": "yes"}, ', 1))]:
            prof61 = seed_popup_profile("profile61-" + tag, [crx_id])
            prefs_path61 = os.path.join(
                prof61, "Default", "Preferences")
            bad61 = mutate(open(prefs_path61, "rb").read())

            def write_bad61(path=prefs_path61, data=bad61):
                open(path, "wb").write(data)

            rc, out, hits, connects = launch(
                prof61, display, proxy.port,
                url="onyx://extensions", hold=15,
                writes=[(10.5, write_bad61), (10.85, write_bad61)],
                clicks=[(8, (1165, 52))],
                actions=["--actions-after=11|menu-command|7201"])
            clean_run("pinprr61-" + tag, rc, out, connects)
            check("pinprr01/02: " + tag +
                  " toggle refused, no pending written",
                  "EXT_PIN_TOGGLE_REFUSED prefs-unreadable" in out
                  and not os.path.exists(os.path.join(
                      prof61, "extensions-pin-pending.txt")),
                  [l for l in out.splitlines()
                   if "EXT_PIN" in l][:4])

        # --- 62: PINPRR-03 اسم طويل جدًا بلا قص ---
        prof62 = seed_profile("profile62-long-name")
        native62 = os.path.join(prof62, "Default", "Extensions",
                                crx_id, "1.0_0")
        long_name = ("A Very Long Extension Name That Keeps "
                     "Going And Going Beyond Every Reasonable "
                     "Toolbar Width For Testing")
        write_ext(native62, long_name, "1.0", "/hit-long-name",
                  key=crx_key)
        manifest62 = json.load(open(os.path.join(
            native62, "manifest.json")))
        json.dump({"extensions": {
            "settings": {crx_id: {
                "location": 1, "path": crx_id + "/1.0_0",
                "manifest": manifest62}},
            "toolbar": {"pinned_extensions": [crx_id]}}},
            open(os.path.join(prof62, "Default", "Preferences"),
                 "w"))
        rc, out, hits, connects = launch(
            prof62, display, proxy.port, url="onyx://extensions",
            hold=30, clicks=[(8, (1138, 52)), (14, (300, 500)),
                             (24, (707, 170))],
            right_clicks=[(16, (1138, 52))],
            shots=[(11, "80-pinprr03-long-name-notice.png"),
                   (22, "81-pinprr03-long-name-remove.png")],
            actions=["--actions-after=19|menu-command|7603"])
        clean_run("pinprr03-long-name", rc, out, connects)
        check("pinprr03: long name notice+native remove dialog, cancel",
              "EXT_ACTION_NOTICE kind=no-popup" in out
              and "EXT_CONTEXT_IMMEDIATE" in out
              and "detail=cancelled" in out
              and "queued=1" not in out,
              [l for l in out.splitlines()
               if "EXT_ACTION" in l or "EXT_CONTEXT" in l][:6])

        # --- 63: PINPRR-04 قائمة تتبع مرساها ---
        prof63 = seed_popup_profile("profile63-menu-anchor",
                                    [crx_id])
        rc, out, hits, connects = launch(
            prof63, display, proxy.port, url="onyx://extensions",
            hold=24, size=(900, 650),
            clicks=[(8, (785, 52)), (17, (1200, 700))],
            actions=["--actions-after=5|resize|900x650",
                     "--actions-after=11|resize|1280x800"],
            shots=[(10, "82-pinprr04-menu-small.png"),
                   (14, "83-pinprr04-menu-follows-anchor.png")])
        clean_run("pinprr04-menu-anchor", rc, out, connects)
        repos63 = [l for l in out.splitlines()
                   if "repositioned x=" in l and "DARK_MENU" in l]
        check("pinprr04: dark menu follows anchor on resize",
              bool(repos63)
              and out.count("DARK_MENU kind=extensions "
                            "dismissed=outside") == 1,
              repos63[:4])

        # --- 64: PINPRR-04 يتيم مزال يُنظَّف معلنًا ---
        orphan64 = "d" * 32
        prof64 = seed_popup_profile("profile64-orphan-pin",
                                    [orphan64, crx_id])
        rc, out, hits, connects = launch(
            prof64, display, proxy.port, hold=12)
        clean_run("pinprr04-orphan-pin", rc, out, connects)
        check("pinprr04: orphan pin cleaned announced at startup",
              "pin_pref_dropped=1" in out
              and ("pin_pref_dropped id=%s reason=not-registered"
                   % orphan64) in out
              and prefs_pinned(prof64) == [crx_id],
              [l for l in out.splitlines()
               if "pin_pref_dropped" in l or "EXT_REGISTRY" in l][:5])

        # --- 65: PINPRRR-01 تعارض سجلين اتجاه واحد ---
        # Preferences location=1 وقائمة [crx] وSecure
        # location=5: Secure يدهس فلا سطح، وحسم
        # الإقلاع ينظّف القائمة معلنًا مكوّنًا.
        prof65 = seed_popup_profile("profile65-conflict", [crx_id])
        secure65 = os.path.join(prof65, "Default",
                                "Secure Preferences")
        json.dump({"extensions": {"settings": {crx_id: {
            "location": 5, "path": crx_id + "/1.0_0",
            "manifest": {"manifest_version": 3,
                         "name": "Pin Popup Native",
                         "version": "1.0", "key": crx_key}}}}},
            open(secure65, "w"))
        rc, out, hits, connects = launch(
            prof65, display, proxy.port, hold=12)
        clean_run("pinprrr01-conflict-startup", rc, out, connects)
        check("pinprrr01: Secure component wins, pref orphan dropped",
              "pin_pref_dropped=1" in out
              and ("pin_pref_dropped id=%s "
                   "reason=component-location" % crx_id) in out
              and prefs_pinned(prof65) == [],
              [l for l in out.splitlines()
               if "pin_pref_dropped" in l or "EXT_REGISTRY" in l][:5])
        # زرع التعارض منتصف الجلسة (Chromium يمسح بذرة
        # Secure غير المحمية داخل الجلسة): تبويب Rust
        # وpuzzle المضيف يريان غير مثبّت معًا فاتجاه
        # التبديل تثبيت في الطرفين، ونية pending=1
        # غير المؤهلة لا تصنع سطحًا يقلب الاتجاه.
        prefs65 = json.load(open(os.path.join(
            prof65, "Default", "Preferences")))
        prefs65["extensions"]["toolbar"] = {
            "pinned_extensions": [crx_id]}
        json.dump(prefs65, open(os.path.join(
            prof65, "Default", "Preferences"), "w"))

        def write_secure65():
            json.dump({"extensions": {"settings": {crx_id: {
                "location": 5, "path": crx_id + "/1.0_0",
                "manifest": {"manifest_version": 3,
                             "name": "Pin Popup Native",
                             "version": "1.0", "key": crx_key}}}}},
                open(secure65, "w"))

        pin65 = "onyx://extensions?action=native-pin&id=" + crx_id

        def clear_secure65():
            json.dump({}, open(secure65, "w"))

        # IMMRRRRRRR-02: إعادة زرع Secure قبل نقر
        # puzzle كانت سباقًا مع التزام Chromium الذي
        # يمسح البذرة غير المحمية داخل الجلسة (مقاس
        # بعينات ملف: location=5 عند 10.0 وغائب عند
        # 10.4 وقائمة عند ~10.7)؛ إن وقع المسح بعد
        # بناء القائمة أو قبل إعادة الزرع بقيت
        # البذرة فاختفت البطاقة items=0 بلا رفض —
        # سلوك منتج صحيح لحالة الملف، وعيب مزامنة
        # مجس لا منتج. الحسم الآن بيد المجس لا بجدول
        # التزام Chromium: زرع قبل فعل التبويب
        # (6 و8.5)، ثم مسح صريح قبل نقر puzzle
        # (9.8، حالة توافق ذاكرة Chromium فلا يعيد
        # التزامه البذرة) فتعود البطاقة items=1
        # حتميًا، ثم إعادة زرع قبل أمر التبديل
        # (12.5 و13.5) فيرفض puzzle معلنًا. التأكيد
        # أدناه كما هو حرفيًا بلا إضعاف.
        rc, out, hits, connects = launch(
            prof65, display, proxy.port, url="onyx://extensions",
            hold=18,
            writes=[(6, write_secure65), (8.5, write_secure65),
                    (9.8, clear_secure65), (12.5, write_secure65),
                    (13.5, write_secure65)],
            clicks=[(10.2, (1165, 52))],
            actions=["--actions-after=8|navigate|" + pin65,
                     "--actions-after=13|menu-command|7201"],
            shots=[(9.5, "86-pinprrrr03-tab-ineligible-notice.png"),
                   (11, "84-pinprrr01-conflict-menu.png")])
        clean_run("pinprrr01-conflict-direction", rc, out, connects)
        # PINPRRRR-03: نية تثبيت غير المؤهل تُرفض عند
        # الكتابة بإشعار مرئي صادق تبويبًا وpuzzle معًا
        # (مسح المجس الصريح قبل فتح القائمة يعيد
        # البطاقة حتميًا، وإعادة الزرع قبل الأمر تجعل
        # puzzle يرفض معلنًا؛ IMMRRRRRRR-02)، فلا نية
        # تبقى ولا إسقاط سجلّي بعد نجاح كاذب.
        check("pinprrrr03: tab and puzzle refuse ineligible visibly",
              ("EXTENSION_NATIVE_PIN_REJECTED reason=pin-ineligible"
               in out)
              and "EXT_PIN_TOGGLE_REFUSED pin-ineligible" in out
              and "EXT_ACTION_NOTICE kind=pin-ineligible" in out
              and "EXTENSION_NATIVE_PIN_QUEUED" not in out
              and ("EXT_PIN_DROPPED %s ineligible" % crx_id) not in out
              and ("EXT_PIN %s pinned" % crx_id) not in out
              and ("EXT_PIN %s unpinned" % crx_id) not in out
              and not os.path.exists(os.path.join(
                  prof65, "extensions-pin-pending.txt")),
              [l for l in out.splitlines()
               if "EXT_PIN" in l or "QUEUED" in l
               or "EXT_MENU" in l][:6])

        # --- 66: PINPRRR-01 Secure غير مقروء + legacy ---
        # سطح legacy من Preferences location=1 في
        # الطرفين: أيقونة مثبّتة تفتح popup، والحسم
        # مرفوض prefs-unreadable فلا تنظيف أعمى.
        prof66 = seed_popup_profile("profile66-secure-unreadable",
                                    [])
        open(os.path.join(prof66, "extensions-pinned.txt"),
             "w").write(crx_id + "\n")
        os.makedirs(os.path.join(
            prof66, "Default", "Secure Preferences"))
        rc, out, hits, connects = launch(
            prof66, display, proxy.port, url="onyx://extensions",
            hold=18, clicks=[(8, (1138, 52))],
            shots=[(11, "85-pinprrr01-secure-unreadable-legacy.png")])
        clean_run("pinprrr01-secure-unreadable", rc, out, connects)
        check("pinprrr01: legacy surface from Preferences, no blind resolve",
              "EXT_POPUP show url=chrome-extension://"
              + crx_id + "/popup.html" in out
              and "prefs_unreadable=1" in out
              and "pin_shutdown_failed=prefs-unreadable" in out
              and open(os.path.join(
                  prof66, "extensions-pinned.txt")).read()
              == crx_id + "\n",
              [l for l in out.splitlines()
               if "EXT_POPUP" in l or "EXT_PIN" in l
               or "EXT_REGISTRY" in l][:6])

        # --- 67: PINPRRR-02 يتيم legacy/حضور/معطلة ---
        prof67 = seed_popup_profile("profile67-legacy-orphan", [])
        prefs67 = json.load(open(os.path.join(
            prof67, "Default", "Preferences")))
        prefs67["extensions"]["settings"][crx_id]["state"] = 0
        prefs67["extensions"]["settings"][crx_id][
            "disable_reasons"] = [1]
        json.dump(prefs67, open(os.path.join(
            prof67, "Default", "Preferences"), "w"))
        orphan67 = "d" * 32
        present67 = "f" * 32
        present_dir67 = os.path.join(
            prof67, "Default", "Extensions", present67, "1.0_0")
        write_ext(present_dir67, "Present Disk", "1.0",
                  "/hit-present67")
        open(os.path.join(prof67, "extensions-pinned.txt"),
             "w").write("%s\n%s\n%s\njunk-line\n"
                        % (orphan67, present67, crx_id))
        open(os.path.join(prof67, "extensions-pin-pending.txt"),
             "w").write(orphan67 + "\t1\n")
        rc, out, hits, connects = launch(
            prof67, display, proxy.port, hold=12)
        clean_run("pinprrr02-legacy-orphan", rc, out, connects)
        check("pinprrr02: orphan dropped, present kept, disabled pinned",
              "pin_migrated=1" in out
              and "pin_dropped=1" in out
              and "pin_legacy_dropped=1" in out
              and ("pin_legacy_dropped id=%s "
                   "reason=not-registered" % orphan67) in out
              and "pin_legacy_kept=1" in out
              and ("pin_legacy_kept id=%s "
                   "reason=not-registered" % present67) in out
              and prefs_pinned(prof67) == [crx_id]
              and open(os.path.join(
                  prof67, "extensions-pinned.txt")).read()
              == present67 + "\njunk-line\n",
              [l for l in out.splitlines()
               if "pin_legacy" in l or "EXT_REGISTRY" in l][:6])
        # إعادة تثبيت اليتيم بعد تنظيفه لا تعيده مثبّتًا.
        orphan_dir67 = os.path.join(
            prof67, "Default", "Extensions", orphan67, "1.0_0")
        write_ext(orphan_dir67, "Reinstalled Orphan", "1.0",
                  "/hit-orphan67")
        manifest67 = json.load(open(os.path.join(
            orphan_dir67, "manifest.json")))
        prefs67 = json.load(open(os.path.join(
            prof67, "Default", "Preferences")))
        prefs67["extensions"]["settings"][orphan67] = {
            "location": 1, "path": orphan67 + "/1.0_0",
            "manifest": manifest67}
        json.dump(prefs67, open(os.path.join(
            prof67, "Default", "Preferences"), "w"))
        rc, out, hits, connects = launch(
            prof67, display, proxy.port, hold=12)
        clean_run("pinprrr02-legacy-reinstall", rc, out, connects)
        check("pinprrr02: reinstall after legacy cleanup not pinned",
              "pin_migrated=0" in out
              and prefs_pinned(prof67) == [crx_id]
              and open(os.path.join(
                  prof67, "extensions-pinned.txt")).read()
              == present67 + "\njunk-line\n",
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l][:4])

        # --- 68: PINPRRRR-01 حلقة Secure رفض الطرفين ---
        prof68 = seed_popup_profile("profile68-secure-loop", [crx_id])
        open(os.path.join(prof68, "extensions-pinned.txt"),
             "w").write(crx_id + "\n")
        secure68 = os.path.join(prof68, "Default",
                                "Secure Preferences")

        def write_loop68():
            if os.path.islink(secure68) or os.path.isfile(secure68):
                os.remove(secure68)
            elif os.path.isdir(secure68):
                shutil.rmtree(secure68)
            os.symlink(secure68, secure68)

        write_loop68()
        pin68 = "onyx://extensions?action=native-pin&id=" + crx_id
        rc, out, hits, connects = launch(
            prof68, display, proxy.port, url="onyx://extensions",
            hold=20,
            writes=[(6, write_loop68), (9.8, write_loop68),
                    (12.5, write_loop68)],
            clicks=[(10.2, (1165, 52))],
            actions=["--actions-after=8|navigate|" + pin68,
                     "--actions-after=13|menu-command|7201"],
            shots=[(9.5, "87-pinprrrr01-loop-tab-notice.png"),
                   (14.5, "88-pinprrrr01-loop-puzzle-notice.png")])
        clean_run("pinprrrr01-secure-loop", rc, out, connects)
        check("pinprrrr01: tab and puzzle refuse loop, no intent remains",
              "EXTENSION_NATIVE_PIN_REJECTED reason=prefs-unreadable"
              in out
              and "EXT_PIN_TOGGLE_REFUSED prefs-unreadable" in out
              and "EXT_ACTION_NOTICE kind=pin-unreadable" in out
              and "visible=1" in out
              and "EXTENSION_NATIVE_PIN_QUEUED" not in out
              and not os.path.exists(os.path.join(
                  prof68, "extensions-pin-pending.txt"))
              and open(os.path.join(
                  prof68, "extensions-pinned.txt")).read()
              == crx_id + "\n"
              and "pin_shutdown_failed=prefs-unreadable" in out,
              [l for l in out.splitlines()
               if "EXT_PIN" in l or "EXT_ACTION" in l][:8])

        # --- 69: PINPRRRR-02 حضور فاسد/صالح وبطاقة شجرة ---
        prof69 = seed_popup_profile("profile69-presence", [])
        invalid_disk69 = "d" * 32
        invalid_manual69 = "e" * 32
        corrupt_manual69 = "f" * 32
        valid_manual69 = "g" * 32
        valid_disk69 = "h" * 32
        os.makedirs(os.path.join(
            prof69, "Default", "Extensions", invalid_disk69))
        os.makedirs(os.path.join(prof69, "extensions"), exist_ok=True)
        open(os.path.join(prof69, "extensions", invalid_manual69),
             "w").write("x")
        corrupt_dir69 = os.path.join(
            prof69, "extensions", corrupt_manual69, "1.0")
        os.makedirs(corrupt_dir69)
        open(os.path.join(corrupt_dir69, "manifest.json"),
             "w").write("{bad")
        valid_manual_dir69 = os.path.join(
            prof69, "extensions", valid_manual69, "1.0")
        os.makedirs(valid_manual_dir69)
        open(os.path.join(valid_manual_dir69, "manifest.json"),
             "w").write(json.dumps({
                 "manifest_version": 3, "name": "Valid Manual Tree",
                 "version": "1.0"}))
        valid_disk_dir69 = os.path.join(
            prof69, "Default", "Extensions", valid_disk69, "1.0_0")
        write_ext(valid_disk_dir69, "Valid Disk", "1.0",
                  "/hit-valid69")
        legacy69 = [invalid_disk69, invalid_manual69,
                    corrupt_manual69, valid_manual69, valid_disk69]
        open(os.path.join(prof69, "extensions-pinned.txt"),
             "w").write("\n".join(legacy69) + "\njunk-line\n")
        rc, out, hits, connects = launch(
            prof69, display, proxy.port, url="onyx://extensions",
            hold=18,
            actions=["--actions-after=7|scroll|3200",
                     "--actions-after=11|navigate|onyx://apps"],
            shots=[(9, "89-pinprrrr02-presence-cards.png"),
                   (14, "90-pinprrrr02-presence-apps.png")])
        clean_run("pinprrrr02-presence", rc, out, connects)
        check("pinprrrr02: invalid presence cleaned, valid kept, cards shown",
              "pin_legacy_kept=2" in out
              and "pin_legacy_dropped=3" in out
              and all(("pin_legacy_dropped id=%s "
                       "reason=invalid-presence" % i) in out
                      for i in legacy69[:3])
              and all(("pin_legacy_kept id=%s "
                       "reason=not-registered" % i) in out
                      for i in legacy69[3:])
              and open(os.path.join(
                  prof69, "extensions-pinned.txt")).read()
              == valid_manual69 + "\n" + valid_disk69
              + "\njunk-line\n"
              and "APPS_PAGE" in out
              and "unregistered=5" in out,
              [l for l in out.splitlines()
               if "pin_legacy" in l or "APPS_PAGE" in l][:8])
        # إعادة تسجيل فاسد وصالح: الفاسد لا يعود
        # مثبّتًا والصالح المحفوظ يعود قصدًا وحده.
        prefs69 = json.load(open(os.path.join(
            prof69, "Default", "Preferences")))
        for reg69 in (invalid_disk69, valid_manual69):
            prefs69["extensions"]["settings"][reg69] = {
                "location": 1, "path": reg69 + "/1.0_0",
                "manifest": {"manifest_version": 3,
                             "name": "Reinstalled", "version": "1.0"}}
        json.dump(prefs69, open(os.path.join(
            prof69, "Default", "Preferences"), "w"))
        rc, out, hits, connects = launch(
            prof69, display, proxy.port, hold=12)
        clean_run("pinprrrr02-presence-reinstall", rc, out, connects)
        check("pinprrrr02: reinstall invalid not pinned, valid pinned",
              "pin_migrated=1" in out
              and prefs_pinned(prof69) == [valid_manual69],
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l][:4])

        # --- 70: PINPRRRR-03 سطح عكسي + بوابة applied ---
        prof70 = seed_popup_profile("profile70-reverse", [crx_id])
        prefs70 = json.load(open(os.path.join(
            prof70, "Default", "Preferences")))
        prefs70["extensions"]["settings"][crx_id]["location"] = 5
        json.dump(prefs70, open(os.path.join(
            prof70, "Default", "Preferences"), "w"))
        manifest70 = json.load(open(os.path.join(
            prof70, "Default", "Extensions", crx_id, "1.0_0",
            "manifest.json")))
        # PINPRRRRRR-01 تصليب قياس 70 بلا إضعاف عتبة:
        # زرع Secure ذري (مؤقت + replace فلا قراءة
        # جزئية أثناء الكتابة) وبمواعيد launch نفسها
        # (t0 واحد) قبل سطح puzzle وقبل فعل التبويب
        # مباشرة، بدل Timer يبدأ قبل الإقلاع بفارق
        # غير مقاس؛ بذرة Secure غير المحمية يمسحها
        # Chromium داخل الجلسة (حدّ إثبات باقٍ معلن).
        def atomic_write70(path, text):
            tmp70 = path + ".probe-tmp"
            open(tmp70, "w").write(text)
            os.replace(tmp70, path)

        def write_reverse70():
            atomic_write70(
                os.path.join(prof70, "Default",
                             "Secure Preferences"),
                json.dumps({"extensions": {"settings": {crx_id: {
                    "location": 1, "path": crx_id + "/1.0_0",
                    "manifest": manifest70}}}}))
        write_reverse70()
        pin70 = "onyx://extensions?action=native-pin&id=" + crx_id
        rc, out, hits, connects = launch(
            prof70, display, proxy.port, url="onyx://extensions",
            hold=18, clicks=[(8, (1165, 52))],
            writes=[(5, write_reverse70), (7.3, write_reverse70),
                    (9.5, write_reverse70), (11.3, write_reverse70)],
            actions=["--actions-after=12|navigate|" + pin70],
            shots=[(10, "91-pinprrrr03-reverse-menu.png")])
        clean_run("pinprrrr03-reverse", rc, out, connects)
        check("pinprrrr03: reverse surface visible pinned, tab unpins",
              "EXT_MENU items=1" in out
              and ("EXTENSION_NATIVE_PIN_QUEUED id=%s pinned=0"
                   % crx_id) in out
              and prefs_pinned(prof70) == [],
              [l for l in out.splitlines()
               if "EXT_MENU" in l or "EXT_PIN" in l][:6])
        # نية applied فعّالة لغير مؤهل تُزرع منتصف
        # الجلسة: بوابة المزامنة تسقطها معلنة حية.
        prof70b = seed_popup_profile("profile70b-applied-gate", [])
        secure70b = os.path.join(prof70b, "Default",
                                 "Secure Preferences")
        pending70b = os.path.join(
            prof70b, "extensions-pin-pending.txt")

        def write_applied70b():
            atomic_write70(
                secure70b,
                json.dumps({"extensions": {"settings": {crx_id: {
                    "location": 5, "path": crx_id + "/1.0_0",
                    "manifest": manifest70}}}}))
            atomic_write70(
                pending70b,
                "%s\t1\tapplied\t%d\n"
                % (crx_id, int(time.time() * 1000)))

        rc, out, hits, connects = launch(
            prof70b, display, proxy.port, url="onyx://extensions",
            hold=16,
            writes=[(6, write_applied70b), (7.5, write_applied70b),
                    (8.4, write_applied70b)],
            clicks=[(9, (1165, 52))],
            shots=[(11, "92-pinprrrr03-applied-gate.png")])
        clean_run("pinprrrr03-applied-gate", rc, out, connects)
        check("pinprrrr03: applied ineligible intent dropped live",
              ("EXT_PIN_DROPPED %s ineligible" % crx_id) in out
              and ("EXT_PIN %s pinned" % crx_id) not in out
              and not os.path.exists(pending70b),
              [l for l in out.splitlines()
               if "EXT_PIN" in l][:6])

        # --- 71: PINPRRRRR-01 pending رابط إلى
        # Preferences منتصف الجلسة، فكّ puzzle ---
        # كان ofstream المضيف يتبع الرابط فيفسد
        # Preferences حيًا (prefs_unreadable=1) وتضيع
        # نية الفكّ؛ التجسيد + الكتابة الذرية يحفظان
        # الهدف والنية معًا.
        prof71 = seed_popup_profile("profile71-alias-pending-prefs",
                                    [crx_id])
        prefs71 = os.path.join(prof71, "Default", "Preferences")
        pending71 = os.path.join(
            prof71, "extensions-pin-pending.txt")

        def plant_pending71():
            if os.path.lexists(pending71):
                os.remove(pending71)
            os.symlink(prefs71, pending71)

        rc, out, hits, connects = launch(
            prof71, display, proxy.port, url="onyx://extensions",
            hold=18, writes=[(6, plant_pending71)],
            clicks=[(8, (1165, 52))],
            actions=["--actions-after=12|menu-command|7201"],
            shots=[(10, "93-pinprrrrrr01-alias-puzzle-menu.png")])
        clean_run("pinprrrrrr01-alias-pending-prefs", rc, out,
                  connects)
        check("pinprrrrrr01: puzzle unpin via pending alias, "
              "Preferences intact, intent applied",
              "EXT_PIN_ALIAS materialized=1" in out
              and "prefs_unreadable=1" not in out
              and "EXT_PIN_TOGGLE_REFUSED" not in out
              and prefs_pinned(prof71) == []
              and not os.path.islink(prefs71),
              [l for l in out.splitlines()
               if "EXT_PIN" in l or "EXT_MENU" in l][:6])

        # --- 72: PINPRRRRR-01 Preferences رابط إلى
        # ملف آخر عند الإقلاع + نية فكّ قائمة ---
        # الهدف ملف لا يملكه Chromium: Secure يعيد
        # Chromium كتابته بحمايته (super_mac) أثناء
        # الجلسة فحرفية هدفه تُثبت وحدويًا لا حيًا
        # (جولة أولى 403/405 بحمرتي هذا الخلط).
        prof72 = seed_popup_profile("profile72-alias-prefs-other",
                                    [crx_id])
        prefs72 = os.path.join(prof72, "Default", "Preferences")
        other72 = os.path.join(prof72, "other.txt")
        prefs72_bytes = open(prefs72, "rb").read()
        open(other72, "wb").write(prefs72_bytes)
        os.remove(prefs72)
        os.symlink(other72, prefs72)
        open(os.path.join(prof72, "extensions-pin-pending.txt"),
             "w").write(crx_id + "\t0\n")
        rc, out, hits, connects = launch(
            prof72, display, proxy.port, hold=12)
        clean_run("pinprrrrrr01-alias-prefs-other", rc, out,
                  connects)
        check("pinprrrrrr01: startup materializes Preferences "
              "alias, target byte-identical, unpin applied",
              "pin_alias_materialized=1" in out
              and open(other72, "rb").read() == prefs72_bytes
              and not os.path.islink(prefs72)
              and prefs_pinned(prof72) == [],
              [l for l in out.splitlines()
               if "EXT_REGISTRY" in l or "pin_alias" in l][:4])

        # --- 72ب: pending hardlink إلى legacy، فكّ
        # تبويب Rust بلا مساس legacy ---
        prof72b = seed_popup_profile(
            "profile72b-alias-pending-legacy-hard", [crx_id])
        legacy72b = os.path.join(
            prof72b, "extensions-pinned.txt")
        open(legacy72b, "w").write("junk-legacy\n")
        os.link(legacy72b, os.path.join(
            prof72b, "extensions-pin-pending.txt"))
        pin72b = ("onyx://extensions?action=native-pin&id="
                  + crx_id)
        rc, out, hits, connects = launch(
            prof72b, display, proxy.port, url="onyx://extensions",
            hold=16,
            actions=["--actions-after=8|navigate|" + pin72b],
            shots=[(11, "94-pinprrrrrr01-alias-tab-unpin.png")])
        clean_run("pinprrrrrr01-alias-pending-legacy-hard", rc,
                  out, connects)
        check("pinprrrrrr01: tab unpin via pending hardlink, "
              "legacy byte-identical, intent applied",
              ("EXTENSION_NATIVE_PIN_QUEUED id=%s pinned=0"
               % crx_id) in out
              and open(legacy72b).read() == "junk-legacy\n"
              and prefs_pinned(prof72b) == [],
              [l for l in out.splitlines()
               if "EXT_PIN" in l or "QUEUED" in l][:6])

        # --- 73: PINPRRRRR-02 إشعار رفض السياق باسم
        # الإضافة لا معرّفها الخام ---
        # أيقونة مثبّتة يُفتح سياقها ثم يُزرع تعارض
        # Secure مكوّنًا فيخرجها من Installed؛ الاسم
        # المحفوظ عند الفتح يظهر في إشعار الرفض.
        prof73 = seed_popup_profile("profile73-context-name",
                                    [crx_id])
        secure73 = os.path.join(
            prof73, "Default", "Secure Preferences")
        manifest73 = json.load(open(os.path.join(
            prof73, "Default", "Extensions", crx_id, "1.0_0",
            "manifest.json")))

        def write_conflict73():
            json.dump({"extensions": {"settings": {crx_id: {
                "location": 5, "path": crx_id + "/1.0_0",
                "manifest": manifest73}}}},
                open(secure73, "w"))

        rc, out, hits, connects = launch(
            prof73, display, proxy.port, url="onyx://extensions",
            hold=20, right_clicks=[(8, (1138, 52))],
            writes=[(10, write_conflict73),
                    (12.5, write_conflict73)],
            actions=["--actions-after=13|menu-command|7601"],
            shots=[(15, "95-pinprrrrrr02-context-name-notice.png")])
        clean_run("pinprrrrrr02-context-name", rc, out, connects)
        check("pinprrrrrr02: context refusal notice by name, "
              "no intent written",
              "EXT_CONTEXT_MENU id=%s pinned=1" % crx_id in out
              and "EXT_PIN_TOGGLE_REFUSED pin-ineligible" in out
              and "EXT_ACTION_NOTICE kind=pin-ineligible" in out
              and "visible=1" in out
              and not os.path.exists(os.path.join(
                  prof73, "extensions-pin-pending.txt")),
              [l for l in out.splitlines()
               if "EXT_CONTEXT" in l or "EXT_PIN" in l
               or "EXT_ACTION" in l][:6])

        # --- 74: PINPRRRRR-01 pending رابط إلى ملف
        # آخر تبويبًا: تثبيت يمضي والهدف حرفيًا ---
        prof74 = seed_popup_profile("profile74-alias-pending-other",
                                    [])
        other74 = os.path.join(prof74, "other.txt")
        open(other74, "w").write("sentinel-other\n")
        os.symlink(other74, os.path.join(
            prof74, "extensions-pin-pending.txt"))
        pin74 = ("onyx://extensions?action=native-pin&id="
                 + crx_id)
        rc, out, hits, connects = launch(
            prof74, display, proxy.port, url="onyx://extensions",
            hold=16,
            actions=["--actions-after=8|navigate|" + pin74],
            shots=[(11, "96-pinprrrrrr01-alias-tab-pin.png")])
        clean_run("pinprrrrrr01-alias-pending-other", rc, out,
                  connects)
        check("pinprrrrrr01: tab pin via pending alias, "
              "target byte-identical, intent applied",
              ("EXTENSION_NATIVE_PIN_QUEUED id=%s pinned=1"
               % crx_id) in out
              and open(other74).read() == "sentinel-other\n"
              and prefs_pinned(prof74) == [crx_id],
              [l for l in out.splitlines()
               if "EXT_PIN" in l or "QUEUED" in l][:6])

        # --- 75-78: PINPRRRRRR-01 حد مالك 0600 حيًا ---
        # pending وlegacy رابطان إلى هدفين بصلاحيات
        # بلا بتّي مالك كاملين أو عادية محفوظة؛ كان
        # التجسيد يحفظ mode حرفيًا فيصير المجسَّد
        # مملوكًا لنا غير مقروء لمالكه (0044). خردة
        # في الهدفين تبقى بعد حسم النية فيبقى الملفان
        # قابلين لقياس صلاحياتهما بعد الخروج. عملية
        # المجس root: البتّات هنا حية، والقراءة
        # الفعلية كمالك nobody في الوحدات/المجس الخاص.
        for index75, (pending_mode75, legacy_mode75) in enumerate([
                (0o044, 0o004), (0o000, 0o200),
                (0o400, 0o644), (0o600, 0o640)]):
            prof75 = seed_popup_profile(
                "profile%d-mode-floor" % (75 + index75), [])
            pending75 = os.path.join(
                prof75, "extensions-pin-pending.txt")
            legacy75 = os.path.join(
                prof75, "extensions-pinned.txt")
            other_pending75 = os.path.join(
                prof75, "other-pending.txt")
            other_legacy75 = os.path.join(
                prof75, "other-legacy.txt")
            open(other_pending75, "w").write("junk-pending\n")
            os.chmod(other_pending75, pending_mode75)
            os.symlink(other_pending75, pending75)
            open(other_legacy75, "w").write("junk-legacy\n")
            os.chmod(other_legacy75, legacy_mode75)
            os.symlink(other_legacy75, legacy75)
            pin75 = ("onyx://extensions?action=native-pin&id="
                     + crx_id)
            rc, out, hits, connects = launch(
                prof75, display, proxy.port,
                url="onyx://extensions", hold=16,
                actions=["--actions-after=8|navigate|" + pin75],
                shots=[(11, "97-pinprrrrrr01-mode-floor.png")]
                if index75 == 0 else [])
            clean_run("pinprrrrrr01-mode-floor-%d" % (75 + index75),
                      rc, out, connects)
            mode75 = lambda path: os.stat(path).st_mode & 0o777
            check("pinprrrrrr01: tab pin via pending alias mode "
                  "%04o -> %04o, intent applied, target literal"
                  % (pending_mode75, pending_mode75 | 0o600),
                  ("EXTENSION_NATIVE_PIN_QUEUED id=%s pinned=1"
                   % crx_id) in out
                  and "EXT_PIN_TOGGLE_REFUSED" not in out
                  and prefs_pinned(prof75) == [crx_id]
                  and not os.path.islink(pending75)
                  and mode75(pending75) == (pending_mode75 | 0o600)
                  and open(pending75).read() == "junk-pending\n"
                  and mode75(other_pending75) == pending_mode75
                  and open(other_pending75).read()
                  == "junk-pending\n",
                  [l for l in out.splitlines()
                   if "EXT_PIN" in l or "QUEUED" in l][:6])
            check("pinprrrrrr01: legacy alias mode %04o -> %04o, "
                  "target literal"
                  % (legacy_mode75, legacy_mode75 | 0o600),
                  not os.path.islink(legacy75)
                  and mode75(legacy75) == (legacy_mode75 | 0o600)
                  and open(legacy75).read() == "junk-legacy\n"
                  and mode75(other_legacy75) == legacy_mode75
                  and open(other_legacy75).read() == "junk-legacy\n",
                  "legacy_mode=%04o target_mode=%04o"
                  % (mode75(legacy75), mode75(other_legacy75)))

        # --- 79-86: CORE-EXT-IMMEDIATE-ACTIONS ---
        def seed_immediate_profile(name, pinned):
            prof = seed_profile(name)
            native = os.path.join(prof, "Default", "Extensions",
                                  crx_id, "1.0_0")
            os.makedirs(native, exist_ok=True)
            manifest = {
                "manifest_version": 3, "name": "Immediate Native",
                "version": "1.0", "description": "immediate probe",
                "key": crx_key,
                "action": {"default_popup": "popup.html",
                           "default_title": "Immediate Native"},
                "options_page": "options.html",
                "host_permissions": ["http://127.0.0.1/*"],
                "background": {"service_worker": "bg.js"},
                "content_scripts": [{
                    "matches": ["http://127.0.0.1/*"],
                    "js": ["content.js"],
                    "run_at": "document_idle"}],
            }
            open(os.path.join(native, "manifest.json"), "w").write(
                json.dumps(manifest))
            open(os.path.join(native, "popup.html"), "w").write(
                "<html><body><h1>IMMEDIATE POPUP</h1>"
                "<script src='popup.js'></script></body></html>")
            open(os.path.join(native, "popup.js"), "w").write(
                "fetch('http://127.0.0.1:%d/popup-hit')"
                ".catch(()=>{});" % port)
            open(os.path.join(native, "options.html"), "w").write(
                "<html><body><h1>IMMEDIATE OPTIONS</h1>"
                "<script src='options.js'></script></body></html>")
            open(os.path.join(native, "options.js"), "w").write(
                "fetch('http://127.0.0.1:%d/options-hit')"
                ".catch(()=>{});" % port)
            open(os.path.join(native, "content.js"), "w").write(
                "fetch('http://127.0.0.1:%d/content-hit')"
                ".catch(()=>{});"
                "setInterval(()=>fetch('http://127.0.0.1:%d"
                "/content-tick').catch(()=>{}),1000);"
                % (port, port))
            open(os.path.join(native, "bg.js"), "w").write(
                "fetch('http://127.0.0.1:%d/sw-hit').catch(()=>{});"
                "setInterval(()=>fetch('http://127.0.0.1:%d"
                "/sw-tick').catch(()=>{}),1000);" % (port, port))
            granted = {"api": [],
                       "explicit_host": ["http://127.0.0.1/*"],
                       "manifest_permissions": [],
                       "scriptable_host": ["http://127.0.0.1/*"]}
            ext = {"settings": {crx_id: {
                "location": 1, "path": crx_id + "/1.0_0",
                "manifest": manifest,
                "active_permissions": granted,
                "granted_permissions": granted}}}
            if pinned is not None:
                ext["toolbar"] = {"pinned_extensions": pinned}
            json.dump({"extensions": ext}, open(os.path.join(
                prof, "Default", "Preferences"), "w"))
            return prof

        # 79: تبويب يعطّل مثبّتة: popup مفتوحة تُغلق،
        # أيقونة باقية بإشعار معطّلة، صفحة جديدة بلا حقن.
        prof79 = seed_immediate_profile("profile79-imm-tab-disable",
                                        [crx_id])
        disable79 = ("onyx://extensions?action=native-disable&id="
                     + crx_id)
        rc, out, hits, connects = launch(
            prof79, display, proxy.port, url=page, hold=34,
            clicks=[(8, (1138, 52)), (19, (1138, 52))],
            actions=["--actions-after=13|navigate|" + disable79,
                     "--actions-after=24|navigate|"
                     + page + "?after-disable",
                     "--actions-after=28|navigate|onyx://extensions",
                     "--actions-after=29|scroll|1400"],
            shots=[(10, "98-imm-popup-before-disable.png"),
                   (21, "99-imm-pinned-disabled-notice.png"),
                   (31, "100-imm-tab-disabled.png")])
        clean_run("imm-tab-disable", rc, out, connects)
        check("imm79: tab disable immediate, popup closed, no queue",
              "EXTENSION_NATIVE_DISABLE_REQUESTED" in out
              and "EXT_IMMEDIATE_RESULT" in out and "ok=1" in out
              and "EXT_POPUP dismissed=immediate-disable" in out
              and not os.path.exists(os.path.join(
                  prof79, "extensions-pending.txt")),
              [l for l in out.splitlines()
               if "EXT_IMMEDIATE" in l or "EXT_POPUP" in l][:6])
        check("imm79: popup/content once, disabled notice, sw ran",
              hits.count("/popup-hit") == 1
              and hits.count("/content-hit") == 1
              and hits.count("/sw-hit") >= 1
              and "EXT_ACTION_NOTICE kind=disabled" in out, hits)
        settings79, _ui79 = prefs_settings(prof79)
        check("imm79: prefs disabled at exit, pin kept",
              settings79[crx_id].get("disable_reasons") == [1]
              and prefs_pinned(prof79) == [crx_id],
              settings79[crx_id].get("disable_reasons"))

        # 80: تبويب يفعّل: حقن وpopup يعودان فورًا.
        enable80 = ("onyx://extensions?action=native-enable&id="
                    + crx_id)
        rc, out, hits, connects = launch(
            prof79, display, proxy.port, url=page, hold=24,
            clicks=[(18, (1138, 52))],
            actions=["--actions-after=9|navigate|" + enable80,
                     "--actions-after=14|navigate|"
                     + page + "?after-enable"],
            shots=[(20, "101-imm-popup-after-enable.png")])
        clean_run("imm-tab-enable", rc, out, connects)
        check("imm80: tab enable immediate, content+popup back",
              "EXTENSION_NATIVE_ENABLE_REQUESTED" in out
              and "EXT_IMMEDIATE_RESULT" in out and "ok=1" in out
              and hits.count("/content-hit") == 1
              and hits.count("/popup-hit") == 1
              and not os.path.exists(os.path.join(
                  prof79, "extensions-pending.txt")), hits)
        settings79, _ui79 = prefs_settings(prof79)
        check("imm80: prefs enabled at exit",
              not settings79[crx_id].get("disable_reasons"),
              settings79[crx_id].get("disable_reasons"))

        # 81: سياق الأيقونة يعطّل فوريًا.
        rc, out, hits, connects = launch(
            prof79, display, proxy.port, url=page, hold=24,
            right_clicks=[(8, (1138, 52))],
            clicks=[(12, (1000, 228))],
            actions=["--actions-after=18|navigate|"
                     + page + "?after-ctx-disable"],
            shots=[(15, "102-imm-context-disabled-notice.png")])
        clean_run("imm-context-disable", rc, out, connects)
        check("imm81: context toggle disables immediately",
              "EXT_CONTEXT_IMMEDIATE" in out
              and "action=disable" in out
              and "surface=context" in out and "ok=1" in out
              and "kind=immediate-disabled" in out
              and hits.count("/content-hit") == 1, hits)

        # 82: puzzle ثم سياقها يفعّل فوريًا.
        rc, out, hits, connects = launch(
            prof79, display, proxy.port, url=page, hold=26,
            clicks=[(8, (1165, 52)), (14, (1000, 228))],
            actions=["--actions-after=11|menu-command|7401",
                     "--actions-after=19|navigate|"
                     + page + "?after-puzzle-enable"],
            shots=[(10, "103-imm-puzzle-menu.png"),
                   (16, "104-imm-puzzle-enabled-notice.png")])
        clean_run("imm-puzzle-enable", rc, out, connects)
        check("imm82: puzzle context toggle enables immediately",
              "EXT_CONTEXT_IMMEDIATE" in out
              and "action=enable" in out and "ok=1" in out
              and "kind=immediate-enabled" in out
              and hits.count("/content-hit") == 1, hits)

        # 83: puzzle إزالة: إلغاء الحوار الأصلي يبقيها
        # عاملة، ثم تأكيده يحذف سجلًا وقرصًا وأسطحًا.
        rc, out, hits, connects = launch(
            prof79, display, proxy.port, url=page, hold=28,
            clicks=[(8, (1165, 52)), (14, (1000, 269)),
                    (19, (707, 132))],
            actions=["--actions-after=11|menu-command|7401",
                     "--actions-after=23|navigate|"
                     + page + "?after-cancel"],
            shots=[(17, "105-imm-puzzle-remove-dialog.png"),
                   (21, "106-imm-remove-cancelled-notice.png")])
        clean_run("imm-puzzle-remove-cancel", rc, out, connects)
        settings79, _ui79 = prefs_settings(prof79)
        check("imm83: native dialog cancel keeps extension working",
              "detail=cancelled" in out
              and "kind=immediate-cancelled" in out
              and crx_id in settings79
              and hits.count("/content-hit") == 2, hits)
        rc, out, hits, connects = launch(
            prof79, display, proxy.port, url="onyx://extensions",
            hold=26,
            clicks=[(8, (1165, 52)), (14, (1000, 269)),
                    (19, (790, 132))],
            actions=["--actions-after=11|menu-command|7401",
                     "--actions-after=22|scroll|1400"],
            shots=[(17, "107-imm-puzzle-remove-dialog2.png"),
                   (24, "108-imm-puzzle-removed.png")])
        clean_run("imm-puzzle-remove-confirm", rc, out, connects)
        settings79, _ui79 = prefs_settings(prof79)
        check("imm83: native dialog confirm removes registry+disk",
              "detail=removed" in out and "ok=1" in out
              and "kind=immediate-removed" in out
              and settings79.get(crx_id) in (None, {})
              and not os.path.exists(os.path.join(
                  prof79, "Default", "Extensions", crx_id))
              and not os.path.exists(os.path.join(
                  prof79, "extensions-pending.txt")),
              [l for l in out.splitlines()
               if "EXT_IMMEDIATE" in l][:4])
        rc, out, hits, connects = launch(
            prof79, display, proxy.port, url=page, hold=14)
        clean_run("imm-remove-restart", rc, out, connects)
        settings79, _ui79 = prefs_settings(prof79)
        check("imm83: removal persists restart, no injection/queue",
              settings79.get(crx_id) in (None, {})
              and "pending_applied=0" in out
              and hits.count("/content-hit") == 0, hits)

        # 84: خاص وS23 لا يصلان للمحرك ولا يغيّران عاديًا.
        prof84 = seed_immediate_profile("profile84-imm-private",
                                        [crx_id])
        rc, out, hits, connects = launch(
            prof84, display, proxy.port,
            url=("onyx://extensions?action=native-disable&id="
                 + crx_id),
            hold=14, private=True,
            shots=[(10, "109-imm-private-rejected.png")])
        clean_run("imm-private", rc, out, connects)
        settings84, _ui84 = prefs_settings(prof84)
        check("imm84: private disable rejected, normal untouched",
              "PRIVATE_ACTION_REJECTED" in out
              and "EXT_IMMEDIATE request" not in out
              and not settings84[crx_id].get("disable_reasons")
              and not os.path.exists(os.path.join(
                  prof84, "extensions-pending.txt")),
              [l for l in out.splitlines()
               if "EXTENSION_NATIVE" in l][:4])
        rc, out, hits, connects = launch(
            prof84, display, proxy.port,
            url="http://127.0.0.1:%d/attack" % port, hold=14,
            shots=[(10, "110-imm-s23-remove-blocked.png")])
        clean_run("imm-s23", rc, out, connects)
        settings84, _ui84 = prefs_settings(prof84)
        check("imm84: web remove attack blocked, no dialog/engine",
              "INTERNAL_BLOCKED_FROM_WEB" in out
              and "EXT_IMMEDIATE request" not in out
              and crx_id in settings84
              and not os.path.exists(os.path.join(
                  prof84, "extensions-pending.txt")), hits)

        # 85: طابور قديم كُتب أثناء الجلسة يمسحه نجاح
        # فوري لمعرّفه، والخردة حرفيًا.
        def write_stale85():
            open(os.path.join(prof84, "extensions-pending.txt"),
                 "wb").write(
                     ("disable\t%s\t1\njunk-line\r\n"
                      % crx_id).encode())
        rc, out, hits, connects = launch(
            prof84, display, proxy.port, url="onyx://extensions",
            hold=20, writes=[(10, write_stale85)],
            actions=["--actions-after=14|navigate|"
                     "onyx://extensions?action=native-disable&id="
                     + crx_id],
            shots=[(17, "111-imm-stale-queue-cleared.png")])
        clean_run("imm-stale-queue", rc, out, connects)
        check("imm85: immediate success clears stale queue line",
              "EXT_IMMEDIATE_RESULT" in out and "ok=1" in out
              and "cleared_pending=1" in out
              and open(os.path.join(
                  prof84, "extensions-pending.txt"), "rb").read()
              == b"junk-line\r\n",
              [l for l in out.splitlines()
               if "EXT_IMMEDIATE" in l][:4])


    finally:
        xvfb.terminate()
        srv.shutdown()
    failed = [r for r in RESULTS if not r[1]]
    print("SUMMARY %d/%d PASS" % (len(RESULTS) - len(failed),
                                  len(RESULTS)), flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
