#!/usr/bin/env python3
"""TEAM11 إثبات حي: محفظة EIP-1193/6963 محقونة في
مضيف CEF الحقيقي بموافقة أصل، وحدود DRM/PDF/تهديد/
جلب محلية. خادم loopback فقط، بروفايل مؤقت، لا
جهاز عبد الله ولا خدمة منشورة ولا مفاتيح Brave.

تشغيلات:
1) محفظة مختومة مزروعة (مفتاح اختبار معروف) +
   مرآة قوائم محلية: dapp يقرأ المزوّد وإعلان
   6963، وطلب الحساب يفتح نافذة موافقة المضيف
   فيكتب الاختبار كلمة المرور وينقر موافقة
   بماوس/لوحة XTest حقيقيين، ثم الحساب يصل
   والتوقيع مرفوض.
2) أصل آخر (localhost) ومحفظة مقفلة بعملية جديدة:
   نافذة موافقة تظهر ولا حساب يتسرب قبلها.
3) خاصة: لا مزوّد محقون أصلًا.
4) DRM + PDF بعيد بوابة + PDF محلي مرسوم BMP.
5) تنزيل بصمته في قائمة تهديد محلية: حجر لا حذف.
"""
import base64
import hashlib
import http.server
import json
import os
import re
import select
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
BASE = "/tmp/onyx-team11-%d" % os.getpid()
RESULTS = []
BEACONS = {}

DAPP_JS = """
(async () => {
  const out = {};
  out.hasEthereum = !!window.ethereum;
  out.isOnyxRust = !!(window.ethereum && window.ethereum.isOnyxRust);
  out.isMetaMask = !!(window.ethereum && window.ethereum.isMetaMask);
  out.selectedAddress = window.ethereum ? window.ethereum.selectedAddress : 'none';
  out.announced = await new Promise(res => {
    let done = false;
    window.addEventListener('eip6963:announceProvider', e => {
      if (!done) { done = true; res(e.detail.info); }
    });
    window.dispatchEvent(new Event('eip6963:requestProvider'));
    setTimeout(() => { if (!done) res(null); }, 1500);
  });
  const call = async (method) => {
    try { return await window.ethereum.request({method}); }
    catch (e) { return {error: e.code}; }
  };
  if (window.ethereum) {
    out.chainId = await call('eth_chainId');
    out.accountsBefore = await call('eth_accounts');
    fetch('/beacon?name=partial&d=' + btoa(JSON.stringify(out)));
    out.requestAccounts = await Promise.race([
      call('eth_requestAccounts'),
      new Promise(r => setTimeout(() => r('pending'), 25000))]);
    out.accountsAfter = await call('eth_accounts');
    out.ethSign = await call('eth_sign');
    out.personalSign = await call('personal_sign');
    out.ethCall = await call('eth_call');
  }
  fetch('/beacon?name=dapp&d=' + btoa(JSON.stringify(out)));
})();
"""

DRM_JS = """
(async () => {
  let result = 'none';
  try {
    await navigator.requestMediaKeySystemAccess('com.widevine.alpha', [{
      initDataTypes: ['cenc'],
      videoCapabilities: [{contentType: 'video/mp4; codecs="avc1.640028"'}]
    }]);
    result = 'granted';
  } catch (e) { result = 'rejected:' + e.name; }
  fetch('/beacon?name=drm&d=' + btoa(JSON.stringify({result})));
})();
"""

PAYLOAD = b"MZ team11 threat payload for quarantine proof"


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), detail))
    print(("PASS " if ok else "FAIL ") + name + (" " + detail if detail else ""),
          flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        parsed = urllib.parse.urlparse(self.path)
        if parsed.path == "/beacon":
            q = urllib.parse.parse_qs(parsed.query)
            name = q.get("name", [""])[0]
            try:
                BEACONS[name] = json.loads(base64.b64decode(q["d"][0]))
            except Exception as exc:  # noqa: BLE001
                BEACONS[name] = {"decode_error": str(exc)}
            body = b"ok"
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if parsed.path == "/setup.exe":
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Disposition",
                             'attachment; filename="setup.exe"')
            self.send_header("Content-Length", str(len(PAYLOAD)))
            self.end_headers()
            self.wfile.write(PAYLOAD)
            return
        if parsed.path == "/doc.pdf":
            body = b"%PDF-1.4 remote"
            self.send_response(200)
            self.send_header("Content-Type", "application/pdf")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        js = DRM_JS if parsed.path == "/drm" else DAPP_JS
        body = ("<!doctype html><title>team11</title><script>" + js +
                "</script>").encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


class Launch:
    def __init__(self, display, profile, args):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=profile)
        full = [BIN, "--width=1280", "--height=800", "--lang=en",
                "--no-restore", "--profile-dir=" + profile,
                "--hold-seconds=90"] + args
        self.proc = subprocess.Popen(full, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""

    def wait_for(self, needles, timeout=60):
        if isinstance(needles, str):
            needles = [needles]
        deadline = time.time() + timeout
        while time.time() < deadline:
            if all(n in self.buf for n in needles):
                return True
            ready, _, _ = select.select([self.proc.stdout], [], [], 0.5)
            if ready:
                chunk = os.read(self.proc.stdout.fileno(), 65536).decode(
                    "utf-8", "replace")
                if not chunk:
                    break
                self.buf += chunk
        return all(n in self.buf for n in needles)

    def wait_beacon(self, name, timeout=60):
        deadline = time.time() + timeout
        while time.time() < deadline:
            if name in BEACONS:
                return BEACONS[name]
            ready, _, _ = select.select([self.proc.stdout], [], [], 0.5)
            if ready:
                chunk = os.read(self.proc.stdout.fileno(), 65536).decode(
                    "utf-8", "replace")
                if chunk:
                    self.buf += chunk
        return BEACONS.get(name)

    def stop(self):
        self.proc.terminate()
        try:
            out, _ = self.proc.communicate(timeout=15)
            self.buf += out or ""
        except subprocess.TimeoutExpired:
            self.proc.kill()
            out, _ = self.proc.communicate()
            self.buf += out or ""


def minimal_pdf(path):
    content = "0 0 0 rg 10 10 80 80 re f\n"
    text = (
        "%%PDF-1.4\n"
        "1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n"
        "2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n"
        "3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 100]"
        "/Contents 4 0 R>>endobj\n"
        "4 0 obj<</Length %d>>stream\n%sendstream endobj\n"
        "trailer<</Root 1 0 R>>\n%%%%EOF\n" % (len(content), content))
    with open(path, "wb") as fh:
        fh.write(text.encode())


# TEAM13: libXtst إن وُجدت وإلا عميل بروتوكول XTEST
# محلي (xtest_shim.py) — أحداث إدخال حقيقية من خادم
# Xvfb نفسه، لا XSendEvent. ONYX_XTEST_BACKEND=shim
# يجبر البديل حتى يكون الدليل صريحًا.
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from xtest_shim import make_xtest as _make_xtest  # noqa: E402


def XTest(display):
    xtest = _make_xtest(display)
    print("XTEST backend:", xtest.backend, flush=True)
    return xtest
def seed_wallet(profile):
    """محفظة مختومة بصيغة ONYX-VAULT-2 نفسها (مفتاح
    اختبار 1، كلمة team11-test-pass) عبر Node
    ChaCha20-Poly1305 — زرع اختبار لا باب خلفي."""
    script = """
const crypto = require('crypto');
const fs = require('fs');
const [path, password] = process.argv.slice(1);
const iterations = 310000;
const salt = crypto.randomBytes(32);
const nonce = crypto.randomBytes(12);
const key = crypto.pbkdf2Sync(password, salt, iterations, 32, 'sha256');
const aad = Buffer.concat([
  Buffer.from('ONYX-VAULT-2'), Buffer.from([0]),
  Buffer.from('onyx-evm-wallet'), Buffer.from([0]),
  Buffer.from([(iterations >>> 24) & 255, (iterations >>> 16) & 255,
               (iterations >>> 8) & 255, iterations & 255]),
  salt, nonce]);
const cipher = crypto.createCipheriv('chacha20-poly1305', key, nonce,
                                     {authTagLength: 16});
cipher.setAAD(aad);
const priv = Buffer.alloc(32); priv[31] = 1;
const ct = Buffer.concat([cipher.update(priv), cipher.final(),
                          cipher.getAuthTag()]);
fs.writeFileSync(path,
  `ONYX-VAULT-2 ${iterations} ${salt.toString('hex')} ` +
  `${nonce.toString('hex')} ${ct.toString('hex')}\\n`,
  {mode: 0o600});
"""
    subprocess.run(["node", "-e", script,
                    os.path.join(profile, "wallet.vault"),
                    "team11-test-pass"], check=True)


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 1
    shutil.rmtree(BASE, ignore_errors=True)
    profile = os.path.join(BASE, "profile")
    mirror = os.path.join(BASE, "mirror")
    os.makedirs(profile)
    os.makedirs(mirror)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (90 + os.getpid() % 40)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    origin = "http://127.0.0.1:%d" % port
    try:
        # مرآة قوائم محلية + موافقة أصل + قائمة تهديد.
        payload = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n"
        manifest = {
            "kind": "extension-blocklist", "version": "1",
            "issued_unix": int(time.time()) - 60,
            "expires_unix": int(time.time()) + 86400,
            "payload_path": "blocklist.txt",
            "payload_sha256": hashlib.sha256(payload.encode()).hexdigest(),
            "payload_size": len(payload),
        }
        with open(os.path.join(mirror, "extension-blocklist.json"), "w") as fh:
            json.dump(manifest, fh)
        with open(os.path.join(mirror, "blocklist.txt"), "w") as fh:
            fh.write(payload)
        with open(os.path.join(profile, "profile.txt"), "w") as fh:
            fh.write("onyx.gates.update_endpoint="
                     "https://updates.onyx.example\n")
            fh.write("onyx.gates.update_mirror_dir=%s\n" % mirror)
        seed_wallet(profile)
        with open(os.path.join(profile, "threat-list.txt"), "w") as fh:
            fh.write("# onyx-threat-list v1\nversion: 1\nexpires: %d\n"
                     "sha256:%s\n" % (int(time.time()) + 86400,
                                      hashlib.sha256(PAYLOAD).hexdigest()))

        # 1) dapp بأصل غير موافق عليه ومحفظة مقفلة:
        # نافذة موافقة، كلمة مرور، نقرة موافقة وتذكّر.
        xtest = XTest(display)
        launch = Launch(display, profile, ["--url=" + origin + "/dapp"])
        partial = launch.wait_beacon("partial", 60)
        shown = launch.wait_for("WALLET_PROMPT_SHOWN", 30)
        check("no account before consent (launch1)",
              partial is not None and partial.get("accountsBefore") == []
              and partial.get("selectedAddress") is None,
              str(partial)[:200])
        check("approval prompt shown (launch1)", shown)
        # نافذة 440x380 عند (420,110): حقل كلمة المرور
        # حول y=272 وزر موافقة وتذكّر حول y=316.
        xtest.click(640, 272)
        time.sleep(0.8)
        xtest.type_text("team11-test-pass")
        xtest.click(640, 316)
        beacon = launch.wait_beacon("dapp", 75)
        launch.wait_for(["WALLET_PROVIDER_INJECTED", "GATE_REPORT"], 20)
        launch.stop()
        check("wallet unlocked via prompt password",
              "wallet-origin-approved-remembered" in launch.buf,
              [l for l in launch.buf.splitlines()
               if "WALLET_RESOLVE" in l][:1].__str__())
        check("approval remembered on disk",
              os.path.exists(os.path.join(profile, "wallet-origins.txt"))
              and origin in open(os.path.join(
                  profile, "wallet-origins.txt")).read())
        check("provider injected live", "WALLET_PROVIDER_INJECTED" in launch.buf
              and origin in launch.buf)
        check("gate report wallet ReadyLocal",
              "wallet-provider-injection\tReadyLocal" in launch.buf)
        check("local mirror blocklist installed",
              os.path.exists(os.path.join(profile, "extension-blocklist.txt"))
              and "installed-verified" in launch.buf)
        check("dapp beacon received", beacon is not None, str(beacon)[:200])
        if beacon:
            check("ethereum is ONYX not MetaMask",
                  beacon.get("hasEthereum") and beacon.get("isOnyxRust")
                  and beacon.get("isMetaMask") is False)
            announced = beacon.get("announced") or {}
            check("eip6963 announce ONYX identity",
                  announced.get("name") == "ONYX RUST Wallet"
                  and announced.get("rdns") == "rust.onyx.wallet"
                  and str(announced.get("icon", "")).startswith(
                      "data:image/svg+xml"))
            check("chain id local", beacon.get("chainId") == "0x1")
            accounts = beacon.get("requestAccounts") or []
            check("approved origin gets account (key 1 address)",
                  isinstance(accounts, list) and len(accounts) == 1
                  and accounts[0].lower() ==
                  "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf",
                  str(accounts))
            check("eth_sign forbidden 4200",
                  (beacon.get("ethSign") or {}).get("error") == 4200)
            check("personal_sign unavailable 4200 no signing",
                  (beacon.get("personalSign") or {}).get("error") == 4200)
            check("eth_call no rpc 4200",
                  (beacon.get("ethCall") or {}).get("error") == 4200)

        # 2) أصل آخر + محفظة مقفلة: نافذة موافقة، لا تسريب.
        BEACONS.clear()
        launch = Launch(display, profile,
                        ["--url=http://localhost:%d/dapp" % port])
        partial = launch.wait_beacon("partial", 60)
        shown = launch.wait_for("WALLET_PROMPT_SHOWN", 30)
        launch.stop()
        check("unapproved origin sees no account before consent",
              partial is not None and partial.get("accountsBefore") == []
              and partial.get("selectedAddress") is None, str(partial)[:200])
        check("origin approval prompt shown live", shown
              and "http://localhost:%d" % port in launch.buf)

        # 3) خاصة: لا حقن.
        BEACONS.clear()
        launch = Launch(display, profile,
                        ["--private", "--url=" + origin + "/dapp"])
        beacon = launch.wait_beacon("dapp", 60)
        launch.stop()
        check("private browsing gets no provider",
              beacon is not None and beacon.get("hasEthereum") is False,
              str(beacon)[:160])
        check("private no injection log",
              "WALLET_PROVIDER_INJECTED" not in launch.buf)

        # 4) DRM بوابة + PDF بعيد بوابة ثم محلي مرسوم.
        BEACONS.clear()
        launch = Launch(display, profile, ["--url=" + origin + "/drm"])
        launch.wait_beacon("drm", 60)
        launch.wait_for("GATE_BOUNDARY drm", 20)
        launch.stop()
        check("drm boundary live opt-in gate",
              "GATE_BOUNDARY drm action=show-opt-in-prompt" in launch.buf,
              [l for l in launch.buf.splitlines()
               if "GATE_BOUNDARY drm" in l][:1].__str__())
        # TEAM13: توقعات TEAM11 للمعاينة النقطية
        # التلقائية تقادمت بعد عارض PDF الحقيقي
        # (TEAM12-INTEGRATION): المحلي والبعيد يفتحان
        # في العارض، والمعاينة أمر قائمة صريح فقط.
        pdf_path = os.path.join(BASE, "doc.pdf")
        minimal_pdf(pdf_path)
        launch = Launch(display, profile, ["--url=file://" + pdf_path])
        rendered = launch.wait_for("PDF_VIEWER", 60)
        launch.stop()
        check("local pdf opens real viewer live", rendered
              and "doc.pdf" in launch.buf,
              [l for l in launch.buf.splitlines()
               if "PDF_VIEWER" in l][:1].__str__())
        launch = Launch(display, profile, ["--url=" + origin + "/doc.pdf"])
        remote = launch.wait_for("PDF_VIEWER", 60)
        launch.stop()
        check("remote pdf opens real viewer live", remote
              and "/doc.pdf" in launch.buf,
              [l for l in launch.buf.splitlines()
               if "PDF_VIEWER" in l][:1].__str__())

        # 5) تنزيل مهدد: حجر بإعادة تسمية.
        # تنزيل خطير يُحجز أولًا؛ تأكيد المستخدم من
        # صفحة التنزيلات ثم حكم التهديد عند الاكتمال.
        launch = Launch(display, profile, [
            "--url=" + origin + "/setup.exe",
            "--navigate-after=5|onyx://downloads?action=confirm-dangerous&confirm=1"])
        quarantined = launch.wait_for("blocked-quarantined", 60)
        launch.stop()
        downloads = os.path.join(profile, "downloads")
        check("threat download quarantined live", quarantined
              and os.path.exists(os.path.join(
                  downloads, "setup.exe.onyx-blocked"))
              and not os.path.exists(os.path.join(downloads, "setup.exe")),
              str(os.listdir(downloads)) if os.path.isdir(downloads) else "-")
    finally:
        server.shutdown()
        xvfb.terminate()
    failed = [r for r in RESULTS if not r[1]]
    print("TEAM11-LIVE: %d PASS / %d FAIL" % (len(RESULTS) - len(failed),
                                              len(failed)))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
