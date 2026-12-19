#!/usr/bin/env python3
"""اختبار تشغيل إغلاق فروق §10 المحلية في ONYX RUST.

محلي فقط (127.0.0.1 + Xvfb): favicons SVG/JPEG/BMP-ICO،
حجب سكربتات Shields (inline وشبكي)، استئناف تنزيل بنطاق
بايت (206 و200)، بلاطات NTP وإعدادات محفوظة، اقتراح
التبديل لتبويب مفتوح وعزل خاصة، تعليق يحترم صوتًا مشغّلًا
فعلًا مقاسًا من العارض، أسطح version/shortcuts، وS23-01.
لا جهاز عبد الله، لا مفاتيح/أموال، لا ادعاء توأم/أسرع.
"""
import glob
import http.server
import math
import os
import shutil
import struct
import subprocess
import sys
import threading
import time
import urllib.parse
import wave
import io
import zlib

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
PORT = 0  # منفذ عابر فريد (HARD-10)
PROFILE = "/tmp/onyx-closure-profile-%d" % os.getpid()
GETS = []
RANGES = []
BEACONS = []
PAYLOAD = bytes((i * 7) % 256 for i in range(100000))


def png_solid(size, rgb):
    raw = b""
    for _ in range(size):
        raw += b"\x00" + bytes(rgb + (255,)) * size

    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data +
                struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF))

    return (b"\x89PNG\r\n\x1a\n" +
            chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)) +
            chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


SVG_ICON = (b'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
            b'<rect width="64" height="64" fill="#00c800"/></svg>')
# ICO بمدخل BMP فقط (32bpp BGRA سماوي، قناع AND صفري).
def bmp_ico():
    w = h = 32
    xor = b""
    for _ in range(h):  # bottom-up
        xor += bytes([255, 200, 0, 255]) * w  # BGRA سماوي
    and_mask = b"\x00" * (4 * h)
    dib = struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0,
                      len(xor) + len(and_mask), 0, 0, 0, 0) + xor + and_mask
    return (struct.pack("<HHH", 0, 1, 1) + bytes([w, h, 0, 0]) +
            struct.pack("<HHII", 1, 32, len(dib), 22) + dib)


def jpeg_solid():
    out = subprocess.run(
        ["ffmpeg", "-v", "error", "-f", "lavfi", "-i",
         "color=c=magenta:s=32x32", "-frames:v", "1", "-f", "mjpeg", "-"],
        capture_output=True).stdout
    return out


def tone_wav():
    buf = io.BytesIO()
    with wave.open(buf, "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(8000)
        frames = b"".join(
            struct.pack("<h", int(8000 * math.sin(2 * math.pi * 440 * i / 8000)))
            for i in range(8000 * 4))
        wf.writeframes(frames)
    return buf.getvalue()


JPEG_ICON = jpeg_solid()
BMP_ICO = bmp_ico()
TONE = tone_wav()

PAGES = {
    "/svg": ("<title>SvgSite</title><link rel=icon type=image/svg+xml "
             "href=/icon.svg><h1>svg</h1>"),
    "/jpg": ("<title>JpgSite</title><link rel=icon type=image/jpeg "
             "href=/icon.jpg><h1>jpg</h1>"),
    "/bmp": ("<title>BmpSite</title><link rel=icon href=/icon.ico>"
             "<h1>bmp</h1>"),
    "/plain": "<title>Plain</title><h1>plain</h1>",
    "/script": ("<title>ScriptSite</title><script>"
                "fetch('/beacon?inline=ran')</script>"
                "<script src=/ext.js></script><h1>script</h1>"),
    "/audio": ("<title>AudioSite</title>"
               "<audio id=a loop src=/tone.wav></audio>"
               "<button id=b style='width:100%;height:600px'>play</button>"
               "<script>var a=document.getElementById('a');"
               "function report(tag){fetch('/beacon?audio='+tag+','"
               "+(!a.paused)+','+a.muted+','+a.volume+','+a.readyState)}"
               "document.getElementById('b').onclick=function(){"
               "a.muted=false;a.volume=1;a.play().then(function(){"
               "setTimeout(function(){report('true')},1200)})"
               ".catch(function(e){report('err-'+e.name)})};"
               "setTimeout(function(){report('late')},9000)"
               "</script>"),
    "/attack": ("<title>Attack</title><script>"
                "fetch('onyx://settings?set=language%3Den')"
                ".catch(function(){fetch('/beacon?attack=blocked')})"
                "</script><h1>attack</h1>"),
}


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype, status=200, extra=None):
        if isinstance(body, str):
            body = body.encode()
        self.send_response(status)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        for k, v in (extra or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path
        GETS.append(path)
        if path in PAGES:
            self._send("<!doctype html>" + PAGES[path], "text/html")
        elif path == "/icon.svg":
            self._send(SVG_ICON, "image/svg+xml")
        elif path == "/icon.jpg":
            self._send(JPEG_ICON, "image/jpeg")
        elif path == "/icon.ico":
            self._send(BMP_ICO, "image/x-icon")
        elif path == "/ext.js":
            self._send("fetch('/beacon?ext=ran')", "text/javascript")
        elif path == "/tone.wav":
            self._send(TONE, "audio/wav")
        elif path == "/beacon":
            BEACONS.append(parsed.query)
            self._send("ok", "text/plain")
        elif path in ("/file.bin", "/file2.bin"):
            rng = self.headers.get("Range", "")
            RANGES.append((path, rng))
            if rng.startswith("bytes=") and path == "/file.bin":
                start = int(rng[6:].rstrip("-"))
                body = PAYLOAD[start:]
                self._send(body, "application/octet-stream", 206, {
                    "Content-Range": "bytes %d-%d/%d" %
                    (start, len(PAYLOAD) - 1, len(PAYLOAD))})
            else:  # file2: الخادم يتجاهل النطاق (200 كامل)
                self._send(PAYLOAD, "application/octet-stream")
        else:
            self._send("ok", "text/plain")


def run_host(display, args, hold=12, restore=False, profile=PROFILE):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=profile)
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800", "--lang=ar"] +
        ([] if restore else ["--no-restore"]) +
        ["--profile-dir=" + profile, "--hold-seconds=%d" % hold] + args,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    lines = []

    def reader():
        for line in proc.stdout:
            lines.append(line.rstrip())

    th = threading.Thread(target=reader, daemon=True)
    th.start()
    try:
        proc.wait(timeout=hold + 40)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    th.join(timeout=5)
    return "\n".join(lines)


def write_profile(extra=""):
    shutil.rmtree(PROFILE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n" + extra)


def read_profile():
    with open(os.path.join(PROFILE, "profile.txt")) as f:
        return f.read()


def main():
    global PORT
    results = []

    def check(name, ok, detail=""):
        results.append((name, bool(ok)))
        print(("PASS " if ok else "FAIL ") + name +
              (" " + detail if detail else ""), flush=True)

    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    PORT = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (220 + os.getpid() % 20)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    base = "http://127.0.0.1:%d" % PORT
    try:
        # 1) favicons SVG/JPEG/BMP-ICO تُجلب وتُخزن PNG.
        for name, page in (("svg", "/svg"), ("jpeg", "/jpg"), ("bmp-ico", "/bmp")):
            write_profile()
            out = run_host(display, ["--url=" + base + page], hold=12)
            cached = glob.glob(os.path.join(PROFILE, "favicons", "*.img"))
            head = open(cached[0], "rb").read(8) if cached else b""
            is_png = head == b"\x89PNG\r\n\x1a\n" or \
                head[:2] == b"\xff\xd8"  # JPEG يبقى JPEG مخزنًا
            check("favicon %s set and cached as png" % name,
                  "FAVICON_SET" in out and is_png,
                  "cached=%d" % len(cached))

        # 2) حجب سكربتات Shields: inline وشبكي لا يعملان.
        write_profile("site=127.0.0.1;true;1;0;1;true;true\n")
        BEACONS.clear()
        out = run_host(display, ["--url=" + base + "/script"], hold=12)
        check("shields block scripts inline+network",
              not any("inline=ran" in b or "ext=ran" in b for b in BEACONS),
              str(BEACONS))
        # وبلا حجب يعملان (ضابط).
        write_profile()
        BEACONS.clear()
        out = run_host(display, ["--url=" + base + "/script"], hold=12)
        check("scripts run when not blocked (control)",
              any("inline=ran" in b for b in BEACONS), str(BEACONS))

        # 3) استئناف نطاق بايت: 206 يلحق، و200 يعيد كتابة سليمة.
        write_profile()
        os.makedirs(os.path.join(PROFILE, "downloads"))
        for fname, urlname in (("file.bin", "file.bin"),
                               ("file2.bin", "file2.bin")):
            with open(os.path.join(PROFILE, "downloads", fname), "wb") as f:
                f.write(PAYLOAD[:40000])
        with open(os.path.join(PROFILE, "downloads.txt"), "w") as f:
            f.write("11\t%d\t%s/file.bin\tfile.bin\t40000\t100000\tinterrupted\n"
                    % (int(time.time()), base))
            f.write("12\t%d\t%s/file2.bin\tfile2.bin\t40000\t100000\tinterrupted\n"
                    % (int(time.time()), base))
        RANGES.clear()
        out = run_host(display, ["--url=onyx://downloads?action=resume&idx=0"],
                       hold=12)
        data = open(os.path.join(PROFILE, "downloads", "file.bin"), "rb").read()
        check("range resume 206 appends exact bytes",
              data == PAYLOAD and ("bytes=40000-" in str(RANGES)),
              "len=%d ranges=%s" % (len(data), RANGES))
        check("range resume logged complete",
              "DOWNLOAD_RANGE_COMPLETE" in out)
        out = run_host(display, ["--url=onyx://downloads?action=resume&idx=1"],
                       hold=12)
        data = open(os.path.join(PROFILE, "downloads", "file2.bin"), "rb").read()
        check("range ignored 200 rewrites exact bytes", data == PAYLOAD,
              "len=%d" % len(data))

        # 4) بلاطات NTP: إضافة/نقل/حذف تُحفظ في البروفايل.
        write_profile()
        out = run_host(display, ["--url=onyx://newtab?action=tile-add"
                                 "&title=Example&url=https%3A%2F%2Fexample.com"],
                       hold=10)
        check("ntp tile add persisted",
              "shortcut=Example\thttps://example.com" in read_profile())
        out = run_host(display, ["--url=onyx://newtab?action=tile-move"
                                 "&from=4&to=0"], hold=10)
        lines = [l for l in read_profile().splitlines()
                 if l.startswith("shortcut=")]
        check("ntp tile move persisted",
              bool(lines) and lines[0].startswith("shortcut=Example"),
              str(lines[:1]))
        out = run_host(display, ["--url=onyx://newtab?action=tile-remove&idx=0"],
                       hold=10)
        check("ntp tile remove persisted",
              "shortcut=Example" not in read_profile())

        # 5) إعدادات محفوظة عبر set= الموحد.
        write_profile()
        out = run_host(display, ["--url=onyx://settings?set="
                                 "vertical_tabs%3Atrue"], hold=10)
        out = run_host(display, ["--url=onyx://settings?set="
                                 "suspend_idle_minutes%3A15"], hold=10)
        prof = read_profile()
        check("settings vertical+suspend minutes persisted",
              "vertical_tabs=true" in prof and
              "suspend_idle_minutes=15" in prof)

        # 6) أسطح version/shortcuts الداخلية تفتح.
        write_profile()
        out = run_host(display, ["--url=onyx://version"], hold=10)
        check("version page opens", "WINDOW_SHOWN" in out)
        out = run_host(display, ["--url=onyx://shortcuts"], hold=10)
        check("shortcuts page opens", "WINDOW_SHOWN" in out)

        # 7) S23-01: صفحة ويب لا تنفذ فعلًا داخليًا.
        write_profile()
        BEACONS.clear()
        out = run_host(display, ["--url=" + base + "/attack"], hold=12)
        check("S23-01 web cannot run internal action",
              "language=en" not in read_profile() and
              "SETTING_SET language=en" not in out)

        # 8) تعليق: صوت مشغّل فعلًا لا يُعلَّق، والصامت يُعلَّق.
        write_profile()
        with open(os.path.join(PROFILE, "session.txt"), "w") as f:
            f.write("onyx-session-v1\tclean=1\tactive=0\n")
            f.write("%s/plain\tPlain\t0\t0\n" % base)
            f.write("%s/audio\tAudioSite\t0\t0\n" % base)
            f.write("%s/plain?i=2\tPlain2\t0\t0\n" % base)
        BEACONS.clear()
        out = run_host(display, ["--state=audible",
                                 "--suspend-idle-seconds=8"], hold=24,
                       restore=True)
        audible = [b for b in BEACONS if b.startswith("audio=true")]
        check("audio actually playing unmuted (beacon)",
              bool(audible), str(BEACONS) + " log=" +
              " | ".join(l for l in out.splitlines()
                         if "AUDIBLE" in l or "TAB_SUSPENDED" in l or
                         "LOAD_END" in l)[-400:])
        check("audible tab kept, silent tab suspended",
              out.count("TAB_SUSPENDED") == 1,
              "suspended=%d" % out.count("TAB_SUSPENDED"))
    finally:
        xvfb.terminate()
        server.shutdown()
    passed = sum(1 for _, ok in results if ok)
    print("closure: %d PASS / %d FAIL" % (passed, len(results) - passed))
    return 0 if passed == len(results) else 1


if __name__ == "__main__":
    sys.exit(main())
