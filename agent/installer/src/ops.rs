//! Core Windows install, uninstall, UAC elevation, Start Menu app registration,
//! service setup, and complete cleanup logic for Leash.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub const SERVICE_NAME: &str = "LaptopControlService";
pub const INSTALL_DIR: &str = r"C:\Program Files\Leash";
pub const LEGACY_INSTALL_DIR: &str = r"C:\Program Files\LaptopControl";
pub const DATA_DIR: &str = r"C:\ProgramData\LaptopControl";
pub const APP_EXE_NAME: &str = "Leash.exe";
pub const SERVICE_EXE_NAME: &str = "LeashService.exe";
pub const UNINSTALLER_EXE_NAME: &str = "Leash-Uninstall.exe";
pub const ICON_FILE_NAME: &str = "leash.ico";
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

pub fn embedded_binaries_ready() -> bool {
    !SERVICE_BYTES.is_empty() && !HELPER_BYTES.is_empty()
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
    if run_cmd("reg", &["query", UNINSTALL_REG_KEY]).is_ok()
        || run_cmd("reg", &["query", LEGACY_UNINSTALL_REG_KEY]).is_ok()
    {
        return true;
    }
    run_cmd("sc.exe", &["query", SERVICE_NAME]).is_ok()
}

pub fn is_elevated() -> bool {
    Command::new("net")
        .args(["session"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn relaunch_elevated(extra_args: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = exe.display().to_string();
    let script = if extra_args.is_empty() {
        "Start-Process -FilePath $env:LC_EXE -Verb RunAs".to_string()
    } else {
        "Start-Process -FilePath $env:LC_EXE -ArgumentList $env:LC_ARGS -Verb RunAs".to_string()
    };
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .env("LC_EXE", exe_str)
        .env("LC_ARGS", extra_args)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("Administrator permission was cancelled or denied.".to_string())
    }
}

pub fn open_leash() -> Result<(), String> {
    let app_exe = PathBuf::from(INSTALL_DIR).join(APP_EXE_NAME);
    if !app_exe.exists() {
        return Err(format!("Could not find {}", app_exe.display()));
    }
    Command::new(&app_exe)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not launch Leash: {e}"))
}

/// Installs Leash as a proper Windows desktop app (Start Menu entry, Desktop shortcut,
/// App Paths, embedded app icon, Installed apps entry, and background service).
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
    let service_exe = install_dir.join(SERVICE_EXE_NAME);
    let app_exe = install_dir.join(APP_EXE_NAME);
    let uninstaller_exe = install_dir.join(UNINSTALLER_EXE_NAME);
    let icon_path = install_dir.join(ICON_FILE_NAME);

    on_progress(0.08, 0, "Preparing installation…");
    stop_all_processes();
    std::thread::sleep(Duration::from_millis(500));

    on_progress(0.24, 1, "Installing Leash app files…");
    fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Failed to create {}: {e}", install_dir.display()))?;
    fs::write(&service_exe, SERVICE_BYTES)
        .map_err(|e| format!("Failed to write {SERVICE_EXE_NAME}: {e}"))?;
    fs::write(&app_exe, HELPER_BYTES)
        .map_err(|e| format!("Failed to write {APP_EXE_NAME}: {e}"))?;
    fs::write(&icon_path, ICON_BYTES)
        .map_err(|e| format!("Failed to write {ICON_FILE_NAME}: {e}"))?;
    if let Ok(current_exe) = std::env::current_exe() {
        if current_exe != uninstaller_exe {
            let _ = fs::copy(&current_exe, &uninstaller_exe);
        }
    }

    // Remove legacy C:\Program Files\LaptopControl binaries if upgrading.
    if legacy_dir.exists() {
        let _ = fs::remove_file(legacy_dir.join("agent-service.exe"));
        let _ = fs::remove_file(legacy_dir.join("agent-helper.exe"));
        let _ = fs::remove_file(legacy_dir.join("laptopcontrol-installer.exe"));
        let _ = fs::remove_dir(&legacy_dir);
    }

    on_progress(0.45, 2, "Registering background service…");
    let _ = run_cmd("sc.exe", &["delete", SERVICE_NAME]);
    std::thread::sleep(Duration::from_millis(300));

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
    let _ = run_cmd(
        "sc.exe",
        &[
            "description",
            SERVICE_NAME,
            "Secure remote power control, performance metrics, and camera alerts for Leash.",
        ],
    );
    let _ = run_cmd(
        "sc.exe",
        &[
            "failure",
            SERVICE_NAME,
            "reset=",
            "86400",
            "actions=",
            "restart/5000/restart/15000/restart/60000",
        ],
    );

    on_progress(0.62, 3, "Configuring camera security events and firewall…");
    let _ = run_cmd("auditpol", &["/set", "/subcategory:Logon", "/failure:enable"]);
    let _ = run_cmd(
        "netsh",
        &[
            "advfirewall",
            "firewall",
            "delete",
            "rule",
            &format!("name={LEGACY_FIREWALL_RULE_NAME}"),
        ],
    );
    let _ = run_cmd(
        "netsh",
        &[
            "advfirewall",
            "firewall",
            "delete",
            "rule",
            &format!("name={FIREWALL_RULE_NAME}"),
        ],
    );
    let _ = run_cmd(
        "netsh",
        &[
            "advfirewall",
            "firewall",
            "add",
            "rule",
            &format!("name={FIREWALL_RULE_NAME}"),
            "dir=in",
            "action=allow",
            "protocol=TCP",
            "localport=8443",
            "profile=private",
        ],
    );

    on_progress(0.78, 4, "Adding Leash to Start Menu and Windows Search…");
    create_shortcut(START_MENU_LINK, &app_exe, &install_dir, &app_exe)?;
    create_shortcut(DESKTOP_LINK, &app_exe, &install_dir, &app_exe)?;

    // Register AppUserModelId for native Windows 11 notifications & taskbar grouping.
    let aumid_key = format!(r"HKCU\Software\Classes\AppUserModelId\{APP_USER_MODEL_ID}");
    let _ = run_cmd("reg", &["add", &aumid_key, "/v", "DisplayName", "/t", "REG_SZ", "/d", "Leash", "/f"]);
    let _ = run_cmd(
        "reg",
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
    );
    let _ = run_cmd(
        "reg",
        &["add", &aumid_key, "/v", "IconBackgroundColor", "/t", "REG_SZ", "/d", "FF141413", "/f"],
    );

    // Register App Paths so typing "Leash" in Start / Run works everywhere.
    let _ = run_cmd(
        "reg",
        &["add", APP_PATHS_REG_KEY, "/ve", "/t", "REG_SZ", "/d", &app_exe.display().to_string(), "/f"],
    );
    let _ = run_cmd(
        "reg",
        &["add", APP_PATHS_REG_KEY, "/v", "Path", "/t", "REG_SZ", "/d", &install_dir.display().to_string(), "/f"],
    );

    // Clean ALL old/duplicate Leash, LaptopControl, and Niyo startup entries across
    // Run/RunOnce (HKCU/HKLM/WOW6432Node), StartupApproved, Startup folders, and Scheduled Tasks.
    // Only entries whose exact name or target path belongs to this app are deleted.
    let _ = cleanup_app_startup_entries(true);

    // Keep exactly one silent sign-in startup entry for the window/tray helper.
    let quoted_app = format!("\"{}\" --background", app_exe.display());
    let _ = run_cmd(
        "reg",
        &["add", HKCU_RUN_KEY, "/v", RUN_VALUE_NAME, "/t", "REG_SZ", "/d", &quoted_app, "/f"],
    );

    // Windows Settings > Apps > Installed apps registration with icon & size.
    let _ = run_cmd("reg", &["delete", LEGACY_UNINSTALL_REG_KEY, "/f"]);
    let uninstall_cmd = format!("\"{}\" --uninstall", uninstaller_exe.display());
    let display_icon = format!("{},0", app_exe.display());
    let estimated_kb =
        ((SERVICE_BYTES.len() + HELPER_BYTES.len() + ICON_BYTES.len()) / 1024).max(1) as u64;
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "DisplayName", "/t", "REG_SZ", "/d", "Leash", "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "DisplayIcon", "/t", "REG_SZ", "/d", &display_icon, "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "Publisher", "/t", "REG_SZ", "/d", "Leash", "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", APP_VERSION, "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "InstallLocation", "/t", "REG_SZ", "/d", INSTALL_DIR, "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "EstimatedSize", "/t", "REG_DWORD", "/d", &estimated_kb.to_string(), "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "UninstallString", "/t", "REG_SZ", "/d", &uninstall_cmd, "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "NoModify", "/t", "REG_DWORD", "/d", "1", "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "NoRepair", "/t", "REG_DWORD", "/d", "1", "/f"]);

    refresh_shell_icons();

    on_progress(0.94, 4, "Starting Leash background service…");
    run_cmd_checked("sc.exe", &["start", SERVICE_NAME])?;
    std::thread::sleep(Duration::from_millis(450));

    on_progress(1.0, 4, "Leash is installed and ready.");
    Ok(())
}

/// Completely removes Leash: service, shortcuts, registry entries, installed files,
/// AND all stored data (pairing DB, Argon2 PIN hash, relay token, certs, and photos).
pub fn uninstall_all_with_progress(
    on_progress: &mut dyn FnMut(f32, &str),
) -> Result<(), String> {
    on_progress(0.15, "Stopping Leash service and desktop app…");
    stop_all_processes();
    std::thread::sleep(Duration::from_millis(650));

    on_progress(0.32, "Removing background service…");
    let _ = run_cmd("sc.exe", &["delete", SERVICE_NAME]);

    on_progress(0.50, "Removing Start Menu shortcut, firewall rule, and registry entries…");
    let _ = fs::remove_file(START_MENU_LINK);
    let _ = fs::remove_file(DESKTOP_LINK);
    let _ = run_cmd(
        "netsh",
        &[
            "advfirewall",
            "firewall",
            "delete",
            "rule",
            &format!("name={FIREWALL_RULE_NAME}"),
        ],
    );
    let _ = run_cmd(
        "netsh",
        &[
            "advfirewall",
            "firewall",
            "delete",
            "rule",
            &format!("name={LEGACY_FIREWALL_RULE_NAME}"),
        ],
    );
    let _ = cleanup_app_startup_entries(true);
    let _ = run_cmd("reg", &["delete", UNINSTALL_REG_KEY, "/f"]);
    let _ = run_cmd("reg", &["delete", LEGACY_UNINSTALL_REG_KEY, "/f"]);
    let _ = run_cmd("reg", &["delete", APP_PATHS_REG_KEY, "/f"]);
    let _ = run_cmd("reg", &["delete", AUMID_REG_KEY, "/f"]);

    on_progress(0.72, "Deleting pairing data, PIN, relay token, and photos…");
    remove_dir_with_retries(Path::new(DATA_DIR))?;

    on_progress(0.88, "Removing installed program files…");
    let install_dir = PathBuf::from(INSTALL_DIR);
    let _ = fs::remove_file(install_dir.join(SERVICE_EXE_NAME));
    let _ = fs::remove_file(install_dir.join(APP_EXE_NAME));
    let _ = fs::remove_file(install_dir.join(ICON_FILE_NAME));

    let legacy_dir = PathBuf::from(LEGACY_INSTALL_DIR);
    let _ = fs::remove_file(legacy_dir.join("agent-service.exe"));
    let _ = fs::remove_file(legacy_dir.join("agent-helper.exe"));
    let _ = fs::remove_file(legacy_dir.join("laptopcontrol-installer.exe"));
    let _ = fs::remove_dir(&legacy_dir);

    // Schedule removal of the uninstaller itself after exit (when running from Program Files).
    if let Ok(current_exe) = std::env::current_exe() {
        let self_path = install_dir.join(UNINSTALLER_EXE_NAME);
        if current_exe == self_path {
            let _ = Command::new("cmd.exe")
                .args([
                    "/C",
                    "ping -n 3 127.0.0.1 >nul & del /F /Q \"C:\\Program Files\\Leash\\Leash-Uninstall.exe\" & rmdir \"C:\\Program Files\\Leash\"",
                ])
                .spawn();
        } else {
            let _ = fs::remove_file(&self_path);
            let _ = fs::remove_dir(&install_dir);
        }
    }

    refresh_shell_icons();
    on_progress(1.0, "Leash and all stored data have been removed.");
    Ok(())
}

/// Removes only startup entries, StartupApproved entries, Startup-folder links, and
/// Scheduled Tasks whose exact name or target path belongs to Leash / LaptopControl / Niyo.
pub fn cleanup_app_startup_entries(include_current_leash: bool) -> Vec<String> {
    let flag = if include_current_leash { "1" } else { "0" };
    let script = r#"
$includeLeash = $env:LEASH_REMOVE_CURRENT -eq '1'
$exactNames = @('LaptopControlHelper','LaptopControl','Niyo','NiyoHelper','NiyoDesktop','LeashHelper')
if ($includeLeash) { $exactNames += 'Leash' }
$pathMarkers = @('\Program Files\Leash\','\Program Files\LaptopControl\','\Program Files\Niyo\','\agent-helper.exe','\niyo.exe')
if ($includeLeash) { $pathMarkers += '\Leash.exe' }

function Matches-App($name, $val) {
    if ($exactNames -contains $name) { return $true }
    if ($val) {
        $s = [string]$val
        foreach ($m in $pathMarkers) {
            if ($s.IndexOf($m, [System.StringComparison]::OrdinalIgnoreCase) -ge 0) { return $true }
        }
    }
    return $false
}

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
            if (Matches-App $p.Name $p.Value) {
                Remove-ItemProperty -Path $rk -Name $p.Name -ErrorAction SilentlyContinue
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
            if ($exactNames -contains $p.Name) {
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
            $base = [System.IO.Path]::GetFileNameWithoutExtension($f.Name)
            $target = ($ws.CreateShortcut($f.FullName)).TargetPath
            if (Matches-App $base $target) {
                Remove-Item -Force -Path $f.FullName -ErrorAction SilentlyContinue
                Write-Output "REMOVED STARTUP LNK: $($f.FullName)"
            }
        }
    }
}

foreach ($t in (Get-ScheduledTask -ErrorAction SilentlyContinue)) {
    $hit = $exactNames -contains $t.TaskName
    if (-not $hit) {
        foreach ($a in $t.Actions) {
            if (Matches-App '' $a.Execute) { $hit = $true }
        }
    }
    if ($hit) {
        Unregister-ScheduledTask -TaskName $t.TaskName -TaskPath $t.TaskPath -Confirm:$false -ErrorAction SilentlyContinue
        Write-Output "REMOVED TASK: $($t.TaskPath)$($t.TaskName)"
    }
}
"#;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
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

fn stop_all_processes() {
    let _ = run_cmd("sc.exe", &["stop", SERVICE_NAME]);
    for proc_name in [
        SERVICE_EXE_NAME,
        APP_EXE_NAME,
        "agent-service.exe",
        "agent-helper.exe",
    ] {
        let _ = run_cmd("taskkill", &["/F", "/IM", proc_name]);
    }
}

/// Creates a Windows `.lnk` shortcut safely via environment variables (no command injection).
fn create_shortcut(
    lnk_path: &str,
    target_exe: &Path,
    working_dir: &Path,
    icon_exe: &Path,
) -> Result<(), String> {
    let script = r#"
$ws = New-Object -ComObject WScript.Shell
$sc = $ws.CreateShortcut($env:LEASH_LNK)
$sc.TargetPath = $env:LEASH_TARGET
$sc.WorkingDirectory = $env:LEASH_WORKDIR
$sc.IconLocation = "$env:LEASH_ICON,0"
$sc.Description = "Leash — Control your laptop from your Android phone"
$sc.Save()
"#;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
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
        let _ = Command::new("ie4uinit.exe").arg("-show").spawn();
    }
}

fn remove_dir_with_retries(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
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
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn run_cmd_checked(program: &str, args: &[&str]) -> Result<(), String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(format!("{program} failed: {} {}", stdout, stderr))
    }
}

pub fn reduced_motion_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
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
