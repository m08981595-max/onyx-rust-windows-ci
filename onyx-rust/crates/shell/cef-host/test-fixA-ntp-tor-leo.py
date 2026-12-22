#!/usr/bin/env python3
"""FIX-A static checks (offline, no device): NTP search goes to the
chosen search engine (not Leo/private temporary page), Tor menu is
honestly labelled + disabled (no fake private Tor window), Leo labels
are interface-only, and NTP/Leo/search surfaces are responsive
(small / maximized / fullscreen proportions, not fixed sizes).
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
HOST = ROOT / "crates/shell/cef-host"
BROWSER = ROOT / "crates/browser/src"

failures = []


def check(name, cond):
    print(("PASS " if cond else "FAIL ") + name)
    if not cond:
        failures.append(name)


def read(p):
    return p.read_text(encoding="utf-8")


surfaces = read(HOST / "ui_surfaces.h")
menus = read(HOST / "stage7_menus.cc")
tabs = read(HOST / "stage7_tabs.cc")
util = read(HOST / "stage7_util.cc")
host_h = read(HOST / "stage7_host.h")
pages_cc = read(HOST / "stage7_pages.cc")
leo_rs = read(BROWSER / "pages_stage7/pages.rs")
search_rs = read(BROWSER / "pages_stage7/render.rs")
start_rs = read(BROWSER / "start_page.rs")

# --- NTP search -> chosen engine, never Leo ---
check("ntp form action is chosen engine (SearchAction)",
      'g_profile.SearchAction()' in surfaces)
check("ntp form does not post to Leo",
      'action=\\"onyx://leo\\"' not in surfaces)
check("ntp placeholder names chosen engine",
      'Search with ' in surfaces and 'ابحث بـ ' in surfaces)
check("ntp no Ask-anything Leo placeholder",
      "Ask anything" not in surfaces)
check("private+unset honest chooser note, no dead set links in private branch",
      "private-window search will then use that chosen engine" in surfaces)
check("ChosenSearchUrl helper declared+defined",
      "ChosenSearchUrl" in host_h and "std::string ChosenSearchUrl" in util)
check("ChosenSearchUrl empty when no engine chosen",
      "g_profile.search_engine.empty()" in util)
check("onyx://search?q redirects to chosen engine in both tab paths",
      tabs.count("ChosenSearchUrl(params[\"q\"])") == 2)
check("host no longer intercepts search with search-decide service",
      '"search-decide"' not in tabs)

# --- Tor honest label / disabled / no fake window ---
check("tor menu label honest not-available",
      "Tor window — not available yet" in menus
      and "نافذة Tor — غير متاحة بعد" in menus)
check("tor menu item disabled",
      "model->SetEnabled(kMenuTorWindow, false)" in menus)
check("tor fake label gone",
      "New private window with Tor" not in menus)
check("tor accelerator removed",
      "SetAccelerator(kMenuTorWindow" not in menus)
check("tor handler opens no private window",
      'ShellWindow(true, {{"onyx://tor"' not in menus
      and "TOR_UNAVAILABLE" in menus)

# --- Leo honest interface-only labels ---
check("menu leo label interface-only",
      "ONYX Assistant (interface only)" in menus)
check("apps tile leo interface-only",
      "Interface only — your model" in pages_cc and "Leo AI" not in pages_cc)
check("settings leo row interface-only",
      "ONYX Assistant (interface only)" in surfaces)
check("leo page honest no-service claim kept",
      "واجهة فقط" in leo_rs and "لا خدمة مساعد ONYX" in leo_rs)
check("leo chat+composer before config/settings",
      leo_rs.index("leo-chat") < leo_rs.index("leo-composer")
      < leo_rs.index("ضبط نموذجك"))

# --- Responsive: small / short / maximized-fullscreen, not fixed ---
for name, text in [("ntp host", surfaces), ("ntp rust", start_rs),
                   ("leo", leo_rs), ("search", search_rs)]:
    check(f"{name} small-window breakpoint", "max-width:640px" in text.replace(" ", "")
          or "max-width: 640px" in text)
    check(f"{name} wide/fullscreen breakpoint", "min-width:1600px" in text.replace(" ", "")
          or "min-width: 1600px" in text)
check("ntp host short-height breakpoint", "max-height:640px" in surfaces)
check("ntp rust short-height breakpoint", "max-height: 640px" in start_rs)
check("leo fluid column + sticky composer",
      "width:min(760px,100%)" in leo_rs and "position:sticky" in leo_rs)
check("search fluid column", "width:min(680px,100%)" in search_rs)
check("ntp search form fluid width", "max-width:560px" in surfaces
      and "min(568px, 100%)" in start_rs)

print(f"\n{len(failures)} FAIL" if failures else "\nALL PASS")
sys.exit(1 if failures else 0)
