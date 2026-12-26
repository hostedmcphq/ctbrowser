<#
.SYNOPSIS
  CTBrowser's Microsoft Store package: an MSIX for x64
  (docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md).

.DESCRIPTION
  Builds the release binary with the version given, puts it in a package folder with the manifest
  (tool/msix_manifest.py) and logos made from icons/icon.png, and packs it with makeappx. The
  package for the Store is not signed: the Store signs it. With -Test, a copy is signed with a
  self-signed certificate whose subject is the Store publisher, for an install test on a machine
  that trusts that certificate; that copy is never uploaded. With -Features (e2e), only the test
  copy is made, so an e2e build cannot reach the Store.

  Prints MSIX_STORE=<path> (without -Features), MSIX_TEST=<path> and MSIX_TEST_CERT=<thumbprint>
  (with -Test), and "size <bytes> <path>" for each package.

.EXAMPLE
  tool/build_msix.ps1 -Version 1.0.0
  tool/build_msix.ps1 -Version 1.0.0 -Test -Features e2e
#>
param(
  [Parameter(Mandatory = $true)][string]$Version,
  [switch]$Test,
  [string]$Features = ""
)
$ErrorActionPreference = 'Stop'
if ($Features -and -not $Test) { throw "-Features builds only the test copy: give -Test too" }

$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$desktop = Join-Path $root 'apps/desktop'
$tauri = Join-Path $desktop 'src-tauri'
$target = 'x86_64-pc-windows-msvc'
$identity = Get-Content (Join-Path $tauri 'msix/identity.json') -Raw | ConvertFrom-Json

function Invoke-Checked([string]$exe, [string[]]$arguments) {
  & $exe @arguments
  if ($LASTEXITCODE -ne 0) { throw "$exe $($arguments -join ' ') failed: $LASTEXITCODE" }
}

# The newest Windows SDK tool of this name, for x64.
function Find-SdkTool([string]$name) {
  $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
  $found = Get-ChildItem $kits -Directory -Filter '10.*' -ErrorAction SilentlyContinue |
    Sort-Object { [version]$_.Name } -Descending |
    ForEach-Object { Join-Path $_.FullName "x64/$name" } |
    Where-Object { Test-Path $_ } | Select-Object -First 1
  if (-not $found) { throw "$name not found under $kits (Windows SDK)" }
  return $found
}

$python = if (Get-Command python3 -ErrorAction SilentlyContinue) { 'python3' } else { 'python' }

# 1. The binary, with this version (beforeBuildCommand builds the chrome).
Push-Location $desktop
Invoke-Checked 'npm' @('ci', '--silent')
Pop-Location
$config = Join-Path ([System.IO.Path]::GetTempPath()) 'ctbrowser-msix-version.json'
Set-Content -Path $config -Value ('{"version":"' + $Version + '"}') -Encoding ascii
$build = @('-y', '@tauri-apps/cli@2.13.0', 'build', '--target', $target, '--no-bundle', '--config', $config)
if ($Features) { $build += @('--features', $Features) }
Push-Location $desktop
Invoke-Checked 'npx' $build
Pop-Location
$exe = Join-Path $tauri "target/$target/release/ctbrowser.exe"
if (-not (Test-Path $exe)) { throw "no binary at $exe" }

# 2. The package folder: binary, manifest, logos.
$out = Join-Path $tauri "target/msix/$Version"
$pkg = Join-Path $out 'pkg'
if (Test-Path $pkg) { Remove-Item -Recurse -Force $pkg }
$assets = Join-Path $pkg 'Assets'
New-Item -ItemType Directory -Force $assets | Out-Null
Copy-Item $exe (Join-Path $pkg 'ctbrowser.exe')
Invoke-Checked $python @((Join-Path $root 'tool/msix_manifest.py'), $Version, (Join-Path $pkg 'AppxManifest.xml'))

Add-Type -AssemblyName System.Drawing
$icon = [System.Drawing.Image]::FromFile((Join-Path $tauri 'icons/icon.png'))
function New-Logo([int]$width, [int]$height, [string]$name) {
  $bitmap = New-Object System.Drawing.Bitmap $width, $height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $graphics.Clear([System.Drawing.Color]::Transparent)
  $side = [Math]::Min($width, $height)
  $graphics.DrawImage($icon, [int](($width - $side) / 2), [int](($height - $side) / 2), $side, $side)
  $bitmap.Save((Join-Path $assets $name), [System.Drawing.Imaging.ImageFormat]::Png)
  $graphics.Dispose()
  $bitmap.Dispose()
}
New-Logo 44 44 'Square44x44Logo.png'
New-Logo 50 50 'StoreLogo.png'
New-Logo 150 150 'Square150x150Logo.png'
New-Logo 310 150 'Wide310x150Logo.png'
New-Logo 310 310 'Square310x310Logo.png'
$icon.Dispose()

# 3. Pack, then check the identity the Store will see.
$makeappx = Find-SdkTool 'makeappx.exe'
$name = if ($Features) { "CTBrowser-$Version-x64-$Features-unsigned.msix" } else { "CTBrowser-$Version-x64-store.msix" }
$store = Join-Path $out $name
Invoke-Checked $makeappx @('pack', '/d', $pkg, '/p', $store, '/o')

Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::OpenRead($store)
try {
  $reader = New-Object System.IO.StreamReader ($zip.GetEntry('AppxManifest.xml').Open())
  [xml]$manifest = $reader.ReadToEnd()
  $reader.Dispose()
} finally { $zip.Dispose() }
if ($manifest.Package.Identity.Publisher -ne $identity.publisher) {
  throw "package publisher $($manifest.Package.Identity.Publisher) is not $($identity.publisher)"
}
if (-not $Features) {
  "MSIX_STORE=$store"
  "size $((Get-Item $store).Length) $store"
}

# 4. The test copy, signed for this machine only.
if ($Test) {
  $cert = Get-ChildItem Cert:\CurrentUser\My |
    Where-Object { $_.Subject -eq $identity.publisher -and $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date).AddDays(1) } |
    Select-Object -First 1
  if (-not $cert) {
    # Microsoft's form for an MSIX test certificate (Custom type, code signing EKU, no CA).
    $cert = New-SelfSignedCertificate -Type Custom -Subject $identity.publisher -KeyUsage DigitalSignature `
      -FriendlyName 'CTBrowser MSIX test' -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddYears(1) `
      -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
  }
  $testCopy = Join-Path $out ("CTBrowser-$Version-x64" + $(if ($Features) { "-$Features" } else { '' }) + '-test.msix')
  Copy-Item $store $testCopy -Force
  $signtool = Find-SdkTool 'signtool.exe'
  Invoke-Checked $signtool @('sign', '/fd', 'SHA256', '/sha1', $cert.Thumbprint, $testCopy)
  "MSIX_TEST=$testCopy"
  "MSIX_TEST_CERT=$($cert.Thumbprint)"
  "size $((Get-Item $testCopy).Length) $testCopy"
}
