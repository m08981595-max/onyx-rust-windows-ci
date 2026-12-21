// Copyright (c) 2024 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! أنواع متصفح المساعد — ترجمة حرفية إلى Rust من
//! brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفات:
//! - `components/ai_chat/core/browser/types.h`
//! - تعدادات `components/ai_chat/core/common/mojom/common.mojom`
//!   المستعملة هنا (`PremiumStatus` و
//!   `ConversationCapability` و`ActionType`) وأنواع
//!   قائمة الإجراءات من
//!   `components/ai_chat/core/common/mojom/ai_chat.mojom`
//!   (`ActionDetails`/`ActionEntry`/`ActionGroup`)
//!   بترتيب الحقول وقيم التعداد الضمنية كما هي.
//!
//! ## حدود الربط (عيوب مطابقة صريحة)
//! - `url::Origin` إسقاطه نص الأصل المسلسل عند
//!   المضيف؛ تحليل URL حدّ مضيف.
//! - ربط Mojo نفسه حدّ مضيف؛ هنا الأنواع فقط.

use std::collections::BTreeSet;

/// يقابل `mojom::PremiumStatus` بقيمه الضمنية.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum PremiumStatus {
    #[default]
    Unknown = 0,
    Inactive = 1,
    Active = 2,
    ActiveDisconnected = 3,
}

/// يقابل `mojom::ConversationCapability` بقيمه
/// الضمنية: قدرات محادثة قابلة للتبديل وقدرات عميل
/// ثابتة تُعلَم بها خدمتنا المقابلة.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(i32)]
pub enum ConversationCapability {
    // A conversation should include content agent tools.
    ContentAgent = 0,
    // A conversation should include the deep research
    // tools and encourage its use in the system prompt.
    DeepResearch = 1,
    // Client can render MathML. A hint to the server,
    // not a model capability.
    MathMl = 2,
    // A conversation has a workspace folder attached
    // for local file operations.
    Workspaces = 3,
}

/// يقابل `mojom::ActionType` بقيمه الضمنية؛ كل البنود
/// محفوظة لأنها تُسلسل في قاعدة البيانات عددًا،
/// والإضافة في النهاية فقط كما تعليق الأصل.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ActionType {
    #[default]
    Unspecified = 0,
    Response = 1,
    SummarizePage = 2,
    SummarizeVideo = 3,
    SummarizeSelectedText = 4,
    Query = 5,
    Explain = 6,
    CreateTagline = 7,
    CreateSocialMediaCommentShort = 8,
    CreateSocialMediaCommentLong = 9,
    // Rewrite
    Paraphrase = 10,
    Improve = 11,
    // Change tone
    Academicize = 12,
    Professionalize = 13,
    PersuasiveTone = 14,
    Casualize = 15,
    FunnyTone = 16,
    // Change length
    Shorten = 17,
    Expand = 18,
    ConversationStarter = 19,
    Suggestion = 20,
}

/// يقابل `mojom::ActionDetails`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionDetails {
    pub label: String,
    pub action_type: ActionType,
}

/// يقابل `mojom::ActionEntry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionEntry {
    Subheading(String),
    Details(ActionDetails),
}

/// يقابل `mojom::ActionGroup`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionGroup {
    pub category: String,
    pub entries: Vec<ActionEntry>,
}

/// يقابل `ConversationCapabilitySet`
/// (`absl::flat_hash_set`؛ هنا مجموعة مرتبة حتمية
/// والمحتوى هو العقد).
pub type ConversationCapabilitySet = BTreeSet<ConversationCapability>;

/// يقابل `SearchQuerySummary`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchQuerySummary {
    pub query: String,
    pub summary: String,
}

/// يقابل `Tab`؛ `origin` نص أصل مسلسل عند المضيف.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tab {
    pub id: String,
    pub title: String,
    pub origin: String,
    // Excerpts of the page's text, read from the history
    // embeddings store. Empty when the page has no
    // indexed content or the user hasn't enabled history
    // embeddings.
    pub passages: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// قيم التعدادات الضمنية كما الـmojom حرفيًا.
    #[test]
    fn mojom_enum_values() {
        assert_eq!(PremiumStatus::Unknown as i32, 0);
        assert_eq!(PremiumStatus::ActiveDisconnected as i32, 3);
        assert_eq!(ConversationCapability::ContentAgent as i32, 0);
        assert_eq!(ConversationCapability::Workspaces as i32, 3);
        assert_eq!(ActionType::Unspecified as i32, 0);
        assert_eq!(ActionType::SummarizePage as i32, 2);
        assert_eq!(ActionType::Expand as i32, 18);
        assert_eq!(ActionType::Suggestion as i32, 20);
    }
}
