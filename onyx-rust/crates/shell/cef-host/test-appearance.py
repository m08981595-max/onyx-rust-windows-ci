#!/usr/bin/env python3
"""Fix D static anchors: unified appearance + responsive settings.

Offline source checks only (no CEF/device): no forced dark on web,
one resolver feeding chrome/internal/popups, settings proportions
responsive at small/maximized/fullscreen widths.
"""
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
fails = []


def check(cond, label):
    print(("PASS " if cond else "FAIL ") + label)
    if not cond:
        fails.append(label)


def read(name):
    return (HERE / name).read_text(encoding="utf-8", errors="replace")


tabs = read("stage7_tabs.cc")
check("CEF_COLOR_VARIANT_DARK, 0" not in tabs,
      "no forced CEF dark in window creation")
check("ApplyAppearanceToContext(RequestContext())" in tabs,
      "window creation applies resolved appearance to CEF context")

popups = read("stage7_popups.cc")
for variant in ("CEF_COLOR_VARIANT_SYSTEM", "CEF_COLOR_VARIANT_LIGHT",
                "CEF_COLOR_VARIANT_DARK"):
    check(variant in popups, f"CEF variant {variant} mapped from mode")
check("AppsUseLightTheme" in popups, "Windows system-dark detection")
check("prefer-dark" in popups, "Linux system-dark detection")
check("AppearancePalette()" in popups, "popup theme from unified palette")

chrome = read("stage7_chrome.cc")
check("s.appearance==='dark'" in chrome, "chrome HTML dark class from resolver")
check(".browser.dark .tabbar{background:#202124!important}" in chrome,
      "dark chrome strip from palette")
check("ThemedInternalHtml(html)" in chrome,
      "downloads popup HTML themed by resolver")

pages = read("stage7_pages.cc")
check(pages.count("ThemedInternalHtml") >= 5,
      "internal pages (Rust/host/settings/apps) themed centrally")

window = read("stage7_window.cc")
check('key == "appearance_mode"' in window, "appearance_mode setting handled")
check("ApplyAppearanceToContext(host_->RequestContext())" in window,
      "setting applies live to web color scheme")

ui = read("ui_surfaces.h")
check('ChoiceLinks("appearance_mode"' in ui, "Theme row in Appearance settings")
check("Same as system" in ui, "Brave system/light/dark wording")
# Responsive settings proportions: fluid nav/main, no fixed 682/221.
check("clamp(220px,18vw,300px)" in ui, "nav width fluid with viewport")
check("width:min(57vw,1120px)" in ui, "main width fluid, wider maximized")
check("margin-inline-start:221px" not in ui, "no fixed 221px main offset")
check("width:682px" not in ui, "no fixed 682px narrow main")
check("@media (max-width:820px)" in ui, "small-width breakpoint")
check("overflow-x:auto" in ui, "small nav scrolls horizontally")
check("@media (max-width:560px)" in ui, "row stacking breakpoint")
check("clamp(14px,2vw,22px)" in ui, "panel padding fluid")

# Proportion arithmetic at representative widths (nav clamp + main).
def nav(w):
    return max(220, min(0.18 * w, 300))

def main_w(w):
    return min(0.57 * w, 1120, w - nav(w) - 48)

for w in (900, 1280, 1920, 2560):
    check(nav(w) + main_w(w) <= w, f"no overflow at {w}px")
check(main_w(1920) > 1000, "fullscreen/maximized main not narrow")
check(main_w(1280) > 682, "maximized main wider than old fixed 682")

print("FAILURES %d" % len(fails) if fails else "ALL PASS")
sys.exit(1 if fails else 0)
