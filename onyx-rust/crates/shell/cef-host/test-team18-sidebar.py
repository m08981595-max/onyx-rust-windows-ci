#!/usr/bin/env python3
"""TEAM18-SIDEBAR إثبات حي محلي في stage7 نفسه.

لقطة بنفس مقاس الصورة المعتمدة (1344×756) بثلاثة
تبويبات وسكة يسار ظاهرة، وفحص سجلات TEAM18 وبكسلات
السكة المقاسة من الصورة: عرض 42+حد1 تحت تولبار
بعرض كامل، أزرار مراكزها كل 40، فاصل قبل +، وأيقونات
كريمية فوق/تحت. يولّد مقارنة مكدّسة بنفس مقاس كل
لوحة (الهدف فوق/عندنا تحت). محلي Linux/CEF/Xvfb عند
Muse فقط؛ لا جهاز عبد الله ولا Windows ولا ادعاء توأم
قبل حكمه البصري. شريحة Chrome في الصورة عندنا
ONYX RUST (TEAM18-MIRROR-CHROME).
"""
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team18-sidebar"))
BASE = os.path.expanduser("~/.cache/onyx-team18-sidebar-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team18-sidebar-shots")
TARGET = os.path.expanduser(
    "~/workspace/user/media_library/image/image-6ee13dff.png")
W, H = 1344, 756
RESULTS = []


def check(name, ok, detail=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + name +
          ((" :: " + str(detail)[:700]) if detail and not ok else ""),
          flush=True)


def near(px, target, tol=14):
    return all(abs(a - b) <= tol for a, b in zip(px, target))


def icon_centers(im):
    """مراكز عناقيد بكسلات كريمية في السكة x<42 تحت التولبار."""
    rows = []
    for y in range(90, H):
        xs = [x for x in range(0, 42)
              if sum(im.getpixel((x, y))) > 330
              and im.getpixel((x, y))[0] > 110]
        if len(xs) >= 2:
            rows.append((y, min(xs), max(xs)))
    clusters = []
    for r in rows:
        if clusters and r[0] - clusters[-1][-1][0] <= 3:
            clusters[-1].append(r)
        else:
            clusters.append([r])
    out = []
    for cl in clusters:
        ys = [r[0] for r in cl]
        if max(ys) - min(ys) + 1 < 6:
            continue
        out.append((round((min(r[1] for r in cl) +
                            max(r[2] for r in cl)) / 2, 1),
                    round((min(ys) + max(ys)) / 2, 1)))
    return out


def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN)
        return 2
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE)
    os.makedirs(SHOTS, exist_ok=True)
    display = None
    xvfb = None
    for n in range(300 + os.getpid() % 200, 560):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "%dx%dx24" % (W, H)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            display, xvfb = ":%d" % n, p
            break
    if not display:
        print("FAIL no Xvfb")
        return 2
    shot = os.path.join(SHOTS, "01-sidebar-1344x756-ar.png")
    try:
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
        proc = subprocess.Popen(
            [BIN, "--profile-dir=" + PROFILE, "--no-restore",
             "--width=%d" % W, "--height=%d" % H, "--tabs=3",
             "--state=sidebar", "--hold-seconds=24"],
            cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)
        start, shot_done = time.time(), False
        while proc.poll() is None and time.time() - start < 90:
            if not shot_done and time.time() - start >= 19:
                subprocess.run(
                    ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                     "-video_size", "%dx%d" % (W, H), "-i", display,
                     "-frames:v", "1", shot],
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                shot_done = True
            time.sleep(0.2)
        out = proc.communicate()[0] or ""
        check("sidebar run exit 0", proc.returncode == 0, proc.returncode)
        check("TEAM19_VISUAL glass logged",
              "TEAM19_VISUAL" in out
              and "sidebar_glass=photo-strip" in out, out[-1200:])
        check("TEAM18_SIDEBAR logged (left 42+1, top/bottom order)",
              "TEAM18_SIDEBAR" in out and "side=left width=42+1" in out
              and "bookmarks,extensions,pages,sep,add" in out
              and "history,downloads,reader,settings" in out, out[-1200:])
        bounds = [ln for ln in out.splitlines()
                  if "TEAM17_SIDEBAR_BOUNDS" in ln]
        print("sidebar bounds:", bounds)
        check("sidebar live bounds x=0 width=43 pref=43",
              bool(bounds) and "x=0" in bounds[-1]
              and "width=43" in bounds[-1] and "pref=43" in bounds[-1],
              bounds)
        check("identity chip ONYX RUST not Chrome (mirror log)",
              "chip=ONYX-RUST" in out, out[-1200:])

        from PIL import Image
        im = Image.open(shot).convert("RGB")
        check("shot is 1344x756", im.size == (W, H), im.size)

        def count_near(x0, y0, x1, y1, target, tol=14):
            return sum(1 for y in range(y0, y1) for x in range(x0, x1)
                       if near(im.getpixel((x, y)), target, tol))

        rail = count_near(0, 90, 42, H, (0x28, 0x21, 0x18))
        # TEAM19: حد 1px زجاجي من الصورة لا لون ثيم صلب؛
        # يُقاس بامتلاء العمود بلون دافئ داكن لا أسود.
        edge = sum(1 for y in range(90, H)
                   if 25 < sum(im.getpixel((42, y))) < 330)
        # TEAM20 mix: حواف أزرار التولبار #342a16 قريبة من
        # لون السكة القديم ضمن tol14؛ قياس أضيق للسكة نفسها.
        strip_left = count_near(0, 41, 43, 90, (0x28, 0x21, 0x18), 6)
        toolbar_left = count_near(0, 41, 43, 90, (0x46, 0x3a, 0x20))
        sep = count_near(8, 216, 34, 222, (0x8a, 0x76, 0x55), 30)
        print("rail/edge/strip-left/toolbar-left/sep px:",
              rail, edge, strip_left, toolbar_left, sep)
        # TEAM19: زجاج فوتوغرافي لا صلب: تدرج رأسي واضح
        # (متوسط منتصف السكة أفتح من أسفلها) وألوان كثيرة.
        def rail_mean(y0, y1):
            px = [im.getpixel((x, y)) for y in range(y0, y1)
                  for x in range(2, 40)]
            return sum(sum(c) for c in px) / len(px)
        distinct = len({tuple(v // 16 for v in im.getpixel((x, y)))
                        for y in range(90, H, 3) for x in range(0, 42, 3)})
        print("rail means top/mid/bottom distinct:",
              round(rail_mean(100, 200)), round(rail_mean(300, 400)),
              round(rail_mean(600, 700)), distinct)
        check("rail is photo glass gradient not solid",
              rail_mean(300, 400) > rail_mean(600, 700) + 25
              and distinct > 25, (rail, distinct))
        check("rail right edge 1px full height", edge > 400, edge)
        check("rail does not extend into chrome above toolbar",
              strip_left < 100, strip_left)
        check("toolbar spans full width over rail", toolbar_left > 800,
              toolbar_left)
        check("separator line above plus", sep > 10, sep)

        centers = icon_centers(im)
        print("icon centers:", centers)
        expect_y = [114, 154, 194, 244, 612, 652, 692, 732]
        check("8 rail icons (4 top incl plus, 4 bottom)",
              len(centers) == 8, centers)
        if len(centers) == 8:
            check("icon centers x~21 y within 4px of target",
                  all(abs(cx - 21) <= 3 and abs(cy - ey) <= 4
                      for (cx, cy), ey in zip(centers, expect_y)), centers)

        if os.path.exists(TARGET):
            tgt = Image.open(TARGET).convert("RGB")
            comp = Image.new("RGB", (W, H * 2 + 8), (255, 204, 0))
            comp.paste(tgt.resize((W, H)), (0, 0))
            comp.paste(im, (0, H + 8))
            comp_path = os.path.join(SHOTS, "comparison-1344x756.png")
            comp.save(comp_path)
            print("comparison:", comp_path, comp.size)
            check("comparison stacked same-size panels",
                  comp.size == (W, H * 2 + 8), comp.size)
    finally:
        xvfb.terminate()
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1


if __name__ == "__main__":
    sys.exit(main())
