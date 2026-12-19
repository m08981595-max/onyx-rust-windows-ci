#!/usr/bin/env python3
"""قياس محلي لمضيف مرحلة 1: زمن حتى تحميل + PSS شجرة العمليات كاملة.

لا قياس جنب Brave هنا ولا أرقام جهاز ويندوز؛ خط أساس Linux محلي
تحت Xvfb ورسم برمجي، كما في ENGINE-SPIKE-CEF-AR.md.
"""
import json
import os
import statistics
import subprocess
import sys
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.path.join(RUN, "onyx-stage45")


def tree_pids(root):
    pids = [root]
    try:
        out = subprocess.check_output(
            ["pgrep", "-P", str(root)], text=True).split()
    except subprocess.CalledProcessError:
        out = []
    for p in out:
        pids.extend(tree_pids(int(p)))
    return pids


def pss_mb(pid):
    try:
        with open(f"/proc/{pid}/smaps_rollup") as f:
            for line in f:
                if line.startswith("Pss:"):
                    return int(line.split()[1]) / 1024.0
    except (FileNotFoundError, PermissionError, ProcessLookupError):
        return 0.0
    return 0.0


def run_once(tabs, hold=9):
    display = f":{90 + (os.getpid() + tabs * 7 + int(time.time())) % 8}"
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1)
    log_path = f"/tmp/measure-{tabs}.log"
    peak = 0.0
    procs = 0
    try:
        with open(log_path, "w") as log:
            t0 = time.time()
            host = subprocess.Popen(
                [BIN, f"--tabs={tabs}", "--state=ntp", "--profile-dir=/tmp/onyx-measure-profile", "--lang=ar",
                 f"--hold-seconds={hold}", "--width=1280", "--height=800"],
                cwd=RUN, env=env, stdout=log, stderr=subprocess.STDOUT)
            while host.poll() is None:
                pids = tree_pids(host.pid)
                total = sum(pss_mb(p) for p in pids)
                if total > peak:
                    peak, procs = total, len(pids)
                time.sleep(0.5)
            wall = time.time() - t0
    finally:
        xvfb.terminate()
    load_ms = None
    shown_ms = None
    with open(log_path) as f:
        for line in f:
            if "WINDOW_SHOWN" in line:
                shown_ms = float(line.split("]")[0].strip(" [").split()[0])
            if "LOAD_END tab=0" in line:
                load_ms = float(line.split("]")[0].strip(" [").split()[0])
    return {"tabs": tabs, "window_shown_ms": shown_ms,
            "first_load_end_ms": load_ms, "peak_pss_mb": round(peak, 1),
            "procs_at_peak": procs, "wall_s": round(wall, 1)}


def main():
    results = []
    for tabs in [int(a) for a in sys.argv[1:]] or (1, 10):
        runs = [run_once(tabs, hold=20 if tabs > 1 else 9) for _ in range(3)]
        med = {
            "tabs": tabs,
            "window_shown_ms_median": statistics.median(
                r["window_shown_ms"] for r in runs),
            "first_load_end_ms_median": statistics.median(
                r["first_load_end_ms"] for r in runs),
            "peak_pss_mb_median": statistics.median(
                r["peak_pss_mb"] for r in runs),
            "runs": runs,
        }
        results.append(med)
        print(json.dumps(med, ensure_ascii=False))
    out = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                       "measure-stage45-results.json")
    with open(out, "w") as f:
        json.dump(results, f, ensure_ascii=False, indent=1)
    print("wrote", out)


if __name__ == "__main__":
    sys.exit(main())
