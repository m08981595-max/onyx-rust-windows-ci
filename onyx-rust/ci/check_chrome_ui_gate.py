#!/usr/bin/env python3
"""ONYX RUST CI gate: Abdullah's chrome UI must be in the Windows package.

TEAM29 device incident: the shipped Windows package contained only the
temporary egui shell (crates/shell/src/main.rs); Abdullah's literal UI
(onyx-browser-ui.html, embedded as crates/shell/cef-host/chrome_ui_html.h
and used by stage7_host.cc on Linux) was absent, yet every CI step was
green. This gate makes that state fail loudly.

Checks (any failure -> exit 2, every failure printed):
  --source <chrome_ui_html.h> [--host <stage7_host.cc>]
      Header exists, its embedded HTML matches the sha256/bytes pinned
      in its own header comment, all UI markers are in the HTML, and
      the host source includes the header and uses onyx::chrome_ui::kHtml.
  --binary <exe> (repeatable)
      Every UI marker is present as UTF-8 bytes in the binary, and the
      temporary-shell marker is absent. This is the file the shortcut
      opens (onyx-rust.exe), so the UI must live in it, not beside it.
  --package <OnyxRustSetup.exe> (repeatable)
      Same marker check on the single-file installer (its payload
      overlay is uncompressed, so embedded UI bytes are visible).
  --require-c-path <path> (repeatable)
      Path is the confirmed default install location on C:
      C:/Users/<user>/AppData/Local/ONYX/ONYX-RUST/... (Abdullah
      confirmed the default path on C; D:/redirected roots fail).

Markers are distinctive fragments of onyx-browser-ui.html. If the UI is
ever compressed/encoded in the binary this gate must be taught the new
encoding explicitly; silently dropping markers is not allowed.
Keep MARKERS in sync with installer/windows/build-windows.ps1.
"""
from __future__ import annotations

import argparse
import hashlib
import re
import sys
from pathlib import Path

MARKERS = [
    "<title>Onyx Rust – Browser Chrome</title>",
    "--cream:#efe4c4",
    "--gold:#f5c23d",
    'class="tabbar"',
    'class="omnibox"',
    'ONYX RUST <svg class="i"><use href="#diamond"/>',
]

# Temporary egui shell identity (crates/shell/src/main.rs). Its presence
# in the shipped exe means the wrong UI is being installed.
FORBIDDEN_MARKERS = [
    "Core slice 1 shell — Chromium engine not wired yet",
]

C_DEFAULT_RE = re.compile(
    r"^C:[\\]Users[\\][^\\]+[\\]AppData[\\]Local[\\]ONYX[\\]ONYX-RUST([\\].*)?$",
    re.IGNORECASE,
)


def check_source(header: Path, host: Path | None, failures: list[str]) -> None:
    if not header.is_file():
        failures.append(f"source: chrome UI header missing: {header}")
        return
    text = header.read_text(encoding="utf-8", errors="replace")
    m = re.search(r"sha256=([0-9a-f]{64}) bytes=(\d+)", text)
    raw = re.search(r'R"ONYXHTML\((.*)\)ONYXHTML"', text, re.DOTALL)
    if not m or not raw:
        failures.append(
            f"source: {header} lacks pinned sha256/bytes or ONYXHTML raw string"
        )
        return
    html = raw.group(1).encode("utf-8")
    digest = hashlib.sha256(html).hexdigest()
    if digest != m.group(1) or len(html) != int(m.group(2)):
        failures.append(
            f"source: embedded HTML drifted from pinned hash "
            f"(pinned {m.group(1)[:12]}…/{m.group(2)}B, "
            f"actual {digest[:12]}…/{len(html)}B); regenerate with "
            f"gen-chrome-ui.py from Abdullah's onyx-browser-ui.html"
        )
    for marker in MARKERS:
        if marker.encode("utf-8") not in html:
            failures.append(f"source: marker missing from embedded HTML: {marker!r}")
    if host is not None:
        if not host.is_file():
            failures.append(f"source: host source missing: {host}")
        else:
            # stage7 host was split into multiple translation units
            # (stage7_*.cc/.h); scan the whole unit set beside --host.
            host_text = host.read_text(encoding="utf-8", errors="replace")
            for sibling in sorted(host.parent.glob("stage7_*")):
                if sibling != host and sibling.suffix in (".cc", ".h"):
                    host_text += sibling.read_text(encoding="utf-8", errors="replace")
            if '#include "chrome_ui_html.h"' not in host_text:
                failures.append(f'source: {host} does not #include "chrome_ui_html.h"')
            if "onyx::chrome_ui::kHtml" not in host_text:
                failures.append(f"source: {host} does not use onyx::chrome_ui::kHtml")
    if not failures:
        print(f"PASS source: {header} (sha256 {digest[:12]}…, {len(html)} bytes, "
              f"{len(MARKERS)} markers)")


def check_binary(path: Path, kind: str, failures: list[str]) -> None:
    if not path.is_file():
        failures.append(f"{kind}: file missing: {path}")
        return
    data = path.read_bytes()
    missing = [mk for mk in MARKERS if mk.encode("utf-8") not in data]
    for marker in missing:
        failures.append(
            f"{kind}: Abdullah chrome UI marker absent from {path.name}: {marker!r}"
        )
    for marker in FORBIDDEN_MARKERS:
        if marker.encode("utf-8") in data:
            failures.append(
                f"{kind}: {path.name} contains the temporary egui shell "
                f"({marker!r}); this is not Abdullah's UI"
            )
    if not missing:
        print(f"PASS {kind}: {path} ({len(data)} bytes, all {len(MARKERS)} "
              f"chrome UI markers present)")


def check_c_path(path: str, failures: list[str]) -> None:
    if C_DEFAULT_RE.match(path.strip()):
        print(f"PASS c-path: {path}")
    else:
        failures.append(
            f"c-path: install path is not the confirmed default on C: "
            f"(C:/Users/<user>/AppData/Local/ONYX/ONYX-RUST/...): {path}"
        )


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--source", type=Path)
    ap.add_argument("--host", type=Path)
    ap.add_argument("--binary", type=Path, action="append", default=[])
    ap.add_argument("--package", type=Path, action="append", default=[])
    ap.add_argument("--require-c-path", action="append", default=[])
    args = ap.parse_args()

    if not (args.source or args.binary or args.package or args.require_c_path):
        ap.error("nothing to check: pass --source/--binary/--package/--require-c-path")

    failures: list[str] = []
    if args.source:
        check_source(args.source, args.host, failures)
    for path in args.binary:
        check_binary(path, "binary", failures)
    for path in args.package:
        check_binary(path, "package", failures)
    for path in args.require_c_path:
        check_c_path(path, failures)

    if failures:
        print(f"CHROME-UI GATE FAIL ({len(failures)} problem(s)):")
        for failure in failures:
            print(f"  FAIL {failure}")
        return 2
    print("CHROME-UI GATE PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
