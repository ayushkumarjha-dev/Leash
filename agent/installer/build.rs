use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn installer_manifest(exec_level: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="2.1.0.0" processorArchitecture="*" name="Leash.Installer" type="win32"/>
  <description>Leash Installer</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="{exec_level}" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
    </application>
  </compatibility>
</assembly>
"#
    )
}

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let release_dir = manifest_dir.join("..").join("target").join("release");
    let is_release = env::var("PROFILE").as_deref() == Ok("release");

    for bin in ["agent-service.exe", "agent-helper.exe"] {
        let src = release_dir.join(bin);
        let dst = out_dir.join(bin);
        println!("cargo:rerun-if-changed={}", src.display());
        if src.is_file() {
            let len = fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
            if is_release && len == 0 {
                panic!(
                    "Embedded binary '{}' is empty; refusing release installer build.",
                    src.display()
                );
            }
            fs::copy(&src, &dst).expect("copy release binary into OUT_DIR");
        } else if is_release {
            panic!(
                "Embedded binary '{}' is missing; build agent-service and agent-helper in release mode before building the release installer.",
                src.display()
            );
        } else {
            println!(
                "cargo:warning=Embedded binary '{}' not found; writing empty debug placeholder.",
                src.display()
            );
            fs::write(&dst, b"").expect("write placeholder binary");
        }
    }

    let icon_path = manifest_dir
        .join("..")
        .join("assets")
        .join("leash.ico")
        .canonicalize()
        .expect("assets/leash.ico must exist");
    println!("cargo:rerun-if-changed={}", icon_path.display());

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon_rc = escape_rc_path(&icon_path);
        // Debug builds embed `asInvoker` so non-elevated `cargo test` can run unit tests;
        // release builds strictly require Administrator (`requireAdministrator`).
        let exec_level = if is_release {
            "requireAdministrator"
        } else {
            "asInvoker"
        };
        if !is_release {
            println!(
                "cargo:warning=Debug installer manifest uses asInvoker so unit tests can run without UAC; release builds embed requireAdministrator."
            );
        }
        let manifest_file = out_dir.join("leash_installer.manifest");
        fs::write(&manifest_file, installer_manifest(exec_level)).expect("write installer manifest");
        let manifest_rc = escape_rc_path(&manifest_file);

        let rc_file = out_dir.join("leash_installer.rc");
        let res_file = out_dir.join("leash_installer.res");
        let rc = format!(
            r#"1 ICON "{icon_rc}"
1 24 "{manifest_rc}"
1 VERSIONINFO
FILEVERSION 2,1,0,0
PRODUCTVERSION 2,1,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "Leash"
            VALUE "FileDescription", "Leash Setup"
            VALUE "FileVersion", "2.1.0"
            VALUE "InternalName", "Leash-Setup"
            VALUE "OriginalFilename", "Leash-Setup.exe"
            VALUE "ProductName", "Leash Installer"
            VALUE "ProductVersion", "2.1.0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
        );
        fs::write(&rc_file, rc).expect("write rc file");
        match find_rc_exe() {
            Some(rc_exe) => {
                let status = Command::new(&rc_exe)
                    .args(["/nologo", "/fo"])
                    .arg(&res_file)
                    .arg(&rc_file)
                    .status()
                    .expect("invoke rc.exe");
                assert!(status.success(), "rc.exe failed with {status}");
                println!("cargo:rustc-link-arg-bins={}", res_file.display());
            }
            None if is_release => {
                panic!("Windows SDK rc.exe not found; refusing to build release installer without icon, VERSIONINFO, and RT_MANIFEST.");
            }
            None => {
                println!("cargo:warning=Windows SDK rc.exe not found; skipping icon, VERSIONINFO, and RT_MANIFEST in debug build.");
            }
        }
    }
}

fn escape_rc_path(path: &PathBuf) -> String {
    path.display()
        .to_string()
        .trim_start_matches(r"\\?\")
        .replace('\\', "\\\\")
}

fn find_rc_exe() -> Option<PathBuf> {
    let arch_dir = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };

    // Prefer explicit Windows SDK installation directories over PATH lookup.
    let mut sdk_roots = vec![PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin")];
    if let Ok(pf_x86) = env::var("ProgramFiles(x86)") {
        let candidate = PathBuf::from(pf_x86)
            .join("Windows Kits")
            .join("10")
            .join("bin");
        if candidate != sdk_roots[0] {
            sdk_roots.push(candidate);
        }
    }
    for kits in sdk_roots {
        if let Ok(entries) = fs::read_dir(kits) {
            let mut versions: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path().join(arch_dir).join("rc.exe"))
                .filter(|p| p.is_file())
                .collect();
            versions.sort();
            if let Some(found) = versions.pop() {
                return Some(found);
            }
        }
    }

    // Fallback: scan PATH in-process (never spawn bare `where.exe`).
    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
