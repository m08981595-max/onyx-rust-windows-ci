use super::*;

// ---------- تقرير البوابات الست لصفحة/سجل المضيف ----------

/// سطر بوابة واحد: اسم ثابت وبوابة وسبب ثابت،
/// بلا نص حر من صفحة/خادم يدخل السجل.
/// عيب PDF المرسوم بمحرك نظامي: عيبان صريحان معًا
/// (بند 33) — لا محرك مضمّن، والمحرك الخارجي يعتمد
/// poppler+bwrap نظاميين (معزول الآن بفشل مغلق عند
/// غيابهما، مراجعة TEAM10) لا قدرة مضيف كالأصل.
/// عيب CDM الموجود محليًا: غير مسجل عند المضيف،
/// وبصمته محسوبة من الموجود بلا مصدر مرجع موثوق
/// موقّع يقارن به — SHA-256 يثبت التطابق مع مرجع
/// لا موثوقية المرجع (مراجعة TEAM10/Sol).
pub const CDM_PRESENT_DEFECT: &str = concat!(
    "defect-cdm-not-registered-by-host",
    "+",
    "defect-cdm-fingerprint-source-untrusted"
);

pub const PDF_RENDERED_DEFECT: &str = concat!(
    "defect-bundled-pdf-engine-missing",
    "+",
    "defect-external-system-pdf-renderer"
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateLine {
    pub name: &'static str,
    pub gate: CapabilityGate,
    pub reason: &'static str,
    /// عيب مطابقة صريح باقٍ (SPEC بند 33): اختلاف
    /// الواجهة/تحسينها لا يخفف قدرة، فأي نقص عن
    /// جوهر الأصل يبقى مسجلًا هنا حتى يُغلق بدليل
    /// ومراجعة. `None` وحده يعني لا نقص معروفًا.
    pub defect: Option<&'static str>,
}

/// حالة الست في نظرة واحدة من نتائج حقيقية مرّت
/// بالوحدة، لا من افتراضات. أي سطر غير `ReadyLocal`
/// يُعرض بوابةً كما هو ولا يُقرأ قدرة.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateReport {
    pub lines: [GateLine; 6],
}

impl GateReport {
    pub fn render_tsv(&self) -> String {
        self.lines
            .iter()
            .map(|line| {
                format!(
                    "{}\t{}\t{}\t{}",
                    line.name,
                    line.gate.label(),
                    line.reason,
                    line.defect.unwrap_or("-")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
    /// عدد القدرات القائمة فعلًا محليًا من الست.
    /// عيوب مطابقة مفتوحة بأسماء ثابتة (بند 33).
    pub fn open_defects(&self) -> Vec<&'static str> {
        self.lines.iter().filter_map(|line| line.defect).collect()
    }
    pub fn present_count(&self) -> usize {
        self.lines
            .iter()
            .filter(|line| line.gate.capability_present())
            .count()
    }
}

/// بناء التقرير من نتائج فعلية: فحص CDM، حكم
/// محلي، خطة مزوّد، رسم PDF، ونتيجتا جلب
/// (قوائم/مكوّنات وPSST منفصلتين كما المهمة).
pub fn gate_report(
    cdm: &CdmProbe,
    threat: &LocalThreatVerdict,
    wallet: Option<&WalletProviderPlan>,
    pdf: &PdfRasterOutcome,
    lists_components: &UpdateOutcome,
    psst: &UpdateOutcome,
) -> GateReport {
    let update_reason = |outcome: &UpdateOutcome| match outcome {
        UpdateOutcome::Installed { .. } => "installed-verified",
        UpdateOutcome::UpToDate { .. } => "up-to-date-verified",
        UpdateOutcome::NeedsOwnService { .. } => "no-own-service-endpoint",
        UpdateOutcome::Rejected { reason, .. } => reason,
    };
    GateReport {
        lines: [
            GateLine {
                name: "cdm-widevine",
                gate: cdm.gate(),
                reason: match cdm {
                    CdmProbe::PresentUnverified { .. } => "present-local-pending-host-register",
                    CdmProbe::Absent { .. } => "absent-fetch-needs-license-service",
                    CdmProbe::Invalid { reason, .. } => reason,
                },
                defect: Some(match cdm {
                    CdmProbe::PresentUnverified { .. } => CDM_PRESENT_DEFECT,
                    _ => "defect-cdm-fetch-license-service-missing",
                }),
            },
            GateLine {
                name: "threat-verdict",
                gate: threat.gate,
                reason: match threat.action {
                    LocalThreatAction::Block => "local-block",
                    LocalThreatAction::Allowlisted => "local-allowlisted",
                    LocalThreatAction::NoLocalSignal => "local-no-signal-not-safe",
                    LocalThreatAction::UnknownNeverSafe => "local-unknown-never-safe",
                },
                // الحكم المحلي حقيقي لكنه ليس مصدر
                // حكم الأصل السحابي: عيب باقٍ صريح.
                defect: Some("defect-remote-threat-source-missing"),
            },
            GateLine {
                name: "wallet-provider-injection",
                gate: wallet
                    .map(|w| w.gate)
                    .unwrap_or(CapabilityGate::BlockedByDecision),
                reason: if wallet.is_some() {
                    "eip1193-script-ready-pending-host-inject"
                } else {
                    "wallet-plan-invalid-origin-or-chain"
                },
                defect: Some("defect-wallet-provider-not-injected-by-host"),
            },
            GateLine {
                name: "pdf-raster",
                gate: pdf.gate(),
                reason: match pdf {
                    PdfRasterOutcome::Rendered { .. } => "rendered-system-renderer",
                    PdfRasterOutcome::RendererUnavailable { .. } => {
                        "no-system-renderer-pending-host-engine"
                    }
                    PdfRasterOutcome::Rejected { reason, .. } => reason,
                },
                defect: Some(match pdf {
                    PdfRasterOutcome::Rendered { .. } => PDF_RENDERED_DEFECT,
                    _ => "defect-pdf-raster-unavailable",
                }),
            },
            GateLine {
                name: "extension-lists-components-fetch",
                gate: lists_components.gate(),
                reason: update_reason(lists_components),
                defect: match lists_components {
                    UpdateOutcome::Installed { .. } | UpdateOutcome::UpToDate { .. } => None,
                    _ => Some("defect-lists-components-service-missing"),
                },
            },
            GateLine {
                name: "psst-update",
                gate: psst.gate(),
                reason: update_reason(psst),
                defect: match psst {
                    UpdateOutcome::Installed { .. } | UpdateOutcome::UpToDate { .. } => None,
                    _ => Some("defect-psst-update-service-missing"),
                },
            },
        ],
    }
}
