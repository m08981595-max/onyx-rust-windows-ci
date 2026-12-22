#!/usr/bin/env python3
"""FIX-C: zoom menu stays open + sidebar rail/panel proportions,
responsive at small / maximized / fullscreen sizes.

Local Linux/CEF/Xvfb only; no device. Drives the real paths via
--actions-after test actions (app-menu, menu-command, sidebar-panel,
fullscreen) and checks logs + screenshots at 800x600, 1344x756,
1920x1080 (maximized proxy) and 1920x1080 fullscreen.
Menu command ids: kMenuZoomIn=51, kMenuZoomOut=52, kMenuZoomReset=53.
"""
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-fixc"))
SHOTS = os.path.join(HERE, "fixc-shots")
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:600]) if detail and not ok else ""),
          flush=True)


def run_case(tag, w, h, actions, hold, shot_at=None):
    base = os.path.expanduser("~/.cache/onyx-fixc-%s-%d" % (tag, os.getpid()))
    profile = os.path.join(base, "profile")
    shutil.rmtree(base, ignore_errors=True)
    os.makedirs(profile)
    os.makedirs(SHOTS, exist_ok=True)
    display = xvfb = None
    for n in range(300 + os.getpid() % 200, 560):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "%dx%dx24" % (w, h)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.0)
        if p.poll() is None:
            display, xvfb = ":%d" % n, p
            break
    if not display:
        check(tag + " Xvfb", False)
        return ""
    shot = os.path.join(SHOTS, tag + ".png")
    try:
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
        args = [BIN, "--profile-dir=" + profile, "--no-restore",
                "--width=%d" % w, "--height=%d" % h,
                "--hold-seconds=%d" % hold]
        for sec, act, arg in actions:
            args.append("--actions-after=%d|%s|%s" % (sec, act, arg))
        proc = subprocess.Popen(args, cwd=RUN, env=env,
                                stdout=subprocess.PIPE,
                                stderr=subprocess.STDOUT, text=True)
        start, shot_done = time.time(), False
        while proc.poll() is None and time.time() - start < hold + 60:
            if shot_at and not shot_done and time.time() - start >= shot_at:
                subprocess.run(
                    ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                     "-video_size", "%dx%d" % (w, h), "-i", display,
                     "-frames:v", "1", shot],
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                shot_done = True
            time.sleep(0.2)
        out = proc.communicate()[0] or ""
        check(tag + " exit 0", proc.returncode == 0, proc.returncode)
        print("shot:", shot if shot_done else "(none)")
        return out
    finally:
        if xvfb:
            xvfb.terminate()
        shutil.rmtree(base, ignore_errors=True)


def panel_widths(out):
    widths = []
    for ln in out.splitlines():
        if "SIDEBAR_PANEL" in ln and "width=" in ln:
            for tok in ln.split():
                if tok.startswith("width="):
                    widths.append(int(tok[6:]))
    return widths


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    # Zoom menu: open, + + - reset, menu must stay open each time.
    out = run_case("zoom-menu-1344", 1344, 756, [
        (4, "app-menu", ""), (6, "menu-command", "51"),
        (8, "menu-command", "51"), (10, "menu-command", "52"),
        (12, "menu-command", "53")], hold=16, shot_at=11)
    keeps = [ln for ln in out.splitlines() if "DARK_MENU_KEEP_OPEN" in ln]
    print("keep-open:", keeps)
    check("zoom +/-/reset keep menu open x4", len(keeps) == 4, keeps)
    check("zoom pct updates 110/120/110/100",
          [k.split("zoom_pct=")[1].split()[0] for k in keeps]
          == ["110", "120", "110", "100"], keeps)
    check("menu still open after zoom clicks",
          out.count("TEST_MENU_STATE open=1") == 4, out[-800:])

    # Sidebar panel proportions at small / reference / maximized.
    for tag, w, h, expect in [("panel-small-800", 800, 600, 300),
                              ("panel-ref-1344", 1344, 756, 362),
                              ("panel-max-1920", 1920, 1080, 480)]:
        out = run_case(tag, w, h, [
            (3, "sidebar-on", ""), (5, "sidebar-panel", "leo"),
            (8, "sidebar-panel", "wallet"), (11, "sidebar-panel", "talk"),
            (16, "sidebar-panel", "talk")], hold=19, shot_at=15)
        widths = panel_widths(out)
        print(tag, "panel widths:", widths)
        check(tag + " panel width ~%d" % expect,
              bool(widths) and abs(widths[-1] - expect) <= 2, widths)
        check(tag + " rail=36", "rail=36" in out, out[-500:])
        check(tag + " panel toggles closed",
              "open=0" in out, out[-500:])
        check(tag + " no full-page leo/wallet/talk navigation",
              "NAVIGATE onyx://leo" not in out
              and "NAVIGATE onyx://wallet" not in out
              and "NAVIGATE onyx://talk" not in out, out[-500:])

    # Fullscreen: open panel small-ish then fullscreen, width re-proportions.
    out = run_case("panel-fullscreen-1920", 1920, 1080, [
        (3, "sidebar-on", ""), (5, "sidebar-panel", "leo"),
        (9, "fullscreen", "")], hold=16, shot_at=13)
    widths = panel_widths(out)
    print("fullscreen panel widths:", widths)
    check("fullscreen panel width 480", bool(widths) and widths[-1] == 480,
          widths)

    # Settings at maximized: page loads, screenshot for proportion review.
    out = run_case("settings-max-1920", 1920, 1080, [
        (4, "navigate", "onyx://settings")], hold=12, shot_at=10)
    check("settings loads at 1920", "NAVIGATE" in out, out[-500:])
    out = run_case("settings-small-800", 800, 600, [
        (4, "navigate", "onyx://settings")], hold=12, shot_at=10)
    check("settings loads at 800", "NAVIGATE" in out, out[-500:])

    print("RESULT %d/%d" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
