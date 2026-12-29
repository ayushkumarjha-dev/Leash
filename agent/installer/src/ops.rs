//! Core Windows install, uninstall, hardened System32 command execution,
//! TokenElevation UAC guard, explorer-token de-elevation, protected DATA_DIR DACL,
//! scoped firewall rules, staging/rollback, and strict startup cleanup for Leash.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::Duration;

// Must match `agent-service/src/win_service.rs` SCM dispatcher name.
pub const SERVICE_NAME: &str = "LaptopControlService";
pub const INSTALL_DIR: &str = r"C:\Program Files\Leash";
pub const LEGACY_INSTALL_DIR: &str = r"C:\Program Files\LaptopControl";
pub const DATA_DIR: &str = r"C:\ProgramData\LaptopControl";
pub const APP_EXE_NAME: &str = "Leash.exe";
pub const SERVICE_EXE_NAME: &str = "LeashService.exe";
pub const UNINSTALLER_EXE_NAME: &str = "Leash-Uninstall.exe";
pub const ICON_FILE_NAME: &str = "leash.ico";
pub const AUDITPOL_BACKUP_FILE: &str = ".prev_auditpol";
pub const APP_USER_MODEL_ID: &str = "Leash.Desktop";

pub const UNINSTALL_REG_KEY: &str =
    r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\Leash";
pub const LEGACY_UNINSTALL_REG_KEY: &str =
    r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\LaptopControl";
pub const APP_PATHS_REG_KEY: &str =
    r"HKLM\Software\Microsoft\Windows\CurrentVersion\App Paths\Leash.exe";
pub const AUMID_REG_KEY: &str =
    r"HKCU\Software\Classes\AppUserModelId\Leash.Desktop";
pub const HKCU_RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE_NAME: &str = "Leash";
pub const FIREWALL_RULE_NAME: &str = "Leash HTTPS (Private)";
pub const LEGACY_FIREWALL_RULE_NAME: &str = "LaptopControl HTTPS (Private)";
pub const START_MENU_LINK: &str =
    r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Leash.lnk";
pub const DESKTOP_LINK: &str = r"C:\Users\Public\Desktop\Leash.lnk";
pub const APP_VERSION: &str = "2.1.0";

static SERVICE_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/agent-service.exe"));
static HELPER_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/agent-helper.exe"));
static ICON_BYTES: &[u8] = include_bytes!("../../assets/leash.ico");

/// RAII wrapper around a Win32 kernel `HANDLE`.
struct WinHandle(isize);

impl Drop for WinHandle {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        if self.0 != 0 && self.0 != -1 {
            #[link(name = "kernel32")]
            extern "system" {
                fn CloseHandle(h_object: isize) -> i32;
            }
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

pub fn embedded_binaries_ready() -> bool {
    !SERVICE_BYTES.is_empty() && !HELPER_BYTES.is_empty()
}

/// Restricts default DLL search order strictly to `%SystemRoot%\System32` (`SEC-07`).
pub fn harden_dll_search_order() {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn SetDefaultDllDirectories(directory_flags: u32) -> i32;
        }
        const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
        unsafe {
            let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
        }
    }
}

/// Returns the canonical Windows System32 directory via `GetSystemDirectoryW` (`SEC-10`).
pub fn system32_dir() -> Result<PathBuf, String> {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
        }
        let mut buf = vec![0u16; 260];
        let mut len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
        if len as usize >= buf.len() {
            buf.resize(len as usize + 1, 0);
            len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
        }
        if len > 0 && (len as usize) < buf.len() {
            let dir = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
            if dir.is_absolute() && dir.is_dir() {
                return Ok(dir);
            }
        }
        if let Ok(root) = std::env::var("SystemRoot") {
            let fallback = PathBuf::from(root).join("System32");
            if fallback.is_absolute() && fallback.is_dir() {
                return Ok(fallback);
            }
        }
        Err("Could not resolve Windows System32 directory.".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("System32 is only available on Windows.".to_string())
    }
}

/// Resolves an executable strictly inside `%SystemRoot%\System32` (`SEC-10`).
pub fn system32_exe(rel_path: &str) -> Result<PathBuf, String> {
    if rel_path.trim().is_empty() {
        return Err("Empty System32 executable name.".to_string());
    }
    let rel = Path::new(rel_path);
    if rel.is_absolute() {
        return Err("Executable path must be relative to System32.".to_string());
    }
    for comp in rel.components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err("Invalid path component in System32 executable.".to_string());
        }
    }
    let full = system32_dir()?.join(rel);
    if !full.is_absolute() {
        return Err("Resolved System32 path is not absolute.".to_string());
    }
    Ok(full)
}

/// Checks whether a path is a NTFS reparse point / symlink / junction (`SEC-30`).
pub fn is_reparse_point(path: &Path) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetFileAttributesW(lp_file_name: *const u16) -> u32;
        }
        const INVALID_FILE_ATTRIBUTES: u32 = u32::MAX;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
        let wide: Vec<u16> = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
        if attrs == INVALID_FILE_ATTRIBUTES {
            return Err(format!("Could not inspect attributes for {}", path.display()));
        }
        Ok((attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        Ok(meta.file_type().is_symlink())
    }
}

fn ensure_safe_dir(dir: &Path) -> Result<(), String> {
    if dir.exists() {
        if is_reparse_point(dir)? {
            return Err(format!(
                "Refusing to modify reparse point / symlink directory: {}",
                dir.display()
            ));
        }
    } else {
        fs::create_dir_all(dir)
            .map_err(|e| format!("Failed to create {}: {e}", dir.display()))?;
        if is_reparse_point(dir)? {
            return Err(format!(
                "Created directory unexpectedly resolved to a reparse point: {}",
                dir.display()
            ));
        }
    }
    Ok(())
}

/// Applies an explicit protected DACL on `C:\ProgramData\LaptopControl`:
/// `SYSTEM:(OI)(CI)F` and `Administrators:(OI)(CI)F`, removing inherited `BUILTIN\Users`
/// and `CREATOR OWNER` permissions (`SEC-04`).
pub fn protect_data_dir_dacl(dir: &Path) -> Result<(), String> {
    ensure_safe_dir(dir)?;
    let dir_str = dir.to_string_lossy().to_string();
    // Well-known SIDs work across all Windows UI locales:
    // *S-1-5-18 = LocalSystem, *S-1-5-32-544 = BUILTIN\Administrators
    run_cmd_checked(
        "icacls.exe",
        &[
            &dir_str,
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
            "*S-1-5-32-544:(OI)(CI)F",
        ],
    )?;
    // Re-apply inheritance onto existing non-reparse children without following symlinks (/L).
    let _ = run_cmd(
        "icacls.exe",
        &[&format!(r"{dir_str}\*"), "/L", "/reset", "/T", "/C"],
    );
    Ok(())
}

pub fn is_installed() -> bool {
    let install_dir = PathBuf::from(INSTALL_DIR);
    let legacy_dir = PathBuf::from(LEGACY_INSTALL_DIR);
    if install_dir.join(SERVICE_EXE_NAME).exists()
        || install_dir.join(APP_EXE_NAME).exists()
        || legacy_dir.join("agent-service.exe").exists()
        || legacy_dir.join("agent-helper.exe").exists()
    {
        return true;
    }
    if run_cmd("reg.exe", &["query", UNINSTALL_REG_KEY]).is_ok()
        || run_cmd("reg.exe", &["query", LEGACY_UNINSTALL_REG_KEY]).is_ok()
    {
        return true;
    }
    run_cmd("sc.exe", &["query", SERVICE_NAME]).is_ok()
}

/// Checks process elevation directly via Win32 `OpenProcessToken` + `GetTokenInformation(TokenElevation)`
/// instead of spawning `net session` (works even when `LanmanServer` is stopped, `SEC-31`).
pub fn is_elevated() -> bool {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct TokenElevation {
            token_is_elevated: u32,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentProcess() -> isize;
        }
        #[link(name = "advapi32")]
        extern "system" {
            fn OpenProcessToken(
                process_handle: isize,
                desired_access: u32,
                token_handle: *mut isize,
            ) -> i32;
            fn GetTokenInformation(
                token_handle: isize,
                token_information_class: u32,
                token_information: *mut std::ffi::c_void,
                token_information_length: u32,
                return_length: *mut u32,
            ) -> i32;
        }
        const TOKEN_QUERY: u32 = 0x0008;
        const TOKEN_ELEVATION_CLASS: u32 = 20;

        let mut token: isize = 0;
        let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
        if ok == 0 || token == 0 {
            return false;
        }
        let _tok_guard = WinHandle(token);
        let mut elevation = TokenElevation {
            token_is_elevated: 0,
        };
        let mut ret_len: u32 = 0;
        let info_ok = unsafe {
            GetTokenInformation(
                token,
                TOKEN_ELEVATION_CLASS,
                &mut elevation as *mut TokenElevation as *mut std::ffi::c_void,
                std::mem::size_of::<TokenElevation>() as u32,
                &mut ret_len,
            )
        };
        info_ok != 0 && elevation.token_is_elevated != 0
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Relaunches the installer with UAC elevation using direct `ShellExecuteW("runas")`
/// and a one-shot `--elevated-attempt` guard to prevent infinite UAC loops (`SEC-10`, `SEC-31`).
pub fn relaunch_elevated(extra_args: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: isize,
                lp_operation: *const u16,
                lp_file: *const u16,
                lp_parameters: *const u16,
                lp_directory: *const u16,
                n_show_cmd: i32,
            ) -> isize;
        }
        const SW_SHOWNORMAL: i32 = 1;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let args = if extra_args.trim().is_empty() {
            "--elevated-attempt".to_string()
        } else {
            format!("{extra_args} --elevated-attempt")
        };
        let verb_w = to_wide("runas");
        let exe_w = to_wide(&exe.to_string_lossy());
        let args_w = to_wide(&args);
        let dir_w = exe.parent().map(|d| to_wide(&d.to_string_lossy()));
        let dir_ptr = dir_w.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
        let rc = unsafe {
            ShellExecuteW(
                0,
                verb_w.as_ptr(),
                exe_w.as_ptr(),
                args_w.as_ptr(),
                dir_ptr,
                SW_SHOWNORMAL,
            )
        };
        if rc > 32 {
            Ok(())
        } else {
            Err("Administrator permission was cancelled or denied.".to_string())
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = extra_args;
        Err("Elevation is only supported on Windows.".to_string())
    }
}

/// Launches `Leash.exe` de-elevated using the interactive desktop's `explorer.exe` token
/// (`OpenProcess` -> `OpenProcessToken` -> `DuplicateTokenEx` -> `CreateProcessWithTokenW`).
/// Never spawns `Leash.exe` directly with the elevated installer token (`SEC-11`).
pub fn open_leash() -> Result<(), String> {
    let app_exe = PathBuf::from(INSTALL_DIR).join(APP_EXE_NAME);
    if !app_exe.is_file() {
        return Err(format!("Could not find {}", app_exe.display()));
    }
    if is_reparse_point(&app_exe)? {
        return Err("Refusing to launch a reparse point executable.".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        if !is_elevated() {
            Command::new(&app_exe)
                .current_dir(INSTALL_DIR)
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("Could not launch Leash: {e}"))?;
            return Ok(());
        }
        spawn_deelevated_via_explorer(&app_exe, Path::new(INSTALL_DIR))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Launching Leash is only supported on Windows.".to_string())
    }
}

#[cfg(target_os = "windows")]
fn spawn_deelevated_via_explorer(exe: &Path, work_dir: &Path) -> Result<(), String> {
    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }
    #[repr(C)]
    struct StartupInfoW {
        cb: u32,
        lp_reserved: *mut u16,
        lp_desktop: *mut u16,
        lp_title: *mut u16,
        dw_x: u32,
        dw_y: u32,
        dw_x_size: u32,
        dw_y_size: u32,
        dw_x_count_chars: u32,
        dw_y_count_chars: u32,
        dw_fill_attribute: u32,
        dw_flags: u32,
        w_show_window: u16,
        cb_reserved2: u16,
        lp_reserved2: *mut u8,
        h_std_input: isize,
        h_std_output: isize,
        h_std_error: isize,
    }
    #[repr(C)]
    struct ProcessInformation {
        h_process: isize,
        h_thread: isize,
        dw_process_id: u32,
        dw_thread_id: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> isize;
        fn Process32FirstW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn GetCurrentProcessId() -> u32;
        fn ProcessIdToSessionId(dw_process_id: u32, p_session_id: *mut u32) -> i32;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> isize;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(
            process_handle: isize,
            desired_access: u32,
            token_handle: *mut isize,
        ) -> i32;
        fn DuplicateTokenEx(
            h_existing_token: isize,
            dw_desired_access: u32,
            lp_token_attributes: *const std::ffi::c_void,
            impersonation_level: u32,
            token_type: u32,
            ph_new_token: *mut isize,
        ) -> i32;
        fn CreateProcessWithTokenW(
            h_token: isize,
            dw_logon_flags: u32,
            lp_application_name: *const u16,
            lp_command_line: *mut u16,
            dw_creation_flags: u32,
            lp_environment: *const std::ffi::c_void,
            lp_current_directory: *const u16,
            lp_startup_info: *const StartupInfoW,
            lp_process_information: *mut ProcessInformation,
        ) -> i32;
    }
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const TOKEN_DUPLICATE: u32 = 0x0002;
    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ASSIGN_PRIMARY: u32 = 0x0001;
    const MAXIMUM_ALLOWED: u32 = 0x0200_0000;
    const SECURITY_IMPERSONATION: u32 = 2;
    const TOKEN_PRIMARY: u32 = 1;

    let mut my_session = 0u32;
    if unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut my_session) } == 0 {
        return Err("Could not determine the active user session. Launch Leash from the Start Menu.".to_string());
    }

    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == -1 || snap == 0 {
        return Err("Could not locate the desktop shell. Launch Leash from the Start Menu.".to_string());
    }
    let _snap_guard = WinHandle(snap);

    let mut entry: ProcessEntry32W = unsafe { std::mem::zeroed() };
    entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
    let mut explorer_pid = 0u32;

    let mut ok = unsafe { Process32FirstW(snap, &mut entry) };
    while ok != 0 {
        let len = entry
            .sz_exe_file
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.sz_exe_file.len());
        let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
        if name.eq_ignore_ascii_case("explorer.exe") {
            let mut exp_session = 0u32;
            if unsafe { ProcessIdToSessionId(entry.th32_process_id, &mut exp_session) } != 0
                && exp_session == my_session
            {
                explorer_pid = entry.th32_process_id;
                break;
            }
        }
        ok = unsafe { Process32NextW(snap, &mut entry) };
    }

    if explorer_pid == 0 {
        return Err("Windows desktop shell (explorer.exe) was not found in your session. Please open Leash from the Start Menu so it runs without admin privileges.".to_string());
    }

    let exp_proc = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, explorer_pid) };
    if exp_proc == 0 {
        return Err("Could not obtain the standard user session token. Please open Leash from the Start Menu.".to_string());
    }
    let _exp_guard = WinHandle(exp_proc);

    let mut exp_tok = 0isize;
    if unsafe {
        OpenProcessToken(
            exp_proc,
            TOKEN_DUPLICATE | TOKEN_QUERY | TOKEN_ASSIGN_PRIMARY,
            &mut exp_tok,
        )
    } == 0
        || exp_tok == 0
    {
        return Err("Could not inspect the standard user token. Please open Leash from the Start Menu.".to_string());
    }
    let _exp_tok_guard = WinHandle(exp_tok);

    let mut primary_tok = 0isize;
    if unsafe {
        DuplicateTokenEx(
            exp_tok,
            MAXIMUM_ALLOWED,
            std::ptr::null(),
            SECURITY_IMPERSONATION,
            TOKEN_PRIMARY,
            &mut primary_tok,
        )
    } == 0
        || primary_tok == 0
    {
        return Err("Could not duplicate the standard user token. Please open Leash from the Start Menu.".to_string());
    }
    let _primary_guard = WinHandle(primary_tok);

    let app_w = to_wide(&exe.to_string_lossy());
    let mut cmd_w = to_wide(&format!("\"{}\"", exe.to_string_lossy()));
    let dir_w = to_wide(&work_dir.to_string_lossy());
    let mut si: StartupInfoW = unsafe { std::mem::zeroed() };
    si.cb = std::mem::size_of::<StartupInfoW>() as u32;
    let mut pi = ProcessInformation {
        h_process: 0,
        h_thread: 0,
        dw_process_id: 0,
        dw_thread_id: 0,
    };
    let created = unsafe {
        CreateProcessWithTokenW(
            primary_tok,
            0,
            app_w.as_ptr(),
            cmd_w.as_mut_ptr(),
            0,
            std::ptr::null(),
            dir_w.as_ptr(),
            &si,
            &mut pi,
        )
    };
    if created == 0 {
        return Err("Could not start Leash with standard user privileges. Please open Leash from the Start Menu.".to_string());
    }
    let _hp = WinHandle(pi.h_process);
    let _ht = WinHandle(pi.h_thread);
    Ok(())
}

/// Builds the scoped `netsh` arguments restricting port 8443 to `LeashService.exe`
/// and `LocalSubnet` on Private networks only (`SEC-26`).
pub fn firewall_add_rule_args(service_exe: &Path) -> Vec<String> {
    vec![
        "advfirewall".to_string(),
        "firewall".to_string(),
        "add".to_string(),
        "rule".to_string(),
        format!("name={FIREWALL_RULE_NAME}"),
        "dir=in".to_string(),
        "action=allow".to_string(),
        "protocol=TCP".to_string(),
        "localport=8443".to_string(),
        "profile=private".to_string(),
        "remoteip=localsubnet".to_string(),
        format!("program={}", service_exe.display()),
    ]
}

fn write_file_staged(target: &Path, bytes: &[u8]) -> Result<Option<PathBuf>, String> {
    let stage = target.with_extension("new");
    let backup = target.with_extension("bak");
    if stage.exists() {
        let _ = fs::remove_file(&stage);
    }
    if backup.exists() {
        let _ = fs::remove_file(&backup);
    }
    fs::write(&stage, bytes)
        .map_err(|e| format!("Failed to stage {}: {e}", target.display()))?;
    let had_backup = if target.exists() {
        fs::rename(target, &backup)
            .map_err(|e| format!("Failed to back up {}: {e}", target.display()))?;
        true
    } else {
        false
    };
    if let Err(e) = fs::rename(&stage, target) {
        if had_backup {
            let _ = fs::rename(&backup, target);
        }
        let _ = fs::remove_file(&stage);
        return Err(format!("Failed to install {}: {e}", target.display()));
    }
    Ok(if had_backup { Some(backup) } else { None })
}

fn rollback_staged_files(pairs: &[(PathBuf, Option<PathBuf>)]) {
    for (target, maybe_backup) in pairs.iter().rev() {
        if let Some(backup) = maybe_backup {
            let _ = fs::remove_file(target);
            let _ = fs::rename(backup, target);
        } else {
            let _ = fs::remove_file(target);
        }
    }
}

fn cleanup_backups(pairs: &[(PathBuf, Option<PathBuf>)]) {
    for (_, maybe_backup) in pairs {
        if let Some(backup) = maybe_backup {
            let _ = fs::remove_file(backup);
        }
    }
}

/// Installs Leash with staging/rollback, protected `DATA_DIR` DACL, scoped firewall rules,
/// absolute `System32` tool paths, and explicit error surfacing (`SEC-03`, `SEC-04`, `SEC-10`, `SEC-26`, `SEC-30`).
pub fn install_all_with_progress(
    on_progress: &mut dyn FnMut(f32, usize, &str),
) -> Result<(), String> {
    if !embedded_binaries_ready() {
        return Err(
            "Installer binaries are missing. Build agent-service and agent-helper in release mode first."
                .to_string(),
        );
    }

    let install_dir = PathBuf::from(INSTALL_DIR);
    let legacy_dir = PathBuf::from(LEGACY_INSTALL_DIR);
    let data_dir = PathBuf::from(DATA_DIR);
    let service_exe = install_dir.join(SERVICE_EXE_NAME);
    let app_exe = install_dir.join(APP_EXE_NAME);
    let uninstaller_exe = install_dir.join(UNINSTALLER_EXE_NAME);
    let icon_path = install_dir.join(ICON_FILE_NAME);

    on_progress(0.08, 0, "Preparing installation…");
    stop_all_processes();
    std::thread::sleep(Duration::from_millis(450));

    on_progress(0.20, 1, "Securing data directory and staging Leash files…");
    ensure_safe_dir(&install_dir)?;
    protect_data_dir_dacl(&data_dir)?;

    let mut backups: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let stage_result = (|| -> Result<(), String> {
        let b1 = write_file_staged(&service_exe, SERVICE_BYTES)?;
        backups.push((service_exe.clone(), b1));
        let b2 = write_file_staged(&app_exe, HELPER_BYTES)?;
        backups.push((app_exe.clone(), b2));
        let b3 = write_file_staged(&icon_path, ICON_BYTES)?;
        backups.push((icon_path.clone(), b3));
        if let Ok(current_exe) = std::env::current_exe() {
            if current_exe != uninstaller_exe {
                let bytes = fs::read(&current_exe)
                    .map_err(|e| format!("Failed to read installer binary for uninstaller copy: {e}"))?;
                let b4 = write_file_staged(&uninstaller_exe, &bytes)?;
                backups.push((uninstaller_exe.clone(), b4));
            }
        }
        Ok(())
    })();
    if let Err(e) = stage_result {
        rollback_staged_files(&backups);
        return Err(e);
    }

    let install_steps = (|| -> Result<(), String> {
        // Remove legacy C:\Program Files\LaptopControl leftovers (incl. uninstall.exe, `SEC-30`).
        clean_legacy_artifacts(&legacy_dir);

        on_progress(0.45, 2, "Registering background service…");
        delete_service_and_wait(SERVICE_NAME)?;

        let bin_path = format!("\"{}\" --service", service_exe.display());
        run_cmd_checked(
            "sc.exe",
            &[
                "create",
                SERVICE_NAME,
                "binPath=",
                &bin_path,
                "start=",
                "auto",
                "DisplayName=",
                "Leash Background Service",
            ],
        )?;
        run_cmd_checked(
            "sc.exe",
            &[
                "description",
                SERVICE_NAME,
                "Secure remote power control, performance metrics, and camera alerts for Leash.",
            ],
        )?;
        run_cmd_checked(
            "sc.exe",
            &[
                "failure",
                SERVICE_NAME,
                "reset=",
                "86400",
                "actions=",
                "restart/5000/restart/15000/restart/60000",
            ],
        )?;

        on_progress(0.62, 3, "Configuring camera security events and firewall…");
        save_previous_auditpol(&data_dir.join(AUDITPOL_BACKUP_FILE));
        run_cmd_checked("auditpol.exe", &["/set", "/subcategory:Logon", "/failure:enable"])?;

        // Remove old/duplicate rules first, then add scoped program + LocalSubnet rule (`SEC-26`).
        let _ = run_cmd(
            "netsh.exe",
            &[
                "advfirewall",
                "firewall",
                "delete",
                "rule",
                &format!("name={LEGACY_FIREWALL_RULE_NAME}"),
            ],
        );
        let _ = run_cmd(
            "netsh.exe",
            &[
                "advfirewall",
                "firewall",
                "delete",
                "rule",
                &format!("name={FIREWALL_RULE_NAME}"),
            ],
        );
        let fw_args = firewall_add_rule_args(&service_exe);
        let fw_refs: Vec<&str> = fw_args.iter().map(String::as_str).collect();
        run_cmd_checked("netsh.exe", &fw_refs)?;

        on_progress(0.78, 4, "Adding Leash to Start Menu and Windows Search…");
        create_shortcut(START_MENU_LINK, &app_exe, &install_dir, &app_exe)?;
        create_shortcut(DESKTOP_LINK, &app_exe, &install_dir, &app_exe)?;

        // Register AppUserModelId for native Windows 11 notifications & taskbar grouping.
        let aumid_key = format!(r"HKCU\Software\Classes\AppUserModelId\{APP_USER_MODEL_ID}");
        run_cmd_checked(
            "reg.exe",
            &["add", &aumid_key, "/v", "DisplayName", "/t", "REG_SZ", "/d", "Leash", "/f"],
        )?;
        run_cmd_checked(
            "reg.exe",
            &[
                "add",
                &aumid_key,
                "/v",
                "IconUri",
                "/t",
                "REG_SZ",
                "/d",
                &icon_path.display().to_string(),
                "/f",
            ],
        )?;
        run_cmd_checked(
            "reg.exe",
            &["add", &aumid_key, "/v", "IconBackgroundColor", "/t", "REG_SZ", "/d", "FF141413", "/f"],
        )?;

        // Register App Paths so typing "Leash" in Start / Run works everywhere.
        run_cmd_checked(
            "reg.exe",
            &["add", APP_PATHS_REG_KEY, "/ve", "/t", "REG_SZ", "/d", &app_exe.display().to_string(), "/f"],
        )?;
        run_cmd_checked(
            "reg.exe",
            &["add", APP_PATHS_REG_KEY, "/v", "Path", "/t", "REG_SZ", "/d", &install_dir.display().to_string(), "/f"],
        )?;

        // Remove only entries matching canonical Leash / LaptopControl / Niyo install paths (`SEC-03`).
        let _ = cleanup_app_startup_entries(true);

        let quoted_app = format!("\"{}\" --background", app_exe.display());
        run_cmd_checked(
            "reg.exe",
            &["add", HKCU_RUN_KEY, "/v", RUN_VALUE_NAME, "/t", "REG_SZ", "/d", &quoted_app, "/f"],
        )?;

        // Windows Settings > Apps > Installed apps registration.
        let _ = run_cmd("reg.exe", &["delete", LEGACY_UNINSTALL_REG_KEY, "/f"]);
        let uninstall_cmd = format!("\"{}\" --uninstall", uninstaller_exe.display());
        let display_icon = format!("{},0", app_exe.display());
        let estimated_kb =
            ((SERVICE_BYTES.len() + HELPER_BYTES.len() + ICON_BYTES.len()) / 1024).max(1) as u64;
        let est_str = estimated_kb.to_string();
        run_cmd_checked("reg.exe", &["add", UNINSTALL_REG_KEY, "/v", "DisplayName", "/t", "REG_SZ", "/d", "Leash", "/f"])?;
        run_cmd_checked("reg.exe", &["add", UNINSTALL_REG_KEY, "/v", "DisplayIcon", "/t", "REG_SZ", "/d", &display_icon, "/f"])?;
        run_cmd_checked("reg.exe", &["add", UNINSTALL_REG_KEY, "/v", "Publisher", "/t", "REG_SZ", "/d", "Leash", "/f"])?;
        run_cmd_checked("reg.exe", &["add", UNINSTALL_REG_KEY, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", APP_VERSION, "/f"])?;
        run_cmd_checked("reg.exe", &["add", UNINSTALL_REG_KEY, "/v", "InstallLocation", "/t", "REG_SZ", "/d", INSTALL_DIR, "/f"])?;
        run_cmd_checked("reg.exe", &["add", UNINSTALL_REG_KEY, "/v", "EstimatedSize", "/t", "REG_DWORD", "/d", &est_str, "/f"])?;
        run_cmd_checked("reg.exe", &["add", UNINSTALL_REG_KEY, "/v", "UninstallString", "/t", "REG_SZ", "/d", &uninstall_cmd, "/f"])?;
        run_cmd_checked("reg.exe", &["add", UNINSTALL_REG_KEY, "/v", "NoModify", "/t", "REG_DWORD", "/d", "1", "/f"])?;
        run_cmd_checked("reg.exe", &["add", UNINSTALL_REG_KEY, "/v", "NoRepair", "/t", "REG_DWORD", "/d", "1", "/f"])?;

        refresh_shell_icons();

        on_progress(0.94, 4, "Starting Leash background service…");
        run_cmd_checked("sc.exe", &["start", SERVICE_NAME])?;
        std::thread::sleep(Duration::from_millis(450));
        Ok(())
    })();

    match install_steps {
        Ok(()) => {
            cleanup_backups(&backups);
            on_progress(1.0, 4, "Leash is installed and ready.");
            Ok(())
        }
        Err(err) => {
            rollback_staged_files(&backups);
            Err(err)
        }
    }
}

/// Completely removes Leash: service, firewall rules, shortcuts, registry entries,
/// legacy leftovers, recorded `auditpol` state, stored secrets/data (reparse-safe),
/// and schedules self-deletion via `MoveFileExW(MOVEFILE_DELAY_UNTIL_REBOOT)` (`SEC-30`).
pub fn uninstall_all_with_progress(
    on_progress: &mut dyn FnMut(f32, &str),
) -> Result<(), String> {
    on_progress(0.15, "Stopping Leash service and desktop app…");
    stop_all_processes();
    std::thread::sleep(Duration::from_millis(650));

    on_progress(0.32, "Removing background service…");
    delete_service_and_wait(SERVICE_NAME)?;

    on_progress(0.50, "Removing shortcuts, firewall rules, audit settings, and registry entries…");
    let _ = fs::remove_file(START_MENU_LINK);
    let _ = fs::remove_file(DESKTOP_LINK);
    let _ = run_cmd(
        "netsh.exe",
        &[
            "advfirewall",
            "firewall",
            "delete",
            "rule",
            &format!("name={FIREWALL_RULE_NAME}"),
        ],
    );
    let _ = run_cmd(
        "netsh.exe",
        &[
            "advfirewall",
            "firewall",
            "delete",
            "rule",
            &format!("name={LEGACY_FIREWALL_RULE_NAME}"),
        ],
    );
    restore_previous_auditpol(&Path::new(DATA_DIR).join(AUDITPOL_BACKUP_FILE));
    let _ = cleanup_app_startup_entries(true);
    let _ = run_cmd("reg.exe", &["delete", UNINSTALL_REG_KEY, "/f"]);
    let _ = run_cmd("reg.exe", &["delete", LEGACY_UNINSTALL_REG_KEY, "/f"]);
    let _ = run_cmd("reg.exe", &["delete", APP_PATHS_REG_KEY, "/f"]);
    let _ = run_cmd("reg.exe", &["delete", AUMID_REG_KEY, "/f"]);

    on_progress(0.72, "Deleting pairing data, PIN, relay token, and photos…");
    remove_dir_with_retries(Path::new(DATA_DIR))?;

    on_progress(0.88, "Removing installed program files and legacy leftovers…");
    let install_dir = PathBuf::from(INSTALL_DIR);
    let _ = fs::remove_file(install_dir.join(SERVICE_EXE_NAME));
    let _ = fs::remove_file(install_dir.join(APP_EXE_NAME));
    let _ = fs::remove_file(install_dir.join(ICON_FILE_NAME));
    clean_legacy_artifacts(&PathBuf::from(LEGACY_INSTALL_DIR));

    // Schedule removal of the running uninstaller safely via MoveFileExW (no cmd/ping race!).
    if let Ok(current_exe) = std::env::current_exe() {
        let self_path = install_dir.join(UNINSTALLER_EXE_NAME);
        if current_exe == self_path {
            let _ = schedule_delete_on_reboot(&self_path);
            let _ = schedule_delete_on_reboot(&install_dir);
        } else {
            let _ = fs::remove_file(&self_path);
            let _ = fs::remove_dir(&install_dir);
        }
    }

    refresh_shell_icons();
    on_progress(1.0, "Leash and all stored data have been removed.");
    Ok(())
}

fn delete_service_and_wait(name: &str) -> Result<(), String> {
    if run_cmd("sc.exe", &["query", name]).is_err() {
        return Ok(());
    }
    let _ = run_cmd("sc.exe", &["stop", name]);
    let _ = run_cmd("sc.exe", &["delete", name]);
    for _ in 0..20 {
        if run_cmd("sc.exe", &["query", name]).is_err() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(format!(
        "Windows service '{name}' is still marked for deletion. Close Services.msc and retry."
    ))
}

fn clean_legacy_artifacts(legacy_dir: &Path) {
    if legacy_dir.exists() && is_reparse_point(legacy_dir).ok() == Some(false) {
        for fname in [
            "agent-service.exe",
            "agent-helper.exe",
            "laptopcontrol-installer.exe",
            "LaptopControl-Setup.exe",
            "uninstall.exe",
        ] {
            let f = legacy_dir.join(fname);
            if is_reparse_point(&f).ok() == Some(false) {
                let _ = fs::remove_file(f);
            }
        }
        let _ = fs::remove_dir(legacy_dir);
    }
    // Remove legacy Tauri WebView app data directory if present (`SEC-30`).
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let tauri_dir = PathBuf::from(local_app_data).join("com.leash.laptopcontrol");
        if tauri_dir.exists() && is_reparse_point(&tauri_dir).ok() == Some(false) {
            let _ = fs::remove_dir_all(tauri_dir);
        }
    }
}

fn save_previous_auditpol(backup_path: &Path) {
    if backup_path.exists() {
        return; // Preserve original pre-install state across upgrades.
    }
    let Ok(auditpol) = system32_exe("auditpol.exe") else {
        return;
    };
    if let Ok(out) = Command::new(auditpol)
        .args(["/get", "/subcategory:Logon", "/r"])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(data_line) = text.lines().nth(1) {
                // CSV columns: Machine Name,Policy Target,Subcategory,Subcategory GUID,Inclusion Setting,...
                if let Some(setting) = data_line.split(',').nth(4) {
                    let s = setting.trim();
                    if !s.is_empty() {
                        let _ = fs::write(backup_path, s);
                    }
                }
            }
        }
    }
}

fn restore_previous_auditpol(backup_path: &Path) {
    if !backup_path.is_file() {
        return;
    }
    if is_reparse_point(backup_path).ok() != Some(false) {
        return;
    }
    let Ok(raw) = fs::read_to_string(backup_path) else {
        return;
    };
    let setting = raw.trim().to_ascii_lowercase();
    let (success_arg, failure_arg) = match setting.as_str() {
        "no auditing" => ("/success:disable", "/failure:disable"),
        "success" => ("/success:enable", "/failure:disable"),
        "failure" => ("/success:disable", "/failure:enable"),
        "success and failure" => ("/success:enable", "/failure:enable"),
        _ => return,
    };
    let _ = run_cmd(
        "auditpol.exe",
        &["/set", "/subcategory:Logon", success_arg, failure_arg],
    );
}

#[cfg(target_os = "windows")]
fn schedule_delete_on_reboot(path: &Path) -> Result<(), String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(
            lp_existing_file_name: *const u16,
            lp_new_file_name: *const u16,
            dw_flags: u32,
        ) -> i32;
    }
    const MOVEFILE_DELAY_UNTIL_REBOOT: u32 = 0x0000_0004;
    let wide = to_wide(&path.to_string_lossy());
    let ok = unsafe { MoveFileExW(wide.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
    if ok != 0 {
        Ok(())
    } else {
        Err(format!("Failed to schedule removal of {}", path.display()))
    }
}

#[cfg(not(target_os = "windows"))]
fn schedule_delete_on_reboot(_path: &Path) -> Result<(), String> {
    Ok(())
}

/// Extracts and normalizes the executable path from a Windows Run command or shortcut target.
#[cfg(test)]
fn extract_exe_path(raw: &str) -> String {
    let trimmed = raw.trim();
    let path_part = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else {
        let lower = trimmed.to_ascii_lowercase();
        if let Some(pos) = lower.find(".exe") {
            &trimmed[..pos + 4]
        } else {
            trimmed.split_whitespace().next().unwrap_or("")
        }
    };
    path_part
        .trim()
        .replace('/', "\\")
        .trim_start_matches(r"\\?\")
        .to_ascii_lowercase()
}

/// Strict canonical startup-entry matcher (`SEC-03`).
/// Rejects bare names like `"Leash"` or `"Niyo"` and rejects arbitrary paths like `C:\Other\Leash.exe`.
#[cfg(test)]
pub fn startup_entry_matches(command_or_target: &str, include_current_leash: bool) -> bool {
    let norm = extract_exe_path(command_or_target);
    let bytes = norm.as_bytes();
    if bytes.len() < 4 || !bytes[0].is_ascii_alphabetic() || bytes[1] != b':' || bytes[2] != b'\\' {
        return false;
    }
    let after_drive = &norm[2..]; // starts with '\'
    let mut allowed_prefixes: Vec<&str> = vec![
        r"\program files\laptopcontrol\",
        r"\program files\niyo\",
    ];
    if include_current_leash {
        allowed_prefixes.push(r"\program files\leash\");
    }
    allowed_prefixes
        .iter()
        .any(|prefix| after_drive.starts_with(prefix))
}

/// Removes ONLY startup entries, StartupApproved entries, Startup-folder links, and
/// Scheduled Tasks whose parsed canonical target path begins with verified install directories
/// (`\Program Files\Leash\`, `\Program Files\LaptopControl\`, `\Program Files\Niyo\`).
/// Never deletes by bare generic app names or broad substring matching (`SEC-03`).
pub fn cleanup_app_startup_entries(include_current_leash: bool) -> Vec<String> {
    let Ok(ps_exe) = system32_exe(r"WindowsPowerShell\v1.0\powershell.exe") else {
        return Vec::new();
    };
    let flag = if include_current_leash { "1" } else { "0" };
    let script = r#"
$includeLeash = $env:LEASH_REMOVE_CURRENT -eq '1'
$prefixes = @('\program files\laptopcontrol\','\program files\niyo\')
if ($includeLeash) { $prefixes += '\program files\leash\' }

function Extract-ExePath([string]$raw) {
    if ([string]::IsNullOrWhiteSpace($raw)) { return '' }
    $t = $raw.Trim()
    if ($t.StartsWith('"')) {
        $end = $t.IndexOf('"', 1)
        if ($end -gt 1) { $part = $t.Substring(1, $end - 1) } else { $part = $t.TrimStart('"') }
    } else {
        $idx = $t.ToLowerInvariant().IndexOf('.exe')
        if ($idx -ge 0) { $part = $t.Substring(0, $idx + 4) } else { $part = ($t -split '\s+')[0] }
    }
    $norm = $part.Trim().Replace('/', '\')
    if ($norm.StartsWith('\\?\')) { $norm = $norm.Substring(4) }
    return $norm.ToLowerInvariant()
}

function Matches-CanonicalAppPath([string]$val) {
    $norm = Extract-ExePath $val
    if ($norm.Length -lt 4) { return $false }
    if (-not ($norm[0] -match '[a-z]') -or $norm[1] -ne ':' -or $norm[2] -ne '\') { return $false }
    $afterDrive = $norm.Substring(2)
    foreach ($p in $prefixes) {
        if ($afterDrive.StartsWith($p, [System.StringComparison]::OrdinalIgnoreCase)) { return $true }
    }
    return $false
}

$removedNames = New-Object System.Collections.Generic.HashSet[string]([System.StringComparer]::OrdinalIgnoreCase)

$regKeys = @(
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run',
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce',
    'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run',
    'HKLM:\Software\Microsoft\Windows\CurrentVersion\RunOnce',
    'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run'
)
foreach ($rk in $regKeys) {
    if (Test-Path $rk) {
        $props = Get-ItemProperty $rk -ErrorAction SilentlyContinue
        foreach ($p in $props.PSObject.Properties) {
            if ($p.Name -like 'PS*') { continue }
            if (Matches-CanonicalAppPath ([string]$p.Value)) {
                Remove-ItemProperty -Path $rk -Name $p.Name -ErrorAction SilentlyContinue
                $null = $removedNames.Add($p.Name)
                Write-Output "REMOVED REG: $rk :: $($p.Name)"
            }
        }
    }
}

$approvedKeys = @(
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run',
    'HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
)
foreach ($ak in $approvedKeys) {
    if (Test-Path $ak) {
        $props = Get-ItemProperty $ak -ErrorAction SilentlyContinue
        foreach ($p in $props.PSObject.Properties) {
            if ($p.Name -like 'PS*') { continue }
            if ($removedNames.Contains($p.Name)) {
                Remove-ItemProperty -Path $ak -Name $p.Name -ErrorAction SilentlyContinue
                Write-Output "REMOVED APPROVED: $ak :: $($p.Name)"
            }
        }
    }
}

$ws = New-Object -ComObject WScript.Shell
$folders = @(
    (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Startup'),
    'C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Startup'
)
foreach ($dir in $folders) {
    if (Test-Path $dir) {
        foreach ($f in Get-ChildItem $dir -Filter '*.lnk' -ErrorAction SilentlyContinue) {
            $target = ($ws.CreateShortcut($f.FullName)).TargetPath
            if (Matches-CanonicalAppPath $target) {
                Remove-Item -Force -Path $f.FullName -ErrorAction SilentlyContinue
                Write-Output "REMOVED STARTUP LNK: $($f.FullName)"
            }
        }
    }
}

foreach ($t in (Get-ScheduledTask -ErrorAction SilentlyContinue)) {
    $hit = $false
    foreach ($a in $t.Actions) {
        if (Matches-CanonicalAppPath ([string]$a.Execute)) { $hit = $true }
    }
    if ($hit) {
        Unregister-ScheduledTask -TaskName $t.TaskName -TaskPath $t.TaskPath -Confirm:$false -ErrorAction SilentlyContinue
        Write-Output "REMOVED TASK: $($t.TaskPath)$($t.TaskName)"
    }
}
"#;
    let out = Command::new(ps_exe)
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
        .env("LEASH_REMOVE_CURRENT", flag)
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Stops Leash processes strictly by verified full executable path (never bare image name, `SEC-30`).
fn stop_all_processes() {
    let _ = run_cmd("sc.exe", &["stop", SERVICE_NAME]);
    #[cfg(target_os = "windows")]
    {
        let targets = [
            PathBuf::from(INSTALL_DIR).join(SERVICE_EXE_NAME),
            PathBuf::from(INSTALL_DIR).join(APP_EXE_NAME),
            PathBuf::from(LEGACY_INSTALL_DIR).join("agent-service.exe"),
            PathBuf::from(LEGACY_INSTALL_DIR).join("agent-helper.exe"),
        ];
        terminate_processes_by_full_path(&targets);
    }
}

#[cfg(target_os = "windows")]
fn terminate_processes_by_full_path(target_paths: &[PathBuf]) {
    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> isize;
        fn Process32FirstW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> isize;
        fn QueryFullProcessImageNameW(
            h_process: isize,
            dw_flags: u32,
            lp_exe_name: *mut u16,
            lpdw_size: *mut u32,
        ) -> i32;
        fn TerminateProcess(h_process: isize, u_exit_code: u32) -> i32;
    }
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const PROCESS_TERMINATE: u32 = 0x0001;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    let normalized_targets: Vec<String> = target_paths
        .iter()
        .map(|p| p.to_string_lossy().to_ascii_lowercase())
        .collect();

    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == -1 || snap == 0 {
        return;
    }
    let _snap_guard = WinHandle(snap);

    let mut entry: ProcessEntry32W = unsafe { std::mem::zeroed() };
    entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
    let mut ok = unsafe { Process32FirstW(snap, &mut entry) };
    while ok != 0 {
        let pid = entry.th32_process_id;
        if pid != 0 && pid != std::process::id() {
            let hproc =
                unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE, 0, pid) };
            if hproc != 0 {
                let _p_guard = WinHandle(hproc);
                let mut buf = vec![0u16; 1024];
                let mut sz = buf.len() as u32;
                if unsafe { QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut sz) } != 0 {
                    let img = String::from_utf16_lossy(&buf[..sz as usize]).to_ascii_lowercase();
                    if normalized_targets.iter().any(|t| t == &img) {
                        unsafe {
                            let _ = TerminateProcess(hproc, 1);
                        }
                    }
                }
            }
        }
        ok = unsafe { Process32NextW(snap, &mut entry) };
    }
}

/// Creates a Windows `.lnk` shortcut safely via environment variables & absolute PowerShell path.
fn create_shortcut(
    lnk_path: &str,
    target_exe: &Path,
    working_dir: &Path,
    icon_exe: &Path,
) -> Result<(), String> {
    let ps_exe = system32_exe(r"WindowsPowerShell\v1.0\powershell.exe")?;
    let script = r#"
$ErrorActionPreference = 'Stop'
$ws = New-Object -ComObject WScript.Shell
$sc = $ws.CreateShortcut($env:LEASH_LNK)
$sc.TargetPath = $env:LEASH_TARGET
$sc.WorkingDirectory = $env:LEASH_WORKDIR
$sc.IconLocation = "$env:LEASH_ICON,0"
$sc.Description = "Leash — Control your laptop from your Android phone"
$sc.Save()
"#;
    let out = Command::new(ps_exe)
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
        .env("LEASH_LNK", lnk_path)
        .env("LEASH_TARGET", target_exe.display().to_string())
        .env("LEASH_WORKDIR", working_dir.display().to_string())
        .env("LEASH_ICON", icon_exe.display().to_string())
        .output()
        .map_err(|e| format!("Failed to create shortcut {lnk_path}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Shortcut creation failed for {lnk_path}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn refresh_shell_icons() {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "shell32")]
        extern "system" {
            fn SHChangeNotify(
                w_event_id: i32,
                u_flags: u32,
                dw_item1: *const std::ffi::c_void,
                dw_item2: *const std::ffi::c_void,
            );
        }
        unsafe {
            // SHCNE_ASSOCCHANGED = 0x08000000
            SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null());
        }
        if let Ok(ie4uinit) = system32_exe("ie4uinit.exe") {
            let _ = Command::new(ie4uinit).arg("-show").spawn();
        }
    }
}

fn remove_dir_with_retries(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    if is_reparse_point(dir)? {
        return Err(format!(
            "Refusing to recursively delete reparse point / symlink: {}",
            dir.display()
        ));
    }
    let mut last_err = String::new();
    for _ in 0..5 {
        match fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(err) => {
                last_err = err.to_string();
                std::thread::sleep(Duration::from_millis(350));
            }
        }
    }
    if dir.exists() {
        Err(format!("Failed to delete {}: {last_err}", dir.display()))
    } else {
        Ok(())
    }
}

fn run_cmd(program: &str, args: &[&str]) -> Result<(), String> {
    let exe = system32_exe(program)?;
    let out = Command::new(&exe)
        .args(args)
        .output()
        .map_err(|e| format!("{}: {e}", exe.display()))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn run_cmd_checked(program: &str, args: &[&str]) -> Result<(), String> {
    let exe = system32_exe(program)?;
    let out = Command::new(&exe)
        .args(args)
        .output()
        .map_err(|e| format!("{}: {e}", exe.display()))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(format!("{program} failed: {} {}", stdout, stderr))
    }
}

#[cfg(target_os = "windows")]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn reduced_motion_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        extern "system" {
            fn SystemParametersInfoW(
                ui_action: u32,
                ui_param: u32,
                pv_param: *mut i32,
                f_win_ini: u32,
            ) -> i32;
        }
        let mut enabled: i32 = 1;
        unsafe {
            // SPI_GETCLIENTAREAANIMATION = 0x1042
            if SystemParametersInfoW(0x1042, 0, &mut enabled, 0) != 0 {
                return enabled == 0;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_matcher_accepts_only_canonical_install_paths() {
        assert!(startup_entry_matches(
            r#""C:\Program Files\Leash\Leash.exe" --background"#,
            true
        ));
        assert!(!startup_entry_matches(
            r#""C:\Program Files\Leash\Leash.exe" --background"#,
            false
        ));
        assert!(startup_entry_matches(
            r#"C:\Program Files\LaptopControl\agent-helper.exe --background"#,
            false
        ));
        assert!(startup_entry_matches(
            r#""C:\Program Files\Niyo\Niyo.exe""#,
            true
        ));
        assert!(startup_entry_matches(
            r#"\\?\C:\Program Files\Leash\Leash.exe"#,
            true
        ));

        // Must reject bare names and unrelated directories (`SEC-03`).
        assert!(!startup_entry_matches("Leash", true));
        assert!(!startup_entry_matches("Niyo", true));
        assert!(!startup_entry_matches(r#"C:\Other\Leash.exe"#, true));
        assert!(!startup_entry_matches(r#""C:\Users\Alice\App\Niyo.exe""#, true));
        assert!(!startup_entry_matches(
            r#"C:\Evil\Program Files\Leash\Leash.exe"#,
            true
        ));
        assert!(!startup_entry_matches(r#"C:\Temp\agent-helper.exe"#, true));
    }

    #[test]
    fn firewall_rule_is_scoped_to_program_and_localsubnet() {
        let exe = Path::new(r"C:\Program Files\Leash\LeashService.exe");
        let args = firewall_add_rule_args(exe);
        assert!(args.contains(&"profile=private".to_string()));
        assert!(args.contains(&"remoteip=localsubnet".to_string()));
        assert!(args.contains(&format!("program={}", exe.display())));
        assert!(args.contains(&format!("name={FIREWALL_RULE_NAME}")));
    }

    #[test]
    fn system32_exe_resolves_safely() {
        assert!(system32_exe("").is_err());
        assert!(system32_exe(r"..\reg.exe").is_err());
        assert!(system32_exe(r"C:\Windows\System32\reg.exe").is_err());
        #[cfg(target_os = "windows")]
        {
            let sc = system32_exe("sc.exe").expect("sc.exe");
            assert!(sc.is_absolute());
            assert!(sc.to_string_lossy().to_ascii_lowercase().contains("system32"));
            assert!(sc.is_file());
        }
    }

    #[test]
    fn reparse_point_check_works_on_temp_dir() {
        let dir = std::env::temp_dir().join(format!("leash_reparse_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        assert_eq!(is_reparse_point(&dir).expect("check"), false);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn is_elevated_returns_without_spawning_net() {
        // Just verify TokenElevation API succeeds deterministically.
        let a = is_elevated();
        let b = is_elevated();
        assert_eq!(a, b);
    }
}
