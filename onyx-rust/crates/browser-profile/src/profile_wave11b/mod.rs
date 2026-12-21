//! موجة 11ب: مستهلكون إنتاجيون لوحدات news/ai-chat/
//! account/ui الجديدة داخل خدمات البروفايل القائمة
//! (wave7/account/ui) بأحداثها الحقيقية. قرارات محلية
//! فقط؛ أي فعل خادمي NeedsOwnService، بلا وجهات Brave.

pub mod account;
pub mod ui;

#[cfg(test)]
mod tests;

use onyx_rust_ai_chat::proto_conversion::{
    deserialize_inline_search_event, deserialize_skill_entry, deserialize_tool_use_event,
    deserialize_web_sources_event, is_valid_url_spec, serialize_inline_search_event,
    serialize_skill_entry, serialize_tool_use_event, serialize_web_sources_event,
    InlineSearchEvent, InlineSearchEventProto, SkillEntry, SkillEntryProto, ToolUseEvent,
    ToolUseEventProto, WebSourcesEvent, WebSourcesEventProto,
};
use onyx_rust_news::feed_generation_info::{
    FeedGenerationInfo, FeedItems, FeedPublishers, FeedWeightingParams,
};
use onyx_rust_news::feed_sampling::pick_first_index;
use onyx_rust_news::html_parsing::{get_feed_urls_from_html_document, resolve_relative_url};
use onyx_rust_news::peeking_card::TopicAndArticles;
use onyx_rust_news::signal_calculator::Signals;
use onyx_rust_news::subscriptions_snapshot::SubscriptionsSnapshot;

/// بوابة typed لوحدات موجة 11ب.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave11bGate {
    NeedsOwnService,
    DisabledByDecision,
}

/// نتيجة حدث توليد خلاصة News محلي.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsFeedGenerationOutcome {
    pub eligible_articles: usize,
    pub picked_publisher_id: Option<String>,
    pub remaining_articles: usize,
    pub gate: Wave11bGate,
}

/// نتيجة حدث حفظ أحداث محادثة مساعد محليًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiChatPersistOutcome {
    pub web_sources_kept: usize,
    pub tool_use_saved: bool,
    pub tool_output_blocks: usize,
    pub inline_search_round_trip: bool,
    pub skill_round_trip: bool,
    pub gate: Wave11bGate,
}

/// مستهلك وحدتي news/ai-chat الجديدتين داخل
/// `ProfileWave7`.
#[derive(Default)]
pub struct Wave11bNewsAi {
    pub feed_generations: u64,
    pub html_documents: u64,
    pub ai_events_persisted: u64,
    last_feed_info: Option<FeedGenerationInfo>,
}

impl std::fmt::Debug for Wave11bNewsAi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wave11bNewsAi")
            .field("feed_generations", &self.feed_generations)
            .field("html_documents", &self.html_documents)
            .field("ai_events_persisted", &self.ai_events_persisted)
            .finish_non_exhaustive()
    }
}

impl Wave11bNewsAi {
    /// حدث توليد خلاصة من بيانات محلية سلّمها المضيف:
    /// وزن المقالات بقرار `feed_generation_info` واختيار
    /// أولها واستهلاكه؛ جلب الخلاصة خادمي بوابته خدمتنا.
    #[allow(clippy::too_many_arguments)]
    pub fn on_news_feed_generation(
        &mut self,
        subscriptions: SubscriptionsSnapshot,
        locale: &str,
        feed_items: FeedItems,
        publishers: FeedPublishers,
        signals: Signals,
        suggested_publisher_ids: Vec<String>,
        topics: Vec<TopicAndArticles>,
        now_unix_secs: i64,
    ) -> NewsFeedGenerationOutcome {
        self.feed_generations += 1;
        let mut info = FeedGenerationInfo::new(
            subscriptions,
            locale.to_string(),
            feed_items,
            publishers,
            signals,
            suggested_publisher_ids,
            topics,
        );
        let params = FeedWeightingParams::with_feature_defaults(now_unix_secs);
        let eligible_articles = info.get_article_infos(&params).len();
        let picked = info.pick_and_consume(&mut |articles| pick_first_index(articles));
        let remaining_articles = info.get_article_infos(&params).len();
        let outcome = NewsFeedGenerationOutcome {
            eligible_articles,
            picked_publisher_id: picked.map(|article| article.publisher_id),
            remaining_articles,
            gate: Wave11bGate::NeedsOwnService,
        };
        self.last_feed_info = Some(info);
        outcome
    }

    /// حدث مستند HTML وصل من تنقّل المستخدم: استخراج
    /// روابط خلاصاته بقرار `html_parsing` محليًا؛ جلب
    /// أي خلاصة فعل شبكة عند المضيف بقراره.
    pub fn on_news_html_document(
        &mut self,
        converted_html_body: Option<&str>,
        html_url: &str,
    ) -> Vec<String> {
        self.html_documents += 1;
        get_feed_urls_from_html_document(converted_html_body, html_url, &resolve_relative_url)
    }

    /// حدث حفظ محادثة مساعد محليًا: تحويل أحداثها لشكل
    /// التخزين وفكّها بقرار `proto_conversion` للتحقق
    /// قبل الحفظ؛ خدمة النماذج بوابتها خدمتنا.
    pub fn on_ai_chat_events_persisted(
        &mut self,
        web_sources: &WebSourcesEvent,
        tool_use: &ToolUseEvent,
        inline_search: &InlineSearchEvent,
        skill: &SkillEntry,
    ) -> AiChatPersistOutcome {
        self.ai_events_persisted += 1;
        let mut web_proto = WebSourcesEventProto::default();
        serialize_web_sources_event(web_sources, &mut web_proto, &is_valid_url_spec);
        let web_back = deserialize_web_sources_event(&web_proto, &is_valid_url_spec);

        let mut tool_proto = ToolUseEventProto::default();
        let tool_use_saved =
            serialize_tool_use_event(tool_use, &mut tool_proto, &is_valid_url_spec);
        let tool_back = deserialize_tool_use_event(&tool_proto, &is_valid_url_spec);

        let mut inline_proto = InlineSearchEventProto::default();
        serialize_inline_search_event(inline_search, &mut inline_proto);
        let inline_back = deserialize_inline_search_event(&inline_proto);

        let mut skill_proto = SkillEntryProto::default();
        serialize_skill_entry(skill, &mut skill_proto);
        let skill_back = deserialize_skill_entry(&skill_proto);

        AiChatPersistOutcome {
            web_sources_kept: web_back.sources.len(),
            tool_use_saved,
            tool_output_blocks: tool_back.output.map_or(0, |output| output.len()),
            inline_search_round_trip: inline_back == *inline_search,
            skill_round_trip: skill_back == *skill,
            gate: Wave11bGate::NeedsOwnService,
        }
    }

    /// مهارة أضافها المستخدم في حدث فتح بروفايل
    /// المساعد: تحقق حفظها المحلي بقرار الوحدة.
    pub fn on_ai_chat_skill_persisted(&mut self, shortcut: &str, prompt: &str) -> bool {
        self.ai_events_persisted += 1;
        let entry = SkillEntry {
            shortcut: shortcut.to_string(),
            prompt: prompt.to_string(),
        };
        let mut proto = SkillEntryProto::default();
        serialize_skill_entry(&entry, &mut proto);
        deserialize_skill_entry(&proto) == entry
    }
}
