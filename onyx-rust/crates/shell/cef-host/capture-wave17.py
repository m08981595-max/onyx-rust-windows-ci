#!/usr/bin/env python3
"""إثبات موجة 17أ واجهة/متصفح (Xvfb/CEF محلي 1920x1080).

الاستعمال: ONYX_BIN=<binary> capture-wave17.py <مجلد-الإخراج>

جلسات بنفس السكربت قبل/بعد:
1) shields: صفحة محلية تستدعي أسطح farbling الحقيقية
   (Canvas getImageData + WebGL UNMASKED + Audio
   Analyser) ثم لوحة Shields وتفاصيلها بالنقر؛
   الحكم من سجل SHIELDS_PANEL_DATA fingerprinting.
2) spa: pushState داخل المستند + عنوان جديد بلا
   LoadEnded؛ الحكم من history.txt في البروفايل
   وسجل SPA_NAVIGATION/HISTORY_RECORDED.
3) groupeditor/walletpopup/siteinfo: نقر XTest حقيقي
   على زر إغلاق/قرار كل نافذة؛ الحكم خروج نظيف
   وسجل القرار وPOPUP_ACTION_DEFERRED في «بعد».
لا جهاز ولا نشر ولا ادعاء توأم.
"""
import http.server
import os
import re
import select
import shutil
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
BASE = os.path.expanduser("~/.cache/onyx-wave17-%d" % os.getpid())
W, H = 1920, 1080
CHECKS = []


def check(name, ok, detail=""):
    CHECKS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:500]) if detail and not ok else ""),
          flush=True)


PAGE = b"""<!doctype html><html><head><meta charset=utf-8>
<title>wave17 home</title></head><body>
<h1 style="font-size:48px">wave17 fingerprint + SPA</h1>
<p id="route" style="font-size:32px">route: home</p>
<script>
window.addEventListener('load', function(){
  setTimeout(function(){
    try{
      var c=document.createElement('canvas'); c.width=200; c.height=60;
      var x=c.getContext('2d'); x.fillStyle='#336699';
      x.fillRect(0,0,200,60); x.fillStyle='#ffcc00';
      x.font='20px sans-serif'; x.fillText('onyx',10,35);
      x.getImageData(0,0,200,60);
    }catch(e){}
    try{
      var gl=document.createElement('canvas').getContext('webgl');
      if(gl){ gl.getParameter(37445); gl.getParameter(37446); }
    }catch(e){}
    try{
      var ac=new (window.AudioContext||window.webkitAudioContext)();
      var an=ac.createAnalyser();
      an.getFloatFrequencyData(new Float32Array(an.frequencyBinCount));
    }catch(e){}
    fetch('/beacon-fp-done').catch(function(){});
  }, 400);
  setTimeout(function(){
    history.pushState({}, '', '/spa-route');
    document.title = 'wave17 SPA route';
    document.getElementById('route').textContent = 'route: spa-route';
    fetch('/beacon-spa-done').catch(function(){});
  }, 2500);
});
</script></body></html>"""


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        body = PAGE if self.path in ("/", "/spa-route") else b"ok"
        ctype = "text/html" if body is PAGE else "text/plain"
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def start_xvfb():
    for n in range(300 + os.getpid() % 200, 560):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", disp, "-nolock", "-screen", "0",
             "%dx%dx24" % (W, H)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def shot(display, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    for _ in range(3):
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
             "-video_size", "%dx%d" % (W, H), "-i", display,
             "-frames:v", "1", path],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            timeout=30)
        if os.path.exists(path) and os.path.getsize(path) > 20000:
            break
        time.sleep(2)
    size = os.path.getsize(path) if os.path.exists(path) else 0
    print("shot", os.path.basename(path), size, flush=True)
    return size > 20000


class Host:
    def __init__(self, display, name, url, state=None, hold=75):
        self.profile = os.path.join(BASE, name)
        os.makedirs(self.profile, exist_ok=True)
        with open(os.path.join(self.profile, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=en\nsearch_engine=google\n"
                    "bookmarks_bar=true\ngpc_enabled=false\n")
        tmpdir = os.path.join(BASE, "tmp")
        os.makedirs(tmpdir, exist_ok=True)
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1",
                   DISPLAY=display, ONYX_PROFILE_DIR=self.profile,
                   TMPDIR=tmpdir)
        args = [BIN, "--width=%d" % W, "--height=%d" % H,
                "--lang=en", "--no-restore", "--tabs=1",
                "--profile-dir=" + self.profile,
                "--hold-seconds=%d" % hold, "--url=" + url]
        if state:
            args.append("--state=" + state)
        self.proc = subprocess.Popen(
            args, cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)
        self.buf = ""

    def wait(self, needle, timeout=70):
        deadline = time.time() + timeout
        while time.time() < deadline and needle not in self.buf:
            if self.proc.poll() is not None:
                break
            ready, _, _ = select.select([self.proc.stdout], [], [], 0.5)
            if ready:
                chunk = os.read(self.proc.stdout.fileno(), 65536)
                if not chunk:
                    break
                self.buf += chunk.decode("utf-8", "replace")
        return needle in self.buf

    def finish(self, wait_exit=False):
        if wait_exit:
            try:
                rc = self.proc.wait(timeout=100)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                rc = self.proc.wait()
        else:
            self.proc.terminate()
            try:
                rc = self.proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                rc = self.proc.wait()
        try:
            rest = self.proc.stdout.read() or ""
        except Exception:
            rest = ""
        self.buf += rest
        return rc

    def lines(self, needle):
        return [ln for ln in self.buf.splitlines() if needle in ln]


def main():
    out_dir = os.path.abspath(sys.argv[1])
    os.makedirs(out_dir, exist_ok=True)
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE, exist_ok=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    sys.path.insert(0, HERE)
    from xtest_shim import make_xtest
    url = "http://127.0.0.1:%d/" % port
    try:
        # 1) Shields: بصمة حقيقية ثم لوحة وتفاصيل.
        h = Host(display, "shields", url, state="shields")
        h.wait("SHIELDS_PANEL_DATA", 80)
        time.sleep(4)
        ok1 = shot(display, os.path.join(out_dir, "shields-panel.png"))
        make_xtest(display).click(1718, 632)  # صف التفاصيل
        details = h.wait("details=1", 25)
        time.sleep(3)
        ok2 = shot(display, os.path.join(out_dir, "shields-details.png"))
        rc = h.finish()
        open(os.path.join(out_dir, "shields.log"), "w").write(h.buf)
        m = re.findall(
            r"SHIELDS_PANEL_DATA site=127\.0\.0\.1 ads=(\d+) "
            r"scripts=(\d+) fingerprinting=(\d+) cookies=(\d+) "
            r"https=(\d+) entries=(\d+)", h.buf)
        print("panel counters:", m, flush=True)
        print("fp lines:", h.lines("FINGERPRINT"), flush=True)
        check("shields shots", ok1 and ok2)
        check("shields details opened by click", details,
              h.lines("SHIELDS_PANEL_DATA")[-2:])
        check("fingerprinting counter fed by farbling",
              bool(m) and int(m[-1][2]) >= 2, m)
        check("shields session no crash", rc in (0, -15), rc)

        # 2) SPA: pushState بلا LoadEnded.
        h = Host(display, "spa", url)
        h.wait("LOAD_END", 80)
        spa_log = h.wait("SPA_NAVIGATION", 30)
        time.sleep(3)
        ok = shot(display, os.path.join(out_dir, "spa-route.png"))
        rc = h.finish()
        open(os.path.join(out_dir, "spa.log"), "w").write(h.buf)
        hist_path = os.path.join(h.profile, "history.txt")
        hist = open(hist_path).read() if os.path.exists(hist_path) else ""
        print("history.txt:\n" + hist, flush=True)
        print("spa lines:", h.lines("SPA_") + h.lines("HISTORY_RECORDED"),
              flush=True)
        check("spa shot", ok)
        check("spa navigation logged", spa_log)
        check("spa route in history with its title",
              "/spa-route" in hist and "wave17 SPA route" in hist, hist)
        check("spa session no crash", rc in (0, -15), rc)

        # 3) بقية المنبثقات: نقر قرار/إغلاق حقيقي.
        cases = [
            # name, state, url, shown marker, click, answer marker
            ("groupeditor", "groupeditor", "onyx://newtab",
             "GROUP_EDITOR_SHOWN", (960, 267), "POPUP_ACTION_DEFERRED"),
            ("walletpopup", "walletpopup", "onyx://newtab",
             "WALLET_PROMPT_SHOWN", (960, 404),
             "WALLET_POPUP_STATE_DECISION"),
            ("siteinfo", "siteinfo", url,
             "SITE_INFO_SHOWN", (192, 666), "POPUP_ACTION_DEFERRED"),
        ]
        for name, state, curl, shown, (cx, cy), answer in cases:
            h = Host(display, name, curl, state=state)
            seen = h.wait(shown, 80)
            time.sleep(3)
            ok1 = shot(display, os.path.join(out_dir, name + ".png"))
            make_xtest(display).click(cx, cy)
            answered = h.wait(answer, 25)
            time.sleep(3)
            ok2 = shot(display,
                       os.path.join(out_dir, name + "-after-click.png"))
            rc = h.finish()
            open(os.path.join(out_dir, name + ".log"), "w").write(h.buf)
            print(name, "deferred:", h.lines("POPUP_ACTION_DEFERRED"),
                  flush=True)
            check(name + " shown+shots", seen and ok1 and ok2)
            check(name + " click answered deferred", answered,
                  h.buf.splitlines()[-5:])
            check(name + " session no crash", rc in (0, -15), rc)
    finally:
        xvfb.terminate()
        server.shutdown()
        shutil.rmtree(BASE, ignore_errors=True)
    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1


if __name__ == "__main__":
    sys.exit(main())
