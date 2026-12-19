#!/usr/bin/env python3
"""TEAM13: عميل XTEST محلي بلا libXtst.

المشكلة (TEAM12-INTEGRATION): بعد إعادة تشغيل VM
غابت `libXtst.so.6` فتعذّرت إعادة اختباري المحفظة
وبوابات المضيف الحيين، مع أن خادم Xvfb نفسه يعلن
امتداد XTEST. libXtst مجرد عميل رقيق فوق بروتوكول
X11؛ هذا الملف يتكلم البروتوكول نفسه مباشرة عبر
مقبس X11 المحلي:

- مصافحة X11 بلا مصادقة (Xvfb الاختبار المحلي وحده؛
  خادم يطلب مصادقة يفشل صراحة، لا تخمين كوكيز).
- `QueryExtension("XTEST")` ثم `GetVersion`، وغياب
  الامتداد خطأ صريح لا بديل صامت.
- `FakeInput` (minor 2) لحركة مطلقة/زر/مفتاح:
  أحداث إدخال حقيقية من الخادم (علم send_event
  صفر)، لا `XSendEvent` اصطناعي قد تتجاهله الأدوات.
  إحداثيات الحركة عند offset 24 في طلب FakeInput
  كما `xXTestFakeInputReq` في xtestproto.h (pad1+
  pad2 قبل rootX)، وثبتت قياسًا بـQueryPointer ضد
  Xvfb: detail=0 مطلق وdetail=1 نسبي.
- خريطة مفاتيح بـ`GetKeyboardMapping` من الخادم
  نفسه (لا libX11 أيضًا)، مع Shift عند الحاجة.

واجهة `click`/`type_text` مطابقة لفئات XTest في
اختبارات TEAM11/TEAM12 حتى يكون البديل سلوكيًا لا
شكليًا. تشغيل مباشر = اختبار ذاتي: يطلق Xvfb خاصًا،
ينشئ نافذة مستمعة بالبروتوكول الخام، يرسل حركة/
زرًا/مفتاحًا، ويتحقق أن الأحداث وصلت بإحداثياتها
وبلا علم اصطناعي.
"""
import os
import socket
import struct
import subprocess
import sys
import time


class XTestShimError(RuntimeError):
    pass


# أكواد أحداث X11 الأساسية.
KEY_PRESS = 2
KEY_RELEASE = 3
BUTTON_PRESS = 4
BUTTON_RELEASE = 5
MOTION_NOTIFY = 6

_KEYSYMS = {
    "minus": 0x2D, "underscore": 0x5F, "space": 0x20,
    "Return": 0xFF0D, "Tab": 0xFF09, "Escape": 0xFF1B,
    "Shift_L": 0xFFE1, "Shift_R": 0xFFE2,
    "period": 0x2E, "comma": 0x2C, "slash": 0x2F,
    "backslash": 0x5C, "colon": 0x3A, "semicolon": 0x3B,
    "at": 0x40, "numbersign": 0x23, "dollar": 0x24,
    "percent": 0x25, "asciicircum": 0x5E, "ampersand": 0x26,
    "asterisk": 0x2A, "parenleft": 0x28, "parenright": 0x29,
    "plus": 0x2B, "equal": 0x3D, "bracketleft": 0x5B,
    "bracketright": 0x5D, "braceleft": 0x7B, "braceright": 0x7D,
    "bar": 0x7C, "less": 0x3C, "greater": 0x3E,
    "question": 0x3F, "exclam": 0x21, "quotedbl": 0x22,
    "apostrophe": 0x27, "grave": 0x60, "asciitilde": 0x7E,
}


def _keysym_for_char(ch):
    if ch in _KEYSYMS:
        return _KEYSYMS[ch]
    if len(ch) == 1 and 0x20 <= ord(ch) <= 0x7E:
        return ord(ch)
    return None


class XTestShim:
    """ماوس ولوحة XTest حقيقيان ببروتوكول X11 الخام."""

    backend = "xtest-protocol-shim (no libXtst)"

    def __init__(self, display):
        self.display = display
        name = display.strip()
        if name.startswith("unix:"):
            name = name[5:]
        if not name.startswith(":"):
            raise XTestShimError(
                "shim supports local unix displays only: %r" % display)
        number = name[1:].split(".")[0]
        if not number.isdigit():
            raise XTestShimError("bad display %r" % display)
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(10)
        self.sock.connect("/tmp/.X11-unix/X" + number)
        self._buf = b""
        self._seq = 0
        self._events = []
        self._handshake()
        self.opcode = self._query_extension("XTEST")
        if self.opcode is None:
            raise XTestShimError("XTEST extension absent on " + display)
        major, minor = self._xtest_version()
        if major < 2:
            raise XTestShimError(
                "XTEST version %d.%d too old" % (major, minor))
        self.version = (major, minor)
        self._keymap = None

    # --- نقل X11 خام ---
    def _read(self, count):
        while len(self._buf) < count:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise XTestShimError("X server closed connection")
            self._buf += chunk
        out, self._buf = self._buf[:count], self._buf[count:]
        return out

    def _handshake(self):
        self.sock.sendall(struct.pack("<BBHHHHH", ord("l"), 0, 11, 0, 0, 0, 0))
        hdr = self._read(8)
        if hdr[0] != 1:
            reason = self._read(hdr[1]) if hdr[1] else b""
            raise XTestShimError(
                "X setup refused (auth required?): %r" % reason)
        length = struct.unpack("<H", hdr[6:8])[0]
        body = self._read(length * 4)
        fields = struct.unpack("<IIIIHHBBBBBBBBI", body[:32])
        vendor_len, formats_len = fields[4], fields[7]
        self.min_keycode, self.max_keycode = fields[12], fields[13]
        off = 32 + ((vendor_len + 3) // 4) * 4 + formats_len * 8
        self.root = struct.unpack("<I", body[off:off + 4])[0]
        self.rid_base, self.rid_mask = fields[1], fields[2]
        self._next_rid = self.rid_base

    def _send(self, data):
        self._seq += 1
        self.sock.sendall(data)
        return self._seq

    def _reply(self, data):
        """يرسل طلبًا برد ويعيد (ترويسة 32، بقية).

        أحداث واردة أثناء الانتظار تُحفظ للاختبار
        الذاتي بدل ابتلاعها، وخطأ X يرفع صراحة.
        """
        self._send(data)
        while True:
            hdr = self._read(32)
            kind = hdr[0] & 0x7F
            if kind == 1:
                length = struct.unpack("<I", hdr[4:8])[0]
                extra = self._read(length * 4) if length else b""
                return hdr, extra
            if kind == 0:
                raise XTestShimError(
                    "X error code=%d major=%d minor=%d" %
                    (hdr[1], hdr[10], struct.unpack("<H", hdr[8:10])[0]))
            self._events.append(hdr)

    def _query_extension(self, name):
        raw = name.encode()
        pad = (4 - len(raw) % 4) % 4
        length = 2 + (len(raw) + pad) // 4
        hdr, _ = self._reply(
            struct.pack("<BBHHH", 98, 0, length, len(raw), 0) +
            raw + b"\0" * pad)
        # xQueryExtensionReply: present/opcode عند 8/9.
        return hdr[9] if hdr[8] else None

    def _xtest_version(self):
        hdr, _ = self._reply(
            struct.pack("<BBHBBH", self.opcode, 0, 2, 2, 0, 2))
        return hdr[1], struct.unpack("<H", hdr[8:10])[0]

    def sync(self):
        # GetInputFocus: رد يجبر الخادم على معالجة ما قبله.
        self._reply(struct.pack("<BBH", 43, 0, 1))

    def query_pointer(self):
        hdr, _ = self._reply(struct.pack("<BBHI", 38, 0, 2, self.root))
        return struct.unpack("<hh", hdr[16:20])

    # --- FakeInput ---
    def _fake_input(self, event_type, detail, x=0, y=0):
        # xXTestFakeInputReq ‏36 بايت؛ الإحداثيات عند
        # offset 24 كما xtestproto.h ومقاسة ضد Xvfb.
        data = bytearray(36)
        struct.pack_into("<BBHBBH", data, 0, self.opcode, 2, 9,
                         event_type, detail, 0)
        struct.pack_into("<I", data, 12, self.root)
        struct.pack_into("<hh", data, 24, x, y)
        self._send(bytes(data))

    def motion(self, x, y):
        self._fake_input(MOTION_NOTIFY, 0, x, y)  # detail 0 = مطلق
        self.sync()

    def button(self, button, press):
        self._fake_input(BUTTON_PRESS if press else BUTTON_RELEASE, button)
        self.sync()

    def key(self, keycode, press):
        self._fake_input(KEY_PRESS if press else KEY_RELEASE, keycode)
        self.sync()

    def click(self, x, y):
        self.motion(x, y)
        time.sleep(0.4)
        self.button(1, True)
        time.sleep(0.2)
        self.button(1, False)
        time.sleep(0.5)

    # --- لوحة مفاتيح من خادم X نفسه ---
    def _load_keymap(self):
        count = self.max_keycode - self.min_keycode + 1
        hdr, extra = self._reply(struct.pack(
            "<BBHBBH", 101, 0, 2, self.min_keycode, count, 0))
        per = hdr[1]
        mapping = {}
        for index in range(count):
            keycode = self.min_keycode + index
            for column in range(per):
                off = (index * per + column) * 4
                keysym = struct.unpack(
                    "<I", extra[off:off + 4])[0]
                if keysym and keysym not in mapping:
                    mapping[keysym] = (keycode, column)
        self._keymap = mapping

    def _keycode_for(self, keysym):
        if self._keymap is None:
            self._load_keymap()
        return self._keymap.get(keysym)

    def type_text(self, text):
        shift = self._keycode_for(_KEYSYMS["Shift_L"])
        for ch in text:
            name = {"-": "minus", "_": "underscore"}.get(ch, ch)
            keysym = _KEYSYMS.get(name, _keysym_for_char(ch))
            found = self._keycode_for(keysym) if keysym else None
            if not found:
                raise XTestShimError("no keycode for %r" % ch)
            keycode, column = found
            need_shift = column > 0
            if need_shift:
                if not shift:
                    raise XTestShimError("no Shift keycode")
                self.key(shift[0], True)
                time.sleep(0.03)
            self.key(keycode, True)
            time.sleep(0.09)
            self.key(keycode, False)
            if need_shift:
                time.sleep(0.03)
                self.key(shift[0], False)
            time.sleep(0.05)

    def close(self):
        try:
            self.sock.close()
        except OSError:
            pass


def make_xtest(display):
    """libXtst إن وُجدت، وإلا بديل البروتوكول المحلي.

    `ONYX_XTEST_BACKEND=shim|lib` يجبر مسارًا واحدًا
    حتى يكون دليل البديل صريحًا لا صدفة بيئة.
    يعيد كائنًا بواجهة click/type_text وخاصية backend.
    """
    forced = os.environ.get("ONYX_XTEST_BACKEND", "").strip().lower()
    if forced == "shim":
        return XTestShim(display)
    if forced not in ("", "lib"):
        raise XTestShimError("bad ONYX_XTEST_BACKEND %r" % forced)
    try:
        return _LibXTest(display)
    except OSError:
        if forced == "lib":
            raise
        return XTestShim(display)


class _LibXTest:
    backend = "libXtst.so.6"

    def __init__(self, display):
        import ctypes
        self.ctypes = ctypes
        self.x11 = ctypes.CDLL("libX11.so.6")
        self.xtst = ctypes.CDLL("libXtst.so.6")
        self.x11.XOpenDisplay.restype = ctypes.c_void_p
        self.dpy = self.x11.XOpenDisplay(display.encode())
        if not self.dpy:
            raise XTestShimError("XOpenDisplay failed " + display)

    def click(self, x, y):
        c = self.ctypes
        self.xtst.XTestFakeMotionEvent(c.c_void_p(self.dpy), -1, x, y, 0)
        self.x11.XSync(c.c_void_p(self.dpy), 0)
        time.sleep(0.4)
        self.xtst.XTestFakeButtonEvent(c.c_void_p(self.dpy), 1, 1, 0)
        self.x11.XSync(c.c_void_p(self.dpy), 0)
        time.sleep(0.2)
        self.xtst.XTestFakeButtonEvent(c.c_void_p(self.dpy), 1, 0, 0)
        self.x11.XSync(c.c_void_p(self.dpy), 0)
        time.sleep(0.5)

    def type_text(self, text):
        c = self.ctypes
        for ch in text:
            name = {"-": "minus", "_": "underscore"}.get(ch, ch)
            keysym = self.x11.XStringToKeysym(name.encode())
            keycode = self.x11.XKeysymToKeycode(
                c.c_void_p(self.dpy), keysym)
            if not keycode:
                continue
            self.xtst.XTestFakeKeyEvent(
                c.c_void_p(self.dpy), keycode, 1, 0)
            self.x11.XSync(c.c_void_p(self.dpy), 0)
            time.sleep(0.09)
            self.xtst.XTestFakeKeyEvent(
                c.c_void_p(self.dpy), keycode, 0, 0)
            self.x11.XSync(c.c_void_p(self.dpy), 0)
            time.sleep(0.05)


def _selftest():
    """Xvfb خاص + نافذة مستمعة خام: أحداث حقيقية تصل."""
    display = ":%d" % (80 + os.getpid() % 15)
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(1.5)
        shim = XTestShim(display)
        print("backend=%s version=%s root=%#x" %
              (shim.backend, shim.version, shim.root))
        # نافذة مستمعة: CreateWindow + Map + Focus،
        # وقناع أحداث مفتاح/زر/حركة/دخول.
        wid = shim.rid_base + 1
        mask = (1 << 0) | (1 << 1) | (1 << 2) | (1 << 3) | (1 << 6)
        # depth=0 (CopyFromParent)، class=1 InputOutput،
        # visual=0، CWEventMask=0x800 قيمة واحدة.
        shim._send(struct.pack(
            "<BBHIIhhHHHHI", 1, 0, 9, wid, shim.root,
            0, 0, 1280, 800, 0, 1, 0) + struct.pack("<II", 0x800, mask))
        shim._send(struct.pack("<BBHI", 8, 0, 2, wid))       # MapWindow
        shim._send(struct.pack("<BBHIBBH", 42, 0, 3, wid, 0, 0, 0))
        shim.sync()
        shim._events.clear()

        shim.motion(321, 234)
        pos = shim.query_pointer()
        assert pos == (321, 234), pos
        print("PASS motion absolute -> QueryPointer", pos)
        shim.button(1, True)
        time.sleep(0.1)
        shim.button(1, False)
        shim.type_text("aB-")
        shim.sync()
        time.sleep(0.3)
        # اجمع ما تبقى بمهلة قصيرة.
        shim.sock.settimeout(0.5)
        try:
            while True:
                shim._events.append(shim._read(32))
        except (socket.timeout, TimeoutError):
            pass
        seen = []
        for hdr in shim._events:
            kind = hdr[0] & 0x7F
            synthetic = bool(hdr[0] & 0x80)
            detail = hdr[1]
            root_x, root_y = struct.unpack("<hh", hdr[20:24])
            seen.append((kind, detail, root_x, root_y, synthetic))
            print("event type=%d detail=%d root=(%d,%d) synthetic=%s" %
                  (kind, detail, root_x, root_y, synthetic))
        kinds = [s[0] for s in seen]
        assert MOTION_NOTIFY in kinds, seen
        assert BUTTON_PRESS in kinds and BUTTON_RELEASE in kinds, seen
        assert kinds.count(KEY_PRESS) >= 3, seen
        assert kinds.count(KEY_RELEASE) >= 3, seen
        assert not any(s[4] for s in seen), "synthetic XSendEvent leaked"
        press = [s for s in seen if s[0] == BUTTON_PRESS][0]
        assert (press[2], press[3]) == (321, 234), press
        print("PASS button/key events real (send_event=0) at motion point")
        print("XTEST-SHIM-SELFTEST: PASS")
        return 0
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(timeout=5)
        except subprocess.TimeoutExpired:
            xvfb.kill()


if __name__ == "__main__":
    sys.exit(_selftest())
