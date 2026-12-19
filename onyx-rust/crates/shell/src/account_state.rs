//! TEAM15-SHELL: سطح حفظ قاموس `brave.account.state`
//! في shell، بمقارنة مصدر Brave في اللقطة
//! (`reference/brave-core/components/brave_account/`):
//!
//! - `pref_names.h`: القاموس كله في pref واحد بمفتاح
//!   `kind` ‏(`logged-out`/`logged-in`)، وكل انتقال
//!   يكتب القاموس كله دفعة واحدة حتى يرى المراقبون
//!   حالة متسقة واحدة؛ مفاتيح
//!   `authentication_token`/`email`/`service_tokens`/
//!   `verification{intent,token,verified_email}` و
//!   `service_tokens{<service>{service_token,last_fetched}}`
//!   حرفيًا (ثوابتها من كريت account المترجم).
//! - `prefs.cc`: التسجيل غير مشروط بالميزة
//!   (`RegisterPrefs`) بافتراضي `{kind: logged-out}`،
//!   والترحيل (`MigrateObsoleteProfilePrefs`) يختم
//!   `kind: logged-out` على قاموس قديم بلا `kind` نصي
//!   مع بقاء بقية المفاتيح، ويعمل ولو الميزة معطّلة
//!   حتى لا يعود قاموس بلا `kind` عند إعادة التفعيل.
//! - `brave_account_state_prefs.{h,cc}`
//!   (`AccountStatePrefs`): `SetLoggedOut`/`SetLoggedIn`
//!   يستبدلان القاموس كله، و`AddVerification`/
//!   `SetVerificationVerifiedEmail`/`ClearVerification`/
//!   `UpdateEmail`/`CacheServiceToken` تعديلات محددة
//!   النطاق تحفظ بقية القاموس، و`GetAccountState`
//!   جدار حماية ضد prefs معبث بها يعيد فرض ثوابت
//!   الكاتبين عند القراءة، و`GetCachedServiceToken`
//!   يرفض توكنًا بلغ عمره `kServiceTokenMaxAge`
//!   (6 أيام ناقص 10 دقائق) أو تجاوزه.
//!
//! حدود الربط عندنا (صريحة لا مخفية):
//! - التخزين هنا ملف بروفايل shell
//!   (`stage7-keys.txt` بكتابة مختومة ذرية 0600 وبلا
//!   اتباع رابط مزروع، كأسرار الصفحات القائمة) وقيمة
//!   المفتاح `brave.account.state` هي JSON القاموس
//!   نفسه بترتيب مفاتيح مرتب كما `base::DictValue`؛
//!   في الأصل التخزين `Preferences` والتوكنات مشفرة
//!   قبل وصولها هنا — هذه الوحدة لا تشفّر ولا تفك،
//!   وتستقبل التوكنات مشفرة كما أسماء معاملات الأصل،
//!   ولا تعرض أي توكن في صفحة أو سجل.
//! - `CHECK` الأصل (إيقاف فوري، SPEC بندا 19/20)
//!   محفوظ في [`AccountStatePrefs::get_account_state`]
//!   وبقية الكاتبين: خرق ثابت يوقف فورًا بـpanic
//!   برسالة `CHECK`، لا قيمة افتراضية آمنة تخفيه.
//!   صفحة shell وحدها تستعمل
//!   [`AccountStatePrefs::try_get_account_state`] فتعرض
//!   العيب وتفشل مغلقة بدل أن يقتل قاموس مزروع
//!   الصفحة؛ سطح الخدمة نفسه لا يُضعف.
//! - المراقبة (`StartObserving`): إشعار عند كتابات
//!   هذه الوحدة نفسها إن تغير القاموس فعلًا؛ مراقبة
//!   تغييرات عملية أخرى على القرص عند حد المضيف
//!   (`PrefChangeRegistrar`) ولم تُدّعَ هنا.
//! - لا خدمة حساب منشورة ولا تسجيل/دخول خادمي من
//!   هذه الوحدة؛ الانتقالات المحلية وحدها (خروج،
//!   مسح تحقق) موصلة بصفحة الحساب الحية.

use std::path::{Path, PathBuf};

use onyx_rust_account::brave_account_mojom::{
    AccountState, LoggedInState, LoggedInVerification, LoggedInVerificationIntent, LoggedOutState,
    LoggedOutVerification, LoggedOutVerificationIntent, VerificationIntent,
};
use onyx_rust_account::brave_account_pref_names::{keys, state_kinds, K_BRAVE_ACCOUNT_STATE};
use onyx_rust_account::brave_account_service_constants::K_SERVICE_TOKEN_MAX_AGE;
use serde_json::{Map, Value};

use crate::stage7_core::{esc_field, unesc_field};

/// ملف أسرار البروفايل القائم؛ القاموس سطر واحد فيه
/// بمفتاحه الأصلي حرفيًا.
pub const ACCOUNT_STATE_FILE: &str = "stage7-keys.txt";
/// سقف JSON القاموس: توكنات مشفرة وبريد وخدمات
/// معدودة؛ فوقه فشل مغلق لا اقتطاع صامت.
pub const MAX_ACCOUNT_STATE_JSON_BYTES: usize = 256 * 1024;
/// إزاحة عصر Chrome (ميكروثانية منذ 1601) عن Unix،
/// لصيغة `last_fetched` كما `base::TimeToValue`.
pub const CHROME_EPOCH_OFFSET_MICROS: i64 = 11_644_473_600_000_000;

/// خطأ سطح الحفظ: قراءة/كتابة/شكل قاموس. خرق ثوابت
/// `CHECK` ليس هنا بل panic في الكاتبين والقارئ
/// الأصليين (انظر رأس الملف).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountStateError {
    /// ملف موجود لا يُقرأ بأمان (رابط مزروع/حجم/صلاحية).
    Unreadable,
    /// قيمة محفوظة ليست JSON قاموسًا ضمن السقف؛
    /// لا تُستبدل ولا تُشفى صامتًا.
    InvalidDict,
    /// كتابة ذرية فشلت؛ القاموس على القرص كما كان.
    Unwritable,
    /// ثابت قاموس مخترق (للقارئ غير الموقف وحده).
    Invariant(&'static str),
}

impl std::fmt::Display for AccountStateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AccountStateError::Unreadable => write!(f, "account state file unreadable"),
            AccountStateError::InvalidDict => write!(f, "account state dict invalid"),
            AccountStateError::Unwritable => write!(f, "account state file unwritable"),
            AccountStateError::Invariant(what) => write!(f, "account state invariant: {what}"),
        }
    }
}

impl std::error::Error for AccountStateError {}

/// قاموس حالة حساب بروفايل واحد، محملًا من القرص
/// أو بافتراضي التسجيل إن لم يُحفظ بعد.
pub struct AccountStatePrefs {
    dir: PathBuf,
    dict: Map<String, Value>,
    /// هل وُجدت قيمة محفوظة على القرص (أول تشغيل
    /// بلا حساب: القاموس غائب وهو logged-out).
    persisted: bool,
    /// JSON آخر قيمة محفوظة/محملة، لإشعار التغير
    /// الفعلي وحده كما مراقب pref.
    last_saved_json: Option<String>,
    on_change: Option<Box<dyn FnMut()>>,
}

impl std::fmt::Debug for AccountStatePrefs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // لا توكنات ولا بريد في Debug: مفاتيح وحالة فقط.
        f.debug_struct("AccountStatePrefs")
            .field("persisted", &self.persisted)
            .field("keys", &self.dict.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

fn default_dict() -> Map<String, Value> {
    let mut dict = Map::new();
    dict.insert(
        keys::K_KIND.to_string(),
        Value::String(state_kinds::K_LOGGED_OUT.to_string()),
    );
    dict
}

fn read_state_lines(dir: &Path) -> Result<Vec<String>, AccountStateError> {
    let path = dir.join(ACCOUNT_STATE_FILE);
    match crate::vault::read_sealed_file(&path) {
        Ok(text) => Ok(text.lines().map(str::to_string).collect()),
        Err(_) if !path.exists() && std::fs::symlink_metadata(&path).is_err() => Ok(Vec::new()),
        Err(_) => Err(AccountStateError::Unreadable),
    }
}

impl AccountStatePrefs {
    /// تحميل القاموس كما هو: غياب القيمة = افتراضي
    /// التسجيل `{kind: logged-out}` بلا كتابة، وقيمة
    /// فاسدة الشكل خطأ صريح لا استبدال صامت.
    pub fn load(dir: &Path) -> Result<Self, AccountStateError> {
        let lines = read_state_lines(dir)?;
        let prefix = format!("{K_BRAVE_ACCOUNT_STATE}=");
        let raw = lines
            .iter()
            .find_map(|line| line.strip_prefix(&prefix))
            .map(unesc_field);
        let Some(raw) = raw else {
            return Ok(Self {
                dir: dir.to_path_buf(),
                dict: default_dict(),
                persisted: false,
                last_saved_json: None,
                on_change: None,
            });
        };
        if raw.len() > MAX_ACCOUNT_STATE_JSON_BYTES {
            return Err(AccountStateError::InvalidDict);
        }
        let dict = match serde_json::from_str::<Value>(&raw) {
            Ok(Value::Object(dict)) => dict,
            _ => return Err(AccountStateError::InvalidDict),
        };
        Ok(Self {
            dir: dir.to_path_buf(),
            last_saved_json: Some(
                serde_json::to_string(&Value::Object(dict.clone()))
                    .map_err(|_| AccountStateError::InvalidDict)?,
            ),
            dict,
            persisted: true,
            on_change: None,
        })
    }

    /// تحميل + ترحيل الأصل: ختم `kind: logged-out`
    /// إن غاب `kind` أو لم يكن نصيًا، مع بقاء بقية
    /// المفاتيح، وبلا شرط ميزة. قاموس غائب أصلًا
    /// افتراضيه سليم فلا كتابة.
    pub fn load_and_migrate(dir: &Path) -> Result<Self, AccountStateError> {
        let mut prefs = Self::load(dir)?;
        if prefs.persisted && !matches!(prefs.dict.get(keys::K_KIND), Some(Value::String(_))) {
            prefs.dict.insert(
                keys::K_KIND.to_string(),
                Value::String(state_kinds::K_LOGGED_OUT.to_string()),
            );
            prefs.save()?;
        }
        Ok(prefs)
    }

    /// مراقب تغير (`StartObserving`): يُنادى بعد كل
    /// كتابة غيّرت القاموس فعلًا.
    pub fn start_observing(&mut self, on_change: impl FnMut() + 'static) {
        self.on_change = Some(Box::new(on_change));
    }

    pub fn is_persisted(&self) -> bool {
        self.persisted
    }

    /// القاموس نفسه للفحص/الاختبار؛ العرض للمستخدم
    /// بملخص بلا توكنات في صفحة الحساب.
    pub fn dict(&self) -> &Map<String, Value> {
        &self.dict
    }

    /// أسماء خدمات التوكنات المخزنة مؤقتًا وحدهما،
    /// بلا أي قيمة توكن.
    pub fn cached_service_names(&self) -> Vec<String> {
        match self.dict.get(keys::K_SERVICE_TOKENS) {
            Some(Value::Object(services)) => services.keys().cloned().collect(),
            _ => Vec::new(),
        }
    }

    fn save(&mut self) -> Result<(), AccountStateError> {
        let json = serde_json::to_string(&Value::Object(self.dict.clone()))
            .map_err(|_| AccountStateError::InvalidDict)?;
        if json.len() > MAX_ACCOUNT_STATE_JSON_BYTES {
            return Err(AccountStateError::InvalidDict);
        }
        let prefix = format!("{K_BRAVE_ACCOUNT_STATE}=");
        let mut lines: Vec<String> = read_state_lines(&self.dir)?
            .into_iter()
            .filter(|line| !line.starts_with(&prefix))
            .collect();
        lines.push(format!("{prefix}{}", esc_field(&json)));
        let text = format!("{}\n", lines.join("\n"));
        crate::vault::write_sealed_atomic(&self.dir.join(ACCOUNT_STATE_FILE), text.as_bytes())
            .map_err(|_| AccountStateError::Unwritable)?;
        let changed = self.last_saved_json.as_deref() != Some(json.as_str());
        self.last_saved_json = Some(json);
        self.persisted = true;
        if changed {
            if let Some(on_change) = self.on_change.as_mut() {
                on_change();
            }
        }
        Ok(())
    }

    /// `SetLoggedOut`: استبدال القاموس كله بـ
    /// `{kind: logged-out}` (توكنات وتحقق يذهبان).
    pub fn set_logged_out(&mut self) -> Result<(), AccountStateError> {
        self.dict = default_dict();
        self.save()
    }

    /// `SetLoggedIn`: استبدال القاموس كله ببريد
    /// وتوكن مصادقة مشفر؛ فراغ أيهما `CHECK` الأصل.
    pub fn set_logged_in(
        &mut self,
        email: &str,
        encrypted_authentication_token: &str,
    ) -> Result<(), AccountStateError> {
        assert!(!email.is_empty(), "CHECK(!email.empty())");
        assert!(
            !encrypted_authentication_token.is_empty(),
            "CHECK(!encrypted_authentication_token.empty())"
        );
        let mut dict = Map::new();
        dict.insert(
            keys::K_KIND.to_string(),
            Value::String(state_kinds::K_LOGGED_IN.to_string()),
        );
        dict.insert(keys::K_EMAIL.to_string(), Value::String(email.to_string()));
        dict.insert(
            keys::K_AUTHENTICATION_TOKEN.to_string(),
            Value::String(encrypted_authentication_token.to_string()),
        );
        self.dict = dict;
        self.save()
    }

    /// `AddVerification`: إرفاق خانة تحقق بالحالة
    /// الحالية دون تغيير دخول/خروج؛ نية لا تطابق
    /// الحالة أو توكن فارغ `CHECK` الأصل.
    pub fn add_verification(
        &mut self,
        encrypted_verification_token: &str,
        intent: VerificationIntent,
    ) -> Result<(), AccountStateError> {
        assert!(
            !encrypted_verification_token.is_empty(),
            "CHECK(!encrypted_verification_token.empty())"
        );
        let intent_value = match intent {
            VerificationIntent::LoggedOutIntent(value) => {
                assert!(
                    matches!(self.get_account_state(), AccountState::LoggedOut(_)),
                    "CHECK(account_state->is_logged_out())"
                );
                value as i64
            }
            VerificationIntent::LoggedInIntent(value) => {
                assert!(
                    matches!(self.get_account_state(), AccountState::LoggedIn(_)),
                    "CHECK(account_state->is_logged_in())"
                );
                value as i64
            }
        };
        let mut verification = Map::new();
        verification.insert(
            keys::K_VERIFICATION_TOKEN.to_string(),
            Value::String(encrypted_verification_token.to_string()),
        );
        verification.insert(
            keys::K_VERIFICATION_INTENT.to_string(),
            Value::from(intent_value),
        );
        self.dict.insert(
            keys::K_VERIFICATION.to_string(),
            Value::Object(verification),
        );
        self.save()
    }

    /// `SetVerificationVerifiedEmail`: تسجيل البريد
    /// الموثق على خانة التحقق القائمة؛ غياب الخانة
    /// (أُلغيت من سطح آخر) إسقاط صامت كما الأصل،
    /// وبريد فارغ `CHECK`.
    pub fn set_verification_verified_email(
        &mut self,
        verification_verified_email: &str,
    ) -> Result<(), AccountStateError> {
        assert!(
            !verification_verified_email.is_empty(),
            "CHECK(!verification_verified_email.empty())"
        );
        let Some(Value::Object(verification)) = self.dict.get_mut(keys::K_VERIFICATION) else {
            return Ok(());
        };
        verification.insert(
            keys::K_VERIFICATION_VERIFIED_EMAIL.to_string(),
            Value::String(verification_verified_email.to_string()),
        );
        self.save()
    }

    /// `ClearVerification`: إزالة خانة التحقق وحدها؛
    /// غيابها لا عمل.
    pub fn clear_verification(&mut self) -> Result<(), AccountStateError> {
        if self.dict.remove(keys::K_VERIFICATION).is_none() {
            return Ok(());
        }
        self.save()
    }

    fn find_string<'a>(&'a self, key: &str) -> Option<&'a str> {
        match self.dict.get(key) {
            Some(Value::String(value)) => Some(value),
            _ => None,
        }
    }

    /// `GetAccountState` بلا إيقاف: جدار الحماية
    /// نفسه، لعرض الصفحة العيب وفشلها المغلق.
    pub fn try_get_account_state(&self) -> Result<AccountState, AccountStateError> {
        let authentication_token = self.find_string(keys::K_AUTHENTICATION_TOKEN);
        let email = self.find_string(keys::K_EMAIL);
        let kind = self.find_string(keys::K_KIND);
        let verification = match self.dict.get(keys::K_VERIFICATION) {
            Some(Value::Object(verification)) => Some(verification),
            _ => None,
        };
        let verification_intent =
            verification.and_then(|v| v.get(keys::K_VERIFICATION_INTENT).and_then(Value::as_i64));
        let verification_token =
            verification.and_then(|v| match v.get(keys::K_VERIFICATION_TOKEN) {
                Some(Value::String(token)) => Some(token.as_str()),
                _ => None,
            });
        let verification_verified_email =
            verification.and_then(|v| match v.get(keys::K_VERIFICATION_VERIFIED_EMAIL) {
                Some(Value::String(email)) => Some(email.as_str()),
                _ => None,
            });
        let verification_shape_ok = (verification.is_none()
            && verification_intent.is_none()
            && verification_token.is_none()
            && verification_verified_email.is_none())
            || (verification.is_some()
                && verification_intent.is_some()
                && verification_token.is_some_and(|token| !token.is_empty())
                && verification_verified_email.is_none_or(|email| !email.is_empty()));
        if !verification_shape_ok {
            return Err(AccountStateError::Invariant("verification shape"));
        }
        let Some(kind) = kind else {
            return Err(AccountStateError::Invariant("kind present"));
        };
        let verified_email = verification_verified_email.unwrap_or_default().to_string();
        if kind == state_kinds::K_LOGGED_IN {
            if authentication_token.is_none_or(str::is_empty) {
                return Err(AccountStateError::Invariant("logged-in token"));
            }
            let Some(email) = email.filter(|email| !email.is_empty()) else {
                return Err(AccountStateError::Invariant("logged-in email"));
            };
            let logged_in_verification = verification_intent.and_then(|intent| {
                (intent == LoggedInVerificationIntent::KChangePassword as i64).then(|| {
                    LoggedInVerification {
                        intent: LoggedInVerificationIntent::KChangePassword,
                        verified_email: verified_email.clone(),
                    }
                })
            });
            if verification.is_none() != logged_in_verification.is_none() {
                return Err(AccountStateError::Invariant(
                    "logged-in verification intent",
                ));
            }
            return Ok(AccountState::LoggedIn(LoggedInState {
                email: email.to_string(),
                verification: logged_in_verification,
            }));
        }
        if kind != state_kinds::K_LOGGED_OUT {
            return Err(AccountStateError::Invariant("kind logged-out"));
        }
        let logged_out_verification = verification_intent.and_then(|intent| {
            let intent = match intent {
                value if value == LoggedOutVerificationIntent::KRegistration as i64 => {
                    LoggedOutVerificationIntent::KRegistration
                }
                value if value == LoggedOutVerificationIntent::KResetPassword as i64 => {
                    LoggedOutVerificationIntent::KResetPassword
                }
                _ => return None,
            };
            Some(LoggedOutVerification {
                intent,
                verified_email: verified_email.clone(),
            })
        });
        if verification.is_none() != logged_out_verification.is_none() {
            return Err(AccountStateError::Invariant(
                "logged-out verification intent",
            ));
        }
        Ok(AccountState::LoggedOut(LoggedOutState {
            verification: logged_out_verification,
        }))
    }

    /// `GetAccountState` الأصلي: خرق ثابت `CHECK`
    /// إيقاف فوري (بندا 19/20)، لا حالة افتراضية.
    pub fn get_account_state(&self) -> AccountState {
        match self.try_get_account_state() {
            Ok(state) => state,
            Err(AccountStateError::Invariant(what)) => {
                panic!("CHECK(account state invariant: {what})")
            }
            Err(other) => panic!("CHECK(account state: {other})"),
        }
    }

    /// `GetAuthenticationToken`: التوكن المشفر أو
    /// فارغ؛ لا يعرض في أي صفحة/سجل عندنا.
    pub fn authentication_token(&self) -> &str {
        self.find_string(keys::K_AUTHENTICATION_TOKEN)
            .unwrap_or_default()
    }

    /// `GetVerificationToken`: التوكن المشفر إن طابقت
    /// خانة التحقق القائمة النية، وإلا فارغ.
    pub fn verification_token(&self, intent: VerificationIntent) -> String {
        let has_matching_verification = match (self.get_account_state(), intent) {
            (AccountState::LoggedOut(state), VerificationIntent::LoggedOutIntent(want)) => state
                .verification
                .is_some_and(|verification| verification.intent == want),
            (AccountState::LoggedIn(state), VerificationIntent::LoggedInIntent(want)) => state
                .verification
                .is_some_and(|verification| verification.intent == want),
            _ => false,
        };
        if !has_matching_verification {
            return String::new();
        }
        match self.dict.get(keys::K_VERIFICATION) {
            Some(Value::Object(verification)) => match verification.get(keys::K_VERIFICATION_TOKEN)
            {
                Some(Value::String(token)) => token.clone(),
                _ => String::new(),
            },
            _ => String::new(),
        }
    }

    /// `GetCachedServiceToken` بوقت Chrome ميكروثانية
    /// محقون للاختبار: غياب/فساد/بلوغ أقصى عمر =
    /// فارغ، واسم خدمة فارغ `CHECK` الأصل.
    pub fn cached_service_token(&self, service_name: &str, now_chrome_micros: i64) -> String {
        assert!(!service_name.is_empty(), "CHECK(!service_name.empty())");
        let Some(Value::Object(service_tokens)) = self.dict.get(keys::K_SERVICE_TOKENS) else {
            return String::new();
        };
        let Some(Value::Object(service)) = service_tokens.get(service_name) else {
            return String::new();
        };
        let Some(Value::String(encrypted_service_token)) = service.get(keys::K_SERVICE_TOKEN)
        else {
            return String::new();
        };
        let Some(last_fetched) = service
            .get(keys::K_LAST_FETCHED)
            .and_then(parse_chrome_time_value)
        else {
            return String::new();
        };
        let max_age_micros = i64::try_from(K_SERVICE_TOKEN_MAX_AGE.as_micros()).unwrap_or(i64::MAX);
        if now_chrome_micros.saturating_sub(last_fetched) >= max_age_micros {
            return String::new();
        }
        encrypted_service_token.clone()
    }

    /// `UpdateEmail`: تعديل محدد النطاق؛ فارغ `CHECK`.
    pub fn update_email(&mut self, email: &str) -> Result<(), AccountStateError> {
        assert!(!email.is_empty(), "CHECK(!email.empty())");
        self.dict
            .insert(keys::K_EMAIL.to_string(), Value::String(email.to_string()));
        self.save()
    }

    /// `CacheServiceToken` بوقت Chrome ميكروثانية
    /// محقون: `EnsureDict` ثم مدخل الخدمة وحده،
    /// وبقية القاموس والخدمات محفوظة.
    pub fn cache_service_token(
        &mut self,
        service_name: &str,
        encrypted_service_token: &str,
        now_chrome_micros: i64,
    ) -> Result<(), AccountStateError> {
        assert!(!service_name.is_empty(), "CHECK(!service_name.empty())");
        assert!(
            !encrypted_service_token.is_empty(),
            "CHECK(!encrypted_service_token.empty())"
        );
        let service_tokens = self
            .dict
            .entry(keys::K_SERVICE_TOKENS.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !matches!(service_tokens, Value::Object(_)) {
            *service_tokens = Value::Object(Map::new());
        }
        let Value::Object(service_tokens) = service_tokens else {
            unreachable!("ensured dict above")
        };
        let mut entry = Map::new();
        entry.insert(
            keys::K_SERVICE_TOKEN.to_string(),
            Value::String(encrypted_service_token.to_string()),
        );
        entry.insert(
            keys::K_LAST_FETCHED.to_string(),
            Value::String(now_chrome_micros.to_string()),
        );
        service_tokens.insert(service_name.to_string(), Value::Object(entry));
        self.save()
    }
}

/// `base::ValueToTime` بقدر صيغتي القاموس: نص
/// ميكروثانية Chrome كما مثال `pref_names.h`، أو
/// رقم (قاموس قديم/معدل يدويًا).
fn parse_chrome_time_value(value: &Value) -> Option<i64> {
    match value {
        Value::String(text) => text.trim().parse::<i64>().ok(),
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|value| value as i64)),
        _ => None,
    }
}

/// وقت Chrome الحالي بميكروثانية من ساعة النظام.
pub fn now_chrome_micros() -> i64 {
    let unix_micros = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_micros()).unwrap_or(i64::MAX))
        .unwrap_or(0);
    unix_micros.saturating_add(CHROME_EPOCH_OFFSET_MICROS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn tmpdir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("onyx-account-state-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn seed(dir: &Path, json: &str) {
        std::fs::write(
            dir.join(ACCOUNT_STATE_FILE),
            format!(
                "other_key=keep\n{K_BRAVE_ACCOUNT_STATE}={}\n",
                esc_field(json)
            ),
        )
        .unwrap();
    }

    #[test]
    fn team15_account_state_default_migration_and_whole_dict_transitions() {
        let dir = tmpdir("default-migrate");
        // أول تشغيل: غائب = logged-out بلا كتابة.
        let prefs = AccountStatePrefs::load_and_migrate(&dir).unwrap();
        assert!(!prefs.is_persisted());
        assert_eq!(
            prefs.get_account_state(),
            AccountState::LoggedOut(LoggedOutState { verification: None })
        );
        assert!(!dir.join(ACCOUNT_STATE_FILE).exists());

        // قاموس قديم فارغ: ختم kind مع بقاء بقية
        // المفاتيح وسطور الملف الأخرى (prefs.cc).
        seed(&dir, r#"{"email":"old@example.com"}"#);
        let prefs = AccountStatePrefs::load_and_migrate(&dir).unwrap();
        assert_eq!(
            prefs.dict().get(keys::K_KIND),
            Some(&Value::String("logged-out".into()))
        );
        assert_eq!(
            prefs.dict().get(keys::K_EMAIL),
            Some(&Value::String("old@example.com".into()))
        );
        assert!(std::fs::read_to_string(dir.join(ACCOUNT_STATE_FILE))
            .unwrap()
            .contains("other_key=keep"));

        // kind غير نصي يختم فوقه كما FindString.
        seed(&dir, r#"{"kind":true,"email":"old@example.com"}"#);
        let prefs = AccountStatePrefs::load_and_migrate(&dir).unwrap();
        assert_eq!(
            prefs.dict().get(keys::K_KIND),
            Some(&Value::String("logged-out".into()))
        );

        // SetLoggedIn يستبدل الكل، وSetLoggedOut كذلك.
        let mut prefs = AccountStatePrefs::load(&dir).unwrap();
        let changes = Arc::new(Mutex::new(0usize));
        let seen = Arc::clone(&changes);
        prefs.start_observing(move || *seen.lock().unwrap() += 1);
        prefs.set_logged_in("user@example.com", "enc-auth").unwrap();
        assert_eq!(prefs.dict().len(), 3);
        assert_eq!(prefs.authentication_token(), "enc-auth");
        assert_eq!(
            prefs.get_account_state(),
            AccountState::LoggedIn(LoggedInState {
                email: "user@example.com".into(),
                verification: None
            })
        );
        prefs.set_logged_out().unwrap();
        assert_eq!(prefs.dict(), &default_dict());
        assert_eq!(prefs.authentication_token(), "");
        // إعادة نفس الحالة بلا تغير لا إشعار ثانٍ لها.
        prefs.set_logged_out().unwrap();
        assert_eq!(*changes.lock().unwrap(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team15_account_state_verification_and_service_token_cache() {
        let dir = tmpdir("verification-cache");
        let mut prefs = AccountStatePrefs::load_and_migrate(&dir).unwrap();
        // تحقق تسجيل على logged-out، ثم بريد موثق.
        prefs
            .add_verification(
                "enc-verify",
                VerificationIntent::LoggedOutIntent(LoggedOutVerificationIntent::KRegistration),
            )
            .unwrap();
        assert_eq!(
            prefs.verification_token(VerificationIntent::LoggedOutIntent(
                LoggedOutVerificationIntent::KRegistration
            )),
            "enc-verify"
        );
        assert_eq!(
            prefs.verification_token(VerificationIntent::LoggedOutIntent(
                LoggedOutVerificationIntent::KResetPassword
            )),
            ""
        );
        prefs
            .set_verification_verified_email("user@example.com")
            .unwrap();
        assert_eq!(
            prefs.get_account_state(),
            AccountState::LoggedOut(LoggedOutState {
                verification: Some(LoggedOutVerification {
                    intent: LoggedOutVerificationIntent::KRegistration,
                    verified_email: "user@example.com".into()
                })
            })
        );
        // إلغاء من سطح آخر ثم وصول بريد موثق متأخر:
        // إسقاط بلا إحياء خانة (تعليق الأصل).
        prefs.clear_verification().unwrap();
        prefs
            .set_verification_verified_email("late@example.com")
            .unwrap();
        assert!(!prefs.dict().contains_key(keys::K_VERIFICATION));

        // دخول + تحقق تغيير كلمة سر + توكن خدمة مخزن:
        // التعديلات المحددة تحفظ بقية القاموس.
        prefs.set_logged_in("user@example.com", "enc-auth").unwrap();
        prefs
            .add_verification(
                "enc-change",
                VerificationIntent::LoggedInIntent(LoggedInVerificationIntent::KChangePassword),
            )
            .unwrap();
        let now = 13_422_130_435_353_472_i64;
        prefs
            .cache_service_token("email-aliases", "enc-service", now)
            .unwrap();
        assert_eq!(prefs.cached_service_names(), vec!["email-aliases"]);
        assert_eq!(
            prefs.cached_service_token("email-aliases", now),
            "enc-service"
        );
        let max_age = i64::try_from(K_SERVICE_TOKEN_MAX_AGE.as_micros()).unwrap();
        assert_eq!(
            prefs.cached_service_token("email-aliases", now + max_age - 1),
            "enc-service"
        );
        assert_eq!(
            prefs.cached_service_token("email-aliases", now + max_age),
            "",
            "بلوغ أقصى العمر رفض كما >="
        );
        prefs.update_email("new@example.com").unwrap();
        let reloaded = AccountStatePrefs::load(&dir).unwrap();
        assert_eq!(
            reloaded.get_account_state(),
            AccountState::LoggedIn(LoggedInState {
                email: "new@example.com".into(),
                verification: Some(LoggedInVerification {
                    intent: LoggedInVerificationIntent::KChangePassword,
                    verified_email: String::new()
                })
            })
        );
        assert_eq!(
            reloaded.cached_service_token("email-aliases", now),
            "enc-service"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team15_account_state_tampered_dict_fails_closed_without_overwrite() {
        let dir = tmpdir("tampered");
        // JSON فاسد: خطأ صريح والملف كما هو.
        seed(&dir, "{not-json");
        let before = std::fs::read_to_string(dir.join(ACCOUNT_STATE_FILE)).unwrap();
        assert_eq!(
            AccountStatePrefs::load_and_migrate(&dir).unwrap_err(),
            AccountStateError::InvalidDict
        );
        assert_eq!(
            std::fs::read_to_string(dir.join(ACCOUNT_STATE_FILE)).unwrap(),
            before
        );
        // logged-in بلا توكن/بريد: جدار القراءة يرفض.
        seed(&dir, r#"{"kind":"logged-in","email":"user@example.com"}"#);
        let prefs = AccountStatePrefs::load_and_migrate(&dir).unwrap();
        assert_eq!(
            prefs.try_get_account_state().unwrap_err(),
            AccountStateError::Invariant("logged-in token")
        );
        // نية تحقق لا تعرفها الحالة: رفض لا تجاهل.
        seed(
            &dir,
            r#"{"kind":"logged-in","email":"u@example.com","authentication_token":"enc","verification":{"intent":1,"token":"enc-v"}}"#,
        );
        let prefs = AccountStatePrefs::load(&dir).unwrap();
        assert_eq!(
            prefs.try_get_account_state().unwrap_err(),
            AccountStateError::Invariant("logged-in verification intent")
        );
        // last_fetched فاسد: توكن مخزن لا يعود.
        seed(
            &dir,
            r#"{"kind":"logged-out","service_tokens":{"email-aliases":{"service_token":"enc","last_fetched":"junk"}}}"#,
        );
        let prefs = AccountStatePrefs::load(&dir).unwrap();
        assert_eq!(prefs.cached_service_token("email-aliases", 1), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[should_panic(expected = "CHECK(!email.empty())")]
    fn team15_account_state_set_logged_in_empty_email_checks() {
        let dir = tmpdir("check-email");
        let mut prefs = AccountStatePrefs::load(&dir).unwrap();
        let _ = prefs.set_logged_in("", "enc-auth");
    }

    #[test]
    #[should_panic(expected = "CHECK(account_state->is_logged_in())")]
    fn team15_account_state_verification_intent_mismatch_checks() {
        let dir = tmpdir("check-intent");
        let mut prefs = AccountStatePrefs::load(&dir).unwrap();
        let _ = prefs.add_verification(
            "enc-verify",
            VerificationIntent::LoggedInIntent(LoggedInVerificationIntent::KChangePassword),
        );
    }
}
