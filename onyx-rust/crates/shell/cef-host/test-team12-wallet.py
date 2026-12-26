#!/usr/bin/env python3
"""TEAM12 إثبات حي: توقيع/RPC/حقن إطار فرعي آمن
لمحفظة ONYX RUST في مضيف CEF الحقيقي (Xvfb محلي).

- إطار فرعي نفس الأصل يُحقن ويطلب حسابًا بعد موافقة
  الأصل؛ عبر الأصل ومبهم sandbox لا مزوّد لهما
  (قاعدة Brave CanCreateProviders).
- personal_sign قبل الاتصال 4100 بلا نافذة؛ بعد
  موافقة أصل وكلمة مرور: نافذة توقيع بملخص، موافقة
  توقّع (يُتحقق ecrecover)، ورفض يعيد 4001.
- eth_signTypedData_v4 بمتجه Ether Mail (بصمة
  Brave be609aee…) توقيعها يسترجع عنواننا.
- RPC قراءة وإرسال معاملة عبر نقطة loopback مضبوطة
  في البروفايل (mock محلي): chain/nonce/gasPrice/
  sendRaw، والمعاملة الخام الموقعة تُفك RLP
  ويُسترجع مرسلها. لا جهاز ولا خدمة منشورة ولا
  مفاتيح Brave؛ مفتاح اختبار 1 المعروف فقط.
"""
import base64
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
BASE = os.path.expanduser("~/.cache/onyx-team12-%d" % os.getpid())
RESULTS = []
BEACONS = {}
RPC_CALLS = []
ADDRESS = "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf"
PASSWORD = "team12-test-pass"

DAPP_JS = r"""
(async () => {
  const out = {};
  const beacon = (name) =>
    fetch('/beacon?name=' + name + '&d=' + btoa(JSON.stringify(out)));
  const call = async (method, params) => {
    try { return await window.ethereum.request({method, params}); }
    catch (e) { return {error: e.code}; }
  };
  const race = (p) => Promise.race([p,
    new Promise(r => setTimeout(() => r('pending-timeout'), 35000))]);
  out.hasEthereum = !!window.ethereum;
  out.iframes = Array.from(document.querySelectorAll('iframe'))
    .map(f => ({src: f.getAttribute('src'),
                sandbox: f.getAttribute('sandbox')}));
  out.accountsBefore = await call('eth_accounts');
  out.signBeforeConnect = await call('personal_sign',
    ['hello', '0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf']);
  await beacon('stage1');
  out.requestAccounts = await race(call('eth_requestAccounts'));
  out.accountsAfter = await call('eth_accounts');
  // إطار فرعي نفس الأصل يطلب الحساب بعد الموافقة.
  out.subframeAccounts = await new Promise(res => {
    const timer = setTimeout(() => res('timeout'), 10000);
    window.addEventListener('message', function handler(e) {
      if (e.data && e.data.kind === 'subframe-accounts') {
        clearTimeout(timer);
        window.removeEventListener('message', handler);
        res(e.data.accounts);
      }
    });
    document.getElementById('same').contentWindow
      .postMessage({kind: 'go-accounts'}, '*');
  });
  await beacon('stage2');
  out.personalSign = await race(call('personal_sign',
    ['hello', '0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf']));
  await beacon('stage3');
  out.personalSignRejected = await race(call('personal_sign',
    ['reject me', '0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf']));
  await beacon('stage4');
  const typed = {
    types: {
      EIP712Domain: [
        {name: 'name', type: 'string'},
        {name: 'version', type: 'string'},
        {name: 'chainId', type: 'uint256'},
        {name: 'verifyingContract', type: 'address'}],
      Mail: [
        {name: 'from', type: 'Person'},
        {name: 'to', type: 'Person'},
        {name: 'contents', type: 'string'}],
      Person: [
        {name: 'name', type: 'string'},
        {name: 'wallet', type: 'address'}]
    },
    primaryType: 'Mail',
    domain: {name: 'Ether Mail', version: '1', chainId: 1,
      verifyingContract: '0xCcCCccccCCCCcCCCCCCcCcCccCcCCCcCcccccccC'},
    message: {
      from: {name: 'Cow',
        wallet: '0xCD2a3d9F938E13CD947Ec05AbC7FE734Df8DD826'},
      to: {name: 'Bob',
        wallet: '0xbBbBBBBbbBBBbbbBbbBbbbbBBbBbbbbBbBbbBBbB'},
      contents: 'Hello, Bob!'}
  };
  out.typedSign = await race(call('eth_signTypedData_v4',
    ['0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf',
     JSON.stringify(typed)]));
  await beacon('stage5');
  out.ethCall = await call('eth_call',
    [{to: '0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf',
      data: '0x06fdde03'}, 'latest']);
  out.blockNumber = await call('eth_blockNumber', []);
  out.switchChain = await call('wallet_switchEthereumChain',
    [{chainId: '0x89'}]);
  out.ethSign = await call('eth_sign',
    ['0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf', '0x1234']);
  await beacon('stage6');
  out.addChain = await race(call('wallet_addEthereumChain', [{
    chainId: '0x89', chainName: 'Test Chain',
    rpcUrls: [location.origin + '/rpc']}]));
  out.chainAfterAdd = await call('eth_chainId', []);
  await beacon('stage7');
  out.switchBack = await race(call('wallet_switchEthereumChain',
    [{chainId: '0x1'}]));
  out.chainAfterSwitch = await call('eth_chainId', []);
  await beacon('stage8');
  out.sendTx = await race(call('eth_sendTransaction', [{
    from: '0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf',
    to: '0x3535353535353535353535353535353535353535',
    value: '0x0', gas: '0x5208', data: '0x'}]));
  await beacon('final');
})();
"""

FRAME_JS = r"""
(async () => {
  const report = {hasEthereum: !!window.ethereum,
    isOnyxRust: !!(window.ethereum && window.ethereum.isOnyxRust)};
  fetch('/beacon?name=frame-same&d=' + btoa(JSON.stringify(report)));
  window.addEventListener('message', async (e) => {
    if (e.data && e.data.kind === 'go-accounts') {
      let accounts;
      try { accounts = await window.ethereum.request(
        {method: 'eth_accounts'}); }
      catch (err) { accounts = {error: err.code}; }
      parent.postMessage({kind: 'subframe-accounts', accounts}, '*');
    }
  });
})();
"""

CROSS_JS = r"""
fetch('/beacon?name=frame-cross&d=' + btoa(JSON.stringify(
  {hasEthereum: !!window.ethereum})));
"""

SANDBOX_JS = r"""
new Image().src = '/beacon?name=frame-sandbox&d=' + btoa(JSON.stringify(
  {hasEthereum: !!window.ethereum, origin: location.origin,
   ancestors: Array.from(location.ancestorOrigins),
   frameSandbox: window.frameElement
     ? window.frameElement.getAttribute('sandbox') : 'none'}));
"""


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), detail))
    print(("PASS " if ok else "FAIL ") + name +
          (" " + str(detail)[:220] if detail else ""), flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        length = int(self.headers.get("Content-Length", 0))
        body = json.loads(self.rfile.read(length) or b"{}")
        method = body.get("method")
        RPC_CALLS.append(body)
        results = {
            "eth_chainId": "0x1",
            "eth_getTransactionCount": "0x9",
            "eth_gasPrice": "0x4a817c800",
            "eth_call": "0x1234",
            "eth_blockNumber": "0x10",
            "eth_sendRawTransaction": "0x" + "ab" * 32,
        }
        payload = json.dumps({
            "jsonrpc": "2.0", "id": body.get("id"),
            "result": results.get(method),
        }).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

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
        port = self.server.server_address[1]
        if parsed.path == "/dapp":
            html = (
                "<!doctype html><title>team12</title>"
                "<iframe id=same src='/frame-same'></iframe>"
                "<iframe src='http://localhost:%d/frame-cross'></iframe>"
                "<iframe sandbox='allow-scripts' "
                "src='/frame-sandbox'></iframe>"
                "<iframe srcdoc=\"<script>new Image().src="
                "'/beacon?name=frame-srcdoc&amp;d='+"
                "btoa(JSON.stringify({hasEthereum:"
                "!!window.ethereum}))&lt;/script&gt;\"></iframe>"
                "<script>%s</script>" % (port, DAPP_JS))
        elif parsed.path == "/frame-same":
            html = "<!doctype html><script>%s</script>" % FRAME_JS
        elif parsed.path == "/frame-cross":
            html = "<!doctype html><script>%s</script>" % CROSS_JS
        elif parsed.path == "/frame-sandbox":
            html = "<!doctype html><script>%s</script>" % SANDBOX_JS
        else:
            html = "<!doctype html><title>team12</title>"
        body = html.encode()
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
                "--hold-seconds=150"] + args
        self.proc = subprocess.Popen(full, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""

    def pump(self, timeout=0.5):
        ready, _, _ = select.select([self.proc.stdout], [], [], timeout)
        if ready:
            chunk = os.read(self.proc.stdout.fileno(), 65536).decode(
                "utf-8", "replace")
            if chunk:
                self.buf += chunk
                return True
        return False

    def wait_for_count(self, needle, count, timeout=60):
        deadline = time.time() + timeout
        while time.time() < deadline:
            if self.buf.count(needle) >= count:
                return True
            self.pump(0.5)
        return self.buf.count(needle) >= count

    def wait_beacon(self, name, timeout=60):
        deadline = time.time() + timeout
        while time.time() < deadline:
            if name in BEACONS:
                return BEACONS[name]
            self.pump(0.5)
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
    """محفظة مختومة ONYX-VAULT-2 بمفتاح اختبار 1."""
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
                    os.path.join(profile, "wallet.vault"), PASSWORD],
                   check=True)


# --- secp256k1 ecrecover + keccak (pure python) ---
_P = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEFFFFFC2F
_N = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141
_G = (0x79BE667EF9DCBBAC55A06295CE870B07029BFCDB2DCE28D959F2815B16F81798,
      0x483ADA7726A3C4655DA4FBFC0E1108A8FD17B448A68554199C47D08FFB10D4B8)


def _add(a, b):
    if a is None:
        return b
    if b is None:
        return a
    if a[0] == b[0] and (a[1] + b[1]) % _P == 0:
        return None
    if a == b:
        slope = 3 * a[0] * a[0] * pow(2 * a[1], -1, _P) % _P
    else:
        slope = (b[1] - a[1]) * pow(b[0] - a[0], -1, _P) % _P
    x = (slope * slope - a[0] - b[0]) % _P
    return (x, (slope * (a[0] - x) - a[1]) % _P)


def _mul(k, point):
    result = None
    while k:
        if k & 1:
            result = _add(result, point)
        point = _add(point, point)
        k >>= 1
    return result


def keccak256(data):
    # Keccak-f[1600] rate 136 (not SHA3 padding).
    rc = [0x0000000000000001, 0x0000000000008082, 0x800000000000808A,
          0x8000000080008000, 0x000000000000808B, 0x0000000080000001,
          0x8000000080008081, 0x8000000000008009, 0x000000000000008A,
          0x0000000000000088, 0x0000000080008009, 0x000000008000000A,
          0x000000008000808B, 0x800000000000008B, 0x8000000000008089,
          0x8000000000008003, 0x8000000000008002, 0x8000000000000080,
          0x000000000000800A, 0x800000008000000A, 0x8000000080008081,
          0x8000000000008080, 0x0000000080000001, 0x8000000080008008]
    rho = [0, 1, 62, 28, 27, 36, 44, 6, 55, 20, 3, 10, 43, 25, 39, 41, 45,
           15, 21, 8, 18, 2, 61, 56, 14]
    pi = [0, 10, 20, 5, 15, 16, 1, 11, 21, 6, 7, 17, 2, 12, 22, 23, 8, 18,
          3, 13, 14, 24, 9, 19, 4]
    mask = (1 << 64) - 1
    padded = bytearray(data)
    padded.append(0x01)
    while len(padded) % 136:
        padded.append(0)
    padded[-1] |= 0x80
    state = [0] * 25
    for off in range(0, len(padded), 136):
        block = padded[off:off + 136]
        for i in range(17):
            state[i] ^= int.from_bytes(block[i * 8:(i + 1) * 8], "little")
        for rnd in range(24):
            c = [state[x] ^ state[x + 5] ^ state[x + 10] ^ state[x + 15] ^
                 state[x + 20] for x in range(5)]
            d = [c[(x + 4) % 5] ^ ((c[(x + 1) % 5] << 1) |
                 (c[(x + 1) % 5] >> 63)) & mask for x in range(5)]
            for x in range(5):
                for y in range(5):
                    state[x + 5 * y] ^= d[x]
            b = [0] * 25
            for i in range(25):
                r = rho[i]
                b[pi[i]] = ((state[i] << r) | (state[i] >> (64 - r))) & mask \
                    if r else state[i]
            for x in range(5):
                for y in range(5):
                    state[x + 5 * y] = b[x + 5 * y] ^ (
                        (~b[(x + 1) % 5 + 5 * y]) & b[(x + 2) % 5 + 5 * y])
                    state[x + 5 * y] &= mask
            state[0] ^= rc[rnd]
    out = b"".join(state[i].to_bytes(8, "little") for i in range(4))
    return out


def ecrecover(digest, signature_hex):
    raw = bytes.fromhex(signature_hex[2:])
    r = int.from_bytes(raw[:32], "big")
    s = int.from_bytes(raw[32:64], "big")
    v = raw[64]
    recid = v - 27
    x = r + (recid >> 1) * _N
    y_sq = (pow(x, 3, _P) + 7) % _P
    y = pow(y_sq, (_P + 1) // 4, _P)
    if (y & 1) != (recid & 1):
        y = _P - y
    z = int.from_bytes(digest, "big")
    r_inv = pow(r, -1, _N)
    point = _mul(r_inv, _add(_mul(s, (x, y)), _mul((-z) % _N, _G)))
    pub = point[0].to_bytes(32, "big") + point[1].to_bytes(32, "big")
    return "0x" + keccak256(pub)[12:].hex()


def rlp_decode(data, pos=0):
    first = data[pos]
    if first < 0x80:
        return data[pos:pos + 1], pos + 1
    if first < 0xB8:
        length = first - 0x80
        return data[pos + 1:pos + 1 + length], pos + 1 + length
    if first < 0xC0:
        len_len = first - 0xB7
        length = int.from_bytes(data[pos + 1:pos + 1 + len_len], "big")
        start = pos + 1 + len_len
        return data[start:start + length], start + length
    if first < 0xF8:
        length = first - 0xC0
        end = pos + 1 + length
        items = []
        cursor = pos + 1
        while cursor < end:
            item, cursor = rlp_decode(data, cursor)
            items.append(item)
        return items, end
    len_len = first - 0xF7
    length = int.from_bytes(data[pos + 1:pos + 1 + len_len], "big")
    end = pos + 1 + len_len + length
    items = []
    cursor = pos + 1 + len_len
    while cursor < end:
        item, cursor = rlp_decode(data, cursor)
        items.append(item)
    return items, end


def rlp_encode(item):
    if isinstance(item, list):
        payload = b"".join(rlp_encode(child) for child in item)
        if len(payload) <= 55:
            return bytes([0xC0 + len(payload)]) + payload
        length = len(payload).to_bytes(
            (len(payload).bit_length() + 7) // 8, "big")
        return bytes([0xF7 + len(length)]) + length + payload
    if len(item) == 1 and item[0] < 0x80:
        return item
    if len(item) <= 55:
        return bytes([0x80 + len(item)]) + item
    length = len(item).to_bytes((len(item).bit_length() + 7) // 8, "big")
    return bytes([0xB7 + len(length)]) + length + item


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 1
    assert keccak256(b"").hex() == (
        "c5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470")
    shutil.rmtree(BASE, ignore_errors=True)
    profile = os.path.join(BASE, "profile")
    os.makedirs(profile)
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
        seed_wallet(profile)
        with open(os.path.join(profile, "profile.txt"), "w") as fh:
            fh.write("onyx.wallet.rpc_url=http://127.0.0.1:%d/rpc\n" % port)
        xtest = XTest(display)
        launch = Launch(display, profile, ["--url=" + origin + "/dapp"])

        stage1 = launch.wait_beacon("stage1", 60)
        check("no account before consent",
              stage1 and stage1.get("accountsBefore") == [], stage1)
        check("personal_sign before connect is 4100 no prompt",
              stage1 and (stage1.get("signBeforeConnect") or {}).get(
                  "error") == 4100, stage1)
        # نافذة اتصال TEAM11: كلمة مرور + موافقة وتذكّر.
        shown = launch.wait_for_count("WALLET_PROMPT_SHOWN", 1, 30)
        check("connect prompt shown", shown)
        xtest.click(640, 272)
        time.sleep(0.8)
        xtest.type_text(PASSWORD)
        xtest.click(640, 316)

        stage2 = launch.wait_beacon("stage2", 60)
        accounts = (stage2 or {}).get("requestAccounts") or []
        check("approved origin gets account",
              isinstance(accounts, list) and len(accounts) == 1 and
              accounts[0].lower() == ADDRESS, accounts)
        sub = (stage2 or {}).get("subframeAccounts") or []
        check("same-origin subframe provider + accounts",
              isinstance(sub, list) and len(sub) == 1 and
              sub[0].lower() == ADDRESS, sub)
        frame_same = launch.wait_beacon("frame-same", 20)
        check("same-origin subframe injected ONYX",
              frame_same and frame_same.get("hasEthereum") and
              frame_same.get("isOnyxRust"), frame_same)
        frame_cross = launch.wait_beacon("frame-cross", 20)
        check("cross-origin subframe gets no provider",
              frame_cross and frame_cross.get("hasEthereum") is False,
              frame_cross)
        frame_sandbox = launch.wait_beacon("frame-sandbox", 20)
        check("sandbox opaque subframe gets no provider",
              frame_sandbox and frame_sandbox.get("hasEthereum") is False,
              frame_sandbox)
        frame_srcdoc = launch.wait_beacon("frame-srcdoc", 20)
        check("srcdoc inherited-origin subframe injected",
              frame_srcdoc and frame_srcdoc.get("hasEthereum") is True,
              frame_srcdoc)

        # نافذة توقيع personal_sign: ملخص 3 أسطر، موافقة
        # (640,362) بهندسة TEAM13 (266+32*3).
        shown = launch.wait_for_count("WALLET_SIGN_PROMPT_SHOWN", 1, 30)
        check("sign prompt shown", shown)
        time.sleep(0.8)
        xtest.click(640, 362)
        stage3 = launch.wait_beacon("stage3", 60)
        signature = (stage3 or {}).get("personalSign") or ""
        digest = keccak256(b"\x19Ethereum Signed Message:\n5hello")
        recovered = ecrecover(digest, signature) \
            if isinstance(signature, str) and len(signature) == 132 else ""
        check("personal_sign signature recovers wallet address",
              recovered == ADDRESS, signature)

        # توقيع ثانٍ: رفض (640,406) يعيد 4001.
        shown = launch.wait_for_count("WALLET_SIGN_PROMPT_SHOWN", 2, 30)
        check("second sign prompt shown", shown)
        time.sleep(0.8)
        xtest.click(640, 406)
        stage4 = launch.wait_beacon("stage4", 60)
        check("rejected sign is 4001",
              stage4 and (stage4.get("personalSignRejected") or {}).get(
                  "error") == 4001, stage4)

        # typed data: ملخص أطول؛ زر الموافقة أسفل.
        shown = launch.wait_for_count("WALLET_SIGN_PROMPT_SHOWN", 3, 30)
        check("typed-data prompt shown", shown)
        time.sleep(0.8)
        # summary lines: address,type,domain,contract,
        # message wrapped: 7 lines -> approve y=490.
        xtest.click(640, 490)
        stage5 = launch.wait_beacon("stage5", 45)
        if not stage5:
            # إعادة نقر الموضع نفسه إن تأخر الرد.
            xtest.click(640, 490)
            stage5 = launch.wait_beacon("stage5", 45)
        typed_sig = (stage5 or {}).get("typedSign") or ""
        typed_digest = bytes.fromhex(
            "be609aee343fb3c4b28e1df9e632fca64fcfaede20f02e86244efddf30957bd2")
        recovered = ecrecover(typed_digest, typed_sig) \
            if isinstance(typed_sig, str) and len(typed_sig) == 132 else ""
        check("typed-data v4 signature recovers wallet address",
              recovered == ADDRESS, typed_sig)

        stage6 = launch.wait_beacon("stage6", 60)
        check("eth_call via configured RPC",
              stage6 and stage6.get("ethCall") == "0x1234", stage6)
        check("eth_blockNumber via configured RPC",
              stage6 and stage6.get("blockNumber") == "0x10", stage6)
        check("switch to unknown chain is 4902",
              stage6 and (stage6.get("switchChain") or {}).get(
                  "error") == 4902, stage6)
        check("eth_sign forbidden 4200",
              stage6 and (stage6.get("ethSign") or {}).get("error") == 4200,
              stage6)

        # إضافة سلسلة بنقطة RPC المستخدم: موافقة نافذة.
        shown = launch.wait_for_count("WALLET_SIGN_PROMPT_SHOWN", 4, 30)
        check("add-chain prompt shown", shown)
        time.sleep(0.8)
        xtest.click(640, 362)
        stage7 = launch.wait_beacon("stage7", 45)
        check("addEthereumChain switches to user RPC chain",
              stage7 and stage7.get("addChain") is None and
              stage7.get("chainAfterAdd") == "0x89", stage7)
        # تبديل عودة للسلسلة 1: موافقة نافذة.
        shown = launch.wait_for_count("WALLET_SIGN_PROMPT_SHOWN", 5, 30)
        check("switch-chain prompt shown", shown)
        time.sleep(0.8)
        xtest.click(640, 362)
        stage8 = launch.wait_beacon("stage8", 20)
        if not stage8:
            xtest.click(640, 362)
            stage8 = launch.wait_beacon("stage8", 45)
        check("switchEthereumChain back to 0x1",
              stage8 and stage8.get("switchBack") is None and
              stage8.get("chainAfterSwitch") == "0x1", stage8)

        # معاملة: ملخص 7 أسطر، موافقة (640,490).
        shown = launch.wait_for_count("WALLET_SIGN_PROMPT_SHOWN", 6, 30)
        check("transaction prompt shown", shown)
        time.sleep(0.8)
        xtest.click(640, 490)
        final = launch.wait_beacon("final", 60)
        check("sendTransaction returns RPC tx hash",
              final and final.get("sendTx") == "0x" + "ab" * 32, final)
        methods = [call.get("method") for call in RPC_CALLS]
        check("RPC sequence chain/nonce/gas/sendRaw",
              methods[-4:] == ["eth_chainId", "eth_getTransactionCount",
                               "eth_gasPrice", "eth_sendRawTransaction"],
              methods)
        raw = ""
        for call in RPC_CALLS:
            if call.get("method") == "eth_sendRawTransaction":
                raw = call["params"][0]
        sender = ""
        fields = []
        if raw:
            fields, _ = rlp_decode(bytes.fromhex(raw[2:]))
            nonce, gas_price, gas, to, value, data, v, r, s = fields
            unsigned = rlp_encode([nonce, gas_price, gas, to, value, data,
                                   b"\x01", b"", b""])
            recid = int.from_bytes(v, "big") - 37
            sig = (r.rjust(32, b"\0") + s.rjust(32, b"\0") +
                   bytes([27 + recid])).hex()
            sender = ecrecover(keccak256(unsigned), "0x" + sig)
        check("signed raw tx sender is wallet (EIP-155)",
              sender == ADDRESS and len(fields) == 9 and
              int.from_bytes(fields[0], "big") == 9, sender)

        launch.stop()
        check("subframe injection logged",
              "frame=subframe" in launch.buf)
        check("rpc start/done logged without endpoint",
              "WALLET_RPC_START" in launch.buf and
              "WALLET_RPC_DONE" in launch.buf and
              "/rpc" not in launch.buf)
        for line in launch.buf.splitlines():
            if "WALLET_" in line:
                print("LOG", line[:220], flush=True)
        check("password and signature never logged",
              PASSWORD not in launch.buf and
              (not signature or signature not in launch.buf))
    finally:
        server.shutdown()
        xvfb.terminate()
    failed = [r for r in RESULTS if not r[1]]
    print("TEAM12-LIVE: %d PASS / %d FAIL" %
          (len(RESULTS) - len(failed), len(failed)))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
