use super::*;
use std::collections::HashMap;

// مفتاح اختبار حتمي فقط (نفس مفتاح اختبارات
// عميل تحديث نظيرنا)، لا مفتاح إنتاج ولا
// مفتاح Brave/Google؛ المانيفستات موقّعة به
// مسبقًا لأن توقيع Ed25519 ليس تبعية مباشرة
// لهذا الكريت، والتحقق نفسه حقيقي كامل.
const TEST_PUBKEY_HEX: &str = "ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c";
const GOOD_MANIFEST: &str = "{\"schema\":1,\"product\":\"onyx-rust\",\"channel\":\"threat-list\",\"version\":\"3.0\",\"sequence\":10,\"expires_at\":2000000000,\"artifacts\":[{\"platform\":\"threat-list\",\"arch\":\"any\",\"file_name\":\"threat-list.txt\",\"sha256\":\"29f8224e7282d8147ef807712f36aef5fb93fb45ebb8900be2bb86ac5d2d6aa0\",\"size\":143}]}";
const GOOD_SIG: &str = "9083346488290a2b1bfff735d7bdfdc71bc5086849dc52f040fc07eabc5a42b5a39283a480cd0def1afc1a74f610b1bc6ba2b6077ed92cd3f17ccf60dfbef400";
const REPLAY_MANIFEST: &str = "{\"schema\":1,\"product\":\"onyx-rust\",\"channel\":\"threat-list\",\"version\":\"2.0\",\"sequence\":9,\"expires_at\":2000000000,\"artifacts\":[{\"platform\":\"threat-list\",\"arch\":\"any\",\"file_name\":\"threat-list.txt\",\"sha256\":\"db664d2adba6237627d914ecaaa2e088830c35580c6c22101f812e30f443e0a4\",\"size\":125}]}";
const REPLAY_SIG: &str = "31c23f0799b4bab449897c68712ebea22bc720a60854ed80008a9ae4c7bf55b3eb2a8b9a41990d793581a2d3ce0f4408419bfac5c0e619f8cb8c0312ecacfa07";
const EXPIRED_MANIFEST: &str = "{\"schema\":1,\"product\":\"onyx-rust\",\"channel\":\"threat-list\",\"version\":\"3.0\",\"sequence\":11,\"expires_at\":1000,\"artifacts\":[{\"platform\":\"threat-list\",\"arch\":\"any\",\"file_name\":\"threat-list.txt\",\"sha256\":\"29f8224e7282d8147ef807712f36aef5fb93fb45ebb8900be2bb86ac5d2d6aa0\",\"size\":143}]}";
const EXPIRED_SIG: &str = "4291155cfc9efab994d43e3a774e984bab2f1e6ac44df42d2948b3189fb45d9eeb77c8652e1fcd3675aa2ee12611e8682af0984e3b8a5e4bcce273cf2381e600";
const WRONG_CHANNEL_MANIFEST: &str = "{\"schema\":1,\"product\":\"onyx-rust\",\"channel\":\"other\",\"version\":\"3.0\",\"sequence\":12,\"expires_at\":2000000000,\"artifacts\":[{\"platform\":\"threat-list\",\"arch\":\"any\",\"file_name\":\"threat-list.txt\",\"sha256\":\"29f8224e7282d8147ef807712f36aef5fb93fb45ebb8900be2bb86ac5d2d6aa0\",\"size\":143}]}";
const WRONG_CHANNEL_SIG: &str = "67fb44dace5331ec57881a3cbeb3b9c2c8c6f83b46f4d87eca458c61a5f28706b877760f7f1ca06e44937eb5ee82ca9bf7b0bd6ce56c5f42adef0223b24e080b";

fn list3() -> String {
    format!(
        "# onyx-threat-list v1\nversion: 3\nexpires: 2000000000\nsha256:{}\nhost:evil.example\n",
        "a".repeat(64)
    )
}

fn test_pubkey() -> [u8; 32] {
    let mut key = [0u8; 32];
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&TEST_PUBKEY_HEX[i * 2..i * 2 + 2], 16).unwrap();
    }
    key
}

fn config() -> ThreatSourceConfig {
    ThreatSourceConfig {
        base_url: "https://localhost/".to_string(),
        channel: "threat-list".to_string(),
        public_key: test_pubkey(),
    }
}

#[derive(Default)]
struct CountingTransport {
    files: HashMap<String, Vec<u8>>,
    calls: Vec<String>,
}

impl CountingTransport {
    fn serving(manifest: &str, sig: &str, payload: &[u8]) -> Self {
        let base = "https://localhost";
        let mut files = HashMap::new();
        files.insert(
            format!("{base}/manifest.json"),
            manifest.as_bytes().to_vec(),
        );
        files.insert(
            format!("{base}/manifest.json.sig"),
            format!("{sig}\n").into_bytes(),
        );
        files.insert(format!("{base}/threat-list.txt"), payload.to_vec());
        CountingTransport {
            files,
            calls: Vec::new(),
        }
    }
}

impl ThreatTransport for CountingTransport {
    fn get(&mut self, url: &str, max_bytes: u64) -> Result<Vec<u8>, &'static str> {
        self.calls.push(url.to_string());
        match self.files.get(url) {
            Some(bytes) if bytes.len() as u64 <= max_bytes => Ok(bytes.clone()),
            Some(_) => Err("threat-fetch-oversize"),
            None => Err("threat-fetch-failed"),
        }
    }
}

fn temp_profile(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("onyx-drm-threat-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn consented() -> GateSettings {
    GateSettings {
        threat_cloud_consent: ThreatCloudConsent::ListDownload,
        ..GateSettings::default()
    }
}

#[test]
fn drm_plan_brave_defaults_tor_platform_and_license_gates() {
    let absent = CdmProbe::Absent {
        gate: CapabilityGate::NeedsOwnService,
    };
    let defaults = GateSettings::default();
    // افتراضي الأصل: مطفأ + سؤال، فطلب بلا جلب.
    let out = drm_cdm_plan(
        &defaults,
        false,
        CdmPlatform::WindowsX64,
        WidevineLicenseState::LicensedWithVmp,
        &absent,
    );
    assert_eq!(out.plan, DrmCdmPlan::ShowOptInPrompt);
    assert!(!out.component_update_may_run);
    // «لا تسأل مجددًا» وTor وLinux غير x64: لا طلب.
    let dont_ask = GateSettings {
        ask_widevine_install: false,
        ..defaults
    };
    assert_eq!(
        drm_cdm_plan(
            &dont_ask,
            false,
            CdmPlatform::WindowsX64,
            WidevineLicenseState::LicensedWithVmp,
            &absent
        )
        .plan,
        DrmCdmPlan::BlockedDontAskAgain
    );
    let opted = GateSettings {
        widevine_opted_in: true,
        ..defaults
    };
    assert_eq!(
        drm_cdm_plan(
            &opted,
            true,
            CdmPlatform::WindowsX64,
            WidevineLicenseState::LicensedWithVmp,
            &absent
        )
        .plan,
        DrmCdmPlan::BlockedTorProfile
    );
    assert_eq!(
        drm_cdm_plan(
            &defaults,
            false,
            CdmPlatform::LinuxArm64,
            WidevineLicenseState::LicensedWithoutVmp,
            &absent
        )
        .plan,
        DrmCdmPlan::BlockedUnsupportedPlatform
    );
    // موافقة بلا ترخيص رسمي: لا جلب ولا بديل.
    let out = drm_cdm_plan(
        &opted,
        false,
        CdmPlatform::WindowsX64,
        WidevineLicenseState::NotLicensed,
        &absent,
    );
    assert_eq!(out.plan, DrmCdmPlan::NeedsOfficialLicense);
    assert!(!out.component_update_may_run);
    // Windows بلا VMP لا يكفي، وLinux بلا VMP يكفي.
    assert_eq!(
        drm_cdm_plan(
            &opted,
            false,
            CdmPlatform::WindowsX64,
            WidevineLicenseState::LicensedWithoutVmp,
            &absent
        )
        .plan,
        DrmCdmPlan::NeedsVmpCertification
    );
    let out = drm_cdm_plan(
        &opted,
        false,
        CdmPlatform::LinuxX64,
        WidevineLicenseState::LicensedWithoutVmp,
        &absent,
    );
    assert_eq!(out.plan, DrmCdmPlan::NeedsOfficialCdmInstall);
    assert!(out.component_update_may_run && out.restart_required);
    let out = drm_cdm_plan(
        &opted,
        false,
        CdmPlatform::WindowsX64,
        WidevineLicenseState::LicensedWithVmp,
        &absent,
    );
    assert!(out.component_update_may_run && !out.restart_required);
    // موجود محليًا وحده لا يصنع تشغيلًا مدّعى.
    let present = CdmProbe::PresentUnverified {
        version: "4.10.0.0".to_string(),
        lib_path: PathBuf::from("/profile/WidevineCdm/lib"),
        lib_size: 8192,
        lib_sha256: "b".repeat(64),
        gate: CapabilityGate::PendingHost,
    };
    let out = drm_cdm_plan(
        &opted,
        false,
        CdmPlatform::WindowsX64,
        WidevineLicenseState::LicensedWithVmp,
        &present,
    );
    assert_eq!(out.plan, DrmCdmPlan::PendingHostRegistration);
    assert_eq!(out.defect, CDM_PRESENT_DEFECT);
}

#[test]
fn threat_update_zero_requests_before_consent_or_valid_source() {
    let profile = temp_profile("consent");
    let payload = list3();
    // بلا موافقة: صفر طلبات رغم مصدر سليم.
    let mut transport = CountingTransport::serving(GOOD_MANIFEST, GOOD_SIG, payload.as_bytes());
    let out = update_threat_list(
        &GateSettings::default(),
        Some(&config()),
        Some(&mut transport),
        &profile,
        1_000,
    );
    assert_eq!(out.action, "needs-consent");
    assert!(transport.calls.is_empty());
    // حماية مطفأة بالإعداد: صفر طلبات ولو وافقت.
    let off = GateSettings {
        safe_browsing_mode: SafeBrowsingMode::Off,
        ..consented()
    };
    let out = update_threat_list(&off, Some(&config()), Some(&mut transport), &profile, 1_000);
    assert_eq!(out.reason, "threat-protection-off-by-setting");
    assert!(transport.calls.is_empty());
    // بلا مصدر مضبوط: بوابة خدمة، لا وجهة مخترعة.
    let out = update_threat_list(&consented(), None, Some(&mut transport), &profile, 1_000);
    assert_eq!(out.action, "needs-own-service");
    assert!(transport.calls.is_empty());
    // مضيف ممنوع ومفتاح صفري: رفض قبل أي طلب.
    let mut bad = config();
    bad.base_url = "https://sub.brave.com/".to_string();
    let out = update_threat_list(
        &consented(),
        Some(&bad),
        Some(&mut transport),
        &profile,
        1_000,
    );
    assert_eq!(out.reason, "threat-source-endpoint-invalid");
    let mut bad = config();
    bad.public_key = [0u8; 32];
    let out = update_threat_list(
        &consented(),
        Some(&bad),
        Some(&mut transport),
        &profile,
        1_000,
    );
    assert_eq!(out.reason, "threat-source-key-not-configured");
    assert!(transport.calls.is_empty());
    let _ = std::fs::remove_dir_all(&profile);
}

#[test]
fn threat_update_installs_signed_and_rejects_replay_tamper_expiry_channel() {
    let profile = temp_profile("install");
    let payload = list3();
    let mut transport = CountingTransport::serving(GOOD_MANIFEST, GOOD_SIG, payload.as_bytes());
    let out = update_threat_list(
        &consented(),
        Some(&config()),
        Some(&mut transport),
        &profile,
        1_000,
    );
    assert_eq!(out.action, "installed", "{out:?}");
    assert_eq!(out.sequence, Some(10));
    assert_eq!(out.list_version, Some(3));
    assert_eq!(
        std::fs::read_to_string(profile.join("threat-list.txt")).unwrap(),
        payload
    );
    // تكرار الحالي: محدّث بلا جلب حمولة.
    transport.calls.clear();
    let out = update_threat_list(
        &consented(),
        Some(&config()),
        Some(&mut transport),
        &profile,
        1_000,
    );
    assert_eq!(out.action, "up-to-date");
    assert_eq!(transport.calls.len(), 2);
    // إعادة مانيفست أقدم موقّع: رفض والقائمة كما هي.
    let list2 = format!(
        "# onyx-threat-list v1\nversion: 2\nexpires: 2000000000\nsha256:{}\n",
        "a".repeat(64)
    );
    let mut replay = CountingTransport::serving(REPLAY_MANIFEST, REPLAY_SIG, list2.as_bytes());
    let out = update_threat_list(
        &consented(),
        Some(&config()),
        Some(&mut replay),
        &profile,
        1_000,
    );
    assert_eq!(out.reason, "threat-manifest-replay-rejected");
    assert_eq!(
        std::fs::read_to_string(profile.join("threat-list.txt")).unwrap(),
        payload
    );
    // عبث بايت في المانيفست: توقيع فاسد.
    let tampered = GOOD_MANIFEST.replacen("\"sequence\":10", "\"sequence\":19", 1);
    let mut bad = CountingTransport::serving(&tampered, GOOD_SIG, payload.as_bytes());
    let out = update_threat_list(
        &consented(),
        Some(&config()),
        Some(&mut bad),
        &profile,
        1_000,
    );
    assert_eq!(out.reason, "threat-manifest-bad-signature");
    // منتهٍ وقناة غلط: رفض رغم صحة التوقيع.
    let mut expired = CountingTransport::serving(EXPIRED_MANIFEST, EXPIRED_SIG, payload.as_bytes());
    let out = update_threat_list(
        &consented(),
        Some(&config()),
        Some(&mut expired),
        &profile,
        1_000,
    );
    assert_eq!(out.reason, "threat-manifest-expired");
    let mut wrong = CountingTransport::serving(
        WRONG_CHANNEL_MANIFEST,
        WRONG_CHANNEL_SIG,
        payload.as_bytes(),
    );
    let out = update_threat_list(
        &consented(),
        Some(&config()),
        Some(&mut wrong),
        &profile,
        1_000,
    );
    assert_eq!(out.reason, "threat-manifest-channel-mismatch");
    let _ = std::fs::remove_dir_all(&profile);

    // حمولة معبوثة بنفس الحجم في بروفايل جديد: بصمة.
    let profile = temp_profile("payload");
    let evil = payload.replacen("evil.example", "evil.examplf", 1);
    assert_eq!(evil.len(), payload.len());
    let mut transport = CountingTransport::serving(GOOD_MANIFEST, GOOD_SIG, evil.as_bytes());
    let out = update_threat_list(
        &consented(),
        Some(&config()),
        Some(&mut transport),
        &profile,
        1_000,
    );
    assert_eq!(out.reason, "threat-payload-sha256-mismatch");
    assert!(!profile.join("threat-list.txt").exists());
    let _ = std::fs::remove_dir_all(&profile);
}

#[test]
fn enhanced_query_needs_mode_and_consent_and_minimizes_data() {
    let defaults = GateSettings::default();
    assert_eq!(
        defaults.threat_cloud_consent,
        ThreatCloudConsent::NotGranted
    );
    assert!(!defaults.safe_browsing_extended_reporting);
    assert!(!defaults.safe_browsing_deep_scanning);
    // حتى بروفايل يطلب تقارير موسعة لا يفعّلها.
    let parsed = GateSettings::parse_profile(
        "onyx.gates.safe_browsing=enhanced\n\
         onyx.gates.threat_cloud_consent=enhanced\n\
         onyx.gates.safe_browsing_extended_reporting=true\n",
    );
    assert!(parsed.safe_browsing_extended_reporting);
    assert!(!parsed.extended_reporting_effective());
    assert_eq!(
        enhanced_threat_query(&defaults, Some("https://evil.example/path?q=1"), None),
        Err("threat-enhanced-not-selected")
    );
    let list_only = GateSettings {
        safe_browsing_mode: SafeBrowsingMode::Enhanced,
        threat_cloud_consent: ThreatCloudConsent::ListDownload,
        ..defaults
    };
    assert_eq!(
        enhanced_threat_query(&list_only, Some("https://evil.example/path"), None),
        Err("threat-cloud-consent-required")
    );
    // بادئة 4 بايتات وحدها: لا مضيف ولا مسار فيها.
    let query =
        enhanced_threat_query(&parsed, Some("https://evil.example/path?q=secret"), None).unwrap();
    assert_eq!(query.kind, EnhancedThreatQueryKind::HostHashPrefix);
    assert_eq!(query.hash_prefix_hex.len(), 8);
    assert!(!query.hash_prefix_hex.contains("evil"));
    let hash = "c".repeat(64);
    let query = enhanced_threat_query(&parsed, None, Some(&hash)).unwrap();
    assert_eq!(query.hash_prefix_hex, "cccccccc");
}
