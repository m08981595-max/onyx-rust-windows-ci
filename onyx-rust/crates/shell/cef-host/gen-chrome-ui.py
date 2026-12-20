#!/usr/bin/env python3
"""يولّد chrome_ui_html.h من onyx-browser-ui.html حرفيًا."""
import hashlib, sys
src = open(sys.argv[1], 'rb').read()
assert b')ONYXHTML"' not in src
h = hashlib.sha256(src).hexdigest()
out = f'''// TEAM28: كود عبد الله نفسه حرفيًا (onyx-browser-ui.html)
// مضمّن كما هو بلا تعديل حرف واحد؛ الجسر JS يُحقن
// وقت التحميل من المضيف ولا يغيّر هذا النص.
// المصدر: ~/workspace/user/files/onyx-browser-ui.html
// sha256={h} bytes={len(src)}
// إعادة التوليد: python3 gen-chrome-ui.py <المسار>
#pragma once
namespace onyx::chrome_ui {{
inline const char kHtml[] = R"ONYXHTML({src.decode('utf-8')})ONYXHTML";
}}  // namespace onyx::chrome_ui
'''
open('chrome_ui_html.h', 'w').write(out)
print('ok', len(src), h)
