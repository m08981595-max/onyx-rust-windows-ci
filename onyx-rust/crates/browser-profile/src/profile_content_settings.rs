//! ProfileContentSettings — طبقة browser/content_settings
//! عندنا: خدمة بروفايل تملك حالة إعدادات المحتوى
//! (خريطة القيم العامة وقواعد المواقع المحلية ومزوّد
//! القائمة البعيدة ووكيل renderer لكل تبويب) وتستدعي
//! قرارات وحدات `onyx-rust-content-settings-core` من
//! أحداث متصفح حقيقية: إنشاء البروفايل، التزام تنقّل
//! تبويب، طلب سكربت/تشغيل تلقائي/تخزين/HID، تصفية
//! تجميلية، ومسح بيانات التصفح. قبل هذه الموجة كانت
//! وحدات `brave_content_settings_agent_impl` و
//! `brave_content_settings_browsing_data_utils` و
//! `brave_global_value_map` و`remote_list_provider`
//! جزرًا مترجمة بلا مستدعٍ في shell (خريطة Graphify
//! 2026-12-21).
//!
//! حدود محلية صريحة: لا شبكة ولا وجهات Brave ولا خدمة
//! webcompat خادمية — أنماط القائمة «البعيدة» تأتي من
//! قائمتنا المحلية/المضيف في الإعداد أو تبقى غائبة
//! صراحة (`None` يقابل غياب الخدمة في الأصل)، وقواعد
//! المواقع ذاكرية تملكها الخدمة (الحفظ في prefs
//! البروفايل حد ربط لاحق)، ووكيل renderer قرارات نقية
//! بلا Blink/mojo فإشعارات المضيف تُجمع وتُقرأ هنا.
//! ترتيب الحل المحلي: قاعدة موقع المستخدم أولًا (تتجاوز
//! القائمة البعيدة كما يوثق الأصل) ثم قاعدة القائمة
//! البعيدة ثم إعداد الإذن العام ثم الافتراضي. لا ادعاء
//! توأم.

use std::collections::{BTreeMap, BTreeSet};

use onyx_rust_content_settings_core::bounds::{
    content_setting_to_value, ContentSetting, ContentSettingConstraints, ContentSettingsPattern,
    ContentSettingsType, Gurl, PermissionSetting, Rule, RuleMetaData, Time,
};
use onyx_rust_content_settings_core::brave_content_settings_agent_impl::{
    get_content_setting_from_rules, is_brave_shields_down_from_rules, AgentRule,
    BraveContentSettingsAgentImpl, ControlType, FarblingLevel, FrameOrigin,
    ShieldsHostNotification, ShieldsSettings, StorageType, K_UNTRUSTED_LEDGER_HOST,
};
use onyx_rust_content_settings_core::brave_content_settings_browsing_data_utils::{
    brave_remove_site_settings_data, ClearSettingsAction,
};
use onyx_rust_content_settings_core::brave_global_value_map::BraveGlobalValueMap;
use onyx_rust_content_settings_core::remote_list_provider::{
    RemoteListIterator, RemoteListProvider,
};

/// مدخلات حد الربط عند إنشاء خدمة إعدادات محتوى
/// البروفايل.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileContentSettingsConfig {
    /// يقابل `BUILDFLAG(IS_IOS)` في مسح بيانات التصفح.
    pub is_ios: bool,
    /// علم بناء محفظة Brave لقرار HID.
    pub enable_brave_wallet: bool,
    /// علم ميزة التصفية التجميلية.
    pub cosmetic_filtering_feature_enabled: bool,
    /// تفعيل تخزين الطرف الأول المؤقت لقرار أصل
    /// التخزين المؤقت.
    pub first_party_ephemeral_storage_enabled: bool,
    /// هل البروفايل off-the-record (يمر لمزوّد القائمة
    /// البعيدة كما في الأصل).
    pub off_the_record: bool,
    /// إعدادات Shields الافتراضية لتبويب بلا تجاوز موقع.
    pub default_shields_settings: ShieldsSettings,
    /// أنماط قائمتنا المحلية لكل نوع؛ `None` = لا خدمة
    /// استثناءات أصلًا، ولا جلب شبكي هنا أبدًا.
    pub remote_list_patterns: Option<BTreeMap<ContentSettingsType, Vec<ContentSettingsPattern>>>,
    /// أنواع سجل أذونات الإعدادات بترتيب تجواله (فرع
    /// iOS في المسح).
    pub permission_settings_types: Vec<ContentSettingsType>,
    /// الأنواع المسجلة في سجل إعدادات المواقع؛ ما غاب
    /// يتخطاه المسح كما الأصل.
    pub registered_types: BTreeSet<ContentSettingsType>,
}

impl Default for ProfileContentSettingsConfig {
    fn default() -> Self {
        let brave_web_settings = [
            ContentSettingsType::BraveCosmeticFiltering,
            ContentSettingsType::BraveAutoShred,
            ContentSettingsType::BravePsst,
            ContentSettingsType::BraveWalletAccounts,
        ];
        Self {
            is_ios: false,
            enable_brave_wallet: false,
            cosmetic_filtering_feature_enabled: true,
            first_party_ephemeral_storage_enabled: false,
            off_the_record: false,
            default_shields_settings: ShieldsSettings::new_default(),
            remote_list_patterns: None,
            permission_settings_types: vec![
                ContentSettingsType::Cookies,
                ContentSettingsType::Javascript,
                ContentSettingsType::Autoplay,
            ],
            registered_types: brave_web_settings.into_iter().collect(),
        }
    }
}

/// قاعدة موقع محلية بوقت آخر تعديل، حتى يمسح مسح بيانات
/// التصفح ما داخل النطاق الزمني فقط.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteRule {
    pub rule: AgentRule,
    pub last_modified: Time,
}

/// تقرير مسح إعدادات المواقع وShields من بيانات
/// التصفح: الإجراءات كما رتبتها الوحدة المترجمة وما
/// حُذف فعليًا من حالة البروفايل المحلية.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClearSiteSettingsReport {
    pub actions: Vec<ClearSettingsAction>,
    pub removed_site_rules: usize,
    pub removed_cosmetic_rules: usize,
    pub cleared_global_permission_settings: usize,
}

/// نتيجة التزام تنقّل تبويب: إعدادات Shields الفعلية
/// لهذا التنقّل بعد قرار webcompat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationOutcome {
    pub shields_settings: ShieldsSettings,
    pub shields_down: bool,
    pub reduce_language: bool,
}

/// خدمة إعدادات محتوى بروفايل واحد.
pub struct ProfileContentSettings {
    config: ProfileContentSettingsConfig,
    global_value_map: BraveGlobalValueMap,
    remote_list_provider: RemoteListProvider,
    site_rules: BTreeMap<ContentSettingsType, Vec<SiteRule>>,
    cosmetic_rules: Vec<(AgentRule, ControlType, Time)>,
    shields_overrides: BTreeMap<String, ShieldsSettings>,
    agents: BTreeMap<u64, BraveContentSettingsAgentImpl>,
    shutdown: bool,
}

impl std::fmt::Debug for ProfileContentSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileContentSettings")
            .field(
                "site_rule_types",
                &self.site_rules.keys().collect::<Vec<_>>(),
            )
            .field("cosmetic_rules", &self.cosmetic_rules.len())
            .field("tabs", &self.agents.len())
            .field("shutdown", &self.shutdown)
            .finish_non_exhaustive()
    }
}

impl Default for ProfileContentSettings {
    fn default() -> Self {
        Self::new(ProfileContentSettingsConfig::default())
    }
}

impl ProfileContentSettings {
    /// إنشاء البروفايل: خريطة قيم عامة فارغة ومزوّد
    /// قائمة محلية بأنماط الإعداد (أو غائب صراحة) وبلا
    /// قواعد مواقع بعد.
    pub fn new(config: ProfileContentSettingsConfig) -> Self {
        let remote_list_provider = RemoteListProvider::new(config.remote_list_patterns.clone());
        Self {
            config,
            global_value_map: BraveGlobalValueMap::new(),
            remote_list_provider,
            site_rules: BTreeMap::new(),
            cosmetic_rules: Vec::new(),
            shields_overrides: BTreeMap::new(),
            agents: BTreeMap::new(),
            shutdown: false,
        }
    }

    // ---- قواعد المواقع والحل ----

    fn agent_rules(&self, content_type: ContentSettingsType) -> Vec<AgentRule> {
        self.site_rules
            .get(&content_type)
            .map(|rules| rules.iter().map(|site| site.rule.clone()).collect())
            .unwrap_or_default()
    }

    /// ضبط إعداد موقع لنوع محتوى (صفحة إعدادات الموقع/
    /// Shields): نمط أساسي بنصه، واستبدال قاعدة النمط
    /// نفسه إن وُجدت.
    pub fn set_site_setting(
        &mut self,
        content_type: ContentSettingsType,
        primary_pattern: &str,
        setting: ContentSetting,
        now: Time,
    ) {
        let pattern = ContentSettingsPattern::from_string(primary_pattern);
        let rules = self.site_rules.entry(content_type).or_default();
        rules.retain(|site| site.rule.primary_pattern != pattern);
        rules.push(SiteRule {
            rule: AgentRule {
                primary_pattern: pattern,
                secondary_pattern: ContentSettingsPattern::wildcard(),
                setting,
                setting_value_is_dict: false,
            },
            last_modified: now,
        });
    }

    pub fn clear_site_setting(
        &mut self,
        content_type: ContentSettingsType,
        primary_pattern: &str,
    ) -> bool {
        let pattern = ContentSettingsPattern::from_string(primary_pattern);
        match self.site_rules.get_mut(&content_type) {
            Some(rules) => {
                let before = rules.len();
                rules.retain(|site| site.rule.primary_pattern != pattern);
                rules.len() != before
            }
            None => false,
        }
    }

    pub fn site_rules(&self, content_type: ContentSettingsType) -> &[SiteRule] {
        self.site_rules
            .get(&content_type)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// حل إعداد محتوى لرابط: قاعدة المستخدم ثم القائمة
    /// البعيدة ثم إعداد الإذن العام ثم الافتراضي.
    pub fn content_setting_for(
        &self,
        content_type: ContentSettingsType,
        url: &str,
    ) -> ContentSetting {
        let url = Gurl::new(url);
        let user = get_content_setting_from_rules(&self.agent_rules(content_type), &url);
        if user != ContentSetting::Default {
            return user;
        }
        if self
            .remote_list_provider
            .get_rule(
                &url,
                &Gurl::empty_gurl(),
                content_type,
                self.config.off_the_record,
            )
            .is_some()
        {
            return ContentSetting::Allow;
        }
        self.global_value_map
            .get_permission_setting(content_type)
            .map(|permission| permission.setting)
            .unwrap_or(ContentSetting::Default)
    }

    /// هل Shields منزّلة لهذا الرابط بقواعد المستخدم.
    pub fn shields_down_for(&self, url: &str) -> bool {
        let url = Gurl::new(url);
        is_brave_shields_down_from_rules(
            &url,
            &Gurl::empty_gurl(),
            &self.agent_rules(ContentSettingsType::BraveShields),
        )
    }

    // ---- خريطة القيم العامة ----

    pub fn set_global_permission_setting(
        &mut self,
        content_type: ContentSettingsType,
        setting: Option<ContentSetting>,
    ) {
        self.global_value_map.set_permission_setting(
            content_type,
            setting.map(|setting| PermissionSetting { setting }),
        );
    }

    pub fn global_permission_setting(
        &self,
        content_type: ContentSettingsType,
    ) -> Option<ContentSetting> {
        self.global_value_map
            .get_permission_setting(content_type)
            .map(|permission| permission.setting)
    }

    /// زرع قاعدة عامة في أساس الخريطة (حد الربط الذي
    /// يغذّي القواعد العامة في الأصل).
    pub fn seed_global_rule(
        &mut self,
        content_type: ContentSettingsType,
        primary_pattern: &str,
        setting: ContentSetting,
    ) {
        self.global_value_map.base_mut().set_rule(
            content_type,
            Rule::new(
                ContentSettingsPattern::from_string(primary_pattern),
                ContentSettingsPattern::wildcard(),
                content_setting_to_value(setting),
                RuleMetaData::default(),
            ),
        );
    }

    /// قواعد الخريطة العامة لنوع؛ أنواع Shields تعيد
    /// `None` صراحة كما في `BraveGlobalValueMap`.
    pub fn global_rules(&self, content_type: ContentSettingsType) -> Option<Vec<Rule>> {
        self.global_value_map.get_rule_iterator(content_type)
    }

    // ---- القائمة البعيدة (محلية المصدر) ----

    /// تحديث أنماط قائمتنا المحلية من المضيف؛ لا جلب
    /// شبكي ولا وجهة Brave. `None` يزيل الخدمة.
    pub fn on_remote_list_updated(
        &mut self,
        patterns: Option<BTreeMap<ContentSettingsType, Vec<ContentSettingsPattern>>>,
    ) {
        self.remote_list_provider = RemoteListProvider::new(patterns);
    }

    pub fn remote_list_present(&self) -> bool {
        self.remote_list_provider
            .get_rule_iterator(
                ContentSettingsType::BraveWebcompatNone,
                self.config.off_the_record,
            )
            .is_some()
    }

    /// كل قواعد القائمة البعيدة لنوع عبر مكرّرها.
    pub fn remote_rules(&self, content_type: ContentSettingsType) -> Vec<Rule> {
        let Some(mut iterator): Option<RemoteListIterator> = self
            .remote_list_provider
            .get_rule_iterator(content_type, self.config.off_the_record)
        else {
            return Vec::new();
        };
        let mut rules = Vec::new();
        while iterator.has_next() {
            rules.push(iterator.next());
        }
        rules
    }

    pub fn remote_rule_for(&self, content_type: ContentSettingsType, url: &str) -> Option<Rule> {
        self.remote_list_provider.get_rule(
            &Gurl::new(url),
            &Gurl::empty_gurl(),
            content_type,
            self.config.off_the_record,
        )
    }

    /// المزوّد للقراءة فقط كما الأصل: الكتابة تُرفض
    /// والمسح لا أثر له، ويُعاد ذلك صراحة.
    pub fn try_set_remote_website_setting(
        &mut self,
        content_type: ContentSettingsType,
        primary_pattern: &str,
        setting: ContentSetting,
    ) -> bool {
        self.remote_list_provider.set_website_setting(
            &ContentSettingsPattern::from_string(primary_pattern),
            &ContentSettingsPattern::wildcard(),
            content_type,
            &content_setting_to_value(setting),
            &ContentSettingConstraints::default(),
        )
    }

    pub fn clear_remote_rules(&mut self, content_type: ContentSettingsType) {
        self.remote_list_provider
            .clear_all_content_settings_rules(content_type);
    }

    // ---- Shields لكل موقع وتبويب ----

    /// تجاوز إعدادات Shields لمضيف موقع من واجهة
    /// Shields؛ يطبق عند تنقّل تبويب إليه.
    pub fn set_shields_override(&mut self, host: &str, settings: ShieldsSettings) {
        self.shields_overrides.insert(host.to_string(), settings);
    }

    pub fn clear_shields_override(&mut self, host: &str) -> bool {
        self.shields_overrides.remove(host).is_some()
    }

    fn agent_mut(&mut self, tab_id: u64) -> &mut BraveContentSettingsAgentImpl {
        self.agents.entry(tab_id).or_insert_with(|| {
            let mut agent = BraveContentSettingsAgentImpl::new();
            agent.set_brave_shields_remote_bound(true);
            agent
        })
    }

    /// التزام تنقّل تبويب: إبطال ذاكرة التخزين المؤقت
    /// في الوكيل، تركيب إعدادات Shields للموقع، وقرار
    /// webcompat لنوعه (قاعدة قائمة بعيدة مطابقة تنزّل
    /// الـfarbling كما الأصل).
    pub fn on_navigation_committed(
        &mut self,
        tab_id: u64,
        url: &str,
        webcompat_type: ContentSettingsType,
    ) -> NavigationOutcome {
        let gurl = Gurl::new(url);
        let settings = self
            .shields_overrides
            .get(gurl.host())
            .cloned()
            .unwrap_or_else(|| self.config.default_shields_settings.clone());
        let webcompat_setting = self.content_setting_for(webcompat_type, url);
        let has_rules = !self.site_rules.is_empty() || self.remote_list_present();
        let shields_down = self.shields_down_for(url);
        let agent = self.agent_mut(tab_id);
        agent.did_commit_provisional_load();
        agent.set_shields_settings(Some(settings));
        let shields_settings =
            agent.get_brave_shields_settings(&gurl, webcompat_type, has_rules, webcompat_setting);
        let reduce_language = agent.is_reduce_language_enabled();
        NavigationOutcome {
            shields_settings,
            shields_down,
            reduce_language,
        }
    }

    pub fn on_tab_closed(&mut self, tab_id: u64) -> bool {
        self.agents.remove(&tab_id).is_some()
    }

    pub fn tab_count(&self) -> usize {
        self.agents.len()
    }

    /// إشعارات مضيف Shields المتراكمة لتبويب، تُفرَّغ
    /// عند القراءة (حد mojo عندنا).
    pub fn drain_notifications(&mut self, tab_id: u64) -> Vec<ShieldsHostNotification> {
        match self.agents.get_mut(&tab_id) {
            Some(agent) => std::mem::take(&mut agent.notifications),
            None => Vec::new(),
        }
    }

    // ---- قرارات renderer لكل تبويب ----

    /// طلب تشغيل سكربت في تبويب؛ `base_allow` حكم أساس
    /// المحرك عند حد الربط.
    pub fn allow_script(
        &mut self,
        tab_id: u64,
        primary_url: &str,
        script_url: &str,
        script_origin_serialized: &str,
        base_allow: bool,
    ) -> bool {
        let shields_rules = self.agent_rules(ContentSettingsType::BraveShields);
        self.agent_mut(tab_id).allow_script(
            base_allow,
            &Gurl::new(primary_url),
            &Gurl::new(script_url),
            Some(&shields_rules),
            script_origin_serialized,
            None,
        )
    }

    pub fn allow_script_from_source(
        &mut self,
        tab_id: u64,
        primary_url: &str,
        script_url: &str,
        frame_origin_url: &str,
        script_origin_serialized: &str,
        base_allow: bool,
    ) -> bool {
        let shields_rules = self.agent_rules(ContentSettingsType::BraveShields);
        self.agent_mut(tab_id).allow_script_from_source(
            base_allow,
            &Gurl::new(primary_url),
            &Gurl::new(script_url),
            &Gurl::new(frame_origin_url),
            Some(&shields_rules),
            script_origin_serialized,
            None,
        )
    }

    /// إبلاغ حجب سكربت؛ يعيد هل عولج الإبلاغ ويسجل
    /// إشعار المضيف في وكيل التبويب.
    pub fn did_not_allow_script(&mut self, tab_id: u64, frame_origin_url: &str) -> bool {
        self.agent_mut(tab_id)
            .did_not_allow_script(&Gurl::new(frame_origin_url))
    }

    pub fn is_script_temporarily_allowed(
        &mut self,
        tab_id: u64,
        script_url: &str,
        script_origin_serialized: &str,
    ) -> bool {
        self.agent_mut(tab_id).is_script_temporarily_allowed(
            &Gurl::new(script_url),
            script_origin_serialized,
            None,
        )
    }

    pub fn is_reduce_language_enabled(&mut self, tab_id: u64) -> bool {
        self.agent_mut(tab_id).is_reduce_language_enabled()
    }

    /// طلب HID بلا تفعيل عابر؛ استثناء إطار محفظة
    /// Ledger الفرعي كما الأصل، واسم مضيفه الثابت
    /// المترجم.
    pub fn allow_hid_without_transient_activation(
        &mut self,
        tab_id: u64,
        is_main_frame: bool,
        origin_protocol: &str,
        origin_host: &str,
        base_allow: bool,
    ) -> bool {
        debug_assert_eq!(K_UNTRUSTED_LEDGER_HOST, "ledger-bridge");
        let enable_brave_wallet = self.config.enable_brave_wallet;
        self.agent_mut(tab_id)
            .allow_hid_request_device_without_transient_activation(
                enable_brave_wallet,
                true,
                is_main_frame,
                origin_protocol,
                origin_host,
                base_allow,
            )
    }

    /// ضبط تحكم التصفية التجميلية لموقع.
    pub fn set_cosmetic_filtering(
        &mut self,
        primary_pattern: &str,
        control: ControlType,
        now: Time,
    ) {
        let pattern = ContentSettingsPattern::from_string(primary_pattern);
        self.cosmetic_rules
            .retain(|(rule, _, _)| rule.primary_pattern != pattern);
        self.cosmetic_rules.push((
            AgentRule {
                primary_pattern: pattern,
                secondary_pattern: ContentSettingsPattern::wildcard(),
                setting: ContentSetting::Default,
                setting_value_is_dict: true,
            },
            control,
            now,
        ));
    }

    pub fn is_cosmetic_filtering_enabled(&mut self, tab_id: u64, url: &str) -> bool {
        let cosmetic: Vec<(AgentRule, ControlType)> = self
            .cosmetic_rules
            .iter()
            .map(|(rule, control, _)| (rule.clone(), *control))
            .collect();
        let shields_rules = self.agent_rules(ContentSettingsType::BraveShields);
        let feature_enabled = self.config.cosmetic_filtering_feature_enabled;
        self.agent_mut(tab_id).is_cosmetic_filtering_enabled(
            &Gurl::new(url),
            Some(&cosmetic),
            feature_enabled,
            Some(&shields_rules),
        )
    }

    pub fn is_first_party_cosmetic_filtering_enabled(&mut self, tab_id: u64, url: &str) -> bool {
        let cosmetic: Vec<(AgentRule, ControlType)> = self
            .cosmetic_rules
            .iter()
            .map(|(rule, control, _)| (rule.clone(), *control))
            .collect();
        self.agent_mut(tab_id)
            .is_first_party_cosmetic_filtering_enabled(&Gurl::new(url), Some(&cosmetic))
    }

    /// طلب تشغيل تلقائي؛ يعيد (مسموح، أُبلغ الحجب).
    pub fn allow_autoplay(
        &mut self,
        tab_id: u64,
        play_requested: bool,
        origin_url: &str,
        base_allow: bool,
    ) -> (bool, bool) {
        let autoplay_rules = self.agent_rules(ContentSettingsType::Autoplay);
        let origin = FrameOrigin {
            is_null: origin_url.is_empty(),
            is_opaque: false,
            url: Gurl::new(origin_url),
        };
        self.agent_mut(tab_id).allow_autoplay(
            play_requested,
            &origin,
            Some(&autoplay_rules),
            &Gurl::new(origin_url),
            base_allow,
        )
    }

    /// أصل التخزين المؤقت لإطار؛ `manager_result` نتيجة
    /// مدير التخزين عند حد الربط.
    pub fn ephemeral_storage_origin(
        &mut self,
        tab_id: u64,
        frame_origin_url: &str,
        top_origin_url: &str,
        same_domain_or_host: bool,
        manager_result_url: Option<&str>,
    ) -> FrameOrigin {
        let frame_origin = FrameOrigin {
            is_null: false,
            is_opaque: false,
            url: Gurl::new(frame_origin_url),
        };
        let top_origin = FrameOrigin {
            is_null: false,
            is_opaque: false,
            url: Gurl::new(top_origin_url),
        };
        let manager_result = manager_result_url.map(|url| FrameOrigin {
            is_null: false,
            is_opaque: false,
            url: Gurl::new(url),
        });
        let first_party_enabled = self.config.first_party_ephemeral_storage_enabled;
        self.agent_mut(tab_id).get_ephemeral_storage_origin_sync(
            true,
            &frame_origin,
            &top_origin,
            first_party_enabled,
            same_domain_or_host,
            manager_result,
        )
    }

    pub fn allow_storage_access(
        &mut self,
        tab_id: u64,
        base_result: bool,
        storage_type: StorageType,
        ephemeral_origin: &FrameOrigin,
    ) -> bool {
        self.agent_mut(tab_id).allow_storage_access_sync(
            base_result,
            storage_type,
            ephemeral_origin,
        )
    }

    // ---- مسح بيانات التصفح وإغلاق البروفايل ----

    /// مسح إعدادات المواقع وShields ضمن «مسح بيانات
    /// التصفح»: الإجراءات وترتيبها من الوحدة المترجمة،
    /// والتنفيذ على حالة البروفايل المحلية داخل النطاق
    /// الزمني فقط.
    pub fn on_clear_site_settings_data(
        &mut self,
        delete_begin: Time,
        delete_end: Time,
    ) -> ClearSiteSettingsReport {
        let registered = &self.config.registered_types;
        let actions = brave_remove_site_settings_data(
            delete_begin,
            delete_end,
            self.config.is_ios,
            &self.config.permission_settings_types,
            |content_type| registered.contains(&content_type),
        );
        let in_range = |time: Time| time.0 >= delete_begin.0 && time.0 <= delete_end.0;
        let mut removed_site_rules = 0;
        let mut removed_cosmetic_rules = 0;
        let mut cleared_global_permission_settings = 0;
        for action in &actions {
            if let Some(rules) = self.site_rules.get_mut(&action.content_type) {
                let before = rules.len();
                rules.retain(|site| !in_range(site.last_modified));
                removed_site_rules += before - rules.len();
            }
            if action.content_type == ContentSettingsType::BraveCosmeticFiltering {
                let before = self.cosmetic_rules.len();
                self.cosmetic_rules
                    .retain(|(_, _, modified)| !in_range(*modified));
                removed_cosmetic_rules += before - self.cosmetic_rules.len();
            }
            if self
                .global_value_map
                .get_permission_setting(action.content_type)
                .is_some()
            {
                self.global_value_map
                    .set_permission_setting(action.content_type, None);
                cleared_global_permission_settings += 1;
            }
        }
        ClearSiteSettingsReport {
            actions,
            removed_site_rules,
            removed_cosmetic_rules,
            cleared_global_permission_settings,
        }
    }

    /// إغلاق البروفايل: إزالة مراقبي مزوّد القائمة
    /// البعيدة كما `ShutdownOnUIThread` وإسقاط وكلاء
    /// التبويبات.
    pub fn on_profile_shutdown(&mut self) {
        self.remote_list_provider.shutdown_on_ui_thread();
        self.agents.clear();
        self.shutdown = true;
    }

    pub fn remote_observers_removed(&self) -> bool {
        self.remote_list_provider.observers_removed()
    }

    pub fn is_shutdown(&self) -> bool {
        self.shutdown
    }

    /// مستوى الـfarbling الافتراضي الحالي للبروفايل.
    pub fn default_farbling_level(&self) -> FarblingLevel {
        self.config.default_shields_settings.farbling_level
    }
}

// ------------------------------------------- حفظ دائم (موجة 9-B)

macro_rules! content_settings_types {
    ($macro:ident) => {
        $macro! {
            Default, Cookies, Javascript, Autoplay,
            RevokedUnusedSitePermissions, BraveAds,
            BraveCosmeticFiltering, BraveTrackers,
            BraveHttpUpgradableResources, BraveFingerprintingV2,
            BraveShields, BraveReferrers, BraveCookies,
            BraveSpeedreader, BraveEthereum, BraveSolana,
            BraveGoogleSignIn, BraveHttpsUpgrade,
            BraveRemember1pStorage, BraveOpenAiChat, BraveAutoShred,
            BraveWebcompatNone, BraveWebcompatAudio,
            BraveWebcompatCanvas, BraveWebcompatDeviceMemory,
            BraveWebcompatEventSourcePool, BraveWebcompatFont,
            BraveWebcompatHardwareConcurrency,
            BraveWebcompatKeyboard, BraveWebcompatLanguage,
            BraveWebcompatMediaDevices, BraveWebcompatPlugins,
            BraveWebcompatScreen, BraveWebcompatSpeechSynthesis,
            BraveWebcompatUsbDeviceSerialNumber,
            BraveWebcompatUserAgent, BraveWebcompatWebgl,
            BraveWebcompatWebgl2, BraveWebcompatWebgpu,
            BraveWebcompatWebSocketsPool, BraveWebcompatAll,
            BraveShieldsMetadata, BraveCardano, BravePsst,
            BravePolkadot, BraveWalletAccounts
        }
    };
}

fn content_type_name(content_type: ContentSettingsType) -> &'static str {
    macro_rules! names {
        ($($variant:ident),*) => {
            match content_type {
                $(ContentSettingsType::$variant => stringify!($variant),)*
            }
        };
    }
    content_settings_types!(names)
}

fn content_type_from_name(name: &str) -> Option<ContentSettingsType> {
    macro_rules! parse {
        ($($variant:ident),*) => {
            match name {
                $(stringify!($variant) => Some(ContentSettingsType::$variant),)*
                _ => None,
            }
        };
    }
    content_settings_types!(parse)
}

fn agent_rule_to_json(rule: &AgentRule) -> serde_json::Value {
    serde_json::json!({
        "primary_pattern": rule.primary_pattern.to_string(),
        "secondary_pattern": rule.secondary_pattern.to_string(),
        "setting": rule.setting as i32,
        "setting_value_is_dict": rule.setting_value_is_dict,
    })
}

fn agent_rule_from_json(value: &serde_json::Value) -> Option<AgentRule> {
    Some(AgentRule {
        primary_pattern: ContentSettingsPattern::from_string(
            value.get("primary_pattern")?.as_str()?,
        ),
        secondary_pattern: ContentSettingsPattern::from_string(
            value.get("secondary_pattern")?.as_str()?,
        ),
        setting: ContentSetting::from_int(i32::try_from(value.get("setting")?.as_i64()?).ok()?)?,
        setting_value_is_dict: value
            .get("setting_value_is_dict")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
    })
}

impl crate::profile_store::PersistedProfileService for ProfileContentSettings {
    const SECTION: &'static str = "content_settings";

    fn export_persisted_state(&self) -> serde_json::Value {
        // قواعد مواقع المستخدم وقواعد تجميلية وتجاوزات
        // Shields وإعدادات أذونات عامة. توكن farbling
        // سرّ بروفايل لا يُحفظ (يرجع فارغًا بعد إعادة
        // التشغيل)؛ أنماط القائمة البعيدة بيانات
        // مكوّن/مضيف ووكيلا التبويبات حالة جلسة.
        // بروفايل off-the-record لا يحفظ شيئًا.
        if self.config.off_the_record {
            return serde_json::json!({ "off_the_record": true });
        }
        let mut global_permission_settings = serde_json::Map::new();
        macro_rules! collect_global {
            ($($variant:ident),*) => {
                $(
                    if let Some(setting) = self
                        .global_permission_setting(ContentSettingsType::$variant)
                    {
                        global_permission_settings.insert(
                            stringify!($variant).to_string(),
                            serde_json::Value::from(setting as i32),
                        );
                    }
                )*
            };
        }
        content_settings_types!(collect_global);
        serde_json::json!({
            "site_rules": self.site_rules.iter().map(|(content_type, rules)| {
                serde_json::json!({
                    "content_type": content_type_name(*content_type),
                    "rules": rules.iter().map(|site| {
                        serde_json::json!({
                            "rule": agent_rule_to_json(&site.rule),
                            "last_modified_micros": site.last_modified.0,
                        })
                    }).collect::<Vec<_>>(),
                })
            }).collect::<Vec<_>>(),
            "cosmetic_rules": self.cosmetic_rules.iter().map(|(rule, control, time)| {
                serde_json::json!({
                    "rule": agent_rule_to_json(rule),
                    "control_type": *control as i32,
                    "last_modified_micros": time.0,
                })
            }).collect::<Vec<_>>(),
            "shields_overrides": self.shields_overrides.iter()
                .map(|(host, settings)| {
                    (
                        host.clone(),
                        serde_json::json!({
                            "farbling_level": settings.farbling_level as i32,
                            "origins_to_allow_scripts":
                                settings.origins_to_allow_scripts,
                            "reduce_language": settings.reduce_language,
                            "enforced_script_blocking":
                                settings.enforced_script_blocking,
                            "hide_brave_brand": settings.hide_brave_brand,
                        }),
                    )
                })
                .collect::<serde_json::Map<_, _>>(),
            "global_permission_settings": global_permission_settings,
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::{state_array, state_object};
        if self.config.off_the_record {
            return 0;
        }
        let mut applied = 0;
        if let Some(groups) = state_array(state, "site_rules") {
            let mut restored: BTreeMap<ContentSettingsType, Vec<SiteRule>> = BTreeMap::new();
            for group in groups.iter().take(1024) {
                let Some(content_type) = group
                    .get("content_type")
                    .and_then(serde_json::Value::as_str)
                    .and_then(content_type_from_name)
                else {
                    continue;
                };
                let Some(rules) = group.get("rules").and_then(serde_json::Value::as_array) else {
                    continue;
                };
                let rules: Vec<SiteRule> = rules
                    .iter()
                    .take(100_000)
                    .filter_map(|site| {
                        Some(SiteRule {
                            rule: agent_rule_from_json(site.get("rule")?)?,
                            last_modified: Time(site.get("last_modified_micros")?.as_i64()?),
                        })
                    })
                    .collect();
                restored.insert(content_type, rules);
            }
            self.site_rules = restored;
            applied += 1;
        }
        if let Some(rules) = state_array(state, "cosmetic_rules") {
            self.cosmetic_rules = rules
                .iter()
                .take(100_000)
                .filter_map(|entry| {
                    let control = match entry.get("control_type")?.as_i64()? {
                        0 => ControlType::Allow,
                        1 => ControlType::Block,
                        2 => ControlType::BlockThirdParty,
                        3 => ControlType::Default,
                        _ => return None,
                    };
                    Some((
                        agent_rule_from_json(entry.get("rule")?)?,
                        control,
                        Time(entry.get("last_modified_micros")?.as_i64()?),
                    ))
                })
                .collect();
            applied += 1;
        }
        if let Some(overrides) = state_object(state, "shields_overrides") {
            self.shields_overrides = overrides
                .iter()
                .take(100_000)
                .filter_map(|(host, settings)| {
                    let farbling_level = match settings.get("farbling_level")?.as_i64()? {
                        0 => FarblingLevel::Off,
                        1 => FarblingLevel::Balanced,
                        2 => FarblingLevel::Maximum,
                        _ => return None,
                    };
                    Some((
                        host.clone(),
                        ShieldsSettings {
                            farbling_level,
                            // التوكن لا يُقرأ من ملف أبدًا.
                            farbling_token: [0u8; 16],
                            origins_to_allow_scripts: settings
                                .get("origins_to_allow_scripts")?
                                .as_array()?
                                .iter()
                                .take(10_000)
                                .filter_map(|origin| origin.as_str().map(str::to_string))
                                .collect(),
                            reduce_language: settings.get("reduce_language")?.as_bool()?,
                            enforced_script_blocking: settings
                                .get("enforced_script_blocking")?
                                .as_bool()?,
                            hide_brave_brand: settings.get("hide_brave_brand")?.as_bool()?,
                        },
                    ))
                })
                .collect();
            applied += 1;
        }
        if let Some(global) = state_object(state, "global_permission_settings") {
            for (name, setting) in global.iter().take(1024) {
                if let (Some(content_type), Some(setting)) = (
                    content_type_from_name(name),
                    setting
                        .as_i64()
                        .and_then(|value| i32::try_from(value).ok())
                        .and_then(ContentSetting::from_int),
                ) {
                    self.set_global_permission_setting(content_type, Some(setting));
                    applied += 1;
                }
            }
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service_with_remote() -> ProfileContentSettings {
        let mut patterns = BTreeMap::new();
        patterns.insert(
            ContentSettingsType::BraveWebcompatCanvas,
            vec![ContentSettingsPattern::from_string("*://example.com/*")],
        );
        ProfileContentSettings::new(ProfileContentSettingsConfig {
            remote_list_patterns: Some(patterns),
            default_shields_settings: ShieldsSettings {
                farbling_level: FarblingLevel::Balanced,
                ..ShieldsSettings::new_default()
            },
            ..Default::default()
        })
    }

    #[test]
    fn resolution_user_over_remote_over_global() {
        let mut service = service_with_remote();
        assert!(service.remote_list_present());
        assert_eq!(
            service.content_setting_for(
                ContentSettingsType::BraveWebcompatCanvas,
                "https://example.com/page"
            ),
            ContentSetting::Allow
        );
        service.set_site_setting(
            ContentSettingsType::BraveWebcompatCanvas,
            "*://example.com/*",
            ContentSetting::Block,
            Time(10),
        );
        assert_eq!(
            service.content_setting_for(
                ContentSettingsType::BraveWebcompatCanvas,
                "https://example.com/page"
            ),
            ContentSetting::Block
        );
        service.set_global_permission_setting(
            ContentSettingsType::Cookies,
            Some(ContentSetting::Block),
        );
        assert_eq!(
            service.content_setting_for(ContentSettingsType::Cookies, "https://other.example/"),
            ContentSetting::Block
        );
        assert_eq!(
            service.global_permission_setting(ContentSettingsType::Cookies),
            Some(ContentSetting::Block)
        );
        assert!(service.clear_site_setting(
            ContentSettingsType::BraveWebcompatCanvas,
            "*://example.com/*"
        ));
    }

    #[test]
    fn global_value_map_shields_types_have_no_iterator() {
        let mut service = ProfileContentSettings::default();
        service.seed_global_rule(
            ContentSettingsType::BraveShields,
            "*://example.com/*",
            ContentSetting::Block,
        );
        service.seed_global_rule(
            ContentSettingsType::Cookies,
            "*://example.com/*",
            ContentSetting::Allow,
        );
        assert_eq!(
            service.global_rules(ContentSettingsType::BraveShields),
            None
        );
        assert_eq!(
            service
                .global_rules(ContentSettingsType::Cookies)
                .map(|rules| rules.len()),
            Some(1)
        );
        assert!(!service.remote_list_present());
        assert!(service
            .remote_rules(ContentSettingsType::BraveWebcompatCanvas)
            .is_empty());
    }

    #[test]
    fn remote_provider_is_read_only_and_iterable() {
        let mut service = service_with_remote();
        let rules = service.remote_rules(ContentSettingsType::BraveWebcompatCanvas);
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].get_content_setting(), ContentSetting::Allow);
        assert!(service
            .remote_rule_for(
                ContentSettingsType::BraveWebcompatCanvas,
                "https://example.com/"
            )
            .is_some());
        assert!(!service.try_set_remote_website_setting(
            ContentSettingsType::BraveWebcompatCanvas,
            "*://evil.example/*",
            ContentSetting::Block
        ));
        service.clear_remote_rules(ContentSettingsType::BraveWebcompatCanvas);
        assert_eq!(
            service
                .remote_rules(ContentSettingsType::BraveWebcompatCanvas)
                .len(),
            1
        );
        service.on_remote_list_updated(None);
        assert!(!service.remote_list_present());
    }

    #[test]
    fn navigation_webcompat_and_script_decisions() {
        let mut service = service_with_remote();
        let outcome = service.on_navigation_committed(
            7,
            "https://example.com/page",
            ContentSettingsType::BraveWebcompatCanvas,
        );
        // قاعدة webcompat مطابقة تنزّل الـfarbling.
        assert_eq!(outcome.shields_settings.farbling_level, FarblingLevel::Off);
        assert!(!outcome.shields_down);
        assert_eq!(service.tab_count(), 1);
        let notifications = service.drain_notifications(7);
        assert_eq!(
            notifications,
            [ShieldsHostNotification::OnWebcompatFeatureInvoked(
                ContentSettingsType::BraveWebcompatCanvas
            )]
        );

        // Shields منزّلة بقاعدة مستخدم تسمح بالسكربت.
        service.set_site_setting(
            ContentSettingsType::BraveShields,
            "*://example.com/*",
            ContentSetting::Block,
            Time(1),
        );
        assert!(service.shields_down_for("https://example.com/"));
        assert!(service.allow_script(
            7,
            "https://example.com/",
            "https://example.com/app.js",
            "https://example.com",
            false
        ));

        // موقع آخر بلا قاعدة: الأساس يحجب والإبلاغ يسجل.
        service.on_navigation_committed(
            8,
            "https://blocked.example/",
            ContentSettingsType::BraveWebcompatNone,
        );
        assert!(!service.allow_script_from_source(
            8,
            "https://blocked.example/",
            "https://blocked.example/app.js",
            "https://blocked.example/",
            "https://blocked.example",
            false
        ));
        assert!(service.did_not_allow_script(8, "https://blocked.example/"));
        assert!(service
            .drain_notifications(8)
            .iter()
            .any(|n| matches!(n, ShieldsHostNotification::OnJavaScriptBlocked(_))));
        assert!(service.on_tab_closed(8));
        assert_eq!(service.tab_count(), 1);
    }

    #[test]
    fn temporarily_allowed_scripts_and_reduce_language() {
        let mut service = ProfileContentSettings::default();
        service.set_shields_override(
            "example.com",
            ShieldsSettings {
                origins_to_allow_scripts: vec!["https://cdn.example".to_string()],
                reduce_language: true,
                ..ShieldsSettings::new_default()
            },
        );
        let outcome = service.on_navigation_committed(
            1,
            "https://example.com/",
            ContentSettingsType::BraveWebcompatNone,
        );
        assert!(outcome.reduce_language);
        assert!(service.is_reduce_language_enabled(1));
        assert!(service.is_script_temporarily_allowed(
            1,
            "https://cdn.example/lib.js",
            "https://cdn.example"
        ));
        assert!(service.allow_script(
            1,
            "https://example.com/",
            "https://cdn.example/lib.js",
            "https://cdn.example",
            false
        ));
        assert!(service
            .drain_notifications(1)
            .iter()
            .any(|n| matches!(n, ShieldsHostNotification::OnJavaScriptAllowedOnce(_))));
        assert!(service.clear_shields_override("example.com"));
    }

    #[test]
    fn cosmetic_autoplay_hid_and_storage_decisions() {
        let mut service = ProfileContentSettings::new(ProfileContentSettingsConfig {
            enable_brave_wallet: true,
            ..Default::default()
        });
        service.on_navigation_committed(
            3,
            "https://example.com/",
            ContentSettingsType::BraveWebcompatNone,
        );
        assert!(service.is_cosmetic_filtering_enabled(3, "https://example.com/"));
        service.set_cosmetic_filtering("*://example.com/*", ControlType::Allow, Time(5));
        assert!(!service.is_cosmetic_filtering_enabled(3, "https://example.com/"));
        assert!(!service.is_first_party_cosmetic_filtering_enabled(3, "https://example.com/"));
        service.set_cosmetic_filtering("*://example.com/*", ControlType::Block, Time(6));
        assert!(service.is_first_party_cosmetic_filtering_enabled(3, "https://example.com/"));

        service.set_site_setting(
            ContentSettingsType::Autoplay,
            "*://example.com/*",
            ContentSetting::Block,
            Time(5),
        );
        assert_eq!(
            service.allow_autoplay(3, true, "https://example.com/", true),
            (false, true)
        );
        assert_eq!(
            service.allow_autoplay(3, true, "file:///tmp/a.html", false),
            (true, false)
        );

        assert!(service.allow_hid_without_transient_activation(
            3,
            false,
            "chrome-untrusted",
            "ledger-bridge",
            false
        ));
        assert!(!service.allow_hid_without_transient_activation(
            3,
            true,
            "chrome-untrusted",
            "ledger-bridge",
            false
        ));

        let ephemeral = service.ephemeral_storage_origin(
            3,
            "https://frame.example/",
            "https://example.com/",
            false,
            Some("https://ephemeral.example/"),
        );
        assert!(!ephemeral.is_null);
        assert!(service.allow_storage_access(3, false, StorageType::LocalStorage, &ephemeral));
        assert!(!service.allow_storage_access(3, false, StorageType::Other, &ephemeral));
    }

    #[test]
    fn clear_site_settings_data_applies_actions_in_range() {
        let mut service = ProfileContentSettings::default();
        service.set_site_setting(
            ContentSettingsType::BraveCosmeticFiltering,
            "*://old.example/*",
            ContentSetting::Block,
            Time(10),
        );
        service.set_site_setting(
            ContentSettingsType::BraveCosmeticFiltering,
            "*://new.example/*",
            ContentSetting::Block,
            Time(100),
        );
        service.set_cosmetic_filtering("*://old.example/*", ControlType::Block, Time(10));
        service.set_global_permission_setting(
            ContentSettingsType::BravePsst,
            Some(ContentSetting::Allow),
        );
        let report = service.on_clear_site_settings_data(Time(0), Time(50));
        let types: Vec<_> = report.actions.iter().map(|a| a.content_type).collect();
        assert_eq!(
            types,
            [
                ContentSettingsType::BraveCosmeticFiltering,
                ContentSettingsType::BraveAutoShred,
                ContentSettingsType::BravePsst,
                ContentSettingsType::BraveWalletAccounts,
            ]
        );
        assert_eq!(report.removed_site_rules, 1);
        assert_eq!(report.removed_cosmetic_rules, 1);
        assert_eq!(report.cleared_global_permission_settings, 1);
        assert_eq!(
            service
                .site_rules(ContentSettingsType::BraveCosmeticFiltering)
                .len(),
            1
        );
    }

    #[test]
    fn clear_ios_and_unregistered_types() {
        let mut registered = BTreeSet::new();
        registered.insert(ContentSettingsType::BraveCosmeticFiltering);
        let mut service = ProfileContentSettings::new(ProfileContentSettingsConfig {
            is_ios: true,
            registered_types: registered,
            ..Default::default()
        });
        service.set_site_setting(
            ContentSettingsType::Cookies,
            "*://example.com/*",
            ContentSetting::Block,
            Time(10),
        );
        let report = service.on_clear_site_settings_data(Time(0), Time(50));
        let types: Vec<_> = report.actions.iter().map(|a| a.content_type).collect();
        assert_eq!(
            types,
            [
                ContentSettingsType::Cookies,
                ContentSettingsType::Javascript,
                ContentSettingsType::Autoplay,
                ContentSettingsType::BraveCosmeticFiltering,
            ]
        );
        assert_eq!(report.removed_site_rules, 1);
    }

    #[test]
    fn shutdown_removes_remote_observers_and_agents() {
        let mut service = service_with_remote();
        service.on_navigation_committed(
            1,
            "https://example.com/",
            ContentSettingsType::BraveWebcompatNone,
        );
        service.on_profile_shutdown();
        assert!(service.is_shutdown());
        assert!(service.remote_observers_removed());
        assert_eq!(service.tab_count(), 0);
        assert_eq!(service.default_farbling_level(), FarblingLevel::Balanced);
    }
}
