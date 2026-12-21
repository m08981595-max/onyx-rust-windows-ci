// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! حساب Brave/SKU/referrals — ترجمة جزئية حرفية إلى Rust
//! من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! وفق SPEC-AR.md بنود 13–19: المحرك Chromium يبقى تحت
//! كما هو، وكل طبقة Brave تُترجم مكوّنًا بمكوّن بلا
//! تقريب ولا اختراع، وما لا يُترجم حرفيًا يُسجَّل عيب
//! مطابقة صريحًا، والنجاح الاحتفاظ بكل قدرات Brave
//! الأصلي بلا فقدان والسرعة مكسب إضافي بعدها (بند 18)،
//! وفروع NOTREACHED/CHECK إيقاف فوري كما الأصل (بند 19).
//! حسابات/دفع/اشتراكات Brave بسيرفراتها: العميل هنا
//! فقط، وثوابت النطاقات باقية حرفيًا، والخدمات عيوب
//! صريحة تحتاج مقابلات عندنا؛ لا تُخترع خدمة ولا قناة
//! دفع.
//!
//! المترجم حتى الآن (الموجة الثامنة) وحدات نقية مكتملة
//! من `components/brave_account` و`browser/brave_account`
//! و`components/skus` و`browser/skus` و
//! `components/brave_referrals`:
//! - `brave_account/features.{h,cc}` →
//!   [`brave_account_features`]: `kBraveAccount` معطّل
//!   افتراضيًا وقرارا التفعيل (عام ولكل بروفايل) بفرع
//!   Email Aliases، باختبار الأصل منعكسًا بحالاته الأربع.
//! - `brave_account/pref_names.h` →
//!   [`brave_account_pref_names`]: ثابت الحالة ومفاتيحها
//!   العشرة ونوعا الحالة بترتيب الأصل.
//! - `brave_account/prefs.{h,cc}` →
//!   [`brave_account_prefs`]: التسجيل غير المشروط
//!   وترحيل `kind`، باختبار الأصل منعكسًا بحالاته
//!   الثلاث، و`CHECK_DEREF` إيقاف فوري (بند 19).
//! - `brave_account/brave_account_constants.h` →
//!   [`brave_account_constants`]: `kSettingsPath`.
//! - `brave_account/brave_account_service_constants.h` →
//!   [`brave_account_service_constants`]: المدد الأربع.
//! - `brave_account/mojom/brave_account.mojom` (الأنواع
//!   فقط) → [`brave_account_mojom`]: enums وunions و
//!   structs بقيمها المحفوظة.
//! - `brave_account/brave_account_utils.h` →
//!   [`brave_account_utils`]: `kServiceToString` بمداخله
//!   الأربعة وتأكيد اكتماله.
//! - `browser/brave_account/
//!   brave_account_dialog_mode_holder.{h,cc}` →
//!   [`brave_account_dialog_mode_holder`]: ضبط/قراءة وضع
//!   الحوار بافتراضي `kDefault` والاستبدال.
//! - `skus/common/features.{h,cc}` → [`skus_features`]:
//!   `kSkusFeature` مفعّل افتراضيًا.
//! - `skus/common/skus_utils.{h,cc}` →
//!   [`skus_common_utils`]: `kSafeOrigins` الثلاثة و
//!   `IsSafeOrigin` خارج الـrenderer.
//! - `skus/renderer/skus_utils.{h,cc}` →
//!   [`skus_renderer_utils`]: `IsSafeOrigin` في
//!   الـrenderer، باختبار الأصل منعكسًا بحالاته التسع.
//! - `skus/browser/pref_names.h` →
//!   [`skus_browser_pref_names`]: ثابتا حالة SKU.
//! - `skus/browser/skus_utils.{h,cc}` →
//!   [`skus_browser_utils`]: البيئات والنطاقات وقرار
//!   المنتج وتسجيل الـprefs وترحيلها، باختبار الأصل
//!   منعكسًا باختباراته الستة، و`NOTREACHED` إيقاف فوري
//!   و`DCHECK` يقابله `debug_assert!` (بند 19).
//! - `brave_referrals/common/pref_names.h` →
//!   [`referrals_pref_names`]: الثوابت الثلاثة.
//! - `brave_account/brave_account_state_prefs.{h,cc}` →
//!   [`brave_account_state_prefs`]: عرض حالة الحساب على
//!   قاموس الـprefs محليًا (دخول/خروج/خانة تحقق/توكنات
//!   خدمة مخزنة بحد عمرها وجدار ضد prefs مُلاعب بها)،
//!   بلا وجهة شبكية؛ `StartObserving` عند حد الربط.
//! - `skus/common/skus_sdk.mojom` (الأنواع فقط) →
//!   [`skus_sdk_mojom`]: `SkusResultCode` و`SkusResult`؛
//!   واجهة الخدمة عند حد الربط.
//! - `brave_account/mojom/{change_password,delete_account,
//!   get_service_token,login,register,
//!   resend_verification_email,reset_password}.mojom`
//!   (الأنواع فقط) → [`brave_account_flow_mojom`]: بنى
//!   نتائج التدفقات السبعة ورموز أخطاء عميلها وخادمها
//!   بقيمها، بلا مسارات endpoints (local-only).
//! - `brave_account/endpoints/error_body.idl` →
//!   [`endpoints_error_body`]: مخطط جسم خطأ الخادم
//!   بحقله الوحيد؛ headers الـendpoints نفسها لا
//!   تُترجم لأنها تسمي وجهة Brave (local-only).
//! - `brave_account/state_internal.h` →
//!   [`state_internal`]: قوالب بناء أخطاء العميل/الخادم
//!   الستة، ومنها تفسير كود جسم الخطأ بفروعه الثلاثة.
//! - `brave_account/state_base.{h,cc}` → [`state_base`]:
//!   واجهة `Authentication` بافتراضيات الحالة الخاطئة
//!   و`LogOut` الفارغة وتمرير `AddObserver`؛ طرق
//!   التدفقات الصالحة نفسها لم تُترجم بعد.
//! - `brave_account/brave_account_dependent_services.{h,cc}`
//!   وواجهات `mojom/dependent_services.mojom` →
//!   [`brave_account_dependent_services`]: سجل الخدمات
//!   التابعة ومراقبوه، باختبار الأصل منعكسًا بحالاته
//!   الست؛ ربط Mojo عند حد الربط.
//! - موجة 11ب: `initializing_state.{h,cc}` و
//!   `logged_out_state.{h,cc}` و`logged_in_state.{h,cc}`
//!   وقرارات `flows/flow_base.{h,cc}` النقية →
//!   [`account_states`]: طابور مستقبِلات التهيئة وجدولا
//!   تفويض الحالتين وقرارا التوكن وسجل الطلبات
//!   الجارية، بلا تدفق تنفيذي ولا وجهة.
//! - [`bounds`]: حدود Chromium المشتركة (FeatureList و
//!   DictValue وPrefService) بأنواع رمزية بأسماء الأصل
//!   بلا تنفيذ مخترع.
//! - موجة 14أ: `brave_account_encryption.{h,cc}` →
//!   [`brave_account_encryption`] (Base64 حول مشفّر
//!   مضيف)، وقرارات `flows/{log_out,cancel_verification,
//!   delete_account,resend_verification_email}` →
//!   [`account_flow_helpers`] بلا وجهات.
//!
//! بقية المكونات لم تُترجم بعد ولا يُدّعى غير ذلك: خدمة
//! الحساب وحالاتها المشتقة وتدفقاتها التنفيذية ونقاط
//! نهايتها (وجهة Brave، local-only) وتشفيرها وواجهتها،
//! وSKU SDK وخدمته وربطه بالجافاسكربت، وخدمة
//! referrals، ومصانع المتصفح وAndroid. التفصيل وخريطة
//! الملفات والعيوب المرقّمة ACCT-01.. في
//! `docs/WAVE8-ACCOUNT-AR.md`.

#![forbid(unsafe_code)]

pub mod account_flow_helpers;
pub mod account_states;
pub mod bounds;
pub mod brave_account_constants;
pub mod brave_account_dependent_services;
pub mod brave_account_dialog_mode_holder;
pub mod brave_account_encryption;
pub mod brave_account_features;
pub mod brave_account_flow_mojom;
pub mod brave_account_mojom;
pub mod brave_account_pref_names;
pub mod brave_account_prefs;
pub mod brave_account_service_constants;
pub mod brave_account_state_prefs;
pub mod brave_account_utils;
pub mod endpoints_error_body;
pub mod referrals_pref_names;
pub mod skus_browser_pref_names;
pub mod skus_browser_utils;
pub mod skus_common_utils;
pub mod skus_features;
pub mod skus_renderer_utils;
pub mod skus_sdk_mojom;
pub mod state_base;
pub mod state_internal;
