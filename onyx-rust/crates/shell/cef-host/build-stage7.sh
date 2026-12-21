#!/usr/bin/env bash
# بناء مضيف مرحلة 1 (CEF Views) محليًا على Linux للإثبات.
# التوزيعة من تجربة المحرك (ENGINE-SPIKE-CEF-AR.md)؛ لا تنزيل هنا.
set -euo pipefail
# بوابة توزيع صريحة (TEAM7-HOST): بناء توزيع مع طلب
# تعطيل sandbox يفشل هنا، والمضيف نفسه يرفض الإقلاع
# بهذا الجمع (sandbox_gate.h). الافتراضي sandbox مفعّلة.
if [ "${ONYX_DISTRIBUTION:-}" = "1" ] && [ "${ONYX_ALLOW_NO_SANDBOX:-}" = "1" ]; then
  echo "SANDBOX_GATE_REJECTED: distribution build refuses ONYX_ALLOW_NO_SANDBOX=1" >&2
  exit 2
fi
CEF_WORK="${CEF_WORK:-$HOME/.cache/cef-spike-work}"
CEF_STD="$CEF_WORK/std"
RUN_DIR="$CEF_WORK/run"
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="${OUT:-$RUN_DIR/onyx-stage7}"
CXX="${CXX:-clang++-23}"
ROOT="$(cd "$HERE/../../.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
(cd "$ROOT" && cargo build -p onyx-rust-shell --offline --lib --release)
"$CXX" -std=c++20 -O2 -DNDEBUG \
  -I"$CEF_STD" -DWRAPPING_CEF_SHARED \
  "$HERE/stage7_host.cc" \
  "$HERE/stage7_icon.cc" \
  "$HERE/stage7_util.cc" \
  "$HERE/stage7_pages.cc" \
  "$HERE/stage7_popups.cc" \
  "$HERE/stage7_fetch.cc" \
  "$HERE/stage7_window.cc" \
  "$HERE/stage7_tabs.cc" \
  "$HERE/stage7_nav.cc" \
  "$HERE/stage7_wallet.cc" \
  "$HERE/stage7_chrome.cc" \
  "$HERE/stage7_menus.cc" \
  "$HERE/stage7_session.cc" \
  "$HERE/stage7_client.cc" \
  "$HERE/stage7_render.cc" \
  "$CEF_WORK/libcef_dll_wrapper.a" \
  -L"$RUN_DIR" -lcef -Wl,-rpath,'$ORIGIN' \
  "$ROOT/target/release/libonyx_rust_shell.a" \
  $(pkg-config --cflags --libs pangocairo) -ldl -lpthread -lm -o "$OUT"
echo "built $OUT"
