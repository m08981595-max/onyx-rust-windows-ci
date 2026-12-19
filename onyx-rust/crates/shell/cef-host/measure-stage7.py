#!/usr/bin/env python3
"""قياس محلي مرحلة 7: PSS شجرة عمليات كاملة وظهور نافذة،
وسيط 3، لتبويب جديد مقابل صفحة أخبار فيها 60 خبرًا
محفوظًا وصفحة قراءة بمقال مستخرج. Linux/Xvfb/حمل مشترك:
اتجاه محلي بحدوده، لا بوابة ولا مقارنة جنب Brave."""
import json
import os
import shutil
import statistics
import subprocess
import threading
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.path.join(RUN, "onyx-stage7")
HERE = os.path.dirname(os.path.abspath(__file__))


def tree_pss_mb(root_pid):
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
    return total_kb / 1024.0


def seed(profile):
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\n")
    with open(os.path.join(profile, "news-feeds.txt"), "w") as f:
        f.write("https://example.com/feed.xml\tمصدر\n")
    with open(os.path.join(profile, "news-items.txt"), "w") as f:
        for i in range(60):
            f.write("https://example.com/feed.xml\tخبر رقم %d\t"
                    "https://example.com/%d\t2026-12-18\tملخص خبر طويل "
                    "بما يكفي للعرض في بطاقة أخبار محلية هنا\n" % (i, i))
    with open(os.path.join(profile, "reader-article.txt"), "w") as f:
        f.write("مقال قياس\thttps://example.com/a\t900\t5\n")
        for i in range(30):
            f.write("p\tفقرة قياس طويلة في المقال المستخرج تشرح فكرة "
                    "وتضيف تفاصيل كافية للعرض في وضع القراءة هنا %d\n" % i)


def run_once(display, url, tag):
    profile = "/tmp/onyx-stage7-measure-" + tag
    seed(profile)
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=profile)
    t0 = time.time()
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800", "--profile-dir=" + profile,
         "--lang=ar", "--no-restore", "--hold-seconds=26", "--url=" + url],
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    lines = []

    def reader():
        for line in proc.stdout:
            lines.append((time.time() - t0, line.rstrip()))

    th = threading.Thread(target=reader, daemon=True)
    th.start()
    window_s = None
    samples = []
    while time.time() - t0 < 22:
        time.sleep(0.5)
        for at, line in lines:
            if window_s is None and "WINDOW_SHOWN" in line:
                window_s = at
        if time.time() - t0 > 17:
            pss = tree_pss_mb(proc.pid)
            if pss > 0:
                samples.append(pss)
    try:
        proc.wait(timeout=30)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
    th.join(timeout=5)
    return {"window_shown_s": window_s,
            "pss_mb_median_sample": round(statistics.median(samples), 1)
            if samples else 0}


def main():
    display = ":%d" % (94 + os.getpid() % 4)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1)
    results = {}
    try:
        for name, url in [("newtab", "onyx://newtab"),
                          ("news-60-items", "onyx://news"),
                          ("reader-article", "onyx://reader")]:
            runs = []
            for i in range(3):
                r = run_once(display, url, "%s-%d" % (name, i))
                print(name, i, r, flush=True)
                runs.append(r)
            results[name] = {
                "runs": runs,
                "pss_mb_median3": statistics.median(
                    [r["pss_mb_median_sample"] for r in runs]),
                "window_shown_s_median3": statistics.median(
                    [r["window_shown_s"] or 0 for r in runs]),
            }
    finally:
        xvfb.terminate()
    out = os.path.join(HERE, "measure-stage7-results.json")
    with open(out, "w") as f:
        json.dump(results, f, indent=1)
    print(json.dumps(results, indent=1))


if __name__ == "__main__":
    main()
