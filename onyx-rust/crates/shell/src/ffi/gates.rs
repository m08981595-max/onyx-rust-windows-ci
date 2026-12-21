use std::ffi::{c_char, c_int};

use super::common::{cstr, write_out};

/// حد بوابة حي واحد ببروتوكول TSV: أحداث
/// `drm(dir,origin,key_system)` و`pdf(dir,url)` و
/// `threat-file(dir,download_dir,url,filename,path)`
/// و`gate-fetch(dir,kind)` و`gate-report(dir)`.
/// الخرج أسطر `key\tvalue` فيها action/gate/
/// reason/defect دائمًا (تقرير الست أسطر gate_line).
#[no_mangle]
pub unsafe extern "C" fn onyx_gate_boundary(
    event: *const c_char,
    fields: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    let event = unsafe { cstr(event) };
    let fields = unsafe { cstr(fields) };
    let f: Vec<&str> = fields.split('\t').collect();
    let get = |i: usize| f.get(i).copied().unwrap_or("");
    let dir = std::path::Path::new(get(0));
    if event == "gate-report" {
        let text = crate::host_gates::host_gate_report(dir);
        return unsafe { write_out(&text, out, cap) };
    }
    let outcome = match event.as_str() {
        "drm" => crate::host_gates::drm_boundary(dir, get(1), get(2)),
        "pdf" => crate::host_gates::pdf_boundary(dir, get(1)),
        "threat-file" => crate::host_gates::threat_file_boundary(
            dir,
            std::path::Path::new(get(1)),
            get(2),
            get(3),
            std::path::Path::new(get(4)),
        ),
        "gate-fetch" => crate::host_gates::fetch_boundary(dir, get(1)),
        _ => crate::host_gates::BoundaryOutcome {
            action: "unknown-event",
            gate: crate::gates::CapabilityGate::BlockedByDecision,
            reason: "gate-event-unknown",
            defect: "-",
            fields: vec![],
        },
    };
    let mut text = format!(
        "action\t{}\ngate\t{}\nreason\t{}\ndefect\t{}\n",
        outcome.action,
        outcome.gate.label(),
        outcome.reason,
        outcome.defect
    );
    for (key, value) in &outcome.fields {
        // قيمة حقل لا تكسر بروتوكول TSV أبدًا.
        text.push_str(&format!(
            "{key}\t{}\n",
            value.replace(['\t', '\n', '\r'], " ")
        ));
    }
    unsafe { write_out(&text, out, cap) }
}

/// أسلوب حبة تبويب من `visual_parity`/`theme`/
/// `brave_layout` (VIS-01): يكتب bg RGB ثم text RGB
/// في `out_rgb[6]` ويعيد نصف القطر؛ المضيف يرسم
/// الخلفية ممتلئة بهذه القيم لا مرآة ألوان عنده.
#[no_mangle]
pub unsafe extern "C" fn onyx_tab_pill_style(
    active: c_int,
    hovered: c_int,
    out_rgb: *mut u8,
) -> c_int {
    if out_rgb.is_null() {
        return 0;
    }
    let style = crate::visual_parity::tab_pill_style(active != 0, hovered != 0);
    unsafe {
        *out_rgb = style.bg.0;
        *out_rgb.add(1) = style.bg.1;
        *out_rgb.add(2) = style.bg.2;
        *out_rgb.add(3) = style.text.0;
        *out_rgb.add(4) = style.text.1;
        *out_rgb.add(5) = style.text.2;
    }
    style.radius
}

/// أسلوب حبة TEAM12 الكامل للمضيف الحي: يكتب في
/// `out[10]` ‏bg RGB ثم text RGB ثم border RGB
/// (أصفار إن لا حد) ثم علم فاصل غير النشطة، ويعيد
/// نصف القطر. الحد الذهبي الكامل للنشط وحده.
#[no_mangle]
pub unsafe extern "C" fn onyx_tab_pill_style2(
    active: c_int,
    hovered: c_int,
    out: *mut u8,
) -> c_int {
    if out.is_null() {
        return 0;
    }
    let style = crate::visual_parity::tab_pill_style(active != 0, hovered != 0);
    let border = style.border.unwrap_or(crate::theme::Rgb(0, 0, 0));
    let bytes = [
        style.bg.0,
        style.bg.1,
        style.bg.2,
        style.text.0,
        style.text.1,
        style.text.2,
        border.0,
        border.1,
        border.2,
        style.separator_visible as u8,
    ];
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
    }
    style.radius
}
