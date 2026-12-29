#Requires -RunAsAdministrator
param(
    [string]$ServiceExe = "$PSScriptRoot\..\target\release\agent-service.exe",
    [string]$InstallDir = "C:\Program Files\Leash",
    [ValidateRange(1, 65535)]
    [int]$Port = 8443
)

$ErrorActionPreference = "Stop"
$ServiceName = "LeashService"
$LegacyServiceName = "LaptopControlService"
$FirewallRuleName = "Leash HTTPS (Private)"
$LegacyFirewallRuleName = "LaptopControl HTTPS (Private)"
$DataDir = "C:\ProgramData\LaptopControl"
$Sys32 = [System.Environment]::SystemDirectory
$ScExe = Join-Path $Sys32 "sc.exe"
$IcaclsExe = Join-Path $Sys32 "icacls.exe"

function Assert-NotReparsePoint([string]$PathToCheck) {
    if (Test-Path -LiteralPath $PathToCheck) {
        $item = Get-Item -LiteralPath $PathToCheck -Force
        if (($item.Attributes -band [System.IO.FileAttributes]::ReparsePoint) -ne 0) {
            throw "Refusing to operate on reparse point / symlink: $PathToCheck"
        }
    }
}

function Assert-SafeSourceDir([string]$DirPath) {
    $acl = Get-Acl -LiteralPath $DirPath
    $unsafeSids = @("S-1-1-0", "S-1-5-11", "S-1-5-32-545", "S-1-5-4") # Everyone, Authenticated Users, Users, Interactive
    $writeRights = [System.Security.AccessControl.FileSystemRights]::Write -bor
                   [System.Security.AccessControl.FileSystemRights]::Modify -bor
                   [System.Security.AccessControl.FileSystemRights]::FullControl -bor
                   [System.Security.AccessControl.FileSystemRights]::AppendData -bor
                   [System.Security.AccessControl.FileSystemRights]::WriteData
    foreach ($ace in $acl.Access) {
        if ($ace.AccessControlType -ne [System.Security.AccessControl.AccessControlType]::Allow) { continue }
        try {
            $sid = $ace.IdentityReference.Translate([System.Security.Principal.SecurityIdentifier]).Value
        } catch {
            continue
        }
        if ($unsafeSids -contains $sid -and (($ace.FileSystemRights -band $writeRights) -ne 0)) {
            Write-Warning "Source directory '$DirPath' is writable by non-admin principal ($($ace.IdentityReference)). Copying into admin-only '$InstallDir'."
            return $false
        }
    }
    return $true
}

if (-not (Test-Path -LiteralPath $ServiceExe -PathType Leaf)) {
    throw "agent-service.exe not found at $ServiceExe. Run 'cargo build --release' in /agent first."
}

Assert-NotReparsePoint $ServiceExe
$resolvedSource = (Resolve-Path -LiteralPath $ServiceExe).Path
$sourceParent = Split-Path -Parent $resolvedSource
Assert-NotReparsePoint $sourceParent
$null = Assert-SafeSourceDir $sourceParent

# Validate install directory is not a reparse point and create with protected admin-only write ACLs.
if (-not (Test-Path -LiteralPath $InstallDir)) {
    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
}
Assert-NotReparsePoint $InstallDir
& $IcaclsExe $InstallDir /inheritance:r /grant:r "*S-1-5-18:(OI)(CI)F" "*S-1-5-32-544:(OI)(CI)F" "*S-1-5-32-545:(OI)(CI)RX" | Out-Null
if ($LASTEXITCODE -ne 0) {
    throw "icacls failed protecting $InstallDir (exit code $LASTEXITCODE)."
}

$targetExe = Join-Path $InstallDir "LeashService.exe"
Assert-NotReparsePoint $targetExe
$sig = Get-AuthenticodeSignature -FilePath $resolvedSource
if ($sig.Status -ne "Valid") {
    Write-Warning "Binary '$resolvedSource' is not Authenticode-signed (status: $($sig.Status))."
}

Copy-Item -LiteralPath $resolvedSource -Destination $targetExe -Force
Assert-NotReparsePoint $targetExe

# Protect C:\ProgramData\LaptopControl so standard users cannot read secrets or DB.
if (-not (Test-Path -LiteralPath $DataDir)) {
    New-Item -ItemType Directory -Path $DataDir -Force | Out-Null
}
Assert-NotReparsePoint $DataDir
& $IcaclsExe $DataDir /inheritance:r /grant:r "*S-1-5-18:(OI)(CI)F" "*S-1-5-32-544:(OI)(CI)F" | Out-Null
if ($LASTEXITCODE -ne 0) {
    throw "icacls failed protecting $DataDir (exit code $LASTEXITCODE)."
}

Write-Host "Installing $ServiceName to $targetExe..."

# Clean up any legacy or existing service registration first.
foreach ($svc in @($LegacyServiceName, $ServiceName)) {
    $existing = Get-Service -Name $svc -ErrorAction SilentlyContinue
    if ($null -ne $existing) {
        if ($existing.Status -ne "Stopped") {
            Stop-Service -Name $svc -Force -ErrorAction Stop
        }
        & $ScExe delete $svc | Out-Null
        if ($LASTEXITCODE -ne 0 -and $LASTEXITCODE -ne 1060) {
            throw "sc.exe delete $svc failed with exit code $LASTEXITCODE."
        }
    }
}

Start-Sleep -Milliseconds 500

& $ScExe create $ServiceName "binPath=" "`"$targetExe`" --service" "start=" "auto" "DisplayName=" "Leash Background Service"
if ($LASTEXITCODE -ne 0) {
    throw "sc.exe create $ServiceName failed with exit code $LASTEXITCODE."
}

& $ScExe description $ServiceName "Secure remote power control, performance metrics, and camera alerts for Leash."
if ($LASTEXITCODE -ne 0) {
    throw "sc.exe description $ServiceName failed with exit code $LASTEXITCODE."
}

# Auto-restart on failure (5s, 15s, 60s).
& $ScExe failure $ServiceName "reset=" "86400" "actions=" "restart/5000/restart/15000/restart/60000"
if ($LASTEXITCODE -ne 0) {
    throw "sc.exe failure $ServiceName failed with exit code $LASTEXITCODE."
}

# Remove existing rules before creating scoped Private/LocalSubnet rule bound to LeashService.exe.
foreach ($rule in @($LegacyFirewallRuleName, $FirewallRuleName)) {
    Get-NetFirewallRule -DisplayName $rule -ErrorAction SilentlyContinue | Remove-NetFirewallRule -ErrorAction Stop
}
New-NetFirewallRule `
    -DisplayName $FirewallRuleName `
    -Direction Inbound `
    -Protocol TCP `
    -LocalPort $Port `
    -Profile Private `
    -RemoteAddress LocalSubnet `
    -Program $targetExe `
    -Action Allow `
    -ErrorAction Stop | Out-Null

Start-Service -Name $ServiceName -ErrorAction Stop
Write-Host "$ServiceName installed and started. Never forward port $Port on your router — use your authenticated HTTPS/WSS Cloudflare relay for remote access."
