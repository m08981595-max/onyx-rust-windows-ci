#!/usr/bin/env python3
"""VIS2FR-09: فحص حي لعناوين الصفحات الداخلية الـ33.

تبويب واحد يتنقل فعليًا (actions-after navigate عبر
NavigateActive/LoadIntoTab كما كتابة شريط العنوان) إلى
كل slug داخلي معروف، بالعربية ثم الإنجليزية، ويُشترط
لكل slug: سجل INTERNAL_TAB_TITLE بالعنوان المتوقع
حرفيًا، وتحميل فعلي (LOAD_END)، وخروج نظيف صفر
انهيار. العناوين المتوقعة مرآة جدول InternalTabTitle
في المضيف؛ أي انحراف بينهما يُحمِّر هنا.
CORE-GAPS فحص بصري لا سجلّي فقط: لقطة شريط التبويبات
(y<40 وحده، بلا شريط عنوان) بعد كل تنقّل بـffmpeg
x11grab؛ يُشترط حبر نص داكن في الشريط لكل لقطة وبصمات
شريط مميزة لأغلب العناوين (عنوان لا يُرسم = شريط ثابت
مكرر فيُحمِّر). لا OCR متاح محليًا فلا ادعاء قراءة نص
من البكسل؛ الحرفية من السجل والرسم من البكسل.
لا ادعاء توأم/أسرع. البيئة: ONYX_BIN أو ONYX_STAGE7_BIN.
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import threading
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = (os.environ.get("ONYX_BIN") or os.environ.get("ONYX_STAGE7_BIN")
       or os.path.join(RUN, "onyx-stage7"))
RESULTS = os.path.join(os.path.dirname(os.path.abspath(__file__)),
                       "internal-titles-results.json")

# (slug, ar, en) — 33 صفحة كما جدول المضيف (WAVE14-UI: apps).
TITLES = [
    ("settings", "الإعدادات", "Settings"),
    ("history", "السجل", "History"),
    ("bookmarks", "الإشارات", "Bookmarks"),
    ("downloads", "التنزيلات", "Downloads"),
    ("extensions", "الإضافات", "Extensions"),
    ("apps", "التطبيقات", "Apps"),
    ("wallet", "المحفظة", "Wallet"),
    ("passwords", "كلمات المرور", "Passwords"),
    ("permissions", "أذونات المواقع", "Site permissions"),
    ("clear-data", "مسح بيانات التصفح", "Clear browsing data"),
    ("reliability", "الاعتمادية والذاكرة", "Reliability & memory"),
    ("import", "الاستيراد", "Import"),
    ("update", "التحديث", "Update"),
    ("accessibility", "إمكانية الوصول", "Accessibility"),
    ("recovery", "الاسترداد", "Recovery"),
    ("reader", "وضع القراءة", "Reader"),
    ("translate", "الترجمة", "Translate"),
    ("news", "الأخبار — ملغاة", "News — cancelled"),
    ("playlist", "قائمة التشغيل", "Playlist"),
    ("leo", "مساعد ONYX", "ONYX assistant"),
    ("sync", "المزامنة — ملغاة", "Sync — cancelled"),
    ("tor", "حالة Tor", "Tor status"),
    ("rewards", "المكافآت", "Rewards"),
    ("services", "الخدمات", "Services"),
    ("search", "البحث", "Search"),
    ("talk", "المكالمات", "Talk"),
    ("account", "الحساب", "Account"),
    ("host-surfaces", "أسطح المضيف", "Host surfaces"),
    ("version", "الإصدار والمحرك", "Version & engine"),
    ("shortcuts", "الاختصارات", "Shortcuts"),
    ("newtab", "تبويب جديد", "New tab"),
    ("customize", "تخصيص", "Customize"),
    ("vpn", "VPN — ملغى", "VPN — cancelled"),
]
assert len(TITLES) == 33


def run_lang(display, lang):
    profile = "/tmp/onyx-internal-titles-%s-%d" % (lang, os.getpid())
    shutil.rmtree(profile, ignore_errors=True)
    os.makedirs(profile)
    with open(os.path.join(profile, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=%s\n" % lang)
    # تنقّل كل 6 ثوانٍ بدءًا من 4ث؛ إغلاق بعد آخر تنقّل
    # +30ث حتى تكتمل التحميلات تحت حمل مشترك. اللقطة
    # حدثية لا جدارية: بعد سجل عنوان slug نفسه وانتظار
    # الرسم، لأن جدولة ثابتة التقطت إطارًا أسود/عنوانًا
    # سابقًا تحت الحمل رغم صحة العناوين وLOAD_END.
    actions = []
    for i, (slug, _, _) in enumerate(TITLES):
        actions.append("--actions-after=%d|navigate|onyx://%s"
                       % (4 + 6 * i, slug))
    hold = 4 + 6 * len(TITLES) + 30
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display)
    proc = subprocess.Popen(
        [BIN, "--width=1280", "--height=800",
         "--profile-dir=" + profile, "--lang=" + lang,
         "--hold-seconds=%d" % hold, "--no-restore",
         "--url=onyx://newtab"] + actions,
        cwd=RUN, env=env, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, text=True)
    lines = []
    title_events = {}

    def reader():
        for line in proc.stdout:
            line = line.rstrip()
            lines.append(line)
            m = re.search(r"INTERNAL_TAB_TITLE page=(\S+) title=", line)
            if m:
                title_events.setdefault(m.group(1), time.time())

    threading.Thread(target=reader, daemon=True).start()
    # CORE-GAPS: لقطات شريط تبويبات بصرية لكل عنوان.
    visual = []

    def shooter():
        from PIL import Image
        t_start = time.time()
        prev_digest = None
        for i, (slug, _, _) in enumerate(TITLES):
            nav_at = t_start + 4 + 6 * i
            # انتظر حدث عنوان هذا slug بعينه (لا توقيتًا
            # جداريًا)، بمهلة قبل التنقّل التالي؛ غيابه
            # يبقى فشلًا في فحص العناوين نفسه.
            event_deadline = nav_at + 5.0
            while slug not in title_events and time.time() < event_deadline:
                time.sleep(0.1)
            # مهلة رسم بعد الحدث، ثم إعادة التقاط فقط إن
            # كان الشريط أسود/فارغًا أو نسخة السابق (رسم
            # لم يصل بعد)؛ العتبات نفسها بلا تخفيف، وآخر
            # لقطة قبل التنقّل التالي هي المسجلة.
            shot_deadline = nav_at + 5.6
            first_shot_at = min(shot_deadline,
                                time.time() + 1.2)
            if first_shot_at > time.time():
                time.sleep(first_shot_at - time.time())
            shot = "/tmp/onyx-titles-%s-%d-%d.png" % (lang, os.getpid(), i)
            ink, digest = 0, "error:no-shot"
            while True:
                try:
                    subprocess.run(
                        ["ffmpeg", "-y", "-loglevel", "error", "-f",
                         "x11grab", "-video_size", "1280x800", "-i",
                         display, "-frames:v", "1", shot],
                        env=env, timeout=8, check=False)
                    with Image.open(shot) as im:
                        strip = im.convert("RGB").crop((0, 0, 1280, 40))
                    ink = sum(1 for px in strip.getdata()
                              if px[0] < 90 and px[1] < 90 and px[2] < 90)
                    digest = hashlib.sha256(
                        strip.tobytes()).hexdigest()[:16]
                except Exception as e:  # لقطة فاشلة تُحمِّر لا تُخفى
                    ink, digest = 0, "error:%s" % e
                finally:
                    try:
                        os.remove(shot)
                    except OSError:
                        pass
                settled = 20 < ink < 5000 and digest != prev_digest
                if settled or time.time() >= shot_deadline:
                    break
                time.sleep(0.7)
            visual.append({"slug": slug, "ink": ink,
                           "strip_sha": digest})
            prev_digest = digest

    threading.Thread(target=shooter, daemon=True).start()
    deadline = time.time() + hold + 90
    while proc.poll() is None and time.time() < deadline:
        time.sleep(1)
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except Exception:
            proc.kill()
    seen = {}
    for line in lines:
        m = re.search(r"INTERNAL_TAB_TITLE page=(\S+) title=(.*)$", line)
        if m:
            seen.setdefault(m.group(1), []).append(m.group(2))
    idx = 1 if lang == "ar" else 2
    wrong = {slug: seen.get(slug) for slug, *_ in TITLES
             if row_title(slug, idx) not in seen.get(slug, [])}
    out = "\n".join(lines)
    result = {
        "lang": lang, "exit_code": proc.returncode,
        "clean_exit": "EXIT clean" in out,
        "crash_markers": sum(out.count(m) for m in
                             ("SIGSEGV", "SIGABRT", "FATAL",
                              "Check failed")),
        "load_end": out.count("LOAD_END"),
        "load_end_lines": [l for l in lines if "LOAD_END" in l],
        "titles_seen": {k: sorted(set(v)) for k, v in seen.items()},
        "wrong_or_missing": wrong,
        "loadavg1": round(os.getloadavg()[0], 2),
        "visual": visual,
        "visual_ink_ok": sum(1 for v in visual if 20 < v["ink"] < 5000),
        "visual_distinct_strips": len({v["strip_sha"] for v in visual}),
    }
    print(json.dumps(result, ensure_ascii=False), flush=True)
    return result


def row_title(slug, idx):
    for row in TITLES:
        if row[0] == slug:
            return row[idx]
    raise KeyError(slug)


def main():
    display = ":%d" % (90 + (os.getpid() % 60))
    xvfb = subprocess.Popen(
        ["Xvfb", display, "-screen", "0", "1280x800x24"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    runs = []
    try:
        for lang in ("ar", "en"):
            runs.append(run_lang(display, lang))
    finally:
        xvfb.terminate()
    checks = []

    def check(name, ok, detail=""):
        checks.append({"name": name, "ok": bool(ok), "detail": detail})
        print("%s %s %s" % ("PASS" if ok else "FAIL", name, detail))

    for run in runs:
        check("33 internal titles live (%s)" % run["lang"],
              not run["wrong_or_missing"],
              str(run["wrong_or_missing"]))
        check("internal pages loaded (%s)" % run["lang"],
              run["load_end"] >= 34, str(run["load_end"]))
        # بصري: حبر عنوان في الشريط لكل لقطة تقريبًا
        # وبصمات مميزة لأغلب العناوين؛ شريط ثابت (عنوان
        # لا يُرسم) يعطي بصمة واحدة وحبرًا ثابتًا فيفشل.
        check("tab strip title ink visual (%s)" % run["lang"],
              run["visual_ink_ok"] >= 31
              and run["visual_distinct_strips"] >= 29,
              "ink_ok=%d distinct=%d visual=%s"
              % (run["visual_ink_ok"], run["visual_distinct_strips"],
                 [(v["slug"], v["ink"]) for v in run["visual"]
                  if v["ink"] <= 20]))
        check("clean exit no crash (%s)" % run["lang"],
              run["clean_exit"] and run["crash_markers"] == 0
              and run["exit_code"] == 0,
              str((run["exit_code"], run["crash_markers"])))
    with open(RESULTS, "w") as f:
        json.dump({"bin": BIN, "runs": runs, "checks": checks}, f,
                  ensure_ascii=False, indent=1)
    failed = [c for c in checks if not c["ok"]]
    print("INTERNAL_TITLES %d PASS / %d FAIL -> %s"
          % (len(checks) - len(failed), len(failed), RESULTS))
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
