<#
.SYNOPSIS
  Microsoft Store screenshots, raw (docs/marketing/store-shots.md, Windows): the desktop e2e mode
  `shots` once per language, in a 1440x900 window with the real filter lists and the demo news
  site. WebView2's own picture of each webview (the DevTools protocol) at 2x, never a capture of
  the screen. It needs the network; each language runs on a fresh data folder.

.EXAMPLE
  tool/windows_store_shots.ps1 -Raw C:\shots                 # the 13 languages
  tool/windows_store_shots.ps1 -Raw C:\shots -Langs en,id
  Then, on the Mac: python3 -I tool/make_store_shots.py <raw dir> --windows --brand-font <SpaceGrotesk[wght].ttf>

.NOTES
  Windows stops a window at the screen's edge: on CI (CI=true) the screen is set to 1920x1080
  first. Elsewhere it is left alone, and a screen smaller than 1440x900 fails the run ("sized").
  Each language's stderr goes to <raw>\_logs\<lang>.txt.
#>
param(
  [Parameter(Mandatory)] [string]$Raw,
  [string[]]$Langs = @('en', 'id', 'es-419', 'pt-BR', 'de', 'fr', 'ru', 'tr', 'ja', 'ko', 'hi', 'vi', 'ar')
)
$ErrorActionPreference = 'Stop'

function Set-Screen([int]$Width, [int]$Height) {
  if (Get-Command Set-DisplayResolution -ErrorAction SilentlyContinue) {
    Set-DisplayResolution -Width $Width -Height $Height -Force
    return
  }
  Add-Type -TypeDefinition @'
using System.Runtime.InteropServices;
public static class CtScreen {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  public struct DEVMODE {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
    public short dmSpecVersion, dmDriverVersion, dmSize, dmDriverExtra;
    public int dmFields, dmPositionX, dmPositionY, dmDisplayOrientation, dmDisplayFixedOutput;
    public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
    public short dmLogPixels;
    public int dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFlags, dmDisplayFrequency;
    public int dmICMMethod, dmICMIntent, dmMediaType, dmDitherType, dmReserved1, dmReserved2;
    public int dmPanningWidth, dmPanningHeight;
  }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  public static extern bool EnumDisplaySettings(string device, int mode, ref DEVMODE dm);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)]
  public static extern int ChangeDisplaySettings(ref DEVMODE dm, int flags);
}
'@
  $dm = New-Object CtScreen+DEVMODE
  $dm.dmSize = [Runtime.InteropServices.Marshal]::SizeOf($dm)
  # ENUM_CURRENT_SETTINGS
  if (-not [CtScreen]::EnumDisplaySettings($null, -1, [ref]$dm)) { throw 'EnumDisplaySettings failed' }
  $dm.dmPelsWidth = $Width
  $dm.dmPelsHeight = $Height
  # DM_PELSWIDTH | DM_PELSHEIGHT
  $dm.dmFields = 0x80000 -bor 0x100000
  $r = [CtScreen]::ChangeDisplaySettings([ref]$dm, 0)
  if ($r -ne 0) { throw "ChangeDisplaySettings: $r" }
}

if ($env:CI) {
  Set-Screen 1920 1080
  Start-Sleep -Seconds 2
}
Add-Type -AssemblyName System.Windows.Forms
"screen: $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Size)"

$root = Split-Path $PSScriptRoot -Parent
New-Item -ItemType Directory (Join-Path $Raw '_logs') -Force | Out-Null
$Raw = (Resolve-Path $Raw).Path
Push-Location (Join-Path $root 'apps/desktop')
try {
  npm run build --silent
  if ($LASTEXITCODE) { throw 'npm run build failed' }
  Set-Location src-tauri
  # Release: the packages before it on CI built its crates already.
  cargo build -q --release --features e2e
  if ($LASTEXITCODE) { throw 'cargo build failed' }
  $exe = (Resolve-Path 'target/release/ctbrowser.exe').Path
} finally {
  Pop-Location
}

$failed = $false
foreach ($lang in $Langs) {
  $out = Join-Path $Raw $lang
  if (Test-Path $out) { Remove-Item $out -Recurse -Force }
  New-Item -ItemType Directory $out | Out-Null
  $d = Join-Path $env:TEMP ('ct-shots-' + [guid]::NewGuid())
  New-Item -ItemType Directory $d | Out-Null
  $env:CT_DESKTOP_CHECK = 'shots'; $env:CT_DESKTOP_SHOTS = $out; $env:CT_DESKTOP_LOCALE = $lang
  $env:CT_DESKTOP_DATA = $d; $env:CT_DESKTOP_DOWNLOADS = "$d\downloads"
  $so = Join-Path $d 'stdout.txt'
  $se = Join-Path $Raw "_logs\$lang.txt"
  $p = Start-Process -FilePath $exe -RedirectStandardOutput $so -RedirectStandardError $se -PassThru -NoNewWindow
  if (-not $p.WaitForExit(300000)) {
    $p.Kill()
    "${lang}: TIMEOUT"
    $failed = $true
  } else {
    $line = Get-Content $so -ErrorAction SilentlyContinue | Select-String 'CT_DESKTOP' | Select-Object -Last 1
    $line = "$line"
    $line | Out-File (Join-Path $Raw "_logs\$lang.json") -Encoding utf8
    $brief = ([regex]::Matches($line, '"(pass|sized|blocked)":[a-z0-9]+') | ForEach-Object { $_.Value }) -join ' '
    "${lang}: $brief"
    if ($line -notmatch '"pass":true') { $failed = $true }
  }
  Remove-Item Env:CT_DESKTOP_CHECK, Env:CT_DESKTOP_SHOTS, Env:CT_DESKTOP_LOCALE, Env:CT_DESKTOP_DATA, Env:CT_DESKTOP_DOWNLOADS -ErrorAction SilentlyContinue
  Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failed) { exit 1 }
