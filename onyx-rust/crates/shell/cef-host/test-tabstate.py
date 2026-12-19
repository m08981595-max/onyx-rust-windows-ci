#!/usr/bin/env python3
"""TABSTATE: حفظ تمرير وسجل تنقل التبويب المعلَّق واستعادته.

سيناريوهات تشغيل حقيقية (Linux/Xvfb/CEF محلي فقط):
1. تعليق ثم استئناف: تنقّل page1→page2→page3 بتمرير
   مختلف، تعليق خمول يدمر المتصفح، استئناف يرجع
   لصفحة 3 بتمريرها، رجوع مضيف لصفحة 2 بتمريرها،
   تقدم مضيف لصفحة 3 بتمريرها. التمرير يُقاس من
   العارض (SCROLL_STATE) لا من سجل المضيف وحده.
2. إعادة تشغيل جلسة: إغلاق نظيف ثم إقلاع استعادة
   بنفس البروفايل يرجع بالسجل والتمرير والرجوع/التقدم.
3. خاصة: تعليق/استئناف/رجوع بذاكرة فقط؛ لا جلسة ولا
   رابط خاص في بروفايل العادية، ومجلدات خاصة تُمحى.
4. حدود: جلسة v2 مصنوعة بسجل >50 وانتهاء 30 يومًا
   وv1 قديمة؛ القصّ/الانتهاء معلنان والتبويب يفتح.

لا محتوى نماذج ولا أسرار في الحالة المحفوظة، ولا
ادعاء توأم/أسرع. البيئة: ONYX_BIN أو ONYX_STAGE7_BIN.
"""
import http.server
import os
import re
import shutil
import subprocess
import threading
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = (os.environ.get("ONYX_BIN") or os.environ.get("ONYX_STAGE7_BIN")
       or os.path.join(RUN, "onyx-stage7"))


def page(name):
    return ("<!doctype html><html><head><meta charset=utf-8>"
            "<title>%s</title></head><body style='margin:0'>"
            "<h1>%s</h1><div style='height:5000px'></div>"
            "<p>end %s</p></body></html>" % (name, name, name)).encode()


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        name = self.path.strip("/").split("?")[0] or "root"
        body = page(name)
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def run_host(display, profile, args, hold, extra_env=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    if extra_env:
        env.update(extra_env)
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800",
         "--profile-dir=" + profile, "--lang=en",
         "--hold-seconds=%d" % hold] + args,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    try:
        out, _ = proc.communicate(timeout=hold + 90)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def scroll_states(out):
    states = []
    for m in re.finditer(r"SCROLL_STATE x=([\d.]+) y=([\d.]+) path=(\S+)",
                         out):
        states.append((float(m.group(2)), m.group(3)))
    return states


def near(states, path, y, tol=60):
    return any(p == path and abs(v - y) <= tol for v, p in states)


def fresh_profile(tag):
    profile = "/tmp/onyx-tabstate-" + tag
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=en\n")
    return profile


def main():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = "http://127.0.0.1:%d" % port
    display = ":%d" % (120 + (os.getpid() % 40))
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    checks = []

    def check(name, ok, detail=""):
        checks.append((name, bool(ok)))
        print("%s %s %s" % ("PASS" if ok else "FAIL", name, detail),
              flush=True)

    try:
        # 1) تعليق ثم استئناف ثم رجوع/تقدم مضيف.
        profile = fresh_profile("suspend")
        actions = [
            "--actions-after=7|scroll|400",
            "--actions-after=10|navigate|" + base + "/page2",
            "--actions-after=17|scroll|600",
            "--actions-after=20|navigate|" + base + "/page3",
            "--actions-after=27|scroll|1200",
            "--actions-after=31|extract-scroll|",
            "--actions-after=34|activate|1",
            # تعليق خمول 3 ثوانٍ يدمر متصفح التبويب 0.
            "--actions-after=46|activate|0",
            "--actions-after=54|extract-scroll|",
            "--actions-after=57|back|",
            "--actions-after=65|extract-scroll|",
            "--actions-after=68|forward|",
            "--actions-after=76|extract-scroll|",
        ]
        code, out = run_host(
            display, profile,
            ["--no-restore", "--tabs=2", "--url=" + base + "/page1",
             "--suspend-idle-seconds=3"] + actions, hold=84)
        states = scroll_states(out)
        print("suspend states:", states, flush=True)
        check("suspend: tab suspended with nav stack",
              "TAB_SUSPENDED" in out and "entries=3" in out)
        check("suspend: browser destroyed on suspend",
              "BROWSER_CLOSED" in out)
        # تسلسل صارم: قبل التعليق، بعد الاستئناف، بعد
        # الرجوع، بعد التقدم — لا مطابقة أي حالة.
        seq = [("/page3", 1200), ("/page3", 1200),
               ("/page2", 600), ("/page3", 1200)]
        check("resume: back to page3 scroll 1200",
              len(states) >= 2 and states[1][1] == "/page3"
              and abs(states[1][0] - 1200) <= 60, str(states))
        check("host back: page2 scroll 600",
              "TABSTATE_HOST_BACK" in out and len(states) >= 3
              and states[2][1] == "/page2"
              and abs(states[2][0] - 600) <= 60, str(states))
        check("host forward: page3 scroll 1200 again",
              "TABSTATE_HOST_FORWARD" in out and len(states) >= 4
              and states[3][1] == "/page3"
              and abs(states[3][0] - 1200) <= 60, str(states))
        session = ""
        try:
            with open(os.path.join(profile, "session.txt")) as f:
                session = f.read()
        except Exception:
            pass
        check("session v2 carries nav entries",
              session.startswith("onyx-session-v2")
              and session.count("\nnave\t") >= 3
              and "/page1" in session and "/page3" in session)
        check("suspend run clean exit",
              code == 0 and "EXIT clean" in out, "code=%s" % code)

        # 2) إعادة تشغيل جلسة بنفس البروفايل.
        profile2 = fresh_profile("restart")
        code_a, out_a = run_host(
            display, profile2,
            ["--no-restore", "--tabs=1", "--url=" + base + "/page1",
             "--actions-after=8|navigate|" + base + "/page2",
             "--actions-after=15|scroll|900",
             "--actions-after=19|extract-scroll|"],
            hold=26)
        code_b, out_b = run_host(
            display, profile2,
            ["--actions-after=10|extract-scroll|",
             "--actions-after=13|back|",
             "--actions-after=21|extract-scroll|",
             "--actions-after=24|forward|",
             "--actions-after=32|extract-scroll|"],
            hold=40)
        states_b = scroll_states(out_b)
        print("restart states:", states_b, flush=True)
        check("restart: session restored with nav state",
              "SESSION_RESTORED" in out_b and "TABSTATE_RESTORED" in out_b)
        check("restart: page2 scroll 900 restored",
              len(states_b) >= 1 and states_b[0][1] == "/page2"
              and abs(states_b[0][0] - 900) <= 60, str(states_b))
        check("restart: host back to page1, forward to page2/900",
              "TABSTATE_HOST_BACK" in out_b
              and "TABSTATE_HOST_FORWARD" in out_b
              and len(states_b) >= 3
              and states_b[1][1] == "/page1"
              and abs(states_b[1][0]) <= 60
              and states_b[2][1] == "/page2"
              and abs(states_b[2][0] - 900) <= 60,
              str(states_b))
        check("restart runs clean exit",
              code_a == 0 and code_b == 0
              and "EXIT clean" in out_a and "EXIT clean" in out_b)

        # 3) خاصة: ذاكرة فقط، لا حالة على قرص عادية.
        profile3 = fresh_profile("private")
        priv_root = "/tmp/onyx-tabstate-privroot"
        shutil.rmtree(priv_root, ignore_errors=True)
        os.makedirs(priv_root)
        os.chmod(priv_root, 0o700)
        code_p, out_p = run_host(
            display, profile3,
            ["--private", "--tabs=2", "--url=" + base + "/secretpage1",
             "--suspend-idle-seconds=3",
             "--actions-after=8|navigate|" + base + "/secretpage2",
             "--actions-after=15|scroll|800",
             "--actions-after=19|activate|1",
             "--actions-after=30|activate|0",
             "--actions-after=38|extract-scroll|",
             "--actions-after=41|back|",
             "--actions-after=49|extract-scroll|"],
            hold=57,
            extra_env={"ONYX_PRIVATE_TMP_ROOT": priv_root})
        states_p = scroll_states(out_p)
        print("private states:", states_p, flush=True)
        leaked = []
        for root, _dirs, files in os.walk(profile3):
            for name in files:
                try:
                    with open(os.path.join(root, name), "rb") as f:
                        if b"secretpage" in f.read():
                            leaked.append(name)
                except Exception:
                    pass
        check("private: suspend/resume/back in memory",
              "TAB_SUSPENDED" in out_p and "TAB_RESUMED" in out_p
              and "TABSTATE_HOST_BACK" in out_p
              and len(states_p) >= 2
              and states_p[0][1] == "/secretpage2"
              and abs(states_p[0][0] - 800) <= 60
              and states_p[1][1] == "/secretpage1"
              and abs(states_p[1][0]) <= 60,
              str(states_p))
        check("private: no nav state in normal profile",
              not leaked
              and not os.path.exists(os.path.join(profile3, "session.txt")),
              str(leaked))
        check("private: temp dirs removed after close",
              os.listdir(priv_root) == [], str(os.listdir(priv_root)))
        check("private run clean exit",
              code_p == 0 and "EXIT clean" in out_p, "code=%s" % code_p)

        # 4) حدود: قصّ >50، انتهاء، وv1 قديمة.
        profile4 = fresh_profile("limits")
        now = int(time.time())
        lines = ["onyx-session-v2\tclean=1\tactive=0",
                 "%s/page3\tpage3\t0\t0\t0\t\t0\t-1" % base,
                 "nav\t0\t59\t%d" % now]
        for k in range(60):
            url = "%s/page3" % base if k == 59 else "%s/p%d" % (base, k)
            lines.append("nave\t0\t%s\tt%d\t0\t%d\t0" % (url, k, k * 10))
        lines.append("%s/page2\tpage2\t0\t0\t0\t\t0\t-1" % base)
        lines.append("nav\t1\t1\t%d" % (now - 31 * 24 * 3600))
        lines.append("nave\t1\t%s/page1\tpage1\t0\t100\t0" % base)
        lines.append("nave\t1\t%s/page2\tpage2\t0\t200\t0" % base)
        with open(os.path.join(profile4, "session.txt"), "w") as f:
            f.write("\n".join(lines) + "\n")
        code_l, out_l = run_host(display, profile4, [], hold=18)
        check("limits: oversized stack trimmed to 50",
              "TABSTATE_SESSION_TRIMMED" in out_l
              and "entries=50" in out_l)
        check("limits: expired nav detail dropped, tab kept",
              "TABSTATE_SESSION_EXPIRED" in out_l
              and "SESSION_RESTORED" in out_l)
        check("limits run clean exit",
              code_l == 0 and "EXIT clean" in out_l, "code=%s" % code_l)

        profile5 = fresh_profile("v1")
        with open(os.path.join(profile5, "session.txt"), "w") as f:
            f.write("onyx-session-v1\tclean=1\tactive=0\n"
                    "%s/page1\tpage1\t0\t0\t0\t\t0\t-1\n" % base)
        code_v, out_v = run_host(display, profile5, [], hold=14)
        check("v1 session still restores",
              "SESSION_RESTORED" in out_v and code_v == 0
              and "EXIT clean" in out_v, "code=%s" % code_v)
        # 5) TABR-01: userinfo وهمي لا يظهر على القرص.
        profile6 = fresh_profile("userinfo")
        with open(os.path.join(profile6, "session.txt"), "w") as f:
            f.write("onyx-session-v1\tclean=1\tactive=0\n"
                    "http://fakeuser:fakepass123@127.0.0.1:%d/page1"
                    "\tpage1\t0\t0\t0\t\t0\t-1\n"
                    "%s/page2\tpage2\t0\t0\t0\t\t0\t-1\n"
                    % (port, base))
        code_u, out_u = run_host(display, profile6, [], hold=16)
        disk = ""
        for name in ("session.txt", "history.txt"):
            try:
                with open(os.path.join(profile6, name)) as f:
                    disk += f.read()
            except Exception:
                pass
        check("userinfo fake credential not on disk",
              "fakepass123" not in disk and "fakeuser" not in disk
              and "/page1" in disk and code_u == 0,
              disk[:300])
        # 6) TABR-05: saved_at مستقبلي و64KiB عند التحميل.
        profile7 = fresh_profile("future")
        long_url = base + "/" + "x" * 2000
        lines = ["onyx-session-v2\tclean=1\tactive=0",
                 "%s\tlong\t0\t0\t0\t\t0\t-1" % long_url,
                 "nav\t0\t49\t%d" % (now + 10 * 365 * 24 * 3600)]
        for k in range(50):
            url = long_url if k == 49 else base + "/p%d-%s" % (k, "y" * 2000)
            lines.append("nave\t0\t%s\tt%d\t0\t0\t0" % (url, k))
        with open(os.path.join(profile7, "session.txt"), "w") as f:
            f.write("\n".join(lines) + "\n")
        code_f, out_f = run_host(display, profile7, [], hold=16)
        check("future saved_at nav detail expired, tab kept",
              "TABSTATE_SESSION_EXPIRED" in out_f
              and "SESSION_RESTORED" in out_f and code_f == 0,
              out_f[-300:].replace("\n", " "))
        profile8 = fresh_profile("bigload")
        lines[2] = "nav\t0\t49\t%d" % now
        with open(os.path.join(profile8, "session.txt"), "w") as f:
            f.write("\n".join(lines) + "\n")
        code_g, out_g = run_host(display, profile8, [], hold=16)
        m = re.search(r"TABSTATE_RESTORED entries=(\d+)", out_g)
        check("64KiB enforced at load (entries trimmed)",
              "TABSTATE_SESSION_TRIMMED" in out_g and m
              and int(m.group(1)) < 50 and code_g == 0,
              "entries=%s" % (m.group(1) if m else None))
    finally:
        xvfb.terminate()
        server.shutdown()
    failed = [n for n, ok in checks if not ok]
    print("TABSTATE %d PASS / %d FAIL" % (len(checks) - len(failed),
                                          len(failed)))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
