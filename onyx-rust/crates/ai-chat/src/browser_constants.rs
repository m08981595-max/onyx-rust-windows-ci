// Copyright (c) 2023 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! ثوابت متصفح المساعد وقائمة إجراءاته — ترجمة حرفية
//! إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/ai_chat/core/browser/constants.h`
//! - `components/ai_chat/core/browser/constants.cc`
//!   (`GetActionMenuList`؛ `GetLocalizedStrings` معلنة
//!   في الترويسة ومعرّفة خارج هذين الملفين فليست هنا)
//!
//! ## حدود الربط واستبعادات صريحة
//! - روابط دعم/حساب Brave في الترويسة
//!   (`kLeoModelSupportUrl` و`kLeoGoPremiumUrl` و
//!   `kTabOrganizationLearnMoreUrl` و
//!   `kLeoRefreshPremiumSessionUrl` و
//!   `kLeoStorageSupportUrl` و
//!   `kLeoBraveSearchSupportUrl`) وجهات Brave فلا
//!   تُنسخ (SPEC بند 25)؛ مقابلاتنا عند قيام خدمة
//!   دعم/حساب خاصة بنا. كذلك
//!   `kBraveNearVerifiedHeader` اسم ترويسة خادم Brave
//!   فلا يُنسخ. و`kBraveAIChatCustomizationSubPage`
//!   مسار صفحة Leo الداخلية بهوية الأصل، يقابله مسار
//!   صفحتنا عند ربط الواجهة لا ثابت منسوخ هنا.
//! - نصوص القائمة `l10n_util::GetStringUTF8` حدّ
//!   مضيف: تصل في [`ActionMenuStrings`] بمعرّفاتها
//!   الأصلية، وبنية القائمة وترتيبها ودمج
//!   `subheading / label` كما الأصل حرفيًا.

use crate::browser_types::{
    ActionDetails, ActionEntry, ActionGroup, ActionType, ConversationCapability,
    ConversationCapabilitySet,
};

// The most a streamed Leo or BYOM response may be. At
// about 200 bytes per streamed token, this is well
// above any model's output limit.
pub const K_MAX_STREAMED_RESPONSE_BYTES: usize = 64 * 1024 * 1024;

/// Serialized into the `brave_capability` request
/// field عند خدمتنا المقابلة. Any capability a
/// conversation can enable needs an entry, or
/// CreateJSONRequestBody CHECKs.
pub const K_CAPABILITY_STRING_MAP: [(ConversationCapability, &str); 4] = [
    (ConversationCapability::ContentAgent, "content_agent"),
    (ConversationCapability::DeepResearch, "deep_research"),
    (ConversationCapability::MathMl, "math_ml"),
    (ConversationCapability::Workspaces, "workspaces"),
];

/// Hints about how the server should handle a request.
pub const K_SERVER_HINT_CAPABILITIES: [ConversationCapability; 2] = [
    ConversationCapability::MathMl,
    ConversationCapability::Workspaces,
];

/// مجموعة تلميحات الخادم كما `kServerHintCapabilities`.
pub fn server_hint_capabilities() -> ConversationCapabilitySet {
    K_SERVER_HINT_CAPABILITIES.into_iter().collect()
}

/// سلسلة قدرة كما خريطة الأصل؛ `None` لقدرة بلا
/// مدخل (الأصل `CHECK` عند بناء جسم الطلب).
pub fn capability_string(capability: ConversationCapability) -> Option<&'static str> {
    K_CAPABILITY_STRING_MAP
        .iter()
        .find(|(entry, _)| *entry == capability)
        .map(|(_, value)| *value)
}

// Upon registering a custom model, users have the
// ability to explicitly provide a context size (in
// tokens). When present, we'll use this value to
// determine the max associated content length (in
// chars). We will assume 4 chars per token. When no
// context size has been provided, we will default to a
// conservative 4k tokens based on common models like
// Phi 3 Mini and Llama 2 (both have 4k token context
// limits).
pub const K_DEFAULT_CHARS_PER_TOKEN: usize = 4;
pub const K_MAX_CONTENT_LENGTH_THRESHOLD: f32 = 0.6;
pub const K_RESERVED_TOKENS_FOR_PROMPT: usize = 300;
pub const K_RESERVED_TOKENS_FOR_MAX_NEW_TOKENS: usize = 400;

// Maximum characters per content for title generation
// to avoid overly long context.
pub const K_MAX_CONTEXT_CHARS_FOR_TITLE_GENERATION: u32 = 1200;
pub const K_MAX_TITLE_LENGTH: u32 = 100;

// Tab organization constants
// Maximum number of tabs to process in a single chunk
// for tab organization operations (GetSuggestedTopics,
// GetFocusTabs).
pub const K_TAB_LIST_CHUNK_SIZE: usize = 75;

// Page excerpts sent alongside each tab so the model
// can infer a topic from content rather than the title
// alone. Small because a request carries up to
// `kTabListChunkSize` tabs.
pub const K_MAX_PASSAGES_PER_TAB: usize = 2;
pub const K_MAX_PASSAGE_BYTES: usize = 256;
// Bounds the page excerpts one tab list carries when it
// isn't sent in chunks, at what a single
// `kTabListChunkSize` chunk can carry.
pub const K_MAX_PASSAGE_BYTES_PER_TAB_LIST: usize =
    K_TAB_LIST_CHUNK_SIZE * K_MAX_PASSAGES_PER_TAB * K_MAX_PASSAGE_BYTES;

// Model name to send to the server for Claude Haiku model.
pub const K_CLAUDE_HAIKU_MODEL_NAME: &str = "claude-3-haiku";
// Model name to send to the server for Claude Sonnet model.
pub const K_CLAUDE_SONNET_MODEL_NAME: &str = "claude-3-sonnet";

/// نصوص قائمة الإجراءات من حد l10n عند المضيف،
/// بمعرّفات `IDS_AI_CHAT_CONTEXT_*` الأصلية.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionMenuStrings {
    pub quick_actions: String,
    pub explain: String,
    pub rewrite: String,
    pub paraphrase: String,
    pub improve: String,
    pub change_tone: String,
    pub academicize: String,
    pub professionalize: String,
    pub persuasive_tone: String,
    pub casualize: String,
    pub funny_tone: String,
    pub shorten: String,
    pub expand: String,
    pub create: String,
    pub create_tagline: String,
    pub create_social_media_post: String,
    pub create_social_media_comment_short: String,
    pub create_social_media_comment_long: String,
}

fn details(label: String, action_type: ActionType) -> ActionEntry {
    ActionEntry::Details(ActionDetails { label, action_type })
}

/// يقابل `GetActionMenuList` ببنيته وترتيبه حرفيًا.
pub fn get_action_menu_list(strings: &ActionMenuStrings) -> Vec<ActionGroup> {
    let mut action_list = Vec::new();

    {
        let mut group = ActionGroup {
            category: strings.quick_actions.clone(),
            entries: Vec::new(),
        };
        group
            .entries
            .push(details(strings.explain.clone(), ActionType::Explain));
        action_list.push(group);
    }

    {
        let mut group = ActionGroup {
            category: strings.rewrite.clone(),
            entries: Vec::new(),
        };

        group
            .entries
            .push(details(strings.paraphrase.clone(), ActionType::Paraphrase));
        group
            .entries
            .push(details(strings.improve.clone(), ActionType::Improve));

        // Subheading
        let change_tone_subheading = strings.change_tone.clone();
        group
            .entries
            .push(ActionEntry::Subheading(change_tone_subheading.clone()));

        for (label, action_type) in [
            (&strings.academicize, ActionType::Academicize),
            (&strings.professionalize, ActionType::Professionalize),
            (&strings.persuasive_tone, ActionType::PersuasiveTone),
            (&strings.casualize, ActionType::Casualize),
            (&strings.funny_tone, ActionType::FunnyTone),
            (&strings.shorten, ActionType::Shorten),
            (&strings.expand, ActionType::Expand),
        ] {
            group.entries.push(details(
                format!("{change_tone_subheading} / {label}"),
                action_type,
            ));
        }

        action_list.push(group);
    }

    {
        let mut group = ActionGroup {
            category: strings.create.clone(),
            entries: Vec::new(),
        };

        group.entries.push(details(
            strings.create_tagline.clone(),
            ActionType::CreateTagline,
        ));

        // Subheading
        let social_media_subheading = strings.create_social_media_post.clone();
        group
            .entries
            .push(ActionEntry::Subheading(social_media_subheading.clone()));

        group.entries.push(details(
            format!(
                "{social_media_subheading} / {}",
                strings.create_social_media_comment_short
            ),
            ActionType::CreateSocialMediaCommentShort,
        ));
        group.entries.push(details(
            format!(
                "{social_media_subheading} / {}",
                strings.create_social_media_comment_long
            ),
            ActionType::CreateSocialMediaCommentLong,
        ));

        action_list.push(group);
    }

    action_list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings() -> ActionMenuStrings {
        ActionMenuStrings {
            quick_actions: "Quick actions".to_string(),
            explain: "Explain".to_string(),
            rewrite: "Rewrite".to_string(),
            paraphrase: "Paraphrase".to_string(),
            improve: "Improve".to_string(),
            change_tone: "Change tone".to_string(),
            academicize: "Academic".to_string(),
            professionalize: "Professional".to_string(),
            persuasive_tone: "Persuasive".to_string(),
            casualize: "Casual".to_string(),
            funny_tone: "Funny".to_string(),
            shorten: "Shorten".to_string(),
            expand: "Expand".to_string(),
            create: "Create".to_string(),
            create_tagline: "Tagline".to_string(),
            create_social_media_post: "Social media post".to_string(),
            create_social_media_comment_short: "Short".to_string(),
            create_social_media_comment_long: "Long".to_string(),
        }
    }

    #[test]
    fn constants_match_upstream() {
        assert_eq!(K_MAX_STREAMED_RESPONSE_BYTES, 67_108_864);
        assert_eq!(K_MAX_PASSAGE_BYTES_PER_TAB_LIST, 75 * 2 * 256);
        assert_eq!(
            capability_string(ConversationCapability::DeepResearch),
            Some("deep_research")
        );
        assert!(server_hint_capabilities().contains(&ConversationCapability::MathMl));
        assert!(!server_hint_capabilities().contains(&ConversationCapability::ContentAgent));
    }

    /// بنية القائمة وترتيبها ودمج العنوان الفرعي كما
    /// `GetActionMenuList`.
    #[test]
    fn action_menu_list_structure() {
        let list = get_action_menu_list(&strings());
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].category, "Quick actions");
        assert_eq!(list[0].entries.len(), 1);
        assert_eq!(list[1].category, "Rewrite");
        assert_eq!(list[1].entries.len(), 10);
        assert_eq!(
            list[1].entries[2],
            ActionEntry::Subheading("Change tone".to_string())
        );
        assert_eq!(
            list[1].entries[3],
            details(
                "Change tone / Academic".to_string(),
                ActionType::Academicize
            )
        );
        assert_eq!(list[2].category, "Create");
        assert_eq!(list[2].entries.len(), 4);
        assert_eq!(
            list[2].entries[3],
            details(
                "Social media post / Long".to_string(),
                ActionType::CreateSocialMediaCommentLong
            )
        );
    }
}
