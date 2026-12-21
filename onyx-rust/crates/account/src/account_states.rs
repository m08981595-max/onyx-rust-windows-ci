/* Copyright (c) 2026 The Brave Authors. All rights reserved.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this file,
 * You can obtain one at https://mozilla.org/MPL/2.0/. */

//! حالات الحساب المشتقة وقرارات تفويضها — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_account/initializing_state.{h,cc}`
//! - `components/brave_account/logged_out_state.{h,cc}`
//! - `components/brave_account/logged_in_state.{h,cc}`
//! - قرارات توكن وطلبات `components/brave_account/
//!   flows/flow_base.{h,cc}` النقية
//!
//! لا اختبارات أصل مباشرة لهذه الحالات في اللقطة؛
//! اختبارات أسفل الملف من عندنا وتعكس جداول التفويض
//! في ترويسات الأصل. قرارات محلية خالصة: التدفقات
//! التنفيذية نفسها (طلبات شبكة لوجهة حساب) لم تُترجم
//! وبوابتها NeedsOwnService عند حد الربط، فلا وجهة
//! ولا مفتاح هنا.
//!
//! ## حدود الربط
//! - `mojo::PendingReceiver<Authentication>` نوع عام
//!   `T` في [`InitializingState`]؛ ربط Mojo عند المضيف.
//! - كل طريقة حالة مشتقة في الأصل تفويض سطر واحد
//!   لمساعد تدفق مملوك؛ هنا القرار typed
//!   ([`AuthenticationDecision`]) والمساعدات المملوكة
//!   لكل حالة بترتيب أعضاء الأصل
//!   ([`logged_out_flow_helpers`]/[`logged_in_flow_helpers`])،
//!   وطريقة بلا تجاوز ترث خطأ `kCalledInWrongState` من
//!   [`crate::state_base`]، و`LogOut` خارج الدخول
//!   فارغة كما افتراضي الأصل.
//! - `Encrypt`/`Decrypt` (os_crypt) حد مضيف محقون؛
//!   قرارات الفراغ/الفشل في `flow_base.h` حرفية،
//!   و`CHECK` توكن المصادقة المشفر إيقاف فوري.
//! - طلبات `in_flight_` في `FlowBase`: سجل معرّفات
//!   محلي ([`InFlightRequests`])؛ الإلغاء الفعلي عند
//!   المضيف، والتدمير يعيد المعرّفات الملغاة بترتيبها.

/// مقابل `InitializingState`: طابور مستقبِلات حتى
/// يركّب `FinishInitialization()` المشفّر (تعليق
/// الأصل).
#[derive(Debug, Default)]
pub struct InitializingState<T> {
    pending_receivers: Vec<T>,
}

impl<T> InitializingState<T> {
    pub fn new() -> Self {
        Self {
            pending_receivers: Vec::new(),
        }
    }

    /// مقابل `AddReceiver`.
    pub fn add_receiver(&mut self, receiver: T) {
        self.pending_receivers.push(receiver);
    }

    /// مقابل `TakeReceivers`: أخذ الكل وترك الطابور
    /// فارغًا (`std::exchange` في الأصل).
    pub fn take_receivers(&mut self) -> Vec<T> {
        std::mem::take(&mut self.pending_receivers)
    }

    pub fn pending_count(&self) -> usize {
        self.pending_receivers.len()
    }
}

/// حالة الحساب النشطة بقدر ما تقرره هذه الوحدة.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccountStateKind {
    Initializing,
    LoggedOut,
    LoggedIn,
}

/// طرق واجهة `Authentication` في ترتيب
/// [`crate::state_base::Authentication`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AuthenticationMethod {
    AddObserver,
    RegisterStep1,
    RegisterStep2,
    RegisterStep3,
    ResendVerificationEmail,
    CancelVerification,
    ResetPasswordStep1,
    ResetPasswordStep2,
    ResetPasswordStep3,
    ResetPasswordStep4,
    LoginStep1,
    LoginStep2,
    ChangePasswordStep1,
    ChangePasswordStep2,
    ChangePasswordStep3,
    ChangePasswordStep4,
    LogOut,
    DeleteAccount,
    GetServiceToken,
}

/// مساعد تدفق مملوك لحالة، بأسماء أعضاء الأصل.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlowHelper {
    CancelVerification,
    Login,
    Register,
    ResendVerificationEmail,
    ResetPassword,
    ChangePassword,
    DeleteAccount,
    GetServiceToken,
    LogOut,
    UpdateEmail,
}

/// قرار طريقة في حالة: تفويض لمساعد، أو خطأ حالة
/// خاطئة موروث، أو لا فعل، أو انتظار التهيئة.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthenticationDecision {
    Delegate(FlowHelper),
    /// تمرير المراقب إلى الخدمة عبر `StateBase`.
    ForwardObserver,
    CalledInWrongState,
    NoOp,
    QueuedUntilInitialized,
}

/// أعضاء `LoggedOutState` بترتيب ترويسة الأصل.
pub fn logged_out_flow_helpers() -> [FlowHelper; 5] {
    [
        FlowHelper::CancelVerification,
        FlowHelper::Login,
        FlowHelper::Register,
        FlowHelper::ResendVerificationEmail,
        FlowHelper::ResetPassword,
    ]
}

/// أعضاء `LoggedInState` بترتيب ترويسة الأصل؛
/// `UpdateEmail` يقود نفسه دوريًا في الخلفية (تعليق
/// الأصل) ولا طريقة واجهة له.
pub fn logged_in_flow_helpers() -> [FlowHelper; 7] {
    [
        FlowHelper::CancelVerification,
        FlowHelper::ChangePassword,
        FlowHelper::DeleteAccount,
        FlowHelper::GetServiceToken,
        FlowHelper::LogOut,
        FlowHelper::ResendVerificationEmail,
        FlowHelper::UpdateEmail,
    ]
}

/// قرار تفويض طريقة في حالة، حرفيًا من تجاوزات
/// الحالتين المشتقتين وافتراضيات `StateBase`.
pub fn authentication_decision(
    state: AccountStateKind,
    method: AuthenticationMethod,
) -> AuthenticationDecision {
    use AuthenticationDecision as Decision;
    use AuthenticationMethod as Method;
    match state {
        // المستقبِلات في الطابور فلا طريقة تصل حالة بعد.
        AccountStateKind::Initializing => Decision::QueuedUntilInitialized,
        AccountStateKind::LoggedOut => match method {
            Method::AddObserver => Decision::ForwardObserver,
            Method::CancelVerification => Decision::Delegate(FlowHelper::CancelVerification),
            Method::LoginStep1 | Method::LoginStep2 => Decision::Delegate(FlowHelper::Login),
            Method::RegisterStep1 | Method::RegisterStep2 | Method::RegisterStep3 => {
                Decision::Delegate(FlowHelper::Register)
            }
            Method::ResendVerificationEmail => {
                Decision::Delegate(FlowHelper::ResendVerificationEmail)
            }
            Method::ResetPasswordStep1
            | Method::ResetPasswordStep2
            | Method::ResetPasswordStep3
            | Method::ResetPasswordStep4 => Decision::Delegate(FlowHelper::ResetPassword),
            // افتراضي StateBase الفارغ.
            Method::LogOut => Decision::NoOp,
            _ => Decision::CalledInWrongState,
        },
        AccountStateKind::LoggedIn => match method {
            Method::AddObserver => Decision::ForwardObserver,
            Method::CancelVerification => Decision::Delegate(FlowHelper::CancelVerification),
            Method::ChangePasswordStep1
            | Method::ChangePasswordStep2
            | Method::ChangePasswordStep3
            | Method::ChangePasswordStep4 => Decision::Delegate(FlowHelper::ChangePassword),
            Method::DeleteAccount => Decision::Delegate(FlowHelper::DeleteAccount),
            Method::GetServiceToken => Decision::Delegate(FlowHelper::GetServiceToken),
            Method::LogOut => Decision::Delegate(FlowHelper::LogOut),
            Method::ResendVerificationEmail => {
                Decision::Delegate(FlowHelper::ResendVerificationEmail)
            }
            _ => Decision::CalledInWrongState,
        },
    }
}

/// خطأ قرار توكن في `flow_base.h` بقدر ما يميزه
/// الأصل.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowTokenError {
    /// توكن تحقق مشفر غائب: `kCalledInWrongState`.
    CalledInWrongState,
    VerificationTokenDecryptionFailed,
    AuthenticationTokenDecryptionFailed,
}

/// مقابل `GetDecryptedVerificationToken<Error>`:
/// مشفر فارغ = حالة خاطئة، وفك فارغ = فشل فك.
pub fn get_decrypted_verification_token(
    encrypted_verification_token: &str,
    decrypt: &dyn Fn(&str) -> String,
) -> Result<String, FlowTokenError> {
    if encrypted_verification_token.is_empty() {
        return Err(FlowTokenError::CalledInWrongState);
    }
    let verification_token = decrypt(encrypted_verification_token);
    if verification_token.is_empty() {
        return Err(FlowTokenError::VerificationTokenDecryptionFailed);
    }
    Ok(verification_token)
}

/// مقابل `GetDecryptedAuthenticationToken<Error>`.
///
/// # Panics
/// يوقف فورًا عند توكن مشفر فارغ كما `CHECK` في
/// الأصل.
pub fn get_decrypted_authentication_token(
    encrypted_authentication_token: &str,
    decrypt: &dyn Fn(&str) -> String,
) -> Result<String, FlowTokenError> {
    assert!(
        !encrypted_authentication_token.is_empty(),
        "CHECK failed: !encrypted_authentication_token.empty()"
    );
    let authentication_token = decrypt(encrypted_authentication_token);
    if authentication_token.is_empty() {
        return Err(FlowTokenError::AuthenticationTokenDecryptionFailed);
    }
    Ok(authentication_token)
}

/// مقابل قائمة `in_flight_` في `FlowBase`: طلبات
/// مملوكة للتدفق تُركن حتى ردها، وتدمير التدفق
/// يلغي الباقي (تعليق الأصل). المعرّفات عند المضيف.
#[derive(Debug, Default)]
pub struct InFlightRequests {
    slots: Vec<u64>,
}

impl InFlightRequests {
    pub fn new() -> Self {
        Self::default()
    }

    /// ركن طلب مملوك للتدفق (`SendFlowOwnedRequest`).
    pub fn park(&mut self, request_id: u64) {
        self.slots.push(request_id);
    }

    /// مقابل `RemoveRequestHandle`: إزالة خانة الطلب
    /// بعد رده؛ غائب = `false` بلا أثر.
    pub fn remove(&mut self, request_id: u64) -> bool {
        match self.slots.iter().position(|id| *id == request_id) {
            Some(index) => {
                self.slots.remove(index);
                true
            }
            None => false,
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// مقابل تدمير `FlowBase`: إلغاء كل الباقي وإعادة
    /// معرّفاته بترتيب ركنها.
    pub fn cancel_all_on_destroy(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.slots)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializing_state_queues_then_takes_receivers() {
        let mut state: InitializingState<&str> = InitializingState::new();
        assert_eq!(state.pending_count(), 0);
        state.add_receiver("first");
        state.add_receiver("second");
        assert_eq!(state.take_receivers(), ["first", "second"]);
        assert_eq!(state.pending_count(), 0);
        assert!(state.take_receivers().is_empty());
    }

    #[test]
    fn logged_out_delegates_only_pre_login_surface() {
        use AuthenticationDecision as Decision;
        use AuthenticationMethod as Method;
        let state = AccountStateKind::LoggedOut;
        // سطح ما قبل الدخول من ترويسة الأصل.
        for (method, helper) in [
            (Method::LoginStep1, FlowHelper::Login),
            (Method::LoginStep2, FlowHelper::Login),
            (Method::RegisterStep1, FlowHelper::Register),
            (Method::RegisterStep2, FlowHelper::Register),
            (Method::RegisterStep3, FlowHelper::Register),
            (Method::ResetPasswordStep1, FlowHelper::ResetPassword),
            (Method::ResetPasswordStep4, FlowHelper::ResetPassword),
            (
                Method::ResendVerificationEmail,
                FlowHelper::ResendVerificationEmail,
            ),
            (Method::CancelVerification, FlowHelper::CancelVerification),
        ] {
            assert_eq!(
                authentication_decision(state, method),
                Decision::Delegate(helper)
            );
        }
        assert_eq!(
            authentication_decision(state, Method::AddObserver),
            Decision::ForwardObserver
        );
        assert_eq!(
            authentication_decision(state, Method::LogOut),
            Decision::NoOp
        );
        for method in [
            Method::ChangePasswordStep1,
            Method::DeleteAccount,
            Method::GetServiceToken,
        ] {
            assert_eq!(
                authentication_decision(state, method),
                Decision::CalledInWrongState
            );
        }
        assert_eq!(logged_out_flow_helpers().len(), 5);
    }

    #[test]
    fn logged_in_delegates_only_post_login_surface() {
        use AuthenticationDecision as Decision;
        use AuthenticationMethod as Method;
        let state = AccountStateKind::LoggedIn;
        for (method, helper) in [
            (Method::ChangePasswordStep1, FlowHelper::ChangePassword),
            (Method::ChangePasswordStep4, FlowHelper::ChangePassword),
            (Method::DeleteAccount, FlowHelper::DeleteAccount),
            (Method::GetServiceToken, FlowHelper::GetServiceToken),
            (Method::LogOut, FlowHelper::LogOut),
            (
                Method::ResendVerificationEmail,
                FlowHelper::ResendVerificationEmail,
            ),
            (Method::CancelVerification, FlowHelper::CancelVerification),
        ] {
            assert_eq!(
                authentication_decision(state, method),
                Decision::Delegate(helper)
            );
        }
        for method in [
            Method::LoginStep1,
            Method::RegisterStep1,
            Method::ResetPasswordStep1,
        ] {
            assert_eq!(
                authentication_decision(state, method),
                Decision::CalledInWrongState
            );
        }
        // UpdateEmail مساعد خلفي بلا طريقة واجهة.
        assert!(logged_in_flow_helpers().contains(&FlowHelper::UpdateEmail));
        assert_eq!(logged_in_flow_helpers().len(), 7);
    }

    #[test]
    fn initializing_queues_every_method() {
        for method in [
            AuthenticationMethod::AddObserver,
            AuthenticationMethod::LoginStep1,
            AuthenticationMethod::LogOut,
        ] {
            assert_eq!(
                authentication_decision(AccountStateKind::Initializing, method),
                AuthenticationDecision::QueuedUntilInitialized
            );
        }
    }

    #[test]
    fn flow_token_decisions_match_flow_base() {
        let decrypt = |value: &str| value.strip_prefix("enc:").unwrap_or("").to_string();
        assert_eq!(
            get_decrypted_verification_token("", &decrypt),
            Err(FlowTokenError::CalledInWrongState)
        );
        assert_eq!(
            get_decrypted_verification_token("garbage", &decrypt),
            Err(FlowTokenError::VerificationTokenDecryptionFailed)
        );
        assert_eq!(
            get_decrypted_verification_token("enc:token", &decrypt).as_deref(),
            Ok("token")
        );
        assert_eq!(
            get_decrypted_authentication_token("garbage", &decrypt),
            Err(FlowTokenError::AuthenticationTokenDecryptionFailed)
        );
        assert_eq!(
            get_decrypted_authentication_token("enc:auth", &decrypt).as_deref(),
            Ok("auth")
        );
    }

    #[test]
    #[should_panic(expected = "CHECK failed")]
    fn authentication_token_check_is_immediate() {
        let _ = get_decrypted_authentication_token("", &|_| String::new());
    }

    #[test]
    fn in_flight_requests_park_remove_and_cancel_on_destroy() {
        let mut in_flight = InFlightRequests::new();
        assert!(in_flight.is_empty());
        in_flight.park(10);
        in_flight.park(20);
        in_flight.park(30);
        assert_eq!(in_flight.len(), 3);
        assert!(in_flight.remove(20));
        assert!(!in_flight.remove(20));
        assert_eq!(in_flight.cancel_all_on_destroy(), [10, 30]);
        assert!(in_flight.is_empty());
    }
}
