#!/usr/bin/env python3
"""إثبات مرحلة 7 بتشغيل فعلي وتأكيدات PASS/FAIL.

Speedreader استخراج من صفحة حقيقية، Playlist كشف وسائط،
أخبار ملغاة نهائيًا (SPEC بند 40: اكتشاف/تأكيد/جلب RSS
مرفوضة معلنًا بلا كتابة ولا جلب ولو loopback)، ترجمة
وLeo على خدمة محلية يضبطها
المستخدم (خادم اختبار على 127.0.0.1، لا خدمة Brave)،
رفض مغلق لأسرار Sync/Leo عبر GET (REVSEC-01؛ نجاح
قناة POST/الجسم تغطيه اختبارات وحدة pages_stage7،
لا هذا السكربت)، حارس S23-01 على أسطح
مرحلة 7، وعزل خاصة. لقطات 1280x800 في stage7-shots/.
لا Brave ولا ويندوز ولا مفاتيح حقيقية هنا.
"""
import http.server
import json
import os
import re
import shutil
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
    for _v in ("ONYX_BIN", "ONYX_STAGE7_BIN",):
        _p = _o.environ.get(_v)
        if _p:
            return _verify(_p, _v)
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
HERE = os.path.dirname(os.path.abspath(__file__))
SHOTS = os.path.join(HERE, "stage7-shots")
PORT = 0  # منفذ عابر فريد لكل تشغيلة: لا تصادم فرق متوازية
PROFILE = "/tmp/onyx-stage7-profile-%d" % os.getpid()
PROFILE_B = "/tmp/onyx-stage7-profile-b-%d" % os.getpid()
FIX = "/tmp/onyx-stage7-fixtures-%d" % os.getpid()
REQUESTS = []
GETS = []
GET_TIMES = {}  # MTR-01: أول جلب لكل مسار (monotonic)

ARTICLE = """<!doctype html><html lang=ar dir=rtl><head><meta charset=utf-8>
<title>مقال اختبار مرحلة سبعة</title>
<link rel="alternate" type="application/rss+xml" href="/feed.xml">
<script>var noise="نص سكربت لا يجب أن يظهر في وضع القراءة أبدًا هنا";</script></head>
<body><nav><p>روابط تنقل طويلة لا يجب أن تظهر في نص المقال المستخرج هنا أبدًا</p></nav>
<header><p>ترويسة موقع طويلة يجب حذفها من الاستخراج تمامًا هنا الآن</p></header>
<article><h1>مقال اختبار مرحلة سبعة</h1>
<p>هذه فقرة أولى طويلة في المقال تشرح الفكرة الأساسية بوضوح كافٍ للقارئ وتضيف سياقًا مهمًا يساعد على فهم الموضوع من جوانبه المختلفة كلها دون حشو زائد أو إطالة مملة.</p>
<p>وهذه فقرة ثانية طويلة تضيف تفاصيل وأمثلة عملية تدعم الفكرة وتربطها بتجارب يومية يعرفها القارئ جيدًا حتى تصبح المعلومة قريبة وسهلة التطبيق في حياته اليومية.</p>
<h2>قسم فرعي مهم</h2>
<p>فقرة ثالثة طويلة في القسم الفرعي تختم المقال بخلاصة عملية يمكن تطبيقها مباشرة بعد القراءة وتترك القارئ بصورة كاملة وواضحة عن الفكرة وخطوات تنفيذها بهدوء.</p>
<ul><li>نقطة قائمة طويلة بما يكفي للظهور في وضع القراءة هنا اليوم</li></ul>
<video src="/clip.webm" controls width=640 height=360></video>
<audio src="/tone.mp3" controls></audio>
<a href="/live.m3u8">بث مباشر</a>
</article>
<footer><p>تذييل موقع طويل يجب حذفه من الاستخراج أيضًا هنا تمامًا</p></footer>
</body></html>"""

# رابطا الخبرين متميزان فعلًا: اختلاف fragment فقط
# (‎/article#2‎) يُنزع عند التطبيع في strip_secret_query_params
# ثم يُحذف الثاني بتكرار الرابط في parse_feed — سلوك
# مقصود ومختبَر وحدويًا، وكان سبب فشل RSS ‏1/2 القديم
# (عيب fixture لا جلب/دمج). التفصيل في
# docs/TEAM6-FIX2-NEWS-AR.md.
FEED_TEMPLATE = """<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"><channel><title>خلاصة اختبار</title>
<item><title>خبر أول من الخلاصة</title><link>http://127.0.0.1:%d/article</link>
<pubDate>Fri, 18 Dec 2026 07:00:00 GMT</pubDate>
<description>ملخص الخبر الأول</description></item>
<item><title>خبر ثانٍ من الخلاصة</title><link>http://127.0.0.1:%d/article-2</link>
<pubDate>Fri, 18 Dec 2026 08:00:00 GMT</pubDate>
<description>ملخص الخبر الثاني</description></item>
</channel></rss>"""

ATTACK = """<!doctype html><html><head><meta charset=utf-8><title>attack7</title>
</head><body><h1>external</h1>
<img src="onyx://news?action=add-feed&url=https://evil.example/feed.xml">
<iframe src="onyx://leo?action=clear&confirm=1"></iframe>
<script>
setTimeout(function(){location.href='onyx://playlist?action=clear&confirm=1';},500);
</script></body></html>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype="text/html; charset=utf-8"):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        path = urllib.parse.urlparse(self.path).path
        GETS.append(path)
        GET_TIMES.setdefault(path, time.monotonic())
        if path == "/article":
            self._send(ARTICLE)
        elif path == "/feed.xml":
            self._send(FEED_TEMPLATE % (PORT, PORT), "application/rss+xml; charset=utf-8")
        elif path == "/attack":
            self._send(ATTACK)
        elif path in ("/clip.webm", "/tone.mp3"):
            name = path[1:]
            ctype = "video/webm" if name.endswith(".webm") else "audio/mpeg"
            with open(os.path.join(FIX, name), "rb") as f:
                data = f.read()
            rng = self.headers.get("Range", "")
            if rng.startswith("bytes="):
                a, _, b = rng[6:].partition("-")
                start = int(a or 0)
                end = min(int(b) if b else len(data) - 1, len(data) - 1)
                self.send_response(206)
                self.send_header("Content-Range",
                                 "bytes %d-%d/%d" % (start, end, len(data)))
                data = data[start:end + 1]
            else:
                self.send_response(200)
            self.send_header("Content-Type", ctype)
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        else:
            self._send("ok")

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        raw = self.rfile.read(length) if length else b""
        try:
            payload = json.loads(raw.decode() or "{}")
        except Exception:
            payload = {}
        REQUESTS.append({
            "path": self.path,
            "auth": self.headers.get("Authorization", ""),
            "payload": payload,
        })
        if self.path == "/translate":
            q = payload.get("q", "")
            self._send(json.dumps(
                {"translatedText": "ترجمة خدمة محلية: " + q},
                ensure_ascii=False), "application/json; charset=utf-8")
        elif self.path == "/v1/chat/completions":
            self._send(json.dumps({"choices": [{"message": {
                "role": "assistant",
                "content": "جواب نموذج محلي من خدمة المستخدم"}}]},
                ensure_ascii=False), "application/json; charset=utf-8")
        else:
            self._send("{}", "application/json")


def run_host(display, args, shot=None, hold=10, profile=PROFILE):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=profile)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    if shot:
        time.sleep(max(1, hold - 3))
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
             "-video_size", "1280x800", "-i", display, "-frames:v", "1",
             os.path.join(SHOTS, shot)], env=env, check=False)
    try:
        out, _ = proc.communicate(timeout=hold + 40)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def read(name, profile=PROFILE):
    try:
        with open(os.path.join(profile, name)) as f:
            return f.read()
    except FileNotFoundError:
        return ""


RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(("PASS " if ok else "FAIL ") + name + (" | " + detail if detail else ""))


def main():
    global PORT
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    PORT = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    os.makedirs(SHOTS, exist_ok=True)
    for d in (PROFILE, PROFILE_B, FIX):
        shutil.rmtree(d, ignore_errors=True)
        os.makedirs(d)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\ngpc_enabled=true\n")
    with open(os.path.join(PROFILE, "bookmarks.txt"), "w") as f:
        f.write("موقع مزامنة\thttps://sync.example/\t\t1\n")
    # خدمة يضبطها المستخدم: خادم اختبار محلي فقط.
    with open(os.path.join(PROFILE, "stage7.txt"), "w") as f:
        f.write("translate_endpoint=http://127.0.0.1:%d/translate\n" % PORT)
        f.write("translate_target=ar\n")
        f.write("leo_endpoint=http://127.0.0.1:%d/v1/chat/completions\n" % PORT)
        f.write("leo_model=local-test-model\n")
        # REDS-02/REDSR-04: بوابة إرسال المساعد (SPEC
        # بند 37-ب: واجهة فقط بلا ادعاء خدمة، BYOM) فشل
        # مغلق بقرارات منفصلة: اتفاق أول استعمال +
        # تفعيل + موافقة صريحة. الـfixture لا يكتب أعلام
        # المنح في الملف؛ تُمنح من صفحة الخدمات بأفعالها
        # نفسها قبل إرسال Leo أدناه ويُتحقق أنها كُتبت
        # بفعل الصفحة. التأكيد كما هو: جواب عبر خدمة
        # المستخدم بالسياق والمفتاح غير مسجل.
    with open(os.path.join(PROFILE, "stage7-keys.txt"), "w") as f:
        f.write("leo_key=local-test-key-not-real\n")
    with open(os.path.join(PROFILE_B, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n")
    # MTR-01: المقطع 20ث لا 8ث — الاستخراج عند 10ث من فتح
    # النافذة، فمقطع 8ث ينتهي حتمًا قبل القياس على حمل
    # منخفض (paused=1 عند t=8.0 رغم الجلب والتقدم، مراجعة
    # MTR مرتين). عيب تجهيزة لا تأخر منتج: بدء التشغيل
    # يُقاس صراحة أدناه (now-t) ويُشترط <=8ث، والتأكيد
    # الأصلي (جلب+t>=1+paused=0+muted=0) باقٍ ومقوّى
    # بـended=0 وt<dur-2.
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi",
         "-i", "testsrc=size=640x360:rate=15:duration=20",
         "-f", "lavfi", "-i", "sine=frequency=440:duration=20",
         "-c:v", "libvpx", "-b:v", "300k", "-c:a", "libopus",
         "-shortest", os.path.join(FIX, "clip.webm")], check=True)
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi",
         "-i", "sine=frequency=330:duration=20",
         os.path.join(FIX, "tone.mp3")], check=True)

    # REDSR-06: عرض فريد واسع المدى (كان 88+pid%6
    # يصطدم بفرق متوازية فيمسك عرض/بروفايل غيره:
    # CEF_INIT FAILED profile-in-use) مع انتظار مقبس X
    # فعليًا وتجربة التالي إن مات Xvfb، بدل نوم ثابت.
    xvfb = None
    display = None
    for attempt in range(20):
        cand = ":%d" % (200 + (os.getpid() + attempt * 37) % 300)
        if os.path.exists("/tmp/.X11-unix/X" + cand[1:]):
            continue
        proc = subprocess.Popen(
            ["Xvfb", cand, "-screen", "0", "1280x800x24"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(50):
            if os.path.exists("/tmp/.X11-unix/X" + cand[1:]):
                break
            if proc.poll() is not None:
                break
            time.sleep(0.1)
        if proc.poll() is None and os.path.exists(
                "/tmp/.X11-unix/X" + cand[1:]):
            xvfb, display = proc, cand
            break
        proc.terminate()
    if xvfb is None:
        raise RuntimeError("no free Xvfb display")
    base = ["--width=1280", "--height=800", "--lang=ar", "--no-restore"]
    try:
        def run(url, shot, hold=10, extra=None, profile=PROFILE):
            args = base + ["--profile-dir=" + profile,
                           "--hold-seconds=%d" % hold, "--url=" + url]
            if extra:
                args += extra
            return run_host(display, args, shot=shot, hold=hold,
                            profile=profile)

        # 1) S23-01 على أسطح مرحلة 7
        _, out = run("http://127.0.0.1:%d/attack" % PORT,
                     "01-attack-blocked.png", hold=9)
        check("S23-01 blocks web->stage7 actions",
              "INTERNAL_BLOCKED" in out and "evil.example" not in read("news-feeds.txt"))
        check("attack did not clear playlist/leo",
              "PLAYLIST_CLEARED" not in out and "LEO_CLEARED" not in out)

        # 2) Speedreader استخراج فعلي
        _, out = run("http://127.0.0.1:%d/article" % PORT,
                     "02-reader.png", hold=12,
                     extra=["--extract-after=4|reader|reader"])
        article = read("reader-article.txt")
        check("speedreader extracted readable article",
              "READER_EXTRACTED" in out and "readable=1" in out, out[-400:])
        check("reader text has article, no nav/script/footer noise",
              "فقرة أولى" in article and "روابط تنقل" not in article
              and "نص سكربت" not in article and "تذييل" not in article)

        # 3) Playlist كشف وسائط الصفحة
        _, out = run("http://127.0.0.1:%d/article" % PORT,
                     "03-playlist.png", hold=12,
                     extra=["--extract-after=4|playlist-detect|playlist"])
        pending = read("playlist-pending.txt")
        check("playlist detected page media pending confirmation",
              "PLAYLIST_DETECTED pending=" in out and "clip.webm" in pending
              and "tone.mp3" in pending and "live.m3u8" in pending
              and read("playlist.txt") == "",
              pending[:200])
        _, out = run("onyx://playlist?action=confirm-detected",
                     None, hold=9)
        playlist = read("playlist.txt")
        check("playlist confirmed media added",
              "PLAYLIST_CONFIRMED" in out and "clip.webm" in playlist
              and "tone.mp3" in playlist, out[-300:])

        # 4) أخبار ملغاة (SPEC بند 40، S900BR-01):
        # الاكتشاف/التأكيد/الجلب مرفوضة معلنًا، بلا
        # كتابة في pending/feeds/items وبلا أي جلب
        # /feed.xml ولو من loopback — لا قدرة ملغاة
        # يُطالب بها الاختبار بعد الآن.
        GETS.clear()
        _, out = run("http://127.0.0.1:%d/article" % PORT,
                     None, hold=12,
                     extra=["--extract-after=4|news-discover|news"])
        check("news cancelled clause40: discover rejected, "
              "nothing stored or fetched",
              "LOCAL_ONLY_CANCELLED kind=news-discover" in out
              and "NEWS_DISCOVERED" not in out
              and "feed.xml" not in read("news-pending.txt")
              and "feed.xml" not in read("news-feeds.txt")
              and GETS.count("/feed.xml") == 0,
              "gets=%s tail=%s" % (GETS, out[-300:]))
        _, out = run("onyx://news?action=confirm-discovered", None, hold=9)
        check("news cancelled clause40: confirm rejected, no feed added",
              "LOCAL_ONLY_CANCELLED page=news "
              "action=confirm-discovered" in out
              and "NEWS_CONFIRMED" not in out
              and "feed.xml" not in read("news-feeds.txt"), out[-300:])
        feed = urllib.parse.quote(
            "http://127.0.0.1:%d/feed.xml" % PORT, safe="")
        _, out = run("onyx://news?action=refresh&feed=" + feed,
                     "04-news.png", hold=12)
        items = read("news-items.txt")
        check("news cancelled clause40: refresh rejected, "
              "zero RSS fetch/items",
              "LOCAL_ONLY_CANCELLED page=news action=refresh" in out
              and "NEWS_FETCHED" not in out
              and GETS.count("/feed.xml") == 0
              and "خبر أول" not in items and "خبر ثانٍ" not in items,
              "gets=%s tail=%s" % (GETS, out[-300:]))

        # 5) ترجمة: استخراج نص الصفحة ثم خدمة المستخدم
        _, out = run("http://127.0.0.1:%d/article" % PORT,
                     None, hold=12,
                     extra=["--extract-after=4|translate-page|translate"])
        check("translate page text extracted",
              "TRANSLATE_PAGE_TEXT" in out and "lang=ar" in out, out[-300:])
        _, out = run("onyx://translate?action=service&text=hello+world",
                     "05-translate.png", hold=12)
        check("translate via user service",
              "TRANSLATE_SERVICE ok=1" in out
              and "ترجمة خدمة محلية: hello world" in read("translate-result.txt"),
              out[-300:])

        # 6) Leo: منح القرارات من صفحة الخدمات بأفعالها
        # (REDSR-04)، ثم سياق صفحة وخدمة المستخدم؛
        # المفتاح لا يُسجَّل.
        # REGR-06: المنح بنقر زر النموذج في صفحة الخدمات
        # نفسها (نقر فأرة موثوق من المضيف على مركز
        # الزر، click-form) لا بتنقّل لرابط فعل.
        grant_out = ""
        for action in ("accept-agreement", "enable", "consent"):
            # نقرة ثانية عند 7ث إن فاتت الأولى تحت الحمل؛
            # بعد المنح يتبدل النموذج (disable/revoke)
            # فلا تجد الثانية زرها ولا تنقض القرار.
            _, out = run("onyx://services?service=assistant",
                         None, hold=12,
                         extra=["--actions-after=4|click-form|"
                                + action,
                                "--actions-after=7|click-form|"
                                + action])
            grant_out += out
        stage7_cfg = read("stage7.txt")
        check("leo grants by real button clicks (REGR-06)",
              grant_out.count("TEST_CLICK_FORM x=") >= 3,
              grant_out[-300:])
        check("leo grants written by services page actions",
              "service_assistant_agreement=1" in stage7_cfg
              and "service_assistant_enabled=1" in stage7_cfg
              and "service_assistant_consent=1" in stage7_cfg
              and "SERVICES_DECISION service=assistant enabled=1 "
                  "consent=1" in grant_out,
              stage7_cfg[-300:])
        _, out = run("http://127.0.0.1:%d/article" % PORT,
                     None, hold=12,
                     extra=["--extract-after=4|leo-context|leo"])
        check("leo page context captured", "LEO_CONTEXT" in out, out[-300:])
        _, out = run("onyx://leo?action=send&use_context=1&text="
                     + urllib.parse.quote("لخص المقال"),
                     "06-leo.png", hold=12)
        chat = read("leo-chat.txt")
        leo_reqs = [r for r in REQUESTS if r["path"] == "/v1/chat/completions"]
        check("leo answered via user service with context",
              "LEO_SERVICE ok=1" in out
              and "جواب نموذج محلي" in chat
              and leo_reqs and leo_reqs[-1]["auth"] == "Bearer local-test-key-not-real"
              and "مقال اختبار" in json.dumps(leo_reqs[-1]["payload"],
                                              ensure_ascii=False),
              out[-300:])
        check("leo key never in host log", "local-test-key" not in out)

        # 7) مزامنة: سر في query مرفوض رفضًا مغلقًا
        # (REVSEC-01) تصديرًا واستيرادًا؛ التنفيذ بنموذج
        # POST فقط ونجاحه/رفض كلمة السر الخاطئة عبر قناة
        # الجسم تغطيه اختبارات وحدة pages_stage7.
        bundle = os.path.join(FIX, "bundle.txt")
        q = ("onyx://sync?action=export&confirm=1&path="
             + urllib.parse.quote(bundle, safe="")
             + "&passphrase=sync-test-passphrase")
        _, out = run(q, "07-sync.png", hold=10)
        check("sync export secret GET rejected closed",
              "SECRET_ACTION_REQUIRES_POST" in out
              and "SYNC_EXPORTED" not in out
              and not os.path.exists(bundle), out[-300:])
        check("S7-03 sync passphrase not in log/session/history",
              "sync-test-passphrase" not in out
              and "sync-test-passphrase" not in read("session.txt")
              and "sync-test-passphrase" not in read("history.txt"))
        q = ("onyx://sync?action=import&confirm=1&path="
             + urllib.parse.quote(bundle, safe="")
             + "&passphrase=sync-test-passphrase")
        _, out = run(q, None, hold=10, profile=PROFILE_B)
        check("sync import secret GET rejected closed",
              "SECRET_ACTION_REQUIRES_POST" in out
              and "SYNC_IMPORTED" not in out
              and "sync.example" not in read("bookmarks.txt", PROFILE_B),
              out[-300:])
        # كلمة سر خاطئة عبر GET لا تصل أصلًا لفحص فك
        # التشفير: الرفض المغلق يسبقه، فلا SYNC_IMPORT_REJECTED
        # هنا (ذلك مسار جسم POST في اختبارات الوحدة).
        q = ("onyx://sync?action=import&confirm=1&path="
             + urllib.parse.quote(bundle, safe="")
             + "&passphrase=wrong-passphrase-x")
        _, out = run(q, None, hold=10, profile=PROFILE_B)
        check("sync wrong-passphrase GET rejected before decrypt",
              "SECRET_ACTION_REQUIRES_POST" in out
              and "SYNC_IMPORTED" not in out
              and "wrong-passphrase-x" not in out, out[-300:])

        # 8) Tor/VPN/Rewards صفحات حد صريح + تشغيل Playlist
        _, out = run("onyx://tor", "08-tor.png", hold=9)
        check("tor status page opens (no fake Tor)",
              "TAB_OPENED" in out and "onyx://tor" in out)
        def media_state(out):
            m = re.search(r"MEDIA_STATE (video|audio) t=([0-9.]+) "
                          r"paused=(\d) muted=(\d) ready=(\d) "
                          r"ended=(\d) now=([0-9.]+) dur=([0-9.]+)", out)
            return m.groups() if m else None

        def media_timing(st, path, t0):
            # زمن بدء التشغيل التقديري من عمر الصفحة عند
            # الاستخراج ناقص موضع التشغيل؛ وتأخر أول جلب
            # من إطلاق العملية. قياس صريح لا انطباع.
            if not st:
                return "state=None"
            start_age = float(st[6]) - float(st[1])
            fetch = GET_TIMES.get(path, 0) - t0
            return ("start_age=%.2fs fetch_delay=%.2fs dur=%s "
                    "ended=%s" % (start_age, fetch, st[7], st[5]))

        def media_ok(st, path, t0):
            # MTRR-02: بوابة أضيق بدليل المراجعة
            # (start_age فيديو 1.58/1.66ث وصوت
            # 1.14/1.40ث؛ fetch ‏0.93/0.92 و0.90/0.92ث)
            # وأسوأ مدعى سابق تحت حمل 5.04 (start_age
            # ‏2.90ث وfetch ‏1.82ث): سقف 4ث للاثنين
            # بهامش حمل موثق فوق الأسوأ، وfetch مؤكَّد
            # برقمه لا مطبوع فقط. التأكيد الأصلي باقٍ.
            fetch = GET_TIMES.get(path, 0) - t0
            return (st is not None and float(st[1]) >= 1.0
                    and st[2] == "0" and st[3] == "0"
                    and st[5] == "0"
                    and float(st[1]) < float(st[7]) - 2.0
                    and float(st[6]) - float(st[1]) <= 4.0
                    and 0 < fetch <= 4.0)
        GETS.clear(); GET_TIMES.clear(); t0 = time.monotonic()
        _, out = run("onyx://playlist?play=0", "09-playlist-play.png",
                     hold=15, extra=["--extract-after=10|media-state|playlist"])
        st = media_state(out)
        check("S7-01 playlist video fetched and currentTime advances",
              "/clip.webm" in GETS and st is not None and st[0] == "video"
              and media_ok(st, "/clip.webm", t0),
              "gets=%s state=%s %s" % (GETS, st,
                                       media_timing(st, "/clip.webm", t0)))
        check("S7-01 player file path not in session/log",
              "playlist-player" not in read("session.txt")
              and "onyx://playlist" in read("session.txt"))
        GETS.clear(); GET_TIMES.clear(); t0 = time.monotonic()
        _, out = run("onyx://playlist?play=1", "10-playlist-audio.png",
                     hold=15, extra=["--extract-after=10|media-state|playlist"])
        st = media_state(out)
        check("S7-01 playlist audio fetched and currentTime advances",
              "/tone.mp3" in GETS and st is not None and st[0] == "audio"
              and media_ok(st, "/tone.mp3", t0),
              "gets=%s state=%s %s" % (GETS, st,
                                       media_timing(st, "/tone.mp3", t0)))

        # 9) عزل خاصة: إضافة مصدر ومزامنة من خاصة لا تمس العادية
        feeds_before = read("news-feeds.txt")
        _, out = run("onyx://news?action=add-feed&url="
                     + urllib.parse.quote("https://private.example/feed.xml",
                                          safe=""),
                     None, hold=9, extra=["--private"])
        check("private news add cancelled clause40, "
              "does not touch normal profile",
              "LOCAL_ONLY_CANCELLED page=news action=add-feed" in out
              and read("news-feeds.txt") == feeds_before
              and "private.example" not in read("news-feeds.txt"),
              out[-300:])
        _, out = run("onyx://sync?action=export&confirm=1&path="
                     + urllib.parse.quote(os.path.join(FIX, "priv.txt"),
                                          safe="")
                     + "&passphrase=sync-test-passphrase",
                     None, hold=9, extra=["--private"])
        # الرفض المغلق لسر GET يسبق حظر الخاصة
        # (SYNC_PRIVATE_BLOCKED مسار جسم POST)، فالمتوقع
        # هنا SECRET_ACTION_REQUIRES_POST ولا ملف حزمة.
        check("private sync secret GET rejected closed",
              "SECRET_ACTION_REQUIRES_POST" in out
              and "SYNC_EXPORTED" not in out
              and not os.path.exists(os.path.join(FIX, "priv.txt")),
              out[-300:])
        # 10) S7-03 كتابة رابط فعل داخلي يدويًا في شريط
        # العنوان (navigate-after يحاكي النص+التركيز+Enter):
        # فعل السر مرفوض مغلقًا حتى يدويًا، والسر لا يبقى
        # في سجل/جلسة/سجل تصفح، واللقطة تظهر الشريط
        # onyx://sync بلا query.
        manual_bundle = os.path.join(FIX, "manual-bundle.txt")
        manual_url = ("onyx://sync?action=export&confirm=1&path="
                      + urllib.parse.quote(manual_bundle, safe="")
                      + "&passphrase=manual-secret-xyz-123")
        _, out = run("onyx://newtab", "11-manual-secret.png", hold=12,
                     extra=["--navigate-after=4|" + manual_url])
        check("S7-03 manual secret action rejected closed",
              "SECRET_ACTION_REQUIRES_POST" in out
              and "SYNC_EXPORTED" not in out
              and not os.path.exists(manual_bundle),
              out[-300:])
        check("S7-03 manual secret not in log/session/history",
              "manual-secret-xyz-123" not in out
              and "manual-secret-xyz-123" not in read("session.txt")
              and "manual-secret-xyz-123" not in read("history.txt")
              and "passphrase=" not in read("session.txt"))
        # رابط ابتدائي بمفتاح Leo: مرفوض مغلقًا، فلا يُحفظ
        # المفتاح ولا يمس المحفوظ، ولا يظهر في سجل/جلسة.
        _, out = run("onyx://leo?action=save-config&endpoint="
                     + urllib.parse.quote(
                         "http://127.0.0.1:%d/v1/chat/completions" % PORT,
                         safe="")
                     + "&model=local-test-model&key=initial-secret-xyz-123",
                     None, hold=10)
        check("S7-03 initial-url key GET rejected, not saved/logged",
              "SECRET_ACTION_REQUIRES_POST" in out
              and "initial-secret-xyz-123" not in read("stage7-keys.txt")
              and "local-test-key-not-real" in read("stage7-keys.txt")
              and "initial-secret-xyz-123" not in out
              and "initial-secret-xyz-123" not in read("session.txt")
              and "initial-secret-xyz-123" not in read("history.txt"),
              out[-300:])
    finally:
        xvfb.terminate()
        server.shutdown()

    shots = sorted(os.listdir(SHOTS))
    print("shots:", shots)
    failed = [n for n, ok in RESULTS if not ok]
    print("RESULT %d PASS / %d FAIL" % (len(RESULTS) - len(failed),
                                        len(failed)))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
