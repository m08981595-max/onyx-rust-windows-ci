#!/usr/bin/env python3
"""WSGR-06: قياس تجاوز UDP/QUIC/DNS في عزل شبكة محلي
بلا شبكة حقيقية، IPv4 وIPv6 معًا وبتأكيدات قابلة
للفشل (كان IPv4 فقط ويطبع عدًّا ويرجع 0 دائمًا).
يُشغَّل داخل `unshare -rn` فقط: lo وحده مرفوع
بعنواني قياس v4/v6 ومسار افتراضي عبره في العائلتين،
والتقاط AF_PACKET على lo، فيُرى كل ما يحاول الخروج
(DNS UDP/TCP 53، وUDP/443 QUIC، وTCP SYN) ولا يصل
شيء لشبكة حقيقية أصلًا. ضابط موجب قبل المتصفح:
حزم DNS v4 وv6 وTCP SYN مصنوعة من المجس نفسه يجب
أن يراها الالتقاط، وإلا فالقياس فارغ لا أخضر.
السيناريو: صفحة إضافات داخلية فقط (بلا تنقّل
مستخدم) حتى تُنسب المحاولات لخلفية Chromium.
التأكيدات: صفر clients2/gvt1 في أسماء DNS، وأسماء
DNS الخارجية www.google.com وحده (باقٍ معلن وبند
40-د غير متحقق)، وصفر UDP/443 وصفر UDP خارجي غير
DNS وصفر TCP SYN خارجي، وسطر HOST_SWITCHES
بالمجموعة الأضيق (WSGR-05) وخروج نظيف وصفر
Check failed/FATAL. DNS لا يجيب في العزل فلا حكم
QUIC عند تنقّل مشروع متصل؛ QUIC/DNS نقل تصفح
مشروع عند التنقّل وبقاؤهما قرار عبد الله.

الاستعمال: unshare -rn python3 test-webstore-netns.py
[bin] [seconds] — يرفض العمل خارج عزل (فحص أن
المسار الافتراضي عبر lo وحده في العائلتين)."""
import collections
import ipaddress
import os
import shutil
import socket
import struct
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
    if len(_s.argv) > 1:
        if not _s.argv[1].strip():
            _fail("FAIL ONYX_BIN_REQUIRED: argv[1] is "
                  "empty/whitespace (no fallback; "
                  "IMMRRR-02)")
        if not _s.argv[1].strip().isdigit():
            return _verify(_s.argv[1], "argv[1]")
    print("FAIL ONYX_BIN_REQUIRED: set "
          "ONYX_BIN=<explicit binary> (no silent default; "
          "IMMRR-01)", flush=True)
    _s.exit(2)


BIN = _onyx_bin()
# IMMRR-01: ONYX_BIN + [seconds] أو argv[1]=bin وargv[2]=seconds.
SECONDS = (int(sys.argv[1]) if len(sys.argv) > 1
           and sys.argv[1].isdigit()
           else int(sys.argv[2]) if len(sys.argv) > 2 else 14)
BASE = "/tmp/onyx-wsgr-netns-%d" % os.getpid()
PACKETS = []
STOP = threading.Event()
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:300]) if detail else ""),
          flush=True)


def setup_lo():
    subprocess.run(["ip", "link", "set", "lo", "up"], check=True)
    subprocess.run(["ip", "addr", "add", "10.99.0.1/24",
                    "dev", "lo"], check=False)
    subprocess.run(["ip", "route", "add", "default", "dev", "lo"],
                   check=False)
    subprocess.run(["ip", "-6", "addr", "add", "fd99::1/64",
                    "dev", "lo"], check=False)
    subprocess.run(["ip", "-6", "route", "add", "default",
                    "dev", "lo"], check=False)
    ok = True
    for family in ([], ["-6"]):
        routes = subprocess.run(
            ["ip"] + family + ["route"], capture_output=True,
            text=True).stdout
        print("ROUTES", " ".join(family) or "v4",
              routes.strip().replace("\n", " | "), flush=True)
        # رفض خارج العزل: أي مسار افتراضي غير lo يعني
        # شبكة حقيقية محتملة فلا قياس.
        for line in routes.splitlines():
            if line.startswith("default") and "dev lo" not in line:
                print("REFUSE non-lo default route:", line)
                ok = False
    return ok


def dns_name_at(payload, offset):
    # اسم DNS عند إزاحة مع تتبع مؤشرات الضغط داخل
    # الرسالة نفسها؛ يعيد (الاسم, إزاحة ما بعد
    # الاسم في موضعه الأصلي) أو ("?", None).
    labels = []
    i = offset
    jumps = 0
    next_off = None
    while True:
        if i >= len(payload):
            return "?", None
        n = payload[i]
        if n == 0:
            if next_off is None:
                next_off = i + 1
            break
        if n & 0xC0 == 0xC0:
            if i + 1 >= len(payload) or jumps >= 8:
                return "?", None
            if next_off is None:
                next_off = i + 2
            target = ((n & 0x3F) << 8) | payload[i + 1]
            if target >= len(payload):
                return "?", None
            i = target
            jumps += 1
            continue
        if n > 63 or i + 1 + n > len(payload):
            return "?", None
        labels.append(payload[i + 1:i + 1 + n]
                      .decode("utf-8", "replace"))
        i += 1 + n
        if len(labels) > 32:
            return "?", None
    return (".".join(labels) or "?"), next_off


def dns_qname(payload):
    return dns_name_at(payload, 12)[0]


def dns_questions(payload):
    # WSJR-08: كل أسئلة DNS لا الأول وحده؛ سؤال
    # ثانٍ محظور/غير مقروء كان يمر أعمى. عدد
    # أسئلة شاذ أو مقطوع يضيف "?" فيفشل الفحص.
    if len(payload) < 12:
        return ["?"]
    qdcount = struct.unpack(">H", payload[4:6])[0]
    if qdcount == 0 or qdcount > 16:
        return ["?"]
    names = []
    off = 12
    for _ in range(qdcount):
        name, nxt = dns_name_at(payload, off)
        names.append(name)
        if nxt is None or nxt + 4 > len(payload):
            if name != "?":
                names.append("?")
            break
        off = nxt + 4
    return names


def parse_packet(data):
    # lo يعطي ترويسة Ethernet شكلية أو IP مباشرة
    # بحسب الالتقاط؛ جرّب الإزاحتين بفحص نسخة IP.
    for off in (14, 0):
        if len(data) <= off + 20:
            continue
        version = data[off] >> 4
        if version == 4:
            ihl = (data[off] & 0x0F) * 4
            proto = data[off + 9]
            src = socket.inet_ntoa(data[off + 12:off + 16])
            dst = socket.inet_ntoa(data[off + 16:off + 20])
            payload = data[off + ihl:]
        elif version == 6 and len(data) > off + 40:
            proto = data[off + 6]
            src = socket.inet_ntop(
                socket.AF_INET6, data[off + 8:off + 24])
            dst = socket.inet_ntop(
                socket.AF_INET6, data[off + 24:off + 40])
            payload = data[off + 40:]
            # ترويسات امتداد شائعة: تخطَّها حتى UDP/TCP.
            while proto in (0, 43, 60) and len(payload) >= 2:
                proto, ext_len = payload[0], (payload[1] + 1) * 8
                payload = payload[ext_len:]
            if proto == 44 and len(payload) >= 8:
                proto = payload[0]
                payload = payload[8:]
        else:
            continue
        sport = dport = 0
        flags = 0
        if proto in (6, 17) and len(payload) >= 4:
            sport, dport = struct.unpack(">HH", payload[:4])
        if proto == 6 and len(payload) >= 14:
            flags = payload[13]
        qname = ""
        qnames = ()
        if proto == 17 and dport == 53 and len(payload) > 20:
            qnames = tuple(dns_questions(payload[8:]))
            qname = qnames[0] if qnames else "?"
        elif proto == 6 and dport == 53 and len(payload) >= 20:
            # WSHR-04: طول ترويسة TCP من حقل data
            # offset لا افتراض 20 (خيارات TCP).
            # WSKR-06: مقطع واحد قد يحمل رسائل DNS
            # طولية متعددة؛ تُقرأ كلها، ومقطوعة/
            # صفرية/زائدة عن حد تضيف "?" فتفشل.
            # WSKRR-05: الحد 64 اسمًا بالضبط (كان
            # الفحص قبل القراءة يسمح بالـ65): الـ65
            # فأكثر يضيف "?" فيفشل، ولو قفزت رسالة
            # واحدة بعدة أسئلة فوق الحد.
            tcp_len = (payload[12] >> 4) * 4
            if 20 <= tcp_len <= len(payload):
                names = []
                off = tcp_len
                while off < len(payload):
                    if len(names) >= 64 or off + 2 > len(payload):
                        names.append("?")
                        break
                    msg_len = struct.unpack(
                        ">H", payload[off:off + 2])[0]
                    if (msg_len == 0
                            or off + 2 + msg_len > len(payload)):
                        names.append("?")
                        break
                    names.extend(dns_questions(
                        payload[off + 2:off + 2 + msg_len]))
                    if len(names) > 64:
                        names.append("?")
                        break
                    off += 2 + msg_len
                qnames = tuple(names)
                qname = qnames[0] if qnames else "?"
        if proto in (1, 58) and payload:
            # WSJR-08: نوع ICMP/ICMPv6 في خانة flags
            # فلا يمر echo كأنه ND نواة.
            flags = payload[0]
        return (version, proto, src, sport, dst, dport,
                flags, qname, qnames)
    return None


def capture():
    sock = socket.socket(socket.AF_PACKET, socket.SOCK_RAW,
                         socket.htons(0x0003))
    sock.bind(("lo", 0))
    sock.settimeout(0.5)
    while not STOP.is_set():
        try:
            data, _addr = sock.recvfrom(65535)
        except socket.timeout:
            continue
        except OSError:
            return
        pkt = parse_packet(data)
        if pkt:
            PACKETS.append(pkt)


def dns_query(name):
    qname = b"".join(
        bytes([len(part)]) + part.encode()
        for part in name.split(".")) + b"\x00"
    return (struct.pack(">HHHHHH", 0x1234, 0x0100, 1, 0, 0, 0)
            + qname + struct.pack(">HH", 1, 1))


def positive_controls():
    # ضابط موجب حي v4 DNS + TCP SYN لوجهة محلية على
    # lo خارجية التصنيف، ومحلل IPv6 بحزمة مصنوعة:
    # إرسال IPv6 خارجي من مقبس في هذه الخلية يُحذف/
    # يُعاد توجيهه قبل lo مقاسًا (وكيل خلية)، فلا
    # ضابط حي v6 ممكن هنا وحدّه موثق في الوثيقة —
    # صفر v6 للمتصفح مقيد بهذا الحد لا مطلق.
    # وجهة الضابط خادم DNS v4 من resolv.conf: داخل
    # العزل تخرج عبر lo فقط ولا تصل شبكة، وهي
    # الوجهة الخارجية الوحيدة التي لا يعيد وكيل
    # الخلية توجيهها مقاسًا (TEST-NET وغيرها تُحوَّل
    # لوكيل الخلية قبل lo).
    servers = []
    try:
        for line in open("/etc/resolv.conf"):
            parts = line.split()
            if len(parts) == 2 and parts[0] == "nameserver":
                servers.append(parts[1])
    except OSError:
        pass
    v4 = next((a for a in servers if ":" not in a), None)
    print("POSITIVE server v4=", v4, flush=True)
    if not v4:
        return False
    start = len(PACKETS)
    udp4 = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    udp4.connect((v4, 53))
    udp4.send(dns_query("wsgr-positive-v4.example"))
    time.sleep(0.3)
    udp4.send(dns_query("wsgr-positive-v4.example"))
    tcp = socket.socket()
    tcp.setblocking(False)
    try:
        tcp.connect((v4, 53))
    except (BlockingIOError, OSError):
        pass
    time.sleep(1.0)
    seen = PACKETS[start:]
    tcp.close()
    udp4.close()
    # WSHR-04 ضابط موجب حي لبروتوكول غير UDP/TCP:
    # ICMP echo خام لوجهة DNS نفسها عبر lo يجب أن
    # يراه الالتقاط proto=1 خارجيًا، فتأكيد صفر
    # proto-* ليس فارغًا. (GRE خام ترفضه الخلية
    # EPERM مقاسًا؛ محلله وتأكيده اصطناعيًا أدناه.)
    icmp_ok = False
    try:
        raw = socket.socket(socket.AF_INET, socket.SOCK_RAW,
                            socket.IPPROTO_ICMP)
        raw.sendto(struct.pack(">BBHHH", 8, 0, 0, 0x1234, 1)
                   + b"wshr", (v4, 0))
        raw.close()
        time.sleep(0.8)
        icmp_ok = any(p[1] == 1 and external(p[4])
                      for p in PACKETS[start:])
    except OSError as e:
        print("POSITIVE icmp err", e, flush=True)
    qnames = {p[7] for p in seen}
    syn = [p for p in seen if p[1] == 6 and p[6] & 0x02
           and not p[6] & 0x10 and p[5] == 53]
    # حزمة Ethernet+IPv6+UDP/DNS مصنوعة لمحلل
    # الالتقاط نفسه: نسخة/وجهة/منفذ/اسم يجب أن
    # تُقرأ كلها، وإلا فقياس v6 أعمى.
    dns = dns_query("wsgr-positive-v6.example")
    udp = struct.pack(">HHHH", 12345, 53, 8 + len(dns), 0) + dns
    ipv6 = (struct.pack(">IHBB", 0x60000000, len(udp), 17, 64)
            + socket.inet_pton(socket.AF_INET6, "fd99::1")
            + socket.inet_pton(socket.AF_INET6, "2001:db8::53"))
    frame = b"\x00" * 12 + struct.pack(">H", 0x86DD) + ipv6 + udp
    parsed = parse_packet(frame)
    v6_ok = (parsed is not None and parsed[0] == 6
             and parsed[1] == 17
             and parsed[4] == "2001:db8::53"
             and parsed[5] == 53
             and parsed[7] == "wsgr-positive-v6.example")
    # حزم مصنوعة لمحلل/تأكيد بروتوكولات أخرى:
    # GRE(47) وICMPv6(58) خارجيان يجب أن يُقرآ
    # proto-* ويفشل بهما other_protocols_ok، وTCP
    # DNS بخيارات (ترويسة 24) يجب أن يُقرأ اسمه.
    def eth_ipv4(proto, payload, dst="198.51.100.53"):
        total = 20 + len(payload)
        hdr = struct.pack(">BBHHHBBH", 0x45, 0, total, 1, 0,
                          64, proto, 0)
        hdr += socket.inet_aton("10.99.0.1")
        hdr += socket.inet_aton(dst)
        return b"\x00" * 12 + struct.pack(">H", 0x0800) + hdr + payload
    gre = parse_packet(eth_ipv4(47, b"\x00" * 24))
    icmp6_dns = dns_query("wsgr-positive-v6.example")
    ipv6_icmp = (struct.pack(">IHBB", 0x60000000, 8, 58, 64)
                 + socket.inet_pton(socket.AF_INET6, "fd99::1")
                 + socket.inet_pton(socket.AF_INET6,
                                    "2001:db8::53"))
    icmp6 = parse_packet(b"\x00" * 12
                         + struct.pack(">H", 0x86DD)
                         + ipv6_icmp + b"\x80" + b"\x00" * 7)
    tcp_dns = dns_query("clients2.google.com.")
    tcp_seg = (struct.pack(">HHII", 12345, 53, 1, 0)
               + bytes([0x60, 0x18]) + struct.pack(">HHH", 8192, 0, 0)
               + b"\x01\x01\x01\x01"
               + struct.pack(">H", len(tcp_dns)) + tcp_dns)
    tcp_opt = parse_packet(eth_ipv4(6, tcp_seg))
    # WSKR-06: رسالتا DNS طوليتان في مقطع TCP
    # واحد (www ثم clients2 محظورة) تُقرآن معًا،
    # وثانية مقطوعة/صفرية تضيف "?" فتفشل.
    def tcp_dns_seg(*msgs):
        body = b"".join(struct.pack(">H", len(m)) + m
                        for m in msgs)
        seg = (struct.pack(">HHII", 12345, 53, 1, 0)
               + bytes([0x50, 0x18])
               + struct.pack(">HHH", 8192, 0, 0) + body)
        return parse_packet(eth_ipv4(6, seg))
    tcp_two = tcp_dns_seg(dns_query("www.google.com"),
                          dns_query("clients2.google.com"))
    tcp_trunc = tcp_dns_seg(dns_query("www.google.com"),
                            dns_query("clients2.google.com")[:10])
    tcp_zero = tcp_dns_seg(dns_query("www.google.com"), b"")
    # WSKRR-05: حد 64 اسمًا بالضبط: 64 تُقرأ كلها
    # بلا "?"، و65 و66 يضيفان "?" فيفشلان، واسم
    # محظور في الموضع 65 لا يُخفى (يُستبدل بـ"?'
    # الفاشلة) بينما في الموضع 64 يُقرأ محظورًا،
    # ورسالة متعددة الأسئلة تقفز فوق الحد تفشل.
    def tcp_many(n_www, extra=None):
        msgs = [dns_query("www.google.com")] * n_www
        if extra:
            msgs.append(dns_query(extra))
        return tcp_dns_seg(*msgs)
    tcp_64 = tcp_many(64)
    tcp_65 = tcp_many(65)
    tcp_66 = tcp_many(66)
    tcp_hidden65 = tcp_many(64, "clients2.google.com")
    tcp_seen64 = tcp_many(63, "clients2.google.com")
    two_q_msg = (struct.pack(">HHHHHH", 0x1234, 0x0100,
                             2, 0, 0, 0)
                 + dns_query("www.google.com")[12:]
                 + dns_query("clients2.google.com")[12:])
    tcp_jump = tcp_dns_seg(
        *([dns_query("www.google.com")] * 63 + [two_q_msg]))
    tcp_limit_ok = (
        tcp_64 is not None and len(tcp_64[8]) == 64
        and "?" not in tcp_64[8]
        and tcp_65 is not None and "?" in tcp_65[8]
        and tcp_66 is not None and "?" in tcp_66[8]
        and tcp_hidden65 is not None
        and "?" in tcp_hidden65[8]
        and tcp_seen64 is not None
        and "clients2.google.com" in [
            normalize_qname(q) for q in tcp_seen64[8]]
        and tcp_jump is not None and "?" in tcp_jump[8])
    tcp_multi_ok = (
        tcp_limit_ok
        and tcp_two is not None
        and [normalize_qname(q) for q in tcp_two[8]]
        == ["www.google.com", "clients2.google.com"]
        and tcp_trunc is not None and "?" in tcp_trunc[8]
        and tcp_zero is not None and "?" in tcp_zero[8]
        and packet_kinds([tcp_two])[1].get(
            "clients2.google.com", 0) == 1)
    synth_ok = (
        gre is not None and gre[1] == 47
        and icmp6 is not None and icmp6[1] == 58
        and tcp_opt is not None
        and tcp_multi_ok
        and normalize_qname(tcp_opt[7]) == "clients2.google.com"
        and not other_protocols_ok(
            packet_kinds([gre])[0])
        and not other_protocols_ok(
            packet_kinds([icmp6])[0])
        and other_protocols_ok(
            packet_kinds([(4, 17, "10.99.0.1", 1,
                           "198.51.100.53", 53, 0,
                           "www.google.com")])[0]))
    # WSIR-06 ضوابط مصنوعة: اسم DNS مضغوط يشير
    # لاسم clients2 في الرسالة نفسها يجب أن يُقرأ
    # محظورًا، واسم مقطوع "?"، وحزمة mDNS
    # multicast وDNS link-local تُصنفان وتفشل
    # بهما تأكيدات الفئة المستبعدة.
    base_q = dns_query("clients2.google.com")
    comp = (struct.pack(">HHHHHH", 0x1234, 0x0100, 2, 0, 0, 0)
            + base_q[12:]
            + struct.pack(">HHH", 0xC00C, 1, 1))
    comp_name = dns_qname(comp)
    # سؤال ثانٍ مضغوط وحده: مؤشر لاسم في آخر الرسالة.
    comp2 = (struct.pack(">HHHHHH", 0x1234, 0x0100, 1, 0, 0, 0)
             + struct.pack(">HHH", 0xC012, 1, 1)
             + b"\x08clients2\x06google\x03com\x00")
    comp2_name = dns_qname(comp2)
    trunc_name = dns_qname(comp2[:14])
    mdns_pkt = (4, 17, "10.99.0.1", 5353, "224.0.0.251",
                5353, 0, "wsgr-mdns.local")
    ll_pkt = (6, 17, "fd99::1", 12345, "fe80::53", 53, 0,
              "www.google.com")
    nd_pkt = (6, 58, "fe80::1", 0, "ff02::1", 0, 135, "")
    echo6_pkt = (6, 58, "fd99::1", 0, "ff02::1", 0, 128, "")
    measure_pkt = (4, 17, "10.99.0.1", 12345, "10.99.0.2",
                   53, 0, "clients2.google.com")
    measure6_pkt = (6, 17, "fd99::1", 12345, "fd99::2",
                    53, 0, "clients2.google.com")
    # سؤال DNS ثانٍ محظور بعد www شرعي (WSJR-08).
    two_q = (struct.pack(">HHHHHH", 0x1234, 0x0100, 2, 0, 0, 0)
             + dns_query("www.google.com")[12:]
             + dns_query("clients2.google.com")[12:])
    two_q_names = dns_questions(two_q)
    wsir06_ok = (
        comp2_name == "clients2.google.com"
        and trunc_name == "?"
        and dst_class("224.0.0.251") == "multicast"
        and dst_class("fe80::53") == "link-local"
        and dst_class("ff02::1") == "multicast"
        and not excluded_class_ok(
            excluded_class_kinds([mdns_pkt]))
        and not excluded_class_ok(
            excluded_class_kinds([ll_pkt]))
        and excluded_class_ok(
            excluded_class_kinds([nd_pkt]))
        and not excluded_class_ok(
            excluded_class_kinds([echo6_pkt]))
        and dst_class("10.99.0.2") == "measure-net"
        and dst_class("fd99::2") == "measure-net"
        and not measure_net_ok(measure_net_kinds([measure_pkt]))
        and not measure_net_ok(measure_net_kinds([measure6_pkt]))
        and measure_net_ok({"measure-proto-58-type-1": 16})
        and not measure_net_ok({"measure-proto-58-type-128": 1})
        and two_q_names == ["www.google.com",
                            "clients2.google.com"]
        and packet_kinds([(4, 17, "10.99.0.1", 1,
                           "198.51.100.53", 53, 0, "")])[1]
        .get("?", 0) == 1)
    print("POSITIVE wsir06=", wsir06_ok, "comp=", comp_name,
          comp2_name, trunc_name, flush=True)
    print("POSITIVE seen=", seen, "qnames=", sorted(qnames),
          "tcp-syn=", len(syn), "v6-parse=", parsed,
          "icmp-live=", icmp_ok, "synth-other=", synth_ok,
          "gre=", gre, "icmp6=", icmp6, "tcp-opt=", tcp_opt,
          flush=True)
    return ("wsgr-positive-v4.example" in qnames
            and bool(syn) and v6_ok and icmp_ok and synth_ok
            and wsir06_ok)


def dst_class(dst):
    # WSIR-06: تصنيف وجهة صريح فلا تختفي
    # multicast/link-local من القياس صامتًا.
    try:
        ip = ipaddress.ip_address(dst)
    except ValueError:
        return "external"
    if ip.is_loopback or ip.is_unspecified:
        return "loopback"
    if (ip in ipaddress.ip_network("10.99.0.0/24")
            or ip in ipaddress.ip_network("fd99::/64")):
        return "measure-net"
    if ip.is_multicast:
        return "multicast"
    if ip.is_link_local:
        return "link-local"
    return "external"


def excluded_class_kinds(packets):
    # أنواع حزم multicast/link-local وحدها بمفتاح
    # فئتها، لتأكيدات WSIR-06 المنفصلة عن خارجي.
    kinds = collections.Counter()
    for pkt in packets:
        cls = dst_class(pkt[4])
        if cls not in ("multicast", "link-local"):
            continue
        proto, dport, flags = pkt[1], pkt[5], pkt[6]
        if proto == 17:
            kinds["%s-udp-%d" % (cls, dport)] += 1
        elif proto == 6:
            kinds["%s-tcp-%d" % (cls, dport)] += 1
        elif proto == 58:
            kinds["%s-proto-58-type-%d" % (cls, flags)] += 1
        else:
            kinds["%s-proto-%d" % (cls, proto)] += 1
    return kinds


def excluded_class_ok(kinds):
    # WSIR-06 + WSJR-08: صفر UDP/TCP multicast أو
    # link-local (mDNS/SSDP/اكتشاف خلفي) وصفر
    # بروتوكول آخر عدا ICMPv6 ND نواة بأنواعه
    # 133-137 وحده؛ echo (128/129) أو أي نوع آخر
    # يفشل، فلا يمر أي ICMPv6 كأنه ND.
    nd = {"-proto-58-type-%d" % t for t in (133, 134, 135, 136, 137)}
    return not any(
        ("-udp-" in k or "-tcp-" in k
         or ("-proto-" in k
             and not any(k.endswith(sfx) for sfx in nd)))
        for k in kinds)


def measure_net_kinds(packets):
    # WSJR-08: وجهة بادئة شبكة القياس نفسها
    # (10.99.0.0/24 وfd99::/64) كانت غير مرئية
    # لأي تأكيد؛ تُعدّ هنا بأنواعها وتؤكد صفرًا
    # في مرحلة المتصفح (لا خادم قياس يخدمها).
    kinds = collections.Counter()
    for pkt in packets:
        if dst_class(pkt[4]) != "measure-net":
            continue
        proto, dport, flags = pkt[1], pkt[5], pkt[6]
        if proto == 17:
            kinds["measure-udp-%d" % dport] += 1
        elif proto == 6:
            kinds["measure-tcp-%d" % dport] += 1
        elif proto == 58:
            kinds["measure-proto-58-type-%d" % flags] += 1
        else:
            kinds["measure-proto-%d" % proto] += 1
    return kinds


def measure_net_ok(kinds):
    # WSJR-08: صفر UDP/TCP/echo لوجهة بادئة
    # القياس؛ ICMPv6 خطأ نواة وحده (1 وجهة غير
    # قابلة للوصول، 3 تجاوز وقت) يُعدّ ويُعلن
    # كND، مقاس حيًا 16 خامًا نوع 1 في أول
    # تشغيلة ففشل صفر مطلق موثق لا مخفي.
    return all(k in ("measure-proto-58-type-1",
                      "measure-proto-58-type-3")
               for k in kinds)


def external(dst):
    try:
        ip = ipaddress.ip_address(dst)
    except ValueError:
        return True
    if ip.is_loopback or ip.is_multicast or ip.is_unspecified:
        return False
    if (ip in ipaddress.ip_network("10.99.0.0/24")
            or ip in ipaddress.ip_network("fd99::/64")):
        return False
    if ip.version == 6 and ip.is_link_local:
        return False
    return True


def host_switches(buf):
    out = []
    for line in buf.splitlines():
        marker = " HOST_SWITCHES "
        if marker not in line:
            continue
        switches = {}
        for token in line.split(marker, 1)[1].split():
            name, _eq, value = token.partition("=")
            switches[name] = value
        out.append(switches)
    return out


def normalize_qname(name):
    # WSHR-01/04: حالة صغيرة ونزع نقطة أخيرة قبل
    # مقارنة أسماء DNS المحظورة/المسموحة.
    return (name or "").strip().lower().rstrip(".")


def packet_kinds(ext):
    kinds = collections.Counter()
    qnames = collections.Counter()
    for pkt in ext:
        version, proto, dport, flags = pkt[0], pkt[1], pkt[5], pkt[6]
        qname = pkt[7] if len(pkt) > 7 else ""
        all_q = pkt[8] if len(pkt) > 8 and pkt[8] else (
            (qname,) if qname else ())
        if all_q:
            for q in all_q:
                qnames[normalize_qname(q)] += 1
        elif proto in (6, 17) and dport == 53:
            # WSIR-06: DNS بلا اسم مقروء مجهول يفشل.
            qnames["?"] += 1
        tag = "v%d-" % version
        if proto == 17 and dport == 53:
            kinds[tag + "udp-dns-53"] += 1
        elif proto == 17 and dport == 443:
            kinds[tag + "udp-quic-443"] += 1
        elif proto == 17:
            kinds[tag + "udp-other-%d" % dport] += 1
        elif proto == 6 and flags & 0x02 and not flags & 0x10:
            kinds[tag + "tcp-syn-%d" % dport] += 1
        elif proto == 6:
            kinds[tag + "tcp-other"] += 1
        else:
            kinds[tag + "proto-%d" % proto] += 1
    return kinds, qnames


def other_protocols_ok(kinds):
    # WSHR-04: أي بروتوكول خارجي غير UDP-DNS
    # (ICMP/GRE/غيره proto-*، وTCP غير SYN، وUDP
    # غير DNS) يفشل؛ كان proto-* يمر أخضر بلا تأكيد.
    return not any(
        ("proto-" in k or "tcp-other" in k or
         "udp-other" in k or "quic" in k or "tcp-syn" in k)
        for k in kinds)


def main():
    if os.geteuid() != 0:
        print("REFUSE: run inside unshare -rn (uid 0 in userns)")
        return 2
    if not setup_lo():
        return 2
    os.makedirs(BASE + "/profile", exist_ok=True)
    with open(BASE + "/profile/profile.txt", "w") as f:
        f.write("version=1\nlanguage=en\n"
                "search_engine=duckduckgo\n")
    disp = ":%d" % (2600 + os.getpid() % 100)
    xvfb = subprocess.Popen(
        ["Xvfb", disp, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.2)
    cap = threading.Thread(target=capture, daemon=True)
    cap.start()
    time.sleep(1.0)
    check("capture positive controls live v4 DNS + "
          "TCP SYN + ICMP seen, IPv6/GRE/ICMPv6/TCP-"
          "options parser synthetic (WSGR-06/WSHR-04)",
          positive_controls())
    # عدّ المتصفح وحده بعد الضابط الموجب.
    del PACKETS[:]
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1",
               DISPLAY=disp,
               ONYX_PROFILE_DIR=BASE + "/profile",
               ONYX_PRIVATE_TMP_ROOT=BASE + "/privroot")
    env.pop("ONYX_PROXY_SERVER", None)
    for key in list(env):
        if "proxy" in key.lower():
            env.pop(key, None)
    env.pop("ONYX_IGNORE_CERT_ERRORS", None)
    os.makedirs(BASE + "/privroot", exist_ok=True)
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800", "--lang=en",
         "--no-restore", "--profile-dir=" + BASE + "/profile",
         "--hold-seconds=%d" % SECONDS, "--tabs=1",
         "--url=onyx://extensions"],
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    try:
        out, _ = proc.communicate(timeout=SECONDS + 25)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    STOP.set()
    time.sleep(0.6)
    xvfb.terminate()
    try:
        xvfb.wait(timeout=5)
    except subprocess.TimeoutExpired:
        xvfb.kill()
    ext = [p for p in PACKETS if external(p[4])]
    kinds, qnames = packet_kinds(ext)
    dsts = collections.Counter(p[4] for p in ext)
    v6_ext = [p for p in ext if p[0] == 6]
    print("BIN", BIN, "rc", proc.returncode)
    print("PACKETS total=%d external-raw=%d (lo duplicates "
          "out+in, compare like-for-like)" % (len(PACKETS), len(ext)))
    print("EXTERNAL KINDS", dict(sorted(kinds.items())))
    print("EXTERNAL DST count=%d" % len(dsts))
    print("DNS QNAMES", dict(sorted(qnames.items())))
    excl_kinds = excluded_class_kinds(PACKETS)
    print("MULTICAST/LINKLOCAL KINDS",
          dict(sorted(excl_kinds.items())))
    measure_kinds = measure_net_kinds(PACKETS)
    print("MEASURE-NET KINDS",
          dict(sorted(measure_kinds.items())))
    for tag in ("HOST_SWITCHES", "EXIT", "Check failed", "FATAL"):
        lines = [l for l in out.splitlines() if tag in l]
        print(tag, lines[-2:] if lines else "absent")
    hs = host_switches(out)
    feats = (hs[-1].get("disable-features", "").split(",")
             if hs else [])
    check("no clients2/gvt1 DNS qnames (WSGR-06)",
          not any("clients2" in q or "gvt1" in q
                  for q in qnames), dict(qnames))
    check("external DNS qnames subset of "
          "{www.google.com} (remaining declared, "
          "40-d unmet)", set(qnames) <= {"www.google.com"},
          dict(qnames))
    check("zero external UDP/443 QUIC and zero "
          "non-DNS external UDP (WSGR-06)",
          not any("quic" in k or "udp-other" in k
                  for k in kinds), dict(kinds))
    check("zero external TCP SYN (WSGR-06)",
          not any("tcp-syn" in k for k in kinds),
          dict(kinds))
    check("zero external other protocols proto-*/ICMP/"
          "GRE/TCP-other (WSHR-04, live ICMP + synthetic "
          "GRE/ICMPv6 controls)",
          other_protocols_ok(kinds), dict(kinds))
    check("zero external IPv6 non-DNS packets; IPv6 "
          "attempts swallowed by cell/ND remain declared "
          "limit (WSHR-04)",
          all(p[1] == 17 and p[5] == 53 for p in v6_ext),
          v6_ext[:5])
    check("zero multicast/link-local UDP/TCP/other "
          "except counted ICMPv6 ND kernel class; "
          "compressed/unreadable DNS names fail "
          "(WSIR-06)",
          excluded_class_ok(excl_kinds)
          and "?" not in qnames, dict(excl_kinds))
    check("zero measure-net prefix UDP/TCP/echo "
          "destinations (10.99.0.0/24, fd99::/64; "
          "kernel ICMPv6 error type1/3 counted), "
          "ICMPv6 ND types only, all DNS questions "
          "read (WSJR-08)",
          measure_net_ok(measure_kinds),
          dict(measure_kinds))
    check("HOST_SWITCHES narrowed set with values, "
          "broad switches absent (WSGR-05/08)",
          bool(hs) and
          {"disable-sync", "disable-domain-reliability",
           "disable-component-update"} <= set(hs[-1]) and
          hs[-1].get("variations-server-url") ==
          "https://127.0.0.1:9/variations/seed" and
          {"SearchEnginePreconnect",
           "NetworkTimeServiceQuerying",
           "OptimizationHints"} <= set(feats) and
          not ({"disable-background-networking",
                "disable-variations",
                "disable-field-trial-config", "no-pings",
                "proxy-server",
                "ignore-certificate-errors"} & set(hs[-1])),
          hs[-1:])
    check("clean exit rc=0 EXIT clean, zero Check "
          "failed/FATAL (WSGR-06)",
          proc.returncode == 0 and "EXIT clean" in out and
          "Check failed" not in out and "FATAL" not in out,
          proc.returncode)
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    shutil.rmtree(BASE, ignore_errors=True)
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    raise SystemExit(main())
