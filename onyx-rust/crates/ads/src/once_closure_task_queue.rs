// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! طابور مهام تُنفَّذ مرة واحدة عند التفريغ — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/brave_ads/core/public/common/functional/once_closure_task_queue.h`
//! - `components/brave_ads/core/internal/common/functional/once_closure_task_queue.cc`
//! - اختباره `once_closure_task_queue_unittest.cc` (حالتاه
//!   منعكستان أسفل الملف).
//!
//! ## أمانة سلوكية مقصودة
//! - يبدأ `should_queue` بـ`true`، و[`OnceClosureTaskQueue::add`]
//!   بعد إيقاف الطابور إيقاف فوري كما `CHECK(should_queue_)`
//!   في الأصل، لا تجاهل صامت.
//! - [`OnceClosureTaskQueue::flush_and_stop_queueing`] يقلب
//!   `should_queue` إلى `false` قبل تنفيذ أي مهمة، وينفذ
//!   المهام بترتيب الإضافة (FIFO)، والمهمة الجارية تبقى في
//!   الطابور أثناء تنفيذها ثم تُزال بعده كما في الأصل
//!   (`std::move(queue_.front()).Run(); queue_.pop();`) —
//!   فـ`empty()` أثناء تنفيذ آخر مهمة `false`، وإضافة مهمة
//!   من داخل مهمة جارية تصطدم بنفس `CHECK`.
//! - تفريغ ثانٍ لا يفعل شيئًا (الطابور فارغ و`should_queue`
//!   أصلًا `false`) كما في الأصل.
//! - مهام لم تُفرَّغ تُسقَط مع الطابور دون تنفيذ، كما مدمّر
//!   الأصل الافتراضي.
//!
//! ## حدود الربط
//! - `base::OnceClosure` (Chromium) مقابلها هنا
//!   `Box<dyn FnOnce()>`؛ و`base::queue` مقابلها `VecDeque`.
//!   لا خيوط ولا جدولة هنا: التنفيذ متزامن على مستدعي
//!   التفريغ كما في الأصل.

use std::collections::VecDeque;

/// مقابل `brave_ads::OnceClosureTaskQueue`. غير قابل للنسخ
/// كما حذف النسخ في الأصل (لا `Clone` هنا).
pub struct OnceClosureTaskQueue {
    should_queue: bool,
    // الخانة `Option` حتى تبقى المهمة الجارية محسوبة في
    // الطابور أثناء تنفيذها كما في الأصل (انظر رأس الوحدة).
    queue: VecDeque<Option<Box<dyn FnOnce()>>>,
}

impl OnceClosureTaskQueue {
    pub fn new() -> Self {
        Self {
            should_queue: true,
            queue: VecDeque::new(),
        }
    }

    /// مقابل `Add`: يضيف مهمة لنهاية الطابور.
    ///
    /// # Panics
    /// يوقف فورًا إن كان الطابور قد أُوقف، كما
    /// `CHECK(should_queue_)` في الأصل.
    pub fn add(&mut self, closure: impl FnOnce() + 'static) {
        assert!(self.should_queue, "CHECK failed: should_queue_");
        self.queue.push_back(Some(Box::new(closure)));
    }

    /// مقابل `FlushAndStopQueueing`: يوقف قبول مهام جديدة
    /// أولًا، ثم ينفذ المتراكمة بترتيب إضافتها.
    pub fn flush_and_stop_queueing(&mut self) {
        self.should_queue = false;

        while let Some(slot) = self.queue.front_mut() {
            // أخذ المهمة من خانتها مع بقاء الخانة في الطابور
            // أثناء التنفيذ، ثم إزالتها بعده — مرآة
            // `Run()` ثم `pop()` في الأصل. خانة فارغة لا
            // تظهر إلا إن أوقفت مهمةٌ التنفيذَ بـpanic (في
            // بناء الإنتاج panic=abort كما CHECK الأصل، وفي
            // الاختبارات unwind): تُزال ويُستكمل الباقي عند
            // تفريغ لاحق بدل التعليق.
            let Some(task) = slot.take() else {
                self.queue.pop_front();
                continue;
            };
            task();
            self.queue.pop_front();
        }
    }

    /// مقابل `should_queue()`.
    pub fn should_queue(&self) -> bool {
        self.should_queue
    }

    /// مقابل `empty()`.
    pub fn empty(&self) -> bool {
        self.queue.is_empty()
    }
}

impl Default for OnceClosureTaskQueue {
    /// الافتراضي هو الباني الافتراضي في الأصل نفسه:
    /// `should_queue` تبدأ `true` والطابور فارغ.
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    // مرآة `BraveAdsOnceClosureTaskQueueTest.Add`: المهمة لا
    // تُنفَّذ عند الإضافة، والطابور غير فارغ وما زال يقبل.
    #[test]
    fn add_does_not_run_task() {
        let mut task_queue = OnceClosureTaskQueue::new();
        let ran = Rc::new(Cell::new(false));
        let ran_in_task = Rc::clone(&ran);
        task_queue.add(move || ran_in_task.set(true));

        assert!(!ran.get());
        assert!(!task_queue.empty());
        assert!(task_queue.should_queue());
    }

    // مرآة `AddAndFlush`: التفريغ ينفذ المهمة ويفرغ الطابور
    // ويوقف القبول.
    #[test]
    fn add_and_flush_runs_task_and_stops_queueing() {
        let mut task_queue = OnceClosureTaskQueue::new();
        let runs = Rc::new(Cell::new(0));
        let runs_in_task = Rc::clone(&runs);
        task_queue.add(move || runs_in_task.set(runs_in_task.get() + 1));

        task_queue.flush_and_stop_queueing();
        assert_eq!(runs.get(), 1);
        assert!(task_queue.empty());
        assert!(!task_queue.should_queue());
    }

    #[test]
    fn flush_runs_in_fifo_order_and_second_flush_is_noop() {
        let mut task_queue = OnceClosureTaskQueue::new();
        let order = Rc::new(RefCell::new(Vec::new()));
        for n in [1, 2, 3] {
            let order = Rc::clone(&order);
            task_queue.add(move || order.borrow_mut().push(n));
        }

        task_queue.flush_and_stop_queueing();
        task_queue.flush_and_stop_queueing();
        assert_eq!(*order.borrow(), [1, 2, 3]);
        assert!(task_queue.empty());
    }

    #[test]
    fn flush_empty_queue_stops_queueing() {
        let mut task_queue = OnceClosureTaskQueue::new();
        task_queue.flush_and_stop_queueing();
        assert!(task_queue.empty());
        assert!(!task_queue.should_queue());
    }

    #[test]
    #[should_panic(expected = "CHECK failed: should_queue_")]
    fn add_after_flush_hits_check() {
        let mut task_queue = OnceClosureTaskQueue::new();
        task_queue.flush_and_stop_queueing();
        task_queue.add(|| {});
    }

    #[test]
    fn panicking_task_stops_flush_but_rest_can_still_run() {
        // في بناء الإنتاج panic=abort فلا استئناف أصلًا كما
        // CHECK في الأصل؛ هذا يثبّت سلوك unwind في الاختبارات
        // فقط: القبول أُوقف قبل التنفيذ، والمهمة الموقِفة
        // استُهلكت، والباقي لا يضيع ولا يعلّق الطابور.
        let mut task_queue = OnceClosureTaskQueue::new();
        task_queue.add(|| panic!("task failed"));
        let ran = Rc::new(Cell::new(false));
        let ran_in_task = Rc::clone(&ran);
        task_queue.add(move || ran_in_task.set(true));

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            task_queue.flush_and_stop_queueing();
        }));
        assert!(result.is_err());
        assert!(!task_queue.should_queue());
        assert!(!ran.get());

        task_queue.flush_and_stop_queueing();
        assert!(ran.get());
        assert!(task_queue.empty());
    }

    #[test]
    fn unflushed_tasks_are_dropped_without_running() {
        let ran = Rc::new(Cell::new(false));
        {
            let mut task_queue = OnceClosureTaskQueue::new();
            let ran_in_task = Rc::clone(&ran);
            task_queue.add(move || ran_in_task.set(true));
        }
        assert!(!ran.get());
    }
}
