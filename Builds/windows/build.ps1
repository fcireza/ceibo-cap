# Builds the Windows app (Source/Desktop) and packages it into Builds\out\dist\ceibo-<version>-windows-<arch>.zip.
# CEIBO_VERSION sets the version in the file name (default: 0.0.0-dev).
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..\..')
$version = if ($env:CEIBO_VERSION) { $env:CEIBO_VERSION } else { '0.0.0-dev' }
if ($version -notmatch '^[0-9A-Za-z._-]+$') { throw "Invalid CEIBO_VERSION: $version" }
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x86_64' }
$name = "ceibo-$version-windows-$arch"
$dist = Join-Path (Get-Location) 'Builds\out\dist'

Push-Location Source/Desktop
cargo build --release --locked -p ceibo-app
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
Pop-Location

$stage = Join-Path ([System.IO.Path]::GetTempPath()) ([System.Guid]::NewGuid().ToString())
$pkg = Join-Path $stage $name
New-Item -ItemType Directory -Path $pkg, $dist -Force | Out-Null
Copy-Item 'Source\Desktop\target\release\ceibo-app.exe' $pkg
@"
Ceibo Cap $version (Windows)

  ceibo-app.exe    tray icon + Settings window (needs the WebView2 runtime,
                   already included in Windows 11)

Requires ffmpeg on the PATH. System audio is captured with WASAPI loopback (not
yet tried with real sound); if it cannot open, it records without it and warns.
The microphone is the first dshow audio device ffmpeg lists; set
CEIBO_MIC_DEVICE to choose another one. Without a device it records without
the microphone and says so.
"@ | Set-Content -Path (Join-Path $pkg 'README.txt') -Encoding utf8
$zip = Join-Path $dist "$name.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $pkg -DestinationPath $zip
try {
  # Smoke test: the packaged binary runs headless and reads settings from a scratch file.
  $env:CEIBO_SETTINGS_PATH = Join-Path $stage 'settings.json'
  & (Join-Path $pkg 'ceibo-app.exe') settings | Out-Null
  if ($LASTEXITCODE -ne 0) { throw 'ceibo-app.exe settings failed' }
} finally {
  Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
}
Write-Host "Built $zip"
