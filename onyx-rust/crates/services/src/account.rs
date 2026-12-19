//! Account — مقابلنا الخاص: حساب واحد بخدمات تابعة
//! وتوكن لكل خدمة واستحقاقات، بنفس تدفقات الأصل
//! (تسجيل/تحقق OTP/دخول/خروج/إعادة تعيين/تغيير/حذف)
//! وأخطائه المصنفة. هنا خدمة هوية محلية مختبرة؛
//! الإنتاجي يحتاج OPAQUE وبريد نطاقنا ومزود دفع بحسابنا
//! (قرارات SVC-STUDY2) فلا يُدّعى قيامها. أسماء الخدمات
//! التابعة من كريت account الحالي عبر واجهته.

use crate::crypto::{ct_eq, derive_key, framed_material, hex, hmac_sha256, password_hash};
use crate::ServiceId;
use std::collections::BTreeMap;

pub const OTP_TTL_SECS: i64 = 10 * 60;
pub const OTP_MAX_ATTEMPTS: u32 = 5;
pub const SESSION_TTL_SECS: i64 = 30 * 24 * 3600;
pub const SERVICE_TOKEN_TTL_SECS: i64 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountError {
    /// ميزة الحساب مطفأة (افتراضي الأصل) ولا ميزة تابعة
    /// مفعّلة تفتحه: لا تسجيل ولا دخول، كما غياب الخدمة
    /// في الأصل (مصنعها `CHECK(IsBraveAccountEnabled())`).
    FeatureDisabled,
    InvalidEmail,
    WeakPassword,
    EmailTaken,
    UnknownAccount,
    WrongPassword,
    NotVerified,
    BadOtp,
    OtpExpired,
    OtpLocked,
    BadSession,
    SessionExpired,
    WrongServiceToken,
    /// إنتروبيا/ملح أقصر من الحد: توكن/OTP قابل للتخمين.
    WeakEntropy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountState {
    SignedOut,
    PendingVerification,
    SignedIn,
}

struct Account {
    salt: Vec<u8>,
    password_hash: [u8; 32],
    verified: bool,
    otp_hash: Option<[u8; 32]>,
    otp_expiry: i64,
    otp_attempts: u32,
    entitlements: BTreeMap<String, i64>, // product -> expiry
}

struct Session {
    email: String,
    expiry: i64,
}

/// خدمة هوية مقابلنا (محلية). كلمة السر لا تُحفظ صريحة
/// ولا تظهر في أي توكن؛ توكن خدمة لا يفتح خدمة أخرى.
pub struct AccountService {
    /// `kBraveAccount` في الأصل
    /// `FEATURE_DISABLED_BY_DEFAULT`
    /// (`components/brave_account/features.cc:17`).
    pub feature_enabled: bool,
    /// `kEmailAliases` تابعة: تفعيلها يفتح الحساب
    /// (`features.cc:24-28`) وهي بدورها معطّلة افتراضيًا.
    pub email_aliases_feature_enabled: bool,
    /// `kEmailAliasesEnabled` مسجل true؛ يفرّق جواب
    /// البروفايل عن جواب العملية كلها (`features.cc:35-43`).
    pub email_aliases_enabled_pref: bool,
    accounts: BTreeMap<String, Account>,
    sessions: BTreeMap<String, Session>,
    server_key: [u8; 32],
}

impl AccountService {
    pub fn new(server_entropy: &[u8]) -> Self {
        Self {
            feature_enabled: false,
            email_aliases_feature_enabled: false,
            email_aliases_enabled_pref: true,
            accounts: BTreeMap::new(),
            sessions: BTreeMap::new(),
            server_key: derive_key(server_entropy, "onyx-account/server"),
        }
    }

    /// `IsBraveAccountEnabled` حرفيًا: ميزة الحساب أو
    /// ميزة تابعة مفعّلة (`features.cc:23-29`).
    pub fn is_enabled(&self) -> bool {
        self.feature_enabled || self.email_aliases_feature_enabled
    }

    /// `IsBraveAccountEnabledForProfile` حرفيًا
    /// (`features.cc:35-43`): التابعة للبروفايل تحتاج
    /// ميزتها وإعداد البروفايل معًا.
    pub fn is_enabled_for_profile(&self) -> bool {
        self.feature_enabled
            || (self.email_aliases_feature_enabled && self.email_aliases_enabled_pref)
    }

    /// صورة موحدة للمفتاح: قصّ وصغير الحروف، فلا حسابان
    /// لبريد واحد باختلاف حالة.
    pub fn normalize_email(email: &str) -> String {
        email.trim().to_ascii_lowercase()
    }

    pub fn valid_email(email: &str) -> bool {
        let email = Self::normalize_email(email);
        if email.len() > 254 || email.bytes().any(|b| b <= b' ' || b == 0x7f) {
            return false;
        }
        let mut parts = email.split('@');
        let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
            return false;
        };
        if local.is_empty()
            || local.len() > 64
            || local.starts_with('.')
            || local.ends_with('.')
            || local.contains("..")
        {
            return false;
        }
        crate::validate_host(domain).is_ok()
            && domain.contains('.')
            && domain
                .rsplit('.')
                .next()
                .map(|tld| tld.len() >= 2 && tld.bytes().all(|b| b.is_ascii_alphabetic()))
                .unwrap_or(false)
    }

    fn otp_hash(&self, email: &str, otp: &str) -> [u8; 32] {
        hmac_sha256(
            &self.server_key,
            &framed_material("onyx-account/otp/v1", &[email.as_bytes(), otp.as_bytes()]),
        )
    }

    pub fn password_strength(password: &str) -> u32 {
        let mut score = 0;
        if password.chars().count() >= 10 {
            score += 1;
        }
        if password.chars().any(|c| c.is_ascii_digit()) {
            score += 1;
        }
        if password.chars().any(|c| c.is_ascii_uppercase())
            && password.chars().any(|c| c.is_ascii_lowercase())
        {
            score += 1;
        }
        if password.chars().any(|c| !c.is_alphanumeric()) {
            score += 1;
        }
        score
    }

    /// تسجيل: يرجع رمز OTP ليُرسل ببريد نطاقنا عند قيامه
    /// (هنا يرجع للمنادي المحلي فقط، لا بريد مدّعى).
    pub fn register(
        &mut self,
        email: &str,
        password: &str,
        salt: &[u8],
        otp_entropy: &[u8],
        now: i64,
    ) -> Result<String, AccountError> {
        if !self.is_enabled() {
            return Err(AccountError::FeatureDisabled);
        }
        if !Self::valid_email(email) {
            return Err(AccountError::InvalidEmail);
        }
        let email = &Self::normalize_email(email);
        if salt.len() < 16 || otp_entropy.len() < 8 {
            return Err(AccountError::WeakEntropy);
        }
        if Self::password_strength(password) < 2 {
            return Err(AccountError::WeakPassword);
        }
        if self.accounts.contains_key(email) {
            return Err(AccountError::EmailTaken);
        }
        let otp = format!(
            "{:06}",
            u64::from_be_bytes(otp_entropy[..8].try_into().unwrap()) % 1_000_000
        );
        self.accounts.insert(
            email.into(),
            Account {
                salt: salt.to_vec(),
                password_hash: password_hash(salt, password),
                verified: false,
                otp_hash: Some(self.otp_hash(email, &otp)),
                otp_expiry: now + OTP_TTL_SECS,
                otp_attempts: 0,
                entitlements: BTreeMap::new(),
            },
        );
        Ok(otp)
    }

    pub fn verify_otp(&mut self, email: &str, otp: &str, now: i64) -> Result<(), AccountError> {
        let email = Self::normalize_email(email);
        let candidate = self.otp_hash(&email, otp);
        let account = self
            .accounts
            .get_mut(&email)
            .ok_or(AccountError::UnknownAccount)?;
        if account.otp_attempts >= OTP_MAX_ATTEMPTS {
            return Err(AccountError::OtpLocked);
        }
        if now > account.otp_expiry {
            return Err(AccountError::OtpExpired);
        }
        let expected = account.otp_hash.ok_or(AccountError::BadOtp)?;
        if !ct_eq(&candidate, &expected) {
            account.otp_attempts += 1;
            return Err(AccountError::BadOtp);
        }
        account.verified = true;
        account.otp_hash = None;
        Ok(())
    }

    pub fn sign_in(
        &mut self,
        email: &str,
        password: &str,
        session_entropy: &[u8],
        now: i64,
    ) -> Result<String, AccountError> {
        if !self.is_enabled() {
            return Err(AccountError::FeatureDisabled);
        }
        if session_entropy.len() < 16 {
            return Err(AccountError::WeakEntropy);
        }
        let email = &Self::normalize_email(email);
        let account = self
            .accounts
            .get(email)
            .ok_or(AccountError::UnknownAccount)?;
        if !account.verified {
            return Err(AccountError::NotVerified);
        }
        if !ct_eq(
            &password_hash(&account.salt, password),
            &account.password_hash,
        ) {
            return Err(AccountError::WrongPassword);
        }
        let token = hex(&hmac_sha256(
            &self.server_key,
            &framed_material(
                "onyx-account/session/v1",
                &[session_entropy, email.as_bytes()],
            ),
        ));
        self.sessions.insert(
            token.clone(),
            Session {
                email: email.into(),
                expiry: now + SESSION_TTL_SECS,
            },
        );
        Ok(token)
    }

    pub fn sign_out(&mut self, session: &str) {
        self.sessions.remove(session);
    }

    fn session_email(&self, session: &str, now: i64) -> Result<&str, AccountError> {
        let s = self.sessions.get(session).ok_or(AccountError::BadSession)?;
        if now > s.expiry {
            return Err(AccountError::SessionExpired);
        }
        Ok(&s.email)
    }

    pub fn state(&self, session: Option<&str>, now: i64) -> AccountState {
        match session {
            Some(s) if self.session_email(s, now).is_ok() => AccountState::SignedIn,
            _ => AccountState::SignedOut,
        }
    }

    /// توكن خدمة تابعة ضيق النطاق والمدة، باسم الخدمة من
    /// كريت account الحالي.
    pub fn service_token(
        &self,
        session: &str,
        service: ServiceId,
        now: i64,
    ) -> Result<String, AccountError> {
        let email = self.session_email(session, now)?;
        let expiry = now + SERVICE_TOKEN_TTL_SECS;
        let mac = hex(&hmac_sha256(
            &self.server_key,
            &framed_material(
                "onyx-account/service-token/v1",
                &[
                    email.as_bytes(),
                    service.key().as_bytes(),
                    &expiry.to_be_bytes(),
                ],
            ),
        ));
        Ok(format!("{}.{expiry}.{mac}", service.key()))
    }

    pub fn verify_service_token(
        &self,
        token: &str,
        service: ServiceId,
        email: &str,
        now: i64,
    ) -> Result<(), AccountError> {
        let email = &Self::normalize_email(email);
        let mut parts = token.split('.');
        let (key, expiry, mac) = match (parts.next(), parts.next(), parts.next(), parts.next()) {
            (Some(k), Some(e), Some(m), None) => (k, e, m),
            _ => return Err(AccountError::WrongServiceToken),
        };
        if key != service.key() {
            return Err(AccountError::WrongServiceToken);
        }
        let expiry: i64 = expiry
            .parse()
            .map_err(|_| AccountError::WrongServiceToken)?;
        if now > expiry {
            return Err(AccountError::SessionExpired);
        }
        if expiry.saturating_sub(now) > SERVICE_TOKEN_TTL_SECS + 60 {
            return Err(AccountError::WrongServiceToken);
        }
        let expected = hex(&hmac_sha256(
            &self.server_key,
            &framed_material(
                "onyx-account/service-token/v1",
                &[
                    email.as_bytes(),
                    service.key().as_bytes(),
                    &expiry.to_be_bytes(),
                ],
            ),
        ));
        if ct_eq(expected.as_bytes(), mac.as_bytes()) {
            Ok(())
        } else {
            Err(AccountError::WrongServiceToken)
        }
    }

    pub fn change_password(
        &mut self,
        session: &str,
        old: &str,
        new: &str,
        now: i64,
    ) -> Result<(), AccountError> {
        let email = self.session_email(session, now)?.to_string();
        if Self::password_strength(new) < 2 {
            return Err(AccountError::WeakPassword);
        }
        let account = self.accounts.get_mut(&email).unwrap();
        if !ct_eq(&password_hash(&account.salt, old), &account.password_hash) {
            return Err(AccountError::WrongPassword);
        }
        account.password_hash = password_hash(&account.salt, new);
        // تغيير كلمة السر يلغي بقية الجلسات فورًا.
        self.sessions
            .retain(|token, s| token == session || s.email != email);
        Ok(())
    }

    /// استحقاق منتج مدفوع (Talk/...) بلا دفع مدّعى:
    /// المنح من بوابة دفعنا عند قيامها فقط.
    pub fn grant_entitlement(&mut self, email: &str, product: &str, expiry: i64) {
        if let Some(a) = self.accounts.get_mut(&Self::normalize_email(email)) {
            a.entitlements.insert(product.into(), expiry);
        }
    }
    pub fn entitled(&self, email: &str, product: &str, now: i64) -> bool {
        self.accounts
            .get(&Self::normalize_email(email))
            .and_then(|a| a.entitlements.get(product))
            .map(|expiry| now <= *expiry)
            .unwrap_or(false)
    }

    /// حذف حساب يمحو فعلًا مع جلساته.
    pub fn delete_account(&mut self, session: &str, now: i64) -> Result<(), AccountError> {
        let email = self.session_email(session, now)?.to_string();
        self.accounts.remove(&email);
        self.sessions.retain(|_, s| s.email != email);
        Ok(())
    }
}

/// قيمة في قاموس حالة الحساب المحفوظ، بالأنواع التي
/// يستعملها مخطط الأصل فقط (نص/عدد/قاموس فرعي).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountStateValue {
    String(String),
    Int(i64),
    Dict(BTreeMap<String, AccountStateValue>),
}

impl From<&str> for AccountStateValue {
    fn from(value: &str) -> Self {
        AccountStateValue::String(value.to_string())
    }
}

impl From<i64> for AccountStateValue {
    fn from(value: i64) -> Self {
        AccountStateValue::Int(value)
    }
}

impl From<BTreeMap<String, AccountStateValue>> for AccountStateValue {
    fn from(value: BTreeMap<String, AccountStateValue>) -> Self {
        AccountStateValue::Dict(value)
    }
}

/// حالة الحساب كما تخرج للواجهات (اتحاد mojom في
/// كريت account الحالي)، لا حالة جلسة الخدمة المحلية.
pub type AccountStateView = onyx_rust_account::brave_account_mojom::AccountState;

/// عرض مكتوب النوع على قاموس `brave.account.state`
/// (TEAM15: الفجوة المعلنة في TEAM14)، مرآة
/// `AccountStatePrefs` في
/// `components/brave_account/brave_account_state_prefs.{h,cc}`
/// بمفاتيح/أنواع كريت account الحالي لا بنسخها.
/// كل انتقال يكتب القاموس كله دفعة واحدة كما الأصل
/// (`pref_names.h:11-14`)، والتوكنات المحفوظة مشفرة
/// عند المضيف (OSCrypt في الأصل) فلا تُحفظ صريحة
/// هنا ولا يُدّعى تشفير مضيف. الحفظ الفعلي في ملف
/// البروفايل وإشعار المراقبين عند مالك shell/المضيف؛
/// هذا السطح من جهة الخدمة فقط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountStatePrefs {
    dict: BTreeMap<String, AccountStateValue>,
}

impl Default for AccountStatePrefs {
    /// الافتراضي المسجل في الأصل بلا بوابة feature
    /// (`prefs.cc:17-27`): `{kind: logged-out}`.
    fn default() -> Self {
        let mut dict = BTreeMap::new();
        dict.insert(
            onyx_rust_account::brave_account_pref_names::keys::K_KIND.to_string(),
            onyx_rust_account::brave_account_pref_names::state_kinds::K_LOGGED_OUT.into(),
        );
        Self { dict }
    }
}

impl AccountStatePrefs {
    /// قاموس محفوظ كما قُرئ من البروفايل؛ الترحيل
    /// بعده صراحة كما ترتيب الأصل.
    pub fn from_dict(dict: BTreeMap<String, AccountStateValue>) -> Self {
        Self { dict }
    }

    pub fn dict(&self) -> &BTreeMap<String, AccountStateValue> {
        &self.dict
    }

    pub fn into_dict(self) -> BTreeMap<String, AccountStateValue> {
        self.dict
    }

    fn find_string<'a>(
        dict: &'a BTreeMap<String, AccountStateValue>,
        key: &str,
    ) -> Option<&'a str> {
        match dict.get(key) {
            Some(AccountStateValue::String(value)) => Some(value),
            _ => None,
        }
    }

    fn find_dict<'a>(
        dict: &'a BTreeMap<String, AccountStateValue>,
        key: &str,
    ) -> Option<&'a BTreeMap<String, AccountStateValue>> {
        match dict.get(key) {
            Some(AccountStateValue::Dict(value)) => Some(value),
            _ => None,
        }
    }

    /// `MigrateObsoleteProfilePrefs` (`prefs.cc:29-43`):
    /// قاموس قديم بلا `kind` نصي يُختم logged-out،
    /// ويعمل ولو الميزة مطفأة؛ الموجود لا يُمس.
    pub fn migrate_obsolete_profile_prefs(&mut self) {
        use onyx_rust_account::brave_account_pref_names::{keys, state_kinds};
        if Self::find_string(&self.dict, keys::K_KIND).is_none() {
            self.dict
                .insert(keys::K_KIND.to_string(), state_kinds::K_LOGGED_OUT.into());
        }
    }

    /// `SetLoggedOut`: القاموس كله `{kind: logged-out}`،
    /// فلا بريد ولا توكن ولا تحقق يبقى بعده.
    pub fn set_logged_out(&mut self) {
        *self = Self::default();
    }

    /// `SetLoggedIn`: القاموس كله من جديد (لا تحقق ولا
    /// توكنات خدمة سابقة)، وCHECK الأصل على فراغ
    /// البريد/التوكن المشفر إيقاف فوري (بند 19).
    pub fn set_logged_in(&mut self, email: &str, encrypted_authentication_token: &str) {
        use onyx_rust_account::brave_account_pref_names::{keys, state_kinds};
        assert!(!email.is_empty(), "CHECK(!email.empty())");
        assert!(
            !encrypted_authentication_token.is_empty(),
            "CHECK(!encrypted_authentication_token.empty())"
        );
        self.dict = BTreeMap::from([
            (keys::K_KIND.to_string(), state_kinds::K_LOGGED_IN.into()),
            (keys::K_EMAIL.to_string(), email.into()),
            (
                keys::K_AUTHENTICATION_TOKEN.to_string(),
                encrypted_authentication_token.into(),
            ),
        ]);
    }

    /// `AddVerification`: خانة تحقق على الحالة الحالية
    /// دون تغيير دخول/خروج؛ وسم النية يجب أن يطابق
    /// الحالة وإلا CHECK الأصل.
    pub fn add_verification(
        &mut self,
        encrypted_verification_token: &str,
        intent: onyx_rust_account::brave_account_mojom::VerificationIntent,
    ) {
        use onyx_rust_account::brave_account_mojom::VerificationIntent;
        use onyx_rust_account::brave_account_pref_names::keys;
        assert!(
            !encrypted_verification_token.is_empty(),
            "CHECK(!encrypted_verification_token.empty())"
        );
        let intent_value: i64 = match intent {
            VerificationIntent::LoggedOutIntent(intent) => {
                assert!(
                    matches!(self.account_state(), AccountStateView::LoggedOut(_)),
                    "CHECK(account_state->is_logged_out())"
                );
                intent as i64
            }
            VerificationIntent::LoggedInIntent(intent) => {
                assert!(
                    matches!(self.account_state(), AccountStateView::LoggedIn(_)),
                    "CHECK(account_state->is_logged_in())"
                );
                intent as i64
            }
        };
        self.dict.insert(
            keys::K_VERIFICATION.to_string(),
            BTreeMap::from([
                (
                    keys::K_VERIFICATION_TOKEN.to_string(),
                    encrypted_verification_token.into(),
                ),
                (keys::K_VERIFICATION_INTENT.to_string(), intent_value.into()),
            ])
            .into(),
        );
    }

    /// `SetVerificationVerifiedEmail`: بلا خانة تحقق
    /// (أُلغيت من سطح آخر) تُسقط الكتابة لا تنهار،
    /// كما تعليل الأصل حرفيًا (`state_prefs.cc:97-118`).
    pub fn set_verification_verified_email(&mut self, verification_verified_email: &str) {
        use onyx_rust_account::brave_account_pref_names::keys;
        assert!(
            !verification_verified_email.is_empty(),
            "CHECK(!verification_verified_email.empty())"
        );
        if let Some(AccountStateValue::Dict(verification)) = self.dict.get_mut(keys::K_VERIFICATION)
        {
            verification.insert(
                keys::K_VERIFICATION_VERIFIED_EMAIL.to_string(),
                verification_verified_email.into(),
            );
        }
    }

    /// `ClearVerification`: إزالة الخانة وحدها؛ غيابها
    /// لا عملية.
    pub fn clear_verification(&mut self) {
        self.dict
            .remove(onyx_rust_account::brave_account_pref_names::keys::K_VERIFICATION);
    }

    /// `GetAccountState` بجدار الأصل ضد prefs معبث
    /// بها (`state_prefs.cc:125-174`): الثوابت نفسها
    /// عند الخروج كما عند الدخول، وخرقها CHECK فوري
    /// لا قيمة آمنة مخترعة (بندا 19/20). نية تحقق
    /// غير معروفة القيمة تخرق `!verification ==
    /// !made` فتقف كما الأصل.
    pub fn account_state(&self) -> AccountStateView {
        use onyx_rust_account::brave_account_mojom::{
            LoggedInState, LoggedInVerification, LoggedInVerificationIntent, LoggedOutState,
            LoggedOutVerification, LoggedOutVerificationIntent,
        };
        use onyx_rust_account::brave_account_pref_names::{keys, state_kinds};

        let authentication_token = Self::find_string(&self.dict, keys::K_AUTHENTICATION_TOKEN);
        let email = Self::find_string(&self.dict, keys::K_EMAIL);
        let kind = Self::find_string(&self.dict, keys::K_KIND);
        let verification = Self::find_dict(&self.dict, keys::K_VERIFICATION);
        let verification_intent =
            verification.and_then(|v| match v.get(keys::K_VERIFICATION_INTENT) {
                Some(AccountStateValue::Int(value)) => Some(*value),
                _ => None,
            });
        let verification_token =
            verification.and_then(|v| Self::find_string(v, keys::K_VERIFICATION_TOKEN));
        let verification_verified_email =
            verification.and_then(|v| Self::find_string(v, keys::K_VERIFICATION_VERIFIED_EMAIL));

        assert!(
            (verification.is_none()
                && verification_intent.is_none()
                && verification_token.is_none()
                && verification_verified_email.is_none())
                || (verification.is_some()
                    && verification_intent.is_some()
                    && verification_token.is_some_and(|t| !t.is_empty())
                    && verification_verified_email.is_none_or(|e| !e.is_empty())),
            "CHECK(verification slot shape)"
        );

        let kind = kind.expect("CHECK(kind)");
        if kind == state_kinds::K_LOGGED_IN {
            assert!(
                authentication_token.is_some_and(|t| !t.is_empty()),
                "CHECK(authentication_token && !empty)"
            );
            let email = email
                .filter(|e| !e.is_empty())
                .expect("CHECK(email && !empty)");
            let made = verification_intent.and_then(|value| {
                let intent = match value {
                    0 => LoggedInVerificationIntent::KChangePassword,
                    _ => return None,
                };
                Some(LoggedInVerification {
                    intent,
                    verified_email: verification_verified_email.unwrap_or("").to_string(),
                })
            });
            assert_eq!(
                verification.is_none(),
                made.is_none(),
                "CHECK(!verification == !logged_in_verification)"
            );
            return AccountStateView::LoggedIn(LoggedInState {
                email: email.to_string(),
                verification: made,
            });
        }

        assert_eq!(
            kind,
            state_kinds::K_LOGGED_OUT,
            "CHECK_EQ(kind, logged-out)"
        );
        let made = verification_intent.and_then(|value| {
            let intent = match value {
                0 => LoggedOutVerificationIntent::KRegistration,
                1 => LoggedOutVerificationIntent::KResetPassword,
                _ => return None,
            };
            Some(LoggedOutVerification {
                intent,
                verified_email: verification_verified_email.unwrap_or("").to_string(),
            })
        });
        assert_eq!(
            verification.is_none(),
            made.is_none(),
            "CHECK(!verification == !logged_out_verification)"
        );
        AccountStateView::LoggedOut(LoggedOutState { verification: made })
    }

    /// `GetAuthenticationToken`: غائب/غير نصي = فارغ.
    pub fn authentication_token(&self) -> &str {
        Self::find_string(
            &self.dict,
            onyx_rust_account::brave_account_pref_names::keys::K_AUTHENTICATION_TOKEN,
        )
        .unwrap_or("")
    }

    /// `GetVerificationToken`: توكن خانة مطابقة للنية
    /// والحالة معًا، وإلا فارغ.
    pub fn verification_token(
        &self,
        intent: onyx_rust_account::brave_account_mojom::VerificationIntent,
    ) -> &str {
        use onyx_rust_account::brave_account_mojom::VerificationIntent;
        use onyx_rust_account::brave_account_pref_names::keys;
        let has_matching = match (intent, self.account_state()) {
            (VerificationIntent::LoggedOutIntent(want), AccountStateView::LoggedOut(state)) => {
                state.verification.is_some_and(|v| v.intent == want)
            }
            (VerificationIntent::LoggedInIntent(want), AccountStateView::LoggedIn(state)) => {
                state.verification.is_some_and(|v| v.intent == want)
            }
            _ => false,
        };
        if !has_matching {
            return "";
        }
        Self::find_dict(&self.dict, keys::K_VERIFICATION)
            .and_then(|v| Self::find_string(v, keys::K_VERIFICATION_TOKEN))
            .unwrap_or("")
    }

    /// `UpdateEmail`: CHECK فراغ كما الأصل؛ لا فحص
    /// حالة دخول في الأصل فلا نخترعه.
    pub fn update_email(&mut self, email: &str) {
        assert!(!email.is_empty(), "CHECK(!email.empty())");
        self.dict.insert(
            onyx_rust_account::brave_account_pref_names::keys::K_EMAIL.to_string(),
            email.into(),
        );
    }

    /// `CacheServiceToken`: توكن مشفر ووقت جلب بصيغة
    /// `base::TimeToValue` (نص ميكروثوانٍ منذ
    /// 1601-01-01 كما مثال `pref_names.h:39`)؛ الوقت
    /// يُمرَّر صراحة بدل ساعة خفية.
    pub fn cache_service_token(
        &mut self,
        service_name: &str,
        encrypted_service_token: &str,
        now_unix_secs: i64,
    ) {
        use onyx_rust_account::brave_account_pref_names::keys;
        assert!(!service_name.is_empty(), "CHECK(!service_name.empty())");
        assert!(
            !encrypted_service_token.is_empty(),
            "CHECK(!encrypted_service_token.empty())"
        );
        let last_fetched = (now_unix_secs + WINDOWS_EPOCH_OFFSET_SECS) * 1_000_000;
        let entry = BTreeMap::from([
            (
                keys::K_SERVICE_TOKEN.to_string(),
                encrypted_service_token.into(),
            ),
            (
                keys::K_LAST_FETCHED.to_string(),
                last_fetched.to_string().as_str().into(),
            ),
        ]);
        match self
            .dict
            .entry(keys::K_SERVICE_TOKENS.to_string())
            .or_insert_with(|| BTreeMap::new().into())
        {
            AccountStateValue::Dict(tokens) => {
                tokens.insert(service_name.to_string(), entry.into());
            }
            // EnsureDict في الأصل يستبدل غير القاموس.
            slot => {
                *slot = BTreeMap::from([(service_name.to_string(), entry.into())]).into();
            }
        }
    }

    /// `GetCachedServiceToken`: ناقص/فاسد الوقت أو
    /// عمره >= `kServiceTokenMaxAge` (6 أيام ناقص
    /// 10 دقائق من كريت account) = فارغ.
    pub fn cached_service_token(&self, service_name: &str, now_unix_secs: i64) -> &str {
        use onyx_rust_account::brave_account_pref_names::keys;
        assert!(!service_name.is_empty(), "CHECK(!service_name.empty())");
        let Some(service) = Self::find_dict(&self.dict, keys::K_SERVICE_TOKENS)
            .and_then(|tokens| Self::find_dict(tokens, service_name))
        else {
            return "";
        };
        let (Some(token), Some(last_fetched)) = (
            Self::find_string(service, keys::K_SERVICE_TOKEN),
            Self::find_string(service, keys::K_LAST_FETCHED).and_then(|v| v.parse::<i64>().ok()),
        ) else {
            return "";
        };
        let fetched_unix_secs = last_fetched / 1_000_000 - WINDOWS_EPOCH_OFFSET_SECS;
        let max_age = onyx_rust_account::brave_account_service_constants::K_SERVICE_TOKEN_MAX_AGE
            .as_secs() as i64;
        if now_unix_secs - fetched_unix_secs >= max_age {
            return "";
        }
        token
    }
}

/// فرق حقبة `base::Time` (1601) عن Unix بالثواني.
const WINDOWS_EPOCH_OFFSET_SECS: i64 = 11_644_473_600;

/// مضيف صفحة الحساب الداخلية كما `kBraveAccountHost`
/// (`components/constants/webui_url_constants.h:15`)؛
/// المخطط عندنا `onyx` كما صفحات shell الحالية
/// (الأصل chrome ويُعرض brave).
pub const ACCOUNT_PAGE_HOST: &str = "account";
pub const INTERNAL_PAGE_SCHEME: &str = "onyx";

/// قرار بوابة صفحة الحساب من جهة الخدمة، مرآة
/// `BraveAccountNavigationThrottle`
/// (`browser/brave_account/brave_account_navigation_throttle.cc`):
/// الميزة مطفأة أو الرابط ليس صفحة الحساب = لا بوابة
/// تُنشأ أصلًا؛ وصفحة الحساب بكل مساراتها لا تمر إلا
/// بتنقّل علوي تلقائي، وغيره يُلغى بخطأ رابط غير
/// صالح. تركيب البوابة على تنقّل المضيف عند مالكه.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountPageGate {
    NoThrottle,
    Proceed,
    CancelInvalidUrl,
}

impl AccountService {
    pub fn account_page_gate(
        &self,
        scheme: &str,
        host: &str,
        page_transition_auto_toplevel: bool,
    ) -> AccountPageGate {
        if !self.is_enabled() {
            return AccountPageGate::NoThrottle;
        }
        if scheme != INTERNAL_PAGE_SCHEME || host != ACCOUNT_PAGE_HOST {
            return AccountPageGate::NoThrottle;
        }
        if page_transition_auto_toplevel {
            AccountPageGate::Proceed
        } else {
            AccountPageGate::CancelInvalidUrl
        }
    }
}

/// اسم خدمة تابعة كما كريت account الحالي (شكل الواجهة).
pub fn dependent_service_name(
    service: onyx_rust_account::brave_account_mojom::Service,
) -> &'static str {
    onyx_rust_account::brave_account_utils::service_to_string(service)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_lifecycle_and_scoped_tokens() {
        let mut svc = AccountService::new(b"server-entropy-test");
        svc.feature_enabled = true;
        let otp = svc
            .register(
                "user@example.com",
                "Str0ng!pass",
                b"salt-salt-salt-16",
                &[1, 2, 3, 4, 5, 6, 7, 8],
                1000,
            )
            .unwrap();
        assert_eq!(
            svc.sign_in(
                "user@example.com",
                "Str0ng!pass",
                b"entropy-entropy-16",
                1000
            ),
            Err(AccountError::NotVerified)
        );
        assert_eq!(
            svc.verify_otp("user@example.com", "000000", 1000),
            Err(AccountError::BadOtp)
        );
        svc.verify_otp("user@example.com", &otp, 1000).unwrap();
        let session = svc
            .sign_in(
                "User@Example.COM",
                "Str0ng!pass",
                b"entropy-entropy-16",
                1000,
            )
            .unwrap();
        let token = svc.service_token(&session, ServiceId::Talk, 1000).unwrap();
        assert!(svc
            .verify_service_token(&token, ServiceId::Talk, "user@example.com", 1000)
            .is_ok());
        // توكن Talk لا يفتح غيره.
        assert_eq!(
            svc.verify_service_token(&token, ServiceId::Ads, "user@example.com", 1000),
            Err(AccountError::WrongServiceToken)
        );
        svc.grant_entitlement("user@example.com", "talk", 2000);
        assert!(svc.entitled("user@example.com", "talk", 1500));
        assert!(!svc.entitled("user@example.com", "talk", 2500));
        // إنتروبيا ضعيفة تُرفض، وتغيير كلمة السر يلغي
        // الجلسات الأخرى ويبقي الحالية.
        assert_eq!(
            svc.sign_in("user@example.com", "Str0ng!pass", b"short", 1000),
            Err(AccountError::WeakEntropy)
        );
        let other = svc
            .sign_in(
                "user@example.com",
                "Str0ng!pass",
                b"other-entropy-16!!",
                1000,
            )
            .unwrap();
        svc.change_password(&session, "Str0ng!pass", "NewStr0ng!pass", 1000)
            .unwrap();
        assert_eq!(svc.state(Some(&other), 1000), AccountState::SignedOut);
        assert_eq!(svc.state(Some(&session), 1000), AccountState::SignedIn);
        svc.delete_account(&session, 1000).unwrap();
        assert_eq!(
            svc.sign_in(
                "user@example.com",
                "Str0ng!pass",
                b"entropy-entropy-16",
                1000
            ),
            Err(AccountError::UnknownAccount)
        );
    }

    #[test]
    fn team14_account_feature_disabled_by_default() {
        let mut svc = AccountService::new(b"server-entropy-test");
        assert!(!svc.is_enabled() && !svc.is_enabled_for_profile());
        assert_eq!(
            svc.register(
                "user@example.com",
                "Str0ng!pass",
                b"salt-salt-salt-16",
                &[1, 2, 3, 4, 5, 6, 7, 8],
                1000,
            ),
            Err(AccountError::FeatureDisabled)
        );
        assert_eq!(
            svc.sign_in(
                "user@example.com",
                "Str0ng!pass",
                b"entropy-entropy-16",
                1000
            ),
            Err(AccountError::FeatureDisabled)
        );
        // التابعة تفتح العملية، وإعداد البروفايل يفرّق جوابه.
        svc.email_aliases_feature_enabled = true;
        assert!(svc.is_enabled() && svc.is_enabled_for_profile());
        svc.email_aliases_enabled_pref = false;
        assert!(svc.is_enabled() && !svc.is_enabled_for_profile());
    }

    #[test]
    fn team15_account_state_dict_default_migration_and_transitions() {
        use onyx_rust_account::brave_account_mojom::{
            LoggedInVerificationIntent, LoggedOutVerificationIntent, VerificationIntent,
        };
        // الافتراضي المسجل والترحيل بحالات prefs_unittest
        // الثلاث: فارغ يُختم، وموجود لا يُمس، وافتراضي
        // لا عملية.
        let mut prefs = AccountStatePrefs::default();
        assert_eq!(
            prefs.account_state(),
            AccountStateView::LoggedOut(onyx_rust_account::brave_account_mojom::LoggedOutState {
                verification: None
            })
        );
        let mut legacy = AccountStatePrefs::from_dict(BTreeMap::new());
        legacy.migrate_obsolete_profile_prefs();
        assert_eq!(legacy, AccountStatePrefs::default());
        let mut logged_in_seed = AccountStatePrefs::from_dict(BTreeMap::from([(
            "kind".to_string(),
            "logged-in".into(),
        )]));
        logged_in_seed.migrate_obsolete_profile_prefs();
        assert_eq!(
            AccountStatePrefs::find_string(logged_in_seed.dict(), "kind"),
            Some("logged-in")
        );

        // تسجيل: تحقق logged-out بنية 0، ثم بريد موثق،
        // ثم دخول يمحو الخانة كلها.
        prefs.add_verification(
            "enc-verification",
            VerificationIntent::LoggedOutIntent(LoggedOutVerificationIntent::KRegistration),
        );
        assert_eq!(
            prefs.verification_token(VerificationIntent::LoggedOutIntent(
                LoggedOutVerificationIntent::KRegistration
            )),
            "enc-verification"
        );
        assert_eq!(
            prefs.verification_token(VerificationIntent::LoggedOutIntent(
                LoggedOutVerificationIntent::KResetPassword
            )),
            ""
        );
        prefs.set_verification_verified_email("user@example.com");
        match prefs.account_state() {
            AccountStateView::LoggedOut(state) => {
                let v = state.verification.unwrap();
                assert_eq!(v.intent, LoggedOutVerificationIntent::KRegistration);
                assert_eq!(v.verified_email, "user@example.com");
            }
            other => panic!("{other:?}"),
        }
        prefs.set_logged_in("user@example.com", "enc-auth");
        assert_eq!(prefs.authentication_token(), "enc-auth");
        assert!(!prefs.dict().contains_key("verification"));

        // تغيير كلمة سر: خانة logged-in، وإلغاء من سطح
        // آخر يجعل كتابة البريد الموثق تسقط بلا انهيار.
        prefs.add_verification(
            "enc-change",
            VerificationIntent::LoggedInIntent(LoggedInVerificationIntent::KChangePassword),
        );
        prefs.clear_verification();
        prefs.set_verification_verified_email("user@example.com");
        match prefs.account_state() {
            AccountStateView::LoggedIn(state) => assert!(state.verification.is_none()),
            other => panic!("{other:?}"),
        }

        // توكن خدمة مخبأ: صالح قبل الحد وفارغ عنده
        // (6 أيام ناقص 10 دقائق) وبعده، ومجهول فارغ.
        let now = 1_800_000_000;
        prefs.cache_service_token("email-aliases", "enc-service", now);
        assert_eq!(
            prefs.cached_service_token("email-aliases", now),
            "enc-service"
        );
        let max_age = 6 * 24 * 3600 - 10 * 60;
        assert_eq!(
            prefs.cached_service_token("email-aliases", now + max_age - 1),
            "enc-service"
        );
        assert_eq!(
            prefs.cached_service_token("email-aliases", now + max_age),
            ""
        );
        assert_eq!(prefs.cached_service_token("sync", now), "");

        // خروج يمحو كل شيء إلا kind.
        prefs.set_logged_out();
        assert_eq!(prefs, AccountStatePrefs::default());
        assert_eq!(prefs.authentication_token(), "");
    }

    #[test]
    #[should_panic(expected = "CHECK_EQ(kind, logged-out)")]
    fn team15_account_state_dict_tampered_kind_checks() {
        let prefs =
            AccountStatePrefs::from_dict(BTreeMap::from([("kind".to_string(), "sideways".into())]));
        let _ = prefs.account_state();
    }

    #[test]
    #[should_panic(expected = "CHECK(email && !empty)")]
    fn team15_account_state_dict_logged_in_without_email_checks() {
        let prefs = AccountStatePrefs::from_dict(BTreeMap::from([
            ("kind".to_string(), "logged-in".into()),
            ("authentication_token".to_string(), "enc".into()),
        ]));
        let _ = prefs.account_state();
    }

    #[test]
    fn team15_account_page_gate_mirrors_navigation_throttle() {
        // حالات brave_account_navigation_throttle_unittest
        // بمخططنا الداخلي: ميزة مطفأة = لا بوابة، وغير
        // صفحة الحساب = لا بوابة، وصفحة الحساب لا تمر
        // إلا بتنقل علوي تلقائي.
        let mut svc = AccountService::new(b"server-entropy-test");
        assert_eq!(
            svc.account_page_gate("onyx", "account", true),
            AccountPageGate::NoThrottle
        );
        svc.feature_enabled = true;
        assert_eq!(
            svc.account_page_gate("https", "example.com", false),
            AccountPageGate::NoThrottle
        );
        assert_eq!(
            svc.account_page_gate("onyx", "settings", false),
            AccountPageGate::NoThrottle
        );
        assert_eq!(
            svc.account_page_gate("onyx", "account", false),
            AccountPageGate::CancelInvalidUrl
        );
        assert_eq!(
            svc.account_page_gate("onyx", "account", true),
            AccountPageGate::Proceed
        );
    }
}
