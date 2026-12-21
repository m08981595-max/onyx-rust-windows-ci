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
- CORE-GAPS: لوحة التنزيلات تُفتح فعليًا (فعل اختبار
  بنفس مسار زر التولبار) في كل جولة، وهوية chrome-aux
  (AUX_RENDERER pid+start) تُطابق /proc وتُستبعد من
  الثقيل بهويتها وحدها؛ مجهول يبقى محسوبًا ويُحمِّر.
- حماية النموذج/الصوت من التعليق مثبتة في
  test-hardening.py/test-closure.py ولا تُعاد هنا.
- SUSPENDMEM: عارض الكروم HTML يُميَّز بهوية موثوقة لا
  بحجمه: المضيف يزرع نوع المتصفح في extra_info عند
  الإنشاء، وكود العارض الأصلي يبلّغ pid+زمن بدئه،
  والمضيف لا يقبل هوية كروم إلا من متصفح الكروم نفسه
  (CHROME_RENDERER) وهوية تبويب إلا عبر عميل التبويبات
  (TAB_RENDERER). المجس يطابق (pid,start) مع /proc حرفيًا،
  ويشترط: هوية كروم واحدة حاضرة في كل عيّنة ومنفصلة عن
  كل هويات التبويبات، وهويات المعلَّقة غائبة من الشجرة
  في كل عيّنة، والثقيل الباقي بعد التعليق هو عارض
  التبويب النشط وحده بالهوية، وبلا تعليق التبويبات
  الخمسة كلها بالهوية. عتبة الثقيل (MB*0.8) وتأكيد
  <=1/>=TABS كما هما بلا تخفيف؛ PSS الكلي يشمل عارض
  الكروم كما كان ويُطبع PSS الكروم وحده للشفافية.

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


def tree_memory(root_pid, chrome_ids=(), tab_ids=None,
                suspended_browsers=(), aux_ids=()):
    tab_ids = tab_ids or {}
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
    starts = {}
    for pid in pids:
        try:
            with open("/proc/%d/stat" % pid, "rb") as f:
                parts = f.read().rsplit(b")", 1)[-1].split()
            starts[pid] = int(parts[19])  # starttime حقل 22
        except Exception:
            starts[pid] = -1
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
        ident = (pid, starts[pid])
        tab_browsers = sorted(b for b, ids in tab_ids.items()
                              if ident in ids)
        if ident in set(aux_ids):
            kind = "chrome-aux-renderer"
        elif ident in set(chrome_ids):
            kind = "chrome-renderer"
        elif tab_browsers:
            kind = "tab-renderer"
        procs.append((round(pss / 1024, 1), pid, kind,
                      starts[pid], tab_browsers))
    procs.sort(reverse=True)
    sizes = [p for p, _, _, _, _ in procs]
    chrome_set = set(chrome_ids)
    aux_set = set(aux_ids)
    present = {(pid, st) for _, pid, _, st, _ in procs}
    heavy = [(p, pid, k, st, tb) for p, pid, k, st, tb in procs
             if p >= MB * 0.8]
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
            # SUSPENDMEM: الثقيل المحسوب يستبعد هوية كروم
            # مثبتة (pid+start) وحدها فوق الاستبعادات
            # النوعية السابقة؛ أي ثقيل مجهول الهوية يبقى
            # محسوبًا فيُحمِّر (فشل مغلق).
            "heavy_processes": sum(
                1 for p, pid, k, st, _ in procs
                if p >= MB * 0.8
                and (pid, st) not in chrome_set
                and (pid, st) not in aux_set
                and k not in ("browser", "utility", "gpu-process",
                              "zygote")),
            "heavy_all_processes": sum(
                1 for p in sizes if p >= MB * 0.8),
            "chrome_processes": sum(
                1 for _, pid, _, st, _ in procs
                if (pid, st) in chrome_set),
            "chrome_pss_mb": round(sum(
                p for p, pid, _, st, _ in procs
                if (pid, st) in chrome_set), 1),
            "aux_processes": sum(
                1 for _, pid, _, st, _ in procs
                if (pid, st) in aux_set),
            "aux_pss_mb": round(sum(
                p for p, pid, _, st, _ in procs
                if (pid, st) in aux_set), 1),
            "aux_heavy": sum(
                1 for p, pid, k, st, _ in heavy
                if (pid, st) in aux_set),
            "chrome_heavy": sum(
                1 for p, pid, _, st, _ in heavy
                if (pid, st) in chrome_set),
            "heavy_tab_browsers": sorted({
                b for _, _, _, _, tb in heavy for b in tb}),
            "heavy_unknown_processes": sum(
                1 for p, pid, k, st, tb in heavy
                if (pid, st) not in chrome_set
                and (pid, st) not in aux_set and not tb
                and k not in ("browser", "utility", "gpu-process",
                              "zygote")),
            "suspended_identities_present": sum(
                1 for b in suspended_browsers
                for ident in tab_ids.get(b, ()) if ident in present),
            "top_pss_mb": sizes[:8],
            "top_processes": [
                {"pss_mb": p, "pid": pid, "kind": k, "start": st,
                 "tab_browsers": tb}
                for p, pid, k, st, tb in procs[:8]]}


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
    # CORE-GAPS: فتح لوحة التنزيلات دوريًا (تُغلق ذاتيًا
    # بعد ~6ث) حتى تقع العيّنات وهي مفتوحة فعلًا؛ الفعل
    # لا يفتح إن كانت مفتوحة فلا تبديل إغلاق.
    panel = ["--actions-after=%d|downloads-panel|" % t
             for t in range(14, 110, 8)]
    hold = 125 if suspend else 75
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800",
         "--profile-dir=" + profile, "--lang=en",
         "--hold-seconds=%d" % hold, "--no-restore",
         "--tabs=%d" % TABS,
         "--url-template=http://127.0.0.{i1}:%d/heavy?i={i}" % port,
         "--suspend-idle-seconds=%d" % (3 if suspend else 99999)]
        + activate + panel,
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

    def identities():
        # SUSPENDMEM: هويات من سجل المضيف وحده حتى الآن.
        chrome, tabs, chrome_browser = set(), {}, None
        aux = set()  # SUSPMR-04: لوحة تنزيلات بهوية مثبتة
        suspended_browsers, active_browser = [], None
        for _, l in list(lines):
            m = re.search(r"CHROME_UI embedded=.* browser=(\d+)", l)
            if m:
                chrome_browser = int(m.group(1))
            m = re.search(r"CHROME_RENDERER pid=(\d+) start=(-?\d+)"
                          r" browser=(\d+)", l)
            if m:
                chrome.add((int(m.group(1)), int(m.group(2))))
                if chrome_browser is None:
                    chrome_browser = int(m.group(3))
                elif chrome_browser != int(m.group(3)):
                    chrome.add((-1, -1))  # تعارض: يُفشل فحص الوحدة
            m = re.search(r"AUX_RENDERER pid=(\d+) start=(-?\d+)"
                          r" browser=(\d+)", l)
            if m:
                aux.add((int(m.group(1)), int(m.group(2))))
            m = re.search(r"TAB_RENDERER pid=(\d+) start=(-?\d+)"
                          r" browser=(\d+)", l)
            if m:
                tabs.setdefault(int(m.group(3)), set()).add(
                    (int(m.group(1)), int(m.group(2))))
            m = re.search(r"TAB_SUSPENDED index=\d+ browser=(\d+)", l)
            if m:
                suspended_browsers.append(int(m.group(1)))
            m = re.search(r"LOAD_END tab=0 browser=(\d+)", l)
            if m:
                active_browser = int(m.group(1))
        return chrome, tabs, chrome_browser, suspended_browsers, \
            active_browser, aux

    expect_suspended = TABS - 1 if suspend else 0
    deadline = time.time() + 150
    while time.time() < deadline:
        chrome_ids, tab_ids, _, _, _, _ = identities()
        if (count("LOAD_END") >= TABS
                and count_re(r"TAB_SUSPENDED(?:_UNMEASURED)? index=") >= expect_suspended
                and (not suspend
                     or count("BROWSER_CLOSED") >= expect_suspended)
                and len(chrome_ids) == 1
                and len(tab_ids) >= TABS):
            break
        if proc.poll() is not None:
            break
        time.sleep(0.5)
    ready_s = round(time.time() - t0, 2)
    # CORE-GAPS: انتظر هوية aux حية (لوحة مفتوحة فعلًا)
    # قبل العيّنات، بمهلة صريحة؛ غيابها يُحمِّر الفحص.
    # لا تكفي هوية aux تاريخية: قد تكون اللوحة أُغلقت
    # وعملية العرض انتهت قبل العيّنات. انتظر هوية جديدة
    # بعد الجاهزية، ثم عيّن فورًا داخل عمر اللوحة (~6ث)؛
    # غياب هوية جديدة خلال المهلة يُحمِّر الفحص كما هو.
    aux_baseline = set(identities()[5])
    aux_deadline = time.time() + 40
    while time.time() < aux_deadline and proc.poll() is None:
        if identities()[5] - aux_baseline:
            break
        time.sleep(0.2)
    aux_ready_s = round(time.time() - t0, 2)
    # استقرار: 3 عيّنات متقاربة بعد فتح جديد مباشرة،
    # والوسيط هو المعتمد؛ لا تخفيف لشرط حضور aux في كل عيّنة.
    samples = []
    for sample_index in range(3):
        time.sleep(0.3 if sample_index == 0 else 0.8)
        if proc.poll() is not None:
            break
        chrome_ids, tab_ids, _, susp_b, _, aux_ids = identities()
        samples.append(tree_memory(proc.pid, chrome_ids, tab_ids,
                                   susp_b, aux_ids))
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
        "aux_ready_s": aux_ready_s,
        "download_panel_open": count("DOWNLOAD_PANEL open"),
        "samples": samples,
        "chrome_renderer_reports": count_re(r"CHROME_RENDERER pid="),
        "chrome_renderer_rejected": count("CHROME_RENDERER_REJECTED"),
        "renderer_identity_rejected": count(
            "RENDERER_IDENTITY_REJECTED"),
        "rejected_lines": [l for l in out.splitlines()
                           if "REJECTED" in l][:10],
    }
    chrome_ids, tab_ids, chrome_browser, susp_b, active_b, \
        aux_ids = identities()
    result["aux_identities"] = sorted(map(list, aux_ids))
    result["chrome_identities"] = sorted(map(list, chrome_ids))
    result["chrome_browser"] = chrome_browser
    result["tab_identities"] = {
        str(b): sorted(map(list, ids)) for b, ids in tab_ids.items()}
    result["suspended_browsers"] = susp_b
    result["active_browser"] = active_b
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
              "browser/utility/gpu/zygote/chrome-identity excluded)"
              % (plain_heavy, susp_heavy))
        # SUSPENDMEM: إثبات أن الباقي ليس تبويبًا معلقًا
        # بالهوية لا بالحجم: كروم واحد حاضر كل عيّنة
        # ومنفصل عن التبويبات، والمعلَّقة غائبة كل عيّنة،
        # والثقيل التبويبي هو النشط وحده (تعليق) أو
        # الخمسة كلهم (بلا تعليق)، وصفر ثقيل مجهول.
        def chrome_ok(x):
            chrome = {tuple(i) for i in x["chrome_identities"]}
            tabs = {tuple(i) for ids in x["tab_identities"].values()
                    for i in ids}
            return (len(chrome) == 1 and not (chrome & tabs)
                    and x["chrome_renderer_rejected"] == 0
                    and x["renderer_identity_rejected"] == 0
                    and all(s["chrome_processes"] == 1
                            for s in x["samples"]))
        check("chrome renderer identity proven every run",
              all(chrome_ok(x) for x in runs),
              str([(x["chrome_identities"], x["chrome_browser"],
                    [s["chrome_pss_mb"] for s in x["samples"]],
                    [s["chrome_heavy"] for s in x["samples"]])
                   for x in runs]))
        def aux_ok(x):
            aux = {tuple(i) for i in x["aux_identities"]}
            chrome = {tuple(i) for i in x["chrome_identities"]}
            tabs = {tuple(i) for ids in x["tab_identities"].values()
                    for i in ids}
            return (len(aux) >= x["download_panel_open"] >= 1
                    and not (aux & chrome)
                    and not (aux & tabs)
                    and x["chrome_renderer_rejected"] == 0
                    and x["renderer_identity_rejected"] == 0
                    and all(s["aux_processes"] >= 1
                            for s in x["samples"]))
        check("chrome-aux downloads panel identity live every run",
              all(aux_ok(x) for x in runs),
              str([(x["aux_identities"], x["download_panel_open"],
                    [s["aux_pss_mb"] for s in x["samples"]],
                    [s["aux_processes"] for s in x["samples"]])
                   for x in runs]))
        check("suspended tab renderer identities absent",
              all(s["suspended_identities_present"] == 0
                  for x in susp for s in x["samples"])
              and all(len(x["suspended_browsers"]) >= TABS - 1
                      for x in susp),
              str([(x["suspended_browsers"],
                    [s["suspended_identities_present"]
                     for s in x["samples"]]) for x in susp]))
        check("remaining heavy renderer is active tab only",
              all(s["heavy_tab_browsers"] == [x["active_browser"]]
                  and s["heavy_unknown_processes"] == 0
                  for x in susp for s in x["samples"])
              and all(len(s["heavy_tab_browsers"]) >= TABS
                      and s["heavy_unknown_processes"] == 0
                      for x in plain for s in x["samples"]),
              str([(x["tag"], x["active_browser"],
                    [s["heavy_tab_browsers"] for s in x["samples"]],
                    [s["heavy_unknown_processes"]
                     for s in x["samples"]]) for x in runs]))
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
