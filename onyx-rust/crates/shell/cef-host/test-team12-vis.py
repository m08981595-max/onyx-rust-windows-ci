#!/usr/bin/env python3
"""TEAM12 إثبات بصري محلي لأسطح shell HTML/CSS (بندا 32/33).

يولّد الأسطح من ثنائي Rust نفسه (--dump-start-page /
--dump-dark-menu / --dump-tab-strip) ويلتقطها بـChromium
headless محلي 1280x800 (وضيّق 640x800 لازدحام NTP)،
ثم فحوص بكسل/HTML: حبة بحد ذهبي، قائمة داكنة لا بيضاء
CEF، widgets NTP حاضرة. هذا إثبات أسطح shell فقط؛
قائمة/حبة مضيف CEF الحي (stage7_host.cc) خارج نطاق
TEAM12 ولا تُدّعى هنا. لا جهاز عبد الله ولا نشر.
"""
import glob
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
BIN = os.environ.get(
    "ONYX_SHELL_BIN", os.path.join(ROOT, "target", "debug", "onyx-rust"))
SHOTS = os.path.join(HERE, "team12-shots", "after")
BEFORE = os.path.join(HERE, "team12-shots", "before")
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append((name, bool(ok), detail))
    print(("PASS " if ok else "FAIL ") + name + (" " + detail if detail else ""),
          flush=True)


def headless_shell():
    env = os.environ.get("ONYX_HEADLESS_SHELL")
    if env:
        return env
    hits = sorted(glob.glob(os.path.expanduser(
        "~/.cache/ms-playwright/chromium_headless_shell-*/"
        "chrome-headless-shell-linux64/chrome-headless-shell")))
    return hits[-1] if hits else shutil.which("chromium") or ""


def dump(args):
    out = subprocess.run([BIN] + args, capture_output=True, text=True)
    if out.returncode != 0:
        raise RuntimeError("dump failed %s: %s" % (args, out.stderr[:400]))
    return out.stdout


def shot(shell, html, name, width, height):
    page = os.path.join(SHOTS, name + ".html")
    png = os.path.join(SHOTS, name + ".png")
    with open(page, "w", encoding="utf-8") as f:
        f.write(html)
    subprocess.run(
        [shell, "--no-sandbox", "--hide-scrollbars",
         "--window-size=%d,%d" % (width, height),
         "--screenshot=" + png, "file://" + page],
        capture_output=True, text=True, timeout=60)
    return png


def region_stats(path, width, height, x0, y0, x1, y1):
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
         "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    total = white = gold = dark = 0
    for y in range(y0, min(y1, height)):
        row = y * width * 3
        for x in range(x0, min(x1, width)):
            i = row + x * 3
            if i + 2 >= len(raw):
                continue
            r, g, b = raw[i], raw[i + 1], raw[i + 2]
            total += 1
            if r > 235 and g > 235 and b > 235:
                white += 1
            if r > 200 and 150 < g < 230 and b < 90:
                gold += 1
            if r < 60 and g < 60 and b < 60:
                dark += 1
    return {"white": white / max(total, 1), "gold": gold,
            "dark": dark / max(total, 1)}


def main():
    os.makedirs(SHOTS, exist_ok=True)
    os.makedirs(BEFORE, exist_ok=True)
    # «قبل» = لقطات TEAM11 after نفسها (نفس الحالات/الحجم).
    for name in ("01-ntp-ar.png", "02-tabs-ar.png", "05-menu-ar.png"):
        src = os.path.join(HERE, "team11-shots", "after", name)
        if os.path.exists(src):
            shutil.copyfile(src, os.path.join(BEFORE, name))
    shell = headless_shell()
    check("headless shell موجود", bool(shell), shell)
    check("ثنائي shell موجود", os.path.exists(BIN), BIN)
    if not shell or not os.path.exists(BIN):
        return finish()

    ntp = dump(["--dump-start-page", "--clock=08:54", "--period=م",
                "--greeting=مساء الخير"])
    menu = dump(["--dump-dark-menu"])
    strip = dump(["--dump-tab-strip"])

    check("NTP قيم Brave بحث540/بلاطة72x107",
          "min(540px, 100%)" in ntp and "width: 72px; height: 107px" in ntp)
    check("NTP widgets ساعة/إحصاء/تخصيص",
          all(s in ntp for s in ("08:54", "مساء الخير", "إحصاء الحجب",
                                 "تخصيص", "إضافة اختصار")))
    check("NTP بلا موارد خارجية",
          "<script" not in ntp and "<link" not in ntp and "<img" not in ntp)
    check("قائمة داكنة لا بيضاء في HTML",
          "#141414" in menu and "background:#ffffff" not in menu
          and 'dir="rtl"' in menu)
    check("حبة بحد ذهبي في HTML", "#ffcc00" in strip and 'dir="rtl"' in strip)

    p_ntp = shot(shell, ntp, "01-ntp-ar", 1280, 800)
    p_menu = shot(shell, menu, "02-dark-menu-ar", 1280, 800)
    p_strip = shot(shell, strip, "03-tab-pill-ar", 1280, 800)
    p_narrow = shot(shell, ntp, "04-ntp-narrow-ar", 640, 800)
    for p in (p_ntp, p_menu, p_strip, p_narrow):
        check("لقطة " + os.path.basename(p),
              os.path.exists(p) and os.path.getsize(p) > 5000,
              str(os.path.getsize(p)) if os.path.exists(p) else "missing")

    s = region_stats(p_ntp, 1280, 800, 0, 0, 1280, 800)
    check("NTP داكن بلمسة ذهبية", s["dark"] > 0.75 and s["gold"] > 800, str(s))
    s = region_stats(p_menu, 1280, 800, 940, 0, 1280, 760)
    check("قائمة داكنة بدل CEF بيضاء",
          s["white"] < 0.02 and s["dark"] > 0.80 and s["gold"] > 100, str(s))
    s = region_stats(p_strip, 1280, 800, 0, 0, 1280, 60)
    check("شريط حبوب داكن بحد ذهبي",
          s["dark"] > 0.80 and s["gold"] > 200, str(s))
    s = region_stats(p_narrow, 640, 800, 0, 400, 640, 800)
    check("NTP ضيّق widgets متكدسة حاضرة",
          s["dark"] > 0.65 and s["gold"] > 100, str(s))
    return finish()


def finish():
    failed = [r for r in RESULTS if not r[1]]
    print("TEAM12-VIS %d/%d" % (len(RESULTS) - len(failed), len(RESULTS)))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
