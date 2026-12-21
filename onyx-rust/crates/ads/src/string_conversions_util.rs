// Copyright (c) 2022 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تحويلات نصية — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_ads/core/internal/common/strings/string_conversions_util.h`
//! - `components/brave_ads/core/internal/common/strings/string_conversions_util.cc`
//!
//! باختباري `string_conversions_util_unittest.cc`
//! منعكسين أسفل الملف.

const K_TRUE: &str = "true";
const K_FALSE: &str = "false";

pub fn bool_to_string(value: bool) -> String {
    if value { K_TRUE } else { K_FALSE }.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// يعكس `TrueBoolToString`.
    #[test]
    fn true_bool_to_string() {
        assert_eq!("true", bool_to_string(true));
    }

    /// يعكس `FalseBoolToString`.
    #[test]
    fn false_bool_to_string() {
        assert_eq!("false", bool_to_string(false));
    }
}
