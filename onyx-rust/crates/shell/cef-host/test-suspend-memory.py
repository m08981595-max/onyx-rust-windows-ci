#!/usr/bin/env python3
"""HARD-01: تعليق التبويبات يدمر المتصفح ويحرر عملية العرض.

منهج مقترن قابل للتكرار (Linux/Xvfb/CEF محلي فقط):
- جولات مدوَّرة: N تبويبًا ثقيلًا (مصفوفة محتجزة لكل
  تبويب، أصل loopback مختلف لكل تبويب) بلا تعليق، ثم
  نفسها بتعليق الخاملة، أو العكس بالتناوب.
- لا عيّنة قبل LOAD_END للكل، وفي التعليق قبل تعليق
  كل غير النشطة ووصول BROWSER_CLOSED لها قبل أي
  WINDOW_DESTROYED (هذا هو عيب HARD-01 الأصلي: كان
  الإغلاق يصل عند هدم النافذة فقط).
- PSS/عدد عمليات شجرة كاملة من /proc/*/smaps_rollup،
  وسيط 3 عيّنات متباعدة بعد الاستقرار.
- استئناف تبويب معلَّق بالتفعيل وإعادة تحميله، وجلسة
  محفوظة بعلامات تعليق، وخروج نظيف بلا انهيار.
- حماية النموذج/الصوت من التعليق مثبتة في
  test-hardening.py/test-closure.py ولا تُعاد هنا.

لا ادعاء أسرع/أخف جنب Brave؛ أرقام محلية بحملها.
البيئة: ONYX_BIN أو ONYX_STAGE7_BIN، ONYX_SUSPEND_ROUNDS
(افتراضي 2)، ONYX_SUSPEND_TABS (5)، ONYX_SUSPEND_MB (48).
"""
import http.server
import json
import os
import re
import shutil
import statistics
import subprocess
import threading
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = (os.environ.get("ONYX_BIN") or os.environ.get("ONYX_STAGE7_BIN")
       or os.path.join(RUN, "onyx-stage7"))
ROUNDS = int(os.environ.get("ONYX_SUSPEND_ROUNDS", "2"))
TABS = int(os.environ.get("ONYX_SUSPEND_TABS", "5"))
MB = int(os.environ.get("ONYX_SUSPEND_MB", "48"))
RESULTS = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                       "suspend-memory-results.json")

HEAVY = ("<!doctype html><html><head><meta charset=utf-8>"
         "<title>heavy</title></head><body><h1>heavy</h1><script>"
         "window.keep=new Float64Array(%d*1024*1024/8);"
         "for(let i=0;i<window.keep.length;i+=512)window.keep[i]=i;"
         "</script></body></html>" % MB).encode()


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(HEAVY)))
        self.end_headers()
        self.wfile.write(HEAVY)


def tree_memory(root_pid):
    children = {}
    for name in os.listdir("/proc"):
        if not name.isdigit():
            continue
        try:
            with open("/proc/%s/stat" % name, "rb") as f:
                parts = f.read().rsplit(b")", 1)[-1].split()
            children.setdefault(int(parts[1]), []).append(int(name))
        except Exception:
            continue
    stack, pids = [root_pid], []
    parent = {}
    while stack:
        pid = stack.pop()
        pids.append(pid)
        for child in children.get(pid, []):
            parent[child] = pid
            stack.append(child)
    procs = []
    for pid in pids:
        pss = 0
        try:
            with open("/proc/%d/smaps_rollup" % pid) as f:
                for line in f:
                    if line.startswith("Pss:"):
                        pss = int(line.split()[1])
        except Exception:
            continue
        if not pss:
            continue
        # REDS-03/REDSR-05: نوع العملية من cmdline حيث
        # يظهر، والأبوة تميّز ما لا يميّزه cmdline:
        # العارضون المتفرعون من zygote يبقى cmdline لهم
        # zygote وأبوهم zygote، والزايجوت نفسه أبوه
        # المتصفح؛ خدمة الشبكة utility صراحة، و
        # gpu-process عملية رسوم لا عارض تبويب فلا تُحسب
        # عارضًا ثقيلًا (كانت قد تُحمِّر كذبًا)، وجذر
        # الشجرة هو عملية المتصفح نفسها. الاستبعاد
        # تعريف أدق: تأكيدا العارضين (<=1 معلَّقًا و
        # >=TABS بلا تعليق) كما هما بلا تخفيف.
        kind = "browser" if pid == root_pid else "zygote-child"
        try:
            with open("/proc/%d/cmdline" % pid, "rb") as f:
                cmd = f.read().decode("utf-8", "replace")
            m = re.search(r"--type=([a-z-]+)", cmd)
            if m and pid != root_pid:
                kind = m.group(1)
                if kind == "zygote":
                    kind = ("renderer" if parent.get(pid) != root_pid
                            else "zygote")
        except Exception:
            pass
        procs.append((round(pss / 1024, 1), pid, kind))
    procs.sort(reverse=True)
    sizes = [p for p, _, _ in procs]
    return {"pss_mb": round(sum(sizes), 1), "processes": len(procs),
            # عمليات عارض ثقيلة بحجم مصفوفة التبويب
            # تقريبًا، مستبعدًا عملية المتصفح وخدمة
            # الشبكة (utility) اللتين ليستا عارضي
            # تبويبات: على بصمة TABR عبرت الشبكة عتبة
            # 38.4MB بهامش 0.1-0.5MB (38.5-38.9) فحُسبت
            # «عارضًا ثقيلًا» ثالثًا رغم هدم المعلَّقة
            # الأربعة وتحرير 226.9MB. الاستبعاد تعريف
            # أدق لا تخفيف: تأكيد التعليق صار عارضًا
            # ثقيلًا واحدًا على الأكثر (النشط) بدل
            # عمليتين شاملتين المتصفح، وبلا تعليق
            # TABS عارضين ثقيلين بدل TABS-1.
            "heavy_processes": sum(
                1 for p, _, k in procs
                if p >= MB * 0.8
                and k not in ("browser", "utility", "gpu-process",
                              "zygote")),
            "heavy_all_processes": sum(
                1 for p in sizes if p >= MB * 0.8),
            "top_pss_mb": sizes[:8],
            "top_processes": [
                {"pss_mb": p, "pid": pid, "kind": k}
                for p, pid, k in procs[:8]]}


def run_once(display, port, suspend, tag):
    profile = "/tmp/onyx-suspend-memory-" + tag
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=en\n")
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    # تفعيل متأخر لتبويب معلَّق (استئناف) في جولة التعليق
    # فقط؛ توقيت سخي لأن الحمل المشترك يبطئ التحميل.
    activate = ["--activate-after=100:1"] if suspend else []
    hold = 125 if suspend else 75
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800",
         "--profile-dir=" + profile, "--lang=en",
         "--hold-seconds=%d" % hold, "--no-restore",
         "--tabs=%d" % TABS,
         "--url-template=http://127.0.0.{i1}:%d/heavy?i={i}" % port,
         "--suspend-idle-seconds=%d" % (3 if suspend else 99999)]
        + activate,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    t0 = time.time()
    lines = []

    def reader():
        for line in proc.stdout:
            lines.append((round(time.time() - t0, 2), line.rstrip()))

    threading.Thread(target=reader, daemon=True).start()

    def count(text):
        return sum(1 for _, l in lines if text in l)

    # SUSP-03: عدّ دقيق لا substring (TAB_SUSPENDED لا
    # يبتلع TAB_SUSPENDED_UNMEASURED ولا العكس).
    def count_re(pat):
        return sum(1 for _, l in lines if re.search(pat, l))

    def first_at(text):
        for at, l in lines:
            if text in l:
                return at
        return None

    expect_suspended = TABS - 1 if suspend else 0
    deadline = time.time() + 150
    while time.time() < deadline:
        if (count("LOAD_END") >= TABS
                and count_re(r"TAB_SUSPENDED(?:_UNMEASURED)? index=") >= expect_suspended
                and (not suspend
                     or count("BROWSER_CLOSED") >= expect_suspended)):
            break
        if proc.poll() is not None:
            break
        time.sleep(0.5)
    ready_s = round(time.time() - t0, 2)
    # استقرار: 3 عيّنات كل 3 ثوانٍ، الوسيط هو المعتمد.
    samples = []
    for _ in range(3):
        time.sleep(3)
        if proc.poll() is not None:
            break
        samples.append(tree_memory(proc.pid))
    # انتظار الاستئناف والخروج النظيف في جولة التعليق.
    exit_deadline = time.time() + hold + 60
    while proc.poll() is None and time.time() < exit_deadline:
        time.sleep(1)
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except Exception:
            proc.kill()
    session = ""
    try:
        with open(os.path.join(profile, "session.txt")) as f:
            session = f.read()
    except Exception:
        pass
    out = "\n".join(l for _, l in lines)
    result = {
        "tag": tag, "suspend": suspend, "ready_s": ready_s,
        "load_end": count("LOAD_END"),
        "tab_suspended": count_re(r"TAB_SUSPENDED index="),
        "tab_suspended_unmeasured": count_re(
            r"TAB_SUSPENDED_UNMEASURED index="),
        "browser_closed": count("BROWSER_CLOSED"),
        "browser_doclose": count("BROWSER_DOCLOSE"),
        "tab_resumed": count("TAB_RESUMED"),
        "first_suspended_at": first_at("TAB_SUSPENDED"),
        "first_browser_closed_at": first_at("BROWSER_CLOSED"),
        "browser_closed_before_window": sum(
            1 for at, l in lines if "BROWSER_CLOSED" in l and
            (first_at("WINDOW_DESTROYED") is None or
             at < first_at("WINDOW_DESTROYED"))),
        "window_destroyed_at": first_at("WINDOW_DESTROYED"),
        "exit_code": proc.returncode,
        "clean_exit": "EXIT clean" in out,
        "crash_markers": sum(out.count(m) for m in
                             ("SIGSEGV", "SIGABRT", "FATAL")),
        "session_suspended_marks": sum(
            1 for l in session.splitlines()
            if "\t" in l and not l.startswith(("onyx-session", "nav\t",
                                                "nave\t"))
            and len(l.split("\t")) >= 4
            and l.split("\t")[3] == "1"),
        "loadavg1": round(os.getloadavg()[0], 2),
        "samples": samples,
    }
    if samples:
        result["pss_median_mb"] = statistics.median(
            s["pss_mb"] for s in samples)
        result["processes_median"] = statistics.median(
            s["processes"] for s in samples)
        result["heavy_median"] = statistics.median(
            s["heavy_processes"] for s in samples)
    print(json.dumps(result, ensure_ascii=False), flush=True)
    return result


def main():
    server = http.server.ThreadingHTTPServer(("0.0.0.0", 0), Handler)
    port = server.server_address[1]
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (90 + (os.getpid() % 60))
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    runs = []
    try:
        for r in range(ROUNDS):
            # تدوير الترتيب ضد انحراف حمل الجهاز.
            order = [False, True] if r % 2 == 0 else [True, False]
            for suspend in order:
                runs.append(run_once(
                    display, port, suspend,
                    "r%d-%s" % (r, "suspend" if suspend else "plain")))
    finally:
        xvfb.terminate()
        server.shutdown()
    plain = [x for x in runs if not x["suspend"]]
    susp = [x for x in runs if x["suspend"]]
    checks = []

    def check(name, ok, detail=""):
        checks.append({"name": name, "ok": bool(ok), "detail": detail})
        print("%s %s %s" % ("PASS" if ok else "FAIL", name, detail))

    check("all tabs loaded every run",
          all(x["load_end"] >= TABS for x in runs),
          str([x["load_end"] for x in runs]))
    check("inactive tabs suspended every suspend run",
          all(x["tab_suspended"] >= TABS - 1 for x in susp),
          str([x["tab_suspended"] for x in susp]))
    check("suspended browsers closed before window destroyed",
          all(x["browser_closed_before_window"] >= TABS - 1
              and x["first_browser_closed_at"] is not None
              and (x["window_destroyed_at"] is None
                   or x["first_browser_closed_at"]
                   < x["window_destroyed_at"]) for x in susp),
          str([(x["browser_closed"], x["first_browser_closed_at"],
                x["window_destroyed_at"]) for x in susp]))
    check("no tab suspended in plain runs",
          all(x["tab_suspended"] == 0 for x in plain))
    check("suspended tab resumed on activate",
          all(x["tab_resumed"] >= 1 for x in susp),
          str([x["tab_resumed"] for x in susp]))
    check("session keeps suspended marks",
          all(x["session_suspended_marks"] >= 1 for x in susp),
          str([x["session_suspended_marks"] for x in susp]))
    check("clean exit, no crash markers",
          all(x["clean_exit"] and x["crash_markers"] == 0
              and x["exit_code"] == 0 for x in runs),
          str([(x["exit_code"], x["crash_markers"]) for x in runs]))
    if plain and susp and all("pss_median_mb" in x for x in runs):
        plain_pss = statistics.median(x["pss_median_mb"] for x in plain)
        susp_pss = statistics.median(x["pss_median_mb"] for x in susp)
        plain_proc = statistics.median(
            x["processes_median"] for x in plain)
        susp_proc = statistics.median(
            x["processes_median"] for x in susp)
        plain_heavy = statistics.median(x["heavy_median"] for x in plain)
        susp_heavy = statistics.median(x["heavy_median"] for x in susp)
        # عتبة محافظة: نصف مصفوفات المعلَّقة على الأقل
        # (تسمح بعملية عارض احتياطية spare تبقيها Chromium).
        threshold = (TABS - 1) * MB * 0.5
        check("suspend frees measured PSS",
              plain_pss - susp_pss >= threshold,
              "plain=%.1f suspend=%.1f drop=%.1f threshold=%.1f"
              % (plain_pss, susp_pss, plain_pss - susp_pss, threshold))
        check("suspend drops processes",
              susp_proc < plain_proc,
              "plain=%s suspend=%s" % (plain_proc, susp_proc))
        check("heavy renderer processes gone after suspend",
              susp_heavy <= 1 and plain_heavy >= TABS,
              "plain=%s suspend=%s (renderer-only count, "
              "browser/utility/gpu/zygote excluded)" % (plain_heavy, susp_heavy))
    else:
        check("memory samples present", False, "missing samples")
    summary = {"bin": BIN, "tabs": TABS, "mb_per_tab": MB,
               "rounds": ROUNDS, "runs": runs, "checks": checks}
    with open(RESULTS, "w") as f:
        json.dump(summary, f, ensure_ascii=False, indent=1)
    failed = [c for c in checks if not c["ok"]]
    print("SUSPEND_MEMORY %d PASS / %d FAIL -> %s"
          % (len(checks) - len(failed), len(failed), RESULTS))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
