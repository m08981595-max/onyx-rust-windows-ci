use super::*;

// ---------- إعدادات البوابات (SPEC بند 32) ----------

/// إعدادات الأسطح الستة بمعاني Brave الوظيفية
/// كاملة (بند 32: الوظائف والإعدادات كالأصل)،
/// بأسماء/هوية ONYX عندنا لا نسخ واجهة. الافتراضات
/// كما سلوك الأصل: سؤال Widevine قبل التثبيت،
/// حماية تنزيل قائمة، مزوّد محفظة قائم، عارض PDF
/// قائم، تحديث مكوّنات/قوائم تلقائي، وPSST قائم.
/// إطفاء أي إعداد بوابة قرار صريحة في نتيجته،
/// لا اختفاء صامت للقدرة.
/// وضع حماية التصفح/التنزيل بمعاني الأصل الثلاثة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafeBrowsingMode {
    Standard,
    Enhanced,
    Off,
}

/// مزوّد المحفظة الافتراضي بمعاني إعداد الأصل:
/// محفظتنا، أو إضافة، أو لا مزوّد محقون.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalletDefaultProvider {
    OnyxWallet,
    Extension,
    None,
}

/// سلوك فتح PDF بمعاني إعداد الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfOpenBehavior {
    OpenInBrowser,
    Download,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateSettings {
    pub widevine_opted_in: bool,
    pub ask_widevine_install: bool,
    pub safe_browsing_mode: SafeBrowsingMode,
    /// موافقة بيانات مصدر التهديد (TEAM12): لا
    /// موافقة افتراضيًا فلا طلب شبكي قبل صريحها.
    pub threat_cloud_consent: ThreatCloudConsent,
    /// تقارير Safe Browsing الموسعة/Scout: مطفأة
    /// افتراضيًا كما الأصل، وفعلها الفعلي مطفأ
    /// دائمًا عندنا (الأصل يمنع خيار تفعيلها).
    pub safe_browsing_extended_reporting: bool,
    /// الفحص العميق للتنزيلات: مطفأ افتراضيًا كما
    /// الأصل، ولا محتوى ملف يُرسل عندنا بأي حال.
    pub safe_browsing_deep_scanning: bool,
    pub wallet_provider_enabled: bool,
    pub wallet_default_provider: WalletDefaultProvider,
    pub pdf_open_behavior: PdfOpenBehavior,
    pub component_updates_enabled: bool,
    pub psst_enabled: bool,
}

impl Default for GateSettings {
    fn default() -> Self {
        GateSettings {
            widevine_opted_in: false,
            ask_widevine_install: true,
            safe_browsing_mode: SafeBrowsingMode::Standard,
            threat_cloud_consent: ThreatCloudConsent::NotGranted,
            safe_browsing_extended_reporting: false,
            safe_browsing_deep_scanning: false,
            wallet_provider_enabled: true,
            wallet_default_provider: WalletDefaultProvider::OnyxWallet,
            pdf_open_behavior: PdfOpenBehavior::OpenInBrowser,
            component_updates_enabled: true,
            psst_enabled: true,
        }
    }
}

impl GateSettings {
    /// قراءة من نص `profile.txt` (`key=value` بسطر):
    /// مفاتيح Widevine بأسماء الجسر المترجمة نفسها
    /// حتى لا تنقسم الحقيقة، وبقية المفاتيح بهويتنا
    /// `onyx.gates.*`. قيمة فاسدة = الافتراضي،
    /// ومفتاح مجهول يُتجاهل (ملف بروفايل مشترك).
    pub fn parse_profile(text: &str) -> Self {
        let mut settings = GateSettings::default();
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                match (key.trim(), value.trim()) {
                    ("onyx.gates.safe_browsing", "standard") => {
                        settings.safe_browsing_mode = SafeBrowsingMode::Standard
                    }
                    ("onyx.gates.safe_browsing", "enhanced") => {
                        settings.safe_browsing_mode = SafeBrowsingMode::Enhanced
                    }
                    ("onyx.gates.safe_browsing", "off") => {
                        settings.safe_browsing_mode = SafeBrowsingMode::Off
                    }
                    ("onyx.gates.threat_cloud_consent", "none") => {
                        settings.threat_cloud_consent = ThreatCloudConsent::NotGranted
                    }
                    ("onyx.gates.threat_cloud_consent", "list") => {
                        settings.threat_cloud_consent = ThreatCloudConsent::ListDownload
                    }
                    ("onyx.gates.threat_cloud_consent", "enhanced") => {
                        settings.threat_cloud_consent = ThreatCloudConsent::EnhancedLookup
                    }
                    ("onyx.gates.wallet_default_provider", "onyx") => {
                        settings.wallet_default_provider = WalletDefaultProvider::OnyxWallet
                    }
                    ("onyx.gates.wallet_default_provider", "extension") => {
                        settings.wallet_default_provider = WalletDefaultProvider::Extension
                    }
                    ("onyx.gates.wallet_default_provider", "none") => {
                        settings.wallet_default_provider = WalletDefaultProvider::None
                    }
                    ("onyx.gates.pdf_open_behavior", "open") => {
                        settings.pdf_open_behavior = PdfOpenBehavior::OpenInBrowser
                    }
                    ("onyx.gates.pdf_open_behavior", "download") => {
                        settings.pdf_open_behavior = PdfOpenBehavior::Download
                    }
                    _ => {}
                }
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let parsed = match value.trim() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            };
            let Some(parsed) = parsed else { continue };
            match key.trim() {
                crate::data_stage4::WIDEVINE_OPTED_IN_PREF => settings.widevine_opted_in = parsed,
                crate::data_stage4::ASK_WIDEVINE_INSTALL_PREF => {
                    settings.ask_widevine_install = parsed
                }
                "onyx.gates.download_protection" => {
                    settings.safe_browsing_mode = if parsed {
                        SafeBrowsingMode::Standard
                    } else {
                        SafeBrowsingMode::Off
                    }
                }
                "onyx.gates.safe_browsing_extended_reporting" => {
                    settings.safe_browsing_extended_reporting = parsed
                }
                "onyx.gates.safe_browsing_deep_scanning" => {
                    settings.safe_browsing_deep_scanning = parsed
                }
                "onyx.gates.wallet_provider" => settings.wallet_provider_enabled = parsed,
                "onyx.gates.component_updates" => settings.component_updates_enabled = parsed,
                "onyx.gates.psst" => settings.psst_enabled = parsed,
                _ => {}
            }
        }
        settings
    }

    pub fn download_protection_enabled(&self) -> bool {
        self.safe_browsing_mode != SafeBrowsingMode::Off
    }

    /// التقارير الموسعة فعليًا: مطفأة دائمًا كما
    /// الأصل (خيار تفعيلها ممنوع وتقاريرها محجوبة)،
    /// فحتى قيمة بروفايل `true` لا ترسل شيئًا.
    pub fn extended_reporting_effective(&self) -> bool {
        false
    }

    /// تحديث قائمة التهديد محترمًا للإعدادات
    /// والموافقة: بلا موافقة/مصدر لا طلب شبكي.
    pub fn update_threat_list(
        &self,
        config: Option<&ThreatSourceConfig>,
        transport: Option<&mut dyn ThreatTransport>,
        profile_dir: &Path,
        now_unix: i64,
    ) -> ThreatUpdateOutcome {
        update_threat_list(self, config, transport, profile_dir, now_unix)
    }

    /// خطة مزوّد محفظة محترمة للإعداد: مطفأ = لا
    /// خطة أصلًا (لا حقن ضد إعداد المستخدم).
    pub fn wallet_plan(
        &self,
        origin: &str,
        chain_id_hex: &str,
        announce_uuid: &str,
    ) -> Option<WalletProviderPlan> {
        if !self.wallet_provider_enabled
            || self.wallet_default_provider != WalletDefaultProvider::OnyxWallet
        {
            return None;
        }
        wallet_provider_plan(origin, chain_id_hex, announce_uuid)
    }

    /// رسم PDF محترم للإعداد: مطفأ = رفض قرار صريح.
    pub fn rasterize_pdf(
        &self,
        pdf_bytes: &[u8],
        page_index: u32,
        dpi: u32,
        work_dir: &Path,
    ) -> PdfRasterOutcome {
        if self.pdf_open_behavior == PdfOpenBehavior::Download {
            return PdfRasterOutcome::Rejected {
                reason: "pdf-download-by-setting",
                gate: CapabilityGate::BlockedByDecision,
            };
        }
        rasterize_pdf_page(pdf_bytes, page_index, dpi, work_dir)
    }

    /// جلب تحديث محترم للإعدادات: تحديث مكوّنات
    /// مطفأ يمنع الكل، وPSST مطفأ يمنع نوعه وحده.
    pub fn fetch_update(
        &self,
        kind: UpdateKind,
        endpoint: Option<&str>,
        transport: Option<&mut dyn UpdateTransport>,
        profile_dir: &Path,
        now_unix: i64,
    ) -> UpdateOutcome {
        if !self.component_updates_enabled
            || (kind == UpdateKind::PsstComponent && !self.psst_enabled)
        {
            return UpdateOutcome::Rejected {
                kind,
                reason: "update-disabled-by-setting",
                gate: CapabilityGate::BlockedByDecision,
            };
        }
        fetch_and_install_update(kind, endpoint, transport, profile_dir, now_unix)
    }
}
