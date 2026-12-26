//! مرحلة 5 — إضافات unpacked: إدارة وتفعيل ما أمكن على CEF.
//!
//! الدراسة (بند 23): نظام إضافات Brave هو نظام Chromium
//! ‏(MV2/MV3) بتخصيص Brave في `browser/extensions` و
//! `components/brave_extension`؛ التثبيت من المتجر و
//! unpacked من وضع المطور، ولكل إضافة manifest بأذونات
//! وcontent scripts وbackground/service worker ونافذة.
//!
//! عائق CEF الموثق تاريخيًا: تبويب Alloy لا واجهة
//! إضافات له، فبُني سجل يدوي (`extensions.txt`) بحقن
//! content scripts فقط. EXT-002 أثبت بعدها خدمة
//! إضافات Chromium الأصلية في نافذة Chrome style
//! (متجر/background/popup)، وCORE-EXT-REGISTRY-UNIFY
//! (أسفل الملف) يوحّد السجلين على سجل Chromium نفسه:
//! اليدوي يُرحَّل عند الإقلاع أو يبقى محظورًا بسبب
//! معلن. إصلاح EXTU (مراجعة مستقلة 2026-12-23) أغلق
//! حواف كان ادعاء الشريحة فيها أوسع من الكود: معرّف
//! مفتاح manifest في التحميل اليدوي، ملكية البروفايل
//! قبل أي كتابة إقلاع، دهس مكوّن location=5/10، حذف
//! محظورات/أسطر مشوّهة عند إعادة الكتابة، شكل
//! Preferences الجزئي، ومخالفة المعاينة للإقلاع.
//! إصلاح EXTUR (مراجعة مستقلة لاحقة) أغلق حواف
//! أضيق: إزالة أصلية لا تحذف ملفات يدوي باقٍ،
//! مفتاح manifest الأصلية المخالف لمعرّف تسجيلها
//! في التصادم، مكرر تخطيط CRX بلا مفتاح في
//! التثبيت، حفظ بايتات الأسطر غير المستهدفة
//! بنهاياتها، مطابقة مالك SingletonLock كاملة،
//! وبطاقة يتيم+يدوي واحدة ولو بلا مفتاح.

//! ربط C6-DATA: تصنيف معرّفات الإضافات وحارس مسح
//! القائمة الخبيثة وجدول ميزات Brave API من جسر
//! `onyx-rust-extensions::shell_bridge`، وقرار تعطيل
//! تحديث المكونات من جسر `onyx-rust-updater::shell_bridge`
//! — بدل معاملة كل معرّف كإضافة مستخدم (MERGE2 §2.5).
//! الاعتماديات الدقيقة للمنسق في `docs/TEAM6-DATA-AR.md`.

use onyx_rust_extensions::shell_bridge::{
    brave_api_feature_on_channel, classify_extension_id, is_builtin_component_id,
    malware_sweep_should_run,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// تصنيف معرّف إضافة بجداول الأصل وحارس مسح الخبيثة
/// وميزات Brave API، من جسر extensions المترجم.
pub use onyx_rust_extensions::shell_bridge::{brave_api_feature, ExtensionIdClass};
/// اسم switch السماح بتحديث المكونات كما الأصل، من
/// جسر updater؛ فحصه في سطر الأوامر عند المضيف.
pub use onyx_rust_updater::shell_bridge::ALLOW_BRAVE_COMPONENT_UPDATE_SWITCH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentScript {
    pub matches: Vec<String>,
    pub exclude_matches: Vec<String>,
    pub js_files: Vec<String>,
    pub css_files: Vec<String>,
    pub run_at: String,
    pub all_frames: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub manifest_version: u64,
    pub description: String,
    pub permissions: Vec<String>,
    pub host_permissions: Vec<String>,
    pub content_scripts: Vec<ContentScript>,
    pub has_background: bool,
    pub has_popup: bool,
    pub path: String,
    pub enabled: bool,
    /// بصمة manifest وقت الموافقة؛ تغييره يعطّل حتى إعادة موافقة.
    pub manifest_hash: String,
}

impl ExtensionInfo {
    /// تصنيف معرّفها بجداول الأصل عبر الجسر.
    pub fn id_class(&self) -> ExtensionIdClass {
        classify_extension_id(&self.id)
    }
    /// مكوّن مدمج (Brave/CRLSet/Translate) لا يملكه
    /// المستخدم: لا حذف ولا تعطيل من واجهة الإضافات.
    pub fn is_builtin_component(&self) -> bool {
        is_builtin_component_id(&self.id)
    }
}

/// ميزات Brave API التي تطلبها الإضافة في أذوناتها
/// ولها متغير على هذه القناة بجدول الأصل — ليعرف
/// المستخدم/الواجهة أنها ميزات Brave خاصة لا chrome.*
/// عامة قبل ادعاء دعمها. التنفيذ الفعلي لهذه الـAPIs
/// غير موجود عندنا بعد (عائق CEF أعلى الملف).
pub fn brave_api_permissions(ext: &ExtensionInfo, channel: &str) -> Vec<String> {
    ext.permissions
        .iter()
        .filter(|p| brave_api_feature_on_channel(p, channel))
        .cloned()
        .collect()
}

/// هل يجوز تشغيل تحديث المكونات؟ قرار الأصل عبر جسر
/// updater: التعطيل يبقى إلا إن حضر switch السماح
/// ([`ALLOW_BRAVE_COMPONENT_UPDATE_SWITCH`]). جلب
/// المكونات نفسه يحتاج مقابلًا عندنا (بند 6).
pub fn component_update_may_run(
    is_component_update_disabled: bool,
    allow_switch_present: bool,
) -> bool {
    !onyx_rust_updater::shell_bridge::component_update_disabled(
        is_component_update_disabled,
        allow_switch_present,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionError {
    BadManifest(String),
    UnsupportedManifestVersion(u64),
    MissingName,
    /// معرّف مكوّن مدمج (Brave/CRLSet/Translate): رُفض
    /// التثبيت في سجل unpacked ولم يدخل السجل أصلًا.
    /// خطأ صريح حتى لا تعلن الواجهة نجاحًا كاذبًا
    /// (REV-LINK LINK-07).
    BuiltinComponent,
}

/// معرّف إضافة unpacked كما Chromium: SHA-256 للمسار،
/// أول 16 بايت تتحول حروف a-p.
pub fn unpacked_id(path: &str) -> String {
    let digest = Sha256::digest(path.as_bytes());
    digest[..16]
        .iter()
        .flat_map(|b| [b'a' + (b >> 4), b'a' + (b & 0xf)])
        .map(|c| c as char)
        .collect()
}

fn string_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// تحليل manifest.json والتحقق منه. أسماء __MSG_..__ تبقى
/// كما هي (لا locales بعد — عيب موثق).
pub fn parse_manifest(json_text: &str, path: &str) -> Result<ExtensionInfo, ExtensionError> {
    let v: Value =
        serde_json::from_str(json_text).map_err(|e| ExtensionError::BadManifest(e.to_string()))?;
    let manifest_version = v
        .get("manifest_version")
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    if manifest_version != 2 && manifest_version != 3 {
        return Err(ExtensionError::UnsupportedManifestVersion(manifest_version));
    }
    let name = v
        .get("name")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .ok_or(ExtensionError::MissingName)?
        .to_string();
    let mut content_scripts = Vec::new();
    if let Some(arr) = v.get("content_scripts").and_then(|x| x.as_array()) {
        for cs in arr {
            content_scripts.push(ContentScript {
                matches: string_list(cs.get("matches")),
                exclude_matches: string_list(cs.get("exclude_matches")),
                js_files: string_list(cs.get("js")),
                css_files: string_list(cs.get("css")),
                run_at: cs
                    .get("run_at")
                    .and_then(|x| x.as_str())
                    .unwrap_or("document_idle")
                    .to_string(),
                all_frames: cs
                    .get("all_frames")
                    .and_then(|x| x.as_bool())
                    .unwrap_or(false),
            });
        }
    }
    // MV2: أذونات مضيف داخل permissions؛ MV3 منفصلة.
    let mut permissions = string_list(v.get("permissions"));
    let mut host_permissions = string_list(v.get("host_permissions"));
    if manifest_version == 2 {
        let (hosts, perms): (Vec<_>, Vec<_>) = permissions
            .into_iter()
            .partition(|p| p.contains("://") || p == "<all_urls>");
        host_permissions = hosts;
        permissions = perms;
    }
    let canonical_path = std::fs::canonicalize(path)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string());
    // EXTU-01: مفتاح manifest صالح يحدد معرّف Chromium
    // الحقيقي حتى في unpacked يدوي بمسار آخر؛ بصمة
    // المسار وحدها كانت تعمي التحميل/التثبيت اليدوي عن
    // أصلية مسجلة بمعرّف المفتاح فيُحقن فوقها. مفتاح
    // غير صالح يبقى بصمة مسار هنا ويُحظر في خطة
    // الترحيل (manifest-key-invalid) ويُستبعد من الحقن.
    let key_id = v
        .get("key")
        .and_then(|k| k.as_str())
        .and_then(key_extension_id);
    Ok(ExtensionInfo {
        id: key_id.unwrap_or_else(|| unpacked_id(&canonical_path)),
        name,
        version: v
            .get("version")
            .and_then(|x| x.as_str())
            .unwrap_or("0")
            .to_string(),
        manifest_version,
        description: v
            .get("description")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        permissions,
        host_permissions,
        content_scripts,
        has_background: v.get("background").is_some(),
        has_popup: v
            .get("action")
            .and_then(|a| a.get("default_popup"))
            .is_some()
            || v.get("browser_action")
                .and_then(|a| a.get("default_popup"))
                .is_some(),
        path: canonical_path,
        enabled: true,
        manifest_hash: Sha256::digest(json_text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    })
}

/// مطابقة نمط Chrome match pattern ‏(scheme://host/path).
pub fn match_pattern_matches(pattern: &str, url: &str) -> bool {
    if pattern == "<all_urls>" {
        return url.starts_with("http://") || url.starts_with("https://");
    }
    let Some((pscheme, prest)) = pattern.split_once("://") else {
        return false;
    };
    let Some((uscheme, urest)) = url.split_once("://") else {
        return false;
    };
    if pscheme != "*" && pscheme != uscheme {
        return false;
    }
    if pscheme == "*" && uscheme != "http" && uscheme != "https" {
        return false;
    }
    let (phost, ppath) = match prest.split_once('/') {
        Some((h, p)) => (h, format!("/{p}")),
        None => (prest, "/*".to_string()),
    };
    let (uhostport, upath) = match urest.split_once('/') {
        Some((h, p)) => (h, format!("/{p}")),
        None => (urest, "/".to_string()),
    };
    let phost = phost.split(':').next().unwrap_or("");
    let uhost = uhostport.split(':').next().unwrap_or("");
    let host_ok = if phost == "*" {
        true
    } else if let Some(domain) = phost.strip_prefix("*.") {
        uhost == domain || uhost.ends_with(&format!(".{domain}"))
    } else {
        uhost.eq_ignore_ascii_case(phost)
    };
    if !host_ok {
        return false;
    }
    // المسار بلا query/fragment، و* أي موضع (glob بسيط).
    let upath = upath.split(['?', '#']).next().unwrap_or("/");
    glob_match(&ppath, upath)
}

fn glob_match(pattern: &str, text: &str) -> bool {
    // مطابقة * متكررة بلا تراجع أسي (خوارزمية نجمتين).
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = pi;
            mark = ti;
            pi += 1;
        } else if star != usize::MAX {
            pi = star + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// أذونات حساسة تُعرض للمستخدم قبل التفعيل.
pub fn sensitive_permissions(ext: &ExtensionInfo) -> Vec<String> {
    let mut out: Vec<String> = ext
        .permissions
        .iter()
        .filter(|p| {
            matches!(
                p.as_str(),
                "tabs"
                    | "scripting"
                    | "webNavigation"
                    | "declarativeNetRequest"
                    | "declarativeNetRequestWithHostAccess"
                    | "management"
                    | "contentSettings"
                    | "browsingData"
                    | "topSites"
                    | "sessions"
                    | "identity"
                    | "webRequest"
                    | "webRequestBlocking"
                    | "cookies"
                    | "history"
                    | "bookmarks"
                    | "downloads"
                    | "clipboardRead"
                    | "debugger"
                    | "nativeMessaging"
                    | "proxy"
                    | "privacy"
            )
        })
        .cloned()
        .collect();
    if ext
        .host_permissions
        .iter()
        .any(|h| h == "<all_urls>" || h == "*://*/*")
        || ext.content_scripts.iter().any(|cs| {
            cs.matches
                .iter()
                .any(|m| m == "<all_urls>" || m == "*://*/*")
        })
    {
        out.push("all_sites".to_string());
    }
    out
}

#[derive(Debug, Default, Clone)]
pub struct ExtensionRegistry {
    pub items: Vec<ExtensionInfo>,
}
impl ExtensionRegistry {
    /// تثبيت unpacked: نفس المسار يُستبدل (إعادة تحميل).
    /// معرّف مكوّن مدمج يُرفض بـ[`ExtensionError::
    /// BuiltinComponent`]: ليس إضافة مستخدم ولا يدخل
    /// سجل unpacked أصلًا (MERGE2 §5.4). الرفض معلن
    /// في النتيجة لا مبتلع (REV-LINK LINK-07): على
    /// الواجهة أن تعلن الرفض لا «ثُبّتت»؛ تجاهل
    /// النتيجة تحذير مترجم عند المستدعي.
    pub fn install(&mut self, ext: ExtensionInfo) -> Result<(), ExtensionError> {
        if ext.is_builtin_component() {
            return Err(ExtensionError::BuiltinComponent);
        }
        self.items.retain(|e| e.id != ext.id);
        self.items.push(ext);
        Ok(())
    }
    /// كـ[`Self::install`] بقيمة منطقية للمستدعين
    /// القائمين؛ الجديد يستعمل `install` لسبب الرفض.
    pub fn install_checked(&mut self, ext: ExtensionInfo) -> bool {
        self.install(ext).is_ok()
    }
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> bool {
        if is_builtin_component_id(id) {
            return false;
        }
        match self.items.iter_mut().find(|e| e.id == id) {
            Some(e) => {
                e.enabled = enabled;
                true
            }
            None => false,
        }
    }
    pub fn remove(&mut self, id: &str) -> bool {
        if is_builtin_component_id(id) {
            return false;
        }
        let n = self.items.len();
        self.items.retain(|e| e.id != id);
        self.items.len() != n
    }
    /// مسح قائمة خبيثة محدّثة: لا يعمل إلا بحارس الأصل
    /// عبر الجسر (قاعدة Safe Browsing جاهزة وخدمة
    /// إضافات حاضرة)، وإلا أُعيد تفعيل المحظور نفسه.
    /// عند العمل يعطّل المثبتة المدرجة (غير المدمجة)
    /// ويعيد معرّفات ما عُطّل فعلًا. جلب القائمة نفسه
    /// خدمة تحتاج مقابلًا عندنا (بند 6).
    pub fn sweep_malware_blocklist(
        &mut self,
        safe_browsing_database_ready: bool,
        extension_service_present: bool,
        blocklisted_ids: &[String],
    ) -> Vec<String> {
        if !malware_sweep_should_run(safe_browsing_database_ready, extension_service_present) {
            return Vec::new();
        }
        let mut disabled = Vec::new();
        for ext in self.items.iter_mut() {
            if ext.enabled
                && !ext.is_builtin_component()
                && blocklisted_ids.iter().any(|id| id == &ext.id)
            {
                ext.enabled = false;
                disabled.push(ext.id.clone());
            }
        }
        disabled
    }
    /// ملفات content scripts الواجب حقنها في هذا الرابط
    /// من الإضافات المفعلة فقط: (مسار الإضافة، ملف js).
    pub fn scripts_for_url(&self, url: &str) -> Vec<(String, String)> {
        self.scripts_for_frame(url, true)
            .into_iter()
            .map(|(p, f, _)| (p, f))
            .collect()
    }
    /// (مسار إضافة، ملف، run_at) مع احترام all_frames
    /// وexclude_matches (S45-09). ملفات CSS بامتدادها.
    pub fn scripts_for_frame(
        &self,
        url: &str,
        is_main_frame: bool,
    ) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for ext in self
            .items
            .iter()
            .filter(|e| e.enabled && !e.is_builtin_component())
        {
            for cs in &ext.content_scripts {
                if !is_main_frame && !cs.all_frames {
                    continue;
                }
                if cs.matches.iter().any(|m| match_pattern_matches(m, url))
                    && !cs
                        .exclude_matches
                        .iter()
                        .any(|m| match_pattern_matches(m, url))
                {
                    for js in cs.js_files.iter().chain(cs.css_files.iter()) {
                        out.push((ext.path.clone(), js.clone(), cs.run_at.clone()));
                    }
                }
            }
        }
        out
    }
    pub fn serialize(&self) -> String {
        self.items
            .iter()
            .map(|e| {
                format!(
                    "{}\t{}\t{}",
                    e.path,
                    if e.enabled { 1 } else { 0 },
                    e.manifest_hash
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    /// يعيد (مسار، مفعلة)؛ المضيف يعيد قراءة manifest.
    pub fn parse_paths(text: &str) -> Vec<(String, bool)> {
        Self::parse_entries(text)
            .into_iter()
            .map(|(p, e, _)| (p, e))
            .collect()
    }
    pub fn parse_entries(text: &str) -> Vec<(String, bool, String)> {
        text.lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                match f.len() {
                    2 => Some((f[0].to_string(), f[1] == "1", String::new())),
                    3 => Some((f[0].to_string(), f[1] == "1", f[2].to_string())),
                    _ => None,
                }
            })
            .collect()
    }
}

// ---- CORE-EXT-REGISTRY-UNIFY: سجل موحد واحد ----
//
// دراسة الأصل (بند 23): Brave فوق سجل إضافات Chromium
// واحد (`extensions::ExtensionRegistry::Get(profile)` في
// `brave_component_loader.cc:94`) وصفحة brave://extensions
// هي صفحة ذلك السجل (`window.open("chrome://extensions",
// "_self")` في brave_default_extensions_page.ts:118)؛
// لا سجل يدوي ثانٍ ولا حقن محتوى مكرر. عندنا ضرورة CEF
// (EXT-002) جعلت المدير الأصلي نافذة Chrome style وصفحة
// التبويب على سجل `extensions.txt` اليدوي، فانقسمت
// الحقيقة. التوحيد هنا بأقل كود وإدارة أذكى:
// - مصدر الحقيقة سجل Chromium نفسه على القرص:
//   `Default/Preferences` (`extensions.settings`) +
//   `Default/Extensions/<id>/<version>_0`؛ صفحة التبويب
//   وشريط الأدوات وقائمة puzzle وapps تقرأه عبر هذا
//   الجسر وحده، فإضافة المتجر المثبتة أصلًا تظهر في
//   التبويب بحالتها الحقيقية.
// - `extensions.txt` اليدوي يُرحَّل مرة واحدة عند
//   الإقلاع قبل CefInitialize (Chromium يملك Preferences
//   في الذاكرة أثناء التشغيل وكتابتها من تحت يده تضيع
//   أو تُدهس عند الخروج؛ مقاس بمجس الزرع): unpacked
//   يصير location=4 بمساره ووضع مطور مفعّل معلن، وCRX
//   المفكوك في `profile/extensions/<id>/<version>`
//   يُنسخ إلى `Default/Extensions/<id>/<version>_0`
//   location=1. ما يتعذر ترحيله يبقى يدويًا بسبب مرقم
//   صريح (لا حذف ولا ادعاء).
// - منع الازدواج: الترحيل يحذف الإدخال اليدوي،
//   وتحميل اليدوي يستبعد أي معرّف فعّال (مفتاح
//   manifest أولًا، EXTU-01) أو مسار موجود أصلًا في
//   السجل الأصلي الخام (مكوّنات location=5/10 وSecure
//   Preferences ضمنًا)، ومكرر يدوي ثانٍ بمعرّف واحد،
//   وحقن المحتوى اليدوي يزيل تكرار الملف نفسه.
//   الأصلية يحقنها Chromium وحده؛ حدود الإثبات في
//   وثيقة إصلاح EXTU لا ادعاء إطلاق هنا.
// - تعطيل/تفعيل/إزالة أصلية من صفحة التبويب تُطابَق في
//   `extensions-pending.txt` وتُطبَّق عند الإقلاع التالي
//   قبل CEF (المدير الأصلي يبقى المسار الفوري كما
//   الأصل)؛ إن تغيّرت الحالة في المدير بين الطابور
//   والإقلاع سقط الطابور فلا يدهس نية أحدث.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// مصدر إدخال في السجل الموحد.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtSource {
    /// مسجلة في سجل Chromium الأصلي (متجر/unpacked/CRX مرحّلة).
    Native,
    /// يدوية قديمة في extensions.txt لم تُرحَّل بعد/تعذّر ترحيلها.
    ManualLegacy,
}

/// حالة ترحيل إدخال يدوي كما تُعرض للمستخدم بصدق.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationStatus {
    /// أصلية أصلًا؛ لا ترحيل.
    Native,
    /// ستُرحَّل عند إعادة التشغيل التالية.
    Ready,
    /// مكررة مع أصلية؛ سيُحذف اليدوي عند الإقلاع.
    DuplicateNative,
    /// تعذّر الترحيل لسبب مرقم (كود ثابت لا نص حر).
    Blocked(&'static str),
}

/// إدخال واحد في السجل الموحد كما تراه كل الأسطح.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnifiedExtension {
    pub id: String,
    pub name: String,
    pub version: String,
    pub manifest_version: u64,
    pub description: String,
    pub permissions: Vec<String>,
    pub host_permissions: Vec<String>,
    pub enabled: bool,
    pub source: ExtSource,
    /// location في سجل Chromium (1 داخلي، 4 unpacked...)؛
    /// None لليدوي أو قرصي غير مسجل.
    pub location: Option<u64>,
    pub from_webstore: bool,
    /// مسار مجلد الإضافة المحلول على القرص.
    pub path: String,
    pub popup: String,
    pub icon_path: String,
    pub has_background: bool,
    /// مسجلة فعلًا في extensions.settings (لا قرصية يتيمة).
    pub registered: bool,
    pub migration: MigrationStatus,
    /// فعل أصلي مطابَق للإقلاع التالي: disable/enable/remove.
    pub pending: Option<String>,
    /// رقم سطرها في extensions.txt لليدوية (فعل دقيق
    /// على سطر بعينه عند تصادم/تكرار معرّف، EXTU-01/06)؛
    /// None للأصلية.
    pub manual_line: Option<usize>,
}

/// معرّف إضافة Chromium: 32 حرفًا a-p.
pub fn is_chromium_extension_id(id: &str) -> bool {
    id.len() == 32 && id.chars().all(|c| ('a'..='p').contains(&c))
}

fn prefs_path(dir: &Path) -> PathBuf {
    dir.join("Default").join("Preferences")
}
fn secure_prefs_path(dir: &Path) -> PathBuf {
    dir.join("Default").join("Secure Preferences")
}

/// PINPRRRR-01: دلالة خطأ نظام ملفات واحدة معلنة في
/// الطرفين (مرآة `ReadClassifiedFile` في
/// stage7_json_path.h حرفيًا بمصفوفة أخطاء مشتركة):
/// غياب حقيقي وحده مقروء غائب — ENOENT فقط، ويشمل
/// رابطًا مكسورًا هدفه غائب — وكل خطأ آخر غير مقروء:
/// حلقة رابط ELOOP، وENOTDIR (Default ملف/حلقة)،
/// وEACCES، ومجلد مكان الملف EISDIR. كان C++
/// `exists(path, ec)` يعامل ELOOP/ENOTDIR غيابًا
/// مقروءًا فيكتب puzzle نية فوق سجل يرفضه التبويب.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ClassifiedRead {
    Absent,
    Present(Vec<u8>),
    Unreadable,
}

fn read_classified(path: &Path) -> ClassifiedRead {
    // ملف خاص (FIFO/socket/device) أو مجلد غير مقروء
    // بلا تعليق: فتح غير حاجب ثم فحص النوع من المقبض
    // نفسه فلا سباق استبدال يعلّق القراءة (مرآة
    // ReadClassifiedFile في المضيف).
    #[cfg(unix)]
    {
        use std::io::Read;
        use std::os::unix::fs::OpenOptionsExt;
        // O_NONBLOCK على Linux.
        let mut file = match std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(0o4000)
            .open(path)
        {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return ClassifiedRead::Absent;
            }
            Err(_) => return ClassifiedRead::Unreadable,
        };
        match file.metadata() {
            Ok(meta) if meta.is_file() => {}
            _ => return ClassifiedRead::Unreadable,
        }
        let mut bytes = Vec::new();
        match file.read_to_end(&mut bytes) {
            Ok(_) => ClassifiedRead::Present(bytes),
            Err(_) => ClassifiedRead::Unreadable,
        }
    }
    #[cfg(not(unix))]
    match std::fs::read(path) {
        Ok(bytes) => ClassifiedRead::Present(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ClassifiedRead::Absent,
        Err(_) => ClassifiedRead::Unreadable,
    }
}

/// نص ملف تفضيلات مصنّف: غياب ENOENT وحده `{}`،
/// وUTF-8 فاسد أو أي خطأ نظام ملفات آخر غير مقروء.
fn read_prefs_text(path: &Path) -> Option<String> {
    match read_classified(path) {
        ClassifiedRead::Absent => Some("{}".to_string()),
        ClassifiedRead::Present(bytes) => String::from_utf8(bytes).ok(),
        ClassifiedRead::Unreadable => None,
    }
}

/// PINPR-02: حد عمق JSON واحد معلن بين Rust ومحلل
/// المضيف C++ (`kJsonMaxDepth` في stage7_extensions.h):
/// أكثر من 100 حاوية متداخلة = غير مقروء في الطرفين،
/// فلا يباعد حد serde الداخلي (128) محلل المضيف.
/// المسح واعٍ بالنصوص والهروب فلا تُحسب أقواس داخل
/// سلسلة؛ وفساد البنية نفسه يرفضه serde بعدها.
pub const PREFS_JSON_MAX_DEPTH: usize = 100;

fn prefs_json_depth_ok(text: &str) -> bool {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for c in text.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' | '[' => {
                depth += 1;
                if depth > PREFS_JSON_MAX_DEPTH {
                    return false;
                }
            }
            '}' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    true
}

/// تحليل مستند تفضيلات بدلالة موحدة مع المضيف
/// (PINPR-02): آخر مفتاح مكرر يغلب في كل مستوى
/// (serde Value)، وUTF-8 الفاسد يرفضه read_to_string
/// قبل هنا، والبديل الوحيد `\ud800` يرفضه serde،
/// والعمق فوق الحد المعلن يرفضه المسح أعلاه.
fn parse_prefs_json(text: &str) -> Option<Value> {
    if !prefs_json_depth_ok(text) {
        return None;
    }
    serde_json::from_str(text).ok()
}

/// قراءة Preferences: غيابها `{}` (بروفايل لم يُقلع بعد)،
/// وفسادها/شكلها غير المتوقع `None` فلا كتابة أبدًا فوقها.
fn read_prefs(dir: &Path) -> Option<Value> {
    // كاش تحليل بمفتاح بصمة المحتوى+حجمه: صفحة التبويب
    // وشريط الأدوات يقرآن السجل كثيرًا وPreferences قد
    // تكبر، فالتحليل وحده يُخزَّن. مفتاح mtime+حجم كان
    // يتصادم عند كتابة بنفس الحجم داخل دقة mtime
    // (PINP-04: [a,a] إلى [a,b]) فيعيد حالة قديمة.
    type PrefsCache = std::sync::Mutex<Option<(PathBuf, u64, usize, Value)>>;
    static CACHE: std::sync::OnceLock<PrefsCache> = std::sync::OnceLock::new();
    let path = prefs_path(dir);
    // PINPRRRR-01: غياب ENOENT وحده {}؛ حلقة/ENOTDIR/
    // EACCES/مجلد غير مقروء كما المضيف حرفيًا.
    let text = match read_classified(&path) {
        ClassifiedRead::Absent => return Some(Value::Object(Default::default())),
        ClassifiedRead::Present(bytes) => String::from_utf8(bytes).ok()?,
        ClassifiedRead::Unreadable => return None,
    };
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    let digest = hasher.finish();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(None));
    if let Ok(guard) = cache.lock() {
        if let Some((p, d, len, v)) = guard.as_ref() {
            if *p == path && *d == digest && *len == text.len() {
                return Some(v.clone());
            }
        }
    }
    let parsed: Option<Value> = parse_prefs_json(&text).filter(prefs_shape_ok);
    if let (Some(v), Ok(mut guard)) = (&parsed, cache.lock()) {
        *guard = Some((path, digest, text.len(), v.clone()));
    }
    parsed
}

/// شكل Preferences المتوقع في كل مستوى يمسّه عملنا
/// (EXTU-05): إدخال settings غير كائن كان يظهر مفعّلًا
/// ويُعلن طابوره «مطبقًا» كذبًا، وextensions.ui غير
/// كائن كان يرحّل unpacked بلا وضع مطور وبلا إعلان.
/// أي انحراف نوع في حقل نقرأه/نكتبه = شكل غير متوقع
/// فلا كتابة ولا ترحيل ولا طابور، وإعلان صادق.
fn prefs_shape_ok(v: &Value) -> bool {
    let Some(root) = v.as_object() else {
        return false;
    };
    let Some(ext) = root.get("extensions") else {
        return true;
    };
    let Some(ext) = ext.as_object() else {
        return false;
    };
    // CORE-EXT-PIN-POPUP: قائمة pin في سجل Chromium
    // (`extensions.toolbar.pinned_extensions`، تفضيل
    // ExtensionPrefs::GetPinnedExtensions في الأصل)؛
    // شكلها غير المتوقع = لا كتابة فوقها أبدًا.
    if let Some(toolbar) = ext.get("toolbar") {
        let Some(toolbar) = toolbar.as_object() else {
            return false;
        };
        if let Some(pinned) = toolbar.get("pinned_extensions") {
            let Some(pinned) = pinned.as_array() else {
                return false;
            };
            if !pinned.iter().all(|v| v.is_string()) {
                return false;
            }
        }
    }
    if let Some(ui) = ext.get("ui") {
        let Some(ui) = ui.as_object() else {
            return false;
        };
        if let Some(dev) = ui.get("developer_mode") {
            if !dev.is_boolean() {
                return false;
            }
        }
    }
    let Some(settings) = ext.get("settings") else {
        return true;
    };
    let Some(settings) = settings.as_object() else {
        return false;
    };
    settings.values().all(|entry| {
        let Some(entry) = entry.as_object() else {
            return false;
        };
        let num_ok = |key: &str| entry.get(key).map(|x| x.as_u64().is_some()).unwrap_or(true);
        let str_ok = |key: &str| entry.get(key).map(|x| x.is_string()).unwrap_or(true);
        let bool_ok = |key: &str| entry.get(key).map(|x| x.is_boolean()).unwrap_or(true);
        let reasons_ok = match entry.get("disable_reasons") {
            None => true,
            Some(Value::Array(a)) => a.iter().all(|r| r.as_u64().is_some()),
            Some(Value::Number(n)) => n.as_u64().is_some(),
            Some(_) => false,
        };
        let manifest_ok = entry.get("manifest").map(|m| m.is_object()).unwrap_or(true);
        num_ok("location")
            && num_ok("state")
            && str_ok("path")
            && bool_ok("from_webstore")
            && reasons_ok
            && manifest_ok
    })
}

fn read_prefs_uncached(dir: &Path) -> Option<Value> {
    let text = read_prefs_text(&prefs_path(dir))?;
    let v = parse_prefs_json(&text)?;
    prefs_shape_ok(&v).then_some(v)
}

/// قراءة Secure Preferences بشكلها المتوقع: غيابها
/// `{}`، وفسادها/شكلها غير المتوقع `None` فلا كتابة
/// ولا حكم تصادم أعمى فوقها.
fn read_secure_prefs(dir: &Path) -> Option<Value> {
    let text = read_prefs_text(&secure_prefs_path(dir))?;
    let v = parse_prefs_json(&text)?;
    prefs_shape_ok(&v).then_some(v)
}

/// معرّفات تملكها Secure Preferences؛ كتابة Preferences
/// وحدها لها قد تُدهس، فتُحظر معلنة لا تُخمَّن.
/// `None` = ملف موجود فاسد/شكل غير متوقع (EXTU-05:
/// كان يُعامل كغياب فيمضي الترحيل)؛ غيابه مجموعة فارغة.
fn secure_owned_ids_checked(dir: &Path) -> Option<HashSet<String>> {
    let v = read_secure_prefs(dir)?;
    Some(
        v.get("extensions")
            .and_then(|e| e.get("settings"))
            .and_then(|s| s.as_object())
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default(),
    )
}

fn secure_owned_ids(dir: &Path) -> HashSet<String> {
    secure_owned_ids_checked(dir).unwrap_or_default()
}

/// هل سجل الإضافات غير قابل للقراءة بشكل متوقع
/// (Preferences أو Secure Preferences)؟ الأسطح تعلن
/// ذلك بدل عرض حالة مخترعة، والإقلاع لا يكتب شيئًا.
pub fn ext_prefs_unreadable(dir: &Path) -> bool {
    read_prefs(dir).is_none() || secure_owned_ids_checked(dir).is_none()
}

/// وضع المطور كما في سجل Chromium (`extensions.ui`).
pub fn developer_mode(dir: &Path) -> bool {
    read_prefs(dir)
        .and_then(|p| {
            p.get("extensions")
                .and_then(|e| e.get("ui"))
                .and_then(|u| u.get("developer_mode"))
                .and_then(|d| d.as_bool())
        })
        .unwrap_or(false)
}

fn resolve_msg_name(manifest: &Value, ext_path: &Path, name: &str) -> String {
    let Some(key) = name
        .strip_prefix("__MSG_")
        .and_then(|s| s.strip_suffix("__"))
    else {
        return name.to_string();
    };
    let mut locales: Vec<String> = Vec::new();
    if let Some(d) = manifest.get("default_locale").and_then(|v| v.as_str()) {
        locales.push(d.to_string());
    }
    for loc in ["en", "en_US", "ar"] {
        if !locales.iter().any(|l| l == loc) {
            locales.push(loc.to_string());
        }
    }
    for loc in locales {
        let path = ext_path.join("_locales").join(&loc).join("messages.json");
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if let Some(msg) = v
                    .get(key)
                    .and_then(|m| m.get("message"))
                    .and_then(|m| m.as_str())
                    .filter(|s| !s.is_empty())
                {
                    return msg.to_string();
                }
            }
        }
    }
    name.to_string()
}

fn manifest_popup(manifest: &Value) -> String {
    manifest
        .get("action")
        .and_then(|a| a.get("default_popup"))
        .and_then(|p| p.as_str())
        .or_else(|| {
            manifest
                .get("browser_action")
                .and_then(|a| a.get("default_popup"))
                .and_then(|p| p.as_str())
        })
        .unwrap_or_default()
        .to_string()
}

fn manifest_icon(manifest: &Value, ext_path: &Path) -> String {
    let Some(icons) = manifest.get("icons") else {
        return String::new();
    };
    for size in ["48", "128", "32", "16"] {
        if let Some(rel) = icons.get(size).and_then(|v| v.as_str()) {
            let p = ext_path.join(rel);
            if p.is_file() {
                return p.to_string_lossy().into_owned();
            }
        }
    }
    String::new()
}

/// حالة فعالة: unpacked (location=4) معطلة فعليًا إن
/// وضع المطور مطفأ ولو state مفعّلة (سلوك Chromium
/// المقاس بمجس الزرع)، فلا تعرض الصفحة مفعّلة كذبًا.
fn entry_enabled_dev(entry: &Value, dev_mode: bool) -> bool {
    if entry.get("location").and_then(|l| l.as_u64()) == Some(4) && !dev_mode {
        return false;
    }
    if entry.get("state").and_then(|s| s.as_u64()) == Some(0) {
        return false;
    }
    // disable_reasons غير فارغة (مصفوفة أو رقم) تعني
    // تعطيلًا فعليًا ولو غاب state.
    match entry.get("disable_reasons") {
        Some(Value::Array(a)) if !a.is_empty() => false,
        Some(Value::Number(n)) if n.as_u64().unwrap_or(0) != 0 => false,
        _ => true,
    }
}

/// أحدث مجلد إصدار داخل Default/Extensions/<id> بترتيب
/// رقمي لمقاطع الإصدار لا معجمي وحده (10 بعد 9).
fn newest_version_dir(id_dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(Vec<u64>, PathBuf)> = None;
    for entry in std::fs::read_dir(id_dir).ok()?.flatten() {
        let path = entry.path();
        if !path.is_dir() || !path.join("manifest.json").is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let ver = name.strip_suffix("_0").unwrap_or(&name);
        let key: Vec<u64> = ver
            .split('.')
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect();
        if best.as_ref().map(|(k, _)| key > *k).unwrap_or(true) {
            best = Some((key, path));
        }
    }
    best.map(|(_, p)| p)
}

/// PINPRRRR-02: دلالة حضور حقيقي واحدة معلنة:
/// manifest صالح قابل للتحميل فعلًا لا مدخل اسم.
/// الصلاحية: JSON كائن، manifest_version ‏2/3، اسم
/// غير فارغ، إصدار نصي آمن للمسار غير فارغ، ومفتاح
/// manifest إن حضر صالح ومعرّفه يطابق معرّف الشجرة
/// (مفتاح غير صالح/مخالف = ملفات إضافة أخرى أو
/// فاسدة لا حضور لهذا المعرّف). بلا مفتاح يبقى
/// حضورًا قابلًا للتسجيل unpacked كما PINP-04
/// (قرصي صالح يُبقى)، ولا يُدّعى أنه يُحمَّل داخليًا
/// location=1 بلا مفتاح. اكتمال الملفات المرجعية
/// (content/background/popup) خارج هذه الدلالة
/// معلنًا في وثيقة الإصلاح باقيًا.
fn valid_manifest_at(ext_dir: &Path, id: &str) -> Option<(ExtensionInfo, Value)> {
    let text = match read_classified(&ext_dir.join("manifest.json")) {
        ClassifiedRead::Present(bytes) => String::from_utf8(bytes).ok()?,
        _ => return None,
    };
    let value: Value = serde_json::from_str(&text).ok()?;
    if !value.is_object() {
        return None;
    }
    let version = value.get("version").and_then(|v| v.as_str())?;
    if version.is_empty()
        || version.contains("..")
        || !version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return None;
    }
    if let Some(key) = value.get("key") {
        if key.as_str().and_then(key_extension_id).as_deref() != Some(id) {
            return None;
        }
    }
    let info = parse_manifest(&text, &ext_dir.to_string_lossy()).ok()?;
    Some((info, value))
}

/// حضور شجرة `<base>/<id>` الصالح: manifest صالح في
/// مجلد إصدار مباشر (أحدث إصدار صالح أولًا) أو في
/// مجلد المعرّف نفسه. فارغ/ملف/رابط مكسور أو حلقة/
/// manifest فاسد أو مفقود = لا حضور، ولو وُجد مدخل
/// الاسم نفسه (PINPRRRR-02).
fn tree_valid_presence(id_dir: &Path, id: &str) -> Option<(PathBuf, ExtensionInfo, Value)> {
    let mut children: Vec<(Vec<u64>, PathBuf)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(id_dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let ver = name.strip_suffix("_0").unwrap_or(&name);
            let key: Vec<u64> = ver
                .split('.')
                .map(|part| part.parse::<u64>().unwrap_or(0))
                .collect();
            children.push((key, path));
        }
    }
    children.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    for (_, child) in children {
        if let Some((info, value)) = valid_manifest_at(&child, id) {
            return Some((child, info, value));
        }
    }
    valid_manifest_at(id_dir, id).map(|(info, value)| (id_dir.to_path_buf(), info, value))
}

/// إضافات سجل Chromium الأصلي وحده: مسجلة في
/// extensions.settings (مكونات location=5/10 مستبعدة؛
/// ليست إضافات مستخدم) زائد قرصية يتيمة في
/// Default/Extensions بلا تسجيل معلنة registered=false.
pub fn native_extensions(dir: &Path) -> Vec<UnifiedExtension> {
    let mut out: Vec<UnifiedExtension> = Vec::new();
    // EXTU-05/EXTURRRRR-03: شكل غير متوقع لا يُعرض
    // مسجلًا مخترعًا ولا مفعّلًا، لكن الوجود القرصي
    // نفسه حقيقة لا تحتاج السجل: بطاقة محظورة واحدة
    // بعدّها مع لافتة prefs-unreadable في الصفحة،
    // وسببها يعلن أن التسجيل غير مقروء لا أنه غائب
    // يقينًا (كان اليتيم الفاسد يختفي تمامًا تحت
    // Preferences فاسدة فلا بطاقة ولا عدّ).
    let prefs = read_prefs(dir);
    let secure_doc = read_secure_prefs(dir);
    let registry_unreadable = prefs.is_none() || secure_doc.is_none();
    let secure: HashSet<String> = secure_doc
        .as_ref()
        .and_then(|v| v.get("extensions"))
        .and_then(|e| e.get("settings"))
        .and_then(|settings| settings.as_object())
        .map(|settings| settings.keys().cloned().collect())
        .unwrap_or_default();
    let dev_mode = prefs
        .as_ref()
        .and_then(|p| p.get("extensions"))
        .and_then(|e| e.get("ui"))
        .and_then(|u| u.get("developer_mode"))
        .and_then(|d| d.as_bool())
        .unwrap_or(false);
    // PINPRRRR-03 حدّ السطح العكسي: البطاقة من إدخال
    // السجل الحاسم نفسه (Secure يدهس Preferences كما
    // pin_eligibility) لا Preferences وحده؛ كان
    // Preferences مكوّنًا وSecure مؤهلًا سطحه مثبّت في
    // مجموعة الطرفين بلا بطاقة/تبويب/puzzle/شريط
    // يعرضه، وSecure وحده مسجلًا بلا بطاقة أصلًا.
    // تعارض Secure مكوّن يخفي بطاقة Preferences
    // المؤهلة كذلك: مكوّن حاسم لا إضافة مستخدم.
    let mut merged_settings = serde_json::Map::new();
    for doc in [&prefs, &secure_doc] {
        if let Some(settings) = doc
            .as_ref()
            .and_then(|p| p.get("extensions"))
            .and_then(|e| e.get("settings"))
            .and_then(|s| s.as_object())
        {
            for (id, entry) in settings {
                merged_settings.insert(id.clone(), entry.clone());
            }
        }
    }
    {
        let settings = &merged_settings;
        for (id, entry) in settings {
            if !is_chromium_extension_id(id) || is_builtin_component_id(id) {
                continue;
            }
            // CORE-EXT-IMMEDIATE-ACTIONS: إزالة فورية
            // ناجحة في هذه الجلسة تخفي البطاقة ولو لم
            // يلتزم Chromium حذف الإدخال في ملف
            // Preferences بعد (التزام التفضيل متأخر
            // مقاسًا؛ خدمة الإضافات نفسها حذفتها).
            if immediate_state(dir, id) == Some(ImmediateState::Removed) {
                continue;
            }
            // شاهد قبر إزالة Chromium: بعد إزالة فورية
            // يبقى إدخال `{}` فارغ في settings (مقاس)؛
            // لا بطاقة/سطح له بعد إعادة التشغيل.
            if entry.as_object().is_some_and(|o| o.is_empty()) {
                continue;
            }
            let location = entry.get("location").and_then(|l| l.as_u64());
            // 5 COMPONENT و10 EXTERNAL_COMPONENT: مكونات
            // Chromium (PDF/Gemini) لا إضافات مستخدم.
            if matches!(location, Some(5) | Some(10)) {
                continue;
            }
            let raw_path = entry
                .get("path")
                .and_then(|p| p.as_str())
                .unwrap_or_default();
            let ext_path = if Path::new(raw_path).is_absolute() {
                PathBuf::from(raw_path)
            } else if raw_path.is_empty() {
                newest_version_dir(&dir.join("Default").join("Extensions").join(id))
                    .unwrap_or_else(|| dir.join("Default").join("Extensions").join(id))
            } else {
                dir.join("Default").join("Extensions").join(raw_path)
            };
            // manifest مضمّن في السجل هو حقيقة Chromium؛
            // غيابه يُقرأ من القرص.
            let manifest = entry.get("manifest").cloned().unwrap_or_else(|| {
                std::fs::read_to_string(ext_path.join("manifest.json"))
                    .ok()
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    .unwrap_or(Value::Null)
            });
            let info = serde_json::to_string(&manifest)
                .ok()
                .and_then(|t| parse_manifest(&t, &ext_path.to_string_lossy()).ok());
            let (name, version, mv, desc, perms, hosts, has_bg) = match &info {
                Some(i) => (
                    resolve_msg_name(&manifest, &ext_path, &i.name),
                    i.version.clone(),
                    i.manifest_version,
                    resolve_msg_name(&manifest, &ext_path, &i.description),
                    i.permissions.clone(),
                    i.host_permissions.clone(),
                    i.has_background,
                ),
                None => (
                    resolve_msg_name(
                        &manifest,
                        &ext_path,
                        manifest.get("name").and_then(|n| n.as_str()).unwrap_or(id),
                    ),
                    manifest
                        .get("version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("0")
                        .to_string(),
                    manifest
                        .get("manifest_version")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0),
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                    manifest.get("background").is_some(),
                ),
            };
            out.push(UnifiedExtension {
                id: id.clone(),
                name,
                version,
                manifest_version: mv,
                description: desc,
                permissions: perms,
                host_permissions: hosts,
                // حالة فورية ناجحة في الجلسة تغلب ملفًا
                // لم يلتزم بعد؛ غيرها حالة السجل كما هي.
                enabled: match immediate_state(dir, id) {
                    Some(ImmediateState::Enabled) => true,
                    Some(ImmediateState::Disabled) => false,
                    _ => entry_enabled_dev(entry, dev_mode),
                },
                source: ExtSource::Native,
                location,
                from_webstore: entry
                    .get("from_webstore")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                path: ext_path.to_string_lossy().into_owned(),
                popup: manifest_popup(&manifest),
                icon_path: manifest_icon(&manifest, &ext_path),
                has_background: has_bg,
                registered: true,
                migration: MigrationStatus::Native,
                pending: None,
                manual_line: None,
            });
        }
    }
    // قرصية يتيمة: مجلد بلا إدخال سجل؛ تُعرض معلنة ولا
    // تُحقن ولا تُدّعى مثبتة. ما يملكه Secure
    // Preferences أو مكوّن location=5/10 مسجل في
    // سجله فلا بطاقة يتيم ثانية له (EXTURR-01).
    // تحت سجل غير مقروء (EXTURRRRR-03) يبقى الوجود
    // القرصي بطاقة محظورة بسبب يعلن تعذر قراءة
    // التسجيل، والحجز بالوجود نفسه كما كان.
    let components = raw_component_ids(dir);
    let base = dir.join("Default").join("Extensions");
    if let Ok(rd) = std::fs::read_dir(&base) {
        for entry in rd.flatten() {
            let id = entry.file_name().to_string_lossy().into_owned();
            if !is_chromium_extension_id(&id)
                || is_builtin_component_id(&id)
                || secure.contains(&id)
                || components.contains(&id)
                || out.iter().any(|e| e.id == id)
                // مزالة فوريًا في الجلسة: مجلدها الباقي
                // لحظةً قبل حذف Chromium لا بطاقة يتيم.
                || immediate_state(dir, &id) == Some(ImmediateState::Removed)
            {
                continue;
            }
            // EXTURRRR-01: أي وجود قرصي بمعرّف صالح تحت
            // Default/Extensions يحجز معرّفه وله بطاقة
            // محظورة واحدة ولو غير قابل للتصنيف
            // (manifest فاسد JSON/مفقود، أو مسار إصداره
            // ملف، أو مجلد معرّفه نفسه ملف)؛ كان يتخطاه
            // التصنيف فلا بطاقة ولا حجز، فيُثبَّت CRX
            // بمفتاحه فوقه معلنًا نجاحًا بوعد ترحيل
            // محظور destination-exists-different/
            // copy-failed في المعاينة. الاسم المعرّف
            // نفسه بلا اختراع، والإصدار من اسم مجلد/
            // ملف الإصدار إن عُرف.
            let (ver_dir, dir_version) = match newest_version_dir(&entry.path()) {
                Some(ver_dir) => {
                    let version = ver_dir
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .map(|n| n.strip_suffix("_0").unwrap_or(&n).to_string())
                        .unwrap_or_else(|| "0".into());
                    (ver_dir, version)
                }
                None => {
                    // أحدث طفل باسم إصدار (مجلدًا كان أو
                    // ملفًا) ممثلًا للوجود؛ غيابه فمسار
                    // المعرّف نفسه (ملف/فارغ/رابط مكسور).
                    let mut best: Option<(Vec<u64>, PathBuf, String)> = None;
                    if let Ok(children) = std::fs::read_dir(entry.path()) {
                        for child in children.flatten() {
                            let name = child.file_name().to_string_lossy().into_owned();
                            let ver = name.strip_suffix("_0").unwrap_or(&name);
                            let parts: Vec<&str> = ver.split('.').collect();
                            if parts.iter().any(|p| p.parse::<u64>().is_err()) {
                                continue;
                            }
                            let key: Vec<u64> =
                                parts.iter().map(|p| p.parse().unwrap_or(0)).collect();
                            if best.as_ref().map(|(k, _, _)| key > *k).unwrap_or(true) {
                                best = Some((key, child.path(), ver.to_string()));
                            }
                        }
                    }
                    match best {
                        Some((_, path, version)) => (path, version),
                        None => (entry.path(), "0".to_string()),
                    }
                }
            };
            let text = std::fs::read_to_string(ver_dir.join("manifest.json")).unwrap_or_default();
            let manifest = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
            let info = parse_manifest(&text, &ver_dir.to_string_lossy()).ok();
            out.push(UnifiedExtension {
                name: resolve_msg_name(
                    &manifest,
                    &ver_dir,
                    info.as_ref().map(|i| i.name.as_str()).unwrap_or(&id),
                ),
                version: info
                    .as_ref()
                    .map(|i| i.version.clone())
                    .unwrap_or(dir_version),
                manifest_version: info.as_ref().map(|i| i.manifest_version).unwrap_or(0),
                description: info
                    .as_ref()
                    .map(|i| i.description.clone())
                    .unwrap_or_default(),
                permissions: info
                    .as_ref()
                    .map(|i| i.permissions.clone())
                    .unwrap_or_default(),
                host_permissions: info
                    .as_ref()
                    .map(|i| i.host_permissions.clone())
                    .unwrap_or_default(),
                enabled: false,
                source: ExtSource::Native,
                location: None,
                from_webstore: false,
                path: ver_dir.to_string_lossy().into_owned(),
                popup: manifest_popup(&manifest),
                icon_path: manifest_icon(&manifest, &ver_dir),
                has_background: manifest.get("background").is_some(),
                registered: false,
                migration: MigrationStatus::Blocked(if registry_unreadable {
                    "disk-orphan-prefs-unreadable"
                } else {
                    "disk-orphan-not-registered"
                }),
                pending: None,
                manual_line: None,
                id,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    out
}

/// فك base64 قياسي (مفتاح manifest) بلا اعتماد جديد.
fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut vals = Vec::new();
    for c in s.chars().filter(|c| !c.is_whitespace()) {
        let v = match c {
            'A'..='Z' => c as u32 - 'A' as u32,
            'a'..='z' => c as u32 - 'a' as u32 + 26,
            '0'..='9' => c as u32 - '0' as u32 + 52,
            '+' => 62,
            '/' => 63,
            '=' => break,
            _ => return None,
        };
        vals.push(v);
    }
    let mut out = Vec::new();
    for chunk in vals.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let mut acc = 0u32;
        for (i, v) in chunk.iter().enumerate() {
            acc |= v << (18 - 6 * i);
        }
        out.push((acc >> 16) as u8);
        if chunk.len() > 2 {
            out.push((acc >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(acc as u8);
        }
    }
    Some(out)
}

/// معرّف إضافة بمفتاح manifest كما Chromium: SHA-256
/// للمفتاح العام المفكوك، أول 16 بايت حروف a-p.
pub fn key_extension_id(key_b64: &str) -> Option<String> {
    let der = base64_decode(key_b64)?;
    if der.is_empty() {
        return None;
    }
    let digest = Sha256::digest(&der);
    Some(
        digest[..16]
            .iter()
            .flat_map(|b| [b'a' + (b >> 4), b'a' + (b & 0xf)])
            .map(|c| c as char)
            .collect(),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ManualKind {
    Unpacked,
    InternalCopy,
    RegisterDisk,
}

#[derive(Debug, Clone)]
struct ManualPlan {
    /// مقطع سطر extensions.txt ببايتاته ونهايته
    /// الأصلية ورقمه (EXTU-04/EXTUR-05/EXTURR-04:
    /// إعادة الكتابة تحفظ غير المستهدف حرفيًا ولو
    /// غير UTF-8، لا serialize ولا محو).
    raw_segment: Vec<u8>,
    line_index: usize,
    raw_path: String,
    info: Option<ExtensionInfo>,
    native_id: String,
    kind: ManualKind,
    dest_rel: String,
    status: MigrationStatus,
}

fn canonical_string(path: &Path) -> String {
    if let Ok(p) = std::fs::canonicalize(path) {
        return p.to_string_lossy().into_owned();
    }
    // مسار غير موجود (إصدار أقدم مفقود مثلًا): حلّ
    // أطول سلف موجود ثم أعد إلحاق الباقي، فلا يفلت
    // من مطابقة Default/Extensions لمجرد غياب الورقة
    // أو رابط رمزي في سلفه (EXTURR-02/07).
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = path;
    loop {
        match cur.parent() {
            Some(parent) => {
                if let Some(name) = cur.file_name() {
                    suffix.push(name.to_os_string());
                }
                if let Ok(base) = std::fs::canonicalize(parent) {
                    let mut out = base;
                    for part in suffix.iter().rev() {
                        out.push(part);
                    }
                    return out.to_string_lossy().into_owned();
                }
                cur = parent;
            }
            None => return path.to_string_lossy().into_owned(),
        }
    }
}

/// معرّف وجهة RegisterDisk لمسار داخل
/// `Default/Extensions/<id>/...` في هذا البروفايل
/// نفسه، ولو manifestه مفقود/غير صالح: المعاينة
/// تفرض معرّف الوجهة، ففحص التثبيت واليتيم يحكمان
/// به أيضًا (EXTURR-02/07).
fn register_disk_id(dir: &Path, path: &str) -> Option<String> {
    let canon = canonical_string(Path::new(path));
    let default_ext = canonical_string(&dir.join("Default").join("Extensions"));
    let rest = canon.strip_prefix(&format!("{default_ext}/"))?;
    let dest_id = rest.split('/').next()?;
    is_chromium_extension_id(dest_id).then(|| dest_id.to_string())
}

/// أي وجود قرصي (مجلد/ملف/رابط ولو مكسورًا) بمعرّف
/// صالح تحت `Default/Extensions` يحجز معرّفه
/// (EXTURRRR-01) ولو تعذّر تصنيفه أو قراءة السجل؛
/// المعاينة تحكم بوجود الوجهة نفسها حظرًا، فالتثبيت
/// والتحميل يحكمان بها أيضًا لا ببطاقة مصنفة وحدها.
fn disk_id_present(dir: &Path, id: &str) -> bool {
    is_chromium_extension_id(id)
        && std::fs::symlink_metadata(dir.join("Default").join("Extensions").join(id)).is_ok()
}

/// هل جذر ترحيل CRX الداخلي محظور بنيويًا:
/// `Default` أو `Default/Extensions` نفسه موجود وليس
/// مجلدًا (ملف أو رابط لملف أو رابط مكسور)، فنسخ
/// InternalCopy إلى `Extensions/<id>/<version>_0`
/// مستحيل أبدًا ما بقي (EXTURRRRR-01: كان فحص
/// الوجهة ينظر أبها المباشر وحده، فCRX موقّع A
/// بمفتاح B يُثبَّت بمعاينة Ready ويُحقن وترحيله
/// copy-failed أبدًا). الغياب سليم: يُنشأ عند
/// الترحيل. رابط لمجلد سليم. unpacked location=4
/// لا ينسخ إلى الجذر فلا يحجبه هذا الحكم.
pub fn extensions_root_blocked(dir: &Path) -> bool {
    let default = dir.join("Default");
    let extensions = default.join("Extensions");
    [&default, &extensions]
        .iter()
        .any(|p| std::fs::symlink_metadata(p).is_ok() && !p.is_dir())
}

/// هل مسار يدوي سيُصنَّف InternalCopy (تخطيط CRX
/// داخل `profile/extensions/<id>/<version>` نفسه)
/// فيحتاج نسخًا إلى جذر Extensions عند الترحيل؟
/// تثبيته من مسار install العام عند جذر محظور
/// التفاف على رفض CRX (EXTURRRRR-01). الحكم على
/// المسار والجذر القانونيين بمقاطع كاملة لا بصياغة
/// خام ولا ببادئة نصية (EXTURRRRRR-01: شرطة أخيرة
/// أو مقطع `.` أو رابط وسيط كان يفلت من الرفض ثم
/// يُخزَّن قانونيًا فمعاينته وإقلاعه copy-failed).
pub fn manual_is_internal_copy(dir: &Path, path: &str) -> bool {
    layout_extension_id(path).is_some()
        && Path::new(&canonical_string(Path::new(path)))
            .starts_with(Path::new(&canonical_string(&dir.join("extensions"))))
}

/// معرّف تخطيط CRX المفكوك `extensions/<id>/<version>`
/// من مسار يدوي، بلا مفتاح manifest. يُطبَّع المسار
/// قانونيًا أولًا (حلّ روابط وسيطة و`.` و`..` وشرطة
/// أخيرة) فلا تختلف صياغة مكافئة عن الصريحة في
/// التثبيت والمعاينة والتحميل والإقلاع
/// (EXTURRRRRR-01).
fn layout_extension_id(path: &str) -> Option<String> {
    let canon = canonical_string(Path::new(path));
    let parts: Vec<&str> = canon
        .split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    if parts.len() >= 3 {
        let (id, parent) = (parts[parts.len() - 2], parts[parts.len() - 3]);
        if parent == "extensions" && is_chromium_extension_id(id) {
            return Some(id.to_string());
        }
    }
    None
}

/// معرّفات مكوّنات Chromium في settings الخام
/// (location=5/10) المستبعدة من العرض؛ ترحيل يدوي
/// بنفس المعرّف كان يدهس إدخالها (EXTU-03).
fn raw_component_ids(dir: &Path) -> HashSet<String> {
    // PINPRRRR-03: مكوّن بإدخاله الحاسم (Secure يدهس
    // Preferences كما الأهلية والبطاقة)؛ تعارض عكسي
    // Preferences مكوّن وSecure مؤهل ليس مكوّنًا.
    let mut merged = serde_json::Map::new();
    for doc in [read_prefs(dir), read_secure_prefs(dir)] {
        if let Some(settings) = doc
            .as_ref()
            .and_then(|p| p.get("extensions"))
            .and_then(|e| e.get("settings"))
            .and_then(|settings| settings.as_object())
        {
            for (id, entry) in settings {
                merged.insert(id.clone(), entry.clone());
            }
        }
    }
    merged
        .iter()
        .filter(|(_, entry)| {
            matches!(
                entry.get("location").and_then(|l| l.as_u64()),
                Some(5) | Some(10)
            )
        })
        .map(|(id, _)| id.clone())
        .collect()
}

/// معرّفات مفاتيح manifest الإدخالات المسجلة في
/// settings الخام للسجلين Preferences وSecure
/// Preferences (مضمّنة في السجل أو على القرص في
/// مسارها المحلول)، مع معرّف تسجيلها ومسارها
/// القانوني. EXTUR-03: أصلية مسجلة بمعرّف A
/// وmanifestها بمفتاح معرّفه B كانت عمياء أمام
/// يدوي بمفتاح B (معاينة Ready وتحميل وتثبيت)،
/// فمعرّف المفتاح الأصلي جزء من التصادم كمعرّف
/// التسجيل نفسه.
fn native_manifest_key_entries(dir: &Path) -> Vec<(String, String, String)> {
    // EXTURR-01: إدخال Secure Preferences المسجل A
    // بمفتاح manifest معرّفه B كان أعمى لأن القراءة
    // Preferences وحدها؛ مفاتيح السجلين معًا في
    // التصادم معاينةً وتحميلًا وتثبيتًا.
    let mut out: Vec<(String, String, String)> = Vec::new();
    for prefs in [read_prefs(dir), read_secure_prefs(dir)]
        .into_iter()
        .flatten()
    {
        let Some(settings) = prefs
            .get("extensions")
            .and_then(|e| e.get("settings"))
            .and_then(|s| s.as_object())
        else {
            continue;
        };
        for (id, entry) in settings {
            if !is_chromium_extension_id(id) {
                continue;
            }
            let raw_path = entry
                .get("path")
                .and_then(|p| p.as_str())
                .unwrap_or_default();
            let ext_path = if Path::new(raw_path).is_absolute() {
                PathBuf::from(raw_path)
            } else if raw_path.is_empty() {
                newest_version_dir(&dir.join("Default").join("Extensions").join(id))
                    .unwrap_or_else(|| dir.join("Default").join("Extensions").join(id))
            } else {
                dir.join("Default").join("Extensions").join(raw_path)
            };
            let canon = canonical_string(&ext_path);
            let mut key_ids: Vec<String> = Vec::new();
            if let Some(kid) = entry
                .get("manifest")
                .and_then(|m| m.get("key"))
                .and_then(|k| k.as_str())
                .and_then(key_extension_id)
            {
                key_ids.push(kid);
            }
            if let Some(kid) = std::fs::read_to_string(ext_path.join("manifest.json"))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .and_then(|m| {
                    m.get("key")
                        .and_then(|k| k.as_str())
                        .and_then(key_extension_id)
                })
            {
                if !key_ids.contains(&kid) {
                    key_ids.push(kid);
                }
            }
            for kid in key_ids {
                let item = (kid, id.clone(), canon.clone());
                if !out.contains(&item) {
                    out.push(item);
                }
            }
        }
    }
    out
}

/// هل في مصدر نسخ CRX رابط رمزي سيفشل النسخ عنده؟
/// المعاينة تحكم copy-failed قبل الإقلاع (EXTU-06)
/// بدل Ready كاذبة. مسح محدود العدد.
fn source_has_symlink(root: &Path) -> bool {
    let mut stack = vec![root.to_path_buf()];
    let mut visited = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return true;
        };
        for entry in rd.flatten() {
            visited += 1;
            if visited > 10_000 {
                return false;
            }
            match entry.file_type() {
                Ok(ty) if ty.is_symlink() => return true,
                Ok(ty) if ty.is_dir() => stack.push(entry.path()),
                Ok(_) => {}
                Err(_) => return true,
            }
        }
    }
    false
}

/// مقاطع ملف أسطر خام ببايتاتها: كل مقطع محتوى سطر
/// مع نهايته الأصلية حرفيًا (`\r\n` أو `\n` أو لا
/// نهاية لآخر سطر). إعادة الكتابة تحفظ بايتات غير
/// المستهدف كما هي (EXTUR-05: كان CRLF يُطبَّع LF
/// ويُضاف سطر أخير؛ EXTURR-04: سطر غير UTF-8 كان
/// يجعل الملف كله يُقرأ فارغًا فيمحو upsert/الطابور
/// كل الأسطر). ملف فارغ/مفقود = لا مقاطع، ونهاية
/// ختامية لا تصنع مقطعًا فارغًا زائدًا.
fn split_raw_segments(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'\n' {
            out.push(bytes[start..=i].to_vec());
            start = i + 1;
        }
    }
    if start < bytes.len() {
        out.push(bytes[start..].to_vec());
    }
    out
}

fn read_raw_segments(path: &Path) -> Vec<Vec<u8>> {
    split_raw_segments(&std::fs::read(path).unwrap_or_default())
}

fn segment_content(segment: &[u8]) -> &[u8] {
    segment
        .strip_suffix(b"\r\n")
        .or_else(|| segment.strip_suffix(b"\n"))
        .unwrap_or(segment)
}

fn segment_terminator(segment: &[u8]) -> &[u8] {
    if segment.ends_with(b"\r\n") {
        b"\r\n"
    } else if segment.ends_with(b"\n") {
        b"\n"
    } else {
        b""
    }
}

/// نهاية سطر الملف الغالبة لسطر جديد يُلحق
/// (EXTURRR-02: كان أي CRLF وحيد يغلب أغلبية LF).
/// القاعدة: تُعدّ نهايات المقاطع المنتهية فعلًا؛
/// CRLF إن كان عددها أكبر من LF الصرف أو مساويًا
/// له مع حضور CRLF (تعادل يبقي CRLF كما كان)،
/// وLF عند أغلبية LF أو غياب أي نهاية. مقطع أخير
/// غير منتهٍ لا يُعدّ.
fn dominant_terminator(segments: &[Vec<u8>]) -> &'static [u8] {
    let crlf = segments.iter().filter(|s| s.ends_with(b"\r\n")).count();
    let lf = segments
        .iter()
        .filter(|s| s.ends_with(b"\n") && !s.ends_with(b"\r\n"))
        .count();
    if crlf > 0 && crlf >= lf {
        b"\r\n"
    } else {
        b"\n"
    }
}

fn write_raw_segments(path: &Path, segments: &[Vec<u8>]) -> std::io::Result<()> {
    write_atomic_bytes(path, &segments.concat())
}

/// أسطر extensions.txt الصالحة UTF-8 بمحتواها (بلا
/// نهاياتها)؛ سطر غير UTF-8 لا يُفسَّر ولا يُمحى —
/// يبقى ببايتاته عند أي إعادة كتابة (EXTURR-04).
pub fn manual_raw_lines(dir: &Path) -> Vec<String> {
    read_raw_segments(&dir.join("extensions.txt"))
        .iter()
        .filter_map(|s| std::str::from_utf8(segment_content(s)).ok())
        .map(|s| s.to_string())
        .collect()
}

fn manual_raw_segments(dir: &Path) -> Vec<Vec<u8>> {
    read_raw_segments(&dir.join("extensions.txt"))
}

/// تصنيف كل إدخال يدوي بلا أي كتابة (معاينة الصفحة
/// وتطبيق الإقلاع يشتركان الحكم نفسه فلا يختلف الوعد
/// عن التنفيذ، EXTU-06).
fn manual_plans(dir: &Path, native: &[UnifiedExtension]) -> Vec<ManualPlan> {
    let secure = secure_owned_ids(dir);
    let components = raw_component_ids(dir);
    // EXTUR-03: مفاتيح manifest الأصلية المسجلة.
    let native_keys = native_manifest_key_entries(dir);
    let prefs_bad = ext_prefs_unreadable(dir);
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut plans = Vec::new();
    for (line_index, raw_segment) in manual_raw_segments(dir).into_iter().enumerate() {
        // سطر غير UTF-8 مشوّه معلن يبقى ببايتاته
        // حرفيًا، ولا يعمي بقية الأسطر (EXTURR-04).
        let parsed = std::str::from_utf8(segment_content(&raw_segment))
            .ok()
            .and_then(|raw_line| {
                let fields: Vec<&str> = raw_line.split('\t').collect();
                match fields.len() {
                    2 => Some((fields[0].to_string(), fields[1] == "1", String::new())),
                    3 => Some((
                        fields[0].to_string(),
                        fields[1] == "1",
                        fields[2].to_string(),
                    )),
                    _ => None,
                }
            });
        let Some((path, enabled, hash)) = parsed else {
            // سطر مشوّه: بطاقة محظورة معلنة ويبقى حرفيًا
            // عند أي إعادة كتابة (EXTU-04)، لا سقوط صامت.
            plans.push(ManualPlan {
                raw_segment,
                line_index,
                raw_path: String::new(),
                info: None,
                native_id: String::new(),
                kind: ManualKind::Unpacked,
                dest_rel: String::new(),
                status: MigrationStatus::Blocked("manual-line-invalid"),
            });
            continue;
        };
        // وجهة RegisterDisk تُعرف من المسار قبل قراءة
        // manifest: يتيم قرصي له يدوي بنفس الوجهة
        // بطاقة واحدة ولو مفتاحه غير صالح أو نسخته غير
        // مدعومة أو إصداره الأقدم مفقود (EXTURR-07:
        // كان يسقط قبل التصنيف فبطاقتان وعدّ مزدوج).
        let canon = canonical_string(Path::new(&path));
        let default_ext = canonical_string(&dir.join("Default").join("Extensions"));
        let register_dest = canon
            .strip_prefix(&format!("{default_ext}/"))
            .map(|rest| rest.to_string());
        let mut plan = ManualPlan {
            raw_segment,
            line_index,
            raw_path: path.clone(),
            info: None,
            native_id: register_dest
                .as_deref()
                .and_then(|rest| rest.split('/').next())
                .filter(|id| is_chromium_extension_id(id))
                .unwrap_or_default()
                .to_string(),
            kind: if register_dest.is_some() {
                ManualKind::RegisterDisk
            } else {
                ManualKind::Unpacked
            },
            dest_rel: register_dest.clone().unwrap_or_default(),
            status: MigrationStatus::Blocked("path-missing"),
        };
        // خطة RegisterDisk غير قابلة للتصنيف تملك
        // معرّف وجهتها، فثانٍ بنفس المعرّف مكرر محظور
        // لا Ready فوق محظور باقٍ.
        let claim_register_disk = |seen: &mut HashSet<String>, plan: &ManualPlan| {
            if plan.kind == ManualKind::RegisterDisk && !plan.native_id.is_empty() {
                seen.insert(plan.native_id.clone());
            }
        };
        let manifest_path = Path::new(&path).join("manifest.json");
        let Ok(manifest_text) = std::fs::read_to_string(&manifest_path) else {
            claim_register_disk(&mut seen_ids, &plan);
            plans.push(plan);
            continue;
        };
        let mut info = match parse_manifest(&manifest_text, &path) {
            Ok(i) => i,
            Err(ExtensionError::UnsupportedManifestVersion(_)) => {
                plan.status = MigrationStatus::Blocked("unsupported-manifest-version");
                claim_register_disk(&mut seen_ids, &plan);
                plans.push(plan);
                continue;
            }
            Err(_) => {
                plan.status = MigrationStatus::Blocked("manifest-invalid");
                claim_register_disk(&mut seen_ids, &plan);
                plans.push(plan);
                continue;
            }
        };
        // معرّف حقيقي: مفتاح manifest أولًا، ثم تخطيط
        // CRX المفكوك profile/extensions/<id>/<version>،
        // ثم بصمة المسار unpacked كما Chromium.
        let manifest_value: Value = serde_json::from_str(&manifest_text).unwrap_or(Value::Null);
        // EXTURRRRRR-01: تخطيط قانوني لا خام، كما
        // حكم التثبيت تمامًا.
        let crx_layout = layout_extension_id(&path);
        let key_id = manifest_value
            .get("key")
            .and_then(|k| k.as_str())
            .and_then(key_extension_id);
        if manifest_value.get("key").is_some() && key_id.is_none() {
            plan.status = MigrationStatus::Blocked("manifest-key-invalid");
            if plan.kind == ManualKind::RegisterDisk && !plan.native_id.is_empty() {
                info.id = plan.native_id.clone();
            }
            plan.info = Some(info);
            claim_register_disk(&mut seen_ids, &plan);
            plans.push(plan);
            continue;
        }
        let mut native_id = key_id
            .clone()
            .or_else(|| crx_layout.clone())
            .unwrap_or_else(|| info.id.clone());
        info.id = native_id.clone();
        info.enabled = enabled && (hash.is_empty() || hash == info.manifest_hash);
        plan.native_id = native_id.clone();
        // نوع الترحيل ووجهته (RegisterDisk حُسم أعلى).
        if plan.kind == ManualKind::RegisterDisk {
            // dest_rel من المسار القانوني كما هي.
        } else if crx_layout.is_some()
            && Path::new(&canonical_string(Path::new(&path)))
                .starts_with(Path::new(&canonical_string(&dir.join("extensions"))))
        {
            plan.kind = ManualKind::InternalCopy;
            plan.dest_rel = format!("{}/{}_0", native_id, info.version);
        } else {
            plan.kind = ManualKind::Unpacked;
        }
        if plan.kind == ManualKind::RegisterDisk {
            if let Some(dest_id) = plan.dest_rel.split('/').next() {
                if is_chromium_extension_id(dest_id) {
                    native_id = dest_id.to_string();
                    plan.native_id = native_id.clone();
                    info.id = native_id.clone();
                }
            }
        }
        // أول إدخال بمعرّف فعّال يملكه؛ الثاني مكرر
        // محظور معلن يبقى في الملف (EXTU-06)، لا مخفي
        // ولا محذوف deduped بلا سبب معروض.
        let duplicate_manual = !seen_ids.insert(native_id.clone());
        // الداخلية (location=1) لا يحمّلها Chromium بلا
        // مفتاح manifest يطابق معرّف مجلدها (ثبت حيًا:
        // تسجيل بلا مفتاح يبقى في Preferences ولا يظهر
        // في المدير ولا يحقن)؛ فتُحظر معلنة وتبقى يدوية
        // content scripts مرة واحدة بدل تسجيل وهمي.
        let internal_key_block = if plan.kind == ManualKind::Unpacked {
            None
        } else if manifest_value.get("key").is_none() {
            Some("manifest-key-missing")
        } else if key_id.as_deref() != Some(native_id.as_str()) {
            Some("manifest-key-id-mismatch")
        } else {
            None
        };
        // EXTU-06/EXTURRRR-01: وجهة InternalCopy
        // موجودة مختلفة/جزئية (أو أبها ملف) سببها
        // destination-exists-different/copy-failed كما
        // المعاينة قبل أن يصير الوجود القرصي غير
        // المصنف بطاقة يتيم تصطدم باليدوي؛ الحظر واحد
        // وبسببه الأصلي لا id-collision مستبدلًا.
        // وجهة مطابقة manifest لا تحسم هنا: تصادم
        // اليتيم/الأصلية بعدها يحكم كما كان.
        // أصلية مسجلة/مفتاح أصلية مسجلة بنفس المعرّف
        // سببها id-collision كما كان، لا وجهة؛ الوجهة
        // تحسم أمام يتيم غير مسجل وحده.
        let internal_dest_block = if plan.kind != ManualKind::InternalCopy
            || native.iter().any(|e| e.id == native_id && e.registered)
            || native_keys.iter().any(|(kid, _, _)| *kid == native_id)
        {
            None
        } else {
            let dest = dir.join("Default").join("Extensions").join(&plan.dest_rel);
            if std::fs::symlink_metadata(&dest).is_ok() {
                let dest_hash = std::fs::read_to_string(dest.join("manifest.json"))
                    .map(|t| {
                        Sha256::digest(t.as_bytes())
                            .iter()
                            .map(|b| format!("{b:02x}"))
                            .collect::<String>()
                    })
                    .unwrap_or_default();
                if dest.is_dir() && dest_hash == info.manifest_hash {
                    None
                } else {
                    Some("destination-exists-different")
                }
            } else if extensions_root_blocked(dir)
                || dest
                    .parent()
                    .map(|p| p.exists() && !p.is_dir())
                    .unwrap_or(false)
                || source_has_symlink(Path::new(&path))
            {
                // EXTURRRRR-01: جذر Extensions نفسه
                // ملف/رابط لملف: copy-failed في
                // المعاينة كما الإقلاع، لا Ready أبدًا.
                Some("copy-failed")
            } else {
                None
            }
        };
        plan.status = if let Some(reason) = internal_key_block {
            MigrationStatus::Blocked(reason)
        } else if !info
            .version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            || info.version.contains("..")
            || info.version.is_empty()
        {
            MigrationStatus::Blocked("invalid-version")
        } else if is_builtin_component_id(&native_id) {
            MigrationStatus::Blocked("builtin-component")
        } else if !hash.is_empty() && hash != info.manifest_hash {
            // تغيّر manifest بعد الموافقة: لا ترحيل ولا
            // تفعيل حتى إعادة موافقة صريحة (S45-09).
            MigrationStatus::Blocked("manifest-changed-since-consent")
        } else if secure.contains(&native_id) {
            MigrationStatus::Blocked("secure-preferences-owns-entry")
        } else if components.contains(&native_id) {
            // EXTU-03: إدخال مكوّن location=5/10 بنفس
            // المعرّف موجود؛ لا دهس ولا حقن يدوي فوقه.
            MigrationStatus::Blocked("component-entry-exists")
        } else if duplicate_manual {
            MigrationStatus::Blocked("duplicate-manual-entry")
        } else if let Some(reason) = internal_dest_block {
            MigrationStatus::Blocked(reason)
        } else if let Some(existing) = native.iter().find(|e| e.id == native_id) {
            if existing.registered
                && (canonical_string(Path::new(&existing.path)) == canon
                    || plan.kind == ManualKind::RegisterDisk)
            {
                MigrationStatus::DuplicateNative
            } else if !existing.registered && plan.kind == ManualKind::RegisterDisk {
                MigrationStatus::Ready
            } else {
                MigrationStatus::Blocked("id-collision-native")
            }
        } else if let Some((_, _, native_canon)) =
            native_keys.iter().find(|(kid, _, _)| *kid == native_id)
        {
            // EXTUR-03: معرّف مفتاح أصلية مسجلة بمعرّف
            // تسجيل مختلف. نفس المسار مكرر تمثّله
            // الأصلية، وغيره تصادم محظور معلن.
            if *native_canon == canon {
                MigrationStatus::DuplicateNative
            } else {
                MigrationStatus::Blocked("id-collision-native")
            }
        } else if plan.kind == ManualKind::InternalCopy {
            let dest = dir.join("Default").join("Extensions").join(&plan.dest_rel);
            // EXTU-06: وجهة جزئية موجودة بلا manifest
            // (أو ملف مكان مجلد) معاينتها محظورة كما
            // حكم الإقلاع، لا Ready ثم copy-failed.
            if std::fs::symlink_metadata(&dest).is_ok() {
                let dest_hash = std::fs::read_to_string(dest.join("manifest.json"))
                    .map(|t| {
                        Sha256::digest(t.as_bytes())
                            .iter()
                            .map(|b| format!("{b:02x}"))
                            .collect::<String>()
                    })
                    .unwrap_or_default();
                if dest.is_dir() && dest_hash == info.manifest_hash {
                    MigrationStatus::Ready
                } else {
                    MigrationStatus::Blocked("destination-exists-different")
                }
            } else if extensions_root_blocked(dir)
                || dest
                    .parent()
                    .map(|p| p.exists() && !p.is_dir())
                    .unwrap_or(false)
                || source_has_symlink(Path::new(&path))
            {
                MigrationStatus::Blocked("copy-failed")
            } else {
                MigrationStatus::Ready
            }
        } else {
            MigrationStatus::Ready
        };
        // EXTU-05/06: شكل Preferences/Secure غير متوقع
        // يعني الإقلاع لن يكتب؛ معاينة Ready كذب.
        if prefs_bad && plan.status == MigrationStatus::Ready {
            plan.status = MigrationStatus::Blocked("prefs-unreadable");
        }
        plan.info = Some(info);
        plans.push(plan);
    }
    plans
}

/// السجل الموحد كما تعرضه الأسطح: أصلية أولًا بحالتها،
/// ثم يدوية لم تُرحَّل بحالة ترحيلها ومع شارة الفعل
/// المطابَق. مكرر أصلية بنفس المسار تمثّله الأصلية
/// وحدها؛ محظور تصادم مفتاح (EXTU-01) ومكرر يدوي ثانٍ
/// (EXTU-06) بطاقتاهما ظاهرتان بسبب الحظر، ويتيم
/// قرصي له يدوي بنفس المعرّف بأي مسار يُعرض ببطاقة
/// اليدوي وحدها (جاهزًا «ستُرحَّل» أو محظورًا بسببه،
/// EXTUR-07/EXTURRR-01) لا بطاقتين وعدّين.
pub fn unified_extensions(dir: &Path) -> Vec<UnifiedExtension> {
    let mut out = native_extensions(dir);
    let pending = read_pending(dir);
    for e in out.iter_mut() {
        if let Some(p) = pending.iter().find(|p| p.id == e.id) {
            e.pending = Some(p.action.clone());
        }
    }
    let native_snapshot = out.clone();
    let plans = manual_plans(dir, &native_snapshot);
    // شجرة extensions/<id> يمثلها سطر يدوي مساره
    // داخلها ولو بطاقته بمعرّف مفتاح آخر (تخطيط B
    // بمفتاح C): لا بطاقة شجرة ثانية لها.
    let manual_tree_represented: HashSet<String> = plans
        .iter()
        .flat_map(|plan| {
            [
                (!plan.native_id.is_empty()).then_some(plan.native_id.clone()),
                plan.info.as_ref().map(|i| i.id.clone()),
                layout_extension_id(&plan.raw_path),
            ]
            .into_iter()
            .flatten()
        })
        .collect();
    // يتيم + يدوي بنفس المعرّف بأي مسار: بطاقة
    // اليدوي وحدها هي حكم الإقلاع، جاهزًا كان أو
    // محظورًا (EXTUR-07: RegisterDisk بلا مفتاح
    // manifest كانت بطاقتان وعدّ محظور مزدوج لإضافة
    // واحدة؛ EXTURRR-01: يدوي بمفتاح اليتيم بمسار
    // آخر — unpacked أو تخطيط CRX — وSecure بمفتاح
    // اليتيم مع يدوي به كانتا بطاقتين محظورتين بنفس
    // المعرّف وعدًّا مزدوجًا صفحةً وapps).
    let manual_ids: HashSet<&str> = plans
        .iter()
        .filter(|p| p.status != MigrationStatus::DuplicateNative)
        .flat_map(|p| {
            [
                (!p.native_id.is_empty()).then_some(p.native_id.as_str()),
                p.info.as_ref().map(|i| i.id.as_str()),
            ]
            .into_iter()
            .flatten()
        })
        .collect();
    out.retain(|e| e.registered || !manual_ids.contains(e.id.as_str()));
    for plan in plans {
        if plan.status == MigrationStatus::DuplicateNative {
            continue; // الأصلية تمثّله؛ لا بطاقة ثانية.
        }
        // PINPRRRR-03: يدوي يملكه Secure وله بطاقة
        // مسجلة مدمجة بنفس المعرّف: بطاقة واحدة مسجلة
        // هي الحقيقة، لا ثانية محظورة بعدّ مزدوج.
        // تصادم مفتاح id-collision يبقى بطاقتين معلنًا
        // كما EXTU-01 لأنه إدخال آخر فعلًا.
        if plan.status == MigrationStatus::Blocked("secure-preferences-owns-entry")
            && out.iter().any(|e| {
                e.registered
                    && (e.id == plan.native_id
                        || plan.info.as_ref().map(|i| i.id.as_str()) == Some(e.id.as_str()))
            })
        {
            continue;
        }
        let Some(info) = &plan.info else {
            // مسار مفقود/سطر مشوّه: بطاقة معلنة بلا
            // اختراع بيانات.
            out.push(UnifiedExtension {
                id: plan.native_id.clone(),
                name: if plan.raw_path.is_empty() {
                    "سطر يدوي غير مفهوم".to_string()
                } else {
                    Path::new(&plan.raw_path)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| plan.raw_path.clone())
                },
                version: "0".into(),
                manifest_version: 0,
                description: String::new(),
                permissions: Vec::new(),
                host_permissions: Vec::new(),
                enabled: false,
                source: ExtSource::ManualLegacy,
                location: None,
                from_webstore: false,
                path: plan.raw_path.clone(),
                popup: String::new(),
                icon_path: String::new(),
                has_background: false,
                registered: false,
                migration: plan.status.clone(),
                pending: None,
                manual_line: Some(plan.line_index),
            });
            continue;
        };
        // لا إخفاء عند تساوي المعرّف: محظور تصادم/مكرر
        // ثانٍ يجب أن يظهر بسببه (EXTU-01/06).
        let manifest_value: Value =
            std::fs::read_to_string(Path::new(&plan.raw_path).join("manifest.json"))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                .unwrap_or(Value::Null);
        // EXTURRRRR-02/EXTURRRRRR-02: `enabled` يطابق
        // حجز التحميل الفعلي نفسه
        // (manual_is_native_duplicate) لا الوجود
        // القرصي وحده: يدوي تخطيط B بمفتاح C فوق حجز
        // سجلّي لB بلا قرصي (Secure أو مكوّن
        // location=5 أو مفتاح أصلية مسجلة) كان يظهر
        // Ready مفعّلًا بمفتاح مشغّل وهو لا يُحقن قبل
        // إعادة التشغيل، وإن صدق ترحيل C بعدها.
        // يبقى Ready لأن الترحيل قائم، ويُعرض معطّلًا
        // حتى يصدق. بلا حجز تحميل المحظور اليدوي
        // يُحقن فعلًا فتفعيله صادق ويبقى.
        // RegisterDisk الجاهز وحده مستثنى: وجوده
        // القرصي وجهة ترحيله نفسه وسيُسجَّل مفعّلًا
        // كما سطره.
        let load_blocked =
            manual_is_native_duplicate(dir, &info.id, &plan.raw_path, &native_snapshot)
                && !(plan.status == MigrationStatus::Ready
                    && plan.kind == ManualKind::RegisterDisk);
        out.push(UnifiedExtension {
            id: info.id.clone(),
            name: resolve_msg_name(&manifest_value, Path::new(&plan.raw_path), &info.name),
            version: info.version.clone(),
            manifest_version: info.manifest_version,
            description: info.description.clone(),
            permissions: info.permissions.clone(),
            host_permissions: info.host_permissions.clone(),
            // محظور مستبعد من الحقن اليدوي لا يظهر مفعّلًا؛
            // ومنه كل حجز تحميل قرصيًا كان أو سجلّيًا
            // (EXTURRRR-01/EXTURRRRR-02/EXTURRRRRR-02)،
            // بخلاف copy-failed لرابط مصدر أو جذر
            // Extensions وحده بلا حجز فيُحقن content
            // scripts يدويًا كما بقيّة المحظور بلا يتيم.
            enabled: info.enabled
                && !load_blocked
                && !matches!(
                    plan.status,
                    MigrationStatus::Blocked(
                        "id-collision-native"
                            | "duplicate-manual-entry"
                            | "component-entry-exists"
                            | "secure-preferences-owns-entry"
                            | "builtin-component"
                            | "manifest-key-invalid"
                    )
                ),
            source: ExtSource::ManualLegacy,
            location: None,
            from_webstore: false,
            path: info.path.clone(),
            popup: manifest_popup(&manifest_value),
            icon_path: manifest_icon(&manifest_value, Path::new(&plan.raw_path)),
            has_background: info.has_background,
            registered: false,
            migration: plan.status.clone(),
            pending: None,
            manual_line: Some(plan.line_index),
        });
    }
    // PINPRRRR-02: صور شجرة extensions اليدوية بلا
    // سطر يدوي وبلا بطاقة (فارغ/ملف/رابط مكسور أو
    // حلقة/manifest فاسد/صالح بلا سطر) كانت إبقاء
    // legacy لها سجل إقلاع فقط بلا سطح مرئي. الآن
    // بطاقة موحدة واحدة معلنة لكل معرّف غير ممثَّل:
    // صالحها manual-tree-not-registered وفاسدها
    // manual-tree-invalid، معطّلة غير مسجلة لا تُعدّ
    // مثبتة ولا تُحقن. ممثَّل أصلًا (مسجل مدمج/يدوي
    // بسطر/يتيم قرصي) أو يملكه Secure/مكوّن حاسم لا
    // بطاقة ثانية له.
    {
        let secure = secure_owned_ids(dir);
        let components = raw_component_ids(dir);
        let base = dir.join("extensions");
        let mut entries: Vec<(String, PathBuf)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&base) {
            for entry in rd.flatten() {
                let id = entry.file_name().to_string_lossy().into_owned();
                if is_chromium_extension_id(&id) {
                    entries.push((id, entry.path()));
                }
            }
        }
        entries.sort();
        for (id, id_dir) in entries {
            if is_builtin_component_id(&id)
                || secure.contains(&id)
                || components.contains(&id)
                || manual_tree_represented.contains(&id)
                || out.iter().any(|e| e.id == id)
            {
                continue;
            }
            let valid = tree_valid_presence(&id_dir, &id);
            let (path, name, version, mv, desc, perms, hosts, popup, icon, has_bg, code) =
                match &valid {
                    Some((ver_dir, info, manifest)) => (
                        ver_dir.to_string_lossy().into_owned(),
                        resolve_msg_name(manifest, ver_dir, &info.name),
                        info.version.clone(),
                        info.manifest_version,
                        resolve_msg_name(manifest, ver_dir, &info.description),
                        info.permissions.clone(),
                        info.host_permissions.clone(),
                        manifest_popup(manifest),
                        manifest_icon(manifest, ver_dir),
                        info.has_background,
                        "manual-tree-not-registered",
                    ),
                    None => (
                        id_dir.to_string_lossy().into_owned(),
                        id.clone(),
                        "0".to_string(),
                        0,
                        String::new(),
                        Vec::new(),
                        Vec::new(),
                        String::new(),
                        String::new(),
                        false,
                        "manual-tree-invalid",
                    ),
                };
            out.push(UnifiedExtension {
                id,
                name,
                version,
                manifest_version: mv,
                description: desc,
                permissions: perms,
                host_permissions: hosts,
                enabled: false,
                source: ExtSource::Native,
                location: None,
                from_webstore: false,
                path,
                popup,
                icon_path: icon,
                has_background: has_bg,
                registered: false,
                migration: MigrationStatus::Blocked(code),
                pending: None,
                manual_line: None,
            });
        }
    }
    out
}

/// المعرّف الفعّال لإدخال يدوي بمساره: مفتاح manifest
/// الصالح أولًا (EXTU-01)، ثم تخطيط CRX المفكوك
/// `extensions/<id>/<version>`، ثم بصمة المسار.
/// `None` إن manifest مفقود/فاسد أو مفتاحه غير صالح
/// (لا حقن عندها: لا نستطيع إثبات عدم الازدواج).
pub fn manual_effective_id(path: &str) -> Option<String> {
    let text = std::fs::read_to_string(Path::new(path).join("manifest.json")).ok()?;
    let info = parse_manifest(&text, path).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    if let Some(key) = value.get("key") {
        return key.as_str().and_then(key_extension_id);
    }
    // EXTURRRRRR-01: تخطيط قانوني لا خام.
    if let Some(id) = layout_extension_id(path) {
        return Some(id);
    }
    Some(info.id)
}

/// هل هذا الإدخال اليدوي مكرر مع أصلية/مكوّن/Secure
/// فيُستبعد من التحميل والحقن فورًا حتى قبل ترحيل
/// الإقلاع؟ المعرّف الممرر قد يكون بصمة مسار قديمة؛
/// الحكم بمعرّف المفتاح الفعّال من manifest نفسه
/// (EXTU-01: كان false ببصمة المسار وtrue بالمفتاح).
pub fn manual_is_native_duplicate(
    dir: &Path,
    id: &str,
    path: &str,
    native: &[UnifiedExtension],
) -> bool {
    let canon = canonical_string(Path::new(path));
    let default_ext = canonical_string(&dir.join("Default").join("Extensions"));
    if canon.starts_with(&format!("{default_ext}/")) {
        return true; // ملفات Chromium الأصلية لا يحقنها اليدوي.
    }
    let effective = manual_effective_id(path);
    // مفتاح غير صالح/ manifest فاسد: استبعاد آمن.
    if effective.is_none() {
        return true;
    }
    let effective = effective.unwrap_or_default();
    // تخطيط CRX بمعرّف مجلد مختلف عن المفتاح: إن كان
    // معرّف المجلد مسجلًا أصليًا فالحقن اليدوي ازدواج
    // ولو اختلف معرّف المفتاح. قانونيًا لا خامًا
    // (EXTURRRRRR-01).
    let layout_id = layout_extension_id(path);
    if secure_owned_ids(dir).contains(&effective)
        || raw_component_ids(dir).contains(&effective)
        || layout_id
            .as_ref()
            .map(|lid| secure_owned_ids(dir).contains(lid) || raw_component_ids(dir).contains(lid))
            .unwrap_or(false)
    {
        return true;
    }
    // EXTUR-03: معرّف مفتاح manifest أصلية مسجلة
    // بمعرّف تسجيل مختلف ازدواج أيضًا.
    if native_manifest_key_entries(dir).iter().any(|(kid, _, _)| {
        kid == id || *kid == effective || layout_id.as_deref() == Some(kid.as_str())
    }) {
        return true;
    }
    // EXTURRR-01/EXTURRRR-01: يتيم قرصي غير مسجل
    // يحجز معرّفه تحميلًا كما المعاينة تحكم به
    // تصادمًا، ولو غير قابل للتصنيف (manifest فاسد/
    // مفقود أو مسار إصداره/معرّفه ملف) فلا بطاقة
    // مصنفة له في native؛ الوجود القرصي نفسه حجز.
    // يدوي RegisterDisk بوجهة اليتيم نفسه محجوب
    // أصلًا بمسار Default/Extensions أعلاه.
    if disk_id_present(dir, id)
        || disk_id_present(dir, &effective)
        || layout_id
            .as_deref()
            .map(|lid| disk_id_present(dir, lid))
            .unwrap_or(false)
    {
        return true;
    }
    native.iter().any(|e| {
        e.id == id
            || e.id == effective
            || layout_id.as_deref() == Some(e.id.as_str())
            || canonical_string(Path::new(&e.path)) == canon
    })
}

/// فعل يدوي دقيق على extensions.txt بحفظ بايتات كل
/// سطر غير مستهدف بنهايته ولو غير UTF-8
/// (EXTU-04/EXTUR-05/EXTURR-04):
/// تعطيل/تفعيل/إزالة بسطر محدد إن أُعطي
/// (تصادم/تكرار)، وإلا بكل سطر معرّفه الفعّال = id.
/// المستهدف المعاد كتابته يحتفظ بنهايته الأصلية.
/// يعيد مسارات ما مُسّ فعلًا.
pub fn manual_line_action(
    dir: &Path,
    action: &str,
    id: &str,
    line_index: Option<usize>,
) -> Vec<String> {
    let segments = manual_raw_segments(dir);
    let mut touched: Vec<String> = Vec::new();
    let mut out: Vec<Vec<u8>> = Vec::new();
    for (i, segment) in segments.into_iter().enumerate() {
        let parsed = std::str::from_utf8(segment_content(&segment))
            .ok()
            .and_then(|line| {
                let fields: Vec<&str> = line.split('\t').collect();
                match fields.len() {
                    2 => Some((fields[0].to_string(), fields[1] == "1", String::new())),
                    3 => Some((
                        fields[0].to_string(),
                        fields[1] == "1",
                        fields[2].to_string(),
                    )),
                    _ => None,
                }
            });
        let targeted = match line_index {
            Some(idx) => i == idx,
            None => parsed
                .as_ref()
                .map(|(p, _, _)| {
                    manual_effective_id(p).as_deref() == Some(id)
                        || register_disk_id(dir, p).as_deref() == Some(id)
                })
                .unwrap_or(false),
        };
        if !targeted {
            out.push(segment);
            continue;
        }
        match (action, parsed) {
            ("remove", Some((p, _, _))) => touched.push(p),
            ("remove", None) => touched.push(String::new()),
            ("enable" | "disable", Some((p, _, hash))) => {
                touched.push(p.clone());
                let mut rewritten =
                    format!("{p}\t{}\t{hash}", if action == "enable" { 1 } else { 0 }).into_bytes();
                rewritten.extend_from_slice(segment_terminator(&segment));
                out.push(rewritten);
            }
            _ => out.push(segment),
        }
    }
    if !touched.is_empty() {
        let _ = write_raw_segments(&dir.join("extensions.txt"), &out);
    }
    touched
}

/// تثبيت/استبدال إدخال يدوي بسطر مساره نفسه مع حفظ
/// بايتات بقية الأسطر بنهاياتها ولو غير UTF-8
/// (EXTU-04/EXTUR-05/EXTURR-04).
/// أسطر مكررة مزروعة بنفس المسار تنطوي في السطر
/// الجديد الواحد (EXTUR-04: إعادة تثبيت نفس المسار
/// كانت تبقي المكرر محظورًا بعد نجاح معلن). سطر
/// جديد يُلحق بنهاية غالبة الملف. `false` عند فشل.
pub fn manual_upsert_entry(dir: &Path, path: &str, enabled: bool, hash: &str) -> bool {
    let canon = canonical_string(Path::new(path));
    let new_line = format!("{path}\t{}\t{hash}", if enabled { 1 } else { 0 });
    let segments = manual_raw_segments(dir);
    let terminator = dominant_terminator(&segments);
    let mut replaced = false;
    let mut out: Vec<Vec<u8>> = Vec::new();
    for segment in segments {
        let same_path = std::str::from_utf8(segment_content(&segment))
            .ok()
            .map(|line| {
                let fields: Vec<&str> = line.split('\t').collect();
                matches!(fields.len(), 2 | 3) && canonical_string(Path::new(fields[0])) == canon
            })
            .unwrap_or(false);
        if same_path {
            if !replaced {
                let mut rewritten = new_line.clone().into_bytes();
                rewritten.extend_from_slice(segment_terminator(&segment));
                out.push(rewritten);
                replaced = true;
            }
            // مكرر نفس المسار: ينطوي في السطر الواحد.
        } else {
            out.push(segment);
        }
    }
    if !replaced {
        if let Some(last) = out.last_mut() {
            if segment_terminator(last).is_empty() {
                last.extend_from_slice(terminator);
            }
        }
        let mut appended = new_line.into_bytes();
        appended.extend_from_slice(terminator);
        out.push(appended);
    }
    write_raw_segments(&dir.join("extensions.txt"), &out).is_ok()
}

/// هل المعرّف محجوز في سجل Chromium الخام (مسجل أو
/// يتيم قرصي غير مسجل أو مكوّن location=5/10 أو
/// Secure أو مدمج جدول أو معرّف مفتاح manifest
/// أصلية مسجلة بمعرّف آخر في Preferences أو Secure
/// Preferences، EXTUR-03/EXTURR-01/EXTURRR-01)؟
/// تثبيت يدوي فوقه ازدواج/دهس فيُرفض قبل أي كتابة؛
/// اليتيم يحجز معرّفه تثبيتًا كما المعاينة، فلا
/// CRX موقّع A بمفتاح B فوق يتيم B يُعلن نجاحًا.
pub fn native_id_reserved(dir: &Path, id: &str) -> bool {
    // EXTURRRR-01: وجود قرصي غير مصنف يحجز ولو لا
    // بطاقة مصنفة له في native_extensions.
    disk_id_present(dir, id)
        || is_builtin_component_id(id)
        || secure_owned_ids(dir).contains(id)
        || raw_component_ids(dir).contains(id)
        || native_manifest_key_entries(dir)
            .iter()
            .any(|(kid, _, _)| kid == id)
        || native_extensions(dir).iter().any(|e| e.id == id)
}

/// هل يوجد إدخال يدوي آخر بمعرّف فعّال نفسه ومسار
/// مختلف؟ الحكم بمعرّف المرشح الفعّال من مساره
/// (مفتاح أو تخطيط CRX أو بصمة) لا بالمعرّف الممرر
/// وحده (EXTUR-04: مكرر تخطيط بلا مفتاح كان يفلت
/// لأن الممرر بصمة مسار؛ EXTURR-02: قائم
/// RegisterDisk بلا مفتاح بمعرّف وجهته). تثبيت
/// نسخة ثانية يُرفض
/// معلنًا بدل استبدال صامت (EXTU-01/06).
pub fn manual_id_taken_by_other_path(dir: &Path, id: &str, path: &str) -> bool {
    let canon = canonical_string(Path::new(path));
    // معرّفات المرشح: الممرر والفعّال ووجهة
    // RegisterDisk إن كان داخل Default/Extensions.
    let mut candidate_ids: Vec<String> = vec![id.to_string()];
    for extra in [manual_effective_id(path), register_disk_id(dir, path)]
        .into_iter()
        .flatten()
    {
        if !candidate_ids.contains(&extra) {
            candidate_ids.push(extra);
        }
    }
    manual_raw_lines(dir).iter().any(|line| {
        let fields: Vec<&str> = line.split('\t').collect();
        if !matches!(fields.len(), 2 | 3) || canonical_string(Path::new(fields[0])) == canon {
            return false;
        }
        // EXTURR-02: قائم RegisterDisk بلا مفتاح
        // معرّفه الفعّال معرّف وجهته B كما المعاينة،
        // لا بصمة مساره؛ فيحجب تثبيت مكرره بمسار آخر
        // ولو manifestه مفقود/غير صالح.
        [
            manual_effective_id(fields[0]),
            register_disk_id(dir, fields[0]),
        ]
        .into_iter()
        .flatten()
        .any(|existing| candidate_ids.contains(&existing))
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingAction {
    pub action: String,
    pub id: String,
    pub expected_enabled: bool,
}

pub fn read_pending(dir: &Path) -> Vec<PendingAction> {
    // سطر طابور غير UTF-8 لا يُفسَّر ولا يمحو الباقي
    // (EXTURR-04)؛ يبقى ببايتاته عند إعادة الكتابة.
    read_raw_segments(&dir.join("extensions-pending.txt"))
        .iter()
        .filter_map(|segment| {
            let line = std::str::from_utf8(segment_content(segment)).ok()?;
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() != 3
                || !matches!(f[0], "disable" | "enable" | "remove")
                || !is_chromium_extension_id(f[1])
            {
                return None;
            }
            Some(PendingAction {
                action: f[0].to_string(),
                id: f[1].to_string(),
                expected_enabled: f[2] == "1",
            })
        })
        .collect()
}

/// CORE-EXT-IMMEDIATE-ACTIONS: حالة فعل فوري ناجح
/// داخل الجلسة وحدها. خدمة إضافات Chromium طبّقته
/// فعلًا (content script/service worker/popup)، لكن
/// التزام ملف Preferences يتأخر ثوانيَ مقاسة، فأسطح
/// تقرأ الملف (تبويب/puzzle/شريط/apps) تعرض هذه
/// الحالة حتى يلتزم الملف أو تنتهي الجلسة؛ عند
/// الإقلاع التالي الملف وحده الحقيقة والطبقة فارغة.
/// ليست نية ولا طابورًا: لا تُكتب قرصًا ولا تُطبَّق
/// عند إعادة التشغيل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImmediateState {
    Enabled,
    Disabled,
    Removed,
}

fn immediate_states(
) -> &'static std::sync::Mutex<std::collections::HashMap<(String, String), ImmediateState>> {
    static STATES: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<(String, String), ImmediateState>>,
    > = std::sync::OnceLock::new();
    STATES.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn immediate_key(dir: &Path, id: &str) -> (String, String) {
    (dir.to_string_lossy().into_owned(), id.to_string())
}

pub fn immediate_state(dir: &Path, id: &str) -> Option<ImmediateState> {
    immediate_states()
        .lock()
        .unwrap()
        .get(&immediate_key(dir, id))
        .copied()
}

pub fn record_immediate_state(dir: &Path, id: &str, state: ImmediateState) {
    immediate_states()
        .lock()
        .unwrap()
        .insert(immediate_key(dir, id), state);
}

/// حراس فعل أصلي واحد للفوري والطابور معًا: يرفض
/// غير الصالح والمدمج وغير المسجل وملك Secure
/// والسجل غير المقروء، ويرجع حالة التفعيل الحالية
/// (طبقة فورية إن وجدت). لا كتابة هنا.
pub fn validate_native_action(dir: &Path, action: &str, id: &str) -> Result<bool, &'static str> {
    if !matches!(action, "disable" | "enable" | "remove")
        || !is_chromium_extension_id(id)
        || is_builtin_component_id(id)
    {
        return Err("invalid-native-action");
    }
    // EXTU-05: شكل فاسد = لا فعل يُقبل أصلًا، فلا
    // «طُبِّق» كذبًا فوق سجل لا يُقرأ.
    if ext_prefs_unreadable(dir) {
        return Err("prefs-unreadable");
    }
    let native = native_extensions(dir);
    let Some(ext) = native.iter().find(|e| e.id == id && e.registered) else {
        return Err("native-extension-not-registered");
    };
    if secure_owned_ids(dir).contains(id) {
        return Err("secure-preferences-owns-entry");
    }
    Ok(ext.enabled)
}

/// نتيجة فعل فوري من المضيف: نجاحه يسجّل طبقة
/// الجلسة ويمسح أي سطر طابور قديم لنفس المعرّف
/// (خردة الطابور ببايتاتها حرفيًا) ونية pin عند
/// الإزالة، فلا نية/طابور يبقى بعد نجاح فوري ولا
/// يُبعث فعل قديم عند الإقلاع. فشله لا يكتب شيئًا:
/// لا طابور صامت ولا نجاح كاذب. يرجع عدد أسطر
/// الطابور الممسوحة.
pub fn record_immediate_result(dir: &Path, action: &str, id: &str, ok: bool) -> usize {
    if !ok || !is_chromium_extension_id(id) {
        return 0;
    }
    let state = match action {
        "enable" => ImmediateState::Enabled,
        "disable" => ImmediateState::Disabled,
        "remove" => ImmediateState::Removed,
        _ => return 0,
    };
    record_immediate_state(dir, id, state);
    let pending_path = dir.join("extensions-pending.txt");
    let segments = read_raw_segments(&pending_path);
    let mut cleared = 0usize;
    let kept: Vec<Vec<u8>> = segments
        .into_iter()
        .filter(|segment| {
            let drop = std::str::from_utf8(segment_content(segment))
                .ok()
                .map(|line| {
                    let f: Vec<&str> = line.split('\t').collect();
                    f.len() == 3 && matches!(f[0], "disable" | "enable" | "remove") && f[1] == id
                })
                .unwrap_or(false);
            if drop {
                cleared += 1;
            }
            !drop
        })
        .collect();
    if cleared > 0 {
        if kept.is_empty() {
            let _ = std::fs::remove_file(&pending_path);
        } else {
            let _ = write_raw_segments(&pending_path, &kept);
        }
    }
    if state == ImmediateState::Removed {
        // نية pin لمزالة لا سطح لها؛ تُمسح أسطرها
        // المفهومة وحدها وخردة الملف ببايتاتها.
        let pin_path = dir.join("extensions-pin-pending.txt");
        let pin_segments = read_raw_segments(&pin_path);
        let pin_kept: Vec<Vec<u8>> = pin_segments
            .iter()
            .filter(|segment| {
                std::str::from_utf8(segment_content(segment))
                    .ok()
                    .and_then(parse_pin_pending_line)
                    .map(|p| p.id != id)
                    .unwrap_or(true)
            })
            .cloned()
            .collect();
        if pin_kept.len() != pin_segments.len() {
            if pin_kept.is_empty() {
                let _ = std::fs::remove_file(&pin_path);
            } else {
                let _ = write_raw_segments(&pin_path, &pin_kept);
            }
        }
    }
    cleared
}

/// طابور فعل أصلي ليُطبَّق عند الإقلاع قبل CEF.
/// يبقى لمسح القائمة الخبيثة الداخلي ولأسطر قديمة؛
/// أسطح المستخدم فورية ولا تطابِق بعد اليوم.
pub fn queue_native_action(dir: &Path, action: &str, id: &str) -> Result<(), &'static str> {
    let enabled = validate_native_action(dir, action, id)?;
    // حفظ بايتات أسطر طابور غير مستهدفة/غير مفهومة
    // بنهاياتها ولو غير UTF-8 (EXTUR-05/EXTURR-04).
    let pending_path = dir.join("extensions-pending.txt");
    let segments = read_raw_segments(&pending_path);
    let terminator = dominant_terminator(&segments);
    let mut out: Vec<Vec<u8>> = segments
        .into_iter()
        .filter(|segment| {
            std::str::from_utf8(segment_content(segment))
                .ok()
                .map(|line| {
                    let f: Vec<&str> = line.split('\t').collect();
                    !(f.len() == 3 && f[1] == id)
                })
                .unwrap_or(true)
        })
        .collect();
    if let Some(last) = out.last_mut() {
        if segment_terminator(last).is_empty() {
            last.extend_from_slice(terminator);
        }
    }
    let mut appended = format!("{action}\t{id}\t{}", if enabled { 1 } else { 0 }).into_bytes();
    appended.extend_from_slice(terminator);
    out.push(appended);
    write_raw_segments(&pending_path, &out).map_err(|_| "pending-write-failed")
}

// ---- CORE-EXT-PIN-POPUP: مزامنة pin مع سجل Chromium ----
//
// دراسة الأصل (بند 23): pin في Brave/Chromium ليس ملف
// واجهة؛ `ToolbarActionsModel::IsActionPinned` فوق
// `ExtensionPrefs::GetPinnedExtensions/SetPinnedExtensions`
// (يستعملهما brave_extensions_manifest_v2_migrator.cc:516
// وextensions_settings_bridge.cc:97 مع مراقبة التفضيل)،
// والتفضيل نفسه `extensions.toolbar.pinned_extensions`
// في Preferences. عندنا كان `extensions-pinned.txt`
// وحده فلا يراه Chromium ولا نرى تغييره. التوحيد بأقل
// كود: التفضيل هو الحقيقة؛ لكنه غير مسجل في CEF Alloy
// (has_pref=0/can_set=0 مقاسًا) وتحرير الملف أثناء
// التشغيل يدهسه Chromium، فنية التبديل تُطابَق هنا في
// `extensions-pin-pending.txt` (id\t0/1[\tapplied])
// وتُحسم في التفضيل عند الخروج النظيف بعد CefShutdown
// أو الإقلاع قبل CEF إن مات المضيف قبلها، وتُعرض الأسطح
// الحالة الفعالة (تفضيل + نية مطابَقة + legacy لم يُرحَّل
// بعد) فلا وميض حالة قديمة ريثما يلتزم Chromium الملف.
// legacy `extensions-pinned.txt` يُستورد عند الإقلاع إلى
// التفضيل وتُحذف أسطر معرّفاته الصالحة وحدها ببايتات
// الباقي حرفيًا؛ نية مطابَقة أحدث تغلب الاستيراد.

/// قائمة pin الخام في تفضيل Chromium بترتيبها، بما
/// فيها خردة نصية ليست معرّفًا صالحًا ومكررات (PINP-04:
/// الخردة لا تُحذف صامتًا عند كتابة لا علاقة لها بها؛
/// تُحفظ كما هي ويُعلن عددها، والمكرر وحده يُزال).
fn chromium_pinned_raw(dir: &Path) -> Vec<String> {
    read_prefs(dir)
        .and_then(|p| {
            p.get("extensions")
                .and_then(|e| e.get("toolbar"))
                .and_then(|t| t.get("pinned_extensions"))
                .and_then(|v| v.as_array())
                .cloned()
        })
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_str())
        .map(str::to_string)
        .collect()
}

/// معرّفات pin كما في تفضيل Chromium وحده (بلا نية ولا
/// legacy)، صالحة وبلا مكرر؛ شكل غير متوقع = مجموعة
/// فارغة مع إعلان `ext_prefs_unreadable` في الأسطح.
/// القراءة بمسار JSON الحقيقي
/// `extensions.toolbar.pinned_extensions` وحده
/// (PINP-01: أي ظهور آخر للاسم في الملف لا يؤثر).
pub fn chromium_pinned_ids(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in chromium_pinned_raw(dir) {
        if is_chromium_extension_id(&id) && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// أسطر legacy الصالحة UTF-8 بمعرّف صالح (الباقي خردة
/// محفوظة ببايتاتها عند الاستيراد، لا حالة pin).
/// مقاطع ملف pin مصنّفة (PINPRRRR-01): غياب ENOENT
/// وحده لا مقاطع، وكل خطأ نظام ملفات آخر (حلقة/
/// ENOTDIR/EACCES/مجلد) `None` غير مقروء في الطرفين
/// فلا سطح منه ولا تبديل ولا حسم أعمى فوقه. كان
/// `read_raw_segments` يبتلع الخطأ غيابًا فيستبدل
/// التبويب رابطًا حلقيًا بنية جديدة صامتًا.
fn pin_file_segments(path: &Path) -> Option<Vec<Vec<u8>>> {
    match read_classified(path) {
        ClassifiedRead::Absent => Some(Vec::new()),
        ClassifiedRead::Present(bytes) => Some(split_raw_segments(&bytes)),
        ClassifiedRead::Unreadable => None,
    }
}

/// هل ملفا pin (legacy أو نية مطابَقة) غير مقروءين
/// بخطأ نظام ملفات؟ الأسطح تعلن وترفض التبديل كما
/// المضيف (`PinFilesReadable`) حرفيًا.
pub fn pin_files_unreadable(dir: &Path) -> bool {
    pin_file_segments(&dir.join("extensions-pinned.txt")).is_none()
        || pin_file_segments(&dir.join("extensions-pin-pending.txt")).is_none()
}

fn legacy_pinned_ids(dir: &Path) -> Vec<String> {
    pin_file_segments(&dir.join("extensions-pinned.txt"))
        .unwrap_or_default()
        .iter()
        .filter_map(|segment| std::str::from_utf8(segment_content(segment)).ok())
        .map(|line| line.trim().to_string())
        .filter(|id| is_chromium_extension_id(id))
        .collect()
}

/// نية pin مطابَقة واحدة. `applied_at_ms` ختم زمن
/// تطبيق المضيف لها في تفضيل Chromium الحي إن طبّقها؛
/// `applied` بلا ختم صيغة قديمة.
///
/// دلالة `applied` (PINP-02): سجل تاريخي لتطبيق حي
/// حدث فعلًا، لا أمر يُعاد فرضه فوق تفضيل أصلي أحدث.
/// بختم زمني: إن كان ملف Preferences أحدث من الختم
/// فالملف هو الحقيقة الأحدث (تغيير أصلي لاحق أو التزام
/// Chromium نفسه) فتُحذف النية معلنة ولا تُفرض؛ وإن
/// كان الملف أقدم من الختم أو مساويًا فالتطبيق الحي
/// لم يُلتزم في الملف بعد (انهيار قبل الالتزام) فتبقى
/// النية فعّالة وتُحسم في الملف عند الخروج/الإقلاع.
/// بلا ختم (صيغة قديمة مزروعة/موروثة): تاريخي صرف،
/// لا يُفرض أبدًا ولا يحرّك الأسطح.
///
/// PINPR-03: ختم أبعد من الآن بهامش انحراف ساعة صغير
/// معلن (120 ثانية، نفسه في المضيف
/// `kPinAppliedFutureToleranceMs`) تاريخي لا يُفرض:
/// ختم صادق لا يكون مستقبليًا بعيدًا إلا بساعة رجعت،
/// وعندها الترتيب ضد تغيير أصلي غير معروف فالآمن
/// ألا يغلب. داخل الهامش يبقى التطبيق الحي غير
/// الملتزم فعّالًا كما كان.
pub const PIN_APPLIED_FUTURE_TOLERANCE_MS: u64 = 120_000;

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinPending {
    pub id: String,
    pub pinned: bool,
    pub applied: bool,
    pub applied_at_ms: Option<u64>,
}

impl PinPending {
    /// هل ما زالت النية تحرّك الحالة الفعالة؟ المعلقة
    /// دائمًا؛ والمطبقة بختم فقط ما دام ملف التفضيل
    /// لم يتجاوز ختمها (لم يُلتزم/لم يتغير أصليًا بعدها)
    /// وختمها ليس مستقبليًا فوق هامش انحراف الساعة
    /// المعلن (PINPR-03).
    fn effective(&self, prefs_mtime_ms: u64, now_ms: u64) -> bool {
        if !self.applied {
            return true;
        }
        matches!(self.applied_at_ms, Some(ts)
            if prefs_mtime_ms <= ts
                && ts <= now_ms.saturating_add(PIN_APPLIED_FUTURE_TOLERANCE_MS))
    }
}

fn parse_pin_pending_line(line: &str) -> Option<PinPending> {
    let f: Vec<&str> = line.split('\t').collect();
    if !matches!(f.len(), 2..=4)
        || !is_chromium_extension_id(f[0])
        || !matches!(f[1], "0" | "1")
        || (f.len() >= 3 && f[2] != "applied")
    {
        return None;
    }
    let applied_at_ms = if f.len() == 4 {
        if f[3].is_empty() || !f[3].chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        Some(f[3].parse::<u64>().ok()?)
    } else {
        None
    };
    Some(PinPending {
        id: f[0].to_string(),
        pinned: f[1] == "1",
        applied: f.len() >= 3,
        applied_at_ms,
    })
}

/// نيات pin المطابَقة بترتيب أسطرها. سطر غير مفهوم
/// يبقى ببايتاته عند إعادة الكتابة ولا يُفسَّر.
pub fn read_pin_pending(dir: &Path) -> Vec<PinPending> {
    pin_file_segments(&dir.join("extensions-pin-pending.txt"))
        .unwrap_or_default()
        .iter()
        .filter_map(|segment| {
            parse_pin_pending_line(std::str::from_utf8(segment_content(segment)).ok()?)
        })
        .collect()
}

/// زمن تعديل ملف Preferences بالملي ثانية (0 لغيابه)؛
/// به تُقارن أختام `applied` (PINP-02).
fn prefs_mtime_ms(dir: &Path) -> u64 {
    std::fs::metadata(prefs_path(dir))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// حالة pin الفعالة كما تعرضها كل الأسطح: تفضيل
/// Chromium، فوقه legacy لم يُستورد بعد (إقلاع لم يحدث
/// أو Preferences غير مقروءة)، وفوقهما نية مطابَقة أحدث
/// (تثبيتًا أو إلغاءً) حتى تُحسم في التفضيل والملف.
pub fn pinned_extension_ids(dir: &Path) -> HashSet<String> {
    // PINPRRR-01/02: دلالة أهلية واحدة معلنة مرآة
    // PinSurfaceIds في المضيف حرفيًا (انظر
    // pin_eligibility): قائمة تفضيل مؤهلة أو مجهولة
    // التسجيل، فوقها legacy المؤهل وحده، فوقهما نية
    // فعّالة تثبيتها للمؤهل وحده (يتيم pending لا
    // يدخل مجموعة سطح أي طرف قبل الحسم) وفكّها يزيل
    // دائمًا، فاتجاه التبديل واحد على كل الأسطح.
    let prefs = read_prefs(dir);
    let secure = read_secure_prefs(dir);
    let eligibility = |id: &str| pin_eligibility(prefs.as_ref(), secure.as_ref(), id);
    let mut out: HashSet<String> = chromium_pinned_ids(dir)
        .into_iter()
        .filter(|id| eligibility(id) != PinEligibility::Ineligible)
        .collect();
    for id in legacy_pinned_ids(dir) {
        if eligibility(&id) == PinEligibility::Eligible {
            out.insert(id);
        }
    }
    // PINP-02 + PINPR-03: نية applied التاريخية (تفضيل
    // أحدث منها أو ختم مستقبلي فوق الهامش) لا تحرّك
    // الأسطح؛ المعلقة والمطبقة غير الملتزمة في الملف
    // بعد وحدهما فعّالتان.
    let mtime = prefs_mtime_ms(dir);
    let now = now_ms();
    for pending in read_pin_pending(dir) {
        if !pending.effective(mtime, now) {
            continue;
        }
        if pending.pinned {
            if eligibility(&pending.id) == PinEligibility::Eligible {
                out.insert(pending.id);
            }
        } else {
            out.remove(&pending.id);
        }
    }
    out
}

/// تبديل pin لأصلية مسجلة من صفحة التبويب: نية مطابَقة
/// فعّالة فورًا على الأسطح وتُحسم في تفضيل Chromium
/// عند الخروج النظيف أو الإقلاع. يرجع الحالة المطلوبة.
pub fn queue_pin_toggle(dir: &Path, id: &str) -> Result<bool, &'static str> {
    if !is_chromium_extension_id(id) || is_builtin_component_id(id) {
        return Err("invalid-native-action");
    }
    // PINPRRRRR-01: تجسيد alias الملفات الأربعة قبل
    // أي قراءة سطح أو كتابة نية كما المضيف، فلا تفسد
    // كتابةٌ هدفَ رابط صالح ولا تضيع النية.
    materialize_pin_aliases(dir);
    if ext_prefs_unreadable(dir) {
        return Err("prefs-unreadable");
    }
    // PINPRRRR-01: ملف pin غير مقروء بخطأ نظام ملفات
    // يرفض التبديل كما المضيف، فلا نية تُكتب فوقه
    // ولا رابط حلقي يُستبدل صامتًا.
    if pin_files_unreadable(dir) {
        return Err("pin-files-unreadable");
    }
    let desired = !pinned_extension_ids(dir).contains(id);
    // PINPRRRR-03: نية تثبيت لغير مؤهل تُرفض عند
    // الكتابة معلنة بدل كتابتها ثم إسقاطها في السجل
    // وحده مع إشعار «ثُبّتت» كاذب. فكّ التثبيت يبقى
    // مسموحًا دائمًا: إزالة من القائمة تنظيف لا سطح.
    // يتيم بلا أي إدخال سجلّي يبقى not-registered،
    // وذو إدخال يدهسه تعارض Secure/component يعلن
    // pin-ineligible بسببها الصريح.
    if desired {
        let prefs = read_prefs(dir);
        let secure = read_secure_prefs(dir);
        if pin_eligibility(prefs.as_ref(), secure.as_ref(), id) != PinEligibility::Eligible {
            let has_entry = [&prefs, &secure].iter().any(|doc| {
                doc.as_ref()
                    .and_then(|v| v.get("extensions"))
                    .and_then(|e| e.get("settings"))
                    .and_then(|settings| settings.get(id))
                    .is_some()
            });
            return Err(if has_entry {
                "pin-ineligible"
            } else {
                "native-extension-not-registered"
            });
        }
    }
    if !native_extensions(dir)
        .iter()
        .any(|e| e.id == id && e.registered)
    {
        return Err("native-extension-not-registered");
    }
    let pending_path = dir.join("extensions-pin-pending.txt");
    let segments = pin_file_segments(&pending_path).ok_or("pin-files-unreadable")?;
    let terminator = dominant_terminator(&segments);
    let mut out: Vec<Vec<u8>> = segments
        .into_iter()
        .filter(|segment| {
            std::str::from_utf8(segment_content(segment))
                .ok()
                .and_then(parse_pin_pending_line)
                .map(|pending| pending.id != id)
                .unwrap_or(true)
        })
        .collect();
    if let Some(last) = out.last_mut() {
        if segment_terminator(last).is_empty() {
            last.extend_from_slice(terminator);
        }
    }
    let mut appended = format!("{id}\t{}", if desired { 1 } else { 0 }).into_bytes();
    appended.extend_from_slice(terminator);
    out.push(appended);
    write_raw_segments(&pending_path, &out).map_err(|_| "pending-write-failed")?;
    Ok(desired)
}

/// نتيجة حسم pin واحدة للإقلاع والخروج معًا حتى لا
/// تتباعد دلالتاهما (PINP-02/03/04).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PinResolve {
    /// قائمة التفضيل بعد الحسم (خردتها محفوظة، مكررها مزال).
    pub list: Vec<String>,
    /// legacy أُضيف فعلًا إلى القائمة (جديد عليها)؛
    /// الموجود أصلًا/المكرر/غير المؤهل لا يُعدّ مستوردًا.
    pub migrated: usize,
    /// نيات معلقة طُبّقت + مطبقة بختم لم يُلتزم ملفها بعد.
    pub applied: usize,
    /// نيات applied تاريخية حُذفت لأن التفضيل أحدث
    /// منها (تغيير أصلي أحدث غلبها) أو بلا ختم.
    pub history_dropped: usize,
    /// نيات لغير مؤهل سقطت معلنة (لا تطبيق ولا بقاء).
    pub dropped: usize,
    /// أسطر legacy غير مسجلة ذات حضور (قرصي/يدوي)
    /// بقيت ببايتاتها مع سببها؛ ليست يتيمة فلا تُنظَّف.
    pub legacy_kept: Vec<(String, &'static str)>,
    /// PINPRRR-02: أسطر legacy يتيمة (غير مسجلة بلا
    /// أي حضور) أو مكوّن/مدمج نُظّفت معلنة بمعرّفها
    /// وسببها كما يتيم قائمة التفضيل، فلا تعود مثبّتة
    /// عند إعادة تثبيتها لاحقًا.
    pub legacy_dropped: Vec<(String, &'static str)>,
    /// مكررات أُزيلت من قائمة التفضيل نفسها.
    pub pref_deduped: usize,
    /// خردة نصية في قائمة التفضيل بقيت كما هي.
    pub pref_garbage: usize,
    /// PINPRR-04: معرّفات صالحة في قائمة التفضيل غير
    /// مؤهلة (مزالة من المدير الأصلي/مكوّن/مدمج)
    /// نُظّفت من القائمة معلنة بمعرّفها وسببها، فلا
    /// سطح لها ولا تعود مثبّتة عند إعادة تثبيتها.
    pub pref_dropped: Vec<(String, &'static str)>,
}

/// حسم pin: قائمة خام + legacy + نيات، بترتيب غلبة
/// واحد: التفضيل، فوقه legacy المؤهل، فوقهما النية
/// الفعّالة الأحدث لكل معرّف. `ineligible_reason`
/// يرجع سبب عدم الأهلية أو `None` للمؤهل. المزالة
/// (`removed`) تخرج من القائمة وأسطرها تُحسم بلا بقاء.
struct PinResolveContext<'a> {
    prefs_mtime: u64,
    now_ms: u64,
    /// حضور صالح قابل للتحميل وحده يبقي legacy.
    legacy_present: &'a HashSet<String>,
    /// مدخل اسم/بطاقة بلا صلاحية: تنظيف معلن بسبب
    /// invalid-presence لا إبقاء (PINPRRRR-02).
    legacy_invalid: &'a HashSet<String>,
}

fn resolve_pin(
    raw_list: &[String],
    legacy: &[String],
    pending: &[PinPending],
    removed: &[String],
    ctx: &PinResolveContext<'_>,
    ineligible_reason: impl Fn(&str) -> Option<&'static str>,
) -> PinResolve {
    let mut out = PinResolve::default();
    let mut seen: HashSet<&str> = HashSet::new();
    for entry in raw_list {
        if !seen.insert(entry.as_str()) {
            out.pref_deduped += 1;
            continue;
        }
        if !is_chromium_extension_id(entry) {
            // خردة نصية تبقى كما هي معلنة (PINP-04).
            out.pref_garbage += 1;
            out.list.push(entry.clone());
            continue;
        }
        if removed.iter().any(|r| r == entry) {
            continue;
        }
        // PINPRR-04: معرّف صالح غير مؤهل (مزال من
        // المدير الأصلي فلا تسجيل له، أو مكوّن/مدمج)
        // يُنظَّف من القائمة معلنًا بدل بقائه بلا سطح
        // وعودته مثبّتًا عند إعادة تثبيته.
        if let Some(reason) = ineligible_reason(entry) {
            out.pref_dropped.push((entry.clone(), reason));
            continue;
        }
        out.list.push(entry.clone());
    }
    for id in legacy {
        if removed.iter().any(|r| r == id) {
            continue;
        }
        if let Some(reason) = ineligible_reason(id) {
            // PINPRRR-02 + PINPRRRR-02: يتيم legacy
            // (غير مسجل بلا حضور صالح) ومكوّن/مدمج
            // يُنظَّف معلنًا كما يتيم التفضيل فلا يعود
            // مثبّتًا عند إعادة تثبيته؛ غير المسجل ذو
            // الحضور الصالح القابل للتحميل وحده ليس
            // يتيمًا فيبقى ببايتاته معلنًا، ومدخل الاسم
            // الفاسد (فارغ/ملف/رابط/manifest فاسد)
            // يُنظَّف بسبب invalid-presence الصريح.
            if reason == "not-registered" && ctx.legacy_present.contains(id) {
                if !out.legacy_kept.iter().any(|(kept, _)| kept == id) {
                    out.legacy_kept.push((id.clone(), reason));
                }
            } else if !out.legacy_dropped.iter().any(|(dropped, _)| dropped == id) {
                let drop_reason = if reason == "not-registered" && ctx.legacy_invalid.contains(id) {
                    "invalid-presence"
                } else {
                    reason
                };
                out.legacy_dropped.push((id.clone(), drop_reason));
            }
            continue;
        }
        if !out.list.contains(id) {
            out.list.push(id.clone());
            out.migrated += 1;
        }
    }
    // آخر نية لكل معرّف هي الفعّالة؛ سابقاتها محسمات
    // بها ولا تُعدّ تطبيقًا ثانيًا.
    let mut last_index: std::collections::HashMap<&str, usize> = Default::default();
    for (i, p) in pending.iter().enumerate() {
        last_index.insert(p.id.as_str(), i);
    }
    for (i, p) in pending.iter().enumerate() {
        if last_index.get(p.id.as_str()) != Some(&i) {
            continue;
        }
        if removed.iter().any(|r| r == &p.id) || ineligible_reason(&p.id).is_some() {
            out.dropped += 1;
            continue;
        }
        if p.applied && !p.effective(ctx.prefs_mtime, ctx.now_ms) {
            // PINP-02 + PINPR-03: applied تاريخي (تفضيل
            // أحدث منه أو ختم مستقبلي فوق هامش انحراف
            // الساعة)؛ لا إعادة فرض فوق تغيير أصلي أحدث.
            out.history_dropped += 1;
            continue;
        }
        if p.pinned {
            if !out.list.contains(&p.id) {
                out.list.push(p.id.clone());
            }
        } else {
            out.list.retain(|entry| entry != &p.id);
        }
        out.applied += 1;
    }
    out.list.retain(|entry| !removed.iter().any(|r| r == entry));
    out
}

/// إدخالات settings من سجلي Chromium معًا لحسم
/// الإقلاع/الخروج وحده (يُرفض أصلًا عند عدم قراءة
/// أيٍّ منهما): إدخال Secure يدهس إدخال Preferences
/// عند التعارض كما دلالة PINPRRR-01 المعلنة، فتسجيل
/// المتجر في Secure لا يبدو مزالًا ومكوّنه لا يبدو
/// مؤهلًا من Preferences. `None` إن تعذّرت قراءة
/// Secure بشكل متوقع.
fn merged_pin_settings(
    dir: &Path,
    prefs_settings: Option<&serde_json::Map<String, Value>>,
) -> Option<serde_json::Map<String, Value>> {
    let secure = read_secure_prefs(dir)?;
    let mut merged = prefs_settings.cloned().unwrap_or_default();
    if let Some(settings) = secure
        .get("extensions")
        .and_then(|e| e.get("settings"))
        .and_then(|v| v.as_object())
    {
        for (id, entry) in settings {
            merged.insert(id.clone(), entry.clone());
        }
    }
    Some(merged)
}

/// سبب عدم أهلية pin من إدخالات settings الخام:
/// غير مسجل، أو مكوّن/مدمج (location 5/10 أو مكوّن
/// Brave المدمج). `None` = مؤهل.
fn pin_ineligible_reason(
    settings: Option<&serde_json::Map<String, Value>>,
    id: &str,
) -> Option<&'static str> {
    if is_builtin_component_id(id) {
        return Some("builtin-component");
    }
    let Some(entry) = settings.and_then(|s| s.get(id)) else {
        return Some("not-registered");
    };
    // IMMR (ملاحظة مراجع): شاهد قبر إزالة Chromium
    // `{}` فارغ ليس تسجيلًا؛ كان مؤهلًا هنا فبقي
    // تفضيل pin ‏[id] بعد الإزالة ويعود مثبّتًا عند
    // إعادة التثبيت. مرآته في stage7_json_path.h.
    if entry.as_object().is_some_and(|o| o.is_empty()) {
        return Some("not-registered");
    }
    if matches!(
        entry.get("location").and_then(|l| l.as_u64()),
        Some(5) | Some(10)
    ) {
        return Some("component-location");
    }
    None
}

/// PINPRRR-01: دلالة أهلية pin واحدة معلنة في
/// الطرفين (مرآة PinEligibilityForProfile في
/// stage7_json_path.h حرفيًا، بمصفوفة تعارض مشتركة
/// لكل تركيبة location/قابلية قراءة):
/// - مدمج بمعرّفه: غير مؤهل أبدًا.
/// - Secure مقروء وفيه إدخال: إدخاله يحسم وحده
///   (يدهس Preferences عند التعارض؛ location 5/10
///   غير مؤهل وغيرهما مؤهل).
/// - وإلا Preferences مقروء وفيه إدخال: إدخاله يحسم
///   (يشمل Secure غير المقروء مع legacy: سطحه من
///   Preferences في الطرفين).
/// - وإلا Secure غير مقروء: التسجيل مجهول لا غائب؛
///   قائمة التفضيل تبقى سطحًا مع إعلان
///   prefs-unreadable ورفض التبديل/الحسم، وlegacy
///   ونية pending=1 لا سطح لهما.
/// - وإلا (السجلان مقروءان بلا إدخال، أو Preferences
///   غير مقروء بلا إدخال Secure مقروء): غير مسجل.
///
/// غياب ملف = `{}` مقروء بلا إدخال في الطرفين.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PinEligibility {
    Eligible,
    Ineligible,
    UnknownSecureUnreadable,
}

fn pin_eligibility(prefs: Option<&Value>, secure: Option<&Value>, id: &str) -> PinEligibility {
    if is_builtin_component_id(id) {
        return PinEligibility::Ineligible;
    }
    fn entry_of<'a>(doc: Option<&'a Value>, id: &str) -> Option<&'a Value> {
        doc.and_then(|v| v.get("extensions"))
            .and_then(|e| e.get("settings"))
            .and_then(|s| s.get(id))
            .filter(|entry| entry.is_object())
    }
    let decide = |entry: &Value| {
        // IMMR: شاهد `{}` بعد إزالة فورية غير مؤهل
        // ولا يحسم لصالح إدخال السجل الآخر (الدمج في
        // native_extensions يدهسه كذلك)؛ مرآة C++.
        if entry.as_object().is_some_and(|o| o.is_empty())
            || matches!(
                entry.get("location").and_then(|l| l.as_u64()),
                Some(5) | Some(10)
            )
        {
            PinEligibility::Ineligible
        } else {
            PinEligibility::Eligible
        }
    };
    if let Some(entry) = entry_of(secure, id) {
        return decide(entry);
    }
    if let Some(entry) = entry_of(prefs, id) {
        return decide(entry);
    }
    if secure.is_none() {
        return PinEligibility::UnknownSecureUnreadable;
    }
    PinEligibility::Ineligible
}

/// تصنيف حضور legacy (PINPRRRR-02): صالح قابل
/// للتحميل وحده يمنع اعتبار غير المسجل يتيمًا،
/// ومدخل اسم فاسد يُصنَّف invalid ليُنظَّف معلنًا.
/// مصادر الصالح بدلالة `valid_manifest_at` الموحدة:
/// شجرة Default/Extensions أو extensions اليدوية
/// بmanifest صالح، أو خطة يدوية Ready بmanifest
/// صالح ستُرحَّل وتُسجَّل. بطاقة موحدة وحدها أو
/// مدخل مجلد باسمه (فارغ/ملف/رابط مكسور أو حلقة/
/// manifest فاسد) ليست حضورًا بعد اليوم؛ كان
/// `pin_presence_ids` يعدّها كلها فيُبقى السطر
/// ويعود مثبّتًا عند إعادة التسجيل.
#[derive(Debug, Default)]
struct PinPresence {
    valid: HashSet<String>,
    invalid: HashSet<String>,
}

fn pin_presence_classification(dir: &Path) -> PinPresence {
    let mut presence = PinPresence::default();
    for base in [
        dir.join("Default").join("Extensions"),
        dir.join("extensions"),
    ] {
        if let Ok(entries) = std::fs::read_dir(&base) {
            for entry in entries.flatten() {
                let id = entry.file_name().to_string_lossy().into_owned();
                if !is_chromium_extension_id(&id) || is_builtin_component_id(&id) {
                    continue;
                }
                if tree_valid_presence(&entry.path(), &id).is_some() {
                    presence.valid.insert(id);
                } else {
                    presence.invalid.insert(id);
                }
            }
        }
    }
    let native = native_extensions(dir);
    for plan in manual_plans(dir, &native) {
        let Some(info) = &plan.info else {
            if !plan.native_id.is_empty() {
                presence.invalid.insert(plan.native_id.clone());
            }
            continue;
        };
        if plan.status == MigrationStatus::Ready {
            presence.valid.insert(info.id.clone());
            if !plan.native_id.is_empty()
                && tree_valid_presence(
                    &dir.join("Default").join("Extensions").join(&plan.native_id),
                    &plan.native_id,
                )
                .is_some()
            {
                presence.valid.insert(plan.native_id.clone());
            }
        } else if plan.status != MigrationStatus::DuplicateNative {
            // يدوي محظور بmanifest صالح لن يُحمَّل كما
            // هو؛ حضوره فاسد لدلالة إبقاء legacy ولو
            // بطاقته ظاهرة محظورة بسببها.
            presence.invalid.insert(info.id.clone());
            if !plan.native_id.is_empty() {
                presence.invalid.insert(plan.native_id.clone());
            }
        }
    }
    presence.invalid.retain(|id| !presence.valid.contains(id));
    presence
}

/// تنظيف ملف legacy بعد حسم ناجح: أسطر المؤهل/المزال
/// واليتيم المنظّف معلنًا (PINPRRR-02) تخرج، وذو
/// الحضور غير المسجل والخردة يبقيان ببايتاتهما
/// ونهاياتهما حرفيًا (PINP-04). لا إعادة كتابة إن لم
/// يتغير شيء.
fn cleanup_legacy_file(dir: &Path, kept_ids: &HashSet<String>, removed: &[String]) {
    let pinned_path = dir.join("extensions-pinned.txt");
    if !pinned_path.exists() {
        return;
    }
    let segments = read_raw_segments(&pinned_path);
    let kept: Vec<Vec<u8>> = segments
        .iter()
        .filter(|seg| {
            let text = std::str::from_utf8(segment_content(seg))
                .unwrap_or_default()
                .trim();
            // خردة تبقى، وغير مؤهل محفوظ يبقى، والمزال
            // يخرج ولو ظهر في kept_ids نظريًا.
            (!is_chromium_extension_id(text) || kept_ids.contains(text))
                && !removed.iter().any(|id| id == text)
        })
        .cloned()
        .collect();
    if kept != segments {
        let _ = write_raw_segments(&pinned_path, &kept);
    }
}

/// تنظيف ملف النيات بعد حسم ناجح: الأسطر المفهومة
/// كلها حُسمت (طُبّقت/تاريخية سقطت/غير مؤهلة سقطت
/// بعدّادات معلنة في التقرير) فتخرج، والخردة تبقى
/// ببايتاتها.
fn cleanup_pending_file(dir: &Path) {
    let pending_path = dir.join("extensions-pin-pending.txt");
    if !pending_path.exists() {
        return;
    }
    let segments = read_raw_segments(&pending_path);
    let kept: Vec<Vec<u8>> = segments
        .iter()
        .filter(|segment| {
            std::str::from_utf8(segment_content(segment))
                .ok()
                .and_then(parse_pin_pending_line)
                .is_none()
        })
        .cloned()
        .collect();
    if kept == segments {
        return;
    }
    if kept.is_empty() {
        let _ = std::fs::remove_file(&pending_path);
    } else {
        let _ = write_raw_segments(&pending_path, &kept);
    }
}

/// حسم pin وحده عند الخروج النظيف بعد CefShutdown:
/// تفضيل pin غير مسجل في CEF Alloy فلا كتابة حية،
/// وتحرير الملف أثناء التشغيل يدهسه Chromium؛ هنا
/// تحرّر Chromium من Preferences فتُكتب النية/legacy
/// في تفضيله نفسه. pin فقط: طابور الأفعال والترحيل
/// يبقيان لدلالة الإقلاع كما هما (تطبيقهما عند
/// الخروج كسر سيناريوهات الطابور حيًا).
/// PINP-03: فساد Preferences أو Secure Preferences
/// عند الخروج كما الإقلاع تمامًا: لا كتابة ولا حذف
/// نية/legacy، وتبقى الملفات لإعادة المحاولة معلنة
/// بسبب الرفض.
pub fn apply_pin_at_shutdown(dir: &Path) -> Result<PinResolve, &'static str> {
    if profile_owned_by_other(dir) {
        return Err("profile-in-use");
    }
    // PINPRRRRR-01: alias مزروع منتصف الجلسة يُجسَّد
    // ببايتاته قبل حسم الخروج فلا يفسد هدف ولا تضيع
    // نية، ولو لم يحتج الحسم كتابة Preferences أصلًا.
    materialize_pin_aliases(dir);
    if secure_owned_ids_checked(dir).is_none() {
        return Err("prefs-unreadable");
    }
    // PINPRRRR-01: ملف pin غير مقروء بخطأ نظام ملفات
    // عند الخروج كما الإقلاع: لا حسم ولا تنظيف أعمى.
    if pin_files_unreadable(dir) {
        return Err("pin-files-unreadable");
    }
    let Some(mut prefs) = read_prefs_uncached(dir) else {
        return Err("prefs-unreadable");
    };
    let legacy = legacy_pinned_ids(dir);
    let pending = read_pin_pending(dir);
    let raw_list = chromium_pinned_raw(dir);
    let mtime = prefs_mtime_ms(dir);
    let root = prefs.as_object_mut().ok_or("prefs-unreadable")?;
    let extensions = root
        .entry("extensions")
        .or_insert_with(|| Value::Object(Default::default()));
    let extensions = extensions.as_object_mut().ok_or("prefs-unreadable")?;
    let settings = extensions
        .get("settings")
        .and_then(|v| v.as_object())
        .cloned();
    let pref_absent = extensions
        .get("toolbar")
        .and_then(|t| t.get("pinned_extensions"))
        .is_none();
    // Secure مقروء مضمون أعلاه فالدمج لا يرجع None.
    let merged = merged_pin_settings(dir, settings.as_ref());
    let presence = pin_presence_classification(dir);
    let resolved = resolve_pin(
        &raw_list,
        &legacy,
        &pending,
        &[],
        &PinResolveContext {
            prefs_mtime: mtime,
            now_ms: now_ms(),
            legacy_present: &presence.valid,
            legacy_invalid: &presence.invalid,
        },
        |id| pin_ineligible_reason(merged.as_ref(), id),
    );
    if resolved.list != raw_list || pref_absent {
        let toolbar = extensions
            .entry("toolbar")
            .or_insert_with(|| Value::Object(Default::default()));
        let toolbar = toolbar.as_object_mut().ok_or("prefs-unreadable")?;
        toolbar.insert(
            "pinned_extensions".into(),
            Value::Array(resolved.list.iter().cloned().map(Value::String).collect()),
        );
        let text = serde_json::to_string(&prefs).unwrap_or_default();
        write_atomic(&prefs_path(dir), &text).map_err(|_| "prefs-write-failed")?;
    }
    if !legacy.is_empty() {
        let kept_ids: HashSet<String> = resolved
            .legacy_kept
            .iter()
            .map(|(id, _)| id.clone())
            .collect();
        cleanup_legacy_file(dir, &kept_ids, &[]);
    }
    if !pending.is_empty() {
        cleanup_pending_file(dir);
    }
    Ok(resolved)
}

fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    write_atomic_bytes(path, text.as_bytes())
}

/// PINPRRRRR-01: كتابة ذرية واحدة الدلالة في الطرفين
/// (مرآة `WriteFileAtomic` في stage7_json_path.h):
/// مؤقت حصري `create_new` باسم فريد في مجلد الهدف
/// نفسه — فلا يُتبع رابط alias مزروع على اسم مؤقت
/// متوقع (`*.tmp-onyx-ext` القديم كان يُتبع فيفسد
/// هدفه ثم يُنقل الرابط نفسه فوق الهدف) ولا يُدهس
/// ملف قائم — ثم rename يستبدل مدخل الهدف نفسه فلا
/// يُتبع رابط صالح إلى ملف آخر ولا يشارك hardlink
/// محتواه. صلاحيات الهدف القائم تُحفظ، والغياب 0600.
/// PINPRRRRRR-01: الحفظ بحد أدنى للمالك 0600
/// (`mode|0600`) في الطرفين: alias إلى هدف مملوك
/// لغيرنا مقروء عبر other بصلاحيات 0044 كان يُجسَّد
/// ملفًا مملوكًا لنا 0044 غير مقروء لمالكه، فيرفض
/// التبديل `pin-files-unreadable` بعد تجسيدنا نحن
/// وتضيع نية الفكّ. بتّا المالك وحدهما يُرفعان؛
/// صلاحيات المجموعة/other لا تُوسَّع عما كانت
/// (0644/0600/0640 تبقى كما هي حرفيًا). يشمل كل
/// كتابات هذا المساعد: الملفات الأربعة
/// (Preferences/Secure/legacy/pending) تجسيدًا
/// وكتابة، وextensions.txt وطابور الأفعال بنفس
/// الدلالة المعلنة.
fn write_atomic_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent {
        std::fs::create_dir_all(parent)?;
    }
    let parent = parent.unwrap_or_else(|| Path::new("."));
    #[cfg(unix)]
    let mode = {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .ok()
            .filter(|m| m.is_file())
            .map(|m| (m.permissions().mode() & 0o777) | 0o600)
            .unwrap_or(0o600)
    };
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut tmp = PathBuf::new();
    let mut file = None;
    for _ in 0..100 {
        let salt = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            ^ (std::process::id() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        tmp = parent.join(format!(
            ".onyx-tmp-{}-{}-{salt:x}",
            std::process::id(),
            COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&tmp) {
            Ok(opened) => {
                file = Some(opened);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    let Some(mut file) = file else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "atomic temp name exhausted",
        ));
    };
    let result = (|| -> std::io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(mode))?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return result;
    }
    // مزامنة مجلد الأب أفضل جهد: rename نجح والنية
    // وصلت، ففشلها لا يحوّل النجاح رفضًا كاذبًا.
    if let Ok(dir_file) = std::fs::File::open(parent) {
        let _ = dir_file.sync_all();
    }
    Ok(())
}

/// PINPRRRRR-01: تجسيد alias ملف pin/تفضيلات: رابط
/// صالح إلى ملف آخر أو hardlink مشترك يُستبدل بملف
/// عادي بنفس البايتات حرفيًا قبل أن يقرأه سطح أو
/// يكتبه Chromium من تحتنا، فيبقى الهدف ببايتاته
/// ولا تضيع نية ولا يفسد ملف آخر. رابط مكسور/حلقة/
/// مجلد/FIFO لا يُجسَّد: دلالته المصنّفة (غائب مقروء
/// أو غير مقروء رافض) باقية كما PINPRRRR-01، فلا
/// يتحول غياب إلى ملف فارغ غير مقروء. التجسيد عبر
/// `write_atomic_bytes` فيرث حد المالك 0600
/// (PINPRRRRRR-01). مرآة `MaterializeAliasFile` في
/// المضيف. يرجع هل جُسّد.
fn materialize_alias_file(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let Ok(link_meta) = std::fs::symlink_metadata(path) else {
            return false;
        };
        let alias =
            link_meta.file_type().is_symlink() || (link_meta.is_file() && link_meta.nlink() > 1);
        if !alias {
            return false;
        }
        match read_classified(path) {
            ClassifiedRead::Present(bytes) => write_atomic_bytes(path, &bytes).is_ok(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

/// الملفات الأربعة معًا: Preferences وSecure وlegacy
/// وpending؛ أي alias بين أيٍّ منها وبين ملف آخر
/// يُجسَّد قبل الإقلاع/التبديل/حسم الخروج.
fn materialize_pin_aliases(dir: &Path) -> usize {
    [
        prefs_path(dir),
        secure_prefs_path(dir),
        dir.join("extensions-pinned.txt"),
        dir.join("extensions-pin-pending.txt"),
    ]
    .iter()
    .filter(|path| materialize_alias_file(path))
    .count()
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if ty.is_symlink() {
            // لا اتباع روابط في نسخ ترحيل: فشل معلن.
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "symlink in extension copy",
            ));
        } else if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &target)?;
        } else if ty.is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn chrome_time_now() -> String {
    let unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    ((unix + 11_644_473_600) * 1_000_000).to_string()
}

fn permissions_value(info: &ExtensionInfo) -> Value {
    let scriptable: Vec<String> = info
        .content_scripts
        .iter()
        .flat_map(|cs| cs.matches.iter().cloned())
        .collect();
    serde_json::json!({
        "api": info.permissions,
        "explicit_host": info.host_permissions,
        "manifest_permissions": [],
        "scriptable_host": scriptable,
    })
}

/// تقرير تطبيق الإقلاع بسطور آمنة للسجل (معرّفات
/// وأكواد أسباب فقط، لا مسارات بروفايل).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StartupReport {
    pub migrated: Vec<(String, u64)>,
    pub deduped: usize,
    pub blocked: Vec<(String, &'static str)>,
    pub pending_applied: Vec<(String, String)>,
    pub pending_dropped: usize,
    pub dev_mode_enabled: bool,
    /// pin legacy أُضيف فعلًا إلى تفضيل Chromium عند
    /// الإقلاع (جديد على القائمة؛ PINP-04).
    pub pin_migrated: usize,
    /// نيات pin فعّالة حُسمت في التفضيل عند الإقلاع.
    pub pin_applied: usize,
    /// نيات applied تاريخية سقطت لتفضيل أحدث (PINP-02).
    pub pin_history_dropped: usize,
    /// نيات pin لغير مؤهل سقطت معلنة.
    pub pin_dropped: usize,
    /// أسطر legacy غير مسجلة ذات حضور بقيت ببايتاتها.
    pub pin_legacy_kept: Vec<(String, &'static str)>,
    /// PINPRRR-02: أسطر legacy يتيمة/مكوّن نُظّفت معلنة.
    pub pin_legacy_dropped: Vec<(String, &'static str)>,
    /// مكررات أُزيلت من قائمة تفضيل pin.
    pub pin_pref_deduped: usize,
    /// خردة قائمة تفضيل pin بقيت كما هي معلنة العدد.
    pub pin_pref_garbage: usize,
    /// PINPRR-04: معرّفات يتيمة/غير مؤهلة نُظّفت من
    /// قائمة التفضيل معلنة بمعرّفها وسببها.
    pub pin_pref_dropped: Vec<(String, &'static str)>,
    pub prefs_unreadable: bool,
    /// PINPRRRR-01: ملف pin غير مقروء بخطأ نظام
    /// ملفات؛ حسم pin وحده مرفوض معلن بلا تنظيف أعمى.
    pub pin_files_unreadable: bool,
    /// PINPRRRRR-01: alias (رابط صالح/hardlink) في
    /// ملفات pin/Preferences/Secure جُسّد ببايتاته
    /// قبل CEF فلا يفسد Chromium هدفه من تحتنا.
    pub pin_alias_materialized: usize,
    /// بروفايل تملكه نسخة شغالة: لا كتابة إطلاقًا.
    pub profile_in_use: bool,
}

impl StartupReport {
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!(
            "migrated={} deduped={} blocked={} pending_applied={} pending_dropped={} dev_mode_enabled={} pin_migrated={} pin_applied={} pin_history_dropped={} pin_dropped={} pin_legacy_kept={} pin_legacy_dropped={} pin_pref_deduped={} pin_pref_garbage={} pin_pref_dropped={} prefs_unreadable={} pin_files_unreadable={} pin_alias_materialized={} profile_in_use={}",
            self.migrated.len(),
            self.deduped,
            self.blocked.len(),
            self.pending_applied.len(),
            self.pending_dropped,
            self.dev_mode_enabled as u8,
            self.pin_migrated,
            self.pin_applied,
            self.pin_history_dropped,
            self.pin_dropped,
            self.pin_legacy_kept.len(),
            self.pin_legacy_dropped.len(),
            self.pin_pref_deduped,
            self.pin_pref_garbage,
            self.pin_pref_dropped.len(),
            self.prefs_unreadable as u8,
            self.pin_files_unreadable as u8,
            self.pin_alias_materialized,
            self.profile_in_use as u8,
        )];
        for (id, reason) in &self.pin_legacy_kept {
            out.push(format!("pin_legacy_kept id={id} reason={reason}"));
        }
        for (id, reason) in &self.pin_legacy_dropped {
            out.push(format!("pin_legacy_dropped id={id} reason={reason}"));
        }
        for (id, reason) in &self.pin_pref_dropped {
            out.push(format!("pin_pref_dropped id={id} reason={reason}"));
        }
        for (id, location) in &self.migrated {
            out.push(format!("migrated id={id} location={location}"));
        }
        for (id, reason) in &self.blocked {
            out.push(format!(
                "blocked id={} reason={reason}",
                if id.is_empty() { "-" } else { id }
            ));
        }
        for (action, id) in &self.pending_applied {
            out.push(format!("pending_applied action={action} id={id}"));
        }
        out
    }
}

/// تطبيع مسار وسيط مالك قبل المطابقة الكاملة
/// (EXTURR-06): نسبي يُحلّ من مجلد عمل العملية
/// المالكة، ورابط رمزي و`.` و`//` وشرطات أخيرة
/// تُحلّ قانونيًا، وغير الموجود يُطبَّع معجميًا
/// (`.` تسقط و`..` يصعد) بلا مطابقة جزئية أبدًا.
#[cfg(unix)]
fn normalize_owner_path(raw: &str, owner_cwd: Option<&Path>) -> Option<PathBuf> {
    if raw.is_empty() {
        return None;
    }
    let path = Path::new(raw);
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        owner_cwd?.join(path)
    };
    if let Ok(canon) = std::fs::canonicalize(&absolute) {
        return Some(canon);
    }
    let mut out = PathBuf::new();
    for part in absolute.components() {
        match part {
            std::path::Component::RootDir => out.push("/"),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::Normal(name) => out.push(name),
            std::path::Component::Prefix(prefix) => out.push(prefix.as_os_str()),
        }
    }
    Some(out)
}

/// هل بروفايل Chromium تملكه عملية شغالة أخرى؟
/// قفل المضيف (flock في stage7_host) هو الحارس
/// الأساسي نسخة-لنسخة قبل أي كتابة (EXTU-02)؛ هذا
/// فحص SingletonLock حزام ثانٍ داخل apply_startup
/// نفسه لو استُدعي بلا قفل مضيف أو فوق نسخة قديمة:
/// رابط `hostname-pid` لعملية حية أحد وسائط أمرها
/// مسار البروفايل كاملًا أو قيمة `=مسار` كاملة بعد
/// تطبيع الصيغ المكافئة (EXTUR-06: مطابقة سلسلة
/// جزئية كانت تحجب بروفايل `prof` بعملية على
/// `prof2`؛ EXTURR-06: رابط رمزي/`/.`/`//`/نسبي
/// من مجلد المالك كان لا يُرى). pid معاد استعماله
/// لعملية غريبة لا يحجب.
pub fn profile_owned_by_other(dir: &Path) -> bool {
    #[cfg(unix)]
    {
        let Ok(target) = std::fs::read_link(dir.join("SingletonLock")) else {
            return false;
        };
        let target = target.to_string_lossy().into_owned();
        let Some(pid) = target
            .rsplit('-')
            .next()
            .and_then(|p| p.parse::<u32>().ok())
        else {
            return false;
        };
        if pid == std::process::id() {
            return false;
        }
        let Ok(cmdline) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
            return false;
        };
        let cmdline = String::from_utf8_lossy(&cmdline).into_owned();
        let owner_cwd = std::fs::read_link(format!("/proc/{pid}/cwd")).ok();
        let own_cwd = std::env::current_dir().ok();
        let Some(profile) = normalize_owner_path(&dir.to_string_lossy(), own_cwd.as_deref()) else {
            return false;
        };
        // مطابقة وسيط كامل أو قيمة بعد أول = كاملة،
        // بعد تطبيع كل مرشح؛ prof2/prof.bak/قيمة
        // جزئية لا تطابق أبدًا.
        cmdline.split('\0').any(|arg| {
            let mut values = vec![arg];
            if let Some((_, value)) = arg.split_once('=') {
                values.push(value);
            }
            values.into_iter().any(|value| {
                normalize_owner_path(value, owner_cwd.as_deref())
                    .map(|normalized| normalized == profile)
                    .unwrap_or(false)
            })
        })
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        false
    }
}

/// حذف مجلد تملكه أصلية أُزيلت/رُحّلت دون مسّ
/// ملفات يشير إليها سطر يدوي باقٍ (محظور/غير
/// مرحَّل) داخل الشجرة نفسها (EXTUR-01: إزالة
/// أصلية كانت تحذف `profile/extensions/<id>` كله
/// فتمحو ملفات يدوي محظور بنفس المعرّف ويبقى سطره
/// path-missing). يُحذف فقط ما لا يحتوي مسارًا
/// محميًا؛ المحمي وأسلافه يبقون.
fn remove_dir_protected(target: &Path, protected: &[PathBuf]) {
    let canon = PathBuf::from(canonical_string(target));
    let inside: Vec<&PathBuf> = protected.iter().filter(|p| p.starts_with(&canon)).collect();
    if inside.is_empty() {
        let _ = std::fs::remove_dir_all(target);
        return;
    }
    if inside.iter().any(|p| **p == canon) {
        return; // السطر الباقي يشير للمجلد نفسه.
    }
    let Ok(rd) = std::fs::read_dir(target) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let entry_canon = PathBuf::from(canonical_string(&path));
        let holds_protected = inside.iter().any(|p| p.starts_with(&entry_canon));
        if !holds_protected {
            match entry.file_type() {
                Ok(ty) if ty.is_dir() && !ty.is_symlink() => {
                    let _ = std::fs::remove_dir_all(&path);
                }
                _ => {
                    let _ = std::fs::remove_file(&path);
                }
            }
        } else if entry
            .file_type()
            .map(|ty| ty.is_dir() && !ty.is_symlink())
            .unwrap_or(false)
            && !inside.iter().any(|p| **p == entry_canon)
        {
            remove_dir_protected(&path, protected);
        }
        // محمي نفسه أو رابط إليه: يبقى كما هو.
    }
}

/// ترحيل اليدوي + تطبيق الطابور عند الإقلاع، قبل
/// CefInitialize حصرًا (المضيف يستدعيها غير خاصة فقط
/// وبعد إثبات ملكية البروفايل بقفله). بروفايل مشغول
/// أو فساد Preferences/Secure = لا كتابة إطلاقًا
/// (لا ترحيل ولا طابور ولا حذف) وتقرير معلن.
pub fn apply_startup(dir: &Path) -> StartupReport {
    let mut report = StartupReport::default();
    if profile_owned_by_other(dir) {
        report.profile_in_use = true;
        return report;
    }
    // PINPRRRRR-01: تجسيد alias الملفات الأربعة قبل
    // CEF وقبل أي قراءة، ولو كان الحسم سيعود مبكرًا
    // بلا كتابة: Chromium يملك Preferences/Secure
    // أثناء الجلسة فلا يجوز أن يكتب عبر رابط صالح
    // إلى ملف آخر فيفسده. المحتوى نفسه حرفيًا.
    report.pin_alias_materialized = materialize_pin_aliases(dir);
    let Some(mut prefs) = read_prefs(dir) else {
        report.prefs_unreadable = true;
        return report;
    };
    if secure_owned_ids_checked(dir).is_none() {
        report.prefs_unreadable = true;
        return report;
    }
    let native = native_extensions(dir);
    let plans = manual_plans(dir, &native);
    let pending = read_pending(dir);
    // PINPRRRR-01: ملف pin غير مقروء بخطأ نظام ملفات
    // يرفض حسم pin وحده معلنًا؛ الترحيل اليدوي
    // المستقل يمضي، وقائمة pin لا تُمس ولا تُهيَّأ.
    report.pin_files_unreadable = pin_files_unreadable(dir);
    let legacy_pins = legacy_pinned_ids(dir);
    let pin_pending = read_pin_pending(dir);
    // تفضيل pin غائب يُهيَّأ قائمة فارغة قبل CEF:
    // بدونه لا يسجّل Chromium التفضيل في سياق Alloy
    // (لا ToolbarActionsModel) فلا مزامنة حية لأول pin
    // (مقاس حيًا 255/261 ثم 256/261).
    let pin_pref_absent = prefs
        .get("extensions")
        .and_then(|e| e.get("toolbar"))
        .and_then(|t| t.get("pinned_extensions"))
        .is_none();
    // PINPR-06: خردة قائمة التفضيل أو مكررها وحدهما
    // محفز إقلاع أيضًا؛ العودة المبكرة كانت تتركهما
    // بلا إعلان ولا تنظيف حتى حسم خروج لاحق.
    let raw_pin_list = chromium_pinned_raw(dir);
    let pin_list_dirty = {
        let mut seen: HashSet<&str> = HashSet::new();
        let prefs_settings = prefs
            .get("extensions")
            .and_then(|e| e.get("settings"))
            .and_then(|v| v.as_object());
        let merged = merged_pin_settings(dir, prefs_settings);
        raw_pin_list.iter().any(|entry| {
            !is_chromium_extension_id(entry)
                || !seen.insert(entry.as_str())
                // PINPRR-04: يتيم مزال وحده محفز إقلاع
                // لينظَّف معلنًا لا يبقى بلا سطح.
                || merged
                    .as_ref()
                    .map(|m| pin_ineligible_reason(Some(m), entry).is_some())
                    .unwrap_or(false)
        })
    };
    if plans.is_empty()
        && pending.is_empty()
        && legacy_pins.is_empty()
        && pin_pending.is_empty()
        && (report.pin_files_unreadable || (!pin_pref_absent && !pin_list_dirty))
    {
        return report;
    }
    // نسخ CRX أولًا؛ فشل النسخ يحظر خطته وحدها.
    let mut copy_failed: HashSet<String> = HashSet::new();
    for plan in &plans {
        if plan.status != MigrationStatus::Ready || plan.kind != ManualKind::InternalCopy {
            continue;
        }
        let dest = dir.join("Default").join("Extensions").join(&plan.dest_rel);
        if dest.join("manifest.json").is_file() {
            continue;
        }
        let tmp = dest.with_extension("tmp-onyx-ext");
        let _ = std::fs::remove_dir_all(&tmp);
        let copied = copy_dir_recursive(Path::new(&plan.raw_path), &tmp).and_then(|_| {
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::rename(&tmp, &dest)
        });
        if copied.is_err() {
            let _ = std::fs::remove_dir_all(&tmp);
            copy_failed.insert(plan.native_id.clone());
        }
    }
    let root = prefs.as_object_mut().expect("read_prefs object");
    let extensions = root
        .entry("extensions")
        .or_insert_with(|| Value::Object(Default::default()));
    let Some(extensions) = extensions.as_object_mut() else {
        report.prefs_unreadable = true;
        return report;
    };
    let dev_mode_before = extensions
        .get("ui")
        .and_then(|u| u.get("developer_mode"))
        .and_then(|d| d.as_bool())
        .unwrap_or(false);
    let settings = extensions
        .entry("settings")
        .or_insert_with(|| Value::Object(Default::default()));
    let Some(settings) = settings.as_object_mut() else {
        report.prefs_unreadable = true;
        return report;
    };
    let now = chrome_time_now();
    let mut prefs_changed = false;
    // (مقطع خام ببايتاته ونهايته، مسار يدوي باقٍ) —
    // الثاني يحمي ملفاته من حذف إزالة/ترحيل
    // (EXTUR-01/EXTURR-04).
    let mut kept_manual: Vec<(Vec<u8>, String)> = Vec::new();
    let mut migrated_crx_old: Vec<PathBuf> = Vec::new();
    let mut need_dev_mode = false;
    for plan in &plans {
        // EXTU-04/EXTUR-05: الباقي يُحفظ بمقطعه
        // الحرفي بنهايته لا بصيغة معاد بناؤها.
        let keep_line = (plan.raw_segment.clone(), plan.raw_path.clone());
        match &plan.status {
            MigrationStatus::DuplicateNative => {
                report.deduped += 1;
            }
            MigrationStatus::Blocked(reason) => {
                // مكرر يدوي ثانٍ محظور باقٍ معلن، لا
                // deduped محذوف صامتًا (EXTU-06).
                report.blocked.push((plan.native_id.clone(), reason));
                kept_manual.push(keep_line);
            }
            MigrationStatus::Native => kept_manual.push(keep_line),
            MigrationStatus::Ready => {
                // حزام أخير EXTU-03: إدخال قائم بنفس
                // المعرّف في settings الخام لا يُدهس
                // مهما قالت الخطة.
                if settings.contains_key(&plan.native_id) {
                    report
                        .blocked
                        .push((plan.native_id.clone(), "component-entry-exists"));
                    kept_manual.push(keep_line);
                    continue;
                }
                if copy_failed.contains(&plan.native_id) {
                    report.blocked.push((plan.native_id.clone(), "copy-failed"));
                    kept_manual.push(keep_line);
                    continue;
                }
                let Some(info) = &plan.info else {
                    kept_manual.push(keep_line);
                    continue;
                };
                let manifest_text =
                    std::fs::read_to_string(Path::new(&plan.raw_path).join("manifest.json"))
                        .unwrap_or_default();
                let manifest_value: Value =
                    serde_json::from_str(&manifest_text).unwrap_or(Value::Null);
                let (location, stored_path) = match plan.kind {
                    ManualKind::Unpacked => {
                        need_dev_mode = true;
                        (4u64, canonical_string(Path::new(&plan.raw_path)))
                    }
                    ManualKind::InternalCopy | ManualKind::RegisterDisk => {
                        (1u64, plan.dest_rel.clone())
                    }
                };
                let granted = permissions_value(info);
                let mut entry = serde_json::json!({
                    "active_permissions": granted.clone(),
                    "creation_time": now,
                    "events": [],
                    "first_install_time": now,
                    "from_bookmark": false,
                    "from_webstore": false,
                    "granted_permissions": granted,
                    "incognito": false,
                    "last_update_time": now,
                    "location": location,
                    "manifest": manifest_value,
                    "newAllowFileAccess": false,
                    "path": stored_path,
                    "preferences": {},
                    "regular_only": true,
                    "was_installed_by_default": false,
                    "was_installed_by_oem": false,
                });
                if !info.enabled {
                    // تعطيل Chromium الحقيقي disable_reasons
                    // [1] (DISABLE_USER_ACTION) لا state؛
                    // state=0 وحده يتجاهله ويعيد التفعيل
                    // (ثبت حيًا في مجس التوحيد).
                    entry["disable_reasons"] = serde_json::json!([1]);
                }
                settings.insert(plan.native_id.clone(), entry);
                prefs_changed = true;
                report.migrated.push((plan.native_id.clone(), location));
                if plan.kind == ManualKind::InternalCopy {
                    migrated_crx_old.push(dir.join("extensions").join(&plan.native_id));
                }
            }
        }
    }
    // الطابور بعد الترحيل/إزالة التكرار حتى لا يُبعث
    // محذوف من إدخال يدوي مكرر. تغيّرت الحالة في
    // المدير الأصلي منذ الطابور = سقوطه لنية أحدث.
    let mut removed_dirs: Vec<PathBuf> = Vec::new();
    let mut removed_ids: Vec<String> = Vec::new();
    for p in &pending {
        let Some(entry) = settings.get(&p.id).cloned() else {
            report.pending_dropped += 1;
            continue;
        };
        // طابور مزروع على مكوّن/Secure لا يُطبَّق.
        if matches!(
            entry.get("location").and_then(|l| l.as_u64()),
            Some(5) | Some(10)
        ) || secure_owned_ids(dir).contains(&p.id)
            || is_builtin_component_id(&p.id)
        {
            report.pending_dropped += 1;
            continue;
        }
        let dev_now = dev_mode_before || need_dev_mode;
        if entry_enabled_dev(&entry, dev_now) != p.expected_enabled {
            report.pending_dropped += 1;
            continue;
        }
        match p.action.as_str() {
            "disable" => {
                if let Some(e) = settings.get_mut(&p.id).and_then(|v| v.as_object_mut()) {
                    e.remove("state");
                    let mut reasons: Vec<Value> = e
                        .get("disable_reasons")
                        .and_then(|v| v.as_array())
                        .cloned()
                        .unwrap_or_default();
                    if !reasons.iter().any(|r| r.as_u64() == Some(1)) {
                        reasons.push(Value::from(1));
                    }
                    e.insert("disable_reasons".into(), Value::Array(reasons));
                }
                prefs_changed = true;
                report
                    .pending_applied
                    .push((p.action.clone(), p.id.clone()));
            }
            "enable" => {
                if entry.get("location").and_then(|l| l.as_u64()) == Some(4) {
                    need_dev_mode = true;
                }
                if let Some(e) = settings.get_mut(&p.id).and_then(|v| v.as_object_mut()) {
                    e.remove("state");
                    // إزالة سبب فعل المستخدم وحده؛ أسباب
                    // أخرى (أذونات/سلامة) تبقى معطلة بصدق.
                    let reasons: Vec<Value> = e
                        .get("disable_reasons")
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .filter(|r| r.as_u64() != Some(1))
                                .cloned()
                                .collect()
                        })
                        .unwrap_or_default();
                    if reasons.is_empty() {
                        e.remove("disable_reasons");
                    } else {
                        e.insert("disable_reasons".into(), Value::Array(reasons));
                    }
                }
                prefs_changed = true;
                report
                    .pending_applied
                    .push((p.action.clone(), p.id.clone()));
            }
            "remove" => {
                let location = entry.get("location").and_then(|l| l.as_u64());
                settings.remove(&p.id);
                prefs_changed = true;
                removed_ids.push(p.id.clone());
                // داخلية/متجر: ملفاتها داخل Default/Extensions
                // تُحذف؛ unpacked مصدرها ملك المستخدم لا يُمس.
                if location != Some(4) {
                    removed_dirs.push(dir.join("Default").join("Extensions").join(&p.id));
                }
                removed_dirs.push(dir.join("extensions").join(&p.id));
                report
                    .pending_applied
                    .push((p.action.clone(), p.id.clone()));
            }
            _ => report.pending_dropped += 1,
        }
    }
    // لقطة settings بعد الترحيل/الطابور لأهلية pin
    // وأسباب عدمها (آخر استعمال قبل اقتراض extensions).
    // PINPRR-04: أهلية pin من سجلي Chromium معًا فلا
    // يُنظَّف معرّف مسجل في Secure وحده كأنه مزال.
    let pin_settings = merged_pin_settings(dir, Some(settings)).unwrap_or_else(|| settings.clone());
    if need_dev_mode {
        let ui = extensions
            .entry("ui")
            .or_insert_with(|| Value::Object(Default::default()));
        if let Some(ui) = ui.as_object_mut() {
            if ui.get("developer_mode").and_then(|v| v.as_bool()) != Some(true) {
                ui.insert("developer_mode".into(), Value::Bool(true));
                prefs_changed = true;
                report.dev_mode_enabled = true;
            }
        }
    }
    // CORE-EXT-PIN-POPUP + PINP-02/04: حسم pin في
    // تفضيل Chromium نفسه قبل CEF بمنطق الخروج نفسه
    // (resolve_pin): legacy المؤهل يُستورد ويُعدّ
    // جديدُه فقط، وغير المؤهل يبقى ببايتاته معلنًا،
    // والنية الفعّالة تغلب، وapplied التاريخي لا
    // يُفرض فوق تفضيل أحدث، وخردة القائمة تبقى
    // ومكررها يُزال، والمزالة تخرج من القائمة.
    let pin_resolved = if report.pin_files_unreadable {
        // لا حسم pin أعمى فوق ملف غير مقروء: القائمة
        // والملفات كما هي، والإعلان في التقرير.
        PinResolve::default()
    } else {
        let raw_list = chromium_pinned_raw(dir);
        let presence = pin_presence_classification(dir);
        let resolved = resolve_pin(
            &raw_list,
            &legacy_pins,
            &pin_pending,
            &removed_ids,
            &PinResolveContext {
                prefs_mtime: prefs_mtime_ms(dir),
                now_ms: now_ms(),
                legacy_present: &presence.valid,
                legacy_invalid: &presence.invalid,
            },
            |id| pin_ineligible_reason(Some(&pin_settings), id),
        );
        report.pin_migrated = resolved.migrated;
        report.pin_applied = resolved.applied;
        report.pin_history_dropped = resolved.history_dropped;
        report.pin_dropped = resolved.dropped;
        report.pin_legacy_kept = resolved.legacy_kept.clone();
        report.pin_legacy_dropped = resolved.legacy_dropped.clone();
        report.pin_pref_deduped = resolved.pref_deduped;
        report.pin_pref_garbage = resolved.pref_garbage;
        report.pin_pref_dropped = resolved.pref_dropped.clone();
        if resolved.list != raw_list || pin_pref_absent {
            let toolbar = extensions
                .entry("toolbar")
                .or_insert_with(|| Value::Object(Default::default()));
            if let Some(toolbar) = toolbar.as_object_mut() {
                toolbar.insert(
                    "pinned_extensions".into(),
                    Value::Array(resolved.list.iter().cloned().map(Value::String).collect()),
                );
                prefs_changed = true;
            }
        }
        resolved
    };
    // إزالة أصلية لا تحذف إدخالًا يدويًا محظورًا بنفس
    // المعرّف ولا ملفاته (EXTU-04/EXTUR-01): يبقى
    // ببطاقته، وقد يرحَّل عند إقلاع لاحق بعد زوال
    // التصادم.
    if prefs_changed {
        let text = serde_json::to_string(&prefs).unwrap_or_default();
        if write_atomic(&prefs_path(dir), &text).is_err() {
            // فشل كتابة السجل: لا حذف يدوي ولا طابور،
            // والنسخ القرصية يتيمة معلنة في التقرير.
            report.blocked.push((String::new(), "prefs-write-failed"));
            report.migrated.clear();
            report.pending_applied.clear();
            report.pin_migrated = 0;
            report.pin_applied = 0;
            report.pin_history_dropped = 0;
            report.pin_dropped = 0;
            report.pin_legacy_kept.clear();
            report.pin_legacy_dropped.clear();
            report.pin_pref_deduped = 0;
            report.pin_pref_garbage = 0;
            report.pin_pref_dropped.clear();
            report.dev_mode_enabled = false;
            return report;
        }
    }
    // extensions.txt يعكس الباقي المحظور ببايتاته
    // ونهاياته، ولا إعادة كتابة أصلًا إن لم يتغير شيء.
    let kept_segments: Vec<Vec<u8>> = kept_manual.iter().map(|(seg, _)| seg.clone()).collect();
    if kept_segments != manual_raw_segments(dir) {
        let _ = write_raw_segments(&dir.join("extensions.txt"), &kept_segments);
    }
    // EXTUR-01: حذف ما تملكه الأصلية/المرحَّلة فقط؛
    // ملفات سطر يدوي باقٍ داخل الشجرة لا تُمس.
    let protected: Vec<PathBuf> = kept_manual
        .iter()
        .filter(|(_, path)| !path.is_empty())
        .map(|(_, path)| PathBuf::from(canonical_string(Path::new(path))))
        .collect();
    for old in migrated_crx_old {
        remove_dir_protected(&old, &protected);
    }
    for d in removed_dirs {
        remove_dir_protected(&d, &protected);
    }
    // CORE-EXT-PIN-POPUP + PINP-04: أسطر legacy
    // المؤهلة حُسمت في التفضيل فتخرج (والمزالة
    // معها)، وغير المؤهلة والخردة تبقى ببايتاتها؛
    // ونيات pin المفهومة حُسمت بعدّادات معلنة فتخرج
    // وخردتها تبقى. لا حذف قبل نجاح كتابة التفضيل
    // أعلاه (فشلها يرجع قبل هنا).
    if !report.pin_files_unreadable && (!legacy_pins.is_empty() || !removed_ids.is_empty()) {
        let kept_ids: HashSet<String> = pin_resolved
            .legacy_kept
            .iter()
            .map(|(id, _)| id.clone())
            .collect();
        cleanup_legacy_file(dir, &kept_ids, &removed_ids);
    }
    if !report.pin_files_unreadable && !pin_pending.is_empty() {
        cleanup_pending_file(dir);
    }
    if !pending.is_empty() {
        // أسطر طابور غير مفهومة تبقى ببايتاتها؛
        // الصالحة طُبّقت/سقطت بعدّاد معلن فتخرج.
        let pending_path = dir.join("extensions-pending.txt");
        let kept_pending: Vec<Vec<u8>> = read_raw_segments(&pending_path)
            .into_iter()
            .filter(|segment| {
                std::str::from_utf8(segment_content(segment))
                    .ok()
                    .map(|line| {
                        let f: Vec<&str> = line.split('\t').collect();
                        !(f.len() == 3
                            && matches!(f[0], "disable" | "enable" | "remove")
                            && is_chromium_extension_id(f[1]))
                    })
                    .unwrap_or(true)
            })
            .collect();
        if kept_pending.is_empty() {
            let _ = std::fs::remove_file(&pending_path);
        } else {
            let _ = write_raw_segments(&pending_path, &kept_pending);
        }
    }
    report
}

#[cfg(test)]
mod bridge_tests {
    use super::*;

    // معرّف مكوّن Brave المدمج من جدول الأصل المترجم.
    const BRAVE_COMPONENT: &str = "mnojpmjdmbbfmejpflffifhffcmidifd";

    fn ext(id: &str) -> ExtensionInfo {
        ExtensionInfo {
            id: id.into(),
            name: "x".into(),
            version: "1".into(),
            manifest_version: 3,
            description: String::new(),
            permissions: vec!["storage".into()],
            host_permissions: Vec::new(),
            content_scripts: vec![ContentScript {
                matches: vec!["<all_urls>".into()],
                exclude_matches: Vec::new(),
                js_files: vec!["c.js".into()],
                css_files: Vec::new(),
                run_at: "document_start".into(),
                all_frames: true,
            }],
            has_background: false,
            has_popup: false,
            path: "/tmp/x".into(),
            enabled: true,
            manifest_hash: String::new(),
        }
    }

    #[test]
    fn builtin_component_protected_from_user_registry() {
        let builtin = ext(BRAVE_COMPONENT);
        assert_eq!(builtin.id_class(), ExtensionIdClass::BraveComponent);
        assert!(builtin.is_builtin_component());
        let mut reg = ExtensionRegistry::default();
        // لا يدخل سجل unpacked أصلًا، والرفض معلن بسبب
        // صريح لا نجاح مبتلع (LINK-07): الواجهة تعلن
        // هذا الرفض بدل «ثُبّتت الإضافة».
        assert_eq!(
            reg.install(builtin.clone()),
            Err(ExtensionError::BuiltinComponent)
        );
        assert!(!reg.install_checked(builtin.clone()));
        assert!(reg.items.is_empty());
        // ولو وُجد في القائمة (تحميل قديم) لا حذف/تعطيل/حقن.
        reg.items.push(builtin);
        assert!(!reg.set_enabled(BRAVE_COMPONENT, false));
        assert!(!reg.remove(BRAVE_COMPONENT));
        assert!(reg.scripts_for_url("https://a.example/").is_empty());
        // إضافة مستخدم عادية تعمل كما قبل.
        let user = ext("abcdefghijklmnopabcdefghijklmnop");
        assert_eq!(user.id_class(), ExtensionIdClass::UserExtension);
        assert!(reg.install_checked(user));
        assert_eq!(reg.scripts_for_url("https://a.example/").len(), 1);
    }

    #[test]
    fn malware_sweep_guard_blocks_early_sweep() {
        let mut reg = ExtensionRegistry::default();
        assert_eq!(reg.install(ext("abcdefghijklmnopabcdefghijklmnop")), Ok(()));
        let listed = vec!["abcdefghijklmnopabcdefghijklmnop".to_string()];
        // قاعدة Safe Browsing غير جاهزة: لا مسح ولا تعطيل.
        assert!(reg.sweep_malware_blocklist(false, true, &listed).is_empty());
        assert!(reg.items[0].enabled);
        // بلا خدمة إضافات: لا مسح.
        assert!(reg.sweep_malware_blocklist(true, false, &listed).is_empty());
        assert!(reg.items[0].enabled);
        // جاهز: يعطّل المدرجة ويعلنها.
        assert_eq!(reg.sweep_malware_blocklist(true, true, &listed), listed);
        assert!(!reg.items[0].enabled);
    }

    #[test]
    fn brave_api_permissions_and_component_update() {
        let mut e = ext("abcdefghijklmnopabcdefghijklmnop");
        e.permissions = vec!["tabs".into(), "braveTheme".into(), "webDiscovery".into()];
        assert!(brave_api_feature("braveTheme").is_some());
        assert!(brave_api_feature("tabs").is_none());
        let on_stable = brave_api_permissions(&e, "stable");
        assert!(on_stable.contains(&"braveTheme".to_string()));
        assert!(!on_stable.contains(&"tabs".to_string()));
        assert_eq!(
            ALLOW_BRAVE_COMPONENT_UPDATE_SWITCH,
            "allow-brave-component-update"
        );
        assert!(!component_update_may_run(true, false));
        assert!(component_update_may_run(true, true));
        assert!(component_update_may_run(false, false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{
        "manifest_version": 3,
        "name": "Onyx Test Blocker",
        "version": "1.2",
        "description": "test",
        "permissions": ["storage", "tabs"],
        "host_permissions": ["*://*/*"],
        "background": {"service_worker": "bg.js"},
        "action": {"default_popup": "pop.html"},
        "content_scripts": [{
            "matches": ["*://*.example.com/*"],
            "js": ["content.js"],
            "run_at": "document_start"
        }]
    }"#;

    #[test]
    fn parse_and_registry_and_injection_selection() {
        let ext = parse_manifest(MANIFEST, "/tmp/ext1").unwrap();
        assert_eq!(ext.id.len(), 32);
        assert!(ext.id.chars().all(|c| ('a'..='p').contains(&c)));
        assert!(ext.has_background && ext.has_popup);
        assert_eq!(sensitive_permissions(&ext), vec!["tabs", "all_sites"]);
        let mut reg = ExtensionRegistry::default();
        assert_eq!(reg.install(ext.clone()), Ok(()));
        assert_eq!(
            reg.scripts_for_url("https://www.example.com/page"),
            vec![("/tmp/ext1".to_string(), "content.js".to_string())]
        );
        assert!(reg.scripts_for_url("https://other.org/").is_empty());
        assert!(reg.set_enabled(&ext.id, false));
        assert!(reg.scripts_for_url("https://www.example.com/").is_empty());
        let round = ExtensionRegistry::parse_paths(&reg.serialize());
        assert_eq!(round, vec![("/tmp/ext1".to_string(), false)]);
        assert!(reg.remove(&ext.id));
    }

    #[test]
    fn manifest_validation_and_mv2_hosts() {
        assert_eq!(
            parse_manifest(r#"{"manifest_version":1,"name":"x"}"#, "/p"),
            Err(ExtensionError::UnsupportedManifestVersion(1))
        );
        let mv2 = parse_manifest(
            r#"{"manifest_version":2,"name":"x","permissions":["tabs","https://*/*"]}"#,
            "/p",
        )
        .unwrap();
        assert_eq!(mv2.permissions, vec!["tabs"]);
        assert_eq!(mv2.host_permissions, vec!["https://*/*"]);
        assert!(parse_manifest("not json", "/p").is_err());
    }

    #[test]
    fn match_patterns() {
        assert!(match_pattern_matches(
            "*://*.example.com/*",
            "https://a.example.com/x"
        ));
        assert!(match_pattern_matches(
            "*://*.example.com/*",
            "http://example.com/"
        ));
        assert!(!match_pattern_matches(
            "*://*.example.com/*",
            "https://badexample.com/"
        ));
        assert!(match_pattern_matches("<all_urls>", "https://x.org/"));
        assert!(!match_pattern_matches("https://x.org/*", "http://x.org/"));
        // S45-09: منفذ في النمط، query في الرابط، * وسط المسار.
        assert!(match_pattern_matches(
            "https://x.org:8443/a/*/c",
            "https://x.org:8443/a/b/c?z=1"
        ));
        assert!(match_pattern_matches(
            "https://x.org/exact",
            "https://x.org/exact?q=1"
        ));
        assert!(!match_pattern_matches(
            "https://x.org/a/*/c",
            "https://x.org/a/b/d"
        ));
    }
}

#[cfg(test)]
mod unify_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_profile(tag: &str) -> PathBuf {
        let n = SEQ.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("onyx-ext-unify-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_ext(dir: &Path, name: &str, version: &str) -> String {
        std::fs::create_dir_all(dir).unwrap();
        let manifest = format!(
            r#"{{"manifest_version":3,"name":"{name}","version":"{version}","description":"d","content_scripts":[{{"matches":["http://127.0.0.1/*"],"js":["content.js"]}}]}}"#
        );
        std::fs::write(dir.join("manifest.json"), &manifest).unwrap();
        std::fs::write(dir.join("content.js"), "void 0;").unwrap();
        Sha256::digest(manifest.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    fn seed_prefs(dir: &Path, settings: Value) {
        std::fs::create_dir_all(dir.join("Default")).unwrap();
        let prefs = serde_json::json!({"extensions": {"settings": settings}});
        std::fs::write(prefs_path(dir), prefs.to_string()).unwrap();
    }

    #[test]
    fn native_reads_chromium_registry_state_and_excludes_components() {
        let dir = temp_profile("native");
        let store_id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let off_id = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let pdf_id = "mhjfbmdgcfjbbpaeojofohoefgiehjai";
        seed_prefs(
            &dir,
            serde_json::json!({
                store_id: {"location": 1, "path": format!("{store_id}/2.0_0"),
                    "from_webstore": true,
                    "manifest": {"manifest_version": 3, "name": "Store Ext", "version": "2.0"}},
                off_id: {"location": 4, "path": "/tmp/off-ext", "state": 0,
                    "manifest": {"manifest_version": 3, "name": "Off Ext", "version": "1.0"}},
                pdf_id: {"location": 5, "path": "/opt/pdf",
                    "manifest": {"manifest_version": 3, "name": "PDF", "version": "1"}},
            }),
        );
        // قرصية يتيمة بلا تسجيل.
        let orphan = dir.join("Default/Extensions/cccccccccccccccccccccccccccccccc/1.0_0");
        write_ext(&orphan, "Orphan", "1.0");
        let native = native_extensions(&dir);
        assert_eq!(native.len(), 3, "{native:?}");
        let store = native.iter().find(|e| e.id == store_id).unwrap();
        assert!(store.enabled && store.registered && store.from_webstore);
        assert_eq!(store.location, Some(1));
        let off = native.iter().find(|e| e.id == off_id).unwrap();
        assert!(!off.enabled && off.location == Some(4));
        let orphan_e = native
            .iter()
            .find(|e| e.name == "Orphan")
            .expect("orphan shown declared");
        assert!(!orphan_e.registered && !orphan_e.enabled);
        assert_eq!(
            orphan_e.migration,
            MigrationStatus::Blocked("disk-orphan-not-registered")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn seed_pin_native(dir: &Path, id: &str, pinned: Option<Value>) {
        std::fs::create_dir_all(dir.join("Default")).unwrap();
        let mut extensions = serde_json::json!({"settings": {
            id: {"location": 1, "path": format!("{id}/1.0_0"),
                "manifest": {"manifest_version": 3, "name": "Pin Ext", "version": "1.0"}},
        }});
        if let Some(pinned) = pinned {
            extensions["toolbar"] = serde_json::json!({"pinned_extensions": pinned});
        }
        let prefs = serde_json::json!({"extensions": extensions});
        std::fs::write(prefs_path(dir), prefs.to_string()).unwrap();
    }

    #[test]
    fn pin_effective_from_chromium_pref_pending_and_legacy() {
        let dir = temp_profile("pin-effective");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let b = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        seed_pin_native(&dir, a, Some(serde_json::json!([a])));
        // تفضيل Chromium وحده يظهر مثبّتًا (تغيير المدير
        // الأصلي ينعكس عندنا).
        assert!(pinned_extension_ids(&dir).contains(a));
        // نية إلغاء مطابَقة تغلب التفضيل قبل حسم الملف.
        assert_eq!(queue_pin_toggle(&dir, a), Ok(false));
        assert!(!pinned_extension_ids(&dir).contains(a));
        // PINPR-06: legacy غير المسجل لا يدخل مجموعة
        // سطح pin الداخلية (سطره يبقى معلنًا عند الحسم
        // لا حالة pin)، وخردته لا حالة لها.
        std::fs::write(
            dir.join("extensions-pinned.txt"),
            format!("{b}\nnot-an-id\n"),
        )
        .unwrap();
        assert!(!pinned_extension_ids(&dir).contains(b));
        // غير مسجلة/غير صالحة مرفوضة معلنة.
        assert_eq!(
            queue_pin_toggle(&dir, b),
            Err("native-extension-not-registered")
        );
        assert_eq!(queue_pin_toggle(&dir, "zz"), Err("invalid-native-action"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pin_startup_imports_legacy_pending_wins_garbage_kept() {
        let dir = temp_profile("pin-startup");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        seed_pin_native(&dir, a, None);
        let legacy = format!("junk-line\r\n{a}\r\n{a}\nunterminated-junk");
        std::fs::write(dir.join("extensions-pinned.txt"), &legacy).unwrap();
        // نية إلغاء أحدث من legacy: لا يُبعث pin عند الإقلاع.
        std::fs::write(dir.join("extensions-pin-pending.txt"), format!("{a}\t0\n")).unwrap();
        let report = apply_startup(&dir);
        // PINP-04: سطرا legacy لنفس المعرّف استيراد
        // فعلي واحد؛ العدّاد يطابق المضاف لا الأسطر.
        assert_eq!(report.pin_migrated, 1, "{report:?}");
        assert_eq!(report.pin_applied, 1, "{report:?}");
        assert!(chromium_pinned_ids(&dir).is_empty());
        assert_eq!(
            std::fs::read(dir.join("extensions-pinned.txt")).unwrap(),
            b"junk-line\r\nunterminated-junk"
        );
        assert!(!dir.join("extensions-pin-pending.txt").exists());
        // بلا نية: legacy يُستورد إلى التفضيل ويبقى بعدها.
        std::fs::write(dir.join("extensions-pinned.txt"), format!("{a}\n")).unwrap();
        let report = apply_startup(&dir);
        assert_eq!(report.pin_migrated, 1, "{report:?}");
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        assert!(pinned_extension_ids(&dir).contains(a));
        assert_eq!(
            std::fs::read(dir.join("extensions-pinned.txt")).unwrap(),
            b""
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pin_bad_toolbar_shape_is_unreadable_no_queue() {
        let dir = temp_profile("pin-shape");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        seed_pin_native(&dir, a, Some(serde_json::json!("junk")));
        assert!(ext_prefs_unreadable(&dir));
        assert_eq!(queue_pin_toggle(&dir, a), Err("prefs-unreadable"));
        let report = apply_startup(&dir);
        assert!(report.prefs_unreadable && report.pin_migrated == 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinp02_applied_history_never_overrides_newer_native() {
        let dir = temp_profile("pinp02-applied");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        // فكّ أصلي أحدث: تفضيل فارغ + applied تثبيت قديم
        // الصيغة لا يُبعث عند الإقلاع ولا الخروج ولا الأسطح.
        seed_pin_native(&dir, a, Some(serde_json::json!([])));
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{a}\t1\tapplied\n"),
        )
        .unwrap();
        assert!(!pinned_extension_ids(&dir).contains(a));
        let report = apply_startup(&dir);
        assert_eq!(report.pin_history_dropped, 1, "{report:?}");
        assert_eq!(report.pin_applied, 0, "{report:?}");
        assert!(chromium_pinned_ids(&dir).is_empty());
        assert!(!dir.join("extensions-pin-pending.txt").exists());
        // تثبيت أصلي أحدث: تفضيل [a] + applied إلغاء.
        seed_pin_native(&dir, a, Some(serde_json::json!([a])));
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{a}\t0\tapplied\n"),
        )
        .unwrap();
        assert!(pinned_extension_ids(&dir).contains(a));
        let resolved = apply_pin_at_shutdown(&dir).unwrap();
        assert_eq!(resolved.history_dropped, 1, "{resolved:?}");
        assert_eq!(resolved.applied, 0, "{resolved:?}");
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        // applied بختم أقدم من ملف التفضيل: تاريخي كذلك.
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{a}\t0\tapplied\t1\n"),
        )
        .unwrap();
        let report = apply_startup(&dir);
        assert_eq!(report.pin_history_dropped, 1, "{report:?}");
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        // applied بختم أحدث من الملف: تطبيق حي لم يُلتزم
        // بعد فيُحسم في الملف (انهيار قبل الالتزام).
        seed_pin_native(&dir, a, Some(serde_json::json!([])));
        let future = prefs_mtime_ms(&dir) + 60_000;
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{a}\t1\tapplied\t{future}\n"),
        )
        .unwrap();
        assert!(pinned_extension_ids(&dir).contains(a));
        let report = apply_startup(&dir);
        assert_eq!(report.pin_applied, 1, "{report:?}");
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        // النية المعلقة ما زالت تُطبق باتجاهيها.
        std::fs::write(dir.join("extensions-pin-pending.txt"), format!("{a}\t0\n")).unwrap();
        let resolved = apply_pin_at_shutdown(&dir).unwrap();
        assert_eq!(resolved.applied, 1, "{resolved:?}");
        assert!(chromium_pinned_ids(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinp03_shutdown_refuses_corrupt_secure_like_startup() {
        let dir = temp_profile("pinp03-secure");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        seed_pin_native(&dir, a, Some(serde_json::json!([])));
        std::fs::write(dir.join("extensions-pin-pending.txt"), format!("{a}\t1\n")).unwrap();
        std::fs::write(dir.join("extensions-pinned.txt"), format!("{a}\n")).unwrap();
        std::fs::write(secure_prefs_path(&dir), "{corrupt").unwrap();
        let prefs_before = std::fs::read(prefs_path(&dir)).unwrap();
        // الخروج: لا كتابة ولا حذف نية/legacy.
        assert_eq!(apply_pin_at_shutdown(&dir), Err("prefs-unreadable"));
        assert_eq!(std::fs::read(prefs_path(&dir)).unwrap(), prefs_before);
        assert_eq!(
            std::fs::read_to_string(dir.join("extensions-pin-pending.txt")).unwrap(),
            format!("{a}\t1\n")
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("extensions-pinned.txt")).unwrap(),
            format!("{a}\n")
        );
        // الإقلاع بالحالة نفسها: الرفض نفسه.
        let report = apply_startup(&dir);
        assert!(
            report.prefs_unreadable && report.pin_applied == 0,
            "{report:?}"
        );
        assert_eq!(std::fs::read(prefs_path(&dir)).unwrap(), prefs_before);
        assert!(dir.join("extensions-pin-pending.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinp04_pref_garbage_kept_dup_removed_legacy_ineligible_kept() {
        let dir = temp_profile("pinp04-garbage");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let b = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let c = "cccccccccccccccccccccccccccccccc";
        // خردة قائمة التفضيل + مكرر، وlegacy غير مسجل
        // ومكوّن location=5، ونية تثبيت مؤهلة ثانية
        // تحتاج تسجيل b: يُزرع في settings يدويًا.
        seed_pin_native(&dir, a, Some(serde_json::json!(["not-an-id", a, a])));
        let mut prefs = read_prefs(&dir).unwrap();
        prefs["extensions"]["settings"][b] = serde_json::json!({
            "location": 1, "path": format!("{b}/1.0_0"),
            "manifest": {"manifest_version": 3, "name": "B", "version": "1.0"}});
        prefs["extensions"]["settings"][c] = serde_json::json!({
            "location": 5, "path": format!("{c}/1.0_0"),
            "manifest": {"manifest_version": 3, "name": "C", "version": "1.0"}});
        std::fs::write(prefs_path(&dir), prefs.to_string()).unwrap();
        let d = "dddddddddddddddddddddddddddddddd";
        let legacy = format!("{d}\r\n{c}\n");
        std::fs::write(dir.join("extensions-pinned.txt"), &legacy).unwrap();
        std::fs::write(dir.join("extensions-pin-pending.txt"), format!("{b}\t1\n")).unwrap();
        let report = apply_startup(&dir);
        // لا استيراد فعلي: غير المؤهل لا يُعدّ مستوردًا.
        assert_eq!(report.pin_migrated, 0, "{report:?}");
        assert_eq!(report.pin_applied, 1, "{report:?}");
        assert_eq!(report.pin_pref_deduped, 1, "{report:?}");
        assert_eq!(report.pin_pref_garbage, 1, "{report:?}");
        // PINPRRR-02: يتيم legacy بلا حضور ومكوّن
        // يُنظَّفان معلنين كما يتيم التفضيل لا يبقيان.
        assert!(report.pin_legacy_kept.is_empty(), "{report:?}");
        assert_eq!(
            report.pin_legacy_dropped,
            vec![
                (d.to_string(), "not-registered"),
                (c.to_string(), "component-location")
            ],
            "{report:?}"
        );
        // الخردة باقية، المكرر مزال، b أُضيف.
        assert_eq!(
            chromium_pinned_raw(&dir),
            vec!["not-an-id".to_string(), a.to_string(), b.to_string()],
            "prefs file: {}",
            std::fs::read_to_string(prefs_path(&dir)).unwrap()
        );
        // أسطر اليتيم/المكوّن خرجت من ملف legacy.
        assert_eq!(
            std::fs::read(dir.join("extensions-pinned.txt")).unwrap(),
            b""
        );
        let _ = legacy;
        // إقلاع ثانٍ: لا انجراف ولا عدّ استيراد وهمي
        // ولا تنظيف مكرر.
        let again = apply_startup(&dir);
        assert_eq!(again.pin_migrated, 0, "{again:?}");
        assert!(again.pin_legacy_kept.is_empty(), "{again:?}");
        assert!(again.pin_legacy_dropped.is_empty(), "{again:?}");
        assert_eq!(
            std::fs::read(dir.join("extensions-pinned.txt")).unwrap(),
            b""
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinp01_decoy_pinned_extensions_elsewhere_ignored() {
        let dir = temp_profile("pinp01-decoy");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let b = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        seed_pin_native(&dir, a, Some(serde_json::json!([a])));
        // decoy قبل المسار الحقيقي وبعده وداخل كائن آخر
        // وداخل وصف manifest: القراءة بالمسار وحده.
        let mut prefs = read_prefs(&dir).unwrap();
        prefs["aaa_decoy"] = serde_json::json!({"pinned_extensions": []});
        prefs["extensions"]["other"] = serde_json::json!({"toolbar": {"pinned_extensions": [b]}});
        prefs["zzz_decoy"] = serde_json::json!({"pinned_extensions": [b]});
        prefs["extensions"]["settings"][a]["manifest"]["description"] =
            serde_json::json!("\"pinned_extensions\": []");
        std::fs::write(prefs_path(&dir), prefs.to_string()).unwrap();
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        assert!(pinned_extension_ids(&dir).contains(a));
        assert!(!pinned_extension_ids(&dir).contains(b));
        // التبديل التالي يفكّ المثبّتة فعلًا لا يثبّتها.
        assert_eq!(queue_pin_toggle(&dir, a), Ok(false));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinpr02_json_semantics_matrix_rust_side() {
        // مصفوفة مشتركة مع وحدة C++ (test-pinpr-json-unit.cc):
        // آخر مفتاح مكرر يغلب في كل مستوى، وUTF-8 فاسد
        // وبديل وحيد وعمق فوق 100 غير مقروءة في الطرفين.
        let dir = temp_profile("pinpr02-matrix");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let settings = format!(
            r#"{{"{a}":{{"location":1,"path":"{a}/1.0_0","manifest":{{"manifest_version":3,"name":"A","version":"1.0"}}}}}}"#
        );
        let write = |text: &[u8]| {
            std::fs::create_dir_all(dir.join("Default")).unwrap();
            std::fs::write(prefs_path(&dir), text).unwrap();
        };
        // تكرار extensions آخره بلا pin: قائمة الأول لا تُقرأ.
        write(
            format!(
                r#"{{"extensions":{{"settings":{settings},"toolbar":{{"pinned_extensions":["{a}"]}}}},"extensions":{{"settings":{settings}}}}}"#
            )
            .as_bytes(),
        );
        assert!(!ext_prefs_unreadable(&dir));
        assert!(chromium_pinned_ids(&dir).is_empty());
        // تكرار extensions آخره بـpin: هو الذي يغلب.
        write(
            format!(
                r#"{{"extensions":{{"settings":{settings}}},"extensions":{{"settings":{settings},"toolbar":{{"pinned_extensions":["{a}"]}}}}}}"#
            )
            .as_bytes(),
        );
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        // تكرار toolbar آخره بلا pin.
        write(
            format!(
                r#"{{"extensions":{{"settings":{settings},"toolbar":{{"pinned_extensions":["{a}"]}},"toolbar":{{}}}}}}"#
            )
            .as_bytes(),
        );
        assert!(!ext_prefs_unreadable(&dir));
        assert!(chromium_pinned_ids(&dir).is_empty());
        // تكرار toolbar ثانيه نص: شكل غير متوقع.
        write(
            format!(
                r#"{{"extensions":{{"settings":{settings},"toolbar":{{"pinned_extensions":["{a}"]}},"toolbar":"junk"}}}}"#
            )
            .as_bytes(),
        );
        assert!(ext_prefs_unreadable(&dir));
        // تكرار pinned_extensions آخره يغلب باتجاهين.
        write(
            format!(
                r#"{{"extensions":{{"settings":{settings},"toolbar":{{"pinned_extensions":["{a}"],"pinned_extensions":[]}}}}}}"#
            )
            .as_bytes(),
        );
        assert!(chromium_pinned_ids(&dir).is_empty());
        write(
            format!(
                r#"{{"extensions":{{"settings":{settings},"toolbar":{{"pinned_extensions":[],"pinned_extensions":["{a}"]}}}}}}"#
            )
            .as_bytes(),
        );
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        // UTF-8 فاسد داخل سلسلة.
        let mut bad = format!(
            r#"{{"extensions":{{"settings":{settings},"toolbar":{{"pinned_extensions":["{a}"]}}}},"x":""#
        )
        .into_bytes();
        bad.extend_from_slice(&[0xff, 0xfe]);
        bad.extend_from_slice(b"\"}");
        write(&bad);
        assert!(ext_prefs_unreadable(&dir));
        // بديل وحيد عالٍ ومنخفض.
        for esc in [r#"\ud800"#, r#"\udc00"#, r#"\ud800A"#] {
            write(
                format!(
                    r#"{{"extensions":{{"settings":{settings},"toolbar":{{"pinned_extensions":["{a}"]}}}},"x":"{esc}"}}"#
                )
                .as_bytes(),
            );
            assert!(ext_prefs_unreadable(&dir), "esc={esc}");
        }
        // زوج بديل صحيح وUTF-8 عربي صحيح: مقروء.
        write(
            format!(
                "{{\"extensions\":{{\"settings\":{settings},\"toolbar\":{{\"pinned_extensions\":[\"{a}\"]}}}},\"x\":\"\\ud83d\\ude00 عربي\"}}"
            )
            .as_bytes(),
        );
        assert!(!ext_prefs_unreadable(&dir));
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        // عمق: جذر + 99 مصفوفة = 100 حاوية مقروء،
        // و100 مصفوفة = 101 مرفوض، و150 مرفوض.
        for (n, ok) in [(99usize, true), (100, false), (150, false)] {
            let nest = "[".repeat(n) + &"]".repeat(n);
            write(
                format!(
                    r#"{{"extensions":{{"settings":{settings},"toolbar":{{"pinned_extensions":["{a}"]}}}},"x":{nest}}}"#
                )
                .as_bytes(),
            );
            assert_eq!(!ext_prefs_unreadable(&dir), ok, "depth arrays={n}");
            if ok {
                assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinprr01_02_number_and_shape_matrix_rust_side() {
        // مصفوفة مشتركة حرفية مع وحدة C++
        // (test-pinpr-json-unit.cc): أرقام فائضة خارج
        // f64 غير مقروءة كما serde، وشكل التفضيلات
        // كاملًا، وأهلية location/مدمج.
        let dir = temp_profile("pinprr-matrix");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let write = |text: &str| {
            std::fs::create_dir_all(dir.join("Default")).unwrap();
            std::fs::write(prefs_path(&dir), text).unwrap();
            let _ = std::fs::remove_file(secure_prefs_path(&dir));
        };
        for (num, ok) in [
            ("1e308", true),
            ("1e309", false),
            ("1.7976931348623157e308", true),
            ("1.7976931348623158e308", false),
            ("1.79769313486231579e308", true),
            ("1.7976931348623159e308", false),
            ("1.8e308", false),
            ("2e308", false),
            ("5e-324", true),
            ("4e-324", true),
            ("2.4e-324", true),
            ("1e-999", true),
            ("0e999", true),
            ("0.0e999", true),
            ("-0e999", true),
            ("1e999", false),
            ("1e400", false),
            ("-1e999", false),
            ("9999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999", false),
            ("100000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000", true),
            ("1000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000", false),
            ("0.00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000001", true),
            ("123456789012345678901234567890", true),
            ("18446744073709551615", true),
            ("18446744073709551616", true),
            ("1e-308", true),
            ("2.2250738585072014e-308", true),
            ("-1e308", true),
            ("0e-999", true)
        ] {
            // أي موضع: جذر إضافي، وداخل manifest، ومصفوفة.
            for text in [
                format!(r#"{{"x":{num}}}"#),
                format!(
                    r#"{{"extensions":{{"settings":{{"{a}":{{"location":1,"manifest":{{"v":{num}}}}}}}}}}}"#
                ),
                format!(r#"{{"x":[1,{num},2]}}"#),
            ] {
                write(&text);
                assert_eq!(!ext_prefs_unreadable(&dir), ok, "num={num} text={text}");
            }
        }
        for (entry, readable, eligible) in [
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", true, true),
            ("{\"location\":5,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", true, false),
            ("{\"location\":10,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", true, false),
            ("{\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", true, true),
            ("{\"location\":5.0,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false),
            ("{\"location\":5e0,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false),
            ("{\"location\":-1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false),
            ("{\"location\":\"1\",\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false),
            ("{\"location\":null,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false),
            ("{\"location\":1e999,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false),
            ("{\"location\":18446744073709551616,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false),
            ("{\"location\":18446744073709551615,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", true, true),
            ("{\"location\":-0,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"state\":-1}", false, false),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"state\":1.0}", false, false),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"state\":0}", true, true),
            ("{\"location\":1,\"path\":5,\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"}}", false, false),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":\"x\"}", false, false),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"from_webstore\":\"yes\"}", false, false),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":\"x\"}", false, false),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":[-1]}", false, false),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":[1.0]}", false, false),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":1}", true, true),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":[1,2]}", true, true),
            ("{\"location\":1,\"path\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1.0_0\",\"manifest\":{\"manifest_version\":3,\"name\":\"A\",\"version\":\"1.0\"},\"disable_reasons\":-1}", false, false),
            ("\"junk\"", false, false),
            ("null", false, false)
        ] {
            let text = format!(
                r#"{{"extensions":{{"settings":{{"{a}":{entry}}}}}}}"#
            );
            write(&text);
            assert_eq!(!ext_prefs_unreadable(&dir), readable, "entry={entry}");
            std::fs::write(dir.join("extensions-pinned.txt"), format!("{a}\n")).unwrap();
            assert_eq!(
                pinned_extension_ids(&dir).contains(a),
                eligible,
                "entry={entry}"
            );
        }
        // developer_mode نص غير مقروء، ومنطقي مقروء.
        write(r#"{"extensions":{"ui":{"developer_mode":"yes"}}}"#);
        assert!(ext_prefs_unreadable(&dir));
        write(r#"{"extensions":{"ui":{"developer_mode":true}}}"#);
        assert!(!ext_prefs_unreadable(&dir));
        // settings غير كائن.
        for bad in [r#""junk""#, "null", "[]"] {
            write(&format!(r#"{{"extensions":{{"settings":{bad}}}}}"#));
            assert!(ext_prefs_unreadable(&dir), "settings={bad}");
        }
        // تكرار location/entry آخره يغلب شكلًا وأهلية.
        write(&format!(
            r#"{{"extensions":{{"settings":{{"{a}":{{"location":5.0,"location":1}}}}}}}}"#
        ));
        assert!(!ext_prefs_unreadable(&dir));
        assert!(pinned_extension_ids(&dir).contains(a));
        write(&format!(
            r#"{{"extensions":{{"settings":{{"{a}":{{"location":1,"location":5.0}}}}}}}}"#
        ));
        assert!(ext_prefs_unreadable(&dir));
        // مدمج بمعرّفه location=1 غير مؤهل أبدًا.
        let builtin = "mnojpmjdmbbfmejpflffifhffcmidifd";
        write(&format!(
            r#"{{"extensions":{{"settings":{{"{builtin}":{{"location":1,"path":"x","manifest":{{}}}}}}}}}}"#
        ));
        assert!(!ext_prefs_unreadable(&dir));
        std::fs::write(dir.join("extensions-pinned.txt"), format!("{builtin}\n")).unwrap();
        assert!(!pinned_extension_ids(&dir).contains(builtin));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinprr04_orphan_pin_cleaned_announced_not_resurrected() {
        let dir = temp_profile("pinprr-orphan");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let orphan = "dddddddddddddddddddddddddddddddd";
        // يتيم مزال من المدير الأصلي وحده في القائمة:
        // لا سطح، وإقلاع ينظفه معلنًا بمعرّفه وسببه.
        seed_pin_native(&dir, a, Some(serde_json::json!([orphan, a, "not-an-id"])));
        assert!(!pinned_extension_ids(&dir).contains(orphan));
        assert!(pinned_extension_ids(&dir).contains(a));
        let report = apply_startup(&dir);
        assert_eq!(
            report.pin_pref_dropped,
            vec![(orphan.to_string(), "not-registered")],
            "{report:?}"
        );
        assert_eq!(
            chromium_pinned_raw(&dir),
            vec![a.to_string(), "not-an-id".to_string()]
        );
        // إعادة تثبيت اليتيم لاحقًا لا تعيده مثبّتًا.
        let mut prefs = read_prefs(&dir).unwrap();
        prefs["extensions"]["settings"][orphan] = serde_json::json!({
            "location": 1, "path": format!("{orphan}/1.0_0"),
            "manifest": {"manifest_version": 3, "name": "D", "version": "1.0"}});
        std::fs::write(prefs_path(&dir), prefs.to_string()).unwrap();
        assert!(!pinned_extension_ids(&dir).contains(orphan));
        // مسجل في Secure وحده مؤهل ولا يُنظَّف.
        let secure_only = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
        std::fs::create_dir_all(dir.join("Default")).unwrap();
        std::fs::write(
            secure_prefs_path(&dir),
            format!(
                r#"{{"extensions":{{"settings":{{"{secure_only}":{{"location":1,"path":"x","manifest":{{}}}}}}}}}}"#
            ),
        )
        .unwrap();
        seed_pin_native(&dir, a, Some(serde_json::json!([secure_only])));
        assert!(pinned_extension_ids(&dir).contains(secure_only));
        let resolved = apply_pin_at_shutdown(&dir).unwrap();
        assert!(resolved.pref_dropped.is_empty(), "{resolved:?}");
        assert_eq!(chromium_pinned_ids(&dir), vec![secure_only.to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinprrr01_conflict_matrix_rust_side() {
        // مصفوفة تعارض مشتركة حرفية مع وحدة C++
        // (test-pinpr-json-unit.cc): حالات كل سجل
        // [غير مقروء، بلا إدخال، إدخال فارغ،
        // location 1/2/5/10] × مثلها، والحكم
        // E=مؤهل I=غير مؤهل U=مجهول (Secure غير
        // مقروء بلا إدخال Preferences). سطح legacy
        // وpending=1 للمؤهل وحده، وسطح قائمة
        // التفضيل للمؤهل والمجهول.
        let dir = temp_profile("pinprrr01-matrix");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let doc = |case: i32, pinned_list: bool| -> Option<String> {
            let entry = match case {
                -2 => {
                    return Some(format!(
                        r#"{{"extensions":{{"settings":{{"{a}":{{"location":5.0}}}}}}}}"#
                    ))
                }
                -1 => String::new(),
                0 => format!(r#""{a}":{{}}"#),
                loc => format!(r#""{a}":{{"location":{loc}}}"#),
            };
            let toolbar = if pinned_list {
                format!(r#","toolbar":{{"pinned_extensions":["{a}"]}}"#)
            } else {
                String::new()
            };
            Some(format!(
                r#"{{"extensions":{{"settings":{{{entry}}}{toolbar}}}}}"#
            ))
        };
        let cases = [-2, -1, 0, 1, 2, 5, 10];
        // صفوف Preferences، أعمدة Secure، بالترتيب نفسه.
        // IMMR: الإدخال الفارغ شاهد قبر إزالة غير
        // مؤهل في سجله الحاسم، لا تسجيل مؤهل.
        let expected = [
            "UIIEEII", "UIIEEII", "IIIEEII", "EEIEEII", "EEIEEII", "IIIEEII", "IIIEEII",
        ];
        for (pi, prefs_case) in cases.iter().enumerate() {
            for (si, secure_case) in cases.iter().enumerate() {
                let want = expected[pi].as_bytes()[si] as char;
                std::fs::create_dir_all(dir.join("Default")).unwrap();
                // سطح legacy وحده (بلا قائمة تفضيل).
                std::fs::write(prefs_path(&dir), doc(*prefs_case, false).unwrap()).unwrap();
                std::fs::write(secure_prefs_path(&dir), doc(*secure_case, false).unwrap()).unwrap();
                std::fs::write(dir.join("extensions-pinned.txt"), format!("{a}\n")).unwrap();
                let _ = std::fs::remove_file(dir.join("extensions-pin-pending.txt"));
                assert_eq!(
                    pinned_extension_ids(&dir).contains(a),
                    want == 'E',
                    "legacy prefs={prefs_case} secure={secure_case} want={want}"
                );
                // سطح pending=1 وحده.
                let _ = std::fs::remove_file(dir.join("extensions-pinned.txt"));
                std::fs::write(dir.join("extensions-pin-pending.txt"), format!("{a}\t1\n"))
                    .unwrap();
                assert_eq!(
                    pinned_extension_ids(&dir).contains(a),
                    want == 'E',
                    "pending prefs={prefs_case} secure={secure_case} want={want}"
                );
                // سطح قائمة التفضيل (Preferences مقروء فقط؛
                // غير المقروء لا قائمة منه أصلًا).
                let _ = std::fs::remove_file(dir.join("extensions-pin-pending.txt"));
                if *prefs_case != -2 {
                    std::fs::write(prefs_path(&dir), doc(*prefs_case, true).unwrap()).unwrap();
                    assert_eq!(
                        pinned_extension_ids(&dir).contains(a),
                        want != 'I',
                        "pref prefs={prefs_case} secure={secure_case} want={want}"
                    );
                }
            }
        }
        // Secure غير مقروء بصور أخرى (فيض رقمي/شكل)
        // مع legacy في Preferences: سطحه قائم،
        // واتجاه التبديل مرفوض prefs-unreadable في
        // الطرفين فلا نية فوق سجل غير مقروء.
        seed_pin_native(&dir, a, Some(serde_json::json!([])));
        std::fs::write(dir.join("extensions-pinned.txt"), format!("{a}\n")).unwrap();
        for bad_secure in [
            r#"{"x":1e999}"#,
            r#"{"extensions":{"settings":"junk"}}"#,
            "{corrupt",
        ] {
            std::fs::write(secure_prefs_path(&dir), bad_secure).unwrap();
            assert!(pinned_extension_ids(&dir).contains(a), "{bad_secure}");
            assert_eq!(queue_pin_toggle(&dir, a), Err("prefs-unreadable"));
        }
        // تعارض حي الاتجاه: Preferences location=1
        // وSecure location=5 وقائمة [a]: السطح غير
        // مثبّت في الطرفين فالتبديل التالي تثبيت لا فكّ،
        // وحسم الإقلاع ينظّف القائمة معلنًا مكوّنًا.
        seed_pin_native(&dir, a, Some(serde_json::json!([a])));
        let _ = std::fs::remove_file(dir.join("extensions-pinned.txt"));
        std::fs::write(
            secure_prefs_path(&dir),
            format!(r#"{{"extensions":{{"settings":{{"{a}":{{"location":5}}}}}}}}"#),
        )
        .unwrap();
        assert!(!pinned_extension_ids(&dir).contains(a));
        // PINPRRRR-03: نية تثبيت غير المؤهل تُرفض عند
        // الكتابة معلنة، لا تُكتب ثم تُسقط في السجل
        // وحده مع إشعار نجاح كاذب.
        assert_eq!(queue_pin_toggle(&dir, a), Err("pin-ineligible"));
        assert!(!dir.join("extensions-pin-pending.txt").exists());
        let report = apply_startup(&dir);
        assert_eq!(
            report.pin_pref_dropped,
            vec![(a.to_string(), "component-location")],
            "{report:?}"
        );
        assert!(chromium_pinned_ids(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinprrr02_legacy_orphan_cleaned_presence_and_disabled_kept() {
        let dir = temp_profile("pinprrr02-legacy");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let orphan = "dddddddddddddddddddddddddddddddd";
        let present = "ffffffffffffffffffffffffffffffff";
        // a مسجلة معطلة (state=0 + disable_reasons)
        // مثبّتة legacy: لا تُنظَّف خطأ وتبقى مثبّتة.
        seed_pin_native(&dir, a, Some(serde_json::json!([])));
        let mut prefs = read_prefs(&dir).unwrap();
        prefs["extensions"]["settings"][a]["state"] = serde_json::json!(0);
        prefs["extensions"]["settings"][a]["disable_reasons"] = serde_json::json!([1]);
        std::fs::write(prefs_path(&dir), prefs.to_string()).unwrap();
        // present غير مسجلة لكن قرصية (حضور): ليست
        // يتيمة فتبقى ببايتاتها معلنة.
        let present_dir = dir
            .join("Default")
            .join("Extensions")
            .join(present)
            .join("1.0_0");
        std::fs::create_dir_all(&present_dir).unwrap();
        std::fs::write(
            present_dir.join("manifest.json"),
            r#"{"manifest_version":3,"name":"F","version":"1.0"}"#,
        )
        .unwrap();
        let legacy = format!("{orphan}\r\n{present}\n{a}\njunk-line\n");
        std::fs::write(dir.join("extensions-pinned.txt"), &legacy).unwrap();
        // يتيم pending وحده لا سطح له قبل الحسم.
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{orphan}\t1\n"),
        )
        .unwrap();
        assert!(!pinned_extension_ids(&dir).contains(orphan));
        assert!(pinned_extension_ids(&dir).contains(a));
        let report = apply_startup(&dir);
        assert_eq!(report.pin_migrated, 1, "{report:?}");
        assert_eq!(report.pin_dropped, 1, "{report:?}");
        assert_eq!(
            report.pin_legacy_dropped,
            vec![(orphan.to_string(), "not-registered")],
            "{report:?}"
        );
        assert_eq!(
            report.pin_legacy_kept,
            vec![(present.to_string(), "not-registered")],
            "{report:?}"
        );
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        assert_eq!(
            std::fs::read(dir.join("extensions-pinned.txt")).unwrap(),
            format!("{present}\njunk-line\n").as_bytes()
        );
        // إعادة تثبيت يتيم legacy بعد تنظيفه لا تعيده
        // مثبّتًا (لا سطح ولا استيراد عند الإقلاع).
        let mut prefs = read_prefs(&dir).unwrap();
        prefs["extensions"]["settings"][orphan] = serde_json::json!({
            "location": 1, "path": format!("{orphan}/1.0_0"),
            "manifest": {"manifest_version": 3, "name": "D", "version": "1.0"}});
        std::fs::write(prefs_path(&dir), prefs.to_string()).unwrap();
        assert!(!pinned_extension_ids(&dir).contains(orphan));
        let again = apply_startup(&dir);
        assert_eq!(again.pin_migrated, 0, "{again:?}");
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        assert!(!pinned_extension_ids(&dir).contains(orphan));
        // معطلة مسجلة في Secure وحدها مثبّتة لا تُنظَّف.
        let secure_only = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
        std::fs::write(
            secure_prefs_path(&dir),
            format!(
                r#"{{"extensions":{{"settings":{{"{secure_only}":{{"location":1,"state":0,"disable_reasons":[1],"manifest":{{}}}}}}}}}}"#
            ),
        )
        .unwrap();
        seed_pin_native(&dir, a, Some(serde_json::json!([secure_only])));
        let resolved = apply_pin_at_shutdown(&dir).unwrap();
        assert!(resolved.pref_dropped.is_empty(), "{resolved:?}");
        assert_eq!(chromium_pinned_ids(&dir), vec![secure_only.to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(unix)]
    fn pinprrrr01_fs_error_matrix_rust_side() {
        // مصفوفة أخطاء مشتركة حرفية مع وحدة C++:
        // غياب ENOENT وحده (غياب/رابط مكسور) مقروء
        // غائب، وكل خطأ آخر (حلقة ELOOP/مجلد/فارغ/
        // فاسد/EACCES/ENOTDIR) غير مقروء في الطرفين:
        // سطح ورفض تبديل بلا نية مكتوبة.
        use std::os::unix::fs::symlink;
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        // EACCES لا يُمارس هنا: العملية root تتجاوزه؛
        // فرع errno غير ENOENT نفسه يغطيه كودًا ويُعلن
        // حدًّا في الوثيقة لا ادعاء إثبات.
        for shape in [
            "absent", "broken", "loop", "dir", "empty", "corrupt", "fifo",
        ] {
            let dir = temp_profile(&format!("pinprrrr01-secure-{shape}"));
            seed_pin_native(&dir, a, Some(serde_json::json!([a])));
            let secure = secure_prefs_path(&dir);
            match shape {
                "absent" => {}
                "broken" => symlink(dir.join("no-such-target"), &secure).unwrap(),
                "loop" => symlink(&secure, &secure).unwrap(),
                "dir" => std::fs::create_dir_all(&secure).unwrap(),
                "empty" => std::fs::write(&secure, "").unwrap(),
                "corrupt" => std::fs::write(&secure, "{corrupt").unwrap(),
                "fifo" => {
                    assert!(std::process::Command::new("mkfifo")
                        .arg(&secure)
                        .status()
                        .unwrap()
                        .success());
                }
                _ => unreachable!(),
            }
            let readable = matches!(shape, "absent" | "broken");
            assert_eq!(ext_prefs_unreadable(&dir), !readable, "secure {shape}");
            // سطح القائمة من Preferences المؤهل قائم في
            // الحالتين؛ الفرق رفض التبديل وحده.
            assert!(pinned_extension_ids(&dir).contains(a), "secure {shape}");
            if readable {
                assert_eq!(queue_pin_toggle(&dir, a), Ok(false), "secure {shape}");
            } else {
                assert_eq!(
                    queue_pin_toggle(&dir, a),
                    Err("prefs-unreadable"),
                    "secure {shape}"
                );
                assert!(
                    !dir.join("extensions-pin-pending.txt").exists(),
                    "secure {shape}: no intent written"
                );
                let report = apply_startup(&dir);
                assert!(report.prefs_unreadable, "secure {shape}");
                assert_eq!(
                    apply_pin_at_shutdown(&dir),
                    Err("prefs-unreadable"),
                    "secure {shape}"
                );
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
        // Preferences نفسها: غياب/مكسور مقروء غائب
        // (سطح legacy من Secure المؤهل)، وحلقة/مجلد
        // غير مقروء يرفض التبديل.
        for shape in ["absent", "broken", "loop", "dir"] {
            let dir = temp_profile(&format!("pinprrrr01-prefs-{shape}"));
            std::fs::create_dir_all(dir.join("Default")).unwrap();
            std::fs::write(
                secure_prefs_path(&dir),
                format!(
                    r#"{{"extensions":{{"settings":{{"{a}":{{"location":1,"manifest":{{"manifest_version":3,"name":"A","version":"1.0"}}}}}}}}}}"#
                ),
            )
            .unwrap();
            std::fs::write(dir.join("extensions-pinned.txt"), format!("{a}\n")).unwrap();
            let prefs = prefs_path(&dir);
            match shape {
                "absent" => {}
                "broken" => symlink(dir.join("no-such-target"), &prefs).unwrap(),
                "loop" => symlink(&prefs, &prefs).unwrap(),
                "dir" => std::fs::create_dir_all(&prefs).unwrap(),
                _ => unreachable!(),
            }
            let readable = matches!(shape, "absent" | "broken");
            assert_eq!(ext_prefs_unreadable(&dir), !readable, "prefs {shape}");
            assert!(pinned_extension_ids(&dir).contains(a), "prefs {shape}");
            if readable {
                assert_eq!(queue_pin_toggle(&dir, a), Ok(false), "prefs {shape}");
            } else {
                assert_eq!(
                    queue_pin_toggle(&dir, a),
                    Err("prefs-unreadable"),
                    "prefs {shape}"
                );
                assert!(!dir.join("extensions-pin-pending.txt").exists());
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
        // ENOTDIR بنيوي: Default ملف أو حلقة رابط.
        for shape in ["file", "loop"] {
            let dir = temp_profile(&format!("pinprrrr01-default-{shape}"));
            if shape == "file" {
                std::fs::write(dir.join("Default"), "x").unwrap();
            } else {
                symlink(dir.join("Default"), dir.join("Default")).unwrap();
            }
            assert!(ext_prefs_unreadable(&dir), "default {shape}");
            assert!(!pinned_extension_ids(&dir).contains(a), "default {shape}");
            assert_eq!(
                queue_pin_toggle(&dir, a),
                Err("prefs-unreadable"),
                "default {shape}"
            );
            assert!(!dir.join("extensions-pin-pending.txt").exists());
            let _ = std::fs::remove_dir_all(&dir);
        }
        // ملفا pin: حلقة/مجلد غير مقروء يرفض التبديل
        // والحسم إقلاعًا وخروجًا بلا تنظيف أعمى،
        // وغياب/مكسور مقروء غائب.
        for (file, shape) in [
            ("extensions-pinned.txt", "loop"),
            ("extensions-pinned.txt", "dir"),
            ("extensions-pin-pending.txt", "loop"),
            ("extensions-pin-pending.txt", "dir"),
            ("extensions-pinned.txt", "broken"),
            ("extensions-pin-pending.txt", "broken"),
        ] {
            let dir = temp_profile(&format!("pinprrrr01-pinfile-{shape}"));
            seed_pin_native(&dir, a, Some(serde_json::json!([a])));
            let path = dir.join(file);
            match shape {
                "loop" => symlink(&path, &path).unwrap(),
                "dir" => std::fs::create_dir_all(&path).unwrap(),
                "broken" => symlink(dir.join("no-such-target"), &path).unwrap(),
                _ => unreachable!(),
            }
            let unreadable = shape != "broken";
            assert_eq!(pin_files_unreadable(&dir), unreadable, "{file} {shape}");
            if unreadable {
                assert_eq!(
                    queue_pin_toggle(&dir, a),
                    Err("pin-files-unreadable"),
                    "{file} {shape}"
                );
                let report = apply_startup(&dir);
                assert!(report.pin_files_unreadable, "{file} {shape}: {report:?}");
                assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
                assert_eq!(
                    apply_pin_at_shutdown(&dir),
                    Err("pin-files-unreadable"),
                    "{file} {shape}"
                );
                // الملف/الرابط كما هو: لا استبدال صامت.
                assert!(std::fs::symlink_metadata(&path).is_ok());
            } else {
                assert_eq!(queue_pin_toggle(&dir, a), Ok(false), "{file} {shape}");
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    #[cfg(unix)]
    fn pinprrrrrr01_alias_matrix_rust_side() {
        // PINPRRRRR-01: alias رابط صالح/hardlink بين
        // أيٍّ من ملفات pin/Preferences/Secure وملف
        // آخر لا يفسد الهدف ولا يضيّع النية: تجسيد
        // ببايتاته قبل القراءة/الكتابة وكتابة ذرية
        // بمؤقت حصري تستبدل مدخل الهدف نفسه. مرآة
        // مصفوفة C++ في test-pinpr-json-unit.cc.
        use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let secure_doc = r#"{"extensions":{"settings":{}}}"#;
        // أ: pending alias إلى كل هدف × رابط/hardlink:
        // فكّ التثبيت يمضي والهدف ببايتاته حرفيًا.
        for (index, target_name) in ["prefs", "secure", "legacy", "other"].iter().enumerate() {
            for hard in [false, true] {
                let dir = temp_profile(&format!(
                    "pinprrrrrr01-pending-{target_name}-{hard}-{index}"
                ));
                seed_pin_native(&dir, a, Some(serde_json::json!([a])));
                std::fs::write(secure_prefs_path(&dir), secure_doc).unwrap();
                std::fs::write(dir.join("extensions-pinned.txt"), "junk-legacy\n").unwrap();
                std::fs::write(dir.join("other.txt"), "sentinel-other\n").unwrap();
                let target = match *target_name {
                    "prefs" => prefs_path(&dir),
                    "secure" => secure_prefs_path(&dir),
                    "legacy" => dir.join("extensions-pinned.txt"),
                    _ => dir.join("other.txt"),
                };
                let target_bytes = std::fs::read(&target).unwrap();
                let pending = dir.join("extensions-pin-pending.txt");
                if hard {
                    std::fs::hard_link(&target, &pending).unwrap();
                } else {
                    symlink(&target, &pending).unwrap();
                }
                assert_eq!(
                    queue_pin_toggle(&dir, a),
                    Ok(false),
                    "pending->{target_name} hard={hard}"
                );
                assert_eq!(
                    std::fs::read(&target).unwrap(),
                    target_bytes,
                    "pending->{target_name} hard={hard}: target corrupted"
                );
                assert!(
                    !std::fs::symlink_metadata(&pending)
                        .unwrap()
                        .file_type()
                        .is_symlink(),
                    "pending->{target_name} hard={hard}: still symlink"
                );
                assert_eq!(
                    std::fs::metadata(&pending).unwrap().nlink(),
                    1,
                    "pending->{target_name} hard={hard}: still shared"
                );
                assert!(
                    std::fs::read_to_string(&pending)
                        .unwrap()
                        .contains(&format!("{a}\t0")),
                    "pending->{target_name} hard={hard}: intent lost"
                );
                assert!(apply_pin_at_shutdown(&dir).is_ok());
                assert!(
                    chromium_pinned_ids(&dir).is_empty(),
                    "pending->{target_name} hard={hard}: unpin not applied"
                );
                if *target_name != "prefs" {
                    assert_eq!(
                        std::fs::read(&target).unwrap(),
                        target_bytes,
                        "pending->{target_name} hard={hard}: target after shutdown"
                    );
                }
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
        // ب: legacy alias إلى كل هدف مع نية فكّ قائمة:
        // الحسم يطبّق النية والهدف لا يفسد.
        for (index, target_name) in ["prefs", "secure", "pending", "other"].iter().enumerate() {
            for hard in [false, true] {
                let dir =
                    temp_profile(&format!("pinprrrrrr01-legacy-{target_name}-{hard}-{index}"));
                seed_pin_native(&dir, a, Some(serde_json::json!([a])));
                std::fs::write(secure_prefs_path(&dir), secure_doc).unwrap();
                std::fs::write(dir.join("extensions-pin-pending.txt"), format!("{a}\t0\n"))
                    .unwrap();
                std::fs::write(dir.join("other.txt"), "sentinel-other\n").unwrap();
                let target = match *target_name {
                    "prefs" => prefs_path(&dir),
                    "secure" => secure_prefs_path(&dir),
                    "pending" => dir.join("extensions-pin-pending.txt"),
                    _ => dir.join("other.txt"),
                };
                let target_bytes = std::fs::read(&target).unwrap();
                let legacy = dir.join("extensions-pinned.txt");
                if hard {
                    std::fs::hard_link(&target, &legacy).unwrap();
                } else {
                    symlink(&target, &legacy).unwrap();
                }
                assert!(
                    apply_pin_at_shutdown(&dir).is_ok(),
                    "legacy->{target_name} hard={hard}"
                );
                assert!(
                    chromium_pinned_ids(&dir).is_empty(),
                    "legacy->{target_name} hard={hard}: intent lost"
                );
                assert!(
                    !std::fs::symlink_metadata(&legacy)
                        .unwrap()
                        .file_type()
                        .is_symlink(),
                    "legacy->{target_name} hard={hard}: still symlink"
                );
                if matches!(*target_name, "secure" | "other") {
                    assert_eq!(
                        std::fs::read(&target).unwrap(),
                        target_bytes,
                        "legacy->{target_name} hard={hard}: target corrupted"
                    );
                }
                if *target_name == "prefs" {
                    // legacy نسخة مجسّدة من Preferences
                    // قبل الحسم؛ الحسم كتب قائمة فارغة
                    // في Preferences وحدها.
                    assert_eq!(std::fs::read(&legacy).unwrap(), target_bytes);
                }
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
        // ج/د: Preferences وSecure alias إلى كل هدف
        // عند الإقلاع قبل CEF، ولو عودة مبكرة بلا
        // كتابة حسم: تجسيد ببايتاته والهدف حرفيًا.
        for (index, (file_name, target_name)) in [
            ("prefs", "secure"),
            ("prefs", "legacy"),
            ("prefs", "pending"),
            ("prefs", "other"),
            ("secure", "prefs"),
            ("secure", "legacy"),
            ("secure", "pending"),
            ("secure", "other"),
        ]
        .iter()
        .enumerate()
        {
            for hard in [false, true] {
                let dir = temp_profile(&format!(
                    "pinprrrrrr01-{file_name}-{target_name}-{hard}-{index}"
                ));
                seed_pin_native(&dir, a, Some(serde_json::json!([a])));
                let prefs_bytes = std::fs::read(prefs_path(&dir)).unwrap();
                let file = if *file_name == "prefs" {
                    prefs_path(&dir)
                } else {
                    secure_prefs_path(&dir)
                };
                // هدف Preferences محتواه مستندها
                // الحقيقي دائمًا، وSecure alias إليه
                // يقرأ المستند نفسه سجلًا صالحًا.
                let content: &[u8] = if *file_name == "prefs" || *target_name == "prefs" {
                    &prefs_bytes
                } else {
                    secure_doc.as_bytes()
                };
                let target = match *target_name {
                    "prefs" => prefs_path(&dir),
                    "secure" => secure_prefs_path(&dir),
                    "legacy" => dir.join("extensions-pinned.txt"),
                    "pending" => dir.join("extensions-pin-pending.txt"),
                    _ => dir.join("other.txt"),
                };
                if target != file {
                    std::fs::write(&target, content).unwrap();
                }
                let target_bytes = std::fs::read(&target).unwrap();
                if file != target {
                    let _ = std::fs::remove_file(&file);
                    if hard {
                        std::fs::hard_link(&target, &file).unwrap();
                    } else {
                        symlink(&target, &file).unwrap();
                    }
                }
                let report = apply_startup(&dir);
                assert!(
                    report.pin_alias_materialized >= 1,
                    "{file_name}->{target_name} hard={hard}: {report:?}"
                );
                assert!(!report.prefs_unreadable, "{file_name}->{target_name}");
                assert_eq!(
                    std::fs::read(&target).unwrap(),
                    target_bytes,
                    "{file_name}->{target_name} hard={hard}: target corrupted"
                );
                assert!(
                    !std::fs::symlink_metadata(&file)
                        .unwrap()
                        .file_type()
                        .is_symlink(),
                    "{file_name}->{target_name} hard={hard}: still symlink"
                );
                assert_eq!(
                    std::fs::metadata(&file).unwrap().nlink(),
                    1,
                    "{file_name}->{target_name} hard={hard}: still shared"
                );
                assert_eq!(std::fs::read(&file).unwrap(), content);
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
        // هـ: alias مزروع على اسم المؤقت المتوقع
        // القديم لا يُتبع ولا يُمس، والكتابة تصل.
        {
            let dir = temp_profile("pinprrrrrr01-tmp-alias");
            seed_pin_native(&dir, a, Some(serde_json::json!([a])));
            std::fs::write(dir.join("other.txt"), "sentinel-other\n").unwrap();
            for tmp_name in [
                "extensions-pin-pending.tmp-onyx-ext",
                "Default/Preferences.tmp-onyx-ext",
            ] {
                symlink(dir.join("other.txt"), dir.join(tmp_name)).unwrap();
            }
            assert_eq!(queue_pin_toggle(&dir, a), Ok(false));
            assert!(apply_pin_at_shutdown(&dir).is_ok());
            assert_eq!(
                std::fs::read_to_string(dir.join("other.txt")).unwrap(),
                "sentinel-other\n"
            );
            assert!(chromium_pinned_ids(&dir).is_empty());
            let _ = std::fs::remove_dir_all(&dir);
        }
        // و: رابط مكسور لا يُجسَّد: Secure مكسور يبقى
        // رابطًا غائبًا مقروءًا، وpending مكسور يستبدله
        // التبديل بنية حقيقية وهدفه يبقى غائبًا.
        {
            let dir = temp_profile("pinprrrrrr01-broken-not-materialized");
            seed_pin_native(&dir, a, Some(serde_json::json!([a])));
            symlink(dir.join("no-such-secure"), secure_prefs_path(&dir)).unwrap();
            symlink(
                dir.join("no-such-pending"),
                dir.join("extensions-pin-pending.txt"),
            )
            .unwrap();
            let report = apply_startup(&dir);
            assert_eq!(report.pin_alias_materialized, 0, "{report:?}");
            assert!(std::fs::symlink_metadata(secure_prefs_path(&dir))
                .unwrap()
                .file_type()
                .is_symlink());
            assert_eq!(queue_pin_toggle(&dir, a), Ok(false));
            assert!(!dir.join("no-such-pending").exists());
            assert!(
                std::fs::read_to_string(dir.join("extensions-pin-pending.txt"))
                    .unwrap()
                    .contains(&format!("{a}\t0"))
            );
            let _ = std::fs::remove_dir_all(&dir);
        }
        // ز: صلاحيات الهدف تُحفظ على الملف المجسّد
        // والمكتوب ذريًا.
        {
            let dir = temp_profile("pinprrrrrr01-mode-preserved");
            seed_pin_native(&dir, a, Some(serde_json::json!([a])));
            std::fs::set_permissions(prefs_path(&dir), std::fs::Permissions::from_mode(0o640))
                .unwrap();
            symlink(prefs_path(&dir), dir.join("extensions-pin-pending.txt")).unwrap();
            assert_eq!(queue_pin_toggle(&dir, a), Ok(false));
            assert_eq!(
                std::fs::metadata(dir.join("extensions-pin-pending.txt"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o640
            );
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    #[cfg(unix)]
    fn pinprrrrrr01_owner_mode_floor_rust_side() {
        // PINPRRRRRR-01: حفظ صلاحيات الهدف بحد أدنى
        // للمالك 0600 (mode|0600) في الكتابة الذرية
        // والتجسيد معًا، بلا توسيع مجموعة/other،
        // والعادية 0644/0600 محفوظة حرفيًا. هنا بتّات
        // الصلاحيات؛ القراءة الفعلية كمالك nobody
        // لهدف مملوك لغيرنا تُثبت خارج الوحدة (عملية
        // الاختبار root فتقرأ رغم البتّات). مرآة
        // مصفوفة C++ في test-pinpr-json-unit.cc.
        use std::os::unix::fs::{symlink, PermissionsExt};
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let mode_of = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let set_mode = |path: &Path, mode: u32| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        // أ: كتابة ذرية مباشرة فوق قائم بكل صورة:
        // الناتج mode|0600 وغير المالك كما كان.
        for (index, mode) in [
            0o044, 0o444, 0o004, 0o000, 0o200, 0o400, 0o600, 0o644, 0o640, 0o777, 0o755, 0o022,
        ]
        .iter()
        .enumerate()
        {
            let dir = temp_profile(&format!("pinprrrrrr01-direct-{index}"));
            let path = dir.join("extensions-pin-pending.txt");
            std::fs::write(&path, "junk\n").unwrap();
            set_mode(&path, *mode);
            write_atomic_bytes(&path, b"intent\n").unwrap();
            assert_eq!(mode_of(&path), mode | 0o600, "mode {mode:o}");
            assert_eq!(mode_of(&path) & 0o077, mode & 0o077, "mode {mode:o}");
            assert_eq!(std::fs::read(&path).unwrap(), b"intent\n");
            let _ = std::fs::remove_dir_all(&dir);
        }
        // غياب الهدف 0600 كما كان.
        {
            let dir = temp_profile("pinprrrrrr01-absent");
            let path = dir.join("extensions-pin-pending.txt");
            write_atomic_bytes(&path, b"intent\n").unwrap();
            assert_eq!(mode_of(&path), 0o600);
            let _ = std::fs::remove_dir_all(&dir);
        }
        // ب: تجسيد alias إلى هدف بكل صورة مقروءة
        // قبل الفعل أو لا: المجسَّد mode|0600 ببايتات
        // الهدف، والهدف ببايتاته وصلاحياته حرفيًا.
        for (index, mode) in [0o044, 0o444, 0o004, 0o000, 0o200, 0o400, 0o644, 0o600]
            .iter()
            .enumerate()
        {
            let dir = temp_profile(&format!("pinprrrrrr01-alias-{index}"));
            let target = dir.join("other.txt");
            std::fs::write(&target, "junk-pending\n").unwrap();
            set_mode(&target, *mode);
            let pending = dir.join("extensions-pin-pending.txt");
            symlink(&target, &pending).unwrap();
            assert!(materialize_alias_file(&pending), "mode {mode:o}");
            assert_eq!(mode_of(&pending), mode | 0o600, "mode {mode:o}");
            assert!(!std::fs::symlink_metadata(&pending)
                .unwrap()
                .file_type()
                .is_symlink());
            assert_eq!(std::fs::read(&pending).unwrap(), b"junk-pending\n");
            assert_eq!(mode_of(&target), *mode, "mode {mode:o}");
            assert_eq!(std::fs::read(&target).unwrap(), b"junk-pending\n");
            let _ = std::fs::remove_dir_all(&dir);
        }
        // hardlink بصلاحيات 0044 يُجسَّد 0644 والمدخل
        // الآخر يبقى 0044 ببايتاته.
        {
            let dir = temp_profile("pinprrrrrr01-hardlink-0444");
            let target = dir.join("other.txt");
            std::fs::write(&target, "junk-pending\n").unwrap();
            set_mode(&target, 0o044);
            let pending = dir.join("extensions-pin-pending.txt");
            std::fs::hard_link(&target, &pending).unwrap();
            assert!(materialize_alias_file(&pending));
            assert_eq!(mode_of(&pending), 0o644);
            assert_eq!(mode_of(&target), 0o044);
            assert_eq!(std::fs::read(&target).unwrap(), b"junk-pending\n");
            let _ = std::fs::remove_dir_all(&dir);
        }
        // ج: الملفات الأربعة معًا alias إلى أهداف
        // 0044/0004/0000/0200: تجسيد الأربعة بحد
        // المالك والأهداف حرفيًا بايتات وصلاحيات.
        {
            let dir = temp_profile("pinprrrrrr01-four-files");
            seed_pin_native(&dir, a, Some(serde_json::json!([a])));
            let prefs_bytes = std::fs::read(prefs_path(&dir)).unwrap();
            let secure_doc = br#"{"extensions":{"settings":{}}}"#.to_vec();
            let cases: [(PathBuf, Vec<u8>, u32); 4] = [
                (prefs_path(&dir), prefs_bytes, 0o044),
                (secure_prefs_path(&dir), secure_doc, 0o004),
                (
                    dir.join("extensions-pinned.txt"),
                    b"junk-legacy\n".to_vec(),
                    0o000,
                ),
                (
                    dir.join("extensions-pin-pending.txt"),
                    b"junk-pending\n".to_vec(),
                    0o200,
                ),
            ];
            let mut targets = Vec::new();
            for (index, (file, content, mode)) in cases.iter().enumerate() {
                let target = dir.join(format!("target-{index}.txt"));
                std::fs::write(&target, content).unwrap();
                set_mode(&target, *mode);
                let _ = std::fs::remove_file(file);
                symlink(&target, file).unwrap();
                targets.push(target);
            }
            assert_eq!(materialize_pin_aliases(&dir), 4);
            for ((file, content, mode), target) in cases.iter().zip(&targets) {
                assert_eq!(mode_of(file), mode | 0o600, "mode {mode:o}");
                assert_eq!(&std::fs::read(file).unwrap(), content);
                assert_eq!(mode_of(target), *mode, "mode {mode:o}");
                assert_eq!(&std::fs::read(target).unwrap(), content);
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
        // د: نية الفكّ لا تضيع عبر alias إلى هدف
        // فارغ 0044/0004: التبديل يمضي، والpending
        // المجسَّد مقروء البتّات لمالكه بحد 0600،
        // والحسم يطبّق الفكّ، والهدف حرفيًا.
        for (index, mode) in [0o044, 0o004].iter().enumerate() {
            let dir = temp_profile(&format!("pinprrrrrr01-intent-{index}"));
            seed_pin_native(&dir, a, Some(serde_json::json!([a])));
            let target = dir.join("other.txt");
            std::fs::write(&target, "").unwrap();
            set_mode(&target, *mode);
            let pending = dir.join("extensions-pin-pending.txt");
            symlink(&target, &pending).unwrap();
            assert_eq!(queue_pin_toggle(&dir, a), Ok(false), "mode {mode:o}");
            assert_eq!(mode_of(&pending), mode | 0o600, "mode {mode:o}");
            assert!(std::fs::read_to_string(&pending)
                .unwrap()
                .contains(&format!("{a}\t0")));
            assert_eq!(mode_of(&target), *mode, "mode {mode:o}");
            assert_eq!(std::fs::read(&target).unwrap(), b"");
            assert!(apply_pin_at_shutdown(&dir).is_ok(), "mode {mode:o}");
            assert!(chromium_pinned_ids(&dir).is_empty(), "mode {mode:o}");
            let _ = std::fs::remove_dir_all(&dir);
        }
        // هـ: pending قائم مملوك لنا مقروء لمالكه
        // 0400 يخرج 0600 بعد التبديل، والعادية
        // 0644/0600/0640 محفوظة حرفيًا والنية مكتوبة.
        for (index, (mode, expected)) in [
            (0o400, 0o600),
            (0o644, 0o644),
            (0o600, 0o600),
            (0o640, 0o640),
        ]
        .iter()
        .enumerate()
        {
            let dir = temp_profile(&format!("pinprrrrrr01-own-{index}"));
            seed_pin_native(&dir, a, Some(serde_json::json!([a])));
            let pending = dir.join("extensions-pin-pending.txt");
            std::fs::write(&pending, "junk-pending\n").unwrap();
            set_mode(&pending, *mode);
            assert_eq!(queue_pin_toggle(&dir, a), Ok(false), "mode {mode:o}");
            assert_eq!(mode_of(&pending), *expected, "mode {mode:o}");
            let text = std::fs::read_to_string(&pending).unwrap();
            assert!(text.contains("junk-pending"), "mode {mode:o}");
            assert!(text.contains(&format!("{a}\t0")), "mode {mode:o}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    #[cfg(unix)]
    fn pinprrrr02_presence_validity_matrix() {
        // حضور legacy بالاسم وحده لا يُبقي السطر:
        // صالح قابل للتحميل وحده يُبقى، وفاسد الشكل
        // يُنظَّف invalid-presence ولا يعود مثبّتًا عند
        // إعادة التسجيل، ويتيم بلا مدخل not-registered.
        use std::os::unix::fs::symlink;
        let shapes: &[(&str, bool)] = &[
            ("orphan-none", false),
            ("disk-empty", false),
            ("disk-file", false),
            ("disk-broken", false),
            ("disk-loop", false),
            ("disk-version-empty", false),
            ("disk-manifest-corrupt", false),
            ("disk-manifest-key-mismatch", false),
            ("disk-valid", true),
            ("manual-empty", false),
            ("manual-file", false),
            ("manual-broken", false),
            ("manual-loop", false),
            ("manual-manifest-corrupt", false),
            ("manual-valid-no-line", true),
            ("manual-valid-direct", true),
        ];
        for (index, (shape, valid)) in shapes.iter().enumerate() {
            let dir = temp_profile(&format!("pinprrrr02-{shape}"));
            // معرّف صالح مختلف لكل صورة.
            let id = format!("{}{}", (b'a' + (index % 16) as u8) as char, "a".repeat(31));
            seed_prefs(&dir, serde_json::json!({}));
            // تفضيل pin مهيأ حتى لا يحجب الحسم غيابه.
            let mut prefs = read_prefs(&dir).unwrap();
            prefs["extensions"]["toolbar"] = serde_json::json!({"pinned_extensions": []});
            std::fs::write(prefs_path(&dir), prefs.to_string()).unwrap();
            let disk = dir.join("Default/Extensions").join(&id);
            let manual = dir.join("extensions").join(&id);
            let manifest = r#"{"manifest_version":3,"name":"P","version":"1.0"}"#;
            match *shape {
                "orphan-none" => {}
                "disk-empty" => std::fs::create_dir_all(&disk).unwrap(),
                "disk-file" => {
                    std::fs::create_dir_all(disk.parent().unwrap()).unwrap();
                    std::fs::write(&disk, "x").unwrap();
                }
                "disk-broken" => {
                    std::fs::create_dir_all(disk.parent().unwrap()).unwrap();
                    symlink(dir.join("no-such-target"), &disk).unwrap();
                }
                "disk-loop" => {
                    std::fs::create_dir_all(disk.parent().unwrap()).unwrap();
                    symlink(&disk, &disk).unwrap();
                }
                "disk-version-empty" => std::fs::create_dir_all(disk.join("1.0_0")).unwrap(),
                "disk-manifest-corrupt" => {
                    std::fs::create_dir_all(disk.join("1.0_0")).unwrap();
                    std::fs::write(disk.join("1.0_0/manifest.json"), "{bad").unwrap();
                }
                "disk-manifest-key-mismatch" => {
                    std::fs::create_dir_all(disk.join("1.0_0")).unwrap();
                    std::fs::write(
                        disk.join("1.0_0/manifest.json"),
                        r#"{"manifest_version":3,"name":"P","version":"1.0","key":"AQIDBA=="}"#,
                    )
                    .unwrap();
                }
                "disk-valid" => {
                    std::fs::create_dir_all(disk.join("1.0_0")).unwrap();
                    std::fs::write(disk.join("1.0_0/manifest.json"), manifest).unwrap();
                }
                "manual-empty" => std::fs::create_dir_all(&manual).unwrap(),
                "manual-file" => {
                    std::fs::create_dir_all(manual.parent().unwrap()).unwrap();
                    std::fs::write(&manual, "x").unwrap();
                }
                "manual-broken" => {
                    std::fs::create_dir_all(manual.parent().unwrap()).unwrap();
                    symlink(dir.join("no-such-target"), &manual).unwrap();
                }
                "manual-loop" => {
                    std::fs::create_dir_all(manual.parent().unwrap()).unwrap();
                    symlink(&manual, &manual).unwrap();
                }
                "manual-manifest-corrupt" => {
                    std::fs::create_dir_all(manual.join("1.0")).unwrap();
                    std::fs::write(manual.join("1.0/manifest.json"), "{bad").unwrap();
                }
                "manual-valid-no-line" => {
                    std::fs::create_dir_all(manual.join("1.0")).unwrap();
                    std::fs::write(manual.join("1.0/manifest.json"), manifest).unwrap();
                }
                "manual-valid-direct" => {
                    std::fs::create_dir_all(&manual).unwrap();
                    std::fs::write(manual.join("manifest.json"), manifest).unwrap();
                }
                _ => unreachable!(),
            }
            std::fs::write(dir.join("extensions-pinned.txt"), format!("{id}\r\n")).unwrap();
            // بطاقة شجرة يدوية واحدة معلنة لصورها،
            // وبطاقة يتيم قرصي لصور القرص.
            let unified = unified_extensions(&dir);
            let cards: Vec<_> = unified.iter().filter(|e| e.id == id).collect();
            if shape.starts_with("manual-") {
                assert_eq!(cards.len(), 1, "{shape}: {unified:?}");
                assert_eq!(
                    cards[0].migration,
                    MigrationStatus::Blocked(if *valid {
                        "manual-tree-not-registered"
                    } else {
                        "manual-tree-invalid"
                    }),
                    "{shape}"
                );
                assert!(!cards[0].registered && !cards[0].enabled, "{shape}");
            }
            let report = apply_startup(&dir);
            if *valid {
                assert_eq!(
                    report.pin_legacy_kept,
                    vec![(id.clone(), "not-registered")],
                    "{shape}: {report:?}"
                );
                assert!(report.pin_legacy_dropped.is_empty(), "{shape}");
                assert_eq!(
                    std::fs::read(dir.join("extensions-pinned.txt")).unwrap(),
                    format!("{id}\r\n").as_bytes(),
                    "{shape}: kept bytes"
                );
            } else {
                assert!(report.pin_legacy_kept.is_empty(), "{shape}: {report:?}");
                assert_eq!(
                    report.pin_legacy_dropped,
                    vec![(
                        id.clone(),
                        if *shape == "orphan-none" {
                            "not-registered"
                        } else {
                            "invalid-presence"
                        }
                    )],
                    "{shape}: {report:?}"
                );
                assert_eq!(
                    std::fs::read(dir.join("extensions-pinned.txt")).unwrap(),
                    b"",
                    "{shape}: cleaned"
                );
            }
            assert!(!pinned_extension_ids(&dir).contains(&id), "{shape}");
            // إعادة التسجيل: الصالح المحفوظ يعود مثبّتًا
            // قصدًا، والفاسد المنظَّف لا يعود أبدًا.
            let mut prefs = read_prefs(&dir).unwrap();
            prefs["extensions"]["settings"][&id] = serde_json::json!({
                "location": 1, "path": format!("{id}/1.0_0"),
                "manifest": {"manifest_version": 3, "name": "P", "version": "1.0"}});
            std::fs::write(prefs_path(&dir), prefs.to_string()).unwrap();
            let again = apply_startup(&dir);
            assert_eq!(again.pin_migrated, if *valid { 1 } else { 0 }, "{shape}");
            assert_eq!(pinned_extension_ids(&dir).contains(&id), *valid, "{shape}");
            let _ = std::fs::remove_dir_all(&dir);
        }
        // يدوي Ready بسطر (unpacked صالح بمسار آخر)
        // حضور صالح يُبقى، ومعطلة مسجلة تبقى سليمة
        // (مغطاة pinprrr02) ويتيم pending لا سطح له.
        let dir = temp_profile("pinprrrr02-manual-ready");
        seed_prefs(&dir, serde_json::json!({}));
        let manual_dir = dir.join("elsewhere-ext");
        let hash = write_ext(&manual_dir, "Elsewhere", "1.0");
        let info = parse_manifest(
            &std::fs::read_to_string(manual_dir.join("manifest.json")).unwrap(),
            &manual_dir.to_string_lossy(),
        )
        .unwrap();
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
        )
        .unwrap();
        std::fs::write(dir.join("extensions-pinned.txt"), format!("{}\n", info.id)).unwrap();
        let report = apply_startup(&dir);
        // رُحّلت وسُجّلت في الإقلاع نفسه فاستُورد pin.
        assert_eq!(report.pin_migrated, 1, "{report:?}");
        assert!(pinned_extension_ids(&dir).contains(&info.id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinprrrr03_ineligible_refused_reverse_surface_visible() {
        let dir = temp_profile("pinprrrr03-reverse");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        // عكسي: Preferences مكوّن وSecure مؤهل وقائمة
        // [a]: بطاقة مسجلة مرئية مثبّتة وتبديلها فكّ.
        seed_prefs(
            &dir,
            serde_json::json!({
                a: {"location": 5, "path": format!("{a}/1.0_0"),
                    "manifest": {"manifest_version": 3, "name": "Comp", "version": "1.0"}}
            }),
        );
        let mut prefs = read_prefs(&dir).unwrap();
        prefs["extensions"]["toolbar"] = serde_json::json!({"pinned_extensions": [a]});
        std::fs::write(prefs_path(&dir), prefs.to_string()).unwrap();
        std::fs::write(
            secure_prefs_path(&dir),
            format!(
                r#"{{"extensions":{{"settings":{{"{a}":{{"location":1,"path":"{a}/1.0_0","manifest":{{"manifest_version":3,"name":"Secure Ext","version":"1.0"}}}}}}}}}}"#
            ),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        let card = unified.iter().find(|e| e.id == a).expect("reverse card");
        assert!(card.registered && card.location == Some(1), "{card:?}");
        assert!(pinned_extension_ids(&dir).contains(a));
        assert_eq!(queue_pin_toggle(&dir, a), Ok(false));
        let _ = std::fs::remove_file(dir.join("extensions-pin-pending.txt"));
        // تعارض أمامي: Preferences مؤهل وSecure مكوّن:
        // لا بطاقة، ونية التثبيت مرفوضة عند الكتابة
        // بلا ملف نية يبقى.
        seed_pin_native(&dir, a, Some(serde_json::json!([a])));
        std::fs::write(
            secure_prefs_path(&dir),
            format!(r#"{{"extensions":{{"settings":{{"{a}":{{"location":5}}}}}}}}"#),
        )
        .unwrap();
        assert!(unified_extensions(&dir).iter().all(|e| e.id != a));
        assert!(!pinned_extension_ids(&dir).contains(a));
        assert_eq!(queue_pin_toggle(&dir, a), Err("pin-ineligible"));
        assert!(!dir.join("extensions-pin-pending.txt").exists());
        // نية applied فعّالة لغير مؤهل تسقط في الحسم
        // بعدّاد معلن لا تُفرض (بوابة المزامنة الحية
        // في وحدة C++ على PinIntentDroppedIneligible).
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{a}\t1\tapplied\t{}\n", now_ms()),
        )
        .unwrap();
        let report = apply_startup(&dir);
        assert_eq!(report.pin_dropped, 1, "{report:?}");
        assert_eq!(report.pin_applied, 0, "{report:?}");
        assert!(!dir.join("extensions-pin-pending.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinpr03_future_applied_stamp_never_overrides_native() {
        let dir = temp_profile("pinpr03-future");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let ten_years = now_ms() + 10 * 365 * 24 * 3600 * 1000;
        // ختم +10 سنوات وفكّ أصلي ([]): لا يُبعث إقلاعًا
        // ولا سطحًا، ويُسقط تاريخيًا معلنًا.
        seed_pin_native(&dir, a, Some(serde_json::json!([])));
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{a}\t1\tapplied\t{ten_years}\n"),
        )
        .unwrap();
        assert!(!pinned_extension_ids(&dir).contains(a));
        let report = apply_startup(&dir);
        assert_eq!(report.pin_history_dropped, 1, "{report:?}");
        assert_eq!(report.pin_applied, 0, "{report:?}");
        assert!(chromium_pinned_ids(&dir).is_empty());
        // عكسه عند الخروج: applied فكّ مستقبلي لا يفكّ
        // تثبيتًا أصليًا قائمًا.
        seed_pin_native(&dir, a, Some(serde_json::json!([a])));
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{a}\t0\tapplied\t{ten_years}\n"),
        )
        .unwrap();
        assert!(pinned_extension_ids(&dir).contains(a));
        let resolved = apply_pin_at_shutdown(&dir).unwrap();
        assert_eq!(resolved.history_dropped, 1, "{resolved:?}");
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        // ساعة فوق الهامش (ساعة كاملة) تاريخي كذلك.
        seed_pin_native(&dir, a, Some(serde_json::json!([])));
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{a}\t1\tapplied\t{}\n", now_ms() + 3600 * 1000),
        )
        .unwrap();
        let report = apply_startup(&dir);
        assert_eq!(report.pin_history_dropped, 1, "{report:?}");
        assert!(chromium_pinned_ids(&dir).is_empty());
        // داخل الهامش (60 ثانية): تطبيق حي غير ملتزم
        // يبقى فعّالًا ويُحسم.
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{a}\t1\tapplied\t{}\n", now_ms() + 60 * 1000),
        )
        .unwrap();
        assert!(pinned_extension_ids(&dir).contains(a));
        let report = apply_startup(&dir);
        assert_eq!(report.pin_applied, 1, "{report:?}");
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        // المعلقة بلا ختم تُطبق كما كانت باتجاهيها.
        std::fs::write(dir.join("extensions-pin-pending.txt"), format!("{a}\t0\n")).unwrap();
        let resolved = apply_pin_at_shutdown(&dir).unwrap();
        assert_eq!(resolved.applied, 1, "{resolved:?}");
        assert!(chromium_pinned_ids(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinpr06_garbage_only_announced_at_startup_legacy_surface() {
        let dir = temp_profile("pinpr06-garbage");
        let a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        // خردة + مكرر وحدهما بلا أي محفز آخر: إعلان
        // وتنظيف مكرر عند الإقلاع لا صمت.
        seed_pin_native(&dir, a, Some(serde_json::json!(["not-an-id", a, a])));
        let report = apply_startup(&dir);
        assert_eq!(report.pin_pref_garbage, 1, "{report:?}");
        assert_eq!(report.pin_pref_deduped, 1, "{report:?}");
        assert_eq!(
            chromium_pinned_raw(&dir),
            vec!["not-an-id".to_string(), a.to_string()]
        );
        // إقلاع ثانٍ: الخردة الباقية تُعلن من جديد.
        let again = apply_startup(&dir);
        assert_eq!(again.pin_pref_garbage, 1, "{again:?}");
        assert_eq!(again.pin_pref_deduped, 0, "{again:?}");
        // legacy مؤهل يظهر على السطح، ويتيمه لا،
        // وحسم الخروج يرجع id/سبب المنظّف معلنًا.
        seed_pin_native(&dir, a, Some(serde_json::json!([])));
        let d = "dddddddddddddddddddddddddddddddd";
        std::fs::write(dir.join("extensions-pinned.txt"), format!("{a}\n{d}\n")).unwrap();
        assert!(pinned_extension_ids(&dir).contains(a));
        assert!(!pinned_extension_ids(&dir).contains(d));
        let resolved = apply_pin_at_shutdown(&dir).unwrap();
        assert_eq!(resolved.migrated, 1, "{resolved:?}");
        assert!(resolved.legacy_kept.is_empty(), "{resolved:?}");
        assert_eq!(
            resolved.legacy_dropped,
            vec![(d.to_string(), "not-registered")],
            "{resolved:?}"
        );
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        assert_eq!(
            std::fs::read_to_string(dir.join("extensions-pinned.txt")).unwrap(),
            ""
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrate_unpacked_and_crx_then_manual_gone() {
        let dir = temp_profile("migrate");
        let ext_dir = dir.join("my-ext");
        let hash = write_ext(&ext_dir, "Unpacked MV3", "1.2");
        let crx_id = key_extension_id("AQIDBA==").unwrap();
        let crx_dir = dir.join("extensions").join(&crx_id).join("3.0");
        write_ext(&crx_dir, "CRX MV3", "3.0");
        std::fs::write(
            crx_dir.join("manifest.json"),
            r#"{"manifest_version":3,"name":"CRX MV3","version":"3.0","key":"AQIDBA==","content_scripts":[{"matches":["http://127.0.0.1/*"],"js":["c.js"]}]}"#,
        )
        .unwrap();
        let crx_hash = String::new();
        std::fs::write(
            dir.join("extensions.txt"),
            format!(
                "{}\t1\t{hash}\n{}\t0\t{crx_hash}\n",
                ext_dir.to_string_lossy(),
                crx_dir.to_string_lossy()
            ),
        )
        .unwrap();
        // معاينة بلا كتابة: جاهزتان.
        let before = unified_extensions(&dir);
        assert_eq!(before.len(), 2);
        assert!(before.iter().all(|e| e.migration == MigrationStatus::Ready));
        let report = apply_startup(&dir);
        assert_eq!(report.migrated.len(), 2, "{report:?}");
        assert!(report.dev_mode_enabled && developer_mode(&dir));
        assert_eq!(
            std::fs::read_to_string(dir.join("extensions.txt")).unwrap(),
            ""
        );
        assert!(!dir.join("extensions").join(&crx_id).exists());
        assert!(dir
            .join("Default/Extensions")
            .join(&crx_id)
            .join("3.0_0/manifest.json")
            .is_file());
        let after = unified_extensions(&dir);
        assert_eq!(after.len(), 2);
        assert!(after.iter().all(|e| e.source == ExtSource::Native));
        let unpacked = after.iter().find(|e| e.name == "Unpacked MV3").unwrap();
        assert!(unpacked.enabled && unpacked.location == Some(4));
        let crx = after.iter().find(|e| e.name == "CRX MV3").unwrap();
        assert!(!crx.enabled && crx.location == Some(1) && !crx.from_webstore);
        // إقلاع ثانٍ: لا عمل ولا انجراف.
        let again = apply_startup(&dir);
        assert!(again.migrated.is_empty() && again.blocked.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn blocked_reasons_and_duplicate_native_dedup() {
        let dir = temp_profile("blocked");
        // مكررة مع أصلية مسجلة بنفس المسار.
        let ext_dir = dir.join("dup-ext");
        let hash = write_ext(&ext_dir, "Dup", "1.0");
        let dup_id = unpacked_id(&canonical_string(&ext_dir));
        seed_prefs(
            &dir,
            serde_json::json!({
                dup_id.clone(): {"location": 4, "path": canonical_string(&ext_dir),
                    "manifest": {"manifest_version": 3, "name": "Dup", "version": "1.0"}}
            }),
        );
        // manifest تغيّر بعد الموافقة + مسار مفقود.
        let changed_dir = dir.join("changed-ext");
        write_ext(&changed_dir, "Changed", "1.0");
        std::fs::write(
            dir.join("extensions.txt"),
            format!(
                "{}\t1\t{hash}\n{}\t1\t{}\n{}\t1\t\n",
                ext_dir.to_string_lossy(),
                changed_dir.to_string_lossy(),
                "0".repeat(64),
                dir.join("gone-ext").to_string_lossy()
            ),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        // أصلية واحدة + محظورتان، بلا بطاقة مكررة.
        assert_eq!(unified.len(), 3, "{unified:?}");
        assert_eq!(unified.iter().filter(|e| e.name == "Dup").count(), 1);
        let report = apply_startup(&dir);
        assert_eq!(report.deduped, 1);
        let reasons: Vec<&str> = report.blocked.iter().map(|(_, r)| *r).collect();
        assert!(
            reasons.contains(&"manifest-changed-since-consent"),
            "{report:?}"
        );
        assert!(reasons.contains(&"path-missing"), "{report:?}");
        // المحظور باقٍ في الملف، المكرر خرج.
        let kept = std::fs::read_to_string(dir.join("extensions.txt")).unwrap();
        assert_eq!(kept.lines().count(), 2);
        assert!(!kept.contains("dup-ext"));
        // حارس الازدواج قبل أي ترحيل.
        let native = native_extensions(&dir);
        assert!(manual_is_native_duplicate(
            &dir,
            &dup_id,
            &ext_dir.to_string_lossy(),
            &native
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pending_disable_remove_and_stale_drop() {
        let dir = temp_profile("pending");
        let a = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
        let b = "ffffffffffffffffffffffffffffffff";
        for id in [a, b] {
            write_ext(
                &dir.join("Default/Extensions").join(id).join("1.0_0"),
                "Pend",
                "1.0",
            );
        }
        seed_prefs(
            &dir,
            serde_json::json!({
                a: {"location": 1, "path": format!("{a}/1.0_0"), "from_webstore": true,
                    "manifest": {"manifest_version": 3, "name": "A", "version": "1.0"}},
                b: {"location": 1, "path": format!("{b}/1.0_0"), "from_webstore": true,
                    "manifest": {"manifest_version": 3, "name": "B", "version": "1.0"}},
            }),
        );
        std::fs::write(dir.join("extensions-pinned.txt"), format!("{a}\n{b}\n")).unwrap();
        queue_native_action(&dir, "disable", a).unwrap();
        queue_native_action(&dir, "remove", b).unwrap();
        assert!(queue_native_action(&dir, "disable", "not-an-id").is_err());
        let report = apply_startup(&dir);
        assert_eq!(report.pending_applied.len(), 2, "{report:?}");
        let native = native_extensions(&dir);
        assert_eq!(native.len(), 1);
        assert_eq!(native[0].id, a);
        assert!(!native[0].enabled);
        assert!(!dir.join("Default/Extensions").join(b).exists());
        // CORE-EXT-PIN-POPUP: legacy a استُورد لتفضيل
        // Chromium، والمزالة b لا تدخله، والملف فرغ.
        assert_eq!(
            std::fs::read_to_string(dir.join("extensions-pinned.txt")).unwrap(),
            ""
        );
        assert_eq!(chromium_pinned_ids(&dir), vec![a.to_string()]);
        assert!(!dir.join("extensions-pending.txt").exists());
        // طابور قديم: الحالة تغيّرت في المدير (تفعيل)
        // قبل الإقلاع فسقط تعطيل مطابَق.
        queue_native_action(&dir, "enable", a).unwrap();
        let mut prefs = read_prefs(&dir).unwrap();
        prefs["extensions"]["settings"][a]
            .as_object_mut()
            .unwrap()
            .remove("disable_reasons");
        std::fs::write(prefs_path(&dir), prefs.to_string()).unwrap();
        let stale = apply_startup(&dir);
        assert_eq!(stale.pending_dropped, 1);
        assert!(stale.pending_applied.is_empty());
        assert!(native_extensions(&dir)[0].enabled);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn immediate_result_overlay_clears_stale_queue_and_pin_intent() {
        let dir = temp_profile("immediate");
        let a = "gggggggggggggggggggggggggggggggg";
        let b = "hhhhhhhhhhhhhhhhhhhhhhhhhhhhhhhh";
        for id in [a, b] {
            write_ext(
                &dir.join("Default/Extensions").join(id).join("1.0_0"),
                "Imm",
                "1.0",
            );
        }
        seed_prefs(
            &dir,
            serde_json::json!({
                a: {"location": 1, "path": format!("{a}/1.0_0"),
                    "manifest": {"manifest_version": 3, "name": "A", "version": "1.0"}},
                b: {"location": 1, "path": format!("{b}/1.0_0"),
                    "manifest": {"manifest_version": 3, "name": "B", "version": "1.0"}},
                // شاهد قبر إزالة Chromium الفارغ.
                "iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii": {},
            }),
        );
        assert!(native_extensions(&dir)
            .iter()
            .all(|e| e.id != "iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii"));
        assert_eq!(
            validate_native_action(&dir, "disable", "iiiiiiiiiiiiiiiiiiiiiiiiiiiiiiii"),
            Err("native-extension-not-registered")
        );
        // تحقق بلا كتابة، وحراسه كحراس الطابور.
        assert_eq!(validate_native_action(&dir, "disable", a), Ok(true));
        assert_eq!(
            validate_native_action(&dir, "disable", "not-an-id"),
            Err("invalid-native-action")
        );
        assert!(!dir.join("extensions-pending.txt").exists());
        // طابور قديم + خردة + نية pin: نجاح فوري يمسح
        // سطر المعرّف وحده والخردة حرفيًا.
        std::fs::write(
            dir.join("extensions-pending.txt"),
            format!("disable\t{a}\t1\njunk-line\r\nremove\t{b}\t1\n"),
        )
        .unwrap();
        std::fs::write(
            dir.join("extensions-pin-pending.txt"),
            format!("{b}\t1\npin-junk\n"),
        )
        .unwrap();
        // فشل لا يكتب ولا يغيّر سطحًا.
        assert_eq!(record_immediate_result(&dir, "disable", a, false), 0);
        assert!(
            native_extensions(&dir)
                .iter()
                .find(|e| e.id == a)
                .unwrap()
                .enabled
        );
        // تعطيل فوري: سطح معطّل ولو ملف التفضيل لم
        // يلتزم بعد، وسطر طابوره مسح وحده.
        assert_eq!(record_immediate_result(&dir, "disable", a, true), 1);
        assert!(
            !native_extensions(&dir)
                .iter()
                .find(|e| e.id == a)
                .unwrap()
                .enabled
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("extensions-pending.txt")).unwrap(),
            format!("junk-line\r\nremove\t{b}\t1\n")
        );
        // تفعيل فوري يعيدها، وإزالة فورية تخفي بطاقتها
        // ويتيمها القرصي وتمسح نية pin وخردتها تبقى.
        assert_eq!(record_immediate_result(&dir, "enable", a, true), 0);
        assert!(
            native_extensions(&dir)
                .iter()
                .find(|e| e.id == a)
                .unwrap()
                .enabled
        );
        assert_eq!(record_immediate_result(&dir, "remove", b, true), 1);
        assert!(native_extensions(&dir).iter().all(|e| e.id != b));
        assert_eq!(
            std::fs::read_to_string(dir.join("extensions-pending.txt")).unwrap(),
            "junk-line\r\n"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("extensions-pin-pending.txt")).unwrap(),
            "pin-junk\n"
        );
        // لا طابور فوري عند إقلاع تالٍ.
        let report = apply_startup(&dir);
        assert!(report.pending_applied.is_empty(), "{report:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn immr_tombstone_pin_dropped_at_shutdown_no_surface() {
        // ملاحظة مراجع IMMR: تفضيل pin بقي [id] بعد
        // إزالة فورية شاهدها {}؛ لا سطح له، وحسم
        // الخروج (والإقلاع بنفس resolve_pin) يسقطه
        // معلنًا not-registered فلا يعود عند إعادة
        // تثبيت.
        let dir = temp_profile("immr-tombstone-pin");
        let a = "jjjjjjjjjjjjjjjjjjjjjjjjjjjjjjjj";
        std::fs::create_dir_all(dir.join("Default")).unwrap();
        std::fs::write(
            prefs_path(&dir),
            serde_json::json!({"extensions": {
                "settings": {a: {}},
                "toolbar": {"pinned_extensions": [a]},
            }})
            .to_string(),
        )
        .unwrap();
        assert!(!pinned_extension_ids(&dir).contains(a));
        let resolved = apply_pin_at_shutdown(&dir).unwrap();
        assert_eq!(
            resolved.pref_dropped,
            vec![(a.to_string(), "not-registered")],
            "{resolved:?}"
        );
        assert!(chromium_pinned_ids(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn key_id_and_prefs_corruption_no_write() {
        // مفتاح معروف الشكل: معرّف ثابت a-p يختلف عن المسار.
        let id = key_extension_id("AQIDBA==").expect("key id");
        assert!(is_chromium_extension_id(&id));
        assert_eq!(id, key_extension_id("AQIDBA==").unwrap());
        assert!(key_extension_id("!!!").is_none());
        let dir = temp_profile("corrupt");
        std::fs::create_dir_all(dir.join("Default")).unwrap();
        std::fs::write(prefs_path(&dir), "{not json").unwrap();
        let ext_dir = dir.join("x-ext");
        let hash = write_ext(&ext_dir, "X", "1.0");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", ext_dir.to_string_lossy()),
        )
        .unwrap();
        let report = apply_startup(&dir);
        assert!(report.prefs_unreadable && report.migrated.is_empty());
        // لا دهس لملف فاسد ولا حذف يدوي.
        assert_eq!(
            std::fs::read_to_string(prefs_path(&dir)).unwrap(),
            "{not json"
        );
        assert!(std::fs::read_to_string(dir.join("extensions.txt"))
            .unwrap()
            .contains("x-ext"));
        let _ = std::fs::remove_dir_all(&dir);
    }
    fn write_ext_key(dir: &Path, name: &str, key: &str) -> String {
        std::fs::create_dir_all(dir).unwrap();
        let manifest = format!(
            r#"{{"manifest_version":3,"name":"{name}","version":"1.0","key":"{key}","content_scripts":[{{"matches":["http://127.0.0.1/*"],"js":["content.js"]}}]}}"#
        );
        std::fs::write(dir.join("manifest.json"), &manifest).unwrap();
        std::fs::write(dir.join("content.js"), "void 0;").unwrap();
        Sha256::digest(manifest.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    #[test]
    fn extu01_key_collision_blocked_shown_and_excluded() {
        let dir = temp_profile("extu01");
        let key_id = key_extension_id("AQIDBA==").unwrap();
        // أصلية مسجلة بمعرّف المفتاح في مكان آخر.
        seed_prefs(
            &dir,
            serde_json::json!({
                key_id.clone(): {"location": 1, "path": format!("{key_id}/1.0_0"),
                    "manifest": {"manifest_version": 3, "name": "Native Key", "version": "1.0", "key": "AQIDBA=="}}
            }),
        );
        let manual_dir = dir.join("manual-copy");
        let hash = write_ext_key(&manual_dir, "Manual Copy", "AQIDBA==");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
        )
        .unwrap();
        // معرّف التحميل نفسه صار معرّف المفتاح، وحارس
        // الازدواج يراه حتى لو مُرّرت بصمة المسار.
        let info = parse_manifest(
            &std::fs::read_to_string(manual_dir.join("manifest.json")).unwrap(),
            &manual_dir.to_string_lossy(),
        )
        .unwrap();
        assert_eq!(info.id, key_id);
        let native = native_extensions(&dir);
        assert!(manual_is_native_duplicate(
            &dir,
            &unpacked_id(&canonical_string(&manual_dir)),
            &manual_dir.to_string_lossy(),
            &native
        ));
        // بطاقة محظورة ظاهرة بجانب الأصلية، لا مخفية.
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 2, "{unified:?}");
        let blocked = unified
            .iter()
            .find(|e| e.source == ExtSource::ManualLegacy)
            .expect("blocked card shown");
        assert_eq!(
            blocked.migration,
            MigrationStatus::Blocked("id-collision-native")
        );
        assert!(!blocked.enabled && blocked.manual_line == Some(0));
        let report = apply_startup(&dir);
        assert!(report.migrated.is_empty(), "{report:?}");
        assert_eq!(
            report.blocked,
            vec![(key_id.clone(), "id-collision-native")]
        );
        // اليدوي باقٍ والأصلية لم تُدهس.
        assert!(std::fs::read_to_string(dir.join("extensions.txt"))
            .unwrap()
            .contains("manual-copy"));
        let prefs = read_prefs(&dir).unwrap();
        assert_eq!(
            prefs["extensions"]["settings"][&key_id]["location"],
            serde_json::json!(1)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extu03_component_entry_not_overwritten() {
        for location in [5u64, 10] {
            let dir = temp_profile(&format!("extu03-{location}"));
            let key_id = key_extension_id("AQIDBA==").unwrap();
            seed_prefs(
                &dir,
                serde_json::json!({
                    key_id.clone(): {"location": location, "path": "/opt/component",
                        "manifest": {"manifest_version": 3, "name": "Comp", "version": "1"}}
                }),
            );
            let manual_dir = dir.join("manual-comp");
            let hash = write_ext_key(&manual_dir, "Manual Comp", "AQIDBA==");
            std::fs::write(
                dir.join("extensions.txt"),
                format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
            )
            .unwrap();
            let unified = unified_extensions(&dir);
            assert_eq!(unified.len(), 1, "{unified:?}");
            assert_eq!(
                unified[0].migration,
                MigrationStatus::Blocked("component-entry-exists")
            );
            assert!(manual_is_native_duplicate(
                &dir,
                &key_id,
                &manual_dir.to_string_lossy(),
                &native_extensions(&dir)
            ));
            let report = apply_startup(&dir);
            assert!(report.migrated.is_empty(), "{report:?}");
            let prefs = read_prefs(&dir).unwrap();
            let entry = &prefs["extensions"]["settings"][&key_id];
            assert_eq!(entry["location"], serde_json::json!(location));
            assert_eq!(entry["path"], serde_json::json!("/opt/component"));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn extu04_rewrites_preserve_blocked_and_malformed_verbatim() {
        let dir = temp_profile("extu04");
        let ready_dir = dir.join("ready-ext");
        let hash = write_ext(&ready_dir, "Ready", "1.0");
        let missing = dir.join("gone-ext");
        let original = format!(
            "malformed-line-without-tabs\n{}\t1\t{hash}\n{}\t1\t\nfour\tfields\tare\tinvalid\n",
            ready_dir.to_string_lossy(),
            missing.to_string_lossy()
        );
        std::fs::write(dir.join("extensions.txt"), &original).unwrap();
        // معاينة: سطران مشوّهان بطاقتان محظورتان.
        let unified = unified_extensions(&dir);
        assert_eq!(
            unified
                .iter()
                .filter(|e| e.migration == MigrationStatus::Blocked("manual-line-invalid"))
                .count(),
            2,
            "{unified:?}"
        );
        let report = apply_startup(&dir);
        assert_eq!(report.migrated.len(), 1, "{report:?}");
        let kept = std::fs::read_to_string(dir.join("extensions.txt")).unwrap();
        assert_eq!(
            kept,
            format!(
                "malformed-line-without-tabs\n{}\t1\t\nfour\tfields\tare\tinvalid\n",
                missing.to_string_lossy()
            )
        );
        // فعل يدوي على سطر محدد لا يمس الباقي حرفيًا.
        let touched = manual_line_action(&dir, "disable", "", Some(1));
        assert_eq!(touched.len(), 1);
        let after = std::fs::read_to_string(dir.join("extensions.txt")).unwrap();
        assert!(after.starts_with("malformed-line-without-tabs\n"));
        assert!(after.contains(&format!("{}\t0\t\n", missing.to_string_lossy())));
        assert!(after.ends_with("four\tfields\tare\tinvalid\n"));
        // upsert تثبيت يحفظ المشوّه والمحظور.
        let new_dir = dir.join("new-ext");
        let new_hash = write_ext(&new_dir, "New", "1.0");
        assert!(manual_upsert_entry(
            &dir,
            &new_dir.to_string_lossy(),
            true,
            &new_hash
        ));
        let after = std::fs::read_to_string(dir.join("extensions.txt")).unwrap();
        assert!(after.contains("malformed-line-without-tabs"));
        assert!(after.contains("four\tfields\tare\tinvalid"));
        assert!(after.contains("new-ext"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extu05_partial_prefs_shape_no_write_honest_preview() {
        // إدخال junk + طابور: لا «مطبق» كذبًا.
        let dir = temp_profile("extu05-junk");
        std::fs::create_dir_all(dir.join("Default")).unwrap();
        let junk_prefs =
            r#"{"extensions":{"settings":{"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa":"junk"}}}"#;
        std::fs::write(prefs_path(&dir), junk_prefs).unwrap();
        let ext_dir = dir.join("ready-ext");
        let hash = write_ext(&ext_dir, "Ready", "1.0");
        let manual = format!("{}\t1\t{hash}\n", ext_dir.to_string_lossy());
        std::fs::write(dir.join("extensions.txt"), &manual).unwrap();
        std::fs::write(
            dir.join("extensions-pending.txt"),
            "disable\taaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\t1\n",
        )
        .unwrap();
        assert!(ext_prefs_unreadable(&dir));
        assert!(native_extensions(&dir).is_empty());
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("prefs-unreadable")
        );
        assert_eq!(
            queue_native_action(&dir, "disable", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            Err("prefs-unreadable")
        );
        let report = apply_startup(&dir);
        assert!(report.prefs_unreadable && report.migrated.is_empty());
        assert!(report.pending_applied.is_empty() && report.pending_dropped == 0);
        assert_eq!(
            std::fs::read_to_string(prefs_path(&dir)).unwrap(),
            junk_prefs
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("extensions.txt")).unwrap(),
            manual
        );
        assert!(dir.join("extensions-pending.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);

        // ui=junk: لا ترحيل معطّل صامت.
        let dir = temp_profile("extu05-ui");
        std::fs::create_dir_all(dir.join("Default")).unwrap();
        std::fs::write(
            prefs_path(&dir),
            r#"{"extensions":{"settings":{},"ui":"junk"}}"#,
        )
        .unwrap();
        let ext_dir = dir.join("ui-ext");
        let hash = write_ext(&ext_dir, "UI", "1.0");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", ext_dir.to_string_lossy()),
        )
        .unwrap();
        let report = apply_startup(&dir);
        assert!(report.prefs_unreadable && report.migrated.is_empty());
        assert!(!developer_mode(&dir));
        let _ = std::fs::remove_dir_all(&dir);

        // Secure Preferences فاسدة: لا تجاهل.
        let dir = temp_profile("extu05-secure");
        seed_prefs(&dir, serde_json::json!({}));
        std::fs::write(secure_prefs_path(&dir), "{corrupt").unwrap();
        let ext_dir = dir.join("secure-ext");
        let hash = write_ext(&ext_dir, "Secure", "1.0");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", ext_dir.to_string_lossy()),
        )
        .unwrap();
        assert!(ext_prefs_unreadable(&dir));
        let report = apply_startup(&dir);
        assert!(report.prefs_unreadable && report.migrated.is_empty());
        assert!(std::fs::read_to_string(dir.join("extensions.txt"))
            .unwrap()
            .contains("secure-ext"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extu06_preview_equals_startup_cases() {
        // وجهة CRX جزئية: معاينة محظورة = إقلاع محظور.
        let dir = temp_profile("extu06-dest");
        let crx_id = key_extension_id("AQIDBA==").unwrap();
        let crx_dir = dir.join("extensions").join(&crx_id).join("1.0");
        let hash = write_ext_key(&crx_dir, "Partial CRX", "AQIDBA==");
        let dest = dir.join("Default/Extensions").join(&crx_id).join("1.0_0");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("old.txt"), "stale").unwrap();
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", crx_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        let card = unified
            .iter()
            .find(|e| e.source == ExtSource::ManualLegacy)
            .expect("manual card");
        assert_eq!(
            card.migration,
            MigrationStatus::Blocked("destination-exists-different")
        );
        let report = apply_startup(&dir);
        assert!(report.migrated.is_empty(), "{report:?}");
        assert_eq!(
            report.blocked,
            vec![(crx_id.clone(), "destination-exists-different")]
        );
        let _ = std::fs::remove_dir_all(&dir);

        // يتيم + يدوي RegisterDisk: «ستُرحَّل» واحدة.
        let dir = temp_profile("extu06-orphan");
        let orphan_id = key_extension_id("AQIDBA==").unwrap();
        let orphan_dir = dir
            .join("Default/Extensions")
            .join(&orphan_id)
            .join("1.0_0");
        let hash = write_ext_key(&orphan_dir, "Orphan Ready", "AQIDBA==");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", orphan_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(unified[0].migration, MigrationStatus::Ready);
        let report = apply_startup(&dir);
        assert_eq!(report.migrated.len(), 1, "{report:?}");
        let _ = std::fs::remove_dir_all(&dir);

        // مكرر مفتاح ثانٍ: ظاهر محظور وباقٍ بعد الإقلاع.
        let dir = temp_profile("extu06-dup");
        let first = dir.join("first-copy");
        let second = dir.join("second-copy");
        let h1 = write_ext_key(&first, "First", "AQIDBA==");
        let h2 = write_ext_key(&second, "Second", "AQIDBA==");
        std::fs::write(
            dir.join("extensions.txt"),
            format!(
                "{}\t1\t{h1}\n{}\t1\t{h2}\n",
                first.to_string_lossy(),
                second.to_string_lossy()
            ),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 2, "{unified:?}");
        assert_eq!(unified[0].migration, MigrationStatus::Ready);
        assert_eq!(
            unified[1].migration,
            MigrationStatus::Blocked("duplicate-manual-entry")
        );
        let report = apply_startup(&dir);
        assert_eq!(report.migrated.len(), 1, "{report:?}");
        assert_eq!(report.deduped, 0, "{report:?}");
        let kept = std::fs::read_to_string(dir.join("extensions.txt")).unwrap();
        assert!(kept.contains("second-copy") && !kept.contains("first-copy"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn extu02_singleton_owner_blocks_startup_writes() {
        let dir = temp_profile("extu02");
        let ext_dir = dir.join("ready-ext");
        let hash = write_ext(&ext_dir, "Ready", "1.0");
        let manual = format!("{}\t1\t{hash}\n", ext_dir.to_string_lossy());
        std::fs::write(dir.join("extensions.txt"), &manual).unwrap();
        std::fs::write(
            dir.join("extensions-pending.txt"),
            "disable\taaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\t1\n",
        )
        .unwrap();
        // عملية أب حية سطر أمرها لا يحمل البروفايل: لا حجب.
        std::os::unix::fs::symlink(
            format!("host-{}", std::process::id()),
            dir.join("SingletonLock"),
        )
        .unwrap();
        assert!(!profile_owned_by_other(&dir));
        std::fs::remove_file(dir.join("SingletonLock")).unwrap();
        // مالك حي أمره يحمل مسار البروفايل: حجب كامل.
        // bash يبقى والدًا بسطر أمر يحمل مسار البروفايل
        // (sh قد يستبدل نفسه بـsleep فيضيع المسار).
        let mut child = std::process::Command::new("bash")
            .arg("-c")
            .arg("sleep 30; :")
            .arg(dir.to_string_lossy().into_owned())
            .spawn()
            .unwrap();
        std::os::unix::fs::symlink(format!("host-{}", child.id()), dir.join("SingletonLock"))
            .unwrap();
        // انتظر exec الولد حتى يظهر مسار البروفايل في
        // سطر أمره (قبلها يحمل سطر أمر الأب).
        let mut owned = false;
        for _ in 0..100 {
            if profile_owned_by_other(&dir) {
                owned = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(owned);
        let report = apply_startup(&dir);
        assert!(report.profile_in_use && report.migrated.is_empty());
        assert!(report.pending_applied.is_empty());
        assert_eq!(
            std::fs::read_to_string(dir.join("extensions.txt")).unwrap(),
            manual
        );
        assert!(dir.join("extensions-pending.txt").exists());
        assert!(!prefs_path(&dir).exists());
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extur01_pending_remove_keeps_blocked_manual_files() {
        // أصلية مسجلة + يدوي CRX محظور تصادمًا بنفس
        // المعرّف ملفاته في profile/extensions/<id>:
        // إزالة الأصلية لا تمحو ملفات اليدوي الباقي.
        let dir = temp_profile("extur01");
        let key_id = key_extension_id("AQIDBA==").unwrap();
        let native_dir = dir.join("Default/Extensions").join(&key_id).join("1.0_0");
        write_ext_key(&native_dir, "Native", "AQIDBA==");
        seed_prefs(
            &dir,
            serde_json::json!({
                key_id.clone(): {"location": 1, "path": format!("{key_id}/1.0_0"),
                    "manifest": {"manifest_version": 3, "name": "Native", "version": "1.0", "key": "AQIDBA=="}}
            }),
        );
        let manual_dir = dir.join("extensions").join(&key_id).join("2.0");
        let hash = write_ext_key(&manual_dir, "Blocked Manual", "AQIDBA==");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
        )
        .unwrap();
        queue_native_action(&dir, "remove", &key_id).unwrap();
        let report = apply_startup(&dir);
        assert_eq!(report.pending_applied.len(), 1, "{report:?}");
        assert_eq!(
            report.blocked,
            vec![(key_id.clone(), "id-collision-native")]
        );
        // ملفات الأصلية ذهبت، ملفات اليدوي الباقي سليمة.
        assert!(!dir.join("Default/Extensions").join(&key_id).exists());
        assert!(manual_dir.join("manifest.json").is_file());
        assert!(manual_dir.join("content.js").is_file());
        // إقلاع ثانٍ: لا path-missing؛ صار جاهز ترحيل
        // بعد زوال التصادم فيُرحَّل فعلًا.
        let again = apply_startup(&dir);
        assert_eq!(again.migrated.len(), 1, "{again:?}");
        assert!(again.blocked.is_empty(), "{again:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extur03_native_manifest_key_mismatch_collides() {
        // أصلية مسجلة A وmanifestها (مضمّن وقرصي)
        // بمفتاح B؛ يدوي بمفتاح B بمسار آخر محظور
        // معاينة وتحميلًا وحجز تثبيت.
        let dir = temp_profile("extur03");
        let reg_id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let key_id = key_extension_id("AQIDBA==").unwrap();
        assert_ne!(reg_id, key_id);
        let native_dir = dir.join("Default/Extensions").join(reg_id).join("1.0_0");
        write_ext_key(&native_dir, "Native Mismatch", "AQIDBA==");
        seed_prefs(
            &dir,
            serde_json::json!({
                reg_id: {"location": 1, "path": format!("{reg_id}/1.0_0"),
                    "manifest": {"manifest_version": 3, "name": "Native Mismatch", "version": "1.0", "key": "AQIDBA=="}}
            }),
        );
        let manual_dir = dir.join("manual-key-b");
        let hash = write_ext_key(&manual_dir, "Manual Key B", "AQIDBA==");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        let manual = unified
            .iter()
            .find(|e| e.source == ExtSource::ManualLegacy)
            .expect("manual card");
        assert_eq!(
            manual.migration,
            MigrationStatus::Blocked("id-collision-native")
        );
        assert!(!manual.enabled);
        assert!(manual_is_native_duplicate(
            &dir,
            &key_id,
            &manual_dir.to_string_lossy(),
            &native_extensions(&dir)
        ));
        assert!(native_id_reserved(&dir, &key_id));
        let report = apply_startup(&dir);
        assert!(report.migrated.is_empty(), "{report:?}");
        assert_eq!(report.blocked, vec![(key_id, "id-collision-native")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extur04_layout_duplicate_and_upsert_collapse() {
        // مكرر تخطيط CRX بلا مفتاح بمسار آخر: فحص
        // التثبيت يراه بمعرّف التخطيط الفعّال.
        let dir = temp_profile("extur04");
        let layout_id = "cccccccccccccccccccccccccccccccc";
        let first = dir.join("extensions").join(layout_id).join("1.0");
        let h1 = write_ext(&first, "Layout First", "1.0");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{h1}\n", first.to_string_lossy()),
        )
        .unwrap();
        let elsewhere = dir.join("elsewhere/extensions").join(layout_id).join("2.0");
        write_ext(&elsewhere, "Layout Second", "2.0");
        // الممرر بصمة مسار كما كان التثبيت يفعل.
        let path_hash = unpacked_id(&canonical_string(&elsewhere));
        assert!(manual_id_taken_by_other_path(
            &dir,
            &path_hash,
            &elsewhere.to_string_lossy()
        ));
        assert_eq!(
            manual_effective_id(&elsewhere.to_string_lossy()).as_deref(),
            Some(layout_id)
        );
        // إعادة تثبيت نفس المسار مع سطر مكرر مزروع:
        // upsert ينطوي لسطر واحد.
        std::fs::write(
            dir.join("extensions.txt"),
            format!(
                "{}\t1\t{h1}\n{}\t0\t{h1}\n",
                first.to_string_lossy(),
                first.to_string_lossy()
            ),
        )
        .unwrap();
        assert!(manual_upsert_entry(
            &dir,
            &first.to_string_lossy(),
            true,
            &h1
        ));
        let kept = std::fs::read_to_string(dir.join("extensions.txt")).unwrap();
        assert_eq!(kept.lines().count(), 1, "{kept}");
        assert!(kept.contains("\t1\t"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extur05_crlf_and_unterminated_bytes_preserved() {
        let dir = temp_profile("extur05");
        let target = dir.join("target-ext");
        let hash = write_ext(&target, "Target", "1.0");
        let missing = dir.join("gone-ext");
        // CRLF وبلا سطر أخير: تعطيل مستهدف لا يطبّع
        // بايتات غير المستهدف ولا يضيف نهاية أخيرة.
        let original = format!(
            "malformed-crlf\r\n{}\t1\t{hash}\r\n{}\t1\t",
            target.to_string_lossy(),
            missing.to_string_lossy()
        );
        std::fs::write(dir.join("extensions.txt"), &original).unwrap();
        let touched = manual_line_action(&dir, "disable", "", Some(1));
        assert_eq!(touched.len(), 1);
        let after = std::fs::read_to_string(dir.join("extensions.txt")).unwrap();
        assert_eq!(
            after,
            format!(
                "malformed-crlf\r\n{}\t0\t{hash}\r\n{}\t1\t",
                target.to_string_lossy(),
                missing.to_string_lossy()
            )
        );
        // إقلاع يرحّل المستهدف المعطّل ويبقي
        // المحظور/المشوّه ببايتاتهما كما هي تمامًا.
        let report = apply_startup(&dir);
        assert_eq!(report.migrated.len(), 1, "{report:?}");
        let after = std::fs::read_to_string(dir.join("extensions.txt")).unwrap();
        assert_eq!(
            after,
            format!("malformed-crlf\r\n{}\t1\t", missing.to_string_lossy())
        );
        // upsert جديد يلحق بنهاية CRLF الغالبة.
        let new_dir = dir.join("new-ext");
        let new_hash = write_ext(&new_dir, "New", "1.0");
        assert!(manual_upsert_entry(
            &dir,
            &new_dir.to_string_lossy(),
            true,
            &new_hash
        ));
        let after = std::fs::read_to_string(dir.join("extensions.txt")).unwrap();
        assert!(after.starts_with("malformed-crlf\r\n"), "{after:?}");
        assert!(after.contains(&format!("{}\t1\t\r\n", missing.to_string_lossy())));
        assert!(after.ends_with("\r\n"), "{after:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn extur06_singleton_owner_full_path_match_only() {
        // عملية حية على prof2 لا تحجب prof.
        let base = temp_profile("extur06");
        let prof = base.join("prof");
        let prof2 = base.join("prof2");
        std::fs::create_dir_all(&prof).unwrap();
        std::fs::create_dir_all(&prof2).unwrap();
        let mut child = std::process::Command::new("bash")
            .arg("-c")
            .arg("sleep 30; :")
            .arg(format!("--profile-dir={}", prof2.to_string_lossy()))
            .spawn()
            .unwrap();
        std::os::unix::fs::symlink(format!("host-{}", child.id()), prof.join("SingletonLock"))
            .unwrap();
        // انتظر exec حتى يظهر وسيط prof2.
        let mut seen = false;
        for _ in 0..100 {
            let cmdline =
                std::fs::read(format!("/proc/{}/cmdline", child.id())).unwrap_or_default();
            if String::from_utf8_lossy(&cmdline).contains("prof2") {
                seen = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(seen);
        assert!(!profile_owned_by_other(&prof));
        // نفس العملية مالكة prof2 فعلًا.
        std::os::unix::fs::symlink(format!("host-{}", child.id()), prof2.join("SingletonLock"))
            .unwrap();
        assert!(profile_owned_by_other(&prof2));
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn extur07_orphan_plus_keyless_register_disk_one_card() {
        // يتيم + يدوي RegisterDisk بلا مفتاح: بطاقة
        // واحدة محظورة manifest-key-missing لا اثنتان.
        let dir = temp_profile("extur07");
        let orphan_id = "dddddddddddddddddddddddddddddddd";
        let orphan_dir = dir.join("Default/Extensions").join(orphan_id).join("1.0_0");
        let hash = write_ext(&orphan_dir, "Orphan Keyless", "1.0");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", orphan_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(unified[0].id, orphan_id);
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("manifest-key-missing")
        );
        assert_eq!(unified[0].source, ExtSource::ManualLegacy);
        let report = apply_startup(&dir);
        assert!(report.migrated.is_empty(), "{report:?}");
        assert_eq!(
            report.blocked,
            vec![(orphan_id.to_string(), "manifest-key-missing")]
        );
        // بعد الإقلاع بطاقة واحدة باقية أيضًا.
        assert_eq!(unified_extensions(&dir).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exturr01_secure_manifest_key_mismatch_collides() {
        // Secure Preferences: إدخال مسجل A بمفتاح
        // manifest معرّفه B (مضمّن وقرصي)، وPreferences
        // فارغة سليمة، ويدوي بمفتاح B بمسار آخر:
        // محظور معاينة وتحميلًا وحجز تثبيت (EXTURR-01).
        let dir = temp_profile("exturr01");
        let reg_id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let key_id = key_extension_id("AQIDBA==").unwrap();
        assert_ne!(reg_id, key_id);
        let native_dir = dir.join("Default/Extensions").join(reg_id).join("1.0_0");
        write_ext_key(&native_dir, "Secure Native", "AQIDBA==");
        seed_prefs(&dir, serde_json::json!({}));
        std::fs::write(
            secure_prefs_path(&dir),
            serde_json::json!({"extensions": {"settings": {
                reg_id: {"location": 1, "path": format!("{reg_id}/1.0_0"),
                    "manifest": {"manifest_version": 3, "name": "Secure Native",
                        "version": "1.0", "key": "AQIDBA=="}}
            }}})
            .to_string(),
        )
        .unwrap();
        let manual_dir = dir.join("manual-key-b");
        let hash = write_ext_key(&manual_dir, "Manual Key B", "AQIDBA==");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        // PINPRRRR-03: بطاقة Secure المسجلة A ظاهرة
        // (كانت غير مرئية) وبطاقة اليدوي المحظور B
        // وحدها لمعرّفه؛ لا بطاقة يتيم ثانية لأيٍّ.
        assert_eq!(unified.len(), 2, "{unified:?}");
        assert!(unified
            .iter()
            .any(|e| e.id == reg_id && e.registered && e.source == ExtSource::Native));
        let manual = unified.iter().find(|e| e.id == key_id).unwrap();
        assert_eq!(manual.source, ExtSource::ManualLegacy);
        assert_eq!(
            manual.migration,
            MigrationStatus::Blocked("id-collision-native"),
            "{unified:?}"
        );
        assert!(!manual.enabled);
        assert!(manual_is_native_duplicate(
            &dir,
            &key_id,
            &manual_dir.to_string_lossy(),
            &native_extensions(&dir)
        ));
        assert!(native_id_reserved(&dir, &key_id));
        let report = apply_startup(&dir);
        assert!(report.migrated.is_empty(), "{report:?}");
        assert_eq!(report.blocked, vec![(key_id, "id-collision-native")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exturr02_register_disk_keyless_blocks_duplicate_install() {
        // قائم RegisterDisk بلا مفتاح بمعرّف وجهته B:
        // فحص التثبيت يحجب unpacked بمفتاح B بمسار
        // آخر كما المعاينة duplicate (EXTURR-02)،
        // ولو manifest القائم مفقود.
        let dir = temp_profile("exturr02");
        let dest_id = key_extension_id("AQIDBA==").unwrap();
        let existing = dir.join("Default/Extensions").join(&dest_id).join("1.0_0");
        let hash = write_ext(&existing, "Register Disk Keyless", "1.0");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", existing.to_string_lossy()),
        )
        .unwrap();
        let candidate = dir.join("candidate-key-b");
        write_ext_key(&candidate, "Candidate Key B", "AQIDBA==");
        assert!(manual_id_taken_by_other_path(
            &dir,
            &dest_id,
            &candidate.to_string_lossy()
        ));
        // نفس المسار إعادة تثبيت لا مكرر آخر.
        assert!(!manual_id_taken_by_other_path(
            &dir,
            &dest_id,
            &existing.to_string_lossy()
        ));
        // manifest القائم مفقود: وجهته ما زالت تحجب.
        std::fs::remove_file(existing.join("manifest.json")).unwrap();
        assert!(manual_id_taken_by_other_path(
            &dir,
            &dest_id,
            &candidate.to_string_lossy()
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exturr04_non_utf8_lines_preserved_upsert_queue_action_startup() {
        // سطر غير UTF-8 في extensions.txt والطابور:
        // upsert وفعل سطر وطابور وإقلاع تحفظ بايتاته
        // حرفيًا ولا تمحو الصالح (EXTURR-04).
        let dir = temp_profile("exturr04");
        let bad: &[u8] = b"bad-\xff\xfe-line\r\n";
        let valid = dir.join("valid-ext");
        let hash = write_ext(&valid, "Valid", "1.0");
        let mut original = bad.to_vec();
        original.extend_from_slice(format!("{}\t1\t{hash}\n", valid.to_string_lossy()).as_bytes());
        std::fs::write(dir.join("extensions.txt"), &original).unwrap();
        // معاينة: مشوّه + جاهز، لا عمى.
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 2, "{unified:?}");
        assert!(unified
            .iter()
            .any(|e| e.migration == MigrationStatus::Blocked("manual-line-invalid")));
        assert!(unified
            .iter()
            .any(|e| e.migration == MigrationStatus::Ready));
        // فعل سطر على الصالح وحده.
        let touched = manual_line_action(&dir, "disable", "", Some(1));
        assert_eq!(touched.len(), 1);
        let after = std::fs::read(dir.join("extensions.txt")).unwrap();
        let mut expected = bad.to_vec();
        expected.extend_from_slice(format!("{}\t0\t{hash}\n", valid.to_string_lossy()).as_bytes());
        assert_eq!(after, expected);
        // upsert جديد يلحق ولا يمحو.
        let new_dir = dir.join("new-ext");
        let new_hash = write_ext(&new_dir, "New", "1.0");
        assert!(manual_upsert_entry(
            &dir,
            &new_dir.to_string_lossy(),
            true,
            &new_hash
        ));
        let after = std::fs::read(dir.join("extensions.txt")).unwrap();
        assert!(after.starts_with(bad), "{after:?}");
        assert!(after
            .windows(new_dir.to_string_lossy().len())
            .any(|w| w == new_dir.to_string_lossy().as_bytes()));
        // إقلاع يرحّل الجاهز ويبقي المشوّه والمعطّل
        // ببايتاتهما (المعطّل يُرحَّل أيضًا فيخرج سطره؛
        // المشوّه وحده يبقى حرفيًا).
        let report = apply_startup(&dir);
        assert_eq!(report.migrated.len(), 2, "{report:?}");
        assert_eq!(
            std::fs::read(dir.join("extensions.txt")).unwrap(),
            bad.to_vec()
        );
        // طابور فيه سطر غير UTF-8: فعل جديد يُلحق
        // والمشوّه حرفي، وقراءة الطابور ترى الصالح.
        let native_id = native_extensions(&dir)[0].id.clone();
        std::fs::write(dir.join("extensions-pending.txt"), bad).unwrap();
        queue_native_action(&dir, "disable", &native_id).unwrap();
        let pending = std::fs::read(dir.join("extensions-pending.txt")).unwrap();
        assert!(pending.starts_with(bad), "{pending:?}");
        assert_eq!(read_pending(&dir).len(), 1);
        assert_eq!(read_pending(&dir)[0].id, native_id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn exturr06_singleton_owner_equivalent_path_forms() {
        // مالك SingletonLock بصيغة مكافئة (رابط رمزي،
        // /.، //، نسبي من مجلده الأب) يُرى في الحزام
        // الثاني، وصيغ prof2 المكافئة لا تحجب prof
        // (EXTURR-06).
        let base = temp_profile("exturr06");
        let prof = base.join("prof");
        let prof2 = base.join("prof2");
        std::fs::create_dir_all(&prof).unwrap();
        std::fs::create_dir_all(&prof2).unwrap();
        let link = base.join("prof-link");
        std::os::unix::fs::symlink(&prof, &link).unwrap();
        let cases: Vec<(String, Option<PathBuf>, bool)> = vec![
            (link.to_string_lossy().into_owned(), None, true),
            (format!("{}/.", prof.to_string_lossy()), None, true),
            (format!("{}//", prof.to_string_lossy()), None, true),
            (
                format!("--profile-dir={}/./", prof.to_string_lossy()),
                None,
                true,
            ),
            ("prof".to_string(), Some(base.clone()), true),
            ("./prof".to_string(), Some(base.clone()), true),
            (prof2.to_string_lossy().into_owned(), None, false),
            (format!("{}/.", prof2.to_string_lossy()), None, false),
            ("prof2".to_string(), Some(base.clone()), false),
        ];
        for (arg, cwd, expected) in cases {
            let mut cmd = std::process::Command::new("bash");
            cmd.arg("-c").arg("sleep 30; :").arg(&arg);
            if let Some(cwd) = &cwd {
                cmd.current_dir(cwd);
            }
            let mut child = cmd.spawn().unwrap();
            let _ = std::fs::remove_file(prof.join("SingletonLock"));
            std::os::unix::fs::symlink(format!("host-{}", child.id()), prof.join("SingletonLock"))
                .unwrap();
            // انتظر exec الولد حتى يظهر وسيطه.
            let mut seen = false;
            for _ in 0..100 {
                let cmdline =
                    std::fs::read(format!("/proc/{}/cmdline", child.id())).unwrap_or_default();
                if String::from_utf8_lossy(&cmdline).contains(&arg) {
                    seen = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(seen, "child arg {arg}");
            assert_eq!(
                profile_owned_by_other(&prof),
                expected,
                "arg={arg} cwd={cwd:?}"
            );
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn exturr07_orphan_plus_unclassifiable_manual_one_card() {
        // يتيم + يدوي RegisterDisk بمفتاح غير صالح /
        // نسخة manifest غير مدعومة / إصدار أقدم مفقود:
        // بطاقة وعدّ واحد في كل حالة (EXTURR-07).
        let orphan_id = "dddddddddddddddddddddddddddddddd";
        // (أ) مفتاح غير صالح.
        let dir = temp_profile("exturr07-key");
        let orphan_dir = dir.join("Default/Extensions").join(orphan_id).join("1.0_0");
        let hash = write_ext_key(&orphan_dir, "Orphan Bad Key", "!!!");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", orphan_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(unified[0].id, orphan_id);
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("manifest-key-invalid")
        );
        assert!(!unified[0].enabled);
        let _ = std::fs::remove_dir_all(&dir);
        // (ب) نسخة manifest غير مدعومة MV9.
        let dir = temp_profile("exturr07-mv9");
        let orphan_dir = dir.join("Default/Extensions").join(orphan_id).join("1.0_0");
        std::fs::create_dir_all(&orphan_dir).unwrap();
        let manifest = r#"{"manifest_version":9,"name":"Orphan MV9","version":"1.0"}"#;
        std::fs::write(orphan_dir.join("manifest.json"), manifest).unwrap();
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t\n", orphan_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(unified[0].id, orphan_id);
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("unsupported-manifest-version")
        );
        let _ = std::fs::remove_dir_all(&dir);
        // (ج) سطر يشير لإصدار أقدم بلا manifest واليتيم
        // بأحدث إصدار.
        let dir = temp_profile("exturr07-missing");
        let orphan_dir = dir.join("Default/Extensions").join(orphan_id).join("2.0_0");
        write_ext(&orphan_dir, "Orphan Newest", "2.0");
        let older = dir.join("Default/Extensions").join(orphan_id).join("1.0_0");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t\n", older.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(unified[0].id, orphan_id);
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("path-missing")
        );
        let report = apply_startup(&dir);
        assert!(report.migrated.is_empty(), "{report:?}");
        assert_eq!(
            report.blocked,
            vec![(orphan_id.to_string(), "path-missing")]
        );
        assert_eq!(unified_extensions(&dir).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exturrr01_orphan_reserves_id_install_load_one_card() {
        // يتيم قرصي B غير مسجل بمفتاح B: يحجز معرّفه
        // تثبيتًا (native_id_reserved لCRX موقّع A
        // بمفتاح B) وتحميلًا (manual_is_native_duplicate
        // لunpacked بمفتاح B بمسار آخر) كما المعاينة،
        // وبطاقة وعدّ واحد لا يتيم+يدوي (EXTURRR-01).
        let key_id = key_extension_id("AQIDBA==").unwrap();
        let dir = temp_profile("exturrr01-orphan");
        let orphan_dir = dir.join("Default/Extensions").join(&key_id).join("1.0_0");
        write_ext_key(&orphan_dir, "Orphan Key B", "AQIDBA==");
        seed_prefs(&dir, serde_json::json!({}));
        // يتيم وحده: بطاقته المحظورة ظاهرة ويحجز.
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("disk-orphan-not-registered")
        );
        assert!(native_id_reserved(&dir, &key_id));
        let manual_dir = dir.join("manual-key-b");
        let hash = write_ext_key(&manual_dir, "Manual Key B", "AQIDBA==");
        assert!(manual_is_native_duplicate(
            &dir,
            &key_id,
            &manual_dir.to_string_lossy(),
            &native_extensions(&dir)
        ));
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
        )
        .unwrap();
        // يدوي بنفس المعرّف بمسار آخر: بطاقة محظورة
        // واحدة بسببه، لا بطاقة يتيم ثانية.
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(unified[0].id, key_id);
        assert_eq!(unified[0].source, ExtSource::ManualLegacy);
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("id-collision-native")
        );
        assert!(!unified[0].enabled);
        let report = apply_startup(&dir);
        assert!(report.migrated.is_empty(), "{report:?}");
        assert_eq!(
            report.blocked,
            vec![(key_id.clone(), "id-collision-native")]
        );
        assert_eq!(unified_extensions(&dir).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
        // Secure مسجل A بمفتاح B + يتيم قرصي تحت B +
        // يدوي B بمسار آخر: بطاقة محظورة واحدة بنفس
        // B لا بطاقتان (EXTURRR-01 صورة ثالثة).
        let dir = temp_profile("exturrr01-secure-orphan");
        let reg_id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let secure_dir = dir.join("Default/Extensions").join(reg_id).join("1.0_0");
        write_ext_key(&secure_dir, "Secure Native", "AQIDBA==");
        let orphan_dir = dir.join("Default/Extensions").join(&key_id).join("1.0_0");
        write_ext_key(&orphan_dir, "Orphan Key B", "AQIDBA==");
        seed_prefs(&dir, serde_json::json!({}));
        std::fs::write(
            secure_prefs_path(&dir),
            serde_json::json!({"extensions": {"settings": {
                reg_id: {"location": 1, "path": format!("{reg_id}/1.0_0"),
                    "manifest": {"manifest_version": 3, "name": "Secure Native",
                        "version": "1.0", "key": "AQIDBA=="}}
            }}})
            .to_string(),
        )
        .unwrap();
        let manual_dir = dir.join("manual-key-b");
        let hash = write_ext_key(&manual_dir, "Manual Key B", "AQIDBA==");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        // PINPRRRR-03: A مسجلة Secure ببطاقتها، وB
        // بطاقة محظورة واحدة لا بطاقتان.
        assert_eq!(unified.len(), 2, "{unified:?}");
        assert_eq!(unified.iter().filter(|e| e.id == key_id).count(), 1);
        assert!(unified.iter().any(|e| e.id == reg_id && e.registered));
        let manual_b = unified.iter().find(|e| e.id == key_id).unwrap();
        assert_eq!(
            manual_b.migration,
            MigrationStatus::Blocked("id-collision-native")
        );
        assert!(manual_is_native_duplicate(
            &dir,
            &key_id,
            &manual_dir.to_string_lossy(),
            &native_extensions(&dir)
        ));
        assert!(native_id_reserved(&dir, &key_id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exturrrr01_unclassifiable_orphan_reserves_one_card() {
        // يتيم قرصي B غير قابل للتصنيف بأربع صور:
        // manifest فاسد JSON، manifest مفقود، مسار
        // إصداره ملف، مجلد معرّفه نفسه ملف. كل صورة
        // بطاقة محظورة واحدة وتحجز معرّفها تثبيتًا
        // (native_id_reserved) وتحميلًا
        // (manual_is_native_duplicate ليدوي بمفتاح B
        // بمسار آخر)، ومع يدوي مزروع بطاقة محظورة
        // واحدة بسببه لا بطاقتين وترحيل محظور واحد
        // (EXTURRRR-01).
        let key_id = key_extension_id("AQIDBA==").unwrap();
        for form in ["bad-json", "no-manifest", "version-file", "id-file"] {
            let dir = temp_profile(&format!("exturrrr01-{form}"));
            let id_dir = dir.join("Default/Extensions").join(&key_id);
            match form {
                "bad-json" => {
                    std::fs::create_dir_all(id_dir.join("1.0_0")).unwrap();
                    std::fs::write(id_dir.join("1.0_0/manifest.json"), "{not json").unwrap();
                }
                "no-manifest" => {
                    std::fs::create_dir_all(id_dir.join("1.0_0")).unwrap();
                }
                "version-file" => {
                    std::fs::create_dir_all(&id_dir).unwrap();
                    std::fs::write(id_dir.join("1.0_0"), "file").unwrap();
                }
                _ => {
                    std::fs::create_dir_all(id_dir.parent().unwrap()).unwrap();
                    std::fs::write(&id_dir, "file").unwrap();
                }
            }
            seed_prefs(&dir, serde_json::json!({}));
            let unified = unified_extensions(&dir);
            assert_eq!(unified.len(), 1, "{form}: {unified:?}");
            assert_eq!(unified[0].id, key_id, "{form}");
            assert_eq!(
                unified[0].migration,
                MigrationStatus::Blocked("disk-orphan-not-registered"),
                "{form}"
            );
            assert!(!unified[0].enabled && !unified[0].registered, "{form}");
            assert!(native_id_reserved(&dir, &key_id), "{form}");
            let manual_dir = dir.join("manual-key-b");
            let hash = write_ext_key(&manual_dir, "Manual Key B", "AQIDBA==");
            assert!(
                manual_is_native_duplicate(
                    &dir,
                    &key_id,
                    &manual_dir.to_string_lossy(),
                    &native_extensions(&dir)
                ),
                "{form}"
            );
            std::fs::write(
                dir.join("extensions.txt"),
                format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
            )
            .unwrap();
            let unified = unified_extensions(&dir);
            assert_eq!(unified.len(), 1, "{form}: {unified:?}");
            assert_eq!(unified[0].source, ExtSource::ManualLegacy, "{form}");
            assert_eq!(
                unified[0].migration,
                MigrationStatus::Blocked("id-collision-native"),
                "{form}"
            );
            assert!(!unified[0].enabled, "{form}");
            let report = apply_startup(&dir);
            assert!(report.migrated.is_empty(), "{form}: {report:?}");
            assert_eq!(
                report.blocked,
                vec![(key_id.clone(), "id-collision-native")],
                "{form}"
            );
            assert_eq!(unified_extensions(&dir).len(), 1, "{form}");
            let _ = std::fs::remove_dir_all(&dir);
        }
        // يدوي تخطيط CRX بمفتاح B فوق يتيم فاسد/ملف
        // معرّف: سبب المعاينة الأصلي نفسه
        // destination-exists-different/copy-failed،
        // بطاقة واحدة غير مفعّلة ولا تحميل.
        for (form, reason) in [
            ("bad-json", "destination-exists-different"),
            ("id-file", "copy-failed"),
        ] {
            let dir = temp_profile(&format!("exturrrr01-layout-{form}"));
            let id_dir = dir.join("Default/Extensions").join(&key_id);
            if form == "bad-json" {
                std::fs::create_dir_all(id_dir.join("1.0_0")).unwrap();
                std::fs::write(id_dir.join("1.0_0/manifest.json"), "{not json").unwrap();
            } else {
                std::fs::create_dir_all(id_dir.parent().unwrap()).unwrap();
                std::fs::write(&id_dir, "file").unwrap();
            }
            seed_prefs(&dir, serde_json::json!({}));
            let layout_dir = dir.join("extensions").join(&key_id).join("1.0");
            let hash = write_ext_key(&layout_dir, "Layout Key B", "AQIDBA==");
            assert!(manual_is_native_duplicate(
                &dir,
                &key_id,
                &layout_dir.to_string_lossy(),
                &native_extensions(&dir)
            ));
            std::fs::write(
                dir.join("extensions.txt"),
                format!("{}\t1\t{hash}\n", layout_dir.to_string_lossy()),
            )
            .unwrap();
            let unified = unified_extensions(&dir);
            assert_eq!(unified.len(), 1, "{form}: {unified:?}");
            assert_eq!(
                unified[0].migration,
                MigrationStatus::Blocked(reason),
                "{form}"
            );
            assert!(!unified[0].enabled, "{form}");
            let report = apply_startup(&dir);
            assert_eq!(report.blocked, vec![(key_id.clone(), reason)], "{form}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn exturrr02_dominant_terminator_is_majority() {
        // 3 أسطر LF وسطر CRLF واحد غير UTF-8: upsert
        // يلحق LF لا CRLF (EXTURRR-02). تعادل CRLF/LF
        // يبقي CRLF، وأغلبية CRLF تلحق CRLF.
        let dir = temp_profile("exturrr02");
        let mut original = Vec::new();
        original.extend_from_slice(b"one\ntwo\nthree\nbad-\xff\xfe\r\n");
        std::fs::write(dir.join("extensions.txt"), &original).unwrap();
        let new_dir = dir.join("new-ext");
        let new_hash = write_ext(&new_dir, "New", "1.0");
        assert!(manual_upsert_entry(
            &dir,
            &new_dir.to_string_lossy(),
            true,
            &new_hash
        ));
        let after = std::fs::read(dir.join("extensions.txt")).unwrap();
        assert!(after.starts_with(&original), "{after:?}");
        assert!(
            after.ends_with(b"\n") && !after.ends_with(b"\r\n"),
            "{after:?}"
        );
        // تعادل 2/2 (بذرة pin الحية EXTURR-05): CRLF.
        let tie: Vec<Vec<u8>> = vec![
            b"z\r\n".to_vec(),
            b"\r\n".to_vec(),
            b"a\n".to_vec(),
            b"a\n".to_vec(),
            b"junk".to_vec(),
        ];
        assert_eq!(dominant_terminator(&tie), b"\r\n");
        // أغلبية CRLF وغياب نهايات.
        let crlf: Vec<Vec<u8>> = vec![b"a\r\n".to_vec(), b"b\r\n".to_vec(), b"c\n".to_vec()];
        assert_eq!(dominant_terminator(&crlf), b"\r\n");
        assert_eq!(dominant_terminator(&[b"junk".to_vec()]), b"\n");
        assert_eq!(dominant_terminator(&[]), b"\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exturrrrr01_extensions_root_file_blocks_crx_preview_not_unpacked() {
        // Default/Extensions نفسه ملف (أو رابط لملف):
        // يدوي تخطيط CRX بمفتاح B معاينته copy-failed
        // كما إقلاعه لا Ready أبدًا، وunpacked خارجي
        // بمفتاح B جاهز ويُرحَّل location=4 فعلًا
        // (EXTURRRRR-01).
        let key_id = key_extension_id("AQIDBA==").unwrap();
        for form in ["file", "link-to-file"] {
            let dir = temp_profile(&format!("exturrrrr01-{form}"));
            seed_prefs(&dir, serde_json::json!({}));
            let root = dir.join("Default/Extensions");
            if form == "file" {
                std::fs::write(&root, "file").unwrap();
            } else {
                #[cfg(unix)]
                {
                    let target = dir.join("root-target");
                    std::fs::write(&target, "file").unwrap();
                    std::os::unix::fs::symlink(&target, &root).unwrap();
                }
                #[cfg(not(unix))]
                std::fs::write(&root, "file").unwrap();
            }
            assert!(extensions_root_blocked(&dir), "{form}");
            let layout_dir = dir.join("extensions").join(&key_id).join("1.0");
            let hash = write_ext_key(&layout_dir, "Layout Key B", "AQIDBA==");
            assert!(manual_is_internal_copy(&dir, &layout_dir.to_string_lossy()));
            std::fs::write(
                dir.join("extensions.txt"),
                format!("{}\t1\t{hash}\n", layout_dir.to_string_lossy()),
            )
            .unwrap();
            let unified = unified_extensions(&dir);
            assert_eq!(unified.len(), 1, "{form}: {unified:?}");
            assert_eq!(
                unified[0].migration,
                MigrationStatus::Blocked("copy-failed"),
                "{form}"
            );
            // بلا حجز معرّف قرصي يبقى يدويًا يُحقن
            // content scripts كما بقيّة المحظور بلا
            // يتيم؛ المحظور هو وعد الترحيل وحده.
            assert!(unified[0].enabled, "{form}");
            assert!(!manual_is_native_duplicate(
                &dir,
                &key_id,
                &layout_dir.to_string_lossy(),
                &native_extensions(&dir)
            ));
            let report = apply_startup(&dir);
            assert!(report.migrated.is_empty(), "{form}: {report:?}");
            assert_eq!(
                report.blocked,
                vec![(key_id.clone(), "copy-failed")],
                "{form}"
            );
            assert_eq!(
                unified_extensions(&dir)[0].migration,
                MigrationStatus::Blocked("copy-failed"),
                "{form}"
            );
            let _ = std::fs::remove_dir_all(&dir);
        }
        // غياب الجذر أو مجلده سليم، وunpacked يُرحَّل
        // فوق جذر ملف فعلًا.
        let dir = temp_profile("exturrrrr01-unpacked");
        seed_prefs(&dir, serde_json::json!({}));
        assert!(!extensions_root_blocked(&dir));
        std::fs::write(dir.join("Default/Extensions"), "file").unwrap();
        assert!(extensions_root_blocked(&dir));
        let manual_dir = dir.join("manual-key-b");
        let hash = write_ext_key(&manual_dir, "Unpacked Key B", "AQIDBA==");
        assert!(!manual_is_internal_copy(
            &dir,
            &manual_dir.to_string_lossy()
        ));
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(unified[0].migration, MigrationStatus::Ready);
        assert!(unified[0].enabled);
        let report = apply_startup(&dir);
        assert_eq!(report.migrated, vec![(key_id.clone(), 4)], "{report:?}");
        let native = native_extensions(&dir);
        assert_eq!(native.len(), 1, "{native:?}");
        assert!(native[0].registered && native[0].enabled);
        assert_eq!(native[0].location, Some(4));
        assert!(dir.join("Default/Extensions").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exturrrrr02_blocked_over_corrupt_orphan_shown_disabled() {
        // يدوي محظور فوق يتيم فاسد بأسباب
        // manifest-key-missing/invalid-version و
        // prefs فاسدة: بطاقة واحدة معطّلة لا مفتاح
        // مشغّل كاذب وهو محجوب تحميلًا؛ وبلا يتيم
        // يبقى مفعّلًا يُحقن (EXTURRRRR-02).
        let key_id = key_extension_id("AQIDBA==").unwrap();
        let seed_corrupt_orphan = |dir: &Path| {
            let orphan = dir.join("Default/Extensions").join(&key_id).join("1.0_0");
            std::fs::create_dir_all(&orphan).unwrap();
            std::fs::write(orphan.join("manifest.json"), "{not json").unwrap();
        };
        // (أ) تخطيط CRX بلا مفتاح فوق يتيم فاسد.
        let dir = temp_profile("exturrrrr02-keyless");
        seed_prefs(&dir, serde_json::json!({}));
        seed_corrupt_orphan(&dir);
        let layout_dir = dir.join("extensions").join(&key_id).join("1.0");
        let hash = write_ext(&layout_dir, "Keyless Layout", "1.0");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", layout_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("manifest-key-missing")
        );
        assert!(!unified[0].enabled, "{unified:?}");
        assert!(manual_is_native_duplicate(
            &dir,
            &key_id,
            &layout_dir.to_string_lossy(),
            &native_extensions(&dir)
        ));
        let report = apply_startup(&dir);
        assert_eq!(
            report.blocked,
            vec![(key_id.clone(), "manifest-key-missing")]
        );
        let _ = std::fs::remove_dir_all(&dir);
        // (ب) إصدار غير صالح بمفتاح B فوق يتيم فاسد.
        let dir = temp_profile("exturrrrr02-version");
        seed_prefs(&dir, serde_json::json!({}));
        seed_corrupt_orphan(&dir);
        let layout_dir = dir.join("extensions").join(&key_id).join("1..0");
        std::fs::create_dir_all(&layout_dir).unwrap();
        let manifest = r#"{"manifest_version":3,"name":"Bad Version","version":"1..0","key":"AQIDBA==","content_scripts":[{"matches":["http://127.0.0.1/*"],"js":["content.js"]}]}"#;
        std::fs::write(layout_dir.join("manifest.json"), manifest).unwrap();
        std::fs::write(layout_dir.join("content.js"), "void 0;").unwrap();
        let hash: String = Sha256::digest(manifest.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", layout_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("invalid-version")
        );
        assert!(!unified[0].enabled, "{unified:?}");
        assert!(manual_is_native_duplicate(
            &dir,
            &key_id,
            &layout_dir.to_string_lossy(),
            &native_extensions(&dir)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        // (ج) يدوي مفتاح B فوق يتيم فاسد وPreferences
        // فاسدة: بطاقة واحدة معطّلة ومحجوب تحميلًا.
        let dir = temp_profile("exturrrrr02-prefs");
        seed_corrupt_orphan(&dir);
        std::fs::write(prefs_path(&dir), "{corrupt").unwrap();
        let manual_dir = dir.join("manual-key-b");
        let hash = write_ext_key(&manual_dir, "Manual Key B", "AQIDBA==");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", manual_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("id-collision-native")
        );
        assert!(!unified[0].enabled, "{unified:?}");
        assert!(manual_is_native_duplicate(
            &dir,
            &key_id,
            &manual_dir.to_string_lossy(),
            &native_extensions(&dir)
        ));
        let report = apply_startup(&dir);
        assert!(report.prefs_unreadable && report.migrated.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
        // (د) بلا يتيم: بلا مفتاح يبقى مفعّلًا يُحقن،
        // وRegisterDisk الجاهز مفعّل كما سطره.
        let dir = temp_profile("exturrrrr02-no-orphan");
        seed_prefs(&dir, serde_json::json!({}));
        let layout_dir = dir.join("extensions").join(&key_id).join("1.0");
        let hash = write_ext(&layout_dir, "Keyless No Orphan", "1.0");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", layout_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("manifest-key-missing")
        );
        assert!(unified[0].enabled, "{unified:?}");
        assert!(!manual_is_native_duplicate(
            &dir,
            &key_id,
            &layout_dir.to_string_lossy(),
            &native_extensions(&dir)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let dir = temp_profile("exturrrrr02-register-ready");
        seed_prefs(&dir, serde_json::json!({}));
        let orphan_dir = dir.join("Default/Extensions").join(&key_id).join("1.0_0");
        let hash = write_ext_key(&orphan_dir, "Register Ready", "AQIDBA==");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", orphan_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(unified[0].migration, MigrationStatus::Ready);
        assert!(unified[0].enabled, "{unified:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exturrrrr03_corrupt_prefs_orphan_card_counted_reserved() {
        // Preferences فاسدة + يتيم فاسد: بطاقة محظورة
        // واحدة بعدّها وسبب يعلن السجل غير المقروء،
        // والحجز والرفض باقيان بلا كتابة
        // (EXTURRRRR-03). Secure فاسدة وحدها كذلك.
        let key_id = key_extension_id("AQIDBA==").unwrap();
        let dir = temp_profile("exturrrrr03-prefs");
        let orphan = dir.join("Default/Extensions").join(&key_id).join("1.0_0");
        std::fs::create_dir_all(&orphan).unwrap();
        std::fs::write(orphan.join("manifest.json"), "{not json").unwrap();
        std::fs::write(prefs_path(&dir), "{corrupt").unwrap();
        assert!(ext_prefs_unreadable(&dir));
        let native = native_extensions(&dir);
        assert_eq!(native.len(), 1, "{native:?}");
        assert_eq!(native[0].id, key_id);
        assert_eq!(native[0].name, key_id);
        assert!(!native[0].enabled && !native[0].registered);
        assert_eq!(
            native[0].migration,
            MigrationStatus::Blocked("disk-orphan-prefs-unreadable")
        );
        assert_eq!(unified_extensions(&dir).len(), 1);
        assert!(native_id_reserved(&dir, &key_id));
        let manual_dir = dir.join("manual-key-b");
        write_ext_key(&manual_dir, "Manual Key B", "AQIDBA==");
        assert!(manual_is_native_duplicate(
            &dir,
            &key_id,
            &manual_dir.to_string_lossy(),
            &native
        ));
        let report = apply_startup(&dir);
        assert!(report.prefs_unreadable && report.migrated.is_empty());
        assert_eq!(
            std::fs::read_to_string(prefs_path(&dir)).unwrap(),
            "{corrupt"
        );
        let _ = std::fs::remove_dir_all(&dir);
        // Secure فاسدة وPreferences سليمة: البطاقة
        // نفسها بسبب السجل غير المقروء لا غياب يقيني.
        let dir = temp_profile("exturrrrr03-secure");
        seed_prefs(&dir, serde_json::json!({}));
        let orphan = dir.join("Default/Extensions").join(&key_id).join("1.0_0");
        write_ext_key(&orphan, "Orphan Key B", "AQIDBA==");
        std::fs::write(secure_prefs_path(&dir), "{corrupt").unwrap();
        let native = native_extensions(&dir);
        assert_eq!(native.len(), 1, "{native:?}");
        assert_eq!(
            native[0].migration,
            MigrationStatus::Blocked("disk-orphan-prefs-unreadable")
        );
        assert!(!native[0].enabled && !native[0].registered);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exturrrrrr01_layout_path_forms_normalized_root_file() {
        // جذر Extensions ملف ومجلد تخطيط B بمفتاح B:
        // شرطة أخيرة ومقطع `.` ورابط وسيط لمجلد
        // extensions كلها InternalCopy قانونيًا كما
        // الصريحة، فلا التفاف على رفض التثبيت
        // (EXTURRRRRR-01)؛ ومزروعًا بأي صياغة معاينته
        // وإقلاعه copy-failed أبدًا.
        let key_id = key_extension_id("AQIDBA==").unwrap();
        let dir = temp_profile("exturrrrrr01-forms");
        seed_prefs(&dir, serde_json::json!({}));
        std::fs::write(dir.join("Default/Extensions"), "file").unwrap();
        assert!(extensions_root_blocked(&dir));
        let layout_dir = dir.join("extensions").join(&key_id).join("1.0");
        let hash = write_ext_key(&layout_dir, "Layout Key B", "AQIDBA==");
        let mut forms = vec![
            layout_dir.to_string_lossy().into_owned(),
            format!("{}/", layout_dir.to_string_lossy()),
            format!("{}/extensions/./{}/1.0", dir.to_string_lossy(), key_id),
            format!(
                "{}/extensions/{}/../{}/1.0",
                dir.to_string_lossy(),
                key_id,
                key_id
            ),
        ];
        #[cfg(unix)]
        {
            let link = dir.join("ext-link");
            std::os::unix::fs::symlink(dir.join("extensions"), &link).unwrap();
            forms.push(
                link.join(&key_id)
                    .join("1.0")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        for form in &forms {
            assert!(manual_is_internal_copy(&dir, form), "{form}");
            assert_eq!(
                manual_effective_id(form).as_deref(),
                Some(key_id.as_str()),
                "{form}"
            );
            assert_eq!(layout_extension_id(form).as_deref(), Some(key_id.as_str()));
        }
        // تخطيط خارج البروفايل ليس InternalCopy له.
        let outside = temp_profile("exturrrrrr01-outside");
        let outside_layout = outside.join("extensions").join(&key_id).join("1.0");
        write_ext_key(&outside_layout, "Outside Layout", "AQIDBA==");
        assert!(!manual_is_internal_copy(
            &dir,
            &format!("{}/", outside_layout.to_string_lossy())
        ));
        let _ = std::fs::remove_dir_all(&outside);
        // مزروع بصياغة مكافئة: بطاقة واحدة copy-failed
        // معاينةً وإقلاعًا، بلا ترحيل.
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", forms[1]),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(
            unified[0].migration,
            MigrationStatus::Blocked("copy-failed")
        );
        let report = apply_startup(&dir);
        assert!(report.migrated.is_empty(), "{report:?}");
        assert_eq!(report.blocked, vec![(key_id.clone(), "copy-failed")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exturrrrrr02_layout_registry_reservation_shown_disabled() {
        // يدوي تخطيط B بمفتاح C وبلا وجود قرصي B، مع
        // حجز سجلّي لB (Secure/مكوّن location=5/أصلية
        // A مفتاحها B): Ready لأن ترحيل C يصدق بعد
        // إعادة التشغيل، لكن معطّل بلا مفتاح مشغّل
        // كاذب لأنه لا يُحقن قبلها (EXTURRRRRR-02).
        let layout_id = key_extension_id("AQIDBA==").unwrap();
        let key_c = key_extension_id("BQIDBA==").unwrap();
        for form in ["secure", "component", "native-key"] {
            let dir = temp_profile(&format!("exturrrrrr02-{form}"));
            match form {
                "secure" => {
                    seed_prefs(&dir, serde_json::json!({}));
                    let secure = serde_json::json!({"extensions": {"settings": {
                        layout_id.clone(): {"location": 1,
                            "path": format!("{layout_id}/1.0_0"),
                            "manifest": {"manifest_version": 3,
                                "name": "Secure B", "version": "1.0"}}
                    }}});
                    std::fs::write(secure_prefs_path(&dir), secure.to_string()).unwrap();
                }
                "component" => {
                    seed_prefs(
                        &dir,
                        serde_json::json!({
                            layout_id.clone(): {"location": 5, "path": "/opt/comp-b",
                                "manifest": {"manifest_version": 3,
                                    "name": "Component B", "version": "1.0"}}
                        }),
                    );
                }
                _ => {
                    let native_a = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
                    seed_prefs(
                        &dir,
                        serde_json::json!({
                            native_a: {"location": 1,
                                "path": format!("{native_a}/1.0_0"),
                                "manifest": {"manifest_version": 3,
                                    "name": "Native A Key B", "version": "1.0",
                                    "key": "AQIDBA=="}}
                        }),
                    );
                }
            }
            assert!(!disk_id_present(&dir, &layout_id), "{form}: no disk B");
            let layout_dir = dir.join("extensions").join(&layout_id).join("1.0");
            let hash = write_ext_key(&layout_dir, "Layout B Key C", "BQIDBA==");
            std::fs::write(
                dir.join("extensions.txt"),
                format!("{}\t1\t{hash}\n", layout_dir.to_string_lossy()),
            )
            .unwrap();
            assert!(
                manual_is_native_duplicate(
                    &dir,
                    &key_c,
                    &layout_dir.to_string_lossy(),
                    &native_extensions(&dir)
                ),
                "{form}: load blocked"
            );
            let unified = unified_extensions(&dir);
            let manual: Vec<_> = unified.iter().filter(|e| !e.registered).collect();
            assert_eq!(manual.len(), 1, "{form}: {unified:?}");
            assert_eq!(manual[0].id, key_c, "{form}");
            assert_eq!(manual[0].migration, MigrationStatus::Ready, "{form}");
            assert!(!manual[0].enabled, "{form}: {unified:?}");
            // بعد إعادة التشغيل يصدق الترحيل: C
            // location=1 مسجلًا مفعّلًا كما سطره.
            let report = apply_startup(&dir);
            assert_eq!(
                report.migrated,
                vec![(key_c.clone(), 1)],
                "{form}: {report:?}"
            );
            let native = native_extensions(&dir);
            let migrated = native.iter().find(|e| e.id == key_c).unwrap();
            assert!(migrated.registered && migrated.enabled, "{form}");
            assert_eq!(migrated.location, Some(1), "{form}");
            let _ = std::fs::remove_dir_all(&dir);
        }
        // بلا حجز: Ready مفعّلًا يُحقن كما كان.
        let dir = temp_profile("exturrrrrr02-no-reservation");
        seed_prefs(&dir, serde_json::json!({}));
        let layout_dir = dir.join("extensions").join(&layout_id).join("1.0");
        let hash = write_ext_key(&layout_dir, "Layout B Key C", "BQIDBA==");
        std::fs::write(
            dir.join("extensions.txt"),
            format!("{}\t1\t{hash}\n", layout_dir.to_string_lossy()),
        )
        .unwrap();
        let unified = unified_extensions(&dir);
        assert_eq!(unified.len(), 1, "{unified:?}");
        assert_eq!(unified[0].migration, MigrationStatus::Ready);
        assert!(unified[0].enabled, "{unified:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
