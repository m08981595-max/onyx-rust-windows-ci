//! ProfileTalk — خدمة Talk لبروفايل واحد عندنا: تصل
//! جزيرتي `brave_talk_api` و`buildflags` من `crates/talk`
//! بحالة بروفايل وأحداث ونتائج typed، على نمط بقية
//! `profile_*`.
//!
//! حدود صريحة وبوابة صريحة: خدمة المكالمات في الأصل
//! خادم Brave وليست في السورس؛ لا وجهة Brave ولا مفاتيحها
//! هنا أبدًا، والافتراضي مغلق. لا تُفتح البوابة إلا
//! باجتماع كل الشروط: buildflag مفعّل، وموافقة مستخدم
//! صريحة (opt-in)، وبروفايل غير Tor، ونقطة خادمنا نحن
//! مضبوطة من المضيف (تُرفض نطاقات Brave صراحة). حتى عند
//! الفتح لا شبكة هنا: النتيجة نية جلسة typed ينفذها
//! المضيف، فلا يُدّعى اتصال لم يحدث. دلالة
//! `braveTalk.isSupported` الأصلية (true خارج Tor بلا
//! فحص سياسة) محفوظة كما هي في [`ProfileTalk::api_is_supported`]
//! وبوابتنا طبقة فوقها لا تعديل لها.

use onyx_rust_talk::brave_talk_api::{
    brave_talk_is_supported_run, brave_talk_supported_initial_data, BraveTalkIsSupportedResponse,
    Profile, BRAVE_TALK_API_CHANNEL, BRAVE_TALK_API_CONTEXTS, BRAVE_TALK_API_DEPENDENCIES,
    BRAVE_TALK_API_MATCHES, BRAVE_TALK_API_NAMESPACE, BRAVE_TALK_IS_SUPPORTED_FUNCTION_NAME,
    NOT_AVAILABLE_IN_TOR_PROFILE_ERROR,
};
use onyx_rust_talk::buildflags::{
    enable_brave_talk_default, ENABLE_BRAVE_TALK, IS_BRAVE_ORIGIN_BRANDED_DEFAULT,
};

/// مدخلات حد الربط عند إنشاء خدمة Talk للبروفايل: براندنج
/// البناء (مصدر اشتقاق buildflag) وحالة Tor كما يعرفها
/// المضيف، بلا قيم مخترعة وبلا نقطة خادم افتراضية.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileTalkConfig {
    /// `is_brave_origin_branded` لبنائنا؛ افتراضيه من
    /// الجزيرة `IS_BRAVE_ORIGIN_BRANDED_DEFAULT`.
    pub is_origin_branded: bool,
    pub is_tor_profile: bool,
}

impl Default for ProfileTalkConfig {
    fn default() -> Self {
        Self {
            is_origin_branded: IS_BRAVE_ORIGIN_BRANDED_DEFAULT,
            is_tor_profile: false,
        }
    }
}

/// بيانات توفر API الإضافات كما في الجزيرة حرفيًا، للعرض/
/// التسجيل عند حد الربط.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TalkApiMetadata {
    pub namespace: &'static str,
    pub is_supported_function_name: &'static str,
    pub channel: &'static str,
    pub contexts: [&'static str; 1],
    pub dependencies: [&'static str; 0],
    pub matches: [&'static str; 1],
}

/// سبب إغلاق بوابة Talk؛ أول سبب بترتيب الفحص.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TalkGateBlocked {
    /// buildflag معطّل لهذا البناء.
    BuildDisabled,
    /// بروفايل Tor (نص خطأ الأصل في النتيجة).
    TorProfile,
    /// لا موافقة مستخدم صريحة بعد.
    NotOptedIn,
    /// لا خادم Talk مقابل عندنا مضبوط بعد.
    NoOwnServerConfigured,
}

/// لقطة بوابة Talk بكل شروطها، حتى لا يُخمَّن سبب الإغلاق.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TalkGateSnapshot {
    /// `ENABLE_BRAVE_TALK` الافتراضي من الجزيرة.
    pub default_buildflag_enabled: bool,
    /// اشتقاق البناء الحالي `!is_origin_branded`.
    pub build_enabled: bool,
    pub is_origin_branded: bool,
    pub is_tor_profile: bool,
    pub user_opted_in: bool,
    pub own_server_configured: bool,
    /// اجتماع كل الشروط.
    pub available: bool,
    pub blocked_reason: Option<TalkGateBlocked>,
}

/// حدث بروفايل تستقبله الخدمة من المضيف/المستخدم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileTalkEvent {
    /// موافقة/سحب موافقة صريحة؛ التفعيل بلا إقرار صريح
    /// يُرفض، والسحب ينهي أي جلسة مهيأة.
    SetOptIn {
        opted_in: bool,
        explicit_consent: bool,
    },
    /// تغيّر حالة Tor للبروفايل من المضيف؛ الدخول في Tor
    /// ينهي أي جلسة مهيأة.
    SetTorProfile { is_tor: bool },
    /// ضبط نقطة خادمنا نحن (https فقط، بلا بيانات اعتماد
    /// في الرابط، ونطاقات Brave مرفوضة صراحة).
    ConfigureOwnServer { endpoint: String },
    /// إزالة نقطة الخادم وإنهاء أي جلسة مهيأة.
    ClearOwnServer,
    /// تهيئة نية جلسة لغرفة بمعرّف slug؛ التنفيذ الشبكي
    /// عند المضيف، لا اتصال هنا.
    PrepareSession { room_id: String },
    /// إنهاء الجلسة المهيأة الحالية.
    EndSession,
    /// إغلاق البروفايل؛ بعده تُرفض الأحداث.
    ProfileClosed,
}

/// أخطاء الخدمة typed — فشل مغلق بلا بديل صامت.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProfileTalkError {
    ExplicitConsentRequired,
    GateBlocked(TalkGateBlocked),
    /// نقطة خادم بصيغة مرفوضة (غير https/بيانات اعتماد/
    /// مضيف غير صالح).
    InvalidOwnServerEndpoint,
    /// وجهة Brave ممنوعة: مقابلنا فقط.
    BraveDestinationForbidden,
    /// معرّف غرفة غير slug صالح.
    InvalidRoomId,
    SessionAlreadyActive,
    NoActiveSession,
    ProfileClosed,
}

/// نية جلسة مهيأة typed: وجهة خادمنا وغرفتها، بلا أي
/// ادعاء اتصال؛ المضيف وحده ينفذ الشبكة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalkSessionIntent {
    pub endpoint: String,
    pub room_id: String,
    /// رقم الجلسة التسلسلي في هذا البروفايل.
    pub session_number: u64,
}

/// نتيجة حدث ناجح typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileTalkOutcome {
    OptInChanged {
        opted_in: bool,
        gate: TalkGateSnapshot,
    },
    TorProfileChanged {
        is_tor: bool,
        gate: TalkGateSnapshot,
    },
    OwnServerConfigured {
        gate: TalkGateSnapshot,
    },
    OwnServerCleared {
        gate: TalkGateSnapshot,
    },
    SessionPrepared(TalkSessionIntent),
    SessionEnded {
        room_id: String,
    },
    Closed,
}

/// حد طبقة Chromium عندنا لدلالة `isSupported` الأصلية:
/// حالة Tor فقط كما في trait الجزيرة.
struct ShellTalkProfile {
    is_tor: bool,
}

impl Profile for ShellTalkProfile {
    fn is_tor(&self) -> bool {
        self.is_tor
    }
}

/// خدمة Talk بروفايل واحد: بوابة صريحة وحالة محلية
/// وأحداث ونتائج typed، بلا وجهات/مفاتيح Brave.
#[derive(Debug)]
pub struct ProfileTalk {
    config: ProfileTalkConfig,
    closed: bool,
    user_opted_in: bool,
    own_server_endpoint: Option<String>,
    active_session: Option<TalkSessionIntent>,
    sessions_prepared: u64,
    events: Vec<ProfileTalkEvent>,
}

impl Default for ProfileTalk {
    fn default() -> Self {
        Self::new(ProfileTalkConfig::default())
    }
}

impl ProfileTalk {
    pub fn new(config: ProfileTalkConfig) -> Self {
        Self {
            config,
            closed: false,
            // مغلق افتراضيًا حتى موافقة صريحة وخادمنا.
            user_opted_in: false,
            own_server_endpoint: None,
            active_session: None,
            sessions_prepared: 0,
            events: Vec::new(),
        }
    }

    pub fn api_metadata() -> TalkApiMetadata {
        TalkApiMetadata {
            namespace: BRAVE_TALK_API_NAMESPACE,
            is_supported_function_name: BRAVE_TALK_IS_SUPPORTED_FUNCTION_NAME,
            channel: BRAVE_TALK_API_CHANNEL,
            contexts: BRAVE_TALK_API_CONTEXTS,
            dependencies: BRAVE_TALK_API_DEPENDENCIES,
            matches: BRAVE_TALK_API_MATCHES,
        }
    }

    /// دلالة `braveTalk.isSupported` الأصلية حرفيًا عبر
    /// جزيرة الـAPI: خطأ في Tor و`true` خارجه، بلا فحص
    /// بوابتنا (البوابة طبقة فوقها في [`Self::gate`]).
    pub fn api_is_supported(&self) -> BraveTalkIsSupportedResponse {
        brave_talk_is_supported_run(&ShellTalkProfile {
            is_tor: self.config.is_tor_profile,
        })
    }

    /// نص خطأ الأصل الحرفي لبروفايل Tor، للعرض عند
    /// إغلاق البوابة بهذا السبب.
    pub fn tor_profile_error() -> &'static str {
        NOT_AVAILABLE_IN_TOR_PROFILE_ERROR
    }

    /// قرار بيانات NTP الأولية من الجزيرة: غياب الـAPI
    /// يعني `false` دون استدعاء.
    pub fn initial_data_supported(is_supported_result: Option<bool>) -> bool {
        brave_talk_supported_initial_data(is_supported_result)
    }

    /// بوابة Talk الصريحة بكل شروطها وسبب إغلاقها الأول.
    pub fn gate(&self) -> TalkGateSnapshot {
        let build_enabled = enable_brave_talk_default(self.config.is_origin_branded);
        let blocked_reason = if !build_enabled {
            Some(TalkGateBlocked::BuildDisabled)
        } else if self.config.is_tor_profile {
            Some(TalkGateBlocked::TorProfile)
        } else if !self.user_opted_in {
            Some(TalkGateBlocked::NotOptedIn)
        } else if self.own_server_endpoint.is_none() {
            Some(TalkGateBlocked::NoOwnServerConfigured)
        } else {
            None
        };
        TalkGateSnapshot {
            default_buildflag_enabled: ENABLE_BRAVE_TALK,
            build_enabled,
            is_origin_branded: self.config.is_origin_branded,
            is_tor_profile: self.config.is_tor_profile,
            user_opted_in: self.user_opted_in,
            own_server_configured: self.own_server_endpoint.is_some(),
            available: blocked_reason.is_none(),
            blocked_reason,
        }
    }

    pub fn active_session(&self) -> Option<&TalkSessionIntent> {
        self.active_session.as_ref()
    }

    pub fn sessions_prepared(&self) -> u64 {
        self.sessions_prepared
    }

    /// أحداث ناجحة منذ آخر سحب.
    pub fn drain_events(&mut self) -> Vec<ProfileTalkEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn handle_event(
        &mut self,
        event: ProfileTalkEvent,
    ) -> Result<ProfileTalkOutcome, ProfileTalkError> {
        if self.closed {
            return Err(ProfileTalkError::ProfileClosed);
        }
        let outcome = match &event {
            ProfileTalkEvent::SetOptIn {
                opted_in,
                explicit_consent,
            } => {
                if *opted_in && !explicit_consent {
                    return Err(ProfileTalkError::ExplicitConsentRequired);
                }
                self.user_opted_in = *opted_in;
                if !opted_in {
                    self.active_session = None;
                }
                ProfileTalkOutcome::OptInChanged {
                    opted_in: *opted_in,
                    gate: self.gate(),
                }
            }
            ProfileTalkEvent::SetTorProfile { is_tor } => {
                self.config.is_tor_profile = *is_tor;
                if *is_tor {
                    self.active_session = None;
                }
                ProfileTalkOutcome::TorProfileChanged {
                    is_tor: *is_tor,
                    gate: self.gate(),
                }
            }
            ProfileTalkEvent::ConfigureOwnServer { endpoint } => {
                self.own_server_endpoint = Some(validate_own_server_endpoint(endpoint)?);
                ProfileTalkOutcome::OwnServerConfigured { gate: self.gate() }
            }
            ProfileTalkEvent::ClearOwnServer => {
                self.own_server_endpoint = None;
                self.active_session = None;
                ProfileTalkOutcome::OwnServerCleared { gate: self.gate() }
            }
            ProfileTalkEvent::PrepareSession { room_id } => {
                if let Some(reason) = self.gate().blocked_reason {
                    return Err(ProfileTalkError::GateBlocked(reason));
                }
                if self.active_session.is_some() {
                    return Err(ProfileTalkError::SessionAlreadyActive);
                }
                let room_id = validate_room_id(room_id).ok_or(ProfileTalkError::InvalidRoomId)?;
                self.sessions_prepared += 1;
                let intent = TalkSessionIntent {
                    endpoint: self
                        .own_server_endpoint
                        .clone()
                        .expect("gate open implies own server configured"),
                    room_id,
                    session_number: self.sessions_prepared,
                };
                self.active_session = Some(intent.clone());
                ProfileTalkOutcome::SessionPrepared(intent)
            }
            ProfileTalkEvent::EndSession => {
                let Some(session) = self.active_session.take() else {
                    return Err(ProfileTalkError::NoActiveSession);
                };
                ProfileTalkOutcome::SessionEnded {
                    room_id: session.room_id,
                }
            }
            ProfileTalkEvent::ProfileClosed => {
                self.closed = true;
                self.active_session = None;
                ProfileTalkOutcome::Closed
            }
        };
        self.events.push(event);
        Ok(outcome)
    }
}

/// نقطة خادمنا نحن: https فقط، مضيف صالح الشكل، بلا
/// بيانات اعتماد/استعلام/جزء في الرابط، ونطاقات Brave
/// (وما تحتها) ممنوعة صراحة حتى لا تتسرب وجهتهم.
fn validate_own_server_endpoint(raw: &str) -> Result<String, ProfileTalkError> {
    let endpoint = raw.trim();
    let Some(rest) = endpoint.strip_prefix("https://") else {
        return Err(ProfileTalkError::InvalidOwnServerEndpoint);
    };
    if rest.contains('@') || rest.contains('?') || rest.contains('#') {
        return Err(ProfileTalkError::InvalidOwnServerEndpoint);
    }
    let host_port = rest.split('/').next().unwrap_or_default();
    let host = host_port.split(':').next().unwrap_or_default();
    if host.is_empty()
        || host.starts_with('.')
        || host.ends_with('.')
        || host.contains("..")
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        || !(host.contains('.') || host == "localhost")
    {
        return Err(ProfileTalkError::InvalidOwnServerEndpoint);
    }
    let host_lower = host.to_ascii_lowercase();
    if host_lower == "brave.com" || host_lower.ends_with(".brave.com") {
        return Err(ProfileTalkError::BraveDestinationForbidden);
    }
    Ok(endpoint.to_string())
}

/// معرّف غرفة slug: 3..=64 من أحرف صغيرة/أرقام/`-`/`_`،
/// يبدأ بحرف أو رقم.
fn validate_room_id(raw: &str) -> Option<String> {
    let room_id = raw.trim();
    if room_id.len() < 3 || room_id.len() > 64 {
        return None;
    }
    let mut chars = room_id.chars();
    if !chars.next()?.is_ascii_alphanumeric() {
        return None;
    }
    if !room_id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return None;
    }
    Some(room_id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_gate(service: &mut ProfileTalk) {
        service
            .handle_event(ProfileTalkEvent::SetOptIn {
                opted_in: true,
                explicit_consent: true,
            })
            .unwrap();
        service
            .handle_event(ProfileTalkEvent::ConfigureOwnServer {
                endpoint: "https://talk.onyx.example".into(),
            })
            .unwrap();
    }

    #[test]
    fn gate_is_closed_by_default_without_own_server() {
        let mut service = ProfileTalk::default();
        let gate = service.gate();
        assert!(gate.default_buildflag_enabled);
        assert!(gate.build_enabled);
        assert!(!gate.available);
        assert_eq!(gate.blocked_reason, Some(TalkGateBlocked::NotOptedIn));
        // حتى بعد الموافقة يبقى مغلقًا بلا خادمنا.
        service
            .handle_event(ProfileTalkEvent::SetOptIn {
                opted_in: true,
                explicit_consent: true,
            })
            .unwrap();
        assert_eq!(
            service.gate().blocked_reason,
            Some(TalkGateBlocked::NoOwnServerConfigured)
        );
        assert_eq!(
            service.handle_event(ProfileTalkEvent::PrepareSession {
                room_id: "room-1".into(),
            }),
            Err(ProfileTalkError::GateBlocked(
                TalkGateBlocked::NoOwnServerConfigured
            ))
        );
    }

    #[test]
    fn opt_in_requires_explicit_consent() {
        let mut service = ProfileTalk::default();
        assert_eq!(
            service.handle_event(ProfileTalkEvent::SetOptIn {
                opted_in: true,
                explicit_consent: false,
            }),
            Err(ProfileTalkError::ExplicitConsentRequired)
        );
        assert!(!service.gate().user_opted_in);
    }

    #[test]
    fn brave_destinations_are_forbidden() {
        let mut service = ProfileTalk::default();
        for endpoint in [
            "https://talk.brave.com",
            "https://brave.com/talk",
            "https://sub.talk.brave.com/room",
        ] {
            assert_eq!(
                service.handle_event(ProfileTalkEvent::ConfigureOwnServer {
                    endpoint: endpoint.into(),
                }),
                Err(ProfileTalkError::BraveDestinationForbidden),
                "{endpoint}"
            );
        }
        for endpoint in [
            "http://talk.onyx.example",
            "https://user:pass@talk.onyx.example",
            "https://talk.onyx.example/?token=x",
            "https://nodot",
        ] {
            assert_eq!(
                service.handle_event(ProfileTalkEvent::ConfigureOwnServer {
                    endpoint: endpoint.into(),
                }),
                Err(ProfileTalkError::InvalidOwnServerEndpoint),
                "{endpoint}"
            );
        }
        assert!(!service.gate().own_server_configured);
    }

    #[test]
    fn open_gate_prepares_typed_session_intent_only() {
        let mut service = ProfileTalk::default();
        open_gate(&mut service);
        assert!(service.gate().available);
        let outcome = service
            .handle_event(ProfileTalkEvent::PrepareSession {
                room_id: "team-room_1".into(),
            })
            .unwrap();
        assert_eq!(
            outcome,
            ProfileTalkOutcome::SessionPrepared(TalkSessionIntent {
                endpoint: "https://talk.onyx.example".into(),
                room_id: "team-room_1".into(),
                session_number: 1,
            })
        );
        assert_eq!(
            service.handle_event(ProfileTalkEvent::PrepareSession {
                room_id: "other-room".into(),
            }),
            Err(ProfileTalkError::SessionAlreadyActive)
        );
        assert_eq!(
            service.handle_event(ProfileTalkEvent::EndSession),
            Ok(ProfileTalkOutcome::SessionEnded {
                room_id: "team-room_1".into(),
            })
        );
        assert_eq!(
            service.handle_event(ProfileTalkEvent::PrepareSession {
                room_id: "Bad Room!".into(),
            }),
            Err(ProfileTalkError::InvalidRoomId)
        );
    }

    #[test]
    fn tor_and_origin_branding_close_gate_and_api_semantics_hold() {
        let mut tor = ProfileTalk::new(ProfileTalkConfig {
            is_tor_profile: true,
            ..Default::default()
        });
        assert_eq!(
            tor.api_is_supported(),
            BraveTalkIsSupportedResponse::Error(NOT_AVAILABLE_IN_TOR_PROFILE_ERROR)
        );
        open_gate(&mut tor);
        assert_eq!(tor.gate().blocked_reason, Some(TalkGateBlocked::TorProfile));

        let normal = ProfileTalk::default();
        assert_eq!(
            normal.api_is_supported(),
            BraveTalkIsSupportedResponse::WithArguments(true)
        );
        assert!(!ProfileTalk::initial_data_supported(None));
        assert!(ProfileTalk::initial_data_supported(Some(true)));

        let mut branded = ProfileTalk::new(ProfileTalkConfig {
            is_origin_branded: true,
            ..Default::default()
        });
        open_gate(&mut branded);
        assert!(!branded.gate().build_enabled);
        assert_eq!(
            branded.gate().blocked_reason,
            Some(TalkGateBlocked::BuildDisabled)
        );
    }

    #[test]
    fn api_metadata_matches_island_and_opt_out_ends_session() {
        let metadata = ProfileTalk::api_metadata();
        assert_eq!(metadata.namespace, "braveTalk");
        assert_eq!(metadata.is_supported_function_name, "braveTalk.isSupported");
        assert_eq!(metadata.channel, "stable");
        assert_eq!(metadata.contexts, ["webui"]);
        assert!(metadata.dependencies.is_empty());
        assert_eq!(metadata.matches, ["chrome://newtab/*"]);

        let mut service = ProfileTalk::default();
        open_gate(&mut service);
        service
            .handle_event(ProfileTalkEvent::PrepareSession {
                room_id: "room-1".into(),
            })
            .unwrap();
        service
            .handle_event(ProfileTalkEvent::SetOptIn {
                opted_in: false,
                explicit_consent: false,
            })
            .unwrap();
        assert!(service.active_session().is_none());
        assert_eq!(
            service.handle_event(ProfileTalkEvent::EndSession),
            Err(ProfileTalkError::NoActiveSession)
        );
    }

    #[test]
    fn closed_profile_rejects_events() {
        let mut service = ProfileTalk::default();
        service
            .handle_event(ProfileTalkEvent::ProfileClosed)
            .unwrap();
        assert_eq!(
            service.handle_event(ProfileTalkEvent::ClearOwnServer),
            Err(ProfileTalkError::ProfileClosed)
        );
        assert_eq!(service.drain_events().len(), 1);
    }
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

impl crate::profile_store::PersistedProfileService for ProfileTalk {
    const SECTION: &'static str = "talk";

    fn export_persisted_state(&self) -> serde_json::Value {
        // موافقة المستخدم ونقطة خادمنا وعدّاد الجلسات؛
        // الجلسة النشطة والأحداث حالة جلسة، وإعدادات
        // البناء/Tor من المضيف عند كل إنشاء.
        serde_json::json!({
            "user_opted_in": self.user_opted_in,
            "own_server_endpoint": self.own_server_endpoint,
            "sessions_prepared": self.sessions_prepared,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_bool, state_u64};
        let mut applied = 0;
        if let Some(opted_in) = state_bool(state, "user_opted_in") {
            self.user_opted_in = opted_in;
            applied += 1;
        }
        if let Some(endpoint) = state.get("own_server_endpoint") {
            // إعادة تحقق كاملة: ملف مُلاعب به لا يزرع
            // وجهة Brave أو غير https.
            self.own_server_endpoint = endpoint
                .as_str()
                .and_then(|raw| validate_own_server_endpoint(raw).ok());
            applied += 1;
        }
        if let Some(count) = state_u64(state, "sessions_prepared") {
            self.sessions_prepared = count;
            applied += 1;
        }
        applied
    }
}
