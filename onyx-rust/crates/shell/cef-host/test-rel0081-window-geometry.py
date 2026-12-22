#!/usr/bin/env python3
from pathlib import Path
root=Path(__file__).parent
window=(root/'stage7_window.h').read_text()
tabs=(root/'stage7_tabs.cc').read_text()
host=(root/'stage7_host.h').read_text()
checks={
 'cef_display included':'views/cef_display.h' in host,
 'primary work area':'CefDisplay::GetPrimaryDisplay()' in window and 'GetWorkArea()' in window,
 'centered bounds':'work.x + (work.width - width) / 2' in window and 'work.y + (work.height - height) / 2' in window,
 'no hardcoded origin':'return CefRect(0, 0, g_opt.width, g_opt.height)' not in window,
 'initial bounds logged':'WINDOW_INITIAL_BOUNDS' in window,
 'bounds nudge and restore':'bounds.width + 1' in tabs and 'window->SetBounds(bounds);' in tabs,
 'window layout invalidated':'window->InvalidateLayout();' in tabs and 'window->Layout();' in tabs,
 'chrome invalidated':'chrome().chrome_view_->InvalidateLayout();' in tabs,
 'content invalidated':'content_->InvalidateLayout();' in tabs,
 'browser repaint':'WasResized();' in tabs and 'Invalidate(PET_VIEW);' in tabs,
 'first render logged':'WINDOW_FIRST_RENDER_INVALIDATED' in tabs,
 'invalidation after native show':tabs.index('ShowWindow(hwnd')<tabs.index('WINDOW_FIRST_RENDER_INVALIDATED')<tabs.index('Log("WINDOW_VISIBILITY"'),
}
for name,ok in checks.items(): print(('PASS' if ok else 'FAIL'),name)
raise SystemExit(0 if all(checks.values()) else 1)
