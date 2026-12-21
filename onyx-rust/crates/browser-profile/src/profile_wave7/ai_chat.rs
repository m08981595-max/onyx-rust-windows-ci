// جزء من profile_wave7 — قُسّم في موجة 10 حتى لا تتجاوز عقدة الملف حد 150 حافة.
use super::*;
use onyx_rust_ai_chat::prefs::{
    AiChatPrefs, Customizations, Skill, SKILLS_PREF, USER_CUSTOMIZATIONS_PREF,
    USER_CUSTOMIZATION_ENABLED_PREF, USER_MEMORIES_PREF, USER_MEMORY_ENABLED_PREF,
};
use onyx_rust_ai_chat::yt_util::{
    choose_caption_track_url, is_youtube_host, parse_and_choose_caption_track_url,
    parse_youtube_transcript_xml, CaptionTrack, XmlNode, YOUTUBE_HOSTS,
};

/// نتيجة تنقل يوتيوب لمساعد AI: مسار ترجمة وتفريغ محليان؛
/// التلخيص بنموذج بوابته خدمتنا/BYOM، لا وجهة Brave.
#[derive(Debug, Clone, PartialEq, Eq)]

pub struct AiChatYoutubeOutcome {
    pub is_youtube: bool,
    pub youtube_hosts: [&'static str; 2],
    pub caption_track_url: Option<String>,
    pub transcript: String,
    pub gate: Wave7Gate,
}

/// نتيجة فتح بروفايل مساعد AI: تخصيصات/ذاكرة/مهارات
/// محلية من `prefs` المترجمة وأسماء prefsها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiChatPrefsOutcome {
    pub customizations: Customizations,
    pub memories: Vec<String>,
    pub skills: Vec<Skill>,
    pub user_memory_dict_present: bool,
    pub pref_names: [&'static str; 5],
    pub gate: Wave7Gate,
}

impl ProfileWave7 {
    /// حدث تنقل يوتيوب وطلب تلخيص مساعد AI: اختيار مسار
    /// الترجمة من جسم سلّمه المضيف وتجميع التفريغ محليًا؛
    /// عنصر مسارات غير قاموسي يُرفض typed قبل إيقاف
    /// الأصل في `choose_caption_track_url`، ولا جلب شبكة.
    pub fn on_ai_chat_youtube_navigation(
        &mut self,
        host: &str,
        caption_tracks_body: Option<&str>,
        transcript_root: Option<&XmlNode>,
    ) -> AiChatYoutubeOutcome {
        self.ai_youtube_navigations += 1;
        let is_youtube = is_youtube_host(host);
        if !is_youtube {
            return AiChatYoutubeOutcome {
                is_youtube,
                youtube_hosts: YOUTUBE_HOSTS,
                caption_track_url: None,
                transcript: String::new(),
                gate: Wave7Gate::DisabledByDecision,
            };
        }
        let mut caption_track_url = None;
        if let Some(body) = caption_tracks_body {
            // فحص شكل محلي قبل الوحدة المترجمة (انظر أعلاه).
            let tracks = serde_json::from_str::<serde_json::Value>(body)
                .ok()
                .and_then(|root| {
                    root.pointer("/captions/playerCaptionsTracklistRenderer/captionTracks")
                        .and_then(|value| value.as_array().cloned())
                });
            if let Some(tracks) = tracks {
                if tracks.iter().any(|track| !track.is_object()) {
                    return AiChatYoutubeOutcome {
                        is_youtube,
                        youtube_hosts: YOUTUBE_HOSTS,
                        caption_track_url: None,
                        transcript: String::new(),
                        gate: Wave7Gate::MalformedCaptionTracks,
                    };
                }
                let owned: Vec<(Option<String>, Option<String>, Option<String>)> = tracks
                    .iter()
                    .map(|track| {
                        (
                            track
                                .get("kind")
                                .and_then(|v| v.as_str())
                                .map(str::to_string),
                            track
                                .get("languageCode")
                                .and_then(|v| v.as_str())
                                .map(str::to_string),
                            track
                                .get("baseUrl")
                                .and_then(|v| v.as_str())
                                .map(str::to_string),
                        )
                    })
                    .collect();
                let borrowed: Vec<CaptionTrack<'_>> = owned
                    .iter()
                    .map(|(kind, language, base_url)| CaptionTrack::Dict {
                        kind: kind.as_deref(),
                        language_code: language.as_deref(),
                        base_url: base_url.as_deref(),
                    })
                    .collect();
                caption_track_url = choose_caption_track_url(&borrowed).map(str::to_string);
                debug_assert_eq!(caption_track_url, parse_and_choose_caption_track_url(body));
            } else {
                caption_track_url = parse_and_choose_caption_track_url(body);
            }
        }
        AiChatYoutubeOutcome {
            is_youtube,
            youtube_hosts: YOUTUBE_HOSTS,
            caption_track_url,
            transcript: transcript_root
                .map(parse_youtube_transcript_xml)
                .unwrap_or_default(),
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// حدث فتح بروفايل مساعد AI: تطبيق تخصيصات/ذاكرة/
    /// مهارة سلّمها المضيف على prefs المترجمة وقراءة
    /// حالتها؛ النموذج نفسه بوابته خدمتنا/BYOM.
    pub fn on_ai_chat_profile_opened(
        &mut self,
        customizations: Option<Customizations>,
        memory: Option<&str>,
        skill: Option<(String, String, String)>,
        now_micros: i64,
    ) -> AiChatPrefsOutcome {
        if let Some(customizations) = customizations {
            self.ai_chat_prefs.set_customizations(&customizations);
        }
        if let Some(memory) = memory.filter(|memory| !memory.is_empty()) {
            if self.ai_chat_prefs.user_memory_enabled {
                self.ai_chat_prefs.add_memory(memory);
            }
        }
        if let Some((id, shortcut, prompt)) = skill {
            // تحقق حفظ المهارة محليًا بقرار proto_conversion
            // (موجة 11ب) قبل اعتمادها في prefs المساعد.
            self.wave11b.on_ai_chat_skill_persisted(&shortcut, &prompt);
            self.ai_chat_prefs
                .add_skill(&id, &shortcut, &prompt, None, now_micros);
        }
        self.ai_chat_prefs_outcome()
    }

    fn ai_chat_prefs_outcome(&self) -> AiChatPrefsOutcome {
        AiChatPrefsOutcome {
            customizations: self.ai_chat_prefs.get_customizations(),
            memories: self.ai_chat_prefs.get_memories(),
            skills: self.ai_chat_prefs.get_skills(),
            user_memory_dict_present: self.ai_chat_prefs.get_user_memory_dict().is_some(),
            pref_names: [
                USER_CUSTOMIZATION_ENABLED_PREF,
                USER_CUSTOMIZATIONS_PREF,
                USER_MEMORY_ENABLED_PREF,
                USER_MEMORIES_PREF,
                SKILLS_PREF,
            ],
            gate: Wave7Gate::NeedsOwnService,
        }
    }

    /// استعمال مهارة مساعد من الواجهة: تحديث آخر استعمال
    /// وقراءتها؛ غائبة بوابة typed.
    pub fn on_ai_chat_skill_used(&mut self, id: &str, now_micros: i64) -> Option<Skill> {
        if !self.ai_chat_prefs.update_skill_last_used(id, now_micros) {
            return None;
        }
        self.ai_chat_prefs.get_skill(id)
    }

    /// تعديل ذاكرة/تخصيصات مساعد من الإعدادات محليًا.
    pub fn on_ai_chat_memory_edited(
        &mut self,
        old_memory: Option<&str>,
        new_memory: Option<&str>,
        reset_customizations: bool,
    ) -> AiChatPrefsOutcome {
        match (old_memory, new_memory) {
            (Some(old), Some(new)) if self.ai_chat_prefs.has_memory(old) => {
                self.ai_chat_prefs.update_memory(old, new);
            }
            (Some(old), None) => self.ai_chat_prefs.delete_memory(old),
            (None, None) => self.ai_chat_prefs.delete_all_memories(),
            _ => {}
        }
        if reset_customizations {
            self.ai_chat_prefs.reset_customizations();
        }
        self.ai_chat_prefs_outcome()
    }

    /// تحديث/حذف مهارة مساعد من الإعدادات محليًا.
    pub fn on_ai_chat_skill_edited(
        &mut self,
        id: &str,
        shortcut: Option<&str>,
        prompt: Option<&str>,
    ) -> bool {
        match (shortcut, prompt) {
            (Some(shortcut), Some(prompt)) => {
                self.ai_chat_prefs.update_skill(id, shortcut, prompt, None)
            }
            _ => {
                let existed = self.ai_chat_prefs.get_skill(id).is_some();
                self.ai_chat_prefs.delete_skill(id);
                existed
            }
        }
    }
}

impl ProfileWave7 {
    /// حدث حفظ محادثة مساعد (موجة 11ب): تحويل أحداثها
    /// لشكل التخزين بقرار `proto_conversion` عبر مستهلك
    /// الموجة؛ خدمة النماذج بوابتها خدمتنا.
    pub fn on_ai_chat_events_persisted(
        &mut self,
        web_sources: &onyx_rust_ai_chat::proto_conversion::WebSourcesEvent,
        tool_use: &onyx_rust_ai_chat::proto_conversion::ToolUseEvent,
        inline_search: &onyx_rust_ai_chat::proto_conversion::InlineSearchEvent,
        skill: &onyx_rust_ai_chat::proto_conversion::SkillEntry,
    ) -> crate::profile_wave11b::AiChatPersistOutcome {
        self.wave11b
            .on_ai_chat_events_persisted(web_sources, tool_use, inline_search, skill)
    }
}
