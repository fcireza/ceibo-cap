# Builds the Windows CLI (rust/) and packages it into dist\ceibo-<version>-windows-<arch>.zip.
# CEIBO_VERSION sets the version in the file name (default: 0.0.0-dev).
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$version = if ($env:CEIBO_VERSION) { $env:CEIBO_VERSION } else { '0.0.0-dev' }
if ($version -notmatch '^[0-9A-Za-z._-]+$') { throw "Invalid CEIBO_VERSION: $version" }
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x86_64' }
$name = "ceibo-$version-windows-$arch"

Push-Location rust
cargo build --release --locked -p ceibo-cli -p ceibo-app
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
Pop-Location

$stage = Join-Path ([System.IO.Path]::GetTempPath()) ([System.Guid]::NewGuid().ToString())
$pkg = Join-Path $stage $name
New-Item -ItemType Directory -Path $pkg, 'dist' -Force | Out-Null
Copy-Item 'rust\target\release\ceibo.exe', 'rust\target\release\ceibo-app.exe' $pkg
@"
Ceibo Cap $version (Windows)

  ceibo-app.exe    tray icon + Settings window (needs the WebView2 runtime,
                   already included in Windows 11)
  ceibo.exe        command line: settings, record, dry-run

Requires ffmpeg on the PATH. System audio is not captured yet (WASAPI loopback
is planned): recordings are made without it. Microphone capture needs a device
name (--mic-device, or CEIBO_MIC_DEVICE for the tray app).
"@ | Set-Content -Path (Join-Path $pkg 'README.txt') -Encoding utf8
$zip = Join-Path 'dist' "$name.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $pkg -DestinationPath $zip
try {
  & (Join-Path $pkg 'ceibo.exe') version
  if ($LASTEXITCODE -ne 0) { throw 'ceibo.exe version failed' }
} finally {
  Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
}
Write-Host "Built $zip"
