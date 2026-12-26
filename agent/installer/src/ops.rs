//! Core Windows install, uninstall, UAC elevation, service registration, and cleanup logic.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

pub const SERVICE_NAME: &str = "LaptopControlService";
pub const INSTALL_DIR: &str = r"C:\Program Files\LaptopControl";
pub const UNINSTALL_REG_KEY: &str =
    r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\LaptopControl";
pub const HKCU_RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE_NAME: &str = "LaptopControlHelper";
pub const FIREWALL_RULE_NAME: &str = "LaptopControl HTTPS (Private)";

static SERVICE_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/agent-service.exe"));
static HELPER_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/agent-helper.exe"));

pub fn embedded_binaries_ready() -> bool {
    !SERVICE_BYTES.is_empty() && !HELPER_BYTES.is_empty()
}

pub fn is_elevated() -> bool {
    // `net session` succeeds only when running with Administrator privileges.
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
        Err("UAC elevation was cancelled or failed".to_string())
    }
}

pub fn install_all(log: &mut dyn FnMut(&str)) -> Result<(), String> {
    if !embedded_binaries_ready() {
        return Err(
            "Embedded binaries are empty. Build agent-service and agent-helper in --release first."
                .to_string(),
        );
    }

    let install_dir = PathBuf::from(INSTALL_DIR);
    let service_exe = install_dir.join("agent-service.exe");
    let helper_exe = install_dir.join("agent-helper.exe");
    let uninstaller_exe = install_dir.join("laptopcontrol-installer.exe");

    log("Stopping any running LaptopControl processes…");
    let _ = run_cmd("sc.exe", &["stop", SERVICE_NAME]);
    let _ = run_cmd("taskkill", &["/F", "/IM", "agent-service.exe"]);
    let _ = run_cmd("taskkill", &["/F", "/IM", "agent-helper.exe"]);
    std::thread::sleep(std::time::Duration::from_millis(500));

    log(&format!("Copying binaries to {}…", install_dir.display()));
    fs::create_dir_all(&install_dir).map_err(|e| format!("failed to create install dir: {e}"))?;
    fs::write(&service_exe, SERVICE_BYTES)
        .map_err(|e| format!("failed to write agent-service.exe: {e}"))?;
    fs::write(&helper_exe, HELPER_BYTES)
        .map_err(|e| format!("failed to write agent-helper.exe: {e}"))?;

    if let Ok(current_exe) = std::env::current_exe() {
        if current_exe != uninstaller_exe {
            let _ = fs::copy(&current_exe, &uninstaller_exe);
        }
    }

    log("Registering 24/7 Windows Service (LaptopControlService)…");
    let _ = run_cmd("sc.exe", &["delete", SERVICE_NAME]);
    std::thread::sleep(std::time::Duration::from_millis(300));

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
            "LaptopControl Agent Service",
        ],
    )?;
    let _ = run_cmd(
        "sc.exe",
        &[
            "description",
            SERVICE_NAME,
            "Secure remote control, live telemetry, and alert agent for LaptopControl.",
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

    log("Enabling Event ID 4625 logon failure auditing…");
    let _ = run_cmd("auditpol", &["/set", "/subcategory:Logon", "/failure:enable"]);

    log("Configuring Private Windows Firewall rule (TCP 8443)…");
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

    log("Enabling tray helper at Windows sign-in…");
    let quoted_helper = format!("\"{}\" --background", helper_exe.display());
    let _ = run_cmd(
        "reg",
        &[
            "add",
            HKCU_RUN_KEY,
            "/v",
            RUN_VALUE_NAME,
            "/t",
            "REG_SZ",
            "/d",
            &quoted_helper,
            "/f",
        ],
    );

    log("Registering Windows Apps & Features uninstaller…");
    let uninstall_cmd = format!("\"{}\" --uninstall", uninstaller_exe.display());
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "DisplayName", "/t", "REG_SZ", "/d", "LaptopControl", "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "Publisher", "/t", "REG_SZ", "/d", "LaptopControl", "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", "0.1.0", "/f"]);
    let _ = run_cmd("reg", &["add", UNINSTALL_REG_KEY, "/v", "UninstallString", "/t", "REG_SZ", "/d", &uninstall_cmd, "/f"]);

    log("Starting LaptopControlService…");
    run_cmd_checked("sc.exe", &["start", SERVICE_NAME])?;

    log("Launching LaptopControl tray helper…");
    let _ = Command::new(&helper_exe).spawn();

    log("Installation complete! LaptopControl is now running 24/7.");
    Ok(())
}

pub fn uninstall_all(log: &mut dyn FnMut(&str)) -> Result<(), String> {
    log("Stopping LaptopControl service and tray helper…");
    let _ = run_cmd("sc.exe", &["stop", SERVICE_NAME]);
    let _ = run_cmd("taskkill", &["/F", "/IM", "agent-service.exe"]);
    let _ = run_cmd("taskkill", &["/F", "/IM", "agent-helper.exe"]);
    std::thread::sleep(std::time::Duration::from_millis(500));

    log("Removing Windows Service…");
    let _ = run_cmd("sc.exe", &["delete", SERVICE_NAME]);

    log("Removing Firewall rule and sign-in startup entry…");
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
    let _ = run_cmd("reg", &["delete", HKCU_RUN_KEY, "/v", RUN_VALUE_NAME, "/f"]);
    let _ = run_cmd("reg", &["delete", UNINSTALL_REG_KEY, "/f"]);

    log("Removing installed program files…");
    let install_dir = PathBuf::from(INSTALL_DIR);
    let _ = fs::remove_file(install_dir.join("agent-service.exe"));
    let _ = fs::remove_file(install_dir.join("agent-helper.exe"));

    log("Uninstall complete. Pairing data in C:\\ProgramData\\LaptopControl was preserved.");
    Ok(())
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
