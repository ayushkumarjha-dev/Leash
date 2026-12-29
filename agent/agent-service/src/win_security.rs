//! Windows security hardening primitives:
//! - DLL search path restriction (`SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`)
//! - Safe `System32` executable resolution via `GetSystemDirectoryW`
//! - Protected DACLs for `DATA_DIR` (`SY:F`, `BA:F`) and `helper.token` (`SY:F`, `BA:F`, `IU:R`)
//! - Machine-scoped DPAPI sealing (`CryptProtectData` / `CryptUnprotectData` with entropy)
//!   with backwards-compatible transparent migration of legacy plaintext secret files.

use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

pub const DPAPI_MAGIC: &[u8] = b"LSDP1\n";

/// Restricts DLL loading to `%SystemRoot%\System32` to block search-order hijacking.
#[cfg(target_os = "windows")]
pub fn enable_dll_search_hardening() {
    const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
    #[link(name = "kernel32")]
    extern "system" {
        fn SetDefaultDllDirectories(directory_flags: u32) -> i32;
    }
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn enable_dll_search_hardening() {}

/// Resolves an executable strictly under `%SystemRoot%\System32` using `GetSystemDirectoryW`.
/// Rejects bare traversal components or rooted overrides.
pub fn system32_exe(relative_name: &str) -> Result<PathBuf> {
    if relative_name.is_empty()
        || relative_name.contains("..")
        || relative_name.starts_with('\\')
        || relative_name.starts_with('/')
        || relative_name.contains(':')
    {
        anyhow::bail!("invalid System32 relative executable path");
    }

    let sys_dir = system32_dir()?;
    let candidate = sys_dir.join(relative_name);
    if !candidate.is_absolute() {
        anyhow::bail!("resolved System32 path is not absolute");
    }
    Ok(candidate)
}

#[cfg(target_os = "windows")]
fn system32_dir() -> Result<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemDirectoryW(lp_buffer: *mut u16, u_size: u32) -> u32;
    }

    let mut buf = vec![0u16; 260];
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
    if len > 0 && (len as usize) < buf.len() {
        return Ok(PathBuf::from(std::ffi::OsString::from_wide(
            &buf[..len as usize],
        )));
    }
    if len as usize >= buf.len() {
        buf.resize(len as usize + 1, 0);
        let len2 = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
        if len2 > 0 && (len2 as usize) < buf.len() {
            return Ok(PathBuf::from(std::ffi::OsString::from_wide(
                &buf[..len2 as usize],
            )));
        }
    }
    if let Ok(root) = std::env::var("SystemRoot") {
        let fallback = PathBuf::from(root).join("System32");
        if fallback.is_absolute() {
            return Ok(fallback);
        }
    }
    anyhow::bail!("GetSystemDirectoryW failed")
}

#[cfg(not(target_os = "windows"))]
fn system32_dir() -> Result<PathBuf> {
    anyhow::bail!("System32 is only available on Windows")
}

/// Applies a protected DACL to `DATA_DIR` granting Full Control ONLY to
/// `NT AUTHORITY\SYSTEM` and `BUILTIN\Administrators` (inheriting to children).
/// Strips `BUILTIN\Users` and `CREATOR OWNER`.
pub fn harden_data_dir_dacl(path: &Path) -> Result<()> {
    apply_sddl_dacl(path, "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)")
}

/// Applies a protected DACL to `helper.token` granting Full Control to `SYSTEM` and
/// `Administrators`, and read-only access to `INTERACTIVE` (`IU:FR`) so a de-elevated
/// Medium-Integrity `Leash.exe` can read ONLY `helper.token`, never other secrets.
pub fn harden_helper_token_dacl(path: &Path) -> Result<()> {
    apply_sddl_dacl(path, "D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FR;;;IU)")
}

#[cfg(target_os = "windows")]
fn apply_sddl_dacl(path: &Path, sddl: &str) -> Result<()> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    const SDDL_REVISION_1: u32 = 1;
    const SE_FILE_OBJECT: u32 = 1;
    const DACL_SECURITY_INFORMATION: u32 = 0x0000_0004;
    const PROTECTED_DACL_SECURITY_INFORMATION: u32 = 0x8000_0000;

    #[link(name = "advapi32")]
    extern "system" {
        fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
            string_sd: *const u16,
            string_sd_revision: u32,
            security_descriptor: *mut *mut c_void,
            security_descriptor_size: *mut u32,
        ) -> i32;
        fn GetSecurityDescriptorDacl(
            p_security_descriptor: *mut c_void,
            lpb_dacl_present: *mut i32,
            p_dacl: *mut *mut c_void,
            lpb_dacl_defaulted: *mut i32,
        ) -> i32;
        fn SetNamedSecurityInfoW(
            p_object_name: *const u16,
            object_type: u32,
            security_info: u32,
            psid_owner: *mut c_void,
            psid_group: *mut c_void,
            p_dacl: *mut c_void,
            p_sacl: *mut c_void,
        ) -> u32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    let sddl_w: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
    let path_w: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let mut sd: *mut c_void = ptr::null_mut();
        let ok = ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_w.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            ptr::null_mut(),
        );
        if ok == 0 || sd.is_null() {
            anyhow::bail!("ConvertStringSecurityDescriptorToSecurityDescriptorW failed");
        }

        let mut dacl_present: i32 = 0;
        let mut dacl_defaulted: i32 = 0;
        let mut dacl: *mut c_void = ptr::null_mut();
        let got_dacl = GetSecurityDescriptorDacl(
            sd,
            &mut dacl_present,
            &mut dacl,
            &mut dacl_defaulted,
        );
        if got_dacl == 0 || dacl_present == 0 || dacl.is_null() {
            LocalFree(sd);
            anyhow::bail!("GetSecurityDescriptorDacl failed");
        }

        let status = SetNamedSecurityInfoW(
            path_w.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            dacl,
            ptr::null_mut(),
        );
        LocalFree(sd);

        if status != 0 {
            anyhow::bail!(
                "SetNamedSecurityInfoW failed on {} with Win32 error {status}",
                path.display()
            );
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn apply_sddl_dacl(_path: &Path, _sddl: &str) -> Result<()> {
    Ok(())
}

/// Seals `plaintext` using machine-scoped DPAPI (`CRYPTPROTECT_LOCAL_MACHINE | CRYPTPROTECT_UI_FORBIDDEN`)
/// with caller-supplied domain `entropy`, prefixed with `LSDP1\n`.
#[cfg(target_os = "windows")]
pub fn dpapi_protect(plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>> {
    use std::ffi::c_void;
    use std::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;
    const CRYPTPROTECT_LOCAL_MACHINE: u32 = 0x4;

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    let in_len = u32::try_from(plaintext.len()).map_err(|_| anyhow::anyhow!("plaintext too large"))?;
    let ent_len = u32::try_from(entropy.len()).map_err(|_| anyhow::anyhow!("entropy too large"))?;

    let in_blob = DataBlob {
        cb_data: in_len,
        pb_data: plaintext.as_ptr() as *mut u8,
    };
    let ent_blob = DataBlob {
        cb_data: ent_len,
        pb_data: entropy.as_ptr() as *mut u8,
    };
    let mut out_blob = DataBlob {
        cb_data: 0,
        pb_data: ptr::null_mut(),
    };

    unsafe {
        let ok = CryptProtectData(
            &in_blob,
            ptr::null(),
            if ent_len > 0 { &ent_blob } else { ptr::null() },
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN | CRYPTPROTECT_LOCAL_MACHINE,
            &mut out_blob,
        );
        if ok == 0 || out_blob.pb_data.is_null() {
            anyhow::bail!("CryptProtectData failed");
        }
        let slice = std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
        let mut wrapped = Vec::with_capacity(DPAPI_MAGIC.len() + slice.len());
        wrapped.extend_from_slice(DPAPI_MAGIC);
        wrapped.extend_from_slice(slice);
        LocalFree(out_blob.pb_data as *mut c_void);
        Ok(wrapped)
    }
}

/// Unseals a `LSDP1\n`-prefixed DPAPI blob using matching `entropy`, zeroizing the Win32 buffer
/// before freeing it.
#[cfg(target_os = "windows")]
pub fn dpapi_unprotect(wrapped: &[u8], entropy: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    use std::ffi::c_void;
    use std::ptr;
    use zeroize::Zeroize;

    let Some(cipher) = wrapped.strip_prefix(DPAPI_MAGIC) else {
        anyhow::bail!("missing DPAPI header prefix");
    };

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    let in_len = u32::try_from(cipher.len()).map_err(|_| anyhow::anyhow!("ciphertext too large"))?;
    let ent_len = u32::try_from(entropy.len()).map_err(|_| anyhow::anyhow!("entropy too large"))?;

    let in_blob = DataBlob {
        cb_data: in_len,
        pb_data: cipher.as_ptr() as *mut u8,
    };
    let ent_blob = DataBlob {
        cb_data: ent_len,
        pb_data: entropy.as_ptr() as *mut u8,
    };
    let mut out_blob = DataBlob {
        cb_data: 0,
        pb_data: ptr::null_mut(),
    };

    unsafe {
        let ok = CryptUnprotectData(
            &in_blob,
            ptr::null_mut(),
            if ent_len > 0 { &ent_blob } else { ptr::null() },
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        );
        if ok == 0 || out_blob.pb_data.is_null() {
            anyhow::bail!("CryptUnprotectData failed");
        }
        let slice = std::slice::from_raw_parts_mut(out_blob.pb_data, out_blob.cb_data as usize);
        let out = Zeroizing::new(slice.to_vec());
        slice.zeroize();
        LocalFree(out_blob.pb_data as *mut c_void);
        Ok(out)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn dpapi_protect(plaintext: &[u8], _entropy: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(DPAPI_MAGIC.len() + plaintext.len());
    out.extend_from_slice(DPAPI_MAGIC);
    out.extend_from_slice(plaintext);
    Ok(out)
}

#[cfg(not(target_os = "windows"))]
pub fn dpapi_unprotect(wrapped: &[u8], _entropy: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let Some(rest) = wrapped.strip_prefix(DPAPI_MAGIC) else {
        anyhow::bail!("missing DPAPI header prefix");
    };
    Ok(Zeroizing::new(rest.to_vec()))
}

/// Atomically writes a secret blob to disk protected with DPAPI (`LSDP1\n` prefix).
pub fn write_protected_secret(path: &Path, plaintext: &[u8], entropy: &[u8]) -> Result<()> {
    let wrapped = dpapi_protect(plaintext, entropy)?;
    write_atomic(path, &wrapped)
}

/// Reads a secret blob from disk. If it starts with `LSDP1\n`, decrypts via DPAPI (failing closed
/// on corruption). If legacy plaintext exists, returns `(plaintext, true)` WITHOUT rewriting the
/// file so callers can validate contents before calling `migrate_legacy_secret`.
pub fn read_protected_secret(path: &Path, entropy: &[u8]) -> Result<(Zeroizing<Vec<u8>>, bool)> {
    let raw = fs::read(path)?;
    if raw.starts_with(DPAPI_MAGIC) {
        let plain = dpapi_unprotect(&raw, entropy)?;
        return Ok((plain, false));
    }
    Ok((Zeroizing::new(raw), true))
}

/// Seals a validated legacy plaintext secret in place using DPAPI.
pub fn migrate_legacy_secret(path: &Path, plaintext: &[u8], entropy: &[u8]) {
    if let Err(err) = write_protected_secret(path, plaintext, entropy) {
        tracing::warn!("failed to migrate legacy plaintext secret {}: {err}", path.display());
    }
}

/// Writes `data` via a sibling temporary file and renames it into place atomically.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("target path has no parent directory"))?;
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("secret");
    let tmp = parent.join(format!(".{file_name}.{}.tmp", rand::random::<u64>()));
    {
        use std::io::Write;
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    if let Err(err) = fs::rename(&tmp, path) {
        // On Windows, rename fails if target exists; remove+rename only after tmp is synced.
        if path.exists() {
            let _ = fs::remove_file(path);
            let retry = fs::rename(&tmp, path);
            if retry.is_ok() {
                return Ok(());
            }
            let _ = fs::remove_file(&tmp);
            return retry.map_err(Into::into);
        }
        let _ = fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(())
}

/// Best-effort deletion of `helper.token` on shutdown.
pub fn remove_helper_token(data_dir: &Path) {
    let path = data_dir.join("helper.token");
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => tracing::warn!("failed to remove helper.token on stop: {e}"),
    }
}
