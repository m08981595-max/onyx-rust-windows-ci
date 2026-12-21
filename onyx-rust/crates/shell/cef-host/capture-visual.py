#!/usr/bin/env python3
"""لقطات تكافؤ بصري 1280x800 (Xvfb محلي) لكل سطح.

الاستعمال: capture-visual.py <مجلد-الإخراج> [01,02,...]
بروفايل تجهيز عربي بإشارات وسجل حتى تظهر الاقتراحات وشريط
الإشارات. لا جهاز عبد الله ولا Brave هنا؛ إثبات التوأم
يحتاج لقطات جنب-بجنب لاحقًا.
"""
import hashlib
import http.server
import json
import os
import select
import shutil
import subprocess
import sys
import threading
import time

RUN = os.path.expanduser("~/.cache/cef-spike-work/run")
BIN = os.environ.get("ONYX_BIN", os.path.join(RUN, "onyx-stage7"))
PROFILE = "/tmp/onyx-visual-profile-%d" % os.getpid()

# الرقم: (الملف, الرابط, الحالة, اللغة, تبويبات)
STATES = {
    "01": ("01-ntp-ar.png", "onyx://newtab", "ntp", "ar", 1),
    "02": ("02-tabs-ar.png", "onyx://newtab", "tabs", "ar", 4),
    "03": ("03-settings-ar.png", "onyx://settings", "ntp", "ar", 1),
    "04": ("04-shields-ar.png", "onyx://newtab", "shields", "ar", 1),
    "05": ("05-menu-ar.png", "onyx://newtab", "menu", "ar", 1),
    "06": ("06-omnibox-ar.png", "onyx://newtab", "omnibox", "ar", 1),
    "07": ("07-ntp-en.png", "onyx://newtab", "ntp", "en", 1),
    "08": ("08-vertical-ar.png", "onyx://newtab", "vertical", "ar", 4),
    "09": ("09-sidebar-ar.png", "onyx://newtab", "sidebar", "ar", 1),
    "10": ("10-suggestions-ar.png", "onyx://newtab", "suggestions", "ar", 1),
    "11": ("11-tabmenu-ar.png", "onyx://newtab", "tabmenu", "ar", 4),
    "12": ("12-vertical-collapsed-ar.png", "onyx://newtab",
           "vertical-collapsed", "ar", 4),
    "13": ("13-group-editor-ar.png", "onyx://newtab", "groupeditor", "ar", 3),
    "14": ("14-version-ar.png", "onyx://version", "ntp", "ar", 1),
    "15": ("15-shortcuts-ar.png", "onyx://shortcuts", "ntp", "ar", 1),
    "16": ("16-ntp-edit-tile-ar.png", "onyx://newtab?edit=0", "ntp", "ar", 1),
    "17": ("17-downloads-ar.png", "onyx://downloads", "ntp", "ar", 1),
    "18": ("18-siteinfo-ar.png", "LOCAL_SITE", "siteinfo", "ar", 1),
}


def fixture():
    shutil.rmtree(PROFILE, ignore_errors=True)
    os.makedirs(PROFILE)
    with open(os.path.join(PROFILE, "profile.txt"), "w") as f:
        f.write("version=1\nlanguage=ar\nbookmarks_bar=true\n")
    with open(os.path.join(PROFILE, "bookmarks.txt"), "w") as f:
        f.write("GitHub\thttps://github.com\t\t1\n")
        f.write("Wikipedia\thttps://wikipedia.org\t\t1\n")
        f.write("YouTube\thttps://youtube.com\t\t1\n")
        f.write("X\thttps://x.com\t\t1\n")
    now = int(time.time())
    with open(os.path.join(PROFILE, "downloads.txt"), "w") as f:
        f.write("11\t%d\thttps://example.com/report.pdf\treport.pdf"
                "\t204800\t204800\tcomplete\n" % int(time.time()))
        f.write("12\t%d\thttps://example.com/big.iso\tbig.iso"
                "\t40000000\t100000000\tinterrupted\n" % int(time.time()))
    with open(os.path.join(PROFILE, "history.txt"), "w") as f:
        f.write("%d\thttps://github.com/brave\tGitHub Brave\n" % now)
        f.write("%d\thttps://wikipedia.org\tWikipedia\n" % now)


LOCAL_SITE_URL = ""


def capture(out_dir, key, display):
    name, url, state, lang, tabs = STATES[key]
    if url == "LOCAL_SITE":
        url = LOCAL_SITE_URL
    env = dict(os.environ, ONYX_ALLOW_NO_SANDBOX="1", DISPLAY=display, ONYX_PROFILE_DIR=PROFILE)
    args = [BIN, "--width=1280", "--height=800", "--lang=" + lang,
            "--no-restore", "--profile-dir=" + PROFILE,
            "--hold-seconds=30", "--tabs=%d" % tabs,
            "--state=" + state, "--url=" + url]
    proc = subprocess.Popen(args, cwd=RUN, env=env,
                            stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    seen_state = False
    deadline = time.time() + 60
    buf = ""
    while time.time() < deadline and not seen_state:
        ready, _, _ = select.select([proc.stdout], [], [], 0.5)
        if ready:
            chunk = os.read(proc.stdout.fileno(), 65536).decode(
                "utf-8", "replace")
            if not chunk:
                break
            buf += chunk
            # VIS-04: لا التقاط قبل ظهور النافذة والحالة معًا.
            if "STATE " in buf and "WINDOW_SHOWN" in buf:
                seen_state = True
    path = os.path.join(out_dir, name)
    # VIS-04: تأكيد محتوى لا توقيت ثابت؛ لقطة بيضاء فارغة
    # (هشاشة العمودية تحت الحمل) تُرفض وتُعاد حتى 4 مرات.
    for attempt in range(4):
        time.sleep(3 + attempt * 3)
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "x11grab",
                        "-video_size", "1280x800", "-i", display,
                        "-frames:v", "1", path], env=env, check=False)
        if not blank_shot(path):
            break
        print(name, "blank retry", attempt, flush=True)
    proc.terminate()
    try:
        proc.communicate(timeout=15)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.communicate()
    size = os.path.getsize(path) if os.path.exists(path) else 0
    print(name, size, "state=" + str(seen_state), flush=True)
    return size > 20000 and seen_state


def blank_shot(path):
    """بيضاء فارغة؟ >98% بكسلات شبه بيضاء = لم تُرسم بعد."""
    if not os.path.exists(path) or os.path.getsize(path) < 5000:
        return True
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo",
         "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
    if len(raw) < 1280 * 800 * 3:
        return True
    step = 997 * 3
    samples = [raw[i:i + 3] for i in range(0, len(raw) - 2, step)]
    white = sum(1 for px in samples if px[0] > 240 and px[1] > 240 and px[2] > 240)
    black = sum(1 for px in samples if px[0] < 8 and px[1] < 8 and px[2] < 8)
    return white > 0.98 * len(samples) or black > 0.98 * len(samples)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def source_hashes(here):
    """بصمات كل مصادر shell التي تصنع الثنائي (MERGE-02):
    لا ملفين فقط."""
    out = {}
    shell = os.path.dirname(here)
    import glob as _glob
    _names = sorted(os.path.basename(f) for f in _glob.glob(os.path.join(here, "stage7_*"))
                    if f.endswith((".cc", ".h"))) + ["capture-visual.py"]
    for name in _names:
        path = os.path.join(here, name)
        if os.path.exists(path):
            out["cef-host/" + name] = sha256_file(path)
    # SOAKR-06: كل الكريتات المرتبطة فعليًا وCargo.lock
    # وsandbox_gate.h، لا shell وحده.
    crates = os.path.dirname(shell)
    for crate in sorted(os.listdir(crates)):
        cdir = os.path.join(crates, crate)
        for sub in ("src",):
            src = os.path.join(cdir, sub)
            if not os.path.isdir(src):
                continue
            for root, _dirs, files in os.walk(src):
                for name in sorted(files):
                    if name.endswith(".rs"):
                        path = os.path.join(root, name)
                        out[os.path.relpath(path, crates)] = \
                            sha256_file(path)
        cargo = os.path.join(cdir, "Cargo.toml")
        if os.path.exists(cargo):
            out[crate + "/Cargo.toml"] = sha256_file(cargo)
    lock = os.path.join(os.path.dirname(crates), "Cargo.lock")
    if os.path.exists(lock):
        out["Cargo.lock"] = sha256_file(lock)
    gate = os.path.join(here, "sandbox_gate.h")
    if os.path.exists(gate):
        out["cef-host/sandbox_gate.h"] = sha256_file(gate)
    return out


def main():
    out_dir = sys.argv[1]
    keys = (sys.argv[2].split(",") if len(sys.argv) > 2
            else sorted(STATES))
    # MERGE-02: بلا ثنائي لا بيان أصلًا؛ فشل صريح بدل
    # كتابة بيان ببصمة ملف قديم باقٍ في المجلد.
    if not os.path.exists(BIN):
        print("FAIL binary missing:", BIN, flush=True)
        return 2
    binary_sha = sha256_file(BIN)
    run_start = time.time()
    os.makedirs(out_dir, exist_ok=True)
    fixture()
    # CLOSE-10: معلومات موقع على صفحة محلية سليمة لا
    # خطأ شهادة example.com في بيئة بلا جذور موثوقة.
    global LOCAL_SITE_URL
    class _Site(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            body = ("<!doctype html><title>موقع محلي</title>"
                    "<h1>صفحة موقع محلية سليمة</h1>").encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    _srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), _Site)
    threading.Thread(target=_srv.serve_forever, daemon=True).start()
    LOCAL_SITE_URL = "http://127.0.0.1:%d/" % _srv.server_address[1]
    display = ":%d" % (150 + os.getpid() % 30)
    xvfb = subprocess.Popen(["Xvfb", display, "-screen", "0", "1280x800x24"],
                            stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    results = {}
    try:
        for key in keys:
            results[key] = capture(out_dir, key, display)
    finally:
        xvfb.terminate()
    ok = all(results.values())
    # الثنائي لم يتغير أثناء الالتقاط؛ إن تغير فالبيان
    # لا ينسب اللقطات لبصمة واحدة وفشل صريح.
    binary_changed = sha256_file(BIN) != binary_sha
    if binary_changed:
        ok = False
    # VIS-04/CLOSE-11/MERGE-02: بيان صادق لكل لقطة.
    # كل إدخال يحمل بصمة ثنائيه ووقت التقاطه؛ التقاط
    # جزئي لا ينسب لقطات سابقة لثنائي جديد، والتقاط
    # فاشل لا يحدّث إدخاله (يبقى ببصمته القديمة الصريحة
    # مع زمن محاولة فاشلة)، والبصمة العلوية لا تُدّعى
    # إلا إذا اتفقت كل الإدخالات عليها.
    manifest_path = os.path.join(out_dir, "capture-manifest.json")
    manifest = {}
    if os.path.exists(manifest_path):
        try:
            with open(manifest_path) as f:
                manifest = json.load(f)
        except Exception:
            manifest = {}
    here = os.path.dirname(os.path.abspath(__file__))
    manifest.setdefault("shots", {})
    for key in keys:
        name = STATES[key][0]
        path = os.path.join(out_dir, name)
        fresh = (os.path.exists(path)
                 and os.path.getmtime(path) >= run_start - 2)
        if results.get(key) and fresh and not binary_changed:
            manifest["shots"][name] = {
                "sha256": sha256_file(path),
                "bytes": os.path.getsize(path),
                "mtime_unix": int(os.path.getmtime(path)),
                "binary_sha256": binary_sha,
                "captured_unix": int(time.time()),
            }
        else:
            entry = manifest["shots"].setdefault(name, {})
            entry["last_attempt_failed_unix"] = int(time.time())
            entry["last_attempt_binary_sha256"] = binary_sha
    shot_binaries = {e.get("binary_sha256")
                     for e in manifest["shots"].values()
                     if e.get("binary_sha256")}
    unknown = any(not e.get("binary_sha256")
                  for e in manifest["shots"].values())
    manifest.update({
        "binary": BIN,
        "binary_sha256": (next(iter(shot_binaries))
                          if len(shot_binaries) == 1 and not unknown
                          else None),
        "mixed_binary": len(shot_binaries) > 1 or unknown,
        # SOAKR-06: العلوي لا يتجدد عند فشل كامل؛ آخر
        # نجاح فعلي أو القيمة السابقة.
        "captured_unix": (int(time.time()) if any(results.values())
                          else manifest.get("captured_unix")),
        "last_run": {
            "binary_sha256": binary_sha,
            "binary_changed_during_run": binary_changed,
            "keys": keys,
            "ok": {k: bool(v) for k, v in results.items()},
            "started_unix": int(run_start),
            "finished_unix": int(time.time()),
        },
        "source_sha256": source_hashes(here),
    })
    with open(manifest_path, "w") as f:
        json.dump(manifest, f, indent=1)
    print("manifest", manifest["binary_sha256"],
          "mixed=", manifest["mixed_binary"], manifest["captured_unix"])
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
