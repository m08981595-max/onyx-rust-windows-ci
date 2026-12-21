use super::*;

/// بوابة قدرة واحدة من الست: من يملك الخطوة التالية
/// فعلًا. `ReadyLocal` وحدها تعني أن الفعل تم محليًا؛
/// غيرها لا يُقرأ قدرة قائمة.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityGate {
    /// تم محليًا فعلًا (فحص/حكم/رسم/تثبيت) بدليل في النتيجة.
    ReadyLocal,
    /// القرار/السكربت جاهز؛ التطبيق عند مضيف CEF
    /// (حقن/تسجيل CDM) لم يحدث في هذه الوحدة.
    PendingHost,
    /// الخطوة خدمة مقابلنا/ترخيص خارجي لم يقم
    /// (جلب CDM، مصدر حكم سحابي، وجهة تحديث).
    NeedsOwnService,
    /// القرار نفسه يمنع الفعل؛ لا خطوة تالية.
    BlockedByDecision,
    /// قدرة محلية اختيارية غائبة على هذا الجهاز
    /// (محرّك PDF نظامي)؛ ليست عطلًا ولا ادعاء.
    UnavailableLocal,
}

impl CapabilityGate {
    pub fn label(self) -> &'static str {
        match self {
            CapabilityGate::ReadyLocal => "ReadyLocal",
            CapabilityGate::PendingHost => "PendingHost",
            CapabilityGate::NeedsOwnService => "NeedsOwnService",
            CapabilityGate::BlockedByDecision => "BlockedByDecision",
            CapabilityGate::UnavailableLocal => "UnavailableLocal",
        }
    }
    /// هل يجوز عرض القدرة للمستخدم كقائمة؟ المحلي
    /// المنجز وحده؛ الباقي بوابات تُعرض كما هي.
    pub fn capability_present(self) -> bool {
        matches!(self, CapabilityGate::ReadyLocal)
    }
}

/// مقارنة إصدار نقطي رقمي (`4.10.1` > `4.9.9`)؛
/// أي مكوّن غير رقمي يرفض الإصدار كله (`None`) فلا
/// مقارنة نصية تخدع أحادية التحديث.
pub fn parse_version(text: &str) -> Option<Vec<u64>> {
    let text = text.trim();
    if text.is_empty() || text.len() > 64 {
        return None;
    }
    let mut parts = Vec::new();
    for part in text.split('.') {
        if part.is_empty() || part.len() > 10 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        parts.push(part.parse::<u64>().ok()?);
    }
    Some(parts)
}

pub fn version_cmp(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let (a, b) = (parse_version(a)?, parse_version(b)?);
    for i in 0..a.len().max(b.len()) {
        let ord = a
            .get(i)
            .copied()
            .unwrap_or(0)
            .cmp(&b.get(i).copied().unwrap_or(0));
        if ord != std::cmp::Ordering::Equal {
            return Some(ord);
        }
    }
    Some(std::cmp::Ordering::Equal)
}

pub(crate) fn is_sha256_hex(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// قراءة ملف عادي بسقف صارم قبل/أثناء القراءة:
/// الحجم من البيانات الوصفية أولًا ثم `take(cap+1)`
/// فملف ينمو أثناء القراءة أو FIFO/جهاز لا يعلّق
/// المضيف ولا يبتلع ذاكرة بلا حد (TEAM12).
/// `None` لأي تجاوز/غير عادي/خطأ — فشل مغلق.
pub fn read_regular_file_bounded(path: &Path, max_bytes: u64) -> Option<Vec<u8>> {
    use std::io::Read as _;
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > max_bytes {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    // الملف المفتوح نفسه عادي وبحجم ضمن السقف؛
    // تبديل المسار بين الفحص والفتح لا يمر صامتًا.
    let handle_meta = file.metadata().ok()?;
    if !handle_meta.is_file() || handle_meta.len() > max_bytes {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        if handle_meta.dev() != meta.dev() || handle_meta.ino() != meta.ino() {
            return None;
        }
    }
    let mut bytes = Vec::with_capacity(handle_meta.len() as usize);
    file.by_ref()
        .take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > max_bytes {
        return None;
    }
    Some(bytes)
}

/// نتيجة بصمة متدفقة: بصمة كاملة وحجم فعلي ورأس
/// محتوى محفوظ للشمّ، بلا حمل الملف كله في الذاكرة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamedHash {
    pub sha256: String,
    pub size: u64,
    pub head: Vec<u8>,
}

/// بصمة SHA-256 متدفقة بسقف: تجاوز السقف أو خطأ
/// قراءة = `None` (لا بصمة جزئية أبدًا). الرأس
/// أول `head_bytes` بايتًا على الأكثر.
pub fn hash_reader_bounded(
    reader: &mut dyn std::io::Read,
    max_bytes: u64,
    head_bytes: usize,
) -> Option<StreamedHash> {
    use sha2::{Digest as _, Sha256};
    let mut hasher = Sha256::new();
    let mut head = Vec::with_capacity(head_bytes.min(8192));
    let mut size: u64 = 0;
    let mut buf = [0u8; 8192];
    loop {
        let n = reader.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        size = size.checked_add(n as u64)?;
        if size > max_bytes {
            return None;
        }
        hasher.update(&buf[..n]);
        if head.len() < head_bytes {
            let take = (head_bytes - head.len()).min(n);
            head.extend_from_slice(&buf[..take]);
        }
    }
    Some(StreamedHash {
        sha256: hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        size,
        head,
    })
}

// ---------- 1) CDM / Widevine: فحص محلي، جلب بوابة ----------

/// منصة مكوّن CDM كما بنية مجلد Chromium
/// (`_platform_specific/<platform>/`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CdmPlatform {
    LinuxX64,
    LinuxArm64,
    WindowsX64,
    WindowsArm64,
    MacX64,
    MacArm64,
}

impl CdmPlatform {
    pub fn current() -> Self {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("windows", "aarch64") => CdmPlatform::WindowsArm64,
            ("windows", _) => CdmPlatform::WindowsX64,
            ("macos", "aarch64") => CdmPlatform::MacArm64,
            ("macos", _) => CdmPlatform::MacX64,
            (_, "aarch64") => CdmPlatform::LinuxArm64,
            _ => CdmPlatform::LinuxX64,
        }
    }
    fn dir_name(self) -> &'static str {
        match self {
            CdmPlatform::LinuxX64 => "linux_x64",
            CdmPlatform::LinuxArm64 => "linux_arm64",
            CdmPlatform::WindowsX64 => "win_x64",
            CdmPlatform::WindowsArm64 => "win_arm64",
            CdmPlatform::MacX64 => "mac_x64",
            CdmPlatform::MacArm64 => "mac_arm64",
        }
    }
    fn lib_name(self) -> &'static str {
        match self {
            CdmPlatform::WindowsX64 | CdmPlatform::WindowsArm64 => "widevinecdm.dll",
            CdmPlatform::MacX64 | CdmPlatform::MacArm64 => "libwidevinecdm.dylib",
            _ => "libwidevinecdm.so",
        }
    }
    /// سحر الثنائي المتوقع للمنصة: ELF/MZ/Mach-O.
    fn magic_ok(self, head: &[u8]) -> bool {
        match self {
            CdmPlatform::WindowsX64 | CdmPlatform::WindowsArm64 => head.starts_with(b"MZ"),
            CdmPlatform::MacX64 | CdmPlatform::MacArm64 => {
                head.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
                    || head.starts_with(&[0xca, 0xfe, 0xba, 0xbe])
            }
            _ => head.starts_with(&[0x7f, b'E', b'L', b'F']),
        }
    }
}

/// نظام مفاتيح EME الوحيد الذي نعرفه؛ غيره رفض
/// صريح لا وعد تشغيل (لا PlayReady/FairPlay عندنا).
pub fn key_system_gate(key_system: &str) -> CapabilityGate {
    match key_system {
        "com.widevine.alpha" => CapabilityGate::NeedsOwnService,
        _ => CapabilityGate::BlockedByDecision,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CdmProbe {
    /// مكوّن محلي سليم البنية وجد فعلًا؛ التسجيل/
    /// التحميل عند مضيف CEF (`PendingHost`) ولم
    /// يُحمَّل أو يُنفَّذ هنا، ولا ادعاء تشغيل DRM.
    PresentUnverified {
        version: String,
        lib_path: PathBuf,
        lib_size: u64,
        lib_sha256: String,
        gate: CapabilityGate,
    },
    /// لا مكوّن في البروفايل: جلبه ترخيص/خدمة
    /// خارجية (`NeedsOwnService`) لا يُخترع محليًا.
    Absent { gate: CapabilityGate },
    /// وُجد شيء لكنه فاسد/هارب برابط/غير مطابق:
    /// يُرفض بسبب ثابت ولا يُستعمل.
    Invalid {
        reason: &'static str,
        gate: CapabilityGate,
    },
}

impl CdmProbe {
    pub fn gate(&self) -> CapabilityGate {
        match self {
            CdmProbe::PresentUnverified { gate, .. }
            | CdmProbe::Absent { gate }
            | CdmProbe::Invalid { gate, .. } => *gate,
        }
    }
}

pub(crate) const CDM_MIN_LIB_BYTES: u64 = 4096;
pub(crate) const CDM_MAX_LIB_BYTES: u64 = 64 * 1024 * 1024;

/// فحص مكوّن Widevine موجود أصلًا تحت
/// `<profile>/WidevineCdm/<version>/`. قراءة فقط:
/// لا تحميل مكتبة ولا تنفيذ ولا شبكة. أعلى إصدار
/// سليم يفوز؛ رابط رمزي يهرب من البروفايل يرفض
/// المكوّن كله (لا نتبع مكتبة مزروعة من خارجه).
pub fn probe_cdm(profile_dir: &Path, platform: CdmPlatform) -> CdmProbe {
    let root = profile_dir.join("WidevineCdm");
    let Ok(entries) = std::fs::read_dir(&root) else {
        return CdmProbe::Absent {
            gate: CapabilityGate::NeedsOwnService,
        };
    };
    let mut versions: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| parse_version(name).is_some())
        .collect();
    if versions.is_empty() {
        return CdmProbe::Absent {
            gate: CapabilityGate::NeedsOwnService,
        };
    }
    versions.sort_by(|a, b| version_cmp(a, b).unwrap_or(std::cmp::Ordering::Equal));
    let version = versions.pop().unwrap();
    let invalid = |reason: &'static str| CdmProbe::Invalid {
        reason,
        gate: CapabilityGate::NeedsOwnService,
    };
    let version_dir = root.join(&version);
    // حصر الروابط للمانيفست ومجلد الإصدار أيضًا لا
    // للمكتبة وحدها (مراجعة TEAM10): مانيفست مربوط
    // من خارج البروفايل لا يُقرأ ولا يعرّف المكوّن.
    let Ok(profile_real) = std::fs::canonicalize(profile_dir) else {
        return invalid("cdm-profile-missing");
    };
    let (Ok(version_real), Ok(manifest_real)) = (
        std::fs::canonicalize(&version_dir),
        std::fs::canonicalize(version_dir.join("manifest.json")),
    ) else {
        return invalid("cdm-manifest-missing-or-oversize");
    };
    if !version_real.starts_with(&profile_real) || !manifest_real.starts_with(&profile_real) {
        return invalid("cdm-manifest-escapes-profile");
    }
    // مانيفست المكوّن: اسم Widevine وإصدار يطابق المجلد.
    // قراءة محدودة/ملف عادي قبل التخصيص (TEAM12):
    // مانيفست عملاق أو FIFO لا يُقرأ بلا حد.
    let manifest_bytes = match read_regular_file_bounded(&manifest_real, 64 * 1024) {
        Some(bytes) => bytes,
        None => return invalid("cdm-manifest-missing-or-oversize"),
    };
    let manifest_text = match std::str::from_utf8(&manifest_bytes) {
        Ok(text) => text,
        Err(_) => return invalid("cdm-manifest-invalid-json"),
    };
    let manifest: serde_json::Value = match serde_json::from_str(manifest_text) {
        Ok(value) => value,
        Err(_) => return invalid("cdm-manifest-invalid-json"),
    };
    // اسم صارم لا احتواء: «NotWidevineEvil» لا يمر.
    let name_ok = manifest
        .get("name")
        .and_then(|v| v.as_str())
        .map(|n| {
            let n = n.trim().to_ascii_lowercase();
            n == "widevine content decryption module"
                || n == "widevinecdm"
                || n.starts_with("widevine ")
        })
        .unwrap_or(false);
    let manifest_version = manifest
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !name_ok {
        return invalid("cdm-manifest-name-mismatch");
    }
    if version_cmp(manifest_version, &version) != Some(std::cmp::Ordering::Equal) {
        return invalid("cdm-manifest-version-mismatch");
    }
    let lib_path = version_dir
        .join("_platform_specific")
        .join(platform.dir_name())
        .join(platform.lib_name());
    // حصر الروابط: المكتبة الحقيقية داخل البروفايل.
    let Ok(lib_real) = std::fs::canonicalize(&lib_path) else {
        return invalid("cdm-library-missing");
    };
    if !lib_real.starts_with(&profile_real) {
        return invalid("cdm-library-escapes-profile");
    }
    // قراءة مربوطة بمقبض واحد (تخفيف TOCTOU بين
    // الفحص والقراءة): الحجم والبايتات من المقبض
    // نفسه، وعلى Unix يطابق dev/ino المسار المحصور.
    // البصمة الناتجة تصف الموجود فقط؛ مصدر مرجع
    // موثوق لمقارنتها غير قائم (عيب صريح في التقرير).
    let mut lib_file = match std::fs::File::open(&lib_real) {
        Ok(f) => f,
        Err(_) => return invalid("cdm-library-unreadable"),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        let (Ok(handle_meta), Ok(path_meta)) = (lib_file.metadata(), std::fs::metadata(&lib_real))
        else {
            return invalid("cdm-library-unreadable");
        };
        if handle_meta.dev() != path_meta.dev() || handle_meta.ino() != path_meta.ino() {
            return invalid("cdm-library-swapped-during-probe");
        }
    }
    let size = lib_file.metadata().map(|m| m.len()).unwrap_or(0);
    if !lib_file.metadata().map(|m| m.is_file()).unwrap_or(false)
        || !(CDM_MIN_LIB_BYTES..=CDM_MAX_LIB_BYTES).contains(&size)
    {
        return invalid("cdm-library-size-out-of-range");
    }
    // بصمة متدفقة (TEAM12): لا حمل مكتبة حتى
    // 64MiB في الذاكرة، والحجم الفعلي يطابق المعلن.
    let Some(streamed) = hash_reader_bounded(&mut lib_file, CDM_MAX_LIB_BYTES, 4) else {
        return invalid("cdm-library-unreadable");
    };
    if streamed.size != size {
        return invalid("cdm-library-unreadable");
    }
    if !platform.magic_ok(&streamed.head) {
        return invalid("cdm-library-magic-mismatch");
    }
    CdmProbe::PresentUnverified {
        version,
        lib_path: lib_real,
        lib_size: size,
        lib_sha256: streamed.sha256,
        // موجود محليًا لكن تسجيله في CEF وتفعيله
        // خطوة مضيف؛ التشغيل غير مدّعى هنا.
        gate: CapabilityGate::PendingHost,
    }
}
