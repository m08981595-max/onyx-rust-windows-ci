#!/usr/bin/env python3
"""إثبات موجة 18أ (Xvfb/CEF محلي 1920x1080) — يُشغَّل على
بناء ثقيل خارج الحمل المحلي (GitHub Windows/نافذة هادئة):
1) maximum: لوحة Shields -> نقر صف البصمة -> Strict ->
   إعادة تحميل بـfarbling Maximum -> أسطح
   canvas-data-url وwebgl-debug-extension في العدّاد.
2) permissionpopup: نقر «رفض هذه المرة» -> قرار مؤجل.
3) downloadspopup: لوحة التنزيلات الحقيقية -> إغلاق ×.
الاستعمال: ONYX_BIN=<binary> capture-wave18.py <مجلد-الإخراج>
لا جهاز ولا نشر ولا ادعاء توأم.
"""
import http.server, os, re, select, shutil, subprocess, sys, threading, time
HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
BASE = os.path.expanduser("~/.cache/onyx-wave18-%d" % os.getpid())
W, H = 1920, 1080
CHECKS = []
def check(name, ok, detail=""):
    CHECKS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:500]) if detail and not ok else ""), flush=True)
PAGE = b"""<!doctype html><html><head><meta charset=utf-8>
<title>wave18 maximum</title></head><body>
<h1 style="font-size:48px">wave18 fingerprint maximum</h1>
<script>
window.addEventListener('load', function(){ setTimeout(function(){
  try{ var c=document.createElement('canvas'); c.width=200; c.height=60;
    var x=c.getContext('2d'); x.fillStyle='#336699'; x.fillRect(0,0,200,60);
    x.getImageData(0,0,200,60); c.toDataURL(); }catch(e){}
  try{ var gl=document.createElement('canvas').getContext('webgl');
    if(gl){ gl.getExtension('WEBGL_debug_renderer_info');
            gl.getParameter(37445); }
    else { try{ WebGLRenderingContext.prototype.getExtension.call(
             {}, 'WEBGL_debug_renderer_info'); }catch(e2){} }
  }catch(e){}
  try{ var ac=new (window.AudioContext||window.webkitAudioContext)();
    var an=ac.createAnalyser();
    an.getFloatFrequencyData(new Float32Array(an.frequencyBinCount));
  }catch(e){}
}, 400); });
</script></body></html>"""
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        body = PAGE if self.path == "/" else b"ok"
        self.send_response(200)
        self.send_header("Content-Type", "text/html" if body is PAGE else "text/plain")
        self.send_header("Content-Length", str(len(body))); self.end_headers()
        self.wfile.write(body)
def start_xvfb():
    for n in range(300 + os.getpid() % 200, 560):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n): continue
        p = subprocess.Popen(["Xvfb", disp, "-nolock", "-screen", "0",
                              "%dx%dx24" % (W, H)],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None: return disp, p
    raise RuntimeError("no Xvfb")
def shot(display, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    for _ in range(3):
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                        "-video_size", "%dx%d" % (W, H), "-i", display,
                        "-frames:v", "1", path],
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=30)
        if os.path.exists(path) and os.path.getsize(path) > 20000: break
        time.sleep(2)
    size = os.path.getsize(path) if os.path.exists(path) else 0
    print("shot", os.path.basename(path), size, flush=True)
    return size > 20000
class Host:
    def __init__(self, display, name, url, state=None, hold=90):
        self.profile = os.path.join(BASE, name); os.makedirs(self.profile, exist_ok=True)
        with open(os.path.join(self.profile, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=en\nsearch_engine=google\n"
                    "bookmarks_bar=true\ngpc_enabled=false\n")
        tmpdir = os.path.join(BASE, "tmp"); os.makedirs(tmpdir, exist_ok=True)
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=self.profile, TMPDIR=tmpdir)
        args = [BIN, "--width=%d" % W, "--height=%d" % H, "--lang=en",
                "--no-restore", "--tabs=1", "--profile-dir=" + self.profile,
                "--hold-seconds=%d" % hold, "--url=" + url]
        if state: args.append("--state=" + state)
        self.proc = subprocess.Popen(args, cwd=RUN, env=env,
                                     stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True)
        self.buf = ""
    def wait(self, needle, timeout=70):
        deadline = time.time() + timeout
        while time.time() < deadline and needle not in self.buf:
            if self.proc.poll() is not None: break
            ready, _, _ = select.select([self.proc.stdout], [], [], 0.5)
            if ready:
                chunk = os.read(self.proc.stdout.fileno(), 65536)
                if not chunk: break
                self.buf += chunk.decode("utf-8", "replace")
        return needle in self.buf
    def finish(self):
        self.proc.terminate()
        try: rc = self.proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            self.proc.kill(); rc = self.proc.wait()
        try: self.buf += self.proc.stdout.read() or ""
        except Exception: pass
        return rc
    def lines(self, needle):
        return [ln for ln in self.buf.splitlines() if needle in ln]
def main():
    out_dir = os.path.abspath(sys.argv[1]); os.makedirs(out_dir, exist_ok=True)
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN); return 2
    shutil.rmtree(BASE, ignore_errors=True); os.makedirs(BASE, exist_ok=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb(); sys.path.insert(0, HERE)
    from xtest_shim import make_xtest
    url = "http://127.0.0.1:%d/" % port
    try:
        # 1) Maximum من الواجهة نفسها بالنقر.
        h = Host(display, "maximum", url, state="shields")
        h.wait("SHIELDS_PANEL_DATA", 80); time.sleep(4)
        ok1 = shot(display, os.path.join(out_dir, "shields-panel.png"))
        make_xtest(display).click(1718, 520)  # صف البصمة
        time.sleep(2)
        ok2 = shot(display, os.path.join(out_dir, "shields-fingerprint-expanded.png"))
        make_xtest(display).click(1718, 587)  # Strict
        set_ok = h.wait("fingerprint=1", 30)
        surf1 = h.wait("surface=canvas-data-url", 40)
        surf2 = h.wait("surface=webgl-debug-extension", 20)
        time.sleep(3)
        ok3 = shot(display, os.path.join(out_dir, "shields-maximum.png"))
        make_xtest(display).click(1718, 632)  # التفاصيل
        details = h.wait("details=1", 25); time.sleep(3)
        ok4 = shot(display, os.path.join(out_dir, "shields-maximum-details.png"))
        rc = h.finish()
        open(os.path.join(out_dir, "maximum.log"), "w").write(h.buf)
        print("fp lines:", h.lines("FINGERPRINT"), flush=True)
        print("site set:", h.lines("SHIELDS_SITE_SET"), flush=True)
        check("maximum shots", ok1 and ok2 and ok3 and ok4)
        check("strict chosen from panel (fingerprint=1)", set_ok,
              h.lines("SHIELDS_SITE_SET"))
        check("maximum reporter level", "level=maximum" in h.buf)
        check("canvas-data-url surface counted", surf1)
        check("webgl-debug-extension surface counted", surf2)
        check("details opened", details)
        check("maximum session no crash", rc in (0, -15), rc)
        # 2) PermissionPopup: رفض هذه المرة.
        h = Host(display, "permission", "onyx://newtab", state="permissionpopup")
        seen = h.wait("PERMISSION_PROMPT_SHOWN", 80); time.sleep(3)
        ok1 = shot(display, os.path.join(out_dir, "permission.png"))
        make_xtest(display).click(960, 370)  # Deny once
        answered = h.wait("POPUP_ACTION_DEFERRED", 25); time.sleep(3)
        ok2 = shot(display, os.path.join(out_dir, "permission-after-click.png"))
        rc = h.finish()
        open(os.path.join(out_dir, "permission.log"), "w").write(h.buf)
        print("permission deferred:", h.lines("POPUP_ACTION_DEFERRED"), flush=True)
        check("permission shown+shots", seen and ok1 and ok2)
        check("permission deny deferred", answered and
              "permission id=3" in h.buf, h.lines("POPUP_ACTION_DEFERRED"))
        check("permission session no crash", rc in (0, -15), rc)
        # 3) DownloadsPopup: إغلاق × قبل الإغلاق التلقائي (6ث).
        h = Host(display, "downloads", "onyx://newtab", state="downloadspopup")
        seen = h.wait("DOWNLOAD_PANEL", 80)
        ok1 = shot(display, os.path.join(out_dir, "downloads.png"))
        make_xtest(display).click(1435, 224)  # ×
        closed = h.wait("a=dl-close", 15); time.sleep(2)
        ok2 = shot(display, os.path.join(out_dir, "downloads-after-click.png"))
        rc = h.finish()
        open(os.path.join(out_dir, "downloads.log"), "w").write(h.buf)
        print("downloads actions:", h.lines("CHROME_UI_ACTION"), flush=True)
        check("downloads shown+shots", seen and ok1 and ok2)
        check("downloads closed by click", closed, h.lines("CHROME_UI_ACTION"))
        check("downloads session no crash", rc in (0, -15), rc)
    finally:
        xvfb.terminate(); server.shutdown(); shutil.rmtree(BASE, ignore_errors=True)
    passed = sum(CHECKS)
    print("RESULT %d/%d passed" % (passed, len(CHECKS)))
    return 0 if passed == len(CHECKS) else 1
if __name__ == "__main__":
    sys.exit(main())
