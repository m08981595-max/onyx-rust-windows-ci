//! صفحات مرحلتي 4 و5 الداخلية وأفعالها — المنطق في Rust،
//! ومضيف CEF يعرض HTML ويمرر الأفعال عبر FFI فقط.
//! أسرار (كلمة مرور رئيسية/مفتاح/كلمات مرور مواقع) لا
//! تُكتب في سجل ولا ملف صريح أبدًا؛ سجل الفعل أسماء فقط.
//! نماذج الأسرار `method=post` (C6-SEC/REV2-02): السر
//! في جسم الطلب لا في query الرابط، فلا يدخل شريط
//! العنوان ولا سجل التنقل ولا `session.txt`. قناة
//! query (`handle_action`) ترفض أفعال الأسرار رفضًا
//! مغلقًا؛ التنفيذ عبر `handle_action_body` فقط،
//! ويحتاج مضيف CEF أن يقرأ جسم POST ويمرره عبر FFI
//! (خارج نطاق C6-SEC؛ موثق للمنسق في TEAM6-SEC-AR.md).
//! حتى يربط المضيف ذلك ترفض أفعال الأسرار ولا تتسرب.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use crate::data_stage4::{
    is_dangerous_file, Bookmark, BookmarkStore, ClearPlan, ClearRange, DownloadAction,
    DownloadManager, PermissionDecision, PermissionStore, SitePermission,
};
use crate::extensions_stage5::{
    parse_manifest, sensitive_permissions, ExtensionError, ExtensionInfo, ExtensionRegistry,
};
use crate::vault::{
    autofill_allowed, origin_of, read_sealed_file, sealed_needs_upgrade, write_sealed_atomic,
    PasswordEntry, PasswordVault, AUTOFILL_PRIVATE_WINDOWS_PREF, PASSWORD_FILL_ENABLED_PREF,
};
use crate::wallet_stage5::{EvmWallet, LegacyTx};

// S6-01: حالة الأسرار المفتوحة لكل مجلد بيانات (بروفايل/
// خاصة) لا عالمية في العملية؛ فتح خزنة A لا يظهر في B.
struct VaultState {
    vault: PasswordVault,
    /// بايتات قابلة للتصفير في مكانها عند القفل.
    master: Vec<u8>,
    unlocked_at: i64,
}
struct WalletState {
    wallet: EvmWallet,
    last_signature: String,
    unlocked_at: i64,
}
static VAULTS: std::sync::OnceLock<Mutex<HashMap<String, VaultState>>> = std::sync::OnceLock::new();
static WALLETS: std::sync::OnceLock<Mutex<HashMap<String, WalletState>>> =
    std::sync::OnceLock::new();
static NOTICES: std::sync::OnceLock<Mutex<HashMap<String, String>>> = std::sync::OnceLock::new();
/// قفل تلقائي: افتراض Brave عشر دقائق
/// (`kDefaultWalletAutoLockMinutes`)، قابل ضبط
/// بمفتاح `onyx.wallet.auto_lock_minutes` (1..1440).
const AUTO_LOCK_SECS: i64 = 600;

fn wallet_auto_lock_secs(dir: &Path) -> i64 {
    std::fs::read_to_string(dir.join("profile.txt"))
        .ok()
        .and_then(|text| {
            text.lines()
                .filter_map(|line| {
                    let (key, value) = line.split_once('=')?;
                    (key.trim() == "onyx.wallet.auto_lock_minutes")
                        .then(|| value.trim().parse::<i64>().ok())
                        .flatten()
                })
                .next_back()
        })
        .map(|minutes| minutes.clamp(1, 1440) * 60)
        .unwrap_or(AUTO_LOCK_SECS)
}

fn dir_key(dir: &Path) -> String {
    dir.to_string_lossy().into_owned()
}
fn vaults() -> &'static Mutex<HashMap<String, VaultState>> {
    VAULTS.get_or_init(|| Mutex::new(HashMap::new()))
}
fn wallets() -> &'static Mutex<HashMap<String, WalletState>> {
    WALLETS.get_or_init(|| Mutex::new(HashMap::new()))
}
fn notices() -> &'static Mutex<HashMap<String, String>> {
    NOTICES.get_or_init(|| Mutex::new(HashMap::new()))
}
fn lock_vault_now(dir: &Path) {
    if let Some(mut st) = vaults().lock().unwrap().remove(&dir_key(dir)) {
        // تصفير في التخصيص نفسه، لا استبدال بسلسلة أصفار
        // يحرر البايتات الأصلية دون مسحها.
        st.vault.lock();
        st.master.fill(0);
        std::hint::black_box(&st.master);
    }
}
fn lock_wallet_now(dir: &Path) {
    if let Some(mut st) = wallets().lock().unwrap().remove(&dir_key(dir)) {
        st.wallet.lock();
        let mut sig = std::mem::take(&mut st.last_signature).into_bytes();
        sig.fill(0);
        std::hint::black_box(&sig);
    }
}
fn enforce_auto_lock() {
    let now = now_unix();
    let expired: Vec<String> = vaults()
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, st)| now - st.unlocked_at > AUTO_LOCK_SECS)
        .map(|(k, _)| k.clone())
        .collect();
    for k in expired {
        lock_vault_now(Path::new(&k));
    }
    let expired: Vec<String> = wallets()
        .lock()
        .unwrap()
        .iter()
        .filter(|(k, st)| now - st.unlocked_at > wallet_auto_lock_secs(Path::new(k)))
        .map(|(k, _)| k.clone())
        .collect();
    for k in expired {
        lock_wallet_now(Path::new(&k));
    }
}
fn set_notice(dir: &Path, s: impl Into<String>) {
    notices().lock().unwrap().insert(dir_key(dir), s.into());
}
fn take_notice(dir: &Path) -> String {
    notices()
        .lock()
        .unwrap()
        .remove(&dir_key(dir))
        .unwrap_or_default()
}

pub fn parse_query(query: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        if let Some((k, v)) = pair.split_once('=') {
            out.insert(url_decode(k), url_decode(v));
        }
    }
    out
}
pub fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => out.push(b),
                    Err(_) => out.push(bytes[i]),
                }
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
pub fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn read_file(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap_or_default()
}
/// قيمة pref بوليانية من `profile.txt` باسمها المترجم
/// (C6-INT-WALLET): سطر `name=true|false`، وغيابها أو
/// فساد قيمتها يرجع الافتراضي. المفاتيح غير المعروفة
/// يحفظها `profile` كما هي، فلا تغيير صيغة تخزين.
fn profile_bool_pref(dir: &Path, name: &str, default: bool) -> bool {
    for line in read_file(dir, "profile.txt").lines() {
        if let Some((k, v)) = line.split_once('=') {
            if k == name {
                return match v {
                    "true" => true,
                    "false" => false,
                    _ => default,
                };
            }
        }
    }
    default
}
/// كتابة ملف بروفايل بالكتابة الآمنة نفسها لملفات
/// الخزنة (C6-FINAL-INT/REVSEC-03): مؤقت عشوائي
/// `create_new` بصلاحيات 0600 وrename ذري، فلا رابط
/// `.tmp` متوقع مزروع يُتبع ولا وجهة رابط تُكتب من
/// خلالها. ترجع نجاح الكتابة فعليًا؛ مستدعو
/// الخزنة/المحفظة/الإضافات يعلنون الفشل ولا يدّعون
/// حفظًا لم يحدث.
fn write_file(dir: &Path, name: &str, text: &str) -> bool {
    write_sealed_atomic(&dir.join(name), text.as_bytes()).is_ok()
}
/// قراءة ملف مختوم (خزنة/محفظة) بلا اتباع رابط مزروع
/// (REVSEC-03): `read_file` العادية تتبع الروابط فلا
/// تصلح لهما. غياب/رابط/فساد شكل = `None` وفشل مغلق.
fn read_sealed(dir: &Path, name: &str) -> Option<String> {
    read_sealed_file(&dir.join(name)).ok()
}
/// ترحيل صيغة مختومة قديمة عند أول فتح ناجح
/// (REVSEC-06): إن قال `sealed_needs_upgrade` نعم
/// (V1 بلا AAD غرض، أو دورات أقل من الحالية) يُعاد
/// الختم والكتابة الذرية فورًا بدل انتظار تعديل لاحق،
/// فلا يبقى تبديل الغرض ممكنًا على الملف القديم.
/// ترجع `false` فقط إن لزم الترحيل وفشل ختمه/كتابته؛
/// المستدعي يعلن ذلك ولا يدّعي ترقية لم تحدث.
fn reseal_if_needed(
    dir: &Path,
    name: &str,
    sealed: &str,
    reseal: impl FnOnce() -> Option<String>,
) -> bool {
    if !sealed_needs_upgrade(sealed.trim()) {
        return true;
    }
    match reseal() {
        Some(new_sealed) => write_file(dir, name, &new_sealed),
        None => false,
    }
}
fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// TEAM11: عنوان المحفظة المفتوحة لهذا البروفايل
/// وحده، بعد إنفاذ القفل التلقائي. مقفلة/غائبة =
/// `None`؛ العنوان لا يُقرأ من ملف مختوم ولا يُخزَّن
/// نصًا صريحًا في أي مكان.
pub fn unlocked_wallet_address(dir: &Path) -> Option<String> {
    enforce_auto_lock();
    let guard = wallets().lock().unwrap();
    guard.get(&dir_key(dir))?.wallet.address().ok()
}

/// TEAM11: هل توجد محفظة مختومة لهذا البروفايل
/// (مقفلة أو مفتوحة)؟ يفرّق «افتح محفظتك» عن
/// «أنشئ محفظة» في موافقة أصل EIP-1193.
pub fn wallet_exists(dir: &Path) -> bool {
    dir.join("wallet.vault").exists()
}

/// TEAM11: فتح محفظة البروفايل بكلمة مرور من سطح
/// موافقة المضيف (نافذة أصل EIP-1193)، بنفس مسار
/// صفحة المحفظة: فك ختم + ترحيل صيغة + حالة لكل
/// مجلد. كلمة خاطئة = `None` بلا حالة جزئية،
/// وكلمة المرور لا تُحفظ ولا تُسجَّل هنا.
pub fn unlock_wallet(dir: &Path, password: &str) -> Option<String> {
    if password.is_empty() {
        return None;
    }
    let sealed = read_sealed(dir, "wallet.vault")?;
    let wallet = EvmWallet::unseal(password, &sealed).ok()?;
    let _ = reseal_if_needed(dir, "wallet.vault", &sealed, || wallet.seal(password).ok());
    let address = wallet.address().ok()?;
    wallets().lock().unwrap().insert(
        dir_key(dir),
        WalletState {
            wallet,
            last_signature: String::new(),
            unlocked_at: now_unix(),
        },
    );
    Some(address)
}

/// TEAM12-WALLET: توقيع من محفظة البروفايل المفتوحة
/// وحدها بعد موافقة نافذة المضيف على الملخص
/// (`wallet_signing` حاكم الموافقة والأصل؛ هنا
/// المفتاح لا يغادر حالة الخزنة). عنوان متوقع غير
/// عنوان المفتوحة = `None` بلا توقيع، والقفل
/// التلقائي يُنفَّذ قبل كل توقيع.
fn with_unlocked_wallet<T>(
    dir: &Path,
    expected_address: &str,
    sign: impl FnOnce(&EvmWallet) -> Option<T>,
) -> Option<T> {
    enforce_auto_lock();
    let guard = wallets().lock().unwrap();
    let state = guard.get(&dir_key(dir))?;
    let address = state.wallet.address().ok()?;
    if !address.eq_ignore_ascii_case(expected_address) {
        return None;
    }
    sign(&state.wallet)
}

pub fn unlocked_wallet_sign_message_bytes(
    dir: &Path,
    expected_address: &str,
    message: &[u8],
) -> Option<String> {
    with_unlocked_wallet(dir, expected_address, |wallet| {
        wallet.sign_message_bytes(message, true).ok()
    })
}

pub fn unlocked_wallet_sign_digest(
    dir: &Path,
    expected_address: &str,
    digest: &[u8; 32],
) -> Option<String> {
    with_unlocked_wallet(dir, expected_address, |wallet| {
        wallet.sign_digest(digest, true).ok()
    })
}

pub fn unlocked_wallet_sign_legacy_tx(
    dir: &Path,
    expected_address: &str,
    tx: &LegacyTx,
) -> Option<String> {
    with_unlocked_wallet(dir, expected_address, |wallet| {
        wallet.sign_legacy_tx(tx, true).ok()
    })
}

const STYLE: &str = "<style>body{font-family:sans-serif;background:#0a0a0c;color:#f5f5f7;\
margin:0;padding:28px 36px}h1{font-size:26px}a{color:#ffd60a}table{width:100%;\
border-collapse:collapse}td,th{padding:8px;border-bottom:1px solid #2a2a30;text-align:start}\
input,select{background:#17171c;color:#fff;border:1px solid #333;border-radius:8px;padding:8px}\
button{background:#fff;color:#000;border:0;border-radius:8px;padding:8px 16px;cursor:pointer}\
.card{background:#131318;border:1px solid #26262e;border-radius:14px;padding:16px;margin:12px 0}\
.muted{color:#9a9aa3}.notice{background:#1d2a1d;border:1px solid #2f5d2f;padding:10px;\
border-radius:10px}.warn{color:#ffb340}code{direction:ltr;unicode-bidi:embed}</style>";

fn ui_lang_dir(profile_dir: &Path) -> (&'static str, &'static str) {
    let text = std::fs::read_to_string(profile_dir.join("profile.txt")).unwrap_or_default();
    if text.lines().any(|l| l.trim() == "language=en") {
        ("en", "ltr")
    } else {
        ("ar", "rtl")
    }
}

fn page_shell(dir: &Path, title: &str, body: &str) -> String {
    let notice = take_notice(dir);
    let notice_html = if notice.is_empty() {
        String::new()
    } else {
        format!("<p class=notice>{}</p>", esc(&notice))
    };
    let (lang_code, ui_dir) = ui_lang_dir(dir);
    format!(
        "<!doctype html><html lang={lang_code} dir={ui_dir}><head><meta charset=utf-8>\
         <title>{title} — ONYX RUST</title>{STYLE}</head><body>\
         <h1>{title}</h1>{notice_html}{body}</body></html>"
    )
}

pub fn is_stage45_page(page: &str) -> bool {
    matches!(
        page,
        "downloads"
            | "bookmarks"
            | "history"
            | "passwords"
            | "permissions"
            | "clear-data"
            | "extensions"
            | "wallet"
    )
}

pub fn render_page(page: &str, profile_dir: &Path, query: &str) -> String {
    enforce_auto_lock();
    let params = parse_query(query);
    if query_is_private(query) && page != "downloads" {
        // التنزيلات وحدها تظهر في الخاصة: سجلها في مجلد
        // الخاصة نفسه ويُمحى معها، كما Brave. بقية الصفحات
        // بيانات بروفايل عادية لا تُعرض.
        return page_shell(
            profile_dir,
            "نافذة خاصة",
            "<p>هذه الصفحة لا تعرض بيانات النافذة العادية في الوضع الخاص.</p>",
        );
    }
    match page {
        "downloads" => downloads_page(profile_dir, &params),
        "bookmarks" => bookmarks_page(profile_dir, &params),
        "history" => history_page(profile_dir, &params),
        "passwords" => passwords_page(profile_dir, &params),
        "permissions" => permissions_page(profile_dir),
        "clear-data" => clear_data_page(profile_dir),
        "extensions" => extensions_page(profile_dir, &params),
        "wallet" => wallet_page(profile_dir, &params),
        _ => page_shell(profile_dir, "ONYX RUST", "<p>صفحة غير معروفة.</p>"),
    }
}

// TEAM18-MIRROR-DOWNLOADS: سطح التنزيلات نسخة أخو
// الصورة المعتمدة (1344×756؛ المحتوى بعد كروم ~90px)
// بهوية ONYX RUST وحدها. القياسات/الألوان مقاسة من
// الصورة وموثقة في docs/TEAM18-MIRROR-DOWNLOADS-AR.md.
// الوظيفة كما كانت: بحث q، مسح المنتهية، وكل أفعال
// الصف (إيقاف/استئناف/تأكيد خطر/إلغاء/فتح/إظهار/إزالة)
// بنفس الروابط والمعاملات؛ النسبة محسوبة من البايتات
// فلا تُزيَّف لتلائم رقمًا في الصورة.
fn downloads_page(dir: &Path, params: &HashMap<String, String>) -> String {
    let mgr = DownloadManager::parse_all(&read_file(dir, "downloads.txt"));
    let q = params.get("q").cloned().unwrap_or_default();
    let qlc = q.trim().to_lowercase();
    let mut rows = String::new();
    for (i, r) in mgr.items.iter().enumerate().rev() {
        if !qlc.is_empty()
            && !r.file_name.to_lowercase().contains(&qlc)
            && !r.url.to_lowercase().contains(&qlc)
        {
            continue;
        }
        let state = match r.state {
            crate::data_stage4::DownloadState::InProgress => "جارٍ",
            crate::data_stage4::DownloadState::Complete => "مكتمل",
            crate::data_stage4::DownloadState::Canceled => "ملغي",
            crate::data_stage4::DownloadState::Interrupted => "متوقف/منقطع",
            crate::data_stage4::DownloadState::PendingDanger => "معلّق: نوع خطر بانتظار تأكيدك",
        };
        let dangerous = is_dangerous_file(&r.file_name);
        let icon = if dangerous {
            "<span class=warn-icon aria-hidden=true>⚠</span>"
        } else {
            "<svg class=file-icon width=17 height=17 viewBox=\"0 0 24 24\" fill=none \
             aria-hidden=true><path d=\"M7 3h7l4 4v14H7z\" stroke=currentColor \
             stroke-width=1.8 stroke-linejoin=round/><path d=\"M14 3v4h4\" \
             stroke=currentColor stroke-width=1.8 stroke-linejoin=round/></svg>"
        };
        let danger = if dangerous {
            "<span class=warn>نوع ملف خطر — تحقق قبل الفتح</span>"
        } else {
            ""
        };
        let pct = r.percent();
        let pct_text = pct.map(|p| format!("{p}%")).unwrap_or_else(|| "؟".into());
        use crate::data_stage4::DownloadState as DS;
        // (صنف, رابط, نص) — نفس أفعال ما قبل المرآة حرفيًا.
        let mut actions: Vec<(&str, String, &str)> = Vec::new();
        if r.state == DS::InProgress {
            actions.push((
                "",
                format!("onyx://downloads?action=pause&idx={i}&id={}", r.id),
                "إيقاف",
            ));
            actions.push((
                "",
                format!(
                    "onyx://downloads?action=cancel&idx={i}&id={}&confirm=1",
                    r.id
                ),
                "إلغاء",
            ));
        }
        if r.state == DS::PendingDanger || (r.state == DS::Interrupted && dangerous) {
            actions.push((
                "confirm",
                format!(
                    "onyx://downloads?action=confirm-dangerous&idx={i}&id={}&confirm=1",
                    r.id
                ),
                "تأكيد تنزيل النوع الخطر",
            ));
        }
        if r.state == DS::Interrupted && !dangerous {
            actions.push((
                "",
                format!("onyx://downloads?action=resume&idx={i}&id={}", r.id),
                "استئناف من حيث توقف",
            ));
        }
        if r.state == DS::PendingDanger || r.state == DS::Interrupted {
            actions.push((
                "",
                format!(
                    "onyx://downloads?action=cancel&idx={i}&id={}&confirm=1",
                    r.id
                ),
                "إلغاء",
            ));
        }
        if r.state == DS::Complete {
            actions.push((
                "",
                format!("onyx://downloads?action=open&idx={i}&id={}", r.id),
                "فتح",
            ));
            actions.push((
                "",
                format!("onyx://downloads?action=reveal&idx={i}&id={}", r.id),
                "إظهار في المجلد",
            ));
        }
        actions.push((
            "",
            format!("onyx://downloads?action=remove&idx={i}&confirm=1"),
            "إزالة",
        ));
        let mut actions_html = String::new();
        for (n, (class, href, label)) in actions.iter().enumerate() {
            if n > 0 && actions[n - 1].0 == "confirm" {
                actions_html.push_str("<span class=sep aria-hidden=true></span>");
            }
            actions_html.push_str(&format!("<a class=\"{class}\" href=\"{href}\">{label}</a>"));
        }
        // شريط تقدم لغير المنتهي فقط كما الصورة (المكتمل
        // بلا شريط)؛ الامتلاء من بداية الاتجاه (يمين RTL).
        let bar = match (r.state, pct) {
            (DS::Complete | DS::Canceled, _) | (_, None) => String::new(),
            (_, Some(p)) => format!(
                "<div class=bar role=progressbar aria-valuemin=0 aria-valuemax=100 \
                 aria-valuenow={p} aria-label=\"تقدم التنزيل\"><span style=\"width:{p}%\"></span></div>"
            ),
        };
        rows.push_str(&format!(
            "<article class=row>\
               <div class=file><div class=name>{icon}<span class=fname dir=ltr>{}</span>{danger}</div>\
               <div class=url dir=ltr>{}</div></div>\
               <span class=pill>{pct_text}</span>\
               <div class=state><div class=state-line>{state} · {pct_text} · <span dir=ltr>{} / {}</span> بايت</div>{bar}</div>\
               <nav class=actions aria-label=\"أفعال التنزيل\">{actions_html}</nav>\
             </article>",
            esc(&r.file_name),
            esc(&r.url),
            r.received_bytes,
            r.total_bytes
        ));
    }
    if rows.is_empty() {
        rows = "<article class=\"row empty\">لا تنزيلات مطابقة.</article>".into();
    }
    let notice = take_notice(dir);
    let notice_html = if notice.is_empty() {
        String::new()
    } else {
        format!("<p class=notice role=status>{}</p>", esc(&notice))
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>التنزيلات — ONYX RUST</title>
<link rel="icon" type="image/png" href="data:image/png;base64,{favicon}">
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; min-height: 100vh; color: #f5efe2; padding: 0 34px 44px;
         font-family: 'Noto Sans Arabic', 'Segoe UI', system-ui, sans-serif;
         background:
           radial-gradient(900px 480px at 12% -6%, rgba(122,96,48,.16), transparent 62%),
           radial-gradient(760px 520px at 96% 108%, rgba(96,76,38,.20), transparent 60%),
           linear-gradient(165deg, #23201a 0%, #1a1915 46%, #141310 100%); }}
  .brand {{ position: absolute; top: 26px; inset-inline-start: 34px;
            font-weight: 700; letter-spacing: 2.5px; font-size: 14px; }}
  .brand .rust {{ background: #ffcc00; color: #000; padding: 1px 9px;
                  border-radius: 6px; margin-inline-start: 7px; letter-spacing: 2px; }}
  .brand .diamond {{ color: #ffcc00; margin-inline-start: 7px; font-size: 12px; }}
  h1 {{ margin: 60px 0 12px; font-size: 32px; font-weight: 600; color: #f5efe2; line-height: 1.3; }}
  .notice {{ margin: 0 0 12px; padding: 9px 16px; font-size: 15px; border-radius: 8px;
             background: rgba(64,88,66,.50); border: 1px solid rgba(150,205,150,.45); }}
  form.search {{ display: flex; gap: 14px; align-items: center; }}
  .search-wrap {{ position: relative; width: 258px; flex: none; }}
  .search-wrap svg {{ position: absolute; inset-inline-end: 11px; top: 50%;
                      transform: translateY(-50%); color: #b8b0a0; pointer-events: none; }}
  input {{ width: 100%; height: 38px; padding: 0 14px 0 38px; font-size: 14.5px;
           font-family: inherit; background: rgba(38,37,32,.88); color: #f5efe2;
           border: 1px solid #454239; border-radius: 9px; outline: none; }}
  input::placeholder {{ color: #cfc8b8; }}
  input:focus {{ border-color: #ffcc00; box-shadow: 0 0 0 1px rgba(255,204,0,.5); }}
  button {{ width: 74px; height: 38px; flex: none; font-family: inherit; cursor: pointer;
            font-size: 15px; font-weight: 600; color: #f5c542; border-radius: 9px;
            background: rgba(42,37,23,.92); border: 1px solid rgba(245,197,66,.38); }}
  button:hover {{ background: #ffcc00; color: #000; }}
  .clear {{ margin: 17px 0 0; }}
  .clear a {{ color: #e8bd5a; text-decoration: none; font-size: 16px; }}
  .clear a:hover {{ text-decoration: underline; }}
  .rows {{ margin-top: 24px; display: flex; flex-direction: column; gap: 12px; }}
  .row {{ min-height: 78px; display: grid; align-items: center; gap: 24px;
          grid-template-columns: minmax(290px, 1.05fr) auto minmax(330px, 1.15fr) minmax(340px, 424px);
          padding: 13px 28px; border-radius: 12px;
          background: linear-gradient(160deg, rgba(52,50,42,.66), rgba(32,31,26,.72));
          border: 1px solid rgba(190,178,148,.22);
          box-shadow: 0 12px 34px rgba(0,0,0,.32), inset 0 1px 0 rgba(255,220,150,.10); }}
  .row.empty {{ display: block; color: #cfc8b8; font-size: 15.5px; }}
  .file {{ min-width: 0; }}
  .name {{ display: flex; align-items: center; gap: 8px; font-size: 16px;
           font-weight: 600; white-space: nowrap; overflow: hidden; }}
  .fname {{ overflow: hidden; text-overflow: ellipsis; }}
  .warn-icon {{ color: #f5c542; font-size: 17px; flex: none; }}
  .file-icon {{ color: #f5c542; flex: none; }}
  .warn {{ color: #eec25e; font-weight: 550; overflow: hidden; text-overflow: ellipsis; }}
  .url {{ margin-top: 5px; color: #a49c8a; font-size: 13.5px; text-align: right;
          white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}
  .pill {{ padding: 4px 13px; border-radius: 999px; font-size: 14px; font-weight: 600;
           color: #eec25e; background: rgba(122,96,32,.32);
           border: 1px solid rgba(245,197,66,.22); direction: ltr; }}
  .state-line {{ font-size: 15.5px; color: #efe8d8; white-space: nowrap;
                 overflow: hidden; text-overflow: ellipsis; }}
  .bar {{ margin-top: 11px; height: 6px; border-radius: 3px; background: #454138;
          overflow: hidden; }}
  .bar span {{ display: block; height: 100%; border-radius: 3px;
               background: linear-gradient(90deg, #e8a558, #ffcc00); }}
  .actions {{ display: flex; align-items: center; gap: 26px; white-space: nowrap;
              flex-wrap: wrap; row-gap: 6px; }}
  .actions a {{ color: #e8bd5a; text-decoration: none; font-size: 15.5px; }}
  .actions a:hover {{ text-decoration: underline; }}
  .actions a.confirm {{ padding: 8px 15px; border-radius: 9px;
                        border: 1px solid rgba(245,197,66,.55);
                        background: rgba(58,48,24,.45); }}
  .actions .sep {{ width: 1px; height: 26px; background: rgba(190,178,148,.35);
                   margin-inline: -9px; }}
  @media (max-width: 980px) {{
    body {{ padding: 0 16px 40px; }}
    .brand {{ inset-inline-start: 16px; }}
    .row {{ grid-template-columns: 1fr auto; }}
    .state, .actions {{ grid-column: 1 / -1; }}
    .actions {{ flex-wrap: wrap; white-space: normal; }}
    .search-wrap {{ width: min(258px, 100%); }}
  }}
</style>
</head>
<body>
  <div class="brand"><span dir="ltr">ONYX<span class="rust">RUST</span><span class="diamond">◆</span></span></div>
  <h1>التنزيلات</h1>
  {notice_html}
  <form class="search" action="onyx://downloads" method="get" role="search">
    <span class="search-wrap">
      <input name="q" value="{q}" placeholder="بحث في التنزيلات" aria-label="بحث في التنزيلات">
      <svg width="17" height="17" viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="11" cy="11" r="7" stroke="currentColor" stroke-width="2"/><path d="m16.5 16.5 4.5 4.5" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>
    </span>
    <button>بحث</button>
  </form>
  <p class="clear"><a href="onyx://downloads?action=clear-finished&amp;confirm=1">مسح المنتهية</a></p>
  <section class="rows" aria-label="قائمة التنزيلات">{rows}</section>
</body>
</html>
"#,
        favicon = crate::start_page::FAVICON_PNG_B64,
        notice_html = notice_html,
        q = esc(&q),
        rows = rows,
    )
}

fn bookmarks_page(dir: &Path, params: &HashMap<String, String>) -> String {
    let store = BookmarkStore::parse(&read_file(dir, "bookmarks.txt"));
    let q = params.get("q").cloned().unwrap_or_default();
    let mut rows = String::new();
    for b in store.search(&q) {
        let chip = if b.folder.trim().is_empty() {
            String::new()
        } else {
            format!("<span class=chip>{}</span>", esc(&b.folder))
        };
        rows.push_str(&format!(
            "<div class=row><svg class=globe width=18 height=18 viewBox=\"0 0 24 24\" \
             fill=none aria-hidden=true><circle cx=12 cy=12 r=9 \
             stroke=currentColor stroke-width=1.7/><path \
             d=\"M3 12h18M12 3c2.7 2.6 4 5.7 4 9s-1.3 6.4-4 9c-2.7-2.6-4-5.7-4-9s1.3-6.4 4-9Z\" \
             stroke=currentColor stroke-width=1.7/></svg>\
             <div class=main><a class=title href=\"{}\">{}</a>\
             <span class=url>{}</span></div>{chip}\
             <span class=actions><a href=\"onyx://bookmarks?edit={}\">تحرير</a>\
             <a class=del href=\"onyx://bookmarks?action=remove&url={}&confirm=1\">\
             <svg width=15 height=15 viewBox=\"0 0 24 24\" fill=none aria-hidden=true>\
             <path d=\"M4 7h16M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2m3 0-1 13a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1L6 7\" \
             stroke=currentColor stroke-width=1.8 stroke-linecap=round \
             stroke-linejoin=round/></svg>حذف</a></span></div>",
            esc(&b.url),
            esc(&b.title),
            esc(&b.url),
            url_encode(&b.url),
            url_encode(&b.url)
        ));
    }
    if rows.is_empty() {
        rows = "<div class=\"row empty\">لا إشارات.</div>".into();
    }
    let edit_card = match params.get("edit") {
        Some(edit_url) => match store.items.iter().find(|b| &b.url == edit_url) {
            Some(b) => format!(
                "<div class=\"card edit\"><form class=line action=\"onyx://bookmarks\" method=get>\
                 <input type=hidden name=action value=edit>\
                 <input type=hidden name=url value=\"{}\">\
                 <input class=w-title name=title value=\"{}\" placeholder=العنوان \
                 aria-label=العنوان> \
                 <input class=w-url name=newurl value=\"{}\" placeholder=\"https://…\" \
                 aria-label=\"رابط الإشارة\"> \
                 <input class=w-folder name=folder value=\"{}\" placeholder=المجلد \
                 aria-label=المجلد> \
                 <button>حفظ التحرير</button></form></div>",
                esc(&b.url),
                esc(&b.title),
                esc(&b.url),
                esc(&b.folder)
            ),
            None => String::new(),
        },
        None => String::new(),
    };
    let notice = take_notice(dir);
    let notice_html = if notice.is_empty() {
        String::new()
    } else {
        format!(
            "<p class=notice role=status><svg width=19 height=19 viewBox=\"0 0 24 24\" \
             fill=none aria-hidden=true><circle cx=12 cy=12 r=10 fill=\"#57c46a\"/>\
             <path d=\"m8 12.5 2.6 2.6L16 9.5\" stroke=\"#0c2412\" stroke-width=2.2 \
             stroke-linecap=round stroke-linejoin=round/></svg>{}</p>",
            esc(&notice)
        )
    };
    format!(
        r#"<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>الإشارات المرجعية — ONYX RUST</title>
<link rel="icon" type="image/png" href="data:image/png;base64,{favicon}">
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; min-height: 100vh; color: #ffffff;
         font-family: 'Noto Sans Arabic', 'Segoe UI', system-ui, sans-serif;
         background: #2a2019; position: relative; overflow-x: hidden;
         padding: 52px 38px 84px; }}
  .bg {{ position: fixed; inset: 0; width: 100%; height: 100%; z-index: -1; object-fit: cover; }}
  body::before {{ content: ""; position: fixed; inset: 0; z-index: -1;
           background: linear-gradient(180deg, rgba(12,12,18,.42), rgba(12,12,18,0) 38%, rgba(10,8,6,.28)); }}
  .brand {{ position: absolute; top: 18px; inset-inline-start: 28px;
            font-weight: 700; letter-spacing: 2.5px; font-size: 15px;
            text-shadow: 0 1px 8px rgba(0,0,0,.55); }}
  .brand .diamond {{ color: #ffcc00; margin-inline-start: 7px; font-size: 12px; }}
  .brand .rust {{ background: #ffcc00; color: #000; padding: 1px 9px;
                  border-radius: 6px; margin-inline-start: 7px; letter-spacing: 2px; }}
  h1 {{ margin: 0 0 14px; font-size: 30px; font-weight: 600; color: #f5efe2; line-height: 1.25;
        text-shadow: 0 2px 10px rgba(0,0,0,.5); }}
  .notice {{ margin: 0; min-height: 41px; display: flex; align-items: center;
             gap: 8px; padding: 8px 16px; font-size: 15px;
             background: linear-gradient(90deg, rgba(88,116,86,.34), rgba(64,88,66,.30));
             border: 1px solid rgba(150,205,150,.34); border-radius: 8px;
             backdrop-filter: blur(8px); }}
  form.line {{ display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }}
  form.search {{ margin-top: 16px; gap: 10px; }}
  input {{ height: 36px; padding: 0 12px; font-size: 14px; font-family: inherit;
           background: rgba(24,22,20,.58); color: #ffffff;
           border: 1px solid rgba(255,255,255,.24); border-radius: 8px;
           outline: none; backdrop-filter: blur(6px); }}
  input::placeholder {{ color: #d8cfc4; }}
  input:focus {{ border-color: #ffcc00; box-shadow: 0 0 0 1px rgba(255,204,0,.5); }}
  .w-search {{ width: 233px; }} .w-title {{ width: 190px; }}
  .w-url {{ width: 238px; }} .w-folder {{ width: 164px; }}
  .w-import {{ width: 358px; }}
  button {{ height: 36px; padding: 0 16px; background: #ffffff; color: #000000;
            border: 0; border-radius: 8px; font-size: 14.5px; font-weight: 700;
            font-family: inherit; cursor: pointer; flex: none; }}
  button:hover {{ background: #ffcc00; }}
  .card {{ margin-top: 18px; padding: 14px 30px 16px;
           background: linear-gradient(160deg, rgba(58,48,38,.40), rgba(34,30,26,.44));
           border: 1px solid rgba(255,220,170,.22); border-radius: 12px;
           backdrop-filter: blur(10px);
           box-shadow: 0 14px 40px rgba(0,0,0,.35), inset 0 1px 0 rgba(255,220,150,.14); }}
  .card form + form {{ margin-top: 10px; }}
  .card.edit {{ padding: 14px 30px; }}
  .export {{ margin: 12px 0 0; }}
  .export a {{ color: #f5c542; text-decoration: none; font-size: 15px;
               display: inline-flex; align-items: center; gap: 7px; }}
  .export a:hover {{ text-decoration: underline; }}
  .rows {{ margin-top: 20px; display: flex; flex-direction: column; gap: 12px; }}
  .row {{ position: relative; min-height: 56px; display: flex; align-items: center;
          gap: 10px; padding: 8px 18px;
          background: linear-gradient(160deg, rgba(44,37,30,.44), rgba(26,23,20,.48));
          border: 1px solid rgba(255,255,255,.18); border-radius: 10px;
          backdrop-filter: blur(10px); }}
  .row .globe {{ color: #d8cfc4; flex: none; }}
  .row .main {{ display: flex; flex-direction: column; min-width: 0; }}
  .row .title {{ color: #ffffff; text-decoration: none; font-size: 15.5px;
                 font-weight: 600; white-space: nowrap; overflow: hidden;
                 text-overflow: ellipsis; }}
  .row .title:hover {{ color: #ffcc00; }}
  .row .url {{ color: #cfc6ba; font-size: 13px; direction: ltr;
               unicode-bidi: embed; text-align: right; white-space: nowrap;
               overflow: hidden; text-overflow: ellipsis; }}
  .row .chip {{ position: absolute; left: 36.5%; top: 50%;
                transform: translate(-50%, -50%); padding: 3px 12px;
                font-size: 13px; color: #e8e0d2;
                border: 1px solid rgba(255,255,255,.28); border-radius: 7px;
                background: rgba(20,17,14,.45); max-width: 220px;
                white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}
  .row .actions {{ position: absolute; left: 15%; top: 50%;
                   transform: translateY(-50%); display: flex; gap: 16px;
                   align-items: center; }}
  .row .actions a {{ color: #f5c542; text-decoration: none; font-size: 14.5px;
                     display: inline-flex; align-items: center; gap: 5px; }}
  .row .actions a:hover {{ text-decoration: underline; }}
  .row.empty {{ color: #d8cfc4; }}
  .customize {{ position: fixed; bottom: 20px; inset-inline-end: 24px;
                color: #ffffff; text-decoration: none; font-size: 13.5px;
                padding: 7px 16px; border: 1px solid rgba(255,255,255,.26);
                border-radius: 999px; background: rgba(18,16,14,.72);
                backdrop-filter: blur(8px); display: inline-flex; flex-direction: row-reverse;
                align-items: center; gap: 8px; }}
  .customize:hover {{ border-color: #ffcc00; }}
  @media (max-width: 899px) {{
    body {{ padding: 52px 16px 84px; }}
    .w-search, .w-title, .w-url, .w-folder, .w-import {{ width: 100%; }}
    .row .chip, .row .actions {{ position: static; transform: none; }}
    .row {{ flex-wrap: wrap; }}
  }}
</style>
</head>
<body>
  {bg}
  <div class="brand"><span dir="ltr">ONYX<span class="rust">RUST</span><span class="diamond">◆</span></span></div>
  <h1>الإشارات المرجعية</h1>
  {notice_html}
  <form class="line search" action="onyx://bookmarks" method="get" role="search">
    <input class="w-search" name="q" value="{q}" placeholder="بحث في الإشارات" aria-label="بحث في الإشارات">
    <button>بحث</button>
  </form>
  <section class="card" aria-label="إضافة واستيراد وتصدير الإشارات">
    <form class="line" action="onyx://bookmarks" method="get">
      <input type="hidden" name="action" value="add">
      <input class="w-title" name="title" placeholder="العنوان" aria-label="العنوان">
      <input class="w-url" name="url" placeholder="https://…" aria-label="رابط الإشارة">
      <input class="w-folder" name="folder" placeholder="المجلد" aria-label="المجلد">
      <button>إضافة</button>
    </form>
    <form class="line" action="onyx://bookmarks" method="get">
      <input type="hidden" name="action" value="import">
      <input class="w-import" name="file" placeholder="مسار ملف إشارات HTML للاستيراد" aria-label="مسار ملف إشارات HTML للاستيراد">
      <button>استيراد</button>
    </form>
    <p class="export"><a href="onyx://bookmarks?action=export"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" aria-hidden="true"><path d="M12 4v11m0 0 4.5-4.5M12 15 7.5 10.5M5 20h14" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/></svg>تصدير HTML إلى مجلد البروفايل</a></p>
  </section>
  {edit_card}
  <section class="rows" aria-label="قائمة الإشارات">{rows}</section>
  <a class="customize" href="onyx://customize">تخصيص<svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true"><path d="M5 7h9m4 0h1M5 17h3m4 0h7" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/><circle cx="16" cy="7" r="2.2" stroke="currentColor" stroke-width="1.9"/><circle cx="10" cy="17" r="2.2" stroke="currentColor" stroke-width="1.9"/></svg></a>
</body>
</html>
"#,
        favicon = crate::start_page::FAVICON_PNG_B64,
        bg = crate::start_page::background_photo_html(),
        notice_html = notice_html,
        q = esc(&q),
        edit_card = edit_card,
        rows = rows,
    )
}

fn history_page(dir: &Path, params: &HashMap<String, String>) -> String {
    let store = crate::integration::load_history_retained(dir);
    let q = params.get("q").cloned().unwrap_or_default();
    let mut rows = String::new();
    for r in store.search(&q, 200) {
        rows.push_str(&format!(
            "<tr><td><a href=\"{}\">{}</a><br><span class=muted>{}</span></td>\
             <td><a href=\"onyx://history?action=delete&url={}&confirm=1\">حذف</a></td></tr>",
            esc(&r.url),
            esc(if r.title.is_empty() { &r.url } else { &r.title }),
            esc(&r.url),
            url_encode(&r.url)
        ));
    }
    if rows.is_empty() {
        rows = "<tr><td class=muted>لا سجل.</td></tr>".into();
    }
    page_shell(
        dir, "السجل",
        &format!(
            "<form action=\"onyx://history\" method=get>\
             <input name=q value=\"{}\" placeholder=\"بحث في السجل\"> <button>بحث</button></form>\
             <p>حذف: <a href=\"onyx://history?action=delete-range&range=hour&confirm=1\">آخر ساعة</a> · \
             <a href=\"onyx://history?action=delete-range&range=day&confirm=1\">آخر يوم</a> · \
             <a href=\"onyx://history?action=delete-range&range=week&confirm=1\">آخر أسبوع</a> · \
             <a href=\"onyx://history?action=delete-range&range=all&confirm=1\">الكل</a></p>\
             <table>{rows}</table>",
            esc(&q)
        ),
    )
}

/// شاشة قفل/إنشاء الخزنة — نسخة أخوها من الصورة
/// المعتمدة (TEAM18، 1344×756 شاملة شريط المتصفح؛
/// سطح الصفحة 1344×666): خلفية جبلية غروب مولَّدة
/// (نفس SVG صفحة البداية، لا أصل مصوَّر منسوخ)، شعار
/// ONYX RUST أعلى بداية الاتجاه، عنوان «كلمات المرور»
/// بمفتاح ذهبي، بطاقة زجاجية داكنة 558px فيها نص
/// التشفير ونموذج: زر ذهبي عند بداية الاتجاه وحقل
/// كلمة مرور بحد ذهبي وأيقونة عين، شرائح تخصيص عند
/// نهاية الاتجاه أسفل، وTalk عند بدايته أسفل.
/// الوظيفة كما كانت حرفيًا: POST إلى onyx://passwords
/// بحقلَي action/master — السر في جسم الطلب فقط.
/// أيقونة العين زخرفية (لا سكربت في الصفحة، فلا زر
/// إظهار وهمي). القياسات/الألوان مقاسة من الصورة —
/// التفاصيل في docs/TEAM18-MIRROR-PASSWORDS-AR.md.
#[must_use]
pub fn render_passwords_locked_html(vault_exists: bool, notice: &str) -> String {
    let (action, label) = if vault_exists {
        ("unlock", "فتح الخزنة")
    } else {
        ("create", "إنشاء خزنة بكلمة مرور رئيسية")
    };
    let notice_html = if notice.is_empty() {
        String::new()
    } else {
        format!("<p class=\"notice\" role=\"alert\">{}</p>", esc(notice))
    };
    format!(
        r##"<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>كلمات المرور — ONYX RUST</title>
<link rel="icon" type="image/png" href="data:image/png;base64,{favicon}">
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; min-height: 100vh; color: #ffffff;
         font-family: 'Noto Sans Arabic', 'Segoe UI', system-ui, sans-serif;
         background: #2a2019; display: flex; flex-direction: column;
         align-items: center; padding: 136px 24px 96px;
         position: relative; overflow-x: hidden; }}
  .bg {{ position: fixed; inset: 0; width: 100%; height: 100%; z-index: -1; object-fit: cover; }}
  .brand {{ position: absolute; top: 26px; inset-inline-start: 26px;
            font-weight: 700; letter-spacing: 2.5px; font-size: 15px;
            text-shadow: 0 1px 8px rgba(0,0,0,.55); }}
  .brand .diamond {{ color: #ffcc00; margin-inline-start: 7px; font-size: 12px; }}
  .brand .rust {{ background: #ffcc00; color: #000; padding: 1px 9px;
                  border-radius: 6px; margin-inline-start: 7px; letter-spacing: 2px; }}
  h1 {{ margin: 0; font-size: 42px; font-weight: 600; color: #f3e9d7; line-height: 1.35;
        display: flex; align-items: center; gap: 14px;
        text-shadow: 0 2px 16px rgba(0,0,0,.5); }}
  h1 .key {{ flex: none; }}
  .notice {{ margin: 18px 0 0; max-width: 558px; padding: 10px 18px;
             background: rgba(29,42,29,.88); border: 1px solid rgba(120,200,120,.5);
             border-radius: 12px; font-size: 14px; text-align: center; }}
  .card {{ width: min(558px, 100%); margin-top: 20px; padding: 24px 26px 22px;
           background: linear-gradient(160deg, rgba(62,50,38,.58), rgba(34,29,24,.66));
           border: 1px solid rgba(255,220,170,.30);
           border-radius: 16px; backdrop-filter: blur(10px);
           box-shadow: 0 14px 42px rgba(0,0,0,.40), inset 0 1px 0 rgba(255,220,170,.16); }}
  .card p {{ margin: 0; font-size: 16px; line-height: 1.75; text-align: center;
             color: #f3ece1; }}
  form {{ margin-top: 22px; display: flex; gap: 14px; }}
  button {{ flex: none; min-width: 115px; height: 46px; padding: 0 22px;
            border: 0; border-radius: 10px; cursor: pointer;
            background: linear-gradient(180deg, #eec27c, #d9a859);
            color: #241a0d; font-family: inherit; font-size: 16px;
            font-weight: 700; box-shadow: 0 6px 20px rgba(0,0,0,.35); }}
  button:hover {{ filter: brightness(1.06); }}
  .field {{ flex: 1; min-width: 0; position: relative; height: 46px;
            background: rgba(24,19,15,.85);
            border: 1px solid rgba(255,220,170,.42); border-radius: 10px;
            box-shadow: inset 0 0 0 1px rgba(0,0,0,.4), 0 0 14px rgba(255,204,0,.14); }}
  .field:focus-within {{ border-color: #ffcc00;
            box-shadow: 0 0 0 1px rgba(255,204,0,.55), 0 0 18px rgba(255,204,0,.22); }}
  .field .eye {{ position: absolute; inset-inline-start: 14px; top: 50%;
                 transform: translateY(-50%); color: #b8ab98; }}
  .field input {{ width: 100%; height: 100%; background: transparent; border: 0;
                  outline: none; color: #ffffff; font-family: inherit;
                  font-size: 15px; padding: 0 16px; padding-inline-start: 44px; }}
  .field input::placeholder {{ color: #a99c8a; }}
  .widget {{ position: absolute; bottom: 18px; }}
  .chips {{ inset-inline-end: 24px; display: flex; flex-wrap: wrap;
            justify-content: flex-end; gap: 8px; max-width: 60vw; }}
  .chips a, .talk a {{ color: #ffffff; text-decoration: none; font-size: 13px;
            padding: 6px 14px; border: 1px solid rgba(255,255,255,.22);
            border-radius: 999px; background: rgba(20,17,14,.72);
            backdrop-filter: blur(8px); display: inline-flex;
            align-items: center; gap: 7px; }}
  .chips a:hover, .talk a:hover {{ border-color: #ffcc00; }}
  .chips i {{ width: 6px; height: 6px; border-radius: 50%;
              background: #ffcc00; flex: none; }}
  .chips b {{ color: #ffcc00; font-weight: 400; }}
  .talk {{ inset-inline-start: 24px; }}
  @media (max-width: 899px) {{
    body {{ padding-top: 96px; padding-bottom: 40px; }}
    h1 {{ font-size: 34px; }}
    form {{ flex-direction: column; }}
    .widget {{ position: static; margin-top: 26px; }}
    .chips {{ justify-content: center; max-width: 100%; }}
  }}
</style>
</head>
<body>
  {bg}
  {brand}
  <h1><svg class="key" width="46" height="46" viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="8" cy="15" r="4.8" stroke="#e8b96a" stroke-width="2.3"/><path d="M11.4 11.6 L20 3 M16.5 6.5 L19.5 9.5 M13.8 9.2 L16.3 11.7" stroke="#e8b96a" stroke-width="2.3" stroke-linecap="round"/></svg>كلمات المرور</h1>
  {notice_html}
  <main class="card">
    <p>خزنة مشفرة محليًا (310 ألف دورة PBKDF2 + ChaCha20-Poly1305). لا نص صريح على القرص أبدًا، وكلمة المرور الرئيسية لا تُحفظ ولا تُسجَّل.</p>
    <form action="onyx://passwords" method=post>
      <input type=hidden name=action value={action}>
      <button type="submit">{label}</button>
      <div class="field">
        <svg class="eye" width="19" height="19" viewBox="0 0 24 24" fill="none" aria-hidden="true"><path d="M3 12 C5.5 6.8 9 4.5 12 4.5 C15 4.5 18.5 6.8 21 12 C18.5 17.2 15 19.5 12 19.5 C9 19.5 5.5 17.2 3 12 Z" stroke="currentColor" stroke-width="1.7"/><circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="1.7"/><path d="M4.5 4.5 L19.5 19.5" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/></svg>
        <input type=password name=master autocomplete="off" autofocus
               placeholder="كلمة المرور الرئيسية" aria-label="كلمة المرور الرئيسية">
      </div>
    </form>
  </main>
  <nav class="widget chips" aria-label="تخصيص صفحة البداية">
    <a href="onyx://customize-background">خلفية تالية</a>
    <a href="onyx://customize-stats"><i></i>إحصاء الحجب</a>
    <a href="onyx://customize-shortcuts"><i></i>الاختصارات</a>
    <a href="onyx://customize-clock"><i></i>الساعة</a>
    <a href="onyx://customize">تخصيص <b>✦</b></a>
  </nav>
  <nav class="widget talk" aria-label="مكالمات ONYX">
    <a href="onyx://services?service=talk" aria-label="بدء مكالمة">مكالمات <span dir="ltr">Talk</span></a>
  </nav>
</body>
</html>
"##,
        favicon = crate::start_page::FAVICON_PNG_B64,
        bg = crate::start_page::background_photo_html(),
        brand = crate::start_page::brand_html(),
        notice_html = notice_html,
        action = action,
        label = label,
    )
}

fn passwords_page(dir: &Path, params: &HashMap<String, String>) -> String {
    let vault_exists = dir.join("passwords.vault").exists();
    // بلا نسخ إدخالات السر (REVSEC-05/C6-FINAL-INT):
    // صفوف العرض تُبنى مستعيرةً `st.vault.entries`
    // أثناء إمساك القفل، ولا يخرج من نطاقه إلا نص
    // الصفوف؛ كلمة مرور لا تظهر فيه إلا لصف الإظهار
    // المطلوب صراحة، ولا نسخة إدخال تنجو من القفل.
    let show = params.get("show").map(String::as_str).unwrap_or("");
    let unlocked_rows: Option<String> = vaults().lock().unwrap().get(&dir_key(dir)).map(|st| {
        let mut rows = String::new();
        for e in &st.vault.entries {
            let pw = if show == format!("{}|{}", e.origin, e.username) {
                esc(&e.password)
            } else {
                "••••••••".to_string()
            };
            rows.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td><code>{pw}</code></td>\
                 <td><a href=\"onyx://passwords?show={}\">إظهار</a> \
                 <a href=\"onyx://passwords?action=remove&origin={}&username={}&confirm=1\">حذف</a></td></tr>",
                esc(&e.origin),
                esc(&e.username),
                url_encode(&format!("{}|{}", e.origin, e.username)),
                url_encode(&e.origin),
                url_encode(&e.username)
            ));
        }
        rows
    });
    if unlocked_rows.is_none() {
        // شاشة القفل مرآة الصورة المعتمدة (TEAM18)؛
        // الإشعار (كلمة خاطئة مثلًا) يظهر فوق البطاقة.
        return render_passwords_locked_html(vault_exists, &take_notice(dir));
    }
    let mut rows = unlocked_rows.unwrap();
    if rows.is_empty() {
        rows = "<tr><td class=muted>الخزنة فارغة.</td></tr>".into();
    }
    page_shell(
        dir,
        "كلمات المرور",
        &format!(
            "<p><a href=\"onyx://passwords?action=lock\">قفل الخزنة</a></p>\
             <div class=card><form action=\"onyx://passwords\" method=post>\
             <input type=hidden name=action value=add>\
             <input name=origin placeholder=\"https://example.com\"> \
             <input name=username placeholder=المستخدم> \
             <input type=password name=password autocomplete=off placeholder=\"كلمة المرور\"> \
             <button>حفظ مشفرًا</button></form></div><table>{rows}</table>"
        ),
    )
}

fn permissions_page(dir: &Path) -> String {
    let store = PermissionStore::parse(&read_file(dir, "permissions.txt"));
    let mut rows = String::new();
    for (origin, perm, decision) in &store.rules {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td>\
             <td><a href=\"onyx://permissions?action=set&origin={}&perm={}&decision=ask\">إعادة سؤال</a></td></tr>",
            esc(origin),
            perm.key(),
            match decision {
                PermissionDecision::Allow => "سماح",
                PermissionDecision::Block => "حظر",
                PermissionDecision::Ask => "سؤال",
            },
            url_encode(origin),
            perm.key()
        ));
    }
    if rows.is_empty() {
        rows = "<tr><td class=muted>لا أذونات محفوظة — كل موقع يُسأل أول مرة.</td></tr>".into();
    }
    page_shell(
        dir,
        "أذونات المواقع",
        &format!(
            "<p class=muted>كاميرا/ميكروفون/موقع/إشعارات/حافظة: لا سماح صامت أبدًا.</p>\
             <table>{rows}</table>"
        ),
    )
}

fn clear_data_page(dir: &Path) -> String {
    page_shell(
        dir,
        "مسح بيانات التصفح",
        "<div class=card><form action=\"onyx://clear-data\" method=get>\
         <input type=hidden name=action value=clear>\
         <p><label>المدى <select name=range>\
         <option value=hour>آخر ساعة</option><option value=day>آخر يوم</option>\
         <option value=week>آخر أسبوع</option><option value=4weeks>آخر 4 أسابيع</option>\
         <option value=all>كل الوقت</option></select></label></p>\
         <p><label><input type=checkbox name=history checked> السجل</label><br>\
         <label><input type=checkbox name=cookies checked> الكوكيز وبيانات المواقع</label><br>\
         <label><input type=checkbox name=cache checked> الذاكرة المؤقتة</label><br>\
         <label><input type=checkbox name=downloads> قائمة التنزيلات</label><br>\
         <label><input type=checkbox name=permissions> أذونات المواقع</label><br>\
         <label><input type=checkbox name=passwords> كلمات المرور (خطر: حذف الخزنة)</label><br>\
         <label><input type=checkbox name=confirm_vault value=1> \
         أؤكد حذف الخزنة نهائيًا (يعمل فقط مع «كل الوقت»)</label></p>\
         <p class=muted>المدى الجزئي يطبق على السجل فقط؛ الكوكيز والكاش وقائمة \
         التنزيلات والأذونات والخزنة لا تُمسح إلا مع «كل الوقت» — لا مسح كلي \
         متنكر في مدى ساعة.</p>\
         <input type=hidden name=confirm value=1>\
         <button>مسح الآن</button></form></div>",
    )
}

pub fn load_extensions(dir: &Path) -> ExtensionRegistry {
    let mut reg = ExtensionRegistry::default();
    for (path, enabled, hash) in ExtensionRegistry::parse_entries(&read_file(dir, "extensions.txt"))
    {
        let manifest = Path::new(&path).join("manifest.json");
        if let Ok(text) = std::fs::read_to_string(&manifest) {
            if let Ok(mut ext) = parse_manifest(&text, &path) {
                // manifest تغيّر بعد الموافقة: تعطيل حتى
                // إعادة موافقة صريحة (S45-09).
                ext.enabled = enabled && (hash.is_empty() || hash == ext.manifest_hash);
                // تحميل من القرص: تخطي مكوّن مدمج مقصود
                // وموثق (LINK-07) — ليس إضافة مستخدم
                // ولا يُعرض ولا يُحقن؛ الرفض هنا لا
                // إعلان نجاح يقابله أصلًا.
                let _ = reg.install(ext);
            }
        }
    }
    reg
}

/// تثبيت إضافة في السجل مع إبقاء سبب الرفض معلنًا
/// (LINK-07/C6-FINAL-INT): مكوّن مدمج يرجع
/// `Err(BuiltinComponent)` ولا يدخل السجل، فلا تعلن
/// الصفحة «ثُبّتت» كذبًا ولا تكتب ملف نجاح. عند
/// النجاح يرجع اسم الإضافة لإعلان التثبيت.
fn install_extension(
    reg: &mut ExtensionRegistry,
    ext: ExtensionInfo,
) -> Result<String, ExtensionError> {
    let name = ext.name.clone();
    reg.install(ext)?;
    Ok(name)
}

/// سطح الإضافات بنسب مدير إضافات Brave/Chromium:
/// شريط أدوات 56px (عنوان + بحث حقيقي في المثبتة)،
/// شريط وضع مطور بالتثبيت المحلي unpacked وحده —
/// لا زر متجر ولا حزم ولا تحديث بلا خدمة خلفه —
/// وشبكة بطاقات ~340px بمفتاح تفعيل/تعطيل وحذف،
/// كلها أفعال حقيقية على السجل المحلي. البطاقة
/// تعرض ما في manifest فعلًا (اسم/إصدار/وصف/
/// أذونات/معرّف)؛ لا أيقونة مخترعة (رمز عام كما
/// الافتراضي عند غياب أيقونة) ولا تفاصيل وهمية.
fn extensions_page(dir: &Path, params: &HashMap<String, String>) -> String {
    let reg = load_extensions(dir);
    let q = params.get("q").cloned().unwrap_or_default();
    let qlc = q.trim().to_lowercase();
    let puzzle = "<svg width=22 height=22 viewBox=\"0 0 24 24\" fill=none aria-hidden=true>\
        <path d=\"M10 3.5a2 2 0 0 1 4 0V5h4.5A1.5 1.5 0 0 1 20 6.5V11h-1.5a2 2 0 1 0 0 4H20v4.5\
        A1.5 1.5 0 0 1 18.5 21H14v-1.5a2 2 0 1 0-4 0V21H5.5A1.5 1.5 0 0 1 4 19.5V15h1.5a2 2 0 1 0 0-4H4V6.5\
        A1.5 1.5 0 0 1 5.5 5H10V3.5Z\" stroke=currentColor stroke-width=1.7 stroke-linejoin=round/></svg>";
    let mut cards = String::new();
    let mut shown = 0usize;
    for e in &reg.items {
        if !qlc.is_empty()
            && !e.name.to_lowercase().contains(&qlc)
            && !e.description.to_lowercase().contains(&qlc)
            && !e.id.contains(&qlc)
        {
            continue;
        }
        shown += 1;
        let sensitive = sensitive_permissions(e);
        let mut perms: Vec<String> = e.permissions.clone();
        perms.extend(e.host_permissions.iter().cloned());
        let perms_text = if perms.is_empty() {
            "بدون أذونات معلنة".to_string()
        } else {
            format!("الأذونات: {}", perms.join("، "))
        };
        let sensitive_html = if sensitive.is_empty() {
            String::new()
        } else {
            format!(
                "<p class=warn>أذونات حساسة: {}</p>",
                esc(&sensitive.join("، "))
            )
        };
        let obstacle = if e.has_background || e.has_popup {
            "<p class=warn>لها background/نافذة منبثقة غير مدعومة بعد؛ \
             تعمل content scripts فقط.</p>"
        } else {
            ""
        };
        let desc = if e.description.trim().is_empty() {
            "بدون وصف في manifest.".to_string()
        } else {
            e.description.clone()
        };
        cards.push_str(&format!(
            "<article class=\"card{off}\">\
             <div class=head><span class=icon>{puzzle}</span>\
             <div class=titlebox><div class=name title=\"{name}\">{name}</div>\
             <div class=ver>الإصدار {version} · MV{mv}</div></div></div>\
             <p class=desc>{desc}</p>\
             <p class=meta title=\"{perms}\">{perms}</p>{sensitive_html}{obstacle}\
             <p class=id dir=ltr>{id}</p>\
             <div class=foot>\
             <a class=remove href=\"onyx://extensions?action=remove&amp;id={id}&amp;confirm=1\">إزالة</a>\
             <span class=spacer></span><span class=state>{state}</span>\
             <a class=\"switch{on}\" role=switch aria-checked={checked} \
             aria-label=\"{toggle_label}: {name}\" \
             href=\"onyx://extensions?action={action}&amp;id={id}\"><i></i></a>\
             </div></article>",
            off = if e.enabled { "" } else { " off" },
            puzzle = puzzle,
            name = esc(&e.name),
            version = esc(&e.version),
            mv = e.manifest_version,
            desc = esc(&desc),
            perms = esc(&perms_text),
            sensitive_html = sensitive_html,
            obstacle = obstacle,
            id = e.id,
            state = if e.enabled { "مفعّلة" } else { "معطّلة" },
            on = if e.enabled { " on" } else { "" },
            checked = e.enabled,
            toggle_label = if e.enabled { "تعطيل" } else { "تفعيل" },
            action = if e.enabled { "disable" } else { "enable" },
        ));
    }
    let body = if shown == 0 {
        if reg.items.is_empty() {
            format!(
                "<section class=empty><span class=empty-icon>{puzzle}</span>\
                 <h2>لا إضافات مثبتة</h2>\
                 <p>ثبّت إضافة محلية من مجلد unpacked في شريط وضع المطور أعلاه.</p></section>"
            )
        } else {
            format!(
                "<section class=empty><span class=empty-icon>{puzzle}</span>\
                 <h2>لا نتائج مطابقة</h2>\
                 <p>لا إضافة مثبتة تطابق «{}». \
                 <a href=\"onyx://extensions\">عرض الكل</a></p></section>",
                esc(q.trim())
            )
        }
    } else {
        format!("<section class=grid aria-label=\"الإضافات المثبتة\">{cards}</section>")
    };
    let notice = take_notice(dir);
    let notice_html = if notice.is_empty() {
        String::new()
    } else {
        format!("<p class=notice role=status>{}</p>", esc(&notice))
    };
    let (lang_code, ui_dir) = ui_lang_dir(dir);
    format!(
        r#"<!DOCTYPE html>
<html lang="{lang_code}" dir="{ui_dir}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>الإضافات — ONYX RUST</title>
<link rel="icon" type="image/png" href="data:image/png;base64,{favicon}">
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; min-height: 100dvh; overflow-x: hidden;
         background: #1a1b21; color: #ececf1;
         font-family: 'Noto Sans Arabic', 'Segoe UI', system-ui, sans-serif; }}
  a {{ color: #8ab4f8; text-decoration: none; }}
  a:hover {{ text-decoration: underline; }}
  .toolbar {{ position: sticky; top: 0; z-index: 2; height: 56px;
              display: flex; align-items: center; gap: 18px;
              padding: 0 clamp(14px, 2vw, 28px);
              background: #21222a; border-bottom: 1px solid #33343f; }}
  .toolbar h1 {{ margin: 0; flex: none; font-size: 17px; font-weight: 600; white-space: nowrap;
                 display: flex; align-items: center; gap: 10px; }}
  .toolbar h1 svg {{ color: #a7a8b3; }}
  form.search {{ flex: 1 1 auto; min-width: 0; max-width: 680px;
                 margin-inline: auto; position: relative; }}
  form.search svg {{ position: absolute; inset-inline-end: 14px; top: 50%;
                     transform: translateY(-50%); color: #a7a8b3; pointer-events: none; }}
  form.search input {{ width: 100%; height: 36px; padding: 0 16px; padding-inline-end: 40px;
                       font: inherit; font-size: 14px; color: #ececf1;
                       background: #2b2c34; border: 1px solid transparent;
                       border-radius: 18px; outline: none; }}
  form.search input::placeholder {{ color: #a7a8b3; }}
  form.search input:focus {{ border-color: #8ab4f8; background: #26272f; }}
  .count {{ font-size: 13px; color: #a7a8b3; white-space: nowrap; }}
  .wrap {{ width: 100%; max-width: 1720px; margin: 0 auto;
           padding: 20px clamp(14px, 2.5vw, 36px) 44px; }}
  .notice {{ margin: 0 0 16px; padding: 10px 16px; font-size: 14px; border-radius: 8px;
             background: rgba(46,74,52,.55); border: 1px solid rgba(130,190,140,.45); }}
  .devbar {{ padding: 14px 18px 12px; margin-bottom: 20px; background: #21222a;
             border: 1px solid #33343f; border-radius: 12px; }}
  .devbar .dev-title {{ font-size: 14px; font-weight: 600; }}
  .devbar .dev-note {{ font-size: 12.5px; color: #a7a8b3; margin-inline-start: 10px; }}
  form.install {{ display: flex; flex-wrap: wrap; align-items: center; gap: 12px;
                  margin-top: 12px; }}
  form.install input[type=text] {{ flex: 1 1 min(300px, 100%); min-width: 0; height: 36px;
                  padding: 0 14px; font: inherit; font-size: 13.5px; color: #ececf1;
                  background: #2b2c34; border: 1px solid #3c3d47;
                  border-radius: 8px; outline: none; }}
  form.install input[type=text]:focus {{ border-color: #8ab4f8; }}
  form.install label {{ display: flex; align-items: center; gap: 7px;
                        font-size: 13px; color: #c9cad2; cursor: pointer; }}
  form.install button {{ height: 36px; padding: 0 18px; font: inherit; font-size: 13.5px;
                  font-weight: 600; color: #8ab4f8; background: transparent;
                  border: 1px solid #4a4b58; border-radius: 18px; cursor: pointer; }}
  form.install button:hover {{ background: rgba(138,180,248,.12); border-color: #8ab4f8; }}
  .devbar .honest {{ margin: 10px 0 0; font-size: 12.5px; line-height: 1.6; color: #a7a8b3; }}
  .grid {{ display: grid; gap: 16px; justify-content: center;
           grid-template-columns: repeat(auto-fit, minmax(min(340px, 100%), 400px)); }}
  .card {{ display: flex; flex-direction: column; min-height: 188px;
           padding: 18px 20px 14px; background: #26272f;
           border: 1px solid #36373f; border-radius: 12px; }}
  .card .head {{ display: flex; align-items: center; gap: 14px; min-width: 0; }}
  .card .icon {{ flex: none; width: 40px; height: 40px; display: grid; place-items: center;
                 color: #a7a8b3; background: #31323c; border-radius: 10px; }}
  .card .titlebox {{ min-width: 0; }}
  .card .name {{ font-size: 15px; font-weight: 600; line-height: 1.35;
                 white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}
  .card .ver {{ font-size: 12.5px; color: #a7a8b3; margin-top: 2px; }}
  .card .desc {{ margin: 12px 0 0; font-size: 13px; line-height: 1.6; color: #c9cad2;
                 display: -webkit-box; -webkit-line-clamp: 2;
                 -webkit-box-orient: vertical; overflow: hidden; }}
  .card .meta {{ margin: 8px 0 0; font-size: 12px; color: #a7a8b3;
                 white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}
  .card .warn {{ margin: 6px 0 0; font-size: 12.5px; line-height: 1.55; color: #f0b35e; }}
  .card .id {{ margin: 8px 0 0; font-size: 11px; color: #83848f;
               font-family: Consolas, 'Courier New', monospace;
               white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }}
  .card.off .head, .card.off .desc, .card.off .meta, .card.off .id {{ opacity: .5; }}
  .card .foot {{ margin-top: auto; padding-top: 14px; display: flex; align-items: center;
                 gap: 12px; border-top: 1px solid #33343f; }}
  .card .remove {{ font-size: 13.5px; font-weight: 600; color: #f28b82; }}
  .card .spacer {{ flex: 1; }}
  .card .state {{ font-size: 13px; color: #a7a8b3; }}
  .switch {{ position: relative; flex: none; width: 36px; height: 20px;
             border-radius: 999px; background: #4a4b55; }}
  .switch i {{ position: absolute; top: 3px; inset-inline-start: 3px;
               width: 14px; height: 14px; border-radius: 50%; background: #ececf1; }}
  .switch.on {{ background: #8ab4f8; }}
  .switch.on i {{ inset-inline-start: 19px; background: #1a1b21; }}
  .empty {{ text-align: center; padding: 72px 20px; color: #a7a8b3; }}
  .empty-icon {{ display: inline-grid; place-items: center; width: 64px; height: 64px;
                 color: #83848f; background: #26272f; border: 1px solid #36373f;
                 border-radius: 16px; }}
  .empty-icon svg {{ width: 32px; height: 32px; }}
  .empty h2 {{ margin: 18px 0 6px; font-size: 17px; font-weight: 600; color: #ececf1; }}
  .empty p {{ margin: 0; font-size: 13.5px; }}
  @media (max-width: 720px) {{
    .toolbar {{ padding: 0 14px; gap: 12px; }}
    .count {{ display: none; }}
    .wrap {{ padding: 16px 14px 36px; }}
    .grid {{ grid-template-columns: 1fr; }}
    .devbar {{ padding: 14px; }}
    form.install label {{ flex: 1 1 200px; }}
  }}
  /* نافذة صغيرة: شريط واحد مضغوط بلا فيض أفقي،
     بطاقة بعرض الشاشة وزر تثبيت كامل العرض. */
  @media (max-width: 480px) {{
    .toolbar {{ height: 52px; padding: 0 12px; gap: 10px; }}
    .toolbar h1 {{ font-size: 15px; gap: 7px; }}
    .toolbar h1 svg {{ width: 18px; height: 18px; }}
    form.search input {{ height: 34px; font-size: 13px; padding-inline-end: 34px; }}
    .wrap {{ padding: 12px 12px 32px; }}
    .devbar {{ margin-bottom: 14px; }}
    .devbar .dev-note {{ display: block; margin: 3px 0 0; }}
    form.install button {{ width: 100%; }}
    .card {{ min-height: 0; padding: 16px 16px 12px; }}
    .card .icon {{ width: 36px; height: 36px; }}
    .empty {{ padding: 44px 12px; }}
  }}
  /* مكبّرة/ملء شاشة كبيرة: أعمدة أكثر بنفس عرض
     البطاقة، لا بطاقات متمددة ولا فراغ جانبي ضخم. */
  @media (min-width: 1600px) {{
    .toolbar {{ padding: 0 36px; }}
    form.search {{ max-width: 760px; }}
    .wrap {{ padding-top: 24px; }}
    .grid {{ gap: 20px; }}
  }}
  @media (display-mode: fullscreen) {{
    .wrap {{ max-width: 1840px; }}
  }}
  /* ارتفاع صغير (تقسيم/ملء شاشة أفقي قصير). */
  @media (max-height: 560px) {{
    .wrap {{ padding-top: 14px; }}
    .devbar {{ margin-bottom: 14px; }}
    .empty {{ padding: 36px 16px; }}
  }}
</style>
</head>
<body>
  <header class="toolbar">
    <h1>{puzzle}الإضافات</h1>
    <form class="search" action="onyx://extensions" method="get" role="search">
      <input type="text" name="q" value="{q}" placeholder="بحث في الإضافات المثبتة"
             aria-label="بحث في الإضافات المثبتة">
      <svg width="17" height="17" viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="11" cy="11" r="7" stroke="currentColor" stroke-width="2"/><path d="m16.5 16.5 4.5 4.5" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>
    </form>
    <span class="count">المثبتة: {total}</span>
  </header>
  <main class="wrap">
    {notice_html}
    <section class="devbar" aria-label="وضع المطور">
      <span class="dev-title">وضع المطور</span>
      <span class="dev-note">التثبيت المحلي فقط</span>
      <form class="install" action="onyx://extensions" method="get">
        <input type="hidden" name="action" value="install">
        <input type="text" name="path" dir="ltr" placeholder="مسار مجلد إضافة unpacked"
               aria-label="مسار مجلد إضافة unpacked">
        <label><input type="checkbox" name="confirm" value="1">
          راجعت أذونات manifest وأوافق على التفعيل</label>
        <button>تحميل إضافة غير مضغوطة</button>
      </form>
      <p class="honest">لا متجر إضافات مربوط هنا، فلا تثبيت إلا من مجلد محلي.
        بدون تعليم الموافقة يعرض التثبيتُ الأذوناتِ للمراجعة أولًا ولا يثبّت.
        تعمل content scripts للإضافات المفعّلة في الصفحات المطابقة؛
        background والنوافذ المنبثقة غير مدعومة بعد.</p>
    </section>
    {body}
  </main>
</body>
</html>
"#,
        lang_code = lang_code,
        ui_dir = ui_dir,
        favicon = crate::start_page::FAVICON_PNG_B64,
        puzzle = puzzle,
        q = esc(&q),
        total = reg.items.len(),
        notice_html = notice_html,
        body = body,
    )
}

/// غلاف صفحة المحفظة البصري (TEAM18 مرآة الصورة
/// المعتمدة 1344×756، سطح المحفظة 1344×666 بعد شريط
/// المتصفح): نفس خلفية الجبال المولَّدة وشعار ONYX
/// RUST وودجت الإحصاء/Talk/الشرائح كما صفحة البداية،
/// وبطاقة زجاجية وسطية 500px. الهوية كلها لنا — لا اسم
/// متصفح آخر — وأيقونة التبويب علامتنا المعتمدة.
/// أرقام الإحصاء صفر كما صفحة البداية الحية اليوم
/// (لا مصدر عدّ مربوط بهذه الطبقة بعد؛ لا رقم مخترع
/// غير الصفر المعلن في الصورة نفسها).
fn wallet_shell(dir: &Path, card_class: &str, card_body: &str) -> String {
    let notice = take_notice(dir);
    let notice_html = if notice.is_empty() {
        String::new()
    } else {
        format!("<p class=notice>{}</p>", esc(&notice))
    };
    format!(
        r##"<!DOCTYPE html>
<html lang="ar" dir="rtl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>المحفظة — ONYX RUST</title>
<link rel="icon" type="image/png" href="data:image/png;base64,{favicon}">
<style>
  * {{ box-sizing: border-box; }}
  body {{ margin: 0; min-height: 100vh; color: #ffffff;
         font-family: 'Noto Sans Arabic', 'Segoe UI', system-ui, sans-serif;
         background: #2a2019; position: relative; overflow-x: hidden; }}
  .bg {{ position: fixed; inset: 0; width: 100%; height: 100%; z-index: -1; object-fit: cover; }}
  .brand {{ position: absolute; top: 18px; inset-inline-start: 26px;
            font-weight: 700; letter-spacing: 2.5px; font-size: 15px;
            text-shadow: 0 1px 8px rgba(0,0,0,.55); }}
  .brand .diamond {{ color: #ffcc00; margin-inline-start: 7px; font-size: 12px; }}
  .brand .rust {{ background: #ffcc00; color: #000; padding: 1px 9px;
                  border-radius: 6px; margin-inline-start: 7px; letter-spacing: 2px; }}
  main {{ display: flex; justify-content: center;
          padding: clamp(40px, 26.4vh, 176px) 16px 130px; }}
  .wallet-card {{ width: min(500px, 100%); padding: 22px 28px 16px;
           background: linear-gradient(160deg, rgba(70,58,44,.62), rgba(38,32,27,.72));
           border: 1px solid rgba(255,220,170,.30); border-radius: 16px;
           backdrop-filter: blur(10px);
           box-shadow: 0 14px 42px rgba(0,0,0,.40), inset 0 1px 0 rgba(255,220,170,.18); }}
  .wallet-card.wide {{ width: min(640px, 100%); }}
  .wallet-head {{ display: flex; align-items: center; gap: 12px; }}
  .wallet-head h1 {{ margin: 0; font-size: 28px; font-weight: 600; color: #f3e9d7; line-height: 1.2; }}
  .warn {{ color: #e2b96e; font-size: 15px; font-weight: 550; line-height: 1.8; margin: 10px 0 16px; }}
  .notice {{ background: rgba(29,42,29,.85); border: 1px solid #2f5d2f;
             padding: 10px; border-radius: 10px; }}
  form.unlock {{ display: flex; flex-direction: row-reverse; gap: 12px; }}
  form.stack {{ display: flex; flex-direction: column; gap: 12px; margin-top: 14px; }}
  .field {{ position: relative; flex: 1; min-width: 0; }}
  .field svg {{ position: absolute; inset-inline-start: 14px; top: 50%;
                transform: translateY(-50%); color: #e2b96e; pointer-events: none; }}
  input {{ width: 100%; height: 48px; padding: 0 16px; padding-inline-start: 42px;
           background: rgba(255,255,255,.07); color: #ffffff;
           border: 1px solid rgba(255,255,255,.20); border-radius: 10px;
           font-size: 15px; font-family: inherit; outline: none; }}
  input::placeholder {{ color: #cfc6ba; }}
  input:focus {{ border-color: #ffcc00; box-shadow: 0 0 0 1px rgba(255,204,0,.5); }}
  button {{ height: 48px; padding: 0 22px; background: #ffffff; color: #000000;
            border: 0; border-radius: 10px; font-size: 16px; font-weight: 700;
            font-family: inherit; cursor: pointer; flex: none; }}
  button:hover {{ background: #ffcc00; }}
  .foot-rule {{ display: flex; align-items: center; gap: 12px; margin-top: 26px; }}
  .foot-rule .line {{ width: 72px; flex: none; height: 1px; background: rgba(255,255,255,.16); }}
  .foot-rule .spacer {{ flex: 1; }}
  .foot-rule .dash {{ width: 16px; height: 4px; border-radius: 2px; background: #ffcc00; }}
  .foot-rule .diamond {{ color: #e2b96e; font-size: 11px; }}
  .muted {{ color: #d8cfc4; }} a {{ color: #ffcc00; }}
  code {{ direction: ltr; unicode-bidi: embed; word-break: break-all; }}
  .widget {{ position: absolute; bottom: 18px; }}
  .stats {{ inset-inline-start: 24px; width: min(505px, calc(100vw - 48px));
           display: flex; align-items: center; padding: 10px 18px;
           background: rgba(26,20,16,.72); border: 1px solid rgba(255,220,170,.24);
           border-radius: 15px; backdrop-filter: blur(8px);
           box-shadow: 0 8px 30px rgba(0,0,0,.35); }}
  .stats .shield {{ flex: none; margin-inline-end: 6px; }}
  .stats div {{ flex: 1; text-align: center; padding: 0 12px; }}
  .stats div + div {{ border-inline-start: 1px solid rgba(255,255,255,.16); }}
  .stats strong {{ display: block; font-size: 22px; font-weight: 600; line-height: 1.15; }}
  .stats span {{ color: #e3d9cc; font-size: 12px; white-space: nowrap; }}
  .chips {{ inset-inline-end: 24px; display: flex; flex-wrap: wrap; gap: 8px; }}
  .chips a {{ color: #ffffff; text-decoration: none; font-size: 13px;
           padding: 6px 13px; border: 1px solid rgba(255,255,255,.20);
           border-radius: 999px; background: rgba(20,17,14,.72);
           backdrop-filter: blur(8px); display: inline-flex;
           align-items: center; gap: 7px; }}
  .chips a:hover {{ border-color: #ffcc00; }}
  .talk {{ inset-inline-start: 24px; bottom: 96px; }}
  .talk a {{ color: #ffffff; text-decoration: none; font-size: 13px;
           padding: 6px 14px; border: 1px solid rgba(255,255,255,.22);
           border-radius: 999px; background: rgba(20,17,14,.72);
           backdrop-filter: blur(8px); display: inline-block; }}
  .talk a:hover {{ border-color: #ffcc00; }}
  @media (max-width: 899px) {{
    main {{ padding-bottom: 40px; }}
    .widget {{ position: static; margin: 14px 16px 0; }}
    .stats {{ width: auto; }} .chips {{ justify-content: center; }}
  }}
</style>
</head>
<body>
  {bg}
  <div class="brand"><span dir="ltr">ONYX<span class="rust">RUST</span><span class="diamond">◆</span></span></div>
  <main><section class="wallet-card {card_class}" aria-label="المحفظة">
    <div class="wallet-head">
      <svg width="36" height="36" viewBox="0 0 24 24" fill="none" aria-hidden="true"><path d="M4 7.5 C4 6.1 5.1 5 6.5 5 H18 a1.5 1.5 0 0 1 1.5 1.5 V8" stroke="#e8b96a" stroke-width="1.7" stroke-linecap="round"/><path d="M4 7.5 H18.5 a1.5 1.5 0 0 1 1.5 1.5 v8 a1.5 1.5 0 0 1-1.5 1.5 H6 a2 2 0 0 1-2-2 Z" stroke="#e8b96a" stroke-width="1.7" stroke-linejoin="round"/><circle cx="16.6" cy="13.5" r="1.3" fill="#e8b96a"/></svg>
      <h1>المحفظة</h1>
    </div>
    {notice_html}
    {card_body}
    <div class="foot-rule" aria-hidden="true"><span class="diamond">◆</span><span class="line"></span><span class="spacer"></span><span class="line"></span><span class="dash"></span></div>
  </section></main>
  <section class="widget stats" aria-label="إحصاء الحجب">
    <svg class="shield" width="22" height="22" viewBox="0 0 24 24" fill="none" aria-hidden="true"><path d="M12 3 L19 5.5 V11 C19 16 16 19.4 12 21 C8 19.4 5 16 5 11 V5.5 Z" stroke="#ffcc00" stroke-width="1.8" stroke-linejoin="round"/><path d="M8.8 11.6 L11 13.8 L15.4 9.4" stroke="#ffcc00" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>
    <div><strong>0</strong><span>إعلان/متعقّب محجوب</span></div>
    <div><strong>0</strong><span>في هذه الجلسة</span></div>
    <div><strong dir="ltr">0s</strong><span>وقت محفوظ تقريبي</span></div>
  </section>
  <nav class="widget talk" aria-label="مكالمات ONYX"><a href="onyx://services?service=talk" aria-label="بدء مكالمة">مكالمات <span dir="ltr">Talk</span></a></nav>
  <nav class="widget chips" aria-label="روابط سريعة">
    <a href="onyx://settings">الإعدادات <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="12" cy="12" r="3.2" stroke="currentColor" stroke-width="1.8"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg></a>
    <a href="onyx://customize-clock">الساعة <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="12" cy="12" r="8.5" stroke="currentColor" stroke-width="1.8"/><path d="M12 7.5V12l3 2" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg></a>
    <a href="onyx://customize">تخصيص <svg width="15" height="15" viewBox="0 0 24 24" fill="none" aria-hidden="true"><path d="M5 7h9m4 0h1M5 17h3m4 0h7" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/><circle cx="16" cy="7" r="2.2" stroke="currentColor" stroke-width="1.9"/><circle cx="10" cy="17" r="2.2" stroke="currentColor" stroke-width="1.9"/></svg></a>
  </nav>
</body>
</html>
"##,
        favicon = crate::start_page::FAVICON_PNG_B64,
        bg = crate::start_page::background_photo_html(),
        card_class = card_class,
        notice_html = notice_html,
        card_body = card_body,
    )
}

fn wallet_page(dir: &Path, params: &HashMap<String, String>) -> String {
    let exists = dir.join("wallet.vault").exists();
    let unlocked_addr: Option<(String, String)> =
        wallets().lock().unwrap().get(&dir_key(dir)).and_then(|st| {
            st.wallet
                .address()
                .ok()
                .map(|a| (a, st.last_signature.clone()))
        });
    if unlocked_addr.is_none() {
        if exists {
            // الحالة في الصورة المعتمدة حرفيًا: تحذير ذهبي
            // وحقل كلمة مرور وزر «فتح» أبيض عند بداية
            // الاتجاه (يمين RTL).
            return wallet_shell(
                dir,
                "",
                "<p class=warn>محفظة أساسية للتجربة: لا أموال حقيقية \
                 قبل مراجعة أمنية مستقلة. المفتاح مشفر محليًا ولا يغادر الجهاز.</p>\
                 <form class=unlock action=\"onyx://wallet\" method=post>\
                 <input type=hidden name=action value=unlock>\
                 <span class=field>\
                 <svg width=\"18\" height=\"18\" viewBox=\"0 0 24 24\" fill=\"none\" aria-hidden=\"true\"><circle cx=\"8\" cy=\"14\" r=\"4.5\" stroke=\"currentColor\" stroke-width=\"1.8\"/><path d=\"M11.2 10.8 L20 2 M16.5 5.5 L19.5 8.5 M13.8 8.2 L16.3 10.7\" stroke=\"currentColor\" stroke-width=\"1.8\" stroke-linecap=\"round\"/></svg>\
                 <input type=password name=password autocomplete=off placeholder=\"كلمة مرور المحفظة\" aria-label=\"كلمة مرور المحفظة\"></span>\
                 <button>فتح</button></form>",
            );
        }
        return wallet_shell(
            dir,
            "",
            "<p class=warn>محفظة أساسية للتجربة: لا أموال حقيقية \
             قبل مراجعة أمنية مستقلة. المفتاح مشفر محليًا ولا يغادر الجهاز.</p>\
             <form class=stack action=\"onyx://wallet\" method=post>\
             <input type=hidden name=action value=create>\
             <span class=field><input type=password name=password autocomplete=off placeholder=\"كلمة مرور جديدة\" aria-label=\"كلمة مرور جديدة\"></span>\
             <button>إنشاء حساب EVM</button></form>\
             <form class=stack action=\"onyx://wallet\" method=post>\
             <input type=hidden name=action value=import>\
             <span class=field><input name=key type=password autocomplete=off placeholder=\"مفتاح خاص hex (تجريبي فقط)\" aria-label=\"مفتاح خاص hex (تجريبي فقط)\"></span>\
             <span class=field><input type=password name=password autocomplete=off placeholder=\"كلمة مرور\" aria-label=\"كلمة مرور\"></span>\
             <button>استيراد</button></form>",
        );
    }
    let (wallet_address, sig) = unlocked_addr.unwrap();
    // الرصيد لا يأتي من query قابلة للتزوير (S45-07):
    // بلا عميل RPC لا رقم يعرض أصلًا.
    let _ = params;
    let chain_id = crate::wallet_signing::selected_chain_id(dir);
    let rpc_host = crate::wallet_signing::configured_rpc_endpoint(dir)
        .map(|endpoint| {
            endpoint
                .split("://")
                .nth(1)
                .and_then(|rest| rest.split(['/', '?']).next())
                .unwrap_or("-")
                .to_string()
        })
        .unwrap_or_else(|| "غير مضبوطة".into());
    let balance = format!(
        "<p class=muted>السلسلة المختارة: {} ({}) · مضيف RPC: {}</p>\
         <form class=stack action=\"onyx://wallet\" method=post>\
         <input type=hidden name=action value=rpc-save>\
         <span class=field><input name=chain_id placeholder=\"chain id عشري\" value=\"{}\"></span>\
         <span class=field><input name=rpc_url type=password autocomplete=off placeholder=\"نقطة RPC خاصة بك (https أو loopback)\"></span>\
         <label><input type=checkbox name=activate value=1 checked style=\"width:auto;height:auto\"> التبديل لها</label>\
         <button>حفظ RPC</button></form>\
         <form class=stack action=\"onyx://wallet\" method=post>\
         <input type=hidden name=action value=chain-switch>\
         <span class=field><input name=chain_id placeholder=\"chain id مضبوطة\"></span>\
         <button>تبديل السلسلة</button></form>",
        chain_id,
        crate::wallet_signing::chain_id_hex(chain_id),
        esc(&rpc_host),
        chain_id
    );
    let sig_html = if sig.is_empty() {
        String::new()
    } else {
        format!("<p>آخر توقيع: <code>{}</code></p>", esc(&sig))
    };
    wallet_shell(
        dir,
        "wide",
        &format!(
            "<p>العنوان: <code>{}</code></p>{balance}\
             <p><a href=\"onyx://wallet?action=lock\">قفل</a></p>\
             <form class=stack action=\"onyx://wallet\" method=post>\
             <input type=hidden name=action value=sign-message>\
             <span class=field><input name=message placeholder=\"رسالة للتوقيع EIP-191\"></span>\
             <span class=field><input type=password name=password autocomplete=off placeholder=\"كلمة مرور المحفظة للتأكيد\"></span>\
             <label><input type=checkbox name=confirm value=1 style=\"width:auto;height:auto\"> \
             أؤكد صراحة توقيع هذه الرسالة من عنواني أعلاه</label>\
             <button>توقيع</button></form>{sig_html}",
            wallet_address
        ),
    )
}

/// أفعال تحمل سرًا (رئيسية/كلمة موقع/مفتاح/تأكيد
/// توقيع): لا تُنفذ من query رابط أبدًا (REV2-02).
fn is_secret_action(page: &str, action: &str) -> bool {
    matches!(
        (page, action),
        ("passwords", "create" | "unlock" | "add")
            | (
                "wallet",
                "create" | "import" | "unlock" | "sign-message" | "rpc-save" | "chain-switch"
            )
    )
}

/// أسماء بارامترات سر معروفة؛ وجود أيٍّ منها في query
/// (ولو مرمّزًا أو بحالة مختلفة أو عاريًا أو مع فعل آخر
/// أو فعل مكرر يخفي فعل السر) يرفض التنفيذ من قناة GET
/// رفضًا مغلقًا، بنمط مرحلتي 6 و7.
const SECRET_PARAM_NAMES: &[&str] = &[
    "master",
    "password",
    "passwd",
    "pwd",
    "passphrase",
    "key",
    "api_key",
    "apikey",
    "private_key",
    "seed",
    "sync_code_hex",
];

/// مفتاح بارامتر مطبّعًا للمقارنة الأمنية: فك ترميز ثم
/// خفض ASCII، فتنكرات `Private`/`MASTER`/`%70rivate`
/// لا تتجاوز فحوص السر/الخاصة وإن لم ينفّذها `parse_query`
/// بمفتاحها الحرفي أصلًا (فشل مغلق).
fn normalized_param_key(pair: &str) -> String {
    url_decode(pair.split('=').next().unwrap_or("")).to_ascii_lowercase()
}

/// هل في الطلب بارامتر سر بأي تنكر (مرمّز/حالة/عاري بلا
/// `=`)؟ قناة GET ترفضه كله: السر في رابط يدخل السجل
/// والجلسة مهما كان الفعل المرافق.
fn has_secret_param(raw: &str) -> bool {
    raw.split('&')
        .filter(|p| !p.is_empty())
        .any(|pair| SECRET_PARAM_NAMES.contains(&normalized_param_key(pair).as_str()))
}

/// هل العرض خاص؟ `private=1` صريحة، أو `private` عارية،
/// أو ازدواج `private` ملتبس بأي قيم/ترتيب/تنكر: العرض
/// يفشل مغلقًا كخاصة فلا تظهر بيانات عادية بآخر-قيمة-تكسب.
fn query_is_private(raw: &str) -> bool {
    let mut seen = false;
    for pair in raw.split('&').filter(|p| !p.is_empty()) {
        if normalized_param_key(pair) != "private" {
            continue;
        }
        if seen {
            return true;
        }
        seen = true;
        match pair.split_once('=') {
            None => return true,
            Some((_, value)) if url_decode(value) == "1" => return true,
            _ => {}
        }
    }
    false
}

/// تكرار ملتبس لمفتاح حاكم (`action`/`private`/
/// `confirm`/بارامتر سر) بعد فك الترميز والتطبيع: `parse_query` آخر قيمة
/// تكسب، فازدواج مثل `private=1&private=0` كان ينفّذ
/// في جسم Rust الخام رغم علامة المضيف الخاصة،
/// و`confirm=0&confirm=1` كان يحسم التأكيد بالتخمين.
/// لا يُحسم أيٌّ منهما، بل يُرفض صراحة كما مرحلتا 6/7
/// (دفاع في العمق فوق حذف FFI لبارامتر `private`).
fn has_ambiguous_duplicate(raw: &str) -> bool {
    let mut seen: Vec<String> = Vec::new();
    for pair in raw.split('&').filter(|p| !p.is_empty()) {
        let key = normalized_param_key(pair);
        if matches!(key.as_str(), "action" | "private" | "confirm")
            || SECRET_PARAM_NAMES.contains(&key.as_str())
        {
            // عارٍ بلا `=` أو بتنكر حالة (`Private`/`MASTER`)
            // ملتبس بذاته: نماذجنا لا تنتجه و`parse_query`
            // لا ينفذه بمفتاحه، فلا يُحسم معناه تخمينًا.
            let decoded = url_decode(pair.split('=').next().unwrap_or(""));
            if !pair.contains('=') || decoded != key || seen.contains(&key) {
                return true;
            }
            seen.push(key);
        }
    }
    false
}

/// تنفيذ فعل من query رابط؛ يعيد سطر سجل آمنًا (بلا
/// أسرار أبدًا). أفعال الأسرار مرفوضة هنا رفضًا مغلقًا
/// حتى لو كتب المستخدم الرابط يدويًا في شريط العنوان:
/// السر في query كان يدخل السجل والجلسة (REV2-02).
pub fn handle_action(page: &str, profile_dir: &Path, query: &str) -> String {
    handle_action_channel(page, profile_dir, query, false)
}

/// تنفيذ فعل من جسم POST (`application/x-www-form-
/// urlencoded` كما يرسله نموذج `method=post`): القناة
/// الوحيدة لأفعال الأسرار. على مضيف CEF قراءة جسم
/// الطلب (`CefRequest::GetPostData`) وتمريره هنا عبر
/// FFI دون تسجيله، وإلحاق `private=1` من عنده إن كانت
/// النافذة خاصة (لا من النموذج). الربط خارج نطاق
/// C6-SEC وموثق للمنسق؛ بلا ربط ترفض الأفعال ولا
/// تتسرب الأسرار عبر GET.
pub fn handle_action_body(page: &str, profile_dir: &Path, body: &str) -> String {
    handle_action_channel(page, profile_dir, body, true)
}

fn handle_action_channel(
    page: &str,
    profile_dir: &Path,
    query: &str,
    secret_channel: bool,
) -> String {
    enforce_auto_lock();
    let params = parse_query(query);
    let action = params.get("action").cloned().unwrap_or_default();
    if !secret_channel && (is_secret_action(page, &action) || has_secret_param(query)) {
        set_notice(
            profile_dir,
            "رفض: أفعال الأسرار لا تعمل من رابط؛ استعمل نموذج الصفحة.",
        );
        return "SECRET_ACTION_REQUIRES_POST".into();
    }
    if has_ambiguous_duplicate(query) {
        set_notice(profile_dir, "رفض: بارامترات مكررة ملتبسة في طلب الفعل.");
        return "STAGE45_AMBIGUOUS_PARAMS_REJECTED".into();
    }
    // خاصة: لا أفعال بيانات عادية أصلًا (REV4-02)؛
    // التنزيلات وحدها كما في العرض، وسجلها في مجلدها.
    if query_is_private(query) && page != "downloads" {
        return "PRIVATE_ACTION_REJECTED".into();
    }
    // أفعال مدمرة تحتاج confirm=1 صريحًا من واجهة داخلية
    // (S45-11): رابط محتوى متحكم فيه بلا تأكيد لا ينفذ.
    let destructive = matches!(
        (page, action.as_str()),
        ("downloads", "remove" | "clear-finished" | "cancel")
            | ("bookmarks", "remove")
            | ("history", "delete" | "delete-range")
            | ("passwords", "remove")
            | ("clear-data", "clear")
            | ("extensions", "remove")
    );
    if destructive && params.get("confirm").map(|v| v != "1").unwrap_or(true) {
        set_notice(profile_dir, "رفض: فعل مدمر بلا تأكيد صريح.");
        return "DESTRUCTIVE_REJECTED_NO_CONFIRM".into();
    }
    let get = |k: &str| params.get(k).cloned().unwrap_or_default();
    match (page, action.as_str()) {
        ("downloads", "remove") => {
            let mut mgr = DownloadManager::parse_all(&read_file(profile_dir, "downloads.txt"));
            let idx: usize = get("idx").parse().unwrap_or(usize::MAX);
            let ok = mgr.apply(idx, DownloadAction::Remove);
            write_file(profile_dir, "downloads.txt", &mgr.serialize_all());
            set_notice(
                profile_dir,
                if ok {
                    "أُزيل التنزيل من القائمة."
                } else {
                    "تعذر الإزالة."
                },
            );
            "DOWNLOAD_REMOVE".into()
        }
        ("downloads", "clear-finished") => {
            let mut mgr = DownloadManager::parse_all(&read_file(profile_dir, "downloads.txt"));
            mgr.clear_finished();
            write_file(profile_dir, "downloads.txt", &mgr.serialize_all());
            set_notice(profile_dir, "مُسحت التنزيلات المنتهية.");
            "DOWNLOAD_CLEAR_FINISHED".into()
        }
        ("downloads", a @ ("pause" | "resume" | "cancel")) => {
            // حالة السجل هنا؛ callback CEF الفعلي عند المضيف.
            let mut mgr = DownloadManager::parse_all(&read_file(profile_dir, "downloads.txt"));
            let idx: usize = get("idx").parse().unwrap_or(usize::MAX);
            let act = match a {
                "pause" => DownloadAction::Pause,
                "resume" => DownloadAction::Resume,
                _ => DownloadAction::Cancel,
            };
            let ok = mgr.apply(idx, act);
            write_file(profile_dir, "downloads.txt", &mgr.serialize_all());
            format!("DOWNLOAD_{} ok={ok}", a.to_uppercase())
        }
        ("bookmarks", "add") => {
            let mut store = BookmarkStore::parse(&read_file(profile_dir, "bookmarks.txt"));
            let ok = store.add(Bookmark {
                title: get("title"),
                url: get("url"),
                folder: get("folder"),
                added_unix: now_unix(),
            });
            write_file(profile_dir, "bookmarks.txt", &store.serialize());
            set_notice(
                profile_dir,
                if ok {
                    "أُضيفت الإشارة."
                } else {
                    "لم تُضف (رابط غير صالح أو مكرر)."
                },
            );
            "BOOKMARK_ADD".into()
        }
        ("bookmarks", "edit") => {
            let mut store = BookmarkStore::parse(&read_file(profile_dir, "bookmarks.txt"));
            let old_url = get("url");
            let new_url = get("newurl");
            let title = get("title");
            let mut ok = false;
            if (new_url.starts_with("http://") || new_url.starts_with("https://"))
                && !title.trim().is_empty()
                && !store
                    .items
                    .iter()
                    .any(|b| b.url == new_url && b.url != old_url)
            {
                if let Some(b) = store.items.iter_mut().find(|b| b.url == old_url) {
                    b.title = title;
                    b.url = new_url;
                    b.folder = get("folder");
                    ok = true;
                }
            }
            if ok {
                write_file(profile_dir, "bookmarks.txt", &store.serialize());
            }
            set_notice(
                profile_dir,
                if ok {
                    "حُفظ تحرير الإشارة."
                } else {
                    "لم يُحفظ التحرير (رابط غير صالح أو مكرر أو عنوان فارغ)."
                },
            );
            "BOOKMARK_EDIT".into()
        }
        ("bookmarks", "remove") => {
            let mut store = BookmarkStore::parse(&read_file(profile_dir, "bookmarks.txt"));
            store.remove(&get("url"));
            write_file(profile_dir, "bookmarks.txt", &store.serialize());
            set_notice(profile_dir, "حُذفت الإشارة.");
            "BOOKMARK_REMOVE".into()
        }
        ("bookmarks", "import") => {
            let path = get("file");
            let html = std::fs::read_to_string(&path).unwrap_or_default();
            let mut store = BookmarkStore::parse(&read_file(profile_dir, "bookmarks.txt"));
            let added = store.import_html(&html, "مستورد", now_unix());
            write_file(profile_dir, "bookmarks.txt", &store.serialize());
            set_notice(profile_dir, format!("استُوردت {added} إشارة."));
            format!("BOOKMARK_IMPORT added={added}")
        }
        ("bookmarks", "export") => {
            let store = BookmarkStore::parse(&read_file(profile_dir, "bookmarks.txt"));
            write_file(profile_dir, "bookmarks-export.html", &store.export_html());
            set_notice(
                profile_dir,
                "صُدّرت الإشارات إلى bookmarks-export.html في البروفايل.",
            );
            "BOOKMARK_EXPORT".into()
        }
        ("history", "delete") => {
            let mut store = crate::integration::load_history_retained(profile_dir);
            let n = store.delete_url(&get("url"));
            write_file(profile_dir, "history.txt", &store.serialize());
            set_notice(profile_dir, format!("حُذف {n} سجل."));
            "HISTORY_DELETE".into()
        }
        ("history", "delete-range") => {
            // S6-05: مدى غير صالح رفض صريح لا «كل الوقت».
            let Some(range) = ClearRange::from_key(&get("range")) else {
                set_notice(profile_dir, "رفض: مدى حذف غير صالح.");
                return "HISTORY_DELETE_RANGE_INVALID".into();
            };
            let mut store = crate::integration::load_history_retained(profile_dir);
            let n = store.delete_since(range.from_unix(now_unix()));
            write_file(profile_dir, "history.txt", &store.serialize());
            set_notice(profile_dir, format!("حُذف {n} سجل من السجل."));
            "HISTORY_DELETE_RANGE".into()
        }
        ("passwords", "create") => {
            if profile_dir.join("passwords.vault").exists() {
                set_notice(profile_dir, "خزنة موجودة: الإنشاء فوقها مرفوض حتى لا تضيع كلمات المرور. احذفها صراحة من مسح البيانات (كل الوقت + تأكيد) أولًا.");
                return "VAULT_CREATE_REJECTED_EXISTS".into();
            }
            let master = get("master");
            let vault = PasswordVault::default();
            match vault.seal(&master) {
                Ok(sealed) if write_file(profile_dir, "passwords.vault", &sealed) => {
                    vaults().lock().unwrap().insert(
                        dir_key(profile_dir),
                        VaultState {
                            vault,
                            master: master.clone().into_bytes(),
                            unlocked_at: now_unix(),
                        },
                    );
                    set_notice(profile_dir, "أُنشئت الخزنة مشفرة وفُتحت.");
                    "VAULT_CREATED".into()
                }
                _ => {
                    // ختم فاشل أو كتابة فاشلة: لا حالة مفتوحة
                    // ولا إعلان إنشاء لم يثبت على القرص.
                    set_notice(
                        profile_dir,
                        "تعذر إنشاء الخزنة (كلمة مرور فارغة أو تعذرت الكتابة؟).",
                    );
                    "VAULT_CREATE_FAILED".into()
                }
            }
        }
        ("passwords", "unlock") => {
            // قراءة بلا اتباع رابط مزروع، وترحيل V1→V2
            // فور الفتح الناجح (REVSEC-03/06).
            let sealed = read_sealed(profile_dir, "passwords.vault").unwrap_or_default();
            match PasswordVault::unseal(&get("master"), &sealed) {
                Ok(vault) => {
                    let upgraded =
                        reseal_if_needed(profile_dir, "passwords.vault", &sealed, || {
                            vault.seal(&get("master")).ok()
                        });
                    let n = vault.entries.len();
                    vaults().lock().unwrap().insert(
                        dir_key(profile_dir),
                        VaultState {
                            vault,
                            master: get("master").into_bytes(),
                            unlocked_at: now_unix(),
                        },
                    );
                    if upgraded {
                        set_notice(profile_dir, format!("فُتحت الخزنة: {n} إدخال."));
                        "VAULT_UNLOCKED".into()
                    } else {
                        set_notice(
                            profile_dir,
                            format!("فُتحت الخزنة: {n} إدخال، لكن تعذرت إعادة ختم الصيغة القديمة؛ أعد المحاولة بعد إصلاح الكتابة."),
                        );
                        "VAULT_UNLOCKED_UPGRADE_FAILED".into()
                    }
                }
                Err(_) => {
                    set_notice(profile_dir, "كلمة مرور خاطئة أو خزنة تالفة — لم يُفتح شيء.");
                    "VAULT_UNLOCK_FAILED".into()
                }
            }
        }
        ("passwords", "lock") => {
            lock_vault_now(profile_dir);
            set_notice(profile_dir, "قُفلت الخزنة.");
            "VAULT_LOCKED".into()
        }
        ("passwords", "add") => {
            let mut guard = vaults().lock().unwrap();
            match guard.get_mut(&dir_key(profile_dir)) {
                Some(st) => {
                    st.unlocked_at = now_unix();
                    // بوابة الملء/الحفظ من جسر passwords-core
                    // (REV4-02): pref الملء افتراضيه true
                    // وpref الخاصة false؛ والخاصة مرفوضة
                    // أصلًا قبل هذا الفعل، فالبوابة لا تُضعف
                    // العزل الحالي بل تضيف إطفاء الملء.
                    if !autofill_allowed(
                        profile_bool_pref(profile_dir, PASSWORD_FILL_ENABLED_PREF, true),
                        params.get("private").map(|v| v == "1").unwrap_or(false),
                        profile_bool_pref(profile_dir, AUTOFILL_PRIVATE_WINDOWS_PREF, false),
                    ) {
                        set_notice(profile_dir, "رفض: ملء مدير كلمات المرور مطفأ في الإعدادات.");
                        return "VAULT_ENTRY_REJECTED_AUTOFILL_DISABLED".into();
                    }
                    // أصل غير صالح يُرفض بدل حفظ إدخال ميت
                    // لا يطابق الملء أبدًا (REV4-13).
                    let Some(origin) = origin_of(&get("origin")) else {
                        set_notice(
                            profile_dir,
                            "رفض: اكتب أصل الموقع كاملًا مثل https://example.com.",
                        );
                        return "VAULT_ENTRY_REJECTED_BAD_ORIGIN".into();
                    };
                    st.vault.save(PasswordEntry {
                        origin,
                        username: get("username"),
                        password: get("password"),
                        created_unix: now_unix(),
                    });
                    match st.vault.seal(std::str::from_utf8(&st.master).unwrap_or("")) {
                        Ok(sealed) if write_file(profile_dir, "passwords.vault", &sealed) => {
                            set_notice(profile_dir, "حُفظ الإدخال مشفرًا.");
                            "VAULT_ENTRY_SAVED".into()
                        }
                        _ => {
                            set_notice(profile_dir, "تعذر حفظ الإدخال على القرص.");
                            "VAULT_SAVE_FAILED".into()
                        }
                    }
                }
                None => "VAULT_LOCKED_ADD_REJECTED".into(),
            }
        }
        ("passwords", "remove") => {
            let mut guard = vaults().lock().unwrap();
            if let Some(st) = guard.get_mut(&dir_key(profile_dir)) {
                st.unlocked_at = now_unix();
                st.vault.remove(&get("origin"), &get("username"));
                let persisted = st
                    .vault
                    .seal(std::str::from_utf8(&st.master).unwrap_or(""))
                    .map(|sealed| write_file(profile_dir, "passwords.vault", &sealed))
                    .unwrap_or(false);
                if persisted {
                    set_notice(profile_dir, "حُذف الإدخال.");
                    return "VAULT_ENTRY_REMOVED".into();
                }
                set_notice(profile_dir, "تعذر حفظ حذف الإدخال على القرص.");
                return "VAULT_SAVE_FAILED".into();
            }
            "VAULT_ENTRY_REMOVED".into()
        }
        ("permissions", "set") => {
            let mut store = PermissionStore::parse(&read_file(profile_dir, "permissions.txt"));
            if let Some(perm) = SitePermission::from_key(&get("perm")) {
                let decision = match get("decision").as_str() {
                    "allow" => PermissionDecision::Allow,
                    "block" => PermissionDecision::Block,
                    _ => PermissionDecision::Ask,
                };
                store.set(&get("origin"), perm, decision);
                write_file(profile_dir, "permissions.txt", &store.serialize());
            }
            set_notice(profile_dir, "حُفظ قرار الإذن.");
            "PERMISSION_SET".into()
        }
        ("clear-data", "clear") => {
            let Some(range) = ClearRange::from_key(&get("range")) else {
                set_notice(profile_dir, "رفض: مدى مسح غير صالح؛ لم يُمسح شيء.");
                return "CLEAR_DATA_INVALID_RANGE".into();
            };
            let plan = ClearPlan {
                history: params.contains_key("history"),
                downloads_list: params.contains_key("downloads"),
                cookies_and_site_data: params.contains_key("cookies"),
                cache: params.contains_key("cache"),
                passwords: params.contains_key("passwords"),
                site_permissions: params.contains_key("permissions"),
            };
            let mut done = Vec::new();
            if plan.history {
                let mut store = crate::integration::load_history_retained(profile_dir);
                let n = store.delete_since(range.from_unix(now_unix()));
                write_file(profile_dir, "history.txt", &store.serialize());
                done.push(format!("history={n}"));
            }
            // S45-05: مدى جزئي للسجل فقط. بقية الفئات
            // «كل الوقت» فقط، والخزنة بتأكيد مدمر منفصل.
            let all_time = range == ClearRange::AllTime;
            if plan.downloads_list {
                if all_time {
                    write_file(profile_dir, "downloads.txt", "");
                    done.push("downloads".into());
                } else {
                    done.push("downloads-skipped-partial-range".into());
                }
            }
            if plan.site_permissions {
                if all_time {
                    write_file(profile_dir, "permissions.txt", "");
                    done.push("permissions".into());
                } else {
                    done.push("permissions-skipped-partial-range".into());
                }
            }
            if plan.passwords {
                if all_time && get("confirm_vault") == "1" {
                    let _ = std::fs::remove_file(profile_dir.join("passwords.vault"));
                    lock_vault_now(profile_dir);
                    done.push("passwords-vault-deleted".into());
                } else {
                    done.push("passwords-vault-kept-needs-all-time-and-confirm".into());
                }
            }
            if plan.cookies_and_site_data {
                done.push(
                    if all_time {
                        "cookies-host"
                    } else {
                        "cookies-skipped-partial-range"
                    }
                    .into(),
                );
            }
            if plan.cache {
                done.push(
                    if all_time {
                        "cache-host"
                    } else {
                        "cache-skipped-partial-range"
                    }
                    .into(),
                );
            }
            set_notice(profile_dir, format!("مُسح: {}", done.join("، ")));
            format!("CLEAR_DATA range={} {}", range.key(), done.join(","))
        }
        ("extensions", "install") => {
            let path = get("path");
            let manifest = Path::new(&path).join("manifest.json");
            match std::fs::read_to_string(&manifest)
                .map_err(|e| e.to_string())
                .and_then(|t| parse_manifest(&t, &path).map_err(|e| format!("{e:?}")))
            {
                Ok(ext) => {
                    if get("confirm") != "1" {
                        let sensitive = sensitive_permissions(&ext);
                        set_notice(profile_dir, format!(
                            "لم تُثبّت {} بعد. أذوناتها: {} — حساسة: {}. علّم مربع الموافقة بعد المراجعة ثم ثبّت.",
                            ext.name,
                            ext.permissions.join(", "),
                            sensitive.join(", ")
                        ));
                        return "EXTENSION_NEEDS_CONSENT".into();
                    }
                    let mut reg = load_extensions(profile_dir);
                    // رفض مكوّن مدمج يُعلن رفضًا صريحًا
                    // (LINK-07): لا كتابة ملف ولا «ثُبّتت».
                    match install_extension(&mut reg, ext) {
                        Ok(name) => {
                            if write_file(profile_dir, "extensions.txt", &reg.serialize()) {
                                set_notice(profile_dir, format!("ثُبّتت الإضافة unpacked: {name}"));
                                "EXTENSION_INSTALLED".into()
                            } else {
                                set_notice(profile_dir, "تعذرت كتابة سجل الإضافات.");
                                "EXTENSION_INSTALL_FAILED".into()
                            }
                        }
                        Err(ExtensionError::BuiltinComponent) => {
                            set_notice(
                                profile_dir,
                                "رفض: هذا مكوّن مدمج في المتصفح، لا يُثبّت كإضافة مستخدم.",
                            );
                            "EXTENSION_INSTALL_FAILED".into()
                        }
                        Err(e) => {
                            set_notice(profile_dir, format!("تعذر التثبيت: {e:?}"));
                            "EXTENSION_INSTALL_FAILED".into()
                        }
                    }
                }
                Err(e) => {
                    set_notice(profile_dir, format!("تعذر التثبيت: {e}"));
                    "EXTENSION_INSTALL_FAILED".into()
                }
            }
        }
        ("extensions", a @ ("enable" | "disable" | "remove")) => {
            let mut reg = load_extensions(profile_dir);
            let id = get("id");
            match a {
                "enable" => {
                    reg.set_enabled(&id, true);
                }
                "disable" => {
                    reg.set_enabled(&id, false);
                }
                _ => {
                    reg.remove(&id);
                }
            }
            write_file(profile_dir, "extensions.txt", &reg.serialize());
            set_notice(profile_dir, "حُدّثت الإضافة.");
            format!("EXTENSION_{}", a.to_uppercase())
        }
        ("wallet", "create") if profile_dir.join("wallet.vault").exists() => {
            set_notice(
                profile_dir,
                "محفظة موجودة: الإنشاء فوقها مرفوض حتى لا يضيع المفتاح.",
            );
            "WALLET_CREATE_REJECTED_EXISTS".into()
        }
        ("wallet", "create") => match EvmWallet::create() {
            Ok(wallet) => match wallet.seal(&get("password")) {
                Ok(sealed) if write_file(profile_dir, "wallet.vault", &sealed) => {
                    set_notice(
                        profile_dir,
                        format!("أُنشئ حساب: {}", wallet.address().unwrap_or_default()),
                    );
                    wallets().lock().unwrap().insert(
                        dir_key(profile_dir),
                        WalletState {
                            wallet,
                            last_signature: String::new(),
                            unlocked_at: now_unix(),
                        },
                    );
                    "WALLET_CREATED".into()
                }
                _ => "WALLET_CREATE_FAILED".into(),
            },
            Err(_) => "WALLET_CREATE_FAILED".into(),
        },
        ("wallet", "import") if profile_dir.join("wallet.vault").exists() => {
            set_notice(
                profile_dir,
                "محفظة موجودة: الاستيراد فوقها مرفوض حتى لا يضيع المفتاح.",
            );
            "WALLET_IMPORT_REJECTED_EXISTS".into()
        }
        ("wallet", "import") => match EvmWallet::import_hex(&get("key")) {
            Ok(wallet) => match wallet.seal(&get("password")) {
                Ok(sealed) if write_file(profile_dir, "wallet.vault", &sealed) => {
                    set_notice(
                        profile_dir,
                        format!("استُورد حساب: {}", wallet.address().unwrap_or_default()),
                    );
                    wallets().lock().unwrap().insert(
                        dir_key(profile_dir),
                        WalletState {
                            wallet,
                            last_signature: String::new(),
                            unlocked_at: now_unix(),
                        },
                    );
                    "WALLET_IMPORTED".into()
                }
                _ => "WALLET_IMPORT_FAILED".into(),
            },
            Err(_) => {
                set_notice(profile_dir, "مفتاح غير صالح.");
                "WALLET_IMPORT_FAILED".into()
            }
        },
        ("wallet", "unlock") => {
            let sealed = read_sealed(profile_dir, "wallet.vault").unwrap_or_default();
            match EvmWallet::unseal(&get("password"), &sealed) {
                Ok(wallet) => {
                    let upgraded = reseal_if_needed(profile_dir, "wallet.vault", &sealed, || {
                        wallet.seal(&get("password")).ok()
                    });
                    if !upgraded {
                        set_notice(
                            profile_dir,
                            "فُتحت المحفظة، لكن تعذرت إعادة ختم الصيغة القديمة؛ أعد المحاولة بعد إصلاح الكتابة.",
                        );
                        wallets().lock().unwrap().insert(
                            dir_key(profile_dir),
                            WalletState {
                                wallet,
                                last_signature: String::new(),
                                unlocked_at: now_unix(),
                            },
                        );
                        return "WALLET_UNLOCKED_UPGRADE_FAILED".into();
                    }
                    set_notice(
                        profile_dir,
                        format!("فُتحت المحفظة: {}", wallet.address().unwrap_or_default()),
                    );
                    wallets().lock().unwrap().insert(
                        dir_key(profile_dir),
                        WalletState {
                            wallet,
                            last_signature: String::new(),
                            unlocked_at: now_unix(),
                        },
                    );
                    "WALLET_UNLOCKED".into()
                }
                Err(_) => {
                    set_notice(profile_dir, "كلمة مرور خاطئة — لم تُفتح المحفظة.");
                    "WALLET_UNLOCK_FAILED".into()
                }
            }
        }
        ("wallet", "rpc-save") => {
            let chain_id: u64 = get("chain_id").trim().parse().unwrap_or(0);
            if crate::wallet_signing::save_rpc_config(
                profile_dir,
                chain_id,
                get("rpc_url").trim(),
                get("activate") == "1",
            ) {
                set_notice(profile_dir, "حُفظت نقطة RPC الخاصة بك.");
                "WALLET_RPC_SAVED".into()
            } else {
                set_notice(
                    profile_dir,
                    "رفض: نقطة RPC غير صالحة (https أو http loopback فقط).",
                );
                "WALLET_RPC_REJECTED".into()
            }
        }
        ("wallet", "chain-switch") => {
            let chain_id: u64 = get("chain_id").trim().parse().unwrap_or(0);
            if crate::wallet_signing::set_selected_chain(profile_dir, chain_id) {
                set_notice(profile_dir, format!("بُدّلت السلسلة إلى {chain_id}."));
                "WALLET_CHAIN_SWITCHED".into()
            } else {
                set_notice(profile_dir, "رفض: سلسلة بلا نقطة RPC مضبوطة منك.");
                "WALLET_CHAIN_SWITCH_REJECTED".into()
            }
        }
        ("wallet", "lock") => {
            lock_wallet_now(profile_dir);
            set_notice(profile_dir, "قُفلت المحفظة ومُسح المفتاح من الذاكرة.");
            "WALLET_LOCKED".into()
        }
        ("wallet", "sign-message") => {
            let mut guard = wallets().lock().unwrap();
            match guard.get_mut(&dir_key(profile_dir)) {
                Some(st) => {
                    let sealed = read_sealed(profile_dir, "wallet.vault").unwrap_or_default();
                    let password_ok = EvmWallet::unseal(&get("password"), &sealed)
                        .map(|w| matches!((w.address(), st.wallet.address()), (Ok(a), Ok(b)) if a == b))
                        .unwrap_or(false);
                    if !password_ok {
                        set_notice(profile_dir, "رفض: كلمة مرور المحفظة مطلوبة للتوقيع.");
                        return "WALLET_SIGN_REJECTED_NO_PASSWORD".into();
                    }
                    st.unlocked_at = now_unix();
                    let confirmed = get("confirm") == "1";
                    match st.wallet.sign_message(&get("message"), confirmed) {
                        Ok(sig) => {
                            st.last_signature = sig;
                            set_notice(profile_dir, "وُقّعت الرسالة بعد تأكيدك الصريح.");
                            "WALLET_SIGNED_MESSAGE".into()
                        }
                        Err(_) => {
                            set_notice(
                                profile_dir,
                                "رفض: التوقيع يحتاج تأكيدًا صريحًا (علّم مربع التأكيد).",
                            );
                            "WALLET_SIGN_REJECTED_NO_CONFIRM".into()
                        }
                    }
                }
                None => "WALLET_LOCKED_SIGN_REJECTED".into(),
            }
        }
        _ => "UNKNOWN_ACTION".into(),
    }
}

/// قرار إذن لمضيف CEF: 0 اسأل، 1 سماح، 2 حظر.
/// مفوّض لجسر permissions (C6-INT-WALLET): بتات CEF
/// مجهولة حظر فورًا (S45-08)، وصيغة `permissions.txt`
/// والقرارات كما هي تمامًا.
pub fn permission_decide(profile_dir: &Path, origin: &str, cef_bits: u32) -> i32 {
    onyx_rust_permissions::shell_bridge::decide_from_tsv(
        &read_file(profile_dir, "permissions.txt"),
        origin,
        cef_bits,
    )
}

/// JS إضافات مفعلة مطابقة لرابط (content scripts فقط).
pub fn extension_scripts_js(profile_dir: &Path, url: &str) -> String {
    extension_scripts_js_frame(profile_dir, url, true)
}

pub fn extension_scripts_js_frame(profile_dir: &Path, url: &str, is_main_frame: bool) -> String {
    let reg = load_extensions(profile_dir);
    let mut out = String::new();
    for (ext_path, js_file, run_at) in reg.scripts_for_frame(url, is_main_frame) {
        // حدود مجلد صارمة: نسبي فقط، وبعد canonicalize
        // داخل مجلد الإضافة فعليًا (روابط رمزية كذلك).
        let rel = Path::new(&js_file);
        if rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            continue;
        }
        let Ok(base) = std::fs::canonicalize(&ext_path) else {
            continue;
        };
        let Ok(path) = std::fs::canonicalize(base.join(rel)) else {
            continue;
        };
        if !path.starts_with(&base) {
            continue;
        }
        if let Ok(code) = std::fs::read_to_string(&path) {
            let body = if js_file.ends_with(".css") {
                format!(
                    "(()=>{{const s=document.createElement('style');\
                     s.textContent={};document.documentElement.appendChild(s);}})();",
                    serde_json::to_string(&code).unwrap_or_else(|_| "\"\"".into())
                )
            } else if run_at == "document_start" {
                code
            } else {
                // document_end/idle: بعد DOMContentLoaded.
                format!(
                    "if(document.readyState==='loading'){{\
                     document.addEventListener('DOMContentLoaded',()=>{{{code}}});\
                     }}else{{{code}}}"
                )
            };
            out.push_str(&format!(
                "\n/* onyx extension content script: {} */\n{}\n",
                js_file, body
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    // حالة فتح خزنة/محفظة عالمية: اختباراتها متسلسلة.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn passwords_locked_mirrors_approved_image_own_identity() {
        let html = render_passwords_locked_html(true, "");
        // هوية ONYX RUST وحدها + أيقونة تبويبنا المضمَّنة.
        assert!(html.contains("ONYX") && html.contains("RUST"));
        for foreign in ["Chrome", "Brave", "Google", "chrome://"] {
            assert!(!html.contains(foreign), "{foreign}");
        }
        assert!(html.contains("data:image/png;base64,iVBOR"));
        // خلفية جبل فوتوغرافية مولَّدة مضمَّنة (TEAM19)،
        // لا سكربت ولا صورة/رابط خارجي.
        assert!(html.contains("class=\"bg\""));
        assert!(html.contains("data:image/jpeg;base64,/9j/"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("http://") && !html.contains("https://"));
        // عناصر الصورة وقياساتها.
        for label in [
            "كلمات المرور",
            "فتح الخزنة",
            "كلمة المرور الرئيسية",
            "310 ألف دورة PBKDF2",
            "ChaCha20-Poly1305",
            "خلفية تالية",
            "إحصاء الحجب",
            "الاختصارات",
            "الساعة",
            "تخصيص",
            "مكالمات",
            "Talk",
        ] {
            assert!(html.contains(label), "{label}");
        }
        assert!(html.contains("min(558px, 100%)"));
        assert!(html.contains("font-size: 42px"));
        // الوظيفة كما كانت: POST وحقلا action/master.
        assert!(html.contains("action=\"onyx://passwords\" method=post"));
        assert!(html.contains("name=action value=unlock"));
        assert!(html.contains("type=password name=master"));
        // بلا خزنة: إنشاء، والإشعار يهرب ويظهر.
        let create = render_passwords_locked_html(false, "<b>خطأ</b>");
        assert!(create.contains("value=create"));
        assert!(create.contains("إنشاء خزنة بكلمة مرور رئيسية"));
        assert!(create.contains("&lt;b&gt;") && !create.contains("<b>خطأ</b>"));
    }

    #[test]
    fn downloads_mirrors_approved_image_own_identity() {
        let dir = temp_dir("downloads-mirror");
        // بذرة الصورة نفسها: خطر منقطع + مكتمل. النسبة
        // محسوبة: 100M/400M = 25% لا 40% المرسومة.
        std::fs::write(
            dir.join("downloads.txt"),
            "1\t0\thttps://example.com/report.pdf\treport.pdf\t204800\t204800\tcomplete\n\
             2\t0\thttps://example.com/big.iso\tbig.iso\t100000000\t400000000\tinterrupted",
        )
        .unwrap();
        let html = render_page("downloads", &dir, "");
        assert!(html.contains("ONYX") && html.contains("RUST"));
        for foreign in ["Chrome", "Brave", "Google", "chrome://"] {
            assert!(!html.contains(foreign), "{foreign}");
        }
        assert!(html.contains("data:image/png;base64,iVBOR"));
        assert!(!html.contains("<script") && !html.contains("<img"));
        for label in [
            "التنزيلات",
            "بحث في التنزيلات",
            "مسح المنتهية",
            "big.iso",
            "نوع ملف خطر — تحقق قبل الفتح",
            "متوقف/منقطع",
            "25%",
            "dir=ltr>100000000 / 400000000</span> بايت",
            "تأكيد تنزيل النوع الخطر",
            "report.pdf",
            "مكتمل",
            "100%",
            "dir=ltr>204800 / 204800</span> بايت",
            "فتح",
            "إظهار في المجلد",
            "إزالة",
            "إلغاء",
        ] {
            assert!(html.contains(label), "{label}");
        }
        // قياسات الصورة ووظيفة الأفعال كما كانت.
        assert!(html.contains("padding: 0 34px"));
        assert!(html.contains("width: 258px"));
        assert!(html.contains("min-height: 78px"));
        assert!(html.contains("width:25%"));
        assert!(html.contains("action=confirm-dangerous&idx=1&id=2&confirm=1"));
        assert!(html.contains("action=open&idx=0&id=1"));
        assert!(html.contains("action=clear-finished&amp;confirm=1"));
        // بحث يصفّي، وفارغ يقولها صراحة.
        assert!(render_page("downloads", &dir, "q=report").contains("report.pdf"));
        assert!(!render_page("downloads", &dir, "q=report").contains("big.iso"));
        assert!(render_page("downloads", &dir, "q=zzz").contains("لا تنزيلات مطابقة."));
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("onyx-stage45-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn vault_flow_no_plaintext_on_disk() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = temp_dir("vault");
        let log = handle_action_body("passwords", &dir, "action=create&master=master-pass-1");
        assert_eq!(log, "VAULT_CREATED");
        let log = handle_action_body(
            "passwords",
            &dir,
            "action=add&origin=https%3A%2F%2Fexample.com&username=u1&password=S3cretSite",
        );
        assert_eq!(log, "VAULT_ENTRY_SAVED");
        let on_disk = read_file(&dir, "passwords.vault");
        assert!(!on_disk.contains("S3cretSite"));
        assert!(!on_disk.contains("master-pass-1"));
        assert!(!log.contains("S3cretSite"));
        let html = render_page("passwords", &dir, "");
        assert!(html.contains("example.com"));
        assert!(!html.contains("S3cretSite"));
        handle_action("passwords", &dir, "action=lock");
        let log = handle_action_body("passwords", &dir, "action=unlock&master=wrong");
        assert_eq!(log, "VAULT_UNLOCK_FAILED");
        let log = handle_action_body("passwords", &dir, "action=unlock&master=master-pass-1");
        assert_eq!(log, "VAULT_UNLOCKED");
        handle_action("passwords", &dir, "action=lock");
    }

    #[test]
    fn vault_wallet_state_isolated_per_profile() {
        // S6-01: فتح A لا يظهر في B في العملية نفسها.
        let _guard = TEST_LOCK.lock().unwrap();
        let a = temp_dir("vault-a");
        let b = temp_dir("vault-b");
        assert_eq!(
            handle_action_body("passwords", &a, "action=create&master=master-a-pass"),
            "VAULT_CREATED"
        );
        handle_action_body(
            "passwords",
            &a,
            "action=add&origin=https%3A%2F%2Fa.example&username=ua&password=<redacted>",
        );
        let html_b = render_page("passwords", &b, "show=https%3A%2F%2Fa.example%7Cua");
        assert!(!html_b.contains("a.example"), "vault A leaked to B");
        assert!(!html_b.contains("SecretA"));
        // إضافة من B المقفلة مرفوضة ولا تختم خزنة A في B
        assert_eq!(
            handle_action_body(
                "passwords",
                &b,
                "action=add&origin=https%3A%2F%2Fb.example&username=ub&password=x"
            ),
            "VAULT_LOCKED_ADD_REJECTED"
        );
        assert!(!b.join("passwords.vault").exists());
        // محفظة A لا تظهر في B
        handle_action_body(
            "wallet",
            &a,
            "action=import&key=0000000000000000000000000000000000000000000000000000000000000001&password=<redacted>",
        );
        let wallet_b = render_page("wallet", &b, "");
        assert!(!wallet_b.contains("0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf"));
        handle_action("passwords", &a, "action=lock");
        handle_action("wallet", &a, "action=lock");
    }

    #[test]
    fn invalid_clear_range_rejected() {
        // S6-05
        let dir = temp_dir("range");
        write_file(&dir, "passwords.vault", "sealed");
        write_file(
            &dir,
            "history.txt",
            &format!("{}\thttps://old.example\tOld", now_unix() - 30 * 86400),
        );
        let log = handle_action(
            "clear-data",
            &dir,
            "action=clear&range=hourr&history=on&passwords=on&confirm=1&confirm_vault=1",
        );
        assert_eq!(log, "CLEAR_DATA_INVALID_RANGE");
        assert!(dir.join("passwords.vault").exists());
        assert!(read_file(&dir, "history.txt").contains("old.example"));
        assert_eq!(
            handle_action("history", &dir, "action=delete-range&range=hourr&confirm=1"),
            "HISTORY_DELETE_RANGE_INVALID"
        );
    }

    #[test]
    fn bookmarks_history_permissions_clear_flow() {
        let dir = temp_dir("data");
        handle_action(
            "bookmarks",
            &dir,
            "action=add&title=Example&url=https%3A%2F%2Fexample.com&folder=read",
        );
        // TEAM18 مرآة الصورة: شعار/عنوان/إشعار أخضر/
        // بحث/بطاقة/شارة مجلد/حذف ذهبي/تخصيص، وهوية
        // ONYX RUST وحدها بلا اسم متصفح آخر.
        let html = render_page("bookmarks", &dir, "q=exam");
        assert!(html.contains("Example") && html.contains("read"));
        assert!(html.contains("ONYX") && html.contains("RUST"));
        assert!(html.contains("الإشارات المرجعية"));
        assert!(html.contains("أُضيفت الإشارة."));
        assert!(html.contains("بحث في الإشارات"));
        assert!(html.contains("تصدير HTML إلى مجلد البروفايل"));
        assert!(html.contains("class=chip") && html.contains("حذف"));
        assert!(html.contains("onyx://customize"));
        assert!(!html.contains("Chrome") && !html.contains("Brave"));
        handle_action(
            "permissions",
            &dir,
            "action=set&origin=https%3A%2F%2Fmeet.example&perm=camera&decision=allow",
        );
        assert_eq!(
            permission_decide(
                &dir,
                "https://meet.example",
                SitePermission::Camera.cef_bit()
            ),
            1
        );
        assert_eq!(
            permission_decide(
                &dir,
                "https://other.example",
                SitePermission::Camera.cef_bit()
            ),
            0
        );
        // C6-INT-WALLET: بتات CEF مجهولة حظر عبر جسر
        // permissions، وطلب فارغ سؤال لا سماح.
        assert_eq!(permission_decide(&dir, "https://meet.example", 1 << 0), 2);
        assert_eq!(permission_decide(&dir, "https://meet.example", 0), 0);
        write_file(
            &dir,
            "history.txt",
            &format!("{}\thttps://a.example\tA", now_unix()),
        );
        let log = handle_action(
            "clear-data",
            &dir,
            "action=clear&range=all&history=on&confirm=1",
        );
        assert!(log.contains("history=1"));
        assert!(read_file(&dir, "history.txt").is_empty());
    }

    #[test]
    fn extension_install_and_scripts() {
        let dir = temp_dir("ext-profile");
        let ext_dir = temp_dir("ext-src");
        std::fs::write(
            ext_dir.join("manifest.json"),
            r#"{"manifest_version":3,"name":"T","version":"1",
                "content_scripts":[{"matches":["*://*.example.com/*"],"js":["c.js"]}]}"#,
        )
        .unwrap();
        std::fs::write(ext_dir.join("c.js"), "window.__ext_test=1;").unwrap();
        let log = handle_action(
            "extensions",
            &dir,
            &format!(
                "action=install&confirm=1&path={}",
                url_encode(&ext_dir.to_string_lossy())
            ),
        );
        assert_eq!(log, "EXTENSION_INSTALLED");
        assert!(extension_scripts_js(&dir, "https://www.example.com/").contains("__ext_test"));
        assert!(extension_scripts_js(&dir, "https://other.org/").is_empty());
    }

    #[test]
    fn extensions_page_brave_proportions_honest_actions() {
        let dir = temp_dir("ext-page");
        // فارغة: حالة فارغة صريحة وشريط مطور بالتثبيت
        // المحلي وحده، بلا متجر/حزم/تحديث وهمي.
        let html = render_page("extensions", &dir, "");
        for needle in [
            "class=\"toolbar\"",
            "بحث في الإضافات المثبتة",
            "المثبتة: 0",
            "وضع المطور",
            "تحميل إضافة غير مضغوطة",
            "لا إضافات مثبتة",
            "لا متجر إضافات مربوط هنا",
            "minmax(min(340px, 100%), 400px)",
            "max-width: 1720px",
            "@media (max-width: 480px)",
            "@media (min-width: 1600px)",
            "display-mode: fullscreen",
        ] {
            assert!(html.contains(needle), "missing {needle}");
        }
        for fake in [
            "Chrome",
            "Brave",
            "حزم الإضافة",
            "تحديث الإضافات",
            "متجر الويب",
        ] {
            assert!(!html.contains(fake), "fake surface {fake}");
        }
        // مثبتة حقيقية: بطاقة ببيانات manifest ومفتاح
        // تعطيل وإزالة بنفس أفعال السجل القائمة.
        let ext_dir = temp_dir("ext-page-src");
        std::fs::write(
            ext_dir.join("manifest.json"),
            r#"{"manifest_version":3,"name":"Blocker X","version":"2.1",
                "description":"blocks things","permissions":["tabs","storage"],
                "background":{"service_worker":"bg.js"},
                "content_scripts":[{"matches":["*://*.example.com/*"],"js":["c.js"]}]}"#,
        )
        .unwrap();
        std::fs::write(ext_dir.join("c.js"), "1;").unwrap();
        assert_eq!(
            handle_action(
                "extensions",
                &dir,
                &format!(
                    "action=install&confirm=1&path={}",
                    url_encode(&ext_dir.to_string_lossy())
                ),
            ),
            "EXTENSION_INSTALLED"
        );
        let html = render_page("extensions", &dir, "");
        for needle in [
            "Blocker X",
            "الإصدار 2.1 · MV3",
            "blocks things",
            "أذونات حساسة: tabs",
            "content scripts فقط",
            "المثبتة: 1",
            "class=\"switch on\"",
            "aria-checked=true",
            "action=disable",
            "action=remove",
            "confirm=1",
        ] {
            assert!(html.contains(needle), "missing {needle}");
        }
        // بحث حقيقي في المثبتة: مطابق يظهر، وغير مطابق
        // حالة لا نتائج مع رابط عرض الكل.
        assert!(render_page("extensions", &dir, "q=blocker").contains("Blocker X"));
        let none = render_page("extensions", &dir, "q=zzz-no-match");
        assert!(none.contains("لا نتائج مطابقة") && !none.contains("Blocker X"));
        // تعطيل من مفتاح البطاقة ينعكس خافتًا وبمفتاح
        // تفعيل، لا حالة معروضة مخالفة للسجل.
        let id = load_extensions(&dir).items[0].id.clone();
        handle_action("extensions", &dir, &format!("action=disable&id={id}"));
        let html = render_page("extensions", &dir, "");
        assert!(html.contains("card off") && html.contains("معطّلة"));
        assert!(html.contains("aria-checked=false") && html.contains("action=enable"));
    }

    #[test]
    fn wallet_locked_mirrors_approved_image_own_identity() {
        // TEAM18: حالة القفل نسخة أخوها من الصورة
        // المعتمدة وبهوية ONYX RUST وحدها.
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = temp_dir("wallet-mirror");
        write_file(&dir, "wallet.vault", "sealed-placeholder");
        let html = render_page("wallet", &dir, "");
        for needle in [
            "ONYX",
            "RUST",
            "class=\"bg\"",
            "wallet-card",
            "المحفظة",
            "محفظة أساسية للتجربة: لا أموال حقيقية",
            "placeholder=\"كلمة مرور المحفظة\"",
            "<button>فتح</button>",
            "إعلان/متعقّب محجوب",
            "مكالمات",
            "onyx://settings",
            "data:image/png;base64,",
            "method=post",
        ] {
            assert!(html.contains(needle), "missing {needle}");
        }
        for foreign in ["Chrome", "Brave", "Google", "chrome://"] {
            assert!(!html.contains(foreign), "foreign identity {foreign}");
        }
        // بلا محفظة: نفس البطاقة ونموذجا إنشاء/استيراد.
        let empty = temp_dir("wallet-mirror-empty");
        let html = render_page("wallet", &empty, "");
        assert!(html.contains("إنشاء حساب EVM") && html.contains("استيراد"));
        assert!(html.contains("wallet-card"));
    }

    #[test]
    fn wallet_flow_sign_requires_confirm() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = temp_dir("wallet");
        let log = handle_action_body(
            "wallet",
            &dir,
            "action=import&key=0000000000000000000000000000000000000000000000000000000000000001&password=testpass123",
        );
        assert_eq!(log, "WALLET_IMPORTED");
        assert!(!read_file(&dir, "wallet.vault").contains("0000000001"));
        let html = render_page("wallet", &dir, "balance_hex=0xde0b6b3a7640000");
        assert!(html.contains("0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf"));
        // رصيد من query لا يعرض (S45-07).
        assert!(!html.contains("1 ETH"));
        let log = handle_action_body(
            "wallet",
            &dir,
            "action=sign-message&message=hello&password=testpass123",
        );
        assert_eq!(log, "WALLET_SIGN_REJECTED_NO_CONFIRM");
        let log = handle_action_body(
            "wallet",
            &dir,
            "action=sign-message&message=hello&confirm=1&password=testpass123",
        );
        assert_eq!(log, "WALLET_SIGNED_MESSAGE");
        handle_action("wallet", &dir, "action=lock");
    }

    #[test]
    fn overwrite_and_clear_partial_range_guards() {
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = temp_dir("guards");
        assert_eq!(
            handle_action_body("passwords", &dir, "action=create&master=master-pass-1"),
            "VAULT_CREATED"
        );
        handle_action("passwords", &dir, "action=lock");
        assert_eq!(
            handle_action_body("passwords", &dir, "action=create&master=other-pass-1"),
            "VAULT_CREATE_REJECTED_EXISTS"
        );
        // مسح ساعة لا يحذف الخزنة ولو اختيرت (S45-05).
        let log = handle_action(
            "clear-data",
            &dir,
            "action=clear&range=hour&passwords=on&confirm=1&confirm_vault=1",
        );
        assert!(log.contains("passwords-vault-kept"));
        assert!(dir.join("passwords.vault").exists());
        // كل الوقت بلا تأكيد خزنة يبقيها أيضًا.
        let log = handle_action(
            "clear-data",
            &dir,
            "action=clear&range=all&passwords=on&confirm=1",
        );
        assert!(log.contains("passwords-vault-kept"));
        assert!(dir.join("passwords.vault").exists());
        // مدمر بلا confirm مرفوض.
        assert_eq!(
            handle_action("clear-data", &dir, "action=clear&range=all"),
            "DESTRUCTIVE_REJECTED_NO_CONFIRM"
        );
        // محفظة: استيراد فوق موجود مرفوض.
        assert_eq!(
            handle_action_body(
                "wallet",
                &dir,
                "action=import&key=0000000000000000000000000000000000000000000000000000000000000001&password=<redacted>"
            ),
            "WALLET_IMPORTED"
        );
        handle_action("wallet", &dir, "action=lock");
        assert_eq!(
            handle_action_body(
                "wallet",
                &dir,
                "action=import&key=0000000000000000000000000000000000000000000000000000000000000002&password=<redacted>"
            ),
            "WALLET_IMPORT_REJECTED_EXISTS"
        );
        // توقيع بلا كلمة مرور مرفوض ولو مؤكدًا.
        handle_action_body("wallet", &dir, "action=unlock&password=<redacted>");
        assert_eq!(
            handle_action_body("wallet", &dir, "action=sign-message&message=hi&confirm=1"),
            "WALLET_SIGN_REJECTED_NO_PASSWORD"
        );
        handle_action("wallet", &dir, "action=lock");
    }

    #[test]
    fn vault_add_gate_and_bad_origin_rejected() {
        // C6-INT-WALLET/REV4-02/13: أصل ميت مرفوض،
        // وpref إطفاء الملء في profile.txt يوقف الحفظ،
        // وبلا pref (افتراضي true) الحفظ يعمل كما كان.
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = temp_dir("vault-gate");
        assert_eq!(
            handle_action_body("passwords", &dir, "action=create&master=master-pass-1"),
            "VAULT_CREATED"
        );
        assert_eq!(
            handle_action_body(
                "passwords",
                &dir,
                "action=add&origin=example.com&username=u&password=<redacted>"
            ),
            "VAULT_ENTRY_REJECTED_BAD_ORIGIN"
        );
        write_file(
            &dir,
            "profile.txt",
            "brave.password_manager.fill_enabled=false\n",
        );
        assert_eq!(
            handle_action_body(
                "passwords",
                &dir,
                "action=add&origin=https%3A%2F%2Fexample.com&username=u&password=<redacted>"
            ),
            "VAULT_ENTRY_REJECTED_AUTOFILL_DISABLED"
        );
        write_file(&dir, "profile.txt", "");
        assert_eq!(
            handle_action_body(
                "passwords",
                &dir,
                "action=add&origin=https%3A%2F%2FEXAMPLE.com%3A443%2Flogin&username=u&password=<redacted>"
            ),
            "VAULT_ENTRY_SAVED"
        );
        let html = render_page("passwords", &dir, "");
        assert!(html.contains("https://example.com"));
        handle_action("passwords", &dir, "action=lock");
    }

    #[test]
    fn secret_actions_rejected_via_query_and_forms_are_post() {
        // REV2-02/C6-SEC: لا سر في GET query، ونماذج
        // الأسرار POST، والخاصة لا تنفذ أفعال خزنة.
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = temp_dir("secret-channel");
        assert_eq!(
            handle_action("passwords", &dir, "action=create&master=master-pass-1"),
            "SECRET_ACTION_REQUIRES_POST"
        );
        assert!(!dir.join("passwords.vault").exists());
        assert_eq!(
            handle_action(
                "wallet",
                &dir,
                "action=import&key=0000000000000000000000000000000000000000000000000000000000000001&password=<redacted>"
            ),
            "SECRET_ACTION_REQUIRES_POST"
        );
        assert!(!dir.join("wallet.vault").exists());
        // قناة الجسم تنفذ، وسجلها بلا سر.
        let log = handle_action_body("passwords", &dir, "action=create&master=master-pass-1");
        assert_eq!(log, "VAULT_CREATED");
        assert!(!log.contains("master-pass-1"));
        // خاصة ترفض حتى عبر الجسم مع علامة المضيف.
        assert_eq!(
            handle_action_body("passwords", &dir, "action=lock&private=1"),
            "PRIVATE_ACTION_REJECTED"
        );
        handle_action("passwords", &dir, "action=lock");
        let html = render_page("passwords", &dir, "");
        assert!(html.contains("method=post"), "{html}");
        assert!(!html.contains("onyx://passwords\" method=get"));
        let html = render_page("wallet", &dir, "");
        assert!(html.contains("method=post"));
        assert!(!html.contains("onyx://wallet\" method=get"));
    }

    #[test]
    fn c6_fix2_priv_ambiguous_duplicate_governing_params_rejected() {
        // REVSEC-08/FINAL-VERIFY: جسم Rust الخام كان
        // ينفّذ `private=1&private=0` (آخر قيمة تكسب)
        // فينشئ خزنة رغم علامة خاصة. الازدواج الملتبس
        // لـ`private`/`action`/`confirm` — بأي ترتيب،
        // ولو مرمّز المفتاح أو متطابق القيمة — يُرفض
        // صراحة كما مرحلتا 6/7، بلا أي أثر جانبي.
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = temp_dir("fix2-priv-ambiguous");
        for body in [
            // هجوم FINAL-VERIFY حرفيًا واتجاهه المعاكس.
            "action=create&master=master-pass-1&private=1&private=0",
            "action=create&master=master-pass-1&private=0&private=1",
            // مفتاح مرمّز يفك إلى private نفسه.
            "action=create&master=master-pass-1&%70rivate=1&private=0",
            // ازدواج action بالاتجاهين ومرمّزًا: آخر
            // قيمة كانت تحسم الفعل المنفذ صامتًا.
            "action=lock&action=create&master=master-pass-1",
            "action=create&action=lock&master=master-pass-1",
            "action=create&%61ction=create&master=master-pass-1",
            // حتى التطابق التام ازدواج مرفوض، لا تخمين.
            "action=create&master=master-pass-1&private=0&private=0",
        ] {
            assert_eq!(
                handle_action_body("passwords", &dir, body),
                "STAGE45_AMBIGUOUS_PARAMS_REJECTED",
                "{body}"
            );
            assert!(!dir.join("passwords.vault").exists(), "{body}");
        }
        // confirm مزدوج على فعل مدمر عبر GET: لا مسح.
        write_file(
            &dir,
            "history.txt",
            &format!("{}\thttps://a.example\tA", now_unix()),
        );
        for query in [
            "action=clear&range=all&history=on&confirm=0&confirm=1",
            "action=clear&range=all&history=on&confirm=1&confirm=0",
            "action=clear&range=all&history=on&%63onfirm=1&confirm=1",
        ] {
            assert_eq!(
                handle_action("clear-data", &dir, query),
                "STAGE45_AMBIGUOUS_PARAMS_REJECTED",
                "{query}"
            );
            assert!(
                read_file(&dir, "history.txt").contains("a.example"),
                "{query}"
            );
        }
        // شاهد إيجابي: القيم المفردة تعمل كما كانت.
        let log = handle_action(
            "clear-data",
            &dir,
            "action=clear&range=all&history=on&confirm=1",
        );
        assert!(log.contains("history=1"), "{log}");
        assert_eq!(
            handle_action_body("passwords", &dir, "action=create&master=master-pass-1"),
            "VAULT_CREATED"
        );
        handle_action("passwords", &dir, "action=lock");
    }

    #[cfg(unix)]
    #[test]
    fn c6_final_int_write_file_and_sealed_read_ignore_planted_symlinks() {
        // REVSEC-03 في مسار المنتج: رابط `.tmp` متوقع
        // مزروع ورابط وجهة نحو ضحية — الضحية سليمة،
        // الوجهة ملف حقيقي 0600، وقراءة مختومة من رابط
        // مرفوضة بدل اتباعه.
        use std::os::unix::fs::{symlink, PermissionsExt};
        let dir = temp_dir("final-int-symlink");
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, "VICTIM-ORIGINAL").unwrap();
        symlink(&victim, dir.join("passwords.vault.tmp")).unwrap();
        symlink(&victim, dir.join("passwords.vault")).unwrap();
        assert!(write_file(&dir, "passwords.vault", "ONYX-VAULT-2 sealed"));
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "VICTIM-ORIGINAL");
        let meta = std::fs::symlink_metadata(dir.join("passwords.vault")).unwrap();
        assert!(meta.is_file());
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
        assert_eq!(
            read_sealed(&dir, "passwords.vault").as_deref(),
            Some("ONYX-VAULT-2 sealed")
        );
        symlink(&victim, dir.join("wallet.vault")).unwrap();
        assert!(read_sealed(&dir, "wallet.vault").is_none());
    }

    #[test]
    fn c6_final_int_reseal_if_needed_upgrades_v1_only() {
        // REVSEC-06: V1 تُعاد كتابتها فورًا بما يرجعه
        // الختم الجديد، وV2 الحالية لا تُلمس ولا يُستدعى
        // الختم، وفشل ختم V1 يرجع false معلنًا.
        let dir = temp_dir("final-int-reseal");
        assert!(write_file(
            &dir,
            "passwords.vault",
            "ONYX-VAULT-1 310000 aa bb cc"
        ));
        assert!(reseal_if_needed(
            &dir,
            "passwords.vault",
            "ONYX-VAULT-1 310000 aa bb cc",
            || Some("ONYX-VAULT-2 310000 dd ee ff".to_string()),
        ));
        assert_eq!(
            read_sealed(&dir, "passwords.vault").as_deref(),
            Some("ONYX-VAULT-2 310000 dd ee ff")
        );
        assert!(reseal_if_needed(
            &dir,
            "passwords.vault",
            "ONYX-VAULT-2 310000 dd ee ff",
            || panic!("current V2 must not reseal"),
        ));
        assert!(!reseal_if_needed(
            &dir,
            "passwords.vault",
            "ONYX-VAULT-1 310000 aa bb cc",
            || None,
        ));
    }

    #[test]
    fn c6_final_int_builtin_extension_install_rejected() {
        // LINK-07 في طبقة الصفحة: مكوّن مدمج يرجع رفضًا
        // مسمى ولا يدخل السجل، فلا إعلان نجاح كاذب؛
        // إضافة مستخدم عادية تنجح باسمها.
        fn ext(id: &str, name: &str) -> ExtensionInfo {
            ExtensionInfo {
                id: id.into(),
                name: name.into(),
                version: "1".into(),
                manifest_version: 3,
                description: String::new(),
                permissions: Vec::new(),
                host_permissions: Vec::new(),
                content_scripts: Vec::new(),
                has_background: false,
                has_popup: false,
                path: "/tmp/x".into(),
                enabled: true,
                manifest_hash: String::new(),
            }
        }
        let mut reg = ExtensionRegistry::default();
        assert_eq!(
            install_extension(&mut reg, ext("mnojpmjdmbbfmejpflffifhffcmidifd", "Builtin")),
            Err(ExtensionError::BuiltinComponent)
        );
        assert!(reg.items.is_empty());
        assert_eq!(
            install_extension(
                &mut reg,
                ext("abcdefghijklmnopabcdefghijklmnop", "User Ext")
            ),
            Ok("User Ext".to_string())
        );
        assert_eq!(reg.items.len(), 1);
    }

    #[test]
    fn team7_secfix_duplicate_secret_and_private_disguises_rejected() {
        // ازدواج بارامتر السر نفسه (كان آخر-قيمة-تكسب في
        // 4/5)، والعاري بلا `=`، وتنكر الحالة: كلها رفض
        // ملتبس بلا خزنة؛ وسر في GET بأي صفحة/تنكر رفض
        // POST؛ وعرض private الملتبس يفشل مغلقًا كخاصة.
        let _guard = TEST_LOCK.lock().unwrap();
        let dir = temp_dir("team7-dup45");
        for body in [
            "action=create&master=a&master=master-pass-1",
            "action=create&master=master-pass-1&MASTER=other-pass-1",
            "action=create&master=master-pass-1&%6daster=other-pass-1",
            "action=create&master",
            "action=create&master=master-pass-1&private",
            "action=create&master=master-pass-1&Private=1",
            "action=create&master=master-pass-1&confirm=1&CONFIRM=0",
        ] {
            assert_eq!(
                handle_action_body("passwords", &dir, body),
                "STAGE45_AMBIGUOUS_PARAMS_REJECTED",
                "{body}"
            );
            assert!(!dir.join("passwords.vault").exists(), "{body}");
        }
        for query in [
            "action=lock&master=master-pass-1",
            "action=lock&MASTER=master-pass-1",
            "action=lock&passphrase=passphrase-123",
            "action=lock&key=secret-key-1",
        ] {
            assert_eq!(
                handle_action("passwords", &dir, query),
                "SECRET_ACTION_REQUIRES_POST",
                "{query}"
            );
        }
        // عرض: ازدواج/عاري/حالة private لا يعرض بيانات عادية.
        for query in [
            "private=1&private=0",
            "private=0&private=1",
            "private",
            "Private=1",
        ] {
            let html = render_page("passwords", &dir, query);
            assert!(html.contains("نافذة خاصة"), "{query}: {html}");
        }
        // شاهد إيجابي مفرد يعمل.
        assert_eq!(
            handle_action_body("passwords", &dir, "action=create&master=master-pass-1"),
            "VAULT_CREATED"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
