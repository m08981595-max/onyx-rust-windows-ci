#!/usr/bin/env bash
# ONYX RUST — بناء مضيف CEF الحقيقي (stage7 + واجهة عبد الله
# حرفيًا chrome_ui_html.h) لـWindows محليًا cross بـmingw-w64،
# للإثبات وقياس الحجم. البناء الرسمي الأول على GitHub Windows
# بـMSVC (build-windows-cef.ps1)؛ هذا لا يثبّت ولا يلمس جهازًا.
#
# نموذج sandbox (CEF >= M138): المضيف DLL يصدّر RunWinMain،
# وonyx-rust.exe هو bootstrap.exe الرسمي معادًا تسميته يحمّل
# onyx-rust.dll ويمرر sandbox_info. لا no_sandbox في التوزيع.
#
# يحتاج: CEF Windows رسمي مفكوك في $CEF_WIN (افتراضي
# ~/.cache/cef-windows/std، إصدار 158.0.7 كإثبات Linux)،
# mingw-w64 g++، وlibonyx_rust_shell.a لهدف windows-gnu.
set -euo pipefail
if [ "${ONYX_DISTRIBUTION:-}" = "1" ] && [ "${ONYX_ALLOW_NO_SANDBOX:-}" = "1" ]; then
  echo "SANDBOX_GATE_REJECTED: distribution build refuses ONYX_ALLOW_NO_SANDBOX=1" >&2
  exit 2
fi
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
CEF_WIN="${CEF_WIN:-$HOME/.cache/cef-windows/std}"
OUT="${OUT:-$HOME/.cache/onyx-cef-win/payload}"
OBJ="${OBJ:-$HOME/.cache/onyx-cef-win/obj}"
CXX="${CXX:-x86_64-w64-mingw32-g++}"
AR="${AR:-x86_64-w64-mingw32-ar}"
DLLTOOL="${DLLTOOL:-x86_64-w64-mingw32-dlltool}"
RUST_LIB="${RUST_LIB:-$ROOT/target/x86_64-pc-windows-gnu/release/libonyx_rust_shell.a}"
grep -q '158.0.7+g8900448+chromium-158.0.8127.108' "$CEF_WIN/include/cef_version.h"
test -f "$RUST_LIB"
mkdir -p "$OUT/locales" "$OBJ/wrapper" "$OBJ/shim"
# mingw headers are lowercase; CEF includes <Softpub.h>.
printf '#pragma once\n#include <softpub.h>\n' > "$OBJ/shim/Softpub.h"

# libcef_dll_wrapper من سورس التوزيعة الرسمية نفسها.
if [ ! -f "$OBJ/libcef_dll_wrapper.a" ]; then
  # mingw wintrust.h lacks WINTRUST_SIGNATURE_SETTINGS (newer SDK);
  # cef_certificate_util_win.cc is unused by the host, excluded in
  # the mingw cross build only. MSVC CI builds the full wrapper.
  (cd "$CEF_WIN" && find libcef_dll -name '*.cc' ! -name 'cef_certificate_util_win.cc' -print0 |
    xargs -0 -P "${JOBS:-4}" -I{} sh -c '
      o="'"$OBJ"'/wrapper/$(echo {} | tr / _).o"
      [ -f "$o" ] || "'"$CXX"'" -std=c++20 -O2 -DNDEBUG -DWRAPPING_CEF_SHARED \
        -DCEF_API_VERSION=CEF_API_VERSION_LAST -DUNICODE -D_UNICODE -include cstdint -I'"$OBJ"'/shim -I. -c {} -o "$o"')
  "$AR" rcs "$OBJ/libcef_dll_wrapper.a" "$OBJ"/wrapper/*.o
fi

# مكتبة استيراد libcef لـmingw من libcef.lib الرسمية (COFF).
if [ ! -f "$OBJ/libcef.dll.a" ]; then
  cp "$CEF_WIN/Release/libcef.lib" "$OBJ/libcef.dll.a"
fi

"$CXX" -std=c++20 -O2 -DNDEBUG -DWRAPPING_CEF_SHARED \
  -DCEF_API_VERSION=CEF_API_VERSION_LAST -DUNICODE -D_UNICODE \
  -I"$CEF_WIN" -I"$HERE" -shared \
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
  "$OBJ/libcef_dll_wrapper.a" \
  -L"$OBJ" -lcef \
  "$RUST_LIB" \
  -static -static-libgcc -static-libstdc++ \
  -lws2_32 -lbcrypt -lcrypt32 -lsecur32 -lncrypt -lole32 -loleaut32 \
  -luuid -lwinmm -lversion -lshlwapi -liphlpapi -lpsapi -ldbghelp \
  -lsetupapi -lcfgmgr32 -lpowrprof -lsynchronization -lntdll -luserenv -ladvapi32 -luser32 -lgdi32 -lshell32 \
  -o "$OUT/onyx-rust.dll"

cp "$CEF_WIN/Release/bootstrap.exe" "$OUT/onyx-rust.exe"
for f in chrome_elf.dll d3dcompiler_47.dll dxcompiler.dll libcef.dll \
         v8_context_snapshot.bin vk_swiftshader.dll \
         vk_swiftshader_icd.json vulkan-1.dll; do
  cp "$CEF_WIN/Release/$f" "$OUT/$f"
done
for f in chrome_100_percent.pak chrome_200_percent.pak icudtl.dat \
         resources.pak; do
  cp "$CEF_WIN/Resources/$f" "$OUT/$f"
done
cp "$CEF_WIN"/Resources/locales/*.pak "$OUT/locales/"
cp "$CEF_WIN/LICENSE.txt" "$OUT/CEF-LICENSE.txt"

echo "built $OUT"
find "$OUT" -type f | wc -l
du -sb "$OUT"
stat -c '%s %n' "$OUT/onyx-rust.exe" "$OUT/onyx-rust.dll" "$OUT/libcef.dll"
