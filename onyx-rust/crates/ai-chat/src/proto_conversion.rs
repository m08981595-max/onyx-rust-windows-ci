// Copyright (c) 2025 The Brave Authors. All rights reserved.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this file,
// You can obtain one at https://mozilla.org/MPL/2.0/.

//! تحويل أحداث المحادثة بين شكل الواجهة وشكل التخزين —
//! ترجمة حرفية إلى Rust من brave-core (MPL 2.0)، commit
//! `94b90e57081f23ad4fed2e803cd5f06a5708a85b` (1.104.1)،
//! الملفان:
//! - `components/ai_chat/core/common/proto_conversion.{h,cc}`
//!
//! باختبارات تعكس `proto_conversion_unittest.cc`
//! بحالاته (ذهاب/عودة، روابط فاسدة تُتخطى، معرّف/اسم
//! أداة فارغ يرفض الحفظ، كتل محتوى مختلطة، محتوى
//! صفحة ومقتطفات). تحويل محلي خالص لبيانات محادثة
//! المستخدم؛ لا خدمة نماذج ولا وجهة هنا.
//!
//! ## حدود الربط
//! - أنواع `mojom::*` و`store::*Proto` إسقاطات بنيوية
//!   هنا ([`WebSourcesEvent`]/[`WebSourcesEventProto`]
//!   وأخواتها)؛ ترميز protobuf نفسه وربط Mojo عند حد
//!   المضيف، والحضور الاختياري في proto (`has_id`/
//!   `has_page_content`) يقابله `Option`.
//! - `GURL(url).is_valid()` حد مضيف محقون
//!   (`is_valid_url`)؛ و[`is_valid_url_spec`] فحص محلي
//!   بسيط (مخطط صالح وبقية غير فارغة بلا مسافات/تحكم)
//!   لا يُدّعى أنه GURL كامل. رابط الواجهة نص `spec()`
//!   كما الأصل.
//! - `CHECK` على مؤشرات فارغة لا مقابل له هنا
//!   (المراجع لا تفرغ)؛ رفض الحفظ بقيمة `false` كما
//!   الأصل في `SerializeToolUseEvent`.
//! - عدم تماثل الأصل محفوظ: حدث مصادر الويب المستقل
//!   لا يحمل `page_content`/`extra_snippets` ذهابًا ولا
//!   عودة، وكتلة مصادر الويب داخل حدث الأداة تحملها.

/// مقابل `mojom::WebSource`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WebSource {
    pub title: String,
    /// نص الرابط (`url.spec()` في الأصل).
    pub url: String,
    pub favicon_url: String,
    pub page_content: Option<String>,
    pub extra_snippets: Option<Vec<String>>,
}

/// مقابل `store::WebSourceProto`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WebSourceProto {
    pub title: String,
    pub url: String,
    pub favicon_url: String,
    pub page_content: Option<String>,
    pub extra_snippets: Vec<String>,
}

/// مقابل `mojom::WebSourcesEvent`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WebSourcesEvent {
    pub sources: Vec<WebSource>,
    pub rich_results: Vec<String>,
}

/// مقابل `store::WebSourcesEventProto`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WebSourcesEventProto {
    pub sources: Vec<WebSourceProto>,
    pub rich_results: Vec<String>,
}

/// مقابل `mojom::InlineSearchEvent`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InlineSearchEvent {
    pub query: String,
    pub results_json: String,
}

/// مقابل `store::InlineSearchEventProto`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InlineSearchEventProto {
    pub query: String,
    pub results_json: String,
}

/// مقابل `mojom::ToolArtifact`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolArtifact {
    pub id: Option<String>,
    pub r#type: String,
    pub content_json: String,
}

/// مقابل `store::ToolArtifactProto`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolArtifactProto {
    pub id: Option<String>,
    pub r#type: String,
    pub content_json: String,
}

/// مقابل `mojom::WebSourcesContentBlock`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WebSourcesContentBlock {
    pub sources: Vec<WebSource>,
    pub queries: Vec<String>,
    pub rich_results: Vec<String>,
}

/// مقابل `store::WebSourcesContentBlockProto`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WebSourcesContentBlockProto {
    pub sources: Vec<WebSourceProto>,
    pub queries: Vec<String>,
    pub rich_results: Vec<String>,
}

/// مقابل `mojom::ContentBlock` ببدائله المترجمة هنا؛
/// بدائل أخرى في الأصل تُتخطى عند الحفظ كما فرع
/// `default` فيه.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContentBlock {
    Image {
        image_url: String,
    },
    Text {
        text: String,
    },
    WebSources(WebSourcesContentBlock),
    /// بديل غير قياسي لا يدعمه الحفظ بعد (تعليق الأصل).
    Other,
}

/// مقابل `store::ContentBlockProto` بحالاته.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ContentBlockProto {
    Image {
        image_url: String,
    },
    Text {
        text: String,
    },
    WebSources(WebSourcesContentBlockProto),
    // CONTENT_NOT_SET في الأصل.
    #[default]
    NotSet,
}

/// مقابل `mojom::ToolUseEvent` بقدر ما يحوّله هذا
/// المنطق (حقول الواجهة الأخرى فارغة عند الفك كما
/// الأصل).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolUseEvent {
    pub tool_name: String,
    pub id: String,
    pub arguments_json: String,
    pub output: Option<Vec<ContentBlock>>,
    pub artifacts: Option<Vec<ToolArtifact>>,
    pub is_server_result: bool,
}

/// مقابل `store::ToolUseEventProto`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolUseEventProto {
    pub tool_name: String,
    pub id: String,
    pub arguments_json: String,
    pub output: Vec<ContentBlockProto>,
    pub artifacts: Vec<ToolArtifactProto>,
    pub is_server_result: bool,
}

/// مقابل `mojom::SkillEntry`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillEntry {
    pub shortcut: String,
    pub prompt: String,
}

/// مقابل `store::SkillEntryProto`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillEntryProto {
    pub shortcut: String,
    pub prompt: String,
}

/// فحص محلي بسيط لحد `GURL::is_valid` (انظر رأس
/// الوحدة).
pub fn is_valid_url_spec(url: &str) -> bool {
    if url.chars().any(|c| c.is_control() || c == ' ') {
        return false;
    }
    let Some(colon) = url.find(':') else {
        return false;
    };
    let scheme = &url[..colon];
    !scheme.is_empty()
        && scheme
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && colon + 1 < url.len()
}

/// مقابل `DeserializeWebSourcesEvent`: مصدر برابط أو
/// أيقونة فاسدة يُتخطى.
pub fn deserialize_web_sources_event(
    proto_event: &WebSourcesEventProto,
    is_valid_url: &dyn Fn(&str) -> bool,
) -> WebSourcesEvent {
    let mut mojom_event = WebSourcesEvent::default();
    for proto_source in &proto_event.sources {
        if !is_valid_url(&proto_source.url) {
            continue;
        }
        if !is_valid_url(&proto_source.favicon_url) {
            continue;
        }
        mojom_event.sources.push(WebSource {
            title: proto_source.title.clone(),
            url: proto_source.url.clone(),
            favicon_url: proto_source.favicon_url.clone(),
            page_content: None,
            extra_snippets: None,
        });
    }
    mojom_event
        .rich_results
        .extend(proto_event.rich_results.iter().cloned());
    mojom_event
}

/// مقابل `SerializeWebSourcesEvent`: يمسح وجهة الحفظ
/// أولًا ويتخطى المصادر الفاسدة الروابط.
pub fn serialize_web_sources_event(
    mojom_event: &WebSourcesEvent,
    proto_event: &mut WebSourcesEventProto,
    is_valid_url: &dyn Fn(&str) -> bool,
) {
    proto_event.sources.clear();
    for mojom_source in &mojom_event.sources {
        if !is_valid_url(&mojom_source.url) || !is_valid_url(&mojom_source.favicon_url) {
            continue;
        }
        proto_event.sources.push(WebSourceProto {
            title: mojom_source.title.clone(),
            url: mojom_source.url.clone(),
            favicon_url: mojom_source.favicon_url.clone(),
            page_content: None,
            extra_snippets: Vec::new(),
        });
    }
    proto_event.rich_results.clear();
    proto_event
        .rich_results
        .extend(mojom_event.rich_results.iter().cloned());
}

/// مقابل `DeserializeInlineSearchEvent`.
pub fn deserialize_inline_search_event(proto_event: &InlineSearchEventProto) -> InlineSearchEvent {
    InlineSearchEvent {
        query: proto_event.query.clone(),
        results_json: proto_event.results_json.clone(),
    }
}

/// مقابل `SerializeInlineSearchEvent`.
pub fn serialize_inline_search_event(
    mojom_event: &InlineSearchEvent,
    proto_event: &mut InlineSearchEventProto,
) {
    proto_event.query.clone_from(&mojom_event.query);
    proto_event
        .results_json
        .clone_from(&mojom_event.results_json);
}

fn deserialize_web_sources_block(
    proto_sources: &WebSourcesContentBlockProto,
    is_valid_url: &dyn Fn(&str) -> bool,
) -> WebSourcesContentBlock {
    let mut mojom_sources = WebSourcesContentBlock::default();
    for proto_source in &proto_sources.sources {
        if !is_valid_url(&proto_source.url) {
            continue;
        }
        if !is_valid_url(&proto_source.favicon_url) {
            continue;
        }
        mojom_sources.sources.push(WebSource {
            title: proto_source.title.clone(),
            url: proto_source.url.clone(),
            favicon_url: proto_source.favicon_url.clone(),
            page_content: proto_source.page_content.clone(),
            extra_snippets: if proto_source.extra_snippets.is_empty() {
                None
            } else {
                Some(proto_source.extra_snippets.clone())
            },
        });
    }
    mojom_sources
        .queries
        .extend(proto_sources.queries.iter().cloned());
    mojom_sources
        .rich_results
        .extend(proto_sources.rich_results.iter().cloned());
    mojom_sources
}

/// مقابل `DeserializeToolUseEvent`: كتلة بلا حالة
/// تُتخطى، والمخرجات/الآثار الفارغة في التخزين تبقى
/// غائبة كما الأصل.
pub fn deserialize_tool_use_event(
    proto_event: &ToolUseEventProto,
    is_valid_url: &dyn Fn(&str) -> bool,
) -> ToolUseEvent {
    let mut mojom_event = ToolUseEvent {
        tool_name: proto_event.tool_name.clone(),
        id: proto_event.id.clone(),
        arguments_json: proto_event.arguments_json.clone(),
        output: None,
        artifacts: None,
        is_server_result: proto_event.is_server_result,
    };

    // Convert artifacts (تعليق الأصل)
    if !proto_event.artifacts.is_empty() {
        mojom_event.artifacts = Some(
            proto_event
                .artifacts
                .iter()
                .map(|proto_artifact| ToolArtifact {
                    id: proto_artifact.id.clone(),
                    r#type: proto_artifact.r#type.clone(),
                    content_json: proto_artifact.content_json.clone(),
                })
                .collect(),
        );
    }

    // Convert output ContentBlocks (تعليق الأصل)
    if !proto_event.output.is_empty() {
        let mut output = Vec::new();
        for proto_block in &proto_event.output {
            match proto_block {
                ContentBlockProto::Image { image_url } => {
                    output.push(ContentBlock::Image {
                        image_url: image_url.clone(),
                    });
                }
                ContentBlockProto::Text { text } => {
                    output.push(ContentBlock::Text { text: text.clone() });
                }
                ContentBlockProto::WebSources(proto_sources) => {
                    output.push(ContentBlock::WebSources(deserialize_web_sources_block(
                        proto_sources,
                        is_valid_url,
                    )));
                }
                // Skip invalid blocks (تعليق الأصل)
                ContentBlockProto::NotSet => {}
            }
        }
        mojom_event.output = Some(output);
    }

    mojom_event
}

fn serialize_web_sources_block(
    mojom_sources: &WebSourcesContentBlock,
    is_valid_url: &dyn Fn(&str) -> bool,
) -> WebSourcesContentBlockProto {
    let mut proto_sources = WebSourcesContentBlockProto::default();
    for mojom_source in &mojom_sources.sources {
        if !is_valid_url(&mojom_source.url) || !is_valid_url(&mojom_source.favicon_url) {
            continue;
        }
        proto_sources.sources.push(WebSourceProto {
            title: mojom_source.title.clone(),
            url: mojom_source.url.clone(),
            favicon_url: mojom_source.favicon_url.clone(),
            page_content: mojom_source.page_content.clone(),
            extra_snippets: mojom_source.extra_snippets.clone().unwrap_or_default(),
        });
    }
    proto_sources
        .queries
        .extend(mojom_sources.queries.iter().cloned());
    proto_sources
        .rich_results
        .extend(mojom_sources.rich_results.iter().cloned());
    proto_sources
}

/// مقابل `SerializeToolUseEvent`: معرّف أو اسم أداة
/// فارغ يرفض الحفظ بـ`false` قبل لمس الوجهة.
pub fn serialize_tool_use_event(
    mojom_event: &ToolUseEvent,
    proto_event: &mut ToolUseEventProto,
    is_valid_url: &dyn Fn(&str) -> bool,
) -> bool {
    // Since this is only used for storage, we enforce required fields for tool
    // use and identification. (تعليق الأصل)
    if mojom_event.id.is_empty() {
        return false;
    }
    if mojom_event.tool_name.is_empty() {
        return false;
    }

    proto_event.tool_name.clone_from(&mojom_event.tool_name);
    proto_event.id.clone_from(&mojom_event.id);
    proto_event
        .arguments_json
        .clone_from(&mojom_event.arguments_json);
    proto_event.is_server_result = mojom_event.is_server_result;

    // Convert artifacts (تعليق الأصل)
    proto_event.artifacts.clear();
    if let Some(artifacts) = &mojom_event.artifacts {
        for mojom_artifact in artifacts {
            proto_event.artifacts.push(ToolArtifactProto {
                id: mojom_artifact.id.clone(),
                r#type: mojom_artifact.r#type.clone(),
                content_json: mojom_artifact.content_json.clone(),
            });
        }
    }

    // Convert output ContentBlocks (تعليق الأصل)
    proto_event.output.clear();
    if let Some(output) = &mojom_event.output {
        for mojom_block in output {
            match mojom_block {
                ContentBlock::Image { image_url } => {
                    proto_event.output.push(ContentBlockProto::Image {
                        image_url: image_url.clone(),
                    });
                }
                ContentBlock::Text { text } => {
                    proto_event
                        .output
                        .push(ContentBlockProto::Text { text: text.clone() });
                }
                ContentBlock::WebSources(mojom_sources) => {
                    proto_event.output.push(ContentBlockProto::WebSources(
                        serialize_web_sources_block(mojom_sources, is_valid_url),
                    ));
                }
                // Non standard content types are not supported yet.
                // (تعليق الأصل: الكتلة تُضاف فارغة الحالة)
                ContentBlock::Other => {
                    proto_event.output.push(ContentBlockProto::NotSet);
                }
            }
        }
    }

    true
}

/// مقابل `DeserializeSkillEntry`.
pub fn deserialize_skill_entry(proto_entry: &SkillEntryProto) -> SkillEntry {
    SkillEntry {
        shortcut: proto_entry.shortcut.clone(),
        prompt: proto_entry.prompt.clone(),
    }
}

/// مقابل `SerializeSkillEntry`.
pub fn serialize_skill_entry(mojom_entry: &SkillEntry, proto_entry: &mut SkillEntryProto) {
    proto_entry.shortcut.clone_from(&mojom_entry.shortcut);
    proto_entry.prompt.clone_from(&mojom_entry.prompt);
}

#[cfg(test)]
mod tests {
    use super::*;

    // حالات `proto_conversion_unittest.cc` في الأصل.
    fn source(title: &str, url: &str) -> WebSource {
        WebSource {
            title: title.to_string(),
            url: url.to_string(),
            favicon_url: "https://example.com/favicon.ico".to_string(),
            page_content: None,
            extra_snippets: None,
        }
    }

    #[test]
    fn web_sources_event_round_trip_and_empty() {
        let event = WebSourcesEvent {
            sources: vec![source("Example", "https://example.com")],
            rich_results: vec![
                "{\"type\":\"valid_data\"}".to_string(),
                String::new(),
                "{\"type\":\"another_valid\"}".to_string(),
            ],
        };
        let mut proto = WebSourcesEventProto::default();
        serialize_web_sources_event(&event, &mut proto, &is_valid_url_spec);
        assert_eq!(
            deserialize_web_sources_event(&proto, &is_valid_url_spec),
            event
        );

        let empty = WebSourcesEvent::default();
        let mut proto = WebSourcesEventProto {
            sources: vec![WebSourceProto::default()],
            rich_results: vec!["stale".to_string()],
        };
        serialize_web_sources_event(&empty, &mut proto, &is_valid_url_spec);
        assert_eq!(proto, WebSourcesEventProto::default());
        assert_eq!(
            deserialize_web_sources_event(&proto, &is_valid_url_spec),
            empty
        );
    }

    #[test]
    fn web_sources_event_invalid_urls_skipped_both_ways() {
        let mut bad = source("Bad", "not a url");
        let mut bad_favicon = source("BadFavicon", "https://example.com");
        bad_favicon.favicon_url = String::new();
        let event = WebSourcesEvent {
            sources: vec![
                bad.clone(),
                bad_favicon,
                source("Good", "https://good.example"),
            ],
            rich_results: Vec::new(),
        };
        let mut proto = WebSourcesEventProto::default();
        serialize_web_sources_event(&event, &mut proto, &is_valid_url_spec);
        assert_eq!(proto.sources.len(), 1);
        assert_eq!(proto.sources[0].title, "Good");

        bad.url = "://missing-scheme".to_string();
        let proto = WebSourcesEventProto {
            sources: vec![
                WebSourceProto {
                    title: bad.title,
                    url: bad.url,
                    favicon_url: bad.favicon_url,
                    ..WebSourceProto::default()
                },
                WebSourceProto {
                    title: "Good".to_string(),
                    url: "https://good.example".to_string(),
                    favicon_url: "https://good.example/favicon.ico".to_string(),
                    ..WebSourceProto::default()
                },
            ],
            rich_results: Vec::new(),
        };
        let back = deserialize_web_sources_event(&proto, &is_valid_url_spec);
        assert_eq!(back.sources.len(), 1);
        assert_eq!(back.sources[0].title, "Good");
    }

    #[test]
    fn tool_use_event_round_trip_mixed_blocks_and_artifacts() {
        let mut with_content = source("Source One", "https://source1.example");
        with_content.page_content = Some("Full page text content...".to_string());
        with_content.extra_snippets = Some(vec!["snippet".to_string()]);
        let event = ToolUseEvent {
            tool_name: "test_tool".to_string(),
            id: "tool_id_123".to_string(),
            arguments_json: "anything for arguments_json".to_string(),
            output: Some(vec![
                ContentBlock::Text {
                    text: "hello".to_string(),
                },
                ContentBlock::Image {
                    image_url: "https://example.com/image.png".to_string(),
                },
                ContentBlock::WebSources(WebSourcesContentBlock {
                    sources: vec![with_content],
                    queries: vec!["test page content".to_string()],
                    rich_results: vec!["{}".to_string()],
                }),
            ]),
            artifacts: Some(vec![ToolArtifact {
                id: Some("artifact-1".to_string()),
                r#type: "chart".to_string(),
                content_json: "{}".to_string(),
            }]),
            is_server_result: true,
        };
        let mut proto = ToolUseEventProto::default();
        assert!(serialize_tool_use_event(
            &event,
            &mut proto,
            &is_valid_url_spec
        ));
        assert_eq!(
            deserialize_tool_use_event(&proto, &is_valid_url_spec),
            event
        );
    }

    #[test]
    fn tool_use_event_no_output_and_invalid_identity() {
        let event = ToolUseEvent {
            tool_name: "test_tool".to_string(),
            id: "tool_id_123".to_string(),
            arguments_json: "{}".to_string(),
            output: None,
            artifacts: None,
            is_server_result: false,
        };
        let mut proto = ToolUseEventProto::default();
        assert!(serialize_tool_use_event(
            &event,
            &mut proto,
            &is_valid_url_spec
        ));
        assert_eq!(
            deserialize_tool_use_event(&proto, &is_valid_url_spec),
            event
        );

        let mut invalid = event.clone();
        invalid.id = String::new();
        let mut untouched = ToolUseEventProto {
            tool_name: "keep".to_string(),
            ..ToolUseEventProto::default()
        };
        assert!(!serialize_tool_use_event(
            &invalid,
            &mut untouched,
            &is_valid_url_spec
        ));
        assert_eq!(untouched.tool_name, "keep");

        invalid.id = "id".to_string();
        invalid.tool_name = String::new();
        assert!(!serialize_tool_use_event(
            &invalid,
            &mut untouched,
            &is_valid_url_spec
        ));
    }

    #[test]
    fn tool_use_event_invalid_blocks_and_sources_skipped() {
        let proto = ToolUseEventProto {
            tool_name: "brave_web_search".to_string(),
            id: "tooluse_789".to_string(),
            arguments_json: "{}".to_string(),
            output: vec![
                ContentBlockProto::NotSet,
                ContentBlockProto::WebSources(WebSourcesContentBlockProto {
                    sources: vec![
                        WebSourceProto {
                            title: "Bad".to_string(),
                            url: "not a url".to_string(),
                            favicon_url: "https://example.com/favicon.ico".to_string(),
                            ..WebSourceProto::default()
                        },
                        WebSourceProto {
                            title: "Good".to_string(),
                            url: "https://good.example".to_string(),
                            favicon_url: "https://good.example/favicon.ico".to_string(),
                            ..WebSourceProto::default()
                        },
                    ],
                    queries: vec!["test query".to_string()],
                    rich_results: Vec::new(),
                }),
            ],
            artifacts: Vec::new(),
            is_server_result: false,
        };
        let event = deserialize_tool_use_event(&proto, &is_valid_url_spec);
        let output = event.output.expect("output present");
        assert_eq!(output.len(), 1);
        let ContentBlock::WebSources(block) = &output[0] else {
            panic!("web sources block expected");
        };
        assert_eq!(block.sources.len(), 1);
        assert_eq!(block.queries, ["test query"]);

        // كتلة غير قياسية تُحفظ فارغة الحالة كما الأصل.
        let event = ToolUseEvent {
            tool_name: "t".to_string(),
            id: "i".to_string(),
            arguments_json: "{}".to_string(),
            output: Some(vec![ContentBlock::Other]),
            artifacts: None,
            is_server_result: false,
        };
        let mut proto = ToolUseEventProto::default();
        assert!(serialize_tool_use_event(
            &event,
            &mut proto,
            &is_valid_url_spec
        ));
        assert_eq!(proto.output, [ContentBlockProto::NotSet]);
    }

    #[test]
    fn inline_search_and_skill_entry_round_trip() {
        let event = InlineSearchEvent {
            query: "test query".to_string(),
            results_json: String::new(),
        };
        let mut proto = InlineSearchEventProto::default();
        serialize_inline_search_event(&event, &mut proto);
        assert_eq!(proto.query, "test query");
        assert_eq!(proto.results_json, "");
        assert_eq!(deserialize_inline_search_event(&proto), event);

        let entry = SkillEntry {
            shortcut: "summarize".to_string(),
            prompt: "Please summarize this content".to_string(),
        };
        let mut proto = SkillEntryProto::default();
        serialize_skill_entry(&entry, &mut proto);
        assert_eq!(proto.shortcut, "summarize");
        assert_eq!(proto.prompt, "Please summarize this content");
        assert_eq!(deserialize_skill_entry(&proto), entry);
    }
}
