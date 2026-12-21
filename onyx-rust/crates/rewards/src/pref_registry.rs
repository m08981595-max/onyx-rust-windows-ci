// Copyright (c) 2021 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تسجيل prefs الخاصة بـRewards — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit `94b90e57081f23ad4fed2e803cd5f06a5708a85b`
//! (1.104.1)، الملفات:
//! - `components/brave_rewards/core/pref_registry.h`
//! - `components/brave_rewards/core/pref_registry.cc`
//!
//! التسجيلات كلها بترتيب الأصل وأنواعها وافتراضياتها،
//! بأسماء [`crate::pref_names`]. محلي بحت: افتراضيات
//! تخزين محلي فقط، بلا أي وجهة شبكية (ثابت
//! `kUseRewardsStagingServer` اسم pref محلي افتراضيه
//! `false` كما الأصل، لا اتصال هنا).
//! لا اختبار أصلي؛ اختبار أسفل الملف على العدد والترتيب
//! والافتراضيات.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `PrefRegistrySimple` (Chromium `components/prefs`،
//!   ليست في اللقطة): واجهة حد [`PrefRegistryBoundary`]
//!   بالدوال المستدعاة فقط؛ التخزين والسياسات عند الربط.
//! - `base::TimeDelta`/`base::Time` يقابلهما
//!   `std::time::Duration` و`()` للوقت الصفري
//!   (`base::Time()`)؛ الافتراضيات الزمنية مدد كما الأصل.

use std::time::Duration;

use crate::pref_names as prefs;

/// حد `PrefRegistrySimple` بقدر ما يستدعيه الأصل.
pub trait PrefRegistryBoundary {
    fn register_boolean_pref(&mut self, path: &str, default_value: bool);
    fn register_string_pref(&mut self, path: &str, default_value: &str);
    fn register_time_delta_pref(&mut self, path: &str, default_value: Duration);
    fn register_time_pref(&mut self, path: &str);
    fn register_dictionary_pref(&mut self, path: &str);
    fn register_list_pref(&mut self, path: &str);
    fn register_uint64_pref(&mut self, path: &str, default_value: u64);
    fn register_integer_pref(&mut self, path: &str, default_value: i32);
    fn register_double_pref(&mut self, path: &str, default_value: f64);
}

/// يقابل `RegisterProfilePrefs(registry)`.
pub fn register_profile_prefs(registry: &mut dyn PrefRegistryBoundary) {
    registry.register_boolean_pref(prefs::SHOW_LOCATION_BAR_BUTTON, true);
    registry.register_string_pref(prefs::NOTIFICATIONS, "");
    registry.register_time_delta_pref(
        prefs::NOTIFICATION_TIMER_INTERVAL,
        Duration::from_secs(24 * 3600),
    );
    registry.register_time_delta_pref(
        prefs::BACKUP_NOTIFICATION_INTERVAL,
        Duration::from_secs(30 * 24 * 3600),
    );
    registry.register_time_delta_pref(prefs::NOTIFICATION_STARTUP_DELAY, Duration::from_secs(30));
    registry.register_boolean_pref(prefs::BACKUP_SUCCEEDED, false);
    registry.register_boolean_pref(prefs::USER_HAS_FUNDED, false);
    registry.register_boolean_pref(prefs::USER_HAS_CLAIMED_GRANT, false);
    registry.register_boolean_pref(prefs::ENABLED, false);
    registry.register_string_pref(prefs::DECLARED_GEO, "");
    registry.register_string_pref(prefs::USER_VERSION, "");
    registry.register_dictionary_pref(prefs::EXTERNAL_WALLETS);
    registry.register_list_pref(prefs::P3A_PANEL_TRIGGER_COUNT);
    registry.register_list_pref(prefs::P3A_OFFER_CLICK_COUNT);
    registry.register_uint64_pref(prefs::SERVER_PUBLISHER_LIST_STAMP, 0);
    registry.register_string_pref(prefs::UPHOLD_ANON_ADDRESS, "");
    registry.register_string_pref(prefs::BADGE_TEXT, "1");
    registry.register_boolean_pref(prefs::USE_REWARDS_STAGING_SERVER, false);
    registry.register_string_pref(prefs::EXTERNAL_WALLET_TYPE, "");
    registry.register_dictionary_pref(prefs::SELF_CUSTODY_AVAILABLE);
    registry.register_boolean_pref(prefs::SELF_CUSTODY_INVITE_DISMISSED, false);
    registry.register_boolean_pref(prefs::ANON_TRANSFER_CHECKED, false);
    registry.register_integer_pref(prefs::VERSION, 0);
    registry.register_integer_pref(prefs::MIN_VISIT_TIME, 8);
    registry.register_integer_pref(prefs::MIN_VISITS, 1);
    registry.register_boolean_pref(prefs::ALLOW_NON_VERIFIED, true);
    registry.register_boolean_pref(prefs::ALLOW_VIDEO_CONTRIBUTION, true);
    registry.register_double_pref(prefs::SCORE_A, 0.0);
    registry.register_double_pref(prefs::SCORE_B, 0.0);
    registry.register_boolean_pref(prefs::AUTO_CONTRIBUTE_ENABLED, false);
    registry.register_double_pref(prefs::AUTO_CONTRIBUTE_AMOUNT, 0.0);
    registry.register_uint64_pref(prefs::NEXT_RECONCILE_STAMP, 0);
    registry.register_uint64_pref(prefs::CREATION_STAMP, 0);
    registry.register_string_pref(prefs::RECOVERY_SEED, "");
    registry.register_string_pref(prefs::PAYMENT_ID, "");
    registry.register_boolean_pref(prefs::INLINE_TIP_BUTTONS_ENABLED, false);
    registry.register_boolean_pref(prefs::INLINE_TIP_REDDIT_ENABLED, false);
    registry.register_boolean_pref(prefs::INLINE_TIP_TWITTER_ENABLED, false);
    registry.register_boolean_pref(prefs::INLINE_TIP_GITHUB_ENABLED, false);
    registry.register_dictionary_pref(prefs::PARAMETERS);
    registry.register_string_pref(prefs::WALLET_BRAVE, "");
    registry.register_string_pref(prefs::WALLET_UPHOLD, "");
    registry.register_string_pref(prefs::WALLET_BITFLYER, "");
    registry.register_string_pref(prefs::WALLET_ZEB_PAY, "");
    registry.register_string_pref(prefs::WALLET_SOLANA, "");
    registry.register_boolean_pref(prefs::DISABLED_BY_POLICY, false);
    registry.register_integer_pref(prefs::WALLET_CREATION_ENVIRONMENT, -1);
    registry.register_integer_pref(prefs::TOS_VERSION, 0);
    registry.register_list_pref(prefs::REWARDS_PAGE_VIEW_COUNT);
}

/// يقابل `RegisterProfilePrefsForMigration(registry)`.
pub fn register_profile_prefs_for_migration(registry: &mut dyn PrefRegistryBoundary) {
    // Added 05/2023
    registry.register_boolean_pref(prefs::ADS_WERE_DISABLED, false);
    registry.register_boolean_pref(prefs::HAS_ADS_P3A_STATE, false);
    // Added 07/2023
    registry.register_time_pref(prefs::ADS_ENABLED_TIMESTAMP);
    registry.register_time_delta_pref(prefs::ADS_ENABLED_TIME_DELTA, Duration::ZERO);

    registry.register_uint64_pref(prefs::PROMOTION_LAST_FETCH_STAMP, 0);
    registry.register_boolean_pref(prefs::PROMOTION_CORRUPTED_MIGRATED, false);
    registry.register_boolean_pref(prefs::FETCH_OLD_BALANCE, true);
    registry.register_boolean_pref(prefs::EMPTY_BALANCE_CHECKED, false);

    // Added 04/2026
    registry.register_string_pref(prefs::WALLET_GEMINI, "");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    enum Registration {
        Boolean(String, bool),
        String(String, String),
        TimeDelta(String, Duration),
        Time(String),
        Dictionary(String),
        List(String),
        Uint64(String, u64),
        Integer(String, i32),
        Double(String, f64),
    }

    #[derive(Default)]
    struct RecordingRegistry {
        registrations: Vec<Registration>,
    }

    impl PrefRegistryBoundary for RecordingRegistry {
        fn register_boolean_pref(&mut self, path: &str, default_value: bool) {
            self.registrations
                .push(Registration::Boolean(path.to_string(), default_value));
        }
        fn register_string_pref(&mut self, path: &str, default_value: &str) {
            self.registrations.push(Registration::String(
                path.to_string(),
                default_value.to_string(),
            ));
        }
        fn register_time_delta_pref(&mut self, path: &str, default_value: Duration) {
            self.registrations
                .push(Registration::TimeDelta(path.to_string(), default_value));
        }
        fn register_time_pref(&mut self, path: &str) {
            self.registrations
                .push(Registration::Time(path.to_string()));
        }
        fn register_dictionary_pref(&mut self, path: &str) {
            self.registrations
                .push(Registration::Dictionary(path.to_string()));
        }
        fn register_list_pref(&mut self, path: &str) {
            self.registrations
                .push(Registration::List(path.to_string()));
        }
        fn register_uint64_pref(&mut self, path: &str, default_value: u64) {
            self.registrations
                .push(Registration::Uint64(path.to_string(), default_value));
        }
        fn register_integer_pref(&mut self, path: &str, default_value: i32) {
            self.registrations
                .push(Registration::Integer(path.to_string(), default_value));
        }
        fn register_double_pref(&mut self, path: &str, default_value: f64) {
            self.registrations
                .push(Registration::Double(path.to_string(), default_value));
        }
    }

    #[test]
    fn profile_prefs_count_order_and_defaults() {
        let mut registry = RecordingRegistry::default();
        register_profile_prefs(&mut registry);
        assert_eq!(registry.registrations.len(), 49);
        assert_eq!(
            registry.registrations[0],
            Registration::Boolean(prefs::SHOW_LOCATION_BAR_BUTTON.to_string(), true)
        );
        assert_eq!(
            registry.registrations[2],
            Registration::TimeDelta(
                prefs::NOTIFICATION_TIMER_INTERVAL.to_string(),
                Duration::from_secs(86_400)
            )
        );
        assert_eq!(
            registry.registrations[16],
            Registration::String(prefs::BADGE_TEXT.to_string(), "1".to_string())
        );
        assert_eq!(
            registry.registrations[23],
            Registration::Integer(prefs::MIN_VISIT_TIME.to_string(), 8)
        );
        assert_eq!(
            registry.registrations[46],
            Registration::Integer(prefs::WALLET_CREATION_ENVIRONMENT.to_string(), -1)
        );
        assert_eq!(
            registry.registrations[48],
            Registration::List(prefs::REWARDS_PAGE_VIEW_COUNT.to_string())
        );
        // لا اسم مكررًا.
        let mut names: Vec<&String> = registry
            .registrations
            .iter()
            .map(|r| match r {
                Registration::Boolean(n, _)
                | Registration::String(n, _)
                | Registration::TimeDelta(n, _)
                | Registration::Time(n)
                | Registration::Dictionary(n)
                | Registration::List(n)
                | Registration::Uint64(n, _)
                | Registration::Integer(n, _)
                | Registration::Double(n, _) => n,
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 49);
    }

    #[test]
    fn migration_prefs_count_and_defaults() {
        let mut registry = RecordingRegistry::default();
        register_profile_prefs_for_migration(&mut registry);
        assert_eq!(registry.registrations.len(), 9);
        assert_eq!(
            registry.registrations[2],
            Registration::Time(prefs::ADS_ENABLED_TIMESTAMP.to_string())
        );
        assert_eq!(
            registry.registrations[6],
            Registration::Boolean(prefs::FETCH_OLD_BALANCE.to_string(), true)
        );
        assert_eq!(
            registry.registrations[8],
            Registration::String(prefs::WALLET_GEMINI.to_string(), "".to_string())
        );
    }
}
