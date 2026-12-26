#Requires -RunAsAdministrator
$ErrorActionPreference = "Continue"
$ServiceName = "LaptopControlService"

Stop-Service $ServiceName -Force -ErrorAction SilentlyContinue
sc.exe delete $ServiceName | Out-Null
Remove-NetFirewallRule -DisplayName "LaptopControl HTTPS (Private)" -ErrorAction SilentlyContinue | Out-Null

Write-Host "$ServiceName removed. Local data in %ProgramData%\LaptopControl was left intact."
