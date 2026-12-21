// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! `components/ntp_background_images/browser/sponsored_content/
//! new_tab_takeover/new_tab_takeover_infobar_util.{h,cc}` و
//! `new_tab_takeover_disclosure_tooltip_util.{h,cc}` — ترجمة
//! حرفية إلى Rust من brave-core 1.104.1، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (MPL 2.0)، وفق
//! SPEC-AR.md بنود 13–17. قرارا إظهار شريط إفصاح المحتوى
//! المموّل وتلميحه وعدّاد مرات العرض المتبقية، بفروع الأصل،
//! واختبارات تعكس ملفي `*_unittest.cc` المرافقين.
//!
//! حدود الربط (عيوب مطابقة صريحة):
//! - `PrefService` ليست في اللقطة؛ [`NewTabTakeoverDisclosurePrefs`]
//!   قيمتا الـprefين المستعملتين في الذاكرة، والقراءة/الكتابة
//!   الفعلية عند حدّ الربط. `CHECK(prefs)` على مؤشر فارغ لا
//!   مقابل له مع مرجع Rust.
//! - عيب في الأصل محفوظ حرفيًا ببند 19: وحدة التلميح تقرأ
//!   وتكتب عدّاد الـinfobar نفسه
//!   (`kNewTabTakeoverInfobarRemainingDisplayCount`) لا عدّاد
//!   الإفصاح (`kNewTabTakeoverDisclosureTooltipRemainingDisplay
//!   Count` وعتبته في [`crate::ntp_common`])، واختبارات الأصل
//!   نفسها تثبّت ذلك؛ فالوحدتان تتقاسمان عدّادًا واحدًا هنا كما
//!   هناك، وإصلاحه قرار منتج لا ترجمة.
//! - اسم `brave_rewards::prefs::kEnabled` من
//!   `components/brave_rewards/core/pref_names.h:27` في اللقطة،
//!   وهو اسم pref محلي لا وجهة شبكة.
//! - تسجيل العدّاد وافتراضيه (العتبة 5) في [`crate::ntp_common`]
//!   أصلًا؛ هنا القرار والتنقيص والكتم فقط.

use crate::ntp_common::prefs as ntp_prefs;

/// `brave_rewards::prefs::kEnabled`
/// (`components/brave_rewards/core/pref_names.h:27`).
pub const REWARDS_ENABLED_PREF: &str = "brave.rewards.enabled";

/// `prefs::kNewTabTakeoverInfobarRemainingDisplayCount`
/// (`common/pref_names.h`)، عبر [`crate::ntp_common`].
pub const INFOBAR_REMAINING_DISPLAY_COUNT_PREF: &str =
    ntp_prefs::NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT;

/// قيمتا الـprefين اللتين تقرأهما الوحدتان وتكتبانهما.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NewTabTakeoverDisclosurePrefs {
    /// `brave_rewards::prefs::kEnabled`.
    pub rewards_enabled: bool,
    /// `prefs::kNewTabTakeoverInfobarRemainingDisplayCount`.
    pub infobar_remaining_display_count: i32,
}

impl NewTabTakeoverDisclosurePrefs {
    /// `ShouldDisplayNewTabTakeoverInfobar` (`infobar_util.cc`):
    /// Rewards مفعّلة = لا إظهار، وإلا العدّاد المتبقي > 0.
    pub fn should_display_infobar(&self) -> bool {
        if self.rewards_enabled {
            return false;
        }
        self.infobar_remaining_display_count > 0
    }

    /// `RecordNewTabTakeoverInfobarWasDisplayed`: تنقيص واحد
    /// بلا فحص حدّ (قد يهبط تحت الصفر كما الأصل).
    pub fn record_infobar_was_displayed(&mut self) {
        self.infobar_remaining_display_count -= 1;
    }

    /// `SuppressNewTabTakeoverInfobar`: العدّاد إلى صفر.
    pub fn suppress_infobar(&mut self) {
        self.infobar_remaining_display_count = 0;
    }

    /// `ShouldAutoDisplayNewTabTakeoverDisclosureTooltip`
    /// (`disclosure_tooltip_util.cc`): نفس فحص الـinfobar
    /// ونفس عدّاده حرفيًا (عيب الأصل في رأس الوحدة).
    pub fn should_auto_display_disclosure_tooltip(&self) -> bool {
        if self.rewards_enabled {
            return false;
        }
        self.infobar_remaining_display_count > 0
    }

    /// `RecordNewTabTakeoverDisclosureTooltipWasDisplayed`:
    /// `CHECK_GT(count, 0)` قبل التنقيص، فالاستدعاء بعد نفاد
    /// العدّاد إيقاف موثق لا تنقيص صامت.
    pub fn record_disclosure_tooltip_was_displayed(&mut self) {
        assert!(
            self.infobar_remaining_display_count > 0,
            "new_tab_takeover_disclosure: CHECK_GT(count, 0) في \
             RecordNewTabTakeoverDisclosureTooltipWasDisplayed"
        );
        self.infobar_remaining_display_count -= 1;
    }

    /// `SuppressNewTabTakeoverDisclosureTooltip`: العدّاد إلى صفر.
    pub fn suppress_disclosure_tooltip(&mut self) {
        self.infobar_remaining_display_count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ntp_common::NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD;

    fn make_prefs(rewards_enabled: bool, count: i32) -> NewTabTakeoverDisclosurePrefs {
        NewTabTakeoverDisclosurePrefs {
            rewards_enabled,
            infobar_remaining_display_count: count,
        }
    }

    #[test]
    fn pref_names_are_the_original_keys() {
        assert_eq!(REWARDS_ENABLED_PREF, "brave.rewards.enabled");
        assert_eq!(
            INFOBAR_REMAINING_DISPLAY_COUNT_PREF,
            "brave.new_tab_page.new_tab_takeover_infobar_remaining_display_count"
        );
        assert_eq!(
            NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD,
            5
        );
    }

    // حلقة العتبة في اختباري الأصل: إظهار وتنقيص حتى النفاد.
    #[test]
    fn infobar_displays_until_threshold_count_exhausted() {
        let mut prefs = make_prefs(
            false,
            NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD,
        );
        for remaining in (1..=NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD).rev() {
            assert_eq!(prefs.infobar_remaining_display_count, remaining);
            assert!(prefs.should_display_infobar());
            prefs.record_infobar_was_displayed();
        }
        assert_eq!(prefs.infobar_remaining_display_count, 0);
        assert!(!prefs.should_display_infobar());
    }

    #[test]
    fn rewards_enabled_suppresses_both_decisions() {
        let prefs = make_prefs(
            true,
            NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD,
        );
        assert!(!prefs.should_display_infobar());
        assert!(!prefs.should_auto_display_disclosure_tooltip());
    }

    #[test]
    fn suppress_zeroes_count_for_both() {
        let mut prefs = make_prefs(false, 3);
        prefs.suppress_infobar();
        assert_eq!(prefs.infobar_remaining_display_count, 0);
        assert!(!prefs.should_display_infobar());

        let mut prefs = make_prefs(false, 3);
        prefs.suppress_disclosure_tooltip();
        assert_eq!(prefs.infobar_remaining_display_count, 0);
        assert!(!prefs.should_auto_display_disclosure_tooltip());
    }

    #[test]
    fn tooltip_shares_infobar_counter_like_original() {
        // عيب الأصل المثبّت باختباراته: التلميح يستهلك عدّاد
        // الـinfobar، فتسجيل أحدهما ينقص رصيد الآخر.
        let mut prefs = make_prefs(
            false,
            NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD,
        );
        assert!(prefs.should_auto_display_disclosure_tooltip());
        prefs.record_disclosure_tooltip_was_displayed();
        assert_eq!(
            prefs.infobar_remaining_display_count,
            NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD - 1
        );
        prefs.record_infobar_was_displayed();
        assert_eq!(
            prefs.infobar_remaining_display_count,
            NEW_TAB_TAKEOVER_INFOBAR_REMAINING_DISPLAY_COUNT_THRESHOLD - 2
        );
    }

    #[test]
    fn infobar_record_below_zero_is_unchecked_like_original() {
        let mut prefs = make_prefs(false, 0);
        prefs.record_infobar_was_displayed();
        assert_eq!(prefs.infobar_remaining_display_count, -1);
        assert!(!prefs.should_display_infobar());
    }

    #[test]
    #[should_panic(expected = "CHECK_GT")]
    fn tooltip_record_at_zero_panics_like_check_gt() {
        let mut prefs = make_prefs(false, 0);
        prefs.record_disclosure_tooltip_was_displayed();
    }
}
