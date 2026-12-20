#!/usr/bin/env python3
"""TEAM28: سطح كروم نظيف من كود عبد الله
(onyx-browser-ui.html) بدل طبقات TEAM18-27.
قياسات حقيقية على لقطة 1344x756 RTL ومقارنتها
برندر الكود نفسه وبمرجع image.jpg. محلي فقط."""
import os, shutil, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-team28"))
BASE = os.path.expanduser("~/.cache/onyx-team28-%d" % os.getpid())
PROFILE = os.path.join(BASE, "profile")
SHOTS = os.path.join(HERE, "team28-shots")
AFTER = os.path.join(SHOTS, "01-chrome-1344x756-ar.png")
CODE = os.path.join(SHOTS, "abdullah-code-render.png")
REF = os.path.expanduser("~/workspace/user/media_library/image/image.jpg")
CROP = os.path.expanduser(
    "~/workspace/user/media_library/image/image-c11b66e7.png")
W, H, CHROME = 1344, 756, 190  # 92 شريط + 98 تولبار
RESULTS = []
def check(n, ok, d=""):
    RESULTS.append(bool(ok))
    print(("PASS " if ok else "FAIL ") + n +
          ((" :: " + str(d)[:300]) if d else ""), flush=True)
def capture(shot):
    if os.path.exists(shot):
        os.remove(shot)  # لا لقطة قديمة تُقرأ كجديدة
    shutil.rmtree(BASE, ignore_errors=True)
    os.makedirs(PROFILE); os.makedirs(SHOTS, exist_ok=True)
    display = xvfb = None
    for n in range(300 + os.getpid() % 200, 560):
        if os.path.exists("/tmp/.X11-unix/X%d" % n):
            continue
        p = subprocess.Popen(
            ["Xvfb", ":%d" % n, "-screen", "0", "%dx%dx24" % (W, H)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.2)
        if p.poll() is None:
            display, xvfb = ":%d" % n, p; break
    if not display:
        return 2, "no Xvfb"
    try:
        env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
        proc = subprocess.Popen(
            [BIN, "--profile-dir=" + PROFILE, "--no-restore",
             "--width=%d" % W, "--height=%d" % H, "--tabs=3",
             "--state=sidebar", "--hold-seconds=300"],
            cwd=RUN, env=env, stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT, text=True)
        start, next_shot = time.time(), 15
        while proc.poll() is None and time.time() - start < 260:
            if time.time() - start >= next_shot:
                tmp_shot = shot + ".tmp.png"
                subprocess.run(
                    ["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                     "-video_size", "%dx%d" % (W, H), "-i", display,
                     "-frames:v", "1", tmp_shot],
                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                next_shot += 8
                try:
                    from PIL import Image as _Im
                    import numpy as _np
                    arr = _np.asarray(_Im.open(tmp_shot).convert("RGB"),
                                      float)
                    mean = arr[:190].mean()
                    # كروم الويب ظهر فعلًا: خط ذهبي علوي +
                    # تبويب نشط فاتح، لا مجرد خلفية داكنة
                    gold = arr[2, 100:1200, 0].mean()
                    active = arr[30:60, 1080:1160, 0].mean()
                    if gold > 60 and mean < 120:  # إطار فيه كروم فعلي لا أبيض
                        shutil.copy(tmp_shot, shot)
                    if mean < 120 and gold > 130 and active > 150:
                        proc.terminate()
                        break
                except Exception:
                    pass
            time.sleep(0.2)
        return proc.returncode, proc.communicate()[0] or ""
    finally:
        xvfb.terminate()
def main():
    if not os.path.exists(BIN):
        print("FAIL binary missing", BIN); return 2
    rc, out = capture(AFTER)
    check("run exit clean/terminated after capture",
          rc in (0, -15, -9), rc)
    check("TEAM28 chrome embedded from Abdullah code",
          "CHROME_UI" in out and
          "embedded=onyx-browser-ui.html" in out and
          "bridge=injected" in out and
          "CHROME_UI_ACTION" in out and "a=ready" in out,
          out[-600:])
    import numpy as np
    from PIL import Image
    im = Image.open(AFTER).convert("RGB")
    b = np.asarray(im).astype(float)
    check("shot 1344x756", im.size == (W, H), im.size)
    # MAE ضد رندر كود عبد الله (1344x220، الكروم أول 190)
    code = Image.open(CODE).convert("RGB").crop((0, 0, W, CHROME))
    mae_code = float(np.abs(np.asarray(code, float) - b[:CHROME]).mean())
    # MAE ضد مرجع image.jpg (شريط الكروم y286-482)
    refj = Image.open(REF).convert("RGB")
    band = refj.crop((0, 286, 1376, 482)).resize((W, CHROME))
    mae_ref = float(np.abs(np.asarray(band, float) - b[:CHROME]).mean())
    before = Image.open(os.path.join(
        HERE, "team27-shots", "01-chrome-1344x756-ar.png")).convert("RGB")
    mae_before = float(np.abs(
        np.asarray(band, float) -
        np.asarray(before.crop((0, 0, W, CHROME)), float)).mean())
    print("MAE vs code %.2f vs ref %.2f (team27 vs ref %.2f)"
          % (mae_code, mae_ref, mae_before))
    # كود عبد الله أساس النسب؛ MAE المرجع يُذكر بصراحة
    # ولا يُخفى أنه أعلى من TEAM27 لنسب الكود المختلفة.
    check("MAE vs Abdullah code render close", mae_code < 8,
          "%.2f (ref %.2f, team27 ref %.2f)"
          % (mae_code, mae_ref, mae_before))
    # خط ذهبي علوي 6px فاتح عبر العرض
    top = b[2, 100:1200].mean(axis=0)
    check("gold top strip 6px", top[0] > 130, list(top.round(0)))
    # نشط: تدرج الكود، قمة أفتح من قاعه، بلا x في جهة الإغلاق
    col = np.median(b[20:92, 1080:1160].reshape(-1, 3), axis=0)
    top_c = np.median(b[20:30, 1080:1160].reshape(-1, 3), axis=0)
    bot_c = np.median(b[82:92, 1080:1160].reshape(-1, 3), axis=0)
    print("active top", top_c, "bottom", bot_c)
    check("active gradient code colors",
          top_c[0] > 165 and bot_c[0] > 125 and top_c[0] > bot_c[0] + 15,
          (list(top_c), list(bot_c)))
    # dropdown: صندوق خافت يمين الشريط وشيفرون صغير
    dd = b[20:86, 1290:1344]
    cream = int((dd.min(axis=2) > 170).sum())
    print("dropdown cream px", cream)
    check("dropdown box + small chevron", 20 < cream < 500, cream)
    # حبة داكنة غائرة 70 وشريحة أفتح داخلها
    pill = np.median(b[125:165, 600:800].reshape(-1, 3), axis=0)
    chip = np.median(b[130:160, 920:1040].reshape(-1, 3), axis=0)
    print("pill", pill, "chip", chip)
    check("pill dark sunken like code", pill[0] < 95, list(pill))
    check("chip lighter than pill", chip[0] > pill[0] + 15, list(chip))
    # نجمة الحبة بمقاس الكود (~26px امتداد)
    star = b[110:175, 420:500]
    ys, xs = np.where(star.min(axis=2) > 170)
    span = (int(xs.max() - xs.min() + 1), int(ys.max() - ys.min() + 1)) \
        if len(xs) else (0, 0)
    print("star span", span)
    check("star full size (no old-size overwrite)", span[0] >= 20, span)
    # أيقونات يسار موزعة بخطوة ~55 حتى x~360
    left = b[100:190, 0:400]
    cols = np.where((left.min(axis=2) > 170).sum(axis=0) > 2)[0]
    print("left icons span", (int(cols.min()), int(cols.max()))
          if len(cols) else None)
    check("left icons spread to pill", len(cols) and cols.max() > 330,
          int(cols.max()) if len(cols) else 0)
    # شارة الإضافات ظاهرة (بكسلات فاتحة أسفل البازل)
    badge = b[150:180, 290:340]
    check("extensions badge visible",
          int((badge.min(axis=2) > 150).sum()) > 5,
          int((badge.min(axis=2) > 150).sum()))
    # لا كود ميت من الطبقات القديمة في مسار الكروم
    host = open(os.path.join(HERE, "stage7_host.cc")).read()
    geom = open(os.path.join(HERE, "chrome_soft_geometry.h")).read()
    dead = [x for x in ("RasterOpaque", "RoundedSurfaceTile", "TabTile",
                        "kPillBorder", "kActiveMid", "PillCorner(bool")
            if x in host or x in geom]
    check("dead layered code deleted", not dead, dead)
    # صور: مقارنة مرجع/شغلنا، مقارنة كود/شغلنا، قص تولبار
    comp = Image.new("RGB", (W, CHROME * 2 + 4), (255, 204, 0))
    comp.paste(band, (0, 0)); comp.paste(im.crop((0, 0, W, CHROME)),
                                         (0, CHROME + 4))
    comp.save(os.path.join(SHOTS, "comparison-chrome.png"))
    comp2 = Image.new("RGB", (W, CHROME * 2 + 4), (255, 204, 0))
    comp2.paste(code, (0, 0)); comp2.paste(im.crop((0, 0, W, CHROME)),
                                           (0, CHROME + 4))
    comp2.save(os.path.join(SHOTS, "comparison-code.png"))
    # قص تولبار بنفس أبعاد القص المرجعي نسبيًا (1755x139)
    tb = im.crop((0, 92, W, CHROME)).resize((1755, 139), Image.LANCZOS)
    tb.save(os.path.join(SHOTS, "toolbar-crop.png"))
    print("RESULT %d/%d PASS" % (sum(RESULTS), len(RESULTS)))
    return 0 if all(RESULTS) else 1
if __name__ == "__main__":
    sys.exit(main())
