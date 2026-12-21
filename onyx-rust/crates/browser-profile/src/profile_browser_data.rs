//! ProfileBrowserData — طبقة browser/profiles و
//! browser/download وcomponents/history و
//! components/sessions عندنا: خدمة بروفايل تملك
//! قرارات browser-data المترجمة (مدير ملفات، أفاتار،
//! إشارات/تنزيلات Android، مزامنة تاريخ، محدّث عارض،
//! تنقّل جلسة مسلسل) وتستدعيها من أحداث إنشاء
//! البروفايل والتنزيل وحفظ/استعادة الجلسة.
//!
//! حدود صريحة: قلب Chromium للملفات/التاريخ/الجلسات
//! عند المحرك؛ هنا القرارات والحالة المحلية. لا
//! مزامنة Brave: متحكما التاريخ قرار شرط مسبق فقط
//! ولا نقل بيانات. استيراد/تصدير إشارات Android يمر
//! بطلب bridge محلي، ولا يُستدعى جسم النموذج الذي
//! يوقف بـassert إعادة التوجيه في الأصل.

use std::collections::HashMap;

use onyx_rust_browser_data::bookmarks_android::{
    get_bookmark_row_display_pref, BookmarkRowDisplayPref, BraveBookmarkDelegate,
};
use onyx_rust_browser_data::download_android::{
    can_auto_open_mime_type, is_visible_to_user, preference_or_default,
    use_no_dynamic_search_bar_background, OfflineItemVisibility,
    AUTOMATICALLY_OPEN_WHEN_POSSIBLE_DEFAULT, BRAVE_DOWNLOADS_AUTOMATICALLY_OPEN_WHEN_POSSIBLE,
    BRAVE_DOWNLOADS_DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE,
    DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE_DEFAULT,
};
use onyx_rust_browser_data::history_sync_controllers::{
    brave_history_delete_directives_get_precondition_state, brave_history_get_precondition_state,
    PreconditionState,
};
use onyx_rust_browser_data::profile_avatar::{
    dummy_callback, get_brave_guest_avatar_icon, AvatarDownloadResult,
    BraveProfileAvatarDownloader, GuestAvatarIcon,
};
use onyx_rust_browser_data::profile_manager::{
    do_final_init_steps, get_number_of_profiles, init_profile_user_prefs_steps,
    is_allowed_profile_path, load_profile_by_path_decision, media_router_sync_decision,
    migrate_https_upgrade_settings_decision, record_initial_p3a_values_decision,
    set_profile_as_last_used_delegates, DoFinalInitStep, HttpsMigrationAction,
    HttpsUpgradeControlType, InitProfileUserPrefsStep, LoadProfileDecision,
    MediaRouterSyncDecision, RecordInitialP3aDecision, K_AI_CHAT_AGENT_PROFILE_DIR,
    K_ENABLE_MEDIA_ROUTER_ON_RESTART, K_TOR_PROFILE_DIR, NON_PERSONAL_PROFILE_PREFS,
    WITHOUT_INIT_DO_FINAL_SERVICES_INIT,
};
use onyx_rust_browser_data::profile_util::{
    set_default_search_version, set_default_third_party_cookie_block_value, CookieControlsMode,
    ProfilePrefs, K_BRAVE_CURRENT_DATA_VERSION, K_BRAVE_DEFAULT_SEARCH_VERSION,
    K_BRAVE_FIRST_TRACKED_DATA_VERSION,
};
use onyx_rust_browser_data::renderer_updater_factory::{
    build_service_instance_decision, depends_on_brave_wallet_service_factory,
    get_for_profile_create, service_is_created_with_browser_context, BuildServiceDecision,
    ProfileSelection, PROFILE_SELECTIONS, SERVICE_NAME,
};
use onyx_rust_browser_data::serialized_navigation::{
    brave_restore_navigation_entry, brave_sanitize_navigation,
    brave_sanitize_page_state_for_pickle, brave_serialize_navigation_entry,
    restore_brave_scheme_as_chrome_scheme, RestoredContainerUrl, SanitizePageStateDecision,
    SerializeNavigationDecision, SerializedNavigation,
};

/// مدخلات حد الربط عند إنشاء بروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileBrowserDataConfig {
    pub is_new_profile: bool,
    pub is_android: bool,
    pub local_ai_build_enabled: bool,
    pub tor_build_enabled: bool,
    pub ai_chat_agent_profile_build_enabled: bool,
    pub brave_wallet_build_enabled: bool,
    pub containers_build_enabled: bool,
    pub containers_feature_enabled: bool,
    /// قيم Media Router كما يقرأها حد الربط.
    pub media_router_on_restart_is_default: bool,
    pub enable_media_router: bool,
    pub enable_media_router_on_restart: bool,
}

impl Default for ProfileBrowserDataConfig {
    fn default() -> Self {
        Self {
            is_new_profile: false,
            is_android: false,
            local_ai_build_enabled: false,
            tor_build_enabled: false,
            ai_chat_agent_profile_build_enabled: false,
            brave_wallet_build_enabled: false,
            containers_build_enabled: false,
            containers_feature_enabled: false,
            media_router_on_restart_is_default: true,
            enable_media_router: false,
            enable_media_router_on_restart: false,
        }
    }
}

/// نتيجة تهيئة prefs البروفايل بترتيب الأصل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileInitOutcome {
    pub steps: Vec<InitProfileUserPrefsStep>,
    pub media_router_decision: MediaRouterSyncDecision,
    pub default_search_version: i32,
    pub cookie_controls_default: Option<CookieControlsMode>,
    pub non_personal_prefs: [(&'static str, bool); 3],
    pub without_init_do_final_services_init: bool,
}

/// قرارات تنزيل Android لبروفايل واحد.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AndroidDownloadDecision {
    pub auto_open_pref_key: &'static str,
    pub progress_bubble_pref_key: &'static str,
    pub automatically_open_when_possible: bool,
    pub can_auto_open: bool,
    pub visible_to_user: bool,
    pub use_no_dynamic_search_bar_background: bool,
}

/// لقطة مصنع محدّث العارض للبروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RendererUpdaterSnapshot {
    pub service_name: &'static str,
    pub regular_selection: ProfileSelection,
    pub guest_selection: ProfileSelection,
    pub created_with_browser_context: bool,
    pub get_for_profile_create: bool,
    pub depends_on_wallet_factory: bool,
    pub build_decision: BuildServiceDecision,
}

#[derive(Default)]
struct LocalProfilePrefs {
    integers: HashMap<String, i32>,
    booleans: HashMap<String, bool>,
    cookie_default: Option<CookieControlsMode>,
}

impl ProfilePrefs for LocalProfilePrefs {
    fn find_preference_has_user_setting(&self, name: &str) -> bool {
        self.integers.contains_key(name)
    }
    fn get_integer(&self, name: &str) -> i32 {
        self.integers.get(name).copied().unwrap_or_default()
    }
    fn set_integer(&mut self, name: &str, value: i32) {
        self.integers.insert(name.to_string(), value);
    }
    fn set_default_cookie_controls_mode(&mut self, mode: CookieControlsMode) {
        self.cookie_default = Some(mode);
    }
}

#[derive(Default)]
struct LocalBookmarkDelegate {
    import_requests: usize,
    export_requests: usize,
}

impl BraveBookmarkDelegate for LocalBookmarkDelegate {
    fn import_bookmarks(&mut self) {
        // طلب bridge محلي؛ جسم النموذج في الأصل assert
        // إعادة توجيه ولا يُستدعى.
        self.import_requests += 1;
    }
    fn export_bookmarks(&mut self) {
        self.export_requests += 1;
    }
}

/// خدمة بيانات بروفايل واحد.
pub struct ProfileBrowserData {
    config: ProfileBrowserDataConfig,
    prefs: LocalProfilePrefs,
    bookmark_delegate: LocalBookmarkDelegate,
    bookmark_row_display_pref: Option<BookmarkRowDisplayPref>,
    download_prefs: HashMap<&'static str, bool>,
    avatar_downloader: Option<BraveProfileAvatarDownloader>,
    session_navigations: Vec<SerializedNavigation>,
    https_migration_actions: Vec<HttpsMigrationAction>,
}

impl std::fmt::Debug for ProfileBrowserData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileBrowserData")
            .field("is_new_profile", &self.config.is_new_profile)
            .field("session_navigations", &self.session_navigations.len())
            .finish_non_exhaustive()
    }
}

impl Default for ProfileBrowserData {
    fn default() -> Self {
        Self::new(ProfileBrowserDataConfig::default())
    }
}

impl ProfileBrowserData {
    pub fn new(config: ProfileBrowserDataConfig) -> Self {
        Self {
            config,
            prefs: LocalProfilePrefs::default(),
            bookmark_delegate: LocalBookmarkDelegate::default(),
            bookmark_row_display_pref: None,
            download_prefs: HashMap::new(),
            avatar_downloader: None,
            session_navigations: Vec::new(),
            https_migration_actions: Vec::new(),
        }
    }

    /// `InitProfileUserPrefs` بترتيب خطوات الأصل:
    /// مزامنة Media Router ثم إصدار البحث الافتراضي
    /// وقيمة حجب كوكيز الطرف الثالث.
    pub fn init_profile_user_prefs(&mut self) -> ProfileInitOutcome {
        let steps = init_profile_user_prefs_steps(
            self.config.is_android,
            self.config.local_ai_build_enabled,
        );
        let media_router_decision = media_router_sync_decision(
            self.config.is_android,
            self.config.media_router_on_restart_is_default,
            self.config.enable_media_router,
            self.config.enable_media_router_on_restart,
        );
        match media_router_decision {
            MediaRouterSyncDecision::CopyEnableToOnRestart(value) => {
                self.prefs
                    .booleans
                    .insert(K_ENABLE_MEDIA_ROUTER_ON_RESTART.to_string(), value);
            }
            MediaRouterSyncDecision::CopyOnRestartToEnable(value) => {
                self.config.enable_media_router = value;
            }
            MediaRouterSyncDecision::SkipOnAndroid => {}
        }
        set_default_search_version(&mut self.prefs, self.config.is_new_profile);
        set_default_third_party_cookie_block_value(&mut self.prefs);
        ProfileInitOutcome {
            steps,
            media_router_decision,
            default_search_version: self.prefs.get_integer(K_BRAVE_DEFAULT_SEARCH_VERSION),
            cookie_controls_default: self.prefs.cookie_default,
            non_personal_prefs: NON_PERSONAL_PROFILE_PREFS,
            without_init_do_final_services_init: WITHOUT_INIT_DO_FINAL_SERVICES_INIT,
        }
    }

    pub fn default_search_version(&self) -> i32 {
        self.prefs.get_integer(K_BRAVE_DEFAULT_SEARCH_VERSION)
    }

    pub fn search_data_versions(&self) -> (i32, i32) {
        (
            K_BRAVE_FIRST_TRACKED_DATA_VERSION,
            K_BRAVE_CURRENT_DATA_VERSION,
        )
    }

    /// عدّ الملفات بلا ملف وكيل الذكاء كما الأصل.
    pub fn number_of_profiles(
        &self,
        upstream_count: usize,
        ai_chat_agent_profile_exists: bool,
    ) -> usize {
        get_number_of_profiles(
            upstream_count,
            self.config.ai_chat_agent_profile_build_enabled,
            || ai_chat_agent_profile_exists,
        )
    }

    pub fn ai_chat_agent_profile_dir(&self) -> &'static str {
        K_AI_CHAT_AGENT_PROFILE_DIR
    }

    pub fn is_allowed_profile_path(
        &self,
        upstream_allowed: bool,
        user_data_dir_is_parent_of_path_dir: bool,
    ) -> bool {
        is_allowed_profile_path(upstream_allowed, user_data_dir_is_parent_of_path_dir)
    }

    pub fn load_profile_decision(&self, profile_path_base_name: &str) -> LoadProfileDecision {
        debug_assert_eq!(K_TOR_PROFILE_DIR, "Tor Profile");
        load_profile_by_path_decision(self.config.tor_build_enabled, profile_path_base_name)
    }

    pub fn set_profile_as_last_used_delegates(&self, last_active_is_ai_chat_agent: bool) -> bool {
        set_profile_as_last_used_delegates(
            self.config.ai_chat_agent_profile_build_enabled,
            last_active_is_ai_chat_agent,
        )
    }

    /// ترحيل إعدادات ترقية HTTPS بقرار الأصل، مع
    /// حفظ الأفعال المنفذة محليًا.
    #[allow(clippy::too_many_arguments)]
    pub fn migrate_https_upgrade_settings(
        &mut self,
        host_content_settings_map_present: bool,
        https_by_default_enabled: bool,
        https_only_mode_enabled: bool,
        transition_to_upstream_enabled: bool,
        https_upgrade_settings_migrated: bool,
        https_first_mode_service_present: bool,
        current_control_type: HttpsUpgradeControlType,
    ) -> Vec<HttpsMigrationAction> {
        let actions = migrate_https_upgrade_settings_decision(
            host_content_settings_map_present,
            https_by_default_enabled,
            https_only_mode_enabled,
            transition_to_upstream_enabled,
            https_upgrade_settings_migrated,
            https_first_mode_service_present,
            current_control_type,
        );
        self.https_migration_actions = actions.clone();
        actions
    }

    pub fn record_initial_p3a_decision(
        &self,
        brave_ads_build_enabled: bool,
        sponsored_prefs_registered: bool,
        is_regular_profile: bool,
    ) -> RecordInitialP3aDecision {
        record_initial_p3a_values_decision(
            brave_ads_build_enabled,
            sponsored_prefs_registered,
            is_regular_profile,
        )
    }

    /// خطوات `DoFinalInitForServices` بترتيب الأصل.
    #[allow(clippy::too_many_arguments)]
    pub fn do_final_init_steps(
        &self,
        do_final_services_init: bool,
        keyed_services_disabled_by_default: bool,
        ads_build_enabled: bool,
        rewards_build_enabled: bool,
        wallet_build_enabled: bool,
        use_gcm_from_platform: bool,
        gcm_channel_status_present: bool,
        request_otr_build_enabled: bool,
    ) -> Vec<DoFinalInitStep> {
        do_final_init_steps(
            do_final_services_init,
            keyed_services_disabled_by_default,
            ads_build_enabled,
            rewards_build_enabled,
            wallet_build_enabled,
            use_gcm_from_platform,
            || gcm_channel_status_present,
            request_otr_build_enabled,
            self.config.is_android,
        )
    }

    /// أفاتار البروفايل: بدء التنزيل يرد فارغًا فورًا
    /// كما Brave، وأيقونة الضيف رمزية عند حد الربط.
    pub fn start_avatar_download(&mut self, icon_index: usize) -> AvatarDownloadResult {
        let mut downloader = BraveProfileAvatarDownloader::new(icon_index);
        let result = downloader.start();
        dummy_callback(
            result.image_is_empty,
            &result.key,
            result.image_path_is_empty,
        );
        self.avatar_downloader = Some(downloader);
        result
    }

    pub fn guest_avatar_icon(&self) -> GuestAvatarIcon {
        get_brave_guest_avatar_icon()
    }

    /// إشارات Android: تفضيل عرض الصفوف وطلبات
    /// استيراد/تصدير عبر delegate المحلي.
    pub fn bookmark_row_display_pref(&self) -> BookmarkRowDisplayPref {
        get_bookmark_row_display_pref(self.bookmark_row_display_pref)
    }

    pub fn set_bookmark_row_display_pref(&mut self, pref: Option<BookmarkRowDisplayPref>) {
        self.bookmark_row_display_pref = pref;
    }

    pub fn request_bookmark_import_export(&mut self) -> (usize, usize) {
        self.bookmark_delegate.import_bookmarks();
        self.bookmark_delegate.export_bookmarks();
        (
            self.bookmark_delegate.import_requests,
            self.bookmark_delegate.export_requests,
        )
    }

    pub fn set_android_download_pref(&mut self, key: &'static str, value: bool) {
        self.download_prefs.insert(key, value);
    }

    /// قرارات تنزيل Android: فتح تلقائي ورؤية فقاعة
    /// التقدم وخلفية شريط البحث.
    pub fn android_download_decision(
        &self,
        mime_type: &str,
        upstream_can_auto_open: bool,
        item: OfflineItemVisibility,
        is_legacy_download: bool,
        file_path_is_empty: bool,
        dynamic_colors_enabled: bool,
    ) -> AndroidDownloadDecision {
        let automatically_open = preference_or_default(
            self.download_prefs
                .get(BRAVE_DOWNLOADS_AUTOMATICALLY_OPEN_WHEN_POSSIBLE)
                .copied(),
            AUTOMATICALLY_OPEN_WHEN_POSSIBLE_DEFAULT,
        );
        let progress_bubble = preference_or_default(
            self.download_prefs
                .get(BRAVE_DOWNLOADS_DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE)
                .copied(),
            DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE_DEFAULT,
        );
        AndroidDownloadDecision {
            auto_open_pref_key: BRAVE_DOWNLOADS_AUTOMATICALLY_OPEN_WHEN_POSSIBLE,
            progress_bubble_pref_key: BRAVE_DOWNLOADS_DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE,
            automatically_open_when_possible: automatically_open,
            can_auto_open: can_auto_open_mime_type(mime_type, automatically_open, |_| {
                upstream_can_auto_open
            }),
            visible_to_user: is_visible_to_user(
                &item,
                || is_legacy_download,
                || file_path_is_empty,
                progress_bubble,
            ),
            use_no_dynamic_search_bar_background: use_no_dynamic_search_bar_background(
                dynamic_colors_enabled,
            ),
        }
    }

    /// شرطا مزامنة التاريخ وحذفه؛ قرار فقط بلا نقل.
    pub fn history_sync_preconditions(
        &self,
        called_on_valid_sequence: bool,
    ) -> (PreconditionState, PreconditionState) {
        (
            brave_history_get_precondition_state(),
            brave_history_delete_directives_get_precondition_state(called_on_valid_sequence),
        )
    }

    /// لقطة مصنع محدّث العارض لهذا البروفايل.
    pub fn renderer_updater_snapshot(
        &self,
        brave_wallet_service_present: bool,
    ) -> RendererUpdaterSnapshot {
        RendererUpdaterSnapshot {
            service_name: SERVICE_NAME,
            regular_selection: PROFILE_SELECTIONS.regular,
            guest_selection: PROFILE_SELECTIONS.guest,
            created_with_browser_context: service_is_created_with_browser_context(),
            get_for_profile_create: get_for_profile_create(),
            depends_on_wallet_factory: depends_on_brave_wallet_service_factory(
                self.config.brave_wallet_build_enabled,
            ),
            build_decision: build_service_instance_decision(
                self.config.brave_wallet_build_enabled,
                brave_wallet_service_present,
            ),
        }
    }

    /// حفظ تنقّل جلسة: قرار تسلسل الحاويات يُطبق على
    /// التنقّل ثم يُحفظ محليًا.
    pub fn save_session_navigation(
        &mut self,
        mut navigation: SerializedNavigation,
        storage_partition_key_to_restore: Option<String>,
        url_prefix_for_key: Option<String>,
    ) -> SerializeNavigationDecision {
        let decision = brave_serialize_navigation_entry(
            self.config.containers_build_enabled,
            self.config.containers_feature_enabled,
            || storage_partition_key_to_restore,
            |_| url_prefix_for_key,
        );
        if let SerializeNavigationDecision::SaveContainerStoragePartitionKey {
            url_prefix,
            storage_partition_key,
        } = &decision
        {
            navigation.virtual_url_prefix = url_prefix.clone();
            navigation.storage_partition_key = Some(storage_partition_key.clone());
        }
        self.session_navigations.push(navigation);
        decision
    }

    /// قرار تنقية PageState قبل كتابة الجلسة.
    pub fn sanitize_page_state_decision(
        &self,
        navigation: &SerializedNavigation,
        page_state: &str,
    ) -> SanitizePageStateDecision {
        brave_sanitize_page_state_for_pickle(
            self.config.containers_build_enabled,
            self.config.containers_feature_enabled,
            navigation,
            page_state,
        )
    }

    /// استعادة تنقّل جلسة: مخطط brave يرجع chrome
    /// وقرار الحاويات يُطبق، ويُرجع هل يلزم إزالة
    /// بادئة PageState وهل يُضبط مفتاح القسم.
    pub fn restore_session_navigation(
        &mut self,
        mut navigation: SerializedNavigation,
        restored_container_url: Option<RestoredContainerUrl>,
    ) -> (SerializedNavigation, bool, bool) {
        let remove_top_url_prefix = brave_sanitize_navigation(
            self.config.containers_build_enabled,
            self.config.containers_feature_enabled,
            &mut navigation,
            |_| restored_container_url,
        );
        let set_storage_partition_key = brave_restore_navigation_entry(
            self.config.containers_build_enabled,
            self.config.containers_feature_enabled,
            &navigation,
        );
        self.session_navigations.push(navigation.clone());
        (navigation, remove_top_url_prefix, set_storage_partition_key)
    }

    /// استعادة مخطط brave وحده لتنقّل بلا حاويات.
    pub fn restore_brave_scheme(&self, navigation: &mut SerializedNavigation) {
        restore_brave_scheme_as_chrome_scheme(navigation);
    }

    pub fn session_navigations(&self) -> &[SerializedNavigation] {
        &self.session_navigations
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_init_and_manager_decisions() {
        let mut service = ProfileBrowserData::new(ProfileBrowserDataConfig {
            is_new_profile: true,
            ai_chat_agent_profile_build_enabled: true,
            tor_build_enabled: true,
            ..Default::default()
        });
        let outcome = service.init_profile_user_prefs();
        assert_eq!(outcome.default_search_version, K_BRAVE_CURRENT_DATA_VERSION);
        assert_eq!(
            outcome.cookie_controls_default,
            Some(CookieControlsMode::BlockThirdParty)
        );
        assert!(outcome
            .steps
            .contains(&InitProfileUserPrefsStep::SetDefaultSearchVersion));
        assert_eq!(service.number_of_profiles(3, true), 2);
        assert_eq!(
            service.load_profile_decision("Tor Profile"),
            LoadProfileDecision::RejectLegacyTorProfile
        );
        assert!(!service.set_profile_as_last_used_delegates(true));
        assert!(service.is_allowed_profile_path(false, true));
        let actions = service.migrate_https_upgrade_settings(
            true,
            true,
            true,
            false,
            false,
            false,
            HttpsUpgradeControlType::Default,
        );
        assert_eq!(
            actions,
            vec![
                HttpsMigrationAction::SetUpgradeBlock,
                HttpsMigrationAction::SetHttpsOnlyModeEnabled(false),
                HttpsMigrationAction::SetHttpsUpgradeSettingsMigrated(false),
            ]
        );
        assert!(
            service
                .record_initial_p3a_decision(false, false, true)
                .record_shields_settings
        );
        assert!(service
            .do_final_init_steps(true, false, false, false, false, true, true, false)
            .contains(&DoFinalInitStep::ProfileMiscMetricsService));
    }

    #[test]
    fn avatar_bookmarks_downloads_and_history() {
        let mut service = ProfileBrowserData::default();
        let avatar = service.start_avatar_download(2);
        assert!(avatar.image_is_empty && avatar.key.is_empty());
        assert_eq!(
            service.guest_avatar_icon(),
            GuestAvatarIcon::UserMenuGuestIcon
        );
        assert_eq!(
            service.bookmark_row_display_pref(),
            BookmarkRowDisplayPref::Compact
        );
        assert_eq!(service.request_bookmark_import_export(), (1, 1));
        let decision = service.android_download_decision(
            "image/png",
            true,
            OfflineItemVisibility::default(),
            false,
            false,
            false,
        );
        assert!(decision.can_auto_open);
        assert!(decision.visible_to_user);
        assert!(decision.use_no_dynamic_search_bar_background);
        assert_eq!(
            service.history_sync_preconditions(true),
            (
                PreconditionState::PreconditionsMet,
                PreconditionState::PreconditionsMet
            )
        );
        let renderer = service.renderer_updater_snapshot(false);
        assert_eq!(renderer.service_name, "BraveRendererUpdater");
        assert!(renderer.created_with_browser_context);
    }

    #[test]
    fn session_navigation_save_and_restore() {
        let mut service = ProfileBrowserData::new(ProfileBrowserDataConfig {
            containers_build_enabled: true,
            containers_feature_enabled: true,
            ..Default::default()
        });
        let navigation = SerializedNavigation {
            virtual_url: "brave://settings".into(),
            encoded_page_state: "state".into(),
            ..Default::default()
        };
        let decision = service.save_session_navigation(
            navigation.clone(),
            Some("container-key".into()),
            Some("container:".into()),
        );
        assert!(matches!(
            decision,
            SerializeNavigationDecision::SaveContainerStoragePartitionKey { .. }
        ));
        assert_eq!(
            service.sanitize_page_state_decision(&service.session_navigations()[0], "state"),
            SanitizePageStateDecision::PrefixContainerPageState
        );
        let (restored, remove_prefix, set_key) = service.restore_session_navigation(
            navigation,
            Some(RestoredContainerUrl {
                url_prefix_length: 0,
                url: "chrome://settings".into(),
                storage_partition_key: "container-key".into(),
            }),
        );
        assert_eq!(restored.virtual_url, "chrome://settings");
        assert!(remove_prefix);
        assert!(set_key);
    }
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

impl crate::profile_store::PersistedProfileService for ProfileBrowserData {
    const SECTION: &'static str = "browser_data";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs التهيئة (أعداد/منطقيات/وضع كوكيز)،
        // تفضيل صف العلامات، prefs تنزيل Android،
        // تنقّلات الجلسة المحفوظة لاستعادتها، إجراءات
        // ترحيل HTTPS، وعدّادا طلبات العلامات. إعدادات
        // البناء من المضيف عند كل إنشاء.
        serde_json::json!({
            "pref_integers": self.prefs.integers,
            "pref_booleans": self.prefs.booleans,
            "third_party_block_default": self.prefs.cookie_default.map(|_| "block_third_party"),
            "bookmark_row_display_pref": match self.bookmark_row_display_pref {
                Some(BookmarkRowDisplayPref::Compact) => {
                    serde_json::json!({ "kind": "compact" })
                }
                Some(BookmarkRowDisplayPref::Other(value)) => {
                    serde_json::json!({ "kind": "other", "value": value })
                }
                None => serde_json::Value::Null,
            },
            "download_prefs": self.download_prefs.iter()
                .map(|(key, value)| (key.to_string(), serde_json::Value::Bool(*value)))
                .collect::<serde_json::Map<_, _>>(),
            "session_navigations": self.session_navigations.iter().map(|navigation| {
                serde_json::json!({
                    "virtual_url": navigation.virtual_url,
                    "virtual_url_prefix": navigation.virtual_url_prefix,
                    "encoded_page_state": navigation.encoded_page_state,
                    "storage_partition_key": navigation.storage_partition_key,
                })
            }).collect::<Vec<_>>(),
            "https_migration_actions": self.https_migration_actions.iter()
                .map(|action| match action {
                    HttpsMigrationAction::SetUpgradeBlock => {
                        serde_json::json!({ "kind": "set_upgrade_block" })
                    }
                    HttpsMigrationAction::SetUpgradeBlockThirdParty => {
                        serde_json::json!({ "kind": "set_upgrade_block_third_party" })
                    }
                    HttpsMigrationAction::SetHttpsOnlyModeEnabled(value) => {
                        serde_json::json!({
                            "kind": "set_https_only_mode_enabled", "value": value,
                        })
                    }
                    HttpsMigrationAction::SetHttpsUpgradeSettingsMigrated(value) => {
                        serde_json::json!({
                            "kind": "set_https_upgrade_settings_migrated",
                            "value": value,
                        })
                    }
                    HttpsMigrationAction::UpdateHttpsFirstModeDisabled => {
                        serde_json::json!({ "kind": "update_https_first_mode_disabled" })
                    }
                    HttpsMigrationAction::UpdateHttpsFirstModeEnabledFull => {
                        serde_json::json!({
                            "kind": "update_https_first_mode_enabled_full",
                        })
                    }
                    HttpsMigrationAction::UpdateHttpsFirstModeEnabledBalanced => {
                        serde_json::json!({
                            "kind": "update_https_first_mode_enabled_balanced",
                        })
                    }
                })
                .collect::<Vec<_>>(),
            "bookmark_import_requests": self.bookmark_delegate.import_requests,
            "bookmark_export_requests": self.bookmark_delegate.export_requests,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_array, state_object, state_str, state_u64};
        let mut applied = 0;
        if let Some(integers) = state_object(state, "pref_integers") {
            for (name, value) in integers.iter().take(4096) {
                if let Some(value) = value.as_i64().and_then(|value| i32::try_from(value).ok()) {
                    self.prefs.integers.insert(name.clone(), value);
                    applied += 1;
                }
            }
        }
        if let Some(booleans) = state_object(state, "pref_booleans") {
            for (name, value) in booleans.iter().take(4096) {
                if let Some(value) = value.as_bool() {
                    self.prefs.booleans.insert(name.clone(), value);
                    applied += 1;
                }
            }
        }
        if state.get("third_party_block_default").is_some() {
            self.prefs.cookie_default = match state_str(state, "third_party_block_default") {
                Some("block_third_party") => Some(CookieControlsMode::BlockThirdParty),
                _ => None,
            };
            applied += 1;
        }
        if let Some(pref) = state.get("bookmark_row_display_pref") {
            self.bookmark_row_display_pref =
                match pref.get("kind").and_then(serde_json::Value::as_str) {
                    Some("compact") => Some(BookmarkRowDisplayPref::Compact),
                    Some("other") => pref
                        .get("value")
                        .and_then(serde_json::Value::as_i64)
                        .and_then(|value| i32::try_from(value).ok())
                        .map(BookmarkRowDisplayPref::Other),
                    _ => None,
                };
            applied += 1;
        }
        if let Some(download) = state_object(state, "download_prefs") {
            // المفتاحان المعروفان فقط (نوع الخريطة
            // `&'static str` فلا مفاتيح مزروعة).
            for (name, key) in [
                (
                    BRAVE_DOWNLOADS_AUTOMATICALLY_OPEN_WHEN_POSSIBLE,
                    BRAVE_DOWNLOADS_AUTOMATICALLY_OPEN_WHEN_POSSIBLE,
                ),
                (
                    BRAVE_DOWNLOADS_DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE,
                    BRAVE_DOWNLOADS_DOWNLOAD_PROGRESS_NOTIFICATION_BUBBLE,
                ),
            ] {
                if let Some(value) = download.get(name).and_then(serde_json::Value::as_bool) {
                    self.download_prefs.insert(key, value);
                    applied += 1;
                }
            }
        }
        if let Some(navigations) = state_array(state, "session_navigations") {
            self.session_navigations = navigations
                .iter()
                .take(10_000)
                .filter_map(|navigation| {
                    Some(SerializedNavigation {
                        virtual_url: navigation.get("virtual_url")?.as_str()?.to_string(),
                        virtual_url_prefix: navigation
                            .get("virtual_url_prefix")?
                            .as_str()?
                            .to_string(),
                        encoded_page_state: navigation
                            .get("encoded_page_state")?
                            .as_str()?
                            .to_string(),
                        storage_partition_key: navigation
                            .get("storage_partition_key")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_string),
                    })
                })
                .collect();
            applied += 1;
        }
        if let Some(actions) = state_array(state, "https_migration_actions") {
            self.https_migration_actions = actions
                .iter()
                .take(10_000)
                .filter_map(|action| {
                    let value = action
                        .get("value")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(false);
                    match action.get("kind")?.as_str()? {
                        "set_upgrade_block" => Some(HttpsMigrationAction::SetUpgradeBlock),
                        "set_upgrade_block_third_party" => {
                            Some(HttpsMigrationAction::SetUpgradeBlockThirdParty)
                        }
                        "set_https_only_mode_enabled" => {
                            Some(HttpsMigrationAction::SetHttpsOnlyModeEnabled(value))
                        }
                        "set_https_upgrade_settings_migrated" => {
                            Some(HttpsMigrationAction::SetHttpsUpgradeSettingsMigrated(value))
                        }
                        "update_https_first_mode_disabled" => {
                            Some(HttpsMigrationAction::UpdateHttpsFirstModeDisabled)
                        }
                        "update_https_first_mode_enabled_full" => {
                            Some(HttpsMigrationAction::UpdateHttpsFirstModeEnabledFull)
                        }
                        "update_https_first_mode_enabled_balanced" => {
                            Some(HttpsMigrationAction::UpdateHttpsFirstModeEnabledBalanced)
                        }
                        _ => None,
                    }
                })
                .collect();
            applied += 1;
        }
        if let Some(count) = state_u64(state, "bookmark_import_requests") {
            if let Ok(count) = usize::try_from(count) {
                self.bookmark_delegate.import_requests = count;
                applied += 1;
            }
        }
        if let Some(count) = state_u64(state, "bookmark_export_requests") {
            if let Ok(count) = usize::try_from(count) {
                self.bookmark_delegate.export_requests = count;
                applied += 1;
            }
        }
        applied
    }
}
