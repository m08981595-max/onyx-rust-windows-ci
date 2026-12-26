#!/usr/bin/env python3
"""بصمة مصدر قابلة لإعادة الإنتاج (MTRR-01).

المجموعة الموثقة: كل ملفات crates/shell بامتدادات
.cc/.h/.rs/.py/.sh (بما فيها cef-host وsrc) مضافًا
crates/shell/Cargo.toml، مرتبة بمسارها النسبي من
جذر المشروع. البصمة: SHA-256 على أسطر
"<relpath>\\0<sha256-hex للملف>\\n" بالترتيب نفسه.
تُستبعد المجلدات المخفية و__pycache__/target و*-shots
(خردة/لقطات لا مصدر). لا mtime ولا مسار مطلق ولا
ترتيب نظام ملفات، فإعادة
الحساب على الشجرة نفسها تعطي الناتج نفسه دائمًا.
الاستعمال: source-fingerprint.py [--list]
[--with-browser] [--full]

WSRR-08: بصمة shell وحدها تستبعد crates/browser
حيث يعيش JS إعادة تسمية المتجر نفسه، فلا تثبّت
مصدر الميزة كاملًا. --with-browser يضيف بصمة
ثانية قابلة لإعادة الإنتاج بالطريقة نفسها لمجموعة
browser (كل .rs تحت crates/browser مضافًا
Cargo.toml) وبصمة مركبة للمجموعتين؛ الافتراضي
بلا الخيار لا يتغير حتى تبقى بصمات الوثائق
السابقة قابلة للمقارنة.

WSFR-11: حتى المركبة تثبّت shell+browser فقط؛ لا
Cargo.lock ولا كريتات يعتمد عليها browser/shell
في مسار الحقن ولا وثائق. --full يضيف بصمة منتج
أوسع قابلة لإعادة الإنتاج: كل .rs تحت crates/*/
src وCargo.toml لكل كريت وجذر المشروع و
Cargo.lock نفسه، بالطريقة نفسها.

WSGR-07: كانت --full خارجها غير معلن build.rs
وملفات include_str!/include_bytes! وps1 والمثبت
وci وtools. صارت تشملها كلها: build.rs لكل
كريت، وكل هدف include_str!/include_bytes! في
.rs تحت crates/*/src (محلولًا نسبة لملفه،
فيشمل assets/ntp-coast-aerial.jpg.b64 و
bip39_english.txt)، وps1 مضيف CEF، وشجرة
installer (rs/toml/lock/ps1/json وقوالب
windows وico)، وci (yml/py)، وtools (py/yml/
json/toml/sh بلا __pycache__). الاستثناءات
الباقية معلنة في خرج --full نفسه
(full_excludes): الوثائق docs و*.md، و
reference/ وtarget/ واللقطات *-shots و
artifacts/ وqa/، وأصول assets الثنائية عدا
أهداف include. فهي بصمة مصدر منتج لا بصمة
توثيق ولا مرجع ولا بناء.

WSHR-05: وصف الاستثناء كان يخفي أصولًا غير
ثنائية خارج البصمة (assets/onyx-rust-icon.svg
ومولّداه generate-icon-vector.py و
make-ntp-background.py وملفات json) وأهداف
include في build.rs لا تُمسح. صارت --full تشمل
أصول assets النصية (.svg/.py/.json) كلها،
وتُمسح أهداف include_str!/include_bytes!/
include! في build.rs لكل كريت كما src، ووصف
الاستثناء صار يسمي الباقي بدقة: أصول assets
الثنائية (.png/.ico/.jpg/.webp) عدا أهداف
include منها.

WSIR-07: الوصف بقي ناقصًا (measure-*.json
وملف ترخيص bip39 والمجلدات المخفية وأهداف
include غير الحرفية وinstaller/build.rs).
صارت --full تشمل cef-host/*.json كلها
(measure-*/soak*/نتائج) وملفات .txt تحت
crates/*/src (bip39 وترخيصه)، وتُمسح أهداف
include في installer/build.rs وinstaller/src
كما الكريتات، ويُعدّ include غير الحرفي
(concat!/env!) ويُطبع عدده، والوصف المطبوع
يسمي كل باقٍ خارجها بدقة.

WSJR-09: الوصف فات crates/*/tests وexamples
وscreenshot في shell، وعدّ غير الحرفي التقط
concat!/env! وحدهما. صارت --full تشمل .rs في
tests/examples/benches لكل كريت و.png تحت
crates (عدا مخفي/-shots)، وتُمسح أهداف include
فيها، وعدّ غير الحرفي يلتقط أي include لا يبدأ
وسيطه بعلامة اقتباس (concat!/env!/ماكرو/ثابت).

IMMRRRRRR-01 (2026-12-25): ملفات نتائج cef-host
(*.json: measure-*/soak*/نتائج مجسات) خرجت من
--full بإعلان صريح هنا وفي full_excludes وعدّ
مطبوع، عكس إدخال WSIR-07. السبب: هي مخرجات
متجددة لا مصدر منتج، وإدخالها جعل أي تشغيلة
مجس تنحرف بالبصمة، وخدش مراجع كتب فوق
soak-results.json التاريخي (الأصلي ca1266e0…
غير مسترجع) فانحرفت full بلا تغيير كود.
اللقطات *-shots خارجة للسبب نفسه من قبل.
المجسات تكتب نتائجها افتراضيًا في خدش معزول
(onyx-probe-results في مجلد المؤقتات) ولا تكتب
فوق الشجرة إلا بمسار صريح بالبيئة. ملفات
النتائج التاريخية باقية في الشجرة شاهدًا،
خارج بصمة المصدر لا محذوفة ولا مدّعاة مصدرًا.
"""
import hashlib
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SHELL = os.path.abspath(os.path.join(HERE, ".."))
BROWSER = os.path.abspath(os.path.join(SHELL, "..", "browser"))
ROOT = os.path.abspath(os.path.join(SHELL, "..", ".."))
EXTS = {".cc", ".h", ".rs", ".py", ".sh"}


def file_set():
    out = []
    for base, dirs, names in os.walk(SHELL):
        dirs[:] = sorted(
            d for d in dirs
            if d != "__pycache__" and d != "target"
            and not d.startswith(".")
            and not d.endswith("-shots"))
        for name in names:
            if os.path.splitext(name)[1] in EXTS:
                out.append(os.path.join(base, name))
    out.append(os.path.join(SHELL, "Cargo.toml"))
    rel = sorted(os.path.relpath(p, ROOT) for p in out)
    return rel


def fingerprint(rel):
    h = hashlib.sha256()
    for r in rel:
        digest = hashlib.sha256(
            open(os.path.join(ROOT, r), "rb").read()).hexdigest()
        h.update(("%s\0%s\n" % (r, digest)).encode())
        if "--list" in sys.argv:
            print(r, digest)
    return h.hexdigest()


def browser_file_set():
    out = []
    for base, dirs, names in os.walk(BROWSER):
        dirs[:] = sorted(
            d for d in dirs
            if d != "__pycache__" and d != "target"
            and not d.startswith(".")
            and not d.endswith("-shots"))
        for name in names:
            if os.path.splitext(name)[1] == ".rs":
                out.append(os.path.join(base, name))
    out.append(os.path.join(BROWSER, "Cargo.toml"))
    return sorted(os.path.relpath(p, ROOT) for p in out)


INCLUDE_RE = re.compile(
    r'include(?:_str|_bytes)?!\(\s*"([^"]+)"\s*\)')

FULL_EXCLUDES = (
    "docs/ and *.md documentation, reference/, "
    "target/, *-shots/, artifacts*/, qa/, "
    "hidden dot-dirs/files (.* incl. .scratch-*), "
    "assets/ binary files (.png/.ico/.jpg/.webp/.b64) "
    "except include_str!/include_bytes!/include! "
    "targets (assets .svg/.py/.json are included), "
    "non-literal include targets (any include "
    "argument not starting with a quote: concat!/"
    "env!/macro/const, count printed as "
    "full_include_nonliteral), "
    "files outside crates/installer/ci/tools/assets/"
    "cef-host other than root Cargo.toml/Cargo.lock, "
    "__pycache__/, cef-host/*.json regenerable probe "
    "results (measure-*/soak*/results; outputs not "
    "source, IMMRRRRRR-01, count printed as "
    "full_excluded_cef_host_results; historical "
    "result files stay in tree outside the source "
    "fingerprint) (crates/*/src/*.txt incl. bip39 "
    "license, crates/*/tests|examples|benches/*.rs "
    "and crates/**/*.png outside hidden/-shots "
    "are included)")


def walk_files(top, exts):
    out = []
    for base, dirs, names in os.walk(top):
        dirs[:] = sorted(
            d for d in dirs
            if d != "__pycache__" and d != "target"
            and not d.startswith(".")
            and not d.endswith("-shots"))
        for fname in names:
            if os.path.splitext(fname)[1] in exts:
                out.append(os.path.join(base, fname))
    return out


def full_file_set():
    crates = os.path.join(ROOT, "crates")
    out = []
    rs_files = []
    for name in sorted(os.listdir(crates)):
        crate = os.path.join(crates, name)
        if not os.path.isdir(crate):
            continue
        rs_files.extend(walk_files(
            os.path.join(crate, "src"), {".rs"}))
        # WSJR-09: tests/examples/benches مصدر
        # منتج/إثبات لا خارج البصمة صامتًا، و.png
        # تحت crates (screenshot-slice1) كذلك.
        for sub in ("tests", "examples", "benches"):
            rs_files.extend(walk_files(
                os.path.join(crate, sub), {".rs"}))
        out.extend(walk_files(crate, {".png"}))
        for extra in ("Cargo.toml", "build.rs"):
            path = os.path.join(crate, extra)
            if os.path.exists(path):
                out.append(path)
    out.extend(rs_files)
    # WSGR-07/WSHR-05: أهداف include_str!/
    # include_bytes!/include! جزء من المصدر
    # المترجم وإن عاشت خارج src، في src وفي
    # build.rs لكل كريت معًا.
    build_rs = []
    for name in sorted(os.listdir(crates)):
        path = os.path.join(crates, name, "build.rs")
        if os.path.isfile(path):
            build_rs.append(path)
    # WSIR-07: installer/build.rs وinstaller/src
    # تُمسح أهداف include فيها كما الكريتات.
    installer_rs = walk_files(
        os.path.join(ROOT, "installer"), {".rs"})
    for rs in rs_files + build_rs + installer_rs:
        text = open(rs, encoding="utf-8",
                    errors="replace").read()
        for target in INCLUDE_RE.findall(text):
            path = os.path.normpath(
                os.path.join(os.path.dirname(rs), target))
            if os.path.isfile(path):
                out.append(path)
    # مضيف CEF وملفات shell غير src كما مجموعة shell،
    # زائد ps1 بناء Windows (WSGR-07).
    out.extend(os.path.join(ROOT, r) for r in file_set())
    out.extend(walk_files(
        os.path.join(SHELL, "cef-host"), {".ps1"}))
    # IMMRRRRRR-01: نتائج cef-host *.json مخرجات
    # متجددة خارج --full بإعلان وعدّ مطبوع (انظر
    # رأس الملف)؛ ملفات .txt في src الكريتات
    # (bip39 وترخيصه) داخل البصمة كما WSIR-07.
    for name in sorted(os.listdir(crates)):
        out.extend(walk_files(
            os.path.join(crates, name, "src"), {".txt"}))
    # المثبت وci وtools (WSGR-07): مصدر منتج
    # وتوزيع وبوابات، لا وثائقها *.md.
    out.extend(walk_files(
        os.path.join(ROOT, "installer"),
        {".rs", ".toml", ".lock", ".ps1", ".json",
         ".template", ".manifest", ".xml", ".ico"}))
    out.extend(walk_files(
        os.path.join(ROOT, "ci"), {".yml", ".py"}))
    out.extend(walk_files(
        os.path.join(ROOT, "tools"),
        {".py", ".yml", ".json", ".toml", ".sh"}))
    # WSHR-05: أصول assets النصية مصدر منتج
    # (أيقونة svg ومولّداتها وjson) لا ثنائيات.
    out.extend(walk_files(
        os.path.join(ROOT, "assets"),
        {".svg", ".py", ".json"}))
    out.append(os.path.join(ROOT, "Cargo.toml"))
    out.append(os.path.join(ROOT, "Cargo.lock"))
    rel = sorted(set(os.path.relpath(p, ROOT) for p in out))
    return rel


INCLUDE_NONLITERAL_RE = re.compile(
    r'include(?:_str|_bytes)?!\(\s*(?!")')

def include_nonliteral_count():
    crates = os.path.join(ROOT, "crates")
    files = []
    for name in sorted(os.listdir(crates)):
        for sub in ("src", "tests", "examples", "benches"):
            files.extend(walk_files(
                os.path.join(crates, name, sub), {".rs"}))
        path = os.path.join(crates, name, "build.rs")
        if os.path.isfile(path):
            files.append(path)
    files.extend(walk_files(
        os.path.join(ROOT, "installer"), {".rs"}))
    count = 0
    for rs in files:
        text = open(rs, encoding="utf-8",
                    errors="replace").read()
        count += len(INCLUDE_NONLITERAL_RE.findall(text))
    return count


def excluded_cef_host_results():
    host = os.path.join(SHELL, "cef-host")
    return sorted(n for n in os.listdir(host)
                  if n.endswith(".json")
                  and os.path.isfile(os.path.join(host, n)))


def main():
    rel = file_set()
    digest = fingerprint(rel)
    print("files=%d" % len(rel))
    print("source_sha256=" + digest)
    if "--with-browser" in sys.argv:
        browser_rel = browser_file_set()
        browser_digest = fingerprint(browser_rel)
        print("browser_files=%d" % len(browser_rel))
        print("browser_source_sha256=" + browser_digest)
        combined = fingerprint(sorted(rel + browser_rel))
        print("combined_files=%d" % (len(rel) + len(browser_rel)))
        print("combined_source_sha256=" + combined)
    if "--full" in sys.argv:
        full_rel = full_file_set()
        print("full_files=%d" % len(full_rel))
        print("full_source_sha256=" + fingerprint(full_rel))
        print("full_excludes=" + FULL_EXCLUDES)
        print("full_include_nonliteral=%d"
              % include_nonliteral_count())
        print("full_excluded_cef_host_results=%d"
              % len(excluded_cef_host_results()))
        lock = open(os.path.join(ROOT, "Cargo.lock"), "rb").read()
        print("cargo_lock_sha256=" + hashlib.sha256(lock).hexdigest())
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
