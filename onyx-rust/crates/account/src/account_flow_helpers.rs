// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! قرارات تدفقات الحساب الصغيرة — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_account/flows/log_out.{h,cc}`
//! - `components/brave_account/flows/cancel_verification.{h,cc}`
//! - `components/brave_account/flows/delete_account.{h,cc}`
//! - `components/brave_account/flows/resend_verification_email.{h,cc}`
//!
//! قرارات محلية بحتة بترتيب الأصل: متى يُشعَر الخادم
//! بأفضل جهد، ومتى تُبدَّل الحالة أو يُمسح خانة
//! التحقق، وكيف يُفسَّر رد الحذف/إعادة الإرسال.
//! الطلبات نفسها لوجهة حساب بوابتها NeedsOwnService
//! عند حد الربط؛ لا وجهة ولا مفتاح ولا مسار endpoint
//! هنا، والتوكنات لا تُسجَّل ولا تُحفظ في القرار.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `FlowBase` (فك التوكنات و`in_flight_`) مترجم
//!   سابقًا في [`crate::account_states`]؛ هنا حدود
//!   مضيف للتوكنات المشفرة وفكها وكتابات الحالة
//!   وإرسال الإشعارات غير المملوكة.
//! - ترتيب الأصل محفوظ: callback قبل كتابة الحالة
//!   في حذف الحساب الناجح، وكتابة الحالة أخيرة في
//!   الخروج/الإلغاء (قاعدة `FlowBase`).
//! - رد الخادم إسقاطه المستعمل: كود حالة اختياري
//!   وخطأ شبكة وجسم خطأ اختياري بنجاح/فشل تحليله،
//!   كما يميزها `OnResponse` في الأصل.

use std::time::Duration;

use crate::account_states::{
    get_decrypted_authentication_token, get_decrypted_verification_token, FlowTokenError,
};
use crate::brave_account_flow_mojom::{
    DeleteAccountError, DeleteAccountResult, DeleteAccountServerErrorCode,
    ResendVerificationEmailError, ResendVerificationEmailResult,
    ResendVerificationEmailServerErrorCode,
};
use crate::brave_account_mojom::{LoggedOutVerificationIntent, VerificationIntent};
use crate::brave_account_service_constants::K_VERIFY_RESEND_TIMEOUT;
use crate::endpoints_error_body::ErrorBody;
use crate::state_internal::make_server_error;

/// `net::HTTP_NO_CONTENT` في الأصل.
pub const HTTP_NO_CONTENT: i32 = 204;

/// حدّ مضيف التدفقات.
pub trait AccountFlowBoundary {
    fn encrypted_authentication_token(&self) -> String;
    fn encrypted_verification_token(&self, intent: VerificationIntent) -> String;
    fn decrypt(&self, encrypted: &str) -> String;
    /// إشعار خروج بأفضل جهد غير مملوك؛ بوابته خدمتنا.
    fn send_unowned_logout_notification(&mut self, bearer_token: &str);
    /// إشعار إلغاء تحقق بأفضل جهد غير مملوك؛ بوابته خدمتنا.
    fn send_unowned_cancel_verification_notification(&mut self, bearer_token: &str);
    /// يقابل `account_state_prefs_->SetLoggedOut()`.
    fn set_logged_out(&mut self);
    /// يقابل `account_state_prefs_->ClearVerification()`.
    fn clear_verification(&mut self);
}

/// يقابل `LogOut::operator()`: إشعار بأفضل جهد إن
/// وُجد توكن مفكوك غير فارغ، ثم تبديل الحالة أخيرًا.
pub fn log_out<B: AccountFlowBoundary>(boundary: &mut B) {
    // Best-effort notification to the server, since server side will clean
    // up authentication tokens automatically. Not adopted into the flow's
    // in-flight bag: best-effort with no callback that touches state.
    let encrypted = boundary.encrypted_authentication_token();
    // نسخة بلا CHECK: الخروج يقرأ التوكن بلا خطأ
    // typed في الأصل، والفارغ يعني لا إشعار.
    let authentication_token = if encrypted.is_empty() {
        String::new()
    } else {
        boundary.decrypt(&encrypted)
    };
    if !authentication_token.is_empty() {
        boundary.send_unowned_logout_notification(&authentication_token);
    }

    // LoggedIn ==> LoggedOut (state swap).
    boundary.set_logged_out();
}

/// يقابل `CancelVerification::operator()`: إشعار
/// فقط لنية تسجيل خارج الدخول بتوكن غير فارغ، ثم
/// مسح خانة التحقق دائمًا أخيرًا.
pub fn cancel_verification<B: AccountFlowBoundary>(boundary: &mut B, intent: VerificationIntent) {
    if intent == VerificationIntent::LoggedOutIntent(LoggedOutVerificationIntent::KRegistration) {
        // Best-effort notification to the server, since server side will
        // clean up verification tokens automatically.
        let encrypted = boundary.encrypted_verification_token(intent);
        let verification_token = if encrypted.is_empty() {
            String::new()
        } else {
            boundary.decrypt(&encrypted)
        };
        if !verification_token.is_empty() {
            boundary.send_unowned_cancel_verification_notification(&verification_token);
        }
    }

    // LoggedOutWithVerification ==> LoggedOut (no state swap), or
    // LoggedInWithVerification ==> LoggedIn (no state swap).
    boundary.clear_verification();
}

/// طلب حذف حساب جاهز للإرسال عند المضيف (Bearer
/// فقط؛ الوجهة بوابتها خدمتنا).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteAccountRequest {
    pub bearer_token: String,
}

/// يقابل بداية `DeleteAccount::operator()`: فك توكن
/// المصادقة أو خطأ عميل typed.
pub fn delete_account_request<B: AccountFlowBoundary>(
    boundary: &B,
) -> Result<DeleteAccountRequest, DeleteAccountError> {
    let encrypted = boundary.encrypted_authentication_token();
    let authentication_token =
        get_decrypted_authentication_token(&encrypted, &|value| boundary.decrypt(value))
            .map_err(|error| match error {
                FlowTokenError::AuthenticationTokenDecryptionFailed => {
                    crate::state_internal::make_client_error(
                        crate::brave_account_flow_mojom::DeleteAccountClientErrorCode::KAuthenticationTokenDecryptionFailed,
                    )
                }
                _ => crate::state_internal::make_client_error(
                    crate::brave_account_flow_mojom::DeleteAccountClientErrorCode::KCalledInWrongState,
                ),
            })?;
    Ok(DeleteAccountRequest {
        bearer_token: authentication_token,
    })
}

/// نتيجة `DeleteAccount::OnResponse` بترتيب أفعالها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteAccountOutcome {
    /// callback نجاح ثم `SetLoggedOut` أخيرًا.
    SuccessThenSetLoggedOut(DeleteAccountResult),
    Error(DeleteAccountError),
}

/// إسقاط رد endpoint المستعمل في `OnResponse`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowResponse {
    pub status_code: Option<i32>,
    pub net_error: i32,
    /// `None` لا جسم؛ `Some(Ok)` جسم بلا خطأ؛
    /// `Some(Err(body))` جسم خطأ.
    pub body: Option<Result<(), ErrorBody>>,
}

pub fn delete_account_on_response(response: FlowResponse) -> DeleteAccountOutcome {
    if response.status_code == Some(HTTP_NO_CONTENT) {
        // See `FlowBase`'s class comment on ordering.
        return DeleteAccountOutcome::SuccessThenSetLoggedOut(DeleteAccountResult);
    }

    match response.body {
        None | Some(Ok(())) => DeleteAccountOutcome::Error(make_server_error(
            response.status_code.unwrap_or(response.net_error),
            DeleteAccountServerErrorCode::KInvalidResponse,
        )),
        Some(Err(error_body)) => {
            DeleteAccountOutcome::Error(crate::state_internal::make_server_error_from_body(
                response.status_code.expect("CHECK_DEREF(status_code)"),
                error_body,
            ))
        }
    }
}

/// طلب إعادة إرسال بريد تحقق جاهز عند المضيف.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResendVerificationEmailRequest {
    pub bearer_token: String,
    // Server side will determine locale based on the Accept-Language
    // request header (which is included automatically by upstream).
    pub locale: String,
    pub timeout: Duration,
}

/// يقابل بداية `ResendVerificationEmail::operator()`.
pub fn resend_verification_email_request<B: AccountFlowBoundary>(
    boundary: &B,
    intent: VerificationIntent,
) -> Result<ResendVerificationEmailRequest, ResendVerificationEmailError> {
    let encrypted = boundary.encrypted_verification_token(intent);
    let verification_token =
        get_decrypted_verification_token(&encrypted, &|value| boundary.decrypt(value)).map_err(
            |error| match error {
                FlowTokenError::CalledInWrongState => crate::state_internal::make_client_error(
                    crate::brave_account_flow_mojom::ResendVerificationEmailClientErrorCode::KCalledInWrongState,
                ),
                _ => crate::state_internal::make_client_error(
                    crate::brave_account_flow_mojom::ResendVerificationEmailClientErrorCode::KVerificationTokenDecryptionFailed,
                ),
            },
        )?;
    Ok(ResendVerificationEmailRequest {
        bearer_token: verification_token,
        locale: String::new(),
        timeout: K_VERIFY_RESEND_TIMEOUT,
    })
}

pub fn resend_verification_email_on_response(
    response: FlowResponse,
) -> Result<ResendVerificationEmailResult, ResendVerificationEmailError> {
    if response.status_code == Some(HTTP_NO_CONTENT) {
        return Ok(ResendVerificationEmailResult);
    }

    match response.body {
        None | Some(Ok(())) => Err(make_server_error(
            response.status_code.unwrap_or(response.net_error),
            ResendVerificationEmailServerErrorCode::KInvalidResponse,
        )),
        Some(Err(error_body)) => Err(crate::state_internal::make_server_error_from_body(
            response.status_code.expect("CHECK_DEREF(status_code)"),
            error_body,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_account_mojom::LoggedInVerificationIntent;

    #[derive(Default)]
    struct FakeBoundary {
        encrypted_auth: String,
        encrypted_verification: String,
        events: Vec<String>,
    }

    impl AccountFlowBoundary for FakeBoundary {
        fn encrypted_authentication_token(&self) -> String {
            self.encrypted_auth.clone()
        }
        fn encrypted_verification_token(&self, _intent: VerificationIntent) -> String {
            self.encrypted_verification.clone()
        }
        fn decrypt(&self, encrypted: &str) -> String {
            encrypted.strip_prefix("enc:").unwrap_or("").to_string()
        }
        fn send_unowned_logout_notification(&mut self, bearer_token: &str) {
            self.events.push(format!("logout_notify:{bearer_token}"));
        }
        fn send_unowned_cancel_verification_notification(&mut self, bearer_token: &str) {
            self.events.push(format!("cancel_notify:{bearer_token}"));
        }
        fn set_logged_out(&mut self) {
            self.events.push("set_logged_out".to_string());
        }
        fn clear_verification(&mut self) {
            self.events.push("clear_verification".to_string());
        }
    }

    #[test]
    fn log_out_notifies_then_swaps_state() {
        let mut boundary = FakeBoundary {
            encrypted_auth: "enc:auth-token".to_string(),
            ..Default::default()
        };
        log_out(&mut boundary);
        assert_eq!(
            boundary.events,
            vec![
                "logout_notify:auth-token".to_string(),
                "set_logged_out".to_string()
            ]
        );

        // بلا توكن: تبديل حالة فقط.
        let mut boundary = FakeBoundary::default();
        log_out(&mut boundary);
        assert_eq!(boundary.events, vec!["set_logged_out".to_string()]);
    }

    #[test]
    fn cancel_verification_only_registration_notifies() {
        let mut boundary = FakeBoundary {
            encrypted_verification: "enc:verify-token".to_string(),
            ..Default::default()
        };
        cancel_verification(
            &mut boundary,
            VerificationIntent::LoggedOutIntent(LoggedOutVerificationIntent::KRegistration),
        );
        assert_eq!(
            boundary.events,
            vec![
                "cancel_notify:verify-token".to_string(),
                "clear_verification".to_string()
            ]
        );

        let mut boundary = FakeBoundary {
            encrypted_verification: "enc:verify-token".to_string(),
            ..Default::default()
        };
        cancel_verification(
            &mut boundary,
            VerificationIntent::LoggedInIntent(LoggedInVerificationIntent::KChangePassword),
        );
        assert_eq!(boundary.events, vec!["clear_verification".to_string()]);
    }

    #[test]
    fn delete_and_resend_requests_and_responses() {
        let boundary = FakeBoundary {
            encrypted_auth: "enc:auth-token".to_string(),
            encrypted_verification: "enc:verify-token".to_string(),
            ..Default::default()
        };
        assert_eq!(
            delete_account_request(&boundary)
                .expect("request")
                .bearer_token,
            "auth-token"
        );
        let resend = resend_verification_email_request(
            &boundary,
            VerificationIntent::LoggedOutIntent(LoggedOutVerificationIntent::KRegistration),
        )
        .expect("request");
        assert_eq!(resend.locale, "");
        assert_eq!(resend.timeout, Duration::from_secs(10));

        // توكن تحقق غائب = حالة خاطئة.
        let empty = FakeBoundary::default();
        assert!(resend_verification_email_request(
            &empty,
            VerificationIntent::LoggedOutIntent(LoggedOutVerificationIntent::KRegistration),
        )
        .is_err());

        let success = FlowResponse {
            status_code: Some(HTTP_NO_CONTENT),
            net_error: 0,
            body: None,
        };
        assert_eq!(
            delete_account_on_response(success.clone()),
            DeleteAccountOutcome::SuccessThenSetLoggedOut(DeleteAccountResult)
        );
        assert!(resend_verification_email_on_response(success).is_ok());

        let invalid = FlowResponse {
            status_code: Some(500),
            net_error: 0,
            body: None,
        };
        match delete_account_on_response(invalid) {
            DeleteAccountOutcome::Error(DeleteAccountError::ServerError(error)) => {
                assert_eq!(error.net_error_or_http_status, 500);
                assert_eq!(
                    error.error_code,
                    DeleteAccountServerErrorCode::KInvalidResponse
                );
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
