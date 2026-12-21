use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateOutcome {
    /// جُلب وتُحقق وثُبّت فعلًا على القرص.
    Installed {
        kind: UpdateKind,
        version: String,
        payload_sha256: String,
        gate: CapabilityGate,
    },
    /// المثبت الحالي أحدث/مساوٍ بالبصمة نفسها: لا كتابة.
    UpToDate {
        kind: UpdateKind,
        version: String,
        gate: CapabilityGate,
    },
    /// لا وجهة/نقل مقابلنا: بوابة خدمة صريحة،
    /// والمثبت الحالي لم يُلمس.
    NeedsOwnService {
        kind: UpdateKind,
        gate: CapabilityGate,
    },
    /// رفض بسبب ثابت (وجهة/طزاجة/رجوع/بصمة/حمولة)؛
    /// المثبت الحالي لم يُلمس.
    Rejected {
        kind: UpdateKind,
        reason: &'static str,
        gate: CapabilityGate,
    },
}

impl UpdateOutcome {
    pub fn gate(&self) -> CapabilityGate {
        match self {
            UpdateOutcome::Installed { gate, .. }
            | UpdateOutcome::UpToDate { gate, .. }
            | UpdateOutcome::NeedsOwnService { gate, .. }
            | UpdateOutcome::Rejected { gate, .. } => *gate,
        }
    }
}

pub(crate) fn installed_version(profile_dir: &Path, kind: UpdateKind) -> Option<(String, String)> {
    let bytes = read_regular_file_bounded(&profile_dir.join(kind.sidecar_name()), 4096)?;
    let text = String::from_utf8(bytes).ok()?;
    let mut lines = text.lines();
    let version = lines.next()?.trim().to_string();
    let sha = lines.next()?.trim().to_string();
    if parse_version(&version).is_some() && is_sha256_hex(&sha) {
        Some((version, sha))
    } else {
        None
    }
}

pub(crate) fn write_sidecar(
    profile_dir: &Path,
    kind: UpdateKind,
    manifest: &UpdateManifest,
) -> Result<(), &'static str> {
    write_atomic_bytes(
        &profile_dir.join(kind.sidecar_name()),
        format!("{}\n{}\n", manifest.version, manifest.payload_sha256).as_bytes(),
    )
    .map_err(|_| "update-install-write-failed")
}

/// تثبيت قائمة إضافات خبيثة: معرّفات Chromium
/// (32 حرفًا a–p) وحده، مكرر يزال، وترتيب ثابت،
/// وكتابة ذرية فوق `extension-blocklist.txt` الذي
/// يقرأه مسح TEAM9 فعلًا.
pub(crate) fn install_blocklist(profile_dir: &Path, payload: &[u8]) -> Result<(), &'static str> {
    let text = std::str::from_utf8(payload).map_err(|_| "blocklist-payload-not-utf8")?;
    let mut ids = BTreeSet::new();
    for line in text.lines() {
        let id = line.trim();
        if id.is_empty() || id.starts_with('#') {
            continue;
        }
        if id.len() != 32 || !id.bytes().all(|b| (b'a'..=b'p').contains(&b)) {
            return Err("blocklist-payload-id-invalid");
        }
        ids.insert(id.to_string());
    }
    if ids.is_empty() || ids.len() > 100_000 {
        return Err("blocklist-payload-empty-or-oversize");
    }
    let body = ids.iter().cloned().collect::<Vec<_>>().join("\n") + "\n";
    write_atomic_bytes(
        &profile_dir.join("extension-blocklist.txt"),
        body.as_bytes(),
    )
    .map_err(|_| "update-install-write-failed")
}

/// تثبيت حزمة PSST: JSON `{rules, scripts:{name:js}}`
/// إلى `psst-rules.json` + `psst-component/scripts/
/// <name>/user.js` (البنية التي يقرأها TEAM9)،
/// بمرحلة تجهيز وتبديل مجلد فلا نصف مكوّن حي.
pub(crate) fn install_psst(profile_dir: &Path, payload: &[u8]) -> Result<(), &'static str> {
    let value: serde_json::Value =
        serde_json::from_slice(payload).map_err(|_| "psst-payload-invalid-json")?;
    let rules = value.get("rules").ok_or("psst-payload-rules-missing")?;
    if !rules.is_object() && !rules.is_array() {
        return Err("psst-payload-rules-invalid");
    }
    let scripts = value
        .get("scripts")
        .and_then(|v| v.as_object())
        .ok_or("psst-payload-scripts-missing")?;
    if scripts.is_empty() || scripts.len() > 512 {
        return Err("psst-payload-scripts-out-of-range");
    }
    for (name, source) in scripts {
        if name.is_empty()
            || name.len() > 64
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err("psst-payload-script-name-invalid");
        }
        let source = source.as_str().ok_or("psst-payload-script-invalid")?;
        if source.is_empty() || source.len() > 512 * 1024 {
            return Err("psst-payload-script-size-out-of-range");
        }
    }
    let staging = profile_dir.join(format!("psst-component.staging-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    let build = (|| -> Result<(), &'static str> {
        for (name, source) in scripts {
            let dir = staging.join("scripts").join(name);
            std::fs::create_dir_all(&dir).map_err(|_| "update-install-write-failed")?;
            write_atomic_bytes(
                &dir.join("user.js"),
                source.as_str().unwrap_or_default().as_bytes(),
            )
            .map_err(|_| "update-install-write-failed")?;
        }
        Ok(())
    })();
    if let Err(reason) = build {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(reason);
    }
    // تبديل: القديم جانبًا، الجديد مكانه، ثم حذف القديم.
    let live = profile_dir.join("psst-component");
    let old = profile_dir.join(format!("psst-component.old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&old);
    if live.exists() && std::fs::rename(&live, &old).is_err() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err("update-install-write-failed");
    }
    if std::fs::rename(&staging, &live).is_err() {
        let _ = std::fs::rename(&old, &live);
        let _ = std::fs::remove_dir_all(&staging);
        return Err("update-install-write-failed");
    }
    let _ = std::fs::remove_dir_all(&old);
    let rules_text = serde_json::to_string(rules).map_err(|_| "psst-payload-rules-invalid")?;
    write_atomic_bytes(&profile_dir.join("psst-rules.json"), rules_text.as_bytes())
        .map_err(|_| "update-install-write-failed")
}

/// تثبيت مكوّن عام: حمولة معتمة تحت
/// `components/<name>/payload.bin` بلا تنفيذها هنا؛
/// تشغيل أي مكوّن قرار مضيف/خدمة لاحق صريح.
pub(crate) fn install_component(
    profile_dir: &Path,
    manifest: &UpdateManifest,
    payload: &[u8],
) -> Result<(), &'static str> {
    let name = manifest
        .component_name
        .as_deref()
        .ok_or("update-manifest-component-name-invalid")?;
    let dir = profile_dir.join("components").join(name);
    std::fs::create_dir_all(&dir).map_err(|_| "update-install-write-failed")?;
    // مجلد مكوّن مزروع كرابط لخارج البروفايل لا
    // تُكتب الحمولة عبره (TEAM12).
    let (Ok(dir_real), Ok(profile_real)) = (
        std::fs::canonicalize(&dir),
        std::fs::canonicalize(profile_dir),
    ) else {
        return Err("update-install-write-failed");
    };
    if !dir_real.starts_with(&profile_real) {
        return Err("update-install-path-escape");
    }
    let dir = dir_real;
    write_atomic_bytes(&dir.join("payload.bin"), payload)
        .map_err(|_| "update-install-write-failed")?;
    let sidecar = serde_json::json!({
        "name": name,
        "version": manifest.version,
        "sha256": manifest.payload_sha256,
        "size": manifest.payload_size,
    });
    write_atomic_bytes(&dir.join("manifest.json"), sidecar.to_string().as_bytes())
        .map_err(|_| "update-install-write-failed")
}

/// خط الجلب الكامل لنوع واحد: وجهة ← مانيفست ←
/// طزاجة/أحادية ← حمولة ← حجم/بصمة ← تثبيت ذري.
/// أي فشل قبل التثبيت يترك المثبت الحالي كما هو.
pub fn fetch_and_install_update(
    kind: UpdateKind,
    endpoint: Option<&str>,
    transport: Option<&mut dyn UpdateTransport>,
    profile_dir: &Path,
    now_unix: i64,
) -> UpdateOutcome {
    let rejected = |reason: &'static str| UpdateOutcome::Rejected {
        kind,
        reason,
        gate: CapabilityGate::BlockedByDecision,
    };
    let (Some(endpoint), Some(transport)) = (endpoint, transport) else {
        return UpdateOutcome::NeedsOwnService {
            kind,
            gate: CapabilityGate::NeedsOwnService,
        };
    };
    if let Err(reason) = validate_update_endpoint(endpoint) {
        return rejected(reason);
    }
    let manifest_bytes = match transport.fetch(endpoint, 64 * 1024) {
        Ok(bytes) => bytes,
        Err(reason) => return rejected(reason),
    };
    let manifest_text = match std::str::from_utf8(&manifest_bytes) {
        Ok(text) => text,
        Err(_) => return rejected("update-manifest-not-utf8"),
    };
    let manifest = match UpdateManifest::parse(manifest_text, kind) {
        Ok(manifest) => manifest,
        Err(reason) => return rejected(reason),
    };
    // طزاجة صارمة مع سماح انحراف ساعة ساعة واحدة للإصدار.
    if now_unix >= manifest.expires_unix {
        return rejected("update-manifest-expired");
    }
    if manifest.issued_unix > now_unix + 3600 {
        return rejected("update-manifest-from-future");
    }
    if let Some((current_version, current_sha)) = installed_version(profile_dir, kind) {
        match version_cmp(&manifest.version, &current_version) {
            Some(std::cmp::Ordering::Less) => return rejected("update-downgrade-rejected"),
            Some(std::cmp::Ordering::Equal) => {
                if manifest.payload_sha256 == current_sha {
                    return UpdateOutcome::UpToDate {
                        kind,
                        version: current_version,
                        gate: CapabilityGate::ReadyLocal,
                    };
                }
                // إصدار نفسه ببصمة مختلفة: استبدال صامت ممنوع.
                return rejected("update-same-version-different-payload");
            }
            _ => {}
        }
    }
    // حمولة شقيقة المانيفست: مسار الوجهة يجب أن
    // يحمل ملف مانيفست فعلًا؛ وجهة جذر بلا مسار
    // (`https://host`) لا تخترع `https:/payload`.
    let payload_url = {
        let Some((scheme, rest)) = endpoint.split_once("://") else {
            return rejected("update-endpoint-invalid");
        };
        let Some((authority, path)) = rest.split_once('/') else {
            return rejected("update-endpoint-invalid");
        };
        if authority.is_empty() || path.is_empty() || path.ends_with('/') {
            return rejected("update-endpoint-invalid");
        }
        match path.rfind('/') {
            Some(at) => format!(
                "{scheme}://{authority}/{}/{}",
                &path[..at],
                manifest.payload_path
            ),
            None => format!("{scheme}://{authority}/{}", manifest.payload_path),
        }
    };
    if let Err(reason) = validate_update_endpoint(&payload_url) {
        return rejected(reason);
    }
    let payload = match transport.fetch(&payload_url, kind.max_payload_bytes()) {
        Ok(bytes) => bytes,
        Err(reason) => return rejected(reason),
    };
    if payload.len() != manifest.payload_size {
        return rejected("update-payload-size-mismatch");
    }
    if sha256_hex(&payload) != manifest.payload_sha256 {
        return rejected("update-payload-sha256-mismatch");
    }
    if std::fs::create_dir_all(profile_dir).is_err() {
        return rejected("update-install-write-failed");
    }
    let installed = match kind {
        UpdateKind::ExtensionBlocklist => install_blocklist(profile_dir, &payload),
        UpdateKind::PsstComponent => install_psst(profile_dir, &payload),
        UpdateKind::Component => install_component(profile_dir, &manifest, &payload),
    };
    if let Err(reason) = installed {
        return rejected(reason);
    }
    if let Err(reason) = write_sidecar(profile_dir, kind, &manifest) {
        return rejected(reason);
    }
    UpdateOutcome::Installed {
        kind,
        version: manifest.version.clone(),
        payload_sha256: manifest.payload_sha256.clone(),
        gate: CapabilityGate::ReadyLocal,
    }
}
