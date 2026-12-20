//! تضمين الأيقونة المعتمدة + معلومات الإصدار + manifest في
//! setup.exe على ويندوز (TEAM29). بلا تبعيات: rc.exe (MSVC) أو
//! windres (GNU) إن وُجدا؛ غيابهما تحذير صريح لا فشل صامت، وفحص
//! CI يتحقق من أيقونة الملف الناتج ويفشل إن غابت.

use std::path::PathBuf;
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(out) = Command::new("where").arg("rc.exe").output() {
        if out.status.success() {
            if let Some(first) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(first.trim());
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(sdk) = std::env::var("WindowsSdkDir") {
        roots.push(PathBuf::from(sdk).join("bin"));
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(pf) = std::env::var(var) {
            roots.push(
                PathBuf::from(pf)
                    .join("Windows Kits")
                    .join("10")
                    .join("bin"),
            );
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    for root in roots {
        candidates.push(root.join("x64").join("rc.exe"));
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.flatten() {
                candidates.push(entry.path().join("x64").join("rc.exe"));
            }
        }
    }
    candidates.sort();
    candidates.into_iter().rev().find(|p| p.is_file())
}

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rerun-if-changed=windows/onyx-rust-icon.ico");
    println!("cargo:rerun-if-changed=windows/onyx-rust-setup.manifest");
    println!("cargo:rerun-if-changed=build.rs");
    if !target.contains("windows") {
        return;
    }
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("windows").join("onyx-rust-icon.ico");
    let app_manifest = manifest_dir
        .join("windows")
        .join("onyx-rust-setup.manifest");
    if !icon.is_file() {
        println!(
            "cargo:warning=approved icon missing at {}; setup.exe will have no icon",
            icon.display()
        );
        return;
    }
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".into());
    let mut parts: Vec<&str> = version.split('.').collect();
    while parts.len() < 4 {
        parts.push("0");
    }
    let comma = parts[..4].join(",");
    let dotted = parts[..4].join(".");
    // مسارات بفواصل أمامية ومهربّة لملف .rc.
    let icon_rc = icon.to_string_lossy().replace('\\', "/");
    let manifest_rc = app_manifest.to_string_lossy().replace('\\', "/");
    let mut rc = format!(
        "1 ICON \"{icon_rc}\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {comma}\n\
         PRODUCTVERSION {comma}\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
         \x20   BLOCK \"StringFileInfo\"\n\
         \x20   BEGIN\n\
         \x20       BLOCK \"040904b0\"\n\
         \x20       BEGIN\n\
         \x20           VALUE \"CompanyName\", \"ONYX\"\n\
         \x20           VALUE \"FileDescription\", \"ONYX RUST Setup\"\n\
         \x20           VALUE \"FileVersion\", \"{dotted}\"\n\
         \x20           VALUE \"InternalName\", \"OnyxRustSetup\"\n\
         \x20           VALUE \"OriginalFilename\", \"OnyxRustSetup.exe\"\n\
         \x20           VALUE \"ProductName\", \"ONYX RUST\"\n\
         \x20           VALUE \"ProductVersion\", \"{dotted}\"\n\
         \x20       END\n\
         \x20   END\n\
         \x20   BLOCK \"VarFileInfo\"\n\
         \x20   BEGIN\n\
         \x20       VALUE \"Translation\", 0x409, 1200\n\
         \x20   END\n\
         END\n"
    );
    if app_manifest.is_file() {
        // RT_MANIFEST=24, CREATEPROCESS_MANIFEST_RESOURCE_ID=1, asInvoker.
        rc.push_str(&format!("1 24 \"{manifest_rc}\"\n"));
    }
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("onyx-rust-setup.rc");
    if let Err(e) = std::fs::write(&rc_path, &rc) {
        println!("cargo:warning=cannot write {}: {e}", rc_path.display());
        return;
    }
    if target.contains("gnu") {
        let res_obj = out_dir.join("onyx-rust-setup-res.o");
        for tool in ["x86_64-w64-mingw32-windres", "windres"] {
            let status = Command::new(tool)
                .arg(&rc_path)
                .arg("-O")
                .arg("coff")
                .arg("-o")
                .arg(&res_obj)
                .status();
            if let Ok(s) = status {
                if s.success() {
                    println!("cargo:rustc-link-arg={}", res_obj.display());
                    return;
                }
            }
        }
        println!("cargo:warning=windres not found/failed; setup.exe will have no embedded icon");
    } else {
        match find_rc_exe() {
            Some(rc_exe) => {
                let res = out_dir.join("onyx-rust-setup.res");
                let status = Command::new(&rc_exe)
                    .arg("/nologo")
                    .arg(format!("/fo{}", res.display()))
                    .arg(&rc_path)
                    .status();
                match status {
                    Ok(s) if s.success() => {
                        println!("cargo:rustc-link-arg={}", res.display());
                    }
                    other => {
                        println!(
                            "cargo:warning=rc.exe failed ({other:?}); setup.exe will have no embedded icon"
                        );
                    }
                }
            }
            None => {
                println!("cargo:warning=rc.exe not found; setup.exe will have no embedded icon");
            }
        }
    }
}
