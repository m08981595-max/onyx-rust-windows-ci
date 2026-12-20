# مثبت ONYX RUST — مثبت حقيقي لكل مستخدم (TEAM29)

ملف واحد `OnyxRustSetup.exe`: ثنائي المثبّت وبداخله حزمة مضمّنة
(المتصفح `onyx-rust.exe` + الأيقونة المعتمدة + `onyx-rust-win-host.exe`
إن وُجد) ببصمات SHA-256 تُفحص قبل أي كتابة. الأيقونة المعتمدة
مضمّنة أيضًا في موارد setup.exe نفسه (build.rs) مع معلومات إصدار
وmanifest ‏asInvoker. التوثيق الكامل: `../docs/TEAM29-INSTALLER-AR.md`.

- تثبيت **لكل مستخدم فقط** بلا صلاحيات مدير/UAC في
  `%LOCALAPPDATA%\ONYX\ONYX-RUST\Application\`، ونسخة المثبّت في
  `Application\<version>\setup.exe` لخدمة إلغاء التثبيت.
- اختصارا سطح مكتب وقائمة ابدأ بالأيقونة المعتمدة، ومدخل إلغاء
  تثبيت HKCU بهوية ONYX RUST.
- إلغاء نظيف يمسح ما أنشأه المثبّت فقط ويحفظ `User Data`
  افتراضيًا (`--delete-profile` لحذفها صراحة). كل حذف متكرر يمر
  بحارس يرفض أي مسار خارج جذرنا ويرفض مسارات Brave/Chrome صراحة.
- لا حذف/استبدال Brave/Chrome، لا نقل/استيراد بيانات، لا تثبيت
  نظامي، لا مهام تحديث، لا خدمات، لا تسجيل متصفح افتراضي، لا DRM
  — لا يُدّعى ما لم يُبنَ. غير موقّع (`signed=false`).

## الملفات

- `src/lib.rs` — خطة التوأم النقية + منطق الحزمة الحقيقي:
  SHA-256 نقية، ترميز/فك overlay، رفض العبث والهروب، حراس الحذف.
- `src/main.rs` — الأوضاع: تثبيت/إلغاء/`--dry-run`/`--inspect`/
  `--self-test`/`--make-installer` (تغليف الحزمة، أي نظام).
- `src/windows_exec.rs` — تنفيذ ويندوز: مجلدات معروفة، اختصارات
  COM ‏(IShellLinkW)، تسجيل HKCU، إلغاء عبر نسخة مؤقتة في %TEMP%.
- `build.rs` — تضمين الأيقونة/الإصدار/manifest في setup.exe
  ‏(rc.exe أو windres؛ غيابهما تحذير صريح وCI يفشل إن غابت الأيقونة).
- `tests/` — 23 اختبارًا نقيًا (خطة + حزمة/حراس).
- `windows/build-windows.ps1` — يبني المثبّت ويغلّف
  `OnyxRustSetup.exe` + zip + `payload-manifest.json` + `SHA256SUMS.txt`؛
  يرفض بلا ثنائي متصفح حقيقي أو أيقونة مخالفة؛ يدعم `-WhatIf`.
- `windows/install-onyx-rust.ps1` / `uninstall-onyx-rust.ps1` —
  مساعدا تطوير/CI بنفس المسارات والهوية، `-WhatIf` للفحص الجاف.
- `windows/test-windows.ps1` — فحوص runner: parse، cargo، رفضات،
  WhatIf؛ `-PackageSmoke` يبني الحزمة ويفحصها؛ `-RealInstall`
  يثبّت فعليًا ويشغّل ويلغي مع حراس Brave/Chrome وبيانات المستخدم.

## فحص محلي

```sh
CARGO_TARGET_DIR=/tmp/onyx-installer-target cargo test -j2 --offline
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
# بناء ويندوز من لينكس (فحص ترجمة فقط، لا تشغيل):
cargo build --release --target x86_64-pc-windows-gnu
```

## بناء/فحص Windows runner

```powershell
pwsh -NoProfile -File installer/windows/build-windows.ps1 -BrowserBuildDir target\release -Version 0.1.0.0 -OutputDir out -Force
pwsh -NoProfile -File installer/windows/test-windows.ps1 -PackageSmoke -RealInstall -BrowserBuildDir target\release
```

بدون `-BrowserBuildDir` يستعمل الفحص ثنائي المثبّت نفسه كبديل PE
مؤقت لفحوص التغليف فقط مع تصريح بذلك؛ لا يثبت شيئًا عن المتصفح.
