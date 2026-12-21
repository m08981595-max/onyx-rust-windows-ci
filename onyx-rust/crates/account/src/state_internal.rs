// Copyright (c) 2026 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات حالة داخلية — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/brave_account/state_internal.h`
//! (namespace `brave_account::internal`). قوالب الأصل
//! الستة لبناء أخطاء العميل/الخادم من أنواع mojom
//! التدفقات ([`crate::brave_account_flow_mojom`]) ومن
//! جسم خطأ الخادم ([`crate::endpoints_error_body`]).
//! منطق محلي بحت: لا وجهة ولا طلب شبكة؛ جسم الخطأ
//! يصل جاهزًا من المضيف إن وصل.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - قوالب C++ تستخرج أنواع الخطأ الفرعية بانعكاس
//!   `decltype` على `get_client_error()`/
//!   `get_server_error()` المولّدة من mojom، وقيد
//!   `std::same_as` يطابق نوع الكود. مقابلها هنا سمات
//!   [`FlowError`]/[`ClientErrorCode`]/[`ServerErrorCode`]
//!   من عندنا كآلية Rust لنفس القيد: نوع خطأ واحد
//!   يعلن كودي عميله وخادمه، فلا تركيب خاطئ يمر.
//! - `base::unexpected(...)` في الأصل يقابل `Err(...)`
//!   في `Result` هنا؛ نوع النجاح حر كما قالب الأصل
//!   الذي لا يسميه.
//! - `mojom::IsKnownEnumValue` المولّدة مقابلها
//!   [`ServerErrorCode::from_known_i32`] بقيم ملفات
//!   mojom نفسها (انظر رأس وحدة التدفقات).

use crate::endpoints_error_body::{ErrorBody, ErrorBodyCode};

/// قيد كود خطأ عميل تدفق: كل رموز العميل في ملفات
/// mojom السبعة تبدأ بـ`kCalledInWrongState`.
pub trait ClientErrorCode: Copy {
    /// يقابل `ClientErrorCodeOf<Error>::kCalledInWrongState`.
    const K_CALLED_IN_WRONG_STATE: Self;
}

/// كود عميل يملك `kVerificationTokenDecryptionFailed`
/// (Register وChangePassword وResetPassword و
/// ResendVerificationEmail في الأصل).
pub trait VerificationTokenDecryptionFailedCode: ClientErrorCode {
    const K_VERIFICATION_TOKEN_DECRYPTION_FAILED: Self;
}

/// كود عميل يملك `kAuthenticationTokenDecryptionFailed`
/// (ChangePassword وDeleteAccount وGetServiceToken في
/// الأصل).
pub trait AuthenticationTokenDecryptionFailedCode: ClientErrorCode {
    const K_AUTHENTICATION_TOKEN_DECRYPTION_FAILED: Self;
}

/// قيد كود خطأ خادم تدفق: كل رموز الخادم في ملفات
/// mojom السبعة تحمل الحراس `kNull` و`kUnknown`.
pub trait ServerErrorCode: Copy {
    /// يقابل `ServerErrorCode::kNull`.
    const K_NULL: Self;
    /// يقابل `ServerErrorCode::kUnknown`.
    const K_UNKNOWN: Self;
    /// يقابل `mojom::IsKnownEnumValue` مع التحويل من
    /// `int` في `MakeServerErrorCode`: قيمة معروفة في
    /// ملف mojom ترجع نفسها، وغيرها `None`.
    fn from_known_i32(value: i32) -> Option<Self>;
}

/// قيد اتحاد خطأ تدفق (`LoginError` وأخواته): كودا
/// العميل والخادم الخاصان به وبناؤه من أي منهما، كما
/// يستخرجهما قالبا الأصل من النوع المولّد.
pub trait FlowError: Sized {
    type ClientCode: ClientErrorCode;
    type ServerCode: ServerErrorCode;
    /// يقابل `Error::NewClientError(ClientError::New(code))`.
    fn new_client_error(error_code: Self::ClientCode) -> Self;
    /// يقابل `Error::NewServerError(ServerError::New(status, code))`.
    fn new_server_error(net_error_or_http_status: i32, error_code: Self::ServerCode) -> Self;
}

/// يقابل `MakeClientError<Error>(client_error_code)`.
pub fn make_client_error<E: FlowError>(client_error_code: E::ClientCode) -> E {
    E::new_client_error(client_error_code)
}

/// يقابل `MakeCalledInWrongStateError<Error>()`:
/// `base::unexpected` بخطأ عميل `kCalledInWrongState`.
pub fn make_called_in_wrong_state_error<T, E: FlowError>() -> Result<T, E> {
    Err(make_client_error(E::ClientCode::K_CALLED_IN_WRONG_STATE))
}

/// يقابل `MakeVerificationTokenDecryptionFailedError<Error>()`.
pub fn make_verification_token_decryption_failed_error<T, E: FlowError>() -> Result<T, E>
where
    E::ClientCode: VerificationTokenDecryptionFailedCode,
{
    Err(make_client_error(
        E::ClientCode::K_VERIFICATION_TOKEN_DECRYPTION_FAILED,
    ))
}

/// يقابل `MakeAuthenticationTokenDecryptionFailedError<Error>()`.
pub fn make_authentication_token_decryption_failed_error<T, E: FlowError>() -> Result<T, E>
where
    E::ClientCode: AuthenticationTokenDecryptionFailedCode,
{
    Err(make_client_error(
        E::ClientCode::K_AUTHENTICATION_TOKEN_DECRYPTION_FAILED,
    ))
}

/// يقابل `MakeServerErrorCode<ServerErrorCode>(error_body)`
/// بفروعه الثلاثة بترتيب الأصل: null إلى `kNull`، وعدد
/// صحيح معروف إلى قيمته، وكل ما عداه إلى `kUnknown`.
pub fn make_server_error_code<S: ServerErrorCode>(error_body: ErrorBody) -> S {
    match error_body.code {
        ErrorBodyCode::None => S::K_NULL,
        ErrorBodyCode::Int(value) => S::from_known_i32(value).unwrap_or(S::K_UNKNOWN),
        ErrorBodyCode::Other => S::K_UNKNOWN,
    }
}

/// يقابل `MakeServerError<Error>(net_error_or_http_status,
/// server_error_code)`.
pub fn make_server_error<E: FlowError>(
    net_error_or_http_status: i32,
    server_error_code: E::ServerCode,
) -> E {
    E::new_server_error(net_error_or_http_status, server_error_code)
}

/// يقابل تحميل `MakeServerError<Error>(net_error_or_http_status,
/// error_body)` الثاني في الأصل.
pub fn make_server_error_from_body<E: FlowError>(
    net_error_or_http_status: i32,
    error_body: ErrorBody,
) -> E {
    make_server_error(net_error_or_http_status, make_server_error_code(error_body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brave_account_flow_mojom::{
        ChangePasswordClientErrorCode, ChangePasswordError, DeleteAccountError, LoginClientError,
        LoginClientErrorCode, LoginError, LoginServerError, LoginServerErrorCode, RegisterError,
    };

    /// لا اختبار أصلي مباشر لهذا الملف في اللقطة
    /// (يُختبر عبر التدفقات)؛ اختباراتنا على فروعه كما هي.
    #[test]
    fn called_in_wrong_state_for_each_flow_shape() {
        let login: Result<(), LoginError> = make_called_in_wrong_state_error();
        assert_eq!(
            login,
            Err(LoginError::ClientError(LoginClientError {
                error_code: LoginClientErrorCode::KCalledInWrongState
            }))
        );
        let delete: Result<(), DeleteAccountError> = make_called_in_wrong_state_error();
        assert!(matches!(
            delete,
            Err(DeleteAccountError::ClientError(error))
                if error.error_code as i32 == 0
        ));
    }

    #[test]
    fn decryption_failed_errors() {
        let register: Result<(), RegisterError> = make_verification_token_decryption_failed_error();
        assert!(matches!(
            register,
            Err(RegisterError::ClientError(error)) if error.error_code as i32 == 4
        ));
        let change: Result<(), ChangePasswordError> =
            make_authentication_token_decryption_failed_error();
        assert!(matches!(
            change,
            Err(ChangePasswordError::ClientError(error))
                if error.error_code
                    == ChangePasswordClientErrorCode::KAuthenticationTokenDecryptionFailed
        ));
    }

    #[test]
    fn server_error_code_branches_in_order() {
        // code: null
        assert_eq!(
            make_server_error_code::<LoginServerErrorCode>(ErrorBody {
                code: ErrorBodyCode::None
            }),
            LoginServerErrorCode::KNull
        );
        // code: عدد صحيح معروف
        assert_eq!(
            make_server_error_code::<LoginServerErrorCode>(ErrorBody {
                code: ErrorBodyCode::Int(14004)
            }),
            LoginServerErrorCode::KIncorrectCredentials
        );
        // code: عدد صحيح غير معروف
        assert_eq!(
            make_server_error_code::<LoginServerErrorCode>(ErrorBody {
                code: ErrorBodyCode::Int(99999)
            }),
            LoginServerErrorCode::KUnknown
        );
        // code: نوع آخر
        assert_eq!(
            make_server_error_code::<LoginServerErrorCode>(ErrorBody {
                code: ErrorBodyCode::Other
            }),
            LoginServerErrorCode::KUnknown
        );
        // الحراس نفسها قيم معروفة في الأصل.
        assert_eq!(
            make_server_error_code::<LoginServerErrorCode>(ErrorBody {
                code: ErrorBodyCode::Int(-1)
            }),
            LoginServerErrorCode::KInvalidResponse
        );
    }

    #[test]
    fn server_error_both_overloads() {
        assert_eq!(
            make_server_error::<LoginError>(500, LoginServerErrorCode::KUnknown),
            LoginError::ServerError(LoginServerError {
                net_error_or_http_status: 500,
                error_code: LoginServerErrorCode::KUnknown
            })
        );
        assert_eq!(
            make_server_error_from_body::<LoginError>(
                400,
                ErrorBody {
                    code: ErrorBodyCode::Int(11003)
                }
            ),
            LoginError::ServerError(LoginServerError {
                net_error_or_http_status: 400,
                error_code: LoginServerErrorCode::KEmailNotVerified
            })
        );
        // حالة شبكة سالبة كما تعليق بنية الخطأ.
        assert_eq!(
            make_server_error_from_body::<LoginError>(
                -2,
                ErrorBody {
                    code: ErrorBodyCode::None
                }
            ),
            LoginError::ServerError(LoginServerError {
                net_error_or_http_status: -2,
                error_code: LoginServerErrorCode::KNull
            })
        );
    }
}
