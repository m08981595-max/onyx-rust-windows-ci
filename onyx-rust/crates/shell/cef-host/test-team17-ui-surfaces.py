#!/usr/bin/env python3
"""TEAM17: أسطح إعدادات/NTP/Shields — فحص مصدر + حدود نطاق.

يثبت: الأسطح في ui_surfaces.h (نطاق منفصل عن chrome)، هوية
سوداء/ذهبية، قياسات Brave (بحث 540، بلاطة 72x107، أيقونة 56،
نصف قطر بحث 12)، RTL منطقي وresponsive بلا قص، وثيم Shields
الكامل قبل الإظهار. اللقطات الحية عبر capture-visual.py.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
surfaces = open(os.path.join(HERE, "ui_surfaces.h")).read()
import glob as _glob
host = "".join(open(f).read() for f in sorted(_glob.glob(os.path.join(HERE, "stage7_*")))
               if f.endswith((".cc", ".h")))
fails = []


def check(name, cond):
    print(("PASS " if cond else "FAIL ") + name)
    if not cond:
        fails.append(name)


# نطاق منفصل: الأسطح خارج ملف chrome إلا سطر include
check("include ui_surfaces.h", '#include "ui_surfaces.h"' in host)
check("SettingsHtml not in host", "static std::string SettingsHtml" not in host)
check("StartPageHtml not in host", "static std::string StartPageHtml" not in host)
check("surfaces own both", "SettingsHtml" in surfaces and "StartPageHtml" in surfaces)

# قياسات مصدر Brave
for token in ("max-width:540px", "width:72px;height:107px",
              "width:56px;height:56px;border-radius:16px",
              "border-radius:12px;background:", "font-size:68px",
              "width:256px", "max-width:680px"):
    check(f"measure {token}", token in surfaces)

# هوية سوداء/ذهبية لا مفاتيح بيضاء
check("gold switch on", ".switch.on{background:#ffcc00" in surfaces)
check("gold choice sel", ".choice.sel{background:#ffcc00" in surfaces)
check("no white switch", ".switch.on{background:#fff" not in surfaces)
check("gold focus", "outline:2px solid #ffcc00" in surfaces)

# RTL بلا زحمة/قص: منطقي + responsive + لف اختيارات
for token in ("inset-inline-start", "inset-inline-end", "@media (max-width:820px)",
              "@media (max-width:560px)", "@media (max-width:900px)",
              "flex-wrap:wrap", "overflow-wrap:anywhere", "min-width:0",
              "direction:ltr"):
    check(f"rtl/responsive {token}", token in surfaces)
check("no physical left/right in surfaces",
      "left:" not in surfaces and "right:" not in surfaces)

# Shields: ثيم كامل قبل Show + ألوان صفوف حقيقية + ذهبي
_pop = open(os.path.join(HERE, "stage7_popups.h")).read()
popup = _pop[_pop.index("class ShieldsPopup"):_pop.index("class GroupEditorPopup")]
check("shields ApplyOnyxTheme", "ApplyOnyxTheme(window);" in popup)
check("theme before Show", popup.index("ApplyOnyxTheme(window);") < popup.index("window->Show();"))
check("row color fg", "SetEnabledTextColors(fg)" in popup)
check("gold count/site", popup.count("color::kAccent") >= 3)
check("fingerprint row", "حماية البصمة" in popup)
check("panel 380 wide (TEAM18 image)", "CefSize(380, height)" in popup)

print(f"{'ALL PASS' if not fails else 'FAILURES: ' + ', '.join(fails)}")
sys.exit(1 if fails else 0)
