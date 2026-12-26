#!/usr/bin/env python3
"""COLD-START Windows CI harness (GitHub runner only, local page).

Same definitions/metrics as the Linux cold_harness.py:
  fresh    first launch, brand-new profile dir
  seeded   profile pre-created by host --seed-profile (install-time,
           no window), then first user launch
  warm     existing profile, immediate relaunch
Metrics from process spawn t0: first visible window (EnumWindows
title poll), first page request, first paint (double rAF), ready
(load + rAF + focus beacon). Median of reps. OS file-cache state on
the runner is uncontrolled and declared in the report.
"""
import ctypes, http.server, json, os, shutil, statistics, subprocess
import sys, threading, time
from ctypes import wintypes
from urllib.parse import urlparse, parse_qs, unquote

EXE = sys.argv[1]           # payload onyx-rust.exe (cold host dll)
WORK = sys.argv[2]          # scratch dir for profiles
OUT = sys.argv[3]           # results json path
REPS = int(sys.argv[4]) if len(sys.argv) > 4 else 5
PORT = 8941
STATE = {"events": []}
LOCK = threading.Lock()

PAGE = """<!doctype html><title>PAGE-COLD</title><body>
<h1>cold start probe</h1><button id=b>ok</button>
<script>
fetch('/log?m=SCRIPT');
requestAnimationFrame(()=>requestAnimationFrame(()=>{
  fetch('/log?m=PAINT');
  document.getElementById('b').focus();
  fetch('/log?m=READY');
}));
</script></body>"""


class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        u = urlparse(self.path); q = parse_qs(u.query)
        with LOCK:
            if u.path == "/page":
                STATE["events"].append({"ts": time.time(), "m": "REQUEST"})
                body = PAGE.encode()
                self.send_response(200)
                self.send_header("Content-Type", "text/html")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers(); self.wfile.write(body); return
            if u.path == "/log":
                STATE["events"].append(
                    {"ts": time.time(), "m": unquote(q.get("m", [""])[0])})
        self.send_response(200); self.send_header("Content-Length", "2")
        self.end_headers(); self.wfile.write(b"ok")

    def log_message(self, *a):
        pass


user32 = ctypes.windll.user32
WNDENUMPROC = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)


def find_window():
    """Visible top-level window whose title carries PAGE-COLD."""
    found = []

    def cb(hwnd, _lp):
        if user32.IsWindowVisible(hwnd):
            n = user32.GetWindowTextLengthW(hwnd)
            if n:
                buf = ctypes.create_unicode_buffer(n + 1)
                user32.GetWindowTextW(hwnd, buf, n + 1)
                if "PAGE-COLD" in buf.value:
                    found.append(hwnd)
                    return False
        return True

    user32.EnumWindows(WNDENUMPROC(cb), 0)
    return found[0] if found else None


def kill_all():
    subprocess.run(["taskkill", "/IM", "onyx-rust.exe", "/F"],
                   capture_output=True)
    time.sleep(1)


def launch(profile):
    with LOCK:
        STATE["events"] = []
    t0 = time.time()
    proc = subprocess.Popen(
        [EXE, f"--profile-dir={profile}",
         f"--url=http://127.0.0.1:{PORT}/page", "--lang=en"],
        cwd=os.path.dirname(EXE),
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    marks = {}
    deadline = t0 + 60
    hwnd = None
    while time.time() < deadline:
        if "window_s" not in marks:
            hwnd = find_window()
            if hwnd:
                marks["window_s"] = round(time.time() - t0, 3)
        with LOCK:
            evs = list(STATE["events"])
        for e in evs:
            key = {"REQUEST": "request_s", "PAINT": "paint_s",
                   "READY": "ready_s"}.get(e["m"])
            if key and key not in marks:
                marks[key] = round(e["ts"] - t0, 3)
        if "ready_s" in marks and "window_s" in marks:
            break
        time.sleep(0.01)
    time.sleep(1.5)  # let profile writes settle before close
    hwnd = hwnd or find_window()
    if hwnd:
        user32.PostMessageW(hwnd, 0x0010, 0, 0)  # WM_CLOSE
    try:
        marks["exit"] = proc.wait(timeout=30)
    except subprocess.TimeoutExpired:
        marks["exit"] = "timeout-killed"
        kill_all()
    return marks


def seed(profile):
    t0 = time.time()
    r = subprocess.run([EXE, f"--profile-dir={profile}", "--lang=en",
                        "--seed-profile"],
                       cwd=os.path.dirname(EXE), capture_output=True,
                       text=True, timeout=120)
    return {"seed_mode_s": round(time.time() - t0, 3),
            "seed_mode_exit": r.returncode,
            "seed_mode_log": [l.strip() for l in r.stdout.splitlines()
                              if "SEED" in l]}


def run_cell(name, reps):
    rows = []
    for rep in range(reps):
        run_dir = os.path.join(WORK, f"cell-{name}-{rep}")
        shutil.rmtree(run_dir, ignore_errors=True)
        os.makedirs(run_dir)
        profile = os.path.join(run_dir, "profile")
        row = {"cell": name, "rep": rep}
        if name == "fresh":
            row.update(launch(profile))
        elif name == "seeded":
            row.update(seed(profile))
            row.update(launch(profile))
        elif name == "warm":
            first = launch(profile)
            row["first_ready_s"] = first.get("ready_s")
            row.update(launch(profile))
        rows.append(row)
        print("ROW " + json.dumps(row), flush=True)
        kill_all()
        shutil.rmtree(run_dir, ignore_errors=True)
        time.sleep(2)
    med = {}
    for k in ("window_s", "request_s", "paint_s", "ready_s",
              "seed_mode_s"):
        vals = [r[k] for r in rows if isinstance(r.get(k), (int, float))]
        med[k] = round(statistics.median(vals), 3) if vals else None
    return {"cell": name, "reps": reps, "median": med, "rows": rows}


def main():
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), H)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    os.makedirs(WORK, exist_ok=True)
    results = []
    for name in ("fresh", "seeded", "warm"):
        print(f"CELL {name} reps={REPS}", flush=True)
        results.append(run_cell(name, REPS))
        with open(OUT, "w") as f:
            json.dump(results, f, indent=1)
    print("ALL_DONE", flush=True)
    for r in results:
        print(f"MEDIAN {r['cell']} {json.dumps(r['median'])}", flush=True)


if __name__ == "__main__":
    main()
