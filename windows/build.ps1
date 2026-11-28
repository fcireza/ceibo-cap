# Builds the Windows CLI (rust/) and packages it into dist\ceibo-<version>-windows-<arch>.zip.
# CEIBO_VERSION sets the version in the file name (default: 0.0.0-dev).
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$version = if ($env:CEIBO_VERSION) { $env:CEIBO_VERSION } else { '0.0.0-dev' }
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x86_64' }
$name = "ceibo-$version-windows-$arch"

Push-Location rust
cargo build --release --locked -p ceibo-cli
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
Pop-Location

$stage = Join-Path ([System.IO.Path]::GetTempPath()) ([System.Guid]::NewGuid().ToString())
$pkg = Join-Path $stage $name
New-Item -ItemType Directory -Path $pkg, 'dist' -Force | Out-Null
Copy-Item 'rust\target\release\ceibo.exe' $pkg
@"
Ceibo $version (Windows, command line)

Requires ffmpeg on the PATH. System audio capture is not supported yet
(WASAPI loopback is planned); microphone capture needs --mic-device.

  .\ceibo.exe settings
  .\ceibo.exe record --seconds 10
  .\ceibo.exe --help
"@ | Set-Content -Path (Join-Path $pkg 'README.txt') -Encoding utf8
$zip = Join-Path 'dist' "$name.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path $pkg -DestinationPath $zip
& (Join-Path $pkg 'ceibo.exe') version
Remove-Item -Recurse -Force $stage
Write-Host "Built $zip"
