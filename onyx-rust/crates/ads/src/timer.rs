// Copyright (c) 2020 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0.

//! مؤقّت أحادي ومؤقّت تراجع أسي — ترجمة حرفية إلى
//! Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/internal/common/timer/timer.h`
//! - `components/brave_ads/core/internal/common/timer/timer.cc`
//! - `components/brave_ads/core/internal/common/timer/backoff_timer.h`
//! - `components/brave_ads/core/internal/common/timer/backoff_timer.cc`
//!
//! باختبارات تعكس حالات `backoff_timer_unittest.cc`
//! (لا تراكم مع `Start`، تراكم أسي مع الخصوصية بسقف
//! ساعة، `Stop` يعيد الضبط ويعيد حالته). جدولة
//! محلية بحتة؛ لا خدمة ولا وجهة هنا.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `base::WallClockTimer` و`Time::Now` و
//!   `base::Location` حدود مضيف في
//!   [`AdsTimerBoundary`]: المضيف يجدول المهمة عند
//!   `fire_at` ويستدعيها؛ هنا تُحفظ المهمة وتُسلَّم
//!   للمضيف عند البدء، وحالة التشغيل/الإيقاف قرار
//!   هذه الوحدة كما الأصل.
//! - اهتزاز الخصوصية من [`crate::random_util`]
//!   المترجمة سابقًا بمصدر `rand_double` محقون.
//! - قيمة تأخير الاختبار العالمية
//!   (`ScopedTimerDelaySetterForTesting` مع
//!   `CHECK_IS_TEST`) مدخل صريح `delay_for_testing`
//!   بدل حالة عالمية، بنفس القرار.
//! - سلوك الأصل الحرفي محفوظ: `BackoffTimer::Start`
//!   لا يحدّث `backoff_delay_` (فقط `StartWithPrivacy`
//!   يفعل)، فتكرار `Start` لا يراكم تراجعًا —
//!   اختبار الأصل `StartDoesNotAccumulateBackoff`
//!   يثبّت ذلك.

use std::time::Duration;

use crate::random_util::rand_time_delta_with_jitter;

/// حدّ مضيف الجدولة والعشوائية.
pub trait AdsTimerBoundary {
    /// يقابل `base::Time::Now()` بمللي Unix.
    fn now_unix_ms(&self) -> i64;
    /// يقابل `base::RandDouble()` في [0, 1).
    fn rand_double(&mut self) -> f64;
    /// يقابل `WallClockTimer::Start(location, fire_at,
    /// task)`: جدولة المهمة عند المضيف.
    fn schedule(&mut self, fire_at_unix_ms: i64, task: Box<dyn FnOnce()>);
    /// يقابل `WallClockTimer::Stop()`.
    fn cancel(&mut self);
}

// A one-shot timer backed by `base::WallClockTimer`, so it fires correctly
// even if `TimeTicks` freeze during system suspend. `StartWithPrivacy`
// randomizes the delay for privacy. (تعليق الأصل حرفيًا)
/// يقابل `Timer`.
pub struct Timer<B: AdsTimerBoundary> {
    boundary: B,
    running: bool,
    desired_run_time_ms: i64,
    delay_for_testing: Option<Duration>,
}

impl<B: AdsTimerBoundary> Timer<B> {
    pub fn new(boundary: B) -> Self {
        Self {
            boundary,
            running: false,
            desired_run_time_ms: 0,
            delay_for_testing: None,
        }
    }

    pub fn boundary(&self) -> &B {
        &self.boundary
    }

    pub fn boundary_mut(&mut self) -> &mut B {
        &mut self.boundary
    }

    /// يقابل `ScopedTimerDelaySetterForTesting` كمدخل
    /// صريح (انظر رأس الوحدة).
    pub fn set_delay_for_testing(&mut self, delay: Option<Duration>) {
        self.delay_for_testing = delay;
    }

    // `location` provides basic info where the timer was posted from. Start a
    // timer to run at the given `delay` from now. If the timer is already
    // running, it will be replaced to call the given `user_task`. Returns the
    // time the delayed task will be fired. (تعليق الأصل)
    pub fn start(&mut self, delay: Duration, user_task: Box<dyn FnOnce()>) -> i64 {
        self.stop();
        let fire_at = self.boundary.now_unix_ms()
            + self.delay_for_testing.unwrap_or(delay).as_millis() as i64;
        self.boundary.schedule(fire_at, user_task);
        self.running = true;
        self.desired_run_time_ms = fire_at;
        fire_at
    }

    // Start a timer to run at a geometrically distributed number of seconds
    // `delay` from now. (تعليق الأصل مختصرًا)
    pub fn start_with_privacy(&mut self, delay: Duration, user_task: Box<dyn FnOnce()>) -> i64 {
        let boundary = &mut self.boundary;
        let rand_delay = rand_time_delta_with_jitter(delay, &mut || boundary.rand_double(), None);
        // CHECK(!rand_delay.is_negative()) في الأصل؛
        // Duration لا تكون سالبة أصلًا.
        self.start(rand_delay, user_task)
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    // Call this method to stop the timer. It is a no-op if the timer is not
    // running. Returns `true` if the timer was stopped, otherwise returns
    // `false`. (تعليق الأصل حرفيًا)
    pub fn stop(&mut self) -> bool {
        let was_running = self.running;
        self.boundary.cancel();
        self.running = false;
        was_running
    }

    pub fn desired_run_time_ms(&self) -> i64 {
        self.desired_run_time_ms
    }
}

// A one-shot timer with exponential backoff, backed by
// `base::WallClockTimer` so it fires correctly even if `TimeTicks` freeze
// during system suspend. Backoff resets on `Stop`. (تعليق الأصل حرفيًا)
/// يقابل `BackoffTimer`.
pub struct BackoffTimer<B: AdsTimerBoundary> {
    timer: Timer<B>,
    backoff_delay: Option<Duration>,
    max_backoff_delay: Duration,
}

impl<B: AdsTimerBoundary> BackoffTimer<B> {
    pub fn new(boundary: B) -> Self {
        Self {
            timer: Timer::new(boundary),
            backoff_delay: None,
            // Default maximum backoff delay is 1 hour.
            max_backoff_delay: Duration::from_secs(60 * 60),
        }
    }

    pub fn timer(&self) -> &Timer<B> {
        &self.timer
    }

    pub fn timer_mut(&mut self) -> &mut Timer<B> {
        &mut self.timer
    }

    // Start a timer to run at the given `delay` from now backing off
    // exponentially for each call. If the timer is already running, it will
    // be replaced to call the given `user_task`. Returns the time the
    // delayed task will be fired. (تعليق الأصل)
    pub fn start(&mut self, delay: Duration, user_task: Box<dyn FnOnce()>) -> i64 {
        self.timer.stop();
        let calculated = self.calculate_delay(delay);
        self.timer.start(calculated, user_task)
    }

    // Start a timer to run at a geometrically distributed number of seconds
    // `~delay` from now backing off exponentially for each call.
    pub fn start_with_privacy(&mut self, delay: Duration, user_task: Box<dyn FnOnce()>) -> i64 {
        self.timer.stop();
        self.backoff_delay = Some(self.calculate_delay(delay));
        let backoff_delay = self.backoff_delay.expect("CHECK(backoff_delay_)");
        self.timer.start_with_privacy(backoff_delay, user_task)
    }

    // Returns `true` if the timer is running (i.e., not stopped).
    pub fn is_running(&self) -> bool {
        self.timer.is_running()
    }

    // Call this method to stop the timer if running and to reset the
    // exponential backoff delay. Returns `true` if the timer was stopped,
    // otherwise returns `false`. (تعليق الأصل حرفيًا)
    pub fn stop(&mut self) -> bool {
        // Reset the backoff so the next Start does not double the delay.
        self.backoff_delay = None;
        self.timer.stop()
    }

    // Optionally call this method to set the maximum backoff delay to
    // `max_delay`. Default maximum backoff delay is 1 hour.
    pub fn set_max_backoff_delay(&mut self, max_backoff_delay: Duration) {
        self.max_backoff_delay = max_backoff_delay;
    }

    fn calculate_delay(&self, delay: Duration) -> Duration {
        match self.backoff_delay {
            Some(backoff_delay) => std::cmp::min(backoff_delay * 2, self.max_backoff_delay),
            None => delay,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct FakeBoundary {
        now_ms: i64,
        scheduled: Rc<RefCell<Vec<i64>>>,
        cancels: u64,
    }

    impl AdsTimerBoundary for FakeBoundary {
        fn now_unix_ms(&self) -> i64 {
            self.now_ms
        }
        fn rand_double(&mut self) -> f64 {
            // عامل اهتزاز 1.0 بالضبط: 0.5 + 0.5.
            0.5
        }
        fn schedule(&mut self, fire_at_unix_ms: i64, _task: Box<dyn FnOnce()>) {
            self.scheduled.borrow_mut().push(fire_at_unix_ms);
        }
        fn cancel(&mut self) {
            self.cancels += 1;
        }
    }

    fn backoff() -> (BackoffTimer<FakeBoundary>, Rc<RefCell<Vec<i64>>>) {
        let scheduled = Rc::new(RefCell::new(Vec::new()));
        let timer = BackoffTimer::new(FakeBoundary {
            now_ms: 1_000_000,
            scheduled: scheduled.clone(),
            cancels: 0,
        });
        (timer, scheduled)
    }

    fn noop() -> Box<dyn FnOnce()> {
        Box::new(|| {})
    }

    #[test]
    fn is_not_running_initially_and_stop_returns_false() {
        let (mut timer, _) = backoff();
        assert!(!timer.is_running());
        assert!(!timer.stop());
    }

    #[test]
    fn start_does_not_accumulate_backoff() {
        let (mut timer, scheduled) = backoff();
        let first = timer.start(Duration::from_secs(10), noop());
        assert!(timer.is_running());
        let second = timer.start(Duration::from_secs(10), noop());
        assert_eq!(first, 1_000_000 + 10_000);
        assert_eq!(second, first);
        assert_eq!(scheduled.borrow().len(), 2);
    }

    #[test]
    fn start_with_privacy_backs_off_exponentially_to_cap() {
        let (mut timer, _) = backoff();
        // اهتزاز بعامل 1.0: التأخيرات 10، 20، 40...
        assert_eq!(
            timer.start_with_privacy(Duration::from_secs(10), noop()),
            1_000_000 + 10_000
        );
        assert_eq!(
            timer.start_with_privacy(Duration::from_secs(10), noop()),
            1_000_000 + 20_000
        );
        assert_eq!(
            timer.start_with_privacy(Duration::from_secs(10), noop()),
            1_000_000 + 40_000
        );
        // سقف مخصص.
        timer.set_max_backoff_delay(Duration::from_secs(50));
        assert_eq!(
            timer.start_with_privacy(Duration::from_secs(10), noop()),
            1_000_000 + 50_000
        );
        assert_eq!(
            timer.start_with_privacy(Duration::from_secs(10), noop()),
            1_000_000 + 50_000
        );
    }

    #[test]
    fn stop_resets_backoff_and_returns_true_if_running() {
        let (mut timer, _) = backoff();
        timer.start_with_privacy(Duration::from_secs(10), noop());
        timer.start_with_privacy(Duration::from_secs(10), noop());
        assert!(timer.stop());
        assert!(!timer.is_running());
        assert_eq!(
            timer.start_with_privacy(Duration::from_secs(10), noop()),
            1_000_000 + 10_000
        );
    }

    #[test]
    fn timer_delay_for_testing_overrides() {
        let scheduled = Rc::new(RefCell::new(Vec::new()));
        let mut timer = Timer::new(FakeBoundary {
            now_ms: 500,
            scheduled: scheduled.clone(),
            cancels: 0,
        });
        timer.set_delay_for_testing(Some(Duration::from_secs(7)));
        assert_eq!(
            timer.start(Duration::from_secs(42 * 60), noop()),
            500 + 7_000
        );
        assert_eq!(timer.desired_run_time_ms(), 500 + 7_000);
        assert!(timer.stop());
        assert!(!timer.stop());
    }
}
