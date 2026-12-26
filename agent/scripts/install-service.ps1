#Requires -RunAsAdministrator
param(
    [string]$ServiceExe = "$PSScriptRoot\..\target\release\agent-service.exe",
    [int]$Port = 8443
)

$ErrorActionPreference = "Stop"
$ServiceName = "LaptopControlService"

if (-not (Test-Path $ServiceExe)) {
    throw "agent-service.exe not found at $ServiceExe. Run 'cargo build --release' in /agent first."
}

$resolved = (Resolve-Path $ServiceExe).Path
Write-Host "Installing $ServiceName from $resolved..."

sc.exe create $ServiceName binPath= "`"$resolved`" --service" start= auto DisplayName= "LaptopControl Agent Service"
sc.exe description $ServiceName "Secure remote control and telemetry agent for LaptopControl."
# Auto-restart on failure (5s, 15s, 60s)
sc.exe failure $ServiceName reset= 86400 actions= restart/5000/restart/15000/restart/60000

# Allow Private/LocalSubnet only (never expose publicly)
New-NetFirewallRule -DisplayName "LaptopControl HTTPS (Private)" -Direction Inbound -Protocol TCP -LocalPort $Port -Profile Private -Action Allow -ErrorAction SilentlyContinue | Out-Null

Start-Service $ServiceName
Write-Host "$ServiceName installed and started. Never forward port $Port on your router — use Tailscale for remote access."
