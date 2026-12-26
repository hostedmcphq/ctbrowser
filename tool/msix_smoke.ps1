<#
.SYNOPSIS
  The MSIX install test (docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md).

.DESCRIPTION
  Trusts the test copy's certificate on this machine only, installs the package, and runs the
  e2e modes that touch the system through the package's execution alias, so each runs as the
  packaged app. Needs an e2e test copy from tool/build_msix.ps1 -Test -Features e2e, and an
  elevated shell (the certificate goes to LocalMachine\TrustedPeople). Removes the package and
  the certificate at the end. Exits 1 unless every mode passes.

.EXAMPLE
  tool/msix_smoke.ps1 -Package target\msix\1.0.0\CTBrowser-1.0.0-x64-e2e-test.msix -Thumbprint <hex>
#>
param(
  [Parameter(Mandatory = $true)][string]$Package,
  [Parameter(Mandatory = $true)][string]$Thumbprint,
  [string[]]$Modes = @('opened', 'downloads', 'securedns', 'profiles', 'share', 'single', 'permission', 'camera', 'quit'),
  # It removes an installed CTBrowser and its data first: only on CI, or with this switch on a
  # throwaway machine.
  [switch]$AllowRemove
)
$ErrorActionPreference = 'Stop'
if (-not $env:CI -and -not $AllowRemove) {
  throw 'tool/msix_smoke.ps1 removes an installed CTBrowser and its data; give -AllowRemove on a throwaway machine'
}

$cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Thumbprint -eq $Thumbprint }
if (-not $cert) { throw "no certificate $Thumbprint in CurrentUser\My" }
$cer = Join-Path ([System.IO.Path]::GetTempPath()) 'ctbrowser-test.cer'
Export-Certificate -Cert $cert -FilePath $cer | Out-Null
Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null

Get-AppxPackage -Name '*CTBrowser*' | Remove-AppxPackage -ErrorAction SilentlyContinue
Add-AppxPackage -Path $Package
$installed = Get-AppxPackage -Name '*CTBrowser*'
if (-not $installed) { throw 'the package did not install' }
"installed $($installed.PackageFullName)"

# The execution alias starts the packaged app with this console's environment.
$alias = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\ctbrowser.exe'
if (-not (Test-Path $alias)) { throw "no execution alias at $alias" }

$logs = Join-Path ([System.IO.Path]::GetTempPath()) 'msix-smoke'
New-Item -ItemType Directory -Force $logs | Out-Null
$failed = $false
try {
  foreach ($m in $Modes) {
    $d = Join-Path $env:TEMP ('e2e-' + [guid]::NewGuid())
    New-Item -ItemType Directory -Force (Join-Path $d 'downloads') | Out-Null
    $env:CT_DESKTOP_CHECK = $m; $env:CT_DESKTOP_DATA = $d; $env:CT_DESKTOP_DOWNLOADS = "$d\downloads"
    $out = Join-Path $logs "$m.out"; $err = Join-Path $logs "$m.err"
    $p = Start-Process -FilePath $alias -RedirectStandardOutput $out -RedirectStandardError $err -PassThru -NoNewWindow
    if (-not $p.WaitForExit(300000)) { $p.Kill(); "${m}: TIMEOUT"; $failed = $true; continue }
    $line = Get-Content $out -ErrorAction SilentlyContinue | Select-String 'CT_DESKTOP' | Select-Object -Last 1
    "${m}: $line"
    $ok = if ($m -eq 'quit') { [bool]$line } else { "$line" -match '"pass":true' }
    if (-not $ok) { $failed = $true }
  }
} finally {
  Remove-Item Env:CT_DESKTOP_CHECK, Env:CT_DESKTOP_DATA, Env:CT_DESKTOP_DOWNLOADS -ErrorAction SilentlyContinue
  Get-Process ctbrowser, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force
  Get-AppxPackage -Name '*CTBrowser*' | Remove-AppxPackage -ErrorAction SilentlyContinue
  Get-ChildItem Cert:\LocalMachine\TrustedPeople | Where-Object { $_.Thumbprint -eq $Thumbprint } | Remove-Item
}
'SMOKE_DONE'
if ($failed) { exit 1 }
