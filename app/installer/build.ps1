param(
  [switch]$SkipBuild,
  [switch]$SkipUblockFetch,
  [string]$Makensis = "",
  [string]$Version = "0.4.3"
)

$ErrorActionPreference = "Stop"
$appDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$appDir = (Resolve-Path $appDir).Path
$rootDir = Split-Path -Parent $appDir
$distDir = Join-Path $rootDir "dist"
$portableDir = Join-Path $distDir "Rustify Reworked"
$setup = Join-Path $distDir "Rustify-Reworked-$Version-x64-setup.exe"
$zip = Join-Path $distDir "Rustify-Reworked-$Version-win64.zip"

if (-not $SkipUblockFetch) {
  & (Join-Path $appDir "installer\fetch-ublock.ps1")
}

if (-not $SkipBuild) {
  Push-Location $appDir
  try {
    # Cargo writes progress to stderr; Windows PowerShell 5.1 turns that into a
    # terminating error under ErrorActionPreference=Stop even on success.
    $ErrorActionPreference = "Continue"
    cargo build --release --features ublock
    $buildExit = $LASTEXITCODE
    $ErrorActionPreference = "Stop"
    if ($buildExit -ne 0) { throw "cargo build failed with exit code $buildExit" }
  } finally {
    $ErrorActionPreference = "Stop"
    Pop-Location
  }

  $managerDir = Join-Path $rootDir "extension-manager"
  if (Test-Path (Join-Path $managerDir "Cargo.toml")) {
    Push-Location $managerDir
    try {
      $ErrorActionPreference = "Continue"
      cargo build --release
      $managerExit = $LASTEXITCODE
      $ErrorActionPreference = "Stop"
      if ($managerExit -ne 0) { throw "extension-manager build failed with exit code $managerExit" }
    } finally {
      $ErrorActionPreference = "Stop"
      Pop-Location
    }
  }
}

$exe = Join-Path $appDir "target\release\rustify-reworked.exe"
if (-not (Test-Path $exe)) { throw "missing $exe" }
$managerExe = Join-Path $rootDir "extension-manager\target\release\rustify-extension-manager.exe"

if (-not $Makensis) {
  $candidates = @(@(
    $env:MAKENSIS,
    "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe",
    "$env:LOCALAPPDATA\Temp\opencode\nsis\nsis-3.11\makensis.exe",
    "C:\Program Files (x86)\NSIS\makensis.exe",
    "C:\Program Files\NSIS\makensis.exe"
  ) | Where-Object { $_ -and (Test-Path $_) })
  if ($candidates.Count -gt 0) {
    $Makensis = $candidates[0]
  } else {
    $cmd = Get-Command makensis -ErrorAction SilentlyContinue
    if ($cmd) { $Makensis = $cmd.Source }
  }
}
if (-not $Makensis -or -not (Test-Path $Makensis)) {
  throw "makensis.exe not found; pass -Makensis <path>"
}

New-Item -ItemType Directory -Force -Path $distDir | Out-Null
if (Test-Path $setup) { Remove-Item $setup -Force }

Push-Location (Join-Path $appDir "installer")
try {
  & $Makensis "/DAPP_VERSION=$Version" "rustify.nsi"
  if ($LASTEXITCODE -ne 0) { throw "makensis failed with exit code $LASTEXITCODE" }
} finally {
  Pop-Location
}

# Portable layout: runnable folder plus a zip for release assets.
New-Item -ItemType Directory -Force -Path $portableDir | Out-Null
Get-ChildItem -LiteralPath $portableDir -Force -ErrorAction SilentlyContinue |
  Remove-Item -Recurse -Force
New-Item -ItemType Directory -Force -Path (Join-Path $portableDir "extensions\ublock") | Out-Null

Copy-Item $exe (Join-Path $portableDir "rustify-reworked.exe")
if (Test-Path $managerExe) {
  Copy-Item $managerExe (Join-Path $portableDir "rustify-extension-manager.exe")
}

$payload = Join-Path $appDir "installer\ublock-payload"
if (-not (Test-Path $payload)) { throw "missing uBlock payload: $payload" }
Copy-Item (Join-Path $payload "*") (Join-Path $portableDir "extensions\ublock") -Recurse -Force
Copy-Item (Join-Path $payload "LICENSE.txt") (Join-Path $portableDir "UBOL_LICENSE.txt")
Copy-Item (Join-Path $payload "SOURCE.txt") (Join-Path $portableDir "UBOL_SOURCE.txt")
Copy-Item (Join-Path $rootDir "LICENSE") (Join-Path $portableDir "LICENSE.txt")
Copy-Item (Join-Path $rootDir "NOTICE.md") (Join-Path $portableDir "NOTICE.txt")

$managerLine = if (Test-Path $managerExe) { "Extension manager: rustify-extension-manager.exe (add, remove and install public Chrome Web Store extensions)" } else { "" }
$readme = @"
Rustify Reworked $Version - portable build

Run: rustify-reworked.exe
$managerLine
Data: %LOCALAPPDATA%\Rustify Reworked
The extensions\ublock folder is required for the bundled uBlock Origin Lite.
Set RUSTIFY_DATA_DIR to reuse another profile.
Extensions can be added under extensions\ or with --ext <folder>.
Chrome Web Store downloads use a Chrome user agent; paid, region-locked or
MV2-only extensions may fail.
"@
Set-Content -Path (Join-Path $portableDir "README.txt") -Encoding ASCII -Value $readme

if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $portableDir "*") -DestinationPath $zip -CompressionLevel Optimal

$setupHash = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLowerInvariant()
$zipHash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
$sums = @(
  "$setupHash  $(Split-Path $setup -Leaf)"
  "$zipHash  $(Split-Path $zip -Leaf)"
) -join "`n"
Set-Content -Path (Join-Path $distDir "SHA256SUMS.txt") -Encoding ASCII -NoNewline -Value "$sums`n"

"setup={0} bytes={1} sha256={2}" -f $setup, (Get-Item $setup).Length, $setupHash
"zip={0} bytes={1} sha256={2}" -f $zip, (Get-Item $zip).Length, $zipHash
