//! ONYX RUST policy daemon (wiring proof, 2026-12-26).
//! Serves decisions from the real policy core (tab_policy.rs, included
//! verbatim) to the internal no-UI extension over loopback HTTP.
//!
//! Channel choice (documented in POLICY-WIRING-AR.md): loopback-only
//! HTTP + per-run token for this proof; Native Messaging is the
//! product-grade channel (browser-mediated, pinned extension origin)
//! once extension distribution/identity is settled. No external
//! interface is ever bound; unauthenticated requests get 403.

use std::io::{Read, Write};
use std::net::TcpListener;

#[path = "tab_policy.rs"]
mod policy;
use policy::{decide, Decision, SystemState, TabState};

/// Real system memory pressure, percent used. Linux reads
/// /proc/meminfo; Windows calls GlobalMemoryStatusEx via FFI
/// (kernel32, no external crates). Returns 0 only if the OS
/// reading itself fails.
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
            eprintln!(
                "DECIDE id={} idle={} revisit={} active={} pinned={} audible={} form={} dl={} mem={} -> {}",
                get_u64(chunk, "id"), tab.idle_secs, tab.revisit_count, tab.active,
                tab.pinned, tab.audible, tab.unsaved_form, tab.download_active, used, name
            );
        }
    }
    out.push_str("]}");
    out
}

fn main() {
    let token = std::env::var("ONYX_POLICY_TOKEN").unwrap_or_default();
    assert!(!token.is_empty(), "ONYX_POLICY_TOKEN required");
    let listener = TcpListener::bind("127.0.0.1:8932").expect("bind loopback");
    eprintln!("POLICY_DAEMON_READY 127.0.0.1:8932");
    for stream in listener.incoming() {
        let mut s = match stream {
            Ok(s) => s,
            Err(_) => continue,
        };
        let mut buf = String::new();
        let mut tmp = [0u8; 8192];
        // Read headers + body (Content-Length bounded, our schema is small).
        let mut content_length = 0usize;
        loop {
            match s.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => {
                    buf.push_str(&String::from_utf8_lossy(&tmp[..n]));
                    if let Some(hend) = buf.find("\r\n\r\n") {
                        for line in buf[..hend].lines() {
                            if line.to_lowercase().starts_with("content-length:") {
                                content_length = line.split(':').nth(1)
                                    .and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                            }
                        }
                        if buf.len() - (hend + 4) >= content_length {
                            break;
                        }
                    }
                    if buf.len() > 1_000_000 {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let authed = buf.lines().any(|l| {
            l.to_lowercase().starts_with("x-onyx-token:")
                && l.split(':').nth(1).map(|v| v.trim()) == Some(token.as_str())
        });
        let (status, payload) = if !authed {
            eprintln!("REJECT unauthenticated request");
            ("403 Forbidden", "{\"error\":\"forbidden\"}".to_string())
        } else if buf.starts_with("POST /decide") {
            let body = buf.split("\r\n\r\n").nth(1).unwrap_or("");
            ("200 OK", handle(body))
        } else if buf.starts_with("GET /health") {
            ("200 OK", "{\"ok\":true}".to_string())
        } else {
            ("404 Not Found", "{\"error\":\"not found\"}".to_string())
        };
        let resp = format!(
            "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            status,
            payload.len(),
            payload
        );
        let _ = s.write_all(resp.as_bytes());
    }
}
