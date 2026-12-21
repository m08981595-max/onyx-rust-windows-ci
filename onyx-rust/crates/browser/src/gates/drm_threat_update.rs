use super::*;

// ---------- 2ب) TEAM12-DRM-THREAT: CDM مرخّص وعميل تهديد موقّع ----------
//
// السلوك والإعدادات والافتراضات كما Brave من مصدره
// (SPEC بند 36) بهوية ONYX ونظائرنا، بلا endpoints
// ولا مفاتيح ولا هوية Brave/Google في الكود:
// - Widevine مطفأ افتراضيًا (`widevine_opted_in=false`)
//   والسؤال عند طلب موقع مفعّل افتراضيًا
//   (`ask_widevine_install=true`)؛ قبول الطلب يفعّل
//   عالميًا ورفضه مع «لا تسأل مجددًا» يطفئ السؤال،
//   ونافذة Tor لا تعرض الطلب ولا تجلب المكوّن أبدًا،
//   وLinux غير x64 لا يعرض الطلب (المكوّن غير متاح
//   علنًا هناك في الأصل).
// - حماية التصفح Standard افتراضيًا (قائمة محلية)،
//   وEnhanced اختيار صريح، وOff إطفاء كامل؛ تقارير
//   Safe Browsing الموسعة/Scout والفحص العميق
//   مطفأة افتراضيًا في الأصل ولا تُفعَّل من عندنا.
// قيود الترخيص/الخادم موثقة في
// `docs/TEAM12-DRM-THREAT-AR.md`: لا CDM بلا ترخيص
// رسمي، ولا بيانات لأي مصدر تهديد قبل موافقة صريحة.

/// حالة ترخيص Widevine كما يثبتها بناء/إعداد
/// التوزيع، لا مفتاح مستخدم: اتفاقية ترخيص رسمية
/// مع Google وحدها تفتح مسار CDM، وعلى Windows/
/// macOS يلزم فوقها اعتماد VMP (Verified Media
/// Path) بتوقيع تقبله Widevine، وإلا رفضت خوادم
/// تراخيص الإنتاج العميل غير الموثّق. الافتراضي
/// عندنا `NotLicensed` حتى يقوم الترخيص فعلًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidevineLicenseState {
    NotLicensed,
    /// مرخّص رسميًا بلا اعتماد VMP: يكفي حيث لا
    /// VMP أصلًا (Linux)، ولا يكفي Windows/macOS.
    LicensedWithoutVmp,
    LicensedWithVmp,
}

impl WidevineLicenseState {
    fn licensed(self) -> bool {
        !matches!(self, WidevineLicenseState::NotLicensed)
    }
    fn sufficient_for(self, platform: CdmPlatform) -> bool {
        match platform {
            CdmPlatform::WindowsX64
            | CdmPlatform::WindowsArm64
            | CdmPlatform::MacX64
            | CdmPlatform::MacArm64 => {
                matches!(self, WidevineLicenseState::LicensedWithVmp)
            }
            CdmPlatform::LinuxX64 | CdmPlatform::LinuxArm64 => self.licensed(),
        }
    }
}

/// خطة CDM التالية كما سلوك الأصل، بلا بديل وهمي:
/// كل خطة تقول من يملك الخطوة وبأي عيب صريح.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrmCdmPlan {
    /// نافذة Tor: لا طلب ولا جلب مكوّن (الأصل).
    BlockedTorProfile,
    /// منصة بلا مكوّن علني (Linux غير x64): لا طلب.
    BlockedUnsupportedPlatform,
    /// اعرض طلب الموافقة كما الأصل قبل أي جلب.
    ShowOptInPrompt,
    /// رفض سابق مع «لا تسأل مجددًا»: حظر صامت.
    BlockedDontAskAgain,
    /// موافقة قائمة لكن لا ترخيص رسمي: لا جلب.
    NeedsOfficialLicense,
    /// مرخّص بلا VMP على Windows/macOS: لا تشغيل
    /// إنتاجي موثّق حتى اعتماد VMP.
    NeedsVmpCertification,
    /// موافقة وترخيص كافٍ والمكوّن غائب: الجلب من
    /// قناة مكوّنات CEF الرسمية وحدها عند المضيف.
    NeedsOfficialCdmInstall,
    /// مكوّن موجود محليًا: تسجيله/التحقق من حداثته
    /// عند مضيف CEF، ولا ادعاء تشغيل هنا.
    PendingHostRegistration,
    /// مكوّن فاسد: لا استعمال؛ الإصلاح بإعادة جلب
    /// رسمية وحدها إن سمحت الموافقة والترخيص.
    BlockedInvalidComponent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrmCdmOutcome {
    pub plan: DrmCdmPlan,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    pub defect: &'static str,
    /// هل يجوز لمحدّث مكوّنات CEF أن يعمل لجلب/
    /// تحديث CDM؟ CEF Alloy يجلب CDM بعد بدء
    /// التشغيل افتراضيًا، فقبل موافقة المستخدم
    /// وكفاية الترخيص يجب على المضيف إبقاء تحديث
    /// المكوّنات معطّلًا لهذا المكوّن، وإلا خالف
    /// افتراضي الأصل (مطفأ حتى الموافقة).
    pub component_update_may_run: bool,
    /// CDM المجلوب حديثًا يعمل بعد ثوانٍ على
    /// Windows، وبعد إعادة تشغيل على بقية المنصات
    /// (سلوك CEF والأصل على Linux).
    pub restart_required: bool,
}

/// خطة DRM كاملة من الإعدادات والترخيص وفحص
/// المكوّن المحلي. فشل مغلق: أي نقص موافقة/
/// ترخيص/VMP يمنع الجلب والتشغيل معًا، والمكوّن
/// الموجود وحده لا يصنع قدرة ولا يثبت ترخيصًا.
pub fn drm_cdm_plan(
    settings: &GateSettings,
    is_tor_profile: bool,
    platform: CdmPlatform,
    license: WidevineLicenseState,
    probe: &CdmProbe,
) -> DrmCdmOutcome {
    let outcome =
        |plan, gate, reason, defect, component_update_may_run, restart_required| DrmCdmOutcome {
            plan,
            gate,
            reason,
            defect,
            component_update_may_run,
            restart_required,
        };
    if is_tor_profile {
        return outcome(
            DrmCdmPlan::BlockedTorProfile,
            CapabilityGate::BlockedByDecision,
            "drm-tor-profile-blocked",
            "-",
            false,
            false,
        );
    }
    // Linux غير x64: الأصل لا يعرض الطلب أصلًا.
    let unsupported = matches!(platform, CdmPlatform::LinuxArm64);
    if !settings.widevine_opted_in {
        if unsupported {
            return outcome(
                DrmCdmPlan::BlockedUnsupportedPlatform,
                CapabilityGate::BlockedByDecision,
                "drm-platform-unsupported",
                "defect-cdm-platform-unavailable",
                false,
                false,
            );
        }
        if settings.ask_widevine_install {
            return outcome(
                DrmCdmPlan::ShowOptInPrompt,
                CapabilityGate::PendingHost,
                "drm-widevine-opt-in-required",
                "defect-cdm-fetch-license-service-missing",
                false,
                false,
            );
        }
        return outcome(
            DrmCdmPlan::BlockedDontAskAgain,
            CapabilityGate::BlockedByDecision,
            "drm-widevine-dont-ask-again",
            "-",
            false,
            false,
        );
    }
    if !license.licensed() {
        return outcome(
            DrmCdmPlan::NeedsOfficialLicense,
            CapabilityGate::NeedsOwnService,
            "drm-widevine-license-missing",
            "defect-cdm-license-missing",
            false,
            false,
        );
    }
    if !license.sufficient_for(platform) {
        return outcome(
            DrmCdmPlan::NeedsVmpCertification,
            CapabilityGate::NeedsOwnService,
            "drm-widevine-vmp-certification-missing",
            "defect-cdm-vmp-certification-missing",
            false,
            false,
        );
    }
    let restart_required = !matches!(
        platform,
        CdmPlatform::WindowsX64 | CdmPlatform::WindowsArm64
    );
    match probe {
        CdmProbe::Absent { .. } => outcome(
            DrmCdmPlan::NeedsOfficialCdmInstall,
            CapabilityGate::NeedsOwnService,
            "cdm-absent-official-install-required",
            "defect-cdm-fetch-license-service-missing",
            true,
            restart_required,
        ),
        CdmProbe::Invalid { .. } => outcome(
            DrmCdmPlan::BlockedInvalidComponent,
            CapabilityGate::BlockedByDecision,
            "cdm-component-invalid-official-reinstall",
            "defect-cdm-component-invalid",
            true,
            restart_required,
        ),
        CdmProbe::PresentUnverified { .. } => outcome(
            DrmCdmPlan::PendingHostRegistration,
            CapabilityGate::PendingHost,
            "cdm-present-not-registered-by-host",
            CDM_PRESENT_DEFECT,
            true,
            false,
        ),
    }
}

/// موافقة بيانات مصدر التهديد السحابي، صريحة
/// ومتدرجة (SPEC بند 35-د): الافتراضي لا موافقة،
/// فلا طلب شبكي أصلًا — حتى جلب قائمة بلا بيانات
/// مستخدم ينتظر موافقة، لأن الطلب نفسه يكشف
/// عنوان IP وتوقيته للمصدر. `EnhancedLookup`
/// وحدها تسمح ببناء استعلام بصمة مختصر، ولا
/// مستوى يسمح بإرسال رابط كامل أو اسم ملف أو
/// محتوى أو تقارير موسعة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatCloudConsent {
    NotGranted,
    /// جلب قائمة تهديد موقّعة فقط (Standard).
    ListDownload,
    /// جلب قائمة + استعلام بادئة بصمة (Enhanced).
    EnhancedLookup,
}

impl ThreatCloudConsent {
    pub fn allows_list_download(self) -> bool {
        matches!(
            self,
            ThreatCloudConsent::ListDownload | ThreatCloudConsent::EnhancedLookup
        )
    }
    pub fn allows_enhanced_lookup(self) -> bool {
        matches!(self, ThreatCloudConsent::EnhancedLookup)
    }
}

/// إعداد مصدر تهديد نظيرنا: أساس HTTPS قابل
/// للتبديل بأي مضيف يقدّم نفس التخطيط
/// (`manifest.json` + `manifest.json.sig` +
/// `threat-list.txt`)، وقناة، ومفتاح عام Ed25519
/// مثبّت للتحقق. لا أساس افتراضي في الكود ولا
/// مفتاح إنتاجي مضمّن: غياب الإعداد بوابة خدمة
/// صريحة، والمفتاح الصفري مرفوض فشلًا مغلقًا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreatSourceConfig {
    pub base_url: String,
    pub channel: String,
    pub public_key: [u8; 32],
}

/// نقل جلب تهديد قابل للحقن: الحقيقي HTTPS
/// ([`HttpsThreatTransport`])، والاختبارات تحقن
/// نقلًا عدّادًا يثبت صفر طلبات قبل الموافقة.
pub trait ThreatTransport {
    fn get(&mut self, url: &str, max_bytes: u64) -> Result<Vec<u8>, &'static str>;
}

/// نقل HTTPS حقيقي فوق نقل تحديث نظيرنا القائم
/// (ureq + rustls بجذور webpki، https_only يشمل
/// إعادة التوجيه، مهلة شاملة، حد حجم). حدّ صريح:
/// وجهة إعادة التوجيه لا تُفحص ضد قائمة المضيفين
/// الممنوعين في هذا النقل، فيبقى عيبًا معلنًا في
/// نتيجة التثبيت حتى نقل بلا إعادة توجيه عند
/// المضيف؛ التوقيع يجعل المحتوى موثوقًا رغم ذلك.
pub struct HttpsThreatTransport {
    pub(crate) inner: onyx_rust_updater::releases::HttpsTransport,
}

impl HttpsThreatTransport {
    pub fn new(timeout: std::time::Duration) -> Self {
        HttpsThreatTransport {
            inner: onyx_rust_updater::releases::HttpsTransport::new(timeout),
        }
    }
}

impl ThreatTransport for HttpsThreatTransport {
    fn get(&mut self, url: &str, max_bytes: u64) -> Result<Vec<u8>, &'static str> {
        use onyx_rust_updater::releases::Transport as _;
        // سبب ثابت واحد: نص خطأ النقل قد يحمل الرابط
        // أو رد الخادم فلا يدخل سجلًا/واجهة.
        self.inner
            .get(url, max_bytes)
            .map_err(|_| "threat-fetch-failed")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreatUpdateOutcome {
    /// `installed`/`up-to-date`/`needs-consent`/
    /// `needs-own-service`/`rejected`.
    pub action: &'static str,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    pub defect: &'static str,
    pub version: Option<String>,
    pub sequence: Option<u64>,
    pub list_version: Option<u64>,
}

pub(crate) fn threat_outcome(
    action: &'static str,
    gate: CapabilityGate,
    reason: &'static str,
    defect: &'static str,
) -> ThreatUpdateOutcome {
    ThreatUpdateOutcome {
        action,
        gate,
        reason,
        defect,
        version: None,
        sequence: None,
        list_version: None,
    }
}

/// حالة قائمة التهديد المثبتة: تسلسل آخر مانيفست
/// مقبول وبصمة حمولته، لمنع إعادة تشغيل مانيفست
/// قديم موقّع (رجوع إصدار من الشبكة ممنوع).
pub(crate) fn installed_threat_state(profile_dir: &Path) -> Option<(u64, String)> {
    let bytes = read_regular_file_bounded(&profile_dir.join("threat-list.version"), 4096)?;
    let text = String::from_utf8(bytes).ok()?;
    let mut lines = text.lines();
    let sequence = lines.next()?.trim().parse::<u64>().ok()?;
    let sha = lines.next()?.trim().to_string();
    if is_sha256_hex(&sha) {
        Some((sequence, sha))
    } else {
        None
    }
}

pub(crate) fn installed_threat_list(profile_dir: &Path) -> Option<LocalThreatList> {
    let bytes = read_regular_file_bounded(&profile_dir.join("threat-list.txt"), 4 * 1024 * 1024)?;
    let text = String::from_utf8(bytes).ok()?;
    LocalThreatList::parse(&text).ok()
}

/// تحديث قائمة تهديد من مصدر نظيرنا الموقّع.
/// ترتيب الفشل المغلق مقصود: إعداد الحماية
/// والموافقة والإعداد تُفحص كلها قبل أي طلب
/// شبكي، فبلا موافقة صريحة صفر بايتات تخرج.
/// المانيفست يُتحقق توقيعه Ed25519 قبل تحليله
/// (عقد تحديث نظيرنا القائم)، والقناة والانتهاء
/// والتسلسل الأحادية وبصمة الحمولة وحجمها
/// وصرامة تحليل القائمة وطزاجتها شروط تثبيت،
/// والتثبيت ذري فوق `threat-list.txt` الذي يقرأه
/// حكم التهديد المحلي فعلًا. أي فشل يترك القائمة
/// المثبتة كما هي.
pub fn update_threat_list(
    settings: &GateSettings,
    config: Option<&ThreatSourceConfig>,
    transport: Option<&mut dyn ThreatTransport>,
    profile_dir: &Path,
    now_unix: i64,
) -> ThreatUpdateOutcome {
    if settings.safe_browsing_mode == SafeBrowsingMode::Off {
        return threat_outcome(
            "rejected",
            CapabilityGate::BlockedByDecision,
            "threat-protection-off-by-setting",
            "-",
        );
    }
    if !settings.threat_cloud_consent.allows_list_download() {
        return threat_outcome(
            "needs-consent",
            CapabilityGate::BlockedByDecision,
            "threat-cloud-consent-required",
            "defect-threat-source-consent-pending",
        );
    }
    let (Some(config), Some(transport)) = (config, transport) else {
        return threat_outcome(
            "needs-own-service",
            CapabilityGate::NeedsOwnService,
            "threat-source-not-configured",
            "defect-remote-threat-source-missing",
        );
    };
    let rejected = |reason: &'static str| {
        threat_outcome(
            "rejected",
            CapabilityGate::BlockedByDecision,
            reason,
            "defect-remote-threat-source-missing",
        )
    };
    // أساس نظيرنا وحده: https، بلا بيانات اعتماد/
    // استعلام/جزء، ولا مضيف Brave/Google/Chromium
    // حتى لو مرّره إعداد فاسد (تحقق وجهة التحديث
    // القائم + رفض الاستعلام هنا).
    if config.base_url.contains('?')
        || validate_update_endpoint(&config.base_url).is_err()
        || !config.base_url.to_ascii_lowercase().starts_with("https://")
    {
        return rejected("threat-source-endpoint-invalid");
    }
    if config.channel.is_empty()
        || config.channel.len() > 64
        || !config
            .channel
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return rejected("threat-source-channel-invalid");
    }
    if config.public_key == [0u8; 32] {
        return rejected("threat-source-key-not-configured");
    }
    let base = config.base_url.trim_end_matches('/');
    let manifest_bytes = match transport.get(
        &format!("{base}/manifest.json"),
        onyx_rust_updater::releases::MAX_MANIFEST_BYTES,
    ) {
        Ok(bytes) => bytes,
        Err(reason) => return rejected(reason),
    };
    let signature_bytes = match transport.get(
        &format!("{base}/manifest.json.sig"),
        onyx_rust_updater::releases::MAX_SIGNATURE_BYTES,
    ) {
        Ok(bytes) => bytes,
        Err(reason) => return rejected(reason),
    };
    let manifest = match onyx_rust_updater::releases::verify_and_parse_manifest(
        &manifest_bytes,
        &signature_bytes,
        &config.public_key,
    ) {
        Ok(manifest) => manifest,
        Err(onyx_rust_updater::releases::ReleaseError::BadSignature) => {
            return rejected("threat-manifest-bad-signature")
        }
        Err(_) => return rejected("threat-manifest-invalid"),
    };
    if manifest.channel != config.channel {
        return rejected("threat-manifest-channel-mismatch");
    }
    if now_unix < 0 || manifest.expires_at <= now_unix as u64 {
        return rejected("threat-manifest-expired");
    }
    // حمولة واحدة معروفة الاسم والمنصة: مانيفست
    // موقّع لمنتج آخر لا يوجّه الجلب لملف آخر.
    let artifacts: Vec<_> = manifest
        .artifacts
        .iter()
        .filter(|a| a.platform == "threat-list" && a.arch == "any")
        .collect();
    if artifacts.len() != 1 || artifacts[0].file_name != "threat-list.txt" {
        return rejected("threat-manifest-artifact-invalid");
    }
    let artifact = artifacts[0];
    if artifact.size == 0 || artifact.size > 4 * 1024 * 1024 {
        return rejected("threat-payload-size-out-of-range");
    }
    // أحادية التسلسل وإصدار القائمة معًا: إعادة
    // مانيفست قديم موقّع لا ترجع بالقائمة، وتكرار
    // الحالي نفسه ببصمته «محدّث» بلا جلب حمولة.
    let installed_list = installed_threat_list(profile_dir);
    if let Some((last_sequence, last_sha)) = installed_threat_state(profile_dir) {
        if manifest.sequence < last_sequence {
            return rejected("threat-manifest-replay-rejected");
        }
        if manifest.sequence == last_sequence {
            if artifact.sha256_hex == last_sha {
                let mut out = threat_outcome(
                    "up-to-date",
                    CapabilityGate::ReadyLocal,
                    "threat-list-up-to-date",
                    "-",
                );
                out.version = Some(manifest.version.to_string());
                out.sequence = Some(manifest.sequence);
                out.list_version = installed_list.map(|l| l.version);
                return out;
            }
            return rejected("threat-manifest-same-sequence-different-payload");
        }
    }
    let payload = match transport.get(&format!("{base}/threat-list.txt"), artifact.size) {
        Ok(bytes) => bytes,
        Err(reason) => return rejected(reason),
    };
    if payload.len() as u64 != artifact.size {
        return rejected("threat-payload-size-mismatch");
    }
    if sha256_hex(&payload) != artifact.sha256_hex {
        return rejected("threat-payload-sha256-mismatch");
    }
    let Ok(payload_text) = std::str::from_utf8(&payload) else {
        return rejected("threat-list-not-utf8");
    };
    let list = match LocalThreatList::parse(payload_text) {
        Ok(list) => list,
        Err(reason) => return rejected(reason),
    };
    if !list.is_fresh(now_unix) {
        return rejected("threat-list-expired");
    }
    // إصدار المانيفست `<list_version>.0` حرفيًا:
    // مانيفست وقائمة من إصدارين مختلفين لا يركّبان.
    if manifest.version.to_string() != format!("{}.0", list.version) {
        return rejected("threat-manifest-list-version-mismatch");
    }
    if let Some(installed) = &installed_list {
        if list.version < installed.version {
            return rejected("threat-list-downgrade-rejected");
        }
        if list.version == installed.version
            && sha256_hex(&payload)
                != installed_threat_state(profile_dir)
                    .map(|(_, sha)| sha)
                    .unwrap_or_default()
        {
            return rejected("threat-list-same-version-different-payload");
        }
    }
    if std::fs::create_dir_all(profile_dir).is_err() {
        return rejected("threat-install-write-failed");
    }
    if write_atomic_bytes(&profile_dir.join("threat-list.txt"), &payload).is_err() {
        return rejected("threat-install-write-failed");
    }
    // حالة التسلسل بعد القائمة: فشلها يبقي قائمة
    // موقّعة طازجة مثبتة ويُعلن، وأحادية إصدار
    // القائمة أعلاه تمنع الرجوع رغم ذلك.
    let state = format!("{}\n{}\n", manifest.sequence, artifact.sha256_hex);
    if write_atomic_bytes(&profile_dir.join("threat-list.version"), state.as_bytes()).is_err() {
        let mut out = rejected("threat-state-write-failed");
        out.version = Some(manifest.version.to_string());
        out.sequence = Some(manifest.sequence);
        out.list_version = Some(list.version);
        return out;
    }
    let mut out = threat_outcome(
        "installed",
        CapabilityGate::ReadyLocal,
        "threat-list-installed-from-signed-source",
        "defect-threat-https-redirect-host-unchecked",
    );
    out.version = Some(manifest.version.to_string());
    out.sequence = Some(manifest.sequence);
    out.list_version = Some(list.version);
    out
}

/// استعلام Enhanced مختصر البيانات: بادئة بصمة
/// 4 بايتات وحدها (مضيف الرابط أو بصمة ملف)، بلا
/// رابط كامل ولا مسار ولا اسم ملف ولا محتوى ولا
/// تقارير موسعة/فحص عميق. البناء محلي؛ إرساله
/// لخدمة نظيرنا لم يقم بعد فيبقى عيبًا صريحًا
/// عند المضيف، ولا يُبنى أصلًا بلا وضع Enhanced
/// وموافقة `EnhancedLookup` معًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnhancedThreatQueryKind {
    HostHashPrefix,
    FileHashPrefix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnhancedThreatQuery {
    pub kind: EnhancedThreatQueryKind,
    pub hash_prefix_hex: String,
}

pub fn enhanced_threat_query(
    settings: &GateSettings,
    subject_url: Option<&str>,
    file_sha256: Option<&str>,
) -> Result<EnhancedThreatQuery, &'static str> {
    if settings.safe_browsing_mode != SafeBrowsingMode::Enhanced {
        return Err("threat-enhanced-not-selected");
    }
    if !settings.threat_cloud_consent.allows_enhanced_lookup() {
        return Err("threat-cloud-consent-required");
    }
    if let Some(hash) = file_sha256 {
        if !is_sha256_hex(hash) {
            return Err("threat-file-hash-invalid");
        }
        return Ok(EnhancedThreatQuery {
            kind: EnhancedThreatQueryKind::FileHashPrefix,
            hash_prefix_hex: hash[..8].to_string(),
        });
    }
    let host = subject_url
        .and_then(host_of_url)
        .ok_or("threat-subject-host-invalid")?;
    Ok(EnhancedThreatQuery {
        kind: EnhancedThreatQueryKind::HostHashPrefix,
        hash_prefix_hex: sha256_hex(host.as_bytes())[..8].to_string(),
    })
}
