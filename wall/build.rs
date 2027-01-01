//! Resource + YY-Thunks wiring for the Wall executable.
//!
//! The icon, the PerMonitorV2 manifest and the VERSIONINFO block are compiled from a
//! generated `.rc` with the Windows SDK's `rc.exe` (same idea as PanDaPE-Maker). A build
//! machine without `rc.exe` still produces a working executable, just without the icon and
//! version block.
//!
//! `YY_THUNKS_OBJ` (set by `wall-release.yml` to `YY_Thunks_for_WinXP.obj`) is passed to
//! `link.exe`; CI's linker wrapper moves it ahead of every system import library so its
//! `__imp_*` definitions win, and stamps the 5.01 / 5.02 subsystem version after linking.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.0.0.0" name="PanDaTech.PanDaSysOSC.Wall" type="win32" processorArchitecture="*"/>
  <description>PanDaSys Deployment Background</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v2">
    <security>
      <requestedPrivileges xmlns="urn:schemas-microsoft-com:asm.v3">
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2,PerMonitor</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#;

fn main() {
    println!("cargo:rerun-if-env-changed=YY_THUNKS_OBJ");
    println!("cargo:rerun-if-env-changed=WALL_VERSION");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=fonts/MiSans-Medium-Subset.ttf");
    println!("cargo:rerun-if-changed=../osc.ico");

    if env::var_os("WALL_SKIP_WINXP_LINK").is_none() {
        if let Some(obj) = env::var_os("YY_THUNKS_OBJ") {
            let path = PathBuf::from(obj);
            if path.is_file() {
                println!("cargo:rustc-link-arg={}", path.display());
                println!("cargo:rerun-if-changed={}", path.display());
            } else {
                panic!("YY_THUNKS_OBJ points at {}, which does not exist", path.display());
            }
        }
    }

    let ver = env::var("WALL_VERSION").unwrap_or_else(|_| "1.0.0.0".to_string());
    let nums: Vec<u16> = ver.split('.').map(|p| p.parse::<u16>().unwrap_or(0)).collect();
    let at = |i: usize| nums.get(i).copied().unwrap_or(0);
    let ver_nums = format!("{}, {}, {}, {}", at(0), at(1), at(2), at(3));

    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo always sets OUT_DIR"));
    fs::write(out.join("app.manifest"), MANIFEST).expect("write manifest");
    if let Ok(icon) = fs::read("../osc.ico") {
        let _ = fs::write(out.join("wall.ico"), icon);
    }

    let script = format!(
        "1 ICON \"wall.ico\"\n\
         1 24 \"app.manifest\"\n\
         \n\
         1 VERSIONINFO\n\
         FILEVERSION {ver_nums}\n\
         PRODUCTVERSION {ver_nums}\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
             BLOCK \"StringFileInfo\"\n\
             BEGIN\n\
                 BLOCK \"080404B0\"\n\
                 BEGIN\n\
                     VALUE \"CompanyName\", \"PanDaTech\"\n\
                     VALUE \"FileDescription\", \"PanDaSys Deployment Background\"\n\
                     VALUE \"FileVersion\", \"{ver}\"\n\
                     VALUE \"InternalName\", \"Wall.exe\"\n\
                     VALUE \"LegalCopyright\", \"Copyright (C) PanDaTech\"\n\
                     VALUE \"OriginalFilename\", \"Wall.exe\"\n\
                     VALUE \"ProductName\", \"PanDaSys-OSC\"\n\
                     VALUE \"ProductVersion\", \"{ver}\"\n\
                 END\n\
             END\n\
             BLOCK \"VarFileInfo\"\n\
             BEGIN\n\
                 VALUE \"Translation\", 0x0804, 1200\n\
             END\n\
         END\n",
        ver_nums = ver_nums,
        ver = ver,
    );
    fs::write(out.join("wall.rc"), script).expect("write wall.rc");

    let Some(rc) = resource_compiler() else {
        println!("cargo:warning=rc.exe was not found; icon, manifest and VERSIONINFO were skipped");
        return;
    };
    match Command::new(&rc)
        .current_dir(&out)
        .arg("/nologo")
        .arg("/fo")
        .arg("wall.res")
        .arg("wall.rc")
        .output()
    {
        Ok(output) if output.status.success() => {
            let resource = out.join("wall.res");
            if resource.is_file() {
                println!("cargo:rustc-link-arg={}", resource.display());
                println!("cargo:rustc-link-arg=/MANIFEST:NO");
            }
        }
        Ok(output) => println!(
            "cargo:warning=rc.exe failed on wall.rc: {}{}",
            String::from_utf8_lossy(&output.stdout).trim(),
            String::from_utf8_lossy(&output.stderr).trim()
        ),
        Err(error) => println!("cargo:warning={} could not be run: {error}", rc.display()),
    }
}

fn resource_compiler() -> Option<PathBuf> {
    if let Some(path) = env::var_os("RC").map(PathBuf::from) {
        if path.is_file() {
            return Some(path);
        }
    }
    if let Some(path) = env::var_os("PATH").and_then(|path| {
        env::split_paths(&path)
            .map(|d| d.join("rc.exe"))
            .find(|c| c.is_file())
    }) {
        return Some(path);
    }
    let mut found: Vec<PathBuf> = Vec::new();
    for root in ["ProgramFiles(x86)", "ProgramFiles"] {
        let Some(root) = env::var_os(root) else { continue };
        let bin = PathBuf::from(root).join("Windows Kits").join("10").join("bin");
        let Ok(versions) = fs::read_dir(bin) else { continue };
        for version in versions.flatten() {
            for arch in ["x64", "x86"] {
                let candidate = version.path().join(arch).join("rc.exe");
                if candidate.is_file() {
                    found.push(candidate);
                }
            }
        }
    }
    found.sort();
    found.pop()
}
