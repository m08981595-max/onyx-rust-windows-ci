use super::*;

/// خدمة البروفايل للجزر الباقية: حالة واحدة وأحداث
/// مرتبة ونتائج typed لكل حدث متصفح/واجهة.
#[derive(Debug)]
pub struct ProfileRemaining {
    pub(crate) config: ProfileRemainingConfig,
    pub(crate) prefs: BTreeMap<String, RemainingPrefValue>,
    pub(crate) events: Vec<RemainingEvent>,
    pub(crate) next_event_sequence: u64,
    pub(crate) playlist_items: Vec<PlaylistItem>,
    pub(crate) fingerprinting_rules: Vec<OwnedContentRule>,
    pub(crate) webcompat_rules: Vec<OwnedContentRule>,
    pub(crate) cosmetic_rules: Vec<OwnedCosmeticRule>,
    pub(crate) safebrowsing_verdicts: BTreeMap<String, SafeBrowsingVerdict>,
    pub(crate) translate: GoogleTranslateConfig,
    pub(crate) pending_translate_billed_chars: u64,
    pub(crate) current_version: String,
    pub(crate) last_update_sequence: u64,
    pub(crate) pending_update: Option<(String, u64)>,
    pub(crate) ai_chat_custom_model: Option<AiChatCustomModel>,
}

impl Default for ProfileRemaining {
    fn default() -> Self {
        Self::new(ProfileRemainingConfig::default())
    }
}

impl ProfileRemaining {
    /// إنشاء الخدمة: تسجيل prefs Tor بخططها المترجمة
    /// (local-state ثم profile ثم migration) وتهيئة prefs
    /// مساعد AI المحافظة، بلا شبكة وبلا وجهات Brave.
    pub fn new(config: ProfileRemainingConfig) -> Self {
        let mut service = Self {
            current_version: config.current_version.clone(),
            last_update_sequence: config.last_update_sequence,
            config,
            prefs: BTreeMap::new(),
            events: Vec::new(),
            next_event_sequence: 1,
            playlist_items: Vec::new(),
            fingerprinting_rules: Vec::new(),
            webcompat_rules: Vec::new(),
            cosmetic_rules: Vec::new(),
            safebrowsing_verdicts: BTreeMap::new(),
            translate: GoogleTranslateConfig::default(),
            pending_translate_billed_chars: 0,
            pending_update: None,
            ai_chat_custom_model: None,
        };
        service.register_tor_prefs(LOCAL_STATE_PREF_REGISTRATIONS);
        service.register_tor_prefs(PROFILE_PREF_REGISTRATIONS);
        service.register_tor_prefs(PROFILE_PREF_REGISTRATIONS_FOR_MIGRATION);
        service.register_ai_chat_defaults();
        service
    }

    pub(crate) fn record(&mut self, kind: RemainingEventKind) {
        let sequence = self.next_event_sequence;
        self.next_event_sequence += 1;
        self.events.push(RemainingEvent { sequence, kind });
    }

    /// الأحداث المسجلة بترتيبها منذ آخر استهلاك.
    pub fn events(&self) -> &[RemainingEvent] {
        &self.events
    }

    /// استهلاك الأحداث المسجلة وإفراغ الطابور.
    pub fn drain_events(&mut self) -> Vec<RemainingEvent> {
        std::mem::take(&mut self.events)
    }

    pub(crate) fn register_tor_prefs(&mut self, plan: &[TorPrefRegistration]) {
        for registration in plan {
            let (name, default) = match *registration {
                TorPrefRegistration::Boolean { name, default } => {
                    (name, RemainingPrefValue::Bool(default))
                }
                TorPrefRegistration::Dictionary { name } => {
                    (name, RemainingPrefValue::Dict(Vec::new()))
                }
                // افتراضي الوقت في الأصل `base::Time()` فارغ.
                TorPrefRegistration::Time { name } => (name, RemainingPrefValue::Null),
                TorPrefRegistration::String { name, default } => {
                    (name, RemainingPrefValue::String(default.to_string()))
                }
                TorPrefRegistration::Integer { name, default } => {
                    (name, RemainingPrefValue::Int(i64::from(default)))
                }
            };
            self.prefs.entry(name.to_string()).or_insert(default);
        }
    }

    pub(crate) fn register_ai_chat_defaults(&mut self) {
        let defaults: [(&str, RemainingPrefValue); 16] = [
            (
                ENABLED_BY_POLICY,
                RemainingPrefValue::Bool(self.config.ai_chat_enabled_by_policy),
            ),
            (AI_CHAT_STORAGE_ENABLED, RemainingPrefValue::Bool(false)),
            (
                AI_CHAT_AUTOCOMPLETE_PROVIDER_ENABLED,
                RemainingPrefValue::Bool(false),
            ),
            (AI_CHAT_CONTEXT_MENU_ENABLED, RemainingPrefValue::Bool(true)),
            (AI_CHAT_SHOW_TOOLBAR_BUTTON, RemainingPrefValue::Bool(true)),
            (
                AI_CHAT_TOOLBAR_BUTTON_OPENS_FULL_PAGE,
                RemainingPrefValue::Bool(false),
            ),
            (
                AI_CHAT_TAB_ORGANIZATION_ENABLED,
                RemainingPrefValue::Bool(false),
            ),
            (
                AI_CHAT_TAB_ORGANIZATION_SEND_PAGE_CONTENT,
                RemainingPrefValue::Bool(false),
            ),
            (
                AI_CHAT_USER_CUSTOMIZATION_ENABLED,
                RemainingPrefValue::Bool(false),
            ),
            (AI_CHAT_USER_MEMORY_ENABLED, RemainingPrefValue::Bool(false)),
            (
                AI_CHAT_OLLAMA_FETCH_ENABLED,
                RemainingPrefValue::Bool(false),
            ),
            (
                AI_CHAT_WORKSPACE_CREATION_ENABLED,
                RemainingPrefValue::Bool(false),
            ),
            (NTP_INPUT_DAY_ZERO_ENABLED, RemainingPrefValue::Bool(false)),
            (
                USER_DISMISSED_PREMIUM_PROMPT,
                RemainingPrefValue::Bool(false),
            ),
            (
                USER_DISMISSED_STORAGE_NOTICE,
                RemainingPrefValue::Bool(false),
            ),
            (AI_CHAT_SKILLS, RemainingPrefValue::StringList(Vec::new())),
        ];
        for (name, value) in defaults {
            self.prefs.entry(name.to_string()).or_insert(value);
        }
    }

    pub(crate) fn pref_bool(&self, name: &str) -> bool {
        self.prefs
            .get(name)
            .and_then(RemainingPrefValue::as_bool)
            .unwrap_or(false)
    }

    pub(crate) fn set_pref(&mut self, name: &str, value: RemainingPrefValue) {
        self.prefs.insert(name.to_string(), value);
    }

    /// تصدير prefs للحفظ عند المضيف؛ مواد الاعتماد لا
    /// توجد هنا أصلًا فلا تخرج، ومهجور Tor لا يُصدَّر.
    pub fn export_prefs(&self) -> BTreeMap<String, RemainingPrefValue> {
        self.prefs
            .iter()
            .filter(|(name, _)| {
                !AI_CHAT_SENSITIVE_PREFS.contains(&name.as_str())
                    && name.as_str() != OBSOLETE_ONION_ONLY_IN_TOR_WINDOWS
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }

    /// استيراد prefs محفوظة: أسماء الجزر المعروفة فقط،
    /// والحساسة وAndroid-على-غير-Android مرفوضة ومسمّاة
    /// في النتيجة، والباقي يُطبَّق. يرجع المرفوضات.
    pub fn import_prefs(&mut self, imported: BTreeMap<String, RemainingPrefValue>) -> Vec<String> {
        let mut rejected = Vec::new();
        for (name, value) in imported {
            if AI_CHAT_SENSITIVE_PREFS.contains(&name.as_str())
                || (!self.config.is_android && AI_CHAT_ANDROID_ONLY_PREFS.contains(&name.as_str()))
                || !self.is_known_pref(&name)
            {
                rejected.push(name);
                continue;
            }
            self.prefs.insert(name, value);
        }
        rejected
    }

    pub(crate) fn is_known_pref(&self, name: &str) -> bool {
        ALL_PREF_NAMES.contains(&name)
            || [
                TOR_DISABLED,
                BRIDGES_CONFIG,
                BUILTIN_BRIDGES_REQUEST_TIME,
                CUSTOM_PROXY_ADDRESS,
                CUSTOM_PROXY_PORT,
                AUTO_ONION_REDIRECT,
                OBSOLETE_ONION_ONLY_IN_TOR_WINDOWS,
            ]
            .contains(&name)
    }
}
