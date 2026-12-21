//! ProfileStore — حفظ قرص حقيقي لخدمات البروفايل
//! (موجة Graphify 9-B). قبل هذه الوحدة كانت prefs وحالة
//! كل خدمة بروفايل ذاكرية لجلسة واحدة، وتصدير/استيراد
//! بعضها حدًّا بلا مستهلك قرصي (حدّ موثق في
//! `docs/GRAPHIFY-BRAVE-COMPARE-AR.md` من الموجة 1 إلى 8).
//!
//! التصميم:
//! - ملف واحد `profile-store.json` داخل مجلد البروفايل
//!   الذي يسلّمه المضيف، بمغلّف مُصدَّر:
//!   `{"format":"onyx-rust-profile-store","version":1,
//!   "sections":{"<service>":{...}}}`. كل خدمة تملك
//!   قسمها وتفسّره هي؛ المخزن لا يعرف دلالة الأقسام.
//! - كتابة ذرية: ملف مؤقت في نفس المجلد بصلاحيات
//!   `0600` على Unix، `fsync` للملف، `rename` فوق
//!   الهدف، ثم `fsync` للمجلد على Unix. انقطاع في
//!   المنتصف يترك النسخة القديمة أو الجديدة كاملة،
//!   لا ملفًا مقطوعًا. مجلد بروفايل ننشئه نحن يكون
//!   `0700` على Unix؛ مجلد قائم لا نغيّر صلاحياته.
//!   على Windows لا صلاحيات Unix: الحماية من ACL مجلد
//!   البروفايل عند المضيف (حدّ صريح، لا ادعاء).
//! - تحمّل فساد/غياب بلا سقوط: غائب = بروفايل جديد؛
//!   فاسد/أكبر من الحد/صيغة غريبة = يُعزل الملف إلى
//!   `<name>.corrupt[-n]` (لا يُحذف ولا يُكتب فوقه
//!   صامتًا) ونبدأ فارغين مع تقرير صريح. إصدار صيغة
//!   أحدث من المدعوم: لا نلمس الملف ونرفض الحفظ فوقه
//!   حتى لا يمحو إصدار قديم بيانات إصدار أحدث.
//! - حدود حجم: ملف ≤ 16MiB، قسم ≤ 4MiB، أقسام ≤ 128،
//!   عمق JSON ≤ 64، أسماء أقسام `[a-z0-9_-]{1,64}`.
//! - لا أسرار على القرص: حارس يرفض أي قيمة نصية غير
//!   فارغة تحت مفتاح يدل على سر (password/token/
//!   api_key/secret/credential/private_key/cookie/
//!   authorization...) في أي عمق، قبل الكتابة. القيم
//!   المنطقية/العددية تحت مفاتيح كهذه (مثل
//!   `authentication_token_present`) ليست سرًا وتُقبل.
//!   الخدمات نفسها لا تصدّر أسرارها أصلًا (كلمات
//!   المرور، مفاتيح API للمستخدم، توكنات الحساب/SKU
//!   تبقى ذاكرية حتى مخزن مشفّر خاص)؛ الحارس خط دفاع
//!   ثانٍ لا بديل عن ذلك. لا وجهات Brave هنا إطلاقًا.
//!
//! التوصيل: [`ProfilePersistence::open`] يحمّل ويستعيد
//! خدمات خيط الواجهة (`thread_local`) فورًا عند إنشاء
//! البروفايل، و[`OwnedProfileServices`] يجمع الخدمات
//! المملوكة عند `LinkedCrates` (في `crates/browser`)
//! لاستعادتها/التقاطها دفعة واحدة. الحفظ عند التغيير
//! بـ[`ProfilePersistence::mark_dirty`] ثم
//! `save_if_dirty*`، وعند الإغلاق بـ`close*`. لا حفظ
//! تلقائي في `Drop`: الوصول لخدمات خيط الواجهة أثناء
//! التدمير غير آمن والأخطاء الصامتة مرفوضة.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value};

/// اسم ملف المخزن داخل مجلد البروفايل.
pub const PROFILE_STORE_FILE_NAME: &str = "profile-store.json";
/// وسم الصيغة داخل المغلّف.
pub const PROFILE_STORE_FORMAT: &str = "onyx-rust-profile-store";
/// إصدار الصيغة الحالي الذي نكتبه ونقرأه.
pub const PROFILE_STORE_VERSION: u64 = 1;
/// حد حجم الملف الكلي عند القراءة والكتابة.
pub const MAX_PROFILE_STORE_BYTES: usize = 16 * 1024 * 1024;
/// حد حجم قسم خدمة واحد (JSON مسلسل).
pub const MAX_PROFILE_SECTION_BYTES: usize = 4 * 1024 * 1024;
/// حد عدد الأقسام.
pub const MAX_PROFILE_SECTIONS: usize = 128;
/// حد عمق JSON داخل قسم.
pub const MAX_PROFILE_JSON_DEPTH: usize = 64;

/// خدمة بروفايل ذات حالة دائمة: تصدّر قسمها JSON
/// وتستورده متسامحة مع الغياب/النوع الخاطئ (تتخطى
/// الحقل ولا تسقط)، وتعيد عدد الحقول المطبقة فعلًا.
/// الأسرار لا تدخل التصدير أبدًا (انظر رأس الوحدة).
pub trait PersistedProfileService {
    /// اسم القسم الثابت في ملف المخزن.
    const SECTION: &'static str;
    /// لقطة الحالة الدائمة الحالية.
    fn export_persisted_state(&self) -> Value;
    /// تطبيق لقطة محفوظة؛ الحقول الغائبة/الفاسدة
    /// تُتخطى وتبقى قيمها الحالية/الافتراضية.
    fn import_persisted_state(&mut self, state: &Value) -> usize;
}

/// نتيجة تحميل المخزن من القرص؛ لا سقوط في أي فرع.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileStoreLoadOutcome {
    /// لا ملف بعد: بروفايل جديد.
    Missing,
    /// حُمّل بنجاح بعدد الأقسام.
    Loaded { sections: usize },
    /// ملف فاسد/غريب/أكبر من الحد: عُزل إن أمكن
    /// ونبدأ فارغين. `quarantined_to` مسار العزل.
    Corrupt {
        reason: String,
        quarantined_to: Option<PathBuf>,
    },
    /// إصدار صيغة أحدث من المدعوم: الملف لم يُلمس
    /// والحفظ مرفوض حتى لا نمحو بيانات أحدث.
    UnsupportedVersion { found: u64 },
    /// خطأ قراءة آخر (صلاحيات مثلًا): نبدأ فارغين
    /// والحفظ سيحاول الكتابة الذرية كالمعتاد.
    Unreadable { reason: String },
}

/// خطأ حفظ/وضع قسم؛ لا يُبتلع صامتًا عند المستدعي.
#[derive(Debug)]
pub enum ProfileStoreError {
    Io(io::Error),
    InvalidSectionName(String),
    SectionTooLarge {
        section: String,
        bytes: usize,
    },
    StoreTooLarge {
        bytes: usize,
    },
    TooManySections {
        sections: usize,
    },
    DepthExceeded {
        section: String,
    },
    /// مفتاح يدل على سر يحمل قيمة نصية: رُفض القسم
    /// كله ولم يُكتب شيء.
    SecretKeyRejected {
        section: String,
        key: String,
    },
    /// الملف على القرص بإصدار أحدث؛ رفض الكتابة فوقه.
    UnsupportedVersionOnDisk {
        found: u64,
    },
}

impl std::fmt::Display for ProfileStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProfileStoreError::Io(error) => write!(f, "profile store io: {error}"),
            ProfileStoreError::InvalidSectionName(name) => {
                write!(f, "invalid profile section name: {name:?}")
            }
            ProfileStoreError::SectionTooLarge { section, bytes } => {
                write!(f, "profile section {section} too large: {bytes} bytes")
            }
            ProfileStoreError::StoreTooLarge { bytes } => {
                write!(f, "profile store too large: {bytes} bytes")
            }
            ProfileStoreError::TooManySections { sections } => {
                write!(f, "too many profile sections: {sections}")
            }
            ProfileStoreError::DepthExceeded { section } => {
                write!(f, "profile section {section} exceeds json depth limit")
            }
            ProfileStoreError::SecretKeyRejected { section, key } => {
                write!(
                    f,
                    "profile section {section} rejected: secret-like key {key:?} carries a string value"
                )
            }
            ProfileStoreError::UnsupportedVersionOnDisk { found } => {
                write!(
                    f,
                    "profile store on disk is format version {found}, newer than supported {PROFILE_STORE_VERSION}; refusing to overwrite"
                )
            }
        }
    }
}

impl std::error::Error for ProfileStoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ProfileStoreError::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for ProfileStoreError {
    fn from(error: io::Error) -> Self {
        ProfileStoreError::Io(error)
    }
}

fn valid_section_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// مفاتيح تدل على سر إن حملت نصًا. المقارنة بعد
/// تطبيع (حروف صغيرة وحذف `_`/`-`/`.`/مسافات).
const SECRET_KEY_MARKERS: &[&str] = &[
    "password",
    "passwd",
    "secret",
    "token",
    "apikey",
    "privatekey",
    "credential",
    "authorization",
    "cookie",
    "sessionkey",
    "seedphrase",
    "mnemonic",
];

fn is_secret_like_key(key: &str) -> bool {
    let normalized: String = key
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | '.' | ' '))
        .flat_map(|c| c.to_lowercase())
        .collect();
    SECRET_KEY_MARKERS
        .iter()
        .any(|marker| normalized.contains(marker))
}

fn contains_nonempty_string(value: &Value) -> bool {
    match value {
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => items.iter().any(contains_nonempty_string),
        Value::Object(map) => map.values().any(contains_nonempty_string),
        _ => false,
    }
}

/// أول مفتاح سري-المظهر يحمل نصًا، في أي عمق.
fn find_secret_key(value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if is_secret_like_key(key) && contains_nonempty_string(child) {
                    return Some(key.clone());
                }
                if let Some(found) = find_secret_key(child) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(find_secret_key),
        _ => None,
    }
}

fn json_depth(value: &Value) -> usize {
    // تكراري بحد صريح: العمق فوق الحد يُقصّ عند الحد+1
    // حتى لا ينفجر المكدس على مدخل عدائي متداخل بعمق.
    fn depth(value: &Value, budget: usize) -> usize {
        if budget == 0 {
            return MAX_PROFILE_JSON_DEPTH + 1;
        }
        match value {
            Value::Array(items) => {
                1 + items
                    .iter()
                    .map(|item| depth(item, budget - 1))
                    .max()
                    .unwrap_or(0)
            }
            Value::Object(map) => {
                1 + map
                    .values()
                    .map(|item| depth(item, budget - 1))
                    .max()
                    .unwrap_or(0)
            }
            _ => 0,
        }
    }
    depth(value, MAX_PROFILE_JSON_DEPTH + 1)
}

/// مخزن أقسام البروفايل على القرص. التحميل متسامح
/// دائمًا؛ الحفظ ذري وصريح الخطأ.
#[derive(Debug)]
pub struct ProfileStore {
    path: PathBuf,
    sections: BTreeMap<String, Value>,
    load_outcome: ProfileStoreLoadOutcome,
}

impl ProfileStore {
    /// تحميل من مجلد بروفايل (`<dir>/profile-store.json`).
    /// لا يسقط أبدًا: الغياب/الفساد/الإصدار الأحدث
    /// نتائج مُبلَّغة في [`ProfileStore::load_outcome`].
    pub fn load_from_dir(profile_dir: &Path) -> Self {
        Self::load_from_path(profile_dir.join(PROFILE_STORE_FILE_NAME))
    }

    /// تحميل من مسار ملف صريح (اختبارات/مضيف يملك
    /// التسمية). نفس تسامح [`ProfileStore::load_from_dir`].
    pub fn load_from_path(path: PathBuf) -> Self {
        let (sections, load_outcome) = match read_store_file(&path) {
            ReadOutcome::Missing => (BTreeMap::new(), ProfileStoreLoadOutcome::Missing),
            ReadOutcome::Loaded(sections) => {
                let count = sections.len();
                (
                    sections,
                    ProfileStoreLoadOutcome::Loaded { sections: count },
                )
            }
            ReadOutcome::Corrupt(reason) => {
                let quarantined_to = quarantine(&path);
                (
                    BTreeMap::new(),
                    ProfileStoreLoadOutcome::Corrupt {
                        reason,
                        quarantined_to,
                    },
                )
            }
            ReadOutcome::UnsupportedVersion(found) => (
                BTreeMap::new(),
                ProfileStoreLoadOutcome::UnsupportedVersion { found },
            ),
            ReadOutcome::Unreadable(reason) => (
                BTreeMap::new(),
                ProfileStoreLoadOutcome::Unreadable { reason },
            ),
        };
        ProfileStore {
            path,
            sections,
            load_outcome,
        }
    }

    /// مسار ملف المخزن.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// ما حدث عند التحميل، للإبلاغ الصريح للمضيف.
    pub fn load_outcome(&self) -> &ProfileStoreLoadOutcome {
        &self.load_outcome
    }

    /// أسماء الأقسام المحملة/الموضوعة حاليًا.
    pub fn section_names(&self) -> impl Iterator<Item = &str> {
        self.sections.keys().map(String::as_str)
    }

    /// قسم محفوظ إن وجد.
    pub fn section(&self, name: &str) -> Option<&Value> {
        self.sections.get(name)
    }

    /// وضع/استبدال قسم في الذاكرة بعد فحوص الاسم
    /// والحجم والعمق وحارس الأسرار. لا كتابة قرص هنا؛
    /// [`ProfileStore::save`] هي الكتابة.
    pub fn set_section(&mut self, name: &str, value: Value) -> Result<(), ProfileStoreError> {
        if !valid_section_name(name) {
            return Err(ProfileStoreError::InvalidSectionName(name.to_string()));
        }
        if !self.sections.contains_key(name) && self.sections.len() >= MAX_PROFILE_SECTIONS {
            return Err(ProfileStoreError::TooManySections {
                sections: self.sections.len() + 1,
            });
        }
        if json_depth(&value) > MAX_PROFILE_JSON_DEPTH {
            return Err(ProfileStoreError::DepthExceeded {
                section: name.to_string(),
            });
        }
        if let Some(key) = find_secret_key(&value) {
            return Err(ProfileStoreError::SecretKeyRejected {
                section: name.to_string(),
                key,
            });
        }
        let bytes = serde_json::to_vec(&value)
            .map(|encoded| encoded.len())
            .unwrap_or(usize::MAX);
        if bytes > MAX_PROFILE_SECTION_BYTES {
            return Err(ProfileStoreError::SectionTooLarge {
                section: name.to_string(),
                bytes,
            });
        }
        self.sections.insert(name.to_string(), value);
        Ok(())
    }

    /// حذف قسم من الذاكرة (يُحفظ الحذف عند `save`).
    pub fn remove_section(&mut self, name: &str) -> bool {
        self.sections.remove(name).is_some()
    }

    /// كتابة ذرية لكل الأقسام إلى القرص. يرفض الكتابة
    /// فوق ملف بإصدار صيغة أحدث، ويرفض تجاوز حد الحجم
    /// الكلي قبل لمس القرص.
    pub fn save(&self) -> Result<ProfileStoreSaveReport, ProfileStoreError> {
        if let ProfileStoreLoadOutcome::UnsupportedVersion { found } = self.load_outcome {
            return Err(ProfileStoreError::UnsupportedVersionOnDisk { found });
        }
        let mut envelope = Map::new();
        envelope.insert(
            "format".to_string(),
            Value::String(PROFILE_STORE_FORMAT.to_string()),
        );
        envelope.insert("version".to_string(), Value::from(PROFILE_STORE_VERSION));
        envelope.insert(
            "sections".to_string(),
            Value::Object(
                self.sections
                    .iter()
                    .map(|(name, value)| (name.clone(), value.clone()))
                    .collect(),
            ),
        );
        let encoded = serde_json::to_vec(&Value::Object(envelope)).map_err(|error| {
            ProfileStoreError::Io(io::Error::new(io::ErrorKind::InvalidData, error))
        })?;
        if encoded.len() > MAX_PROFILE_STORE_BYTES {
            return Err(ProfileStoreError::StoreTooLarge {
                bytes: encoded.len(),
            });
        }
        write_atomically(&self.path, &encoded)?;
        Ok(ProfileStoreSaveReport {
            path: self.path.clone(),
            bytes: encoded.len(),
            sections: self.sections.len(),
        })
    }
}

/// تقرير كتابة ناجحة: أين وكم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileStoreSaveReport {
    pub path: PathBuf,
    pub bytes: usize,
    pub sections: usize,
}

enum ReadOutcome {
    Missing,
    Loaded(BTreeMap<String, Value>),
    Corrupt(String),
    UnsupportedVersion(u64),
    Unreadable(String),
}

fn read_store_file(path: &Path) -> ReadOutcome {
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return ReadOutcome::Missing,
        Err(error) => return ReadOutcome::Unreadable(error.to_string()),
    };
    // قراءة محدودة بحد الحجم + 1 حتى لا يبتلع ملف
    // ضخم/عدائي الذاكرة.
    let mut bytes = Vec::new();
    let limit = (MAX_PROFILE_STORE_BYTES + 1) as u64;
    if let Err(error) = Read::by_ref(&mut file).take(limit).read_to_end(&mut bytes) {
        return ReadOutcome::Unreadable(error.to_string());
    }
    if bytes.len() > MAX_PROFILE_STORE_BYTES {
        return ReadOutcome::Corrupt(format!("file exceeds {MAX_PROFILE_STORE_BYTES} byte limit"));
    }
    let parsed: Value = match serde_json::from_slice(&bytes) {
        Ok(parsed) => parsed,
        Err(error) => return ReadOutcome::Corrupt(format!("invalid json: {error}")),
    };
    let Some(envelope) = parsed.as_object() else {
        return ReadOutcome::Corrupt("envelope is not an object".to_string());
    };
    match envelope.get("format").and_then(Value::as_str) {
        Some(PROFILE_STORE_FORMAT) => {}
        other => {
            return ReadOutcome::Corrupt(format!("unexpected format marker: {other:?}"));
        }
    }
    let Some(version) = envelope.get("version").and_then(Value::as_u64) else {
        return ReadOutcome::Corrupt("missing or non-integer version".to_string());
    };
    if version > PROFILE_STORE_VERSION {
        return ReadOutcome::UnsupportedVersion(version);
    }
    if version == 0 {
        return ReadOutcome::Corrupt("version 0 is not a real format".to_string());
    }
    let Some(sections) = envelope.get("sections").and_then(Value::as_object) else {
        return ReadOutcome::Corrupt("missing or non-object sections".to_string());
    };
    if sections.len() > MAX_PROFILE_SECTIONS {
        return ReadOutcome::Corrupt(format!("too many sections: {}", sections.len()));
    }
    let mut loaded = BTreeMap::new();
    for (name, value) in sections {
        // قسم باسم غريب/عميق/سري-المظهر يُسقط وحده
        // ولا يُسقط باقي البروفايل.
        if !valid_section_name(name) || json_depth(value) > MAX_PROFILE_JSON_DEPTH {
            continue;
        }
        if find_secret_key(value).is_some() {
            continue;
        }
        loaded.insert(name.clone(), value.clone());
    }
    ReadOutcome::Loaded(loaded)
}

/// عزل ملف فاسد بإعادة تسميته، بلا حذف وبلا كتابة
/// فوق عزل سابق. الفشل يعيد `None` ولا يسقط التحميل؛
/// الحفظ اللاحق سيستبدل الملف ذريًا على أي حال.
fn quarantine(path: &Path) -> Option<PathBuf> {
    let file_name = path.file_name()?.to_string_lossy().into_owned();
    for attempt in 0..100 {
        let candidate_name = if attempt == 0 {
            format!("{file_name}.corrupt")
        } else {
            format!("{file_name}.corrupt-{attempt}")
        };
        let candidate = path.with_file_name(candidate_name);
        if candidate.exists() {
            continue;
        }
        return fs::rename(path, &candidate).ok().map(|()| candidate);
    }
    None
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent {
        ensure_profile_dir(parent)?;
    }
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| PROFILE_STORE_FILE_NAME.to_string());
    // مؤقت فريد في نفس المجلد (نفس نظام الملفات حتى
    // يكون rename ذريًا)، يُنشأ حصريًا بصلاحيات 0600.
    let mut temp_path = None;
    let mut temp_file = None;
    for _ in 0..100 {
        let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate =
            path.with_file_name(format!(".{file_name}.tmp-{}-{unique}", std::process::id()));
        match create_private_file(&candidate) {
            Ok(file) => {
                temp_path = Some(candidate);
                temp_file = Some(file);
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    let (temp_path, mut temp_file) = match (temp_path, temp_file) {
        (Some(path), Some(file)) => (path, file),
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "could not allocate a unique profile store temp file",
            ));
        }
    };
    let write_result = (|| -> io::Result<()> {
        temp_file.write_all(bytes)?;
        temp_file.sync_all()?;
        drop(temp_file);
        fs::rename(&temp_path, path)?;
        sync_dir(parent);
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    write_result
}

fn ensure_profile_dir(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // مجلد أنشأناه نحن: خاص بالمستخدم فقط. مجلد
        // قائم لا نلمس صلاحياته (قرار المضيف/المستخدم).
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn create_private_file(path: &Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // تأكيد صريح حتى لو غيّر umask/نظام ملفات النتيجة.
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

fn sync_dir(parent: Option<&Path>) {
    #[cfg(unix)]
    {
        if let Some(parent) = parent {
            if let Ok(dir) = fs::File::open(parent) {
                let _ = dir.sync_all();
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = parent;
    }
}

// ------------------------------------------------- قراءة متسامحة للأقسام

/// حقل منطقي من قسم، أو `None` عند الغياب/نوع خاطئ.
pub(crate) fn state_bool(state: &Value, key: &str) -> Option<bool> {
    state.get(key).and_then(Value::as_bool)
}

/// حقل عدد صحيح غير سالب من قسم.
pub(crate) fn state_u64(state: &Value, key: &str) -> Option<u64> {
    state.get(key).and_then(Value::as_u64)
}

/// حقل عدد صحيح من قسم.
pub(crate) fn state_i64(state: &Value, key: &str) -> Option<i64> {
    state.get(key).and_then(Value::as_i64)
}

/// حقل عشري من قسم (منتهٍ فقط).
pub(crate) fn state_f64(state: &Value, key: &str) -> Option<f64> {
    state
        .get(key)
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
}

/// حقل نصي من قسم.
pub(crate) fn state_str<'a>(state: &'a Value, key: &str) -> Option<&'a str> {
    state.get(key).and_then(Value::as_str)
}

/// حقل مصفوفة من قسم.
pub(crate) fn state_array<'a>(state: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
    state.get(key).and_then(Value::as_array)
}

/// حقل كائن من قسم.
pub(crate) fn state_object<'a>(state: &'a Value, key: &str) -> Option<&'a Map<String, Value>> {
    state.get(key).and_then(Value::as_object)
}

/// نصوص مصفوفة JSON مع حد عدد وطول؛ غير النصي يُتخطى.
pub(crate) fn state_string_list(state: &Value, key: &str, max_items: usize) -> Option<Vec<String>> {
    let items = state_array(state, key)?;
    Some(
        items
            .iter()
            .filter_map(Value::as_str)
            .filter(|text| text.len() <= 8192)
            .take(max_items)
            .map(str::to_string)
            .collect(),
    )
}

/// أعداد مصفوفة JSON مع حد عدد.
pub(crate) fn state_u64_list(state: &Value, key: &str, max_items: usize) -> Option<Vec<u64>> {
    let items = state_array(state, key)?;
    Some(
        items
            .iter()
            .filter_map(Value::as_u64)
            .take(max_items)
            .collect(),
    )
}

// ------------------------------------------------------- منسّق الخدمات

/// تقرير استعادة: ما طُبّق فعلًا لكل قسم.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileRestoreReport {
    /// (اسم القسم، حقول مطبقة) لكل خدمة وُجد قسمها.
    pub applied: Vec<(&'static str, usize)>,
    /// خدمات بلا قسم محفوظ (بقيت على افتراضياتها).
    pub missing_sections: Vec<&'static str>,
}

/// الخدمات المملوكة عند `LinkedCrates` في
/// `crates/browser` (ليست `thread_local`). المضيف
/// يبني الحزمة من حقوله عند فتح البروفايل/إغلاقه:
///
/// ```ignore
/// let (mut persistence, report) = ProfilePersistence::open(profile_dir);
/// persistence.restore_owned(&mut OwnedProfileServices {
///     ads: &mut self.profile_ads, /* ... */
/// });
/// // عند التغيير/الإغلاق:
/// persistence.close_with_owned(&mut OwnedProfileServices { /* ... */ })?;
/// ```
pub struct OwnedProfileServices<'a> {
    pub ads: &'a mut crate::profile_ads::ProfileAds,
    pub browser_data: &'a mut crate::profile_browser_data::ProfileBrowserData,
    pub content_settings: &'a mut crate::profile_content_settings::ProfileContentSettings,
    pub extensions: &'a mut crate::profile_extensions::ProfileExtensions,
    pub permissions: &'a mut crate::profile_permissions::ProfilePermissions,
    pub search: &'a mut crate::profile_search::ProfileSearch,
    pub talk: &'a mut crate::profile_talk::ProfileTalk,
    pub remaining: &'a mut crate::profile_remaining::ProfileRemaining,
    pub wave7: &'a mut crate::profile_wave7::ProfileWave7,
    pub wave13a: &'a mut crate::profile_wave13a::ProfileWave13a,
    pub wave14a: &'a mut crate::profile_wave14a::ProfileWave14a,
    pub wave14d: &'a mut crate::profile_wave14d::ProfileWave14d,
}

/// منسّق الحفظ الدائم لبروفايل واحد: يملك المخزن،
/// يستعيد خدمات خيط الواجهة عند الفتح، ويلتقطها عند
/// الحفظ/الإغلاق. يُستدعى مرة عند إنشاء البروفايل
/// قبل تغذية الخدمات بأحداث، وعلى خيط الواجهة نفسه
/// الذي تعيش عليه الخدمات `thread_local`.
#[derive(Debug)]
pub struct ProfilePersistence {
    store: ProfileStore,
    dirty: bool,
}

impl ProfilePersistence {
    /// فتح بروفايل: تحميل من القرص + استعادة فورية
    /// لخدمات خيط الواجهة. لا سقوط عند غياب/فساد؛
    /// النتيجة في التقرير و`load_outcome`.
    pub fn open(profile_dir: &Path) -> (Self, ProfileRestoreReport) {
        let store = ProfileStore::load_from_dir(profile_dir);
        let persistence = ProfilePersistence {
            store,
            dirty: false,
        };
        let report = persistence.restore_thread_local_services();
        (persistence, report)
    }

    /// فتح من مسار ملف صريح (نفس دلالة `open`).
    pub fn open_at(path: PathBuf) -> (Self, ProfileRestoreReport) {
        let store = ProfileStore::load_from_path(path);
        let persistence = ProfilePersistence {
            store,
            dirty: false,
        };
        let report = persistence.restore_thread_local_services();
        (persistence, report)
    }

    /// ما حدث عند تحميل الملف من القرص.
    pub fn load_outcome(&self) -> &ProfileStoreLoadOutcome {
        self.store.load_outcome()
    }

    /// المخزن نفسه (قراءة أقسام/تشخيص).
    pub fn store(&self) -> &ProfileStore {
        &self.store
    }

    /// تعليم أن حالة خدمة تغيّرت؛ الحفظ الفعلي عند
    /// `save_if_dirty*` (المضيف يقرر الإيقاع: بعد حدث
    /// يغيّر pref، أو دوريًا، أو عند الإغلاق).
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// هل عُلّم تغيير لم يُحفظ بعد؟
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// استعادة خدمة واحدة مملوكة من قسمها إن وجد.
    pub fn restore_into<T: PersistedProfileService>(&self, service: &mut T) -> Option<usize> {
        self.store
            .section(T::SECTION)
            .map(|state| service.import_persisted_state(state))
    }

    /// التقاط خدمة واحدة مملوكة إلى قسمها (ذاكرة؛
    /// الكتابة عند `save*`).
    pub fn capture_from<T: PersistedProfileService>(
        &mut self,
        service: &T,
    ) -> Result<(), ProfileStoreError> {
        self.store
            .set_section(T::SECTION, service.export_persisted_state())
    }

    /// استعادة كل الخدمات المملوكة عند المضيف.
    pub fn restore_owned(&self, owned: &mut OwnedProfileServices<'_>) -> ProfileRestoreReport {
        let mut report = ProfileRestoreReport::default();
        macro_rules! restore {
            ($field:ident, $ty:ty) => {
                match self.restore_into(owned.$field) {
                    Some(applied) => report
                        .applied
                        .push((<$ty as PersistedProfileService>::SECTION, applied)),
                    None => report
                        .missing_sections
                        .push(<$ty as PersistedProfileService>::SECTION),
                }
            };
        }
        restore!(ads, crate::profile_ads::ProfileAds);
        restore!(
            browser_data,
            crate::profile_browser_data::ProfileBrowserData
        );
        restore!(
            content_settings,
            crate::profile_content_settings::ProfileContentSettings
        );
        restore!(extensions, crate::profile_extensions::ProfileExtensions);
        restore!(permissions, crate::profile_permissions::ProfilePermissions);
        restore!(search, crate::profile_search::ProfileSearch);
        restore!(talk, crate::profile_talk::ProfileTalk);
        restore!(remaining, crate::profile_remaining::ProfileRemaining);
        restore!(wave7, crate::profile_wave7::ProfileWave7);
        restore!(wave13a, crate::profile_wave13a::ProfileWave13a);
        restore!(wave14a, crate::profile_wave14a::ProfileWave14a);
        restore!(wave14d, crate::profile_wave14d::ProfileWave14d);
        report
    }

    /// التقاط كل الخدمات المملوكة إلى أقسامها.
    pub fn capture_owned(
        &mut self,
        owned: &OwnedProfileServices<'_>,
    ) -> Result<(), ProfileStoreError> {
        self.capture_from(owned.ads)?;
        self.capture_from(owned.browser_data)?;
        self.capture_from(owned.content_settings)?;
        self.capture_from(owned.extensions)?;
        self.capture_from(owned.permissions)?;
        self.capture_from(owned.search)?;
        self.capture_from(owned.talk)?;
        self.capture_from(owned.remaining)?;
        self.capture_from(owned.wave7)?;
        self.capture_from(owned.wave13a)?;
        self.capture_from(owned.wave14a)?;
        self.capture_from(owned.wave14d)?;
        Ok(())
    }

    /// استعادة خدمات خيط الواجهة من الأقسام المحملة.
    /// تُستدعى تلقائيًا في `open`؛ إعادة استدعائها
    /// تعيد تطبيق الأقسام كما هي في الذاكرة.
    pub fn restore_thread_local_services(&self) -> ProfileRestoreReport {
        let mut report = ProfileRestoreReport::default();
        macro_rules! restore_tl {
            ($module:ident) => {
                match self
                    .store
                    .section(<crate::$module::ServiceType as PersistedProfileService>::SECTION)
                {
                    Some(state) => {
                        let state = state.clone();
                        let applied = crate::$module::with_service(|service| {
                            service.import_persisted_state(&state)
                        });
                        report.applied.push((
                            <crate::$module::ServiceType as PersistedProfileService>::SECTION,
                            applied,
                        ));
                    }
                    None => report
                        .missing_sections
                        .push(<crate::$module::ServiceType as PersistedProfileService>::SECTION),
                }
            };
        }
        restore_tl!(profile_account);
        restore_tl!(profile_component_updater);
        restore_tl!(profile_containers);
        restore_tl!(profile_email_aliases);
        restore_tl!(profile_history_embeddings);
        restore_tl!(profile_local_ai);
        restore_tl!(profile_media);
        restore_tl!(profile_misc_metrics);
        restore_tl!(profile_p3a);
        restore_tl!(profile_passwords);
        restore_tl!(profile_psst);
        restore_tl!(profile_security);
        restore_tl!(profile_serp_metrics);
        restore_tl!(profile_ui);
        restore_tl!(profile_web_discovery);
        report
    }

    /// التقاط خدمات خيط الواجهة الحالية إلى أقسامها.
    pub fn capture_thread_local_services(&mut self) -> Result<(), ProfileStoreError> {
        macro_rules! capture_tl {
            ($module:ident) => {
                let state =
                    crate::$module::with_service(|service| service.export_persisted_state());
                self.store.set_section(
                    <crate::$module::ServiceType as PersistedProfileService>::SECTION,
                    state,
                )?;
            };
        }
        capture_tl!(profile_account);
        capture_tl!(profile_component_updater);
        capture_tl!(profile_containers);
        capture_tl!(profile_email_aliases);
        capture_tl!(profile_history_embeddings);
        capture_tl!(profile_local_ai);
        capture_tl!(profile_media);
        capture_tl!(profile_misc_metrics);
        capture_tl!(profile_p3a);
        capture_tl!(profile_passwords);
        capture_tl!(profile_psst);
        capture_tl!(profile_security);
        capture_tl!(profile_serp_metrics);
        capture_tl!(profile_ui);
        capture_tl!(profile_web_discovery);
        Ok(())
    }

    /// التقاط خدمات خيط الواجهة وكتابة ذرية فورية.
    pub fn save(&mut self) -> Result<ProfileStoreSaveReport, ProfileStoreError> {
        self.capture_thread_local_services()?;
        let report = self.store.save()?;
        self.dirty = false;
        Ok(report)
    }

    /// التقاط خيط الواجهة + المملوكة وكتابة ذرية فورية.
    pub fn save_with_owned(
        &mut self,
        owned: &OwnedProfileServices<'_>,
    ) -> Result<ProfileStoreSaveReport, ProfileStoreError> {
        self.capture_owned(owned)?;
        self.save()
    }

    /// حفظ فقط إن عُلّم تغيير؛ `None` إن لا شيء.
    pub fn save_if_dirty(&mut self) -> Result<Option<ProfileStoreSaveReport>, ProfileStoreError> {
        if !self.dirty {
            return Ok(None);
        }
        self.save().map(Some)
    }

    /// `save_if_dirty` مع الخدمات المملوكة.
    pub fn save_if_dirty_with_owned(
        &mut self,
        owned: &OwnedProfileServices<'_>,
    ) -> Result<Option<ProfileStoreSaveReport>, ProfileStoreError> {
        if !self.dirty {
            return Ok(None);
        }
        self.save_with_owned(owned).map(Some)
    }

    /// إغلاق البروفايل: حفظ أخير دائمًا (حتى بلا
    /// تعليم تغيير، لأن أحداث الخدمات لا تعلّم بنفسها)
    /// ثم إسقاط المنسّق.
    pub fn close(mut self) -> Result<ProfileStoreSaveReport, ProfileStoreError> {
        self.save()
    }

    /// إغلاق مع التقاط الخدمات المملوكة أيضًا.
    pub fn close_with_owned(
        mut self,
        owned: &OwnedProfileServices<'_>,
    ) -> Result<ProfileStoreSaveReport, ProfileStoreError> {
        self.capture_owned(owned)?;
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "onyx-profile-store-{tag}-{}-{unique}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn round_trip_through_recreation() {
        let dir = temp_dir("round-trip");
        let mut store = ProfileStore::load_from_dir(&dir);
        assert_eq!(store.load_outcome(), &ProfileStoreLoadOutcome::Missing);
        store
            .set_section(
                "p3a",
                serde_json::json!({"prefs": {"a": true, "n": 3}, "samples": [1, 2]}),
            )
            .unwrap();
        let report = store.save().unwrap();
        assert_eq!(report.sections, 1);
        assert!(report.bytes > 0);

        let reopened = ProfileStore::load_from_dir(&dir);
        assert_eq!(
            reopened.load_outcome(),
            &ProfileStoreLoadOutcome::Loaded { sections: 1 }
        );
        assert_eq!(
            reopened.section("p3a"),
            Some(&serde_json::json!({"prefs": {"a": true, "n": 3}, "samples": [1, 2]}))
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_file_is_quarantined_not_fatal() {
        let dir = temp_dir("corrupt");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(PROFILE_STORE_FILE_NAME);
        fs::write(&path, b"{not json at all").unwrap();

        let mut store = ProfileStore::load_from_dir(&dir);
        match store.load_outcome() {
            ProfileStoreLoadOutcome::Corrupt { quarantined_to, .. } => {
                let quarantined = quarantined_to.clone().expect("quarantine path");
                assert!(quarantined.exists(), "corrupt bytes preserved");
                assert_eq!(fs::read(&quarantined).unwrap(), b"{not json at all");
            }
            other => panic!("expected corrupt outcome, got {other:?}"),
        }
        assert!(!path.exists(), "corrupt file moved aside");
        // الحفظ بعد العزل يعمل ويبني ملفًا سليمًا.
        store
            .set_section("talk", serde_json::json!({"opted_in": true}))
            .unwrap();
        store.save().unwrap();
        let reopened = ProfileStore::load_from_dir(&dir);
        assert_eq!(
            reopened.section("talk"),
            Some(&serde_json::json!({"opted_in": true}))
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrong_format_and_oversize_are_corrupt_not_fatal() {
        let dir = temp_dir("wrong-format");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(PROFILE_STORE_FILE_NAME);
        fs::write(&path, br#"{"format":"other","version":1,"sections":{}}"#).unwrap();
        let store = ProfileStore::load_from_dir(&dir);
        assert!(matches!(
            store.load_outcome(),
            ProfileStoreLoadOutcome::Corrupt { .. }
        ));

        fs::write(&path, vec![b'x'; MAX_PROFILE_STORE_BYTES + 1]).unwrap();
        let store = ProfileStore::load_from_dir(&dir);
        assert!(matches!(
            store.load_outcome(),
            ProfileStoreLoadOutcome::Corrupt { .. }
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn newer_version_is_never_overwritten() {
        let dir = temp_dir("newer");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(PROFILE_STORE_FILE_NAME);
        let future = format!(
            r#"{{"format":"{PROFILE_STORE_FORMAT}","version":{},"sections":{{"p3a":{{"x":1}}}}}}"#,
            PROFILE_STORE_VERSION + 1
        );
        fs::write(&path, &future).unwrap();

        let mut store = ProfileStore::load_from_dir(&dir);
        assert_eq!(
            store.load_outcome(),
            &ProfileStoreLoadOutcome::UnsupportedVersion {
                found: PROFILE_STORE_VERSION + 1
            }
        );
        store
            .set_section("p3a", serde_json::json!({"x": 2}))
            .unwrap();
        assert!(matches!(
            store.save(),
            Err(ProfileStoreError::UnsupportedVersionOnDisk { .. })
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), future);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn secret_like_string_values_are_rejected() {
        let dir = temp_dir("secret");
        let mut store = ProfileStore::load_from_dir(&dir);
        for value in [
            serde_json::json!({"password": "hunter2"}),
            serde_json::json!({"nested": {"api_key": "abc"}}),
            serde_json::json!({"service_tokens": {"svc": "tok"}}),
            serde_json::json!({"list": [{"cookie": "a=b"}]}),
        ] {
            assert!(
                matches!(
                    store.set_section("account", value),
                    Err(ProfileStoreError::SecretKeyRejected { .. })
                ),
                "secret-bearing section must be rejected"
            );
        }
        // حضور/عدد/تفعيل ليست أسرارًا.
        store
            .set_section(
                "account",
                serde_json::json!({
                    "authentication_token_present": true,
                    "token_requests": 3,
                    "password_manager_enabled": false,
                }),
            )
            .unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn section_limits_are_enforced() {
        let dir = temp_dir("limits");
        let mut store = ProfileStore::load_from_dir(&dir);
        assert!(matches!(
            store.set_section("Bad Name!", serde_json::json!({})),
            Err(ProfileStoreError::InvalidSectionName(_))
        ));
        let mut deep = serde_json::json!(1);
        for _ in 0..(MAX_PROFILE_JSON_DEPTH + 5) {
            deep = serde_json::json!([deep]);
        }
        assert!(matches!(
            store.set_section("deep", deep),
            Err(ProfileStoreError::DepthExceeded { .. })
        ));
        let big = serde_json::json!({"blob": "x".repeat(MAX_PROFILE_SECTION_BYTES)});
        assert!(matches!(
            store.set_section("big", big),
            Err(ProfileStoreError::SectionTooLarge { .. })
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn saved_file_is_0600_and_dir_0700_and_no_temp_left() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("perms");
        let mut store = ProfileStore::load_from_dir(&dir);
        store
            .set_section("media", serde_json::json!({"prefs": {}}))
            .unwrap();
        store.save().unwrap();
        let file_mode = fs::metadata(dir.join(PROFILE_STORE_FILE_NAME))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(file_mode, 0o600);
        let dir_mode = fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(dir_mode, 0o700);
        // لا مؤقتات متبقية بعد كتابة ناجحة، وإعادة
        // الحفظ فوق ملف قائم تستبدله ذريًا بنفس الصلاحيات.
        store
            .set_section("media", serde_json::json!({"prefs": {"a": true}}))
            .unwrap();
        store.save().unwrap();
        let names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec![PROFILE_STORE_FILE_NAME.to_string()]);
        let file_mode = fs::metadata(dir.join(PROFILE_STORE_FILE_NAME))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(file_mode, 0o600);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_save_leaves_previous_file_intact() {
        // محاكاة فشل الكتابة: مجلد الهدف ملف لا مجلد،
        // فيفشل إنشاء المؤقت ويبقى أي ملف سابق كما هو.
        let dir = temp_dir("atomic-fail");
        fs::create_dir_all(&dir).unwrap();
        let blocker = dir.join("blocker");
        fs::write(&blocker, b"i am a file").unwrap();
        let path = blocker.join(PROFILE_STORE_FILE_NAME);
        let mut store = ProfileStore::load_from_path(path);
        store
            .set_section("p3a", serde_json::json!({"x": 1}))
            .unwrap();
        assert!(store.save().is_err());
        assert_eq!(fs::read(&blocker).unwrap(), b"i am a file");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn coordinator_round_trip_through_recreation_all_sections() {
        let dir = temp_dir("coordinator");
        let (persistence, report) = ProfilePersistence::open(&dir);
        assert_eq!(report.applied.len(), 0);

        let mut ads = crate::profile_ads::ProfileAds::default();
        let mut browser_data = crate::profile_browser_data::ProfileBrowserData::default();
        let mut content_settings =
            crate::profile_content_settings::ProfileContentSettings::default();
        let mut extensions = crate::profile_extensions::ProfileExtensions::default();
        let mut permissions = crate::profile_permissions::ProfilePermissions::default();
        let mut search = crate::profile_search::ProfileSearch::default();
        let mut talk = crate::profile_talk::ProfileTalk::default();
        let mut remaining = crate::profile_remaining::ProfileRemaining::default();
        let mut wave7 = crate::profile_wave7::ProfileWave7::default();
        let mut wave13a = crate::profile_wave13a::ProfileWave13a::default();
        let mut wave14a = crate::profile_wave14a::ProfileWave14a::default();
        let mut wave14d = crate::profile_wave14d::ProfileWave14d::default();
        wave13a.wallet_checks = 5;
        wave14a.rewards_events = 6;
        wave14d.ads_events = 7;
        wave7.news_opens = 41;
        wave7.cosmetic_navigations = 7;
        talk.import_persisted_state(&serde_json::json!({
            "user_opted_in": true,
            "own_server_endpoint": "https://talk.example.org",
            "sessions_prepared": 3,
        }));

        crate::profile_security::with_service(|service| {
            service.set_safe_browsing_choice(
                crate::profile_security::SafeBrowsingChoice::NoProtection,
            );
        });
        crate::profile_passwords::with_service(|service| {
            service.import_persisted_state(&serde_json::json!({
                "never_save_origins": ["https://bank.example"],
                "delayed_refreshes_run": 2,
            }));
        });
        crate::profile_ui::with_service(|service| {
            service.import_persisted_state(&serde_json::json!({
                "new_tab_views": 99,
            }));
        });
        crate::profile_misc_metrics::with_service(|service| {
            service.import_persisted_state(&serde_json::json!({
                "histograms": { "Test.Histogram": [1, 2, 3] },
                "web3_enabled": true,
                "accept_languages": "ar-EG,ar",
            }));
        });
        crate::profile_history_embeddings::with_service(|service| {
            service.import_persisted_state(&serde_json::json!({
                "visits": [{
                    "url_id": 5, "visit_id": 6,
                    "visit_time_micros": 1000, "last_visit_micros": 2000,
                    "url": "https://example.org/page", "title": "Example",
                    "passages": ["hello world"],
                    "embeddings": [{ "word_count": 2, "data": [0.5, 0.5] }],
                }],
                "next_job_id": 9,
            }));
        });
        crate::profile_psst::with_service(|service| {
            service.import_persisted_state(&serde_json::json!({
                "pref_booleans": { "brave.psst.enabled": true },
                "component_version": "1.2.3",
            }));
        });

        let save_report = persistence
            .close_with_owned(&OwnedProfileServices {
                ads: &mut ads,
                browser_data: &mut browser_data,
                content_settings: &mut content_settings,
                extensions: &mut extensions,
                permissions: &mut permissions,
                search: &mut search,
                talk: &mut talk,
                remaining: &mut remaining,
                wave7: &mut wave7,
                wave13a: &mut wave13a,
                wave14a: &mut wave14a,
                wave14d: &mut wave14d,
            })
            .unwrap();
        assert_eq!(save_report.sections, 27);

        let raw = fs::read_to_string(dir.join(PROFILE_STORE_FILE_NAME)).unwrap();
        for forbidden in [
            "\"password\"",
            "authentication_token\"",
            "private_key\"",
            "api_key\"",
        ] {
            assert!(
                !raw.contains(forbidden),
                "secret-like key leaked: {forbidden}"
            );
        }

        // إفساد حالة خيط الواجهة ثم إعادة الإنشاء:
        // الاستعادة من القرص يجب أن تعيد القيم المحفوظة.
        crate::profile_security::with_service(|service| {
            service.set_safe_browsing_choice(
                crate::profile_security::SafeBrowsingChoice::StandardProtection,
            );
        });
        crate::profile_passwords::with_service(|service| {
            service.import_persisted_state(&serde_json::json!({
                "never_save_origins": [],
            }));
        });
        crate::profile_ui::with_service(|service| {
            service.import_persisted_state(&serde_json::json!({
                "new_tab_views": 0,
            }));
        });

        let (persistence, report) = ProfilePersistence::open(&dir);
        assert_eq!(report.applied.len(), 15);
        let mut ads2 = crate::profile_ads::ProfileAds::default();
        let mut browser_data2 = crate::profile_browser_data::ProfileBrowserData::default();
        let mut content_settings2 =
            crate::profile_content_settings::ProfileContentSettings::default();
        let mut extensions2 = crate::profile_extensions::ProfileExtensions::default();
        let mut permissions2 = crate::profile_permissions::ProfilePermissions::default();
        let mut search2 = crate::profile_search::ProfileSearch::default();
        let mut talk2 = crate::profile_talk::ProfileTalk::default();
        let mut remaining2 = crate::profile_remaining::ProfileRemaining::default();
        let mut wave7_2 = crate::profile_wave7::ProfileWave7::default();
        let mut wave13a_2 = crate::profile_wave13a::ProfileWave13a::default();
        let mut wave14a_2 = crate::profile_wave14a::ProfileWave14a::default();
        let mut wave14d_2 = crate::profile_wave14d::ProfileWave14d::default();
        let owned_report = persistence.restore_owned(&mut OwnedProfileServices {
            ads: &mut ads2,
            browser_data: &mut browser_data2,
            content_settings: &mut content_settings2,
            extensions: &mut extensions2,
            permissions: &mut permissions2,
            search: &mut search2,
            talk: &mut talk2,
            remaining: &mut remaining2,
            wave7: &mut wave7_2,
            wave13a: &mut wave13a_2,
            wave14a: &mut wave14a_2,
            wave14d: &mut wave14d_2,
        });
        assert_eq!(owned_report.applied.len(), 12);
        assert_eq!(wave13a_2.wallet_checks, 5);
        assert_eq!(wave14a_2.rewards_events, 6);
        assert_eq!(wave14d_2.ads_events, 7);
        assert_eq!(wave7_2.news_opens, 41);
        assert_eq!(wave7_2.cosmetic_navigations, 7);
        let talk_state = talk2.export_persisted_state();
        assert_eq!(talk_state["user_opted_in"], serde_json::json!(true));
        assert_eq!(
            talk_state["own_server_endpoint"],
            serde_json::json!("https://talk.example.org")
        );

        crate::profile_security::with_service(|service| {
            assert_eq!(
                service.safe_browsing_choice(),
                crate::profile_security::SafeBrowsingChoice::NoProtection
            );
        });
        crate::profile_passwords::with_service(|service| {
            assert_eq!(
                service.export_persisted_state()["never_save_origins"],
                serde_json::json!(["https://bank.example"])
            );
        });
        crate::profile_ui::with_service(|service| {
            assert_eq!(
                service.export_persisted_state()["new_tab_views"],
                serde_json::json!(99)
            );
        });
        crate::profile_misc_metrics::with_service(|service| {
            let state = service.export_persisted_state();
            assert_eq!(
                state["histograms"]["Test.Histogram"],
                serde_json::json!([1, 2, 3])
            );
            assert_eq!(state["web3_enabled"], serde_json::json!(true));
            assert_eq!(state["accept_languages"], serde_json::json!("ar-EG,ar"));
        });
        crate::profile_history_embeddings::with_service(|service| {
            let state = service.export_persisted_state();
            assert_eq!(state["visits"].as_array().unwrap().len(), 1);
            assert_eq!(state["visits"][0]["url_id"], serde_json::json!(5));
            assert_eq!(state["next_job_id"], serde_json::json!(9));
        });
        crate::profile_psst::with_service(|service| {
            let state = service.export_persisted_state();
            assert_eq!(
                state["pref_booleans"]["brave.psst.enabled"],
                serde_json::json!(true)
            );
            assert_eq!(state["component_version"], serde_json::json!("1.2.3"));
        });
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn off_the_record_passwords_persist_nothing() {
        let mut service = crate::profile_passwords::ProfilePasswords::new(
            crate::profile_passwords::ProfilePasswordsConfig {
                callback_delay_millis: 0,
                off_the_record: true,
            },
        )
        .unwrap();
        assert_eq!(
            service.import_persisted_state(&serde_json::json!({
                "never_save_origins": ["https://bank.example"],
            })),
            0
        );
        assert_eq!(
            service.export_persisted_state(),
            serde_json::json!({ "off_the_record": true })
        );
    }
}
