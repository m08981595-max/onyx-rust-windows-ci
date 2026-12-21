use super::*;

impl ProfileRemaining {
    // ---- ai-chat/pref_names ----

    /// أسماء prefs مساعد AI كلها كما في الجزيرة المترجمة.
    pub fn ai_chat_pref_names() -> &'static [&'static str] {
        ALL_PREF_NAMES
    }

    /// قبول إخلاء مسؤولية مساعد AI: يُختم بوقته ويُغلق
    /// إشعار التخزين، وبدونه لا تخزين ولا ذاكرة مستخدم.
    pub fn accept_ai_chat_disclaimer(&mut self, at_unix: i64) -> AiChatStatus {
        self.set_pref(LAST_ACCEPTED_DISCLAIMER, RemainingPrefValue::Int(at_unix));
        self.set_pref(
            USER_DISMISSED_STORAGE_NOTICE,
            RemainingPrefValue::Bool(true),
        );
        self.record(RemainingEventKind::AiChatDisclaimerAccepted { at_unix });
        self.ai_chat_status()
    }

    /// كتابة pref مساعد AI بالاسم: الاسم يجب أن يكون من
    /// الجزيرة، وAndroid-فقط محجوب خارج Android، ومواد
    /// الاعتماد مرفوضة، وتفعيل التخزين/الذاكرة/إرسال
    /// محتوى الصفحة يلزمه قبول الإخلاء وسياسة مفعّلة.
    pub fn set_ai_chat_pref(
        &mut self,
        name: &str,
        value: RemainingPrefValue,
    ) -> Result<AiChatPrefOutcome, ProfileRemainingError> {
        if !ALL_PREF_NAMES.contains(&name) {
            return Err(ProfileRemainingError::UnknownPref(name.to_string()));
        }
        if AI_CHAT_SENSITIVE_PREFS.contains(&name) {
            return Err(ProfileRemainingError::SensitivePrefRefused(
                name.to_string(),
            ));
        }
        if !self.config.is_android && AI_CHAT_ANDROID_ONLY_PREFS.contains(&name) {
            return Err(ProfileRemainingError::AndroidOnlyPref(name.to_string()));
        }
        let enabling = value.as_bool() == Some(true);
        if enabling
            && matches!(
                name,
                AI_CHAT_STORAGE_ENABLED
                    | AI_CHAT_USER_MEMORY_ENABLED
                    | AI_CHAT_TAB_ORGANIZATION_SEND_PAGE_CONTENT
                    | AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED
            )
        {
            if !self.pref_bool(ENABLED_BY_POLICY) {
                return Err(ProfileRemainingError::AiChatDisabledByPolicy);
            }
            if self
                .prefs
                .get(LAST_ACCEPTED_DISCLAIMER)
                .and_then(RemainingPrefValue::as_int)
                .is_none()
            {
                return Err(ProfileRemainingError::DisclaimerNotAccepted);
            }
        }
        // إطفاء التخزين يُطفئ ذاكرة المستخدم معه: ذاكرة بلا
        // تخزين ادعاء كاذب.
        if name == AI_CHAT_STORAGE_ENABLED && value.as_bool() == Some(false) {
            self.set_pref(AI_CHAT_USER_MEMORY_ENABLED, RemainingPrefValue::Bool(false));
        }
        let outcome = AiChatPrefOutcome {
            name: name.to_string(),
            value: value.clone(),
        };
        self.set_pref(name, value);
        let static_name = ALL_PREF_NAMES
            .iter()
            .copied()
            .find(|candidate| *candidate == name)
            .unwrap_or(AI_CHAT_STORAGE_ENABLED);
        self.record(RemainingEventKind::AiChatPrefChanged { name: static_name });
        Ok(outcome)
    }

    /// عدّ حدث استعمال محليًا في عدّاد pref الخاص به مع
    /// ختم أول/آخر استعمال؛ لا رفع ولا مزامنة من هنا.
    pub fn record_ai_chat_usage(
        &mut self,
        kind: AiChatUsageKind,
        at_unix: i64,
    ) -> Result<i64, ProfileRemainingError> {
        if !self.pref_bool(ENABLED_BY_POLICY) {
            return Err(ProfileRemainingError::AiChatDisabledByPolicy);
        }
        let counter = kind.counter_pref();
        let total = self
            .prefs
            .get(counter)
            .and_then(RemainingPrefValue::as_int)
            .unwrap_or(0)
            + 1;
        self.set_pref(counter, RemainingPrefValue::Int(total));
        if self
            .prefs
            .get(AI_CHAT_P3A_FIRST_USAGE_TIME)
            .and_then(RemainingPrefValue::as_int)
            .is_none()
        {
            self.set_pref(
                AI_CHAT_P3A_FIRST_USAGE_TIME,
                RemainingPrefValue::Int(at_unix),
            );
        }
        self.set_pref(
            AI_CHAT_P3A_LAST_USAGE_TIME,
            RemainingPrefValue::Int(at_unix),
        );
        self.record(RemainingEventKind::AiChatUsageRecorded {
            counter_pref: counter,
            total,
        });
        Ok(total)
    }

    /// ضبط مهارات/تخصيصات/ذكريات/مشاركات مساعد AI محليًا
    /// بأسماء prefs الخاصة بها، بقوائم نصية منظفة.
    pub fn set_ai_chat_string_list(
        &mut self,
        name: &str,
        values: Vec<String>,
    ) -> Result<AiChatPrefOutcome, ProfileRemainingError> {
        if !matches!(
            name,
            AI_CHAT_SKILLS
                | AI_CHAT_USER_CUSTOMIZATIONS
                | AI_CHAT_USER_MEMORIES
                | AI_CHAT_CONVERSATION_SHARES
        ) {
            return Err(ProfileRemainingError::InvalidValue(
                "not an ai-chat string-list pref",
            ));
        }
        if name == AI_CHAT_USER_MEMORIES && !self.pref_bool(AI_CHAT_USER_MEMORY_ENABLED) {
            return Err(ProfileRemainingError::InvalidValue(
                "user memory is disabled",
            ));
        }
        let cleaned: Vec<String> = values
            .into_iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .collect();
        self.set_ai_chat_pref(name, RemainingPrefValue::StringList(cleaned))
    }

    /// لغة إملاء مساعد AI ووقت تخزين النماذج البعيدة
    /// المؤقت، بأسماء prefs الخاصة بهما.
    pub fn set_ai_chat_dictation_locale(
        &mut self,
        locale: &str,
    ) -> Result<AiChatPrefOutcome, ProfileRemainingError> {
        if locale.is_empty()
            || locale.len() > 35
            || !locale
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(ProfileRemainingError::InvalidValue("bad dictation locale"));
        }
        self.set_ai_chat_pref(
            AI_CHAT_DICTATION_LOCALE,
            RemainingPrefValue::String(locale.to_string()),
        )
    }

    pub fn mark_ai_chat_remote_models_cached(
        &mut self,
        at_unix: i64,
    ) -> Result<AiChatPrefOutcome, ProfileRemainingError> {
        self.set_ai_chat_pref(REMOTE_MODELS_CACHED_AT, RemainingPrefValue::Int(at_unix))
    }

    pub fn ai_chat_status(&self) -> AiChatStatus {
        AiChatStatus {
            enabled_by_policy: self.pref_bool(ENABLED_BY_POLICY),
            disclaimer_accepted_at: self
                .prefs
                .get(LAST_ACCEPTED_DISCLAIMER)
                .and_then(RemainingPrefValue::as_int),
            storage_enabled: self.pref_bool(AI_CHAT_STORAGE_ENABLED),
            autocomplete_provider_enabled: self.pref_bool(AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED),
            context_menu_enabled: self.pref_bool(AI_CHAT_CONTEXT_MENU_ENABLED),
            show_toolbar_button: self.pref_bool(AI_CHAT_SHOW_TOOLBAR_BUTTON),
            toolbar_button_opens_full_page: self.pref_bool(AI_CHAT_TOOLBAR_BUTTON_OPENS_FULL_PAGE),
            tab_organization_enabled: self.pref_bool(AI_CHAT_TAB_ORGANIZATION_ENABLED),
            tab_organization_send_page_content: self
                .pref_bool(AI_CHAT_TAB_ORGANIZATION_SEND_PAGE_CONTENT),
            user_customization_enabled: self.pref_bool(AI_CHAT_USER_CUSTOMIZATION_ENABLED),
            user_memory_enabled: self.pref_bool(AI_CHAT_USER_MEMORY_ENABLED),
            skills: self
                .prefs
                .get(AI_CHAT_SKILLS)
                .and_then(RemainingPrefValue::as_list)
                .map(<[String]>::to_vec)
                .unwrap_or_default(),
            ollama_fetch_enabled: self.pref_bool(AI_CHAT_OLLAMA_FETCH_ENABLED),
            workspace_creation_enabled: self.pref_bool(AI_CHAT_WORKSPACE_CREATION_ENABLED),
            ntp_input_day_zero_enabled: self.pref_bool(NTP_INPUT_DAY_ZERO_ENABLED),
            dictation_locale: self
                .prefs
                .get(AI_CHAT_DICTATION_LOCALE)
                .and_then(RemainingPrefValue::as_str)
                .map(str::to_string),
            remote_models_cached_at: self
                .prefs
                .get(REMOTE_MODELS_CACHED_AT)
                .and_then(RemainingPrefValue::as_int),
            user_dismissed_premium_prompt: self.pref_bool(USER_DISMISSED_PREMIUM_PROMPT),
            user_dismissed_storage_notice: self.pref_bool(USER_DISMISSED_STORAGE_NOTICE),
            known_pref_names: ALL_PREF_NAMES.len(),
        }
    }
}

impl ProfileRemaining {
    // ---- ai-chat/model_validator + tool_input_properties (موجة 10 C) ----

    /// ضبط نموذج المستخدم الخاص (BYOM) بتحقق الأصل
    /// حرفيًا: حجم السياق أولًا ثم نقطة النهاية (HTTPS
    /// أو localhost، أو IP خاص بعلم `kAllowPrivateIPs`
    /// من إعداد حد الربط). سياسة مطفأة تمنع، ووجهة
    /// Brave محجوبة صراحة فوق تحقق الأصل (local-only)،
    /// ولا مفتاح يُطلب أو يُحفظ هنا.
    pub fn configure_ai_chat_custom_model(
        &mut self,
        endpoint_scheme: &str,
        endpoint_host: &str,
        context_size: Option<i32>,
    ) -> Result<AiChatCustomModel, ProfileRemainingError> {
        if !self.pref_bool(ENABLED_BY_POLICY) {
            return Err(ProfileRemainingError::AiChatDisabledByPolicy);
        }
        if is_brave_destination(endpoint_host) {
            return Err(ProfileRemainingError::InvalidValue(
                "brave destination is blocked",
            ));
        }
        let options = CustomModelOptions {
            context_size,
            endpoint: UrlParts {
                is_valid: !endpoint_scheme.is_empty() && !endpoint_host.is_empty(),
                scheme: endpoint_scheme,
                host: endpoint_host,
                path: "/",
                fragment: "",
            },
        };
        match validate_custom_model_options(&options, self.config.ai_chat_allow_private_ips) {
            ModelValidationResult::Success => {}
            ModelValidationResult::InvalidContextSize => {
                return Err(ProfileRemainingError::InvalidValue(
                    "invalid custom model context size",
                ));
            }
            ModelValidationResult::InvalidUrl => {
                return Err(ProfileRemainingError::InvalidValue(
                    "invalid custom model endpoint",
                ));
            }
        }
        let model = AiChatCustomModel {
            endpoint_scheme: endpoint_scheme.to_string(),
            endpoint_host: endpoint_host.to_string(),
            context_size: context_size.unwrap_or(DEFAULT_CUSTOM_MODEL_CONTEXT_SIZE as i32),
        };
        self.ai_chat_custom_model = Some(model.clone());
        self.record(RemainingEventKind::AiChatCustomModelConfigured {
            context_size: model.context_size,
        });
        Ok(model)
    }

    pub fn ai_chat_custom_model(&self) -> Option<&AiChatCustomModel> {
        self.ai_chat_custom_model.as_ref()
    }

    /// إزالة النموذج الخاص؛ حدث يُسجل فقط إن وُجد فعلًا.
    pub fn clear_ai_chat_custom_model(&mut self) -> bool {
        let existed = self.ai_chat_custom_model.take().is_some();
        if existed {
            self.record(RemainingEventKind::AiChatCustomModelCleared);
        }
        existed
    }

    /// مخطط مدخلات ضبط النموذج الخاص مبنيًا ببناة
    /// `tool_input_properties` المترجمة، ليعرضه المضيف
    /// على الواجهة/الأداة كما هو بلا غلاف مخترع.
    pub fn ai_chat_custom_model_input_properties() -> DictValue {
        create_input_properties([
            (
                "endpoint_scheme".to_string(),
                string_property("Endpoint scheme", Some(&["https", "http"])),
            ),
            (
                "endpoint_host".to_string(),
                string_property("Endpoint host", None),
            ),
            (
                "context_size".to_string(),
                integer_property("Context size in tokens"),
            ),
            (
                "allow_private_ips".to_string(),
                boolean_property("Allow private IP endpoints"),
            ),
        ])
    }

    /// كتل محتوى رسالة مستخدم للنموذج الخاص ببناة
    /// `tool_utils`: نص دائمًا وصورة اختيارية بعده،
    /// بلا جلب ولا إرسال هنا.
    pub fn ai_chat_user_message_blocks<'a>(
        text: &str,
        image_url: Option<UrlParts<'a>>,
    ) -> Vec<ContentBlock<'a>> {
        let mut blocks = create_content_blocks_for_text(text);
        if let Some(image_url) = image_url {
            blocks.extend(create_content_blocks_for_image(image_url));
        }
        blocks
    }
}
