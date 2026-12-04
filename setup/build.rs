//! Packs the release into the setup program and gives it its icon, version details and manifest.
//!
//! TENEIGHT_PAYLOAD names the folder to pack (build.ps1 sets it to dist\ten_eight); every file in
//! it ends up inside TenEight-Setup.exe. Without it the setup builds empty and says so when run.
//! The icon and the rest need rc.exe from the Windows SDK; without it they're left out.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-env-changed=TENEIGHT_PAYLOAD");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    payload(&out);
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        resources(&out);
    }
}

fn payload(out: &Path) {
    let mut code = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    if let Some(dir) = env::var_os("TENEIGHT_PAYLOAD").map(PathBuf::from) {
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut files = Vec::new();
        walk(&dir, &mut files);
        files.sort();
        for f in files {
            println!("cargo:rerun-if-changed={}", f.display());
            let rel = f.strip_prefix(&dir).unwrap().to_string_lossy().replace('/', "\\");
            let abs = f.canonicalize().unwrap_or(f.clone());
            code.push_str(&format!("    ({rel:?}, include_bytes!({:?})),\n", abs.display().to_string()));
        }
    }
    code.push_str("];\n");
    fs::write(out.join("payload.rs"), code).unwrap();
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap_or_else(|e| panic!("TENEIGHT_PAYLOAD {}: {e}", dir.display())).flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

fn resources(out: &Path) {
    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe (Windows SDK) not found: TenEight-Setup.exe gets no icon or version details");
        return;
    };
    let icon = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("..").join("launcher").join("res").join("teneight.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let mut parts = version.split(['.', '-']).map(|p| p.parse::<u16>().unwrap_or(0));
    let (a, b, c) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));

    // Runs as the user (it asks for nothing more), and uses the newer look for the text boxes.
    let manifest = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity type="win32" name="TenEight.Setup" version="{a}.{b}.{c}.0"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security>
  </trustInfo>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
</assembly>
"#
    );
    let manifest_file = out.join("setup.manifest");
    fs::write(&manifest_file, manifest).unwrap();
    let esc = |p: &Path| p.display().to_string().replace('\\', "\\\\");
    let script = format!(
        r#"1 ICON "{icon}"
1 24 "{manifest}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEFLAGSMASK 0x3f
FILEFLAGS 0x0
FILEOS 0x40004
FILETYPE 0x1
FILESUBTYPE 0x0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "TenEight"
      VALUE "FileDescription", "TenEight Setup"
      VALUE "FileVersion", "v{version}"
      VALUE "InternalName", "TenEight-Setup"
      VALUE "LegalCopyright", "GPL-3.0-or-later"
      VALUE "OriginalFilename", "TenEight-Setup.exe"
      VALUE "ProductName", "TenEight"
      VALUE "ProductVersion", "v{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        icon = esc(&icon),
        manifest = esc(&manifest_file),
    );
    let rc_file = out.join("setup.rc");
    let res_file = out.join("setup.res");
    fs::write(&rc_file, script).unwrap();
    let ok = Command::new(&rc).arg("/nologo").arg("/fo").arg(&res_file).arg(&rc_file).status().is_ok_and(|s| s.success());
    if ok {
        println!("cargo:rustc-link-arg-bins={}", res_file.display());
        // The manifest is in the resources; the linker shouldn't add one of its own.
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
    } else {
        println!("cargo:warning=rc.exe failed: TenEight-Setup.exe gets no icon or version details");
    }
}

/// The newest x64 rc.exe in the Windows 10/11 SDK.
fn find_rc() -> Option<PathBuf> {
    let roots = [env::var("ProgramFiles(x86)").ok().map(PathBuf::from), env::var("ProgramFiles").ok().map(PathBuf::from)];
    let mut found: Vec<PathBuf> = Vec::new();
    for root in roots.into_iter().flatten() {
        let bin = root.join("Windows Kits").join("10").join("bin");
        let Ok(dirs) = fs::read_dir(&bin) else { continue };
        for d in dirs.flatten() {
            let rc = d.path().join("x64").join("rc.exe");
            if rc.is_file() {
                found.push(rc);
            }
        }
    }
    found.sort();
    found.pop()
}
