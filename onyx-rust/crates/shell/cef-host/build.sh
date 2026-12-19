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
OUT="${OUT:-$RUN_DIR/onyx-stage1}"
CXX="${CXX:-clang++-23}"
"$CXX" -std=c++20 -O2 -DNDEBUG \
  -I"$CEF_STD" -DWRAPPING_CEF_SHARED \
  "$HERE/stage1_host.cc" \
  "$CEF_WORK/libcef_dll_wrapper.a" \
  -L"$RUN_DIR" -lcef -Wl,-rpath,'$ORIGIN' \
  -ldl -lpthread -o "$OUT"
echo "built $OUT"
