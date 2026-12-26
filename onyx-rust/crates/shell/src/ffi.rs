//! ربط حدود المحرك بتنفيذ فعلي (إصلاح R-01 من مراجعة
//! مرحلتي 0 و1): مضيف CEF ‏C++ يستدعي هذه الدوال عبر FFI
//! ثابت، فقرار Shields والحقن والكوكيز وHTTPS وتفسير
//! العنوان وعدّاد كل موقع كلها من منطق Rust المختبر خلف
//! [`EngineBoundary`]، لا مرآة C++ ثانية تتباعد. ما يبقى
//! عند المضيف: النوافذ والتبويبات والرسم (عيب موثق حتى
//! ربط WebView2 على ويندوز خلف نفس الحدود).
//!
//! wave16: قُسّم الملف الواحد (3681 سطرًا، عقدة رسم
//! 155 حافة) إلى وحدات فرعية موضوعية تحت `ffi/` بلا
//! تغيير أي رمز `extern "C"` أو منطق؛ إعادة التصدير
//! هنا تبقي مسارات `crate::ffi::onyx_*` كما هي.

#![allow(unsafe_code, clippy::missing_safety_doc)]

mod common;
mod frecency;
mod gates;
mod host;
mod link;
mod omnibox;
mod pages;
mod pdf;
mod permissions;
mod shields;
mod stage_pages;
mod visual;
mod wallet;

pub use common::*;
pub use frecency::*;
pub use gates::*;
pub use host::*;
pub use link::*;
pub use omnibox::*;
pub use pages::*;
pub use pdf::*;
pub use permissions::*;
pub use shields::*;
pub use stage_pages::*;
pub use visual::*;
pub use wallet::*;

#[cfg(test)]
pub(crate) use crate::boundary_core::BoundaryCore;
#[cfg(test)]
pub(crate) use crate::cname_dns::SystemCnameResolver;
#[cfg(test)]
pub(crate) use crate::engine::{EngineBoundary, EngineRequest, EngineTabId, RequestDecision};
#[cfg(test)]
use common::{alloc_out, write_out};
#[cfg(test)]
use host::{ignore_cert_errors_allowed, proxy_server_loopback_allowed};
#[cfg(test)]
use link::parse_farbling_token_hex;
#[cfg(test)]
use link::webstore_relabel_js_for_url;
#[cfg(test)]
use pages::{body_with_host_private, INTERNAL_POST_BODY_MAX};
#[cfg(test)]
pub(crate) use std::ffi::{c_char, c_int, CStr};
#[cfg(test)]
pub(crate) use std::time::{Duration, Instant};

#[cfg(test)]
mod tests_a;
#[cfg(test)]
mod tests_b;
#[cfg(test)]
mod tests_c;
