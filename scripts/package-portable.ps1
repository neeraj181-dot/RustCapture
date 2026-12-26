$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$releaseDir = Join-Path $root "target\release"
$exe = Join-Path $releaseDir "rustcapture-app.exe"
$loader = Join-Path $releaseDir "WebView2Loader.dll"

if (!(Test-Path $exe)) {
    throw "Release binary not found at $exe. Run 'cargo build --release --bin rustcapture-app' first."
}

$distRoot = Join-Path $root "dist-portable"
$bundleDir = Join-Path $distRoot "RustCapture-0.1.0-windows-x64-portable"
$zipPath = Join-Path $distRoot "RustCapture-0.1.0-windows-x64-portable.zip"

if (Test-Path $bundleDir) { Remove-Item -Recurse -Force $bundleDir }
if (Test-Path $zipPath) { Remove-Item -Force $zipPath }

New-Item -ItemType Directory -Force -Path $bundleDir | Out-Null
Copy-Item $exe (Join-Path $bundleDir "RustCapture.exe")
if (Test-Path $loader) {
    Copy-Item $loader (Join-Path $bundleDir "WebView2Loader.dll")
}
Copy-Item (Join-Path $root "LICENSE") (Join-Path $bundleDir "LICENSE")
Copy-Item (Join-Path $root "README.md") (Join-Path $bundleDir "README.md")

Compress-Archive -Path "$bundleDir\*" -DestinationPath $zipPath -Force
Write-Host "Portable bundle created:"
Get-Item $zipPath | Select-Object FullName, Length
