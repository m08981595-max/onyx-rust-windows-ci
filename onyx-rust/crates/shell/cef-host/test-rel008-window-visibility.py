#!/usr/bin/env python3
from pathlib import Path
src=(Path(__file__).parent/'stage7_tabs.cc').read_text()
checks={
 'visibility sampled before Show':'visible_before_show = window->IsVisible()' in src,
 'CEF Show retained':'window->Show();' in src,
 'native fallback Windows-only':'#ifdef _WIN32' in src and 'ShowWindow(hwnd, SW_SHOWNORMAL)' in src,
 'fallback conditional':'if (!visible_after_show)' in src,
 'foreground after native show':'SetForegroundWindow(hwnd)' in src,
 'visibility logged':'Log("WINDOW_VISIBILITY"' in src,
 'activate only when visible':'if (visible_after_show) window->Activate();' in src,
 'order Show<fallback<log<activate':src.index('window->Show();')<src.index('ShowWindow(hwnd')<src.index('Log("WINDOW_VISIBILITY"')<src.index('window->Activate();'),
}
for name,ok in checks.items(): print(('PASS' if ok else 'FAIL'),name)
raise SystemExit(0 if all(checks.values()) else 1)
