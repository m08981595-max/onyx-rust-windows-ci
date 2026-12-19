#!/usr/bin/env python3
"""قياس محلي مرحلة 6: ذاكرة شجرة عمليات كاملة (PSS) قبل/بعد
تعليق التبويبات، وسيط 3. Linux/Xvfb/حمل مشترك — اتجاه
محلي لا بوابة ولا مقارنة جنب Brave."""
import http.server
import json
import os
import shutil
import statistics
import subprocess
import threading
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.path.join(RUN, "onyx-stage6")
HERE = os.path.dirname(os.path.abspath(__file__))
PORT = 18769
HEAVY = (b"<!doctype html><html><head><meta charset=utf-8><title>heavy</title>"
         b"</head><body><h1>heavy</h1><script>"
         b"window.keep=new Float64Array(8*1024*1024);"
         b"for(let i=0;i<window.keep.length;i+=4096)window.keep[i]=i;"
         b"</script></body></html>")


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(HEAVY)))
        self.end_headers()
        self.wfile.write(HEAVY)


def tree_pss_mb(root_pid):
    # كل أحفاد root_pid من /proc، PSS من smaps_rollup.
    children = {}
    for name in os.listdir("/proc"):
        if not name.isdigit():
            continue
        try:
            with open("/proc/%s/stat" % name, "rb") as f:
                parts = f.read().rsplit(b")", 1)[-1].split()
            ppid = int(parts[1])
        except Exception:
            continue
        children.setdefault(ppid, []).append(int(name))
    stack, pids = [root_pid], []
    while stack:
        pid = stack.pop()
        pids.append(pid)
        stack.extend(children.get(pid, []))
    total_kb = 0
    for pid in pids:
        try:
            with open("/proc/%d/smaps_rollup" % pid) as f:
                for line in f:
                    if line.startswith("Pss:"):
                        total_kb += int(line.split()[1])
                        break
        except Exception:
            pass
    return total_kb / 1024.0, len(pids)


def run_once(display, tabs, suspend_override, tag):
    profile = "/tmp/onyx-stage6-measure-" + tag
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n")
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=profile)
    t0 = time.time()
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800", "--profile-dir=" + profile,
         "--lang=ar", "--hold-seconds=34", "--tabs=%d" % tabs,
         "--url-template=http://127.0.0.1:%d/heavy?i={i}" % PORT,
         "--suspend-idle-seconds=%d" % suspend_override],
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    window_s = load_s = None
    pss_samples = []
    out_lines = []
    # قراءة غير حاجبة بمهلة عبر خيط
    def reader():
        for line in proc.stdout:
            out_lines.append((time.time() - t0, line.rstrip()))
    th = threading.Thread(target=reader, daemon=True)
    th.start()
    while time.time() - t0 < 30:
        time.sleep(0.5)
        for at, line in out_lines:
            if window_s is None and "WINDOW_SHOWN" in line:
                window_s = at
            if load_s is None and "LOAD_END" in line:
                load_s = at
        if time.time() - t0 > 25:
            pss, _ = tree_pss_mb(proc.pid)
            if pss > 0:
                pss_samples.append(pss)
    pss = statistics.median(pss_samples) if pss_samples else 0
    try:
        proc.wait(timeout=40)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    th.join(timeout=5)
    suspended = sum(1 for _, l in out_lines if "TAB_SUSPENDED" in l)
    for at, line in out_lines:
        if load_s is None and "LOAD_END" in line:
            load_s = at
    return {"tabs": tabs, "suspend_override_s": suspend_override,
            "window_shown_s": window_s, "first_load_end_s": load_s,
            "pss_mb_median_sample": round(pss, 1),
            "suspended_count": suspended}


def main():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    display = ":%d" % (70 + os.getpid() % 8)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1)
    results = {}
    try:
        for name, tabs, override in [
                ("1-tab", 1, 9999),
                ("10-tabs-no-suspend", 10, 9999),
                ("10-tabs-suspended", 10, 3)]:
            runs = []
            for i in range(3):
                r = run_once(display, tabs, override, "%s-%d" % (name, i))
                print(name, i, r, flush=True)
                runs.append(r)
            results[name] = {
                "runs": runs,
                "pss_mb_median3": statistics.median(
                    [r["pss_mb_median_sample"] for r in runs]),
                "window_shown_s_median3": statistics.median(
                    [r["window_shown_s"] or 0 for r in runs]),
                "first_load_end_s_median3": statistics.median(
                    [r["first_load_end_s"] or 0 for r in runs]),
            }
    finally:
        xvfb.terminate()
        server.shutdown()
    out = os.path.join(HERE, "measure-stage6-results.json")
    with open(out, "w") as f:
        json.dump(results, f, indent=1)
    print(json.dumps(results, indent=1))


if __name__ == "__main__":
    main()
