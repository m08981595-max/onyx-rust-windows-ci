use super::*;

// ---------- 4) PDF: فحص بنية دائمًا، رسم بمحرّك نظامي إن وُجد ----------

#[derive(Debug, Clone, PartialEq)]
pub struct PdfInfo {
    pub version: String,
    /// تقدير صفحات من علامات `/Type /Page` (لا
    /// `/Pages`)؛ الحسم النهائي لمحرّك الرسم نفسه.
    pub page_count_estimate: usize,
    /// أول MediaBox بالنقاط إن وُجد مقروءًا.
    pub media_box_points: Option<(f32, f32)>,
    pub encrypted: bool,
}

pub(crate) const PDF_MAX_BYTES: usize = 64 * 1024 * 1024;

/// فحص بنية PDF بلا محرّك: ترويسة/نهاية/تشفير/
/// صفحات/MediaBox. `None` لغير PDF أو مقطوع.
pub fn inspect_pdf(bytes: &[u8]) -> Option<PdfInfo> {
    if bytes.len() < 32 || bytes.len() > PDF_MAX_BYTES {
        return None;
    }
    // الترويسة قد تسبقها بايتات قليلة بمواصفة PDF.
    let head = &bytes[..bytes.len().min(1024)];
    let header_at = head.windows(5).position(|w| w == b"%PDF-")?;
    // إصدار صارم `رقم.رقم` كاملًا داخل الترويسة:
    // `...`/`1..`/مقطوع عند حد 1024 لا يمر (TEAM12).
    let version_bytes = head.get(header_at + 5..header_at + 8)?;
    if !(version_bytes[0].is_ascii_digit()
        && version_bytes[1] == b'.'
        && version_bytes[2].is_ascii_digit())
    {
        return None;
    }
    let version = std::str::from_utf8(version_bytes).ok()?.to_string();
    let tail = &bytes[bytes.len().saturating_sub(2048)..];
    if !tail.windows(5).any(|w| w == b"%%EOF") {
        return None;
    }
    let text = String::from_utf8_lossy(bytes);
    let mut page_count = 0usize;
    let mut search = text.as_ref();
    while let Some(at) = search.find("/Type") {
        let rest = search[at + 5..].trim_start();
        if let Some(after) = rest.strip_prefix("/Page") {
            if !after.starts_with('s') {
                page_count += 1;
            }
        }
        search = &search[at + 5..];
    }
    let media_box_points = text.find("/MediaBox").and_then(|at| {
        let slice = &text[at..(at + 128).min(text.len())];
        let open = slice.find('[')?;
        let close = slice.find(']')?;
        let nums: Vec<f32> = slice[open + 1..close]
            .split_whitespace()
            .filter_map(|n| n.parse::<f32>().ok())
            .collect();
        if nums.len() == 4 {
            let (w, h) = (nums[2] - nums[0], nums[3] - nums[1]);
            if w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() {
                return Some((w, h));
            }
        }
        None
    });
    Some(PdfInfo {
        version,
        page_count_estimate: page_count,
        media_box_points,
        encrypted: text.contains("/Encrypt"),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfRasterOutcome {
    /// رسم حقيقي تم: RGB خام بأبعاد مُتحقق منها
    /// من ترويسة PPM وطول البكسلات معًا.
    Rendered {
        width: u32,
        height: u32,
        rgb: Vec<u8>,
        renderer: &'static str,
        gate: CapabilityGate,
    },
    /// لا محرّك نظامي على هذا الجهاز: بوابة صريحة
    /// حتى محرّك مضيف CEF/PDFium، لا صورة مخترعة.
    RendererUnavailable { gate: CapabilityGate },
    /// مدخل فاسد/مشفّر/خارج الحدود: رفض بسبب ثابت.
    Rejected {
        reason: &'static str,
        gate: CapabilityGate,
    },
}

impl PdfRasterOutcome {
    pub fn gate(&self) -> CapabilityGate {
        match self {
            PdfRasterOutcome::Rendered { gate, .. }
            | PdfRasterOutcome::RendererUnavailable { gate }
            | PdfRasterOutcome::Rejected { gate, .. } => *gate,
        }
    }
}

/// العثور على أداة نظامية موثوقة في PATH: مجلدات
/// مطلقة فقط (لا نسبي/فارغ يلتقط من مجلد العمل)،
/// ومسار قانوني، وعلى Unix لا ملف/مجلد قابل لكتابة
/// العالم — PATH مختطف لا يزرع محرّكًا (مراجعة TEAM10).
pub(crate) fn find_trusted_system_tool(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        if !dir.is_absolute() {
            continue;
        }
        let candidate = dir.join(name);
        if !candidate.is_file() {
            continue;
        }
        let Ok(real) = std::fs::canonicalize(&candidate) else {
            continue;
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let world_writable = |path: &Path| {
                std::fs::metadata(path)
                    .map(|m| m.permissions().mode() & 0o002 != 0)
                    .unwrap_or(true)
            };
            if world_writable(&real) || real.parent().map(world_writable).unwrap_or(true) {
                continue;
            }
        }
        return Some(real);
    }
    None
}

/// العثور على `pdftoppm` (poppler) النظامي الموثوق
/// وحده — لا تنزيل ولا تضمين ولا مسار من صفحة.
pub fn find_system_pdf_renderer() -> Option<PathBuf> {
    find_trusted_system_tool(if cfg!(windows) {
        "pdftoppm.exe"
    } else {
        "pdftoppm"
    })
}

pub(crate) const PDF_MAX_PIXELS: u64 = 40_000_000;
pub(crate) const PDF_RENDER_TIMEOUT_SECS: u64 = 20;

/// رسم صفحة PDF واحدة نقطيًا بمحرّك نظامي موجود.
/// حدود صارمة: حجم/صفحة/DPI/بكسلات/مهلة قتل،
/// وسائط مصفوفة بلا shell، وملفات مؤقتة بأسماء
/// مضبوطة في مجلد يمرره المنادي وتُنظَّف دائمًا.
/// poppler GPL: استدعاء ثنائي نظامي قائم وحده،
/// لا يُضمَّن ولا يُوزَّع معنا. عزل (مراجعة TEAM10):
/// على Linux لا رسم إلا داخل bubblewrap
/// (`--unshare-all`: لا شبكة/مستخدم/عمليات، /usr
/// قراءة فقط، مجلد العمل وحده قابل كتابة، بيئة
/// فارغة)؛ غياب bwrap أو منصة بلا عزل معروف =
/// بوابة `UnavailableLocal` فشلًا مغلقًا، لا رسم
/// غير معزول لملف خبيث محتمل.
pub fn rasterize_pdf_page(
    pdf_bytes: &[u8],
    page_index: u32,
    dpi: u32,
    work_dir: &Path,
) -> PdfRasterOutcome {
    let rejected = |reason: &'static str| PdfRasterOutcome::Rejected {
        reason,
        gate: CapabilityGate::BlockedByDecision,
    };
    if !(36..=300).contains(&dpi) || page_index > 10_000 {
        return rejected("pdf-render-out-of-range");
    }
    let Some(info) = inspect_pdf(pdf_bytes) else {
        return rejected("pdf-invalid-structure");
    };
    if info.encrypted {
        return rejected("pdf-encrypted");
    }
    if info.page_count_estimate > 0 && page_index as usize >= info.page_count_estimate {
        return rejected("pdf-page-out-of-range");
    }
    if let Some((w_pt, h_pt)) = info.media_box_points {
        let pixels = (w_pt / 72.0 * dpi as f32) as u64 * (h_pt / 72.0 * dpi as f32) as u64;
        if pixels > PDF_MAX_PIXELS {
            return rejected("pdf-render-too-large");
        }
    }
    let Some(renderer) = find_system_pdf_renderer() else {
        return PdfRasterOutcome::RendererUnavailable {
            gate: CapabilityGate::UnavailableLocal,
        };
    };
    // عزل إلزامي: bwrap موثوق على Linux وحده الآن.
    let sandbox = if cfg!(target_os = "linux") {
        find_trusted_system_tool("bwrap")
    } else {
        None
    };
    let Some(sandbox) = sandbox else {
        return PdfRasterOutcome::RendererUnavailable {
            gate: CapabilityGate::UnavailableLocal,
        };
    };
    if std::fs::create_dir_all(work_dir).is_err() {
        return rejected("pdf-workdir-unavailable");
    }
    let Ok(work_real) = std::fs::canonicalize(work_dir) else {
        return rejected("pdf-workdir-unavailable");
    };
    let work_dir = work_real.as_path();
    let stamp = format!("onyx-pdf-{}-{}", std::process::id(), page_index);
    let input = work_dir.join(format!("{stamp}.pdf"));
    let output_prefix = work_dir.join(format!("{stamp}-out"));
    let output = work_dir.join(format!("{stamp}-out.ppm"));
    let cleanup = |input: &Path, output: &Path| {
        let _ = std::fs::remove_file(input);
        let _ = std::fs::remove_file(output);
    };
    if write_atomic_bytes(&input, pdf_bytes).is_err() {
        cleanup(&input, &output);
        return rejected("pdf-workdir-unavailable");
    }
    // مخرج مزروع/رابط سابق لا يُقرأ كنتيجة رسم.
    let _ = std::fs::remove_file(&output);
    let page = (page_index + 1).to_string();
    let work_str = work_dir.to_string_lossy().into_owned();
    let mut child = match std::process::Command::new(&sandbox)
        .args([
            "--die-with-parent",
            "--unshare-all",
            "--new-session",
            "--clearenv",
            "--setenv",
            "HOME",
            &work_str,
            "--setenv",
            "TMPDIR",
            &work_str,
            "--setenv",
            "PATH",
            "/usr/bin:/bin",
            "--ro-bind",
            "/usr",
            "/usr",
            "--symlink",
            "usr/lib",
            "/lib",
            "--symlink",
            "usr/lib64",
            "/lib64",
            "--symlink",
            "usr/bin",
            "/bin",
            "--dev",
            "/dev",
            "--bind",
            &work_str,
            &work_str,
            "--chdir",
            &work_str,
        ])
        .arg(&renderer)
        .args([
            "-f",
            &page,
            "-l",
            &page,
            "-r",
            &dpi.to_string(),
            "-singlefile",
        ])
        .arg(&input)
        .arg(&output_prefix)
        .env_clear()
        .current_dir(work_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => {
            cleanup(&input, &output);
            return PdfRasterOutcome::RendererUnavailable {
                gate: CapabilityGate::UnavailableLocal,
            };
        }
    };
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(PDF_RENDER_TIMEOUT_SECS);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let result = (|| {
        let status = status?;
        if !status.success() {
            return None;
        }
        // النتيجة ملف عادي لا رابط رمزي زُرع أثناء الرسم.
        if !std::fs::symlink_metadata(&output)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false)
        {
            return None;
        }
        let ppm = std::fs::read(&output).ok()?;
        if ppm.len() > (PDF_MAX_PIXELS as usize) * 3 + 4096 {
            return None;
        }
        parse_ppm_p6(&ppm)
    })();
    cleanup(&input, &output);
    match result {
        Some((width, height, rgb)) => PdfRasterOutcome::Rendered {
            width,
            height,
            rgb,
            renderer: "system-poppler-pdftoppm-bwrap-sandboxed",
            gate: CapabilityGate::ReadyLocal,
        },
        None => rejected("pdf-render-failed"),
    }
}

/// تحليل PPM ثنائي (P6، maxval 255) بتحقق كامل:
/// أبعاد موجبة، سقف بكسلات، وطول RGB مطابق تمامًا.
pub fn parse_ppm_p6(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut idx = 0usize;
    let mut tokens: Vec<String> = Vec::new();
    while tokens.len() < 4 {
        // تخطي فراغات وتعليقات PPM.
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx < bytes.len() && bytes[idx] == b'#' {
            while idx < bytes.len() && bytes[idx] != b'\n' {
                idx += 1;
            }
            continue;
        }
        let start = idx;
        while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if start == idx {
            return None;
        }
        tokens.push(std::str::from_utf8(&bytes[start..idx]).ok()?.to_string());
    }
    // فاصل واحد بعد maxval قبل البكسلات بمواصفة PPM.
    idx += 1;
    if tokens[0] != "P6" || tokens[3] != "255" {
        return None;
    }
    let width: u32 = tokens[1].parse().ok()?;
    let height: u32 = tokens[2].parse().ok()?;
    if width == 0 || height == 0 || width as u64 * height as u64 > PDF_MAX_PIXELS {
        return None;
    }
    let rgb = bytes.get(idx..)?;
    if rgb.len() != width as usize * height as usize * 3 {
        return None;
    }
    Some((width, height, rgb.to_vec()))
}
