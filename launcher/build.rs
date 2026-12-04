//! Puts the icon and the version details (what Explorer shows under Properties > Details) into
//! TenEight.exe. Needs rc.exe from the Windows SDK; without it the exe is built without them.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=res/teneight.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe (Windows SDK) not found: TenEight.exe gets no icon or version details");
        return;
    };
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let icon = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("res").join("teneight.ico");
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let mut parts = version.split(['.', '-']).map(|p| p.parse::<u16>().unwrap_or(0));
    let (a, b, c) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));

    let script = format!(
        r#"1 ICON "{icon}"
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
      VALUE "FileDescription", "TenEight - go on duty"
      VALUE "FileVersion", "v{version}"
      VALUE "InternalName", "TenEight"
      VALUE "LegalCopyright", "GPL-3.0-or-later"
      VALUE "OriginalFilename", "TenEight.exe"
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
        icon = icon.display().to_string().replace('\\', "\\\\"),
    );
    let rc_file = out.join("teneight.rc");
    let res_file = out.join("teneight.res");
    fs::write(&rc_file, script).unwrap();
    let ok = Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        println!("cargo:rustc-link-arg-bins={}", res_file.display());
    } else {
        println!("cargo:warning=rc.exe failed: TenEight.exe gets no icon or version details");
    }
}

/// The newest x64 rc.exe in the Windows 10/11 SDK.
fn find_rc() -> Option<PathBuf> {
    let roots = [
        env::var("ProgramFiles(x86)").ok().map(PathBuf::from),
        env::var("ProgramFiles").ok().map(PathBuf::from),
    ];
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
