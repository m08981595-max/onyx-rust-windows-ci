# مثبت ONYX RUST لويندوز — ملف واحد لكل مستخدم (TEAM29)

الحالة: **مثبّت حقيقي جاهز للبناء والاختبار الفعلي على GitHub
Windows runner** (تثبيت/تشغيل/إلغاء على runner نفسه في CI).
لم يُثبَّت على جهاز عبد الله ولم يُنشر؛ التسليم قراره بعد إثبات CI.

- `build-windows.ps1` — يبني المثبّت بـcargo (الأيقونة المعتمدة
  ومعلومات الإصدار وmanifest ‏asInvoker مضمّنة في setup.exe عبر
  build.rs) ويغلّف الحزمة (متصفح + أيقونة معتمدة ببصمة مثبتة +
  win-host إن وُجد) داخل `OnyxRustSetup.exe` واحد ببصمات SHA-256،
  مع zip و`payload-manifest.json` و`SHA256SUMS.txt`. يرفض صراحة
  بلا ثنائي متصفح حقيقي (PE) أو إصدار غير رباعي أو أيقونة مخالفة،
  ويفحص الناتج بـ`--self-test`/`--inspect`. `-WhatIf` للتحقق فقط.
  لا يثبّت ولا ينشر ولا يوقّع.
- التثبيت (تشغيل `OnyxRustSetup.exe`): لكل مستخدم بلا مدير في
  `%LOCALAPPDATA%\ONYX\ONYX-RUST\Application\`، اختصارا سطح مكتب
  وقائمة ابدأ بالأيقونة المعتمدة، مدخل إلغاء HKCU، فتح المتصفح إلا
  مع `--silent`/`--do-not-launch-browser`.
- إلغاء التثبيت (`setup.exe --uninstall` من مجلد الإصدار أو من
  إعدادات ويندوز): يمسح Application والاختصارات ومدخل التسجيل
  فقط، ويحفظ `User Data` افتراضيًا؛ `--delete-profile` يحذف الكل.
  لا يلمس Brave/Chrome أبدًا (حارس مسار صريح)، ولا ينقل بيانات.
- `install-onyx-rust.ps1` / `uninstall-onyx-rust.ps1` — مساعدا
  تطوير/CI بنفس التخطيط، `-WhatIf` و`-DeleteUserData`.
- `test-windows.ps1` — فحوص CI؛ `-PackageSmoke` بناء حزمة وفحصها
  (أيقونة مضمّنة، إصدار، بصمات)، و`-RealInstall` تثبيت فعلي على
  runner: ملفات/اختصارات/أيقونة/تسجيل، تشغيل المتصفح `--version`
  ومضيف ويندوز `--self-test`، إلغاء نظيف مع حفظ البيانات وحراس
  Brave/Chrome، ثم إعادة تثبيت وإلغاء بـ`--delete-profile`.
- `onyx-rust-icon.ico` — الأيقونة المعتمدة كما هي (نفس بصمة
  `assets/onyx-rust-icon.ico`).
- `onyx-rust-setup.manifest` — manifest ‏asInvoker يُضمَّن فعليًا
  عبر build.rs. `version.rc.template` و`update-task.template.xml`
  قوالب مرجعية: الأول حلّ محله توليد build.rs، والثاني غير مستعمل
  (لا مهام تحديث في المثبّت الحالي ولا ادعاء بها).

السكربتات العربية بـUTF-8 BOM لتوافق PowerShell 5.1 وpwsh 7.
التوثيق الكامل وحدود الإثبات: `../../docs/TEAM29-INSTALLER-AR.md`.
