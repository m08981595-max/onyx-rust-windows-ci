//! ProfileContainers — طبقة browser/containers عندنا: خدمة
//! بروفايل تملك حالة الحاويات (prefs المسجلة و
//! `ContainersService` ومعالج إعدادات الحاويات) وتستدعي
//! قرارات وحدات `onyx-rust-containers` من أحداث متصفح
//! حقيقية: إنشاء البروفايل، تبويبات سطر الأوامر، CRUD
//! الإعدادات، هدف التبويب الجديد، ترميز الجلسة واستعادة
//! التبويب، وتنظيف اليتامى. قبل هذه الموجة كانت وحدات
//! `command_line_container` و`containers_settings_handler`
//! و`features` و`session_utils` و`switches` و
//! `tab_restore_utils` جزرًا مترجمة بلا مستدعٍ في shell
//! (خريطة Graphify 2026-12-21).
//!
//! حدود محلية صريحة: لا شبكة ولا وجهات Brave ولا مزامنة؛
//! الـprefs ذاكرية تملكها الخدمة (الحفظ على القرص حد ربط
//! لاحق)، وأقسام التخزين الفعلية في المحرك غير موجودة
//! بعد فحذف تخزين اليتيم يُسجَّل عند الـdelegate المحلي
//! ولا يمس قرصًا، وتوليد UUID/BIP39 الحقيقي حد مضيف:
//! [`ProfileContainers::with_generators`] يقبل مولّدات
//! المضيف، والافتراضي مولّد محلي ببذرة ساعة النظام
//! وأسماء مؤقتة محلية — لا يُدّعى أنه UUID عشوائي
//! تشفيريًا ولا BIP39. تعطيل الـfeature بوابة صريحة هنا:
//! وحدات الأصل تُسقط العملية بـCHECK عند استدعائها
//! معطّلة، فلا تستدعيها الخدمة أصلًا وتعيد
//! [`ProfileContainersError::FeatureDisabled`] أو قيمة
//! فارغة موثقة. لا ادعاء توأم.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use onyx_rust_containers::bounds::{
    Channel, CommandLine, Gurl, PrefRegistrySyncable, PrefService, SerializedNavigationEntry,
    SkColor, StoragePartitionConfig,
};
use onyx_rust_containers::command_line_container::get_container_specifier_for_command_line_tabs;
use onyx_rust_containers::container_specifier::ContainerSpecifier;
use onyx_rust_containers::containers_service::{ContainersService, ContainersServiceDelegate};
use onyx_rust_containers::containers_settings_handler::{
    ContainersSettingsHandler, ContainersSettingsUi,
};
use onyx_rust_containers::default_containers_list::DefaultContainerColors;
use onyx_rust_containers::features::CONTAINERS_ENABLED_BY_DEFAULT;
use onyx_rust_containers::mojom::{Container, ContainerOperationError, Icon, NewTabTarget};
use onyx_rust_containers::pref_names;
use onyx_rust_containers::prefs_registration::register_profile_prefs;
use onyx_rust_containers::session_utils::{
    restore_storage_partition_key_from_url, storage_partition_key_to_url_prefix,
    RestoreStoragePartitionKeyResult,
};
use onyx_rust_containers::storage_partition_utils::CONTAINERS_STORAGE_PARTITION_DOMAIN;
use onyx_rust_containers::switches::{CONTAINER, TEMPORARY_CONTAINER};
use onyx_rust_containers::tab_restore_utils::get_storage_partition_config_to_restore;
use onyx_rust_containers::temporary_container::{MnemonicOutcome, TemporaryContainerInputs};

/// مدخلات حد الربط عند إنشاء خدمة حاويات البروفايل.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileContainersConfig {
    /// قيمة `FeatureList::IsEnabled(kContainers)` كما
    /// يقرأها المضيف؛ `None` = افتراضية الـfeature
    /// المترجمة (`FEATURE_ENABLED_BY_DEFAULT`).
    pub feature_enabled: Option<bool>,
    /// هل البروفايل off-the-record (يوقف تنظيف اليتامى
    /// ويجعل قسم الاستعادة في الذاكرة).
    pub is_off_the_record: bool,
    /// قناة الإصدار لافتراضية pref التفعيل.
    pub channel: Channel,
    /// تجاوز Finch لافتراضية التفعيل إن حضر.
    pub finch_enabled_by_default: Option<bool>,
    /// أسماء الحاويات الافتراضية الأربع بلغة الواجهة
    /// (شخصي/عمل/اجتماعي/دراسة بترتيب الأصل).
    pub default_names: [String; 4],
    /// ألوان الحاويات الافتراضية من مزوّد ألواننا
    /// المحلي؛ ليست قيم Nala ولا تُدّعى.
    pub default_colors: DefaultContainerColors,
    /// ألوان خلفية الحاوية المؤقتة الثمانية محليًا.
    pub temporary_colors: [SkColor; 8],
}

impl Default for ProfileContainersConfig {
    fn default() -> Self {
        Self {
            feature_enabled: None,
            is_off_the_record: false,
            channel: Channel::Unknown,
            finch_enabled_by_default: None,
            default_names: [
                "شخصي".to_string(),
                "عمل".to_string(),
                "اجتماعي".to_string(),
                "دراسة".to_string(),
            ],
            default_colors: DefaultContainerColors {
                blue60: 0xFF2F_6FED,
                red60: 0xFFD9_3A2B,
                purple60: 0xFF7B_4BC4,
                green60: 0xFF1E_8E4F,
            },
            temporary_colors: [
                0xFF2F_6FED,
                0xFFD9_3A2B,
                0xFFF2_9E1B,
                0xFF1E_8E4F,
                0xFF0E_7C86,
                0xFF7B_4BC4,
                0xFFB0_3A8C,
                0xFF5A_6B7A,
            ],
        }
    }
}

/// خطأ خدمة الحاويات: بوابة الـfeature أو خطأ عملية
/// الإعدادات كما يعيده المعالج المترجم حرفيًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileContainersError {
    FeatureDisabled,
    Operation(ContainerOperationError),
}

impl From<ContainerOperationError> for ProfileContainersError {
    fn from(error: ContainerOperationError) -> Self {
        Self::Operation(error)
    }
}

/// نتيجة تبويبات سطر الأوامر: المحدِّد كما قررته وحدة
/// `command_line_container` والمعرّف المحلول فعليًا في
/// هذا البروفايل إن وُجد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLineTabsOutcome {
    pub specifier: ContainerSpecifier,
    pub resolved_container_id: Option<String>,
    /// اسما المفتاحين كما في وحدة `switches`.
    pub container_switch: &'static str,
    pub temporary_container_switch: &'static str,
}

/// نتيجة طلب تبويب جديد فارغ حسب هدف التبويب الجديد.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewTabOutcome {
    /// بلا حاوية (لا هدف، أو هدف لم يعد موجودًا).
    Plain,
    Container(Container),
    /// حاوية مؤقتة جديدة أُنشئت وحُفظت محليًا.
    Temporary(Container),
    /// اعرض قائمة اختيار الحاوية بدل فتح تبويب.
    AskEachTime,
    FeatureDisabled,
}

/// نتيجة فك ترميز رابط جلسة مرمّز ببادئة حاوية.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionUrlRestore {
    pub url: String,
    pub container_id: String,
    pub url_prefix_length: usize,
}

impl From<RestoreStoragePartitionKeyResult> for SessionUrlRestore {
    fn from(result: RestoreStoragePartitionKeyResult) -> Self {
        Self {
            url: result.url.spec().to_string(),
            container_id: result.storage_partition_key.1,
            url_prefix_length: result.url_prefix_length,
        }
    }
}

/// لقطة إشعارات واجهة الإعدادات التي وصلت الـsink
/// المحلي (مقابل نقل mojo عند حد الربط).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsNotifications {
    pub containers_changed_count: usize,
    pub last_containers: Vec<Container>,
    pub new_tab_target_changed_count: usize,
    pub last_new_tab_target: Option<NewTabTarget>,
}

#[derive(Default)]
struct LocalSettingsUi {
    notifications: SettingsNotifications,
}

impl ContainersSettingsUi for LocalSettingsUi {
    fn on_containers_changed(&mut self, containers: Vec<Container>) {
        self.notifications.containers_changed_count += 1;
        self.notifications.last_containers = containers;
    }
    fn on_new_tab_target_changed(&mut self, target: Option<NewTabTarget>) {
        self.notifications.new_tab_target_changed_count += 1;
        self.notifications.last_new_tab_target = target;
    }
}

/// delegate محلي: مرجعيات التبويبات/الجلسة كما يبلّغها
/// المتصفح، وحذف تخزين اليتيم مسجل فقط — لا قسم تخزين
/// على القرص بعد (حد صريح في رأس الملف).
#[derive(Default)]
struct LocalDelegateState {
    referenced_container_ids: BTreeSet<String>,
    deleted_storage_ids: Vec<String>,
}

struct LocalDelegate(Rc<RefCell<LocalDelegateState>>);

impl ContainersServiceDelegate for LocalDelegate {
    fn get_referenced_container_ids(&mut self) -> Option<BTreeSet<String>> {
        Some(self.0.borrow().referenced_container_ids.clone())
    }
    fn delete_container_storage(&mut self, id: &str) -> Option<bool> {
        self.0.borrow_mut().deleted_storage_ids.push(id.to_string());
        Some(true)
    }
}

/// مولّد محلي بسيط (xorshift64) لبذرة ساعة النظام؛
/// بديل حدّي صريح لا مولّد تشفيري.
struct LocalGenerator {
    state: u64,
    counter: u64,
}

impl LocalGenerator {
    fn seeded(salt: u64) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self {
            state: (nanos ^ salt).max(1),
            counter: 0,
        }
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        self.counter += 1;
        x ^ self.counter.wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }
    fn next_uuid_shaped(&mut self) -> String {
        let a = self.next_u64();
        let b = self.next_u64();
        format!(
            "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
            (a >> 32) as u32,
            (a >> 16) as u16,
            (a & 0x0fff) as u16,
            ((b >> 48) as u16 & 0x3fff) | 0x8000,
            b & 0xffff_ffff_ffff
        )
    }
}

/// كلمات اسم الحاوية المؤقتة المحلية؛ ليست قائمة BIP39
/// ولا تُدّعى — الاسم الفريد فعليًا هو المعرّف.
const LOCAL_TEMPORARY_NAME_WORDS: [&str; 8] = [
    "amber", "cedar", "delta", "ember", "fjord", "garnet", "harbor", "indigo",
];

/// خدمة حاويات بروفايل واحد.
pub struct ProfileContainers {
    config: ProfileContainersConfig,
    feature_enabled: bool,
    prefs: PrefService,
    registrations: Vec<(String, bool)>,
    service: Option<ContainersService>,
    settings_handler: Option<ContainersSettingsHandler>,
    settings_ui: Rc<RefCell<LocalSettingsUi>>,
    delegate_state: Rc<RefCell<LocalDelegateState>>,
    command_line_tabs_resolved: bool,
}

impl std::fmt::Debug for ProfileContainers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileContainers")
            .field("feature_enabled", &self.feature_enabled)
            .field("is_off_the_record", &self.config.is_off_the_record)
            .field("containers", &self.containers().len())
            .field(
                "command_line_tabs_resolved",
                &self.command_line_tabs_resolved,
            )
            .finish_non_exhaustive()
    }
}

impl Default for ProfileContainers {
    fn default() -> Self {
        Self::new(ProfileContainersConfig::default())
    }
}

impl ProfileContainers {
    /// إنشاء البروفايل: تسجيل prefs الحاويات بافتراضياتها
    /// ثم بناء الخدمة (يجدول تنظيف اليتامى كما الأصل)
    /// ومعالج الإعدادات مربوطًا بواجهة محلية. بمولّدات
    /// محلية؛ المضيف الحقيقي يستعمل
    /// [`Self::with_generators`].
    pub fn new(config: ProfileContainersConfig) -> Self {
        let temporary_colors = config.temporary_colors;
        let mut id_generator = LocalGenerator::seeded(0xC0FF_EE00_0000_0001);
        let mut temporary_generator = LocalGenerator::seeded(0xC0FF_EE00_0000_0002);
        Self::with_generators(
            config,
            Box::new(move || id_generator.next_uuid_shaped()),
            Box::new(move || {
                let word = |g: &mut LocalGenerator| {
                    LOCAL_TEMPORARY_NAME_WORDS
                        [(g.next_u64() % LOCAL_TEMPORARY_NAME_WORDS.len() as u64) as usize]
                };
                let first = word(&mut temporary_generator);
                let second = word(&mut temporary_generator);
                TemporaryContainerInputs {
                    uuid_lowercase: temporary_generator.next_uuid_shaped(),
                    mnemonic: MnemonicOutcome::Ok(format!("{first} {second}")),
                    icon_choice: temporary_generator.next_u64() as usize,
                    background_choice: temporary_generator.next_u64() as usize,
                    color_provider: Some(temporary_colors),
                }
            }),
        )
    }

    /// نفس الإنشاء بمولّدات المضيف: مولّد معرّفات
    /// الحاويات الجديدة ومداخل الحاوية المؤقتة
    /// (UUID/mnemonic/اختيارات) كما يمررها حد الربط.
    pub fn with_generators(
        config: ProfileContainersConfig,
        uuid_generator: Box<dyn FnMut() -> String>,
        temporary_container_inputs: Box<dyn FnMut() -> TemporaryContainerInputs>,
    ) -> Self {
        let feature_enabled = config
            .feature_enabled
            .unwrap_or(CONTAINERS_ENABLED_BY_DEFAULT);
        let mut registry = PrefRegistrySyncable::new();
        register_profile_prefs(
            &mut registry,
            config.channel,
            config.finch_enabled_by_default,
            Some(config.default_colors),
            config.default_names.clone(),
        );
        let registrations = registry
            .registrations()
            .iter()
            .map(|r| (r.name.clone(), r.syncable))
            .collect();
        let mut prefs = registry.into_prefs();

        let settings_ui = Rc::new(RefCell::new(LocalSettingsUi::default()));
        let delegate_state = Rc::new(RefCell::new(LocalDelegateState::default()));

        // الخدمة والمعالج لا يُبنيان والـfeature معطّلة:
        // بناؤهما يستدعي prefs التي تُسقط العملية بـCHECK
        // في الأصل عند التعطيل.
        let (service, settings_handler) = if feature_enabled {
            let service = ContainersService::new(
                Some(&mut prefs),
                config.is_off_the_record,
                Some(Box::new(LocalDelegate(Rc::clone(&delegate_state)))),
                true,
                temporary_container_inputs,
            );
            let mut handler = ContainersSettingsHandler::new(Some(&prefs), true, uuid_generator);
            handler.bind_ui(settings_ui.clone());
            (Some(service), Some(handler))
        } else {
            (None, None)
        };

        Self {
            config,
            feature_enabled,
            prefs,
            registrations,
            service,
            settings_handler,
            settings_ui,
            delegate_state,
            command_line_tabs_resolved: false,
        }
    }

    pub fn feature_enabled(&self) -> bool {
        self.feature_enabled
    }

    pub fn is_off_the_record(&self) -> bool {
        self.config.is_off_the_record
    }

    /// تسجيلات prefs بترتيبها وعلم المزامنة كما سجّلها
    /// `register_profile_prefs`.
    pub fn pref_registrations(&self) -> &[(String, bool)] {
        &self.registrations
    }

    /// pref تفعيل واجهة الحاويات (`brave.containers.enabled`).
    pub fn containers_enabled_pref(&self) -> bool {
        self.prefs.get_boolean(pref_names::CONTAINERS_ENABLED)
    }

    pub fn set_containers_enabled_pref(&mut self, enabled: bool) {
        self.prefs
            .set_boolean(pref_names::CONTAINERS_ENABLED, enabled);
    }

    /// هل تُعرض عناصر تحكم الحاويات (قوائم/إدارة).
    pub fn should_show_container_controls(&self) -> bool {
        match &self.service {
            Some(service) => service.should_show_container_controls(&self.prefs),
            None => false,
        }
    }

    // ---- إعدادات الحاويات (containers_settings_handler) ----

    /// قائمة الحاويات القابلة للتحرير؛ فارغة والـfeature
    /// معطّلة.
    pub fn containers(&self) -> Vec<Container> {
        match &self.settings_handler {
            Some(handler) => handler.get_containers(&self.prefs),
            None => Vec::new(),
        }
    }

    pub fn validate_container(
        &self,
        name: &str,
        icon: Icon,
        background_color: SkColor,
    ) -> Option<ContainerOperationError> {
        ContainersSettingsHandler::validate_editable_container_properties(&Container::new(
            String::new(),
            name.to_string(),
            icon,
            background_color,
        ))
    }

    /// إضافة حاوية من صفحة الإعدادات؛ المعرّف يولّده
    /// المعالج ويُعاد الحاوية كما حُفظت.
    pub fn add_container(
        &mut self,
        name: &str,
        icon: Icon,
        background_color: SkColor,
    ) -> Result<Container, ProfileContainersError> {
        let Some(handler) = &mut self.settings_handler else {
            return Err(ProfileContainersError::FeatureDisabled);
        };
        let container = Container::new(String::new(), name.to_string(), icon, background_color);
        if let Some(error) = handler.add_container(&mut self.prefs, container) {
            return Err(error.into());
        }
        handler
            .get_containers(&self.prefs)
            .into_iter()
            .last()
            .ok_or(ProfileContainersError::Operation(
                ContainerOperationError::NotFound,
            ))
    }

    pub fn update_container(&mut self, container: Container) -> Result<(), ProfileContainersError> {
        let Some(handler) = &mut self.settings_handler else {
            return Err(ProfileContainersError::FeatureDisabled);
        };
        match handler.update_container(&mut self.prefs, container) {
            Some(error) => Err(error.into()),
            None => Ok(()),
        }
    }

    pub fn remove_container(&mut self, id: &str) -> Result<(), ProfileContainersError> {
        let Some(handler) = &mut self.settings_handler else {
            return Err(ProfileContainersError::FeatureDisabled);
        };
        match handler.remove_container(&mut self.prefs, id) {
            Some(error) => Err(error.into()),
            None => Ok(()),
        }
    }

    pub fn reorder_containers(
        &mut self,
        ordered_ids: &[String],
    ) -> Result<(), ProfileContainersError> {
        let Some(handler) = &mut self.settings_handler else {
            return Err(ProfileContainersError::FeatureDisabled);
        };
        match handler.reorder_containers(&mut self.prefs, ordered_ids) {
            Some(error) => Err(error.into()),
            None => Ok(()),
        }
    }

    pub fn new_tab_target(&self) -> Option<NewTabTarget> {
        self.settings_handler
            .as_ref()
            .and_then(|handler| handler.get_new_tab_target(&self.prefs))
    }

    pub fn set_new_tab_target(
        &mut self,
        target: Option<NewTabTarget>,
    ) -> Result<(), ProfileContainersError> {
        let Some(handler) = &mut self.settings_handler else {
            return Err(ProfileContainersError::FeatureDisabled);
        };
        match handler.set_new_tab_target(&mut self.prefs, target) {
            Some(error) => Err(error.into()),
            None => Ok(()),
        }
    }

    /// تغيّر خارجي في prefs (نافذة أخرى/مزامنة): إشعار
    /// واجهة الإعدادات وإعادة ضبط الخدمة كما يفعل
    /// `PrefChangeRegistrar` في الأصل.
    pub fn on_external_containers_changed(&mut self) {
        if let Some(service) = &mut self.service {
            service.on_synced_containers_changed(&mut self.prefs);
        }
        if let Some(handler) = &self.settings_handler {
            handler.on_containers_changed(&self.prefs);
            handler.on_new_tab_target_changed(&self.prefs);
        }
    }

    pub fn settings_notifications(&self) -> SettingsNotifications {
        self.settings_ui.borrow().notifications.clone()
    }

    // ---- أحداث المتصفح ----

    /// تبويبات سطر الأوامر عند الإطلاق: تحليل
    /// `--container[=name]` و`--temporary-container` من
    /// وسائط العملية ثم قرار الوحدة المترجمة وحلّ
    /// المحدِّد إلى حاوية هذا البروفايل وتعليمها مستعملة.
    /// إنشاء المؤقتة يحفظها، فلا يُستدعى إلا مرة لكل
    /// إطلاق كما يحذّر الأصل؛ التكرار هنا يعيد الحل
    /// نفسه بلا إنشاء ثانٍ.
    pub fn on_command_line_tabs(
        &mut self,
        args: &[String],
    ) -> Result<CommandLineTabsOutcome, ProfileContainersError> {
        let Some(service) = &mut self.service else {
            return Err(ProfileContainersError::FeatureDisabled);
        };
        let mut command_line = CommandLine::no_program();
        let mut iter = args.iter().peekable();
        while let Some(arg) = iter.next() {
            let Some(switch) = arg.strip_prefix("--") else {
                continue;
            };
            let (name, inline_value) = match switch.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (switch, None),
            };
            if name == CONTAINER {
                let value = match inline_value {
                    Some(value) => value,
                    None => iter
                        .next_if(|next| !next.starts_with("--"))
                        .cloned()
                        .unwrap_or_default(),
                };
                command_line.append_switch_ascii(CONTAINER, &value);
            } else if name == TEMPORARY_CONTAINER {
                command_line.append_switch(TEMPORARY_CONTAINER);
            }
        }
        let specifier = if self.command_line_tabs_resolved
            && command_line.has_switch(TEMPORARY_CONTAINER)
            && command_line.get_switch_value_utf8(CONTAINER).is_empty()
        {
            // مؤقتة بلا اسم أُنشئت في هذا الإطلاق أصلًا؛
            // لا إنشاء ثانٍ (تحذير الأصل).
            ContainerSpecifier::default()
        } else {
            get_container_specifier_for_command_line_tabs(
                &command_line,
                Some(service),
                &mut self.prefs,
            )
        };
        self.command_line_tabs_resolved = true;
        let resolved_container_id =
            service.get_container_id_from_container_specifier(&self.prefs, &specifier);
        if let Some(id) = &resolved_container_id {
            service.mark_container_used(&mut self.prefs, id);
        }
        Ok(CommandLineTabsOutcome {
            specifier,
            resolved_container_id,
            container_switch: CONTAINER,
            temporary_container_switch: TEMPORARY_CONTAINER,
        })
    }

    /// طلب تبويب جديد فارغ (Ctrl+T/زر التبويب الجديد).
    pub fn on_new_tab_requested(&mut self) -> NewTabOutcome {
        let Some(service) = &mut self.service else {
            return NewTabOutcome::FeatureDisabled;
        };
        match service.get_new_tab_target(&self.prefs) {
            None => NewTabOutcome::Plain,
            Some(NewTabTarget::AskEachTime(_)) => NewTabOutcome::AskEachTime,
            Some(NewTabTarget::TemporaryContainer(_)) => {
                let container =
                    service.create_and_persist_temporary_container(&mut self.prefs, None);
                NewTabOutcome::Temporary(container)
            }
            Some(NewTabTarget::ContainerId(id)) => {
                match service.get_runtime_container_by_id(&self.prefs, &id) {
                    Some(container) => {
                        service.mark_container_used(&mut self.prefs, &container.id);
                        NewTabOutcome::Container(container)
                    }
                    None => NewTabOutcome::Plain,
                }
            }
        }
    }

    /// فتح تبويب في حاوية بالمعرّف: حلّ وقت التشغيل
    /// وتعليمها مستعملة محليًا.
    pub fn open_tab_in_container(&mut self, container_id: &str) -> Option<Container> {
        let service = self.service.as_mut()?;
        let container = service.get_runtime_container_by_id(&self.prefs, container_id)?;
        service.mark_container_used(&mut self.prefs, &container.id);
        Some(container)
    }

    pub fn runtime_container_by_name(&self, name: &str) -> Option<Container> {
        self.service
            .as_ref()
            .and_then(|service| service.get_runtime_container_by_name(&self.prefs, name))
    }

    pub fn used_container_ids(&self) -> Vec<String> {
        match &self.service {
            Some(service) => service.get_used_container_ids(&self.prefs),
            None => Vec::new(),
        }
    }

    /// حصر حاوية (تبويباتها لا تغادرها) كما في الخدمة.
    pub fn set_container_confined(&mut self, id: &str) {
        if let Some(service) = &mut self.service {
            service.set_container_confined(id);
        }
    }

    pub fn is_container_confined(&self, id: &str) -> bool {
        self.service
            .as_ref()
            .is_some_and(|service| service.is_container_confined(id))
    }

    /// مرجعيات الحاويات من التبويبات المفتوحة واستعادة
    /// الجلسة، يقرأها delegate تنظيف اليتامى.
    pub fn set_referenced_container_ids(&mut self, ids: BTreeSet<String>) {
        self.delegate_state.borrow_mut().referenced_container_ids = ids;
    }

    /// جدولة تنظيف الحاويات اليتيمة (مستعملة محليًا
    /// وغائبة عن القائمة وبلا مرجعية).
    pub fn schedule_orphaned_cleanup(&mut self) {
        if let Some(service) = &mut self.service {
            service.schedule_orphaned_containers_cleanup_for_testing(&mut self.prefs);
        }
    }

    /// معرّفات تخزين اليتامى التي طلبت الخدمة حذفها من
    /// الـdelegate المحلي (تسجيل فقط، بلا قرص بعد).
    pub fn deleted_storage_ids(&self) -> Vec<String> {
        self.delegate_state.borrow().deleted_storage_ids.clone()
    }

    // ---- الجلسة واستعادة التبويب ----

    /// إعداد قسم تخزين حاوية لتبويب يُفتح فيها؛ `None`
    /// والـfeature معطّلة أو المعرّف غير صالح مكوّنًا.
    pub fn storage_partition_config_for_container(
        &self,
        container_id: &str,
    ) -> Option<StoragePartitionConfig> {
        if !self.feature_enabled {
            return None;
        }
        let key = (
            CONTAINERS_STORAGE_PARTITION_DOMAIN.to_string(),
            container_id.to_string(),
        );
        storage_partition_key_to_url_prefix(true, &key)?;
        Some(StoragePartitionConfig::create(
            CONTAINERS_STORAGE_PARTITION_DOMAIN,
            container_id,
            self.config.is_off_the_record,
        ))
    }

    /// ترميز رابط تبويب حاوية لحفظ الجلسة ببادئة
    /// `containers+<id>:` كما في `session_utils`.
    pub fn encode_session_url(&self, container_id: &str, url: &str) -> Option<String> {
        if !self.feature_enabled {
            return None;
        }
        let key = (
            CONTAINERS_STORAGE_PARTITION_DOMAIN.to_string(),
            container_id.to_string(),
        );
        let prefix = storage_partition_key_to_url_prefix(true, &key)?;
        Some(format!("{prefix}{url}"))
    }

    /// فك ترميز رابط جلسة مرمّز؛ `None` لغير المرمّز أو
    /// والـfeature معطّلة (بوابة قبل CHECK الأصل).
    pub fn decode_session_url(&self, encoded_url: &str) -> Option<SessionUrlRestore> {
        if !self.feature_enabled {
            return None;
        }
        restore_storage_partition_key_from_url(true, &Gurl::new(encoded_url))
            .map(SessionUrlRestore::from)
    }

    /// قسم التخزين لاستعادة تبويب من مداخل تنقّل
    /// مسلسلة، بقرار `tab_restore_utils` نفسه (يعيد
    /// `None` والـfeature معطّلة كما الأصل).
    pub fn storage_partition_config_to_restore(
        &self,
        navigations: &[SerializedNavigationEntry],
        selected_navigation: i32,
    ) -> Option<StoragePartitionConfig> {
        get_storage_partition_config_to_restore(
            self.feature_enabled,
            self.config.is_off_the_record,
            navigations,
            selected_navigation,
        )
    }

    /// نفس الاستعادة من أزواج (رابط، معرّف حاوية إن وُجد)
    /// كما يحملها حفظ جلسة المتصفح عندنا.
    pub fn storage_partition_config_to_restore_from_tabs(
        &self,
        tabs: &[(String, Option<String>)],
        selected: i32,
    ) -> Option<StoragePartitionConfig> {
        let navigations: Vec<SerializedNavigationEntry> = tabs
            .iter()
            .enumerate()
            .map(|(index, (url, container_id))| SerializedNavigationEntry {
                index: index as i32,
                virtual_url: Gurl::new(url),
                storage_partition_key: container_id
                    .as_ref()
                    .map(|id| (CONTAINERS_STORAGE_PARTITION_DOMAIN.to_string(), id.clone())),
            })
            .collect();
        self.storage_partition_config_to_restore(&navigations, selected)
    }

    /// إغلاق البروفايل: إسقاط delegate الخدمة كما
    /// `Shutdown()` في الأصل.
    pub fn on_profile_shutdown(&mut self) {
        if let Some(service) = &mut self.service {
            service.shutdown();
        }
    }
}

thread_local! {
    /// خدمة بروفايل على خيط الواجهة: حدودها المترجمة `Rc`
    /// فلا تدخل حالة `Send` العامة في `LinkedCrates`.
    static SERVICE: RefCell<ProfileContainers> = RefCell::new(ProfileContainers::default());
}

/// وصول خدمة خيط الواجهة من `LinkedCrates`/المضيف.
pub fn with_service<R>(f: impl FnOnce(&mut ProfileContainers) -> R) -> R {
    SERVICE.with(|service| f(&mut service.borrow_mut()))
}

/// نوع خدمة خيط الواجهة لمنسّق الحفظ الدائم (موجة 9-B).
pub type ServiceType = ProfileContainers;

// ------------------------------------------- حفظ دائم (موجة 9-B)

fn containers_value_to_json(value: &onyx_rust_containers::bounds::Value) -> serde_json::Value {
    use onyx_rust_containers::bounds::Value;
    match value {
        Value::Bool(value) => serde_json::Value::Bool(*value),
        Value::Int(value) => serde_json::Value::from(*value),
        Value::String(value) => serde_json::Value::String(value.clone()),
        Value::List(list) => {
            serde_json::Value::Array(list.0.iter().map(containers_value_to_json).collect())
        }
        Value::Dict(dict) => serde_json::Value::Object(
            dict.0
                .iter()
                .map(|(key, value)| (key.clone(), containers_value_to_json(value)))
                .collect(),
        ),
    }
}

fn containers_value_from_json(
    value: &serde_json::Value,
) -> Option<onyx_rust_containers::bounds::Value> {
    use onyx_rust_containers::bounds::{DictValue, ListValue, Value};
    match value {
        serde_json::Value::Bool(value) => Some(Value::Bool(*value)),
        serde_json::Value::String(value) if value.len() <= 65_536 => {
            Some(Value::String(value.clone()))
        }
        serde_json::Value::Number(number) => number
            .as_i64()
            .and_then(|value| i32::try_from(value).ok())
            .map(Value::Int),
        serde_json::Value::Array(items) => {
            let mut converted = Vec::new();
            for item in items.iter().take(100_000) {
                converted.push(containers_value_from_json(item)?);
            }
            Some(Value::List(ListValue(converted)))
        }
        serde_json::Value::Object(map) => {
            let mut dict = DictValue::default();
            for (key, child) in map.iter().take(100_000) {
                dict.0
                    .insert(key.clone(), containers_value_from_json(child)?);
            }
            Some(Value::Dict(dict))
        }
        _ => None,
    }
}

impl crate::profile_store::PersistedProfileService for ProfileContainers {
    const SECTION: &'static str = "containers";

    fn export_persisted_state(&self) -> serde_json::Value {
        // prefs الحاويات الأربع المسجلة (تفعيل، قائمة
        // الحاويات، المستعملة محليًا، هدف تبويب جديد)
        // عبر واجهات PrefService المترجمة. بروفايل
        // off-the-record لا يحفظ شيئًا.
        if self.config.is_off_the_record {
            return serde_json::json!({ "off_the_record": true });
        }
        serde_json::json!({
            "enabled": self.prefs.get_boolean(pref_names::CONTAINERS_ENABLED),
            "list": containers_value_to_json(&onyx_rust_containers::bounds::Value::List(
                self.prefs.get_list(pref_names::CONTAINERS_LIST),
            )),
            "used": containers_value_to_json(&onyx_rust_containers::bounds::Value::Dict(
                self.prefs.get_dict(pref_names::LOCALLY_USED_CONTAINERS),
            )),
            "new_tab_target": containers_value_to_json(
                &onyx_rust_containers::bounds::Value::Dict(
                    self.prefs.get_dict(pref_names::NEW_TAB_TARGET),
                ),
            ),
        })
    }

    fn import_persisted_state(&mut self, state: &serde_json::Value) -> usize {
        use crate::profile_store::state_bool;
        use onyx_rust_containers::bounds::Value;
        if self.config.is_off_the_record {
            return 0;
        }
        let mut applied = 0;
        if let Some(enabled) = state_bool(state, "enabled") {
            self.prefs
                .set_boolean(pref_names::CONTAINERS_ENABLED, enabled);
            applied += 1;
        }
        if let Some(list) = state.get("list") {
            if let Some(Value::List(list)) = containers_value_from_json(list) {
                self.prefs.set_list(pref_names::CONTAINERS_LIST, list);
                applied += 1;
            }
        }
        for (key, name) in [
            ("used", pref_names::LOCALLY_USED_CONTAINERS),
            ("new_tab_target", pref_names::NEW_TAB_TARGET),
        ] {
            if let Some(dict) = state.get(key) {
                if let Some(Value::Dict(dict)) = containers_value_from_json(dict) {
                    self.prefs.set_dict(name, dict);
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
    use std::cell::Cell;

    fn deterministic_service() -> ProfileContainers {
        let id_counter = Cell::new(0u32);
        let temp_counter = Cell::new(0u32);
        ProfileContainers::with_generators(
            ProfileContainersConfig::default(),
            Box::new(move || {
                let n = id_counter.get();
                id_counter.set(n + 1);
                format!("550e8400-e29b-41d4-a716-44665544{n:04}")
            }),
            Box::new(move || {
                let n = temp_counter.get();
                temp_counter.set(n + 1);
                TemporaryContainerInputs {
                    uuid_lowercase: format!("550e8400-e29b-41d4-a716-44665545{n:04}"),
                    mnemonic: MnemonicOutcome::Ok("amber cedar delta".to_string()),
                    icon_choice: 0,
                    background_choice: 0,
                    color_provider: Some([0xFF2F_6FED; 8]),
                }
            }),
        )
    }

    #[test]
    fn profile_registers_prefs_and_default_containers() {
        let mut service = deterministic_service();
        assert!(service.feature_enabled());
        assert!(service.containers_enabled_pref());
        assert!(service.should_show_container_controls());
        let names: Vec<_> = service
            .pref_registrations()
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "brave.containers.enabled",
                "brave.containers.list",
                "brave.containers.used",
                "brave.containers.new_tab_target"
            ]
        );
        let containers = service.containers();
        assert_eq!(containers.len(), 4);
        assert_eq!(containers[1].name, "عمل");
        assert_eq!(service.new_tab_target(), None);
        assert_eq!(service.on_new_tab_requested(), NewTabOutcome::Plain);
    }

    #[test]
    fn settings_crud_reorder_target_and_notifications() {
        let mut service = deterministic_service();
        let added = service
            .add_container("تسوق", Icon::SHOPPING, 0xFF00_00FF)
            .expect("add");
        assert_eq!(added.id, "550e8400-e29b-41d4-a716-446655440000");
        assert_eq!(service.containers().len(), 5);
        assert_eq!(
            service.add_container("   ", Icon::STAR, 0xFF00_00FF),
            Err(ProfileContainersError::Operation(
                ContainerOperationError::InvalidName
            ))
        );
        assert_eq!(
            service.validate_container("صالح", Icon(99), 0xFF00_00FF),
            Some(ContainerOperationError::InvalidIcon)
        );

        let mut renamed = added.clone();
        renamed.name = "مشتريات".to_string();
        service.update_container(renamed).expect("update");
        assert_eq!(
            service.runtime_container_by_name("مشتريات").map(|c| c.id),
            Some(added.id.clone())
        );

        let mut ids: Vec<String> = service.containers().iter().map(|c| c.id.clone()).collect();
        ids.reverse();
        service.reorder_containers(&ids).expect("reorder");
        assert_eq!(service.containers()[0].id, added.id);
        assert_eq!(
            service.reorder_containers(&ids[..2]),
            Err(ProfileContainersError::Operation(
                ContainerOperationError::NotFound
            ))
        );

        service
            .set_new_tab_target(Some(NewTabTarget::ContainerId(added.id.clone())))
            .expect("target");
        assert_eq!(
            service.on_new_tab_requested(),
            NewTabOutcome::Container(
                service
                    .runtime_container_by_name("مشتريات")
                    .expect("runtime")
            )
        );
        assert!(service.used_container_ids().contains(&added.id));

        let notifications = service.settings_notifications();
        assert!(notifications.containers_changed_count >= 3);
        assert_eq!(notifications.new_tab_target_changed_count, 1);
        assert_eq!(
            notifications.last_new_tab_target,
            Some(NewTabTarget::ContainerId(added.id.clone()))
        );

        service.remove_container(&added.id).expect("remove");
        service.on_external_containers_changed();
        // الهدف حُذف مع حاويته عند إشعار التغير الخارجي.
        assert_eq!(service.new_tab_target(), None);
        assert_eq!(service.on_new_tab_requested(), NewTabOutcome::Plain);
    }

    #[test]
    fn command_line_switches_resolve_and_temporary_reused_by_name() {
        let mut service = deterministic_service();
        let named = service
            .on_command_line_tabs(&["--container=عمل".to_string()])
            .expect("named");
        assert_eq!(named.container_switch, "container");
        assert_eq!(named.temporary_container_switch, "temporary-container");
        let work_id = named.resolved_container_id.expect("work id");
        assert!(service.used_container_ids().contains(&work_id));

        let mut service = deterministic_service();
        let temporary = service
            .on_command_line_tabs(&[
                "--temporary-container".to_string(),
                "--container".to_string(),
                "جلسة".to_string(),
            ])
            .expect("temporary");
        let temporary_id = temporary.resolved_container_id.expect("temporary id");
        assert!(temporary_id.starts_with("t-"));
        // نفس الاسم في إطلاق لاحق يعيد المؤقتة نفسها.
        let again = service
            .on_command_line_tabs(&[
                "--temporary-container".to_string(),
                "--container=جلسة".to_string(),
            ])
            .expect("again");
        assert_eq!(again.resolved_container_id, Some(temporary_id));

        let mut service = deterministic_service();
        let plain = service
            .on_command_line_tabs(&["https://example.com".to_string()])
            .expect("plain");
        assert_eq!(plain.specifier, ContainerSpecifier::Monostate);
        assert_eq!(plain.resolved_container_id, None);
    }

    #[test]
    fn new_tab_temporary_and_ask_each_time() {
        let mut service = deterministic_service();
        service
            .set_new_tab_target(Some(NewTabTarget::TemporaryContainer(true)))
            .expect("target");
        match service.on_new_tab_requested() {
            NewTabOutcome::Temporary(container) => {
                assert!(container.id.starts_with("t-"));
                assert_eq!(container.name, "Amber cedar");
                assert!(service.used_container_ids().contains(&container.id));
            }
            other => panic!("expected temporary, got {other:?}"),
        }
        service
            .set_new_tab_target(Some(NewTabTarget::AskEachTime(true)))
            .expect("target");
        assert_eq!(service.on_new_tab_requested(), NewTabOutcome::AskEachTime);
    }

    #[test]
    fn session_encode_decode_and_tab_restore() {
        let service = deterministic_service();
        let work = service.runtime_container_by_name("عمل").expect("work");
        let encoded = service
            .encode_session_url(&work.id, "https://example.com/path")
            .expect("encoded");
        assert_eq!(
            encoded,
            format!("containers+{}:https://example.com/path", work.id)
        );
        let decoded = service.decode_session_url(&encoded).expect("decoded");
        assert_eq!(decoded.url, "https://example.com/path");
        assert_eq!(decoded.container_id, work.id);
        assert_eq!(service.decode_session_url("https://example.com"), None);
        assert_eq!(service.encode_session_url("", "https://example.com"), None);

        let config = service
            .storage_partition_config_for_container(&work.id)
            .expect("config");
        assert_eq!(config.partition_domain(), "containers");
        assert_eq!(config.partition_name(), work.id);
        assert!(!config.in_memory());

        let tabs = vec![
            ("https://example.com".to_string(), None),
            ("https://example.org".to_string(), Some(work.id.clone())),
        ];
        assert!(service
            .storage_partition_config_to_restore_from_tabs(&tabs, 0)
            .is_none());
        let restored = service
            .storage_partition_config_to_restore_from_tabs(&tabs, 1)
            .expect("restored");
        assert_eq!(restored.partition_name(), work.id);
        assert!(service
            .storage_partition_config_to_restore_from_tabs(&tabs, 5)
            .is_none());
    }

    #[test]
    fn orphan_cleanup_deletes_unreferenced_used_container() {
        let mut service = deterministic_service();
        let added = service
            .add_container("مؤقتة-الحذف", Icon::STAR, 0xFF00_00FF)
            .expect("add");
        service.open_tab_in_container(&added.id).expect("open");
        service.remove_container(&added.id).expect("remove");
        service.set_referenced_container_ids(BTreeSet::new());
        service.schedule_orphaned_cleanup();
        assert_eq!(service.deleted_storage_ids(), [added.id.as_str()]);
        assert!(!service.used_container_ids().contains(&added.id));
    }

    #[test]
    fn feature_disabled_is_explicit_gate_not_panic() {
        let mut service = ProfileContainers::new(ProfileContainersConfig {
            feature_enabled: Some(false),
            ..Default::default()
        });
        assert!(!service.feature_enabled());
        assert!(service.containers().is_empty());
        assert!(!service.should_show_container_controls());
        assert_eq!(
            service.add_container("عمل", Icon::WORK, 0xFF00_00FF),
            Err(ProfileContainersError::FeatureDisabled)
        );
        assert_eq!(
            service.on_command_line_tabs(&["--temporary-container".to_string()]),
            Err(ProfileContainersError::FeatureDisabled)
        );
        assert_eq!(
            service.on_new_tab_requested(),
            NewTabOutcome::FeatureDisabled
        );
        assert_eq!(
            service.encode_session_url("abc", "https://example.com"),
            None
        );
        assert_eq!(
            service.decode_session_url("containers+abc:https://example.com"),
            None
        );
        let tabs = vec![("https://example.com".to_string(), Some("abc".to_string()))];
        assert!(service
            .storage_partition_config_to_restore_from_tabs(&tabs, 0)
            .is_none());
        service.on_profile_shutdown();
    }

    #[test]
    fn confined_and_shutdown() {
        let mut service = deterministic_service();
        let work = service.runtime_container_by_name("عمل").expect("work");
        service.set_container_confined(&work.id);
        assert!(service.is_container_confined(&work.id));
        service.on_profile_shutdown();
    }
}
