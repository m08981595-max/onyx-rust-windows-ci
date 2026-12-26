use std::ffi::{c_char, c_int};

use super::common::{cstr, write_out};
use super::link::with_integration;

// ---------- TEAM9: أسطح المضيف + VIS حية ----------
//
// حدث سطح مضيف واحد ببروتوكول TSV صريح: `event` اسم
// ثابت و`fields` حقول مفصولة بتاب بحسب الحدث، والخرج
// أسطر `key\tvalue` فيها دائمًا `action` و`gate`.
// أحداث: drm(dir,origin) pdf(url,w,h)
// threat(subject,safety_net_csv,sb_type) ack-threat(id)
// wallet(origin,accounts_csv) permission-grant(origin,
// perm_key,lifetime_idx) permission-sweep(dir)
// page-close(origin) blocklist(dir,channel)
// ack-extension(id) component-schedule(now,interval,
// disabled,allow_switch,enable_updater)
// component-tick(now,disabled,allow_switch,enable_updater)
// private-pref(normal_dir,name,value) psst(dir,url)
// ack-psst(url,rule,version) counts()
// خطوات PSST الجديدة تخرج أسطرًا إضافية
// `psst_step\trule\tversion` وسكربتاتها في خرج
// منفصل؟ لا: السكربت قد يحوي تاب/سطر، فيخرج
// بترميز طولي في حقل `psst_scripts` واحد بصيغة
// `rule\tversion\tlen\n<script>` مكررة — يقرأها
// المضيف وينفذها في الصفحة ثم يعترف لكل خطوة.
#[no_mangle]
pub unsafe extern "C" fn onyx_host_surface_event(
    event: *const c_char,
    fields: *const c_char,
    out: *mut c_char,
    cap: c_int,
) -> c_int {
    use crate::host_surfaces::{
        ComponentScheduleAction, ComponentTickAction, ComponentUpdateInputs, DrmAction,
        PdfPreviewAction, PrivatePrefAction, PsstPageAction, WalletAction,
    };
    use crate::integration::host_gate_label;
    let event = unsafe { cstr(event) };
    let fields = unsafe { cstr(fields) };
    let f: Vec<&str> = fields.split('\t').collect();
    let get = |i: usize| f.get(i).copied().unwrap_or("");
    let now_unix = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    };
    let component_inputs = |base: usize| ComponentUpdateInputs {
        is_component_update_disabled: get(base) == "1",
        allow_switch_present: get(base + 1) == "1",
        enable_updater: get(base + 2) != "0",
        is_mac: cfg!(target_os = "macos"),
    };
    let text = with_integration(|integration| -> String {
        match event.as_str() {
            "drm" => {
                let o = integration.host_drm_request(std::path::Path::new(get(0)), get(1));
                let (action, id) = match o.action {
                    DrmAction::PlayPendingCdmActivation => ("play-pending-cdm", 0),
                    DrmAction::ShowOptInPrompt { prompt_id } => ("show-opt-in-prompt", prompt_id),
                    DrmAction::Blocked => ("blocked", 0),
                };
                format!(
                    "action\t{action}\ngate\t{}\nid\t{id}\n",
                    host_gate_label(o.gate)
                )
            }
            "pdf" => {
                let w: f32 = get(1).parse().unwrap_or(0.0);
                let h: f32 = get(2).parse().unwrap_or(0.0);
                let o = integration.host_pdf_preview(get(0), w, h);
                match o.action {
                    PdfPreviewAction::RenderBitmapPendingHost { width, height } => format!(
                        "action\trender-bitmap-pending-host\ngate\t{}\nwidth\t{width}\nheight\t{height}\n",
                        host_gate_label(o.gate)
                    ),
                    PdfPreviewAction::RejectedInvalidInput => format!(
                        "action\trejected-invalid-input\ngate\t{}\n",
                        host_gate_label(o.gate)
                    ),
                }
            }
            "threat" => {
                let safety: Vec<i32> = get(1)
                    .split(',')
                    .filter_map(|v| v.trim().parse().ok())
                    .collect();
                let sb: i32 = get(2).parse().unwrap_or(999);
                let o = integration.host_threat_report(get(0), &safety, sb);
                let action = match o.action {
                    crate::link_bridges::ThreatAction::Allow => "allow",
                    crate::link_bridges::ThreatAction::Block => "block",
                    crate::link_bridges::ThreatAction::UnknownNeverSafe => "unknown-never-safe",
                };
                format!(
                    "action\t{action}\ngate\t{}\nid\t{}\n",
                    host_gate_label(o.gate),
                    o.warning_id.unwrap_or(0)
                )
            }
            "ack-threat" => {
                let ok = integration.host_ack_threat(get(0).parse().unwrap_or(0));
                format!("action\tack\ngate\tPendingHost\nok\t{}\n", ok as i32)
            }
            "wallet" => {
                let accounts: Vec<String> =
                    get(1).split(',').map(|a| a.trim().to_string()).collect();
                let o = integration.host_wallet_request(get(0), &accounts);
                let (action, id) = match o.action {
                    WalletAction::ShowWalletPrompt { request_id } => {
                        ("show-wallet-prompt", request_id)
                    }
                    WalletAction::RejectOrigin => ("reject-origin", 0),
                };
                format!(
                    "action\t{action}\ngate\t{}\nid\t{id}\naccepted\t{}\naccounts\t{}\n",
                    host_gate_label(o.gate),
                    o.accepted as i32,
                    o.sanitized_account_count
                )
            }
            "permission-grant" => {
                let idx: usize = get(2).parse().unwrap_or(usize::MAX);
                match integration.host_permission_grant(get(0), get(1), idx, now_unix()) {
                    Some(expiry) => {
                        let label = match expiry {
                            crate::data_stage4::LifetimeExpiry::PageClose => {
                                "page-close".to_string()
                            }
                            crate::data_stage4::LifetimeExpiry::Forever => "forever".to_string(),
                            crate::data_stage4::LifetimeExpiry::AtUnix(at) => format!("at:{at}"),
                        };
                        format!(
                            "action\tgranted\ngate\tPendingHost\nexpiry\t{label}\npersistence\tInMemoryOnlyTsvColumnMissing\n"
                        )
                    }
                    None => "action\trejected\ngate\tBlockedByDecision\n".to_string(),
                }
            }
            "permission-sweep" => {
                let removed =
                    integration.host_permission_sweep(std::path::Path::new(get(0)), now_unix());
                format!(
                    "action\tswept\ngate\tPendingHost\nremoved\t{}\n",
                    removed.len()
                )
            }
            "page-close" => {
                let n = integration.host_page_close(get(0));
                format!("action\tpage-close\ngate\tPendingHost\nremoved\t{n}\n")
            }
            "blocklist" => {
                let o = integration.host_extension_blocklist(std::path::Path::new(get(0)), get(1));
                format!(
                    "action\t{}\ngate\t{}\ndisabled\t{}\nnotices\t{}\n",
                    if o.sweep_ran { "swept" } else { "no-sweep" },
                    host_gate_label(o.gate),
                    o.disabled_ids.join(","),
                    o.notices.len()
                )
            }
            "ack-extension" => {
                let ok = integration.host_ack_extension_notice(get(0));
                format!("action\tack\ngate\tPendingHost\nok\t{}\n", ok as i32)
            }
            "component-schedule" => {
                let now: i64 = get(0).parse().unwrap_or_else(|_| now_unix());
                let interval: i64 = get(1).parse().unwrap_or(0);
                let o = integration.host_component_schedule(now, interval, component_inputs(2));
                let action = match o.action {
                    ComponentScheduleAction::Scheduled => "scheduled",
                    ComponentScheduleAction::DisabledByDecision => "disabled-by-decision",
                    ComponentScheduleAction::RejectedInvalidInterval => "rejected-invalid-interval",
                };
                format!(
                    "action\t{action}\ngate\t{}\nnext_due\t{}\nmay_run\t{}\n",
                    host_gate_label(o.gate),
                    o.next_due_unix.unwrap_or(0),
                    o.may_run as i32
                )
            }
            "component-tick" => {
                let now: i64 = get(0).parse().unwrap_or_else(|_| now_unix());
                let o = integration.host_component_tick(now, component_inputs(1));
                let (action, next) = match o.action {
                    ComponentTickAction::DuePendingOwnServiceFetch => {
                        ("due-pending-own-service-fetch", 0)
                    }
                    ComponentTickAction::NotDue { next_due_unix } => ("not-due", next_due_unix),
                    ComponentTickAction::NotScheduled => ("not-scheduled", 0),
                    ComponentTickAction::DisabledByDecision => ("disabled-by-decision", 0),
                };
                format!(
                    "action\t{action}\ngate\t{}\nnext_due\t{next}\n",
                    host_gate_label(o.gate)
                )
            }
            "private-pref" => {
                let (o, applied) = integration.host_private_pref_write(
                    std::path::Path::new(get(0)),
                    get(1),
                    get(2),
                );
                let action = match o.action {
                    PrivatePrefAction::PersistPendingHost => "persist-applied",
                    PrivatePrefAction::SessionOnly => "session-only",
                    PrivatePrefAction::RejectedEmptyName => "rejected-empty-name",
                };
                format!(
                    "action\t{action}\ngate\t{}\npersists\t{}\napplied\t{applied}\n",
                    host_gate_label(o.gate),
                    o.persists_to_disk as i32
                )
            }
            "psst" => {
                let o = integration.host_psst_page(std::path::Path::new(get(0)), get(1));
                let action = match o.action {
                    PsstPageAction::ExecuteInPagePendingHost => "execute-in-page",
                    PsstPageAction::AlreadyPending => "already-pending",
                    PsstPageAction::MissingScriptsBlocked => "missing-scripts-blocked",
                    PsstPageAction::NoMatchingRules => "no-matching-rules",
                };
                let mut text = format!(
                    "action\t{action}\ngate\t{}\nsteps\t{}\nalready_pending\t{}\nmissing\t{}\n",
                    host_gate_label(o.gate),
                    o.new_steps.len(),
                    o.already_pending,
                    o.missing_script_rules.join(",")
                );
                for step in &o.new_steps {
                    // سكربتا user/policy بترميز طولي صريح
                    // حتى لا يكسر تاب/سطر داخل السكربت
                    // بروتوكول TSV.
                    text.push_str(&format!(
                        "psst_step\t{}\t{}\t{}\t{}\n",
                        step.rule_name.replace(['\t', '\n'], " "),
                        step.version,
                        step.user_script.len(),
                        step.policy_script.len()
                    ));
                    text.push_str(&step.user_script);
                    text.push_str(&step.policy_script);
                    text.push('\n');
                }
                text
            }
            "ack-psst" => {
                let ok = integration.host_ack_psst(get(0), get(1), get(2).parse().unwrap_or(0));
                format!("action\tack\ngate\tPendingHost\nok\t{}\n", ok as i32)
            }
            "counts" => {
                let c = integration.host_pending_counts();
                format!(
                    "action\tcounts\ngate\tPendingHost\ndrm\t{}\nthreat\t{}\nwallet\t{}\nextension\t{}\npsst\t{}\npref_writes\t{}\ncomponent_next_due\t{}\n",
                    c.drm_prompts,
                    c.threat_warnings,
                    c.wallet_requests,
                    c.extension_notices,
                    c.psst_steps,
                    c.persistent_pref_writes,
                    c.component_next_due_unix.unwrap_or(0)
                )
            }
            _ => "action\tunknown-event\ngate\tBlockedByDecision\n".to_string(),
        }
    });
    unsafe { write_out(&text, out, cap) }
}

// ---------- TEAM11: محفظة حية + حدود بوابات ----------
//
// خرج JS مخصص يملكه Rust ويحرره المضيف بـ
// `onyx_link_free(ptr, len)`، وmeta TSV ثابتة
// المفاتيح في بفر المضيف. كلمة مرور فتح المحفظة
// تمر في `onyx_wallet_resolve` وحده ولا تُسجَّل
// ولا تدخل meta أبدًا.

/// WSRR-04: خطاف `ONYX_PROXY_SERVER` (محاكاة متجر
/// محلية) مشحون في الثنائي، فلا يكفي اتفاق «اختبار
/// فقط»: لا يُقبل إلا وكيل loopback صريح الشكل،
/// وغيره يُرفض فلا يصير `--proxy-server` أبدًا.
/// المقبول: `[http|https|socks5://]host:port[/]`
/// حيث host هو `localhost` (بنقطة أخيرة اختيارية)
/// أو IPv4 في 127.0.0.0/8 أو `[::1]`، ومنفذ رقمي
/// 1..=65535 إلزامي. المرفوض: userinfo، مسار/
/// استعلام/جزء، قوائم وكلاء وقواعد لكل مخطط
/// (`;`/`,`/`=` في القيمة)، مسافات/تحكم، مضيف
/// خارجي أو اسم غير localhost، ومنفذ غائب/فاسد.
/// القرار Rust مختبَر؛ المضيف C++ يمرر القيمة هنا
/// قبل أي مفتاح ويسجل القبول/الرفض بلا القيمة.
pub(super) fn proxy_server_loopback_allowed(value: &str) -> bool {
    if value.is_empty()
        || value.chars().any(|c| c.is_whitespace() || c.is_control())
        || value.contains([';', ',', '=', '@', '?', '#', '\\'])
    {
        return false;
    }
    let rest = match value.split_once("://") {
        Some((scheme, rest)) => {
            if !matches!(
                scheme.to_ascii_lowercase().as_str(),
                "http" | "https" | "socks5"
            ) {
                return false;
            }
            rest
        }
        None => value,
    };
    // لا مسار إلا شرطة أخيرة وحيدة اختيارية.
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if authority.is_empty() || authority.contains('/') {
        return false;
    }
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let Some((h, p)) = v6.split_once("]:") else {
            return false;
        };
        (h, p)
    } else {
        let Some((h, p)) = authority.rsplit_once(':') else {
            return false;
        };
        (h, p)
    };
    if port.is_empty()
        || !port.bytes().all(|b| b.is_ascii_digit())
        || port.parse::<u32>().map_or(true, |v| v == 0 || v > 65535)
    {
        return false;
    }
    let host = host.strip_suffix('.').unwrap_or(host);
    if host.eq_ignore_ascii_case("localhost") || host == "::1" {
        return true;
    }
    // IPv4 loopback 127.0.0.0/8 بصيغة عشرية صريحة؛
    // صيغ مختصرة (127.1) وأعداد بلا نقاط تُرفض.
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4
        && parts[0] == "127"
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && p.parse::<u32>().is_ok_and(|v| v <= 255)
                && (p.len() == 1 || !p.starts_with('0'))
        })
}

/// WSFR-06: خطاف `ONYX_IGNORE_CERT_ERRORS` مشحون
/// وكان يعمل بمجرد وجود المتغير (حتى «0») فيصير
/// `--ignore-certificate-errors` لأي تصفح. الآن
/// قرار Rust: لا يعمل إلا بقيمة «1» حرفيًا ومع
/// وكيل محاكاة loopback مقبول بقرار WSRR-04 نفسه
/// في الوقت نفسه — أي سياق محاكاة محلي معلن، لا
/// تصفح مستخدم عادي ولا وكيل خارجي. يبقى خطافًا
/// مشحونًا بحد معلن: من يضبط المتغيرين عمدًا على
/// جهازه يفعّله؛ إزالته كليًا قرار مالك المضيف
/// لأن مجس المحاكاة يحتاجه بشهادة ذاتية محلية.
pub(super) fn ignore_cert_errors_allowed(value: &str, proxy: &str) -> bool {
    value == "1" && proxy_server_loopback_allowed(proxy)
}

/// FFI المضيف لقرار WSFR-06: 1 مسموح، 0 مرفوض
/// (ومنها null/فارغ/«0»/وكيل غير loopback).
#[no_mangle]
pub unsafe extern "C" fn onyx_ignore_cert_errors_allowed(
    value: *const c_char,
    proxy: *const c_char,
) -> c_int {
    let value = unsafe { cstr(value) };
    let proxy = unsafe { cstr(proxy) };
    i32::from(ignore_cert_errors_allowed(&value, &proxy))
}

/// FFI المضيف لقرار WSRR-04: 1 وكيل loopback مقبول،
/// 0 مرفوض (ومنها null/فارغ) فلا مفتاح وكيل.
#[no_mangle]
pub unsafe extern "C" fn onyx_proxy_server_allowed(value: *const c_char) -> c_int {
    let value = unsafe { cstr(value) };
    i32::from(proxy_server_loopback_allowed(&value))
}
