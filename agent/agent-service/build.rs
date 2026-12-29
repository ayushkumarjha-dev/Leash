use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icon_path = manifest_dir
        .join("..")
        .join("assets")
        .join("leash.ico")
        .canonicalize()
        .expect("assets/leash.ico must exist");
    let icon_rc = icon_path
        .display()
        .to_string()
        .trim_start_matches(r"\\?\")
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    println!("cargo:rerun-if-changed={}", icon_path.display());

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let rc_file = out_dir.join("leash_service.rc");
    let res_file = out_dir.join("leash_service.res");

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
            VALUE "FileDescription", "Leash Background Service"
            VALUE "FileVersion", "2.1.0"
            VALUE "InternalName", "LeashService"
            VALUE "OriginalFilename", "LeashService.exe"
            VALUE "ProductName", "Leash"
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
    compile_rc(&rc_file, &res_file);
    println!("cargo:rustc-link-arg-bins={}", res_file.display());
}

fn compile_rc(rc_file: &PathBuf, res_file: &PathBuf) {
    let rc_exe = find_rc_exe().expect("Windows SDK rc.exe not found");
    let status = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(res_file)
        .arg(rc_file)
        .status()
        .expect("invoke rc.exe");
    assert!(status.success(), "rc.exe failed with {status}");
}

fn find_rc_exe() -> Option<PathBuf> {
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = fs::read_dir(kits) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.exists())
            .collect();
        versions.sort();
        if let Some(found) = versions.pop() {
            return Some(found);
        }
    }
    let where_exe = env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join("System32").join("where.exe"))
        .filter(|p| p.is_absolute() && p.exists());
    if let Some(where_path) = where_exe {
        if let Ok(out) = Command::new(where_path).arg("rc.exe").output() {
            if out.status.success() {
                if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                    let p = PathBuf::from(line.trim());
                    if p.is_absolute() && p.exists() {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}
