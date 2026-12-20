//! ONYX RUST — منطق خطة المثبّت (نقي، بلا تنفيذ ويندوز بعد).
//!
//! التجربة والخطوات توأم Brave كما دُرست من مرجع brave-core
//! (SPEC-AR.md بنود 24-26): ملف setup صغير، نقرة واحدة، نافذة تقدم
//! فقط بلا معالج خيارات، تفضيل تثبيت نظامي مع رجوع هادئ لتثبيت
//! المستخدم عند رفض UAC، اختصارات سطح مكتب وقائمة ابدأ وشريط
//! مهام، فتح المتصفح على أول تشغيل، تحديث تلقائي بمهام مجدولة،
//! وإلغاء تثبيت يحفظ بيانات التصفح افتراضيًا.
//!
//! الهوية كلها لنا: الاسم والمسارات ومفاتيح التسجيل وGUID التطبيق
//! والأيقونة المعتمدة — لا شيء من Brave (لا GUID ولا URL ولا مفتاح).
//! هذا الملف يبني «الخطة» ويختبرها على أي نظام، وفي آخره منطق حزمة
//! المثبّت الحقيقي النقي (TEAM29). التنفيذ الفعلي الحالي لكل مستخدم
//! فقط (بلا UAC وبلا نظامي) في src/windows_exec.rs، وهو مجموعة
//! جزئية معلنة من خطة التوأم: لا تنزيل ولا مهام تحديث ولا تسجيل
//! متصفح افتراضي ولا خدمات ولا نقل بيانات من Brave/Chrome.

#![forbid(unsafe_code)]

/// اسم المنتج كما يظهر للمستخدم في كل مكان (SPEC بند 11).
pub const PRODUCT_NAME: &str = "ONYX RUST";
/// اسم الملف التنفيذي للمتصفح (مقابل brave.exe عند الأصل).
pub const BROWSER_EXE: &str = "onyx-rust.exe";
/// اسم ملف الإعداد الداخلي المحفوظ داخل مجلد الإصدار، كما يفعل
/// الأصل بـsetup.exe ليخدم التحديث وإلغاء التثبيت.
pub const SETUP_EXE: &str = "setup.exe";
/// مجلد الشركة/الهوية (مقابل BraveSoftware عند الأصل).
pub const VENDOR_DIR: &str = "ONYX";
/// GUID تطبيقنا الخاص، وُلّد عندنا لهذا المنتج — ليس GUID Brave.
pub const APP_GUID: &str = "{95B18868-0DAE-4E69-B22E-1A75ECE26260}";
/// الأيقونة المعتمدة (SPEC بند 25): تُستعمل كما هي، لا تُلمس ولا
/// تُعاد توليدها من المثبّت. المسار نسبي لجذر brave-rust.
pub const ICON_PATH: &str = "assets/onyx-rust-icon.ico";
/// بصمة الأيقونة المعتمدة وقت كتابة هذا الكود؛ سكربت بناء ويندوز
/// يتحقق منها قبل البناء حتى لا يدخل المثبّت بأيقونة مختلفة صامتًا.
/// أي تغيير مقصود للأيقونة يحدّث هذه البصمة بقرار صريح.
pub const ICON_SHA256: &str = "83d438a861c0f85a8c638c5a458a82a6a285f0ecd94d81e0a277e165166a2751";

/// قنوات الإصدار كما عند الأصل: مستقرة وبيتا وتطوير وليلي، كل
/// قناة تثبّت جنب الأخرى في مجلدها الخاص دون أن تلمس بيانات غيرها.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Beta,
    Dev,
    Nightly,
}

impl Channel {
    /// لاحقة مجلد المنتج (مقابل Brave-Browser-Beta إلخ عند الأصل).
    pub fn dir_suffix(self) -> &'static str {
        match self {
            Channel::Stable => "",
            Channel::Beta => "-Beta",
            Channel::Dev => "-Dev",
            Channel::Nightly => "-Nightly",
        }
    }
    /// اسم مجلد المنتج الكامل لهذه القناة.
    pub fn product_dir(self) -> String {
        format!("ONYX-RUST{}", self.dir_suffix())
    }
    /// اسم الاختصار كما يراه المستخدم.
    pub fn shortcut_name(self) -> String {
        match self {
            Channel::Stable => PRODUCT_NAME.to_string(),
            Channel::Beta => format!("{PRODUCT_NAME} Beta"),
            Channel::Dev => format!("{PRODUCT_NAME} Dev"),
            Channel::Nightly => format!("{PRODUCT_NAME} Nightly"),
        }
    }
    /// ProgId لملفات PDF/SVG (مقابل BraveFile عند الأصل،
    /// brave_shell_util.cc: القنوات الأربع لها أسماء مميزة).
    pub fn file_prog_id(self) -> &'static str {
        match self {
            Channel::Stable => "OnyxRustFile",
            Channel::Beta => "OnyxRustBFile",
            Channel::Dev => "OnyxRustDFile",
            Channel::Nightly => "OnyxRustSSFile",
        }
    }
    /// ProgId لصفحات الويب والروابط.
    pub fn html_prog_id(self) -> &'static str {
        match self {
            Channel::Stable => "OnyxRustHTML",
            Channel::Beta => "OnyxRustBHTML",
            Channel::Dev => "OnyxRustDHTML",
            Channel::Nightly => "OnyxRustSSHTML",
        }
    }
}

/// نطاق التثبيت: نظامي لكل المستخدمين أو للمستخدم الحالي فقط،
/// وهما النطاقان اللذان يقدمهما مثبت الأصل.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallScope {
    System,
    PerUser,
}

/// ما يطلبه ملف التثبيت من صلاحية المسؤول، مقابل وسم Omaha عند
/// الأصل (build/win/omaha/BUILD.gn): النسخة العادية
/// `needsadmin=prefers`، والصامتة `needsadmin=False&silent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeedsAdmin {
    /// اطلب UAC؛ إن رُفض أكمل تثبيت مستخدم دون خطأ ودون إزعاج.
    Prefers,
    /// لا تطلب UAC أبدًا (النسخة الصامتة/المؤسسات).
    Never,
    /// تثبيت نظامي صريح (`--system-level`): الرفض خطأ واضح.
    Required,
}

/// نتيجة محاولة رفع الصلاحية على ويندوز.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elevation {
    Granted,
    Denied,
    NotAttempted,
}

/// حسم النطاق كما يفعل الأصل بالضبط في تجربته: التفضيل لا يعني
/// الإجبار، والرفض لا يعني فشل التثبيت إلا عند الطلب الصريح.
pub fn decide_scope(
    needs_admin: NeedsAdmin,
    elevation: Elevation,
) -> Result<InstallScope, &'static str> {
    match (needs_admin, elevation) {
        (NeedsAdmin::Never, _) => Ok(InstallScope::PerUser),
        (_, Elevation::Granted) => Ok(InstallScope::System),
        (NeedsAdmin::Prefers, Elevation::Denied | Elevation::NotAttempted) => {
            Ok(InstallScope::PerUser)
        }
        (NeedsAdmin::Required, Elevation::Denied | Elevation::NotAttempted) => {
            Err("system-level install requires administrator approval")
        }
    }
}

/// جذور مسارات ويندوز كما تأتي من البيئة وقت التنفيذ؛ هنا نصوص
/// صريحة حتى تُختبر الخطة على لينكس دون ويندوز.
#[derive(Debug, Clone)]
pub struct WindowsRoots {
    /// عادة `C:\Program Files` (أو `(x86)` لبناء 32-bit).
    pub program_files: String,
    /// عادة `C:\Users\<user>\AppData\Local`.
    pub local_app_data: String,
    /// سطح مكتب المستخدم الحالي.
    pub desktop: String,
    /// قائمة ابدأ للمستخدم الحالي (Programs).
    pub start_menu_programs: String,
    /// مجلد تثبيت شريط المهام للمستخدم الحالي.
    pub taskbar_pinned: String,
}

fn join(parts: &[&str]) -> String {
    let mut out = String::new();
    for part in parts {
        let part = part.trim_matches('\\');
        if part.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\\');
        }
        out.push_str(part);
    }
    out
}

// ---- رجوع المجلدات المعروفة عند فشل SHGetKnownFolderPath ----
//
// على بيئات بلا ملف مستخدم كامل (GitHub Windows runner مثلًا) قد لا
// يوجد مجلد سطح المكتب أصلًا، فيرجع SHGetKnownFolderPath بـ
// 0x80070002 (ERROR_FILE_NOT_FOUND) ويفشل التثبيت كله قبل أي كتابة
// (run 50566757639). التنفيذ في windows_exec.rs يطلب KF_FLAG_CREATE
// أولًا ليُنشئ ويندوز المجلد، وإن فشل رغم ذلك يرجع هنا لمسارات
// البيئة القياسية لكل مستخدم: `%USERPROFILE%\Desktop` و
// `%APPDATA%\Microsoft\Windows\Start Menu\Programs` (وLocalAppData
// من `%LOCALAPPDATA%` أو `%USERPROFILE%\AppData\Local`)، ثم ينشئ
// المسارات قبل كتابة الاختصارات. الرجوع لا يتجاوز سطح مكتب معاد
// توجيهه (OneDrive مثلًا) لأن KnownFolder ينجح هناك أصلًا، ولا
// يخرج عن نطاق المستخدم الحالي أبدًا.

/// مسار ويندوز مطلق؟ محرك (`C:\...`) أو UNC (`\\server\share\...`).
/// الرجوع لمتغير بيئة نسبي/فارغ مرفوض: لا كتابة في مجلد عمل عشوائي.
pub fn is_absolute_windows_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    (bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/'))
        || path.starts_with(r"\\")
}

fn fallback_base(value: Option<&str>) -> Option<&str> {
    let value = value?.trim();
    if value.is_empty() || !is_absolute_windows_path(value) {
        return None;
    }
    Some(value)
}

fn fallback_join(base: Option<&str>, tail: &str) -> Option<String> {
    let base = fallback_base(base)?;
    let joined = join(&[base, tail]);
    // join يقص الشرطات الطرفية؛ بادئة UNC تُحفظ صراحة.
    let path = if base.starts_with(r"\\") {
        format!(r"\\{joined}")
    } else {
        joined
    };
    // حارس Brave/Chrome يبقى: متغير بيئة يشير داخل تثبيت أجنبي لا
    // يصبح وجهة اختصار/تثبيت عندنا مهما كان السبب.
    if is_foreign_browser_path(&path) {
        None
    } else {
        Some(path)
    }
}

/// `%USERPROFILE%\Desktop`
pub fn fallback_desktop(user_profile: Option<&str>) -> Option<String> {
    fallback_join(user_profile, "Desktop")
}

/// `%APPDATA%\Microsoft\Windows\Start Menu\Programs`
pub fn fallback_start_menu_programs(app_data: Option<&str>) -> Option<String> {
    fallback_join(app_data, r"Microsoft\Windows\Start Menu\Programs")
}

/// `%LOCALAPPDATA%`، وإلا `%USERPROFILE%\AppData\Local`.
pub fn fallback_local_app_data(
    local_app_data: Option<&str>,
    user_profile: Option<&str>,
) -> Option<String> {
    fallback_join(local_app_data, "").or_else(|| fallback_join(user_profile, r"AppData\Local"))
}

/// المسار الافتراضي المؤكد من عبد الله (2026-12-20): التثبيت لكل
/// مستخدم على C في `C:\Users\<user>\AppData\Local` حصرًا. LocalAppData
/// معاد توجيهه لمحرك آخر (D: مثلًا) أو UNC لا يُقبل وجهة تثبيت؛
/// المثبّت يرفض صراحة بدل أن يثبّت في مكان غير المتفق عليه صامتًا.
/// إلغاء التثبيت لا يمر بهذا الحارس حتى يبقى تنظيف تثبيت قديم ممكنًا.
pub fn is_default_c_local_app_data(path: &str) -> bool {
    let normalized = path.trim().trim_end_matches(['\\', '/']).replace('/', "\\");
    let lower = normalized.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix(r"c:\users\") else {
        return false;
    };
    // <user>\appdata\local بالضبط: لا مجلدات إضافية ولا صعود.
    let parts: Vec<&str> = rest.split('\\').collect();
    parts.len() == 3
        && !parts[0].is_empty()
        && parts[0] != "."
        && parts[0] != ".."
        && parts[1] == "appdata"
        && parts[2] == "local"
}

/// رفض صريح إن لم يكن جذر LocalAppData هو الافتراضي على C.
pub fn assert_default_c_local_app_data(path: &str) -> Result<(), String> {
    if is_default_c_local_app_data(path) {
        Ok(())
    } else {
        Err(format!(
            "refusing to install outside the confirmed default path on C \
             (C:/Users/<user>/AppData/Local/ONYX/ONYX-RUST): \
             LocalAppData resolved to {path}"
        ))
    }
}

/// KnownFolder أولًا دائمًا؛ الرجوع للبيئة عند فشله فقط (أو رجوعه
/// فارغًا). بلا رجوع صالح يبقى الخطأ الأصلي كما هو بلا إخفاء.
pub fn resolve_known_folder(
    primary: Result<String, String>,
    fallback: Option<String>,
) -> Result<String, String> {
    match primary {
        Ok(path) if !path.trim().is_empty() => Ok(path),
        Ok(_) => fallback.ok_or_else(|| "SHGetKnownFolderPath returned an empty path".to_string()),
        Err(e) => fallback.ok_or(e),
    }
}

/// كل مسارات التثبيت والبيانات لقناة ونطاق، ببنية الأصل نفسها:
/// `Application\<version>\` للملفات و`User Data\` منفصلة تمامًا
/// حتى لا يلمس التحديث أو إلغاء التثبيت بيانات المستخدم.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPaths {
    pub scope: InstallScope,
    pub channel: Channel,
    /// جذر المنتج: `...\ONYX\ONYX-RUST`
    pub product_root: String,
    /// `...\ONYX\ONYX-RUST\Application`
    pub application_dir: String,
    /// `...\ONYX\ONYX-RUST\Application\<version>`
    pub version_dir: String,
    /// `...\ONYX\ONYX-RUST\Application\onyx-rust.exe`
    pub browser_exe: String,
    /// `...\ONYX\ONYX-RUST\Application\<version>\setup.exe`
    pub setup_exe: String,
    /// بيانات المستخدم، دائمًا في LocalAppData حتى في التثبيت
    /// النظامي كما عند الأصل (brave_user_data_dir_win).
    pub user_data_dir: String,
    pub desktop_shortcut: String,
    pub start_menu_shortcut: String,
    pub taskbar_shortcut: String,
}

impl InstallPaths {
    pub fn new(roots: &WindowsRoots, scope: InstallScope, channel: Channel, version: &str) -> Self {
        let base = match scope {
            InstallScope::System => &roots.program_files,
            InstallScope::PerUser => &roots.local_app_data,
        };
        let product_root = join(&[base, VENDOR_DIR, &channel.product_dir()]);
        let application_dir = join(&[&product_root, "Application"]);
        let version_dir = join(&[&application_dir, version]);
        let user_data_dir = join(&[
            &roots.local_app_data,
            VENDOR_DIR,
            &channel.product_dir(),
            "User Data",
        ]);
        let shortcut = format!("{}.lnk", channel.shortcut_name());
        InstallPaths {
            scope,
            channel,
            browser_exe: join(&[&application_dir, BROWSER_EXE]),
            setup_exe: join(&[&version_dir, SETUP_EXE]),
            product_root,
            application_dir,
            version_dir,
            user_data_dir,
            desktop_shortcut: join(&[&roots.desktop, &shortcut]),
            start_menu_shortcut: join(&[&roots.start_menu_programs, &shortcut]),
            taskbar_shortcut: join(&[&roots.taskbar_pinned, &shortcut]),
        }
    }
}

/// مفاتيح التسجيل التي يكتبها المثبّت، ببنية الأصل (Clients/
/// ClientState للتحديث، Uninstall للإزالة، Capabilities للمتصفح
/// الافتراضي) وبأسمائنا وGUID الخاص بنا.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryPlan {
    /// HKLM أو HKCU حسب النطاق.
    pub hive: &'static str,
    pub clients_key: String,
    pub client_state_key: String,
    pub uninstall_key: String,
    pub start_menu_internet_key: String,
    pub registered_applications_value: String,
    pub capabilities_key: String,
    pub policies_key: String,
}

impl RegistryPlan {
    pub fn new(scope: InstallScope, channel: Channel) -> Self {
        let hive = match scope {
            InstallScope::System => "HKLM",
            InstallScope::PerUser => "HKCU",
        };
        let product = channel.product_dir();
        RegistryPlan {
            hive,
            clients_key: format!("Software\\{VENDOR_DIR}\\Update\\Clients\\{APP_GUID}"),
            client_state_key: format!("Software\\{VENDOR_DIR}\\Update\\ClientState\\{APP_GUID}"),
            uninstall_key: format!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{}",
                channel.shortcut_name()
            ),
            start_menu_internet_key: format!(
                "Software\\Clients\\StartMenuInternet\\{}",
                channel.shortcut_name()
            ),
            registered_applications_value: channel.shortcut_name(),
            capabilities_key: format!("Software\\{VENDOR_DIR}\\{product}\\Capabilities"),
            policies_key: format!("Software\\Policies\\{VENDOR_DIR}\\{product}"),
        }
    }
}

/// ارتباطات الملفات والروابط كما يسجلها الأصل: روابط http/https
/// وصفحات الويب على ProgId الصفحات، وPDF/SVG على ProgId الملفات
/// (brave_shell_util.cc: ShouldUseFileTypeProgId لـ.pdf و.svg فقط).
pub fn associations(channel: Channel) -> Vec<(&'static str, &'static str)> {
    let html = channel.html_prog_id();
    let file = channel.file_prog_id();
    vec![
        ("http", html),
        ("https", html),
        (".htm", html),
        (".html", html),
        (".shtml", html),
        (".xhtml", html),
        (".pdf", file),
        (".svg", file),
    ]
}

/// خطوات التثبيت بترتيب تجربة الأصل. لا توجد خطوة «معالج» ولا
/// خيارات: نقرة، تقدم، فتح المتصفح. أي خطوة إضافية هنا اختلاف
/// عن التوأم يجب أن يُعرض على عبد الله قبل إضافتها (SPEC بند 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStep {
    /// النسخة الصغيرة (stub) تنزّل الحزمة من خدمتنا نحن؛ النسخة
    /// الكاملة (standalone) تتخطى هذه الخطوة.
    DownloadPayload,
    /// التحقق من بصمة الحزمة وتوقيعها قبل أي كتابة.
    VerifyPayload,
    /// فك الأرشيف إلى مجلد الإصدار الجديد دون لمس القديم.
    ExtractToVersionDir,
    /// تسجيل عميل التحديث وحالته (pv/ap/UninstallString).
    RegisterUpdateClient,
    /// اختصارات سطح المكتب وقائمة ابدأ، ومحاولة شريط المهام
    /// بأفضل جهد (ويندوز 11 يقيّد التثبيت البرمجي؛ الفشل هنا
    /// لا يُفشل التثبيت أبدًا).
    CreateShortcuts,
    /// تسجيل القدرات حتى يظهر في اختيار المتصفح الافتراضي؛
    /// الاختيار نفسه يبقى للمستخدم داخل المتصفح/النظام.
    RegisterDefaultBrowserCapabilities,
    /// مهمتا التحديث المجدولتان (Machine/User حسب النطاق).
    ScheduleUpdateTasks,
    /// فتح المتصفح على تجربة أول تشغيل، إلا مع الصامت أو
    /// `--do-not-launch-browser` كما عند الأصل.
    LaunchFirstRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerVariant {
    /// ملف صغير ينزّل ثم يثبّت (تجربة التحميل الأساسية عند الأصل).
    StubOnline,
    /// حزمة كاملة دون اتصال.
    StandaloneOffline,
    /// صامت بلا UAC وبلا فتح، للمؤسسات والسكربتات.
    Silent,
}

impl InstallerVariant {
    pub fn file_name(self) -> &'static str {
        match self {
            InstallerVariant::StubOnline => "OnyxRustSetup.exe",
            InstallerVariant::StandaloneOffline => "OnyxRustStandaloneSetup.exe",
            InstallerVariant::Silent => "OnyxRustSilentSetup.exe",
        }
    }
    pub fn needs_admin(self) -> NeedsAdmin {
        match self {
            InstallerVariant::StubOnline | InstallerVariant::StandaloneOffline => {
                NeedsAdmin::Prefers
            }
            InstallerVariant::Silent => NeedsAdmin::Never,
        }
    }
    pub fn silent(self) -> bool {
        matches!(self, InstallerVariant::Silent)
    }
}

/// خطة تثبيت كاملة قابلة للعرض والاختبار قبل أي تنفيذ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallPlan {
    pub variant: InstallerVariant,
    pub scope: InstallScope,
    pub paths: InstallPaths,
    pub registry: RegistryPlan,
    pub steps: Vec<InstallStep>,
}

pub fn plan_install(
    roots: &WindowsRoots,
    variant: InstallerVariant,
    elevation: Elevation,
    channel: Channel,
    version: &str,
    do_not_launch: bool,
) -> Result<InstallPlan, &'static str> {
    let scope = decide_scope(variant.needs_admin(), elevation)?;
    let mut steps = Vec::new();
    if matches!(variant, InstallerVariant::StubOnline) {
        steps.push(InstallStep::DownloadPayload);
    }
    steps.push(InstallStep::VerifyPayload);
    steps.push(InstallStep::ExtractToVersionDir);
    steps.push(InstallStep::RegisterUpdateClient);
    steps.push(InstallStep::CreateShortcuts);
    steps.push(InstallStep::RegisterDefaultBrowserCapabilities);
    steps.push(InstallStep::ScheduleUpdateTasks);
    if !variant.silent() && !do_not_launch {
        steps.push(InstallStep::LaunchFirstRun);
    }
    Ok(InstallPlan {
        variant,
        scope,
        paths: InstallPaths::new(roots, scope, channel, version),
        registry: RegistryPlan::new(scope, channel),
        steps,
    })
}

/// خطة التحديث: مهمة مجدولة تتحقق دوريًا، تحديث تفاضلي إن وُجد
/// أرشيف الإصدار السابق (brave_setup_util: FindArchiveToPatch)
/// وإلا كامل، والإصدار الجديد جنب القديم حتى ينجح ثم يُنظَّف
/// القديم. بيانات المستخدم لا تُلمس في أي حال.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateKind {
    Delta,
    Full,
}

pub fn plan_update(previous_archive_available: bool, force_full: bool) -> UpdateKind {
    if previous_archive_available && !force_full {
        UpdateKind::Delta
    } else {
        UpdateKind::Full
    }
}

/// أسماء مهام التحديث المجدولة (مقابل BraveSoftwareUpdateTaskMachine/
/// User عند الأصل، updater/win_constants).
pub fn update_task_name(scope: InstallScope) -> &'static str {
    match scope {
        InstallScope::System => "OnyxRustUpdateTaskMachine",
        InstallScope::PerUser => "OnyxRustUpdateTaskUser",
    }
}

/// خطة إلغاء التثبيت كما عند الأصل: حوار تأكيد فيه خيار «حذف
/// بيانات التصفح أيضًا» غير مفعّل افتراضيًا، فتبقى البيانات إن
/// أعاد التثبيت. لا صفحة استبيان لنا بعد — عند الأصل توجد،
/// ومقابلها عندنا ينتظر خدمتنا الخاصة، فلا ننسخ رابط Brave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UninstallPlan {
    pub remove_application: bool,
    pub remove_shortcuts: bool,
    pub remove_registry: bool,
    pub remove_update_tasks: bool,
    /// إيقاف/إزالة خدماتنا المقابلة (VPN مثلًا) إن وُجدت، كما
    /// يزيل الأصل خدمة WireGuard عنده (install_worker.cc).
    pub remove_own_services: bool,
    pub delete_user_data: bool,
    pub post_uninstall_url: Option<&'static str>,
}

pub fn plan_uninstall(delete_browsing_data_checked: bool) -> UninstallPlan {
    UninstallPlan {
        remove_application: true,
        remove_shortcuts: true,
        remove_registry: true,
        // المثبّت الحقيقي لا ينشئ مهام تحديث ولا خدمات، فلا شيء
        // منهما يُزال ولا يُدّعى (TEAM29).
        remove_update_tasks: false,
        remove_own_services: false,
        delete_user_data: delete_browsing_data_checked,
        post_uninstall_url: None,
    }
}

/// وسائط سطر أوامر setup كما عند الأصل في معناها، بأسماء واضحة.
/// المجهول خطأ صريح لا تجاهل صامت.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupArgs {
    pub silent: bool,
    pub system_level: bool,
    pub do_not_launch_browser: bool,
    pub uninstall: bool,
    pub force_uninstall: bool,
    pub delete_profile: bool,
    /// تنفيذ فعلي (تثبيت إن وُجدت حزمة مضمّنة؛ بلا حزمة رفض صريح).
    pub execute: bool,
    /// عرض الخطة فقط دون كتابة، حتى مع وجود حزمة.
    pub dry_run: bool,
    /// داخلي: نسخة إلغاء التثبيت المؤقتة في %TEMP% (لا تُرحَّل).
    pub from_temp: bool,
    pub verbose_logging: bool,
    pub check_for_update: bool,
    pub previous_version: Option<String>,
    /// تحديث ذاتي: انتظر خروج كل عمليات `onyx-rust.exe` (حتى 60
    /// ثانية) قبل أي كتابة فوق `Application`، حتى لا تكون ملفات
    /// المتصفح الجاري مقفلة أثناء الاستبدال. المضيف يمررها حين
    /// يطلق المثبّت المنزّل ثم يخرج هو نفسه.
    pub wait_for_onyx_exit: bool,
    /// تحديث ذاتي: شغّل المتصفح بعد نجاح التثبيت حتى مع
    /// `--silent` (المستخدم كان يتصفح قبل التحديث). لا يتجاوز
    /// `--do-not-launch-browser` الصريح.
    pub launch_after_update: bool,
}

pub fn parse_args<I, S>(args: I) -> Result<SetupArgs, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = SetupArgs::default();
    for arg in args {
        let arg = arg.as_ref();
        match arg {
            "--silent" => out.silent = true,
            "--system-level" => out.system_level = true,
            "--do-not-launch-browser" => out.do_not_launch_browser = true,
            "--uninstall" => out.uninstall = true,
            "--force-uninstall" => {
                out.uninstall = true;
                out.force_uninstall = true;
            }
            "--delete-profile" => out.delete_profile = true,
            "--execute" => out.execute = true,
            "--dry-run" => out.dry_run = true,
            "--from-temp" => out.from_temp = true,
            "--verbose-logging" => out.verbose_logging = true,
            "--check-for-update" => out.check_for_update = true,
            "--wait-for-onyx-exit" => out.wait_for_onyx_exit = true,
            "--launch-after-update" => out.launch_after_update = true,
            _ => {
                if let Some(v) = arg.strip_prefix("--previous-version=") {
                    if v.is_empty() {
                        return Err("--previous-version requires a value".to_string());
                    }
                    out.previous_version = Some(v.to_string());
                } else {
                    return Err(format!("unknown argument: {arg}"));
                }
            }
        }
    }
    if out.delete_profile && !out.uninstall {
        return Err("--delete-profile is only valid with --uninstall".to_string());
    }
    Ok(out)
}

/// وصف حزمة الإصدار التي يستهلكها المثبّت وقت بناء ويندوز.
/// التحقق هنا نقي؛ قراءة JSON الفعلية في سكربت البناء.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadManifest {
    pub version: String,
    pub channel: Channel,
    pub archive_sha256: String,
    pub files: Vec<String>,
}

pub fn validate_payload(m: &PayloadManifest) -> Result<(), &'static str> {
    let parts: Vec<&str> = m.version.split('.').collect();
    if parts.len() != 4
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("version must be four numeric components");
    }
    if m.archive_sha256.len() != 64 || !m.archive_sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("archive_sha256 must be 64 hex characters");
    }
    if !m.files.iter().any(|f| f == BROWSER_EXE) {
        return Err("payload must contain the browser executable");
    }
    if !m.files.iter().any(|f| f == SETUP_EXE) {
        return Err("payload must contain setup.exe for update/uninstall");
    }
    // مسارات الحزمة نسبية داخل مجلد الإصدار فقط: لا مطلق ولا صعود
    // بمجلدات، حتى لا يكتب فك الأرشيف خارج مجلد التثبيت.
    for f in &m.files {
        if f.is_empty()
            || f.starts_with(['\\', '/'])
            || f.as_bytes().get(1) == Some(&b':')
            || f.split(['\\', '/']).any(|part| part == "..")
        {
            return Err("payload file paths must be relative and stay inside the version dir");
        }
    }
    Ok(())
}

// =====================================================================
// TEAM29: حزمة المثبّت الحقيقي (payload مضمّن داخل setup.exe نفسه)
// =====================================================================
//
// المثبّت الحقيقي ملف واحد `OnyxRustSetup.exe`: ثنائي هذا الكريت
// وملحق به (overlay) أرشيف الحزمة، بتذييل ثابت الحجم في آخر الملف.
// لا تبعيات خارجية: SHA-256 منفذة هنا نقية ومختبرة بمتجهات معروفة،
// والفك يتحقق من بصمة الأرشيف وبصمة كل ملف قبل أي كتابة على القرص.
// الحزمة مسطحة (أسماء ملفات فقط بلا مجلدات) حتى يستحيل الهروب من
// مجلد التثبيت، وتشترط وجود المتصفح والأيقونة المعتمدة ببصمتها
// المثبتة. التنفيذ الفعلي (ويندوز، لكل مستخدم فقط) في src/main.rs
// وsrc/windows_exec.rs؛ هذا الجزء نقي ويُختبر على أي نظام.

/// اسم ملف الأيقونة داخل الحزمة ومجلد التثبيت.
pub const ICON_FILE: &str = "onyx-rust-icon.ico";
/// اسم مضيف ويندوز الاختياري داخل الحزمة (self-test على runner).
pub const WIN_HOST_EXE: &str = "onyx-rust-win-host.exe";

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
            Channel::Dev => "dev",
            Channel::Nightly => "nightly",
        }
    }
    pub fn parse_channel(s: &str) -> Option<Channel> {
        match s {
            "stable" => Some(Channel::Stable),
            "beta" => Some(Channel::Beta),
            "dev" => Some(Channel::Dev),
            "nightly" => Some(Channel::Nightly),
            _ => None,
        }
    }
    fn tag(self) -> u8 {
        match self {
            Channel::Stable => 0,
            Channel::Beta => 1,
            Channel::Dev => 2,
            Channel::Nightly => 3,
        }
    }
    fn from_tag(tag: u8) -> Option<Channel> {
        match tag {
            0 => Some(Channel::Stable),
            1 => Some(Channel::Beta),
            2 => Some(Channel::Dev),
            3 => Some(Channel::Nightly),
            _ => None,
        }
    }
}

/// إصدار صالح للحزمة: أربعة أجزاء رقمية فقط (يمنع أيضًا أي حقن
/// مسار عبر اسم مجلد الإصدار).
pub fn validate_version4(version: &str) -> Result<(), &'static str> {
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() != 4
        || parts
            .iter()
            .any(|p| p.is_empty() || p.len() > 10 || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("version must be four numeric components");
    }
    Ok(())
}

// ---- SHA-256 نقية (FIPS 180-4)، بلا تبعيات ----

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    #[allow(clippy::chunks_exact_to_as_chunks)]
    for block in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    sha256(data).iter().map(|b| format!("{b:02x}")).collect()
}

// ---- أرشيف الحزمة + تذييل overlay ----

const PAYLOAD_MAGIC: &[u8; 8] = b"ONYXPAY1";
const FOOTER_MAGIC: &[u8; 16] = b"ONYXRUSTSETUP1\0\0";
/// magic(16) + offset u64 + len u64 + sha256(32)
pub const FOOTER_LEN: usize = 64;

/// حزمة مثبت مفكوكة ومتحقق من بصماتها.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payload {
    pub version: String,
    pub channel: Channel,
    pub files: Vec<(String, Vec<u8>)>,
}

impl Payload {
    pub fn file(&self, name: &str) -> Option<&[u8]> {
        self.files
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d.as_slice())
    }
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|(_, d)| d.len() as u64).sum()
    }
}

/// مسار ملف حزمة صالح: نسبي داخل مجلد التثبيت فقط، بشرطة
/// أمامية واحدة بين مقاطع آمنة (CEF يحتاج locales/*.pak).
/// لا صعود ولا محرك ولا شرطة خلفية ولا أحرف تحكم ولا مقطع
/// فارغ/نقطي؛ هذا ما يجعل الكتابة محصورة في مجلد التثبيت.
pub fn validate_payload_file_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty()
        || name.len() > 260
        || name.bytes().any(|b| matches!(b, b'\\' | b':' | 0..=0x1f))
    {
        return Err("payload file paths must be safe relative paths");
    }
    let segments: Vec<&str> = name.split('/').collect();
    if segments.len() > 4
        || segments
            .iter()
            .any(|seg| seg.is_empty() || *seg == "." || *seg == "..")
    {
        return Err("payload file paths must be safe relative paths");
    }
    Ok(())
}

fn validate_payload_files(files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for (name, data) in files {
        validate_payload_file_name(name).map_err(|e| format!("{e}: {name}"))?;
        if data.is_empty() {
            return Err(format!("payload file is empty: {name}"));
        }
        if seen.contains(&name.as_str()) {
            return Err(format!("duplicate payload file: {name}"));
        }
        seen.push(name.as_str());
    }
    if !seen.contains(&BROWSER_EXE) {
        return Err(format!("payload must contain {BROWSER_EXE}"));
    }
    match files.iter().find(|(n, _)| n == ICON_FILE) {
        None => return Err(format!("payload must contain {ICON_FILE}")),
        Some((_, icon)) if sha256_hex(icon) != ICON_SHA256 => {
            return Err("payload icon is not the approved icon (hash mismatch)".into())
        }
        _ => {}
    }
    // كل .exe في الحزمة ثنائي ويندوز حقيقي (MZ)، لا ملف متنكر.
    for (name, data) in files {
        if name.to_ascii_lowercase().ends_with(".exe")
            && (data.len() < 2 || data[0] != 0x4D || data[1] != 0x5A)
        {
            return Err(format!("payload exe is not a Windows PE (no MZ): {name}"));
        }
    }
    Ok(())
}

/// ترميز أرشيف الحزمة (بلا تذييل). يرفض أي حزمة ناقصة/غير آمنة.
pub fn encode_payload(
    version: &str,
    channel: Channel,
    files: &[(String, Vec<u8>)],
) -> Result<Vec<u8>, String> {
    validate_version4(version).map_err(str::to_string)?;
    validate_payload_files(files)?;
    let mut out = Vec::new();
    out.extend_from_slice(PAYLOAD_MAGIC);
    out.extend_from_slice(&(version.len() as u16).to_le_bytes());
    out.extend_from_slice(version.as_bytes());
    out.push(channel.tag());
    out.extend_from_slice(&(files.len() as u32).to_le_bytes());
    for (name, data) in files {
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&(data.len() as u64).to_le_bytes());
        out.extend_from_slice(&sha256(data));
        out.extend_from_slice(data);
    }
    Ok(out)
}

/// إلحاق أرشيف الحزمة بثنائي المثبّت + تذييل التحقق.
pub fn append_overlay(exe: &[u8], blob: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(exe.len() + blob.len() + FOOTER_LEN);
    out.extend_from_slice(exe);
    out.extend_from_slice(blob);
    out.extend_from_slice(FOOTER_MAGIC);
    out.extend_from_slice(&(exe.len() as u64).to_le_bytes());
    out.extend_from_slice(&(blob.len() as u64).to_le_bytes());
    out.extend_from_slice(&sha256(blob));
    out
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.pos.checked_add(n).ok_or("payload overflow")?;
        let slice = self.data.get(self.pos..end).ok_or("payload truncated")?;
        self.pos = end;
        Ok(slice)
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}

/// فك حزمة من ملف مثبّت كامل. `Ok(None)` = لا حزمة مضمّنة أصلًا
/// (ثنائي خطة فقط). `Err` = حزمة موجودة لكن فاسدة/معدّلة: رفض صريح
/// قبل أي كتابة.
pub fn decode_overlay(file: &[u8]) -> Result<Option<Payload>, String> {
    if file.len() < FOOTER_LEN {
        return Ok(None);
    }
    let footer = &file[file.len() - FOOTER_LEN..];
    if &footer[..16] != FOOTER_MAGIC {
        return Ok(None);
    }
    let offset = u64::from_le_bytes(footer[16..24].try_into().unwrap()) as usize;
    let len = u64::from_le_bytes(footer[24..32].try_into().unwrap()) as usize;
    let end = offset.checked_add(len).ok_or("payload range overflow")?;
    if end != file.len() - FOOTER_LEN {
        return Err("payload range does not match file size (corrupt installer)".into());
    }
    let blob = file.get(offset..end).ok_or("payload out of range")?;
    if sha256(blob).as_slice() != &footer[32..64] {
        return Err("payload hash mismatch (corrupt or modified installer)".into());
    }
    let mut r = Reader { data: blob, pos: 0 };
    if r.take(8)? != PAYLOAD_MAGIC {
        return Err("payload magic mismatch".into());
    }
    let vlen = r.u16()? as usize;
    let version = String::from_utf8(r.take(vlen)?.to_vec())
        .map_err(|_| "payload version is not UTF-8".to_string())?;
    validate_version4(&version).map_err(str::to_string)?;
    let channel = Channel::from_tag(r.take(1)?[0]).ok_or("payload channel tag invalid")?;
    let count = r.u32()?;
    if count == 0 || count > 1024 {
        return Err("payload file count out of range".into());
    }
    let mut files = Vec::new();
    for _ in 0..count {
        let nlen = r.u16()? as usize;
        let name = String::from_utf8(r.take(nlen)?.to_vec())
            .map_err(|_| "payload file name is not UTF-8".to_string())?;
        let dlen = r.u64()? as usize;
        let expected = r.take(32)?.to_vec();
        let data = r.take(dlen)?.to_vec();
        if sha256(&data).as_slice() != expected.as_slice() {
            return Err(format!("payload file hash mismatch: {name}"));
        }
        files.push((name, data));
    }
    if r.pos != blob.len() {
        return Err("payload has trailing bytes".into());
    }
    validate_payload_files(&files)?;
    Ok(Some(Payload {
        version,
        channel,
        files,
    }))
}

// ---- حراس الحذف: إلغاء التثبيت يمسح ONYX RUST فقط ----

fn normalize_win_path(path: &str) -> String {
    path.replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

/// هل المسار داخل تثبيت متصفح أجنبي (Brave/Chrome)؟ أي حذف يلمسه
/// مرفوض مهما كان السبب: لا حذف ولا استبدال ولا نقل بيانات منه.
pub fn is_foreign_browser_path(path: &str) -> bool {
    let p = normalize_win_path(path);
    p.contains("\\bravesoftware\\")
        || p.ends_with("\\bravesoftware")
        || p.contains("\\google\\chrome")
        || p.contains("\\chromium\\")
        || p.ends_with("\\chromium")
}

/// جذر منتجنا المتوقع تحت LocalAppData لقناة.
pub fn own_product_root(local_app_data: &str, channel: Channel) -> String {
    join(&[local_app_data, VENDOR_DIR, &channel.product_dir()])
}

/// حارس قبل أي حذف متكرر في إلغاء التثبيت: المسار يجب أن يكون جذر
/// منتجنا نفسه أو تحته بالضبط، وألا يكون متصفحًا أجنبيًا أبدًا.
pub fn assert_own_deletable(
    path: &str,
    local_app_data: &str,
    channel: Channel,
) -> Result<(), String> {
    if is_foreign_browser_path(path) {
        return Err(format!("refusing to touch a foreign browser path: {path}"));
    }
    let root = normalize_win_path(&own_product_root(local_app_data, channel));
    let p = normalize_win_path(path);
    if p == root || p.starts_with(&format!("{root}\\")) {
        Ok(())
    } else {
        Err(format!(
            "refusing to delete outside the ONYX RUST install root: {path}"
        ))
    }
}

/// خطوات التنفيذ الحقيقي الحالي (TEAM29): مجموعة جزئية معلنة من
/// خطة التوأم أعلاه. لا تنزيل، لا مهام تحديث مجدولة، لا تسجيل
/// متصفح افتراضي، لا خدمات، لا DRM — لا يُدّعى ما لم يُبنَ.
pub fn real_execution_steps() -> Vec<InstallStep> {
    vec![
        InstallStep::VerifyPayload,
        InstallStep::ExtractToVersionDir,
        InstallStep::RegisterUpdateClient,
        InstallStep::CreateShortcuts,
        InstallStep::LaunchFirstRun,
    ]
}

/// طول الثنائي بلا حزمة ملحقة (لإعادة التغليف دون تراكم overlays).
pub fn exe_len_without_overlay(file: &[u8]) -> usize {
    if file.len() < FOOTER_LEN {
        return file.len();
    }
    let footer = &file[file.len() - FOOTER_LEN..];
    if &footer[..16] != FOOTER_MAGIC {
        return file.len();
    }
    let offset = u64::from_le_bytes(footer[16..24].try_into().unwrap()) as usize;
    if offset <= file.len() - FOOTER_LEN {
        offset
    } else {
        file.len()
    }
}

// =====================================================================
// التحديث الذاتي من جهة المثبّت: نسخة rollback قبل الكتابة فوق
// Application، واستعادتها عند أي فشل، وملفا version.txt و
// update-state.json اللذان يقرأهما المضيف/CI لمعرفة الإصدار الحالي
// والسابق. هذا الجزء نظام ملفات فقط (بلا Win32) فيُختبر على أي
// نظام بمجلدات مؤقتة؛ انتظار خروج عمليات المتصفح نفسه في
// windows_exec.rs لأنه تعداد عمليات ويندوز.
// =====================================================================

/// `Application\version.txt`: سطر واحد هو إصدار الحزمة المثبتة
/// حاليًا بصيغة أربعة أجزاء. المضيف يقارنه بإصدار manifest
/// التحديث، وCI ينتظر تغيّره دليلًا على اكتمال التحديث الفعلي.
pub const VERSION_FILE: &str = "version.txt";
/// `Application\update-state.json`: حالة آخر تثبيت/تحديث، وفيها
/// `previous_version` ومجلد rollback إن وُجد.
pub const UPDATE_STATE_FILE: &str = "update-state.json";
/// `Application\rollback\<previous_version>\`: مرآة ملفات
/// Application كما كانت قبل الكتابة فوقها (hardlinks حيث أمكن).
/// اسم غير رقمي عمدًا حتى لا يمسحه تنظيف مجلدات الإصدارات القديمة.
pub const ROLLBACK_DIR: &str = "rollback";
/// مهلة `--wait-for-onyx-exit` القصوى بالثواني.
pub const WAIT_FOR_ONYX_EXIT_SECS: u64 = 60;

/// هل يُفتح المتصفح بعد نجاح التثبيت؟ السلوك القديم محفوظ:
/// `--silent` أو `--do-not-launch-browser` يمنعان الفتح، و
/// `--launch-after-update` وحده يتجاوز الصمت (تحديث أثناء التصفح)
/// ولا يتجاوز منع الفتح الصريح.
pub fn should_launch_browser(args: &SetupArgs) -> bool {
    !args.do_not_launch_browser && (!args.silent || args.launch_after_update)
}

/// مقارنة إصدارين بأربعة أجزاء رقمية جزءًا جزءًا (لا مقارنة نصية:
/// `0.1.10.0` أحدث من `0.1.9.0`). المدخل غير الصالح يُعامل
/// كأصغر من أي إصدار صالح حتى لا يبدو أحدث أبدًا.
pub fn compare_version4(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(v: &str) -> Option<[u64; 4]> {
        if validate_version4(v).is_err() {
            return None;
        }
        let mut out = [0u64; 4];
        for (i, p) in v.split('.').enumerate() {
            out[i] = p.parse().ok()?;
        }
        Some(out)
    }
    match (parts(a), parts(b)) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Greater,
        (None, Some(_)) => std::cmp::Ordering::Less,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

/// الإصدار المثبت حاليًا في `Application`: من `version.txt` إن
/// وُجد وصالح، وإلا من أكبر مجلد إصدار رقمي موجود (تثبيتات ما
/// قبل version.txt عندها `Application\<version>\setup.exe` فقط).
/// `None` = لا تثبيت سابق معروف (تثبيت أول).
pub fn read_installed_version(application_dir: &std::path::Path) -> Option<String> {
    if let Ok(text) = std::fs::read_to_string(application_dir.join(VERSION_FILE)) {
        let version = text.trim();
        if validate_version4(version).is_ok() {
            return Some(version.to_string());
        }
    }
    let mut best: Option<String> = None;
    if let Ok(entries) = std::fs::read_dir(application_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if entry.path().is_dir()
                && validate_version4(&name).is_ok()
                && best
                    .as_deref()
                    .is_none_or(|b| compare_version4(&name, b) == std::cmp::Ordering::Greater)
            {
                best = Some(name);
            }
        }
    }
    best
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// محتوى `update-state.json`. `previous_version` و`rollback_dir`
/// يكونان `null` في التثبيت الأول (لا سابق ولا نسخة استعادة).
pub fn update_state_json(
    version: &str,
    previous_version: Option<&str>,
    channel: Channel,
    rollback_dir: Option<&str>,
    updated_unix_seconds: u64,
) -> String {
    let previous = match previous_version {
        Some(v) => format!("\"{}\"", json_escape(v)),
        None => "null".to_string(),
    };
    let rollback = match rollback_dir {
        Some(d) => format!("\"{}\"", json_escape(d)),
        None => "null".to_string(),
    };
    format!(
        "{{\"product\":\"{PRODUCT_NAME}\",\"version\":\"{}\",\"previous_version\":{previous},\"channel\":\"{}\",\"rollback_dir\":{rollback},\"status\":\"installed\",\"updated_unix_seconds\":{updated_unix_seconds}}}\n",
        json_escape(version),
        channel.as_str()
    )
}

/// انتظار حتى يرجع `still_running` بـfalse أو تنتهي المهلة.
/// يفحص فورًا أولًا (لا نوم إن كان المتصفح خرج أصلًا).
/// `true` = خرج كل شيء قبل المهلة.
pub fn wait_until<F: FnMut() -> bool>(
    mut still_running: F,
    timeout: std::time::Duration,
    interval: std::time::Duration,
) -> bool {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if !still_running() {
            return true;
        }
        let now = std::time::Instant::now();
        if now >= deadline {
            return false;
        }
        std::thread::sleep(interval.min(deadline - now));
    }
}

/// كتابة ملف ذريًا: ملف مؤقت في المجلد نفسه ثم rename فوق الوجهة.
/// هذا ما يحمي hardlinks نسخة rollback: الاستبدال يغيّر مدخل
/// المجلد لا محتوى الملف القديم، فتبقى النسخة السابقة سليمة.
/// الكتابة المباشرة فوق الوجهة كانت ستفسد hardlink rollback.
pub fn write_file_atomic(path: &std::path::Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent {
        std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let temp_name = format!(
        ".{file_name}.onyx-tmp-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let temp = match parent {
        Some(parent) => parent.join(&temp_name),
        None => std::path::PathBuf::from(&temp_name),
    };
    let written = (|| -> Result<(), String> {
        let mut file =
            std::fs::File::create(&temp).map_err(|e| format!("create {}: {e}", temp.display()))?;
        file.write_all(data)
            .map_err(|e| format!("write {}: {e}", temp.display()))?;
        file.sync_all()
            .map_err(|e| format!("sync {}: {e}", temp.display()))?;
        drop(file);
        std::fs::rename(&temp, path).map_err(|e| {
            format!(
                "replace {} failed ({e}); close ONYX RUST if it is running and retry",
                path.display()
            )
        })
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

/// حارس: لقطة/استعادة rollback تعمل على مجلد `Application` وحده،
/// أبدًا على `User Data` أو أي مجلد آخر مهما مرّر المستدعي.
fn assert_application_dir(path: &std::path::Path) -> Result<(), String> {
    let name_ok = path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("Application"));
    let touches_user_data = path.components().any(|c| {
        c.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case("User Data")
    });
    if name_ok && !touches_user_data {
        Ok(())
    } else {
        Err(format!(
            "refusing rollback snapshot/restore outside the Application dir: {}",
            path.display()
        ))
    }
}

fn is_temp_file_name(name: &str) -> bool {
    name.contains(".onyx-tmp-")
}

/// كل ملفات `dir` بمسارات نسبية مرتبة، باستثناء مجلد rollback
/// العلوي (حتى لا تلتقط اللقطة نفسها) وبقايا ملفات مؤقتة.
fn collect_application_files(
    application_dir: &std::path::Path,
) -> Result<Vec<std::path::PathBuf>, String> {
    fn walk(
        dir: &std::path::Path,
        base: &std::path::Path,
        top: bool,
        out: &mut Vec<std::path::PathBuf>,
    ) -> Result<(), String> {
        let entries = std::fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("read {}: {e}", dir.display()))?;
            let name = entry.file_name().to_string_lossy().to_string();
            if top && name.eq_ignore_ascii_case(ROLLBACK_DIR) {
                continue;
            }
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|e| format!("stat {}: {e}", path.display()))?;
            if kind.is_dir() {
                walk(&path, base, false, out)?;
            } else if !is_temp_file_name(&name) {
                let rel = path
                    .strip_prefix(base)
                    .map_err(|_| format!("file outside Application: {}", path.display()))?
                    .to_path_buf();
                out.push(rel);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    if application_dir.is_dir() {
        walk(application_dir, application_dir, true, &mut files)?;
    }
    files.sort();
    Ok(files)
}

/// لقطة Application قبل الكتابة فوقها. `files` مسارات نسبية
/// لمجلد Application؛ `rollback_dir` مجلد المرآة المطلق إن وُجد
/// تثبيت سابق فعليًا (ملفات موجودة)، وإلا `None` لتثبيت أول.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationSnapshot {
    pub previous_version: Option<String>,
    pub rollback_dir: Option<std::path::PathBuf>,
    pub files: Vec<std::path::PathBuf>,
}

impl ApplicationSnapshot {
    /// مسار مجلد rollback نسبيًا لـApplication كما يُكتب في
    /// update-state.json، أو `None` لتثبيت أول.
    pub fn rollback_relative_dir(&self) -> Option<String> {
        self.rollback_dir.as_ref().map(|_| {
            format!(
                "{ROLLBACK_DIR}/{}",
                self.previous_version.as_deref().unwrap_or("previous")
            )
        })
    }
}

/// حفظ نسخة rollback من التثبيت الحالي قبل أي كتابة فوق
/// Application: hardlink لكل ملف (فوري ولا يضاعف القرص، والكتابة
/// الجديدة ذرية بـtemp+rename فلا تفسده)، ونسخ فعلي عند فشل
/// hardlink. أي فشل هنا يوقف التثبيت قبل لمس الملفات الحالية.
/// `User Data` خارج Application أصلًا ولا تُلمس أبدًا.
pub fn snapshot_application(
    application_dir: &std::path::Path,
) -> Result<ApplicationSnapshot, String> {
    assert_application_dir(application_dir)?;
    let files = collect_application_files(application_dir)?;
    if files.is_empty() {
        return Ok(ApplicationSnapshot {
            previous_version: None,
            rollback_dir: None,
            files,
        });
    }
    let previous_version = read_installed_version(application_dir);
    let rollback_root = application_dir.join(ROLLBACK_DIR);
    // نسخة rollback الأقدم تُستبدل: الاستعادة الممكنة دائمًا هي
    // للإصدار الذي كان يعمل قبل هذا التثبيت مباشرة.
    if rollback_root.exists() {
        std::fs::remove_dir_all(&rollback_root)
            .map_err(|e| format!("remove old {}: {e}", rollback_root.display()))?;
    }
    let rollback_dir = rollback_root.join(previous_version.as_deref().unwrap_or("previous"));
    let snapshot = (|| -> Result<(), String> {
        for rel in &files {
            let src = application_dir.join(rel);
            let dst = rollback_dir.join(rel);
            if let Some(parent) = dst.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("create {}: {e}", parent.display()))?;
            }
            if std::fs::hard_link(&src, &dst).is_err() {
                std::fs::copy(&src, &dst).map_err(|e| {
                    format!(
                        "rollback snapshot of {} failed ({e}); nothing was overwritten",
                        src.display()
                    )
                })?;
            }
        }
        let listed: Vec<String> = files
            .iter()
            .map(|rel| {
                format!(
                    "\"{}\"",
                    json_escape(&rel.to_string_lossy().replace('\\', "/"))
                )
            })
            .collect();
        let previous = match &previous_version {
            Some(v) => format!("\"{}\"", json_escape(v)),
            None => "null".to_string(),
        };
        write_file_atomic(
            &rollback_root.join("rollback-manifest.json"),
            format!(
                "{{\"previous_version\":{previous},\"files\":[{}]}}\n",
                listed.join(",")
            )
            .as_bytes(),
        )
    })();
    if let Err(e) = snapshot {
        // لا rollback نصف مكتوب يُدّعى: امسحه واترك الحالي سليمًا.
        let _ = std::fs::remove_dir_all(&rollback_root);
        return Err(e);
    }
    Ok(ApplicationSnapshot {
        previous_version,
        rollback_dir: Some(rollback_dir),
        files,
    })
}

/// استعادة Application من لقطة rollback بعد فشل تثبيت: حذف كل ما
/// في Application عدا مجلد rollback نفسه (فيزول ما أضافه التثبيت
/// الفاشل)، ثم إعادة ملفات اللقطة hardlink أو نسخًا. لتثبيت أول
/// فاشل (لقطة فارغة) هذا يزيل بقايا التثبيت النصف مكتمل فقط.
/// يكمل الاستعادة رغم أخطاء ملفات مفردة ويجمعها في خطأ واحد.
pub fn restore_application_snapshot(
    application_dir: &std::path::Path,
    snapshot: &ApplicationSnapshot,
) -> Result<(), String> {
    assert_application_dir(application_dir)?;
    let mut errors: Vec<String> = Vec::new();
    std::fs::create_dir_all(application_dir)
        .map_err(|e| format!("create {}: {e}", application_dir.display()))?;
    match std::fs::read_dir(application_dir) {
        Ok(entries) => {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.eq_ignore_ascii_case(ROLLBACK_DIR) {
                    continue;
                }
                let path = entry.path();
                let removed = if path.is_dir() && !path.is_symlink() {
                    std::fs::remove_dir_all(&path)
                } else {
                    std::fs::remove_file(&path)
                };
                if let Err(e) = removed {
                    errors.push(format!("remove {}: {e}", path.display()));
                }
            }
        }
        Err(e) => errors.push(format!("read {}: {e}", application_dir.display())),
    }
    if let Some(rollback_dir) = &snapshot.rollback_dir {
        for rel in &snapshot.files {
            let src = rollback_dir.join(rel);
            let dst = application_dir.join(rel);
            if let Some(parent) = dst.parent() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    errors.push(format!("create {}: {e}", parent.display()));
                    continue;
                }
            }
            if std::fs::hard_link(&src, &dst).is_err() {
                if let Err(e) = std::fs::copy(&src, &dst) {
                    errors.push(format!("restore {}: {e}", dst.display()));
                }
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "rollback restore incomplete: {}",
            errors.join("; ")
        ))
    }
}
