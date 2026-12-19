#!/usr/bin/env python3
"""TEAM16-CEF-FFI إثبات حي محلي في stage7 (Linux/CEF/Xvfb).

يغطي تركيب FFI بحث/Talk/حساب بالمضيف الحي من النماذج/
البوابات الحالية:
1) إقلاع افتراضي: تهيئة بحث أول تشغيل ببلد اللغة مرة
   واحدة، ودجت Talk ظاهر على NTP، صفحتا onyx://talk
   وonyx://account بقراريهما المسجلين، وبحث محلي بلا
   أي طلب يصل خادمًا محليًا.
2) وجهة بحث محلية + تفعيل بلا موافقة: لا إرسال؛
   وبموافقة صريحة: طلب واحد لخدمتنا المحلية وحدها،
   والاستعلام لا يظهر في سجل المضيف.
3) سياسة Talk تعطّل الودجت، وميزة حساب مفتوحة مع
   تنقّل علوي لصفحة الحساب يمر ببوابته (إلغاء رابط
   الصفحة غير العلوي مثبت بوحدة Rust ومسار المضيف،
   لا بنقر حي هنا).
لا جهاز ولا تثبيت ولا Windows ولا نشر خدمة ولا ادعاء
توأم Brave؛ الخادم المحلي هنا وجهة اختبار صريحة فقط.
"""
import http.server
import os
import shutil
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team16"))
BASE = os.path.expanduser("~/.cache/onyx-team16-cef-ffi-%d" % os.getpid())
HITS = []
LOCK = threading.Lock()
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        with LOCK:
            HITS.append(self.path)
        body = b"<!doctype html><title>onyx search local</title>results"
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def hits():
    with LOCK:
        return list(HITS)


def clear():
    with LOCK:
        HITS.clear()


def start_xvfb(width=1280, height=800):
    for n in range(700 + os.getpid() % 150, 1000):
        disp = ":%d" % n
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", disp, "-screen", "0", "%dx%dx24" % (width, height)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            return disp, p
    raise RuntimeError("no Xvfb")


def profile_dir(name, stage7=None):
    path = os.path.join(BASE, name)
    os.makedirs(path, exist_ok=True)
    if stage7 is not None:
        with open(os.path.join(path, "stage7.txt"), "w") as f:
            f.write(stage7)
    return path


def run_host(display, args, hold=12, extra_env=None):
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    if extra_env:
        env.update(extra_env)
    proc = subprocess.Popen([BIN] + args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    try:
        out, _ = proc.communicate(timeout=hold + 90)
    except subprocess.TimeoutExpired:
        proc.kill()
        out, _ = proc.communicate()
    return proc.returncode, out


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(BASE)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display, xvfb = start_xvfb()
    try:
        # 1) افتراضي: أول تشغيل DE + ودجت Talk + صفحتا
        # talk/account + بحث محلي بلا إرسال.
        prof = profile_dir("profile1")
        clear()
        rc, out = run_host(display, [
            "--profile-dir=" + prof, "--no-restore",
            "--url=onyx://talk",
            "--navigate-after=6|onyx://account",
            "--hold-seconds=12"], hold=12,
            extra_env={"LC_ALL": "de_DE.UTF-8", "LANG": "de_DE.UTF-8"})
        print("run1 log:", [ln for ln in out.splitlines() if any(
            k in ln for k in ("CEF_SERVICE", "TALK_NTP", "SEARCH_FIRST"))])
        check("run1 exit 0", rc == 0, rc)
        check("search first-run prepared DE by-default",
              "SEARCH_FIRST_RUN country=DE code=1" in out, out[-1500:])
        check("talk page decision surface-visible",
              "CEF_SERVICE talk-decide action=surface-visible" in out,
              out[-1500:])
        check("account page decision feature-disabled",
              "CEF_SERVICE account-decide action=page" in out and
              "reason=feature-disabled" in out, out[-1500:])
        check("no request reached local server by default",
              hits() == [], hits())

        # إعادة إقلاع البروفايل نفسه: لا إعادة تهيئة.
        rc, out = run_host(display, [
            "--profile-dir=" + prof, "--no-restore",
            "--url=onyx://newtab", "--hold-seconds=8"], hold=8,
            extra_env={"LC_ALL": "eg_EG.UTF-8", "LANG": "eg_EG.UTF-8"})
        check("run1b exit 0", rc == 0, rc)
        check("search first-run not repeated",
              "SEARCH_FIRST_RUN country=EG code=-1" in out, out[-1500:])
        check("talk NTP widget visible by default",
              "TALK_NTP_WIDGET visible=1" in out, out[-1500:])

        # 2) بحث: وجهة محلية + تفعيل بلا موافقة = لا
        # إرسال؛ بموافقة = طلب واحد لخدمتنا وحدها.
        endpoint = "http://127.0.0.1:%d" % port
        prof2 = profile_dir("profile2", stage7=(
            "service_search_endpoint=%s\n"
            "service_search_enabled=1\n" % endpoint))
        clear()
        rc, out = run_host(display, [
            "--profile-dir=" + prof2, "--no-restore",
            "--url=onyx://search?q=hello+world",
            "--hold-seconds=10"], hold=10)
        print("run2 log:", [ln for ln in out.splitlines()
                            if "CEF_SERVICE" in ln])
        check("run2 exit 0", rc == 0, rc)
        check("search without consent sends nothing",
              hits() == [] and "action=remote" not in out,
              (hits(), out[-1200:]))

        prof3 = profile_dir("profile3", stage7=(
            "service_search_endpoint=%s\n"
            "service_search_enabled=1\n"
            "service_search_consent=1\n" % endpoint))
        clear()
        rc, out = run_host(display, [
            "--profile-dir=" + prof3, "--no-restore",
            "--url=onyx://search?q=hello+world",
            "--hold-seconds=10"], hold=10)
        print("run3 log:", [ln for ln in out.splitlines()
                            if "CEF_SERVICE" in ln], "hits:", hits())
        check("run3 exit 0", rc == 0, rc)
        # طلب البحث مرة واحدة؛ ما عداه favicon المتصفح
        # من الوجهة نفسها بعد التنقّل إليها.
        check("search with consent reaches own local endpoint once",
              hits().count("/search?q=hello+world") == 1 and
              all(h == "/search?q=hello+world" or h == "/favicon.ico"
                  for h in hits()), hits())
        check("search decision remote logged without query",
              "CEF_SERVICE search-decide action=remote" in out and
              "hello" not in out, out[-1500:])

        # 3) سياسة Talk + بوابة رابط حساب بميزة مفتوحة.
        prof4 = profile_dir("profile4", stage7=(
            "brave.talk.disabled_by_policy=1\n"
            "feature.BraveAccount=1\n"))
        rc, out = run_host(display, [
            "--profile-dir=" + prof4, "--no-restore",
            "--url=onyx://newtab",
            "--navigate-after=6|onyx://services?service=account",
            "--hold-seconds=12"], hold=12)
        print("run4 log:", [ln for ln in out.splitlines() if any(
            k in ln for k in ("CEF_SERVICE", "TALK_NTP", "ACCOUNT_PAGE"))])
        check("run4 exit 0", rc == 0, rc)
        check("talk policy hides NTP widget",
              "TALK_NTP_WIDGET visible=0" in out, out[-1500:])

        # تنقّل علوي لصفحة الحساب بميزة مفتوحة يمر.
        rc, out = run_host(display, [
            "--profile-dir=" + prof4, "--no-restore",
            "--url=onyx://account", "--hold-seconds=8"], hold=8)
        check("run5 exit 0", rc == 0, rc)
        check("account top-level proceed with feature on",
              "CEF_SERVICE account-decide action=page" in out and
              "reason=feature-enabled-for-profile" in out, out[-1500:])
    finally:
        xvfb.terminate()
        server.shutdown()
    print("TEAM16-CEF-FFI %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
