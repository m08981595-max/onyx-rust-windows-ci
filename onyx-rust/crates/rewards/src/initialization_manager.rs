// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! مدير تهيئة محرك Rewards وإيقافه — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_rewards/core/engine/initialization_manager.h`
//! - `components/brave_rewards/core/engine/initialization_manager.cc`
//!
//! آلة حالة محلية بحتة بترتيب خطوات الأصل؛ قاعدة
//! البيانات والمساهمات والمحفظة الخارجية حدود مضيف،
//! وأي فعل خادمي (بارامترات/ربط محفظة) بوابته
//! خدمتنا الخاصة، لا وجهة هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - callbacks غير المتزامنة و`WeakPtr` و
//!   `PostTask` حدود مضيف متزامنة هنا بنفس الترتيب:
//!   تهيئة قاعدة ← ترحيل prefs ← مساعدون ← جاهز،
//!   وإيقاف: مسح إشعارات ← إنهاء مساهمات ← إغلاق
//!   قاعدة ← غير مهيأ. رفض البدء المكرر/الإيقاف
//!   قبل الجاهزية يعيد `false` للـcallback كما
//!   الأصل (بتسجيل خطأ عند الحدّ).
//! - خطوات `InitializeHelpers` السبع آثار typed
//!   بترتيب الأصل يسلمها الحدّ للمضيف.
//! - فشل قاعدة التهيئة يبقي الحالة `Initializing`
//!   كما الأصل حرفيًا (لا إعادة ضبط)، وفشلا إنهاء
//!   المساهمات/إغلاق القاعدة يُسجَّلان ويكمل
//!   الإيقاف بـ`true` كما الأصل.

use crate::database_util::RewardsResult;

/// يقابل `InitializationManager::State` بقيمه.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum InitializationState {
    #[default]
    Uninitialized = 0,
    Initializing = 1,
    Ready = 2,
    ShuttingDown = 3,
}

/// خطوات `InitializeHelpers` بترتيب الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitializeHelperStep {
    SetPublisherServerListTimer,
    SetReconcileStampTimer,
    SetMonthlyContributionTimer,
    ContributionInitialize,
    RewardsParametersStartAutoUpdate,
    UpholdCheckEligibility,
    LinkageCheckerStart,
}

/// حدّ مضيف المحرك.
pub trait InitializationBoundary {
    /// يقابل `LogError(FROM_HERE)`.
    fn log_error(&mut self, message: &str);
    /// يقابل `database()->Initialize(callback)`.
    fn database_initialize(&mut self) -> RewardsResult;
    /// يقابل `PrefMigrationManager::MigratePrefs`.
    fn migrate_prefs(&mut self);
    /// يقابل خطوة من `InitializeHelpers`.
    fn initialize_helper(&mut self, step: InitializeHelperStep);
    /// يقابل `client().ClearAllNotifications()`.
    fn clear_all_notifications(&mut self);
    /// يقابل `database()->FinishAllInProgressContributions`.
    fn finish_all_in_progress_contributions(&mut self) -> RewardsResult;
    /// يقابل `database()->Close(callback)`.
    fn database_close(&mut self) -> RewardsResult;
}

// Responsible for performing all necessary Rewards engine initialization,
// including database migrations, preference migrations, and startup of
// background tasks. (تعليق الأصل حرفيًا)
/// يقابل `InitializationManager`.
pub struct InitializationManager<B: InitializationBoundary> {
    boundary: B,
    state: InitializationState,
}

impl<B: InitializationBoundary> InitializationManager<B> {
    pub fn new(boundary: B) -> Self {
        Self {
            boundary,
            state: InitializationState::Uninitialized,
        }
    }

    pub fn boundary(&self) -> &B {
        &self.boundary
    }

    pub fn boundary_mut(&mut self) -> &mut B {
        &mut self.boundary
    }

    pub fn state(&self) -> InitializationState {
        self.state
    }

    pub fn is_ready(&self) -> bool {
        self.state == InitializationState::Ready
    }

    pub fn is_shutting_down(&self) -> bool {
        self.state == InitializationState::ShuttingDown
    }

    pub fn initialize(&mut self, callback: &mut dyn FnMut(bool)) {
        if self.state != InitializationState::Uninitialized {
            self.boundary
                .log_error("Initialization has already been started");
            callback(false);
            return;
        }

        self.state = InitializationState::Initializing;

        let result = self.boundary.database_initialize();
        self.on_database_initialized(callback, result);
    }

    pub fn shutdown(&mut self, callback: &mut dyn FnMut(bool)) {
        if self.state != InitializationState::Ready {
            self.boundary.log_error("Initialization not complete");
            callback(false);
            return;
        }

        self.state = InitializationState::ShuttingDown;

        self.boundary.clear_all_notifications();

        let result = self.boundary.finish_all_in_progress_contributions();
        self.on_contributions_finished(callback, result);
    }

    fn on_database_initialized(&mut self, callback: &mut dyn FnMut(bool), result: RewardsResult) {
        debug_assert_eq!(self.state, InitializationState::Initializing);

        if result != RewardsResult::Ok {
            self.boundary.log_error("Database could not be initialized");
            callback(false);
            return;
        }

        self.boundary.migrate_prefs();
        self.on_prefs_migrated(callback);
    }

    fn on_prefs_migrated(&mut self, callback: &mut dyn FnMut(bool)) {
        debug_assert_eq!(self.state, InitializationState::Initializing);

        self.initialize_helpers();

        self.state = InitializationState::Ready;

        callback(true);
    }

    fn initialize_helpers(&mut self) {
        for step in [
            InitializeHelperStep::SetPublisherServerListTimer,
            InitializeHelperStep::SetReconcileStampTimer,
            InitializeHelperStep::SetMonthlyContributionTimer,
            InitializeHelperStep::ContributionInitialize,
            InitializeHelperStep::RewardsParametersStartAutoUpdate,
            InitializeHelperStep::UpholdCheckEligibility,
            InitializeHelperStep::LinkageCheckerStart,
        ] {
            self.boundary.initialize_helper(step);
        }
    }

    fn on_contributions_finished(&mut self, callback: &mut dyn FnMut(bool), result: RewardsResult) {
        if result != RewardsResult::Ok {
            self.boundary.log_error("Error finalizing contributions");
        }

        let result = self.boundary.database_close();
        self.on_database_closed(callback, result);
    }

    fn on_database_closed(&mut self, callback: &mut dyn FnMut(bool), result: RewardsResult) {
        if result != RewardsResult::Ok {
            self.boundary.log_error("Error closing database");
        }

        self.state = InitializationState::Uninitialized;
        callback(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeBoundary {
        database_result: Option<RewardsResult>,
        contributions_result: Option<RewardsResult>,
        close_result: Option<RewardsResult>,
        events: Vec<String>,
    }

    impl InitializationBoundary for FakeBoundary {
        fn log_error(&mut self, message: &str) {
            self.events.push(format!("error:{message}"));
        }
        fn database_initialize(&mut self) -> RewardsResult {
            self.events.push("database_initialize".to_string());
            self.database_result.unwrap_or(RewardsResult::Ok)
        }
        fn migrate_prefs(&mut self) {
            self.events.push("migrate_prefs".to_string());
        }
        fn initialize_helper(&mut self, step: InitializeHelperStep) {
            self.events.push(format!("helper:{step:?}"));
        }
        fn clear_all_notifications(&mut self) {
            self.events.push("clear_notifications".to_string());
        }
        fn finish_all_in_progress_contributions(&mut self) -> RewardsResult {
            self.events.push("finish_contributions".to_string());
            self.contributions_result.unwrap_or(RewardsResult::Ok)
        }
        fn database_close(&mut self) -> RewardsResult {
            self.events.push("database_close".to_string());
            self.close_result.unwrap_or(RewardsResult::Ok)
        }
    }

    #[test]
    fn initialize_then_shutdown_full_order() {
        let mut manager = InitializationManager::new(FakeBoundary::default());
        let mut results = Vec::new();
        manager.initialize(&mut |ok| results.push(ok));
        assert_eq!(results, vec![true]);
        assert!(manager.is_ready());
        // بدء مكرر مرفوض.
        manager.initialize(&mut |ok| results.push(ok));
        assert_eq!(results, vec![true, false]);

        manager.shutdown(&mut |ok| results.push(ok));
        assert_eq!(results, vec![true, false, true]);
        assert_eq!(manager.state(), InitializationState::Uninitialized);

        let events = &manager.boundary().events;
        assert_eq!(events[0], "database_initialize");
        assert_eq!(events[1], "migrate_prefs");
        assert_eq!(
            events.iter().filter(|e| e.starts_with("helper:")).count(),
            7
        );
        let clear = events
            .iter()
            .position(|e| e == "clear_notifications")
            .unwrap();
        let finish = events
            .iter()
            .position(|e| e == "finish_contributions")
            .unwrap();
        let close = events.iter().position(|e| e == "database_close").unwrap();
        assert!(clear < finish && finish < close);
    }

    #[test]
    fn shutdown_before_ready_rejected() {
        let mut manager = InitializationManager::new(FakeBoundary::default());
        let mut results = Vec::new();
        manager.shutdown(&mut |ok| results.push(ok));
        assert_eq!(results, vec![false]);
        assert_eq!(manager.state(), InitializationState::Uninitialized);
    }

    #[test]
    fn database_failure_keeps_initializing() {
        let mut manager = InitializationManager::new(FakeBoundary {
            database_result: Some(RewardsResult::Failed),
            ..Default::default()
        });
        let mut results = Vec::new();
        manager.initialize(&mut |ok| results.push(ok));
        assert_eq!(results, vec![false]);
        // كما الأصل: لا إعادة ضبط بعد فشل القاعدة.
        assert_eq!(manager.state(), InitializationState::Initializing);
        assert!(!manager.is_ready());
    }

    #[test]
    fn shutdown_failures_still_complete() {
        let mut manager = InitializationManager::new(FakeBoundary {
            contributions_result: Some(RewardsResult::Failed),
            close_result: Some(RewardsResult::Failed),
            ..Default::default()
        });
        manager.initialize(&mut |_| {});
        let mut results = Vec::new();
        manager.shutdown(&mut |ok| results.push(ok));
        assert_eq!(results, vec![true]);
        assert_eq!(manager.state(), InitializationState::Uninitialized);
        assert_eq!(
            manager
                .boundary()
                .events
                .iter()
                .filter(|e| e.starts_with("error:"))
                .count(),
            2
        );
    }
}
