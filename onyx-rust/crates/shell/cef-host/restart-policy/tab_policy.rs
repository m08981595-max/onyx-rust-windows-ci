//! ONYX RUST — نواة سياسة إدارة التبويبات (شريحة أولى، 2026-12-26)
//!
//! التعريف الملزم: واجهة Chromium الطبيعية كما هي؛ Rust يدير التبويبات
//! والموارد فقط عشان الخفة. الملف ده نواة سياسة نقية (pure policy):
//! بياخد حالة التبويب وحالة ذاكرة النظام ويرجع قرارًا واحدًا من ثلاثة:
//! `Keep` (سيبه شغال) / `Freeze` (جمّده: أوقف مهامه وخلي صفحته في الذاكرة)
//! / `Discard` (فرّغه: اقتل عملية العرض وخلي التبويب في الشريط يعيد التحميل
//! عند الرجوع له) — وهي نفس آليات Chromium الأصلية (Memory Saver /
//! page lifecycle)، والفرق في السياسة: أجرأ من Chrome تحت ضغط الذاكرة،
//! وأهدى لما الذاكرة مرتاحة، مع حماية مطلقة للشغال.
//!
//! حدود الإثبات: دي نواة مختبرة لوحدها. لسه مش موصولة بأي متصفح،
//! ومفيش رقم خفة لحد ما تتقاس ضد Chrome بنفس الظروف.
//!
//! بلا أي dependencies. الاختبار: `rustc --test tab_policy.rs`

/// قرار السياسة لتبويب واحد.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// سيب التبويب شغال زي ما هو.
    Keep,
    /// جمّد الصفحة: مهامها ومؤقتاتها تقف، لكنها تفضل في الذاكرة
    /// وترجع فورًا عند الرجوع لها.
    Freeze,
    /// فرّغ الصفحة من الذاكرة: التبويب يفضل في الشريط بعنوانه وأيقونته،
    /// ويعيد التحميل عند الرجوع له.
    Discard,
}

/// حالة تبويب واحد وقت اتخاذ القرار.
#[derive(Debug, Clone, Copy)]
pub struct TabState {
    /// التبويب ظاهر على الشاشة دلوقتي.
    pub visible: bool,
    /// التبويب هو النشط في نافذته.
    pub active: bool,
    /// تبويب مثبت (pinned).
    pub pinned: bool,
    /// صوت شغال منه دلوقتي.
    pub audible: bool,
    /// فيه فورم/كتابة غير محفوظة.
    pub unsaved_form: bool,
    /// فيه تنزيل شغال مرتبط بالتبويب.
    pub download_active: bool,
    /// ثواني الخمول = من آخر وصول/ظهور للتبويب لحد دلوقتي.
    pub idle_secs: u64,
    /// عدد مرات رجوع المستخدم للتبويب ده قبل كده (إشارة أهمية).
    pub revisit_count: u32,
}

impl TabState {
    /// تبويب خلفي عادي خامل، كنقطة بداية للاختبارات والاستدعاءات.
    pub fn background_idle(idle_secs: u64) -> Self {
        TabState {
            visible: false,
            active: false,
            pinned: false,
            audible: false,
            unsaved_form: false,
            download_active: false,
            idle_secs,
            revisit_count: 0,
        }
    }

    /// شغال فعلًا ولا يجوز لمسه: ظاهر/نشط، صوت، كتابة غير محفوظة، تنزيل.
    fn is_working(&self) -> bool {
        self.visible
            || self.active
            || self.audible
            || self.unsaved_form
            || self.download_active
    }
}

/// حالة ذاكرة النظام وقت اتخاذ القرار.
#[derive(Debug, Clone, Copy)]
pub struct SystemState {
    /// نسبة استخدام ذاكرة النظام (0..=100).
    pub memory_used_percent: u8,
}

/// عتبات الخمول (ثواني) قبل التجميد وقبل التفريغ، حسب ضغط الذاكرة.
///
/// - مرتاحة (<60%): أهدى من Chrome — تجميد بعد نص ساعة، تفريغ بعد ساعتين.
/// - متوسطة (60..75%): تجميد بعد 10 دقايق، تفريغ بعد 45 دقيقة.
/// - عالية (75..90%): أجرأ من Chrome — تجميد بعد 3 دقايق، تفريغ بعد 10 دقايق.
/// - حرجة (>=90%): تجميد بعد دقيقة، تفريغ بعد 3 دقايق خمول.
fn thresholds(memory_used_percent: u8) -> (u64, u64) {
    match memory_used_percent {
        0..=59 => (30 * 60, 2 * 60 * 60),
        60..=74 => (10 * 60, 45 * 60),
        75..=89 => (3 * 60, 10 * 60),
        _ => (60, 3 * 60),
    }
}

/// مضاعف حماية للتبويبات اللي المستخدم بيرجع لها كتير:
/// كل ما الرجوع أكتر، العتبات تطول فالتبويب يفضل جاهز.
fn revisit_multiplier(revisit_count: u32) -> u64 {
    match revisit_count {
        0..=4 => 1,
        5..=9 => 2,
        _ => 3,
    }
}

/// قرار السياسة لتبويب واحد.
///
/// القواعد بالترتيب:
/// 1. الشغال (ظاهر/نشط/صوت/فورم/تنزيل) = `Keep` دايمًا، مهما كان الضغط.
/// 2. المثبت لا يُفرَّغ أبدًا؛ أقصاه `Freeze` عند ضغط عالٍ وخمول طويل.
/// 3. غير كده: القرار يتدرج مع الخمول مقابل عتبات ضغط الذاكرة،
///    والعتبات تطول للتبويبات كثيرة الرجوع.
pub fn decide(tab: &TabState, system: &SystemState) -> Decision {
    if tab.is_working() {
        return Decision::Keep;
    }

    let (freeze_after, discard_after) = thresholds(system.memory_used_percent);
    let mult = revisit_multiplier(tab.revisit_count);
    let freeze_after = freeze_after * mult;
    let discard_after = discard_after * mult;

    if tab.idle_secs >= discard_after {
        if tab.pinned {
            // المثبت محمي من التفريغ؛ التجميد أقصى إجراء ضده.
            Decision::Freeze
        } else {
            Decision::Discard
        }
    } else if tab.idle_secs >= freeze_after {
        Decision::Freeze
    } else {
        Decision::Keep
    }
}

/// قرارات دفعة تبويبات مرة واحدة، بنفس ترتيب الإدخال.
pub fn decide_all(tabs: &[TabState], system: &SystemState) -> Vec<Decision> {
    tabs.iter().map(|t| decide(t, system)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sys(memory_used_percent: u8) -> SystemState {
        SystemState {
            memory_used_percent,
        }
    }

    // ---------- حماية الشغال: لا يُلمس أبدًا مهما كان الضغط ----------

    #[test]
    fn visible_tab_never_touched_even_under_critical_pressure() {
        let mut tab = TabState::background_idle(24 * 60 * 60);
        tab.visible = true;
        assert_eq!(decide(&tab, &sys(99)), Decision::Keep);
    }

    #[test]
    fn active_tab_never_touched_even_under_critical_pressure() {
        let mut tab = TabState::background_idle(24 * 60 * 60);
        tab.active = true;
        assert_eq!(decide(&tab, &sys(99)), Decision::Keep);
    }

    #[test]
    fn audible_tab_is_protected() {
        let mut tab = TabState::background_idle(60 * 60);
        tab.audible = true;
        assert_eq!(decide(&tab, &sys(95)), Decision::Keep);
    }

    #[test]
    fn unsaved_form_is_protected() {
        let mut tab = TabState::background_idle(60 * 60);
        tab.unsaved_form = true;
        assert_eq!(decide(&tab, &sys(95)), Decision::Keep);
    }

    #[test]
    fn active_download_is_protected() {
        let mut tab = TabState::background_idle(60 * 60);
        tab.download_active = true;
        assert_eq!(decide(&tab, &sys(95)), Decision::Keep);
    }

    // ---------- حماية المثبت: لا تفريغ أبدًا ----------

    #[test]
    fn pinned_tab_is_never_discarded() {
        let mut tab = TabState::background_idle(24 * 60 * 60);
        tab.pinned = true;
        assert_ne!(decide(&tab, &sys(99)), Decision::Discard);
    }

    #[test]
    fn pinned_tab_at_most_freezes_under_critical_pressure() {
        let mut tab = TabState::background_idle(60 * 60);
        tab.pinned = true;
        assert_eq!(decide(&tab, &sys(95)), Decision::Freeze);
    }

    #[test]
    fn pinned_tab_kept_when_memory_relaxed_and_recent() {
        let mut tab = TabState::background_idle(5 * 60);
        tab.pinned = true;
        assert_eq!(decide(&tab, &sys(40)), Decision::Keep);
    }

    // ---------- التفريغ تحت ضغط عالٍ: أجرأ من Chrome ----------

    #[test]
    fn discards_after_10min_idle_under_high_pressure() {
        let tab = TabState::background_idle(10 * 60);
        assert_eq!(decide(&tab, &sys(80)), Decision::Discard);
    }

    #[test]
    fn discards_after_3min_idle_under_critical_pressure() {
        let tab = TabState::background_idle(3 * 60);
        assert_eq!(decide(&tab, &sys(92)), Decision::Discard);
    }

    #[test]
    fn freezes_before_discarding_under_high_pressure() {
        // 5 دقايق خمول تحت ضغط عالٍ: تجميد، لسه مش تفريغ.
        let tab = TabState::background_idle(5 * 60);
        assert_eq!(decide(&tab, &sys(80)), Decision::Freeze);
    }

    // ---------- الإبقاء لما الذاكرة مرتاحة: أهدى من Chrome ----------

    #[test]
    fn keeps_tab_when_memory_relaxed() {
        // نفس الـ10 دقايق اللي اتفرّغت تحت ضغط عالٍ، تفضل شغالة والذاكرة مرتاحة.
        let tab = TabState::background_idle(10 * 60);
        assert_eq!(decide(&tab, &sys(40)), Decision::Keep);
    }

    #[test]
    fn relaxed_memory_only_freezes_after_half_hour() {
        let tab = TabState::background_idle(31 * 60);
        assert_eq!(decide(&tab, &sys(40)), Decision::Freeze);
    }

    #[test]
    fn relaxed_memory_discards_only_after_two_hours() {
        let just_under = TabState::background_idle(2 * 60 * 60 - 1);
        assert_eq!(decide(&just_under, &sys(40)), Decision::Freeze);
        let at_limit = TabState::background_idle(2 * 60 * 60);
        assert_eq!(decide(&at_limit, &sys(40)), Decision::Discard);
    }

    // ---------- تدرج القرار مع الخمول عند نفس الضغط ----------

    #[test]
    fn decision_graduates_with_idle_time() {
        let pressure = sys(85);
        assert_eq!(
            decide(&TabState::background_idle(60), &pressure),
            Decision::Keep
        );
        assert_eq!(
            decide(&TabState::background_idle(4 * 60), &pressure),
            Decision::Freeze
        );
        assert_eq!(
            decide(&TabState::background_idle(15 * 60), &pressure),
            Decision::Discard
        );
    }

    #[test]
    fn decision_graduates_with_memory_pressure() {
        // نفس الخمول (12 دقيقة)، القرار يشتد مع ضغط الذاكرة.
        let tab = TabState::background_idle(12 * 60);
        assert_eq!(decide(&tab, &sys(40)), Decision::Keep);
        assert_eq!(decide(&tab, &sys(65)), Decision::Freeze);
        assert_eq!(decide(&tab, &sys(80)), Decision::Discard);
    }

    // ---------- الرجوع المتكرر يحمي التبويب ----------

    #[test]
    fn frequently_revisited_tab_survives_longer() {
        // 12 دقيقة خمول تحت ضغط عالٍ: العادي يتفرّغ، كثير الرجوع أقصاه تجميد.
        let mut tab = TabState::background_idle(12 * 60);
        assert_eq!(decide(&tab, &sys(80)), Decision::Discard);
        tab.revisit_count = 10;
        assert_eq!(decide(&tab, &sys(80)), Decision::Freeze);
    }

    #[test]
    fn revisit_protection_is_not_absolute() {
        // حتى كثير الرجوع يتفرّغ لو الخمول طال جدًا تحت ضغط حرج.
        let mut tab = TabState::background_idle(60 * 60);
        tab.revisit_count = 10;
        assert_eq!(decide(&tab, &sys(95)), Decision::Discard);
    }

    // ---------- دفعة تبويبات ----------

    #[test]
    fn decide_all_preserves_order_and_mixes_decisions() {
        let mut visible = TabState::background_idle(0);
        visible.visible = true;
        let tabs = vec![
            visible,
            TabState::background_idle(5 * 60),
            TabState::background_idle(30 * 60),
        ];
        assert_eq!(
            decide_all(&tabs, &sys(80)),
            vec![Decision::Keep, Decision::Freeze, Decision::Discard]
        );
    }
}
