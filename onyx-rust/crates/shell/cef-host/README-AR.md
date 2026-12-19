# مضيف مرحلة 1 — CEF Views (إثبات Linux)

نافذة ONYX RUST حقيقية بشكل Brave فوق CEF Alloy: تبويبات مرئية
كلٌّ منها `CefBrowserView` يعرض صفحة حقيقية، شريط عنوان، أزرار،
قائمة تطبيق، صفحة بداية، لوحة Shields، بحث في الصفحة، جلسة،
نافذة خاصة. القرار: WebView2 أولًا على ويندوز، وCEF بديل خلف
حدود المحرك (`crates/shell/src/engine.rs`) وإثبات Linux هنا.
التفاصيل والعيوب المرقمة في `docs/CORE-STAGE1-AR.md`.

## البناء والتشغيل محليًا

```bash
crates/shell/cef-host/build.sh   # يحتاج توزيعة تجربة المحرك في ~/.cache/cef-spike-work
cd ~/.cache/cef-spike-work/run && ./onyx-stage1
```

خيارات فحص/لقطات/قياس: `--tabs=N --url=... --state=ntp|page|tabs|menu|shields|find
--width=1280 --height=800 --hold-seconds=N --session-file=... --restore --private`

القياس المحلي (بدء + PSS شجرة كاملة، وسيط 3):
`python3 crates/shell/cef-host/measure.py` → `measure-results.json`.

لا تثبيت ولا نشر ولا لمس لجهاز عبد الله من هذا المضيف.

## Sandbox وShields والتاريخ (TEAM7-HOST)

- **Sandbox مفعّلة افتراضيًا** في كل المضيفات
  (`sandbox_gate.h`). تعطيلها لفحص محلي لا يعمل فيه
  sandbox (جذر/حاوية) بإعلان صريح فقط:
  `ONYX_ALLOW_NO_SANDBOX=1` أو `--allow-no-sandbox`،
  ويُسجَّل `SANDBOX disabled-explicit-local`. وضع
  التوزيع `ONYX_DISTRIBUTION=1`/`--distribution` يرفض
  الإقلاع والبناء مع طلب التعطيل (`SANDBOX_GATE_REJECTED`).
  سكربتات الفحص المحلية تعلن المتغير صراحة في بيئتها.
- **قرار Shields حي في Rust عبر FFI** وحده؛ مرآة C++
  (`Filters`) حُذفت، وإعداد الموقع مضيف دقيق بصيغة
  تسلسل Rust وتجميل ثلاثي. حد صريح بلا ادعاء: محرك
  adblock الكامل وCNAME uncloaking غير مفعّلين بعد
  (سجل `SHIELDS_ENGINE ... cname=unavailable` وسطر في
  لوحة Shields).
- **احتفاظ التاريخ** في مسارات المضيف الحية (تحميل/
  تسجيل/استيراد/فعل تاريخ): pref
  `brave.history.retention_days` في `profile.txt`
  (افتراضي 90، ‏-1 للأبد)، وقصّ يُسجَّل
  `HISTORY_RETENTION_PRUNED`.
