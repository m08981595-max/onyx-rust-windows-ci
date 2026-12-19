#!/usr/bin/env bash
# بناء مضيف PDF المعزول (TEAM12-PDF) محليًا على Linux.
# لا Rust هنا: القرار النقي في crates/shell/src/pdf_viewer.rs
# والمضيف يثبت مسار عارض CEF/Chromium الحقيقي وحده.
set -euo pipefail
if [ "${ONYX_DISTRIBUTION:-}" = "1" ] && [ "${ONYX_ALLOW_NO_SANDBOX:-}" = "1" ]; then
  echo "SANDBOX_GATE_REJECTED: distribution build refuses ONYX_ALLOW_NO_SANDBOX=1" >&2
  exit 2
fi
CEF_WORK="${CEF_WORK:-$HOME/.cache/cef-spike-work}"
CEF_STD="$CEF_WORK/std"
RUN_DIR="$CEF_WORK/run"
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="${OUT:-$RUN_DIR/onyx-pdf}"
CXX="${CXX:-clang++-23}"
"$CXX" -std=c++20 -O2 -DNDEBUG \
  -I"$CEF_STD" -DWRAPPING_CEF_SHARED \
  "$HERE/pdf_host.cc" \
  "$CEF_WORK/libcef_dll_wrapper.a" \
  -L"$RUN_DIR" -lcef -Wl,-rpath,'$ORIGIN' \
  -ldl -lpthread -lm -o "$OUT"
echo "built $OUT"
