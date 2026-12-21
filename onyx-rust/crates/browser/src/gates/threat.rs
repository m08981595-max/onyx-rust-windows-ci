use super::*;

// ---------- 2) حكم تهديد محلي: حقيقي، بلا «آمن» مخترع ----------

/// فعل الحكم المحلي وحده. لا `Allow` عام: السماح
/// المحلي ببصمة مسموحة صراحة في قائمة طازجة فقط،
/// وغياب إشارة (`NoLocalSignal`) ليس سماحًا أبدًا.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalThreatAction {
    Block,
    Allowlisted,
    NoLocalSignal,
    UnknownNeverSafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreatReason {
    ListedHash,
    ListedHost,
    AllowlistedHash,
    ExecutableMasqueradingAsDocument,
    ScriptMasqueradingAsDocument,
    DoubleExtension,
    DangerousExtensionWithExecutableContent,
    StaleOrMissingList,
    EncryptedOrUnreadableContent,
    /// محتوى أكبر من سقف البصمة: شمّ الرأس وحده
    /// جرى، ولا بصمة كاملة فلا سماح/لا «لا إشارة».
    ContentTooLargeToHash,
}

impl ThreatReason {
    pub fn label(self) -> &'static str {
        match self {
            ThreatReason::ListedHash => "listed-hash",
            ThreatReason::ListedHost => "listed-host",
            ThreatReason::AllowlistedHash => "allowlisted-hash",
            ThreatReason::ExecutableMasqueradingAsDocument => "executable-masquerade",
            ThreatReason::ScriptMasqueradingAsDocument => "script-masquerade",
            ThreatReason::DoubleExtension => "double-extension",
            ThreatReason::DangerousExtensionWithExecutableContent => {
                "dangerous-extension-executable"
            }
            ThreatReason::StaleOrMissingList => "stale-or-missing-list",
            ThreatReason::EncryptedOrUnreadableContent => "unreadable-content",
            ThreatReason::ContentTooLargeToHash => "content-too-large-to-hash",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalThreatVerdict {
    pub action: LocalThreatAction,
    pub reasons: Vec<ThreatReason>,
    /// بصمة المحتوى إن قُدّم، للسجل/المطابقة.
    pub sha256: Option<String>,
    /// الحكم المحلي تم فعلًا (`ReadyLocal`)؛ مصدر
    /// الحكم السحابي وحده باقٍ بوابة خدمة عند الدمج.
    pub gate: CapabilityGate,
}

/// قائمة تهديد محلية بصيغتنا الصريحة:
/// ```text
/// # onyx-threat-list v1
/// version: 3
/// expires: 1893456000
/// sha256:<64 hex>
/// host:evil.example
/// allow-sha256:<64 hex>
/// ```
/// أي سطر مجهول/فاسد يرفض القائمة كلها: قائمة
/// نصف مقروءة أخطر من غيابها المعلن.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalThreatList {
    pub version: u64,
    pub expires_unix: i64,
    pub blocked_hashes: BTreeSet<String>,
    pub blocked_hosts: BTreeSet<String>,
    pub allowed_hashes: BTreeSet<String>,
}

impl LocalThreatList {
    pub fn parse(text: &str) -> Result<Self, &'static str> {
        if text.len() > 4 * 1024 * 1024 {
            return Err("threat-list-oversize");
        }
        let mut version = None;
        let mut expires = None;
        let mut list = LocalThreatList {
            version: 0,
            expires_unix: 0,
            blocked_hashes: BTreeSet::new(),
            blocked_hosts: BTreeSet::new(),
            allowed_hashes: BTreeSet::new(),
        };
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(v) = line.strip_prefix("version:") {
                version = v.trim().parse::<u64>().ok();
                if version.is_none() {
                    return Err("threat-list-version-invalid");
                }
            } else if let Some(v) = line.strip_prefix("expires:") {
                expires = v.trim().parse::<i64>().ok();
                if expires.is_none() {
                    return Err("threat-list-expires-invalid");
                }
            } else if let Some(v) = line.strip_prefix("allow-sha256:") {
                let v = v.trim().to_ascii_lowercase();
                if !is_sha256_hex(&v) {
                    return Err("threat-list-hash-invalid");
                }
                list.allowed_hashes.insert(v);
            } else if let Some(v) = line.strip_prefix("sha256:") {
                let v = v.trim().to_ascii_lowercase();
                if !is_sha256_hex(&v) {
                    return Err("threat-list-hash-invalid");
                }
                list.blocked_hashes.insert(v);
            } else if let Some(v) = line.strip_prefix("host:") {
                let host = normalize_host(v.trim()).ok_or("threat-list-host-invalid")?;
                list.blocked_hosts.insert(host);
            } else {
                return Err("threat-list-unknown-line");
            }
        }
        list.version = version.ok_or("threat-list-version-missing")?;
        list.expires_unix = expires.ok_or("threat-list-expires-missing")?;
        // بصمة في القائمتين تناقض يرفض القائمة كلها.
        if list
            .blocked_hashes
            .intersection(&list.allowed_hashes)
            .next()
            .is_some()
        {
            return Err("threat-list-hash-both-listed");
        }
        Ok(list)
    }

    pub fn is_fresh(&self, now_unix: i64) -> bool {
        now_unix < self.expires_unix
    }
}

/// تطبيع مضيف للمطابقة: صغير، نقطة أخيرة واحدة
/// اختيارية، مقاطع DNS صارمة (1..=63، حرف/رقم/شرطة
/// داخلية). `%` وأي ترميز/حرف غير ASCII مرفوض:
/// مضيف مئوي الترميز (`brave.com%2eevil.com`) كان
/// يمر فحص النطاقات المحظورة قبل إصلاح مراجعة
/// TEAM10؛ الأسماء الدولية بصيغة punycode فقط.
pub fn normalize_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let host = trimmed
        .strip_suffix('.')
        .unwrap_or(trimmed)
        .to_ascii_lowercase();
    if host.is_empty() || host.len() > 253 || !host.is_ascii() {
        return None;
    }
    for label in host.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return None;
        }
    }
    // شكل IPv4 رقمي كامل يجب أن يكون صالحًا فعلًا،
    // لا `999.1.1.1` يتخفى كمضيف.
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() == 4
        && labels.iter().all(|l| l.bytes().all(|b| b.is_ascii_digit()))
        && labels
            .iter()
            .any(|l| (l.len() > 1 && l.starts_with('0')) || l.parse::<u8>().is_err())
    {
        return None;
    }
    Some(host)
}

pub(crate) fn valid_port(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 5
        && text.bytes().all(|b| b.is_ascii_digit())
        && text
            .parse::<u32>()
            .map(|p| (1..=65535).contains(&p))
            .unwrap_or(false)
}

/// مضيف رابط/أصل (`scheme://[user@]host[:port]/…`).
/// منفذ فاسد/خارج المدى يرفض الرابط كله (كان يُقبل
/// `example.com:notaport` قبل مراجعة TEAM10)، وIPv6
/// بأقواس يُحلَّل ويُطبَّع (`[::1]` → `::1`).
pub fn host_of_url(url: &str) -> Option<String> {
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return None;
    }
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit('@').next()?;
    if authority.is_empty() {
        return None;
    }
    if let Some(inner) = authority.strip_prefix('[') {
        let (ip, tail) = inner.split_once(']')?;
        if !tail.is_empty() {
            let port = tail.strip_prefix(':')?;
            if !valid_port(port) {
                return None;
            }
        }
        return match ip.parse::<std::net::IpAddr>() {
            Ok(std::net::IpAddr::V6(v6)) => Some(v6.to_string()),
            _ => None,
        };
    }
    let host = match authority.split_once(':') {
        Some((host, port)) => {
            if !valid_port(port) {
                return None;
            }
            host
        }
        None => authority,
    };
    normalize_host(host)
}

pub(crate) fn host_listed(host: &str, blocked: &BTreeSet<String>) -> bool {
    // مطابقة لاحقة بحد نقطة: evil.example يحجب
    // sub.evil.example ولا يحجب notevevil.example.
    blocked
        .iter()
        .any(|entry| host == entry || host.ends_with(&format!(".{entry}")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContentKind {
    Executable,
    Script,
    Zip,
    Pdf,
    Other,
}

pub(crate) fn sniff_content(bytes: &[u8]) -> ContentKind {
    if bytes.starts_with(b"MZ")
        || bytes.starts_with(&[0x7f, b'E', b'L', b'F'])
        || bytes.starts_with(&[0xcf, 0xfa, 0xed, 0xfe])
        || bytes.starts_with(&[0xca, 0xfe, 0xba, 0xbe])
        || bytes.starts_with(&[0xd0, 0xcf, 0x11, 0xe0])
    // OLE (مثبتات/مستندات قديمة)
    {
        ContentKind::Executable
    } else if bytes.starts_with(b"#!") {
        ContentKind::Script
    } else if bytes.starts_with(b"PK\x03\x04") {
        ContentKind::Zip
    } else if bytes.starts_with(b"%PDF-") {
        ContentKind::Pdf
    } else {
        ContentKind::Other
    }
}

pub(crate) const DOCUMENT_EXTS: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "jpg", "jpeg", "png", "gif", "mp3",
    "mp4", "csv", "rtf", "odt",
];
pub(crate) const DANGEROUS_EXTS: &[&str] = &[
    "exe", "scr", "com", "pif", "bat", "cmd", "ps1", "vbs", "vbe", "js", "jse", "wsf", "wsh",
    "hta", "jar", "msi", "msp", "dll", "cpl", "reg", "lnk", "iso", "img",
];

pub(crate) fn extensions_of(filename: &str) -> Vec<String> {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let mut parts = base.split('.');
    let _stem = parts.next();
    parts.map(|p| p.to_ascii_lowercase()).collect()
}

/// حكم محلي لموضوع (رابط + اسم ملف + محتوى اختياري).
/// قواعد صارمة: حجب القائمة يعمل حتى لو قدُمت
/// (حجب قديم أأمن من سماح قديم)، والسماح بالبصمة
/// بقائمة طازجة فقط، وتمويه تنفيذي/سكربتي كمستند
/// حجب بلا قائمة أصلًا، وغياب كل إشارة مع قائمة
/// غائبة/قديمة = مجهول لا آمن.
pub fn assess_local_threat(
    subject_url: &str,
    filename: &str,
    content: Option<&[u8]>,
    list: Option<&LocalThreatList>,
    now_unix: i64,
) -> LocalThreatVerdict {
    let sha256 = content.map(sha256_hex);
    assess_local_threat_inner(
        subject_url,
        filename,
        content,
        sha256,
        false,
        list,
        now_unix,
    )
}

/// حكم برأس محتوى وحده (ملف أكبر من سقف البصمة،
/// TEAM12): الشمّ والتمويه والمضيف يعملون، لكن
/// بصمة الرأس لا تُحسب ولا تُطابَق قوائم أبدًا —
/// `full_sha256` بصمة الملف كله من بصمة متدفقة
/// إن وُجدت، وغيابها يجعل الحكم مجهولًا صريحًا
/// (`ContentTooLargeToHash`) لا «لا إشارة» ولا
/// سماحًا، حتى مع قائمة طازجة.
pub fn assess_local_threat_head(
    subject_url: &str,
    filename: &str,
    head: Option<&[u8]>,
    full_sha256: Option<&str>,
    list: Option<&LocalThreatList>,
    now_unix: i64,
) -> LocalThreatVerdict {
    // بصمة مدّعاة غير صالحة الشكل تُهمل فشلًا
    // مغلقًا (مجهول) لا تُطابَق.
    let sha256 = full_sha256.filter(|h| is_sha256_hex(h)).map(str::to_string);
    let incomplete = sha256.is_none();
    assess_local_threat_inner(
        subject_url,
        filename,
        head,
        sha256,
        incomplete,
        list,
        now_unix,
    )
}

pub(crate) fn assess_local_threat_inner(
    subject_url: &str,
    filename: &str,
    content: Option<&[u8]>,
    sha256: Option<String>,
    content_incomplete: bool,
    list: Option<&LocalThreatList>,
    now_unix: i64,
) -> LocalThreatVerdict {
    let mut reasons = Vec::new();
    let fresh = list.map(|l| l.is_fresh(now_unix)).unwrap_or(false);

    if let (Some(list), Some(hash)) = (list, sha256.as_deref()) {
        if list.blocked_hashes.contains(hash) {
            reasons.push(ThreatReason::ListedHash);
        }
    }
    if let (Some(list), Some(host)) = (list, host_of_url(subject_url)) {
        if host_listed(&host, &list.blocked_hosts) {
            reasons.push(ThreatReason::ListedHost);
        }
    }

    let exts = extensions_of(filename);
    let last_ext = exts.last().map(String::as_str).unwrap_or("");
    let kind = content.map(sniff_content);
    if exts.len() >= 2 {
        let prev = exts[exts.len() - 2].as_str();
        // invoice.pdf.exe و invoice.exe.pdf كلاهما تمويه كلاسيكي.
        if (DOCUMENT_EXTS.contains(&prev) && DANGEROUS_EXTS.contains(&last_ext))
            || (DANGEROUS_EXTS.contains(&prev) && DOCUMENT_EXTS.contains(&last_ext))
        {
            reasons.push(ThreatReason::DoubleExtension);
        }
    }
    match kind {
        Some(ContentKind::Executable) if DOCUMENT_EXTS.contains(&last_ext) => {
            reasons.push(ThreatReason::ExecutableMasqueradingAsDocument)
        }
        Some(ContentKind::Script) if DOCUMENT_EXTS.contains(&last_ext) => {
            reasons.push(ThreatReason::ScriptMasqueradingAsDocument)
        }
        Some(ContentKind::Executable | ContentKind::Script)
            if DANGEROUS_EXTS.contains(&last_ext) =>
        {
            reasons.push(ThreatReason::DangerousExtensionWithExecutableContent)
        }
        _ => {}
    }

    let hard_block = reasons.iter().any(|r| {
        matches!(
            r,
            ThreatReason::ListedHash
                | ThreatReason::ListedHost
                | ThreatReason::ExecutableMasqueradingAsDocument
                | ThreatReason::ScriptMasqueradingAsDocument
                | ThreatReason::DoubleExtension
        )
    });
    if hard_block {
        return LocalThreatVerdict {
            action: LocalThreatAction::Block,
            reasons,
            sha256,
            gate: CapabilityGate::ReadyLocal,
        };
    }
    // محتوى ناقص (رأس وحده بلا بصمة كاملة): مجهول
    // صريح، لا يصل لسماح/لا-إشارة أدناه.
    if content_incomplete {
        reasons.push(ThreatReason::ContentTooLargeToHash);
    }
    // امتداد خطير بمحتوى تنفيذي وحده تحذير مجهول
    // لا حجب قاطع: مثبتات شرعية كثيرة هكذا، والحسم
    // لمصدر حكم/مستخدم لا تخمين محلي.
    if !reasons.is_empty() {
        return LocalThreatVerdict {
            action: LocalThreatAction::UnknownNeverSafe,
            reasons,
            sha256,
            gate: CapabilityGate::ReadyLocal,
        };
    }
    if fresh {
        if let (Some(list), Some(hash)) = (list, sha256.as_deref()) {
            if list.allowed_hashes.contains(hash) {
                return LocalThreatVerdict {
                    action: LocalThreatAction::Allowlisted,
                    reasons: vec![ThreatReason::AllowlistedHash],
                    sha256,
                    gate: CapabilityGate::ReadyLocal,
                };
            }
        }
        return LocalThreatVerdict {
            action: LocalThreatAction::NoLocalSignal,
            reasons,
            sha256,
            gate: CapabilityGate::ReadyLocal,
        };
    }
    LocalThreatVerdict {
        action: LocalThreatAction::UnknownNeverSafe,
        reasons: vec![ThreatReason::StaleOrMissingList],
        sha256,
        gate: CapabilityGate::ReadyLocal,
    }
}

/// دمج حكم محلي مع حكم مصدر خارجي (`ThreatAction`
/// الجسر): الحجب من أي طرف يفوز، والسماح يحتاج
/// سماح المصدر الخارجي وغياب حجب محلي — المحلي
/// وحده لا يحوّل مجهولًا خارجيًا إلى سماح.
pub fn merge_threat_actions(
    local: LocalThreatAction,
    remote: crate::link_bridges::ThreatAction,
) -> crate::link_bridges::ThreatAction {
    use crate::link_bridges::ThreatAction;
    if local == LocalThreatAction::Block || remote == ThreatAction::Block {
        ThreatAction::Block
    } else if remote == ThreatAction::Allow
        && matches!(
            local,
            LocalThreatAction::NoLocalSignal | LocalThreatAction::Allowlisted
        )
    {
        ThreatAction::Allow
    } else {
        ThreatAction::UnknownNeverSafe
    }
}
