use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let release_dir = manifest_dir.join("..").join("target").join("release");

    for bin in ["agent-service.exe", "agent-helper.exe"] {
        let src = release_dir.join(bin);
        let dst = out_dir.join(bin);
        println!("cargo:rerun-if-changed={}", src.display());
        if src.exists() {
            fs::copy(&src, &dst).expect("copy release binary into OUT_DIR");
        } else {
            // Allow `cargo test --workspace` to compile before release binaries are built.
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
        let icon_rc = icon_path
            .display()
            .to_string()
            .trim_start_matches(r"\\?\")
            .replace('\\', "\\\\");
        let rc_file = out_dir.join("leash_installer.rc");
        let res_file = out_dir.join("leash_installer.res");
        let rc = format!(
            r#"1 ICON "{icon_rc}"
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
        if let Some(rc_exe) = find_rc_exe() {
            let status = Command::new(&rc_exe)
                .args(["/nologo", "/fo"])
                .arg(&res_file)
                .arg(&rc_file)
                .status()
                .expect("invoke rc.exe");
            assert!(status.success(), "rc.exe failed with {status}");
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(out) = Command::new("where.exe").arg("rc.exe").output() {
        if out.status.success() {
            if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(line.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = fs::read_dir(kits) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.exists())
            .collect();
        versions.sort();
        return versions.pop();
    }
    None
}
