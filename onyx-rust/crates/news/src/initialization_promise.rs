// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! وعد تهيئة News — ترجمة حرفية إلى Rust من brave-core
//! (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/brave_news/browser/initialization_promise.h`
//! - `components/brave_news/browser/initialization_promise.cc`
//!
//! باختبارات `initialization_promise_unittest.cc` منعكسة
//! أسفل الملف على مستوى القرار (حالة/محاولات/نجاح بعد
//! إعادة/فشل عند الحد)؛ جلب الناشرين الشبكي في اختبار
//! الأصل حدّ مضيف هنا كما هو في الأصل نفسه
//! (`PublishersController::GetLocale` غير مترجم بعد،
//! ولا وجهة News عندنا: SPEC بند 40 — الأخبار ملغاة
//! كخدمة، والمنطق المحلي خامل خلف بوابة البروفايل).
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `BraveNewsPrefManager` حدّ: `IsEnabled` ولقطة
//!   الاشتراكات مدخلان، و`SetChannelSubscribed` أثر
//!   [`InitializationEffect::SetChannelSubscribed`]
//!   ينفذه المضيف على مدير prefs عنده.
//! - `GetLocale` غير المتزامن و`base::OneShotEvent`
//!   و`PostDelayedTask` آثار صريحة يرجعها القرار
//!   بترتيب الأصل نفسه: المضيف يجلب اللغة (أو يبوّبها
//!   NeedsOwnService) ثم يستدعي
//!   [`InitializationPromise::on_got_locale`]، ويجدول
//!   إعادة [`InitializationPromise::initialize`] بعد
//!   التأخير المرجع، ويشغّل الردود المعلقة عند
//!   [`InitializationEffect::SignalComplete`]. عدد
//!   الردود المعلقة محفوظ هنا كما طابور الحدث الأصلي.
//! - `CHECK(pref_manager_->IsEnabled())` و
//!   `CHECK_EQ(State::kInitializing, state_)` إيقاف
//!   فوري كما الأصل (بند 19).

use crate::channels_controller::K_TOP_SOURCES_CHANNEL;
use crate::subscriptions_snapshot::SubscriptionsSnapshot;

const K_BACKOFFS: [i64; 3] = [1, 5, 10];
const K_NUM_BACKOFFS: usize = K_BACKOFFS.len();

/// يقابل `InitializationPromise::State`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    None,
    Initializing,
    Initialized,
    Failed,
}

/// أثر قرار التهيئة بترتيب حدوثه في الأصل؛ ينفذه
/// المضيف (انظر رأس الوحدة).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitializationEffect {
    /// الرد يُشغَّل فورًا لأن الحالة منتهية أصلًا
    /// (`kInitialized`/`kFailed` في `OnceInitialized`).
    RunCallbackNow,
    /// `get_locale_.Run(...)`: اجلب لغة الناشرين ثم
    /// سلّمها إلى `on_got_locale`.
    GetLocale,
    /// `pref_manager_->SetChannelSubscribed(locale,
    /// kTopSourcesChannel, true)`.
    SetChannelSubscribed {
        locale: String,
        channel: &'static str,
    },
    /// `on_initializing_prefs_complete_.Signal()`:
    /// شغّل هذا العدد من الردود المعلقة.
    SignalComplete { pending_callbacks: usize },
    /// `PostDelayedTask(Initialize, Seconds(delay))`.
    ScheduleRetry { delay_secs: i64 },
}

#[derive(Debug, Clone)]
pub struct InitializationPromise {
    no_retry_delay_for_testing: bool,
    max_retries: usize,
    attempts: usize,
    state: State,
    pending_callbacks: usize,
    signaled: bool,
}

impl InitializationPromise {
    pub fn new(max_retries: usize) -> Self {
        Self {
            no_retry_delay_for_testing: false,
            max_retries,
            attempts: 0,
            state: State::None,
            pending_callbacks: 0,
            signaled: false,
        }
    }

    /// يقابل `OnceInitialized`: `is_enabled` هو
    /// `pref_manager_->IsEnabled()` ولقطة الاشتراكات
    /// `pref_manager_->GetSubscriptions()` عند بدء
    /// التهيئة (لا تُقرأ إن كانت الحالة منتهية أو
    /// التهيئة جارية، كما الأصل).
    pub fn once_initialized(
        &mut self,
        is_enabled: bool,
        subscriptions: &SubscriptionsSnapshot,
    ) -> Vec<InitializationEffect> {
        // This should only be called when Brave News is enabled.
        assert!(is_enabled, "CHECK(pref_manager_->IsEnabled())");

        if self.state == State::Initialized || self.state == State::Failed {
            return vec![InitializationEffect::RunCallbackNow];
        }

        self.pending_callbacks += 1;

        // Only start initializing once.
        if self.state == State::None {
            return self.initialize(subscriptions);
        }
        Vec::new()
    }

    /// يقابل `Initialize`؛ يستدعيها المضيف أيضًا عند
    /// حلول إعادة المحاولة المجدولة، بلقطة اشتراكات
    /// حديثة كما يقرأها الأصل من مدير prefs كل مرة.
    pub fn initialize(
        &mut self,
        subscriptions: &SubscriptionsSnapshot,
    ) -> Vec<InitializationEffect> {
        self.state = State::Initializing;

        // If things are already initialized, we're done!
        if !subscriptions.channels().is_empty()
            || !subscriptions.enabled_publishers().is_empty()
            || !subscriptions.disabled_publishers().is_empty()
            || !subscriptions.direct_feeds().is_empty()
        {
            self.state = State::Initialized;
            return vec![self.signal()];
        }

        vec![InitializationEffect::GetLocale]
    }

    /// يقابل `OnGotLocale`.
    pub fn on_got_locale(&mut self, locale: &str) -> Vec<InitializationEffect> {
        assert_eq!(
            State::Initializing,
            self.state,
            "CHECK_EQ(State::kInitializing, state_)"
        );

        // Keep track of which attempt this is.
        self.attempts += 1;

        if !locale.is_empty() {
            self.state = State::Initialized;
            return vec![
                InitializationEffect::SetChannelSubscribed {
                    locale: locale.to_string(),
                    channel: K_TOP_SOURCES_CHANNEL,
                },
                self.signal(),
            ];
        }

        // We signal even if nothing managed to initialized
        // because otherwise we'll get stuck.
        if self.attempts >= self.max_retries {
            self.state = State::Failed;
            return vec![self.signal()];
        }

        // Determine how long we should wait based on the
        // number of times we've retried.
        let retry_delay = if self.no_retry_delay_for_testing {
            0
        } else {
            K_BACKOFFS[self.attempts.min(K_NUM_BACKOFFS - 1)]
        };
        vec![InitializationEffect::ScheduleRetry {
            delay_secs: retry_delay,
        }]
    }

    fn signal(&mut self) -> InitializationEffect {
        self.signaled = true;
        let pending_callbacks = self.pending_callbacks;
        self.pending_callbacks = 0;
        InitializationEffect::SignalComplete { pending_callbacks }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn failed(&self) -> bool {
        self.state == State::Failed
    }

    pub fn complete(&self) -> bool {
        self.signaled
    }

    pub fn set_no_retry_delay_for_testing(&mut self, no_retry_delay: bool) {
        self.no_retry_delay_for_testing = no_retry_delay;
    }

    pub fn attempts_for_testing(&self) -> usize {
        self.attempts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn empty_subscriptions() -> SubscriptionsSnapshot {
        SubscriptionsSnapshot::new(
            BTreeSet::new(),
            BTreeSet::new(),
            Vec::new(),
            BTreeMap::new(),
        )
    }

    /// يقود القرار كما اختبار الأصل: نجاح جلب اللغة
    /// بعد `retries` محاولة فاشلة، بلا تأخير إعادة.
    fn initialize_and_get_locale(retries: usize) -> (InitializationPromise, String) {
        let mut promise = InitializationPromise::new(3);
        promise.set_no_retry_delay_for_testing(true);
        let subscriptions = empty_subscriptions();
        let mut effects = promise.once_initialized(true, &subscriptions);
        let mut locale = String::new();
        loop {
            let mut next = Vec::new();
            for effect in effects {
                match effect {
                    InitializationEffect::GetLocale => {
                        let should_succeed = promise.attempts_for_testing() >= retries;
                        next = promise.on_got_locale(if should_succeed { "en_NZ" } else { "" });
                    }
                    InitializationEffect::ScheduleRetry { delay_secs } => {
                        assert_eq!(delay_secs, 0);
                        next = promise.initialize(&subscriptions);
                    }
                    InitializationEffect::SetChannelSubscribed {
                        locale: subscribed_locale,
                        channel,
                    } => {
                        assert_eq!(channel, K_TOP_SOURCES_CHANNEL);
                        locale = subscribed_locale;
                    }
                    InitializationEffect::SignalComplete { .. }
                    | InitializationEffect::RunCallbackNow => {}
                }
            }
            if next.is_empty() {
                break;
            }
            effects = next;
        }
        (promise, locale)
    }

    /// يعكس `WaitingForInitializationChangesState`.
    #[test]
    fn waiting_for_initialization_changes_state() {
        let mut promise = InitializationPromise::new(3);
        assert_eq!(State::None, promise.state());
        let effects = promise.once_initialized(true, &empty_subscriptions());
        assert_eq!(effects, vec![InitializationEffect::GetLocale]);
        assert_eq!(State::Initializing, promise.state());
    }

    /// يعكس `InitializedLocaleIsCorrect`.
    #[test]
    fn initialized_locale_is_correct() {
        let (promise, locale) = initialize_and_get_locale(0);
        assert_eq!("en_NZ", locale);
        assert_eq!(1, promise.attempts_for_testing());
    }

    /// يعكس `InitializationRetries`.
    #[test]
    fn initialization_retries() {
        let (promise, locale) = initialize_and_get_locale(1);
        assert_eq!("en_NZ", locale);
        assert!(promise.complete());
        assert!(!promise.failed());
        assert_eq!(2, promise.attempts_for_testing());
    }

    /// يعكس `InitializationDoesNotRetryFourTimes`.
    #[test]
    fn initialization_does_not_retry_four_times() {
        let (promise, locale) = initialize_and_get_locale(4);
        assert_eq!("", locale);
        assert!(promise.complete());
        assert!(promise.failed());
        assert_eq!(3, promise.attempts_for_testing());
    }

    /// اشتراكات قائمة أصلًا: تهيئة فورية بلا جلب لغة،
    /// ورد لاحق يُشغَّل فورًا (فرعا `Initialize` و
    /// `OnceInitialized` في الأصل).
    #[test]
    fn already_initialized_subscriptions() {
        let subscriptions = SubscriptionsSnapshot::new(
            BTreeSet::new(),
            BTreeSet::new(),
            Vec::new(),
            BTreeMap::from([("en_US".to_string(), vec![K_TOP_SOURCES_CHANNEL.to_string()])]),
        );
        let mut promise = InitializationPromise::new(3);
        let effects = promise.once_initialized(true, &subscriptions);
        assert_eq!(
            effects,
            vec![InitializationEffect::SignalComplete {
                pending_callbacks: 1
            }]
        );
        assert_eq!(State::Initialized, promise.state());
        assert_eq!(
            promise.once_initialized(true, &subscriptions),
            vec![InitializationEffect::RunCallbackNow]
        );
    }

    /// تأخيرا التراجع في الأصل: محاولة أولى فاشلة
    /// تنتظر `kBackoffs[1]`=5 والثانية `kBackoffs[2]`=10.
    #[test]
    fn backoff_delays_match_upstream() {
        let subscriptions = empty_subscriptions();
        let mut promise = InitializationPromise::new(3);
        promise.once_initialized(true, &subscriptions);
        assert_eq!(
            promise.on_got_locale(""),
            vec![InitializationEffect::ScheduleRetry { delay_secs: 5 }]
        );
        promise.initialize(&subscriptions);
        assert_eq!(
            promise.on_got_locale(""),
            vec![InitializationEffect::ScheduleRetry { delay_secs: 10 }]
        );
    }
}
