//! TEAM7-LINK — مستدعون أحياء لجسور LINK-04
//! (`docs/TEAM6-REV-LINK-AR.md`): كانت
//! `drm_decision`/`completion_decision`/
//! `sweep_malware_blocklist`/`lifetime_expiry`/
//! `register_ntp_view`/`injection_js_for_site` وغيرها
//! تعريفًا وإعادة تصدير واختبارًا فقط، بلا مستدعٍ في
//! مسار تشغيل. [`LinkRuntime`] هنا هو طبقة التشغيل
//! الواحدة التي تجمع حالة البروفايل الحقيقية
//! (`Profile`/`SiteSettings`/`FilterEngine`/
//! `DownloadManager`/`ExtensionRegistry`/`HistoryStore`)
//! مع [`LinkedCrates`]، وكل حدث متصفح (بدء، تنقّل،
//! تبويب جديد، إتمام تنزيل، تحديث قائمة خبيثة، منح
//! إذن، طلب DRM...) يمر بها فيستدعي الجسر المترجم
//! ويطبّق نتيجته على الحالة ويرجع فعلًا مكتوب النوع
//! للمضيف/الصفحة.
//!
//! حدّ النطاق الصريح وقت كتابة TEAM7-LINK: استدعاء
//! المضيف C++ لهذه الطبقة عبر FFI وربط الصفحات بها
//! كان خطافًا أخيرًا (TEAM7-HOST-01). أُغلق ذلك في
//! TEAM7-INTEGRATION: `integration.rs` يملك هذه الطبقة
//! مع `OwnServices` ويستدعيه المضيفان الحيان عبر FFI
//! وصفحة الخدمات وصفحات التاريخ/الاستيراد؛ الأحداث
//! بلا سطح مضيف/صفحة بعد مسماة في
//! `docs/TEAM7-INTEGRATION-AR.md` لا مخفية.
//! GPC وحده كان حيًا أصلًا عبر FFI (FINAL-VERIFY)؛
//! هنا يُستدعى أيضًا من مسار التنقّل نفسه.

use std::path::Path;

use onyx_rust_containers::default_containers_list::DefaultContainerColors;
use onyx_rust_media::bounds::BuildFlags;

use crate::data_stage4::omaha4_built_for;
use crate::data_stage4::{
    drm_decision, gpc_header_for, lifetime_expired, lifetime_expiry, pdf_preview_bitmap_size,
    safe_browsing_threat_verdict, sanitized_accepted_accounts, threat_verdict,
    wallet_origin_accepted, DownloadCompletion, DownloadManager, DownloadRecord, DownloadState,
    DrmOptInDecision, HistoryStore, LifetimeExpiry, ThreatVerdict,
};

/// TF-08: سقف سجلات تنزيل منتهية تبقى بمحتواها (رابط/
/// اسم) في ذاكرة العملية. فوقه تُجرَّد بيانات الأقدم
/// (رابط/اسم/معرّف) مع بقاء الفهرس ثابتًا حتى لا تنكسر
/// خريطة فهارس المضيف في `integration.rs`؛ الحذف
/// الفعلي للصفوف بـ[`LinkRuntime::prune_finished_downloads`]
/// حين لا فهارس حية عند المنادي.
pub const MAX_RETAINED_FINISHED_DOWNLOADS: usize = 64;
/// TF-08: سقف انتهاءات أذونات محفوظة؛ فوقه يخرج الأقدم.
pub const MAX_PERMISSION_EXPIRIES: usize = 256;
use crate::extensions_stage5::{
    brave_api_permissions, component_update_may_run, ExtensionRegistry,
};
use crate::link_crates::{LinkedCrates, ServiceGate};
use crate::profile::Profile;
use crate::shields_engine::{FilterEngine, SiteSettings};
use crate::stage6_core::import_chromium_history_with_retention;

/// فعل التنقّل الذي يطبّقه المضيف: حقن مجمّع
/// (globals تجميل الكريت + حقن Shields للموقع)،
/// ترويسة GPC إن وجب، نوع حجب النطاق، وقواعد PSST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationOutcome {
    pub injection_js: String,
    pub gpc_header: Option<(&'static str, &'static str)>,
    /// `None`/`FirstPartyEphemeralStorage`/`Aggressive`
    /// كما تعداد الكريت، نصًا لحدّ FFI.
    pub domain_blocking: &'static str,
    pub psst_rules: Vec<String>,
}

/// فعل تبويب جديد: خلفية NTP من نموذج العداد المترجم
/// عبر `register_ntp_view`، وويدجت Talk، وشريط Web
/// Discovery — كلها بقرارات كريتاتها.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewTabOutcome {
    pub background_index: usize,
    pub talk_widget: bool,
    pub web_discovery_bar: bool,
}

/// حكم تهديد مجمّع لعرض تحذير: `Unknown` لا يُعرض
/// آمنًا أبدًا (قاعدة الجسر نفسه).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatAction {
    Block,
    Allow,
    UnknownNeverSafe,
}

/// token جلسة farbling لهذه العملية (موجة 15ب): كان
/// الحقن يستعمل token صفريًا فالتشويش ثابت عبر
/// الجلسات للأصل الواحد. المضيف (عملية المتصفح) يمرر
/// token جلسته عبر extra_info ثم FFI فيسري على كل
/// عمليات العارض؛ وغيابه (مضيف أقدم) يرجع لهذا
/// المولّد مرة واحدة عند إنشاء LinkRuntime — لا صفر
/// أبدًا. عشوائية نظام التشغيل حيث أمكن
/// (`/dev/urandom`)، وإلا خلط زمن/معرّف عملية بلا
/// ادعاء قوة تشفيرية (الغرض كسر الثبات عبر الجلسات).
fn session_farbling_token() -> onyx_rust_shields::FarblingToken {
    use std::io::Read;
    let mut bytes = [0u8; 16];
    let filled = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_ok();
    if !filled {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let mut state = nanos ^ (u64::from(std::process::id()) << 32) ^ 0x9e37_79b9_7f4a_7c15;
        for chunk in bytes.chunks_mut(8) {
            // splitmix64: انتشار كافٍ لبذرة تشويش.
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            chunk.copy_from_slice(&(z ^ (z >> 31)).to_le_bytes()[..chunk.len()]);
        }
    }
    let token = onyx_rust_shields::FarblingToken([
        u64::from_le_bytes(bytes[..8].try_into().unwrap_or([0; 8])),
        u64::from_le_bytes(bytes[8..].try_into().unwrap_or([0; 8])),
    ]);
    if token.0 == [0, 0] {
        onyx_rust_shields::FarblingToken([0x6a09_e667_f3bc_c909, 0xbb67_ae85_84ca_a73b])
    } else {
        token
    }
}

/// طبقة تشغيل الربط الواحدة لبروفايل واحد.
pub struct LinkRuntime {
    profile: Profile,
    site_settings: SiteSettings,
    filters: FilterEngine,
    /// token جلسة farbling الاحتياطي لهذه العملية
    /// (موجة 15ب؛ token المضيف يغلبه إن وصل).
    farbling_token: onyx_rust_shields::FarblingToken,
    /// نص فلاتر المستخدم (`filters.txt`) الحالي؛ إعادة
    /// البناء عند تغيره فقط (TEAM7-INTEGRATION: بلا هذا
    /// تضيع فلاتر المستخدم من الحقن عند استبدال
    /// `onyx_injection_js` بنداء التنقّل هنا).
    custom_filters: String,
    downloads: DownloadManager,
    extensions: ExtensionRegistry,
    history: HistoryStore,
    linked: LinkedCrates,
    /// انتهاءات أذونات محفوظة (أصل، انتهاء) — التخزين
    /// الذي كان غائبًا عن جسر العمر (LINK-04).
    permission_expiries: Vec<(String, LifetimeExpiry)>,
}

impl Default for LinkRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl LinkRuntime {
    pub fn new() -> Self {
        LinkRuntime {
            profile: Profile::default(),
            site_settings: SiteSettings::default(),
            filters: FilterEngine::bundled(),
            farbling_token: session_farbling_token(),
            custom_filters: String::new(),
            downloads: DownloadManager::default(),
            extensions: ExtensionRegistry::default(),
            history: HistoryStore::default(),
            linked: LinkedCrates::new(),
            permission_expiries: Vec::new(),
        }
    }

    /// مزامنة فلاتر المستخدم: إعادة بناء bundled +
    /// `add_list` عند تغير النص فقط، كما `BoundaryCore`
    /// في `ffi.rs` حرفيًا، فلا يضيع `filters.txt` من
    /// الحقن ولا يُعاد بناؤه مع كل تنقّل.
    pub fn set_custom_filters(&mut self, text: &str) {
        if text != self.custom_filters {
            self.custom_filters = text.to_string();
            self.filters = FilterEngine::bundled_with_custom(text);
        }
    }
    pub fn profile(&self) -> &Profile {
        &self.profile
    }
    pub fn site_settings(&self) -> &SiteSettings {
        &self.site_settings
    }
    pub fn linked_mut(&mut self) -> &mut LinkedCrates {
        &mut self.linked
    }
    pub fn profile_mut(&mut self) -> &mut Profile {
        &mut self.profile
    }
    pub fn site_settings_mut(&mut self) -> &mut SiteSettings {
        &mut self.site_settings
    }
    pub fn extensions_mut(&mut self) -> &mut ExtensionRegistry {
        &mut self.extensions
    }
    pub fn downloads(&self) -> &DownloadManager {
        &self.downloads
    }
    pub fn history(&self) -> &HistoryStore {
        &self.history
    }

    /// بدء البروفايل: حاويات افتراضية بقرار كريتها،
    /// ومحرك بحث افتراضي من بيانات search، وبوابة
    /// Talk الخدمية صريحة (لا VPN: بند 38).
    pub fn on_startup(
        &mut self,
        container_names: [String; 4],
        container_colors: Option<DefaultContainerColors>,
    ) -> (Vec<String>, String, ServiceGate) {
        let containers = self
            .linked
            .on_containers_startup(container_names, container_colors);
        let (engine_name, _, _) = self.linked.default_search_engine();
        let (_, _, talk_gate) = self.linked.on_talk_surface(true, false, true);
        (containers, engine_name, talk_gate)
    }

    /// تنقّل رئيسي لموقع: إعدادات الموقع المحسومة من
    /// المخزن المترجم تحكم الحقن (إطفاء Shields أو
    /// تجميل Allow = لا محددات/scriptlets، عبر
    /// `injection_js_for_site` الذي كان بلا مستدعٍ)،
    /// تسبقه globals تجميل كريت cosmetic-filters،
    /// وGPC بسياسة المنادي ومفتاح البروفايل، ونوع حجب
    /// النطاق بقراره المترجم، وقواعد PSST المطابقة.
    pub fn on_navigation(
        &mut self,
        host: &str,
        url: &str,
        gpc_policy: Option<bool>,
        de_amp_enabled: bool,
    ) -> NavigationOutcome {
        self.on_navigation_with_token(host, url, gpc_policy, de_amp_enabled, None)
    }

    /// كـ[`LinkRuntime::on_navigation`] مع token جلسة
    /// farbling من المضيف (موجة 15ب): عملية المتصفح
    /// تولّده مرة لكل جلسة/نافذة خاصة وتمرره عبر
    /// extra_info فلا يتبدل بتبدل عملية العارض بين
    /// التبويبات. `None` أو صفري = token هذه العملية
    /// الاحتياطي، لا الصفر الذي كان يثبّت التشويش عبر
    /// الجلسات.
    pub fn on_navigation_with_token(
        &mut self,
        host: &str,
        url: &str,
        gpc_policy: Option<bool>,
        de_amp_enabled: bool,
        host_token: Option<onyx_rust_shields::FarblingToken>,
    ) -> NavigationOutcome {
        let site = self.site_settings.for_host(host);
        let gpc = site
            .enabled
            .then(|| gpc_header_for(self.profile.gpc_enabled, gpc_policy))
            .flatten();
        // TF-09: `cosmetic=Allow` (أو Shields مطفأة) يعني
        // لا تجميل إطلاقًا — ولا `scriptletGlobals` التي
        // كانت تُحقن دائمًا قبل المحددات خلافًا لتعليق
        // «Allow = لا scriptlets». البوابة نفسها التي
        // تحكم المحددات/scriptlets في `injection_js_for_site`.
        let mut injection_js = if site.cosmetic_injection_enabled() {
            self.linked.cosmetic_globals_script(de_amp_enabled, false)
        } else {
            String::new()
        };
        let token = match host_token {
            Some(token) if token.0 != [0, 0] => token,
            _ => self.farbling_token,
        };
        injection_js.push_str(&self.filters.injection_js_for_site_with_token(
            host,
            gpc.is_some(),
            &site,
            token,
        ));
        // إعادة تسمية زر متجر Google لهويتنا كما مكوّن
        // Brave (`webstore.ts`)؛ مكوّن مدمج لا تجميل
        // Shields، فلا تحكمها بوابة cosmetic أعلاه.
        // النطاق نطاقا manifest الأصل فقط
        // (`crx_install::is_webstore_url`)، ونصوص
        // اللغات الـ68 من مرجع Brave بهويتنا. المتجر
        // في المنتج يفتح غالبًا في نافذة المدير
        // الأصلي (shell/EXT-002) وحقنها هناك والعارض
        // (إطار رئيسي وفرعي) من المصدر نفسه؛ هذا
        // الربط يغطي تنقّل التبويب شبكة أمان.
        if crate::crx_install::is_webstore_url(url) {
            injection_js.push_str(crate::crx_install::webstore_relabel_js());
        }
        let domain_blocking = match self.site_settings.domain_blocking_type(host, true) {
            onyx_rust_shields::site::DomainBlockingType::None => "None",
            onyx_rust_shields::site::DomainBlockingType::FirstPartyEphemeralStorage => {
                "FirstPartyEphemeralStorage"
            }
            onyx_rust_shields::site::DomainBlockingType::Aggressive => "Aggressive",
        };
        NavigationOutcome {
            injection_js,
            gpc_header: gpc,
            domain_blocking,
            psst_rules: self.linked.psst_rules_for_url(url),
        }
    }

    /// تبويب جديد: `register_ntp_view` (كان اختبارًا
    /// فقط والمضيف يستعمل `% 4` موازيًا) يدوّر الخلفية
    /// بنموذج العداد المترجم ويحفظ الحالة في البروفايل.
    pub fn on_new_tab(&mut self, now_micros: i64) -> NewTabOutcome {
        self.on_new_tab_with_talk(now_micros, true, false)
    }

    /// تبويب جديد بإعدادَي Talk المحفوظين للبروفايل
    /// (TEAM15: `brave.new_tab_page.show_together`
    /// و`brave.talk.disabled_by_policy`) بدل قيم
    /// ثابتة؛ قرار الإظهار من كريت talk المترجم نفسه
    /// عبر `on_talk_surface`.
    pub fn on_new_tab_with_talk(
        &mut self,
        now_micros: i64,
        show_talk_widget_pref: bool,
        talk_disabled_by_policy: bool,
    ) -> NewTabOutcome {
        let background_index = self.profile.register_ntp_view();
        let (talk_widget, _, _) =
            self.linked
                .on_talk_surface(true, talk_disabled_by_policy, show_talk_widget_pref);
        NewTabOutcome {
            background_index,
            talk_widget,
            web_discovery_bar: self.linked.on_web_discovery_bar(false, false, now_micros),
        }
    }

    /// طلب Widevine من صفحة: قرار DRM المترجم بمصدر
    /// Tor الحقيقي من حالة كريت tor المربوطة (كان
    /// `is_tor` بلا مصدر). تفعيل CDM نفسه مقابلنا.
    pub fn on_drm_request(
        &self,
        flags: BuildFlags,
        widevine_opted_in: bool,
        ask_widevine_install: bool,
        page_requested_widevine: bool,
    ) -> DrmOptInDecision {
        drm_decision(
            flags,
            self.linked.tor_profile_active(),
            widevine_opted_in,
            ask_widevine_install,
            page_requested_widevine,
        )
    }

    /// معاينة PDF: حجم الـbitmap بحساب media المترجم.
    pub fn on_pdf_preview(&self, width_points: f32, height_points: f32) -> (i32, i32) {
        pdf_preview_bitmap_size(width_points, height_points)
    }

    /// تسجيل تنزيل بدأه المضيف؛ يعيد فهرسه لبوابة الإتمام.
    /// TF-08: إعلان مكرر لنفس التنزيل الحي (معرّف غير
    /// صفري + رابط نفسه) يعيد الفهرس القائم ولا ينشئ
    /// سجلًا جديدًا — فإتمام مكرر بعد إزالة فهرس المضيف
    /// يصطدم بسجل `Complete` فترجع البوابة `None` ولا
    /// يُعاد التجريد/الإعلان. معرّف صفري (سجل قديم غير
    /// حي) لا يُدمج أبدًا.
    pub fn on_download_started(&mut self, record: DownloadRecord) -> usize {
        if record.id != 0 {
            if let Some(idx) = self
                .downloads
                .items
                .iter()
                .position(|item| item.id == record.id && item.url == record.url)
            {
                return idx;
            }
        }
        let existing: Vec<String> = self
            .downloads
            .items
            .iter()
            .map(|item| item.file_name.clone())
            .collect();
        let idx = self.downloads.add(record, &existing);
        self.scrub_finished_downloads_over_cap();
        idx
    }

    /// TF-08: تجريد بيانات سجلات منتهية فوق السقف
    /// (الأقدم أولًا): رابط واسم ومعرّف تُمسح فلا تبقى
    /// بيانات تنزيل خاص/عادي في الذاكرة طوال العملية،
    /// والحالة والفهرس يبقيان فلا تنكسر فهارس حية.
    /// يعيد عدد المجرَّدة في هذا النداء.
    pub fn scrub_finished_downloads_over_cap(&mut self) -> usize {
        let finished: Vec<usize> = self
            .downloads
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                matches!(
                    item.state,
                    DownloadState::Complete | DownloadState::Canceled
                ) && (!item.url.is_empty() || !item.file_name.is_empty())
            })
            .map(|(idx, _)| idx)
            .collect();
        let excess = finished
            .len()
            .saturating_sub(MAX_RETAINED_FINISHED_DOWNLOADS);
        for idx in finished.into_iter().take(excess) {
            let item = &mut self.downloads.items[idx];
            item.id = 0;
            item.url.clear();
            item.url.shrink_to_fit();
            item.file_name.clear();
            item.file_name.shrink_to_fit();
        }
        excess
    }

    /// TF-08: حذف صفوف المنتهية فعليًا من المدير.
    /// **يغيّر الفهارس**، فلا يناديه مالك خريطة فهارس
    /// (`integration.rs`) إلا وخريطته فارغة — وهو ما
    /// يفعله بعد كل إتمام مع شاهد بصمة ضد التكرار
    /// (`docs/TEAM8-TF456-AR.md`). يعيد عدد المحذوفة.
    pub fn prune_finished_downloads(&mut self) -> usize {
        let before = self.downloads.items.len();
        self.downloads.clear_finished();
        before - self.downloads.items.len()
    }

    /// TF-08: مسح تاريخ آخر قصّ من الذاكرة فورًا بدل
    /// بقائه (ومنه تاريخ خاص) حتى القصّ التالي.
    pub fn clear_history(&mut self) {
        self.history.records.clear();
        self.history.records.shrink_to_fit();
    }

    /// TF-08: تسلسل التاريخ المقصوص ثم مسحه في نداء
    /// واحد، حتى لا ينسى المنادي المسح بعد القراءة.
    pub fn serialize_history_and_clear(&mut self) -> String {
        let serialized = self.history.serialize();
        self.clear_history();
        serialized
    }

    /// TF-08: عزل/تنظيف حالة البروفايل العابرة عند
    /// تبديل بروفايل/إغلاق نافذة خاصة: تاريخ وتنزيلات
    /// وأذونات وفلاتر مستخدم وإعدادات موقع وبروفايل
    /// وإضافات ترجع لافتراضها، فلا تحكم حالة بروفايل
    /// سابق بروفايلًا لاحقًا في العملية نفسها. يناديه
    /// `integration.rs` عبر FFI عند تدمير نافذة خاصة
    /// في المضيفين (`docs/TEAM8-TF456-AR.md`).
    pub fn reset_transient_state(&mut self) {
        self.profile = Profile::default();
        self.site_settings = SiteSettings::default();
        self.custom_filters.clear();
        self.custom_filters.shrink_to_fit();
        self.filters = FilterEngine::bundled();
        self.downloads = DownloadManager::default();
        self.extensions = ExtensionRegistry::default();
        self.linked = LinkedCrates::new();
        self.clear_history();
        self.permission_expiries.clear();
        self.permission_expiries.shrink_to_fit();
    }

    /// إتمام تنزيل: بوابة IPTC المترجمة
    /// (`completion_decision` كان اختبارًا فقط والمضيف
    /// يعلن الإتمام بنفسه). `BlockedStrippingStarted`
    /// يعني على المضيف تشغيل تجريد IPTC ثم الرد بـ
    /// [`Self::on_iptc_stripped`].
    pub fn on_download_complete(
        &mut self,
        idx: usize,
        iptc_feature_enabled: bool,
        supported_image_path: bool,
        upstream_ready: bool,
    ) -> Option<DownloadCompletion> {
        let outcome = self.downloads.completion_decision(
            idx,
            iptc_feature_enabled,
            supported_image_path,
            || upstream_ready,
        );
        if outcome == Some(DownloadCompletion::Ready) {
            self.scrub_finished_downloads_over_cap();
        }
        outcome
    }

    /// رد تجريد IPTC ثم إعادة بوابة الإتمام فورًا:
    /// صورة جُرّدت تُتمّ هنا، لا إعلان إتمام قبلها.
    pub fn on_iptc_stripped(
        &mut self,
        idx: usize,
        stripped: bool,
        upstream_ready: bool,
    ) -> Option<DownloadCompletion> {
        if !self.downloads.on_iptc_stripped(idx, stripped) {
            return None;
        }
        let outcome = self
            .downloads
            .completion_decision(idx, true, true, || upstream_ready);
        if outcome == Some(DownloadCompletion::Ready) {
            self.scrub_finished_downloads_over_cap();
        }
        outcome
    }

    /// تحديث قائمة إضافات خبيثة: المسح المترجم
    /// (`sweep_malware_blocklist` كان اختبارًا فقط)
    /// يعطّل المدرجة فعلًا، وميزات Brave API وتصنيف
    /// كل مثبتة يُعرضان للواجهة بقراري الجسر. جلب
    /// القائمة خدمة مقابلنا؛ القائمة تصل مدخلًا.
    pub fn on_extension_blocklist_update(
        &mut self,
        safe_browsing_database_ready: bool,
        extension_service_present: bool,
        blocklisted_ids: &[String],
        channel: &str,
    ) -> (Vec<String>, Vec<(String, Vec<String>)>) {
        let disabled = self.extensions.sweep_malware_blocklist(
            safe_browsing_database_ready,
            extension_service_present,
            blocklisted_ids,
        );
        let api_surface = self
            .extensions
            .items
            .iter()
            .map(|ext| {
                let _ = ext.id_class();
                (ext.id.clone(), brave_api_permissions(ext, channel))
            })
            .collect();
        (disabled, api_surface)
    }

    /// فحص تحديث مكوّنات: قرارا updater المترجمان
    /// (`component_update_may_run`/`omaha4_built_for`
    /// كانا اختبارًا فقط). الجلب نفسه مقابلنا.
    pub fn on_component_update_check(
        &self,
        is_component_update_disabled: bool,
        allow_switch_present: bool,
        enable_updater: bool,
        is_mac: bool,
    ) -> (bool, bool) {
        (
            component_update_may_run(is_component_update_disabled, allow_switch_present),
            omaha4_built_for(enable_updater, is_mac),
        )
    }

    /// منح إذن موقع بخيار عمر: الانتهاء المترجم
    /// (`lifetime_expiry` كان إعادة تصدير فقط) يُحفظ
    /// في الحالة هنا؛ فهرس فاسد يُرفض بلا حفظ.
    pub fn on_permission_grant(
        &mut self,
        origin: &str,
        lifetime_option_index: usize,
        now_unix: i64,
    ) -> Option<LifetimeExpiry> {
        let expiry = lifetime_expiry(lifetime_option_index, now_unix)?;
        self.permission_expiries
            .retain(|(saved, _)| saved != origin);
        // TF-08: سقف صريح؛ الأقدم يخرج أولًا فلا تراكم
        // أصول بلا حد طوال عمر العملية.
        while self.permission_expiries.len() >= MAX_PERMISSION_EXPIRIES {
            self.permission_expiries.remove(0);
        }
        self.permission_expiries.push((origin.to_string(), expiry));
        Some(expiry)
    }

    /// مسح انتهاءات الأذونات عند بدء/تنقّل: المنتهي
    /// بوقته (`lifetime_expired`) يُحذف ويُعاد اسأل،
    /// و`PageClose` يبقى حتى إغلاق صفحته، و`Forever`
    /// لا ينتهي. يعيد الأصول المنتهية المحذوفة.
    pub fn sweep_expired_permissions(&mut self, now_unix: i64) -> Vec<String> {
        let mut removed = Vec::new();
        self.permission_expiries.retain(|(origin, expiry)| {
            let expired = match expiry {
                LifetimeExpiry::AtUnix(at) => lifetime_expired(*at, now_unix),
                LifetimeExpiry::PageClose | LifetimeExpiry::Forever => false,
            };
            if expired {
                removed.push(origin.clone());
            }
            !expired
        });
        removed
    }

    /// إغلاق صفحة: أذونات `PageClose` لأصلها تموت معها.
    pub fn on_page_close(&mut self, origin: &str) -> usize {
        let before = self.permission_expiries.len();
        self.permission_expiries
            .retain(|(saved, expiry)| !(saved == origin && *expiry == LifetimeExpiry::PageClose));
        before - self.permission_expiries.len()
    }

    /// طلب إذن محفظة من موقع: حارس الحسابات الفارغة
    /// وقبول الأصل بقراري permissions المترجمين
    /// (كانا إعادة تصدير فقط). يعيد (مقبول، عدد
    /// الحسابات بعد التنقية).
    pub fn on_wallet_origin_request(&self, origin: &str, accounts: &[String]) -> (bool, usize) {
        (
            wallet_origin_accepted(origin, accounts),
            sanitized_accepted_accounts(accounts).len(),
        )
    }

    /// تقرير تهديد لتنزيل/صفحة: حكما security
    /// المترجمان (كانا إعادة تصدير فقط) مجمّعين لفعل
    /// واحد؛ المجهول لا يُعرض آمنًا.
    pub fn on_threat_report(
        &self,
        safety_net_threats: &[i32],
        safe_browsing_threat_type: i32,
    ) -> ThreatAction {
        match (
            threat_verdict(safety_net_threats),
            safe_browsing_threat_verdict(safe_browsing_threat_type),
        ) {
            (ThreatVerdict::Threat(_), _) | (_, ThreatVerdict::Threat(_)) => ThreatAction::Block,
            (ThreatVerdict::NoThreat, ThreatVerdict::NoThreat) => ThreatAction::Allow,
            _ => ThreatAction::UnknownNeverSafe,
        }
    }

    /// كتابة pref في الوضع الخاص: قائمة الثبات
    /// المترجمة (`is_persistent_in_incognito` كان
    /// اختبارًا فقط) تحسم ما ينجو من ملف الخاص.
    pub fn incognito_pref_persists(&self, pref_name: &str) -> bool {
        Profile::is_persistent_in_incognito(pref_name)
    }
    pub fn incognito_persistent_pref_count(&self) -> usize {
        Profile::incognito_persistent_pref_names().len()
    }

    /// تحميل تاريخ البروفايل مع قصّ الاحتفاظ فورًا
    /// (`parse_with_retention` كان اختبارًا فقط
    /// والمسارات الحية تحمل الخام بلا قصّ: LINK-05).
    /// قيمة pref الاحتفاظ مدخل المنادي، لا افتراض صامت.
    pub fn on_history_load(
        &mut self,
        text: &str,
        now_unix: i64,
        retention_days_pref: i32,
    ) -> (usize, usize) {
        let (store, pruned) =
            HistoryStore::parse_with_retention(text, now_unix, retention_days_pref);
        let kept = store.records.len();
        self.history = store;
        (kept, pruned)
    }

    /// استيراد تاريخ Chromium مع القصّ نفسه
    /// (`import_chromium_history_with_retention` كان
    /// اختبارًا فقط وصفحة الاستيراد تستعمل بلا قصّ).
    pub fn on_history_import(
        &mut self,
        history_sqlite_path: &Path,
        limit: usize,
        now_unix: i64,
        retention_days_pref: i32,
    ) -> Result<(usize, usize), String> {
        import_chromium_history_with_retention(
            history_sqlite_path,
            &mut self.history,
            limit,
            now_unix,
            retention_days_pref,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_stage4::DownloadState;
    use crate::extensions_stage5::ExtensionInfo;

    fn desktop_flags() -> BuildFlags {
        BuildFlags {
            is_linux: false,
            is_android: false,
            arch_cpu_x86_64: true,
            enable_widevine_cdm_component: true,
            bundle_widevine_cdm: false,
        }
    }

    #[test]
    fn navigation_new_tab_drm_pdf_live() {
        let mut runtime = LinkRuntime::new();
        let nav = runtime.on_navigation("example.com", "https://example.com/", None, false);
        assert!(nav.injection_js.contains("scriptletGlobals"));
        assert!(!nav.domain_blocking.is_empty());
        // إطفاء Shields للموقع يقتل GPC والحقن التجميلـي.
        runtime
            .site_settings_mut()
            .set_enabled_for_host("example.com", false);
        let nav = runtime.on_navigation("example.com", "https://example.com/", Some(true), false);
        assert_eq!(nav.gpc_header, None);

        let tab = runtime.on_new_tab(1_000_000);
        assert!(tab.background_index < 64);
        assert!(!tab.web_discovery_bar);

        // Tor مصدره حالة الكريت: نافذة Tor تحظر عرض DRM.
        assert_ne!(
            runtime.on_drm_request(desktop_flags(), false, true, true),
            DrmOptInDecision::Blocked
        );
        runtime.linked_mut().on_tor_window(true, 9050);
        assert_eq!(
            runtime.on_drm_request(desktop_flags(), false, true, true),
            DrmOptInDecision::Blocked
        );
        assert_eq!(runtime.on_pdf_preview(72.0, 72.0), (300, 300));
    }

    #[test]
    fn webstore_navigation_relabels_button_to_onyx_rust() {
        let mut runtime = LinkRuntime::new();
        let nav = runtime.on_navigation(
            "chromewebstore.google.com",
            "https://chromewebstore.google.com/detail/x/\
             cjpalhdlnbpafiamejdnhcphjbkeiagm",
            None,
            false,
        );
        assert!(nav.injection_js.contains("Add to ONYX RUST"));
        assert!(nav.injection_js.contains("Remove from ONYX RUST"));
        assert!(!nav.injection_js.contains("Add to Brave"));
        // موقع عادي: لا سكربت متجر في حقنه.
        let nav = runtime.on_navigation("example.com", "https://example.com/", None, false);
        assert!(!nav.injection_js.contains("Add to ONYX RUST"));
    }

    #[test]
    fn download_completion_iptc_gate_live() {
        let mut runtime = LinkRuntime::new();
        let idx = runtime.on_download_started(DownloadRecord {
            id: 1,
            started_unix: 0,
            url: "https://example.com/photo.jpg".into(),
            file_name: "photo.jpg".into(),
            received_bytes: 10,
            total_bytes: 10,
            state: DownloadState::InProgress,
        });
        // صورة مدعومة بلا تجريد: الإتمام محجوب لا معلن.
        let blocked = runtime.on_download_complete(idx, true, true, true);
        assert!(matches!(
            blocked,
            Some(DownloadCompletion::BlockedStrippingStarted)
        ));
        assert_eq!(
            runtime.downloads().items[idx].state,
            DownloadState::InProgress
        );
        // بعد رد التجريد يتم الإتمام عبر البوابة نفسها.
        assert_eq!(
            runtime.on_iptc_stripped(idx, true, true),
            Some(DownloadCompletion::Ready)
        );
        assert_eq!(
            runtime.downloads().items[idx].state,
            DownloadState::Complete
        );
    }

    #[test]
    fn tf09_cosmetic_allow_injects_no_globals() {
        let mut runtime = LinkRuntime::new();
        runtime.set_custom_filters("example.com##.ad-banner\n");
        // الافتراضي (BlockThirdParty): globals + محددات.
        let nav = runtime.on_navigation("example.com", "https://example.com/", None, false);
        assert!(
            nav.injection_js.contains("scriptletGlobals"),
            "{}",
            nav.injection_js
        );
        assert!(nav.injection_js.contains(".ad-banner"));
        // Allow: لا globals ولا محددات ولا scriptlets.
        runtime
            .site_settings_mut()
            .set_cosmetic_for_host("example.com", onyx_rust_shields::ControlType::Allow);
        let nav = runtime.on_navigation("example.com", "https://example.com/", None, false);
        assert!(
            !nav.injection_js.contains("scriptletGlobals"),
            "{}",
            nav.injection_js
        );
        assert!(
            !nav.injection_js.contains(".ad-banner"),
            "{}",
            nav.injection_js
        );
        assert!(
            !nav.injection_js.contains("__onyx_scriptlet="),
            "{}",
            nav.injection_js
        );
        // إطفاء Shields كله: لا globals أيضًا.
        runtime
            .site_settings_mut()
            .set_cosmetic_for_host("example.com", onyx_rust_shields::ControlType::Block);
        runtime
            .site_settings_mut()
            .set_enabled_for_host("example.com", false);
        let nav = runtime.on_navigation("example.com", "https://example.com/", Some(true), false);
        assert!(
            !nav.injection_js.contains("scriptletGlobals"),
            "{}",
            nav.injection_js
        );
        assert_eq!(nav.gpc_header, None);
    }

    fn finished_record(id: u32) -> DownloadRecord {
        DownloadRecord {
            id,
            started_unix: 0,
            url: format!("https://example.com/{id}.bin"),
            file_name: format!("{id}.bin"),
            received_bytes: 1,
            total_bytes: 1,
            state: DownloadState::InProgress,
        }
    }

    #[test]
    fn tf08_duplicate_completion_and_state_cleanup() {
        let mut runtime = LinkRuntime::new();
        let idx = runtime.on_download_started(finished_record(7));
        assert_eq!(
            runtime.on_download_complete(idx, true, false, true),
            Some(DownloadCompletion::Ready)
        );
        // إعلان مكرر (نفس المعرّف والرابط) لا ينشئ سجلًا
        // جديدًا ولا يعيد فتح بوابة الإتمام/التجريد.
        let again = runtime.on_download_started(finished_record(7));
        assert_eq!(again, idx);
        assert_eq!(runtime.downloads().items.len(), 1);
        assert_eq!(runtime.on_download_complete(again, true, true, true), None);
        // معرّف صفري لا يُدمج.
        let a = runtime.on_download_started(finished_record(0));
        let b = runtime.on_download_started(finished_record(0));
        assert_ne!(a, b);

        // فوق السقف تُجرَّد بيانات الأقدم والفهارس ثابتة.
        let mut runtime = LinkRuntime::new();
        for id in 1..=(MAX_RETAINED_FINISHED_DOWNLOADS as u32 + 5) {
            let i = runtime.on_download_started(finished_record(id));
            assert_eq!(
                runtime.on_download_complete(i, true, false, true),
                Some(DownloadCompletion::Ready)
            );
        }
        let with_data = runtime
            .downloads()
            .items
            .iter()
            .filter(|item| !item.url.is_empty())
            .count();
        assert_eq!(with_data, MAX_RETAINED_FINISHED_DOWNLOADS);
        assert!(runtime.downloads().items[0].url.is_empty());
        assert_eq!(runtime.downloads().items[0].state, DownloadState::Complete);
        // الحذف الفعلي عند خريطة فهارس فارغة.
        assert_eq!(
            runtime.prune_finished_downloads(),
            MAX_RETAINED_FINISHED_DOWNLOADS + 5
        );
        assert!(runtime.downloads().items.is_empty());

        // تاريخ آخر قصّ لا يبقى بعد التسلسل، والعزل يمسح الكل.
        let now = 1_800_000_000i64;
        let text = format!("{now}\thttps://private.test/\tسر\n");
        runtime.on_history_load(&text, now, 90);
        let serialized = runtime.serialize_history_and_clear();
        assert!(serialized.contains("private.test"));
        assert!(runtime.history().records.is_empty());
        runtime.on_history_load(&text, now, 90);
        runtime.set_custom_filters("example.com##.x\n");
        runtime
            .on_permission_grant("https://a.test", 0, 100)
            .unwrap();
        runtime.reset_transient_state();
        assert!(runtime.history().records.is_empty());
        assert!(runtime.downloads().items.is_empty());
        assert!(runtime.permission_expiries.is_empty());
        let nav = runtime.on_navigation("example.com", "https://example.com/", None, false);
        assert!(!nav.injection_js.contains(".x{") && !nav.injection_js.contains("\".x\""));
    }

    #[test]
    fn malware_lifetime_wallet_threat_live() {
        let mut runtime = LinkRuntime::new();
        let ext = ExtensionInfo {
            id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            name: "x".into(),
            version: "1".into(),
            manifest_version: 3,
            description: String::new(),
            permissions: vec!["tabs".into()],
            host_permissions: Vec::new(),
            content_scripts: Vec::new(),
            has_background: false,
            has_popup: false,
            path: "/tmp/x".into(),
            enabled: true,
            manifest_hash: String::new(),
        };
        let id = ext.id.clone();
        runtime.extensions_mut().install(ext).unwrap();
        // حارس المسح: بلا قاعدة جاهزة لا تعطيل.
        let (disabled, _) =
            runtime.on_extension_blocklist_update(false, true, std::slice::from_ref(&id), "stable");
        assert!(disabled.is_empty());
        let (disabled, surface) =
            runtime.on_extension_blocklist_update(true, true, std::slice::from_ref(&id), "stable");
        assert_eq!(disabled, vec![id.clone()]);
        assert_eq!(surface.len(), 1);
        assert!(!runtime.extensions_mut().items[0].enabled);

        assert_eq!(
            runtime.on_component_update_check(true, false, true, false),
            (false, false)
        );
        assert!(runtime.on_component_update_check(true, true, true, true).0);

        // عمر إذن: خيار فاسد يُرفض، وPageClose يموت بالإغلاق.
        assert_eq!(runtime.on_permission_grant("https://a.test", 99, 100), None);
        let expiry = runtime
            .on_permission_grant("https://a.test", 0, 100)
            .unwrap();
        assert_eq!(expiry, LifetimeExpiry::PageClose);
        assert!(runtime.sweep_expired_permissions(i64::MAX).is_empty());
        assert_eq!(runtime.on_page_close("https://a.test"), 1);
        // خيار بمدة ينتهي بوقته في المسح.
        if let Some(LifetimeExpiry::AtUnix(at)) =
            runtime.on_permission_grant("https://b.test", 1, 100)
        {
            assert_eq!(
                runtime.sweep_expired_permissions(at),
                vec!["https://b.test"]
            );
        }

        let (accepted, kept) = runtime.on_wallet_origin_request("https://a.test", &[String::new()]);
        assert!(!accepted);
        assert_eq!(kept, 0);

        assert_eq!(
            runtime.on_threat_report(&[], 999),
            ThreatAction::UnknownNeverSafe
        );
        assert!(runtime.incognito_persistent_pref_count() > 0);
        assert!(!runtime.incognito_pref_persists("brave.no_such_pref"));
    }

    #[test]
    fn history_retention_and_startup_live() {
        let mut runtime = LinkRuntime::new();
        let now = 1_800_000_000i64;
        let old = now - 200 * 86_400;
        let text = format!("{old}\thttps://old.test/\told\n{now}\thttps://new.test/\tnew\n");
        let (kept, pruned) = runtime.on_history_load(&text, now, 90);
        assert_eq!((kept, pruned), (1, 1));
        // «للأبد» (-1) لا يقصّ شيئًا.
        let (kept, pruned) = runtime.on_history_load(&text, now, -1);
        assert_eq!((kept, pruned), (2, 0));

        let (containers, engine, talk_gate) =
            runtime.on_startup(["أ", "ب", "ج", "د"].map(String::from), None);
        assert!(containers.is_empty()); // بلا ألوان Nala: صريح
        assert_eq!(engine, "DuckDuckGo");
        let _ = talk_gate;
    }

    #[test]
    fn wave15b_farbling_session_token_not_zero() {
        // موجة 15ب: token المضيف يحكم بذرة farbling
        // حتميًا عبر العمليات، وغيابه يرجع لtoken جلسة
        // العملية الثابت داخلها — لا الصفري أبدًا.
        use onyx_rust_shields::FarblingToken;
        let token_a = FarblingToken([0x1111_2222_3333_4444, 0x5555_6666_7777_8888]);
        let token_b = FarblingToken([0x9999_aaaa_bbbb_cccc, 0xdddd_eeee_ffff_0001]);
        let mut r1 = LinkRuntime::new();
        let mut r2 = LinkRuntime::new();
        let nav_a1 = r1.on_navigation_with_token(
            "example.com",
            "https://example.com/",
            None,
            false,
            Some(token_a),
        );
        let nav_a2 = r2.on_navigation_with_token(
            "example.com",
            "https://example.com/",
            None,
            false,
            Some(token_a),
        );
        assert!(nav_a1.injection_js.contains("__onyx_farbling"));
        assert_eq!(nav_a1.injection_js, nav_a2.injection_js);
        let nav_b = r1.on_navigation_with_token(
            "example.com",
            "https://example.com/",
            None,
            false,
            Some(token_b),
        );
        assert_ne!(nav_a1.injection_js, nav_b.injection_js);
        // صفري من المضيف = احتياطي العملية، ثابت داخلها
        // ومختلف عن حقن token صفري صريح في المحرك.
        let nav_zero = r1.on_navigation_with_token(
            "example.com",
            "https://example.com/",
            None,
            false,
            Some(FarblingToken([0, 0])),
        );
        let nav_none = r1.on_navigation("example.com", "https://example.com/", None, false);
        assert_eq!(nav_zero.injection_js, nav_none.injection_js);
        assert_ne!(r1.farbling_token.0, [0, 0]);
    }
}
