use std::env;
use std::fs;
use std::path::PathBuf;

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
}
