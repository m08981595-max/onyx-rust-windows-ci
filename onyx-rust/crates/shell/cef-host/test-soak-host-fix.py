#!/usr/bin/env python3
"""اختبار مستهدف لإصلاحات مضيف SOAK ‏(H1-H4) محليًا CEF/Xvfb.

- H2/TEAM11: تبويب عارضه محجوب بـXHR متزامن لا يرد على
  قياس الحالة لا يُعلَّق أبدًا (أُلغي مخرج «غير مقاس»:
  كان يعلّق نموذجًا/صوتًا لم يُقَس قط تحت الحمل)؛
  العادي المقاس يُعلَّق، والمحجوب يبقى حيًا للتفعيل.
  ثمن معلن: ذاكرة المحجوب محتجزة حتى يرد أو يُغلق.
- H3: تبويب يتنقل كل 700ms لا يُعلَّق وسط تنقّله رغم
  عتبة خمول 8 ثوانٍ (الخمول من بدء التنقّل لا انتهائه).
- H4: سجل COALESCED_UI يثبت طلبات أكثر من دفعات.
- H2/H5: تبويب بتنزيل بطيء جارٍ لا يُعلَّق حتى يكتمل
  التنزيل (TAB_SUSPEND_SKIPPED_DOWNLOAD ثم DOWNLOAD_DONE).
- H1: نافذة خاصة تُفتح وتُغلق داخل العملية نفسها بينما
  العادية حية؛ لا انهيار وخروج نظيف (مهام دورية محروسة
  بالإغلاق، لا استطلاع نافذة مدمرة).
خادم loopback محلي فقط، لا جهاز عبد الله ولا نشر.
"""
import http.server
import os
import select
import shutil
import subprocess
import threading
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_SOAK_HOST_BIN",
                     os.path.join(RUN, "onyx-soak-host-fix"))
BASE = os.path.expanduser("~/.cache/onyx-soak-host-fix/test-%d" % os.getpid())
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok)))
    print(("PASS " if ok else "FAIL ") + name +
          (" " + detail if detail else ""), flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        path = self.path.split("?")[0]
        if path == "/file":
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Disposition",
                             "attachment; filename=slow.bin")
            self.send_header("Content-Length", str(30 * 10240))
            self.end_headers()
            for i in range(30):
                self.wfile.write(b"x" * 10240)
                self.wfile.flush()
                # توقف 15ث بلا تقدم: يتجاوز خمول التبويب
                # عتبة 8ث فيُحاول التعليق ويُرفض بالحارس.
                time.sleep(15 if i == 9 else 0.7)
            return
        elif path == "/dlpage":
            body = (b"<html><head><title>dl</title></head><body>dl"
                    b"<script>setTimeout(function(){var f=document"
                    b".createElement('iframe');f.src='/file';"
                    b"document.body.appendChild(f)},1000);</script>"
                    b"</body></html>")
        elif path == "/slow":
            time.sleep(120)
            body = b"slow"
        elif path == "/blocked":
            body = (b"<html><head><title>blocked</title></head><body>"
                    b"<script>var x=new XMLHttpRequest();"
                    b"x.open('GET','/slow',false);x.send();</script>"
                    b"blocked</body></html>")
        elif path == "/nav":
            body = (b"<html><head><title>nav</title></head><body>nav"
                    b"<script>var n=parseInt(new URLSearchParams("
                    b"location.search).get('n')||'0');"
                    b"setTimeout(function(){location.replace("
                    b"'/nav?n='+(n+1))},700);</script></body></html>")
        else:
            body = (b"<html><head><title>plain</title></head>"
                    b"<body>plain</body></html>")
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


class Launch:
    def __init__(self, display, profile, args, hold=75):
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display,
                   ONYX_PROFILE_DIR=profile,
                   TMPDIR=os.path.join(BASE, "tmp"))
        os.makedirs(env["TMPDIR"], exist_ok=True)
        full = [BIN, "--width=1280", "--height=800", "--lang=en",
                "--profile-dir=" + profile,
                "--hold-seconds=%d" % hold] + args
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
            if self.proc.poll() is not None:
                break
        return all(n in self.buf for n in needles)

    def finish(self, timeout=90):
        try:
            out, _ = self.proc.communicate(timeout=timeout)
            self.buf += out or ""
            return self.proc.returncode
        except subprocess.TimeoutExpired:
            self.proc.kill()
            out, _ = self.proc.communicate()
            self.buf += out or ""
            return "timeout"


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE)
    server = http.server.ThreadingHTTPServer(("0.0.0.0", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = None
    xvfb = None
    for cand in range(210, 240):
        d = ":%d" % cand
        if os.path.exists("/tmp/.X11-unix/X%d" % cand):
            continue
        xvfb = subprocess.Popen(["Xvfb", d, "-screen", "0", "1280x800x24"],
                                stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if xvfb.poll() is None:
            display = d
            break
    if not display:
        print("FAIL no free Xvfb display")
        return 2
    try:
        # --- H2/H3/H4: جلسة مزروعة بأربعة تبويبات ---
        profile = os.path.join(BASE, "p1")
        os.makedirs(profile)
        with open(os.path.join(profile, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=en\n")
        # أصل loopback مستقل لكل تبويب حتى لا تتشارك
        # عملية عارض واحدة فيحجب المحجوبُ البقية (SOAK-03).
        tabs = [(1, "/plain?active=1"), (2, "/blocked"),
                (3, "/nav?n=0"), (4, "/plain?idle=1")]
        with open(os.path.join(profile, "session.txt"), "w") as f:
            f.write("onyx-session-v2\tclean=1\tactive=0\n")
            for host, t in tabs:
                f.write("http://127.0.0.%d:%d%s\tt\t0\t0\t0\t\t0\t-1\n"
                        % (host, port, t))
        app = Launch(display, profile,
                     ["--suspend-idle-seconds=8",
                      "--activate-after=58:1"], hold=72)
        # انتظر تعليق العادي المقاس، ثم كامل الاحتجاز
        # (72ث > مخرج غير المقاس السابق 45+15) قبل الحكم
        # أن المحجوب لم يُعلَّق.
        ok_plain = app.wait_for("TAB_SUSPENDED index=", timeout=65)
        check("H2 measured idle tab suspended", ok_plain,
              "" if ok_plain else app.buf[-800:])
        # لا تنهِ قبل التفعيل عند 58ث والاحتجاز 72ث:
        # انتظار UNMEASURED السابق كان يغطي المدة ضمنيًا،
        # وبدونه قُتل المضيف عند ~51ث قبل ACTIVATE/COALESCED.
        app.wait_for("ACTIVATE_TAB_TEST", timeout=80)
        code = app.finish(timeout=60)
        out = app.buf
        with open(os.path.join(BASE, "app1.log"), "w") as f:
            f.write(out)
        suspended_lines = [l for l in out.splitlines()
                           if "TAB_SUSPENDED" in l]
        check("H2 unmeasured blocked tab never suspended",
              "TAB_SUSPENDED_UNMEASURED" not in out and
              not any("/blocked" in l for l in suspended_lines),
              str(suspended_lines))
        check("H2 blocked tab still activatable (not resumed)",
              "ACTIVATE_TAB_TEST" in out and
              not any("/blocked" in l for l in out.splitlines()
                      if "TAB_RESUMED" in l),
              out[-400:].replace("\n", " "))
        suspended = [l for l in out.splitlines() if "TAB_SUSPENDED" in l]
        check("H3 navigating tab never suspended",
              not any("/nav" in l for l in suspended), str(suspended))
        check("measured idle tab suspended normally",
              any("measured_age_ms=" in l for l in suspended),
              str(suspended))
        coal = [l for l in out.splitlines() if "COALESCED_UI" in l]
        req = flush = 0
        if coal:
            for part in coal[-1].replace("COALESCED_UI", "").split():
                if part.startswith("requests="):
                    req = int(part.split("=")[1])
                if part.startswith("flushes="):
                    flush = int(part.split("=")[1])
        check("H4 coalesced requests exceed flushes",
              req > flush > 0, "requests=%d flushes=%d" % (req, flush))
        check("clean exit no crash markers",
              code == 0 and "SIGSEGV" not in out and "FATAL" not in out,
              "code=%s" % code)

        # --- H1: نافذتان في عملية واحدة ---
        profile2 = os.path.join(BASE, "p2")
        os.makedirs(profile2)
        with open(os.path.join(profile2, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=en\n")
        app2 = Launch(display, profile2,
                      ["--no-restore", "--tabs=3",
                       "--url=http://127.0.0.1:%d/plain" % port,
                       "--actions-after=3|once-new-private-window|",
                       "--actions-after=9|once-close-window|"], hold=22)
        ok_priv = app2.wait_for("PRIVATE_WINDOW", timeout=25)
        check("H1 private window opened in-process", ok_priv,
              "" if ok_priv else app2.buf[-600:])
        ok_destroyed = app2.wait_for("WINDOW_DESTROYED open=1", timeout=25)
        check("H1 one window destroyed while other lives", ok_destroyed,
              "" if ok_destroyed else app2.buf[-600:])
        time.sleep(6)  # دورات استطلاع/مؤقّتات بعد التدمير
        alive = app2.proc.poll() is None
        check("H1 process alive after destroyed window polls", alive)
        code2 = app2.finish(timeout=45)
        with open(os.path.join(BASE, "app2.log"), "w") as f:
            f.write(app2.buf)
        check("H1 clean exit both windows",
              code2 == 0 and app2.buf.count("WINDOW_DESTROYED") >= 2 and
              "SIGSEGV" not in app2.buf and "FATAL" not in app2.buf,
              "code=%s destroyed=%d" % (code2,
                                        app2.buf.count("WINDOW_DESTROYED")))
        # --- H2/H5: تنزيل بطيء يحرس تبويبه من التعليق ---
        profile3 = os.path.join(BASE, "p3")
        os.makedirs(profile3)
        with open(os.path.join(profile3, "profile.txt"), "w") as f:
            f.write("version=1\nlanguage=en\n")
        with open(os.path.join(profile3, "session.txt"), "w") as f:
            f.write("onyx-session-v2\tclean=1\tactive=0\n")
            f.write("http://127.0.0.1:%d/plain?active=1\tt\t0\t0\t0\t\t0\t-1\n"
                    % port)
            f.write("http://127.0.0.2:%d/dlpage\tt\t0\t0\t0\t\t0\t-1\n"
                    % port)
        app3 = Launch(display, profile3,
                      ["--suspend-idle-seconds=8"], hold=60)
        ok_dl = app3.wait_for("DOWNLOAD_DONE complete", timeout=75)
        check("download tab: slow download completes", ok_dl,
              "" if ok_dl else app3.buf[-800:])
        code3 = app3.finish(timeout=40)
        with open(os.path.join(BASE, "app3.log"), "w") as f:
            f.write(app3.buf)
        out3 = app3.buf
        check("download tab: suspend skipped while downloading",
              "TAB_SUSPEND_SKIPPED_DOWNLOAD" in out3)
        done_at = out3.find("DOWNLOAD_DONE complete")
        susp_dl = [l for l in out3[:done_at].splitlines()
                   if "TAB_SUSPENDED" in l and "/dlpage" in l] \
            if done_at >= 0 else ["missing"]
        check("download tab: not suspended before completion",
              not susp_dl, str(susp_dl))
        check("download tab: clean exit",
              code3 == 0 and "SIGSEGV" not in out3 and
              "FATAL" not in out3, "code=%s" % code3)
    finally:
        server.shutdown()
        if xvfb:
            xvfb.terminate()
    failed = [n for n, ok in RESULTS if not ok]
    print("RESULT %d PASS / %d FAIL" % (len(RESULTS) - len(failed),
                                        len(failed)))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
