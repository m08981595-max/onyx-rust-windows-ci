// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أدوات متصفح المساعد — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/ai_chat/core/browser/utils.h`
//! - `components/ai_chat/core/browser/utils.cc`
//! - نصوص الأسئلة من
//!   `components/resources/ai_chat_prompts.grdp`
//!   (`translateable="false"`، حرفية كما هي).
//!
//! ## حدود الربط واستبعادات صريحة
//! - `IsBraveSearchSERP` (مضيف بحث Brave) و
//!   `GetEndpointUrl` (نطاق خدمة Brave) و
//!   `GetBraveHeaders` (مفتاح خدمات Brave وكعكة SKU)
//!   وجهات/مفاتيح Brave فلا تُنسخ إطلاقًا (SPEC
//!   بند 25)؛ مقابلاتها عند قيام خدمتنا الخاصة،
//!   وبوابتها في البروفايل NeedsOwnService. اختبار
//!   الأصل الوحيد لهذه الوحدة
//!   (`utils_unittest.cc:IsBraveSearchSERP`) يختبر
//!   المستبعد نفسه فلا يُعكس.
//! - أسماء أدوات البحث الخادمية في
//!   [`is_brave_search_tool`] معرّفات بروتوكول من
//!   `ai_chat.mojom` لا وجهات؛ لا أداة تُستدعى هنا.
//! - `PrefService` حدّ [`AiChatPrefsBoundary`]،
//!   و`GetOCRText` حدّ مضيف (نص صورة) غير مترجم هنا.
//! - `CHECK(iter != map.end())` في
//!   `GetActionTypeQuestion` إيقاف فوري كما الأصل.

use crate::browser_types::{ActionType, PremiumStatus};
use crate::common::{is_ai_chat_enabled, AiChatFeatures};
use crate::pref_names;

/// حد prefs عند المضيف لما يقرأه هذا المنطق.
pub trait AiChatPrefsBoundary {
    /// `prefs->IsManagedPreference(kEnabledByPolicy)`.
    fn is_enabled_by_policy_managed(&self) -> bool;
    /// `prefs->GetBoolean(kEnabledByPolicy)`.
    fn enabled_by_policy(&self) -> bool;
    /// `prefs->GetTime(kLastAcceptedDisclaimer)`
    /// بثواني Unix؛ `None` هو الوقت الفارغ في الأصل.
    fn last_accepted_disclaimer_unix_secs(&self) -> Option<i64>;
    /// `prefs->SetTime(kLastAcceptedDisclaimer, now)`.
    fn set_last_accepted_disclaimer_unix_secs(&mut self, now_unix_secs: i64);
    /// `prefs->ClearPref(kLastAcceptedDisclaimer)`.
    fn clear_last_accepted_disclaimer(&mut self);
}

fn is_disabled_by_policy(prefs: &dyn AiChatPrefsBoundary) -> bool {
    prefs.is_enabled_by_policy_managed() && !prefs.enabled_by_policy()
}

/// Check both policy and feature flag to determine if
/// AI Chat is enabled.
pub fn is_ai_chat_enabled_with_policy(
    features: AiChatFeatures,
    prefs: &dyn AiChatPrefsBoundary,
) -> bool {
    is_ai_chat_enabled(features) && !is_disabled_by_policy(prefs)
}

pub fn has_user_opted_in(prefs: &dyn AiChatPrefsBoundary) -> bool {
    prefs.last_accepted_disclaimer_unix_secs().is_some()
}

/// `now_unix_secs` هو `base::Time::Now()` عند المضيف.
pub fn set_user_opted_in(prefs: &mut dyn AiChatPrefsBoundary, opted_in: bool, now_unix_secs: i64) {
    if opted_in {
        prefs.set_last_accepted_disclaimer_unix_secs(now_unix_secs);
    } else {
        prefs.clear_last_accepted_disclaimer();
    }
}

/// أسماء أدوات البحث الخادمية من `ai_chat.mojom`.
pub const K_BRAVE_NEWS_SEARCH_TOOL_NAME: &str = "brave_news_search";
pub const K_BRAVE_WEB_SEARCH_TOOL_NAME: &str = "brave_web_search";
pub const K_BRAVE_FAQS_SEARCH_TOOL_NAME: &str = "brave_faqs_search";

/// Check if tool_name is a Brave server-side search tool
pub fn is_brave_search_tool(tool_name: &str) -> bool {
    tool_name == K_BRAVE_WEB_SEARCH_TOOL_NAME
        || tool_name == K_BRAVE_NEWS_SEARCH_TOOL_NAME
        || tool_name == K_BRAVE_FAQS_SEARCH_TOOL_NAME
}

pub fn is_premium_status(status: PremiumStatus) -> bool {
    status == PremiumStatus::Active || status == PremiumStatus::ActiveDisconnected
}

/// خريطة `GetActionTypeQuestionMap` بنصوص
/// `ai_chat_prompts.grdp` حرفيًا وترتيب الأصل.
const K_ACTION_TYPE_QUESTION_MAP: [(ActionType, &str); 16] = [
    (
        ActionType::SummarizePage,
        "Provide a concise list of up to 6 bullets on the most important points of the page.",
    ),
    (
        ActionType::SummarizeVideo,
        "Provide a concise list of up to 6 bullets of the most important points of the video.",
    ),
    (
        ActionType::SummarizeSelectedText,
        "Generate a summary of the excerpt.",
    ),
    (
        ActionType::Explain,
        "Explain the excerpt in simple terms. Expand on concepts that might not be familiar to the user.",
    ),
    (
        ActionType::Paraphrase,
        "Rewrite the excerpt by paraphrasing. Include only the rewritten version in your response.",
    ),
    (
        ActionType::CreateTagline,
        "Use the excerpt to generate a tagline.",
    ),
    (
        ActionType::CreateSocialMediaCommentShort,
        "Use the excerpt to generate a post that could be used on social platforms like Twitter.",
    ),
    (
        ActionType::CreateSocialMediaCommentLong,
        "Use the excerpt to generate a post that could be used on social platforms like Reddit.",
    ),
    (
        ActionType::Improve,
        "Improve the language of the excerpt. Include only the rewritten version in your response.",
    ),
    (
        ActionType::Professionalize,
        "Rewrite the excerpt in a professional tone. Include only the rewritten version in your response.",
    ),
    (
        ActionType::PersuasiveTone,
        "Rewrite the excerpt in a persuasive tone. Include only the rewritten version in your response.",
    ),
    (
        ActionType::Casualize,
        "Rewrite the excerpt in a casual tone. Include only the rewritten version in your response.",
    ),
    (
        ActionType::FunnyTone,
        "Rewrite the excerpt in a funny tone. Include only the rewritten version in your response.",
    ),
    (
        ActionType::Academicize,
        "Rewrite the excerpt in an academic tone. Include only the rewritten version in your response.",
    ),
    (
        ActionType::Shorten,
        "Generate a shortened version of the excerpt in paragraph format by removing unnecessary details and refining the language for brevity. Include only the rewritten version in your response.",
    ),
    (
        ActionType::Expand,
        "Generate a lengthened version of the excerpt in paragraph format by expanding on the details provided and adding more descriptive information where applicable. Include only the rewritten version in your response.",
    ),
];

pub fn get_action_type_question(action_type: ActionType) -> &'static str {
    K_ACTION_TYPE_QUESTION_MAP
        .iter()
        .find(|(entry, _)| *entry == action_type)
        .map(|(_, question)| *question)
        .expect("CHECK(iter != map.end())")
}

/// قلب `BindParseRewriteReceivedData`: حدث إكمال
/// باقتراح غير فارغ يمر للرد، وغيره يُتجاهل.
/// `is_completion_event` و`completion` من حدث المحرك
/// عند المضيف.
pub fn parse_rewrite_received_data(is_completion_event: bool, completion: &str) -> Option<String> {
    if !is_completion_event {
        return None;
    }
    if completion.is_empty() {
        return None;
    }
    Some(completion.to_string())
}

/// اسما pref اللذان يقرأهما هذا المنطق، من
/// [`crate::pref_names`] المترجم أصلًا.
pub const ENABLED_BY_POLICY_PREF: &str = pref_names::ENABLED_BY_POLICY;
pub const LAST_ACCEPTED_DISCLAIMER_PREF: &str = pref_names::LAST_ACCEPTED_DISCLAIMER;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::Platform;

    #[derive(Default)]
    struct FakePrefs {
        managed: bool,
        enabled_by_policy: bool,
        disclaimer: Option<i64>,
    }

    impl AiChatPrefsBoundary for FakePrefs {
        fn is_enabled_by_policy_managed(&self) -> bool {
            self.managed
        }
        fn enabled_by_policy(&self) -> bool {
            self.enabled_by_policy
        }
        fn last_accepted_disclaimer_unix_secs(&self) -> Option<i64> {
            self.disclaimer
        }
        fn set_last_accepted_disclaimer_unix_secs(&mut self, now_unix_secs: i64) {
            self.disclaimer = Some(now_unix_secs);
        }
        fn clear_last_accepted_disclaimer(&mut self) {
            self.disclaimer = None;
        }
    }

    fn features(ai_chat: bool) -> AiChatFeatures {
        let mut features = AiChatFeatures::defaults(Platform::Other, false);
        features.ai_chat = ai_chat;
        features
    }

    #[test]
    fn enabled_requires_feature_and_policy() {
        let prefs = FakePrefs::default();
        assert!(is_ai_chat_enabled_with_policy(features(true), &prefs));
        assert!(!is_ai_chat_enabled_with_policy(features(false), &prefs));

        // سياسة مدارة مطفأة تحسم ولو الـfeature مفعّل.
        let prefs = FakePrefs {
            managed: true,
            enabled_by_policy: false,
            disclaimer: None,
        };
        assert!(!is_ai_chat_enabled_with_policy(features(true), &prefs));
        // سياسة مدارة مفعّلة لا تعطل.
        let prefs = FakePrefs {
            managed: true,
            enabled_by_policy: true,
            disclaimer: None,
        };
        assert!(is_ai_chat_enabled_with_policy(features(true), &prefs));
    }

    #[test]
    fn opt_in_round_trip() {
        let mut prefs = FakePrefs::default();
        assert!(!has_user_opted_in(&prefs));
        set_user_opted_in(&mut prefs, true, 1_767_225_600);
        assert!(has_user_opted_in(&prefs));
        set_user_opted_in(&mut prefs, false, 1_767_225_600);
        assert!(!has_user_opted_in(&prefs));
    }

    #[test]
    fn premium_and_search_tool_decisions() {
        assert!(is_premium_status(PremiumStatus::Active));
        assert!(is_premium_status(PremiumStatus::ActiveDisconnected));
        assert!(!is_premium_status(PremiumStatus::Inactive));
        assert!(!is_premium_status(PremiumStatus::Unknown));

        assert!(is_brave_search_tool("brave_web_search"));
        assert!(is_brave_search_tool("brave_news_search"));
        assert!(is_brave_search_tool("brave_faqs_search"));
        assert!(!is_brave_search_tool("deep_research"));
    }

    #[test]
    fn action_type_questions_match_grdp() {
        assert_eq!(
            get_action_type_question(ActionType::SummarizePage),
            "Provide a concise list of up to 6 bullets on the most important points of the page."
        );
        assert_eq!(
            get_action_type_question(ActionType::Expand),
            "Generate a lengthened version of the excerpt in paragraph format by expanding on the details provided and adding more descriptive information where applicable. Include only the rewritten version in your response."
        );
        assert_eq!(K_ACTION_TYPE_QUESTION_MAP.len(), 16);
    }

    #[test]
    #[should_panic(expected = "CHECK(iter != map.end())")]
    fn unknown_action_type_question_checks() {
        get_action_type_question(ActionType::Query);
    }

    #[test]
    fn rewrite_data_filtering() {
        assert_eq!(parse_rewrite_received_data(false, "text"), None);
        assert_eq!(parse_rewrite_received_data(true, ""), None);
        assert_eq!(
            parse_rewrite_received_data(true, "rewritten"),
            Some("rewritten".to_string())
        );
    }
}
