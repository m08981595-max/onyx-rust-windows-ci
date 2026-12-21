// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! جسم خطأ endpoints — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملف: `components/brave_account/endpoints/error_body.idl`.
//! مخطط أخطاء الخادم فقط: قاموس بحقل `code` واحد. لا
//! وجهة ولا مسار في هذه الوحدة، ولا تُبنى طلبات هنا؛
//! تفسير الكود منطق حالة محلي في
//! [`crate::state_internal`].
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - النوع المولّد من IDL (`endpoints/error_body.h`)
//!   غير موجود في اللقطة؛ استعماله الظاهر في
//!   `state_internal.h` هو `code.is_none()` و
//!   `code.is_int()` و`code.GetInt()` على قيمة
//!   `base::Value`. المقابل هنا [`ErrorBodyCode`]
//!   بثلاث حالات بالضبط كما يفرّع عليها الأصل: null،
//!   وعدد صحيح `i32` (قيمة `base::Value` الصحيحة)،
//!   وأي شيء آخر. تحليل JSON نفسه والتحقق من وجود
//!   الحقل أصلًا («must always be present» في IDL)
//!   عند حد توليد IDL/الربط، فلا حالة «حقل غائب»
//!   مخترعة هنا.

/// يقابل قيمة حقل `code` في `ErrorBody`: تعليق الأصل
/// «either long, or null, but must always be present».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorBodyCode {
    /// يقابل `code.is_none()`: قيمة null في جسم JSON.
    None,
    /// يقابل `code.is_int()` و`code.GetInt()`.
    Int(i32),
    /// أي قيمة أخرى (نص/منطقي/عشري/قاموس/قائمة): فرع
    /// الأصل الأخير في `MakeServerErrorCode`.
    Other,
}

/// يقابل `dictionary ErrorBody` في
/// `endpoints/error_body.idl` بحقله الوحيد.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ErrorBody {
    pub code: ErrorBodyCode,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// لا اختبار أصلي؛ اختبارنا على الحالات الثلاث كما
    /// يفرّع عليها `state_internal.h`.
    #[test]
    fn error_body_code_cases() {
        assert_eq!(
            ErrorBody {
                code: ErrorBodyCode::None
            }
            .code,
            ErrorBodyCode::None
        );
        assert_eq!(
            ErrorBody {
                code: ErrorBodyCode::Int(14004)
            }
            .code,
            ErrorBodyCode::Int(14004)
        );
        assert_ne!(ErrorBodyCode::Other, ErrorBodyCode::None);
    }
}
