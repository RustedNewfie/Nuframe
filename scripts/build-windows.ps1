param(
  [string]$Version = ""
)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

if (-not $Version) {
  $line = Select-String -Path "Cargo.toml" -Pattern '^version = "([^"]+)"' | Select-Object -First 1
  $Version = $line.Matches.Groups[1].Value
}

Write-Host "Building Nuframe v$Version (Windows x64)..."
cargo build --locked --release

New-Item -ItemType Directory -Force -Path "dist" | Out-Null
$stage = "target\win-portable"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item "target\release\nuframe-comic-optimizer.exe" "$stage\nuframe-comic-optimizer.exe"
Copy-Item "LICENSE" "$stage\LICENSE.txt"
Copy-Item "README.md" "$stage\README.md"

$zipPath = "dist\Nuframe-$Version-windows-x64-portable.zip"
if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
Compress-Archive -Path "$stage\*" -DestinationPath $zipPath
Write-Host "Created $zipPath"

if (Get-Command iscc -ErrorAction SilentlyContinue) {
  iscc "/DAppVersion=$Version" "installer\windows\nuframe.iss"
} else {
  Write-Host "Inno Setup (iscc) not found; skipping setup .exe build."
}
