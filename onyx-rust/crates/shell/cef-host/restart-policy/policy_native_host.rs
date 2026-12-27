//! ONYX RUST policy native-messaging host (distribution proof).
//! Browser-mediated stdio channel: 4-byte little-endian length +
//! UTF-8 JSON, per Chrome Native Messaging. No port, no token.
//! Decisions come from tab_policy.rs verbatim. The caller origin
//! argument must match our fixed internal extension id; anything
//! else exits before reading a message.
use std::io::{Read, Write};

#[path = "tab_policy.rs"]
mod policy;
use policy::{decide, Decision, SystemState, TabState};

const EXPECTED_ORIGIN: &str =
    "chrome-extension://hplmccngedoplfciohaiimeaibooebbm/";

fn log_line(msg: &str) {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true).append(true)
                .open(dir.join("policy-native.log"))
            {
                let _ = writeln!(f, "{}", msg);
            }
        }
    }
}

#[cfg(windows)]
fn mem_used_percent_real() -> u8 {
    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }
    extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok == 0 || status.ull_total_phys == 0 {
        return 0;
    }
    (((status.ull_total_phys - status.ull_avail_phys) * 100) / status.ull_total_phys) as u8
}

#[cfg(not(windows))]
fn mem_used_percent_real() -> u8 {
    let info = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut total = 0u64;
    let mut avail = 0u64;
    for line in info.lines() {
        if let Some(v) = line.strip_prefix("MemTotal:") {
            total = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        }
        if let Some(v) = line.strip_prefix("MemAvailable:") {
            avail = v.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
        }
    }
    if total == 0 {
        return 0;
    }
    (((total - avail) * 100) / total) as u8
}

// Minimal JSON field extraction for our own fixed schema (no deps).
fn get_bool(obj: &str, key: &str) -> bool {
    let pat = format!("\"{}\":", key);
    match obj.find(&pat) {
        Some(i) => obj[i + pat.len()..].trim_start().starts_with("true"),
        None => false,
    }
}
fn get_u64(obj: &str, key: &str) -> u64 {
    let pat = format!("\"{}\":", key);
    match obj.find(&pat) {
        Some(i) => {
            let rest = obj[i + pat.len()..].trim_start();
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse().unwrap_or(0)
        }
        None => 0,
    }
}

fn handle(body: &str) -> String {
    let real = mem_used_percent_real();
    let (used, source) = match std::env::var("ONYX_POLICY_MEM_OVERRIDE") {
        Ok(v) if !v.is_empty() => (v.parse::<u8>().unwrap_or(real), "override"),
        #[cfg(windows)]
        _ => (real, "global-memory-status-ex"),
        #[cfg(not(windows))]
        _ => (real, "proc-meminfo"),
    };
    let system = SystemState { memory_used_percent: used };
    let mut out = String::from("{\"memory_used_percent\":");
    out.push_str(&used.to_string());
    out.push_str(",\"memory_real_percent\":");
    out.push_str(&real.to_string());
    out.push_str(",\"memory_source\":\"");
    out.push_str(source);
    out.push_str("\",\"decisions\":[");
    let mut first = true;
    // Split top-level objects of the "tabs" array by "},{" boundaries.
    if let Some(start) = body.find('[') {
        let arr = &body[start..];
        for chunk in arr.split("},{") {
            if !chunk.contains("\"id\":") {
                continue;
            }
            let tab = TabState {
                visible: get_bool(chunk, "visible"),
                active: get_bool(chunk, "active"),
                pinned: get_bool(chunk, "pinned"),
                audible: get_bool(chunk, "audible"),
                unsaved_form: get_bool(chunk, "unsaved_form"),
                download_active: get_bool(chunk, "download_active"),
                idle_secs: get_u64(chunk, "idle_secs"),
                revisit_count: get_u64(chunk, "revisit_count") as u32,
            };
            let d = decide(&tab, &system);
            let name = match d {
                Decision::Keep => "Keep",
                Decision::Freeze => "Freeze",
                Decision::Discard => "Discard",
            };
            if !first {
                out.push(',');
            }
            first = false;
            out.push_str(&format!(
                "{{\"id\":{},\"decision\":\"{}\"}}",
                get_u64(chunk, "id"),
                name
            ));
            log_line(&format!(
                "DECIDE id={} idle={} revisit={} active={} pinned={} audible={} form={} dl={} mem={} -> {}",
                get_u64(chunk, "id"), tab.idle_secs, tab.revisit_count, tab.active,
                tab.pinned, tab.audible, tab.unsaved_form, tab.download_active, used, name
            ));
        }
    }
    out.push_str("]}");
    out
}

fn main() {
    let origin = std::env::args().nth(1).unwrap_or_default();
    if origin != EXPECTED_ORIGIN {
        log_line(&format!("REJECT origin={}", origin));
        std::process::exit(3);
    }
    log_line(&format!("NM_START origin={}", origin));
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut input = stdin.lock();
    let mut output = stdout.lock();
    loop {
        let mut len_buf = [0u8; 4];
        if input.read_exact(&mut len_buf).is_err() {
            log_line("NM_EOF");
            break;
        }
        let len = u32::from_le_bytes(len_buf) as usize;
        if len == 0 || len > 1_000_000 {
            log_line(&format!("REJECT bad_len={}", len));
            break;
        }
        let mut body = vec![0u8; len];
        if input.read_exact(&mut body).is_err() {
            log_line("NM_TRUNCATED");
            break;
        }
        let text = String::from_utf8_lossy(&body).to_string();
        log_line(&format!("NM_REQUEST bytes={}", len));
        let resp = handle(&text);
        let bytes = resp.as_bytes();
        let _ = output.write_all(&(bytes.len() as u32).to_le_bytes());
        let _ = output.write_all(bytes);
        let _ = output.flush();
        log_line(&format!("NM_RESPONSE bytes={}", bytes.len()));
    }
}
