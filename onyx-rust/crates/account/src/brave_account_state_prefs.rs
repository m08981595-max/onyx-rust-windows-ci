// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! عرض مكتوب النوع على قاموس حالة الحساب — ترجمة إلى Rust
//! من brave-core (MPL 2.0)،
//! commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_account/brave_account_state_prefs.h`
//! - `components/brave_account/brave_account_state_prefs.cc`
//!
//! يغلّف مخطط التخزين فلا يحتاج المستدعون معرفة تخطيط
//! القاموس (تعليق الأصل). محلي بحت: قراءة/كتابة قاموس
//! prefs محلي فقط؛ التوكنات المخزنة مشفرة أصلًا من طبقة
//! أعلى ولا تُفك هنا، ولا أي وجهة شبكية في هذه الوحدة.
//! لا اختبار أصلي مباشر لهذه الوحدة في اللقطة؛ اختبارات
//! أسفل الملف من عندنا على فروع الأصل وثوابته.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefService` و`base::DictValue` و
//!   `ScopedDictPrefUpdate` حدود في [`crate::bounds`]؛
//!   التخزين وإشعار المراقبين عند حد الربط، ولهذا
//!   `StartObserving` (`PrefChangeRegistrar`) غير مترجمة
//!   هنا صراحة لا صمتًا.
//! - `base::Time::Now()` و`TimeToValue`/`ValueToTime`
//!   (Chromium): الوقت يصل وسيطًا `now_micros` (ميكروثانية
//!   منذ حقبة Chromium كما يخزنه `TimeToValue` سلسلةً)
//!   بدل قراءة ساعة النظام داخل الوحدة، فتبقى محلية
//!   قابلة للاختبار؛ حد الربط يمرر الآن الحقيقي. قيمة
//!   `last_fetched` غير السلسلة/غير الرقمية تُعامل كما
//!   `ValueToTime` الفاشل في الأصل: لا توكن مخزن.
//! - فروع `CHECK`/`CHECK_DEREF` في الأصل إيقاف فوري في
//!   كل البناءات؛ يقابلها `assert!`/`expect` هنا (بند 19)،
//!   بما فيها جدار الحماية ضد prefs مُلاعب بها في
//!   [`AccountStatePrefs::get_account_state`].

use crate::bounds::{DictValue, PrefService};
use crate::brave_account_mojom::{
    AccountState, LoggedInState, LoggedInVerification, LoggedInVerificationIntent, LoggedOutState,
    LoggedOutVerification, LoggedOutVerificationIntent, VerificationIntent,
};
use crate::brave_account_pref_names::{keys, state_kinds, K_BRAVE_ACCOUNT_STATE};
use crate::brave_account_service_constants::K_SERVICE_TOKEN_MAX_AGE;

/// يقابل قالب `MakeVerification` في النطاق المجهول:
/// `None` إن غاب intent أو لم يكن قيمة enum معروفة
/// (`mojom::IsKnownEnumValue`).
fn make_logged_out_verification(
    verification_intent: Option<i32>,
    verification_verified_email: Option<&str>,
) -> Option<LoggedOutVerification> {
    let intent = match verification_intent? {
        0 => LoggedOutVerificationIntent::KRegistration,
        1 => LoggedOutVerificationIntent::KResetPassword,
        _ => return None,
    };
    Some(LoggedOutVerification {
        intent,
        verified_email: verification_verified_email.unwrap_or("").to_string(),
    })
}

fn make_logged_in_verification(
    verification_intent: Option<i32>,
    verification_verified_email: Option<&str>,
) -> Option<LoggedInVerification> {
    let intent = match verification_intent? {
        0 => LoggedInVerificationIntent::KChangePassword,
        _ => return None,
    };
    Some(LoggedInVerification {
        intent,
        verified_email: verification_verified_email.unwrap_or("").to_string(),
    })
}

/// يقابل `brave_account::AccountStatePrefs`.
pub struct AccountStatePrefs<'a> {
    pref_service: &'a mut dyn PrefService,
}

impl<'a> AccountStatePrefs<'a> {
    /// يقابل المنشئ `(PrefService&)`.
    pub fn new(pref_service: &'a mut dyn PrefService) -> Self {
        Self { pref_service }
    }

    /// يقابل `SetLoggedOut()`: يكتب القاموس كله دفعة واحدة.
    pub fn set_logged_out(&mut self) {
        self.pref_service.set_dict(
            K_BRAVE_ACCOUNT_STATE,
            DictValue::new().set(keys::K_KIND, state_kinds::K_LOGGED_OUT),
        );
    }

    /// يقابل `SetLoggedIn(email, encrypted_authentication_token)`.
    pub fn set_logged_in(&mut self, email: &str, encrypted_authentication_token: &str) {
        assert!(!email.is_empty(), "CHECK(!email.empty())");
        assert!(
            !encrypted_authentication_token.is_empty(),
            "CHECK(!encrypted_authentication_token.empty())"
        );
        self.pref_service.set_dict(
            K_BRAVE_ACCOUNT_STATE,
            DictValue::new()
                .set(keys::K_KIND, state_kinds::K_LOGGED_IN)
                .set(keys::K_EMAIL, email)
                .set(keys::K_AUTHENTICATION_TOKEN, encrypted_authentication_token),
        );
    }

    /// يقابل `AddVerification(token, intent)`: يلصق خانة
    /// تحقق بالحالة الحالية دون تغيير الدخول/الخروج؛ وسم
    /// intent يجب أن يطابق الحالة الحالية وإلا إيقاف فوري.
    pub fn add_verification(
        &mut self,
        encrypted_verification_token: &str,
        intent: VerificationIntent,
    ) {
        assert!(
            !encrypted_verification_token.is_empty(),
            "CHECK(!encrypted_verification_token.empty())"
        );
        let intent_value = {
            let account_state = self.get_account_state();
            match intent {
                VerificationIntent::LoggedOutIntent(value) => {
                    assert!(
                        matches!(account_state, AccountState::LoggedOut(_)),
                        "CHECK(account_state->is_logged_out())"
                    );
                    value as i32
                }
                VerificationIntent::LoggedInIntent(value) => {
                    assert!(
                        matches!(account_state, AccountState::LoggedIn(_)),
                        "CHECK(account_state->is_logged_in())"
                    );
                    value as i32
                }
            }
        };
        self.pref_service
            .scoped_dict_pref_update(K_BRAVE_ACCOUNT_STATE)
            .set_in_place(
                keys::K_VERIFICATION,
                DictValue::new()
                    .set(keys::K_VERIFICATION_TOKEN, encrypted_verification_token)
                    .set(keys::K_VERIFICATION_INTENT, intent_value),
            );
    }

    /// يقابل `SetVerificationVerifiedEmail(email)`: إن
    /// غابت الخانة (سبقها إلغاء متزامن) تُسقط الكتابة كما
    /// في تعليق الأصل بدل الانهيار.
    pub fn set_verification_verified_email(&mut self, verification_verified_email: &str) {
        assert!(
            !verification_verified_email.is_empty(),
            "CHECK(!verification_verified_email.empty())"
        );
        if self
            .pref_service
            .get_dict(K_BRAVE_ACCOUNT_STATE)
            .find_dict(keys::K_VERIFICATION)
            .is_none()
        {
            return;
        }
        self.pref_service
            .scoped_dict_pref_update(K_BRAVE_ACCOUNT_STATE)
            .find_dict_mut(keys::K_VERIFICATION)
            .expect("CHECK_DEREF(FindDict(kVerification))")
            .set_in_place(
                keys::K_VERIFICATION_VERIFIED_EMAIL,
                verification_verified_email,
            );
    }

    /// يقابل `ClearVerification()`: لا أثر إن غابت الخانة.
    pub fn clear_verification(&mut self) {
        self.pref_service
            .scoped_dict_pref_update(K_BRAVE_ACCOUNT_STATE)
            .remove(keys::K_VERIFICATION);
    }

    /// يقابل `GetAccountState()`: جدار حماية ضد prefs
    /// مُلاعب بها — نفس ثوابت الكاتبين على الخروج.
    pub fn get_account_state(&self) -> AccountState {
        let account_state = self.pref_service.get_dict(K_BRAVE_ACCOUNT_STATE);
        let authentication_token = account_state.find_string(keys::K_AUTHENTICATION_TOKEN);
        let email = account_state.find_string(keys::K_EMAIL);
        let kind = account_state.find_string(keys::K_KIND);
        let verification = account_state.find_dict(keys::K_VERIFICATION);
        let verification_intent =
            verification.and_then(|dict| dict.find_int(keys::K_VERIFICATION_INTENT));
        let verification_token =
            verification.and_then(|dict| dict.find_string(keys::K_VERIFICATION_TOKEN));
        let verification_verified_email =
            verification.and_then(|dict| dict.find_string(keys::K_VERIFICATION_VERIFIED_EMAIL));

        assert!(
            (verification.is_none()
                && verification_intent.is_none()
                && verification_token.is_none()
                && verification_verified_email.is_none())
                || (verification.is_some()
                    && verification_intent.is_some()
                    && verification_token.is_some_and(|token| !token.is_empty())
                    && verification_verified_email
                        .is_none_or(|verified_email| !verified_email.is_empty())),
            "CHECK(verification shape)"
        );

        let kind = kind.expect("CHECK(kind)");
        if kind == state_kinds::K_LOGGED_IN {
            let authentication_token = authentication_token
                .filter(|token| !token.is_empty())
                .expect("CHECK(authentication_token && !empty)");
            let _ = authentication_token;
            let email = email
                .filter(|email| !email.is_empty())
                .expect("CHECK(email && !empty)");
            let logged_in_verification =
                make_logged_in_verification(verification_intent, verification_verified_email);
            assert_eq!(
                verification.is_none(),
                logged_in_verification.is_none(),
                "CHECK(!verification == !logged_in_verification)"
            );
            return AccountState::LoggedIn(LoggedInState {
                email: email.to_string(),
                verification: logged_in_verification,
            });
        }

        assert_eq!(
            kind,
            state_kinds::K_LOGGED_OUT,
            "CHECK_EQ(kind, kLoggedOut)"
        );
        let logged_out_verification =
            make_logged_out_verification(verification_intent, verification_verified_email);
        assert_eq!(
            verification.is_none(),
            logged_out_verification.is_none(),
            "CHECK(!verification == !logged_out_verification)"
        );
        AccountState::LoggedOut(LoggedOutState {
            verification: logged_out_verification,
        })
    }

    /// يقابل `GetAuthenticationToken()`: فارغ إن غاب.
    pub fn get_authentication_token(&self) -> String {
        self.pref_service
            .get_dict(K_BRAVE_ACCOUNT_STATE)
            .find_string(keys::K_AUTHENTICATION_TOKEN)
            .unwrap_or("")
            .to_string()
    }

    /// يقابل `GetVerificationToken(intent)`: فارغ إن لم
    /// توجد خانة مطابقة لـintent في الحالة الحالية.
    pub fn get_verification_token(&self, intent: VerificationIntent) -> String {
        let has_matching_verification = {
            let account_state = self.get_account_state();
            match intent {
                VerificationIntent::LoggedOutIntent(value) => match &account_state {
                    AccountState::LoggedOut(state) => state
                        .verification
                        .as_ref()
                        .is_some_and(|verification| verification.intent == value),
                    AccountState::LoggedIn(_) => false,
                },
                VerificationIntent::LoggedInIntent(value) => match &account_state {
                    AccountState::LoggedIn(state) => state
                        .verification
                        .as_ref()
                        .is_some_and(|verification| verification.intent == value),
                    AccountState::LoggedOut(_) => false,
                },
            }
        };
        if !has_matching_verification {
            return String::new();
        }
        self.pref_service
            .get_dict(K_BRAVE_ACCOUNT_STATE)
            .find_dict(keys::K_VERIFICATION)
            .expect("CHECK_DEREF(FindDict(kVerification))")
            .find_string(keys::K_VERIFICATION_TOKEN)
            .unwrap_or("")
            .to_string()
    }

    /// يقابل `GetCachedServiceToken(service_name)` مع
    /// `now_micros` بدل `base::Time::Now()` (انظر رأس
    /// الملف): فارغ إن غاب التوكن أو بلغ عمره الحد.
    pub fn get_cached_service_token(&self, service_name: &str, now_micros: i64) -> String {
        assert!(!service_name.is_empty(), "CHECK(!service_name.empty())");
        let account_state = self.pref_service.get_dict(K_BRAVE_ACCOUNT_STATE);
        let Some(service) = account_state
            .find_dict(keys::K_SERVICE_TOKENS)
            .and_then(|tokens| tokens.find_dict(service_name))
        else {
            return String::new();
        };
        let Some(encrypted_service_token) = service.find_string(keys::K_SERVICE_TOKEN) else {
            return String::new();
        };
        let Some(last_fetched_micros) = service
            .find_string(keys::K_LAST_FETCHED)
            .and_then(|value| value.parse::<i64>().ok())
        else {
            return String::new();
        };
        let max_age_micros = K_SERVICE_TOKEN_MAX_AGE.as_micros() as i64;
        if now_micros - last_fetched_micros >= max_age_micros {
            return String::new();
        }
        encrypted_service_token.to_string()
    }

    /// يقابل `UpdateEmail(email)`.
    pub fn update_email(&mut self, email: &str) {
        assert!(!email.is_empty(), "CHECK(!email.empty())");
        self.pref_service
            .scoped_dict_pref_update(K_BRAVE_ACCOUNT_STATE)
            .set_in_place(keys::K_EMAIL, email);
    }

    /// يقابل `CacheServiceToken(service_name, token)` مع
    /// `now_micros` بدل `base::Time::Now()` (انظر رأس الملف).
    pub fn cache_service_token(
        &mut self,
        service_name: &str,
        encrypted_service_token: &str,
        now_micros: i64,
    ) {
        assert!(!service_name.is_empty(), "CHECK(!service_name.empty())");
        assert!(
            !encrypted_service_token.is_empty(),
            "CHECK(!encrypted_service_token.empty())"
        );
        self.pref_service
            .scoped_dict_pref_update(K_BRAVE_ACCOUNT_STATE)
            .ensure_dict(keys::K_SERVICE_TOKENS)
            .set_in_place(
                service_name,
                DictValue::new()
                    .set(keys::K_SERVICE_TOKEN, encrypted_service_token)
                    .set(keys::K_LAST_FETCHED, now_micros.to_string().as_str()),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounds::TestingPrefServiceSimple;
    use crate::brave_account_prefs::register_prefs;

    fn seeded() -> TestingPrefServiceSimple {
        let mut prefs = TestingPrefServiceSimple::new();
        register_prefs(Some(&mut prefs));
        prefs
    }

    #[test]
    fn logged_out_then_logged_in_round_trip() {
        let mut prefs = seeded();
        let mut state = AccountStatePrefs::new(&mut prefs);
        state.set_logged_out();
        assert_eq!(
            state.get_account_state(),
            AccountState::LoggedOut(LoggedOutState { verification: None })
        );
        assert_eq!(state.get_authentication_token(), "");

        state.set_logged_in("user@example.com", "encrypted-token");
        assert_eq!(
            state.get_account_state(),
            AccountState::LoggedIn(LoggedInState {
                email: "user@example.com".to_string(),
                verification: None,
            })
        );
        assert_eq!(state.get_authentication_token(), "encrypted-token");

        state.update_email("new@example.com");
        match state.get_account_state() {
            AccountState::LoggedIn(logged_in) => assert_eq!(logged_in.email, "new@example.com"),
            other => panic!("expected logged-in, got {other:?}"),
        }

        state.set_logged_out();
        assert_eq!(state.get_authentication_token(), "");
    }

    #[test]
    fn verification_slot_lifecycle() {
        let mut prefs = seeded();
        let mut state = AccountStatePrefs::new(&mut prefs);
        state.set_logged_out();
        state.add_verification(
            "encrypted-verification",
            VerificationIntent::LoggedOutIntent(LoggedOutVerificationIntent::KRegistration),
        );
        assert_eq!(
            state.get_verification_token(VerificationIntent::LoggedOutIntent(
                LoggedOutVerificationIntent::KRegistration
            )),
            "encrypted-verification"
        );
        // intent غير مطابق يعيد فارغًا.
        assert_eq!(
            state.get_verification_token(VerificationIntent::LoggedOutIntent(
                LoggedOutVerificationIntent::KResetPassword
            )),
            ""
        );
        state.set_verification_verified_email("user@example.com");
        match state.get_account_state() {
            AccountState::LoggedOut(logged_out) => {
                let verification = logged_out.verification.expect("slot present");
                assert_eq!(verification.verified_email, "user@example.com");
            }
            other => panic!("expected logged-out, got {other:?}"),
        }
        state.clear_verification();
        // كتابة بريد موثّق بعد مسح الخانة تُسقط لا تنهار.
        state.set_verification_verified_email("late@example.com");
        assert_eq!(
            state.get_account_state(),
            AccountState::LoggedOut(LoggedOutState { verification: None })
        );
    }

    #[test]
    #[should_panic(expected = "is_logged_out")]
    fn add_verification_intent_must_match_state() {
        let mut prefs = seeded();
        let mut state = AccountStatePrefs::new(&mut prefs);
        state.set_logged_in("user@example.com", "encrypted-token");
        state.add_verification(
            "encrypted-verification",
            VerificationIntent::LoggedOutIntent(LoggedOutVerificationIntent::KRegistration),
        );
    }

    #[test]
    fn service_token_cache_and_expiry() {
        let mut prefs = seeded();
        let mut state = AccountStatePrefs::new(&mut prefs);
        state.set_logged_in("user@example.com", "encrypted-token");
        let fetched_at: i64 = 1_000_000_000;
        assert_eq!(state.get_cached_service_token("premium", fetched_at), "");
        state.cache_service_token("premium", "encrypted-service", fetched_at);
        assert_eq!(
            state.get_cached_service_token("premium", fetched_at),
            "encrypted-service"
        );
        let max_age = K_SERVICE_TOKEN_MAX_AGE.as_micros() as i64;
        assert_eq!(
            state.get_cached_service_token("premium", fetched_at + max_age - 1),
            "encrypted-service"
        );
        // عند الحد تمامًا منتهٍ كما في `>=` الأصل.
        assert_eq!(
            state.get_cached_service_token("premium", fetched_at + max_age),
            ""
        );
        assert_eq!(state.get_cached_service_token("sync", fetched_at), "");
    }

    #[test]
    #[should_panic(expected = "CHECK(kind)")]
    fn tampered_prefs_without_kind_panic() {
        let mut prefs = seeded();
        prefs.set_dict(K_BRAVE_ACCOUNT_STATE, DictValue::new());
        let state = AccountStatePrefs::new(&mut prefs);
        let _ = state.get_account_state();
    }

    #[test]
    #[should_panic(expected = "verification shape")]
    fn tampered_verification_shape_panics() {
        let mut prefs = seeded();
        prefs.set_dict(
            K_BRAVE_ACCOUNT_STATE,
            DictValue::new()
                .set(keys::K_KIND, state_kinds::K_LOGGED_OUT)
                .set(
                    keys::K_VERIFICATION,
                    DictValue::new().set(keys::K_VERIFICATION_INTENT, 0),
                ),
        );
        let state = AccountStatePrefs::new(&mut prefs);
        let _ = state.get_account_state();
    }
}
