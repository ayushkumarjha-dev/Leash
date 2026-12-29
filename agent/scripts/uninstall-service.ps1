#Requires -RunAsAdministrator
param(
    [switch]$PurgeData
)

$ErrorActionPreference = "Stop"
$ServiceNames = @("LeashService", "LaptopControlService")
$FirewallRules = @("Leash HTTPS (Private)", "LaptopControl HTTPS (Private)")
$DataDir = "C:\ProgramData\LaptopControl"
$Sys32 = [System.Environment]::SystemDirectory
$ScExe = Join-Path $Sys32 "sc.exe"

foreach ($svc in $ServiceNames) {
    $existing = Get-Service -Name $svc -ErrorAction SilentlyContinue
    if ($null -ne $existing) {
        if ($existing.Status -ne "Stopped") {
            Stop-Service -Name $svc -Force -ErrorAction SilentlyContinue
        }
        & $ScExe delete $svc | Out-Null
        if ($LASTEXITCODE -ne 0 -and $LASTEXITCODE -ne 1060) {
            throw "sc.exe delete $svc failed with exit code $LASTEXITCODE."
        }
        Write-Host "Removed service: $svc"
    }
}

foreach ($rule in $FirewallRules) {
    $found = Get-NetFirewallRule -DisplayName $rule -ErrorAction SilentlyContinue
    if ($null -ne $found) {
        $found | Remove-NetFirewallRule -ErrorAction Stop
        Write-Host "Removed firewall rule: $rule"
    }
}

if ($PurgeData) {
    if (Test-Path -LiteralPath $DataDir) {
        $item = Get-Item -LiteralPath $DataDir -Force
        if (($item.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
            throw "Refusing to purge reparse point / symlink: $DataDir"
        }
        Remove-Item -LiteralPath $DataDir -Recurse -Force -ErrorAction Stop
        Write-Host "Deleted data directory: $DataDir"
    }
} else {
    Write-Host "Local data in $DataDir was left intact. Re-run with -PurgeData to delete it permanently."
}

Write-Host @"
Manual cleanup note:
This script removes only the background service and firewall rules.
To also remove Leash.exe, HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Leash,
Start Menu/Desktop shortcuts, and Installed Apps entries, run Leash-Uninstall.exe
from "C:\Program Files\Leash" or Settings > Apps > Installed apps.
"@
