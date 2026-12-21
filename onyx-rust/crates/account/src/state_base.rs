// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! قاعدة حالات المصادقة — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان: `components/brave_account/state_base.h`
//! و`.cc`، وواجهتا `Authentication` و
//! `AuthenticationObserver` من
//! `components/brave_account/mojom/brave_account.mojom`.
//! منطق حالة محلي بحت: لا وجهة ولا تدفق شبكة؛ الطرق
//! الصالحة في حالة ما تنفذها مساعدات التدفقات في
//! الأصل ولم تُترجم بعد، فلا نجاح مصادقة مدّعى هنا.
//!
//! تعليق الأصل: `StateBase` تنفذ `mojom::Authentication`؛
//! الحالات المشتقة تتجاوز فقط الطرق الصالحة في حالتها،
//! والباقي يرث رد الحالة الخاطئة الافتراضي (خطأ عميل
//! بـ`kCalledInWrongState`). الطرق ذات المنطق الحقيقي
//! تنفذها مساعدات تدفق (`Login` و`LogOut` و`Register`
//! ...) كل منها عضو في الحالة التي يخدم تجاوزاتها.
//! `AddObserver()` الطريقة الوحيدة غير المقيدة بحالة؛
//! تمررها `StateBase` إلى الخدمة عبر
//! `AddObserverCallback` حتى تعيش اشتراكات المراقبين
//! أطول من أي حالة واحدة. قواعد كتابات prefs وترتيب
//! الردود و`WeakPtr` لردود الاستجابة تعيش على
//! `FlowBase` في الأصل لأن التدفقات منفذتها.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - وراثة C++ مقابلها سمة [`Authentication`] بافتراضيات
//!   الحالة الخاطئة نفسها: حالة مشتقة تنفذ السمة
//!   وتتجاوز طرقها الصالحة، و[`StateBase`] مكوّن
//!   مدمج يحمل `AddObserverCallback` كما الأصل.
//! - `ResendVerificationEmail` و`CancelVerification`
//!   لا افتراضي لهما في `StateBase` الأصلية لأن
//!   الحالتين المشتقتين تتجاوزانهما (صالحة في
//!   الحالتين)؛ هنا طريقتان مطلوبتان في السمة بلا
//!   افتراضي، فلا سلوك مخترع.
//! - `AddReceiver`/`TakeReceivers` و
//!   `mojo::ReceiverSet<Authentication>` عند حد ربط
//!   Mojo: لا أنابيب IPC هنا.
//! - ردود mojom غير المتزامنة (`...Callback`) مقابلها
//!   `Result` متزامن بأنواع النتائج/الأخطاء نفسها؛
//!   جدولة الرد عند حد الربط.
//! - `CHECK(add_observer_)` في منشئ الأصل: الرد هنا
//!   `Box<dyn FnMut>` موجود بالبناء فلا فرع إيقاف
//!   مخترع (بند 20).

use std::cell::RefCell;
use std::rc::Rc;

use crate::brave_account_flow_mojom::{
    ChangePasswordError, ChangePasswordStep1Result, ChangePasswordStep2Result,
    ChangePasswordStep3Result, ChangePasswordStep4Result, DeleteAccountError, DeleteAccountResult,
    GetServiceTokenError, GetServiceTokenResult, LoginError, LoginStep1Result, LoginStep2Result,
    RegisterError, RegisterStep1Result, RegisterStep2Result, RegisterStep3Result,
    ResendVerificationEmailError, ResendVerificationEmailResult, ResetPasswordError,
    ResetPasswordStep1Result, ResetPasswordStep2Result, ResetPasswordStep3Result,
    ResetPasswordStep4Result,
};
use crate::brave_account_mojom::{AccountState, Service, VerificationIntent};
use crate::state_internal::make_called_in_wrong_state_error;

/// يقابل واجهة `AuthenticationObserver` في
/// `brave_account.mojom`: تُعلم فورًا عند التسجيل
/// بالحالة الحالية، وكلما تغيرت حالة الحساب بعدها.
pub trait AuthenticationObserver {
    /// يقابل `OnAccountStateChanged(AccountState)`.
    fn on_account_state_changed(&mut self, state: AccountState);
}

/// يقابل `AddObserverCallback`:
/// `base::RepeatingCallback<void(PendingRemote<AuthenticationObserver>)>`.
pub type AddObserverCallback = Box<dyn FnMut(Rc<RefCell<dyn AuthenticationObserver>>)>;

/// يقابل مكوّن `StateBase` نفسه: يحمل رد إضافة
/// المراقب ويمرره، وبقية سلوكه افتراضيات سمة
/// [`Authentication`].
pub struct StateBase {
    add_observer: AddObserverCallback,
}

impl StateBase {
    /// يقابل `explicit StateBase(AddObserverCallback)`.
    pub fn new(add_observer: AddObserverCallback) -> Self {
        StateBase { add_observer }
    }

    /// يقابل `StateBase::AddObserver`: تمرير المراقب
    /// إلى الخدمة عبر الرد كما الأصل.
    pub fn add_observer(&mut self, observer: Rc<RefCell<dyn AuthenticationObserver>>) {
        (self.add_observer)(observer);
    }
}

/// يقابل واجهة `Authentication` في
/// `brave_account.mojom` بافتراضيات `StateBase`:
/// كل طريقة مقيدة بحالة ترجع خطأ عميل
/// `kCalledInWrongState` ما لم تتجاوزها الحالة
/// المشتقة، و`LogOut` الافتراضية لا تفعل شيئًا كما
/// الأصل، و`AddObserver` وطريقتا التحقق مطلوبة من
/// الحالة المشتقة (انظر رأس الوحدة).
pub trait Authentication {
    /// يقابل `AddObserver(pending_remote<AuthenticationObserver>)`؛
    /// الحالة المشتقة تمررها إلى [`StateBase::add_observer`]
    /// المدمجة فيها كما وراثة الأصل.
    fn add_observer(&mut self, observer: Rc<RefCell<dyn AuthenticationObserver>>);

    /// يقابل `RegisterStep1(email, blindedMessage)`.
    fn register_step1(
        &mut self,
        _email: &str,
        _blinded_message: &str,
    ) -> Result<RegisterStep1Result, RegisterError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `RegisterStep2(encryptedVerificationToken, serializedRecord)`.
    fn register_step2(
        &mut self,
        _encrypted_verification_token: &str,
        _serialized_record: &str,
    ) -> Result<RegisterStep2Result, RegisterError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `RegisterStep3(code)`.
    fn register_step3(&mut self, _code: &str) -> Result<RegisterStep3Result, RegisterError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `ResendVerificationEmail(intent)`: بلا
    /// افتراضي في الأصل، الحالتان تتجاوزانه.
    fn resend_verification_email(
        &mut self,
        intent: VerificationIntent,
    ) -> Result<ResendVerificationEmailResult, ResendVerificationEmailError>;

    /// يقابل `CancelVerification(intent)`: بلا افتراضي
    /// في الأصل، الحالتان تتجاوزانه.
    fn cancel_verification(&mut self, intent: VerificationIntent);

    /// يقابل `ResetPasswordStep1(email)`.
    fn reset_password_step1(
        &mut self,
        _email: &str,
    ) -> Result<ResetPasswordStep1Result, ResetPasswordError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `ResetPasswordStep2(code)`.
    fn reset_password_step2(
        &mut self,
        _code: &str,
    ) -> Result<ResetPasswordStep2Result, ResetPasswordError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `ResetPasswordStep3(blindedMessage)`.
    fn reset_password_step3(
        &mut self,
        _blinded_message: &str,
    ) -> Result<ResetPasswordStep3Result, ResetPasswordError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `ResetPasswordStep4(serializedRecord, email)`.
    fn reset_password_step4(
        &mut self,
        _serialized_record: &str,
        _email: &str,
    ) -> Result<ResetPasswordStep4Result, ResetPasswordError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `LoginStep1(email, serializedKE1)`.
    fn login_step1(
        &mut self,
        _email: &str,
        _serialized_ke1: &str,
    ) -> Result<LoginStep1Result, LoginError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `LoginStep2(encryptedLoginToken, clientMac)`.
    fn login_step2(
        &mut self,
        _encrypted_login_token: &str,
        _client_mac: &str,
    ) -> Result<LoginStep2Result, LoginError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `ChangePasswordStep1(email)`.
    fn change_password_step1(
        &mut self,
        _email: &str,
    ) -> Result<ChangePasswordStep1Result, ChangePasswordError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `ChangePasswordStep2(code)`.
    fn change_password_step2(
        &mut self,
        _code: &str,
    ) -> Result<ChangePasswordStep2Result, ChangePasswordError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `ChangePasswordStep3(blindedMessage)`.
    fn change_password_step3(
        &mut self,
        _blinded_message: &str,
    ) -> Result<ChangePasswordStep3Result, ChangePasswordError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `ChangePasswordStep4(serializedRecord)`.
    fn change_password_step4(
        &mut self,
        _serialized_record: &str,
    ) -> Result<ChangePasswordStep4Result, ChangePasswordError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `LogOut()`: افتراضي `StateBase` لا يفعل
    /// شيئًا كما الأصل؛ الحالة المسجلة دخولها تتجاوزه.
    fn log_out(&mut self) {}

    /// يقابل `DeleteAccount()`.
    fn delete_account(&mut self) -> Result<DeleteAccountResult, DeleteAccountError> {
        make_called_in_wrong_state_error()
    }

    /// يقابل `GetServiceToken(service)`.
    fn get_service_token(
        &mut self,
        _service: Service,
    ) -> Result<GetServiceTokenResult, GetServiceTokenError> {
        make_called_in_wrong_state_error()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_account_flow_mojom::{
        ChangePasswordClientErrorCode, DeleteAccountClientErrorCode,
        GetServiceTokenClientErrorCode, LoginClientErrorCode, RegisterClientErrorCode,
        ResetPasswordClientErrorCode,
    };
    use crate::brave_account_mojom::{LoggedOutState, LoggedOutVerificationIntent};
    use std::cell::Cell;

    /// حالة مشتقة دنيا للاختبار: تدمج `StateBase` وتنفذ
    /// المطلوب فقط، فترث افتراضيات الحالة الخاطئة.
    struct BareState {
        base: StateBase,
        cancelled: Vec<VerificationIntent>,
    }

    impl Authentication for BareState {
        fn add_observer(&mut self, observer: Rc<RefCell<dyn AuthenticationObserver>>) {
            self.base.add_observer(observer);
        }
        fn resend_verification_email(
            &mut self,
            _intent: VerificationIntent,
        ) -> Result<ResendVerificationEmailResult, ResendVerificationEmailError> {
            make_called_in_wrong_state_error()
        }
        fn cancel_verification(&mut self, intent: VerificationIntent) {
            self.cancelled.push(intent);
        }
    }

    fn bare_state(forwarded: Rc<Cell<usize>>) -> BareState {
        BareState {
            base: StateBase::new(Box::new(move |_observer| {
                forwarded.set(forwarded.get() + 1);
            })),
            cancelled: Vec::new(),
        }
    }

    struct RecordingObserver {
        states: Vec<AccountState>,
    }
    impl AuthenticationObserver for RecordingObserver {
        fn on_account_state_changed(&mut self, state: AccountState) {
            self.states.push(state);
        }
    }

    /// لا اختبار أصلي مباشر لـ`StateBase` في اللقطة
    /// (يُختبر عبر خدمة الحساب)؛ اختباراتنا على
    /// افتراضياته كما هي.
    #[test]
    fn defaults_are_called_in_wrong_state() {
        let mut state = bare_state(Rc::new(Cell::new(0)));
        assert!(matches!(
            state.register_step1("a@b.c", "blinded"),
            Err(RegisterError::ClientError(e))
                if e.error_code == RegisterClientErrorCode::KCalledInWrongState
        ));
        assert!(matches!(
            state.register_step2("token", "record"),
            Err(RegisterError::ClientError(e))
                if e.error_code == RegisterClientErrorCode::KCalledInWrongState
        ));
        assert!(matches!(
            state.register_step3("123456"),
            Err(RegisterError::ClientError(e))
                if e.error_code == RegisterClientErrorCode::KCalledInWrongState
        ));
        assert!(matches!(
            state.reset_password_step1("a@b.c"),
            Err(ResetPasswordError::ClientError(e))
                if e.error_code == ResetPasswordClientErrorCode::KCalledInWrongState
        ));
        assert!(matches!(
            state.reset_password_step4("record", "a@b.c"),
            Err(ResetPasswordError::ClientError(e))
                if e.error_code == ResetPasswordClientErrorCode::KCalledInWrongState
        ));
        assert!(matches!(
            state.login_step1("a@b.c", "ke1"),
            Err(LoginError::ClientError(e))
                if e.error_code == LoginClientErrorCode::KCalledInWrongState
        ));
        assert!(matches!(
            state.login_step2("token", "mac"),
            Err(LoginError::ClientError(e))
                if e.error_code == LoginClientErrorCode::KCalledInWrongState
        ));
        assert!(matches!(
            state.change_password_step1("a@b.c"),
            Err(ChangePasswordError::ClientError(e))
                if e.error_code == ChangePasswordClientErrorCode::KCalledInWrongState
        ));
        assert!(matches!(
            state.change_password_step4("record"),
            Err(ChangePasswordError::ClientError(e))
                if e.error_code == ChangePasswordClientErrorCode::KCalledInWrongState
        ));
        assert!(matches!(
            state.delete_account(),
            Err(DeleteAccountError::ClientError(e))
                if e.error_code == DeleteAccountClientErrorCode::KCalledInWrongState
        ));
        assert!(matches!(
            state.get_service_token(Service::KEmailAliases),
            Err(GetServiceTokenError::ClientError(e))
                if e.error_code == GetServiceTokenClientErrorCode::KCalledInWrongState
        ));
        // LogOut الافتراضية لا تفعل شيئًا ولا ترجع خطأ.
        state.log_out();
    }

    #[test]
    fn add_observer_forwards_to_service_callback() {
        let forwarded = Rc::new(Cell::new(0));
        let mut state = bare_state(Rc::clone(&forwarded));
        let observer = Rc::new(RefCell::new(RecordingObserver { states: Vec::new() }));
        state.add_observer(observer.clone());
        assert_eq!(forwarded.get(), 1);
        // المراقب نفسه يستقبل حالة الحساب كما الواجهة.
        observer
            .borrow_mut()
            .on_account_state_changed(AccountState::LoggedOut(LoggedOutState {
                verification: None,
            }));
        assert_eq!(observer.borrow().states.len(), 1);
        state.cancel_verification(VerificationIntent::LoggedOutIntent(
            LoggedOutVerificationIntent::KRegistration,
        ));
        assert_eq!(state.cancelled.len(), 1);
    }
}
